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

## Slice 2: delete and layer of a tuning pattern

Done (code, not yet built at the time of writing):

- `router/pcb_tuning_pattern.rs`: `removeToBaseline` (the line through the base line's ends gives way, in the root world, to the line with the base line in place; the interface hears of each old link as removed and each new link as added), `Remove` (both base lines for a pair; `recoverBaseline` when no line passes the ends) and `recoverBaseline` (the segments and arcs within the outline give way to the base lines at the narrowest width that the outline touches, 0.1 mm without one). `pub fn remove` gives the board changes of every change set, unfiltered, as `Remove` stages them.
- `core/pcb_generators.rs`: `remove_generators`, the generator-only branch of `EDIT_TOOL::DeleteItems`: for each generator in turn, `genRemove` on the board that the previous one left, then the generator goes. `board_item.delete` calls it when only tuning patterns are named, in place of the refusal; the action `pcbnew.Generator.genRemove` maps to `board_item.delete`.
- `core/pcb_property.rs`: the Layer of a tuning pattern is complete: `PCB_TUNING_PATTERN::SetLayer` sets the layer of each member (`PCB_TRACK::SetLayer`; `PCB_VIA::SetLayer` sets the drill's start layer).
- Tests: `core/pcb_generators_tests.rs` (`set_layer_propagates_to_member_tracks`, the port of QA `SetLayerPropagatesToMemberTracks`; `deleting_only_a_tuning_pattern_puts_back_its_base_lines`, with undo) and `router/pcb_tuning_pattern.rs` (`recover_baseline_follows_moved_layer`, the port of QA `RecoverBaselineFollowsMovedLayer`), on `qa/data/pcbnew/issue17971`.

Decisions:

- A pattern without valid base lines is not refused by delete: KiCad's `Remove` then removes the generator only and leaves its tracks.
- A pattern in the time domain is not refused by delete: `Remove` does not tune.

## Slice 3: move of a lone tuning pattern

Done (code, not yet built at the time of writing):

- `router/pcb_tuning_pattern.rs`: `regenerate` takes a movement: `EditStart`, then `PCB_TUNING_PATTERN::Move` under `IN_EDIT` (origin and end move; tracks and base lines stay), `Update` and `EditFinish`. The rebuild passes no movement.
- `core/pcb_generators.rs`: `board.move_tuning_pattern` (`id`, `dx`, `dy`), the lone-generator branch of `EDIT_TOOL::doMoveSelection` (`genStartEdit`, `Move`, `genUpdateEdit`, `genFinishEdit`, one commit). A locked pattern is refused, as the move tool moves nothing. The per-generator commit code is shared with the rebuild (`edit`).
- Test: `moving_a_lone_tuning_pattern_slides_it_along_its_line` in `core/pcb_generators_tests.rs` (issue17971, 0.5 mm along the line, with undo).

Decisions:

- One move step. KiCad's interactive drag runs `Move` and `genUpdateEdit` for each mouse motion, and each `Update` starts from the base line that the previous one left; an agent gives the final offset once. The app's drag loop can call the command per step if it wants KiCad's intermediate states.
- `item.move` (engine-core's raw move) of a generator stays a rigid move of the pattern and its members, as `board_item.move_exact` is in KiCad (`PCB_TUNING_PATTERN::Move` without `IN_EDIT`).

## Slice 4: the generators manager

Done (code, not yet built at the time of writing):

- `core/pcb_generators.rs`: the query `board.generators`, the table of `DIALOG_GENERATORS::RebuildModels`: one table per generator name in name order (`std::map<wxString, ...>`), one row per generator in uuid order (`std::map<KIID, ...>`, byte order), with the net (`m_lastNetName`) and the tuning text (`m_tuningInfo` as `SetProperties` makes it from the loaded length and status: `MessageTextFromValue` in mm, or ps in the time domain, then the status; empty for a length of 0). The dialog's buttons are `board.regenerate_generators` with and without ids.
- Test: `the_generators_query_lists_the_manager_table` (issue17971, a KiCad 8 file without a tuned length: empty text; diff_pair_uncoupled_tuning_drc: "42.7173 mm (tuned)").

Decisions:

- The empty column that `PCB_GENERATOR::GetRowData` adds (`{ {} }` without `GENERATOR_ORDER`) is left out: it has no name and no value. The UUID column, hidden in the dialog, is the row's `id`.
- After a rebuild in the session, KiCad's text uses the user's units (`Update`); the engine has no user units, so the query always gives the loaded form.

## Slice 5: the point editor on a tuning pattern

Done (code, not yet built at the time of writing):

- `router/pcb_tuning_pattern.rs`: `MakeEditPoints` (origin, end, amplitude handle, spacing handle; on the centre line of a pair) and `UpdateFromEditPoints` (the origin and the end from their points; the active amplitude handle sets the maximum amplitude and the side, the active spacing handle the spacing, both truncated to 0.01 mm by KiCad's integer division `value / mmToIU( 0.01 )`), with `SetMaxAmplitude`'s clamps. `regenerate` takes a `PatternEdit` (`Rebuild`, `Move`, `MovePoint`); the points are made before `EditStart`, as the point editor makes them on selection.
- `core/pcb_corner.rs`: `board_item.edit_points` lists the four points of a tuning pattern, and `board_item.move_point` with `point` 0 to 3 runs `genStartEdit`, `UpdateFromEditPoints`, `genUpdateEdit` and `genFinishEdit` in one commit (`pcb_generators::move_point`).
- Test: `the_point_editor_sets_the_amplitude_of_a_tuning_pattern` (issue17971: the four points as `MakeEditPoints` gives them, worked by hand; the amplitude handle 0.5 mm farther out gives 1.5 mm, left side; undo).

## Gate numbers

(pending the first run)

## Remains

Next slice (6), creation, as `DRAWING_TOOL::PlaceTuningPattern` runs it with two clicks: a command with the mode, the track and the two points. Steps: `CreateNew` (the mode's meander defaults from `board.design_settings.tuning_pattern_settings` in the project, read through `ProjectFile::get`, each entry starting from `PNS::MEANDER_SETTINGS()`; the length or skew constraint of the track; `IS_NEW`), `applyCommonSettings`, the first click's closest point on the track's shape as origin and end, the second point as end with `UpdateSideFromEnd`, then `EditStart` with `initBaseLines` (`initBaseLine` per line, the coupled line for both pair modes) and the `m_updateSideFromEnd` branch, `Update`, `EditFinish`. Refused as KiCad refuses: a track inside another tuning pattern.


1. The generator life cycle beyond the rebuild: create (`DRAWING_TOOL::PlaceTuningPattern`, `CreateNew`), the point editor (`MakeEditPoints`, `UpdateFromEditPoints`, `UpdateEditPoints`), remove (`Remove`, `removeToBaseline`), properties (`SetProperties` with a rebuild, `ShowPropertiesDialog`), the manager dialog.
2. `initBaseLines` and the time-domain tuning, when a file or test shows them.
3. The QA tests of the brief (`qa/tests/pcbnew/test_tuning_*` that rebuild patterns).
