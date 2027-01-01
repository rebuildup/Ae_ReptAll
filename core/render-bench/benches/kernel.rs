//! Criterion bench: Rust render-core vs the legacy C++ ref harness
//! (`reptall_ref_render_frame`, cc-built at -O2 with -ffp-contract=off),
//! same inputs, SUPERVISION.md 5.4.
//!
//! Scenarios (major loads pre-selected from Issue #4 固有仕様: 多数コピー重なり,
//! 画面外コピー, 単一; 1080p and 4K):
//!   - 1080p_light:  1 copy, defaults (single copy, full canvas)
//!   - 1080p_heavy: 10 copies, step (37,23,0) — overlapping copies, full canvas
//!   - 4k_light:    1 copy, defaults
//!   - 4k_heavy:   10 copies, step (37,23,0)
//!   - 4k_offscreen: 10 copies, step (600,300,0) — most copies culled by bbox
//! Run: cargo bench -p render-bench (results archived to verify/bench/).

use std::time::Duration;

use criterion::{criterion_group, criterion_main, Bencher, BenchmarkId, Criterion, Throughput};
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

fn core_params(copies: i32, step: (f64, f64)) -> CoreParams {
    CoreParams {
        copies: [copies, 1, 1],
        step_position: [step.0, step.1, 0.0],
        ..CoreParams::default()
    }
}

fn ref_params(copies: i32, step: (f64, f64)) -> RefParams {
    RefParams {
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
    }
}

struct Buf {
    data: Vec<u8>,
    row_bytes: usize,
    width: usize,
    height: usize,
}

fn make_buf(width: usize, height: usize, depth: u8, seed: u32) -> Buf {
    let px = render_core::pixel_size(depth).unwrap();
    let row_bytes = width * px; // tight stride for bench buffers
    let mut data = vec![0u8; row_bytes * height];
    unsafe {
        reptall_ref_generate(
            data.as_mut_ptr(),
            row_bytes as i64,
            width as i64,
            height as i64,
            depth as i32,
            0,
            seed,
        );
    }
    Buf {
        data,
        row_bytes,
        width,
        height,
    }
}

fn bench_scenario(
    c: &mut Criterion,
    name: &str,
    width: usize,
    height: usize,
    copies: i32,
    step: (f64, f64),
) {
    let mut group = c.benchmark_group(name);
    group
        .warm_up_time(Duration::from_millis(500))
        .measurement_time(Duration::from_secs(8))
        .sample_size(10);
    group.throughput(Throughput::Bytes((width * height) as u64 * 4));

    let input = make_buf(width, height, 8, 0xBEEF01);
    let cp = core_params(copies, step);
    let rp = ref_params(copies, step);

    group.bench_with_input(
        BenchmarkId::new("rust_core", ""),
        &(),
        |b: &mut Bencher, _| {
            b.iter_batched(
                || vec![0u8; input.data.len()],
                |mut out| {
                    let iv = ImageView::new(
                        &input.data,
                        input.width as u32,
                        input.height as u32,
                        input.row_bytes,
                        8,
                    );
                    let mut ov = ImageViewMut::new(
                        &mut out[..],
                        input.width as u32,
                        input.height as u32,
                        input.row_bytes,
                        8,
                    );
                    render_core::render(&cp, &iv, &mut ov).unwrap();
                },
                criterion::BatchSize::LargeInput,
            )
        },
    );

    group.bench_with_input(
        BenchmarkId::new("ref_harness", ""),
        &(),
        |b: &mut Bencher, _| {
            b.iter_batched(
                || vec![0u8; input.data.len()],
                |mut out| {
                    let rp = rp;
                    unsafe {
                        reptall_ref_render_frame(
                            &rp,
                            input.data.as_ptr() as *mut u8,
                            input.row_bytes as i64,
                            out.as_mut_ptr(),
                            input.row_bytes as i64,
                            input.width as i64,
                            input.height as i64,
                            8,
                        );
                    }
                },
                criterion::BatchSize::LargeInput,
            )
        },
    );

    group.finish();
}

fn bench_kernel(c: &mut Criterion) {
    bench_scenario(c, "1080p_light", 1920, 1080, 1, (0.0, 0.0));
    bench_scenario(c, "1080p_heavy", 1920, 1080, 10, (37.0, 23.0));
    bench_scenario(c, "4k_light", 3840, 2160, 1, (0.0, 0.0));
    bench_scenario(c, "4k_heavy", 3840, 2160, 10, (37.0, 23.0));
    bench_scenario(c, "4k_offscreen", 3840, 2160, 10, (600.0, 300.0));
}

criterion_group! {
    name = benches;
    config = Criterion::default();
    targets = bench_kernel
}
criterion_main!(benches);
