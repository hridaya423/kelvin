board = pcbnew.LoadBoard(BOARD_PATH)

KNOWN_BASES = {"BOARD", "FOOTPRINT", "BOARD_ITEM_CONTAINER", "BOARD_ITEM", "EDA_ITEM", "EDA_GROUP", "PCB_GROUP", "PCB_SHAPE", "LSET", "BASE_SET", "LSEQ", "base_seqVect", "PCB_TABLE", "PCB_MARKER", "MARKER_BASE", "PCB_TARGET", "DELETED_BOARD_ITEM", "BOARD_CONNECTED_ITEM"}
for class_name in ("BOARD", "FOOTPRINT", "PCB_GROUP", "LSET", "LSEQ", "PCB_TABLE", "PCB_MARKER", "PCB_TARGET", "DELETED_BOARD_ITEM", "BOARD_ITEM_CONTAINER"):
    call("ct.mro." + class_name, lambda: [c.__name__ for c in getattr(pcbnew, class_name).__mro__ if c.__name__ in KNOWN_BASES])
for class_name in ("EDA_GROUP", "BOARD_ITEM_CONTAINER", "MARKER_BASE", "BASE_SET", "PCB_MARKER"):
    call("ct.new." + class_name, lambda: getattr(pcbnew, class_name)())
call("ct.listener.type", lambda: type(pcbnew.BOARD_LISTENER()).__name__)
call("ct.listener.call", lambda: pcbnew.BOARD_LISTENER().OnBoardItemAdded(board, board.GetFirstFootprint()))
call("ct.deleted.type", lambda: [pcbnew.DELETED_BOARD_ITEM().GetClass(), pcbnew.DELETED_BOARD_ITEM().Type(), pcbnew.DELETED_BOARD_ITEM.GetInstance().GetClass(), pcbnew.DELETED_BOARD_ITEM.GetInstance().Type()])
call("ct.deleted.same", lambda: pcbnew.DELETED_BOARD_ITEM.GetInstance() is pcbnew.DELETED_BOARD_ITEM.GetInstance())
call("ct.group.asitem", lambda: [type(g.AsEdaItem()).__name__ for g in board.Groups()][:3])
call("ct.group.members", lambda: [sorted(i.AsString() for i in g.GetGroupMemberIds()) for g in board.Groups()][:3])
call("ct.group.libid", lambda: [g.GetDesignBlockLibId().GetUniStringLibId() for g in board.Groups()][:3])
call("ct.group.libid_set", lambda: [(g.SetDesignBlockLibId(pcbnew.LIB_ID("lib", "item")), g.GetDesignBlockLibId().GetUniStringLibId())[1] for g in board.Groups()][:3])
call("ct.group.libid_bad", lambda: [g.SetDesignBlockLibId("x") for g in board.Groups()][:1])
call("ct.container.native", lambda: [type(board).AddNative is not None, type(board.GetFirstFootprint()).RemoveNative is not None])
call("ct.lset.base", lambda: [isinstance(pcbnew.LSET(), pcbnew.BASE_SET), isinstance(pcbnew.LSEQ(), pcbnew.base_seqVect), isinstance(board, pcbnew.BOARD_ITEM_CONTAINER), isinstance(board.GetFirstFootprint(), pcbnew.BOARD_ITEM_CONTAINER)])

TARGET_ARGUMENTS = [(None,), (None, 1, pcbnew.F_SilkS, pcbnew.VECTOR2I(5, 6), 700, 80), (None, 0, pcbnew.F_Cu, pcbnew.VECTOR2I(-5, 6000000), 3000000, 150000), (None, 1), ()]
for target_index, target_arguments in enumerate(TARGET_ARGUMENTS):
    call("ct.target.new%d" % target_index, lambda: (lambda t: [t.GetShape(), t.GetSize(), t.GetWidth(), t.GetLayer(), t.GetPosition().x, t.GetPosition().y, t.GetClass(), t.Type()])(pcbnew.PCB_TARGET(*target_arguments)))
    call("ct.target.box%d" % target_index, lambda: (lambda t: [t.GetBoundingBox().GetX(), t.GetBoundingBox().GetY(), t.GetBoundingBox().GetWidth(), t.GetBoundingBox().GetHeight()])(pcbnew.PCB_TARGET(*target_arguments)))
    call("ct.target.hit%d" % target_index, lambda: (lambda t: [t.HitTest(pcbnew.VECTOR2I(0, 0)), t.HitTest(pcbnew.VECTOR2I(100, 100), 10), t.HitTest(pcbnew.VECTOR2I(5, 6), 0), t.HitTest(pcbnew.BOX2I(pcbnew.VECTOR2I(-10000000, -10000000), pcbnew.VECTOR2I(20000000, 20000000)), True), t.HitTest(pcbnew.BOX2I(pcbnew.VECTOR2I(-10, -10), pcbnew.VECTOR2I(20, 20)), False, 5), t.HitTest(pcbnew.BOX2I(pcbnew.VECTOR2I(-10, -10), pcbnew.VECTOR2I(20, 20)), True)])(pcbnew.PCB_TARGET(*target_arguments)))
    call("ct.target.shape%d" % target_index, lambda: (lambda s: [type(s).__name__, s.GetCenter().x, s.GetCenter().y, s.GetRadius()])(pcbnew.PCB_TARGET(*target_arguments).GetEffectiveShape(pcbnew.F_Cu)))
    call("ct.target.set%d" % target_index, lambda: (lambda t: (t.SetShape(1), t.SetSize(900), t.SetWidth(33), t.SetLayer(pcbnew.B_Cu), t.SetPosition(pcbnew.VECTOR2I(7, 8)), [t.GetShape(), t.GetSize(), t.GetWidth(), t.GetLayer(), t.GetPosition().x, t.GetPosition().y])[-1])(pcbnew.PCB_TARGET(*target_arguments)))
    call("ct.target.move%d" % target_index, lambda: (lambda t: (t.Move(pcbnew.VECTOR2I(3, 4)), t.Rotate(pcbnew.VECTOR2I(0, 0), pcbnew.EDA_ANGLE(90, pcbnew.DEGREES_T)), [t.GetPosition().x, t.GetPosition().y])[-1])(pcbnew.PCB_TARGET(*target_arguments)))
    call("ct.target.eq%d" % target_index, lambda: [pcbnew.PCB_TARGET(*target_arguments) == pcbnew.PCB_TARGET(*target_arguments), pcbnew.PCB_TARGET(*target_arguments).Similarity(pcbnew.PCB_TARGET(None, 1, 5, pcbnew.VECTOR2I(1, 1), 3, 4))])
call("ct.target.classof", lambda: [pcbnew.PCB_TARGET.ClassOf(pcbnew.PCB_TARGET(None)), pcbnew.PCB_TARGET.ClassOf(None), pcbnew.PCB_TARGET.ClassOf(board)])
call("ct.target.bad", lambda: pcbnew.PCB_TARGET(None, 1, "x", None, 1, 1))
call("ct.target.setbad", lambda: pcbnew.PCB_TARGET(None).SetSize("a"))
call("ct.target.cast", lambda: [pcbnew.Cast_to_PCB_TARGET(pcbnew.PCB_TARGET(None)) is not None, pcbnew.Cast_to_PCB_TARGET(board) is None])

BOARD_TARGETS = [d for d in board.GetDrawings() if d.GetClass() == "PCB_TARGET"]
BOARD_TABLES = [d for d in board.GetDrawings() if d.GetClass() == "PCB_TABLE"]
call("ct.board.counts", lambda: [len(BOARD_TARGETS), len(BOARD_TABLES), len(board.GetDrawings())])
call("ct.board.target.read", lambda: [[t.GetShape(), t.GetSize(), t.GetWidth(), t.GetLayer(), t.GetPosition().x, t.GetPosition().y, t.GetBoundingBox().GetWidth(), t.m_Uuid.AsString() != "", t.IsLocked(), t.Type()] for t in BOARD_TARGETS])
call("ct.board.table.read", lambda: [[t.GetColCount(), t.GetRowCount(), t.GetBorderWidth(), t.GetSeparatorsWidth(), t.StrokeExternal(), t.StrokeHeaderSeparator(), t.StrokeColumns(), t.StrokeRows(), t.GetPositionX(), t.GetPositionY(), t.GetEnd().x, t.GetEnd().y, t.GetCenter().x, t.GetCenter().y, t.GetLayer(), t.IsLocked(), t.Type(), t.GetClass(), [t.GetColWidth(i) for i in range(t.GetColCount() + 1)], [t.GetRowHeight(i) for i in range(t.GetRowCount() + 1)]] for t in BOARD_TABLES])
call("ct.board.table.color", lambda: [[t.GetBorderColor().r, t.GetBorderColor().a, t.GetSeparatorsColor().r, t.GetSeparatorsColor().a] for t in BOARD_TABLES])
call("ct.board.table.cells", lambda: [[type(t.GetCell(0, 0)).__name__, t.GetCell(99, 0), t.GetCell(0, 99), type(t.GetCells()).__name__, type(t.GetBorderStroke()).__name__, type(t.GetBorderStyle()).__name__] for t in BOARD_TABLES])
call("ct.board.table.box", lambda: [[t.GetBoundingBox().GetX(), t.GetBoundingBox().GetY(), t.GetBoundingBox().GetWidth(), t.GetBoundingBox().GetHeight()] for t in BOARD_TABLES])
call("ct.board.table.hit", lambda: [[t.HitTest(t.GetPosition()), t.HitTest(pcbnew.VECTOR2I(0, 0)), t.HitTest(pcbnew.VECTOR2I(0, 0), 10), t.HitTest(pcbnew.BOX2I(pcbnew.VECTOR2I(0, 0), pcbnew.VECTOR2I(999999999, 999999999)), True), t.HitTest(pcbnew.BOX2I(pcbnew.VECTOR2I(0, 0), pcbnew.VECTOR2I(1, 1)), False)] for t in BOARD_TABLES])
call("ct.board.table.bad", lambda: [t.GetColWidth("a") for t in BOARD_TABLES][:1])
call("ct.board.table.badcell", lambda: [t.GetCell(1) for t in BOARD_TABLES][:1])
call("ct.board.table.badstyle", lambda: [t.SetBorderStyle(1) for t in BOARD_TABLES][:1])
call("ct.board.table.set", lambda: [(t.SetBorderWidth(200000), t.SetSeparatorsWidth(210000), t.SetStrokeRows(True), t.SetStrokeColumns(False), t.SetStrokeExternal(False), t.SetStrokeHeaderSeparator(False), t.SetColWidth(1, 17000000), t.SetRowHeight(2, 4000000), [t.GetBorderWidth(), t.GetSeparatorsWidth(), t.StrokeRows(), t.StrokeColumns(), t.StrokeExternal(), t.StrokeHeaderSeparator(), t.GetColWidth(1), t.GetRowHeight(2), t.GetEnd().x, t.GetEnd().y])[-1] for t in BOARD_TABLES])
call("ct.board.table.setpos", lambda: [(t.SetPositionX(26000000), t.SetPositionY(25500000), t.SetPosition(pcbnew.VECTOR2I(27000000, 26000000)), t.Move(pcbnew.VECTOR2I(1000, 0)), [t.GetPositionX(), t.GetPositionY(), t.GetPosition().x, t.GetEnd().x, t.GetEnd().y])[-1] for t in BOARD_TABLES])
call("ct.board.table.setcolor", lambda: [(t.SetBorderColor(pcbnew.COLOR4D(1, 0, 0, 1)), t.SetSeparatorsColor(pcbnew.COLOR4D(0, 1, 0, 0.5)), [t.GetBorderColor().r, t.GetSeparatorsColor().g, t.GetSeparatorsColor().a])[-1] for t in BOARD_TABLES])
call("ct.board.table.setcols", lambda: [(t.SetColCount(4), [t.GetColCount(), t.GetRowCount(), t.GetColWidth(3)])[-1] for t in BOARD_TABLES])
call("ct.table.new", lambda: (lambda t: [t.GetColCount(), t.GetBorderWidth(), t.GetSeparatorsWidth(), t.StrokeExternal(), t.StrokeRows(), t.StrokeColumns(), t.StrokeHeaderSeparator(), t.GetClass(), t.Type()])(pcbnew.PCB_TABLE(None, 100)))
call("ct.table.new1", lambda: (lambda t: [t.GetColCount(), t.GetBorderWidth()])(pcbnew.PCB_TABLE(None)))
call("ct.table.copy", lambda: (lambda t: [t.GetColCount(), t.GetBorderWidth()])(pcbnew.PCB_TABLE(pcbnew.PCB_TABLE(None, 55))))
call("ct.table.bad", lambda: pcbnew.PCB_TABLE(None, "a"))
call("ct.table.classof", lambda: [pcbnew.PCB_TABLE.ClassOf(pcbnew.PCB_TABLE(None)), pcbnew.PCB_TABLE.ClassOf(None)])
call("ct.table.cast", lambda: [pcbnew.Cast_to_PCB_TABLE(pcbnew.PCB_TABLE(None)) is not None, pcbnew.Cast_to_PCB_TABLE(board) is None])


def target_rows():
    return sorted([t.GetShape(), t.GetSize(), t.GetWidth(), t.GetLayer(), t.GetPosition().x, t.GetPosition().y, t.IsLocked()] for t in board.GetDrawings() if t.GetClass() == "PCB_TARGET")


call("ct.board.target.set", lambda: [(t.SetShape(1), t.SetSize(1234000), t.SetWidth(45000), t.SetLayer(pcbnew.F_SilkS), t.SetPosition(pcbnew.VECTOR2I(3000000, 4000000)), t.SetLocked(True), [t.GetShape(), t.GetSize(), t.GetWidth(), t.GetLayer(), t.GetPosition().x, t.GetPosition().y, t.IsLocked()])[-1] for t in BOARD_TARGETS])
call("ct.board.target.after_set", target_rows)
call("ct.board.target.move", lambda: [(t.Move(pcbnew.VECTOR2I(1000, 2000)), t.GetPosition().x, t.GetPosition().y)[1:] for t in BOARD_TARGETS])
call("ct.board.target.after_move", target_rows)
NEW_TARGET = pcbnew.PCB_TARGET(None, 1, pcbnew.F_Cu, pcbnew.VECTOR2I(1000000, 2000000), 3000000, 150000)
call("ct.board.target.add", lambda: (board.Add(NEW_TARGET), target_rows(), NEW_TARGET.GetParent() is not None, NEW_TARGET.m_Uuid.AsString() != "")[1:])
call("ct.board.target.add_set", lambda: (NEW_TARGET.SetSize(777000), NEW_TARGET.SetShape(0), target_rows())[-1])
call("ct.board.target.remove", lambda: (board.Remove(NEW_TARGET), target_rows())[-1])

