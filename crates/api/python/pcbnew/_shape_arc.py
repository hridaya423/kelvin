from . import _constants as C
from ._arc import arc_angle_degrees, arc_radius, calc_arc_center
from ._geometry import BOX2I, VECTOR2I
from ._shape_base import SHAPE, as_shape_view, check_int, check_vector


class SHAPE_ARC(SHAPE):
    _kind = C.SH_ARC
    _collide_forms = ("seg",)

    def __init__(self, *arguments):
        owner = "new_SHAPE_ARC"
        self._start = VECTOR2I(0, 0)
        self._mid = VECTOR2I(0, 0)
        self._end = VECTOR2I(0, 0)
        self._width = 0
        if not arguments:
            return
        if len(arguments) == 1 and isinstance(arguments[0], SHAPE_ARC):
            other = arguments[0]
            self._start, self._mid, self._end, self._width = VECTOR2I(other._start.x, other._start.y), VECTOR2I(other._mid.x, other._mid.y), VECTOR2I(other._end.x, other._end.y), other._width
        elif len(arguments) == 4:
            self._start = check_vector(arguments[0], owner, 1)
            self._mid = check_vector(arguments[1], owner, 2)
            self._end = check_vector(arguments[2], owner, 3)
            self._width = check_int(arguments[3], owner, 4)
        else:
            raise TypeError(f"Wrong number or type of arguments for overloaded function '{owner}'.")

    def Clone(self):
        return as_shape_view(SHAPE_ARC(self))

    def GetP0(self):
        return VECTOR2I(self._start.x, self._start.y)

    def GetP1(self):
        return VECTOR2I(self._end.x, self._end.y)

    def GetArcMid(self):
        return VECTOR2I(self._mid.x, self._mid.y)

    def GetCenter(self):
        return calc_arc_center(self._start, self._mid, self._end)

    def GetRadius(self):
        return arc_radius(self._start, self._mid, self._end)

    def GetWidth(self):
        return self._width

    def SetWidth(self, aWidth):
        self._width = check_int(aWidth, "SHAPE_ARC_SetWidth", 2)

    def GetCentralAngle(self):
        from ._geometry import EDA_ANGLE

        return EDA_ANGLE(arc_angle_degrees(self._start, self._mid, self._end), C.DEGREES_T)

    def BBox(self, aClearance=0):
        clearance = check_int(aClearance, "SHAPE_ARC_BBox", 2)
        from ._arc import arc_polyline_points

        points = list(arc_polyline_points(self._start, self._mid, self._end))
        xs, ys = [point[0] if isinstance(point, tuple) else point.x for point in points], [point[1] if isinstance(point, tuple) else point.y for point in points]
        extent = clearance + (self._width + 1) // 2
        return BOX2I(VECTOR2I(min(xs) - extent, min(ys) - extent), VECTOR2I(max(xs) - min(xs) + 2 * extent, max(ys) - min(ys) + 2 * extent))
