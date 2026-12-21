# Sidebar sections share the height

## Problem

In a repository with hundreds of branches, WORKTREES showed its header and
count but no row. Every open sticky section grew from its own height
(`flex: 1 1 auto`) under a cap of its rows. When the open sections were
taller than the sidebar, flexbox shrank each in proportion to that height:
LOCAL with 290 rows kept nearly all the room, and a section of a few rows
shrank to its header (its `min_h`).

## Rule

An open section is `flex: 1 1 0`, still capped at its own rows
(`section_chrome` in `src/ui/controls.rs`). The open sections start from an
even share of the sidebar's height. One whose rows fit in its share takes
only its rows, and what it leaves goes to the others in even shares. So:

- a short section (a few worktrees, a few stashes) shows all its rows;
- long sections split what is left evenly and scroll inside it;
- a folded section is its header alone, as before;
- when everything fits, nothing changes: each open section is its rows tall.

## Test

`tests/sidebar_share.rs`: 400 branches and two more worktrees. Both
worktree rows are on screen and unclipped, and LOCAL's first rows still
show. The test fails without the rule.
