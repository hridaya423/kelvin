from . import _constants as C
from ._geometry import EDA_ANGLE
from ._lset import LSET

MM = 1000000


class ZONE_SETTINGS:
    CORNER_SMOOTHING_NO_SMOOTHING = 0
    CORNER_SMOOTHING_CHAMFER = 1
    CORNER_SMOOTHING_FILLET = 2

    def __init__(self):
        self.m_ZonePriority = 0
        self.m_FillMode = C.ZONE_FILL_MODE_POLYGONS
        self.m_ZoneClearance = MM // 2
        self.m_ZoneMinThickness = MM // 4
        self.m_HatchThickness = max(self.m_ZoneMinThickness * 4, MM)
        self.m_HatchGap = max(self.m_ZoneMinThickness * 6, MM * 3 // 2)
        self.m_HatchOrientation = EDA_ANGLE(0)
        self.m_HatchSmoothingLevel = 0
        self.m_HatchSmoothingValue = 0.1
        self.m_HatchHoleMinArea = 0.15
        self.m_HatchBorderAlgorithm = 1
        self.m_Netcode = 0
        self.m_ZoneBorderDisplayStyle = C.ZONE_BORDER_DISPLAY_STYLE_DIAGONAL_EDGE
        self.m_BorderHatchPitch = MM // 2
        self.m_Layers = LSET._from([C.F_Cu])
        self.m_Name = ""
        self.m_ThermalReliefGap = MM // 2
        self.m_ThermalReliefSpokeWidth = MM // 2
        self._padConnection = C.ZONE_CONNECTION_THERMAL
        self.m_Locked = False
        self._cornerSmoothingType = self.CORNER_SMOOTHING_NO_SMOOTHING
        self._cornerRadius = 0
        self._removeIslands = C.ISLAND_REMOVAL_MODE_ALWAYS
        self._minIslandArea = 10 * MM * MM
        self._isRuleArea = False
        self._placementAreaSourceType = C.PLACEMENT_SOURCE_T_SHEETNAME
        self._placementAreaSource = ""
        self._keepoutDoNotAllowZoneFills = False
        self._keepoutDoNotAllowVias = True
        self._keepoutDoNotAllowTracks = True
        self._keepoutDoNotAllowPads = True
        self._keepoutDoNotAllowFootprints = False
        self._placementAreaEnabled = False
        self.m_TeardropType = 0
        self.m_LayerProperties = {}

    @staticmethod
    def GetDefaultSettings():
        return ZONE_SETTINGS()

    def CopyFrom(self, other, copy_full=True):
        for name, value in vars(other).items():
            if copy_full or name not in ("m_TeardropType", "m_Layers"):
                setattr(self, name, value.__class__(value) if isinstance(value, (EDA_ANGLE, LSET)) else value)

    def SetCornerRadius(self, radius):
        self._cornerRadius = max(radius, 0)

    def GetCornerRadius(self):
        return self._cornerRadius

    def HasKeepoutParametersSet(self):
        return self._keepoutDoNotAllowTracks or self._keepoutDoNotAllowVias or self._keepoutDoNotAllowPads or self._keepoutDoNotAllowFootprints or self._keepoutDoNotAllowZoneFills


def _property(attribute, name):
    getter = lambda self: getattr(self, attribute)
    setter = lambda self, value: setattr(self, attribute, value)
    setattr(ZONE_SETTINGS, f"Get{name}", getter)
    setattr(ZONE_SETTINGS, f"Set{name}", setter)


for _attribute, _name in (
    ("_cornerSmoothingType", "CornerSmoothingType"),
    ("_padConnection", "PadConnection"),
    ("_removeIslands", "IslandRemovalMode"),
    ("_minIslandArea", "MinIslandArea"),
    ("_isRuleArea", "IsRuleArea"),
    ("_placementAreaEnabled", "PlacementAreaEnabled"),
    ("_placementAreaSourceType", "PlacementAreaSourceType"),
    ("_placementAreaSource", "PlacementAreaSource"),
    ("_keepoutDoNotAllowZoneFills", "DoNotAllowZoneFills"),
    ("_keepoutDoNotAllowVias", "DoNotAllowVias"),
    ("_keepoutDoNotAllowTracks", "DoNotAllowTracks"),
    ("_keepoutDoNotAllowPads", "DoNotAllowPads"),
    ("_keepoutDoNotAllowFootprints", "DoNotAllowFootprints"),
):
    _property(_attribute, _name)
