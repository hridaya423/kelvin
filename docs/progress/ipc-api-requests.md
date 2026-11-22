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
- Request: a Kelvin extension field `arc_center` on the arc message that `UpdateItems` and `GetItems` carry, kept exact by the engine (the engine arc stores the centre as the KiCad object does). The package sends the moved centre with the moved start and end.
- State: open. One call of the gate stays `different`.
