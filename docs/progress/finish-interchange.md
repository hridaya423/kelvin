# Finish: interchange

## Closed
- `Database library: Excel and PostgreSQL drivers` (new row, split from the drivers row): Excel `.xls`, Access, dBASE and PostgreSQL 16 (private server from the installed binaries, port 55432) pass the QA cases. See `docs/parity/08-formats.md`.

- `Choose Project to Import` dialog: Up and Down step the list (`shell/confirm.rs`, test in `confirm_tests.rs`).
- IPC API rows `SaveSelectionToString`, `FlipItems`, the IPC route and the project import: ledger notes closed after the duplicate semantics of `CLIPBOARD_IO::SaveSelection` and `PCB_GENERATOR::Flip` were ported (tests in `pcb_clipboard_tests.rs`, `pcb_generators_tests.rs`).
- Pictures of the importers and the board (`unverified:` notes of EasyEDA and gEDA rows): `sch/wx_image/` writes the PNG of `wxImage::SaveFile` byte for byte (27 fixtures against wxPython 3.3.3, libz-sys for zlib 1.3.1); an image keeps the bytes of its file; `Rescale` is `wxImage::Scale` of quality normal (54 cases against wx). Engine tests 2731 pass, render 63 pass, `cargo xtask comments` 0.
- `Project import of non-KiCad projects`: note closed (no oracle exists; port follows the source), file-dialog difference in `docs/polish-list.md`.

## Open, with the reason
- `IPC API command InteractiveMoveItems` (now partial): KiCad stages the move in the commit of the API client; Kelvin's move tool writes its own undo entry.
- `IPC API command RunAction` (now partial): 154 of 551 KiCad action names have no action in Kelvin's key map, so they answer RAS_INVALID.
- `Python scripting: plugin runner of the IPC route` (now partial): the five wx plugins need one Python with wx and `kipy`; the KiCad Python has no `kipy`, `protobuf` or `pynng`, and installing them needs the network.
- JPEG decoder is not libjpeg (up to 3 levels): `docs/polish-list.md`.
- `Database library: SQL Server driver and data source names`: no SQL Server instance runs here (the installed one is the user's, for another project); a data source name needs a registry write on Windows.
- `Database library: ODBC manager of Linux and macOS`: needs Linux and macOS runs; WSL has no unixODBC and no Rust, and the downloads need the network.

Scratch PostgreSQL: `C:/kelvin-build/tmp-interchange/pg16` (stopped at the end of the session).
