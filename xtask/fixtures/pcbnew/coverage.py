import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.normpath(os.path.join(HERE, "..", "..", "..", "crates", "api", "python")))

import pcbnew

surface = json.load(open(os.path.join(HERE, "surface.json")))


def inherited(name, classes):
    names = set()
    pending = [name]
    while pending:
        current = pending.pop()
        if current in classes:
            names.update(classes[current]["members"])
            pending.extend(classes[current]["bases"])
    return names


ASSERT_CALLS = [
    ("ActionPlugin.register() and ActionPlugin.deregister()", "headless, `action_plugin.cpp:163` asserts `PgmOrNull()` in `register_action()`; `calls.py` runs no registration and no plugin module that registers an action; `GetPluginPath()` needs `register()`, so it is not in the call list"),
    ("PCB_VIA.GetWidth()", "called without a layer, `pcb_track.cpp:387` asserts `PCB_VIA::GetWidth called without a layer argument`; the call list uses `GetWidth(F_Cu)`"),
    ("GetStroke() and SetStroke() of every class other than PCB_SHAPE", "`board_item.cpp:154` asserts `GetStroke() not defined by <class>`; `pyapi_read_calls.py` calls `GetStroke` on shapes only"),
    ("PCB_SHAPE.GetCorners() on a segment", "`pcb_shape.cpp:491` asserts `PCB_SHAPE::GetCorners: unimplemented for S_SEGMENT`; `read_calls.py` skips the member"),
]

NOT_PROVIDED = [
    ("PLOT_CONTROLLER with a format other than Gerber", "raises `NotImplementedError`: the package plots a Gerber layer through `kelvin pcb export gerbers`; PDF, SVG, DXF and PostScript need the other `pcb export` commands"),
    ("PLOT_CONTROLLER.PlotLayers with more than one layer, `GetPlotter()`", "raise `NotImplementedError`: Gerber has one layer for each file; the package has no PLOTTER object"),
    ("GERBER_WRITER without `SetFormat`", "KiCad writes 4.4 coordinates by default; `kelvin pcb export drill` writes 5 or 6 digits only; the package raises `NotImplementedError` until `SetFormat(5)` or `SetFormat(6)`"),
    ("EXCELLON_WRITER and GERBER_WRITER with an offset other than zero", "raise `NotImplementedError`: the export command knows the absolute and the plot origin only"),
]

rows = []
total_present = total_members = 0
classes_present = 0
for name, entry in sorted(surface["classes"].items()):
    members = set(entry["members"])
    value = getattr(pcbnew, name, None)
    if value is None:
        rows.append((name, 0, len(members), "class absent"))
        total_members += len(members)
        continue
    classes_present += 1
    present = {member for member in members if hasattr(value, member)}
    total_present += len(present)
    total_members += len(members)
    rows.append((name, len(present), len(members), ", ".join(sorted(members - present))))
for name in surface["functions"]:
    total_members += 1
    if hasattr(pcbnew, name):
        total_present += 1
functions_present = sum(1 for name in surface["functions"] if hasattr(pcbnew, name))
integers_present = sum(1 for name in surface["integers"] if hasattr(pcbnew, name))
detail = True
print("| class | present | in KiCad | not yet present |")
print("| --- | --- | --- | --- |")
for name, present, total, missing in rows:
    if present == total and not detail:
        print(f"| {name} | {present} | {total} | none |")
    else:
        print(f"| {name} | {present} | {total} | {missing if detail else str(total - present) + ' methods'} |")
constants_missing = sorted(name for name in surface.get("constants", {}) if not hasattr(pcbnew, name))
hierarchy = []
for name, entry in sorted(surface["classes"].items()):
    value = getattr(pcbnew, name, None)
    if value is None:
        continue
    wanted = {base for base in entry["bases"] if base != "object"}
    have = {klass.__name__ for klass in value.__mro__}
    lacking = sorted(wanted - have)
    if lacking:
        hierarchy.append(f"{name} lacks the base {', '.join(lacking)}")
print()
print("Names of KiCad's `dir(pcbnew)` that the package lacks:")
print(f"- classes ({len(surface['classes']) - classes_present}): " + ", ".join(sorted(name for name in surface["classes"] if not hasattr(pcbnew, name))))
print(f"- functions ({len(surface['functions']) - functions_present}): " + ", ".join(sorted(name for name in surface["functions"] if not hasattr(pcbnew, name))))
print(f"- constants other than integers ({len(constants_missing)}): " + ", ".join(constants_missing))
print(f"- base classes that a present class lacks ({len(hierarchy)}): " + "; ".join(hierarchy))
print()
print(f"coverage: classes {classes_present} of {len(surface['classes'])}, class members {total_present - functions_present} of {total_members - len(surface['functions'])}, functions {functions_present} of {len(surface['functions'])}, integers {integers_present} of {len(surface['integers'])}")

print()
print("Calls that open an assert dialog in KiCad (a modal wx dialog that freezes a headless Python; `calls.py` and `read_calls.py` hold none of them):")
for call, reason in ASSERT_CALLS:
    print(f"- `{call}`: {reason}")

print()
print("Calls that the package does not provide, with the reason (each raises `NotImplementedError`):")
for call, reason in NOT_PROVIDED:
    print(f"- {call}: {reason}")
