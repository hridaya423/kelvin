import random

from board import effects, project, stroke, xy
from sexpr import NO, YES, Sym, dump

SCH_VERSION = 20260306
LIB_VERSION = 20251024


def prop(name, value, at=(0, 0), angle=0, hide=False):
    return ["property", name, value, ["at", at[0], at[1], angle], ["hide", YES] if hide else None,
            ["show_name", NO], ["do_not_autoplace", NO], effects((1.27, 1.27), None)]


def pin(number, name, at, angle=0, length=2.54, kind="passive", shape="line", hide=False, extra=()):
    return ["pin", Sym(kind), Sym(shape), ["at", at[0], at[1], angle], ["length", length],
            ["hide", YES] if hide else None, ["name", name, effects((1.27, 1.27), None)],
            ["number", number, effects((1.27, 1.27), None)], *extra]


def lib_symbol(name, pins, ref="U", power=None, graphics=(), units=None, extra=()):
    short = name.split(":", 1)[-1]
    node = ["symbol", name, ["power", Sym(power)] if power else None, ["exclude_from_sim", NO], ["in_bom", YES],
            ["on_board", YES], *extra, prop("Reference", ref), prop("Value", short), prop("Footprint", "", hide=True),
            prop("Datasheet", "", hide=True), prop("Description", "", hide=True)]
    if units is None:
        node.append(["symbol", f"{short}_0_1", *graphics] if graphics else None)
        node.append(["symbol", f"{short}_1_1", *pins])
    else:
        for (unit, style), unit_pins in units.items():
            node.append(["symbol", f"{short}_{unit}_{style}", *unit_pins])
    return node


def box(x0=-2.54, y0=2.54, x1=2.54, y1=-2.54):
    return ["rectangle", ["start", x0, y0], ["end", x1, y1], stroke(0.254, "default"),
            ["fill", ["type", Sym("background")]]]


RESISTOR = lib_symbol("w:R", [pin("1", "~", (0, 3.81), 270, 1.27), pin("2", "~", (0, -3.81), 90, 1.27)], "R",
                      graphics=[box(-1.016, 2.54, 1.016, -2.54)])
VCC = lib_symbol("w:VCC", [pin("1", "VCC", (0, 0), 90, 0, "power_in", hide=True)], "#PWR", power="global")
GND = lib_symbol("w:GND", [pin("1", "GND", (0, 0), 270, 0, "power_in", hide=True)], "#PWR", power="global")
PWR_FLAG = lib_symbol("w:PWR_FLAG", [pin("1", "pwr", (0, 0), 90, 0, "power_out")], "#FLG", power="global")
STANDARD = {"w:R": RESISTOR, "w:VCC": VCC, "w:GND": GND, "w:PWR_FLAG": PWR_FLAG}


class Sheet:
    def __init__(self, seed, name):
        self.rng = random.Random(seed)
        self.uuid = self.uid()
        self.items = []
        self.libs = {}
        self.name = name
        self.paper = "A4"
        self.root_instances = True
        self.version = SCH_VERSION

    def uid(self):
        h = f"{self.rng.getrandbits(128):032x}"
        return f"{h[:8]}-{h[8:12]}-4{h[13:16]}-8{h[17:20]}-{h[20:]}"

    def add(self, node):
        self.items.append(node)
        return node

    def lib(self, node):
        self.libs[node[1]] = node

    def symbol(self, lib_id, ref, at, angle=0, unit=1, mirror=None, value=None, pins=(), paths=None, project_name=None,
               uid=None, extra=(), body_style=1, flags=None):
        if lib_id in STANDARD:
            self.libs.setdefault(lib_id, STANDARD[lib_id])
        paths = paths if paths is not None else [(f"/{self.uuid}", ref, unit)]
        short = lib_id.split(":", 1)[-1]
        flags = flags or {}
        node = ["symbol", ["lib_id", lib_id], ["at", at[0], at[1], angle], ["mirror", Sym(mirror)] if mirror else None,
                ["unit", unit], ["body_style", body_style], ["exclude_from_sim", Sym(flags.get("sim", "no"))],
                ["in_bom", Sym(flags.get("bom", "yes"))], ["on_board", Sym(flags.get("board", "yes"))],
                ["dnp", Sym(flags.get("dnp", "no"))], ["uuid", uid or self.uid()],
                prop("Reference", ref, (at[0] + 2.54, at[1] - 1.27)),
                prop("Value", value if value is not None else short, (at[0] + 2.54, at[1] + 1.27)),
                prop("Footprint", "", at, hide=True), prop("Datasheet", "", at, hide=True),
                prop("Description", "", at, hide=True), *extra]
        node += [["pin", number, ["uuid", self.uid()]] for number in pins]
        node.append(["instances", ["project", project_name or self.name,
                                   *[["path", path, ["reference", r], ["unit", u]] for path, r, u in paths]]])
        return self.add(node)

    def wire(self, a, c, kind="wire"):
        return self.add([kind, ["pts", ["xy", *a], ["xy", *c]], stroke(0, "default"), ["uuid", self.uid()]])

    def bus(self, a, c):
        return self.wire(a, c, "bus")

    def bus_entry(self, at, size=(2.54, 2.54)):
        return self.add(["bus_entry", ["at", *at], ["size", *size], stroke(0, "default"), ["uuid", self.uid()]])

    def junction(self, at, diameter=0):
        return self.add(["junction", ["at", *at], ["diameter", diameter], ["color", 0, 0, 0, 0], ["uuid", self.uid()]])

    def no_connect(self, at):
        return self.add(["no_connect", ["at", *at], ["uuid", self.uid()]])

    def label(self, text, at, angle=0, kind="label", shape=None):
        return self.add([kind, text, ["shape", Sym(shape or "input")] if kind != "label" else None,
                         ["at", at[0], at[1], angle], effects((1.27, 1.27), None, justify=("left", "bottom")),
                         ["uuid", self.uid()]])

    def global_label(self, text, at, angle=0, shape="input"):
        return self.label(text, at, angle, "global_label", shape)

    def hier_label(self, text, at, angle=0, shape="input"):
        return self.label(text, at, angle, "hierarchical_label", shape)

    def netclass_flag(self, at, fields):
        return self.add(["netclass_flag", "", ["length", 2.54], ["shape", Sym("round")], ["at", at[0], at[1], 0],
                         effects((1.27, 1.27), None, justify=("left", "bottom")), ["uuid", self.uid()],
                         *[prop(n, v, at) for n, v in fields]])

    def text(self, content, at, angle=0, **kw):
        return self.add(["text", content, ["exclude_from_sim", NO], ["at", at[0], at[1], angle],
                         effects((1.27, 1.27), None, justify=("left", "bottom"), **kw), ["uuid", self.uid()]])

    def text_box(self, content, at, size, angle=0):
        return self.add(["text_box", content, ["exclude_from_sim", NO], ["at", at[0], at[1], angle], ["size", *size],
                         ["margins", 0.95, 0.95, 0.95, 0.95], stroke(0, "default"),
                         ["fill", ["type", Sym("none")]], effects((1.27, 1.27), None, justify=("left", "top")),
                         ["uuid", self.uid()]])

    def sheet(self, name, filename, at, size=(20, 15), pins=(), paths=None, page="2", uid=None):
        uid = uid or self.uid()
        paths = paths if paths is not None else [(f"/{self.uuid}", page)]
        node = ["sheet", ["at", *at], ["size", *size], ["exclude_from_sim", NO], ["in_bom", YES], ["on_board", YES],
                ["dnp", NO], stroke(0.1524, "solid"), ["fill", ["color", 0, 0, 0, 0]], ["uuid", uid],
                prop("Sheetname", name, (at[0], at[1] - 0.5)),
                prop("Sheetfile", filename, (at[0], at[1] + size[1] + 0.5))]
        node += [["pin", n, Sym(shape), ["at", x, y, a], ["uuid", self.uid()], effects((1.27, 1.27), None)]
                 for n, shape, x, y, a in pins]
        node.append(["instances", ["project", self.name, *[["path", p, ["page", pg]] for p, pg in paths]]])
        self.add(node)
        return uid

    def dump(self, extra=()):
        root = ["kicad_sch", ["version", self.version], ["generator", "eeschema"], ["generator_version", "10.0"],
                ["uuid", self.uuid], ["paper", self.paper], ["lib_symbols", *self.libs.values()], *self.items]
        if self.root_instances:
            root.append(["sheet_instances", ["path", "/", ["page", "1"]]])
        root += [*extra, ["embedded_fonts", NO]]
        return dump(root)


def sch_project(name, extra=None):
    return project(name, extra)


def library(symbols, version=LIB_VERSION):
    return dump(["kicad_symbol_lib", ["version", version], ["generator", "kicad_symbol_editor"],
                 ["generator_version", "10.0"], *symbols])
