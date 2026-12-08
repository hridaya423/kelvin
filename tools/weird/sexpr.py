class Sym(str):
    pass


class Raw(str):
    pass


YES = Sym("yes")
NO = Sym("no")


def number(value):
    text = f"{value:.6f}".rstrip("0").rstrip(".")
    return "0" if text in ("-0", "") else text


def quote(text):
    escaped = text.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\r", "\\r")
    return f'"{escaped}"'


def atom(value):
    if isinstance(value, Raw):
        return str(value)
    if isinstance(value, Sym):
        return str(value)
    if isinstance(value, str):
        return quote(value)
    if isinstance(value, bool):
        return "yes" if value else "no"
    if isinstance(value, int):
        return str(value)
    return number(value)


def dump(node, depth=0, out=None):
    top = out is None
    if top:
        out = []
    pad = "\t" * depth
    if isinstance(node, Raw):
        out.append(pad + node)
        return "\n".join(out) + "\n" if top else None
    head, *rest = node
    line = [pad, "(", str(head)]
    nested = False
    for item in rest:
        if item is None:
            continue
        if isinstance(item, (list, tuple, Raw)) and not (isinstance(item, Raw) and not item.startswith("(")):
            if not nested:
                out.append("".join(line))
                nested = True
            dump(item, depth + 1, out)
        elif nested:
            out.append("\t" * (depth + 1) + atom(item))
        else:
            line.append(" " + atom(item))
    if nested:
        out.append(pad + ")")
    else:
        out.append("".join(line) + ")")
    if top:
        return "\n".join(out) + "\n"
    return None
