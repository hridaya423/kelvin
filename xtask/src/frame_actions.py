import glob
import json
import re
import sys

K = (sys.argv[1] if len(sys.argv) > 1 else "D:/kelvin/ref/kicad").rstrip("/") + "/"
OUT = sys.argv[2] if len(sys.argv) > 2 else "docs/parity/kicad-frame-actions.json"

FRAMES = {
    "board": "pcbnew/pcb_edit_frame.cpp",
    "footprint": "pcbnew/footprint_edit_frame.cpp",
    "schematic": "eeschema/sch_edit_frame.cpp",
    "symbol": "eeschema/symbol_editor/symbol_edit_frame.cpp",
    "gerber": "gerbview/gerbview_frame.cpp",
    "3d": "3d-viewer/3d_viewer/eda_3d_viewer_frame.cpp",
    "manager": "kicad/kicad_manager_frame.cpp",
}

SKIPPED = ("qa/", "scripting/", "thirdparty/")


def read(path):
    return open(path, encoding="utf-8", errors="replace").read()


def sources(pattern):
    for path in glob.glob(K + pattern, recursive=True):
        relative = path.replace("\\", "/").replace(K, "")
        if not relative.startswith(SKIPPED):
            yield path, relative


actions = {}
bodies = {}
definitions = {}
for path, relative in sources("**/*.cpp"):
    text = read(path)
    if "TOOL_ACTION_ARGS" in text:
        for match in re.finditer(r"TOOL_ACTION\s+(?:(\w+)\s*::\s*)?(\w+)\s*\(\s*TOOL_ACTION_ARGS\(\)(.*?)\);", text, re.S):
            name = re.search(r'\.Name\(\s*"([^"]+)"\s*\)', match.group(3))
            if name:
                actions[f"{match.group(1)}::{match.group(2)}" if match.group(1) else match.group(2)] = name.group(1)
    for owner in set(re.findall(r"^[A-Za-z_][^\n;=]*?\b(\w+)::~?\w+\s*\(", text, re.M)):
        definitions.setdefault(owner, []).append((relative, text))
    for match in re.finditer(r"void\s+(\w+)::setTransitions\s*\(\s*\)\s*\{", text):
        depth, at = 1, match.end()
        while depth and at < len(text):
            depth += {"{": 1, "}": -1}.get(text[at], 0)
            at += 1
        bodies.setdefault(match.group(1), []).append((relative, text[match.end() : at - 1], text[: match.end()].count("\n") + 1))

bases = {}
for path, relative in sources("**/*.h"):
    for match in re.finditer(r"class\s+(?:\w+\s+)?(\w+)\s*(?:final\s*)?:\s*public\s+(\w+)", read(path)):
        bases.setdefault(match.group(1), match.group(2))


def action_name(symbol):
    if symbol in actions:
        return actions[symbol]
    owner, _, member = symbol.partition("::")
    while owner in bases:
        owner = bases[owner]
        if f"{owner}::{member}" in actions:
            return actions[f"{owner}::{member}"]
    return None


def go_calls(body):
    for match in re.finditer(r"(?<![\w/])Go\s*\(", body):
        line_start = body.rfind("\n", 0, match.start()) + 1
        if body[line_start : match.start()].lstrip().startswith("//"):
            continue
        depth, at = 1, match.end()
        while depth and at < len(body):
            depth += {"(": 1, ")": -1}.get(body[at], 0)
            at += 1
        yield match.start(), body[match.end() : at - 1]


out = {}
for editor, frame in FRAMES.items():
    classes = re.findall(r"RegisterTool\(\s*new\s+(\w+)", read(K + frame))
    handled, unread, missing, events, tool_files = {}, [], [], 0, set()
    for tool in classes:
        owner = tool
        while owner not in bodies and owner in bases:
            owner = bases[owner]
        ancestor, seen = tool, set()
        while ancestor not in seen:
            seen.add(ancestor)
            tool_files.update(relative for relative, _ in definitions.get(ancestor, []))
            ancestor = bases.get(ancestor, ancestor)
        if owner not in bodies:
            missing.append(tool)
            continue
        for relative, body, first in bodies[owner]:
            for at, call in go_calls(body):
                line = first + body[:at].count("\n")
                symbols = [symbol for symbol in re.findall(r"(\b\w+(?:::\w+)?)\s*\.\s*(?:MakeEvent|Event)\s*\(\s*\)", call) if action_name(symbol)]
                if symbols:
                    for symbol in symbols:
                        handled.setdefault(action_name(symbol), {"tool": tool, "file": relative, "line": line})
                elif "EVENTS::" in call:
                    events += 1
                else:
                    unread.append({"tool": tool, "file": relative, "line": line, "call": " ".join(call.split())})
        for relative, text in definitions.get(owner, []):
            for match in re.finditer(r"IsAction\(\s*&?\s*(\w+(?:::\w+)?)\s*\)", text):
                name = action_name(match.group(1))
                if name:
                    handled.setdefault(name, {"tool": tool, "file": relative, "line": text[: match.start()].count(chr(10)) + 1, "via": "IsAction"})
    out[editor] = {"frame": frame, "tools": classes, "tools_without_set_transitions": missing, "unread_go_calls": unread, "tool_files": sorted(tool_files), "handled": handled}
    print(editor, "tools", len(classes), "actions", len(handled), "event categories", events, "no setTransitions", missing, "unread", len(unread), file=sys.stderr)

json.dump(out, open(OUT, "w", newline="\n"), indent=1, sort_keys=True)
