import re
import sys
from collections import defaultdict

RULES = [
    ("pick geometry (PickGeometry caches)", ["PickGeometry"]),
    ("pick map (Picks)", ["tables::picks"]),
    ("footprint owners", ["footprint_owners"]),
    ("pick nets", ["tables::nets"]),
    ("snap index", ["SnapIndex"]),
    ("courtyard session", ["courtyard"]),
    ("scene hit index", ["HitIndex"]),
    ("scene prims, tris, slots", ["Scene>::insert", "Scene>::new_slot", "Scene>::slot", "scene::pool"]),
    ("board painter maps", ["kelvin_render::pcb"]),
    ("board item map (uuid)", ["board_item_map", "each_child_id"]),
    ("connectivity and zone triangulations", ["connectivity"]),
    ("board parse and model", ["parser::", "load_board", "parse_board"]),
    ("schematic and sheets", ["kelvin_engine::sch", "sim::migrate", "kelvin_render::sch", "Sheets"]),
    ("fonts", ["font::", "skrifa"]),
    ("rune and ui", ["rune::", "rune_"]),
    ("wgpu", ["wgpu"]),
    ("kelvin render (other)", ["kelvin_render"]),
    ("kelvin engine (other)", ["kelvin_engine"]),
    ("kelvin app (other)", ["kelvin_app"]),
]


def owner(frames):
    for name, needles in RULES:
        for frame in frames:
            if any(n in frame for n in needles):
                return name, frame
    return "unmapped", frames[0] if frames else "?"


def parse(path):
    data = {"S": [], "P": [], "Q": [], "Z": [], "A": [], "C": [], "T": [], "L": [], "R": {}, "B": []}
    for line in open(path, encoding="utf-8", errors="replace"):
        f = line.rstrip("\n").split("\t")
        if not f or not f[0]:
            continue
        k = f[0]
        if k == "H":
            data["H"] = {f[i]: int(f[i + 1]) for i in range(1, len(f) - 1, 2)}
        elif k == "W":
            data["W"] = {f[i]: int(f[i + 1]) for i in range(1, len(f) - 1, 2)}
        elif k == "F":
            data["F"] = {f[i]: int(f[i + 1]) for i in range(1, len(f) - 1, 2)}
        elif k == "G" and len(f) > 2:
            data["G"] = {f[i]: int(f[i + 1]) for i in range(1, len(f) - 1, 2)}
        elif k == "Y":
            data.setdefault("Y", []).append((int(f[2]), int(f[4])))
        elif k == "R":
            data["R"][f[1]] = (int(f[3]), int(f[5]))
        elif k == "L":
            data["L"].append((int(f[1]), f[2]))
        elif k == "A":
            data["A"].append((f[1], int(f[2])))
        elif k == "C":
            data["C"].append((int(f[1]), int(f[2]), int(f[3])))
        elif k == "T":
            data["T"].append((int(f[1]), int(f[2]), int(f[3])))
        elif k in ("S", "P", "Q", "Z"):
            if f[1] == "total":
                data[k + "total"] = float(f[2])
            else:
                data[k].append((float(f[1]), int(f[2]), f[3].split(";") if len(f) > 3 else []))
    return data


MB = 1024 * 1024


def owners_of(rows, exact_live, top):
    totals = defaultdict(float)
    heads = defaultdict(lambda: defaultdict(float))
    for weight, count, frames in rows:
        name, frame = owner(frames)
        totals[name] += weight
        heads[name][frame] += weight
    estimate = sum(totals.values()) or 1.0
    scale = exact_live / estimate if exact_live else 1.0
    out = sorted(((v * scale, k) for k, v in totals.items()), reverse=True)
    return out, estimate, scale, heads


def show(path, top=14):
    d = parse(path)
    live = d["H"]["live"]
    print(f"heap live {live / MB:,.1f} MB in {d['H']['blocks']:,} blocks (peak {d['H']['peak'] / MB:,.1f} MB); stack sample rate {d['H']['rate']} B")
    if "W" in d:
        print(f"working set {d['W']['working_set'] / MB:,.1f} MB, private usage {d['W']['private'] / MB:,.1f} MB, peak working set {d['W']['peak_working_set'] / MB:,.1f} MB")
    out, estimate, scale, heads = owners_of(d["S"], live, top)
    print(f"\nheap by owner at rest (sampled census: estimate {estimate / MB:,.1f} MB, scaled by {scale:.3f} to the exact live heap)")
    for mb, name in out:
        print(f"  {mb / MB:9.1f} MB  {name}")
        if "-v" in sys.argv and name in heads:
            for frame, w in sorted(heads[name].items(), key=lambda x: -x[1])[:top]:
                print(f"              {w * scale / MB:8.1f}  {frame[:130]}")
    if d["P"]:
        peak_out, pe, ps, _ = owners_of(d["P"], d["P"] and sum(w for w, _, _ in d["P"]) , top)
        print(f"\nheap by owner at the peak snapshot (t={d['F'].get('peak_snapshot_ms', 0)} ms, census estimate {pe / MB:,.1f} MB)")
        for mb, name in peak_out:
            print(f"  {mb / MB:9.1f} MB  {name}")
    print("\nworking set by region type (committed, resident):")
    for kind, (c, r) in d["R"].items():
        print(f"  {kind:8s} committed {c / MB:9.1f} MB  resident {r / MB:9.1f} MB")
    for allocated, committed in d.get("Y", []):
        if committed > MB:
            print(f"process heap: allocated {allocated / MB:,.1f} MB, committed {committed / MB:,.1f} MB (slack {(committed - allocated) / MB:,.1f} MB); the probe's live count is {live / MB:,.1f} MB")
    print("\nlargest modules by resident image pages:")
    for r, name in sorted(d["L"], reverse=True)[:10]:
        print(f"  {r / MB:8.1f} MB  {name}")
    if "G" in d:
        print(f"\nGPU allocator: allocated {d['G']['allocated'] / MB:,.1f} MB, reserved {d['G']['reserved'] / MB:,.1f} MB")
        by = defaultdict(int)
        for name, size in d["A"]:
            by[re.sub(r"[0-9]+", "#", name)] += size
        for name, size in sorted(by.items(), key=lambda x: -x[1])[:14]:
            print(f"  {size / MB:9.1f} MB  {name}")
    print("\nlive blocks by size class (floor of the class):")
    for floor, count, byte in d["C"]:
        print(f"  >= {floor:>12,} B  {count:>10,} blocks  {byte / MB:9.1f} MB")
    pts = d["T"]
    if pts:
        top_pt = max(pts, key=lambda p: p[1])
        print(f"\ntimeline: {len(pts)} points, highest live {top_pt[1] / MB:,.1f} MB at {top_pt[0]} ms; first full frame at {d['F'].get('first_full_frame_ms')} ms")


def grep(path, needles):
    d = parse(path)
    live = d["H"]["live"]
    total = sum(w for w, _, _ in d["S"]) or 1.0
    for needle in needles:
        hit = sum(w for w, _, frames in d["S"] if any(needle in f for f in frames))
        print(f"{hit / total * live / MB:9.1f} MB  stacks containing {needle!r}")


if __name__ == "__main__":
    if "--grep" in sys.argv:
        at = sys.argv.index("--grep")
        grep(sys.argv[1], sys.argv[at + 1:])
    else:
        show(sys.argv[1])
