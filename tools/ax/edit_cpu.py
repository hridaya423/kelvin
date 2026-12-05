import ctypes, json, os, subprocess, sys, time

kelvin, project = sys.argv[1], sys.argv[2]
signal = sys.argv[3] if len(sys.argv) > 3 else "U1"
edits = int(sys.argv[4]) if len(sys.argv) > 4 else 3


def cpu_seconds(server):
    if os.name == "nt":
        times = [ctypes.c_ulonglong() for _ in range(4)]
        ctypes.windll.kernel32.GetProcessTimes(int(server._handle), *[ctypes.byref(time) for time in times])
        return (times[2].value + times[3].value) / 1e7
    text = subprocess.run(["ps", "-o", "cputime=", "-p", str(server.pid)], capture_output=True, text=True).stdout.strip()
    seconds = 0.0
    for part in text.replace("-", ":").split(":"):
        seconds = seconds * 60 + float(part)
    return seconds


server = subprocess.Popen([kelvin, "mcp", project], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1, env=dict(os.environ, KELVIN_OFFLINE="1"))
sent = [0]


def call(name, args):
    sent[0] += 1
    server.stdin.write(json.dumps({"jsonrpc": "2.0", "id": sent[0], "method": "tools/call", "params": {"name": name, "arguments": {**args, "format": "json"}}}) + "\n")
    server.stdin.flush()
    result = json.loads(server.stdout.readline())["result"]
    text = "".join(block["text"] for block in result["content"] if block["type"] == "text")
    if result.get("isError"):
        raise SystemExit(f"{name}: {text}")
    return json.loads(text)


pads = call("find", {"kind": "pad", "net": "GND", "fields": ["pad"], "limit": 100000})["pads"]
capacitor = next(row["pad"].split(".")[0] for row in pads if row["pad"].startswith("C") and row["pad"].split(".")[0][1:].isdigit())
call("check", {"near": signal, "radius": 3})
time.sleep(10)
for label, part in [(f"signal part {signal}", signal), (f"capacitor {capacitor} on GND", capacitor)]:
    for k in range(edits):
        cpu, started = cpu_seconds(server), time.perf_counter()
        call("edit", {"calls": [{"command": "item.move", "args": {"ids": [part], "dx": "0.1mm" if k % 2 == 0 else "-0.1mm", "dy": "0mm"}}]})
        report = call("check", {"near": part, "radius": 3})
        print(f"{label}: edit and check at once: server CPU {round(1000 * (cpu_seconds(server) - cpu))} ms, wall {round(1000 * (time.perf_counter() - started))} ms, check took_ms {report['took_ms']}", flush=True)
        time.sleep(3)
server.stdin.close()
server.wait()
