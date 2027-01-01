# verify/ — 検証入口（雛形）

本ディレクトリは Issue #1 基盤整備で作成した**入口雛形**。中身の実装は
Issue #4 / #6 で行う。設計と NOT_RUN 基準は `docs/adr/0003-verification-plan.md` 参照。

| ディレクトリ | 用途 | 実装Issue | 本環境での実行可否 |
| --- | --- | --- | --- |
| `golden/` | 固定入力と期待値（ref harness生成, raw dump + manifest.json） | #4/#6 | core/ 追加後、ローカル/CI可 |
| `aexlo/` | 旧SHA版と候補版の .aex/.plugin を別プロセスでロードし同一入力描画・差分比較するドライバ（aexlo使用）。失敗分類: 未実装suite / stub不足 / timeout / load失敗 | #4/#6 | 不可（CI workflow_dispatch: win+mac matrix。SDK token更新待ち） |
| `ae-a8n/` | 実AE検証手順スクリプト（旧版プロジェクトコピーの値読戻し・変更・描画・固有条件確認）。ホスト要件・実行コマンド・期待結果のdocs | #4/#6 | 不可（AE入りmacOS/Windowsホストが本環境に存在しない） |
| `bench/` | criterion による性能測定結果の保存先（results-<date>.json + 実行環境・コマンド） | #4/#6 | core/ 追加後、ローカル可 |

実行できない検証は NOT_RUN と理由を記録し、成功扱いしない。
