//! Panic-injection test for the catch_unwind boundary (requires the
//! `panic-injection` feature; CI runs `cargo test --workspace --all-features`).
//!
//! A panic raised inside the kernel dispatch must surface as
//! `AcStatus::Panic` and never unwind across the FFI boundary.

#![cfg(feature = "panic-injection")]

use std::ptr;

use render_ffi::{reptall_render_frame, AcBuffer, AcParams, AcStatus};

#[test]
fn kernel_panic_is_contained() {
    let (w, h) = (8u32, 8u32);
    let row = w as usize * 4;
    let mut input = vec![1u8; row * h as usize];
    let mut output = vec![0u8; row * h as usize];
    let mut p = AcParams {
        copies: [1, 1, 1],
        base_position: [0.0; 3],
        base_rotation: [0.0; 3],
        base_scale: 100.0,
        step_position: [0.0; 3],
        step_rotation: [0.0; 3],
        step_scale: 100.0,
        opacity_start: 100.0,
        opacity_end: 100.0,
        has_camera: 1234567, // injection trigger (see render-ffi dispatch)
        camera_pos: [0.0; 3],
        camera_fwd_raw: [0.0; 3],
        focal_length: 0.0,
    };
    let _ = &mut p;
    let inb = AcBuffer {
        ptr: input.as_mut_ptr(),
        geom: render_ffi::AcGeometry {
            width: w,
            height: h,
            row_bytes: row,
        },
        depth: 8,
    };
    let mut outb = AcBuffer {
        ptr: output.as_mut_ptr(),
        geom: render_ffi::AcGeometry {
            width: w,
            height: h,
            row_bytes: row,
        },
        depth: 8,
    };
    let mut err = AcStatus::Ok;
    let status = unsafe {
        reptall_render_frame(
            &p as *const AcParams,
            &inb as *const AcBuffer,
            &mut outb as *mut AcBuffer,
            ptr::null_mut(),
            &mut err,
        )
    };
    assert_eq!(status, AcStatus::Panic);
    assert_eq!(err, AcStatus::Panic);
}
