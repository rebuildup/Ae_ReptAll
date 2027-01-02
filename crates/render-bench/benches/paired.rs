//! Paired (interleaved) A/B bench: Rust render-core vs the legacy ref harness.
//!
//! Motivation (Issue #6 / supervisor cross-cutting notice 2027-01-01): the
//! criterion layout in `benches/kernel.rs` measures all rust cases first and
//! all ref cases minutes apart. GitHub runners drift between those blocks
//! (ReptAll quiet-CI runs 53097697525/53100309448/53130584407 show the
//! unchanged ref harness itself varying by up to ~23% in absolute medians),
//! so block-to-block drift shows up as an implementation difference. This
//! bench interleaves the two implementations sample-by-sample: every rust
//! sample is immediately followed by a ref sample, and the verdict metric is
//! the median over pairs of (t_rust / t_ref), which cancels multiplicative
//! machine drift (a slower machine inflates both sides of a pair equally).
//! Reference implementation: Ae_sep_color PR #9 (`benches/paired.rs`).
//!
//! Cases are the ADR-0005 major loads (same scenarios/inputs/params as
//! `benches/kernel.rs`, all 8bpp): 1080p_light, 1080p_heavy, 4k_light,
//! 4k_heavy, 4k_offscreen.
//!
//! Run: cargo bench -p render-bench --bench paired
//! The tail of the output is a `PAIRED_RESULTS` JSON line for
//! `verify/bench/results_ci-<run>_paired.json`.

use std::hint::black_box;
use std::time::Instant;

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

fn median(sorted: &[f64]) -> f64 {
    sorted[sorted.len() / 2]
}

/// Result row of one paired case:
/// (label, rust_median_ms, rust_min_ms, ref_median_ms, ref_min_ms,
///  paired_ratio_median).
type PairedRow = (String, f64, f64, f64, f64, f64);

/// Case input: (label, width, height, copies, step).
type Case = (&'static str, usize, usize, i32, (f64, f64));

fn run_case(label: &str, width: usize, height: usize, copies: i32, step: (f64, f64)) -> PairedRow {
    let depth: u8 = 8;
    let px = render_core::pixel_size(depth).unwrap();
    let row_bytes = width * px; // tight stride, as in benches/kernel.rs
    let len = row_bytes * height;

    // Same deterministic input as benches/kernel.rs (ref-generated).
    let mut input = vec![0u8; len];
    unsafe {
        reptall_ref_generate(
            input.as_mut_ptr(),
            row_bytes as i64,
            width as i64,
            height as i64,
            depth as i32,
            0,
            0xBEEF01,
        );
    }
    // One output buffer reused by both implementations: both clear the full
    // canvas before rendering, so no state leaks between samples.
    let mut output = vec![0u8; len];

    let cp = core_params(copies, step);
    let rp = ref_params(copies, step);

    let render_rust = |out: &mut [u8]| {
        let iv = ImageView::new(&input, width as u32, height as u32, row_bytes, depth);
        let mut ov = ImageViewMut::new(out, width as u32, height as u32, row_bytes, depth);
        render_core::render(&cp, &iv, &mut ov).expect("rust render failed");
    };
    let render_ref = |out: &mut [u8]| {
        let st = unsafe {
            reptall_ref_render_frame(
                &rp,
                input.as_ptr() as *mut u8,
                row_bytes as i64,
                out.as_mut_ptr(),
                row_bytes as i64,
                width as i64,
                height as i64,
                depth as i32,
            )
        };
        assert_eq!(st, 0, "ref render failed");
    };

    // Interleaved timing: one rust sample immediately followed by one ref
    // sample ("pair"), repeated. Both sides of a pair see the same machine
    // state; the per-pair ratio t_rust/t_ref cancels multiplicative drift.
    let pairs = 40;
    let mut t_rust: Vec<f64> = Vec::with_capacity(pairs);
    let mut t_ref: Vec<f64> = Vec::with_capacity(pairs);
    // Warmup both paths (page faults, caches, branch predictors).
    for k in 0..6 {
        if k % 2 == 0 {
            render_rust(&mut output);
        } else {
            render_ref(&mut output);
        }
    }
    for k in 0..2 * pairs {
        if k % 2 == 0 {
            let t = Instant::now();
            render_rust(black_box(&mut output));
            t_rust.push(black_box(t.elapsed()).as_secs_f64() * 1e3);
        } else {
            let t = Instant::now();
            render_ref(black_box(&mut output));
            t_ref.push(black_box(t.elapsed()).as_secs_f64() * 1e3);
        }
    }
    // Pair k is (t_rust[k], t_ref[k]) in time order (each rust sample is
    // immediately followed by its ref sample); compute the paired ratios
    // BEFORE sorting, then sort for the marginal medians/minima.
    let mut ratios: Vec<f64> = t_rust
        .iter()
        .zip(t_ref.iter())
        .map(|(&r, &f)| r / f)
        .collect();
    ratios.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let ratio_med = median(&ratios);
    t_rust.sort_by(|a, b| a.partial_cmp(b).unwrap());
    t_ref.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let rm = median(&t_rust);
    let dm = median(&t_ref);
    let (rmin, fmin) = (t_rust[0], t_ref[0]);
    println!(
        "{label}: rust med {rm:.3} min {rmin:.3} | ref med {dm:.3} min {fmin:.3} | paired rust/ref ratio median {ratio_med:.4}"
    );
    (label.to_string(), rm, rmin, dm, fmin, ratio_med)
}

fn main() {
    let cases: [Case; 5] = [
        ("1080p_light", 1920, 1080, 1, (0.0, 0.0)),
        ("1080p_heavy", 1920, 1080, 10, (37.0, 23.0)),
        ("4k_light", 3840, 2160, 1, (0.0, 0.0)),
        ("4k_heavy", 3840, 2160, 10, (37.0, 23.0)),
        ("4k_offscreen", 3840, 2160, 10, (600.0, 300.0)),
    ];
    let rows: Vec<PairedRow> = cases
        .iter()
        .map(|&(name, w, h, copies, step)| run_case(name, w, h, copies, step))
        .collect();

    let mut json = String::from("{\"cases\":[");
    for (i, (id, rm, rmin, dm, fmin, ratio)) in rows.iter().enumerate() {
        if i > 0 {
            json.push(',');
        }
        json.push_str(&format!(
            "{{\"id\":\"{id}\",\"rust_median_ms\":{rm:.6},\"rust_min_ms\":{rmin:.6},\"ref_median_ms\":{dm:.6},\"ref_min_ms\":{fmin:.6},\"paired_ratio_median\":{ratio:.6}}}"
        ));
    }
    json.push_str("]}");
    println!("PAIRED_RESULTS {json}");
}
