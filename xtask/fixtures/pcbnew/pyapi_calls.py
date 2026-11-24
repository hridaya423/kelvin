def ids(values):
    return sorted(value.m_Uuid.AsString() for value in values)


board = pcbnew.LoadBoard(BOARD_PATH)
conn = board.GetConnectivity()
conn_pads = list(board.GetPads())
conn_tracks = list(board.GetTracks())
conn_vias = [t for t in conn_tracks if t.GetClass() == "PCB_VIA"]
conn_segments = [t for t in conn_tracks if t.GetClass() != "PCB_VIA"]
conn_footprint = list(board.GetFootprints())[0]
conn_layers = [pcbnew.F_Cu, pcbnew.B_Cu] + ([pcbnew.In1_Cu] if board.GetCopperLayerCount() > 2 else [])
conn_nets = sorted(net.GetNetCode() for net in board.GetNetInfo().NetsByNetcode().values())

call("connectivity.type", lambda: type(conn).__name__)
call("connectivity.GetNetCount", lambda: conn.GetNetCount())
call("connectivity.GetNetCount.board", lambda: [conn.GetNetCount(), board.GetNetCount()])
call("connectivity.GetNetCount.extra", lambda: conn.GetNetCount(1))
for net in (None, -1, 0, 1, 2, 5, conn_nets[-1], conn_nets[-1] + 1, 9999, "a", 1.5):
    call(f"connectivity.GetNodeCount.{net}", lambda: conn.GetNodeCount() if net is None else conn.GetNodeCount(net))
    call(f"connectivity.GetPadCount.{net}", lambda: conn.GetPadCount() if net is None else conn.GetPadCount(net))
call("connectivity.GetUnconnectedCount.False", lambda: conn.GetUnconnectedCount(False))
call("connectivity.GetUnconnectedCount.True", lambda: conn.GetUnconnectedCount(True))
call("connectivity.GetUnconnectedCount.none", lambda: conn.GetUnconnectedCount())
call("connectivity.GetUnconnectedCount.int", lambda: conn.GetUnconnectedCount(1))
for item in sample(conn_pads, uuid_of) + sample(conn_segments, uuid_of) + sample(conn_vias, uuid_of):
    label = f"connectivity[{uuid_of(item)}]"
    call(f"{label}.GetConnectedItems", lambda: ids(conn.GetConnectedItems(item)))
    call(f"{label}.GetConnectedItems.1", lambda: ids(conn.GetConnectedItems(item, 1)))
    call(f"{label}.GetConnectedItems.2", lambda: ids(conn.GetConnectedItems(item, 2)))
    call(f"{label}.GetConnectedItems.3", lambda: ids(conn.GetConnectedItems(item, 3)))
    call(f"{label}.GetConnectedPads", lambda: [type(conn.GetConnectedPads(item)).__name__, ids(conn.GetConnectedPads(item))])
    call(f"{label}.GetConnectedTracks", lambda: [type(conn.GetConnectedTracks(item)).__name__, ids(conn.GetConnectedTracks(item))])
    call(f"{label}.GetConnectedPadsAndVias", lambda: (lambda pads, vias: (conn.GetConnectedPadsAndVias(item, pads, vias), ids(pads), ids(vias))[1:])(pcbnew.PADS_VEC(), pcbnew.TRACKS_VEC()))
    for layer in conn_layers:
        call(f"{label}.IsConnectedOnLayer.{layer}", lambda: conn.IsConnectedOnLayer(item, layer))
    call(f"{label}.IsConnectedOnLayer.types", lambda: conn.IsConnectedOnLayer(item, pcbnew.F_Cu, pcbnew.PCB_TRACE_T))
    call(f"{label}.GetConnectedItemsAtAnchor", lambda: conn.GetConnectedItemsAtAnchor(item, pcbnew.VECTOR2I(0, 0), [pcbnew.PCB_TRACE_T]))
    call(f"{label}.TestTrackEndpointDangling", lambda: [conn.TestTrackEndpointDangling(item, False), conn.TestTrackEndpointDangling(item, True)])
    call(f"{label}.TestTrackEndpointDangling.pos", lambda: (lambda pos: (conn.TestTrackEndpointDangling(item, False, pos), pos.x, pos.y))(pcbnew.VECTOR2I(-7, -9)))
call("connectivity.GetConnectedItems.footprint", lambda: conn.GetConnectedItems(conn_footprint))
call("connectivity.GetConnectedItems.int", lambda: conn.GetConnectedItems(5))
call("connectivity.GetNetItems", lambda: conn.GetNetItems(1, [pcbnew.PCB_TRACE_T]))
call("connectivity.GetNetItems.nonint", lambda: conn.GetNetItems("a", [pcbnew.PCB_TRACE_T]))
call("connectivity.TestTrackEndpointDangling.pad", lambda: conn.TestTrackEndpointDangling(conn_pads[0], False))
call("connectivity.TestTrackEndpointDangling.flag", lambda: conn.TestTrackEndpointDangling(conn_segments[0], 1))
for net in (-1, 0, 1, conn_nets[-1], conn_nets[-1] + 1, 9999):
    call(f"connectivity.HasNetNameForNetCode.{net}", lambda: conn.HasNetNameForNetCode(net))
for net in conn_nets[:6] + conn_nets[-2:]:
    call(f"connectivity.GetNetNameForNetCode.{net}", lambda: [type(conn.GetNetNameForNetCode(net)).__name__, str(conn.GetNetNameForNetCode(net))])
    call(f"connectivity.GetRatsnestForNet.{net}", lambda: type(conn.GetRatsnestForNet(net)).__name__)
for net in (-1, conn_nets[-1] + 1, "a"):
    call(f"connectivity.GetRatsnestForNet.{net}", lambda: type(conn.GetRatsnestForNet(net)).__name__)
call("connectivity.GetNetSettings", lambda: [type(conn.GetNetSettings()).__name__, conn.GetNetSettings().GetDefaultNetclass().GetName()])
call("connectivity.opaque", lambda: [type(conn.GetLocalRatsnest()).__name__, type(conn.GetLock()).__name__, type(conn.GetConnectivityAlgo()).__name__, type(conn.GetFromToCache()).__name__])
call("connectivity.mutators", lambda: [conn.Build(board), conn.Add(conn_pads[0]), conn.Remove(conn_pads[0]), conn.Update(conn_pads[0])])
call("connectivity.mutators.none", lambda: [conn.RecalculateRatsnest(), conn.PropagateNets(), conn.ClearRatsnest(), conn.RemoveInvalidRefs(), conn.RefreshNetcodeMap(board), conn.MarkItemNetAsDirty(conn_pads[0]), conn.Move(pcbnew.VECTOR2I(0, 0)), conn.HideLocalRatsnest(), conn.ClearLocalRatsnest()])
call("connectivity.Move.bad", lambda: conn.Move(1))
call("connectivity.Add.bad", lambda: conn.Add(1))
call("connectivity.RefreshNetcodeMap.bad", lambda: conn.RefreshNetcodeMap(1))
call("connectivity.BlockRatsnestItems.bad", lambda: conn.BlockRatsnestItems(5))
call("connectivity.RunOnUnconnectedEdges.bad", lambda: conn.RunOnUnconnectedEdges(5))
call("connectivity.SetProgressReporter.bad", lambda: conn.SetProgressReporter(5))
call("connectivity.ctor", lambda: [type(pcbnew.CONNECTIVITY_DATA()).__name__, pcbnew.CONNECTIVITY_DATA().GetNetCount(), pcbnew.CONNECTIVITY_DATA().GetNodeCount(), pcbnew.CONNECTIVITY_DATA().GetPadCount(), pcbnew.CONNECTIVITY_DATA().GetUnconnectedCount(False)])
call("connectivity.ctor.arg", lambda: pcbnew.CONNECTIVITY_DATA(board))
call("connectivity.fresh", lambda: [board.GetConnectivity() is conn, board.GetConnectivity() == conn, conn.thisown])
call("connectivity.dir", lambda: [name for name in dir(conn) if not name.startswith("_")])

entry = pcbnew.CN_DISJOINT_NET_ENTRY()
call("cn_entry.defaults", lambda: [entry.a, entry.b, entry.anchorA, entry.anchorB, entry.net, type(entry).__name__, entry.thisown])
call("cn_entry.net", lambda: (setattr(entry, "net", 5), entry.net)[1])
call("cn_entry.net.bad", lambda: setattr(entry, "net", "x"))
call("cn_entry.net.float", lambda: setattr(entry, "net", 1.5))
call("cn_entry.anchorA", lambda: (setattr(entry, "anchorA", pcbnew.VECTOR2I(3, 4)), entry.anchorA)[1])
call("cn_entry.anchorB", lambda: (setattr(entry, "anchorB", pcbnew.VECTOR2I(5, 6)), entry.anchorB)[1])
call("cn_entry.anchorA.copy", lambda: (lambda v: (setattr(entry, "anchorA", v), v.__setattr__("x", 99), entry.anchorA)[2])(pcbnew.VECTOR2I(1, 2)))
call("cn_entry.anchorA.bad", lambda: setattr(entry, "anchorA", 3))
call("cn_entry.anchorA.wxpoint", lambda: setattr(entry, "anchorA", pcbnew.wxPoint(1, 2)))
call("cn_entry.a.none", lambda: (setattr(entry, "a", None), entry.a)[1])
call("cn_entry.a.bad", lambda: setattr(entry, "a", 3))
call("cn_entry.a.pad", lambda: (setattr(entry, "a", conn_pads[0]), uuid_of(entry.a), type(entry.a).__name__)[1:])
call("cn_entry.b.track", lambda: (setattr(entry, "b", conn_segments[0]), uuid_of(entry.b))[1])
call("cn_entry.b.footprint", lambda: setattr(entry, "b", conn_footprint))
call("cn_entry.ctor.arg", lambda: pcbnew.CN_DISJOINT_NET_ENTRY(1))
call("cn_entry.dir", lambda: [name for name in dir(entry) if not name.startswith("_")])
call("cn_entry.dynamic", lambda: (setattr(entry, "extra", 1), "extra" in dir(entry), entry.extra)[1:])
call("cn_entry.eq", lambda: [entry == entry, entry == pcbnew.CN_DISJOINT_NET_ENTRY(), entry != pcbnew.CN_DISJOINT_NET_ENTRY()])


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

STEP_FILE = "D:/KiCad/share/kicad/3dmodels/Resistor_THT.3dshapes/R_Axial_DIN0204_L3.6mm_D1.6mm_P5.08mm_Horizontal.step"
call("step.missing", lambda: pcbnew.UTILS_STEP_MODEL.LoadSTEP(os.path.join(BOARD_FOLDER, "absent.step")))
call("step.not_step", lambda: pcbnew.UTILS_STEP_MODEL.LoadSTEP(BOARD_PATH))
call("step.type", lambda: type(pcbnew.UTILS_STEP_MODEL.LoadSTEP(STEP_FILE)).__name__)
call("step.ctor", lambda: pcbnew.UTILS_STEP_MODEL())
call("step.dir", lambda: [name for name in dir(pcbnew.UTILS_STEP_MODEL) if not name.startswith("_")])
call("step.box3d.dir", lambda: [name for name in dir(pcbnew.UTILS_BOX3D) if not name.startswith("_")])
