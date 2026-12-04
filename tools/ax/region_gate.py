import collections
import json
import random
import subprocess
import sys

usage = "region_gate.py KELVIN PROJECT '{\"windows\": 40, \"seed\": 7}' | '{\"around\": 0.3, \"max\": 300}' [FIXED_BOXES]"
if len(sys.argv) < 4:
    raise SystemExit(usage)
kelvin, project, mode = sys.argv[1], sys.argv[2], json.loads(sys.argv[3])
fixed = json.loads(sys.argv[4]) if len(sys.argv) > 4 else []
server = subprocess.Popen([kelvin, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
sent = [0]
BAND = 1.0


def call(name, args):
    sent[0] += 1
    server.stdin.write(json.dumps({"jsonrpc": "2.0", "id": sent[0], "method": "tools/call", "params": {"name": name, "arguments": {**args, "format": "json"}}}) + "\n")
    server.stdin.flush()
    result = json.loads(server.stdout.readline())["result"]
    text = "".join(block["text"] for block in result["content"] if block["type"] == "text")
    if result.get("isError"):
        raise SystemExit(f"{name} {args}: {text}")
    return json.loads(text)


SKIPPED = {
    "unconnected_items", "isolated_copper", "creepage", "missing_footprint", "duplicate_footprints", "extra_footprint", "net_conflict", "schematic_parity", "footprint_filters",
    "footprint_symbol_field_mismatch", "lib_footprint_issues", "lib_footprint_mismatch", "length_out_of_range", "skew_out_of_range", "too_many_vias",
    "diff_pair_gap_out_of_range", "diff_pair_uncoupled_length_too_long", "copper_sliver",
}


def crossing(box):
    names = set()
    asks = {"part": ("parts", ["ref"]), "pad": ("pads", ["pad"]), "track": ("tracks", ["net", "layer"]), "via": ("vias", ["net"]), "zone": ("zones", ["net", "name"])}
    for kind, (key, fields) in asks.items():
        for row in call("find", {"kind": kind, "box": box, "limit": 100000, "fields": fields}).get(key, []):
            names.add({"part": lambda: row["ref"], "pad": lambda: row["pad"], "track": lambda: f"track {row['net']} {row['layer']}", "via": lambda: f"via {row['net']}", "zone": lambda: f"zone {row.get('name') or row['net']}"}[kind]())
    return names


def crosses(part, names):
    return part in names or (part.startswith("zone ") and any(part.startswith(name + " ") for name in names if name.startswith("zone ")))


call("open", {"path": project})
x1, y1, x2, y2 = call("summary", {})["board"]["outline_mm"]
full = call("check", {"per_rule": 100000})
capped = {group["rule"] for group in full["rules"] if group.get("capped")}
listed = [(group["rule"], spot) for group in full["rules"] for spot in group["violations"]]
print(f"full: {full['errors']} errors, {full['warnings']} warnings, {full['took_ms']} ms; capped rules {sorted(capped) or 'none'}")
boxes = list(fixed)
if "around" in mode:
    reach, seen = mode["around"], set()
    for rule, spot in listed:
        at = (round(spot["x"], 1), round(spot["y"], 1))
        if rule in SKIPPED or at in seen:
            continue
        seen.add(at)
        boxes.append([round(spot["x"] - reach, 4), round(spot["y"] - reach, 4), round(spot["x"] + reach, 4), round(spot["y"] + reach, 4)])
    boxes = boxes[: mode.get("max", len(boxes))]
else:
    chance = random.Random(mode["seed"])
    for _ in range(mode["windows"]):
        w, h = chance.uniform(4, min(20, x2 - x1)), chance.uniform(4, min(20, y2 - y1))
        left, top = chance.uniform(x1, x2 - w), chance.uniform(y1, y2 - h)
        boxes.append([round(left, 3), round(top, 3), round(left + w, 3), round(top + h, 3)])
tracks_named = collections.Counter(part for rule, spot in listed for part in spot["items"].split(", ") if part.startswith("track "))
missing_total, extras, times = 0, collections.Counter(), []
for box in boxes:
    region = call("check", {"box": box, "per_rule": 100000})
    times.append(region["took_ms"])
    inside = lambda spot, grow=0.0: box[0] - grow <= spot["x"] <= box[2] + grow and box[1] - grow <= spot["y"] <= box[3] + grow
    wanted = collections.Counter((rule, spot["items"]) for rule, spot in listed if rule not in SKIPPED and inside(spot))
    got_spots = [(group["rule"], spot) for group in region["rules"] for spot in group["violations"]]
    got = collections.Counter((rule, spot["items"]) for rule, spot in got_spots)
    missing, extra = wanted - got, got - wanted
    missing_total += sum(missing.values())
    for (rule, items), count in missing.items():
        spot = next(spot for r, spot in listed if (r, spot["items"]) == (rule, items) and inside(spot))
        print(f"box {box}: MISSING {rule} | {items} | at {spot['x']},{spot['y']} | {spot['detail']}")
    crossed = None
    for (rule, items), count in extra.items():
        spots = [spot for r, spot in got_spots if (r, spot["items"]) == (rule, items)]
        for spot in sorted(spots, key=lambda spot: not inside(spot))[:count]:
            parts = items.split(", ")
            if rule in capped:
                extras["capped on the whole board"] += 1
            elif not inside(spot, BAND):
                extras["UNEXPLAINED: beyond the 1 mm band"] += 1
                print(f"box {box}: BEYOND THE BAND {rule} | {items} | at {spot['x']},{spot['y']} | {spot['detail']}")
            elif not inside(spot):
                crossed = crossing(box) if crossed is None else crossed
                if any(crosses(part, crossed) for part in parts):
                    extras["in the band; an item crosses the box (found)"] += 1
                elif not all(part.startswith(("track ", "via ", "zone ")) or " " not in part for part in parts):
                    extras["in the band; a drawing or field item, which find cannot list"] += 1
                else:
                    extras["UNEXPLAINED: in the band, no item crosses"] += 1
                    print(f"box {box}: BAND, NO CROSSING {rule} | {items} | at {spot['x']},{spot['y']} | {spot['detail']}")
            elif any(r == rule and s["items"] == items for r, s in listed):
                extras["inside; the whole board marks the same items elsewhere"] += 1
            elif any(tracks_named[part] for part in parts if part.startswith("track ")):
                extras["inside; a further error of a track (the whole board lists its first)"] += 1
            else:
                extras["UNEXPLAINED: inside"] += 1
                print(f"box {box}: UNEXPLAINED {rule} | {items} | at {spot['x']},{spot['y']} | {spot['detail']}")
times.sort()
unexplained = sum(count for label, count in extras.items() if label.startswith("UNEXPLAINED"))
print(f"boxes {len(boxes)}, missing {missing_total}, extra {sum(extras.values())} ({unexplained} unexplained)")
for label, count in sorted(extras.items()):
    print(f"  {count:6d}  {label}")
if times:
    print(f"region took_ms median {times[len(times) // 2]}, max {times[-1]}")
server.stdin.close()
server.wait()
