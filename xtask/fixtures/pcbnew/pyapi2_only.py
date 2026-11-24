import os

HERE = os.path.dirname(os.path.abspath(__file__))
lines = open(os.path.join(HERE, "calls.py"), encoding="utf-8").read().splitlines(True)


def first(prefix, start=0):
    return next(index for index in range(start, len(lines)) if lines[index].startswith(prefix))


hashing = first("import hashlib")
drawing = first("def draw_one")
ranges = ((0, first("FOOTPRINT_GETTERS = [")), (hashing, first("    return [len(lines), len(kept)", hashing) + 1), (drawing, first("MM = ", drawing) + 1))
exec(compile("".join("".join(lines[start:end]) + "\n" for start, end in ranges), "calls.py", "exec"))
import glob

for lane_calls in sorted(glob.glob(os.path.join(HERE, "pyapi2_*calls.py"))):
    if os.environ.get("KELVIN_PYAPI2_LANES", "") not in lane_calls:
        continue
    exec(compile(open(lane_calls, encoding="utf-8").read(), lane_calls, "exec"), dict(globals()))
print("DONE", len(results), flush=True)
