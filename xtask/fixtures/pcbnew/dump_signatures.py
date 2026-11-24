import json
import re
import sys

import pcbnew

CLASSES = ("SHAPE_ARC", "SHAPE_LINE_CHAIN_BASE", "SHAPE_SIMPLE", "SHAPE_LINE_CHAIN", "SHAPE_POLY_SET")
P = pcbnew.VECTOR2I
BAD = object()


def make_arc():
    board = pcbnew.BOARD()
    arc = pcbnew.PCB_ARC(board)
    arc.SetStart(P(0, 0))
    arc.SetMid(P(5000000, 5000000))
    arc.SetEnd(P(10000000, 0))
    return arc.GetEffectiveShape().Cast()


def make_chain():
    return pcbnew.SHAPE_LINE_CHAIN([P(0, 0), P(100, 0), P(100, 100)], True)


def make_poly():
    poly = pcbnew.SHAPE_POLY_SET()
    poly.NewOutline()
    for x, y in ((0, 0), (100, 0), (100, 100)):
        poly.Append(x, y)
    return poly


FILLERS = {
    "int": lambda: 1,
    "unsigned int": lambda: 1,
    "int const": lambda: 1,
    "size_t": lambda: 1,
    "double": lambda: 1.0,
    "bool": lambda: True,
    "VECTOR2I": lambda: P(1, 1),
    "SEG": lambda: pcbnew.SEG(P(0, 0), P(10, 10)),
    "EDA_ANGLE": lambda: pcbnew.EDA_ANGLE(10, pcbnew.DEGREES_T),
    "SHAPE_LINE_CHAIN": make_chain,
    "SHAPE_POLY_SET": make_poly,
    "SHAPE_ARC": make_arc,
    "SHAPE": make_chain,
    "ERROR_LOC": lambda: 0,
    "CORNER_STRATEGY": lambda: 0,
    "FLIP_DIRECTION": lambda: 0,
    "int *": lambda: None,
    "VECTOR_VECTOR2I": pcbnew.VECTOR_VECTOR2I,
    "BOX2I": lambda: pcbnew.BOX2I(P(0, 0), P(10, 10)),
    "SHAPE_CIRCLE": lambda: pcbnew.SHAPE_CIRCLE(P(0, 0), 10),
    "SHAPE_RECT": lambda: pcbnew.SHAPE_RECT(0, 0, 10, 10),
}
INSTANCES = {
    "SHAPE_ARC": make_arc,
    "SHAPE_LINE_CHAIN_BASE": lambda: pcbnew.SHAPE_SIMPLE(),
    "SHAPE_SIMPLE": pcbnew.SHAPE_SIMPLE,
    "SHAPE_LINE_CHAIN": make_chain,
    "SHAPE_POLY_SET": make_poly,
}


def split_params(text):
    parts, depth, current = [], 0, ""
    for character in text:
        if character in "<({":
            depth += 1
        elif character in ">)}":
            depth -= 1
        if character == "," and depth == 0:
            parts.append(current.strip())
            current = ""
        else:
            current += character
    if current.strip():
        parts.append(current.strip())
    return parts


def parse_overloads(doc):
    overloads = []
    for line in doc.strip().splitlines():
        found = re.match(r"\s*(\w+)\((.*?)\)\s*(->.*)?$", line.strip())
        if not found:
            continue
        params = split_params(found.group(2))
        if not params or not params[0].endswith("self"):
            return None
        overloads.append([[parameter.split("=")[0].rsplit(" ", 1)[0].strip(), "=" in parameter] for parameter in params[1:]])
    return overloads


def message(function, arguments):
    try:
        function(*arguments)
    except Exception as error:
        return [type(error).__name__, str(error)]
    return None


table = {}
for name in CLASSES:
    klass = getattr(pcbnew, name)
    entries = {}
    for method in sorted(dir(klass)):
        if method.startswith("_") or not callable(getattr(klass, method)):
            continue
        overloads = parse_overloads(getattr(klass, method).__doc__ or "")
        if not overloads:
            continue
        maximum = max(len(parameters) for parameters in overloads)
        common, prefixes = None, {}
        for count in range(0, maximum + 3):
            result = message(getattr(INSTANCES[name](), method), [BAD] * count)
            if result and "Wrong number or type of arguments" in result[1]:
                cut = result[1].index("Wrong number or type of arguments")
                common = result[1][cut:]
                prefixes[str(count)] = result[1][:cut].replace("Additional information:\n", "")
        if len(overloads) == 1:
            kinds = []
            for position, (kind, _) in enumerate(overloads[0]):
                arguments = []
                for other, (other_kind, _) in enumerate(overloads[0][: position + 1]):
                    if other == position:
                        arguments.append(BAD)
                    elif other_kind in FILLERS:
                        arguments.append(FILLERS[other_kind]())
                    else:
                        arguments = None
                        break
                found = None
                if arguments is not None:
                    result = message(getattr(INSTANCES[name](), method), arguments)
                    found = result and re.search(r"argument %d of type '(.*?)'" % (position + 2), result[1])
                kinds.append(found.group(1) if found else kind)
            entries[method] = {"types": kinds, "common": common}
        else:
            entries[method] = {"overloads": [[kind for kind, _ in parameters] for parameters in overloads], "defaults": [sum(1 for _, has_default in parameters if has_default) for parameters in overloads], "common": common, "prefixes": prefixes}
    table[name] = entries
json.dump(table, open(sys.argv[1], "w", encoding="utf-8"), indent=0, sort_keys=True)
print("signatures", sum(len(entries) for entries in table.values()))
