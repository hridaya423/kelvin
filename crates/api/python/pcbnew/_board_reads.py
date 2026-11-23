import re

from . import _constants as C
from ._geometry import VECTOR2I

DEFAULT_VARIANT_NAME = "< Default >"
DP_SUFFIXES = {"+": ("-", 1), "-": ("+", -1), "N": ("P", -1), "P": ("N", 1)}
PROPERTY_LINE = re.compile(r'^\t\(property "((?:[^"\\]|\\.)*)" "((?:[^"\\]|\\.)*)"\)\s*$', re.MULTILINE)


def unquote(text):
    return re.sub(r"\\(.)", lambda found: "\n" if found.group(1) == "n" else found.group(1), text)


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

    @staticmethod
    def _dp_suffix(net_name):
        for index in range(len(net_name) - 1, -1, -1):
            character = net_name[index]
            if character.isascii() and character.isdigit() or character == "_":
                continue
            found = DP_SUFFIXES.get(character)
            if found is None:
                return 0, ""
            complement, sign = found
            return sign, net_name[:index] + complement + net_name[index + 1 :]
        return 0, ""

    def MatchDpSuffix(self, net_name, complement_net=""):
        return self._dp_suffix(net_name)[0]

    def DpCoupledNet(self, net):
        if net is None:
            return None
        sign, complement = self._dp_suffix(net.GetNetname())
        return self.FindNet(complement) if sign else None

    def GetVariantNamesForUI(self):
        return [DEFAULT_VARIANT_NAME]

    def HasVariant(self, name):
        return False

    def GetVariantDescription(self, name):
        return ""

    def GetProperties(self):
        try:
            with open(self._session.filename, encoding="utf-8") as handle:
                text = handle.read()
        except (OSError, AttributeError):
            return {}
        found = {}
        for key, value in PROPERTY_LINE.findall(text):
            found[unquote(key)] = unquote(value)
        return dict(sorted(found.items()))


MANDATORY_LAYERS = {C.B_Cu, C.F_Cu, C.B_CrtYd, C.F_CrtYd, C.Edge_Cuts, C.Margin}


def user_layers(count):
    return {C.User_1 + 2 * index for index in range(count)}


class BOARD_LAYER_WRITES:
    def _set_enabled(self, layers, copper_layer_count):
        from kipy.proto.board import board_commands_pb2 as board_commands

        from ._layers import layer_to_proto

        command = board_commands.SetBoardEnabledLayers()
        command.board.CopyFrom(self._session.document)
        command.copper_layer_count = copper_layer_count
        command.layers.extend(layer_to_proto(layer) for layer in sorted(layers))
        self._session.client.send(command, board_commands.BoardEnabledLayersResponse)
        self._cache.pop("enabled", None)

    def SetEnabledLayers(self, layer_set):
        mask = {int(layer) for layer in layer_set.Seq()}
        copper = sum(1 for layer in mask if layer == C.F_Cu or layer == C.B_Cu or (C.In1_Cu <= layer <= C.In30_Cu and layer % 2 == 0))
        self._set_enabled(mask | MANDATORY_LAYERS, copper)

    def SetCopperLayerCount(self, count):
        enabled = {int(layer) for layer in self.GetEnabledLayers().Seq()}
        copper = {layer for layer in enabled if layer == C.F_Cu or layer == C.B_Cu or (C.In1_Cu <= layer <= C.In30_Cu and layer % 2 == 0)}
        from ._lset import LSET

        self._set_enabled((enabled - copper) | {int(layer) for layer in LSET.AllCuMask(count).Seq()}, count)

    def SetUserDefinedLayerCount(self, count):
        enabled = {int(layer) for layer in self.GetEnabledLayers().Seq()}
        self._set_enabled((enabled - user_layers(45)) | user_layers(count), self.GetCopperLayerCount())
