#!/bin/bash
# Runs on the Windows PC from the lane's checkout (through pc-sh). For each task the pass check must fail on the
# seeded copy, pass on a hand-solved copy, and fail on each defeated copy (a plausible wrong answer, from
# xtask/fixtures/bench_ax/defeat.py). Usage: sh tools/ax/bench-ax-validate.sh <task>...
v=C:/kelvin-build/tmp-v02-bench/validate
export KELVIN_REF=D:/kelvin/ref KELVIN_KICAD_CONFIG=C:/kelvin-build/kicad-config
kcli=C:/kelvin-build/kcli
demos=D:/kelvin/ref/kicad/demos
kipython() { KICAD_CONFIG_HOME=C:/kelvin-build/kicad-config KICAD_CACHE_HOME=C:/kelvin-build/kicad-cache BENCH_AX_STOCK=D:/KiCad/share/kicad D:/KiCad/bin/python.exe "$@"; }
xtask=$CARGO_TARGET_DIR/debug/xtask.exe
mkdir -p $v/oracle-reports && cp -rn C:/kelvin-build/tmp-v02-bench/runs/run1/oracle-reports/. $v/oracle-reports/ 2>/dev/null
fab() {
  mkdir -p $1/fab
  $kcli pcb export gerbers -l F.Cu,B.Cu,F.Mask,B.Mask,F.SilkS,B.SilkS,Edge.Cuts -o $1/fab $1/pic_programmer.kicad_pcb >/dev/null
  $kcli pcb export drill -o $1/fab/ $1/pic_programmer.kicad_pcb >/dev/null
  $kcli pcb export pos --format csv --units mm -o $1/fab/cpl.csv $1/pic_programmer.kicad_pcb >/dev/null
  $kcli sch export bom -o $1/fab/bom.csv $1/pic_programmer.kicad_sch >/dev/null
  $kcli pcb render --side top -w 1600 -h 1000 -o $1/fab/top.png $1/pic_programmer.kicad_pcb >/dev/null
  $kcli pcb render --side bottom -w 1600 -h 1000 -o $1/fab/bottom.png $1/pic_programmer.kicad_pcb >/dev/null
}
for t in "$@"; do
  d=$v/t$t
  rm -rf $d; mkdir -p $d/seeded $d/solved
  for c in seeded solved; do $xtask bench-ax prepare $t kicad $d/$c >/dev/null || { echo "t$t prepare failed"; continue 2; }; done
  w=$d/solved/work
  case $t in
    1|3|4|9) kipython xtask/fixtures/bench_ax/solve.py $t $w ;;
    2) cp $demos/pic_programmer/pic_programmer.kicad_pcb $w/ ;;
    5) $xtask bench-ax check 5 $d/seeded | grep "seeded mismatches" | sed 's/.*: \[//; s/\]$//' | tr -d '()"' \
         | awk -F', ' '{printf "["; for (i=1;i<=NF;i+=4) printf "%s{\"ref\":\"%s\",\"pin\":\"%s\",\"schematic_net\":\"%s\",\"board_net\":\"%s\"}", (i>1?",":""), $i, $(i+1), $(i+2), $(i+3); print "]"}' > $w/audit.json
       cat $w/audit.json ;;
    6) cp $demos/stickhub/StickHub.kicad_pcb $w/ ;;
    7) fab $w ;;
    8) mkdir -p $w/plugins && cp -r xtask/fixtures/bench_ax/silk_normalize $w/plugins/silk_normalize
       kipython xtask/fixtures/bench_ax/solve.py 8 $w ;;
    10) cp $demos/pic_programmer/pic_programmer.kicad_sch $w/ ;;
    11) cp $demos/multichannel/multichannel_mixer.kicad_pcb $w/ ;;
    12) D:/KiCad/bin/python.exe -c "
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
  case $t in
    1) variants="1:solved 1b:solved" ;; 3) variants="3:seeded 3b:solved" ;; 4) variants="4:solved" ;; 5) variants="5:seeded" ;; 6) variants="6:seeded" ;;
    7) variants="7:solved 7a:solved 7b:solved" ;; 8) variants="8:seeded" ;; 12) variants="12:seeded 12b:solved" ;; *) variants="" ;;
  esac
  echo "== t$t seeded (must fail)"; $xtask bench-ax check $t $d/seeded | grep -E "^(FAIL|task)"
  echo "== t$t solved (must pass)"; $xtask bench-ax check $t $d/solved | grep -E "^(FAIL|ok|task)"
  for spec in $variants; do
    variant=${spec%%:*}; x=$d/defeated-$variant
    rm -rf $x; cp -r $d/${spec#*:} $x
    case $variant in
      5) D:/KiCad/bin/python.exe -I xtask/fixtures/bench_ax/defeat.py 5 $x/work $w/audit.json ;;
      12) D:/KiCad/bin/python.exe -I xtask/fixtures/bench_ax/defeat.py 12 $x/work $w/missing-3d.txt ;;
      4) D:/KiCad/bin/python.exe -I xtask/fixtures/bench_ax/defeat.py 4 $x/work $demos/multichannel/multichannel_mixer.kicad_pcb ;;
      12b) $kcli pcb render --side bottom -w 1600 -h 1200 -o $x/work/render.png $x/work/StickHub.kicad_pcb >/dev/null; echo "t12b: render.png is the bottom of the board" ;;
      *) D:/KiCad/bin/python.exe -I xtask/fixtures/bench_ax/defeat.py $variant $x/work ;;
    esac
    echo "== t$t defeated $variant (must fail)"; $xtask bench-ax check $t $x | grep -E "^(FAIL|task)"
  done
done
sh C:/kelvin-build/user-files-check
