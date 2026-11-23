from . import _constants as C
from ._arc import arc_polyline_points
from ._geometry import VECTOR2I
from ._shape_base import SHAPE
from ._shape_simple import SHAPE_CIRCLE, SHAPE_RECT, SHAPE_SEGMENT


class SHAPE_LINE_CHAIN(SHAPE):
    _kind = C.SH_LINE_CHAIN

    def __init__(self, points=(), closed=False):
        self._points = [VECTOR2I(point.x, point.y) for point in points]
        self._closed = closed

    def PointCount(self):
        return len(self._points)

    def CPoint(self, index):
        return self._points[index]

    def IsClosed(self):
        return self._closed

    def Append(self, *arguments):
        if len(arguments) == 1 or isinstance(arguments[0], VECTOR2I):
            point = VECTOR2I(arguments[0].x, arguments[0].y)
            allow_duplication = len(arguments) > 1 and bool(arguments[1])
        else:
            point = VECTOR2I(int(arguments[0]), int(arguments[1]))
            allow_duplication = len(arguments) > 2 and bool(arguments[2])
        if not self._points or allow_duplication or self._points[-1] != point:
            self._points.append(point)

    def SetClosed(self, closed):
        self._closed = bool(closed)

    def Clear(self):
        self._points = []


class SHAPE_POLY_SET(SHAPE):
    _kind = C.SH_POLY_SET

    def __init__(self, outlines=None):
        self._outlines = outlines if outlines is not None else []

    @classmethod
    def _from_message(cls, polygons):
        outlines = []
        for polygon in polygons:
            outline = _chain(polygon.outline)
            holes = [_chain(hole) for hole in polygon.holes]
            outlines.append((outline, holes))
        return cls(outlines)

    def OutlineCount(self):
        return len(self._outlines)

    def Outline(self, index):
        return self._outlines[index][0]

    def HoleCount(self, index):
        return len(self._outlines[index][1])

    def Hole(self, outline, index):
        return self._outlines[outline][1][index]

    def HasHoles(self):
        return any(holes for _, holes in self._outlines)

    def IsEmpty(self):
        return not self._outlines

    def NewOutline(self):
        self._outlines.append((SHAPE_LINE_CHAIN(closed=True), []))
        return len(self._outlines) - 1

    def Append(self, *arguments):
        if not self._outlines:
            self.NewOutline()
        self._outlines[-1][0].Append(*arguments)

    def Clear(self):
        self._outlines = []


class SHAPE_COMPOUND(SHAPE):
    _kind = C.SH_COMPOUND

    def __init__(self, shapes=()):
        self._shapes = list(shapes)

    def GetSubshapes(self):
        return list(self._shapes)

    def Size(self):
        return len(self._shapes)


def _chain(message):
    points = []
    for node in message.nodes:
        which = node.WhichOneof("geometry")
        if which == "point":
            points.append(VECTOR2I(node.point.x_nm, node.point.y_nm))
        elif which == "arc":
            arc = node.arc
            polyline = arc_polyline_points(
                (arc.start.x_nm, arc.start.y_nm), (arc.mid.x_nm, arc.mid.y_nm), (arc.end.x_nm, arc.end.y_nm)
            )
            if points and (points[-1].x, points[-1].y) == polyline[0]:
                polyline = polyline[1:]
            points.extend(VECTOR2I(x, y) for x, y in polyline)
    if message.closed and len(points) > 1 and (points[0].x, points[0].y) == (points[-1].x, points[-1].y):
        points.pop()
    return SHAPE_LINE_CHAIN(points, message.closed)
