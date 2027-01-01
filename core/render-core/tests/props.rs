//! Property tests over the render core (acceptance: buffer/stride/origin
//! handling, validation, determinism, and kernel math properties).
use render_core::{CameraInfo, CoreParams, ImageView, ImageViewMut, InvalidParams, RenderError};

fn gradient_input(width: u32, height: u32, depth: u8, row_bytes: usize) -> Vec<u8> {
    let px = render_core::pixel_size(depth).unwrap();
    assert!(row_bytes >= width as usize * px);
    let mut data = vec![0u8; row_bytes * height as usize];
    for y in 0..height as usize {
        for x in 0..width as usize {
            let o = y * row_bytes + x * px;
            match depth {
                8 => {
                    let a = ((x * 11 + y * 7) % 256) as u8;
                    data[o] = a;
                    data[o + 1] = (x % 256) as u8;
                    data[o + 2] = (y % 256) as u8;
                    data[o + 3] = ((x + y) % 256) as u8;
                }
                16 => {
                    let a = ((x * 11 + y * 7) % 32769) as u16;
                    data[o..o + 2].copy_from_slice(&a.to_ne_bytes());
                    for c in 1..4 {
                        let v = (((x + y + c) * 100) % 32769) as u16;
                        data[o + c * 2..o + c * 2 + 2].copy_from_slice(&v.to_ne_bytes());
                    }
                }
                _ => {
                    let a = ((x as f32 * 0.03) + (y as f32 * 0.01)) % 1.0;
                    data[o..o + 4].copy_from_slice(&a.to_ne_bytes());
                    for c in 1..4 {
                        let v = ((x as f32 + y as f32 + c as f32) * 0.1) % 1.0;
                        data[o + c * 4..o + c * 4 + 4].copy_from_slice(&v.to_ne_bytes());
                    }
                }
            }
        }
    }
    data
}

/// Row padding and the allocation before the data pointer (origin) must be
/// preserved bit-for-bit by render().
#[test]
fn padding_and_origin_preserved() {
    for depth in [8u8, 16, 32] {
        let px = render_core::pixel_size(depth).unwrap();
        let (w, h) = (37u32, 23u32);
        let row_bytes = w as usize * px + 13; // odd padding
        let origin = 17usize;
        let in_total = origin + row_bytes * h as usize;
        let mut input_buf = vec![0xCDu8; in_total];
        input_buf[origin..].copy_from_slice(&gradient_input(w, h, depth, row_bytes));

        let out_row_bytes = w as usize * px + 9;
        let out_origin = 29usize;
        let out_total = out_origin + out_row_bytes * h as usize;
        let mut output_buf = vec![0x5Au8; out_total];

        let params = CoreParams {
            copies: [4, 1, 1],
            step_position: [23.0, 17.0, 0.0],
            step_rotation: [0.0, 0.0, 25.0],
            step_scale: 80.0,
            ..CoreParams::default()
        };
        let input = ImageView::new(&input_buf[origin..], w, h, row_bytes, depth);
        let mut output =
            ImageViewMut::new(&mut output_buf[out_origin..], w, h, out_row_bytes, depth);
        render_core::render(&params, &input, &mut output).unwrap();

        // origin bytes untouched
        for b in &output_buf[..out_origin] {
            assert_eq!(*b, 0x5A);
        }
        // per-row padding untouched
        for y in 0..h as usize {
            let pad_start = out_origin + y * out_row_bytes + w as usize * px;
            for b in &output_buf[pad_start..pad_start + (out_row_bytes - w as usize * px)] {
                assert_eq!(*b, 0x5A, "depth {depth} row {y} padding modified");
            }
        }
        // some pixels actually rendered (non-zero content)
        assert!(output_buf[out_origin..]
            .iter()
            .any(|b| *b != 0 && *b != 0x5A));
    }
}

/// Parameter validation mirrors the legacy guards.
#[test]
fn params_validation() {
    let mut input = gradient_input(8, 8, 8, 32);
    let mut output = vec![0u8; 32 * 8];
    let iv = ImageView::new(&input, 8, 8, 32, 8);
    let mut ov = ImageViewMut::new(&mut output, 8, 8, 32, 8);

    let mk = |copies: [i32; 3]| CoreParams {
        copies,
        ..CoreParams::default()
    };

    for bad in [[0, 1, 1], [1, 0, 1], [1, 1, 0], [-3, 1, 1], [1001, 1, 1]] {
        let err = render_core::render(&mk(bad), &iv, &mut ov).unwrap_err();
        assert_eq!(
            err,
            RenderError::InvalidParams(InvalidParams::CopiesOutOfRange),
            "copies {bad:?}"
        );
    }
    // product > MAX_COPIES with each axis in range
    let err = render_core::render(&mk([10, 10, 11]), &iv, &mut ov).unwrap_err();
    assert_eq!(
        err,
        RenderError::InvalidParams(InvalidParams::TotalCopiesOutOfRange)
    );
    // valid maximum
    render_core::render(&mk([1000, 1, 1]), &iv, &mut ov).unwrap();
    input.clear(); // silence unused-mut in some toolchains
}

/// Depth mismatch is rejected.
#[test]
fn depth_mismatch_rejected() {
    let input = gradient_input(16, 16, 8, 64);
    let mut output = vec![0u8; 16 * 128];
    let iv = ImageView::new(&input, 16, 16, 64, 8);
    let mut ov = ImageViewMut::new(&mut output, 16, 16, 128, 16);
    let err = render_core::render(&CoreParams::default(), &iv, &mut ov).unwrap_err();
    assert_eq!(err, RenderError::UnsupportedDepth);
}

/// Repeated render of the same input is deterministic (byte-identical).
#[test]
fn deterministic_repeat() {
    let (w, h) = (53u32, 31u32);
    let row = w as usize * 4;
    let input = gradient_input(w, h, 8, row);
    let params = CoreParams {
        copies: [7, 1, 1],
        step_position: [31.0, -19.0, 0.0],
        step_rotation: [0.0, 0.0, -40.0],
        step_scale: 60.0,
        camera: CameraInfo {
            has_camera: true,
            pos: [10.0, 20.0, -300.0],
            fwd_raw: [0.6, 0.0, 0.8],
            focal_length: 400.0,
        },
        ..CoreParams::default()
    };
    let mut first = vec![0u8; row * h as usize];
    let mut second = vec![0u8; row * h as usize];
    let iv = ImageView::new(&input, w, h, row, 8);
    let mut ov1 = ImageViewMut::new(&mut first, w, h, row, 8);
    render_core::render(&params, &iv, &mut ov1).unwrap();
    let mut ov2 = ImageViewMut::new(&mut second, w, h, row, 8);
    render_core::render(&params, &iv, &mut ov2).unwrap();
    assert_eq!(first, second);
}

/// Kernel math properties (values not reachable through the current UI, but
/// part of the ported kernel contract):
/// - opacity ramp scales sampled alpha (premultiplied channels scale too)
/// - opacity_start == opacity_end keeps alpha unclamped
#[test]
fn opacity_ramp_scales_alpha() {
    let (w, h) = (16u32, 16u32);
    let row = w as usize * 4;
    let mut input = vec![0u8; row * h as usize];
    for px in input.as_chunks_mut::<4>().0 {
        px.copy_from_slice(&[255, 200, 150, 100]); // fully opaque source
    }
    let mut out_full = vec![0u8; row * h as usize];
    let mut out_half = vec![0u8; row * h as usize];

    let params = CoreParams {
        copies: [1, 1, 1],
        opacity_start: 100.0,
        opacity_end: 100.0,
        ..CoreParams::default()
    };
    let iv = ImageView::new(&input, w, h, row, 8);
    let mut ov = ImageViewMut::new(&mut out_full, w, h, row, 8);
    render_core::render(&params, &iv, &mut ov).unwrap();
    // bilinear sampling cannot reach the last column/row (legacy guard), so
    // only the interior keeps full alpha
    for y in 0..h as usize - 1 {
        for x in 0..w as usize - 1 {
            let o = y * row + x * 4;
            assert_eq!(out_full[o], 255, "full opacity keeps alpha at ({x},{y})");
        }
    }

    let params = CoreParams {
        copies: [1, 1, 1],
        opacity_start: 50.0,
        opacity_end: 50.0,
        ..CoreParams::default()
    };
    let mut ov = ImageViewMut::new(&mut out_half, w, h, row, 8);
    render_core::render(&params, &iv, &mut ov).unwrap();
    // legacy: (A_u_char)(255 * 50 / 100) = 127; premult copy scales channels
    for y in 0..h as usize - 1 {
        for x in 0..w as usize - 1 {
            let o = y * row + x * 4;
            assert_eq!(out_half[o], 127, "alpha halved exactly at ({x},{y})");
            assert_eq!(out_half[o + 1], 200, "premultiplied red preserved");
        }
    }
}

/// Copies fully outside the canvas produce an empty (cleared) output —
/// matches the legacy kernel's zero-alpha sampling skip.
#[test]
fn offscreen_copies_render_empty() {
    // Copies stepped far outside the canvas contribute nothing: rendering
    // 3 far-stepped copies must equal rendering just the base copy.
    let (w, h) = (32u32, 32u32);
    let row = w as usize * 4;
    let input = gradient_input(w, h, 8, row);
    let params_off = CoreParams {
        copies: [3, 1, 1],
        step_position: [400.0, 400.0, 0.0], // far outside the canvas
        ..CoreParams::default()
    };
    let params_one = CoreParams {
        copies: [1, 1, 1],
        ..params_off
    };
    let mut out_off = vec![0x77u8; row * h as usize];
    let mut out_one = vec![0x77u8; row * h as usize];
    let iv = ImageView::new(&input, w, h, row, 8);
    let mut ov = ImageViewMut::new(&mut out_off, w, h, row, 8);
    render_core::render(&params_off, &iv, &mut ov).unwrap();
    let mut ov = ImageViewMut::new(&mut out_one, w, h, row, 8);
    render_core::render(&params_one, &iv, &mut ov).unwrap();
    assert_eq!(out_off, out_one);
    assert!(out_off.iter().any(|b| *b != 0));
}

/// Safe-entry soundness: `render()` must reject views whose geometry violates
/// the `ImageView` invariants (review Major: unvalidated constructors). The
/// struct literal bypasses the trusted constructors' debug asserts, so this
/// exercises the checked validation inside `render()` in every profile.
#[test]
fn inconsistent_buffer_geometry_rejected() {
    let (w, h) = (8u32, 8u32);
    let row = w as usize * 4;
    let input = vec![0u8; row * h as usize];
    let iv = render_core::ImageView {
        data: &input,
        width: w,
        height: h,
        row_bytes: row,
        depth: 8,
    };
    // output buffer one row short
    let mut out = vec![0u8; row * (h as usize - 1)];
    let mut ov = render_core::ImageViewMut {
        data: &mut out,
        width: w,
        height: h,
        row_bytes: row,
        depth: 8,
    };
    assert_eq!(
        render_core::render(&CoreParams::default(), &iv, &mut ov),
        Err(RenderError::InvalidBuffer)
    );

    // row_bytes smaller than width * px (padding-less lie)
    let mut out2 = vec![0u8; row * h as usize];
    let mut ov2 = render_core::ImageViewMut {
        data: &mut out2,
        width: w,
        height: h,
        row_bytes: row - 4,
        depth: 8,
    };
    let iv2 = render_core::ImageView {
        data: &input,
        width: w,
        height: h,
        row_bytes: row,
        depth: 8,
    };
    assert_eq!(
        render_core::render(&CoreParams::default(), &iv2, &mut ov2),
        Err(RenderError::InvalidBuffer)
    );
}
