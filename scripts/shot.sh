#!/bin/sh
# Screenshots githago's window in a given state, without touching the
# saved tabs. Builds the debug binary first.
#
#   scripts/shot.sh <repository> <out.png> [scene] [light|dark]
#
# scene: history (default), history-branch, history-author, stash, commit, diff, split, file-diff, file-diff-history, file-diff-deep, file-diff-history-wip, prompt, prompt-error, error, load-error,
# loading, first-load, history-fanned, wip, worktree-wip, changes-tree, empty-window, empty-repo, settings,
# settings-signed-out, settings-fetch-error, settings-empty, entrance-30, entrance-60,
# rail-collapsed, zoom-pill, open-recents, rail-collapsed-recents, insights, insights-all, insights-loading, insights-tip, insights-lines, insights-lines-tip, insights-heat-tip
# (src/shell/scene.rs). wip wants a repository with changes, empty-repo a
# fresh `git init`. SHOT_SIZE=1100x800 sets the shot's window size (GITHAGO_SIZE=1100x800 opens the window that size). GITHAGO_ZOOM=1.25 sets the zoom for the run. The
# image is scaled to 1600 px wide.
set -eu
repo=$1 out=$2 scene=${3:-history} appearance=${4:-dark}
here=$(cd "$(dirname "$0")/.." && pwd)
cargo build --quiet --manifest-path "$here/Cargo.toml"
GITHAGO_EPHEMERAL=1 GITHAGO_SCENE=$scene GITHAGO_APPEARANCE=$appearance \
  "${CARGO_TARGET_DIR:-$here/target}/debug/githago" "$repo" >/dev/null 2>&1 &
pid=$!
trap 'kill $pid 2>/dev/null' EXIT
sleep 6
id=$(swift "$here/scripts/window-id.swift" "$pid")
if [ -z "$id" ]; then echo "githago's window did not appear" >&2; exit 1; fi
size=${SHOT_SIZE:-1440x900}
w=${size%x*} h=${size#*x}
osascript -e "tell application \"System Events\" to tell (first process whose unix id is $pid) to set {position, size} of window 1 to {{40, 40}, {$w, $h}}" >/dev/null 2>&1 \
  && sleep 2 || echo "could not size the window (System Events): left as it opened" >&2
screencapture -x -o -l "$id" "$out"
sips -Z 1600 "$out" >/dev/null
kill $pid
echo "$out"
