from ._maps import netclasses_map

DEFAULT = "Default"

BOARD_VALUES = {
    "Clearance": "clearance",
    "TrackWidth": "track_width",
    "DiffPairWidth": "diff_pair_track_width",
    "DiffPairGap": "diff_pair_gap",
    "DiffPairViaGap": "diff_pair_via_gap",
}
SCHEMATIC_VALUES = {"WireWidth": "wire_width", "BusWidth": "bus_width"}


def _distance(message, name):
    return getattr(message, name).value_nm if message.HasField(name) else None


class NETCLASS:
    def __init__(self, message=None, board=None):
        from kipy.proto.common.types import project_settings_pb2

        self._proto = message if message is not None else project_settings_pb2.NetClass(name=DEFAULT)
        self._board = board

    def _value(self, name):
        proto = self._proto
        if name in BOARD_VALUES:
            return _distance(proto.board, BOARD_VALUES[name]) if proto.HasField("board") else None
        if name in SCHEMATIC_VALUES:
            return _distance(proto.schematic, SCHEMATIC_VALUES[name]) if proto.HasField("schematic") else None
        if name == "ViaDiameter":
            stack = proto.board.via_stack if proto.HasField("board") and proto.board.HasField("via_stack") else None
            if stack is not None and stack.copper_layers and stack.copper_layers[0].HasField("size"):
                return stack.copper_layers[0].size.x_nm
            return None
        if name == "ViaDrill":
            stack = proto.board.via_stack if proto.HasField("board") and proto.board.HasField("via_stack") else None
            if stack is not None and stack.HasField("drill") and stack.drill.HasField("diameter"):
                return stack.drill.diameter.x_nm
            return None
        return None

    def IsDefault(self):
        return self._proto.name == DEFAULT

    def GetConstituentNetclasses(self):
        names = list(self._proto.constituents) or [self._proto.name]
        classes = self._board._net_class_objects() if self._board is not None else {}
        return [classes.get(name) or NETCLASS(_named(name), self._board) for name in names]

    def GetName(self):
        constituents = list(self._proto.constituents)
        return ",".join(constituents) if len(constituents) >= 2 else self._proto.name

    def GetPriority(self):
        return self._proto.priority if self._proto.HasField("priority") else -1

    def GetTuningProfile(self):
        return self._proto.board.tuning_profile if self._proto.HasField("board") and self._proto.board.HasField("tuning_profile") else ""

    def HasTuningProfile(self):
        return bool(self.GetTuningProfile())


def _named(name):
    from kipy.proto.common.types import project_settings_pb2

    return project_settings_pb2.NetClass(name=name)


def _accessors(name):
    def has(self):
        return self._value(name) is not None

    def get(self):
        value = self._value(name)
        return -1 if value is None else value

    def get_optional(self):
        return self._value(name)

    return has, get, get_optional


for _name in (*BOARD_VALUES, *SCHEMATIC_VALUES, "ViaDiameter", "ViaDrill"):
    _has, _get, _optional = _accessors(_name)
    setattr(NETCLASS, "Has" + _name, _has)
    setattr(NETCLASS, "Get" + _name, _get)
    setattr(NETCLASS, "Get" + _name + "Opt", _optional)


class NET_SETTINGS:
    def __init__(self, board):
        self._board = board

    def _classes(self):
        return self._board._net_class_objects()

    def GetDefaultNetclass(self):
        return self._classes().get(DEFAULT) or NETCLASS(_named(DEFAULT), self._board)

    def GetNetclasses(self):
        return netclasses_map._from_pairs(sorted(((name, net_class) for name, net_class in self._classes().items() if name != DEFAULT), key=lambda pair: pair[0]))

    def HasNetclass(self, name):
        return name in self._classes() and name != DEFAULT

    def GetNetClassByName(self, name):
        net_classes = self.GetNetclasses()
        return net_classes[name] if name in net_classes else self.GetDefaultNetclass()

    def GetEffectiveNetClass(self, net_name):
        return self._board._effective_net_class(net_name)
