import json
import re
import sys

KICAD = sys.argv[1] if len(sys.argv) > 1 else "docs/parity/kicad-context.json"
KELVIN = sys.argv[2] if len(sys.argv) > 2 else "D:/kelvin/output-hold/kelvin-context.json"
OUT = sys.argv[3] if len(sys.argv) > 3 else "D:/kelvin/output-hold/reach-context.md"

kicad = json.load(open(KICAD, encoding="utf-8"))
kelvin = json.load(open(KELVIN, encoding="utf-8"))

KELVIN_KINDS = {
    "board": {
        "Footprint": ["footprint"],
        "Pad": [],
        "Track": ["segment", "arc"],
        "Via": ["via"],
        "Zone": ["zone"],
        "Graphic shape": ["gr_line"],
        "Text": ["gr_text"],
        "Dimension": [],
        "Group": [],
    },
    "schematic": {
        "Symbol": ["symbol"],
        "Wire or bus": ["wire"],
        "Label": ["label"],
        "Sheet": ["sheet"],
        "Junction": ["junction"],
        "Text": ["text"],
        "Field": [],
        "Graphic shape": ["polyline"],
    },
    "footprint": {},
    "symbol": {},
}

MAIN = re.compile(r"^(menu|selToolMenu|ctxMenu|conditionalMenu|m_menu|m_selectionMenu)$|ToolMenu$")


def shown(entry, kind_tokens):
    types = entry.get("types", [])
    return not types or any(token in types for token in kind_tokens)


def ids_in_order(lines):
    ids = []
    for line in lines:
        match = re.search(r"\[([^\]]*)\]", line)
        if match and match.group(1) and match.group(1) != "cancel tool":
            ids.extend(match.group(1).split())
    return ids


def source_ids(entries, tokens, main_only):
    found = []
    for entry in entries:
        if entry.get("separator") or not entry.get("action"):
            continue
        if main_only and not entry.get("selection"):
            continue
        if shown(entry, tokens):
            found.append(entry["action"])
    seen = set()
    return [i for i in found if not (i in seen or seen.add(i))]


lines = ["", "# Context menus by item kind", ""]
lines += [
    "KiCad side: `xtask/src/context_reach.py` reads every `AddItem`, `AddCheckItem` and `AddMenu` of a menu object in the tool files of the editor, in source order, with the condition text and the type tokens that the condition names (directly or through a named condition of the same file). An entry shows for an item kind when it names no type or the type of the kind. KiCad builds the real menu from these conditions at run time, in the order of the tool registration; the source order of one file is exact, the order across files is not proven.",
    "",
    "Kelvin side: `shell::menu_reach_tests::write_the_context_menus_of_kelvin_by_item_kind` loads the pic_programmer project, selects one item of each kind and lists `palette::menu::rows`. Kinds that the project does not hold are not probed.",
    "",
    "Run: `python xtask/src/context_reach.py`, then the ignored test, then `python xtask/src/context_reach_md.py`.",
    "",
]
summary = []
for editor in ["board", "schematic", "footprint", "symbol"]:
    entries = kicad[editor]["entries"]
    kinds = kicad[editor]["kinds"]
    lines += [f"## {editor}", ""]
    for kind, tokens in kinds.items():
        main = source_ids(entries, tokens, True)
        everything = source_ids(entries, tokens, False)
        lines += [f"### {editor}: {kind}", "", f"KiCad, main context menu object, {len(main)} actions in source order:", ""]
        lines += ["```", *main, "```", ""]
        lines += [f"KiCad, all menu objects (submenus included), {len(everything)} actions.", ""]
        kelvin_kinds = KELVIN_KINDS.get(editor, {}).get(kind, [])
        mine = None
        for name in kelvin_kinds:
            if name in kelvin.get(editor, {}):
                mine = kelvin[editor][name]
                lines += [f"Kelvin, item `{name}`:", "", "```", *mine[:80], "```", ""]
                break
        if mine is None:
            lines += ["Kelvin: not probed (the project holds no item of this kind).", ""]
            summary.append((editor, kind, len(main), None, None, None))
            continue
        mine_ids = ids_in_order(mine)
        wanted = set(everything)
        missing = [i for i in main if i not in mine_ids]
        order_common = [i for i in mine_ids if i in main]
        order_ref = [i for i in main if i in mine_ids]
        same_order = order_common == order_ref
        summary.append((editor, kind, len(main), len(mine_ids), len(missing), same_order))
        lines += [f"Entries of KiCad's main menu that Kelvin's menu lacks: {len(missing)}", ""]
        if missing:
            lines += ["```", *missing, "```", ""]
        lines += [f"Order of the common entries equals KiCad's source order: {'yes' if same_order else 'no'}", ""]

table = ["", "## Summary", "", "| editor | kind | KiCad main-menu actions | Kelvin entries | missing in Kelvin | same order |", "| --- | --- | --- | --- | --- | --- |"]
for editor, kind, count, mine, missing, order in summary:
    table.append(f"| {editor} | {kind} | {count} | {'-' if mine is None else mine} | {'-' if missing is None else missing} | {'-' if order is None else ('yes' if order else 'no')} |")
lines = lines[:3] + table + lines[3:]
open(OUT, "w", encoding="utf-8", newline="\n").write("\n".join(lines) + "\n")
print("wrote", OUT, len(lines), "lines", file=sys.stderr)
for row in summary:
    print(row, file=sys.stderr)
