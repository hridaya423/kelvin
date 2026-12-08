from board import effects, pt, stroke, xy
from limits import small_footprint
from registry import board_case, file_case
from sch import Sheet, library, prop, sch_project
from sexpr import Sym

CU = ("*.Cu", "*.Mask")
SQUARE = [(10, 10), (60, 10), (60, 50), (10, 50)]
ARCS = [
    [(30, 30), (35, 30), (40, 30)], [(30, 30), (50, 30), (40, 30)], [(30, 30), (35, 35), (30, 30)],
    [(30, 30), (30, 30), (30, 30)], [(30, 30), (30, 30), (40, 30)], [(30, 30), (40, 30), (40, 30)],
    [(30.000001, 30), (30, 30.000001), (29.999999, 30)], [(30, 30), (35, 30.000001), (40, 30)],
    [(0, 30), (1000, 30.000002), (1500, 30)], [(30, 30), (30, 40), (30.000001, 30)],
    [(40, 30), (20.000000, 30.000001), (39.999999, 29.999999)],
]


def degenerate(name, **board_args):
    def wrap(fn):
        def full(b):
            b.outline()
            small_footprint(b)
            fn(b)
        board_case("degenerate", name, **board_args)(full)
        return fn
    return wrap


@degenerate("zero_tracks")
def zero_tracks(b):
    b.segment((20, 20), (20, 20), net="A")
    b.segment((19, 20), (19, 20), net="A")
    b.segment((19, 22), (40, 22), 0, net="A")
    b.segment((19, 24), (40, 24), 0.000001, net="A")
    b.segment((19, 26), (40, 26), -0.25, net="A")


@degenerate("zero_graphics")
def zero_graphics(b):
    for layer, y in (("F.SilkS", 30), ("F.Cu", 40), ("F.Mask", 50)):
        b.line((10, y), (30, y), layer, width=0)
        b.line((12, y), (12, y), layer)
        b.circle((40, y), (40, y), layer)
        b.circle((50, y), (53, y), layer, width=0)
        b.rect((55, y), (55, y), layer, fill="yes")
        b.poly([(60, y)], layer)
        b.poly([(61, y), (65, y)], layer, fill="yes")
        b.poly([(70, y), (75, y), (80, y)], layer, width=0, fill="yes")
        b.curve([(85, y), (85, y), (85, y), (85, y)], layer)


@degenerate("zero_pads_and_drills")
def zero_pads_and_drills(b):
    b.footprint("P1", (40, 40), pads=[
        b.pad("1", (0, 0), (0, 0), net="A"), b.pad("2", (3, 0), (0, 1), shape="oval", net="B"),
        b.pad("3", (6, 0), (1, 0), shape="circle"),
        b.pad("4", (9, 0), (0, 0), shape="roundrect", extra=[["roundrect_rratio", 0.25]]),
        b.pad("5", (12, 0), (1.5, 1.5), "thru_hole", "circle", CU, ["drill", 0], net="A"),
        b.pad("", (15, 0), (0, 0), "np_thru_hole", "circle", CU, ["drill", 0]),
        b.pad("6", (18, 0), (1, 1), "thru_hole", "circle", CU, ["drill", 2], net="A"),
        b.pad("7", (21, 0), (-1, 1), net="A")])
    for x, size, drill in ((50, 0.6, 0), (52, 0, 0), (54, 0, 0.3), (56, 0.3, 0.9)):
        b.via((x, 50), size=size, drill=drill, net="A")
    b.zone([[(35, 35), (65, 35), (65, 55), (35, 55)]], net="B")


@degenerate("zero_text")
def zero_text(b):
    b.gr_text("zero size", (30, 30), size=(0, 0))
    b.gr_text("zero thick", (30, 35), thickness=0)
    b.gr_text("tiny", (30, 40), size=(0.000001, 0.000001), thickness=0.000001)
    b.gr_text("", (30, 50))
    b.gr_text("neg", (30, 60), "F.Cu", size=(-1, -1), thickness=-0.1)
    b.text_box("box", (40, 40), (40, 40), margins=(20, 20, 20, 20))


@degenerate("arcs")
def arcs(b):
    for i, (a, m, c) in enumerate(ARCS):
        shift = lambda p: (p[0], p[1] + i * 3)
        for layer in ("F.SilkS", "F.Cu", "Dwgs.User"):
            b.arc(shift(a), shift(m), shift(c), layer, width=0.2)
        b.footprint(f"A{i}", (50, 50), graphics=[
            ["fp_arc", pt("start", a[0] - 30, a[1] - 30), pt("mid", m[0] - 30, m[1] - 30),
             pt("end", c[0] - 30, c[1] - 30), stroke(0.12), ["layer", "F.SilkS"], ["uuid", b.uid()]]])


def arc_boards(index, points):
    a, m, c = points

    @degenerate(f"arc_track_{index:02d}")
    def track(b):
        b.track_arc(a, m, c, net="A")
        b.segment(c, (c[0] + 5, c[1] + 5), net="A")
        b.zone([[(5, 5), (70, 5), (70, 70), (5, 70)]], net="B")

    @board_case("degenerate", f"arc_edge_{index:02d}")
    def edge(b):
        b.arc(a, m, c)
        b.line(c, (c[0], c[1] + 20))
        b.line((c[0], c[1] + 20), (a[0], a[1] + 20))
        b.line((a[0], a[1] + 20), a)
        small_footprint(b)
        raw = [["polygon", ["pts", ["arc", pt("start", *a), pt("mid", *m), pt("end", *c)],
                            ["xy", c[0], c[1] + 10], ["xy", a[0], a[1] + 10]]]]
        b.zone([], net="A", raw_outlines=raw)


for _index, _points in enumerate(ARCS):
    arc_boards(_index, _points)

OUTLINES = {
    "bowtie": [[(10, 10), (60, 50), (60, 10), (10, 50)]],
    "no_area": [[(10, 10), (60, 10), (10, 10)]],
    "collinear": [[(10, 10), (30, 30), (60, 60)]],
    "points_0": [[]],
    "points_1": [[(20, 20)]],
    "points_2": [[(20, 20), (40, 40)]],
    "hole_touching_outline": [SQUARE, [(10, 20), (30, 20), (30, 30), (10, 30)]],
    "hole_crossing": [SQUARE, [(50, 20), (80, 20), (80, 30), (50, 30)]],
    "hole_equal_outline": [SQUARE, SQUARE],
    "hole_empty": [SQUARE, []],
}


def zone_board(name, polygons):
    degenerate(f"zone_{name}")(lambda b: b.zone(polygons, net="A"))


for _name, _polygons in OUTLINES.items():
    zone_board(_name, _polygons)


@degenerate("zone_zero_settings")
def zone_zero_settings(b):
    b.zone([SQUARE], net="A", min_thickness=0, clearance=0, thermal_gap=0, bridge=0)


@degenerate("zone_hatch_zero_gap")
def zone_hatch_zero_gap(b):
    b.zone([SQUARE], net="A", fill_extra=[["mode", Sym("hatch")], ["hatch_thickness", 0], ["hatch_gap", 0]])


@degenerate("duplicate_uuids")
def duplicate_uuids(b):
    uid = "11111111-2222-4333-8444-555555555555"
    for i in range(5):
        b.segment((10, 10 + i), (30, 10 + i), net="A", uid=uid)
    for i in range(3):
        b.footprint("R1", (10 + i * 10, 20), uid=uid, pads=[b.pad("1", net="A")])
    b.group("g", [uid])


@degenerate("group_cycles")
def group_cycles(b):
    a, c, d = b.uid(), b.uid(), b.uid()
    b.group("self", [a], uid=a)
    b.group("one", [d], uid=c)
    b.group("two", [c], uid=d)
    b.group("missing", [b.uid(), "00000000-0000-0000-0000-000000000000"])
    b.group("empty", [])


@degenerate("deep_text_markup")
def deep_text_markup(b):
    b.gr_text("~{" * 500 + "x" + "}" * 500, (20, 20))
    b.gr_text("^{_{~{" * 100, (20, 30))
    b.gr_text("${${${NESTED}}} @{1/0} @{(((((1)))))}", (20, 40))
    b.gr_text("N" * 10000, (20, 50))


def sheet_files(case, root, others=None):
    return {f"{case}.kicad_sch": root.dump(), f"{case}.kicad_pro": sch_project(case), **(others or {})}


def divider(s):
    s.symbol("w:R", "R1", (50.8, 50.8), pins=("1", "2"))
    s.symbol("w:VCC", "#PWR1", (50.8, 46.99), pins=("1",))


@file_case("recursion", "sheet_includes_itself")
def sheet_includes_itself(seed, case):
    root = Sheet(seed, case)
    divider(root)
    root.sheet("me", f"{case}.kicad_sch", (101.6, 50.8))
    return sheet_files(case, root)


@file_case("recursion", "sheet_pair")
def sheet_pair(seed, case):
    root, a, b = Sheet(seed, case), Sheet(seed + 1, case), Sheet(seed + 2, case)
    root.sheet("a", "a.kicad_sch", (101.6, 50.8))
    a.sheet("b", "b.kicad_sch", (101.6, 50.8))
    b.sheet("a", "a.kicad_sch", (101.6, 50.8))
    return sheet_files(case, root, {"a.kicad_sch": a.dump(), "b.kicad_sch": b.dump()})


@file_case("recursion", "missing_sheet_files")
def missing_sheet_files(seed, case):
    root = Sheet(seed, case)
    root.sheet("gone", "nope.kicad_sch", (101.6, 50.8), pins=[("A", "input", 101.6, 55.88, 180)])
    root.sheet("", "", (127, 50.8), page="3")
    root.sheet("dir", ".", (152.4, 50.8), page="4")
    return sheet_files(case, root)


@file_case("limits", "bus_vector_huge")
def bus_vector_huge(seed, case):
    root = Sheet(seed, case)
    root.bus((50.8, 25.4), (50.8, 101.6))
    root.label("D[0..100000]", (50.8, 25.4))
    return sheet_files(case, root)


@file_case("recursion", "symbol_extends_cycle")
def symbol_extends_cycle(seed, case):
    return {f"{case}.kicad_sym": library([["symbol", "A", ["extends", "B"], prop("Reference", "U")],
                                          ["symbol", "B", ["extends", "A"], prop("Reference", "U")]])}


@file_case("recursion", "symbol_extends_itself")
def symbol_extends_itself(seed, case):
    return {f"{case}.kicad_sym": library([["symbol", "A", ["extends", "A"], prop("Reference", "U")]])}


@file_case("recursion", "bus_alias_cycle")
def bus_alias_cycle(seed, case):
    root = Sheet(seed, case)
    root.bus((50.8, 25.4), (50.8, 101.6))
    root.label("{LOOPA}", (50.8, 25.4))
    root.label("{SELF}", (50.8, 50.8))
    out = sheet_files(case, root)
    out[f"{case}.kicad_pro"] = sch_project(case, {"schematic.bus_aliases": {
        "SELF": ["{SELF}", "x"], "LOOPA": ["{LOOPB}", "a"], "LOOPB": ["{LOOPA}", "b"]}})
    return out
