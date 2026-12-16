# Search messages and shas together (0.1.13)

This widens the history search that `docs/design/finding-things.md` (sections 2,
5 and 9) brought in: the ⌘F band, `src/find.rs` and `src/store/search.rs`. It changes
two things:

1. **The default scope also finds commits by sha.** One search in the default
   scope finds commits by their summary, their description (the body) and their id.
   The id matches anywhere: at the start, in the middle or at the end, in any case.
   Commits found by id join the same list, in history order. The count, the
   paging (`more`) and the empty state are updated to match.
2. **The Sha scope matches anywhere in the id**, not only at its start.

These stay as they are: the Author and Path scopes, the branch chip, the author
chip, the 150 ms debounce, and the generations of `specs/HistorySearch.tla`
(`NewestLands`, `NoStaleLand`, `BoundedRunning`, `PageOfSameQuery`,
`FilterSurvivesRefresh`). The palette's own sha matching (⌘K, prefix) is not
changed here.

Screenshots of the app as it is now were taken on crepe (26,415 commits across
all refs), in both appearances. The test host typed `cache` into the band: 338
commits, with nothing lit in most rows because the word is in their
descriptions. Measured on crepe, `git rev-list --topo-order` over every ref
takes 50 ms. `git rev-list --grep=cafe` takes 270 ms. A substring scan of every
id for `cafe` finds **19** commits by sha and only **4** by message. Section 2's
threshold rests on these numbers.

## 1. Goal

Find a commit from whatever piece of it the user has: a word from its summary,
a phrase from its description, or seven characters of an id pasted from a CI
log or a review comment. The user presses ⌘F, pastes `e4b91c0` or types
`91c0e4b`, which is the middle of an id they half remember, and the commit is
the row there. They don't need to pick *Sha* first or know which end of the
id they have. Typing `cache` still lists the commits that mention cache, as
before.

### How the five principles shape it

| Principle | How this design serves it |
|---|---|
| 1. Clean, light, open, fast | No new control, row or pane. The band keeps its two rows and 76 pt. The change is in what one field finds. Nothing waits: the sha index is built once per repository and branch scope, off the engine thread. It is started when the band opens, so it is ready before the first keystroke has finished its debounce. Each later keystroke scans it in memory (about 1 ms on crepe) and runs no git for the sha half. A hex query's count is exact as soon as its first page lands, so it never shows `2000+`. |
| 2. Celebrate typography | Ink alone shows why a row was found. A summary match is in `primary` ink, as before. A sha match is the matched characters of the id in `foreground` against the id's `muted_foreground` Mono. When the match lies past the id's seventh character, the id column shows the part that matched, led by `…`, in the same seven Mono cells. There are no badges, icons or "matched by sha" labels. A row found only by its description lights nothing, as today. |
| 3. Alive in motion | The band's existing motion is kept (it glides in and its content fades in). Results that land, lit ink and the scope chip's new name play nothing, because they are data and not the user moving something. Reduced motion is honoured by the existing paths (section 7). |
| 4. Content, not chrome | Commits found by sha are ordinary history rows, with the same columns, avatars and refs. The id column, which is already content, explains the match. No group header splits "by message" from "by sha", because one list in history order is the history. |
| 5. Authentically digital | Flat ink on flat fills only. The tokens used are `primary`, `foreground`, `muted_foreground`, `secondary`, `background`, `ring` and `destructive`, all of them existing. **No new colour, no new token**: `theme.json` and `src/ui/` are unchanged. |

## 2. Layout

The window's frame keeps its sizes: rail 184, toolbar 52, sidebar 236, history
flex (660 at the default 1440 width), right pane 360. The search band keeps
finding-things.md's layout exactly: a 12 pt spine, `pt 8`, row 1 at 28, `gap 8`,
row 2 at 24, `pb 8`, 76 pt in all, on the list's `background` with no rule.

What changes is text inside it and the id column of result rows.

### Row 1: scope chip and field

| Scope | Chip label (`Scope::name`) | Placeholder (`Scope::placeholder`) | Accessible name of the field (`Scope::field_name`) |
|---|---|---|---|
| default (`Scope::Message`) | **`Message or sha`** | **`Search messages and shas`** | **`Search messages and shas`** |
| Author | `Author` | `Search authors` | `Search authors` |
| Sha | `Sha` | **`Part of a sha, 4 or more characters`** | `Search shas` |
| Path | `Path` | `Path, like src/store.rs` | `Search paths` |

The chip's menu lists the same four names in this order. Read top to bottom,
it goes from the broad default to the narrow scopes.

- **Chip width.** `Message or sha ▾` in the chip's 14 pt text with 8 pt padding
  and the 4 pt + 12 pt caret is about 120 pt, against about 80 pt for
  `Message ▾` today. At the default width the field still gets about 480 pt.
- **Narrow history** (history pane below **380 pt**, as at a 1000 pt window (about 348 pt there)
  with both side panes open): the chip shows the short label **`Message`**.
  Its accessible name stays `Search in: Message or sha`. That keeps the field's
  120 pt minimum and the close button inside the pane, with no clipping. The
  switch happens at layout and has no motion.

### Row 2: chips and count

The row and its layout are unchanged. The count text follows section 5.

### Result rows: the id column

The id column keeps its width (`HistoryColumns::id`, 7 Mono cells plus the
GitHub status mark's slot) and its right alignment. Nothing reflows between a
lit and an unlit row.

A row's id **matches** when the shown results' query is in the default scope or
the Sha scope, the query is a sha query (section 5's threshold), and the row's
full 40-character id contains the query, in any case.

| Where the match is in the full id | What the 7 cells show | Lit (in `foreground`) |
|---|---|---|
| Ends within the first 7 characters | the short id, `a1b2c3d` | the matched characters, wherever they are among the 7 |
| Ends past the 7th character | `…` followed by the **6 characters ending at the match's end**: `…c3d4e5` | the matched characters that are visible (all 6 when the query is longer than 6) |
| Does not match | the short id | nothing |

- The `…` is `muted_foreground` Mono, one cell wide, so `…` with 6 characters
  fills the same 7 cells as a short id. If the Mono face draws `…` wider than
  one cell, use the 6 characters with no ellipsis, right-aligned. Every case
  must stay 7 cells.
- Use `ui::controls::matched_text(&shown, &[range], Type::Mono)`. It already
  draws a Mono match in `foreground`. No new control.
- When the summary matches too (a hex word such as `added` in both), the
  summary is lit in `primary` and the id in `foreground`. Both can be lit on
  one row.
- A row found only by its description lights nothing, as today.

Sketch at the default width (dark, 32 pt rows; `·` is the status mark slot):

```
| 12 |Message or sha ▾| 8 |⌕ 91c0e4b………………………………………⊗| 8 |✕| 12 |
| 12 |All branches ▾| 4 |Anyone ▾|                     flex |1 commit| 12 |
  ◯  Fix the release cache key        (avatar)  2026-11-30   · …91c0e4b
                                                                 ^^^^^^ foreground; … and the 7th cell muted
```

## 3. Components

All of these exist. **No new control and no new variant.**

| Part | Control | Change |
|---|---|---|
| Scope chip | `ui::controls::filter_chip` | label text only (plus the narrow short label) |
| Field | `ui::controls::search_field` | placeholder and name text only |
| Close | `ui::controls::icon_button(Icon::Close, "Close search")` | none |
| Branch, author chips | `filter_chip` | none |
| Count | `Type::Meta`, tabular | text rules (section 5) |
| Hint under the field | `ui::controls::field_error` | Sha-scope text (section 5) |
| Summary lit | `matched_text(.., Type::Body)` | none |
| Id lit | `matched_text(.., Type::Mono)` | any range, windowed (section 2), no longer only a prefix |
| Empty state | `ui::controls::empty_state` + `button("Clear filters")` | hint wording (section 5) |

The chip and field states (rest, hover, pressed, focused, disabled while the
history first loads, and the chip's *set* fill) are the existing ones. The
scope chip is never *set*. That has not changed.

## 4. Tokens

These existing tokens are used: `background` (band, list), `secondary` (field,
chip hover fill), `ring` (focused field frame), `primary` (summary match ink,
caret), `foreground` (id match ink, text), `muted_foreground` (id rest ink,
`…`, placeholder, count), `destructive` (hint and error line), `muted` (row
hover), `selection` (selected row). Type comes from the ramp: Meta (count, hint), Body (summary), 14/20 text (chips,
field), Mono (ids), Title (empty state title).

**No new token. `theme.json` is unchanged.** No raw colours.

## 5. States

### What counts as a sha query

- **Sha scope:** 4 to 40 characters, all `0–9 a–f A–F` (`palette::is_sha`,
  unchanged). Shorter or non-hex input shows the hint and runs nothing, as today.
- **Default scope:** **5 to 40** hex characters. Below that the default scope
  searches messages only. Why 5: on crepe, a 4-character hex word (`cafe`,
  `face`, `feed`, `dead`) matches about 15 to 19 ids by chance, more than its
  real message matches. At 5 characters the chance falls to about one, and at 7
  (a pasted short id) to almost none. Someone who wants a 4-character fragment
  of an id picks *Sha*. Non-hex text (`cache`) is never a sha query.

### The states

| State | What shows |
|---|---|
| **Band open, empty field** | History unfiltered, count empty, as today. The sha index for the current branch scope starts building in the background, with nothing on screen. |
| **Typing, debounce pending** | The previous results stay. Nothing changes until the debounce ends (150 ms). |
| **Loading** (run longer than 150 ms, for example the first query while the index is still building) | Count reads `Searching…` (existing `after_delay` rule). The list keeps the previous results and never goes blank. |
| **Results, message query** (non-hex, or hex below the threshold) | As today: `log --grep` pages, count `N+ commits` until `rev-list --count` lands, then `N commits`. |
| **Results, sha query in the default scope** | Commits matching by message **or** id, once each, in history (`--topo-order`) order. The count is exact with the first page (`7 commits`, `1 commit`), never `N+`. Paging continues with no new search. |
| **Results, Sha scope** | Commits whose id contains the query, in history order, with an exact count. |
| **No match** | `empty_state("No commits match", Title, hint, Clear filters while a chip is set)`. Hint by scope: default with a sha query: `Nothing in messages or shas matches “91c0e4b” on any branch.`; default otherwise: `Nothing in messages matches “cache” on any branch.` (as today); Sha: `No sha contains “91c0e4b” on any branch.`; Author and Path: as today. An author on the chip adds ` by Ben Ito` before the branch words, as today. |
| **Sha scope, invalid** | Hint under the field in `destructive` Meta: `A sha is 4 to 40 characters 0–9 and a–f` (`SHA_HINT`, unchanged). Results are cleared to the history, as today. |
| **Error** | If git fails (including the index build), the count reads `Search failed` and the line under the field gives git's first line. The previous results stay. A failed or stopped index build is not cached, so the next keystroke tries again. |
| **Long text** | The field scrolls its text. The empty-state hint cuts the query at 40 characters with `…`. A 40-character sha fills the field. Nothing grows the band. |
| **Many items** | A common hex word in the default scope (`added`: 192 message hits and 3 sha hits on crepe) lists them together, with an exact count, paged by `HISTORY_PAGE` as the list nears its end. Sha-scope hits are few by nature. |
| **Branch chip, author chip** | Sha matches obey both. The index is per branch scope (`All`, `Local`, `Current` walk different revisions). Author filtering applies to sha candidates exactly as `--author` does to message hits (fixed string, any case, against `Name <email>`). |
| **Repository refreshed** (commit, fetch, checkout) | `rerun_search` runs as today. The index for a scope whose ref tips changed is rebuilt once, and the results shown stay until the rerun lands (`FilterSurvivesRefresh`). |
| **Keyboard focus** | Unchanged: the field has the keyboard while the band is open. ↓ or ↩ moves into the results. The selected row's id lit state is the same as the unselected one, over the `selection` fill. |

### Engine and process budget

The implementer meets these requirements. The design review checks the
results, not the code.

- **The sha index.** It holds the full ids of every commit a branch scope
  walks, in `--topo-order`, built with one `git rev-list --topo-order <revs>`
  (50 ms and about 1 MB on crepe). It is cached per tab, keyed by
  (repository root, `Branches`, the walked refs' tips), and dropped when the tab
  closes. At most one build per key runs at a time, and concurrent runs share
  it. It is built on a `blocking` thread and never on the engine thread. The
  band opening (and a branch chip change) starts the build in advance.
- **The index is not a run's.** A newer generation does not stop a build that it
  would itself need. A run waiting on the build is simply superseded, and
  because only runs land results, `NewestLands` and `NoStaleLand` hold
  unchanged. If the implementer lets runs stop builds, or lets a stopped build
  be cached, they model it in `specs/HistorySearch.tla` (a new config) before
  shipping.
- **Per run with a sha query, at most 3 git processes:** one
  `rev-list --regexp-ignore-case --fixed-strings --grep=<q> <revs>` for message
  hits (default scope only), one for the author filter on the sha candidates
  when an author is set, and one `log --no-walk=unsorted <LOG_FORMAT> <ids…>`
  to read the page. The sha half is an in-memory scan of the index. The merged
  id list is kept with the shown results, so the next page is one `log --no-walk`
  over the next slice and runs no search again. Today's Sha scope, which runs
  `rev-parse --disambiguate` and then `cat-file` and `log` **once per
  candidate**, is replaced.
- **Per run with a message query:** unchanged (`log` page plus
  `rev-list --count`).
- Every git a run starts is under that run's `Stop`, so a newer keystroke kills
  it, as today.

## 6. Keyboard and accessibility

- **Shortcuts.** Unchanged: ⌘F opens the band or focuses the field (⌘F in the
  field closes it). ↓ and ↩ go from the field into the results. Esc clears the
  query, then closes the band. Palette ⌘K → *Search history for “…”* opens the
  default scope, which now also finds shas.
- **Tab order.** Unchanged: scope chip, field, close, branch chip, author chip,
  then the list.
- **Accessible names:**
  - scope chip `Search in: Message or sha` (also when it shows the short label)
  - field `Search messages and shas` in the default scope, `Search shas` in Sha
  - a result row found by sha appends `, sha contains 91c0e4b` (the query, in
    lower case) to its existing label (`summary, author, date, commit
    a1b2c3d`). Then VoiceOver says why a row whose id shows `…` is there.
  - `matched_text` keeps the shown string (`…c3d4e5`) as its own label. The
    row's label carries the full meaning.
- **Announcements.** Unchanged: the count is announced once the search settles
  (`announce_for_accessibility(commits_text(..))`). For a sha query that is
  when the first page lands, because the count is exact then.

## 7. Motion inventory

| State change | Tool | Duration, easing | Reduced motion |
|---|---|---|---|
| Band opens or closes (history moves down or up) | existing `glide(motion::BASE)` | BASE, standard ease | instant (glide honours it) |
| Band content appears | existing `motion().entering(motion::fade())` | fade token | instant |
| Scope chip label changes (menu pick, narrow short label) | **none**: a text swap, and the chip's width snaps | — | — |
| Placeholder changes with scope | **none**: text | — | — |
| Results land, page appended, rerun after refresh | **none**: data arriving, not a user's move; the previous results stay until then | — | — |
| Lit ink appears or moves (summary, id window) | **none**: it is part of the row's text | — | — |
| Count text changes (`Searching…` → `7 commits`) | **none**; `Searching…` waits 150 ms (`after_delay`, a delay, not motion) | — | — |
| Hint or error line shows or hides | **none** (existing `field_error`) | — | — |
| Chip pressed fill while its menu is open, row hover, selection | existing `transition_colors` (INSTANT/FAST tokens) | as existing | instant |
| Empty state appears | **none** (existing) | — | — |
| Index builds in the background | **none**: invisible | — | — |

No new motion is added. Everything that moves today already goes through
`glide`, `motion()` or `transition_colors`, which read `reduce_motion()`.

## 8. Acceptance criteria

Shoot on crepe at 1440×900 in both appearances, through a temporary
`.nsh/shots/*.test.tsx` (`app.keyboard.press("mod+f")`,
`app.type("label:Search messages and shas", …)`, `app.screenshot`), plus
`SHOT_SIZE=1000x800` for the narrow case.

- [ ] The band at rest shows the chip `Message or sha ▾` and the placeholder
      `Search messages and shas`. The band is still 76 pt with no rule under
      it, in both appearances.
- [ ] `cache` (non-hex) gives the same list and count as 0.1.12 (338 commits on
      crepe at this HEAD). Summaries are lit in `primary` where they contain
      it, and no id is lit.
- [ ] The full 7-character short id of the 20th row in the history, typed in
      the default scope, lists that commit with its whole id lit in
      `foreground`, and the count reads `1 commit` with no `+`.
- [ ] 7 characters taken from the **middle** of a full id (characters 15–21)
      list that commit. Its id column reads `…` plus 6 characters with the
      match lit, in the same width and right edge as the ids above and below it.
- [ ] A hex word such as `added` mixes rows lit in the summary (`primary`) and
      rows lit in the id (`foreground`) in one list, with dates in history
      order and no group header. The count is exact (no `+`).
- [ ] `cafe` (4 hex) in the default scope lights no id. In the Sha scope it
      lists about 19 commits with the matched 4 characters lit wherever they
      fall in the id.
- [ ] Sha scope, `abc`: the `destructive` Meta hint `A sha is 4 to 40
      characters 0–9 and a–f` shows under the field. The Sha placeholder reads
      `Part of a sha, 4 or more characters`.
- [ ] A hex string with no match (`0123456789abcdef`) shows `No commits match`
      with `Nothing in messages or shas matches “0123456789abcdef” on any
      branch.`, and in the Sha scope `No sha contains “…” on any branch.`
- [ ] With **Current branch** set, an id from a remote-only commit is not
      listed, and the hint says `on the current branch`.
- [ ] At a 1000 pt wide window the chip reads `Message`. The field is at least
      120 pt, the close button is fully inside the pane, and nothing clips.
- [ ] No new colour: only existing tokens appear, with no borders or shadows
      added and no badge or icon on sha-matched rows.
- [ ] (Test or log, not a screenshot) A sha query in the default scope starts
      at most 3 git processes per run. The second and later keystrokes start
      no `rev-list` over all refs. The engine thread never waits on git.
- [ ] (Test) Typing quickly still lands only the newest run's results
      (`tests/search.rs`, `search_hold`). The `specs/HistorySearch.tla`
      configs pass unchanged.
- [ ] `Cargo.toml` and `Cargo.lock` say 0.1.13, and the commit title starts
      with `0.1.13: `.
