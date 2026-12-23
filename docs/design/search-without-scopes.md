# One search field, no scopes (0.1.17)

> From 0.1.41 a search no longer replaces the history with its results, and the
> branch and author chips are gone: see `docs/design/search-highlight.md`. What
> this document says of the one field, the walks, the exact-id path and the
> lit ink still holds.

This takes the scope chip out of the history search band that
`docs/design/finding-things.md` (sections 2, 5 and 9) introduced and
`docs/design/search-messages-and-shas.md` (0.1.13) widened. The band no longer
asks *what* to search. One query finds commits by any of these:

| Half | What matches | How (today's source) |
|---|---|---|
| **Message** | the summary or the description (body), any case, fixed string | `rev-list --grep` (today's Message scope) |
| **Sha** | any part of the 40-character id, 5 to 40 hex digits | in-memory scan of the sha index (`find::Shas`, 0.1.13) |
| **Author** | the author's `Name <email>`, any case, fixed string | `--author` (today's Author scope) |
| **Path** | a file or folder, from the repository root, any case | `-- :(literal,icase)<text>` (today's Path scope: the commits that changed it) |

All four halves go into **one list in history order, each commit once**, with one
count, one paging and one empty state.

These stay exactly as they are: the branch chip (All, Local, Current), the
author chip, the 150 ms debounce, the generations of `specs/HistorySearch.tla`
(`NewestLands`, `NoStaleLand`, `BoundedRunning`, `PageOfSameQuery`,
`FilterSurvivesRefresh`), the sha index and its keying of `specs/ShaIndex.tla`,
the band's height and motion, and ⌘F, ↓, ↩ and Esc.

This brief also settles the three minors left by the 0.1.13 review (section 9).

**What the app looks like now.** The shots were taken on crepe, 26,445 commits
across all refs and 17,255 on `develop`, in both appearances, at 1440×900 and
1000×800. Row 1 of the band is `Message or sha ▾`, then the field, then ✕.
Row 2 is `All branches ▾ Anyone ▾` with the count at the right. Typing `cache`
gives 338 commits. At 1000×800 (about 374 pt of history at the 90 % base), the
chip keeps its long label and the placeholder clips to `Search messages and sh`.
The narrow rule switches at `t::zf(380)` = 342 pt, which this width does not
reach. That clip is minor 1 in section 9, and this design removes its cause.

## 1. Goal

The user finds a commit from whatever piece of it they have, without first
saying which piece it is. They press ⌘F and type `cache`, `e4b91c0`, `ben`,
`ben@cookieplace.com` or `src/store.rs` into the one field. The list shows
every commit that mentions it, has it in its id, was written by them, or
changed that file, newest first. If they paste a whole 40-character id from a
CI log, that commit is the list at once.

### How the five principles shape it

| Principle | How this design serves it |
|---|---|
| 1. Clean, light, open, fast | One control is removed and none is added. Row 1 becomes the field and Close. Nothing in the band asks for a decision before typing. The four halves run at the same time, off the engine thread, and the first page lands once it is known to be final (section 5), not after every walk ends. A pasted full id skips the walks and shows in about one frame after the index is ready. The latency budget is measured against 0.1.13 and written down (section 5, *Latency budget*). |
| 2. Celebrate typography | The placeholder states the whole job in two words: `Search commits`. Ink shows why a row was found, and only where the matched text is visible: summary hits are `primary`, as before, and id hits are `foreground` in the Mono id, as in 0.1.13. Rows found by description, author or path light nothing, because what matched is not on the row. Nothing is added to say so: no chips, badges or icons. |
| 3. Alive in motion | The band keeps its glide and fade. The field now starts at the spine, and the layout change happens at build time with no animation. Landing results never move, because they are data and not something the user moved. Reduced motion is honoured through the existing paths (section 7). |
| 4. Content, not chrome | The scope chip was chrome that sat between the user and the history. Removing it leaves a field and the commits. The two chips that stay narrow the *content* (which branches, whose commits), so they remain. |
| 5. Authentically digital | Flat fills and ink only. The existing tokens are used, with no new colour and no new token. `theme.json` is unchanged. |

## 2. Layout

The window frame keeps its sizes: rail 184, toolbar 52, sidebar 236, history
flex (660 at 1440 wide), right pane 360. All values are points at 100 % and go
through `zpx` (the 0.9 base applies).

The band keeps its box: a 12 pt spine (`px 12`), `pt 8`, row 1 at 28, `gap 8`,
row 2 at 24, `pb 8`, **76 pt** in all. It sits on the list's `background` with
no rule beneath it.

### Row 1: field and Close

```
| 12 |⌕ Search commits………………………………………………………………………⊗| 8 |✕| 12 |
```

- The **scope chip is gone**. The field (`search_field_hinted`, MD 28) starts
  at the 12 pt spine. Its left edge now lines up with the branch chip below it
  and with the `REFS` header of the list.
- The field takes all the width between the spine and Close (`flex_1`, the
  `min_w 120` it already has). Close is the existing MD icon button, 8 pt
  after the field.
- At 1440 the field is about 600 pt. At a 1000 pt window with both side panes
  open (about 374 pt of history) it is about 300 pt. `Search commits` (about
  100 pt of 14 pt text after the 28 pt glyph inset) fits at every width the
  history can take, so **there is one placeholder at every width**. The narrow
  label, `SCOPE_CHIP_NARROW` and `short_placeholder` are deleted.

### Row 2: chips and count

```
| 12 |All branches ▾| 4 |Anyone ▾|                        flex |338 commits| 12 |
```

This row is unchanged: branch chip, author chip, the flexible gap, and the
count in `Type::Meta` with tabular figures, at the right.

Why two rows stay: the count must not jump about as the field is typed into,
and at about 374 pt the chips, the count and a usable field would not fit on
one row. A single-row band would need a second narrow layout, which is the
problem this change removes.

### Result rows

These are unchanged from 0.1.13: the same columns and widths, and the id column
always 7 Mono cells. Section 3 gives the rules for what lights up.

## 3. Components

| Part | Control | Change |
|---|---|---|
| Scope chip and its menu | `filter_chip` + `chip_menu` | **removed** |
| Field | **`ui::controls::search_field_hinted`** (new, added with this brief) | placeholder `Search commits`; name `Search commits`; hint `Finds commits by message, sha, author or path` |
| Close | `icon_button(Icon::Close, "Close search")` | none |
| Branch chip | `filter_chip` | none |
| Author chip | `filter_chip` | its menu loses **`Type a name…`** (it switched to the Author scope). It now reads `Anyone`, separator, the frequent authors. Typing a name in the field finds that author's commits. |
| Count | `Type::Meta`, tabular | text rules in section 5 |
| Line under the field | `field_error` | now only git's error (there is no Sha hint, because there is no Sha scope) |
| Summary lit | `matched_text(.., Type::Body)` | lit for **every** non-empty query (it was Message scope only) |
| Id lit | `matched_text(.., Type::Mono)`, windowed (`find::id_window`) | unchanged; lit for sha queries (5 to 40 hex) |
| Empty state | `empty_state` + `button("Clear filters")` | hint wording (section 5) |

### `search_field_hinted` (added in `src/ui/controls.rs`)

This is `search_field` with one more argument, `hint: impl Fn() ->
Option<SharedString>`, put on the input as its accessibility hint
(`optional_hint`). `search_field` now calls it with `|| None`, so existing call
sites are unchanged. Every visual state is `search_field`'s:

| State | Look |
|---|---|
| Rest | `secondary` fill, `secondary` 1 pt frame (invisible against the fill), glyph `muted_foreground`, placeholder `muted_foreground` |
| Hover | as rest (a text field does not wash on hover) |
| Pressed | as focused (pressing focuses it) |
| Focused | `background` fill, `ring` frame, glyph `foreground`, caret `primary` (`transition_colors`, INSTANT, 0 with reduced motion) |
| Disabled | not used: the band is not shown before the history loads |
| Selected (text) | the system text selection on the input |
| Holding text | the 20 pt Clear button (`Clear search`) at its end |

No other control and no other variant are needed.

### What lights on a row

| Matched by | Lit | Why |
|---|---|---|
| Summary | the first match in the summary, `primary` | the text is on the row |
| Description only | nothing | not on the row (same as today) |
| Id (sha query, 5–40 hex) | the matching part of the id, `foreground`, windowed to 7 cells | the id is on the row |
| Author | nothing | the row shows an avatar or initial, not the name |
| Path | nothing | paths are not on the row |

One row can light both summary and id. Lit ink never changes weight, so
nothing reflows.

## 4. Tokens

These existing tokens are used: `background` (band, list, focused field),
`secondary` (field, chip set and hover fill), `input` (chip pressed and open),
`ring` (focused field frame), `primary` (summary match, caret), `foreground`
(id match, text), `muted_foreground` (rest id, placeholder, glyph, count, chip
rest), `destructive` (error line), `muted` (row hover), `selection` (selected
row). Type comes from the ramp: 14/20 (field, chips), Meta (count, error, empty
hint), Body (summary), Mono (ids), Title (empty title).

**There is no new token, `theme.json` is unchanged, and there are no raw
colours.**

## 5. States and engine

### The query

- **Text**: the field trimmed. An empty text with no chip set shows the history
  itself, as today.
- **Sha query**: 5 to 40 hex digits (`find::SHA_MIN = 5`, renamed from
  `MESSAGE_SHA_MIN`). Below 5 the id half is empty. 0.1.13 showed that 4-hex
  words (`cafe`, `face`) match 15–19 ids by chance on crepe. 4 hex digits are
  no longer offered anywhere, since the Sha scope that allowed them is gone.
  `SHA_HINT` and `Query::invalid` are removed: **no query is invalid now**.
- **Exact id**: exactly 40 hex digits **and** present in the branch scope's
  index. See *Exact id* below.

### The halves and their merge

| Half | Source | Runs a process? |
|---|---|---|
| Sha | the sha index, substring of each full id (sha queries only) | no; with the author chip set, one `rev-list --no-walk=unsorted --author=<chip>` over the candidates, as in 0.1.13 |
| Message | `rev-list --topo-order --stdin --regexp-ignore-case --fixed-strings --grep=<q> [--author=<chip>] --` over the index's tips | 1, streamed |
| Author | `rev-list --topo-order --stdin --regexp-ignore-case --fixed-strings --author=<q> --` over the index's tips, **printing each commit's `Name <email>`** (`--format`); with the author chip set, the chip's pattern is checked in Rust against that printed ident (fixed string, any case), because two `--author` flags would OR | 1, streamed |
| Path | `rev-list --topo-order --stdin -- :(literal,icase)<q>` with the same history simplification as today's Path scope (`[--author=<chip>]` before `--`) | 1, run to its end |

- **Order**: every hit is placed by its position in the sha index, which is
  the branch scope's `--topo-order`. Keep an `id → position` map with the
  index. This gives one list in history order, each id once, however many
  halves found it.
- **First page without waiting for every walk.** This generalises 0.1.13's
  `sha_first`. The message and author walks have no pathspec, so they stream
  in index order. The merged list is final up to the **earliest** index
  position among those streams that are still running: their last id read so
  far. The path walk is short (120–170 ms on crepe) and its order under
  simplification is not guaranteed to be the index's, so the first page waits
  for it to end. The first page lands once the final part holds `rows` ids
  (`HISTORY_PAGE`, or the rerun's row count), or every half has ended. Those
  ids are read with one `log --no-walk=unsorted <LOG_FORMAT> <ids…>`.
- **The rest**: the same streams run to their end (no second walk) and land the
  whole id list (`land_ids`, as in 0.1.13), which gives the count and the next
  pages, each one `log --no-walk` over the next slice.
- **A failed path half is an empty path half.** `../x` and `/Users/…` are not
  paths in the repository, and git refuses them. The message, author and sha
  halves still land. Only a failure of the index, the message walk, the author
  walk or the page read shows `Search failed`.
- **Process budget per run** (each under the run's `Stop`, killed by a newer
  generation): at most 3 walks (message, author, path) + 1 page read, + 1
  chip filter for sha candidates when an author is set. There is no separate
  `rev-list --count`. The index is built once per (root, branch scope, tips)
  and is not counted per run.

### Exact id (0.1.13 minor 3)

A 40-hex query found in the index shows **that commit alone, at once**: no walk
runs. The page is one `log --no-walk` of that id, the count is `1 commit`, and
the id is lit in full. In 0.1.13 such a paste waited on a full message walk
(about 300 ms on crepe) that almost never adds anything. A full id names one
commit. The commits that quote it (reverts, cherry-picks) are still found by
typing its short id, which runs every half. A 40-hex query **not** in the index
(another branch scope, or not a commit) runs every half as usual and usually
ends in the empty state. Blame's *select in history* (`select_in_history`,
`seek_landed`) passes full ids, so it takes this path too.

### Latency budget (measured, written down)

The implementer measures before and after on crepe (`/Users/biscuit/git/cookieplace/crepe`,
All branches, warm cache, an idle machine). Use the median of 10 runs for each
query, measured from the debounce's end to (a) the first page landing and (b)
the count landing. The queries are `cache`, `ben`, `src`, `package.json`,
`zzqq` (no match), a 7-hex short id, a 7-hex fragment from the middle of an id,
and a full 40-hex id. The baseline is 0.1.16's default scope (the same as
0.1.13's). The implementer adds the table to this file under **Measured
(0.1.17)**, with the machine, the git version and the command.

- (a) First page: median at most **1.25× the 0.1.16 median + 20 ms**, for every
  query.
- (b) Count: median at most **1.25× the 0.1.16 median**.
- Full 40-hex id with the index ready: first page **≤ 50 ms**.
- The engine thread never waits on git: every walk runs in `blocking`.

Orientation, single runs by hand on crepe while this brief was written (noisy):
`rev-list --topo-order` over all refs 65–77 ms; `--grep=cache` full walk
300–370 ms, first 200 hits 176–188 ms; `--author=ben` 243–274 ms;
`-- :(literal,icase)package.json` 133–172 ms; a glob pathspec `**/*cache*`
2.0–2.3 s (**this is why the path half stays literal**); `log --format='%H %an
<%ae>'` over all refs 260–770 ms. The three walks run in parallel and take
about as long as 0.1.13's `--grep` page and count, which also ran together.

If the budget is missed, an allowed fallback is to hold the author idents in
the index (`id → Name <email>`, about 2 MB on crepe, built with the ids). The
author half then runs no process per keystroke. Model it in
`specs/ShaIndex.tla` if the build changes.

### The states

| State | What shows |
|---|---|
| **Band open, empty field** | History unfiltered, count empty. The sha index for the branch scope starts building in the background (as today). |
| **Typing, debounce pending** | The previous results stay. Nothing changes for 150 ms. |
| **Loading** (a run past 150 ms) | Count `Searching…` (`SEARCH_SLOW`). The list keeps the previous results and never goes blank. |
| **First page landed, walks still running** | The rows, count `N+ commits` (N = rows shown). |
| **All walks done** | Count exact: `338 commits`, `1 commit`. It is announced once. |
| **Exact id** | One row, its id lit, windowed to 7 cells (`…` plus the last 6) like any sha match, `1 commit`. |
| **No match** | `empty_state("No commits match", Title, hint, Clear filters while a chip is set)`. Hint: `Nothing matches “cache” on any branch.` With the author chip: `Nothing matches “cache” by Ben Ito on the current branch.` With no text but chips: `No commits by Ben Ito on local branches.` (as today). The scope's words (`in messages`, `in messages or shas`, `No sha contains`) are gone. |
| **Error** | Count `Search failed`, git's first line under the field in `destructive` Meta. The previous results stay. A failed index build is not kept (`NoStaleError`). |
| **Long text** | The field scrolls its text. The empty hint cuts the query at 40 characters with `…`. The band never grows. |
| **Many items** | `a` or `e` matches most commits (message and author): the first page lands as soon as the streams make it final, which is 147 ms for `e` (budget 123, a known miss; the path walk gates it). The count reads `N+` until the walks end, and pages of `HISTORY_PAGE` follow as the list nears its end. |
| **Branch and author chips** | Every half obeys both (section 5, table). Changing either runs a new generation at once, as today. |
| **Repository refreshed** | `rerun_search` as today. The index is retargeted, shown results stay until the rerun lands, and the rerun reads as many rows as are shown. |
| **Keyboard focus** | The field has the keyboard while the band is open. ↓ or ↩ moves into the results. Lit ink is the same on the `selection` fill. |

### What is removed

- `find::Scope` and everything keyed by it: `Scope::ALL`, `name`,
  `short_name`, `placeholder`, `short_placeholder`, `field_name`, `where_`;
  `Query::scope`; `Query::invalid`; `SHA_HINT`; `MESSAGE_SHA_MIN` (now `SHA_MIN`).
- `Search::scope` (the *last scope used this session*) and
  `Store::set_search_scope`. `Store::search_for(scope, text)` becomes
  `search_for(text)`.
- `SCOPE_CHIP_NARROW`, the scope chip and its menu in `history.rs`, and the
  author menu's `Type a name…`.
- Palette: the `Go to <sha>` row (`Act::Search(Scope::Sha, …)`) is removed. It
  now did exactly what the HISTORY row does. `Act::Search(Scope, String)`
  becomes `Act::Search(String)`, and the single row reads `Search history for
  “<q>”` for any text, hex or not. The palette's own prefix matching of loaded
  commits (4+ hex, `palette::is_sha`) does not change.
- No setting stored a scope (`settings.rs`, `prefs.rs`, `workspace.rs` hold
  none), so there is nothing to migrate. If an old storage file has an unknown
  key, it is ignored as today.
- Tests: `tests/search.rs` and `tests/search_typing.rs` stop switching scopes
  (`scope(app, "Message or sha", "Author")`). The same assertions become
  queries in the one field: an author's name, a path, a sha fragment.

## 6. Keyboard and accessibility

- **Shortcuts** are unchanged: ⌘F opens the band or focuses the field (⌘F in
  the field closes the band). ↓ and ↩ go into the results. Esc clears the query,
  then closes the band. ⌘K's `Search history for “…”` opens the band with the
  text.
- **Tab order**: field → Close → branch chip → author chip → list. The scope
  chip's stop is gone.
- **Accessible names**:
  - band group `Search history` (unchanged)
  - field `Search commits`, hint `Finds commits by message, sha, author or path`
  - chips `Branches: All branches`, `Author: Anyone` (unchanged)
  - a result row's label (`summary, author, date, commit a1b2c3d`) appends
    `, sha contains 91c0e4b` when its id matches (unchanged), and **`, author
    matches`** when the row's `Name <email>` contains the query (any case),
    so VoiceOver says why an unlit row is there. Description and path hits add
    nothing (the row cannot know them without carrying the halves; not worth
    the state).
- **Announcements**: the count once the search settles (exact count), or the
  first page's count when it is already whole, as today.

## 7. Motion inventory

| State change | Tool | Duration, easing | Reduced motion |
|---|---|---|---|
| Band opens or closes (history moves) | existing `glide(motion::BASE)` | BASE, standard | instant |
| Band content appears | existing `motion().entering(motion::fade())` | fade token | instant |
| Field focus frame and fill | existing `transition_colors` | INSTANT | 0 |
| Chip hover, press (scale `PRESS`), open | existing `filter_chip` | INSTANT, soft settle | no scale, instant |
| Results land, page appended, rerun lands, exact id lands | **none**: data, not a move by the user; the previous list stays until then | — | — |
| Lit ink appears | **none**: part of the text | — | — |
| Count text changes (`Searching…`, `N+`, `N commits`) | **none**; `Searching…` waits 150 ms (a delay, not motion) | — | — |
| Error line shows or hides | **none** (`field_error`) | — | — |
| Empty state appears | **none** (existing) | — | — |
| Row hover, selection | existing `transition_colors` | INSTANT/FAST | instant |
| Index build, walks | **none**: invisible | — | — |

No motion is added or removed except the scope chip's own hover and press,
which go with it.

## 8. Acceptance criteria

Shoot on crepe at 1440×900 and 1000×800 in both appearances, through a
temporary `.nsh/shots/*.test.tsx`: `app.keyboard.press("mod+f")`,
`app.type("label:Search commits", "…")`, `app.wait(2500)`,
`app.screenshot(path)`.

- [ ] Band at rest: row 1 is the field and ✕ only, with no chip before the
      field. The field's left edge lines up with `All branches` below it at the
      12 pt spine. The placeholder reads `Search commits`. The band is 76 pt with
      no rule under it, in both appearances.
- [ ] At 1000×800 the placeholder `Search commits` is whole (not clipped), the
      field is at least 120 pt, and ✕ is fully inside the pane.
- [ ] `cache` lists at least the 338 commits 0.1.16 lists for it, plus any
      commit by an author or at a path named `cache`. Summaries containing it are
      lit in `primary`, ids are not lit, and the count settles with no `+`.
- [ ] An author's first name (for example `ben`) lists commits by that author
      in history order (dates descending down the list), mixed with commits whose
      message mentions it, with no group header.
- [ ] `package.json` lists the commits that changed `package.json` (the same set
      0.1.16's Path scope lists, plus any message hits). Rows found only by path
      light nothing.
- [ ] The short id of the 20th history row lists that commit with the id lit in
      `foreground`. 7 characters from the middle of an id show `…` + 6
      characters in the same 7 cells.
- [ ] A pasted full 40-character id shows one row with `1 commit` and no
      `Searching…`, and the shot taken 300 ms after typing already shows it.
- [ ] `zzqq` shows `No commits match` and `Nothing matches
      “zzqq” on any branch.` With the author chip set to an author:
      `… by <name> on any branch.`, plus `Clear filters`.
- [ ] `../x` lists only message and author hits, with no `Search failed`.
- [ ] The author chip's menu has no `Type a name…`. ⌘K with `e4b91c0` shows one
      HISTORY row `Search history for “e4b91c0”` and no `Go to` row.
- [ ] No new colour, border, shadow, badge or icon. Only the tokens of
      section 4 appear.
- [ ] (Doc) `docs/design/search-without-scopes.md` has a **Measured (0.1.17)**
      table that meets section 5's budget, with before and after medians.
- [ ] (Test) A run starts at most 3 walks + 1 page read (+1 with the author
      chip and sha hits). Typing fast lands only the newest generation
      (`tests/search.rs`, `search_hold`). The engine thread never runs git.
- [ ] (Spec) `specs/HistorySearch.tla` configs pass unchanged.
      `specs/ShaIndex.tla`'s `MsgRead` reads `r.idx` (section 9) and its
      configs pass. `ShaIndex.cfg` still holds `SettledFresh`.
- [ ] `cargo build`, `cargo test` pass (the known flakes
      `branches_rename_delete_and_track` and `tests/sidebar_virtual.rs`
      excepted). `Cargo.toml` and `Cargo.lock` say 0.1.17, and the commit title
      starts `0.1.17: `.

## 9. The 0.1.13 review's minors

1. **Narrow placeholder undocumented.** 0.1.13 had `short_placeholder`
   (`Search messages`) below `SCOPE_CHIP_NARROW`, which its brief never stated,
   and it did not switch at 1000×800, where it clipped. This design makes it
   moot and documents that: there is one placeholder, `Search commits`, at every
   width (section 2), and the narrow constants are deleted.
2. **`ShaIndex.tla` `MsgRead`** sets `msg = repo` (git as it is). The code's
   walks read over the index's own tips (`--stdin`, `Tips::of_scope`), so the
   model should set **`msg = r.idx`**. Update the comment to say `MsgRead` now
   stands for every text walk (message, author, path), since they all read the
   index's tips. Add the exact-id step: `Ensure` → `Land` with `msg = idx`,
   skipping `MsgRead`. Run every `ShaIndex*.cfg`. The fix configs must still
   pass, and the as-written configs should still fail as documented, or their
   comments should be updated if the change makes them pass.
3. **A 40-character paste waits on the message walk.** Handled by *Exact id*
   (section 5): no walk runs, and the page lands within 50 ms of the index.

## Measured (0.1.17)

Machine: Apple M4 Pro, git 2.54.0 (Apple Git-157), crepe (26,470 commits
across all refs), All branches, warm cache, the sha index ready, idle machine.
Command: `GITHAGO_MEASURE_REPO=/Users/biscuit/git/cookieplace/crepe cargo test
--lib measure_search -- --ignored --nocapture` (`find.rs`,
`measure_search_latency`), median of 10 runs, first page of 2000 rows
(`HISTORY_PAGE`), from the start of the search to the page and to the count.
Before is the same test on 0.1.16 (its default Message scope: page and count
side by side; a sha query's count waits for its id list).

| Query | First page before | after | Budget (1.25× + 20) | Count before | after | Budget (1.25×) |
|---|---|---|---|---|---|---|
| `e` | 82 ms | 147.2 ms | 123 | 234 | 272.8 | 293 |
| `a` | 78 | 147.7 | 118 | 225 | 267.5 | 282 |
| `fix` | 231 | 266.9 | 309 | n/a | 270.6 | n/a |
| `cache` | 334.5 ms | 354.3 ms | 438 | 334.5 | 354.3 | 418 |
| `ben` | 337.4 | 300.4 | 442 | 337.4 | 301.1 | 422 |
| `src` | 324.1 | 375.5 | 425 | 324.1 | 376.0 | 405 |
| `package.json` | 310.4 | 336.2 | 408 | 311.6 | 336.2 | 390 |
| `zzqq` (no match) | 315.8 | 274.6 | 415 | 322.8 | 274.6 | 404 |
| short id (7 hex) | 318.4 | 296.5 | 418 | 318.4 | 296.5 | 398 |
| middle of an id (7 hex) | 326.0 | 305.5 | 428 | 326.0 | 305.5 | 408 |
| full 40-hex id | 306.6 | **29.0** | 50 (hard limit) | 306.6 | 29.0 | n/a |

Rows for `e`, `a` and `fix` (0.1.16 from a separate release build, median
of 7) were added after review. Three changes brought them in: the author walk
prints ids only unless the author chip is set (half the output), the first
page reads 200 rows (`FIRST_ROWS`, about 40 are visible; the rest page from
the id list), and each walk runs under its own `Stop::child()`, so a newer
keystroke ends all of them (`specs/SearchStop.tla`). Counts meet the budget.
The first page for `e` and `a` is still about 25 ms over its budget: it waits
for the path walk (about 105-130 ms, it can bound nothing before it prints).
Every other row meets the budget and the full id is 10× faster than before. The
three walks run side by side, so the longest (about 300 ms) sets the time, as
0.1.16's single `--grep` walk did. The author-ident fallback was not needed.
`cache` finds 339 commits (0.1.16's 338 plus one new commit since). The 0.1.13
minors (section 9) are settled: the placeholder is single (`Search commits`),
`ShaIndex.tla`'s `MsgRead` reads `r.idx` and has `ExactLand`, and a pasted
whole id runs no walk.

## Round 3 notes

- A search's first read asks for `FIRST_ROWS` (200) rows; a re-read (watcher, refresh) asks for `max(shown, FIRST_ROWS)` and `search_first` reads `rows` as given, so shown results are never cut back (HistoryKeyStep `ResultsNotCut`).
- A text of one or two characters without a `/` skips the path walk: a literal pathspec matches whole path components, so it would only find a file or folder named exactly that, and the walk (about 105-130 ms on crepe) held back the first page. Such a file that exists only in older history is not found by one- and two-letter queries; three characters and more, or any text with `/`, walk paths as before. Not re-measured on an idle machine.
