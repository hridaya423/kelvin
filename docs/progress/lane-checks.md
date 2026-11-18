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

After the five merges: `cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask` 1,062 passed, 0 failed (engine library 1,010); `cargo test --release -p kelvin-app` 6 passed. The rule editor draws on the merged app (`D:/kelvin/snaps/checks/base-rule-editor-hole-size.png`, judged: the hole-size rule shows read-only with its file text).

Then `git merge dev-next` (`21a1c0e`, the schematic lane base and the design bar), at `1830c38`. Conflicts: `core/commands.rs`, `core/queries.rs`, `core/mod.rs`, `core/design.rs`, `core/commit.rs` (both sides; the rule file picker writes no document, `Picker::doc` is `None` as for the schematic variants), `core/tests.rs` (both test sets), `drc/geometry.rs` and `drc/misc.rs` (`shown_text` moved to `pcb::text_vars`), `cli/sch_jobs.rs` (the netlist job keeps the ERC annotation warnings and dev-next's variant choice through the new `sch::netlist::with_variant_netlist`).

Lane base head `b085eac`: engine, CLI and xtask 1,217 passed, 0 failed (engine library 1,098); app release 6 passed, 0 failed. Between the merges and this head: 16 KiCad DRC tests ported (see `drc-clearance.md`), and two fixes they found (rule severity `exclusion` reported as excluded; the arc bounding box adds the radius in wrapping `int`).

## Round 1

Scope in work: drc-clearance.

Next steps:

1. Run the part 3 test ports (`drc/tests_misc.rs`, committed, not yet run) and fix what fails.
2. drc-clearance: run `cargo xtask drc-compare` (release) over the types of the ported providers; record the numbers; fix the differences in the order of their count. Time `copper_clearance` on `demos/jetson-agx-thor-baseboard` in release (`KELVIN_DRC_TRACE=1`).
3. drc-misc: the same gate for its types.

## Last report

Lane base (step 0), head `b085eac`.
