# Stream fab-export

Board exporters that need no plotter: `kelvin pcb export drill | pos | ipcd356 | ipc2581 | odb | gencad | stats`.
Branch `t3/implement-fab-exporters`. Build directory `D:/kelvin/target-fab-export`.

## How to run the gate

```
CARGO_TARGET_DIR=D:/kelvin/target-fab-export cargo build -j 4 -p kelvin-engine -p kelvin-cli -p xtask
sh <scratch>/oracle.sh drill pos ipcd356 gencad stats     # kicad-cli outputs, once; see below
CARGO_TARGET_DIR=D:/kelvin/target-fab-export cargo run -j 4 -q -p xtask -- fab-export-compare [command] [board filter]
```

- `oracle.sh` is these lines, run with the commands as arguments:
  ```
  export KELVIN_REF=D:/kelvin/ref KELVIN_ORACLE=D:/kelvin/oracle KICAD_CLI=D:/KiCad/bin/kicad-cli.exe
  cp D:/kelvin/target-fab-export/debug/xtask.exe D:/kelvin/fab-export/xtask-oracle.exe
  for command in "$@"; do
      D:/kelvin/fab-export/xtask-oracle.exe fab-export-oracle "$command" > "D:/kelvin/fab-export/oracle-$command.log" 2>&1
  done
  ```
- `compare_boards.sh <command>` runs the compare one board at a time from a copy of the xtask binary, skips
  jetson and tinytapeout for `ipc2581` and `odb` (no oracle), and prints the totals:
  ```
  command="$1"; log="D:/kelvin/fab-export/compare-$command.log"; : > "$log"
  export KELVIN_REF=D:/kelvin/ref KELVIN_ORACLE=D:/kelvin/oracle KICAD_CLI=D:/KiCad/bin/kicad-cli.exe TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp
  cp D:/kelvin/target-fab-export/debug/xtask.exe D:/kelvin/fab-export/xtask-compare.exe
  skip='^$'; case "$command" in ipc2581|odb) skip='jetson\|tinytapeout' ;; esac
  ls D:/kelvin/oracle/fab-export/ | grep -v -e '^work$' -e '^ecc83-pp_v2$' -e '^multichannel_mixer-unrouted$' | grep -v "$skip" |
  while read -r board; do D:/kelvin/fab-export/xtask-compare.exe fab-export-compare "$command" "$board" < /dev/null >> "$log" 2>&1; done
  echo "$command: equal $(grep -c '^ok ' "$log") diff-cases $(grep '^DIFF' "$log" | cut -d: -f1 | sort -u | wc -l) kicad-failed $(grep -c '^KICAD-FAILED' "$log")"
  ```
  The filters `ecc83-pp` and `multichannel_mixer` also select `ecc83-pp_v2` and `multichannel_mixer-unrouted`.
- `fab-export-oracle [command] [filter]` runs kicad-cli for every case on a private copy of each board under
  `D:/kelvin/oracle/fab-export/work/<board>/`. Output goes to `D:/kelvin/oracle/fab-export/<board>/<command>-<case>/`.
  A `.done` file there holds the exit code, stdout and stderr; a case with a `.done` file is not run again.
  The drill cases `merged`, `separate` and `gerber` reuse `D:/kelvin/oracle/fab/<board>/drill-*` when present.
- The xtask binary needs `KELVIN_REF`, `KELVIN_ORACLE` and `KICAD_CLI` in the environment when it runs outside
  cargo. The oracle script exports them and copies the binary to `D:/kelvin/fab-export/xtask-oracle.exe`, so that
  cargo can rebuild while the oracle runs.
- `fab-export-compare` runs Kelvin in process (`kelvin_cli::cli::execute`) into `D:/kelvin/fab-export/kelvin/...`
  and compares each output tree file by file after normalization. Drill trees also get `fab::compare` hole by hole.
- Boards: the 19 demo boards and 25 QA boards (`QA_BOARDS` in `xtask/src/fab_export.rs`).

## Decisions

- Line ends: KiCad on Windows opens its text files in mode `wt` and writes CRLF. Kelvin writes LF. The gate
  converts CRLF to LF before it compares.
- `GetBuildVersion()` is `BUILD_VERSION = "10.0.8-kelvin"`. The gate masks versions, dates and absolute paths.
- Dates are UTC with offset `+00:00`: the engine has no time-zone database.
- Output paths are not expanded for `${VAR}` text variables (that needs the project); the job uses the path as given.
- The Gerber drill files use a small Gerber writer in `export/plotter_gerber.rs` (apertures, flashes, X2
  attributes). The `plot` stream owns the full plotter; when it lands, replace this subset.
- The default stackup (`board_stackup.rs`) is built when the file has none, as KiCad's loader does.
- Nets come from the board file. KiCad uses `CONNECTIVITY_DATA` in none of drill, pos and IPC-D-356.
- Stats: `GetOwnClearance` in KiCad asks the DRC engine (netclasses and `.kicad_dru` rules). Kelvin takes the pad
  local clearance, then the footprint clearance, then the `Default` netclass clearance of the `.kicad_pro`
  (0.2 mm when absent). A board with custom rules or netclass assignments can differ in the courtyard area.
- Stats: via `GetEffectiveShape` uses the via's copper size on the layer. KiCad's `FlashLayer` for vias with
  `REMOVE_ALL` unconnected layers needs `CONNECTIVITY_DATA`; Kelvin treats every via as flashed.
- Stats: KiCad starts the track clearance sweep with clearance `INT_MAX` and adds widths to it in `int`. The sum
  wraps on MSVC, so `collide` sees a negative clearance whose square is large. The geometry ports use
  `wrapping_add` at those sums (`shape_collisions.rs`, `shape_circle.rs`, `shape_segment.rs`, `shape_arc.rs`) and
  `wrapping_mul` in `Box2I::inflate`, to keep that result instead of a panic.
- Stats: MSVC prints `0.0 / 0.0` as `-nan(ind)`; `msvc_fixed2` writes the same.
- Copper text: `pcb/text_polygons.rs` ports `PCB_TEXT::TransformShapeToPolygon` (the rotated bounding hull of the
  rendered text). Text variables resolve from the footprint, the title block and the board properties; project
  text variables, `FILENAME`, `PROJECTNAME` and `CURRENT_DATE` stay unresolved.

- GenCAD shape sharing: KiCad sums `hash_fp_item` hashes per footprint. Kelvin keys a footprint by the sorted
  list of the hashed fields of its items, which is the same equality without hash collisions. Barcodes, tables,
  dimensions and images give no key (KiCad hashes dimensions and images as 0; barcodes and tables in footprints
  appear in no gate board).
- GenCAD `PAD::Compare` keeps KiCad's layer-set bug (`return Seq() < Seq()`, a `bool`) and sorts with MSVC
  `std::sort` (`geom::stl_sort`). `PAD::FlashLayer` is `dev`'s `ConnectivityData::flash_layer`. The job builds the
  connectivity before it flips the bottom footprints, as KiCad does: `FOOTPRINT::Flip` does not update it.
- `Pad::transform_shape_to_polygon` (`pcb/pad_geom.rs`) has a last parameter `board_max_error`. KiCad's custom pad
  merges its primitives with `GetBoard()->GetDesignSettings().m_MaxError`, not with the `aMaxError` argument; the
  statistics report passes `ARC_LOW_DEF` as `aMaxError`, so the two differ there.
- GenCAD `$DEVICES`: KiCad walks `std::map<FOOTPRINT*, int>`, so the footprint that gives `PART` and `PACKAGE`
  for a shape is the one with the lowest heap address. Two kicad-cli runs on `interf_u` gave different `PART`
  lines. Kelvin takes the first footprint in file order; the gate masks the `PART` and `PACKAGE` lines of GenCAD
  files.
- GenCAD `DRAWING` is the board path as given on the command line; the gate matches `/` and `\` as one.
- Inferred board outline (`GetBoardPolygonOutlines( …, true )`): `pcb/board_bbox.rs` ports the edge-cuts box and
  `ComputeBoundingBox( false, true )` for shapes, board text, footprints, tracks, vias and zones, with every layer
  and element visible (the `.kicad_prl` files of the gate boards show all layers). `FOOTPRINT::GetBoundingBox` is
  ported for footprints with shapes, text, fields, pads and zones; other footprint graphics give no outline.
- Project text variables: `get_board` in `export/jobs.rs` reads the `text_variables` of the `.kicad_pro` next to
  the board, else the `[text_variables]` section of a legacy `.pro` (`PROJECT_FILE::MigrateFromLegacy`), into
  `Board::project_text_vars`. `BOARD::ResolveTextVar` looks there after the title block and before the board
  properties. `issue4257.pro` defines `${stuff}`, which the GenCAD text box width shows.
- `hash_fp_item` (`export/hash_eda.rs`) is shared by GenCAD and IPC-2581. A footprint copy outside the board, which
  IPC-2581 hashes, is not in `CONNECTIVITY_DATA`: `connectivity::pad_flash_layer` with `is_connected` false.
  Barcodes and tables are hashed as KiCad does (layer and their own fields), so `drawing_key` is total.
- IPC-2581 is not deterministic in KiCad. `generateLayerFeatures` sorts the items of a net by footprint heap
  address, and `m_OEMRef_dict` is a `std::map<FOOTPRINT*>`. Two kicad-cli runs on `complex_hierarchy` differ in
  18,992 lines, on `CM5_MINIMA_3` in 30,946: the order of pads and sets, and the dictionary entries met first in
  the layer features (their numbers, and for a `UPOLY` the absolute points of whichever footprint came first).
  Kelvin uses file order. The gate (`canonical_ipc2581` in `xtask/src/fab_export.rs`) masks the numbers of the
  first-met ids (`PADSTACK_n`, `LINE_n`, `CIRCLE_n`, `UPOLY_n`, … `VENDOR_n`) and sorts the children of `Step`,
  `LayerFeature`, `Set`, the dictionaries, `Avl` and `LogisticHeader`. `cargo xtask fab-export-canon <file>` prints
  the compared text, to check that two KiCad runs become equal.
- IPC-2581 Kelvin item model: a net code of −1 (no net) is KiCad's 0. `PAD::GetLayer` of a loaded pad is `F_Cu`
  (only the API sets it), so the package pin shapes get no mask or paste expansion. The solder mask and paste
  margins (`pcb/pad_margins.rs`) skip the DRC-rule overrides: no gate board has custom rules for them.
- IPC-2581 compress: `export/archive.rs` writes the zip (deflate from `flate2`, which `png` already pulled into
  `Cargo.lock`; MIT/Apache-2.0). The gate unzips both archives and compares the entries.
- Project design settings: `get_board` in `export/jobs.rs` takes `max_error` from `dev-next`'s
  `BoardDesignSettings::load` (`BOARD::SetProject`), which keeps the board's values when the file set
  `m_LegacyDesignSettingsLoaded` (`board.legacy.design_settings_loaded`; the `max_error` token sets it as well, as in
  KiCad's parser). interf_u sets 0.01 mm in its project, which gives its pad circles 24 segments, not 32.
- ODB++ (`export/odb/`): KiCad is not deterministic. `InitFeatureData` stable-sorts the items of a net by
  (footprint pointer, type), and symbols, attribute names and texts are numbered on first use. Kelvin uses
  footprint index order. The gate (`canonical_odb_features`) resolves `$n`, `@n` and `&n` to their text and sorts
  the records; `mask_odb_feature_ids` masks the `FID` numbers in `eda/data`; `misc/info` dates are masked.
- ODB++ messages: every KiCad message is `wxLogError` or `wxLogWarning`, which kicad-cli does not print, and the
  exit code stays 0 (issue4257 and others: "Failed to get board outline" in KiCad's code, empty stderr, exit 0).
  Kelvin writes nothing for them.
- ODB++ legal names: `wxString::ToStdString` gives UTF-8 bytes here (`100µF` becomes `100__F`), so net and entity
  names map each byte; component names map each UTF-16 unit (`wxString` on Windows).
- ODB++ archive: directory entries are stored, method 0, external attribute 0x10, in the order of a Windows
  directory walk (names sorted as upper case per directory). The tgz entries get the prefix `odb/`; the gate compares
  tgz contents only (tar headers carry the user name).
- ODB++ stephdr keys come from an `unordered_map`; Kelvin writes the order that the oracle shows.
- Dimension geometry (`pcb/dimension_geom.rs`): `updateGeometry` of the five kinds, `GetShapes`, `GetBoundingBox`.
  ODB++ draws the lines and circles; stats copper area takes them (as `TransformShapeToPolygon` does, no text);
  `FOOTPRINT::GetBoundingBox` includes dimensions and points. `Dimension::rotate` and `mirror_top_bottom` port
  `Rotate` and `Mirror`; `flip_footprint` now flips zones, dimensions and points.
- Text boxes (`pcb/textbox_geom.rs`): `GetCornersInSequence`, `GetDrawPos`, `GetShownText` (word wrap). ODB++
  draws the text through the multiline branch, as KiCad does for every text box.
- IPC-2581 `NOREF_` names: a footprint without a reference is named from the first 8 characters of its UUID. A file
  UUID that is not a valid UUID (the QA files use `0-0-0-0-000000000500`) makes `KIID` take a random one, so KiCad's
  three runs give three names. The gate masks `NOREF_` plus 8 hex digits.
- IPC-2581 `URECT` entries: `hash_fp_item( REL_COORD )` turns a footprint rectangle back by the footprint rotation,
  so one footprint at 0° and at 90° gives one entry, whose width and height come from whichever footprint KiCad met
  first (heap order). Evidence: `complex_hierarchy` `compress` matched Kelvin while `default` did not. The gate
  writes the smaller side of a `UserSpecial` `RectRound` as its width.
- `VECTOR2I / 2` in KiCad divides by `double` and rounds (`KiROUND`), it does not truncate. The IPC-2581 hole circle
  and the stats hole shape now use it (stats calls `dev`'s `Pad::effective_hole_shape`).
- IPC-2581 stackup: KiCad writes `GetThickness()` (sublayer 0) for every sublayer of a dielectric.
- Gate refusal cases: on `basic_test` only, each command gets wrong option values, an unknown option and a missing
  board. The gate compares the exit code, stdout and stderr (CRLF as LF) and checks that no file is written.
- The compare gate runs the oracle for any case without a `.done` file, so a plain `fab-export-compare` can start
  kicad-cli on jetson (over 900 s for one IPC-2581 or ODB++ case, so it times out).

## Done

- Drill (Excellon and Gerber X2): tool tables, hole classes, blind and buried pairs, backdrills, origin, units,
  zeros, mirror, minimal header, merged and separate PTH/NPTH, oval route mode, IPC-4761 protection files,
  report file. Files: `export/gendrill_writer_base.rs`, `gendrill_excellon_writer.rs`, `gendrill_gerber_writer.rs`.
- Position files, ASCII and CSV: `export/place_file_exporter.rs` and `JobExportPos` in `export/jobs.rs`.
- IPC-D-356: `export/export_d356.rs` and `JobExportIpcD356`.
- Board statistics, report and JSON: `export/board_statistics_report.rs` and `JobExportStats`.
- Board outline: `pcb/board_outline.rs` (`ConvertOutlineToPolygon`, `BuildBoardPolygonOutlines` with the inferred
  bounding-box outline). Text polygons: `pcb/text_polygons.rs` (text bounding hulls). Pads, shapes and tracks use
  `dev`'s `pad_geom.rs`, `shape_geom.rs` and `track_geom.rs`; the copy in `pcb/item_polygons.rs` is deleted.
- GenCAD: `export/export_gencad_writer.rs` (all sections, `fmt::format` double text), `export/pad_compare.rs`
  (`PAD::Compare`, `PADSTACK::Compare`), `pcb/footprint_flip.rs` (`FOOTPRINT::Flip` top to bottom for fields, pads,
  padstacks, shapes, text and text boxes), `pcb/board_bbox.rs`, `JobExportGencad`.

## Kept after the `dev` merge, for the cleanup stream

- `pcb/board_bbox.rs`: `BOARD::ComputeBoundingBox` (edges only, and physical layers with every layer visible),
  `PCB_TEXT::GetBoundingBox` and `ZONE::GetBoundingBox`. `dev` has none of these. Shapes, tracks and vias in it call
  `dev`'s `EdaShape::bounding_box`, `Track::bounding_box` and `Via::bounding_box`. When `dev` gets item boxes for
  text, zones and footprints (`FOOTPRINT::GetBoundingBox`), move `text_bbox` and `zone_bbox` there.
- `pcb/footprint_flip.rs`: `FOOTPRINT::Flip` with `PAD::Flip`, `PADSTACK::FlipLayers`, `PCB_SHAPE::Flip`,
  `PCB_TEXT::Flip` and `PCB_TEXTBOX::Flip`, top to bottom only. `dev` has no flip. The editor's flip command needs
  the same code; move it next to the items when that command is ported, and add the bottom-to-top direction then.
- Board helpers added: `pcb/board_stackup.rs` (default stackup, layer distance), `pcb/footprint_query.rs`
  (reference, value, variant DNP/BOM/pos flags, variant field values). `Via::drill_value` and `Via::layer_pair`
  are public.

## Gate numbers

The baseline before lane `output`; the numbers on the lane head are in the last section.

| Command | Cases × boards | Equal | Different | KiCad failed | Cause of differences |
| --- | --- | --- | --- | --- | --- |
| drill | 7 × 44 | 308 | 0 | 0 | |
| pos | 6 × 44 | 176 | 88 | 0 | all 88 are the Gerber X3 format (`pos-gerber-*`): not ported, Kelvin exits 70 |
| ipcd356 | 1 × 44 | 44 | 0 | 0 | |
| gencad | 2 × 44 | 88 | 0 | 0 | |
| stats | 2 × 44 | 86 | 2 | 0 | both cases of `api_kitchen_sink`: a 42 × 44 mm QR barcode and an orthogonal dimension on F.Cu are not in the copper area (see Remaining) |
| odb | 3 × 45 | 120 | 12 | 3 | tinytapeout: kicad-cli times out (900 s) or crashes (-1073740791). jetson (eco1, eco2) and RoyalBlue54L-Feather (silkscreen): outline-font text whose font is missing (Lato, Ubuntu Sans; both tools substitute Noto Sans Bold) differs by one unit in the last digit and in point count. api_kitchen_sink: QR and Data Matrix barcodes (zint) and a knockout text box are not ported |

`dev` merged at `80d8e61` (2026-11-17). `cargo test -j 4 -p kelvin-engine -p kelvin-cli -p xtask`: all pass
(engine library 568, CLI 14 + 1 + 1, xtask 12 + 6 + 3 + 2; 0 failed). The merge took `dev`'s
`Footprint::reference` and `value` and deleted the copies in `footprint_query.rs`.

## Remaining

State after round 1 of lane `output` (numbers in the last section):

- The drill files of the Gerber drill writer still use the small writer of `export/plotter_gerber.rs`; the drill map
  uses the full plotter (`plot/gerber.rs`). The decision above says to replace the small writer when the full one
  lands; it has landed, and the replacement is open (the drill gate checks it).

- The footprint report and the `.cmp` file are ported (see the last section); no command or dialog runs them yet,
  because the board editor has no export menu. `pcbnew.InspectionTool.ShowFootprintAssociations` is a dialog
  (`DIALOG_FOOTPRINT_ASSOCIATIONS`: the library row and footprint descriptions, and the symbol path named by the
  schematic editor) and waits for the board editor UI.
- Since the merge of `dev-next` `9685d547`: IPC-2581 and ODB++ write no hull outline for a footprint without a courtyard
  whose hull holds a text box, table, barcode or target (`footprint_hull::bounding_hull` returns `None` there). No
  gate board shows a difference from it: on the merged head (`c4ab849e`) IPC-2581 is 130 equal and 0 different,
  ODB++ 129 and 0, as before.
- jetson-agx-thor-baseboard and tinytapeout-demo: no IPC-2581 or ODB++ oracle. `kicad-cli` times out after 900 s on
  jetson, and times out or crashes (-1073740791) on tinytapeout; the gate script skips both.
- Not ported, and no gate board shows them: IPC-2581 text boxes inside packages (contour 0 of the compound effective
  shape), targets in ODB++ (KiCad skips them too), hatched fills, the legacy drill-name
  matching.
- IPC-2581 and ODB++ knockout texts call `text_polygons::text_to_poly_set`, which draws the file render cache and fills
  glyph holes (`docs/progress/lane-output.md`, "Outside the lane"). No gate board has a knockout text in an outline
  font, so the gates do not show it.
- `pcb-roundtrip` panics on `qa/data/pcbnew/reverse_via.kicad_pcb` (file version 20220914): "attempt to subtract
  with overflow" at `pcb/shape.rs:239` in `EdaShape::calc_arc_angles`, called from `parse_pcb_shape` →
  `set_arc_geometry` → `arc_mid`, on a near-degenerate `gr_arc`. That is pcb-io parser code, outside this stream.
  The corpus files were rewritten on 2026-11-16 at 23:13, after the baseline numbers were taken.

## Gate log

## Output lane, step 0 (2026-11-18)

The lane `output` merged this branch (`73dcfed`) after plot-2 and board-plot. Duplicates removed in the merge:

- `pcb/board_bbox.rs` keeps `zone_bbox` and `board_edges_bbox`. `footprint_bbox` and `text_bbox` of this branch are
  gone; the IPC-2581 and ODB++ exporters call board-plot's `footprint_bbox::footprint_bbox( board,
  &BoardVisibility::default(), footprint, true )` and `pcb_text_bbox`. That port has no unported item kinds, so the
  callers lost their `unwrap_or` fallbacks.
- `board_physical_bbox` is gone. The inferred outline of `BuildBoardPolygonOutlines` calls
  `footprint_bbox::compute_bounding_box( board, &BoardVisibility::default(), false, true )`, as KiCad calls
  `ComputeBoundingBox( false, true )`. So a board with footprints and no outline gets an inferred outline now.
- `export/board_statistics_report.rs::courtyard` is gone; `pcb/footprint_courtyard.rs` has `courtyard` and
  `courtyard_cache` (the `MALFORMED_*_COURTYARD` flag), which the board plot uses.
- The second `text_to_poly_set` in `text_polygons.rs` is gone; IPC-2581 and ODB++ pass `text.knockout` to the one
  that stays.
- `item_polygons.rs` stays: board-plot and barcode call it.

Duplicates that remain between this scope and board-plot (round 1 of the lane): `dimension_geom.rs` and
`plot/dimension_shapes.rs`, `textbox_geom.rs` and `plot/brditems_textbox.rs`, `table_geom.rs` and
`plot/brditems_table.rs`, `pad_margins.rs` and the margins in `plot/layers.rs` and `export/vrml/layer_contours.rs`.
The gates of this scope run on the lane head in round 1.

## Output lane, round 1 (2026-11-18)

Changes in the lane since step 0: one port each of the dimension shapes, text-box corners and draw position, table
borders and pad margins (`53147484`); the Gerber X3 place file from board-plot (`plot/gerber_placefile.rs`); the
barcode geometry from barcode; and for ODB++ (`d78c1418`): `--check-zones` runs `ZONE_FILLER_TOOL::FillAllZones`
before `GenerateODBPPFiles` (`export/jobs.rs::fill_all_zones`, shared with the plot jobs), a knockout text box becomes
the contours of `PCB_TEXTBOX::TransformTextToPolySet` (`plot/brditems_textbox.rs::textbox_text_to_poly_set`), and a
barcode the contours of `PCB_BARCODE::TransformShapeToPolygon`, each fractured, as `InitFeatureList` does.

Gates on the build of `d78c1418` (`D:/kelvin/fab-export/tools/compare-lane.sh <exe> o2 ...`, logs
`D:/kelvin/fab-export/compare-o2-*.log`). 42 boards; IPC-2581 and ODB++ skip jetson and tinytapeout, as before:

| Command | Equal | Different | KiCad failed | Before (step 0 baseline) |
| --- | --- | --- | --- | --- |
| drill | 317 | 0 | 0 | 308 and 0 |
| pos | 269 | 0 | 0 | 176 and 88 (Gerber X3 not ported) |
| ipcd356 | 46 | 0 | 0 | 44 and 0 |
| gencad | 90 | 0 | 0 | 88 and 0 |
| stats | 91 | 0 | 0 | 86 and 2 (api_kitchen_sink barcode) |
| ipc2581 | 130 | 0 | 0 | 3 RoyalBlue54L-Feather cases differed |
| odb | 129 | 0 | 0 | 120, 12 and 3 |

The RoyalBlue54L-Feather outline-font texts that differed by one unit now match. The likely cause is the hinting that
step 0 merged from font-hinting; this was not traced. api_kitchen_sink's ODB++ cases match with the barcodes and the
knockout text box.

### Gates after the `dev-next` merge (`c4ab849e`)

`compare-lane.sh <exe> merge ipc2581 odb` on the release build of `c4ab849e` (`dev-next` `9685d547` and `8ec3e9ef`
merged; `footprint_bbox.rs` takes `table_bbox` and `target_bbox` from `item_bbox.rs`). Logs
`D:/kelvin/fab-export/compare-merge-*.log`: IPC-2581 130 equal, 0 different, 0 KiCad failed; ODB++ 129, 0, 0. These
are the numbers of round 1. `cli-jobs-compare` on the same build: `pcb export gencad` 23 equal, 0 different; `pcb export
drill` 23 and 0 (`docs/progress/cli-jobs.md`).

### Footprint report and footprint associations

- `PlaceFileExporter::gen_report_data( visibility )` ports `PLACE_FILE_EXPORTER::GenReportData`, which
  `GenFootprintsReport` writes to `<board>.rpt`: the board's upper-left corner (`ComputeBoundingBox( false, true )`),
  then each footprint by `StrNumCmp( reference, true )` with its pads by `StrNumCmp( number, true )`, at board
  coordinates (`m_place_Offset` is zero). `pcb/export/export_footprint_associations.rs::recreate_cmp_file` ports
  `RecreateCmpFile`.
- No `kicad-cli` command writes either file, and the corpus `.cmp` files are Cvpcb's 2008 format. The unit tests
  `footprint_report_of_custom_fields` and `cmp_file_of_custom_fields` check the text for
  `qa/data/pcbnew/custom_fields.kicad_pcb` (a rotated through-hole connector and an SMD resistor), with the expected
  text written from KiCad's code. The report's board corner comes from `compute_bounding_box`, which the plot gates
  check.

### BOM from the board

- `pcb/export/build_bom_from_board.rs::gen_bom_file_from_board` ports `BOARD_EDITOR_CONTROL::GenBOMFileFromBoard`
  (`pcbnew/build_BOM_from_board.cpp`), the CSV of the PCB editor's "Bill of Materials..." action. It skips footprints
  with `FP_EXCLUDE_FROM_BOM`, groups them by the raw value and the FPID, keeps the shown value of the first footprint
  of a group, sorts the references and then the groups by `StrNumCmp( first reference, true )`, and writes the FPID's
  item name. With no footprints it returns `None`, where KiCad shows "Cannot export BOM: there are no footprints on
  the PCB."
- No `kicad-cli` command writes the file. The unit test `bom_of_issue2528` checks the text for
  `qa/data/pcbnew/issue2528.kicad_pcb` (five resistors in four groups and a transistor), with the expected text
  written from KiCad's code.
- Not connected: the action `pcbnew.EditorControl.generateBOM` and its file dialog (app).
- Gate after these ports, on the release build of `6f26eeac` (`compare-lane.sh`, tag `o6`, log
  `D:/kelvin/fab-export/compare-o6-pos.log`): `pos` 269 equal, 0 different, 0 KiCad failed (the `Side` header literal
  moved into the format string). `cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask` on
  `6f26eeac`: 1,331 passed, 0 failed, 2 ignored.

### Gates on the lane head (`e692abcb`, 2026-11-19)

`compare-lane.sh D:/kelvin/fab-export/xtask-o7.exe o7 drill pos ipcd356 gencad stats ipc2581 odb` on the release
build of `e692abcb` (`dev-next` `72dbd027` and `6678ba50` merged). Logs `D:/kelvin/fab-export/compare-o7-*.log`,
totals `compare-o7-summary.txt`. 42 boards; IPC-2581 and ODB++ skip jetson and tinytapeout, as before:

| Command | Equal | Different | KiCad failed |
| --- | --- | --- | --- |
| drill | 317 | 0 | 0 |
| pos | 269 | 0 | 0 |
| ipcd356 | 46 | 0 | 0 |
| gencad | 90 | 0 | 0 |
| stats | 91 | 0 | 0 |
| ipc2581 | 130 | 0 | 0 |
| odb | 129 | 0 | 0 |

Gate 3 (the second comparison): `fab-export-compare` compares each drill tree hole by hole with `fab::compare` after
the byte comparison; it found no difference on any of the 317 drill cases.

### Drill map (`aa76b1bd`)

`pcb/export/gendrill_map.rs` ports `CreateMapFilesSet`, `genDrillMapFile` and `plotDrillMarks`. Both drill writers
call it from `create_drilland_map_files_set` before "Done.", as KiCad does. The map plots with the board-plot
plotters; `pcb/plot/start.rs::new_plotter` creates a dated plotter for both the map and `StartPlotBoard`. The job sets
no page, so the page is KiCad's fallback, A4 in landscape. The map file name is `GENDRILL_WRITER_BASE::getDrillFileName`
without its extension, plus `-drl_map.<ext>`, also for the Gerber drill writer (whose own drill files end in
`-drl.gbr`).

The drill gate has six map cases now: `map-pdf` (the default format), `map-gerberx2-plot` (with the plot origin, which
the Gerber map uses as its offset), `map-ps-separate`, `map-dxf`, `map-dxf-inch`, and `map-svg-gerber` (the Gerber
drill writer). The compare reads a PDF as the dump of its objects (`plot::pdf_text`) and masks the PostScript
`%%CreationDate:` line. Gate 3 rasterizes each Gerber drill map with `kelvin_engine::gerber` at 20 µm and requires 0
differing pixels. The PDF, SVG, PS and DXF maps have no second comparison: the engine has no reader for any of these
formats (lane `views` renders schematics and boards, not plot files), so the byte comparison is their only gate.

Gate on the release build o8 of `aa76b1bd` (`fab-export-oracle drill` ran the 264 new KiCad cases; log
`D:/kelvin/fab-export/compare-o8-drill.log`): drill 581 equal, 0 different, 0 KiCad failed, on 44 boards. Each of the
six map cases is 44 of 44. `fab-compare` on `video` `map-gerberx2-plot` by hand: `function:Drillmap` 0 differing
pixels on a 157,174 × 71,054 raster, 1,720 holes equal.
