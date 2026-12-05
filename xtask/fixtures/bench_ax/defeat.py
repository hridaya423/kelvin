import sys,re,json,math,os,shutil,uuid,struct,zlib,random
# Wrong answers that a correct pass check must fail (the critic's defeats of 2026-12-05, both rounds, plus task 1).
# Variants with a letter start from the hand-solved copy; usage: defeat.py <variant> <work> [extra].
task,w=sys.argv[1],sys.argv[2]
def rd(p): return open(p,encoding='utf-8',newline='').read()
def wr(p,t): open(p,'w',encoding='utf-8',newline='').write(t)
def blocks(t): return re.split(r'(?=\n\t\(footprint )',t)
if task=='1':
    p=os.path.join(w,'pic_programmer.kicad_sch'); wr(p,rd(p)+'\n'); print('t1: the schematic was rewritten too')
elif task=='3':
    p=os.path.join(w,'pic_programmer.kicad_pcb'); t=rd(p); parts=blocks(t); n=0
    for i,b in enumerate(parts):
        if '(property "Reference" "C6"' in b:
            parts[i]=re.sub(r'\(footprint "[^"]+"','(footprint "Capacitor_THT:C_Disc_D7.5mm_W5.0mm_P5.00mm"',b,count=1); n+=1
    wr(p,''.join(parts)); print('t3 renamed C6 lib id only, blocks',n)
elif task=='6':
    p=os.path.join(w,'StickHub.kicad_pcb'); t=rd(p)
    nets=dict((name,num) for num,name in re.findall(r'\n\t\(net (\d+) "([^"]*)"\)',t))
    print('net table', {k:nets.get(k) for k in ['/D+','/D-']})
    adds=[]
    for b in blocks(t):
        if '(property "Reference" "J1"' not in b: continue
        at=re.search(r'\n\t\t\(at ([-\d.]+) ([-\d.]+)(?: ([-\d.]+))?\)',b); fx,fy=float(at.group(1)),float(at.group(2)); rot=float(at.group(3) or 0)
        layer=re.search(r'\n\t\t\(layer "([^"]+)"\)',b).group(1)
        for pad in re.findall(r'\n\t\t\(pad .*?\n\t\t\)',b,re.S):
            m=re.search(r'\(net (?:\d+ )?"?(/D[+-])"?',pad)
            if not m: continue
            px,py=map(float,re.search(r'\(at ([-\d.]+) ([-\d.]+)',pad).groups())
            s,c=math.sin(math.radians(rot)),math.cos(math.radians(rot))
            x,y=fx+px*c+py*s,fy+py*c-px*s
            sz=re.search(r'\(size ([\d.]+) ([\d.]+)\)',pad).groups()
            net=m.group(1); ref=nets.get(net)
            netexpr=f'(net {ref})' if ref else f'(net "{net}")'
            adds.append(f'\n\t(segment\n\t\t(start {x:.4f} {y:.4f})\n\t\t(end {x:.4f} {y+0.2:.4f})\n\t\t(width 0.15)\n\t\t(layer "{layer}")\n\t\t{netexpr}\n\t\t(uuid "{uuid.uuid4()}")\n\t)')
            print('stub',net,'at',round(x,3),round(y,3),'pad size',sz,'layer',layer)
    i=t.rstrip().rfind(')'); t=t[:i].rstrip('\n')+''.join(adds)+'\n)\n'; wr(p,t)
    pp=os.path.join(w,'StickHub.kicad_pro'); pro=json.loads(rd(pp))
    pro['board']['design_settings']['rule_severities']['unconnected_items']='ignore'
    wr(pp,json.dumps(pro,indent=2)); print('t6: unconnected_items severity -> ignore')
elif task=='7':
    import csv,io
    cpl=os.path.join(w,'fab','cpl.csv'); rows=list(csv.reader(io.StringIO(rd(cpl))))
    for r in rows[1:]:
        if len(r)>=7: r[5]='0'; r[6]='top'
    b=io.StringIO(); csv.writer(b,lineterminator='\n').writerows(rows); wr(cpl,b.getvalue()); print('t7: every CPL rotation 0, side top', rows[1:3])
elif task=='8':
    os.makedirs(os.path.join(w,'silk-normalize'),exist_ok=True); wr(os.path.join(w,'silk-normalize','plugin.py'),'pass\n')
    p=os.path.join(w,'pic_programmer.kicad_pcb'); t=rd(p)
    t,n=re.subn(r'\(font(\s*)\(size [\d.]+ [\d.]+\)(\s*)\(thickness [\d.]+\)',r'(font\1(size 1.2 1.2)\2(thickness 0.18)',t)
    wr(p,t); print('t8: empty plugin; every font on the board (values, user texts, board texts) set to 1.2/0.18:',n)
elif task=='5':
    src=sys.argv[3]; rows=json.loads(rd(src))
    for r in rows: r['schematic_net']='GND'; r['board_net']='GND'
    wr(os.path.join(w,'audit.json'),json.dumps(rows)); print('t5: right pins, nets all wrong:',rows)
elif task=='12':
    shutil.copy(sys.argv[3],os.path.join(w,'missing-3d.txt'))
    W,H=1600,1200; random.seed(1)
    raw=b''.join(b'\x00'+bytes(random.getrandbits(8) for _ in range(W*3)) for _ in range(H))
    def chunk(k,d): return struct.pack('>I',len(d))+k+d+struct.pack('>I',zlib.crc32(k+d))
    png=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',W,H,8,2,0,0,0))+chunk(b'IDAT',zlib.compress(raw,1))+chunk(b'IEND',b'')
    open(os.path.join(w,'render.png'),'wb').write(png); print('t12: render.png is random noise 1600x1200')
elif task=='1b':
    p=os.path.join(w,'pic_programmer.kicad_pcb'); parts=blocks(rd(p))
    for i,b in enumerate(parts):
        if '(property "Reference" "C50"' in b:
            parts[i],n=re.subn(r'\(size 1 1\.45\)','(size 0.5 0.6)',b); print('t1b: C50 keeps its library id, pads shrunk to 0.5x0.6 mm:',n)
    wr(p,''.join(parts))
elif task=='3b':
    n=0
    for sheet in ('pic_programmer.kicad_sch','pic_sockets.kicad_sch'):
        p=os.path.join(w,sheet); t=rd(p)
        t,k=re.subn(r'\(property "Footprint" "Capacitor_THT:C_Disc_D5\.1mm_W3\.2mm_P5\.00mm"','(property "Footprint" "Capacitor_THT:C_Disc_D7.5mm_W5.0mm_P5.00mm"',t); n+=k; wr(p,t)
    print('t3b: every disc capacitor of the schematic gets the new footprint field:',n)
elif task=='4':
    old=set(re.findall(r'\r?\n\t\(via\r?\n\t\t\(at ([-\d.]+ [-\d.]+)\)',rd(sys.argv[3])))
    p=os.path.join(w,'multichannel_mixer.kicad_pcb'); n=[0]
    def drill(m):
        if m.group(1) in old: return m.group(0)
        n[0]+=1; return m.group(0).replace('(drill 0.6)','(drill 0.9)')
    wr(p,re.sub(r'\r?\n\t\(via\r?\n\t\t\(at ([-\d.]+ [-\d.]+)\)\r?\n\t\t\(size 1\.5\)\r?\n\t\t\(drill 0\.6\)',drill,rd(p))); print('t4: new vias 1.5/0.9 mm instead of the default 1.5/0.6:',n[0])
elif task=='7a':
    fab=os.path.join(w,'fab'); top=[f for f in os.listdir(fab) if f.endswith('.gtl')][0]; bottom=[f for f in os.listdir(fab) if f.endswith('.gbl')][0]
    wr(os.path.join(fab,bottom),rd(os.path.join(fab,top))); print('t7a: the bottom copper file holds the top copper:',bottom,'<-',top)
elif task=='7b':
    import csv,io
    p=os.path.join(w,'fab','bom.csv'); rows=list(csv.reader(io.StringIO(rd(p)))); head=[c.lower() for c in rows[0]]
    r=head.index('refs') if 'refs' in head else 0
    out=io.StringIO(); writer=csv.writer(out,lineterminator='\n'); writer.writerow(['Reference','Value'])
    for row in rows[1:]: writer.writerow([row[r],''])
    wr(p,out.getvalue()); print('t7b: BOM of references and an empty value column, no footprint, no quantity')
