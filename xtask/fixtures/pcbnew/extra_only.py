import os

HERE = os.path.dirname(os.path.abspath(__file__))
PRELUDE_RANGES = ((0, 143), (638, 672), (758, 775))
lines = open(os.path.join(HERE, "calls.py"), encoding="utf-8").read().splitlines(True)
exec(compile("".join("".join(lines[start:end]) + "\n" for start, end in PRELUDE_RANGES), "calls.py", "exec"))
exec(compile(open(os.path.join(HERE, "extra_calls.py"), encoding="utf-8").read(), "extra_calls.py", "exec"))
print("DONE", len(results), flush=True)
