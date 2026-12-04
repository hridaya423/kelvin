import json
import math
import os
import re
import sys

import pcbnew

MM = pcbnew.FromMM
STOCK = os.environ["BENCH_AX_STOCK"]


def at(x, y):
    return pcbnew.VECTOR2I(MM(x), MM(y))


def stock_footprint(library, name):
    return pcbnew.FootprintLoad(os.path.join(STOCK, "footprints", library + ".pretty"), name)


def track(board, net, layer, points, width):
    for start, end in zip(points, points[1:]):
        segment = pcbnew.PCB_TRACK(board)
        segment.SetStart(at(*start))
        segment.SetEnd(at(*end))
        segment.SetWidth(MM(width))
        segment.SetLayer(layer)
        segment.SetNet(board.FindNet(net))
        board.Add(segment)


def refill_and_save(board, path):
    pcbnew.ZONE_FILLER(board).Fill(board.Zones())
    board.Save(path)


def decoupling(work):
    path = os.path.join(work, "pic_programmer.kicad_pcb")
    board = pcbnew.LoadBoard(path)
    cap = stock_footprint("Capacitor_SMD", "C_0805_2012Metric")
    cap.SetReference("C50")
    cap.SetValue("100nF")
    board.Add(cap)
    cap.SetPosition(at(112.5, 109.2))
    cap.Flip(cap.GetPosition(), pcbnew.FLIP_DIRECTION_LEFT_RIGHT)
    pads = sorted(cap.Pads(), key=lambda pad: pad.GetPosition().x)
    pads[1].SetNet(board.FindNet("VCC"))
    pads[0].SetNet(board.FindNet("GND"))
    vcc = pads[1].GetPosition()
    track(board, "VCC", pcbnew.B_Cu, [(pcbnew.ToMM(vcc.x), pcbnew.ToMM(vcc.y)), (115.57, 109.2), (115.57, 111.76)], 0.5)
    refill_and_save(board, path)


def swap(work):
    path = os.path.join(work, "pic_programmer.kicad_pcb")
    board = pcbnew.LoadBoard(path)
    old = board.FindFootprintByReference("C6")
    new = stock_footprint("Capacitor_THT", "C_Disc_D7.5mm_W5.0mm_P5.00mm")
    new.SetReference("C6")
    new.SetValue(old.GetValue())
    new.SetPath(old.GetPath())
    new.SetPosition(old.GetPosition())
    new.SetOrientation(old.GetOrientation())
    nets = {pad.GetNumber(): pad.GetNet() for pad in old.Pads()}
    board.Remove(old)
    board.Add(new)
    for pad in new.Pads():
        pad.SetNet(nets[pad.GetNumber()])
    for item in board.GetDrawings():
        if isinstance(item, pcbnew.PCB_TEXT) and item.GetText() == "1=>>":
            item.Move(at(2.5, -2.0))
    new.Reference().SetPosition(at(pcbnew.ToMM(new.GetPosition().x) + 4.2, pcbnew.ToMM(new.GetPosition().y) + 2.5))
    refill_and_save(board, path)


def stitching(work):
    path = os.path.join(work, "multichannel_mixer.kicad_pcb")
    board = pcbnew.LoadBoard(path)
    box = board.GetBoardEdgesBoundingBox()
    x0, y0, x1, y1 = (pcbnew.ToMM(v) for v in (box.GetLeft(), box.GetTop(), box.GetRight(), box.GetBottom()))
    inset, pitch = 2.0, 5.0
    ring = []
    for side in range(4):
        (ax, ay), (bx, by) = [((x0 + inset, y0 + inset), (x1 - inset, y0 + inset)), ((x1 - inset, y0 + inset), (x1 - inset, y1 - inset)),
                              ((x1 - inset, y1 - inset), (x0 + inset, y1 - inset)), ((x0 + inset, y1 - inset), (x0 + inset, y0 + inset))][side]
        steps = int(math.hypot(bx - ax, by - ay) // pitch)
        ring += [(ax + (bx - ax) * i / steps, ay + (by - ay) * i / steps) for i in range(steps)]
    gnd = board.FindNet("GND")
    sample = next(item for item in board.GetTracks() if isinstance(item, pcbnew.PCB_VIA))
    diameter, drill = sample.GetWidth(pcbnew.F_Cu), sample.GetDrillValue()
    reach = diameter // 2 + MM(0.35)
    copper = [item for item in list(board.GetTracks()) + [p for f in board.GetFootprints() for p in f.Pads()] if item.GetNetCode() != gnd.GetNetCode()]
    holes = [p for f in board.GetFootprints() for p in f.Pads() if p.GetNetCode() == gnd.GetNetCode()]
    keepouts = [z for z in board.Zones() if z.GetIsRuleArea()]
    placed = []
    for x, y in ring:
        horizontal = abs(y - (y0 + inset)) < 1e-6 or abs(y - (y1 - inset)) < 1e-6
        inward = (0, 1 if y < (y0 + y1) / 2 else -1) if horizontal else (1 if x < (x0 + x1) / 2 else -1, 0)
        candidates = [(x + inward[0] * d + (0 if horizontal else 0) + (s if horizontal else 0), y + inward[1] * d + (0 if horizontal else s))
                      for s in (0, -1.0, 1.0, -2.0, 2.0) for d in (0, -0.6, 0.8, 1.6)]
        for cx, cy in candidates:
            point = at(cx, cy)
            if any(item.HitTest(point, reach) for item in copper) or any(p.HitTest(point, reach) for p in holes):
                continue
            if any(z.GetBoundingBox().Contains(point) and z.Outline().Contains(point) for z in keepouts):
                continue
            if any(math.hypot(cx - px, cy - py) < 2.2 for px, py in placed):
                continue
            via = pcbnew.PCB_VIA(board)
            via.SetPosition(point)
            via.SetWidth(diameter)
            via.SetDrill(drill)
            via.SetNet(gnd)
            board.Add(via)
            placed.append((cx, cy))
            break
    placed = len(placed)
    print("placed", placed, "of", len(ring))
    refill_and_save(board, path)


def annotate(work):
    sch_path = os.path.join(work, "pic_programmer.kicad_sch")
    text = open(sch_path, encoding="utf-8").read()
    blocks = list(re.finditer(r'\n\t\(symbol\n\t\t\(lib_id "[^"]+"\)\n\t\t\(at ([-\d.]+) ([-\d.]+)[^)]*\)(.*?)\n\t\)', text, re.S))
    resistors = []
    for block in blocks:
        reference = re.search(r'\(property "Reference" "([^"]+)"', block.group(3)).group(1)
        uuid = re.search(r'\n\t\t\(uuid "([^"]+)"\)', block.group(3)).group(1)
        if re.fullmatch(r"R\d+", reference):
            resistors.append((float(block.group(1)), float(block.group(2)), reference, uuid, block))
    resistors.sort(key=lambda r: (r[0], r[1]))
    new_by_uuid = {r[3]: "R%d" % (i + 1) for i, r in enumerate(resistors)}
    for x, y, reference, uuid, block in sorted(resistors, key=lambda r: -r[4].start()):
        body = block.group(0)
        body = body.replace('(property "Reference" "%s"' % reference, '(property "Reference" "%s"' % new_by_uuid[uuid])
        body = re.sub(r'\(reference "%s"\)' % reference, '(reference "%s")' % new_by_uuid[uuid], body)
        text = text[:block.start()] + body + text[block.end():]
    open(sch_path, "w", encoding="utf-8", newline="\n").write(text)
    path = os.path.join(work, "pic_programmer.kicad_pcb")
    board = pcbnew.LoadBoard(path)
    for footprint in board.GetFootprints():
        symbol = footprint.GetPath().AsString().split("/")[-1]
        if symbol in new_by_uuid:
            footprint.SetReference(new_by_uuid[symbol])
    board.Save(path)


def plugin_run(work):
    sys.path.insert(0, os.path.join(work, "plugins"))
    import silk_normalize
    path = os.path.join(work, "pic_programmer.kicad_pcb")
    board = pcbnew.LoadBoard(path)
    silk_normalize.normalize(board)
    board.Save(path)


if __name__ == "__main__":
    task, work = sys.argv[1], sys.argv[2]
    {"1": decoupling, "3": swap, "4": stitching, "8": plugin_run, "9": annotate}[task](work)
