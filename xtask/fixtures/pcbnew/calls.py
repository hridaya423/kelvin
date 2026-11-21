import json
import math
import os
import sys

package_path = os.environ.get("KELVIN_PCBNEW_PATH")
if package_path:
    sys.path.insert(0, package_path)

import pcbnew

BOARD_PATH = sys.argv[1]
SAMPLE = int(os.environ.get("KELVIN_PCBNEW_SAMPLE", "12"))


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
    if name == "EDA_ANGLE":
        return ["A", repr(value.AsDegrees())]
    if name == "KIID":
        return ["K", value.AsString()]
    if name == "LSET":
        return ["L", sorted(int(layer) for layer in value.Seq())]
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


def call(name, function):
    print(json.dumps({"begin": name}), flush=True)
    try:
        outcome = {"call": name, "ok": True, "value": normalize(function())}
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
    return item.m_Uuid.AsString()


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
    call(f"FOOTPRINT[{identity}].GraphicalItems.type", lambda: type(footprint.GraphicalItems()).__name__)
    call(f"FOOTPRINT[{identity}].GraphicalItems.classes", lambda: sorted(item.GetClass() for item in footprint.GraphicalItems()))

pads = []
for footprint in footprints:
    pads.extend(footprint.Pads())
items_of(pads, "PAD", PAD_GETTERS)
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
items_of([item for item in drawings if item.GetClass() == "PCB_TEXT"], "PCB_TEXT", TEXT_GETTERS)

nets = sorted(board.GetNetsByName().items())
for name, net in nets[:SAMPLE]:
    call(f"NETINFO_ITEM[{name}].GetNetCode", lambda: net.GetNetCode())
    call(f"NETINFO_ITEM[{name}].GetNetname", lambda: net.GetNetname())
    call(f"NETINFO_ITEM[{name}].GetShortNetname", lambda: net.GetShortNetname())
    call(f"NETINFO_ITEM[{name}].GetNetClassName", lambda: net.GetNetClassName())
    call(f"board.FindNet({name})", lambda: board.FindNet(name))

print("DONE", len(results), flush=True)
