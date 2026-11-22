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
        if path:
            project = os.path.splitext(path)[0] + ".kicad_pro"
            try:
                with open(project, encoding="utf-8") as handle:
                    rules = json.load(handle).get("board", {}).get("design_settings", {}).get("rules", {})
                if "solder_mask_to_copper_clearance" in rules:
                    values["m_SolderMaskToCopperClearance"] = _nanometres(rules["solder_mask_to_copper_clearance"])
            except (OSError, ValueError):
                pass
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
