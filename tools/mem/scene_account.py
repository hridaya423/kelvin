#!/usr/bin/env python3
"""Heap of a mem-probe sites report by structure of the DRC scene, scaled to the exact live heap.

Usage: scene_account.py <prefix>.rest-sites.report [...]

The rows come from a sampled census, matched to a structure by function name: approximate.
"""
import sys
from collections import defaultdict
rules = [("silk text shapes", ["effective_shown_text_shape", "text_effective_shape"]), ("DRC R-trees and their entry lists", ["rtree::RTree", "DrcRtree"]), ("connectivity and ratsnest", ["::connectivity::"]), ("uuid item map (board_items)", ["board_item_map"]), ("pad effective shapes", ["build_effective_shapes"]), ("triangulations", ["polygon_triangulation"]), ("silk hits, layouts", ["silk_clearance"]), ("DRC run, other", ["::drc::", "DrcInput", "ax::scene"]), ("board and schematic model", ["parser::", "Parser", "sch_read", "lib_read", "::sch::", "load_board", "Pad>::new", "Via>::new"])]
for path in sys.argv[1:]:
    g = defaultdict(float); live = 0; total = 0
    for line in open(path, errors="replace"):
        f = line.rstrip("\n").split("\t")
        if f[0] == "H":
            live = int(f[2])
        if f[0] == "S" and f[1] != "total":
            w = float(f[1]); total += w
            g[next((name for name, needles in rules if any(n in line for n in needles)), "other")] += w
    print(path, f"live {live/1e6:.1f} MB, sampled {total/1e6:.1f}")
    for k, v in sorted(g.items(), key=lambda x: -x[1]):
        print(f"  {v/1e6:7.1f} sampled {v*live/total/1e6:7.1f} scaled  {k}")
