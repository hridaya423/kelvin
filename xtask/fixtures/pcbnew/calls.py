import json
import math
import os
import sys

package_path = os.environ.get("KELVIN_PCBNEW_PATH")
if package_path:
    sys.path.insert(0, package_path)

import pcbnew

BOARD_PATH = sys.argv[1]
import re as _re

SOURCE_TEXT = open(BOARD_PATH, encoding="utf-8", errors="replace").read()
SOURCE_UUIDS = set(_re.findall(r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}", SOURCE_TEXT))
RANDOM_SAVE_ORDER = any("(uuid" not in block.split("(polygon")[0] for block in _re.split(r"\n(?=\t\(zone\b)", SOURCE_TEXT)[1:])
SAMPLE = int(os.environ.get("KELVIN_PCBNEW_SAMPLE", "12"))


NETCLASS_MEMBERS = ["Clearance", "TrackWidth", "ViaDiameter", "ViaDrill", "DiffPairWidth", "DiffPairGap", "DiffPairViaGap", "WireWidth", "BusWidth"]


def normalize(value):
    name = type(value).__name__
    if value is None or isinstance(value, (bool, str)):
        return value
    if isinstance(value, int):
        return value
    if isinstance(value, float):
        return ["f", repr(value)]
    if name in ("VECTOR2I", "wxPoint", "wxSize", "VECTOR2L"):
        return ["V", value.x, value.y]
    if name == "BOX2I":
        origin, size = value.GetOrigin(), value.GetSize()
        return ["B", value.IsValid(), origin.x, origin.y, size.x, size.y]
    if name == "SEG":
        return ["SEG", normalize(value.A), normalize(value.B)]
    if name == "VECTOR3D":
        return ["V3", repr(value.x), repr(value.y), repr(value.z)]
    if name == "COLOR4D":
        return ["C4", repr(value.r), repr(value.g), repr(value.b), repr(value.a)]
    if name == "EDA_ANGLE":
        return ["A", repr(value.AsDegrees())]
    if name == "wxString":
        return ["W", str(value)]
    if name == "KIID":
        return ["K", value.AsString()]
    if name == "LSET":
        return ["L", sorted(int(layer) for layer in value.Seq())]
    if hasattr(value, "GetPriority") and hasattr(value, "GetViaDrill"):
        return ["NC", value.GetName(), value.IsDefault(), value.GetPriority()] + [getattr(value, prefix + member)() for prefix in ("Get", "Has") for member in NETCLASS_MEMBERS]
    if name == "NETINFO_ITEM":
        return ["N", value.GetNetname(), value.GetNetCode()]
    if hasattr(value, "m_Uuid") and hasattr(value, "GetClass"):
        return ["I", value.GetClass(), value.m_Uuid.AsString()]
    if isinstance(value, tuple):
        return ["T"] + [normalize(item) for item in value]
    if isinstance(value, dict):
        return ["D", sorted([str(key), normalize(item)] for key, item in value.items())]
    if hasattr(value, "__iter__") or hasattr(value, "size"):
        return ["S"] + [normalize(item) for item in value]
    return ["?", name]


results = []
UUID_PATTERN = _re.compile(r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")
RANDOM_UUIDS = {}


def mask_name(text):
    return UUID_PATTERN.sub(lambda found: found.group(0) if found.group(0) in SOURCE_UUIDS else RANDOM_UUIDS.setdefault(found.group(0), "random%d" % (len(RANDOM_UUIDS) + 1)), text)


def mask_value(value):
    if isinstance(value, str):
        return UUID_PATTERN.sub(lambda found: found.group(0) if found.group(0) in SOURCE_UUIDS else "random", value)
    if isinstance(value, list):
        masked = [mask_value(item) for item in value]
        if masked != value and len(masked) > 2 and all(isinstance(item, str) for item in masked[1:]):
            return masked[:1] + sorted(masked[1:])
        return masked
    return value


def call(name, function):
    name = mask_name(name)
    print(json.dumps({"begin": name}), flush=True)
    try:
        outcome = {"call": name, "ok": True, "value": mask_value(normalize(function()))}
    except Exception as error:
        outcome = {"call": name, "ok": False, "error": type(error).__name__}
    results.append(outcome)
    print(json.dumps(outcome), flush=True)


def sample(items, key):
    ordered = sorted(items, key=key)
    if len(ordered) <= SAMPLE:
        return ordered
    step = len(ordered) / SAMPLE
    return [ordered[int(index * step)] for index in range(SAMPLE)]


def uuid_of(item):
    return mask_name(item.m_Uuid.AsString())


def items_of(items, label, getters):
    for item in sample(items, uuid_of):
        identity = uuid_of(item)
        for getter in getters:
            method, arguments = (getter, ()) if isinstance(getter, str) else getter
            call(f"{label}[{identity}].{method}{list(arguments) if arguments else ''}", lambda: getattr(item, method)(*arguments))


UNIT_CASES = [0, 1, -1, 0.1, 0.0000004, 0.0000005, -0.0000005, 0.0000006, -0.0000006, 0.7, 1.27, 1.9999, 2.54, 3.3333333, 100.0, 100.5, 1e-7, 12345.6789]
for value in UNIT_CASES:
    call(f"FromMM({value})", lambda: pcbnew.FromMM(value))
    call(f"ToMM({value})", lambda: pcbnew.ToMM(int(value * 1e6)))
    call(f"FromMils({value})", lambda: pcbnew.FromMils(value))
    call(f"ToMils({value})", lambda: pcbnew.ToMils(int(value * 1e6)))
call("ToMM(VECTOR2I)", lambda: pcbnew.ToMM(pcbnew.VECTOR2I(1500000, -2500000)))
call("ToMils(VECTOR2I)", lambda: pcbnew.ToMils(pcbnew.VECTOR2I(254000, 25400)))
call("VECTOR2I_MM", lambda: pcbnew.VECTOR2I_MM(1.5, -2.25))
call("VECTOR2I_Mils", lambda: pcbnew.VECTOR2I_Mils(10, 20))
call("wxPointMM", lambda: pcbnew.wxPointMM(1.5, 2.5))
call("wxSizeMM", lambda: pcbnew.wxSizeMM(1.5, 2.5))
call("VECTOR2I.add", lambda: pcbnew.VECTOR2I(1, 2) + pcbnew.VECTOR2I(10, 20))
call("VECTOR2I.sub", lambda: pcbnew.VECTOR2I(1, 2) - pcbnew.VECTOR2I(10, 20))
call("VECTOR2I.mul", lambda: pcbnew.VECTOR2I(3, 5) * 2)
call("VECTOR2I.eq", lambda: pcbnew.VECTOR2I(3, 5) == pcbnew.VECTOR2I(3, 5))
call("VECTOR2I.EuclideanNorm", lambda: pcbnew.VECTOR2I(3000, 4000).EuclideanNorm())
call("VECTOR2I.SquaredEuclideanNorm", lambda: pcbnew.VECTOR2I(3000, 4000).SquaredEuclideanNorm())
call("VECTOR2I.Perpendicular", lambda: pcbnew.VECTOR2I(3000, 4000).Perpendicular())
call("VECTOR2I.Resize", lambda: pcbnew.VECTOR2I(3000, 4000).Resize(1000))
call("VECTOR2I.Cross", lambda: pcbnew.VECTOR2I(3, 4).Cross(pcbnew.VECTOR2I(5, 6)))
call("VECTOR2I.Dot", lambda: pcbnew.VECTOR2I(3, 4).Dot(pcbnew.VECTOR2I(5, 6)))
call("VECTOR2I.Distance", lambda: pcbnew.VECTOR2I(0, 0).Distance(pcbnew.VECTOR2I(3, 4)))
call("EDA_ANGLE.degrees", lambda: pcbnew.EDA_ANGLE(90, pcbnew.DEGREES_T).AsDegrees())
call("EDA_ANGLE.radians", lambda: pcbnew.EDA_ANGLE(math.pi, pcbnew.RADIANS_T).AsDegrees())
call("EDA_ANGLE.tenths", lambda: pcbnew.EDA_ANGLE(900, pcbnew.TENTHS_OF_A_DEGREE_T).AsDegrees())
call("EDA_ANGLE.AsTenthsOfADegree", lambda: pcbnew.EDA_ANGLE(45.55, pcbnew.DEGREES_T).AsTenthsOfADegree())
call("EDA_ANGLE.Normalize", lambda: pcbnew.EDA_ANGLE(-90, pcbnew.DEGREES_T).Normalize().AsDegrees())
call("EDA_ANGLE.Normalize180", lambda: pcbnew.EDA_ANGLE(270, pcbnew.DEGREES_T).Normalize180().AsDegrees())
call("EDA_ANGLE.Normalize90", lambda: pcbnew.EDA_ANGLE(135, pcbnew.DEGREES_T).Normalize90().AsDegrees())
call("EDA_ANGLE.IsCardinal", lambda: pcbnew.EDA_ANGLE(180, pcbnew.DEGREES_T).IsCardinal())
call("EDA_ANGLE.IsHorizontal", lambda: pcbnew.EDA_ANGLE(180, pcbnew.DEGREES_T).IsHorizontal())
call("EDA_ANGLE.Sin", lambda: pcbnew.EDA_ANGLE(30, pcbnew.DEGREES_T).Sin())
call("EDA_ANGLE.Cos", lambda: pcbnew.EDA_ANGLE(30, pcbnew.DEGREES_T).Cos())
call("EDA_ANGLE.add", lambda: (pcbnew.EDA_ANGLE(30, pcbnew.DEGREES_T) + pcbnew.EDA_ANGLE(45, pcbnew.DEGREES_T)).AsDegrees())
call("BOX2I.ByCorners", lambda: pcbnew.BOX2I.ByCorners(pcbnew.VECTOR2I(10, 20), pcbnew.VECTOR2I(0, 5)))
call("BOX2I.GetCenter", lambda: pcbnew.BOX2I(pcbnew.VECTOR2I(0, 0), pcbnew.VECTOR2I(11, 7)).GetCenter())
call("BOX2I.Inflate", lambda: pcbnew.BOX2I(pcbnew.VECTOR2I(0, 0), pcbnew.VECTOR2I(10, 10)).Inflate(5))
call("BOX2I.Contains", lambda: pcbnew.BOX2I(pcbnew.VECTOR2I(0, 0), pcbnew.VECTOR2I(10, 10)).Contains(pcbnew.VECTOR2I(10, 10)))
call("BOX2I.Merge", lambda: pcbnew.BOX2I(pcbnew.VECTOR2I(0, 0), pcbnew.VECTOR2I(10, 10)).Merge(pcbnew.BOX2I(pcbnew.VECTOR2I(5, 5), pcbnew.VECTOR2I(20, 20))))
call("BOX2I.GetEnd", lambda: pcbnew.BOX2I(pcbnew.VECTOR2I(1, 2), pcbnew.VECTOR2I(10, 10)).GetEnd())
call("BOX2I.GetArea", lambda: pcbnew.BOX2I(pcbnew.VECTOR2I(1, 2), pcbnew.VECTOR2I(10, 10)).GetArea())
call("LSET.Contains", lambda: pcbnew.LSET.AllCuMask().Contains(pcbnew.B_Cu))
call("LSET.ExternalCuMask", lambda: pcbnew.LSET.ExternalCuMask())
call("LSET.Name", lambda: pcbnew.LSET.Name(pcbnew.In3_Cu))
call("Version", lambda: pcbnew.Version())
call("GetMajorMinorVersion", lambda: pcbnew.GetMajorMinorVersion())
call("constants", lambda: [pcbnew.F_Cu, pcbnew.B_Cu, pcbnew.In1_Cu, pcbnew.Edge_Cuts, pcbnew.PCB_TRACE_T, pcbnew.PCB_VIA_T, pcbnew.PAD_SHAPE_ROUNDRECT, pcbnew.PAD_ATTRIB_SMD, pcbnew.VIATYPE_THROUGH])

board = pcbnew.LoadBoard(BOARD_PATH)
FOOTPRINT_GETTERS = [
    "GetReference",
    "GetValue",
    "GetFPIDAsString",
    "GetPosition",
    "GetX",
    "GetY",
    "GetOrientation",
    "GetOrientationDegrees",
    "GetLayer",
    "GetLayerName",
    "IsFlipped",
    "IsLocked",
    "GetPadCount",
    "GetSheetname",
    "GetSheetfile",
    "GetLibDescription",
    "GetDesc",
    "GetFieldsText",
    "GetLayerSet",
    ("GetBoundingBox", (True,)),
    "GetKeywords",
    "GetAttributes",
    "Type",
    "GetClass",
    ("IsOnLayer", (pcbnew.F_Cu,)),
]
PAD_GETTERS = [
    "GetNumber",
    "GetPadName",
    "GetPosition",
    "GetSize",
    "GetShape",
    "GetDrillSize",
    "GetAttribute",
    "GetOrientation",
    "GetOrientationDegrees",
    "GetNetCode",
    "GetNetname",
    "GetShortNetname",
    "GetOffset",
    "GetRoundRectRadiusRatio",
    "GetPadToDieLength",
    "GetLayer",
    "GetLayerSet",
    "GetParent",
    "GetSizeX",
    "GetSizeY",
    "Type",
    "GetClass",
    "IsLocked",
    "GetBoundingBox",
]
TRACK_GETTERS = [
    "GetStart",
    "GetEnd",
    "GetStartX",
    "GetStartY",
    "GetEndX",
    "GetEndY",
    "GetWidth",
    "GetLength",
    "GetLayer",
    "GetLayerName",
    "GetNetCode",
    "GetNetname",
    "GetNetClassName",
    "GetPosition",
    "IsNull",
    "IsLocked",
    "GetLayerSet",
    "Type",
    "GetClass",
    "GetBoundingBox",
]
VIA_GETTERS = [
    "GetPosition",
    "GetStart",
    ("GetWidth", (pcbnew.F_Cu,)),
    "GetDrill",
    "GetDrillValue",
    "GetViaType",
    "GetNetCode",
    "GetNetname",
    "TopLayer",
    "BottomLayer",
    "IsBlindVia",
    "IsBuriedVia",
    "IsMicroVia",
    "IsLocked",
    "GetLayerSet",
    "Type",
    "GetClass",
    "GetBoundingBox",
]
ARC_GETTERS = TRACK_GETTERS + ["GetMid", "GetRadius", "GetAngle"]
ZONE_GETTERS = [
    "GetZoneName",
    "GetAssignedPriority",
    "GetLayer",
    "GetNetCode",
    "GetNetname",
    "IsFilled",
    "GetIsRuleArea",
    "GetNumCorners",
    "GetMinThickness",
    "IsLocked",
    "Type",
    "GetClass",
    "GetLayerSet",
    "GetFirstLayer",
    "GetBoundingBox",
]
SHAPE_GETTERS = [
    "GetShape",
    "GetWidth",
    "GetStart",
    "GetEnd",
    "GetLayer",
    "GetLayerName",
    "IsLocked",
    "Type",
    "GetClass",
    "GetBoundingBox",
]
TEXT_GETTERS = [
    "GetText",
    "GetPosition",
    "GetLayer",
    "GetLayerName",
    "GetTextAngle",
    "GetTextHeight",
    "GetTextWidth",
    "GetTextThickness",
    "IsVisible",
    "IsMirrored",
    "IsItalic",
    "IsBold",
    "Type",
    "GetClass",
    "GetBoundingBox",
    "GetAutoThickness",
    "GetEffectiveTextPenWidth",
    ("GetEffectiveTextPenWidth", (300000,)),
    "GetTextThicknessProperty",
    "GetFontName",
    "GetFontProp",
    "IsDefaultFormatting",
    "GetTextColor",
    "GetTextStyleName",
    "HasHyperlink",
    "GetHyperlink",
    "GetDrawPos",
]

call("board.GetFileName", lambda: os.path.basename(board.GetFileName()))
call("board.GetCopperLayerCount", lambda: board.GetCopperLayerCount())
call("board.GetEnabledLayers", lambda: board.GetEnabledLayers())
call("board.GetNetCount", lambda: board.GetNetCount())
call("board.GetNetInfo.GetNetCount", lambda: board.GetNetInfo().GetNetCount())
call("board.GetNetsByName.keys", lambda: sorted(str(key) for key in board.GetNetsByName().keys()))
call("board.GetNetsByName.codes", lambda: sorted((str(name), net.GetNetCode()) for name, net in board.GetNetsByName().items()))
call("board.GetFootprints.type", lambda: type(board.GetFootprints()).__name__)
call("board.GetTracks.type", lambda: type(board.GetTracks()).__name__)
call("board.GetPads.type", lambda: type(board.GetPads()).__name__)
call("board.GetDrawings.type", lambda: type(board.GetDrawings()).__name__)
call("board.Footprints.type", lambda: type(board.Footprints()).__name__)
call("board.Tracks.type", lambda: type(board.Tracks()).__name__)
call("board.Drawings.type", lambda: type(board.Drawings()).__name__)
call("board.Zones.type", lambda: type(board.Zones()).__name__)
call("board.GetNetsByName.type", lambda: type(board.GetNetsByName()).__name__)
call("board.GetVisibleLayers", lambda: board.GetVisibleLayers())
call("board.IsLayerVisible", lambda: [board.IsLayerVisible(layer) for layer in (pcbnew.F_Cu, pcbnew.B_Cu, pcbnew.F_SilkS, pcbnew.Edge_Cuts, pcbnew.User_9)])
call("board.IsElementVisible", lambda: [board.IsElementVisible(element) for element in (pcbnew.LAYER_VIAS, pcbnew.LAYER_RATSNEST, pcbnew.LAYER_FOOTPRINTS_FR, pcbnew.LAYER_FOOTPRINTS_BK)])
call("board.IsFootprintLayerVisible", lambda: [board.IsFootprintLayerVisible(layer) for layer in (pcbnew.F_Cu, pcbnew.B_Cu)])


def visibility_round_trip():
    state = [board.IsElementVisible(pcbnew.LAYER_VIAS)]
    board.SetElementVisibility(pcbnew.LAYER_VIAS, False)
    state += [board.IsElementVisible(pcbnew.LAYER_VIAS), board.IsFootprintLayerVisible(pcbnew.F_Cu)]
    board.SetElementVisibility(pcbnew.LAYER_FOOTPRINTS_FR, False)
    state += [board.IsFootprintLayerVisible(pcbnew.F_Cu), board.IsFootprintLayerVisible(pcbnew.B_Cu)]
    board.SetVisibleAlls()
    state += [board.IsElementVisible(pcbnew.LAYER_VIAS), board.IsFootprintLayerVisible(pcbnew.F_Cu)]
    return state


call("board.visibility.round_trip", visibility_round_trip)


def highlight_round_trip():
    state = [board.IsHighLightNetON()]
    board.HighLightON()
    state.append(board.IsHighLightNetON())
    board.HighLightOFF()
    state.append(board.IsHighLightNetON())
    board.ResetNetHighLight()
    state.append(board.IsHighLightNetON())
    return state


call("board.highlight.round_trip", highlight_round_trip)
call("board.GetUserDefinedLayerCount", lambda: board.GetUserDefinedLayerCount())
call("board.GetNodesCount", lambda: [board.GetNodesCount(), board.GetNodesCount(-1), board.GetNodesCount(0), board.GetNodesCount(1), board.GetNodesCount(5)])
call("board.GetPadWithPressFitAttrCount", lambda: board.GetPadWithPressFitAttrCount())
call("board.GetPadWithCastellatedAttrCount", lambda: board.GetPadWithCastellatedAttrCount())
call("board.GetTrackWidthList", lambda: list(board.GetTrackWidthList()))
call("board.GetViasDimensionsList", lambda: [[via.m_Diameter, via.m_Drill] for via in board.GetViasDimensionsList()])
call("board.GetOutlinesChainingEpsilon", lambda: board.GetOutlinesChainingEpsilon())
call("board.GetUniqueZoneName", lambda: [board.GetUniqueZoneName(name) for name in ("", "x", "GND", "zone_1", "a_b_3")] + [board.GetUniqueZoneName(zone.GetZoneName()) for zone in board.Zones()][:6])
call("board.LayerDepth", lambda: [board.LayerDepth(a, b) for a in (pcbnew.F_Cu, pcbnew.In1_Cu, pcbnew.B_Cu) for b in (pcbnew.F_Cu, pcbnew.In1_Cu, pcbnew.B_Cu)])
DP_NAMES = ["D+", "D-", "USB_P", "USB_N", "CLK_P", "X+", "A", "", "DP", "DM", "a_n", "foo_P1", "N", "P", "+", "-", "D_P", "D_N", "TX1+", "TX1-", "net_N_x", "P_1", "N12", "12", "__"]
call("board.MatchDpSuffix", lambda: [board.MatchDpSuffix(name, "") for name in DP_NAMES + sorted(str(net) for net in board.GetNetsByName().keys())])
call("board.DpCoupledNet", lambda: sorted([str(net.GetNetname()), (str(board.DpCoupledNet(net).GetNetname()) if board.DpCoupledNet(net) else None)] for net in board.GetNetsByName().values()))
call("board.variants", lambda: [list(board.GetVariantNamesForUI()), board.HasVariant("x"), board.GetVariantDescription("x"), dict(board.GetProperties())])
def footprint_at_points():
    result = []
    for fp in list(board.GetFootprints())[:12]:
        box = fp.GetBoundingBox(False)
        centre = pcbnew.VECTOR2I(box.GetX() + box.GetWidth() // 2, box.GetY() + box.GetHeight() // 2)
        for layer in (pcbnew.F_Cu, pcbnew.B_Cu):
            for visible, ignore in ((True, False), (False, True)):
                found = board.GetFootprint(centre, layer, visible, ignore)
                result.append([fp.GetReference(), layer, visible, found.GetReference() if found else None])
    result.append(board.GetFootprint(pcbnew.VECTOR2I(-2000000000, -2000000000), pcbnew.F_Cu, True) is None)
    return result
call("board.GetFootprint", footprint_at_points)
def enabled_layer_writes():
    original = [int(layer) for layer in board.GetEnabledLayers().Seq()]
    copper, user = board.GetCopperLayerCount(), board.GetUserDefinedLayerCount()
    result = []

    def state():
        return [board.GetCopperLayerCount(), board.GetUserDefinedLayerCount(), [int(layer) for layer in board.GetEnabledLayers().Seq()]]

    def layer_set(layers):
        mask = pcbnew.LSET()
        for layer in layers:
            mask.AddLayer(layer)
        return mask

    for count in (copper + 2, copper + 4, copper):
        board.SetCopperLayerCount(count)
        result.append(["copper", count] + state())
    for count in (user + 1, user + 5, user):
        board.SetUserDefinedLayerCount(count)
        result.append(["user", count] + state())
    board.SetEnabledLayers(layer_set(original + [pcbnew.User_9, pcbnew.F_Fab]))
    result.append(["mask"] + state())
    board.SetEnabledLayers(layer_set(original))
    result.append(["restored"] + state())
    return result
call("board.SetEnabledLayers", enabled_layer_writes)
def zone_settings_values():
    settings = pcbnew.ZONE_SETTINGS()
    getters = [name for name in dir(settings) if name.startswith(("Get", "Has")) and name != "GetDefaultSettings"]
    attributes = [name for name in dir(settings) if name.startswith("m_") and name not in ("m_LayerProperties", "m_TeardropType", "m_Layers", "m_HatchOrientation")]
    def snapshot(item):
        return [[name, getattr(item, name)()] for name in getters] + [[name, getattr(item, name)] for name in attributes] + [["layers", [int(layer) for layer in item.m_Layers.Seq()]], ["angle", item.m_HatchOrientation.AsDegrees()]]
    result = [snapshot(settings), snapshot(pcbnew.ZONE_SETTINGS.GetDefaultSettings())]
    settings.SetCornerRadius(-5)
    settings.SetCornerRadius(1200000)
    settings.SetCornerSmoothingType(pcbnew.ZONE_SETTINGS.CORNER_SMOOTHING_FILLET)
    settings.SetPadConnection(pcbnew.ZONE_CONNECTION_FULL)
    settings.SetIslandRemovalMode(pcbnew.ISLAND_REMOVAL_MODE_AREA)
    settings.SetMinIslandArea(5000000)
    settings.SetIsRuleArea(True)
    settings.SetDoNotAllowVias(False)
    settings.SetDoNotAllowTracks(False)
    settings.SetDoNotAllowPads(False)
    settings.SetDoNotAllowZoneFills(False)
    settings.SetDoNotAllowFootprints(False)
    settings.SetPlacementAreaEnabled(True)
    settings.SetPlacementAreaSourceType(pcbnew.PLACEMENT_SOURCE_T_COMPONENT_CLASS)
    settings.SetPlacementAreaSource("class_a")
    settings.m_Name = "z"
    settings.m_ZoneMinThickness = 300000
    mask = pcbnew.LSET()
    mask.AddLayer(pcbnew.B_Cu)
    settings.m_Layers = mask
    result.append(snapshot(settings))
    other = pcbnew.ZONE_SETTINGS()
    other.CopyFrom(settings)
    result.append(snapshot(other))
    third = pcbnew.ZONE_SETTINGS()
    third.CopyFrom(settings, False)
    result.append(snapshot(third))
    return result
call("ZONE_SETTINGS", zone_settings_values)
call("pads.GetProperty", lambda: sorted({pad.GetProperty() for pad in board.GetPads()}))
def class_of_matrix():
    samples = [board, board.GetNetInfo().GetNetItem(0) if hasattr(board.GetNetInfo(), "GetNetItem") else None]
    for getter in (board.GetFootprints, board.GetPads, board.GetTracks, board.Zones, board.GetDrawings):
        seen = set()
        for item in getter():
            if item.GetClass() not in seen:
                seen.add(item.GetClass())
                samples.append(item)
    samples.append(None)
    names = ["BOARD", "BOARD_CONNECTED_ITEM", "FOOTPRINT", "NETINFO_ITEM", "PAD", "PCB_ARC", "PCB_DIM_ALIGNED", "PCB_DIM_ORTHOGONAL", "PCB_DIM_RADIAL", "PCB_DIM_LEADER", "PCB_DIM_CENTER", "PCB_FIELD", "PCB_GROUP", "PCB_SHAPE", "PCB_TEXT", "PCB_TEXTBOX", "PCB_TRACK", "PCB_VIA", "ZONE"]
    return [[name, sample.GetClass() if sample is not None else None] for name in names for sample in samples if getattr(pcbnew, name).ClassOf(sample)]


call("ClassOf.matrix", class_of_matrix)
call("board.user_units", lambda: [board.GetUserUnits(), board.GetBoardUse(), board.GetCurrentNetClassName(), board.GetCurrentVariant(), board.IsFootprintHolder(), [[marker.GetClass(), marker.SerializeToString(), marker.IsExcluded(), marker.GetPos(), marker.GetLayer(), marker.GetMarkerType(), marker.MarkerScale(), marker.GetBoundingBoxMarker()] for marker in board.Markers()], sorted(str(text) for text in board.GetDesignSettings().m_DrcExclusions)])


def units_round_trip():
    board.SetUserUnits(pcbnew.EDA_UNITS_INCH)
    state = [board.GetUserUnits()]
    board.SetUserUnits(pcbnew.EDA_UNITS_MM)
    return state + [board.GetUserUnits()]


call("board.user_units.round_trip", units_round_trip)
call("board.file_header", lambda: [board.GetFileFormatVersionAtLoad(), board.GetGenerator()])
call("board.footprints.size", lambda: len(board.GetFootprints()))
call("board.footprints.uuids", lambda: sorted(uuid_of(item) for item in board.GetFootprints()))
call("board.footprints.order", lambda: [uuid_of(item) for item in board.GetFootprints()])
call("board.pads.size", lambda: len(board.GetPads()))
call("board.tracks.size", lambda: board.Tracks().size())
call("board.tracks.order", lambda: [uuid_of(item) for item in board.GetTracks()])
call("board.tracks.types", lambda: sorted(set(item.Type() for item in board.GetTracks())))
call("board.drawings.size", lambda: board.Drawings().size())
call("board.drawings.order", lambda: [uuid_of(item) for item in board.GetDrawings()])
call("board.drawings.classes", lambda: sorted(item.GetClass() for item in board.GetDrawings()))
call("board.zones.size", lambda: len(board.Zones()))
call("board.GetAreaCount", lambda: board.GetAreaCount())
call("board.GetFirstFootprint", lambda: board.GetFirstFootprint())
call("board.GetTitleBlock.GetTitle", lambda: board.GetTitleBlock().GetTitle())
call("board.GetTitleBlock.GetDate", lambda: board.GetTitleBlock().GetDate())
call("board.GetTitleBlock.GetRevision", lambda: board.GetTitleBlock().GetRevision())
call("board.GetTitleBlock.GetCompany", lambda: board.GetTitleBlock().GetCompany())
call("board.GetTitleBlock.GetComment0", lambda: board.GetTitleBlock().GetComment(0))
call("board.GetBoardEdgesBoundingBox", lambda: board.GetBoardEdgesBoundingBox())
call("board.ComputeBoundingBox", lambda: board.ComputeBoundingBox())
call("board.ComputeBoundingBox.edges", lambda: board.ComputeBoundingBox(True))
for layer in sorted(int(layer) for layer in board.GetEnabledLayers().Seq()):
    call(f"board.GetLayerName({layer})", lambda: board.GetLayerName(layer))
    call(f"board.GetLayerID.{layer}", lambda: board.GetLayerID(board.GetLayerName(layer)))
call("board.GetLayerID.F.Cu", lambda: board.GetLayerID("F.Cu"))
call("board.GetLayerID.none", lambda: board.GetLayerID("No.Such.Layer"))
call("board.IsEmpty", lambda: board.IsEmpty())
for attribute in ["m_MinClearance", "m_MinConn", "m_TrackMinWidth", "m_ViasMinAnnularWidth", "m_ViasMinSize", "m_MinThroughDrill", "m_MicroViasMinSize", "m_MicroViasMinDrill", "m_HoleToHoleMin", "m_HoleClearance", "m_SilkClearance", "m_MinGrooveWidth", "m_MinSilkTextHeight", "m_MinSilkTextThickness", "m_CopperEdgeClearance", "m_MaxError", "m_SolderMaskToCopperClearance", "m_MinResolvedSpokes", "m_UseHeightForLengthCalcs"]:
    call(f"board.GetDesignSettings().{attribute}", lambda: getattr(board.GetDesignSettings(), attribute))
for layer in sorted(int(layer) for layer in board.GetEnabledLayers().Seq()):
    call(f"board.HasItemsOnLayer({layer})", lambda: board.HasItemsOnLayer(layer))
for layer in [0, 2, 5, 7, 25, 29, 31, 33, 35, 36, 44]:
    for name in ["GetLayerClass", "GetLineThickness", "GetTextSize", "GetTextThickness", "GetTextItalic", "GetTextUpright"]:
        call(f"board.GetDesignSettings().{name}({layer})", lambda: getattr(board.GetDesignSettings(), name)(layer))
for attribute in ["m_DimensionUnitsMode", "m_DimensionPrecision", "m_DimensionUnitsFormat", "m_DimensionTextPosition", "m_DimensionArrowLength", "m_DimensionExtensionOffset", "m_DimensionSuppressZeroes", "m_DimensionKeepTextAligned", "m_StyleFPFields", "m_StyleFPText", "m_StyleFPShapes", "m_StyleFPDimensions", "m_StyleFPBarcodes"]:
    call(f"board.GetDesignSettings().{attribute}", lambda: int(getattr(board.GetDesignSettings(), attribute)))
call("board.GetDesignSettings().GetDRCEpsilon()", lambda: board.GetDesignSettings().GetDRCEpsilon())
for attribute in ["m_TentViasFront", "m_TentViasBack", "m_CoverViasFront", "m_CoverViasBack", "m_PlugViasFront", "m_PlugViasBack", "m_CapVias", "m_FillVias", "m_AllowSoldermaskBridgesInFPs", "m_HasStackup", "m_UseConnectedTrackWidth", "m_TempOverrideTrackWidth", "m_CurrentViaType"]:
    call(f"board.GetDesignSettings().{attribute}", lambda: int(getattr(board.GetDesignSettings(), attribute)))
call("board.GetDesignSettings().m_TrackWidthList", lambda: [int(width) for width in board.GetDesignSettings().m_TrackWidthList])
call("board.GetDesignSettings().m_ViasDimensionsList", lambda: [(int(via.m_Diameter), int(via.m_Drill)) for via in board.GetDesignSettings().m_ViasDimensionsList])
for name in ["GetCopperLayerCount", "UseNetClassTrack", "UseNetClassVia", "UseNetClassDiffPair", "GetTrackWidthIndex", "GetViaSizeIndex", "GetDiffPairIndex", "GetCustomTrackWidth", "GetCustomViaSize", "GetCustomViaDrill", "UseCustomTrackViaSize", "GetCustomDiffPairWidth", "GetCustomDiffPairGap", "GetCustomDiffPairViaGap", "GetCurrentTrackWidth", "GetCurrentViaSize", "GetCurrentViaDrill", "GetCurrentDiffPairWidth", "GetCurrentDiffPairGap", "GetCurrentDiffPairViaGap", "GetCurrentNetClassName", "GetSmallestClearanceValue", "GetUserDefinedLayerCount", "GetBoardThickness", "GetHolePlatingThickness"]:
    call(f"board.GetDesignSettings().{name}()", lambda: getattr(board.GetDesignSettings(), name)())
call("board.GetDesignSettings().m_ZoneKeepExternalFillets", lambda: board.GetDesignSettings().m_ZoneKeepExternalFillets)
call("board.GetDesignSettings().diffpair_via_gap", lambda: (board.GetDesignSettings().SetDiffPairIndex(1), board.GetDesignSettings().GetCurrentDiffPairViaGap())[1])
call("board.GetDesignSettings().SetViaSizeIndex.GetCurrentViaSize", lambda: (board.GetDesignSettings().SetViaSizeIndex(1), board.GetDesignSettings().GetViaSizeIndex(), board.GetDesignSettings().GetCurrentViaSize(), board.GetDesignSettings().GetCurrentViaDrill(), board.GetDesignSettings().UseNetClassVia())[1:])
call("board.GetDesignSettings().SetTrackWidthIndex.GetCurrentTrackWidth", lambda: (board.GetDesignSettings().SetTrackWidthIndex(1), board.GetDesignSettings().GetTrackWidthIndex(), board.GetDesignSettings().GetCurrentTrackWidth(), board.GetDesignSettings().UseNetClassTrack())[1:])
call("board.GetDesignSettings().SetCustomTrackWidth", lambda: (board.GetDesignSettings().SetCustomTrackWidth(300000), board.GetDesignSettings().UseCustomTrackViaSize(True), board.GetDesignSettings().GetCurrentTrackWidth(), board.GetDesignSettings().UseNetClassTrack())[2:])
call("board.GetDesignSettings().SetDiffPairIndex", lambda: (board.GetDesignSettings().SetDiffPairIndex(1), board.GetDesignSettings().GetDiffPairIndex(), board.GetDesignSettings().GetCurrentDiffPairWidth(), board.GetDesignSettings().GetCurrentDiffPairGap(), board.GetDesignSettings().UseNetClassDiffPair())[1:])
LAYER_SAMPLE = [0, 1, 2, 3, 4, 5, 6, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 51, 60, 61, 127]
INT_LAYER_FUNCTIONS = ["IsValidLayer", "IsPcbLayer", "IsCopperLayer", "IsExternalCopperLayer", "IsInnerCopperLayer", "IsNonCopperLayer", "IsViaPadLayer", "IsHoleLayer", "IsSolderMaskLayer", "IsNetnameLayer", "IsZoneFillLayer", "IsPadCopperLayer", "IsViaCopperLayer", "IsClearanceLayer", "IsPointsLayer", "IsDCodeLayer"]
for name in INT_LAYER_FUNCTIONS:
    for layer in LAYER_SAMPLE + [-1, 128, 262, 265, 283, 300, 450, 600, 800, 1000, 1200, 1300]:
        call(f"{name}({layer})", lambda: getattr(pcbnew, name)(layer))
for layer in LAYER_SAMPLE:
    call(f"IsCopperLayer({layer},True)", lambda: pcbnew.IsCopperLayer(layer, True))
    for name in ["IsUserLayer", "IsFrontLayer", "IsBackLayer"]:
        call(f"{name}({layer})", lambda: getattr(pcbnew, name)(layer))
    for count in [0, 2, 4, 6, 32]:
        call(f"FlipLayer({layer},{count})", lambda: pcbnew.FlipLayer(layer, count))
    for other in [0, 2, 4, 6, 31]:
        call(f"IsCopperLayerLowerThan({layer},{other})", lambda: pcbnew.IsCopperLayerLowerThan(layer, other))
    if layer % 2 == 0:
        call(f"CopperLayerToOrdinal({layer})", lambda: pcbnew.CopperLayerToOrdinal(layer))
CAST_NAMES = ["BOARD_ITEM", "FOOTPRINT", "PAD", "PCB_ARC", "PCB_GROUP", "PCB_SHAPE", "PCB_TEXT", "PCB_TEXTBOX", "PCB_TRACK", "PCB_VIA", "ZONE"]
cast_items = list(board.GetFootprints())[:2] + list(board.GetTracks())[:6] + list(board.GetDrawings())[:6] + list(board.Zones())[:2] + list(board.Groups())[:1]
for item in cast_items:
    for name in CAST_NAMES:
        call(f"Cast_to_{name}({uuid_of(item)})", lambda: getattr(pcbnew, "Cast_to_" + name)(item))
for unit in range(0, 13):
    call(f"IsImperialUnit({unit})", lambda: pcbnew.IsImperialUnit(unit))
    call(f"IsMetricUnit({unit})", lambda: pcbnew.IsMetricUnit(unit))
for layer in LAYER_SAMPLE + [4, 5, 7, 9, 11, 13, 15, 17, 19, 21, 23, 25, 27, 29, 44, 45, 47]:
    call(f"board.GetLayerType({layer})", lambda: board.GetLayerType(layer))
    call(f"board.IsFrontLayer({layer})", lambda: board.IsFrontLayer(layer))
    call(f"board.IsBackLayer({layer})", lambda: board.IsBackLayer(layer))
call("board.GetCopperLayerStackMaxId()", lambda: board.GetCopperLayerStackMaxId())
for net_name in sorted(str(key) for key in board.GetNetsByName().keys())[:6]:
    call(f"board.GetNetcodeFromNetname({net_name})", lambda: board.GetNetcodeFromNetname(net_name))
for value in [0, 1, 12345678, -12345678, 1250000, 3500000.5]:
    for grid in [0.02, 0.1, 0.5, 1]:
        call(f"PutOnGridMM({value},{grid})", lambda: pcbnew.PutOnGridMM(value, grid))
    for grid in [1, 5, 25, 50]:
        call(f"PutOnGridMils({value},{grid})", lambda: pcbnew.PutOnGridMils(value, grid))
call("board.GetAllNetClasses()", lambda: board.GetAllNetClasses())
call("board.GetDesignSettings().m_NetSettings.GetDefaultNetclass()", lambda: board.GetDesignSettings().m_NetSettings.GetDefaultNetclass())
call("board.GetDesignSettings().m_NetSettings.GetNetclasses()", lambda: sorted(str(name) for name in board.GetDesignSettings().m_NetSettings.GetNetclasses()))
for net_name in sorted(str(key) for key in board.GetNetsByName().keys())[:6]:
    call(f"board.GetDesignSettings().m_NetSettings.GetEffectiveNetClass({net_name})", lambda: board.GetDesignSettings().m_NetSettings.GetEffectiveNetClass(net_name))
call("board.TracksInNet.type", lambda: type(board.TracksInNet(0)).__name__)
for code in sorted({track.GetNetCode() for track in board.GetTracks()})[:8]:
    call(f"board.TracksInNet({code})", lambda: [uuid_of(track) for track in board.TracksInNet(code)])
call("board.TracksInNet(none)", lambda: [uuid_of(track) for track in board.TracksInNet(99999)])
groups = list(board.Groups())
call("board.Groups().count", lambda: len(groups))
for group in sample(groups, uuid_of):
    identity = uuid_of(group)
    call(f"group[{identity}].GetName", lambda: group.GetName())
    call(f"group[{identity}].GetItemsDeque", lambda: sorted(uuid_of(member) for member in group.GetItemsDeque()))
    call(f"group[{identity}].ContainsItem", lambda: [group.ContainsItem(member) for member in list(group.GetItems())[:3]])
    call(f"group[{identity}].HasDesignBlockLink", lambda: group.HasDesignBlockLink())

footprints = list(board.GetFootprints())
for footprint in sample(footprints, uuid_of):
    reference = footprint.GetReference()
    call(f"board.FindFootprintByReference({reference})", lambda: board.FindFootprintByReference(reference))
items_of(footprints, "FOOTPRINT", FOOTPRINT_GETTERS)
for footprint in sample(footprints, uuid_of):
    identity = uuid_of(footprint)
    call(f"FOOTPRINT[{identity}].Pads", lambda: sorted(uuid_of(pad) for pad in footprint.Pads()))
    call(f"FOOTPRINT[{identity}].Pads.numbers", lambda: sorted(pad.GetNumber() for pad in footprint.Pads()))
    call(f"FOOTPRINT[{identity}].Pads.order", lambda: [uuid_of(pad) for pad in footprint.Pads()])
    call(f"FOOTPRINT[{identity}].GraphicalItems.size", lambda: len(list(footprint.GraphicalItems())))
    call(f"FOOTPRINT[{identity}].Reference.GetText", lambda: footprint.Reference().GetText())
    call(f"FOOTPRINT[{identity}].Value.GetText", lambda: footprint.Value().GetText())
    call(f"FOOTPRINT[{identity}].GetFPID.GetLibItemName", lambda: str(footprint.GetFPID().GetLibItemName()))
    call(f"FOOTPRINT[{identity}].GetFPID.GetLibNickname", lambda: str(footprint.GetFPID().GetLibNickname()))
    call(f"FOOTPRINT[{identity}].GetBoundingBox", lambda: footprint.GetBoundingBox(False))
    call(f"FOOTPRINT[{identity}].Pads.type", lambda: type(footprint.Pads()).__name__)
    call(f"FOOTPRINT[{identity}].GetUniquePadNumbers", lambda: [str(number) for number in footprint.GetUniquePadNumbers()] + [str(number) for number in footprint.GetUniquePadNumbers(True)])
    for getter in ("GetUniquePadCount", "GetPinCount", "HasThroughHolePads", "GetLikelyAttribute", "GetTypeName", "GetArea", "GetFilters", "GetPrivateLayers", "AllowMissingCourtyard", "AllowSolderMaskBridges", "GetReferenceAsString", "GetValueAsString", "GetName", "GetLibNickname", "IsNetTie", "GetDuplicatePadNumbersAreJumpers", "IsPlaced", "NeedsPlaced", "LegacyPadsLocked", "IsConflicting", "GetFlag", "TextOnly"):
        call(f"FOOTPRINT[{identity}].{getter}", lambda: str(getattr(footprint, getter)()) if getter == "GetTypeName" else getattr(footprint, getter)())
    call(f"FOOTPRINT[{identity}].GraphicalItems.type", lambda: type(footprint.GraphicalItems()).__name__)
    call(f"FOOTPRINT[{identity}].GraphicalItems.classes", lambda: sorted(item.GetClass() for item in footprint.GraphicalItems()))

pads = []
for footprint in footprints:
    pads.extend(footprint.Pads())
items_of(pads, "PAD", PAD_GETTERS)
items_of(pads, "PAD", ["GetPrimaryDrillSize", "GetPrimaryDrillSizeX", "GetPrimaryDrillSizeY", "GetPrimaryDrillShape", "GetPrimaryDrillStartLayer", "GetPrimaryDrillEndLayer", "GetSecondaryDrillSize", "GetSecondaryDrillShape", "GetSecondaryDrillStartLayer", "GetSecondaryDrillEndLayer", "GetTertiaryDrillSize", "GetTertiaryDrillShape", "GetTertiaryDrillStartLayer", "GetTertiaryDrillEndLayer", "GetLocalClearance", "GetLocalSolderMaskMargin", "GetLocalSolderPasteMargin", "GetLocalSolderPasteMarginRatio", "GetLocalZoneConnection", "GetZoneConnectionOverrides", "GetLocalThermalGapOverride", "GetLocalThermalSpokeWidthOverride", "GetPinFunction", "GetPinType", "GetUnconnectedLayerMode", "GetRemoveUnconnected", "GetKeepTopBottom"])
items_of(pads, "PAD", [("GetSize", (pcbnew.F_Cu,)), ("GetShape", (pcbnew.F_Cu,)), ("GetOffset", (pcbnew.F_Cu,))])

tracks = [item for item in board.GetTracks() if item.Type() == pcbnew.PCB_TRACE_T]
vias = [item for item in board.GetTracks() if item.Type() == pcbnew.PCB_VIA_T]
arcs = [item for item in board.GetTracks() if item.Type() == pcbnew.PCB_ARC_T]
items_of(tracks, "PCB_TRACK", TRACK_GETTERS)
items_of(vias, "PCB_VIA", VIA_GETTERS)
items_of(arcs, "PCB_ARC", ARC_GETTERS)
items_of(list(board.Zones()), "ZONE", ZONE_GETTERS)
drawings = list(board.GetDrawings())
items_of([item for item in drawings if item.GetClass() == "PCB_SHAPE"], "PCB_SHAPE", SHAPE_GETTERS)
EDA_SHAPE_COMMON = ["IsSolidFill", "GetFillMode", "GetFillModeProp", "IsAnyFill", "IsHatchedFill", "IsFilledForHitTesting", "GetLineColor", "GetFillColor", "GetCornerRadius", "IsClosed", "IsProxyItem", "ShowShape", "SHAPE_T_asString", "GetPointCount", "IsPolyShapeValid", "GetTopLeft", "GetBotRight", "EndsSwapped", "GetHatchLineSpacing", "GetHatchLineWidth", "GetEffectiveWidth", "GetPolyPoints", "GetSegmentAngle"]
EDA_SHAPE_KIND = {
    pcbnew.SHAPE_T_SEGMENT: ["GetLength"],
    pcbnew.SHAPE_T_ARC: ["GetLength", "IsClockwiseArc"],
    pcbnew.SHAPE_T_POLY: ["GetLength"],
    pcbnew.SHAPE_T_RECT: ["GetRectangleWidth", "GetRectangleHeight"],
}
for kind in sorted(EDA_SHAPE_KIND):
    items_of([item for item in drawings if item.GetClass() == "PCB_SHAPE" and item.GetShape() == kind], f"PCB_SHAPE.kind{kind}", EDA_SHAPE_COMMON + EDA_SHAPE_KIND[kind])
items_of([item for item in drawings if item.GetClass() == "PCB_SHAPE" and item.GetShape() not in EDA_SHAPE_KIND], "PCB_SHAPE.other", EDA_SHAPE_COMMON)
for item in sample([item for item in drawings if item.GetClass() == "PCB_SHAPE" and item.GetShape() == pcbnew.SHAPE_T_RECT], uuid_of):
    for degrees in (0, 90, 180, 270):
        call(f"PCB_SHAPE[{uuid_of(item)}].GetCornersInSequence({degrees})", lambda: item.GetCornersInSequence(pcbnew.EDA_ANGLE(degrees, pcbnew.DEGREES_T)))
items_of([item for item in drawings if item.GetClass() == "PCB_TEXT"], "PCB_TEXT", TEXT_GETTERS)
for value in (-1, 0, 1):
    call(f"EDA_TEXT.MapHorizJustify({value})", lambda: pcbnew.EDA_TEXT.MapHorizJustify(value))
    call(f"EDA_TEXT.MapVertJustify({value})", lambda: pcbnew.EDA_TEXT.MapVertJustify(value))
for href in ("#3", "page", "", "#", "x#y"):
    call(f"EDA_TEXT.IsGotoPageHref({href!r})", lambda: pcbnew.EDA_TEXT.IsGotoPageHref(href))
for destination in ("2", "", "a b"):
    call(f"EDA_TEXT.GotoPageHref({destination!r})", lambda: pcbnew.EDA_TEXT.GotoPageHref(destination))
levenshtein_texts = sample([item for item in drawings if item.GetClass() == "PCB_TEXT"], uuid_of)
for first in levenshtein_texts:
    for second in levenshtein_texts:
        call(f"PCB_TEXT[{uuid_of(first)}].Levenshtein({uuid_of(second)})", lambda: first.Levenshtein(second))
DIMENSION_GETTERS = ["GetStart", "GetEnd", "GetPosition", "GetPrefix", "GetSuffix", "GetOverrideText", "GetOverrideTextEnabled", "GetPrecision", "GetUnitsMode", "GetUnitsFormat", "GetSuppressZeroes", "GetArrowLength", "GetLineThickness", "GetExtensionOffset", "GetKeepTextAligned", "GetTextPositionMode", "GetArrowDirection", "GetMeasuredValue", "GetValueText", "GetUnits", "GetText", "GetTextPos", "GetLayer", "GetTextThickness", "GetTextAngleDegrees"]
dimensions = [item for item in drawings if item.GetClass().startswith("PCB_DIM_")]
items_of(dimensions, "PCB_DIMENSION", DIMENSION_GETTERS)
items_of([item for item in dimensions if item.GetClass() in ("PCB_DIM_ALIGNED", "PCB_DIM_ORTHOGONAL")], "PCB_DIM_ALIGNED", ["GetHeight", "GetExtensionHeight"])

nets = sorted(board.GetNetsByName().items(), key=lambda pair: str(pair[0]))
for name, net in nets[:SAMPLE]:
    call(f"NETINFO_ITEM[{name}].GetNetCode", lambda: net.GetNetCode())
    call(f"NETINFO_ITEM[{name}].GetNetname", lambda: net.GetNetname())
    call(f"NETINFO_ITEM[{name}].GetShortNetname", lambda: net.GetShortNetname())
    call(f"NETINFO_ITEM[{name}].GetNetClassName", lambda: net.GetNetClassName())
    call(f"board.FindNet({name})", lambda: board.FindNet(str(name)))


import hashlib

VOLATILE_PREFIXES = ("%TF.GenerationSoftware", "%TF.CreationDate", "G04 #@! TF.GenerationSoftware", "G04 #@! TF.CreationDate", "G04 Created by KiCad", "<title>SVG Image created as", "%%CreationDate")
BOARD_FOLDER = os.path.dirname(os.path.abspath(BOARD_PATH))


def relative(path):
    return os.path.relpath(path, BOARD_FOLDER).replace("\\", "/") if path else path


def plot_file_state(path):
    if not os.path.isfile(path):
        return None
    if path.endswith(".pdf"):
        import re
        import zlib

        with open(path, "rb") as handle:
            data = handle.read()
        streams = []
        for found in re.finditer(rb"stream\r?\n(.*?)\r?\nendstream", data, re.S):
            try:
                streams.append(zlib.decompressobj().decompress(found.group(1)))
            except zlib.error:
                streams.append(found.group(1))
        objects = re.sub(rb"stream\r?\n.*?\r?\nendstream", b"", data, flags=re.S)
        objects = re.sub(rb"/CreationDate \([^)]*\)|/ModDate \([^)]*\)|/ID \[[^]]*\]", b"", objects)
        objects = re.sub(rb"(?m)^(\d+|\d{10} \d{5} [nf] )\r?$", b"", objects)
        return [len(streams), hashlib.sha256(b"\n".join(streams)).hexdigest(), hashlib.sha256(objects).hexdigest()]
    with open(path, "rb") as handle:
        lines = handle.read().decode("utf-8").replace("\r\n", "\n").split("\n")
    kept = [line for line in lines if not line.startswith(VOLATILE_PREFIXES)]
    return [len(lines), len(kept), hashlib.sha256("\n".join(kept).encode("utf-8")).hexdigest()]


controller = pcbnew.PLOT_CONTROLLER(board)
call("plotctl.new.GetLayer", lambda: controller.GetLayer())
call("plotctl.new.IsPlotOpen", lambda: controller.IsPlotOpen())
call("plotctl.new.GetPlotFileName", lambda: controller.GetPlotFileName())
call("plotctl.new.GetPlotDirName", lambda: controller.GetPlotDirName())
call("plotctl.new.GetColorMode", lambda: controller.GetColorMode())
call("plotctl.new.PlotLayer", lambda: controller.PlotLayer())
call("plotctl.new.options.GetFormat", lambda: controller.GetPlotOptions().GetFormat())
call("plotctl.new.options.GetUseGerberProtelExtensions", lambda: controller.GetPlotOptions().GetUseGerberProtelExtensions())
call("plotctl.new.options.GetOutputDirectory", lambda: controller.GetPlotOptions().GetOutputDirectory())
call("plotctl.SetLayer", lambda: (controller.SetLayer(pcbnew.B_Cu), controller.GetLayer())[1])

PLOT_LAYERS = (
    (pcbnew.F_Cu, "F_Cu"),
    (pcbnew.B_Cu, "B_Cu"),
    (pcbnew.F_SilkS, "F_SilkS"),
    (pcbnew.B_Mask, "B_Mask"),
    (pcbnew.F_Paste, "F_Paste"),
    (pcbnew.Edge_Cuts, "Edge_Cuts"),
)


def plot_one(layer, suffix, configure=None, directory="plots", plot_format=pcbnew.PLOT_FORMAT_GERBER, color=None, layers=None):
    plotter = pcbnew.PLOT_CONTROLLER(board)
    options = plotter.GetPlotOptions()
    options.SetOutputDirectory(directory)
    if configure:
        configure(options)
    plotter.SetLayer(layer)
    opened = plotter.OpenPlotfile(suffix, plot_format, "sheet")
    state = [opened, plotter.IsPlotOpen(), relative(plotter.GetPlotFileName()), relative(plotter.GetPlotDirName())]
    if color is not None:
        plotter.SetColorMode(color)
        state.append(plotter.GetColorMode())
    state.append(plotter.PlotLayers(layers) if layers is not None else plotter.PlotLayer())
    plotter.ClosePlot()
    state.append(plotter.IsPlotOpen())
    state.append(plot_file_state(plotter.GetPlotFileName()))
    return ["T"] + state


for layer, suffix in PLOT_LAYERS:
    call(f"plotctl.gerber.{suffix}", lambda: plot_one(layer, suffix))
call("plotctl.gerber.protel.F_Cu", lambda: plot_one(pcbnew.F_Cu, "F_Cu", lambda options: options.SetUseGerberProtelExtensions(True), "protel"))
call("plotctl.gerber.protel.B_SilkS", lambda: plot_one(pcbnew.B_SilkS, "B_SilkS", lambda options: options.SetUseGerberProtelExtensions(True), "protel"))
call("plotctl.gerber.protel.Edge_Cuts", lambda: plot_one(pcbnew.Edge_Cuts, "Edge", lambda options: options.SetUseGerberProtelExtensions(True), "protel"))
call("plotctl.gerber.no_x2", lambda: plot_one(pcbnew.F_Cu, "nox2", lambda options: options.SetUseGerberAttributes(False), "variants"))
call("plotctl.gerber.no_netlist", lambda: plot_one(pcbnew.F_Cu, "nonet", lambda options: options.SetIncludeGerberNetlistInfo(False), "variants"))
call("plotctl.gerber.no_refs", lambda: plot_one(pcbnew.F_SilkS, "norefs", lambda options: options.SetPlotReference(False), "variants"))
call("plotctl.gerber.no_values", lambda: plot_one(pcbnew.F_SilkS, "novalues", lambda options: options.SetPlotValue(False), "variants"))
call("plotctl.gerber.precision5", lambda: plot_one(pcbnew.F_Cu, "p5", lambda options: options.SetGerberPrecision(5), "variants"))
call("plotctl.gerber.no_macros", lambda: plot_one(pcbnew.F_Cu, "nomacro", lambda options: options.SetDisableGerberMacros(True), "variants"))
call("plotctl.gerber.subtract_mask", lambda: plot_one(pcbnew.F_SilkS, "submask", lambda options: options.SetSubtractMaskFromSilk(True), "variants"))
call("plotctl.gerber.suffix_sanitized", lambda: plot_one(pcbnew.F_Cu, "  a/b.c:d  ", None, "variants"))
call("plotctl.gerber.empty_suffix", lambda: plot_one(pcbnew.F_Cu, "", None, "variants"))
def seq(layers):
    result = pcbnew.LSEQ()
    for layer in layers:
        result.push_back(layer)
    return result


VECTOR_FORMATS = (("svg", pcbnew.PLOT_FORMAT_SVG), ("ps", pcbnew.PLOT_FORMAT_POST), ("pdf", pcbnew.PLOT_FORMAT_PDF), ("dxf", pcbnew.PLOT_FORMAT_DXF))
for kind, plot_format in VECTOR_FORMATS:
    for layer, suffix in PLOT_LAYERS[:4]:
        call(f"plotctl.{kind}.{suffix}", lambda: plot_one(layer, suffix, None, kind, plot_format))
    call(f"plotctl.{kind}.common", lambda: plot_one(pcbnew.F_SilkS, "common", None, kind, plot_format, None, seq([pcbnew.F_SilkS, pcbnew.Edge_Cuts])))
    call(f"plotctl.{kind}.no_refs_values", lambda: plot_one(pcbnew.F_SilkS, "norefs", lambda options: (options.SetPlotReference(False), options.SetPlotValue(False)), kind, plot_format))
    call(f"plotctl.{kind}.frame", lambda: plot_one(pcbnew.F_Cu, "frame", lambda options: options.SetPlotFrameRef(True), kind, plot_format))
    call(f"plotctl.{kind}.color", lambda: plot_one(pcbnew.F_Cu, "color", None, kind, plot_format, True))
    call(f"plotctl.{kind}.color_options", lambda: plot_one(pcbnew.F_Cu, "coloropt", lambda options: options.SetBlackAndWhite(False), kind, plot_format))
    call(f"plotctl.{kind}.aux_origin", lambda: plot_one(pcbnew.F_Cu, "aux", lambda options: options.SetUseAuxOrigin(True), kind, plot_format))
    call(f"plotctl.{kind}.drill_none", lambda: plot_one(pcbnew.F_Cu, "drill", lambda options: options.SetDrillMarksType(pcbnew.DRILL_MARKS_NO_DRILL_SHAPE), kind, plot_format))
    call(f"plotctl.{kind}.drill_full", lambda: plot_one(pcbnew.F_Cu, "drillfull", lambda options: options.SetDrillMarksType(pcbnew.DRILL_MARKS_FULL_DRILL_SHAPE), kind, plot_format))
    call(f"plotctl.{kind}.subtract_mask", lambda: plot_one(pcbnew.F_SilkS, "submask", lambda options: options.SetSubtractMaskFromSilk(True), kind, plot_format))
    call(f"plotctl.{kind}.black", lambda: plot_one(pcbnew.F_Cu, "black", None, kind, plot_format, False))
for kind, plot_format in VECTOR_FORMATS[:3]:
    call(f"plotctl.{kind}.mirror", lambda: plot_one(pcbnew.F_Cu, "mirror", lambda options: options.SetMirror(True), kind, plot_format))
    call(f"plotctl.{kind}.negative", lambda: plot_one(pcbnew.F_Cu, "negative", lambda options: options.SetNegative(True), kind, plot_format))
call("plotctl.ps.a4", lambda: plot_one(pcbnew.F_Cu, "a4", lambda options: options.SetA4Output(True), "ps", pcbnew.PLOT_FORMAT_POST))
call("plotctl.dxf.mm", lambda: plot_one(pcbnew.F_Cu, "mm", lambda options: options.SetDXFPlotUnits(pcbnew.DXF_UNITS_MM), "dxf", pcbnew.PLOT_FORMAT_DXF))
call("plotctl.dxf.no_polygon", lambda: plot_one(pcbnew.F_Cu, "nopoly", lambda options: options.SetDXFPlotPolygonMode(False), "dxf", pcbnew.PLOT_FORMAT_DXF))
call("plotctl.gerber.no_directory", lambda: plot_one(pcbnew.F_Cu, "rootdir", None, ""))


def draw_one(plot_format, suffix, draw):
    controller = pcbnew.PLOT_CONTROLLER(board)
    controller.GetPlotOptions().SetOutputDirectory("plots")
    controller.SetLayer(pcbnew.F_Cu)
    controller.OpenPlotfile(suffix, plot_format, "sheet")
    plotter = controller.GetPlotter()
    result = draw(plotter)
    controller.ClosePlot()
    return ["T", result, plot_file_state(controller.GetPlotFileName())]


P = pcbnew.VECTOR2I
RED = pcbnew.COLOR4D(1, 0, 0, 1)
BLUE = pcbnew.COLOR4D(0, 0, 1, 0.5)
NO_FILL = pcbnew.FILL_T_NO_FILL
FILLED = pcbnew.FILL_T_FILLED_SHAPE
MM = 1000000
DRAWINGS = {
    "MoveTo_LineTo_FinishTo": lambda p: (p.SetCurrentLineWidth(200000), p.SetColor(RED), p.MoveTo(P(10 * MM, 10 * MM)), p.LineTo(P(30 * MM, 10 * MM)), p.FinishTo(P(30 * MM, 30 * MM)), True)[-1],
    "PenTo": lambda p: (p.SetCurrentLineWidth(150000), p.SetColor(RED), p.PenTo(P(10 * MM, 40 * MM), "U"), p.PenTo(P(40 * MM, 40 * MM), "D"), p.PenTo(P(40 * MM, 50 * MM), "D"), p.PenTo(P(0, 0), "Z"), True)[-1],
    "PenFinish": lambda p: (p.MoveTo(P(5 * MM, 5 * MM)), p.LineTo(P(8 * MM, 9 * MM)), p.PenFinish(), True)[-1],
    "Circle": lambda p: (p.SetColor(BLUE), p.Circle(P(50 * MM, 50 * MM), 12 * MM, NO_FILL, 200000), p.Circle(P(70 * MM, 50 * MM), 8 * MM, FILLED, 100000), True)[-1],
    "Rect": lambda p: (p.SetColor(RED), p.Rect(P(10 * MM, 10 * MM), P(40 * MM, 30 * MM), NO_FILL, 200000), p.Rect(P(50 * MM, 10 * MM), P(70 * MM, 30 * MM), FILLED, 0), p.Rect(P(10 * MM, 40 * MM), P(40 * MM, 60 * MM), NO_FILL, 200000, 3 * MM), True)[-1],
    "BezierCurve": lambda p: (p.SetColor(RED), p.BezierCurve(P(10 * MM, 10 * MM), P(20 * MM, 30 * MM), P(30 * MM, -10 * MM), P(40 * MM, 10 * MM), 100, 200000), True)[-1],
    "PlotPoly": lambda p: (p.SetColor(BLUE), p.PlotPoly([P(10 * MM, 10 * MM), P(30 * MM, 10 * MM), P(20 * MM, 25 * MM)], FILLED, 100000, None), p.PlotPoly([P(40 * MM, 10 * MM), P(60 * MM, 10 * MM), P(50 * MM, 25 * MM)], NO_FILL, 200000, None), True)[-1],
    "ThickSegment": lambda p: (p.SetColor(RED), p.ThickSegment(P(10 * MM, 10 * MM), P(50 * MM, 30 * MM), 800000, None), True)[-1],
    "ThickRect": lambda p: (p.SetColor(RED), p.ThickRect(P(10 * MM, 10 * MM), P(40 * MM, 30 * MM), 500000, None), True)[-1],
    "ThickCircle": lambda p: (p.SetColor(RED), p.ThickCircle(P(30 * MM, 30 * MM), 12 * MM, 500000, None), True)[-1],
    "FilledCircle": lambda p: (p.SetColor(RED), p.FilledCircle(P(30 * MM, 30 * MM), 6 * MM, None), True)[-1],
    "ThickOval": lambda p: (p.SetColor(RED), p.ThickOval(P(30 * MM, 30 * MM), P(10 * MM, 4 * MM), pcbnew.EDA_ANGLE(30, pcbnew.DEGREES_T), 300000, None), True)[-1],
    "FlashPadCircle": lambda p: (p.SetColor(RED), p.FlashPadCircle(P(30 * MM, 30 * MM), 3 * MM, None), True)[-1],
    "FlashPadRect": lambda p: (p.SetColor(RED), p.FlashPadRect(P(30 * MM, 30 * MM), P(3 * MM, 2 * MM), pcbnew.EDA_ANGLE(90, pcbnew.DEGREES_T), None), True)[-1],
    "FlashPadOval": lambda p: (p.SetColor(RED), p.FlashPadOval(P(30 * MM, 30 * MM), P(4 * MM, 2 * MM), pcbnew.EDA_ANGLE(45, pcbnew.DEGREES_T), None), True)[-1],
    "FlashPadRoundRect": lambda p: (p.SetColor(RED), p.FlashPadRoundRect(P(30 * MM, 30 * MM), P(4 * MM, 3 * MM), 600000, pcbnew.EDA_ANGLE(0, pcbnew.DEGREES_T), None), True)[-1],
    "Marker": lambda p: (p.SetColor(RED), [p.Marker(P((10 + 8 * shape) * MM, 20 * MM), 3 * MM, shape) for shape in range(8)], True)[-1],
    "Header": lambda p: (p.SetCreator("tester"), p.SetTitle("A title"), p.SetAuthor("Someone"), p.SetSubject("About"), True)[-1],
    "Getters": lambda p: (p.SetCurrentLineWidth(123456), p.SetColorMode(False), [p.GetColorMode(), p.GetCurrentLineWidth(), p.GetPlotterType(), p.GetIUsPerDecimil(), p.GetPlotterArcLowDef(), p.GetPlotterArcHighDef(), p.GetPlotMirrored(), p.GetPlotOffsetUserUnits().x, p.GetPlotOffsetUserUnits().y])[-1],
    "SetPlotMirrored": lambda p: (p.SetPlotMirrored(True), p.MoveTo(P(10 * MM, 10 * MM)), p.FinishTo(P(60 * MM, 10 * MM)), p.GetPlotMirrored())[-1],
    "SetLayerPolarity": lambda p: (p.SetLayerPolarity(False), p.MoveTo(P(10 * MM, 10 * MM)), p.FinishTo(P(60 * MM, 10 * MM)), True)[-1],
    "SetColorMode_Negative": lambda p: (p.SetColorMode(False), p.SetNegative(True), p.MoveTo(P(10 * MM, 10 * MM)), p.FinishTo(P(60 * MM, 10 * MM)), True)[-1],
}
for plot_format, tag, suffix in ((pcbnew.PLOT_FORMAT_SVG, "svg", "svg"), (pcbnew.PLOT_FORMAT_POST, "ps", "ps"), (pcbnew.PLOT_FORMAT_PDF, "pdf", "pdf"), (pcbnew.PLOT_FORMAT_DXF, "dxf", "dxf")):
    for name, draw in DRAWINGS.items():
        call(f"plotter.{tag}.{name}", lambda plot_format=plot_format, tag=tag, draw=draw, name=name: draw_one(plot_format, f"{tag}_{name}", draw))
    if tag != "pdf":
        call(f"plotter.{tag}.StartPlot", lambda plot_format=plot_format, tag=tag: draw_one(plot_format, f"{tag}_StartPlot", lambda p: p.StartPlot("2")))

def box(x, y, w, h):
    return pcbnew.BOX2I(P(x * MM, y * MM), P(w * MM, h * MM))


def triangle(x, y):
    poly = pcbnew.SHAPE_POLY_SET()
    poly.NewOutline()
    for dx, dy in ((0, 0), (6, 0), (3, 5)):
        poly.Append((x + dx) * MM, (y + dy) * MM)
    return poly


def text_attributes(italic=False, bold=False):
    attributes = pcbnew.TEXT_ATTRIBUTES()
    attributes.m_Size = P(2 * MM, 2 * MM)
    attributes.m_StrokeWidth = 200000
    attributes.m_Italic = italic
    attributes.m_Bold = bold
    attributes.m_Halign = pcbnew.GR_TEXT_H_ALIGN_LEFT
    return attributes


EXTRA_DRAWINGS = {
    "Layer": lambda p: (p.GetLayer(), p.SetLayer(pcbnew.F_Cu), p.GetLayer(), p.SetLayer(pcbnew.B_Cu), p.GetLayer())[2:],
    "Constants": lambda p: [p.DO_NOT_SET_LINE_WIDTH, p.USE_DEFAULT_LINE_WIDTH, p.MARKER_COUNT],
    "Header": lambda p: (p.AddLineToHeader("first"), p.AddLineToHeader("second"), p.ClearHeaderLinesList(), p.AddLineToHeader("third"), True)[-1],
    "Bookmark": lambda p: (p.Bookmark(box(10, 10, 20, 5), "mark one", "group"), p.Bookmark(box(10, 20, 20, 5), "mark two"), True)[-1],
    "HyperlinkBox": lambda p: (p.HyperlinkBox(box(10, 10, 20, 5), "https://example.org/a"), True)[-1],
    "Block": lambda p: (p.StartBlock(None), p.SetColor(RED), p.Circle(P(30 * MM, 30 * MM), 6 * MM, NO_FILL, 100000), p.EndBlock(None), True)[-1],
    "TextMode": lambda p: (p.SetTextMode(pcbnew.PLOT_TEXT_MODE_STROKE), p.SetTextMode(pcbnew.PLOT_TEXT_MODE_NATIVE), p.SetTextMode(pcbnew.PLOT_TEXT_MODE_PHANTOM), p.SetTextMode(pcbnew.PLOT_TEXT_MODE_DEFAULT), True)[-1],
    "SvgFormat": lambda p: (p.SetSvgCoordinatesFormat(4), p.MoveTo(P(10 * MM, 10 * MM)), p.FinishTo(P(33333333, 21111111)), True)[-1],
    "GerberFormat": lambda p: (p.SetGerberCoordinatesFormat(5), p.SetGerberCoordinatesFormat(6, True), p.MoveTo(P(10 * MM, 10 * MM)), p.FinishTo(P(33333333, 21111111)), True)[-1],
    "Viewport": lambda p: (p.SetViewport(P(5 * MM, 5 * MM), 10.0, 1.0, False), p.MoveTo(P(10 * MM, 10 * MM)), p.FinishTo(P(60 * MM, 10 * MM)), True)[-1],
    "ViewportMirror": lambda p: (p.SetViewport(P(0, 0), 10.0, 2.0, True), p.MoveTo(P(10 * MM, 10 * MM)), p.FinishTo(P(60 * MM, 10 * MM)), True)[-1],
    "ThickPoly": lambda p: (p.SetColor(RED), p.ThickPoly(triangle(10, 10), 300000, None), True)[-1],
    "FlashPadCustom": lambda p: (p.SetColor(RED), p.FlashPadCustom(P(12 * MM, 12 * MM), P(6 * MM, 5 * MM), pcbnew.EDA_ANGLE(0, pcbnew.DEGREES_T), triangle(10, 10), None), True)[-1],
    "PlotText": lambda p: (p.SetColor(RED), p.PlotText(P(10 * MM, 10 * MM), RED, "Hello", text_attributes()), True)[-1],
    "PlotTextItalicBold": lambda p: (p.SetColor(BLUE), p.PlotText(P(10 * MM, 20 * MM), BLUE, "Italic bold", text_attributes(True, True)), True)[-1],
    "Footprints": lambda p: (lambda fp: [p.WasFootprintPlotted(fp), p.MarkFootprintPlotted(fp), p.WasFootprintPlotted(fp), p.ClearPlottedFootprints(), p.WasFootprintPlotted(fp)])(list(board.GetFootprints())[0]),
    "Settings": lambda p: [type(p.PageSettings()).__name__, type(p.RenderSettings()).__name__],
}
for plot_format, tag in ((pcbnew.PLOT_FORMAT_SVG, "svg"), (pcbnew.PLOT_FORMAT_POST, "ps"), (pcbnew.PLOT_FORMAT_PDF, "pdf"), (pcbnew.PLOT_FORMAT_DXF, "dxf"), (pcbnew.PLOT_FORMAT_GERBER, "gbr")):
    for name, draw in EXTRA_DRAWINGS.items():
        if (tag == "ps" and name.startswith("Viewport")) or (tag == "gbr" and name == "ViewportMirror"):
            continue
        call(f"plotter2.{tag}.{name}", lambda plot_format=plot_format, tag=tag, draw=draw, name=name: draw_one(plot_format, f"x{tag}_{name}", draw))
call("plotter.class", lambda: [name for name in dir(pcbnew.PLOTTER) if not name.startswith("_")])
call("plotter.ctor", lambda: pcbnew.PLOTTER())

import re

VOLATILE_PATTERN = re.compile(r"(date|CreationDate|GenerationSoftware|\"Version\"|DRILL file|Created by|Created on|KiCad)", re.IGNORECASE)
RANDOM_UUID_PATTERN = re.compile(r"\(uuid \"([0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12})\"\)")


def is_volatile(line):
    if VOLATILE_PATTERN.search(line):
        return True
    found = RANDOM_UUID_PATTERN.search(line)
    return found is not None and found.group(1) not in SOURCE_UUIDS


def text_digest(path):
    with open(path, "rb") as handle:
        lines = handle.read().decode("utf-8", "replace").replace("\r\n", "\n").split("\n")
    kept = [line for line in lines if not is_volatile(line)]
    if RANDOM_SAVE_ORDER or any(found not in SOURCE_UUIDS for found in UUID_PATTERN.findall("\n".join(lines))):
        kept.sort()
    return [len(lines), len(kept), hashlib.sha256("\n".join(kept).encode("utf-8")).hexdigest()]


def directory_state(directory):
    full = os.path.join(BOARD_FOLDER, directory)
    if not os.path.isdir(full):
        return None
    return ["D"] + [[name, text_digest(os.path.join(full, name))] for name in sorted(os.listdir(full))]


def drill_run(label, make_writer, generate_drill=True, generate_map=False):
    directory = os.path.join("drill", label)
    writer = make_writer()
    os.makedirs(os.path.join(BOARD_FOLDER, directory), exist_ok=True)
    arguments = (generate_drill, generate_map, False) if isinstance(writer, pcbnew.GERBER_WRITER) else (generate_drill, generate_map)
    result = writer.CreateDrillandMapFilesSet(os.path.join(BOARD_FOLDER, directory), *arguments)
    return ["T", result, directory_state(directory)]


def excellon(metric=True, zeros=None, mirror=False, minimal=False, merge=False, route=None, map_format=None):
    def make():
        writer = pcbnew.EXCELLON_WRITER(board)
        if map_format is not None:
            writer.SetMapFileFormat(map_format)
        if route is not None:
            writer.SetRouteModeForOvalHoles(route)
        writer.SetOptions(mirror, minimal, pcbnew.VECTOR2I(0, 0), merge)
        writer.SetFormat(metric, pcbnew.EXCELLON_WRITER.DECIMAL_FORMAT if zeros is None else zeros, 3, 3)
        return writer

    return make


call("drill.constants", lambda: [pcbnew.GENDRILL_WRITER_BASE.DECIMAL_FORMAT, pcbnew.GENDRILL_WRITER_BASE.SUPPRESS_LEADING, pcbnew.GENDRILL_WRITER_BASE.SUPPRESS_TRAILING, pcbnew.GENDRILL_WRITER_BASE.KEEP_ZEROS, pcbnew.GENDRILL_WRITER_BASE.PTH_FILE, pcbnew.GENDRILL_WRITER_BASE.NPTH_FILE, pcbnew.GENDRILL_WRITER_BASE.MIXED_FILE])
call("drill.excellon.GetDrillFileExt", lambda: pcbnew.EXCELLON_WRITER(board).GetDrillFileExt())
call("drill.gerber.GetDrillFileExt", lambda: pcbnew.GERBER_WRITER(board).GetDrillFileExt())
call("drill.excellon.GetOffset", lambda: pcbnew.EXCELLON_WRITER(board).GetOffset())
call("drill.excellon.GetOffset.set", lambda: (lambda writer: (writer.SetOptions(False, False, pcbnew.VECTOR2I(100, 200), False), writer.GetOffset())[1])(pcbnew.EXCELLON_WRITER(board)))
call("drill.excellon.default", lambda: drill_run("default", excellon()))
call("drill.excellon.merged", lambda: drill_run("merged", excellon(merge=True)))
call("drill.excellon.mirror", lambda: drill_run("mirror", excellon(mirror=True)))
call("drill.excellon.minimal", lambda: drill_run("minimal", excellon(minimal=True)))
call("drill.excellon.inch", lambda: drill_run("inch", excellon(metric=False)))
call("drill.excellon.suppress_leading", lambda: drill_run("leading", excellon(zeros=pcbnew.EXCELLON_WRITER.SUPPRESS_LEADING)))
call("drill.excellon.suppress_trailing", lambda: drill_run("trailing", excellon(zeros=pcbnew.EXCELLON_WRITER.SUPPRESS_TRAILING)))
call("drill.excellon.keep_zeros", lambda: drill_run("keep", excellon(zeros=pcbnew.EXCELLON_WRITER.KEEP_ZEROS)))
call("drill.excellon.alternate_oval", lambda: drill_run("alternate", excellon(route=False)))
call("drill.excellon.map_gerber", lambda: drill_run("map_gerber", excellon(map_format=pcbnew.PLOT_FORMAT_GERBER), True, True))
call("drill.excellon.map_only", lambda: drill_run("map_only", excellon(map_format=pcbnew.PLOT_FORMAT_GERBER), False, True))
call("drill.excellon.nothing", lambda: drill_run("nothing", excellon(), False, False))
call("drill.gerber.precision6", lambda: drill_run("gerber_p6", lambda: (lambda writer: (writer.SetFormat(6), writer)[1])(pcbnew.GERBER_WRITER(board))))
call("drill.excellon.offset", lambda: drill_run("offset", lambda: (lambda writer: (writer.SetOptions(False, False, pcbnew.VECTOR2I(1000000, 2500000), False), writer.SetFormat(True, pcbnew.EXCELLON_WRITER.DECIMAL_FORMAT, 3, 3), writer)[2])(pcbnew.EXCELLON_WRITER(board))))
call("drill.gerber.offset", lambda: drill_run("gerber_offset", lambda: (lambda writer: (writer.SetOptions(pcbnew.VECTOR2I(1000000, 2500000)), writer.SetFormat(6), writer)[2])(pcbnew.GERBER_WRITER(board))))
call("drill.gerber.no_format", lambda: drill_run("gerber_unset", lambda: pcbnew.GERBER_WRITER(board)))
call("drill.gerber.precision5",lambda: drill_run("gerber_p5", lambda: (lambda writer: (writer.SetFormat(5), writer)[1])(pcbnew.GERBER_WRITER(board))))
call("drill.gerber.tenting_missing_argument", lambda: pcbnew.GERBER_WRITER(board).CreateDrillandMapFilesSet(BOARD_FOLDER, True, False))
call("drill.gerber.map", lambda: drill_run("gerber_map", lambda: (lambda writer: (writer.SetMapFileFormat(pcbnew.PLOT_FORMAT_GERBER), writer.SetFormat(6), writer)[2])(pcbnew.GERBER_WRITER(board)), True, True))


def text_state(text):
    lines = text.replace("\r\n", "\n").split("\n")
    kept = [line for line in lines if not is_volatile(line)]
    return [len(lines), len(kept), hashlib.sha256("\n".join(kept).encode("utf-8")).hexdigest()]


def place_run(*options, report=False, variant=None):
    exporter = pcbnew.PLACE_FILE_EXPORTER(board, *options)
    if variant is not None:
        exporter.SetVariant(variant)
    text = exporter.GenReportData() if report else exporter.GenPositionData()
    return ["T", text_state(text), exporter.GetFootprintCount()]


PLACE_DEFAULT = (True, False, False, False, False, True, True, False, False, False)
call("place.GetFrontSideName", lambda: pcbnew.PLACE_FILE_EXPORTER.GetFrontSideName())
call("place.GetBackSideName", lambda: pcbnew.PLACE_FILE_EXPORTER.GetBackSideName())
call("place.DecorateFilename", lambda: [pcbnew.PLACE_FILE_EXPORTER.DecorateFilename("base", front, back) for front in (False, True) for back in (False, True)])
call("place.ascii.mm", lambda: place_run(*PLACE_DEFAULT))
call("place.ascii.inch", lambda: place_run(False, *PLACE_DEFAULT[1:]))
call("place.csv", lambda: place_run(True, False, False, False, False, True, True, True, False, False))
call("place.top", lambda: place_run(True, False, False, False, False, True, False, False, False, False))
call("place.bottom", lambda: place_run(True, False, False, False, False, False, True, False, False, False))
call("place.no_side", lambda: place_run(True, False, False, False, False, False, False, False, False, False))
call("place.smd_only", lambda: place_run(True, True, False, False, False, True, True, False, False, False))
call("place.exclude_th", lambda: place_run(True, False, True, False, False, True, True, False, False, False))
call("place.exclude_dnp", lambda: place_run(True, False, False, True, False, True, True, False, False, False))
call("place.exclude_bom", lambda: place_run(True, False, False, False, True, True, True, False, False, False))
call("place.aux_origin", lambda: place_run(True, False, False, False, False, True, True, False, True, False))
call("place.negate_bottom_x", lambda: place_run(True, False, False, False, False, True, True, False, False, True))
call("place.report", lambda: place_run(*PLACE_DEFAULT, report=True))
call("place.report.inch", lambda: place_run(False, *PLACE_DEFAULT[1:], report=True))


def jobfile_run(name, files, method="CreateJobFile"):
    writer = pcbnew.GERBER_JOBFILE_WRITER(board)
    for layer, file_name in files:
        writer.AddGbrFile(layer, file_name)
    path = os.path.join(BOARD_FOLDER, f"{name}.gbrjob")
    result = getattr(writer, method)(path)
    return ["T", result, text_digest(path) if os.path.isfile(path) else None]


JOBFILE_LAYERS = ((pcbnew.F_Cu, "board-F_Cu.gbr"), (pcbnew.B_Cu, "board-B_Cu.gbr"), (pcbnew.F_SilkS, "board-F_SilkS.gbr"), (pcbnew.Edge_Cuts, "board-Edge_Cuts.gbr"))
call("jobfile.empty", lambda: jobfile_run("job_empty", ()))
call("jobfile.layers", lambda: jobfile_run("job_layers", JOBFILE_LAYERS))
call("jobfile.json", lambda: jobfile_run("job_json", JOBFILE_LAYERS, "WriteJSONJobFile"))


def ipc_run():
    path = os.path.join(BOARD_FOLDER, "ipc.d356")
    result = pcbnew.IPC356D_WRITER(board).Write(path)
    return ["T", result, text_digest(path) if os.path.isfile(path) else None]


call("ipc356d.Write", ipc_run)


def vrml_run(name, scale=1.0, unspecified=True, dnp=True, export_3d=False, relative=False, x=10.0, y=-20.0):
    path = os.path.join(BOARD_FOLDER, f"{name}.wrl")
    result = pcbnew.EXPORTER_VRML(board).ExportVRML_File(None, None, path, scale, unspecified, dnp, export_3d, relative, "models_" + name, x, y)
    return ["T", result, text_digest(path) if os.path.isfile(path) else None]


call("vrml.mm", lambda: vrml_run("vrml_mm"))
call("vrml.meters", lambda: vrml_run("vrml_m", 0.001))
call("vrml.inch_origin", lambda: vrml_run("vrml_in", 1 / 25.4, x=0.0, y=0.0))
call("vrml.no_unspecified", lambda: vrml_run("vrml_nounspec", unspecified=False))
call("vrml.no_dnp", lambda: vrml_run("vrml_nodnp", dnp=False))
call("vrml.export_3d_files", lambda: vrml_run("vrml_files", export_3d=True))
call("vrml.export_3d_files_relative", lambda: vrml_run("vrml_rel", export_3d=True, relative=True))



def report_state():
    path = os.path.join(BOARD_FOLDER, "drill", "report.rpt")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    writer = excellon()()
    result = writer.GenDrillReportFile(path)
    return ["T", result, text_digest(path) if os.path.isfile(path) else None]


call("drill.excellon.GenDrillReportFile", report_state)

EDIT_PATH = os.path.join(os.path.dirname(BOARD_PATH), "edited.kicad_pcb")


def pick(items):
    return sorted(items, key=uuid_of)[0] if items else None


def pad_state(footprint):
    return sorted((pad.GetNumber(), pad.GetPosition(), pad.GetOrientationDegrees()) for pad in footprint.Pads())


footprint = pick(board.GetFootprints())
if footprint is not None:
    origin = footprint.GetPosition()
    start = pcbnew.VECTOR2I(origin.x, origin.y)
    call("edit.fp.before.pads", lambda: pad_state(footprint))
    call("edit.fp.SetPosition", lambda: footprint.SetPosition(pcbnew.VECTOR2I(start.x + 1000000, start.y - 2000000)))
    call("edit.fp.after_move.GetPosition", lambda: footprint.GetPosition())
    call("edit.fp.after_move.pads", lambda: pad_state(footprint))
    call("edit.fp.after_move.GetBoundingBox", lambda: footprint.GetBoundingBox(False))
    call("edit.fp.SetOrientationDegrees", lambda: footprint.SetOrientationDegrees(90))
    call("edit.fp.after_turn.GetOrientationDegrees", lambda: footprint.GetOrientationDegrees())
    call("edit.fp.after_turn.pads", lambda: pad_state(footprint))
    call("edit.fp.Rotate", lambda: footprint.Rotate(pcbnew.VECTOR2I(start.x + 3000000, start.y + 1000000), pcbnew.EDA_ANGLE(30, pcbnew.DEGREES_T)))
    for label in ("GetPosition", "GetOrientationDegrees"):
        call(f"edit.fp.after_rotate.{label}", lambda: getattr(footprint, label)())
    call("edit.fp.after_rotate.pads", lambda: pad_state(footprint))
    call("edit.fp.after_rotate.GetBoundingBox", lambda: footprint.GetBoundingBox(False))
    call("edit.fp.Flip.top_bottom", lambda: footprint.Flip(pcbnew.VECTOR2I(start.x + 2000000, start.y + 5000000), pcbnew.FLIP_DIRECTION_TOP_BOTTOM))
    for label in ("GetPosition", "GetOrientationDegrees", "GetLayer", "IsFlipped"):
        call(f"edit.fp.after_flip.{label}", lambda: getattr(footprint, label)())
    call("edit.fp.after_flip.pads", lambda: pad_state(footprint))
    call("edit.fp.after_flip.GetBoundingBox", lambda: footprint.GetBoundingBox(False))
    call("edit.fp.Flip.left_right", lambda: footprint.Flip(pcbnew.VECTOR2I(start.x - 1000000, start.y), pcbnew.FLIP_DIRECTION_LEFT_RIGHT))
    for label in ("GetPosition", "GetOrientationDegrees", "GetLayer", "IsFlipped"):
        call(f"edit.fp.after_flip_lr.{label}", lambda: getattr(footprint, label)())
    call("edit.fp.after_flip_lr.pads", lambda: pad_state(footprint))
    call("edit.fp.SetReference", lambda: footprint.SetReference("ZZ99"))
    call("edit.fp.SetValue", lambda: footprint.SetValue("123k"))
    call("edit.fp.SetDNP", lambda: footprint.SetDNP(True))
    call("edit.fp.IsDNP", lambda: footprint.IsDNP())
    call("edit.fp.SetExcludedFromBOM", lambda: footprint.SetExcludedFromBOM(True))
    call("edit.fp.SetExcludedFromPosFiles", lambda: footprint.SetExcludedFromPosFiles(True))
    call("edit.fp.SetBoardOnly", lambda: footprint.SetBoardOnly(True))
    call("edit.fp.GetAttributes.after_setters", lambda: footprint.GetAttributes())
    call("edit.fp.SetDNP.false", lambda: footprint.SetDNP(False))
    call("edit.fp.GetAttributes.after_dnp_off", lambda: footprint.GetAttributes())
    call("edit.fp.SetAttributes", lambda: footprint.SetAttributes(pcbnew.FP_SMD | pcbnew.FP_EXCLUDE_FROM_BOM))
    call("edit.fp.GetAttributes.after_set", lambda: footprint.GetAttributes())
    call("edit.fp.IsExcludedFromBOM", lambda: footprint.IsExcludedFromBOM())
    call("edit.fp.IsExcludedFromPosFiles", lambda: footprint.IsExcludedFromPosFiles())
    call("edit.fp.IsBoardOnly", lambda: footprint.IsBoardOnly())
    call("edit.fp.SetKeywords", lambda: footprint.SetKeywords("alpha beta"))
    call("edit.fp.GetKeywords", lambda: footprint.GetKeywords())
    call("edit.fp.GetReference", lambda: footprint.GetReference())
    call("edit.fp.GetValue", lambda: footprint.GetValue())
    call("edit.fp.Reference.GetText", lambda: footprint.Reference().GetText())
    call("edit.fp.FindFootprintByReference", lambda: board.FindFootprintByReference("ZZ99") is not None and uuid_of(board.FindFootprintByReference("ZZ99")) == uuid_of(footprint))
    pad = pick(footprint.Pads())
    if pad is not None:
        call("edit.pad.SetSize", lambda: pad.SetSize(pcbnew.VECTOR2I(1234000, 2345000)))
        call("edit.pad.GetSize", lambda: pad.GetSize())
        call("edit.pad.SetShape", lambda: pad.SetShape(pcbnew.PAD_SHAPE_OVAL))
        call("edit.pad.GetShape", lambda: pad.GetShape())
        call("edit.pad.SetNumber", lambda: pad.SetNumber("77"))
        call("edit.pad.GetNumber", lambda: pad.GetNumber())
        call("edit.pad.SetDrillSize", lambda: pad.SetDrillSize(pcbnew.VECTOR2I(500000, 500000)))
        call("edit.pad.GetDrillSize", lambda: pad.GetDrillSize())
        call("edit.pad.SetPrimaryDrillSize", lambda: pad.SetPrimaryDrillSize(pcbnew.VECTOR2I(600000, 700000)))
        call("edit.pad.SetPrimaryDrillShape", lambda: pad.SetPrimaryDrillShape(pcbnew.PAD_DRILL_SHAPE_OBLONG))
        call("edit.pad.SetLocalClearance", lambda: pad.SetLocalClearance(123000))
        call("edit.pad.SetLocalSolderMaskMargin", lambda: pad.SetLocalSolderMaskMargin(45000))
        call("edit.pad.SetLocalSolderPasteMargin", lambda: pad.SetLocalSolderPasteMargin(-35000))
        call("edit.pad.SetLocalZoneConnection", lambda: pad.SetLocalZoneConnection(pcbnew.ZONE_CONNECTION_FULL))
        call("edit.pad.SetPinFunction", lambda: pad.SetPinFunction("CLK"))
        call("edit.pad.SetPinType", lambda: pad.SetPinType("input"))
        call("edit.pad.SetUnconnectedLayerMode", lambda: pad.SetUnconnectedLayerMode(pcbnew.UNCONNECTED_LAYER_MODE_REMOVE_ALL))
        for getter in ("GetPrimaryDrillSize", "GetPrimaryDrillShape", "GetLocalClearance", "GetLocalSolderMaskMargin", "GetLocalSolderPasteMargin", "GetLocalZoneConnection", "GetLocalThermalGapOverride", "GetPinFunction", "GetPinType", "GetUnconnectedLayerMode", "GetRemoveUnconnected", "GetKeepTopBottom"):
            call(f"edit.pad.after_set.{getter}", lambda: getattr(pad, getter)())

track = pick([item for item in board.GetTracks() if item.Type() == pcbnew.PCB_TRACE_T])
if track is not None:
    first = track.GetStart()
    start = pcbnew.VECTOR2I(first.x, first.y)
    call("edit.track.SetWidth", lambda: track.SetWidth(333000))
    call("edit.track.SetStart", lambda: track.SetStart(pcbnew.VECTOR2I(start.x + 100000, start.y + 200000)))
    call("edit.track.SetEnd", lambda: track.SetEnd(pcbnew.VECTOR2I(start.x + 5000000, start.y + 200000)))
    call("edit.track.SetLayer", lambda: track.SetLayer(pcbnew.B_Cu))
    for getter in ("GetWidth", "GetStart", "GetEnd", "GetLayer", "GetLength", "GetBoundingBox", "GetNetname"):
        call(f"edit.track.{getter}", lambda: getattr(track, getter)())
    centre = pcbnew.VECTOR2I(start.x + 2500000, start.y + 700000)
    call("edit.track.Rotate", lambda: track.Rotate(centre, pcbnew.EDA_ANGLE(37, pcbnew.DEGREES_T)))
    for getter in ("GetStart", "GetEnd", "GetLayer", "GetBoundingBox"):
        call(f"edit.track.after_rotate.{getter}", lambda: getattr(track, getter)())
    call("edit.track.Flip.top_bottom", lambda: track.Flip(centre, pcbnew.FLIP_DIRECTION_TOP_BOTTOM))
    for getter in ("GetStart", "GetEnd", "GetLayer", "GetBoundingBox"):
        call(f"edit.track.after_flip.{getter}", lambda: getattr(track, getter)())
    call("edit.track.Flip.left_right", lambda: track.Flip(centre, pcbnew.FLIP_DIRECTION_LEFT_RIGHT))
    for getter in ("GetStart", "GetEnd", "GetLayer", "GetBoundingBox"):
        call(f"edit.track.after_flip_lr.{getter}", lambda: getattr(track, getter)())

via = pick([item for item in board.GetTracks() if item.Type() == pcbnew.PCB_VIA_T])
if via is not None:
    position = via.GetPosition()
    call("edit.via.SetPosition", lambda: via.SetPosition(pcbnew.VECTOR2I(position.x + 300000, position.y + 400000)))
    call("edit.via.SetDrill", lambda: via.SetDrill(310000))
    call("edit.via.GetPosition", lambda: via.GetPosition())
    call("edit.via.GetDrill", lambda: via.GetDrill())
    call("edit.via.GetBoundingBox", lambda: via.GetBoundingBox())
    via_centre = pcbnew.VECTOR2I(position.x + 1000000, position.y - 500000)
    call("edit.via.Rotate", lambda: via.Rotate(via_centre, pcbnew.EDA_ANGLE(90, pcbnew.DEGREES_T)))
    call("edit.via.after_rotate.GetPosition", lambda: via.GetPosition())
    call("edit.via.Flip", lambda: via.Flip(via_centre, pcbnew.FLIP_DIRECTION_TOP_BOTTOM))
    call("edit.via.after_flip.GetPosition", lambda: via.GetPosition())
    call("edit.via.after_flip.GetLayerSet", lambda: sorted(via.GetLayerSet().Seq()))

text = pick([item for item in board.GetDrawings() if item.GetClass() == "PCB_TEXT"])
if text is not None:
    call("edit.text.SetText", lambda: text.SetText("edited text"))
    call("edit.text.GetText", lambda: text.GetText())
    call("edit.text.GetShownText", lambda: text.GetShownText(False))
    text_origin = text.GetPosition()
    text_centre = pcbnew.VECTOR2I(text_origin.x + 1500000, text_origin.y - 900000)
    call("edit.text.Move", lambda: text.Move(pcbnew.VECTOR2I(123456, -654321)))
    call("edit.text.after_move.GetPosition", lambda: text.GetPosition())
    call("edit.text.Rotate", lambda: text.Rotate(text_centre, pcbnew.EDA_ANGLE(30, pcbnew.DEGREES_T)))
    for getter in ("GetPosition", "GetTextAngleDegrees", "GetLayer", "IsMirrored"):
        call(f"edit.text.after_rotate.{getter}", lambda: getattr(text, getter)())
    call("edit.text.Flip", lambda: text.Flip(text_centre, pcbnew.FLIP_DIRECTION_TOP_BOTTOM))
    for getter in ("GetPosition", "GetTextAngleDegrees", "GetLayer", "IsMirrored", "GetHorizJustify"):
        call(f"edit.text.after_flip.{getter}", lambda: getattr(text, getter)())
    for getter in ("GetTextSize", "GetTextPos", "GetLineSpacing", "IsMultilineAllowed", "HasTextVars", "IsItalic", "IsBold", "IsVisible"):
        call(f"edit.text.before_set.{getter}", lambda: getattr(text, getter)())
    call("edit.text.SetTextSize", lambda: text.SetTextSize(pcbnew.VECTOR2I(1300000, 1100000)))
    call("edit.text.SetTextThickness", lambda: text.SetTextThickness(170000))
    call("edit.text.SetTextX", lambda: text.SetTextX(7000000))
    call("edit.text.SetTextY", lambda: text.SetTextY(9000000))
    call("edit.text.Offset", lambda: text.Offset(pcbnew.VECTOR2I(100000, -200000)))
    call("edit.text.SetItalic", lambda: text.SetItalic(True))
    call("edit.text.SetBold", lambda: text.SetBold(True))
    call("edit.text.after_bold.GetTextThickness", lambda: text.GetTextThickness())
    call("edit.text.SetBold.off", lambda: text.SetBold(False))
    call("edit.text.after_unbold.GetTextThickness", lambda: text.GetTextThickness())
    call("edit.text.SetBold.again", lambda: text.SetBold(True))
    call("edit.text.SetVisible", lambda: text.SetVisible(False))
    call("edit.text.SetLineSpacing", lambda: text.SetLineSpacing(1.25))
    call("edit.text.SetMultilineAllowed", lambda: text.SetMultilineAllowed(True))
    call("edit.text.SetTextWidth", lambda: text.SetTextWidth(1500000))
    call("edit.text.SetTextHeight", lambda: text.SetTextHeight(1400000))
    for getter in ("GetTextSize", "GetTextPos", "GetTextWidth", "GetTextHeight", "GetTextThickness", "GetLineSpacing", "IsMultilineAllowed", "IsItalic", "IsBold", "IsVisible", "GetPosition"):
        call(f"edit.text.after_set.{getter}", lambda: getattr(text, getter)())

shape = pick([item for item in board.GetDrawings() if item.GetClass() == "PCB_SHAPE"])
if shape is not None:
    shape_origin = shape.GetStart()
    shape_centre = pcbnew.VECTOR2I(shape_origin.x + 800000, shape_origin.y + 300000)
    call("edit.shape.Move", lambda: shape.Move(pcbnew.VECTOR2I(111111, 222222)))
    call("edit.shape.Rotate", lambda: shape.Rotate(shape_centre, pcbnew.EDA_ANGLE(45, pcbnew.DEGREES_T)))
    call("edit.shape.Flip", lambda: shape.Flip(shape_centre, pcbnew.FLIP_DIRECTION_LEFT_RIGHT))
    for getter in ("GetShape", "GetStart", "GetEnd", "GetLayer", "GetBoundingBox"):
        call(f"edit.shape.after_flip.{getter}", lambda: getattr(shape, getter)())

dimension = pick([item for item in board.GetDrawings() if item.GetClass() == "PCB_DIM_ALIGNED"])
if dimension is not None:
    call("edit.dimension.SetPrefix", lambda: dimension.SetPrefix("L="))
    call("edit.dimension.SetSuffix", lambda: dimension.SetSuffix("!"))
    call("edit.dimension.SetPrecision", lambda: dimension.SetPrecision(pcbnew.DIM_PRECISION_X_XX))
    call("edit.dimension.SetSuppressZeroes", lambda: dimension.SetSuppressZeroes(True))
    call("edit.dimension.SetUnitsMode", lambda: dimension.SetUnitsMode(pcbnew.DIM_UNITS_MODE_INCH))
    call("edit.dimension.SetUnitsFormat", lambda: dimension.SetUnitsFormat(pcbnew.DIM_UNITS_FORMAT_PAREN_SUFFIX))
    call("edit.dimension.SetArrowLength", lambda: dimension.SetArrowLength(900000))
    call("edit.dimension.SetLineThickness", lambda: dimension.SetLineThickness(123000))
    call("edit.dimension.SetKeepTextAligned", lambda: dimension.SetKeepTextAligned(False))
    for getter in DIMENSION_GETTERS:
        call(f"edit.dimension.after_set.{getter}", lambda: getattr(dimension, getter)())
    call("edit.dimension.SetOverrideText", lambda: dimension.SetOverrideText("manual"))
    call("edit.dimension.SetOverrideTextEnabled", lambda: dimension.SetOverrideTextEnabled(True))
    call("edit.dimension.after_override.GetText", lambda: dimension.GetText())
    call("edit.dimension.Update", lambda: dimension.Update())
    call("edit.dimension.after_update.GetText", lambda: dimension.GetText())

added = None


def add_track():
    global added
    added = pcbnew.PCB_TRACK(board)
    added.SetStart(pcbnew.VECTOR2I(10000000, 10000000))
    added.SetEnd(pcbnew.VECTOR2I(20000000, 10000000))
    added.SetWidth(250000)
    added.SetLayer(pcbnew.F_Cu)
    board.Add(added)


call("edit.new_track.default_width", lambda: pcbnew.PCB_TRACK(board).GetWidth())
call("edit.new_track.default_layer", lambda: pcbnew.PCB_TRACK(board).GetLayer())
before = board.Tracks().size()
call("edit.new_track.Add", add_track)
call("edit.new_track.count", lambda: board.Tracks().size() - before)
call("edit.new_track.found", lambda: sorted((item.GetStart(), item.GetEnd(), item.GetWidth(), item.GetLayer()) for item in board.GetTracks() if item.GetStart() == pcbnew.VECTOR2I(10000000, 10000000)))
call("edit.new_track.has_uuid", lambda: len(added.m_Uuid.AsString()) == 36)
call("edit.new_track.Remove", lambda: board.Remove(added))
call("edit.new_track.count_after_remove", lambda: board.Tracks().size() - before)

title_block = board.GetTitleBlock()
call("edit.title.SetTitle", lambda: title_block.SetTitle("Edited title"))
call("edit.title.SetComment", lambda: title_block.SetComment(0, "edited comment"))
call("edit.title.SetRevision", lambda: title_block.SetRevision("Z9"))
call("edit.title.GetTitle", lambda: board.GetTitleBlock().GetTitle())
call("edit.title.GetComment", lambda: board.GetTitleBlock().GetComment(0))

call("edit.SaveBoard", lambda: pcbnew.SaveBoard(EDIT_PATH, board))
reloaded = None


def load_reloaded():
    global reloaded
    reloaded = pcbnew.LoadBoard(EDIT_PATH)


def reloaded_items(getter):
    try:
        return list(getattr(reloaded, getter)())
    except Exception:
        return []


def board_parent(value):
    return "BOARD" if value == board.m_Uuid.AsString() else value


def duplicate_state(item):
    copy = item.Duplicate(False) if item.GetClass() == "FOOTPRINT" else item.Duplicate()
    state = [copy.GetClass(), copy.m_Uuid.AsString() != item.m_Uuid.AsString(), copy.GetLayer(), normalize(copy.GetPosition())]
    if hasattr(item, "Pads"):
        copy = pcbnew.Cast_to_FOOTPRINT(copy)
        pads, copy_pads = list(item.Pads()), list(copy.Pads())
        state += [len(copy_pads), all(pad.m_Uuid.AsString() != other.m_Uuid.AsString() for pad, other in zip(copy_pads, pads)), copy.GetReference()]
    return state


def clone_state(item):
    copy = item.Clone()
    return [copy.GetClass(), copy.m_Uuid.AsString() == item.m_Uuid.AsString(), normalize(copy.GetPosition())]


for label, pool in (("track", list(board.GetTracks())), ("shape", [entry for entry in board.GetDrawings() if entry.GetClass() == "PCB_SHAPE"]), ("footprint", list(board.GetFootprints()))):
    picked = pick(pool)
    if picked is not None:
        call(f"edit.{label}.Duplicate", lambda: duplicate_state(picked))
        call(f"edit.{label}.Clone", lambda: clone_state(picked))

def swap_state(first, second):
    uuids = [first.m_Uuid.AsString(), second.m_Uuid.AsString()]
    first.SwapItemData(second)
    swapped = [normalize(first.GetPosition()), normalize(second.GetPosition()), first.m_Uuid.AsString() == uuids[1], second.m_Uuid.AsString() == uuids[0], first.GetClass()]
    first.SwapItemData(second)
    return swapped + [first.m_Uuid.AsString() == uuids[0], second.m_Uuid.AsString() == uuids[1]]


for label, pool in (("track", list(board.GetTracks())), ("shape", [entry for entry in board.GetDrawings() if entry.GetClass() == "PCB_SHAPE"]), ("footprint", list(board.GetFootprints()))):
    same_class = [entry for entry in pool if pool and entry.GetClass() == pool[0].GetClass()]
    if len(same_class) >= 2:
        call(f"edit.{label}.SwapItemData", lambda: swap_state(same_class[0], same_class[1]))

for label, pool in (("track", list(board.GetTracks())), ("shape", list(board.GetDrawings())), ("pad", list(board.GetPads())), ("footprint", list(board.GetFootprints()))):
    for item in sample([entry for entry in pool if label != "shape" or entry.GetClass() == "PCB_SHAPE"], uuid_of):
        for method in ("GetMaxError", "BoardLayerCount", "BoardCopperLayerCount", "BoardLayerSet", "GetFPRelativePosition", "GetParentAsString"):
            call(f"{label}[{uuid_of(item)}].{method}", lambda: board_parent(getattr(item, method)()) if method == "GetParentAsString" else getattr(item, method)())

ZONE_FILL_SOURCE = os.path.join(os.path.dirname(BOARD_PATH), "zone_fill.kicad_pcb")
ZONE_FILL_PATH = os.path.join(os.path.dirname(BOARD_PATH), "zone_filled.kicad_pcb")
zone_count = len(board.Zones())
if 1 <= zone_count <= 6:
    zone_fill = {}

    def fill_zones():
        import shutil as _shutil

        _shutil.copyfile(BOARD_PATH, ZONE_FILL_SOURCE)
        zone_fill["board"] = pcbnew.LoadBoard(ZONE_FILL_SOURCE)
        return pcbnew.ZONE_FILLER(zone_fill["board"]).Fill(zone_fill["board"].Zones())

    call("edit.zone_fill.Fill", fill_zones)
    call("edit.zone_fill.save", lambda: pcbnew.SaveBoard(ZONE_FILL_PATH, zone_fill["board"]))
    call("edit.zone_fill.digest", lambda: text_digest(ZONE_FILL_PATH))

ZONE_SUBSET_SOURCE = os.path.join(os.path.dirname(BOARD_PATH), "zone_subset.kicad_pcb")
ZONE_SUBSET_PATH = os.path.join(os.path.dirname(BOARD_PATH), "zone_subset_filled.kicad_pcb")
if 2 <= zone_count <= 6:
    zone_subset = {}

    def fill_first_zone():
        import shutil as _shutil

        _shutil.copyfile(BOARD_PATH, ZONE_SUBSET_SOURCE)
        zone_subset["board"] = pcbnew.LoadBoard(ZONE_SUBSET_SOURCE)
        return pcbnew.ZONE_FILLER(zone_subset["board"]).Fill(list(zone_subset["board"].Zones())[:1])

    call("edit.zone_subset.Fill", fill_first_zone)
    call("edit.zone_subset.save", lambda: pcbnew.SaveBoard(ZONE_SUBSET_PATH, zone_subset["board"]))
    call("edit.zone_subset.digest", lambda: text_digest(ZONE_SUBSET_PATH))

call("edit.LoadBoard", load_reloaded)
call("edit.reloaded.footprints", lambda: len(reloaded.GetFootprints()))
call("edit.reloaded.tracks", lambda: reloaded.Tracks().size())
call("edit.reloaded.title", lambda: reloaded.GetTitleBlock().GetTitle())
call("edit.reloaded.comment", lambda: reloaded.GetTitleBlock().GetComment(0))
call("edit.reloaded.revision", lambda: reloaded.GetTitleBlock().GetRevision())
if footprint is not None:
    uuid = uuid_of(footprint)
    moved = [item for item in reloaded_items("GetFootprints") if uuid_of(item) == uuid]
    call("edit.reloaded.fp.found", lambda: len(moved))
    if moved:
        call("edit.reloaded.fp.GetPosition", lambda: moved[0].GetPosition())
        call("edit.reloaded.fp.GetOrientationDegrees", lambda: moved[0].GetOrientationDegrees())
        call("edit.reloaded.fp.GetReference", lambda: moved[0].GetReference())
        call("edit.reloaded.fp.GetValue", lambda: moved[0].GetValue())
        call("edit.reloaded.fp.pads", lambda: pad_state(moved[0]))
if track is not None:
    uuid = uuid_of(track)
    found = [item for item in reloaded_items("GetTracks") if uuid_of(item) == uuid]
    call("edit.reloaded.track.found", lambda: len(found))
    if found:
        for getter in ("GetWidth", "GetStart", "GetEnd", "GetLayer", "GetLength"):
            call(f"edit.reloaded.track.{getter}", lambda: getattr(found[0], getter)())
if text is not None:
    uuid = uuid_of(text)
    found = [item for item in reloaded_items("GetDrawings") if uuid_of(item) == uuid]
    call("edit.reloaded.text.found", lambda: len(found))
    if found:
        call("edit.reloaded.text.GetText", lambda: found[0].GetText())

import shutil
import tempfile


class SampleAction(pcbnew.ActionPlugin):
    def defaults(self):
        self.name = "Sample action"
        self.category = "Sample category"
        self.description = "Sample description"
        self.show_toolbar_button = True
        self.icon_file_name = "light.png"
        self.dark_icon_file_name = "dark.png"

    def Run(self):
        return "ran"


class PlainAction(pcbnew.ActionPlugin):
    pass


action = SampleAction()
plain = PlainAction()
for getter in ("GetName", "GetCategoryName", "GetDescription", "GetShowToolbarButton", "GetClassName", "Run"):
    call(f"plugin.action.{getter}", lambda: getattr(action, getter)())
call("plugin.action.GetIconFileName.light", lambda: action.GetIconFileName(False))
call("plugin.action.GetIconFileName.dark", lambda: action.GetIconFileName(True))
call("plugin.action.plain.GetName", lambda: plain.GetName())
call("plugin.action.plain.GetCategoryName", lambda: plain.GetCategoryName())
call("plugin.action.plain.GetIconFileName.dark", lambda: plain.GetIconFileName(True))
call("plugin.is_kicad_plugin", lambda: isinstance(action, pcbnew.KiCadPlugin))
call("plugin.file_plugin.is_kicad_plugin", lambda: isinstance(pcbnew.FilePlugin(), pcbnew.KiCadPlugin))
call("plugin.uUnits", lambda: list(pcbnew.uUnits))
call("plugin.uNumeric", lambda: list(pcbnew.uNumeric))

PARAMETER_CASES = [
    ("mm", "1.5"),
    ("mm", "1,5"),
    ("mils", "10"),
    ("integer", "7"),
    ("float", "2.25"),
    ("bool", "yes"),
    ("bool", "off"),
    ("string", "text"),
    ("degrees", "45"),
    ("percent", "50"),
    (["a", "b", "c"], "b"),
    (["a", "b", "c"], "z"),
]
for index, (units, default) in enumerate(PARAMETER_CASES):

    def parameter_state(units=units, default=default):
        parameter = pcbnew.FootprintWizardParameter("Page", "Name", units, default, hint="hint", designator="D")
        before = [parameter.units, parameter.raw_value, parameter.default, str(parameter)]
        try:
            converted = parameter.value
        except Exception as error:
            converted = type(error).__name__
        parameter.SetValue("")
        parameter.SetValue("3")
        after = [parameter.raw_value, str(parameter)]
        parameter.DefaultValue()
        return ["T", before, repr(converted), after, parameter.raw_value]

    call(f"plugin.parameter.{index}.{units if isinstance(units, str) else 'list'}", parameter_state)


def check_state(units, value, **limits):
    parameter = pcbnew.FootprintWizardParameter("Page", "Name", units, value, **limits)
    parameter.ClearErrors()
    parameter.Check()
    return list(parameter.error_list)


call("plugin.check.integer_multiple", lambda: check_state("integer", "7", multiple=2))
call("plugin.check.integer_text", lambda: check_state("integer", "x"))
call("plugin.check.mm_minimum", lambda: check_state("mm", "1", min_value=2))
call("plugin.check.mm_maximum", lambda: check_state("mm", "9", max_value=2))
call("plugin.check.bool_bad", lambda: check_state("bool", "maybe"))
call("plugin.check.unknown_units", lambda: check_state("furlong", "1"))


class SampleWizard(pcbnew.FootprintWizardPlugin):
    def defaults(self):
        pcbnew.FootprintWizardPlugin.defaults(self)
        self.name = "Sample wizard"
        self.description = "Sample wizard description"
        self.image = "sample.png"
        self.AddParam("Pads", "count", "integer", 4, multiple=2, min_value=2, max_value=40, designator="n")
        self.AddParam("Pads", "pitch", "mm", 1.27, hint="pad pitch", designator="p")
        self.AddParam("Body", "width", "mils", 300)
        self.AddParam("Body", "bold", "bool", "yes")
        self.AddParam("Body", "label", "string", "abc")
        self.AddParam("Body", "style", "round,square", "square")

    def GetValue(self):
        return "value"

    def BuildFootprint(self):
        self.module = "built"
        self.buildmessages = "built message"


wizard = SampleWizard()
for getter in ("GetName", "GetDescription", "GetImage", "GetReferencePrefix", "GetValue", "GetNumParameterPages", "GetBuildMessages", "Show"):
    call(f"plugin.wizard.{getter}", lambda: getattr(wizard, getter)())
call("plugin.wizard.pages", lambda: wizard.pages)
call("plugin.wizard.parameters", lambda: wizard.parameters)
call("plugin.wizard.values", lambda: wizard.values)
for page_index in range(2):
    for getter in ("GetParameterPageName", "GetParameterNames", "GetParameterValues", "GetParameterTypes", "GetParameterHints", "GetParameterDesignators", "GetParameterErrors"):
        call(f"plugin.wizard.page{page_index}.{getter}", lambda: getattr(wizard, getter)(page_index))
call("plugin.wizard.AddParam.duplicate", lambda: (wizard.AddParam("Pads", "count", "integer", 9), len(wizard.params))[1])
call("plugin.wizard.GetParam.missing", lambda: wizard.GetParam("Pads", "missing"))
call("plugin.wizard.GetParam.name", lambda: wizard.GetParam("Pads", "count").name)
call("plugin.wizard.SetParameterValues", lambda: wizard.SetParameterValues(0, ["8", "2,54", "extra"]))
call("plugin.wizard.parameters.after_set", lambda: wizard.parameters)
call("plugin.wizard.CheckParam", lambda: wizard.CheckParam("Pads", "count", min_value=10))
call("plugin.wizard.GetParameterErrors.after_check", lambda: wizard.GetParameterErrors(0))
call("plugin.wizard.AnyErrors", lambda: wizard.AnyErrors())
call("plugin.wizard.Show.with_errors", lambda: wizard.Show())
call("plugin.wizard.ResetWizard", lambda: wizard.ResetWizard())
call("plugin.wizard.GetParameterValues.after_reset", lambda: wizard.GetParameterValues(0))
call("plugin.wizard.GetFootprint", lambda: wizard.GetFootprint())
call("plugin.wizard.GetBuildMessages.after_build", lambda: wizard.GetBuildMessages())
call("plugin.wizard.base.GetValue", lambda: pcbnew.FootprintWizardPlugin().GetValue())
call("plugin.wizard.register", lambda: wizard.register())
call("plugin.wizard.deregister", lambda: wizard.deregister())

PLUGIN_ROOT = tempfile.mkdtemp(prefix="plugins-", dir=os.environ.get("TMP"))
GOOD_PLUGIN = """import pcbnew


class LoadedAction(pcbnew.ActionPlugin):
    def defaults(self):
        self.name = "Loaded action"
        self.category = "Loaded"

    def Run(self):
        return "loaded run"


INSTANCE = LoadedAction()
"""
os.makedirs(os.path.join(PLUGIN_ROOT, "plugins", "package_plugin"))
os.makedirs(os.path.join(PLUGIN_ROOT, "plugins", "not_a_package"))
for relative, text in (
    ("plugins/good_plugin.py", GOOD_PLUGIN),
    ("plugins/broken_plugin.py", "def broken(:\n"),
    ("plugins/raising_plugin.py", "raise ValueError('raised on import')\n"),
    ("plugins/ignored.txt", "text"),
    ("plugins/package_plugin/__init__.py", GOOD_PLUGIN),
    ("plugins/not_a_package/module.py", ""),
):
    with open(os.path.join(PLUGIN_ROOT, relative), "w", newline="\n") as handle:
        handle.write(text)


def in_root(path):
    return path.replace("\\", "/").replace(PLUGIN_ROOT.replace("\\", "/"), "<root>")


def plugin_lines(text):
    return sorted(in_root(line) for line in text.split(chr(10)) if "<root>" in in_root(line))


call("plugin.LoadPlugins", lambda: pcbnew.LoadPlugins(PLUGIN_ROOT.replace("\\", "/")))
call("plugin.KICAD_PLUGINS.names", lambda: sorted(pcbnew.KICAD_PLUGINS))
call("plugin.KICAD_PLUGINS.entry_keys", lambda: sorted(pcbnew.KICAD_PLUGINS["good_plugin"]))
call("plugin.KICAD_PLUGINS.filename", lambda: in_root(pcbnew.KICAD_PLUGINS["good_plugin"]["filename"]))
call("plugin.KICAD_PLUGINS.package_filename", lambda: in_root(pcbnew.KICAD_PLUGINS["package_plugin"]["filename"]))
call("plugin.KICAD_PLUGINS.dependencies", lambda: sorted(pcbnew.KICAD_PLUGINS["package_plugin"]["dependencies"]))
call("plugin.loaded.GetName", lambda: pcbnew.KICAD_PLUGINS["good_plugin"]["ModuleName"].INSTANCE.GetName())
call("plugin.loaded.Run", lambda: pcbnew.KICAD_PLUGINS["good_plugin"]["ModuleName"].INSTANCE.Run())
call("plugin.GetUnLoadableWizards", lambda: plugin_lines(pcbnew.GetUnLoadableWizards()))
call("plugin.GetWizardsSearchPaths", lambda: plugin_lines(pcbnew.GetWizardsSearchPaths()))
call("plugin.GetWizardsBackTrace", lambda: sorted(line.strip() for line in pcbnew.GetWizardsBackTrace().split("\n") if line.startswith(("SyntaxError", "ValueError"))))
call("plugin.NOT_LOADED_WIZARDS.attribute", lambda: plugin_lines(pcbnew.NOT_LOADED_WIZARDS))
call("plugin.LoadPlugins.second_run", lambda: (pcbnew.LoadPlugins(PLUGIN_ROOT.replace("\\", "/")), sorted(pcbnew.KICAD_PLUGINS))[1])
call("plugin.SETTINGS_MANAGER.GetUserSettingsPath.type", lambda: type(pcbnew.SETTINGS_MANAGER.GetUserSettingsPath()).__name__)
shutil.rmtree(PLUGIN_ROOT, ignore_errors=True)

# GetLayer is not compared: PCB_PLOT_PARAMS::m_layer is never set by its constructor or by the board file parser (pcbnew/pcb_plot_params.cpp), so KiCad returns uninitialised memory (-1 on one board, 1450470976 on another).
PLOT_GETTERS = (
    "GetA4Output",
    "GetAutoScale",
    "GetBlackAndWhite",
    "GetCreateGerberJobFile",
    "GetCrossoutDNPFPsOnFabLayers",
    "GetDXFMultiLayeredExportOption",
    "GetDXFPlotMode",
    "GetDXFPlotPolygonMode",
    "GetDXFPlotUnits",
    "GetDashedLineDashRatio",
    "GetDashedLineGapRatio",
    "GetDisableGerberMacros",
    "GetDrillMarksType",
    "GetFineScaleAdjustX",
    "GetFineScaleAdjustY",
    "GetFormat",
    "GetGerberPrecision",
    "GetHideDNPFPsOnFabLayers",
    "GetIncludeGerberNetlistInfo",
    "GetLayerSelection",
    "GetMirror",
    "GetNegative",
    "GetOutputDirectory",
    "GetPlotFPText",
    "GetPlotFrameRef",
    "GetPlotOnAllLayersSequence",
    "GetPlotPadNumbers",
    "GetPlotReference",
    "GetPlotValue",
    "GetScale",
    "GetScaleSelection",
    "GetSketchDNPFPsOnFabLayers",
    "GetSketchPadLineWidth",
    "GetSketchPadsOnFabLayers",
    "GetSkipPlotNPTH_Pads",
    "GetSubtractMaskFromSilk",
    "GetSvgFitPagetoBoard",
    "GetSvgPrecision",
    "GetTextMode",
    "GetUseAuxOrigin",
    "GetUseGerberProtelExtensions",
    "GetUseGerberX2format",
    "GetWidthAdjust",
)
plot_options = board.GetPlotOptions()
for getter in PLOT_GETTERS:
    call(f"plot.board.{getter}", lambda: getattr(plot_options, getter)())
fresh_options = pcbnew.PCB_PLOT_PARAMS()
for getter in PLOT_GETTERS:
    call(f"plot.fresh.{getter}", lambda: getattr(fresh_options, getter)())
call("plot.fresh.IsSameAs.fresh", lambda: fresh_options.IsSameAs(pcbnew.PCB_PLOT_PARAMS()))
call("plot.fresh.IsSameAs.board", lambda: fresh_options.IsSameAs(plot_options))
call("plot.board.IsSameAs.self", lambda: plot_options.IsSameAs(plot_options))
PLOT_SETTERS = (
    ("SetA4Output", "GetA4Output", (True, False, 1, 0)),
    ("SetAutoScale", "GetAutoScale", (True,)),
    ("SetBlackAndWhite", "GetBlackAndWhite", (False,)),
    ("SetCreateGerberJobFile", "GetCreateGerberJobFile", (False,)),
    ("SetDXFPlotMode", "GetDXFPlotMode", (0, 1)),
    ("SetDXFPlotUnits", "GetDXFPlotUnits", (0, 1)),
    ("SetDashedLineDashRatio", "GetDashedLineDashRatio", (5, 7.5)),
    ("SetDrillMarksType", "GetDrillMarksType", (0, 2)),
    ("SetFineScaleAdjustX", "GetFineScaleAdjustX", (2, 0.5)),
    ("SetFormat", "GetFormat", (0, 3, 5)),
    ("SetGerberPrecision", "GetGerberPrecision", (5, 4, 6, 7, 0)),
    ("SetMirror", "GetMirror", (True,)),
    ("SetOutputDirectory", "GetOutputDirectory", ("plots/", "")),
    ("SetPlotFrameRef", "GetPlotFrameRef", (True,)),
    ("SetScale", "GetScale", (2, 0.25)),
    ("SetScaleSelection", "GetScaleSelection", (0, 4, 9)),
    ("SetSketchPadLineWidth", "GetSketchPadLineWidth", (50000,)),
    ("SetSvgFitPageToBoard", "GetSvgFitPagetoBoard", (1, 0)),
    ("SetSvgPrecision", "GetSvgPrecision", (1, 3, 5, 6, 9)),
    ("SetTextMode", "GetTextMode", (0, 1, 2)),
    ("SetUseGerberAttributes", "GetUseGerberX2format", (False, True)),
    ("SetUseGerberProtelExtensions", "GetUseGerberProtelExtensions", (False,)),
    ("SetWidthAdjust", "GetWidthAdjust", (500, -3)),
)
for setter, getter, values in PLOT_SETTERS:
    for value in values:
        call(f"plot.set.{setter}.{value!r}", lambda: (getattr(fresh_options, setter)(value), getattr(fresh_options, getter)())[1])
call("plot.fresh.IsSameAs.after_sets", lambda: fresh_options.IsSameAs(pcbnew.PCB_PLOT_PARAMS()))
selection = pcbnew.LSET()
selection.AddLayer(pcbnew.F_Cu)
selection.AddLayer(pcbnew.Edge_Cuts)
call("plot.LSET.list_constructor", lambda: pcbnew.LSET([pcbnew.F_Cu, pcbnew.Edge_Cuts]))
call("plot.LSET.int_constructor", lambda: pcbnew.LSET(pcbnew.F_Cu))
call("plot.LSET.FmtHex", lambda: selection.FmtHex())
call("plot.LSET.FmtHex.copper", lambda: pcbnew.LSET.AllCuMask().FmtHex())
call("plot.LSET.FmtHex.all", lambda: pcbnew.LSET.AllLayersMask().FmtHex())
call("plot.LSET.FmtHex.empty", lambda: pcbnew.LSET().FmtHex())
call("plot.set.SetLayerSelection", lambda: (fresh_options.SetLayerSelection(selection), fresh_options.GetLayerSelection())[1])
call("plot.set.SetPlotOnAllLayersSequence", lambda: (fresh_options.SetPlotOnAllLayersSequence(pcbnew.LSEQ()), list(fresh_options.GetPlotOnAllLayersSequence()))[1])
call("plot.board.SetPlotOptions", lambda: (board.SetPlotOptions(fresh_options), board.GetPlotOptions().GetFormat())[1])
call("plot.board.GetPlotOptions.same", lambda: board.GetPlotOptions().IsSameAs(fresh_options))

TYPE_IDS = [-1, 0] + list(range(1, 106))
for type_id in TYPE_IDS:
    for function in ("BaseType", "IsNullType", "IsInstantiableType", "IsEeschemaType", "IsPcbnewType", "IsGerbviewType", "IsPageLayoutEditorType", "IsMiscType", "IsTypeCorrect"):
        call(f"typeinfo.{function}({type_id})", lambda: getattr(pcbnew, function)(type_id))
for layer in list(range(0, 64)) + [126, 127, 128, 129, 261, 262]:
    call(f"LayerName({layer})", lambda: pcbnew.LayerName(layer))
    call(f"GetNetnameLayer({layer})", lambda: pcbnew.GetNetnameLayer(layer))
for layer in range(-2, 64):
    call(f"Map3DLayerToPCBLayer({layer})", lambda: pcbnew.Map3DLayerToPCBLayer(layer))
    call(f"MapPCBLayerTo3DLayer({layer})", lambda: pcbnew.MapPCBLayerTo3DLayer(layer))
    call(f"BoardLayerFromLegacyId({layer})", lambda: pcbnew.BoardLayerFromLegacyId(layer))
for shape_type in range(0, 12):
    call(f"SHAPE_TYPE_asString({shape_type})", lambda: pcbnew.SHAPE_TYPE_asString(shape_type))
for flags in [0, 1, 5, 8, 16, 2048, 4096, 131072, 1 << 20, 1 << 28, 0xFFFFFFF, 1536]:
    call(f"EDAItemFlagsToString({flags})", lambda: pcbnew.EDAItemFlagsToString(flags))
for name, extension in [("foo", "txt"), ("foo.txt", "txt"), ("foo.TXT", "txt"), ("foo.", "txt"), ("Schematic_1.1", "kicad_sch"), ("", "pdf"), ("a.b.pdf", "pdf")]:
    call(f"EnsureFileExtension({name!r},{extension!r})", lambda: pcbnew.EnsureFileExtension(name, extension))
for text in ["abc", "héllo", ""]:
    call(f"IsUTF8({text!r})", lambda: pcbnew.IsUTF8(text))
for text in ["${REFERENCE}", "${}", "Foo", "${A B}", "x${A}", "${A}x", "${_a1}"]:
    call(f"IsGeneratedField({text!r})", lambda: pcbnew.IsGeneratedField(text))
for ref in ["", "R1", "a<b&c", "\"q\" 'x'"]:
    call(f"DescribeRef({ref!r})", lambda: pcbnew.DescribeRef(ref))
call("NilUuid", lambda: pcbnew.NilUuid())

V2 = pcbnew.VECTOR2I
SEG_CASES = [
    ((0, 0), (10, 10)),
    ((0, 10), (10, 0)),
    ((0, 0), (10, 0)),
    ((5, 0), (20, 0)),
    ((10, 0), (10, 10)),
    ((3, 3), (3, 3)),
    ((-1000000, -2000000), (3000000, 1500000)),
    ((-500000, 2500000), (2500000, -2500000)),
    ((0, 5), (10, 5)),
    ((1, 1), (7, 4)),
    ((2, 2), (9, 5)),
]
POINT_CASES = [(0, 0), (5, 5), (10, 0), (-3, 7), (3, 3), (1234567, -7654321), (10, 10), (4, 9)]
for index, ((ax, ay), (bx, by)) in enumerate(SEG_CASES):
    def seg(index=index, ax=ax, ay=ay, bx=bx, by=by):
        return pcbnew.SEG(V2(ax, ay), V2(bx, by))
    label = f"SEG[{index}]"
    for method in ("Length", "SquaredLength", "Center", "Reversed", "Index"):
        call(f"{label}.{method}", lambda: getattr(seg(), method)())
    call(f"{label}.ctor4", lambda: pcbnew.SEG(ax, ay, bx, by))
    call(f"{label}.ctor3.Index", lambda: pcbnew.SEG(V2(ax, ay), V2(bx, by), 7).Index())
    call(f"{label}.Reverse", lambda: (lambda s: (s.Reverse(), s)[1])(seg()))
    call(f"{label}.eq", lambda: seg() == pcbnew.SEG(V2(ax, ay), V2(bx, by)))
    call(f"{label}.ne", lambda: seg() != pcbnew.SEG(V2(bx, by), V2(ax, ay)))
    for px, py in POINT_CASES:
        point = f"{label}.P({px},{py})"
        for method in ("Side", "TCoef", "LineProject", "LineDistance", "NearestPoint", "ReflectPoint", "SquaredDistance", "Distance", "Contains", "PerpendicularSeg", "ParallelSeg"):
            call(f"{point}.{method}", lambda: getattr(seg(), method)(V2(px, py)))
        call(f"{point}.LineDistance.side", lambda: seg().LineDistance(V2(px, py), True))
    for slope, offset in ((1.0, 0.0), (-1.0, 10.0), (0.0, 5.0), (0.5, 1.0), (2.0, -3.0)):
        call(f"{label}.IntersectsLine({slope},{offset})", lambda: (lambda target: (seg().IntersectsLine(slope, offset, target), target))(V2(-9, -9)))
    for other_index, ((cx, cy), (dx, dy)) in enumerate(SEG_CASES):
        pair = f"{label}x{other_index}"
        def other(cx=cx, cy=cy, dx=dx, dy=dy):
            return pcbnew.SEG(V2(cx, cy), V2(dx, dy))
        for method in ("Intersects", "NearestPoint", "SquaredDistance", "Distance", "Contains", "Overlaps", "Collinear", "Angle", "ApproxCollinear", "ApproxParallel", "ApproxPerpendicular"):
            call(f"{pair}.{method}", lambda: getattr(seg(), method)(other()))
        call(f"{pair}.ApproxCollinear.5", lambda: seg().ApproxCollinear(other(), 5))
        for clearance in (-1, 0, 3, 1000000):
            call(f"{pair}.Collide({clearance})", lambda: seg().Collide(other(), clearance))

C4 = pcbnew.COLOR4D
COLOR_CASES = [(0.2, 0.4, 0.8, 1.0), (0.0, 0.0, 0.0, 1.0), (1.0, 1.0, 1.0, 1.0), (0.5, 0.5, 0.5, 0.5), (1.0, 0.0, 0.0, 1.0), (0.1, 0.9, 0.3, 0.25), (0.75, 0.25, 0.6, 0.0), (0.3333, 0.6667, 0.0431, 0.7)]
call("COLOR4D.default", lambda: C4())
call("COLOR4D.WHITE", lambda: C4.WHITE)
call("COLOR4D.BLACK", lambda: C4.BLACK)
call("COLOR4D.CLEAR", lambda: C4.CLEAR)
call("COLOR4D.UNSPECIFIED", lambda: C4.UNSPECIFIED)
for text in ["#ff8000", "#FF800080", "#336699", " #336699 ", "#12", "red", "rgb(10,20,30)", "rgba(10,20,30,0.5)", "rgb(10,20)", "rgb(300,0,0)", "#zzzzzz", "", "#abcdef01"]:
    if text in ("#ff8000", "#FF800080", "#336699", " #336699 ", "rgb(10,20,30)", "rgba(10,20,30,0.5)", "#abcdef01", "rgb(300,0,0)"):
        call(f"COLOR4D.ctor({text!r})", lambda: C4(text))
    call(f"COLOR4D.SetFromHexString({text!r})", lambda: (lambda c: (c.SetFromHexString(text), c))(C4()))
    call(f"COLOR4D.SetFromWxString({text!r})", lambda: (lambda c: (c.SetFromWxString(text), c))(C4()))
for index, values in enumerate(COLOR_CASES):
    def color(values=values):
        return C4(*values)
    label = f"COLOR4D[{index}]"
    call(f"{label}.ctor", lambda: color())
    for method in ("ToHexString", "ToCSSString", "GetBrightness", "RelativeLuminance", "Inverted"):
        call(f"{label}.{method}", lambda: getattr(color(), method)())
    for method in ("Invert", "Desaturate"):
        call(f"{label}.{method}", lambda: (lambda c: (getattr(c, method)(), c))(color()))
    for factor in (0.0, 0.3, 1.0):
        for method in ("Brightened", "Darkened", "WithAlpha"):
            call(f"{label}.{method}({factor})", lambda: getattr(color(), method)(factor))
        for method in ("Brighten", "Darken", "Saturate"):
            call(f"{label}.{method}({factor})", lambda: (lambda c: (getattr(c, method)(factor), c))(color()))
        call(f"{label}.Mix.WHITE({factor})", lambda: color().Mix(C4.WHITE, factor))
    for other_index, other_values in enumerate(COLOR_CASES):
        def other(other_values=other_values):
            return C4(*other_values)
        for method in ("Distance", "Compare", "LegacyMix"):
            call(f"{label}x{other_index}.{method}", lambda: getattr(color(), method)(other()))
        call(f"{label}x{other_index}.ContrastRatio", lambda: C4.ContrastRatio(color(), other()))
        call(f"{label}x{other_index}.Mix.0.6", lambda: color().Mix(other(), 0.6))
for hue, saturation, lightness in [(0.0, 1.0, 0.5), (120.0, 0.5, 0.5), (240.0, 0.25, 0.75), (359.0, 1.0, 0.1), (60.0, 0.0, 0.5), (30.0, 0.8, 0.9), (400.0, 0.5, 0.5), (200.0, 0.3, 1.0)]:
    call(f"COLOR4D.FromHSL({hue},{saturation},{lightness})", lambda: (lambda c: (c.FromHSL(hue, saturation, lightness), c))(C4()))
    call(f"COLOR4D.FromHSV({hue},{saturation},{lightness})", lambda: (lambda c: (c.FromHSV(hue, saturation, lightness), c))(C4()))
for red, green, blue, alpha in [(10, 20, 30, 0.5), (-5, 300, 128, 2.0), (255, 255, 255, 1.0), (0, 0, 0, 0.0), (1, 2, 3, 0.123456)]:
    call(f"COLOR4D.FromCSSRGBA({red},{green},{blue},{alpha})", lambda: (lambda c: (c.FromCSSRGBA(red, green, blue, alpha), c))(C4()))
for red, green, blue in [(10, 20, 30), (0, 0, 0), (255, 255, 255), (100, 150, 200), (73, 0, 0), (200, 200, 10), (255, 0, 255)]:
    call(f"COLOR4D.FindNearestLegacyColor({red},{green},{blue})", lambda: C4.FindNearestLegacyColor(red, green, blue))

V3 = pcbnew.VECTOR3D
VECTOR3_CASES = [(0, 0, 0), (1, 2, 3), (4, -5, 6), (3, 0, 4), (0.5, -0.25, 8.125), (-1e6, 2e-3, 7)]
call("VECTOR3D.default", lambda: V3())
for index, values in enumerate(VECTOR3_CASES):
    label = f"VECTOR3D[{index}]"
    call(f"{label}.ctor", lambda: V3(*values))
    call(f"{label}.Get", lambda: V3(*values).Get())
    call(f"{label}.EuclideanNorm", lambda: V3(*values).EuclideanNorm())
    call(f"{label}.SetAll", lambda: (lambda v: (v.SetAll(2.5), v))(V3(*values)))
    call(f"{label}.Set", lambda: (lambda v: (v.Set(7, 8, 9), v))(V3(*values)))
    if values != (0, 0, 0):
        call(f"{label}.Normalize", lambda: (lambda v: (v.Normalize(), v))(V3(*values)))
    for other_index, other_values in enumerate(VECTOR3_CASES):
        call(f"{label}x{other_index}.Cross", lambda: V3(*values).Cross(V3(*other_values)))
        call(f"{label}x{other_index}.eq", lambda: V3(*values) == V3(*other_values))
        call(f"{label}x{other_index}.ne", lambda: V3(*values) != V3(*other_values))

UNIT_SCALES = ["pcbIUScale", "schIUScale", "unityScale", "drawSheetIUScale", "gerbIUScale"]
UNIT_VALUES = [0, 1, -1, 25400, 1234567, 0.5, 3.14159265, 1e-7, 7]
UNIT_TEXTS = ["", "0", "1.5", "-1.5", "+2", "1,5", "1.2.3", ".5", "5.", "-", "10mm", "10 MM", "2.54cm", "5um", "5µm", "100mil", "10thou", "1in", "1oz", "90deg", "3.14rad", "10ps", "10fs", "5ps/in", "5ps/cm", "5ps/mm", "  7 mm  ", "abc", "1e5", "5 psx"]
UNIT_SMALL_TEXTS = ["", "0", "1", "1.5", "-1.5", ".5", "10mm", "5um", "100mil", "abc", "1.2.3"]
for scale_name in UNIT_SCALES:
    scale = getattr(pcbnew, scale_name)
    for attribute in ("IU_PER_MM", "IU_PER_MILS", "IU_PER_PS", "IU_PER_PS_PER_MM", "MM_PER_IU"):
        call(f"{scale_name}.{attribute}", lambda: getattr(scale, attribute))
    for value in (0, 1, -1, 7, 1234, -1234, 100000, 2147483):
        for method in ("IUTomm", "IUToMils", "MilsToIU"):
            call(f"{scale_name}.{method}({value})", lambda: getattr(scale, method)(value))
    for value in (0.0, 0.5, -0.5, 1.5, 0.0254, -2.54, 123.456):
        call(f"{scale_name}.mmToIU({value})", lambda: scale.mmToIU(value))
    for data_type in range(6):
        call(f"GetScaleForInternalUnitType({scale_name},{data_type})", lambda: pcbnew.GetScaleForInternalUnitType(scale, data_type))
        for value in (0, 1, -1, 1234567, 25400, 3):
            call(f"FormatInternalUnits({scale_name},{value},{data_type})", lambda: pcbnew.FormatInternalUnits(scale, value, data_type))
    call(f"FormatInternalUnits({scale_name},vec)", lambda: pcbnew.FormatInternalUnits(scale, pcbnew.VECTOR2I(1500000, -2540)))
    for unit in range(13):
        for value in UNIT_VALUES:
            call(f"ToUserUnit({scale_name},{unit},{value})", lambda: pcbnew.ToUserUnit(scale, unit, value))
            call(f"FromUserUnit({scale_name},{unit},{value})", lambda: pcbnew.FromUserUnit(scale, unit, value))
            for data_type in range(6):
                for add in ((False,) if data_type == 3 else (False, True)):
                    call(f"StringFromValue({scale_name},{unit},{value},{add},{data_type})", lambda: pcbnew.StringFromValue(scale, unit, value, add, data_type))
                    call(f"MessageTextFromValue({scale_name},{unit},{value},{add},{data_type})", lambda: pcbnew.MessageTextFromValue(scale, unit, value, add, data_type))
        for text in UNIT_TEXTS:
            for data_type in (0, 3, 4):
                call(f"DoubleValueFromString({scale_name},{unit},{text!r},{data_type})", lambda: pcbnew.DoubleValueFromString(scale, unit, text, data_type))
                call(f"ValueFromString({scale_name},{unit},{text!r},{data_type})", lambda: pcbnew.ValueFromString(scale, unit, text, data_type))
        provider = pcbnew.UNITS_PROVIDER(scale, unit)
        label = f"UNITS_PROVIDER({scale_name},{unit})"
        call(f"{label}.GetUserUnits", lambda: provider.GetUserUnits())
        call(f"{label}.GetIuScale", lambda: provider.GetIuScale().IU_PER_MM)
        call(f"{label}.GetTypeFromUnits", lambda: provider.GetTypeFromUnits(unit))
        for data_type in range(6):
            call(f"{label}.GetUnitsFromType({data_type})", lambda: provider.GetUnitsFromType(data_type))
            for value in (0, 1, -1, 25400, 0.5, 3.14159):
                call(f"{label}.StringFromValue({value},{data_type})", lambda: provider.StringFromValue(value, False, data_type))
                if data_type != 3:
                    call(f"{label}.StringFromValue.label({value},{data_type})", lambda: provider.StringFromValue(value, True, data_type))
                    call(f"{label}.MessageTextFromValue({value},{data_type})", lambda: provider.MessageTextFromValue(value, True, data_type))
                    call(f"{label}.MessageTextFromUnscaledValue({value},{data_type})", lambda: provider.MessageTextFromUnscaledValue(value, True, data_type))
                call(f"{label}.MessageTextFromValue.bare({value},{data_type})", lambda: provider.MessageTextFromValue(value, False, data_type))
            if data_type in (0, 3, 4, 5):
                for text in UNIT_SMALL_TEXTS:
                    call(f"{label}.ValueFromString({text!r},{data_type})", lambda: provider.ValueFromString(text, data_type))
        for text in UNIT_TEXTS:
            call(f"{label}.AngleValueFromString({text!r})", lambda: provider.AngleValueFromString(text))
        for degrees in (0, 90, 45.5, -10, 123.456):
            call(f"{label}.StringFromValue.angle({degrees})", lambda: provider.StringFromValue(pcbnew.EDA_ANGLE(degrees, pcbnew.DEGREES_T), True))
            call(f"{label}.MessageTextFromValue.angle({degrees})", lambda: provider.MessageTextFromValue(pcbnew.EDA_ANGLE(degrees, pcbnew.DEGREES_T), False))
        provider.SetUserUnits(1)
        call(f"{label}.SetUserUnits", lambda: provider.GetUserUnits())
for unit in range(13):
    for data_type in (0, 1, 2, 4, 5):
        call(f"GetText({unit},{data_type})", lambda: pcbnew.GetText(unit, data_type))
        call(f"GetLabel({unit},{data_type})", lambda: pcbnew.GetLabel(unit, data_type))
    call(f"GetText({unit})", lambda: pcbnew.GetText(unit))
    call(f"GetLabel({unit})", lambda: pcbnew.GetLabel(unit))
for text in UNIT_TEXTS:
    call(f"DoubleValueFromString({text!r})", lambda: pcbnew.DoubleValueFromString(text))
    call(f"ValueFromString({text!r})", lambda: pcbnew.ValueFromString(text))
    call(f"FetchUnitsFromString({text!r})", lambda: pcbnew.FetchUnitsFromString(text))
for degrees in (0, 90, 45.5, 1234, -10, 1e-7, 123456789.123456789, 0.1):
    call(f"FormatAngle({degrees})", lambda: pcbnew.FormatAngle(pcbnew.EDA_ANGLE(degrees, pcbnew.DEGREES_T)))
for degrees in (0, 90, 45.5, -10, 0.04, 123.456):
    for add in (False, True):
        call(f"MessageTextFromValue.angle({degrees},{add})", lambda: pcbnew.MessageTextFromValue(pcbnew.EDA_ANGLE(degrees, pcbnew.DEGREES_T), add))
call("GetUserUnits", lambda: pcbnew.GetUserUnits())
call("GetLanguage", lambda: pcbnew.GetLanguage())
for field in range(-1, 12):
    for translate in (False, True):
        call(f"GetDefaultFieldName({field},{translate})", lambda: pcbnew.GetDefaultFieldName(field, translate))
    call(f"GetCanonicalFieldName({field})", lambda: pcbnew.GetCanonicalFieldName(field))
for index in (0, 1, 42, -3, 1000):
    call(f"GetUserFieldName({index})", lambda: pcbnew.GetUserFieldName(index, False))
FIELD_NAMES = ["Reference", "reference", "REFERENCE", "Value", "value", "Manufacturer", "MANUFACTURER", "manufacturer", "", "Sheetname", "sheetname", "Description", "DESCRIPTION", "Datasheet", "Footprint", "Intersheetrefs"]
for first in FIELD_NAMES:
    for second in FIELD_NAMES:
        call(f"FieldNamesAreDuplicates({first!r},{second!r})", lambda: pcbnew.FieldNamesAreDuplicates(first, second))
for number in (-5, -1, 0, 1, 5, 2, 3):
    call(f"ToHAlignment({number})", lambda: pcbnew.ToHAlignment(number))
    call(f"GetFlippedAlignment({number})", lambda: pcbnew.GetFlippedAlignment(number))
call("JoinExtensions", lambda: pcbnew.JoinExtensions(["a", "b"]))
for connection in range(-2, 8):
    call(f"PrintZoneConnection({connection})", lambda: pcbnew.PrintZoneConnection(connection))
for layer in (0, 1, 5, 31, 50, 261, 300, 1000, 2147483647):
    call(f"ToLAYER_ID({layer})", lambda: pcbnew.ToLAYER_ID(layer))
for layer in (261, 262, 300, 500, 1094, 1095):
    call(f"ToGalLayer({layer})", lambda: pcbnew.ToGalLayer(layer))
call("IsActionRunning", lambda: pcbnew.IsActionRunning())
call("WarnUserIfOperatingSystemUnsupported", lambda: pcbnew.WarnUserIfOperatingSystemUnsupported())
call("SetOpenGLInfo", lambda: pcbnew.SetOpenGLInfo("renderer", "vendor", "version"))
call("SetOpenGLBackendInfo", lambda: pcbnew.SetOpenGLBackendInfo("backend"))
call("wxGetDefaultPyEncoding", lambda: pcbnew.wxGetDefaultPyEncoding())
call("wxSetDefaultPyEncoding", lambda: (pcbnew.wxSetDefaultPyEncoding("utf-8"), pcbnew.wxGetDefaultPyEncoding()))
call("GetCurrentSelection", lambda: len(list(pcbnew.GetCurrentSelection())))
os.environ["KELVIN_PCBNEW_VAR"] = "abc"
os.environ["KELVIN_PCBNEW_PATHVAR"] = "C:/x/y"
PATH_TEXTS = ["", "plain", "a${KELVIN_PCBNEW_VAR}b", "$KELVIN_PCBNEW_VAR", "a${KELVIN_PCBNEW_VAR", "a$(KELVIN_PCBNEW_VAR)b", "${KELVIN_PCBNEW_PATHVAR}/z", "x\${KELVIN_PCBNEW_VAR}y", "${NO_SUCH_KELVIN_VAR}", "$NO_SUCH_KELVIN_VAR", "a$", "$", "${", "$(", "${}", "${KELVIN_PCBNEW_VAR}${KELVIN_PCBNEW_VAR}", "~", "~/q", "~\q", "~x", "%KELVIN_PCBNEW_VAR%", "100%", "a b ${KELVIN_PCBNEW_VAR} c", "${KICAD_SYMBOL_DIR}", "${KICAD9_SYMBOL_DIR}", "${KICAD9_3RD_PARTY}/a", "${KISYS3DMOD}", "${KICAD9_FOOTPRINT_DIR}", "\$KELVIN_PCBNEW_VAR", "${A:B}", "${KELVIN_PCBNEW_VAR:x}"]
for text in PATH_TEXTS:
    call(f"ExpandEnvVarSubstitutions({text!r})", lambda: pcbnew.ExpandEnvVarSubstitutions(text, None))
    call(f"ExpandEnvVarSubstitutions.noescape({text!r})", lambda: pcbnew.ExpandEnvVarSubstitutions(text, None, False))
    call(f"ExpandPathVariables({text!r})", lambda: pcbnew.ExpandPathVariables(text, None))
    call(f"ResolveProjectPath({text!r})", lambda: pcbnew.ResolveProjectPath(text, None))
FIELD_TEXTS = ["", "plain", "${A}", "${A}-${B}", "${A:x}", "${}", "${A", "\${A}", "x${A${B}}y", "@{1+2}", "${A}@{B}", "$A", "${ERC_WARNING A}"]
for text in FIELD_TEXTS:
    call(f"GetGeneratedFieldDisplayName({text!r})", lambda: pcbnew.GetGeneratedFieldDisplayName(text))
    call(f"ExpandTextVars({text!r})", lambda: pcbnew.ExpandTextVars(text, None))
call("colorRefs", lambda: (lambda c: [type(c).__name__, c.m_Blue, c.m_Green, c.m_Red, c.m_Numcolor, c.m_ColorName, c.m_LightColor])(pcbnew.colorRefs()))
for item in sample(list(board.GetDrawings()), uuid_of):
    call(f"new_clone[{uuid_of(item)}]", lambda: (lambda clone: [clone.GetClass(), clone.m_Uuid.AsString() == item.m_Uuid.AsString()])(pcbnew.new_clone(item)))
VALUE_CLASSES = {
    "intVector": lambda i: i,
    "VECTOR_VECTOR2I": lambda i: pcbnew.VECTOR2I(i, i + 1),
    "wxPoint_Vector": lambda i: pcbnew.wxPoint(i, i + 2),
    "KIID_VECT_LIST": lambda i: pcbnew.KIID("00000000-0000-0000-0000-00000000000%d" % i),
}
POINTER_CLASSES = ["base_seqVect", "VIA_DIMENSION_Vector", "VECTOR_SHAPEPTR", "VECTOR_FP_3DMODEL", "PADS_VEC", "TRACKS_VEC", "ZONES", "MARKERS", "PCB_FIELD_VEC", "GROUPS", "GENERATORS", "FOOTPRINTS", "PCB_FIELDS", "PCB_POINTS"]
DEQUE_CLASSES = ["GROUPS", "GENERATORS", "FOOTPRINTS", "PCB_FIELDS", "PCB_POINTS"]
for class_name, make in VALUE_CLASSES.items():
    container = getattr(pcbnew, class_name)
    label = f"{class_name}"
    call(f"{label}.new", lambda: (lambda v: [v.size(), v.empty(), len(v), list(v)])(container()))
    call(f"{label}.new3", lambda: (lambda v: [v.size(), len(list(v)), [len(item.AsString()) for item in v] if class_name == "KIID_VECT_LIST" else list(v)])(container(3)))
    call(f"{label}.new_fill", lambda: (lambda v: [v.size(), list(v)])(container(3, make(5))))
    call(f"{label}.new_list", lambda: list(container([make(1), make(2), make(3)])))
    call(f"{label}.new_copy", lambda: list(container(container([make(1), make(2)]))))
    call(f"{label}.new_bad", lambda: container(["a"]))
    def sequence():
        v = container()
        v.append(make(3)); v.push_back(make(4)); v.append(make(5))
        return [v.size(), list(v), v.front(), v.back(), v[0], v[-1], list(v[1:3]), make(4) in v, bool(v), v.capacity() >= 3]
    call(f"{label}.sequence", sequence)
    call(f"{label}.pop", lambda: (lambda v: [v.pop(), v.size(), list(v)])(container([make(1), make(2), make(3)])))
    call(f"{label}.pop_back", lambda: (lambda v: (v.pop_back(), list(v))[1])(container([make(1), make(2)])))
    call(f"{label}.pop_empty", lambda: container().pop())
    call(f"{label}.oob", lambda: container([make(1)])[3])
    def edits():
        v = container([make(1), make(2), make(3), make(4)])
        v.assign(2, make(9)); first = list(v)
        v.resize(4); second = list(v)
        v.resize(5, make(6)); third = list(v)
        v.reserve(10); capacity = v.capacity() >= 5
        v.clear()
        if class_name == "KIID_VECT_LIST":
            return [first, len(second), len(third), capacity, list(v), v.empty()]
        return [first, second, third, capacity, list(v), v.empty()]
    call(f"{label}.edits", edits)
    def swapped():
        a = container([make(1), make(2)]); b = container([make(3)])
        a.swap(b)
        return [list(a), list(b)]
    call(f"{label}.swap", swapped)
    def indexed():
        v = container([make(1), make(2), make(3)])
        v[1] = make(8); del v[0]
        return [list(v), v[0]]
    call(f"{label}.index", indexed)
    call(f"{label}.insert", lambda: (lambda v: (v.insert(v.begin(), make(7)), list(v))[1])(container([make(1), make(2)])))
    call(f"{label}.erase", lambda: (lambda v: (v.erase(v.begin()), list(v))[1])(container([make(1), make(2)])))
    call(f"{label}.iterator", lambda: [type(container([make(1)]).iterator()).__name__, type(container([make(1)]).begin()).__name__, type(container([make(1)]).rbegin()).__name__])
    call(f"{label}.eq", lambda: [container([make(1)]) == container([make(1)]), container([make(1)]) != container([make(2)])])
    call(f"{label}.add", lambda: container([make(1)]) + container([make(2)]))
    call(f"{label}.sort", lambda: container([make(1)]).sort())
for class_name in POINTER_CLASSES:
    container = getattr(pcbnew, class_name)
    deque = class_name in DEQUE_CLASSES
    call(f"{class_name}.new", lambda: (lambda v: [v.size(), v.empty(), len(v), list(v)])(container()))
    call(f"{class_name}.new2", lambda: container(2).size())
    call(f"{class_name}.resize", lambda: (lambda v: (v.resize(3), v.size(), v.empty(), v.clear(), v.size(), v.empty())[1:])(container()))
    call(f"{class_name}.swap", lambda: (lambda a, b: (a.swap(b), [a.size(), b.size()])[1])(container(2), container(1)))
    call(f"{class_name}.pop_empty", lambda: container().pop())
    call(f"{class_name}.iterator", lambda: [type(container(1).iterator()).__name__, type(container(1).begin()).__name__])
    call(f"{class_name}.has", lambda: [hasattr(container(), name) for name in ("capacity", "reserve", "push_front", "pop_front", "push_back", "pop_back", "append", "assign", "insert", "erase", "front", "back", "rbegin", "rend", "get_allocator")])

def map_state(m):
    return [m.size(), m.empty(), len(m), bool(m), list(m), m.keys(), m.values(), m.items(), m.asdict()]


def fresh_map():
    m = pcbnew.MAP_STRING_STRING()
    m["b"] = "2"; m["a"] = "1"; m["c"] = "3"
    return m


def fresh_set():
    s = pcbnew.STRINGSET()
    s.add("b"); s.add("a"); s.append("c"); s.add("a")
    return s


call("MAP_STRING_STRING.new", lambda: map_state(pcbnew.MAP_STRING_STRING()))
call("MAP_STRING_STRING.fill", lambda: [map_state(fresh_map()), fresh_map()["a"], "a" in fresh_map(), "z" in fresh_map(), fresh_map().has_key("b"), fresh_map().has_key("q"), fresh_map().count("a"), fresh_map().count("z")])
call("MAP_STRING_STRING.missing", lambda: pcbnew.MAP_STRING_STRING()["x"])
call("MAP_STRING_STRING.delmissing", lambda: pcbnew.MAP_STRING_STRING().__delitem__("x"))
call("MAP_STRING_STRING.erase", lambda: (lambda m: (m.__delitem__("a"), list(m), m.erase("b"), m.erase("zz"), m.keys(), m.clear(), m.empty())[1:])(fresh_map()))
call("MAP_STRING_STRING.erase_iterator", lambda: (lambda m: (m.erase(m.begin()), list(m))[1])(fresh_map()))
call("MAP_STRING_STRING.iter", lambda: (lambda m: [list(m.iterkeys()), list(m.itervalues()), list(m.iteritems()), m.iterator().next()])(fresh_map()))
call("MAP_STRING_STRING.iterator_types", lambda: (lambda m: [type(x).__name__ for x in (m.iterator(), m.key_iterator(), m.value_iterator(), m.begin(), m.end(), m.rbegin(), m.rend(), m.find("a"), m.lower_bound("b"), m.upper_bound("b"))])(fresh_map()))
call("MAP_STRING_STRING.find_missing", lambda: (lambda m: m.find("zz") == m.end())(fresh_map()))
call("MAP_STRING_STRING.swap", lambda: (lambda a, b: (a.swap(b), [a.keys(), b.keys()])[1])(fresh_map(), pcbnew.MAP_STRING_STRING()))
call("MAP_STRING_STRING.copy", lambda: (lambda m: [map_state(pcbnew.MAP_STRING_STRING(m)), map_state(m)])(fresh_map()))
call("MAP_STRING_STRING.from_dict", lambda: pcbnew.MAP_STRING_STRING({"a": "1"}))
call("MAP_STRING_STRING.new_two", lambda: pcbnew.MAP_STRING_STRING(fresh_map(), fresh_map()))
call("MAP_STRING_STRING.convert", lambda: (lambda m: (m.__setitem__(1, "x"), m.__setitem__("k", 2), m.__setitem__(1.5, None), map_state(m))[3])(pcbnew.MAP_STRING_STRING()))
call("MAP_STRING_STRING.unicode", lambda: (lambda m: (m.__setitem__(chr(233), chr(252)), m[chr(233)], m.keys())[1:])(pcbnew.MAP_STRING_STRING()))
call("MAP_STRING_STRING.eq", lambda: [pcbnew.MAP_STRING_STRING() == pcbnew.MAP_STRING_STRING(), pcbnew.MAP_STRING_STRING() != pcbnew.MAP_STRING_STRING()])
call("MAP_STRING_STRING.key_in", lambda: (lambda m: [m.keys()[0] in m, m[m.keys()[0]], m.get_allocator() is not None])(fresh_map()))
call("MAP_STRING_STRING.get", lambda: fresh_map().get("a"))
call("MAP_STRING_STRING.find_key", lambda: fresh_map().find("a").key())
call("MAP_STRING_STRING.has", lambda: [hasattr(pcbnew.MAP_STRING_STRING(), name) for name in ("get", "pop", "update", "setdefault", "copy", "append", "add", "insert", "front", "key_iterator", "value_iterator", "has_key", "asdict", "get_allocator", "thisown")])
call("wxString.new", lambda: [str(pcbnew.wxString()), repr(pcbnew.wxString())])
call("wxString.new_arg", lambda: pcbnew.wxString("x"))
call("wxString.identity", lambda: (lambda k: [k == k, k == fresh_map().keys()[0], k != k, str(k) == "a", k == "a"])(fresh_map().keys()[0]))
call("wxString.len", lambda: len(fresh_map().keys()[0]))
call("wxString.order", lambda: fresh_map().keys()[0] < fresh_map().keys()[1])
call("wxString.thisown", lambda: fresh_map().keys()[0].thisown)
call("STRINGSET.new", lambda: (lambda s: [s.size(), s.empty(), len(s), bool(s), list(s)])(pcbnew.STRINGSET()))
call("STRINGSET.fill", lambda: (lambda s: [s.size(), list(s), s.count("a"), s.count("z"), "a" in s, "z" in s, bool(s), len(s), s[0], s[-1], 1 in s])(fresh_set()))
call("STRINGSET.getitem_types", lambda: [type(fresh_set()[0]).__name__, type(list(fresh_set())[0]).__name__])
call("STRINGSET.oob", lambda: [fresh_set()[3]])
call("STRINGSET.oob_empty", lambda: pcbnew.STRINGSET()[0])
call("STRINGSET.oob_negative", lambda: pcbnew.STRINGSET()[-1])
call("STRINGSET.slice", lambda: fresh_set()[0:1])
call("STRINGSET.erase", lambda: (lambda s: (s.discard("a"), s.discard("zz"), s.erase("b"), s.erase("nothing"), list(s), s.empty())[2:])(fresh_set()))
call("STRINGSET.erase_iterator", lambda: (lambda s: (s.erase(s.begin()), list(s))[1])(fresh_set()))
call("STRINGSET.insert", lambda: (lambda s: [(type(r[0]).__name__, r[1]) for r in (s.insert("q"), s.insert("q"), s.insert("a"))])(fresh_set()))
call("STRINGSET.add_convert", lambda: (lambda s: (s.add(1), s.add(2.5), s.add(None), list(s))[3])(pcbnew.STRINGSET()))
call("STRINGSET.add_return", lambda: [pcbnew.STRINGSET().add("a"), pcbnew.STRINGSET().append("a")])
call("STRINGSET.find", lambda: (lambda s: [s.find("a").value(), s.find("zz") == s.end(), type(s.lower_bound("b")).__name__, type(s.upper_bound("b")).__name__, [type(x).__name__ for x in s.equal_range("b")]])(fresh_set()))
call("STRINGSET.iterator_types", lambda: (lambda s: [type(x).__name__ for x in (s.iterator(), s.begin(), s.end(), s.rbegin(), s.rend())])(fresh_set()))
call("STRINGSET.swap", lambda: (lambda a, b: (a.swap(b), [list(a), list(b)])[1])(fresh_set(), pcbnew.STRINGSET()))
call("STRINGSET.copy", lambda: (lambda s: [list(pcbnew.STRINGSET(s)), list(s)])(fresh_set()))
call("STRINGSET.from_list", lambda: pcbnew.STRINGSET(["b", "a"]))
call("STRINGSET.new_count", lambda: pcbnew.STRINGSET(3))
call("STRINGSET.delitem", lambda: fresh_set().__delitem__(0))
call("STRINGSET.setitem", lambda: fresh_set().__setitem__(0, "z"))
call("STRINGSET.eq", lambda: [pcbnew.STRINGSET() == pcbnew.STRINGSET(), fresh_set() != fresh_set()])
call("STRINGSET.clear", lambda: (lambda s: (s.clear(), s.size(), s.empty())[1:])(fresh_set()))
call("STRINGSET.has", lambda: [hasattr(pcbnew.STRINGSET(), name) for name in ("add", "append", "discard", "insert", "erase", "find", "count", "lower_bound", "upper_bound", "equal_range", "get_allocator", "key_iterator", "keys", "values", "items", "remove", "pop", "update", "thisown")])
call("STRINGSET.repr", lambda: repr(pcbnew.STRINGSET())[:40])
call("MAP_STRING_STRING.repr", lambda: repr(pcbnew.MAP_STRING_STRING())[:40])

def utf8_state(u):
    return [str(u), u.length(), u.size(), u.empty(), u.c_str(), u.GetChars(), u.Cast_to_CChar(), u.utf8_to_string(), u.utf8_to_wxstring(), u.wx_str()]


call("UTF8.new", lambda: utf8_state(pcbnew.UTF8()))
call("UTF8.new_str", lambda: [utf8_state(pcbnew.UTF8(text)) for text in ("abc", "héllo", "日本", "a\0b", "")])
call("UTF8.new_bytes", lambda: utf8_state(pcbnew.UTF8(b"ab")))
call("UTF8.new_copy", lambda: (lambda a: (lambda b: (b.clear(), utf8_state(a), utf8_state(b))[1:])(pcbnew.UTF8(a)))(pcbnew.UTF8("abc")))
call("UTF8.new_int", lambda: pcbnew.UTF8(1))
call("UTF8.new_wx", lambda: pcbnew.UTF8(pcbnew.wxString()))
call("UTF8.new_two", lambda: pcbnew.UTF8("a", "b"))
call("UTF8.compare", lambda: [pcbnew.UTF8("abc").compare(text) for text in ("abd", "abc", "ab", "", "é", "abcd")] + [pcbnew.UTF8("é").compare("e"), pcbnew.UTF8("").compare("")])
call("UTF8.compare_utf8", lambda: pcbnew.UTF8("abc").compare(pcbnew.UTF8("abc")))
call("UTF8.compare_int", lambda: pcbnew.UTF8("abc").compare(3))
call("UTF8.find", lambda: [pcbnew.UTF8("abcabc").find("c"), pcbnew.UTF8("abcabc").find("c", 3), pcbnew.UTF8("abcabc").find("c", 9), pcbnew.UTF8("abcabc").find("z"), pcbnew.UTF8("a\x01").find(1), pcbnew.UTF8("a").find("")])
call("UTF8.find_multi", lambda: pcbnew.UTF8("abcabc").find("bc"))
call("UTF8.find_utf8", lambda: pcbnew.UTF8("abcabc").find(pcbnew.UTF8("c")))
call("UTF8.find_negative", lambda: pcbnew.UTF8("a").find("a", -1))
call("UTF8.find_first_of", lambda: [pcbnew.UTF8("hello").find_first_of("lo"), pcbnew.UTF8("hello").find_first_of("lo", 3), pcbnew.UTF8("hello").find_first_of("z"), pcbnew.UTF8("hello").find_first_of(""), pcbnew.UTF8("hello").find_first_of("lo", 9), pcbnew.UTF8("héllo").find_first_of("l")])
call("UTF8.find_first_of_utf8", lambda: pcbnew.UTF8("a").find_first_of(pcbnew.UTF8("a")))
call("UTF8.substr", lambda: [pcbnew.UTF8("hello").substr(), pcbnew.UTF8("hello").substr(1), pcbnew.UTF8("hello").substr(1, 2), pcbnew.UTF8("hello").substr(5), pcbnew.UTF8("hello").substr(2, 100), type(pcbnew.UTF8("hello").substr(1)).__name__])
call("UTF8.substr_negative", lambda: pcbnew.UTF8("hello").substr(2, -1))
call("UTF8.clear", lambda: (lambda x: (x.clear(), utf8_state(x))[1])(pcbnew.UTF8("abc")))
call("UTF8.npos", lambda: [pcbnew.UTF8.npos, pcbnew.UTF8("a").npos, type(pcbnew.UTF8.npos).__name__])
call("UTF8.eq", lambda: [pcbnew.UTF8("a") == pcbnew.UTF8("a"), pcbnew.UTF8("a") == pcbnew.UTF8("b"), pcbnew.UTF8("a") == "a", pcbnew.UTF8("a") != pcbnew.UTF8("a"), pcbnew.UTF8("a") < pcbnew.UTF8("b"), pcbnew.UTF8("b") < pcbnew.UTF8("a"), pcbnew.UTF8("a") < pcbnew.UTF8("a"), pcbnew.UTF8("a") > pcbnew.UTF8("b")])
call("UTF8.le", lambda: pcbnew.UTF8("a") <= pcbnew.UTF8("a"))
call("UTF8.lt_str", lambda: pcbnew.UTF8("a") < "b")
call("UTF8.hash", lambda: hash(pcbnew.UTF8("a")))
call("UTF8.len", lambda: len(pcbnew.UTF8("a")))
call("UTF8.add", lambda: pcbnew.UTF8("a") + "b")
call("UTF8.iterators", lambda: [type(pcbnew.UTF8("abc").begin()).__name__, type(pcbnew.UTF8("abc").end()).__name__])
call("UTF8.has", lambda: [hasattr(pcbnew.UTF8(), name) for name in ("c_str", "GetChars", "Cast_to_CChar", "utf8_to_string", "utf8_to_wxstring", "wx_str", "length", "size", "empty", "clear", "compare", "find", "find_first_of", "substr", "begin", "end", "npos", "thisown", "append", "upper", "lower", "find_last_of", "__len__", "__add__", "__iadd__", "__lt__", "__hash__")])
call("UTF8.repr", lambda: repr(pcbnew.UTF8("a"))[:30])

KEEP_ALIVE = []


def ints(values=(10, 20, 30)):
    vector = pcbnew.intVector(list(values))
    KEEP_ALIVE.append(vector)
    return vector


call("SwigPyIterator.value", lambda: ints().begin().value())
call("SwigPyIterator.next", lambda: (lambda i: [i.next(), i.next(), i.next()])(ints().begin()))
call("SwigPyIterator.dunder_next", lambda: (lambda i: [next(i), next(i)])(ints().begin()))
call("SwigPyIterator.incr", lambda: (lambda i: (i.incr(), i.value(), type(i.incr(1)).__name__, i.value())[1:])(ints().begin()))
call("SwigPyIterator.decr", lambda: (lambda i: (i.incr(2), i.decr(), i.value())[2])(ints().begin()))
call("SwigPyIterator.previous", lambda: (lambda i: (i.incr(2), i.previous())[1])(ints().begin()))
call("SwigPyIterator.distance", lambda: (lambda v: [v.begin().distance(v.end()), v.end().distance(v.begin())])(ints()))
call("SwigPyIterator.equal", lambda: (lambda v: [v.begin().equal(v.begin()), v.begin().equal(v.end())])(ints()))
call("SwigPyIterator.eq", lambda: (lambda v: [v.begin() == v.begin(), v.begin() == v.end(), v.begin() != v.end(), v.begin() != v.begin()])(ints()))
call("SwigPyIterator.sub", lambda: (lambda v: v.end() - v.begin())(ints()))
call("SwigPyIterator.add", lambda: (lambda v: [(v.begin() + 1).value(), (v.begin() + 3) == v.end(), type(v.begin() + 1).__name__])(ints()))
call("SwigPyIterator.iadd", lambda: (lambda i: (i.__iadd__(2), i.value())[1])(ints().begin()))
call("SwigPyIterator.isub", lambda: (lambda i: (i.incr(2), i.__isub__(1), i.value())[2])(ints().begin()))
call("SwigPyIterator.advance", lambda: (lambda i: (i.advance(2), i.value())[1])(ints().begin()))
call("SwigPyIterator.rbegin", lambda: (lambda r: [r.value(), r.next(), r.value()])(ints().rbegin()))
call("SwigPyIterator.insert_mid", lambda: (lambda v: (v.insert(v.begin() + 1, 5), list(v))[1])(ints()))
call("SwigPyIterator.erase_mid", lambda: (lambda v: (v.erase(v.begin() + 1), list(v))[1])(ints()))
call("SwigPyIterator.erase_range", lambda: (lambda v: (v.erase(v.begin(), v.begin() + 2), list(v))[1])(ints()))
call("SwigPyIterator.hash", lambda: isinstance(hash(ints().begin()), int))
call("SwigPyIterator.has", lambda: [hasattr(ints().begin(), name) for name in ("value", "next", "incr", "decr", "advance", "previous", "copy", "distance", "equal", "thisown", "__add__", "__sub__", "__iadd__", "__isub__", "__eq__", "__ne__", "__iter__", "__next__", "__len__", "key", "__lt__")])
call("SwigPyIterator.thisown", lambda: ints().begin().thisown)

TII = pcbnew.TEXT_ITEM_INFO


def tii_state(x):
    return [x.m_Text, x.m_Layer, x.m_Visible, type(x.m_Text).__name__, type(x.m_Layer).__name__]


call("TEXT_ITEM_INFO.new", lambda: tii_state(TII("abc", True, 3)))
call("TEXT_ITEM_INFO.new_layer", lambda: [tii_state(TII("abc", False, pcbnew.F_Cu)), tii_state(TII("a", True, 1000)), tii_state(TII("a", True, -5)), tii_state(TII(5, True, 0)), tii_state(TII("é", True, 0))])
call("TEXT_ITEM_INFO.new_empty", lambda: TII())
call("TEXT_ITEM_INFO.new_one", lambda: TII("abc"))
call("TEXT_ITEM_INFO.new_visible_int", lambda: TII("a", 1, 0))
call("TEXT_ITEM_INFO.new_layer_float", lambda: TII("a", True, 1.5))
call("TEXT_ITEM_INFO.new_layer_str", lambda: TII("a", True, "x"))
call("TEXT_ITEM_INFO.set", lambda: (lambda x: (setattr(x, "m_Text", "zz"), setattr(x, "m_Layer", 5), setattr(x, "m_Visible", False), tii_state(x))[3])(TII("abc", True, 3)))
call("TEXT_ITEM_INFO.set_text_int", lambda: (lambda x: (setattr(x, "m_Text", 1), x.m_Text)[1])(TII("abc", True, 3)))
call("TEXT_ITEM_INFO.set_layer_str", lambda: setattr(TII("abc", True, 3), "m_Layer", "a"))
call("TEXT_ITEM_INFO.set_visible_str", lambda: setattr(TII("abc", True, 3), "m_Visible", "a"))
call("TEXT_ITEM_INFO.eq", lambda: [TII("a", True, 1) == TII("a", True, 1), TII("a", True, 1) != TII("a", True, 1), TII("a", True, 1) == TII("b", True, 1)])
call("TEXT_ITEM_INFO.has", lambda: [hasattr(TII("a", True, 1), name) for name in ("m_Text", "m_Layer", "m_Visible", "thisown", "Format", "Parse")])
TF = pcbnew.TEMPLATE_FIELDNAME
call("TEMPLATE_FIELDNAME.new", lambda: [[x.m_Name, x.m_Visible, x.m_URL, type(x.m_Name).__name__] for x in (TF(), TF("n"), TF(TF("n")))])
call("TEMPLATE_FIELDNAME.new_int", lambda: TF(1))
call("TEMPLATE_FIELDNAME.new_two", lambda: TF("n", True))
call("TEMPLATE_FIELDNAME.set", lambda: (lambda x: (setattr(x, "m_Name", "zz"), setattr(x, "m_URL", True), setattr(x, "m_Visible", True), [x.m_Name, x.m_URL, x.m_Visible])[3])(TF()))
call("TEMPLATE_FIELDNAME.set_name_int", lambda: (lambda x: (setattr(x, "m_Name", 1), x.m_Name, type(x.m_Name).__name__)[1:])(TF()))
call("TEMPLATE_FIELDNAME.set_url_str", lambda: setattr(TF(), "m_URL", "x"))
call("TEMPLATE_FIELDNAME.set_visible_int", lambda: setattr(TF(), "m_Visible", 1))
call("TEMPLATE_FIELDNAME.eq", lambda: [TF() == TF(), TF() != TF()])
LY = pcbnew.LAYER
call("LAYER.new", lambda: [[x.m_name, x.m_userName, x.m_type, x.m_visible, x.m_number, x.m_opposite, type(x.m_name).__name__, type(x.m_type).__name__, type(x.m_number).__name__] for x in (LY(),)])
call("LAYER.new_arg", lambda: LY(1))
call("LAYER.clear", lambda: (lambda x: (setattr(x, "m_name", "q"), setattr(x, "m_number", 7), setattr(x, "m_type", pcbnew.LT_POWER), x.clear(), [x.m_name, x.m_userName, x.m_type, x.m_visible, x.m_number, x.m_opposite])[4])(LY()))
call("LAYER.ShowType", lambda: [LY.ShowType(i) for i in range(-1, 7)] + [LY.ShowType(99), LY.ShowType(-2), LY.ShowType(True), LY().ShowType(1)])
call("LAYER.ShowType_str", lambda: LY.ShowType("a"))
call("LAYER.ShowType_float", lambda: LY.ShowType(1.5))
call("LAYER.ParseType", lambda: [LY.ParseType(s) for s in ("signal", "power", "mixed", "jumper", "user", "", "x", "SIGNAL", "Power", "auxiliary", "front", "back", "sig", "signals")])
call("LAYER.ParseType_int", lambda: LY.ParseType(1))
call("LAYER.ParseType_bytes", lambda: LY.ParseType(b"signal"))
call("LAYER.set", lambda: (lambda x: (setattr(x, "m_name", "N"), setattr(x, "m_userName", "U"), setattr(x, "m_type", pcbnew.LT_MIXED), setattr(x, "m_visible", False), setattr(x, "m_number", 3), setattr(x, "m_opposite", 4), [x.m_name, x.m_userName, x.m_type, x.m_visible, x.m_number, x.m_opposite])[6])(LY()))
call("LAYER.set_type_str", lambda: setattr(LY(), "m_type", "x"))
call("LAYER.set_type_float", lambda: setattr(LY(), "m_type", 1.5))
call("LAYER.set_type_int", lambda: (lambda x: (setattr(x, "m_type", 7), x.m_type)[1])(LY()))
call("LAYER.set_number_str", lambda: setattr(LY(), "m_number", "x"))
call("LAYER.set_number_big", lambda: setattr(LY(), "m_number", 2**40))
call("LAYER.set_visible_int", lambda: setattr(LY(), "m_visible", 5))
call("LAYER.set_name_int", lambda: (lambda x: (setattr(x, "m_name", 1), x.m_name)[1])(LY()))
call("LAYER.eq", lambda: [LY() == LY(), LY() != LY()])
FM = pcbnew.FP_3DMODEL
call("FP_3DMODEL.new", lambda: (lambda m: [type(m.m_Scale).__name__, m.m_Scale.x, m.m_Scale.y, m.m_Scale.z, m.m_Rotation.x, m.m_Offset.x, m.m_Opacity, m.m_Show, m.m_Filename, type(m.m_Filename).__name__])(FM()))
call("FP_3DMODEL.new_arg", lambda: FM(1))
call("FP_3DMODEL.set", lambda: (lambda x: (setattr(x, "m_Filename", "abc"), setattr(x, "m_Opacity", 0.5), setattr(x, "m_Show", False), setattr(x, "m_Scale", pcbnew.VECTOR3D(2, 2, 2)), [x.m_Filename, x.m_Opacity, x.m_Show, x.m_Scale.x, type(x.m_Scale).__name__])[4])(FM()))
call("FP_3DMODEL.set_scale_int", lambda: setattr(FM(), "m_Scale", 1))
call("FP_3DMODEL.alias", lambda: (lambda x: (x.m_Scale.__setattr__("x", 5.0), x.m_Scale.x)[1])(FM()))
call("FP_3DMODEL.set_copy", lambda: (lambda x, v: (setattr(x, "m_Scale", v), v.__setattr__("x", 9.0), x.m_Scale.x)[2])(FM(), pcbnew.VECTOR3D(2, 2, 2)))
call("FP_3DMODEL.opacity_int", lambda: (lambda x: (setattr(x, "m_Opacity", 1), x.m_Opacity, type(x.m_Opacity).__name__)[1:])(FM()))
call("FP_3DMODEL.opacity_str", lambda: setattr(FM(), "m_Opacity", "a"))
call("FP_3DMODEL.filename_int", lambda: (lambda x: (setattr(x, "m_Filename", 1), x.m_Filename)[1])(FM()))
call("FP_3DMODEL.eq", lambda: [FM() == FM(), FM() != FM()])
UB = pcbnew.UTILS_BOX3D
call("UTILS_BOX3D.new", lambda: [[type(v).__name__, v.x, v.y, v.z] for v in (UB().Min(), UB().Max(), UB().GetCenter(), UB().GetSize())])
call("UTILS_BOX3D.new_arg", lambda: UB(pcbnew.VECTOR3D(1, 2, 3), pcbnew.VECTOR3D(4, 5, 6)))
call("UTILS_BOX3D.has", lambda: [hasattr(UB(), name) for name in ("Min", "Max", "GetCenter", "GetSize", "thisown", "Union", "Contains")])

DPR = pcbnew.DRILL_PRECISION
call("DRILL_PRECISION.new", lambda: [[x.m_Lhs, x.m_Rhs, type(x.m_Lhs).__name__, x.GetPrecisionString(), type(x.GetPrecisionString()).__name__] for x in (DPR(), DPR(3), DPR(3, 5), DPR(-1, -2), DPR(0, 0), DPR(10, 6))])
call("DRILL_PRECISION.new_str", lambda: DPR("a", 1))
call("DRILL_PRECISION.new_three", lambda: DPR(1, 2, 3))
call("DRILL_PRECISION.new_copy", lambda: DPR(DPR(1, 2)))
call("DRILL_PRECISION.set", lambda: (lambda x: (setattr(x, "m_Lhs", 2), setattr(x, "m_Rhs", 4), x.GetPrecisionString())[2])(DPR(7, 8)))
call("DRILL_PRECISION.set_float", lambda: setattr(DPR(), "m_Lhs", 1.5))
call("DRILL_PRECISION.eq", lambda: [DPR() == DPR(), DPR(1, 2) == DPR(1, 2)])
DSP = lambda a, b, c=False, d=False: pcbnew.DRILL_SPAN(a, b, c, d)
SPANS = [(pcbnew.F_Cu, pcbnew.B_Cu), (pcbnew.B_Cu, pcbnew.F_Cu), (pcbnew.In1_Cu, pcbnew.In2_Cu), (pcbnew.In2_Cu, pcbnew.In1_Cu), (pcbnew.F_Cu, pcbnew.In1_Cu), (pcbnew.In1_Cu, pcbnew.F_Cu), (pcbnew.In1_Cu, pcbnew.B_Cu), (pcbnew.B_Cu, pcbnew.In1_Cu), (pcbnew.F_Cu, pcbnew.F_Cu)]
call("DRILL_SPAN.new", lambda: (lambda x: [x.m_StartLayer, x.m_EndLayer, x.m_IsBackdrill, x.m_IsNonPlatedFile, type(x.m_StartLayer).__name__])(pcbnew.DRILL_SPAN()))
call("DRILL_SPAN.new_four", lambda: (lambda x: [x.m_StartLayer, x.m_EndLayer, x.m_IsBackdrill, x.m_IsNonPlatedFile])(pcbnew.DRILL_SPAN(pcbnew.F_Cu, pcbnew.B_Cu, True, True)))
call("DRILL_SPAN.new_two", lambda: pcbnew.DRILL_SPAN(pcbnew.F_Cu, pcbnew.B_Cu))
call("DRILL_SPAN.new_three", lambda: pcbnew.DRILL_SPAN(pcbnew.F_Cu, pcbnew.B_Cu, True))
call("DRILL_SPAN.new_one", lambda: pcbnew.DRILL_SPAN(pcbnew.F_Cu))
call("DRILL_SPAN.new_copy", lambda: pcbnew.DRILL_SPAN(pcbnew.DRILL_SPAN()))
call("DRILL_SPAN.new_str", lambda: DSP("a", pcbnew.B_Cu))
call("DRILL_SPAN.new_bool_int", lambda: DSP(pcbnew.F_Cu, pcbnew.B_Cu, 1))
call("DRILL_SPAN.new_float", lambda: DSP(1.5, 2))
call("DRILL_SPAN.top_bottom", lambda: [[DSP(a, b).TopLayer(), DSP(a, b).BottomLayer()] for a, b in SPANS])
call("DRILL_SPAN.drill", lambda: [[DSP(a, b, flag).DrillStartLayer(), DSP(a, b, flag).DrillEndLayer()] for a, b in SPANS for flag in (False, True)])
call("DRILL_SPAN.pair", lambda: [type(DSP(*SPANS[0]).Pair()).__name__, type(DSP(*SPANS[1]).Pair()).__name__])
F, B, I1 = pcbnew.F_Cu, pcbnew.B_Cu, pcbnew.In1_Cu
call("DRILL_SPAN.order", lambda: [DSP(F, B) == DSP(F, B), DSP(F, B) != DSP(F, I1), DSP(F, B) < DSP(F, I1), DSP(F, I1) < DSP(F, B), DSP(I1, B) < DSP(F, B), DSP(F, B) < DSP(F, B), DSP(F, B, True) < DSP(F, B), DSP(F, B) < DSP(F, B, True), DSP(F, B, False, True) < DSP(F, B, False, False), DSP(F, B, False, False) < DSP(F, B, False, True), DSP(F, B) > DSP(F, I1)])
call("DRILL_SPAN.le", lambda: DSP(F, B) <= DSP(F, I1))
call("DRILL_SPAN.set", lambda: (lambda x: (setattr(x, "m_StartLayer", 3), setattr(x, "m_IsBackdrill", True), [x.m_StartLayer, x.m_IsBackdrill])[2])(DSP(F, B)))
call("DRILL_SPAN.sorted", lambda: [[s.m_StartLayer, s.m_EndLayer, s.m_IsBackdrill] for s in sorted([DSP(F, B), DSP(I1, B, True), DSP(F, I1), DSP(B, F, True), DSP(F, B, True)])])
DTL = pcbnew.DRILL_TOOL
TOOL_FIELDS = ("m_Diameter", "m_Hole_NotPlated", "m_TotalCount", "m_OvalCount", "m_HoleAttribute", "m_IsBackdrill", "m_HasPostMachining", "m_MinStubLength", "m_MaxStubLength")
call("DRILL_TOOL.new", lambda: [(name, getattr(DTL(1, True), name), type(getattr(DTL(1, True), name)).__name__) for name in TOOL_FIELDS])
call("DRILL_TOOL.new_none", lambda: DTL())
call("DRILL_TOOL.new_one", lambda: DTL(5))
call("DRILL_TOOL.new_str", lambda: DTL("a", True))
call("DRILL_TOOL.new_three", lambda: DTL(1, True, True))
call("DRILL_TOOL.new_copy", lambda: DTL(DTL(1, True)))
call("DRILL_TOOL.set", lambda: (lambda x: (setattr(x, "m_Diameter", 9), setattr(x, "m_TotalCount", 4), setattr(x, "m_HoleAttribute", pcbnew.HOLE_ATTRIBUTE_HOLE_PAD), setattr(x, "m_MinStubLength", 5), [x.m_Diameter, x.m_TotalCount, x.m_HoleAttribute, x.m_MinStubLength, type(x.m_MinStubLength).__name__])[4])(DTL(1, True)))
call("DRILL_TOOL.set_stub_none", lambda: (lambda x: (setattr(x, "m_MaxStubLength", 5), setattr(x, "m_MaxStubLength", None), x.m_MaxStubLength)[2])(DTL(1, True)))
call("DRILL_TOOL.set_stub_str", lambda: setattr(DTL(1, True), "m_MinStubLength", "a"))
call("DRILL_TOOL.set_diameter_str", lambda: setattr(DTL(1, True), "m_Diameter", "a"))
call("DRILL_TOOL.set_diameter_big", lambda: setattr(DTL(1, True), "m_Diameter", 2**40))
call("DRILL_TOOL.set_bool_int", lambda: setattr(DTL(1, True), "m_Hole_NotPlated", 1))
call("DRILL_TOOL.set_attribute_float", lambda: setattr(DTL(1, True), "m_HoleAttribute", 1.5))
call("DRILL_TOOL.lt", lambda: DTL(1, True) < DTL(2, True))
call("DRILL_TOOL.eq", lambda: [DTL(1, True) == DTL(1, True)])

def seq_of(values):
    v = pcbnew.LSEQ()
    for x in values:
        v.append(x)
    return v


call("LSEQ.new", lambda: [pcbnew.LSEQ().size(), type(pcbnew.LSEQ()).__name__, pcbnew.LSEQ().empty(), list(pcbnew.LSEQ())])
call("LSEQ.new_count", lambda: pcbnew.LSEQ(3) if False else "skipped")
call("LSEQ.append", lambda: (lambda v: [list(v), v.front(), v.back(), v[0], v[-1], list(v[0:1]), v.capacity() >= 2])(seq_of([3, 4])))
call("LSEQ.append_big", lambda: seq_of([10**12]))
call("LSEQ.append_negative", lambda: list(seq_of([-5])))
call("LSEQ.append_float", lambda: seq_of([1.5]))
call("LSEQ.test_layers", lambda: [seq_of([0, 2, 4]).TestLayers(a, b) for a, b in ((2, 0), (0, 2), (0, 4), (4, 0), (0, 0), (2, 2), (0, 6), (6, 0))])
call("LSEQ.test_layers_empty", lambda: [pcbnew.LSEQ().TestLayers(0, 2), seq_of([0]).TestLayers(8, 10)])
call("LSEQ.test_layers_str", lambda: seq_of([0]).TestLayers("a", 1))
call("LSEQ.test_layers_float", lambda: seq_of([0]).TestLayers(0.5, 1))
call("LSEQ.test_layers_one", lambda: seq_of([0]).TestLayers(0))
call("LSEQ.has", lambda: [hasattr(pcbnew.LSEQ(), name) for name in ("TestLayers", "append", "push_back", "pop", "capacity", "reserve", "sort", "extend", "thisown")])
NET_NAMES = sorted(str(key) for key in board.GetNetsByName().keys())[:4]
NET_CODES = sorted(board.GetNetsByNetcode().keys())[:4]
call("NETNAMES_MAP.size", lambda: (lambda m: [m.size(), len(m), m.empty(), bool(m), type(m).__name__])(board.GetNetsByName()))
call("NETNAMES_MAP.keys", lambda: (lambda m: [type(m.keys()).__name__, [str(k) for k in m.keys()][:6], type(m.keys()[0]).__name__, [type(k).__name__ for k in list(m)[:2]]])(board.GetNetsByName()))
call("NETNAMES_MAP.values", lambda: [type(v).__name__ for v in board.GetNetsByName().values()][:3])
call("NETNAMES_MAP.items", lambda: [(type(k).__name__, type(v).__name__) for k, v in board.GetNetsByName().items()][:2])
call("NETNAMES_MAP.getitem", lambda: [(name, type(board.GetNetsByName()[name]).__name__, board.GetNetsByName()[name].GetNetname()) for name in NET_NAMES])
call("NETNAMES_MAP.missing", lambda: board.GetNetsByName()["no such net"])
call("NETNAMES_MAP.contains", lambda: [NET_NAMES[0] in board.GetNetsByName(), "no such net" in board.GetNetsByName(), board.GetNetsByName().has_key(NET_NAMES[0]), board.GetNetsByName().count(NET_NAMES[0]), board.GetNetsByName().count("no such net")])
call("NETNAMES_MAP.asdict", lambda: [(type(k).__name__, type(v).__name__) for k, v in list(board.GetNetsByName().asdict().items())[:1]])
call("NETNAMES_MAP.find", lambda: (lambda m: [type(m.find(NET_NAMES[0])).__name__, m.find("no such net") == m.end(), m.find(NET_NAMES[0]).value()[0].__class__.__name__ if False else "", [str(m.find(NET_NAMES[0]).value()[0]), type(m.find(NET_NAMES[0]).value()[1]).__name__]])(board.GetNetsByName()))
call("NETNAMES_MAP.iterator_types", lambda: (lambda m: [type(x).__name__ for x in (m.iterator(), m.key_iterator(), m.value_iterator(), m.begin(), m.end(), m.rbegin(), m.rend(), m.lower_bound(NET_NAMES[0]), m.upper_bound(NET_NAMES[0]))])(board.GetNetsByName()))
call("NETNAMES_MAP.iter", lambda: (lambda m: [str(next(iter(m.iterkeys()))), type(next(iter(m.itervalues()))).__name__, type(next(iter(m.iteritems()))[1]).__name__])(board.GetNetsByName()))
call("NETNAMES_MAP.eq", lambda: [board.GetNetsByName() == board.GetNetsByName(), board.GetNetsByName() != board.GetNetsByName()])
call("NETNAMES_MAP.setitem", lambda: (lambda m: (m.__setitem__("added net", m[NET_NAMES[0]]), m.size(), "added net" in m, m["added net"].GetNetname() == m[NET_NAMES[0]].GetNetname(), m.__delitem__("added net"), m.size())[1:4] + (m.size(),))(board.GetNetsByName()))
call("NETNAMES_MAP.copy_map", lambda: (lambda m: [pcbnew.NETNAMES_MAP(m).size(), m.size()])(board.GetNetsByName()))
call("NETNAMES_MAP.new", lambda: [pcbnew.NETNAMES_MAP().size(), pcbnew.NETNAMES_MAP().empty(), repr(pcbnew.NETNAMES_MAP())[:40]])
call("NETNAMES_MAP.netinfo", lambda: [type(board.GetNetInfo().NetsByName()).__name__, board.GetNetInfo().NetsByName().size(), type(board.GetNetInfo().NetsByNetcode()).__name__])
call("NETNAMES_MAP.has", lambda: [hasattr(board.GetNetsByName(), name) for name in ("asdict", "begin", "clear", "count", "empty", "end", "erase", "find", "get_allocator", "has_key", "items", "iterator", "iteritems", "iterkeys", "itervalues", "key_iterator", "keys", "lower_bound", "rbegin", "rend", "size", "swap", "thisown", "upper_bound", "value_iterator", "values", "get", "update", "pop", "setdefault")])
call("NETCODES_MAP.size", lambda: (lambda m: [m.size(), len(m), m.empty(), type(m).__name__])(board.GetNetsByNetcode()))
call("NETCODES_MAP.keys", lambda: (lambda m: [type(m.keys()[0]).__name__, m.keys()[:6], list(m)[:3]])(board.GetNetsByNetcode()))
call("NETCODES_MAP.items", lambda: [(type(k).__name__, type(v).__name__) for k, v in board.GetNetsByNetcode().items()][:2])
call("NETCODES_MAP.getitem", lambda: [(code, type(board.GetNetsByNetcode()[code]).__name__, board.GetNetsByNetcode()[code].GetNetname()) for code in NET_CODES])
call("NETCODES_MAP.missing", lambda: board.GetNetsByNetcode()[999999])
call("NETCODES_MAP.contains", lambda: [NET_CODES[0] in board.GetNetsByNetcode(), 999999 in board.GetNetsByNetcode(), board.GetNetsByNetcode().has_key(NET_CODES[0]), board.GetNetsByNetcode().count(NET_CODES[0])])
call("NETCODES_MAP.contains_str", lambda: "a" in board.GetNetsByNetcode())
call("NETCODES_MAP.getitem_str", lambda: board.GetNetsByNetcode()["a"])
call("NETCODES_MAP.setitem", lambda: (lambda m: (m.__setitem__(NET_CODES[0], m[NET_CODES[0]]), m.size())[1])(board.GetNetsByNetcode()))
call("NETCODES_MAP.find", lambda: (lambda m: [type(m.find(NET_CODES[0])).__name__, m.find(999999) == m.end(), [m.find(NET_CODES[0]).value()[0], type(m.find(NET_CODES[0]).value()[1]).__name__]])(board.GetNetsByNetcode()))
call("NETCODES_MAP.new", lambda: [pcbnew.NETCODES_MAP().size(), repr(pcbnew.NETCODES_MAP())[:40]])

def class_map():
    return board.GetDesignSettings().m_NetSettings.GetNetclasses()


call("netclasses_map.type", lambda: [type(class_map()).__name__, class_map().size(), len(class_map()), class_map().empty(), bool(class_map())])
call("netclasses_map.keys", lambda: (lambda m: [[str(k) for k in m.keys()], [type(k).__name__ for k in m.keys()], [type(k).__name__ for k in list(m)]])(class_map()))
call("netclasses_map.values", lambda: [type(v).__name__ for v in class_map().values()])
call("netclasses_map.items", lambda: [(type(k).__name__, type(v).__name__) for k, v in class_map().items()])
call("netclasses_map.getitem", lambda: [(str(k), class_map()[k].GetName()) for k in class_map().keys()])
call("netclasses_map.missing", lambda: class_map()["no such class"])
call("netclasses_map.contains", lambda: [("no such class" in class_map()), class_map().has_key("no such class"), class_map().count("no such class")] + [(str(k) in class_map(), class_map().count(str(k))) for k in class_map().keys()])
call("netclasses_map.setitem", lambda: (lambda m: (m.__setitem__("x", board.GetDesignSettings().m_NetSettings.GetDefaultNetclass()), m.size(), type(m["x"]).__name__, m["x"].GetName())[1:])(pcbnew.netclasses_map()))
call("netclasses_map.setitem_str", lambda: pcbnew.netclasses_map().__setitem__("x", "y"))
call("netclasses_map.find", lambda: (lambda m: [type(m.find("no such class")).__name__, m.find("no such class") == m.end(), type(m.begin()).__name__])(class_map()))
call("netclasses_map.new", lambda: [pcbnew.netclasses_map().size(), repr(pcbnew.netclasses_map())[:50]])
call("netclasses_map.has", lambda: [hasattr(class_map(), name) for name in ("asdict", "begin", "clear", "count", "empty", "end", "erase", "find", "get_allocator", "has_key", "items", "iterator", "iteritems", "iterkeys", "itervalues", "key_iterator", "keys", "lower_bound", "rbegin", "rend", "size", "swap", "thisown", "upper_bound", "value_iterator", "values", "get", "update")])
call("netclasses_map.has_class", lambda: [board.GetDesignSettings().m_NetSettings.HasNetclass(str(k)) for k in class_map().keys()])

STR = pcbnew.string


def str_state(x):
    return [str(x), x.size(), x.length(), x.empty(), x.c_str(), type(x.c_str()).__name__, len(x), bool(x)]


call("string.new", lambda: [str_state(x) for x in (STR(), STR("abc"), STR(3, "x"), STR(STR("q")), STR("abcdef", 2), STR(3, 120), STR("a\0b"))])
call("string.new_int", lambda: STR(1))
call("string.new_bytes", lambda: STR(b"zz"))
call("string.new_three", lambda: STR("abc", 1, 2))
call("string.new_char_two", lambda: STR(3, "xy"))
call("string.new_negative", lambda: STR(-1, "x"))
call("string.limits", lambda: [STR("abc").max_size() > 0, STR("abc").capacity() >= 3, STR.npos, STR("a").npos, type(STR.npos).__name__])
call("string.getitem", lambda: [STR("abc")[0], STR("abc")[-1], type(STR("abc")[0]).__name__, type(STR("abc")[0:2]).__name__, str(STR("abc")[0:2]), str(STR("abc")[::-1]), str(STR("abcdef")[1:5:2]), str(STR("abcdef")[-3:])])
call("string.getitem_oob", lambda: STR("abc")[3])
call("string.getitem_key", lambda: STR("a")["x"])
call("string.setitem", lambda: [(lambda x: (x.__setitem__(0, "z"), str(x))[1])(STR("abc")), (lambda x: (x.__setitem__(slice(0, 2), "zz"), str(x))[1])(STR("abc")), (lambda x: (x.__setitem__(slice(0, 2), "zzzz"), str(x))[1])(STR("abc")), (lambda x: (x.__setitem__(slice(0, 3, 2), "zz"), str(x))[1])(STR("abcdef")), (lambda x: (x.__setitem__(0, 120), str(x))[1])(STR("abc"))])
call("string.setitem_multi", lambda: STR("abc").__setitem__(0, "zz"))
call("string.setitem_extended", lambda: STR("abcdef").__setitem__(slice(0, 3, 2), "zzz"))
call("string.setitem_oob", lambda: STR("abc").__setitem__(5, "z"))
call("string.delitem", lambda: [(lambda x: (x.__delitem__(0), str(x))[1])(STR("abc")), (lambda x: (x.__delitem__(slice(0, 2)), str(x))[1])(STR("abc"))])
call("string.add", lambda: [str(STR("a") + STR("b")), type(STR("a") + STR("b")).__name__, str("x" + STR("b")), type("x" + STR("b")).__name__, str(STR("a") + "b"), type(STR("a") + "b").__name__])
call("string.add_int", lambda: STR("a") + 1)
call("string.compare", lambda: [STR("a") == STR("a"), STR("a") == "a", STR("a") == STR("b"), STR("a") != STR("b"), STR("a") != "a", STR("a") < STR("b"), STR("a") < "b", STR("a") < STR("a"), STR("a") <= STR("a"), STR("b") > STR("a"), STR("b") >= STR("a"), STR("a") == 1])
call("string.lt_int", lambda: STR("a") < 1)
call("string.hash", lambda: hash(STR("a")))
call("string.iter", lambda: [list(STR("abc")), type(STR("abc").iterator()).__name__, "a" in STR("abc"), "z" in STR("abc"), "ab" in STR("abc")])
call("string.assign", lambda: (lambda x: (x.assign("zz"), str(x), x.assign(STR("yy")), str(x), x.assign(3, "q"), str(x), x.assign("hello", 1, 2), str(x))[1::2])(STR("abc")))
call("string.find", lambda: [STR("abcabc").find("bc"), STR("abcabc").find("bc", 2), STR("abcabc").find("z"), STR("abcabc").find(STR("c")), STR("abc").find(""), STR("a").find(1)])
call("string.find_negative", lambda: STR("a").find("a", -1))
call("string.rfind", lambda: [STR("abcabc").rfind("bc"), STR("abcabc").rfind("bc", 3), STR("abcabc").rfind("z"), STR("abcabc").rfind("c", 2), STR("abcabc").rfind("c")])
call("string.find_of", lambda: [STR("hello").find_first_of("lo"), STR("hello").find_first_of("lo", 3), STR("hello").find_first_of("z"), STR("hello").find_first_not_of("he"), STR("hello").find_last_of("lo"), STR("hello").find_last_not_of("lo")])
call("string.find_of_empty", lambda: [STR("abc").find_first_of(""), STR("abc").find_last_of(""), STR("abc").find_first_not_of(""), STR("abc").find_last_not_of("")])
call("string.find_of_position", lambda: [STR("hello").find_last_of("lo", 3), STR("hello").find_first_not_of("he", 3), STR("hello").find_last_not_of("lo", 2)])
call("string.find_of_utf8", lambda: STR("hello").find_first_of(pcbnew.UTF8("lo")))
call("string.substr", lambda: [STR("hello").substr(), STR("hello").substr(1), STR("hello").substr(1, 2), STR("hello").substr(5), STR("hello").substr(2, 100), type(STR("hello").substr(1)).__name__])
call("string.insert", lambda: [(lambda x: (x.insert(1, "ZZ"), str(x))[1])(STR("abc")), (lambda x: (x.insert(x.begin(), "Z"), str(x))[1])(STR("abc")) if False else "", (lambda x: (x.insert(1, 3, "q"), str(x))[1])(STR("abc")), type(STR("abc").insert(1, "ZZ")).__name__])
call("string.erase", lambda: [(lambda x: (x.erase(1), str(x))[1])(STR("abc")), (lambda x: (x.erase(1, 1), str(x))[1])(STR("abc")), type(STR("abc").erase(1)).__name__])
call("string.replace", lambda: [(lambda x: (x.replace(0, 1, "ZZ"), str(x))[1])(STR("abc")), (lambda x: (x.replace(0, 1, 3, "q"), str(x))[1])(STR("abc")), (lambda x: (x.replace(1, 5, "Q"), str(x))[1])(STR("abc")), type(STR("abc").replace(0, 1, "ZZ")).__name__])
call("string.resize", lambda: (lambda x: (x.resize(5), x.size(), x.resize(2), str(x), x.resize(4, "z"), str(x))[3::2])(STR("abc")))
call("string.resize_negative", lambda: STR("a").resize(-1))
call("string.reserve", lambda: (lambda x: (x.reserve(100), x.capacity() >= 100, x.shrink_to_fit(), x.size())[1:])(STR("abc")))
call("string.swap", lambda: (lambda a, b: (a.swap(b), str(a), str(b))[1:])(STR("a"), STR("b")))
call("string.copy", lambda: STR("abc").copy("xx"))
call("string.iterators", lambda: [type(x).__name__ for x in (STR("a").begin(), STR("a").end(), STR("a").rbegin(), STR("a").rend(), STR("a").iterator(), STR("a").get_allocator())])
call("string.has", lambda: [hasattr(STR(), name) for name in ("upper", "lower", "strip", "split", "join", "startswith", "endswith", "format", "encode", "decode", "append", "push_back", "pop_back", "clear", "front", "back", "compare", "data", "at", "__iadd__", "__mul__", "assign", "c_str", "capacity", "copy", "empty", "erase", "find", "insert", "length", "max_size", "npos", "replace", "reserve", "resize", "rfind", "shrink_to_fit", "size", "substr", "swap", "thisown")])
call("string.repr", lambda: repr(STR("a"))[:60])
UM = pcbnew.str_utf8_Map
UTF = pcbnew.UTF8


def utf_map():
    m = UM()
    m["b"] = UTF("2")
    m["a"] = UTF("1")
    return m


call("str_utf8_Map.new", lambda: [UM().size(), UM().empty(), len(UM()), bool(UM()), list(UM()), repr(UM())[:50]])
call("str_utf8_Map.fill", lambda: (lambda m: [m.size(), [str(k) for k in m], [type(k).__name__ for k in m.keys()], [type(v).__name__ for v in m.values()], [str(v) for v in m.values()], [(type(a).__name__, type(b).__name__) for a, b in m.items()], type(m["a"]).__name__, str(m["a"]), "a" in m, "z" in m, m.count("a"), m.count("z"), m.has_key("a")])(utf_map()))
call("str_utf8_Map.asdict", lambda: utf_map().asdict())
call("str_utf8_Map.setitem_str", lambda: utf_map().__setitem__("c", "x"))
call("str_utf8_Map.setitem_key", lambda: utf_map().__setitem__(1, UTF("x")))
call("str_utf8_Map.missing", lambda: utf_map()["z"])
call("str_utf8_Map.delitem", lambda: (lambda m: (m.__delitem__("a"), [str(k) for k in m])[1])(utf_map()))
call("str_utf8_Map.erase", lambda: [utf_map().erase("a"), utf_map().erase("z")])
call("str_utf8_Map.iterators", lambda: (lambda m: [[type(x).__name__ for x in m.iterator().next()], [type(x).__name__ for x in m.iterkeys()], [type(x).__name__ for x in m.itervalues()], type(m.key_iterator().next()).__name__, type(m.value_iterator().next()).__name__, [type(x).__name__ for x in (m.begin(), m.end(), m.rbegin(), m.rend(), m.find("a"), m.lower_bound("a"), m.upper_bound("a"))]])(utf_map()))
call("str_utf8_Map.copy", lambda: UM(utf_map()).size())
call("str_utf8_Map.contains_int", lambda: 1 in utf_map())
call("str_utf8_Map.count_int", lambda: utf_map().count(1))
call("str_utf8_Map.alias", lambda: (lambda m: [m["a"] is m["a"], m["a"] == m["a"], (m["a"].clear(), str(m["a"]))[1]])(utf_map()))
call("str_utf8_Map.swap", lambda: (lambda a, b: (a.swap(b), a.size(), b.size())[1:])(utf_map(), UM()))
call("str_utf8_Map.has", lambda: [hasattr(UM(), name) for name in ("asdict", "begin", "clear", "count", "empty", "end", "erase", "find", "get_allocator", "has_key", "items", "iterator", "iteritems", "iterkeys", "itervalues", "key_iterator", "keys", "lower_bound", "rbegin", "rend", "size", "swap", "thisown", "upper_bound", "value_iterator", "values", "get", "update")])

def field_state(owner, names):
    def describe(value):
        if value is None or isinstance(value, (bool, int, str)):
            return [type(value).__name__, value]
        if hasattr(value, "x") and hasattr(value, "y"):
            return [type(value).__name__, value.x, value.y]
        return [type(value).__name__]

    return [[name] + describe(getattr(owner, name)) for name in names]


DATA_FIELDS = {
    "ARC_MID": ("center", "end", "mid", "start"),
    "CLIPPER_Z_VALUE": ("m_FirstArcIdx", "m_SecondArcIdx"),
    "ISOLATED_ISLANDS": ("m_IsolatedOutlines", "m_SingleConnectionOutlines"),
    "ZONE_LAYER_PROPERTIES": ("hatching_offset",),
    "LAYERS_CHECKED": ("has_error", "layers"),
    "FP_UNIT_INFO": ("m_pins", "m_unitName"),
    "EDA_SHAPE_HATCH_CACHE_DATA": ("hatchLines", "hatching"),
    "JOBFILE_PARAMS": ("m_GerberFileList", "m_LayerId"),
    "RN_DYNAMIC_LINE": ("a", "b", "netCode"),
    "FOOTPRINT_COURTYARD_CACHE_DATA": ("back", "back_hash", "front", "front_hash"),
    "D356_RECORD": ("access", "drill", "end_layer", "hole", "mechanical", "midpoint", "netname", "pin", "refdes", "rotation", "smd", "soldermask", "start_layer", "x_location", "x_size", "y_location", "y_size"),
}
for data_class, data_names in DATA_FIELDS.items():
    call(f"{data_class}.new", lambda: field_state(getattr(pcbnew, data_class)(), data_names))
    call(f"{data_class}.eq", lambda: [getattr(pcbnew, data_class)() == getattr(pcbnew, data_class)(), getattr(pcbnew, data_class)() != getattr(pcbnew, data_class)()])
    call(f"{data_class}.has", lambda: [hasattr(getattr(pcbnew, data_class)(), name) for name in data_names + ("thisown", "foo")])
    call(f"{data_class}.new_arg", lambda: getattr(pcbnew, data_class)(1, 2, 3))
call("ARC_MID.set", lambda: (lambda o: (setattr(o, "center", pcbnew.VECTOR2I(1, 2)), setattr(o, "mid", pcbnew.VECTOR2I(3, 4)), field_state(o, DATA_FIELDS["ARC_MID"]))[2])(pcbnew.ARC_MID()))
call("ARC_MID.set_wxpoint", lambda: setattr(pcbnew.ARC_MID(), "center", pcbnew.wxPoint(1, 2)))
call("ARC_MID.set_tuple", lambda: setattr(pcbnew.ARC_MID(), "center", (1, 2)))
call("ARC_MID.set_int", lambda: setattr(pcbnew.ARC_MID(), "center", 1))
call("ARC_MID.alias", lambda: (lambda o: (o.center.__setattr__("x", 5), o.center.x)[1])(pcbnew.ARC_MID()))
call("ARC_MID.set_copy", lambda: (lambda o, v: (setattr(o, "mid", v), v.__setattr__("x", 9), o.mid.x)[2])(pcbnew.ARC_MID(), pcbnew.VECTOR2I(1, 2)))
call("ISOLATED_ISLANDS.set", lambda: (lambda o: (setattr(o, "m_IsolatedOutlines", pcbnew.intVector([1, 2])), list(o.m_IsolatedOutlines))[1])(pcbnew.ISOLATED_ISLANDS()))
call("ISOLATED_ISLANDS.set_list", lambda: setattr(pcbnew.ISOLATED_ISLANDS(), "m_IsolatedOutlines", [1, 2]))
call("ISOLATED_ISLANDS.alias", lambda: (lambda o: (o.m_IsolatedOutlines.append(3), list(o.m_IsolatedOutlines))[1])(pcbnew.ISOLATED_ISLANDS()))
call("LAYERS_CHECKED.set", lambda: (lambda o: (setattr(o, "has_error", True), setattr(o, "layers", pcbnew.LSET.AllCuMask()), [o.has_error, len(o.layers.Seq())])[2])(pcbnew.LAYERS_CHECKED()))
call("LAYERS_CHECKED.set_error_int", lambda: setattr(pcbnew.LAYERS_CHECKED(), "has_error", 1))
call("LAYERS_CHECKED.set_layers_int", lambda: setattr(pcbnew.LAYERS_CHECKED(), "layers", 1))
call("LAYERS_CHECKED.new_layer", lambda: (lambda o: [o.has_error, [int(x) for x in o.layers.Seq()]])(pcbnew.LAYERS_CHECKED(pcbnew.F_Cu)))
call("LAYERS_CHECKED.new_lset", lambda: pcbnew.LAYERS_CHECKED(pcbnew.LSET.AllCuMask()))
call("FP_UNIT_INFO.set", lambda: (lambda o: (setattr(o, "m_unitName", "u"), o.m_unitName)[1])(pcbnew.FP_UNIT_INFO()))
call("FP_UNIT_INFO.set_int", lambda: (lambda o: (setattr(o, "m_unitName", 1), o.m_unitName)[1])(pcbnew.FP_UNIT_INFO()))
call("JOBFILE_PARAMS.set_list", lambda: setattr(pcbnew.JOBFILE_PARAMS(), "m_GerberFileList", ["a", "b"]))
call("JOBFILE_PARAMS.alias", lambda: (lambda o: (o.m_LayerId.append(3), list(o.m_LayerId))[1])(pcbnew.JOBFILE_PARAMS()))
call("JOBFILE_PARAMS.list_type", lambda: type(pcbnew.JOBFILE_PARAMS().m_GerberFileList).__name__)
call("RN_DYNAMIC_LINE.set", lambda: (lambda o: (setattr(o, "netCode", 5), setattr(o, "a", pcbnew.VECTOR2I(1, 2)), field_state(o, DATA_FIELDS["RN_DYNAMIC_LINE"]))[2])(pcbnew.RN_DYNAMIC_LINE()))
call("RN_DYNAMIC_LINE.set_str", lambda: setattr(pcbnew.RN_DYNAMIC_LINE(), "netCode", "a"))
call("D356_RECORD.set", lambda: (lambda o: (setattr(o, "refdes", "R1"), setattr(o, "x_location", 5), setattr(o, "hole", True), setattr(o, "netname", 1), field_state(o, DATA_FIELDS["D356_RECORD"]))[4])(pcbnew.D356_RECORD()))
call("D356_RECORD.set_bool_int", lambda: setattr(pcbnew.D356_RECORD(), "hole", 1))
call("D356_RECORD.set_big", lambda: setattr(pcbnew.D356_RECORD(), "x_location", 2**40))
call("D356_RECORD.set_float", lambda: setattr(pcbnew.D356_RECORD(), "x_location", 1.5))
call("EDA_SHAPE_HATCH_CACHE_DATA.alias", lambda: (lambda o: (o.hatching.NewOutline(), o.hatching.OutlineCount())[1])(pcbnew.EDA_SHAPE_HATCH_CACHE_DATA()))
call("EDA_SHAPE_HATCH_CACHE_DATA.hatching_type", lambda: (lambda o: (type(o.hatching).__name__, o.hatching.OutlineCount()))(pcbnew.EDA_SHAPE_HATCH_CACHE_DATA()))

def variant_state(owner):
    return [owner.GetName(), owner.GetDNP(), owner.GetExcludedFromBOM(), owner.GetExcludedFromPosFiles(), sorted((str(k), str(v)) for k, v in owner.GetFields().items())]


call("FOOTPRINT_VARIANT.new", lambda: variant_state(pcbnew.FOOTPRINT_VARIANT()))
call("FOOTPRINT_VARIANT.new_name", lambda: variant_state(pcbnew.FOOTPRINT_VARIANT("v")))
call("FOOTPRINT_VARIANT.new_int", lambda: variant_state(pcbnew.FOOTPRINT_VARIANT(5)))
call("FOOTPRINT_VARIANT.new_two", lambda: pcbnew.FOOTPRINT_VARIANT("a", "b"))
call("FOOTPRINT_VARIANT.new_none", lambda: variant_state(pcbnew.FOOTPRINT_VARIANT(None)))
call("FOOTPRINT_VARIANT.new_copy", lambda: variant_state(pcbnew.FOOTPRINT_VARIANT(pcbnew.FOOTPRINT_VARIANT("x"))) [0][:4] == "<pcb")
call("FOOTPRINT_VARIANT.name", lambda: (lambda o: (o.SetName("n"), o.GetName(), o.SetName(7), o.GetName(), o.SetName(None), o.GetName()))(pcbnew.FOOTPRINT_VARIANT()))
call("FOOTPRINT_VARIANT.flags", lambda: (lambda o: (o.SetDNP(True), o.SetExcludedFromBOM(True), o.SetExcludedFromPosFiles(True), variant_state(o))[3])(pcbnew.FOOTPRINT_VARIANT()))
call("FOOTPRINT_VARIANT.dnp_int", lambda: pcbnew.FOOTPRINT_VARIANT().SetDNP(1))
call("FOOTPRINT_VARIANT.bom_int", lambda: pcbnew.FOOTPRINT_VARIANT().SetExcludedFromBOM(1))
call("FOOTPRINT_VARIANT.pos_str", lambda: pcbnew.FOOTPRINT_VARIANT().SetExcludedFromPosFiles("a"))
call("FOOTPRINT_VARIANT.dnp_none", lambda: pcbnew.FOOTPRINT_VARIANT().SetDNP(None))
call("FOOTPRINT_VARIANT.fields", lambda: (lambda o: (o.SetFieldValue("a", "1"), o.SetFieldValue("b", 2), o.SetFieldValue("a", "3"), variant_state(o), o.GetFieldValue("a"), o.GetFieldValue("zz"), o.GetFieldValue(5), o.HasFieldValue("a"), o.HasFieldValue("zz"))[3:])(pcbnew.FOOTPRINT_VARIANT()))
call("FOOTPRINT_VARIANT.fields_copy", lambda: (lambda o: (o.SetFieldValue("a", "1"), o.GetFields().__setitem__("b", "2"), variant_state(o))[2])(pcbnew.FOOTPRINT_VARIANT()))
call("FOOTPRINT_VARIANT.fields_type", lambda: type(pcbnew.FOOTPRINT_VARIANT().GetFields()).__name__)
call("FOOTPRINT_VARIANT.set_field_none", lambda: pcbnew.FOOTPRINT_VARIANT().SetFieldValue("a", None))
call("FOOTPRINT_VARIANT.get_field_wx", lambda: pcbnew.FOOTPRINT_VARIANT().GetFieldValue(pcbnew.wxString()))
call("FOOTPRINT_VARIANT.eq", lambda: [pcbnew.FOOTPRINT_VARIANT() == pcbnew.FOOTPRINT_VARIANT(), pcbnew.FOOTPRINT_VARIANT("a") == pcbnew.FOOTPRINT_VARIANT("b"), pcbnew.FOOTPRINT_VARIANT("a") != pcbnew.FOOTPRINT_VARIANT("a")])
call("FOOTPRINT_VARIANT.eq_flags", lambda: (lambda a, b: (a.SetDNP(True), a == b, b.SetDNP(True), a == b)[1::2])(pcbnew.FOOTPRINT_VARIANT(), pcbnew.FOOTPRINT_VARIANT()))
call("FOOTPRINT_VARIANT.eq_fields", lambda: (lambda a, b: (a.SetFieldValue("k", "v"), a == b, b.SetFieldValue("k", "v"), a == b)[1::2])(pcbnew.FOOTPRINT_VARIANT(), pcbnew.FOOTPRINT_VARIANT()))
call("FOOTPRINT_VARIANT.eq_other", lambda: pcbnew.FOOTPRINT_VARIANT() == 1)
call("FOOTPRINT_VARIANT.hash", lambda: hash(pcbnew.FOOTPRINT_VARIANT()))
call("FOOTPRINT_VARIANT.has", lambda: [hasattr(pcbnew.FOOTPRINT_VARIANT(), name) for name in ("GetName", "SetName", "GetDNP", "SetDNP", "GetExcludedFromBOM", "SetExcludedFromBOM", "GetExcludedFromPosFiles", "SetExcludedFromPosFiles", "GetFieldValue", "SetFieldValue", "HasFieldValue", "GetFields", "thisown", "foo")])

call("KI_PARAM_ERROR.new", lambda: str(pcbnew.KI_PARAM_ERROR().What()))
call("KI_PARAM_ERROR.new_wx", lambda: (lambda w: str(pcbnew.KI_PARAM_ERROR(w).What()))(pcbnew.wxString()))
call("KI_PARAM_ERROR.new_str", lambda: pcbnew.KI_PARAM_ERROR("a"))
call("KI_PARAM_ERROR.new_two", lambda: pcbnew.KI_PARAM_ERROR(pcbnew.wxString(), pcbnew.wxString()))
call("KI_PARAM_ERROR.what_type", lambda: type(pcbnew.KI_PARAM_ERROR().What()).__name__)
call("KI_PARAM_ERROR.eq", lambda: pcbnew.KI_PARAM_ERROR() == pcbnew.KI_PARAM_ERROR())
call("KI_PARAM_ERROR.has", lambda: [hasattr(pcbnew.KI_PARAM_ERROR(), name) for name in ("What", "thisown", "what", "foo")])
call("KI_PARAM_ERROR.is_exception", lambda: isinstance(pcbnew.KI_PARAM_ERROR(), BaseException))

call("IO_ERROR.new", lambda: [str(pcbnew.IO_ERROR().What()), str(pcbnew.IO_ERROR().Problem()), str(pcbnew.IO_ERROR().Where()), pcbnew.IO_ERROR().what()])
call("IO_ERROR.new_four", lambda: (lambda e: [str(e.What()), str(e.Problem()), str(e.Where()), e.what()])(pcbnew.IO_ERROR(pcbnew.wxString(), "a/b/c.cpp", "fn", 3)))
call("IO_ERROR.init", lambda: (lambda e: (e.init(pcbnew.wxString(), "dir/file.cpp", "func", 12), [str(e.What()), str(e.Problem()), str(e.Where()), e.what()])[1])(pcbnew.IO_ERROR()))
call("IO_ERROR.init_nodir", lambda: (lambda e: (e.init(pcbnew.wxString(), "file.cpp", "func", 12), str(e.Where()))[1])(pcbnew.IO_ERROR()))
call("IO_ERROR.init_trailing", lambda: (lambda e: (e.init(pcbnew.wxString(), "dir/", "", -1), str(e.Where()))[1])(pcbnew.IO_ERROR()))
call("IO_ERROR.init_str", lambda: pcbnew.IO_ERROR().init("p", "f", "g", 1))
call("IO_ERROR.init_bad_line", lambda: pcbnew.IO_ERROR().init(pcbnew.wxString(), "f", "g", "1"))
call("IO_ERROR.init_bad_file", lambda: pcbnew.IO_ERROR().init(pcbnew.wxString(), 1, "g", 1))
call("IO_ERROR.new_str", lambda: pcbnew.IO_ERROR("p"))
call("IO_ERROR.new_three", lambda: pcbnew.IO_ERROR(pcbnew.wxString(), "a", "b"))
call("IO_ERROR.is_exception", lambda: isinstance(pcbnew.IO_ERROR(), BaseException))
call("IO_ERROR.has", lambda: [hasattr(pcbnew.IO_ERROR(), name) for name in ("What", "Problem", "Where", "what", "init", "thisown", "foo")])

call("OUTPUTFORMATTER.new", lambda: pcbnew.OUTPUTFORMATTER())
call("OUTPUTFORMATTER.has", lambda: [hasattr(pcbnew.OUTPUTFORMATTER, name) for name in ("Print", "Finish", "GetQuoteChar", "Quotes", "Quotew", "thisown", "foo")])

call("STRING_FORMATTER.new", lambda: (lambda f: [f.GetString(), f.GetQuoteChar("")])(pcbnew.STRING_FORMATTER()))
call("STRING_FORMATTER.new_reserve", lambda: pcbnew.STRING_FORMATTER(10).GetString())
call("STRING_FORMATTER.new_quote", lambda: pcbnew.STRING_FORMATTER(10, "'").GetQuoteChar("a b"))
call("STRING_FORMATTER.new_quote_int", lambda: pcbnew.STRING_FORMATTER(10, 39).GetQuoteChar("a b"))
call("STRING_FORMATTER.new_quote_long", lambda: pcbnew.STRING_FORMATTER(10, "ab"))
call("STRING_FORMATTER.new_str", lambda: pcbnew.STRING_FORMATTER("a"))
call("STRING_FORMATTER.new_three", lambda: pcbnew.STRING_FORMATTER(1, "a", 3))
call("STRING_FORMATTER.new_float", lambda: pcbnew.STRING_FORMATTER(1.5))
call("STRING_FORMATTER.new_bool", lambda: pcbnew.STRING_FORMATTER(True).GetString())
call("STRING_FORMATTER.print", lambda: (lambda f: (f.Print("(a b)"), f.GetString())[1])(pcbnew.STRING_FORMATTER()))
call("STRING_FORMATTER.print_count", lambda: pcbnew.STRING_FORMATTER().Print("abc"))
call("STRING_FORMATTER.print_nest", lambda: (lambda f: (f.Print(2, "x"), f.Print(0, "y"), f.Print(-1, "z"), f.GetString())[3])(pcbnew.STRING_FORMATTER()))
call("STRING_FORMATTER.print_nest_count", lambda: pcbnew.STRING_FORMATTER().Print(3, "x"))
call("STRING_FORMATTER.print_percent", lambda: (lambda f: (f.Print("100%%"), f.GetString())[1])(pcbnew.STRING_FORMATTER()))
call("STRING_FORMATTER.print_percent_count", lambda: pcbnew.STRING_FORMATTER().Print("100%%"))
call("STRING_FORMATTER.print_utf8", lambda: pcbnew.STRING_FORMATTER().Print("é"))
call("STRING_FORMATTER.print_int", lambda: pcbnew.STRING_FORMATTER().Print(1))
call("STRING_FORMATTER.print_none", lambda: pcbnew.STRING_FORMATTER().Print())
call("STRING_FORMATTER.print_three", lambda: pcbnew.STRING_FORMATTER().Print(1, "a", "b"))
call("STRING_FORMATTER.print_bad_nest", lambda: pcbnew.STRING_FORMATTER().Print("a", "b"))
call("STRING_FORMATTER.print_float_nest", lambda: pcbnew.STRING_FORMATTER().Print(1.5, "b"))
call("STRING_FORMATTER.print_wx", lambda: pcbnew.STRING_FORMATTER().Print(pcbnew.wxString()))
call("STRING_FORMATTER.print_empty", lambda: pcbnew.STRING_FORMATTER().Print(""))
call("STRING_FORMATTER.clear", lambda: (lambda f: (f.Print("abc"), f.Clear(), f.GetString())[2])(pcbnew.STRING_FORMATTER()))
call("STRING_FORMATTER.clear_ret", lambda: pcbnew.STRING_FORMATTER().Clear())
call("STRING_FORMATTER.finish", lambda: pcbnew.STRING_FORMATTER().Finish())
call("STRING_FORMATTER.strip", lambda: (lambda f: (f.Print("( a\tb\n\"c\" )"), f.StripUseless(), f.GetString())[2])(pcbnew.STRING_FORMATTER()))
call("STRING_FORMATTER.strip_ret", lambda: pcbnew.STRING_FORMATTER().StripUseless())
call("STRING_FORMATTER.mutable", lambda: (lambda f: (f.Print("abc"), str(f.MutableString()))[1])(pcbnew.STRING_FORMATTER()))
call("STRING_FORMATTER.mutable_type", lambda: type(pcbnew.STRING_FORMATTER().MutableString()).__name__)
call("STRING_FORMATTER.mutable_alias", lambda: (lambda f: (f.Print("abc"), f.MutableString().clear(), f.GetString())[2])(pcbnew.STRING_FORMATTER()))
call("STRING_FORMATTER.mutable_append", lambda: (lambda f: (f.MutableString().append("zz"), f.GetString())[1])(pcbnew.STRING_FORMATTER()))
call("STRING_FORMATTER.get_string_type", lambda: type(pcbnew.STRING_FORMATTER().GetString()).__name__)
call("STRING_FORMATTER.quotes", lambda: [pcbnew.STRING_FORMATTER().Quotes(text) for text in ("", "abc", "a b", "a\nb", "a\rb", "a\\b", "a\"b", "\t", "é", "a\x01b")])
call("STRING_FORMATTER.quotes_wx", lambda: pcbnew.STRING_FORMATTER().Quotes(pcbnew.wxString()))
call("STRING_FORMATTER.quotes_int", lambda: pcbnew.STRING_FORMATTER().Quotes(1))
call("STRING_FORMATTER.quotes_none", lambda: pcbnew.STRING_FORMATTER().Quotes(None))
call("STRING_FORMATTER.quotew", lambda: [pcbnew.STRING_FORMATTER().Quotew(pcbnew.wxString())])
call("STRING_FORMATTER.quotew_str", lambda: pcbnew.STRING_FORMATTER().Quotew("a\"b"))
call("STRING_FORMATTER.quotew_int", lambda: pcbnew.STRING_FORMATTER().Quotew(1))
call("STRING_FORMATTER.quotew_utf8", lambda: pcbnew.STRING_FORMATTER().Quotew("é\n"))
call("STRING_FORMATTER.quote_char", lambda: [pcbnew.STRING_FORMATTER().GetQuoteChar(text) for text in ("", "abc", "a b", "#a", "a#", "-a", "a-b", "a(b", "a)b", "a%b", "a{b", "a}b", "a\tb", "a\nb", "a\"b", "é", "a'b")])
call("STRING_FORMATTER.quote_char_custom", lambda: [pcbnew.STRING_FORMATTER(5, "'").GetQuoteChar(text) for text in ("", "abc", "a b", "#a")])
call("STRING_FORMATTER.quote_char_int", lambda: pcbnew.STRING_FORMATTER().GetQuoteChar(1))
call("STRING_FORMATTER.quote_char_wx", lambda: pcbnew.STRING_FORMATTER().GetQuoteChar(pcbnew.wxString()))
call("STRING_FORMATTER.has", lambda: [hasattr(pcbnew.STRING_FORMATTER(), name) for name in ("Print", "Finish", "GetQuoteChar", "Quotes", "Quotew", "GetString", "Clear", "StripUseless", "MutableString", "thisown", "foo")])
call("STRING_FORMATTER.isinstance", lambda: isinstance(pcbnew.STRING_FORMATTER(), pcbnew.OUTPUTFORMATTER))
call("STRING_FORMATTER.eq", lambda: pcbnew.STRING_FORMATTER() == pcbnew.STRING_FORMATTER())

call("StructColors.new", lambda: field_state(pcbnew.StructColors(), ("m_Blue", "m_ColorName", "m_Green", "m_LightColor", "m_Numcolor", "m_Red")))
call("StructColors.new_arg", lambda: pcbnew.StructColors(1))
call("StructColors.colorRefs", lambda: field_state(pcbnew.colorRefs(), ("m_Blue", "m_ColorName", "m_Green", "m_LightColor", "m_Numcolor", "m_Red")))
call("StructColors.eq", lambda: pcbnew.StructColors() == pcbnew.StructColors())
call("StructColors.has", lambda: [hasattr(pcbnew.StructColors, name) for name in ("m_Blue", "m_ColorName", "m_Green", "m_LightColor", "m_Numcolor", "m_Red", "thisown", "foo")])
call("StructColors.set", lambda: (lambda o: (setattr(o, "m_Blue", 5), setattr(o, "m_Green", True), setattr(o, "m_Red", 255), setattr(o, "m_Numcolor", -1), setattr(o, "m_LightColor", 300), setattr(o, "m_ColorName", "x"), field_state(o, ("m_Blue", "m_ColorName", "m_Green", "m_LightColor", "m_Numcolor", "m_Red")))[6])(pcbnew.StructColors()))
call("StructColors.set_big", lambda: setattr(pcbnew.StructColors(), "m_Blue", 256))
call("StructColors.set_neg", lambda: setattr(pcbnew.StructColors(), "m_Red", -1))
call("StructColors.set_float", lambda: setattr(pcbnew.StructColors(), "m_Green", 1.5))
call("StructColors.set_str", lambda: setattr(pcbnew.StructColors(), "m_Green", "a"))
call("StructColors.set_none", lambda: setattr(pcbnew.StructColors(), "m_Blue", None))
call("StructColors.set_num_float", lambda: setattr(pcbnew.StructColors(), "m_Numcolor", 1.5))
call("StructColors.set_num_big", lambda: setattr(pcbnew.StructColors(), "m_Numcolor", 2**33))
call("StructColors.set_light_none", lambda: setattr(pcbnew.StructColors(), "m_LightColor", None))
call("StructColors.set_name_int", lambda: setattr(pcbnew.StructColors(), "m_ColorName", 1))
call("StructColors.set_name_none", lambda: setattr(pcbnew.StructColors(), "m_ColorName", None))
call("StructColors.set_name_bytes", lambda: setattr(pcbnew.StructColors(), "m_ColorName", b"b"))

KIID_U = "01234567-89ab-cdef-0123-456789abcdef"
KIID_V = "11111111-2222-3333-4444-555555555555"
KIID_NIL = "00000000-0000-0000-0000-000000000000"


def seeded(seed, function):
    pcbnew.KIID.SeedGenerator(seed)
    try:
        return function()
    finally:
        pcbnew.KIID.CreateNilUuids(False)


def kiid_text(text):
    return pcbnew.KIID(text).AsString()


for kiid_name, kiid_argument in (
    ("str", KIID_U), ("upper", KIID_U.upper()), ("nodash", KIID_U.replace("-", "")), ("braces", "{" + KIID_U + "}"), ("nil", KIID_NIL),
    ("legacy8", "1a2b3c4d"), ("legacy_upper", "ABCDEF12"), ("legacy1", "1"), ("legacy3", "abc"), ("legacy0", "0"), ("legacy_ffff", "ffffffff"), ("short", "123"),
):
    call(f"KIID.new_{kiid_name}", lambda: [pcbnew.KIID(kiid_argument).AsString(), pcbnew.KIID(kiid_argument).AsLegacyTimestamp(), pcbnew.KIID(kiid_argument).AsLegacyTimestampString(), pcbnew.KIID(kiid_argument).IsLegacyTimestamp()])
for kiid_name, kiid_argument in (("bad", "zz"), ("empty", ""), ("nine", "123456789"), ("ws", " " + KIID_U), ("partial_dash", "01234567-89abcdef0123456789abcdef"), ("dash_wrong", "0123456789ab-cdef-0123-456789abcdef"), ("braces_open", "{" + KIID_U), ("braces_mismatch", "{" + KIID_U + ")"), ("trailing", KIID_U + "0"), ("utf8", "é")):
    call(f"KIID.new_random_{kiid_name}", lambda: seeded(5, lambda: pcbnew.KIID(kiid_argument).AsString()))
call("KIID.new_zero", lambda: pcbnew.KIID(0).AsString())
call("KIID.new_false", lambda: pcbnew.KIID(False).AsString())
call("KIID.new_float", lambda: pcbnew.KIID(1.5))
call("KIID.new_none", lambda: pcbnew.KIID(None))
call("KIID.new_two", lambda: pcbnew.KIID(KIID_U, KIID_U))
call("KIID.new_copy", lambda: pcbnew.KIID(pcbnew.KIID(KIID_U)))
call("KIID.new_list", lambda: pcbnew.KIID([]))
call("KIID.new_bytes", lambda: pcbnew.KIID(b"a"))
call("KIID.new_seeded", lambda: seeded(5, lambda: [pcbnew.KIID().AsString(), pcbnew.KIID().AsString()]))
call("KIID.new_seeded_again", lambda: seeded(5, lambda: pcbnew.KIID().AsString()))
for kiid_seed in (0, 1, 7, 12345, 2**32 - 1):
    call(f"KIID.seed_{kiid_seed}", lambda: seeded(kiid_seed, lambda: [pcbnew.KIID().AsString() for _ in range(5)]))
call("KIID.new_unseeded_shape", lambda: (lambda text: [len(text), text[8], text[13], text[14], text[18], text[19], text[23], text[19] in "89ab"])(pcbnew.KIID().AsString()))
call("KIID.new_unseeded_distinct", lambda: pcbnew.KIID().AsString() != pcbnew.KIID().AsString())
call("KIID.seed_str", lambda: pcbnew.KIID.SeedGenerator("a"))
call("KIID.seed_neg", lambda: pcbnew.KIID.SeedGenerator(-1))
call("KIID.seed_big", lambda: pcbnew.KIID.SeedGenerator(2**32))
call("KIID.seed_float", lambda: pcbnew.KIID.SeedGenerator(1.5))
call("KIID.seed_none", lambda: pcbnew.KIID.SeedGenerator(None))
call("KIID.seed_ret", lambda: pcbnew.KIID.SeedGenerator(5))
call("KIID.nil_flag", lambda: seeded(5, lambda: (pcbnew.KIID.CreateNilUuids(True), pcbnew.KIID().AsString(), pcbnew.KIID().AsString(), pcbnew.KIID.CreateNilUuids(False), pcbnew.KIID().AsString())[1:]))
call("KIID.nil_flag_default", lambda: seeded(5, lambda: (pcbnew.KIID.CreateNilUuids(), pcbnew.KIID().AsString())[1]))
call("KIID.nil_flag_parse", lambda: seeded(5, lambda: (pcbnew.KIID.CreateNilUuids(True), pcbnew.KIID("zz").AsString())[1]))
call("KIID.nil_flag_convert", lambda: seeded(5, lambda: (pcbnew.KIID.CreateNilUuids(True), (lambda k: (k.ConvertTimestampToUuid(), k.AsString())[1])(pcbnew.KIID("1a2b3c4d")))[1]))
call("KIID.nil_flag_int", lambda: pcbnew.KIID.CreateNilUuids(1))
call("KIID.nil_flag_str", lambda: pcbnew.KIID.CreateNilUuids("a"))
call("KIID.nil_flag_none", lambda: pcbnew.KIID.CreateNilUuids(None))
call("KIID.nil_flag_ret", lambda: pcbnew.KIID.CreateNilUuids(False))
call("KIID.asstd", lambda: [pcbnew.KIID(KIID_U).AsStdString(), type(pcbnew.KIID(KIID_U).AsStdString()).__name__, type(pcbnew.KIID(KIID_U).AsString()).__name__])
call("KIID.legacy", lambda: [pcbnew.KIID(KIID_U).AsLegacyTimestamp(), pcbnew.KIID(KIID_U).AsLegacyTimestampString(), pcbnew.KIID(KIID_U).IsLegacyTimestamp(), pcbnew.KIID("00000000-0000-0000-0000-00001a2b3c4d").IsLegacyTimestamp(), pcbnew.KIID("00000000-0000-0000-0000-00001a2b3c4d").AsLegacyTimestamp(), pcbnew.KIID("80000000").AsLegacyTimestamp()])
call("KIID.increment", lambda: [(lambda k: (k.Increment(), k.AsString())[1])(pcbnew.KIID(text)) for text in (KIID_U, "ffffffff-ffff-ffff-ffff-ffffffffffff", "1a2b3cff", "00000000-0000-0000-00ff-ffffffffffff", KIID_NIL)])
call("KIID.increment_ret", lambda: pcbnew.KIID(KIID_U).Increment())
call("KIID.increment_arg", lambda: pcbnew.KIID(KIID_U).Increment(1))
call("KIID.convert", lambda: seeded(5, lambda: [(lambda k: (k.ConvertTimestampToUuid(), k.AsString(), k.IsLegacyTimestamp())[1:])(pcbnew.KIID(text)) for text in ("1a2b3c4d", KIID_U, KIID_NIL)]))
call("KIID.convert_ret", lambda: pcbnew.KIID(KIID_U).ConvertTimestampToUuid())
call("KIID.convert_class", lambda: pcbnew.KIID.ConvertTimestampToUuid("1a2b3c4d"))
call("KIID.clone", lambda: (lambda k: (k.Clone(pcbnew.KIID(KIID_V)), k.AsString())[1])(pcbnew.KIID(KIID_U)))
call("KIID.clone_ret", lambda: pcbnew.KIID(KIID_U).Clone(pcbnew.KIID(KIID_V)))
call("KIID.clone_str", lambda: pcbnew.KIID(KIID_U).Clone(KIID_V))
call("KIID.clone_none", lambda: pcbnew.KIID(KIID_U).Clone(None))
call("KIID.clone_noarg", lambda: pcbnew.KIID(KIID_U).Clone())
call("KIID.clone_alias", lambda: (lambda a, b: (a.Clone(b), b.Increment(), a.AsString(), b.AsString())[2:])(pcbnew.KIID(KIID_U), pcbnew.KIID(KIID_V)))
call("KIID.from_name", lambda: [pcbnew.KIID.FromName(name).AsString() for name in ("a", "", "é", "KiCad", "a" * 200)])
call("KIID.from_name_inst", lambda: pcbnew.KIID(KIID_U).FromName("a").AsString())
call("KIID.from_name_type", lambda: type(pcbnew.KIID.FromName("a")).__name__)
call("KIID.from_name_int", lambda: pcbnew.KIID.FromName(1))
call("KIID.from_name_none", lambda: pcbnew.KIID.FromName(None))
call("KIID.from_name_bytes", lambda: pcbnew.KIID.FromName(b"a"))
call("KIID.from_name_two", lambda: pcbnew.KIID.FromName("a", "b"))
call("KIID.combine", lambda: [pcbnew.KIID.Combine(pcbnew.KIID(first), pcbnew.KIID(second)).AsString() for first, second in ((KIID_U, KIID_V), (KIID_NIL, KIID_V), (KIID_U, KIID_U), ("1a2b3c4d", "ffffffff"))])
call("KIID.combine_inst", lambda: pcbnew.KIID(KIID_U).Combine(pcbnew.KIID(KIID_U), pcbnew.KIID(KIID_V)).AsString())
call("KIID.combine_one", lambda: pcbnew.KIID.Combine(pcbnew.KIID(KIID_U)))
call("KIID.combine_three", lambda: pcbnew.KIID.Combine(pcbnew.KIID(KIID_U), pcbnew.KIID(KIID_V), pcbnew.KIID(KIID_V)))
call("KIID.combine_str", lambda: pcbnew.KIID.Combine(KIID_U, KIID_V))
call("KIID.combine_none", lambda: pcbnew.KIID.Combine(None, pcbnew.KIID(KIID_V)))
call("KIID.combine_none2", lambda: pcbnew.KIID.Combine(pcbnew.KIID(KIID_V), None))
call("KIID.combine_type", lambda: type(pcbnew.KIID.Combine(pcbnew.KIID(KIID_U), pcbnew.KIID(KIID_V))).__name__)
call("KIID.sniff", lambda: [pcbnew.KIID.SniffTest(text) for text in (KIID_U, KIID_U.upper(), "zz", "", KIID_U.replace("-", ""), KIID_U + "0", "1a2b3c4d", "0123456789abcdef-0123-4567-89abcdef", "g" * 36, "-" * 36, "é" * 36, "0" * 36)])
call("KIID.sniff_int", lambda: pcbnew.KIID.SniffTest(5))
call("KIID.sniff_none", lambda: pcbnew.KIID.SniffTest(None))
call("KIID.sniff_bytes", lambda: pcbnew.KIID.SniffTest(KIID_U.encode()))
call("KIID.sniff_inst", lambda: pcbnew.KIID(KIID_U).SniffTest(KIID_U))
call("KIID.sniff_noarg", lambda: pcbnew.KIID.SniffTest())
call("KIID.eq", lambda: [pcbnew.KIID(KIID_U) == pcbnew.KIID(KIID_U), pcbnew.KIID(KIID_U) == pcbnew.KIID(KIID_U.upper()), pcbnew.KIID(KIID_U) != pcbnew.KIID(KIID_U), pcbnew.KIID(KIID_U) != pcbnew.KIID(KIID_V), pcbnew.KIID(KIID_U) == KIID_U, pcbnew.KIID(KIID_U) == 1, pcbnew.KIID(KIID_U) == None, pcbnew.KIID(KIID_U) != None])
call("KIID.eq_legacy", lambda: [pcbnew.KIID("1a2b3c4d") == pcbnew.KIID("00000000-0000-0000-0000-00001a2b3c4d"), pcbnew.KIID("1a2b3c4d") == pcbnew.KIID("1A2B3C4D")])
call("KIID.lt", lambda: [pcbnew.KIID(KIID_NIL) < pcbnew.KIID(KIID_U), pcbnew.KIID(KIID_U) < pcbnew.KIID(KIID_NIL), pcbnew.KIID(KIID_U) < pcbnew.KIID(KIID_U), pcbnew.KIID(KIID_U) < pcbnew.KIID(KIID_V), pcbnew.KIID("ffffffff-ffff-ffff-ffff-ffffffffffff") < pcbnew.KIID(KIID_V), pcbnew.KIID("00000000-0000-0000-0000-000000000001") < pcbnew.KIID("00000000-0000-0000-0000-000000000002")])
call("KIID.gt", lambda: [pcbnew.KIID(KIID_U) > pcbnew.KIID(KIID_U), pcbnew.KIID(KIID_V) > pcbnew.KIID(KIID_U), pcbnew.KIID(KIID_U) > pcbnew.KIID(KIID_V)])
call("KIID.le", lambda: pcbnew.KIID(KIID_U) <= pcbnew.KIID(KIID_U))
call("KIID.ge", lambda: pcbnew.KIID(KIID_U) >= pcbnew.KIID(KIID_U))
call("KIID.lt_str", lambda: pcbnew.KIID(KIID_U) < KIID_U)
call("KIID.lt_none", lambda: pcbnew.KIID(KIID_U) < None)
call("KIID.hash", lambda: hash(pcbnew.KIID(KIID_U)))
call("KIID.set", lambda: {pcbnew.KIID(KIID_U)})
call("KIID.len", lambda: len(pcbnew.KIID(KIID_U)))
call("KIID.str_form", lambda: [str(pcbnew.KIID(KIID_U))[:34], repr(pcbnew.KIID(KIID_U))[:34], str(pcbnew.KIID(KIID_U)).endswith("> >")])
call("KIID.thisown", lambda: pcbnew.KIID(KIID_U).thisown)
call("KIID.has", lambda: [hasattr(pcbnew.KIID, name) for name in ("AsLegacyTimestamp", "AsLegacyTimestampString", "AsStdString", "AsString", "Clone", "Combine", "ConvertTimestampToUuid", "CreateNilUuids", "FromName", "Increment", "IsLegacyTimestamp", "SeedGenerator", "SniffTest", "thisown", "foo", "__lt__", "__gt__", "__le__", "__ge__", "__eq__", "__ne__")])
call("KIID.m_Uuid_nonnil", lambda: pcbnew.KIID(KIID_U).AsString() != KIID_NIL)
call("KIID.attr_set", lambda: setattr(pcbnew.KIID(KIID_U), "foo", 1))

call("KIID_PATH.new", lambda: [pcbnew.KIID_PATH().AsString(), pcbnew.KIID_PATH().empty(), pcbnew.KIID_PATH().size(), len(pcbnew.KIID_PATH())])
call("KIID_PATH.new_str", lambda: [pcbnew.KIID_PATH(text).AsString() for text in (KIID_U, "/" + KIID_U, "/" + KIID_U + "/" + KIID_V, KIID_U + "/" + KIID_V, "//" + KIID_U + "//", "/", "", "1a2b3c4d", "/1a2b3c4d/" + KIID_U, "{" + KIID_U + "}", KIID_U.upper(), "3")])
call("KIID_PATH.new_random", lambda: seeded(5, lambda: [pcbnew.KIID_PATH(text).AsString() for text in ("zz", "/zz/" + KIID_U + "/yy", "-1", "None", "1.5")]))
call("KIID_PATH.new_objects", lambda: seeded(5, lambda: [pcbnew.KIID_PATH(value).AsString() for value in (3, 2, None, 1.5, True, [pcbnew.KIID(KIID_U)], [KIID_U], pcbnew.KIID(KIID_U), (1, 2))]))
call("KIID_PATH.new_neg", lambda: seeded(5, lambda: pcbnew.KIID_PATH(-1).AsString()))
call("KIID_PATH.new_size", lambda: [pcbnew.KIID_PATH(value).size() for value in (3, 2, 0, "", "/", KIID_U, "/a/b")])
call("KIID_PATH.new_bytes", lambda: pcbnew.KIID_PATH(KIID_U.encode()).AsString())
call("KIID_PATH.new_two", lambda: pcbnew.KIID_PATH(2, pcbnew.KIID(KIID_U)))
call("KIID_PATH.new_copy", lambda: (lambda a: (lambda b: (b.push_back(pcbnew.KIID(KIID_V)), a.AsString(), b.AsString())[1:])(pcbnew.KIID_PATH(a)))(pcbnew.KIID_PATH(KIID_U)))
call("KIID_PATH.size", lambda: [pcbnew.KIID_PATH("/" + KIID_U + "/" + KIID_V).size(), len(pcbnew.KIID_PATH("/" + KIID_U + "/" + KIID_V)), pcbnew.KIID_PATH("/" + KIID_U).empty(), bool(pcbnew.KIID_PATH()), bool(pcbnew.KIID_PATH(KIID_U))])
call("KIID_PATH.items", lambda: [(lambda p: [p[0].AsString(), p[-1].AsString(), p.front().AsString(), p.back().AsString(), [k.AsString() for k in p], type(p[0]).__name__])(pcbnew.KIID_PATH("/" + KIID_U + "/" + KIID_V))])
call("KIID_PATH.getitem_oob", lambda: pcbnew.KIID_PATH(KIID_U)[3])
call("KIID_PATH.getitem_oob_neg", lambda: pcbnew.KIID_PATH(KIID_U)[-3])
call("KIID_PATH.getitem_str", lambda: pcbnew.KIID_PATH(KIID_U)["a"])
call("KIID_PATH.setitem", lambda: (lambda p: (p.__setitem__(0, pcbnew.KIID(KIID_V)), p.AsString())[1])(pcbnew.KIID_PATH(KIID_U)))
call("KIID_PATH.setitem_str", lambda: pcbnew.KIID_PATH(KIID_U).__setitem__(0, KIID_V))
call("KIID_PATH.setitem_oob", lambda: pcbnew.KIID_PATH(KIID_U).__setitem__(3, pcbnew.KIID(KIID_V)))
call("KIID_PATH.delitem", lambda: (lambda p: (p.__delitem__(0), p.AsString())[1])(pcbnew.KIID_PATH("/" + KIID_U + "/" + KIID_V)))
call("KIID_PATH.delitem_oob", lambda: pcbnew.KIID_PATH(KIID_U).__delitem__(3))
call("KIID_PATH.append", lambda: (lambda p: (p.append(pcbnew.KIID(KIID_U)), p.push_back(pcbnew.KIID(KIID_V)), p.AsString(), p.size())[2:])(pcbnew.KIID_PATH()))
call("KIID_PATH.append_str", lambda: pcbnew.KIID_PATH().append(KIID_U))
call("KIID_PATH.push_back_none", lambda: pcbnew.KIID_PATH().push_back(None))
call("KIID_PATH.pop", lambda: (lambda p: (p.pop().AsString(), p.AsString(), p.pop_back(), p.AsString()))(pcbnew.KIID_PATH("/" + KIID_U + "/" + KIID_V)))
call("KIID_PATH.pop_empty", lambda: pcbnew.KIID_PATH().pop())
call("KIID_PATH.pop_back_empty", lambda: pcbnew.KIID_PATH().pop_back())
call("KIID_PATH.clear", lambda: (lambda p: (p.clear(), p.AsString(), p.size())[1:])(pcbnew.KIID_PATH(KIID_U)))
call("KIID_PATH.resize", lambda: (lambda p: (p.resize(2), p.size(), [x.AsString() == KIID_NIL for x in p])[1:])(pcbnew.KIID_PATH()))
call("KIID_PATH.resize_value", lambda: (lambda p: (p.resize(2, pcbnew.KIID(KIID_U)), p.AsString(), p.resize(1), p.AsString())[1::2])(pcbnew.KIID_PATH()))
call("KIID_PATH.assign", lambda: (lambda p: (p.assign(2, pcbnew.KIID(KIID_U)), p.AsString())[1])(pcbnew.KIID_PATH()))
call("KIID_PATH.swap", lambda: (lambda a, b: (a.swap(b), a.AsString(), b.AsString())[1:])(pcbnew.KIID_PATH(KIID_U), pcbnew.KIID_PATH(KIID_V)))
call("KIID_PATH.insert", lambda: (lambda p: (p.insert(p.begin(), pcbnew.KIID(KIID_V)), p.AsString())[1])(pcbnew.KIID_PATH(KIID_U)))
call("KIID_PATH.insert_end", lambda: (lambda p: (p.insert(p.end(), pcbnew.KIID(KIID_V)), p.AsString())[1])(pcbnew.KIID_PATH(KIID_U)))
call("KIID_PATH.erase", lambda: (lambda p: (p.erase(p.begin()), p.AsString())[1])(pcbnew.KIID_PATH("/" + KIID_U + "/" + KIID_V)))
call("KIID_PATH.reserve", lambda: (lambda p: (p.capacity(), p.reserve(10), p.capacity())[0::2])(pcbnew.KIID_PATH()))
call("KIID_PATH.iterators", lambda: (lambda p: [type(p.begin()).__name__, p.begin().value().AsString(), p.rbegin().value().AsString(), type(p.iterator()).__name__, type(p.get_allocator()).__name__])(pcbnew.KIID_PATH("/" + KIID_U + "/" + KIID_V)))
call("KIID_PATH.iter_loop", lambda: [k.AsString() for k in pcbnew.KIID_PATH("/" + KIID_U + "/" + KIID_V)])
call("KIID_PATH.contains", lambda: [pcbnew.KIID(KIID_U) in pcbnew.KIID_PATH(KIID_U), pcbnew.KIID(KIID_V) in pcbnew.KIID_PATH(KIID_U), KIID_U in pcbnew.KIID_PATH(KIID_U)])
call("KIID_PATH.ends_with", lambda: [pcbnew.KIID_PATH(a).EndsWith(pcbnew.KIID_PATH(b)) for a, b in (("/" + KIID_U, "/" + KIID_U), ("/" + KIID_U + "/" + KIID_V, "/" + KIID_V), ("/" + KIID_U + "/" + KIID_V, "/" + KIID_U), ("/" + KIID_U, ""), ("", "/" + KIID_U), ("", ""), ("/" + KIID_U, "/" + KIID_V + "/" + KIID_U), ("/" + KIID_U + "/" + KIID_V + "/" + KIID_U, "/" + KIID_V + "/" + KIID_U))])
call("KIID_PATH.ends_with_str", lambda: pcbnew.KIID_PATH(KIID_U).EndsWith(KIID_U))
call("KIID_PATH.ends_with_none", lambda: pcbnew.KIID_PATH(KIID_U).EndsWith(None))
call("KIID_PATH.ends_with_noarg", lambda: pcbnew.KIID_PATH(KIID_U).EndsWith())
call("KIID_PATH.make_relative", lambda: [(lambda p, q: (p.MakeRelativeTo(q), p.AsString()))(pcbnew.KIID_PATH(a), pcbnew.KIID_PATH(b)) for a, b in (("/" + KIID_U + "/" + KIID_V, "/" + KIID_U), ("/" + KIID_U + "/" + KIID_V, "/" + KIID_V), ("/" + KIID_U, "/" + KIID_U + "/" + KIID_V), ("/" + KIID_U, ""), ("", ""), ("", "/" + KIID_U), ("/" + KIID_U, "/" + KIID_U), ("/" + KIID_U + "/" + KIID_V + "/" + KIID_U, "/" + KIID_U + "/" + KIID_V))])
call("KIID_PATH.make_relative_str", lambda: pcbnew.KIID_PATH(KIID_U).MakeRelativeTo(KIID_U))
call("KIID_PATH.make_relative_none", lambda: pcbnew.KIID_PATH(KIID_U).MakeRelativeTo(None))
call("KIID_PATH.make_relative_two", lambda: pcbnew.KIID_PATH(KIID_U).MakeRelativeTo(pcbnew.KIID_PATH(KIID_U), pcbnew.KIID_PATH(KIID_U)))
call("KIID_PATH.make_relative_self", lambda: (lambda p: (p.MakeRelativeTo(p), p.AsString()))(pcbnew.KIID_PATH("/" + KIID_U)))
call("KIID_PATH.eq", lambda: [pcbnew.KIID_PATH(KIID_U) == pcbnew.KIID_PATH(KIID_U), pcbnew.KIID_PATH(KIID_U) != pcbnew.KIID_PATH(KIID_U), pcbnew.KIID_PATH(KIID_U) == pcbnew.KIID_PATH(KIID_V), pcbnew.KIID_PATH(KIID_U) == pcbnew.KIID_PATH(KIID_U + "/" + KIID_U), pcbnew.KIID_PATH() == pcbnew.KIID_PATH(), pcbnew.KIID_PATH(KIID_U) == 1, pcbnew.KIID_PATH(KIID_U) == [pcbnew.KIID(KIID_U)], pcbnew.KIID_PATH(KIID_U) == None])
call("KIID_PATH.lt", lambda: [pcbnew.KIID_PATH(KIID_U) < pcbnew.KIID_PATH(KIID_V), pcbnew.KIID_PATH(KIID_V) < pcbnew.KIID_PATH(KIID_U), pcbnew.KIID_PATH(KIID_U) < pcbnew.KIID_PATH(KIID_U), pcbnew.KIID_PATH() < pcbnew.KIID_PATH(KIID_U), pcbnew.KIID_PATH(KIID_U) < pcbnew.KIID_PATH()])
call("KIID_PATH.lt_int", lambda: pcbnew.KIID_PATH(KIID_U) < 1)
call("KIID_PATH.hash", lambda: hash(pcbnew.KIID_PATH(KIID_U)))
call("KIID_PATH.mul", lambda: pcbnew.KIID_PATH(KIID_U) * 2)
call("KIID_PATH.add", lambda: pcbnew.KIID_PATH(KIID_U) + pcbnew.KIID_PATH(KIID_V))
call("KIID_PATH.str_form", lambda: [str(pcbnew.KIID_PATH(KIID_U))[:36], repr(pcbnew.KIID_PATH(KIID_U))[:36]])
call("KIID_PATH.isinstance", lambda: [isinstance(pcbnew.KIID_PATH(), pcbnew.KIID_VECT_LIST), type(pcbnew.KIID_PATH()).__name__, pcbnew.KIID_PATH().thisown])
call("KIID_PATH.has", lambda: [hasattr(pcbnew.KIID_PATH(), name) for name in ("AsString", "EndsWith", "MakeRelativeTo", "append", "assign", "back", "begin", "capacity", "clear", "empty", "end", "erase", "front", "get_allocator", "insert", "iterator", "pop", "pop_back", "push_back", "rbegin", "rend", "reserve", "resize", "size", "swap", "thisown", "foo", "sort", "reverse")])
call("KIID_PATH.value_copy", lambda: (lambda k: (lambda p: (p.append(k), k.Increment(), p.AsString(), k.AsString())[2:])(pcbnew.KIID_PATH()))(pcbnew.KIID(KIID_U)))
call("KIID_VECT_LIST.default_elements", lambda: seeded(5, lambda: [k.AsString() for k in pcbnew.KIID_VECT_LIST(2)]))
call("KIID_VECT_LIST.resize_default", lambda: seeded(5, lambda: (lambda v: (v.resize(2), [k.AsString() for k in v])[1])(pcbnew.KIID_VECT_LIST())))

lib_u = pcbnew.UTF8
LIB = pcbnew.LIB_ID

def lib_text(x):
    return x.c_str() if type(x).__name__ == "UTF8" else x

def lib_state(l):
    return [lib_text(l.GetLibNickname()), lib_text(l.GetLibItemName()), lib_text(l.GetSubLibraryName()), l.GetFullLibraryName(), l.GetUniStringLibId(), l.GetUniStringLibNickname(), l.GetUniStringLibItemName(), l.GetUniStringSubLibraryName(), l.IsValid(), l.IsLegacy(), l.empty()]


def lib_types(l):
    return [type(x).__name__ for x in (l.GetLibNickname(), l.GetLibItemName(), l.GetSubLibraryName(), l.GetFullLibraryName(), l.GetUniStringLibId(), l.GetUniStringLibNickname(), l.GetUniStringLibItemName(), l.GetUniStringSubLibraryName(), l.IsValid(), l.IsLegacy(), l.empty())]


call("LIB_ID.new", lambda: lib_state(LIB()))
call("LIB_ID.new_types", lambda: lib_types(LIB()))
call("LIB_ID.new_two", lambda: lib_state(LIB("lib", "item")))
call("LIB_ID.new_two_types", lambda: lib_types(LIB("lib", "item")))
call("LIB_ID.new_one", lambda: LIB("a"))
call("LIB_ID.new_three", lambda: LIB("a", "b", "c"))
call("LIB_ID.new_int", lambda: LIB(1, 2))
call("LIB_ID.new_none", lambda: LIB(None, None))
call("LIB_ID.new_colon", lambda: lib_state(LIB("a:b", "c:d")))
call("LIB_ID.new_empty_lib", lambda: lib_state(LIB("", "item")))
call("LIB_ID.new_empty_item", lambda: lib_state(LIB("lib", "")))
call("LIB_ID.new_utf8", lambda: lib_state(LIB("é", "ü")))
call("LIB_ID.new_wx", lambda: LIB(pcbnew.wxString(), pcbnew.wxString()).empty())
call("LIB_ID.parse", lambda: [(lambda l: (l.Parse(lib_u(text)), lib_state(l)))(LIB()) for text in ("lib:item", "item", ":item", "lib:", "", ":", "a:b:c", "lib:it em", "lib:it\tem", "lib:it\\em", "lib:it<em", "lib:it>em", 'lib:it"em', "lib:it\nem", "lib:it\rem", "é:ü")])
call("LIB_ID.parse_fix", lambda: [(lambda l: (l.Parse(lib_u(text), True), lib_state(l)))(LIB()) for text in ("lib:item", "lib:it em", "lib:it\tem", "lib:it\\em", "lib:it<em", 'lib:it"em', "a:b:c", "lib:é\nx", "lib:it:em")])
call("LIB_ID.parse_fix_false", lambda: LIB().Parse("lib:it\tem", False))
call("LIB_ID.parse_int", lambda: LIB().Parse(1))
call("LIB_ID.parse_none", lambda: LIB().Parse(None))
call("LIB_ID.parse_noarg", lambda: LIB().Parse())
call("LIB_ID.parse_two", lambda: LIB().Parse(lib_u("a"), True, 1))
call("LIB_ID.parse_fix_int", lambda: LIB().Parse(lib_u("a"), 1))
call("LIB_ID.parse_fix_str", lambda: LIB().Parse(lib_u("a"), "x"))
call("LIB_ID.parse_clears", lambda: (lambda l: (l.SetSubLibraryName(lib_u("sub")), l.Parse(lib_u("x:y")), lib_state(l))[2])(LIB("a", "b")))
call("LIB_ID.parse_error_state", lambda: (lambda l: (l.Parse("lib:it\tem"), lib_state(l))[1])(LIB("a", "b")))
call("LIB_ID.set_lib", lambda: [(lambda l: (l.SetLibNickname(lib_u(text)), lib_state(l)))(LIB("a", "b")) for text in ("x", "", "x:y", ":", "é", "x y")])
call("LIB_ID.set_item", lambda: [(lambda l: (l.SetLibItemName(lib_u(text)), lib_state(l)))(LIB("a", "b")) for text in ("x", "", "x:y", "it\tem")])
call("LIB_ID.set_sub", lambda: [(lambda l: (l.SetSubLibraryName(lib_u(text)), lib_state(l)))(LIB("a", "b")) for text in ("sub", "", "é")])
call("LIB_ID.set_ret", lambda: [LIB().SetSubLibraryName(lib_u("a")), LIB().SetLibNickname(lib_u("a")), LIB().SetLibItemName(lib_u("a"))])
call("LIB_ID.set_int", lambda: LIB().SetLibNickname(1))
call("LIB_ID.set_none", lambda: LIB().SetLibNickname(None))
call("LIB_ID.set_noarg", lambda: LIB().SetLibNickname())
call("LIB_ID.full_lib", lambda: (lambda l: (l.SetSubLibraryName(lib_u("sub")), l.GetFullLibraryName(), l.IsValid(), l.empty())[1:])(LIB("lib", "item")))
call("LIB_ID.full_lib_nolib", lambda: (lambda l: (l.SetSubLibraryName(lib_u("sub")), l.GetFullLibraryName())[1])(LIB()))
call("LIB_ID.clear", lambda: (lambda l: (l.SetSubLibraryName(lib_u("s")), l.clear(), lib_state(l))[2])(LIB("a", "b")))
call("LIB_ID.clear_ret", lambda: LIB("a", "b").clear())
call("LIB_ID.clear_arg", lambda: LIB("a", "b").clear(1))
call("LIB_ID.empty_cases", lambda: [LIB().empty(), LIB("a", "").empty(), LIB("", "b").empty(), LIB("a", "b").empty()])
call("LIB_ID.valid_cases", lambda: [(LIB(a, b).IsValid(), LIB(a, b).IsLegacy()) for a, b in (("", ""), ("a", ""), ("", "b"), ("a", "b"))])
call("LIB_ID.sub_only_empty", lambda: (lambda l: (l.SetSubLibraryName(lib_u("s")), l.empty())[1])(LIB()))
call("LIB_ID.format_static", lambda: [lib_text(LIB.Format(lib_u(a), lib_u(b))) for a, b in (("lib", "item"), ("", "item"), ("lib", ""), ("", ""), ("é", "ü"))])
call("LIB_ID.format_static_inst", lambda: LIB("x", "y").Format(lib_u("a"), lib_u("b")))
call("LIB_ID.format_static_one", lambda: LIB.Format(lib_u("a")))
call("LIB_ID.format_static_int", lambda: LIB.Format(1, 2))
call("LIB_ID.format_none", lambda: LIB.Format(None, "a"))
call("LIB_ID.compare", lambda: [(LIB(a, b).compare(LIB(c, d))) for (a, b), (c, d) in (((("a", "b"), ("a", "b"))), (("a", "b"), ("a", "c")), (("a", "c"), ("a", "b")), (("a", "b"), ("b", "a")), (("b", "a"), ("a", "b")), (("", ""), ("a", "")), (("a", "ab"), ("a", "b")), (("é", "a"), ("e", "a")))])
call("LIB_ID.compare_self", lambda: (lambda l: l.compare(l))(LIB("a", "b")))
call("LIB_ID.compare_str", lambda: LIB().compare("a"))
call("LIB_ID.compare_none", lambda: LIB().compare(None))
call("LIB_ID.compare_noarg", lambda: LIB().compare())
call("LIB_ID.compare_sub", lambda: (lambda a, b: (a.SetSubLibraryName("x"), a.compare(b))[1])(LIB("a", "b"), LIB("a", "b")))
call("LIB_ID.eq", lambda: [LIB("a", "b") == LIB("a", "b"), LIB("a", "b") != LIB("a", "b"), LIB("a", "b") == LIB("a", "c"), LIB("a", "b") < LIB("a", "c"), LIB("a", "b") > LIB("a", "c"), LIB("a", "b") == 1, LIB("a", "b") == None])
call("LIB_ID.eq_ops", lambda: [hasattr(LIB, n) for n in ("__eq__", "__ne__", "__lt__", "__gt__", "__le__", "__ge__", "__hash__", "__len__", "__str__", "__repr__")])
call("LIB_ID.hash", lambda: hash(LIB("a", "b")))
call("LIB_ID.lt_ge", lambda: LIB("a", "b") <= LIB("a", "b"))
call("LIB_ID.lt_str", lambda: LIB("a", "b") < "a")
call("LIB_ID.illegal", lambda: [LIB.HasIllegalChars(lib_u(text)) for text in ("abc", "", "a b", "a:b", "a\tb", "a\nb", "a\rb", "a\\b", "a<b", "a>b", 'a"b', "é:", "éé\t", "x" * 5 + ":")])
call("LIB_ID.illegal_inst", lambda: LIB("a", "b").HasIllegalChars(lib_u("a:b")))
call("LIB_ID.illegal_int", lambda: LIB.HasIllegalChars(1))
call("LIB_ID.illegal_none", lambda: LIB.HasIllegalChars(None))
call("LIB_ID.illegal_noarg", lambda: LIB.HasIllegalChars())
call("LIB_ID.fix", lambda: [lib_text(LIB.FixIllegalChars(lib_u(text), False)) for text in ("abc", "", "a b", "a:b", "a\tb", "a\nb", "a\rb", "a\\b", "a<b", "a>b", 'a"b', "é:ü", "😀:\t")])
call("LIB_ID.fix_lib", lambda: [lib_text(LIB.FixIllegalChars(lib_u(text), True)) for text in ("abc", "", "a b", "a:b", "a\tb", "a\nb", "a\x01b", "a\\b", "a<b", "a>b", 'a"b', "é:ü", "😀:\t", "a\x1fb", "a\x7fb")])
call("LIB_ID.fix_one", lambda: LIB.FixIllegalChars(lib_u("a")))
call("LIB_ID.fix_int", lambda: LIB.FixIllegalChars(1, False))
call("LIB_ID.fix_bool_int", lambda: LIB.FixIllegalChars(lib_u("a:"), 0))
call("LIB_ID.fix_bool_str", lambda: LIB.FixIllegalChars(lib_u("a:"), "x"))
call("LIB_ID.fix_inst", lambda: LIB("a", "b").FixIllegalChars(lib_u("a:b"), False))
call("LIB_ID.fix_type", lambda: type(LIB.FixIllegalChars(lib_u("a"), False)).__name__)
call("LIB_ID.find_illegal", lambda: [LIB.FindIllegalLibraryNameChar(lib_u(text)) for text in ("abc", "", "a b", "a:b", "a\tb", "a\\b", "a<b", "é", "a\x01", "😀\\", "\x7f")])
call("LIB_ID.find_illegal_int", lambda: LIB.FindIllegalLibraryNameChar(1))
call("LIB_ID.find_illegal_none", lambda: LIB.FindIllegalLibraryNameChar(None))
call("LIB_ID.find_illegal_inst", lambda: LIB("a", "b").FindIllegalLibraryNameChar(lib_u("a:b")))
call("LIB_ID.find_illegal_type", lambda: type(LIB.FindIllegalLibraryNameChar(lib_u("a:"))).__name__)
call("LIB_ID.has_type", lambda: type(LIB.HasIllegalChars(lib_u("a:"))).__name__)
call("LIB_ID.parse_type", lambda: type(LIB().Parse(lib_u("a"))).__name__)
call("LIB_ID.str_repr", lambda: [str(LIB("a", "b"))[:30], repr(LIB("a", "b"))[:30]])
call("LIB_ID.thisown", lambda: LIB().thisown)
call("LIB_ID.setattr", lambda: setattr(LIB(), "foo", 1))
call("LIB_ID.dir", lambda: [hasattr(LIB, n) for n in ("FindIllegalLibraryNameChar", "FixIllegalChars", "Format", "GetFullLibraryName", "GetLibItemName", "GetLibNickname", "GetSubLibraryName", "GetUniStringLibId", "GetUniStringLibItemName", "GetUniStringLibNickname", "GetUniStringSubLibraryName", "HasIllegalChars", "IsLegacy", "IsValid", "Parse", "SetLibItemName", "SetLibNickname", "SetSubLibraryName", "clear", "compare", "empty", "thisown", "foo", "Hash")])
call("LIB_ID.parse_long", lambda: (lambda l: (l.Parse(lib_u("lib:" + "x" * 300)), len(l.GetLibItemName())))(LIB()))
call("LIB_ID.parse_ret", lambda: [LIB().Parse(lib_u(text)) for text in ("lib:item", "ab:cd:ef", ":a", "lib:it em", "lib:\tb", "lib:ab\tb", "é:\t", "a:é\t")])
call("LIB_ID.parse_ret_fix", lambda: [LIB().Parse(lib_u(text), True) for text in ("lib:item", "lib:ab\tb", "é:\t")])
call("LIB_ID.parse_empty_lib_state", lambda: (lambda l: (l.Parse(lib_u(":item")), lib_state(l)))(LIB()))

MISC_S = pcbnew.EDA_IU_SCALE
MISC_A = pcbnew.EDA_ANGLE
MISC_C = pcbnew.COLOR4D

call("MISC.scale_attrs", lambda: [[getattr(s, n) for n in ("IU_PER_MM", "IU_PER_MILS", "IU_PER_PS", "IU_PER_PS_PER_MM", "MM_PER_IU")] for s in (pcbnew.pcbIUScale, pcbnew.schIUScale, pcbnew.gerbIUScale, pcbnew.drawSheetIUScale, pcbnew.unityScale)])
call("MISC.scale_types", lambda: [type(getattr(pcbnew.pcbIUScale, n)).__name__ for n in ("IU_PER_MM", "IU_PER_MILS", "IU_PER_PS", "IU_PER_PS_PER_MM", "MM_PER_IU")])
call("MISC.scale_new", lambda: [[getattr(MISC_S(v), n) for n in ("IU_PER_MM", "IU_PER_MILS", "IU_PER_PS", "IU_PER_PS_PER_MM", "MM_PER_IU")] for v in (1, 1000.0, 1e6, 0.5, 3)])
call("MISC.scale_new_zero", lambda: MISC_S(0).MM_PER_IU)
call("MISC.scale_new_str", lambda: MISC_S("a"))
call("MISC.scale_new_none", lambda: MISC_S(None))
call("MISC.scale_new_noarg", lambda: MISC_S())
call("MISC.scale_new_two", lambda: MISC_S(1, 2))
call("MISC.scale_set", lambda: (lambda s: (setattr(s, "IU_PER_MM", 5.0), s.IU_PER_MM, s.mmToIU(1.0))[1:])(MISC_S(1e6)))
call("MISC.scale_set_int", lambda: (lambda s: (setattr(s, "IU_PER_MM", 5), s.IU_PER_MM)[1])(MISC_S(1e6)))
call("MISC.scale_set_str", lambda: setattr(MISC_S(1e6), "IU_PER_MM", "a"))
call("MISC.scale_set_ps", lambda: (lambda s: (setattr(s, "IU_PER_PS", 5.5), s.IU_PER_PS)[1])(MISC_S(1e6)))
call("MISC.scale_set_mils", lambda: (lambda s: (setattr(s, "IU_PER_MILS", 5.5), s.IU_PER_MILS, s.MilsToIU(2.0), s.IUToMils(100))[1:])(MISC_S(1e6)))
call("MISC.scale_set_mm_per_iu", lambda: (lambda s: (setattr(s, "MM_PER_IU", 5.5), s.MM_PER_IU, s.IUTomm(10))[1:])(MISC_S(1e6)))
call("MISC.scale_class_has", lambda: [hasattr(MISC_S, n) for n in ("IU_PER_MM", "IU_PER_MILS", "IU_PER_PS", "IU_PER_PS_PER_MM", "MM_PER_IU", "IUTomm", "mmToIU", "MilsToIU", "IUToMils", "thisown", "foo")])
call("MISC.scale_eq", lambda: [MISC_S(1e6) == MISC_S(1e6), pcbnew.pcbIUScale == pcbnew.pcbIUScale])
call("MISC.scale_hash", lambda: isinstance(hash(MISC_S(1e6)), int))
call("MISC.scale_funcs", lambda: [(s.IUTomm(1500000), s.mmToIU(1.5), s.mmToIU(-1.5), s.MilsToIU(3), s.IUToMils(2540000)) for s in (pcbnew.pcbIUScale, pcbnew.schIUScale)])
call("MISC.scale_func_int", lambda: pcbnew.pcbIUScale.mmToIU(2))
call("MISC.scale_func_str", lambda: pcbnew.pcbIUScale.mmToIU("a"))
call("MISC.scale_func_big", lambda: pcbnew.pcbIUScale.mmToIU(1e12))
call("MISC.angle_has", lambda: [hasattr(MISC_A, n) for n in ("Arccos", "Arcsin", "Arctan", "Arctan2")])
call("MISC.angle_acos", lambda: [MISC_A.Arccos(v).AsDegrees() for v in (0.0, 1.0, -1.0, 0.5, 0.25)])
call("MISC.angle_asin", lambda: [MISC_A.Arcsin(v).AsDegrees() for v in (0.0, 1.0, -1.0, 0.5, 0.25)])
call("MISC.angle_atan", lambda: [MISC_A.Arctan(v).AsDegrees() for v in (0.0, 1.0, -1.0, 0.5, 100.0)])
call("MISC.angle_atan2", lambda: [MISC_A.Arctan2(y, x).AsDegrees() for y, x in ((0, 1), (1, 0), (0, -1), (-1, 0), (1, 1), (-1, -1), (0, 0), (2.5, 1.5), (1, -1), (-1, 1))])
call("MISC.angle_acos_range", lambda: [MISC_A.Arccos(v).AsDegrees() for v in (2.0, -2.0)])
call("MISC.angle_acos_nan", lambda: MISC_A.Arccos(float("nan")).AsDegrees())
call("MISC.angle_asin_range", lambda: MISC_A.Arcsin(2.0).AsDegrees())
call("MISC.angle_atan2_int", lambda: MISC_A.Arctan2(1, 1).AsDegrees())
call("MISC.angle_acos_str", lambda: MISC_A.Arccos("a"))
call("MISC.angle_acos_none", lambda: MISC_A.Arccos(None))
call("MISC.angle_acos_noarg", lambda: MISC_A.Arccos())
call("MISC.angle_atan2_one", lambda: MISC_A.Arctan2(1))
call("MISC.angle_atan2_inf", lambda: [MISC_A.Arctan2(float("inf"), 1).AsDegrees(), MISC_A.Arctan(float("inf")).AsDegrees()])
call("MISC.angle_acos_inst", lambda: MISC_A(10.0).Arccos(0.5).AsDegrees())
call("MISC.angle_type", lambda: [type(MISC_A.Arccos(0.5)).__name__, type(MISC_A.Arctan2(1, 1)).__name__])
call("MISC.angle_acos_exact", lambda: [repr(MISC_A.Arccos(v).AsRadians()) for v in (0.3, 0.7)])
call("MISC.angle_asin_exact", lambda: [repr(MISC_A.Arcsin(v).AsRadians()) for v in (0.3, 0.7)])
call("MISC.angle_atan_exact", lambda: [repr(MISC_A.Arctan(v).AsRadians()) for v in (0.3, 7.7)])
call("MISC.angle_atan2_exact", lambda: [repr(MISC_A.Arctan2(a, b).AsRadians()) for a, b in ((0.3, 0.7), (-2.1, 3.3))])
call("MISC.angle_acos_value", lambda: [repr(MISC_A.Arccos(v).AsDegrees()) for v in (0.3, 0.7, -0.9)])
call("MISC.c4_has", lambda: [hasattr(MISC_C, n) for n in ("r", "g", "b", "a", "m_text")])
call("MISC.c4_class_has", lambda: [hasattr(MISC_C, n) for n in ("r", "g", "b", "a", "m_text", "WHITE", "BLACK", "UNSPECIFIED", "CLEAR")])
call("MISC.c4_inst_has", lambda: [hasattr(MISC_C(0.1, 0.2, 0.3, 0.4), n) for n in ("r", "g", "b", "a", "m_text")])
call("MISC.c4_attrs", lambda: [getattr(MISC_C(0.1, 0.2, 0.3, 0.4), n) for n in ("r", "g", "b", "a")])
call("MISC.c4_text", lambda: type(MISC_C().m_text).__name__)
call("MISC.c4_text_set", lambda: (lambda c: (setattr(c, "m_text", "x"), c.m_text)[1])(MISC_C()))
call("MISC.c4_set_r", lambda: (lambda c: (setattr(c, "r", 0.5), c.r, c.g)[1:])(MISC_C()))
call("MISC.c4_set_r_int", lambda: (lambda c: (setattr(c, "r", 1), c.r)[1])(MISC_C()))
call("MISC.c4_set_r_str", lambda: setattr(MISC_C(), "r", "a"))
call("MISC.c4_set_r_none", lambda: setattr(MISC_C(), "r", None))
call("MISC.c4_set_r_big", lambda: (lambda c: (setattr(c, "r", 5.0), c.r)[1])(MISC_C()))
call("MISC.c4_set_a", lambda: (lambda c: (setattr(c, "a", 0.25), c.a, c.ToCSSString())[1:])(MISC_C(0.1, 0.2, 0.3, 1.0)))
call("MISC.c4_new_set", lambda: (lambda c: (setattr(c, "g", 0.75), c.g, c.ToHexString())[1:])(MISC_C(0.1, 0.2, 0.3, 1.0)))
call("MISC.c4_unspecified_attrs", lambda: [MISC_C.UNSPECIFIED.r, MISC_C.WHITE.r, MISC_C.BLACK.a, MISC_C.CLEAR.g])
call("MISC.c4_class_r", lambda: type(MISC_C.r).__name__)

call("MISC.scale_iutomm_float", lambda: pcbnew.pcbIUScale.IUTomm(1.5))
call("MISC.scale_iutomm_str", lambda: pcbnew.pcbIUScale.IUTomm("a"))
call("MISC.scale_iutomm_big", lambda: pcbnew.pcbIUScale.IUTomm(2**40))
call("MISC.scale_iutomm_bool", lambda: pcbnew.pcbIUScale.IUTomm(True))
call("MISC.scale_iutomm_values", lambda: [pcbnew.pcbIUScale.IUTomm(v) for v in (0, 1, -1, 1500000, 2**31 - 1, -2**31)])
call("MISC.scale_mils_float", lambda: pcbnew.pcbIUScale.MilsToIU(1.5))
call("MISC.scale_mils_values", lambda: [pcbnew.pcbIUScale.MilsToIU(v) for v in (0, 1, -1, 3, 100, 2**31 - 1, -2**31)])
call("MISC.scale_mils_big", lambda: pcbnew.pcbIUScale.MilsToIU(2**31))
call("MISC.scale_iutomils_float", lambda: pcbnew.pcbIUScale.IUToMils(1.5))
call("MISC.scale_iutomils_values", lambda: [pcbnew.pcbIUScale.IUToMils(v) for v in (0, 1, 12700, 12701, -12700, -12701, 2**31 - 1)])
call("MISC.scale_mm_values", lambda: [pcbnew.pcbIUScale.mmToIU(v) for v in (0, 1, -1, 0.0000004, 0.0000005, -0.0000005, 1.234567, 2147.483647, 2148.0, -2148.0, float("nan"), float("inf"))])
call("MISC.scale_mm_bool", lambda: pcbnew.pcbIUScale.mmToIU(True))
call("MISC.scale_new_bool", lambda: pcbnew.EDA_IU_SCALE(True).IU_PER_MM)
call("MISC.scale_new_neg", lambda: [pcbnew.EDA_IU_SCALE(-2).IU_PER_MM, pcbnew.EDA_IU_SCALE(-2).MM_PER_IU, pcbnew.EDA_IU_SCALE(-2).IU_PER_MILS])
call("MISC.scale_new_nan", lambda: pcbnew.EDA_IU_SCALE(float("nan")).MM_PER_IU)
call("MISC.scale_new_inf", lambda: pcbnew.EDA_IU_SCALE(float("inf")).MM_PER_IU)
call("MISC.scale_new_tiny", lambda: [pcbnew.EDA_IU_SCALE(5e-324).MM_PER_IU, pcbnew.EDA_IU_SCALE(1e-320).MM_PER_IU])
call("MISC.scale_attr_new", lambda: setattr(pcbnew.pcbIUScale, "foo", 1))
call("MISC.angle_arc_bool", lambda: [pcbnew.EDA_ANGLE.Arccos(True).AsDegrees(), pcbnew.EDA_ANGLE.Arctan2(True, False).AsDegrees()])
call("MISC.angle_arc_tiny", lambda: [pcbnew.EDA_ANGLE.Arctan2(1e-320, 1).AsDegrees(), pcbnew.EDA_ANGLE.Arctan2(-0.0, -1).AsDegrees(), pcbnew.EDA_ANGLE.Arctan2(0.0, -1).AsDegrees()])
call("MISC.angle_arc_bound", lambda: [pcbnew.EDA_ANGLE.Arccos(1.0000000000000002).AsDegrees(), pcbnew.EDA_ANGLE.Arcsin(-1.0000000000000002).AsDegrees()])
call("MISC.angle_arc_methods", lambda: (lambda a: [a.AsDegrees(), a.Normalize().AsDegrees(), a.AsTenthsOfADegree()])(pcbnew.EDA_ANGLE.Arctan2(-1, -1)))
call("MISC.angle_arctan2_none", lambda: pcbnew.EDA_ANGLE.Arctan2(None, 1))
call("MISC.angle_arctan2_str", lambda: pcbnew.EDA_ANGLE.Arctan2(1, "a"))
call("MISC.angle_arctan_str", lambda: pcbnew.EDA_ANGLE.Arctan("a"))
call("MISC.angle_arcsin_str", lambda: pcbnew.EDA_ANGLE.Arcsin("a"))
call("MISC.c4_set_bool", lambda: (lambda c: (setattr(c, "b", True), c.b)[1])(pcbnew.COLOR4D()))
call("MISC.c4_set_values", lambda: (lambda c: (setattr(c, "r", 0.25), setattr(c, "g", 2), setattr(c, "b", -1), setattr(c, "a", 0.5), c.ToHexString(), c.ToCSSString(), [c.r, c.g, c.b, c.a])[4:])(pcbnew.COLOR4D()))
call("MISC.c4_set_nan", lambda: (lambda c: (setattr(c, "r", float("nan")), c.r == c.r)[1])(pcbnew.COLOR4D()))
call("MISC.c4_alias", lambda: (lambda a: (lambda b: (setattr(b, "r", 0.9), a.r, b.r)[1:])(pcbnew.COLOR4D(a)))(pcbnew.COLOR4D(0.1, 0.2, 0.3, 0.4)))
call("MISC.c4_text_copy", lambda: type(pcbnew.COLOR4D(pcbnew.COLOR4D("zzz")).m_text).__name__)
call("MISC.c4_hex_ctor", lambda: (lambda c: [c.r, c.g, c.b, c.a, type(c.m_text).__name__])(pcbnew.COLOR4D("#FF8000")))
call("MISC.c4_text_ctor", lambda: type(pcbnew.COLOR4D("notacolor").m_text).__name__)

BOXB = pcbnew.BOX2I
BOXV = pcbnew.VECTOR2I


def box_make(a, b, c, d):
    return BOXB(BOXV(a, b), BOXV(c, d))


def box_state(b):
    return [b.GetX(), b.GetY(), b.GetWidth(), b.GetHeight(), b.IsValid()]


call("BOX2I_NEW.max", lambda: (lambda b: (b.SetMaximum(), box_state(b), b.GetSize().x, b.GetEnd().x, b.GetCenter().x, b.GetArea())[1:])(BOXB()))
call("BOX2I_NEW.max_ret", lambda: BOXB().SetMaximum())
call("BOX2I_NEW.max_arg", lambda: BOXB().SetMaximum(1))
call("BOX2I_NEW.max_then_merge", lambda: (lambda b: (b.SetMaximum(), b.Merge(BOXV(1, 1)), box_state(b))[2])(BOXB()))
call("BOX2I_NEW.diag", lambda: [box_make(0, 0, 3, 4).Diagonal(), box_make(0, 0, 1, 1).Diagonal(), box_make(0, 0, 0, 0).Diagonal(), box_make(0, 0, -3, -4).Diagonal(), box_make(0, 0, 100000, 100001).Diagonal(), box_make(0, 0, 2147483647, 2147483647).Diagonal()])
call("BOX2I_NEW.diag_type", lambda: type(box_make(0, 0, 3, 4).Diagonal()).__name__)
call("BOX2I_NEW.sqdiag", lambda: [box_make(0, 0, 3, 4).SquaredDiagonal(), box_make(0, 0, -3, 4).SquaredDiagonal(), box_make(0, 0, 2147483647, 2147483647).SquaredDiagonal()])
call("BOX2I_NEW.sqdiag_type", lambda: type(box_make(0, 0, 3, 4).SquaredDiagonal()).__name__)
call("BOX2I_NEW.sqdist_pt", lambda: [box_make(0, 0, 10, 10).SquaredDistance(BOXV(x, y)) for x, y in ((5, 5), (-3, 5), (13, 5), (5, -4), (5, 14), (-3, -4), (13, 14), (0, 0), (10, 10), (11, 10))])
call("BOX2I_NEW.sqdist_pt_neg", lambda: [box_make(0, 0, -10, -10).SquaredDistance(BOXV(x, y)) for x, y in ((5, 5), (-5, -5), (-13, 5))])
call("BOX2I_NEW.sqdist_box", lambda: [box_make(0, 0, 10, 10).SquaredDistance(box_make(*r)) for r in ((5, 5, 2, 2), (20, 0, 5, 5), (-20, 0, 5, 5), (0, 20, 5, 5), (0, -20, 5, 5), (-20, -20, 5, 5), (20, 20, 5, 5), (10, 0, 5, 5), (-5, 0, 5, 5), (0, 0, 10, 10))])
call("BOX2I_NEW.dist_pt", lambda: [box_make(0, 0, 10, 10).Distance(BOXV(x, y)) for x, y in ((5, 5), (-3, 5), (13, 14), (-3, -4), (20, 20), (100, 200))])
call("BOX2I_NEW.dist_pt_type", lambda: type(box_make(0, 0, 10, 10).Distance(BOXV(13, 14))).__name__)
call("BOX2I_NEW.dist_box", lambda: [box_make(0, 0, 10, 10).Distance(box_make(*r)) for r in ((5, 5, 2, 2), (20, 0, 5, 5), (-20, -20, 5, 5), (30, 40, 5, 5))])
call("BOX2I_NEW.dist_str", lambda: box_make(0, 0, 1, 1).Distance("a"))
call("BOX2I_NEW.dist_none", lambda: box_make(0, 0, 1, 1).Distance(None))
call("BOX2I_NEW.dist_noarg", lambda: box_make(0, 0, 1, 1).Distance())
call("BOX2I_NEW.dist_wxpoint", lambda: box_make(0, 0, 1, 1).Distance(pcbnew.wxPoint(3, 4)))
call("BOX2I_NEW.dist_tuple", lambda: box_make(0, 0, 1, 1).Distance((3, 4)))
call("BOX2I_NEW.sqdist_wxpoint", lambda: box_make(0, 0, 1, 1).SquaredDistance(pcbnew.wxPoint(3, 4)))
call("BOX2I_NEW.sqdist_two", lambda: box_make(0, 0, 1, 1).SquaredDistance(BOXV(1, 1), BOXV(2, 2)))
call("BOX2I_NEW.nearest", lambda: [(lambda p: (p.x, p.y))(box_make(0, 0, 10, 10).NearestPoint(BOXV(x, y))) for x, y in ((5, 5), (-3, 5), (13, 5), (5, -4), (5, 14), (-3, -4), (13, 14))])
call("BOX2I_NEW.nearest_neg", lambda: [(lambda p: (p.x, p.y))(box_make(0, 0, -10, -10).NearestPoint(BOXV(x, y))) for x, y in ((5, 5), (-5, -5), (-13, -14))])
call("BOX2I_NEW.nearest_type", lambda: type(box_make(0, 0, 10, 10).NearestPoint(BOXV(1, 1))).__name__)
call("BOX2I_NEW.nearest_invalid", lambda: (lambda p: (p.x, p.y))(BOXB().NearestPoint(BOXV(5, 5))))
call("BOX2I_NEW.nearest_str", lambda: box_make(0, 0, 1, 1).NearestPoint("a"))
call("BOX2I_NEW.nearest_wxpoint", lambda: box_make(0, 0, 1, 1).NearestPoint(pcbnew.wxPoint(3, 4)))
call("BOX2I_NEW.farthest", lambda: [(lambda p: (p.x, p.y))(box_make(0, 0, 10, 10).FarthestPointTo(BOXV(x, y))) for x, y in ((5, 5), (-3, 5), (13, 5), (5, -4), (5, 14), (-3, -4), (13, 14), (4, 4), (6, 6))])
call("BOX2I_NEW.farthest_neg", lambda: [(lambda p: (p.x, p.y))(box_make(0, 0, -10, -10).FarthestPointTo(BOXV(x, y))) for x, y in ((5, 5), (-5, -5), (-13, -14))])
call("BOX2I_NEW.farthest_odd", lambda: [(lambda p: (p.x, p.y))(box_make(1, 1, 9, 9).FarthestPointTo(BOXV(x, y))) for x, y in ((5, 5), (6, 6), (5, 6))])
call("BOX2I_NEW.intersects_circle", lambda: [box_make(0, 0, 10, 10).IntersectsCircle(BOXV(x, y), r) for x, y, r in ((5, 5, 1), (15, 5, 5), (15, 5, 4), (-3, -4, 5), (-3, -4, 4), (13, 14, 5), (13, 14, 6), (5, 5, 0), (20, 20, 0), (5, 5, -1), (15, 5, -5))])
call("BOX2I_NEW.intersects_circle_invalid", lambda: BOXB().IntersectsCircle(BOXV(0, 0), 5))
call("BOX2I_NEW.intersects_circle_neg_box", lambda: box_make(10, 10, -10, -10).IntersectsCircle(BOXV(15, 5), 5))
call("BOX2I_NEW.intersects_circle_float", lambda: box_make(0, 0, 10, 10).IntersectsCircle(BOXV(1, 1), 1.5))
call("BOX2I_NEW.intersects_circle_str", lambda: box_make(0, 0, 10, 10).IntersectsCircle(BOXV(1, 1), "a"))
call("BOX2I_NEW.intersects_circle_big", lambda: box_make(0, 0, 10, 10).IntersectsCircle(BOXV(1, 1), 2**31))
call("BOX2I_NEW.intersects_circle_pt", lambda: box_make(0, 0, 10, 10).IntersectsCircle((1, 1), 1))
call("BOX2I_NEW.intersects_edge", lambda: [box_make(0, 0, 10, 10).IntersectsCircleEdge(BOXV(x, y), r, w) for x, y, r, w in ((5, 5, 3, 1), (5, 5, 10, 1), (5, 5, 5, 2), (5, 5, 8, 2), (5, 5, 20, 1), (5, 5, 1, 0), (5, 5, 1, 1), (5, 5, 6, 0), (15, 5, 5, 2), (15, 5, 5, 1), (15, 5, 3, 1), (5, 5, 4, 3), (5, 5, 7, 3), (0, 0, 5, 2), (5, 5, 3, -1), (5, 5, 3, 3), (5, 5, 3, 5), (5, 5, 3, 7))])
call("BOX2I_NEW.intersects_edge_invalid", lambda: BOXB().IntersectsCircleEdge(BOXV(0, 0), 5, 1))
call("BOX2I_NEW.intersects_edge_neg_box", lambda: box_make(10, 10, -10, -10).IntersectsCircleEdge(BOXV(5, 5), 5, 1))
call("BOX2I_NEW.intersects_edge_two", lambda: box_make(0, 0, 10, 10).IntersectsCircleEdge(BOXV(5, 5), 5))
call("BOX2I_NEW.intersects_edge_float", lambda: box_make(0, 0, 10, 10).IntersectsCircleEdge(BOXV(5, 5), 5, 1.5))
call("BOX2I_NEW.with_offset", lambda: [box_state(box_make(1, 2, 3, 4).GetWithOffset(BOXV(x, y))) for x, y in ((0, 0), (10, 20), (-5, -6))])
call("BOX2I_NEW.with_offset_alias", lambda: (lambda b: (lambda c: (c.SetX(99), box_state(b), box_state(c))[1:])(b.GetWithOffset(BOXV(1, 1))))(box_make(1, 2, 3, 4)))
call("BOX2I_NEW.with_offset_invalid", lambda: box_state(BOXB().GetWithOffset(BOXV(1, 1))))
call("BOX2I_NEW.with_offset_type", lambda: type(box_make(1, 2, 3, 4).GetWithOffset(BOXV(1, 1))).__name__)
call("BOX2I_NEW.with_offset_str", lambda: box_make(1, 2, 3, 4).GetWithOffset("a"))
call("BOX2I_NEW.with_offset_two", lambda: box_make(1, 2, 3, 4).GetWithOffset(1, 2))
call("BOX2I_NEW.with_offset_wxpoint", lambda: box_state(box_make(1, 2, 3, 4).GetWithOffset(pcbnew.wxPoint(1, 2))))
call("BOX2I_NEW.intersect", lambda: [box_state(box_make(*a).Intersect(box_make(*b))) for a, b in (((0, 0, 10, 10), (5, 5, 10, 10)), ((0, 0, 10, 10), (10, 0, 5, 5)), ((0, 0, 10, 10), (20, 20, 5, 5)), ((0, 0, 10, 10), (2, 2, 3, 3)), ((0, 0, 10, 10), (-5, -5, 7, 7)), ((10, 10, -10, -10), (5, 5, 10, 10)), ((0, 0, 10, 10), (5, 5, -10, -10)), ((0, 0, 0, 0), (0, 0, 10, 10)), ((0, 0, 10, 10), (0, 0, 10, 10)))])
call("BOX2I_NEW.intersect_invalid", lambda: [box_state(BOXB().Intersect(box_make(0, 0, 10, 10))), box_state(box_make(0, 0, 10, 10).Intersect(BOXB())), box_state(BOXB().Intersect(BOXB()))])
call("BOX2I_NEW.intersect_alias", lambda: (lambda a: (a.Intersect(box_make(5, 5, 10, 10)), box_state(a))[1])(box_make(0, 0, 10, 10)))
call("BOX2I_NEW.intersect_str", lambda: box_make(0, 0, 1, 1).Intersect("a"))
call("BOX2I_NEW.intersect_none", lambda: box_make(0, 0, 1, 1).Intersect(None))
call("BOX2I_NEW.intersect_valid", lambda: box_make(0, 0, 10, 10).Intersect(box_make(20, 20, 1, 1)).IsValid())
call("BOX2I_NEW.rotated", lambda: [(lambda r: box_state(r))(box_make(0, 0, 10, 20).GetBoundingBoxRotated(BOXV(cx, cy), pcbnew.EDA_ANGLE(a, pcbnew.DEGREES_T))) for cx, cy, a in ((0, 0, 0), (0, 0, 90), (0, 0, 45), (5, 5, 30), (0, 0, 180), (0, 0, -90), (100, 100, 17.5), (0, 0, 360), (3, 7, 270), (0, 0, 33.3333))])
call("BOX2I_NEW.rotated_neg", lambda: box_state(box_make(10, 10, -10, -20).GetBoundingBoxRotated(BOXV(0, 0), pcbnew.EDA_ANGLE(45, pcbnew.DEGREES_T))))
call("BOX2I_NEW.rotated_invalid", lambda: box_state(BOXB().GetBoundingBoxRotated(BOXV(0, 0), pcbnew.EDA_ANGLE(45, pcbnew.DEGREES_T))))
call("BOX2I_NEW.rotated_valid", lambda: box_make(0, 0, 10, 20).GetBoundingBoxRotated(BOXV(0, 0), pcbnew.EDA_ANGLE(45, pcbnew.DEGREES_T)).IsValid())
call("BOX2I_NEW.rotated_float", lambda: box_state(box_make(0, 0, 10, 20).GetBoundingBoxRotated(BOXV(0, 0), 45.0)))
call("BOX2I_NEW.rotated_int", lambda: box_state(box_make(0, 0, 10, 20).GetBoundingBoxRotated(BOXV(0, 0), 45)))
call("BOX2I_NEW.rotated_str", lambda: box_make(0, 0, 10, 20).GetBoundingBoxRotated(BOXV(0, 0), "a"))
call("BOX2I_NEW.rotated_one", lambda: box_make(0, 0, 10, 20).GetBoundingBoxRotated(BOXV(0, 0)))
call("BOX2I_NEW.rotated_wxpoint", lambda: box_state(box_make(0, 0, 10, 20).GetBoundingBoxRotated(pcbnew.wxPoint(0, 0), pcbnew.EDA_ANGLE(45, pcbnew.DEGREES_T))))
call("BOX2I_NEW.rotated_big", lambda: box_state(box_make(0, 0, 1000000000, 2000000000).GetBoundingBoxRotated(BOXV(0, 0), pcbnew.EDA_ANGLE(45, pcbnew.DEGREES_T))))

call("BOX2I_NEW.area_wrap", lambda: [box_make(0, 0, v, w).GetArea() for v, w in ((3, 4), (2147483647, 2147483647), (-5, 7), (0, 0))])
call("BOX2I_NEW.invalid_distance", lambda: [BOXB().Distance(BOXV(3, 4)), BOXB().SquaredDistance(BOXV(3, 4)), BOXB().Diagonal()])
call("BOX2I_NEW.has", lambda: [hasattr(BOXB(), n) for n in ("Diagonal", "Distance", "FarthestPointTo", "GetBoundingBoxRotated", "GetWithOffset", "Intersect", "IntersectsCircle", "IntersectsCircleEdge", "NearestPoint", "SetMaximum", "SquaredDiagonal", "SquaredDistance")])
call("BOX2I_NEW.ctor_normalize", lambda: [box_state(box_make(*r)) for r in ((10, 10, -5, -5), (10, 10, -5, 5), (10, 10, 5, -5), (0, 0, -2147483647, 5), (-2147483648, 0, 5, 5))])
call("BOX2I_NEW.intersect_big", lambda: box_state(box_make(-2147483648, -2147483648, 2147483647, 2147483647).Intersect(box_make(0, 0, 2147483647, 2147483647))))
call("BOX2I_NEW.ctor_origin_only", lambda: box_state(BOXB(BOXV(3, 4))))

import tempfile

RD_DIR = tempfile.mkdtemp(prefix="kelvin_rd_")
RD_S = pcbnew.STRING_LINE_READER
RD_F = pcbnew.FILE_LINE_READER
RD_O = pcbnew.FILE_OUTPUTFORMATTER


def rd_write(name, data):
    path = os.path.join(RD_DIR, name)
    with open(path, "wb") as handle:
        handle.write(data)
    return path


def rd_state(reader):
    return [reader.Line(), reader.Length(), reader.LineNumber(), reader.GetSource()]


def rd_out(name):
    path = os.path.join(RD_DIR, "o_" + name)
    for leftover in os.listdir(RD_DIR):
        if leftover.startswith("o_" + name):
            os.remove(os.path.join(RD_DIR, leftover))
    return path


def rd_listing(name):
    return sorted(leftover.split(".kicad-save-")[0] + (".kicad-save" if ".kicad-save-" in leftover else "") for leftover in os.listdir(RD_DIR) if leftover.startswith("o_" + name))


RD_P1 = rd_write("a.txt", b"line1\nline2\r\nline3")
RD_P2 = rd_write("b.txt", b"")
RD_P3 = rd_write("c.txt", b"\n\n")
RD_P4 = rd_write("d.txt", "é\nü\n".encode())
call("LINE_READER.s_new", lambda: rd_state(RD_S("a\nbb\n\nccc", "src")))
call("LINE_READER.s_new_types", lambda: [type(x).__name__ for x in rd_state(RD_S("a", "src"))])
call("LINE_READER.s_read", lambda: (lambda r: [(r.ReadLine(), rd_state(r)) for _ in range(6)])(RD_S("a\nbb\n\nccc", "src")))
call("LINE_READER.s_read_types", lambda: (lambda r: [type(r.ReadLine()).__name__, type(r.ReadLine()).__name__])(RD_S("a", "src")))
call("LINE_READER.s_empty", lambda: (lambda r: [(r.ReadLine(), rd_state(r)) for _ in range(3)])(RD_S("", "src")))
call("LINE_READER.s_crlf", lambda: (lambda r: [r.ReadLine() for _ in range(3)])(RD_S("a\r\nb\r\n", "src")))
call("LINE_READER.s_utf8", lambda: (lambda r: [r.ReadLine(), rd_state(r)])(RD_S("é\nü", "src")))
call("LINE_READER.s_nul", lambda: (lambda r: [r.ReadLine(), rd_state(r)])(RD_S("a\0b\nc", "src")))
call("LINE_READER.s_source_wx", lambda: RD_S("a", pcbnew.wxString()).GetSource())
call("LINE_READER.s_source_int", lambda: RD_S("a", 5).GetSource())
call("LINE_READER.s_source_none", lambda: RD_S("a", None).GetSource())
call("LINE_READER.s_str_int", lambda: RD_S(5, "s"))
call("LINE_READER.s_str_bytes", lambda: RD_S(b"a\nb", "s"))
call("LINE_READER.s_one", lambda: RD_S("a"))
call("LINE_READER.s_three", lambda: RD_S("a", "b", "c"))
call("LINE_READER.s_copy", lambda: (lambda r: (r.ReadLine(), (lambda c: [c.ReadLine(), rd_state(c), rd_state(r)])(RD_S(r)))[1])(RD_S("a\nb\nc", "s")))
call("LINE_READER.s_ctor_none", lambda: RD_S())
call("LINE_READER.s_read_args", lambda: RD_S("a", "s").ReadLine(1))
call("LINE_READER.s_ret_alias", lambda: (lambda r: (lambda a: (r.ReadLine(), a, r.Line()))(r.Line()))(RD_S("abc\nd", "s")))
call("LINE_READER.s_methods", lambda: [hasattr(RD_S("a", "s"), n) for n in ("GetSource", "Length", "Line", "LineNumber", "ReadLine", "Rewind", "CurPos", "FileLength", "thisown", "foo")])
call("LINE_READER.s_eq", lambda: RD_S("a", "s") == RD_S("a", "s"))
call("LINE_READER.s_thisown", lambda: RD_S("a", "s").thisown)
call("LINE_READER.s_inherit", lambda: [isinstance(RD_S("a", "s"), pcbnew.LINE_READER), type(RD_S("a", "s")).__mro__[1].__name__])
call("LINE_READER.l_abstract", lambda: pcbnew.LINE_READER())
call("LINE_READER.l_abstract_arg", lambda: pcbnew.LINE_READER(5))
call("LINE_READER.l_members", lambda: [hasattr(pcbnew.LINE_READER, n) for n in ("GetSource", "Length", "Line", "LineNumber", "ReadLine", "Rewind", "thisown")])
call("LINE_READER.f_new", lambda: [x if i != 3 else x == RD_P1 for i, x in enumerate(rd_state(RD_F(RD_P1)))])
call("LINE_READER.f_read", lambda: (lambda r: [(r.ReadLine(), rd_state(r)[1:3]) for _ in range(5)])(RD_F(RD_P1)))
call("LINE_READER.f_empty", lambda: (lambda r: [(r.ReadLine(), rd_state(r)[1:3]) for _ in range(3)])(RD_F(RD_P2)))
call("LINE_READER.f_blank", lambda: (lambda r: [(r.ReadLine(), rd_state(r)[1:3]) for _ in range(4)])(RD_F(RD_P3)))
call("LINE_READER.f_utf8", lambda: (lambda r: [r.ReadLine(), r.ReadLine()])(RD_F(RD_P4)))
call("LINE_READER.f_start", lambda: (lambda r: (r.ReadLine(), r.LineNumber())[1])(RD_F(RD_P1, 10)))
call("LINE_READER.f_start_state", lambda: rd_state(RD_F(RD_P1, 10))[:3])
call("LINE_READER.f_max_ok", lambda: (lambda r: (r.ReadLine(), r.Length()))(RD_F(RD_P1, 0, 6)))
call("LINE_READER.f_max_ok7", lambda: (lambda r: (r.ReadLine(), r.Length()))(RD_F(RD_P1, 0, 7)))
call("LINE_READER.f_curpos", lambda: (lambda r: [r.CurPos(), r.ReadLine(), r.CurPos(), r.ReadLine(), r.CurPos(), r.ReadLine(), r.CurPos(), r.ReadLine(), r.CurPos()])(RD_F(RD_P1)))
call("LINE_READER.f_filelength", lambda: [RD_F(p).FileLength() for p in (RD_P1, RD_P2, RD_P3, RD_P4)])
call("LINE_READER.f_filelength_rewinds", lambda: (lambda r: [r.ReadLine(), r.FileLength(), r.CurPos(), r.ReadLine(), r.LineNumber()])(RD_F(RD_P1)))
call("LINE_READER.f_rewind", lambda: (lambda r: [r.ReadLine(), r.ReadLine(), r.Rewind(), r.LineNumber(), r.CurPos(), r.ReadLine(), r.LineNumber()])(RD_F(RD_P1)))
call("LINE_READER.f_rewind_start", lambda: (lambda r: [r.ReadLine(), r.Rewind(), r.LineNumber()])(RD_F(RD_P1, 10)))
call("LINE_READER.f_neg_start", lambda: RD_F(RD_P1, -1))
call("LINE_READER.f_big_start", lambda: RD_F(RD_P1, 2**32))
call("LINE_READER.f_neg_max", lambda: RD_F(RD_P1, 0, -1))
call("LINE_READER.f_float", lambda: RD_F(RD_P1, 1.5))
call("LINE_READER.f_four", lambda: RD_F(RD_P1, 0, 1, 2))
call("LINE_READER.f_noarg", lambda: RD_F())
call("LINE_READER.f_inherit", lambda: [isinstance(RD_F(RD_P1), pcbnew.LINE_READER), type(RD_F(RD_P1)).__mro__[1].__name__])
call("LINE_READER.f_methods", lambda: [hasattr(RD_F(RD_P1), n) for n in ("GetSource", "Length", "Line", "LineNumber", "ReadLine", "Rewind", "CurPos", "FileLength", "thisown", "foo")])
call("LINE_READER.f_line_after_eof", lambda: (lambda r: [r.ReadLine() for _ in range(5)] + [r.Line(), r.Length()])(RD_F(RD_P1)))
call("LINE_READER.f_ret_types", lambda: (lambda r: [type(r.CurPos()).__name__, type(r.FileLength()).__name__, type(r.Rewind()).__name__])(RD_F(RD_P1)))
call("LINE_READER.f_rewind_arg", lambda: RD_F(RD_P1).Rewind(1))
call("LINE_READER.f_two_readers", lambda: (lambda a, b: [a.ReadLine(), b.ReadLine()])(RD_F(RD_P1), RD_F(RD_P1)))
call("LINE_READER.i_new", lambda: type(pcbnew.INPUTSTREAM_LINE_READER(None, "s")).__name__)
call("LINE_READER.i_new_str", lambda: pcbnew.INPUTSTREAM_LINE_READER("a", "s"))
call("LINE_READER.i_new_one", lambda: pcbnew.INPUTSTREAM_LINE_READER(None))
call("LINE_READER.i_new_three", lambda: pcbnew.INPUTSTREAM_LINE_READER(None, "s", 1))
call("LINE_READER.i_new_int", lambda: pcbnew.INPUTSTREAM_LINE_READER(5, "s"))
call("LINE_READER.i_new_obj", lambda: pcbnew.INPUTSTREAM_LINE_READER(RD_F(RD_P1), "s"))
call("LINE_READER.i_source", lambda: pcbnew.INPUTSTREAM_LINE_READER(None, "s").GetSource())
call("FILE_OUTPUTFORMATTER.new", lambda: (lambda p: (lambda f: (rd_listing("a"), type(f).__name__))(RD_O(p)))(rd_out("a")))
call("FILE_OUTPUTFORMATTER.two_args", lambda: RD_O(rd_out("b"), "wt"))
call("FILE_OUTPUTFORMATTER.two_args_wx", lambda: RD_O(rd_out("c"), pcbnew.wxString("wt")))
call("FILE_OUTPUTFORMATTER.two_args_int", lambda: RD_O(rd_out("d"), 5))
call("FILE_OUTPUTFORMATTER.noarg", lambda: RD_O())
call("FILE_OUTPUTFORMATTER.path_bytes", lambda: (lambda p: (lambda f: (f.Print("x"), f.Finish(), open(p, "rb").read()))(RD_O(p.encode())))(rd_out("e")))
call("FILE_OUTPUTFORMATTER.path_wx", lambda: (lambda p: (lambda f: (f.Print("x"), f.Finish(), open(p, "rb").read()))(RD_O(pcbnew.wxString(p))))(rd_out("f")))
call("FILE_OUTPUTFORMATTER.print_finish", lambda: (lambda p: (lambda f: (f.Print(0, "(a b)\n"), f.Print("x %% y"), f.Finish(), open(p, "rb").read()))(RD_O(p)))(rd_out("g")))
call("FILE_OUTPUTFORMATTER.print_count", lambda: (lambda p: RD_O(p).Print(2, "hello"))(rd_out("h")))
call("FILE_OUTPUTFORMATTER.finish_ret", lambda: (lambda p: RD_O(p).Finish())(rd_out("i")))
call("FILE_OUTPUTFORMATTER.finish_file_empty", lambda: (lambda p: (RD_O(p).Finish(), os.path.getsize(p))[1])(rd_out("j")))
call("FILE_OUTPUTFORMATTER.no_finish", lambda: (lambda p: (lambda f: (f.Print("abc"), os.path.exists(p), rd_listing("l")))(RD_O(p)))(rd_out("l")))
call("FILE_OUTPUTFORMATTER.no_finish_after_del", lambda: (lambda p: ((lambda f: f.Print("abc"))(RD_O(p)), os.path.exists(p), rd_listing("m")))(rd_out("m")))
call("FILE_OUTPUTFORMATTER.overwrite", lambda: (lambda p: (open(p, "wb").write(b"old"), (lambda f: (f.Print("new"), f.Finish()))(RD_O(p)), open(p, "rb").read())[2])(rd_out("n")))
call("FILE_OUTPUTFORMATTER.newline", lambda: (lambda p: (lambda f: (f.Print("a\nb"), f.Finish(), open(p, "rb").read()))(RD_O(p)))(rd_out("o")))
call("FILE_OUTPUTFORMATTER.quotes", lambda: (lambda p: (lambda f: [f.Quotes(t) for t in ("a", "a b", "a\nb")])(RD_O(p)))(rd_out("p")))
call("FILE_OUTPUTFORMATTER.quotechar", lambda: (lambda p: RD_O(p).GetQuoteChar("a b"))(rd_out("q")))
call("FILE_OUTPUTFORMATTER.inherit", lambda: (lambda p: [isinstance(RD_O(p), pcbnew.OUTPUTFORMATTER), type(RD_O(p)).__mro__[1].__name__])(rd_out("r")))
call("FILE_OUTPUTFORMATTER.has", lambda: (lambda p: [hasattr(RD_O(p), n) for n in ("Print", "Finish", "GetQuoteChar", "Quotes", "Quotew", "GetString", "Clear", "StripUseless", "MutableString", "thisown")])(rd_out("s")))
call("FILE_OUTPUTFORMATTER.print_utf8", lambda: (lambda p: (lambda f: (f.Print("é"), f.Finish(), open(p, "rb").read()))(RD_O(p)))(rd_out("t")))
call("FILE_OUTPUTFORMATTER.print_big", lambda: (lambda p: (lambda f: (f.Print("x" * 5000), f.Finish(), os.path.getsize(p)))(RD_O(p)))(rd_out("u")))
call("FILE_OUTPUTFORMATTER.print_nest", lambda: (lambda p: (lambda f: (f.Print(3, "x"), f.Finish(), open(p, "rb").read()))(RD_O(p)))(rd_out("v")))
call("FILE_OUTPUTFORMATTER.print_neg", lambda: (lambda p: (lambda f: (f.Print(-1, "x"), f.Finish(), open(p, "rb").read()))(RD_O(p)))(rd_out("w")))
call("FILE_OUTPUTFORMATTER.print_noargs", lambda: RD_O(rd_out("x")).Print())
call("FILE_OUTPUTFORMATTER.print_int", lambda: RD_O(rd_out("y")).Print(5))
call("FILE_OUTPUTFORMATTER.print_one_ret", lambda: RD_O(rd_out("z")).Print("a"))
call("PLAIN_CLASSES.ctor", lambda: [type(getattr(pcbnew, n)()).__name__ for n in ("CompareByUuid", "KIID_NIL_SET_RESET", "VECTOR2I_EXTENDED_TYPE", "cmp_drawings", "cmp_pads", "cmp_zones")])
call("PLAIN_CLASSES.repr", lambda: [repr(getattr(pcbnew, n)()).split(" at ")[0] for n in ("CompareByUuid", "KIID_NIL_SET_RESET", "VECTOR2I_EXTENDED_TYPE", "cmp_drawings", "cmp_pads", "cmp_zones")])
call("PLAIN_CLASSES.thisown", lambda: [getattr(pcbnew, n)().thisown for n in ("CompareByUuid", "KIID_NIL_SET_RESET", "VECTOR2I_EXTENDED_TYPE", "cmp_drawings", "cmp_pads", "cmp_zones")])
call("PLAIN_CLASSES.opaque_base_set", lambda: pcbnew.BASE_SET())
call("PLAIN_CLASSES.opaque_highlight", lambda: pcbnew.HIGH_LIGHT_INFO())
call("PLAIN_CLASSES.members", lambda: [sorted(m for m in dir(getattr(pcbnew, n)) if not m.startswith("__")) for n in ("CompareByUuid", "BASE_SET", "HIGH_LIGHT_INFO", "cmp_pads")])
call("PLAIN_CLASSES.meta", lambda: [pcbnew._SwigNonDynamicMeta.__mro__[1].__name__, [m for m in dir(pcbnew._SwigNonDynamicMeta) if not m.startswith("__")]])

TPL_T = pcbnew.TEMPLATES
TPL_F = pcbnew.TEMPLATE_FIELDNAME


def tpl_make(*items):
    templates = TPL_T()
    for name, is_global, visible, url in items:
        field = TPL_F(name)
        field.m_Visible = visible
        field.m_URL = url
        templates.AddTemplateFieldName(field, is_global)
    return templates


def tpl_format(templates, is_global):
    formatter = pcbnew.STRING_FORMATTER()
    templates.Format(formatter, is_global)
    return formatter.GetString()


def tpl_both(templates):
    return [tpl_format(templates, True), tpl_format(templates, False)]


def tpl_parsed(text):
    templates = TPL_T()
    templates.AddTemplateFieldNames(text)
    return tpl_both(templates)



call("TEMPLATES.parse_0", lambda: tpl_parsed('(templatefields (field (name Foo)))'))
call("TEMPLATES.parse_1", lambda: tpl_parsed('(templatefields (field (name Foo) visible))'))
call("TEMPLATES.parse_2", lambda: tpl_parsed('(templatefields (field (name Foo) url))'))
call("TEMPLATES.parse_3", lambda: tpl_parsed('(templatefields (field (name Foo) visible url))'))
call("TEMPLATES.parse_4", lambda: tpl_parsed('(templatefields (field (name Foo) (visible)))'))
call("TEMPLATES.parse_5", lambda: tpl_parsed('(templatefields (field (name Foo) (url) visible))'))
call("TEMPLATES.parse_6", lambda: tpl_parsed('(templatefields (field (name Foo) (value Bar) visible))'))
call("TEMPLATES.parse_7", lambda: tpl_parsed('(templatefields (field (name Foo) (value) visible))'))
call("TEMPLATES.parse_8", lambda: tpl_parsed('(templatefields (field (name Foo) (value "B ar") url))'))
call("TEMPLATES.parse_9", lambda: tpl_parsed('(templatefields (field (name "A b")))'))
call("TEMPLATES.parse_10", lambda: tpl_parsed('(templatefields (field (name "")))'))
call("TEMPLATES.parse_11", lambda: tpl_parsed('(templatefields (field (name name)))'))
call("TEMPLATES.parse_12", lambda: tpl_parsed('(templatefields (field (name visible)))'))
call("TEMPLATES.parse_13", lambda: tpl_parsed('(templatefields (field (name 12)))'))
call("TEMPLATES.parse_14", lambda: tpl_parsed('(templatefields (field (name 1.5e3) visible))'))
call("TEMPLATES.parse_15", lambda: tpl_parsed('(templatefields (field (name Foo)) (field (name Bar) url))'))
call("TEMPLATES.parse_16", lambda: tpl_parsed('(templatefields (field (name Foo)) (field (name Foo) url))'))
call("TEMPLATES.parse_17", lambda: tpl_parsed('(templatefields (field (name Reference)))'))
call("TEMPLATES.parse_18", lambda: tpl_parsed('(templatefields (field (name VALUE)))'))
call("TEMPLATES.parse_19", lambda: tpl_parsed('(templatefields (field (name footprint)))'))
call("TEMPLATES.parse_20", lambda: tpl_parsed('(templatefields (field (name Datasheet)))'))
call("TEMPLATES.parse_21", lambda: tpl_parsed('(templatefields (field (name Description)))'))
call("TEMPLATES.parse_22", lambda: tpl_parsed('(templatefields (field (name Description2)))'))
call("TEMPLATES.parse_23", lambda: tpl_parsed('(templatefields (Field (Name Foo)))'))
call("TEMPLATES.parse_24", lambda: tpl_parsed('(TEMPLATEFIELDS (field (name Foo)))'))
call("TEMPLATES.parse_25", lambda: tpl_parsed('(templatefields (field (name Foo) VISIBLE))'))
call("TEMPLATES.parse_26", lambda: tpl_parsed('(templatefields (field (name Foo) bogus))'))
call("TEMPLATES.parse_27", lambda: tpl_parsed('(templatefields (field (name Foo)) (field (name Bar) bogus) (field (name Baz)))'))
call("TEMPLATES.parse_28", lambda: tpl_parsed('(templatefields (field Foo))'))
call("TEMPLATES.parse_29", lambda: tpl_parsed('(templatefields (field (name)))'))
call("TEMPLATES.parse_30", lambda: tpl_parsed('(templatefields (field (name Foo Bar)))'))
call("TEMPLATES.parse_31", lambda: tpl_parsed('(templatefields (field (name Foo)'))
call("TEMPLATES.parse_32", lambda: tpl_parsed('(templatefields (field (name Foo))'))
call("TEMPLATES.parse_33", lambda: tpl_parsed('(field (name Foo))'))
call("TEMPLATES.parse_34", lambda: tpl_parsed('(field (name Foo)) (field (name Bar))'))
call("TEMPLATES.parse_35", lambda: tpl_parsed('field (name Foo)'))
call("TEMPLATES.parse_36", lambda: tpl_parsed('(templatefields) (field (name Foo))'))
call("TEMPLATES.parse_37", lambda: tpl_parsed('(templatefields (field (name Foo))) (field (name Bar))'))
call("TEMPLATES.parse_38", lambda: tpl_parsed('(templatefields (field (name Foo))))(field (name Bar))'))
call("TEMPLATES.parse_39", lambda: tpl_parsed('(templatefields # comment\n (field (name Foo)))'))
call("TEMPLATES.parse_40", lambda: tpl_parsed('(templatefields (field (name Foo#x)))'))
call("TEMPLATES.parse_41", lambda: tpl_parsed('(templatefields (field (name Foo)) # tail'))
call("TEMPLATES.parse_42", lambda: tpl_parsed('(templatefields\n(field\n(name Foo)\nvisible\n)\n)'))
call("TEMPLATES.parse_43", lambda: tpl_parsed('(templatefields\t(field\t(name\tFoo)))'))
call("TEMPLATES.parse_44", lambda: tpl_parsed('(templatefields (field (name "Fo\\"o")))'))
call("TEMPLATES.parse_45", lambda: tpl_parsed('(templatefields (field (name "Fo\\\\o")))'))
call("TEMPLATES.parse_46", lambda: tpl_parsed('(templatefields (field (name "Fo\\no")))'))
call("TEMPLATES.parse_47", lambda: tpl_parsed('(templatefields (field (name "é")))'))
call("TEMPLATES.parse_48", lambda: tpl_parsed('(templatefields (field (name é)))'))
call("TEMPLATES.parse_49", lambda: tpl_parsed('(templatefields (field (name Foo) (visible) url))'))
call("TEMPLATES.parse_50", lambda: tpl_parsed('(templatefields (field (name Foo) ( visible ) ))'))
call("TEMPLATES.parse_51", lambda: tpl_parsed('()'))
call("TEMPLATES.parse_52", lambda: tpl_parsed('('))
call("TEMPLATES.parse_53", lambda: tpl_parsed(')'))
call("TEMPLATES.parse_54", lambda: tpl_parsed(''))
call("TEMPLATES.parse_55", lambda: tpl_parsed('   '))
call("TEMPLATES.parse_56", lambda: tpl_parsed('(templatefields)'))
call("TEMPLATES.parse_57", lambda: tpl_parsed('(templatefields (field))'))
call("TEMPLATES.parse_58", lambda: tpl_parsed('(templatefields (field (name Foo) (value Bar) (value Baz) url))'))
call("TEMPLATES.parse_59", lambda: tpl_parsed('(templatefields (field (name Foo)) (templatefields (field (name Bar))))'))
call("TEMPLATES.parse_60", lambda: tpl_parsed('(templatefields (field (name Foo)) (field (name Bar)))'))
call("TEMPLATES.parse_61", lambda: tpl_parsed('(templatefields (field (name Foo)) 5 (field (name Bar)))'))
call("TEMPLATES.parse_62", lambda: tpl_parsed('(templatefields (field (name Foo)) "x" (field (name Bar)))'))
call("TEMPLATES.parse_63", lambda: tpl_parsed('(templatefields (field (name "Foo" )))'))
call("TEMPLATES.parse_64", lambda: tpl_parsed("(templatefields (field (name 'Foo')))"))
call("TEMPLATES.parse_65", lambda: tpl_parsed('(templatefields (field (name Foo\xa0Bar)))'))
call("TEMPLATES.parse_66", lambda: tpl_parsed('(templatefields (field (name a"b)))'))
call("TEMPLATES.parse_67", lambda: tpl_parsed('(templatefields (field (name "a"b)))'))
call("TEMPLATES.parse_68", lambda: tpl_parsed('(templatefields (field (name Foo)(visible)))'))
call("TEMPLATES.parse_69", lambda: tpl_parsed('(templatefields(field(name Foo)visible))'))
call("TEMPLATES.parse_70", lambda: tpl_parsed('(templatefields (field (name -)))'))
call("TEMPLATES.parse_71", lambda: tpl_parsed('(templatefields (field (name +1)))'))
call("TEMPLATES.parse_72", lambda: tpl_parsed('(templatefields (field (name Foo) url url visible))'))
call("TEMPLATES.parse_twice", lambda: (lambda t: (t.AddTemplateFieldNames("(templatefields (field (name Foo) url))"), t.AddTemplateFieldNames("(templatefields (field (name Foo)))"), tpl_both(t))[2])(TPL_T()))
call("TEMPLATES.parse_after_add", lambda: (lambda t: (t.AddTemplateFieldNames("(templatefields (field (name Foo) url))"), tpl_both(t))[1])(tpl_make(("Foo", False, False, False), ("Bar", True, True, False))))
call("TEMPLATES.fmt_empty", lambda: tpl_both(TPL_T()))
call("TEMPLATES.fmt_global_local", lambda: tpl_both(tpl_make(("Foo", True, False, False), ("Bar", False, False, False))))
call("TEMPLATES.fmt_flags", lambda: tpl_both(tpl_make(("Foo", True, True, True), ("Bar", True, True, False), ("Baz", True, False, True), ("Qux", True, False, False))))
call("TEMPLATES.fmt_quoting", lambda: tpl_both(tpl_make(("A b", True, False, False), ("C\\d", True, False, False), ('E"f', True, False, False), ("G\nH", True, False, False), ("é", True, False, False))))
call("TEMPLATES.fmt_overwrite", lambda: tpl_both(tpl_make(("Foo", True, False, False), ("Foo", True, True, True))))
call("TEMPLATES.fmt_empty_name", lambda: tpl_both(tpl_make(("", True, False, False), ("Foo", True, False, False))))
call("TEMPLATES.fmt_mandatory", lambda: tpl_both(tpl_make(("Reference", True, False, False), ("value", True, False, False), ("FOOTPRINT", False, False, False), ("Datasheet", False, False, False), ("Description", True, False, False), ("Description ", True, False, False))))
call("TEMPLATES.fmt_printed_ret", lambda: (lambda f: [TPL_T().Format(f, True), f.GetString()])(pcbnew.STRING_FORMATTER()))
call("TEMPLATES.fmt_appends", lambda: (lambda f: (TPL_T().Format(f, True), TPL_T().Format(f, False), f.GetString())[2])(pcbnew.STRING_FORMATTER()))
call("TEMPLATES.fmt_args", lambda: TPL_T().Format(pcbnew.STRING_FORMATTER()))
call("TEMPLATES.fmt_args_extra", lambda: TPL_T().Format(pcbnew.STRING_FORMATTER(), True, 1))
call("TEMPLATES.fmt_int_flag", lambda: TPL_T().Format(pcbnew.STRING_FORMATTER(), 1))
call("TEMPLATES.fmt_wrong_formatter", lambda: TPL_T().Format("x", True))
call("TEMPLATES.fmt_to_file", lambda: (lambda p: (lambda f: (tpl_make(("Foo", True, True, False)).Format(f, True), f.Finish(), open(p, "rb").read())[2])(RD_O(p)))(rd_out("tpl")))
call("TEMPLATES.getname_found", lambda: (lambda t: (lambda f: [type(f).__name__, f.m_Name, f.m_Visible, f.m_URL])(t.GetFieldName("Foo")))(tpl_make(("Foo", True, True, False))))
call("TEMPLATES.getname_missing", lambda: tpl_make(("Foo", True, True, False)).GetFieldName("Bar"))
call("TEMPLATES.getname_case", lambda: tpl_make(("Foo", True, True, False)).GetFieldName("foo"))
call("TEMPLATES.getname_project_wins", lambda: (lambda f: [f.m_Visible, f.m_URL])(tpl_make(("Foo", True, True, False), ("Foo", False, False, True)).GetFieldName("Foo")))
call("TEMPLATES.getname_local_only", lambda: tpl_make(("Foo", False, True, False)).GetFieldName("Foo").m_Visible)
call("TEMPLATES.getname_copy", lambda: (lambda t: (setattr(t.GetFieldName("Foo"), "m_Visible", True), t.GetFieldName("Foo").m_Visible, tpl_both(t))[1:])(tpl_make(("Foo", True, False, False))))
call("TEMPLATES.getname_int", lambda: tpl_make(("5", True, False, False)).GetFieldName(5) is not None)
call("TEMPLATES.getname_none", lambda: tpl_make().GetFieldName(None))
call("TEMPLATES.getname_noargs", lambda: tpl_make().GetFieldName())
call("TEMPLATES.getname_after_add", lambda: (lambda t: (t.GetFieldName("Foo"), t.AddTemplateFieldName(TPL_F("Foo"), True), t.GetFieldName("Foo") is not None)[2])(TPL_T()))
call("TEMPLATES.getname_after_delete", lambda: (lambda t: (t.DeleteAllFieldNameTemplates(True), t.GetFieldName("Foo"))[1])(tpl_make(("Foo", True, False, False))))
call("TEMPLATES.getname_after_delete_other", lambda: (lambda t: (t.DeleteAllFieldNameTemplates(False), t.GetFieldName("Foo") is not None)[1])(tpl_make(("Foo", True, False, False))))
call("TEMPLATES.delete_global", lambda: (lambda t: (t.DeleteAllFieldNameTemplates(True), tpl_both(t))[1])(tpl_make(("Foo", True, False, False), ("Bar", False, False, False))))
call("TEMPLATES.delete_local", lambda: (lambda t: (t.DeleteAllFieldNameTemplates(False), tpl_both(t))[1])(tpl_make(("Foo", True, False, False), ("Bar", False, False, False))))
call("TEMPLATES.delete_ret", lambda: TPL_T().DeleteAllFieldNameTemplates(True))
call("TEMPLATES.delete_noargs", lambda: TPL_T().DeleteAllFieldNameTemplates())
call("TEMPLATES.delete_int", lambda: TPL_T().DeleteAllFieldNameTemplates(1))
call("TEMPLATES.add_ret", lambda: TPL_T().AddTemplateFieldName(TPL_F("a"), True))
call("TEMPLATES.add_noglobal", lambda: TPL_T().AddTemplateFieldName(TPL_F("a")))
call("TEMPLATES.add_wrong", lambda: TPL_T().AddTemplateFieldName("a", True))
call("TEMPLATES.add_int", lambda: TPL_T().AddTemplateFieldName(TPL_F("a"), 1))
call("TEMPLATES.add_copies", lambda: (lambda t, f: (t.AddTemplateFieldName(f, True), setattr(f, "m_Name", "zz"), tpl_both(t))[2])(TPL_T(), TPL_F("a")))
call("TEMPLATES.names_noarg", lambda: TPL_T().AddTemplateFieldNames())
call("TEMPLATES.names_int", lambda: TPL_T().AddTemplateFieldNames(5))
call("TEMPLATES.names_two", lambda: TPL_T().AddTemplateFieldNames("a", True))
call("TEMPLATES.names_ret", lambda: TPL_T().AddTemplateFieldNames("(templatefields)"))
call("TEMPLATES.names_wx", lambda: (lambda t: (t.AddTemplateFieldNames(pcbnew.wxString()), tpl_both(t))[1])(TPL_T()))
call("TEMPLATES.get_types", lambda: [type(TPL_T().GetTemplateFieldNames(b)).__name__ for b in (True, False)])
call("TEMPLATES.get_noarg", lambda: type(TPL_T().GetTemplateFieldNames()).__name__)
call("TEMPLATES.get_int", lambda: TPL_T().GetTemplateFieldNames(1))
call("TEMPLATES.get_repr", lambda: repr(TPL_T().GetTemplateFieldNames(True)).split(" at ")[0])
call("TEMPLATES.get_attrs", lambda: [m for m in dir(TPL_T().GetTemplateFieldNames(True)) if not m.startswith("__")])
call("TEMPLATES.members", lambda: [hasattr(TPL_T(), n) for n in ("m_Fields", "m_Templates", "ParseFields", "thisown", "Format", "AddTemplateFieldName", "AddTemplateFieldNames", "DeleteAllFieldNameTemplates", "GetTemplateFieldNames", "GetFieldName")])
call("TEMPLATES.class_members", lambda: sorted(m for m in dir(TPL_T) if not m.startswith("__")))
call("TEMPLATES.eq", lambda: TPL_T() == TPL_T())
call("TEMPLATES.ctor_args", lambda: TPL_T(1))
call("TEMPLATES.ctor_copy", lambda: TPL_T(TPL_T()))
call("TEMPLATES.repr", lambda: repr(TPL_T()).split(" at ")[0])
call("TEMPLATES.thisown", lambda: TPL_T().thisown)

CK_FOOTPRINT = list(board.GetFootprints())[0] if len(board.GetFootprints()) else board
CK_ITEMS = [("footprint", CK_FOOTPRINT), ("board", board), ("net", board.GetNetInfo()), ("layer", pcbnew.F_Cu), ("vector", pcbnew.VECTOR2I(1, 2)), ("none", None), ("text", "x")]
CK_TRACKS = list(board.GetTracks())
if CK_TRACKS:
    CK_ITEMS.append(("track", CK_TRACKS[0]))
CK_VALUES = [("int", 5), ("true", True), ("false", False), ("float", 1.5), ("text", "x"), ("neg", -1), ("int32max", 2**31 - 1), ("int32over", 2**31), ("uint32over", 2**32), ("big", 2**40), ("huge", 2**64), ("vector", pcbnew.VECTOR2I(1, 2)), ("box", pcbnew.BOX2I(pcbnew.VECTOR2I(1, 2), pcbnew.VECTOR2I(3, 4))), ("angle", pcbnew.EDA_ANGLE(45, pcbnew.DEGREES_T)), ("poly", pcbnew.SHAPE_POLY_SET())]


def ck_state(value):
    if isinstance(value, (bool, int, float, str)) or value is None:
        return value
    name = type(value).__name__
    if name == "VECTOR2I":
        return ["V", value.x, value.y]
    if name == "BOX2I":
        return ["B", value.IsValid(), value.GetX(), value.GetY(), value.GetWidth(), value.GetHeight()]
    if name == "EDA_ANGLE":
        return ["A", value.AsDegrees()]
    if name == "SHAPE_POLY_SET":
        return ["P", value.OutlineCount()]
    if hasattr(value, "GetClass") and hasattr(value, "m_Uuid"):
        return ["I", value.GetClass(), None if value.GetClass() == "BOARD" else value.m_Uuid.AsString()]
    return ["?", name]


def ck_set(cls, member, value):
    target = getattr(pcbnew, cls)()
    setattr(target, member, value)
    return ck_state(getattr(target, member))



call("PTR_LAYER_CACHE_KEY.members", lambda: sorted(m for m in dir(pcbnew.PTR_LAYER_CACHE_KEY) if not m.startswith("__")))
call("PTR_LAYER_CACHE_KEY.repr", lambda: repr(pcbnew.PTR_LAYER_CACHE_KEY()).split(" at ")[0])
call("PTR_LAYER_CACHE_KEY.thisown", lambda: pcbnew.PTR_LAYER_CACHE_KEY().thisown)
call("PTR_LAYER_CACHE_KEY.ctor_args", lambda: pcbnew.PTR_LAYER_CACHE_KEY(1))
call("PTR_LAYER_CACHE_KEY.ctor_copy", lambda: pcbnew.PTR_LAYER_CACHE_KEY(pcbnew.PTR_LAYER_CACHE_KEY()))
call("PTR_LAYER_CACHE_KEY.defaults", lambda: [ck_state(getattr(pcbnew.PTR_LAYER_CACHE_KEY(), name)) for name in ['A', 'Layer']])
for _label, _value in (CK_ITEMS if True else (CK_VALUES[:12] if False else CK_VALUES)):
    call("PTR_LAYER_CACHE_KEY.A.set_" + _label, lambda: ck_set('PTR_LAYER_CACHE_KEY', 'A', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("PTR_LAYER_CACHE_KEY.Layer.set_" + _label, lambda: ck_set('PTR_LAYER_CACHE_KEY', 'Layer', _value))
call("PTR_PTR_CACHE_KEY.members", lambda: sorted(m for m in dir(pcbnew.PTR_PTR_CACHE_KEY) if not m.startswith("__")))
call("PTR_PTR_CACHE_KEY.repr", lambda: repr(pcbnew.PTR_PTR_CACHE_KEY()).split(" at ")[0])
call("PTR_PTR_CACHE_KEY.thisown", lambda: pcbnew.PTR_PTR_CACHE_KEY().thisown)
call("PTR_PTR_CACHE_KEY.ctor_args", lambda: pcbnew.PTR_PTR_CACHE_KEY(1))
call("PTR_PTR_CACHE_KEY.ctor_copy", lambda: pcbnew.PTR_PTR_CACHE_KEY(pcbnew.PTR_PTR_CACHE_KEY()))
call("PTR_PTR_CACHE_KEY.defaults", lambda: [ck_state(getattr(pcbnew.PTR_PTR_CACHE_KEY(), name)) for name in ['A', 'B']])
for _label, _value in (CK_ITEMS if True else (CK_VALUES[:12] if False else CK_VALUES)):
    call("PTR_PTR_CACHE_KEY.A.set_" + _label, lambda: ck_set('PTR_PTR_CACHE_KEY', 'A', _value))
for _label, _value in (CK_ITEMS if True else (CK_VALUES[:12] if False else CK_VALUES)):
    call("PTR_PTR_CACHE_KEY.B.set_" + _label, lambda: ck_set('PTR_PTR_CACHE_KEY', 'B', _value))
call("PTR_PTR_LAYER_CACHE_KEY.members", lambda: sorted(m for m in dir(pcbnew.PTR_PTR_LAYER_CACHE_KEY) if not m.startswith("__")))
call("PTR_PTR_LAYER_CACHE_KEY.repr", lambda: repr(pcbnew.PTR_PTR_LAYER_CACHE_KEY()).split(" at ")[0])
call("PTR_PTR_LAYER_CACHE_KEY.thisown", lambda: pcbnew.PTR_PTR_LAYER_CACHE_KEY().thisown)
call("PTR_PTR_LAYER_CACHE_KEY.ctor_args", lambda: pcbnew.PTR_PTR_LAYER_CACHE_KEY(1))
call("PTR_PTR_LAYER_CACHE_KEY.ctor_copy", lambda: pcbnew.PTR_PTR_LAYER_CACHE_KEY(pcbnew.PTR_PTR_LAYER_CACHE_KEY()))
call("PTR_PTR_LAYER_CACHE_KEY.defaults", lambda: [ck_state(getattr(pcbnew.PTR_PTR_LAYER_CACHE_KEY(), name)) for name in ['A', 'B', 'Layer']])
for _label, _value in (CK_ITEMS if True else (CK_VALUES[:12] if False else CK_VALUES)):
    call("PTR_PTR_LAYER_CACHE_KEY.A.set_" + _label, lambda: ck_set('PTR_PTR_LAYER_CACHE_KEY', 'A', _value))
for _label, _value in (CK_ITEMS if True else (CK_VALUES[:12] if False else CK_VALUES)):
    call("PTR_PTR_LAYER_CACHE_KEY.B.set_" + _label, lambda: ck_set('PTR_PTR_LAYER_CACHE_KEY', 'B', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("PTR_PTR_LAYER_CACHE_KEY.Layer.set_" + _label, lambda: ck_set('PTR_PTR_LAYER_CACHE_KEY', 'Layer', _value))
call("ITEM_FIELD_CACHE_KEY.members", lambda: sorted(m for m in dir(pcbnew.ITEM_FIELD_CACHE_KEY) if not m.startswith("__")))
call("ITEM_FIELD_CACHE_KEY.repr", lambda: repr(pcbnew.ITEM_FIELD_CACHE_KEY()).split(" at ")[0])
call("ITEM_FIELD_CACHE_KEY.thisown", lambda: pcbnew.ITEM_FIELD_CACHE_KEY().thisown)
call("ITEM_FIELD_CACHE_KEY.ctor_args", lambda: pcbnew.ITEM_FIELD_CACHE_KEY(1))
call("ITEM_FIELD_CACHE_KEY.ctor_copy", lambda: pcbnew.ITEM_FIELD_CACHE_KEY(pcbnew.ITEM_FIELD_CACHE_KEY()))
call("ITEM_FIELD_CACHE_KEY.defaults", lambda: [ck_state(getattr(pcbnew.ITEM_FIELD_CACHE_KEY(), name)) for name in ['A', 'FieldHash']])
for _label, _value in (CK_ITEMS if True else (CK_VALUES[:12] if False else CK_VALUES)):
    call("ITEM_FIELD_CACHE_KEY.A.set_" + _label, lambda: ck_set('ITEM_FIELD_CACHE_KEY', 'A', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("ITEM_FIELD_CACHE_KEY.FieldHash.set_" + _label, lambda: ck_set('ITEM_FIELD_CACHE_KEY', 'FieldHash', _value))
call("ITEM_SELECTOR_LAYER_CACHE_KEY.members", lambda: sorted(m for m in dir(pcbnew.ITEM_SELECTOR_LAYER_CACHE_KEY) if not m.startswith("__")))
call("ITEM_SELECTOR_LAYER_CACHE_KEY.repr", lambda: repr(pcbnew.ITEM_SELECTOR_LAYER_CACHE_KEY()).split(" at ")[0])
call("ITEM_SELECTOR_LAYER_CACHE_KEY.thisown", lambda: pcbnew.ITEM_SELECTOR_LAYER_CACHE_KEY().thisown)
call("ITEM_SELECTOR_LAYER_CACHE_KEY.ctor_args", lambda: pcbnew.ITEM_SELECTOR_LAYER_CACHE_KEY(1))
call("ITEM_SELECTOR_LAYER_CACHE_KEY.ctor_copy", lambda: pcbnew.ITEM_SELECTOR_LAYER_CACHE_KEY(pcbnew.ITEM_SELECTOR_LAYER_CACHE_KEY()))
call("ITEM_SELECTOR_LAYER_CACHE_KEY.defaults", lambda: [ck_state(getattr(pcbnew.ITEM_SELECTOR_LAYER_CACHE_KEY(), name)) for name in ['A', 'Selector', 'Constraint', 'Layer']])
for _label, _value in (CK_ITEMS if True else (CK_VALUES[:12] if False else CK_VALUES)):
    call("ITEM_SELECTOR_LAYER_CACHE_KEY.A.set_" + _label, lambda: ck_set('ITEM_SELECTOR_LAYER_CACHE_KEY', 'A', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if True else CK_VALUES)):
    call("ITEM_SELECTOR_LAYER_CACHE_KEY.Selector.set_" + _label, lambda: ck_set('ITEM_SELECTOR_LAYER_CACHE_KEY', 'Selector', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("ITEM_SELECTOR_LAYER_CACHE_KEY.Constraint.set_" + _label, lambda: ck_set('ITEM_SELECTOR_LAYER_CACHE_KEY', 'Constraint', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("ITEM_SELECTOR_LAYER_CACHE_KEY.Layer.set_" + _label, lambda: ck_set('ITEM_SELECTOR_LAYER_CACHE_KEY', 'Layer', _value))
call("FOOTPRINT_GEOMETRY_CACHE_DATA.members", lambda: sorted(m for m in dir(pcbnew.FOOTPRINT_GEOMETRY_CACHE_DATA) if not m.startswith("__")))
call("FOOTPRINT_GEOMETRY_CACHE_DATA.repr", lambda: repr(pcbnew.FOOTPRINT_GEOMETRY_CACHE_DATA()).split(" at ")[0])
call("FOOTPRINT_GEOMETRY_CACHE_DATA.thisown", lambda: pcbnew.FOOTPRINT_GEOMETRY_CACHE_DATA().thisown)
call("FOOTPRINT_GEOMETRY_CACHE_DATA.ctor_args", lambda: pcbnew.FOOTPRINT_GEOMETRY_CACHE_DATA(1))
call("FOOTPRINT_GEOMETRY_CACHE_DATA.ctor_copy", lambda: pcbnew.FOOTPRINT_GEOMETRY_CACHE_DATA(pcbnew.FOOTPRINT_GEOMETRY_CACHE_DATA()))
call("FOOTPRINT_GEOMETRY_CACHE_DATA.defaults", lambda: [ck_state(getattr(pcbnew.FOOTPRINT_GEOMETRY_CACHE_DATA(), name)) for name in ['bounding_box_timestamp', 'hull', 'hull_timestamp', 'text_excluded_bbox', 'text_excluded_bbox_timestamp']])
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("FOOTPRINT_GEOMETRY_CACHE_DATA.bounding_box.set_" + _label, lambda: ck_set('FOOTPRINT_GEOMETRY_CACHE_DATA', 'bounding_box', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("FOOTPRINT_GEOMETRY_CACHE_DATA.bounding_box_timestamp.set_" + _label, lambda: ck_set('FOOTPRINT_GEOMETRY_CACHE_DATA', 'bounding_box_timestamp', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("FOOTPRINT_GEOMETRY_CACHE_DATA.hull.set_" + _label, lambda: ck_set('FOOTPRINT_GEOMETRY_CACHE_DATA', 'hull', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("FOOTPRINT_GEOMETRY_CACHE_DATA.hull_timestamp.set_" + _label, lambda: ck_set('FOOTPRINT_GEOMETRY_CACHE_DATA', 'hull_timestamp', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("FOOTPRINT_GEOMETRY_CACHE_DATA.text_excluded_bbox.set_" + _label, lambda: ck_set('FOOTPRINT_GEOMETRY_CACHE_DATA', 'text_excluded_bbox', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("FOOTPRINT_GEOMETRY_CACHE_DATA.text_excluded_bbox_timestamp.set_" + _label, lambda: ck_set('FOOTPRINT_GEOMETRY_CACHE_DATA', 'text_excluded_bbox_timestamp', _value))
call("HOLE_INFO.members", lambda: sorted(m for m in dir(pcbnew.HOLE_INFO) if not m.startswith("__")))
call("HOLE_INFO.repr", lambda: repr(pcbnew.HOLE_INFO()).split(" at ")[0])
call("HOLE_INFO.thisown", lambda: pcbnew.HOLE_INFO().thisown)
call("HOLE_INFO.ctor_args", lambda: pcbnew.HOLE_INFO(1))
call("HOLE_INFO.ctor_copy", lambda: pcbnew.HOLE_INFO(pcbnew.HOLE_INFO()))
call("HOLE_INFO.defaults", lambda: [ck_state(getattr(pcbnew.HOLE_INFO(), name)) for name in ['m_BackPostMachining', 'm_BackPostMachiningAngle', 'm_BackPostMachiningDepth', 'm_BackPostMachiningSize', 'm_DrillEnd', 'm_DrillStart', 'm_FrontPostMachining', 'm_FrontPostMachiningAngle', 'm_FrontPostMachiningDepth', 'm_FrontPostMachiningSize', 'm_HoleAttribute', 'm_Hole_Bot_Covered', 'm_Hole_Bot_Plugged', 'm_Hole_Bot_Tented', 'm_Hole_Bottom_Layer', 'm_Hole_Capped', 'm_Hole_Diameter', 'm_Hole_Filled', 'm_Hole_NotPlated', 'm_Hole_Orient', 'm_Hole_Pos', 'm_Hole_Shape', 'm_Hole_Size', 'm_Hole_Top_Covered', 'm_Hole_Top_Layer', 'm_Hole_Top_Plugged', 'm_Hole_Top_Tented', 'm_IsBackdrill', 'm_ItemParent', 'm_StubLength', 'm_Tool_Reference']])
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_BackPostMachining.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_BackPostMachining', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_BackPostMachiningAngle.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_BackPostMachiningAngle', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_BackPostMachiningDepth.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_BackPostMachiningDepth', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_BackPostMachiningSize.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_BackPostMachiningSize', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_DrillEnd.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_DrillEnd', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_DrillStart.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_DrillStart', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_FrontPostMachining.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_FrontPostMachining', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_FrontPostMachiningAngle.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_FrontPostMachiningAngle', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_FrontPostMachiningDepth.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_FrontPostMachiningDepth', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_FrontPostMachiningSize.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_FrontPostMachiningSize', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_HoleAttribute.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_HoleAttribute', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_Hole_Bot_Covered.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_Hole_Bot_Covered', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_Hole_Bot_Plugged.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_Hole_Bot_Plugged', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_Hole_Bot_Tented.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_Hole_Bot_Tented', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_Hole_Bottom_Layer.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_Hole_Bottom_Layer', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_Hole_Capped.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_Hole_Capped', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_Hole_Diameter.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_Hole_Diameter', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_Hole_Filled.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_Hole_Filled', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_Hole_NotPlated.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_Hole_NotPlated', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_Hole_Orient.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_Hole_Orient', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_Hole_Pos.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_Hole_Pos', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_Hole_Shape.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_Hole_Shape', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_Hole_Size.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_Hole_Size', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_Hole_Top_Covered.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_Hole_Top_Covered', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_Hole_Top_Layer.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_Hole_Top_Layer', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_Hole_Top_Plugged.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_Hole_Top_Plugged', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_Hole_Top_Tented.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_Hole_Top_Tented', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_IsBackdrill.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_IsBackdrill', _value))
for _label, _value in (CK_ITEMS if True else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_ItemParent.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_ItemParent', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_StubLength.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_StubLength', _value))
for _label, _value in (CK_ITEMS if False else (CK_VALUES[:12] if False else CK_VALUES)):
    call("HOLE_INFO.m_Tool_Reference.set_" + _label, lambda: ck_set('HOLE_INFO', 'm_Tool_Reference', _value))

call("CACHE_KEYS.eq_default", lambda: [pcbnew.PTR_LAYER_CACHE_KEY() == pcbnew.PTR_LAYER_CACHE_KEY(), pcbnew.PTR_PTR_CACHE_KEY() == pcbnew.PTR_PTR_CACHE_KEY(), pcbnew.PTR_PTR_LAYER_CACHE_KEY() == pcbnew.PTR_PTR_LAYER_CACHE_KEY(), pcbnew.ITEM_FIELD_CACHE_KEY() == pcbnew.ITEM_FIELD_CACHE_KEY(), pcbnew.ITEM_SELECTOR_LAYER_CACHE_KEY() == pcbnew.ITEM_SELECTOR_LAYER_CACHE_KEY()])
call("CACHE_KEYS.ne_default", lambda: [pcbnew.PTR_LAYER_CACHE_KEY() != pcbnew.PTR_LAYER_CACHE_KEY(), pcbnew.ITEM_SELECTOR_LAYER_CACHE_KEY() != pcbnew.ITEM_SELECTOR_LAYER_CACHE_KEY()])


def ck_eq_layer():
    a, b = pcbnew.PTR_LAYER_CACHE_KEY(), pcbnew.PTR_LAYER_CACHE_KEY()
    a.Layer = 3
    first = [a == b, a != b]
    b.Layer = 3
    return first + [a == b, a != b]


call("CACHE_KEYS.eq_layer", ck_eq_layer)


def ck_eq_item():
    a, b = pcbnew.PTR_PTR_CACHE_KEY(), pcbnew.PTR_PTR_CACHE_KEY()
    a.A = CK_FOOTPRINT
    first = [a == b, a != b]
    b.A = CK_FOOTPRINT
    second = [a == b, a != b]
    b.B = board
    return first + second + [a == b, a != b]


call("CACHE_KEYS.eq_item", ck_eq_item)


def ck_eq_selector():
    a, b = pcbnew.ITEM_SELECTOR_LAYER_CACHE_KEY(), pcbnew.ITEM_SELECTOR_LAYER_CACHE_KEY()
    a.Selector = "x"
    first = [a == b]
    b.Selector = "x"
    second = [a == b]
    b.Constraint = 2
    return first + second + [a == b]


call("CACHE_KEYS.eq_selector", ck_eq_selector)
call("CACHE_KEYS.eq_other", lambda: [pcbnew.PTR_LAYER_CACHE_KEY() == 5, pcbnew.PTR_LAYER_CACHE_KEY() != 5, pcbnew.PTR_LAYER_CACHE_KEY() == pcbnew.PTR_PTR_CACHE_KEY()])
call("CACHE_KEYS.hash", lambda: hash(pcbnew.PTR_PTR_CACHE_KEY()))
call("CACHE_KEYS.hash_item", lambda: hash(pcbnew.ITEM_FIELD_CACHE_KEY()))
call("HOLE_INFO.eq", lambda: [pcbnew.HOLE_INFO() == pcbnew.HOLE_INFO(), pcbnew.HOLE_INFO() != pcbnew.HOLE_INFO(), pcbnew.HOLE_INFO() == 5])
call("HOLE_INFO.hash", lambda: type(hash(pcbnew.HOLE_INFO())).__name__)
call("FOOTPRINT_GEOMETRY_CACHE_DATA.eq", lambda: [pcbnew.FOOTPRINT_GEOMETRY_CACHE_DATA() == pcbnew.FOOTPRINT_GEOMETRY_CACHE_DATA()])
call("FOOTPRINT_GEOMETRY_CACHE_DATA.hash", lambda: type(hash(pcbnew.FOOTPRINT_GEOMETRY_CACHE_DATA())).__name__)
call("HOLE_INFO.stub_edges", lambda: [ck_set("HOLE_INFO", "m_StubLength", value) for value in (0, 2**31 - 1, -(2**31), 2**30)])


def ck_vector_alias():
    target = pcbnew.HOLE_INFO()
    vector = pcbnew.VECTOR2I(1, 2)
    target.m_Hole_Pos = vector
    vector.x = 9
    first = target.m_Hole_Pos.x
    target.m_Hole_Pos.x = 4
    return [first, target.m_Hole_Pos.x, vector.x]


call("HOLE_INFO.pos_alias", ck_vector_alias)


def ck_box_alias():
    target = pcbnew.FOOTPRINT_GEOMETRY_CACHE_DATA()
    box = pcbnew.BOX2I(pcbnew.VECTOR2I(1, 2), pcbnew.VECTOR2I(3, 4))
    target.bounding_box = box
    box.SetOrigin(pcbnew.VECTOR2I(9, 9))
    first = target.bounding_box.GetX()
    target.bounding_box.SetOrigin(pcbnew.VECTOR2I(7, 7))
    return [first, target.bounding_box.GetX(), box.GetX()]


call("FOOTPRINT_GEOMETRY_CACHE_DATA.box_alias", ck_box_alias)


def ck_angle_alias():
    target = pcbnew.HOLE_INFO()
    angle = pcbnew.EDA_ANGLE(270, pcbnew.DEGREES_T)
    target.m_Hole_Orient = angle
    angle.Normalize180()
    first = target.m_Hole_Orient.AsDegrees()
    target.m_Hole_Orient.Normalize180()
    return [first, target.m_Hole_Orient.AsDegrees(), angle.AsDegrees()]


call("HOLE_INFO.angle_alias", ck_angle_alias)


def ck_hull_alias():
    target = pcbnew.FOOTPRINT_GEOMETRY_CACHE_DATA()
    poly = pcbnew.SHAPE_POLY_SET()
    poly.NewOutline()
    target.hull = poly
    first = target.hull.OutlineCount()
    poly.NewOutline()
    return [first, target.hull.OutlineCount(), poly.OutlineCount(), target.hull is poly]


call("FOOTPRINT_GEOMETRY_CACHE_DATA.hull_alias", ck_hull_alias)
CK_GAL = pcbnew.GAL_SET
CK_GAL_IDS = [value for value in range(261, 1095) if value in set(getattr(pcbnew, name) for name in dir(pcbnew) if name.startswith("LAYER_") and isinstance(getattr(pcbnew, name), int))] + [262 + 7, 700, 1094]


def gal_ids(gal):
    return [value for value in CK_GAL_IDS if gal.Contains(value)]


call("GAL_SET.ctor", lambda: [type(CK_GAL()).__name__, gal_ids(CK_GAL())])
call("GAL_SET.ctor_args", lambda: CK_GAL(1))
call("GAL_SET.ctor_copy", lambda: gal_ids(CK_GAL(CK_GAL.DefaultVisible())))
call("GAL_SET.ctor_none", lambda: CK_GAL(None))
call("GAL_SET.ctor_wrong", lambda: CK_GAL(pcbnew.LSET()))
call("GAL_SET.set_all", lambda: gal_ids(CK_GAL().set()))
call("GAL_SET.set_type", lambda: type(CK_GAL().set()).__name__)
call("GAL_SET.set_shared", lambda: (lambda g: (g.set(270, True), gal_ids(g.set(272, False)), g.Contains(272))[1:])(CK_GAL().set()))
call("GAL_SET.set_position", lambda: gal_ids(CK_GAL().set(3)))
call("GAL_SET.set_position_false", lambda: gal_ids(CK_GAL().set().set(264, False)))
call("GAL_SET.set_position_one_arg_id", lambda: gal_ids(CK_GAL().set(pcbnew.LAYER_VIAS)))
call("GAL_SET.set_id_true", lambda: gal_ids(CK_GAL().set(pcbnew.LAYER_VIAS, True)))
call("GAL_SET.set_id_false", lambda: gal_ids(CK_GAL().set().set(pcbnew.LAYER_VIAS, False)))
call("GAL_SET.set_id_default", lambda: gal_ids(CK_GAL().set(pcbnew.LAYER_VIAS, False)))
call("GAL_SET.set_float", lambda: CK_GAL().set(1.5))
call("GAL_SET.set_text", lambda: CK_GAL().set("a"))
call("GAL_SET.set_flag_int", lambda: CK_GAL().set(pcbnew.LAYER_VIAS, 5))
call("GAL_SET.set_three", lambda: CK_GAL().set(1, True, 3))
call("GAL_SET.seq", lambda: [type(CK_GAL().Seq()).__name__, repr(CK_GAL().Seq()).split(" at ")[0]])
call("GAL_SET.seq_args", lambda: CK_GAL().Seq(1))
call("GAL_SET.default_visible", lambda: gal_ids(CK_GAL.DefaultVisible()))
call("GAL_SET.default_visible_instance", lambda: type(CK_GAL().DefaultVisible()).__name__)
call("GAL_SET.default_visible_fresh", lambda: (lambda g: (g.set(), gal_ids(CK_GAL.DefaultVisible()) == gal_ids(g))[1])(CK_GAL.DefaultVisible()))
call("GAL_SET.default_visible_args", lambda: CK_GAL.DefaultVisible(1))
call("GAL_SET.contains_all_ids", lambda: [CK_GAL.DefaultVisible().Contains(value) for value in CK_GAL_IDS])
call("GAL_SET.contains_noargs", lambda: CK_GAL().Contains())
call("GAL_SET.contains_text", lambda: CK_GAL().Contains("a"))
call("GAL_SET.contains_float", lambda: CK_GAL().Contains(1.5))
call("GAL_SET.eq", lambda: [CK_GAL() == CK_GAL(), CK_GAL().set() == CK_GAL().set()])
call("GAL_SET.hash", lambda: type(hash(CK_GAL())).__name__)
call("GAL_SET.members", lambda: sorted(m for m in dir(CK_GAL) if not m.startswith("__")))
call("GAL_SET.repr", lambda: repr(CK_GAL()).split(" at ")[0])
call("PLOT_PARAMS.new", lambda: type(pcbnew.PLOT_PARAMS()).__name__)
call("PLOT_PARAMS.new_args", lambda: pcbnew.PLOT_PARAMS(1))
call("PLOT_PARAMS.members", lambda: sorted(m for m in dir(pcbnew.PLOT_PARAMS) if not m.startswith("__")))
call("PLOT_PARAMS.text_mode", lambda: pcbnew.PLOT_PARAMS().GetTextMode())
call("PLOT_PARAMS.text_mode_args", lambda: pcbnew.PLOT_PARAMS().GetTextMode(1))
call("PLOT_PARAMS.text_mode_class", lambda: pcbnew.PLOT_PARAMS.GetTextMode(pcbnew.PLOT_PARAMS()))
call("PLOT_PARAMS.text_mode_type", lambda: type(pcbnew.PLOT_PARAMS().GetTextMode()).__name__)
call("PLOT_PARAMS.eq", lambda: pcbnew.PLOT_PARAMS() == pcbnew.PLOT_PARAMS())
call("PLOT_PARAMS.repr", lambda: repr(pcbnew.PLOT_PARAMS()).split(" at ")[0])

def sr_file(name, data):
    path = os.path.join(RD_DIR, "sr_" + name)
    with open(path, "wb") as handle:
        handle.write(data)
    return path


for _label, _data in (("plain", b"hello\nworld\n"), ("crlf", b"hello\r\nworld\r\n"), ("crcrlf", b"a\r\r\nb\r\r\n"), ("lone_cr", b"a\rb\n"), ("utf8", "éü\n".encode()), ("bom", b"\xef\xbb\xbfabc\n"), ("cp1252", b"caf\xe9\n"), ("utf16", "ab\n".encode("utf-16-le")), ("utf16_crlf", "a\r\nb".encode("utf-16-le")), ("one_byte", b"a"), ("two_bytes", b"ab"), ("newline_only", b"\n"), ("nul", b"a\x00b\n"), ("tab", b"a\tb\n"), ("long", b"x" * 100000 + b"\n"), ("ctrl_z", b"abc\x1adef\n")):
    call("SafeReadFile." + _label, lambda: [type(pcbnew.SafeReadFile(sr_file(_label, _data), "r")).__name__, pcbnew.SafeReadFile(sr_file(_label, _data), "r")])
call("SafeReadFile.mode_ignored", lambda: [pcbnew.SafeReadFile(sr_file("plain", b"x\r\ny"), mode) for mode in ("r", "rb", "rt", "w", "zz", "")])
call("SafeReadFile.noargs", lambda: pcbnew.SafeReadFile())
call("SafeReadFile.one_arg", lambda: pcbnew.SafeReadFile(sr_file("plain", b"x")))
call("SafeReadFile.three_args", lambda: pcbnew.SafeReadFile(sr_file("plain", b"x"), "r", 1))
call("SafeReadFile.mode_none", lambda: pcbnew.SafeReadFile(sr_file("plain", b"x"), None))
call("SafeReadFile.mode_int", lambda: pcbnew.SafeReadFile(sr_file("plain", b"x"), 5))
call("BOX2ISafe.vectors", lambda: pcbnew.BOX2ISafe(pcbnew.VECTOR2I(1, 2), pcbnew.VECTOR2I(3, 4)))
call("BOX2ISafe.noargs", lambda: pcbnew.BOX2ISafe())
call("BOX2ISafe.one", lambda: pcbnew.BOX2ISafe(5))
call("UpdateUserInterface.call", lambda: pcbnew.UpdateUserInterface())
call("UpdateUserInterface.args", lambda: pcbnew.UpdateUserInterface(1))
call("swig.repr_int", lambda: pcbnew._swig_repr(5))
call("swig.repr_str", lambda: pcbnew._swig_repr("a"))
call("swig.repr_list", lambda: pcbnew._swig_repr([]))
call("swig.add_metaclass", lambda: callable(pcbnew._swig_add_metaclass(type)))
call("swig.add_metaclass_use", lambda: (lambda cls: [cls.__name__, type(cls).__name__])(pcbnew._swig_add_metaclass(type)(type("Sample", (), {"x": 1}))))
call("swig.nondyn_instance_callable", lambda: callable(pcbnew._swig_setattr_nondynamic_instance_variable(object.__setattr__)))
call("swig.nondyn_class_callable", lambda: callable(pcbnew._swig_setattr_nondynamic_class_variable(type.__setattr__)))
call("swig.nondyn_class_new_attr", lambda: pcbnew._swig_setattr_nondynamic_class_variable(type.__setattr__)(type("Sample", (), {"x": 1}), "y", 2))
call("swig.nondyn_class_old_attr", lambda: (lambda cls: (pcbnew._swig_setattr_nondynamic_class_variable(type.__setattr__)(cls, "x", 2), cls.x)[1])(type("Sample", (), {"x": 1})))
call("swig.nondyn_class_property", lambda: pcbnew._swig_setattr_nondynamic_class_variable(type.__setattr__)(type("Sample", (), {"x": 1}), "x", property(lambda self: 1)))
call("swig.nondyn_instance_new_attr", lambda: pcbnew._swig_setattr_nondynamic_instance_variable(object.__setattr__)(type("Sample", (), {})(), "y", 2))
call("swig.nondyn_instance_property", lambda: (lambda obj: (pcbnew._swig_setattr_nondynamic_instance_variable(object.__setattr__)(obj, "x", 5), obj._x)[1])(type("Sample", (), {"x": property(lambda self: self._x, lambda self, value: setattr(self, "_x", value)), "_x": 0})()))
call("swig.meta_mro", lambda: [base.__name__ for base in pcbnew._SwigNonDynamicMeta.__mro__])

SHV = pcbnew.VECTOR2I
SHA = pcbnew.EDA_ANGLE
SHR = pcbnew.SHAPE_RECT
SHC = pcbnew.SHAPE_CIRCLE
SHS = pcbnew.SHAPE_SEGMENT
SH_RECTS = [lambda: SHR(), lambda: SHR(1, 2, 3, 4), lambda: SHR(-50, -20, 100, 40), lambda: SHR(0, 0, 100, 50), lambda: SHR(10, 10, 0, 0), lambda: SHR(5, 5, -3, -3), lambda: SHR(1000000, 2000000, 3000000, 1500000)]
SH_CIRCLES = [lambda: SHC(), lambda: SHC(SHV(10, 20), 5), lambda: SHC(SHV(150, 25), 30), lambda: SHC(SHV(0, 0), 100), lambda: SHC(SHV(-5, -5), 0), lambda: SHC(SHV(50, 25), 5)]
SH_SEGS = [lambda: SHS(), lambda: SHS(SHV(0, 0), SHV(100, 0), 10), lambda: SHS(SHV(0, 100), SHV(100, 100), 20), lambda: SHS(SHV(10, 10), SHV(20, 20), 4), lambda: SHS(SHV(0, 0), SHV(0, 0), 8), lambda: SHS(SHV(0, 0), SHV(30, 40), 0), lambda: SHS(SHV(100, 100), SHV(0, 0), 6)]
SH_POINTS = [SHV(0, 0), SHV(5, 5), SHV(50, 25), SHV(200, 200), SHV(-10, -10), SHV(100, 50), SHV(101, 50), SHV(1, 1), SHV(150, 25), SHV(180, 25), SHV(50, 100), SHV(50, 111)]
SH_ANGLES = [0, 90, 180, 270, -90, 45, 33.3, 450, 720.5, 1]
SH_CENTERS = [SHV(0, 0), SHV(10, 10), SHV(-30, 70)]

def sh_state(s):
    box = s.BBox()
    box10 = s.BBox(10)
    return [type(s).__name__, s.Type(), s.TypeName(), s.Format(), s.Format(False), s.GetStart().x, s.GetStart().y, s.GetEnd().x, s.GetEnd().y, s.GetWidth(), s.IsNull(), s.IsSolid(), s.Centre().x, s.Centre().y, s.HasIndexableSubshapes(), s.GetIndexableSubshapeCount(), [box.GetX(), box.GetY(), box.GetWidth(), box.GetHeight()], [box10.GetX(), box10.GetY(), box10.GetWidth(), box10.GetHeight()]]

def sh_pool():
    return [("R%d" % i, make) for i, make in enumerate(SH_RECTS)] + [("C%d" % i, make) for i, make in enumerate(SH_CIRCLES)] + [("S%d" % i, make) for i, make in enumerate(SH_SEGS)]

def sh_loc(a, b, clearance):
    loc = SHV()
    res = a.Collide(b, clearance, None, loc)
    return [res, loc.x, loc.y]

def sh_mtv(a, b, clearance):
    mtv = SHV(-999, -999)
    res = a.Collide(b, clearance, mtv)
    return [res, mtv.x, mtv.y]

def sh_nearest(a, b):
    p, q = SHV(-7, -7), SHV(-8, -8)
    res = a.NearestPoints(b, p, q)
    return [res, p.x, p.y, q.x, q.y]

for name, make in sh_pool():
    call("shape.state." + name, lambda: sh_state(make()))
    for deg in SH_ANGLES:
        for ci, center in enumerate(SH_CENTERS):
            call("shape.rotate.%s.%s.%d" % (name, deg, ci), lambda: (lambda s: (s.Rotate(SHA(deg), center), sh_state(s))[1])(make()))
        call("shape.rotate_origin.%s.%s" % (name, deg), lambda: (lambda s: (s.Rotate(SHA(deg)), sh_state(s))[1])(make()))
    call("shape.move." + name, lambda: (lambda s: (s.Move(SHV(7, -9)), sh_state(s))[1])(make()))
    call("shape.clone." + name, lambda: (lambda c: [type(c).__name__, c.Format(), c.Type(), hasattr(c, "GetRadius"), hasattr(c, "Move")])(make().Clone()))
    call("shape.cast." + name, lambda: type(make().Cast()).__name__)
    call("shape.setwidth." + name, lambda: (lambda s: (s.SetWidth(9), s.GetWidth(), s.Format())[1:])(make()))
    call("shape.setwidth_bad." + name, lambda: make().SetWidth("a"))
    for clearance in (-3, 0, 3, 100):
        call("shape.bbox.%s.%d" % (name, clearance), lambda: (lambda b: [b.GetX(), b.GetY(), b.GetWidth(), b.GetHeight()])(make().BBox(clearance)))
    call("shape.bbox_bad." + name, lambda: make().BBox("a"))
    if name.startswith("S"):
        continue
    call("shape.distance." + name, lambda: [[make().Distance(p), make().SquaredDistance(p), make().SquaredDistance(p, True), make().PointInside(p), make().PointInside(p, 3), make().PointInside(p, 0, True)] for p in SH_POINTS])
    for err in (1, 10, 1000):
        for loc in (pcbnew.ERROR_INSIDE, pcbnew.ERROR_OUTSIDE):
            call("shape.polygon.%s.%d.%d" % (name, err, loc), lambda: (lambda p: (make().TransformToPolygon(p, err, loc), p.OutlineCount(), [(p.Outline(i).PointCount(), [(p.Outline(i).CPoint(j).x, p.Outline(i).CPoint(j).y) for j in range(p.Outline(i).PointCount())]) for i in range(p.OutlineCount())])[1:])(pcbnew.SHAPE_POLY_SET()))

for name, make in sh_pool():
    call("shape.collide_point." + name, lambda: [[make().Collide(p, c) for c in (0, 2)] for p in SH_POINTS] if name.startswith("S") else None)

SH_SEG_ARGS = [pcbnew.SEG(-10, 25, 10, 25), pcbnew.SEG(-10, 25, -5, 25), pcbnew.SEG(-10, 60, 150, 60), pcbnew.SEG(10, 10, 20, 20), pcbnew.SEG(0, 25, 100, 25), pcbnew.SEG(0, 25, 200, 25), pcbnew.SEG(0, 0, 100, 0), pcbnew.SEG(5, 5, 5, 5), pcbnew.SEG(0, 140, 100, 140)]
for name, make in sh_pool():
    for si, seg in enumerate(SH_SEG_ARGS):
        for clearance in (0, 6, 30):
            call("shape.collide_seg2.%s.%d.%d" % (name, si, clearance), lambda: [make().Collide(seg, clearance), sh_loc(make(), seg, clearance)])
    for pi, point in enumerate(SH_POINTS):
        for clearance in (0, 2, 30):
            call("shape.collide_pt2.%s.%d.%d" % (name, pi, clearance), lambda: [make().Collide(point, clearance), sh_loc(make(), point, clearance)] if name.startswith("S") else make().Collide(point, clearance))

for name_a, make_a in sh_pool():
    for name_b, make_b in sh_pool():
        if name_a.startswith("C"):
            call("shape.collide_cx.%s.%s" % (name_a, name_b), lambda: make_a().Collide(make_b(), 0))
            continue
        for clearance in (0, 5, 40):
            call("shape.collide.%s.%s.%d" % (name_a, name_b, clearance), lambda: [make_a().Collide(make_b(), clearance), sh_loc(make_a(), make_b(), clearance)])
        call("shape.clearance.%s.%s" % (name_a, name_b), lambda: make_a().GetClearance(make_b()))
        call("shape.nearest.%s.%s" % (name_a, name_b), lambda: sh_nearest(make_a(), make_b()))
        if (name_a.startswith("R") or name_a.startswith("S")) and name_b.startswith("C") and not name_a.startswith("RR"):
            for clearance in (0, 5, 40):
                call("shape.mtv.%s.%s.%d" % (name_a, name_b, clearance), lambda: sh_mtv(make_a(), make_b(), clearance))

for name, make in [(n, m) for n, m in sh_pool() if n.startswith("C")]:
    for name_b, make_b in sh_pool():
        call("shape.nearest_c.%s.%s" % (name, name_b), lambda: sh_nearest(make(), make_b()))
        call("shape.clearance_c.%s.%s" % (name, name_b), lambda: make().GetClearance(make_b()))

SH_CHAINS = {}
def sh_chain(points, closed):
    chain = pcbnew.SHAPE_LINE_CHAIN()
    for x, y in points:
        chain.Append(x, y)
    chain.SetClosed(closed)
    return chain
SH_CHAIN_SPECS = [("tri", [(0, 0), (100, 0), (50, 80)], True), ("open", [(0, 0), (100, 0), (100, 100)], False), ("quad", [(20, 20), (60, 20), (60, 60), (20, 60)], True), ("far", [(500, 500), (600, 500), (600, 600)], True), ("dup", [(0, 0), (0, 0), (10, 10)], False)]
for name, make in sh_pool():
    for cname, points, closed in SH_CHAIN_SPECS:
        for clearance in (0, 5, 40):
            call("shape.chain_collide.%s.%s.%d" % (name, cname, clearance), lambda: [make().Collide(sh_chain(points, closed), clearance), sh_loc(make(), sh_chain(points, closed), clearance)])
        call("shape.chain_nearest.%s.%s" % (name, cname), lambda: sh_nearest(make(), sh_chain(points, closed)))
        call("shape.chain_clearance.%s.%s" % (name, cname), lambda: make().GetClearance(sh_chain(points, closed)))
for cname, points, closed in SH_CHAIN_SPECS:
    call("shape.chain_state." + cname, lambda: [sh_chain(points, closed).PointCount(), sh_chain(points, closed).IsClosed(), [sh_chain(points, closed).CPoint(i).x for i in range(sh_chain(points, closed).PointCount())]])

call("shape.rect_ctor", lambda: [sh_state(SHR(pcbnew.BOX2I(SHV(1, 2), SHV(3, 4)))), sh_state(SHR(SHV(1, 2), 3, 4)), sh_state(SHR(SHV(1, 2), SHV(5, 7))), sh_state(SHR(SHR(1, 2, 3, 4)))])
for label, factory in (("float", lambda: SHR(1.5, 2, 3, 4)), ("big", lambda: SHR(1, 2, 2 ** 31, 4)), ("none", lambda: SHR(None)), ("two", lambda: SHR(1, 2)), ("three", lambda: SHR(1, 2, 3)), ("str", lambda: SHR("a")), ("five", lambda: SHR(1, 2, 3, 4, 5)), ("neg_big", lambda: SHR(-2 ** 31 - 1, 2, 3, 4)), ("bool", lambda: sh_state(SHR(True, False, True, True)))):
    call("shape.rect_ctor_" + label, factory)
call("shape.circle_ctor", lambda: [sh_state(SHC(SHV(10, 20), 5)), sh_state(SHC(SHC(SHV(10, 20), 5))), sh_state(SHC(SHV(10, 20), -5))])
for label, factory in (("one", lambda: SHC(SHV(1, 2))), ("float", lambda: SHC(SHV(1, 2), 1.5)), ("tuple", lambda: SHC((1, 2), 3)), ("three", lambda: SHC(SHV(1, 2), 3, 4)), ("none", lambda: SHC(None)), ("big", lambda: SHC(SHV(1, 2), 2 ** 31))):
    call("shape.circle_ctor_" + label, factory)
call("shape.segment_ctor", lambda: [sh_state(SHS(SHV(1, 2), SHV(10, 20), 4)), sh_state(SHS(SHV(1, 2), SHV(10, 20))), sh_state(SHS(pcbnew.SEG(1, 2, 10, 20), 4)), sh_state(SHS(pcbnew.SEG(1, 2, 10, 20)))])
for label, factory in (("one", lambda: SHS(SHV(1, 2))), ("float", lambda: SHS(SHV(1, 2), SHV(3, 4), 1.5)), ("four", lambda: SHS(SHV(1, 2), SHV(3, 4), 5, 6)), ("none", lambda: SHS(None)), ("seg_three", lambda: SHS(pcbnew.SEG(1, 2, 3, 4), 5, 6))):
    call("shape.segment_ctor_" + label, factory)

call("shape.rect_members", lambda: [[(lambda r: [r.GetPosition().x, r.GetPosition().y, r.GetSize().x, r.GetSize().y, r.GetWidth(), r.GetHeight(), r.GetRadius(), r.Diagonal(), r.MajorDimension(), r.MinorDimension()])(make()) for make in SH_RECTS]])
for off in (-60, -5, 0, 5, 1000):
    call("shape.rect_inflated.%d" % off, lambda: [[(lambda r: [r.Format(), type(r).__name__])(make().GetInflated(off)) for make in SH_RECTS]])
call("shape.rect_inflated_radius", lambda: (lambda r: (r.SetRadius(3), r.GetInflated(5).GetRadius(), r.GetInflated(5).Format())[1:])(SHR(1, 2, 30, 40)))
call("shape.rect_inflated_bad", lambda: SHR().GetInflated("a"))
call("shape.rect_setradius", lambda: [(lambda r: (r.SetRadius(v), r.GetRadius(), r.Format())[1:])(SHR(1, 2, 30, 40)) for v in (0, 7, -3)])
call("shape.rect_setradius_bad", lambda: SHR().SetRadius(1.5))
call("shape.rect_normalize", lambda: [(lambda r: (r.Normalize(), r.Format())[1])(SHR(x, y, w, h)) for x, y, w, h in ((10, 20, -3, -4), (10, 20, 3, -4), (10, 20, -3, 4), (10, 20, 3, 4))])
call("shape.rect_outline", lambda: [(lambda o: [type(o).__name__, o.PointCount(), [(o.CPoint(i).x, o.CPoint(i).y) for i in range(o.PointCount())], o.IsClosed()])(make().Outline()) for make in SH_RECTS])
call("shape.rect_radius_ops", lambda: (lambda r: (r.SetRadius(5), r.Move(SHV(1, 1)), r.Rotate(SHA(90)), r.Format())[3])(SHR(1, 2, 30, 40)))

call("shape.circle_members", lambda: [[(lambda c: [c.GetCenter().x, c.GetCenter().y, c.GetRadius(), type(c.GetCircle()).__name__])(make()) for make in SH_CIRCLES]])
call("shape.circle_set", lambda: (lambda c: (c.SetRadius(9), c.SetCenter(SHV(1, 1)), sh_state(c))[2])(SHC(SHV(10, 20), 5)))
call("shape.circle_set_bad", lambda: SHC().SetCenter(5))
call("shape.circle_set_bad2", lambda: SHC().SetRadius("a"))

call("shape.segment_members", lambda: [[(lambda s: [s.GetSeg().A.x, s.GetSeg().B.y, s.GetTotalLength(), s.GetCenter().x, s.GetCenter().y, s.GetAngle().AsDegrees(), s.Is45Degree(), s.Is45Degree(SHA(2)), s.Is45Degree(SHA(0)), s.Is45Degree(SHA(30)), s.Is45Degree(SHA(-1))])(make()) for make in SH_SEGS]])
call("shape.segment_is45", lambda: [SHS(SHV(0, 0), SHV(x, y), 1).Is45Degree() for x, y in ((10, 0), (0, 10), (10, 10), (10, -10), (-10, 10), (-10, -10), (10, 3), (10, 5), (10, 9), (10, 11), (3, 10), (100, 99), (100, 101), (-10, 0), (0, -10))])
call("shape.segment_setseg", lambda: (lambda s: (s.SetSeg(pcbnew.SEG(5, 5, 6, 6)), sh_state(s))[1])(SHS(SHV(0, 0), SHV(1, 1), 4)))
call("shape.segment_setseg_bad", lambda: SHS().SetSeg(5))
call("shape.segment_alias", lambda: (lambda s: (s.GetSeg().A.__setattr__("x", 77), s.Format())[1])(SHS(SHV(0, 0), SHV(1, 1), 4)))
call("shape.segment_alias2", lambda: (lambda s: (lambda g: (s.Move(SHV(5, 5)), g.A.x, g.B.y)[1:])(s.GetSeg()))(SHS(SHV(0, 0), SHV(1, 1), 4)))
for size, center, deg in (((100, 40), (50, 50), 30), ((40, 100), (50, 50), 0), ((40, 40), (50, 50), 45), ((100, 40), (0, 0), 90), ((0, 0), (0, 0), 0), ((101, 40), (3, 3), 12.5), ((40, 100), (50, 50), 270)):
    call("shape.segment_bysize.%s.%s.%s" % (size, center, deg), lambda: sh_state(SHS.BySizeAndCenter(SHV(*size), SHV(*center), SHA(deg))))
call("shape.segment_bysize_inst", lambda: sh_state(SHS().BySizeAndCenter(SHV(100, 40), SHV(50, 50), SHA(30))))
call("shape.segment_bysize_bad", lambda: SHS.BySizeAndCenter(1, 2, 3))

call("shape.base_new", lambda: pcbnew.SHAPE())
call("shape.base_types", lambda: [sh_state(pcbnew.SHAPE_BASE(k)) if False else (pcbnew.SHAPE_BASE(k).Type(), pcbnew.SHAPE_BASE(k).TypeName(), pcbnew.SHAPE_BASE(k).HasIndexableSubshapes(), pcbnew.SHAPE_BASE(k).GetIndexableSubshapeCount()) for k in range(-1, 11)])
call("shape.base_new0", lambda: pcbnew.SHAPE_BASE())
call("shape.base_new_bad", lambda: pcbnew.SHAPE_BASE("a"))
call("shape.min_precision", lambda: [pcbnew.SHAPE.MIN_PRECISION_IU, SHR.MIN_PRECISION_IU, SHR().MIN_PRECISION_IU])
call("shape.thisown", lambda: [SHR().thisown, SHC().thisown, SHS().thisown])
call("shape.collide_bad", lambda: [SHR().Collide(5, 0), SHR().Collide("a")])
call("shape.collide_noargs", lambda: SHR().Collide())
call("shape.collide_rect_point", lambda: SHR().Collide(SHV(1, 1)))
call("shape.collide_circle_point", lambda: SHC().Collide(SHV(1, 1)))
call("shape.collide_circle_shape", lambda: SHC().Collide(SHC(), 0))
call("shape.collide_actual_int", lambda: SHR().Collide(SHC(), 0, 5))
call("shape.collide_loc_bad", lambda: SHR().Collide(SHC(), 0, None, 5))
call("shape.collide_clear_bad", lambda: SHR().Collide(SHC(), "a"))
call("shape.collide_clear_float", lambda: SHR().Collide(SHC(), 1.5))
call("shape.collide_toomany", lambda: SHR().Collide(SHC(), 0, None, SHV(), 5))
call("shape.nearest_bad", lambda: SHR().NearestPoints(5, SHV(), SHV()))
call("shape.nearest_bad2", lambda: SHR().NearestPoints(SHC(), 5, SHV()))
call("shape.nearest_bad3", lambda: SHR().NearestPoints(SHC(), SHV(), 5))
call("shape.distance_bad", lambda: SHR().Distance(5))
call("shape.inside_bad", lambda: SHR().PointInside(5))
call("shape.parse", lambda: SHR().Parse(None))
call("shape.getindexable", lambda: SHR().GetIndexableSubshapes([]))
call("shape.format_bad", lambda: SHR().Format("a"))
call("shape.format_false", lambda: [SHR().Format(False), SHR().Format(0), SHC().Format(0), SHS().Format(0)])
call("shape.rotate_bad", lambda: [SHR().Rotate(90)])
call("shape.rotate_noargs", lambda: SHR().Rotate())
call("shape.rotate_badcenter", lambda: SHR().Rotate(SHA(90), 5))
call("shape.move_bad", lambda: SHR().Move(5))
call("shape.move_noargs", lambda: SHR().Move())
call("shape.dir", lambda: [sorted(n for n in dir(cls) if not n.startswith("_")) for cls in (pcbnew.SHAPE_BASE, pcbnew.SHAPE, SHR, SHC, SHS)])
call("shape.casts", lambda: [[type(getattr(pcbnew, "Cast_to_" + n)(make())).__name__ for n in ("SHAPE_RECT", "SHAPE_CIRCLE", "SHAPE_SEGMENT")] for make in (lambda: SHR(), lambda: SHC(), lambda: SHS())])
call("shape.eq", lambda: [SHR() == SHR(), SHC() == SHC(), (lambda r: r == r)(SHR())])

LSL = pcbnew.LSET
LSL_MKBITS = [pcbnew.F_Cu, pcbnew.In1_Cu, pcbnew.In2_Cu, pcbnew.B_Cu, pcbnew.F_SilkS, pcbnew.B_SilkS, pcbnew.F_Mask, pcbnew.Edge_Cuts, pcbnew.User_1, pcbnew.User_2, pcbnew.F_Fab, pcbnew.B_CrtYd]

def lsl_from(bits):
    s = LSL()
    s.ParseHex(format(sum(1 << b for b in bits), "x"))
    return s

def lsl_st(s):
    return [s.FmtHex(), list(s.Seq())]

def lsl_mk():
    return lsl_from(LSL_MKBITS)

for name in ("AllBoardTechMask", "AllNonCuMask", "AllTechMask", "BackAssembly", "BackBoardTechMask", "BackMask", "BackTechMask", "FrontAssembly", "FrontBoardTechMask", "FrontMask", "FrontTechMask", "PhysicalLayersMask", "SideSpecificMask", "UserMask", "AllCuMask", "AllLayersMask", "ExternalCuMask", "InternalCuMask"):
    call("lset.static." + name, lambda: [lsl_st(getattr(LSL, name)()), type(getattr(LSL, name)()).__name__, getattr(LSL, name)() is getattr(LSL, name)()])
    call("lset.static_inst." + name, lambda: lsl_st(getattr(lsl_mk(), name)()))
    call("lset.static_args." + name, lambda: getattr(LSL, name)(1))
for count in (0, 1, 2, 3, 4, 5, 6, 30, 31, 32, 33, -1):
    call("lset.allcu.%d" % count, lambda: lsl_st(LSL.AllCuMask(count)))
for count in (0, 1, 5, 45, 46, 60, 100, -1):
    call("lset.userdefined.%d" % count, lambda: lsl_st(LSL.UserDefinedLayersMask(count)))
call("lset.userdefined.default", lambda: lsl_st(LSL.UserDefinedLayersMask()))
call("lset.userdefined.float", lambda: LSL.UserDefinedLayersMask(1.5))
call("lset.mk", lambda: lsl_st(lsl_mk()))
call("lset.clear_copper", lambda: (lambda s: (s.ClearCopperLayers(), lsl_st(s))[1])(lsl_mk()))
call("lset.clear_copper_ret", lambda: (lambda s: (type(s.ClearCopperLayers()).__name__, s.ClearCopperLayers() is s))(lsl_mk()))
call("lset.clear_noncopper", lambda: (lambda s: (s.ClearNonCopperLayers(), lsl_st(s))[1])(lsl_mk()))
call("lset.clear_user", lambda: (lambda s: (s.ClearUserDefinedLayers(), lsl_st(s))[1])(lsl_mk()))
for count in (0, 2, 4, 6, 8, 32, -1, 60):
    call("lset.flip.%d" % count, lambda: (lambda s: (s.FlipStandardLayers(count), lsl_st(s))[1])(lsl_mk()))
call("lset.flip.default", lambda: (lambda s: (s.FlipStandardLayers(), lsl_st(s))[1])(lsl_mk()))
call("lset.flip.ret", lambda: (lambda s: s.FlipStandardLayers() is s)(lsl_mk()))
call("lset.flip.all", lambda: (lambda s: (s.FlipStandardLayers(32), lsl_st(s))[1])(LSL.AllLayersMask()))
call("lset.flip.inner", lambda: (lambda s: (s.FlipStandardLayers(6), lsl_st(s))[1])(lsl_from([pcbnew.In1_Cu, pcbnew.In3_Cu, pcbnew.F_Cu, pcbnew.User_1])))
call("lset.extract", lambda: [LSL().ExtractLayer(), lsl_from([pcbnew.F_Cu]).ExtractLayer(), lsl_from([pcbnew.User_5]).ExtractLayer(), lsl_from([pcbnew.F_Cu, pcbnew.B_Cu]).ExtractLayer(), type(lsl_from([pcbnew.F_Cu]).ExtractLayer()).__name__])
for a, b, c in ((0, 2, 0), (0, 2, 4), (2, 0, 1), (4, 8, 6), (4, 8, 10), (4, 8, 7), (4, 2, 6), (0, 2, 5), (5, 8, 6), (-1, 2, 1), (2, 2, 2), (8, 4, 6), (4, 2, 62), (0, 2, 63), (4, 2, 100), (4, 2, 1000000)):
    call("lset.isbetween.%d.%d.%d" % (a, b, c), lambda: LSL.IsBetween(a, b, c))
call("lset.isbetween.inst", lambda: lsl_mk().IsBetween(0, 2, 4))
call("lset.isbetween.str", lambda: LSL.IsBetween("a", 2, 4))
call("lset.isbetween.few", lambda: LSL.IsBetween(0, 2))
for a, b, c in ((0, 2, 4), (0, 4, 4), (4, 0, 4), (4, 8, 4), (4, 8, 6), (2, 4, 4), (2, 4, 6), (2, 2, 2), (4, 4, 6), (0, 0, 2)):
    call("lset.layercount.%d.%d.%d" % (a, b, c), lambda: LSL.LayerCount(a, b, c))
call("lset.fmtbin", lambda: [lsl_mk().FmtBin(), LSL().FmtBin(), LSL.AllLayersMask().FmtBin()])
call("lset.fmt_types", lambda: [type(lsl_mk().FmtBin()).__name__, type(lsl_mk().FmtHex()).__name__])
for text in ("0", "1", "ff", "FF", "xyz", "", " 1", "1 ", "0x1", "1_2", "1_00000000", "00000000_00000000_00000000_00000000", "000000000000000000000000000000000", "1f", "fffffffff", "_", "1__2", "g", "00000001_0000000f", "0000000f_00000000_00000000_ffffffff"):
    call("lset.parsehex." + text.replace(" ", "SP"), lambda: (lambda s: [s.ParseHex(text), lsl_st(s)])(LSL()))
call("lset.parsehex.nonempty", lambda: (lambda s: [s.ParseHex("1"), lsl_st(s)])(lsl_mk()))
call("lset.parsehex.type", lambda: type(LSL().ParseHex("1")).__name__)
call("lset.parsehex.bad", lambda: LSL().ParseHex(5))
call("lset.parsehex.none", lambda: LSL().ParseHex(None))
call("lset.parsehex.noargs", lambda: LSL().ParseHex())
call("lset.runonlayers.py", lambda: lsl_mk().RunOnLayers(lambda layer: None))
call("lset.runonlayers.none", lambda: lsl_mk().RunOnLayers(None))
call("lset.runonlayers.noargs", lambda: lsl_mk().RunOnLayers())
call("lset.runonlayers.int", lambda: lsl_mk().RunOnLayers(5))
for method in ("addLayer", "removeLayer"):
    for layer in (0, 2, 4, 5, 127, 128, 1000, "a", None):
        call("lset.%s.%s" % (method, layer), lambda: (lambda s: (type(getattr(s, method)(layer)).__name__, getattr(s, method)(layer) is s, lsl_st(s)))(lsl_mk()))
for method in ("addLayerSet", "removeLayerSet"):
    call("lset.%s.all" % method, lambda: (lambda s: (getattr(s, method)(LSL.AllCuMask()) is s, lsl_st(s)))(lsl_mk()))
    call("lset.%s.none" % method, lambda: getattr(lsl_mk(), method)(None))
    call("lset.%s.int" % method, lambda: getattr(lsl_mk(), method)(5))
    call("lset.%s.self" % method, lambda: (lambda s: (getattr(s, method)(s), lsl_st(s)))(lsl_mk()))
for method in ("AddLayer", "RemoveLayer"):
    for layer in (0, 4, 127, 128, "a"):
        call("lset.%s.%s" % (method, layer), lambda: (lambda s: (type(getattr(s, method)(layer)).__name__, lsl_st(s)))(lsl_mk()))
for method in ("AddLayerSet", "RemoveLayerSet"):
    call("lset.%s.all" % method, lambda: (lambda s: (type(getattr(s, method)(LSL.AllCuMask())).__name__, lsl_st(s)))(lsl_mk()))
call("lset.ctor.empty", lambda: lsl_st(LSL()))
call("lset.ctor.base_set", lambda: LSL(pcbnew.BASE_SET()))
call("lset.ctor.list_str", lambda: LSL(["a"]))
call("lset.ctor.lset", lambda: lsl_st(LSL(LSL.AllCuMask())))
call("lset.ctor.lseq", lambda: lsl_st(LSL(pcbnew.LSEQ())))
call("lset.ctor.vec", lambda: (lambda v: (v.push_back(3), v.push_back(5), lsl_st(LSL(v)))[2])(pcbnew.base_seqVect()))
call("lset.ctor.int", lambda: LSL(5))
call("lset.ctor.none", lambda: LSL(None))
call("lset.ctor.str", lambda: LSL("a"))
call("lset.ctor.two", lambda: LSL(1, 2))
call("lset.hash", lambda: [type(hash(LSL())).__name__, hash(LSL()) == hash(LSL())])
call("lset.eq", lambda: [LSL() == LSL(), LSL() == lsl_mk(), lsl_mk() == lsl_mk(), LSL() != LSL(), LSL() == 5, LSL() == None])
call("lset.lt", lambda: [LSL() < LSL(), LSL() < lsl_mk(), lsl_mk() < LSL()])
call("lset.le", lambda: LSL() <= LSL())
call("lset.and", lambda: LSL() & LSL())
call("lset.or", lambda: LSL() | LSL())
call("lset.len", lambda: len(LSL()))
call("lset.iter", lambda: list(LSL()))
call("lset.bool", lambda: bool(LSL()))
call("lset.count", lambda: LSL().count())
call("lset.thisown", lambda: LSL().thisown)
call("lset.seq_arg", lambda: list(lsl_mk().Seq(pcbnew.LSEQ())))
call("lset.seq_arg_list", lambda: list(lsl_mk().Seq([pcbnew.F_Cu])))
call("lset.seq_arg_none", lambda: lsl_mk().Seq(None))
for sel in (None, -1, 0, 2, 4, 5, 6, 40, 63, 127, 128, "a"):
    call("lset.top2bottom.%s" % sel, lambda: list(lsl_mk().SeqStackupTop2Bottom(sel)) if sel is not None else list(lsl_mk().SeqStackupTop2Bottom()))
call("lset.forplotting", lambda: [list(lsl_mk().SeqStackupForPlotting()), list(LSL().SeqStackupForPlotting()), list(LSL.AllLayersMask().SeqStackupForPlotting())])
call("lset.top2bottom.all", lambda: list(LSL.AllLayersMask().SeqStackupTop2Bottom()))
call("lset.top2bottom.empty", lambda: [list(LSL().SeqStackupTop2Bottom()), list(LSL().SeqStackupTop2Bottom(0))])
call("lset.orders.all", lambda: [list(LSL.AllLayersMask().UIOrder()), list(LSL.AllLayersMask().CuStack()), list(LSL.AllLayersMask().TechAndUserUIOrder())])
call("lset.static_alias", lambda: (lambda a: (a.AddLayer(5), lsl_st(LSL.UserMask()), a.RemoveLayer(5))[1])(LSL.UserMask()))
call("lset.static_alias2", lambda: (lambda a: (a.ClearCopperLayers(), lsl_st(LSL.AllCuMask()), [a.AddLayer(layer) for layer in [0, 2] + list(range(4, 64, 2))])[1])(LSL.AllCuMask()))
call("lset.static_alias_restored", lambda: [lsl_st(LSL.UserMask()), lsl_st(LSL.AllCuMask())])

SMV = pcbnew.VECTOR2I
SMS = pcbnew.SEG

def sm_pair(x, y):
    return [x.x, x.y]

for cls_name in ("VECTOR2I", "VECTOR2L", "wxPoint", "wxSize"):
    for label, value in (("int", 5), ("neg", -7), ("float", 1.5), ("str", "a"), ("none", None), ("true", True), ("2p31", 2 ** 31), ("2p31m1", 2 ** 31 - 1), ("m2p31", -2 ** 31), ("m2p31m1", -2 ** 31 - 1), ("2p63", 2 ** 63), ("2p63m1", 2 ** 63 - 1)):
        call("small.set_x.%s.%s" % (cls_name, label), lambda: (lambda o: (setattr(o, "x", value), setattr(o, "y", value), [o.x, o.y, type(o.x).__name__])[2])(getattr(pcbnew, cls_name)(1, 2)))
    call("small.class_attr.%s" % cls_name, lambda: [type(getattr(pcbnew, cls_name).x).__name__, type(getattr(pcbnew, cls_name).y).__name__])
    call("small.copy_alias.%s" % cls_name, lambda: (lambda a: (lambda b: (setattr(b, "x", 9), a.x)[1])(a))(getattr(pcbnew, cls_name)(1, 2)))
call("small.vector2l.ecoord", lambda: [type(pcbnew.VECTOR2L.ECOORD_MAX).__name__, pcbnew.VECTOR2L.ECOORD_MAX is pcbnew.VECTOR2L.ECOORD_MAX, repr(pcbnew.VECTOR2L.ECOORD_MAX).split(" at ")[0], repr(pcbnew.VECTOR2L.ECOORD_MIN).split(" at ")[0], repr(pcbnew.VECTOR3D.ECOORD_MAX).split(" at ")[0], repr(pcbnew.VECTOR2L(1, 2).ECOORD_MAX).split(" at ")[0]])
for label, value in (("int", 5), ("float", 1.5), ("str", "a"), ("none", None), ("true", True), ("2p64", 2 ** 64), ("neg", -2 ** 63)):
    for axis in "xyz":
        call("small.v3d.set.%s.%s" % (axis, label), lambda: (lambda o: (setattr(o, axis, value), [o.x, o.y, o.z])[1])(pcbnew.VECTOR3D(1, 2, 3)))
call("small.v3d.class_attr", lambda: [type(pcbnew.VECTOR3D.x).__name__, type(pcbnew.VECTOR3D.z).__name__])
call("small.v3d.ops", lambda: (lambda o: (o.Set(4, 5, 6), o.Normalize(), o.Get(), o.SetAll(2), o.Get())[2:])(pcbnew.VECTOR3D(1, 2, 3)))
for label, value in (("int", 5), ("neg", -7), ("float", 1.5), ("str", "a"), ("none", None), ("true", True), ("2p31", 2 ** 31), ("2p31m1", 2 ** 31 - 1), ("m2p31m1", -2 ** 31 - 1)):
    for field in ("x", "y", "width", "height"):
        call("small.rect.set.%s.%s" % (field, label), lambda: (lambda o: (setattr(o, field, value), o.Get())[1])(pcbnew.wxRect(1, 2, 3, 4)))
    for method in ("SetX", "SetY", "SetWidth", "SetHeight"):
        call("small.rect.%s.%s" % (method, label), lambda: (lambda o: (getattr(o, method)(value), o.Get())[1])(pcbnew.wxRect(1, 2, 3, 4)))
call("small.rect.members", lambda: (lambda r: [r.Get(), [r.GetPosition().x, r.GetPosition().y], type(r.GetPosition()).__name__, r.GetX(), r.GetY(), r.GetWidth(), r.GetHeight(), r.GetLeft(), r.GetTop(), r.GetRight(), r.GetBottom()])(pcbnew.wxRect(1, 2, 30, 40)))
call("small.rect.setpos", lambda: (lambda r: (r.SetPosition(pcbnew.wxPoint(7, 8)), r.Get())[1])(pcbnew.wxRect(1, 2, 3, 4)))
call("small.rect.setpos_bad", lambda: pcbnew.wxRect(1, 2, 3, 4).SetPosition(pcbnew.VECTOR2I(7, 8)))
call("small.rect.setpos_bad2", lambda: pcbnew.wxRect(1, 2, 3, 4).SetPosition(5))
call("small.rect.ctor_default", lambda: pcbnew.wxRect().Get())
call("small.rect.ctor_two", lambda: pcbnew.wxRect(pcbnew.wxPoint(1, 2), pcbnew.wxSize(3, 4)).Get())
call("small.rect.ctor_two_pts", lambda: pcbnew.wxRect(pcbnew.wxPoint(1, 2), pcbnew.wxPoint(3, 4)).Get())
call("small.rect.ctor_copy", lambda: pcbnew.wxRect(pcbnew.wxRect(1, 2, 3, 4)).Get())
call("small.rect.ctor_float", lambda: pcbnew.wxRect(1.5, 2, 3, 4).Get())
call("small.rect.ctor_three", lambda: pcbnew.wxRect(1, 2, 3).Get())
call("small.rect.ctor_str", lambda: pcbnew.wxRect("a").Get())
call("small.rect.ctor_big", lambda: pcbnew.wxRect(2 ** 31, 2, 3, 4).Get())
call("small.rect.mm", lambda: [pcbnew.wxRectMM(1, 2, 3, 4).Get(), pcbnew.wxRectMils(1, 2, 3, 4).Get()])
call("small.size.members", lambda: (lambda s: [s.GetWidth(), s.GetHeight(), s.Get(), s.x, s.y])(pcbnew.wxSize(3, 4)))
call("small.size.set", lambda: (lambda s: (s.SetWidth(9), s.SetHeight(8), s.Get())[2])(pcbnew.wxSize(3, 4)))
call("small.size.set_bad", lambda: pcbnew.wxSize(3, 4).SetWidth(1.5))
call("small.size.set_bad2", lambda: pcbnew.wxSize(3, 4).SetHeight("a"))
call("small.size.scale", lambda: (lambda s: (s.Scale(2, 3) if hasattr(s, "Scale") else None, s.Get())[1])(pcbnew.wxSize(3, 4)))
call("small.size.scale_ret", lambda: (lambda s: (type(s.Scale(2, 3)).__name__, s.Get()))(pcbnew.wxSize(3, 4)))
call("small.size.scale_float", lambda: (lambda s: (s.Scale(1.5, 0.5), s.Get())[1])(pcbnew.wxSize(3, 5)))
call("small.size.scale_bad", lambda: pcbnew.wxSize(3, 4).Scale("a", 2))
call("small.size.scale_few", lambda: pcbnew.wxSize(3, 4).Scale(1))
call("small.size.scale_neg", lambda: (lambda s: (s.Scale(-1.5, 0.3), s.Get())[1])(pcbnew.wxSize(3, 5)))
call("small.seg.canon", lambda: pcbnew.SEG(0, 0, 10, 0).CanonicalCoefs())
call("small.seg.canon2", lambda: pcbnew.SEG(0, 0, 10, 0).CanonicalCoefs(1, 2, 3))
call("small.seg.canon3", lambda: pcbnew.SEG(0, 0, 10, 0).CanonicalCoefs(None, None, None))
call("small.seg.canon4", lambda: pcbnew.SEG(0, 0, 10, 0).CanonicalCoefs(1, None, None))
call("small.seg.canon5", lambda: pcbnew.SEG(0, 0, 10, 0).CanonicalCoefs(1.5, 2, 3))
call("small.seg.nearest", lambda: pcbnew.SEG(0, 0, 10, 0).NearestPoints(pcbnew.SEG(0, 5, 10, 5), pcbnew.VECTOR2I(), pcbnew.VECTOR2I(), 0))
call("small.seg.nearest2", lambda: pcbnew.SEG(0, 0, 10, 0).NearestPoints(pcbnew.SEG(0, 5, 10, 5), pcbnew.VECTOR2I(), pcbnew.VECTOR2I(), None))
call("small.seg.nearest3", lambda: pcbnew.SEG(0, 0, 10, 0).NearestPoints(5, pcbnew.VECTOR2I(), pcbnew.VECTOR2I(), None))
call("small.seg.nearest4", lambda: pcbnew.SEG(0, 0, 10, 0).NearestPoints(pcbnew.SEG(0, 5, 10, 5), 5, pcbnew.VECTOR2I(), None))
call("small.seg.nearest5", lambda: pcbnew.SEG(0, 0, 10, 0).NearestPoints(pcbnew.SEG(0, 5, 10, 5), pcbnew.VECTOR2I(), 5, None))
call("small.seg.nearest6", lambda: pcbnew.SEG(0, 0, 10, 0).NearestPoints(pcbnew.SEG(0, 5, 10, 5), pcbnew.VECTOR2I(), pcbnew.VECTOR2I()))
call("small.seg.nearest7", lambda: pcbnew.SEG(0, 0, 10, 0).NearestPoints(None, None, None, None))
call("small.seg.nearest8", lambda: pcbnew.SEG(0, 0, 10, 0).NearestPoints(pcbnew.SEG(0, 5, 10, 5), None, pcbnew.VECTOR2I(), None))
call("small.seg.nearest9", lambda: pcbnew.SEG(0, 0, 10, 0).NearestPoints(pcbnew.SEG(0, 5, 10, 5), pcbnew.VECTOR2I(), None, None))
call("small.seg.ab", lambda: (lambda s: [type(s.A).__name__, s.A.x, s.B.y])(pcbnew.SEG(1, 2, 3, 4)))
call("small.seg.a_alias", lambda: (lambda s: (setattr(s.A, "x", 99), s.A.x)[1])(pcbnew.SEG(1, 2, 3, 4)))
call("small.seg.a_set", lambda: (lambda s: (setattr(s, "A", pcbnew.VECTOR2I(7, 8)), [s.A.x, s.A.y])[1])(pcbnew.SEG(1, 2, 3, 4)))
call("small.seg.a_set_copy", lambda: (lambda s, v: (setattr(s, "A", v), setattr(v, "x", 50), s.A.x)[2])(pcbnew.SEG(1, 2, 3, 4), pcbnew.VECTOR2I(7, 8)))
call("small.seg.b_set_copy", lambda: (lambda s, v: (setattr(s, "B", v), setattr(v, "x", 50), s.B.x)[2])(pcbnew.SEG(1, 2, 3, 4), pcbnew.VECTOR2I(7, 8)))
call("small.seg.a_set_bad", lambda: setattr(pcbnew.SEG(1, 2, 3, 4), "A", 5))
call("small.seg.a_set_wx", lambda: setattr(pcbnew.SEG(1, 2, 3, 4), "A", pcbnew.wxPoint(1, 2)))
call("small.seg.a_set_l", lambda: setattr(pcbnew.SEG(1, 2, 3, 4), "B", pcbnew.VECTOR2L(1, 2)))
call("small.seg.class_attr", lambda: [type(pcbnew.SEG.A).__name__, type(pcbnew.SEG.B).__name__])
call("small.seg.reverse", lambda: (lambda s: (s.Reverse(), [s.A.x, s.B.x])[1])(pcbnew.SEG(1, 2, 3, 4)))
SC_C = pcbnew.SHAPE_COMPOUND
SC_R = pcbnew.SHAPE_RECT
SC_V = pcbnew.VECTOR2I
call("compound.empty", lambda: [SC_C().Empty(), SC_C().Size(), type(SC_C().Shapes()).__name__, SC_C().UniqueSubshape()])
call("compound.add_bad", lambda: SC_C().AddShape(5))
call("compound.add_none", lambda: SC_C().AddShape(None))
call("compound.ctor_rect", lambda: SC_C(SC_R(0, 0, 5, 5)).Size())
call("compound.ctor_bad", lambda: SC_C(5))
call("compound.ctor_two", lambda: SC_C(SC_R(0, 0, 5, 5), SC_R(0, 0, 5, 5)))
call("compound.dir", lambda: sorted(n for n in dir(SC_C) if not n.startswith("_")))
call("compound.type", lambda: [SC_C().Type(), SC_C().TypeName(), SC_C().IsNull(), SC_C().HasIndexableSubshapes(), SC_C().GetIndexableSubshapeCount()])
call("compound.cast", lambda: type(SC_C().Cast()).__name__)
call("compound.bbox_empty", lambda: (lambda b: [b.GetX(), b.GetY(), b.GetWidth(), b.GetHeight()])(SC_C().BBox()))
call("compound.format_empty", lambda: [SC_C().Format(), SC_C().Format(False)])
call("compound.collide_empty", lambda: [SC_C().Collide(SC_V(0, 0), 0), SC_C().Collide(pcbnew.SEG(0, 0, 1, 1), 0)])
call("compound.dist_empty", lambda: SC_C().Distance(SC_V(15, 5)))
ZONE_FILLER_BOARDS = []


def held_board():
    held = pcbnew.BOARD()
    ZONE_FILLER_BOARDS.append(held)
    return held


call("zonefiller.isdebug", lambda: (lambda held: (ZONE_FILLER_BOARDS.append(held), pcbnew.ZONE_FILLER(held).IsDebug())[1])(pcbnew.BOARD()))
call("ipc.donot", lambda: (lambda w: (w.SetDoNotExportUnconnectedPads(True), w.SetDoNotExportUnconnectedPads(False))[1])(pcbnew.IPC356D_WRITER(held_board())))
call("ipc.donot_bad", lambda: pcbnew.IPC356D_WRITER(held_board()).SetDoNotExportUnconnectedPads(1))
call("ipc.donot_bad2", lambda: pcbnew.IPC356D_WRITER(held_board()).SetDoNotExportUnconnectedPads())
S3_B = board
call("nil.parent", lambda: type(S3_B.GetNetInfo().GetParent()).__name__)
call("nil.parent_cls", lambda: S3_B.GetNetInfo().GetParent().GetClass())
call("nil.unconnected", lambda: [type(pcbnew.NETINFO_LIST.UNCONNECTED).__name__, pcbnew.NETINFO_LIST.UNCONNECTED, type(pcbnew.NETINFO_LIST.ORPHANED).__name__, pcbnew.NETINFO_LIST.ORPHANED])
call("nil.unconnected_inst", lambda: [S3_B.GetNetInfo().UNCONNECTED, S3_B.GetNetInfo().ORPHANED])
call("nil.orphaned_item", lambda: [type(pcbnew.NETINFO_LIST.OrphanedItem()).__name__, pcbnew.NETINFO_LIST.OrphanedItem().GetNetCode(), pcbnew.NETINFO_LIST.OrphanedItem().GetNetname(), pcbnew.NETINFO_LIST.OrphanedItem() is pcbnew.NETINFO_LIST.OrphanedItem()])
call("nil.orphaned_item_inst", lambda: S3_B.GetNetInfo().OrphanedItem().GetNetCode())
call("nil.dirty", lambda: [S3_B.GetNetInfo().m_DisplayNetnamesDirty, type(S3_B.GetNetInfo().m_DisplayNetnamesDirty).__name__])
call("nil.dirty_set", lambda: (lambda n: (setattr(n, "m_DisplayNetnamesDirty", True), n.m_DisplayNetnamesDirty)[1])(S3_B.GetNetInfo()))
call("nil.dirty_set_bad", lambda: setattr(S3_B.GetNetInfo(), "m_DisplayNetnamesDirty", 5))
call("nil.rebuild", lambda: [S3_B.GetNetInfo().RebuildDisplayNetnames(), S3_B.GetNetInfo().m_DisplayNetnamesDirty])
call("nil.rebuild_names", lambda: (S3_B.GetNetInfo().RebuildDisplayNetnames(), [(n.GetNetCode(), n.GetShortNetname(), n.GetDisplayNetname(), n.GetUnescapedShortNetname()) for n in list(S3_B.GetNetInfo().NetsByNetcode().values())[:12]])[1])
call("tb.dir", lambda: sorted(n for n in dir(pcbnew.TITLE_BLOCK) if not n.startswith("_")))
call("tb.get", lambda: (lambda t: [t.GetTitle(), t.GetDate(), t.GetRevision(), t.GetCompany(), t.GetComment(0), t.GetComment(8), t.GetComment(9), t.GetComment(-1)])(S3_B.GetTitleBlock()))
call("tb.ctor", lambda: (lambda t: [t.GetTitle(), t.GetDate(), t.GetComment(0)])(pcbnew.TITLE_BLOCK()))
call("tb.set", lambda: (lambda t: (t.SetTitle("T"), t.SetDate("D"), t.SetRevision("R"), t.SetCompany("C"), t.SetComment(0, "c0"), t.SetComment(9, "c9"), t.SetComment(-1, "cm"), [t.GetTitle(), t.GetDate(), t.GetRevision(), t.GetCompany(), t.GetComment(0), t.GetComment(9), t.GetComment(-1)])[7])(pcbnew.TITLE_BLOCK()))
call("tb.set_bad", lambda: pcbnew.TITLE_BLOCK().SetTitle(5))
call("tb.set_bad2", lambda: pcbnew.TITLE_BLOCK().SetComment("a", "b"))
call("tb.set_bad3", lambda: pcbnew.TITLE_BLOCK().GetComment("a"))
call("tb.clear", lambda: (lambda t: (t.SetTitle("T"), t.SetComment(1, "x"), t.Clear(), [t.GetTitle(), t.GetComment(1)])[3])(pcbnew.TITLE_BLOCK()))
call("tb.static", lambda: [type(pcbnew.TITLE_BLOCK.GetCurrentDate()).__name__, len(str(pcbnew.TITLE_BLOCK.GetCurrentDate())), len(str(pcbnew.TITLE_BLOCK.GetCurrentTimeHHMMSS())), len(str(pcbnew.TITLE_BLOCK.GetCurrentTimeLocale())) > 0])
call("tb.static_fmt", lambda: [str(pcbnew.TITLE_BLOCK.GetCurrentDate())[4:5], str(pcbnew.TITLE_BLOCK.GetCurrentDate())[7:8], str(pcbnew.TITLE_BLOCK.GetCurrentTimeHHMMSS())[2:3], str(pcbnew.TITLE_BLOCK.GetCurrentTimeHHMMSS())[5:6]])
call("tb.textvar", lambda: (lambda t: (t.SetTitle("TT"), t.SetDate("DD"), t.SetRevision("RR"), t.SetCompany("CC"), t.SetComment(0, "c1"), [t.TextVarResolver(tok, None) for tok in ("ISSUE_DATE", "CURRENT_DATE", "REVISION", "TITLE", "COMPANY", "COMMENT1", "COMMENT9", "COMMENT10", "OTHER", "")])[5])(pcbnew.TITLE_BLOCK()))
call("tb.textvar_bad", lambda: pcbnew.TITLE_BLOCK().TextVarResolver("TITLE"))
call("tb.textvar_proj", lambda: pcbnew.TITLE_BLOCK().TextVarResolver("TITLE", None, 0))
call("tb.contextual2", lambda: pcbnew.TITLE_BLOCK.GetContextualTextVars(pcbnew.wxArrayString()) if hasattr(pcbnew, "wxArrayString") else "noarray")
call("tb.format", lambda: pcbnew.TITLE_BLOCK().Format(None))
call("tb.format_sf", lambda: (lambda f: (pcbnew.TITLE_BLOCK().Format(f), f.GetString())[1])(pcbnew.STRING_FORMATTER()))
call("tb.format_full", lambda: (lambda t, f: (t.SetTitle("T"), t.SetDate("2020-01-02"), t.SetRevision("R1"), t.SetCompany("Co"), t.SetComment(0, "c1"), t.SetComment(3, "c4"), t.Format(f), f.GetString())[7])(pcbnew.TITLE_BLOCK(), pcbnew.STRING_FORMATTER()))
call("tb.format_empty", lambda: (lambda f: (pcbnew.TITLE_BLOCK().Format(f), f.GetString())[1])(pcbnew.STRING_FORMATTER()))
call("tb.format_nl", lambda: (lambda t, f: (t.SetTitle("T\"q\"\\n x"), t.Format(f, 2) if False else t.Format(f), f.GetString())[2])(pcbnew.TITLE_BLOCK(), pcbnew.STRING_FORMATTER()))
call("up.dir", lambda: sorted(n for n in dir(pcbnew.UNITS_PROVIDER) if not n.startswith("_")))
call("up.ctor", lambda: [pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM).GetUserUnits()])
call("up.unitpair", lambda: pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM).GetUnitPair(None, None))
call("up.unitpair2", lambda: pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM).GetUnitPair(0, 1))
call("up.origin", lambda: type(pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM).GetOriginTransforms()).__name__)
call("up.minoptmax", lambda: pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM).MessageTextFromMinOptMax(5))
call("up.minoptmax_none", lambda: pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM).MessageTextFromMinOptMax(None))
call("up.optval", lambda: pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM).OptionalValueFromString("1.5"))
call("up.optval2", lambda: [pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM).OptionalValueFromString(s) for s in ("", "abc", "1 mm", "2 mils")])
call("up.optval3", lambda: pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM).OptionalValueFromString("1.5", pcbnew.EDA_DATA_TYPE_DISTANCE))
call("up.optval_bad", lambda: pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM).OptionalValueFromString(5))
call("up.strfromopt", lambda: pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM).StringFromOptionalValue(1500000))
call("up.strfromopt2", lambda: [pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM).StringFromOptionalValue(v) for v in (None, 0, -5, 25400)])
call("up.strfromopt3", lambda: pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM).StringFromOptionalValue(1500000, True))
call("up.strfromopt4", lambda: pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM).StringFromOptionalValue(1500000, True, pcbnew.EDA_DATA_TYPE_DISTANCE))
call("up.strfromopt_bad", lambda: pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM).StringFromOptionalValue("a"))
call("tf.dir", lambda: sorted(n for n in dir(pcbnew.TEMPLATE_FIELDNAME) if not n.startswith("_")))
call("tf.format_sf", lambda: (lambda f, t: (t.Format(f), f.GetString())[1])(pcbnew.STRING_FORMATTER(), pcbnew.TEMPLATE_FIELDNAME("Name")))
call("tf.format_sf2", lambda: (lambda f, t: (t.Format(f), f.GetString())[1])(pcbnew.STRING_FORMATTER(), pcbnew.TEMPLATE_FIELDNAME()))
call("tf.format_sf3", lambda: (lambda f, t: (t.m_Visible, t.m_URL, t.Format(f), f.GetString())[3 - 1:])(pcbnew.STRING_FORMATTER(), pcbnew.TEMPLATE_FIELDNAME("N")))
call("tf.format_vis", lambda: (lambda f, t: (setattr(t, "m_Visible", True), setattr(t, "m_URL", True), t.Format(f), f.GetString())[3])(pcbnew.STRING_FORMATTER(), pcbnew.TEMPLATE_FIELDNAME("N x")))
call("pp.dir", lambda: sorted(n for n in dir(pcbnew.PCB_PLOT_PARAMS) if not n.startswith("_")))
call("pp.fields", lambda: (lambda p: [type(p.m_PDFFrontFPPropertyPopups).__name__, p.m_PDFFrontFPPropertyPopups, p.m_PDFBackFPPropertyPopups, p.m_PDFMetadata, p.m_PDFSingle, type(p.m_PDFBackgroundColor).__name__, p.m_PDFBackgroundColor.r, p.m_PDFBackgroundColor.a])(pcbnew.PCB_PLOT_PARAMS()))
call("pp.fields_board", lambda: (lambda p: [p.m_PDFFrontFPPropertyPopups, p.m_PDFBackFPPropertyPopups, p.m_PDFMetadata, p.m_PDFSingle, p.m_PDFBackgroundColor.r])(S3_B.GetPlotOptions()))
call("pp.set_fields", lambda: (lambda p: (setattr(p, "m_PDFFrontFPPropertyPopups", False), setattr(p, "m_PDFBackFPPropertyPopups", False), setattr(p, "m_PDFMetadata", False), setattr(p, "m_PDFSingle", True), [p.m_PDFFrontFPPropertyPopups, p.m_PDFBackFPPropertyPopups, p.m_PDFMetadata, p.m_PDFSingle])[4])(pcbnew.PCB_PLOT_PARAMS()))
call("pp.set_bad", lambda: setattr(pcbnew.PCB_PLOT_PARAMS(), "m_PDFSingle", 5))
call("pp.set_bad2", lambda: setattr(pcbnew.PCB_PLOT_PARAMS(), "m_PDFBackgroundColor", 5))
call("pp.set_color", lambda: (lambda p: (setattr(p, "m_PDFBackgroundColor", pcbnew.COLOR4D(0.1, 0.2, 0.3, 0.4)), [p.m_PDFBackgroundColor.r, p.m_PDFBackgroundColor.a])[1])(pcbnew.PCB_PLOT_PARAMS()))
call("pp.colorsettings", lambda: type(pcbnew.PCB_PLOT_PARAMS().ColorSettings()).__name__)
call("pp.setcolorsettings", lambda: pcbnew.PCB_PLOT_PARAMS().SetColorSettings(None))
call("pp.format_sf", lambda: (lambda f: (pcbnew.PCB_PLOT_PARAMS().Format(f), f.GetString()[:200])[1])(pcbnew.STRING_FORMATTER()))
call("up.mmm_1", lambda: (lambda u: [u.MessageTextFromMinOptMax(pcbnew.MINOPTMAX_INT()) if hasattr(pcbnew, "MINOPTMAX_INT") else "nominoptmax"])(pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM)))
call("up.units_inch", lambda: [pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, u).StringFromOptionalValue(2540000, True) for u in (pcbnew.EDA_UNITS_INCH, pcbnew.EDA_UNITS_MILS, pcbnew.EDA_UNITS_MM, pcbnew.EDA_UNITS_UM)])
call("up.optval_units", lambda: [pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, u).OptionalValueFromString("1.5") for u in (pcbnew.EDA_UNITS_INCH, pcbnew.EDA_UNITS_MILS, pcbnew.EDA_UNITS_MM, pcbnew.EDA_UNITS_UM)])
call("up.strfrom", lambda: [pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM).StringFromValue(1500000, True), pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM).StringFromValue(1500000)])
call("tb.set_types", lambda: (lambda t: [(t.SetTitle(v), t.GetTitle())[1] for v in (5, 1.5, None, True)])(pcbnew.TITLE_BLOCK()))

import glob

LATE_CALLS = []

for lane_calls in sorted(glob.glob(os.path.join(os.path.dirname(os.path.abspath(sys.argv[0])), "pyapi*_calls.py")), key=lambda path: ("barcode" in os.path.basename(path), path)):
    exec(compile(open(lane_calls, encoding="utf-8").read(), lane_calls, "exec"), dict(globals()))

print("DONE", len(results), flush=True)
