pub mod editor;

use std::collections::HashMap;

use kelvin_engine::action::hotkey_store::HotkeyStore;
use kelvin_engine::action::hotkeys_basic::*;
use kelvin_engine::action::{default_bindings, find_action};
use kelvin_engine::project::user_settings_dir;
use rune::{KeyEvent, KeyPlatform, Keybind, Tx};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Palette,
    Find,
    TogglePanels,
    ToggleLayers,
    ToggleInspector,
    ToggleChecks,
    RunErc,
    CancelCheck,
    PrevMarker,
    NextMarker,
    HighlightNet,
    ClearHighlight,
    ToggleHierarchy,
    ViewBoard,
    ViewSchematic,
    ClearSelection,
    SelectAll,
    Delete,
    Undo,
    Redo,
    Save,
    ZoomFit,
    ZoomSelection,
    ZoomIn,
    ZoomOut,
    ToggleUnits,
    GridNext,
    GridPrev,
    LayerNext,
    LayerPrev,
    LayerTop,
    LayerBottom,
    LayerToggle,
    OpacityUp,
    OpacityDown,
    CycleLayerColors,
    EnterSheet,
    LeaveSheet,
    SheetUp,
    SheetBack,
    SheetForward,
    SheetPrevious,
    SheetNext,
    AcceptProposal,
    RejectProposal,
    SwitchKeymap,
    RunDrc,
    InspectClearance,
    InspectConstraints,
    DiffFootprint,
    BoardStatistics,
    UpdatePcbFromSchematic,
    OpenPreferences,
    ManageSymbolLibraries,
    ManageFootprintLibraries,
    ConfigurePaths,
    DiffSymbol,
    Hotkeys,
    Measure,
    SelectionTool,
    SelectRect,
    SelectLasso,
    SelectNet,
    SelectionFilter,
    Move,
    HighContrastToggle,
    HighContrastCycle,
    FlipBoard,
    BoardSetup,
    SchematicSetup,
    ProjectManager,
    NewProject,
    OpenProject,
    CloseProject,
    OpenDemoProject,
    ArchiveProject,
    UnarchiveProject,
    BrowseProject,
    EditSchematic,
    EditPcb,
    MoveExact,
    PositionRelative,
    CreateArray,
    OutsetItems,
    EditTextAndGraphics,
    DeleteItems,
    SwapLayers,
    EditTracksAndVias,
    EditTeardrops,
    RemoveUnusedPads,
    UpdateFootprints,
    ChangeFootprints,
    ZoneManager,
    GeneratorsManager,
    Reannotate,
    FootprintAssociations,
    CleanupGraphics,
    CleanupTracks,
    PushPadSettings,
    FootprintProperties,
    FootprintChecker,
    ViewGerber,
    GerbOpenAutodetected,
    GerbOpenGerber,
    GerbOpenDrill,
    GerbToggleLayers,
    GerbClearLayer,
    GerbClearAll,
    GerbReload,
    GerbHighlightClear,
    GerbHighlightNet,
    GerbHighlightComponent,
    GerbHighlightAttribute,
    GerbHighlightDCode,
    GerbLayerNext,
    GerbLayerPrev,
    GerbMoveUp,
    GerbMoveDown,
    GerbNegative,
    GerbSortX2,
    GerbSortExtension,
    GerbMeasure,
    GerbShowDCodes,
    GerbExportToPcbnew,
    GerbForceOpacity,
    GerbXor,
    GerbOpenJob,
    GerbOpenZip,
    GerbShowSource,
    GerbSketchLines,
    GerbSketchFlashed,
    GerbSketchPolygons,
    GerbDcodeDisplay,
    GerbFlipView,
    GerbPageLimits,
    GerbBorderTitleBlock,
    GerbPageFull,
    GerbPageA4,
    GerbPageA3,
    GerbPageA2,
    GerbPageA,
    GerbPageB,
    GerbPageC,
    GerbZoomPage,
    DsInspector,
    DsPreviewSettings,
    DsNormalMode,
    DsEditMode,
    DsAppend,
    DsDrawLine,
    DsDrawRectangle,
    DsPlaceText,
    DsPlaceImage,
    DsMove,
    ShowCalculator,
    View3d,
    V3dReload,
    V3dViewFront,
    V3dViewBack,
    V3dViewLeft,
    V3dViewRight,
    V3dViewTop,
    V3dViewBottom,
    V3dFlip,
    V3dHome,
    V3dPivot,
    V3dRotateXcw,
    V3dRotateXccw,
    V3dRotateYcw,
    V3dRotateYccw,
    V3dRotateZcw,
    V3dRotateZccw,
    V3dMoveLeft,
    V3dMoveRight,
    V3dMoveUp,
    V3dMoveDown,
    V3dToggleOrtho,
    V3dToggleRaytracing,
    V3dExportImage,
    V3dCopyToClipboard,
    V3dZoomInCenter,
    V3dZoomOutCenter,
    V3dZoomRedraw,
    V3dNoGrid,
    V3dGrid10mm,
    V3dGrid5mm,
    V3dGrid2p5mm,
    V3dGrid1mm,
    V3dMaterialNormal,
    V3dMaterialDiffuse,
    V3dMaterialCad,
    V3dShowTht,
    V3dShowSmd,
    V3dShowVirtual,
    V3dShowNotInPosFile,
    V3dShowDnp,
    V3dShowBboxes,
    V3dShowNavigator,
    V3dShowLayersManager,
    ExportIdf,
    ExportHyperlynx,
    ExportVrml,
    Plot,
    ImportNonKicadSchematic,
    GenerateBom,
    SchShowHiddenPins,
    SchShowHiddenFields,
    SchShowDirectiveLabels,
    SchShowErcWarnings,
    SchShowErcErrors,
    SchShowErcExclusions,
    SchShowPinAltIcons,
    SchShowOpVoltages,
    SchShowOpCurrents,
    SchMarkSimExclusions,
    DrcRuleEditor,
    SymbolFieldsTable,
    ShowSimulator,
    Annotate,
    UpdateSymbols,
    ChangeSymbols,
    IncrementAnnotations,
    AssignNetclass,
    SymbolPinTable,
    EditSymbolLibraryLinks,
    GroupProperties,
    SymbolExportView,
    FindAndReplace,
    FindNext,
    ReplaceAndFindNext,
    FindPrevious,
    ManagerCalculator,
    Properties,
    VersionControl,
    LocalHistory,
    RestoreLocalHistory,
    FootprintEditor,
    SymbolEditor,
    EditLibFpInFpEditor,
    RouteSingleTrack,
    RouteDiffPair,
    PlacePad,
    EnumeratePads,
    ExplodePad,
    RecombinePad,
    TuneSingleTrack,
    TuneDiffPair,
    TuneDiffPairSkew,
    RoutePlaceVia,
    RoutePlaceBlindVia,
    RoutePlaceMicroVia,
    RouteSelectLayerVia,
    RouteSelectLayerBlindVia,
    RouteSelectLayerMicroVia,
    RouteSwitchPosture,
    RouteCornerNext,
    RouteCorner45,
    RouteCorner90,
    RouteCornerArc45,
    RouteCornerArc90,
    RouteUndoSegment,
    RouteAttemptFinish,
    RouteContinueFromEnd,
    RouteSettings,
    RouteFinish,
    DragTrack45,
    DragTrackFree,
    BreakTrack,
    RouteModeShove,
    RouteModeWalkaround,
    RouteModeHighlight,
    RouteModeCycle,
    RouteWidthNext,
    RouteWidthPrev,
    RouteViaSizeNext,
    RouteViaSizePrev,
    RouteCustomSize,
    RouteLayerPair,
    RouteLayerPairCycle,
    EditLibSymbol,
    PlacePin,
    SymbolRectangle,
    SymbolCircle,
    SymbolArc,
    SymbolLines,
    PlaceText,
    DrawWires,
    DrawBuses,
    DrawGraphicLines,
    PlaceJunction,
    PlaceNoConnect,
    PlaceLabel,
    PlaceGlobalLabel,
    PlaceHierLabel,
    PlaceSymbol,
    PlacePower,
    PlaceSchText,
    DrawSheet,
    PlaceBusEntry,
    DragKeep,
    PlaceNextUnit,
    PlaceSheetPin,
    UnfoldBus,
    PlaceDesignBlock,
    ToggleDesignBlocks,
    SymbolPreviousUnit,
    SymbolNextUnit,
    SymbolShowElectricalTypes,
    SymbolShowPinNumbers,
    SymbolSyncedPins,
    SymbolPreviousSymbol,
    SymbolNextSymbol,
    AssignFootprints,
    PageSettings,
    DrawSheetFromBlock,
    DrawBezier,
    DrawVia,
    DrawPoint,
    DrawCharacteristics,
    DrawStackupTable,
    DrawAlignedDimension,
    DrawOrthogonalDimension,
    DrawCenterDimension,
    DrawRadialDimension,
    DrawLeader,
    DrawTextBox,
    DrawTable,
    PlaceImage,
    PlaceClassLabel,
    SheetUndoSegment,
    SheetPosture,
    SheetDeleteLastPoint,
    SheetCloseOutline,
    AnnotateAuto,
    SimProbe,
    SimTune,
    LineModeFree,
    LineMode90,
    LineMode45,
    LineModeNext,
    Rotate,
    RotateCw,
    MirrorH,
    MirrorV,
    GroupEnter,
    GroupLeave,
    DrawLine,
    DrawRectangle,
    DrawCircle,
    DrawArc,
    DrawPolygon,
    DrawZone,
    DrawRuleArea,
    DrawZoneCutout,
    DrawSimilarZone,
    DrawText,
    DrawBarcode,
    DrawReferenceImage,
    ImportGraphics,
    DrawArcPosture,
    DrawWidthUp,
    DrawWidthDown,
    DrawDeleteLastPoint,
    DrawCloseOutline,
    DrawDimensionArrows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    Everywhere,
    Board,
    Schematic,
    Sheet,
    Symbol,
    Manager,
    Gerber,
    DrawingSheet,
    Viewer3d,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Board,
    Schematic,
    Symbol,
    Manager,
    Gerber,
    DrawingSheet,
    Viewer3d,
}

impl Scope {
    pub fn applies(self, area: Area) -> bool {
        match self {
            Scope::Everywhere => true,
            Scope::Board => area == Area::Board,
            Scope::Schematic => matches!(area, Area::Schematic | Area::Symbol),
            Scope::Sheet => area == Area::Schematic,
            Scope::Symbol => area == Area::Symbol,
            Scope::Manager => area == Area::Manager,
            Scope::Gerber => area == Area::Gerber,
            Scope::DrawingSheet => area == Area::DrawingSheet,
            Scope::Viewer3d => area == Area::Viewer3d,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Preset {
    Kelvin,
    KiCad,
}

impl Preset {
    pub fn name(self) -> &'static str {
        match self {
            Preset::Kelvin => "Kelvin keys",
            Preset::KiCad => "KiCad keys",
        }
    }
}

pub struct Binding {
    pub action: Action,
    pub id: &'static str,
    pub command: Option<&'static str>,
    pub name: String,
    pub group: &'static str,
    pub scope: Scope,
    pub keys: Keybind,
}

struct Row(Action, &'static str, &'static str, &'static str, Scope, &'static str);

const ROWS: &[Row] = &[
    Row(Action::Palette, "kelvin.Shell.palette", "Search or run a command", "General", Scope::Everywhere, "mod+k"),
    Row(Action::Find, "common.Interactive.find", "", "General", Scope::Everywhere, "mod+f"),
    Row(Action::TogglePanels, "kelvin.Shell.panels", "Hide or show all panels", "View", Scope::Everywhere, "mod+backslash"),
    Row(Action::ToggleLayers, "pcbnew.Control.showLayersManager", "", "View", Scope::Board, "alt+l"),
    Row(Action::ToggleInspector, "common.Control.showProperties", "", "View", Scope::Everywhere, "alt+i"),
    Row(Action::Properties, "eeschema.InteractiveEdit.properties", "", "Edit", Scope::Schematic, "e"),
    Row(Action::Properties, "pcbnew.InteractiveEdit.properties", "", "Edit", Scope::Board, "e"),
    Row(Action::ToggleChecks, "kelvin.Shell.checks", "Hide or show Checks", "View", Scope::Everywhere, "alt+c"),
    Row(Action::RunErc, "eeschema.InspectionTool.runERC", "", "Inspect", Scope::Everywhere, ""),
    Row(Action::CancelCheck, "kelvin.Checks.cancel", "Cancel the running check", "Inspect", Scope::Everywhere, ""),
    Row(Action::PrevMarker, "common.Checker.prevMarker", "", "Inspect", Scope::Everywhere, "shift+f8"),
    Row(Action::NextMarker, "common.Checker.nextMarker", "", "Inspect", Scope::Everywhere, "f8"),
    Row(Action::HighlightNet, "pcbnew.EditorControl.highlightNet", "", "Inspect", Scope::Board, "backquote"),
    Row(Action::ClearHighlight, "pcbnew.EditorControl.clearHighlight", "", "Inspect", Scope::Board, "shift+backquote"),
    Row(Action::ToggleHierarchy, "eeschema.EditorTool.showHierarchy", "", "View", Scope::Schematic, "alt+h"),
    Row(Action::AssignFootprints, "eeschema.EditorControl.assignFootprints", "", "Tools", Scope::Schematic, ""),
    Row(Action::PageSettings, "common.Control.pageSettings", "", "File", Scope::Everywhere, ""),
    Row(Action::ToggleDesignBlocks, "eeschema.SchDesignBlockControl.showDesignBlockPanel", "", "View", Scope::Schematic, ""),
    Row(Action::ViewBoard, "eeschema.EditorControl.showPcbNew", "", "View", Scope::Schematic, "mod+1"),
    Row(Action::ViewSchematic, "pcbnew.EditorControl.showEeschema", "", "View", Scope::Board, "mod+2"),
    Row(Action::ClearSelection, "kelvin.Shell.clearSelection", "Clear the selection", "Edit", Scope::Everywhere, "escape"),
    Row(Action::SelectAll, "common.Interactive.selectAll", "", "Edit", Scope::Everywhere, "mod+a"),
    Row(Action::Delete, "common.Interactive.delete", "", "Edit", Scope::Everywhere, "delete"),
    Row(Action::Undo, "common.Interactive.undo", "", "Edit", Scope::Everywhere, "mod+z"),
    Row(Action::Redo, "common.Interactive.redo", "", "Edit", Scope::Everywhere, "mod+shift+z"),
    Row(Action::Save, "common.Control.save", "", "File", Scope::Everywhere, "mod+s"),
    Row(Action::ZoomFit, "common.Control.zoomFitScreen", "", "View", Scope::Everywhere, "shift+1"),
    Row(Action::ZoomSelection, "common.Control.zoomFitSelection", "", "View", Scope::Everywhere, "shift+2"),
    Row(Action::ZoomIn, "common.Control.zoomIn", "", "View", Scope::Everywhere, "mod+equal"),
    Row(Action::ZoomOut, "common.Control.zoomOut", "", "View", Scope::Everywhere, "mod+minus"),
    Row(Action::ToggleUnits, "common.Control.toggleUnits", "", "View", Scope::Everywhere, "mod+u"),
    Row(Action::GridNext, "common.Control.gridNext", "", "View", Scope::Everywhere, "n"),
    Row(Action::GridPrev, "common.Control.gridPrev", "", "View", Scope::Everywhere, "shift+n"),
    Row(Action::RouteSingleTrack, "pcbnew.InteractiveRouter.SingleTrack", "", "Route", Scope::Board, "x"),
    Row(Action::RouteDiffPair, "pcbnew.InteractiveRouter.DiffPair", "", "Route", Scope::Board, "6"),
    Row(Action::PlacePad, "pcbnew.PadTool.placePad", "", "Place", Scope::Board, ""),
    Row(Action::EnumeratePads, "pcbnew.PadTool.enumeratePads", "", "Place", Scope::Board, ""),
    Row(Action::TuneSingleTrack, "pcbnew.LengthTuner.TuneSingleTrack", "", "Route", Scope::Board, "7"),
    Row(Action::TuneDiffPair, "pcbnew.LengthTuner.TuneDiffPair", "", "Route", Scope::Board, "8"),
    Row(Action::TuneDiffPairSkew, "pcbnew.LengthTuner.TuneDiffPairSkew", "", "Route", Scope::Board, "9"),
    Row(Action::RoutePlaceVia, "pcbnew.InteractiveRouter.PlaceVia", "", "Route", Scope::Board, "v"),
    Row(Action::RoutePlaceBlindVia, "pcbnew.InteractiveRouter.PlaceBlindVia", "", "Route", Scope::Board, "alt+shift+v"),
    Row(Action::RoutePlaceMicroVia, "pcbnew.InteractiveRouter.PlaceMicroVia", "", "Route", Scope::Board, "mod+v"),
    Row(Action::RouteSelectLayerVia, "pcbnew.InteractiveRouter.SelLayerAndPlaceVia", "", "Route", Scope::Board, "shift+comma"),
    Row(Action::RouteSelectLayerBlindVia, "pcbnew.InteractiveRouter.SelLayerAndPlaceBlindVia", "", "Route", Scope::Board, "alt+shift+comma"),
    Row(Action::RouteSelectLayerMicroVia, "pcbnew.InteractiveRouter.SelLayerAndPlaceMicroVia", "", "Route", Scope::Board, ""),
    Row(Action::RouteSwitchPosture, "pcbnew.InteractiveRouter.SwitchPosture", "", "Route", Scope::Board, "slash"),
    Row(Action::RouteCornerNext, "pcbnew.InteractiveRouter.SwitchRoundingToNext", "", "Route", Scope::Board, "mod+slash"),
    Row(Action::RouteCorner45, "pcbnew.InteractiveRouter.SwitchRounding45", "", "Route", Scope::Board, "mod+w"),
    Row(Action::RouteCorner90, "pcbnew.InteractiveRouter.SwitchRounding90", "", "Route", Scope::Board, "mod+alt+w"),
    Row(Action::RouteCornerArc45, "pcbnew.InteractiveRouter.SwitchRoundingArc45", "", "Route", Scope::Board, "mod+shift+w"),
    Row(Action::RouteCornerArc90, "pcbnew.InteractiveRouter.SwitchRoundingArc90", "", "Route", Scope::Board, "alt+w"),
    Row(Action::RouteUndoSegment, "pcbnew.InteractiveRouter.UndoLastSegment", "", "Route", Scope::Board, "backspace"),
    Row(Action::RouteAttemptFinish, "pcbnew.InteractiveRouter.AttemptFinish", "", "Route", Scope::Board, "f"),
    Row(Action::RouteContinueFromEnd, "pcbnew.InteractiveRouter.ContinueFromEnd", "", "Route", Scope::Board, "mod+e"),
    Row(Action::ExplodePad, "pcbnew.PadTool.explodePad", "", "Edit", Scope::Board, ""),
    Row(Action::RecombinePad, "pcbnew.PadTool.recombinePad", "", "Edit", Scope::Board, ""),
    Row(Action::RouteFinish, "common.Interactive.finish", "", "Route", Scope::Board, "end"),
    Row(Action::DragTrack45, "pcbnew.InteractiveRouter.Drag45Degree", "", "Edit", Scope::Board, "d"),
    Row(Action::DragTrackFree, "pcbnew.InteractiveRouter.DragFreeAngle", "", "Edit", Scope::Board, "g"),
    Row(Action::BreakTrack, "pcbnew.InteractiveRouter.BreakTrack", "", "Edit", Scope::Board, ""),
    Row(Action::RouteWidthNext, "pcbnew.EditorControl.trackWidthInc", "", "Route", Scope::Board, "w"),
    Row(Action::RouteWidthPrev, "pcbnew.EditorControl.trackWidthDec", "", "Route", Scope::Board, "shift+w"),
    Row(Action::RouteViaSizeNext, "pcbnew.EditorControl.viaSizeInc", "", "Route", Scope::Board, "quote"),
    Row(Action::RouteViaSizePrev, "pcbnew.EditorControl.viaSizeDec", "", "Route", Scope::Board, "backslash"),
    Row(Action::RouteCustomSize, "pcbnew.InteractiveRouter.CustomTrackViaSize", "", "Route", Scope::Board, "q"),
    Row(Action::RouteLayerPair, "pcbnew.InteractiveRouter.SelectLayerPair", "", "Route", Scope::Board, ""),
    Row(Action::RouteLayerPairCycle, "pcbnew.Control.layerPairPresetCycle", "", "Layers", Scope::Board, "shift+v"),
    Row(Action::DrawLine, "pcbnew.InteractiveDrawing.line", "", "Place", Scope::Board, "mod+shift+l"),
    Row(Action::DrawRectangle, "pcbnew.InteractiveDrawing.rectangle", "", "Place", Scope::Board, ""),
    Row(Action::DrawCircle, "pcbnew.InteractiveDrawing.circle", "", "Place", Scope::Board, "mod+shift+c"),
    Row(Action::DrawPolygon, "pcbnew.InteractiveDrawing.graphicPolygon", "", "Place", Scope::Board, "mod+shift+p"),
    Row(Action::DrawZone, "pcbnew.InteractiveDrawing.zone", "", "Place", Scope::Board, ""),
    Row(Action::DrawRuleArea, "pcbnew.InteractiveDrawing.ruleArea", "", "Place", Scope::Board, "mod+shift+k"),
    Row(Action::DrawZoneCutout, "pcbnew.InteractiveDrawing.zoneCutout", "", "Place", Scope::Board, "shift+c"),
    Row(Action::DrawSimilarZone, "pcbnew.InteractiveDrawing.similarZone", "", "Place", Scope::Board, "mod+shift+period"),
    Row(Action::DrawText, "pcbnew.InteractiveDrawing.text", "", "Place", Scope::Board, "mod+shift+t"),
    Row(Action::DrawBarcode, "pcbnew.InteractiveDrawing.barcode", "", "Place", Scope::Board, ""),
    Row(Action::DrawReferenceImage, "pcbnew.InteractiveDrawing.placeReferenceImage", "", "Place", Scope::Board, ""),
    Row(Action::ImportGraphics, "pcbnew.InteractiveDrawing.placeImportedGraphics", "", "File", Scope::Board, "mod+shift+f"),
    Row(Action::DrawArc, "pcbnew.InteractiveDrawing.arc", "", "Place", Scope::Board, "mod+shift+a"),
    Row(Action::DrawBezier, "pcbnew.InteractiveDrawing.bezier", "", "Place", Scope::Board, "mod+shift+b"),
    Row(Action::DrawTextBox, "pcbnew.InteractiveDrawing.textbox", "", "Place", Scope::Board, ""),
    Row(Action::DrawTable, "pcbnew.InteractiveDrawing.drawTable", "", "Place", Scope::Board, ""),
    Row(Action::DrawPoint, "pcbnew.InteractiveDrawing.placePoint", "", "Place", Scope::Board, ""),
    Row(Action::DrawCharacteristics, "pcbnew.InteractiveDrawing.placeCharacteristics", "", "Place", Scope::Board, ""),
    Row(Action::DrawStackupTable, "pcbnew.InteractiveDrawing.placeStackup", "", "Place", Scope::Board, ""),
    Row(Action::DrawVia, "pcbnew.InteractiveDrawing.via", "", "Place", Scope::Board, "mod+shift+x"),
    Row(Action::DrawAlignedDimension, "pcbnew.InteractiveDrawing.alignedDimension", "", "Place", Scope::Board, ""),
    Row(Action::DrawOrthogonalDimension, "pcbnew.InteractiveDrawing.orthogonalDimension", "", "Place", Scope::Board, "mod+shift+h"),
    Row(Action::DrawCenterDimension, "pcbnew.InteractiveDrawing.centerDimension", "", "Place", Scope::Board, ""),
    Row(Action::DrawRadialDimension, "pcbnew.InteractiveDrawing.radialDimension", "", "Place", Scope::Board, ""),
    Row(Action::DrawLeader, "pcbnew.InteractiveDrawing.leader", "", "Place", Scope::Board, ""),
    Row(Action::DrawArcPosture, "pcbnew.InteractiveDrawing.arcPosture", "", "Place", Scope::Board, "slash"),
    Row(Action::DrawWidthUp, "pcbnew.InteractiveDrawing.incWidth", "", "Place", Scope::Board, "bracketright"),
    Row(Action::DrawWidthDown, "pcbnew.InteractiveDrawing.decWidth", "", "Place", Scope::Board, "bracketleft"),
    Row(Action::DrawDeleteLastPoint, "pcbnew.InteractiveDrawing.deleteLastPoint", "", "Place", Scope::Board, "backspace"),
    Row(Action::DrawCloseOutline, "pcbnew.InteractiveDrawing.closeOutline", "", "Place", Scope::Board, ""),
    Row(Action::DrawDimensionArrows, "pcbnew.InteractiveDrawing.changeDimensionArrows", "", "Place", Scope::Board, ""),
    Row(Action::RouteModeShove, "pcbnew.InteractiveRouter.ShoveMode", "", "Route", Scope::Board, ""),
    Row(Action::RouteModeWalkaround, "pcbnew.InteractiveRouter.WalkaroundMode", "", "Route", Scope::Board, ""),
    Row(Action::RouteModeHighlight, "pcbnew.InteractiveRouter.HighlightMode", "", "Route", Scope::Board, ""),
    Row(Action::RouteModeCycle, "pcbnew.InteractiveRouter.CycleRouterMode", "", "Route", Scope::Board, "shift+r"),
    Row(Action::RouteSettings, "pcbnew.InteractiveRouter.SettingsDialog", "", "Route", Scope::Board, "mod+shift+comma"),
    Row(Action::LayerNext, "pcbnew.Control.layerNext", "", "Layers", Scope::Board, "plus"),
    Row(Action::LayerPrev, "pcbnew.Control.layerPrev", "", "Layers", Scope::Board, "minus"),
    Row(Action::LayerTop, "pcbnew.Control.layerTop", "", "Layers", Scope::Board, "pageup"),
    Row(Action::LayerBottom, "pcbnew.Control.layerBottom", "", "Layers", Scope::Board, "pagedown"),
    Row(Action::LayerToggle, "pcbnew.Control.layerToggle", "", "Layers", Scope::Board, "v"),
    Row(Action::OpacityUp, "pcbnew.Control.layerAlphaInc", "", "Layers", Scope::Board, "shift+bracketright"),
    Row(Action::OpacityDown, "pcbnew.Control.layerAlphaDec", "", "Layers", Scope::Board, "shift+bracketleft"),
    Row(Action::CycleLayerColors, "kelvin.Shell.layerColors", "Cycle layer colours", "View", Scope::Everywhere, "alt+p"),
    Row(Action::EnterSheet, "eeschema.NavigateTool.enterSheet", "", "Sheets", Scope::Schematic, "enter"),
    Row(Action::LeaveSheet, "eeschema.NavigateTool.leaveSheet", "", "Sheets", Scope::Schematic, "alt+backspace"),
    Row(Action::SheetUp, "eeschema.NavigateTool.up", "", "Sheets", Scope::Schematic, "alt+up"),
    Row(Action::SheetBack, "eeschema.NavigateTool.back", "", "Sheets", Scope::Schematic, "alt+left"),
    Row(Action::SheetForward, "eeschema.NavigateTool.forward", "", "Sheets", Scope::Schematic, "alt+right"),
    Row(Action::SheetPrevious, "eeschema.NavigateTool.previous", "", "Sheets", Scope::Schematic, "pageup"),
    Row(Action::SheetNext, "eeschema.NavigateTool.next", "", "Sheets", Scope::Schematic, "pagedown"),
    Row(Action::AcceptProposal, "kelvin.Agent.accept", "Accept the agent's proposal", "Agent", Scope::Everywhere, "mod+enter"),
    Row(Action::RejectProposal, "kelvin.Agent.reject", "Reject the agent's proposal", "Agent", Scope::Everywhere, "mod+backspace"),
    Row(Action::SwitchKeymap, "kelvin.Shell.keymap", "Switch between Kelvin and KiCad keys", "General", Scope::Everywhere, "alt+k"),
    Row(Action::RunDrc, "pcbnew.DRCTool.runDRC", "", "Inspect", Scope::Everywhere, ""),
    Row(Action::InspectClearance, "pcbnew.InspectionTool.InspectClearance", "", "Inspect", Scope::Board, ""),
    Row(Action::InspectConstraints, "pcbnew.InspectionTool.InspectConstraints", "", "Inspect", Scope::Board, ""),
    Row(Action::DiffFootprint, "pcbnew.InspectionTool.DiffFootprint", "", "Inspect", Scope::Board, ""),
    Row(Action::UpdatePcbFromSchematic, "common.Control.updatePcbFromSchematic", "", "Tools", Scope::Board, ""),
    Row(Action::OpenPreferences, "common.SuiteControl.openPreferences", "", "Preferences", Scope::Everywhere, ""),
    Row(Action::ManageSymbolLibraries, "common.SuiteControl.showSymbolLibTable", "", "Preferences", Scope::Everywhere, ""),
    Row(Action::ManageFootprintLibraries, "common.SuiteControl.showFootprintLibTable", "", "Preferences", Scope::Everywhere, ""),
    Row(Action::ConfigurePaths, "common.SuiteControl.configurePaths", "", "Preferences", Scope::Everywhere, ""),
    Row(Action::BoardStatistics, "pcbnew.InspectionTool.ShowBoardStatistics", "", "Inspect", Scope::Board, ""),
    Row(Action::DiffSymbol, "eeschema.InspectionTool.diffSymbol", "", "Inspect", Scope::Schematic, ""),
    Row(Action::Hotkeys, "common.SuiteControl.listHotKeys", "", "General", Scope::Everywhere, "mod+f1"),
    Row(Action::Measure, "common.Interactive.measureTool", "", "Inspect", Scope::Board, "mod+shift+m"),
    Row(Action::SelectionTool, "common.InteractiveSelection.selectionTool", "", "Select", Scope::Everywhere, ""),
    Row(Action::SelectRect, "common.Interactive.selectSetRect", "", "Select", Scope::Everywhere, ""),
    Row(Action::SelectLasso, "common.Interactive.selectSetLasso", "", "Select", Scope::Everywhere, ""),
    Row(Action::SelectNet, "pcbnew.InteractiveSelection.SelectNet", "", "Select", Scope::Board, ""),
    Row(Action::SelectionFilter, "kelvin.Shell.selectionFilter", "Hide or show the selection filter", "Select", Scope::Everywhere, "alt+f"),
    Row(Action::Move, "pcbnew.InteractiveMove.move", "", "Edit", Scope::Everywhere, "m"),
    Row(Action::HighContrastToggle, "common.Control.highContrastMode", "", "Layers", Scope::Board, ""),
    Row(Action::HighContrastCycle, "common.Control.highContrastModeCycle", "", "Layers", Scope::Board, "h"),
    Row(Action::FlipBoard, "pcbnew.Control.flipBoard", "", "View", Scope::Board, ""),
    Row(Action::BoardSetup, "pcbnew.EditorControl.boardSetup", "", "File", Scope::Board, ""),
    Row(Action::SchematicSetup, "eeschema.EditorControl.schematicSetup", "", "File", Scope::Schematic, ""),
    Row(Action::ProjectManager, "common.Control.showProjectManager", "", "File", Scope::Everywhere, "alt+m"),
    Row(Action::NewProject, "kicad.Control.newProject", "", "File", Scope::Everywhere, "mod+n"),
    Row(Action::OpenProject, "kicad.Control.openProject", "", "File", Scope::Everywhere, "mod+o"),
    Row(Action::CloseProject, "kicad.Control.closeProject", "", "File", Scope::Everywhere, ""),
    Row(Action::OpenDemoProject, "kicad.Control.openDemoProject", "", "File", Scope::Everywhere, ""),
    Row(Action::ArchiveProject, "kicad.Control.archiveProject", "", "File", Scope::Everywhere, ""),
    Row(Action::UnarchiveProject, "kicad.Control.unarchiveProject", "", "File", Scope::Everywhere, ""),
    Row(Action::BrowseProject, "kicad.Control.OpenProjectDirectory", "", "File", Scope::Everywhere, ""),
    Row(Action::EditSchematic, "kicad.Control.editSchematic", "", "File", Scope::Manager, "mod+e"),
    Row(Action::EditPcb, "kicad.Control.editPCB", "", "File", Scope::Manager, "mod+p"),
    Row(Action::ManagerCalculator, "kicad.Control.showCalculator", "", "Tools", Scope::Manager, ""),
    Row(Action::PositionRelative, "pcbnew.PositionRelative.positionRelative", "", "Edit", Scope::Board, ""),
    Row(Action::MoveExact, "pcbnew.InteractiveEdit.moveExact", "", "Edit", Scope::Board, "shift+m"),
    Row(Action::CreateArray, "pcbnew.Array.createArray", "", "Edit", Scope::Board, "mod+t"),
    Row(Action::EditTextAndGraphics, "pcbnew.GlobalEdit.editTextAndGraphics", "", "Edit", Scope::Board, ""),
    Row(Action::DeleteItems, "pcbnew.GlobalEdit.globalDeletions", "", "Edit", Scope::Board, ""),
    Row(Action::SwapLayers, "pcbnew.GlobalEdit.swapLayers", "", "Edit", Scope::Board, ""),
    Row(Action::EditTracksAndVias, "pcbnew.GlobalEdit.editTracksAndVias", "", "Edit", Scope::Board, ""),
    Row(Action::EditTeardrops, "pcbnew.GlobalEdit.editTeardrops", "", "Edit", Scope::Board, ""),
    Row(Action::RemoveUnusedPads, "pcbnew.GlobalEdit.removeUnusedPads", "", "Edit", Scope::Board, ""),
    Row(Action::UpdateFootprints, "pcbnew.GlobalEdit.updateFootprints", "", "Edit", Scope::Board, ""),
    Row(Action::CleanupTracks, "pcbnew.GlobalEdit.cleanupTracksAndVias", "", "Edit", Scope::Board, ""),
    Row(Action::CleanupGraphics, "pcbnew.GlobalEdit.cleanupGraphics", "", "Edit", Scope::Board, ""),
    Row(Action::GeneratorsManager, "pcbnew.Generator.showManager", "", "Edit", Scope::Board, ""),
    Row(Action::FootprintAssociations, "pcbnew.InspectionTool.ShowFootprintAssociations", "", "Inspect", Scope::Board, ""),
    Row(Action::Reannotate, "pcbnew.ReannotateTool.ShowReannotateDialog", "", "Tools", Scope::Board, ""),
    Row(Action::ZoneManager, "pcbnew.Control.zonesManager", "", "Edit", Scope::Board, ""),
    Row(Action::ChangeFootprints, "pcbnew.GlobalEdit.changeFootprints", "", "Edit", Scope::Board, ""),
    Row(Action::OutsetItems, "pcbnew.Convert.outsetItems", "", "Edit", Scope::Board, ""),
    Row(Action::PushPadSettings, "pcbnew.PadTool.PushPadSettings", "", "Edit", Scope::Board, ""),
    Row(Action::ShowSimulator, "eeschema.EditorControl.showSimulator", "", "Tools", Scope::Schematic, ""),
    Row(Action::FootprintProperties, "pcbnew.ModuleEditor.footprintProperties", "", "Edit", Scope::Board, ""),
    Row(Action::FootprintChecker, "pcbnew.ModuleEditor.checkFootprint", "", "Inspect", Scope::Board, ""),
    Row(Action::SymbolFieldsTable, "eeschema.EditorControl.editSymbolFields", "", "Tools", Scope::Schematic, ""),
    Row(Action::Annotate, "eeschema.EditorControl.annotate", "", "Tools", Scope::Schematic, ""),
    Row(Action::UpdateSymbols, "eeschema.InteractiveEdit.updateSymbols", "", "Tools", Scope::Schematic, ""),
    Row(Action::ChangeSymbols, "eeschema.InteractiveEdit.changeSymbols", "", "Tools", Scope::Schematic, ""),
    Row(Action::IncrementAnnotations, "eeschema.EditorControl.incrementAnnotations", "", "Tools", Scope::Schematic, ""),
    Row(Action::GroupProperties, "common.Groups.groupProperties", "Group Properties...", "Edit", Scope::Board, ""),
    Row(Action::EditSymbolLibraryLinks, "eeschema.EditorControl.editSymbolLibraryLinks", "", "Tools", Scope::Schematic, ""),
    Row(Action::AssignNetclass, "eeschema.InteractiveEdit.assignNetclass", "", "Edit", Scope::Schematic, ""),
    Row(Action::FindAndReplace, "common.Interactive.findAndReplace", "", "Edit", Scope::Schematic, "mod+alt+f"),
    Row(Action::ReplaceAndFindNext, "common.Interactive.replaceAndFindNext", "", "Edit", Scope::Schematic, ""),
    Row(Action::FindNext, "common.Interactive.findNext", "", "Edit", Scope::Schematic, "f3"),
    Row(Action::FindPrevious, "common.Interactive.findPrevious", "", "Edit", Scope::Schematic, "shift+f3"),
    Row(Action::ViewGerber, "kicad.Control.viewGerbers", "", "View", Scope::Everywhere, "mod+3"),
    Row(Action::GerbOpenAutodetected, "gerbview.Control.openAutodetected", "", "File", Scope::Gerber, "mod+o"),
    Row(Action::GerbOpenGerber, "gerbview.Control.openGerber", "", "File", Scope::Gerber, ""),
    Row(Action::GerbOpenDrill, "gerbview.Control.openDrillFile", "", "File", Scope::Gerber, ""),
    Row(Action::GerbToggleLayers, "gerbview.Control.toggleLayerManager", "", "View", Scope::Gerber, "alt+l"),
    Row(Action::GerbClearLayer, "gerbview.Control.clearLayer", "", "Layers", Scope::Gerber, ""),
    Row(Action::GerbClearAll, "gerbview.Control.clearAllLayers", "", "Layers", Scope::Gerber, ""),
    Row(Action::GerbReload, "gerbview.Control.reloadAllLayers", "", "Layers", Scope::Gerber, ""),
    Row(Action::GerbHighlightClear, "gerbview.Control.highlightClear", "", "Inspect", Scope::Gerber, "shift+backquote"),
    Row(Action::GerbHighlightNet, "gerbview.Control.highlightNet", "", "Inspect", Scope::Gerber, "backquote"),
    Row(Action::GerbHighlightComponent, "gerbview.Control.highlightComponent", "", "Inspect", Scope::Gerber, ""),
    Row(Action::GerbHighlightAttribute, "gerbview.Control.highlightAttribute", "", "Inspect", Scope::Gerber, ""),
    Row(Action::GerbHighlightDCode, "gerbview.Control.highlightDCode", "", "Inspect", Scope::Gerber, ""),
    Row(Action::GerbLayerNext, "gerbview.Control.layerNext", "", "Layers", Scope::Gerber, "pagedown"),
    Row(Action::GerbLayerPrev, "gerbview.Control.layerPrev", "", "Layers", Scope::Gerber, "pageup"),
    Row(Action::GerbMoveUp, "gerbview.Control.moveLayerUp", "", "Layers", Scope::Gerber, "plus"),
    Row(Action::GerbMoveDown, "gerbview.Control.moveLayerDown", "", "Layers", Scope::Gerber, "minus"),
    Row(Action::GerbNegative, "gerbview.Control.negativeObjectDisplay", "", "View", Scope::Gerber, ""),
    Row(Action::GerbSortX2, "kelvin.Gerber.sortX2", "Sort Layers if X2 Mode", "Layers", Scope::Gerber, ""),
    Row(Action::GerbSortExtension, "kelvin.Gerber.sortExtension", "Sort Layers by File Extension", "Layers", Scope::Gerber, ""),
    Row(Action::GerbMeasure, "common.Interactive.measureTool", "", "Inspect", Scope::Gerber, "mod+shift+m"),
    Row(Action::GerbShowDCodes, "gerbview.Inspection.showDCodes", "", "Inspect", Scope::Gerber, ""),
    Row(Action::GerbExportToPcbnew, "gerbview.Control.exportToPcbnew", "", "File", Scope::Gerber, ""),
    Row(Action::GerbForceOpacity, "gerbview.Control.toggleForceOpacityMode", "", "View", Scope::Gerber, ""),
    Row(Action::GerbXor, "gerbview.Control.toggleXORMode", "", "View", Scope::Gerber, ""),
    Row(Action::GerbOpenJob, "gerbview.Control.openJobFile", "", "File", Scope::Gerber, ""),
    Row(Action::GerbOpenZip, "gerbview.Control.openZipFile", "", "File", Scope::Gerber, ""),
    Row(Action::GerbShowSource, "gerbview.Inspection.showSource", "", "Inspect", Scope::Gerber, ""),
    Row(Action::GerbSketchLines, "gerbview.Control.linesDisplayOutlines", "", "View", Scope::Gerber, "l"),
    Row(Action::GerbSketchFlashed, "gerbview.Control.flashedDisplayOutlines", "", "View", Scope::Gerber, "f"),
    Row(Action::GerbSketchPolygons, "gerbview.Control.polygonsDisplayOutlines", "", "View", Scope::Gerber, "p"),
    Row(Action::GerbDcodeDisplay, "gerbview.Control.dcodeDisplay", "", "View", Scope::Gerber, "d"),
    Row(Action::GerbFlipView, "gerbview.Control.flipGerberView", "", "View", Scope::Gerber, ""),
    Row(Action::GerbPageLimits, "kelvin.Gerber.pageLimits", "Show Page Limits", "View", Scope::Gerber, ""),
    Row(Action::GerbBorderTitleBlock, "kelvin.Gerber.borderAndTitleBlock", "Show Border and Title Block", "View", Scope::Gerber, ""),
    Row(Action::GerbPageFull, "kelvin.Gerber.pageSizeFull", "Page Size: Full Size", "View", Scope::Gerber, ""),
    Row(Action::GerbPageA4, "kelvin.Gerber.pageSizeA4", "Page Size: A4", "View", Scope::Gerber, ""),
    Row(Action::GerbPageA3, "kelvin.Gerber.pageSizeA3", "Page Size: A3", "View", Scope::Gerber, ""),
    Row(Action::GerbPageA2, "kelvin.Gerber.pageSizeA2", "Page Size: A2", "View", Scope::Gerber, ""),
    Row(Action::GerbPageA, "kelvin.Gerber.pageSizeA", "Page Size: A", "View", Scope::Gerber, ""),
    Row(Action::GerbPageB, "kelvin.Gerber.pageSizeB", "Page Size: B", "View", Scope::Gerber, ""),
    Row(Action::GerbPageC, "kelvin.Gerber.pageSizeC", "Page Size: C", "View", Scope::Gerber, ""),
    Row(Action::GerbZoomPage, "kelvin.Gerber.zoomPage", "Zoom to Page", "View", Scope::Gerber, ""),
    Row(Action::DsInspector, "plEditor.EditorControl.ShowInspector", "", "View", Scope::DrawingSheet, ""),
    Row(Action::DsPreviewSettings, "plEditor.EditorControl.PreviewSettings", "", "View", Scope::DrawingSheet, ""),
    Row(Action::DsNormalMode, "plEditor.EditorControl.LayoutNormalMode", "", "View", Scope::DrawingSheet, ""),
    Row(Action::DsEditMode, "plEditor.EditorControl.LayoutEditMode", "", "View", Scope::DrawingSheet, ""),
    Row(Action::DsAppend, "plEditor.InteractiveEdit.appendWorksheet", "", "File", Scope::DrawingSheet, ""),
    Row(Action::DsDrawLine, "plEditor.InteractiveDrawing.drawLine", "", "Place", Scope::DrawingSheet, ""),
    Row(Action::DsDrawRectangle, "plEditor.InteractiveDrawing.drawRectangle", "", "Place", Scope::DrawingSheet, ""),
    Row(Action::DsPlaceText, "plEditor.InteractiveDrawing.placeText", "", "Place", Scope::DrawingSheet, ""),
    Row(Action::DsPlaceImage, "plEditor.InteractiveDrawing.placeImage", "", "Place", Scope::DrawingSheet, ""),
    Row(Action::DsMove, "plEditor.InteractiveMove.move", "", "Edit", Scope::DrawingSheet, "m"),
    Row(Action::ShowCalculator, "common.Control.showCalculatorTools", "", "General", Scope::Everywhere, ""),
    Row(Action::View3d, "common.Control.show3DViewer", "", "View", Scope::Everywhere, "alt+3"),
    Row(Action::V3dReload, "3DViewer.Control.reloadBoard", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dViewFront, "3DViewer.Control.viewFront", "", "3D", Scope::Viewer3d, "y"),
    Row(Action::V3dViewBack, "3DViewer.Control.viewBack", "", "3D", Scope::Viewer3d, "shift+y"),
    Row(Action::V3dViewLeft, "3DViewer.Control.viewLeft", "", "3D", Scope::Viewer3d, "shift+x"),
    Row(Action::V3dViewRight, "3DViewer.Control.viewRight", "", "3D", Scope::Viewer3d, "x"),
    Row(Action::V3dViewTop, "3DViewer.Control.viewTop", "", "3D", Scope::Viewer3d, "z"),
    Row(Action::V3dViewBottom, "3DViewer.Control.viewBottom", "", "3D", Scope::Viewer3d, "shift+z"),
    Row(Action::V3dFlip, "3DViewer.Control.flipView", "", "3D", Scope::Viewer3d, "f"),
    Row(Action::V3dHome, "3DViewer.Control.homeView", "", "3D", Scope::Viewer3d, "home"),
    Row(Action::V3dPivot, "3DViewer.Control.pivotCenter", "", "3D", Scope::Viewer3d, "space"),
    Row(Action::V3dRotateXcw, "3DViewer.Control.rotateXclockwise", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dRotateXccw, "3DViewer.Control.rotateXcounterclockwise", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dRotateYcw, "3DViewer.Control.rotateYclockwise", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dRotateYccw, "3DViewer.Control.rotateYcounterclockwise", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dRotateZcw, "3DViewer.Control.rotateZclockwise", "", "3D", Scope::Viewer3d, "shift+r"),
    Row(Action::V3dRotateZccw, "3DViewer.Control.rotateZcounterclockwise", "", "3D", Scope::Viewer3d, "r"),
    Row(Action::V3dMoveLeft, "3DViewer.Control.moveLeft", "", "3D", Scope::Viewer3d, "left"),
    Row(Action::V3dMoveRight, "3DViewer.Control.moveRight", "", "3D", Scope::Viewer3d, "right"),
    Row(Action::V3dMoveUp, "3DViewer.Control.moveUp", "", "3D", Scope::Viewer3d, "up"),
    Row(Action::V3dMoveDown, "3DViewer.Control.moveDown", "", "3D", Scope::Viewer3d, "down"),
    Row(Action::V3dToggleOrtho, "3DViewer.Control.toggleOrtho", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dToggleRaytracing, "3DViewer.Control.toggleRaytacing", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dExportImage, "3DViewer.Control.exportImage", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dCopyToClipboard, "3DViewer.Control.copyToClipboard", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dZoomInCenter, "common.Control.zoomInCenter", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dZoomOutCenter, "common.Control.zoomOutCenter", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dZoomRedraw, "common.Control.zoomRedraw", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dNoGrid, "3DViewer.Control.noGrid", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dGrid10mm, "3DViewer.Control.show10mmGrid", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dGrid5mm, "3DViewer.Control.show5mmGrid", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dGrid2p5mm, "3DViewer.Control.show2_5mmGrid", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dGrid1mm, "3DViewer.Control.show1mmGrid", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dMaterialNormal, "3DViewer.Control.materialNormal", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dMaterialDiffuse, "3DViewer.Control.materialDiffuse", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dMaterialCad, "3DViewer.Control.materialCAD", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dShowTht, "3DViewer.Control.attributesTHT", "", "3D", Scope::Viewer3d, "t"),
    Row(Action::V3dShowSmd, "3DViewer.Control.attributesSMD", "", "3D", Scope::Viewer3d, "s"),
    Row(Action::V3dShowVirtual, "3DViewer.Control.attributesOther", "", "3D", Scope::Viewer3d, "v"),
    Row(Action::V3dShowNotInPosFile, "3DViewer.Control.attribute_not_in_posfile", "", "3D", Scope::Viewer3d, "p"),
    Row(Action::V3dShowDnp, "3DViewer.Control.attribute_dnp", "", "3D", Scope::Viewer3d, "d"),
    Row(Action::V3dShowBboxes, "3DViewer.Control.showBoundingBoxes", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dShowNavigator, "3DViewer.Control.showNavigator", "", "3D", Scope::Viewer3d, ""),
    Row(Action::V3dShowLayersManager, "3DViewer.Control.showLayersManager", "", "3D", Scope::Viewer3d, ""),
    Row(Action::ExportIdf, "pcbnew.EditorControl.exportIDF", "", "Export", Scope::Board, ""),
    Row(Action::ExportHyperlynx, "pcbnew.EditorControl.exportHyperlynx", "", "Export", Scope::Board, ""),
    Row(Action::ExportVrml, "pcbnew.EditorControl.exportVRML", "", "Export", Scope::Board, ""),
    Row(Action::Plot, "common.Control.plot", "", "File", Scope::Everywhere, ""),
    Row(Action::GenerateBom, "eeschema.EditorControl.generateBOM", "", "Tools", Scope::Schematic, ""),
    Row(Action::ImportNonKicadSchematic, "eeschema.EditorControl.importNonKicadSchematic", "", "File", Scope::Schematic, ""),
    Row(Action::SchShowHiddenPins, "eeschema.EditorControl.showHiddenPins", "", "View", Scope::Schematic, ""),
    Row(Action::SchShowHiddenFields, "eeschema.EditorControl.showHiddenFields", "", "View", Scope::Schematic, ""),
    Row(Action::SchShowDirectiveLabels, "eeschema.EditorControl.showDirectiveLabels", "", "View", Scope::Schematic, ""),
    Row(Action::SchShowErcWarnings, "eeschema.EditorControl.showERCWarnings", "", "View", Scope::Schematic, ""),
    Row(Action::SchShowErcErrors, "eeschema.EditorControl.showERCErrors", "", "View", Scope::Schematic, ""),
    Row(Action::SchShowErcExclusions, "eeschema.EditorControl.showERCExclusions", "", "View", Scope::Schematic, ""),
    Row(Action::SchShowPinAltIcons, "eeschema.EditorControl.togglePinAltIcons", "", "View", Scope::Schematic, ""),
    Row(Action::SchShowOpVoltages, "eeschema.EditorControl.showOperatingPointVoltages", "", "View", Scope::Schematic, ""),
    Row(Action::SchShowOpCurrents, "eeschema.EditorControl.showOperatingPointCurrents", "", "View", Scope::Schematic, ""),
    Row(Action::SchMarkSimExclusions, "eeschema.EditorControl.markSimExclusions", "", "View", Scope::Schematic, ""),
    Row(Action::DrcRuleEditor, "pcbnew.DRETool.drcRuleEditor", "", "Inspect", Scope::Board, ""),
    Row(Action::VersionControl, "kelvin.Shell.versionControl", "Version control", "File", Scope::Everywhere, ""),
    Row(Action::LocalHistory, "kicad.Control.showLocalHistory", "", "File", Scope::Everywhere, ""),
    Row(Action::RestoreLocalHistory, "kicad.Control.restoreLocalHistory", "", "File", Scope::Everywhere, ""),
    Row(Action::FootprintEditor, "common.Control.showFootprintEditor", "", "View", Scope::Everywhere, ""),
    Row(Action::SymbolEditor, "common.Control.showSymbolEditor", "", "View", Scope::Everywhere, ""),
    Row(Action::EditLibFpInFpEditor, "pcbnew.EditorControl.EditLibFpInFpEditor", "", "Edit", Scope::Board, ""),
    Row(Action::EditLibSymbol, "eeschema.EditorControl.editLibSymbolWithSymbolEditor", "", "Edit", Scope::Schematic, "mod+shift+e"),
    Row(Action::PlacePin, "eeschema.SymbolDrawing.placeSymbolPin", "", "Draw", Scope::Symbol, "p"),
    Row(Action::SymbolPreviousUnit, "eeschema.EditorControl.previousUnit", "", "View", Scope::Symbol, ""),
    Row(Action::SymbolNextUnit, "eeschema.EditorControl.nextUnit", "", "View", Scope::Symbol, ""),
    Row(Action::SymbolShowElectricalTypes, "eeschema.SymbolLibraryControl.showElectricalTypes", "", "View", Scope::Symbol, ""),
    Row(Action::SymbolShowPinNumbers, "eeschema.SymbolLibraryControl.showPinNumbers", "", "View", Scope::Symbol, ""),
    Row(Action::SymbolPreviousSymbol, "eeschema.SymbolLibraryControl.previousSymbol", "", "View", Scope::Symbol, ""),
    Row(Action::SymbolNextSymbol, "eeschema.SymbolLibraryControl.nextSymbol", "", "View", Scope::Symbol, ""),
    Row(Action::SymbolPinTable, "eeschema.InteractiveEdit.pinTable", "", "Edit", Scope::Symbol, ""),
    Row(Action::SymbolExportView, "eeschema.SymbolLibraryControl.exportSymbolView", "", "File", Scope::Symbol, ""),
    Row(Action::SymbolSyncedPins, "eeschema.SymbolLibraryControl.toggleSyncedPinsMode", "", "Edit", Scope::Symbol, ""),
    Row(Action::SymbolRectangle, "eeschema.InteractiveDrawing.drawRectangle", "", "Draw", Scope::Schematic, ""),
    Row(Action::SymbolCircle, "eeschema.InteractiveDrawing.drawCircle", "", "Draw", Scope::Schematic, ""),
    Row(Action::SymbolArc, "eeschema.InteractiveDrawing.drawArc", "", "Draw", Scope::Schematic, ""),
    Row(Action::SymbolLines, "eeschema.SymbolDrawing.drawSymbolLines", "", "Draw", Scope::Symbol, ""),
    Row(Action::PlaceText, "eeschema.SymbolDrawing.placeSymbolText", "", "Draw", Scope::Symbol, ""),
    Row(Action::Rotate, "eeschema.InteractiveEdit.rotateCCW", "", "Edit", Scope::Schematic, "r"),
    Row(Action::RotateCw, "eeschema.InteractiveEdit.rotateCW", "", "Edit", Scope::Schematic, "shift+r"),
    Row(Action::MirrorH, "eeschema.InteractiveEdit.mirrorH", "", "Edit", Scope::Schematic, "x"),
    Row(Action::MirrorV, "eeschema.InteractiveEdit.mirrorV", "", "Edit", Scope::Schematic, "y"),
    Row(Action::DrawWires, "eeschema.InteractiveDrawingLineWireBus.drawWires", "", "Draw", Scope::Sheet, "w"),
    Row(Action::DrawBuses, "eeschema.InteractiveDrawingLineWireBus.drawBuses", "", "Draw", Scope::Sheet, "b"),
    Row(Action::DrawGraphicLines, "eeschema.InteractiveDrawingLineWireBus.drawLines", "", "Draw", Scope::Sheet, "i"),
    Row(Action::PlaceJunction, "eeschema.InteractiveDrawing.placeJunction", "", "Draw", Scope::Sheet, "j"),
    Row(Action::PlaceNoConnect, "eeschema.InteractiveDrawing.placeNoConnect", "", "Draw", Scope::Sheet, "q"),
    Row(Action::PlaceLabel, "eeschema.InteractiveDrawing.placeLabel", "", "Draw", Scope::Sheet, "l"),
    Row(Action::PlaceGlobalLabel, "eeschema.InteractiveDrawing.placeGlobalLabel", "", "Draw", Scope::Sheet, "mod+l"),
    Row(Action::PlaceHierLabel, "eeschema.InteractiveDrawing.placeHierarchicalLabel", "", "Draw", Scope::Sheet, "h"),
    Row(Action::PlaceSymbol, "eeschema.InteractiveDrawing.placeSymbol", "", "Draw", Scope::Sheet, "a"),
    Row(Action::PlacePower, "eeschema.InteractiveDrawing.placePowerSymbol", "", "Draw", Scope::Sheet, "p"),
    Row(Action::PlaceSchText, "eeschema.InteractiveDrawing.placeSchematicText", "", "Draw", Scope::Sheet, "t"),
    Row(Action::DrawSheet, "eeschema.InteractiveDrawing.drawSheet", "", "Draw", Scope::Sheet, "s"),
    Row(Action::PlaceBusEntry, "eeschema.InteractiveDrawing.placeBusWireEntry", "", "Draw", Scope::Sheet, "z"),
    Row(Action::PlaceNextUnit, "eeschema.InteractiveDrawing.placeNextSymbolUnit", "", "Place", Scope::Sheet, ""),
    Row(Action::PlaceSheetPin, "eeschema.InteractiveDrawing.placeSheetPin", "", "Place", Scope::Sheet, ""),
    Row(Action::DrawBezier, "eeschema.InteractiveDrawing.drawBezier", "", "Draw", Scope::Sheet, ""),
    Row(Action::DrawTextBox, "eeschema.InteractiveDrawing.drawTextBox", "", "Draw", Scope::Sheet, ""),
    Row(Action::DrawTable, "eeschema.InteractiveDrawing.drawTable", "", "Draw", Scope::Sheet, ""),
    Row(Action::DrawRuleArea, "eeschema.InteractiveDrawing.drawRuleArea", "", "Draw", Scope::Sheet, ""),
    Row(Action::PlaceImage, "eeschema.InteractiveDrawing.placeImage", "", "Place", Scope::Sheet, ""),
    Row(Action::PlaceClassLabel, "eeschema.InteractiveDrawing.placeClassLabel", "", "Place", Scope::Sheet, ""),
    Row(Action::PlaceDesignBlock, "eeschema.InteractiveDrawing.placeDesignBlock", "", "Place", Scope::Sheet, "shift+b"),
    Row(Action::DrawSheetFromBlock, "eeschema.InteractiveDrawing.drawSheetFromDesignBlock", "", "Draw", Scope::Sheet, ""),
    Row(Action::UnfoldBus, "eeschema.InteractiveDrawingLineWireBus.unfoldBus", "", "Draw", Scope::Sheet, "c"),
    Row(Action::DragKeep, "eeschema.InteractiveMove.drag", "", "Edit", Scope::Sheet, "g"),
    Row(Action::SheetUndoSegment, "eeschema.InteractiveDrawingLineWireBus.undoLastSegment", "", "Draw", Scope::Sheet, "backspace"),
    Row(Action::LineModeFree, "eeschema.EditorControl.lineModeFree", "", "Draw", Scope::Sheet, ""),
    Row(Action::LineMode90, "eeschema.EditorControl.lineModeOrthonal", "", "Draw", Scope::Sheet, ""),
    Row(Action::LineMode45, "eeschema.EditorControl.lineMode45", "", "Draw", Scope::Sheet, ""),
    Row(Action::LineModeNext, "eeschema.EditorControl.lineModeNext", "", "Draw", Scope::Sheet, "shift+space"),
    Row(Action::SheetDeleteLastPoint, "eeschema.InteractiveDrawing.deleteLastPoint", "", "Draw", Scope::Sheet, ""),
    Row(Action::SheetCloseOutline, "eeschema.InteractiveDrawing.closeOutline", "", "Draw", Scope::Sheet, ""),
    Row(Action::AnnotateAuto, "eeschema.EditorControl.annotateAutomatically", "", "Place", Scope::Sheet, ""),
    Row(Action::SimProbe, "eeschema.Simulation.probe", "", "Tools", Scope::Sheet, ""),
    Row(Action::SimTune, "eeschema.Simulation.tune", "", "Tools", Scope::Sheet, ""),
    Row(Action::SheetPosture, "eeschema.InteractiveDrawingLineWireBus.switchPosture", "", "Draw", Scope::Sheet, "slash"),
    Row(Action::GroupEnter, "common.Interactive.groupEnter", "", "Edit", Scope::Schematic, ""),
    Row(Action::GroupLeave, "common.Interactive.groupLeave", "", "Edit", Scope::Schematic, ""),
];

fn command_of(id: &str) -> Option<&'static str> {
    kelvin_engine::core::COMMANDS.iter().find(|def| def.kicad_actions.contains(&id)).map(|def| def.name)
}

pub fn command_scope(def: &kelvin_engine::core::CommandDef) -> Scope {
    let all = |app: &str| !def.kicad_actions.is_empty() && def.kicad_actions.iter().all(|id| id.starts_with(app));
    if all("pcbnew.") {
        Scope::Board
    } else if all("eeschema.") {
        Scope::Schematic
    } else {
        Scope::Everywhere
    }
}

pub fn kicad_chord(code: i32) -> Option<String> {
    if code <= 0 {
        return None;
    }
    let key = code & !MD_MODIFIER_MASK;
    let name = match key {
        WXK_BACK => "backspace".to_owned(),
        WXK_TAB => "tab".to_owned(),
        WXK_RETURN | WXK_NUMPAD_ENTER => "enter".to_owned(),
        WXK_ESCAPE => "escape".to_owned(),
        WXK_SPACE => "space".to_owned(),
        WXK_DELETE => "delete".to_owned(),
        WXK_END => "end".to_owned(),
        WXK_HOME => "home".to_owned(),
        WXK_LEFT => "left".to_owned(),
        WXK_UP => "up".to_owned(),
        WXK_RIGHT => "right".to_owned(),
        WXK_DOWN => "down".to_owned(),
        WXK_INSERT => "insert".to_owned(),
        WXK_PAGEUP => "pageup".to_owned(),
        WXK_PAGEDOWN => "pagedown".to_owned(),
        WXK_F1..=WXK_F24 => format!("f{}", key - WXK_F1 + 1),
        _ => match u8::try_from(key).ok().map(char::from)? {
            c if c.is_ascii_alphanumeric() => c.to_ascii_lowercase().to_string(),
            '+' => "plus".to_owned(),
            '-' => "minus".to_owned(),
            '=' => "equal".to_owned(),
            ',' => "comma".to_owned(),
            '.' => "period".to_owned(),
            '/' => "slash".to_owned(),
            '\\' => "backslash".to_owned(),
            '`' => "backquote".to_owned(),
            ';' => "semicolon".to_owned(),
            '\'' => "quote".to_owned(),
            '[' => "bracketleft".to_owned(),
            ']' => "bracketright".to_owned(),
            '{' => "shift+bracketleft".to_owned(),
            '}' => "shift+bracketright".to_owned(),
            '~' => "shift+backquote".to_owned(),
            _ => return None,
        },
    };
    let mut chord = String::new();
    for (bit, word) in [(MD_CTRL, "mod+"), (MD_ALT, "alt+"), (MD_SHIFT, "shift+")] {
        if code & bit != 0 && !name.starts_with(word) {
            chord.push_str(word);
        }
    }
    chord.push_str(&name);
    Some(chord)
}

fn kicad_hotkeys() -> HashMap<&'static str, (i32, i32)> {
    let mut bound = default_bindings();
    if let Some(dir) = user_settings_dir() {
        read_hot_key_config_into_actions(&dir.join("user.hotkeys"), &mut bound);
    }
    let store = HotkeyStore::init(bound, false);
    let mut keys = HashMap::new();
    for hotkey in store.get_sections().iter().flat_map(|section| &section.hot_keys) {
        if let Some(&index) = hotkey.actions.first() {
            keys.insert(store.actions[index].action.name, (hotkey.edit_keycode, hotkey.edit_keycode_alt));
        }
    }
    keys
}

pub fn kicad_caps(name: &str) -> Vec<String> {
    let platform = KeyPlatform::current();
    let Some(chord) = find_action(name).and_then(|a| kicad_chord(a.get_default_hot_key())) else { return Vec::new() };
    Keybind::new(&chord).chords_on(platform).first().map(|c| c.keycaps_on(platform)).unwrap_or_default()
}

pub struct Keymap {
    pub preset: Preset,
    pub binds: Vec<Binding>,
}

impl Keymap {
    pub fn new(preset: Preset) -> Keymap {
        let kicad = (preset == Preset::KiCad).then(kicad_hotkeys);
        let binds = ROWS
            .iter()
            .map(|&Row(action, id, label, group, scope, spec)| {
                let kicad_action = find_action(id);
                let name = kicad_action.map(|a| a.get_friendly_name()).filter(|n| !n.is_empty()).unwrap_or(label).to_owned();
                let mut keys = Keybind::new(spec);
                if action == Action::Delete {
                    keys = keys.on(KeyPlatform::Mac, "backspace");
                }
                if let (Some(kicad), Some(_)) = (&kicad, kicad_action) {
                    let (primary, alternate) = kicad.get(id).copied().unwrap_or_default();
                    let chords: Vec<String> = [primary, alternate].into_iter().filter_map(kicad_chord).collect();
                    let spec = if chords.is_empty() { "none".to_owned() } else { chords.join(", ") };
                    keys = Keybind::new(&spec);
                }
                Binding { action, id, command: command_of(id), name, group, scope, keys }
            })
            .collect();
        Keymap { preset, binds }
    }

    pub fn binding(&self, action: Action) -> &Binding {
        self.binds.iter().find(|b| b.action == action).expect("every action has a row")
    }

    pub fn caps(&self, action: Action) -> Vec<String> {
        let platform = KeyPlatform::current();
        self.binding(action).keys.chords_on(platform).first().map(|c| c.keycaps_on(platform)).unwrap_or_default()
    }

    pub fn action(&self, ev: &KeyEvent, tx: &Tx, area: Area) -> Option<Action> {
        let hits = || self.binds.iter().filter(|b| b.scope.applies(area) && b.keys.matches_tx(ev, tx));
        hits().find(|b| b.scope != Scope::Everywhere).or_else(|| hits().next()).map(|b| b.action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kicad_key_codes_become_chords() {
        assert_eq!(kicad_chord(MD_CTRL + 'Z' as i32).as_deref(), Some("mod+z"));
        assert_eq!(kicad_chord(MD_ALT + WXK_LEFT).as_deref(), Some("alt+left"));
        assert_eq!(kicad_chord(WXK_F1).as_deref(), Some("f1"));
        assert_eq!(kicad_chord('}' as i32).as_deref(), Some("shift+bracketright"));
        assert_eq!(kicad_chord('`' as i32).as_deref(), Some("backquote"));
        assert_eq!(kicad_chord(0), None);
    }

    #[test]
    fn every_kicad_row_names_a_kicad_action() {
        for Row(_, id, label, ..) in ROWS {
            let kelvin = id.starts_with("kelvin.");
            let action = find_action(id);
            let named = action.is_some_and(|a| !a.get_friendly_name().is_empty());
            assert!(kelvin || action.is_some(), "{id}");
            assert!(if kelvin || !named { !label.is_empty() } else { label.is_empty() }, "{id}");
        }
        Keymap::new(Preset::KiCad);
    }

    #[test]
    fn no_two_rows_of_one_view_share_a_key() {
        use kelvin_engine::action::ActionScope;
        const DOUBLE_BOUND: [[&str; 2]; 4] = [
            ["pcbnew.Control.layerToggle", "pcbnew.InteractiveRouter.PlaceVia"],
            ["pcbnew.InteractiveRouter.ContinueFromEnd", "pcbnew.PadTool.explodePad"],
            ["pcbnew.InteractiveRouter.ContinueFromEnd", "pcbnew.PadTool.recombinePad"],
            ["pcbnew.PadTool.explodePad", "pcbnew.PadTool.recombinePad"],
        ];
        for preset in [Preset::Kelvin, Preset::KiCad] {
            let keymap = Keymap::new(preset);
            for platform in [KeyPlatform::Windows, KeyPlatform::Mac] {
                for area in [Area::Board, Area::Schematic, Area::Symbol, Area::Manager, Area::Gerber, Area::DrawingSheet, Area::Viewer3d] {
                    let shown: Vec<&Binding> = keymap.binds.iter().filter(|b| b.scope.applies(area)).collect();
                    for (i, a) in shown.iter().enumerate() {
                        for b in &shown[i + 1..] {
                            let tool = |x: &Binding| ROWS.iter().find(|r| r.0 == x.action).and_then(|r| find_action(r.1)).map(|k| (k.scope, k.get_tool_name()));
                            if let (Some((ActionScope::Context, ta)), Some((ActionScope::Context, tb))) = (tool(a), tool(b))
                                && ta != tb
                            {
                                continue;
                            }
                            if DOUBLE_BOUND.iter().any(|pair| pair.contains(&a.id) && pair.contains(&b.id)) {
                                continue;
                            }
                            if (a.scope == Scope::Everywhere) != (b.scope == Scope::Everywhere) {
                                continue;
                            }
                            for chord in a.keys.chords_on(platform) {
                                let clash = b.keys.chords_on(platform).iter().any(|other| other.to_string() == chord.to_string());
                                assert!(!clash, "{} and {} share {chord} ({preset:?}, {platform:?}, {area:?})", a.name, b.name);
                            }
                        }
                    }
                }
            }
        }
    }
}
