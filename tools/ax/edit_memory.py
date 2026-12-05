import json, os, random, subprocess, sys

kelvin, project = sys.argv[1], sys.argv[2]
edits = int(sys.argv[3]) if len(sys.argv) > 3 else 200
every = int(sys.argv[4]) if len(sys.argv) > 4 else 20
chance = random.Random(7)


def memory_mb(server):
    if os.name == "nt":
        import ctypes, ctypes.wintypes

        class Counters(ctypes.Structure):
            _fields_ = [("cb", ctypes.wintypes.DWORD), ("PageFaultCount", ctypes.wintypes.DWORD)] + [(name, ctypes.c_size_t) for name in ("PeakWorkingSetSize", "WorkingSetSize", "QuotaPeakPagedPoolUsage", "QuotaPagedPoolUsage", "QuotaPeakNonPagedPoolUsage", "QuotaNonPagedPoolUsage", "PagefileUsage", "PeakPagefileUsage")]

        counters = Counters()
        counters.cb = ctypes.sizeof(Counters)
        ctypes.windll.psapi.GetProcessMemoryInfo(int(server._handle), ctypes.byref(counters), counters.cb)
        return round(counters.PagefileUsage / 2**20)
    if sys.platform == "darwin":
        text = subprocess.run(["footprint", "-p", str(server.pid)], capture_output=True, text=True).stdout
        amount, unit = text.split("Footprint:")[1].split()[:2]
        return round(float(amount) * {"KB": 1 / 1024, "MB": 1, "GB": 1024}[unit])
    return round(int(subprocess.run(["ps", "-o", "rss=", "-p", str(server.pid)], capture_output=True, text=True).stdout) / 1024)


server = subprocess.Popen([kelvin, "mcp", project], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1, env=dict(os.environ, KELVIN_OFFLINE="1"))
sent = [0]


def call(name, args):
    sent[0] += 1
    server.stdin.write(json.dumps({"jsonrpc": "2.0", "id": sent[0], "method": "tools/call", "params": {"name": name, "arguments": {**args, "format": "json"}}}) + "\n")
    server.stdin.flush()
    result = json.loads(server.stdout.readline())["result"]
    text = "".join(block["text"] for block in result["content"] if block["type"] == "text")
    return None if result.get("isError") else json.loads(text)


parts = [row["ref"] for row in call("find", {"kind": "part", "fields": ["ref"], "limit": 100000})["parts"]]
tracks = [row["id"] for row in call("find", {"kind": "track", "fields": ["id"], "limit": 100000})["tracks"]]
call("check", {"near": parts[0], "radius": 3})
samples = [memory_mb(server)]
for step in range(edits):
    kind = chance.choice(["part", "part", "part", "track", "delete", "undo", "redo"])
    part = chance.choice(parts)
    move = lambda target, reach: {"command": "item.move", "args": {"ids": [target], "dx": f"{round(chance.uniform(-reach, reach), 3)}mm", "dy": f"{round(chance.uniform(-reach, reach), 3)}mm"}}
    if kind == "part":
        call("edit", {"calls": [move(part, 2)]})
    elif kind == "track":
        call("edit", {"calls": [move("id:" + chance.choice(tracks), 0.5)]})
    elif kind == "delete":
        call("edit", {"calls": [{"command": "item.delete", "args": {"ids": ["id:" + tracks.pop(chance.randrange(len(tracks)))]}}]})
    else:
        call("undo", {"redo": True} if kind == "redo" else {})
    call("check", {"near": part, "radius": 3})
    if (step + 1) % every == 0:
        samples.append(memory_mb(server))
        print(f"after {step + 1} edits: {samples[-1]} MB", flush=True)
print("memory MB at 0, then every", every, "edits:", samples)
server.stdin.close()
server.wait()
