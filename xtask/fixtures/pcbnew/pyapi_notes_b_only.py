import os

HERE = os.path.dirname(os.path.abspath(__file__))
lines = open(os.path.join(HERE, "calls.py"), encoding="utf-8").read().splitlines(True)
header = next(index for index, line in enumerate(lines) if line.startswith("FOOTPRINT_GETTERS = ["))
first = next(index for index, line in enumerate(lines) if line.startswith("VALUE_CLASSES = {"))
last = next(index for index, line in enumerate(lines) if line.startswith("ZONE_FILLER_BOARDS = []"))
exec(compile("".join(lines[:header]), "calls.py", "exec"))
exec(compile("".join(lines[first:last]), "calls.py", "exec"))
lane_calls = os.path.join(HERE, "pyapi_notes_b_calls.py")
exec(compile(open(lane_calls, encoding="utf-8").read(), lane_calls, "exec"), dict(globals()))
print("DONE", len(results), flush=True)
