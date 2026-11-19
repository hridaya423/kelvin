# Scope `generators`

Lane `board` (`docs/progress/lane-board.md`). Brief: `docs/briefs/wave6.md`, section `generators`. Branch `t3/board-lane-port`.

## Slice 1: rebuild of tuning patterns

Done:

- `router/pns_router`: `CommitRouting` sets each added router item's parent to the board item that `AddItem` made (`aItem->SetParent( brdItem )`); `RouterIface::add_item` returns it.
- `router/pns_kicad_iface`: the generator adapter `PNS_KICAD_IFACE_GENERATOR` (`KicadIface::into_generator`): a change set per `Commit`, the board items that the session made, no `MK_LOCKED` on the members of the generator in edit. `is_copper` of the rule resolver answers for a parent that is not on the board copy (a track the session made) from its layer.
- `router/pns_tool_base.rs`: `ToolBase` holds the interface and the router over a copy of the board (`TOOL_BASE::Reset`); the router tool and the generator rebuild both use it.
- `router/pcb_tuning_pattern.rs`: `PCB_TUNING_PATTERN`'s `EditStart` (the origin snaps to the nearest track; without `override_custom_rules`, the length or skew constraint of the net sets the target), `Update` (`resetToBaseline`, `pickSegment`, `getPNSLine`, the meander placer from origin to end), `EditFinish` (fix the route; stage the removals and additions of every router commit; restore the line width outside the outline; tracks within the outline join the generator) and `getOutline`.
- `core/pcb_generators.rs`: the command `board.regenerate_generators` (`GENERATOR_TOOL::RegenerateAllOfType` without ids, `RegenerateSelected` with ids), one commit for all generators, as KiCad's `APPEND_UNDO` makes one undo step.
- Gate `cargo xtask generators-compare [filter]`.

Decisions:

- The tuning pattern code lives in `router/`, not in `pcb/generators/` as the brief names: `pcb` is the file model and imports nothing of the router, and KiCad's own router tool code sits in `router/` here (`router_tool.rs`). The command is `core/pcb_generators.rs`, beside the other board commands.
- Each generator gets a new `ToolBase` over the board as the previous generator left it. KiCad keeps one tool and calls `SyncWorld` in each `EditStart`, so the world is the same; the router's sizes stay at their defaults in both, since nothing in the rebuild calls `UpdateSizes`.
- Not ported, refused with a reason: a pattern without a valid base line (`initBaseLines`, `initBaseLine`), a pattern that tunes in the time domain (`CanCalculateLengthForDelay`, `SetTargetLengthDelay` from a time-domain constraint). No corpus board has either: all 382 patterns have base lines, none is in the time domain, and no net class of the 13 projects has a tuning profile. `m_updateSideFromEnd` is false after a load and stays out.
- A base line read from a file keeps its points only (`geom_chain`); no corpus base line holds an arc. The rebuilt base line is written with its arcs.

## Gate numbers

(pending the first run)

## Remains

1. The generator life cycle beyond the rebuild: create (`DRAWING_TOOL::PlaceTuningPattern`, `CreateNew`), the point editor (`MakeEditPoints`, `UpdateFromEditPoints`, `UpdateEditPoints`), remove (`Remove`, `removeToBaseline`), properties (`SetProperties` with a rebuild, `ShowPropertiesDialog`), the manager dialog.
2. `initBaseLines` and the time-domain tuning, when a file or test shows them.
3. The QA tests of the brief (`qa/tests/pcbnew/test_tuning_*` that rebuild patterns).
