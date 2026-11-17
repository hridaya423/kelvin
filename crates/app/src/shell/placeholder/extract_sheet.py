import re, sys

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

def kids(node, name):
    return [c for c in node if isinstance(c, list) and c and c[0] == name]

def kid(node, name):
    k = kids(node, name)
    return k[0] if k else None

def iu(v):
    return int(round(float(v) * 10000))

def prop(node, name):
    for p in kids(node, 'property'):
        if p[1] == name:
            return p[2]

lines = []
for s in kids(root, 'sheet'):
    at, size = kid(s, 'at'), kid(s, 'size')
    lines.append(f'sheet {iu(at[1])} {iu(at[2])} {iu(size[1])} {iu(size[2])} {prop(s, "Sheetname")} {prop(s, "Sheetfile")}')
    for p in kids(s, 'pin'):
        a = kid(p, 'at')
        lines.append(f'pin {iu(a[1])} {iu(a[2])} {a[3]} {p[1]}')
for kind in ('wire', 'bus'):
    for w in kids(root, kind):
        pts = [c for c in kid(w, 'pts') if isinstance(c, list) and c[0] == 'xy']
        for a, b in zip(pts, pts[1:]):
            lines.append(f'{kind} {iu(a[1])} {iu(a[2])} {iu(b[1])} {iu(b[2])}')
for e in kids(root, 'bus_entry'):
    a, size = kid(e, 'at'), kid(e, 'size')
    lines.append(f'wire {iu(a[1])} {iu(a[2])} {iu(a[1]) + iu(size[1])} {iu(a[2]) + iu(size[2])}')
for j in kids(root, 'junction'):
    a = kid(j, 'at')
    lines.append(f'junction {iu(a[1])} {iu(a[2])}')
for l in kids(root, 'label'):
    a = kid(l, 'at')
    lines.append(f'label {iu(a[1])} {iu(a[2])} {l[1]}')
open(out, 'w', encoding='utf-8', newline='\n').write('\n'.join(lines) + '\n')
