# ipc-api progress

Stream `ipc-api`, branch `t3/implement-ipc-api`, build directory `C:/kelvin-build/target-ipc-api`. Private kicad-cli copies are under `D:/kelvin/oracle/ipc-api`.

## State

- Slice 1 (transport, envelope, GetVersion, Ping, document list, GetItems): done. Gate numbers are below.
- Slice 2 (board handlers, with create, update and delete inside a commit): BeginCommit, EndCommit, CreateItems, UpdateItems and DeleteItems are done. The other board handlers are open; see "Remaining".
- Slice 3 (schematic and common handlers): open.

## How to resume

1. Build: `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe CARGO_TARGET_DIR=C:/kelvin-build/target-ipc-api cargo build -j 4 -p xtask`.
2. Copy `C:/kelvin-build/target-ipc-api/debug/xtask.exe` to `D:/kelvin/tmp/ipc-api-xtask.exe`. Run the copy, not `cargo xtask`: `cargo run` rebuilds from the working tree, so an edit during a run breaks the run.
3. Gate: `KELVIN_REF=D:/kelvin/ref KELVIN_ORACLE=D:/kelvin/oracle TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe D:/kelvin/tmp/ipc-api-xtask.exe api-compare [filter]`.
4. The upgraded corpus copies under `D:/kelvin/oracle/ipc-api` are cached with `.done` markers. Most of them were copied from `D:/kelvin/oracle/upgrade/pcb-io`, the pcb-io stream's output of the same `kicad-cli pcb upgrade --force` call; a missing one is upgraded on the next run.

## The gate: `cargo xtask api-compare [filter]`

The corpus is every `.kicad_pcb` under `demos` and `qa/data` up to 4 MB. A file that KiCad 10 wrote is copied; any other file is the output of `kicad-cli pcb upgrade` on a private copy. Per board:

1. The serializer round trip of `qa/tests/api/test_api_proto.cpp` (BoardTypes, Padstacks): each track, arc, via, footprint, zone and drawing is packed, unpacked into a new item, and packed again. The two messages must be equal byte for byte, and the new item must equal the model item.
2. A request script through the NNG socket to a server on the board: GetVersion, Ping, GetOpenDocuments, GetItems for each type and for all types at once, GetItemsById for every footprint, pad, track and field, and the envelope errors (unparseable request, token mismatch, no inner message, unknown type, another document, no types). The expected responses come from an independent load of the board.
3. The commit script: EndCommit without a commit, BeginCommit twice, EndCommit of another id, an UpdateItems of every top-level item in one commit (the saved board must be byte-identical afterwards), a dropped commit that deleted every footprint (the saved board must not change), a DeleteItems and a CreateItems of every item that no group holds (the items must come back equal), and the per-item and request errors of CreateItems, UpdateItems and DeleteItems.

Gate numbers: see "Gate results".

## Gate results

(filled at each slice report)

## Public API (crate `kelvin-api`)

- `nng::{RequestServer, RequestClient, default_socket_path}`: NNG 1.x req0/rep0 over the ipc transport (Unix sockets; Windows named pipes). `RequestClient::recv_max_size` is `NNG_OPT_RECVMAXSZ` (1 MiB, 0 for no limit).
- `server::{ApiServer, ApiResult, run, status, unhandled, bad_request}`. `ApiServer::new(engine)`, `token()`, `board_uuid()`, `handle(&[u8]) -> Vec<u8>`, `pub engine`.
- `common::CommonHandler`, `pcb::PcbHandler`, `sch::SchHandler`, `editor::{Commits, PendingCommit, reject_if_multiple_editors}`.
- `pcb::{ItemRef, resolve_item, drawing_type}`.
- `board::*`: the pack and unpack functions of every board item, `BoardCtx`, `Nets`.
- `enums::*`, `utils::*` (`pack_any`, `unpack_any`, and the common type conversions).
- Engine additions: `Zone::new`, `Via::new`, `Dimension::get_value_text`, `polyline::is_arc_start` and `is_arc_segment` made public, `core::pcb_item::write_item_with_nets`.
- CLI: `kelvin api serve <file> [--socket <path>]` prints `KICAD_API_SOCKET=...` and `KICAD_API_TOKEN=...`, then serves until the process ends.

## Decisions

- Own NNG implementation instead of a C binding: the wire format of req0/rep0 over ipc is small, and a C build of NNG needs CMake.
- protox instead of protoc: no external program at build time. Maps are generated as `BTreeMap` so that messages encode in one order.
- A registered KiCad handler that is not ported answers `AS_UNIMPLEMENTED` "Kelvin does not answer {name} yet", so that a client can tell it from an unknown request.
- The version is reported as 10.0.8, the KiCad version that the port follows.
- The board uuid is random per server, as `BOARD::m_Uuid` is per session.
- Group members are packed in file order; KiCad's member set has no fixed order.
- A request that does not parse gets one answer. KiCad answers it and then runs the handlers on the empty request as well.
- A commit is staged as engine calls and applied by `Engine::apply` at push, with the commit message as the undo label and the client name as the agent. KiCad applies an update (Modify and CopyFrom) to the live item at once; here an update is visible after EndCommit. An add or a remove is staged in KiCad too.
- A footprint whose own items change (create in a footprint container, update or delete of a pad, field, footprint drawing, zone, point or group) is staged as a whole copy and written back with `item.replace` at push.
- A push that the engine refuses returns `AS_BAD_REQUEST` with the engine's error. KiCad's push does not fail.
- DeleteItems of a group or a generator uses `board_item.ungroup` (the members stay), as `BOARD_COMMIT` removes only the group. A deleted footprint field is hidden, as `BOARD_COMMIT::Push` hides it.

## Kept KiCad behaviour that looks like a bug

- `PackTextAttributes` does not set `visible`.
- `ZONE::Deserialize` does not read the lock.
- A footprint's groups are not serialized with it.
- `handleCreateUpdateItemsInternal` ignores `CreateItems.container`; only the header's container counts.
- EndCommit's message "the client {} does not has a commit in progress".
- A track created in a footprint container is answered ISC_OK and dropped, as `FOOTPRINT::Add` drops it.

## Model gaps (the model cannot hold what the message says)

- A pad's own lock; the padstack's "not post-machined" mode; back outer-layer mask and paste margins and the solder paste mode; an inherited zone connection; an invisible zone border; the design-block placement source; an unspecified teardrop type; a barcode's text thickness; a text box's stroke on unpack; the fills of polygons with holes; an override text that is not enabled.
- No decode or check of a reference image's data and no zstd check of embedded files.

## Remaining, with reasons

- Board handlers not ported yet (answer AS_UNIMPLEMENTED): RunAction, SaveDocument, SaveCopyOfDocument, RevertDocument, the selection requests, GetBoardStackup, Get/SetBoardEnabledLayers, the embedded-file requests, GetGraphicsDefaults, GetBoundingBox, GetPadShapeAsPolygon, CheckPadstackPresenceOnLayers, Get/SetTitleBlockInfo, ExpandTextVariables, Get/SetBoardOrigin, GetBoardLayerName, GetBoardLayerByName, InteractiveMoveItems, FlipItems, GetNets, GetConnectedItems, GetItemsByNet, GetItemsByNetClass, GetNetClassForNets, RefillZones, SaveDocumentToString, SaveSelectionToString, ParseAndCreateItemsFromString, the visible and active layer requests, the appearance settings, InjectDrcError, the variant requests, HitTest. Reason: slice 2 did the commit path first; these come next.
- Group create of board items through CreateItems answers ISC_INVALID_TYPE "Kelvin does not create a group of board items through the API yet": the engine's `item.add` keeps only members from the same text. An UpdateItems of a group keeps its old members (`item.replace` keeps them).
- A table cell in a table container is not created (no engine path).
- The schematic editor requests and the common requests GetNetClasses, SetNetClasses, GetTextExtents, GetTextAsShapes, ExpandTextVariables, GetPluginSettingsPath, Get/SetTextVariables (slice 3).
- kicad-python's read-only examples against `kelvin api serve`: not run yet.

## Parity rows

- docs/parity/12-programs.md "IPC API server" and every "IPC API command" row: in progress. Done with the gate: GetVersion, Ping, GetOpenDocuments, GetItems, GetItemsById, GetKiCadBinaryPath (no gate: it depends on the install), BeginCommit, EndCommit, CreateItems, UpdateItems, DeleteItems.
- `api.v1.schema.json` row: open (plugin manifests, with the plugin manager).
- 02-actions-pcb.md rows 151 and 213 (Open Plugin Directory, Scripting Console), 04-actions-common.md row 194 (Refresh Plugins), 14-unassigned.md rows 616-618: open. They need the plugin manager and a Python host, which this stream has not started.
