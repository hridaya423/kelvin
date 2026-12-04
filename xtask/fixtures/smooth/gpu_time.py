import subprocess
import sys
import xml.etree.ElementTree as ET
from collections import defaultdict

trace, process = sys.argv[1], sys.argv[2]
skip_frames = int(sys.argv[3]) if len(sys.argv) > 3 else 0
xml = subprocess.run(["xcrun", "xctrace", "export", "--input", trace, "--xpath", '/trace-toc/run[@number="1"]/data/table[@schema="metal-gpu-intervals"]'], capture_output=True, text=True).stdout
root = ET.fromstring(xml)
cols = [c.findtext("mnemonic") for c in root.iter("col")]
ids = {el.attrib["id"]: el for el in root.iter() if "id" in el.attrib}


def value(el):
    return ids[el.attrib["ref"]] if el is not None and "ref" in el.attrib else el


spans = defaultdict(list)
label = {}
rows = []
for row in root.iter("row"):
    cells = dict(zip(cols, [value(c) for c in row]))
    proc = cells.get("process")
    if proc is None or process not in (proc.attrib.get("fmt") or ""):
        continue
    start = int(cells["start"].text)
    cb = cells["cmdbuffer-id"].text
    spans[cb].append((start, start + int(cells["duration"].text)))
    rows.append((start, int(cells["duration"].text), cells["event-label"].attrib.get("fmt") or ""))
    label[cb] = (cells["event-label"].attrib.get("fmt") or "").split(":")[0]
order = sorted(spans, key=lambda cb: min(a for a, _ in spans[cb]))
frames, group = [], []
for cb in order:
    group.extend(spans[cb])
    if label[cb] == "frame":
        group.sort()
        busy, end = 0, None
        for a, b in group:
            if end is None or a > end:
                busy += b - a
                end = b
            elif b > end:
                busy += b - end
                end = b
        frames.append((group[0][0], busy / 1e6))
        group = []
chosen = [busy for _, busy in frames[skip_frames:]]


def pct(v, p):
    v = sorted(v)
    return v[round((len(v) - 1) * p)] if v else float("nan")


print(f"{len(frames)} frames, {len(chosen)} measured (first {skip_frames} skipped): GPU busy per frame p50 {pct(chosen, .5):.2f} p95 {pct(chosen, .95):.2f} max {max(chosen, default=0):.2f} ms; over 8.33 ms: {sum(c > 8.33 for c in chosen)}")

since = frames[skip_frames][0] if len(frames) > skip_frames else 0
by_label = defaultdict(lambda: [0, 0])
for start, duration, name in rows:
    if start >= since:
        name = name.split(" (")[0]
        by_label[name][0] += duration
        by_label[name][1] += 1
for name, (total, n) in sorted(by_label.items(), key=lambda kv: -kv[1][0])[:12]:
    print(f"  {total / 1e6:9.1f} ms  {n:6d}  {name}")
