# actions stream

Branch `t3/generate-kicad-actions`. Owns `crates/engine/src/action/`, `xtask/src/actions.rs`, this file.
Build: `CARGO_TARGET_DIR=D:/kelvin/target-actions cargo test -j 4 -p kelvin-engine -p xtask`.
Refresh the table: `CARGO_TARGET_DIR=D:/kelvin/target-actions cargo run -j 4 -p xtask -- gen-actions` (the `cargo xtask` alias does the same).

## Status: done

The gate passes. Nothing remains inside the stream scope.

## Gate numbers

| Check | Result |
| --- | --- |
| Rows per source file | common 189, pcbnew 353, eeschema 226, gerbview 32, plEditor 10, kicad manager 26, 3D viewer 41, cvpcb 16 |
| Total rows | 893 (the brief says 892, see below) |
| Unresolved hotkey expressions | 0 (the generator panics on one) |
| Default hotkeys that survive name then code | all 251 default keys and 9 macOS keys (test `every_default_hotkey_survives_the_name_round_trip`) |
| User hotkey file round trip | write then read gives equal values, for the full table and for edited keys |
| `cargo test -p kelvin-engine -p xtask -j 4` | 51 engine tests and 2 xtask tests pass, 0 fail |
| Field totals against the source | `DefaultHotkey` 260 calls = 251 + 9 macOS rows; `FriendlyName` 832 = 830 rows + 2 macOS rows; `Tooltip` 580 = 578 + 2; `Icon` 654; `Parameter` 211; `Group` 32; `UIId` 5; `ToolbarState` 158; `Flags` 256; `LegacyHotkeyName` 173; `MenuText` 2. Each equals the table. |

## Why 893, not 892

`parity.md` counts 40 actions in `eda_3d_actions.cpp`. The file defines 41. The parity parser did not match two definitions that have a stray space:

- `TOOL_ACTION EDA_3D_ACTIONS:: reloadBoard(` (a space after `::`). The parity tables have no row for it.
- `.FriendlyName ( _( "Home View" ) )` (a space before the parenthesis). The parity text treats this row as unlabelled.

Consequence: 63 rows have no label (the parity text says 64). Every `TOOL_ACTION_ARGS()` in the eight files is one row. The `.Name(` count in the eight files is also 893.

## Decisions

- Default value = the non-macOS branch of every `#if __WXMAC__ / __APPLE__ / __WXOSX_MAC__ ... #else ... #endif`. The macOS value sits in `default_hotkey_mac`, `friendly_name_mac`, `tooltip_mac`. The 11 blocks in the source cover only those three fields; the generator panics on any other platform branch.
- `Action::get_default_hot_key`, `get_friendly_name` and the tooltip pick the macOS value with `cfg!(target_os = "macos")`. This matches KiCad, which decides at compile time. The key names do the same (`Cmd+`, `Option+` on macOS).
- WXK key values come from wxWidgets 3.2 `defs.h`, written from memory: no wx header exists under `D:/kelvin/ref`. The values in `WXK_NAMES` (F1 = 340, PAGEUP = 366, HOME = 313, and so on) are the public wx values. A wx upgrade does not change them.
- `Description` and `DefaultHotkeyAlt` have no use in the eight files. The generator and the struct support them, so the fields exist and stay empty.
- `Parameter` keeps the template type (`parameter_type`) and the expression text (`parameter`), whitespace collapsed.
- `Group` resolves to the group name `pcbnew.Control.DirectLayerActions`. The generator checks that the name occurs in `pcb_actions.cpp`.
- `ADVANCED_CFG::m_ExtraZoneDisplayModes` defaults to false in `common/advanced_config.cpp:242`. The store therefore always skips `pcbnew.Control.zoneDisplayOutlines` and `pcbnew.Control.zoneDisplayTesselation`.
- `PATHS::GetUserSettingsPath()` is an application path. The file functions take the full path from the caller.
- `ACTION_MANAGER::RunHotKey` (shift fallback, tool-stack priority) and `UpdateHotKeys` belong to `engine-core`. This stream has `find_by_hot_key` only.

## KiCad behaviour that is surprising and kept

- A user hotkey line with an empty primary key and a set secondary key (`name<TAB><TAB>Alt+X`) reads back as primary `Alt+X`, secondary none. `wxStringTokenizer` with a tab delimiter skips empty fields. The test `config_file_with_only_a_secondary_key_reads_it_as_primary` pins this.
- `key_code_from_key_name("")` returns 0, because the name list holds an entry `("", 0)`.
- `ResetAllHotkeysToDefault` resets a gesture pseudo action to 0, because `PSEUDO_ACTION` has default key 0.

## Ported tests

`qa/tests/common/test_hotkey_store.cpp` (`PersistenceAndDefaults`, `DuplicateRegistration`, `KeycodeSerialization`) and the `UserBoundDetection_*` cases of `qa/tests/common/test_action_manager.cpp`. The `Promotion_*` cases need `ACTION_MANAGER` and are out of scope.

## Public API (`kelvin_engine::action`)

```rust
ACTIONS: &'static [Action]                     // 893 rows (table.rs, generated)
find_action(name) -> Option<&'static Action>
default_bindings() -> Vec<BoundAction<'static>>
find_by_hot_key(&[BoundAction], ActionScope, key) -> impl Iterator<Item = &BoundAction>

Action                  // plain struct, public fields:
  name, source (ActionSource), scope (ActionScope), default_hotkey, default_hotkey_mac, default_hotkey_alt,
  legacy_hotkey_name, friendly_name, friendly_name_mac, tooltip, tooltip_mac, menu_text, description, icon,
  flags (ActionFlags), toolbar_state (&[ToolbarState]), ui_id, group, parameter_type, parameter
  get_default_hot_key(), get_default_hot_key_alt(), get_friendly_name(), get_menu_label(), get_description(),
  is_activation(), is_notification(), check_toolbar_state(), get_tool_name(), get_app_name()
BoundAction { action, hot_key, hot_key_alt }    // the mutable half of TOOL_ACTION
  new(&Action), set_hot_key(key, alt), is_hot_key_user_bound(key), get_menu_item(), get_tooltip(bool), get_button_tooltip()

// hotkeys_basic: MD_* and WXK_* constants, WXK_NAMES
key_name_from_key_code(i32) -> String          key_name_from_key_code_found(i32) -> (String, bool)
key_code_from_key_name(&str) -> i32            add_hotkey_name(text, key, HotkeyActionType)
parse_hot_key_config(&str, &mut HotkeyMap)     format_hot_key_config(&HotkeyMap) -> String
read_hot_key_config(path, &mut HotkeyMap)      read_hot_key_config_into_actions(path, &mut [BoundAction])
write_hot_key_config(path, &[BoundAction]) -> io::Result<()>
parse_legacy_hotkey_config(&str, &mut BTreeMap<String, i32>)   read_legacy_hotkey_config_file(path, map) -> bool

// hotkey_store
HotkeyStore::init(Vec<BoundAction>, include_read_only_cmds)   get_sections(), get_sections_mut()
  save_all_hotkeys(), reset_all_hotkeys_to_default(), reset_all_hotkeys_to_original(), check_key_conflicts(action_index, key)
get_app_name(&Action), get_section_name(&Action)
```

`engine-core` binds a handler to an action by `Action::name`. It does not need to change the table.
