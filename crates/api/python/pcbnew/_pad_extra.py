from . import _constants as C
from ._geometry import EDA_ANGLE, VECTOR2I, KiROUND
from ._layer_ids import IsCopperLayer
from ._layers import layer_from_proto, layer_to_proto
from ._padstack import PADSTACK, _angle, _enum, _int, _layer, _real, _vector
from ._stackup import layer_distance
from ._structs import SwigPyObject

ZLO_TO_PROTO = {C.ZLO_NONE: 1, C.ZLO_FORCE_FLASHED: 2, C.ZLO_FORCE_NO_ZONE_CONNECTION: 3}
ZLO_FROM_PROTO = {value: key for key, value in ZLO_TO_PROTO.items()}


def _optional_int(value):
    if value is None:
        return None
    return _int(value)


def _flag(value):
    if not isinstance(value, bool):
        raise TypeError("in method, argument of type 'bool'")
    return value


def _optional_mode(_value):
    raise TypeError("in method, argument of type 'std::optional< PAD_DRILL_POST_MACHINING_MODE > const &'")


def _edit(owner, change):
    stack = PADSTACK._bound(owner)
    model = stack._model(True)
    result = change(model)
    stack._commit(model)
    return result


def _view(owner):
    return PADSTACK._bound(owner)._model()


def _unknown_entries(message, number):
    from ._items import _varint

    data = message.SerializeToString()
    position = 0
    entries = []
    while position < len(data):
        tag, position = _varint(data, position)
        kind = tag & 7
        if kind == 0:
            _, position = _varint(data, position)
        elif kind == 1:
            position += 8
        elif kind == 2:
            size, position = _varint(data, position)
            if tag >> 3 == number:
                entries.append(data[position : position + size])
            position += size
        elif kind == 5:
            position += 4
        else:
            break
    return entries


def _replace_unknown(message, number, payloads):
    from ._items import _varint

    data = message.SerializeToString()
    position = 0
    kept = bytearray()
    while position < len(data):
        start = position
        tag, position = _varint(data, position)
        kind = tag & 7
        if kind == 0:
            _, position = _varint(data, position)
        elif kind == 1:
            position += 8
        elif kind == 2:
            size, position = _varint(data, position)
            position += size
        elif kind == 5:
            position += 4
        else:
            break
        if tag >> 3 != number:
            kept += data[start:position]
    for payload in payloads:
        tag = (number << 3) | 2
        out = bytearray()
        for item in (tag, len(payload)):
            while item > 0x7F:
                out.append((item & 0x7F) | 0x80)
                item >>= 7
            out.append(item)
        kept += out + payload
    message.ParseFromString(bytes(kept))


class ZONE_LAYER_OVERRIDES:
    _overrides_field = 0

    def _overrides(self):
        from ._items import _varint

        result = {}
        for payload in _unknown_entries(self._proto, self._overrides_field):
            position, layer, value = 0, 0, 0
            while position < len(payload):
                tag, position = _varint(payload, position)
                number = tag >> 3
                number_value, position = _varint(payload, position)
                if number == 1:
                    layer = number_value
                elif number == 2:
                    value = number_value
            result[layer_from_proto(layer)] = ZLO_FROM_PROTO.get(value, C.ZLO_NONE)
        return result

    def _store_overrides(self, values):
        payloads = []
        for layer, value in values.items():
            payload = bytearray()
            for number, item in ((1, layer_to_proto(layer)), (2, ZLO_TO_PROTO[value])):
                payload.append(number << 3)
                while item > 0x7F:
                    payload.append((item & 0x7F) | 0x80)
                    item >>= 7
                payload.append(item)
            payloads.append(bytes(payload))
        _replace_unknown(self._proto, self._overrides_field, payloads)
        self._touch()

    def GetZoneLayerOverride(self, layer):
        return self._overrides().get(_layer(layer), C.ZLO_NONE)

    def SetZoneLayerOverride(self, layer, override):
        values = self._overrides()
        values[_layer(layer)] = _enum(override)
        self._store_overrides(values)

    def ClearZoneLayerOverrides(self):
        board = self.GetBoard()
        count = board.GetCopperLayerCount() if board is not None else 0
        layers = [C.F_Cu] + [4 + 2 * index for index in range(max(count - 2, 0))] + [C.B_Cu] if count else [C.F_Cu, C.B_Cu]
        self._store_overrides({layer: C.ZLO_NONE for layer in layers})


class PADSTACK_FORWARD(ZONE_LAYER_OVERRIDES):
    def SetFrontPostMachiningMode(self, mode):
        mode = _enum(mode)
        _edit(self, lambda model: setattr(model.front_post, "mode", mode))

    def SetBackPostMachiningMode(self, mode):
        mode = _enum(mode)
        _edit(self, lambda model: setattr(model.back_post, "mode", mode))

    def SetFrontPostMachiningSize(self, size):
        size = _int(size)
        _edit(self, lambda model: setattr(model.front_post, "size", size))

    def SetBackPostMachiningSize(self, size):
        size = _int(size)
        _edit(self, lambda model: setattr(model.back_post, "size", size))

    def SetFrontPostMachiningDepth(self, depth):
        depth = _int(depth)
        _edit(self, lambda model: setattr(model.front_post, "depth", depth))

    def SetBackPostMachiningDepth(self, depth):
        depth = _int(depth)
        _edit(self, lambda model: setattr(model.back_post, "depth", depth))

    def SetFrontPostMachiningAngle(self, angle):
        angle = _int(angle)
        _edit(self, lambda model: setattr(model.front_post, "angle", angle))

    def SetBackPostMachiningAngle(self, angle):
        angle = _int(angle)
        _edit(self, lambda model: setattr(model.back_post, "angle", angle))

    def SetFrontPostMachining(self, mode):
        _optional_mode(mode)

    def SetBackPostMachining(self, mode):
        _optional_mode(mode)

    def GetFrontPostMachining(self):
        return SwigPyObject("std::optional< PAD_DRILL_POST_MACHINING_MODE > *")

    def GetBackPostMachining(self):
        return SwigPyObject("std::optional< PAD_DRILL_POST_MACHINING_MODE > *")

    def GetPrimaryDrillCapped(self):
        return SwigPyObject("std::optional< bool > *")

    def GetPrimaryDrillFilled(self):
        return SwigPyObject("std::optional< bool > *")

    def SetPrimaryDrillCapped(self, value):
        raise TypeError("in method 'SetPrimaryDrillCapped', argument 2 of type 'std::optional< bool > const &'")

    def SetPrimaryDrillFilled(self, value):
        raise TypeError("in method 'SetPrimaryDrillFilled', argument 2 of type 'std::optional< bool > const &'")

    def SetPrimaryDrillCappedFlag(self, value):
        value = _flag(value)
        _edit(self, lambda model: setattr(model.drill, "is_capped", value))

    def SetPrimaryDrillFilledFlag(self, value):
        value = _flag(value)
        _edit(self, lambda model: setattr(model.drill, "is_filled", value))

    def SetBackdrillMode(self, mode):
        PADSTACK._bound(self).SetBackdrillMode(mode)

    def SetBottomBackdrillSize(self, size):
        PADSTACK._bound(self).SetBackdrillSize(False, _optional_int(size))

    def SetTopBackdrillSize(self, size):
        PADSTACK._bound(self).SetBackdrillSize(True, _optional_int(size))

    def SetBottomBackdrillLayer(self, layer):
        PADSTACK._bound(self).SetBackdrillEndLayer(False, layer)

    def SetTopBackdrillLayer(self, layer):
        PADSTACK._bound(self).SetBackdrillEndLayer(True, layer)

    def _set_extra_drill(self, name, change):
        _edit(self, lambda model: change(getattr(model, name)))

    def _set_extra_size_x(self, name, value):
        value = _int(value)

        def change(drill):
            drill.size = VECTOR2I(value, value if drill.shape == C.PAD_DRILL_SHAPE_CIRCLE else drill.size.y)

        self._set_extra_drill(name, change)

    def _set_extra_size_y(self, name, value):
        value = _int(value)
        self._set_extra_drill(name, lambda drill: setattr(drill, "size", VECTOR2I(drill.size.x, value)))

    def _set_extra_layer(self, name, field, layer):
        layer = _layer(layer)
        self._set_extra_drill(name, lambda drill: setattr(drill, field, layer))

    def _clear_extra(self, name):
        self._set_extra_drill(name, lambda drill: setattr(drill, "size", VECTOR2I(0, 0)))

    def SetSecondaryDrillSizeX(self, value):
        self._set_extra_size_x("secondary", value)

    def SetSecondaryDrillSizeY(self, value):
        self._set_extra_size_y("secondary", value)

    def SetSecondaryDrillStartLayer(self, layer):
        self._set_extra_layer("secondary", "start", layer)

    def SetSecondaryDrillEndLayer(self, layer):
        self._set_extra_layer("secondary", "end", layer)

    def ClearSecondaryDrillSize(self):
        self._clear_extra("secondary")

    def SetTertiaryDrillSizeX(self, value):
        self._set_extra_size_x("tertiary", value)

    def SetTertiaryDrillSizeY(self, value):
        self._set_extra_size_y("tertiary", value)

    def SetTertiaryDrillStartLayer(self, layer):
        self._set_extra_layer("tertiary", "start", layer)

    def SetTertiaryDrillEndLayer(self, layer):
        self._set_extra_layer("tertiary", "end", layer)

    def ClearTertiaryDrillSize(self):
        self._clear_extra("tertiary")

    def SetRemoveUnconnected(self, value):
        value = _flag(value)
        mode = C.UNCONNECTED_LAYER_MODE_REMOVE_ALL if value else C.UNCONNECTED_LAYER_MODE_KEEP_ALL
        _edit(self, lambda model: setattr(model, "unconnected", mode))

    def ConditionallyFlashed(self, layer):
        layer = _layer(layer)
        model = _view(self)
        mode = model.unconnected
        if mode == C.UNCONNECTED_LAYER_MODE_KEEP_ALL:
            return False
        if mode == C.UNCONNECTED_LAYER_MODE_REMOVE_ALL:
            return True
        return layer != model.drill.start and layer != model.drill.end

    def SetPadstack(self, padstack):
        if not isinstance(padstack, PADSTACK):
            raise TypeError("in method 'SetPadstack', argument 2 of type 'PADSTACK const &'")
        model = padstack._model().copy()
        PADSTACK._bound(self)._commit(model)

    def Serialize(self, *_arguments):
        raise TypeError("in method 'Serialize', argument 2 of type 'google::protobuf::Any &'")

    def Deserialize(self, *_arguments):
        raise TypeError("in method 'Deserialize', argument 2 of type 'google::protobuf::Any const &'")

    def _ordinal(self, board, layer):
        if not board.IsLayerEnabled(layer):
            return -1
        if board.IsLayerEnabled(C.F_Cu):
            if layer == C.F_Cu:
                return 0
            if layer == C.B_Cu:
                return board.GetCopperLayerCount() - 1
            return layer // 2 + 1
        return layer // 2

    def IsBackdrilledOrPostMachined(self, layer):
        layer = _layer(layer)
        if not IsCopperLayer(layer):
            return False
        board = self.GetBoard()
        if board is None:
            return False
        model = _view(self)
        for drill in (model.secondary, model.tertiary):
            if drill.size.x > 0 and drill.start != C.UNDEFINED_LAYER and drill.end != C.UNDEFINED_LAYER:
                start, end, ordinal = self._ordinal(board, drill.start), self._ordinal(board, drill.end), self._ordinal(board, layer)
                if ordinal >= 0 and start >= 0 and end >= 0:
                    if start > end:
                        start, end = end, start
                    if start <= ordinal <= end:
                        return True
        return self.GetPostMachiningKnockout(layer) > 0

    def GetPostMachiningKnockout(self, layer):
        import math

        layer = _layer(layer)
        if not IsCopperLayer(layer):
            return 0
        board = self.GetBoard()
        if board is None:
            return 0
        model = _view(self)
        for post, origin in ((model.front_post, C.F_Cu), (model.back_post, C.B_Cu)):
            if post.mode is None or post.mode in (C.PAD_DRILL_POST_MACHINING_MODE_NOT_POST_MACHINED, C.PAD_DRILL_POST_MACHINING_MODE_UNKNOWN) or post.size <= 0:
                continue
            depth = post.depth
            sink = post.mode == C.PAD_DRILL_POST_MACHINING_MODE_COUNTERSINK
            if depth <= 0 and sink and post.angle > 0:
                half = (post.angle / 10.0) * math.pi / 180.0 / 2.0
                depth = int((post.size / 2.0) / math.tan(half))
            if depth > 0:
                distance = layer_distance(board, origin, layer)
                if distance < depth:
                    if sink and post.angle > 0:
                        half = (post.angle / 10.0) * math.pi / 180.0 / 2.0
                        return max(0, post.size - int(2.0 * distance * math.tan(half)))
                    return post.size
        return 0


class PAD_EXTRA(PADSTACK_FORWARD):
    _overrides_field = 15

    def ClonePad(self):
        copy = self.__class__(self._proto.__class__(), self._board)
        copy._proto.CopyFrom(self._proto)
        copy._parent = self._parent
        copy._detached = True
        return copy

    @staticmethod
    def PTHMask():
        from ._lset import LSET

        return LSET.AllCuMask() | LSET._from([C.F_Mask, C.B_Mask])

    @staticmethod
    def SMDMask():
        from ._lset import LSET

        return LSET._from([C.F_Cu, C.F_Paste, C.F_Mask])

    @staticmethod
    def ConnSMDMask():
        from ._lset import LSET

        return LSET._from([C.F_Cu, C.F_Mask])

    @staticmethod
    def UnplatedHoleMask():
        from ._lset import LSET

        return LSET._from([C.F_Cu, C.B_Cu, C.F_Mask, C.B_Mask])

    @staticmethod
    def ApertureMask():
        from ._lset import LSET

        return LSET._from([C.F_Paste])

    @staticmethod
    def Compare(reference, other):
        if not isinstance(reference, PAD_EXTRA) or not isinstance(other, PAD_EXTRA):
            raise TypeError("in method 'PAD_Compare', argument 1 of type 'PAD const *'")
        diff = int(reference.GetAttribute()) - int(other.GetAttribute())
        if diff:
            return diff
        return PADSTACK.Compare(reference.Padstack(), other.Padstack())

    def _same_parent(self, other):
        left, right = self.GetParentFootprint(), other.GetParentFootprint()
        if left is None or right is None:
            return left is None and right is None
        return left == right

    def SameLogicalPadAs(self, other):
        if not isinstance(other, PAD_EXTRA):
            raise TypeError("in method 'PAD_SameLogicalPadAs', argument 2 of type 'PAD const *'")
        return self._same_parent(other) and bool(self.GetNumber()) and self.GetNumber() == other.GetNumber()

    def SharesNetTieGroup(self, other):
        if not isinstance(other, PAD_EXTRA):
            raise TypeError("in method 'PAD_SharesNetTieGroup', argument 2 of type 'PAD const *'")
        parent = self.GetParentFootprint()
        if parent is None or not parent.IsNetTie() or other.GetParentFootprint() != parent:
            return False
        groups = parent.MapPadNumbersToNetTieGroups()
        mine, theirs = groups.get(self.GetNumber(), 0), groups.get(other.GetNumber(), 0)
        return mine >= 0 and mine == theirs

    def SetDirty(self):
        return None

    def SetSubRatsnest(self, value):
        self._sub_ratsnest = _int(value)

    def SetFrontShape(self, shape):
        shape = _enum(shape)

        def change(model):
            def roundable():
                return model.copper_for(C.F_Cu).shape.shape in (C.PAD_SHAPE_ROUNDRECT, C.PAD_SHAPE_CHAMFERED_RECT)

            was = roundable()
            model.copper_for(C.F_Cu, True).shape.shape = shape
            if not was and roundable():
                size = model.copper_for(C.F_Cu).shape.size
                smallest = min(size.x, size.y)
                radius = min(250000.0, smallest * 0.25)
                model.copper_for(C.F_Cu, True).shape.round_rect_radius_ratio = radius / smallest

        _edit(self, change)

    def SetFrontRoundRectRadiusRatio(self, ratio):
        ratio = min(max(_real(ratio), 0.0), 0.5)
        _edit(self, lambda model: setattr(model.copper_for(C.F_Cu, True).shape, "round_rect_radius_ratio", ratio))

    def SetFrontRoundRectRadiusSize(self, radius):
        radius = _int(radius)
        size = _view(self).copper_for(C.F_Cu).shape.size
        self.SetFrontRoundRectRadiusRatio(radius / float(min(size.x, size.y)))

    def GetFrontRoundRectRadiusSize(self):
        size = _view(self).copper_for(C.F_Cu).shape.size
        return KiROUND(self.GetFrontRoundRectRadiusRatio() * min(size.x, size.y))

    def SetSizeX(self, value):
        value = _int(value)
        if value > 0:
            def change(model):
                shape = model.copper_for(C.F_Cu, True).shape
                shape.size = VECTOR2I(value, value if shape.shape == C.PAD_SHAPE_CIRCLE else shape.size.y)

            _edit(self, change)

    def SetSizeY(self, value):
        value = _int(value)
        if value > 0:
            def change(model):
                shape = model.copper_for(C.F_Cu, True).shape
                shape.size = VECTOR2I(value if shape.shape == C.PAD_SHAPE_CIRCLE else shape.size.x, value)

            _edit(self, change)

    def SetDelta(self, *arguments):
        layer, size = self._layer_and_value(arguments, _vector)
        _edit(self, lambda model: setattr(model.copper_for(layer, True).shape, "trapezoid_delta_size", size))

    def SetOffset(self, *arguments):
        layer, offset = self._layer_and_value(arguments, _vector)
        _edit(self, lambda model: setattr(model.copper_for(layer, True).shape, "offset", offset))

    @staticmethod
    def _layer_and_value(arguments, convert):
        if len(arguments) == 1:
            return C.F_Cu, convert(arguments[0])
        if len(arguments) == 2:
            return _layer(arguments[0]), convert(arguments[1])
        raise TypeError("Wrong number or type of arguments")

    def SetRoundRectCornerRadius(self, *arguments):
        layer, radius = self._layer_and_value(arguments, _real)
        PADSTACK._bound(self).SetRoundRectRadius(radius, layer)

    def SetRoundRectRadiusRatio(self, *arguments):
        layer, ratio = self._layer_and_value(arguments, _real)
        PADSTACK._bound(self).SetRoundRectRadiusRatio(min(max(ratio, 0.0), 0.5), layer)

    def SetChamferRectRatio(self, *arguments):
        layer, ratio = self._layer_and_value(arguments, _real)
        PADSTACK._bound(self).SetChamferRatio(ratio, layer)

    def SetChamferPositions(self, *arguments):
        layer, positions = self._layer_and_value(arguments, _int)
        PADSTACK._bound(self).SetChamferPositions(positions, layer)

    def GetAnchorPadShape(self, layer):
        return PADSTACK._bound(self).AnchorShape(layer)

    def SetAnchorPadShape(self, layer, shape):
        shape = _enum(shape)
        PADSTACK._bound(self).SetAnchorShape(C.PAD_SHAPE_RECT if shape == C.PAD_SHAPE_RECT else C.PAD_SHAPE_CIRCLE, layer)

    def GetCustomShapeInZoneOpt(self):
        return PADSTACK._bound(self).CustomShapeInZoneMode()

    def SetCustomShapeInZoneOpt(self, mode):
        PADSTACK._bound(self).SetCustomShapeInZoneMode(mode)

    def HasExplicitDefinitionForLayer(self, layer):
        return PADSTACK._bound(self).HasExplicitDefinitionForLayer(layer)

    def SetDrillSizeX(self, value):
        self.SetPrimaryDrillSizeX(value)

    def SetDrillSizeY(self, value):
        self.SetPrimaryDrillSizeY(value)

    def SetDrillShape(self, shape):
        self.SetPrimaryDrillShape(shape)

    def SetKeepTopBottom(self, value):
        value = _flag(value)
        mode = C.UNCONNECTED_LAYER_MODE_REMOVE_EXCEPT_START_AND_END if value else C.UNCONNECTED_LAYER_MODE_REMOVE_ALL
        _edit(self, lambda model: setattr(model, "unconnected", mode))

    def SetThermalGap(self, gap):
        gap = _int(gap)
        _edit(self, lambda model: setattr(model.copper_for(C.F_Cu, True), "thermal_gap", gap))

    def SetThermalSpokeAngle(self, angle):
        angle = _angle(angle)
        _edit(self, lambda model: setattr(model.copper_for(C.F_Cu, True), "thermal_spoke_angle", angle))

    def SetThermalSpokeAngleDegrees(self, degrees):
        degrees = _real(degrees)
        _edit(self, lambda model: setattr(model.copper_for(C.F_Cu, True), "thermal_spoke_angle", EDA_ANGLE(degrees)))

    def SetPadToDieLength(self, length):
        self._proto.pad_to_die_length.value_nm = _int(length)
        self._touch()

    def SetPadToDieDelay(self, delay):
        self._proto.pad_to_die_delay.value_as = _int(delay)
        self._touch()

    def SetFPRelativeOrientation(self, angle):
        angle = _angle(angle)
        parent = self.GetParentFootprint()
        self.SetOrientation(angle + parent.GetOrientation() if parent is not None else angle)

    def ShapePos(self, layer):
        layer = _layer(layer)
        offset = PADSTACK._bound(self).Offset(layer)
        position = self.GetPosition()
        if offset.x == 0 and offset.y == 0:
            return VECTOR2I(position.x, position.y)
        from ._transform import rotate_point

        x, y = rotate_point(offset.x, offset.y, 0, 0, self.GetOrientation().AsDegrees())
        return VECTOR2I(position.x + x, position.y + y)

    @staticmethod
    def SwapShapePositions(left, right):
        from ._transform import rotate_point

        if not isinstance(left, PAD_EXTRA) or not isinstance(right, PAD_EXTRA):
            raise TypeError("in method 'PAD_SwapShapePositions', argument 1 of type 'PAD *'")
        left_pos, right_pos = left.ShapePos(C.F_Cu), right.ShapePos(C.F_Cu)
        left_offset, right_offset = left.GetOffset(C.F_Cu), right.GetOffset(C.F_Cu)
        left_x, left_y = rotate_point(left_offset.x, left_offset.y, 0, 0, left.GetOrientation().AsDegrees())
        right_x, right_y = rotate_point(right_offset.x, right_offset.y, 0, 0, right.GetOrientation().AsDegrees())
        left.SetPosition(VECTOR2I(right_pos.x - left_x, right_pos.y - left_y))
        right.SetPosition(VECTOR2I(left_pos.x - right_x, left_pos.y - right_y))

    SHAPE_NAMES = {
        C.PAD_SHAPE_CIRCLE: "Circle",
        C.PAD_SHAPE_OVAL: "Oval",
        C.PAD_SHAPE_RECT: "Rectangle",
        C.PAD_SHAPE_TRAPEZOID: "Trapezoid",
        C.PAD_SHAPE_ROUNDRECT: "Rounded rectangle",
        C.PAD_SHAPE_CHAMFERED_RECT: "Chamfered rectangle",
        C.PAD_SHAPE_CUSTOM: "Custom shape",
    }
    LEGACY_SHAPE_NAMES = {
        C.PAD_SHAPE_CIRCLE: "Circle",
        C.PAD_SHAPE_OVAL: "Oval",
        C.PAD_SHAPE_RECT: "Rect",
        C.PAD_SHAPE_TRAPEZOID: "Trap",
        C.PAD_SHAPE_ROUNDRECT: "Roundrect",
        C.PAD_SHAPE_CHAMFERED_RECT: "Chamferedrect",
        C.PAD_SHAPE_CUSTOM: "CustomShape",
    }

    def ShowPadShape(self, layer):
        return self.SHAPE_NAMES.get(self.GetShape(_layer(layer)), "???")

    def ShowLegacyPadShape(self, layer):
        return self.LEGACY_SHAPE_NAMES.get(self.GetShape(_layer(layer)), "???")
