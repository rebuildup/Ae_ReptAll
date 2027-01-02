# Changelog

All notable changes to the ReptAll plugin are documented here.
Format based on Keep a Changelog; product versions follow the PiPL `PF_VERSION` encoding
(major.minor.bugfix, DEVELOP stage, build number; see `docs/render-core-contract.md`).

## [1.2.0] - 2027-01-01

Release branch: `release-1-2-0`（target = 現行 1.1.0 の次の minor、監督裁定 2027-01-01）。
PiPL `AE_Effect_Version` literal: 557057 (1.1) → **589825**（1.2.0 DEVELOP build 1;
`major<<19 | minor<<15 | bugfix<<11 | stage<<9 | build`、potistudio/aexlo `crates/aexlo/src/pipl.rs`
`EffectVersion::bits` が権威。新minorでは build=1）。

### Added

- **開発基盤を aude-skills v0.21.0 へ移行**（ticket PR #2, merge `da25a07`）。
  constitution/profile/skills-lock.json を v0.21.0（commit `1f0a4c5a33ad1a9d7294b98f1b15afc1de375df2`）にpin。
  旧project-init 0.3.0（旧PR #3）由来の静的資産（project.yml / ae-macos.sh / docs/macos-sdk.md 等SDK不要資産）を折込み、
  再現可能な修正は独立コミットとして採用。旧PR #3は superseded。
  **旧PR #3のSDK 26.5 要求は入手不可のため AE SDK 25.6 整合で解消**（CIのSDK取得secret失効に伴う分離確認を ADR-0003 に記録）。
- **検証入口の整備**（ticket PR #2 / #5）: `verify/golden/`, `verify/aexlo/`（旧新 .aex 比較ドライバ, win/mac CI専用）,
  `verify/ae-a8n/`（実AE手順）, `verify/bench/`, `verify/`。
  局所試験・aexlo・ae-a8n の入口・対象・失敗分類・NOT_RUN基準は `docs/adr/ADR-0003`。

### Changed

- **描画コアを C++ から Rust へ移行**（ticket PR #5, merge `cfd8396`）。
  `crates/render-core`（純粋アルゴリズム）+ `crates/render-ffi`（C ABI staticlib, catch_unwind境界・バッファ検査）。
  採用根拠（Blood不採用を含む）は `docs/adr/ADR-0004`、契約は `docs/render-core-contract.md`。
  ホスト層（`ReptAll.cpp`）はSDK呼出・リソース寿命・カメラ取得に縮小。旧カーネルコードはホストから削除。
- **性能是正**（ticket PR #8, merge `45d562f`）: ガード巻き上げ・ピクセル粒8bppアクセス・cast-truncation高速経路・
  on-gridサンプリング高速経路。静穏CI bench（run 53201491523, head `5b70876`）のpaired比（rust/ref中央値）
  **0.616〜0.756**（主要負荷4条件で旧実装比 -24〜27%、画面外 -38%）。
  on-grid高速経路は **8/16bpp 限定**（監督裁定 Minor-1(b)）で、32bpp は旧bilinear経路を維持し旧挙動を完全保存。

### Fixed

- **旧版との描画互換性**: golden 33組（`verify/golden/cases/`, 8/16/32bpp × 反例含む固定入力）を
  ref harness（旧実装改変なし compile, `-ffp-contract=off`）と **byte-exact 一致**で固定
  （整数経路完全一致・32bpp 誤差 0）。`crates/render-core/tests/golden.rs` が常時検証。
- **AEP互換の契約固定**: パラメータ順序・disk ID・match name `361do ReptAll`・PiPL登録名 `ReptAll`・
  既定値・範囲・深度対応を一切変更せず `crates/render-core/tests/contract.rs` で固定。
  （Issue #4で旧不具合: num_params 24 vs 登録8 の不一致修正は disk ID 不変で実施済み。）
- runner 移行: GitHub Actions `macos-14` retire に伴い `macos-26` (arm64) + Xcode 26.6 pin に移行済み。

### Known issues / NOT_RUN

- **実SDK compile・aexlo旧新比較・ae-a8n実AE検証は NOT_RUN**（CI secret `AE_SDK_DOWNLOAD_TOKEN` 失効 +
  本環境に実AEホストなし。`docs/adr/ADR-0003` の基準どおり成功扱いしない）。token 更新後に Issue #7 で実施。
- プラットフォーム横断の FP bit一致は旧実装の性質として保証外（FMA縮約の扱い: ref harness は
  `-ffp-contract=off` 固定。SUPERVISION §5.2 裁定）。
- 全体（実バイナリ旧vs新）の性能比較は token 更新後の CI/aexlo で実施（NOT_RUN）。

## [1.1.0] - and earlier

既往release（PiPL literal 557057 = 1.1.0 DEVELOP build 1）。本CHANGELOGは 1.2.0 から新設したため、
それ以前の変更は git history（`master`）を参照。
