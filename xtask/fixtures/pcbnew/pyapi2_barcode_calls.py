import hashlib


def bc_digest(poly):
    points = [[(poly.COutline(i).CPoint(j).x, poly.COutline(i).CPoint(j).y) for j in range(poly.COutline(i).PointCount())] for i in range(poly.OutlineCount())]
    return [poly.OutlineCount(), poly.TotalVertices(), poly.BBox(), hashlib.md5(json.dumps(points).encode()).hexdigest()]


def bc_state(b):
    return [
        b.GetText(), b.GetShownText(), b.GetKind(), b.GetErrorCorrection(), b.GetWidth(), b.GetHeight(), b.GetTextSize(), b.GetShowText(), b.GetMargin(), b.GetMarginX(), b.GetMarginY(),
        b.GetAngle(), b.GetOrientation(), b.GetPosition(), b.GetCenter(), b.GetLayer(), b.IsKnockout(), b.IsLocked(), b.KeepSquare(), b.GetBoundingBox(), b.GetLastError(),
        bc_digest(b.GetPolyShape()), bc_digest(b.GetSymbolPoly()), bc_digest(b.GetTextPoly()), b.ViewBBox(), b.ViewGetLayers(),
    ]


def bc_geometry(b):
    inside, outside = pcbnew.VECTOR2I(b.GetPosition().x, b.GetPosition().y), pcbnew.VECTOR2I(b.GetPosition().x + 90000000, b.GetPosition().y)
    box = b.GetBoundingBox()
    hull, hull_far, shape, shape_far, shape_other = pcbnew.SHAPE_POLY_SET(), pcbnew.SHAPE_POLY_SET(), pcbnew.SHAPE_POLY_SET(), pcbnew.SHAPE_POLY_SET(), pcbnew.SHAPE_POLY_SET()
    b.GetBoundingHull(hull, b.GetLayer(), 0, 5000, pcbnew.ERROR_INSIDE)
    b.GetBoundingHull(hull_far, pcbnew.F_Cu if b.GetLayer() != pcbnew.F_Cu else pcbnew.B_Cu, 0, 0)
    b.TransformShapeToPolygon(shape, b.GetLayer(), 0, 5000, pcbnew.ERROR_INSIDE)
    b.TransformShapeToPolygon(shape_far, b.GetLayer(), 150000, 5000, pcbnew.ERROR_INSIDE)
    b.TransformShapeToPolygon(shape_other, pcbnew.UNDEFINED_LAYER, 150000, 5000, pcbnew.ERROR_OUTSIDE)
    return [
        b.HitTest(inside, 0), b.HitTest(outside, 0), b.HitTest(outside, 100000000), b.HitTest(box, True), b.HitTest(box, False, 1000), b.HitTest(pcbnew.BOX2I(pcbnew.VECTOR2I(0, 0), pcbnew.VECTOR2I(10, 10)), False),
        bc_digest(hull), bc_digest(hull_far), bc_digest(shape), bc_digest(shape_far), bc_digest(shape_other), type(b.GetEffectiveShape()).__name__, b.Similarity(b), b.ViewGetLOD(pcbnew.F_Cu, None),
    ]


BARCODE_SCENARIOS = [
    ("fresh", []),
    ("text", ["SetText('HELLO')", "AssembleBarcode()", "SetBarcodeText('WORLD 42')", "SetPosition(pcbnew.VECTOR2I(12345678, -23456789))", "Move(pcbnew.VECTOR2I(1001, 2002))"]),
    ("kinds", ["SetBarcodeText('KELVIN-123')", "SetBarcodeKind(pcbnew.BARCODE_T_CODE_39)", "SetBarcodeKind(pcbnew.BARCODE_T_CODE_128)", "SetBarcodeKind(pcbnew.BARCODE_T_DATA_MATRIX)", "SetBarcodeKind(pcbnew.BARCODE_T_MICRO_QR_CODE)", "SetBarcodeKind(pcbnew.BARCODE_T_QR_CODE)"]),
    ("ecc", ["SetBarcodeText('ECC TEST')", "SetBarcodeErrorCorrection(pcbnew.BARCODE_ECC_T_M)", "SetBarcodeErrorCorrection(pcbnew.BARCODE_ECC_T_Q)", "SetBarcodeErrorCorrection(pcbnew.BARCODE_ECC_T_H)", "SetBarcodeKind(pcbnew.BARCODE_T_MICRO_QR_CODE)", "SetErrorCorrection(pcbnew.BARCODE_ECC_T_H)", "SetBarcodeErrorCorrection(pcbnew.BARCODE_ECC_T_L)"]),
    ("size", ["SetBarcodeText('SIZES')", "SetBarcodeWidth(25000001)", "SetBarcodeHeight(17777777)", "SetBarcodeKind(pcbnew.BARCODE_T_CODE_128)", "SetBarcodeWidth(30000000)", "SetBarcodeHeight(7000000)", "SetWidth(9000001)", "SetHeight(3000003)", "AssembleBarcode()", "SetTextSize(2500000)", "SetTextSize(5)", "SetTextSize(900000000)"]),
    ("showtext", ["SetBarcodeText('TEXT TOGGLE')", "SetShowText(False)", "SetShowText(True)", "SetTextSize(3000000)", "SetBarcodeKind(pcbnew.BARCODE_T_CODE_39)"]),
    ("knockout", ["SetBarcodeText('KO')", "SetIsKnockout(True)", "SetMarginX(2500000)", "SetMarginY(100)", "SetMargin(pcbnew.VECTOR2I(7, 9))", "AssembleBarcode()", "SetShowText(False)", "SetIsKnockout(False)"]),
    ("angle", ["SetBarcodeText('ROTATE ME')", "SetOrientation(33.3)", "SetOrientation(90)", "SetOrientation(450)", "Rotate(pcbnew.VECTOR2I(5000000, 6000000), pcbnew.EDA_ANGLE(45))", "Rotate(pcbnew.VECTOR2I(0, 0), pcbnew.EDA_ANGLE(180))", "SetOrientation(0)"]),
    ("flip", ["SetBarcodeText('FLIP')", "SetPosition(pcbnew.VECTOR2I(8000000, 9000000))", "Flip(pcbnew.VECTOR2I(1000000, 2000000), pcbnew.FLIP_DIRECTION_LEFT_RIGHT)", "Flip(pcbnew.VECTOR2I(1000000, 2000000), pcbnew.FLIP_DIRECTION_TOP_BOTTOM)", "SetLayer(pcbnew.F_SilkS)", "Flip(pcbnew.VECTOR2I(0, 0), pcbnew.FLIP_DIRECTION_LEFT_RIGHT)", "SetOrientation(30)", "Flip(pcbnew.VECTOR2I(0, 0), pcbnew.FLIP_DIRECTION_TOP_BOTTOM)"]),
    ("layers", ["SetBarcodeText('LAYERS')", "SetLayer(pcbnew.B_SilkS)", "SetLayer(pcbnew.F_Cu)", "SetLayer(pcbnew.B_Cu)", "SetLayer(pcbnew.Edge_Cuts)", "SetLayer(pcbnew.Dwgs_User)", "SetLocked(True)", "SetLocked(False)"]),
    ("rect", ["SetBarcodeText('RECT')", "SetRect(pcbnew.VECTOR2I(0, 0), pcbnew.VECTOR2I(10000000, 10000000))", "SetRect(pcbnew.VECTOR2I(-5000001, 3000000), pcbnew.VECTOR2I(15000003, 9000007))", "SetRect(pcbnew.VECTOR2I(1, 1), pcbnew.VECTOR2I(2, 2))", "AssembleBarcode()", "SetBarcodeText('RECT AGAIN')", "ComputeBarcode()", "ComputeTextPoly()"]),
    ("steps", ["SetText('STEPS')", "ComputeBarcode()", "ComputeTextPoly()", "SetWidth(12000000)", "SetHeight(8000000)", "SetPosition(pcbnew.VECTOR2I(3000000, 3000000))", "AssembleBarcode()", "ComputeTextPoly()", "SetShowText(False)", "ComputeTextPoly()"]),
    ("errors", ["SetBarcodeText('abc')", "SetBarcodeKind(pcbnew.BARCODE_T_CODE_39)", "SetBarcodeText('ABC')", "SetBarcodeText('a\\u00fc\\u00df')", "SetBarcodeKind(pcbnew.BARCODE_T_CODE_128)", "SetBarcodeKind(pcbnew.BARCODE_T_QR_CODE)", "SetBarcodeKind(pcbnew.BARCODE_T_DATA_MATRIX)", "SetBarcodeKind(pcbnew.BARCODE_T_MICRO_QR_CODE)", "SetBarcodeText('0123456789012345678901234567890123456789')", "SetBarcodeText('')", "SetBarcodeText(5)", "SetBarcodeText(None)"]),
    ("text_view", ["SetBarcodeText('VIEW')", "Text().SetText('FROMTEXT')", "AssembleBarcode()", "Text().SetVisible(False)", "AssembleBarcode()", "SetTextSize(4000000)", "Text().SetTextSize(pcbnew.VECTOR2I(2000000, 2000000))", "AssembleBarcode()"]),
]

for scenario, steps in BARCODE_SCENARIOS:
    b = pcbnew.PCB_BARCODE(board)
    call(f"bc3.{scenario}.state.0", lambda: bc_state(b))
    call(f"bc3.{scenario}.geometry.0", lambda: bc_geometry(b))
    for index, step in enumerate(steps, 1):
        call(f"bc3.{scenario}.step.{index}.{step[:48]}", lambda step=step: eval(f"b.{step}"))
        call(f"bc3.{scenario}.state.{index}", lambda: bc_state(b))
        if index % 3 == 0 or index == len(steps):
            call(f"bc3.{scenario}.geometry.{index}", lambda: bc_geometry(b))
    call(f"bc3.{scenario}.text.class", lambda: [b.Text().GetClass(), b.Text().GetText(), b.Text().GetTextHeight(), b.Text().GetTextWidth(), b.Text().IsVisible(), b.Text().GetLayer(), b.Text().GetTextPos(), b.Text().GetTextThickness(), b.Text().GetParent().GetClass()])

BARCODE_ARGUMENTS = [
    "b.GetShownText(True)", "b.Serialize()", "b.Serialize(5)", "b.Deserialize(5)", "b.Deserialize()", "b.swapData(5)", "b.swapData()", "pcbnew.PCB_BARCODE.Compare(b)", "b.SetRect(5, 5)", "b.SetRect(pcbnew.VECTOR2I(0, 0))",
    "b.SetMargin(5)", "b.SetMarginX('a')", "b.SetMarginX(1.5)", "b.SetMarginX(1000000000000)", "b.SetWidth('a')", "b.SetWidth(1.5)", "b.SetHeight(None)", "b.SetKind('a')", "b.SetKind(1.5)", "b.SetErrorCorrection('a')", "b.SetOrientation('a')", "b.SetOrientation(None)",
    "b.Rotate(pcbnew.VECTOR2I(0, 0), 5)", "b.Rotate(5, pcbnew.EDA_ANGLE(5))", "b.SetTextSize('a')", "b.SetTextSize(1.5)", "b.SetShowText(5)", "b.SetShowText('')", "b.SetIsKnockout(1)", "b.SetLayer('a')", "b.SetLayer(1.5)", "b.SetPosition(5)", "b.SetPosition(1, 2)", "b.Move(5)",
    "b.Flip(5, True)", "b.Flip(pcbnew.VECTOR2I(0, 0))", "b.ViewGetLOD(pcbnew.F_Cu)", "b.ViewGetLOD(pcbnew.F_Cu, 5)", "b.ViewGetLOD('a', None)", "b.GetBoundingHull(5, pcbnew.Dwgs_User, 0, 0, 0)", "b.GetBoundingHull(pcbnew.SHAPE_POLY_SET(), 'a', 0, 0, 0)", "b.GetBoundingHull(pcbnew.SHAPE_POLY_SET(), pcbnew.Dwgs_User, 0)",
    "b.TransformShapeToPolygon(5, pcbnew.Dwgs_User, 0, 0, 0)", "b.TransformShapeToPolygon(pcbnew.SHAPE_POLY_SET(), 'a', 0, 0, 0)", "b.TransformShapeToPolygon(pcbnew.SHAPE_POLY_SET(), pcbnew.Dwgs_User, 0)", "b.TransformShapeToPolygon(pcbnew.SHAPE_POLY_SET(), pcbnew.Dwgs_User, 0, 0, 0, 5)",
    "b.HitTest(pcbnew.VECTOR2I(0, 0))", "b.HitTest(5, 0)", "b.HitTest(pcbnew.VECTOR2I(0, 0), 'a')", "b.HitTest(pcbnew.BOX2I())", "b.HitTest(pcbnew.BOX2I(), 5)", "b.HitTest(pcbnew.BOX2I(), True, 'a')", "b.HitTest()", "b.GetEffectiveShape('a')", "b.GetEffectiveShape(pcbnew.F_Cu, 'a')",
    "b.Similarity(5)", "b.Similarity(pcbnew.PCB_TEXT(board))", "b.Similarity(pcbnew.PCB_BARCODE(board))", "b.StyleFromSettings(board.GetDesignSettings(), True)", "b.GetTextSize()", "b.GetFriendlyName()", "b.GetClass()", "b.Type()", "b.GetLayerName()", "b.IsOnLayer(b.GetLayer())", "b.GetLayerSet().Seq()",
    "b.Duplicate().GetClass()", "b.Duplicate().GetBoundingBox()", "b.Clone().GetBoundingBox()", "b.GetParent().GetClass()", "b.GetParentFootprint()", "pcbnew.Cast_to_PCB_BARCODE(b).GetClass()", "pcbnew.Cast_to_PCB_BARCODE(pcbnew.PCB_TEXT(board))",
]

for index, text in enumerate(BARCODE_ARGUMENTS):
    b = pcbnew.PCB_BARCODE(board)
    b.SetBarcodeText("ARGS")
    call(f"bc3.args.{index}.{text[:60]}", lambda text=text: eval(text))


def bc_swap():
    first, second = pcbnew.PCB_BARCODE(board), pcbnew.PCB_BARCODE(board)
    first.SetBarcodeText("FIRST")
    second.SetText("SECOND")
    second.SetPosition(pcbnew.VECTOR2I(4000000, 5000000))
    second.SetBarcodeKind(pcbnew.BARCODE_T_CODE_128)
    second.SetLayer(pcbnew.F_SilkS)
    second.SetBarcodeKind(pcbnew.BARCODE_T_CODE_128)
    before = [first.m_Uuid.AsString() == first.m_Uuid.AsString(), second.m_Uuid.AsString()]
    first.swapData(second)
    return [before[0], first.m_Uuid.AsString() != second.m_Uuid.AsString(), bc_state(first), bc_state(second)]


call("bc3.swap", bc_swap)


def bc_compare():
    first, second = pcbnew.PCB_BARCODE(board), pcbnew.PCB_BARCODE(board)
    first.SetText("A")
    second.SetText("B")
    results = [pcbnew.PCB_BARCODE.Compare(first, first), pcbnew.PCB_BARCODE.Compare(first, second), pcbnew.PCB_BARCODE.Compare(second, first)]
    second.SetText("A")
    for step in ("SetPosition(pcbnew.VECTOR2I(50, 70))", "SetPosition(pcbnew.VECTOR2I(0, 70))", "SetWidth(4000)", "SetHeight(4000)", "SetTextSize(1500000)", "SetKind(pcbnew.BARCODE_T_CODE_39)", "SetOrientation(10.04)", "SetErrorCorrection(pcbnew.BARCODE_ECC_T_Q)"):
        eval(f"second.{step}")
        results += [pcbnew.PCB_BARCODE.Compare(first, second), pcbnew.PCB_BARCODE.Compare(second, first), first.Similarity(second)]
        second = pcbnew.PCB_BARCODE(board)
        second.SetText("A")
    return results


call("bc3.compare", bc_compare)

bc_footprints = sample(sorted(board.GetFootprints(), key=uuid_of), uuid_of)[:2]
for footprint in bc_footprints:
    def bc_in_footprint(footprint=footprint):
        child = pcbnew.PCB_BARCODE(footprint)
        child.SetText("${REFERENCE}|${VALUE}|${REFERENCE}")
        return [child.GetParent().GetClass(), child.GetParentFootprint().m_Uuid.AsString() == footprint.m_Uuid.AsString(), child.GetShownText(), child.GetBoundingBox(), child.ViewGetLayers(), child.GetFPRelativePosition()]

    call(f"bc3.footprint[{uuid_of(footprint)}]", bc_in_footprint)

bc_loaded = [item for item in board.GetDrawings() if item.GetClass() == "BARCODE"]
bc_loaded += [item for footprint in board.GetFootprints() for item in footprint.GraphicalItems() if item.GetClass() == "BARCODE"]
for item in sorted(bc_loaded, key=uuid_of):
    label = f"bc3.loaded[{uuid_of(item)}]"
    call(f"{label}.state", lambda: bc_state(item))
    call(f"{label}.geometry", lambda: bc_geometry(item))
    call(f"{label}.parent", lambda: [item.GetParent().GetClass(), item.GetParentFootprint() is None, item.GetFPRelativePosition(), item.GetItemDescription(pcbnew.UNITS_PROVIDER(pcbnew.pcbIUScale, pcbnew.EDA_UNITS_MM), True)])
    for step in ("AssembleBarcode()", "SetBarcodeText(item.GetText() + '1')", "Move(pcbnew.VECTOR2I(1000, 2000))", "SetOrientation(item.GetOrientation() + 15)", "SetIsKnockout(not item.IsKnockout())", "SetShowText(not item.GetShowText())"):
        call(f"{label}.step.{step[:40]}", lambda step=step: eval(f"item.{step}"))
        call(f"{label}.state.{step[:40]}", lambda: bc_state(item))
        call(f"{label}.geometry.{step[:40]}", lambda: bc_geometry(item))

def bc_first(items):
    ordered = sorted(items, key=uuid_of)
    return ordered[0] if ordered else None


p2_start_pad = bc_first(board.GetPads())
p2_start_via = bc_first(t for t in board.GetTracks() if t.GetClass() == "PCB_VIA")
p2_start_track = bc_first(t for t in board.GetTracks() if t.GetClass() == "PCB_TRACK")
p2_start_fp = bc_first(board.GetFootprints())
p2_start_zone = bc_first(board.Zones())

for kind, owner in (("pad", p2_start_pad), ("via", p2_start_via), ("track", p2_start_track), ("fp", p2_start_fp), ("zone", p2_start_zone), ("barcode", pcbnew.PCB_BARCODE(board))):
    if owner is None:
        continue
    for name, text in (
        ("start_end", "owner.SetStartEnd(pcbnew.VECTOR2I(1, 2), pcbnew.VECTOR2I(3, 4))"),
        ("start_end.one", "owner.SetStartEnd(pcbnew.VECTOR2I(1, 2))"),
        ("start_end.none", "owner.SetStartEnd()"),
        ("pack_net", "owner.PackNet(5)"),
        ("pack_net.none", "owner.PackNet()"),
        ("unpack_net", "owner.UnpackNet(5)"),
        ("unpack_net.none", "owner.UnpackNet()"),
    ):
        call(f"bc3.base.{kind}.{name}", lambda text=text, owner=owner: eval(text, globals(), {"owner": owner}))

BC_CRASH = pcbnew.PCB_BARCODE(board)
if "LATE_CALLS" in globals():
    LATE_CALLS.append(("bc3.crash.text_vars", lambda: BC_CRASH.SetBarcodeText('${TITLE} ${REFERENCE} ${UNKNOWN}')))
    LATE_CALLS.append(("bc3.crash.shown", lambda: BC_CRASH.GetShownText()))
else:
    call("bc3.crash.text_vars", lambda: BC_CRASH.SetBarcodeText('${TITLE} ${REFERENCE} ${UNKNOWN}'))
    call("bc3.crash.shown", lambda: BC_CRASH.GetShownText())
