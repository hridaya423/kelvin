# slop-a: dup-fn lane

Base: v02 merge commit 10e46f52c on branch t3/slop-a (from t3/gardening-slop-a-dup-fn).
Task: work through every pair in xtask/checks/dup-fn.txt (213). Merge only when both bodies
give the same result for every input with the same side effects and types (ruling O6).
Owner in the lower crate / shared module, keeps KiCad name and port line where a copy is a port.

## Baseline (PC, before first change)

cargo check --workspace --all-targets: pass. dup-fn: 0 problems. comments: 0 forbidden.
roundtrip: byte-identical 767, legacy format 351, failed 1 (the known one; gate exits 1, so the
chained netlist-compare did not run in that chain). netlist-compare run separately on the same
unedited PC checkout: different 0 in every format (cadstar/pads/allegro/spice/spicemodel/pythonbom
shown; kicad failed only on the known unreadable schematics).

## After (first post-change run, PC)

dup-fn: 0 problems. comments: 0 forbidden in 0 files. roundtrip: byte-identical 767, legacy
format 351, failed 1 (same as baseline). netlist-compare: different 0 in all 9 formats (same as
baseline). First attempt also caught two bad merges (style_of across the two LineStyle types;
sch token owners), both fixed and reverted above.
cargo check --workspace --all-targets: pass (rerun). erc-compare: equal 360, equal apart from
KiCad's pointer order 61, different 0, known different 1 (own ledger row), kelvin failed 0.
drc-compare: boards equal 301, different 0.
cargo te (engine lib): 3304 passed, 0 failed, 30 ignored. cargo ti (engine+app integration):
pass. cargo test -p kelvin-app: 1494 passed, 3 failed, 51 ignored; the 3 failures
(agentbar proposal settle, autosave killed-session restore, attach wire hello) are Windows
file-in-use flakes in remove_dir_all/watch setup, outside every file this lane touched; all 3
pass on a rerun of just those tests (3 passed). Test counts after (--list): engine 3469,
render 152, api 27, app 1574. No test file changed (diff has no test-code change), so the
counts equal the baseline by construction.

## Merged

| Pair(s) | Owner | Copies deleted |
|---|---|---|
| api document_is_open / validate_document | api pcb::info::validate_document | geometry.rs copy |
| app dialogs offset x3, changed x2 | offset_item.rs (pub(super)) | move_exact, position_relative copies |
| app style_token / engine sch line_style_token / legacy line_style_token | engine sch::write::line_style_token (re-exported as sch::line_style_token) | app, kicad_legacy copies. Note: pcb::shape::LineStyle::token is a different type's method and stays as it was |
| app orientation_token / engine orientation_name | engine symbol_edit::draw::orientation_name (widened to pub) | app copy |
| app shape_token / engine pin_shape_name / pin_shape_token | engine sch::lib_write::pin_shape_token | app copy, library/symbol copy |
| engine pin_type_name / pin_type_token | engine sch::lib_write::pin_type_token | library/symbol copy (draw already delegates) |
| app pad_table numbers / pin_table numbers | pin_table::collect_numbers helper | both method bodies delegate |
| shell canvas / stage index_of | View::canvas (shell/mod.rs) | stage::index_of + its 7 call sites |
| viewer3d read x2 | parts::read (pub(super)) | studio copy |
| engine style_of x2 | KEPT (see below): pcb_table_edit works on pcb::shape::LineStyle, sch_table_edit on sch::common::LineStyle; a first merge attempt failed to compile on exactly that, reverted |
| engine reports x2 | project::reports (pub(crate)) | project_pcm copy |
| engine rotate_ccw x3 | sch::label::rotate_ccw (new pub fn by SpinStyle) | back_annotate, cadstar, easyeda copies |
| engine symbol_rows / symbol_list | sch_fields::symbol_list (pub(crate)) | sch_cvpcb copy |
| engine line_style x2 (sch_draw / symbol_edit draw) | sch_draw::line_style (pub(crate)) | symbol_edit copy |
| normalize90 x3 (engine, render gerber, render track) | engine sch_label_orientation::normalize90 (pub) | render copies |
| engine json_empty / is_empty | http_lib::connection::json_empty (pub(crate)) | legacy copy |
| cadstar hierarchy_node_index / pinnum | hierarchy_node_index (same file) | pinnum delegates |
| stable_sort_by_less / render sort_by_less | engine geom::stl_sort::stable_sort_by_less (pub) | cadstar, render copies |
| easyeda / easyedapro add_hidden_user_field | easyeda::pcb_parser (pub(crate)) | easyedapro copy |
| kiid increment / increment_kiid | Kiid::increment method | sch::common free fn |
| is_copper_layer_lower_than x2 | pcb::track::is_copper_layer_lower_than | gendrill copy |
| attribute_index / attrib_value, unconnected_index / unconnected_mode_value | properties::acc_pcb (pub(crate)) | pad_compare copies |
| conditionally_flashed Pad / Via | Padstack::conditionally_flashed (pad_geom) | Pad and Via methods delegate |
| clamp x2 | zone_fill::spokes::clamp (pub(crate)) | brditems copy |
| acc_shape / acc_table pcb_style_from, sch_style_from, sch_style_value/sch_style | acc_table (pub(crate)) | acc_shape copies |
| pin_root bbox / bounding_box | bounding_box::pin_root (pub) | bbox copy |
| is_operating_point / is_label_operating_point | erc::label_text::is_operating_point (pub, re-exported) | plot::resolve copy |
| clipper minkowski union / mod union_subjects | clipper::union_subjects | minkowski private copy |
| api connected_item / xtask connected_item | api pcb::connected_item (pub, re-exported) | xtask copy |
| engine png chunk / xtask chunk | engine wx_image chunk (pub via wx_image re-export) | xtask copy |
| xtask quote_end / past_quote | comments::quote_end (pub(crate)) | test_bar copy |
| xtask listed_sources x3 | dup_fn::listed_sources (pub(crate)) | dead_pub, swallow copies |

## Kept, with reason (line stays in dup-fn.txt with the reason after the tab)

- All clipper <-> clipper_oracle pairs (and the intra-oracle minkowski union / union_subjects pair):
  clipper_oracle is the independent twin the kernel-diff gate compares against; decisions.md
  (engine rulings) keeps the oracle while kernel-diff is a gate. Merging would destroy the oracle.
- app chip (net_inspector vs search_pane): key parameter types differ (`&'static str` vs `String`).
- engine style_of (pcb_table_edit vs sch_table_edit): parameter and return types differ
  (`pcb::shape::LineStyle` vs `sch::common::LineStyle`, two distinct enums).
- engine wire_style_from vs render line_style: parameter types differ (`i32` vs `i64`).
- acc_sch_symbol set_item_body_style vs set_item_unit: set different fields (body_style vs unit).
- lib_symbol set_body_style / set_unit / set_uuid: set different fields, parameter types differ.
- xref of_sheet vs of_symbol: parameter types differ (Sheet vs Symbol).
- variants get/set vs base_attribute/set_base_attribute: receiver types differ (Variant vs Symbol,
  which hold their base attributes separately; Symbol has no base Variant field).
- body_style_description (SymbolView snapshot) vs get_body_style_description (LibSymbol):
  different receiver types; SymbolView copies the symbol fields, does not wrap it.
- commit_placement: methods on DpMeanderPlacer vs MeanderPlacer, distinct KiCad placer classes.
- shape_collisions collide_lcb_segment vs collide_segment_segment: receiver types differ
  (`&dyn LineChainBase` vs `&ShapeSegment`); ShapeSegment has no LineChainBase impl.
- stl_sort vs std_sort guess_median/med3: comparator bounds differ (`&mut impl FnMut` vs
  `&impl Fn`); the two sort_by APIs also differ (`T: Clone` in geom only).
