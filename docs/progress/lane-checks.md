# Lane checks

Branch `t3/port-checks-lane`. Build directory `C:/kelvin-build/target-checks`. Brief `docs/briefs/lane-checks.md`. Scopes in round order: drc-clearance, drc-misc, properties-2, erc, drc-rule-editor; ui-checks waits for slice 2 of `app-wire` on `dev-next`.

## Step 0 (2026-11-18): lane base

Merged in this order with `git merge --no-ff`:

| Scope | Branch | Head | Conflicts and what was done |
| --- | --- | --- | --- |
| drc-clearance | `t3/drc-clearance-providers` | `bbb0123` | `text_polygons.rs`: two ports of `PCB_TEXT::TransformTextToPolySet`; kept the zones one (buffer, knockout flag), the solder mask provider calls it. `acc_pcb.rs`: kept dev's zone `Layer` accessor with its setter; the shared getter now follows `ZONE::GetLayer`. `xtask/src/drc.rs`: kept the longer error line. |
| drc-misc | `t3/implement-drc-misc-providers` | `ee0dfbd` | `drc/mod.rs`, `drc/registry.rs`: both provider sets, every provider registered with its `run`. `xtask/src/drc.rs`: kept `drop_capped_threaded` and `private_copy`. After the merge `zone_connections.rs` read `CN_ITEM::net(pcb)`; dev caches the net, so it calls `net()`. |
| properties-2 | `t3/port-properties-2` | `ee11f5f` | dev and the branch renamed one barcode text helper differently; kept dev's `simplified_text_shape`. |
| erc | `t3/erc-export-compare-gate` | `c658d2e` | none |
| drc-rule-editor | `t3/drc-rule-editor` | `d0f6948` | `core/commands.rs`, `core/mod.rs`, `core/design.rs`, `core/commit.rs`: both sides kept (the resolution of the saved branch `drc-rule-editor-merge-523f5ac`). |

WIP commits: only drc-clearance ended with one; see `docs/progress/drc-clearance.md`, section "Step 0". The properties-2 barcode setters (`de09740`, "not yet built") build, and their 4 tests pass.

Tests on the lane base: `cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask`: 1,062 passed, 0 failed (engine library 1,010).

## Round 1

Scope in work: drc-clearance.

Next steps:

1. drc-clearance: run `cargo xtask drc-compare` (release) over the types of the ported providers; record the numbers; fix the differences in the order of their count.
2. drc-clearance: time `copper_clearance` on `demos/jetson-agx-thor-baseboard` in release.
3. drc-misc: the same gate for its types.

## Last report

Lane base (step 0).
