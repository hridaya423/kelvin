# Stream vcs

Branch: `t3/vcs-git-worktree-tests`. Build dir: `CARGO_TARGET_DIR=C:/kelvin-build/target-vcs`. Temporary repositories: `D:/kelvin/tmp/vcs`. Integration branch: `dev-next`.

Gate: unit tests of `crates/engine/src/vcs/` and `crates/engine/src/core/vcs_tests.rs`. Each query test compares the engine result with the output of plain `git` on a repository that the test creates. No test contacts a network: a remote is a bare repository in `D:/kelvin/tmp/vcs`.

Test command: `CARGO_TARGET_DIR=C:/kelvin-build/target-vcs TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask`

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
- Core queries: `vcs.repository`, `vcs.status`, `vcs.log`, `vcs.diff`, `vcs.branches`, `vcs.changes`, `vcs.history`.
- Core commands: `vcs.init`, `vcs.add`, `vcs.remove_from_index`, `vcs.commit`, `vcs.amend`, `vcs.branch`, `vcs.switch`, `vcs.revert`, `vcs.remote`, `vcs.fetch`, `vcs.pull`, `vcs.push`, `vcs.reset_to_upstream`, `vcs.rebase`, `vcs.clone`, `vcs.history_snapshot`, `vcs.history_restore`, `vcs.history_tag_save`.
- `ArgKind::Texts` and `Args::texts` (a list of strings) are new in `core/args.rs`.

## Parity rows

| Row | File | Status | Gate or reason |
| --- | --- | --- | --- |
| `13-core.md` 135, `14-unassigned.md` 410: Git integration core | `common/git/` | partial | Done, gate = `vcs::tests`, `vcs::tests_remote`, `core::vcs_tests`: status, add, remove from index, commit, amend, revert, branch, switch, init, remote setup, fetch, pull (up to date, fast-forward, merge, rebase, conflict, dirty), push (first push, rejected, force), reset to upstream, rebase onto upstream, clone, diff, `GetDifferentFiles`, `HasLocalCommits`, remote name rules, key encryption test (QA vectors of `test_kigit_common.cpp`), `RemoveVCS`. Open: `GIT_COMPARE_HANDLER` and `git_remove_vcs_handler.cpp` are empty files in KiCad 10.0.8. `GIT_RESOLVE_CONFLICT_HANDLER` and `GIT_SYNC_HANDLER` are stubs in KiCad that return true; they have no port. Open with reason: the credential and repository dialogs (rows 411 and 412) and the periodic status timer need the UI; `kigit_orphan_registry` (the registry of repositories that libgit2 left open) has no meaning without libgit2. |
| `14-unassigned.md` 411, 412, 413: Git Authentication Required, Git Repository, Git repos panel | `common/dialogs/git/` | open | Dialogs. The commands take the address, the user name, and the connection type (`vcs.remote`); the system credential helper holds secrets. The panel settings (author name, e-mail, update interval) have no store before the UI stream. |
| `14-unassigned.md` 414: Project manager VCS (init, clone, commit, branch, switch, push, pull, revert, status in tree) | `common/git/`, `kicad/project_tree.cpp` | partial | The model behind each menu item is done and tested (queries and commands above, `vcs.changes` for the commit dialog list, `vcs.status` for the tree icons). The tree and its menus are open: they need the UI. Resolve conflict is a stub in KiCad. |
| `14-unassigned.md` 415: Board merge for version control (`kigit_pcb_merge`) | `pcbnew/git/kigit_pcb_merge.cpp` | open | It needs the board item model and `BOARD_ITEM` comparison of the PCB stream; it is outside the owned paths. |
| `14-unassigned.md` 380: Clone Project from Repository | `kicad_manager_actions.cpp` | partial | `vcs.clone` and `clone_repository` are done and tested against a bare repository; the dialog and the open of the cloned project are open (UI). |
| `13-core.md` 134, `14-unassigned.md` 358: Local history core | `common/local_history.cpp` | partial | Done, gate = `vcs::tests_history`, `core::vcs_tests`: init, full project snapshot, file snapshot with the change lines, locks, tags (`Save_<type>_N`, `Last_Save_<type>`), `HeadNewerThanLastSave`, `CommitDuplicateOfLastSave`, snapshot list, restore (lock check, pre-restore backup, overlay with rollback, post-restore snapshot). Open: the saver registry and the autosave files (`RegisterSaver`, `RunRegisteredSavers*`, `FindStaleAutosaveFiles`) because they call the editor frames; `EnforceSizeLimit` (it rebuilds pack files with libgit2); the snapshot of the default history directory in the user directory. |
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

## Remaining, with reasons

REMAINING

## Gate numbers

NUMBERS

## Paused 2026-11-17 20:52 (memory limit, orchestrator order)

- Last: merged `dev-next`, added `RemoveVCS` as `vcs.remove`, started the engine tests (`vcs-build3.log`) and stopped them when the order came. The earlier merged-head run (`vcs-full1.log`, killed by a T3 restart) showed 4 `tests_remote` failures (`the_first_push_of_a_branch_sets_its_upstream`, `a_merge_with_unstaged_changes_is_refused`, `a_pull_merges_diverged_branches`, `a_conflicting_pull_leaves_the_repository_as_it_was`) with no message read yet; the earlier run before the merge passed all except the first one, which the test fix addresses. No gate numbers for the merged head exist yet.
- Next: read the failure messages, fix the tests or the code, run the full command from the top of this file on the merged head, write the numbers into "Gate numbers" and the status of the remaining items into "Remaining, with reasons" (both are still placeholders), and send the slice report.
- First command: `CARGO_TARGET_DIR=C:/kelvin-build/target-vcs TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo test -j 4 -p kelvin-engine --lib vcs` (about 10 minutes; read the `---- ... stdout ----` blocks of the failures).
