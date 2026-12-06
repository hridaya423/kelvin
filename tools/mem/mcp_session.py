import json
import os
import re
import subprocess
import sys
import time

exe, project, out = sys.argv[1:4]
env = dict(os.environ, KPROBE_OUT=out, KPROBE_TRIGGER=out + ".go")
process = subprocess.Popen([exe, "mcp", project], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=open(out + ".err", "w"), env=env, text=True, bufsize=1)
ids = iter(range(1, 1000))
taken = 0


def rpc(method, params=None):
    request = {"jsonrpc": "2.0", "id": next(ids), "method": method, "params": params or {}}
    process.stdin.write(json.dumps(request) + "\n")
    process.stdin.flush()
    while True:
        line = process.stdout.readline()
        if not line:
            raise SystemExit("the session ended")
        reply = json.loads(line)
        if reply.get("id") == request["id"]:
            return reply


def call(name, arguments=None):
    started = time.time()
    reply = rpc("tools/call", {"name": name, "arguments": arguments or {}})
    text = "".join(part.get("text", "") for part in reply.get("result", {}).get("content", []))
    print(f"{name}: {time.time() - started:.2f} s, {len(text)} chars: {text[:160]!r}", flush=True)
    return text


def snapshot(tag):
    global taken
    taken += 1
    open(out + ".go", "w").close()
    wanted = f"{out}.go.report.{taken}"
    for _ in range(1200):
        if os.path.exists(wanted) and not os.path.exists(out + ".go"):
            time.sleep(0.5)
            break
        time.sleep(0.5)
    os.replace(wanted, f"{out}.{tag}.report")
    resident = ""
    if os.name != "nt":
        resident = subprocess.run(["ps", "-o", "rss=", "-p", str(process.pid)], capture_output=True, text=True).stdout.strip()
        resident = f", resident {int(resident) / 1024:.1f} MB" if resident else ""
    print(f"snapshot {tag}{resident}", flush=True)


rpc("initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "probe", "version": "0"}})
time.sleep(8)
snapshot("started")
call("open", {"path": project})
time.sleep(5)
snapshot("opened")
found = call("find", {"kind": "part", "limit": 1})
call("check", {})
time.sleep(3)
snapshot("checked")
target = re.search(r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}", found)
who = target.group(0) if target else (re.search(r"\b[A-Z]+\d+\b", found) or [None])[0]
call("edit", {"calls": [{"command": "item.move", "args": {"ids": [who], "dx": 1000000, "dy": 0}}]})
time.sleep(3)
snapshot("edited")
call("save")
time.sleep(3)
snapshot("saved")
process.stdin.close()
process.wait(timeout=60)
