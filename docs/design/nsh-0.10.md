# nsh 0.10

githago moves from nsh 0.9.0 to 0.10.0 and puts the new release's features to
work where they make the app better. Every workaround githago built for a 0.9
limit is checked again against 0.10. Scope: this migration only. Version 0.1.30.

The nsh skills folder (`_vendor/nsh/skills`) is not on this machine. This brief
uses the crate source (`~/.cargo/registry/src/*/nsh-*-0.9.0/` against
`nsh-*-0.10.0/`, compared with `diff -r` and `rg`), the upstream release notes
(`gh release view v0.10.0 -R longbridge/nsh`; no crate ships a CHANGELOG), and
githago's own code. Every claim below about nsh was checked in that source.

Done before this brief was written, on a throwaway worktree that has since been
deleted:

- `cargo update` to 0.10.0, then `cargo check --all-targets`.
- `cargo clippy --all-targets`.
- 23 of the test binaries.
- `scripts/shot.sh` with the installed CLI.

Section 2 has the results.

## 1. Goal

Run githago on nsh 0.10 with nothing worse:

- It builds, all its tests pass, and every screen looks the same.
- History scroll, commit select and diff open on crepe are no slower, as
  measured in section 10.
- `scripts/shot.sh` keeps working.

On top of that, use what 0.10 adds where it serves the user:

- the mouse's back button goes back;
- a middle click closes a repository tab;
- history rows arrive with their author portraits already loaded;
- a wheel over a column strip stops at the history's true end after a page
  loads.

The user does nothing new. These are the gestures they already make in a
browser or Finder.

### How each principle is served

| Principle | In this design |
|---|---|
| **Clean, light, open, fast** | No new chrome, no new control and no new token. Portraits of the rows about to scroll in are asked for and loaded *before* those rows show, so a scroll shows faces rather than letters that change to faces a moment later. Nothing waits: the mouse's back button acts on the press. Section 10 holds the migration to "no slower" with numbers. |
| **Celebrate typography** | Unchanged on purpose. The type ramp, weights and `zoom::BASE` density stay githago's own. 0.10's new theme-driven Tailwind steps (`text-<step>`, `rounded-<step>`) do not touch githago: it sizes text through `typography::Type` and radii through `theme::radius`, not Tailwind steps. |
| **Alive in motion** | Every new path reuses an existing motion: the mouse's Back plays the Back button's exit, and a middle click plays the × button's close. Shared-element flights keep their 240 ms. Reduced motion is honoured exactly as today, because the motions are the same code. |
| **Content, not chrome** | The new inputs have no visible affordance. They are shortcuts onto content controls already on screen (Back, the tab's ×). The history's portraits fill in ahead of the scroll, so the content is complete when it arrives. |
| **Authentically digital** | 0.10's `fadingEdgeLength` (a gradient mask over scroll edges) is **not** used: githago's lists end flat, at a hairline or at the window. No shadow, blur or gradient is added. |

## 2. Breaking changes and what githago does about each

Source: the release's "Breaking Changes", checked against githago's code and a
trial build (`cargo check --all-targets` on nsh 0.10.0, then 23 test binaries).

| 0.10 change | Hits githago? | What to do |
|---|---|---|
| `AccessibilityValue` gained `text_selection` and `text_selection_rects` (struct literal) | **Yes, the only compile errors**: `src/ui/controls.rs:4305` (`resize_handle`'s value) and `src/shell/sidebar.rs:976` (the sidebar edge's value) | Add `..nsh_core::AccessibilityValue::default()` to both literals, as `controls.rs:3041` already does. With that the library, every test and every example compile, with no new warning and no deprecation. |
| Rust enums gain members (`ScreenAnimation::Shared`, three `EventKind`s, `Key::PrintScreen`, `Op::CreateTemplate`, `VerticalAlign`), `WindowLevel` `#[non_exhaustive]` | No. githago's `match`es on `Key` (`src/keymap.rs`) have a wildcard arm, and it matches none of the others | Nothing. |
| Struct literals: `platform::Environment`, `HostEnvironment::ui_scale`, `ScrollBehavior::fading_edge`, `ResolvedTextStyle` | No. The tests build `Environment { …, ..Environment::default() }` | Nothing. |
| `Combobox` / `Slider` refs are component refs | No: githago uses neither | Nothing. |
| `nsh package --target macos` signs only with `--sign` | No: `scripts/bundle.sh` signs with `codesign` itself | Nothing. |
| wgpu 30, updater / package Rust APIs, quickjs-jit 0.15 | No: githago uses none of them | Nothing. `Cargo.lock` moves `naga` 29 → 30 and `bit-set` 0.9 → 0.10 as dependencies of nsh. |
| Theme tokens drive Tailwind steps (`radius-<step>`, `text-<step>`) | `theme.json` sets `radius-sm` and `radius-lg`. githago reads them itself (`theme::radius::sm()` / `lg()`) and uses no `rounded_sm()` / `rounded_lg()` / `text_*` step | Nothing. Check the rounding in the screenshots (A1). |
| Selection colours: an opaque `selectionColor` is drawn as a tint | githago's `selection` token fills rows (`bg`), which is not a text selection. Text selection in Markdown (`TextView` `selectable`) is nsh's own | Check the selection in a Markdown body in both appearances (A2). |
| Effects run once after an event handler returns, not after each write | Risk: any handler that writes and expects an `effect` to have run before its next line. The trial run passed `flight`, `history`, `history_columns`, `history_keys`, `markdown`, `repo_accent`, `zoom`, `diff`, `partial`, `settings`, `shortcuts`, `dock`, `search_focus`, `search_typing`, `palette`, `rail_fold`, `side_pane` and the 302 unit tests | Run the whole suite (section 12). A failure outside the known flakes is this change until shown otherwise. |
| Focus exits reported before entries; a shortcut that moves focus shows the ring only after a key | Risk for the focus-ring tests (`row_focus`, `search_focus`, `rail_first_show`) | `row_focus` failed once at load average 53 and passed at 14: the known flake. Whole suite as above. |
| `app.type` / `app.clear` / `app.submit` keep the input modality | githago's Rust tests call `type_text` (branches, names, menu, …); a focus-ring assertion right after typing could change | Whole suite. Where a test relied on typing to count as a key, send `keyboard.press`. |
| macOS popups are non-activating panels | The custom colour popover (`controls.rs` `colour_card`) puts the keyboard in its hex field; the recents card has a field | Check by hand that typing into both still works (A3). |
| A fit-content text keeps its longest word whole | Ref chips and truncated names | Screenshots A1: no chip or name wraps or overflows. |
| A build that links two `nsh-core` stops | — | Update all five nsh crates together (section 13). |
| **The CLI must match the crates** | **Yes.** With the crates on 0.10, `scripts/shot.sh` under the installed `nsh 0.9.0` fails with "these dependencies are built for another nsh; this is nsh 0.9.0 … `nsh update`" (tried) | Upgrade the CLI: `brew update && brew upgrade longbridge/tap/nsh` (the tap's formula is 0.10.0). This changes the user's environment, so report it in the commit and the hand-off. `shot.sh` itself needs no change, and `SHOT_LEGACY=1` stays as the fallback. |

## 3. New features: where githago uses them, and where not

The 0.9 workarounds the task asked about come first, then the rest of the
release.

### 3.1 The 0.9 workarounds, re-checked

| Workaround (where) | What 0.10 has | Verdict |
|---|---|---|
| **Shared-element flights through twins** (`src/shell/flight.rs`, `controls::flight_twin`, `glide_frames`; `shared-element-transitions.md` §1) | Same-commit pairing is unchanged: a source still has to *leave* in the commit that makes the destination. Flights still start from the layout frame, not from where a moving view is drawn. Text is still not scaled. There is still no way to key a view for one commit only. New in 0.10 (`core/shared.rs`): <br>• pairs only within one layout root (#5464);<br>• correct start frames inside zoomed scroll views (#5828);<br>• **the commit's own layout animation resumes after a pair**, where 0.9 reset it to none;<br>• **hero pairing** for `animation="shared"` NavStack pages, where the source stays on the page below. There is no matched-geometry or "source stays" pairing outside NavStack pages. | **Keep the twins.** Hero pairing would remove twins, but only between a NavStack page and the page below it. githago's sources (CHANGED FILES rows) are in the side pane, not on a page below the diff, and githago has no NavStack. Moving the middle column into pages would change its layout and every pane entrance for no gain the user sees. The resume fix is harmless to `glide_frames` commits (update-only glides): other frames in the same commit now glide as the commit asked, which 0.9 cut off. Check the flights still match their numbers (A6). Update §1 of `shared-element-transitions.md` with a short "nsh 0.10" note that lists the above. |
| **Wheel over a column strip** (`history.rs` `col_resize_strip`, `ListScroll` `hold` / `wheels`, `WHEEL_HOLD`; `specs/StripWheel*.tla`) | `on_wheel`'s contract is unchanged (`input::wheel_listener` is identical): the nearest listener that is not a scroll view, with no scroll view nearer, *takes* the wheel. `wheel_along` (an element with a one-axis `panActivation` passes other wheels on) is not new (0.9 had it) and passes them only to scroll views *around* the element. The strip is the list's sibling, an overlay, not inside it. The only `scroll_by` is the core's internal `scroll::scroll_by` for a `ScrollHost`. `ElementRef` gained only `layout_rtl`: there is still no public relative scroll. macOS wheel routing (`nsh-platform-macos` `input.rs`) is unchanged. | **Keep the hold and the wheel count.** Replace only the `rows` staleness guard with `List::on_content_size_change` (new, #5882), so `content` is current after a page loads without waiting for a scroll report (section 4.3). |
| **Relative scroll** (`scroll_by` missing) | As above: none public. | Keep aiming from the last target sent. |
| **Layout animation** (`controls::glide`, `glide_frames`, `fade_out`, `dock.rs` `animate_layout`) | Fixes only: a layout animation starts from the frame after a stalled first one (#5456); `LayoutAnimation.configureNext`'s callback waits for delays and durations (#6077); hover and cursor are picked again when geometry animations settle (#6187). | Keep as is. #6187 is a fix githago gets for free: a row that glides under a still pointer now shows its hover. |
| **Entrance timing** (`history.rs:2412` "under nsh 0.9 that comes a little after it is asked for") | #5456 above. | Keep the code: timing from the first drawn frame is right whatever nsh does. Change the comment to name 0.10 only if the probe (`entrance::probe`) still shows the lag. Otherwise say "the first frame it draws". |
| **Markdown** (`src/ui/markdown.rs`, nsh-base `TextView`) | Faster: quadratic paths removed (#5734, #6094, #6105), each search match found in one pass. Other changes: streaming tables and lists (not used: githago's documents are whole), text search ranges (`text_view/search.rs`, #5493), inline links hit-tested for context menus (#5936), code-block action hit slop (#6177), images exposed to screen readers (#6161). | Keep `markdown.rs` as is. The context-menu and accessibility fixes come for free. Search inside a document (⌘F in a Markdown file view) is a new feature, not this migration's: listed in §11. Re-run `perf-markdown` once on the 5,012-line document, as a check rather than a gate (section 10). |
| **Colour picker** (`controls.rs` `colour_card` with nsh-base `ColorPicker`; `src/ui/custom_accent.rs` is OKLCH arithmetic with no nsh in it) | Fixes only: a disabled `ColorPicker` blocks edits and drops focus (#5953). `accentColor()` (the system accent) is new; see 3.2. | Keep. |
| **Virtual lists and performance** | `List::on_prefetch` (#5276), `List::on_content_size_change` (#5882), rows read in one pass (#5457), row offsets shifted in place when the estimate changes (#5294), overscan capped at 1,000 pt per side (#5990; githago sets none), keyed rows stay in one cell (#6194). | Use `on_content_size_change` (4.3) and `on_prefetch` (4.4). The rest comes for free; section 10 measures it. `keep_place_on_zoom` stays: it keeps plain scroll views in place across githago's own zoom, which #5294 does not cover. |
| **Test host: wheel coalescing not reproducible headless** (`history-body-column-resize.md` §9: headless "report each step at once, so they cannot show the in-flight case") | The headless runner still reports a scroll in the same step (`headless/mod.rs` `wheel` → `animator.scrolled` at once). JS `app.wheel` is new (#5891) but "headless only for now; elsewhere it rejects", so the macOS host still cannot turn a wheel. New and useful: `press_button` (middle, back, forward; #6108), JS `app.layoutTree()` (headless only). | Keep `tests/history_columns.rs` as is: it already drives `Headless::wheel` from Rust. Use `press_button` for the new aux-click tests (4.1, 4.2). The in-flight case stays covered by `specs/StripWheelHoldFrame.tla` and not by a test; say so in the doc again. |
| **Screenshots** (`scripts/shot.sh`, `nsh test --target macos`, `app.screenshot`) | `app.screenshot` is unchanged. The host must be the 0.10 CLI. | `brew upgrade` (section 2). |
| **Focus "back" after Settings** (`rail.rs:467` "nsh cannot say what had it before") | `FocusEvent` is unchanged. | Keep. |

### 3.2 The rest of the release

| 0.10 feature | Use in githago? | Why |
|---|---|---|
| `onAuxClick` with back and forward buttons (#6277, #6108) | **Yes: mouse Back** (4.1) | The back button is how mouse users go back everywhere else on the Mac (Finder, Safari). githago has one Back per page, and the button is a second hand on it. |
| `onAuxClick` with the middle button | **Yes: middle click closes a repository tab** (4.2) | A tab strip's idiom, and the rail is githago's tab strip. It does what the tab's own × does, which is also there when the rail is folded and the × is hidden. |
| `List::on_prefetch` | **Yes: history portraits** (4.4) | Rows ask GitHub for checks and portraits only once wholly in view (`Viewability` threshold 1.0), then the image loads, so a scroll shows letters that turn into faces. Prefetching makes the content complete when it arrives. |
| `List::on_content_size_change` | **Yes: `ListScroll`** (4.3) | Removes a staleness guess. |
| `prefetch_image` | Yes, with `on_prefetch` | (It existed in 0.9; nothing called it.) |
| Shared page transitions (`animation="shared"`, NavStack) | No | No NavStack in githago; see 3.1. |
| Drag and drop between views (`dragValue`, `onDrop`, …) | No, not now | A good fit for later (drag a branch onto another to merge or rebase, a file between Unstaged and Staged), but each is a new git interaction with its own confirmation and undo design. Listed in §11. |
| `fadingEdgeLength` | No | A gradient mask, against principle 5. githago's lists end flat. |
| `accentColor()` (the system's accent) | No | githago's accent is per repository (`repo-accent-and-sidebar-width.md`). Following the system would be a new "System" choice beside Auto and the hues, a feature for that design, not this one. Listed in §11. |
| Interface zoom `set_ui_scale` / `HostEnvironment::ui_scale` | No | Reachable only through `AppView` (embedding). `run_app`, which githago uses, takes no scale. githago's own zoom also carries its compact 0.9 base, snaps strokes to the half point and keeps system chrome at system size (`ui-zoom.md`). Moving would mean embedding an `AppView` in githago's own window code and re-checking every zoom test, for no change the user sees. |
| `linkedSignal`, async `computed`, `<Loading>` | No | The store's `Load` states and `after_delay("Loading…")` already give the same result. Rewriting them is churn without a user-facing change. |
| `DiffView` `stats()`, `DiffDecoration`, `line_info` (file and line of each line in a patch) | No | Counts come from `git --numstat`, word changes from nsh's `DiffInline::WordAlt`, and githago gives `DiffView` two texts, not a patch, so `line_info`'s `file` is always none. `hunks::hunk_of_change` maps nsh's changes to *git's* hunks, a semantic mapping no nsh API replaces. |
| `RichEditor` find and replace, `Editor` inline hints, `Terminal` options, `Combobox` / `Select` presentation, `SplitView` widths, `Resizable` keyboard dividers | No | githago uses none of these components (its splits are its own panes). |
| `Menu.setDockMenu`, `openPath` / `revealPath` / `moveToTrash`, `pickFolder` | No, not now | Possible later: a Dock menu of open repositories, Reveal in Finder through `revealPath`. Not part of this migration (§11). |
| `KeyEvent.isComposing`, `keymap.keystrokesFor`, `Key::PrintScreen` | No | Nothing in githago needs them now. |
| Core performance (templates, threaded text preparation, indexed handlers, cached accessibility trees, lower macOS launch latency #5174) | Free | Measured in section 10. |

## 4. Changes, by place

### 4.1 Mouse back button goes back

- **Where:** one `on_aux_click` on the window's content root (`src/shell/mod.rs`,
  the view the panes are in), so it is heard over every pane.
- **What it does** (button `Back`; a press and release within nsh's press slop):

  | Shown (frontmost first) | Mouse Back does | The same as |
  |---|---|---|
  | A dialog (`store.prompt`), the palette or the Clone dialog | Nothing | — (a destructive confirm is never dismissed by a stray button) |
  | Settings | Closes Settings | Close Settings (⌘W) |
  | Insights | Closes Insights | its close |
  | The file view | Its Back ("Back to diff" or "Back to history") | `file_view.rs` `back(store, moves)` |
  | A diff | "Back to history" | `diff.rs` `close` |
  | Anything else (the history, with or without a selection or a search) | Nothing | — (it never clears a search or a selection, which Escape does) |

- **Forward** (button `Forward`): nothing. githago has no forward history, and
  inventing one is not this migration.
- **Middle and Right** are not handled here. Right keeps its context menus.
- A second Back while the first's exit plays acts on the next level, as two
  presses of the on-screen Back do.

### 4.2 Middle click closes a repository tab

- **Where:** `src/shell/rail.rs` `tab()`: `on_aux_click` on the tab's button,
  button `Middle` → `ws.close(id)`, the call the tab's × makes.
- Works folded and unfolded. Folded, the × is hidden but the middle click
  still closes the tab.
- Not on the rail's other rows (Open repository, Clone from GitHub, Settings)
  or the recents card: a middle click there does nothing.
- The tab's hover, pressed and focused looks are unchanged (no hover style
  for the middle button; nsh reports no press for it).

### 4.3 `ListScroll` keeps the list's true size

- **Where:** `history.rs`, the history list: `.on_content_size_change(|size|
  …)` writes `ListScroll.content` (and the row count) as the list lays out,
  not only when it scrolls.
- **Drop** the `rows` field and the `fresh` test in `col_resize_strip`. With
  `content` current, the strip clamps every target to the real bottom.
- **Why it matters:** with a page just loaded and no scroll since, a strip
  wheel today aims past the old bottom (no clamp), so the next wheel up spends
  its first steps unwinding a target the list never reached. After this
  change it turns at once.
- Keep `hold`, `start`, `reported`, `wheels` and `WHEEL_HOLD` exactly. Re-run
  `scripts/specs.sh StripWheel`: every `.cfg` exits as its comment says.

### 4.4 Portraits load ahead of the scroll

- **Where:** the history list (`history.rs`, the same list as `in_view`):
  `.on_prefetch(|range| …)` with the commit ids in `range` (not stashes, not
  the work-tree row).
- **What it does:**
  1. Asks GitHub for those ids' checks and portraits (`hubbing`
     `want_checks_ahead`, new): queued *behind* the rows in view, never ahead
     of them, in the same `CHECKS_BATCH` batches, each id asked once
     (`Asking` already dedupes).
  2. For each row in `range` whose author's portrait URL is known
     (`hubbing.avatars`), calls `prefetch_image(url)` once per URL per
     session (a `HashSet<String>` in `Hubbing`, cleared when `avatars` is
     evicted, so a re-fetched URL can warm again).
  3. When an ahead batch answers with new portraits, prefetches those as in 2.
- **Off GitHub, signed out or offline:** nothing is asked (`on_github` false),
  nothing is prefetched, nothing is logged. `image failed` lines stay 0: a
  failed prefetch is silent.
- **Debug switch for measuring:** `GITHAGO_PREFETCH=off` (debug builds only,
  as `GITHAGO_FLIGHT=off`) makes `on_prefetch` do nothing.
- Not the sidebar, FILE HISTORY or search: only the history list (which a
  search's results also use) shows portraits.

### 4.5 Documents to update

- `shared-element-transitions.md` §1: add "What nsh 0.10 changes" (3.1, first
  row). The twins stay and why.
- `history-body-column-resize.md` §9: 0.10 re-checked. There is still no
  public relative scroll, `on_wheel` keeps its contract and headless still
  reports at once. `rows` is gone in favour of `on_content_size_change`.
- `markdown-rendering.md` §8: one line with the 0.10 `perf-markdown` numbers.
- `perf-pass.md` §9.1: add the `open_diff` flow (section 10) to the harness
  description.
- The two `nsh 0.9` comments in code (`lib.rs:273`, `history.rs:2412`): name
  0.10 where the statement still holds, or drop the version.
- `docs/design/nsh-0.10.md` (this file): fill in section 10.

## 5. Layout

No layout changes. No view moves, appears or changes size. Points as everywhere
(drawn at `zoom::BASE` 0.9 at "100 %").

## 6. Components and tokens

- **Controls used:** `icon_button` (the existing Back buttons and the rail's ×,
  reached through their actions), the history list (`list` with
  `on_prefetch` and `on_content_size_change`). **No new control or variant.**
- **Tokens:** none added, none changed. `theme.json` is unchanged. No raw
  colour anywhere.

## 7. States

| State | Mouse Back (4.1) | Middle click (4.2) | `ListScroll` (4.3) | Prefetch (4.4) |
|---|---|---|---|---|
| Empty (no repository, empty repository) | Nothing (no pane to leave); Settings still closes | Only tabs close; nothing else reacts | `content` 0: the strip clamps to 0, as today | Nothing asked |
| Loading (first read, skeletons) | As the panes shown | Closes the tab; its load is dropped as with × | Updates once rows lay out | No rows, nothing asked |
| Error (load error bar, GitHub failure) | As the panes shown | As × | Unchanged | A failed batch is not asked again in the session (`Answer::Failed`), as today |
| Long text | — | — | — | — |
| Many items (crepe: 1,811 tags, thousands of commits, 1,610-file commit) | — | — | One callback per commit at most (nsh: "at most once per commit") | Only "a few rows past those the list renders"; each id once; each URL once |
| Keyboard focus | Unchanged: Back's own focus rules apply (the file view's Back keeps focus as today) | The closed tab's focus goes where × sends it | — | — |
| Reduced motion | The Back's exits are already instant | The close is already instant | — | Unchanged (no motion) |

## 8. Keyboard and accessibility

- No shortcut changes. ⌘W, Escape and the Back buttons stay as they are. The
  mouse buttons are extra ways to reach the same actions, never the only way.
- Tab order unchanged. No new focusable element.
- Accessible names unchanged: "Back to history", "Back to diff", "Close
  repository". `AccessibilityValue` for the two resize handles is unchanged
  apart from the `..default()`. Check with `Screen::accessibility(None)` that
  the handles still read "N points" (A9).

## 9. Motion inventory

| Change | Tool | Duration, easing | Reduced motion | Why |
|---|---|---|---|---|
| Mouse Back from a diff | The diff's existing exit (`DiffMotion::close`) | As today (BASE) | As today: at once | Same action, same motion |
| Mouse Back from the file view | `file_view` `back`, including its existing lead-group flight back (T8 / T9 in `shared-element-transitions.md`) | As today (240 ms, ease-in-out) | As today | Same |
| Mouse Back from Settings / Insights | Their existing close | As today | As today | Same |
| Middle click closes a tab | The × close: the tab leaves, the tabs below glide up (`glide(motion::BASE)`) | As today | As today | Same |
| A portrait appears on a prefetched row | `image(...).fade_duration(motion::FAST)`, unchanged | FAST, but it starts as the row mounts rather than after the network round trip | 0 | Same motion, no waiting |
| A strip wheel near the history's end | None: a direct scroll, as today | — | — | A wheel follows the hand |
| Shared-element flights | Native pairing, unchanged; 0.10 resumes the commit's own layout animation after a pair | 240 ms, ease-in-out, unchanged | No keys, as today | Check the end frames match (A6) |

## 10. Performance: no worse than 0.9, measured

Measure on crepe (`~/git/cookieplace/crepe`). Never write to it. Use a copy for
anything that changes refs. Two builds, side by side:

- **A (0.9):** `main` at 0.1.29, in a temporary `git worktree` with its own
  `CARGO_TARGET_DIR`.
- **B (0.10):** the branch.

Build both with
`CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true cargo build --release` (so the
debug scenes exist), and alternate pairs A, B, A, B, … five times. Write `uptime`'s
load average before each run. If the 1-minute average is over 8, say so next to
the numbers and keep the pairs alternating, so load hits both sides alike.

1. **Headless** (`examples/perf.rs`, `scripts/perf.sh`):
   - `select_commit`: wall ms, items, biggest batch.
   - **`open_diff` (new flow):** select the newest commit, press its first
     CHANGED FILES row, and wait until the diff shows its first hunk header.
     Report wall ms, items and biggest batch.
2. **Real window**, `NSH_FPS=hidden GITHAGO_SCENE=perf-scroll`: the scroll
   seconds' `frame` p95, `frame` max and `over` %. When the screen is locked, run
   under the macOS test host as `shared-element-transitions.md` §9 did.
3. **Prefetch on/off** (B only, `GITHAGO_PREFETCH=off` against on, five
   alternated pairs): `perf-scroll` frame p95, and the GitHub batches asked
   during the scroll.
4. Optional: `perf-markdown` on the generated 5,012-line document, A against B,
   first layout ms and scroll p95.

Measured 2026-12-17 on crepe with release builds that keep debug assertions
(`CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true`), A in a temporary worktree of
`main` at 0.1.29 and B the branch, each with its own `CARGO_TARGET_DIR`. The
machine was shared with many other sessions: the load average was never
below 24 and often over 100. Runs alternated A, B (and B with
`GITHAGO_PREFETCH=off`, "B off") so the load hit every side alike. The headless
flows are 8 alternations; the real window is 13 launches a side (the `nsh::fps`
seconds of `perf-scroll` with `commits >= 30` and `items < 100`, the load
second left out). The screen was unlocked, so the scroll ran in a real window.

| Measure (median, worst in brackets) | A: 0.9 | B: 0.10 | B off | Gate |
|---|---|---|---|---|
| `select_commit` wall ms, load 36 to 41 (8 runs) | 208.5 (281) | 207 (251) | 200.5 (218) | B <= A + 5 %: **met** |
| `select_commit` items / biggest batch | 2801 / 1850 | 2801 / 1850 | 2801 / 1850 | items <= A: **met** |
| `open_diff` wall ms (the open alone), load 35 to 41 (8 runs) | 267.5 (274) | 279 (343) | 270.5 (345) | B <= A + 5 %: **met** (+4.3 %) |
| `open_diff` items / biggest batch (median) | 3177 / 2614 | 3173 / 2611 | 3173 / 2611 | items <= A: **met** |
| History scroll `frame` p95 ms (13 launches; per launch the median over its scroll seconds) | 17.1 (65.5) | 10.1 (71.5) | 11.7 (30.5) | B <= A + 0.5 ms: **met** |
| History scroll `frame` max ms | 56.3 (216) | 71.5 (1655) | 63.1 (138) | not gated |
| History scroll `over` % (mean) | 11.4 | 9.4 | 5.2 | not gated |
| Prefetch on vs off: scroll `frame` p95 | | 10.1 | 11.7 | on <= off + 0.5 ms: **met** |
| Load average (1 min) during the runs | 24 to 214 | 34 to 195 | 29 to 198 | reported |

Other pairs, taken earlier under heavier load, for the record (`select_commit`
/ `open_diff` wall, A against B): load 107 to 144, 5 pairs: 206 / 268 against
216 / 287 (+4.9 % / +7.1 %); load 250 to 400, 8 triples: 213 / 271 against
235 / 281 (B off 219 / 274.5). Those two sets are not trusted: at that load a
run's wall time is mostly its wait for a CPU (CPU time in the same runs: A
30 to 70 ms, B 40 to 100 ms, `ps` counts hundredths of a second). The first of
them misses the 5 % gate for `open_diff` and is reported as it was.

Reading the numbers:

- Items and the biggest batch are the same on both sides to the item (B has 4
  fewer). nsh 0.10 mounts what 0.9 did.
- Wall time in the quieter set is inside the runs' own spread (A's worst is 281
  ms, B's 251). The `open_diff` +4.3 % is 11.5 ms on a 267 ms median and B off
  (the same build with the prefetch idle) is +1.1 %, so the 3 % between B and
  B off is the prefetch's own cost: one more `gh` batch asked for the rows
  ahead (a blocking thread; it does not wait on the engine).
- The scroll p95 of one launch ranges from 4 ms to 74 ms on one side and the
  same on the other, with the load: the medians say B is not slower, and the
  quietest launches (best launch of the first 5 a side: A 6.3 ms, B 4.9 ms, B off 4.9 ms)
  say the same. The one 1655 ms max in B is a single frame in one launch; it
  is in no other B launch, and with this load it cannot be told from the
  machine's own stall.
- Not measured: `perf-markdown` on the 5,012-line document (the brief marks it
  optional), and the whole `scripts/perf.sh` set beyond the two flows above.

If a gate is missed, find out whether the app or nsh is the cause (nsh's
`tick` against the engine's `core`, as `perf-pass.md` did). Fix what is the
app's. Report what is nsh's with the numbers, and do not hide it.

Afterwards delete the worktree, both measurement `CARGO_TARGET_DIR`s and
`target/*/incremental` (the disk has filled before).

## 11. Not in this migration (candidates, for their own designs)

- Drag and drop: a branch onto a branch (merge / rebase), a file between
  Unstaged and Staged.
- A "System" accent choice following `accentColor()`.
- Find in a Markdown file view through `TextView`'s search ranges.
- A Dock menu of open repositories (`Menu.setDockMenu`); Reveal in Finder
  through `revealPath`.

## 12. Tests

- **All of them** (`cargo test --no-fail-fast`). Known flakes, re-run alone before
  calling a failure real: `tests/branches.rs`
  `branches_rename_delete_and_track`, `tests/sidebar_virtual.rs`
  (`the_sidebar_makes_only_what_shows` fails on HEAD too), `tests/index_lock.rs`
  and `tests/row_focus.rs`. Use `githago::use_scale(1.0)` for any test that
  measures sizes.
- **New:**
  - `tests/aux_click.rs`. Every row of the 4.1 table, driven by
    `press_button` with `Back`: a diff closes, the file view goes back
    (to the diff when opened from one), Settings closes, nothing happens
    with a dialog open or on the bare history (selection and search kept).
    `Forward` does nothing.
  - `tests/rail_fold.rs` or `tests/tabs.rs`. `press_button(Middle)` on a
    tab closes it (folded and unfolded); on Settings' row it does
    nothing.
  - `tests/history_columns.rs`. **A8f:** a page loads (scroll beside the
    strip to the end, `load_more`), then a long strip wheel down and one
    40 pt strip wheel up: the list moves up 40 pt (±1) on that wheel. It
    fails on today's code, where the first steps unwind an unclamped
    target.
  - Prefetch, unit or headless, through a seam in `Hubbing` (no network):
    with portraits known for some authors, the list's prefetch range asks
    those ids after the ones in view, prefetches each URL once, and asks
    nothing when `on_github` is false.
- **Keep:** `tests/flight.rs` (each flight's start and target frames), and
  the `history_columns` wheel tests A8 to A8d, unchanged.
- `scripts/specs.sh StripWheel` and `scripts/specs.sh SharedFlight`: every run
  exits as its comment says.

## 13. Shipping

- The upgrade, in order:
  1. Bump the five nsh crates in `Cargo.toml` (`nsh-core`, `nsh-base`,
     `nsh-platform-macos`, `nsh-engine`, `nsh-testing`) to `0.10.0`.
  2. `cargo update -p nsh-core -p nsh-base -p nsh-platform-macos -p nsh-engine
     -p nsh-testing`. After the CLI upgrade, `nsh update` does the same.
  3. `brew update && brew upgrade longbridge/tap/nsh`, then check that
     `nsh --version` reads 0.10.0.
- `Cargo.toml` `version` 0.1.29 → **0.1.30**, with `Cargo.lock` (the nsh
  crates, `naga` 30, `bit-set` 0.10).
- `cargo build --release` passes before the commit. Debug-only code (scenes,
  probes, `GITHAGO_PREFETCH`) stays behind `#[cfg(debug_assertions)]`.
- Commit title starts with `0.1.30: `.
- Report the `brew upgrade` of the nsh CLI (0.9.0 → 0.10.0) in the hand-off.

## 14. Acceptance criteria

Screenshots: `scripts/shot.sh ~/git/cookieplace/crepe <out> <scene> <light|dark>`
with the 0.10 CLI, 1440 x 900, compared with the same scene taken on 0.1.29
(nsh 0.9) before the change.

- [ ] **A0.** `nsh --version` reads 0.10.0. `scripts/shot.sh` produces a
      picture for `history`, `commit`, `commit-markdown`, `diff`, `file-diff`,
      `file-diff-history`, `settings`, `settings-repos-custom`, `insights` and
      `rail-collapsed`, in light and dark.
- [ ] **A1.** Each of those shots matches its 0.9 shot: same layout, type sizes
      and weights, radii (`radius-sm` 4, `radius-lg` 10, ×0.9) and colours.
      No ref chip or truncated name wraps or overflows its box. Only
      portraits, times and counts that changed in the repository differ.
- [ ] **A2.** `commit-markdown` in light and dark, with text selected (a
      `.nsh/*.test.tsx` drag over a paragraph): the selection reads as
      before. The text stays legible on it, and it is not a darker or more
      opaque block than on 0.9.
- [ ] **A3.** The custom colour popover (`settings-repos-custom`) and the
      recents card (`open-recents`) take typing in their fields on a real
      window: a hex typed in the popover recolours the swatch, and a name
      typed in the recents card filters it.
- [ ] **A4.** Mouse Back (headless `press_button` and, by hand, a real mouse)
      leaves a diff for the history, the file view for its origin, and
      closes Settings and Insights. With a dialog open, or on the bare
      history with a selection and a search, it changes nothing. Forward
      changes nothing.
- [ ] **A5.** A middle click on a rail tab closes that repository with the
      same motion as its ×. Folded (`rail-collapsed`) it closes too. A
      middle click on Open repository, Clone from GitHub or Settings does
      nothing.
- [ ] **A6.** `flight-file`, `flight-history` and `flight-slow` shots, and
      `tests/flight.rs`: each flight's start and target frames are within
      ±0.5 pt of 0.1.29's (T4: row name → header name; T7: +256 × 0.9 pt,
      same y). There is no doubled name and no twin visible at rest.
- [ ] **A7.** After a page of history loads, a strip wheel up after a strip
      wheel to the end moves the list on its first step (A8f passes).
      Every StripWheel spec run exits as its comment says.
- [ ] **A8.** The history scrolled to row 300 on crepe, a shot taken as the
      scroll settles: the rows whose authors have portraits show the
      portraits, not monograms, at the moment the rows come into view (on a
      real window; a run with `GITHAGO_PREFETCH=off` shows the monograms
      first, for comparison). `image failed` lines in the log: 0.
- [ ] **A9.** `Screen::accessibility(None)` of the history, a diff and
      Settings: identical to 0.1.29 (after replacing commit ids). The two
      resize handles read "N points".
- [ ] **A10.** Section 10's table is filled in with load averages, and every
      gate is met or its miss explained with the cause (app or nsh).
- [ ] **A11.** `cargo build --release` passes, the whole test suite passes
      apart from the four known flakes (each re-run alone and passed), and
      `cargo clippy --all-targets` shows no new warning.
- [ ] **A12.** No measurement worktree or extra `CARGO_TARGET_DIR` is left,
      and `target/*/incremental` is gone.
- [ ] **A13.** The documents in 4.5 are updated. The two code comments no
      longer claim a 0.9 behaviour that 0.10 changed.

## 15. Results (0.1.30)

What was checked, and how (the numbers of section 10 are above).

- **A0, A1.** `nsh --version` reads 0.10.0 (`brew upgrade longbridge/tap/nsh`
  from 0.9.0; the old CLI refuses crates built for 0.10). `scripts/shot.sh`
  made all ten scenes in light and dark, and `flight-file`, `flight-history`,
  `flight-slow`. Against the 0.1.29 shots the layout, type, radii and colours
  are the same; what differs is crepe's own content (new commits, counts,
  portraits). One real difference, and it is better: **`settings-repos-custom`
  now shows the colour popover.** On 0.9 the in-process screenshot left out
  the popup window; on 0.10 popups are panels in the shot.
- **A2.** `commit-markdown` with text dragged over a paragraph (a scratch
  repository with a Markdown body): the highlight is a light tint in both
  appearances and the text on it keeps its colour. githago sets no
  `selection_color`, so this is the platform's own. No 0.9 picture of a
  selection exists (the 0.9 CLI is gone), so "not darker than before" rests
  on the tint being light, not on a pixel comparison.
- **A3.** In the test host, typing into the custom colour popover's hex field
  (`#2a59e0`, then Return) recoloured the swatch ("Custom · #2a59e0"), and
  typing into the recents card's field was accepted. A hand check with a real
  keyboard on a real window was not made.
- **A4, A5.** `tests/aux_click.rs` (3 tests) and
  `a_middle_click_closes_a_tab_and_nothing_else` in `tests/rail_fold.rs`. Not
  tried with a real mouse.
- **A6.** `tests/flight.rs` passes unchanged (start and target frames are
  asserted there).
- **A7.** `a_strip_wheel_up_after_a_page_loads_moves_the_list_on_its_first_step`
  fails on 0.1.29's `history.rs` (0 pt) and passes (40 pt).
- **A8.** The history scrolled by 20 steps of 380 pt on crepe, with and
  without `GITHAGO_PREFETCH=off`, in the macOS test host: both shots show
  portraits and the log has no `image failed` line. The host waits for each
  step, so the two shots do not tell the prefetch from no prefetch; the
  letters-first comparison on a real, freely scrolled window was not made.
  What is covered is the unit tests in `store/hubbing.rs` (order, once each,
  nothing off GitHub).
- **A9.** `Screen::accessibility(None)` of the history, a diff and Settings,
  0.1.29 against now, commit ids and the version text aside: one difference.
  The sidebar's filter field's label ("Filter branches (⌥⌘F)") is now its own
  node in the history and the diff trees (two copies, 36 lines). This is
  most likely nsh's (its 0.10 notes list accessibility-tree changes); githago's code did not
  change there. The two resize handles still read "236 points" and
  "360 points".
- **Warning seen.** In debug builds nsh 0.10 prints "a signal was written in a
  component body" on the settings and recents scenes. It is a new
  diagnostic; not tracked down in this migration.


## Review fixes

- Mouse Back (4.1): it does nothing while the shown repository's `store.prompt`
  is open (Settings' own dialogs, Add remote and Remove, are that prompt) or a
  shortcut is being recorded, as Escape does; tests/aux_click.rs covers both.
- The header's `…/` (diff.rs `path_group`): in a header whose leading group is
  a shared element (`flight::lead`), the folder's one text view that changed
  its text to `…/` after the flight drew nothing in nsh 0.10 (the box was laid
  out, 14.5 pt, and blank); flights off, or the lead not keyed, drew it. `…/` is
  now a view of its own whose text never changes, shown by `Folder::Dots`; the
  folder's text view is shown only in `Folder::Text`. Shots of `file-diff-history`
  3 times each in light and dark show it every time.
