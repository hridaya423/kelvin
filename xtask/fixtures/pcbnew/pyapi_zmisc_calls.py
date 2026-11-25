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
    writer = pcbnew.IPC356D_WRITER(pcbnew.LoadBoard(BOARD_PATH))
    writer.SetDoNotExportUnconnectedPads(skip)
    result = writer.Write(path)
    return ["T", result, text_digest(path) if os.path.isfile(path) else None]


call("ipc356d.Write.skip_unconnected", lambda: zipc_run(True))
call("ipc356d.Write.keep_unconnected", lambda: zipc_run(False))


ZTOKENS = ["PCB_ID", "PROJECTNAME", "FILENAME", "TITLE", "ISSUE_DATE", "REVISION", "COMPANY", "COMMENT1", "COMMENT9", "COMMENT0", "CURRENT_DATE", "CURRENT_TIME_HH_MM_SS", "CURRENT_TIME_LOCALE", "VCSHASH", "VCSSHORTHASH", "NOPE", "", "title"]
ZSOURCES = ["${PCB_ID}", "a ${PROJECTNAME} b", "${NOPE} ${PCB_ID}", "${VCSHASH}|${VCSSHORTHASH}", "\${PCB_ID}", "${${PROJECTNAME}}", "${TITLE}"]
zboard = pcbnew.LoadBoard(BOARD_PATH)
ZPROJECT = zboard.GetProject()
for ztoken in ZTOKENS:
    call(f"textvars.board.resolve.{ztoken}", lambda: zboard.ResolveTextVar(ztoken, 0))
call("textvars.board.resolve.depth", lambda: [zboard.ResolveTextVar(token, 5) for token in ZTOKENS[:4]])
call("textvars.expand.project", lambda: [pcbnew.ExpandTextVars(source, ZPROJECT) for source in ZSOURCES])
call("textvars.expand.project.flags", lambda: [pcbnew.ExpandTextVars(source, ZPROJECT, 1) for source in ZSOURCES])
call("textvars.expand.none", lambda: [pcbnew.ExpandTextVars(source, None) for source in ZSOURCES])
call("textvars.expand.bad", lambda: pcbnew.ExpandTextVars("${A}", 5))
call("textvars.expand.empty_board", lambda: [pcbnew.ExpandTextVars(source, pcbnew.BOARD().GetProject()) for source in ZSOURCES])
call("textvars.board.empty_board", lambda: [pcbnew.BOARD().ResolveTextVar(token, 0) for token in ZTOKENS])


def ztitle(text):
    block = pcbnew.TITLE_BLOCK()
    block.SetTitle(text)
    block.SetCompany("Co ${PROJECTNAME}")
    block.SetRevision("${REVISION}")
    block.SetDate("${PCB_ID}")
    block.SetComment(0, "${NOPE}")
    block.SetComment(1, "plain")
    return block


call("textvars.titleblock.project", lambda: [ztitle("${PCB_ID} t").TextVarResolver(token, ZPROJECT) for token in ZTOKENS])
call("textvars.titleblock.project.flags", lambda: [ztitle("${PCB_ID} t").TextVarResolver(token, ZPROJECT, 3) for token in ZTOKENS[:6]])
call("textvars.titleblock.none", lambda: [ztitle("${TITLE}").TextVarResolver(token, None) for token in ZTOKENS])
call("textvars.titleblock.self", lambda: [ztitle("${TITLE}").TextVarResolver(token, ZPROJECT) for token in ZTOKENS])
call("textvars.titleblock.empty_project", lambda: [ztitle("${TITLE}").TextVarResolver(token, pcbnew.BOARD().GetProject()) for token in ZTOKENS])
call("textvars.titleblock.bad", lambda: ztitle("x").TextVarResolver("TITLE", 5))
call("textvars.titleblock.bad_flags", lambda: ztitle("x").TextVarResolver("TITLE", ZPROJECT, "x"))
call("textvars.board.titleblock", lambda: [(zboard.GetTitleBlock().SetTitle("${PCB_ID} T"), zboard.ResolveTextVar("TITLE", 0))[1], zboard.GetTitleBlock().GetTitle()])
call("textvars.board.time_shape", lambda: [__import__("re").sub(r"[0-9]", "N", token_text) for token_text in (pcbnew.ExpandTextVars("${CURRENT_DATE}|${CURRENT_TIME_HH_MM_SS}", ZPROJECT),)])


def zshape(kind):
    shape = pcbnew.PCB_SHAPE(board)
    shape.SetShape(kind)
    shape.SetLayer(pcbnew.F_SilkS)
    shape.SetWidth(200000)
    if kind in (pcbnew.SHAPE_T_SEGMENT, pcbnew.SHAPE_T_RECT):
        shape.SetStart(ZV(0, 0))
        shape.SetEnd(ZV(10 * ZMM, 4 * ZMM))
    elif kind == pcbnew.SHAPE_T_CIRCLE:
        shape.SetStart(ZV(5 * ZMM, 5 * ZMM))
        shape.SetEnd(ZV(8 * ZMM, 5 * ZMM))
    elif kind == pcbnew.SHAPE_T_ARC:
        shape.SetArcGeometry(ZV(0, 0), ZV(5 * ZMM, 5 * ZMM), ZV(10 * ZMM, 0))
    elif kind == pcbnew.SHAPE_T_BEZIER:
        shape.SetStart(ZV(0, 0))
        shape.SetEnd(ZV(10 * ZMM, 0))
        shape.SetBezierC1(ZV(2 * ZMM, 5 * ZMM))
        shape.SetBezierC2(ZV(8 * ZMM, 5 * ZMM))
        shape.RebuildBezierToSegmentsPointsList(50000)
    elif kind == pcbnew.SHAPE_T_POLY:
        shape.SetPolyPoints([ZV(0, 0), ZV(10 * ZMM, 0), ZV(10 * ZMM, 5 * ZMM), ZV(0, 5 * ZMM)])
    return shape


ZSHAPE_KINDS = {"segment": pcbnew.SHAPE_T_SEGMENT, "rect": pcbnew.SHAPE_T_RECT, "circle": pcbnew.SHAPE_T_CIRCLE, "arc": pcbnew.SHAPE_T_ARC, "bezier": pcbnew.SHAPE_T_BEZIER, "poly": pcbnew.SHAPE_T_POLY}
for zkind_name, zkind in ZSHAPE_KINDS.items():
    call(f"eshape.{zkind_name}.GetBezierPoints", lambda: [[point.x, point.y] for point in zshape(zkind).GetBezierPoints()])
    if zkind_name not in ("rect", "circle"):
        call(f"eshape.{zkind_name}.GetLength", lambda: zshape(zkind).GetLength())
    call(f"eshape.{zkind_name}.TransformShapeToPolygon", lambda: [(lambda poly: [zshape(zkind).TransformShapeToPolygon(poly, pcbnew.F_SilkS, clearance, error, location), zpoly(poly)])(pcbnew.SHAPE_POLY_SET()) for clearance in (0, 300000) for error in (5000, 50000) for location in (pcbnew.ERROR_INSIDE, pcbnew.ERROR_OUTSIDE)])
    call(f"eshape.{zkind_name}.GetEffectiveShape", lambda: [type(zshape(zkind).GetEffectiveShape()).__name__, zshape(zkind).GetEffectiveShape().Type()])
    call(f"eshape.{zkind_name}.GetHatching", lambda: zpoly(zshape(zkind).GetHatching()))
    call(f"eshape.{zkind_name}.Similarity", lambda: [zshape(zkind).Similarity(zshape(zkind)), zshape(zkind).Compare(zshape(zkind))])


def ztext(font=None):
    text = pcbnew.PCB_TEXT(board)
    text.SetText("Hello\nWorld")
    text.SetLayer(pcbnew.F_SilkS)
    text.SetPosition(ZV(5 * ZMM, 5 * ZMM))
    text.SetTextSize(ZV(ZMM, ZMM))
    text.SetTextThickness(150000)
    if font is not None:
        text.SetFontProp(font)
    return text


def zstyled_text():
    text = ztext()
    text.SetBold(True)
    text.SetItalic(True)
    text.SetMirrored(True)
    text.SetHorizJustify(pcbnew.GR_TEXT_H_ALIGN_LEFT)
    text.SetVertJustify(pcbnew.GR_TEXT_V_ALIGN_TOP)
    text.SetTextColor(pcbnew.COLOR4D(1, 0.5, 0.25, 0.5))
    text.SetHyperlink("http://a.b/c")
    text.SetLineSpacing(1.5)
    return text


def zformat(text, bits):
    formatter = pcbnew.STRING_FORMATTER()
    text.Format(formatter, bits)
    return formatter.GetString()


call("etext.Format.plain", lambda: [zformat(ztext(), 0), zformat(ztext(), 2048)])
call("etext.Format.styled", lambda: [zformat(zstyled_text(), bits) for bits in (0, 2048, 4096, 6144, 3)])
call("etext.Format.autothickness", lambda: (lambda text: (text.SetAutoThickness(True), text.SetTextSize(ZV(1270000, 1520000)), zformat(text, 0))[2])(zstyled_text()))
call("etext.Format.fonts", lambda: [zformat(ztext(font), 0) for font in ("KiCad Font", "", "Arial", "Nonexistent Font", "KiCad Font 2", "arial")])
call("etext.Format.bad", lambda: ztext().Format(5, 0))
call("etext.Format.bad_bits", lambda: ztext().Format(pcbnew.STRING_FORMATTER(), "x"))
call("etext.GetFont", lambda: [ztext(font).GetFont() is None for font in (None, "KiCad Font", "", "Arial", "Nonexistent Font")])
call("etext.GetFontName", lambda: [ztext(font).GetFontName() for font in (None, "KiCad Font", "", "Arial", "Nonexistent Font", "KiCad Font 2")])
call("etext.GetInterline", lambda: [ztext(font).GetInterline(None) for font in (None, "Arial", "Nonexistent Font")])
call("etext.GetInterline.size", lambda: (lambda text: (text.SetTextSize(ZV(1270000, 1520000)), text.SetLineSpacing(2.0), text.GetInterline(None))[2])(ztext()))
call("etext.GetInterline.bold", lambda: (lambda text: (text.SetBold(True), text.SetItalic(True), text.GetInterline(None))[2])(ztext()))
call("etext.GetInterline.bad", lambda: ztext().GetInterline(5))
call("etext.GetTextBox.bad", lambda: ztext().GetTextBox(5))
call("etext.GetTextBox.none", lambda: [(lambda box: [box.GetX(), box.GetY(), box.GetWidth(), box.GetHeight()])(ztext().GetTextBox(None, line)) for line in (-1, 0)])
call("etext.ValidateHyperlink", lambda: [pcbnew.EDA_TEXT.ValidateHyperlink(url) for url in ("http://a.b", "x", "", "https://example.com/p?q=1", "file:///c")])


call("color4d.legacy_ctor", lambda: [[(color.r, color.g, color.b, color.a) for color in (pcbnew.COLOR4D(index),)][0] for index in range(-3, 40)])
call("color4d.legacy_ctor.bool", lambda: (lambda color: (color.r, color.g, color.b, color.a))(pcbnew.COLOR4D(True)))
call("color4d.legacy_ctor.float", lambda: pcbnew.COLOR4D(5.5))
call("color4d.legacy_ctor.none", lambda: pcbnew.COLOR4D(None))
call("vector3d.Dot", lambda: type(pcbnew.VECTOR3D(1, 2, 3).Dot(pcbnew.VECTOR3D(1, 1, 1))).__name__)
call("vector3d.Dot.bad", lambda: pcbnew.VECTOR3D(1, 2, 3).Dot(5))
call("vector3d.Dot.none", lambda: pcbnew.VECTOR3D(1, 2, 3).Dot(None))
call("color4d.SetFromWxString.names", lambda: [(lambda color: (name, color.SetFromWxString(name), color.r, color.g, color.b, color.a))(pcbnew.COLOR4D()) for name in ("red", "Red", "BLUE", "light grey", "#ff0000", "navy", "nosuch", "rgb(1,2,3)", "")])
