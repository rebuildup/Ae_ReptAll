# verify/aexlo/ — 旧版 vs 候補版のホスト外描画比較ドライバ（Issue #4）

[potistudio/aexlo](https://github.com/potistudio/aexlo) で旧SHA版と候補版の
プラグインバイナリを**別プロセスで**ロードし、同一入力・同一パラメータで
描画して差分比較するドライバと失敗分類。SUPERVISION §5.5 / ADR-0003準拠。

**aexlo は crates.io の `=0.4.0`（git tag v0.4.0 = `d2cb2cf`）にpin**
（監督裁定 2027-01-01、7製品共通）。`Cargo.lock` をcommitしておりCIは
`--locked` で実行する。0.4.0は破壊的変更あり（World Transform合成の
AE 2026実機一致化・stub callbackの `PF_Err_INVALID_CALLBACK` 化）のため
driverは0.4.0 APIで実装している（`examples/sdk_noise` と同じ
`Host::get().load` → `set_render_size` → `set_input_layer` →
`render_frame` → 出力読取 のパターン。16/32bppは
`Layer::from_fn` + `Pixel::from_argb` の汎用経路を使用）。
旧版と候補は同一aexlo版で比較するためhost差は混入しない。
aexlo版を変更した場合は金比較ファイルを作り直すこと。

## 実行可否

**本環境では NOT_RUN**。aexlo は win x64 / mac arm64 専用で、本環境は
Linux x86_64。加えて比較対象のプラグイン実バイナリ構築には
`AE_SDK_DOWNLOAD_TOKEN`（失効中。token更新はuser操作）が必要。
実行は `.github/workflows/verify.yml`（workflow_dispatch）で行う。

## 構成

| ファイル | 役割 |
| --- | --- |
| `driver/` | Rustバイナリクレート。`compare` サブコマンド（2プラグインを別々のサブプロセスで描画し差分比較・JSONレポート生成）と `render-one` サブコマンド（1プラグインをロードし1フレーム描画して raw 出力） |
| `driver/src/main.rs` | 実装（下記の失敗分類込み） |

## 使い方（token更新後・CI matrix での想定）

```bash
# 1) 旧版・候補版の .aex / .plugin をビルド（SDKが必要。build.yml参照）
#    old: 基準SHA 44af0d3 のビルド产物
#    new: 候補ブランチのビルド产物
# 2) ドライバで比較
cargo run --release -p reptall-aexlo-compare -- \
  compare \
  --old  <path/to/ReptAll-old.aex|.plugin> \
  --new  <path/to/ReptAll-new.aex|.plugin> \
  --golden ../verify/golden \
  --report report.json
```

`render-one` は compare から spawn される子プロセス（1プロセス=1プラグイン。
aexloはプロセス内にグローバルhost状態を持つため、旧/新を同一プロセスに
ロードしない）。タイムアウトは compare 側で子プロセスに課す。

## 失敗分類（ADR-0003）

| 分類 | 判定 |
| --- | --- |
| `PASS` | 全ケース（深度8/16/32 × goldenケース）で期待許容差内一致。8/16bppはバイト一致、32bppは golden テストと同じ許容差（最大絶対誤差 ≤ 1e-6） |
| `FAIL` | 描画は完了したが差分が許容差外 |
| `NOT_RUN:load失敗` | プラグインのロードまたは PiPL 解釈に失敗 |
| `NOT_RUN:未実装suite` | aexlo が要求された suite を実装していない（エラー種別/ログから分類） |
| `NOT_RUN:stub不足` | suiteは在るが必要な関数がstub（未実装suiteとの区別は aexlo のエラー情報に依存） |
| `NOT_RUN:timeout` | 子プロセスが規定時間内に描画を完了しない |

分類不能な失敗は `FAIL` として扱う（ADR-0003の規定どおり）。

## 制限・注意

- aexlo は「描画が成功してもAEと同一ピクセルである保証はない"
  （aexlo README の WARNING 参照）。本ドライバの役割は**旧版と候補の
  相互比較**であり、実AEとの一致確認は ae-a8n 側（verify/ae-a8n/）で行う。
- 既定カメラ（aexlo の headless host）だけで受入は完了しない
  （Issue #4 仕様）。カメラなし / 移動するアクティブカメラの比較は
  実AE検証（ae-a8n）と、aexlo がカメラ表現をサポートした後の拡張で行う。
  現状のドライバは camera_aware の既定経路（カメラなし）を検証する。
- **パラメータは各goldenケースの `spec.json`（manifest）から設定する**
  （独立レビュー Minor-3）。`Copies X` は `ParamValue::Slider`、
  `Step X/Y/Z`・`Step Rotate X/Y/Z`・`Step Scale` は `ParamValue::Float`。
  既定paramsで描くとケース固有の幾何を検証できないため、manifest由来は
  必須。カメラパラメータ（cam_pos/fwd/focal）はaexlo hostのカメラ表現が
  対応するまで設定しない（下記の既定カメラ経路の制限と同じ理由）。
- **compile検証はCI（ubuntu）の `cargo check --locked` で常時実施**
  （core.yml。aexlo 0.4.0はlinuxでcheck可能、実行は不可）。
  **実行は win/mac + SDK の verify.yml dispatch のみ**（NOT_RUN）。
  実行時のみ発覚しうる問題（PiPL解釈・suite stub差）は最初の実行時に
  修正の可能性がある。
