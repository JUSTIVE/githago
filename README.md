# githago

A native macOS git client, written in Rust on [Native Shell](https://nsh.dev)
(nsh 0.6.1: `nsh-core`, `nsh-base`, `nsh-platform-macos`). The window is made of
AppKit views; every repository operation runs the `git` command line, and GitHub
goes through `gh`, so the app never holds a token.

![The history of a repository](docs/screenshot.png)

![A commit's diff](docs/diff.png)

## Features

What is done and what is not is tracked item by item, with evidence, in
[docs/quality.md](docs/quality.md). In short:

- **Everyday git**: open repositories as tabs; work tree status kept current by
  polling; stage, unstage and discard files, hunks or lines (a discard keeps a
  copy on the stash list); commit and amend; branches with ahead/behind counts,
  rename, delete, upstream; merge; rebase onto, reword, drop and move commits;
  cherry-pick, revert, reset; light and annotated tags; stashes; remotes, fetch,
  pull, push, force push with lease; Undo and Redo of githago's own operations.
- **Conflicts**: a stopped merge, rebase, cherry-pick, revert or stash pop stays
  in progress with a banner (Continue, Skip, Abort); take ours or theirs per file
  or per region, mark resolved.
- **History**: a commit graph, paged for long histories; keyboard navigation;
  search by message, author, id or path; a file's history (following renames) and
  its blame; commit details.
- **Diff**: unified and split, syntax colours, word-level changes.
- **GitHub**: open pull requests and issues through `gh`; check out a pull
  request.
- **App**: a command palette (⌘K), a menu bar with shortcuts, Settings
  (appearance, repositories, pull strategy, background fetch, GitHub sign-in
  state), light and dark.

Not there yet: clone and init, interactive rebase UI, submodules and LFS, pull
request detail and CI status, an `.app` bundle, signing, localization.

## Requirements

- macOS 14 or later (nsh's macOS platform).
- Rust 1.97 or later (`rust-version` in `Cargo.toml`, edition 2024). There is no
  `rust-toolchain` file; the current stable works.
- `git` on the `PATH`.
- Optional: [`gh`](https://cli.github.com), signed in, for pull requests and
  issues.
- Optional, for the models: [everystate](https://github.com/mattzcarey/everystate)
  (`brew install mattzcarey/tap/everystate`).

## Build and run

```sh
cargo run -- <path/to/repository>     # opens it, beside last time's tabs if "reopen at launch" is on
cargo run --release -- <repository>
```

The open tabs are kept in `~/Library/Application Support/githago/workspace.json`
and the settings in `settings.json` beside it.

- `GITHAGO_EPHEMERAL=1`: open only the repository given, and neither read nor
  write the saved tabs or settings (screenshots, reviews).
- `GITHAGO_APPEARANCE=light|dark`: this run's appearance, not saved.
- `GITHAGO_SCENE=<scene>` (debug builds): open the window in a given state; the
  scenes are listed in `src/shell/scene.rs`. `scripts/shot.sh <repo> <out.png>
  [scene] [light|dark]` takes a screenshot of one.
- `NSH_FPS=hidden`: nsh's frame monitor, one `nsh::fps` line a second on stderr.

## Install

```sh
scripts/install.sh                    # builds githago.app and puts it in /Applications
scripts/install.sh --open             # and opens it
```

It builds the release bundle with `scripts/bundle.sh` (binary, Info.plist,
icon, ad-hoc signature), quits a running githago, and replaces
`/Applications/githago.app`. `INSTALL_DIR` puts it elsewhere (for example
`~/Applications`); `scripts/bundle.sh` alone leaves the bundle in
`target/bundle/` without installing it.

## Tests

```sh
cargo test                            # unit tests and the headless UI tests
cargo clippy --all-targets
scripts/specs.sh                      # every model run listed in specs/README.md
scripts/specs.sh Watcher              # only the runs whose line mentions Watcher
```

The UI tests in `tests/` drive the app with `nsh_testing::Headless`: the real
component tree on nsh's engine, without a window, against throwaway repositories
made with `git` in a temporary directory.

`specs/` holds TLA+ models of the concurrent and stateful parts, checked with
everystate. Each line of the list in `specs/README.md` is one run, with the exit
status it must have in its comment: 0 passes, 12 is a safety violation (a
mutation the model must catch, or an open finding), 13 a liveness one. A single
run is, for example:

```sh
cd specs && everystate -config WatcherNoDebounce.cfg Watcher.tla; echo $?   # 12
```

`scripts/specs.sh` runs them all and lists any run whose exit differs from its
comment.

## Architecture

- `src/git.rs`, `src/actions.rs`, `src/operation.rs`, `src/hunks.rs`,
  `src/find.rs`, `src/undo.rs`, `src/graph.rs`, `src/github.rs`, `src/palette.rs`,
  `src/commands.rs`, `src/settings.rs`: plain Rust with no nsh in it, unit tested
  in place. The repository snapshot read through `git` (`Snapshot::load`); a
  commit's context-menu actions; merges, conflicts and remotes; partial staging
  patches; history search, file history and blame; Undo; the graph's lanes; `gh`;
  the palette's matching; the menu bar as data; the settings file.
- `src/store.rs` (and `src/store/`): one repository's state as signals, owned by
  the store; views read the signals and call `Store` methods, never write them.
  Git runs in `blocking(..)` inside `spawn`, behind a busy gate, with generations
  so an older read never lands over a newer one.
- `src/workspace.rs`: the open repositories (one `Store` each), the tab shown, and
  the list saved between launches. `src/prefs.rs`: the settings while the app runs.
- `src/shell/`: the window and its panes (repository rail, toolbar, sidebar,
  history, details, changes, diff, file view, palette, prompts, Settings, menu
  bar), composed from `ui` controls.
- `src/ui/`: githago's own design system: theme tokens (`theme.json`, light and
  dark), icons, and the styled controls the panes use. Panes use no raw colours.
- `specs/`: the TLA+ models, their configurations (the code, suggested fixes,
  mutations that must fail) and the open and resolved findings.
- `docs/design/`: the design briefs; `docs/quality.md`: the quality bar and its
  status.

## How it is built

Changes are made by a workflow of Claude Code sub-agents described in
[docs/workflow.md](docs/workflow.md): a designer writes a brief in
`docs/design/`, an implementer builds it and runs build, tests and clippy, then a
design reviewer (screenshots in light and dark), a rigor reviewer (TLA+ models in
`specs/` with mutations that must fail) and a performance reviewer check it in
parallel; open blockers go back to the implementer for at most two rounds before
the change is committed.

## License

MIT; see [LICENSE](LICENSE).
