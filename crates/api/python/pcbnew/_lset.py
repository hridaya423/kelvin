from . import _constants as C
from ._layers import canonical_layer_name, copper_layers_in_order, is_copper_layer, layer_id_from_canonical_name


class LSEQ(list):
    def size(self):
        return len(self)


class LSET:
    def __init__(self, layers=()):
        if isinstance(layers, LSET):
            layers = layers._layers
        elif isinstance(layers, int):
            layers = [layers]
        self._layers = set(layers)

    @staticmethod
    def AllCuMask(count=None):
        count = 32 if count is None else count
        return LSET(copper_layers_in_order(count))

    @staticmethod
    def ExternalCuMask():
        return LSET([C.F_Cu, C.B_Cu])

    @staticmethod
    def InternalCuMask():
        return LSET(layer for layer in range(C.In1_Cu, C.In30_Cu + 1, 2))

    @staticmethod
    def AllLayersMask():
        return LSET(range(0, 64))

    @staticmethod
    def Name(layer):
        return canonical_layer_name(layer)

    @staticmethod
    def NameToLayer(name):
        return layer_id_from_canonical_name(name)

    def Contains(self, layer):
        return layer in self._layers

    def ContainsAll(self, other):
        return other._layers <= self._layers

    def AddLayer(self, layer):
        self._layers.add(layer)
        return self

    def RemoveLayer(self, layer):
        self._layers.discard(layer)
        return self

    def AddLayerSet(self, other):
        self._layers |= other._layers
        return self

    def RemoveLayerSet(self, other):
        self._layers -= other._layers
        return self

    def Seq(self, *_order):
        return LSEQ(sorted(self._layers))

    UIOrder = Seq

    def CuStack(self):
        return LSEQ(layer for layer in sorted(self._layers) if is_copper_layer(layer))

    def LayerCount(self):
        return len(self._layers)

    def FmtHex(self):
        value = 0
        for layer in self._layers:
            value |= 1 << layer
        digits = f"{value:x}".rjust(32, "0")
        groups = [digits[index : index + 8] for index in range(0, len(digits), 8)]
        return "0x" + "_".join(groups).lstrip("0_") if value else "0x0"

    def count(self):
        return len(self._layers)

    def __eq__(self, other):
        return isinstance(other, LSET) and self._layers == other._layers

    def __and__(self, other):
        return LSET(self._layers & other._layers)

    def __or__(self, other):
        return LSET(self._layers | other._layers)
