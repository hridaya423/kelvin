from board import pt
from registry import board_case
from sexpr import Raw, Sym

EXTREME = [2147.483647, -2147.483648, 1518.5, -1518.6, 100000, Raw("1e300")]


def small_footprint(b, ref="R1", at=(20, 20), rot=0, net_a="A", net_b="B"):
    return b.footprint(ref, at, rot, pads=[b.pad("1", (-1, 0), (1, 1.2), net=net_a, rot=rot),
                                           b.pad("2", (1, 0), (1, 1.2), net=net_b, rot=rot)],
                       graphics=[b.fp_line((-2, -1), (2, -1))])


def limits_case(name):
    def wrap(fn):
        def full(b):
            b.outline()
            small_footprint(b)
            fn(b)
        board_case("limits", name)(full)
        return fn
    return wrap


@limits_case("tracks_and_vias")
def tracks_and_vias(b):
    for i, v in enumerate(EXTREME):
        b.segment((10, 10 + i), (v, 10 + i), net="A")
        b.segment((v, v), (v, 12), net="A", layer="B.Cu")
        b.via((v, 30 + i), net="A")
        b.via((30 + i, v), net="B")


@limits_case("footprints")
def footprints(b):
    for i, v in enumerate(EXTREME):
        small_footprint(b, f"R{i + 2}", (v, v), 33.3)
        small_footprint(b, f"C{i + 2}", (30 + i * 5, v))


@limits_case("zones")
def zones(b):
    for v in EXTREME[:4]:
        b.zone([[(10, 10), (v, 10), (v, 40), (10, 40)]], net="A")


@limits_case("outline")
def outline(b):
    b.rect((EXTREME[1], EXTREME[1]), (EXTREME[0], EXTREME[0]))


@limits_case("graphics_and_text")
def graphics_and_text(b):
    for i, v in enumerate(EXTREME):
        b.gr_text("far", (v, 5 + i))
        b.line((0, 0), (10, v), "F.SilkS")
        b.circle((5, 5), (v, 5), "F.Fab")
        b.poly([(0, 0), (v, 0), (v, v)], "F.Cu")


@limits_case("huge_sizes")
def huge_sizes(b):
    b.gr_text("big", (5, 5), size=(2000, 2000), thickness=500)
    b.footprint("P1", (40, 40), pads=[b.pad("1", (0, 0), (3000, 3000), net="A")])
    b.segment((10, 10), (20, 10), 3000, net="B")
    b.via((50, 50), size=3000, drill=2999, net="B")


@board_case("limits", "spans_everything")
def spans_everything(b):
    b.rect((-1500, -1500), (1500, 1500))
    small_footprint(b, "R1", (-1499, -1499))
    small_footprint(b, "R2", (1499, 1499), net_a="B", net_b="A")
    b.segment((-1499, -1499), (1499, 1499), net="A")
    b.zone([[(-1500, -1500), (1500, -1500), (1500, 1500), (-1500, 1500)]], net="B")


@limits_case("number_spellings")
def number_spellings(b):
    for i, text in enumerate(["10.12345678901234", "10.0000005", "10.0000004999", "-0.0000005", "1e1", "1.5E+1",
                              "+12", ".5", "7.", "-0", "00012.5"]):
        b.add(["segment", pt("start", Raw(text), 10 + i), pt("end", 30, 10 + i), ["width", 0.2], ["layer", "F.Cu"],
               ["uuid", b.uid()]])
