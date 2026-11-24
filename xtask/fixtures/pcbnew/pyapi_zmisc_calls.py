ZV = pcbnew.VECTOR2I
ZMM = 1000000


def zchain(chain):
    count = chain.PointCount()
    return [chain.IsClosed(), [[chain.CPoint(index).x, chain.CPoint(index).y] for index in range(count)], chain.ArcCount(), [[chain.IsArcStart(index), chain.IsArcEnd(index)] for index in range(count)]]


def zpoly(poly):
    return [[zchain(poly.Outline(index))] + [zchain(poly.Hole(index, hole)) for hole in range(poly.HoleCount(index))] for index in range(poly.OutlineCount())]


def ztransform(shape, error, location):
    buffer = pcbnew.SHAPE_POLY_SET()
    shape.TransformToPolygon(buffer, error, location)
    return zpoly(buffer)


ZUUIDS = ["00000000-0000-0000-0000-000000000000", "12345678-1234-1234-1234-123456789abc", "ffffffff-ffff-ffff-ffff-ffffffffffff", "00000001-0000-0000-0000-000000000000", "0123456789abcdef0123456789abcdef", "01000000-0000-0000-0000-000000000001"]
call("kiid.hash", lambda: [pcbnew.KIID(text).Hash() for text in ZUUIDS])
call("kiid.hash.unset", lambda: pcbnew.KIID().Hash() == pcbnew.KIID().Hash())

def zrect(x, y, w, h, radius=0):
    rect = pcbnew.SHAPE_RECT(x, y, w, h)
    rect.SetRadius(radius)
    return rect


ZRECTS = {
    "plain": lambda: zrect(0, 0, 10 * ZMM, 6 * ZMM),
    "round": lambda: zrect(1 * ZMM, 2 * ZMM, 10 * ZMM, 6 * ZMM, 1 * ZMM),
    "max": lambda: zrect(0, 0, 10 * ZMM, 6 * ZMM, 3 * ZMM),
    "over": lambda: zrect(0, 0, 10 * ZMM, 6 * ZMM, 5 * ZMM),
    "tall": lambda: zrect(-2 * ZMM, 0, 4 * ZMM, 12 * ZMM, 2 * ZMM),
    "square": lambda: zrect(0, 0, 4 * ZMM, 4 * ZMM, 2 * ZMM),
    "negative": lambda: zrect(10 * ZMM, 6 * ZMM, -10 * ZMM, -6 * ZMM, 1 * ZMM),
}
for rect_name, rect_make in ZRECTS.items():
    call(f"rect.{rect_name}.Outline", lambda: zchain(rect_make().Outline()))
    call(f"rect.{rect_name}.BBox", lambda: [[box.GetX(), box.GetY(), box.GetWidth(), box.GetHeight()] for box in (rect_make().BBox(), rect_make().BBox(500000))])
    for error in (1000, 50000, 5000):
        for location in (pcbnew.ERROR_INSIDE, pcbnew.ERROR_OUTSIDE):
            call(f"rect.{rect_name}.TransformToPolygon.{error}.{location}", lambda: ztransform(rect_make(), error, location))
    call(f"rect.{rect_name}.Format", lambda: rect_make().Format())
    call(f"rect.{rect_name}.PointInside", lambda: [rect_make().PointInside(ZV(x * ZMM, y * ZMM)) for x, y in ((0, 0), (1, 1), (5, 3), (-1, -1), (10, 6), (9, 5))])
    call(f"rect.{rect_name}.SquaredDistance", lambda: [rect_make().SquaredDistance(ZV(x * ZMM, y * ZMM)) for x, y in ((0, 0), (5, 3), (-3, -3), (20, 20))])
    call(f"rect.{rect_name}.Distance", lambda: [rect_make().Distance(ZV(x * ZMM, y * ZMM)) for x, y in ((0, 0), (5, 3), (-3, -3), (20, 20))])
    call(f"rect.{rect_name}.Collide.point", lambda: [rect_make().Collide(ZV(x * ZMM, y * ZMM), clearance) for x, y in ((0, 0), (5, 3), (-3, -3), (11, 7)) for clearance in (0, 1 * ZMM)])
    call(f"rect.{rect_name}.Collide.seg", lambda: [rect_make().Collide(pcbnew.SEG(ZV(ax * ZMM, ay * ZMM), ZV(bx * ZMM, by * ZMM)), clearance) for ax, ay, bx, by in ((-3, -3, -1, -1), (-3, 3, 14, 3), (0, -3, 0, -1), (5, -2, 5, 20)) for clearance in (0, 1 * ZMM)])
    call(f"rect.{rect_name}.Collide.circle", lambda: [rect_make().Collide(pcbnew.SHAPE_CIRCLE(ZV(x * ZMM, y * ZMM), 1 * ZMM), clearance) for x, y in ((0, 0), (5, 3), (-3, -3), (12, 8)) for clearance in (0, 1 * ZMM)])
    call(f"rect.{rect_name}.Collide.segment", lambda: [rect_make().Collide(pcbnew.SHAPE_SEGMENT(ZV(ax * ZMM, ay * ZMM), ZV(bx * ZMM, by * ZMM), 400000), clearance) for ax, ay, bx, by in ((-3, -3, -1, -1), (-3, 3, 14, 3), (0, -3, 0, -1)) for clearance in (0, 1 * ZMM)])
    call(f"rect.{rect_name}.Collide.rect", lambda: [rect_make().Collide(zrect(x * ZMM, y * ZMM, 3 * ZMM, 3 * ZMM, radius), clearance) for x, y, radius in ((8, 4, 0), (8, 4, 1 * ZMM), (11, 7, 1 * ZMM), (20, 20, 0)) for clearance in (0, 1 * ZMM)])
    call(f"rect.{rect_name}.Collide.chain", lambda: [rect_make().Collide(pcbnew.SHAPE_LINE_CHAIN([ZV(x * ZMM, y * ZMM) for x, y in points], True), clearance) for points in (((-1, -1), (2, -1), (2, 2), (-1, 2)), ((20, 20), (22, 20), (22, 22))) for clearance in (0, 1 * ZMM)])
    call(f"rect.{rect_name}.Collide.simple", lambda: [rect_make().Collide(pcbnew.SHAPE_SIMPLE(pcbnew.SHAPE_LINE_CHAIN([ZV(x * ZMM, y * ZMM) for x, y in points], True)), clearance) for points in (((-1, -1), (2, -1), (2, 2)), ((20, 20), (22, 20), (22, 22))) for clearance in (0, 1 * ZMM)])
    call(f"rect.{rect_name}.Collide.actual", lambda: [(lambda location: [rect_make().Collide(pcbnew.SHAPE_CIRCLE(ZV(x * ZMM, y * ZMM), 1 * ZMM), 2 * ZMM, None, location), [location.x, location.y]])(ZV(0, 0)) for x, y in ((0, 0), (12, 8), (-3, -3))])
    call(f"rect.{rect_name}.NearestPoints", lambda: [(lambda a, b: [rect_make().NearestPoints(pcbnew.SHAPE_CIRCLE(ZV(x * ZMM, y * ZMM), 1 * ZMM), a, b), [a.x, a.y], [b.x, b.y]])(ZV(0, 0), ZV(0, 0)) for x, y in ((14, 3), (-5, -5))])

ZSEGMENTS = {
    "diagonal": lambda: pcbnew.SHAPE_SEGMENT(ZV(0, 0), ZV(10 * ZMM, 4 * ZMM), 1 * ZMM),
    "horizontal": lambda: pcbnew.SHAPE_SEGMENT(ZV(-2 * ZMM, 3 * ZMM), ZV(8 * ZMM, 3 * ZMM), 400000),
    "point": lambda: pcbnew.SHAPE_SEGMENT(ZV(1 * ZMM, 1 * ZMM), ZV(1 * ZMM, 1 * ZMM), 2 * ZMM),
    "thin": lambda: pcbnew.SHAPE_SEGMENT(ZV(0, 0), ZV(0, 7 * ZMM), 0),
}
for segment_name, segment_make in ZSEGMENTS.items():
    for error in (1000, 50000):
        for location in (pcbnew.ERROR_INSIDE, pcbnew.ERROR_OUTSIDE):
            call(f"segment.{segment_name}.TransformToPolygon.{error}.{location}", lambda: ztransform(segment_make(), error, location))
    call(f"segment.{segment_name}.SquaredDistance", lambda: [segment_make().SquaredDistance(ZV(x * ZMM, y * ZMM)) for x, y in ((0, 0), (5, 2), (-3, -3), (20, 20))])
    call(f"segment.{segment_name}.SquaredDistance.outline", lambda: [segment_make().SquaredDistance(ZV(x * ZMM, y * ZMM), True) for x, y in ((0, 0), (5, 2), (-3, -3), (20, 20))])
    call(f"segment.{segment_name}.Distance", lambda: [segment_make().Distance(ZV(x * ZMM, y * ZMM)) for x, y in ((0, 0), (5, 2), (-3, -3), (20, 20))])
    call(f"segment.{segment_name}.PointInside", lambda: [segment_make().PointInside(ZV(x * ZMM, y * ZMM)) for x, y in ((0, 0), (5, 2), (-3, -3), (1, 1))])
    call(f"segment.{segment_name}.PointInside.accuracy", lambda: [segment_make().PointInside(ZV(x * ZMM, y * ZMM), 300000) for x, y in ((0, 0), (5, 2), (-3, -3), (1, 1))])

ZCIRCLES = {"round": lambda: pcbnew.SHAPE_CIRCLE(ZV(1 * ZMM, 2 * ZMM), 3 * ZMM), "zero": lambda: pcbnew.SHAPE_CIRCLE(ZV(0, 0), 0)}
for circle_name, circle_make in ZCIRCLES.items():
    for error in (1000, 50000):
        for location in (pcbnew.ERROR_INSIDE, pcbnew.ERROR_OUTSIDE):
            call(f"circle.{circle_name}.TransformToPolygon.{error}.{location}", lambda: ztransform(circle_make(), error, location))
    call(f"circle.{circle_name}.SquaredDistance", lambda: [circle_make().SquaredDistance(ZV(x * ZMM, y * ZMM)) for x, y in ((0, 0), (5, 2), (-3, -3), (20, 20))])
    call(f"circle.{circle_name}.PointInside", lambda: [circle_make().PointInside(ZV(x * ZMM, y * ZMM)) for x, y in ((0, 0), (5, 2), (1, 1))])


def zpoly_rect(x, y, w, h):
    poly = pcbnew.SHAPE_POLY_SET()
    poly.NewOutline()
    for dx, dy in ((0, 0), (w, 0), (w, h), (0, h)):
        poly.Append(x + dx, y + dy)
    return poly


def zarc_chain():
    chain = pcbnew.SHAPE_LINE_CHAIN()
    chain.Append(ZV(-2 * ZMM, 0))
    arc = pcbnew.SHAPE_ARC(ZV(-2 * ZMM, 0), ZV(0, 2 * ZMM), ZV(2 * ZMM, 0), 0)
    chain.Append(arc)
    chain.Append(ZV(2 * ZMM, -2 * ZMM))
    chain.SetClosed(True)
    return chain


ZOTHERS = {
    "poly": lambda: zpoly_rect(1 * ZMM, 1 * ZMM, 4 * ZMM, 3 * ZMM),
    "arcchain": zarc_chain,
    "circle": lambda: pcbnew.SHAPE_CIRCLE(ZV(3 * ZMM, 3 * ZMM), 2 * ZMM),
    "segment": lambda: pcbnew.SHAPE_SEGMENT(ZV(-1 * ZMM, 2 * ZMM), ZV(4 * ZMM, 2 * ZMM), 600000),
}
for other_name, other_make in ZOTHERS.items():
    for rect_name in ("plain", "round", "tall"):
        call(f"mix.rect.{rect_name}.{other_name}.collide", lambda: [ZRECTS[rect_name]().Collide(other_make(), clearance) for clearance in (0, 1 * ZMM, 3 * ZMM)])
        call(f"mix.rect.{rect_name}.{other_name}.collide.location", lambda: [(lambda location: [ZRECTS[rect_name]().Collide(other_make(), clearance, None, location), [location.x, location.y]])(ZV(0, 0)) for clearance in (0, 1 * ZMM, 3 * ZMM)])
        call(f"mix.rect.{rect_name}.{other_name}.nearest", lambda: (lambda a, b: [ZRECTS[rect_name]().NearestPoints(other_make(), a, b), [a.x, a.y], [b.x, b.y]])(ZV(0, 0), ZV(0, 0)))
    call(f"mix.segment.{other_name}.collide", lambda: [ZSEGMENTS["diagonal"]().Collide(other_make(), clearance) for clearance in (0, 1 * ZMM, 3 * ZMM)])
    call(f"mix.circle.{other_name}.collide", lambda: [ZCIRCLES["round"]().Collide(other_make(), clearance) for clearance in (0, 1 * ZMM, 3 * ZMM)])
    call(f"mix.circle.{other_name}.collide.location", lambda: [(lambda location: [ZCIRCLES["round"]().Collide(other_make(), clearance, None, location), [location.x, location.y]])(ZV(0, 0)) for clearance in (0, 1 * ZMM, 3 * ZMM)])
    call(f"mix.segment.{other_name}.collide.location", lambda: [(lambda location: [ZSEGMENTS["diagonal"]().Collide(other_make(), clearance, None, location), [location.x, location.y]])(ZV(0, 0)) for clearance in (0, 1 * ZMM, 3 * ZMM)])


def zipc_run(skip):
    path = os.path.join(BOARD_FOLDER, "ipc_skip.d356" if skip else "ipc_all.d356")
    writer = pcbnew.IPC356D_WRITER(board)
    writer.SetDoNotExportUnconnectedPads(skip)
    result = writer.Write(path)
    return ["T", result, text_digest(path) if os.path.isfile(path) else None]


call("ipc356d.Write.skip_unconnected", lambda: zipc_run(True))
call("ipc356d.Write.keep_unconnected", lambda: zipc_run(False))
