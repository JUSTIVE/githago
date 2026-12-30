#!/bin/sh
# Screenshots githago's window in a given state, without touching the
# saved tabs, through nsh's macOS test host (`nsh test --target macos`;
# `brew install longbridge/tap/nsh`): its screenshot draws the window in
# process when the window server has no picture of it, so it works with the
# screen locked, and the window never takes the keyboard. SHOT_LEGACY=1
# runs the debug binary and `screencapture` instead (an unlocked screen).
#
#   scripts/shot.sh <repository> <out.png> [scene] [light|dark]
#
# scene: history (default), history-solo, history-solo-search, history-branch, history-author, history-authors-picked, history-authors-menu, history-col-hot, search, search-next, search-far (GITHAGO_SCENE_SEARCH), stash, commit, commit-markdown, commit-scrolled, file-markdown, file-markdown-source (GITHAGO_SCENE_FILE), diff, split, file-diff, file-diff-history, file-full, file-plain, file-plain-markdown (GITHAGO_SCENE_FILE), file-plain-deleted, perf-file-display, file-diff-deep, file-diff-history-wip, prompt, prompt-error, error, load-error,
# flight-file, flight-history, flight-slow, flight-storm, flight-scroll (shared element flights; docs/design/shared-element-transitions.md), loading, first-load, history-fanned, history-tag-held, wip, worktree-wip, changes-tree, empty-window, empty-repo, settings,
# settings-signed-out, settings-fetch-error, settings-empty, entrance-30, entrance-60,
# accent-<blue|sky|teal|moss|sand|pink|plum|violet|slate|graphite>, accent-custom-<rrggbb>, settings-repos, settings-repos-custom, sidebar-tree, sidebar-tree-<accent key>, sidebar-tree-remote, sidebar-tree-filter, sidebar-tree-narrow, branch-lead, branch-lead-remote, branch-lead-cleared, sidebar-hot, sidebar-narrow, sidebar-wide, sidebar-worktrees, sidebar-stashes, sidebar-github, sidebar-github-pulls,
# settings-shortcuts, settings-shortcuts-changed, settings-shortcuts-recording, settings-shortcuts-conflict, settings-shortcuts-blocked,
# settings-shortcuts-search, settings-shortcuts-search-none, palette-changed,
# rail-collapsed, zoom-pill, open-recents, rail-collapsed-recents, insights, insights-all, insights-loading, insights-tip, insights-lines, insights-lines-tip, insights-heat-tip
# (src/shell/scene.rs). wip wants a repository with changes, empty-repo a
# fresh `git init`. SHOT_SIZE=1100x800 sets the shot's window size (GITHAGO_SIZE=1100x800 opens the window that size). GITHAGO_ZOOM=1.25 sets the zoom for the run. The
# image is scaled to 1600 px wide.
set -eu
repo=$1 out=$2 scene=${3:-history} appearance=${4:-dark}
here=$(cd "$(dirname "$0")/.." && pwd)
size=${SHOT_SIZE:-1440x900}
w=${size%x*} h=${size#*x}
case $out in /*) ;; *) out="$PWD/$out" ;; esac
case $repo in /*) ;; *) repo="$PWD/$repo" ;; esac

if [ -z "${SHOT_LEGACY:-}" ]; then
  command -v nsh >/dev/null || { echo "nsh is not installed: brew install longbridge/tap/nsh (or SHOT_LEGACY=1)" >&2; exit 1; }
  # A test file of one step list, beside the app (`open("../..")` is the
  # root `nsh.json` names). The scene and the repository go by environment,
  # which the host passes to the app.
  dir="$here/.nsh/shots"
  mkdir -p "$dir"
  test="$dir/shot-$$.test.tsx"
  log="$dir/shot-$$.log"
  trap 'rm -f "$test" "$log"' EXIT
  cat >"$test" <<TSX
import { open, test } from "nsh/test";

test("shot", async () => {
  const app = await open("../..");
  await app.setViewport($w, $h);
  await app.wait(${SHOT_WAIT:-6000});
  await app.screenshot("$out");
});
TSX
  if ! (cd "$here" && GITHAGO_REPO=$repo GITHAGO_EPHEMERAL=1 GITHAGO_SCENE=$scene GITHAGO_APPEARANCE=$appearance \
    nsh test --target macos "$test" >"$log" 2>&1); then
    cat "$log" >&2
    exit 1
  fi
  sips -Z 1600 "$out" >/dev/null
  exit 0
fi

cargo build --quiet --manifest-path "$here/Cargo.toml"
GITHAGO_EPHEMERAL=1 GITHAGO_SCENE=$scene GITHAGO_APPEARANCE=$appearance \
  "${CARGO_TARGET_DIR:-$here/target}/debug/githago" "$repo" >/dev/null 2>&1 &
pid=$!
trap 'kill $pid 2>/dev/null' EXIT
sleep 6
id=$(swift "$here/scripts/window-id.swift" "$pid")
if [ -z "$id" ]; then echo "githago's window did not appear" >&2; exit 1; fi
osascript -e "tell application \"System Events\" to tell (first process whose unix id is $pid) to set {position, size} of window 1 to {{40, 40}, {$w, $h}}" >/dev/null 2>&1 \
  && sleep 2 || echo "could not size the window (System Events): left as it opened" >&2
screencapture -x -o -l "$id" "$out"
sips -Z 1600 "$out" >/dev/null
