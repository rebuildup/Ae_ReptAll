// render-ffi — C ABI boundary for the ReptAll render core.
//
// Materialized from the common FFI skeleton
// (/home/user/work/ae-plug/templates/render-ffi-skeleton.rs, SUPERVISION.md 5.2):
// AcStatus/AcGeometry/AcBuffer, buffer validation, alias detection,
// catch_unwind panic containment. Product-specific parts: `AcParams`
// (ReptAll kernel parameters) and the `reptall_render_frame` dispatch.
//
// Contract highlights (full text: docs/spec/render-core-contract.md):
// - All calls validate pointer/geometry/stride/depth/alignment/aliasing.
// - Panics never unwind across the boundary (AcStatus::Panic).
// - No global mutable state; safe for concurrent calls on distinct buffers.
//
// C header for the host layer: include/reptall_ffi.h (kept in sync manually).

use std::panic::{catch_unwind, AssertUnwindSafe};

use render_core::{render, CameraInfo, CoreParams, ImageView, ImageViewMut, RenderError};

/// Depth codes (must match host layer mapping).
pub const AC_DEPTH_8: u8 = 8;
pub const AC_DEPTH_16: u8 = 16;
pub const AC_DEPTH_32: u8 = 32;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct AcGeometry {
    pub width: u32,
    pub height: u32,
    /// Bytes per row. Must be >= width * pixel_size(depth). Padding is preserved.
    pub row_bytes: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct AcBuffer {
    pub ptr: *mut u8,
    pub geom: AcGeometry,
    /// Logical 4-channel premultiplied, physical memory order is AE-native
    /// (PF_Pixel = alpha, red, green, blue). No swizzle. (SUPERVISION ruling:
    /// the historical "BGRA" notation is retired.)
    /// 8: u8x4, 16: u16x4 (AE 0..32768 scale), 32: f32x4.
    pub depth: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcStatus {
    Ok = 0,
    NullArgument = 1,
    InvalidGeometry = 2,
    BufferTooSmall = 3,
    UnsupportedDepth = 4,
    Misaligned = 5,
    Aliased = 6,
    Overflow = 7,
    Panic = 8,
    Internal = 9,
}

/// ReptAll kernel parameters (post host-side unit conversion; see
/// docs/spec/render-core-contract.md). Field-for-field mirror of
/// `ReptAllParams` in include/reptall_ffi.h.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct AcParams {
    /// Copies per axis (host: [slider value, 1, 1]).
    pub copies: [i32; 3],
    /// Base transform (host passes legacy defaults: 0 / 0 / 100).
    pub base_position: [f64; 3],
    pub base_rotation: [f64; 3],
    pub base_scale: f64,
    /// Per-copy steps (slider values, percent/degrees/px as the kernel consumes).
    pub step_position: [f64; 3],
    pub step_rotation: [f64; 3],
    pub step_scale: f64,
    /// Opacity ramp in percent (host passes 100/100 until params are registered).
    pub opacity_start: f64,
    pub opacity_end: f64,
    /// Camera: 0 = no camera (also used when host is Premiere). `fwd_raw` is the
    /// negated camera matrix row 2 (the kernel normalizes it).
    pub has_camera: i32,
    pub camera_pos: [f64; 3],
    pub camera_fwd_raw: [f64; 3],
    pub focal_length: f64,
}

pub const AC_ERR_CONTEXT: &str = "reptall_render_frame";

#[inline]
fn pixel_size(depth: u8) -> Result<usize, AcStatus> {
    match depth {
        AC_DEPTH_8 => Ok(4),
        AC_DEPTH_16 => Ok(8),
        AC_DEPTH_32 => Ok(16),
        _ => Err(AcStatus::UnsupportedDepth),
    }
}

struct BufferSliceInfo {
    ptr: *mut u8,
    width: u32,
    height: u32,
    row_bytes: usize,
    depth: u8,
    px: usize,
}

/// Validate one buffer. SAFETY: caller guarantees `buf.ptr` is valid for the
/// claimed length for the duration of the call, or this function must not
/// dereference it. It only validates metadata; dereferencing happens after
/// validation.
fn validate_buffer(buf: &AcBuffer, who: &str) -> Result<BufferSliceInfo, AcStatus> {
    if buf.ptr.is_null() {
        return Err(AcStatus::NullArgument);
    }
    let px = pixel_size(buf.depth)?;
    if buf.geom.width == 0 || buf.geom.height == 0 {
        return Err(AcStatus::InvalidGeometry);
    }
    // Overflow-checked row size and total size.
    let min_row = (buf.geom.width as usize)
        .checked_mul(px)
        .ok_or(AcStatus::Overflow)?;
    if buf.geom.row_bytes < min_row {
        return Err(AcStatus::BufferTooSmall);
    }
    let total = (buf.geom.row_bytes as u64)
        .checked_mul(buf.geom.height as u64)
        .ok_or(AcStatus::Overflow)?;
    if total > usize::MAX as u64 {
        return Err(AcStatus::Overflow);
    }
    // Alignment: at least 2-byte for depth16, 4-byte for depth32.
    let need_align = match buf.depth {
        AC_DEPTH_8 => 1,
        AC_DEPTH_16 => 2,
        _ => 4,
    };
    // (skeleton idiom `ptr % need_align != 0`, spelled is_multiple_of for clippy)
    if !(buf.ptr as usize).is_multiple_of(need_align) {
        return Err(AcStatus::Misaligned);
    }
    let _ = who;
    Ok(BufferSliceInfo {
        ptr: buf.ptr,
        width: buf.geom.width,
        height: buf.geom.height,
        row_bytes: buf.geom.row_bytes,
        depth: buf.depth,
        px,
    })
}

fn check_no_alias(inb: &BufferSliceInfo, outb: &BufferSliceInfo) -> Result<(), AcStatus> {
    // Saturating arithmetic: with attacker-controlled geometry the extent can
    // exceed usize; saturating keeps the comparison conservative (an
    // overflowing extent aliases everything).
    let in_start = inb.ptr as usize;
    let in_end = in_start.saturating_add(inb.row_bytes.saturating_mul(inb.height as usize));
    let out_start = outb.ptr as usize;
    let out_end = out_start.saturating_add(outb.row_bytes.saturating_mul(outb.height as usize));
    if in_start < out_end && out_start < in_end {
        return Err(AcStatus::Aliased);
    }
    Ok(())
}

fn core_params_from(p: &AcParams) -> CoreParams {
    CoreParams {
        copies: p.copies,
        base_position: p.base_position,
        base_rotation: p.base_rotation,
        base_scale: p.base_scale,
        step_position: p.step_position,
        step_rotation: p.step_rotation,
        step_scale: p.step_scale,
        opacity_start: p.opacity_start,
        opacity_end: p.opacity_end,
        camera: CameraInfo {
            has_camera: p.has_camera != 0,
            pos: p.camera_pos,
            fwd_raw: p.camera_fwd_raw,
            focal_length: p.focal_length,
        },
    }
}

fn core_error_status(e: RenderError) -> AcStatus {
    match e {
        // Parameter range failures mirror the legacy PF_Err_BAD_CALLBACK_PARAM
        // checks; the common AcStatus enum has no dedicated code, so they map
        // to Internal (the host re-validates ranges before calling; documented
        // in docs/spec/render-core-contract.md).
        RenderError::InvalidParams(_) => AcStatus::Internal,
        RenderError::UnsupportedDepth => AcStatus::UnsupportedDepth,
        // Unreachable through the FFI boundary (validate_buffer already
        // rejects bad geometry); defense-in-depth for the safe core entry.
        RenderError::InvalidBuffer => AcStatus::Internal,
    }
}

/// Product kernel dispatch (depth-generic, frame based).
///
/// SAFETY: `in_info`/`out_info` were validated (non-null, length/alignment ok);
/// buffers do not alias; caller guarantees no concurrent mutation.
fn dispatch(
    params: &AcParams,
    in_info: &BufferSliceInfo,
    out_info: &mut BufferSliceInfo,
) -> Result<(), AcStatus> {
    debug_assert_eq!(in_info.px, pixel_size(in_info.depth).unwrap());
    debug_assert_eq!(out_info.px, pixel_size(out_info.depth).unwrap());
    // SAFETY: validate_buffer checked `row_bytes * height` fits in usize and
    // that ptr is non-null and aligned; the caller guarantees ptr is valid for
    // that many bytes for the duration of the call.
    let in_slice = unsafe {
        std::slice::from_raw_parts(in_info.ptr, in_info.row_bytes * in_info.height as usize)
    };
    let out_slice = unsafe {
        std::slice::from_raw_parts_mut(out_info.ptr, out_info.row_bytes * out_info.height as usize)
    };
    let input = ImageView::new(
        in_slice,
        in_info.width,
        in_info.height,
        in_info.row_bytes,
        in_info.depth,
    );
    let mut output = ImageViewMut::new(
        out_slice,
        out_info.width,
        out_info.height,
        out_info.row_bytes,
        out_info.depth,
    );

    #[cfg(feature = "panic-injection")]
    if params.has_camera == 1234567 {
        // Test-only: exercise the catch_unwind boundary (see tests/ffi.rs).
        panic!("panic-injection: forced panic inside dispatch");
    }

    render(&core_params_from(params), &input, &mut output).map_err(core_error_status)
}

/// Entry point. `err`, when non-null, always receives the same status as the
/// return value. `temp` is unused by ReptAll and may be null (it is part of
/// the common ABI shape, SUPERVISION.md 5.2).
///
/// # Safety
/// - `params` must be null or point to a valid `AcParams` for the whole call.
/// - `input`/`output` must be null or point to valid `AcBuffer` whose `ptr` is
///   valid for `row_bytes * height` bytes (aligned per depth) for the whole call.
/// - Buffers must not be mutated concurrently from other threads.
/// - `output` and `input` must not alias.
#[no_mangle]
pub unsafe extern "C" fn reptall_render_frame(
    params: *const AcParams,
    input: *const AcBuffer,
    output: *mut AcBuffer,
    temp: *mut AcBuffer,
    err: *mut AcStatus,
) -> AcStatus {
    let set_err = |status| {
        if !err.is_null() {
            unsafe { *err = status };
        }
        status
    };
    if params.is_null() || input.is_null() || output.is_null() {
        return set_err(AcStatus::NullArgument);
    }
    // temp is accepted for ABI symmetry but unused; validate it if present.
    if !temp.is_null() {
        let temp_buf = unsafe { &*temp };
        if let Err(e) = validate_buffer(temp_buf, "temp") {
            return set_err(e);
        }
    }
    let params = unsafe { &*params };
    let in_buf = unsafe { &*input };
    let out_buf = unsafe { &*output };

    let in_info = match validate_buffer(in_buf, "input") {
        Ok(i) => i,
        Err(e) => return set_err(e),
    };
    let mut out_info = match validate_buffer(out_buf, "output") {
        Ok(i) => i,
        Err(e) => return set_err(e),
    };
    if in_buf.depth != out_buf.depth {
        return set_err(AcStatus::UnsupportedDepth);
    }
    if let Err(e) = check_no_alias(&in_info, &out_info) {
        return set_err(e);
    }

    // Panic containment: never unwind across the FFI boundary.
    let result = catch_unwind(AssertUnwindSafe(|| {
        dispatch(params, &in_info, &mut out_info)
    }));

    match result {
        Ok(Ok(())) => set_err(AcStatus::Ok),
        Ok(Err(e)) => set_err(e),
        Err(_) => set_err(AcStatus::Panic),
    }
}
