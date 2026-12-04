import json
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(__file__))
import gestures
import measure

names = sys.argv[1:] or list(gestures.ALL)
out = os.environ.get("OUT", os.path.expanduser("~/kelvin-build/tmp-smooth/m"))
results = []
for name in names:
    make, scene = gestures.ALL[name]
    shift = float(os.environ.get("SHIFT", "0"))
    script = [dict(e, t=e["t"] + shift) for e in make()]
    load = os.getloadavg()[0]
    r = measure.run(name, script, extra=os.environ.get("EXTRA", "").split(), scene=scene, tail=2.0, out_dir=out)
    r["load"] = round(load, 1)
    measure.show(r)
    print(f"   load average at start {load:.1f}")
    results.append(r)
with open(os.path.join(out, "results.json"), "a") as f:
    for r in results:
        f.write(json.dumps(r) + "\n")
