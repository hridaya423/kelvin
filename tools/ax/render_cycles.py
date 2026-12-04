import json
import statistics
import subprocess
import sys
import time

kelvin, project = sys.argv[1], sys.argv[2]
cycles = int(sys.argv[3]) if len(sys.argv) > 3 else 20
server = subprocess.Popen([kelvin, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
sent = [0]


def call(name, args):
    sent[0] += 1
    server.stdin.write(json.dumps({"jsonrpc": "2.0", "id": sent[0], "method": "tools/call", "params": {"name": name, "arguments": args}}) + "\n")
    server.stdin.flush()
    result = json.loads(server.stdout.readline())["result"]
    if result.get("isError"):
        raise SystemExit(f"{name} failed: {result['content'][0]['text']}")
    return result


def rss_mb():
    return int(subprocess.check_output(["ps", "-o", "rss=", "-p", str(server.pid)]).strip()) // 1024


def timed(name, args):
    started = time.perf_counter()
    call(name, args)
    return 1000 * (time.perf_counter() - started)


call("open", {"path": project})
print(f"open, first render {timed('render', {'focus': 'U1'}):.0f} ms, rss {rss_mb()} MB", flush=True)
move = {"calls": [{"command": "item.move", "args": {"ids": ["pcb:U1"], "dx": "0.1mm"}}]}
renders, sizes = [], []
for cycle in range(cycles):
    call("edit", move)
    renders.append(timed("render", {"focus": "U1"}))
    sizes.append(rss_mb())
    print(f"cycle {cycle + 1}: render {renders[-1]:.0f} ms, rss {sizes[-1]} MB", flush=True)
warm = [timed("render", {"focus": "U1"}) for _ in range(6)]
print(f"render after an edit: median {statistics.median(renders):.0f} ms, max {max(renders):.0f} ms", flush=True)
print(f"rss after cycle 1 {sizes[0]} MB, after cycle {cycles} {sizes[-1]} MB, after 6 warm renders {rss_mb()} MB; warm median {statistics.median(warm):.0f} ms", flush=True)
server.stdin.close()
server.wait()
