import re

from board import Board, project
from degenerate import divider
from limits import small_footprint
from registry import file_case
from sch import Sheet


def board_text(seed, case):
    b = Board(seed)
    b.outline()
    small_footprint(b)
    b.zone([[(10, 10), (60, 10), (60, 50), (10, 50)]], net="A")
    b.gr_text("hello", (30, 30))
    return b.text()


def sch_text(seed, case):
    s = Sheet(seed, case)
    divider(s)
    s.label("A", (50.8, 57.15))
    return s.dump()


def first(pattern, replacement):
    return lambda text: re.sub(pattern, replacement, text, count=1)


BOARD_DAMAGE = {
    "empty": lambda t: "",
    "header_only": lambda t: "(kicad_pcb)\n",
    "cut_half": lambda t: t[:len(t) // 2],
    "cut_last_paren": lambda t: t.rstrip()[:-1],
    "extra_paren": lambda t: t + ")\n",
    "trailing_garbage": lambda t: t + "(more stuff)\n",
    "wrong_root": first(r"\(kicad_pcb", "(kicad_pbc"),
    "wrong_token": first(r"\(uuid", "(uuidd"),
    "version_future": first(r"\(version \d+\)", "(version 20990101)"),
    "version_missing": first(r"\n\t\(version \d+\)", ""),
    "version_text": first(r"\(version \d+\)", "(version abc)"),
    "number_nan": first(r"\(at [-0-9.]+", "(at nan"),
    "number_word": first(r"\(at [-0-9.]+", "(at banana"),
    "number_comma": first(r"\(at [-0-9.]+", "(at 1,5"),
    "unterminated_string": first(r'\(generator "pcbnew"\)', '(generator "pcbnew)'),
    "nul_bytes": lambda t: t[:len(t) // 2] + "\x00\x00" + t[len(t) // 2:],
    "bom": lambda t: "﻿" + t,
    "cr_only": lambda t: t.replace("\n", "\r"),
    "latin1": lambda t: t.encode().replace(b'"hello"', b'"h\xe9llo"'),
    "utf16": lambda t: t.encode("utf-16"),
    "binary": lambda t: bytes(range(256)) * 40,
    "deep_nesting": lambda t: t.rstrip()[:-1] + "(x " * 200000 + ")" * 200000 + ")\n",
    "open_parens": lambda t: "(" * 1000000,
}

SCH_DAMAGE = ("empty", "cut_half", "cut_last_paren", "wrong_token", "version_future", "number_word",
              "unterminated_string", "deep_nesting")


def register_damaged(kind, extension, root, make, name, damage):
    @file_case("malformed", f"{kind}_{name}")
    def run(seed, case):
        text = make(seed, case)
        if root != "kicad_pcb":
            text_damage = {"wrong_token": first(r"\(uuid", "(uuidd"), "number_word": first(r"\(at [-0-9.]+", "(at banana"),
                           "unterminated_string": first(r'\(generator "eeschema"\)', '(generator "eeschema)')}
            content = text_damage.get(name, damage)(text)
        else:
            content = damage(text)
        return {f"{case}.{extension}": content if isinstance(content, bytes) else content.encode(),
                f"{case}.kicad_pro": project(case)}


for _name, _damage in BOARD_DAMAGE.items():
    register_damaged("pcb", "kicad_pcb", "kicad_pcb", board_text, _name, _damage)
    if _name in SCH_DAMAGE:
        register_damaged("sch", "kicad_sch", "kicad_sch", sch_text, _name, _damage)


def with_project(name, text):
    @file_case("malformed", f"pro_{name}")
    def run(seed, case):
        return {f"{case}.kicad_pcb": board_text(seed, case), f"{case}.kicad_pro": text}


with_project("garbage", "{not json")
with_project("empty", "")
with_project("wrong_types", '{"board": {"design_settings": {"rules": {"min_clearance": "wide"}, "track_widths": "x"}}, '
                            '"net_settings": {"classes": {"a": 1}}, "meta": {"version": "three"}, "sheets": "none"}\n')
with_project("extreme_rules", '{"board": {"design_settings": {"rules": {"min_clearance": 1e12, "max_error": 0, '
                              '"min_track_width": -5, "min_via_diameter": 1e300, "min_resolved_spokes": 1000000}}}}\n')
with_project("deep_json", '{"a":' * 100000 + "1" + "}" * 100000 + "\n")

RULE_FILES = {
    "unclosed": '(version 1)\n(rule "x" (constraint clearance (min 1mm))\n',
    "unknown_constraint": '(version 1)\n(rule "x" (constraint frobnicate (min 1mm)))\n',
    "bad_units": '(version 1)\n(rule "x" (constraint clearance (min 1parsec)))\n',
    "future_version": '(version 99)\n(rule "x" (constraint clearance (min 1mm)))\n',
    "odd_conditions": "(version 1)\n" + "".join(
        f'(rule r{i} (constraint clearance (min 3mm)) (condition "{c}"))\n' for i, c in enumerate([
            "1 / 0 > 0", "A.Width / 0 > 1mm", "A.NoSuchProperty == 1", "A.noSuchFunction()", "A.existsOnLayer()",
            "A.existsOnLayer('a', 'b')", "A.Type == Track", "A.Type == 'Track", "&& A.Type", "A.", "",
            "A.Width > 1e309mm", "A.memberOfFootprint('*')", "A.fromTo('', '')", "A.insideArea('')",
            "A.Type == 'Track' && " * 200 + "A.Type == 'Track'", "(" * 500 + "1" + ")" * 500])),
}


def with_rules(name, text):
    @file_case("malformed", f"dru_{name}")
    def run(seed, case):
        return {f"{case}.kicad_pcb": board_text(seed, case), f"{case}.kicad_pro": project(case),
                f"{case}.kicad_dru": text}


for _name, _text in RULE_FILES.items():
    with_rules(_name, _text)


def footprint_case(name, content):
    @file_case("malformed", f"mod_{name}")
    def run(seed, case):
        return {f"{case}.pretty/{case}.kicad_mod": content.replace('"fp"', f'"{case}"', 1)}


FOOTPRINT = ('(footprint "fp"\n\t(version 20260206)\n\t(generator "pcbnew")\n\t(layer "F.Cu")\n'
             '\t(pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu"))\n)\n')
footprint_case("truncated", FOOTPRINT[:60])
footprint_case("future_version", FOOTPRINT.replace("20260206", "20990101"))
