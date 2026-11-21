# ipc-api progress

Scope `ipc-api` of lane interchange (`docs/progress/lane-interchange.md`), branch `t3/interchange-lane-port`, build directory `C:/kelvin-build/target-interchange`. Private kicad-cli copies are under `D:/kelvin/oracle/ipc-api`.

## State

- Slice 1 (transport, envelope, GetVersion, Ping, document list, GetItems): done. Gate numbers are below.
- Slice 2 (board handlers, with create, update and delete inside a commit): BeginCommit, EndCommit, CreateItems, UpdateItems and DeleteItems are done. The board queries are done and gated (lane round 1): GetNets (with the net class filter), GetItemsByNet, GetItemsByNetClass, GetBoardEnabledLayers, GetBoardOrigin, GetBoardLayerName, GetBoardLayerByName, GetTitleBlockInfo, GetVariants, GetCurrentVariant. SaveDocument is ported without a gate. The other board handlers are open; see "Remaining".
- Slice 3 of the 2026-11-20 list (session state, done): GetSelection, ClearSelection, AddToSelection, RemoveFromSelection, GetVisibleLayers, SetVisibleLayers, GetActiveLayer, SetActiveLayer, GetBoardEditorAppearanceSettings and SetBoardEditorAppearanceSettings keep their state in `PcbHandler.session` (`crates/api/src/pcb/session.rs`). Selection: insertion order, no duplicates, a child of a selected footprint is not added, ids that no longer resolve are dropped on read. Visible layers start from the layers the board marks visible, else the `.kicad_prl` `visible_layers` mask; a set keeps only enabled layers. Active layer starts from the `.kicad_prl`; a layer that the board does not enable answers `Layer <enumerator> is not a valid layer for the given board`. Gate `session_script.rs`: 126,363 responses, 0 failures on 295 boards. SaveSelectionToString stays open: the engine has no writer for the selection clipboard text of a board.
- Slice 4 of the 2026-11-20 list (variants, done): AddVariant, DeleteVariant, RenameVariant, CopyVariant, SetVariantDescription, SetCurrentVariant and GetCurrentVariant (`crates/api/src/pcb/variants.rs`). Each handler checks as KiCad's handler does (`'<name>' is not a valid variant name`, `no variant named '<name>' exists`, `a variant named '<name>' already exists`), then calls the engine command `variant.*` with the new argument `verbatim`: the names and descriptions are not trimmed and AddVariant leaves the current variant (the dialog of the editor trims and selects the new variant). GetCurrentVariant now answers the board's current variant. Gate `variants_script.rs`: 140,228 responses, 0 failures on 295 boards.
- Slice 3 (schematic and common handlers): open. Its common part has started in slice 4.
- Slice 4 (2026-11-20, common text handlers): GetTextVariables, SetTextVariables, ExpandTextVariables (project and board documents) and GetPluginSettingsPath are done and gated. Gate: `api-compare` on the whole corpus after the merge of `dev` (head `aba5ebea` plus the slice): 295 boards, responses 47,833, equal 47,833, failures 0. The 65 text-step failures of "Gate results" are gone on the merged tree; commit `c99e0bb3` (the commit stages typed items with `item.add_typed` and `item.replace_typed`) closed them.

## How to resume

1. Build: `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe CARGO_TARGET_DIR=C:/kelvin-build/target-interchange cargo build -j 4 -p xtask`.
2. Copy `C:/kelvin-build/target-interchange/debug/xtask.exe` to `D:/kelvin/tmp/ipc-api-xtask.exe`. Run the copy, not `cargo xtask`: `cargo run` rebuilds from the working tree, so an edit during a run breaks the run.
3. Gate: `KELVIN_REF=D:/kelvin/ref KELVIN_ORACLE=D:/kelvin/oracle TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe D:/kelvin/tmp/ipc-api-xtask.exe api-compare [filter]`.
4. The upgraded corpus copies under `D:/kelvin/oracle/ipc-api` are cached with `.done` markers. Most of them were copied from `D:/kelvin/oracle/upgrade/pcb-io`, the pcb-io stream's output of the same `kicad-cli pcb upgrade --force` call; a missing one is upgraded on the next run.

## The gate: `cargo xtask api-compare [filter]`

The corpus is every `.kicad_pcb` under `demos` and `qa/data` up to 4 MB. A file that KiCad 10 wrote is copied; any other file is the output of `kicad-cli pcb upgrade` on a private copy. Per board:

1. The serializer round trip of `qa/tests/api/test_api_proto.cpp` (BoardTypes, Padstacks): each track, arc, via, footprint, zone and drawing is packed, unpacked into a new item, and packed again. The new item must equal the model item as KiCad's unpack gives it back (`deserialized` in `xtask/src/api/expected.rs`, from the list "Kept KiCad behaviour" below, without render caches), and its message must equal the message of that item byte for byte.
2. A request script through the NNG socket to a server on the board: GetVersion, Ping, GetOpenDocuments, GetItems for each type and for all types at once, GetItemsById for every footprint, pad, track and field whose uuid no other of these items has, the board queries (below), and the envelope errors (unparseable request, token mismatch, no inner message, unknown type, another document, no types). The expected responses come from an independent load of the board.
3. The commit script: EndCommit without a commit, BeginCommit twice, EndCommit of another id, an UpdateItems of every top-level item in one commit (each answer must be the item as KiCad's unpack gives it back, the saved board must equal that board, written by Kelvin's writer, and every item on the server must then equal that item), a dropped commit that deleted every footprint (the saved board must not change), a DeleteItems and a CreateItems of every item that no group holds (the items must come back equal), and the per-item and request errors of CreateItems, UpdateItems and DeleteItems. An item whose uuid another item of the board shares is left out of the commit script and kept as loaded in the expected board.

The board queries of the request script, per board:
- GetNets without a filter, for each net class of the project and an unknown one, and for all of them at once. The expected order is the order of `NETINFO_LIST`: a `std::map` keyed by the net name, which `wxString` compares by UTF-16 code unit, with one net for each name. The expected net classes are `NET_SETTINGS::GetEffectiveNetClass` of each net, from the project's net settings.
- GetItemsByNet of every net in code order and a missing net: without types, with pads only, with footprints only (no items), and with an unknown type (the error). GetItemsByNetClass without classes, with pads only, and for each net class. The expected items of a net are those of `GetNetItems` on the server's load, each uuid once.
- GetBoardEnabledLayers; GetBoardLayerName of each enabled layer; GetBoardLayerByName of each layer's name and canonical name, and of a missing name; GetBoardOrigin of the grid, the drill and an unknown origin (the error); GetTitleBlockInfo; GetVariants; GetCurrentVariant.
- GetNets and GetItemsByNetClass for another document (the two errors).

Gate numbers: see "Gate results".

## Slice 4: the common text handlers

Source: `common/api/api_handler_common.cpp` (handleGetTextVariables, handleSetTextVariables, handleExpandTextVariables, handleGetPluginSettingsPath) and `pcbnew/api/api_handler_pcb.cpp` (handleExpandTextVariables for a board document). Code: `crates/api/src/common.rs`, `crates/api/src/pcb/info.rs`; engine: `Engine::save_project` (the project half of `save`), and the argument `validate` of `text_variables.set` (the API accepts any name; the Setup page does not).

Gate (`xtask/src/api/common_script.rs`, run by `api-compare` for every board): GetTextVariables for the project (the variables of the `.kicad_pro` read as JSON, or `AS_NOT_READY` without a project) and for a board document (no handler); ExpandTextVariables for the project with and without `expand_env_vars` (`${PROJECTNAME}`, `$(PROJECTNAME)`, up to five variables of the project, an unknown name, plain text) and for the board (`${FILENAME}`, `${PROJECTNAME}`, `${VARIANT}`, the document check); GetPluginSettingsPath (eight refused identifiers, three accepted ones, under a scratch `KICAD_CONFIG_HOME` that the gate sets, so no user setting changes); SetTextVariables with merge and replace on a private copy of each board under 300 KB, read back from the saved `.kicad_pro` and through GetTextVariables.

Differences from KiCad, kept on purpose: the `${...}` resolver of a project document has no CURRENT_TIME beyond UTC (`Clock::utc_now`, as the other text paths of the engine); a board document's `ExpandTextVariables` clones the board and applies `set_project` to it, because the board of the live design carries no project data; SetTextVariables records an undo entry (the engine's `text_variables.set`) and writes only the project file, as `SaveProject` does.

GetGraphicsDefaults (2026-11-20, `handleGetGraphicsDefaults`): done. The six layer classes come from `core::graphics_defaults` (the text and line defaults of the project's `board.design_settings.defaults`, the same code as the Place Text tool). Gate: the expected response is read from the `.kicad_pro` as JSON with the KiCad defaults; `api-compare` on the whole corpus: responses 48,423, equal 48,423, failures 0.

GetBoardStackup (2026-11-20, `handleGetStackup` with `BOARD_STACKUP::Serialize`): done, `crates/api/src/pcb/stackup.rs`. The stackup is `board_stackup(board)` (the file's, or the default list). Gate (`common_script.rs`, `run_stackup`): for each board with a `(stackup` section, the layer sequence (type, board layer, first thickness in nm, user name), the finish, the impedance flag and the edge connector, read from the board text; the two boards that repeat the stackup (`Issue23625`, `Issue24133`) stop at the first repeated layer, as the parser of KiCad does (`pcb_io_kicad_sexpr_parser.cpp:1966`). `api-compare`: responses 49,096, equal 49,096, failures 0. Not checked: the sublayers, materials and colours of a dielectric (the engine's parse is the only source), and a board without a stackup section (the check is that the default list has layers).

GetBoundingBox, GetPadShapeAsPolygon, CheckPadstackPresenceOnLayers (2026-11-20): done, `crates/api/src/pcb/geometry.rs`. The handlers use `ExprBoard` (`bounding_box`, `footprint_bbox` with and without child text, `flash_layer`, `Pad::transform_shape_to_polygon`). A GetBoundingBox for a document that is not open is unhandled; the two board commands answer bad request "the requested document X is not open". An unknown id is skipped, as KiCad skips it. Gate (`xtask/src/api/geometry_script.rs`): up to 200 tracks and vias, the first 20 footprints (both modes), their pads (polygon on F.Cu, presence on F.Cu, In1.Cu, B.Cu, F.Mask) and up to 100 vias. `api-compare`: responses 51,161, equal 51,161, failures 0. Weak point: the expected boxes, polygons and presence come from the same engine functions as the handler, so the gate checks the wire format, the id handling and the error paths, not the geometry; the geometry itself is covered by the `drc` and `expr` gates. Not checked: a polygon with holes (the handler returns the outline only, as `PAD::TransformShapeToPolygon` of KiCad with `file_poly` does for these shapes).

SetTitleBlockInfo, SetBoardOrigin, GetConnectedItems, HitTest, FlipItems (2026-11-20). SetTitleBlockInfo and SetBoardOrigin call the new engine commands `board.set_title_block` and `board.set_origin` (`core/pcb_origin.rs`; the title block joined `BoardSettings`, so the change has an undo step). Like KiCad, neither saves the file. GetConnectedItems uses `ConnectivityData::connected_items_clean` (cluster search with the net of the source). HitTest calls the per-type ports of `pcb/item_hit.rs`; a group, a generator, a table cell, a dimension and a reference image answer AS_UNIMPLEMENTED, because the engine has no point hit test for them. FlipItems flips a clone of the item about its position (as `Flip(GetPosition())` does), packs it for the response and queues `board_item.flip` with that centre in the commit of the client. It handles the top-level items; a pad, a field or another item inside a footprint, a group and a generator answer AS_UNIMPLEMENTED. Difference: the engine refuses to flip a reference image or a table (`pcb_transform::refusal`); KiCad flips them. The nets of a flipped track follow the net propagation of the commit, as in KiCad. Gate: `board_edit_script.rs` (set, get and restore of the title block and both origins, with the stored state read from the engine; flips of up to five segments in three directions, flipped back each time; run after the commit script because the flips leave nets changed), `connected_script.rs` (up to 40 sources per board: one item, all, pads, vias, footprints, an unknown type, an unknown id, another board; the result must hold the source and stay inside the net of the source) and the HitTest cases in `geometry_script.rs` (a point on a track, via, pad or footprint centre is a hit; a point 1.9 m away is a miss). `api-compare`: responses 110,987, equal 110,987, failures 0. Weak point: the expected connected items and flip results come from the same engine functions as the handlers; the gate checks the wire format, the stored state and the invariants.

SaveCopyOfDocument, RevertDocument, RefillZones, SaveDocumentToString, ParseAndCreateItemsFromString (2026-11-20): `pcb/document.rs`, engine `pcb::write_board_for_clipboard`. SaveCopyOfDocument resolves a relative path against the project folder, checks directory, existing file and extension in KiCad's order and messages, saves in place when the path is the board's, else writes the board, and with `include_project` (true when no options are sent) the project file (new `meta.filename`), the local settings and the rules file when they are absent. Differences: the local settings are the source file's text with the new name; a board with no project writes no project; `SaveProjectLocalSettings` is not called. RevertDocument replaces the engine with `Engine::open` of the file. RefillZones with no zone ids applies `zone.fill`; with ids it answers AS_UNIMPLEMENTED with no message, as KiCad does; two corpus boards make `zone.fill` refuse because a fill id is already used (engine behaviour, not KiCad's). ParseAndCreateItemsFromString is KiCad's stub (empty response). SaveSelectionToString waits for the selection state of slice 3. Gate: `document_script.rs`, on a private copy of boards under 300 KB. `api-compare`: responses 117,617, equal 117,617, failures 0 (debug build, 20 minutes).

## Slice 5: net classes and text commands

Net classes (`crates/api/src/net_classes.rs`, engine `core/setup/net_classes.rs` command `net_classes.merge`): GetNetClasses lists the default class first and the others in wx (UTF-16) order, as `NETCLASS::Serialize` packs them: explicit or implicit type, a via stack from the via diameter and drill, colours only when they are not unspecified, the line style ignored. SetNetClasses follows `NETCLASS::Deserialize`: replace clears every class but Default, merge overwrites only the fields that are present, and an implicit class stops the request with `could not unpack netclass '<name>'` after the classes before it took effect. GetNetClassForNets answers `GetEffectiveNetClass` of each net that the board holds; a net with several classes answers the composite class (`Effective for net: <net>`) with its constituents. A board without a project file answers SetNetClasses with AS_NOT_READY (`no valid project is loaded, cannot set net classes`): KiCad has a project in memory for every board, and the engine writes the project file only when one exists. Colours reach the engine as CSS texts, so a colour keeps 8 bits per channel; wire and bus width are stored in mils, so a width that is not a multiple of 254 nm rounds.

GetTextExtents and GetTextAsShapes (`crates/api/src/text.rs`): the box and the shapes come from `text_bbox` and `effective_text_shape`, the same functions as the board's own text. An outline font answers AS_UNIMPLEMENTED for GetTextAsShapes (the engine has no triangulated glyph output). Weak point: the expected values of the gate come from the same engine functions (`xtask/src/api/text_script.rs`); the gate checks the wire format, the text box border, and the choice of fonts.

Gate (`net_classes_script.rs`, `text_script.rs`): `api-compare` on the whole corpus: 295 boards, responses 142,362, equal 142,362, failures 0 (debug build, about 35 minutes). Boards without a project file: 98.

Embedded files (`crates/api/src/pcb/embedded.rs`, engine `core/pcb_embedded.rs` command `board.set_embedded_files`, `import/common/embedded_files.rs`): GetEmbeddedFiles packs the board's files that have data, in name order, with the compressed data as KiCad stores it. AddEmbeddedFiles and SetEmbeddedFiles run `DecompressAndDecode` and `Validate` first: the data must be base64 of a zstd frame that states its size (at most 1 GB), and the hash must be empty (filled in), a SHA-256 of 64 characters, or the MurmurHash3 of the data (seed 0xABBA2345); the stored hash is always the MurmurHash3 text. One bad file refuses the whole request with `embedded file validation failed` and the board keeps its files. Add keeps the first file of a name (`std::map::emplace`); Set replaces the files and clears the flag that embeds fonts (the copy assignment of `EMBEDDED_FILES` in KiCad takes the flag of the new, empty object). The change has an undo step (`Picker::BoardEmbeddedFiles`). Difference: wxBase64Decode in strict mode is not ported character by character; this decoder accepts missing padding and rejects any character outside the alphabet. Gate (`embedded_script.rs`): errors, add, add twice, set, replace by none, restore; the data of KiCad's four boards with board-level embedded files (`api_kitchen_sink`, `issue22102`, `issue24312`, `connect`) goes through the decoder. Weak point: the data of the made-up files comes from the engine's own encoder, so only the four KiCad boards prove the decoder. `api-compare` on those four boards: 2,428 responses, 0 failures.

## Gate results

Head `32f66a0b` (2026-11-19, merge of `dev-next` `505e56e2`; the zone pad connection Inherited of `fb6d220c` was already in `d62602ff`), the whole corpus: the numbers of `d62602ff` below, unchanged. 295 boards; every round-trip message and object equal; responses 41,608, equal 41,543; failures 65 (board after the update of every item 2, items after the delete and the create 31, items after the update of every item 32), all text-step losses. Log: `D:/kelvin/tmp/api-compare-32f66a0b.log`.

Head `d62602ff` (2026-11-19, lane round 2), the whole corpus: 295 boards, 9 over 4 MB, the same 3 boards that `kicad-cli pcb upgrade` cannot write, 0 unreadable.

- Responses: 41,608, equal 41,543. Every response of the request script is equal. Every UpdateItems answer is equal.
- Round trip: every message and every object is equal: arc 1,339; barcode 3; dimension 97; footprint 3,935; reference image 8; shape 7,325; table 3; text 1,108; textbox 14; track 31,263; via 5,615; zone 2,368.
- Failures: 65. Items after the update of every item 32, items after the delete and the create 31, board after the update of every item 2. Each one is a loss of the engine's text step ("Remaining", the need for lane `board`):
  - a pad's custom shape gets a new uuid: 21 boards in each of the two items checks;
  - footprint drawings come back in the writer's order: 7 boards in each items check (`issue24597`, `issue24865`, `issue24875`, `issue24875_capstraight`, `issue24875_fullround`, `issue24885`, `tuning_path_through_pad`);
  - a footprint's embedded files lose their data: `royalblue54L_feather` and `api_kitchen_sink`, in all three checks;
  - the zone's hatch smoothing ratio 0.2 comes back as 0.1: `issue24758`, in both items checks;
  - a footprint zone's layers are masked with the board's enabled layers: `issue24924/keepout_self_exclude`, items after the update.

Earlier, head `3314fd8f`: 44 failures, before the check of the items after the update existed.

Head `92647ddc` (2026-11-19), the whole corpus (`api-compare` without a filter): 295 boards, 9 over 4 MB, 3 boards that `kicad-cli pcb upgrade` cannot write (it crashes with 0xc0000005: `qa/data/eeschema/issue24201/issue24201.kicad_pcb`, `qa/data/eeschema/issue24201_label/issue24201.kicad_pcb`, `qa/data/pcbnew/plugins/fakeboard.kicad_pcb`), 0 unreadable.

- Responses: 41,316, equal 41,088. Every response of the request script is equal, the board queries included. The 228 unequal responses and checks are in the commit script.
- Round trip (items, messages equal, objects equal): arc 1,339/1,339/1,339; barcode 3/3/3; dimension 97/97/97; footprint 3,935/3,836/3,527; reference image 8/8/8; shape 7,325/7,323/7,323; table 3/3/0; text 1,108/1,108/1,030; textbox 14/14/0; track 31,263/31,263/31,263; via 5,615/5,615/5,615; zone 2,368/2,015/1,506.
- Failures: 2,049. Round trip: zone 1,215, footprint 507, text 78, textbox 14, shape 4, table 3. Commit script: items after the delete and the create 61, board after the update of every item 57, board after a dropped commit 57, UpdateItems of every item 32, EndCommit 14, CreateItems of the deleted items 7.

These are the first recorded numbers: the stream did not record a run before the lane took the scope over. The causes known so far are in "Remaining".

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

- The commit path fills the render caches of each item that it writes (`fill_drawing_render_cache`, `fill_footprint_render_caches` of `import/common/render_cache.rs`), because KiCad's writer builds them as it saves and Kelvin's writer saves the cache that an item holds. The unpacked item itself has none, as in KiCad.
- KiCad's writer leaves out the uuid of a teardrop zone, and the engine's `item.replace` and `item.add` take the uuid from the text. The commit path puts the zone's uuid into the text of a teardrop zone, so that its update keeps the item, as KiCad's in-place update does.
- The commit script leaves out each item whose uuid another item of the board shares (top-level items, generators, and a footprint's pads, fields, drawings, zones, groups and points). KiCad's lookup by id answers one of them, and the engine's `item.replace` refuses such an id or replaces another item. The expected board keeps these items as loaded.
- The gate (lane round 2) compares with the board as KiCad's unpack gives it back, instead of the board as loaded, and compares a dropped commit with the board saved just before it, so that a failure of the update is not counted twice.

- The board queries take each net's effective net class from `NetSettings::load` of the project file and the board's legacy settings, as `SynchronizeNetsAndNetClasses` sets `NETINFO_ITEM::m_netClass` when the board opens.
- `GetNetItems` lists a net's items in pointer order in KiCad and in item order here (pads by footprint, then tracks, zones and shapes). The uuid dedup of GetItemsByNet and GetItemsByNetClass keeps the first item in that order.
- The gate takes the expected items of a net from the connectivity of the server's own load: the same `net_items` that the handlers call. It checks the net lookup, the order of nets, the types, the dedup and the packing, not the connectivity itself.
- A board may give one uuid to several items (`demos/cm5_minima`, `demos/royalblue54L_feather`, `demos/openair-max`, `qa/data/pcbnew/issue8629`). KiCad keeps them as loaded: `BOARD::RepairDuplicateItemUuids` runs only as a user action. A lookup by id answers one of them, so the gate leaves such an item out of GetItemsById.

## Kept KiCad behaviour that looks like a bug

- `PackTextAttributes` does not set `visible`.
- `ZONE::Deserialize` does not read the lock, and reads the copper settings only for a copper zone: a rule area keeps the clearance, the thermal settings and the other copper settings of a new zone. The fill islands and the hatch smoothing level are not packed. A zone that the message does not mark filled is unfilled (`UnFill`), and a layer fill is kept only for a layer with polygons.
- A new zone has the net of `NETINFO_LIST::OrphanedItem`, whose code is 0 (not -1); a rule area keeps it. A zone made in a footprint starts as a rule area (`ZONE::ZONE` with a footprint parent), so a copper zone of a footprint comes back as a rule area.
- `UnpackPolyLine` builds each chain again: `Append` drops a point that repeats the one before, an arc is approximated again from its start, mid and end, and `SetClosed( true )` merges a last point that repeats the first. A polygon that the file closes with its first point comes back one point shorter, in the message and in the saved board.
- `SetArcGeometry` computes the arc centre from the start, `GetArcMid` and the end: the centre of a footprint arc, which the footprint's rotation rounded, comes back recomputed.
- `PCB_TEXTBOX::Serialize` does not pack the stroke: a text box and a table cell come back with the stroke of a new one (0.1 mm, default style). It packs a polygon text box (a box that a non-cardinal rotation made a polygon) as its first corner and its end, and `Deserialize` makes a rectangle of them.
- `FOOTPRINT::Serialize` splits each net tie group at commas and white space, and `Deserialize` joins the pad numbers with ", ". `FOOTPRINT::Deserialize` does not read the component classes or the file format version at load. `PackEmbeddedFiles` leaves out a file without data.
- `PADSTACK::Serialize` packs only the shape and the custom shapes of each copper layer: the zone and thermal settings come from the default layer only. It packs the trapezoid delta only for a trapezoid. `PCB_SHAPE::Serialize` does not pack the proxy flag of a pad's custom shape.
- No text's render cache is packed; KiCad's writer builds it again when it saves.
- A footprint's groups are not serialized with it.
- `handleCreateUpdateItemsInternal` ignores `CreateItems.container`; only the header's container counts.
- EndCommit's message "the client {} does not has a commit in progress".
- A track created in a footprint container is answered ISC_OK and dropped, as `FOOTPRINT::Add` drops it.

## Model gaps (the model cannot hold what the message says)

- A pad's own lock; the padstack's "not post-machined" mode; back outer-layer mask and paste margins and the solder paste mode; an inherited zone connection; an invisible zone border; the design-block placement source; an unspecified teardrop type; a barcode's text thickness; the fills of polygons with holes; an override text that is not enabled.
- prost does not encode a `double` field that equals 0.0, so a -0.0 (a 3D model offset or rotation that the file writes as "-0") comes back as 0.0. KiCad's protobuf keeps the sign. The gate's expected board writes 0 there.
- No decode or check of a reference image's data and no zstd check of embedded files.
## Remaining, with reasons

- Need for lane `board` (rule 11): an engine command that adds or replaces a board item from the typed item, not from text. The commit path stages `item.add` and `item.replace` with the item's text, and the engine writes nothing back that the text does not hold. KiCad adds the deserialized item, replaces a footprint or a group with the deserialized one (its items in message order), and copies the other items in place (`CopyFrom`). The text step loses, on the corpus:
  - the data of a footprint's embedded files: a board file writes them without data, and the board load fills them in (`BOARD::FixupEmbeddedData`), but `item.replace` and `item.add` do not;
  - the uuid of each custom shape of a pad: board files do not hold it, so the parse makes a new one;
  - the order of a footprint's drawings: the writer sorts them by position (`FOOTPRINT::cmp_drawings`), and seven hand-edited boards hold them in another order;
  - a footprint zone's layers outside the board's enabled layers: the writer masks them (`format( const ZONE* )`);
  - a zone's hatch smoothing ratio: the writer leaves it out at smoothing level 0, and the parse reads the default 0.1.
  These are all 65 failures of "Gate results". Until then they stay open.
- Board handlers not ported yet (answer AS_UNIMPLEMENTED): RunAction, SetBoardEnabledLayers, InteractiveMoveItems, SaveSelectionToString, InjectDrcError. The reasons are in the parity rows.
- GetConnectedItems: the engine's `connected_items` takes the board and the connectivity data mutably (it searches the clusters again), and the query handlers hold the engine read-only.
- SaveDocument has no gate: the gate's boards are the cached oracle copies, which a save would overwrite.
- Group create of board items through CreateItems answers ISC_INVALID_TYPE "Kelvin does not create a group of board items through the API yet": the engine's `item.add` keeps only members from the same text. An UpdateItems of a group keeps its old members (`item.replace` keeps them).
- A table cell in a table container is not created (no engine path).
- The schematic editor requests (slice 6 of the 2026-11-20 list) and the plugin manager and schema (slice 7).
- kicad-python's read-only examples against `kelvin api serve`: not run yet.

## Parity rows

- docs/parity/12-programs.md "IPC API server" and every "IPC API command" row: the rows of the commands in "Slice 5" and the commit commands (EndCommit, CreateItems, UpdateItems, DeleteItems) are done with the gate of 142,362 responses. Ported without a gate: GetKiCadBinaryPath (it depends on the install), SaveDocument. GetBoardOrigin and GetTextExtents are gated, but the ledger has no row for them.
- `api.v1.schema.json` row: open (plugin manifests, with the plugin manager).
- 02-actions-pcb.md rows 151 and 213 (Open Plugin Directory, Scripting Console), 04-actions-common.md row 194 (Refresh Plugins), 14-unassigned.md rows 616-618: open. They need the plugin manager and a Python host, which this stream has not started.
