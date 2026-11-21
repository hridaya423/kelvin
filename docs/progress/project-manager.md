# Stream project-manager

Branch `t3/project-manager-start-screen`. Build folder `C:/kelvin-build/target-project-manager`. Brief: `docs/briefs/ui.md`, section `project-manager`.

## Hand-over 2026-11-21 (lane shell to lane output)

The scope `project-manager` moves from lane shell to lane output (orchestrator decision of round 63). No slice is in flight. Resume from this section and from the ledger: `grep -n "| project-manager |" docs/parity/*.md` lists the open rows.

Done by lane shell, with the tag `ok/shell` of 2026-11-21:

- Project tree (`project_manager/files.rs`, `tree_ops.rs`, `mod.rs`): rows, selection, context menu with rename, delete, new directory, Run Jobs, Edit in a Text Editor, Version Control submenu with marks, file watcher (`watched_at`, `signature`, `changed`, `poll`), absolute project path in the tree. Row `Project manager: Project tree` is `done` (confirmed by the orchestrator in round 61).
- Scenes, each self-contained (`scene_files` writes notes.txt, todo.txt, plot.gbr, run.kicad_jobset and the folder out into the project copy): `manager-files`, `manager-tree-menu`, `manager-tree-select`, `manager-tree-jobs`, `manager-tree-editor`, `manager-tree-rename`, `manager-tree-folder`, `manager-vcs-menu`, `manager-jobset`, `manager-locked`. Run them from a COPY of the project (rule 16), for example `kelvin-app <copy>/pic_programmer.kicad_pro --snap OUT.png --at 2 --scene manager-tree-menu` with `KICAD_CLI` set.
- Tests: `shell/manager_tests.rs` (tree watcher, relative path, tree operations).
- The canvas tool bars do not show while the manager is in front (`shell/mod.rs`, flag `strips`).

Open (see the rows for the lists): Remote providers, Plugin and Content Manager and Applying Package Changes, Jobset editor panel (lane output owns the jobset code since round 62), Render PCB Job Options, Start wizard, Update manager, Project templates.

Surprise: a bare project file name made `parent()` empty, so the tree listed nothing; `Files::load` now makes the path absolute.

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

- `CreateProject` renames every folder in the destination path that has the template's base name, so the template test gives each project a folder named `p<index>`.
- The bench and the snapshots skip the board canvas while the manager covers the window (`stage::view` is left out of the tree).
- One window holds the manager and the editors, so a launcher does not start a program: it hides the manager and shows the editor view. Kelvin has two of KiCad's nine launchers; the others wait for their programs.
- The manager test uses a private project copy: Close Project may write a backup next to the project.

### Slice 2 (lane shell)

- Key areas: `keymap::Scope` has `Manager`, and `keymap::Area` (Board, Schematic, Manager) says where keys go. `State::area()` is Manager while the manager is shown. The keymap, the palette search and the context menu filter with `Scope::applies(area)`.
- Schematic Editor (mod+e) and PCB Editor (mod+p) are Manager-scope rows, as `KICAD_MANAGER_ACTIONS::editSchematic` and `editPCB` are. With a project, the manager closes and the editor view shows. Without a project, a toast gives KiCad's message ("Create (or open) a project to edit a schematic.").
- The files pane has the two launcher buttons of `PANEL_KICAD_LAUNCHER` with KiCad's help texts and the key in brackets. They replace the old "Open editor" button.
- The start screen has an Unarchive Project row.
- Test `shell::manager_tests::the_editor_actions_need_a_project_and_close_project_returns_to_the_start_screen` on the private copy `D:/kelvin/shell/projects/pic_programmer`.

### Calculator Tools and the project tree's Git rows (lane shell, 2026-11-19)

- Calculator Tools (`kicad.Control.showCalculator`, `Action::ManagerCalculator`, Manager scope, no key): a row of the start screen's side column, which shows beside the files pane too. It opens lane views' calculator over the manager, also without a project; a second press keeps the open calculator, as `ShowPlayer` does. Test `calculator_tools_opens_the_calculator_over_the_manager_without_a_project_and_keeps_it_open`; snapshots `calc-manager.png`, `calc-manager-calculator.png`.
- Git status marks (`PROJECT_TREE_PANE::updateGitStatusIcons`): each file row shows lane interchange's mark from `vcs::tree_entry` at its right edge: M Modified (warning colour), A Added, D Deleted, C Conflicted, U Untracked, an up arrow for a file that a commit to push changed, a down arrow for one that a commit to pull changed. The row's accessible label and the mark's tooltip name the status. The key is the path from the repository root: `Info::prefix` (the project's folder in the repository, `vcs.repository`'s `project_prefix`) and the path below the project folder. KiCad marks no folder and not the root item; Kelvin neither.
- Right click on a row (`PROJECT_TREE_PANE::onRight`): Switch to this Project on another project file, Open Directory in File Explorer on a folder, then the Version Control submenu from `vcs::tree_entry`, with KiCad's separators (the repository commands, Commit File, the branches). A disabled row shows KiCad's help text as its tooltip. A pick hides the manager and runs `vcs::run_menu`: the version control panel of the editor shows the form or the result, where KiCad shows a dialog over the manager.
- Test `the_project_tree_marks_files_from_the_repository_root_and_its_menu_runs_kicads_version_control_rows`. Snapshots (judged, `D:/kelvin/snaps/project-manager/`, script `D:/kelvin/shell/vcs-tree-snaps.sh` on a fresh copy of lane interchange's Git fixture, `D:/kelvin/shell/vcs-fixture.sh`): `vcs-manager-files.png` (M on the board and on `pic_sockets.kicad_sch`, the arrow up on the schematic, A on `assembly.md`, as `git status` says), `vcs-manager-vcs-menu.png` (the menu with the submenu open).
- Open rows of `onRight`: New Directory, Edit in a Text Editor, Rename File, Delete, Run Jobs, and the Switch to Branch submenu (the context menu has one submenu level, so the branches are a group of the Version Control submenu). Multiple selection: the tree has no selection.

### Plugin and content manager (slice 3, engine side started)

`crates/engine/src/project/pcm_data.rs` (port of `pcm_data.cpp`) and `pcm.rs` (port of `pcm.cpp` and `pcm_task_manager.cpp`): repository and packages files with SHA-256 checks, the cache under `<cache>/pcm/<id>` with KiCad's `update_timestamp` rule, `PreparePackage` (version tuples, compatibility with 10.0.8 and the platform), package state, update version, search rank, `installed_packages.json` (nlohmann `dump(4)`: sorted keys, four spaces), the fallback entries from package folders, extract into `<3rdparty>/<folder>/<id with _>/`, keep_on_update on updates, install from file, uninstall. Operations: `pcm.repositories`, `pcm.packages`, `pcm.installed`, `pcm.install`, `pcm.install_file`, `pcm.uninstall`, `pcm.pin`. Tests: `pcm_tests.rs` against a repository of `file://` URLs under `D:/kelvin/tmp/project-manager/pcm`.

Decisions: downloads read `file://` URLs and paths only; `http(s)` reports an error until a network client is chosen (a new dependency). The JSON schema validation of `pcm.v1/v2.schema.json` is not ported (it needs a schema validator); malformed files fail at parse instead. Library auto-add (`pcm.lib_auto_add`) after a library install is not ported yet.

### Plugin and Content Manager (lane output, 2026-11-21)

- Scope `project-manager` moved to lane output as scope 10 on 2026-11-21 08:29. Rows worked first: Plugin and Content Manager (`dialog_pcm`), Applying Package Changes, Manage Repositories, Packages view, Package, the action `kicad.Control.pluginContentManager`, the program row of the PCM.
- Engine: `project/pcm.rs` and `pcm_data.rs` (earlier stream) plus http and https downloads over `http_lib/transport.rs` (`get_bytes`); test on a local server in `project/pcm_tests.rs`.
- App: `crates/app/src/pcm_dialog/` (`mod.rs` state and actions, `work.rs` worker thread and messages, `manage.rs` repositories, `view.rs`, `scenes.rs` fixture repository and scenes, `tests.rs`). Action `Action::PluginContentManager` (Tools, manager scope, Ctrl+M) and a row in the manager side list (glyph `PACKAGE`).
- Behaviour: repository choice (last choice kept in `pcm_last_selected_repo_id`), the five categories plus Installed and Pending with counts, filter (KiCad's ranking, three letters or more), details, versions table (compatible versions; Show all versions), Install, Update, Uninstall, Update All, Pin, Download with a SHA-256 check that keeps no file on a mismatch, Install from File..., Open Package Directory, Discard and Apply Pending Changes, the progress dialog (one step per package, the report log, Close when finished), Manage Repositories (add by url with the name from the fetched file, Add Default Repository, remove, move, save), a question before the dialog closes with pending changes. An incompatible version needs a second press of the action, as KiCad asks yes or no.
- Tests (`cargo test -p kelvin-app pcm_dialog`, 7, a local http server, no outside contact): categories and filter, install through the progress dialog, update all and uninstall, incompatible version and close question, download hash check, install from file, repository list.
- Snapshots judged by eye (`D:/kelvin/snaps/output/`): `pcm-1x.png`, `pcm-details-1x.png`, `pcm-pending-1x.png`, `pcm-progress-1x.png`, `pcm-progress-failed-1x.png`, `pcm-repositories-1x.png`. Faults found and corrected: the list showed the newest incompatible version instead of the preferred one; the Pending category listed an updated package twice; the progress bar track was wider than its fill base (400 against 420 pixels). `design-slop` audit: no gradients, no decoration; every colour is a theme token.
- Open: no byte progress of a download, no package icons, no library table entry after an install (`pcm_lib_auto_add`, `pcm_lib_auto_remove`, `pcm_lib_prefix`), no JSON schema check of repository and package files, no start-up update notice, no run against the real KiCad repository.

### Remote providers, engine side (lane output, 2026-11-21)

- `crates/engine/src/oauth/` (`pkce`, `session`, `loopback`, `token_store`): port of `common/oauth/*`. PKCE S256, authorization URL, loopback server (std `TcpListener` on 127.0.0.1, one connection, 120 s timeout), token set JSON, `SecureTokenStore` (service `org.kicad.remote_provider.<id>`) over a `SecretBackend` (platform credential store or memory).
- `crates/engine/src/remote_provider/` (`metadata`, `models`, `settings`, `client`, `utils`, `symbol_import`): port of `common/remote_provider_*.cpp` and `eeschema/remote_symbol_*`. The client takes an HTTP closure; the default one is the engine transport (`get_bytes`, `post_bytes`, `get_with_headers` without redirects). Schema checks use the stock schemas through `KICAD_CLI`.
- Tests: `cargo te -- remote_provider oauth` on head `f67691b5`: 30 passed, 1 ignored (the credential store round trip; this logon session cannot save credentials). Network tests run against a local server that the test starts.
- App, second pass (2026-11-21 11:20). Task: the user adds a provider by its address, acts on one provider (name, refresh, sign out, remove) and says where the downloaded libraries go. Sent back by the orchestrator at 10:38 with five faults; all five fixed:
  1. The raw auth status (`signed_in`) shows as plain words: Signed in as <account>, Signed in, Not signed in, Session expired.
  2. No label ends in a colon.
  3. An error shows at the row it belongs to (provider) or under the field (folder, prefix, address).
  4. One field and one button add a provider. Refresh details, Sign out and Remove provider sit in the row of the selected provider, not in a column.
  5. A provider without a name shows its host as its title.
- `crates/app/src/remote_symbols/` (port of `dialog_remote_symbol_config.cpp`, arranged for the task). Action `Action::ToggleRemoteSymbols` (`eeschema.RemoteSymbols.showPanel`, Schematic scope, View > Panels). Refresh runs on a worker thread; adding a provider refreshes it at once to learn its name; Browse keeps a path inside the project as `${KIPRJMOD}/...`. 8 tests (`cargo test -p kelvin-app remote_symbols`).
- Snapshots judged: `remote-symbols-1x.png`, `remote-symbols-empty-1x.png`, `remote-symbols-invalid-1x.png`, `remote-symbols-failed-1x.png` (new scene: a provider that cannot be reached).
- Deviations from KiCad: Reset restores the folder and prefix and keeps the providers (KiCad also clears the providers); the address of an existing provider cannot be edited (remove it and add it again).
- Open: the panel of `panel_remote_symbol.cpp` is a web view with an RPC channel to the provider page; the web view is proved in a spike (Closing order 11) but the panel, the interactive sign-in (`startInteractiveLogin`) and the token refresh before a request are not built. Placing an imported symbol in a schematic and registering libraries in the tables of a real frame are not built.

### Render PCB Job Options (lane output, 2026-11-21)

- `crates/app/src/render_job/` (`mod.rs` state and OK, `view.rs`, `scenes.rs`, `tests.rs`): port of `dialog_render_job.cpp`. The jobset editor shows "Render options..." on a selected `pcb_render` job (`project_manager/jobset.rs`); OK writes the typed job fields, sets the quality to job settings and rebuilds the option list (`jobset::refresh_options`).
- Tests: `cargo test -p kelvin-app render_job`, 5 (defaults, every control written, clamp and number error, preset round trip, jobset text). App total 352 pass.
- Snapshots judged: `render-job-1x.png`, `render-job-invalid-1x.png`. Faults found and fixed: the side control clipped at the dialog edge (now a list), the units of pivot and pan clipped, the background labels truncated.
- Open: an unset size starts at 1920 by 1080 (KiCad: display size); the option dialogs of the other job types (copy files, execute command, and the rest) are generic text fields.

### Copy Files and Execute Command job settings (lane output, 2026-11-21)

- `crates/app/src/job_settings/` (ports of `dialog_copyfiles_job_settings.cpp` and `dialog_executecommand_job_settings.cpp`): "Job settings..." on a selected `special_copyfiles` or `special_execute` job of the jobset editor opens the dialog; OK writes the typed job and rebuilds the option list. The variable table takes the project text variables from `text_variables` of the `.kicad_pro` file (the helper `project_path_variables` also lists title block names that KiCad's table does not show).
- Tests: `cargo test -p kelvin-app job_settings` 3. App total 355 pass in two runs. A race between app tests was fixed: `jobset::scene` wrote one shared temp file; it uses a folder per call now.
- Snapshots judged: `job-copy-files-1x.png`, `job-execute-1x.png`. A fault found and fixed: the table listed COMMENT1 to COMMENT9 first.
- Open: the command has no syntax colouring or completion; a row inserts at the end of the field.

### DRC, ERC and board statistics job settings (lane output, 2026-11-21)

- Task: the user sets what a check or statistics job writes (file, format) and what it counts (errors, warnings, holes, footprints) without reading option names.
- `crates/app/src/check_job/` (ports of `dialog_rc_job.cpp`, `dialog_drc_job_config.cpp`, `dialog_erc_job_config.cpp`, `dialog_board_stats_job.cpp`): "Job settings..." on a selected `pcb_drc`, `sch_erc` or `pcb_export_stats` job. A format change rewrites the extension of the output file (rpt, json) as KiCad does.
- Tests: `cargo test -p kelvin-app check_job` 4. Snapshots judged: `check-job-drc-1x.png`, `check-job-erc-1x.png`, `check-job-stats-1x.png`, `check-job-nothing-1x.png`. Fault found and fixed: the statistics scene showed the Report format beside a `.json` path.
- Open: the export and upgrade job types still use the generic option fields.

### Remainder slice (lane output, 2026-11-21, order of the orchestrator of 11:16)

- Rows of size L in my scopes that were `partial`: 13. Ten carry a numbered remainder with sizes: `PDF plotter`, `Plugin And Content Manager`, `Applying Package Changes`, `Project manager: Plugin and Content Manager`, `Project manager: Remote providers`, `Jobsets: Jobset editor panel`, `Plot`, `Bill of Materials`, `Plot Schematic`, `Image converter: Bitmap to footprint`. Three have nothing open and carry the mark of rule 14 with the gate line: `Project file .kicad_pro`, `Render PCB Job Options`, `Authentication for remote providers`. Three S rows carry the mark too (`Rc job`, `Board stats job`, `%s Destination`).
- Splits (parent row, new row or named row, size of the new row):
  - `.kicad_pro` row: new row `schema migration from versions 1 and 2 to 3` (M, not started); new row `defaults for the params that a file lacks` (M, not started); typed access of the class and tuning settings: named row `Net classes, component classes, tuning profiles inside the project file`.
  - `Plugin And Content Manager` and `Applying Package Changes`: byte progress moved to `Applying Package Changes`, icons kept in `Plugin And Content Manager`, library table entry and schema check moved to `Project manager: Plugin and Content Manager`, start-up update notice named to `Update Available` and `Packages and updates`; new row `run against the real KiCad repository` (S, not started).
  - `Authentication for remote providers`: the sign-in flow named to `Project manager: Remote providers`.
  - `Project manager: Remote providers`: new row `Remote symbol panel` (L, not started); the action row `Remote Symbols` names it.
  - `Jobsets: Jobset editor panel`: run log named to `Jobset Run Log`; new row `option dialogs of the export and upgrade jobs` (L, not started).
  - `Bill of Materials`: the Edit button named to `Open Text Editor`.
- Weight added by the five new rows: 23. Gate: `cargo xtask parity 2026-11-21` ran (File formats 98 rows, weight 700; Dialogs 258 rows, weight 763; Other programs 193 rows, weight 654).
- Closing order, from the next slice (weight divided by the size of the remainder): 1. `Jobsets: Jobset editor panel` (L, one [S]); 2. `Plugin And Content Manager` (L, one [S]); 3. `Applying Package Changes` (L, one [M]). Then `Image converter: Bitmap to footprint` (L, three [S] and a row that cannot close), `PDF plotter` (L, [S] and [M]), `Bill of Materials` (L, four [S]), `Plot Schematic` (L, [S] and [M]).
- New test for rule 14 of the oauth row: `oauth::tests::the_token_store_does_not_serialize_into_the_provider_settings` (the eighth KiCad QA case; `cargo te oauth` 12 passed, 1 ignored).
- Closing order 1 done (2026-11-21): `Jobsets: Jobset editor panel` has the unsaved-changes prompt (`Prompt::UnsavedJobset`, `jobset::open_after_unsaved`); 3 new tests in `project_manager/jobset_tests.rs`; snapshot `manager-jobset-unsaved-1x.png` judged; app tests 369 pass; the row carries the mark of rule 14.
- Closing order 2 done (2026-11-21): `Plugin And Content Manager` shows the package icons in the list (`ContentManager::repository_package_icons`, `installed_package_icons`, `pcm_dialog::decode_icons`); engine test `package_icons_come_from_the_resources_zip_...`, app test `the_icon_of_a_package_comes_from_...`; scene `pcm` now has icons for 3 packages and a cube glyph for the others; snapshot `pcm-1x.png` judged. The row carries the mark of rule 14.
- Closing order 3 done (2026-11-21): `Applying Package Changes` shows the download bytes (`Message::Bytes`, `Progress.downloaded` and `download_total`, two gauges and the text of KiCad); engine `get_bytes_with_progress`, `download_with_progress`, `download_and_install_with_progress`; tests `a_download_reports_the_bytes_...` (engine) and `the_progress_dialog_keeps_the_bytes_...` (app); snapshots `pcm-progress-download-1x.png`, `pcm-progress-1x.png`, `pcm-progress-failed-1x.png` judged (fault fixed: the headings sat 8 px left of the content). The row carries the mark of rule 14. Noted: `json_schema::tests::the_pcm_schemas_load` exists in the engine, so the JSON schema check item of the row `Project manager: Plugin and Content Manager` starts from loaded schemas.
- Closing order 4 done (2026-11-21): `Plot Schematic` plots the sheets in memory (`shell/plot.rs` `Snapshot`: a copy of every sheet and the project file in a temporary folder, removed after the plot; the project drawing sheet is resolved against the real folder) and has the PDF option "Open file after plot" (`to_open`, `project_manager::files::launch`); tests `shell/plot_tests.rs` (2) and the existing plot form test; snapshots `plot-schematic-1x.png`, `plot-schematic-tall-1x.png` judged. Ceiling: a plot of unsaved sheets does not see a changed symbol library table or an unsaved drawing sheet file. The row carries the mark of rule 14.
- Closing order 5 (2026-11-21): `PDF plotter`. Fixture `phantom-text` (embedded OFL font with restricted embedding): KiCad phantom text equals Kelvin in the pdf cases; guard `COVERAGE` keeps the embedded-font and phantom-text fixtures from going vacuous (the first run showed a stale private copy: `private_copy` keeps `oracle/fab-export/work/<key>` once made, so remove that folder when a fixture changes). Finding: the same fixture differs in svg, ps, dxf and gerbers for this TrueType face (advance or kerning); held to the pdf cases, one [M] remainder on the row. Row stays `partial`.
- Closing order 6 (2026-11-21): `Bill of Materials` dialog: Help, duplicate sheet names prompt, Annotate... button; `AnnotatePowerSymbols` has no effect in KiCad (no code). Also the Render PCB Job error now stands at its field. The row carries the mark of rule 14.

- Closing order 7 done (2026-11-21): `Plugin and Content Manager` library table entries and the JSON schema check. `project/pcm_libraries.rs` (auto-add scan of `${KICAD10_3RD_PARTY}`, auto-remove of PCM rows whose path is gone, `IsPcmManagedRow`; the PCM dialog runs it after each install and uninstall, the library manager at each table load; the scan lists each folder in name order, KiCad uses the order of the file system) and `pcm::validate_json` (repository, packages and `metadata.json` against `pcm.v1` or `pcm.v2` through `KICAD_CLI`). Two fixtures were not valid under the stock schema (type `hologram`, type `datasource` under schema 1): the engine fixture now has `colortheme`, the app fixture is a schema 2 repository. Tests: engine 5 new (`pcm_libraries_tests` 3, `pcm_tests` 2), app 1 new (`an_install_adds_the_library_to_the_global_table_and_an_uninstall_removes_the_row`). Open, not a row: a design that is open keeps the old tables until its library manager reloads them.
- Closing order 8 done (2026-11-21): `Jobsets: Jobset editor panel` option list (note of the orchestrator at 13:36). `project_manager/jobset_options.rs`: labels of the KiCad dialogs, enumerations as choices (`Job::option_choices`, from the `json_enum!` lists through `Param::choices` and `JobChoices`), layer lists as chips (copper to In6, technical layers, User.1 to User.9, more only when the file holds them), lists as words between commas, the format of a schematic plot fixed. 3 new tests in `jobset_tests.rs`; snapshot `s80-manager-jobset-1x.png` judged (the first shot showed 45 User layers and all copper layers: cut to the set above).
- Closing order 9 done (2026-11-21): `Image converter` four [S] items (greyscale rounding confirmed against wxWidgets 3.2.4, JPEG and BMP density, `bitmap2component.json` settings with the schema 0 migration, drop target and recent images). The row note starts with `No KiCad oracle: ` (rule 28). Snapshots `s80-image-converter-1x.png` and `s80-image-converter-loaded-1x.png` judged.
- `.kicad_pro` row (ruling of 13:51): `cargo xtask project-roundtrip` now prints each older-format project file with its reason; the note in `08-formats.md` and the list under Rows that cannot close name the 20 template files (CR LF), `issue24360_project.kicad_pro` (no `meta.version`) and `keepout_disallow.kicad_pro` (one key out of order). `Render PCB Job Options`: done (relay, round 71).

- Closing order 10 (2026-11-21): `Plot` (pcb) three of four remainder items closed, the fourth is not a KiCad function (no cancel in `dialog_plot.cpp`). Engine command `plot_settings.set` (undoable, absent argument keeps the value); the form writes the plot settings into the board when Plot is pressed; "Plot on all layers" list with arrows and Stackup order; Run DRC... button and the known-violations line. The generic form got `JobSpec.extras` (a remember call, the movable lists, a line below the fields). Mask alert line with the Board setup button done too. The Generate Drill Files... button (KiCad Apply) done too. Left on the row: DXF font and PDF background colour controls, the last plot path.
- Closing order 11 (2026-11-21 19:05): `Remote symbol panel`, one slice, proof that a child web view lives inside the Rune window. Result: it works. `wry` 0.57.2 (licence `Apache-2.0 OR MIT`, GPL-3 compatible) is pinned `=0.57.2` in a `cfg(windows)` dependency of `crates/app`. The Windows build adds `webview2-com` 0.39 (MIT), `windows` 0.62 (MIT OR Apache-2.0), `dpi`, `dunce` (CC0-1.0 OR MIT-0 OR Apache-2.0) and three MPL-2.0 crates (`cssparser-macros`, `dtoa-short`, `option-ext`; MPL-2.0 allows GPL-3 as secondary licence, section 3.3). `crates/app/src/bin/web_spike.rs` and `crates/app/tests/web_spike.rs`; 20 of 20 checks, evidence in `docs/progress/lane-output.md` under `## For the orchestrator`. The row stays `partial`: the panel is not built.
- Closing order 12 (2026-11-21 19:30): `Remote providers` two of three remainder items. Engine `remote_provider/signin.rs` (port of `loadAccessToken`, `startInteractiveLogin`, `onOAuthLoopback` and the token steps of `signOutProvider`) and the app dialog: Sign in on a signed-out row (system browser, loopback on a worker thread, the status "Signed in" at the label `default`, which the status line shows without "as default"), Sign out revokes the token at the provider. The dialog takes the client and the browser as function values, so the tests run a scripted provider without a network. `files::open_in_system` is the one place that starts the system opener. Left: place an imported symbol in the schematic and the table registration.
- Closing order 13 (2026-11-21 20:10): Preferences pages `Maintenance` (done) and `Packages and Updates` (partial). Engine `settings/maintenance.rs` (clear the file history of every settings file, reset the do-not-show-again values, reset every settings file and colour theme to the defaults while the file history stays). App: `File::Kicad`, `Row::Button`, `preferences/maintenance.rs`, a footer notice, a question before the full reset. Left on `Packages and Updates`: the General group (Check for KiCad updates on startup), which needs a release feed and the rows `Update Available` and `Update manager`.
- Closing order 14 (2026-11-21 21:10): `Remote symbol panel` built under the relay ruling of 20:28 (part 2 of the order of 20:27). Engine `remote_provider/rpc.rs` plus 8 tests; app `remote_panel` plus 11 tests; the one ignored test `interactive_the_web_view_follows_its_region_exchanges_provider_messages_and_follows_the_theme`; the spike `web_spike` and its test are removed (the orchestrator deleted them in `dev-next` `940d56c4`). The web view is created only on the user's Show page, never in a test or a scene. `wry` 0.57.2 is a `cfg(windows)` dependency of `crates/app` only (`cargo tree -i wry` finds it for `kelvin-app` and for no other package); `windows` 0.62 is a dev-dependency of the app (the ignored test). The row stays `partial`: the numbered remainder in `docs/parity/12-programs.md` (8 items, sizes in it). Evidence: `docs/progress/lane-output.md` entry of 21:10.
- Closing order 15 (2026-11-21 21:50): `Startwizard settings`, `Startwizard libraries`, `Startwizard privacy` are `done`. The engine (`project/start_wizard.rs`, 7 tests) was committed earlier; the app `crates/app/src/start_wizard` (welcome, configuration, libraries, updates and privacy pages, Back, Next, Finish, Cancel with its question) has 8 app tests and 7 judged scenes (`D:/kelvin/snaps/output/start-wizard*.png`). The wizard opens only in a real run when the settings folder is incomplete; a test or a `--scene` run never opens it by itself. Evidence: `docs/progress/lane-output.md` entry of 21:50.
- Closing order 16 (2026-11-21 22:10): `Project Template Selector` and `Project manager: Project templates` are `done` (search, filter, recent list, other folder; 4 tests, 3 judged scenes), and `Project manager: Start wizard` is `done`. Open items that the rows do not list: the template right-click menu (Edit, Open Folder, Duplicate), the HTML preview and the folder watcher. Evidence: `docs/progress/lane-output.md` entry of 22:10.
- Closing order 17 (2026-11-21 22:40): `Project file .kicad_pro: schema migration from versions 1 and 2 to 3` (M) is `done`: `project/project_file/migration.rs`, 6 tests, `Project::open` migrates; `cargo xtask project-roundtrip` still 312 identical, 21 older-format, 1 different, 0 error. The sibling row `defaults for the params that a file lacks` stays `not started` (the default table of `board_design_settings.cpp`; one [M] remainder). Evidence: `docs/progress/lane-output.md` entry of 22:40.
- Closing order 18 (2026-11-21 23:50): audit batch `kicad.Control.*` of the project manager: 11 rows `done` (`control_tests.rs`, 9 tests). The three internal events have no keymap row; their handler is `project_manager::open`. `Plugin and Content Manager`: numbered remainder, 5 items. Evidence: `docs/progress/lane-output.md` entry of 23:59.
- Closing order 19 (2026-11-21 23:58): audit batch of the board and schematic outputs (streams `fab`, `fab-export`, `cli-jobs`, `board-plot`, `project-manager`): 15 rows `done` (`output_actions_tests.rs`, 14 tests); `Plot` and `Print` keep a numbered remainder. `Rescue` and `generateBOMExternal` have no handler in KiCad 10.0.8. Evidence: `docs/progress/lane-output.md` entry of 23:59.

### Rows that cannot close

- `Image converter: Bitmap to footprint`: cause: KiCad has no command for the converter, so no oracle. Proposed criterion: the writers equal the C++ by reading, the potracer reference tests pass (5), and the four scenes are judged.
- `Remote symbol panel`: cause: the web view runs only in the user's desktop session (rule 31), so no gate of this lane runs the one ignored test. Proposed criterion: the ignored test `interactive_the_web_view_follows_its_region_exchanges_provider_messages_and_follows_the_theme` passes when the user runs it from `C:/kelvin-build/run-interactive-tests.cmd`, and the remainder items 1 to 5 and 7 of the row are done; the user's decision of 2026-11-21 17:50 holds.
- `Project manager: Plugin and Content Manager: run against the real KiCad repository`: cause: no test may contact an outside service. Proposed criterion: one run by the user, recorded in this file.
- `Render PCB Job Options`: cause: Rune has no query for the display size, so an unset size starts at 1920 by 1080 (KiCad uses the display size). Proposed criterion: accept the documented deviation.
- `Authentication for remote providers`: cause: the credential store round trip (`tokens_go_to_the_credential_manager_and_back`) cannot run in this logon session. Proposed criterion: the 8 QA cases pass and the user runs the ignored test once on the interactive session.
- `Project file .kicad_pro` (run `cargo xtask project-roundtrip`, which lists each older-format project file with its reason; 2026-11-21: 312 identical, 21 older-format, 1 different, 0 error): the 21 older files are `share/kicad/template/{API_Series-500, Arduino_Mega, Arduino_Micro, Arduino_Nano, Arduino_Pro_Mini, Arduino_Uno, BeagleBone-Black-Cape, Edgeberry_Cartridge, EuroCard160mmX100mm, Hammond_1593K_Enclosure, KiCad_MR_diagrams_large_parts, KiCad_MR_diagrams_small_parts, RaspberryPi-HAT, RaspberryPi-uHAT, STM32H7_DevEBox, STM32_Nucleo-64_Morpho, TI-LaunchPad-BoosterPack-20pin, TI-LaunchPad-BoosterPack-40pin, stm32f100-discovery-shield}` and `template/kicad.kicad_pro` (20 files, reason: CR LF line endings, the file equals the written file after reading in every other byte; KiCad writes LF with nlohmann; the files of this install carry CR LF) and `qa/data/eeschema/issue24360_project/issue24360_project.kicad_pro` (reason: no `meta.version`; KiCad adds it on load, so a save differs). The 1 different file is `qa/data/pcbnew/keepout_disallow/keepout_disallow.kicad_pro`: `rule_severities` has the key `keepout_disallow` at line 121 after `missing_courtyard`, where the sorted map puts it at line 86 after `items_not_allowed`; a hand edit. No `kicad-cli` command re-saves or migrates a project file, so the bytes of a written project file have no oracle.
- `Project file .kicad_pro` and its two new rows: cause: `kicad-cli` does not re-save or migrate a project file, and 1 corpus file (`keepout_disallow.kicad_pro`) was not written by KiCad. Proposed criterion: 312 identical, the 21 older files each explained, the different one explained; the two new rows close when the ported migration and default table reproduce the 21 older files after reading.

## Gates

Slice 1 on the merged head `74fcc64` (dev-next merged at `74fcc64`):

- `cargo test --release -j 4 --no-fail-fast -p kelvin-app -p kelvin-engine -p kelvin-cli`: 988 passed, 1 failed. The failure was the template test's folder naming (see Decisions); fixed in `4beddcc`.
- Template gate: every stock template (19) creates a project; each copied file is byte-equal to its template file; the file sets of Arduino_Uno, STM32_Nucleo-64_Morpho and Edgeberry_Cartridge equal KiCad's rules. kicad-cli has no new-project command, so KiCad's rules (`PROJECT_TEMPLATE::CreateProject`) are the reference.
- Archive gate: the archive file list equals the list from KiCad's rules for a project with every kind of file (plain and extra lists); unarchive gives the same files back and refuses entries that leave the folder.
- Lock and backup gate: lock file names and JSON content; backup names, dedup, the size limit.
- Bench (`scripts/bench.json` on jetson, 1,100 frames at 120 fps, scale 0.5; Intel UHD 770 because the adapter was not forced, machine under load from other streams): editor frame CPU p50 34.3 ms, p95 108.0 ms, 531 layout nodes. The manager over jetson (`manager_hover.json`, 600 frames): p50 22.3 ms, p95 51.6 ms, 257 layout nodes, before the canvas was left out; the start screen alone: p50 0.7 ms, p95 1.3 ms.

Snapshots (`D:/kelvin/snaps/project-manager/`), judged by eye:

| File | State |
| --- | --- |
| `start-empty-manager.png` | start screen, no recent projects |
| `start-one-manager.png` | one recent project |
| `start-many-manager.png` | nine recent projects, two missing |
| `start-many-manager-template.png` | Arduino_Uno chosen, a name typed |
| `start-many-manager-overwrite.png` | the overwrite question |
| `start-many-manager-error.png` | the form error and the missing-project prompt |
| `narrow-manager.png`, `narrow-manager-files.png` | 960 x 640, the minimum window |
| `pic-manager-files.png`, `jetson-manager-files.png` | the files pane: 5 rows; 21 rows |
| `pic-manager-locked.png` | KiCad's File Open Warning |
| `strip-new-project.png` | choose Arduino_Uno, type a name, Enter: the project is created and its board opens |
| `strip-files-tree.png` | open `libs`, then `pic_programmer_fp.pretty` |

## Remains

- Slice 2 remains: import of non-KiCad projects through the importer streams, the jobset panel (the jobset file model is in `crates/engine/src/jobs/jobset.rs`; running waits for cli-jobs), local history (incremental backups) and git status after vcs merges.
- Template selector (`dialog_template_selector`, partial): the recent-templates list, the search box, the All/User/System/Other filter, Browse and Clear of another template folder, Go Back.
- Slice 3: the PCM panel in the app; network downloads; schema validation; library auto-add; remote symbol providers if 10.0.8 ships them.
- Editors that Kelvin lacks (symbol, footprint, drawing sheet, Gerber viewer) open their files with the system's application from the tree.
- Parity rows owned by project-manager: `docs/parity/05-actions-apps.md` (new, open, close, demo, archive, unarchive, browse: done in slice 1; jobset actions: slice 2), `11-dialogs.md` (template selector: slice 1; jobset dialogs; PCM dialogs; start wizard, maintenance, update notice), `12-programs.md` (tree, templates, PCM, update manager, start wizard, remote providers), `13-core.md` (archiver: done; atomic save and lock: lock done), `08-formats.md` (autosave, backup zip and lock: zip backup and lock done).

## Snapshot tooling

`D:/kelvin/project-manager/`: `fixture.sh` writes settings homes under `D:/kelvin/tmp/project-manager/home-{empty,one,many}`; `snap.sh` and `strip.sh` set `KICAD_CONFIG_HOME` and `KICAD_DOCUMENTS_HOME` to one of them (`HOME_SET`); `snap-all.sh` writes every state and strip; `gate.sh` runs the build, the full tests, the snapshots and the bench; `step.sh` the engine tests, the build, the snapshots and the manager bench.

### The tree's file rows (lane shell, 2026-11-19, 21:36)

- Who: the engineer who keeps the project folder in order (an output folder for plots, a renamed export, a stale plot deleted). How often: now and then. Shortest path: right-click the row, pick the row; the name question has the input focused, Enter commits, Esc cancels.
- Rows (`PROJECT_TREE_PANE::onRight` flags, one row selected): Switch to this Project (another project file), New Directory... and Open Directory in File Explorer (a folder), Edit in a Text Editor (every kind except folders, zip, pdf and jobset files), Rename File... and Delete (`CanDelete`: not folders, project, schematic, board, drawing sheet, footprint, symbol library or design rules files), then Version Control. Windows says "Delete" and the others "Move to Trash", as KiCad does.
- Rename: the new name goes in the file's folder; a name without the extension of the file's kind needs a second Enter ("Changing file extension will change file type"). New Directory: an empty name ends the question; a failure (the directory exists) stays under the input. Delete moves to the recycle bin through the system's own command (PowerShell `SendToRecycleBin`, Finder, `gio trash`); a failure shows KiCad's "Can not move ... to recycle bin" with the cause.
- Edit in a Text Editor: `system.text_editor`, else `EDITOR`; with neither, the system's application for the file (KiCad asks for a program with a file chooser).
- Test `the_project_tree_menu_offers_the_rows_that_kicad_allows_for_each_kind_and_renames_and_creates_in_the_folder`. Snapshots judged (`D:/kelvin/snaps/project-manager/`): `t-manager-tree-menu.png`, `t-manager-tree-rename.png`, `t-manager-tree-folder.png`. Faults found by looking: the two first scenes showed no menu on the reference project (no changeable file there; a private copy with a text file and a pdf is `D:/kelvin/shell/projects/pic_tree`). `design-slop` audit: clean, the menu and the question are the manager's own.
- Open: Run Jobs (needs a jobset runner in the app), selection of several rows, the file chooser for the text editor.

### The tree: several rows, the editor chooser, Run Jobs (lane shell, 2026-11-20, task note before the code)

- Who: the engineer who clears or edits a set of files in the project folder (three stale plots, two netlists to compare in an editor), and the one who runs a jobset for a release. How often: a few times a project; Run Jobs once per release. Shortest path: Ctrl+click or Shift+click the rows, right-click, pick the row. Run Jobs: right-click the `.kicad_jobset` row, Run Jobs, and the toast names the result.
- KiCad's function list (`PROJECT_TREE_PANE::onRight` with `GetSelectedData`, `onOpenSelectedFileWithTextEditor`, `PGM_BASE::GetTextEditor`, `AskUserForPreferredEditor`): the menu rows come from one loop over the selection; more than one row removes Switch to this Project, New Directory and Rename; Open Directories, Edit in a Text Editor and Delete act on every selected row; Run Jobs shows for one selected jobset file. With no editor set (`system.text_editor`, `EDITOR`) KiCad says "No default editor found, you must choose one." and shows the file chooser "Select Preferred Editor" (`*.exe` on Windows); the choice is saved to `system.text_editor`; a cancel shows "No text editor selected in KiCad.  Please choose one."
- Selection: a plain click activates the row and selects it alone (as before); Ctrl or Cmd toggles a row; Shift selects the rows between the last click and this one; a right click on a row outside the selection selects that row. The selected rows have the accent wash.
- Differences from KiCad, each with its reason:
  1. KiCad's loop sets `can_delete` and `can_rename` from each row in turn, so the last row of a selection decides. Kelvin keeps this (a ported behaviour, tested). Rename is not offered for more than one row: KiCad's own handler `onRenameFile` returns for a selection of more than one, so the row would do nothing.
  2. `onRunSelectedJobsFile` of 10.0.8 has an empty body: KiCad's Run Jobs row does nothing, and the jobset runs from the jobset editor. Kelvin runs the jobset, on the orders of the orchestrator of 2026-11-20 00:20, through the CLI's own entry (`kelvin_cli::cli::execute` with `jobset run -f <file> <project>`), so the app and `kicad-cli jobset run` share one runner and the gate `cli-jobs-compare jobset` does not move. The order said to move the runner into `kelvin-engine`; I did not, because the runner needs `run_job`, which calls the render crate and the CLI's own job table, and the app may import the CLI crate (`AGENTS.md`, layout table). Nothing moves, so lane output has no change to take over. The run is on a thread; the result is a toast with the counts, or a card with the errors.
  3. KiCad shows the information box and then the chooser. Kelvin shows one card with the sentence and the buttons Cancel and Choose Editor..., then the chooser.
- Tests: `several_rows_of_the_tree_are_selected_and_the_menu_takes_the_rows_that_kicad_allows_for_the_selection`, `run_jobs_runs_the_jobset_of_the_tree_and_names_the_result_or_the_failure`.
