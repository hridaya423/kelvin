STEP 1 DONE, head 2735ad346

# Speed B1b: zone fill, second item

Branch `speed/zone-fill`, worktree `C:/Users/mukes/.t3/worktrees/kicadrust/t3-27f96e48-4b0fcb39567b1c07`, build directory `C:/kelvin-build/target-speed-zones`, profile `perf`, scratch `C:/kelvin-build/tmp-speed-zones`.

## Step 1: merge of `dev` (2026-11-29)

`git merge dev` (dev `a950904a6`) into `f2b45f5bd`. Merge commit `2735ad346`.

- `geom/shape_poly_set/split.rs` (text conflict). Both sides made `find_exterior_waist` faster. The merge keeps `dev`'s exact pre-check (a sweep over the closed boxes of all segment pairs that runs the full waist test on both orders; when it finds no waist, no R-tree is built) and removes this branch's `may_have_waist`, which the sweep supersedes. `is_exterior_waist` keeps this branch's `OutlineIndex` (an R-tree of all outline edges with the crossing test of `point_inside` at accuracy 0), so each candidate pair no longer scans every outline. The KiCad R-tree search after the pre-check is unchanged, so the first waist found is the same.
- `crates/engine/Cargo.toml`: both sides added `rayon = "1"`; one line kept.
- `pcb/connectivity/algo.rs`: `add_zones` now uses `dev`'s `zone_layers_in_parallel` (largest fill first, the board's zone triangulation cache). No text conflict.
- `fracture.rs` (this branch: `Fracture` per polygon on rayon; `dev`: hole bridges by y bucket) and `libeval/vm.rs` merged without change.

Proof of the merge (perf build of the merge):

- `zones-digest`, 26 boards, all threads: 26 of 26 equal to the base (`runs/b2.txt`). `RAYON_NUM_THREADS=1`: 26 of 26 equal (`runs/m1s.txt`).
- `connectivity-digest`, the same 26 boards: 26 of 26 equal to the `dev` binary of `target-bench` (`runs/cdev.txt` against `runs/cm1.txt`).
- `cargo test --profile perf -p kelvin-engine --lib -- zone geom connectivity drc libeval`: 601 passed, 0 failed.
- `cargo check --profile perf --workspace --all-targets`: passes.

Digest-run fill times after the merge (loaded machine): all threads jetson 19.2 s, vme-wren 61.4 s, video 4.7 s, kit-dev 1.5 s, pic_programmer 0.51 s; one thread jetson 47.2 s, vme-wren 100.2 s, video 6.2 s, kit-dev 2.4 s, pic_programmer 0.40 s.
