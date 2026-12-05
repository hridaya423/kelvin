import bisect
import gzip
import json
import re
import sys
from collections import Counter

path = sys.argv[1]
thread_pat = re.compile(sys.argv[2] if len(sys.argv) > 2 else "^kelvin-app")
t_from = float(sys.argv[3]) if len(sys.argv) > 3 else 0.0
t_to = float(sys.argv[4]) if len(sys.argv) > 4 else 1e18
top = int(sys.argv[5]) if len(sys.argv) > 5 else 45
p = json.load(gzip.open(path))
syms = json.load(open(path.replace(".json.gz", ".json.syms.json")))
strings = syms["string_table"]
tables = {}
for lib in syms["data"]:
    rows = sorted((s["rva"], s["size"], strings[s["symbol"]]) for s in lib["symbol_table"])
    tables[lib["debug_name"]] = ([r[0] for r in rows], rows)
libs = p["libs"]


def name_of(rva, lib):
    starts, rows = tables.get(lib, ([], []))
    i = bisect.bisect_right(starts, rva) - 1
    if i >= 0 and rva < rows[i][0] + max(rows[i][1], 1):
        return rows[i][2]
    return f"{lib}+{rva:#x}"


def short(name):
    name = re.sub(r"::h[0-9a-f]{16}$", "", name)
    name = re.sub(r"<[^<>]*>", "<>", name)
    name = re.sub(r"<[^<>]*>", "<>", name)
    return name[:150]


for t in p["threads"]:
    if not thread_pat.search(t["name"] or ""):
        continue
    ft, st, fu, rt = t["frameTable"], t["stackTable"], t["funcTable"], t["resourceTable"]
    frame_name = []
    for i in range(ft["length"]):
        func = ft["func"][i]
        res = fu["resource"][func]
        lib = libs[rt["lib"][res]]["debugName"] if res is not None and res >= 0 and rt["lib"][res] is not None else "?"
        frame_name.append(short(name_of(ft["address"][i], lib)))
    self_c, incl = Counter(), Counter()
    total = 0.0
    s = t["samples"]
    cpu = s.get("threadCPUDelta") or [1] * s["length"]
    for k in range(s["length"]):
        if not (t_from <= s["time"][k] - p["meta"]["startTime"] * 0 <= t_to):
            continue
        stack = s["stack"][k]
        w = (cpu[k] or 0) / 1000.0
        total += w
        seen = set()
        first = True
        while stack is not None:
            n = frame_name[st["frame"][stack]]
            if first:
                self_c[n] += w
                first = False
            if n not in seen:
                incl[n] += w
                seen.add(n)
            stack = st["prefix"][stack]
    focus = __import__("os").environ.get("FOCUS")
    if focus:
        kids, parents = Counter(), Counter()
        ftotal = 0.0
        for k in range(s["length"]):
            if not (t_from <= s["time"][k] <= t_to):
                continue
            chain = []
            stack = s["stack"][k]
            while stack is not None:
                chain.append(frame_name[st["frame"][stack]])
                stack = st["prefix"][stack]
            chain.reverse()
            idx = [i for i, n in enumerate(chain) if focus in n]
            if not idx:
                continue
            w = (cpu[k] or 0) / 1000.0
            ftotal += w
            i = idx[0]
            parents[" < ".join(reversed(chain[max(0, i - 4):i]))] += w
            j = idx[-1]
            kids[" > ".join(chain[j + 1:j + 1 + int(__import__("os").environ.get("DEPTH", "1"))]) or "(self)"] += w
        print(f"focus {focus}: {ftotal:.0f} ms")
        print("-- callers")
        for n, w in parents.most_common(15):
            print(f"{w:9.1f}  {n}")
        print("-- callees")
        for n, w in kids.most_common(30):
            print(f"{w:9.1f}  {n}")
        continue
    print(f"thread {t['name']}: {total:.0f} ms CPU in window")
    print("-- inclusive")
    for n, w in incl.most_common(top):
        print(f"{w:9.1f} {100 * w / max(total, 1e-9):5.1f}%  {n}")
    print("-- self")
    for n, w in self_c.most_common(25):
        print(f"{w:9.1f} {100 * w / max(total, 1e-9):5.1f}%  {n}")
