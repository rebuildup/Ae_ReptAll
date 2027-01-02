# ref/legacy/build/ — baseline のビルド定義 snapshot（独立レビュー Minor-4）

baseline `44af0d364647fd9ff64f0817b65021e12fb42e1e` のビルド定義・PiPL
（編集禁止。現在のツリーの定義と対比するための参照正本）。

| snapshot | baseline でのパス |
| --- | --- |
| `../ReptAllPiPL.r` | `ReptAllPiPL.r`（PiPL。**Global OutFlags = 0x06000000** を宣言） |
| `ReptAll.vcxproj` | `Win/ReptAll.vcxproj`（Debug/Release × x64/ARM64） |
| `ReptAll.sln` | `Win/ReptAll.sln` |
| `ReptAllPiPL.rc` | `Win/ReptAllPiPL.rc`（PiPLTool 中間生成物） |
| `Mac-pipl.sh` | `Mac/build_pipl.sh` |
| `Mac-ReptAll.xcodeproj` | `Mac/ReptAll.xcodeproj`（旧xcodeproj。現行は plugins/ReptAll/project.yml/XcodeGen） |
| `Mac-ReptAll.exp` | `Mac/ReptAll.exp`（リンカ export） |
| `Mac_ReptAll.plugin-Info.plist` | `Mac/ReptAll.plugin-Info.plist` |

## 現在ツールとの差分の要点

- **PiPL Global OutFlags**: baseline は `0x06000000`
  （DEEP_COLOR_AWARE 0x02000000 | FLOAT_COLOR_AWARE 0x04000000 の宣言）。
  base PR #2（branch 1, `bcbfe49` 以前の採用時点）で
  **`0x02000000` に改変済み**。これは GlobalSetup の
  `out_data->out_flags` 実測値と一致させる修正（AE適用時の
  "global outflags mismatch" 回避。詳しくは現行 `ReptAllPiPL.r` の
  コメントと docs/render-core-contract.md §1）。
  **baseline の契約値はここの snapshot が正本**。
- Win ARM64 構成（Debug|ARM64 / Release|ARM64）は baseline から存在し、
  PiPL の `CodeWinARM64` と対応する。現行定義の cargo/target 扱いは
  `Win/ReptAll.vcxproj` と docs/build-rust-core.md 参照（独立レビュー Major-1）。
- Mac は baseline が旧 `Mac/ReptAll.xcodeproj` + `build_pipl.sh`、
  現行は `plugins/ReptAll/project.yml`（XcodeGen）。本PR（Issue #4）は plugins/ReptAll/project.yml に
  Rust staticlib の preBuildScripts/lipo を追加した
  （docs/build-rust-core.md）。
