# Solo branch: the history of one branch

Builds on `docs/design/search-highlight.md` (0.1.41: the search lights
matches in place and never narrows) and `docs/design/head-lane.md`.

Code:

- `src/git.rs`: `Solo`, `Snapshot::solo`, `Snapshot::load_signed_solo`.
- `src/find.rs`: `Branches::Solo`, `Branches::of`, `Query::branches`,
  `solo_candidates`, `branches_containing`.
- `src/store/search.rs`: `Search::solo`, `Store::solo`, `Store::leave_solo`,
  `Store::solo_landed`.
- `src/store.rs`: the refresh's read, `rows`, the stash and worktree
  weaves, `wip_shows`, `step_back`.
- `src/store/narrow.rs`: `Narrow::solo`.
- `src/shell/branch_menu.rs` (`solo_item`), `src/shell/commit_menu.rs`,
  `src/shell/history.rs` (`solo_band`, the chips' menus),
  `src/ui/controls.rs` (`removable_chip`).
- Test: `tests/branch_solo.rs`; unit tests in `src/find.rs`.

## 1. What

Solo narrows the history to one branch: only the commits its tip reaches
(`git log <branch>`), the graph laid out for those alone. Everything else
leaves the list: other branches' commits, stash rows, other worktrees' work
in progress rows, and the work in progress row unless the soloed branch is
HEAD's. It lasts until it is left, per repository tab, and is not saved
across launches.

## 2. How it narrows

Since 0.1.41 nothing else narrows the history (the search band's branch
chip is gone), so solo goes through the history's own read, not the
search:

- `Search::solo` holds the branch asked for. Every read of the repository
  (`refresh_focusing_held`) passes it to `Snapshot::load_signed_solo`, whose
  log walks `git log refs/heads/<name> --topo-order -n <limit>` (or
  `refs/remotes/…`) instead of `--branches --remotes --tags HEAD`. The
  snapshot records which branch it was read for (`Snapshot::solo`), so
  what the rows, the graph and the search use is what was read, never the
  signal ahead of it.
- Paging, the virtual list and the reveal paths are the history's own:
  `load_more` raises the limit and reads again, as for the whole history.
- Soloing reads again from the first page (`HISTORY_PAGE`), the whole
  history's limit set aside; leaving puts it back (never below what is
  loaded) and reads again. Both reads are `Origin::Glide`: the rows glide
  as they land. The shown history stays until the read lands; an older
  read landing after is dropped by the load generations as for any read.
- Lane 0 is the soloed branch's first-parent line (head-lane.md): `rows`
  passes the soloed history's first row, its tip, as the lane's lead in
  place of HEAD.
- Stash rows and other worktrees' rows are not woven in while the listed
  history is soloed. The work in progress row shows only when the soloed
  branch is the checked-out one.
- A read that finds the soloed branch gone (deleted, pruned) leaves solo.

### The search within a soloed history

The 0.1.41 search requires that the index and the history walk the same
revisions in the same order. While soloed:

- `Query::branches` is `Branches::Solo(<full ref>)`, taken from the
  snapshot the history lists (`Branches::of`). The id index is a slot of
  its own keyed by it (one `rev-list --topo-order <ref>`), and the three
  walks run over that ref alone: matches, the count and a far match's
  position (`read_for`, `load_upto`) are all of the soloed history.
- A query differs by its branches, so soloing or leaving while the band is
  open runs the search again over the new history once its read lands
  (`rerun_search`), the old matches lit until then.

## 3. Menus

- A LOCAL branch's menu (sidebar row, ⌃↩ on it, its chip in the history):
  `Solo <name>`, after `Checkout <name>`.
- A REMOTE branch's menu (sidebar row, its chip in the history):
  `Solo <name>`, then Merge.
- A commit's menu (its history row): after the checkout and merge items, in
  a group of its own,
  - the branches at the commit, when there are any: one is `Solo <name>`;
    more are a `Solo branch` submenu naming each, HEAD's branch first, then
    the other local ones, then the remote ones;
  - else the branch that reaches it (`for-each-ref --contains`, asked only
    for such a commit, in the same blocking read as the menu's other
    facts): HEAD's branch when it holds the commit, else the first local
    one, else the first remote one, as `Solo <name>`;
  - else `Solo branch`, disabled (a commit no branch reaches).

The item of the branch already soloed is ticked; choosing it again leaves
solo. Choosing another branch's switches to it. A ref stack (several refs
on one row) keeps the commit's menu, whose `Solo branch` submenu names them.

## 4. Indicator

A band over the column header, on the list's fill, 12 pt spine, 8 pt above
and below: a removable chip (`ui::controls::removable_chip`, SM 24, the
`secondary` fill and `foreground` text, a 12 pt branch glyph in
`muted_foreground`) reading `Solo: <branch>`, its 20 pt ✕ washing `input`
on hover. With the search band open it sits right under it, the search
band's own 8 pt bottom the gap (no top padding of its own). It arrives with
a fade and the history glides as the read lands.

Screen readers hear the chip as `Solo branch: <name>` and the ✕ as
`Leave solo <name>`.

## 5. Keys

- The menus open by keyboard as before (⌃↩ on a sidebar row).
- Escape steps back (`Store::step_back`): after a dialog, a diff, a file
  view, the search band (its query first, then the band) and the details,
  and before the PR pane, the stash and the selection, it leaves solo.
- Soloing and leaving keep the selected commit: soloing a branch that
  does not reach it lets it go with the read, and leaving selects it again
  (loading pages to it if needed) and scrolls it into view; one the solo
  still lists is scrolled into view as the read lands.

## 6. Edge cases

- A detached HEAD: the work in progress row hides while any branch is
  soloed.
- A local branch named with a slash and a remote branch of the same name
  are told apart: the read walks the full ref (`refs/heads/…`,
  `refs/remotes/…`, followed by `--` so it is never taken for a path).
- Large repositories (crepe: 27k commits, ~1300 refs): a soloed read is the
  history's read with one ref (its first page is about 25 ms of `log`);
  `for-each-ref --contains` (about 0.4 s under load) runs only for a commit
  with no branch at it, off the engine thread.
