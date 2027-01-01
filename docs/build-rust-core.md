# Rustコアのビルドとホストへのリンク手順（Issue #4）

`core/` のRust workspace（render-core 純粋lib + render-ffi C ABI staticlib +
render-bench）をビルドして Win/Mac のプラグインにリンクする手順。
ADR-0004 / docs/spec/render-core-contract.md 参照。

## 前提

- Rust stable（rustup）。`cargo --version` が動くこと。
- プラグイン本体のビルドには引き続き AE SDK 25.6 が必要（build.yml参照）。

## ビルド

```bash
cd core
cargo build --release
```

生成物:

| プラットフォーム | staticlib | パス |
| --- | --- | --- |
| Windows (MSVC) | `render_ffi.lib` | `core/target/release/` |
| macOS | `librender_ffi.a` | `core/target/release/` |
| 任意 | `librender_ffi.so` / `render_ffi.dll` (cdylib) | 同上 |

**機能フラグなしでビルドすること**（`--features panic-injection` は
catch_unwind境界のテスト専用。テスト・CI でのみ
`cargo test --workspace --all-features` で有効化する）。

## リンク

### Windows（Win/ReptAll.vcxproj — 既に設定済み）

- PreBuildEvent: `cd ..\..\core && cargo build --release`
- ClCompile AdditionalIncludeDirectories: `..\..\core\render-ffi\include`
- Link AdditionalLibraryDirectories: `..\..\core\target\release`
- Link AdditionalDependencies: `render_ffi.lib`
- `ReptAll.cpp` は `#include "reptall_ffi.h"` でC ABIを利用。

### macOS（project.yml / XcodeGen — 既に設定済み）

- preBuildScripts: `cd "$SRCROOT/core" && cargo build --release`
- HEADER_SEARCH_PATHS: `$(SRCROOT)/core/render-ffi/include`
- OTHER_LDFLAGS: `$(SRCROOT)/core/target/release/librender_ffi.a`
- `mise run generate` で `ReptAll.xcodeproj` を再生成してからビルド。

### 両OSの注意

- staticlib はリリースビルドのみ使用する（デバッグビルドのlibを配布物に
  混在させない）。
- cargo がPATHにない環境（IDE単体起動等）では事前に手動で
  `cargo build --release` を実行する。

## 検証（SDK不要）

```bash
mise run test:core
# = cargo fmt --check
# + cargo clippy --workspace --all-features -- -D warnings
# + cargo test --workspace --all-features (debug / release)
# + make -C ref check-golden  (golden再生成がコミット済みと一致)
```

CI: `.github/workflows/core.yml`（ubuntu-latest。SDK不要・常時実行）。

## 性能測定

```bash
cd core && cargo bench -p render-bench
```

criterion が `core/target/criterion/` に結果を保存する。要約は
`verify/bench/results-*.json` に実行環境・コマンド・試行数とともに
アーカイブする（ADR-0005）。

## 既知の未検証項目

- 本環境（Linux・SDKなし）では **実SDKでのcompile・リンクは未検証**。
  C++ホスト層は ref stub ヘッダに対する `g++ -fsyntax-only` のみ実施済み。
  token更新後に build.yml / scripts/ae-macos.sh でcompile検証を行う
  （ADR-0003 の NOT_RUN 基準）。
