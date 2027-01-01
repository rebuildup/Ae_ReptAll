//! Peak-memory measurement for the bench scenarios (independent review,
//! Minor-5; SUPERVISION 5.4 asked for peak memory alongside the timings).
//!
//! Renders one scenario N times in THIS process so `/usr/bin/time -v` (or an
//! equivalent) captures the steady peak RSS of the render path only:
//!
//!   /usr/bin/time -v ./memcheck <scenario> <rust|ref> [iterations] 2> log
//!
//! The scenarios are the same five the criterion bench runs
//! (benches/kernel.rs); peak RSS is a process-wide figure, so each
//! scenario/implementation pair must be measured in its own process.

use std::process::exit;

use render_core::{CoreParams, ImageView, ImageViewMut};

#[repr(C)]
#[derive(Clone, Copy)]
struct RefParams {
    copies_x: i32,
    step_x: f64,
    step_y: f64,
    step_z: f64,
    step_rot_x: f64,
    step_rot_y: f64,
    step_rot_z: f64,
    step_scale: f64,
    has_camera: i32,
    cam_pos: [f64; 3],
    cam_fwd_raw: [f64; 3],
    focal_length: f64,
    opacity_start: f64,
    opacity_end: f64,
}

extern "C" {
    fn reptall_ref_render_frame(
        p: *const RefParams,
        input_data: *mut u8,
        in_rowbytes: i64,
        output_data: *mut u8,
        out_rowbytes: i64,
        width: i64,
        height: i64,
        depth: i32,
    ) -> i32;
    fn reptall_ref_generate(
        data: *mut u8,
        rowbytes: i64,
        width: i64,
        height: i64,
        depth: i32,
        pattern_id: i32,
        seed: u32,
    );
}

/// Bench scenario (mirrors benches/kernel.rs).
struct Scenario {
    name: &'static str,
    width: usize,
    height: usize,
    copies: i32,
    step_x: f64,
    step_y: f64,
}

const SCENARIOS: [Scenario; 5] = [
    Scenario {
        name: "1080p_light",
        width: 1920,
        height: 1080,
        copies: 1,
        step_x: 0.0,
        step_y: 0.0,
    },
    Scenario {
        name: "1080p_heavy",
        width: 1920,
        height: 1080,
        copies: 10,
        step_x: 37.0,
        step_y: 23.0,
    },
    Scenario {
        name: "4k_light",
        width: 3840,
        height: 2160,
        copies: 1,
        step_x: 0.0,
        step_y: 0.0,
    },
    Scenario {
        name: "4k_heavy",
        width: 3840,
        height: 2160,
        copies: 10,
        step_x: 37.0,
        step_y: 23.0,
    },
    Scenario {
        name: "4k_offscreen",
        width: 3840,
        height: 2160,
        copies: 10,
        step_x: 600.0,
        step_y: 300.0,
    },
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!(
            "usage: memcheck <scenario> <rust|ref> [iterations]  \
             (scenarios: {})",
            SCENARIOS
                .iter()
                .map(|s| s.name)
                .collect::<Vec<_>>()
                .join(", ")
        );
        exit(64);
    }
    let scenario = &args[0];
    let implementation = &args[1];
    let iterations: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(30);

    let Some(sc) = SCENARIOS.iter().find(|s| s.name == scenario) else {
        eprintln!("memcheck: unknown scenario {scenario}");
        exit(64);
    };
    let (width, height, copies, step) = (sc.width, sc.height, sc.copies, (sc.step_x, sc.step_y));

    let px = render_core::pixel_size(8).unwrap();
    let row_bytes = width * px; // tight stride, same as the criterion bench
    let mut input = vec![0u8; row_bytes * height];
    unsafe {
        reptall_ref_generate(
            input.as_mut_ptr(),
            row_bytes as i64,
            width as i64,
            height as i64,
            8,
            0,
            0xBEEF01,
        );
    }
    let mut output = vec![0u8; row_bytes * height];

    // Render `iterations` frames; the peak RSS of the process is what
    // /usr/bin/time reports. Keep a checksum so outputs are consumed.
    let mut checksum: u64 = 0;
    for i in 0..iterations {
        output.iter_mut().for_each(|b| *b = 0);
        match implementation.as_str() {
            "rust" => {
                let cp = CoreParams {
                    copies: [copies, 1, 1],
                    step_position: [step.0, step.1, 0.0],
                    ..CoreParams::default()
                };
                let iv = ImageView::new(&input, width as u32, height as u32, row_bytes, 8);
                let mut ov =
                    ImageViewMut::new(&mut output, width as u32, height as u32, row_bytes, 8);
                render_core::render(&cp, &iv, &mut ov)
                    .unwrap_or_else(|e| panic!("memcheck: render failed: {e}"));
            }
            "ref" => {
                let rp = RefParams {
                    copies_x: copies,
                    step_x: step.0,
                    step_y: step.1,
                    step_z: 0.0,
                    step_rot_x: 0.0,
                    step_rot_y: 0.0,
                    step_rot_z: 0.0,
                    step_scale: 100.0,
                    has_camera: 0,
                    cam_pos: [0.0; 3],
                    cam_fwd_raw: [0.0; 3],
                    focal_length: 0.0,
                    opacity_start: 100.0,
                    opacity_end: 100.0,
                };
                let rc = unsafe {
                    reptall_ref_render_frame(
                        &rp,
                        input.as_ptr() as *mut u8,
                        row_bytes as i64,
                        output.as_mut_ptr(),
                        row_bytes as i64,
                        width as i64,
                        height as i64,
                        8,
                    )
                };
                if rc != 0 {
                    panic!("memcheck: ref render failed: {rc}");
                }
            }
            other => {
                eprintln!("memcheck: unknown implementation {other}");
                exit(64);
            }
        }
        // Consume the output so nothing can be elided.
        checksum = checksum
            .wrapping_mul(31)
            .wrapping_add(output[i % output.len()] as u64);
    }
    println!("memcheck: {scenario} {implementation} x{iterations} done (checksum {checksum})");
}
