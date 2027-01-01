# ADR-0003: 検証計画 — 局所試験 / aexlo / ae-a8n と NOT_RUN 基準

- Status: accepted
- Date: 2027-01-01
- Related: Issue #1, Issue #4（描画コア移行）, Issue #6, ADR-0001, SUPERVISION §4/§5

## 検証レイヤーと入口

| 層 | 入口 | 対象 | 実行環境 |
| --- | --- | --- | --- |
| 局所試験（SDK不要） | `mise run test:core` / `.github/workflows/core.yml` | `core/` Rust workspace（fmt / clippy / test debug+release / golden等価・契約・並行・失敗注入） | Linux CI・ローカル。**本PR時点では `core/` が存在しないため stub**（Issue #4/#6で追加後に有効化） |
| ホスト外ロード・描画比較 | `verify/aexlo/`（Issue #4/#6で中身実装）+ CI `workflow_dispatch`（windows-latest / macos-14 arm64 matrix） | 旧SHA版と候補版の `.aex` / `.plugin` を別プロセスでロードし同一入力描画・差分比較 | CI のみ（Linuxでは稼働不可） |
| 実AE検証 | `verify/ae-a8n/`（手順docs。Issue #4/#6で整備） | 旧版プロジェクトコピーの値読戻し・変更・描画・固有条件確認 | AEが入った macOS/Windows ホスト（**本環境に存在しない**） |
| 実バイナリビルド | 既存 `.github/workflows/build.yml`（維持） | SDK 25.6 による Win/Mac ビルド | CI（SDK取得はsecret依存、下記） |
| 性能測定 | `verify/bench/`（criterion結果の保存先。Issue #4/#6で実装） | Rust core vs ref harness | ローカル。実バイナリ全体比較はSDK token更新後 |

## 失敗分類（aexlo / ae-a8n で共通）

検証結果は次のいずれかに分類し、分類不能なものは成功扱いしない。

1. `PASS` — 期待値との一致が定めた許容差内で確認できた。
2. `FAIL` — 実行は完了したが結果が許容差外・期待と不一致。
3. `NOT_RUN` — 実行に到達できなかった（下記基準参照）。
4. さらに aexlo では失敗原因を分離して記録する: `未実装suite` /
   `stub不足` / `timeout` / `load失敗` を区別する。分類不能は `FAIL` として扱う。

## NOT_RUN 基準

次のいずれかに該当する検証は `NOT_RUN` と記録し、**成功・合格扱いしない**:

- 対象環境が本環境/CIに存在しない（実AEホスト、macOS/Windows 実機、wine）。
- 前提となるsecret（`AE_SDK_DOWNLOAD_TOKEN`）が無効で実行に到達できない。
- 実装がまだ存在しない（`core/`、`verify/` の中身）。

## 既存CIのSDK取得失敗とコンパイル失敗の分離記録

- 既存 `build.yml` は private repository `rebuildup/my-ae-sdk-storage` の
  release `sdk`（`AfterEffectsSDK_25.6_61_{win,mac}.zip`）を
  `secrets.AE_SDK_DOWNLOAD_TOKEN` で取得する。
- **tokenは無効化されており、SDK取得stepがコンパイル前に失敗する。**
  横断での証跡: Ae_Stretch CI run `53090647126` で「SDK入手失敗」と
  「コンパイル失敗」を分離確認済み。release自体は存在し、失敗原因はtoken失効。
  **token更新はuser操作のみ可能**（本ADRでは実施しない）。
- 帰結:
  1. CI設定は **SDK 25.6 に整合** させる（`build.yml` は既に25.6前提のため維持。
     PR #3 のSDK 26.5要求は入手経路に存在しないため、25.6整合で解消とする）。
  2. SDK不要の局所試験（`core.yml`）を独立実行可能にする。
  3. 実バイナリのビルド・aexlo比較はtoken更新後に実施可能。
     現時点は `NOT_RUN` として記録する。

## SDK 25.6 整合

- 許諾済みSDKは `AfterEffectsSDK_25.6_61_{win,mac}.zip` のみ。SDK 26.5は入手不可。
- token更新手順（user操作）: `my-ae-sdk-storage` のrelease `sdk` を参照可能な
  tokenをGitHub secretsの `AE_SDK_DOWNLOAD_TOKEN` に設定する。設定後は
  `build.yml` のMac/Win両jobがSDK取得から再開し、コンパイル検証が可能になる。

## 本PR（Issue #1 基盤整備）での検証と NOT_RUN 一覧

実施: skills復元検証（fresh clone + `bunx skills install --frozen-lockfile`）、
`mise run test:core` stub動作確認。

NOT_RUN:
- 実バイナリビルド（build.yml）: SDK token失効により取得失敗（上記）。
- aexlo比較: `verify/aexlo/` 未実装 + 実行環境不可。
- ae-a8n実AE検証: ホスト不在。
- C++・PiPL変更のcompile検証: 本環境にSDK・コンパイラ不在。**未compile検証**
  として扱い、token更新後にCIで検証する。
