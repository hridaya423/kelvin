# v0.2 lane `mem-sch`: schematic load peak memory (2026-12-08)

Goal: the jetson schematic peak of v0.2 at 32 threads goes back to v0.1's or lower, with no output change. Branch `t3/reduce-schematic-load-memory`, from `v02` `23f40ce34`. PC worktree `C:/kelvin-build/wt/v02-mem-sch`, build dir `C:/kelvin-build/target-v02-mem-sch`, scratch `C:/kelvin-build/tmp-v02-mem-sch` (`peak.py`: peak working set and commit, 3 runs, median; `same.py`: output comparison of two binaries over the corpus; `bin/`: the measured binaries).

## Cause

`crates/engine/src/sch/sch_read_items.rs:61` calls `bitmap_base::loads_in_kicad`, which ran `wx_image::decode` (a full decode to RGB and alpha buffers) only to answer yes or no. Added by `9c7aa1a22` (2026-12-08 14:09). Each of the 15 loaded jetson sheets holds a 1200x1200 and a 1200x381 PNG, and the sheets parse in parallel, so the peak held one decoded picture per busy thread (about 11 MB for the large one: 5.8 MB filtered frame, 4.3 MB RGB, 1.4 MB alpha).

Bisect, `sch erc` at 32 threads: `5f4439333` (the `perf-bin` programs of 12-06) 101 MB, `a57e99597` 102, `28cf990e2` (sub-sheet prefetch) 102, `v02` 178 to 187. The parallel prefetch is not the cause.

## Fix

1. `wx_image::decodes`: the same accept and refuse answers as `decode` without the pixels. PNG reads row by row (same filter, zlib and checksum steps as `next_frame`); JPEG reads one scanline buffer. An indexed PNG whose palette does not cover every index of its bit depth, GIF and BMP still go through `decode`. Test: every fixture, cut and byte-flipped, gives the same answer both ways.
2. `sexpr.rs`: list items collect on one shared stack and each closed list takes an allocation of its exact length (before: `Vec` growth, at least 4 slots per list).

Parallelism is unchanged.

## Decisions

- No thread cap and no image cache: the pixels are never needed on the load path, so not building them removes the cost for equal and for different pictures.
- The second change goes beyond the cause: after the first, load and ERC were still 3 and 5 MB over v0.1 at 32 threads.
