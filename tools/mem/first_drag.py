#!/usr/bin/env python3
"""UI-thread frame times of footprint drags in a headless kelvin-app (no window).

Usage: first_drag.py <kelvin-app> <project folder> <scratch folder>

Needs the same environment as any run of the app (the variable that points at the KiCad install, stock data, KELVIN_OFFLINE=1).
Five moves of the footprint with the most pads: right after the open; with the move key 20 ms
after a placement; with the move key 3 s after
a placement; with the move key 15 s after one (the courtyard session is dropped after 10 s idle),
both with the pointer at rest; and 12 s after one, the pointer moved first (hover warm-up).
"""
import json
import os
import shutil
import subprocess
import sys

WINDOWS = [
    ("drag after open", 0.99, 2.4),
    ("move key 3 s after a placement, pointer at rest", 5.49, 6.9),
    ("move key 20 ms after a placement", 7.09, 7.9),
    ("move key 15 s after a placement, pointer at rest", 21.99, 23.4),
    ("move key 12 s after a placement, pointer moved first", 35.99, 37.4),
    ("first placement", 2.49, 3.5),
    ("last placement", 37.49, 38.5),
    ("idle", 12.0, 16.0),
]


def drag(start, x0, y0, x1, y1, steps=60):
    return [{"t": round(start + k / 60, 4), "type": "move", "x": x0 + (x1 - x0) * k / steps, "y": y0 + (y1 - y0) * k / steps} for k in range(1, steps + 1)]


def script():
    key = lambda t: {"t": t, "type": "type", "text": "m"}
    click = lambda t, x, y: {"t": t, "type": "click", "x": x, "y": y}
    events = drag(1.0, 700, 450, 760, 480) + [click(2.5, 760, 480)]
    events += [key(5.5)] + drag(5.6, 760, 480, 700, 450) + [click(7.0, 700, 450)]
    events += [key(7.1)] + drag(7.117, 700, 450, 730, 465, 30) + [click(8.0, 730, 465)]
    events += [key(22.0)] + drag(22.1, 700, 450, 760, 480) + [click(23.5, 760, 480)]
    events += drag(35.0, 760, 480, 762, 482, 6) + [key(36.0)] + drag(36.1, 762, 482, 700, 450) + [click(37.5, 700, 450)]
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
        subprocess.run([app, project, "--scene", "bench-drag", "--script", script_file, "--trace", trace, "--size", "1440x900", "--scale", "2", "--fps", "60", "--realtime", "--duration", "40"], stdout=out, stderr=out, check=True)
    frames = []
    with open(trace) as lines:
        for line in lines:
            record = json.loads(line)
            ms = cpu_ms(record)
            if ms is not None and "t" in record:
                frames.append((record["t"] / 1000.0, ms))
    with open(log) as lines:
        for line in lines:
            if "board lookups" in line or "first full frame" in line:
                print(line.rstrip())
    for name, start, end in WINDOWS:
        inside = [ms for t, ms in frames if start <= t < end]
        ordered = sorted(inside)
        print(f"{name}: frames {len(inside)} first {inside[0]:.1f} p50 {ordered[len(ordered) // 2]:.1f} p95 {ordered[int((len(ordered) - 1) * 0.95)]:.1f} max {ordered[-1]:.1f} ms")


if __name__ == "__main__":
    main(*sys.argv[1:4])
