#!/usr/bin/env python3
"""No magic numbers in Rust: a bare number outside a const or static item, or a test, is a value
nobody can find or change. Existing ones are listed in ci/magic-rust.baseline and may only go
down. 0, 1 and 2 are exempt, as are counts and indexes. Run with --update to rewrite the baseline
after removing entries you have fixed."""

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BASELINE = ROOT / "ci/magic-rust.baseline"
NUMBER = re.compile(r"(?<![\w.])(\d[\d_]*(?:\.\d+)?)(?:[ui](?:8|16|32|64|128|size)|f32|f64)?(?![\w.])")
CONST = re.compile(r"\s*(pub(\([\w ]+\))?\s+)?(const|static)\s")
EXEMPT = {0.0, 1.0, 2.0}


def violations(path):
    found = []
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if line.lstrip().startswith("#[cfg(test)]"):
            break  # the tests at the end of a file may use any number they like
        code = re.sub(r"//.*", "", line)
        code = re.sub(r'"(?:\\.|[^"\\])*"', '""', code)
        if CONST.match(code):
            continue
        if any(float(m.group(1).replace("_", "")) not in EXEMPT for m in NUMBER.finditer(code)):
            found.append(f"{path.relative_to(ROOT)}: {line.strip()}")
    return found


def current():
    files = subprocess.run(
        ["git", "ls-files", "src/*.rs", "compositor/src/*.rs"],
        cwd=ROOT, capture_output=True, text=True, check=True,
    ).stdout.split()
    lines = []
    for name in files:
        lines.extend(violations(ROOT / name))
    return sorted(lines)


def main():
    now = current()
    if "--update" in sys.argv:
        BASELINE.write_text("".join(f"{x}\n" for x in now), encoding="utf-8")
        print(f"magic-rust: baseline written ({len(now)} entries)")
        return 0
    old = BASELINE.read_text(encoding="utf-8").splitlines() if BASELINE.exists() else []
    added = sorted(set(now) - set(old))
    # Counts matter, so a second copy of an existing line is still new.
    extra = []
    for line in now:
        if line in old:
            old.remove(line)
        else:
            extra.append(line)
    if extra:
        print("magic-rust: a bare number is used as a value; name it as a const:", file=sys.stderr)
        print("\n".join(extra), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
