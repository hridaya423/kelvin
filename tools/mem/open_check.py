#!/usr/bin/env python3
"""Time of `open` and of the first scoped check after it, in one `kelvin mcp` session.

Usage: open_check.py <kelvin> <board .kicad_pro> [probe prefix]

With OPEN_CHECK_IDLE=1 it then rests 45 s, moves C276 and times the scoped check that follows.
With a probe prefix (a binary built with `mem-probe`) it also writes heap reports after `open`,
after the check and after 45 s of rest, and prints live and peak bytes of each.
"""
import json
import os
import subprocess
import sys
import time

exe, project = sys.argv[1:3]
probe = sys.argv[3] if len(sys.argv) > 3 else None
env = dict(os.environ, KPROBE_OUT=probe, KPROBE_TRIGGER=probe + ".go") if probe else None
process = subprocess.Popen([exe, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=env, text=True, encoding="utf-8", bufsize=1)
ids = iter(range(1, 100))


def rpc(method, params):
    request = {"jsonrpc": "2.0", "id": next(ids), "method": method, "params": params}
    process.stdin.write(json.dumps(request) + "\n")
    process.stdin.flush()
    while True:
        line = process.stdout.readline()
        if not line:
            raise SystemExit("the session ended")
        reply = json.loads(line)
        if reply.get("id") == request["id"]:
            return reply


def call(name, arguments):
    started = time.perf_counter()
    reply = rpc("tools/call", {"name": name, "arguments": arguments})["result"]
    if reply.get("isError"):
        raise SystemExit(f"{name} failed: {reply['content']}")
    return time.perf_counter() - started, "".join(part.get("text", "") for part in reply["content"])


def snapshot(tag, heavy=False):
    if not probe:
        return
    mark = probe + ".go" + ("" if heavy else ".light")
    wanted = mark + (".report.1" if heavy else ".report")
    open(mark, "w").close()
    while os.path.exists(mark) or not os.path.exists(wanted):
        time.sleep(0.5)
    time.sleep(0.5)
    os.replace(wanted, f"{probe}.{tag}.report")
    if heavy:
        return
    with open(f"{probe}.{tag}.report") as report:
        fields = report.readline().split("\t")
    own = f", probe's own {int(fields[10]) / 1e6:.1f} MB not counted" if len(fields) > 10 else ""
    print(f"heap {tag}: live {int(fields[2]) / 1e6:.1f} MB, peak so far {int(fields[6]) / 1e6:.1f} MB{own}", flush=True)


rpc("initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "probe", "version": "0"}})
opened, _ = call("open", {"path": project})
snapshot("open")
checked, text = call("check", {"parts": ["C276"]})
print(f"open {opened:.2f} s, first check {checked:.2f} s, sum {opened + checked:.2f} s, {' '.join(line for line in text.splitlines() if line.startswith(('errors', 'warnings')))}", flush=True)
snapshot("checked")
if os.environ.get("OPEN_CHECK_VERBOSE"):
    print(text)
    again, _ = call("check", {"parts": ["C276"]})
    whole, text = call("check", {})
    print(f"second scoped check {again:.2f} s, whole-board check {whole:.2f} s")
    print(text[:300])
if os.environ.get("OPEN_CHECK_IDLE"):
    time.sleep(45)
    call("edit", {"calls": [{"command": "item.move", "args": {"ids": ["C276"], "dx": 1000000, "dy": 0}}]})
    after_idle, _ = call("check", {"parts": ["C276"]})
    print(f"check after 45 s idle and an edit {after_idle:.2f} s", flush=True)
if probe:
    time.sleep(45)
    snapshot("rest")
    snapshot("rest-sites", heavy=True)
process.stdin.close()
process.wait(timeout=120)
