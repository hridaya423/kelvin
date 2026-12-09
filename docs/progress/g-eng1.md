# g-eng1 gardening (Pengine-01, Pengine-02, Pengine-04)

Base: v02 head 0d9540b80 (worktree branch t3/g-eng1 from t3/gardening-engine-dedup head). No base merge named.

Baseline on PC (HEAD snapshot): cargo test -p kelvin-engine --lib -- --list = 3522 tests; cargo check --workspace --all-targets exit 0, 174 lines starting "warning".

Pengine-01 on PC: engine list = 3523 (3522 + 1 new property test); cargo te exit 0 (3485 passed, 38 ignored, 1778.59s); cargo xtask comments exit 0; cargo check --workspace --all-targets exit 0 with warning lines identical to baseline (174, diff empty; two earlier background attempts exited 127 with empty logs during a drive-C crunch, foreground rerun passed). Gates: roundtrip byte-identical 767, legacy 351, failed 1 (fakeboard.kicad_pcb NoRootList, the known case; gate exit 1); netlist-compare 0 different in every format, exit 0; drc-compare boards equal 301, different 0, exit 0; erc-compare exit 0.

## Pengine-01 (%g/%e formatters)

Probe (/tmp/fmt_probe.rs, bodies extracted from sources, ~200,000 values incl. specials, precisions 0,1,3,6,9,10,15,16,17,20):
- libeval format_g, sch format_g, pcb format_g, drawing_sheet general_format (p10), sim format_g_precision via -nan wrapper, text_eval printf_g via -nan wrapper, app calculator g vs engine general: 0 mismatches, 0 panics.
- specctra format_g: KEPT. 0 finite mismatches, but old panics on NaN/+-inf (230 panic hits over 23 non-finite values x 10 precisions) where general returns nan/inf strings. Per the merge rule (same result for every input) it stays apart; merging is a one-line follow-up if the orchestrator accepts panic->string on non-finite DSN numbers.
- ltspice format_g9: KEPT. Same: 0 finite mismatches (including the -0.0 -> "0" case handled by its zero check), but old panics on non-finite (23 values) where general returns strings.
- ax cxx_double: KEPT. Differs on finite reachable values: 0.00001234 -> "0.00001234" (exp -5 fixed band) vs %g "1.234e-05"; -0.0 -> "0" vs "-0"; 100000.4 -> "1" (zero-trim at 0 decimals) vs "100000"; NaN/+-inf panic. 97 finite mismatches + 23 panics in probe.
- exponent(v,p) added to plot/fmt.rs with the old %e bodies' exact code (split expect retained), so non-finite panic behaviour of c_exponent/exponent3/format_exponent3/scientific is preserved; ibis double_to_string keeps its nan/inf lines.
- Tests: extended general_matches_printf with C printf pins (%.1g 2.5->2, 3.5->4, %.0g 9.9->1e+01, %.6g 999999.5->1e+06, 100000.4->100000, %.6e-style exponent pins). Added property test general_agrees_with_the_std_formatter_route (50,000 values x 8 precisions vs independent std-format reference).
- Mutations (checked on a standalone rustc copy of fmt.rs): changing `exponent >= precision` to `exponent > precision` in general fails general_matches_printf and the property test; changing {:02} to {:01} in exponent fails general_matches_printf. Code restored (copies only).

## Pengine-02 probe (SHA/CRC/base64), bodies extracted, /tmp/hash_probe.rs

- SHA-1 kiid vs altium: 0 mismatches (lengths 0..300 random + vectors).
- SHA-256 vcs hash256_hex_string vs project/backup sha256_hex: 0 mismatches (0..300 + 100,000 x 'a').
- CRC-32 zip (table) vs jobs/destinations vs sch/wx_image/png_write (bitwise): 0 mismatches (0..500 random); crc32("123456789") = cbf43926 (standard check value).
- Base64 encoders (drawing_sheet encode, sch items, embedded_files, easyedapro pcb): 0 mismatches (lengths 0..200 random).
- Base64 decoders over 200,032 strings (curated bad inputs + random alphabet soup): drawing_sheet vs sch strict: 45,810 differ; drawing_sheet vs vcs/remote (whitespace-skipping): 49,212 differ; sch vs vcs: 95,022 differ. All three decoders KEPT (different bad-input behaviour); rpc decode_base64_payload keeps using the sch strict decoder; oauth pkce keeps its URL alphabet (transform over sch encode).
- Plan: kiid sha1 becomes pub(crate), altium copy + its duplicate test deleted (kiid test already pins the abc vector); backup sha256_hex delegates to vcs; sch/embedded/easyedapro encoders delegate to drawing_sheet::base64::encode (mod becomes pub(crate)); destinations and png_write crc32 delegate to project::zip::crc32.
- Done on PC (P02-only snapshot): cargo check --workspace --all-targets exit 0, warnings identical to baseline (174); cargo te exit 0 (3484 passed, 38 ignored = 3522 listed, i.e. 3523 - 1 deleted duplicate SHA-1 test); cargo xtask comments exit 0; roundtrip 767/351/1, netlist-compare 0 different in every format, drc-compare 301 equal 0 different, erc-compare exit 0.
- Mutations on PC: drawing_sheet base64 alphabet A->B (first char) fails drawing_sheet::tests::a_legacy_pngdata_bitmap_reads_its_hex_bytes_and_writes_them_as_base64_data (exact-text pin; the round-trip unit tests still pass because encode/decode share the alphabet); vcs sha256 K[0] 0x428a2f98->0x428a2f99 fails both sha256 vector tests (project::backup and vcs::sha256). Restored after each.

## Pengine-04 (core command helpers)

- core/mod.rs: pub(super) refused/bad/bad_rows added once; the six refused copies, four bad copies and two bad_rows copies deleted, call sites keep their names and texts (bad_rows call sites renamed from their local bad). project_import_settings also imported refused from project_import, now from core.
- trailing_int: core/pcb_pack copy deleted, uses pcb::footprint_editor::trailing_int. spin_mirror_x/y: sch/transform copies kept (now pub(crate)), copies in sch_label_orientation (swap_vertical/swap_horizontal), sch_back_annotate_nets and cadstar sch_load_nets deleted. via_layer_set: one new pub(crate) copy in pcb/track.rs next to Via::layer_set, copies in pcb_cleanup_tracks, export_gencad_writer, export_hyperlynx deleted. squared_distance: pcb/dimension_geom copy kept (pub(crate)), core/pcb_track copy deleted. is_super_sub_overbar: sch/connectivity/connection copy kept (pub(crate)), core/sch_bus copy deleted.
- Done on PC: cargo check --workspace --all-targets exit 0, warnings identical to baseline (174; two unused imports the compiler flagged in touched files were removed); engine list 3522 (unchanged); cargo te 3483 passed, 1 failed, 38 ignored: parts::stock::tests::stacked_and_derived_stock_pins_are_found_by_number panicked at remove_dir_all (InvalidFilename) under full parallel load; it passed in the P01 and P02 full runs and passes singly on this tree (rerun ok). cargo test -p kelvin-ax exit 0 (85 passed); cargo xtask comments exit 0.
- Mutation on PC: footprint_editor trailing_int base multiplier 10->9 fails both trailing_int tests in core::pcb_pack. Restored.
