#!/bin/sh
# Builds githago.app (scripts/bundle.sh) and installs it, replacing any
# copy already there. Quits a running githago first so the new build is
# the one that opens next.
#
#   scripts/install.sh           # -> /Applications/githago.app
#   scripts/install.sh --open    # and opens it
#
# Environment:
#   INSTALL_DIR  where githago.app goes (default /Applications)
#   Every variable scripts/bundle.sh reads (BUNDLE_ID, SIGN_IDENTITY, ...).
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
dest=${INSTALL_DIR:-/Applications}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

BUNDLE_DIR=$work "$here/scripts/bundle.sh"

if pgrep -xq githago; then
  osascript -e 'quit app "githago"' 2>/dev/null || pkill -x githago || true
  while pgrep -xq githago; do sleep 0.2; done
fi

mkdir -p "$dest"
rm -rf "$dest/githago.app"
ditto "$work/githago.app" "$dest/githago.app"
codesign -v "$dest/githago.app"
echo "installed $dest/githago.app"

if [ "${1:-}" = "--open" ]; then
  open "$dest/githago.app"
fi
