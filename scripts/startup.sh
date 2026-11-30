#!/bin/sh
# Startup time and memory of githago with N tabs, headless (no window, so it
# runs with the screen locked): the time until the shown tab's history shows
# its newest commit, the resident memory then and once every tab's reads are
# done, and the process's peak (`/usr/bin/time -l`); then the cost of one
# refresh of the first repository (`Snapshot::load`, median of 15). Builds
# the release examples first; runs the startup `runs` times.
#
#   scripts/startup.sh [runs] <repository>...
#
# With no repository, open-webui three times (three tabs of a large
# repository): scripts/startup.sh 5 ~/git/personal/open-webui{,,}
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
runs=${1:-5}
[ $# -gt 0 ] && shift
if [ $# -eq 0 ]; then
  big="$HOME/git/personal/open-webui"
  set -- "$big" "$big" "$big"
fi
cargo build --quiet --release --example startup --example snapshot --manifest-path "$here/Cargo.toml"
bin="$here/target/release/examples/startup"
i=0
while [ "$i" -lt "$runs" ]; do
  out=$( { /usr/bin/time -l "$bin" "$@" 2>&1 1>&3 | grep 'maximum resident' >&2; } 3>&1 2>&1 )
  line=$(printf '%s\n' "$out" | grep '^tabs=')
  peak=$(printf '%s\n' "$out" | awk '/maximum resident/ { printf "%.1f", $1 / 1048576 }')
  echo "$line peak_mb=$peak"
  i=$((i + 1))
done
"$here/target/release/examples/snapshot" "$1" 15
