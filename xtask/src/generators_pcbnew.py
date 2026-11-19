import json
import sys

import pcbnew

board = pcbnew.LoadBoard(sys.argv[1])
if board is None:
    print(json.dumps({"error": "KiCad does not load the board"}))
    sys.exit(1)
nets = {}
for track in board.GetTracks():
    if track.Type() in (pcbnew.PCB_TRACE_T, pcbnew.PCB_ARC_T):
        name = track.GetNetname()
        nets[name] = nets.get(name, 0.0) + track.GetLength()
print(json.dumps({"nets": {name: round(length) for name, length in nets.items()}}))
