import glob
import json
import re
import sys
from collections import defaultdict

K = (sys.argv[1] if len(sys.argv) > 1 else "D:/kelvin/ref/kicad").rstrip("/") + "/"
OUT = sys.argv[2] if len(sys.argv) > 2 else "docs/parity/kicad-reach.json"
FRAME = json.load(open(sys.argv[3] if len(sys.argv) > 3 else "docs/parity/kicad-frame-actions.json"))


def read(path):
    return open(K + path, encoding="utf-8", errors="replace").read()


actions = {}
hotkeys = {}
for path in glob.glob(K + "**/*.cpp", recursive=True):
    text = open(path, encoding="utf-8", errors="replace").read()
    if "TOOL_ACTION_ARGS" not in text:
        continue
    for match in re.finditer(r"TOOL_ACTION\s+(\w+)::(\w+)\s*\(\s*TOOL_ACTION_ARGS\(\)(.*?)\);", text, re.S):
        body = match.group(3)
        name = re.search(r'\.Name\(\s*"([^"]+)"\s*\)', body)
        if not name:
            continue
        symbol = f"{match.group(1)}::{match.group(2)}"
        actions[symbol] = name.group(1)
        if ".DefaultHotkey(" in body:
            line = text[: match.start(3) + body.index(".DefaultHotkey(")].count(chr(10)) + 1
            hotkeys[name.group(1)] = path.replace("\\", "/").replace(K, "") + ":" + str(line)

print("actions defined", len(actions), "with default hotkey", len(hotkeys), file=sys.stderr)

MENUBARS = {
    "board": ["pcbnew/menubar_pcb_editor.cpp"],
    "schematic": ["eeschema/menubar.cpp"],
    "symbol": ["eeschema/symbol_editor/menubar_symbol_editor.cpp"],
    "footprint": ["pcbnew/menubar_footprint_editor.cpp"],
    "gerber": ["gerbview/menubar.cpp"],
    "3d": ["3d-viewer/3d_viewer/3d_menubar.cpp"],
    "manager": ["kicad/menubar.cpp"],
}
TOOLBARS = {
    "board": ["pcbnew/toolbars_pcb_editor.cpp"],
    "schematic": ["eeschema/toolbars_sch_editor.cpp"],
    "symbol": ["eeschema/symbol_editor/toolbars_symbol_editor.cpp"],
    "footprint": ["pcbnew/toolbars_footprint_editor.cpp"],
    "gerber": ["gerbview/toolbars_gerber.cpp"],
    "3d": ["3d-viewer/3d_viewer/toolbars_3d.cpp"],
    "manager": ["kicad/toolbars_kicad_manager.cpp"],
}
CONTEXT = {
    "board": ["pcbnew/tools/*.cpp", "pcbnew/router/router_tool.cpp", "common/tool/selection_tool.cpp", "common/tool/common_tools.cpp"],
    "footprint": ["pcbnew/tools/*.cpp", "common/tool/selection_tool.cpp"],
    "schematic": ["eeschema/tools/*.cpp", "common/tool/selection_tool.cpp"],
    "symbol": ["eeschema/tools/*.cpp", "eeschema/symbol_editor/*.cpp", "common/tool/selection_tool.cpp"],
    "gerber": ["gerbview/tools/*.cpp"],
    "3d": ["3d-viewer/3d_viewer/tools/*.cpp"],
    "manager": ["kicad/tools/*.cpp"],
}


CONTEXT_OTHER_MENU = {"pcbnew/tools/pcb_design_block_control.cpp", "pcbnew/tools/footprint_chooser_selection_tool.cpp"}


def symbols(files, pattern, allowed=None, skip=()):
    found = {}
    for pattern_path in files:
        for path in glob.glob(K + pattern_path):
            relative = path.replace("\\", "/").replace(K, "")
            if allowed is not None and relative not in allowed:
                continue
            if relative in skip:
                continue
            text = open(path, encoding="utf-8", errors="replace").read()
            if skip:
                text = re.sub(r"//[^" + chr(10) + "]*", lambda m: " " * len(m.group(0)), text)
            for match in re.finditer(pattern, text):
                symbol = match.group(1)
                if symbol in actions:
                    line = text[: match.start()].count(chr(10)) + 1
                    found.setdefault(actions[symbol], path.replace("\\", "/").replace(K, "") + ":" + str(line))
    return found


menu = {e: symbols(f, r"(?:Add|AddItem|AddCheckItem|AddMenu)\(\s*(\w+::\w+)") for e, f in MENUBARS.items()}
tool = {e: symbols(f, r"AppendAction\(\s*(\w+::\w+)") for e, f in TOOLBARS.items()}
context = {e: symbols(f, r"(?:AddItem|AddCheckItem|AddMenu|Add)\(\s*(\w+::\w+)", set(FRAME[e]["tool_files"]), CONTEXT_OTHER_MENU) for e, f in CONTEXT.items()}

hotkey_editor = {
    "pcbnew": ["board", "footprint"],
    "eeschema": ["schematic", "symbol"],
    "gerbview": ["gerber"],
    "3dviewer": ["3d"],
    "kicad": ["manager"],
    "common": ["board", "schematic", "symbol", "footprint", "gerber", "3d", "manager"],
}
hotkey = defaultdict(dict)
for name, where in hotkeys.items():
    for editor in hotkey_editor.get(name.split(".")[0], []):
        hotkey[editor][name] = where

dropped = {}
for kind, table in (("hotkey", hotkey), ("context menu", context)):
    for editor, found in table.items():
        handled = FRAME[editor]["handled"]
        for name in [name for name in found if name not in handled]:
            dropped.setdefault((kind, editor), []).append(name)
            del found[name]

ways = {}
for editor in MENUBARS:
    for kind, table in (("menu bar", menu), ("toolbar", tool), ("context menu", context), ("hotkey", hotkey)):
        for name, where in table.get(editor, {}).items():
            ways.setdefault(name, {}).setdefault(editor, {})[kind] = where
out = ways
json.dump(out, open(OUT, "w", newline=chr(10)), sort_keys=True, separators=(",", ":"))
print("action ids with at least one way", len(out), file=sys.stderr)
for kind, table in (("menu bar", menu), ("toolbar", tool), ("context menu", context), ("hotkey", hotkey)):
    print(kind, {e: len(v) for e, v in table.items()}, file=sys.stderr)
for kind, table in (("menu bar", menu), ("toolbar", tool)):
    for editor, found in table.items():
        print("kept, not handled by a tool of the frame", kind, editor, sum(1 for name in found if name not in FRAME[editor]["handled"]), file=sys.stderr)
for (kind, editor), names in sorted(dropped.items()):
    print("dropped", kind, editor, len(names), file=sys.stderr)
    if len(sys.argv) > 4 and sys.argv[4] == editor:
        print(kind, editor, sorted(names), file=sys.stderr)
