import collections
import json
import math
import os
import random
import subprocess
import sys
import tempfile

usage = "region_gate.py KELVIN PROJECT '{\"windows\": 40, \"seed\": 7}' | '{\"around\": 0.3, \"max\": 300}' | '{\"edits\": 40, \"seed\": 7}' [FIXED_BOXES]"
if len(sys.argv) < 4:
    raise SystemExit(usage)
kelvin, project, mode = sys.argv[1], sys.argv[2], json.loads(sys.argv[3])
fixed = json.loads(sys.argv[4]) if len(sys.argv) > 4 else []
audit = os.path.join(tempfile.mkdtemp(prefix="kelvin-scene-audit-"), "audit.jsonl")
env = dict(os.environ, KELVIN_SCENE_AUDIT=audit) if "edits" in mode else None
server = subprocess.Popen([kelvin, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1, env=env)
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


def attempt(name, args):
    sent[0] += 1
    server.stdin.write(json.dumps({"jsonrpc": "2.0", "id": sent[0], "method": "tools/call", "params": {"name": name, "arguments": {**args, "format": "json"}}}) + "\n")
    server.stdin.flush()
    result = json.loads(server.stdout.readline())["result"]
    return not result.get("isError")


def audited_since(seen):
    if not os.path.exists(audit):
        return []
    with open(audit) as lines:
        return [json.loads(line) for line in lines.readlines()[seen:]]


def edit_gate(steps, seed):
    chance = random.Random(seed)
    whole = [x1 - 5, y1 - 5, x2 + 5, y2 + 5]
    ids = lambda kind: [row["id"] for row in call("find", {"kind": kind, "fields": ["id"], "limit": 100000}).get(kind + "s", [])]
    tracks, vias = ids("track"), ids("via")
    pads = call("find", {"kind": "pad", "fields": ["pad", "x", "y", "type"], "limit": 100000}).get("pads", [])
    pads_of = collections.Counter(row["pad"].split(".")[0] for row in pads)
    candidates = [row for row in pads if row["type"] == "npth" or (row["type"] == "pth" and pads_of[row["pad"].split(".")[0]] == 1)]
    holes = [(row["pad"], row["x"], row["y"], drill / 2) for row in candidates for drill in [call("summary", {"of": row["pad"]}).get("drill_mm") or 0] if drill >= 1.5]
    kinds = ["part", "part", "track", "via", "delete", "undo", "redo"] + (["via by a hole", "part onto a hole"] if holes else [])
    print(f"tracks {len(tracks)}, vias {len(vias)}, holes of 1.5 mm or more {len(holes)}")
    call("check", {"box": whole, "per_rule": 1})
    seen, tally, differing = len(audited_since(0)), collections.Counter(), 0
    for step in range(steps):
        kind = chance.choice(kinds)
        parts = call("find", {"kind": "part", "fields": ["ref", "x", "y"], "limit": 100000})["parts"]
        move = lambda target, reach, at=None: {"command": "item.move", "args": {"ids": [target], "dx": round(at[0] if at else chance.uniform(-reach, reach), 3), "dy": round(at[1] if at else chance.uniform(-reach, reach), 3)}}
        if kind == "part" and parts:
            calls = [move(chance.choice(parts)["ref"], 2)]
        elif kind == "track" and tracks:
            calls = [move("id:" + chance.choice(tracks), 0.5)]
        elif kind == "via" and vias:
            calls = [move("id:" + chance.choice(vias), 1)]
        elif kind == "delete" and tracks:
            calls = [{"command": "item.delete", "args": {"ids": ["id:" + tracks.pop(chance.randrange(len(tracks)))]}}]
        elif kind == "via by a hole":
            pad, x, y, radius = chance.choice(holes)
            reach, angle = radius + 0.15 + chance.uniform(0, 0.3), chance.uniform(0, 2 * math.pi)
            calls = [{"command": "board.add_via", "args": {"at": [round(x + reach * math.cos(angle), 3), round(y + reach * math.sin(angle), 3)], "allow_drc_violations": True, "diameter": 0.6, "drill": 0.3}}]
        elif kind == "part onto a hole":
            pad, x, y, radius = chance.choice(holes)
            part = chance.choice([part for part in parts if part["ref"] != pad.split(".")[0]])
            reach, angle = radius + chance.uniform(0.5, 4), chance.uniform(0, 2 * math.pi)
            calls = [move(part["ref"], 0, (x + reach * math.cos(angle) - part["x"], y + reach * math.sin(angle) - part["y"]))]
        else:
            calls = None
        if kind in ("undo", "redo"):
            done = attempt("undo", {"redo": True} if kind == "redo" else {})
        elif calls:
            done = attempt("edit", {"calls": calls})
        else:
            done = False
        if not done:
            print(f"step {step} {kind}: refused or nothing to do")
            continue
        region = call("check", {"box": whole, "per_rule": 1})
        scenes = [line for line in audited_since(seen) if line["revision"] == region["revision"]]
        seen += len(audited_since(seen))
        for line in scenes:
            tally[line["path"]] += 1
            if line["only_updated"] or line["only_full"]:
                differing += 1
                print(f"step {step} {kind}: rev {line['revision']} {line['path']} DIFFERS from a full scene")
                for marker in line["only_updated"][:5]:
                    print(f"   only updated: {marker}")
                for marker in line["only_full"][:5]:
                    print(f"   only full:    {marker}")
        state = ", ".join(f"{line['path']} {line['markers']} markers" for line in scenes) or "no scene built from a base"
        print(f"step {step} {kind}: rev {region['revision']}: {state}")
    print(f"edits {steps}, scenes from a base {sum(tally.values())} ({', '.join(f'{path} {count}' for path, count in sorted(tally.items()))}), differing from a full scene {differing}")


call("open", {"path": project})
x1, y1, x2, y2 = call("summary", {})["board"]["outline_mm"]
if "edits" in mode:
    edit_gate(mode["edits"], mode["seed"])
    server.stdin.close()
    server.wait()
    raise SystemExit(0)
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
