# Requests of the Python package `pcbnew` to the API server

Written by lane `plugins`. Each entry names a call that the package needs and the server lacks. The Rust side of `ipc-api` belongs to lane `plugins` since 2026-11-22 00:20, so the same lane serves its own requests; the file stays as the record of each gap, its KiCad source, and its state.

Format of an entry: the method of `pcbnew` that needs it, the message, the KiCad source, the state.

## 1. Minimum thickness of a rule area

- Method: `ZONE.GetMinThickness()` on a rule area (a zone that has `IsRuleArea()`).
- KiCad answer: the value that the board file stores (`min_thickness`, 250000 nm on the zone `0a858c77-32b0-4d50-8c04-837c71ed3009` of `One-Air-Max.kicad_pcb`). The parser reads it in `pcb_io_kicad_sexpr_parser.cpp` (token `T_min_thickness`) for every zone type.
- Kelvin answer: 0. The `Zone` message of the API carries `min_thickness` only inside `CopperZoneSettings` (`api/proto/board/board_types.proto`, `ZoneSettings`; `ZONE::Serialize` in `pcbnew/zone.cpp` writes it only for copper zones). A rule area has no copper settings, so the package has no value to read.
- Request: a Kelvin extension message `GetZoneMinThickness { zone: KIID }` with the answer `Distance`, or a Kelvin extension field on `Zone`. The handler reads `Zone.min_thickness` of the engine board.
- State: open. The gate line stays `different` until the server answers.

## 2. Arc centre after a footprint move

- Method: `FOOTPRINT.SetPosition()` and `FOOTPRINT.Move()` on a footprint that has arcs, then `GetBoundingBox()`.
- KiCad behaviour: `PCB_SHAPE::Move` moves the start, the end and the stored centre of an arc by the same vector; the centre stays exact. `GetBoundingBox` of the arc reads that centre.
- Cause, read in KiCad: `EDA_SHAPE::move` (`common/eda_shape.cpp`, case `SHAPE_T::ARC`) adds the vector to the stored centre `m_arcCenter` without rounding steps; the API route rebuilds the centre from the three points on every `UpdateItems`, with `CalcArcCenter` (`libs/kimath/src/trigo.cpp`), which snaps the centre to a multiple of 100 nm or 10 nm when the computed error allows it (`rounded100CenterX` and the lines after it). The snap is not invariant under a translation, so a footprint moved by an integer vector gets a centre that differs from the old centre plus the vector. A client of real KiCad that edits the same footprint through the IPC API sees the same difference; only the SWIG route, which holds the live object, keeps the centre exact.
- Kelvin behaviour: the `BoardGraphicShape` arc of the API message has the start, the middle and the end point (`ArcShape` in `api/proto/common/types/base_types.proto`), not the centre. The server derives the centre again from the three points with `CalcArcCenter` and rounds it to a whole nanometre, so after a move by an odd vector the box differs by 13 nm in the call below (board `StickHub`, call `edit.fp.after_move.GetBoundingBox`: oracle `151323654 85273654 2138478 2138479`, Kelvin `151323667 85273654 2138466 2138479`).
- Request (the orchestrator's answer of 2026-11-22 11:41): a Kelvin extension message that moves on the server, so the engine does what `FOOTPRINT::Move` does (`m_arcCenter += aMoveVector`) and the centre is not rebuilt.
- State: done 2026-11-22. Message `KelvinMoveItems` (`api/proto/board/board_commands.proto`, handler `crates/api/src/pcb/move_items.rs`, command `item.move`); the package's `FOOTPRINT.SetPosition` and `Move` call it (`Session.move_items`, `_kelvin.py` builds the message class at run time because kipy lacks it) and fall back to the local move when the server does not know the message. Gate: `edit.fp.after_move.GetBoundingBox` on StickHub is `151323654 85273654 2138478 2138479` on both sides; `pcbnew-compare` on four boards: 9162 calls, 9162 equal, 0 different, 0 missing. Gate step `KelvinMoveItems (track)` in `xtask/src/api/board_edit_script.rs`. The turn follows the same way: message `KelvinRotateItems` (rotate about a centre, as `FOOTPRINT::Rotate`, or set the orientation, as `FOOTPRINT::SetOrientation`), used by `FOOTPRINT.Rotate` and `SetOrientationDegrees`; `FOOTPRINT.Flip` and `SetLayerAndFlip` use the standard `FlipItems` and then `KelvinMoveItems` to the final position. `calls.py` has the calls `edit.fp.Rotate`, `edit.fp.Flip.top_bottom` and `edit.fp.Flip.left_right` with their results (position, orientation, layer, pads, box); `pcbnew-compare` on `interf_u`, `pic_programmer` and `StickHub`: 6584 calls, 6584 equal. The three handlers stage the changed item as a typed replacement (`item.replace_typed`, or the staged footprint) and no longer record a command by id, because a board whose footprint ids are also symbol ids (`interf_u`) made `board_item.flip` fail with `more than one item has id`; `FlipItems` does the same now. Other items whose `Move` shifts stored geometry (a top-level arc shape) still use the local move.

## 3. Stored arc centre of an arc that the package reads

- Method: any read of an arc (`PCB_SHAPE.GetCenter`, `GetBoundingBox`, IBOM's `pcbdata`).
- KiCad answer: the centre that the file stores. Kelvin answer: the centre that `CalcArcCenter` computes from start, middle and end (`ArcShape` has no centre); it differs by up to 1 nm (about 15 values in the IBOM run on `pic_programmer`).
- Request: a Kelvin extension query `KelvinGetArcCenters { items }` with the answer `Vector2` per item, or an extension field on the arc message.
- State: open.
