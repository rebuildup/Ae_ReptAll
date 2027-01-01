# ReptAll 描画コア契約（render-core contract）

- Status: accepted（Issue #4 実装PR）
- 基準SHA（旧実装）: `44af0d364647fd9ff64f0817b65021e12fb42e1e`（master）
- 本書は SUPERVISION.md §5 共通契約の ReptAll 版。実装とテスト
  （`core/render-core/tests/contract.rs`）が本契約を固定する。
- 機械抽出証跡: `verify/contract/legacy_params.json`（`make -C ref contract` が
  baseline snapshotから生成。登録8件 vs 報告24件の旧不一致を記録）。

## 1. 登録情報（PiPL・登録関数）

| 項目 | 値 | 定義場所 |
| --- | --- | --- |
| 登録名 (Name) | `ReptAll` | `ReptAllPiPL.r` / `PluginDataEntryFunction2` |
| Match Name | `361do ReptAll` | 同上 |
| Category | `361do_plugins` | 同上 |
| Entry point | `EffectMain` | 同上 |
| Support URL | `https://github.com/rebuildup/Ae_ReptAll` | 同上 |
| AE_Effect_Version | 557057 (1.1) | `ReptAllPiPL.r` |
| Version (PF_VERSION) | 1.1.0 DEVELOP build 1 | `ReptAll.h` |
| Global out_flags | `0x02000000` (`PF_OutFlag_DEEP_COLOR_AWARE`) | PiPL / `GlobalSetup` 一致 |
| out_flags2 | 6 (`I_USE_3D_CAMERA \| I_USE_3D_LIGHTS`) | PiPL / `GlobalSetup` 一致 |

**baseline との差分（独立レビュー Minor-4）**: baseline
`44af0d3` の PiPL は Global OutFlags `0x06000000`（DEEP 0x02000000 |
FLOAT 0x04000000 の宣言）だったのを、**base PR #2 が `0x02000000` に
改変済み**（GlobalSetup の `out_data->out_flags` 実測と一致させ、AE適用時の
global outflags mismatch を回避するため。32bpp float は本SDKでは
out_flags2 側の扱い）。**baseline の契約値は `ref/legacy/ReptAllPiPL.r`
（編集禁止snapshot）が正本**。ビルド定義の baseline snapshot は
`ref/legacy/build/`（README参照）。

## 2. パラメータ契約（ParamsSetup 登録順）

index 0 は暗黙の入力レイヤ。`out_data->num_params = REPTALL_NUM_PARAMS = 9`
（入力レイヤ + 登録8件）。

| index | UI名 | 型 | 範囲 | 既定値 | 精度/表示 | disk ID |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | （入力レイヤ） | layer | — | — | — | — |
| 1 | Copies X | slider (int) | 1..10 | 3 | — | 1 (`COPIES_X_DISK_ID`) |
| 2 | Step X | float slider | -500..500 | 0.0 | tenths | 4 (`STEP_X_DISK_ID`) |
| 3 | Step Y | float slider | -500..500 | 0.0 | tenths | 5 |
| 4 | Step Z | float slider | -500..500 | 0.0 | tenths | 6 |
| 5 | Step Rotate X | float slider | -360..360 | 0.0 | tenths | 7 |
| 6 | Step Rotate Y | float slider | -360..360 | 0.0 | tenths | 8 |
| 7 | Step Rotate Z | float slider | -360..360 | 0.0 | tenths | 9 |
| 8 | Step Scale | float slider | 10..200 | 100.0 | tenths, percent表示 | 10 (`STEP_SCALE_DISK_ID`) |

UI表示名は `ReptAll_Strings.cpp` の strings 表による（登録名 "3D Repeater"、
パラメータ名 "Copies X" 等）。

### num_params 契約修正（Issue #4、監督承認済み）

旧 `ReptAll.h` は未登録の将来枠（PARAMETER_SPEC.md Phase 2+）まで含めた24個の
enum を `REPTALL_NUM_PARAMS` とし、`out_data->num_params` が **24を報告**した一方、
ParamsSetup の実際の登録は **8件** だった。AEは「パラメーターカウントが一致しません」
を報告し効果を適用できなかった（PR #3 の未解決事項）。

修正: enumを実際の登録順に一致させ `REPTALL_NUM_PARAMS = 9` とした。あわせて
ExtractParameters が読む index が実際の登録順と一致するように揃えた
（旧enumでは `params[REPTALL_STEP_X]` などが登録済みindexとずれ、
`num_params=9` 環境下では範囲外参照となるため、修正は両者セットで必要）。

- disk ID（AEP保存キー）は一切変更していない。効果は旧版でAEに適用不能だった
  ため、保存値互換性の実害はない（想定）。将来パラメータは登録順に追記し、
  disk IDを固定のまま維持する。
- **旧・新インデックス対応表**: `core/render-core/tests/contract.rs`
  （`legacy_enum_index_table_frozen`）に旧24枠（`ref/legacy/ReptAll.h`）と
  新登録順9の両表を固定した（監督裁定 2027-01-01 項2）。
- **内部enum indexの整列はdisk ID・保存順・AEP互換に影響しない根拠**:
  整列が影響するのは実行時パラメータ配列の添字（`params[REPTALL_*]`）のみ。
  AEP保存は各パラメータの disk ID（`PF_ParamDef.u.id`、本修正で不変）を
  キーに行われ、配列の添字順に依存しない。旧index 9..23 は未登録であり
  保存された実体が存在しないため、添字の詰め替えで失われる保存値はない。
- **適用不能の解消自体は実機検証待ち = NOT_RUN**（本環境にAE/SDKなし）。

## 3. 対応深度・描画経路

| 深度 | ピクセル | スケール | 経路 |
| --- | --- | --- | --- |
| 8bpp | 論理4ch premultiplied u8×4 | 0..255 | kernel 8bit 経路 |
| 16bpp | 論理4ch premultiplied u16×4 | 0..32768 (AE 0..32768) | kernel 16bit 経路（`PF_WORLD_IS_DEEP`） |
| 32bpp | 論理4ch premultiplied f32×4 | 0.0..1.0 | kernel float 経路（`PF_GetPixelFormat == ARGB128`） |

**PiPL out_flags との関係（独立レビュー Minor-4）**: baseline PiPL は
`0x06000000`（FLOAT_COLOR_AWARE 0x04000000 も宣言）だったが、
base PR #2 で PiPL を GlobalSetup 実測の `0x02000000`
（DEEP_COLOR_AWARE のみ）に改変済み。32bpp 対応は
`PF_GetPixelFormat` の実測経路（上表）で判定され、PiPL の
FLOAT ビット宣言に依存しない。**baseline の PiPL 契約値は
`ref/legacy/ReptAllPiPL.r` snapshot を参照**（§1の差分メモも参照）。

### チャネル順（ SUPERVISION 横断裁定 2027-01-01 準拠 ）

深度のチャネル指定は**論理4ch premultiplied**とし、物理メモリ順は
**AEネイティブ順（`PF_Pixel` = `{alpha, red, green, blue}` = ARGB順）をそのまま**
渡す。swizzle（BGRA等への並べ替え）は禁止・bit互換が前提。本実装の
Rustコア・FFI・ref harness stubはすべてAEネイティブ順で読み書きし、
golden試験はref harness（旧実装）の出力とバイト比較することで順序の
正しさを固定している。

### 浮動小数の縮約（FMA）について

ref harness は `-ffp-contract=off` 固定ビルドを**参照契約**とする
（GCCの既定はプラットフォーム/標準モードで異なるため。sep_color のCI実証で
旧カーネル自身の32bpp出力がFMA縮約で変化することが確認済み）。
したがって **32bppのプラットフォーム横断bit一致は旧実装の性質として保証外**。
8/16bppの整数経路は縮約の影響を受けず、丸め演算が同一である限り
bit一致する。本リポジトリの32bpp goldenは「同一libm・同一縮約設定の
環境」での等価性を検証するもの（CIの`make check-golden`はubuntu-latest
上でこの条件を満たす）。

ホストは出力ワールドの深度検出（`PF_WORLD_IS_DEEP` + `PF_WorldSuite2`）を
行い、入力・出力同一の depth code をC ABIに渡す。`PF_OutFlag_DEEP_COLOR_AWARE`
（16bpc）のみがPiPLで宣言されており、float 32bpp はコード上サポートするが
PiPL宣言は旧来のまま変更しない（契約保存）。

## 4. カーネル数学（旧実装からの操作順固定）

`core/render-core/src/kernel.rs` は旧 `ReptAll.cpp` の
`ComputeCopyTransforms` / `SortCopiesByDepth` / `RenderCopies` /
`SampleBilinearTmpl` / `CompositePremult*` / `ApplyTransform2DOptimized` を
**演算順も含めて**移植（f64中間演算、u8/u16/f32への縮小点も同一）。

- 前提: ステップ倍率 `pow(ratio, n)`、回転 `cos/sin`、カメラ前方ベクトルの
  `sqrt` 正規化は旧実装と同一の libm 呼び出し（同一マシンでビット一致）。
- ソート: `camera_depth` 昇順。旧 `std::sort` は要素数 ≤ 16 で挿入ソート
  （同値は順序保存）。Rust の stable sort と一致。要素数上限は
  `MAX_COPIES = 1000`（スライダ上限制約により実質 ≤ 10）。
- **唯一の意図的な最適化**: コピーごとの描画領域絞り込み（bbox culling）。
  旧実装が「サンプルalpha=0のため合成をskip」する出力画素を反復から除外する。
  出力は全域反復と厳密に同一（bboxは逆写像の保守拡大 +2px、非有限値時は
  全域フォールバック）。性能は ADR-0005 参照。

## 5. C ABI（`reptall_render_frame`）

共通骨格（SUPERVISION §5.2 / `templates/render-ffi-skeleton.rs`）どおり:
`AcStatus`（Ok/NullArgument/InvalidGeometry/BufferTooSmall/UnsupportedDepth/
Misaligned/Aliased/Overflow/Panic/Internal）、`AcGeometry`、`AcBuffer`
（ptr/geom/depth）、`AcParams`（製品固有）、引数検査（null/幅/高さ/row_bytes/
深度/バッファ長/整列/別名）、`catch_unwind`（panicを境界外へ出さない）、
グローバル可変状態なし（並行実行安全）。

製品固有:

- 関数名: `reptall_render_frame(params, input, output, temp, err)`。
  `temp` はReptAllでは未使用（NULL可、ABI共通形のため存在）。
- `AcParams`（`core/render-ffi/include/reptall_ffi.h` の `ReptAllParams` と同一）:
  `copies[3]`、`base_position/rotation/scale`、`step_position/rotation/scale`、
  `opacity_start/end`、`has_camera`、`camera_pos[3]`、`camera_fwd_raw[3]`
  （`-camera_matrix.mat[2][*]` の生値。正規化はコア側）、`focal_length`。
  単位変換（slider値、float slider値）はホスト側で完了した値のみ渡す。
- ステータス→`PF_Err` 写像: `Ok → PF_Err_NONE`。それ以外は
  `PF_Err_INTERNAL_STRUCT_DAMAGED`（パラメータ範囲はホストが旧来の
  `PF_Err_BAD_CALLBACK_PARAM` 検査で事前拒否するため、FFI側の
  `Internal` は到達不能防御）。

## 6. ホスト層の責務（変更後）

ホスト（`ReptAll.cpp`）に残す: SDK呼出（入力レイヤcheckout、`PF_GetPixelFormat`、
FillMatte相当はコア内clearに置換）、AEGPカメラ取得
（`AEGP_ConvertEffectToCompTime` / `GetEffectCamera` / `GetLayerToWorldXform` /
`GetLayerStreamValue(ZOOM)`）、パラメータ単位変換、コピー数検証、深度検出。

- **AcquireCamera のエラー経路の差（独立レビュー Minor-6）**: 旧実装は
  カメラ取得suiteの失敗を `ERR` で `ComputeCopyTransforms` → `Render()` へ
  伝播しフレーム描画全体を失敗させていた。現行ホストの `AcquireCamera` は
  suite失敗を関数内で受けて**カメラなし（`has_camera=0`）へフォールバック**
  し、描画は続行する。これは「カメラが取れない=カメラなし投影で描画」
  （AEのセッション外・レンダーキュー等で発生し得る）という挙動に寄せた
  意図的な緩和である。エラーで描画を落とす旧挙動が要件である場合は
  ホスト側で AcquireCamera の戻りにエラーを持たせる変更が別途必要
  （実機挙動確認は ae-a8n の検証対象）。

- **PF_ABORT**: 旧実装は行単位でabort確認していた。frame単位C ABIのため
  フレーム間のみになる（監督承認 2027-01-01 項3）。**トレードオフ**:
  大規模フレーム描画中の中断レスポンシブネスが低下する（abort検出が
  フレーム単位に粗くなる）。旧実装の行単位確認と比べ、ユーザのESC操作に
  描画完了まで反応できない時間が生じうる。最大コピー数10×4Kでも
  1フレーム数百ms程度のため実害は小さいが、必要なら行群単位ABIへの
  拡張を別Issueとして検討する（ADR-0004に記録）。

## 7. 等価性受入（verify/golden）

- 固定入力8ケース（単一/多数・同一深度/回転/縮小/カメラ前後交差/画面外/
  透過/カメラ+画面外）× 深度8/16/32 = 24ケース。全ケース余白付きstride・
  異原点（バッファ先頭オフセット）・透過入り。
- 整数深度（8/16bpp）: **バイト完全一致**（goldenテスト green）。
- 32bpp: ref反復実行ばらつき = 0（`make -C ref stability` で5反復同一確認）の
  うえ、許容差を「最大絶対誤差 ≤ 1e-6/チャネル、差分画素数・非有限値報告」
  と事前定義。実測は max_abs_err = 0、diff_pixels = 0、非有限値 0。
- 再現: `make -C ref golden` がコミット済み golden をバイト再現
  （`make -C ref check-golden` / CI）。

## 8. 検証入口とNOT_RUN

| 検証 | 入口 | 状態 |
| --- | --- | --- |
| 局所（SDK不要） | `cargo test --workspace --all-features`（core.yml / mise `test:core`） | 実施・green |
| golden再生成一致 | `make -C ref check-golden`（core.yml） | 実施・green |
| bench | `cargo bench -p render-bench` → `verify/bench/` | 実施（ADR-0005） |
| aexlo比較（旧vs新バイナリ） | `verify/aexlo/` + `.github/workflows/verify.yml`（workflow_dispatch, win+mac） | **NOT_RUN**（SDK token失効。更新後CIで実行） |
| 実AE検証 | `verify/ae-a8n/` | **NOT_RUN**（AE/OSホスト不在） |
| 実SDK compile（Win/Mac） | `build.yml` / `scripts/ae-macos.sh` | **NOT_RUN**（同上。C++変更はレビュー済み・未compile検証。ref stubに対する `-fsyntax-only` は実施済み） |
