//! Host-external old-vs-candidate render comparison driver (Issue #4).
//!
//! Loads ONE plugin binary per process through aexlo (`render-one`), and the
//! `compare` mode spawns two such processes (old / candidate) with a timeout,
//! renders identical inputs at 8/16/32bpp, and classifies the outcome
//! (PASS / FAIL / NOT_RUN:load失敗 / 未実装suite / stub不足 / timeout).
//! See verify/aexlo/README.md for the acceptance rules.
//!
//! NOT compiled / NOT run in this Linux environment (no aexlo target, no SDK
//! token): compile-verification happens on the win/mac workflow_dispatch CI
//! after the SDK secret is renewed.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("");
    let code = match mode {
        "render-one" => run_render_one(&args[1..]),
        "compare" => run_compare(&args[1..]),
        _ => {
            eprintln!(
                "usage: \
                 reptall-aexlo-compare render-one --plugin <p> --case <dir> --depth <8|16|32> --out <raw> | \
                 reptall-aexlo-compare compare --old <p> --new <p> --golden <dir> --report <json> [--timeout-secs <n>]"
            );
            64
        }
    };
    std::process::exit(code);
}

/// Classification per ADR-0003 (verify/aexlo/README.md).
#[derive(Debug)]
enum Outcome {
    Pass,
    Fail(String),
    LoadFailure(String),
    UnimplementedSuite(String),
    StubMissing(String),
    Timeout,
}

fn classify_error(err: &str) -> Outcome {
    let e = err.to_ascii_lowercase();
    if e.contains("unimplemented") && e.contains("suite") {
        Outcome::UnimplementedSuite(err.to_string())
    } else if e.contains("stub") || e.contains("not supported") {
        Outcome::StubMissing(err.to_string())
    } else if e.contains("load") || e.contains("pipl") || e.contains("entry") {
        Outcome::LoadFailure(err.to_string())
    } else {
        // Unclassifiable failures count as FAIL (ADR-0003).
        Outcome::Fail(err.to_string())
    }
}

/// `render-one`: load one plugin, render the golden case input at the given
/// depth with default parameters, write the output as raw bytes.
fn run_render_one(args: &[String]) -> i32 {
    let mut plugin = None;
    let mut case_dir = None;
    let mut depth: u8 = 8;
    let mut out = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--plugin" => plugin = Some(args[i + 1].clone()),
            "--case" => case_dir = Some(args[i + 1].clone()),
            "--depth" => depth = args[i + 1].parse().unwrap_or(0),
            "--out" => out = Some(args[i + 1].clone()),
            _ => {}
        }
        i += 2;
    }
    let (Some(plugin), Some(case_dir), Some(out)) = (plugin, case_dir, out) else {
        eprintln!("render-one: missing arguments");
        return 64;
    };

    // Golden case spec (same format the Rust core golden test consumes).
    let spec = std::fs::read_to_string(format!("{case_dir}/spec.json"))
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).map_err(|e| e.to_string()).map_err(std::io::Error::other))
        .unwrap_or_else(|e| {
            eprintln!("render-one: cannot read spec: {e}");
            std::process::exit(65);
        });
    let width = spec["width"].as_u64().unwrap_or(0) as u32;
    let height = spec["height"].as_u64().unwrap_or(0) as u32;
    let input_raw = std::fs::read(format!("{case_dir}/input.raw")).unwrap_or_else(|e| {
        eprintln!("render-one: cannot read input: {e}");
        std::process::exit(65);
    });
    let in_origin = spec["in_origin"].as_u64().unwrap_or(0) as usize;
    let in_row_bytes = spec["in_row_bytes"].as_u64().unwrap_or(0) as usize;
    let px = match depth {
        8 => 4usize,
        16 => 8,
        32 => 16,
        _ => {
            eprintln!("render-one: unsupported depth {depth}");
            return 64;
        }
    };

    // Extract the logical (strided) image into a tight buffer for aexlo's
    // Layer constructors; channels stay in AE memory order (A,R,G,B bytes =
    // aexlo's RGBA byte order with premultiplied alpha).
    let mut tight = vec![0u8; width as usize * height as usize * px];
    for y in 0..height as usize {
        let src = in_origin + y * in_row_bytes;
        tight[y * width as usize * px..(y + 1) * width as usize * px]
            .copy_from_slice(&input_raw[src..src + width as usize * px]);
    }

    let result = (|| -> Result<Vec<u8>, String> {
        let host = aexlo::Host::get();
        let mut instance = host.load(&plugin).map_err(|e| e.to_string())?;
        instance.set_render_size(width, height);
        match depth {
            8 => {
                let layer = aexlo::Layer::<aexlo::Depth8>::from_rgba8(tight, width, height)
                    .map_err(|e| e.to_string())?;
                instance.set_input_layer(layer);
            }
            16 => {
                let layer = aexlo::Layer::<aexlo::Depth16>::from_rgba16(tight, width, height)
                    .map_err(|e| e.to_string())?;
                instance.set_input_layer(layer);
            }
            _ => {
                let layer = aexlo::Layer::<aexlo::Depth32>::from_rgba32(tight, width, height)
                    .map_err(|e| e.to_string())?;
                instance.set_input_layer(layer);
            }
        }
        instance.render_frame().map_err(|e| e.to_string())?;
        let (w, h) = instance.output_size();
        let mut pixels = vec![0u8; w as usize * h as usize * px];
        match depth {
            8 => instance.write_output_rgba8(&mut pixels).map_err(|e| e.to_string())?,
            16 => instance.write_output_rgba16(&mut pixels).map_err(|e| e.to_string())?,
            _ => instance.write_output_rgba32(&mut pixels).map_err(|e| e.to_string())?,
        }
        Ok(pixels)
    })();

    match result {
        Ok(pixels) => {
            std::fs::write(&out, &pixels).unwrap_or_else(|e| {
                eprintln!("render-one: cannot write output: {e}");
                std::process::exit(65);
            });
            0
        }
        Err(e) => {
            eprintln!("render-one: {e}");
            // exit codes: 20 load, 21 unimplemented suite, 22 stub, 23 other
            match classify_error(&e) {
                Outcome::LoadFailure(_) => 20,
                Outcome::UnimplementedSuite(_) => 21,
                Outcome::StubMissing(_) => 22,
                _ => 23,
            }
        }
    }
}

/// Run one render-one subprocess with a timeout; classify its outcome.
fn spawn_render(
    exe: &Path,
    plugin: &Path,
    case_dir: &Path,
    depth: u8,
    timeout: Duration,
) -> (Outcome, Option<Vec<u8>>) {
    let out_path = std::env::temp_dir().join(format!(
        "reptall-cmp-{}-d{depth}.raw",
        case_dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
    ));
    let mut cmd = Command::new(exe);
    cmd.args([
        "render-one",
        "--plugin", plugin.to_str().unwrap_or_default(),
        "--case", case_dir.to_str().unwrap_or_default(),
        "--depth", &depth.to_string(),
        "--out", out_path.to_str().unwrap_or_default(),
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());

    let start = std::time::Instant::now();
    match cmd.spawn() {
        Ok(mut child) => {
            loop {
                match child.try_wait() {
                    Ok(Some(status)) => {
                        let stderr = child.stderr.take().map(|mut s| {
                            let mut b = String::new();
                            let _ = std::io::Read::read_to_string(&mut s, &mut b);
                            b
                        });
                        let msg = stderr.unwrap_or_default();
                        return match status.code() {
                            Some(0) => match std::fs::read(&out_path) {
                                Ok(bytes) => (Outcome::Pass, Some(bytes)),
                                Err(e) => (Outcome::Fail(e.to_string()), None),
                            },
                            Some(20) => (Outcome::LoadFailure(msg), None),
                            Some(21) => (Outcome::UnimplementedSuite(msg), None),
                            Some(22) => (Outcome::StubMissing(msg), None),
                            _ => (Outcome::Fail(msg), None),
                        };
                    }
                    Ok(None) => {
                        if start.elapsed() > timeout {
                            let _ = child.kill();
                            return (Outcome::Timeout, None);
                        }
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    Err(e) => return (Outcome::Fail(e.to_string()), None),
                }
            }
        }
        Err(e) => (Outcome::LoadFailure(e.to_string()), None),
    }
}

/// `compare`: run old and candidate renders per case/depth and diff.
fn run_compare(args: &[String]) -> i32 {
    let mut old = None;
    let mut new = None;
    let mut golden = None;
    let mut report = PathBuf::from("report.json");
    let mut timeout_secs = 60u64;
    let mut i = 0;
    while i + 1 < args.len() {
        match args[i].as_str() {
            "--old" => old = Some(args[i + 1].clone()),
            "--new" => new = Some(args[i + 1].clone()),
            "--golden" => golden = Some(args[i + 1].clone()),
            "--report" => report = PathBuf::from(args[i + 1].clone()),
            "--timeout-secs" => timeout_secs = args[i + 1].parse().unwrap_or(60),
            _ => {}
        }
        i += 2;
    }
    let (Some(old), Some(new), Some(golden)) = (old, new, golden) else {
        eprintln!("compare: missing --old/--new/--golden");
        return 64;
    };

    let exe = std::env::current_exe().unwrap_or_else(|e| {
        eprintln!("compare: {e}");
        std::process::exit(65);
    });
    let cases_dir = Path::new(&golden).join("cases");
    let mut entries: Vec<_> = std::fs::read_dir(&cases_dir)
        .unwrap_or_else(|e| {
            eprintln!("compare: cannot list golden cases: {e}");
            std::process::exit(65);
        })
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    entries.sort();

    let timeout = Duration::from_secs(timeout_secs);
    let mut results: Vec<serde_json::Value> = Vec::new();
    let mut all_pass = true;

    for case_dir in entries {
        for depth in [8u8, 16, 32] {
            let case = case_dir.file_name().unwrap().to_string_lossy().to_string();
            if !case.ends_with(&format!("__d{depth}")) {
                continue;
            }
            let (out_old, bytes_old) = spawn_render(&exe, Path::new(&old), &case_dir, depth, timeout);
            let (out_new, bytes_new) = spawn_render(&exe, Path::new(&new), &case_dir, depth, timeout);
            // Any NOT_RUN-class outcome on either side determines the verdict;
            // otherwise PASS requires byte-identical output from both plugins.
            let verdict_label = not_run_label(&out_old)
                .or_else(|| not_run_label(&out_new))
                .map(str::to_string)
                .unwrap_or_else(|| {
                    let a = bytes_old.unwrap_or_default();
                    let b = bytes_new.unwrap_or_default();
                    if a == b {
                        "PASS".to_string()
                    } else {
                        format!("FAIL ({} vs {} bytes)", a.len(), b.len())
                    }
                });
            let pass = verdict_label == "PASS";
            all_pass &= pass;
            results.push(serde_json::json!({
                "case": case,
                "depth": depth,
                "old": outcome_label(&out_old),
                "new": outcome_label(&out_new),
                "verdict": verdict_label,
            }));
        }
    }

    let report_json = serde_json::json!({
        "old_plugin": old,
        "new_plugin": new,
        "golden": golden,
        "timeout_secs": timeout_secs,
        "all_pass": all_pass,
        "cases": results,
    });
    let mut f = std::fs::File::create(&report).unwrap_or_else(|e| {
        eprintln!("compare: cannot write report: {e}");
        std::process::exit(65);
    });
    let _ = writeln!(f, "{report_json}");
    println!("report written to {} (all_pass={all_pass})", report.display());
    if all_pass {
        0
    } else {
        1
    }
}

/// NOT_RUN-class labels per ADR-0003 (None for PASS/FAIL).
fn not_run_label(o: &Outcome) -> Option<&'static str> {
    match o {
        Outcome::LoadFailure(_) => Some("NOT_RUN:load失敗"),
        Outcome::UnimplementedSuite(_) => Some("NOT_RUN:未実装suite"),
        Outcome::StubMissing(_) => Some("NOT_RUN:stub不足"),
        Outcome::Timeout => Some("NOT_RUN:timeout"),
        _ => None,
    }
}

fn outcome_label(o: &Outcome) -> &'static str {
    match o {
        Outcome::Pass => "PASS",
        Outcome::Fail(_) => "FAIL",
        Outcome::LoadFailure(_) => "NOT_RUN:load失敗",
        Outcome::UnimplementedSuite(_) => "NOT_RUN:未実装suite",
        Outcome::StubMissing(_) => "NOT_RUN:stub不足",
        Outcome::Timeout => "NOT_RUN:timeout",
    }
}
