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

Done (tests pass on `0295aa5b`):

- `router/pcb_tuning_pattern.rs`: `removeToBaseline` (the line through the base line's ends gives way, in the root world, to the line with the base line in place; the interface hears of each old link as removed and each new link as added), `Remove` (both base lines for a pair; `recoverBaseline` when no line passes the ends) and `recoverBaseline` (the segments and arcs within the outline give way to the base lines at the narrowest width that the outline touches, 0.1 mm without one). `pub fn remove` gives the board changes of every change set, unfiltered, as `Remove` stages them.
- `core/pcb_generators.rs`: `remove_generators`, the generator-only branch of `EDIT_TOOL::DeleteItems`: for each generator in turn, `genRemove` on the board that the previous one left, then the generator goes. `board_item.delete` calls it when only tuning patterns are named, in place of the refusal; the action `pcbnew.Generator.genRemove` maps to `board_item.delete`.
- `core/pcb_property.rs`: the Layer of a tuning pattern is complete: `PCB_TUNING_PATTERN::SetLayer` sets the layer of each member (`PCB_TRACK::SetLayer`; `PCB_VIA::SetLayer` sets the drill's start layer).
- Tests: `core/pcb_generators_tests.rs` (`set_layer_propagates_to_member_tracks`, the port of QA `SetLayerPropagatesToMemberTracks`; `deleting_only_a_tuning_pattern_puts_back_its_base_lines`, with undo) and `router/pcb_tuning_pattern.rs` (`recover_baseline_follows_moved_layer`, the port of QA `RecoverBaselineFollowsMovedLayer`), on `qa/data/pcbnew/issue17971`.

Decisions:

- A pattern without valid base lines is not refused by delete: KiCad's `Remove` then removes the generator only and leaves its tracks.
- A pattern in the time domain is not refused by delete: `Remove` does not tune.

## Slice 3: move of a lone tuning pattern

Done (tests pass on `0295aa5b`):

- `router/pcb_tuning_pattern.rs`: `regenerate` takes a movement: `EditStart`, then `PCB_TUNING_PATTERN::Move` under `IN_EDIT` (origin and end move; tracks and base lines stay), `Update` and `EditFinish`. The rebuild passes no movement.
- `core/pcb_generators.rs`: `board.move_tuning_pattern` (`id`, `dx`, `dy`), the lone-generator branch of `EDIT_TOOL::doMoveSelection` (`genStartEdit`, `Move`, `genUpdateEdit`, `genFinishEdit`, one commit). A locked pattern is refused, as the move tool moves nothing. The per-generator commit code is shared with the rebuild (`edit`).
- Test: `moving_a_lone_tuning_pattern_slides_it_along_its_line` in `core/pcb_generators_tests.rs` (issue17971, 0.5 mm along the line, with undo).

Decisions:

- One move step. KiCad's interactive drag runs `Move` and `genUpdateEdit` for each mouse motion, and each `Update` starts from the base line that the previous one left; an agent gives the final offset once. The app's drag loop can call the command per step if it wants KiCad's intermediate states.
- `item.move` (engine-core's raw move) of a generator stays a rigid move of the pattern and its members, as `board_item.move_exact` is in KiCad (`PCB_TUNING_PATTERN::Move` without `IN_EDIT`).

## Slice 4: the generators manager

Done (tests pass on `0295aa5b`):

- `core/pcb_generators.rs`: the query `board.generators`, the table of `DIALOG_GENERATORS::RebuildModels`: one table per generator name in name order (`std::map<wxString, ...>`), one row per generator in uuid order (`std::map<KIID, ...>`, byte order), with the net (`m_lastNetName`) and the tuning text (`m_tuningInfo` as `SetProperties` makes it from the loaded length and status: `MessageTextFromValue` in mm, or ps in the time domain, then the status; empty for a length of 0). The dialog's buttons are `board.regenerate_generators` with and without ids.
- Test: `the_generators_query_lists_the_manager_table` (issue17971, a KiCad 8 file without a tuned length: empty text; diff_pair_uncoupled_tuning_drc: "42.7173 mm (tuned)").

Decisions:

- The empty column that `PCB_GENERATOR::GetRowData` adds (`{ {} }` without `GENERATOR_ORDER`) is left out: it has no name and no value. The UUID column, hidden in the dialog, is the row's `id`.
- After a rebuild in the session, KiCad's text uses the user's units (`Update`); the engine has no user units, so the query always gives the loaded form.

## Slice 5: the point editor on a tuning pattern

Done (tests pass on `0295aa5b`):

- `router/pcb_tuning_pattern.rs`: `MakeEditPoints` (origin, end, amplitude handle, spacing handle; on the centre line of a pair) and `UpdateFromEditPoints` (the origin and the end from their points; the active amplitude handle sets the maximum amplitude and the side, the active spacing handle the spacing, both truncated to 0.01 mm by KiCad's integer division `value / mmToIU( 0.01 )`), with `SetMaxAmplitude`'s clamps. `regenerate` takes a `PatternEdit` (`Rebuild`, `Move`, `MovePoint`); the points are made before `EditStart`, as the point editor makes them on selection.
- `core/pcb_corner.rs`: `board_item.edit_points` lists the four points of a tuning pattern, and `board_item.move_point` with `point` 0 to 3 runs `genStartEdit`, `UpdateFromEditPoints`, `genUpdateEdit` and `genFinishEdit` in one commit (`pcb_generators::move_point`).
- Test: `the_point_editor_sets_the_amplitude_of_a_tuning_pattern` (issue17971: the four points as `MakeEditPoints` gives them, worked by hand; the amplitude handle 0.5 mm farther out gives 1.5 mm, left side; undo).

## Slice 6: creation of a tuning pattern

Done (the generator tests, 8 of 8, pass on `af36b189`; the full run on `0295aa5b` passed all others):

- `router/pcb_tuning_pattern/` is a directory now: `mod.rs` (the former file), `create.rs`, and `tests.rs` (the module's tests, which reach its private items).
- `create.rs`: `CreateNew` and the constructor (the mode's meander defaults of the board design settings: the project's `board.design_settings.tuning_pattern_settings` entry as `read_settings` reads it, from `MEANDER_SETTINGS()`; without the entry, a spacing of 0.6 mm, 1 mm for a pair), `initBaseLine`, `initBaseLines` (the coupled line in both pair modes, on `DpCoupledNet`), the `m_updateSideFromEnd` branch of `EditStart`, and `place`, the clicks of `DRAWING_TOOL::PlaceTuningPattern`.
- `mod.rs`: `EditStart` makes the base lines when they are not valid, then runs the side branch. `Update` makes them when they are not valid, else resets the lines to them, and returns false without a base line (`wxCHECK`). `regenerate` no longer refuses a pattern without valid base lines.
- `core/pcb_generators.rs`: the command `board.place_tuning_pattern` (`track`, `at`, `to`, `mode`; kicad_actions `TuneSingleTrack`, `TuneDiffPair`, `TuneDiffPairSkew`). A member track of a generator is refused with KiCad's message. The rebuild, the move, the point editor, the delete and the placement share `stage_changes` and `tuning_entry`.
- Test: `placing_a_tuning_pattern_where_one_was_deleted_rebuilds_it` (issue17971). A track inside the pattern is refused. After the delete, a diff-pair pattern from the old origin to a cursor 0.5 mm right of the old end must give the old ends, base lines, side (left), width, gap and length (28,929,494 nm), and the same tracks as a rebuild of the old pattern. Its status is tuned where the rebuild's is too short: a new pattern's target band runs from 0 to unconstrained (`SetTargetLength( LENGTH_UNCONSTRAINED )`), and the KiCad 8 file's from 999,999.9 to 1,000,000.1 mm. Undo restores the board.
- Tests `a_placed_single_track_pattern_regenerates_to_the_same_tracks` (`tuning_generators_load_save`, mode `single`) and `a_placed_skew_pattern_regenerates_to_the_same_tracks` (`drc_skew` pattern `4f688789`, mode `diff_pair_skew`, among two other patterns). After the delete, a pattern placed from the old origin to a cursor 0.5 mm beside the old end, on the side of the old pattern, is tuned, keeps the old ends, base line and side, takes the default spacing of 0.6 mm (the test boards come without their project), and has more than one member; the skew pattern names `/net3_P`. A rebuild of only the new pattern gives the same pattern and the same tracks. The settings of the corpus patterns are not the defaults (amplitude 1.26 or 2 mm, spacing 0.52 mm, corner radius 100 %), so these tests cannot compare the tracks with the file's.

Decisions:

- `CreateNew` sets a target from the start item's length or skew rule. `applyCommonSettings` then replaces all the settings with the tool's `meanderSettings`, the design settings' defaults, and restores a target only when the default's is null, which `MEANDER_SETTINGS()` never leaves it. So the port takes the defaults and does not query the rule in `CreateNew`; `EditStart` queries it.
- The command runs two motion events at `to` before the second click. Each sets the end there with `UpdateSideFromEnd` and runs `EditStart` and `Update` with no commit, as `updateTuningPattern` does. The first makes the base lines; its end snaps to the track before the side test, so the side test gives right. The second sets the side from `to` against the base line that the first made, as the last motion events of a real cursor do. The second click runs `EditStart`, `Update` and `EditFinish`. Each `EditStart` runs `SyncWorld`.
- Not ported: the spacing and amplitude keys and the settings dialog during the placement (they change the tool's settings, app state), and the hover preview (`updateHoverStatus`, which changes no board item).
- From reading the code, not tested: in a pair mode on a net without a coupled net, `initBaseLines` fails, the placer does not start, and the pattern joins the board with no tracks. The port does the same.

## Gate numbers

`cargo run --release -j 4 -p xtask -- generators-compare` on head `946abec9` (slices 1 to 3; slices 4 to 6 change no rebuild of these boards: no corpus pattern lacks a base line), 13 boards, 2,082.9 s: boards equal 4, different 9, failed 0, strictly equal tracks 0; patterns 379, equal 38. Per board (the version of KiCad that wrote it; patterns equal of all; tracks before and after; joined missing and extra):

| Board | Written by | Patterns equal | Tracks | Joined missing, extra | Time |
| --- | --- | --- | --- | --- | --- |
| CM5_MINIMA_3 | 9.99 | 10 of 15 | 2,528 to 2,514 | 38, 22 | 1.1 s |
| jetson-agx-thor-baseboard | 9.0 | 17 of 167 | 25,386 to 26,048 | 3,517, 3,552 | 1,118.6 s |
| One-Air-Max | 9.0 | 1 of 2 | 2,064 to 2,040 | 25, 1 | 0.4 s |
| demos vme-wren | 9.0 | 1 of 89 | 31,024 to 28,761 | 3,109, 1,037 | 798.1 s |
| diff_pair_uncoupled_tuning_drc | 10.0.2 | 1 of 1 | 56 to 70 | 0, 0 | 0.0 s |
| drc_skew | 10.0 | 2 of 3 | 140 to 140 | 5, 5 | 0.0 s |
| issue17971 | 8.0 | 1 of 1 | 74 to 80 | 0, 0 | 0.0 s |
| issue18045 | 8.0 | 1 of 3 | 171 to 139 | 94, 59 | 0.1 s |
| issue22536 | 9.0 | 0 of 4 | 559 to 559 | 307, 307 | 0.2 s |
| issue23550 | 9.0 | 1 of 3 | 104 to 100 | 14, 9 | 0.0 s |
| tuning_generators_load_save | 7.99 | 1 of 1 | 49 to 51 | 0, 0 | 0.0 s |
| tuning_generators_load_save_v20231212 | 7.99 | 1 of 1 | 49 to 51 | 0, 0 | 0.0 s |
| qa vme-wren | 8.99 | 1 of 89 | 31,024 to 28,854 | 3,106, 1,124 | 163.2 s |

Rerun on 2026-11-19 (03:19 to 03:55) with the release binary of `e19a45ac`, which has the same rebuild code and adds the file measure (below): the same counts of boards, patterns and fields, 2,133.2 s (jetson 1,093.6 s). File values measured by the tuning path: reproduced 81, not reproduced 280, and 268 of these 280 patterns differ after the rebuild. 18 patterns are not counted, for want of a stored or a measured value (the measure skips a pattern whose `last_netname` is no net of the board, a time-domain pattern, and one without a member track, or a coupled track, to start from). So 268 of the 341 differing patterns hold a stored value that KiCad 10's path does not give on the file's own tracks; the other 73 have a reproduced value or none. That binary prints no count for each board; the head's (`398b3cd5`) does.

Fields that differ, in patterns: members 331, last_status 146, initial_side 23, last_netname 15, target_delay 5, target_length 4, origin 2, base_line 1, end 1, last_tuning_length 1.

The time is the cost of a new `ToolBase` (a copy of the board and its rules, and a world sync) for each pattern: 6.7 s a pattern on jetson.

One-Air-Max, pattern `d5087ea6` (/USB_D-): the rebuild tunes to 39.223383 mm, too long, so it leaves a straight line; the file has 25 meander members and 38.2213 mm, tuned. The file's length is KiCad 9's path, from the pad of C72 to the via fork: 38.221 mm of tracks with the meanders. KiCad 10's `walkTuningPath` continues through in-line pads and via forks (KiCad's QA test `test_pns_tuning_path_through_pad.cpp`: the old code "stopped at TP2"), so its path runs from the pad of R62 through C72 and the via to the pad of B7. A temporary test (2026-11-19, commits `e1a9d57d` and `4b72dcf2`, then removed) printed Kelvin's path on the file's tracks: 3 lines and the via, 43.412721 mm routed. The terms, each from KiCad 10's code:

| Term | Length (mm) |
| --- | --- |
| Tracks of the 3 lines in the file: R62 to C72 1.804924, C72 to the via 38.220968, the via to B7 2.319533 | 42.345425 |
| Clipping in `AssembleTuningPath` (`pns_topology.cpp`): the end pad R62 (`processPad`) | -0.004250 |
| Clipping in the intermediate pad C72 (`processPad` of each pad at a line end) | -0.023589 |
| Clipping in the via on B.Cu ("Clip in-VIA portions"); the clippings in B7 and in the via on F.Cu fall on straight segments and remove nothing | -0.085216 |
| Via height F.Cu to B.Cu (`BOARD_STACKUP::GetLayerDistance`, `use_height_for_length_calcs` true) | 1.180000 |
| Sum | 43.412370 |

Kelvin's 43.412721 mm is 0.35 µm more. The difference is in the 12 quarter arcs: KiCad's `CalcArcCenter` (`trigo.cpp`) moves an arc's centre to the 100 nm grid when the grid point lies within the rounding uncertainty of the three points, and Kelvin's port does the same. The arcs then measure 377,011.7 to 377,038.7 nm against 376,992 nm for the exact circle through the file's points (the temporary test printed each arc, commit `e43615a5`); the 12 arcs together give 357 nm. The rebuild replaces the 4.189338 mm of the file's meanders by the straight base line: 43.412721 - 4.189338 = 39.223383 mm. So the rebuild follows KiCad 10's path and clipping, and the difference to the file is KiCad 9's shorter path. KiCad 10 itself cannot confirm the number: no `kicad-cli` command regenerates a pattern.

The gate also measures each pattern's stored value on the file's own tracks (`file_tunings` in `xtask/src/generators.rs`, since `f13a8d01`): the tuning path from a member track of the pattern's net, and its routed length with the pad-to-die lengths; in a pair the longer of the two nets (from a member track of each), for a skew the base net's length less the coupled net's (from the track under the first point of `base_line_coupled`). It compares that with the stored value: `last_tuning_length` in a KiCad 10 file, else the `last_tuning` text, within half a step of the text's last digit. A pattern whose stored value this does not reproduce was measured by other rules, so its rebuild cannot be expected to equal the file. Limits of the measure:

- A path's length depends on the direction in which `AssembleLine` walks it: an arc taken backwards is `SHAPE_ARC::Reversed()`, whose `CalcArcCenter` sees the points in the other order and can snap the centre differently. On issue18045 the /TEST1_N path (26 arcs) measures 49.136453 mm from track `d0898958` and 49.135797 mm from the members of `d12c57e5`, which assemble the same line the other way. KiCad's own measure has the same dependence.
- In a pair the placer's length is `dp_len` less the longer tuned base plus the longer meandered line, which equals the longer whole path only when the same net is the longer one in all three.

On the two KiCad 10 boards, 3 of 4 stored values are reproduced (`4a627028` 42,717,282 against 42,717,283 nm; `4f688789` 11 nm; `608c0bc4` 16 nm). `8dbb7323` is not: on the file's tracks Kelvin measures /net2_P 20.946026 mm and /net2_N 20.946179 mm from every start track tried, a skew of -153 nm, where the file stores 13 nm and the rebuild gives -18 nm. The cause of these 166 nm is open; the file is from KiCad 10.0, not 10.0.8.

CM5 (a 9.99 file, 15 patterns, 10 equal after the rebuild), classified with the measure on 2026-11-19:

- 7 stored values are reproduced: the skew patterns `0f1dcf32`, `238a40ad`, `44e26117`, `49a0d7e1`, `58a3893b`, `a1d35e5f` and `ee5ffd28` (stored 0 or -0.0001 mm, measured -67 to +22 nm). Five of them rebuild equal. `0f1dcf32` (/CM5/HDMI_PI.D0_N) and `ee5ffd28` (/CM5/PCIE_PI.RX_P) rebuild with the same member count and status, but two meander tracks lie 17 nm (each axis) and 8 nm from the file's: a skew of -19 and +7 nm against the measured 5 and 22 nm. The cause of these shifts is open; they are within the noise of the arc measure.
- 5 stored values are not reproduced, and the rebuild still equals the file: the pair patterns `069f5e80`, `67bcc959` and `e97ef10d` (ETH TRD0 to TRD2; Kelvin measures 1.553 to 1.572 mm more than stored) and `cc29ec5c` and `fd7bb262` (PCIe RX and TX; 30 µm more). Their target is the default 1,000,000 mm, so the placer fills the base line with meanders whatever the path length, and the path does not change the result. These differences are not itemized.
- 3 stored values are not reproduced, and the rebuild differs: `87627b8b` (above), `a984da9c` and `f61e4418`. The last two are skews of the ETH pairs TRD1 and TRD3 on B.Cu (stored -0.0001 and 0 mm, measured -0.170808 and -0.170757 mm). Each net runs from J1 on F.Cu over a 0.45 mm via to Module301 on B.Cu, and on B.Cu it passes through two pads of U401 or U402 (a TPD4E02B04 ESD array in a flow-through USON-10; the tracks have nodes at the pad centres). KiCad 10's `walkTuningPath` continues through these in-line pads, so its path is the whole net. Kelvin's skew of TRD1, term by term from the file's coordinates: the tracks of P are 0.132581 mm shorter than those of N, and 0.132548 mm of this lies between the via and pad 7 of U401; on B.Cu, P leaves the via with a 0.163 mm stub and then 45°, so 0.241031 mm of P lies inside the via against 0.225 mm of N (-0.016031 mm); P leaves pad 7 on a bend, which `OptimiseTraceInPad` replaces with a straight line from the pad centre to the edge (about -0.0222 mm; the edge is a corner of the roundrect; N leaves straight). The sum is about -0.17081 mm, Kelvin's measure. Beyond pad 7 the tracks of P and N differ by 33 nm. Whether KiCad 9 measured only that part or the file holds a value from before an edit cannot be told: the reference holds only KiCad 10.0.8. The rebuild gives a skew of -8 nm for TRD1 (tuned; its meanders lie 85 µm from the file's) and -127,834 nm for TRD3 (below the target's -0.1 mm, so too short).

jetson (a 9.0 file), surveyed from the file on 2026-11-19 before its classification: 167 patterns, 125 skew, 35 pair and 7 single. 14 patterns (9 skew, 5 pair, all on `/CSI/...` nets) name a `last_netname` that is no net of the board: the nets were renamed after the tuning, as on issue23550, and the file measure cannot find their net. 22 patterns (20 skew, 2 pair) are on pairs that pass through two pads of a flow-through USON-10 ESD array (U17, U19, U24 to U27, U36 to U38, U41, U57; the tracks have nodes at the pad centres), the kind that makes CM5's ETH skews differ. On CM5 the HDMI pairs pass through such arrays too (D401, D402), and their stored skews are reproduced, so such a pad alone does not make a difference.

jetson classified on 2026-11-19 with the head's binary (`generators-compare jetson`, after the merge of `dev-next` `72dbd027`; 167 patterns, 17 equal, 1,186.6 s; file values reproduced 67, not reproduced 86, 82 of these differ after the rebuild):

- 17 equal: 13 with a reproduced stored value, 4 without.
- 82 differ and their stored value is not reproduced: tuned under other rules, as on CM5.
- 14 differ and have no measured value: the renamed nets above. The rebuild takes the net of the tracks under the base line, so `last_netname` differs.
- 54 differ although their stored value is reproduced. In 45 of them the member tracks in the file are not of the pattern's `last_track_width` (for example `3d4fbc14`: members 0.19 mm, `last_track_width` 0.22 mm). KiCad 10's `PCB_TUNING_PATTERN::resetToBaseline`, which `Update` calls first, gives the part between origin and end `m_trackWidth`, which `last_track_width` loads (`addPart( mid, m_trackWidth > 0 ? m_trackWidth : m_assembledLineWidth )`, `pcb_tuning_pattern.cpp:1173`), and the rebuild does the same: `3d4fbc14`'s four meander arcs come back at the same points with width 0.22 mm, and `e8127665`'s at 0.2 mm where the file has 0.17 mm. The file's widths were changed after the tuning, which a rebuild in KiCad 10 undoes. All 17 equal patterns have members of their `last_track_width`. The other 9: `ae59f54b` and `b2747c2d` (and `6dcb9706` on the same net as `b2747c2d`) have meander arcs 6 to 9 nm from the file's, below the 100 nm resolution of the stored text, so the file cannot tell which is KiCad's; the rest have no track difference of their own (`4e83df11`: members only) or share their net with other patterns whose changes the gate lists under the same net. Not itemized further.

vme-wren, both boards, classified on 2026-11-19 (`generators-compare vme-wren`, release binary of `778bb873`; demos 976.3 s, qa 169.7 s). Each board: 89 patterns, 1 equal, stored values reproduced 0 of 89 (demos: 83 single, 6 pair). 17 patterns are on nets that pass an in-line pad. The other 72 are not explained by such pads. A temporary trace (commits `abe26061` and `c20a24f1`) printed KiCad 10's tuning path on the file's tracks for 8 sampled single patterns of the demos board. The DDR4 nets run pad, short F.Cu stub, via, the tuned line on an inner layer or B.Cu, via, and on to the next pad:

- In 5 of the 8 (`5fc17ad6`, `6ed9161b`, `d736afe4`, `6afbe6ee`, `9f4f1919`), the stored value equals the length of the tuned line alone, between its two vias, to within 20 nm: for example `5fc17ad6` stores 41.0000 mm, and its B.Cu line is 40,999,989 nm. KiCad 10's path continues through the vias to the pads at both ends: 64,573,732 nm for `5fc17ad6`, of which 19.8 mm are the other lines and 3.75 mm the via heights. So the stored values measure the line between two vias, and KiCad 10 measures from pad to pad.
- In 3 of the 8 (`784b4992`, `0f339bd4`, `dc2a6a24`), neither the line nor the whole path gives the stored value: for example `784b4992` stores 43.0000 mm, its line is 40.379563 mm, and the path is 45.702681 mm. The file changed after these were tuned.
- The rebuild follows KiCad 10's path (the walk that CM5 and `test_pns_tuning_path_through_pad.cpp` confirm). The 41 mm targets are then too short for the pad-to-pad length, so most patterns become `too_long` and lose their meanders (for example `5fc17ad6`: members 32 to 1).

The files are from KiCad 9 (demos 9.0, qa 8.99). Whether KiCad 9's tuner stopped its path at a via, or the nets were routed further after tuning, cannot be told from the file, and the reference holds only KiCad 10.0.8's code. In both cases a KiCad 10 rebuild of these files measures the longer path, as Kelvin's does. No case points to a port defect; the boards stay a known difference of the gate.

A stronger oracle (orchestrator note 1 of 2026-11-19 05:20: rebuild or add patterns with KiCad and compare with Kelvin's rebuild) does not exist on this machine within the lane rules. Checked on 2026-11-19:

- `kicad-cli` 10.0.8 has no command that rebuilds a generator (`kicad/cli/`: export, drc, render, upgrade, import, jobset). `pcb upgrade` loads and saves; the parser does not call `PCB_GENERATOR::Update`.
- The `pcbnew` Python module (`D:/KiCad/bin/Lib/site-packages/pcbnew.py`) does not wrap `PCB_GENERATOR` or `PCB_TUNING_PATTERN`. It has only the type code `PCB_GENERATOR_T` and the `GENERATORS` deque of `BOARD::Generators()`, whose items are opaque pointers. No `Update`, `EditStart` or `RegenerateAllOfType` is reachable, and the tuning placer needs `GENERATOR_TOOL` and a `ROUTER` with a tool manager.
- The IPC API server starts only in the GUI programs (`common/single_top.cpp`, `kicad/kicad.cpp`), and its board messages have no generator. A GUI run opens a window, which the rules do not allow.
- KiCad's QA tests that rebuild or tune (`qa/tests/pcbnew`: `test_tuning_pattern_layer.cpp`, `test_pns_tuning_path_through_pad.cpp`, `test_pns_diff_pair_tuning_width.cpp`) are ported already (Remains 4).

Therefore no case of jetson's 82 (stored value not reproduced) or 54 (stored value reproduced, rebuild differs) is proven by an independent rebuild. The 45 width cases rest on the reading of `resetToBaseline` above. The proof that closes them is one GUI session: open a private copy of jetson in KiCad 10.0.8 pcbnew, run "Regenerate All Tuning Patterns", save, and compare the saved board with Kelvin's rebuild of the same copy. That needs a window, so it is the user's decision. Requested from the orchestrator.

Second oracle, built 2026-11-20 (`xtask generators-pcbnew [part of the path]`, code in `xtask/src/generators.rs` and `generators_pcbnew.py`): the command copies each corpus board twice, rebuilds the patterns of one copy with `board.regenerate_generators` and saves it, then loads both copies with KiCad's own `pcbnew` Python module and sums `GetLength` of the tracks and arcs per net (tolerance 10 nm). The module cannot rebuild a pattern, so this oracle does not prove a rebuild. It proves that the lengths of Kelvin's saved board are what KiCad measures on it, and it lists every net that the rebuild changes (`original -> rebuilt`). Full run: 13 boards, 4 equal, 9 different, 0 failed; pattern nets 262, 71 equal; other nets 3,451, 3,416 equal; 3,108 s. The command exits 1 when a board differs, as `generators-compare` does. Boards that differ, with the number of nets that differ: CM5 5 pattern nets (`/USB_C.D_N` is the walk through the pad of J101), jetson 56 pattern and 27 other, One-Air-Max 1 pattern, vme-wren (in `demos` and in `qa/data`) 62 pattern and 3 other each, drc_skew 1 pattern, issue18045 1 pattern and 1 other, issue22536 3 pattern, issue23550 1 other (empty net name). These are the boards classified above. The 35 other nets that differ are on boards that have pattern nets that differ; their cause was not examined (a diff pair partner, or a neighbour that the rebuild moves). The next step for all of them is the GUI session of Remains 1.

Other differences examined with the details of the built binary (`KELVIN_REF=D:/kelvin/ref C:/kelvin-build/target-board/release/xtask.exe generators-compare <part of the path>`):

- issue23550 `431db857` (skew): `last_netname` is `/V_N` in the file, but every track under its base line is on `/Va_N`; the net was renamed after the tuning, and the rebuild names `/Va_N`. A stale file value, not a port difference. The rebuilt skew is -16 nm.
- issue23550 `8cde7d14`: the file's origin (123.634999, 62.256865) and end lie about 250 mm from its base lines (345.634999, 185.150615 to 183.95). The rebuild moves the ends and leaves a straight line (members 6 to 1). The file itself is not consistent.
- issue22536, all 4 patterns: the rebuild tunes to 76.2 mm, as the file. The target range differs: the rule gives 2,997 to 3,003 mil, and KiCad 10's `SetTargetLength( MINOPTMAX )` keeps that range, where the KiCad 9 file holds 76.1746 to 76.2254 mm. The delay target differs because KiCad 10's `EditStart` resets it. Three patterns have other meanders with the same member count.
- issue18045 `a715d456` (skew on /TEST1_N, KiCad 8 file): the rebuild measures a skew of +1.012134 mm, above the maximum of the board's rule (`test_proj.kicad_dru`: skew -1 to 1 mm), so the status is too long and the line stays straight; the file holds 0 mm with 23 members. A temporary test (2026-11-19, commit `f2fdf827`, then removed) printed Kelvin's paths on the file's tracks: each net is one line from pad to pad across its 0.3 mm and 0.2 mm parts, /TEST1_N 49.136453 mm and /TEST1_P 45.000007 mm. KiCad 10's `AssembleLine` follows a width change (`aAllowSegmentSizeMismatch` is true by default). The file's skew of 0 mm cannot hold for whole paths: on the file's tracks the whole paths differ by 4.136446 mm. So KiCad 8 measured a part of a path. The board is the fixture of KiCad's issue 18045, where the tuner and DRC gave different lengths at a width change (KiCad 10's QA test `drc/test_drc_tuner_agreement.cpp`). The rebuild of `d12c57e5` gives 44.999981 mm, tuned, with 85 members against 95. The difference is KiCad's fix of issue 18045, not a port difference; KiCad 8's code was not read (the reference holds only 10.0.8).
- CM5 `87627b8b` (skew on /USB_C.D_N, a 9.99 file): the file holds -1.1484 mm, too short; the rebuild measures +5.583713 mm, too long, and leaves the line straight. Kelvin's /USB_C.D_N path on the file's tracks runs from the pad of D101 over two vias to the module pad: 26.317713 mm; /USB_C.D_P 18.943136 mm. The path holds the stub to pad B7 of J101 and then the B.Cu track from the via at (85.8, 52.4): KiCad 10's `walkTuningPath` continues through an in-line pad with the tracks that `NODE::HitTest` finds at the pad's centre, and `HitTest` ignores the layer (`HIT_VISITOR` tests `Shape( -1 )`). The B.Cu track at x 86.452 passes 0.048 mm from the centre of B7 (86.5, 49.85), within its half width of 0.07 mm, so the walk crosses from F.Cu to B.Cu there. The longest of the walks is this one. Kelvin's port does what KiCad 10's code does; the 9.99 file was measured before this walk existed.

## GUI oracle (2026-11-24, lane checks)

The independent rebuild oracle of Remains 1 exists. `docs/progress/tuning-gui/record_tune.sh` starts KiCad 10.0.8 pcbnew in the container `kelvin-pns-recorder:1` (Xvfb and xdotool, `--network none`, 4 GB), opens a private copy of a corpus board, runs Edit > Update All Tuning Patterns and saves with Ctrl+S. The saved boards are in `D:/kelvin/oracle/generators-gui/<name>.kicad_pcb`. `cargo xtask generators-gui [name]` rebuilds the original with `board.regenerate_generators` and compares per generator (every pattern field and the members) and per track (joined collinear segments, nets by name, because KiCad renumbers the net codes when it saves).

Result (KiCad 10.0.8 against Kelvin):

- Equal on every generator and track: tuning_generators_load_save, diff_pair_uncoupled_tuning_drc, issue17971, issue18045, issue22536, issue23550, One-Air-Max, CM5 (15 of 15 generators, 2,514 tracks).
- vme-wren (`qa/data`): 83 of 89 generators equal, all 28,854 tracks equal; the other 6 patterns differ only in `last_tuning_length`, by 1 nm (Kelvin is 1 nm longer). vme-wren (`demos`): 85 of 89 equal, all 28,761 tracks equal; 4 patterns differ by 1 nm in `last_tuning_length`.
- drc_skew: 3 of 3 generators and 140 of 140 tracks equal since 2026-11-25. Before, `8dbb7323` differed (KiCad skew +13 nm, Kelvin -18 nm, one corner 86 nm off). Cause: `TOPOLOGY::findLinesFromVia` walks the colliding items in the order of their heap addresses (`std::set<OBSTACLE>` ordered by pointer); Kelvin walked them in item order. The order picks which item seeds the assembled line, so it fixes the orientation of the line that holds an arc. The orientation changes the arc re-polygonization in `clipLineToVia` (`SHAPE_LINE_CHAIN::Slice` re-appends a whole arc with width 0), and that moves the start point of the measured chain by 166 nm. Kelvin now visits the arcs first, then the segments, each in item order (`docs/deviations.md`); the unfixed order (`rev`, `arc_first` and the item order were tried) gives 3 of 3 only for `arc_first` and `rev`. Rerun of `generators-gui` after the fix: drc_skew 3 of 3, the eight small boards unchanged, vme-wren `qa/data` 83 of 89 and `demos` 85 of 89 as before.
- jetson: 166 of 167 generators equal and all 26,048 tracks equal; `6bdc89b0` (diff pair, file without `target_delay`, time domain off) differs in `target_delay` alone: KiCad's saved file holds 130, 130.1 and 130.2 (min, opt, max); the cause was not examined (it needs another 2 hour run of the gate; the field is unused while the time domain is off).

The earlier classification of the corpus files (the sections above) stands for the files that KiCad 9 wrote; the oracle rebuilds the same originals and agrees with Kelvin on them, so those differences came from the file, not from the port.

The 1 nm: for the patterns that differ, the tracks, the arcs and the arc lengths are equal (KiCad's `PCB_ARC::GetLength` on the saved arcs equals Kelvin's `SHAPE_ARC::length` to 1e-9 nm for the 20 arcs of `0def8942`); the line of Kelvin's `tuned` chain has two more vertices than the saved tracks (the meander shapes start at `LineProject` of the end of the previous shape, which lies 3.6 nm off the arc end; `Simplify` removes the vertex only after the length is taken), and the rounded lengths of such a pair differ by 1 nm from the merged segment for one of the two pairs of `0def8942`. KiCad stores a length 1 nm shorter in the same 6 patterns. Which step of KiCad's chain differs was not found; `SHAPE_LINE_CHAIN::Append`, `IsArcSegment`, `Length`, `SEG::Length`, `LineProject`, `rescale`, `CalcArcCenter`, `ConstructFromStartEndAngle` and `MEANDERED_LINE::MeanderSegment` equal the Rust code line by line. The 86 nm of drc_skew may have the same cause: the length that KiCad measures for the geometry of the oracle (skew 13 nm) is 166 nm longer than Kelvin's measure of that geometry (-153 nm); no mix of arc orientations gives 166 nm (the per-arc effects are 6.3, 125.7, 66.0 and 66.0 nm).

## Remains

1. The GUI oracle (section above) closed the three rebuild rows. Open in polish: the 1 nm of `last_tuning_length` on 10 vme-wren patterns (`docs/polish-list.md`).
2. drc_skew `8dbb7323`: closed 2026-11-25 (see the drc_skew line of the section above).
3. The time-domain tuning (`CanCalculateLengthForDelay`, the delay targets), when a file or test shows it.
4. KiCad's QA tests of tuning in `qa/tests/pcbnew`: `test_tuning_pattern_layer.cpp` is ported (both cases, slice 2); `test_pns_tuning_path_through_pad.cpp` and `test_pns_diff_pair_tuning_width.cpp` are ported in `router/tests/kicad_tuning.rs` (router-board). `test_generator_load_save.cpp` checks the uuid, lock, name and member count of the two `tuning_generators_load_save` boards after a load; the `pcb-roundtrip` gate covers the load and save of both (`pcb-io.md`). `test_meander_corner_radius.cpp` checks the defaults of `MEANDER_SETTINGS()`, which the placement test reads, and arithmetic of its own; no port is planned.
5. The interactive tools in the app (the tuning tools, the point editor, the move tool), lane `shell`.
