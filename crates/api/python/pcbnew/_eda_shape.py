import math

from ._geometry import ANGLE_0, ANGLE_90, ANGLE_180, ANGLE_270, VECTOR2L, KiROUND
from ._items import *
from ._seg import SEG


class EDA_SHAPE:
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
        return self._get_center()

    def GetRadius(self):
        which = self._proto.shape.WhichOneof("geometry")
        if which == "arc":
            center, start = self.GetCenter(), self.GetStart()
            return max(1, euclidean_norm(start.x - center.x, start.y - center.y, True))
        if which == "circle":
            center, point = self.GetStart(), self.GetEnd()
            return max(1, euclidean_norm(point.x - center.x, point.y - center.y, True))
        return 1

    def _outline_points(self):
        which = self._proto.shape.WhichOneof("geometry")
        if which == "rectangle":
            return self.GetRectCorners()
        if which == "polygon":
            return [point for outline, holes in self.GetPolyShape()._outlines for chain in [outline, *holes] for point in chain._points]
        bezier = self._proto.shape.bezier
        return [self.GetStart(), vector(bezier.control1), vector(bezier.control2), self.GetEnd()]

    def _get_center(self):
        which = self._proto.shape.WhichOneof("geometry")
        start, end = self.GetStart(), self.GetEnd()
        if which == "segment":
            return VECTOR2I(KiROUND((start.x + end.x) / 2), KiROUND((start.y + end.y) / 2))
        if which in ("rectangle", "polygon", "bezier"):
            points = self._outline_points()
            if not points:
                return VECTOR2I(0, 0)
            inflate = max(0, self.GetWidth()) // 2
            low_x, high_x = min(p.x for p in points) - inflate, max(p.x for p in points) + inflate
            low_y, high_y = min(p.y for p in points) - inflate, max(p.y for p in points) + inflate
            return VECTOR2I(low_x + (high_x - low_x) // 2, low_y + (high_y - low_y) // 2)
        return self.GetStart()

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
        return (start, VECTOR2I(end.x, start.y), end, VECTOR2I(start.x, end.y))

    def GetBezierPoints(self):
        return ()

    def GetPolyShape(self):
        from ._shape import SHAPE_POLY_SET

        return SHAPE_POLY_SET._from_message(self._proto.shape.polygon.polygons)

    def IsClosed(self):
        which = self._proto.shape.WhichOneof("geometry")
        if which in ("circle", "rectangle"):
            return True
        if which == "polygon":
            polygons = self.GetPolyShape()
            return bool(polygons.OutlineCount()) and polygons.Outline(0).IsClosed()
        return False

    def GetFillMode(self):
        return C.FILL_T_FILLED_SHAPE if self.IsSolidFill() else C.FILL_T_NO_FILL

    def GetFillModeProp(self):
        return 1 if self.IsSolidFill() else 0

    def IsAnyFill(self):
        return self.GetFillMode() != C.FILL_T_NO_FILL

    def IsHatchedFill(self):
        return self.GetFillMode() in (C.FILL_T_HATCH, C.FILL_T_REVERSE_HATCH, C.FILL_T_CROSS_HATCH)

    def IsFilledForHitTesting(self):
        return self.IsSolidFill()

    def GetLineColor(self):
        from ._color import COLOR4D

        stroke = self._proto.shape.attributes.stroke
        if not stroke.HasField("color"):
            return COLOR4D.UNSPECIFIED
        return COLOR4D(stroke.color.r, stroke.color.g, stroke.color.b, stroke.color.a)

    def GetFillColor(self):
        from ._color import COLOR4D

        fill = self._proto.shape.attributes.fill
        if not fill.HasField("color"):
            return COLOR4D.UNSPECIFIED
        return COLOR4D(fill.color.r, fill.color.g, fill.color.b, fill.color.a)

    def GetCornerRadius(self):
        return self._proto.shape.rectangle.corner_radius.value_nm

    def GetEffectiveWidth(self):
        return self.GetWidth()

    def GetHatchLineWidth(self):
        return self.GetEffectiveWidth()

    def GetHatchLineSpacing(self):
        return self.GetHatchLineWidth() * 10

    def IsProxyItem(self):
        return False

    def EndsSwapped(self):
        return False

    def GetTopLeft(self):
        return self.GetStart()

    def GetBotRight(self):
        return self.GetEnd()

    def GetRectangleWidth(self):
        return self.GetEndX() - self.GetStartX() if self.GetShape() == C.SHAPE_T_RECT else 0

    def GetRectangleHeight(self):
        return self.GetEndY() - self.GetStartY() if self.GetShape() == C.SHAPE_T_RECT else 0

    def GetSegmentAngle(self):
        start, end = self.GetStart(), self.GetEnd()
        return EDA_ANGLE(math.atan2(float(start.y - end.y), float(end.x - start.x)), C.RADIANS_T)

    def IsClockwiseArc(self):
        if self.GetShape() != C.SHAPE_T_ARC:
            return False
        start, end, mid = self.GetStart(), self.GetEnd(), self.GetArcMid()
        orient = float(mid.x - start.x) * float(end.y - start.y) - float(mid.y - start.y) * float(end.x - start.x)
        return orient < 0

    def GetPolyPoints(self):
        polygons = self.GetPolyShape()
        points = []
        for index in range(polygons.OutlineCount()):
            outline = polygons.Outline(index)
            points.extend(outline.CPoint(point) for point in range(outline.PointCount()))
        return tuple(points)

    def IsPolyShapeValid(self):
        polygons = self.GetPolyShape()
        return polygons.OutlineCount() > 0 and polygons.Outline(0).PointCount() > 2

    def GetPointCount(self):
        polygons = self.GetPolyShape()
        return polygons.Outline(0).PointCount() if polygons.OutlineCount() else 0

    def GetLength(self):
        which = self.GetShape()
        if which == C.SHAPE_T_SEGMENT:
            end = self.GetEnd()
            return self.GetStart().Distance(VECTOR2L(end.x, end.y))
        if which == C.SHAPE_T_POLY:
            outline = self.GetPolyShape().Outline(0)
            count = outline.PointCount()
            segments = max(0, count - 1 + (1 if outline.IsClosed() else 0))
            return float(sum(SEG(outline.CPoint(index), outline.CPoint((index + 1) % count)).Length() for index in range(segments)))
        if which == C.SHAPE_T_ARC:
            return self.GetRadius() * self.GetArcAngle().AsRadians()
        return 0.0

    def GetCornersInSequence(self, angle):
        angle = EDA_ANGLE(angle).Normalize()
        box = self.GetBoundingBox()
        box.Normalize()
        left, right, top, bottom = box.GetLeft(), box.GetRight(), box.GetTop(), box.GetBottom()
        if angle == ANGLE_0:
            order = ((left, top), (right, top), (right, bottom), (left, bottom))
        elif angle == ANGLE_90:
            order = ((left, bottom), (left, top), (right, top), (right, bottom))
        elif angle == ANGLE_180:
            order = ((right, bottom), (left, bottom), (left, top), (right, top))
        elif angle == ANGLE_270:
            order = ((right, top), (right, bottom), (left, bottom), (left, top))
        else:
            raise NotImplementedError("GetCornersInSequence with an angle that is not a multiple of 90 degrees")
        return tuple(VECTOR2I(x, y) for x, y in order)

    _SHAPE_NAMES = {
        C.SHAPE_T_SEGMENT: ("S_SEGMENT", "Line"),
        C.SHAPE_T_RECT: ("S_RECT", "Rect"),
        C.SHAPE_T_ARC: ("S_ARC", "Arc"),
        C.SHAPE_T_CIRCLE: ("S_CIRCLE", "Circle"),
        C.SHAPE_T_POLY: ("S_POLYGON", "Polygon"),
        C.SHAPE_T_BEZIER: ("S_CURVE", "Bezier Curve"),
        C.SHAPE_T_UNDEFINED: ("UNDEFINED", "??"),
    }

    def SHAPE_T_asString(self):
        return self._SHAPE_NAMES.get(self.GetShape(), ("", "??"))[0]

    def ShowShape(self):
        return self._SHAPE_NAMES.get(self.GetShape(), ("", "??"))[1]
