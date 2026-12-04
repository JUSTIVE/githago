# Agents and the feature workflow

githago is built by five sub-agents (`.claude/agents/`) that one saved workflow
(`.claude/workflows/feature.js`) chains together.

| Agent | Does | Writes |
|---|---|---|
| `designer` | the brief: layout, states, tokens, keyboard, motion inventory, acceptance criteria, in the flat minimal style | `docs/design/<feature>.md`, `theme.json`, `src/ui/` |
| `implementer` | builds it; `cargo build`, `cargo test`, clippy and a screenshot pass | the code |
| `design-reviewer` | screenshots every state in light and dark, checks the brief and the finishing checklist | nothing |
| `rigor-reviewer` | correctness; models ordering and state in TLA+ and checks it with [everystate](https://github.com/mattzcarey/everystate), with a config that must fail | `specs/` |
| `perf-reviewer` | engine-thread work, binding scope, virtualization, git process count; measures on a large repository | benches only |

```
designer ─▶ implementer ─▶ ┌ design-reviewer ┐
                           ├ rigor-reviewer  ┼─▶ blockers/majors? ─yes─▶ implementer fixes ─▶ those reviewers again (≤ 2 rounds)
                           └ perf-reviewer   ┘          │no
                                                        ▼
                                               commit and push
```

Run it from Claude Code by asking for the `feature` workflow, with arguments:

```json
{ "request": "Show a stash's diff when it is selected", "visual": true, "repo": "/path/to/a/repo", "maxRounds": 2, "ship": true, "implModel": "sonnet", "implEffort": "medium" }
```

- `visual: false` skips the designer and the design reviewer, for changes with
  nothing to see.
- `ship: false` stops before committing.
- Fix rounds run only the tests near the change; the full suite runs at the first
  build and once more just before the commit. A re-review checks the findings that
  were open and the code the fix changed, not the whole change. The perf reviewer
  builds in its own target directory so it does not wait on the others' cargo lock.
- `implModel` / `implEffort` (default `sonnet` / `medium`): the model and effort
  of every implementer call (build, fixes, commit). The designer and the
  reviewers run on the session's model.
- It does not ship while a blocker or major finding is open or the tests fail;
  the result lists what is left.

Tools the agents use:

- `scripts/shot.sh <repo> <out.png> [scene] [light|dark]`: a screenshot of the window
  in a given state (scenes in `src/shell/scene.rs`, debug builds only), without
  touching the saved tabs.
- `everystate` (`brew install mattzcarey/tap/everystate`): `cd specs && everystate Foo.tla`.
  See `specs/README.md` for the models and open findings.
