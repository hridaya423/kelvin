import argparse
import collections
import pathlib
import shutil
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import degenerate
import limits
import malformed
from registry import CASES


def main():
    parser = argparse.ArgumentParser(description="Writes the cases that no real project shows: one folder per case, <out>/<category>/<case>.")
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--filter", default="")
    args = parser.parse_args()
    out = args.out.resolve()
    marker = out / ".weird-corpus"
    if out.exists() and any(out.iterdir()) and not marker.exists():
        parser.error(f"{out} is not empty and was not written by this script")
    out.mkdir(parents=True, exist_ok=True)
    marker.write_text(f"seed {args.seed}\n")
    counts = collections.Counter()
    for (category, name), writer in sorted(CASES.items()):
        if args.filter not in f"{category}/{name}":
            continue
        folder = out / category / name
        if folder.exists():
            shutil.rmtree(folder)
        folder.mkdir(parents=True)
        writer(folder, args.seed)
        counts[category] += 1
    for category, count in sorted(counts.items()):
        print(f"{category:12} {count}")
    print(f"{'total':12} {sum(counts.values())} cases in {out}")


if __name__ == "__main__":
    main()
