#!/bin/sh
# The perf harness (docs/design/perf-pass.md, section 9): runs every
# headless flow of `examples/perf.rs` `runs` times on a repository and prints
# each flow's median. refresh_status and refresh_fetch write to the repository,
# so give a copy of it as the third argument (`cp -c -R`); without one they
# are skipped.
#
#   CARGO_TARGET_DIR=target/perf scripts/perf.sh <repo> <small-repo> [<copy-of-repo>] [runs]
#
# The real-window numbers (frames, items, drain) come from the debug scenes
# `perf-scroll` and `perf-sidebar` with NSH_FPS=hidden; see scripts/perf-window.sh.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
repo=$1 small=$2 copy=${3:-} runs=${4:-5}
target=${CARGO_TARGET_DIR:-$here/target}
cargo build --quiet --release --example perf --manifest-path "$here/Cargo.toml"
bin="$target/release/examples/perf"
for flow in startup tab_switch select_commit open_diff open_tags filter_type refresh_status refresh_fetch search insights; do
  arg=$repo
  case $flow in
    refresh_*) [ -n "$copy" ] || continue; arg=$copy ;;
  esac
  i=0
  : >"${TMPDIR:-/tmp}/perf-$flow.out"
  while [ "$i" -lt "$runs" ]; do
    "$bin" "$flow" "$arg" "$small" >>"${TMPDIR:-/tmp}/perf-$flow.out" 2>&1 || echo "$flow: failed" >&2
    i=$((i + 1))
  done
  for key in $(sed -n 's/=.*//p' "${TMPDIR:-/tmp}/perf-$flow.out" | sort -u); do
    case $key in filter_keys) continue ;; esac
    med=$(sed -n "s/^$key=//p" "${TMPDIR:-/tmp}/perf-$flow.out" | sort -n | awk '{ a[NR] = $1 } END { print a[int((NR + 1) / 2)] }')
    echo "$flow $key median=$med"
  done
  grep '^filter_keys=' "${TMPDIR:-/tmp}/perf-$flow.out" | tail -3 || true
done
