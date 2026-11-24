import json
import sys

package, thirdparty, index, board_path, report_path = sys.argv[1:6]
sys.path.insert(0, package)

import wx

application = wx.App(False)
SHOWN_FOR_MS = 1500
HARD_LIMIT_MS = 60000
seen = []


def note(window):
    width, height = window.GetSize()
    seen.append({"class": type(window).__name__, "title": window.GetTitle(), "shown": window.IsShown(), "width": width, "height": height})


original_show = wx.Frame.Show
original_modal = wx.Dialog.ShowModal


def show(window, show=True):
    result = original_show(window, show)
    if show:
        wx.CallLater(SHOWN_FOR_MS // 2, note, window)
        wx.CallLater(SHOWN_FOR_MS, window.Close)
    return result


def show_modal(window):
    wx.CallLater(SHOWN_FOR_MS // 2, note, window)
    wx.CallLater(SHOWN_FOR_MS, window.EndModal, wx.ID_CANCEL)
    return original_modal(window)


wx.Frame.Show = show
for name in dir(wx):
    candidate = getattr(wx, name)
    if isinstance(candidate, type) and issubclass(candidate, wx.Dialog) and "ShowModal" in vars(candidate):
        candidate.ShowModal = show_modal
wx.Dialog.ShowModal = show_modal

import pcbnew
from pcbnew import _runner

load_board = pcbnew.LoadBoard


def load_and_select(path):
    board = load_board(path)
    next(iter(board.GetFootprints())).SetSelected()
    return board


pcbnew.LoadBoard = load_and_select
wx.CallLater(HARD_LIMIT_MS, application.ExitMainLoop)
exit_code = _runner.run_plugin({"thirdparty": thirdparty}, [index, board_path])
with open(report_path, "w", encoding="utf-8") as handle:
    json.dump({"exit_code": exit_code, "windows": seen}, handle)
