import json
import math
import os
import re

import numpy as np
from PIL import Image, ImageChops, ImageDraw
from scipy import ndimage as ndi

S = 1.6
TMAX = 60.0
RAIL = 200
RAIL_PER = 40.0
RAIL_SIDE = 0.3
PENDING = 400.0
PAD = 8
HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '..', 'public', 'slabs')
WORDMARK_SVG = os.path.join(HERE, '..', 'public', 'brand', 'wordmark-banner.svg')


def _subpaths():
    d = re.search(r' d="([^"]*)"', open(WORDMARK_SVG).read()).group(1)
    toks = re.findall(r'[MLCZ]|-?\d*\.?\d+', d)
    out, cur, i, cmd = [], [], 0, None
    pos = (0.0, 0.0)
    while i < len(toks):
        t = toks[i]
        if t in 'MLCZ':
            cmd = t
            i += 1
            if cmd == 'Z':
                if cur:
                    out.append(cur)
                cur = []
            continue
        if cmd == 'M':
            pos = (float(toks[i]), float(toks[i + 1]))
            i += 2
            if cur:
                out.append(cur)
            cur = [pos]
            cmd = 'L'
        elif cmd == 'L':
            pos = (float(toks[i]), float(toks[i + 1]))
            i += 2
            cur.append(pos)
        elif cmd == 'C':
            p1 = (float(toks[i]), float(toks[i + 1]))
            p2 = (float(toks[i + 2]), float(toks[i + 3]))
            p3 = (float(toks[i + 4]), float(toks[i + 5]))
            i += 6
            p0 = pos
            for s in np.linspace(0, 1, 25)[1:]:
                a = (1 - s) ** 3
                b = 3 * (1 - s) ** 2 * s
                c = 3 * (1 - s) * s * s
                e = s ** 3
                cur.append((a * p0[0] + b * p1[0] + c * p2[0] + e * p3[0], a * p0[1] + b * p1[1] + c * p2[1] + e * p3[1]))
            pos = p3
    if cur:
        out.append(cur)
    return out


def wordmark_cov(width_px):
    sp = _subpaths()
    xs = [p[0] for s in sp for p in s]
    ys = [p[1] for s in sp for p in s]
    x0, x1, y0, y1 = min(xs), max(xs), min(ys), max(ys)
    ss = 3
    k = width_px * ss / (x1 - x0)
    h = int(math.ceil((y1 - y0) * k)) + 2 * ss
    w = int(width_px * ss) + 2 * ss
    acc = Image.new('1', (w, h), 0)
    for s in sp:
        layer = Image.new('1', acc.size, 0)
        ImageDraw.Draw(layer).polygon([((x - x0) * k + ss, (y - y0) * k + ss) for x, y in s], fill=1)
        acc = ImageChops.logical_xor(acc, layer)
    im = acc.convert('L').resize((w // ss, h // ss), Image.BOX)
    b = np.asarray(acc, bool)
    d = signed(b)[:h // ss * ss, :w // ss * ss] / ss
    d = d.reshape(h // ss, ss, w // ss, ss).mean(axis=(1, 3)).astype(np.float32)
    return np.asarray(im, np.float32) / 255.0, d


def signed(b):
    d = ndi.distance_transform_edt(b) - ndi.distance_transform_edt(~b)
    return np.where(d > 0, d - 0.5, d + 0.5).astype(np.float32)


def refine(b, fine):
    d = signed(b)
    return np.where(fine > -500, d + np.clip(fine - d, -0.8, 0.8), d).astype(np.float32)


def fillet(pts, r):
    if r <= 0 or len(pts) < 3:
        return [tuple(map(float, p)) for p in pts]
    out = [tuple(map(float, pts[0]))]
    for i in range(1, len(pts) - 1):
        a, b, c = np.array(pts[i - 1], float), np.array(pts[i], float), np.array(pts[i + 1], float)
        v1, v2 = a - b, c - b
        l1, l2 = np.linalg.norm(v1), np.linalg.norm(v2)
        if l1 < 1e-6 or l2 < 1e-6:
            continue
        d = min(r, l1 / 2, l2 / 2)
        pa, pb = b + v1 / l1 * d, b + v2 / l2 * d
        for s in np.linspace(0, 1, 19):
            q = (1 - s) ** 2 * pa + 2 * (1 - s) * s * b + s * s * pb
            out.append((float(q[0]), float(q[1])))
    out.append(tuple(map(float, pts[-1])))
    return out


def rail_path(pts, r=10, lag=0.0):
    f = fillet(pts, r)
    if f[0][1] > f[-1][1]:
        f = f[::-1]
    v = f[0][1] + lag
    out = [(f[0][0], f[0][1], v)]
    for (ax, ay), (bx, by) in zip(f[:-1], f[1:]):
        v += max(by - ay, RAIL_SIDE * math.hypot(bx - ax, by - ay))
        out.append((bx, by, v))
    return out


def rail_lag(pts, r=10, lag=0.0):
    x, y, v = rail_path(pts, r, lag)[-1]
    return v - y


def offset(pts, d):
    pts = [np.array(p, float) for p in pts]
    n = len(pts)
    out = []
    for i in range(n):
        if i == 0:
            t = pts[1] - pts[0]
            t /= np.linalg.norm(t)
            out.append(pts[0] + d * np.array([-t[1], t[0]]))
        elif i == n - 1:
            t = pts[-1] - pts[-2]
            t /= np.linalg.norm(t)
            out.append(pts[-1] + d * np.array([-t[1], t[0]]))
        else:
            t1 = pts[i] - pts[i - 1]
            t1 /= np.linalg.norm(t1)
            t2 = pts[i + 1] - pts[i]
            t2 /= np.linalg.norm(t2)
            n1 = np.array([-t1[1], t1[0]])
            n2 = np.array([-t2[1], t2[0]])
            m = n1 + n2
            m /= np.linalg.norm(m)
            out.append(pts[i] + m * d / max(0.3, float(np.dot(m, n1))))
    return [(float(p[0]), float(p[1])) for p in out]


def meander(x0, y, x1, amp, period, lead=0):
    pts = [(x0, y)]
    x = x0 + lead
    up = True
    n = int((x1 - lead - x) // period)
    for i in range(n):
        pts += [(x, y), (x, y - amp if up else y + amp), (x + period / 2, y - amp if up else y + amp), (x + period / 2, y)]
        x += period / 2
        up = not up
    pts.append((x1, y))
    dedup = [pts[0]]
    for p in pts[1:]:
        if abs(p[0] - dedup[-1][0]) > 1e-6 or abs(p[1] - dedup[-1][1]) > 1e-6:
            dedup.append(p)
    return dedup


class Slab:
    def __init__(self, name, W=1600, H=900, scale=S):
        self.name, self.W, self.H, self.s = name, W, H, scale
        self.w, self.h = int(round(W * scale)), int(round(H * scale))
        self.groove = np.zeros((self.h, self.w), np.float32)
        self.dry_depth = 1.0
        self.copper = np.zeros((self.h, self.w), np.float32)
        self.gsd = np.full((self.h, self.w), -1e3, np.float32)
        self.csd = np.full((self.h, self.w), -1e3, np.float32)
        self.arr = np.full((self.h, self.w), np.inf, np.float32)
        self.grp = np.zeros((self.h, self.w), np.uint8)
        self.meta = {}
        self.own = np.full((self.h, self.w), -1e3, np.float32)
        self.ox = 0.0
        self.oy = 0.0

    def _stamp(self, x0, y0, cov, a, grp, dry, pending=False, sd=None):
        hh, ww = cov.shape
        g = self.groove[y0:y0 + hh, x0:x0 + ww]
        np.maximum(g, cov, out=g)
        if sd is not None:
            f = self.gsd[y0:y0 + hh, x0:x0 + ww]
            np.maximum(f, sd, out=f)
        if dry:
            return
        if sd is not None:
            f = self.csd[y0:y0 + hh, x0:x0 + ww]
            np.maximum(f, sd, out=f)
        c = self.copper[y0:y0 + hh, x0:x0 + ww]
        np.maximum(c, cov, out=c)
        A = self.arr[y0:y0 + hh, x0:x0 + ww]
        G = self.grp[y0:y0 + hh, x0:x0 + ww]
        a = np.broadcast_to(np.asarray(a, np.float32), cov.shape)
        better = (cov > 0) & (a < A)
        if pending:
            better &= A >= PENDING
        A[better] = a[better]
        G[better] = grp

    def _box(self, xa, ya, xb, yb, pad):
        x0 = max(0, int(math.floor(min(xa, xb) - pad)))
        y0 = max(0, int(math.floor(min(ya, yb) - pad)))
        x1 = min(self.w, int(math.ceil(max(xa, xb) + pad)) + 1)
        y1 = min(self.h, int(math.ceil(max(ya, yb) + pad)) + 1)
        if x1 <= x0 or y1 <= y0:
            return None
        Y, X = np.mgrid[y0:y1, x0:x1].astype(np.float32)
        return x0, y0, X + 0.5, Y + 0.5

    def track(self, pts, w=9, t0=0.0, speed=None, grp=0, dry=False, r=10, pending=False):
        pts = [((x + self.ox) * self.s, (y + self.oy) * self.s) for x, y in fillet(pts, r)]
        hw = w * self.s / 2
        L = 0.0
        sp = (speed * self.s) if speed else None
        for (ax, ay), (bx, by) in zip(pts[:-1], pts[1:]):
            ln = math.hypot(bx - ax, by - ay)
            if ln < 1e-6:
                continue
            b = self._box(ax, ay, bx, by, hw + PAD)
            if b is not None:
                x0, y0, X, Y = b
                dx, dy = X - ax, Y - ay
                u = np.clip((dx * (bx - ax) + dy * (by - ay)) / (ln * ln), 0, 1)
                dist = np.hypot(dx - u * (bx - ax), dy - u * (by - ay))
                cov = np.clip(hw - dist + 0.5, 0, 1)
                a = (t0 + (L + u * ln) / sp) if sp else t0
                self._stamp(x0, y0, cov, a, grp, dry, pending, sd=hw - dist)
            L += ln
        return (t0 + L / sp) if sp else t0

    def rail(self, pts, w=9, r=10, lag=0.0):
        path = rail_path([(x + self.ox, y + self.oy) for x, y in pts], r, lag)
        hw = w * self.s / 2
        self.meta['rail'] = True
        for (ax, ay, va), (bx, by, vb) in zip(path[:-1], path[1:]):
            ax, ay, bx, by = ax * self.s, ay * self.s, bx * self.s, by * self.s
            ln = math.hypot(bx - ax, by - ay)
            if ln < 1e-6:
                continue
            b = self._box(ax, ay, bx, by, hw + PAD)
            if b is None:
                continue
            x0, y0, X, Y = b
            dx, dy = X - ax, Y - ay
            u = np.clip((dx * (bx - ax) + dy * (by - ay)) / (ln * ln), 0, 1)
            dist = np.hypot(dx - u * (bx - ax), dy - u * (by - ay))
            cov = np.clip(hw - dist + 0.5, 0, 1)
            self._stamp(x0, y0, cov, np.maximum(va + u * (vb - va), 20.0) / RAIL_PER, RAIL, False, sd=hw - dist)
        return path[-1][2] - path[-1][1]

    def bundle(self, pts, n, pitch, w=9, t0=0.0, speed=None, grp=0, dry=False, r=10, stagger=0.0):
        ends = []
        for i in range(n):
            d = (i - (n - 1) / 2) * pitch
            ends.append(self.track(offset(pts, d), w, t0 + i * stagger, speed, grp, dry, r))
        return ends

    def circle(self, c, rad, t0=0.0, grp=0, dry=False, entry=None, speed=None):
        cx, cy, rr = (c[0] + self.ox) * self.s, (c[1] + self.oy) * self.s, rad * self.s
        b = self._box(cx - rr, cy - rr, cx + rr, cy + rr, PAD)
        if b is None:
            return
        x0, y0, X, Y = b
        fine = rr - np.hypot(X - cx, Y - cy)
        cov = np.clip(fine + 0.5, 0, 1)
        a = t0
        if entry is not None and speed:
            a = t0 + np.hypot(X - entry[0] * self.s, Y - entry[1] * self.s) / (speed * self.s)
        self._stamp(x0, y0, cov, a, grp, dry, sd=fine)

    def rrect(self, x, y, wd, ht, rad=4, t0=0.0, grp=0, dry=False, arrival=None):
        x, y = x + self.ox, y + self.oy
        xa, ya, xb, yb = x * self.s, y * self.s, (x + wd) * self.s, (y + ht) * self.s
        rr = min(rad * self.s, (xb - xa) / 2, (yb - ya) / 2)
        b = self._box(xa, ya, xb, yb, PAD)
        if b is None:
            return
        x0, y0, X, Y = b
        cx, cy = (xa + xb) / 2, (ya + yb) / 2
        qx = np.abs(X - cx) - ((xb - xa) / 2 - rr)
        qy = np.abs(Y - cy) - ((yb - ya) / 2 - rr)
        sd = np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - rr
        cov = np.clip(0.5 - sd, 0, 1)
        a = arrival(X / self.s, Y / self.s) if arrival else t0
        self._stamp(x0, y0, cov, a, grp, dry, sd=-sd)

    def at(self, dx, dy):
        slab = self

        class Ctx:
            def __enter__(self):
                self.prev = (slab.ox, slab.oy)
                slab.ox, slab.oy = slab.ox + dx, slab.oy + dy

            def __exit__(self, *a):
                slab.ox, slab.oy = self.prev

        return Ctx()

    def island(self, c, rad):
        cx, cy, rr = (c[0] + self.ox) * self.s, (c[1] + self.oy) * self.s, rad * self.s
        b = self._box(cx - rr, cy - rr, cx + rr, cy + rr, PAD)
        if b is None:
            return
        x0, y0, X, Y = b
        hole = np.hypot(X - cx, Y - cy) - rr
        keep = 1 - np.clip(0.5 - hole, 0, 1)
        hh, ww = keep.shape
        self.groove[y0:y0 + hh, x0:x0 + ww] *= keep
        self.copper[y0:y0 + hh, x0:x0 + ww] *= keep
        for f in (self.gsd, self.csd):
            v = f[y0:y0 + hh, x0:x0 + ww]
            np.minimum(v, np.where(v > -500, hole, v), out=v)

    def wordmark(self, x, y, width, t0=0.0, speed=None, grp=0, dry=False, lead=26.0):
        cov, fine = wordmark_cov(int(round(width * self.s)))
        hh, ww = cov.shape
        x0, y0 = int(round(x * self.s)), int(round(y * self.s))
        a = t0
        if speed:
            hh0, ww0 = cov.shape
            ya, xa = max(0, y0), max(0, x0)
            joined = np.zeros(cov.shape, bool)
            reg = self.copper[ya:y0 + hh0, xa:x0 + ww0] > 0.5
            joined[ya - y0:ya - y0 + reg.shape[0], xa - x0:xa - x0 + reg.shape[1]] = reg
            joined = ndi.binary_dilation(joined, iterations=int(lead * self.s))
            inside = ndi.distance_transform_edt((cov > 0.5) | joined).astype(np.float32)
            X = np.broadcast_to(np.arange(ww, dtype=np.float32), cov.shape)
            Y = np.broadcast_to(np.arange(hh, dtype=np.float32)[:, None], cov.shape)
            skew = (hh - Y) * 0.22
            a = t0 + np.maximum(0, X - skew - np.minimum(inside, lead * self.s) * 1.6 + lead * self.s * 1.6) / (speed * self.s)
        sy0, sx0 = max(0, -y0), max(0, -x0)
        cov = cov[sy0:self.h - y0, sx0:self.w - x0]
        fine = fine[sy0:self.h - y0, sx0:self.w - x0]
        if not np.isscalar(a):
            a = a[sy0:self.h - y0, sx0:self.w - x0]
        self._stamp(max(0, x0), max(0, y0), cov, a, grp, dry, sd=fine)
        own = self.own[max(0, y0):max(0, y0) + fine.shape[0], max(0, x0):max(0, x0) + fine.shape[1]]
        np.maximum(own, fine, out=own)
        return hh / self.s

    def wordmark_edge(self, x, y, width, ty, right=False):
        cov, _ = wordmark_cov(int(round(width * self.s)))
        row = np.nonzero(cov[int(round((ty - y) * self.s))] > 0.5)[0]
        return x + (row[-1] if right else row[0]) / self.s

    def grid(self, x, y, nx, ny, pitch, rad=7, t0=0.0, grp=0, dry=False):
        pts = []
        for j in range(ny):
            for i in range(nx):
                c = (x + i * pitch, y + j * pitch)
                self.circle(c, rad, t0, grp, dry)
                pts.append(c)
        return pts

    def finish(self, extra=None):
        os.makedirs(os.path.join(OUT, self.name), exist_ok=True)
        wet = (self.copper > 0.02) & np.isfinite(self.arr)
        cbin = self.copper > 0.5
        cs = refine(cbin, self.csd)
        sd = ndi.gaussian_filter(cs, 0.5)
        _, (iy, ix) = ndi.distance_transform_edt(~wet, return_indices=True)
        arr = self.arr[iy, ix]
        grp = self.grp[iy, ix]

        gbin = self.groove > 0.5
        gs = refine(gbin, self.gsd)
        gin = np.maximum(gs, 0)
        gout = np.maximum(-gs, 0)
        k = self.s / 1.6
        wide = ndi.gaussian_filter(ndi.maximum_filter(np.minimum(gin, 40 * k), size=int(46 * k) | 1), 5 * k)
        deep = np.clip((wide - 9 * k) / (22 * k), 0, 1)
        depth = (7.5 + 9.0 * deep * deep * (3 - 2 * deep)) * k
        if self.dry_depth != 1.0:
            depth = depth * ndi.gaussian_filter(np.where(gbin & ~ndi.binary_dilation(cbin, iterations=4), self.dry_depth, 1.0).astype(np.float32), 1.5)
        e = (2.6 + 1.6 * deep) * k
        prof = np.clip(gin / e, 0, 1)
        prof = prof * prof * (3 - 2 * prof)
        lip = np.clip(1 - gout / (1.8 * k), 0, 1)
        hgt = ndi.gaussian_filter(-depth * prof - 0.7 * k * lip * lip, 0.8)
        gy, gx = np.gradient(hgt)
        L = np.array([-0.56, -0.66, 0.50])
        L /= np.linalg.norm(L)
        nz = 1.0 / np.sqrt(gx * gx + gy * gy + 1)
        lam = np.clip((-gx * L[0] - gy * L[1] + L[2]) * nz / L[2], 0, 2.2)
        hyp = math.hypot(L[0], L[1])
        ux, uy, tan = L[0] / hyp, L[1] / hyp, L[2] / hyp
        occ = np.zeros_like(hgt)
        for d in np.arange(1.0, 30 * k, 1.25):
            sh = ndi.shift(hgt, (-uy * d, -ux * d), order=1, mode='nearest')
            np.maximum(occ, sh - hgt - d * tan, out=occ)
        shadow = ndi.gaussian_filter(np.clip(occ / (2.2 * k), 0, 1), 1.1 * k)
        ao1 = np.clip((ndi.gaussian_filter(hgt, 5 * k) - hgt) / (7.5 * k), 0, 1)
        ao2 = np.clip((ndi.gaussian_filter(hgt, 16 * k) - hgt) / (12 * k), 0, 1)
        fill = np.clip((gx * 0.6 + gy * 0.45 + 0.66) * nz / 0.66, 0, 1.6)
        H = np.array([L[0], L[1], L[2] + 1.0])
        H /= np.linalg.norm(H)
        spec = np.clip((-gx * H[0] - gy * H[1] + H[2]) * nz, 0, 1) ** 60
        flat = H[2] ** 60
        shade = 0.30 + 0.58 * lam * (1 - 0.88 * shadow) + 0.12 * fill
        shade *= (1 - 0.30 * ao1) * (1 - 0.22 * ao2)
        shade += 0.55 * np.clip(spec - flat, 0, 1) * (1 - shadow)
        halo = ndi.gaussian_filter(gbin.astype(np.float32), 14 * k)
        shade *= 1 - 0.03 * halo * (1 - prof)

        cin = np.maximum(cs, 0)
        cin = np.where(self.own > 0, np.minimum(cin, self.own), cin)
        RM = 17 * k
        rc = ndi.gaussian_filter(np.clip(ndi.maximum_filter(np.minimum(cin, RM), size=int(2 * RM) | 1), 3 * k, RM), 4 * k)
        tt = np.clip(cin / rc, 0, 1)
        dome = np.sqrt(np.clip(1 - (1 - tt) ** 2, 0, 1))
        pil = np.clip(cin / (64 * k), 0, 1)
        hc = ndi.gaussian_filter((0.60 * rc * dome).astype(np.float32), 0.9)
        hc += ndi.gaussian_filter((9.0 * k * pil * pil * (3 - 2 * pil)).astype(np.float32), 7 * k)
        cy, cx = np.gradient(hc)
        cz = 1.0 / np.sqrt(cx * cx + cy * cy + 1)
        cm = ndi.gaussian_filter(cbin.astype(np.float32), 0.8)
        cnx = -cx * cz * cm
        cny = -cy * cz * cm

        def save_gray(a, name, q=92):
            Image.fromarray(np.clip(a * 255 + 0.5, 0, 255).astype(np.uint8), 'L').save(
                os.path.join(OUT, self.name, name), 'WEBP', quality=q, method=6)

        save_gray(self.copper, 'mask.webp', 94)
        save_gray(shade / 1.6, 'shade.webp', 93)
        save_gray(cnx * 0.5 + 0.5, 'nx.webp', 92)
        save_gray(cny * 0.5 + 0.5, 'ny.webp', 92)
        save_gray((np.clip(sd / k, -96, 31) * 2 + 192) / 255.0, 'sdf.webp', 94)

        th, tw = self.h // 2, self.w // 2
        a2 = arr[0:th * 2:2, 0:tw * 2:2]
        g2 = grp[0:th * 2:2, 0:tw * 2:2]
        u = np.where(np.isfinite(a2), np.clip(a2 / TMAX * 65535.0, 0, 65534), 65535).astype(np.uint32)
        tim = np.dstack([(u >> 8).astype(np.uint8), (u & 255).astype(np.uint8), g2])
        Image.fromarray(tim, 'RGB').save(os.path.join(OUT, self.name, 'tim.png'), optimize=True)

        man = {'name': self.name, 'W': self.W, 'H': self.H, 'w': self.w, 'h': self.h, 'tw': tw, 'th': th, 'tmax': TMAX}
        man.update(self.meta)
        if extra:
            man.update(extra)
        json.dump(man, open(os.path.join(OUT, self.name, 'manifest.json'), 'w'))
        sizes = {f: os.path.getsize(os.path.join(OUT, self.name, f)) // 1024 for f in os.listdir(os.path.join(OUT, self.name))}
        print(self.name, self.w, self.h, sizes)
