# Rustコアのビルドとホストへのリンク手順（Issue #4）

`crates/` のRust workspace（render-core 純粋lib + render-ffi C ABI staticlib +
render-bench）をビルドして Win/Mac のプラグインにリンクする手順。
workspace manifest はリポジトリルートの `Cargo.toml`。
ADR-0004 / docs/render-core-contract.md 参照。

## 前提

- Rust stable（rustup）。`cargo --version` が動くこと。
- プラグイン本体のビルドには引き続き AE SDK 25.6 が必要（build.yml参照）。

## ビルド

```bash
cargo build --release
```

生成物:

| プラットフォーム | staticlib | パス |
| --- | --- | --- |
| Windows (MSVC) | `render_ffi.lib` | `target/release/` |
| macOS | `librender_ffi.a` | `target/release/` |
| 任意 | `librender_ffi.so` / `render_ffi.dll` (cdylib) | 同上 |

**機能フラグなしでビルドすること**（`--features panic-injection` は
catch_unwind境界のテスト専用。テスト・CI でのみ
`cargo test --workspace --all-features` で有効化する）。

## リンク

### Windows（Win/ReptAll.vcxproj — 設定済み・未compile検証）

**x64 構成（Debug|x64 / Release|x64）**:

- PreBuildEvent: `cargo build --release --manifest-dir "$(ProjectDir)..\Cargo.toml" -p render-ffi`
  → `target\release\render_ffi.lib`（MSVCホストターゲット x64-pc-windows-msvc）
- ClCompile AdditionalIncludeDirectories: `..\crates\render-ffi`
- Link AdditionalLibraryDirectories: `$(ProjectDir)..\target\release`
- Link AdditionalDependencies: `render_ffi.lib`
- 要件: MSVCホストの rustup stable（x64-pc-windows-msvc）。
- `ReptAll.cpp` は `#include "reptall_abi.h"` でC ABIを利用。

**ARM64 構成（Debug|ARM64 / Release|ARM64 — 独立レビュー Major-1で対処）**:

- PreBuildEvent: `cargo build --release --manifest-dir "$(ProjectDir)..\Cargo.toml" -p render-ffi --target aarch64-pc-windows-msvc`
  → `target\aarch64-pc-windows-msvc\release\render_ffi.lib`
- Link AdditionalLibraryDirectories: `$(ProjectDir)..\target\aarch64-pc-windows-msvc\release`
- 要件: `rustup target add aarch64-pc-windows-msvc` と VS の ARM64 ツールセット
  （MSVCのクロスリンクは ARM64 用リンダー/libs を使用するため、
  PlatformToolset v143 の ARM64構成でそのままリンクできる想定）。
- **注意**: x64ホスト上で cargo は ARM64 用 staticlib をクロス生成する
  （rustc はリンクまでは行わないためホストターゲットの MSVC だけでよい）。
  リンク時のCRT組み合わせ（`/MT` vs Rust 既定）は x64 と同一条件。
- Win32 構成は存在せず対象外（PiPL は CodeWin64X86 系のみ）。
- **未compile検証**（本環境 Linux・SDK無し。ADR-0003 の NOT_RUN 基準）。

### macOS（plugins/ReptAll/project.yml / XcodeGen — 設定済み・未compile検証）

- preBuildScripts（独立レビュー Major-1: ARCHS `arm64 x86_64` に合わせ
  universal staticlib を生成）:
  1. `rustup target add aarch64-apple-darwin x86_64-apple-darwin`
  2. `cargo build --release -p render-ffi --target aarch64-apple-darwin`
  3. `cargo build --release -p render-ffi --target x86_64-apple-darwin`
  4. `lipo -create target/{aarch64,x86_64}-apple-darwin/release/librender_ffi.a
     -output build/librender_ffi.a`
- 要件: `rustup target add aarch64-apple-darwin x86_64-apple-darwin`
  （cross-build。rustc はクロスコンパイルに SDK のみ使い追加の
  Apple ツールチェーンは不要。`lipo` は Xcode 同梱）。
- HEADER_SEARCH_PATHS: `$(SRCROOT)/crates/render-ffi`
- OTHER_LDFLAGS: `$(SRCROOT)/build/librender_ffi.a`
  （Debug は `ONLY_ACTIVE_ARCH: YES` だが preBuildScripts は常に両archを
  生成する。生成コストが問題になる場合は Debug のスクリプト分割を別途検討）
- 生成物 `build/`・`target/` は `.gitignore` 済み。
- `mise run generate` で `ReptAll.xcodeproj` を再生成してからビルド
  （XcodeGen出力は source of truth ではない — plugins/ReptAll/project.yml 参照コメント）。

### 両OSの注意

- staticlib はリリースビルドのみ使用する（デバッグビルドのlibを配布物に
  混在させない）。
- cargo がPATHにない環境（IDE単体起動等）では事前に手動で
  `cargo build --release` を実行する。
- リンク時に未解決シンボル（`__std_*` 等のCRT関数）が出た場合は
  `cargo build --release -p render-ffi -- --print native-static-libs` の
  出力に従って追加のシステムlibをリンク設定に足すこと
  （実compile検証時に確定させる項目として記録）。

## 検証（SDK不要）

```bash
mise run test:core
# = cargo fmt --check
# + cargo clippy --workspace --all-features -- -D warnings
# + cargo test --workspace --all-features (debug / release)
# + make -C ref check-golden  (golden再生成がコミット済みと一致)
# + cargo check --locked --manifest-path verify/aexlo/driver/Cargo.toml
```

CI: `.github/workflows/core.yml`（ubuntu-latest。SDK不要・常時実行）。

## 性能測定

```bash
cargo bench -p render-bench
```

criterion が `target/criterion/` に結果を保存する。要約は
`verify/bench/results_*.json` に実行環境・コマンド・試行数とともに
アーカイブする（ADR-0005）。

## 既知の未検証項目

- 本環境（Linux・SDKなし）では **実SDKでのcompile・リンクは未検証**。
  C++ホスト層は ref stub ヘッダに対する `g++ -fsyntax-only` のみ実施済み。
  token更新後に build.yml / Mac/ae-macos.sh でcompile検証を行う
  （ADR-0003 の NOT_RUN 基準）。
