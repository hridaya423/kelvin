import ctypes, json, os, subprocess, sys, statistics, time
project, calls, binaries = sys.argv[1], int(sys.argv[2]), sys.argv[3:]
pause = 8.0
scopes = [("near U1 radius 3", {"near": "U1", "radius": 3}), ("parts U1", {"parts": ["U1"]}), ("10 mm box", {"box": [140, 105, 150, 115]})]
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
for kelvin in binaries:
    server = subprocess.Popen([kelvin, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
    sent = [0]
    def call(name, args):
        sent[0] += 1
        started = time.perf_counter()
        server.stdin.write(json.dumps({"jsonrpc": "2.0", "id": sent[0], "method": "tools/call", "params": {"name": name, "arguments": {**args, "format": "json"}}}) + "\n")
        server.stdin.flush()
        result = json.loads(server.stdout.readline())["result"]
        wall = 1000 * (time.perf_counter() - started)
        return json.loads("".join(b["text"] for b in result["content"] if b["type"] == "text")), wall
    def move(k):
        call("edit", {"calls": [{"command": "item.move", "args": {"ids": ["U1"], "dx": "0.01mm" if k % 2 == 0 else "-0.01mm"}}]})
    call("open", {"path": project})
    for label, args in scopes:
        call("check", args)
    for label, args in scopes:
        before = cpu_seconds(server)
        walls = [call("check", args)[1] for _ in range(calls)]
        after = cpu_seconds(server)
        print(f"{kelvin:28} {label:18} warm: cpu {1000 * (after - before) / calls:7.1f} ms/call  wall median {statistics.median(walls):6.1f} min {min(walls):6.1f} ms")
    for label, args in scopes:
        cpus, walls, cycles = [], [], []
        for k in range(calls):
            start = cpu_seconds(server)
            move(k)
            before = cpu_seconds(server)
            walls.append(call("check", args)[1])
            cpus.append(1000 * (cpu_seconds(server) - before))
            time.sleep(pause)
            cycles.append(1000 * (cpu_seconds(server) - start))
        print(f"{kelvin:28} {label:18} check at once after an edit: cpu median {statistics.median(cpus):7.1f} ms  wall median {statistics.median(walls):6.1f} ms; whole cycle cpu median {statistics.median(cycles):7.1f} ms")
    for label, args in scopes[:1]:
        walls = []
        for k in range(calls):
            move(k)
            time.sleep(pause)
            walls.append(call("check", args)[1])
        print(f"{kelvin:28} {label:18} check {pause:.0f} s after an edit: wall median {statistics.median(walls):6.1f} ms")
    server.stdin.close(); server.wait()
