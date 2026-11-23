import inspect
import json
import sys

import pcbnew


def own_names(cls):
    return sorted(name for name in vars(cls) if not (name.startswith("__") and name.endswith("__")) and name not in ("this", "thisown"))


surface = {"version": pcbnew.Version(), "classes": {}, "functions": [], "integers": {}, "other": [], "constants": {}}
for name in sorted(dir(pcbnew)):
    value = getattr(pcbnew, name)
    if name.startswith("__"):
        continue
    if inspect.isclass(value):
        if getattr(value, "__module__", "") not in ("pcbnew", "_pcbnew") and not getattr(value, "__module__", "").startswith("pcbnew"):
            continue
        members = own_names(value)
        docs = {}
        for member in members:
            doc = getattr(vars(value)[member], "__doc__", None)
            if doc:
                docs[member] = doc.strip()[:600]
        surface["classes"][name] = {"bases": [base.__name__ for base in value.__bases__], "members": members, "docs": docs}
    elif inspect.isroutine(value):
        surface["functions"].append(name)
    elif isinstance(value, bool):
        surface["other"].append(name)
        surface["constants"][name] = ["bool", repr(value)]
    elif isinstance(value, int):
        surface["integers"][name] = int(value)
    else:
        surface["other"].append(name)
        if isinstance(value, float):
            surface["constants"][name] = ["float", repr(value)]
        elif isinstance(value, str):
            surface["constants"][name] = ["str", repr(value)]
        elif type(value).__name__ == "EDA_ANGLE":
            surface["constants"][name] = ["EDA_ANGLE", repr(value.AsDegrees())]
json.dump(surface, open(sys.argv[1], "w"), indent=0, sort_keys=True)
print(len(surface["classes"]), len(surface["functions"]), len(surface["integers"]))
