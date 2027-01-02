# ref/ — 旧実装参照harness（Issue #4）

旧実装の描画カーネルを**改変なし**でcompileし、golden生成・契約抽出・bench比較に
使用する参照実装。SUPERVISION.md §5.3準拠。

## 構成

| パス | 役割 |
| --- | --- |
| `legacy/ReptAll.cpp` `.h` `ReptAll_Strings.*` | baseline `44af0d364647fd9ff64f0817b65021e12fb42e1e` からの一括snapshot（**編集禁止**。作業treeでは読み取り専用属性を付けているが、gitは通常の許可bitしか保存しないため、clone後は属性なしで平易に書き換え可能。改変防止はこの「編集禁止」規約と `make check-golden` の再現性検査が担保）。ホスト層の差し替え後も旧カーネルの正本として保持 |
| `legacy/ReptAllPiPL.r` `legacy/build/` | baseline の PiPL とビルド定義のsnapshot（独立レビュー Minor-4。内容は `legacy/build/README.md`） |
| `../external/adobe-sdk-stubs/` | AE SDKヘッダの最小stub（`AE_Effect.h`, `AE_GeneralPlug.h`, `AE_EffectCBSuites.h`, `AEGP_SuiteHandler.h`, `Param_Utils.h`, `String_Utils.h`, `AE_Macros.h`, `AE_EffectPixelFormat.h`, `AEConfig.h`, `entry.h`, `AE_EffectCB.h`, `AFEXX_ChannelDepthTpl.h`, `stub_config.h`） |
| `../external/adobe-sdk-stubs/stub_impl.cpp` | stub suite実装（後述の代替箇所） |
| `harness_main.cpp` | harness本体（`legacy/ReptAll.cpp` を同一TUにinclude）。`--golden` / `--stability` / `--order-sensitivity` / `--contract` |
| `render_case.h` | ケース共通部（決定的パターン生成・旧Render()呼出ドライバ・opacity勾配用の直接駆動 `ref_render_case_direct`） |
| `render_api.cpp` | bench比較用C ABI（`reptall_ref_render_frame` / `reptall_ref_generate`）。`make lib` で `libreptall_ref.a` |
| `Makefile` | `make` / `make golden` / `make stability` / `make order-sensitivity` / `make contract` / `make lib` / `make check-golden`（check-goldenはorder-sensitivity検査も含む） |

AE SDK stub は `external/adobe-sdk-stubs/` に置く。ファイル名は Adobe SDK
（Examples/Util）の producer-assigned layout をそのまま踏襲しており、
legacy kernel の `#include "Param_Utils.h"` 等が改変なしで解決できるようにする
ためである。

## suite呼び出しの代替箇所（記録・SUPERVISION §5.3）

`legacy/ReptAll.cpp` はバイト単位で改変していない。AE suite機構のみ以下のstubで代替:

| # | 旧コードの呼び出し（旧ReptAll.cpp内の場所） | stubの挙動 |
| --- | --- | --- |
| 1 | `AEGP_ConvertEffectToCompTime`（ComputeCopyTransforms） | 常に `{0,1}` を返す |
| 2 | `AEGP_GetEffectCamera`（同上） | `g_stub_config.camera_layerH` を返す |
| 3 | `AEGP_GetLayerToWorldXform`（同上） | `g_stub_config.camera_matrix` をコピー |
| 4 | `AEGP_GetLayerStreamValue(ZOOM)`（同上） | `g_stub_config.focal_length` を返す |
| 5 | `FillMatteSuite2::fill/fill16/fill_float`（RenderCopies） | rowbytesを尊重してクリアピクセルを行単位で塗る（paddingは触らない） |
| 6 | `PF_WorldSuite2::PF_GetPixelFormat`（RenderCopies） | `g_stub_config.pixel_format` を返す |
| 7 | `ANSICallbacksSuite1::sprintf`（About） | `vsnprintf` |
| 8 | `PF_ABORT` / `ERR`（RenderCopies等） | abortはno-op（harnessにhostなし）。`ERR`は本来のidiomのまま |
| 9 | `PF_REGISTER_EFFECT_EXT2` / `PF_ADD_SLIDER` / `PF_ADD_FLOAT_SLIDERX`（登録系） | 登録内容を `g_param_registry` に記録（`--contract` でJSON化） |

型の便宜的な定義（実SDKと意味が同じ最小定義）: `PF_WORLD_IS_DEEP` は
`PF_EffectWorld.flags` のbit0、`A_long` は Linux 64bit `long`、`PF_Err` 系は
`AE_Effect.h` stubの値。ピクセル構造体のメモリ順は実SDKと同じ A,R,G,B。

## 決定的浮動小数

- build: `g++ -O2 -std=c++17 -ffp-contract=off -fno-fast-math -Wno-changes-meaning`
  **`-ffp-contract=off` 固定が参照契約**（SUPERVISION横断裁定。
  GCCの既定の縮約設定はプラットフォーム/標準モードで異なり、旧カーネル自身の
  32bpp出力がFMA縮約で変化することがsep_colorのCI実証で確認済み。
  32bppのプラットフォーム横跨bit一致は旧実装の性質として保証外）。
  （`-Wno-changes-meaning` は Adobe の `AEGP_SuiteHandler` accessor命名idiom
  （suite typedefと同名のメソッド）を gcc 14 が拒否するため）
- goldenケースの回転角度・倍率・カメラ前方ベクトルは、libmの
  `cos/sin/pow/sqrt` が跨バージョンで同一結果を返しやすい値
  （0°/30°、0.5/2の冪、軸並行fwd）を選定。ref再生成は同一libm環境
  （glibc ≥ 2.28 で sin/cos/pow の実装は不変という前提。CI ubuntu-latest
  で `make check-golden` による再現性確認を実施）。

## 入力パターン仕様（`ref_generate_pattern`）

LCG `s = s * 1664525 + 1013904223`（seedはケース固定）。

- pattern 0: グラデーション+ブロック。`((x/8 + y/8) % 7) == 3` のブロックは
  完全透明、`(x*13 + y*7) % 11 == 0` の画素は完全不透明、それ以外は部分透明。
  色は `(x*7, y*11, (x+y)*3) & 255`。事前乗算済み（`ch = ch * a / max`、切捨て）。
- pattern 1: ほぼ完全透明+まばらな不透明ブロック（skip経路の反例用）。
- 深度変換: 8bit値 `v8` から `v16 = (v8 * 32768 + 127) / 255`、
  `f32 = v16 / 32768.0f`。
- 出力バッファのpaddingとorigin前方は `ref_prefill`（別LCG系列）で埋め、
  kernelが書かないことをgolden比較で検証できるようにする。
