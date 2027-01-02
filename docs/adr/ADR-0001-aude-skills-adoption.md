# ADR-0001: aude-skills v0.21.0 の採用と project-init 0.3.0 からの移行

- Status: accepted
- Date: 2027-01-01
- Related: PR #2（本branch `1`）, Issue #1, ADR-0002, ADR-0003

## 決定

開発基盤のSkill群を **rebuildup/aude-skills v0.21.0**（tag `v0.21.0`, commit
`1f0a4c5a33ad1a9d7294b98f1b15afc1de375df2`）に移行する。従属文書として
同版の `constitution/CONSTITUTION.md` と `organization/profiles/release-driven-solo.md`
を出典付きでコピーし、`skills/skill-selection/SKILL.md` の手順に従って
能力ごとの担当Skillを選定・導入する（選定結果は ADR-0002）。

## 背景

- 本branchの旧コミット（`0cf8c0f`..`8b1c12b`、PR #2）は **project-init 0.3.0**
  のSkill 19件を導入していた。**project-init は同一repositoryが aude-skills
  に改名されたものであり、別系統への乗り換えではなく継続的な移行**である。
- 横断監督の定めた共通基盤は「最新正式版 v0.21.0」であり、全製品で同一tag/SHAに
  揃えることで、Skills起因の挙動差を製品間で排除する。

## 採用の記録

- 採用版: tag `v0.21.0` / commit `1f0a4c5a33ad1a9d7294b98f1b15afc1de375df2`
  （`skills-lock.json` の各entryの `commit` fieldが同SHAをpinする）。
- 導入コマンド:
  - `bunx skills add rebuildup/aude-skills --skill code-naming system-quality github-delivery engineering-decisions correctness-assurance quality-gate agent-recovery debug-execution onboarding skill-selection --gitignore -y`
  - `bunx skills add rebuildup/writing-skills --skill writing-discipline --gitignore -y`
    （外部Skillは `rebuildup/writing-skills` をpin。lockの `commit` 参照）。
- Skill実ファイル（`.agents/skills/`）は gitignore 対象とし、
  `bunx skills install --frozen-lockfile` で新規cloneから復元する
  （復元検証の証跡は PR #2 本文）。
- 旧project-initのlock entryのうち非採用12件は本移行でlockから除外した。
  旧lock・旧実構成はbranch `1` の旧コミットに残っており、PR履歴から参照可能。

## 推移依存

導入したSkill間の `requires-skills`（frontmatter）は全て採用集合内で充足する:

- `system-quality` requires `code-naming`（両方導入済み）
- `correctness-assurance` / `engineering-decisions` / `quality-gate` /
  `skill-selection` requires `system-quality`（導入済み）

外部依存はない（writing-discipline に `requires-skills` なし）。

## release branch `release-1-2-0` の命名根拠

- 現行 `ReptAllPiPL.r` の `AE_Effect_Version` は `557057 /* 1.1 */`、
  `ReptAll.h` は `MAJOR_VERSION 1 / MINOR_VERSION 1 / BUG_VERSION 0` を宣言する。
  すなわち現行 version は **1.1.0**。
- release branch 規約（SUPERVISION §2・監督裁定 2027-01-01）は
  **target version = 現行PiPL/CHANGELOG version の次の minor（全repo共通）**。
  1.1.0 の次のminorは **1.2.0**（規則どおり）であり、target release branchは
  `release-1-2-0` とする。
  （初出時に「本統合サイクルが 1.1.0 の最初のrelease」として `release-1-1-0` とした
  命名はこの規約に合わないため、監督裁定により rename した。旧branchは削除済み。）
- ticket PRではversion bumpを行わない（PiPL・CHANGELOG類は本PRの対象外）。
  次回以降のminorは PiPL/CHANGELOG を基準に別途判断する。

## 従属する変更

- `mise.toml`: `skills-bootstrap`（lockからの復元）/ `skills-update` /
  `test:core`（Issue #4で`core/`追加後に有効化する雛形）。
- CI: `.github/workflows/core.yml`（ADR-0003参照）。
- `docs/spec/render-core-contract.md` は Issue #4（コアPR）で作成する。
  基盤PRでは作成しない。
