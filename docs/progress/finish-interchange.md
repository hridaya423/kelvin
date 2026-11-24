# Finish: interchange

## Closed
- `Database library: Excel and PostgreSQL drivers` (new row, split from the drivers row): Excel `.xls`, Access, dBASE and PostgreSQL 16 (private server from the installed binaries, port 55432) pass the QA cases. See `docs/parity/08-formats.md`.

- `Choose Project to Import` dialog: Up and Down step the list (`shell/confirm.rs`, test in `confirm_tests.rs`).
- IPC API rows `SaveSelectionToString`, `FlipItems`, the IPC route and the project import: ledger notes closed after the duplicate semantics of `CLIPBOARD_IO::SaveSelection` and `PCB_GENERATOR::Flip` were ported (tests in `pcb_clipboard_tests.rs`, `pcb_generators_tests.rs`).
- Pictures of the importers and the board (`unverified:` notes of EasyEDA and gEDA rows): `sch/wx_image/` writes the PNG of `wxImage::SaveFile` byte for byte (27 fixtures against wxPython 3.3.3, libz-sys for zlib 1.3.1); an image keeps the bytes of its file; `Rescale` is `wxImage::Scale` of quality normal (54 cases against wx). Engine tests 2731 pass, render 63 pass, `cargo xtask comments` 0.
- `Project import of non-KiCad projects`: note closed (no oracle exists; port follows the source), file-dialog difference in `docs/polish-list.md`.

- `IPC API command RunAction` (done, 2026-11-24): the 555 KiCad actions of the common and board lists (the earlier count of 551 left out the five `eeschema.Interactive.increment*` actions that the common list holds) each run or sit on a written list: `shell/api_actions.rs` (`special_handler`, the menu route `target_of`, `NO_EFFECT` with 37 names and one reason each, `NOT_PORTED` empty). New port: `board_text.increment` (`EDIT_TOOL::Increment` for board texts). The test `every_kicad_action_of_the_board_editor_runs_or_is_on_a_written_list` proves the split.
- `IPC API command InteractiveMoveItems` (done, 2026-11-24): the move tool stages the move in the commit of the API client (`ApiServer::stage_call`); the history gets one entry at EndCommit, none at the click. Tests in `kelvin-api` and `kelvin-app`.
- `Database library: SQL Server driver and data source names` (done, 2026-11-24): SQL Server 2022 in container `kelvin-mssql` (image digest `sha256:4525e3ef...7e13b7f`, port 51433 on 127.0.0.1, 3 GB). 8 of 8 QA cases through the driver `ODBC Driver 17 for SQL Server`: 4 by connection string, 4 by the user data source name `kelvin-test-mssql`; 1 of 1 column-type test. No engine change. Container, volume and data source name removed; the registry under `HKCU\Software\ODBC\ODBC.INI` equals its state before the run. The Docker credential helper fails in session 0, so the image came through the Docker API with an empty `X-Registry-Auth`.

## For the orchestrator
- `InteractiveMoveItems`, cancelled move: KiCad 10.0.8 `EDIT_TOOL::doMoveSelection` does not revert an API commit on cancel and leaves the items displaced, while `board_commands.proto` says the tool rolls the commit back. Kelvin follows the proto comment (items back, nothing staged). Say if this needs an entry in `docs/deviations.md`.
- `InteractiveMoveItems`: the scene shows the staged move until the commit ends; the engine moves the items at EndCommit. A client that never ends a commit leaves the move staged, as KiCad does.

## Open, with the reason
- `Python scripting: plugin runner of the IPC route` (now partial): the five wx plugins need one Python with wx and `kipy`; the KiCad Python has no `kipy`, `protobuf` or `pynng`, and installing them needs the network.
- JPEG decoder is not libjpeg (up to 3 levels): `docs/polish-list.md`.
- `Database library: ODBC manager of Linux and macOS`: needs Linux and macOS runs; WSL has no unixODBC and no Rust, and the downloads need the network.

Scratch PostgreSQL: `C:/kelvin-build/tmp-interchange/pg16` (stopped at the end of the session).
