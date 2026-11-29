import json
import sys
import time

import pcbnew

started = time.perf_counter()
board = pcbnew.LoadBoard(sys.argv[1])
loaded = time.perf_counter()
board.BuildConnectivity()
connected = time.perf_counter()
zones = board.Zones()
pcbnew.ZONE_FILLER(board).Fill(zones)
filled = time.perf_counter()

outlines = 0
filled_zones = 0
for zone in zones:
    count = sum(zone.GetFilledPolysList(layer).OutlineCount() for layer in zone.GetLayerSet().Seq() if zone.HasFilledPolysForLayer(layer))
    outlines += count
    filled_zones += 1 if count else 0

print(json.dumps({
    "board-load": loaded - started,
    "connectivity": connected - loaded,
    "zone-fill": filled - connected,
    "footprints": len(board.GetFootprints()),
    "tracks": len(board.GetTracks()),
    "zones": len(zones),
    "filled zones": filled_zones,
    "fill outlines": outlines,
}))
