#!/usr/bin/env python3
import argparse
import base64
import json
import struct
import subprocess
import sys
import time


def png_size(data):
    raw = base64.b64decode(data)
    return struct.unpack(">II", raw[16:24])


def main():
    parser = argparse.ArgumentParser(description="Drive `kelvin mcp` over stdio and measure what each reply costs an agent.")
    parser.add_argument("--kelvin", required=True)
    parser.add_argument("--calls", required=True, help="JSON file: a list of {label, name, arguments}")
    parser.add_argument("--flag", action="append", default=[], help="an extra argument after `kelvin mcp`")
    parser.add_argument("--show", action="store_true", help="print each reply's model-facing text")
    parser.add_argument("--save", help="a folder to write each reply's PNG pictures into")
    options = parser.parse_args()
    calls = json.load(open(options.calls))
    process = subprocess.Popen([options.kelvin, "mcp", *options.flag], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
    next_id = [0]

    def rpc(method, params=None):
        next_id[0] += 1
        message = {"jsonrpc": "2.0", "id": next_id[0], "method": method}
        if params is not None:
            message["params"] = params
        process.stdin.write(json.dumps(message) + "\n")
        process.stdin.flush()
        line = process.stdout.readline()
        return line, json.loads(line)

    rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "mcp_session", "version": "1"}})
    process.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
    line, listed = rpc("tools/list")
    tools = listed["result"]["tools"]
    print(f"tools/list: {len(tools)} tools, {len(line.encode())} bytes, ~{len(line.encode()) // 4} tokens (bytes/4)")
    total_wire = total_text = total_image_tokens = 0
    for call in calls:
        started = time.perf_counter()
        line, reply = rpc("tools/call", {"name": call["name"], "arguments": call.get("arguments", {})})
        elapsed = (time.perf_counter() - started) * 1000
        wire = len(line.encode())
        result = reply.get("result", {})
        text = sum(len(block["text"].encode()) for block in result.get("content", []) if block["type"] == "text")
        structured = len(json.dumps(result["structuredContent"], separators=(",", ":")).encode()) if "structuredContent" in result else 0
        images = [png_size(block["data"]) for block in result.get("content", []) if block["type"] == "image"]
        image_tokens = sum(w * h // 750 for w, h in images)
        total_wire += wire
        total_text += text
        total_image_tokens += image_tokens
        flag = " ERROR" if result.get("isError") or "error" in reply else ""
        shown = ", ".join(f"{w}x{h} png ~{w * h // 750} tok" for w, h in images)
        print(f"{call['label']:<28} {call['name']:<16} wire {wire:>9} B  text {text:>9} B ~{text // 4:>7} tok  structured {structured:>9} B  {shown}  {elapsed:7.1f} ms{flag}")
        if options.save:
            for k, block in enumerate(block for block in result.get("content", []) if block["type"] == "image"):
                name = "".join(c if c.isalnum() else "-" for c in call["label"]).strip("-")
                with open(f"{options.save}/{name}-{k}.png", "wb") as picture:
                    picture.write(base64.b64decode(block["data"]))
        if options.show:
            for block in result.get("content", []):
                if block["type"] == "text":
                    print(block["text"])
            if "error" in reply:
                print(reply["error"])
    print(f"{'total':<45} wire {total_wire:>9} B  text {total_text:>9} B ~{total_text // 4:>7} tok  images ~{total_image_tokens} tok")
    process.stdin.close()
    process.wait(timeout=30)


if __name__ == "__main__":
    sys.exit(main())
