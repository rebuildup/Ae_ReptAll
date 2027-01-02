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
  フレーム間確認になる（中断レスポンシブネスの低下: 大規模フレーム描画中の
  ESC操作にフレーム完了まで反応できない時間が生じうる。監督承認
  2027-01-01 項3、spec §6にも明記）。最大コピー数10×4Kでも1フレーム
  数百ms程度のため実用上の問題は小さいが、必要なら行群単位ABIへ拡張する
  （別Issue）。

## 付記: 契約修正（num_params 24→9）とenum index整列（監督承認）

ParamsSetup実登録8件に対し旧enumが24枠を報告していた不整合（AEが
「パラメーターカウントが一致しません」で効果を適用不能にした根因、PR #3）を、
`REPTALL_NUM_PARAMS = 9`（入力+登録8件）への一致で解消した。あわせて
enum indexを実際の登録順に整列した（旧・新対応表は契約テスト
`legacy_enum_index_table_frozen` に固定、spec §2にも明記）。

**内部enum indexの整列はdisk ID・保存順・AEP互換に影響しない**: 整列が
影響するのは実行時パラメータ配列の添字のみで、AEP保存は各パラメータの
disk ID（`PF_ParamDef.u.id`、一切不変）をキーに行われ、配列添字に依存
しない。旧index 9..23 は未登録で保存実体がなく、詰め替えで失われる
保存値は存在しない。実装上は、ParamsSetup登録順とenum定義順の両者が
一致しない限り `num_params=9` 下で ExtractParameters の添字が範囲外に
なるため、両者の整列は不可分である。
