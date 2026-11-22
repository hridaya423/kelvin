import glob
import json
import re
import sys

K = (sys.argv[1] if len(sys.argv) > 1 else "D:/kelvin/ref/kicad").rstrip("/") + "/"
OUT = sys.argv[2] if len(sys.argv) > 2 else "docs/parity/kicad-context.json"
FRAME = json.load(open(sys.argv[3] if len(sys.argv) > 3 else "docs/parity/kicad-frame-actions.json"))

actions = {}
for path in glob.glob(K + "**/*.cpp", recursive=True):
    text = open(path, encoding="utf-8", errors="replace").read()
    if "TOOL_ACTION_ARGS" not in text:
        continue
    for match in re.finditer(r"TOOL_ACTION\s+(\w+)::(\w+)\s*\(\s*TOOL_ACTION_ARGS\(\)(.*?)\);", text, re.S):
        name = re.search(r'\.Name\(\s*"([^"]+)"\s*\)', match.group(3))
        if name:
            actions[f"{match.group(1)}::{match.group(2)}"] = name.group(1)

CONTEXT = {
    "board": ["pcbnew/tools/*.cpp", "pcbnew/router/router_tool.cpp", "common/tool/selection_tool.cpp", "common/tool/common_tools.cpp"],
    "footprint": ["pcbnew/tools/*.cpp", "common/tool/selection_tool.cpp"],
    "schematic": ["eeschema/tools/*.cpp", "common/tool/selection_tool.cpp"],
    "symbol": ["eeschema/tools/*.cpp", "eeschema/symbol_editor/*.cpp", "common/tool/selection_tool.cpp"],
}

KINDS = {
    "board": {
        "Footprint": ["PCB_FOOTPRINT_T"],
        "Pad": ["PCB_PAD_T"],
        "Track": ["PCB_TRACE_T", "PCB_ARC_T"],
        "Via": ["PCB_VIA_T"],
        "Zone": ["PCB_ZONE_T"],
        "Graphic shape": ["PCB_SHAPE_T"],
        "Text": ["PCB_TEXT_T", "PCB_TEXTBOX_T", "PCB_FIELD_T"],
        "Dimension": ["PCB_DIMENSION_T", "PCB_DIM_ALIGNED_T", "PCB_DIM_LEADER_T", "PCB_DIM_CENTER_T", "PCB_DIM_RADIAL_T", "PCB_DIM_ORTHOGONAL_T"],
        "Group": ["PCB_GROUP_T"],
    },
    "schematic": {
        "Symbol": ["SCH_SYMBOL_T"],
        "Wire or bus": ["SCH_LINE_T"],
        "Label": ["SCH_LABEL_T", "SCH_GLOBAL_LABEL_T", "SCH_HIER_LABEL_T", "SCH_DIRECTIVE_LABEL_T"],
        "Sheet": ["SCH_SHEET_T", "SCH_SHEET_PIN_T"],
        "Junction": ["SCH_JUNCTION_T"],
        "Text": ["SCH_TEXT_T", "SCH_TEXTBOX_T"],
        "Field": ["SCH_FIELD_T"],
        "Graphic shape": ["SCH_SHAPE_T"],
    },
    "symbol": {
        "Pin": ["SCH_PIN_T"],
        "Graphic shape": ["SCH_SHAPE_T"],
        "Text": ["SCH_TEXT_T", "SCH_TEXTBOX_T"],
        "Field": ["SCH_FIELD_T"],
    },
}
KINDS["footprint"] = {name: tokens for name, tokens in KINDS["board"].items() if name != "Track" and name != "Via" and name != "Group"}

TOKEN = re.compile(r"\b(?:PCB|SCH|GERBER)_[A-Z0-9_]*_T\b")


def balanced(text, start):
    depth = 0
    for at in range(start, len(text)):
        if text[at] == "(":
            depth += 1
        elif text[at] == ")":
            depth -= 1
            if depth == 0:
                return at
    return len(text) - 1


def split_args(body):
    args, depth, current = [], 0, ""
    for ch in body:
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
        if ch == "," and depth == 0:
            args.append(current.strip())
            current = ""
        else:
            current += ch
    if current.strip():
        args.append(current.strip())
    return args


def named_sources(text):
    names = {}
    for match in re.finditer(r"(?:std::vector<KICAD_T>|KICAD_T)\s+(\w+)(?:\[\])?\s*(?:=|\{)\s*\{(.*?)\}", text, re.S):
        names.setdefault(match.group(1), match.group(2))
    for match in re.finditer(r"\b(?:auto|SELECTION_CONDITION|SELECTION_CONDITIONS)\s+(\w+)\s*=\s*([^;]*?\{.*?\});", text, re.S):
        names.setdefault(match.group(1), match.group(2))
    for match in re.finditer(r"\bauto\s+(\w+)\s*=\s*([^;]+);", text):
        names.setdefault(match.group(1), match.group(2))
    return names


def tokens_of(condition, names, seen=None):
    seen = set() if seen is None else seen
    found = set(TOKEN.findall(condition))
    for word in set(re.findall(r"\b[a-zA-Z_]\w*\b", condition)):
        if word in names and word not in seen:
            seen.add(word)
            found |= tokens_of(names[word], names, seen)
    return found


def selection_bound(text, name, at, relative):
    if relative.endswith("selection_tool.cpp") and name in ("menu", "m_menu", "ctxMenu"):
        return True
    if name == "aMenu":
        return "addMenus" in text and "ectionTool" in text
    last = None
    for match in re.finditer(r"(?<![\w])" + re.escape(name) + r"\s*=\s*([^;]*);", text[:at]):
        last = match.group(1)
    return bool(last) and bool(re.search(r"[sS]el(?:ection)?Tool|selTool", last)) and "GetMenu" in last


def read_file(path):
    return open(path, encoding="utf-8", errors="replace").read()


out = {}
for editor, patterns in CONTEXT.items():
    entries = []
    for pattern in patterns:
        for path in sorted(glob.glob(K + pattern)):
            text = read_file(path)
            names = named_sources(text)
            relative = path.replace("\\", "/").replace(K, "")
            for match in re.finditer(r"(\b[\w>.\-]*[mM]enu\w*)\s*(?:\.|->)\s*(AddItem|AddCheckItem|AddMenu|AddSeparator)\s*\(", text):
                end = balanced(text, match.end() - 1)
                args = split_args(text[match.end():end])
                line = text[: match.start()].count("\n") + 1
                kind = match.group(2)
                if kind == "AddSeparator":
                    entries.append({"file": relative, "line": line, "menu": match.group(1), "separator": True})
                    continue
                if not args:
                    continue
                first = args[0]
                condition = " ".join(" ".join(args[1:]).split())
                symbol = first if first in actions else None
                entry = {
                    "selection": selection_bound(text, match.group(1), match.start(), relative),
                    "file": relative,
                    "line": line,
                    "menu": match.group(1),
                    "action": actions.get(first),
                    "submenu": None if symbol or kind != "AddMenu" else first,
                    "condition": condition,
                    "types": sorted(tokens_of(condition, names)),
                }
                if symbol is None and kind != "AddMenu":
                    entry["expression"] = first
                entries.append(entry)
    handled = FRAME[editor]["handled"]
    files = FRAME[editor]["tool_files"]
    dropped = [entry for entry in entries if entry["file"] not in files or (entry.get("action") and entry["action"] not in handled)]
    entries = [entry for entry in entries if entry not in dropped]
    print(editor, "entries dropped, no tool of the frame holds the file or handles the action:", len(dropped), file=sys.stderr)
    out[editor] = {"entries": entries, "kinds": KINDS[editor]}

json.dump(out, open(OUT, "w", newline="\n"), indent=1, sort_keys=True)
for editor, value in out.items():
    items = [e for e in value["entries"] if e.get("action")]
    print(editor, "entries", len(value["entries"]), "actions", len(items), "with types", sum(1 for e in items if e["types"]), file=sys.stderr)
