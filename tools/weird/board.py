import json
import random

from sexpr import NO, YES, Sym, dump

BOARD_VERSION = 20260206
USER_LAYERS = [
    (9, "F.Adhes", "F.Adhesive"), (11, "B.Adhes", "B.Adhesive"), (13, "F.Paste", None), (15, "B.Paste", None),
    (5, "F.SilkS", "F.Silkscreen"), (7, "B.SilkS", "B.Silkscreen"), (1, "F.Mask", None), (3, "B.Mask", None),
    (17, "Dwgs.User", "User.Drawings"), (19, "Cmts.User", "User.Comments"), (21, "Eco1.User", "User.Eco1"),
    (23, "Eco2.User", "User.Eco2"), (25, "Edge.Cuts", None), (27, "Margin", None), (31, "F.CrtYd", "F.Courtyard"),
    (29, "B.CrtYd", "B.Courtyard"), (35, "F.Fab", None), (33, "B.Fab", None),
]


def pt(name, x, y):
    return [name, x, y]


def xy(points):
    return ["pts"] + [["xy", x, y] for x, y in points]


def stroke(width=0.15, style="solid"):
    return ["stroke", ["width", width], ["type", Sym(style)]]


def effects(size=(1, 1), thickness=0.15, justify=(), bold=False, italic=False, face=None, line_spacing=None):
    font = ["font", ["face", face] if face is not None else None, ["size", size[1], size[0]],
            ["thickness", thickness] if thickness is not None else None,
            ["bold", YES] if bold else None, ["italic", YES] if italic else None,
            ["line_spacing", line_spacing] if line_spacing is not None else None]
    return ["effects", font, ["justify"] + [Sym(j) for j in justify] if justify else None]


class Board:
    def __init__(self, seed, copper=2):
        self.rng = random.Random(seed)
        self.items = []
        self.copper = copper
        self.layer_names = {}
        self.setup = [["pad_to_mask_clearance", 0]]
        self.thickness = 1.6
        self.extra_user_layers = 0

    def uid(self):
        h = f"{self.rng.getrandbits(128):032x}"
        return f"{h[:8]}-{h[8:12]}-4{h[13:16]}-8{h[17:20]}-{h[20:]}"

    def add(self, *nodes):
        self.items.extend(nodes)
        return nodes[0] if nodes else None

    def layers(self):
        rows = [(0, "F.Cu")]
        rows += [(4 + 2 * i, f"In{i + 1}.Cu") for i in range(self.copper - 2)]
        if self.copper > 1:
            rows.append((2, "B.Cu"))
        node = ["layers"]
        for number, name in rows:
            user = self.layer_names.get(name)
            node.append([number, name, Sym("signal"), user])
        for number, name, user in USER_LAYERS:
            node.append([number, name, Sym("user"), self.layer_names.get(name, user)])
        for i in range(self.extra_user_layers):
            name = f"User.{i + 1}"
            node.append([39 + 2 * i, name, Sym("user"), self.layer_names.get(name)])
        return node

    def text(self):
        root = ["kicad_pcb", ["version", BOARD_VERSION], ["generator", "pcbnew"], ["generator_version", "10.0"],
                ["general", ["thickness", self.thickness], ["legacy_teardrops", NO]], ["paper", "A4"], self.layers(),
                ["setup"] + self.setup]
        root += self.items
        return dump(root)

    def segment(self, start, end, width=0.25, layer="F.Cu", net=None, uid=None):
        return self.add(["segment", pt("start", *start), pt("end", *end), ["width", width], ["layer", layer],
                         ["net", net] if net is not None else None, ["uuid", uid or self.uid()]])

    def track_arc(self, start, mid, end, width=0.25, layer="F.Cu", net=None):
        return self.add(["arc", pt("start", *start), pt("mid", *mid), pt("end", *end), ["width", width],
                         ["layer", layer], ["net", net] if net is not None else None, ["uuid", self.uid()]])

    def via(self, at, size=0.6, drill=0.3, layers=("F.Cu", "B.Cu"), net=None, kind=None, extra=()):
        return self.add(["via", Sym(kind) if kind else None, pt("at", *at), ["size", size], ["drill", drill],
                         ["layers"] + list(layers), *extra, ["net", net] if net is not None else None,
                         ["uuid", self.uid()]])

    def line(self, start, end, layer="Edge.Cuts", width=0.1, style="solid", kind="gr_line"):
        return self.add([kind, pt("start", *start), pt("end", *end), stroke(width, style), ["layer", layer],
                         ["uuid", self.uid()]])

    def rect(self, start, end, layer="Edge.Cuts", width=0.1, fill="no", radius=None):
        return self.add(["gr_rect", pt("start", *start), pt("end", *end),
                         ["radius", radius] if radius is not None else None, stroke(width), ["fill", Sym(fill)],
                         ["layer", layer], ["uuid", self.uid()]])

    def circle(self, center, end, layer="Edge.Cuts", width=0.1, fill="no"):
        return self.add(["gr_circle", pt("center", *center), pt("end", *end), stroke(width), ["fill", Sym(fill)],
                         ["layer", layer], ["uuid", self.uid()]])

    def arc(self, start, mid, end, layer="Edge.Cuts", width=0.1):
        return self.add(["gr_arc", pt("start", *start), pt("mid", *mid), pt("end", *end), stroke(width),
                         ["layer", layer], ["uuid", self.uid()]])

    def poly(self, points, layer="F.SilkS", width=0.1, fill="no"):
        return self.add(["gr_poly", xy(points), stroke(width), ["fill", Sym(fill)], ["layer", layer],
                         ["uuid", self.uid()]])

    def curve(self, points, layer="F.SilkS", width=0.1):
        return self.add(["gr_curve", xy(points), stroke(width), ["layer", layer], ["uuid", self.uid()]])

    def gr_text(self, text, at, layer="F.SilkS", angle=0, knockout=False, **kw):
        return self.add(["gr_text", text, ["at", at[0], at[1], angle],
                         ["layer", layer, Sym("knockout") if knockout else None], ["uuid", self.uid()], effects(**kw)])

    def text_box(self, text, start, end, layer="F.SilkS", angle=None, margins=(1, 1, 1, 1), border=True, width=0.15,
                 knockout=False, **kw):
        return self.add(["gr_text_box", text, pt("start", *start), pt("end", *end), ["margins", *margins],
                         ["angle", angle] if angle is not None else None, ["layer", layer], ["uuid", self.uid()],
                         effects(**kw), ["border", border], stroke(width), ["knockout", knockout]])

    def zone(self, outlines, layers=("F.Cu",), net=None, priority=None, min_thickness=0.25, clearance=0.5,
             thermal_gap=0.5, bridge=0.5, connect=None, filled=True, hatch=("edge", 0.5), keepout=None,
             name=None, fill_extra=(), extra=(), placement=None, raw_outlines=None):
        node = ["zone", ["net", net] if net is not None else None,
                ["layers"] + list(layers) if len(layers) > 1 else ["layer", layers[0]], ["uuid", self.uid()],
                ["name", name] if name is not None else None, ["hatch", Sym(hatch[0]), hatch[1]],
                ["priority", priority] if priority is not None else None,
                ["connect_pads", Sym(connect) if connect else None, ["clearance", clearance]],
                ["min_thickness", min_thickness], ["filled_areas_thickness", NO], *extra]
        if keepout is not None:
            node.append(["keepout"] + [[k, Sym("not_allowed" if k in keepout else "allowed")]
                                       for k in ("tracks", "vias", "pads", "copperpour", "footprints")])
        if placement is not None:
            node.append(placement)
        node.append(["fill", Sym("yes") if filled and keepout is None else None, ["thermal_gap", thermal_gap],
                     ["thermal_bridge_width", bridge], *fill_extra])
        if raw_outlines is not None:
            node += raw_outlines
        else:
            node += [["polygon", xy(o)] for o in outlines]
        return self.add(node)

    def group(self, name, members, uid=None):
        uid = uid or self.uid()
        self.add(["group", name, ["uuid", uid], ["members"] + list(members)])
        return uid

    def footprint(self, ref, at, rot=0, layer="F.Cu", pads=(), graphics=(), value="V", name="w:fp", attr=("smd",),
                  uid=None, extra=(), ref_layer=None, value_text=None):
        back = layer == "B.Cu"
        silk = ref_layer or ("B.SilkS" if back else "F.SilkS")
        fab = "B.Fab" if back else "F.Fab"
        mirror = ("mirror",) if back else ()
        node = ["footprint", name, ["layer", layer], ["uuid", uid or self.uid()], ["at", at[0], at[1], rot],
                ["property", "Reference", ref, ["at", 0, -2, rot], ["layer", silk], ["uuid", self.uid()],
                 effects(justify=mirror)],
                ["property", "Value", value if value_text is None else value_text, ["at", 0, 2, rot], ["layer", fab],
                 ["uuid", self.uid()], effects(justify=mirror)],
                ["attr"] + [Sym(a) for a in attr] if attr else None, *extra, *graphics, *pads]
        return self.add(node)

    def pad(self, num, at=(0, 0), size=(1, 1), kind="smd", shape="rect", layers=("F.Cu", "F.Mask", "F.Paste"),
            drill=None, net=None, rot=0, extra=()):
        return ["pad", num, Sym(kind), Sym(shape), ["at", at[0], at[1], rot], ["size", size[0], size[1]],
                drill, ["layers"] + list(layers), *extra, ["net", net] if net is not None else None,
                ["uuid", self.uid()]]

    def fp_line(self, start, end, layer="F.SilkS", width=0.12):
        return ["fp_line", pt("start", *start), pt("end", *end), stroke(width), ["layer", layer], ["uuid", self.uid()]]

    def fp_text(self, text, at, layer="F.SilkS", angle=0, **kw):
        return ["fp_text", Sym("user"), text, ["at", at[0], at[1], angle], ["layer", layer], ["uuid", self.uid()],
                effects(**kw)]

    def outline(self, x0=0, y0=0, x1=100, y1=80):
        self.line((x0, y0), (x1, y0))
        self.line((x1, y0), (x1, y1))
        self.line((x1, y1), (x0, y1))
        self.line((x0, y1), (x0, y0))


def project(name, extra=None, classes=(), patterns=()):
    base = {
        "board": {"design_settings": {"rules": {"min_clearance": 0.1, "min_track_width": 0.1}}},
        "meta": {"filename": f"{name}.kicad_pro", "version": 3},
        "net_settings": {
            "classes": [{"name": "Default", "clearance": 0.2, "track_width": 0.25, "via_diameter": 0.6,
                         "via_drill": 0.3, "priority": 2147483647}, *classes],
            "meta": {"version": 4},
            "netclass_patterns": list(patterns),
        },
        "sheets": [],
        "text_variables": {},
    }
    for key, value in (extra or {}).items():
        node = base
        *path, last = key.split(".")
        for step in path:
            node = node.setdefault(step, {})
        node[last] = value
    return json.dumps(base, indent=2, ensure_ascii=False) + "\n"
