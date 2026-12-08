#!/usr/bin/env python3
"""Bytes and pixels of what Rune releases at rest, in a headless kelvin-app (no window).

Usage: rest_surfaces.py <kelvin-app> <project folder> <scratch folder>

Needs the same environment as any run of the app (the variable that points at the KiCad install, stock data, KELVIN_OFFLINE=1).
Two runs with the same pointer script, one with the `rune:rest` mark, which gives back what a
window gives back after 10 s without a frame. Prints the bytes released, the frames of the two
runs that differ, and the UI thread time of the frames that follow the rest.
"""
import filecmp
import json
import os
import shutil
import subprocess
import sys

REST_AT, MOVE_AT, END = 12.0, 13.0, 15.0


def script(rest):
    moves = [{"t": round(1.0 + k / 60, 4), "type": "move", "x": 700 + k, "y": 450 + k / 2} for k in range(1, 61)]
    after = [{"t": round(MOVE_AT + k / 60, 4), "type": "move", "x": 760 - k, "y": 480 - k / 2} for k in range(1, 61)]
    mark = [{"t": REST_AT, "type": "mark", "name": "rune:rest"}] if rest else []
    return moves + mark + after


def run(app, project, folder, rest, extra):
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, "script.json"), "w") as out:
        json.dump(script(rest), out)
    with open(os.path.join(folder, "run.log"), "w") as log:
        subprocess.run([app, project, "--scene", "board-page-fit", "--script", os.path.join(folder, "script.json"), "--size", "1440x900", "--scale", "2", "--fps", "60", "--realtime", "--duration", str(END), *extra], stdout=log, stderr=log, check=True)
    with open(os.path.join(folder, "run.log")) as log:
        return log.read()


def main(app, project_folder, scratch):
    shutil.rmtree(scratch, ignore_errors=True)
    board = os.path.join(scratch, "board")
    shutil.copytree(project_folder, board)
    for folder, _, _ in os.walk(board):
        os.chmod(folder, 0o755)
    project = next(os.path.join(board, name) for name in os.listdir(board) if name.endswith(".kicad_pro"))
    for name, rest in (("kept", False), ("rested", True)):
        folder = os.path.join(scratch, name)
        log = run(app, project, folder, rest, ["--out", os.path.join(folder, "frames"), "--every", "6"])
        print(name, *[line for line in log.splitlines() if line.startswith("rune: rest released")], sep=": ")
    kept, rested = (os.path.join(scratch, name, "frames") for name in ("kept", "rested"))
    names = sorted(name for name in os.listdir(kept) if name.endswith(".png"))
    after = [name for name in names if int("".join(filter(str.isdigit, name))) > REST_AT * 60]
    differ = [name for name in names if not filecmp.cmp(os.path.join(kept, name), os.path.join(rested, name), shallow=False)]
    print(f"frames compared {len(names)} ({len(after)} after the rest), differing {len(differ)}: {differ[:6]}")
    for name, rest in (("kept-timed", False), ("rested-timed", True)):
        folder = os.path.join(scratch, name)
        trace = os.path.join(folder, "trace.jsonl")
        run(app, project, folder, rest, ["--trace", trace])
        frames = []
        with open(trace) as lines:
            for line in lines:
                record = json.loads(line)
                found = find(record, "cpu_ms")
                if found is not None and "t" in record:
                    frames.append((record["t"] / 1000.0, found))
        for label, start, end in (("first frame after the rest mark", REST_AT, REST_AT + 0.001), ("12.0 to 13.0 s", REST_AT, MOVE_AT), ("pointer moving, 13 to 14 s", MOVE_AT, MOVE_AT + 1.0)):
            inside = [ms for t, ms in frames if start - 0.001 <= t < end]
            print(f"{name}: {label}: frames {len(inside)} first {inside[0]:.1f} max {max(inside):.1f} ms")


def find(record, key):
    if isinstance(record, dict):
        if key in record:
            return record[key]
        for value in record.values():
            found = find(value, key)
            if found is not None:
                return found
    return None


if __name__ == "__main__":
    main(*sys.argv[1:4])
