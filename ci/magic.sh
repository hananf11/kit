#!/usr/bin/env bash
# No magic numbers: a size, radius, timing or spacing written as a bare number in a part is a
# value nobody can find or change. Such numbers must come from Theme or from a named property.
# Existing ones are listed in ci/magic.baseline and may only go down; a new one fails.
set -euo pipefail
cd "$(dirname "$0")/.."

# Keys that carry a design value, and a bare number after them. 0, 1 and 2 are exempt (no
# size is that small on purpose, and they are counted, indexes and offsets).
pattern='\b(width|height|radius|spacing|interval|pixelSize|margins\.\w+|anchors\.\w+Margin)\s*:\s*(?!Theme\.)(?!0\b)(?!1\b)(?!2\b)\d+(\.\d+)?\s*$'

# grep rather than rg, which CI's machines do not have.
found=$(grep -rnP --include='*.qml' "$pattern" parts || true)
# Only the file and the text, not the line number, so the baseline survives moving code.
current=$(sed -E 's/^([^:]+):[0-9]+:/\1: /' <<<"$found" || true)

if [ "${1:-}" = --update ]; then
  printf '%s\n' "$current" >ci/magic.baseline
  echo "magic: baseline written ($(grep -c . ci/magic.baseline || true) entries)"
  exit 0
fi

baseline=$(cat ci/magic.baseline 2>/dev/null || true)
new=$(comm -13 <(sort <<<"$baseline") <(sort <<<"$current") | grep -v '^$' || true)
if [ -n "$new" ]; then
  echo "magic: a bare number is used for a size or timing; take it from Theme or name it:" >&2
  echo "$new" >&2
  exit 1
fi
