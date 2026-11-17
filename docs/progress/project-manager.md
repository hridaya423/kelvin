# Stream project-manager

Branch `t3/project-manager-start-screen`. Build folder `C:/kelvin-build/target-project-manager`. Brief: `docs/briefs/ui.md`, section `project-manager`.

## Done

### Engine (`crates/engine/src/project/`)

| File | Port of | What |
| --- | --- | --- |
| `platform.rs` | wx and OS calls | local time, DOS times, user and host names, the documents folder, hidden files, KiCad's user paths |
| `zip.rs` | wxZipOutputStream | a zip writer (deflate level 6) and reader; CRC-32 |
| `archiver.rs` | `common/project/project_archiver.cpp` | the archive file list (KiCad's extension lists, the unanchored Gerber regex, wxDir order), archive, unarchive with the path-escape refusal, `AreZipArchivesIdentical` |
| `lockfile.rs` | `common/lockfile.h` | `~<name>.<ext>.lck` with `{"hostname":…,"username":…}`, override, release on drop |
| `template.rs` | `kicad/project_template.cpp` | template scan, description extraction, renaming rules, `.gitignore`, `EnsureDefaultProjectTemplate`, the template folders of `NewProject` |
| `create.rs` | `kicad_manager_frame.cpp` `CreateNewProject`, `kicad_manager_control.cpp` `NewProject` | new project file path, stock project file or `{}`, schematic and board stubs, overwrite list |
| `history.rs` | `wxFileHistory`, `KICAD_SETTINGS` | `system.file_history`, `template.last_used`, `template.recent_templates` |
| `backup.rs` | `common/settings/settings_manager.cpp` `BackupProject`, `TriggerBackupIfNeeded` | `<name>-YYYY-MM-DD_HHMMSS.zip`, the backup root, dedup by CRC set, size limit |
| `tree.rs` | `kicad/project_tree_pane.cpp` | file kinds in `TREE_FILE_TYPE` order, the listed extensions, legacy and JSON dedup, sort |

Engine operations (`crates/engine/src/core/project.rs`, table `PROJECT_OPS`, run with `project_op(name, args)`): `project.templates`, `project.new`, `project.from_template`, `project.tree`, `project.recent`, `project.remember`, `project.forget`, `project.archive`, `project.unarchive`, `project.backup`, `project.lock`. They need no open design. The CLI MCP server lists them as tools (`project_new`, …); `kelvin mcp --attach` leaves them out because the app does not answer them.

### App (`crates/app/src/project_manager/`)

- `kelvin-app` without an argument shows the start screen: New Project, Open Project, Open Demo Project, the recent projects, and the new-project pane (template list, description, name, folder with Browse, "Create a new folder", Create).
- With a project argument the editor opens as before. A windowed run takes the locks of the project file and its root schematic and board first; another user's lock shows KiCad's "File Open Warning" with Open Anyway.
- The project tree pane lists the files with KiCad's kinds and order. Activation: a project switches to it; the project's schematic or board shows its editor view; another schematic or board opens as the design; a folder opens or closes; every other kind goes to the system's application.
- One window: `State::switch_project` starts the editor state again and keeps the keymap, colours, toasts, agents and the manager.
- Close Project triggers a backup; a save in the editor triggers a backup on a thread.
- Keymap rows: Switch to Project Manager (alt+m), New Project (mod+n), Open Project (mod+o), Close Project, Open Demo Project, Archive Project, Unarchive Project, Browse Project Files.
- Archive and unarchive run through native dialogs (`native-file-dialog` feature of Rune, which adds `rfd`, MIT).

## Decisions

- A template's title is its folder name, as `PROJECT_TEMPLATE::GetTitle` returns it in 10.0.8.
- `TriggerBackupIfNeeded` reads only `limit_total_size` from `kicad_common.json`: KiCad 10.0.8 never loads `min_interval`, `limit_total_files` or `limit_daily_files`, so they are 0.
- KiCad's default backup format is incremental (git local history). Only the zip format is ported; the incremental format reports `IncrementalFormat` and writes nothing. It follows after the vcs stream merges.
- KiCad 10.0.8 templates have no text-variable replacement; only names are replaced.
- `CreateProject` replaces the template's base name in the whole destination path. A destination folder above the project with the template's name (for the default template: a folder named `default`) is renamed too. Kelvin keeps this.
- `EnsureDefaultProjectTemplate` writes `default.kicad_pro` with `wxFFile` mode `w`, so the file has CR LF on Windows. `CreateNewProject` writes with mode `wb` (LF).
- Headless runs (`--snap`, `--script`) write no lock files, no history and no backups, so that snapshots of reference projects leave their folders as they were.
- The New pane chooses the last template used, else `default`.

## Gates

Engine tests (`cargo test --release -j 4 -p kelvin-engine --lib project::`): 25 of 27 passed on the first run; the two failures were test faults (the stock install has 19 templates, not 20; the scratch folder was named `default`). Fixed; the rerun is in progress.

Template gate: every stock template (19) creates a project; each copied file is byte-equal to its template file; the file sets of Arduino_Uno, STM32_Nucleo-64_Morpho and Edgeberry_Cartridge equal KiCad's rules.

Archive gate: the archive file list equals the list from KiCad's rules for a project with every kind of file (plain and extra lists); unarchive gives the same files back.

Lock and backup gate: lock file names and JSON content; backup names, dedup, the size limit.

## Remains

- Slice 1: snapshots (start screen empty, one, many; New pane; files tree; lock prompt; error; narrow window), strips, bench on jetson, the full test run, the dev-next merge and the report.
- Slice 1: a byte comparison of a project made by `kicad-cli` is not possible (kicad-cli has no new-project command); the template gate compares with KiCad's rules instead.
- Slice 2: the archive and unarchive UI checks, import of non-KiCad projects through the importer streams, the jobset panel after cli-jobs merges, local history (incremental backups) and git status after vcs merges.
- Slice 3: the plugin and content manager against repository JSON on disk; remote symbol providers if 10.0.8 ships them.

## Snapshot tooling

`D:/kelvin/project-manager/`: `fixture.sh` writes settings homes under `D:/kelvin/tmp/project-manager/home-{empty,one,many}`; `snap.sh` and `strip.sh` set `KICAD_CONFIG_HOME` and `KICAD_DOCUMENTS_HOME` to one of them (`HOME_SET`). Snapshots: `D:/kelvin/snaps/project-manager/`.
