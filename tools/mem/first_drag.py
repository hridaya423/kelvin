#!/usr/bin/env python3
"""UI-thread frame times of footprint drags in a headless kelvin-app (no window).

Usage: first_drag.py <kelvin-app> <project folder> <scratch folder>

Needs the same environment as any run of the app (KICAD_CLI, stock data, KELVIN_OFFLINE=1).
Three moves of the footprint with the most pads: one right after the open, one with the move key
after an edit with the pointer at rest (no hover warm-up), one after the pointer moved first.
"""
import json
import os
import shutil
import subprocess
import sys

WINDOWS = [
    ("drag after open", 0.99, 2.4),
    ("first placement", 2.49, 3.5),
    ("first drag after an edit, pointer at rest", 14.99, 16.4),
    ("second placement", 16.49, 17.5),
    ("first drag after an edit, pointer moved first", 28.99, 30.4),
    ("third placement", 30.49, 31.5),
    ("idle", 10.0, 14.0),
]


def drag(start, x0, y0, x1, y1, steps=60):
    return [{"t": round(start + k / 60, 4), "type": "move", "x": x0 + (x1 - x0) * k / steps, "y": y0 + (y1 - y0) * k / steps} for k in range(1, steps + 1)]


def script():
    key = lambda t: {"t": t, "type": "type", "text": "m"}
    click = lambda t, x, y: {"t": t, "type": "click", "x": x, "y": y}
    events = drag(1.0, 700, 450, 760, 480) + [click(2.5, 760, 480)]
    events += [key(15.0)] + drag(15.1, 760, 480, 700, 450) + [click(16.5, 700, 450)]
    events += drag(28.0, 700, 450, 702, 452, 6) + [key(29.0)] + drag(29.1, 702, 452, 760, 480) + [click(30.5, 760, 480)]
    return events


def cpu_ms(record):
    if isinstance(record, dict):
        if "cpu_ms" in record:
            return record["cpu_ms"]
        for value in record.values():
            found = cpu_ms(value)
            if found is not None:
                return found
    return None


def main(app, project_folder, scratch):
    shutil.rmtree(scratch, ignore_errors=True)
    board = os.path.join(scratch, "board")
    shutil.copytree(project_folder, board)
    for folder, _, _ in os.walk(board):
        os.chmod(folder, 0o755)
    project = next(os.path.join(board, name) for name in os.listdir(board) if name.endswith(".kicad_pro"))
    script_file, trace, log = (os.path.join(scratch, name) for name in ("script.json", "trace.jsonl", "run.log"))
    with open(script_file, "w") as out:
        json.dump(script(), out)
    with open(log, "w") as out:
        subprocess.run([app, project, "--scene", "bench-drag", "--script", script_file, "--trace", trace, "--size", "1440x900", "--scale", "2", "--fps", "60", "--realtime", "--duration", "33"], stdout=out, stderr=out, check=True)
    frames = []
    with open(trace) as lines:
        for line in lines:
            record = json.loads(line)
            ms = cpu_ms(record)
            if ms is not None and "t" in record:
                frames.append((record["t"] / 1000.0, ms))
    for name, start, end in WINDOWS:
        inside = [ms for t, ms in frames if start <= t < end]
        ordered = sorted(inside)
        print(f"{name}: frames {len(inside)} first {inside[0]:.1f} p50 {ordered[len(ordered) // 2]:.1f} p95 {ordered[int((len(ordered) - 1) * 0.95)]:.1f} max {ordered[-1]:.1f} ms")


if __name__ == "__main__":
    main(*sys.argv[1:4])
