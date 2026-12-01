#!/usr/bin/env bash
# Runs every `everystate` line in specs/README.md from specs/ and checks its exit
# status against the one its comment expects: "must exit 13" in the comment names
# it; a line whose comment says no "must exit N" must pass (0), whatever other
# exit it mentions in passing ("the code before exits 12, now ...").
#
#   scripts/specs.sh            # every line
#   scripts/specs.sh Watcher    # only the lines that mention "Watcher"
#
# Prints one line per model run, then the mismatches; exits 1 if there is any.
set -u

root="$(cd "$(dirname "$0")/.." && pwd)"
readme="$root/specs/README.md"
filter="${1:-}"

if ! command -v everystate >/dev/null 2>&1; then
    echo "everystate not found (brew install mattzcarey/tap/everystate)" >&2
    exit 2
fi

cd "$root/specs" || exit 2

total=0
mismatches=()
failed=0
while IFS= read -r line; do
    # Lines are `everystate ...  # comment`; the first one starts `cd specs && `.
    line="${line#cd specs && }"
    case "$line" in
        everystate\ *) ;;
        *) continue ;;
    esac
    if [[ -n "$filter" && "$line" != *"$filter"* ]]; then
        continue
    fi
    cmd="${line%%#*}"
    comment=""
    if [[ "$line" == *"#"* ]]; then
        comment="${line#*#}"
    fi
    expected=0
    if [[ "$comment" =~ must\ exit\ ([0-9]+) ]]; then
        expected="${BASH_REMATCH[1]}"
    fi
    # Split on whitespace only: the README lines hold no quoting or shell syntax.
    read -r -a argv <<< "$cmd"
    "${argv[@]}" </dev/null >/dev/null 2>&1
    actual=$?
    total=$((total + 1))
    if [[ "$actual" == "$expected" ]]; then
        printf 'ok    %3s  %s\n' "$actual" "${cmd%"${cmd##*[![:space:]]}"}"
    else
        printf 'FAIL  %3s  %s (expected %s)\n' "$actual" "${cmd%"${cmd##*[![:space:]]}"}" "$expected"
        failed=$((failed + 1))
        mismatches+=("exit $actual, expected $expected: ${cmd%"${cmd##*[![:space:]]}"}")
    fi
done < "$readme"

echo
if [[ "$total" -eq 0 ]]; then
    echo "no everystate lines matched" >&2
    exit 2
fi
if [[ "$failed" -gt 0 ]]; then
    echo "$failed of $total runs did not exit as their comment expects:"
    printf '  %s\n' "${mismatches[@]}"
    exit 1
fi
echo "all $total runs exited as expected"
