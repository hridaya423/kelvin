import json
import os
import re

from ._geometry import VECTOR2I

FILE_KEYS = {
    "m_SolderMaskExpansion": "pad_to_mask_clearance",
    "m_SolderMaskMinWidth": "solder_mask_min_width",
    "m_SolderPasteMargin": "pad_to_paste_clearance",
}
RATIO_KEY = "pad_to_paste_clearance_ratio"


SCALED_RULES = {
    "min_clearance": ("m_MinClearance", 0.0, 0.0, 25.0),
    "min_connection": ("m_MinConn", 0.0, 0.0, 100.0),
    "min_track_width": ("m_TrackMinWidth", 0.2, 0.0, 25.0),
    "min_via_annular_width": ("m_ViasMinAnnularWidth", 0.5, 0.0, 25.0),
    "min_via_diameter": ("m_ViasMinSize", 0.5, 0.0, 25.0),
    "min_through_hole_diameter": ("m_MinThroughDrill", 0.3, 0.0, 25.0),
    "min_microvia_diameter": ("m_MicroViasMinSize", 0.2, 0.0, 10.0),
    "min_microvia_drill": ("m_MicroViasMinDrill", 0.1, 0.0, 10.0),
    "min_hole_to_hole": ("m_HoleToHoleMin", 0.25, 0.0, 10.0),
    "min_hole_clearance": ("m_HoleClearance", 0.25, 0.0, 100.0),
    "min_silk_clearance": ("m_SilkClearance", 0.0, -10.0, 100.0),
    "min_groove_width": ("m_MinGrooveWidth", 0.0, 0.0, 25.0),
    "min_text_height": ("m_MinSilkTextHeight", 0.8, 0.0, 100.0),
    "min_text_thickness": ("m_MinSilkTextThickness", 0.08, 0.0, 25.0),
    "min_copper_edge_clearance": ("m_CopperEdgeClearance", 0.5, -0.01, 25.0),
    "max_error": ("m_MaxError", 0.005, 0.0001, 1.0),
    "solder_mask_to_copper_clearance": ("m_SolderMaskToCopperClearance", 0.0, 0.0, 25.0),
}


def _kiround(value):
    return int(value - 0.5) if value < 0 else int(value + 0.5)


def _scaled(millimetres, default, low, high):
    value = _kiround(millimetres * 1e6)
    default_units = _kiround(default * 1e6)
    return default_units if value > _kiround(high * 1e6) or value < _kiround(low * 1e6) else value


def _nanometres(text):
    return int(round(float(text) * 1e6))


def _millimetres(value):
    return f"{value / 1e6:.6f}".rstrip("0").rstrip(".") or "0"


def _read(text, key):
    match = re.search(r"\(" + key + r"\s+(-?[0-9.]+)\)", text)
    return float(match.group(1)) if match else None


class BOARD_DESIGN_SETTINGS:
    def __init__(self, path=None):
        object.__setattr__(self, "_original", {})
        object.__setattr__(self, "_aux_origin", VECTOR2I(0, 0))
        object.__setattr__(self, "_grid_origin", VECTOR2I(0, 0))
        values = {"m_SolderMaskExpansion": 0, "m_SolderMaskMinWidth": 0, "m_SolderMaskToCopperClearance": 0, "m_SolderPasteMargin": 0, "m_SolderPasteMarginRatio": 0.0}
        if path:
            try:
                with open(path, encoding="utf-8") as handle:
                    text = handle.read()
            except OSError:
                text = ""
            setup = text[text.find("(setup") :] if "(setup" in text else ""
            for attribute, key in FILE_KEYS.items():
                found = _read(setup, key)
                if found is not None:
                    values[attribute] = _nanometres(found)
            ratio = _read(setup, RATIO_KEY)
            if ratio is not None:
                values["m_SolderPasteMarginRatio"] = ratio
            for name, field in (("_aux_origin", "aux_axis_origin"), ("_grid_origin", "grid_origin")):
                match = re.search(r"\(" + field + r"\s+(-?[0-9.]+)\s+(-?[0-9.]+)\)", setup)
                if match:
                    object.__setattr__(self, name, VECTOR2I(_nanometres(match.group(1)), _nanometres(match.group(2))))
        rules = {}
        if path:
            project = os.path.splitext(path)[0] + ".kicad_pro"
            try:
                with open(project, encoding="utf-8") as handle:
                    rules = json.load(handle).get("board", {}).get("design_settings", {}).get("rules", {})
            except (OSError, ValueError):
                pass
        for key, (attribute, default, low, high) in SCALED_RULES.items():
            found = rules.get(key)
            millimetres = float(found) if isinstance(found, (int, float)) and not isinstance(found, bool) else default
            values[attribute] = _scaled(millimetres, default, low, high)
        spokes = rules.get("min_resolved_spokes")
        values["m_MinResolvedSpokes"] = spokes if isinstance(spokes, int) and 0 <= spokes <= 99 else 2
        use_height = rules.get("use_height_for_length_calcs")
        values["m_UseHeightForLengthCalcs"] = use_height if isinstance(use_height, bool) else True
        for attribute, value in values.items():
            object.__setattr__(self, attribute, value)
            self._original[attribute] = value

    def GetAuxOrigin(self):
        return VECTOR2I(self._aux_origin.x, self._aux_origin.y)

    def GetGridOrigin(self):
        return VECTOR2I(self._grid_origin.x, self._grid_origin.y)

    def _changes(self):
        return {name: getattr(self, name) for name, original in self._original.items() if getattr(self, name) != original}

    def _patch_file(self, text):
        changes = self._changes()
        keys = dict(FILE_KEYS)
        for attribute, value in changes.items():
            if attribute not in keys:
                continue
            key = keys[attribute]
            line = f"({key} {_millimetres(value)})"
            if re.search(r"\(" + key + r"\s+-?[0-9.]+\)", text):
                text = re.sub(r"\(" + key + r"\s+-?[0-9.]+\)", line, text, count=1)
            else:
                text = text.replace("(setup", "(setup\n\t\t" + line, 1)
        return text

    def _patch_project(self, text):
        changes = self._changes()
        if "m_SolderMaskToCopperClearance" not in changes:
            return text
        document = json.loads(text) if text.strip() else {}
        rules = document.setdefault("board", {}).setdefault("design_settings", {}).setdefault("rules", {})
        rules["solder_mask_to_copper_clearance"] = changes["m_SolderMaskToCopperClearance"] / 1e6
        return json.dumps(document, indent=2)
