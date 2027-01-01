//! FFI boundary tests (SUPERVISION 5.2): failure injection (null / short
//! buffer / huge values / misalignment / aliasing / depth), status reporting,
//! and concurrency through the C ABI. Golden equivalence through the FFI is
//! smoke-checked on one case; the full matrix runs in render-core.

use std::ptr;

use render_ffi::{reptall_render_frame, AcBuffer, AcGeometry, AcParams, AcStatus};

fn geom(w: u32, h: u32, row_bytes: usize) -> AcGeometry {
    AcGeometry {
        width: w,
        height: h,
        row_bytes,
    }
}

fn buf<'a>(data: &'a mut [u8], w: u32, h: u32, row_bytes: usize, depth: u8) -> AcBuffer {
    AcBuffer {
        ptr: data.as_mut_ptr(),
        geom: geom(w, h, row_bytes),
        depth,
    }
}

fn default_params() -> AcParams {
    AcParams {
        copies: [3, 1, 1],
        base_position: [0.0; 3],
        base_rotation: [0.0; 3],
        base_scale: 100.0,
        step_position: [20.0, 10.0, 0.0],
        step_rotation: [0.0; 3],
        step_scale: 100.0,
        opacity_start: 100.0,
        opacity_end: 100.0,
        has_camera: 0,
        camera_pos: [0.0; 3],
        camera_fwd_raw: [0.0; 3],
        focal_length: 0.0,
    }
}

fn render_ffi(params: &AcParams, inb: &AcBuffer, outb: &mut AcBuffer) -> (AcStatus, AcStatus) {
    let mut err = AcStatus::Ok;
    let status = unsafe {
        reptall_render_frame(
            params as *const AcParams,
            inb as *const AcBuffer,
            outb as *mut AcBuffer,
            ptr::null_mut(),
            &mut err,
        )
    };
    (status, err)
}

#[test]
fn ok_path_reports_zero_status() {
    let (w, h) = (16u32, 16u32);
    let row = w as usize * 4;
    let mut input = vec![128u8; row * h as usize];
    let mut output = vec![0u8; row * h as usize];
    let p = default_params();
    let inb = buf(&mut input, w, h, row, 8);
    let mut outb = buf(&mut output, w, h, row, 8);
    let (status, err) = render_ffi(&p, &inb, &mut outb);
    assert_eq!(status, AcStatus::Ok);
    assert_eq!(err, AcStatus::Ok);
    assert!(output.iter().any(|b| *b != 0));
}

#[test]
fn null_arguments_rejected() {
    let (w, h) = (8u32, 8u32);
    let row = w as usize * 4;
    let mut input = vec![1u8; row * h as usize];
    let mut output = vec![0u8; row * h as usize];
    let p = default_params();
    let inb = buf(&mut input, w, h, row, 8);
    let mut outb = buf(&mut output, w, h, row, 8);
    let mut err = AcStatus::Ok;

    let s = unsafe {
        reptall_render_frame(
            ptr::null(),
            &inb as *const AcBuffer,
            &mut outb as *mut AcBuffer,
            ptr::null_mut(),
            &mut err,
        )
    };
    assert_eq!((s, err), (AcStatus::NullArgument, AcStatus::NullArgument));
    let s = unsafe {
        reptall_render_frame(
            &p as *const AcParams,
            ptr::null(),
            &mut outb as *mut AcBuffer,
            ptr::null_mut(),
            &mut err,
        )
    };
    assert_eq!(s, AcStatus::NullArgument);
    let s = unsafe {
        reptall_render_frame(
            &p as *const AcParams,
            &inb as *const AcBuffer,
            ptr::null_mut(),
            ptr::null_mut(),
            &mut err,
        )
    };
    assert_eq!(s, AcStatus::NullArgument);
    // err == NULL must not crash and still returns the status
    let s = unsafe {
        reptall_render_frame(
            ptr::null(),
            &inb as *const AcBuffer,
            &mut outb as *mut AcBuffer,
            ptr::null_mut(),
            ptr::null_mut(),
        )
    };
    assert_eq!(s, AcStatus::NullArgument);
}

#[test]
fn short_buffer_rejected() {
    let mut input = vec![1u8; 8 * 4 * 8];
    let mut output = vec![0u8; 8 * 4 * 8];
    let p = default_params();
    let mut err = AcStatus::Ok;
    // row_bytes < width * pixel_size
    let inb = buf(&mut input, 8, 8, 8 * 4 - 1, 8);
    let mut outb = buf(&mut output, 8, 8, 8 * 4, 8);
    let s = unsafe { reptall_render_frame(&p, &inb, &mut outb, ptr::null_mut(), &mut err) };
    assert_eq!(
        (s, err),
        (AcStatus::BufferTooSmall, AcStatus::BufferTooSmall)
    );

    let inb = buf(&mut input, 8, 8, 8 * 4, 8);
    let mut outb = buf(&mut output, 8, 8, 7, 8);
    let s = unsafe { reptall_render_frame(&p, &inb, &mut outb, ptr::null_mut(), &mut err) };
    assert_eq!(s, AcStatus::BufferTooSmall);
}

#[test]
fn invalid_geometry_rejected() {
    let mut input = vec![1u8; 64];
    let mut output = vec![0u8; 64];
    let p = default_params();
    let mut err = AcStatus::Ok;
    let inb = buf(&mut input, 0, 8, 32, 8);
    let mut outb = buf(&mut output, 8, 8, 32, 8);
    let s = unsafe { reptall_render_frame(&p, &inb, &mut outb, ptr::null_mut(), &mut err) };
    assert_eq!(s, AcStatus::InvalidGeometry);

    let inb = buf(&mut input, 8, 8, 32, 8);
    let mut outb = buf(&mut output, 8, 0, 32, 8);
    let s = unsafe { reptall_render_frame(&p, &inb, &mut outb, ptr::null_mut(), &mut err) };
    assert_eq!(s, AcStatus::InvalidGeometry);
}

#[test]
fn overflow_rejected() {
    let mut input = vec![1u8; 64];
    let mut output = vec![0u8; 64];
    let p = default_params();
    let mut err = AcStatus::Ok;
    // row_bytes * height overflows u64 (validation rejects before any deref;
    // the output buffer keeps a sane geometry so the alias check is not reached)
    let inb = buf(&mut input, u32::MAX, u32::MAX, usize::MAX, 8);
    let mut outb = buf(&mut output, 8, 8, 32, 8);
    let s = unsafe { reptall_render_frame(&p, &inb, &mut outb, ptr::null_mut(), &mut err) };
    assert_eq!(s, AcStatus::Overflow);
    // SAFETY note: no pointer was dereferenced (validation failed first).
}

#[test]
fn misaligned_rejected() {
    // 16bpp buffer at odd address
    let mut backing = vec![0u8; 8 * 8 * 8 + 2];
    let mut input_slice = &mut backing[1..];
    let inb = buf(&mut input_slice, 8, 8, 8 * 8, 16);
    let mut output = vec![0u8; 8 * 8 * 8];
    let mut outb = buf(&mut output, 8, 8, 8 * 8, 16);
    let p = default_params();
    let mut err = AcStatus::Ok;
    let s = unsafe { reptall_render_frame(&p, &inb, &mut outb, ptr::null_mut(), &mut err) };
    assert_eq!((s, err), (AcStatus::Misaligned, AcStatus::Misaligned));

    // 32bpp at 2-mod-4 address
    let mut backing2 = vec![0u8; 8 * 8 * 16 + 4];
    let mut input_slice2 = &mut backing2[2..];
    let mut output2 = vec![0u8; 8 * 8 * 16];
    let inb = buf(&mut input_slice2, 8, 8, 8 * 16, 32);
    let mut outb = buf(&mut output2, 8, 8, 8 * 16, 32);
    let mut err = AcStatus::Ok;
    let s = unsafe { reptall_render_frame(&p, &inb, &mut outb, ptr::null_mut(), &mut err) };
    assert_eq!(s, AcStatus::Misaligned);
}

#[test]
fn aliased_buffers_rejected() {
    let mut shared = vec![0u8; 8 * 8 * 4];
    let inb = buf(&mut shared, 8, 8, 8 * 4, 8);
    let mut outb = buf(&mut shared, 8, 8, 8 * 4, 8);
    let p = default_params();
    let mut err = AcStatus::Ok;
    let s = unsafe { reptall_render_frame(&p, &inb, &mut outb, ptr::null_mut(), &mut err) };
    assert_eq!((s, err), (AcStatus::Aliased, AcStatus::Aliased));

    // overlapping (not identical) ranges also count as aliased
    let mut backing = vec![0u8; 8 * 8 * 4 + 16];
    let inb = buf(&mut backing[0..], 8, 8, 8 * 4, 8);
    let mut outb = buf(&mut backing[8..], 8, 8, 8 * 4, 8);
    let s = unsafe { reptall_render_frame(&p, &inb, &mut outb, ptr::null_mut(), &mut err) };
    assert_eq!(s, AcStatus::Aliased);
}

#[test]
fn unsupported_depth_rejected() {
    let mut input = vec![1u8; 64];
    let mut output = vec![0u8; 64];
    let p = default_params();
    let mut err = AcStatus::Ok;
    let inb = buf(&mut input, 8, 8, 32, 12);
    let mut outb = buf(&mut output, 8, 8, 32, 12);
    let s = unsafe { reptall_render_frame(&p, &inb, &mut outb, ptr::null_mut(), &mut err) };
    assert_eq!(s, AcStatus::UnsupportedDepth);

    // input/output depth mismatch
    let inb = buf(&mut input, 8, 8, 32, 8);
    let mut outb = buf(&mut output, 8, 8, 64, 16);
    let s = unsafe { reptall_render_frame(&p, &inb, &mut outb, ptr::null_mut(), &mut err) };
    assert_eq!(s, AcStatus::UnsupportedDepth);
}

#[test]
fn invalid_params_reported_internal() {
    // The host validates ranges before calling (legacy PF_Err_BAD_CALLBACK_PARAM);
    // the FFI maps core param failures to Internal. Buffers must match the
    // claimed geometry (row_bytes * height) or the alias check (which runs
    // before dispatch) may reject adjacent allocations first.
    let mut input = vec![1u8; 8 * 32];
    let mut output = vec![0u8; 8 * 32];
    let mut p = default_params();
    p.copies = [0, 1, 1];
    let inb = buf(&mut input, 8, 8, 32, 8);
    let mut outb = buf(&mut output, 8, 8, 32, 8);
    let (s, err) = render_ffi(&p, &inb, &mut outb);
    assert_eq!((s, err), (AcStatus::Internal, AcStatus::Internal));
}

#[test]
fn padded_stride_preserved_through_ffi() {
    let (w, h) = (17u32, 9u32);
    let px = 4usize;
    let row = w as usize * px + 5;
    let origin = 11usize;
    let mut input_buf = vec![0u8; origin + row * h as usize];
    for y in 0..h as usize {
        for x in 0..w as usize {
            let o = origin + y * row + x * px;
            input_buf[o..o + px].copy_from_slice(&[255, (x % 256) as u8, (y % 256) as u8, 7]);
        }
    }
    let mut output_buf = vec![0xEEu8; origin + row * h as usize];
    let p = default_params();
    let inb = buf(&mut input_buf[origin..], w, h, row, 8);
    let mut outb = buf(&mut output_buf[origin..], w, h, row, 8);
    let (s, _) = render_ffi(&p, &inb, &mut outb);
    assert_eq!(s, AcStatus::Ok);
    for b in &output_buf[..origin] {
        assert_eq!(*b, 0xEE);
    }
    for y in 0..h as usize {
        let pad = origin + y * row + w as usize * px;
        for b in &output_buf[pad..pad + (row - w as usize * px)] {
            assert_eq!(*b, 0xEE, "padding byte modified");
        }
    }
}

#[test]
fn ffi_concurrent_calls() {
    let (w, h) = (64u32, 64u32);
    let row = w as usize * 4;
    let input: Vec<u8> = (0..row * h as usize).map(|i| (i % 251) as u8).collect();
    let p = default_params();
    let outputs: Vec<Vec<u8>> = std::thread::scope(|s| {
        (0..6)
            .map(|_| {
                let input = input.clone();
                let p = p;
                s.spawn(move || {
                    let mut input = input;
                    let mut out = vec![0u8; input.len()];
                    let inb = buf(&mut input, w, h, row, 8);
                    let mut outb = buf(&mut out, w, h, row, 8);
                    let (status, _) = render_ffi(&p, &inb, &mut outb);
                    assert_eq!(status, AcStatus::Ok);
                    out
                })
            })
            .map(|h| h.join().unwrap())
            .collect()
    });
    for out in &outputs[1..] {
        assert_eq!(out, &outputs[0]);
    }
}

/// Smoke: golden case renders byte-identically through the C ABI too.
#[test]
fn golden_smoke_through_ffi() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .unwrap();
    let dir = root.join("verify/golden/cases/multi_overlap__d8");
    let spec = std::fs::read_to_string(dir.join("spec.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&spec).unwrap();
    let w = v["width"].as_u64().unwrap() as u32;
    let h = v["height"].as_u64().unwrap() as u32;
    let in_rb = v["in_row_bytes"].as_u64().unwrap() as usize;
    let out_rb = v["out_row_bytes"].as_u64().unwrap() as usize;
    let in_org = v["in_origin"].as_u64().unwrap() as usize;
    let out_org = v["out_origin"].as_u64().unwrap() as usize;
    let p = &v["params"];
    let params = AcParams {
        copies: [p["copies_x"].as_i64().unwrap() as i32, 1, 1],
        base_position: [0.0; 3],
        base_rotation: [0.0; 3],
        base_scale: 100.0,
        step_position: [
            p["step_x"].as_f64().unwrap(),
            p["step_y"].as_f64().unwrap(),
            p["step_z"].as_f64().unwrap(),
        ],
        step_rotation: [
            p["step_rot_x"].as_f64().unwrap(),
            p["step_rot_y"].as_f64().unwrap(),
            p["step_rot_z"].as_f64().unwrap(),
        ],
        step_scale: p["step_scale"].as_f64().unwrap(),
        opacity_start: 100.0,
        opacity_end: 100.0,
        has_camera: p["has_camera"].as_i64().unwrap() as i32,
        camera_pos: [
            p["cam_pos"][0].as_f64().unwrap(),
            p["cam_pos"][1].as_f64().unwrap(),
            p["cam_pos"][2].as_f64().unwrap(),
        ],
        camera_fwd_raw: [
            p["cam_fwd_raw"][0].as_f64().unwrap(),
            p["cam_fwd_raw"][1].as_f64().unwrap(),
            p["cam_fwd_raw"][2].as_f64().unwrap(),
        ],
        focal_length: p["focal_length"].as_f64().unwrap(),
    };
    let input_raw = std::fs::read(dir.join("input.raw")).unwrap();
    let expected_raw = std::fs::read(dir.join("expected.raw")).unwrap();
    let mut out_buf = expected_raw.clone();
    for y in 0..h as usize {
        for x in 0..w as usize {
            let o = out_org + y * out_rb + x * 4;
            out_buf[o..o + 4].fill(0xA5);
        }
    }
    let mut in_buf = input_raw.clone(); // mutable copy: AcBuffer.ptr is *mut u8
    let mut inb = buf(&mut in_buf[in_org..], w, h, in_rb, 8);
    let mut outb = buf(&mut out_buf[out_org..], w, h, out_rb, 8);
    let (s, err) = render_ffi(&params, &mut inb, &mut outb);
    assert_eq!((s, err), (AcStatus::Ok, AcStatus::Ok));
    assert_eq!(out_buf, expected_raw, "FFI golden smoke must be byte-exact");
}
