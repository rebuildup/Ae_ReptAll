# AGENTS.md — Ae_ReptAll dispatcher

## プロジェクト目的と境界
- AE effect plugin「ReptAll」（match name `361do ReptAll`, category `361do_plugins`）の開発。
- 対象ホスト: After Effects（Win x64 / Mac arm64+x64）。ビルド整合は Adobe AE SDK **25.6**（許諾済み入手経路は `rebuildup/my-ae-sdk-storage` release `sdk` のみ。26.5 は入手不可）。
- SDK本体・資格情報はコミットしない。SDKは外部参照のみ。

## 正本
- 正本は GitHub（本リポジトリ）。released state = 既定ブランチ `master`。
- active release branch: `release-1-2-0`（PiPL version 1.2.0。1.1.0 の次のminor。命名根拠は `docs/adr/ADR-0001`、bumpはRelease PR）。
- 仕様・経緯は ``docs/`・`docs/adr/`、作業は Issue / PR で管理。ticket branch は Issue番号のみ（例: `1`）。

## bootstrap
```sh
mise install            # bun / xcodegen 等のツール
mise run skills-bootstrap  # skills-lock.json からSkill実ファイルを復元
mise run test:core      # SDK不要のRustコア試験（crates/ は Issue #4 で追加）
```

## 作業開始の流れ
1. Issue番号と同じ名前のbranchを作る。
2. meaningful commit（英語・`<prefix>: <title>` 形式）を積む。
3. pushして release branch 向けの PR を作る。局所検証・NOT_RUNを本文に明記する。
4. 一時出力は `.tmp/` 配下のみ。text search は `rg`。（SUPERVISION §3 house rule の転記）

## 実機・GUI検証の境界
- 実AE検証は **ae-a8n（ido-bata/ae-a8n）経由のみ**を認定する。未認定経路・fallback による「動いた」報告は検証扱いしない。
- aexlo（potistudio/aexlo）はホスト外ロード・描画比較用。実行は CI（win/mac）設計。
- 実行できない検証は NOT_RUN と理由を記録し、**成功扱いしない**。

## Skill routing
- aude-skills の版確認・Skill追加・更新: **skill-selection**
- 仕様解釈の分岐・判断返し: **engineering-decisions**
- 文章（docs・Issue・PR本文）を残す前: **writing-discipline**
- コード変更の前: **code-naming** + **system-quality**

## 能力ごとの担当表
| 能力 / 場面 | 担当 Skill | 手動起動 |
| --- | --- | --- |
| コードの命名・構造判断 | code-naming | `.agents/skills/code-naming/SKILL.md` |
| 全体品質の設計・維持 | system-quality | `.agents/skills/system-quality/SKILL.md` |
| Issue/PR/統合・GitHub手順 | github-delivery | `.agents/skills/github-delivery/SKILL.md` |
| 判断返し・ADR記録 | engineering-decisions | `.agents/skills/engineering-decisions/SKILL.md` |
| 正しさの保証計画 | correctness-assurance | `.agents/skills/correctness-assurance/SKILL.md` |
| ticket PR land条件の照合 | quality-gate | `.agents/skills/quality-gate/SKILL.md` |
| 実行失敗からの復帰 | agent-recovery | `.agents/skills/agent-recovery/SKILL.md` |
| 実機での調査・再現 | debug-execution | `.agents/skills/debug-execution/SKILL.md` |
| 作業再開・オンボーディング | onboarding | `.agents/skills/onboarding/SKILL.md` |
| Skill選定・更新 | skill-selection | `.agents/skills/skill-selection/SKILL.md` |
| 文章規律 | writing-discipline | `.agents/skills/writing-discipline/SKILL.md` |

- 採用根拠・見送り: `docs/adr/ADR-0002-skill-selection.md`。実ファイルは `.agents/skills/`（gitignore対象・`bunx skills install --frozen-lockfile` で復元）。
