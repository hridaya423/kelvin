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

STATUS_TABLE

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
