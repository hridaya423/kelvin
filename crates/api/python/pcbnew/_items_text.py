from ._items import *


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
        which = self._proto.shape.WhichOneof("geometry")
        if which == "arc":
            return self.GetCenter()
        if which == "polygon":
            polygons = self.GetPolyShape()
            if polygons.OutlineCount() and polygons.Outline(0).PointCount():
                point = polygons.Outline(0).CPoint(0)
                return VECTOR2I(point.x, point.y)
            return VECTOR2I(0, 0)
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
            stored = self._board._stored_arc_center(self) if self._board is not None else None
            return VECTOR2I(*(stored or calc_arc_center(*self._arc_points())))
        if which == "circle":
            return vector(self._proto.shape.circle.center)
        return self.GetStart()

    def GetRadius(self):
        which = self._proto.shape.WhichOneof("geometry")
        if which == "arc":
            center, start = self.GetCenter(), self.GetStart()
            return euclidean_norm(start.x - center.x, start.y - center.y, True)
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
        from ._items import FOOTPRINT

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

    def GetTextSize(self):
        return VECTOR2I(self._proto.text.attributes.size.x_nm, self._proto.text.attributes.size.y_nm)

    def SetTextSize(self, size):
        self._proto.text.attributes.size.x_nm = int(size.x)
        self._proto.text.attributes.size.y_nm = int(size.y)
        self._touch()

    def SetTextWidth(self, width):
        self._proto.text.attributes.size.x_nm = int(width)
        self._touch()

    def SetTextHeight(self, height):
        self._proto.text.attributes.size.y_nm = int(height)
        self._touch()

    def SetTextThickness(self, thickness):
        self._proto.text.attributes.stroke_width.value_nm = int(thickness)
        self._touch()

    def GetTextPos(self):
        return self.GetPosition()

    def SetTextPos(self, position):
        self.SetPosition(position)

    def SetTextX(self, x):
        self._proto.text.position.x_nm = int(x)
        self._touch()

    def SetTextY(self, y):
        self._proto.text.position.y_nm = int(y)
        self._touch()

    def Offset(self, offset):
        self._proto.text.position.x_nm += int(offset.x)
        self._proto.text.position.y_nm += int(offset.y)
        self._touch()

    def SetItalic(self, value):
        self._proto.text.attributes.italic = bool(value)
        self._touch()

    def SetItalicFlag(self, value):
        self.SetItalic(value)

    def SetBold(self, value):
        attributes = self._proto.text.attributes
        value = bool(value)
        if attributes.bold != value and attributes.font_name in ("", "KiCad Font"):
            size = min(attributes.size.x_nm, attributes.size.y_nm)
            if value:
                self._stored_stroke = attributes.stroke_width.value_nm
                attributes.stroke_width.value_nm = int(size / 5.0 + 0.5)
            elif getattr(self, "_stored_stroke", 0):
                attributes.stroke_width.value_nm = self._stored_stroke
            else:
                attributes.stroke_width.value_nm = int(size / 8.0 + 0.5)
                self._stored_stroke = attributes.stroke_width.value_nm
        attributes.bold = value
        self._touch()

    def SetBoldFlag(self, value):
        self.SetBold(value)

    def SetVisible(self, value):
        self._proto.text.attributes.visible = bool(value)
        self._touch()

    def GetLineSpacing(self):
        return self._proto.text.attributes.line_spacing

    def SetLineSpacing(self, spacing):
        self._proto.text.attributes.line_spacing = float(spacing)
        self._touch()

    def IsMultilineAllowed(self):
        return self._proto.text.attributes.multiline

    def SetMultilineAllowed(self, value):
        self._proto.text.attributes.multiline = bool(value)
        self._touch()

    def HasTextVars(self):
        return "${" in self.GetText()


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

    GetItemsDeque = GetItems
    GetBoardItems = GetItems

    def IsOnLayer(self, layer):
        return any(member.IsOnLayer(layer) for member in self.GetItems())

    def ContainsItem(self, item):
        return any(member.value == item.m_Uuid.AsString() for member in self._proto.items)

    def AddItem(self, item):
        if not self.ContainsItem(item):
            self._proto.items.add().value = item.m_Uuid.AsString()
            self._touch()

    def RemoveItem(self, item):
        kept = [member.value for member in self._proto.items if member.value != item.m_Uuid.AsString()]
        if len(kept) != len(self._proto.items):
            del self._proto.items[:]
            for identity in kept:
                self._proto.items.add().value = identity
            self._touch()

    def RemoveAll(self):
        if self._proto.items:
            del self._proto.items[:]
            self._touch()

    def HasDesignBlockLink(self):
        return False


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
