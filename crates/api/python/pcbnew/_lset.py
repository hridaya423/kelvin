from . import _constants as C
from ._layers import canonical_layer_name, copper_layers_in_order, is_copper_layer, layer_id_from_canonical_name


LAYER_SET_BITS = 128


class LSEQ(list):
    def size(self):
        return len(self)

    def push_back(self, layer):
        self.append(layer)


class LSET:
    def __init__(self, source=None):
        if source is None:
            self._layers = set()
        elif isinstance(source, LSET):
            self._layers = set(source._layers)
        elif isinstance(source, LSEQ):
            self._layers = set(source)
        else:
            raise TypeError("in method 'new_LSET', argument 1 of type 'LSEQ const &'")

    @classmethod
    def _from(cls, layers):
        result = cls()
        if isinstance(layers, int):
            layers = [layers]
        result._layers = set(layers)
        return result

    @staticmethod
    def AllCuMask(count=None):
        count = 32 if count is None else count
        return LSET._from(copper_layers_in_order(count))

    @staticmethod
    def ExternalCuMask():
        return LSET._from([C.F_Cu, C.B_Cu])

    @staticmethod
    def InternalCuMask():
        return LSET._from(layer for layer in range(C.In1_Cu, C.In30_Cu + 1, 2))

    @staticmethod
    def AllLayersMask():
        return LSET._from(range(0, LAYER_SET_BITS))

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
        nibbles = []
        for nibble in range(LAYER_SET_BITS // 4):
            index = 0
            for bit in range(4):
                if nibble * 4 + bit in self._layers:
                    index |= 1 << bit
            if nibble and not nibble % 8:
                nibbles.append("_")
            nibbles.append("0123456789abcdef"[index])
        return "".join(reversed(nibbles))

    def count(self):
        return len(self._layers)

    def __eq__(self, other):
        return isinstance(other, LSET) and self._layers == other._layers

    def __and__(self, other):
        return LSET._from(self._layers & other._layers)

    def __or__(self, other):
        return LSET._from(self._layers | other._layers)
