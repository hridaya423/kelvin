#!/bin/sh
# Times the loop "edit one source file, build, run one focused test" with CPU seconds.
# Usage: [PROBE=body] edit-loop.sh <rounds> <source file> <cargo test arguments...>
# PROBE unset: a new public function is appended to the file (changes the item list of its module).
# PROBE=body: a statement is inserted into the first method of the file (changes one function body).
# Run from the repository root. The file is restored from git at the end.
set -e
rounds=$1; file=$2; shift 2
py=${PYTHON:-python3}
git diff --quiet HEAD -- "$file" || { echo "edit-loop: $file has uncommitted changes, which the restore would discard" >&2; exit 2; }
trap 'git checkout -q -- "$file"' EXIT
"$py" scripts/cpu-time.py --label "loop-warm" -- cargo test "$@"
n=0
while [ "$n" -lt "$rounds" ]; do
    n=$((n + 1))
    if [ "$PROBE" = body ]; then
        "$py" - "$file" "$n" <<'PYEOF'
import re, sys
path, n = sys.argv[1], sys.argv[2]
text = open(path, encoding="utf-8").read()
match = re.search(r"\n    pub fn \w+\([^)]*\)[^{;]*\{\n", text)
text = text[: match.end()] + "        let _dx_probe = %s;\n" % n + text[match.end():]
open(path, "w", encoding="utf-8", newline="\n").write(text)
PYEOF
    else
        printf '\n#[allow(dead_code)]\npub fn dx_probe_%s() -> u32 { %s }\n' "$n" "$n" >> "$file"
    fi
    "$py" scripts/cpu-time.py --label "loop-$n" -- cargo test "$@"
done
