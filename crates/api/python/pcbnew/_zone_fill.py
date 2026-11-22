class ZONE_FILLER:
    def __init__(self, board):
        self._board = board
        self._reporter = None

    def Fill(self, zones, check=False, parent=None):
        board = self._board
        board._flush()
        requested = {zone.m_Uuid.AsString() for zone in zones}
        known = {zone.m_Uuid.AsString() for zone in board.Zones()}
        if requested != known:
            raise NotImplementedError("ZONE_FILLER.Fill fills every zone of the board: the refill command of the API takes no list of zones")
        if board._session is None:
            raise NotImplementedError("ZONE_FILLER.Fill needs a board that is loaded from a file")
        board._session.refill_zones()
        board._edited = True
        board._cache.pop("zones", None)
        board._refresh()
        return True

    def SetProgressReporter(self, reporter):
        self._reporter = reporter

    def GetProgressReporter(self):
        return self._reporter
