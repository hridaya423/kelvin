import atexit
import collections
import json
import math
import os
import random
import shutil
import subprocess
import sys
import tempfile

usage = """region_gate.py KELVIN PROJECT '{"windows": 40, "seed": 7}' | '{"around": 0.3, "max": 300}' | '{"edits": 40, "seed": 7}' [FIXED_BOXES]
Edit kinds: part, track and via moves, track deletes, undo, redo and undo chains, zone refills, execute previews, rule edits, added vias and
tracks, vias and parts by large holes, flips, rotations, pad numbers, track nets and layers, zone priority, moves and names, references,
duplicates and part deletes. The edits mode sets KELVIN_SCENE_AUDIT: each scene built from a base is also built in full with empty run caches and compared, so a
check takes about as long as a full check plus the updated scene; its timings say nothing about the speed of the updated path."""
if len(sys.argv) < 4:
    raise SystemExit(usage)
kelvin, project, mode = sys.argv[1], sys.argv[2], json.loads(sys.argv[3])
fixed = json.loads(sys.argv[4]) if len(sys.argv) > 4 else []
audit = os.path.join(tempfile.mkdtemp(prefix="kelvin-scene-audit-"), "audit.jsonl")
atexit.register(shutil.rmtree, os.path.dirname(audit), True)
env = dict(os.environ, KELVIN_SCENE_AUDIT=audit) if "edits" in mode else None
server = subprocess.Popen([kelvin, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1, env=env)
sent = [0]
BAND = 1.0


def found(args):
    key, rows, total = {"pad": "pads", "part": "parts", "track": "tracks", "via": "vias", "zone": "zones", "net": "nets"}[args["kind"]], [], 1
    while len(rows) < total:
        code = f"const all = kelvin.find({json.dumps(args)}).{key} || []; return {{total: all.length, rows: all.slice({len(rows)}, {len(rows) + 20})}}"
        reply = call("execute", {"code": code})
        if "hint" in reply and "cut" in reply["hint"]:
            raise SystemExit(f"find {args}: a page of 20 rows was cut")
        total = reply["result"]["total"]
        rows += reply["result"]["rows"]
    return {key: rows}


def call(name, args):
    if name == "find":
        return found(args)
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


def answer(name, args):
    if name == "find":
        return found(args)
    sent[0] += 1
    server.stdin.write(json.dumps({"jsonrpc": "2.0", "id": sent[0], "method": "tools/call", "params": {"name": name, "arguments": {**args, "format": "json"}}}) + "\n")
    server.stdin.flush()
    result = json.loads(server.stdout.readline())["result"]
    return None if result.get("isError") else json.loads("".join(block["text"] for block in result["content"] if block["type"] == "text"))


def attempt(name, args):
    return answer(name, args) is not None


def audited_since(seen):
    if not os.path.exists(audit):
        return []
    with open(audit) as lines:
        return [json.loads(line) for line in lines.readlines()[seen:] if line.endswith("\n")]


def edit_gate(steps, seed):
    chance = random.Random(seed)
    whole = [x1 - 5, y1 - 5, x2 + 5, y2 + 5]
    ids = lambda kind: [row["id"] for row in call("find", {"kind": kind, "fields": ["id"], "limit": 100000}).get(kind + "s", [])]
    tracks, vias = ids("track"), ids("via")
    pads = call("find", {"kind": "pad", "fields": ["pad", "x", "y", "type", "id"], "limit": 100000}).get("pads", [])
    pad_counts = collections.defaultdict(set)
    for row in call("find", {"kind": "part", "fields": ["ref", "pads"], "limit": 100000}).get("parts", []):
        pad_counts[row["ref"]].add(row["pads"])
    single = lambda ref: pad_counts.get(ref) == {1}
    candidates = [row for row in pads if row["type"] == "npth" or (row["type"] == "pth" and single(row["pad"].split(".")[0]))]
    holes = [(row["pad"], row["x"], row["y"], drill / 2) for row in candidates for drill in [(answer("summary", {"of": "id:" + row["id"] if row.get("id") else row["pad"]}) or {}).get("drill_mm") or 0] if drill >= 1.5]
    nets = [row["net"] for row in call("find", {"kind": "net", "fields": ["net"], "limit": 100000}).get("nets", []) if row.get("net")]
    kinds = ["part", "part", "track", "via", "delete", "undo", "redo", "refill", "preview", "rule", "undo chain", "add"] + (["via by a hole", "part onto a hole"] if holes else [])
    kinds += ["flip", "rotate", "pad number", "track net", "track layer", "zone priority", "zone move", "zone name", "reference", "duplicate", "delete part"]
    nm = lambda low, high: int(chance.uniform(low, high) * 1e6)
    rule_edits = [
        lambda: {"command": "constraints.set", "args": {"min_clearance": f"{round(chance.uniform(0.05, 0.3), 3)}mm"}},
        lambda: {"command": "net_classes.merge", "args": {"classes": [{"name": "Default", "clearance": nm(0.1, 0.3)}]}},
        lambda: {"command": "custom_rules.set", "args": {"text": f"(version 1)\n(rule gate_clearance\n  (constraint clearance (min {chance.uniform(0.1, 0.4):.3f}mm))\n  (condition \"A.Type == 'Via'\"))\n"}},
    ]
    print(f"tracks {len(tracks)}, vias {len(vias)}, holes of 1.5 mm or more {len(holes)}")
    call("check", {"box": whole, "per_rule": 1})
    seen, tally, differing = len(audited_since(0)), collections.Counter(), 0
    for step in range(steps):
        kind = chance.choice(kinds)
        parts = call("find", {"kind": "part", "fields": ["ref", "x", "y", "id"], "limit": 100000})["parts"]
        part_id = lambda part: "id:" + part["id"]
        zones = ids("zone") if kind.startswith("zone ") else []
        setting = lambda target, prop, value: [{"command": "item.set", "args": {"id": target, "property": prop, "value": value}}]
        move = lambda target, reach, at=None: {"command": "item.move", "args": {"ids": [target], "dx": f"{round(at[0] if at else chance.uniform(-reach, reach), 3)}mm", "dy": f"{round(at[1] if at else chance.uniform(-reach, reach), 3)}mm"}}
        if kind == "part" and parts:
            calls = [move(part_id(chance.choice(parts)), 2)]
        elif kind == "track" and tracks:
            calls = [move("id:" + chance.choice(tracks), 0.5)]
        elif kind == "via" and vias:
            calls = [move("id:" + chance.choice(vias), 1)]
        elif kind == "delete" and tracks:
            calls = [{"command": "item.delete", "args": {"ids": ["id:" + tracks.pop(chance.randrange(len(tracks)))]}}]
        elif kind == "via by a hole":
            pad, x, y, radius = chance.choice(holes)
            reach, angle = radius + 0.15 + chance.uniform(0, 0.3), chance.uniform(0, 2 * math.pi)
            calls = [{"command": "board.add_via", "args": {"at": [f"{round(x + reach * math.cos(angle), 3)}mm", f"{round(y + reach * math.sin(angle), 3)}mm"], "allow_drc_violations": True, "diameter": "0.6mm", "drill": "0.3mm"}}]
        elif kind == "part onto a hole":
            pad, x, y, radius = chance.choice(holes)
            others = [part for part in parts if part["ref"] != pad.split(".")[0]]
            if others:
                part = chance.choice(others)
                reach, angle = radius + chance.uniform(0.5, 4), chance.uniform(0, 2 * math.pi)
                calls = [move(part_id(part), 0, (x + reach * math.cos(angle) - part["x"], y + reach * math.sin(angle) - part["y"]))]
            else:
                calls = None
        elif kind == "refill" and (parts or tracks):
            calls = [move(part_id(chance.choice(parts)) if parts else "id:" + chance.choice(tracks), 1), {"command": "zone.fill_dirty", "args": {}}]
        elif kind == "rule":
            calls = [chance.choice(rule_edits)()]
        elif kind == "flip" and parts:
            calls = [{"command": "board_item.flip", "args": {"ids": [part_id(chance.choice(parts))], "direction": chance.choice(["left_right", "top_bottom"])}}]
        elif kind == "rotate" and parts:
            calls = [{"command": "board_item.rotate", "args": {"ids": [part_id(chance.choice(parts))], "angle": chance.choice([90.0, 180.0, 45.0])}}]
        elif kind == "pad number" and parts:
            ref = chance.choice(parts)["ref"]
            numbered = [row for row in (answer("find", {"kind": "pad", "ref": ref, "fields": ["pad", "id"], "limit": 100000}) or {}).get("pads", []) if row.get("id")] if ref else []
            pair = chance.sample(numbered, 2) if len(numbered) >= 2 else None
            calls = setting("id:" + pair[0]["id"], "Pad Number", pair[1]["pad"].split(".")[-1]) if pair else None
        elif kind == "track net" and tracks and nets:
            calls = setting("id:" + chance.choice(tracks), "Net", chance.choice(nets))
        elif kind == "track layer" and tracks:
            calls = setting("id:" + chance.choice(tracks), "Layer", chance.choice(["F.Cu", "B.Cu"]))
        elif kind == "zone priority" and zones:
            calls = setting("id:" + chance.choice(zones), "Priority", chance.randrange(6))
        elif kind == "zone move" and zones:
            calls = [move("id:" + chance.choice(zones), 1)] + ([{"command": "zone.fill_dirty", "args": {}}] if chance.random() < 0.5 else [])
        elif kind == "zone name" and zones:
            calls = setting("id:" + chance.choice(zones), "Name", f"gate{step}")
        elif kind == "reference" and parts:
            part = chance.choice(parts)
            calls = setting(part_id(part), "Reference", part["ref"] + "X")
        elif kind == "duplicate" and parts:
            calls = [{"command": "board_item.duplicate", "args": {"ids": [part_id(chance.choice(parts))]}}]
        elif kind == "delete part" and parts:
            calls = [{"command": "item.delete", "args": {"ids": [part_id(chance.choice(parts))]}}]
        elif kind == "add":
            x, y = round(chance.uniform(x1, x2), 3), round(chance.uniform(y1, y2), 3)
            if chance.random() < 0.5:
                calls = [{"command": "board.add_via", "args": {"at": [f"{x}mm", f"{y}mm"], "allow_drc_violations": True, "diameter": "0.6mm", "drill": "0.3mm"}}]
            else:
                end = [round(x + chance.uniform(-3, 3), 3), round(y + chance.uniform(-3, 3), 3)]
                calls = [{"command": "board.add_track", "args": {"layer": chance.choice(["F.Cu", "B.Cu"]), "start": [f"{x}mm", f"{y}mm"], "end": [f"{value}mm" for value in end]}}]
        else:
            calls = None
        if kind in ("undo", "redo"):
            done = attempt("undo", {"redo": True} if kind == "redo" else {})
        elif kind == "undo chain":
            back = sum(attempt("undo", {}) for _ in range(chance.randint(2, 4)))
            forward = sum(attempt("undo", {"redo": True}) for _ in range(chance.randint(0, back)))
            done = back + forward > 0
        elif kind == "preview" and parts:
            part, dx, dy = chance.choice(parts), round(chance.uniform(-1, 1), 3), round(chance.uniform(-1, 1), 3)
            code = f"kelvin.apply('item.move', {{ids: ['{part['id']}'], dx: mm({dx}), dy: mm({dy})}});\nreturn kelvin.drc.local({{near: [{round(part['x'] + dx, 4)}, {round(part['y'] + dy, 4)}], radius: 3}}).took_ms"
            done = attempt("execute", {"code": code, "preview": True})
        elif calls:
            done = attempt("edit", {"calls": calls})
        else:
            done = False
        if not done:
            print(f"step {step} {kind}: refused or nothing to do")
            continue
        region = call("check", {"box": whole, "per_rule": 1})
        scenes = audited_since(seen)
        seen += len(scenes)
        for line in scenes:
            tally[line["path"]] += 1
            if line["only_updated"] or line["only_full"]:
                differing += 1
                print(f"step {step} {kind}: rev {line['revision']} {line['path']} DIFFERS from a full scene")
                for marker in line["only_updated"][:5]:
                    print(f"   only updated: {marker}")
                for marker in line["only_full"][:5]:
                    print(f"   only full:    {marker}")
        state = ", ".join(f"rev {line['revision']} {line['path']} {line['markers']} markers" for line in scenes) or "no scene built from a base"
        print(f"step {step} {kind}: rev {region['revision']}: {state}")
    print(f"edits {steps}, scenes from a base {sum(tally.values())} ({', '.join(f'{path} {count}' for path, count in sorted(tally.items()))}), differing from a full scene {differing}")


call("open", {"path": project})
x1, y1, x2, y2 = call("summary", {})["board"].get("outline_mm") or [0, 0, 100, 100]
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
