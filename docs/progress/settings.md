# Stream: settings

Branch `t3/port-kicad-settings`. Owns `crates/engine/src/settings/`, `xtask/src/settings.rs`, and this file. Build with `CARGO_TARGET_DIR=D:/kelvin/target-settings cargo ... -p kelvin-engine -p xtask -j 4`. A cold test build of the engine takes about 3 minutes.

## State

Done: parameter layer, JSON settings document with migrations, nested settings, colour type, layer identifiers, built-in colour themes, colour settings, every application settings file (12), window and grid settings, BOM presets, layer visibility table, settings directory and manager functions, port of KiCad's tests for colours, nested settings and the colour-theme rewrite check, and an xtask corpus run.

Not done: see "Skipped".

## Gate numbers

| Gate | Result |
| --- | --- |
| KiCad `test_color4d` (8 tests in `color4d.rs`) | pass |
| KiCad `test_nested_settings` (8 cases in `settings/tests.rs`) | pass |
| KiCad `test_settings_manager` `ColorThemeNotRewrittenWhenUnchanged` | pass |
| Built-in themes, written and read back | 2 themes. Default: 246 entries in the source map, 290 colour parameters per theme (181 table rows + 64 gerbview layers + 45 3D user layers, counted from `color_settings.cpp`). Classic: 241 entries in the source map, written through the same 290 parameters. Every colour has the same CSS string after the round trip, and differs from the built-in by at most half a byte in each channel (the file format stores bytes), the second write is byte-identical. |
| Each settings struct, defaults written, read back, written again | 11 JSON settings files plus the colour theme: second write byte-identical |
| `cargo xtask settings`: real files on this machine | 27 files: 3 each of `3d_viewer`, `cvpcb`, `eeschema`, `fpedit`, `kicad`, `pcbnew`, `symbol_editor` and 6 `kicad_common`. 27 load without error, 0 keys lost on re-save. |
| `cargo test -p kelvin-engine -p xtask -j 4` | pass: 63 engine unit tests (27 in `settings`), 12 + 6 + 3 font integration tests, 0 failures |

Where the 27 files come from: `%APPDATA%/kicad/10.0` (8 files, written by KiCad 10.0.8), `qa/data/config/{9.0,9.99,10.0,10.99}` and `qa/tests/config/9.99`. `D:/KiCad` holds no settings file. No colour theme file exists on this machine (the `colors` directory under `%APPDATA%` is empty, the install has no `share/kicad/colors`), so themes are covered by the round-trip tests only. No `gerbview`, `pl_editor` or `pcb_calculator` file exists either.

The run copies each file to `$KELVIN_ORACLE/settings-work/<n>/` and never writes into the real directory.

Reading the output of `cargo xtask settings`:

- The 8 files from `%APPDATA%` (current format) gain no key and change no value on re-save. This checks the parameter inventory, the paths and the defaults against what KiCad 10.0.8 itself writes.
- Files from `qa/` come from KiCad development snapshots. Re-save adds keys that the snapshot did not have yet (for example `export_image.*`, `embed_file_defaults.*`, `remote_symbols.*`). 0 values change, except two in `qa/data/config/9.0/kicad_common.json`: `zoom_correction_factor` `1` becomes `1.0` (same number), and `eeschema_shown_columns` `"0 10 11 12 13"` becomes `"0 11 12 13 14"` (schema 3 to 4 migration, as in KiCad).

## Public API (`kelvin_engine::settings`)

- `params`: `ParamValue` (bool, i32, u32, u64, f32, f64, String, `Value`, `Color4d`, `Point`, `Size`, `Vec`, `BTreeSet`, `BTreeMap`), `Spec`, `Param`, `ParamEnum`, `ParamScaled`, `ParamPath`, `ParamPathList`, `Lambda`, `lambda_json`, `Prefixed`, `Params`, macro `settings_struct!`.
- `json_settings`: `JsonSettings<T>`, `JsonDocument`, `NestedSettings<T>`, `SettingsLoc`, `SettingsError`, `at_mut`, `erase`.
- `color4d`: `Color4d` with every form KiCad has (CSS, hex, HSL, HSV, legacy palette, wx colour names).
- `layer_ids` (constants), `layer_id` (`layer_name`, `lset_name`, `flip_layer`, `board_layer_from_legacy_id`, 3D layer maps), `layer_settings_utils` (visibility names, preset migrations).
- `builtin_color_themes`, `color_settings` (`ColorSettings`, `new_color_settings`, `create_builtin_color_settings`, `color_map_params`, `split_footprint_theme`).
- One module per KiCad settings file. Each has a struct named after the KiCad class, a `*_SCHEMA_VERSION` constant and a `new_*_settings()` constructor that returns `JsonSettings<...>` with the migrations registered: `common_settings`, `kicad_settings`, `cvpcb_settings`, `pcbnew_settings`, `eeschema_settings`, `symbol_editor_settings`, `footprint_editor_settings`, `gerbview_settings`, `eda_3d_viewer_settings`, `pl_editor_settings`, `pcb_calculator_settings`. `app_settings` holds `AppSettingsBase`, `WindowSettings` and the default grid and zoom lists. The other modules embed it as field `base`.
- `grid_settings` (`Grid`), `bom_settings` (`BomField`, `BomPreset`, `BomFmtPreset`).
- `settings_manager`: `SettingsManager` (colour theme registry and loading, `get_color_settings`, `save_color_settings`, `get_previous_version_paths`, `migrate_from_previous_version`), `calculate_user_settings_path(platform, env, include_version, use_env)`, `Platform`, `compare_versions`, `extract_version`.

Writing goes to a directory that the caller passes to `load_from_file(Some(dir))` and `save_to_file(Some(dir), force)`. Nothing in this module reads a global path or writes to KiCad's settings directory by itself.

## Design notes

- Parameter specs own their JSON path as a `String`, so windows with a runtime prefix work (`Prefixed`, `WindowSettings`).
- `settings_struct!` generates the struct, `Default` and the `Params` impl from a list of `param field: Type = spec`. 713 parameters in the 12 files come from one generator that read the C++ declarations. The generator and its overrides are not in the repository. Each module is plain source after generation.
- Float parameters of type `float` store `f64::from(f32)`, as nlohmann does (`0.800000011920929`).
- A parent does not track its nested settings. The caller flushes with `JsonDocument::release_nested_settings` before saving the parent.

## Skipped

| Item | Reason |
| --- | --- |
| `aui_settings.cpp`, wx window layout state, `perspective` and `aui_state` content | wx only. The keys round-trip as opaque strings and JSON. |
| `MigrateFromLegacy` of every settings class | Reads old wxConfig files. Not needed for KiCad 10 files. |
| Common schema 2 to 3 migration (legacy `3Dresolver.cfg`) | Reads a legacy wx file and changes the environment variable table. Registered as a no-op. |
| Common schema 4 to 5 migration | `wxWindow::ToDIP` needs a display. Assumes a scale factor of 1, so only `dip` is dropped. |
| eeschema schema 0 to 1 migration (BOM plugin list from an S-expression string) | Needs `BOM_CFG_PARSER`. Registered as a no-op. The old string stays in `bom.plugins` as it was. |
| fpedit schema 0 to 1 migration (select the `_footprints` theme) | Needs the live theme list. Registered as a no-op. |
| Colour schema 0 to 1: the split of `fpedit` into a second theme | `SettingsManager::register_color_settings` does it after load, from the original file contents. The migrator only removes the `fpedit` key. |
| `PARAM_LAYER_PRESET`, `PARAM_LAYER_PRESET_3D` and `PARAM_VIEWPORT` typed conversion | The values are kept as raw JSON. Nothing in the renderer needs them yet. The V9 layer and named render layer migrations of presets are ported. |
| `GRID::MessageText`, `ToDouble` | Need the units code (`EDA_UNIT_UTILS`). Not part of the settings files. |
| `SETTINGS_MANAGER` project loading, locks, backups, `Prj()` | Project and lock handling belong to the project stream. `ProjectOwnsItsLockBeforeTheChangeIsAnnounced` needs Kiway and is out of scope. |
| Registry of all settings objects in the manager, `ResetToDefaults`, `FlushAndRelease` | The caller owns the `JsonSettings` values. Not needed without UI. |
| `GetColorSettingsPath` creating the `colors` directory on read | The port creates it only when saving. |
| `test_backup_settings`, `test_project_local_settings`, `test_net_settings`, `test_component_class_settings`, `test_remote_provider_settings` | They test project, backup and net classes, not the ported settings layer. |
| `ADVANCED_CFG::m_HyperZoom` | Fixed to the default `false`, so the PCBNEW zoom list applies. |
| Mac `input.zoom_speed` default | The port uses the non-Mac value `1`. |

Deviations that tests could notice:

- `Color4d::from_json` on an unparsable string gives opaque black, as KiCad does.
- The wx colour name table (`WX_COLOUR_NAMES`) is typed from the wxWidgets colour database, not copied from source: no wx source exists under `D:/kelvin/ref`. Only unparsable colour strings that are names reach it.
- A `PARAM_LIST` whose element cannot be read keeps the current value (KiCad throws, and the exception skips the parameter).

## Overlap

`crates/engine/src/libeval` defines its own layer name table (stream libeval). `settings::layer_id` is the port of `layer_id.cpp` and `lset.cpp`. Merge the two when both land.
