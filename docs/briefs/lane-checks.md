# Lane `checks`: DRC, ERC, properties, the rule editor, the checks panel

Read `lanes.md` first; its rules apply. Build directory: `C:/kelvin-build/target-checks`. Lane index: `docs/progress/lane-checks.md`.

Design bar: `docs/design-bar.md` applies to drc-rule-editor and ui-checks (rule 13 of `lanes.md`).

## Step 0: merge order

| Scope | Branch | Head on 2026-11-18 |
| --- | --- | --- |
| drc-clearance | `t3/drc-clearance-providers` | `bbb0123` (WIP commit last) |
| drc-misc | `t3/implement-drc-misc-providers` | `ee0dfbd` |
| properties-2 | `t3/port-properties-2` | `ee11f5f` |
| erc | `t3/erc-export-compare-gate` | `c658d2e` |
| drc-rule-editor | `t3/drc-rule-editor` | `d0f6948` |

drc-clearance and drc-misc both edit `crates/engine/src/pcb/drc/`: expect conflicts in `drc/mod.rs` and the provider list; keep both sides in KiCad's provider order.

## Scopes, in order

1. **drc-clearance**. Brief `drc.md`, part 2. On `dev`: `drc-compare` 301 boards equal, 0 different, 6 without an oracle, for the providers that exist. Each new provider must keep that number and add its violations.
2. **drc-misc**. Brief `drc.md`, part 3.
3. **properties-2**. Brief `properties-2.md`, progress `docs/progress/properties-2.md`. The ledger counts 26 incomplete accessors. One finding from the barcode scope: the barcode accessors in `properties/acc_pcb.rs` skip `KeepSquare`, the 1 mm margin clamp, the change of the error correction level from H to Q on a kind change, and the `Rotate` semantics; port them from `pcbnew/pcb_barcode.cpp` with one test each.
4. **erc**. Brief `erc.md`, progress `docs/progress/erc.md`. Pass 3: (a) with `KICAD_CLI` set, `pic_programmer` gives 44 `footprint_link_issues` in Kelvin and 49 in KiCad: find the five; run `erc-compare` with `KICAD_CLI` set and record the numbers again (the record 357 equal, 55 equal apart from pointer order, 10 different of 422 may come from runs without the stock libraries); (b) connect `check_annotation` of sch-edit to the ERC run where `ERC_TESTER` and `kicad-cli sch erc` call it, and count `unannotated`, `duplicate_reference`, `extra_units`, `unit_value_mismatch` in `erc-compare`; (c) `issue25406` (`net_not_bus_member`); (d) the 9 files that depend on KiCad's load-time R-tree; (e) the open rows.
5. **drc-rule-editor**. Brief `ui.md`, section `drc-rule-editor`. Slice 1 is on `dev`. Slice 2, the dialog under `crates/app/src/setup/rule_editor/`: show `hole_size` rules read-only instead of dropping them, and do not merge two rules without telling the user; the saver's "as KiCad" mode stays for the gate.
6. **ui-checks** (new; starts when slice 2 of `app-wire` from lane `shell` is on `dev-next`; the orchestrator tells you). Brief `ui.md`, section `ui-checks`.

## Scope move of 2026-11-22 16:21

The orchestrator moved the scope `setup-panels` from lane `shell` to this lane (25 open rows, weight 71: the preferences and setup panels of `docs/parity/11-dialogs.md`, Assign Netclass, Schematic Setup, Manage Design Block Libraries). Brief: `ui.md`, section `setup-panels`. The code is in `crates/app/src/setup/`, where this lane already keeps `setup/rule_editor/`. `python C:/kelvin-build/next-rows.py checks` lists the rows with the others of this lane.

## Scope move of 2026-11-23 03:55

To lane schematic (`sch-extra`): the violation `bus_to_net_conflict` and Color settings: Override individual item colors reaches the schematic painter.

## Scope move of 2026-11-23 05:55

To lane board (`board-extra`): the three router rows. To lane views (`views-extra`): the four panels of the DRC rule editor (bitmap overlay, condition group, condition row, object selector), Setup rules: syntax colouring and line numbers, Mouse settings: the right button drag action, Common settings: effect on the open session. You keep the colour settings, the zone rows, the DRC row, the Spacemouse row and the DRC and ERC report differences of the job rows.

## Scope move of 2026-11-23 08:00

The two router rows come back to you, in the stream `router` (lane board did not start them): Router: PNS regression logs compared with a KiCad 10 log, and Router: differential pair to a target on the 45 degree diagonal of the start pad.

## Scope move of 2026-11-23 09:50

The row "Python scripting: pcbnew package, board read calls" (`LoadBoard`, `GetBoard`, `BOARD`, `FOOTPRINT` and the read calls that the row lists) is yours, in the stream `checks-extra` (from lane plugins, which keeps the other SWIG classes and the five plugins). Read `docs/progress/lane-plugins.md` for where the package lives and how its oracle calls run.

## Scope move of 2026-11-23 12:56

The stream `setup-panels` goes back to lane shell (its `unverified: ` rows). You keep `drc`, `erc`, `ui-checks`, `router`, `zones`, `checks-extra`.

## Scope move of 2026-11-23 16:58

Work order of the relay, 2026-11-23 16:50 and 16:54 (the user: "ok hmu as soon as its 100"; "i want to make sure 100% means like fully 100% is done"). 100 % means: every row is `done`; no row has an `unverified: ` note (its full gate ran on the whole corpus and passed, or its interactive test ran); the row list is complete against KiCad's own lists. Order of work in a lane: feature rows, then the set-aside rows (speed rows, database drivers, the 5 zone fills as an exact port, the Board painter layer), then the `unverified: ` list. The one exception: a Space mouse row closes with `unverified: no 3Dconnexion device`. No route round the session boundary (rule 31). Yours: the `pcbnew` board read calls; the preparation of the PNS regression logs (the list of boards and router operations, the script for a `kicad/kicad:10.0.8` container with Xvfb and `xdotool`; start nothing). The zone fill row went to lane board.

## Scope move of 2026-11-23 18:33

The user raised the cap of child agents from eight to ten on 2026-11-23 (the user's words: "can you make sure it is working as much as possible bro. like you can raise it to about 2 more lanes. so 10 lanes. i want it done ASAP"). At most ten child agents run at one time; never an eleventh. The 9 router action rows of the list check (`pcbnew.InteractiveRouter.*`: the via placement actions, Switch Track Posture, the corner mode actions) go to lane board (stream `board-extra`). You keep the PNS regression logs, the `pcbnew` board read calls and your other streams.
