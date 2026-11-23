board = pcbnew.LoadBoard(BOARD_PATH)
p2_pads = sorted(board.GetPads(), key=uuid_of)
p2_vias = sorted((t for t in board.GetTracks() if t.GetClass() == "PCB_VIA"), key=uuid_of)
p2_footprints = sorted(board.GetFootprints(), key=uuid_of)
p2_layers = [pcbnew.F_Cu, pcbnew.B_Cu, pcbnew.In1_Cu, pcbnew.F_Mask, pcbnew.B_Mask, pcbnew.Edge_Cuts]
PS_READS = ("Mode", "UnconnectedLayerMode", "Name", "StartLayer", "EndLayer", "DrillShape", "GetOrientation", "GetBackdrillMode", "CustomShapeInZoneMode", "UniqueLayers", "LayerSet")
PS_OPAQUE = ("CustomName", "IsCapped", "IsFilled", "Drill", "SecondaryDrill", "TertiaryDrill", "FrontPostMachining", "BackPostMachining", "FrontOuterLayers", "BackOuterLayers")
PS_LAYER_READS = ("Shape", "AnchorShape", "Size", "Offset", "TrapezoidDeltaSize", "RoundRectRadiusRatio", "RoundRectRadius", "ChamferRatio", "ThermalSpokeAngle", "DefaultThermalSpokeAngleForShape", "EffectiveLayerFor", "HasExplicitDefinitionForLayer")
PS_LAYER_OPAQUE = ("ChamferPositions", "Clearance", "SolderMaskMargin", "SolderPasteMargin", "SolderPasteMarginRatio", "ZoneConnection", "ThermalSpokeWidth", "ThermalGap", "IsTented", "IsCovered", "IsPlugged", "CopperLayer", "Primitives")


def ps_state(stack):
    state = [getattr(stack, name)() for name in PS_READS]
    for layer in p2_layers:
        state += [getattr(stack, name)(layer) for name in PS_LAYER_READS]
    state += [stack.GetBackdrillSize(True) is not None, stack.GetBackdrillSize(False) is not None, stack.GetBackdrillEndLayer(True), stack.GetBackdrillEndLayer(False)]
    return state


for owner_label, owners in (("pad", p2_pads), ("via", p2_vias)):
    for item in sample(owners, uuid_of):
        label = f"padstack.{owner_label}[{uuid_of(item)}]"
        stack = item.Padstack()
        call(f"{label}.type", lambda: type(stack).__name__)
        call(f"{label}.state", lambda: ps_state(stack))
        for name in PS_OPAQUE:
            call(f"{label}.{name}", lambda: type(getattr(stack, name)()).__name__)
        for name in PS_LAYER_OPAQUE:
            call(f"{label}.{name}", lambda: type(getattr(stack, name)(pcbnew.F_Cu)).__name__)
        call(f"{label}.Similarity", lambda: [stack.Similarity(stack), stack.Similarity(p2_pads[0].Padstack())])
        call(f"{label}.Compare", lambda: [pcbnew.PADSTACK.Compare(stack, stack), pcbnew.PADSTACK.Compare(stack, p2_pads[-1].Padstack()) > 0, pcbnew.PADSTACK.Compare(p2_pads[-1].Padstack(), stack) > 0])
        call(f"{label}.eq", lambda: [stack == stack, stack != stack, stack == item.Padstack()])
        call(f"{label}.RelevantShapeLayers", lambda: stack.RelevantShapeLayers(p2_pads[0].Padstack()))


def ps_mutations(stack, tag):
    steps = [
        ("SetMode.1", lambda: stack.SetMode(pcbnew.PADSTACK.MODE_FRONT_INNER_BACK)),
        ("Mode", lambda: stack.Mode()),
        ("SetSize.F", lambda: stack.SetSize(pcbnew.VECTOR2I(1100000, 900000), pcbnew.F_Cu)),
        ("SetSize.B", lambda: stack.SetSize(pcbnew.VECTOR2I(-5, 700000), pcbnew.B_Cu)),
        ("SetSize.In1", lambda: stack.SetSize(pcbnew.VECTOR2I(500000, 500000), pcbnew.In1_Cu)),
        ("Size", lambda: [stack.Size(layer) for layer in (pcbnew.F_Cu, pcbnew.B_Cu, pcbnew.In1_Cu, pcbnew.In2_Cu, pcbnew.F_Mask)]),
        ("SetShape", lambda: [stack.SetShape(pcbnew.PAD_SHAPE_OVAL, pcbnew.F_Cu), stack.SetShape(pcbnew.PAD_SHAPE_ROUNDRECT, pcbnew.B_Cu), stack.SetShape(pcbnew.PAD_SHAPE_CHAMFERED_RECT, pcbnew.In1_Cu)]),
        ("Shape", lambda: [stack.Shape(layer) for layer in (pcbnew.F_Cu, pcbnew.B_Cu, pcbnew.In1_Cu, pcbnew.In5_Cu)]),
        ("SetAnchorShape", lambda: [stack.SetAnchorShape(pcbnew.PAD_SHAPE_CIRCLE, pcbnew.F_Cu), stack.AnchorShape(pcbnew.F_Cu)]),
        ("SetRoundRectRadiusRatio", lambda: [stack.SetRoundRectRadiusRatio(0.3, pcbnew.B_Cu), stack.RoundRectRadiusRatio(pcbnew.B_Cu), stack.RoundRectRadius(pcbnew.B_Cu)]),
        ("SetRoundRectRadius", lambda: [stack.SetRoundRectRadius(100000, pcbnew.B_Cu), stack.RoundRectRadiusRatio(pcbnew.B_Cu), stack.RoundRectRadius(pcbnew.B_Cu)]),
        ("SetChamferRatio", lambda: [stack.SetChamferRatio(0.25, pcbnew.F_Cu), stack.ChamferRatio(pcbnew.F_Cu)]),
        ("SetChamferPositions", lambda: [stack.SetChamferPositions(5, pcbnew.F_Cu), type(stack.ChamferPositions(pcbnew.F_Cu)).__name__]),
        ("SetThermalSpokeAngle", lambda: [stack.SetThermalSpokeAngle(pcbnew.EDA_ANGLE(33, pcbnew.DEGREES_T), pcbnew.F_Cu), stack.ThermalSpokeAngle(pcbnew.F_Cu), stack.ThermalSpokeAngle(pcbnew.B_Cu)]),
        ("SetDrillShape", lambda: [stack.SetDrillShape(pcbnew.PAD_DRILL_SHAPE_OBLONG), stack.DrillShape()]),
        ("SetOrientation", lambda: [stack.SetOrientation(pcbnew.EDA_ANGLE(-90, pcbnew.DEGREES_T)), stack.GetOrientation()]),
        ("SetUnconnectedLayerMode", lambda: [stack.SetUnconnectedLayerMode(pcbnew.UNCONNECTED_LAYER_MODE_REMOVE_ALL), stack.UnconnectedLayerMode()]),
        ("SetCustomShapeInZoneMode", lambda: [stack.SetCustomShapeInZoneMode(pcbnew.CUSTOM_SHAPE_ZONE_MODE_CONVEXHULL), stack.CustomShapeInZoneMode()]),
        ("SetCustomName", lambda: [stack.SetCustomName("custom"), stack.Name(), str(stack.Name())]),
        ("SetLayerSet", lambda: [stack.SetLayerSet(pcbnew.LSET.AllCuMask()), stack.LayerSet()]),
        ("SetBackdrillMode.top", lambda: [stack.SetBackdrillMode(pcbnew.BACKDRILL_MODE_BACKDRILL_TOP), stack.GetBackdrillMode(), stack.GetBackdrillEndLayer(True)]),
        ("SetBackdrillSize", lambda: [stack.SetBackdrillSize(False, 300000), stack.SetBackdrillEndLayer(False, pcbnew.In2_Cu), stack.GetBackdrillMode(), stack.GetBackdrillEndLayer(False), stack.GetBackdrillEndLayer(True)]),
        ("SetBackdrillSize.none", lambda: [stack.SetBackdrillSize(True, None), stack.GetBackdrillMode()]),
        ("SetBackdrillEndLayer.undef", lambda: [stack.SetBackdrillEndLayer(False, pcbnew.UNDEFINED_LAYER), stack.GetBackdrillMode()]),
        ("SetBackdrillMode.both", lambda: [stack.SetBackdrillMode(pcbnew.BACKDRILL_MODE_BACKDRILL_BOTH), stack.GetBackdrillMode()]),
        ("SetBackdrillMode.none", lambda: [stack.SetBackdrillMode(pcbnew.BACKDRILL_MODE_NO_BACKDRILL), stack.GetBackdrillMode()]),
        ("state", lambda: ps_state(stack)),
        ("SetMode.2", lambda: [stack.SetMode(pcbnew.PADSTACK.MODE_CUSTOM), stack.Mode(), stack.EffectiveLayerFor(pcbnew.In3_Cu), stack.EffectiveLayerFor(pcbnew.B_Cu), stack.HasExplicitDefinitionForLayer(pcbnew.In1_Cu)]),
        ("SetMode.0", lambda: [stack.SetMode(pcbnew.PADSTACK.MODE_NORMAL), stack.Mode(), stack.EffectiveLayerFor(pcbnew.B_Cu), stack.UniqueLayers()]),
        ("SetMode.1.layers", lambda: [stack.SetMode(pcbnew.PADSTACK.MODE_FRONT_INNER_BACK), stack.UniqueLayers(), stack.EffectiveLayerFor(pcbnew.In7_Cu), stack.EffectiveLayerFor(pcbnew.B_Mask)]),
        ("RelevantShapeLayers", lambda: [stack.RelevantShapeLayers(pcbnew.PADSTACK(None)), pcbnew.PADSTACK(None).RelevantShapeLayers(pcbnew.PADSTACK(None))]),
        ("Primitives.clear", lambda: stack.ClearPrimitives(pcbnew.F_Cu)),
        ("Primitives.add.bad", lambda: stack.AddPrimitive(5, pcbnew.F_Cu)),
        ("Primitives.append.list", lambda: stack.AppendPrimitives([pcbnew.PCB_SHAPE()], pcbnew.F_Cu)),
        ("Primitives.append.vec", lambda: stack.AppendPrimitives(pcbnew.VECTOR_SHAPEPTR(), pcbnew.F_Cu)),
        ("Primitives.replace.vec", lambda: stack.ReplacePrimitives(pcbnew.VECTOR_SHAPEPTR(), pcbnew.B_Cu)),
        ("Primitives.get", lambda: type(stack.Primitives(pcbnew.F_Cu)).__name__),
        ("Primitives.similarity", lambda: [stack.Similarity(pcbnew.PADSTACK(stack))]),
        ("copy", lambda: [(lambda c: [c.Mode(), c.Size(pcbnew.F_Cu), c.Similarity(stack), pcbnew.PADSTACK.Compare(c, stack)])(pcbnew.PADSTACK(stack))]),
        ("bad.layer", lambda: stack.Size("a")),
        ("bad.layer.float", lambda: stack.Shape(1.5)),
        ("bad.size", lambda: stack.SetSize(5, pcbnew.F_Cu)),
        ("bad.angle", lambda: stack.SetOrientation(5)),
        ("bad.new", lambda: pcbnew.PADSTACK()),
        ("bad.new.int", lambda: pcbnew.PADSTACK(5)),
        ("Serialize", lambda: stack.Serialize(5)),
        ("Deserialize", lambda: stack.Deserialize(5)),
        ("ForEachUniqueLayer", lambda: stack.ForEachUniqueLayer(lambda layer: None)),
    ]
    for step, action in steps:
        call(f"padstack.mut.{tag}.{step}", action)


ps_mutations(pcbnew.PADSTACK(None), "standalone")
p2_clone = p2_pads[0].ClonePad()
ps_mutations(p2_clone.Padstack(), "pad0")
call("padstack.constants", lambda: [pcbnew.PADSTACK.ALL_LAYERS, pcbnew.PADSTACK.INNER_LAYERS, pcbnew.PADSTACK.TYPE_NORMAL, pcbnew.PADSTACK.TYPE_VIA, pcbnew.PADSTACK.TYPE_MOUNTING])
