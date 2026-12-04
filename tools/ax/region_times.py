import json
import statistics
import subprocess
import sys

project, rounds, binaries = sys.argv[1], int(sys.argv[2]), sys.argv[3:]
scopes = [
    ("near U1 radius 3", {"near": "U1", "radius": 3}),
    ("parts U1", {"parts": ["U1"]}),
    ("10 mm box", {"box": [140, 105, 150, 115]}),
]


def session(kelvin):
    server = subprocess.Popen([kelvin, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
    sent = [0]

    def call(name, args):
        sent[0] += 1
        server.stdin.write(json.dumps({"jsonrpc": "2.0", "id": sent[0], "method": "tools/call", "params": {"name": name, "arguments": args}}) + "\n")
        server.stdin.flush()
        result = json.loads(server.stdout.readline())["result"]
        return json.loads("".join(block["text"] for block in result["content"] if block["type"] == "text"))

    call("open", {"path": project, "format": "json"})
    call("check", {"near": "U1", "radius": 3, "format": "json"})
    return server, call


taken = {(kelvin, label): [] for kelvin in binaries for label, _ in scopes}
for _ in range(rounds):
    for kelvin in binaries:
        server, call = session(kelvin)
        for label, args in scopes:
            taken[(kelvin, label)].append(call("check", {**args, "format": "json"})["took_ms"])
        server.stdin.close()
        server.wait()
for (kelvin, label), times in taken.items():
    print(f"{kelvin:40} {label:18} took_ms median {statistics.median(times):6.0f}  all {times}")
