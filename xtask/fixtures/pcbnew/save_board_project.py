import sys

import wx

app = wx.App(False)

import pcbnew

board = pcbnew.LoadBoard(sys.argv[1])
pcbnew.SaveBoard(sys.argv[1], board)
