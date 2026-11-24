import uuid

from . import _constants as C
from ._geometry import BOX2I, VECTOR2I
from ._items import BOARD_ITEM, EDA_ITEM
from ._lib_id import LIB_ID


class BOARD_ITEM_CONTAINER(BOARD_ITEM):
    _class_name = "BOARD_ITEM_CONTAINER"

    def __init__(self, message=None, board=None):
        if type(self) is BOARD_ITEM_CONTAINER:
            raise AttributeError("No constructor defined - class is abstract")
        super().__init__(message, board)

    def Add(self, item, *_mode):
        raise NotImplementedError(f"{self._class_name}.Add is not provided")

    def Remove(self, item, *_mode):
        raise NotImplementedError(f"{self._class_name}.Remove is not provided")

    def Delete(self, item):
        raise NotImplementedError(f"{self._class_name}.Delete is not provided")

    def AddNative(self, aItem, aMode=0, aSkipConnectivity=False):
        return self.Add(aItem)

    def RemoveNative(self, aItem, aMode=0):
        return self.Remove(aItem)

    def DeleteNative(self, aItem):
        return self.Delete(aItem)


class EDA_GROUP:
    thisown = True

    def __init__(self, *arguments):
        raise AttributeError("No constructor defined - class is abstract")

    def AsEdaItem(self):
        import copy

        item = copy.copy(self)
        item.__class__ = EDA_ITEM
        return item

    def GetGroupMemberIds(self):
        return tuple(self._member_ids())

    def _member_ids(self):
        from ._kiid import KIID

        return [KIID(member.value) for member in self._proto.items]

    def AddItem(self, aItem):
        raise NotImplementedError("EDA_GROUP.AddItem is not provided")

    def RemoveItem(self, aItem):
        raise NotImplementedError("EDA_GROUP.RemoveItem is not provided")

    def RemoveAll(self):
        raise NotImplementedError("EDA_GROUP.RemoveAll is not provided")

    def ContainsItem(self, aItem):
        raise NotImplementedError("EDA_GROUP.ContainsItem is not provided")

    def GetItems(self):
        raise NotImplementedError("EDA_GROUP.GetItems is not provided")

    def GetName(self):
        raise NotImplementedError("EDA_GROUP.GetName is not provided")

    def SetName(self, aName):
        raise NotImplementedError("EDA_GROUP.SetName is not provided")

    def HasDesignBlockLink(self):
        return False

    def GetDesignBlockLibId(self):
        return getattr(self, "_design_block_lib_id", None) or LIB_ID()

    def SetDesignBlockLibId(self, aLibId):
        if not isinstance(aLibId, LIB_ID):
            raise TypeError("in method 'EDA_GROUP_SetDesignBlockLibId', argument 2 of type 'LIB_ID const &'")
        self._design_block_lib_id = aLibId


class BOARD_LISTENER:
    thisown = True

    def OnBoardItemAdded(self, aBoard, aBoardItem):
        return None

    def OnBoardItemsAdded(self, aBoard, aBoardItem):
        return None

    def OnBoardItemRemoved(self, aBoard, aBoardItem):
        return None

    def OnBoardItemsRemoved(self, aBoard, aBoardItem):
        return None

    def OnBoardNetSettingsChanged(self, aBoard):
        return None

    def OnBoardItemChanged(self, aBoard, aBoardItem):
        return None

    def OnBoardItemsChanged(self, aBoard, aBoardItem):
        return None

    def OnBoardCompositeUpdate(self, aBoard, aAddedItems, aRemovedItems, aChangedItems):
        return None

    def OnBoardHighlightNetChanged(self, aBoard):
        return None

    def OnBoardRatsnestChanged(self, aBoard):
        return None


class DELETED_BOARD_ITEM(BOARD_ITEM):
    _class_name = "DELETED_BOARD_ITEM"
    _type = C.NOT_USED

    def __init__(self):
        super().__init__(None, None)

    @classmethod
    def GetInstance(cls):
        return cls()


def _integer(value, method, position):
    if isinstance(value, bool) or not isinstance(value, int):
        raise TypeError(f"in method '{method}', argument {position} of type 'int'")
    return value


class _TargetData:
    def __init__(self):
        self.id = type("Id", (), {"value": str(uuid.uuid4())})()
        self.shape = 0
        self.size = 5000000
        self.width = 200000
        self.layer = C.Edge_Cuts
        self.position = VECTOR2I(0, 0)
        self.locked = False


class PCB_TARGET(BOARD_ITEM):
    _class_name = "PCB_TARGET"
    _type = C.PCB_TARGET_T

    def __init__(self, *arguments):
        data = None
        parent = None
        if len(arguments) and isinstance(arguments[0], _TargetData):
            data, arguments = arguments[0], arguments[1:]
            parent = arguments[0] if arguments else None
            arguments = ()
        if data is None and len(arguments) not in (1, 6):
            raise TypeError("Wrong number or type of arguments for overloaded function 'new_PCB_TARGET'.")
        super().__init__(data if data is not None else _TargetData(), None)
        if len(arguments) == 6:
            _, shape, layer, position, size, width = arguments
            for place, value in ((2, shape), (3, layer), (5, size), (6, width)):
                _integer(value, "new_PCB_TARGET", place)
            if not isinstance(position, VECTOR2I):
                raise TypeError("in method 'new_PCB_TARGET', argument 4 of type 'VECTOR2I const &'")
            self._proto.shape, self._proto.layer, self._proto.position = shape, layer, VECTOR2I(position.x, position.y)
            self._proto.size, self._proto.width = size, width
        self._parent = parent

    @classmethod
    def _new_message(cls):
        return _TargetData()

    @classmethod
    def _from_json(cls, entry, board):
        data = _TargetData()
        data.id.value = entry["id"]
        data.shape, data.size, data.width, data.layer = entry["shape"], entry["size"], entry["width"], entry["layer"]
        data.position = VECTOR2I(entry["x"], entry["y"])
        data.locked = entry["locked"]
        target = cls(data)
        target._board = board
        return target

    def _touch(self):
        if self._board is not None:
            raise NotImplementedError("PCB_TARGET of a loaded board cannot be changed: the API message has no target")

    def Clone(self):
        copy = PCB_TARGET()
        copy._proto.shape, copy._proto.size, copy._proto.width = self._proto.shape, self._proto.size, self._proto.width
        copy._proto.layer, copy._proto.position = self._proto.layer, VECTOR2I(self._proto.position.x, self._proto.position.y)
        copy._proto.id.value = self._proto.id.value
        return copy

    def GetLayer(self):
        return self._proto.layer

    def SetLayer(self, layer):
        self._touch()
        self._proto.layer = int(layer)

    def GetPosition(self):
        return VECTOR2I(self._proto.position.x, self._proto.position.y)

    def SetPosition(self, position):
        self._touch()
        self._proto.position = VECTOR2I(position.x, position.y)

    SetPos = SetPosition

    def GetShape(self):
        return self._proto.shape

    def SetShape(self, aShape):
        self._touch()
        _integer(aShape, "PCB_TARGET_SetShape", 2)
        self._proto.shape = int(aShape)

    def GetSize(self):
        return self._proto.size

    def SetSize(self, aSize):
        self._touch()
        _integer(aSize, "PCB_TARGET_SetSize", 2)
        self._proto.size = int(aSize)

    def GetWidth(self):
        return self._proto.width

    def SetWidth(self, aWidth):
        self._touch()
        _integer(aWidth, "PCB_TARGET_SetWidth", 2)
        self._proto.width = int(aWidth)

    def IsLocked(self):
        return self._proto.locked

    def SetLocked(self, locked):
        self._touch()
        self._proto.locked = bool(locked)

    def Move(self, offset):
        self.SetPosition(self.GetPosition() + offset)

    def Rotate(self, centre, angle):
        from ._transform import rotate_point

        position = self.GetPosition()
        self.SetPosition(VECTOR2I(*rotate_point(position.x, position.y, centre.x, centre.y, angle.AsDegrees())))

    def GetBoundingBox(self):
        size = self._proto.size
        position = self._proto.position
        return BOX2I(VECTOR2I(position.x - size // 2, position.y - size // 2), VECTOR2I(size, size))

    def HitTest(self, aPosition, *arguments):
        if isinstance(aPosition, BOX2I):
            contained = bool(arguments[0]) if arguments else False
            accuracy = arguments[1] if len(arguments) > 1 else 0
            box = BOX2I(aPosition.GetPosition(), aPosition.GetSize())
            box.Inflate(accuracy)
            return box.Contains(self.GetBoundingBox()) if contained else box.Intersects(self.GetBoundingBox())
        accuracy = arguments[0] if arguments else 0
        position = self._proto.position
        radius = accuracy + self._proto.size // 2
        return abs(aPosition.x - position.x) <= radius and abs(aPosition.y - position.y) <= radius

    def GetEffectiveShape(self, aLayer, aFlash=C.FLASHING_DEFAULT):
        from ._shape_base import as_shape_view
        from ._shape_simple import SHAPE_CIRCLE

        return as_shape_view(SHAPE_CIRCLE(self.GetPosition(), self._proto.size // 2))

    def TransformShapeToPolygon(self, aBuffer, aLayer, aClearance, aError, aErrorLoc, ignoreLineWidth=False):
        raise NotImplementedError("PCB_TARGET.TransformShapeToPolygon needs a detached PCB_SHAPE polygon: not provided")

    def GetItemDescription(self, aUnitsProvider=None, aFull=True):
        return "Target"

    def __eq__(self, other):
        return isinstance(other, PCB_TARGET) and (self._proto.shape, self._proto.size, self._proto.width, self._proto.layer, self.GetPosition()) == (
            other._proto.shape,
            other._proto.size,
            other._proto.width,
            other._proto.layer,
            other.GetPosition(),
        )

    def __hash__(self):
        return hash(self._proto.id.value)

    def Similarity(self, aOther):
        if not isinstance(aOther, PCB_TARGET):
            return 0.0
        similarity = 1.0
        for ours, theirs in ((self.GetShape(), aOther.GetShape()), (self.GetSize(), aOther.GetSize()), (self.GetWidth(), aOther.GetWidth()), (self.GetLayer(), aOther.GetLayer()), (self.GetPosition(), aOther.GetPosition())):
            if ours != theirs:
                similarity *= 0.9
        return similarity


class MARKER_BASE:
    thisown = True
    MARKER_UNSPEC = 0
    MARKER_ERC = 1
    MARKER_DRC = 2
    MARKER_RATSNEST = 3
    MARKER_PARITY = 4
    MARKER_DRAWING_SHEET = 5
    MARKER_SIMUL = 6

    def __init__(self, *arguments):
        if type(self) is MARKER_BASE:
            raise AttributeError("No constructor defined - class is abstract")

    def _marker_state(self):
        state = self.__dict__.get("_state")
        if state is None:
            state = self.__dict__["_state"] = {"position": VECTOR2I(0, 0), "excluded": False, "comment": "", "scale": 1, "type": 0, "item": None}
        return state

    @property
    def m_Pos(self):
        return self._marker_state()["position"]

    @m_Pos.setter
    def m_Pos(self, value):
        self._marker_state()["position"] = VECTOR2I(value.x, value.y)

    def GetPos(self):
        return self._marker_state()["position"]

    def GetMarkerType(self):
        return self._marker_state()["type"]

    def SetMarkerType(self, aMarkerType):
        self._marker_state()["type"] = int(aMarkerType)

    def IsExcluded(self):
        return self._marker_state()["excluded"]

    def SetExcluded(self, aExcluded, aComment=""):
        state = self._marker_state()
        state["excluded"] = bool(aExcluded)
        state["comment"] = str(aComment)

    def GetComment(self):
        return self._marker_state()["comment"]

    def IsTreatedAsExcluded(self):
        return self._marker_state()["excluded"]

    def MarkerScale(self):
        return self._marker_state()["scale"]

    def SetMarkerScale(self, aScale):
        self._marker_state()["scale"] = int(aScale)

    def GetRCItem(self):
        return self._marker_state()["item"]

    def GetSeverity(self):
        raise NotImplementedError("MARKER_BASE.GetSeverity needs an RC_ITEM: not provided")

    def GetUUID(self):
        raise NotImplementedError("MARKER_BASE.GetUUID needs an RC_ITEM: not provided")

    def GetBoundingBoxMarker(self):
        scale = self._marker_state()["scale"]
        position = self._marker_state()["position"]
        return BOX2I(position, VECTOR2I(scale * 1000000, scale * 1000000))

    def HitTestMarker(self, *arguments):
        raise NotImplementedError("MARKER_BASE.HitTestMarker is not provided")

    def ShapeToPolygon(self, *arguments):
        raise NotImplementedError("MARKER_BASE.ShapeToPolygon is not provided")


class PCB_MARKER(BOARD_ITEM, MARKER_BASE):
    _class_name = "PCB_MARKER"
    _type = C.PCB_MARKER_T

    def __init__(self, aItem=None, aPos=None, aLayer=C.F_Cu):
        if aItem is None:
            raise TypeError("invalid null reference in method 'new_PCB_MARKER', argument 1 of type 'std::shared_ptr< RC_ITEM >'\nAdditional information:\nWrong number or type of arguments for overloaded function 'new_PCB_MARKER'.\n  Possible C/C++ prototypes are:\n    PCB_MARKER::PCB_MARKER(std::shared_ptr< RC_ITEM >,VECTOR2I const &,int)\n    PCB_MARKER::PCB_MARKER(std::shared_ptr< RC_ITEM >,VECTOR2I const &)\n")
        raise NotImplementedError("PCB_MARKER needs an RC_ITEM: not provided")

    def GetLayer(self):
        return self.__dict__.get("_layer", C.F_Cu)

    def GetColorLayer(self):
        raise NotImplementedError("PCB_MARKER.GetColorLayer needs an RC_ITEM: not provided")

    def GetPath(self):
        raise NotImplementedError("PCB_MARKER.GetPath needs an RC_ITEM: not provided")

    def SetPath(self, aShapes, aStart):
        raise NotImplementedError("PCB_MARKER.SetPath needs an RC_ITEM: not provided")

    def GetShapes(self):
        raise NotImplementedError("PCB_MARKER.GetShapes needs an RC_ITEM: not provided")

    def SetZoom(self, aZoomFactor):
        raise NotImplementedError("PCB_MARKER.SetZoom needs an RC_ITEM: not provided")

    def SerializeToString(self):
        raise NotImplementedError("PCB_MARKER.SerializeToString needs an RC_ITEM: not provided")

    def DeserializeFromString(self, aData):
        raise NotImplementedError("PCB_MARKER.DeserializeFromString needs an RC_ITEM: not provided")
