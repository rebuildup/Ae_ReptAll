//! Concurrency test (SUPERVISION 5.2): all public entry points are free of
//! global mutable state; concurrent renders of the same input into separate
//! outputs must produce byte-identical results.
use std::thread;

use render_core::{CameraInfo, CoreParams, ImageView, ImageViewMut};

fn gradient_input(width: u32, height: u32, row_bytes: usize) -> Vec<u8> {
    let px = 4usize;
    let mut data = vec![0u8; row_bytes * height as usize];
    for y in 0..height as usize {
        for x in 0..width as usize {
            let o = y * row_bytes + x * px;
            data[o] = ((x * 13 + y * 5) % 256) as u8;
            data[o + 1] = (x % 256) as u8;
            data[o + 2] = (y % 256) as u8;
            data[o + 3] = ((x + y) % 256) as u8;
        }
    }
    data
}

#[test]
fn concurrent_renders_identical() {
    let (w, h) = (97u32, 61u32);
    let row = w as usize * 4 + 8; // padded stride
    let input = gradient_input(w, h, row);
    let params = CoreParams {
        copies: [6, 1, 1],
        step_position: [40.0, -25.0, 0.0],
        step_rotation: [0.0, 0.0, 15.0],
        step_scale: 90.0,
        camera: CameraInfo {
            has_camera: true,
            pos: [5.0, 5.0, -200.0],
            fwd_raw: [0.6, 0.0, 0.8],
            focal_length: 300.0,
        },
        ..CoreParams::default()
    };

    let threads = 8;
    let results: Vec<Vec<u8>> = thread::scope(|s| {
        let mut handles = Vec::new();
        for _ in 0..threads {
            handles.push(s.spawn(|| {
                let mut out = vec![0u8; row * h as usize];
                let iv = ImageView::new(&input, w, h, row, 8);
                let mut ov = ImageViewMut::new(&mut out, w, h, row, 8);
                render_core::render(&params, &iv, &mut ov).unwrap();
                out
            }));
        }
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });

    for out in &results[1..] {
        assert_eq!(out, &results[0]);
    }
}
