import re
import uuid
import math

from kipy.proto.board import board_types_pb2 as proto
from kipy.proto.common.commands import editor_commands_pb2 as editor_commands
from kipy.proto.common.types import base_types_pb2 as base

from ._session import Session

from . import _constants as C
from ._geometry import BOX2I, EDA_ANGLE, VECTOR2I, KiROUND, euclidean_norm
from ._arc import arc_angle_degrees, arc_radius, calc_arc_center, vector_angle_degrees
from ._layers import canonical_layer_name, layer_from_proto, layer_to_proto
from ._transform import move_message, normalize_degrees, normalize_degrees_180, rotate_message

PAD_SHAPES = {
    proto.PadStackShape.PSS_CIRCLE: C.PAD_SHAPE_CIRCLE,
    proto.PadStackShape.PSS_RECTANGLE: C.PAD_SHAPE_RECT,
    proto.PadStackShape.PSS_OVAL: C.PAD_SHAPE_OVAL,
    proto.PadStackShape.PSS_TRAPEZOID: C.PAD_SHAPE_TRAPEZOID,
    proto.PadStackShape.PSS_ROUNDRECT: C.PAD_SHAPE_ROUNDRECT,
    proto.PadStackShape.PSS_CHAMFEREDRECT: C.PAD_SHAPE_CHAMFERED_RECT,
    proto.PadStackShape.PSS_CUSTOM: C.PAD_SHAPE_CUSTOM,
}
PAD_SHAPES_TO_PROTO = {value: key for key, value in PAD_SHAPES.items()}
PAD_ATTRIBUTES = {
    proto.PadType.PT_PTH: C.PAD_ATTRIB_PTH,
    proto.PadType.PT_SMD: C.PAD_ATTRIB_SMD,
    proto.PadType.PT_EDGE_CONNECTOR: C.PAD_ATTRIB_CONN,
    proto.PadType.PT_NPTH: C.PAD_ATTRIB_NPTH,
}
PAD_ATTRIBUTES_TO_PROTO = {value: key for key, value in PAD_ATTRIBUTES.items()}
VIA_TYPES = {
    proto.ViaType.VT_THROUGH: C.VIATYPE_THROUGH,
    proto.ViaType.VT_BLIND_BURIED: C.VIATYPE_BLIND,
    proto.ViaType.VT_MICRO: C.VIATYPE_MICROVIA,
    proto.ViaType.VT_BLIND: C.VIATYPE_BLIND,
    proto.ViaType.VT_BURIED: C.VIATYPE_BURIED,
}
VIA_TYPES_TO_PROTO = {
    C.VIATYPE_THROUGH: proto.ViaType.VT_THROUGH,
    C.VIATYPE_BLIND: proto.ViaType.VT_BLIND,
    C.VIATYPE_BURIED: proto.ViaType.VT_BURIED,
    C.VIATYPE_MICROVIA: proto.ViaType.VT_MICRO,
}


def _read_zone_min_thickness(path):
    try:
        with open(path, encoding="utf-8") as handle:
            text = handle.read()
    except OSError:
        return {}
    values = {}
    for match in re.finditer(r'\(zone\s.*?\(uuid "([^"]+)"\)(.*?)\(polygon', text, re.DOTALL):
        thickness = re.search(r"\(min_thickness\s+(-?[0-9.]+)\)", match.group(2))
        if thickness:
            values[match.group(1)] = int(round(float(thickness.group(1)) * 1e6))
    return values


class ItemList(list):
    def size(self):
        return len(self)

    def empty(self):
        return len(self) == 0

    def front(self):
        return self[0]

    def back(self):
        return self[-1]

    def push_back(self, item):
        self.append(item)


class TRACKS(ItemList):
    pass


class DRAWINGS(ItemList):
    pass


class PADS(ItemList):
    pass


class KIID_PATH:
    def __init__(self, values=()):
        self._values = list(values)

    def AsString(self):
        return "".join("/" + value for value in self._values)

    def __str__(self):
        return self.AsString()

    def __len__(self):
        return len(self._values)

    def __eq__(self, other):
        return self._values == other._values

    def empty(self):
        return not self._values

    def size(self):
        return len(self._values)


class KIID:
    def __init__(self, text=""):
        self._text = text

    def AsString(self):
        return self._text

    AsLegacyTimestampString = AsString

    def __eq__(self, other):
        return isinstance(other, KIID) and self._text == other._text

    def __hash__(self):
        return hash(self._text)

    def __str__(self):
        return self._text

    def __repr__(self):
        return f"KIID({self._text!r})"


def vector(message):
    return VECTOR2I(message.x_nm, message.y_nm)


def set_vector(message, value):
    message.x_nm = int(value.x)
    message.y_nm = int(value.y)


class EDA_ITEM:
    _type = C.NOT_USED
    _class_name = "EDA_ITEM"

    def __init__(self, message=None, board=None):
        self._proto = message if message is not None else self._new_message()
        self._board = board
        self._parent = None
        self._flags = 0

    @classmethod
    def _new_message(cls):
        return None

    def _touch(self):
        if self._board is not None:
            self._board._mark_changed(self)
            if isinstance(self._parent, FOOTPRINT):
                self._parent._sync_child(self)
                self._board._mark_changed(self._parent)

    @property
    def m_Uuid(self):
        return KIID(self._proto.id.value if hasattr(self._proto, "id") else "")

    def GetUUID(self):
        return self.m_Uuid

    def Type(self):
        return self._type

    def GetClass(self):
        return self._class_name

    PyGetClass = GetClass

    def GetParent(self):
        return self._parent if self._parent is not None else self._board

    def GetBoard(self):
        return self._board

    def IsType(self, types):
        return self._type in types

    def GetFlags(self):
        return self._flags

    def SetFlags(self, flags):
        self._flags |= flags

    def ClearFlags(self, flags=0xFFFFFFFF):
        self._flags &= ~flags

    def HasFlag(self, flag):
        return bool(self._flags & flag)

    def IsSelected(self):
        return False

    def IsNew(self):
        return False

    def IsModified(self):
        return False

    def Clone(self):
        copy = self.__class__(self._proto.__class__(), None)
        copy._proto.CopyFrom(self._proto)
        return copy

    def Duplicate(self, add_to_parent_group=True, commit=None):
        copy = self.Clone()
        if hasattr(copy._proto, "id"):
            copy._proto.id.value = str(uuid.uuid4())
        return copy

    def __eq__(self, other):
        return isinstance(other, EDA_ITEM) and other._proto.__class__ is self._proto.__class__ and other.m_Uuid == self.m_Uuid and self.m_Uuid.AsString() != ""

    def __hash__(self):
        return hash((self._class_name, self.m_Uuid.AsString(), id(self) if not self.m_Uuid.AsString() else 0))


class BOARD_ITEM(EDA_ITEM):
    _class_name = "BOARD_ITEM"
    _layer_field = "layer"
    _position_field = None

    def GetLayer(self):
        return layer_from_proto(getattr(self._proto, self._layer_field))

    def SetLayer(self, layer):
        setattr(self._proto, self._layer_field, layer_to_proto(layer))
        self._touch()

    def GetLayerName(self):
        if self._board is not None:
            return self._board.GetLayerName(self.GetLayer())
        return canonical_layer_name(self.GetLayer())

    def GetLayerSet(self):
        from ._lset import LSET

        return LSET._from([self.GetLayer()])

    def IsOnLayer(self, layer):
        return self.GetLayer() == layer

    def IsOnCopperLayer(self):
        from ._layers import is_copper_layer

        return is_copper_layer(self.GetLayer())

    def IsLocked(self):
        return getattr(self._proto, "locked", base.LockedState.LS_UNLOCKED) == base.LockedState.LS_LOCKED

    def SetLocked(self, locked):
        self._proto.locked = base.LockedState.LS_LOCKED if locked else base.LockedState.LS_UNLOCKED
        self._touch()

    def GetPosition(self):
        return vector(getattr(self._proto, self._position_field))

    def SetPosition(self, position):
        set_vector(getattr(self._proto, self._position_field), position)
        self._touch()

    SetPos = SetPosition

    def GetX(self):
        return self.GetPosition().x

    def GetY(self):
        return self.GetPosition().y

    def SetX(self, value):
        position = self.GetPosition()
        self.SetPosition(VECTOR2I(value, position.y))

    def SetY(self, value):
        position = self.GetPosition()
        self.SetPosition(VECTOR2I(position.x, value))

    def GetCenter(self):
        return self.GetPosition()

    def Move(self, offset):
        self.SetPosition(self.GetPosition() + offset)

    def GetParentFootprint(self):
        return self._parent if isinstance(self._parent, FOOTPRINT) else None

    def _bounding_box_mode(self):
        return editor_commands.BoundingBoxMode.BBM_ITEM_ONLY

    def GetBoundingBox(self):
        board = self._board
        if board is not None and board._session is not None and self.m_Uuid.AsString():
            box = board._bounding_box(self, self._bounding_box_mode())
            if box is not None:
                return box
        return BOX2I(self.GetPosition(), VECTOR2I(0, 0))


    def GetParentGroup(self):
        board = self._board
        if board is None or board._session is None:
            return None
        identity = self.m_Uuid.AsString()
        if not identity:
            return None
        for group in board.Groups():
            if any(item.value == identity for item in group._proto.items):
                return group
        return None


class BOARD_CONNECTED_ITEM(BOARD_ITEM):
    _class_name = "BOARD_CONNECTED_ITEM"

    def _net_message(self):
        return self._proto.net

    def GetNetCode(self):
        message = self._net_message()
        if message.code.value == 0 and message.name and self._board is not None:
            net = self._board.FindNet(message.name)
            return net.GetNetCode() if net is not None else 0
        return message.code.value

    def GetNetname(self):
        return self._net_message().name

    def GetShortNetname(self):
        name = self.GetNetname()
        return name.rsplit("/", 1)[-1]

    def GetNet(self):
        if self._board is not None:
            net = self._board.FindNet(self.GetNetCode())
            if net is not None:
                return net
        return NETINFO_ITEM(self.GetNetname(), self.GetNetCode())

    def SetNetCode(self, code):
        if self._board is not None:
            net = self._board.FindNet(code)
            self._net_message().code.value = code
            self._net_message().name = net.GetNetname() if net is not None else ""
        else:
            self._net_message().code.value = code
        self._touch()

    def SetNet(self, net):
        self._net_message().code.value = net.GetNetCode()
        self._net_message().name = net.GetNetname()
        self._touch()

    def GetNetClassName(self):
        if self._board is not None:
            return self._board._net_class_name(self.GetNetname())
        return "Default"


class NETINFO_ITEM(BOARD_ITEM):
    _class_name = "NETINFO_ITEM"
    _type = C.PCB_NETINFO_T

    def __init__(self, name="", code=0, board=None):
        super().__init__(None, board)
        self._name = name if isinstance(name, str) else ""
        self._code = code

    def GetNetname(self):
        return self._name

    def GetNetCode(self):
        return self._code

    def GetShortNetname(self):
        return self._name.rsplit("/", 1)[-1]

    def GetDisplayNetname(self):
        return self._name

    def GetNetClassName(self):
        return self._board._net_class_name(self._name) if self._board is not None else "Default"

    def SetNetname(self, name):
        self._name = name

    def SetNetCode(self, code):
        self._code = code

    def HasAutoGeneratedNetname(self):
        return self._name.startswith("Net-(") or self._name.startswith("unconnected-(")

    @property
    def m_Uuid(self):
        return KIID("")


class PCB_TRACK(BOARD_CONNECTED_ITEM):
    _class_name = "PCB_TRACK"
    _type = C.PCB_TRACE_T

    def __init__(self, message=None, board=None):
        if message is not None and not hasattr(message, "DESCRIPTOR"):
            board, message = message, None
        super().__init__(message, board)

    @classmethod
    def _new_message(cls):
        message = proto.Track()
        message.layer = layer_to_proto(C.F_Cu)
        message.width.value_nm = 200000
        return message

    def GetStart(self):
        return vector(self._proto.start)

    def GetEnd(self):
        return vector(self._proto.end)

    def IsPointOnEnds(self, point, min_dist=0):
        result = 0
        if min_dist < 0:
            min_dist = self.GetWidth() // 2
        start, end = self.GetStart(), self.GetEnd()
        if min_dist == 0:
            if start.x == point.x and start.y == point.y:
                result |= C.STARTPOINT
            if end.x == point.x and end.y == point.y:
                result |= C.ENDPOINT
        else:
            if min_dist >= math.hypot(start.x - point.x, start.y - point.y):
                result |= C.STARTPOINT
            if min_dist >= math.hypot(end.x - point.x, end.y - point.y):
                result |= C.ENDPOINT
        return result

    def GetStartX(self):
        return self._proto.start.x_nm

    def GetStartY(self):
        return self._proto.start.y_nm

    def GetEndX(self):
        return self._proto.end.x_nm

    def GetEndY(self):
        return self._proto.end.y_nm

    def SetStart(self, point):
        set_vector(self._proto.start, point)
        self._touch()

    def SetEnd(self, point):
        set_vector(self._proto.end, point)
        self._touch()

    def SetStartX(self, value):
        self._proto.start.x_nm = int(value)
        self._touch()

    def SetStartY(self, value):
        self._proto.start.y_nm = int(value)
        self._touch()

    def SetEndX(self, value):
        self._proto.end.x_nm = int(value)
        self._touch()

    def SetEndY(self, value):
        self._proto.end.y_nm = int(value)
        self._touch()

    def GetWidth(self):
        return self._proto.width.value_nm

    def SetWidth(self, width):
        self._proto.width.value_nm = int(width)
        self._touch()

    def GetPosition(self):
        return self.GetStart()

    def SetPosition(self, position):
        self.SetStart(position)

    def GetLength(self):
        start, end = self.GetStart(), self.GetEnd()
        return euclidean_norm(float(end.x - start.x), float(end.y - start.y), False)

    def IsNull(self):
        return self.GetStart() == self.GetEnd()

    def GetEffectiveShape(self, *_arguments):
        raise NotImplementedError("PCB_TRACK.GetEffectiveShape")


class PCB_ARC(PCB_TRACK):
    _class_name = "PCB_ARC"
    _type = C.PCB_ARC_T

    @classmethod
    def _new_message(cls):
        message = proto.Arc()
        message.layer = layer_to_proto(C.F_Cu)
        message.width.value_nm = 200000
        return message

    def GetMid(self):
        return vector(self._proto.mid)

    def SetMid(self, point):
        set_vector(self._proto.mid, point)
        self._touch()

    def _points(self):
        start, mid, end = self.GetStart(), self.GetMid(), self.GetEnd()
        return (start.x, start.y), (mid.x, mid.y), (end.x, end.y)

    def GetPosition(self):
        return VECTOR2I(*calc_arc_center(*self._points()))

    def GetCenter(self):
        return self.GetPosition()

    def GetRadius(self):
        return arc_radius(*self._points())

    def GetAngle(self):
        return EDA_ANGLE(arc_angle_degrees(*self._points()))

    def GetLength(self):
        return self.GetRadius() * abs(self.GetAngle().AsRadians())

    def GetArcAngleStart(self):
        center = self.GetPosition()
        start = self.GetStart()
        return EDA_ANGLE(normalize_degrees(vector_angle_degrees(start.x - center.x, start.y - center.y)))

    def GetArcAngleEnd(self):
        center = self.GetPosition()
        end = self.GetEnd()
        return EDA_ANGLE(normalize_degrees(vector_angle_degrees(end.x - center.x, end.y - center.y)))


class PCB_VIA(PCB_TRACK):
    _class_name = "PCB_VIA"
    _type = C.PCB_VIA_T
    _position_field = "position"

    @classmethod
    def _new_message(cls):
        return proto.Via()

    def GetStart(self):
        return vector(self._proto.position)

    GetEnd = GetStart

    def GetPosition(self):
        return vector(self._proto.position)

    def SetPosition(self, position):
        set_vector(self._proto.position, position)
        self._touch()

    def SetStart(self, point):
        self.SetPosition(point)

    SetEnd = SetStart

    def GetWidth(self, *_layer):
        layers = self._proto.pad_stack.copper_layers
        return layers[0].size.x_nm if len(layers) else 0

    def SetWidth(self, *arguments):
        diameter = int(arguments[-1])
        stack = self._proto.pad_stack
        if not len(stack.copper_layers):
            stack.copper_layers.add()
        for layer in stack.copper_layers:
            layer.size.x_nm = diameter
            layer.size.y_nm = diameter
        self._touch()

    def GetDrill(self):
        return self._proto.pad_stack.drill.diameter.x_nm

    GetDrillValue = GetDrill

    def SetDrill(self, drill):
        self._proto.pad_stack.drill.diameter.x_nm = int(drill)
        self._proto.pad_stack.drill.diameter.y_nm = int(drill)
        self._touch()

    def GetLayerSet(self):
        from ._layers import copper_layers_in_order
        from ._lset import LSET

        if self.GetViaType() == C.VIATYPE_THROUGH:
            return LSET._from(copper_layers_in_order(self._board.GetCopperLayerCount() if self._board is not None else 2))
        count = self._board.GetCopperLayerCount() if self._board is not None else 2
        stack = copper_layers_in_order(count)
        top, bottom = self.TopLayer(), self.BottomLayer()
        if top not in stack or bottom not in stack:
            return LSET()
        return LSET._from(stack[stack.index(top) : stack.index(bottom) + 1])

    def GetViaType(self):
        return VIA_TYPES.get(self._proto.type, C.VIATYPE_NOT_DEFINED)

    def SetViaType(self, via_type):
        self._proto.type = VIA_TYPES_TO_PROTO[via_type]
        self._touch()

    def IsBlindVia(self):
        return self.GetViaType() == C.VIATYPE_BLIND

    def IsBuriedVia(self):
        return self.GetViaType() == C.VIATYPE_BURIED

    def IsMicroVia(self):
        return self.GetViaType() == C.VIATYPE_MICROVIA

    def TopLayer(self):
        return layer_from_proto(self._proto.pad_stack.drill.start_layer)

    def BottomLayer(self):
        return layer_from_proto(self._proto.pad_stack.drill.end_layer)

    def GetLayer(self):
        return self.TopLayer()

    def GetLength(self):
        return 0.0

    def IsNull(self):
        return False



class PADSTACK:
    MODE_NORMAL = 0
    MODE_FRONT_INNER_BACK = 1
    MODE_CUSTOM = 2
    UNCONNECTED_LAYER_MODE_KEEP_ALL = 0
    UNCONNECTED_LAYER_MODE_REMOVE_ALL = 2
    UNCONNECTED_LAYER_MODE_REMOVE_EXCEPT_START_AND_END = 3

    def __init__(self, pad):
        self._pad = pad

    def Mode(self):
        return {proto.PadStackType.PST_FRONT_INNER_BACK: 1, proto.PadStackType.PST_CUSTOM: 2}.get(self._pad._proto.pad_stack.type, 0)

    def UnconnectedLayerMode(self):
        return {proto.UnconnectedLayerRemoval.ULR_REMOVE: 2, proto.UnconnectedLayerRemoval.ULR_REMOVE_EXCEPT_START_AND_END: 3}.get(self._pad._proto.pad_stack.unconnected_layer_removal, 0)

    def LayerSet(self):
        return self._pad.GetLayerSet()


class PAD(BOARD_CONNECTED_ITEM):
    _class_name = "PAD"
    _type = C.PCB_PAD_T
    _position_field = "position"

    def __init__(self, message=None, board=None):
        if message is not None and not hasattr(message, "DESCRIPTOR"):
            self._owner, message = message, None
        else:
            self._owner = None
        super().__init__(message, board)

    @classmethod
    def _new_message(cls):
        return proto.Pad()

    def _first_layer(self):
        layers = self._proto.pad_stack.copper_layers
        return layers[0] if len(layers) else None

    def _entry(self, layer=None):
        layers = self._proto.pad_stack.copper_layers
        if not len(layers):
            return None
        if layer is None or self._proto.pad_stack.type != proto.PadStackType.PST_FRONT_INNER_BACK:
            return layers[0]
        wanted = C.B_Cu if layer == C.B_Cu else (C.F_Cu if layer == C.F_Cu else None)
        for entry in layers:
            from_proto = layer_from_proto(entry.layer)
            if (wanted is not None and from_proto == wanted) or (wanted is None and from_proto not in (C.F_Cu, C.B_Cu)):
                return entry
        return layers[0]

    def Padstack(self):
        return PADSTACK(self)

    def FlashLayer(self, layer, *_only_check_if_permitted):
        if not self.GetLayerSet().Contains(layer):
            return False
        return True

    def GetRoundRectCornerRadius(self, layer=None):
        entry = self._entry(layer)
        if entry is None:
            return 0
        return KiROUND(min(entry.size.x_nm, entry.size.y_nm) * entry.corner_rounding_ratio)

    def GetChamferRectRatio(self, layer=None):
        entry = self._entry(layer)
        return entry.chamfer_ratio if entry is not None else 0.0

    def GetChamferPositions(self, layer=None):
        entry = self._entry(layer)
        if entry is None:
            return 0
        corners = entry.chamfered_corners
        return (1 if corners.top_left else 0) | (2 if corners.top_right else 0) | (4 if corners.bottom_left else 0) | (8 if corners.bottom_right else 0)

    def GetDelta(self, layer=None):
        entry = self._entry(layer)
        return vector(entry.trapezoid_delta) if entry is not None else VECTOR2I(0, 0)

    def GetDrillShape(self):
        return {proto.DrillShape.DS_CIRCLE: C.PAD_DRILL_SHAPE_CIRCLE, proto.DrillShape.DS_OBLONG: C.PAD_DRILL_SHAPE_OBLONG}.get(self._proto.pad_stack.drill.shape, C.PAD_DRILL_SHAPE_UNDEFINED)

    def MergePrimitivesAsPolygon(self, *arguments):
        from ._shape import SHAPE_POLY_SET

        target = arguments[-1]
        entry = self._entry(arguments[0] if len(arguments) > 1 else None)
        if entry is None:
            return
        for shape in entry.custom_shapes:
            if shape.shape.WhichOneof("geometry") == "polygon":
                merged = SHAPE_POLY_SET._from_message(shape.shape.polygon.polygons)
                target._outlines.extend(merged._outlines)

    def GetNumber(self):
        return self._proto.number

    GetName = GetNumber

    def GetPadName(self):
        return self._proto.number

    def SetNumber(self, number):
        self._proto.number = number
        self._touch()

    SetName = SetNumber

    def SetPadName(self, number):
        self.SetNumber(number)

    def GetSize(self, *layer):
        entry = self._entry(layer[0] if layer else None)
        return vector(entry.size) if entry is not None else VECTOR2I(0, 0)

    def GetSizeX(self):
        return self.GetSize().x

    def GetSizeY(self):
        return self.GetSize().y

    def SetSize(self, *arguments):
        size = arguments[-1]
        stack = self._proto.pad_stack
        if not len(stack.copper_layers):
            stack.copper_layers.add()
        for layer in stack.copper_layers:
            set_vector(layer.size, size)
        self._touch()

    def GetShape(self, *layer):
        entry = self._entry(layer[0] if layer else None)
        return PAD_SHAPES.get(entry.shape, C.PAD_SHAPE_CIRCLE) if entry is not None else C.PAD_SHAPE_CIRCLE

    def SetShape(self, *arguments):
        shape = arguments[-1]
        stack = self._proto.pad_stack
        if not len(stack.copper_layers):
            stack.copper_layers.add()
        for layer in stack.copper_layers:
            layer.shape = PAD_SHAPES_TO_PROTO[shape]
        self._touch()

    def GetOffset(self, *layer):
        entry = self._entry(layer[0] if layer else None)
        return vector(entry.offset) if entry is not None else VECTOR2I(0, 0)

    def GetDrillSize(self):
        drill = self._proto.pad_stack.drill
        return VECTOR2I(drill.diameter.x_nm, drill.diameter.y_nm)

    def GetDrillSizeX(self):
        return self._proto.pad_stack.drill.diameter.x_nm

    def GetDrillSizeY(self):
        return self._proto.pad_stack.drill.diameter.y_nm

    def SetDrillSize(self, size):
        set_vector(self._proto.pad_stack.drill.diameter, size)
        self._touch()

    def GetAttribute(self):
        return PAD_ATTRIBUTES.get(self._proto.type, C.PAD_ATTRIB_SMD)

    def SetAttribute(self, attribute):
        self._proto.type = PAD_ATTRIBUTES_TO_PROTO[attribute]
        self._touch()

    def GetOrientation(self):
        return EDA_ANGLE(self._proto.pad_stack.angle.value_degrees)

    def GetOrientationDegrees(self):
        return self._proto.pad_stack.angle.value_degrees

    def SetOrientation(self, angle):
        self._proto.pad_stack.angle.value_degrees = angle.AsDegrees()
        self._touch()

    def SetOrientationDegrees(self, degrees):
        self._proto.pad_stack.angle.value_degrees = float(degrees)
        self._touch()

    def GetRoundRectRadiusRatio(self, *layer):
        entry = self._entry(layer[0] if layer else None)
        return entry.corner_rounding_ratio if entry is not None else 0.0

    def GetPadToDieLength(self):
        return self._proto.pad_to_die_length.value_nm

    def GetLayerSet(self):
        from ._lset import LSET

        return LSET._from([layer_from_proto(layer) for layer in self._proto.pad_stack.layers])

    def GetLayer(self):
        return C.F_Cu

    def IsOnLayer(self, layer):
        return self.GetLayerSet().Contains(layer)


ZONE_CONNECTION_FROM_PROTO = {
    0: C.ZONE_CONNECTION_INHERITED,
    1: C.ZONE_CONNECTION_INHERITED,
    2: C.ZONE_CONNECTION_NONE,
    3: C.ZONE_CONNECTION_THERMAL,
    4: C.ZONE_CONNECTION_FULL,
    5: C.ZONE_CONNECTION_THT_THERMAL,
}
ZONE_CONNECTION_TO_PROTO = {value: key for key, value in ZONE_CONNECTION_FROM_PROTO.items() if key}


class FOOTPRINT(BOARD_ITEM):
    _class_name = "FOOTPRINT"
    _type = C.PCB_FOOTPRINT_T
    _position_field = "position"

    def __init__(self, message=None, board=None):
        self._source = None
        if isinstance(message, FOOTPRINT):
            self._source = message
            copied = proto.FootprintInstance()
            copied.CopyFrom(message._proto)
            message, board = copied, None
        elif message is not None and not hasattr(message, "DESCRIPTOR"):
            board, message = message, None
        super().__init__(message, board)
        self._pads = []
        self._load_children()

    def _load_children(self):
        board = self._board
        self._graphics = []
        self._zones = []
        self._user_fields = []
        for packed in self._proto.definition.items:
            child = Session.unpack(packed)
            if isinstance(child, proto.Field):
                self._user_fields.append(child)
                continue
            wrapped = wrap(child, board) if child is not None else None
            if wrapped is None or isinstance(wrapped, PAD):
                continue
            wrapped._parent = self
            (self._zones if isinstance(wrapped, ZONE) else self._graphics).append(wrapped)

    @classmethod
    def _new_message(cls):
        return proto.FootprintInstance()

    _include_text = True

    def _bounding_box_mode(self):
        if self._include_text:
            return editor_commands.BoundingBoxMode.BBM_ITEM_AND_CHILD_TEXT
        return editor_commands.BoundingBoxMode.BBM_ITEM_ONLY

    def Pads(self):
        return PADS(self._pads)

    def GetPads(self):
        return list(self._pads)

    def GetPadCount(self, *_arguments):
        return len(self._pads)

    def FindPadByNumber(self, number, *_hint):
        for pad in self._pads:
            if pad.GetNumber() == number:
                return pad
        return None

    def GraphicalItems(self):
        return DRAWINGS(self._graphics)

    def _all_fields(self):
        messages = [self._proto.reference_field, self._proto.value_field, self._proto.datasheet_field, self._proto.description_field, *self._user_fields]
        return [PCB_FIELD(message, self, self._board) for message in messages]

    def GetFields(self):
        return ItemList(self._all_fields())

    def HasField(self, name):
        return any(field.GetName() == name for field in self._all_fields())

    def GetField(self, key):
        fields = self._all_fields()
        if isinstance(key, str):
            return next((field for field in fields if field.GetName() == key), None)
        return fields[key] if 0 <= key < len(fields) else None

    def GetFieldText(self, name):
        field = self.GetField(name)
        return field.GetText() if field is not None else ""

    def GetFieldsText(self):
        fields = {
            "Reference": self.GetReference(),
            "Value": self.GetValue(),
            "Datasheet": self._proto.datasheet_field.text.text.text,
            "Description": self._proto.description_field.text.text.text,
        }
        for field in self._user_fields:
            fields[field.name] = field.text.text.text
        return fields

    def IsOnLayer(self, layer):
        if any(pad.IsOnLayer(layer) for pad in self._pads):
            return True
        if any(zone.IsOnLayer(layer) for zone in self._zones):
            return True
        fields = (self._proto.reference_field, self._proto.value_field, self._proto.datasheet_field, self._proto.description_field, *self._user_fields)
        if any(layer_from_proto(field.text.layer) == layer for field in fields):
            return True
        return any(item.IsOnLayer(layer) for item in self._graphics)

    def Zones(self):
        return ItemList(self._zones)

    def Add(self, item, *_mode):
        item._parent = self
        if isinstance(item, PAD):
            self._pads.append(item)
        elif isinstance(item, ZONE):
            self._zones.append(item)
        else:
            self._graphics.append(item)
        self._touch()

    def GetReference(self):
        return self._proto.reference_field.text.text.text

    def SetReference(self, reference):
        self._proto.reference_field.text.text.text = reference
        self._touch()

    def GetValue(self):
        return self._proto.value_field.text.text.text

    def SetValue(self, value):
        self._proto.value_field.text.text.text = value
        self._touch()

    def Reference(self):
        return PCB_FIELD(self._proto.reference_field, self, self._board)

    def Value(self):
        return PCB_FIELD(self._proto.value_field, self, self._board)

    def GetFPIDAsString(self):
        identifier = self._proto.definition.id
        return f"{identifier.library_nickname}:{identifier.entry_name}" if identifier.library_nickname else identifier.entry_name

    def GetFPID(self):
        return LIB_ID(self._proto.definition.id)

    def GetOrientation(self):
        return EDA_ANGLE(self._proto.orientation.value_degrees)

    def GetOrientationDegrees(self):
        return self._proto.orientation.value_degrees

    def _sync_child(self, child):
        for packed in self._proto.definition.items:
            message = Session.unpack(packed)
            if type(message) is type(child._proto) and message.id.value == child._proto.id.value:
                packed.Pack(child._proto)
                return

    def _transform_children(self, transform):
        for packed in self._proto.definition.items:
            message = Session.unpack(packed)
            if message is not None:
                transform(message)
                packed.Pack(message)
        for field in (
            self._proto.reference_field,
            self._proto.value_field,
            self._proto.datasheet_field,
            self._proto.description_field,
        ):
            transform(field)

    def SetOrientation(self, angle):
        self.SetOrientationDegrees(angle.AsDegrees() if hasattr(angle, "AsDegrees") else angle * 0.1)

    def SetOrientationDegrees(self, degrees):
        old = self._proto.orientation.value_degrees
        requested = float(degrees)
        new = normalize_degrees_180(requested)
        change = requested - old
        x, y = self._proto.position.x_nm, self._proto.position.y_nm
        self._transform_children(lambda message: rotate_message(message, x, y, change))
        self._proto.orientation.value_degrees = new
        self._touch()
        self._apply()

    def SetPosition(self, position):
        dx = position.x - self._proto.position.x_nm
        dy = position.y - self._proto.position.y_nm
        self._transform_children(lambda message: move_message(message, dx, dy))
        set_vector(self._proto.position, position)
        self._touch()
        self._apply()

    SetPos = SetPosition

    def _apply(self):
        if self._board is not None:
            self._board._flush()

    def IsFlipped(self):
        return self.GetLayer() == C.B_Cu

    def GetLocalClearance(self, *_arguments):
        overrides = self._proto.overrides
        if not overrides.HasField("copper_clearance"):
            return None
        return overrides.copper_clearance.value_nm

    def SetLocalClearance(self, value):
        if value is None:
            self._proto.overrides.ClearField("copper_clearance")
        else:
            self._proto.overrides.copper_clearance.value_nm = int(value)
        self._touch()

    def GetLocalSolderMaskMargin(self):
        overrides = self._proto.overrides.solder_mask
        if not overrides.HasField("solder_mask_margin"):
            return None
        return overrides.solder_mask_margin.value_nm

    def SetLocalSolderMaskMargin(self, value):
        if value is None:
            self._proto.overrides.solder_mask.ClearField("solder_mask_margin")
        else:
            self._proto.overrides.solder_mask.solder_mask_margin.value_nm = int(value)
        self._touch()

    def GetLocalSolderPasteMargin(self):
        overrides = self._proto.overrides.solder_paste
        if not overrides.HasField("solder_paste_margin"):
            return None
        return overrides.solder_paste_margin.value_nm

    def SetLocalSolderPasteMargin(self, value):
        if value is None:
            self._proto.overrides.solder_paste.ClearField("solder_paste_margin")
        else:
            self._proto.overrides.solder_paste.solder_paste_margin.value_nm = int(value)
        self._touch()

    def GetLocalSolderPasteMarginRatio(self):
        overrides = self._proto.overrides.solder_paste
        if not overrides.HasField("solder_paste_margin_ratio"):
            return None
        return overrides.solder_paste_margin_ratio.value

    def SetLocalSolderPasteMarginRatio(self, value):
        if value is None:
            self._proto.overrides.solder_paste.ClearField("solder_paste_margin_ratio")
        else:
            self._proto.overrides.solder_paste.solder_paste_margin_ratio.value = float(value)
        self._touch()

    def GetLocalZoneConnection(self):
        return ZONE_CONNECTION_FROM_PROTO.get(self._proto.overrides.zone_connection, C.ZONE_CONNECTION_INHERITED)

    def SetLocalZoneConnection(self, value):
        self._proto.overrides.zone_connection = ZONE_CONNECTION_TO_PROTO[int(value)]
        self._touch()

    def GetPath(self):
        return KIID_PATH(kiid.value for kiid in self._proto.symbol_path.path)

    def GetSheetfile(self):
        return self._proto.symbol_sheet_filename

    def GetSheetname(self):
        return self._proto.symbol_sheet_name

    def GetLibDescription(self):
        return self._proto.definition.attributes.description

    GetDesc = GetLibDescription

    def SetLibDescription(self, text):
        self._proto.definition.attributes.description = text
        self._touch()

    def GetKeywords(self):
        return self._proto.definition.attributes.keywords

    def GetAttributes(self):
        return self._attribute_bits(self._proto.attributes)

    def IsDNP(self):
        return bool(self._proto.attributes.do_not_populate)

    def IsExcludedFromBOM(self):
        return bool(self._proto.attributes.exclude_from_bill_of_materials)

    def IsExcludedFromPosFiles(self):
        return bool(self._proto.attributes.exclude_from_position_files)

    def IsBoardOnly(self):
        return bool(self._proto.attributes.not_in_schematic)

    @staticmethod
    def _attribute_bits(attributes):
        bits = 0
        if attributes.mounting_style == proto.FootprintMountingStyle.FMS_THROUGH_HOLE:
            bits |= C.FP_THROUGH_HOLE
        if attributes.mounting_style == proto.FootprintMountingStyle.FMS_SMD:
            bits |= C.FP_SMD
        if attributes.exclude_from_position_files:
            bits |= C.FP_EXCLUDE_FROM_POS_FILES
        if attributes.exclude_from_bill_of_materials:
            bits |= C.FP_EXCLUDE_FROM_BOM
        if attributes.do_not_populate:
            bits |= C.FP_DNP
        if attributes.not_in_schematic:
            bits |= C.FP_BOARD_ONLY
        return bits

    def GetBoundingBox(self, include_text=True, include_invisible_text=True):
        if self._source is not None:
            return self._copy_bounding_box(include_text, include_invisible_text)
        self._include_text = bool(include_text)
        try:
            return super().GetBoundingBox()
        finally:
            self._include_text = True

    def _copy_bounding_box(self, include_text, include_invisible_text):
        source = self._source
        box = source.GetBoundingBox(include_text, include_invisible_text)
        origin = source.GetPosition()
        turn = math.radians(self.GetOrientationDegrees() - source.GetOrientationDegrees())
        cosine, sine = math.cos(turn), math.sin(turn)
        corners = []
        for x, y in ((box.GetX(), box.GetY()), (box.GetRight(), box.GetY()), (box.GetRight(), box.GetBottom()), (box.GetX(), box.GetBottom())):
            dx, dy = x - origin.x, y - origin.y
            corners.append((dx * cosine + dy * sine, -dx * sine + dy * cosine))
        position = self.GetPosition()
        low_x = min(corner[0] for corner in corners)
        low_y = min(corner[1] for corner in corners)
        high_x = max(corner[0] for corner in corners)
        high_y = max(corner[1] for corner in corners)
        return BOX2I(VECTOR2I(KiROUND(position.x + low_x), KiROUND(position.y + low_y)), VECTOR2I(KiROUND(high_x - low_x), KiROUND(high_y - low_y)))


class LIB_ID:
    def __init__(self, message):
        self._library = message.library_nickname
        self._name = message.entry_name

    def GetLibNickname(self):
        return self._library

    def GetLibItemName(self):
        return self._name

    def Format(self):
        return f"{self._library}:{self._name}" if self._library else self._name

    def __str__(self):
        return self.Format()


class ZONE(BOARD_CONNECTED_ITEM):
    _class_name = "ZONE"
    _type = C.PCB_ZONE_T

    def __init__(self, message=None, board=None):
        if message is not None and not hasattr(message, "DESCRIPTOR"):
            board, message = message, None
        super().__init__(message, board)

    @classmethod
    def _new_message(cls):
        return proto.Zone()

    def _net_message(self):
        return self._proto.copper_settings.net

    def GetZoneName(self):
        return self._proto.name

    def SetZoneName(self, name):
        self._proto.name = name
        self._touch()

    def GetAssignedPriority(self):
        return self._proto.priority

    def SetAssignedPriority(self, priority):
        self._proto.priority = priority
        self._touch()

    def GetLayer(self):
        layers = self._proto.layers
        return layer_from_proto(layers[0]) if len(layers) == 1 else C.UNDEFINED_LAYER

    def GetFirstLayer(self):
        layers = self._proto.layers
        return layer_from_proto(layers[0]) if len(layers) else C.UNDEFINED_LAYER

    def IsOnLayer(self, layer):
        return self.GetLayerSet().Contains(layer)

    def IsFilled(self):
        return self._proto.filled

    def GetIsRuleArea(self):
        return self._proto.type == proto.ZoneType.ZT_RULE_AREA

    def GetNumCorners(self):
        return sum(len(chain.nodes) for polygon in self._proto.outline.polygons for chain in [polygon.outline])

    def GetPosition(self):
        outline = self._proto.outline.polygons
        if not len(outline) or not len(outline[0].outline.nodes):
            return VECTOR2I(0, 0)
        node = outline[0].outline.nodes[0]
        return vector(node.point)

    def GetLayerSet(self):
        from ._lset import LSET

        return LSET._from(layer_from_proto(layer) for layer in self._proto.layers)

    def GetMinThickness(self):
        if self._proto.WhichOneof("settings") == "rule_area_settings":
            return self._rule_area_min_thickness()
        return self._proto.copper_settings.min_thickness.value_nm

    def _rule_area_min_thickness(self):
        session = getattr(self._board, "_session", None)
        if session is None or not session.filename:
            return 0
        values = self._board._cache.setdefault("rule_area_min_thickness", _read_zone_min_thickness(session.filename))
        return values.get(self.m_Uuid.AsString(), 0)

    def GetLocalClearance(self):
        return self._proto.copper_settings.clearance.value_nm


class PCB_SHAPE(BOARD_CONNECTED_ITEM):
    _class_name = "PCB_SHAPE"
    _type = C.PCB_SHAPE_T

    def __init__(self, message=None, board=None, shape_type=None):
        if message is not None and not hasattr(message, "DESCRIPTOR"):
            board, message = message, None
        super().__init__(message, board)

    @classmethod
    def _new_message(cls):
        return proto.BoardGraphicShape()

    def GetShape(self):
        which = self._proto.shape.WhichOneof("geometry")
        return {
            "segment": C.SHAPE_T_SEGMENT,
            "rectangle": C.SHAPE_T_RECT,
            "arc": C.SHAPE_T_ARC,
            "circle": C.SHAPE_T_CIRCLE,
            "polygon": C.SHAPE_T_POLY,
            "bezier": C.SHAPE_T_BEZIER,
        }.get(which, C.SHAPE_T_UNDEFINED)

    def GetWidth(self):
        return max(self._proto.shape.attributes.stroke.width.value_nm, 0)

    def GetStart(self):
        which = self._proto.shape.WhichOneof("geometry")
        if which == "segment":
            return vector(self._proto.shape.segment.start)
        if which == "rectangle":
            return vector(self._proto.shape.rectangle.top_left)
        if which == "arc":
            return vector(self._proto.shape.arc.start)
        if which == "circle":
            return vector(self._proto.shape.circle.center)
        if which == "bezier":
            return vector(self._proto.shape.bezier.start)
        return VECTOR2I(0, 0)

    def GetEnd(self):
        which = self._proto.shape.WhichOneof("geometry")
        if which == "segment":
            return vector(self._proto.shape.segment.end)
        if which == "rectangle":
            return vector(self._proto.shape.rectangle.bottom_right)
        if which == "arc":
            return vector(self._proto.shape.arc.end)
        if which == "circle":
            return vector(self._proto.shape.circle.radius_point)
        if which == "bezier":
            return vector(self._proto.shape.bezier.end)
        return VECTOR2I(0, 0)

    def GetPosition(self):
        return self.GetStart()

    def GetStartX(self):
        return self.GetStart().x

    def GetStartY(self):
        return self.GetStart().y

    def GetEndX(self):
        return self.GetEnd().x

    def GetEndY(self):
        return self.GetEnd().y

    def IsFilled(self):
        return self._proto.shape.attributes.fill.fill_type == base.GraphicFillType.GFT_FILLED

    IsSolidFill = IsFilled

    def _arc_points(self):
        arc = self._proto.shape.arc
        return (arc.start.x_nm, arc.start.y_nm), (arc.mid.x_nm, arc.mid.y_nm), (arc.end.x_nm, arc.end.y_nm)

    def GetArcMid(self):
        return vector(self._proto.shape.arc.mid)

    def GetCenter(self):
        which = self._proto.shape.WhichOneof("geometry")
        if which == "arc":
            return VECTOR2I(*calc_arc_center(*self._arc_points()))
        if which == "circle":
            return vector(self._proto.shape.circle.center)
        return self.GetStart()

    def GetRadius(self):
        which = self._proto.shape.WhichOneof("geometry")
        if which == "arc":
            return arc_radius(*self._arc_points())
        if which == "circle":
            center, point = self.GetStart(), self.GetEnd()
            return euclidean_norm(point.x - center.x, point.y - center.y, True)
        return 0

    def _calc_arc_angles(self):
        center = self.GetCenter()
        start = self.GetStart()
        end = self.GetEnd()
        start_angle = vector_angle_degrees(start.x - center.x, start.y - center.y)
        end_angle = vector_angle_degrees(end.x - center.x, end.y - center.y)
        if end_angle == start_angle:
            end_angle = start_angle + 360.0
        while end_angle < start_angle:
            end_angle += 360.0
        return start_angle, end_angle

    def GetArcAngle(self):
        start_angle, end_angle = self._calc_arc_angles()
        return EDA_ANGLE(end_angle - start_angle)

    GetAngle = GetArcAngle

    def GetArcAngleStart(self):
        return EDA_ANGLE(self._calc_arc_angles()[0])

    def GetBezierC1(self):
        return vector(self._proto.shape.bezier.control1)

    def GetBezierC2(self):
        return vector(self._proto.shape.bezier.control2)

    def GetRectCorners(self):
        start, end = self.GetStart(), self.GetEnd()
        return [start, VECTOR2I(end.x, start.y), end, VECTOR2I(start.x, end.y)]

    def GetPolyShape(self):
        from ._shape import SHAPE_POLY_SET

        return SHAPE_POLY_SET._from_message(self._proto.shape.polygon.polygons)

    def GetParentFootprint(self):
        parent = getattr(self, "_parent", None)
        return parent if isinstance(parent, FOOTPRINT) else None


HORIZONTAL_TO_KICAD = {0: C.GR_TEXT_H_ALIGN_CENTER, 1: C.GR_TEXT_H_ALIGN_LEFT, 2: C.GR_TEXT_H_ALIGN_CENTER, 3: C.GR_TEXT_H_ALIGN_RIGHT, 4: C.GR_TEXT_H_ALIGN_INDETERMINATE}
VERTICAL_TO_KICAD = {0: C.GR_TEXT_V_ALIGN_CENTER, 1: C.GR_TEXT_V_ALIGN_TOP, 2: C.GR_TEXT_V_ALIGN_CENTER, 3: C.GR_TEXT_V_ALIGN_BOTTOM, 4: C.GR_TEXT_V_ALIGN_INDETERMINATE}
HORIZONTAL_FROM_KICAD = {value: key for key, value in HORIZONTAL_TO_KICAD.items() if key != 0}
VERTICAL_FROM_KICAD = {value: key for key, value in VERTICAL_TO_KICAD.items() if key != 0}


class TEXT_ATTRIBUTES:
    def __init__(self, message=None):
        self._proto = base.TextAttributes()
        if message is not None:
            self._proto.CopyFrom(message)

    @property
    def m_Angle(self):
        return EDA_ANGLE(self._proto.angle.value_degrees)

    @property
    def m_Size(self):
        return vector(self._proto.size)

    @property
    def m_StrokeWidth(self):
        return self._proto.stroke_width.value_nm

    @property
    def m_Halign(self):
        return HORIZONTAL_TO_KICAD[self._proto.horizontal_alignment]

    @property
    def m_Valign(self):
        return VERTICAL_TO_KICAD[self._proto.vertical_alignment]

    @property
    def m_Italic(self):
        return self._proto.italic

    @property
    def m_Bold(self):
        return self._proto.bold

    @property
    def m_Underlined(self):
        return self._proto.underlined

    @property
    def m_Mirrored(self):
        return self._proto.mirrored

    @property
    def m_Multiline(self):
        return self._proto.multiline

    @property
    def m_KeepUpright(self):
        return self._proto.keep_upright


class PCB_TEXT(BOARD_ITEM):
    _class_name = "PCB_TEXT"
    _type = C.PCB_TEXT_T

    def __init__(self, message=None, board=None):
        if message is not None and not hasattr(message, "DESCRIPTOR"):
            board, message = message, None
        super().__init__(message, board)

    @classmethod
    def _new_message(cls):
        return proto.BoardText()

    def GetText(self):
        return self._proto.text.text

    def GetShownText(self, allow_extra_text=True, depth=0):
        from ._textvars import shown_text

        return shown_text(self._board, self.GetParentFootprint(), self, depth)

    def GetDrawRotation(self):
        rotation = self._proto.text.attributes.angle.value_degrees
        if self.GetParentFootprint() is not None and self.IsKeepUpright():
            while rotation > 90:
                rotation -= 180
            while rotation <= -90:
                rotation += 180
        else:
            rotation = normalize_degrees(rotation)
        return EDA_ANGLE(rotation)

    def GetEffectiveTextShape(self, trim_trailing=True, bounding_box=None, include_line_spacing=False):
        from ._shape import SHAPE_COMPOUND, SHAPE_SEGMENT

        session = getattr(self._board, "_session", None)
        if session is None:
            raise RuntimeError("GetEffectiveTextShape needs a board session")
        text = self._proto.text.__class__()
        text.CopyFrom(self._proto.text)
        text.attributes.angle.value_degrees = self.GetDrawRotation().AsDegrees()
        text.text = self.GetShownText(True)
        shapes = []
        for shape in session.text_shapes(text).shapes:
            segment = shape.segment
            shapes.append(
                SHAPE_SEGMENT(
                    VECTOR2I(segment.start.x_nm, segment.start.y_nm),
                    VECTOR2I(segment.end.x_nm, segment.end.y_nm),
                    shape.attributes.stroke.width.value_nm,
                )
            )
        return SHAPE_COMPOUND(shapes)

    def SetText(self, text):
        self._proto.text.text = text
        self._touch()

    def GetPosition(self):
        return vector(self._proto.text.position)

    def SetPosition(self, position):
        set_vector(self._proto.text.position, position)
        self._touch()

    def GetTextAngle(self):
        return EDA_ANGLE(self._proto.text.attributes.angle.value_degrees)

    def GetTextAngleDegrees(self):
        return self._proto.text.attributes.angle.value_degrees

    def GetTextHeight(self):
        return self._proto.text.attributes.size.y_nm

    def GetTextWidth(self):
        return self._proto.text.attributes.size.x_nm

    def GetTextThickness(self):
        return self._proto.text.attributes.stroke_width.value_nm

    def IsVisible(self):
        return self._proto.text.attributes.visible

    def IsKeepUpright(self):
        return self._proto.text.attributes.keep_upright

    def SetKeepUpright(self, value):
        self._proto.text.attributes.keep_upright = bool(value)
        self._touch()

    def GetHorizJustify(self):
        return HORIZONTAL_TO_KICAD[self._proto.text.attributes.horizontal_alignment]

    def GetVertJustify(self):
        return VERTICAL_TO_KICAD[self._proto.text.attributes.vertical_alignment]

    def SetHorizJustify(self, value):
        self._proto.text.attributes.horizontal_alignment = HORIZONTAL_FROM_KICAD[int(value)]
        self._touch()

    def SetVertJustify(self, value):
        self._proto.text.attributes.vertical_alignment = VERTICAL_FROM_KICAD[int(value)]
        self._touch()

    def SetTextAngle(self, angle):
        self._proto.text.attributes.angle.value_degrees = angle.AsDegrees()
        self._touch()

    def SetTextAngleDegrees(self, degrees):
        self._proto.text.attributes.angle.value_degrees = float(degrees)
        self._touch()

    def GetAttributes(self):
        return TEXT_ATTRIBUTES(self._proto.text.attributes)

    def SetAttributes(self, source, set_position=True):
        if isinstance(source, TEXT_ATTRIBUTES):
            self._proto.text.attributes.CopyFrom(source._proto)
        else:
            self._proto.text.attributes.CopyFrom(source._proto.text.attributes)
            if set_position:
                self._proto.text.position.CopyFrom(source._proto.text.position)
        self._touch()

    def IsMirrored(self):
        return self._proto.text.attributes.mirrored

    def SetMirrored(self, value):
        self._proto.text.attributes.mirrored = bool(value)
        self._touch()

    def IsItalic(self):
        return self._proto.text.attributes.italic

    def IsBold(self):
        return self._proto.text.attributes.bold


class PCB_FIELD(PCB_TEXT):
    _class_name = "PCB_FIELD"
    _type = C.PCB_FIELD_T

    def __init__(self, message, footprint, board):
        super().__init__(message.text, board)
        self._field = message
        self._footprint = footprint
        self._parent = footprint

    def _touch(self):
        if self._board is not None:
            self._board._mark_changed(self._footprint)

    def GetName(self, *_arguments):
        return self._field.name

    def IsVisible(self):
        return self._field.visible

    def IsReference(self):
        return self._field.name == "Reference"

    def IsValue(self):
        return self._field.name == "Value"

    def IsDatasheet(self):
        return self._field.name == "Datasheet"

    def IsDescription(self):
        return self._field.name == "Description"

    def IsMandatory(self):
        return self._field.name in ("Reference", "Value", "Datasheet", "Description")

    def GetId(self):
        return {"Reference": 0, "Value": 1, "Datasheet": 2, "Description": 3}.get(self._field.name, 4)


class PCB_TEXTBOX(PCB_TEXT):
    _class_name = "PCB_TEXTBOX"
    _type = C.PCB_TEXTBOX_T

    @classmethod
    def _new_message(cls):
        return proto.BoardTextBox()

    def GetText(self):
        return self._proto.textbox.text

    GetShownText = GetText

    def GetStart(self):
        return vector(self._proto.textbox.top_left)

    def GetEnd(self):
        return vector(self._proto.textbox.bottom_right)

    def GetPosition(self):
        return self.GetStart()


class PCB_GROUP(BOARD_ITEM):
    _class_name = "PCB_GROUP"
    _type = C.PCB_GROUP_T

    @classmethod
    def _new_message(cls):
        return proto.Group()

    def GetName(self):
        return self._proto.name

    def SetName(self, name):
        self._proto.name = name
        self._touch()

    def GetItems(self):
        board = self._board
        wanted = {item.value for item in self._proto.items}
        found = []
        if board is not None:
            for pool in (board.GetFootprints(), board.GetTracks(), board.GetDrawings(), board.Zones(), board.Groups()):
                found.extend(item for item in pool if item.m_Uuid.AsString() in wanted)
        return ItemList(found)


class PCB_DIMENSION_BASE(BOARD_ITEM):
    _class_name = "PCB_DIMENSION_BASE"
    _type = C.PCB_DIM_ALIGNED_T

    @classmethod
    def _new_message(cls):
        return proto.Dimension()


class PCB_DIM_ALIGNED(PCB_DIMENSION_BASE):
    _class_name = "PCB_DIM_ALIGNED"
    _type = C.PCB_DIM_ALIGNED_T


class PCB_DIM_ORTHOGONAL(PCB_DIM_ALIGNED):
    _class_name = "PCB_DIM_ORTHOGONAL"
    _type = C.PCB_DIM_ORTHOGONAL_T


class PCB_DIM_RADIAL(PCB_DIMENSION_BASE):
    _class_name = "PCB_DIM_RADIAL"
    _type = C.PCB_DIM_RADIAL_T


class PCB_DIM_LEADER(PCB_DIMENSION_BASE):
    _class_name = "PCB_DIM_LEADER"
    _type = C.PCB_DIM_LEADER_T


class PCB_DIM_CENTER(PCB_DIMENSION_BASE):
    _class_name = "PCB_DIM_CENTER"
    _type = C.PCB_DIM_CENTER_T


class PCB_BARCODE(BOARD_ITEM):
    _class_name = "PCB_BARCODE"
    _type = C.PCB_BARCODE_T


class PCB_REFERENCE_IMAGE(BOARD_ITEM):
    _class_name = "PCB_REFERENCE_IMAGE"
    _type = C.PCB_REFERENCE_IMAGE_T


def wrap(message, board):
    if isinstance(message, proto.Track):
        return PCB_TRACK(message, board)
    if isinstance(message, proto.Arc):
        return PCB_ARC(message, board)
    if isinstance(message, proto.Via):
        return PCB_VIA(message, board)
    if isinstance(message, proto.Pad):
        return PAD(message, board)
    if isinstance(message, proto.FootprintInstance):
        return FOOTPRINT(message, board)
    if isinstance(message, proto.BoardGraphicShape):
        return PCB_SHAPE(message, board)
    if isinstance(message, proto.BoardText):
        return PCB_TEXT(message, board)
    if isinstance(message, proto.BoardTextBox):
        return PCB_TEXTBOX(message, board)
    if isinstance(message, proto.Zone):
        return ZONE(message, board)
    if isinstance(message, proto.Group):
        return PCB_GROUP(message, board)
    if isinstance(message, proto.Dimension):
        kind = message.WhichOneof("dimension_style") or ""
        classes = {
            "aligned": PCB_DIM_ALIGNED,
            "orthogonal": PCB_DIM_ORTHOGONAL,
            "radial": PCB_DIM_RADIAL,
            "leader": PCB_DIM_LEADER,
            "center": PCB_DIM_CENTER,
        }
        return classes.get(kind, PCB_DIM_ALIGNED)(message, board)
    if isinstance(message, proto.Barcode):
        return PCB_BARCODE(message, board)
    if isinstance(message, proto.ReferenceImage):
        return PCB_REFERENCE_IMAGE(message, board)
    return None
