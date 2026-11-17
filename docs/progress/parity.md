# Stream: parity

Goal: a complete, checkable list of what full parity with KiCad 10.0.8 means. Output: `docs/parity.md` and `docs/parity/*.md`. Documentation only. No code.

## Done

- `docs/parity.md`: method, reading guide, summary table, rows per stream, the section "Not assigned to any stream", wave 5 topics without a stream, roadmap gaps, oracle pitfalls.
- `docs/parity/01-cli.md` to `13-core.md`: one table per area, five columns (feature, KiCad source, Kelvin stream, oracle, status).
- `docs/parity/14-unassigned.md`: every unassigned row with theme, nearest stream, source and oracle.
- Every source path in the tables was checked against `D:/kelvin/ref/kicad`. Missing paths: 0.

## Numbers

| Item | Count |
| --- | ---: |
| Feature rows | 2,299 |
| Rows with `done` status | 2 (S-expression formatter, `KIID`) |
| Rows assigned to a wave 1 to 4 stream | 1,362 |
| Rows that name a wave 5 topic only | 298 |
| Rows unassigned | 639 |
| `TOOL_ACTION` definitions | 892 (353 + 226 + 189 + 32 + 10 + 26 + 40 + 16) |
| `kicad-cli` leaf commands with a row | 42 |
| DRC violation codes | 67 |
| ERC violation codes | 51 |
| Registered item properties found | 360 (lower bound) |
| Dialogs and panels | 258 |

## Decisions

- A stream owns a feature only if its roadmap row names the capability or the source directory. Other features are unassigned, with a nearest stream as a suggestion.
- Wave 5 names eight topics and no streams. Their rows carry `w5:<topic>` and are counted apart from the unassigned rows.
- The S-expression parser row stays `not started`. `engine::sexpr` has a first parser, and its gate is not met (3 corpus files fail).
- `kicad-cli pcb export hpgl` is a removed stub. It has no row. The source tree has `command_pcb_export_gerber.cpp`, but the 10.0.8 binary registers only `gerbers`.
- Item property counts use the first `_HKI("...")` string of each `AddProperty` call. Treat 360 as a lower bound.

## Remaining

- Nothing blocks this stream. The extraction scripts are not in the repository. After a KiCad update, run the extraction again and compare the counts.
- The orchestrator decides the 639 unassigned rows. The largest groups are in `docs/parity.md`, section "Not assigned to any stream".
