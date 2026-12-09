# g-rest4 — Prest-13: one engine owner for production helpers copied across crates

Done. Commit: garden Prest-13 (this file's commit). 20 code files changed, 45 insertions, 158 deletions, plus this progress file.

Merge decisions (both bodies read in full; merged only when both give the same result for every input):

- `srgb_to_linear` (f32): MERGED. Owner `kelvin_engine::pcb::export::step::component::srgb_to_linear` (engine copy made pub; body identical to the render presets copy). Render `color_space::convert_srgb_to_linear` (Vec3) KEPT APART: it multiplies by reciprocal constants (0.07739938, 0.9478673) instead of dividing by 12.92 and 1.055. Throwaway f32 sweep over 1267 inputs (0, 1, negatives, NaN, inf, the 0.04045 knee and neighbours, i/255 for i in 0..256, i/1000 for i in 0..1000; script `/tmp/prest13_sweep.py` on the Mac, not committed) found 1074 differing results between the scalar and Vec3 forms, including 1.0 -> 1.0 vs 0.99999988.
- `spin_rotate`: MERGED. Owner `kelvin_engine::sch::bounding_box::spin_rotate` (made pub; bodies identical). Render copy in sch/text.rs deleted.
- `is_operating_point`: MERGED. Owner `kelvin_engine::sch::erc::is_operating_point` (engine erc/label_text copy made pub, re-exported from erc/mod.rs; bodies verbatim). Render copy in sch/context.rs deleted.
- `flip_h`/`flip_v` (HAlign/VAlign values): MERGED. Owner `kelvin_engine::sch::common::{flip_h, flip_v}`, new pub fns next to the enum definitions. `sch::common` HAlign has exactly Left/Center/Right and VAlign exactly Top/Center/Bottom, so the easyedapro wildcard copy (`other => other`), the exhaustive altium and render copies, and the `&mut EdaText` copies in core/symbol_edit/items.rs (whose bodies only map the alignment) all agree on every input. Deleted: render sch/symbols.rs, import/easyedapro/sch_parser.rs, import/altium/sch_helpers.rs (plus its test import in tests_sch.rs), and the items.rs `&mut` pair (call sites now assign through the owner). sch/transform.rs `flip_h_justify` stays as the named wrapper; its body now delegates one line to the owner.
- `pin_draw_orient`: MERGED inside engine. Owner `crate::sch::bounding_box::pin_draw_orient` (already pub). The sch/plot/pin.rs copy differs only in match-arm order, and both sides call a `transform_coordinate` with the identical body (connectivity::items vs plot mod). plot/pin.rs now imports the owner; sch/bbox.rs import path updated.
- `type_name` (serde_json::Value): MERGED. Owner `kelvin_engine::import::easyedapro::json::type_name` (already pub). All four bodies are identical, including the easyedapro copy the package listed under "others stay": read in full it takes `&Value` with the same mapping, so it is the owner, not a fifth copy. Deleted copies: api plugin/manifest.rs, engine json_schema/build.rs, engine http_lib/connection.rs. Every other `type_name` (plugins reference, item_properties ValueKind, footprint_checks, expr resolver, geom shape, pcb page, pcb_snap/layers type_names) names a different thing and is untouched.

Verify (PC, lane g-rest4; baseline measured on the unmodified tree, then the same after):

- `cargo check --workspace --all-targets`: OK before (4m43s) and after.
- Test counts (`cargo test -p <crate> -- --list | grep -c ': test$'`): kelvin-engine 3472 before and after; kelvin-render 152 before and after; kelvin-api 27 before and after. No test deleted, kept or strengthened (only an import path changed in import/altium/tests_sch.rs), so no mutation line applies.
- `cargo te`: after ok, 3304 passed, 0 failed, 30 ignored.
- `cargo test -p kelvin-render`: after ok, 149 passed + 1 passed, 0 failed, 2 ignored.
- `cargo test -p kelvin-api`: after ok, 21 passed + 5 passed, 0 failed, 1 ignored.
- `cargo xtask comments`: 0 forbidden in 0 files, before and after.
- `cargo xtask roundtrip`: byte-identical 767, legacy 351, failed 1 (fakeboard NoRootList, the known case), before and after.
- `cargo xtask erc-compare`: exit 0 before and after; known-different file 2 lines both times; pointer-order list 398 lines both times.
- `cargo xtask render3d-compare`: 60 pictures, 60 within 2% coverage, largest colour difference 3.0, 0 failed, before and after.
- `cargo xtask import-compare altium`: equal 12 of 14, exit 1, before and after.
- `cargo xtask import-compare easyedapro`: no such format slug (exit 1, "no ported importer for format 'easyedapro'") before; the real slug is `easyedajlcedapro`, which gives equal 13 of 18, exit 1, before and after.

Notes: the first baseline build hit the transient 0xc0000142 rustc failure and was rerun (per the task instruction). PC build dir `C:/kelvin-build/target-v02-g-rest4` deleted at the end of the lane.
