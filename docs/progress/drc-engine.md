# Stream drc-engine

Branch: `t3/implement-drc-engine`. Build dir: `CARGO_TARGET_DIR=D:/kelvin/target-drc-engine`. Add `-j 4` and `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp` to every cargo command. Build `-p kelvin-engine -p xtask` (plus `-p kelvin-cli` for the `pcb drc` arm).

Brief: `docs/briefs/drc.md`, part 1.

## Plan and state

| Step | Content | State |
| --- | --- | --- |
| 0 | libeval: `Context` carries a borrowed board (`EnvFamily`), value comparison overrides, geometry-dependent function hook | started |
| 1 | board design settings, net classes, net settings, component classes | not started |
| 2 | `pcb/expr`: resolver, context, functions | not started |
| 3 | `pcb/drc/engine.rs`: implicit rules, `.kicad_dru`, `EvalRules`, worst constraint, net tie, assertions, report path | not started |
| 4 | DRC codes, markers, report (text and JSON), item descriptions | not started |
| 5 | DRC R-tree, provider base, cache generator | not started |
| 6 | `pcb drc` job and CLI arm | not started |
| 7 | providers: track_width, via_diameter, annular_width, hole_size, text_dims, disallow, track_angle, track_segment_length, text_mirroring, footprint_checks, connectivity | not started |
| 8 | registry with empty slots for parts 2 and 3 | not started |
| gate | `cargo xtask drc-compare` | not started |

## Decisions

- **Borrowed board in rule expressions.** libeval's `Context` gains a lifetime: `Context<'a, F>` where `F: EnvFamily` names the per-evaluation state `F::Env<'a>`. Compiled rules (`Ucode<F>`) hold no borrow, so the DRC engine outlives any one board borrow, and each evaluation passes the board.
- **Value subclasses.** KiCad overrides `VALUE::EqualTo` in `PCBEXPR_LAYER_VALUE`, `PCBEXPR_NETCLASS_VALUE`, `PCBEXPR_COMPONENT_CLASS_VALUE`, `PCBEXPR_NET_VALUE`, `PCBEXPR_PINTYPE_VALUE`. libeval's `Value` gets an optional comparison override for these.
- **Unit formatting.** `crates/engine/src/properties/units.rs` is copied byte-identical from the properties branch (commit d18fba4), so that the merge of properties is clean; `properties/mod.rs` holds only that module until the merge.
