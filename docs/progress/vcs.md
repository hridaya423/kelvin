# Stream vcs

Scope `vcs` of lane interchange (`docs/progress/lane-interchange.md`), branch `t3/interchange-lane-port`. Build dir: `CARGO_TARGET_DIR=C:/kelvin-build/target-interchange`. Temporary repositories: `D:/kelvin/tmp/vcs` (unit tests) and `D:/kelvin/tmp/vcs-gate` (the gate). Integration branch: `dev-next`.

Gate: `cargo xtask vcs` (`xtask/src/vcs.rs`), and the unit tests of `crates/engine/src/vcs/` and `crates/engine/src/core/vcs_tests.rs`. Each of the 21 gate cases builds repositories with the `git` program, runs an engine function on one and the plain `git` command on a twin (or reads the answer of `git`), and compares the two states: symbolic HEAD, tree hash, index with modes and stages, status, and every file. Cases: status, log, diff, branches, commit-and-amend, switch, revert, clone, fetch, pull-up-to-date, pull-fast-forward, pull-merge, pull-rebase, pull-conflict, push, reset-to-upstream, rebase-onto-upstream, pcb-merge, history-snapshot-and-restore, history-savers, history-size-limit. No case or test contacts a network: a remote is a bare repository on drive D.

Gate command: `CARGO_TARGET_DIR=C:/kelvin-build/target-interchange CARGO_BUILD_JOBS=4 TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo xtask vcs`

Test command: `CARGO_TARGET_DIR=C:/kelvin-build/target-interchange TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask`

## Design

- KiCad calls libgit2. The port runs the `git` program (no new dependency). `Git` holds the directory (and, for the local history, a separate Git directory). `Repo` holds the working directory and the project prefix, so the pathspecs are relative to the working directory.
- Status flags are the libgit2 bits (`vcs::flags`). They come from `git status --porcelain=v2 -z --untracked-files=all --no-renames`, and `git ls-files` adds the unmodified files. `convert_status` keeps the precedence of `KIGIT_COMMON::ConvertStatus`.
- A commit uses the plumbing commands (`write-tree`, `commit-tree`, `update-ref`), as `LIBGIT_BACKEND::Commit` builds the tree and the commit itself. Hooks, signing, and message clean-up do not run, and the message is stored as given.
- A branch switch is `read-tree -m -u` (libgit2's safe checkout), then `symbolic-ref` or `update-ref`.
- Every command that talks to a remote runs with `GIT_SSH_COMMAND="ssh -o BatchMode=yes -o ConnectTimeout=10"` (unless the variable is set), `http.lowSpeedLimit`, and a wall-clock limit (`timeout` argument, 120 s default). `GIT_TERMINAL_PROMPT=0` always. The credential helper, the SSH agent, and the SSH configuration of the system answer a login.
- The commands of the repository change the repository, not the design. They are outside `Commit`, with no undo and no diff. `vcs_command(Option<&Engine>, name, args)` runs them. The CLI registers them as MCP tools next to the queries.

## Public API

- `vcs::Git`, `Repo` (`discover`, `prefix`, `workdir`, `git`, `current_hash`), `VcsError`, `is_within_project_path`.
- Status: `file_status`, `has_changed_files`, `current_branch_name`, `convert_status`, `flags`, `FileStatus`, `GitStatus`, `update_remote_status`.
- History: `log`, `diff`, `branch_names`, `project_dirs`, `different_files`, `has_local_commits`, `has_push_and_pull_remote`, `remote_name`, `remote_name_or_default`, `upstream_shorthand`, `format_commit_date`, `CommitDetails`, `DifferentFiles`.
- Index and commit: `user_config`, `add_to_index`, `remove_from_index`, `commit`, `amend`, `revert`, `commit_candidates`, `IndexChange`, `CommitError`, `UserConfig`.
- Branch: `create_branch`, `branch_exists`, `switch_to_branch`, `SwitchError`.
- Init: `is_repository`, `initialize_repository`, `InitResult`.
- Remote: `setup_remote`, `fetch`, `pull`, `push`, `reset_to_upstream`, `rebase_onto_upstream`, `clone_repository`, `conn_type`, `remote_url`, `is_private_key_encrypted`, `PullOutcome`, `PullResult`, `PushResult`, `ConnType`.
- Local history: `LocalHistory` (`new`, `at`, `init`, `history_exists`, `commit_snapshot`, `commit_full_project_snapshot`, `head_hash`, `tag_save`, `head_newer_than_last_save`, `commit_duplicate_of_last_save`, `snapshots`, `restore_commit`), `Snapshot`, `SnapshotResult`.
- Local history savers and autosave (`history_savers.rs`): `HistoryManager` (`register_saver`, `unregister_saver`, `run_registered_savers_and_commit`, `run_registered_savers_as_autosave_files`, `find_stale_autosave_files`, `remove_autosave_files`, `commit_pending`, `wait_for_pending_save`), `Saver`, `HistoryFileData`, `collect_autosave_file_pairs`.
- Size limit (`history_limit.rs`): `LocalHistory::enforce_size_limit`.
- Settings paths (`history_config.rs`): `HistoryConfig` (`from_settings`), `BackupLocation`, `project_key_suffix`, `local_history_dir`, `autosave_root`; `sha256::hash256_hex_string` for the project key.
- Secret store (`secrets.rs`): `store_secret`, `get_secret`, `delete_secret` on the Windows Credential Manager, the macOS keychain, and the Secret Service; a stored HTTPS login answers Git through a shell credential helper that reads the environment.
- Board merge (`pcb_merge.rs`): `compare_boards`, `merge_boards`, `merge_pcb_text`, `Repo::pcb_merge`, `PcbDifferences`, `PcbMerge`, `PcbMergeError`.
- Core queries: `vcs.repository`, `vcs.status`, `vcs.log`, `vcs.diff`, `vcs.branches`, `vcs.changes`, `vcs.history`, `vcs.pcb_merge`.
- Core commands: `vcs.init`, `vcs.remove`, `vcs.add`, `vcs.remove_from_index`, `vcs.commit`, `vcs.amend`, `vcs.branch`, `vcs.switch`, `vcs.revert`, `vcs.remote`, `vcs.fetch`, `vcs.pull`, `vcs.push`, `vcs.reset_to_upstream`, `vcs.rebase`, `vcs.clone`, `vcs.history_snapshot`, `vcs.history_restore`, `vcs.history_tag_save`.
- `ArgKind::Texts` and `Args::texts` (a list of strings) are new in `core/args.rs`.

## Parity rows

| Row | File | Status | Gate or reason |
| --- | --- | --- | --- |
| `13-core.md` 135, `14-unassigned.md` 410: Git integration core | `common/git/` | partial | Done, gate = `cargo xtask vcs` (17 of the 21 cases), `vcs::tests`, `vcs::tests_remote`, `core::vcs_tests`: status, add, remove from index, commit, amend, revert, branch, switch, init, remote setup, fetch, pull (up to date, fast-forward, merge, rebase, conflict, dirty), push (first push, rejected, force), reset to upstream, rebase onto upstream, clone, diff, `GetDifferentFiles`, `HasLocalCommits`, remote name rules, key encryption test (QA vectors of `test_kigit_common.cpp`), `RemoveVCS`. Open: `GIT_COMPARE_HANDLER` and `git_remove_vcs_handler.cpp` are empty files in KiCad 10.0.8. `GIT_RESOLVE_CONFLICT_HANDLER` and `GIT_SYNC_HANDLER` are stubs in KiCad that return true; they have no port. Open with reason: the credential and repository dialogs (rows 411 and 412) and the periodic status timer need the UI; `kigit_orphan_registry` (the registry of repositories that libgit2 left open) has no meaning without libgit2. The secret store (`KIPLATFORM::SECRETS`, the stored password of `KIGIT_COMMON::GetPassword`) is ported, and its two tests are `#[ignore]` here: they write to the Windows Credential Manager of the user (see "Lane base"). KiCad 10.0.8 has no schematic merge code. |
| `11-dialogs.md` 217, 218, 219, `14-unassigned.md` 411, 412, 413: Git Authentication Required, Git Repository, Git repos panel | `common/dialogs/git/` | partial, partial, open | The remote form of the panel sets the address (filled with the default remote, as `DIALOG_GIT_REPOSITORY` is) and the user name (`vcs.remote`); snapshot vcs-remote. Open: the password, token and SSH key fields, the connection type and name, and the preferences panel. Git's credential helper answers for passwords and keys. |
| `12-programs.md` 140, `14-unassigned.md` 414: Project manager VCS (init, clone, commit, branch, switch, push, pull, revert, status in tree) | `common/git/`, `kicad/project_tree.cpp` | partial | The version control panel does init, commit with KiCad's default checks and refusals, amend with the published-commit warning, branch, switch over every local and remote branch, push with KiCad's force-push question, pull, and the default remote; the nine scenes below are judged. Open: the clone dialog, revert, compare and conflict resolution (stubs in KiCad 10.0.8), and the status marks and menu in the project tree, which lane `shell` owns (`vcs::tree_entry`, `vcs::run_menu`). |
| `12-programs.md` 185, `14-unassigned.md` 415: Board merge for version control (`kigit_pcb_merge`) | `pcbnew/git/kigit_pcb_merge.cpp` | done | Gate = `cargo xtask vcs` case pcb-merge (a real `git merge` conflict, the three index stages, the three sets) and `vcs::tests_merge` (6 tests: the sets, the walk that stops at the shorter set, the item comparisons, footprints through their pads, a parse error, the three stages). KiCad 10.0.8 calls `KIGIT_PCB_MERGE` nowhere; the port answers the query `vcs.pcb_merge`. |
| `05-actions-apps.md` 52, `14-unassigned.md` 380: Clone Project from Repository | `kicad_manager_actions.cpp` | done (engine row 52), partial (380) | `vcs.clone` and `clone_repository` are done, `cargo xtask vcs` case clone against a bare repository; the dialog and the open of the cloned project are open. |
| `13-core.md` 134, `14-unassigned.md` 358: Local history core | `common/local_history.cpp` | done | Gate = `cargo xtask vcs` cases history-snapshot-and-restore, history-savers, history-size-limit, and `vcs::tests_history`, `vcs::tests_savers`, `core::vcs_tests`: init, full project snapshot, file snapshot with the change lines, locks, tags (`Save_<type>_N`, `Last_Save_<type>`), `HeadNewerThanLastSave`, `CommitDuplicateOfLastSave`, snapshot list, restore (lock check, pre-restore backup, overlay with rollback, post-restore snapshot), the saver registry and its runners, the autosave files and the stale ones, the mirror-mode background commit, `EnforceSizeLimit` (git repack in place of the libgit2 pack builder), and the settings paths of the history and the autosave root. The two QA cases of `test_local_history_autosave_walk.cpp` (a self-referencing link, a link out of the root) are in `vcs::tests_savers`. An editor registers its saver through `HistoryManager`; the editors of the app call it when they save. |
| `12-programs.md` 139, `14-unassigned.md` 359: Local history pane | `kicad/local_history_pane.cpp` | done | The Local history list of the panel: KiCad's time strings (test `a_snapshot_time_reads_as_the_local_history_pane_writes_it`), muted autosave rows, and Restore on each snapshot, which takes a snapshot first. Engine gate `cargo xtask vcs` case history-snapshot-and-restore; snapshots vcs-changes and vcs-dirty. |
| `05-actions-apps.md` 75, 76, `14-unassigned.md` 356, 357: Restore Project from Local History, Local History (actions) | `kicad_manager_actions.cpp` | done | `vcs.history_restore` and `vcs.history` (gate case history-snapshot-and-restore). Both actions are in the palette and open the version control panel on its Local history list. |

## Decisions

- No libgit2 binding: the brief says to use the `git` program. The behaviours of libgit2 that KiCad relies on map to plumbing commands (see Design).
- A pull merge has the message `Merge remote-tracking branch into <branch>`, as KiCad writes it, and a conflicting merge restores the state before the pull and returns `conflict`.
- `vcs.remote` never writes a password into the address. KiCad does for HTTPS; the system credential helper keeps secrets here.
- The local history keeps its Git directory in `<project>/.history/.git` with the project as working directory, as KiCad does with `git_repository_set_workdir`.
- A date prints in UTC (`getFormattedCommitDate` uses the local time zone, which no test can pin).

## Kept KiCad behaviours

- `vcs.commit` fails for a path that does not exist on disk. A deletion is staged with `vcs.remove_from_index`.
- The commit dialog list skips lock files, backup files, and `-backups` directories by name, and hides the files of other projects in the repository.
- The `.kicad_prl` rule of the commit dialog never fires in KiCad (`ConvertStatus` never returns UNTRACKED), so the port omits it.
- A restore overlays the snapshot and leaves files that the snapshot lacks, as `overlaySnapshotFiles` does.

## Lane base (2026-11-18)

The stream is now scope vcs of lane interchange (`docs/progress/lane-interchange.md`). The commits after `5ebfcd4f` (savers, size limit, settings paths, secret store, `xtask vcs`, board merge) compiled for the first time on the lane base. The first vcs slice of the lane gated them with `cargo xtask vcs` and added them to the rows and the public API above.

Two test decisions at the lane base:

- `tests_savers` size-limit test: it read the subject with `--format=%s`. Git folds the whole first paragraph into `%s`, and KiCad's snapshot message has no blank line after its first line (`local_history.cpp`, `"<title>: N files changed"` then `"
<path> a/d/u"` per file). The test now reads the first line of `%B`. The port was right.
- `secrets` tests `a_secret_goes_to_the_credential_manager_and_back` and `git_gets_the_stored_login_from_the_environment_and_nothing_on_the_command_line`: `#[ignore]`. They write to the Windows Credential Manager of the user who runs the tests, and in the lane session `CredWriteW` fails. The lane rules forbid a change to the system. Run them with `--ignored` on a machine where a test may write a credential.

## UI (lane round 2, rule 13: build first)

Code: `crates/app/src/vcs/` (`mod.rs` state, worker and the project tree function; `panel.rs` the panel; `scenes.rs` the `--snap` scenes). Shared edits, each the smallest: `main.rs` (`mod vcs`), `shell/mod.rs` (the `vcs` field, `pub waker`, `pub(crate) mod keymap`, `reopen`, a refresh after open and after save, the poll and the view hooks, one `run` arm, the scenes), `shell/keymap.rs` (three actions), `shell/hud.rs` (the branch in the identity pill), `shell/icons.rs` (`BRANCH`, `PUSH`, `PULL`), `setup/rule_editor/mod.rs` (`kit` is `pub`). Engine: `VcsProject` and `vcs_call` in `core/vcs.rs`.

Build: `CARGO_TARGET_DIR=D:/kelvin/target-interchange-app TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo build --release -j 4 -p kelvin-app`. Snapshots: `sh D:/kelvin/snaps/vcs/snap.sh [scene...]` (`SIZE`, `SCALE`); each scene runs on a fresh fixture from `D:/kelvin/snaps/vcs/make-fixture.sh` (pic_programmer with a remote, two more branches, a commit to push, a remote commit that the branch lacks, one staged change, one unstaged change, one new file).

Placement and decisions:

- The branch sits in the identity pill beside the project name, with the count of changed files. It opens the version control panel in the left slot below the pill; the layers panel or the sheet hierarchy comes back when it closes. The first build floated the panel over the layers panel, and the snapshots showed the layers panel cut in half below it. The palette has "Version control" and KiCad's "Local History" and "Restore Project from Local History..."; all three open the panel. KiCad's commit, switch and repository dialogs are sections of the panel: inline, no modal dialog.
- Git runs off the interface thread: `vcs_call` takes a `VcsProject` (the directory and the name) instead of the engine, and a worker thread runs the command and reads the repository again. Each Git process takes tens of milliseconds on Windows. The panel keeps its last answer while a refresh runs. A headless run (`--snap`) runs the job at once, so that a snapshot shows its result.
- The commands that rewrite project files (switch, pull, history restore; revert, reset and rebase when they get a control) are off while the design has edits that no save wrote, with the reason in the help: the open design is read again after them, and that would drop the edits. KiCad runs them and leaves the editors stale.
- Commit: the fields and checks of `DIALOG_GIT_COMMIT`: the files of `vcs.changes` with KiCad's status words (New, Modified, Deleted) and KiCad's default check (a file whose change is in the index), the message, the author as "Name <email>" split as `GetAuthorName` and `GetAuthorEmail` split it, and the button off with KiCad's two reasons ("Commit message cannot be empty", "Select at least one file to commit"). A select-all box replaces the multi-row check of the list. KiCad's question about unsaved editors (Save and Commit, Commit Anyway, Cancel) is an inline note with a Save button. The button names its count ("Commit 2 files").
- Amend: a check box in the commit form, off without a commit. It fills an empty message with the message of the last commit (`vcs.log` now returns the whole message) and lists the files of the last commit (`vcs.changes` with `amend`), as `onGitAmendCommit` does. KiCad's question "Amend Published Commit?" is an inline warning above the button when the upstream branch holds the last commit, and the button then reads "Amend anyway".
- Commit candidates: `vcs.changes` now leaves out the local history directory (`.history/`), as `onGitCommit` does with `fn.IsDir()` and a last directory that starts with `.history`. The first port missed that check; the snapshots showed `.history/` as a new file. Test: `commit_candidates_leave_out_lock_backup_and_outside_files`.
- Switch: every local and remote branch by name, with the first line and the time of its tip, and a name field, as `DIALOG_GIT_SWITCH`: an existing name switches, a new name creates the branch and switches ("Add"), and the current name is off. The list is the new `all` of `vcs.branches`, ported from `DIALOG_GIT_SWITCH::GetBranches` (`Repo::switch_branches`, test `the_switch_list_names_every_local_and_remote_branch`). `branches` stays `GetBranchNames` for the project tree's quick rows: it keys by commit time, so two branches at one tip show once there, as in KiCad. A press on a row switches at once (KiCad's double click). KiCad behaviour kept: a remote branch whose local branch exists checks out the remote's tree and leaves HEAD on the local branch (`SwitchToBranch`).
- Push: a push that the remote rejects as not a fast-forward asks KiCad's "Force Push?" question inline, in KiCad's words, with Cancel and Force push. Other failures show the error text.
- Remote: the address, filled with the default remote as `DIALOG_GIT_REPOSITORY` is, and a user name (`vcs.remote`). The button is off while neither changed. Passwords and keys stay with Git's credential helper.
- Local history: the snapshots of `vcs.history` with a Restore button on each row and no confirmation: the restore takes a snapshot first, so it can be undone.
- Interface text is in sentence case, without the ellipses of KiCad's menu labels, because no dialog follows.
- The project tree of lane `shell` (scope project-manager) gets `vcs::tree_entry(&State, path) -> (Option<Mark>, Vec<MenuRow>)` and `vcs::run_menu(&mut State, MenuAction)`: the status mark of a file, and the rows of KiCad's Version Control menu with its labels ("Push main to origin/main", "Pull from origin/main"), help texts, enable rules, the five quick branches and "Other branch". A row opens the panel on the part that does the job, or runs push, pull or a switch at once.
- Builds of the app go to drive D (`D:/kelvin/target-interchange-app`): drive C had 37.8 GB free on 2026-11-19, below the user's floor of 40 GB, and an app build takes about 4 GB.
- The panel uses the rune-kit `Kit` of the rule editor (`setup::rule_editor::kit`, made `pub`). Need for lane `shell`: the kit belongs in `theme`.

Snapshots judged by eye against `docs/design-bar.md` (2026-11-19, build of `e815ae15`), all under `D:/kelvin/snaps/vcs/`: `vcs-changes`, `vcs-ready`, `vcs-clean`, `vcs-amend`, `vcs-branches`, `vcs-remote`, `vcs-none`, `vcs-error` and `vcs-dirty` at `1440x900-1x`; `vcs-changes` and `vcs-error` at `1440x900-2x`; `vcs-changes` and `vcs-amend` at `960x640-1x`. The first build showed eight faults, each fixed and judged again: `.history/` offered as a change (engine), the panel over half of the layers panel, notes that ran past the edge or under the Save button, Restore not at the right edge, two left edges (8 and 12 px), a check mark for a partial selection, the switch list missing a branch (it used the time-keyed `GetBranchNames`), and no close button without a repository.


## Remaining, with reasons

- Next vcs round, from the orchestrator's message of 2026-11-19 06:58 (lane shell now shows the marks of `tree_entry` and runs `run_menu` from the project tree, on `dev` `734b928a`; it added `vcs::Info::prefix`). All four items are done (2026-11-19, lane interchange, see "Round 3: the project tree" below); the text stays for the record:
  1. The labels of `tree_entry` must be KiCad's strings exactly (`kicad/project_tree_pane.cpp`: "Add Project to Version Control...", "Other...").
  2. `Mark` needs the unchanged state (`KIGIT_COMMON::GIT_STATUS::GIT_STATUS_CURRENT`), which KiCad shows as a check mark.
  3. The menu needs the "Disable Git Integration" row, and the `git.enableGit` setting (`COMMON_SETTINGS::m_Git`) must be read.
  4. Row 140 of `12-programs.md`: its open item "status marks in the project tree" is done; update the row with the next merge.

- UI, after slice 1: "Disable Git Integration" (KiCad keeps it in the project's local settings, which the engine does not read yet); KiCad's periodic status timer and fetch; the password and SSH key fields of the repository and credentials dialogs; a cancel for a remote command (the time-out of 120 s stops it now); revert of a file from the panel; the conflict resolver and the diff view, which are a stub and a commented-out row in KiCad 10.0.8. The project tree itself belongs to lane `shell`.
- Credential storage: the secret store is ported (`secrets.rs`) and a stored HTTPS login answers Git; its two tests do not run on this machine (see "Lane base"). The key paths of `GIT_CONFIG_HANDLER` belong to the repository dialogs of the UI. `is_private_key_encrypted` is ported for the UI to use.
- Periodic status and remote update (`panel_git_repos` interval, `GIT_SYNC_HANDLER`): the handler is a stub in KiCad and the timer belongs to the UI.

## Gate numbers

Head `32f66a0b` (lane round 2, the panel slice and the merge of `dev-next` `505e56e2`, 2026-11-19): `cargo xtask vcs` 21 cases, 21 passed, 0 failed (the slowest case, pull-merge, 13.3 s). `cargo test -p kelvin-engine --lib vcs` on `e815ae15`: 78 passed, 2 ignored (new: `the_switch_list_names_every_local_and_remote_branch`, `a_call_without_the_engine_answers_every_query_as_the_engine_does`; the candidates test now holds a nested `.history` repository). The lane test suite on `32f66a0b`: 1,497 passed, 0 failed, 2 ignored. App: the tests of `crates/app/src/vcs/mod.rs` (`a_snapshot_time_reads_as_the_local_history_pane_writes_it`, `the_author_field_splits_as_kicad_reads_it`) run with `cargo test --release -p kelvin-app`.

Head `056d688a` (lane round 1, 2026-11-19): `cargo xtask vcs` 21 cases, 21 passed, 0 failed (the slowest case, push, 8.5 s). The lane test suite: 1,242 passed, 0 failed, 2 ignored (the two secret store tests). The vcs share: 75 passed (`vcs::tests` 27, `vcs::tests_remote` 16, `vcs::tests_savers` 13, `vcs::tests_history` 8, `vcs::tests_merge` 6, `core::vcs_tests` 3, `vcs::secrets` 2) and 2 ignored.

Earlier, on the stream:

Head `866d893` (merge of `dev-next` at `a24ac4c`, pcb-edit slice 1 and drc-rule-editor slice 1 included). Command: the full test command at the top. Result: exit 0, 1,023 tests passed, 0 failed.

| Binary | Passed |
| --- | --- |
| `kelvin-cli` lib | 14 |
| `kelvin` main | 1 |
| `kelvin-cli` tests/mcp | 1 |
| `kelvin-engine` lib | 984 |
| engine tests/font_expand_text_vars | 12 |
| engine tests/font_kicad_tests | 6 |
| engine tests/font_oracle | 3 |
| `xtask` | 2 |

The vcs share of the 984 engine tests: 54 (`vcs::tests` 27, `vcs::tests_remote` 16, `vcs::tests_history` 8, `core::vcs_tests` 3; run `cargo test -p kelvin-engine --lib vcs`). The vcs run alone took 882 s on the loaded machine, because each test starts many `git` processes. Each query test compares the engine result with plain `git` output on a repository under `D:/kelvin/tmp/vcs`; remotes are bare repositories there.

History of the run: three earlier runs found test-expectation errors only (a wrong leap-day timestamp, a file count, a message split, CRLF from the global `core.autocrlf=true` of this machine, a bare repository HEAD, a 60 s limit on a clone). One code change followed from them: the history repository sets `core.autocrlf=false`, so a restore returns the bytes that a snapshot took.


## Round 3: the project tree (2026-11-19)

Source: `kicad/project_tree_pane.cpp` (`onRight`, `onGitRemoveVCS`), `kicad/project_tree.cpp` (the status images),
`common/git/git_status_handler.cpp` (`ConvertStatus`).

1. Labels of `tree_entry` are KiCad's: "Add Project to Version Control...", "Configure Default Remote...", "Commit
   Project...", "Amend Last Commit...", "Push <branch> to <upstream>", "Pull from <upstream>", "Commit File...", the
   branch names, "Other...", and "Disable Git Integration" / "Enable Git Integration". The test
   `the_project_tree_marks_files_from_the_repository_root_and_its_menu_runs_kicads_version_control_rows` lists them.
2. `Mark::Current` (`GIT_STATUS_CURRENT`, from the engine's `current`) shows as KiCad's check mark in the tree, in the
   green of the theme (`c.wire`), with the help "Unchanged". Test `a_file_that_git_reports_unchanged_shows_the_check_mark`.
3. The menu follows both settings. New engine functions `vcs::git_enabled` (`COMMON_SETTINGS::m_Git.enableGit`, key
   `git.enableGit`), `vcs::integration_disabled` and `vcs::set_integration_disabled` (`m_GitIntegrationDisabled`, key
   `git.integration_disabled` of the project's `.kicad_prl`, other local settings kept; test
   `vcs::integration::tests::the_preference_is_stored_in_the_local_settings_and_nothing_else_changes`). With `enableGit`
   off the panel binds no repository (`Info::git_off`), the tree has no mark and no Version Control submenu, and a file with
   no other row pops up no menu (KiCad pops up only a menu that has items). With the integration disabled, `Info` is empty
   as KiCad's released repository is: Add Project is on, the rest is off, and the last row reads "Enable Git Integration"
   and is on (`vcs_can_remove = has_repo || disabled`). The row flips the preference and reads the repository again
   (`State::vcs_toggle_integration`). Test `the_version_control_menu_follows_the_git_settings`.
4. Row 140 of `12-programs.md` (and its twin in `14-unassigned.md`) is updated.

Difference from KiCad (accepted by the orchestrator, 2026-11-19): KiCad nests the branches in a "Switch to Branch" submenu; the shell's menu has one level, so the branches
stand in the list after Commit File, as before. The help text of a branch row is the generic one ("Switch to a different
branch"), not "Switch to branch <name>": the menu shows a help text only for a row that is off, and a branch row is never off.

Gate: `cargo test --release -p kelvin-app -- manager_tests vcs`: 7 passed, 0 failed. `cargo test -p kelvin-engine --lib
vcs::`: 75 passed, 0 failed, 2 ignored (the two secret-store tests). Snapshots, judged
(`D:/kelvin/snaps/interchange-vcs/`, scripts `D:/kelvin/tmp/ic-vcs-snaps.sh` and `ic-vcs-fixture.sh`, copies of lane
shell's with this lane's paths): `vcs-manager-files.png` (M on the board and on `pic_sockets.kicad_sch`, the arrow up on the
schematic, A on `assembly.md`, the green check on `pic_programmer.kicad_sym`, all aligned in one column) and
`vcs-manager-vcs-menu.png` (KiCad's labels, the separators of `onRight`, "Disable Git Integration" last). No fault against
`docs/design-bar.md` found.

## Round 4: sign-in fields and Git preferences (2026-11-20, task note before code)

Rows: `11-dialogs.md` 217 (Git Authentication Required), 218 (Git Repository), 219 (Git repos panel); `14-unassigned.md` 411 to 413.

Who and how often. An engineer who connects a project to a Git host for the first time (once per project), and the same engineer when a push says "authentication failed" (a few times a year, after a token expires). Preferences (Git tracking on or off, author, update interval) change once per machine.

Shortest path. Click "Set remote" in the panel. Type or paste the address. The panel reads the connection type from the address (HTTPS, SSH or a path) and shows only the fields of that type: HTTPS asks for the user name and the password or token; SSH asks for the key file, filled with the first of `~/.ssh/id_rsa`, `id_dsa`, `id_ecdsa` that exists (as `DIALOG_GIT_REPOSITORY`), and for the key password only when the key is encrypted (`is_private_key_encrypted`); a path asks for nothing more. One button, "Set remote", does it. The password goes to the system credential store at once and is never shown again or written to a file. The Git preferences are one more section of the same panel, reached from a "Preferences" link in the header; the fields write at once (no OK button).

Why not KiCad's dialog flow. KiCad asks for a password in a modal "Authentication Required" dialog when a push fails. Kelvin runs `git` without a prompt, so it cannot stop in the middle of a push. The fields sit where the address is, before the first push; a failed push names the cause and offers the one command that fixes it ("Set remote").

States to design: no repository; no remote; HTTPS without a user name; a stored password exists (field shows "Saved in the system credential store", a Replace link); SSH key missing on disk; encrypted key without a password; busy; the credential store refuses (error under the field); Git tracking off (the section says so, with the one switch).

### Round 4 result (2026-11-20)

Done: the remote form holds the sign-in (connection type, HTTPS user name and password or token, SSH key file with Browse, key password for an encrypted key) and a Preferences section holds the Git preferences. Engine: `vcs.remote` takes `password`, `ssh_key`, `ssh_key_password` and refuses a bad sign-in before it changes the remote; `vcs.repository` reports `connection`, `remote_user`, `has_password`, `ssh_key`, `ssh_key_has_password`, `default_ssh_key`; new `vcs/preferences.rs` (the `m_Git` block of `kicad_common.json`, the `git.repositories` entry of a key, the default key search) and `vcs/ssh.rs` (`-i` and `SSH_ASKPASS`). App: the update interval drives a fetch (`vcs_tick`), and a project with Git tracking off or Git integration off shows a note with the one button that turns it on.

Evidence. `cargo xtask vcs`: 21 cases, 21 passed, 0 failed. Engine `vcs::` and `core::vcs`: 84 passed, 2 ignored. App: 155 passed, 0 failed (3 new). `cargo xtask comments`: 0 forbidden. The `SSH_ASKPASS` mechanism: `ssh-keygen -y` on an encrypted key with the askpass script (`.cmd`) printed the public key with the Git for Windows build; the Windows OpenSSH build refused the scratch key for its file permissions, so only the first build is checked.

Snapshots judged (`D:/kelvin/snaps/interchange-vcs4/`, script `snap.sh`; contact sheets `sheet.png`, `sheet2.png`, `sheet3.png`): faults found and corrected: sync line and links on one row wrapped badly (links moved to a row of their own); the switch and checkbox descriptions ran past the panel edge (description moved under the label, as plain text); a disabled "Set remote" gave no reason (the reason shows beside the button, except for "default remote" and the missing-key case that the field already names); the key placeholder was clipped; a local path scene was mislabelled SSH (KiCad reads an address that ends in `.git` as SSH; the Connection control overrides it). `design-slop` audit: no gradient, glow, glass, pill, icon card or emoji; one accent. Two echoes removed (the key password note shows only with the key password field; the author hint that restated the checkbox). Not fixed: a long address is clipped at the field edge (P3).

Kept deviations and open parts: no modal "Authentication Required" dialog (Kelvin never prompts); no repository `name` field and no table of every repository (Kelvin keeps one default remote, `origin`, for the open project); the HTTPS and SSH logins were not tried against a live server.

## Size limit: the folder swap (2026-11-20, round 31 of the orchestrator)

Fault: `LocalHistory::enforce_size_limit` dropped the results of `rename`, `rename` and `remove_dir_all`. On Windows a scanner or an indexer can hold a file of the old folder for a moment, so `remove_dir_all` failed and a complete copy of the old history stayed beside the project for ever (the test `the_size_limit_keeps_the_newest_commits_and_the_tagged_ones` failed once under load for this reason).

KiCad (`common/local_history.cpp`, `LOCAL_HISTORY::EnforceSizeLimit`, the end of the function) does the same: `wxRenameFile( hist, backupOld ); wxRenameFile( trimPath, hist ); wxFileName::Rmdir( backupOld, wxPATH_RMDIR_RECURSIVE ); return true;` with no check. Kelvin differs on purpose, because the swap can lose the history or leave a second copy:

- If the first rename fails, the trim folder is removed and the call returns false; the history is untouched.
- If the second rename fails, the old folder is moved back, the trim folder is removed, and the call returns false.
- The old folder is removed with a bounded retry (five tries, pauses of 0, 50, 100, 200 and 400 ms). If it still cannot be removed, the call still returns true (the history is the trimmed one) and the leftover waits for the next call.
- At the start of every call (`recover_interrupted_swap`), a `.history_old` or `.history_trim` that an earlier run left is removed. If the `.history` folder is missing and `.history_old` exists (a run died between the two renames), `.history_old` is moved back first.

Tests (`vcs::tests_savers`): `a_leftover_old_folder_that_cannot_be_removed_leaves_the_history_whole_and_the_next_call_removes_it` (on Windows a file of `.history_old` is held open with a share mode that forbids deletion; the call must leave 6 commits and a clean `fsck`, and the call after the release must remove the leftover and trim), and `an_interrupted_swap_that_lost_the_history_folder_is_restored_from_the_old_one`. The first test cannot hold a file of the old folder during the call itself (the old folder only exists after the first rename), so it holds a file of a leftover old folder; the code path that it covers is the same (the removal fails, the next call removes the rest). `vcs::tests_savers`: 15 passed, 3 of 3 runs.

Gate scratch names (same round): `xtask vcs` now works in `$TMP/vcs-gate-<pid>` and removes it when all cases pass.

