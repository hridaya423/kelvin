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


def resident():
    if os.name == "nt":
        return ""
    found = subprocess.run(["ps", "-o", "rss=", "-p", str(process.pid)], capture_output=True, text=True).stdout.strip()
    return f", resident {int(found) / 1024:.1f} MB" if found else ""


def snapshot(tag, heavy=False):
    global taken
    reading = resident()
    mark = out + ".go" + ("" if heavy else ".light")
    wanted = mark + (".report" if not heavy else f".report.{taken + 1}")
    taken += heavy
    open(mark, "w").close()
    for _ in range(1200):
        if os.path.exists(wanted) and not os.path.exists(mark):
            time.sleep(0.5)
            break
        time.sleep(0.5)
    os.replace(wanted, f"{out}.{tag}.report")
    print(f"snapshot {tag}{reading}", flush=True)


rpc("initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "probe", "version": "0"}})
time.sleep(8)
snapshot("started")
call("open", {"path": project})
time.sleep(5)
snapshot("opened")
found = call("execute", {"code": "return await kelvin.find({kind:'part', limit:1});"})
call("check", {})
time.sleep(3)
snapshot("checked")
who = re.search(r"\b[A-Z]+\d+\b", found.split("parts[")[-1]).group(0)
call("edit", {"calls": [{"command": "item.move", "args": {"ids": [who], "dx": 1000000, "dy": 0}}]})
time.sleep(3)
snapshot("edited")
call("check", {"parts": [who]})
snapshot("rechecked")
call("save")
time.sleep(3)
snapshot("saved")
time.sleep(45)
snapshot("idle")
call("edit", {"calls": [{"command": "item.move", "args": {"ids": [who], "dx": -1000000, "dy": 0}}]})
call("check", {"parts": [who]})
snapshot("rechecked_after_idle")
time.sleep(45)
snapshot("idle2")
snapshot("final", heavy=True)
process.stdin.close()
process.wait(timeout=60)
