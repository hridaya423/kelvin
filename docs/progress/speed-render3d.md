# Speed item B3: `kelvin pcb render`

Branch `speed/render3d` (worktree `dev-next`). Build directory `C:/kelvin-build/target-bench`, profile `perf`. Scratch `C:/kelvin-build/tmp-bench/rt`.

## Split before the change (2026-11-29, `perf` build of `dev` 9a5f36e1e)

Job: `kelvin pcb render --width 1600 --height 900` (top view, basic quality), boards in `C:/kelvin-build/bench/boards`. Stage times come from temporary timers (not committed). Peak memory: the peak working set of the process, sampled every 50 ms.

| Stage | pic_programmer | kit-dev | video | jetson | vme-wren |
| --- | --- | --- | --- | --- | --- |
| board load (`get_board`) | 0.01 s | 0.04 s | 0.05 s | 0.59 s | 0.45 s |
| `loaded_board` (zone fill and connectivity of the export path) | 0.07 s | 0.18 s | 0.43 s | 0.98 s | 2.89 s |
| layer shapes, engine (`BoardAdapter::init_settings`: polygon unions, hole subtraction, 2D objects) | 0.09 s | 0.51 s | 0.95 s | 5.34 s | 24.56 s |
| 2D containers and their BVH (`containers_of`) | 0.00 s | 0.04 s | 0.05 s | 0.25 s | 0.48 s |
| layer items (`create_layers`, CSG per object) | 0.00 s | 0.12 s | 0.20 s | 5.97 s | 5.54 s |
| plated copper and mask layers | 0.03 s | 0.05 s | 0.08 s | 1.27 s | 0.48 s |
| 3D models (STEP files, one thread) | 1.25 s | 4.82 s | 3.07 s | 0.04 s | 1.94 s |
| 3D BVH | 0.04 s | 0.12 s | 0.13 s | 0.35 s | 0.76 s |
| trace (first hits, shadows, AA, post process; all cores already) | 0.15 s | 0.58 s | 0.24 s | 1.05 s | 1.37 s |
| PNG encode | 0.04 s | 0.05 s | 0.03 s | 0.05 s | 0.08 s |
| whole process | 1.91 s | 6.6 s | 5.7 s | 24.7 s | 43.3 s |
| peak working set | 186 MB | 377 MB | 835 MB | 14,472 MB | 8,065 MB |
| 3D objects | 109,827 | 225,471 | 300,292 | 666,249 | 1,272,290 |

The gap between the sum of the stages and the whole process (about 8 s on jetson, 4 s on vme-wren) is mostly the drop of the scene and the adapter at the end of `trace_picture`.

### Where the memory is

A 3D object is 208 bytes: 666,249 objects on jetson are 138 MB. The 14 GB are in the CSG layer items. `create_items_from_container` collects, for each 2D object of a layer, the hole, cut-out, anti-outline and solder mask objects that meet its box, and the port clones each of them into the item (`Vec<Object2dTraced>`, a deep copy of each polygon block). KiCad keeps pointers (`std::vector<const OBJECT_2D*>`). Counted copies: video 231,198 objects with 10,994,536 polygon segments; vme-wren 1,229,768 objects with 306,959,546 segments (about 7 GB at 16 to 32 bytes a segment). The layer-item time is the same copying.

### One thread

- The 3D models: each STEP file is read and tessellated in turn (`ModelCache::get_model`). The STEP tessellation is the largest stage on the small boards (kit-dev 4.8 s of 6.6 s).
- The layer shapes of the engine (`init_settings`): KiCad runs the zones and the copper layer unions on all cores (`create_layer_items.cpp`, the two loops with `parallelThreadCount`).
- The trace and the post process already use all cores, with one random generator per block: the picture does not depend on the thread count.

## Reference pictures

`C:/kelvin-build/tmp-bench/rt/ref`: 19 boards (the 6 bench boards, 9 demos, 2 `qa/data` boards; copies in `C:/kelvin-build/tmp-bench/rt/corpus`), 3 views each: top 1600 x 900; bottom 800 x 450; perspective 800 x 450 with `--rotate "-45,0,45" --quality high --floor` (shadows, reflections, procedural textures, post process). Scripts: `rt/refs.sh <dir>` (the `--rotate` of its third view is broken; `rt/persp.sh <dir>` renders that view). Two repeated renders were byte-identical to the first.

## Done

1. `1f1db5020`: the CSG layer items share their 2D objects (`Arc<Object2dTraced>` in `BvhContainer2d`, `Item2d::Single` and `LayerItem2d::object_b`). jetson 24.7 s to 11.4 s, peak working set 14,472 MB to 1,260 MB; video 835 MB to 396 MB. 57 of 57 reference pictures byte-identical.
2. The 3D models load on all cores: `ModelCache::preload` loads the files of the board with rayon before the scene loop (IDF and EMN stay in the loop: their colour counter depends on the load order), and the STEP loader meshes the faces of a shell with rayon and adds them in face order. kit-dev model stage 4.8 s to 0.9 to 1.6 s (machine at 84 to 99 % CPU from other builds); the long pole is now the ruststep parse of the largest file (0.54 s for the 1.9 MB TQFP-144).
3. The zone fills are triangulated per (zone, layer) on all cores and appended in the old order, as KiCad's zone loop of `create_layer_items.cpp` runs on threads. vme-wren 43.3 s to 24.0 s, peak 8,065 MB to 1,634 MB (with 1 and 2). 57 of 57 reference pictures byte-identical with all threads and with `RAYON_NUM_THREADS=1`.

4. The STEP data section parses in chunks on all cores: the text splits at the `;` of each statement (outside strings and comments), each chunk goes through ruststep's own `entity_instance_list`, and the rest of the file through `ruststep::parser::parse`; any doubt (a comment or another byte before a statement, a chunk that does not parse whole, a second data section with entities) falls back to the whole-file parse. A test compares both parses on six STEP fixtures. Largest kit-dev file (1.9 MB): parse 0.54 s to 0.09 s.
5. A fractured zone fill with several outlines triangulates its outlines on all cores and keeps the serial order and the serial rule for empty results; when one outline fails, the serial code runs from the start, so the failure path is unchanged.
6. The four hole-outline unions, the front and back plated copper and the hole contours of each layer simplify in parallel (`rayon::join`, `par_iter_mut`): each polygon is computed alone, as before.
7. Ray tracer scene: the 3D BVH builds its two halves with `rayon::join` above 4,096 objects (a leaf's offset is the start of its slice, so the primitive order and the tree are unchanged); the 2D BVH of each layer builds in parallel; the CSG items of a layer collect their hole objects in parallel and are added in the old order.
8. The STEP catalog for missing `.wrl` files takes the directory flag from the directory entry (`DirEntry::file_type`), not from one `stat` per file; a link still follows its target. pic_programmer model stage 0.55 s to 0.23 s.

57 of 57 reference pictures byte-identical after 4 to 8, with all threads and with `RAYON_NUM_THREADS=1`.

### Found, not changed

- vme-wren: zone 115 on layer 14 is one outline of 167,342 points; its earcut takes 7.1 s (one thread, no split keeps the same triangles). kicad-cli does the same unpartitioned triangulation in `ConvertPolygonToTriangles` (no triangulation cache without a GUI or a refill), so the port is faithful; a faster earcut port (`geom/polygon_triangulation.rs`, `vertex_set.rs`) is the remaining gain there.
- `loaded_board` (board copy and `ConnectivityData::build`): jetson 1.0 to 3.4 s, vme-wren 2.9 to 7.7 s under load; item B2.

## Plan, in the order of gain

1. Share the 2D objects between the containers and the CSG items (`Arc`), as KiCad shares pointers.
2. Load the STEP and VRML files of the 3D models on all cores; the scene build keeps its order.
3. The engine layer shapes on all cores where KiCad uses threads, with KiCad's order of results kept.
