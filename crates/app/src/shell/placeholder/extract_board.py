import math, re, sys

src, out = sys.argv[1], sys.argv[2]
text = open(src, encoding='utf-8').read()

def parse(s):
    tokens = re.findall(r'\(|\)|"(?:\\.|[^"\\])*"|[^\s()]+', s)
    stack = [[]]
    for t in tokens:
        if t == '(':
            stack.append([])
        elif t == ')':
            node = stack.pop()
            stack[-1].append(node)
        else:
            stack[-1].append(t[1:-1] if t.startswith('"') else t)
    return stack[0][0]

root = parse(text)
X0, Y0 = 119.1, 93.55

def kids(node, name):
    return [c for c in node if isinstance(c, list) and c and c[0] == name]

def kid(node, name):
    k = kids(node, name)
    return k[0] if k else None

def um(v):
    return int(round(v * 1000))

def rot(x, y, deg):
    a = math.radians(deg)
    c, s = math.cos(a), math.sin(a)
    return x * c + y * s, y * c - x * s

LAYER = {}
for l in kid(root, 'layers')[1:]:
    LAYER[l[1]] = int(l[0])

def layer_of(node):
    l = kid(node, 'layer')
    return LAYER.get(l[1]) if l else None

nets = {}
lines = []

def arc_points(start, mid, end, n=16):
    (x1, y1), (x2, y2), (x3, y3) = start, mid, end
    d = 2 * (x1 * (y2 - y3) + x2 * (y3 - y1) + x3 * (y1 - y2))
    if abs(d) < 1e-12:
        return [start, end]
    ux = ((x1*x1 + y1*y1) * (y2 - y3) + (x2*x2 + y2*y2) * (y3 - y1) + (x3*x3 + y3*y3) * (y1 - y2)) / d
    uy = ((x1*x1 + y1*y1) * (x3 - x2) + (x2*x2 + y2*y2) * (x1 - x3) + (x3*x3 + y3*y3) * (x2 - x1)) / d
    r = math.hypot(x1 - ux, y1 - uy)
    a1, a2, a3 = (math.atan2(p[1] - uy, p[0] - ux) for p in (start, mid, end))
    def norm(a):
        while a < 0: a += 2 * math.pi
        return a
    ccw_mid, ccw_end = norm(a2 - a1), norm(a3 - a1)
    sweep = ccw_end if ccw_mid < ccw_end else ccw_end - 2 * math.pi
    return [(ux + r * math.cos(a1 + sweep * i / n), uy + r * math.sin(a1 + sweep * i / n)) for i in range(n + 1)]

def pt(node):
    return float(node[1]), float(node[2])

def net_of(node):
    n = kid(node, 'net')
    if not n:
        return 0
    if len(n) > 2:
        nets[int(n[1])] = n[2]
        return int(n[1])
    return int(n[1]) if n[1].lstrip('-').isdigit() else 0

def emit_poly(tag, layer, pts, extra=''):
    coords = ' '.join(f'{um(x - X0)} {um(y - Y0)}' for x, y in pts)
    lines.append(f'{tag} {layer}{extra} {coords}')

edge = []
for item in root[1:]:
    if not isinstance(item, list):
        continue
    head = item[0]
    if head == 'net':
        nets[int(item[1])] = item[2]
    elif head == 'segment':
        a, b = pt(kid(item, 'start')), pt(kid(item, 'end'))
        w = float(kid(item, 'width')[1])
        lines.append(f'T {layer_of(item)} {um(w)} {net_of(item)} {um(a[0]-X0)} {um(a[1]-Y0)} {um(b[0]-X0)} {um(b[1]-Y0)}')
    elif head == 'arc':
        pts = arc_points(pt(kid(item, 'start')), pt(kid(item, 'mid')), pt(kid(item, 'end')), 8)
        w = float(kid(item, 'width')[1])
        coords = ' '.join(f'{um(x-X0)} {um(y-Y0)}' for x, y in pts)
        lines.append(f'T {layer_of(item)} {um(w)} {net_of(item)} {coords}')
    elif head == 'via':
        x, y = pt(kid(item, 'at'))
        lines.append(f'V {um(float(kid(item, "size")[1]))} {um(float(kid(item, "drill")[1]))} {net_of(item)} {um(x-X0)} {um(y-Y0)}')
    elif head == 'zone':
        n = net_of(item)
        for fp in kids(item, 'filled_polygon'):
            pts = [pt(p) for p in kid(fp, 'pts')[1:] if p[0] == 'xy']
            emit_poly('Z', layer_of(fp), pts, f' {n}')
    elif head in ('gr_line', 'gr_arc') and layer_of(item) == 25:
        if head == 'gr_line':
            edge.append([pt(kid(item, 'start')), pt(kid(item, 'end'))])
        else:
            edge.append(arc_points(pt(kid(item, 'start')), pt(kid(item, 'mid')), pt(kid(item, 'end')), 10))
    elif head == 'footprint':
        at = kid(item, 'at')
        fx, fy = float(at[1]), float(at[2])
        fr = float(at[3]) if len(at) > 3 else 0.0
        ref = next((p[2] for p in kids(item, 'property') if p[1] == 'Reference'), '?')
        side = layer_of(item)
        def place(x, y):
            dx, dy = rot(x, y, fr)
            return fx + dx, fy + dy
        crt = []
        for g in item[1:]:
            if not isinstance(g, list) or g[0] not in ('fp_line', 'fp_rect', 'fp_circle', 'fp_arc', 'fp_poly'):
                continue
            gl = layer_of(g)
            if g[0] == 'fp_poly':
                pts = [place(*pt(p)) for p in kid(g, 'pts')[1:] if p[0] == 'xy']
            elif g[0] == 'fp_circle':
                cx, cy = pt(kid(g, 'center'))
                ex, ey = pt(kid(g, 'end'))
                r = math.hypot(ex - cx, ey - cy)
                pts = [place(cx + r * math.cos(2 * math.pi * i / 20), cy + r * math.sin(2 * math.pi * i / 20)) for i in range(21)]
            elif g[0] == 'fp_rect':
                (x1, y1), (x2, y2) = pt(kid(g, 'start')), pt(kid(g, 'end'))
                pts = [place(x1, y1), place(x2, y1), place(x2, y2), place(x1, y2), place(x1, y1)]
            elif g[0] == 'fp_arc':
                pts = [place(*p) for p in arc_points(pt(kid(g, 'start')), pt(kid(g, 'mid')), pt(kid(g, 'end')), 8)]
            else:
                pts = [place(*pt(kid(g, 'start'))), place(*pt(kid(g, 'end')))]
            if gl in (31, 29):
                crt.extend(pts)
            if gl in (5, 7):
                stroke = kid(g, 'stroke')
                w = float(kid(stroke, 'width')[1]) if stroke else 0.12
                emit_poly('S', gl, pts, f' {um(w)}')
        if crt:
            xs, ys = [p[0] for p in crt], [p[1] for p in crt]
            lines.append(f'F {ref} {side} {um(min(xs)-X0)} {um(min(ys)-Y0)} {um(max(xs)-X0)} {um(max(ys)-Y0)}')
        for pad in kids(item, 'pad'):
            pat = kid(pad, 'at')
            px, py = float(pat[1]), float(pat[2])
            pr = float(pat[3]) if len(pat) > 3 else 0.0
            cx, cy = place(px, py)
            sz = kid(pad, 'size')
            w, h = float(sz[1]), float(sz[2])
            players = kid(pad, 'layers')[1:]
            if '*.Cu' in players:
                pl = 255
            elif 'F.Cu' in players:
                pl = 0
            elif 'B.Cu' in players:
                pl = 2
            else:
                continue
            shape = pad[3]
            drill = kid(pad, 'drill')
            d = um(float(drill[1])) if drill and len(drill) > 1 and drill[1] != 'oval' else 0
            rr = kid(pad, 'roundrect_rratio')
            rr = float(rr[1]) if rr else (0.5 if shape in ('circle', 'oval') else 0.0)
            lines.append(f'P {pl} {um(w)} {um(h)} {pr:.1f} {rr:.2f} {d} {net_of(pad)} {um(cx-X0)} {um(cy-Y0)} {ref}')

for poly in edge:
    emit_poly('E', 25, poly)

with open(out, 'w', encoding='utf-8', newline='\n') as f:
    for i in sorted(nets):
        if nets[i]:
            f.write(f'N {i} {nets[i]}\n')
    for l in lines:
        f.write(l + '\n')

counts = {}
for l in lines:
    counts[l[0]] = counts.get(l[0], 0) + 1
print(counts, sum(len(l) for l in lines))
