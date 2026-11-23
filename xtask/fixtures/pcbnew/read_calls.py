import json
import os

try:
    import wx

    wx.DisableAsserts()
except ImportError:
    pass

HERE = os.path.dirname(os.path.abspath(__file__))
PRELUDE_LINES = 143
exec(compile("".join(open(os.path.join(HERE, "calls.py"), encoding="utf-8").read().splitlines(True)[:PRELUDE_LINES]), "calls.py", "exec"))

surface = json.load(open(os.path.join(HERE, "surface.json")))
READ_PREFIXES = ("Get", "Is", "Has", "Can", "Allow", "Show", "Needs", "Count")
SWIG_OBJECTS = {
    "GetEffectiveShape", "GetWidthConstraint", "GetDrillConstraint", "GetFrontPostMachining", "GetBackPostMachining",
    "GetPrimaryDrillCapped", "GetPrimaryDrillFilled", "GetHatchLines", "GetTeardropAreaType", "GetPropertyType",
    "GetParentGroup", "GetEmbeddedFonts", "GetFontMetrics", "GetStroke", "GetLineStyle", "GetHatching", "GetMenuImage", "GetEffectiveNetClass", "GetTeardropParams",
    "GetComponentClassManager", "GetHistoryLifetimeToken", "GetItemByIdCache", "GetItemSet", "GetLengthCalculation", "GetPageSettings", "GetProject", "GetVariantNames",
    "GetComponentClass", "GetEmbeddedFiles", "GetFonts", "GetSearchTerms", "GetStaticComponentClass", "GetTransientComponentClassNames", "GetUnitInfo", "GetVariants",
}
ARGUMENT_MEMBERS = {
    "GetClearanceOverrides", "GetOwnClearance", "GetItemDescription", "GetMsgPanelInfo", "IsTented", "GetDrawFont", "GetInterline", "GetLinePositions",
    "GetRenderCache", "GetTextBox", "GetEndPoint",
}
SKIP = set(SWIG_OBJECTS) | ARGUMENT_MEMBERS
CRASHES_KICAD = {
    "BOARD": {"GetParentAsString"},
}
TAKES_ARGUMENTS = {
    "PCB_VIA": {"GetMinAnnulus", "GetOutermostConnectedLayers", "GetPostMachiningKnockout", "GetZoneLayerOverride", "HasValidLayerPair", "IsBackdrilledOrPostMachined"},
    "ZONE": {"GetFill", "GetFillFlag", "GetHashValue", "GetInteractingZones", "IsIsland"},
    "PCB_TRACK": {"GetEndPoint"},
    "BOARD": {"GetBoardPolygonOutlines", "GetCachedItemById", "GetContextualTextVars", "GetFootprint", "GetPad", "GetSortedPadListByXthenYCoord", "GetTrackLength", "GetVariantDescription", "HasVariant", "IsItemIndexedById"},
    "FOOTPRINT": {"GetCachedCourtyard", "GetClearanceOverrides", "GetContextualTextVars", "GetCourtyard", "GetCoverageArea", "GetDNPForVariant", "GetExcludedFromBOMForVariant", "GetExcludedFromPosFilesForVariant", "GetFieldShownText", "GetFieldValueForVariant", "GetJumperPadGroup", "GetLayerBoundingBox", "GetNetTieCache", "GetNetTiePads", "GetNextPadNumber", "GetPad", "GetPads", "GetVariant", "GetZoneConnectionOverrides", "HasVariant", "IsLibNameValid"},
    "PAD": {"CanFlashLayer", "GetAnchorPadShape", "GetEffectivePolygon", "GetOwnClearance", "GetPostMachiningKnockout", "GetPrimitives", "GetSolderMaskExpansion", "GetSolderPasteMargin", "GetZoneLayerOverride", "HasExplicitDefinitionForLayer", "IsBackdrilledOrPostMachined", "ShowLegacyPadShape", "ShowPadShape"},
    "PCB_TEXT": {"GetShownText", "GetKnockoutCache", "ShowSyntaxHelp"},
}
SKIP_BY_CLASS = {
    "PCB_VIA": TAKES_ARGUMENTS["PCB_VIA"],
    "PCB_SHAPE": {"GetCorners", "GetArcMid"},
    "ZONE": TAKES_ARGUMENTS["ZONE"] | {"GetLayerName"},
    "PCB_TRACK": TAKES_ARGUMENTS["PCB_TRACK"],
    "FOOTPRINT": TAKES_ARGUMENTS["FOOTPRINT"] | {"GetBoundingHull", "GetFpPadsLocalBbox", "GetNextFieldOrdinal", "GetNetTiePadGroups"},
    "BOARD": CRASHES_KICAD["BOARD"] | TAKES_ARGUMENTS["BOARD"] | {"GetFileName", "GetHighLightNetCodes", "GetZoneList", "GetConnectivity", "GetMaxClearanceValue", "GetTimeStamp", "GetNetClassAssignmentCandidates", "GetNetClasses", "GetProperties", "GetStackupOrDefault", "GetVariantNamesForUI", "GetVisibleElements"},
    "PAD": TAKES_ARGUMENTS["PAD"] | {"GetBoundingRadius", "GetCustomShapeAsPolygon", "GetCustomShapeInZoneOpt"},
    "PCB_TEXT": TAKES_ARGUMENTS["PCB_TEXT"],
}
EXTRA = [x for x in os.environ.get("KELVIN_READ_CLASSES", "").split(",") if x]


def inherited_members(class_name):
    names = set()
    pending = [class_name]
    while pending:
        current = pending.pop()
        if current in surface["classes"]:
            names.update(surface["classes"][current]["members"])
            pending.extend(surface["classes"][current]["bases"])
    return names


def read_members(class_name):
    members = inherited_members(class_name)
    skipped = SKIP | SKIP_BY_CLASS.get(class_name, set())
    return [name for name in sorted(members) if name.startswith(READ_PREFIXES) and name not in skipped and not name.startswith("m_")]


def stable(value):
    if value == board.m_Uuid.AsString() or (hasattr(value, "GetClass") and value.GetClass() == "BOARD"):
        return "BOARD"
    return value


def run_class(label, items, class_name):
    for item in sample(items, uuid_of):
        identity = uuid_of(item)
        for method in read_members(class_name):
            call(f"{label}[{identity}].{method}()", lambda: stable(getattr(item, method)()))


zones = list(board.Zones())
vias = [t for t in board.GetTracks() if t.GetClass() == "PCB_VIA"]
tracks = [t for t in board.GetTracks() if t.GetClass() == "PCB_TRACK"]
pads = list(board.GetPads())
footprints = list(board.GetFootprints())
shapes = [d for d in board.GetDrawings() if d.GetClass() == "PCB_SHAPE"]
texts = [d for d in board.GetDrawings() if d.GetClass() == "PCB_TEXT"]

TARGETS = {
    "ZONE": ("zone", zones),
    "PCB_VIA": ("via", vias),
    "PCB_TRACK": ("track", tracks),
    "PAD": ("pad", pads),
    "FOOTPRINT": ("footprint", footprints),
    "PCB_SHAPE": ("shape", shapes),
    "PCB_TEXT": ("text", texts),
}
for class_name, (label, items) in TARGETS.items():
    if not EXTRA or class_name in EXTRA:
        run_class(label, items, class_name)

if not EXTRA or "BOARD" in EXTRA:
    for method in read_members("BOARD"):
        call(f"board.{method}()", lambda: stable(getattr(board, method)()))

print("DONE", len(results), flush=True)
