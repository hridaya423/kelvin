import sys

from kipy import KiCad

board = KiCad(timeout_ms=60000).get_board()
with open(sys.argv[1], "w", encoding="utf-8") as result:
    result.write(f"board={board.name} pads={len(board.get_pads())}\n")
