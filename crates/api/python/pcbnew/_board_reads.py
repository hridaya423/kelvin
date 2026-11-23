from . import _constants as C
from ._geometry import VECTOR2I

DEFAULT_VARIANT_NAME = "< Default >"


def int32(value):
    return (value + 0x80000000) % 0x100000000 - 0x80000000


class BOARD_READS:
    def LayerDepth(self, start_layer, end_layer):
        start, end = int(start_layer), int(end_layer)
        if start > end:
            start, end = end, start
        if end == C.B_Cu:
            end = C.F_Cu + self.GetCopperLayerCount() - 1
        return end - start

    def GetFootprint(self, position, active_layer, visible_only=True, ignore_locked=False):
        position = VECTOR2I(position)
        active_back = self.IsBackLayer(active_layer)
        best, best_distance = None, 0x7FFFFFFF
        alternate, alternate_distance = None, 0x7FFFFFFF
        for candidate in self.GetFootprints():
            box = candidate.GetBoundingBox(False)
            if not box.Contains(position) or (ignore_locked and candidate.IsLocked()):
                continue
            layer = candidate.GetLayer()
            if visible_only and not self.IsFootprintLayerVisible(layer):
                continue
            centre_x = box.GetX() + box.GetWidth() // 2
            centre_y = box.GetY() + box.GetHeight() // 2
            dx, dy = int32(position.x - centre_x), int32(position.y - centre_y)
            distance = int32(int32(dx * dx) + int32(dy * dy))
            if active_back == self.IsBackLayer(layer):
                if distance <= best_distance:
                    best, best_distance = candidate, distance
            elif visible_only and distance <= alternate_distance:
                alternate, alternate_distance = candidate, distance
        return best or alternate

    def GetVariantNamesForUI(self):
        return [DEFAULT_VARIANT_NAME]

    def HasVariant(self, name):
        return False

    def GetVariantDescription(self, name):
        return ""

    def GetProperties(self):
        return {}
