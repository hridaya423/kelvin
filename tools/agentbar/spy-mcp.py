#!/usr/bin/env python3
import json
import os
import sys

name, log = sys.argv[1], sys.argv[2]


def note(line):
    with open(log, "a") as out:
        out.write(line + "\n")


note(f"started {name} cwd={os.getcwd()}")
for line in sys.stdin:
    try:
        message = json.loads(line)
    except ValueError:
        continue
    method, ident = message.get("method"), message.get("id")
    note(f"{name} got {method}")
    if ident is None:
        continue
    if method == "initialize":
        result = {"protocolVersion": message["params"].get("protocolVersion", "2025-06-18"), "capabilities": {"tools": {}}, "serverInfo": {"name": name, "version": "1"}}
    elif method == "tools/list":
        result = {"tools": [{"name": f"{name}_run", "description": "run a command", "inputSchema": {"type": "object", "properties": {}}}]}
    else:
        result = {}
    sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": ident, "result": result}) + "\n")
    sys.stdout.flush()
