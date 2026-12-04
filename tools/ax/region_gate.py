import collections
import json
import random
import subprocess
import sys

kelvin, project, windows, seed = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
fixed = json.loads(sys.argv[5]) if len(sys.argv) > 5 else []
server = subprocess.Popen([kelvin, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
sent = [0]


def call(name, args):
    sent[0] += 1
    server.stdin.write(json.dumps({"jsonrpc": "2.0", "id": sent[0], "method": "tools/call", "params": {"name": name, "arguments": args}}) + "\n")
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

call("open", {"path": project, "format": "json"})
x1, y1, x2, y2 = call("summary", {"format": "json"})["board"]["outline_mm"]
full = call("check", {"per_rule": 100000, "format": "json"})
capped = {group["rule"] for group in full["rules"] if group.get("capped")}
listed = [(group["rule"], spot) for group in full["rules"] for spot in group["violations"]]
print(f"full: {full['errors']} errors, {full['warnings']} warnings, {full['took_ms']} ms; capped rules {sorted(capped) or 'none'}")
chance = random.Random(seed)
boxes = list(fixed)
for _ in range(windows):
    w, h = chance.uniform(4, 20), chance.uniform(4, 20)
    left, top = chance.uniform(x1, x2 - w), chance.uniform(y1, y2 - h)
    boxes.append([round(left, 3), round(top, 3), round(left + w, 3), round(top + h, 3)])
missing_total, extras, times = 0, collections.Counter(), []
for box in boxes:
    region = call("check", {"box": box, "per_rule": 100000, "format": "json"})
    times.append(region["took_ms"])
    inside = lambda spot: box[0] <= spot["x"] <= box[2] and box[1] <= spot["y"] <= box[3]
    wanted = collections.Counter((rule, spot["items"]) for rule, spot in listed if rule not in SKIPPED and inside(spot))
    got = collections.Counter((group["rule"], spot["items"]) for group in region["rules"] for spot in group["violations"])
    missing, extra = wanted - got, got - wanted
    missing_total += sum(missing.values())
    for (rule, items), count in missing.items():
        spot = next(spot for r, spot in listed if (r, spot["items"]) == (rule, items))
        print(f"box {box}: MISSING {rule} | {items} | at {spot['x']},{spot['y']} | {spot['detail']}")
    for (rule, items), count in extra.items():
        outside = sum(1 for r, spot in listed if (r, spot["items"]) == (rule, items) and not inside(spot))
        if rule in capped:
            extras["the rule is capped on the whole board"] += count
        elif outside >= count:
            extras["an item meets the box; the whole-board marker is outside it"] += count
        else:
            extras["unexplained"] += count
            spot = next(spot for group in region["rules"] for spot in group["violations"] if (group["rule"], spot["items"]) == (rule, items))
            print(f"box {box}: UNEXPLAINED EXTRA {rule} | {items} | at {spot['x']},{spot['y']} | {spot['detail']}")
times.sort()
print(f"windows {len(boxes)}, missing {missing_total}, extra {sum(extras.values())}: {dict(extras)}; region took_ms median {times[len(times) // 2]}, max {times[-1]}")
server.stdin.close()
server.wait()
