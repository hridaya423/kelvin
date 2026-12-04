import pcbnew

SIZE = pcbnew.FromMM(1.2)
STROKE = pcbnew.FromMM(0.18)


def normalize(board):
    changed = 0
    for footprint in board.GetFootprints():
        reference = footprint.Reference()
        if reference.GetLayer() in (pcbnew.F_SilkS, pcbnew.B_SilkS):
            reference.SetTextSize(pcbnew.VECTOR2I(SIZE, SIZE))
            reference.SetTextThickness(STROKE)
            changed += 1
    return changed


class SilkNormalize(pcbnew.ActionPlugin):
    def defaults(self):
        self.name = "Silk Normalize"
        self.category = "Silkscreen"
        self.description = "Set every silkscreen reference to 1.2 mm with a 0.18 mm stroke"

    def Run(self):
        normalize(pcbnew.GetBoard())
        pcbnew.Refresh()


if pcbnew.GetBoard() is not None:
    SilkNormalize().register()
