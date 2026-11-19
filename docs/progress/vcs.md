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
| `14-unassigned.md` 411, 412, 413: Git Authentication Required, Git Repository, Git repos panel | `common/dialogs/git/` | open | Dialogs. The commands take the address, the user name, and the connection type (`vcs.remote`); the system credential helper holds secrets. The panel settings (author name, e-mail, update interval) have no store before the UI stream. |
| `14-unassigned.md` 414: Project manager VCS (init, clone, commit, branch, switch, push, pull, revert, status in tree) | `common/git/`, `kicad/project_tree.cpp` | partial | The model behind each menu item is done and tested (queries and commands above, `vcs.changes` for the commit dialog list, `vcs.status` for the tree icons). The tree and its menus are open: they need the UI. Resolve conflict is a stub in KiCad. |
| `12-programs.md` 185, `14-unassigned.md` 415: Board merge for version control (`kigit_pcb_merge`) | `pcbnew/git/kigit_pcb_merge.cpp` | done | Gate = `cargo xtask vcs` case pcb-merge (a real `git merge` conflict, the three index stages, the three sets) and `vcs::tests_merge` (6 tests: the sets, the walk that stops at the shorter set, the item comparisons, footprints through their pads, a parse error, the three stages). KiCad 10.0.8 calls `KIGIT_PCB_MERGE` nowhere; the port answers the query `vcs.pcb_merge`. |
| `14-unassigned.md` 380: Clone Project from Repository | `kicad_manager_actions.cpp` | partial | `vcs.clone` and `clone_repository` are done and tested against a bare repository; the dialog and the open of the cloned project are open (UI). |
| `13-core.md` 134, `14-unassigned.md` 358: Local history core | `common/local_history.cpp` | done | Gate = `cargo xtask vcs` cases history-snapshot-and-restore, history-savers, history-size-limit, and `vcs::tests_history`, `vcs::tests_savers`, `core::vcs_tests`: init, full project snapshot, file snapshot with the change lines, locks, tags (`Save_<type>_N`, `Last_Save_<type>`), `HeadNewerThanLastSave`, `CommitDuplicateOfLastSave`, snapshot list, restore (lock check, pre-restore backup, overlay with rollback, post-restore snapshot), the saver registry and its runners, the autosave files and the stale ones, the mirror-mode background commit, `EnforceSizeLimit` (git repack in place of the libgit2 pack builder), and the settings paths of the history and the autosave root. The two QA cases of `test_local_history_autosave_walk.cpp` (a self-referencing link, a link out of the root) are in `vcs::tests_savers`. An editor registers its saver through `HistoryManager`; the editors of the app call it when they save. |
| `14-unassigned.md` 359: Local history pane | `kicad/local_history_pane.cpp` | open | UI. The data of the pane is `vcs.history`; the restore button is `vcs.history_restore`. |
| `14-unassigned.md` 356, 357: Restore Project from Local History, Local History (actions) | `kicad_manager_actions.cpp` | partial | `vcs.history_restore` and `vcs.history` are the commands behind both; the actions and menu entries are open (UI). |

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

## Remaining, with reasons

- UI rows (dialogs, project tree menus, history pane, manager actions): they need the Rune UI. The commands and queries above are the model behind each.
- Credential storage: the secret store is ported (`secrets.rs`) and a stored HTTPS login answers Git; its two tests do not run on this machine (see "Lane base"). The key paths of `GIT_CONFIG_HANDLER` belong to the repository dialogs of the UI. `is_private_key_encrypted` is ported for the UI to use.
- Periodic status and remote update (`panel_git_repos` interval, `GIT_SYNC_HANDLER`): the handler is a stub in KiCad and the timer belongs to the UI.
- The UI under `crates/app/src/vcs/` (rule 13 of `docs/briefs/lanes.md`): the commit dialog, the branch and remote dialogs, the history pane, the status marks, and one function for the project tree of lane `shell`. Next vcs slice.

## Gate numbers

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

