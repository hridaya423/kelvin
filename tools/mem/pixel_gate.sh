set -e
merge=$(git log --format=%H --grep="pf-mem: merge v02" -n 1)
work=$TMP/pixel
rm -rf $work && mkdir -p $work
cargo build --profile perf -p kelvin-app --bin kelvin-app
cp $CARGO_TARGET_DIR/perf/kelvin-app.exe $work/app-new.exe
git show $merge^2:crates/render/src/pcb/mod.rs > crates/render/src/pcb/mod.rs
cargo build --profile perf -p kelvin-app --bin kelvin-app
cp $CARGO_TARGET_DIR/perf/kelvin-app.exe $work/app-v02.exe
git checkout -q -- crates/render/src/pcb/mod.rs
for board in jetson-agx-thor-baseboard pic_programmer video; do
  cp -r /d/kelvin/ref/kicad/demos/$board $work/$board
  for which in new v02; do
    for scale in 1 2; do
      $work/app-$which.exe $work/$board/$board.kicad_pro --snap $work/$board-$which-$scale.png --scale $scale --size 1440x900 > $work/$board-$which-$scale.log 2>&1 || echo "snap failed: $board $which $scale"
    done
  done
  for scale in 1 2; do
    if cmp -s $work/$board-new-$scale.png $work/$board-v02-$scale.png; then echo "pixel gate $board scale $scale: identical ($(wc -c < $work/$board-new-$scale.png) bytes)"; else echo "pixel gate $board scale $scale: DIFFERENT"; fi
  done
done
