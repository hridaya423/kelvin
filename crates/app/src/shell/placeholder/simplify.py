import sys, math
def dp(pts, eps):
    if len(pts) < 3: return pts
    a, b = pts[0], pts[-1]
    dx, dy = b[0]-a[0], b[1]-a[1]
    L = math.hypot(dx, dy) or 1e-9
    best, idx = -1, 0
    for i in range(1, len(pts)-1):
        p = pts[i]
        d = abs(dy*p[0] - dx*p[1] + b[0]*a[1] - b[1]*a[0]) / L
        if d > best: best, idx = d, i
    if best > eps:
        return dp(pts[:idx+1], eps)[:-1] + dp(pts[idx:], eps)
    return [a, b]
sys.setrecursionlimit(100000)
out = []
for l in open(sys.argv[1]):
    p = l.split()
    if p[0] == 'Z':
        if p[1] not in ('0', '2'): continue
        head, xs = p[:3], list(map(int, p[3:]))
        pts = list(zip(xs[0::2], xs[1::2]))
        s = dp(pts, 15)
        if len(s) < 3: continue
        out.append(' '.join(head + [f'{x} {y}' for x, y in s]))
    else:
        out.append(l.rstrip('\n'))
open(sys.argv[2], 'w', newline='\n').write('\n'.join(out) + '\n')
