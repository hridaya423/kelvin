from . import _constants as C

F_PAIRS = {
    C.B_Cu: C.F_Cu,
    C.F_Cu: C.B_Cu,
    C.B_SilkS: C.F_SilkS,
    C.F_SilkS: C.B_SilkS,
    C.B_Adhes: C.F_Adhes,
    C.F_Adhes: C.B_Adhes,
    C.B_Mask: C.F_Mask,
    C.F_Mask: C.B_Mask,
    C.B_Paste: C.F_Paste,
    C.F_Paste: C.B_Paste,
    C.B_CrtYd: C.F_CrtYd,
    C.F_CrtYd: C.B_CrtYd,
    C.B_Fab: C.F_Fab,
    C.F_Fab: C.B_Fab,
}
FRONT_LAYERS = (C.F_Cu, C.F_Adhes, C.F_Paste, C.F_SilkS, C.F_Mask, C.F_CrtYd, C.F_Fab)
BACK_LAYERS = (C.B_Cu, C.B_Adhes, C.B_Paste, C.B_SilkS, C.B_Mask, C.B_CrtYd, C.B_Fab)
GERBER_DRAWLAYERS_COUNT = C.PCB_LAYER_ID_COUNT


def IsValidLayer(layer):
    return 0 <= int(layer) < C.PCB_LAYER_ID_COUNT


def IsPcbLayer(layer):
    return C.F_Cu <= int(layer) < C.PCB_LAYER_ID_COUNT


def IsNonCopperLayer(layer):
    return bool(int(layer) & 1) and int(layer) <= C.PCB_LAYER_ID_COUNT


def IsCopperLayer(layer, include_synthetic=None):
    layer = int(layer)
    if include_synthetic:
        return not IsNonCopperLayer(layer)
    return not (layer & 1) and 0 <= layer < C.PCB_LAYER_ID_COUNT


def IsExternalCopperLayer(layer):
    return int(layer) in (C.F_Cu, C.B_Cu)


def IsInnerCopperLayer(layer):
    return IsCopperLayer(layer) and not IsExternalCopperLayer(layer)


def IsViaPadLayer(layer):
    return int(layer) in (C.LAYER_VIA_THROUGH, C.LAYER_VIA_MICROVIA, C.LAYER_VIA_BLIND, C.LAYER_VIA_BURIED)


def IsHoleLayer(layer):
    return int(layer) in (C.LAYER_VIA_HOLES, C.LAYER_VIA_HOLEWALLS, C.LAYER_PAD_PLATEDHOLES, C.LAYER_PAD_HOLEWALLS, C.LAYER_NON_PLATEDHOLES)


def IsSolderMaskLayer(layer):
    return int(layer) in (C.F_Mask, C.B_Mask)


def IsUserLayer(layer):
    layer = int(layer)
    return layer in (C.Dwgs_User, C.Cmts_User, C.Eco1_User, C.Eco2_User) or (layer >= C.User_1 and not IsCopperLayer(layer))


def IsFrontLayer(layer):
    return int(layer) in FRONT_LAYERS


def IsBackLayer(layer):
    return int(layer) in BACK_LAYERS


def IsCopperLayerLowerThan(layer_a, layer_b):
    layer_a, layer_b = int(layer_a), int(layer_b)
    if layer_a == layer_b:
        return False
    if layer_a == C.B_Cu:
        return True
    if layer_b == C.B_Cu:
        return False
    return layer_a > layer_b


def FlipLayer(layer, copper_layers_count=0):
    layer = int(layer)
    if layer in F_PAIRS:
        return F_PAIRS[layer]
    if IsCopperLayer(layer) and copper_layers_count >= 4:
        inner_index = (layer - C.In1_Cu) // 2
        flipped = copper_layers_count - 3 - inner_index
        flipped = min(max(flipped, 0), copper_layers_count - 3)
        return C.In1_Cu + flipped * 2
    return layer


def IsNetnameLayer(layer):
    return C.NETNAMES_LAYER_ID_START + C.F_Cu <= int(layer) < C.NETNAMES_LAYER_ID_END


def IsZoneFillLayer(layer):
    return C.LAYER_ZONE_START <= int(layer) <= C.LAYER_ZONE_END


def IsPadCopperLayer(layer):
    return C.LAYER_PAD_COPPER_START <= int(layer) <= C.LAYER_PAD_COPPER_END


def IsViaCopperLayer(layer):
    return C.LAYER_VIA_COPPER_START <= int(layer) <= C.LAYER_VIA_COPPER_END


def IsClearanceLayer(layer):
    return C.LAYER_CLEARANCE_START <= int(layer) <= C.LAYER_CLEARANCE_END


def IsPointsLayer(layer):
    return C.LAYER_POINT_START <= int(layer) <= C.LAYER_POINT_END


def IsDCodeLayer(layer):
    return C.GERBVIEW_LAYER_ID_START + GERBER_DRAWLAYERS_COUNT <= int(layer) < C.GERBVIEW_LAYER_ID_START + 2 * GERBER_DRAWLAYERS_COUNT


def CopperLayerToOrdinal(layer):
    layer = int(layer)
    if not IsCopperLayer(layer):
        return 0
    if layer == C.F_Cu:
        return 0
    if layer == C.B_Cu:
        return C.MAX_CU_LAYERS - 1
    return (layer - C.B_Cu) // 2


def IsImperialUnit(unit):
    return int(unit) in (C.EDA_UNITS_INCH, C.EDA_UNITS_MILS)


def IsMetricUnit(unit):
    return int(unit) in (C.EDA_UNITS_UM, C.EDA_UNITS_MM, C.EDA_UNITS_CM)
