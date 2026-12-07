import sys
from collections import defaultdict

sys.path.insert(0, __file__.rsplit("/", 1)[0])
import ledger

MB = ledger.MB


def site(frames):
    own = [f for f in frames if "kelvin" in f and "kprobe" not in f and "bigalloc" not in f]
    return " <- ".join(f[:70] for f in own[:3]) if own else (frames[0][:70] if frames else "?")


def show(path, top=25):
    d = ledger.parse(path)
    total, live = defaultdict(float), defaultdict(float)
    for w, _, frames in d["Z"]:
        total[site(frames)] += w
    for w, _, frames in d["Q"]:
        live[site(frames)] += w
    grand_total, grand_live = sum(total.values()), sum(live.values())
    print(f"blocks under 16 KiB: allocated over the run {grand_total / MB:,.0f} MB, alive at the report {grand_live / MB:,.1f} MB")
    rows = sorted(total, key=lambda k: -(total[k] - live.get(k, 0)))
    print("\nsites that allocate and free (allocated - alive), MB:")
    for k in rows[:top]:
        print(f"{total[k] / MB:9.1f} {live.get(k, 0) / MB:8.1f}  {k}")
    print("\nsites that stay (alive), MB:")
    for k in sorted(live, key=lambda k: -live[k])[:top]:
        print(f"{total.get(k, 0) / MB:9.1f} {live[k] / MB:8.1f}  {k}")


if __name__ == "__main__":
    show(sys.argv[1])
