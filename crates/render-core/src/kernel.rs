//! Bit-compatible port of the legacy ReptAll render kernel.
//!
//! Source of truth: `ref/legacy/ReptAll.cpp` @ `44af0d364647fd9ff64f0817b65021e12fb42e1e`
//! (`ComputeCopyTransforms`, `SortCopiesByDepth`, `RenderCopies`,
//! `SampleBilinearTmpl`, `CompositePremult*`, `ApplyTransform2DOptimized`).
//!
//! INVARIANTS:
//! - Every FP expression below keeps the legacy operand order and types
//!   (`PF_FpLong` = f64 intermediates everywhere, narrowing only where the
//!   legacy code narrowed). Do not "simplify" without re-running the golden
//!   tests; 8/16bpp must stay byte-identical.
//! - One intentional, output-identical optimization: each copy only iterates
//!   the destination pixels its source sampling can reach (bounding box).
//!   Outside that box `SampleBilinearTmpl` would return a zero-alpha pixel
//!   and the composite would be skipped, so skipping them changes nothing.
//!   The bbox is computed conservatively (inverse affine of the source rect,
//!   ±2px margin, full-canvas fallback on any non-finite value).
//! - A second output-identical fast path (8/16bpp only): an exactly-on-grid
//!   bilinear sample (fx == fy == 0.0) reduces the weight sum to exactly the
//!   p00 pixel (zero weights are exact 0.0 for integer channels, w00 is exact
//!   1.0), so the full 4-tap interpolation is skipped bit-exactly. 32bpp
//!   deliberately keeps the legacy path: buffers may hold non-finite channels
//!   and the legacy zero-weight NaN/Inf propagation must be preserved
//!   (supervisor ruling 2027-01-01, review Minor-1).
//! - `std::sort` in the legacy code operates on at most MAX_COPIES(=10 via
//!   the UI slider, 1000 by guard) elements; libstdc++ `std::sort` uses
//!   insertion sort for n<=16, which preserves the order of equal keys, and
//!   the comparator keys (`camera_depth`) are finite, so Rust's stable sort
//!   produces the same permutation.

use crate::{ImageView, ImageViewMut, RenderError, DEPTH_16, DEPTH_32};

use super::params::CoreParams;

/// Precomputed per-copy state (mirrors the legacy `CopyTransform` fields the
/// renderer consumes, plus the values `RenderCopies` recomputes per copy).
#[derive(Clone, Copy, Debug)]
struct CopyTransform {
    scale: f64,
    opacity: f64,
    /// world_matrix[0]: cos(-rot_z * PI / 180)
    cos_z: f64,
    /// world_matrix[1]: sin(-rot_z * PI / 180)
    sin_z: f64,
    /// world_matrix[4]: translate X
    translate_x: f64,
    /// world_matrix[5]: translate Y
    translate_y: f64,
    visible: bool,
    camera_depth: f64,
}

const PI: f64 = std::f64::consts::PI;

/// Debug/test aid: per-copy computed state (scale, opacity, cos_z, sin_z,
/// translate_x, translate_y, camera_depth), in sort order.
#[doc(hidden)]
pub fn debug_copy_transforms(params: &CoreParams, total: usize) -> Vec<[f64; 7]> {
    compute_copy_transforms(params, total)
        .into_iter()
        .map(|t| {
            [
                t.scale,
                t.opacity,
                t.cos_z,
                t.sin_z,
                t.translate_x,
                t.translate_y,
                t.camera_depth,
            ]
        })
        .collect()
}

/// Compute per-copy transforms. Port of `ComputeCopyTransforms` minus the AEGP
/// camera suite calls (camera values arrive via `params.camera`).
fn compute_copy_transforms(params: &CoreParams, total: usize) -> Vec<CopyTransform> {
    let mut out = Vec::with_capacity(total);

    // Camera block of the legacy function:
    let has_camera = params.camera.has_camera;
    let focal_length = params.camera.focal_length;
    let (camera_x, camera_y, camera_z) = (
        params.camera.pos[0],
        params.camera.pos[1],
        params.camera.pos[2],
    );
    // legacy: camera_fwd_* = -camera_matrix.mat[2][*]
    let (mut fwd_x, mut fwd_y, mut fwd_z) = (
        params.camera.fwd_raw[0],
        params.camera.fwd_raw[1],
        params.camera.fwd_raw[2],
    );
    let fwd_len = (fwd_x * fwd_x + fwd_y * fwd_y + fwd_z * fwd_z).sqrt();
    if fwd_len > 0.0001 {
        fwd_x /= fwd_len;
        fwd_y /= fwd_len;
        fwd_z /= fwd_len;
    }

    let copies = params.copies;
    let num_transforms = total as f64;

    for z in 0..copies[2] {
        for y in 0..copies[1] {
            for x in 0..copies[0] {
                let copy_index = (z as i64) * (copies[0] as i64) * (copies[1] as i64)
                    + (y as i64) * (copies[0] as i64)
                    + (x as i64);

                let position = [
                    params.base_position[0] + params.step_position[0] * (x as f64),
                    params.base_position[1] + params.step_position[1] * (y as f64),
                    params.base_position[2] + params.step_position[2] * (z as f64),
                ];
                let rotation = [
                    params.base_rotation[0] + params.step_rotation[0] * (copy_index as f64),
                    params.base_rotation[1] + params.step_rotation[1] * (copy_index as f64),
                    params.base_rotation[2] + params.step_rotation[2] * (copy_index as f64),
                ];

                // Cumulative scale: base * (step/100)^copyIndex, with the
                // legacy clamps.
                let mut step_scale_ratio = params.step_scale / 100.0;
                let mut base_scale = params.base_scale;
                if !step_scale_ratio.is_finite() || step_scale_ratio < 0.001 {
                    step_scale_ratio = 0.001;
                }
                if step_scale_ratio > 10.0 {
                    step_scale_ratio = 10.0;
                }
                if !base_scale.is_finite() || base_scale < 0.001 {
                    base_scale = 0.001;
                }
                if base_scale > 1000.0 {
                    base_scale = 1000.0;
                }
                let mut scale = if copy_index > 0 {
                    let s = base_scale * (step_scale_ratio).powf(copy_index as f64);
                    if !s.is_finite() || s < 0.001 {
                        0.001
                    } else if s > 10000.0 {
                        10000.0
                    } else {
                        s
                    }
                } else {
                    base_scale
                };

                // Opacity ramp (legacy integer algebra in f64).
                let mut opacity = if total > 1 {
                    params.opacity_start
                        + (params.opacity_end - params.opacity_start) * (copy_index as f64)
                            / (num_transforms - 1.0)
                } else {
                    params.opacity_start
                };

                // Camera depth for sorting + perspective scale.
                let camera_depth = if has_camera {
                    let dx = position[0] - camera_x;
                    let dy = position[1] - camera_y;
                    let dz = position[2] - camera_z;
                    let depth = dx * fwd_x + dy * fwd_y + dz * fwd_z;
                    if focal_length > 0.0 {
                        let denominator = focal_length - depth;
                        // legacy initializes to 1.0 then reassigns in every branch
                        let mut perspective_scale = if denominator > 1.0 {
                            focal_length / denominator
                        } else if denominator < -1.0 {
                            0.001
                        } else if denominator > 0.0 {
                            10.0
                        } else {
                            0.001
                        };
                        perspective_scale = perspective_scale.clamp(0.001, 100.0);
                        scale *= perspective_scale;
                    }
                    depth
                } else {
                    position[2]
                };

                // Legacy order: `visible` is computed from the UNclamped
                // opacity, then opacity is validated/clamped.
                let visible = opacity > 0.0 && scale > 0.001;
                if !opacity.is_finite() {
                    opacity = 100.0;
                }
                opacity = opacity.clamp(0.0, 100.0);

                // world_matrix[0]/[1]: cos/sin of the inverse Z rotation.
                let inv_rotate_z = -rotation[2];
                let rad_z = inv_rotate_z * PI / 180.0;
                let cos_z = rad_z.cos();
                let sin_z = rad_z.sin();

                let (translate_x, translate_y) = if has_camera {
                    (position[0] - camera_x, position[1] - camera_y)
                } else {
                    (position[0], position[1])
                };

                out.push(CopyTransform {
                    scale,
                    opacity,
                    cos_z,
                    sin_z,
                    translate_x,
                    translate_y,
                    visible,
                    camera_depth,
                });
            }
        }
    }

    // SortCopiesByDepth: ascending camera_depth. The legacy std::sort on
    // <=16 elements degenerates to insertion sort (stable for equal keys);
    // Rust's stable sort matches that, and distinct keys order identically
    // under any sort.
    out.sort_by(|a, b| {
        a.camera_depth
            .partial_cmp(&b.camera_depth)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

#[inline]
fn clamp01(v: f64) -> f64 {
    // legacy: if (srcA < 0.0) srcA = 0.0; if (srcA > 1.0) srcA = 1.0;
    v.clamp(0.0, 1.0)
}

/// Bilinear sample for 8bpp. Port of `SampleBilinearTmpl<PF_Pixel, 255>`.
///
/// Returns `(alpha, red, green, blue)`. SAFETY: `data` must satisfy the
/// `ImageView` invariant (`row_bytes >= width * 4`, `data.len() >=
/// `row_bytes * height`); indexes are in-bounds by construction
/// (x0/y0 < width-1/height-1 after the range guard, so x1/y1 stay inside
/// the canvas). The loads are unchecked for the same reason as the 16/32bpp
/// samplers (Issue #6: the per-pixel bounds checks dominated the 8bpp path).
#[inline]
fn sample_bilinear_8(
    data: &[u8],
    row_bytes: usize,
    guard: Option<i64>,
    width: i64,
    height: i64,
    x: f64,
    y: f64,
) -> (u8, u8, u8, u8) {
    // The negated-range form also rejects NaN coordinates. This is
    // output-identical to the plain-OR form: a NaN coordinate converted to
    // integer coordinates 0 with NaN weights, and every NaN channel sum
    // converts back to 0 through the saturating float->int casts, i.e. the
    // same all-zero pixel returned here.
    if !(x >= 0.0 && y >= 0.0 && x < (width - 1) as f64 && y < (height - 1) as f64) {
        return (0, 0, 0, 0);
    }
    // SAFETY: the guard proved x, y finite with 0 <= x < width-1 and
    // 0 <= y < height-1, so both conversions are in range for i64 and yield
    // exactly the legacy `(A_long)` truncated values.
    let x0 = unsafe { x.to_int_unchecked::<i64>() };
    let y0 = unsafe { y.to_int_unchecked::<i64>() };
    let x1 = x0 + 1;
    let y1 = y0 + 1;
    let fx = x - x0 as f64;
    let fy = y - y0 as f64;

    if let Some(g) = guard {
        if y0 > g || y1 > g {
            return (0, 0, 0, 0);
        }
    }

    let px = 4usize;
    // SAFETY: the range guard proved 0 <= x0 < width-1 and 0 <= y0 < height-1
    // (so x1 <= width-1, y1 <= height-1), and `render()` validated the view
    // (row_bytes >= width * px, data.len() >= row_bytes * height), so every
    // 4-byte read below stays inside `data`. Each pixel is one unaligned
    // 4-byte load split into channels — the same memory access shape as the
    // legacy `row0[x0]` struct read. Channel order alpha,red,green,blue.
    let base = data.as_ptr();
    let read = |off: usize| -> [f64; 4] {
        unsafe {
            let v = (base.add(off) as *const u32).read_unaligned();
            [
                (v & 0xff) as f64,
                ((v >> 8) & 0xff) as f64,
                ((v >> 16) & 0xff) as f64,
                ((v >> 24) & 0xff) as f64,
            ]
        }
    };
    let row0 = y0 as usize * row_bytes;
    let row1 = y1 as usize * row_bytes;
    let p00 = read(row0 + x0 as usize * px);
    let p10 = read(row0 + x1 as usize * px);
    let p01 = read(row1 + x0 as usize * px);
    let p11 = read(row1 + x1 as usize * px);

    // Output-identical fast path (8/16bpp only — see the rationale note in
    // `sample_bilinear_32` for why 32bpp keeps the full path): an
    // exactly-on-grid sample (fx == fy == 0.0, e.g. integer translate steps
    // at scale 100% with no rotation) gives every weight but w00 the exact
    // value 0.0 and w00 the exact value 1.0, so the full
    // `p00*w00 + p10*w10 + p01*w01 + p11*w11` sum reduces to exactly `p00`
    // in f64 (zero-weight products are exactly 0.0 for the integer channel
    // values a 8/16bpp buffer can hold — no non-finite pixel exists).
    // Skipping the 16 multiplies and 12 adds therefore cannot change a
    // single bit of the result.
    if fx == 0.0 && fy == 0.0 {
        let p = read(row0 + x0 as usize * px);
        let conv = |v: f64| -> u8 { (v + 0.5) as u8 };
        return (conv(p[0]), conv(p[1]), conv(p[2]), conv(p[3]));
    }

    let w00 = (1.0 - fx) * (1.0 - fy);
    let w10 = fx * (1.0 - fy);
    let w01 = (1.0 - fx) * fy;
    let w11 = fx * fy;

    let conv = |v: f64| -> u8 {
        // legacy: (A_u_char)(sum + 0.5) — truncation, no clamp
        (v + 0.5) as u8
    };
    let a = p00[0] * w00 + p10[0] * w10 + p01[0] * w01 + p11[0] * w11;
    let r = p00[1] * w00 + p10[1] * w10 + p01[1] * w01 + p11[1] * w11;
    let g = p00[2] * w00 + p10[2] * w10 + p01[2] * w01 + p11[2] * w11;
    let b = p00[3] * w00 + p10[3] * w10 + p01[3] * w01 + p11[3] * w11;
    (conv(a), conv(r), conv(g), conv(b))
}

/// Bilinear sample for 16bpp. Port of `SampleBilinearTmpl<PF_Pixel16, 32768>`.
#[inline]
fn sample_bilinear_16(
    data: &[u8],
    row_bytes: usize,
    guard: Option<i64>,
    width: i64,
    height: i64,
    x: f64,
    y: f64,
) -> (u16, u16, u16, u16) {
    // Same NaN-rejecting range guard as the 8bpp sampler (see note there).
    if !(x >= 0.0 && y >= 0.0 && x < (width - 1) as f64 && y < (height - 1) as f64) {
        return (0, 0, 0, 0);
    }
    // SAFETY: guard proved in-range, finite values (see 8bpp sampler).
    let x0 = unsafe { x.to_int_unchecked::<i64>() };
    let y0 = unsafe { y.to_int_unchecked::<i64>() };
    let x1 = x0 + 1;
    let y1 = y0 + 1;
    let fx = x - x0 as f64;
    let fy = y - y0 as f64;

    if let Some(g) = guard {
        if y0 > g || y1 > g {
            return (0, 0, 0, 0);
        }
    }

    let px = 8usize;
    // SAFETY: same in-bounds proof as the 8bpp sampler; one unaligned 8-byte
    // load per pixel (legacy `row0[x0]` struct read), native-endian u16 lanes.
    let base = data.as_ptr();
    let read =
        |off: usize| -> [u16; 4] { unsafe { (base.add(off) as *const [u16; 4]).read_unaligned() } };
    let row0 = y0 as usize * row_bytes;
    let row1 = y1 as usize * row_bytes;
    let p00 = read(row0 + x0 as usize * px);
    let p10 = read(row0 + x1 as usize * px);
    let p01 = read(row1 + x0 as usize * px);
    let p11 = read(row1 + x1 as usize * px);

    // Output-identical on-grid fast path, 8/16bpp only (see the 8bpp sampler
    // for the proof, and `sample_bilinear_32` for why 32bpp opts out).
    if fx == 0.0 && fy == 0.0 {
        let p = read(row0 + x0 as usize * px);
        let conv = |v: f64| -> u16 { (v + 0.5) as u16 };
        return (
            conv(p[0] as f64),
            conv(p[1] as f64),
            conv(p[2] as f64),
            conv(p[3] as f64),
        );
    }

    let w00 = (1.0 - fx) * (1.0 - fy);
    let w10 = fx * (1.0 - fy);
    let w01 = (1.0 - fx) * fy;
    let w11 = fx * fy;

    let conv = |v: f64| -> u16 { (v + 0.5) as u16 };
    let mut res = [0u16; 4];
    for c in 0..4 {
        res[c] = conv(
            p00[c] as f64 * w00 + p10[c] as f64 * w10 + p01[c] as f64 * w01 + p11[c] as f64 * w11,
        );
    }
    (res[0], res[1], res[2], res[3])
}

/// Bilinear sample for 32bpp float. Port of `SampleBilinearTmpl<PF_PixelFloat, 1>`.
/// The legacy code accumulates in f64 and narrows to f32 on assignment.
#[inline]
fn sample_bilinear_32(
    data: &[u8],
    row_bytes: usize,
    guard: Option<i64>,
    width: i64,
    height: i64,
    x: f64,
    y: f64,
) -> (f32, f32, f32, f32) {
    // Same NaN-rejecting range guard as the 8bpp sampler (see note there).
    if !(x >= 0.0 && y >= 0.0 && x < (width - 1) as f64 && y < (height - 1) as f64) {
        return (0.0, 0.0, 0.0, 0.0);
    }
    // SAFETY: guard proved in-range, finite values (see 8bpp sampler).
    let x0 = unsafe { x.to_int_unchecked::<i64>() };
    let y0 = unsafe { y.to_int_unchecked::<i64>() };
    let x1 = x0 + 1;
    let y1 = y0 + 1;
    let fx = x - x0 as f64;
    let fy = y - y0 as f64;

    if let Some(g) = guard {
        if y0 > g || y1 > g {
            return (0.0, 0.0, 0.0, 0.0);
        }
    }

    let px = 16usize;
    // SAFETY: same in-bounds proof as the 8bpp sampler; one unaligned 16-byte
    // load per pixel (legacy `row0[x0]` struct read), native-endian f32 lanes.
    let base = data.as_ptr();
    let read =
        |off: usize| -> [f32; 4] { unsafe { (base.add(off) as *const [f32; 4]).read_unaligned() } };
    let row0 = y0 as usize * row_bytes;
    let row1 = y1 as usize * row_bytes;
    let p00 = read(row0 + x0 as usize * px);
    let p10 = read(row0 + x1 as usize * px);
    let p01 = read(row1 + x0 as usize * px);
    let p11 = read(row1 + x1 as usize * px);

    // No on-grid fast path here, by contract (supervisor ruling 2027-01-01,
    // review Minor-1): for finite pixel values the reduction to `p00` would
    // be exact as in the 8/16bpp samplers, but a 32bpp buffer may hold
    // non-finite channels, where the legacy zero-weight products propagate
    // NaN/Inf semantics that the reduced form would not reproduce
    // (0.0 * Inf = NaN, NaN + NaN != NaN-order-independent). The legacy
    // bit-exact contract (SUPERVISION 5.6) outranks the optimization, so
    // 32bpp always runs the full bilinear path below.

    let w00 = (1.0 - fx) * (1.0 - fy);
    let w10 = fx * (1.0 - fy);
    let w01 = (1.0 - fx) * fy;
    let w11 = fx * fy;

    let conv = |v: f64| -> f32 { v as f32 };
    let mut res = [0f32; 4];
    for c in 0..4 {
        res[c] = conv(
            p00[c] as f64 * w00 + p10[c] as f64 * w10 + p01[c] as f64 * w01 + p11[c] as f64 * w11,
        );
    }
    (res[0], res[1], res[2], res[3])
}

/// Main entry: render one frame. See crate docs for buffer conventions.
pub(crate) fn render(
    params: &CoreParams,
    input: &ImageView<'_>,
    output: &mut ImageViewMut<'_>,
) -> Result<(), RenderError> {
    params.validate().map_err(RenderError::InvalidParams)?;
    if input.depth != output.depth {
        return Err(RenderError::UnsupportedDepth);
    }
    if crate::pixel_size(input.depth).is_none() {
        return Err(RenderError::UnsupportedDepth);
    }
    if input.width == 0 || input.height == 0 || output.width == 0 || output.height == 0 {
        return Err(RenderError::UnsupportedDepth);
    }

    let total =
        (params.copies[0] as i64 * params.copies[1] as i64 * params.copies[2] as i64) as usize;
    debug_assert!(total <= crate::params::MAX_COPIES as usize);

    let transforms = compute_copy_transforms(params, total);

    let depth = input.depth;
    // Clear output pixels (the legacy fill suite step; padding is untouched).
    {
        let px = crate::pixel_size(depth).unwrap();
        let w = output.width as usize;
        for y in 0..output.height as usize {
            let row_start = y * output.row_bytes;
            output.data[row_start..row_start + w * px].fill(0);
        }
    }

    // Legacy: centerX = srcP->width / 2.0 (source dims, f64 division).
    let center_x = input.width as f64 / 2.0;
    let center_y = input.height as f64 / 2.0;

    let src_w = input.width as i64;
    let src_h = input.height as i64;
    // Legacy overflow guard `yN > LONG_MAX / rowbytes` is loop-invariant
    // within a frame (row_bytes never changes); hoist the division out of the
    // per-pixel path. Same value, same comparisons — output unchanged.
    let rb_guard = if input.row_bytes > 0 {
        Some(i64::MAX / input.row_bytes as i64)
    } else {
        None
    };
    let out_w = output.width as i64;
    let out_h = output.height as i64;

    for t in &transforms {
        if !t.visible {
            continue;
        }

        // RenderCopies per-copy setup (legacy recomputes these once per copy).
        let scale_f = t.scale / 100.0; // params.scale in ApplyTransform2DOptimized
        let mut safe_scale = t.scale;
        if !safe_scale.is_finite() || safe_scale < 0.001 {
            safe_scale = 0.001;
        }
        if safe_scale > 1000.0 {
            safe_scale = 1000.0;
        }
        let mut inv_scale = 100.0 / safe_scale;
        if !inv_scale.is_finite() || inv_scale < 0.001 {
            inv_scale = 0.001;
        }
        if inv_scale > 1000.0 {
            inv_scale = 1000.0;
        }

        // Output-identical bbox cull (see module docs). dst->src affine:
        //   srcX = a*x + b*y + c ; srcY = d*x + e*y + f
        // Derived by expanding the per-pixel mapping:
        //   srcX = cx + inv*(sf*((x-cx)*cos - (y-cy)*sin) + tx)
        //        = cx + kf*(x*cos - y*sin) + kf*(-cx*cos + cy*sin) + inv*tx
        // (note: the translate term scales by inv only, NOT kf).
        let kf = inv_scale * scale_f;
        let a = kf * t.cos_z;
        let b = -kf * t.sin_z;
        let c =
            center_x + kf * (-center_x * t.cos_z + center_y * t.sin_z) + inv_scale * t.translate_x;
        let d = kf * t.sin_z;
        let e = kf * t.cos_z;
        let f2 =
            center_y + kf * (-center_x * t.sin_z - center_y * t.cos_z) + inv_scale * t.translate_y;

        let (x_begin, x_end, y_begin, y_end) = copy_bbox(BboxInput {
            a,
            b,
            c,
            d,
            e,
            f: f2,
            src_w,
            src_h,
            out_w,
            out_h,
        });

        let mut opacity = t.opacity;
        if !opacity.is_finite() {
            opacity = 100.0;
        }
        opacity = opacity.clamp(0.0, 100.0);

        // Depth-specialized inner loops (the legacy C++ selects the loop once
        // per row; keeping the dispatch outside the pixel loop lets the
        // compiler specialize each loop body). The pixel math inside
        // render_copy_rows! is identical for all depths.
        macro_rules! render_copy_rows {
            ($sample:ident, $composite:ident, $zero:literal, $scale_opacity:expr) => {
                for y in y_begin..y_end {
                    let y_f = y as f64;
                    let dy = y_f - center_y;
                    for x in x_begin..x_end {
                        let x_f = x as f64;
                        let dx = x_f - center_x;

                        // ApplyTransform2DOptimized(x, y, params, &srcX, &srcY)
                        let mut rx = dx * t.cos_z - dy * t.sin_z;
                        let mut ry = dx * t.sin_z + dy * t.cos_z;
                        rx *= scale_f;
                        ry *= scale_f;
                        let mut s_x = rx + center_x + t.translate_x;
                        let mut s_y = ry + center_y + t.translate_y;
                        // srcX = centerX + (srcX - centerX) * invScale
                        s_x = center_x + (s_x - center_x) * inv_scale;
                        s_y = center_y + (s_y - center_y) * inv_scale;

                        let (mut sa, sr, sg, sb) = $sample(
                            input.data,
                            input.row_bytes,
                            rb_guard,
                            src_w,
                            src_h,
                            s_x,
                            s_y,
                        );
                        if sa > $zero {
                            if opacity < 100.0 {
                                sa = $scale_opacity(sa, opacity);
                            }
                            $composite(output, x, y, sa, sr, sg, sb);
                        }
                    }
                }
            };
        }

        match depth {
            crate::DEPTH_8 => render_copy_rows!(
                sample_bilinear_8,
                composite_premult_8,
                0,
                |sa: u8, opacity: f64| (sa as f64 * opacity / 100.0) as u8
            ),
            DEPTH_16 => render_copy_rows!(
                sample_bilinear_16,
                composite_premult_16,
                0,
                |sa: u16, opacity: f64| (sa as f64 * opacity / 100.0) as u16
            ),
            DEPTH_32 => render_copy_rows!(
                sample_bilinear_32,
                composite_premult_32,
                0.0,
                // legacy: srcPix.alpha *= opacity / 100.0 (f64 math, f32 store)
                |sa: f32, opacity: f64| ((sa as f64) * (opacity / 100.0)) as f32
            ),
            _ => unreachable!("depth checked above"),
        }
    }

    Ok(())
}

/// Conservative destination bbox for one copy: the inverse affine image of the
/// sampleable source rect [0, w-1] x [0, h-1], expanded by 2px and clamped to
/// the canvas. Any pixel outside would sample a zero-alpha pixel and be skipped
/// by the legacy kernel too, so restricting iteration is output-identical.
/// Falls back to the full canvas on non-finite values or a degenerate matrix.
/// dst->src affine coefficients + canvas geometry for the bbox cull.
struct BboxInput {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
    src_w: i64,
    src_h: i64,
    out_w: i64,
    out_h: i64,
}

fn copy_bbox(m: BboxInput) -> (i64, i64, i64, i64) {
    let BboxInput {
        a,
        b,
        c,
        d,
        e,
        f: f2,
        src_w,
        src_h,
        out_w,
        out_h,
    } = m;
    let det = a * e - b * d;
    if !det.is_finite() || det.abs() < 1e-300 {
        return (0, out_w, 0, out_h);
    }
    let inv_det = 1.0 / det;
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut ok = true;
    for sx in [0.0f64, (src_w - 1) as f64] {
        for sy in [0.0f64, (src_h - 1) as f64] {
            let ux = sx - c;
            let uy = sy - f2;
            let px = (e * ux - b * uy) * inv_det;
            let py = (-d * ux + a * uy) * inv_det;
            if !px.is_finite() || !py.is_finite() {
                ok = false;
                break;
            }
            min_x = min_x.min(px);
            max_x = max_x.max(px);
            min_y = min_y.min(py);
            max_y = max_y.max(py);
        }
    }
    if !ok {
        return (0, out_w, 0, out_h);
    }
    // x_min = floor(min) - 2, x_max = ceil(max) + 2, clamped to canvas.
    let x0 = (min_x.floor() as i64 - 2).max(0);
    let x1 = (max_x.ceil() as i64 + 2).min(out_w);
    let y0 = (min_y.floor() as i64 - 2).max(0);
    let y1 = (max_y.ceil() as i64 + 2).min(out_h);
    if x0 >= x1 || y0 >= y1 {
        // Fully outside the canvas; empty range (the legacy loop would sample
        // zero-alpha pixels everywhere and write nothing).
        return (0, 0, 0, 0);
    }
    (x0, x1, y0, y1)
}

/// Alpha-over composite for 8bpp. Port of `CompositePremult8`.
#[inline]
fn composite_premult_8(out: &mut ImageViewMut<'_>, x: i64, y: i64, sa: u8, sr: u8, sg: u8, sb: u8) {
    let off = y as usize * out.row_bytes + x as usize * 4;
    // SAFETY: x,y are canvas coordinates (0 <= x < width, 0 <= y < height)
    // and `render()` validated row_bytes * height <= data.len(), so the
    // 4-byte load/store below stays inside the buffer. One unaligned u32
    // load/store replaces four separate byte accesses (same bytes, same
    // order — the legacy `*dstP = *srcP` struct copy).
    let d = unsafe { out.data.as_mut_ptr().add(off) };
    let (da, dr, dg, db) = unsafe {
        let v = (d as *const u32).read_unaligned();
        (
            (v & 0xff) as f64,
            ((v >> 8) & 0xff) as f64,
            ((v >> 16) & 0xff) as f64,
            ((v >> 24) & 0xff) as f64,
        )
    };
    if sa == 0 {
        return;
    }
    if sa == 255 {
        unsafe {
            let v = (sa as u32) | ((sr as u32) << 8) | ((sg as u32) << 16) | ((sb as u32) << 24);
            (d as *mut u32).write_unaligned(v);
        }
        return;
    }
    let mut src_a = sa as f64 / 255.0;
    src_a = clamp01(src_a);
    let mut one_minus = 1.0 - src_a;
    if !one_minus.is_finite() {
        one_minus = 0.0;
    }
    let new_alpha = sa as f64 + da * one_minus;
    let new_red = sr as f64 + dr * one_minus;
    let new_green = sg as f64 + dg * one_minus;
    let new_blue = sb as f64 + db * one_minus;
    // legacy: (A_u_char)MIN(MAX(v + 0.5, 0.0), 255.0)
    unsafe {
        let pack = |v: f64| -> u32 { ((v + 0.5).clamp(0.0, 255.0) as u8) as u32 };
        let v = pack(new_alpha)
            | (pack(new_red) << 8)
            | (pack(new_green) << 16)
            | (pack(new_blue) << 24);
        (d as *mut u32).write_unaligned(v);
    }
}

/// Alpha-over composite for 16bpp. Port of `CompositePremult16`.
#[inline]
fn composite_premult_16(
    out: &mut ImageViewMut<'_>,
    x: i64,
    y: i64,
    sa: u16,
    sr: u16,
    sg: u16,
    sb: u16,
) {
    const MAX16: f64 = 32768.0;
    let off = y as usize * out.row_bytes + x as usize * 8;
    // SAFETY: x,y are canvas coordinates and `render()` validated the view,
    // so the 8-byte load/store below stays inside the buffer.
    let d = unsafe { out.data.as_mut_ptr().add(off) };
    let (da, dr, dg, db) = unsafe {
        let v: [u16; 4] = (d as *const [u16; 4]).read_unaligned();
        (v[0] as f64, v[1] as f64, v[2] as f64, v[3] as f64)
    };
    if sa == 0 {
        return;
    }
    if sa == 32768 {
        unsafe { (d as *mut [u16; 4]).write_unaligned([sa, sr, sg, sb]) };
        return;
    }
    let mut src_a = sa as f64 / MAX16;
    src_a = clamp01(src_a);
    let mut one_minus = 1.0 - src_a;
    if !one_minus.is_finite() {
        one_minus = 0.0;
    }
    let new_alpha = sa as f64 + da * one_minus;
    let new_red = sr as f64 + dr * one_minus;
    let new_green = sg as f64 + dg * one_minus;
    let new_blue = sb as f64 + db * one_minus;
    unsafe {
        let u = [
            (new_alpha + 0.5).clamp(0.0, MAX16) as u16,
            (new_red + 0.5).clamp(0.0, MAX16) as u16,
            (new_green + 0.5).clamp(0.0, MAX16) as u16,
            (new_blue + 0.5).clamp(0.0, MAX16) as u16,
        ];
        (d as *mut [u16; 4]).write_unaligned(u);
    }
}

/// Alpha-over composite for 32bpp float. Port of `CompositePremultFloat`.
#[inline]
fn composite_premult_32(
    out: &mut ImageViewMut<'_>,
    x: i64,
    y: i64,
    sa: f32,
    sr: f32,
    sg: f32,
    sb: f32,
) {
    let off = y as usize * out.row_bytes + x as usize * 16;
    // SAFETY: x,y are canvas coordinates and `render()` validated the view,
    // so the 16-byte load/store below stays inside the buffer.
    let d = unsafe { out.data.as_mut_ptr().add(off) };
    let (da, dr, dg, db) = unsafe {
        let v: [f32; 4] = (d as *const [f32; 4]).read_unaligned();
        (v[0], v[1], v[2], v[3])
    };

    // legacy: dstP->alpha = srcP->alpha + dstP->alpha * oneMinusSrcA (f64 math, f32 store)
    if sa <= 0.0 {
        return;
    }
    if sa >= 1.0 {
        unsafe { (d as *mut [f32; 4]).write_unaligned([sa, sr, sg, sb]) };
        return;
    }
    let mut src_a = sa as f64;
    src_a = clamp01(src_a);
    let mut one_minus = 1.0 - src_a;
    if !one_minus.is_finite() {
        one_minus = 0.0;
    }
    let new_alpha = (sa as f64 + da as f64 * one_minus) as f32;
    let new_red = (sr as f64 + dr as f64 * one_minus) as f32;
    let new_green = (sg as f64 + dg as f64 * one_minus) as f32;
    let new_blue = (sb as f64 + db as f64 * one_minus) as f32;
    // legacy clamps negatives to 0
    unsafe {
        let u = [
            if new_alpha < 0.0 { 0.0 } else { new_alpha },
            if new_red < 0.0 { 0.0 } else { new_red },
            if new_green < 0.0 { 0.0 } else { new_green },
            if new_blue < 0.0 { 0.0 } else { new_blue },
        ];
        (d as *mut [f32; 4]).write_unaligned(u);
    }
}
