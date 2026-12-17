# Lines per file in a commit's changed files

A commit's CHANGED FILES (the details pane, the file view's commit body)
shows each file's lines added and removed at its row's end, as
`+12 −3`, the signs in `added` and `deleted`, the digits tabular `Meta`
(`controls::file_lines_bound`, the same look as Insights' `lines_text`).
Counts over 9,999 shorten as Insights does (`stats::compact`: `12k`).

- A side with no lines (`+0` on a deletion) is dimmed to 45 %, so the
  row says at a glance which way the file went.
- A binary file has no counts (`git --numstat` gives `-`): nothing shows.
- A rename counts against its new path.
- Screen readers hear "12 lines added, 3 removed" after the path.

## Reading

`CommitDetail::load` reads status and counts in one git call,
`git diff --raw --numstat -z -M` (`diff-tree --root` for a root commit),
parsed by `git::parse_raw_numstat`; `CommitDetail::lines` maps each path
to its counts. There is no second process and no second pass.

Cost, crepe, warm cache, load average 12 to 50:

| commit | `--name-status` | `--raw --numstat` |
|---|---|---|
| HEAD (7 files) | 10 ms | 10 ms |
| 8ca06aecc4 (2,451 files) | 10–30 ms | 150–200 ms |

So a commit of a few thousand files opens its details about 150 ms
later; an ordinary commit not measurably. If that ever matters, the
counts can arrive after the list (a second read), as Insights' lines do.

## Tests

- `git::tests::raw_and_numstat_give_each_file_its_status_and_lines`:
  modified, renamed (by its new path), binary (no counts), deleted; the
  files equal `--name-status`'s.
- The CommitDetail round trip asserts `a.txt`'s `(1, 1)`.
