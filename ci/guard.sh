#!/usr/bin/env bash
# Rules that lints cannot express: no silenced checks and no oversized files.
set -euo pipefail
cd "$(dirname "$0")/.."
failed=0
if grep -rnE '#!?\[(allow|expect|ignore)' src tests compositor/src; then
  echo "guard: silencing a lint or test needs the owner's approval" >&2
  failed=1
fi
while IFS= read -r file; do
  lines=$(wc -l <"$file")
  if [ "$lines" -gt 500 ]; then
    echo "guard: $file has $lines lines (limit 500)" >&2
    failed=1
  fi
done < <(git ls-files 'src/*.rs' 'compositor/src/*.rs' 'tests/*.rs' 'tests/*.py' '*.qml' '*.sh' 'scripts/*')
ci/magic.sh || failed=1
python3 ci/magic-rust.py || failed=1
exit "$failed"
