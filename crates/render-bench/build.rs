// render-bench build script: compile the legacy reference harness sources
// (ref/, -O2 -ffp-contract=off, verbatim legacy kernel) into a static library
// so the criterion bench can call it through the same C ABI the golden
// harness exposes (`reptall_ref_render_frame`).
use std::path::Path;

fn main() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent() // crates/
        .and_then(|p| p.parent()) // repository root
        .unwrap();
    let ref_dir = repo_root.join("ref");
    let stub_dir = repo_root.join("external/adobe-sdk-stubs");
    if !ref_dir.join("render_api.cpp").exists() || !stub_dir.join("stub_impl.cpp").exists() {
        panic!(
            "ref/ + external/ harness sources not found at {} (run from the repository root)",
            repo_root.display()
        );
    }
    println!("cargo:rerun-if-changed={}", ref_dir.display());
    println!("cargo:rerun-if-changed={}", stub_dir.display());

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .opt_level(2)
        .std("c++17")
        .flag_if_supported("-ffp-contract=off")
        .flag_if_supported("-fno-fast-math")
        .flag_if_supported("-Wno-changes-meaning")
        .include(ref_dir.join("legacy"))
        .include(&stub_dir)
        .include(&ref_dir)
        .file(ref_dir.join("render_api.cpp"))
        .file(stub_dir.join("stub_impl.cpp"))
        .file(ref_dir.join("legacy/ReptAll_Strings.cpp"))
        .compile("reptall_ref");
    println!("cargo:rustc-link-lib=static=reptall_ref");
}
