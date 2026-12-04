import json, subprocess, sys, statistics
project, calls, binaries = sys.argv[1], int(sys.argv[2]), sys.argv[3:]
scopes = [("near U1 radius 3", {"near": "U1", "radius": 3}), ("parts U1", {"parts": ["U1"]}), ("10 mm box", {"box": [140, 105, 150, 115]})]
def cpu_seconds(pid):
    text = subprocess.run(["ps", "-o", "cputime=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
    parts = text.replace("-", ":").split(":")
    seconds = 0.0
    for part in parts:
        seconds = seconds * 60 + float(part)
    return seconds
for kelvin in binaries:
    server = subprocess.Popen([kelvin, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
    sent = [0]
    def call(name, args):
        sent[0] += 1
        server.stdin.write(json.dumps({"jsonrpc": "2.0", "id": sent[0], "method": "tools/call", "params": {"name": name, "arguments": args}}) + "\n")
        server.stdin.flush()
        result = json.loads(server.stdout.readline())["result"]
        return json.loads("".join(b["text"] for b in result["content"] if b["type"] == "text"))
    call("open", {"path": project, "format": "json"})
    for label, args in scopes:
        call("check", {**args, "format": "json"})
    for label, args in scopes:
        before = cpu_seconds(server.pid)
        walls = [call("check", {**args, "format": "json"})["took_ms"] for _ in range(calls)]
        after = cpu_seconds(server.pid)
        print(f"{kelvin:28} {label:18} cpu {1000 * (after - before) / calls:7.1f} ms/call  wall median {statistics.median(walls):5.0f} min {min(walls):4d} ms")
    for label, args in scopes:
        cpus, walls = [], []
        for k in range(calls):
            call("edit", {"calls": [{"command": "item.move", "args": {"ids": ["U1"], "dx": 0.01 if k % 2 == 0 else -0.01}}], "format": "json"})
            before = cpu_seconds(server.pid)
            walls.append(call("check", {**args, "format": "json"})["took_ms"])
            cpus.append(1000 * (cpu_seconds(server.pid) - before))
        print(f"{kelvin:28} {label:18} first after an edit: cpu median {statistics.median(cpus):7.1f} ms  wall median {statistics.median(walls):5.0f} ms")
    server.stdin.close(); server.wait()
