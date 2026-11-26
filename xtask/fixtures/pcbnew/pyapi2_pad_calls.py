board = pcbnew.LoadBoard(BOARD_PATH)
p2_pads = sorted(board.GetPads(), key=uuid_of)
p2_vias = sorted((t for t in board.GetTracks() if t.GetClass() == "PCB_VIA"), key=uuid_of)
p2_layers = [pcbnew.F_Cu, pcbnew.B_Cu, pcbnew.In1_Cu, pcbnew.F_Mask, pcbnew.B_Mask, pcbnew.Edge_Cuts]
p2_clone = p2_pads[0].ClonePad() if p2_pads else None
PAD_PLAIN = ("GetFrontPostMachining", "GetBackPostMachining", "GetCustomShapeInZoneOpt", "IsDirty", "GetSubRatsnest", "GetBoundingRadius")
PAD_OPAQUE = ("GetPrimaryDrillCapped", "GetPrimaryDrillFilled")
PAD_LAYER = ("GetAnchorPadShape", "GetPostMachiningKnockout", "IsBackdrilledOrPostMachined", "ConditionallyFlashed", "HasExplicitDefinitionForLayer", "ShowPadShape", "ShowLegacyPadShape", "CanFlashLayer", "ShapePos", "GetZoneLayerOverride", "GetSolderMaskExpansion", "GetSolderPasteMargin")
VIA_PLAIN = ("GetFrontPostMachining", "GetBackPostMachining")
VIA_LAYER = ("GetPostMachiningKnockout", "IsBackdrilledOrPostMachined", "ConditionallyFlashed", "GetZoneLayerOverride", "FlashLayer", "GetMinAnnulus")


def recombine_overlap(pad, kind):
    footprint = pad.GetParentFootprint()
    layer = pcbnew.F_Cu if pad.IsOnLayer(pcbnew.F_Cu) else pcbnew.B_Cu
    shape = pcbnew.PCB_SHAPE()
    shape.SetShape(kind)
    shape.SetLayer(layer)
    start = pad.GetPosition()
    shape.SetStart(start)
    if kind == pcbnew.SHAPE_T_POLY:
        shape.SetPolyPoints([start, start + pcbnew.VECTOR2I(200000, 0), start + pcbnew.VECTOR2I(100000, 150000)])
        shape.SetWidth(0)
        shape.SetFilled(True)
    else:
        shape.SetEnd(start + pcbnew.VECTOR2I(200000, 150000))
        shape.SetWidth(100000 if kind == pcbnew.SHAPE_T_SEGMENT else 0)
        shape.SetFilled(kind != pcbnew.SHAPE_T_SEGMENT)
    footprint.Add(shape)
    count = len(list(footprint.GraphicalItems()))
    dry = type(pad.Recombine(True, 5000)).__name__
    pad.Recombine(False, 5000)
    polygon = pad.GetCustomShapeAsPolygon(layer)
    points = [(polygon.CVertex(index).x, polygon.CVertex(index).y) for index in range(polygon.TotalVertices())]
    box = pad.GetBoundingBox()
    return [count, dry, len(list(footprint.GraphicalItems())), pad.GetShape(layer), pad.GetAnchorPadShape(layer), polygon.OutlineCount(), points, [box.GetLeft(), box.GetTop(), box.GetRight(), box.GetBottom()]]

def holed_poly():
    poly = pcbnew.SHAPE_POLY_SET()
    for kind, low, high in (("outline", 0, 300000), ("hole", 100000, 200000)):
        chain = pcbnew.SHAPE_LINE_CHAIN()
        for x, y in ((low, low), (high, low), (high, high), (low, high)):
            chain.Append(x, y)
        chain.SetClosed(True)
        poly.AddOutline(chain) if kind == "outline" else poly.AddHole(chain)
    return poly


def merged_shape(pad, layer):
    poly = pcbnew.SHAPE_POLY_SET()
    pad.MergePrimitivesAsPolygon(layer, poly)
    return [poly.OutlineCount(), [poly.HoleCount(index) for index in range(poly.OutlineCount())], [(poly.CVertex(index).x, poly.CVertex(index).y) for index in range(poly.TotalVertices())]]


def recombine_holes(pad):
    layer = pcbnew.F_Cu if pad.IsOnLayer(pcbnew.F_Cu) else pcbnew.B_Cu
    pad.SetAnchorPadShape(layer, pcbnew.PAD_SHAPE_CIRCLE)
    pad.SetShape(layer, pcbnew.PAD_SHAPE_CUSTOM)
    pad.AddPrimitivePoly(layer, holed_poly(), 0, True)
    return [pad.GetCustomShapeAsPolygon(layer).OutlineCount(), merged_shape(pad, layer), recombine_overlap(pad, pcbnew.SHAPE_T_RECT)]


for item in sample(p2_pads, uuid_of):
    label = f"pad2[{uuid_of(item)}]"
    for name in PAD_PLAIN:
        call(f"{label}.{name}", lambda: getattr(item, name)())
    for name in PAD_OPAQUE:
        call(f"{label}.{name}", lambda: type(getattr(item, name)()).__name__)
    for name in PAD_LAYER:
        for layer in p2_layers:
            call(f"{label}.{name}.{layer}", lambda: getattr(item, name)(layer))
    call(f"{label}.masks", lambda: [pcbnew.PAD.ApertureMask(), pcbnew.PAD.ConnSMDMask(), pcbnew.PAD.PTHMask(), pcbnew.PAD.SMDMask(), pcbnew.PAD.UnplatedHoleMask()])
    call(f"{label}.same", lambda: [item.SameLogicalPadAs(item), item.SameLogicalPadAs(p2_pads[0]), item.SharesNetTieGroup(item)])
    call(f"{label}.compare", lambda: [pcbnew.PAD.Compare(item, item), pcbnew.PAD.Compare(item, p2_pads[0]) > 0, pcbnew.PAD.Compare(p2_pads[0], item) > 0])
    call(f"{label}.serialize", lambda: item.Serialize(5))
    call(f"{label}.deserialize", lambda: item.Deserialize(5))
    call(f"{label}.padstack.eq", lambda: item.Padstack() == item.Padstack())
    call(f"{label}.recombine.dry", lambda: [type(item.Recombine(True, 5000)).__name__, item.GetShape(pcbnew.F_Cu)])
    call(f"{label}.recombine.bad", lambda: item.Recombine(1, 5000))
    call(f"{label}.recombine.bad.error", lambda: item.Recombine(True, 1.5))
    call(f"{label}.recombine.missing", lambda: item.Recombine(True))
    call(f"{label}.recombine.run", lambda: [type(item.Recombine(False, 5000)).__name__, item.GetShape(pcbnew.F_Cu), item.GetCustomShapeAsPolygon(pcbnew.F_Cu).OutlineCount()])
    for kind in (pcbnew.SHAPE_T_RECT, pcbnew.SHAPE_T_CIRCLE, pcbnew.SHAPE_T_SEGMENT, pcbnew.SHAPE_T_POLY):
        call(f"{label}.recombine.overlap.{kind}", lambda: recombine_overlap(item, kind))
    call(f"{label}.recombine.holes", lambda: recombine_holes(item))


for item in sample(p2_vias, uuid_of):
    label = f"via2[{uuid_of(item)}]"
    for name in VIA_PLAIN:
        call(f"{label}.{name}", lambda: getattr(item, name)())
    for name in ("GetPrimaryDrillCapped", "GetPrimaryDrillFilled"):
        call(f"{label}.{name}", lambda: type(getattr(item, name)()).__name__)
    for name in VIA_LAYER:
        for layer in p2_layers:
            call(f"{label}.{name}.{layer}", lambda: getattr(item, name)(layer))
    call(f"{label}.LayerPair", lambda: [item.TopLayer(), item.BottomLayer()])
    call(f"{label}.HasValidLayerPair", lambda: [item.HasValidLayerPair(2), item.HasValidLayerPair(4), item.HasValidLayerPair(8)])
    call(f"{label}.FlashLayer.lset", lambda: [item.FlashLayer(pcbnew.LSET.AllCuMask()), item.FlashLayer(pcbnew.LSET())])
    call(f"{label}.constraints", lambda: [type(item.GetWidthConstraint()).__name__, type(item.GetDrillConstraint()).__name__])
    call(f"{label}.serialize", lambda: item.Serialize(5))
    call(f"{label}.deserialize", lambda: item.Deserialize(5))
    call(f"{label}.padstack.eq", lambda: item.Padstack() == item.Padstack())
call("via2.validate", lambda: [pcbnew.PCB_VIA.ValidateViaParameters(300000, 200000), pcbnew.PCB_VIA.ValidateViaParameters(200000, 300000), pcbnew.PCB_VIA.ValidateViaParameters(None, None)])


def snap(value):
    return pcbnew.VECTOR2I(value.x, value.y)


def pad_mutations(pad, tag):
    steps = [
        ("SetFrontShape", lambda: [pad.SetFrontShape(pcbnew.PAD_SHAPE_ROUNDRECT), pad.GetFrontShape(), pad.GetFrontRoundRectRadiusRatio()]),
        ("SetFrontRoundRectRadiusRatio", lambda: [pad.SetFrontRoundRectRadiusRatio(0.9), pad.GetFrontRoundRectRadiusRatio(), pad.SetFrontRoundRectRadiusSize(100000), pad.GetFrontRoundRectRadiusSize()]),
        ("SetSizeX", lambda: [pad.SetSizeX(1234000), pad.GetSizeX(), pad.GetSizeY(), pad.SetSizeX(-5), pad.GetSizeX()]),
        ("SetSizeY", lambda: [pad.SetSizeY(777000), pad.GetSizeX(), pad.GetSizeY()]),
        ("SetSizeX.circle", lambda: [pad.SetFrontShape(pcbnew.PAD_SHAPE_CIRCLE), pad.SetSizeX(900000), pad.GetSizeX(), pad.GetSizeY(), pad.SetSizeY(800000), pad.GetSizeX(), pad.GetSizeY()]),
        ("SetDelta", lambda: [pad.SetDelta(pcbnew.F_Cu, pcbnew.VECTOR2I(100, 200)), snap(pad.GetDelta(pcbnew.F_Cu)), pad.SetDelta(pcbnew.VECTOR2I(5, 6)), snap(pad.GetDelta(pcbnew.F_Cu))]),
        ("SetOffset", lambda: [pad.SetOffset(pcbnew.F_Cu, pcbnew.VECTOR2I(100, 200)), snap(pad.GetOffset(pcbnew.F_Cu)), pad.SetOffset(pcbnew.VECTOR2I(7, 8)), snap(pad.GetOffset(pcbnew.F_Cu)), pad.ShapePos(pcbnew.F_Cu)]),
        ("SetRoundRectCornerRadius", lambda: [pad.SetRoundRectCornerRadius(pcbnew.F_Cu, 50000.0), pad.GetRoundRectCornerRadius(pcbnew.F_Cu), pad.SetRoundRectCornerRadius(60000.0), pad.GetRoundRectCornerRadius(pcbnew.F_Cu)]),
        ("SetRoundRectRadiusRatio", lambda: [pad.SetRoundRectRadiusRatio(pcbnew.F_Cu, 0.3), pad.GetRoundRectRadiusRatio(pcbnew.F_Cu), pad.SetRoundRectRadiusRatio(0.7), pad.GetRoundRectRadiusRatio(pcbnew.F_Cu)]),
        ("SetChamferRectRatio", lambda: [pad.SetChamferRectRatio(pcbnew.F_Cu, 0.2), pad.GetChamferRectRatio(pcbnew.F_Cu), pad.SetChamferRectRatio(0.4), pad.GetChamferRectRatio(pcbnew.F_Cu)]),
        ("SetChamferPositions", lambda: [pad.SetChamferPositions(pcbnew.F_Cu, 3), pad.GetChamferPositions(pcbnew.F_Cu), pad.SetChamferPositions(5), pad.GetChamferPositions(pcbnew.F_Cu)]),
        ("SetAnchorPadShape", lambda: [pad.SetAnchorPadShape(pcbnew.F_Cu, pcbnew.PAD_SHAPE_RECT), pad.GetAnchorPadShape(pcbnew.F_Cu), pad.SetAnchorPadShape(pcbnew.F_Cu, pcbnew.PAD_SHAPE_OVAL), pad.GetAnchorPadShape(pcbnew.F_Cu)]),
        ("SetCustomShapeInZoneOpt", lambda: [pad.SetCustomShapeInZoneOpt(pcbnew.CUSTOM_SHAPE_ZONE_MODE_CONVEXHULL), pad.GetCustomShapeInZoneOpt()]),
        ("SetDrillSizeX", lambda: [pad.SetDrillSizeX(400000), snap(pad.GetDrillSize()), pad.SetDrillSizeY(500000), snap(pad.GetDrillSize())]),
        ("SetDrillShape", lambda: [pad.SetDrillShape(pcbnew.PAD_DRILL_SHAPE_OBLONG), pad.GetDrillShape(), pad.SetDrillSizeY(300000), snap(pad.GetDrillSize())]),
        ("SetPostMachining.mode", lambda: [pad.SetFrontPostMachiningMode(2), pad.GetFrontPostMachiningMode(), pad.GetFrontPostMachining(), pad.SetBackPostMachiningMode(3), pad.GetBackPostMachiningMode(), pad.GetBackPostMachining()]),
        ("SetPostMachining.size", lambda: [pad.SetFrontPostMachiningSize(10), pad.SetFrontPostMachiningDepth(20), pad.SetFrontPostMachiningAngle(30), pad.SetBackPostMachiningSize(40), pad.SetBackPostMachiningDepth(50), pad.SetBackPostMachiningAngle(60), pad.GetFrontPostMachiningSize(), pad.GetFrontPostMachiningDepth(), pad.GetFrontPostMachiningAngle(), pad.GetBackPostMachiningSize(), pad.GetBackPostMachiningDepth(), pad.GetBackPostMachiningAngle()]),
        ("SetPostMachining.optional", lambda: pad.SetFrontPostMachining(None)),
        ("SetPostMachining.optional.int", lambda: pad.SetBackPostMachining(2)),
        ("PostMachiningKnockout", lambda: [pad.GetPostMachiningKnockout(pcbnew.F_Cu), pad.GetPostMachiningKnockout(pcbnew.B_Cu), pad.IsBackdrilledOrPostMachined(pcbnew.F_Cu), pad.IsBackdrilledOrPostMachined(pcbnew.B_Cu), pad.IsBackdrilledOrPostMachined(pcbnew.F_Mask)]),
        ("SetPrimaryDrillFlags", lambda: [pad.SetPrimaryDrillCappedFlag(True), pad.GetPrimaryDrillCappedFlag(), pad.SetPrimaryDrillFilledFlag(True), pad.GetPrimaryDrillFilledFlag(), type(pad.GetPrimaryDrillCapped()).__name__]),
        ("SetPrimaryDrillOptional", lambda: pad.SetPrimaryDrillCapped(True)),
        ("SetPrimaryDrillOptional.none", lambda: pad.SetPrimaryDrillFilled(None)),
        ("Backdrill", lambda: [pad.SetBackdrillMode(pcbnew.BACKDRILL_MODE_BACKDRILL_BOTH), pad.GetBackdrillMode(), pad.SetBottomBackdrillSize(300000), pad.GetBottomBackdrillSize(), pad.SetTopBackdrillSize(350000), pad.GetTopBackdrillSize(), pad.SetBottomBackdrillLayer(pcbnew.In1_Cu), pad.GetBottomBackdrillLayer(), pad.SetTopBackdrillLayer(pcbnew.In2_Cu), pad.GetTopBackdrillLayer(), pad.IsBackdrilledOrPostMachined(pcbnew.F_Cu), pad.IsBackdrilledOrPostMachined(pcbnew.In1_Cu), pad.IsBackdrilledOrPostMachined(pcbnew.In3_Cu)]),
        ("Backdrill.clear", lambda: [pad.SetBottomBackdrillSize(None), pad.SetTopBackdrillSize(None), pad.GetBackdrillMode(), pad.GetBottomBackdrillSize(), pad.GetTopBackdrillSize()]),
        ("SecondaryDrill", lambda: [pad.SetSecondaryDrillSizeX(111), pad.SetSecondaryDrillSizeY(222), pad.SetSecondaryDrillStartLayer(pcbnew.F_Cu), pad.SetSecondaryDrillEndLayer(pcbnew.In1_Cu), snap(pad.GetSecondaryDrillSize()), pad.GetSecondaryDrillStartLayer(), pad.GetSecondaryDrillEndLayer(), pad.ClearSecondaryDrillSize(), snap(pad.GetSecondaryDrillSize())]),
        ("TertiaryDrill", lambda: [pad.SetTertiaryDrillSizeX(111), pad.SetTertiaryDrillSizeY(222), pad.SetTertiaryDrillStartLayer(pcbnew.B_Cu), pad.SetTertiaryDrillEndLayer(pcbnew.In2_Cu), snap(pad.GetTertiaryDrillSize()), pad.GetTertiaryDrillStartLayer(), pad.GetTertiaryDrillEndLayer(), pad.ClearTertiaryDrillSize(), snap(pad.GetTertiaryDrillSize())]),
        ("Thermal", lambda: [pad.SetThermalGap(210000), pad.GetThermalGap(), pad.SetThermalSpokeAngle(pcbnew.EDA_ANGLE(30, pcbnew.DEGREES_T)), pad.GetThermalSpokeAngle(), pad.SetThermalSpokeAngleDegrees(15.5), pad.GetThermalSpokeAngleDegrees()]),
        ("Unconnected", lambda: [pad.SetRemoveUnconnected(True), pad.GetRemoveUnconnected(), pad.GetKeepTopBottom(), pad.SetKeepTopBottom(True), pad.GetKeepTopBottom(), pad.GetRemoveUnconnected(), pad.SetUnconnectedLayerMode(pcbnew.UNCONNECTED_LAYER_MODE_KEEP_ALL), pad.GetRemoveUnconnected(), pad.ConditionallyFlashed(pcbnew.F_Cu)]),
        ("PadToDie", lambda: [pad.SetPadToDieLength(1234), pad.GetPadToDieLength(), pad.SetPadToDieDelay(55), pad.GetPadToDieDelay()]),
        ("Dirty", lambda: [pad.SetDirty(), pad.IsDirty(), pad.SetSubRatsnest(3), pad.GetSubRatsnest()]),
        ("FPRelativeOrientation", lambda: [pad.SetFPRelativeOrientation(pcbnew.EDA_ANGLE(45, pcbnew.DEGREES_T)), pad.GetFPRelativeOrientation(), pad.GetOrientation()]),
        ("ZoneLayerOverride", lambda: [pad.SetZoneLayerOverride(pcbnew.F_Cu, pcbnew.ZLO_FORCE_FLASHED), pad.GetZoneLayerOverride(pcbnew.F_Cu), pad.GetZoneLayerOverride(pcbnew.B_Cu), pad.ClearZoneLayerOverrides(), pad.GetZoneLayerOverride(pcbnew.F_Cu)]),
        ("SetPadstack", lambda: [pad.SetPadstack(pcbnew.PADSTACK(None)), pad.Padstack().Mode(), pad.GetShape(pcbnew.F_Cu), pad.GetSizeX()]),
        ("SetPadstack.bad", lambda: pad.SetPadstack(5)),
        ("ImportSettingsFrom", lambda: [pad.ImportSettingsFrom(p2_pads[1]), pad.GetShape(pcbnew.F_Cu), pad.GetSizeX(), pad.GetSizeY(), pad.GetAttribute(), pad.GetLayerSet().Seq()]),
        ("ImportSettingsFrom.bad", lambda: pad.ImportSettingsFrom(5)),
        ("ShowPadShape", lambda: [pad.ShowPadShape(pcbnew.PAD_SHAPE_OVAL), pad.ShowPadShape(pcbnew.F_Cu), pad.ShowLegacyPadShape(pcbnew.F_Cu)]),
        ("Primitives", lambda: [pad.DeletePrimitivesList(), pad.DeletePrimitivesList(pcbnew.F_Cu), type(pad.GetPrimitives(pcbnew.F_Cu)).__name__]),
        ("Primitives.add.bad", lambda: pad.AddPrimitive(5)),
        ("Primitives.shape.bad", lambda: pad.AddPrimitiveShape(pcbnew.F_Cu, 5)),
        ("Primitives.append", lambda: pad.AppendPrimitives(pcbnew.F_Cu, pcbnew.VECTOR_SHAPEPTR())),
        ("Primitives.replace", lambda: pad.ReplacePrimitives(pcbnew.F_Cu, pcbnew.VECTOR_SHAPEPTR())),
        ("Primitives.flip", lambda: pad.FlipPrimitives(pcbnew.FLIP_DIRECTION_LEFT_RIGHT)),
        ("SwapShapePositions", lambda: [pcbnew.PAD.SwapShapePositions(pad, pad), pad.GetPosition()]),
        ("bad.layer", lambda: pad.GetAnchorPadShape("a")),
        ("bad.size", lambda: pad.SetSizeX("a")),
        ("bad.angle", lambda: pad.SetFPRelativeOrientation(5)),
    ]
    for step, action in steps:
        call(f"pad2.mut.{tag}.{step}", action)


if p2_clone is not None:
    pad_mutations(p2_clone, "clone")
