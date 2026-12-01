# Progress: the shown board and display changes (stream `speed-shown-board`, item A41)

Branch `speed/shown-board` (from `dev` `e81513c6b`), worktree `t3-2322279e-9e19feda50d1cca1`. Start 2026-12-01, time limit 5 hours.

Build directory `C:/kelvin-build/target-speed-undo`, profile `perf` only. Scratch and tools `C:/kelvin-build/tmp-speed-undo/a41`: `b.sh` (cargo guard), `ec.py` (A33's `edit-click` loop), `bin-start/kelvin-app.exe` (the start program), `jetson/` (a copy of the board).

## Goal 1: the stale highlight in `edit-click`

Count on the start program (`e81513c6b`): running.

## Goal 2

Running.

## Goal 3: display changes

UI-thread cost of each display change on jetson, start program (app test without GPU, `display_probe_tests`, a compiler and the `edit-click` loop ran beside it; two passes):

| Change | Pass 1 ms | Pass 2 ms |
| --- | ---: | ---: |
| high contrast on | 5,932 | 6,037 |
| next layer, high contrast on | 4,396 | 3,863 |
| high contrast off | 4,050 | 3,534 |
| next layer, normal | 0.1 | 0.1 |
| opacity step | 0.1 | 0.1 |
| net colour mode (3 steps) | 401 / 2,573 / 3,738 | 587 / 3,120 / 3,725 |
| hide one layer | 9,819 | 7,694 |
| sketch pads, and back | 3,306 / 1,580 | 2,225 / 2,281 |
| flip, and back | 1,514 / 1,707 | 1,998 / 1,765 |
| zone outline, filled | 2,269 / 4,777 | 1,367 / 2,335 |

The in-place repaint (`BoardScene::repaint_where`: high contrast, visibility, net colours) is slower than a whole new build (flip, display options): it releases and commits each item one at a time.
