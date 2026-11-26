import re

def pr_type(value):
    name = type(value).__name__
    found = re.search(r"type '([^']*)'", repr(value))
    return [name, found.group(1)] if name == "SwigPyObject" and found else name


pr_footprints = list(board.GetFootprints())
pr_tracks = [t for t in board.GetTracks() if t.GetClass() == "PCB_TRACK"]
pr_vias = [t for t in board.GetTracks() if t.GetClass() == "PCB_VIA"]
pr_pads = list(board.GetPads())
pr_shapes = [d for d in board.GetDrawings() if d.GetClass() == "PCB_SHAPE"]
pr_texts = [d for d in board.GetDrawings() if d.GetClass() == "PCB_TEXT"]
pr_zones = list(board.Zones())
pr_classes = (
    ("footprint", pr_footprints),
    ("pad", pr_pads),
    ("track", pr_tracks),
    ("via", pr_vias),
    ("shape", pr_shapes),
    ("text", pr_texts),
    ("zone", pr_zones),
)

for pr_label, pr_items in pr_classes:
    for pr_item in sample(pr_items, uuid_of):
        pr_id = uuid_of(pr_item)
        for pr_flag in (0, 1, 2, 4, 0x400, 0x80000000):
            call(f"pr.{pr_label}[{pr_id}].HasFlag({pr_flag})", lambda: pr_item.HasFlag(pr_flag))
        call(f"pr.{pr_label}[{pr_id}].IsType.list", lambda: pr_item.IsType([pcbnew.PCB_T]))
        call(f"pr.{pr_label}[{pr_id}].IsType.int", lambda: pr_item.IsType(pcbnew.PCB_T))
        call(f"pr.{pr_label}[{pr_id}].GetMsgPanelInfo.none", lambda: pr_item.GetMsgPanelInfo(None, []))
        call(f"pr.{pr_label}[{pr_id}].GetMsgPanelInfo.one", lambda: pr_item.GetMsgPanelInfo(None))
        if pr_label == "shape":
            call(f"pr.{pr_label}[{pr_id}].GetStroke.type", lambda: pr_type(pr_item.GetStroke()))

for pr_item in sample(pr_footprints, uuid_of):
    pr_id = uuid_of(pr_item)
    pr_tag = f"pr.footprint[{pr_id}]"
    call(f"{pr_tag}.GetComponentClass.type", lambda: pr_type(pr_item.GetComponentClass()))
    call(f"{pr_tag}.GetStaticComponentClass.type", lambda: pr_type(pr_item.GetStaticComponentClass()))
    call(f"{pr_tag}.GetTransientComponentClassNames.type", lambda: pr_type(pr_item.GetTransientComponentClassNames()))
    call(f"{pr_tag}.GetNetTiePadGroups.type", lambda: pr_type(pr_item.GetNetTiePadGroups()))
    call(f"{pr_tag}.GetSearchTerms.type", lambda: pr_type(pr_item.GetSearchTerms()))
    call(f"{pr_tag}.GetUnitInfo.type", lambda: pr_type(pr_item.GetUnitInfo()))
    call(f"{pr_tag}.GetVariants.type", lambda: pr_type(pr_item.GetVariants()))
    call(f"{pr_tag}.GetNextFieldOrdinal", lambda: pr_item.GetNextFieldOrdinal())
    call(f"{pr_tag}.GetVariant.default", lambda: pr_type(pr_item.GetVariant("")))
    call(f"{pr_tag}.GetVariant.unknown", lambda: pr_type(pr_item.GetVariant("nope")))
    call(f"{pr_tag}.GetVariant.int", lambda: pr_item.GetVariant(5))
    for pr_variant in ("", "nope"):
        call(f"{pr_tag}.GetDNPForVariant({pr_variant!r})", lambda: pr_item.GetDNPForVariant(pr_variant))
        call(f"{pr_tag}.GetExcludedFromBOMForVariant({pr_variant!r})", lambda: pr_item.GetExcludedFromBOMForVariant(pr_variant))
        call(f"{pr_tag}.GetExcludedFromPosFilesForVariant({pr_variant!r})", lambda: pr_item.GetExcludedFromPosFilesForVariant(pr_variant))
        for pr_field in ("Reference", "Value", "Footprint", "Datasheet", "Description", "Missing"):
            call(f"{pr_tag}.GetFieldValueForVariant({pr_variant!r},{pr_field})", lambda: pr_item.GetFieldValueForVariant(pr_variant, pr_field))
    call(f"{pr_tag}.GetDNPForVariant.int", lambda: pr_item.GetDNPForVariant(5))
    call(f"{pr_tag}.GetFieldValueForVariant.one", lambda: pr_item.GetFieldValueForVariant(""))
    for pr_field in ("Reference", "Value", "Footprint", "Datasheet", "Description", "Missing"):
        call(f"{pr_tag}.HasField({pr_field})", lambda: pr_item.HasField(pr_field))
        call(f"{pr_tag}.GetField({pr_field})", lambda: pr_type(pr_item.GetField(pr_field)))
        call(f"{pr_tag}.GetField({pr_field}).GetText", lambda: pr_item.GetField(pr_field).GetText())
        call(f"{pr_tag}.GetFieldShownText({pr_field})", lambda: pr_item.GetFieldShownText(pr_field))
    call(f"{pr_tag}.GetField.none", lambda: pr_item.GetField(None))
    call(f"{pr_tag}.GetField.float", lambda: pr_item.GetField(1.5))
    call(f"{pr_tag}.GetField.bytes", lambda: pr_item.GetField(b"Value").GetText())
    for pr_variant in (5, 1.5, None, True, b"x", ["a"]):
        call(f"{pr_tag}.GetVariant.any({pr_variant!r})", lambda: pr_item.GetVariant(pr_variant))
        call(f"{pr_tag}.HasVariant.any({pr_variant!r})", lambda: pr_item.HasVariant(pr_variant))
        call(f"{pr_tag}.GetDNPForVariant.any({pr_variant!r})", lambda: pr_item.GetDNPForVariant(pr_variant))
        call(f"{pr_tag}.GetExcludedFromBOMForVariant.any({pr_variant!r})", lambda: pr_item.GetExcludedFromBOMForVariant(pr_variant))
        call(f"{pr_tag}.GetExcludedFromPosFilesForVariant.any({pr_variant!r})", lambda: pr_item.GetExcludedFromPosFilesForVariant(pr_variant))
        call(f"{pr_tag}.GetFieldValueForVariant.any({pr_variant!r})", lambda: pr_item.GetFieldValueForVariant(pr_variant, "Value"))
        call(f"{pr_tag}.GetFieldValueForVariant.field.any({pr_variant!r})", lambda: pr_item.GetFieldValueForVariant("", pr_variant))
        call(f"{pr_tag}.GetNextPadNumber.any({pr_variant!r})", lambda: pr_item.GetNextPadNumber(pr_variant))
        call(f"{pr_tag}.IsLibNameValid.any({pr_variant!r})", lambda: pcbnew.FOOTPRINT.IsLibNameValid(pr_variant))
        call(f"{pr_tag}.HasField.any({pr_variant!r})", lambda: pr_item.HasField(pr_variant))
    call(f"{pr_tag}.HasField.int", lambda: pr_item.HasField(5))
    for pr_name in ("", "a b", "a:b", "ok_name", "a/b", "a\\b", "a?b", "a*b", 'a"b', "a<b", "a|b", " a", "a "):
        call(f"{pr_tag}.IsLibNameValid({pr_name!r})", lambda: pr_item.IsLibNameValid(pr_name))
        call(f"{pr_tag}.IsLibNameValid.static({pr_name!r})", lambda: pcbnew.FOOTPRINT.IsLibNameValid(pr_name))
    for pr_last in ("", "1", "9", "A1", "AB12", "B", "x9", "12a"):
        call(f"{pr_tag}.GetNextPadNumber({pr_last!r})", lambda: pr_item.GetNextPadNumber(pr_last))
    for pr_pad in list(pr_item.Pads())[:6]:
        pr_pad_id = uuid_of(pr_pad)
        call(f"{pr_tag}.GetJumperPadGroup({pr_pad.GetNumber()!r})", lambda: pr_type(pr_item.GetJumperPadGroup(pr_pad.GetNumber())))
        call(f"{pr_tag}.GetNetTiePads[{pr_pad_id}]", lambda: [uuid_of(pad) for pad in pr_item.GetNetTiePads(pr_pad)])
        call(f"{pr_tag}.GetNetTieCache[{pr_pad_id}]", lambda: pr_type(pr_item.GetNetTieCache(pr_pad)))
    call(f"{pr_tag}.GetCoverageArea.bad", lambda: pr_item.GetCoverageArea(pr_item, None))

for pr_pad in sample(pr_pads, uuid_of):
    pr_id = uuid_of(pr_pad)
    call(f"pr.pad[{pr_id}].GetLocalSpokeWidthOverride", lambda: pr_pad.GetLocalSpokeWidthOverride())
    call(f"pr.pad[{pr_id}].GetLocalSpokeWidthOverride.source", lambda: pr_pad.GetLocalSpokeWidthOverride("source"))

for pr_label, pr_items in (("track", pr_tracks), ("via", pr_vias)):
    for pr_item in sample(pr_items, uuid_of):
        pr_id = uuid_of(pr_item)
        pr_start, pr_end = pr_item.GetStart(), pr_item.GetEnd()
        pr_middle = pcbnew.VECTOR2I((pr_start.x + pr_end.x) // 2, (pr_start.y + pr_end.y) // 2)
        pr_far = pcbnew.VECTOR2I(pr_start.x + 5000000, pr_start.y + 5000000)
        for pr_name, pr_point in (("start", pr_start), ("end", pr_end), ("middle", pr_middle), ("far", pr_far)):
            call(f"pr.{pr_label}[{pr_id}].IsPointOnEnds.{pr_name}", lambda: pr_item.IsPointOnEnds(pr_point))
            for pr_distance in (0, 1000, 100000, 10000000):
                call(f"pr.{pr_label}[{pr_id}].IsPointOnEnds.{pr_name}.{pr_distance}", lambda: pr_item.IsPointOnEnds(pr_point, pr_distance))
        call(f"pr.{pr_label}[{pr_id}].IsPointOnEnds.bad", lambda: pr_item.IsPointOnEnds(5))

for pr_item in sample(pr_texts, uuid_of):
    pr_id = uuid_of(pr_item)
    pr_tag = f"pr.text[{pr_id}]"
    call(f"{pr_tag}.GetEffectiveTextShape.type", lambda: pr_type(pr_item.GetEffectiveTextShape()))
    for pr_triangulate in (True, False):
        call(f"{pr_tag}.GetEffectiveTextShape({pr_triangulate}).bbox", lambda: pr_item.GetEffectiveTextShape(pr_triangulate).BBox())
        call(f"{pr_tag}.GetEffectiveTextShape({pr_triangulate}).count", lambda: len(pr_item.GetEffectiveTextShape(pr_triangulate).GetSubshapes()))
    call(f"{pr_tag}.GetEffectiveTextShape.angle", lambda: pr_item.GetEffectiveTextShape(False, pcbnew.BOX2I(), pcbnew.EDA_ANGLE(90, pcbnew.DEGREES_T)).BBox())
    call(f"{pr_tag}.GetEffectiveTextShape.bad", lambda: pr_item.GetEffectiveTextShape(5, 5))

for pr_item in sample(pr_zones, uuid_of):
    pr_id = uuid_of(pr_item)
    pr_tag = f"pr.zone[{pr_id}]"
    call(f"{pr_tag}.GetDefaultHatchPitch", lambda: pr_item.GetDefaultHatchPitch())
    for pr_layer in list(pr_item.GetLayerSet().Seq())[:4]:
        call(f"{pr_tag}.HasFilledPolysForLayer({pr_layer})", lambda: pr_item.HasFilledPolysForLayer(pr_layer))
        call(f"{pr_tag}.GetFilledPolysList({pr_layer}).outlines", lambda: pr_item.GetFilledPolysList(pr_layer).OutlineCount())
        call(f"{pr_tag}.GetFilledPolysList({pr_layer}).points", lambda: pr_item.GetFilledPolysList(pr_layer).FullPointCount())
        call(f"{pr_tag}.GetFilledPolysList({pr_layer}).bbox", lambda: pr_item.GetFilledPolysList(pr_layer).BBox())
    call(f"{pr_tag}.HasFilledPolysForLayer.bad", lambda: pr_item.HasFilledPolysForLayer("x"))
    call(f"{pr_tag}.GetFilledPolysList.bad", lambda: pr_item.GetFilledPolysList("x"))

call("pr.board.GetHighLightNetCodes.type", lambda: pr_type(board.GetHighLightNetCodes()))
call("pr.board.GetZoneList.type", lambda: pr_type(board.GetZoneList()))
call("pr.board.GetZoneList.footprints.type", lambda: pr_type(board.GetZoneList(True)))
call("pr.board.GetZoneList.bad", lambda: board.GetZoneList(5, 6))
for pr_layer in range(-1, 62):
    call(f"pr.board.GetStandardLayerName({pr_layer})", lambda: board.GetStandardLayerName(pr_layer))
    call(f"pr.board.IsLayerEnabled({pr_layer})", lambda: board.IsLayerEnabled(pr_layer))
call("pr.board.GetStandardLayerName.bad", lambda: board.GetStandardLayerName("x"))
call("pr.board.IsLayerEnabled.bad", lambda: board.IsLayerEnabled("x"))
for pr_flag in (0, 1, 2, 4, 0x400):
    call(f"pr.board.HasFlag({pr_flag})", lambda: board.HasFlag(pr_flag))
call("pr.board.IsType.list", lambda: board.IsType([pcbnew.PCB_T]))
call("pr.board.GetMsgPanelInfo", lambda: board.GetMsgPanelInfo(None, []))

pr_fresh = pcbnew.LoadBoard(BOARD_PATH)
for pr_item in sample(list(pr_fresh.GetFootprints()), uuid_of):
    pr_id = uuid_of(pr_item)
    pr_tag = f"pr.fresh.footprint[{pr_id}]"
    call(f"{pr_tag}.GetNextFieldOrdinal.before", lambda: pr_item.GetNextFieldOrdinal())
    for pr_ordinal in (1, 2, 4, 5, 3, 0):
        call(f"{pr_tag}.GetField({pr_ordinal})", lambda: [pr_item.GetField(pr_ordinal).GetText(), pr_item.GetField(pr_ordinal).GetId(), pr_item.GetField(pr_ordinal).GetOrdinal()])
    call(f"{pr_tag}.GetNextFieldOrdinal.after", lambda: pr_item.GetNextFieldOrdinal())

import hashlib

pr_saved = os.path.join(os.path.dirname(BOARD_PATH), "pr_saved.kicad_pcb")
pr_volatile = re.compile(r"(date|CreationDate|GenerationSoftware|\"Version\"|Created by|Created on|KiCad)", re.IGNORECASE)


def pr_saved_digest(path):
    with open(path, "rb") as handle:
        lines = handle.read().decode("utf-8", "replace").replace("\r\n", "\n").split("\n")
    kept = [re.sub(r'\(uuid "[^"]*"\)', "(uuid)", line) for line in lines if not pr_volatile.search(line)]
    if RANDOM_SAVE_ORDER or any(found not in SOURCE_UUIDS for found in UUID_PATTERN.findall("\n".join(lines))):
        kept.sort()
    properties = [line.strip() for line in lines if line.startswith("\t(property ")]
    return [len(lines), len(kept), hashlib.sha256("\n".join(kept).encode("utf-8")).hexdigest(), properties]


pr_project = pcbnew.LoadBoard(BOARD_PATH)
pr_probe = pcbnew.PCB_TEXT(pr_project)
for pr_token in ("PROJECTNAME", "VARIANT", "VARIANT_DESC", "FILENAME", "DWG_NUMBER", "ENGINEER", "PCB_ID", "ISSUE_DATE", "REVISION", "TITLE", "COMPANY", "COMMENT1", "VCSHASH", "VCSSHORTHASH", "NOSUCH"):
    call(f"pr.project.text({pr_token})", lambda: (pr_probe.SetText("${" + pr_token + "}"), pr_probe.GetShownText(True))[1])
    call(f"pr.project.ResolveTextVar({pr_token})", lambda: pr_project.ResolveTextVar(pr_token, 0))
call("pr.project.text(two)", lambda: (pr_probe.SetText("${ENGINEER} ${DWG_NUMBER} ${PCB_ID} ${PROJECTNAME}"), pr_probe.GetShownText(True))[1])
call("pr.project.properties.before", lambda: sorted(pr_project.GetProperties().items()))
call("pr.project.GetProject.type", lambda: pr_type(pr_project.GetProject()))
call("pr.project.SynchronizeProperties", lambda: (pr_project.SynchronizeProperties(), sorted(pr_project.GetProperties().items()))[1])
call("pr.project.SaveBoard", lambda: pcbnew.SaveBoard(pr_saved, pr_project))
call("pr.project.saved.digest", lambda: pr_saved_digest(pr_saved))
call("pr.project.PROJECTNAME.after.save", lambda: (pr_probe.SetText("${PROJECTNAME}"), pr_probe.GetShownText(True))[1])
call("pr.project.GetProperties.after.save", lambda: sorted(pr_project.GetProperties().items()))
call("pr.project.SetVariant", lambda: (pr_project.AddVariant("Alt"), pr_project.SetVariantDescription("Alt", "alternative"), pr_project.SetCurrentVariant("Alt"), [pr_probe.SetText("${VARIANT}|${VARIANT_DESC}"), pr_probe.GetShownText(True)][1])[3])

pr_saved_fields = os.path.join(os.path.dirname(BOARD_PATH), "pr_saved_fields.kicad_pcb")
call("pr.fresh.SaveBoard", lambda: pcbnew.SaveBoard(pr_saved_fields, pr_fresh))
call("pr.fresh.saved.digest", lambda: pr_saved_digest(pr_saved_fields))


def pr_bezier(control):
    shape = pcbnew.PCB_SHAPE()
    shape.SetShape(pcbnew.SHAPE_T_BEZIER)
    shape.SetStart(pcbnew.VECTOR2I(*control[0]))
    shape.SetBezierC1(pcbnew.VECTOR2I(*control[1]))
    shape.SetBezierC2(pcbnew.VECTOR2I(*control[2]))
    shape.SetEnd(pcbnew.VECTOR2I(*control[3]))
    return shape


def pr_bezier_state(shape):
    points = [[point.x, point.y] for point in shape.GetBezierPoints()]
    box = shape.GetBoundingBox()
    return [len(points), points[:3], points[-2:], shape.GetLength(), [box.GetX(), box.GetY(), box.GetWidth(), box.GetHeight()], shape.GetPointCount(), [shape.GetCenter().x, shape.GetCenter().y]]


PR_MM = 1000000
PR_CURVES = {
    "s": [(0, 0), (10 * PR_MM, 20 * PR_MM), (20 * PR_MM, -20 * PR_MM), (30 * PR_MM, 0)],
    "loop": [(0, 0), (40 * PR_MM, 40 * PR_MM), (-40 * PR_MM, 40 * PR_MM), (40 * PR_MM, 0)],
    "line": [(0, 0), (10 * PR_MM, 0), (20 * PR_MM, 0), (30 * PR_MM, 0)],
    "tiny": [(0, 0), (1000, 2000), (3000, -2000), (4000, 0)],
}
for pr_name, pr_control in PR_CURVES.items():
    pr_curve = pr_bezier(pr_control)
    call(f"pr.bezier.{pr_name}.before", lambda: pr_bezier_state(pr_curve))
    for pr_error in (5000, 1000, 200, 100000):
        call(f"pr.bezier.{pr_name}.rebuild({pr_error})", lambda: (pr_curve.RebuildBezierToSegmentsPointsList(pr_error), pr_bezier_state(pr_curve))[1])
    call(f"pr.bezier.{pr_name}.Move", lambda: (pr_curve.Move(pcbnew.VECTOR2I(3 * PR_MM, -2 * PR_MM)), pr_bezier_state(pr_curve))[1])
    call(f"pr.bezier.{pr_name}.Rotate", lambda: (pr_curve.Rotate(pcbnew.VECTOR2I(PR_MM, PR_MM), pcbnew.EDA_ANGLE(33, pcbnew.DEGREES_T)), pr_bezier_state(pr_curve))[1])

for pr_item in sample([shape for shape in list(board.GetDrawings()) + [d for fp in pr_footprints for d in fp.GraphicalItems()] if shape.GetClass() == "PCB_SHAPE" and shape.GetShape() == pcbnew.SHAPE_T_BEZIER], uuid_of):
    pr_id = uuid_of(pr_item)
    call(f"pr.bezier[{pr_id}].state", lambda: pr_bezier_state(pr_item))
    call(f"pr.bezier[{pr_id}].rebuild", lambda: (pr_item.RebuildBezierToSegmentsPointsList(2500), pr_bezier_state(pr_item))[1])


def pr_parent_state(shape):
    parent = shape.GetParent()
    owner = shape.GetParentFootprint()
    return [shape.GetClass(), None if parent is None else parent.GetClass(), None if owner is None else owner.GetClass(), shape.GetLayer(), shape.GetShape(), shape.GetWidth()]


if pr_footprints:
    call("pr.shape.parent.footprint", lambda: pr_parent_state(pcbnew.PCB_SHAPE(pr_footprints[0])))
    call("pr.shape.parent.board", lambda: pr_parent_state(pcbnew.PCB_SHAPE(board)))
    call("pr.shape.parent.none", lambda: pr_parent_state(pcbnew.PCB_SHAPE()))
    call("pr.shape.parent.footprint.setters", lambda: [pr_parent_state(pr_shape) for pr_shape in [pcbnew.PCB_SHAPE(pr_footprints[0])] if (pr_shape.SetShape(pcbnew.SHAPE_T_SEGMENT), pr_shape.SetWidth(123456), True)][0])
    pr_before = len(list(pr_footprints[0].GraphicalItems()))
    call("pr.shape.parent.footprint.unadded", lambda: (pcbnew.PCB_SHAPE(pr_footprints[0]).SetWidth(5), len(list(pr_footprints[0].GraphicalItems())) - pr_before)[1])


def pr_loose_bezier_box(rebuild):
    holder = pcbnew.FOOTPRINT(pr_footprints[0])
    shape = pr_bezier(PR_CURVES["s"])
    shape.Move(pcbnew.VECTOR2I(300 * PR_MM, 300 * PR_MM))
    holder.Add(shape)
    if rebuild:
        shape.RebuildBezierToSegmentsPointsList(5000)
    return [pr_bezier_state(shape), [holder.GetBoundingBox(False).GetWidth(), holder.GetBoundingBox(False).GetHeight()], [holder.GetBoundingBox(True).GetWidth(), holder.GetBoundingBox(True).GetHeight()]]


def pr_late(name, function):
    if "LATE_CALLS" in globals():
        LATE_CALLS.append((name, function))
    else:
        call(name, function)


if pr_footprints:
    pr_late("pr.bezier.loose.footprint.box", lambda: pr_loose_bezier_box(False))
    pr_late("pr.bezier.rebuilt.footprint.box", lambda: pr_loose_bezier_box(True))


for pr_item in sample(pr_footprints, uuid_of):
    pr_id = uuid_of(pr_item)
    call(f"pr.footprint[{pr_id}].stackup", lambda: [pr_item.GetStackupMode(), sorted(pr_item.GetStackupLayers().Seq())])
    call(f"pr.footprint[{pr_id}].GetComponentClassAsString", lambda: pr_item.GetComponentClassAsString())
    call(f"pr.footprint[{pr_id}].GetLink", lambda: pr_item.GetLink().AsString())
