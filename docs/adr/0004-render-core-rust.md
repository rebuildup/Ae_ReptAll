# ADR-0004: 描画コアを Rust に移行する（採用根拠）

- Status: accepted
- Date: 2027-01-01
- Related: Issue #4, SUPERVISION §5, ADR-0003, docs/spec/render-core-contract.md, ADR-0005

## 決定

ReptAll の描画カーネル（コピーごとの変換・深度順ソート・逆写像・バイリニア
サンプリング・事前乗算合成）を C++ から Rust（`core/render-core` 純粋lib +
`core/render-ffi` C ABI staticlib）へ移行する。ホスト層（`ReptAll.cpp`）は
SDK呼出・リソース寿命・カメラ取得・単位変換・深度検出のみを保持し、
旧カーネルコードはホストから削除して二重実装を防ぐ。

## 文脈

- Issue #4 の実装契約: 描画主要処理をAEなしで試験できるライブラリへ。
  フレーム単位のC ABIで、バッファ長・stride・原点・整列・別名・数値オーバー
  フローを検査。借用の逸脱、例外やpanicの境界越え、フレーム間の可変状態共有
  を防ぐ。unsafeはFFI境界に局所化し、失敗・並行実行も試験する。
- AE SDK が本環境に存在せず（token失効、ADR-0003）、SDK不要で検証可能な
  実装言語が必須だった。

選択肢:

1. **Rust（採用）** — 所有権・境界外アクセス・データ競合を言語レベルで防止。
   C ABI (staticlib) で Win/Mac ホストへリンク可能。`catch_unwind` でpanicの
   境界越えを防止できる。Linux CIで fmt/clippy/test 全部をSDKなしで実行可能。
2. **Blood**（非採用） — 同じカーネルでの所有権と解放後アクセス防止の保証、
   FFI、対象OSでの再現ビルド・配布、出力と性能をRust案と比較し、保証を弱め
   ず採用理由を示せる場合に限る、というIssue条件に対し、**本環境では
   Bloodの動作・保証・対象OS配布を検証できなかった**。未確認のまま採用は
   条件を満たさないため不採用。再検討は別ADRとする。
3. **C++ のままSDK stubで試験** — AE型への依存が残り、バッファ検査・panic
   境界・並行安全性を言語保証なしに実装し直す必要がある。ref harness
   （`ref/`）としてこの経路は**等価性の正本**として残すが、製品コードは
   こちらにしない。

## 結果

- 正: SDKなしで契約・golden等価・並行・失敗注入をCI常駐させられる
  （`core.yml`）。旧実装とのバイト互換がテストで固定された
  （8/16bpp完全一致、32bpp誤差0）。unsafeはFFI境界のみ。
- 負: Win/Mac ビルド定義に cargo を必要とする（`docs/build-rust-core.md` に
  手順化）。実SDKでのcompile・リンク検証は token 更新まで NOT_RUN。
- 承知のトレードオフ: frame単位C ABIのため旧来の行単位 `PF_ABORT` が
  フレーム間確認になる（中断応答の粗さ）。最大コピー数10×4Kでも1フレーム
  数百ms程度のため実用上の問題は小さいが、必要なら行群単位ABIへ拡張する
  （別Issue）。
