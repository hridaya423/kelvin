V = pcbnew.VECTOR2I
SEG = pcbnew.SEG
SMM = 1000000
SBOARD = pcbnew.BOARD()


def sv(p):
    return [p.x, p.y]


def make_arc(sx, sy, mx, my, ex, ey, width=200000):
    track = pcbnew.PCB_ARC(SBOARD)
    track.SetStart(V(sx, sy))
    track.SetMid(V(mx, my))
    track.SetEnd(V(ex, ey))
    track.SetWidth(width)
    return track.GetEffectiveShape().Cast()


def arc_dump(arc):
    return [sv(arc.GetP0()), sv(arc.GetArcMid()), sv(arc.GetP1()), sv(arc.GetCenter()), arc.GetRadius(), arc.GetWidth(), arc.GetLength(), arc.GetCentralAngle().AsDegrees(), arc.GetStartAngle().AsDegrees(), arc.GetEndAngle().AsDegrees(), arc.IsCCW(), arc.IsClockwise()]


def chain_dump(chain):
    count = chain.PointCount()
    return [chain.IsClosed(), chain.Width(), [sv(chain.CPoint(index)) for index in range(count)], chain.ArcCount(), [arc_dump(chain.Arc(index)) for index in range(chain.ArcCount())], [chain.IsArcStart(index) for index in range(count)], [chain.IsArcEnd(index) for index in range(count)], [chain.ArcIndex(index) for index in range(chain.SegmentCount())], chain.ShapeCount()]


def poly_dump(poly):
    return [[chain_dump(poly.Outline(index))] + [chain_dump(poly.Hole(index, hole)) for hole in range(poly.HoleCount(index))] for index in range(poly.OutlineCount())]


def dump(value):
    name = type(value).__name__
    if name == "SHAPE_LINE_CHAIN":
        return ["CH"] + chain_dump(value)
    if name == "SHAPE_POLY_SET":
        return ["PS"] + poly_dump(value)
    if name == "SHAPE_ARC":
        return ["AR"] + arc_dump(value)
    if name == "SHAPE_SIMPLE":
        return ["SS", chain_dump(value.Vertices())]
    if isinstance(value, (list, tuple)):
        return [dump(item) for item in value]
    return value


def chain(points, closed=False):
    return pcbnew.SHAPE_LINE_CHAIN([V(x, y) for x, y in points], closed)


def poly_rect(x, y, w, h, holes=()):
    poly = pcbnew.SHAPE_POLY_SET()
    poly.NewOutline()
    for dx, dy in ((0, 0), (w, 0), (w, h), (0, h)):
        poly.Append(x + dx, y + dy)
    for hx, hy, hw, hh in holes:
        hole = poly.NewHole()
        for dx, dy in ((0, 0), (0, hh), (hw, hh), (hw, 0)):
            poly.Append(hx + dx, hy + dy, 0, hole)
    return poly


def arc_chain():
    result = chain([(-2 * SMM, 0)])
    result.Append(make_arc(0, 0, 1 * SMM, 1 * SMM, 2 * SMM, 0))
    result.Append(V(2 * SMM, -2 * SMM))
    return result


def construct(expression):
    arc = ARCS["half"]()
    result = eval("arc." + expression)
    return [dump(arc), dump(result)]


ARCS = {
    "half": lambda: make_arc(0, 0, 5 * SMM, 5 * SMM, 10 * SMM, 0),
    "quarter": lambda: make_arc(10 * SMM, 0, 7071068, 7071068, 0, 10 * SMM, 0),
    "ccw": lambda: make_arc(0, 0, 3 * SMM, -2 * SMM, 6 * SMM, 0, 150000),
    "flat": lambda: make_arc(0, 0, 5 * SMM, 300000, 10 * SMM, 0),
}
for arc_name, arc_make in ARCS.items():
    label = f"arc.{arc_name}"
    call(f"{label}.type", lambda: [type(arc_make()).__name__, arc_make().Type(), arc_make().TypeName()])
    call(f"{label}.dump", lambda: dump(arc_make()))
    call(f"{label}.GetChord", lambda: arc_make().GetChord())
    call(f"{label}.BBox", lambda: [arc_make().BBox(), arc_make().BBox(1000)])
    call(f"{label}.IsEffectiveLine", lambda: arc_make().IsEffectiveLine())
    call(f"{label}.GetStart", lambda: [arc_make().GetStart(), arc_make().GetEnd(), arc_make().GetWidth()])
    call(f"{label}.ConvertToPolyline", lambda: dump(arc_make().ConvertToPolyline()))
    call(f"{label}.ConvertToPolyline.error", lambda: dump(arc_make().ConvertToPolyline(100000)))
    call(f"{label}.ConvertToPolyline.actual", lambda: arc_make().ConvertToPolyline(100000, None).PointCount())
    call(f"{label}.Reversed", lambda: dump(arc_make().Reversed()))
    call(f"{label}.Reverse", lambda: (lambda arc: (arc.Reverse(), dump(arc))[1])(arc_make()))
    call(f"{label}.Move", lambda: (lambda arc: (arc.Move(V(1000, 2000)), dump(arc))[1])(arc_make()))
    call(f"{label}.Rotate", lambda: (lambda arc: (arc.Rotate(pcbnew.EDA_ANGLE(30, pcbnew.DEGREES_T)), dump(arc))[1])(arc_make()))
    call(f"{label}.Rotate.center", lambda: (lambda arc: (arc.Rotate(pcbnew.EDA_ANGLE(90, pcbnew.DEGREES_T), V(SMM, SMM)), dump(arc))[1])(arc_make()))
    call(f"{label}.Mirror.lr", lambda: (lambda arc: (arc.Mirror(V(SMM, 0), pcbnew.FLIP_DIRECTION_LEFT_RIGHT), dump(arc))[1])(arc_make()))
    call(f"{label}.Mirror.tb", lambda: (lambda arc: (arc.Mirror(V(0, SMM), pcbnew.FLIP_DIRECTION_TOP_BOTTOM), dump(arc))[1])(arc_make()))
    call(f"{label}.Mirror.seg", lambda: (lambda arc: (arc.Mirror(SEG(V(0, SMM), V(SMM, 2 * SMM))), dump(arc))[1])(arc_make()))
    call(f"{label}.SetWidth", lambda: (lambda arc: (arc.SetWidth(500000), arc.GetWidth(), dump(arc))[1:])(arc_make()))
    call(f"{label}.Clone", lambda: (lambda clone: [type(clone).__name__, type(clone.Cast()).__name__, dump(clone.Cast())])(arc_make().Clone()))
    call(f"{label}.Format", lambda: arc_make().Format())
    call(f"{label}.Format.false", lambda: arc_make().Format(False))
    call(f"{label}.IsSolid", lambda: arc_make().IsSolid())
    call(f"{label}.IsNull", lambda: arc_make().IsNull())
    call(f"{label}.Centre", lambda: arc_make().Centre())
    for point_name, point in (("on", V(5 * SMM, 5 * SMM)), ("near", V(5 * SMM, 4 * SMM)), ("far", V(20 * SMM, 20 * SMM)), ("center", V(5 * SMM, 0)), ("start", V(0, 0))):
        call(f"{label}.NearestPoint.{point_name}", lambda: arc_make().NearestPoint(point))
        call(f"{label}.Collide.point.{point_name}", lambda: arc_make().Collide(point))
        call(f"{label}.Collide.point.clearance.{point_name}", lambda: arc_make().Collide(point, 1 * SMM))
        call(f"{label}.Distance.{point_name}", lambda: arc_make().Distance(point))
        call(f"{label}.SquaredDistance.{point_name}", lambda: [arc_make().SquaredDistance(point), arc_make().SquaredDistance(point, True)])
        call(f"{label}.PointInside.{point_name}", lambda: arc_make().PointInside(point))
    for seg_name, seg in (("cross", SEG(V(0, 3 * SMM), V(10 * SMM, 3 * SMM))), ("miss", SEG(V(20 * SMM, 0), V(30 * SMM, 5 * SMM))), ("tangent", SEG(V(0, 5 * SMM), V(10 * SMM, 5 * SMM)))):
        call(f"{label}.Collide.seg.{seg_name}", lambda: arc_make().Collide(seg))
        call(f"{label}.Collide.seg.clearance.{seg_name}", lambda: arc_make().Collide(seg, 500000))
        call(f"{label}.IntersectLine.{seg_name}", lambda: (lambda ips: (arc_make().IntersectLine(seg, ips), [sv(p) for p in ips]))(pcbnew.VECTOR_VECTOR2I()))
        call(f"{label}.NearestPoints.seg.{seg_name}", lambda: arc_make().NearestPoints(seg, V(0, 0), V(0, 0), 0))
    call(f"{label}.Collide.shape", lambda: arc_make().Collide(pcbnew.SHAPE_RECT(0, 0, 3 * SMM, 3 * SMM)))
    call(f"{label}.Collide.arc", lambda: arc_make().Collide(make_arc(0, 0, 4 * SMM, 3 * SMM, 8 * SMM, 0)))
    call(f"{label}.Collide.actual", lambda: arc_make().Collide(V(5 * SMM, 5 * SMM), 0, None, None))
    call(f"{label}.Intersect.arc", lambda: (lambda ips: (arc_make().Intersect(make_arc(0, 3 * SMM, 5 * SMM, -2 * SMM, 10 * SMM, 3 * SMM), ips), [sv(p) for p in ips]))(pcbnew.VECTOR_VECTOR2I()))
    call(f"{label}.Intersect.circle", lambda: arc_make().Intersect(5, pcbnew.VECTOR_VECTOR2I()))
    call(f"{label}.NearestPoints.arc", lambda: arc_make().NearestPoints(make_arc(0, 3 * SMM, 5 * SMM, -2 * SMM, 10 * SMM, 3 * SMM), V(0, 0), V(0, 0), 0))
    call(f"{label}.NearestPoints.circle", lambda: arc_make().NearestPoints(pcbnew.SHAPE_CIRCLE(V(5 * SMM, 12 * SMM), SMM), V(0, 0), V(0, 0), 0))
    call(f"{label}.NearestPoints.rect", lambda: arc_make().NearestPoints(pcbnew.SHAPE_RECT(0, 8 * SMM, 3 * SMM, 3 * SMM), V(0, 0), V(0, 0), 0))
    call(f"{label}.NearestPoints.shape", lambda: arc_make().NearestPoints(arc_make(), V(0, 0), V(0, 0)))
    call(f"{label}.TransformToPolygon", lambda: (lambda poly: (arc_make().TransformToPolygon(poly, 5000, pcbnew.ERROR_INSIDE), dump(poly))[1])(pcbnew.SHAPE_POLY_SET()))
    call(f"{label}.GetClearance", lambda: arc_make().GetClearance(pcbnew.SHAPE_RECT(0, 8 * SMM, 3 * SMM, 3 * SMM)))
    call(f"{label}.Parse", lambda: arc_make().Parse(5))
    call(f"{label}.GetIndexable", lambda: [arc_make().HasIndexableSubshapes(), arc_make().GetIndexableSubshapeCount()])
call("arc.ctor", lambda: pcbnew.SHAPE_ARC())
call("arc.DefaultAccuracyForPCB", lambda: pcbnew.SHAPE_ARC.DefaultAccuracyForPCB())
call("arc.MIN_PRECISION_IU", lambda: pcbnew.SHAPE_ARC.MIN_PRECISION_IU)
call("arc.ConstructFromStartEndAngle", lambda: construct("ConstructFromStartEndAngle(V(0, 0), V(10 * SMM, 0), pcbnew.EDA_ANGLE(180, pcbnew.DEGREES_T))"))
call("arc.ConstructFromStartEndAngle.width", lambda: construct("ConstructFromStartEndAngle(V(0, 0), V(10 * SMM, 0), pcbnew.EDA_ANGLE(-90, pcbnew.DEGREES_T), 123456.0)"))
call("arc.ConstructFromStartEndCenter", lambda: construct("ConstructFromStartEndCenter(V(0, 0), V(10 * SMM, 0), V(5 * SMM, 0))"))
call("arc.ConstructFromStartEndCenter.cw", lambda: construct("ConstructFromStartEndCenter(V(0, 0), V(10 * SMM, 0), V(5 * SMM, 0), True, 1000.0)"))
call("arc.ConstructFromStartEndCenter.quarter", lambda: construct("ConstructFromStartEndCenter(V(10 * SMM, 0), V(0, 10 * SMM), V(0, 0), False)"))
call("arc.dir", lambda: [name for name in dir(pcbnew.SHAPE_ARC) if not name.startswith("_")])
call("arc.bad.Reverse", lambda: ARCS["half"]().Reverse(5))
call("arc.bad.Collide", lambda: ARCS["half"]().Collide("x"))
call("arc.bad.NearestPoint", lambda: ARCS["half"]().NearestPoint(5))
call("arc.bad.Rotate", lambda: ARCS["half"]().Rotate(5))
call("arc.bad.ConvertToPolyline", lambda: ARCS["half"]().ConvertToPolyline("x"))
call("arc.bad.Mirror", lambda: ARCS["half"]().Mirror(5))
call("arc.bad.IntersectLine", lambda: ARCS["half"]().IntersectLine(SEG(V(0, 0), V(1, 1)), 5))


def ret(value):
    return dump(value) if not isinstance(value, (bool, int, float, str)) and value is not None else value


def on_chain(name, make, function):
    call(name, lambda: (lambda target: (lambda result: [dump(result), dump(target)])(function(target)))(make()))


M = SMM
CHAINS = {
    "open": lambda: chain([(0, 0), (10 * M, 0), (10 * M, 10 * M), (0, 10 * M)]),
    "closed": lambda: chain([(0, 0), (10 * M, 0), (10 * M, 10 * M), (0, 10 * M)], True),
    "tri": lambda: chain([(0, 0), (6 * M, 0), (3 * M, 5 * M)], True),
    "arc": arc_chain,
    "arcclosed": lambda: (lambda c: (c.SetClosed(True), c)[1])(arc_chain()),
    "dups": lambda: chain([(0, 0), (M, 0), (2 * M, 0), (2 * M, 0), (5 * M, 0), (5 * M, 5 * M), (5 * M, 10 * M), (0, 10 * M)]),
    "bowtie": lambda: chain([(0, 0), (10 * M, 10 * M), (10 * M, 0), (0, 10 * M)], True),
    "single": lambda: chain([(M, M)]),
    "empty": lambda: chain([]),
    "wide": lambda: (lambda c: (c.SetWidth(300000), c)[1])(chain([(0, 0), (10 * M, 0), (10 * M, 5 * M)])),
}
GETTERS = {
    "PointCount": lambda c: c.PointCount(),
    "SegmentCount": lambda c: c.SegmentCount(),
    "ShapeCount": lambda c: c.ShapeCount(),
    "ArcCount": lambda c: c.ArcCount(),
    "IsClosed": lambda c: c.IsClosed(),
    "Width": lambda c: c.Width(),
    "Length": lambda c: c.Length(),
    "Area": lambda c: [c.Area(), c.Area(False)],
    "BBox": lambda c: [c.BBox(), c.BBox(5000)],
    "Centre": lambda c: c.Centre(),
    "Type": lambda c: [c.Type(), c.TypeName()],
    "IsSolid": lambda c: c.IsSolid(),
    "IsNull": lambda c: c.IsNull(),
    "CLastPoint": lambda c: c.CLastPoint(),
    "CPoints": lambda c: [type(c.CPoints()).__name__, len(c.CPoints())],
    "CArcs": lambda c: type(c.CArcs()).__name__,
    "CShapes": lambda c: type(c.CShapes()).__name__,
    "SelfIntersecting": lambda c: type(c.SelfIntersecting()).__name__,
    "SelfIntersectingWithArcs": lambda c: type(c.SelfIntersectingWithArcs()).__name__,
    "Format": lambda c: c.Format(),
    "Format.false": lambda c: c.Format(False),
    "Clone": lambda c: [type(c.Clone()).__name__, dump(c.Clone().Cast())],
    "GetCachedBBox": lambda c: c.GetCachedBBox(),
    "GenerateBBoxCache": lambda c: (c.GenerateBBoxCache(), c.GetCachedBBox())[1],
    "Reverse": lambda c: dump(c.Reverse()),
    "Simplify2.true": lambda c: dump(c.Simplify2()),
    "ReservePoints": lambda c: c.ReservePoints(100),
    "GetPointCount": lambda c: [c.GetPointCount(), c.GetSegmentCount()],
    "RemoveDuplicatePoints": lambda c: c.RemoveDuplicatePoints(),
    "GetIndexable": lambda c: [c.HasIndexableSubshapes(), c.GetIndexableSubshapeCount()],
}
SAFE_ON_SMALL = ("PointCount", "SegmentCount", "ShapeCount", "ArcCount", "IsClosed", "Width", "Length", "Area", "Type", "IsSolid", "IsNull", "CPoints", "CArcs", "CShapes", "Format", "Format.false", "GetPointCount", "BBox")
for chain_name, chain_make in CHAINS.items():
    for getter_name, getter in GETTERS.items():
        if chain_name in ("empty", "single") and getter_name not in SAFE_ON_SMALL:
            continue
        on_chain(f"chain.{chain_name}.{getter_name}", chain_make, getter)

INDEXED = {
    "CPoint": lambda c, i: sv(c.CPoint(i)),
    "GetPoint": lambda c, i: sv(c.GetPoint(i)),
    "Segment": lambda c, i: c.Segment(i),
    "CSegment": lambda c, i: c.CSegment(i),
    "GetSegment": lambda c, i: c.GetSegment(i),
    "NextShape": lambda c, i: c.NextShape(i),
    "ArcIndex": lambda c, i: c.ArcIndex(i),
    "IsArcSegment": lambda c, i: c.IsArcSegment(i),
    "IsArcStart": lambda c, i: c.IsArcStart(i),
    "IsArcEnd": lambda c, i: c.IsArcEnd(i),
    "IsPtOnArc": lambda c, i: c.IsPtOnArc(i),
    "IsSharedPt": lambda c, i: c.IsSharedPt(i),
}
for chain_name in ("open", "closed", "arc", "arcclosed", "dups"):
    for method_name, accessor in INDEXED.items():
        for index in (0, 1, 2, -1):
            on_chain(f"chain.{chain_name}.{method_name}.{index}", CHAINS[chain_name], lambda c: accessor(c, index) if index >= 0 or c.IsClosed() or method_name in ("CPoint", "GetPoint") else "skip")
for index in (0, 1):
    on_chain(f"chain.arc.Arc.{index}", CHAINS["arc"], lambda c: dump(c.Arc(index)) if index < c.ArcCount() else "skip")

POINTS = {"on": V(5 * M, 0), "off": V(5 * M, 2 * M), "corner": V(10 * M, 0), "far": V(30 * M, 30 * M), "inside": V(5 * M, 5 * M), "origin": V(0, 0)}
POINT_METHODS = {
    "Find": lambda c, p: [c.Find(p), c.Find(p, 1000)],
    "FindSegment": lambda c, p: [c.FindSegment(p), c.FindSegment(p, 3 * M)],
    "PathLength": lambda c, p: [c.PathLength(p), c.PathLength(p, 0)],
    "NearestPoint": lambda c, p: [c.NearestPoint(p), c.NearestPoint(p, False)],
    "NearestSegment": lambda c, p: c.NearestSegment(p),
    "Distance": lambda c, p: [c.Distance(p), c.Distance(p, True), c.Distance(p, False)],
    "SquaredDistance": lambda c, p: [c.SquaredDistance(p), c.SquaredDistance(p, True)],
    "PointInside": lambda c, p: [c.PointInside(p), c.PointInside(p, 1000), c.PointInside(p, 0, True)],
    "PointOnEdge": lambda c, p: [c.PointOnEdge(p), c.PointOnEdge(p, 3 * M)],
    "EdgeContainingPoint": lambda c, p: [c.EdgeContainingPoint(p), c.EdgeContainingPoint(p, 3 * M)],
    "CheckClearance": lambda c, p: [c.CheckClearance(p, 1000), c.CheckClearance(p, 3 * M)],
    "Collide": lambda c, p: [c.Collide(p), c.Collide(p, 2 * M), c.Collide(p, 0, None, None)],
}
for chain_name in ("open", "closed", "arc", "tri", "wide"):
    for method_name, method in POINT_METHODS.items():
        for point_name, point in POINTS.items():
            on_chain(f"chain.{chain_name}.{method_name}.{point_name}", CHAINS[chain_name], lambda c: method(c, point))
    on_chain(f"chain.{chain_name}.PointAlong", CHAINS[chain_name], lambda c: [sv(c.PointAlong(0)), sv(c.PointAlong(3 * M)), sv(c.PointAlong(15 * M))])
for chain_name in ("open", "closed", "arc"):
    for seg_name, seg in (("cross", SEG(V(5 * M, -3 * M), V(5 * M, 3 * M))), ("miss", SEG(V(30 * M, 30 * M), V(40 * M, 40 * M))), ("along", SEG(V(-2 * M, 0), V(4 * M, 0)))):
        on_chain(f"chain.{chain_name}.Collide.seg.{seg_name}", CHAINS[chain_name], lambda c: [c.Collide(seg), c.Collide(seg, M)])
        on_chain(f"chain.{chain_name}.Intersects.seg.{seg_name}", CHAINS[chain_name], lambda c: c.Intersects(seg))
        on_chain(f"chain.{chain_name}.Intersect.seg.{seg_name}", CHAINS[chain_name], lambda c: c.Intersect(seg, pcbnew.VECTOR_VECTOR2I()))
        on_chain(f"chain.{chain_name}.NearestPoint.seg.{seg_name}", CHAINS[chain_name], lambda c: c.NearestPoint(seg, 0))
    on_chain(f"chain.{chain_name}.Intersects.chain", CHAINS[chain_name], lambda c: [c.Intersects(chain([(5 * M, -3 * M), (5 * M, 3 * M)])), c.Intersects(chain([(40 * M, 40 * M), (50 * M, 50 * M)]))])
    on_chain(f"chain.{chain_name}.Intersect.chain", CHAINS[chain_name], lambda c: c.Intersect(chain([(5 * M, -3 * M), (5 * M, 3 * M)]), pcbnew.VECTOR_VECTOR2I()))
    on_chain(f"chain.{chain_name}.CompareGeometry", CHAINS[chain_name], lambda c: [c.CompareGeometry(CHAINS[chain_name]()), c.CompareGeometry(chain([(0, 0), (1, 1)])), c.CompareGeometry(CHAINS[chain_name](), True, 5)])
    on_chain(f"chain.{chain_name}.ClosestSegmentsFast", CHAINS[chain_name], lambda c: c.ClosestSegmentsFast(chain([(5 * M, 20 * M), (7 * M, 20 * M)]), V(0, 0), V(0, 0)))
    on_chain(f"chain.{chain_name}.ClosestPoints", CHAINS[chain_name], lambda c: c.ClosestPoints(chain([(5 * M, 20 * M), (7 * M, 20 * M)]), V(0, 0), V(0, 0)))
    on_chain(f"chain.{chain_name}.Collide.chain", CHAINS[chain_name], lambda c: c.Collide(chain([(5 * M, 20 * M), (7 * M, 20 * M)])))
    on_chain(f"chain.{chain_name}.NearestPoints.chain", CHAINS[chain_name], lambda c: c.NearestPoints(chain([(5 * M, 20 * M), (7 * M, 20 * M)]), V(0, 0), V(0, 0)))
    on_chain(f"chain.{chain_name}.GetClearance", CHAINS[chain_name], lambda c: c.GetClearance(chain([(5 * M, 20 * M), (7 * M, 20 * M)])))
for chain_name in ("closed", "arcclosed", "tri", "bowtie"):
    on_chain(f"chain.{chain_name}.TransformToPolygon", CHAINS[chain_name], lambda c: (lambda poly: (c.TransformToPolygon(poly, 5000, pcbnew.ERROR_INSIDE), poly)[1])(pcbnew.SHAPE_POLY_SET()))

on_chain("chain.open.Split.point", CHAINS["open"], lambda c: c.Split(V(5 * M, 0)))
on_chain("chain.open.Split.exact", CHAINS["open"], lambda c: c.Split(V(5 * M, 0), True))
on_chain("chain.open.Split.vertex", CHAINS["open"], lambda c: c.Split(V(10 * M, 0)))
on_chain("chain.open.Split.vertex.exact", CHAINS["open"], lambda c: c.Split(V(10 * M, 0), True))
on_chain("chain.open.Split.off", CHAINS["open"], lambda c: c.Split(V(5 * M, 2 * M)))
on_chain("chain.arc.Split.onarc", CHAINS["arc"], lambda c: c.Split(V(0, M)))
on_chain("chain.arc.Split.line", CHAINS["arc"], lambda c: c.Split(V(2 * M, -M)))
on_chain("chain.open.Split.three", CHAINS["open"], lambda c: (lambda pre, mid, post: (c.Split(V(2 * M, 0), V(10 * M, 4 * M), pre, mid, post), [dump(pre), dump(mid), dump(post)]))(chain([]), chain([]), chain([])))
on_chain("chain.arc.Split.three", CHAINS["arc"], lambda c: (lambda pre, mid, post: (c.Split(V(-M, 0), V(2 * M, -M), pre, mid, post), [dump(pre), dump(mid), dump(post)]))(chain([]), chain([]), chain([])))

MUTATIONS = {
    "Append.xy": lambda c: c.Append(3 * M, 3 * M),
    "Append.xy.dup": lambda c: [c.Append(3 * M, 3 * M), c.Append(3 * M, 3 * M), c.Append(3 * M, 3 * M, True)],
    "Append.point": lambda c: c.Append(V(7 * M, 7 * M)),
    "Append.point.same": lambda c: [c.Append(c.CPoint(0)), c.Append(c.CLastPoint(), False), c.Append(c.CLastPoint(), True)],
    "Append.chain": lambda c: c.Append(chain([(20 * M, 20 * M), (30 * M, 20 * M)])),
    "Append.chain.touching": lambda c: c.Append(chain([(c.CLastPoint().x, c.CLastPoint().y), (30 * M, 20 * M)])),
    "Append.arc": lambda c: c.Append(make_arc(10 * M, 0, 12 * M, M, 14 * M, 0)),
    "Append.arc.error": lambda c: c.Append(make_arc(10 * M, 0, 12 * M, M, 14 * M, 0), 1000),
    "Append.chainarc": lambda c: c.Append(arc_chain()),
    "Insert.point": lambda c: c.Insert(1, V(4 * M, 4 * M)),
    "Insert.end": lambda c: c.Insert(c.PointCount(), V(4 * M, 4 * M)),
    "Insert.arc": lambda c: c.Insert(1, make_arc(0, M, M, 2 * M, 2 * M, M)),
    "Insert.arc.error": lambda c: c.Insert(1, make_arc(0, M, M, 2 * M, 2 * M, M), 500),
    "Remove.one": lambda c: c.Remove(1),
    "Remove.range": lambda c: c.Remove(1, 2),
    "Remove.all": lambda c: c.Remove(0, c.PointCount() - 1),
    "Remove.last": lambda c: c.Remove(-1),
    "RemoveShape": lambda c: c.RemoveShape(1),
    "RemoveShape.zero": lambda c: c.RemoveShape(0),
    "Replace.point": lambda c: c.Replace(1, 2, V(5 * M, 5 * M)),
    "Replace.point.one": lambda c: c.Replace(1, 1, V(5 * M, 5 * M)),
    "Replace.chain": lambda c: c.Replace(1, 2, chain([(2 * M, 2 * M), (3 * M, 3 * M), (4 * M, 4 * M)])),
    "Replace.chain.arc": lambda c: c.Replace(0, 1, arc_chain()),
    "SetPoint": lambda c: c.SetPoint(1, V(3 * M, 3 * M)),
    "SetPoint.last": lambda c: c.SetPoint(c.PointCount() - 1, V(3 * M, 3 * M)),
    "SetPoint.neg": lambda c: c.SetPoint(-1, V(3 * M, 3 * M)),
    "SetClosed.true": lambda c: c.SetClosed(True),
    "SetClosed.false": lambda c: c.SetClosed(False),
    "SetWidth": lambda c: (c.SetWidth(400000), c.Width()),
    "Clear": lambda c: c.Clear(),
    "ClearArcs": lambda c: c.ClearArcs(),
    "Simplify": lambda c: c.Simplify(),
    "Simplify.tolerance": lambda c: c.Simplify(2 * M),
    "Simplify2.false": lambda c: c.Simplify2(False),
    "RemoveDuplicatePoints": lambda c: c.RemoveDuplicatePoints(),
    "Slice": lambda c: dump(c.Slice(0, 1)),
    "Slice.mid": lambda c: dump(c.Slice(1, 2)),
    "Slice.error": lambda c: dump(c.Slice(0, 2, 1000)),
    "Slice.all": lambda c: dump(c.Slice(0, -1)),
    "Move": lambda c: c.Move(V(1000, 2000)),
    "Rotate": lambda c: c.Rotate(pcbnew.EDA_ANGLE(30, pcbnew.DEGREES_T)),
    "Rotate.center": lambda c: c.Rotate(pcbnew.EDA_ANGLE(90, pcbnew.DEGREES_T), V(M, M)),
    "Mirror.lr": lambda c: c.Mirror(V(M, 0), pcbnew.FLIP_DIRECTION_LEFT_RIGHT),
    "Mirror.tb": lambda c: c.Mirror(V(0, M), pcbnew.FLIP_DIRECTION_TOP_BOTTOM),
    "Mirror.seg": lambda c: c.Mirror(SEG(V(0, M), V(M, 2 * M))),
    "Reverse": lambda c: dump(c.Reverse()),
    "OffsetLine": lambda c: (lambda left, right: (c.OffsetLine(M, pcbnew.CORNER_STRATEGY_ROUND_ALL_CORNERS, 1000, left, right), dump(left), dump(right)))(chain([]), chain([])),
    "OffsetLine.simplify": lambda c: (lambda left, right: (c.OffsetLine(M, pcbnew.CORNER_STRATEGY_CHAMFER_ALL_CORNERS, 1000, left, right, True), dump(left), dump(right)))(chain([]), chain([])),
    "ClosestPoints.self": lambda c: c.ClosestPoints(c, V(0, 0), V(0, 0)),
}
for chain_name in ("open", "closed", "arc", "dups", "tri"):
    for mutation_name, mutation in MUTATIONS.items():
        if mutation_name.startswith("Insert.arc"):
            continue
        on_chain(f"chain.{chain_name}.{mutation_name}", CHAINS[chain_name], mutation)

call("chain.ctor.empty", lambda: dump(pcbnew.SHAPE_LINE_CHAIN()))
call("chain.ctor.copy", lambda: dump(pcbnew.SHAPE_LINE_CHAIN(CHAINS["arc"]())))
call("chain.ctor.points", lambda: dump(pcbnew.SHAPE_LINE_CHAIN([V(0, 0), V(M, 0), V(M, M)], True)))
call("chain.ctor.points.open", lambda: dump(pcbnew.SHAPE_LINE_CHAIN([V(0, 0), V(M, 0)])))
call("chain.ctor.vector", lambda: dump(pcbnew.SHAPE_LINE_CHAIN(pcbnew.VECTOR_VECTOR2I([V(0, 0), V(M, 0)]), True)))
call("chain.ctor.ints", lambda: dump(pcbnew.SHAPE_LINE_CHAIN(pcbnew.intVector([0, 0, M, 0, M, M]))))
call("chain.ctor.arc", lambda: dump(pcbnew.SHAPE_LINE_CHAIN(ARCS["half"]())))
call("chain.ctor.arc.closed", lambda: dump(pcbnew.SHAPE_LINE_CHAIN(ARCS["half"](), True)))
call("chain.ctor.arc.error", lambda: dump(pcbnew.SHAPE_LINE_CHAIN(ARCS["half"](), False, 100000)))
call("chain.ctor.bad", lambda: pcbnew.SHAPE_LINE_CHAIN(5))
call("chain.ctor.bad.two", lambda: pcbnew.SHAPE_LINE_CHAIN(1, 2, 3, 4))
call("chain.dir", lambda: [name for name in dir(pcbnew.SHAPE_LINE_CHAIN) if not name.startswith("_")])
call("chain.base.dir", lambda: [name for name in dir(pcbnew.SHAPE_LINE_CHAIN_BASE) if not name.startswith("_")])
call("chain.base.ctor", lambda: pcbnew.SHAPE_LINE_CHAIN_BASE())
call("chain.base.mro", lambda: [klass.__name__ for klass in pcbnew.SHAPE_LINE_CHAIN.__mro__])
call("chain.base.unbound", lambda: [pcbnew.SHAPE_LINE_CHAIN_BASE.GetPointCount(CHAINS["open"]()), pcbnew.SHAPE_LINE_CHAIN_BASE.GetSegmentCount(CHAINS["open"]()), pcbnew.SHAPE_LINE_CHAIN_BASE.IsClosed(CHAINS["closed"]()), pcbnew.SHAPE_LINE_CHAIN_BASE.GetPoint(CHAINS["open"](), 1), pcbnew.SHAPE_LINE_CHAIN_BASE.GetSegment(CHAINS["open"](), 1)])
call("chain.base.unbound.queries", lambda: [pcbnew.SHAPE_LINE_CHAIN_BASE.PointInside(CHAINS["closed"](), V(M, M)), pcbnew.SHAPE_LINE_CHAIN_BASE.PointOnEdge(CHAINS["closed"](), V(M, 0)), pcbnew.SHAPE_LINE_CHAIN_BASE.EdgeContainingPoint(CHAINS["closed"](), V(M, 0)), pcbnew.SHAPE_LINE_CHAIN_BASE.SquaredDistance(CHAINS["closed"](), V(M, 20 * M)), pcbnew.SHAPE_LINE_CHAIN_BASE.Collide(CHAINS["closed"](), V(M, M)), pcbnew.SHAPE_LINE_CHAIN_BASE.GetCachedBBox(CHAINS["closed"]())])
for bad_name, bad_call in (
    ("Append.string", lambda c: c.Append("x")),
    ("Append.none", lambda c: c.Append(None)),
    ("Append.float", lambda c: c.Append(1.5, 2)),
    ("Append.big", lambda c: c.Append(1 << 40, 0)),
    ("Insert.negative", lambda c: c.Insert(-1, V(0, 0))),
    ("Insert.bad", lambda c: c.Insert("x", V(0, 0))),
    ("SetPoint.bad", lambda c: c.SetPoint("x", V(0, 0))),
    ("SetPoint.point", lambda c: c.SetPoint(0, 5)),
    ("SetClosed.bad", lambda c: c.SetClosed(5)),
    ("Simplify.bad", lambda c: c.Simplify("x")),
    ("Slice.bad", lambda c: c.Slice(0)),
    ("Split.bad", lambda c: c.Split(5)),
    ("Rotate.bad", lambda c: c.Rotate(5)),
    ("Mirror.bad", lambda c: c.Mirror(5)),
    ("OffsetLine.bad", lambda c: c.OffsetLine(1, 2, 3)),
    ("Remove.bad", lambda c: c.Remove("x")),
    ("Remove.three", lambda c: c.Remove(1, 2, 3)),
    ("Replace.bad", lambda c: c.Replace(0, 1, 5)),
    ("PointInside.bad", lambda c: c.PointInside(5)),
    ("PointInside.extra", lambda c: c.PointInside(V(0, 0), 0, False, 5)),
    ("Intersect.bad", lambda c: c.Intersect(5, 6)),
    ("Area.bad", lambda c: c.Area("x")),
    ("Distance.bad", lambda c: c.Distance("x")),
    ("Find.bad", lambda c: c.Find(5)),
    ("CPoint.bad", lambda c: c.CPoint("x")),
    ("Arc.bad", lambda c: c.Arc("x")),
    ("Length.extra", lambda c: c.Length(1)),
    ("ClearArcs.extra", lambda c: c.ClearArcs(1)),
):
    on_chain(f"chain.bad.{bad_name}", CHAINS["open"], bad_call)


def rect_chain(x, y, w, h):
    return chain([(x, y), (x + w, y), (x + w, y + h), (x, y + h)], True)


def poly_two():
    poly = poly_rect(0, 0, 10 * M, 10 * M, [(2 * M, 2 * M, 3 * M, 3 * M)])
    poly.AddOutline(rect_chain(20 * M, 0, 5 * M, 5 * M))
    return poly


def poly_arc():
    outline = arc_chain()
    outline.SetClosed(True)
    poly = pcbnew.SHAPE_POLY_SET()
    poly.AddOutline(outline)
    return poly


POLYS = {
    "rect": lambda: poly_rect(0, 0, 10 * M, 10 * M),
    "holed": lambda: poly_rect(0, 0, 10 * M, 10 * M, [(2 * M, 2 * M, 3 * M, 3 * M)]),
    "two": poly_two,
    "empty": lambda: pcbnew.SHAPE_POLY_SET(),
    "arc": poly_arc,
}
PGETTERS = {
    "OutlineCount": lambda p: p.OutlineCount(),
    "HoleCount": lambda p: p.HoleCount(0),
    "VertexCount": lambda p: [p.VertexCount(), p.VertexCount(0), p.VertexCount(0, -1)],
    "FullPointCount": lambda p: p.FullPointCount(),
    "TotalVertices": lambda p: p.TotalVertices(),
    "ArcCount": lambda p: p.ArcCount(),
    "IsEmpty": lambda p: p.IsEmpty(),
    "HasHoles": lambda p: p.HasHoles(),
    "HasTouchingHoles": lambda p: p.HasTouchingHoles(),
    "IsSelfIntersecting": lambda p: p.IsSelfIntersecting(),
    "IsPolygonSelfIntersecting": lambda p: p.IsPolygonSelfIntersecting(0),
    "Area": lambda p: p.Area(),
    "BBox": lambda p: [p.BBox(), p.BBox(5000)],
    "BBoxFromCaches": lambda p: (p.BuildBBoxCaches(), p.BBoxFromCaches())[1],
    "Format": lambda p: p.Format(),
    "Type": lambda p: [p.Type(), p.TypeName()],
    "IsSolid": lambda p: p.IsSolid(),
    "IsNull": lambda p: p.IsNull(),
    "Centre": lambda p: p.Centre(),
    "Clone": lambda p: [type(p.Clone()).__name__, dump(p.Clone().Cast())],
    "CloneDropTriangulation": lambda p: dump(p.CloneDropTriangulation()),
    "GetIndexable": lambda p: [p.HasIndexableSubshapes(), p.GetIndexableSubshapeCount()],
    "CPolygons": lambda p: type(p.CPolygons()).__name__,
    "CPolygon": lambda p: type(p.CPolygon(0)).__name__,
    "Polygon": lambda p: type(p.Polygon(0)).__name__,
    "Iterate": lambda p: [type(p.Iterate()).__name__, type(p.CIterate()).__name__, type(p.IterateWithHoles()).__name__, type(p.IterateSegments()).__name__],
    "GetHash": lambda p: type(p.GetHash()).__name__,
    "Triangulation": lambda p: [p.TriangulatedPolyCount(), p.IsTriangulationUpToDate()],
    "UnitSet": lambda p: dump(p.UnitSet(0)),
    "Subset": lambda p: dump(p.Subset(0, 1)),
    "COutline": lambda p: dump(p.COutline(0)) if p.OutlineCount() else "skip",
    "CHole": lambda p: dump(p.CHole(0, 0)) if p.OutlineCount() and p.HoleCount(0) else "skip",
    "CVertex": lambda p: [sv(p.CVertex(0, 0, -1)), sv(p.CVertex(2))] if p.OutlineCount() else "skip",
    "IsVertexInHole": lambda p: [p.IsVertexInHole(i) for i in range(p.TotalVertices())],
}
for poly_name, poly_make in POLYS.items():
    for getter_name, getter in PGETTERS.items():
        if poly_name == "empty" and getter_name in ("HoleCount", "IsPolygonSelfIntersecting", "UnitSet", "Subset", "CPolygon", "Polygon", "COutline"):
            continue
        on_chain(f"poly.{poly_name}.{getter_name}", poly_make, getter)
PPOINTS = {"inside": V(1 * M, 1 * M), "hole": V(3 * M, 3 * M), "outside": V(30 * M, 30 * M), "edge": V(5 * M, 0), "second": V(22 * M, 2 * M)}
PQUERY = {
    "Contains": lambda p, pt: [p.Contains(pt), p.Contains(pt, 0), p.Contains(pt, -1, 1000), p.Contains(pt, -1, 0, True)],
    "PointInside": lambda p, pt: [p.PointInside(pt), p.PointInside(pt, 1000), p.PointInside(pt, 0, True)],
    "PointOnEdge": lambda p, pt: [p.PointOnEdge(pt), p.PointOnEdge(pt, M)],
    "Distance": lambda p, pt: p.Distance(pt),
    "SquaredDistance": lambda p, pt: [p.SquaredDistance(pt), p.SquaredDistance(pt, False)],
    "Collide.point": lambda p, pt: [p.Collide(pt), p.Collide(pt, M), p.Collide(pt, 0, None, None)],
}
for poly_name in ("rect", "holed", "two", "arc"):
    for query_name, query in PQUERY.items():
        for point_name, point in PPOINTS.items():
            on_chain(f"poly.{poly_name}.{query_name}.{point_name}", POLYS[poly_name], lambda p: query(p, point))
    on_chain(f"poly.{poly_name}.Collide.seg", POLYS[poly_name], lambda p: [p.Collide(SEG(V(-M, 5 * M), V(30 * M, 5 * M))), p.Collide(SEG(V(40 * M, 40 * M), V(50 * M, 50 * M)), M)])
    on_chain(f"poly.{poly_name}.Collide.shape", POLYS[poly_name], lambda p: [p.Collide(pcbnew.SHAPE_RECT(M, M, M, M)), p.Collide(pcbnew.SHAPE_RECT(40 * M, 40 * M, M, M))])
    on_chain(f"poly.{poly_name}.SquaredDistanceToSeg", POLYS[poly_name], lambda p: p.SquaredDistanceToSeg(SEG(V(-M, 5 * M), V(-2 * M, 5 * M)), V(0, 0)))
    on_chain(f"poly.{poly_name}.SquaredDistanceToPolygon", POLYS[poly_name], lambda p: p.SquaredDistanceToPolygon(V(-M, 5 * M), 0, V(0, 0)))
    on_chain(f"poly.{poly_name}.NearestPoints", POLYS[poly_name], lambda p: p.NearestPoints(pcbnew.SHAPE_RECT(40 * M, 40 * M, M, M), V(0, 0), V(0, 0)))
    on_chain(f"poly.{poly_name}.GetClearance", POLYS[poly_name], lambda p: p.GetClearance(pcbnew.SHAPE_RECT(40 * M, 40 * M, M, M)))
    on_chain(f"poly.{poly_name}.GenerateHatchLines", POLYS[poly_name], lambda p: type(p.GenerateHatchLines([0.5], M, 20 * M)).__name__)
    on_chain(f"poly.{poly_name}.TransformToPolygon", POLYS[poly_name], lambda p: (lambda buffer: (p.TransformToPolygon(buffer, 5000, pcbnew.ERROR_INSIDE), buffer)[1])(pcbnew.SHAPE_POLY_SET()))
    on_chain(f"poly.{poly_name}.GetArcs", POLYS[poly_name], lambda p: p.GetArcs(5))
    on_chain(f"poly.{poly_name}.GetNeighbourIndexes", POLYS[poly_name], lambda p: p.GetNeighbourIndexes(1, 0, 0))
    on_chain(f"poly.{poly_name}.GetRelativeIndices", POLYS[poly_name], lambda p: p.GetRelativeIndices(1, 5))
    on_chain(f"poly.{poly_name}.CollideVertex", POLYS[poly_name], lambda p: p.CollideVertex(V(0, 0), None, 0))
    on_chain(f"poly.{poly_name}.CollideEdge", POLYS[poly_name], lambda p: p.CollideEdge(V(5 * M, 0), None, 0))
    on_chain(f"poly.{poly_name}.CacheTriangulation", POLYS[poly_name], lambda p: (p.CacheTriangulation(), [p.TriangulatedPolyCount(), p.IsTriangulationUpToDate()])[1])
    on_chain(f"poly.{poly_name}.TriangulatedPolygon", POLYS[poly_name], lambda p: (p.CacheTriangulation(), type(p.TriangulatedPolygon(0)).__name__)[1])
OTHER = lambda: poly_rect(5 * M, 5 * M, 10 * M, 10 * M)
PMUT = {
    "NewOutline": lambda p: [p.NewOutline(), p.Append(M, M), p.Append(2 * M, M), p.Append(2 * M, 2 * M)],
    "NewHole": lambda p: [p.NewHole(), p.NewHole(0), p.Append(3 * M, 3 * M, 0, 0), p.Append(4 * M, 3 * M, 0, 0), p.Append(4 * M, 4 * M, 0, 0)],
    "Append.xy": lambda p: p.Append(3 * M, 3 * M),
    "Append.xy.full": lambda p: p.Append(3 * M, 3 * M, 0, -1, True),
    "Append.vector": lambda p: p.Append(V(3 * M, 3 * M), 0, -1),
    "Append.set": lambda p: p.Append(OTHER()),
    "Append.arc": lambda p: p.Append(make_arc(10 * M, 0, 12 * M, M, 14 * M, 0), 0, -1),
    "Append.arc.error": lambda p: p.Append(make_arc(10 * M, 0, 12 * M, M, 14 * M, 0), 0, -1, 1000),
    "AddOutline": lambda p: p.AddOutline(rect_chain(30 * M, 30 * M, M, M)),
    "AddHole": lambda p: p.AddHole(rect_chain(M, M, M, M)),
    "AddHole.outline": lambda p: p.AddHole(rect_chain(M, M, M, M), 0),
    "InsertVertex": lambda p: p.InsertVertex(1, V(5 * M, -M)),
    "RemoveVertex": lambda p: p.RemoveVertex(1),
    "SetVertex": lambda p: p.SetVertex(1, V(11 * M, 0)),
    "RemoveAllContours": lambda p: p.RemoveAllContours(),
    "RemoveContour": lambda p: p.RemoveContour(1, 0) if p.HoleCount(0) else "skip",
    "RemoveOutline": lambda p: p.RemoveOutline(0),
    "RemoveNullSegments": lambda p: p.RemoveNullSegments(),
    "DeletePolygon": lambda p: p.DeletePolygon(0),
    "DeletePolygonAndTriangulationData": lambda p: p.DeletePolygonAndTriangulationData(0),
    "ClearArcs": lambda p: p.ClearArcs(),
    "Simplify": lambda p: p.Simplify(),
    "SimplifyOutlines": lambda p: p.SimplifyOutlines(M),
    "Fracture": lambda p: p.Fracture(),
    "Fracture.false": lambda p: p.Fracture(False),
    "Unfracture": lambda p: (p.Fracture(), p.Unfracture())[1],
    "RebuildHolesFromContours": lambda p: p.RebuildHolesFromContours(),
    "NormalizeAreaOutlines": lambda p: p.NormalizeAreaOutlines(),
    "BooleanAdd": lambda p: p.BooleanAdd(OTHER()),
    "BooleanSubtract": lambda p: p.BooleanSubtract(OTHER()),
    "BooleanIntersection": lambda p: p.BooleanIntersection(OTHER()),
    "BooleanXor": lambda p: p.BooleanXor(OTHER()),
    "BooleanAdd.two": lambda p: p.BooleanAdd(poly_rect(0, 0, 3 * M, 3 * M), OTHER()),
    "BooleanSubtract.two": lambda p: p.BooleanSubtract(poly_rect(0, 0, 3 * M, 3 * M), OTHER()),
    "BooleanIntersection.two": lambda p: p.BooleanIntersection(poly_rect(0, 0, 8 * M, 8 * M), OTHER()),
    "BooleanXor.two": lambda p: p.BooleanXor(poly_rect(0, 0, 8 * M, 8 * M), OTHER()),
    "Inflate": lambda p: p.Inflate(M, pcbnew.CORNER_STRATEGY_ROUND_ALL_CORNERS, 1000),
    "Inflate.chamfer": lambda p: p.Inflate(M, pcbnew.CORNER_STRATEGY_CHAMFER_ALL_CORNERS, 1000, True),
    "Inflate.acute": lambda p: p.Inflate(M, pcbnew.CORNER_STRATEGY_ALLOW_ACUTE_CORNERS, 1000),
    "Deflate": lambda p: p.Deflate(M, pcbnew.CORNER_STRATEGY_ROUND_ALL_CORNERS, 1000),
    "InflateWithLinkedHoles": lambda p: p.InflateWithLinkedHoles(M, pcbnew.CORNER_STRATEGY_ROUND_ALL_CORNERS, 1000),
    "OffsetLineChain": lambda p: p.OffsetLineChain(chain([(0, 0), (10 * M, 0)]), M, pcbnew.CORNER_STRATEGY_ROUND_ALL_CORNERS, 1000, False),
    "Move": lambda p: p.Move(V(1000, 2000)),
    "Rotate": lambda p: p.Rotate(pcbnew.EDA_ANGLE(30, pcbnew.DEGREES_T)),
    "Rotate.center": lambda p: p.Rotate(pcbnew.EDA_ANGLE(90, pcbnew.DEGREES_T), V(M, M)),
    "Mirror.lr": lambda p: p.Mirror(V(M, 0), pcbnew.FLIP_DIRECTION_LEFT_RIGHT),
    "Mirror.tb": lambda p: p.Mirror(V(0, M), pcbnew.FLIP_DIRECTION_TOP_BOTTOM),
    "Scale": lambda p: p.Scale(2.0, 0.5, V(0, 0)),
    "Scale.center": lambda p: p.Scale(1.5, 1.5, V(5 * M, 5 * M)),
    "Chamfer": lambda p: dump(p.Chamfer(M)),
    "Fillet": lambda p: dump(p.Fillet(M, 1000)),
    "UpdateTriangulationDataHash": lambda p: p.UpdateTriangulationDataHash(),
}
for poly_name in ("rect", "holed", "two", "arc"):
    for mutation_name, mutation in PMUT.items():
        if poly_name == "arc" and mutation_name.startswith("Boolean"):
            continue
        on_chain(f"poly.{poly_name}.{mutation_name}", POLYS[poly_name], mutation)
on_chain("poly.empty.NewOutline", POLYS["empty"], lambda p: [p.NewOutline(), p.Append(0, 0), p.Append(M, 0), p.Append(M, M)])
on_chain("poly.empty.BooleanAdd", POLYS["empty"], lambda p: p.BooleanAdd(OTHER()))
on_chain("poly.empty.AddOutline", POLYS["empty"], lambda p: p.AddOutline(rect_chain(0, 0, M, M)))
call("poly.ctor.empty", lambda: dump(pcbnew.SHAPE_POLY_SET()))
call("poly.ctor.copy", lambda: dump(pcbnew.SHAPE_POLY_SET(POLYS["holed"]())))
call("poly.ctor.chain", lambda: dump(pcbnew.SHAPE_POLY_SET(rect_chain(0, 0, M, M))))
call("poly.ctor.bad", lambda: pcbnew.SHAPE_POLY_SET(5))
call("poly.dir", lambda: [name for name in dir(pcbnew.SHAPE_POLY_SET) if not name.startswith("_")])
call("poly.bad.Append", lambda: POLYS["rect"]().Append("x"))
call("poly.bad.Outline", lambda: POLYS["rect"]().Outline("x"))
call("poly.bad.Inflate", lambda: POLYS["rect"]().Inflate(1, 2))
call("poly.bad.Boolean", lambda: POLYS["rect"]().BooleanAdd(5))
call("poly.bad.Contains", lambda: POLYS["rect"]().Contains(5))
call("poly.bad.Move", lambda: POLYS["rect"]().Move(5))
call("poly.bad.Scale", lambda: POLYS["rect"]().Scale("x", 1, V(0, 0)))
call("poly.bad.AddHole", lambda: POLYS["rect"]().AddHole(5))
call("poly.bad.ChamferPolygon", lambda: POLYS["rect"]().ChamferPolygon("x", 0))
call("poly.bad.FilletPolygon", lambda: POLYS["rect"]().FilletPolygon(1, "x", 0))
call("poly.bad.Mirror", lambda: POLYS["rect"]().Mirror(V(0, 0)))

SIMPLES = {"tri": lambda: pcbnew.SHAPE_SIMPLE(chain([(0, 0), (6 * M, 0), (3 * M, 5 * M)], True)), "empty": lambda: pcbnew.SHAPE_SIMPLE(), "open": lambda: pcbnew.SHAPE_SIMPLE(chain([(0, 0), (6 * M, 0), (6 * M, 4 * M)]))}


def simple_append():
    simple = pcbnew.SHAPE_SIMPLE()
    simple.Append(0, 0)
    simple.Append(V(M, 0))
    simple.Append(M, M)
    return simple


SIMPLES["built"] = simple_append
SGETTERS = {
    "PointCount": lambda s: s.PointCount(),
    "GetPointCount": lambda s: s.GetPointCount(),
    "GetSegmentCount": lambda s: s.GetSegmentCount(),
    "IsClosed": lambda s: s.IsClosed(),
    "BBox": lambda s: [s.BBox(), s.BBox(1000)],
    "GetCachedBBox": lambda s: s.GetCachedBBox(),
    "Centre": lambda s: s.Centre(),
    "Type": lambda s: [s.Type(), s.TypeName()],
    "IsSolid": lambda s: s.IsSolid(),
    "IsNull": lambda s: s.IsNull(),
    "Format": lambda s: [s.Format(), s.Format(False)],
    "Clone": lambda s: [type(s.Clone()).__name__, dump(s.Clone().Cast())],
    "Vertices": lambda s: dump(s.Vertices()),
    "GetWidth": lambda s: s.GetWidth(),
    "GetStart": lambda s: [s.GetStart(), s.GetEnd()],
    "GetIndexable": lambda s: [s.HasIndexableSubshapes(), s.GetIndexableSubshapeCount()],
    "CPoint": lambda s: [sv(s.CPoint(i)) for i in range(s.PointCount())],
    "CDPoint": lambda s: [s.CDPoint(i) for i in range(s.PointCount())],
    "GetPoint": lambda s: [sv(s.GetPoint(i)) for i in range(s.PointCount())],
    "GetSegment": lambda s: [s.GetSegment(i) for i in range(s.GetSegmentCount())],
}
for simple_name, simple_make in SIMPLES.items():
    for getter_name, getter in SGETTERS.items():
        if simple_name == "empty" and getter_name in ("Clone", "Vertices", "BBox", "Centre", "GetCachedBBox", "GetSegment"):
            continue
        on_chain(f"simple.{simple_name}.{getter_name}", simple_make, getter)
    for point_name, point in POINTS.items():
        on_chain(f"simple.{simple_name}.queries.{point_name}", simple_make, lambda s: [s.PointInside(point), s.PointInside(point, 1000), s.PointOnEdge(point), s.PointOnEdge(point, M), s.EdgeContainingPoint(point), s.SquaredDistance(point), s.SquaredDistance(point, True), s.Distance(point), s.Collide(SEG(point, V(point.x + M, point.y)))])
    on_chain(f"simple.{simple_name}.Collide.seg", simple_make, lambda s: [s.Collide(SEG(V(-M, 2 * M), V(10 * M, 2 * M))), s.Collide(SEG(V(40 * M, 40 * M), V(41 * M, 41 * M)), M), s.Collide(SEG(V(0, 0), V(M, M)), 0, None, None)])
    on_chain(f"simple.{simple_name}.Move", simple_make, lambda s: (s.Move(V(1000, 2000)), dump(s.Vertices()))[1])
    on_chain(f"simple.{simple_name}.Rotate", simple_make, lambda s: (s.Rotate(pcbnew.EDA_ANGLE(30, pcbnew.DEGREES_T)), dump(s.Vertices()))[1])
    on_chain(f"simple.{simple_name}.Rotate.center", simple_make, lambda s: (s.Rotate(pcbnew.EDA_ANGLE(90, pcbnew.DEGREES_T), V(M, M)), dump(s.Vertices()))[1])
    on_chain(f"simple.{simple_name}.SetWidth", simple_make, lambda s: (s.SetWidth(5000), s.GetWidth())[1])
    on_chain(f"simple.{simple_name}.Clear", simple_make, lambda s: (s.Clear(), s.PointCount())[1])
    on_chain(f"simple.{simple_name}.Append", simple_make, lambda s: (s.Append(7 * M, 7 * M), s.Append(V(8 * M, 8 * M)), dump(s.Vertices()))[1])
    on_chain(f"simple.{simple_name}.TransformToPolygon", simple_make, lambda s: (lambda poly: (s.TransformToPolygon(poly, 5000, pcbnew.ERROR_INSIDE), poly)[1])(pcbnew.SHAPE_POLY_SET()))
    on_chain(f"simple.{simple_name}.NearestPoints", simple_make, lambda s: s.NearestPoints(pcbnew.SHAPE_RECT(40 * M, 40 * M, M, M), V(0, 0), V(0, 0)))
    on_chain(f"simple.{simple_name}.GetClearance", simple_make, lambda s: s.GetClearance(pcbnew.SHAPE_RECT(40 * M, 40 * M, M, M)))
    on_chain(f"simple.{simple_name}.Parse", simple_make, lambda s: s.Parse(5))
call("simple.ctor.copy", lambda: dump(pcbnew.SHAPE_SIMPLE(SIMPLES["tri"]())))
call("simple.ctor.bad", lambda: pcbnew.SHAPE_SIMPLE(5))
call("simple.dir", lambda: [name for name in dir(pcbnew.SHAPE_SIMPLE) if not name.startswith("_")])
call("simple.mro", lambda: [klass.__name__ for klass in pcbnew.SHAPE_SIMPLE.__mro__])
call("simple.bad.Append", lambda: SIMPLES["tri"]().Append("x"))
call("simple.bad.Collide", lambda: SIMPLES["tri"]().Collide("x"))
call("simple.bad.Collide.point", lambda: SIMPLES["tri"]().Collide(V(0, 0)))
call("simple.bad.PointInside", lambda: SIMPLES["tri"]().PointInside(5))
call("simple.bad.CPoint", lambda: SIMPLES["tri"]().CPoint("x"))
call("simple.bad.Move", lambda: SIMPLES["tri"]().Move(5))
call("simple.bad.Rotate", lambda: SIMPLES["tri"]().Rotate(5))
