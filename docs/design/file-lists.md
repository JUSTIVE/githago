# File lists: the keyboard in Path and Tree

The Changes pane's groups (CONFLICTED, UNSTAGED, STAGED), a commit's CHANGED
FILES and a stash's files are file lists (`details::file_list` for the Path
look, `details::tree_list` for the Tree). This note fixes how the keyboard
moves in them, so the two looks behave the same.

## Arrows

| Keys | Path | Tree |
|---|---|---|
| ↓ / ↑ on a row | the next / previous row of the same list | the same, folder rows counted |
| ↓ on a list's last row, ↑ on its first | stays on it | stays on it |
| → | (nothing) | opens a closed folder; on an open one, moves to its first row |
| ← | (nothing) | closes an open folder; on a file or a closed folder, moves to the folder it is in |

The arrows stop at a group's edge in both looks. They do not cross into the
next group, and they do not fall through to the history's ↑ / ↓. Before
this, ↑ / ↓ on a Path row fell through to the history: they moved its
selection, and the right pane left the row the user was on. From a group's
edge, Tab and Shift+Tab move on through the group's header and actions to
the next group, as they always have. Held keys repeat.

## Focus after a row's action

- A file row's action (Stage, Unstage, Discard) works as before.
- A conflicted row's last action: the next conflicted row, else the first
  UNSTAGED row, else the UNSTAGED header (everyday-git-2.md, section 6).
- A folder row's Stage all, Unstage all or confirmed Discard all, in the Tree:
  once the folder's row leaves the list, the keyboard goes to the row now at
  its place (the next row), else the list's last row (the one before it), else
  the group's header. A cancelled Discard all does not move it.
