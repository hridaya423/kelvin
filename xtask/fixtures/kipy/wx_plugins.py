import json
import sys

package, thirdparty, index, board_path, report_path = sys.argv[1:6]
sys.path.insert(0, package)

import kipy
import pynng
import wx

shown = []


def show_modal(window, *arguments, **keywords):
    shown.append(type(window).__name__)
    return wx.ID_CANCEL


def show(window, *arguments, **keywords):
    shown.append(type(window).__name__)
    return True


def message_box(*arguments, **keywords):
    shown.append("MessageBox")
    return wx.OK


for name in dir(wx):
    candidate = getattr(wx, name)
    if isinstance(candidate, type) and issubclass(candidate, wx.Dialog):
        candidate.ShowModal = show_modal
        candidate.Show = show
wx.Frame.Show = show
wx.MessageBox = message_box

import pcbnew
from pcbnew import _runner

load_board = pcbnew.LoadBoard


def load_and_select(path):
    board = load_board(path)
    next(iter(board.GetFootprints())).SetSelected()
    return board


pcbnew.LoadBoard = load_and_select
exit_code = _runner.run_plugin({"thirdparty": thirdparty}, [index, board_path])
board = pcbnew.GetBoard()
client = board._session.kicad
client.ping()
report = {
    "exit_code": exit_code,
    "wx": wx.version(),
    "kipy": kipy.__file__,
    "pynng": pynng.__file__,
    "windows": shown,
    "kicad_version": str(client.get_version()),
    "footprints": len(board.GetFootprints()),
    "board": board.GetFileName(),
}
with open(report_path, "w", encoding="utf-8") as handle:
    json.dump(report, handle)
