# Finish: interchange

## Closed
- `Database library: Excel and PostgreSQL drivers` (new row, split from the drivers row): Excel `.xls`, Access, dBASE and PostgreSQL 16 (private server from the installed binaries, port 55432) pass the QA cases. See `docs/parity/08-formats.md`.

## Open, with the reason
- `Database library: SQL Server driver and data source names`: no SQL Server instance runs here (the installed one is the user's, for another project); a data source name needs a registry write on Windows.
- `Database library: ODBC manager of Linux and macOS`: needs Linux and macOS runs; WSL has no unixODBC and no Rust, and the downloads need the network.

Scratch PostgreSQL: `C:/kelvin-build/tmp-interchange/pg16` (stopped at the end of the session).
