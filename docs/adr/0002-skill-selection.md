# ADR-0002: Skill選定 — 能力と担当

- Status: accepted
- Date: 2027-01-01
- Related: ADR-0001, AGENTS.md

## 決定

aude-skills v0.21.0（tag `v0.21.0`, commit `1f0a4c5a33ad1a9d7294b98f1b15afc1de375df2`）
から次の10件、外部から1件を導入する。`skills-lock.json` が版をpinする。

## 能力 → 担当表

| 能力 / 場面 | 担当 | 主な使用場面 |
| --- | --- | --- |
| コードの命名・構造（新規実装・変更・リネーム） | `code-naming` | ReptAll.cpp / render core 実装時の最初の設計判断 |
| システム全体の品質・責務・階層 | `system-quality` | 実装・要求変更・設計再構成の全体整合 |
| GitHub Issue/PR・統合・release手順 | `github-delivery` | ticket運用・PR作成・release branch統合 |
| 仕様解釈の分岐・判断返し | `engineering-decisions` | 自律判断の境界確認・ADR記録 |
| 正しさの保証設計（不変条件・試験手段の選定） | `correctness-assurance` | 等価性検証・契約試験の設計（Issue #4/#6） |
| quality gate の設計・実行 | `quality-gate` | ticket PR のland条件照合 |
| 実行失敗・中断からの復帰 | `agent-recovery` | session/sandbox中断後の再開 |
| 実機での調査・再現（boundedな非侵襲route選定） | `debug-execution` | macOS/Windows実機での不具合調査 |
| 参入・復旧に必要なdocumentationの整備 | `onboarding` | AGENTS.md・docs整備 |
| Skill選定・版確認・更新 | `skill-selection` | aude-skills版更新時の再選定 |
| 持続する文章の規律 | `writing-discipline`（rebuildup/writing-skills, pin） | docs・Issue・PR・commit文章の作成前 |

## 見送ったSkillと理由

旧project-init 0.3.0から移行するにあたり、次の12件はlockから除外した。

| Skill | 見送り理由 |
| --- | --- |
| `agent-delivery-estimation` | 見積もり要求が本projectの運用に存在しない。リリース駆動の単独開発で見積もりの受け取り先がない。 |
| `design-refinement` | 本projectは仕様凍結済みのeffect plugin移行が主で、反復的な設計探索の場面がない。 |
| `herdr-runtime` | herdr runtimeを本projectで使用しない。 |
| `interaction-discipline` | 対話規律は AGENTS.md の作業規約で足りており、Skill二重管理になる。 |
| `linear-release-control` | Linear等の外部管理toolを使わない。正本はGitHub。 |
| `parallel-orchestration` | 並列orchestration基盤を持たない単独開発。 |
| `policy-evaluation` | 評価対象のpolicy systemが本projectに存在しない。 |
| `sandbox-runtime` | 本project固有のsandbox runtimeを運用しない。 |
| `secrets-management` | 管理対象のsecretはCIの `AE_SDK_DOWNLOAD_TOKEN` のみで、user管理・docs手順で扱う（ADR-0003）。 |
| `security-audit` / `security-maintenance` | 公開service・依存packageを持たないnative plugin repositoryであり、定常監査対象がない。必要になった時点で再選定する。 |
| `worktree-workflow` | worktree運用は本projectの作業規約に入っていない。 |

v0.21.0のcatalogにあり未導入の残り（`idea-discovery` 等）も同様に
「発火場面が本projectに存在しない」ため導入しない。追加が必要になった時は
`skill-selection` の手順で能力から判断し、本ADRを更新する。
