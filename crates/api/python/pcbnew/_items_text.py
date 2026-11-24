import math
from ._items import *
from ._eda_shape import EDA_SHAPE
from ._eda_text_set import EDA_TEXT_SET
from ._item_reads import SHAPE_FRIENDLY_NAMES


SHAPE_NAMES = {"segment": "Line", "rectangle": "Rect", "arc": "Arc", "circle": "Circle", "bezier": "Bezier Curve", "polygon": "Polygon"}


class PCB_SHAPE(SHAPE_VIEW, EDA_SHAPE, BOARD_CONNECTED_ITEM, SOLDER_MASK_READS):
    _class_name = "PCB_SHAPE"
    _type = C.PCB_SHAPE_T
    _mask_field = 7

    def HasLineStroke(self):
        return True

    def IsConnected(self):
        from ._layer_ids import IsCopperLayer

        return IsCopperLayer(self.GetLayer())

    def GetFriendlyName(self):
        return SHAPE_FRIENDLY_NAMES.get(self._proto.shape.WhichOneof("geometry"), "Unrecognized")

    def GetFocusPosition(self):
        return self.GetCenter()

    def GetShapeStr(self):
        return SHAPE_NAMES.get(self._proto.shape.WhichOneof("geometry"), "??")

    def GetConnectionPoints(self):
        if self.IsSolidFill():
            return (self.GetCenter(),)
        which = self._proto.shape.WhichOneof("geometry")
        if which == "circle":
            center, radius = self.GetCenter(), self.GetRadius()
            return tuple(VECTOR2I(center.x + dx, center.y + dy) for dx, dy in ((0, radius), (radius, 0), (0, -radius), (-radius, 0)))
        if which == "arc":
            return (self.GetArcMid(), self.GetStart(), self.GetEnd())
        if which == "polygon":
            return tuple(point for outline, _ in self.GetPolyShape()._outlines for point in outline._points)
        if which == "rectangle":
            return tuple(self.GetRectCorners())
        return (self.GetStart(), self.GetEnd())

    def __init__(self, message=None, board=None, shape_type=None):
        if message is not None and not hasattr(message, "DESCRIPTOR"):
            board, message = message, None
        super().__init__(message, board)

    @classmethod
    def _new_message(cls):
        message = proto.BoardGraphicShape()
        message.layer = layer_to_proto(C.F_Cu)
        message.shape.segment.SetInParent()
        message.shape.attributes.stroke.width.value_nm = 100000
        return message

    def GetParentFootprint(self):
        parent = getattr(self, "_parent", None)
        from ._items import FOOTPRINT

        return parent if isinstance(parent, FOOTPRINT) else None


HORIZONTAL_TO_KICAD = {0: C.GR_TEXT_H_ALIGN_CENTER, 1: C.GR_TEXT_H_ALIGN_LEFT, 2: C.GR_TEXT_H_ALIGN_CENTER, 3: C.GR_TEXT_H_ALIGN_RIGHT, 4: C.GR_TEXT_H_ALIGN_INDETERMINATE}
VERTICAL_TO_KICAD = {0: C.GR_TEXT_V_ALIGN_CENTER, 1: C.GR_TEXT_V_ALIGN_TOP, 2: C.GR_TEXT_V_ALIGN_CENTER, 3: C.GR_TEXT_V_ALIGN_BOTTOM, 4: C.GR_TEXT_V_ALIGN_INDETERMINATE}
HORIZONTAL_FROM_KICAD = {value: key for key, value in HORIZONTAL_TO_KICAD.items() if key != 0}
VERTICAL_FROM_KICAD = {value: key for key, value in VERTICAL_TO_KICAD.items() if key != 0}


class TEXT_ATTRIBUTES:
    def __init__(self, aFont=None):
        if aFont is not None:
            raise TypeError("in method 'new_TEXT_ATTRIBUTES', argument 1 of type 'KIFONT::FONT *'")
        self._proto = base.TextAttributes()
        self._proto.line_spacing = 1.0
        self._extra = {"color": None, "hover": False, "stored": 0}

    @classmethod
    def _wrap(cls, message, extra=None):
        attributes = cls()
        attributes._proto.CopyFrom(message)
        if extra is not None:
            attributes._extra = dict(extra)
        return attributes

    @property
    def m_Color(self):
        from ._color import COLOR4D

        color = self._extra["color"]
        return COLOR4D(color.r, color.g, color.b, color.a) if color is not None else COLOR4D()

    @m_Color.setter
    def m_Color(self, value):
        self._extra["color"] = value

    @property
    def m_Font(self):
        return None

    @property
    def m_Hover(self):
        return self._extra["hover"]

    @m_Hover.setter
    def m_Hover(self, value):
        self._extra["hover"] = bool(value)

    @property
    def m_LineSpacing(self):
        return self._proto.line_spacing

    @m_LineSpacing.setter
    def m_LineSpacing(self, value):
        self._proto.line_spacing = float(value)

    @property
    def m_StoredStrokeWidth(self):
        return self._extra["stored"]

    @m_StoredStrokeWidth.setter
    def m_StoredStrokeWidth(self, value):
        self._extra["stored"] = int(value)

    def Compare(self, aRhs):
        if not isinstance(aRhs, TEXT_ATTRIBUTES):
            raise TypeError("in method 'TEXT_ATTRIBUTES_Compare', argument 2 of type 'TEXT_ATTRIBUTES const &'")
        for left, right in (
            (self._proto.font_name, aRhs._proto.font_name),
            (self._proto.size.x_nm, aRhs._proto.size.x_nm),
            (self._proto.size.y_nm, aRhs._proto.size.y_nm),
            (self._proto.stroke_width.value_nm, aRhs._proto.stroke_width.value_nm),
        ):
            if left != right:
                return (-1 if left < right else 1) if isinstance(left, str) else left - right
        for left, right in ((self._proto.angle.value_degrees, aRhs._proto.angle.value_degrees), (self._proto.line_spacing, aRhs._proto.line_spacing)):
            if left != right:
                return -1 if left < right else 1
        for left, right in (
            (self.m_Halign, aRhs.m_Halign),
            (self.m_Valign, aRhs.m_Valign),
            (int(self.m_Italic), int(aRhs.m_Italic)),
            (int(self.m_Bold), int(aRhs.m_Bold)),
            (int(self.m_Underlined), int(aRhs.m_Underlined)),
        ):
            if left != right:
                return left - right
        result = self.m_Color.Compare(aRhs.m_Color)
        if result:
            return result
        for left, right in ((int(self.m_Mirrored), int(aRhs.m_Mirrored)), (int(self.m_Multiline), int(aRhs.m_Multiline)), (int(self.m_KeepUpright), int(aRhs.m_KeepUpright))):
            if left != right:
                return left - right
        return 0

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


class EDA_TEXT(EDA_TEXT_SET):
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
        return SHAPE_COMPOUND._from(shapes)

    def SetText(self, text):
        self._proto.text.text = text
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
        return TEXT_ATTRIBUTES._wrap(self._proto.text.attributes)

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

    def GetAutoThickness(self):
        return self.GetTextThickness() == 0

    def GetEffectiveTextPenWidth(self, aDefaultPenWidth=0):
        pen_width = self.GetTextThickness()
        if pen_width <= 1:
            pen_width = aDefaultPenWidth
            if self.IsBold():
                pen_width = KiROUND(self.GetTextWidth() / 5.0)
            elif pen_width <= 1:
                pen_width = KiROUND(self.GetTextWidth() / 8.0)
        size = self.GetTextSize()
        return min(pen_width, KiROUND(float(min(abs(size.x), abs(size.y))) * 0.25))

    def GetTextThicknessProperty(self):
        return self.GetEffectiveTextPenWidth() if self.GetAutoThickness() else self.GetTextThickness()

    def GetFontName(self):
        return self._proto.text.attributes.font_name

    def GetFontProp(self):
        return self._proto.text.attributes.font_name or "KiCad Font"

    def IsDefaultFormatting(self):
        return (
            not self.IsMirrored()
            and self.GetHorizJustify() == C.GR_TEXT_H_ALIGN_CENTER
            and self.GetVertJustify() == C.GR_TEXT_V_ALIGN_CENTER
            and self.GetAutoThickness()
            and not self.IsItalic()
            and not self.IsBold()
            and not self.IsMultilineAllowed()
            and not self.GetFontName()
        )

    def GetTextStyleName(self):
        return ("Normal", "Italic", "Bold", "Bold+Italic")[(1 if self.IsItalic() else 0) + (2 if self.IsBold() else 0)]

    def HasHyperlink(self):
        return bool(self._proto.text.hyperlink)

    def GetHyperlink(self):
        return self._proto.text.hyperlink

    def GetDrawPos(self):
        return self.GetTextPos()

    @staticmethod
    def MapHorizJustify(aHorizJustify):
        return max(C.GR_TEXT_H_ALIGN_LEFT, min(C.GR_TEXT_H_ALIGN_RIGHT, aHorizJustify))

    @staticmethod
    def MapVertJustify(aVertJustify):
        return max(C.GR_TEXT_V_ALIGN_TOP, min(C.GR_TEXT_V_ALIGN_BOTTOM, aVertJustify))

    @staticmethod
    def IsGotoPageHref(aHref, aDestination=None):
        return aHref.startswith("#")

    @staticmethod
    def GotoPageHref(aDestination):
        return "#" + aDestination

    def Levenshtein(self, other):
        first, second = self.GetText(), other.GetText()
        m, n = len(first), len(second)
        if n == 0 or m == 0:
            return 0.0
        distance = [[0] * (n + 1) for _ in range(m + 1)]
        for i in range(m + 1):
            distance[i][0] = i
        for j in range(n + 1):
            distance[0][j] = j
        for i in range(1, m + 1):
            for j in range(1, n + 1):
                if first[i - 1] == second[j - 1]:
                    distance[i][j] = distance[i - 1][j - 1]
                else:
                    distance[i][j] = min(distance[i - 1][j], distance[i][j - 1], distance[i - 1][j - 1]) + 1
        return 1.0 - float(distance[m][n]) / max(m, n)


class PCB_TEXT(TEXT_VIEW, EDA_TEXT, BOARD_ITEM):
    _class_name = "PCB_TEXT"
    _type = C.PCB_TEXT_T

    def GetCenter(self):
        return self.GetBoundingBox().GetCenter()

    def HitTest(self, aPosition, *rest):
        if isinstance(aPosition, VECTOR2I) and not rest:
            raise TypeError("Wrong number or type of arguments for overloaded function 'PCB_TEXT_HitTest'.")
        return BOARD_ITEM.HitTest(self, aPosition, *rest)

    def GetFont(self):
        return None

    def GetTextTypeDescription(self):
        return "Text"

    def __init__(self, message=None, board=None):
        if message is not None and not hasattr(message, "DESCRIPTOR"):
            board, message = message, None
        super().__init__(message, board)

    @classmethod
    def _new_message(cls):
        message = proto.BoardText()
        message.layer = layer_to_proto(C.F_Cu)
        attributes = message.text.attributes
        attributes.size.x_nm = attributes.size.y_nm = 1270000
        attributes.line_spacing = 1.0
        attributes.visible = True
        return message

    def GetPosition(self):
        return vector(self._proto.text.position)

    def SetPosition(self, position):
        set_vector(self._proto.text.position, position)
        self._touch()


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
        message = proto.BoardTextBox()
        message.layer = layer_to_proto(C.F_Cu)
        return message

    def GetText(self):
        return self._proto.textbox.text

    GetShownText = GetText

    def GetStart(self):
        return vector(self._proto.textbox.top_left)

    def GetEnd(self):
        return vector(self._proto.textbox.bottom_right)

    def GetPosition(self):
        return self.GetStart()


class PCB_GROUP(GROUP_VIEW, BOARD_ITEM):
    def GetLayer(self):
        return C.F_Cu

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


DIMENSION_POINTS = {
    "aligned": ("start", "end"),
    "orthogonal": ("start", "end"),
    "leader": ("start", "end"),
    "radial": ("center", "radius_point"),
    "center": ("center", "end"),
}


class PCB_DIMENSION_BASE(PCB_TEXT):
    _class_name = "PCB_DIMENSION_BASE"
    _type = C.PCB_DIM_ALIGNED_T

    def __init__(self, message=None, board=None):
        super().__init__(message, board)
        self._shown = self._full_text()

    @classmethod
    def _new_message(cls):
        message = proto.Dimension()
        message.layer = layer_to_proto(C.Dwgs_User)
        return message

    def Update(self):
        self._shown = self._full_text()

    def SetText(self, text):
        self._shown = str(text)
        self._proto.text.text = self._shown
        self._touch()

    def _style(self):
        kind = self._proto.WhichOneof("dimension_style")
        return None if kind is None else getattr(self._proto, kind)

    def _point(self, index):
        style = self._style()
        if style is None:
            return VECTOR2I(0, 0)
        point = getattr(style, DIMENSION_POINTS[self._proto.WhichOneof("dimension_style")][index])
        return VECTOR2I(point.x_nm, point.y_nm)

    def _set_point(self, index, value):
        style = self._style()
        if style is not None:
            point = getattr(style, DIMENSION_POINTS[self._proto.WhichOneof("dimension_style")][index])
            point.x_nm = int(value.x)
            point.y_nm = int(value.y)
            self._touch()

    def GetStart(self):
        return self._point(0)

    def GetEnd(self):
        return self._point(1)

    def SetStart(self, value):
        self._set_point(0, value)

    def SetEnd(self, value):
        self._set_point(1, value)

    def GetPosition(self):
        return self.GetStart()

    def GetTextPos(self):
        return VECTOR2I(self._proto.text.position.x_nm, self._proto.text.position.y_nm)

    def SetTextPos(self, position):
        self._proto.text.position.x_nm = int(position.x)
        self._proto.text.position.y_nm = int(position.y)
        self._touch()

    def GetUnits(self):
        mode = self.GetUnitsMode()
        if mode == C.DIM_UNITS_MODE_AUTOMATIC:
            units = self._board.GetUserUnits() if self._board is not None else C.EDA_UNITS_MM
            return units if units in (C.EDA_UNITS_INCH, C.EDA_UNITS_MILS, C.EDA_UNITS_MM) else C.EDA_UNITS_MM
        return {C.DIM_UNITS_MODE_INCH: C.EDA_UNITS_INCH, C.DIM_UNITS_MODE_MILS: C.EDA_UNITS_MILS}.get(mode, C.EDA_UNITS_MM)

    def GetValueText(self):
        units = self.GetUnits()
        precision = self.GetPrecision()
        if precision >= 6:
            if units == C.EDA_UNITS_MILS:
                precision = max(0, precision - 7)
            elif units == C.EDA_UNITS_MM:
                precision -= 5
            else:
                precision -= 4
        scale = {C.EDA_UNITS_MM: 1e6, C.EDA_UNITS_MILS: 25400.0}.get(units, 25400000.0)
        text = f"{self.GetMeasuredValue() / scale:.{precision}f}"
        if self.GetSuppressZeroes():
            while text.endswith("0"):
                text = text[:-1]
                if text.endswith("."):
                    text = text[:-1]
                    break
        return text

    def GetText(self):
        return self._shown

    def _full_text(self):
        text = self.GetOverrideText() if self.GetOverrideTextEnabled() else self.GetValueText()
        suffix = {C.EDA_UNITS_MM: " mm", C.EDA_UNITS_MILS: " mils", C.EDA_UNITS_INCH: " in"}[self.GetUnits()]
        format_ = self.GetUnitsFormat()
        if format_ == C.DIM_UNITS_FORMAT_BARE_SUFFIX:
            text += suffix
        elif format_ == C.DIM_UNITS_FORMAT_PAREN_SUFFIX:
            text += " (" + suffix.lstrip(" ") + ")"
        return self.GetPrefix() + text + self.GetSuffix()

    def GetPrefix(self):
        return self._proto.prefix

    def SetPrefix(self, value):
        self._proto.prefix = str(value)
        self._touch()

    def GetSuffix(self):
        return self._proto.suffix

    def SetSuffix(self, value):
        self._proto.suffix = str(value)
        self._touch()

    def GetOverrideText(self):
        return self._proto.override_text

    def SetOverrideText(self, value):
        self._proto.override_text = str(value)
        self._touch()

    def GetOverrideTextEnabled(self):
        return self._proto.override_text_enabled

    def SetOverrideTextEnabled(self, value):
        self._proto.override_text_enabled = bool(value)
        self._touch()

    def GetPrecision(self):
        return self._proto.precision - 1 if self._proto.precision else C.DIM_PRECISION_V_VV

    def SetPrecision(self, value):
        self._proto.precision = int(value) + 1
        self._touch()

    def GetUnitsMode(self):
        return self._proto.unit - 1 if self._proto.unit else C.DIM_UNITS_MODE_AUTOMATIC

    def SetUnitsMode(self, value):
        self._proto.unit = int(value) + 1
        self._touch()

    def GetUnitsFormat(self):
        return max(self._proto.unit_format - 1, 0)

    def SetUnitsFormat(self, value):
        self._proto.unit_format = int(value) + 1
        self._touch()

    def GetSuppressZeroes(self):
        return self._proto.suppress_trailing_zeroes

    def SetSuppressZeroes(self, value):
        self._proto.suppress_trailing_zeroes = bool(value)
        self._touch()

    def GetArrowLength(self):
        return self._proto.arrow_length.value_nm

    def SetArrowLength(self, value):
        self._proto.arrow_length.value_nm = int(value)
        self._touch()

    def GetLineThickness(self):
        return self._proto.line_thickness.value_nm

    def SetLineThickness(self, value):
        self._proto.line_thickness.value_nm = int(value)
        self._touch()

    def GetExtensionOffset(self):
        return self._proto.extension_offset.value_nm

    def SetExtensionOffset(self, value):
        self._proto.extension_offset.value_nm = int(value)
        self._touch()

    def GetKeepTextAligned(self):
        return self._proto.keep_text_aligned

    def SetKeepTextAligned(self, value):
        self._proto.keep_text_aligned = bool(value)
        self._touch()

    def GetTextPositionMode(self):
        return max(self._proto.text_position - 1, 0)

    def SetTextPositionMode(self, value):
        self._proto.text_position = int(value) + 1
        self._touch()

    def GetArrowDirection(self):
        return max(self._proto.arrow_direction - 1, 0)

    def SetArrowDirection(self, value):
        self._proto.arrow_direction = int(value) + 1
        self._touch()

    def ChangeOverrideText(self, value):
        self.SetOverrideText(value)

    def ChangePrefix(self, value):
        self.SetPrefix(value)

    def ChangeSuffix(self, value):
        self.SetSuffix(value)

    def ChangePrecision(self, value):
        self.SetPrecision(value)

    def ChangeUnitsMode(self, value):
        self.SetUnitsMode(value)

    def ChangeUnitsFormat(self, value):
        self.SetUnitsFormat(value)

    def ChangeSuppressZeroes(self, value):
        self.SetSuppressZeroes(value)

    def ChangeArrowLength(self, value):
        self.SetArrowLength(value)

    def ChangeLineThickness(self, value):
        self.SetLineThickness(value)

    def ChangeExtensionOffset(self, value):
        self.SetExtensionOffset(value)

    def ChangeKeepTextAligned(self, value):
        self.SetKeepTextAligned(value)

    def ChangeTextPositionMode(self, value):
        self.SetTextPositionMode(value)

    def ChangeArrowDirection(self, value):
        self.SetArrowDirection(value)

    def GetMeasuredValue(self):
        kind = self._proto.WhichOneof("dimension_style")
        start, end = self.GetStart(), self.GetEnd()
        dx, dy = end.x - start.x, end.y - start.y
        if kind == "orthogonal":
            return abs(dy) if self._proto.orthogonal.alignment == 2 else abs(dx)
        if kind in ("aligned", "radial"):
            return int(math.floor(math.hypot(dx, dy) + 0.5))
        return 0


class PCB_DIM_ALIGNED(PCB_DIMENSION_BASE):
    _class_name = "PCB_DIM_ALIGNED"
    _type = C.PCB_DIM_ALIGNED_T

    def GetHeight(self):
        return self._style().height.value_nm

    def SetHeight(self, value):
        self._style().height.value_nm = int(value)
        self._touch()

    def GetExtensionHeight(self):
        return self._style().extension_height.value_nm

    def SetExtensionHeight(self, value):
        self._style().extension_height.value_nm = int(value)
        self._touch()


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

    def GetClass(self):
        return "BARCODE"

    PyGetClass = GetClass


class PCB_REFERENCE_IMAGE(IMAGE_VIEW, BOARD_ITEM):
    _class_name = "PCB_REFERENCE_IMAGE"

    def GetLayer(self):
        return C.F_Cu
    _type = C.PCB_REFERENCE_IMAGE_T
