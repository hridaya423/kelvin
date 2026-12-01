# Polish: tools answer (agent PG)

Branch `polish/tools-answer`, started 2026-12-01 about 17:13 local. No push, no merge.

## State

Code for items 1, 3, 4, 5, 6 and 7 is written. Nothing compiled yet: drive C holds under 21 GB free (19.5 GB), the build floor. Nothing is committed for the same reason.

## Items

| Item | Change | Test | State |
| --- | --- | --- | --- |
| 1 Start in the key frame | `start_mark` (dot and ring) at the first point of wire, bus, line, board shapes and route; `pointer_held` keeps the last pointer when a chooser takes the hover; via ring uses a cached `via_size` and needs no engine read | `tools_answer_tests` | written, not built |
| 2 Via key in route (F6) | not examined yet | none yet | open |
| 3 Hint (F10) | `tools/hint.rs`: beside the pointer for the first 3 uses of a tool, on the side away from the first point, gone at the first click; status bar keeps the words | `tools_answer_tests` | written, not built |
| 4 Go-to (F26, F27) | part and net use `State::go_to`; the net jump clears the old selection; `palette::go_to_net` | `tools_answer_tests` | written, not built |
| 5 Columns (F51, F52) | Checks card closed by default (`checks_open: false`); inspector clipping at 1280x720 not examined yet | `tools_answer_tests` (Checks) | partly open |
| 6 Summary line (F36) | `summary_line` above the report detail for annotate, clear annotation, update PCB, dry run | to add (unit tests of `summary_line`) | written, not built |
| 7 Edit answer rule (F31) | `words::answers_in_place` list; `toast_applied` skips the toast when the command answers in place; rule in `docs/polish/principles.md` | `tools_answer_tests` | written, not built |

## Baseline numbers (RTX 4070, 1920x1080, before)

Extra frames from key to first visible answer: 0 for every hotkey start except `b-via` (1). Weak answers (about 319 px changed) at wire, bus, line, circle, polygon, bezier, dimension, measure and sheet starts. After a chooser pick, the footprint lands at the canvas centre and the symbol ghost waits for a pointer move.

Baseline binary: `D:/kelvin/build/run-tools-answer/bin/start.exe`. Scripts: `C:/kelvin-build/tmp-polish-tools/scen.py`, `fr.py`.

## Remaining

1. Compile, fix errors, run the new tests.
2. F6: run X, V, move, click, double-click and read the result.
3. F51, F52: pictures at 1920x1080 and 1280x720.
4. After numbers per tool, pictures into `D:/kelvin/polish/tools/`.
5. Frame times on the jetson board, both adapters, ABBA. `snaps.py` against the start commit.
6. `cargo check --profile perf --workspace --all-targets`, whole kelvin-app suite, comments check.
