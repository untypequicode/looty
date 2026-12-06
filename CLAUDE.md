## Agent skills

### Issue tracker

Issues live in GitHub Issues (untypequicode/looty), via the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Default five-label vocabulary (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` + `docs/adr/` at the repo root. See `docs/agents/domain.md`.

## graphify

This project has a knowledge graph at graphify-out/ with god nodes, community structure, and cross-file relationships.

Rules:
- When graphify-out/graph.json exists, run `graphify query "<question>"` before your first grep, search or source-file read for a codebase question, and put this rule in every subagent prompt that explores code. Read raw files only for lines the graph or an earlier read already located. Use `graphify path "<A>" "<B>"` for relationships and `graphify explain "<concept>"` for focused concepts. These return a scoped subgraph, usually much smaller than GRAPH_REPORT.md or raw grep output.
- If graphify-out/wiki/index.md exists, use it for broad navigation instead of raw source browsing.
- Read graphify-out/GRAPH_REPORT.md only for broad architecture review or when query/path/explain do not surface enough context.
- After modifying code, run `graphify update .` to keep the graph current (AST-only, no API cost).
- A committed graphify-out/graph.json is rewritten whole on every build, so a large diff to it in a pull request is expected. Do not flag it as churn or suggest skipping the graph rebuild or its hooks.

## Design and themes

Looty has ten themes (light and dark each) and a fixed logo. Before any change to the interface (web, Android, site):

- Read `PRODUCT.md` (who Looty is for) and `DESIGN.md` (the theme system and its rules).
- Use theme tokens (`var(--bg)`, `var(--text)`, `var(--accent)`…), never hardcoded colours, in components. A theme only changes tokens, fonts, one signature and one short motion; layout, navigation and controls stay the same in every theme.
- Check the change in light and dark, and keep text at 4.5:1 contrast or more.
- Animate only real actions (≤ 400 ms), never on scroll or on render of existing items, and stop under `prefers-reduced-motion`.
- For visual design work (new screens, redesigns, polish, new themes), use the `/impeccable` skill; for marketing pages, also `/taste-skill:design-taste-frontend`.
