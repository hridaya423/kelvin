# Core libraries and engines

Part of [docs/parity.md](../parity.md). Engine-level libraries that every program uses. Geometry, fonts, expressions, board and schematic engines, platform services. 137 rows.

| Feature | KiCad source | Kelvin stream | Oracle | Status |
| --- | --- | --- | --- | --- |
| SHAPE_LINE_CHAIN (polyline with arcs) | libs/kimath/src/geometry/shape_line_chain.cpp | shapes | KiCad QA qa/tests/libs/kimath/geometry/test_shape_line_chain.cpp, qa/tests/libs/kimath/geometry/test_shape_line_chain_collision.cpp | not started |
| SHAPE_ARC | libs/kimath/src/geometry/shape_arc.cpp | shapes | KiCad QA qa/tests/libs/kimath/geometry/test_shape_arc.cpp | not started |
| SHAPE_CIRCLE | libs/kimath/include/geometry/shape_circle.h | shapes | KiCad QA qa/tests/libs/kimath/geometry/test_circle.cpp | not started |
| SHAPE_RECT | libs/kimath/src/geometry/shape_rect.cpp | shapes | KiCad QA qa/tests/libs/kimath/geometry/test_shape_rect_corner.cpp | not started |
| SHAPE_SEGMENT | libs/kimath/src/geometry/shape_segment.cpp | shapes | KiCad QA qa/tests/libs/kimath/geometry/test_segment.cpp | not started |
| SHAPE_SIMPLE | libs/kimath/include/geometry/shape_simple.h | shapes | none (no KiCad test; compare through downstream gates) | not started |
| SHAPE_COMPOUND | libs/kimath/src/geometry/shape_compound.cpp | shapes | KiCad QA qa/tests/libs/kimath/geometry/test_shape_compound_collision.cpp | not started |
| SHAPE_NULL | libs/kimath/include/geometry/shape_null.h | shapes | none (no KiCad test; compare through downstream gates) | not started |
| SHAPE base, shape type and collision dispatch | libs/kimath/src/geometry/shape_collisions.cpp | shapes | none (no KiCad test; compare through downstream gates) | not started |
| SHAPE nearest points | libs/kimath/src/geometry/shape_nearest_points.cpp | shapes | KiCad QA qa/tests/libs/kimath/geometry/test_shape_nearest_points.cpp | not started |
| SHAPE file I/O | libs/kimath/src/geometry/shape_file_io.cpp | shapes | none (no KiCad test; compare through downstream gates) | not started |
| SHAPE index and index list | libs/kimath/include/geometry/shape_index_list.h | shapes | none (no KiCad test; compare through downstream gates) | not started |
| SHAPE_POLY_SET: pure geometry methods (no Clipper) | libs/kimath/src/geometry/shape_poly_set.cpp | shapes | KiCad QA qa/tests/libs/kimath/geometry/test_shape_poly_set.cpp, qa/tests/libs/kimath/geometry/test_shape_poly_set_arcs.cpp, qa/tests/libs/kimath/geometry/test_shape_poly_set_collision.cpp, qa/tests/libs/kimath/geometry/test_shape_poly_set_distance.cpp, qa/tests/libs/kimath/geometry/test_shape_poly_set_iterator.cpp, qa/tests/libs/kimath/geometry/test_shape_poly_set_split_outlines.cpp | not started |
| SHAPE_POLY_SET: Clipper-dependent methods (boolean, inflate, fracture, simplify) | libs/kimath/src/geometry/shape_poly_set.cpp | polyset | KiCad QA qa/tests/libs/kimath/geometry/test_shape_poly_set.cpp | not started |
| Polygon triangulation | libs/kimath/include/geometry/polygon_triangulation.h | shapes | KiCad QA qa/tests/libs/kimath/geometry/test_poly_triangulation.cpp | not started |
| Poly containment index and vertex set | libs/kimath/include/geometry/poly_containment_index.h | shapes | none (no KiCad test; compare through downstream gates) | not started |
| Convex hull | libs/kimath/src/geometry/convex_hull.cpp | shapes | none (no KiCad test; compare through downstream gates) | not started |
| Corner operations: fillet, chamfer, dogbone | libs/kimath/src/geometry/corner_operations.cpp | shapes | KiCad QA qa/tests/libs/kimath/geometry/test_fillet.cpp, qa/tests/libs/kimath/geometry/test_chamfer.cpp, qa/tests/libs/kimath/geometry/test_dogbone.cpp | not started |
| Corner strategy | libs/kimath/include/geometry/corner_strategy.h | shapes | none (no KiCad test; compare through downstream gates) | not started |
| EDA_ANGLE | libs/kimath/src/geometry/eda_angle.cpp | shapes | KiCad QA qa/tests/libs/kimath/geometry/test_eda_angle.cpp | not started |
| Oval and round rectangle geometry | libs/kimath/src/geometry/oval.cpp | shapes | KiCad QA qa/tests/libs/kimath/geometry/test_oval.cpp, qa/tests/libs/kimath/geometry/test_roundrect.cpp | not started |
| Ellipse and ellipse to Bezier | libs/kimath/src/geometry/ellipse.cpp | shapes | KiCad QA qa/tests/libs/kimath/geometry/test_ellipse_to_bezier.cpp | not started |
| Arc chord parameters and approximation | libs/kimath/src/geometry/arc_chord_params.cpp | shapes | KiCad QA qa/tests/libs/kimath/geometry/test_arc_chord_params.cpp | not started |
| Half line, line and segment intersection | libs/kimath/src/geometry/half_line.cpp | shapes | KiCad QA qa/tests/libs/kimath/geometry/test_half_line.cpp | not started |
| Direction 45 | libs/kimath/include/geometry/direction45.h | shapes | none (no KiCad test; compare through downstream gates) | not started |
| Distribute (align and distribute maths) | libs/kimath/src/geometry/distribute.cpp | shapes | KiCad QA qa/tests/libs/kimath/geometry/test_distribute.cpp | not started |
| Geometry and vector utilities | libs/kimath/src/geometry/geometry_utils.cpp | shapes | KiCad QA qa/tests/libs/kimath/geometry/test_vector_utils.cpp | not started |
| Bezier curve approximation | libs/kimath/src/bezier_curves.cpp | shapes | none (compare through render and plot gates) | not started |
| Basic shape to polygon conversion (segment, circle, rect, roundrect, arc to polygon) | libs/kimath/src/convert_basic_shapes_to_polygon.cpp | shapes | none (compare through zone fill and DRC gates) | not started |
| Trigonometry helpers (`trigo`) | libs/kimath/src/trigo.cpp | shapes | KiCad QA qa/tests/libs/kimath/math/test_util.cpp | not started |
| Transform (2D affine) | libs/kimath/src/transform.cpp | shapes | none | not started |
| Math types: VECTOR2, VECTOR3, BOX2, MATRIX3x3 | libs/kimath/include/math/ | shapes | KiCad QA qa/tests/libs/kimath/math/test_vector2.cpp, test_vector3.cpp, test_box2.cpp, test_matrix3x3.cpp | not started |
| MD5 hash | libs/kimath/src/md5_hash.cpp | unassigned | none | not started |
| Clipper2 polygon library (thirdparty) used by SHAPE_POLY_SET | thirdparty/clipper2/ | clipper | zero mismatches against C++ Clipper2 | not started |
| Stroke font (Newstroke) and glyph decomposition | common/font/stroke_font.cpp, common/newstroke_font.cpp | font | kicad-cli pcb export svg / gerbers (stroke coordinates) | not started |
| Outline (TrueType and OpenType) font and outline decomposer | common/font/outline_font.cpp, outline_decomposer.cpp | font | kicad-cli pcb export svg / pdf (text outlines) | not started |
| Font lookup and fontconfig | common/font/font.cpp, fontconfig.cpp | font | none | not started |
| Text attributes, justification, mirroring, bold, italic, knockout | common/font/text_attributes.cpp, common/eda_text.cpp | font | kicad-cli pcb export svg | not started |
| Markup parser (superscript, subscript, overbar) | common/markup_parser.cpp | font | KiCad QA qa/tests/common/test_markup_parser.cpp | not started |
| Text variables and expansion (`${VAR}`, `@{expr}`, sheet and project variables) | common/string_utils.cpp, common/project.cpp, common/text_eval/ | unassigned | KiCad QA qa/tests/common/test_expand_text_vars.cpp, qa/tests/common/text_eval | not started |
| Stroke params and line styles (dashed, dotted, dash-dot) | common/stroke_params.cpp | pcb-scene, sch-scene | KiCad QA qa/tests/common/test_dashed_line.cpp | not started |
| Unit handling and formatting (mm, in, mils, polar coordinates) | common/eda_units.cpp | engine-core | KiCad QA qa/tests/common/test_format_units.cpp | not started |
| Expression compiler (grammar, tokenizer, evaluator, numeric evaluator) | common/libeval/numeric_evaluator.cpp, common/libeval/grammar.lemon | libeval | KiCad QA qa/tests/common/libeval, qa/tests/pcbnew/test_libeval_compiler.cpp | not started |
| PCB expression evaluator (properties, units, comparison, `A.`/`B.` items) | pcbnew/pcbexpr_evaluator.cpp | drc | kicad-cli pcb drc with custom rules | not started |
| DRC rule function `existsOnLayer('x')` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `isPlated()` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `insideCourtyard('x') (deprecated)` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `insideFrontCourtyard('x') (deprecated)` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `insideBackCourtyard('x') (deprecated)` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `intersectsCourtyard('x')` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `intersectsFrontCourtyard('x')` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `intersectsBackCourtyard('x')` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `insideArea('x') (deprecated)` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `intersectsArea('x')` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `intersectsKeepout('x')` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `enclosedByArea('x')` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `isMicroVia()` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `isBlindVia()` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `isBuriedVia()` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `isBlindBuriedVia()` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `memberOf('x') (deprecated)` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `memberOfGroup('x')` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `memberOfFootprint('x')` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `memberOfSheet('x')` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `memberOfSheetOrChildren('x')` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `fromTo('x','y')` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `isCoupledDiffPair()` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `inDiffPair('x')` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `getField('x')` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `hasNetclass('x')` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `hasExactNetclass('x')` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| DRC rule function `hasComponentClass('x')` | pcbnew/pcbexpr_functions.cpp | drc | kicad-cli pcb drc with a rule that calls it | not started |
| Schematic expression evaluation (net name expressions) | eeschema/ (`schematic_expr`, expression net names) | unassigned | KiCad QA qa/tests/eeschema/test_issue24044_expression_net_names.cpp | not started |
| Board model: layers, layer sets, layer ids, layer pairs, stackup | pcbnew/board.cpp, common/layer_id.cpp, pcbnew/layer_pairs.cpp, pcbnew/board_stackup_manager/ | pcb-io | KiCad QA qa/tests/pcbnew/test_lset.cpp, test_save_load.cpp | not started |
| Board design settings (clearances, via and track sizes, mask and paste, text defaults, tuning) | pcbnew/board_design_settings.cpp | pcb-io | KiCad QA qa/tests/pcbnew/test_board_design_settings.cpp | not started |
| Net info, net list, net classes, component classes, net chains | pcbnew/netinfo_item.cpp, netinfo_list.cpp, common/netclass.cpp, common/project/component_class_settings.cpp | pcb-io | KiCad QA qa/tests/pcbnew/test_component_classes.cpp, qa/tests/pcbnew/net_chains | not started |
| Padstack model (per-layer shapes, drills, backdrill, post-machining, tenting, covering, plugging) | pcbnew/padstack.cpp | pcb-io | KiCad QA qa/tests/pcbnew/test_backdrill_properties.cpp, test_pad_tenting.cpp | not started |
| Item collectors and hit testing (`GENERAL_COLLECTOR`, selection filter) | pcbnew/collectors.cpp, pcbnew/tools/pcb_selection.cpp | pcb-edit | KiCad QA qa/tests/common/test_collector.cpp | not started |
| Undo and redo with BOARD_COMMIT (add, remove, modify) | pcbnew/board_commit.cpp, pcbnew/undo_redo.cpp, common/commit.cpp | engine-core | KiCad QA qa/tests/pcbnew/test_board_commit.cpp, qa/tests/common/test_commit.cpp | not started |
| Connectivity algorithm (clusters, nets, dangling, ratsnest) | pcbnew/connectivity/connectivity_algo.cpp, connectivity_data.cpp, connectivity_items.cpp | connectivity | kicad-cli pcb drc (unconnected_items, shorting_items) | not started |
| Ratsnest and local ratsnest | pcbnew/ratsnest/ | connectivity | kicad-cli pcb drc (unconnected_items) | not started |
| Zone filler (clearance, thermal reliefs, islands, priorities, hatching, knockouts) | pcbnew/zone_filler.cpp | zones | stored fills in corpus boards; KiCad QA qa/tests/pcbnew/test_zone_filler.cpp | not started |
| Teardrops | pcbnew/teardrop/ | zones | KiCad QA qa/tests/pcbnew/test_teardrop_shorts.cpp, test_teardrop_uuid.cpp | not started |
| Pad flashing, numbering, swap and size setters | pcbnew/pad.cpp, pad_utils.cpp | pcb-io | KiCad QA qa/tests/pcbnew/test_pad_flashing.cpp, test_pad_numbering.cpp, test_pad_swap_positions.cpp | not started |
| Footprint model: courtyard index, rescue layer, import reconciler | pcbnew/footprint.cpp, footprint_courtyard_index.cpp, footprint_import_reconciler.cpp | pcb-io | KiCad QA qa/tests/pcbnew/test_footprint.cpp, test_footprint_import_reconciler.cpp | not started |
| Footprint library adapter, library tree and info | pcbnew/footprint_library_adapter.cpp, footprint_info_impl.cpp, footprint_libraries_utils.cpp | editors | KiCad QA qa/tests/pcbnew/test_footprint_library_adapter.cpp | not started |
| PCB origin transforms and coordinate display | pcbnew/pcb_origin_transforms.cpp, common/origin_transforms.cpp | canvas | none | not started |
| Length and delay calculation (tuning profiles, propagation delay) | pcbnew/length_delay_calculation/, common/project/tuning_profiles.cpp | router | kicad-cli pcb drc (length_out_of_range, skew_out_of_range) | not started |
| Board painter (layer colours, item drawing rules, zone and pad display) | pcbnew/pcb_painter.cpp, common/render_settings.cpp | pcb-scene | kicad-cli pcb export svg (by eye) | not started |
| From-to cache and topology match (multichannel) | pcbnew/connectivity/from_to_cache.cpp, topo_match.cpp | unassigned | none | not started |
| Zone utilities: merge, outline fix, undo helpers | pcbnew/zone_utils.cpp, zones_functions_for_undo_redo.cpp, edit_zone_helpers.cpp | unassigned | KiCad QA qa/tests/pcbnew/test_zone.cpp | not started |
| Track and graphics cleanup (`TRACKS_CLEANER`, `GRAPHICS_CLEANER`) | pcbnew/tracks_cleaner.cpp, graphics_cleaner.cpp, cleanup_item.cpp | unassigned | KiCad QA qa/tests/pcbnew/test_tracks_cleaner.cpp | not started |
| Board outline repair and shape fixing | pcbnew/fix_board_shape.cpp, pcbnew/convert_shape_list_to_polygon.cpp | unassigned | KiCad QA qa/tests/pcbnew/test_connect_board_shapes.cpp | not started |
| Array number providers and array options | pcbnew/array_pad_number_provider.cpp, common/array_options.cpp | unassigned | KiCad QA qa/tests/pcbnew/test_array_pad_name_provider.cpp, qa/tests/common/test_array_options.cpp | not started |
| Design variants (default variant, per-variant DNP and fields) | eeschema/schematic_settings.cpp, pcbnew/board.cpp | unassigned | KiCad QA qa/tests/pcbnew/test_variant.cpp; kicad-cli --variant | not started |
| Board print (printer output) | pcbnew/pcbnew_printout.cpp | unassigned | none | not started |
| Cross-probing between schematic and board | pcbnew/cross-probing.cpp, eeschema/cross-probing.cpp | unassigned | none | not started |
| Property manager: `PROPERTY_MANAGER`, inspectable items, property holders | common/inspectable.cpp, include/properties/ | unassigned | KiCad QA qa/tests/common/test_property.cpp, test_property_holder.cpp | not started |
| Pad stack, board item index and item list helpers (`BOARD_ITEM` containers, group save and load) | pcbnew/board_item.cpp, pcbnew/pcb_group.cpp | pcb-io | KiCad QA qa/tests/pcbnew/test_board_item_index.cpp, test_group_load_save.cpp | not started |
| Connection graph (nets, buses, labels, sheet pins, power symbols, net names, drivers) | eeschema/connection_graph.cpp, sch_connection.cpp | sch-connectivity | kicad-cli sch export netlist; KiCad QA qa/tests/eeschema/test_connectivity_algo.cpp, test_resolve_drivers.cpp | not started |
| Hierarchy: sheet paths, sheet lists, instances, multi top-level sheets | eeschema/sch_sheet_path.cpp, sch_sheet.cpp, schematic.cpp | sch-io | KiCad QA qa/tests/eeschema/test_sch_sheet_path.cpp, test_sch_sheet_list.cpp, test_multi_top_level_sheets.cpp | not started |
| Annotation (reference list, unit handling, annotate by sheet order and position) | eeschema/annotate.cpp, sch_reference_list.cpp, refdes_tracker.cpp | sch-edit | KiCad QA qa/tests/eeschema/test_sch_reference_list.cpp | not started |
| Schematic undo and redo with SCH_COMMIT | eeschema/sch_commit.cpp, schematic_undo_redo.cpp | engine-core | KiCad QA qa/tests/eeschema/test_sch_commit.cpp | not started |
| Schematic painter (symbols, wires, labels, pins, selection, ERC markers) | eeschema/sch_painter.cpp, sch_render_settings.cpp | sch-scene | kicad-cli sch export svg (by eye) | not started |
| Pin layout cache, pin numbers and stacked pin handling | eeschema/pin_layout_cache.cpp, pin_numbers.cpp, multiline_pin_text.cpp | sch-io | KiCad QA qa/tests/eeschema/test_pin_numbers.cpp, test_pin_stacked_layout.cpp | not started |
| Derived symbols and body styles (De Morgan) | eeschema/lib_symbol.cpp | sch-io | KiCad QA qa/tests/eeschema/test_lib_part.cpp | not started |
| Symbol library manager, tree adapter and import manager | eeschema/symbol_library_manager.cpp, symbol_import_manager.cpp, symbol_tree_model_adapter.cpp | editors | KiCad QA qa/tests/eeschema/test_symbol_library_manager.cpp | not started |
| Symbol checker | eeschema/symbol_checker.cpp | editors | none | not started |
| Project rescue of cached symbols | eeschema/project_rescue.cpp | unassigned | none | not started |
| Autoplace fields | eeschema/autoplace_fields.cpp | unassigned | KiCad QA qa/tests/eeschema/test_autoplace_fields.cpp | not started |
| Remote symbol download and import | eeschema/remote_symbol_download_manager.cpp, remote_symbol_import_job.cpp | unassigned | KiCad QA qa/tests/eeschema/test_remote_symbol_import.cpp | not started |
| Net navigator | eeschema/net_navigator.cpp | unassigned | none | not started |
| Field data model (symbol fields table, library fields table, field templates) | eeschema/fields_data_model.cpp, lib_fields_data_model.cpp, common/template_fieldnames.cpp | unassigned | KiCad QA qa/tests/common/test_template_fieldnames.cpp | not started |
| Schematic settings and ERC settings storage | eeschema/schematic_settings.cpp, eeschema/erc/erc_settings.cpp | project-io | kicad-cli sch erc | not started |
| Junction placement helpers and bus-wire-junction logic | eeschema/junction_helpers.cpp, bus-wire-junction.cpp | sch-edit | KiCad QA qa/tests/eeschema/test_junction_helpers.cpp, test_junction_place.cpp | not started |
| Schematic clipboard (copy, paste, paste special, sheet copy) | eeschema/tools/sch_edit_tool.cpp (clipboard) | unassigned | KiCad QA qa/tests/eeschema/test_schematic_clipboard_export.cpp | not started |
| Settings manager (load, save, migrate, backup of JSON settings) | common/settings/settings_manager.cpp | unassigned | KiCad QA qa/tests/common/test_settings_manager.cpp | not started |
| Path and environment variable resolution (`${KIPRJMOD}`, `${KICAD10_3DMODEL_DIR}`) | common/env_paths.cpp, common/filename_resolver.cpp, common/paths.cpp | project-io | KiCad QA qa/tests/common/test_env_paths.cpp, test_filename_resolver.cpp | not started |
| Library identifiers (`LIB_ID`) | common/lib_id.cpp | pcb-io, sch-io | KiCad QA qa/tests/common/test_lib_id.cpp | not started |
| Item identifiers (`KIID`) | common/kiid.cpp | pcb-io, sch-io | KiCad QA qa/tests/common/test_kiid.cpp | done |
| String utilities (UTF-8, natural compare, escaping, name validators) | common/string_utils.cpp, common/validators.cpp | pcb-io, sch-io | KiCad QA qa/tests/common/test_string_utils.cpp, test_utf8.cpp, test_netname_validator.cpp | not started |
| Page info, paper sizes and title block | common/page_info.cpp, common/title_block.cpp | pcb-io, sch-io | KiCad QA qa/tests/common/test_title_block.cpp | not started |
| Atomic save and file lock | common/gestfich.cpp, common/history_lock.cpp | unassigned | KiCad QA qa/tests/common/test_atomic_save.cpp, test_lockfile.cpp | not started |
| Embedded file compression | common/embedded_files.cpp | unassigned | KiCad QA qa/tests/common/test_embedded_file_compress.cpp | not started |
| Project archiver (zip of project files) | common/project/project_archiver.cpp | unassigned | KiCad QA qa/tests/common/test_project_archiver.cpp | not started |
| Local history (autosave snapshots, restore) | common/local_history.cpp | unassigned | KiCad QA qa/tests/common/test_local_history_autosave_walk.cpp | not started |
| Git integration core (libgit2 backend, status, commit, branches, push, pull, clone, revert, resolve conflicts) | common/git/ | unassigned | KiCad QA qa/tests/common/git | not started |
| Background jobs, thread pool, notifications manager | common/background_jobs_monitor.cpp, thread_pool.cpp, notifications_manager.cpp | shell | none | not started |
| Embedded kiface / kiway plugin architecture (frames talk through KIWAY) | common/kiway.cpp, kiface_base.cpp | unassigned | none | not started |
| Tool framework (tool manager, tool events, action manager, coroutines) | common/tool/, include/tool/ | engine-core | KiCad QA qa/tests/common/test_action_manager.cpp, test_tool_dispatcher.cpp | not started |
| Rendering abstraction (GAL, view, painter, layer items, overlays) | common/gal/, common/view/ | canvas | none (replaced by wgpu renderer; judged by PNG) | not started |
| Grid helper and snapping (magnetic snapping, constraints) | pcbnew/tools/pcb_grid_helper.cpp, eeschema/tools/ee_grid_helper.cpp, common/tool/grid_helper.cpp | canvas | KiCad QA qa/tests/pcbnew/test_pcb_grid_helper.cpp, qa/tests/common/test_grid_helper.cpp | not started |
| Router: PNS world, node, items, solid, line, segment, via, arc, joint, index | pcbnew/router/pns_node.cpp, pns_item.cpp, pns_line.cpp, pns_solid.cpp, pns_via.cpp, pns_joint.cpp, pns_index.h | router | KiCad QA qa/tests/pcbnew/router, test_pns_basics.cpp | not started |
| Router: shove, walkaround, optimiser, mouse trail tracer, line placer, meander placer | pcbnew/router/pns_shove.cpp, pns_walkaround.cpp, pns_optimizer.cpp, pns_line_placer.cpp, pns_meander_placer.cpp | router | KiCad QA qa/tests/pcbnew/router | not started |
| Router: differential pairs (placer, gateway, meanders, skew) | pcbnew/router/pns_diff_pair.cpp, pns_diff_pair_placer.cpp, pns_meander_skew_placer.cpp | router | KiCad QA qa/tests/pcbnew/test_pns_diff_pair_tuning_width.cpp | not started |
| Router: length tuning (single track, differential pair, skew) | pcbnew/router/pns_meander_placer.cpp, pns_meander_skew_placer.cpp | router | KiCad QA qa/tests/pcbnew/test_pns_tuning_path_through_pad.cpp, test_meander_corner_radius.cpp | not started |
| Router: batch autoroute entry (`Autoroute`) | pcbnew/router/router_tool.cpp | router | none | not started |
