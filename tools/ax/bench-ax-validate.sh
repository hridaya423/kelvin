#!/bin/bash
# Runs on the Windows PC from the lane's checkout (through pc-sh): for each task, the pass check must fail on the
# seeded copy and pass on a hand-solved copy. Usage: sh tools/ax/bench-ax-validate.sh <task>...
v=D:/kelvin/build/bench-ax/validate
export KELVIN_REF=D:/kelvin/ref KELVIN_KICAD_CONFIG=C:/kelvin-build/kicad-config
kcli=C:/kelvin-build/kcli
demos=D:/kelvin/ref/kicad/demos
kipython() { KICAD_CONFIG_HOME=C:/kelvin-build/kicad-config KICAD_CACHE_HOME=C:/kelvin-build/kicad-cache BENCH_AX_STOCK=D:/KiCad/share/kicad D:/KiCad/bin/python.exe "$@"; }
xtask=D:/kelvin/build/target-v02-bench/debug/xtask.exe
cargo build -q -p xtask 2>/dev/null
for t in "$@"; do
  d=$v/t$t
  rm -rf $d; mkdir -p $d/seeded $d/solved
  $xtask bench-ax prepare $t kicad $d/seeded >/dev/null && $xtask bench-ax prepare $t kicad $d/solved >/dev/null || { echo "t$t prepare failed"; continue; }
  w=$d/solved/work
  case $t in
    1|3|4|9) kipython xtask/fixtures/bench_ax/solve.py $t $w ;;
    2) cp $demos/pic_programmer/pic_programmer.kicad_pcb $w/ ;;
    5) $xtask bench-ax check 5 $d/seeded | grep "seeded mismatches" | sed 's/.*: \[//; s/\]$//' | tr -d '()"' \
         | awk -F', ' '{printf "["; for (i=1;i<=NF;i+=4) printf "%s{\"ref\":\"%s\",\"pin\":\"%s\",\"schematic_net\":\"%s\",\"board_net\":\"%s\"}", (i>1?",":""), $i, $(i+1), $(i+2), $(i+3); print "]"}' > $w/audit.json
       cat $w/audit.json ;;
    6) cp $demos/stickhub/StickHub.kicad_pcb $w/ ;;
    7) mkdir -p $w/fab
       $kcli pcb export gerbers -l F.Cu,B.Cu,F.Mask,B.Mask,F.SilkS,B.SilkS,Edge.Cuts -o $w/fab $w/pic_programmer.kicad_pcb >/dev/null
       $kcli pcb export drill -o $w/fab/ $w/pic_programmer.kicad_pcb >/dev/null
       $kcli pcb export pos --format csv --units mm -o $w/fab/cpl.csv $w/pic_programmer.kicad_pcb >/dev/null
       $kcli sch export bom -o $w/fab/bom.csv $w/pic_programmer.kicad_sch >/dev/null
       $kcli pcb export svg -l F.Cu,Edge.Cuts --mode-single -o $w/fab/top.svg $w/pic_programmer.kicad_pcb >/dev/null
       $kcli pcb render --side top -w 800 -h 600 -o $w/fab/top.png $w/pic_programmer.kicad_pcb >/dev/null ;;
    8) mkdir -p $w/plugins && cp -r xtask/fixtures/bench_ax/silk_normalize $w/plugins/silk_normalize
       kipython xtask/fixtures/bench_ax/solve.py 8 $w ;;
    10) cp $demos/pic_programmer/pic_programmer.kicad_sch $w/ ;;
    11) cp $demos/multichannel/multichannel_mixer.kicad_pcb $w/ ;;
    12) $xtask bench-ax check 12 $d/seeded | grep "missing-3d.txt" >/dev/null
        D:/KiCad/bin/python.exe -c "
import re
t=open('$w/StickHub.kicad_pcb',encoding='utf-8').read()
out=[]
for b in re.split(r'\n\t\(footprint ',t)[1:]:
    ref=re.search(r'\(property \"Reference\" \"([^\"]+)\"',b).group(1)
    models=re.findall(r'\(model \"([^\"]+)\"',b)
    if not models or any(m.startswith('\${KIPRJMOD}/3dmodels/APHB1608') for m in models): out.append(ref)
open('$w/missing-3d.txt','w').write('\n'.join(out)+'\n')"
        $kcli pcb render --side top -w 1600 -h 1200 -o $w/render.png $w/StickHub.kicad_pcb >/dev/null ;;
  esac
  echo "== t$t seeded (must fail)"; $xtask bench-ax check $t $d/seeded | grep -E "^(FAIL|task)"
  echo "== t$t solved (must pass)"; $xtask bench-ax check $t $d/solved | grep -E "^(FAIL|ok|task)"
done
sh C:/kelvin-build/user-files-check
