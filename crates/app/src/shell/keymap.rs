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
    SchShowHiddenPins,
    SchShowHiddenFields,
    SchShowDirectiveLabels,
    SchShowErcWarnings,
    SchShowErcErrors,
    SchShowErcExclusions,
    SchShowPinAltIcons,
    DrcRuleEditor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    Everywhere,
    Board,
    Schematic,
    Gerber,
    DrawingSheet,
    Viewer3d,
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
    /// The engine command that the action runs, if any.
    pub command: Option<&'static str>,
    pub name: String,
    pub group: &'static str,
    pub scope: Scope,
    pub keys: Keybind,
}

/// One action with a handler: its KiCad action name or `kelvin.` name, its label when KiCad has none, its group, its
/// scope, and its key in the Kelvin preset.
struct Row(Action, &'static str, &'static str, &'static str, Scope, &'static str);

const ROWS: &[Row] = &[
    Row(Action::Palette, "kelvin.Shell.palette", "Search or run a command", "General", Scope::Everywhere, "mod+k"),
    Row(Action::Find, "common.Interactive.find", "", "General", Scope::Everywhere, "mod+f"),
    Row(Action::TogglePanels, "kelvin.Shell.panels", "Hide or show all panels", "View", Scope::Everywhere, "mod+backslash"),
    Row(Action::ToggleLayers, "pcbnew.Control.showLayersManager", "", "View", Scope::Board, "alt+l"),
    Row(Action::ToggleInspector, "common.Control.showProperties", "", "View", Scope::Everywhere, "alt+i"),
    Row(Action::ToggleChecks, "kelvin.Shell.checks", "Hide or show Checks", "View", Scope::Everywhere, "alt+c"),
    Row(Action::RunErc, "eeschema.InspectionTool.runERC", "", "Inspect", Scope::Everywhere, ""),
    Row(Action::HighlightNet, "pcbnew.EditorControl.highlightNet", "", "Inspect", Scope::Board, "backquote"),
    Row(Action::ClearHighlight, "pcbnew.EditorControl.clearHighlight", "", "Inspect", Scope::Board, "shift+backquote"),
    Row(Action::ToggleHierarchy, "eeschema.EditorTool.showHierarchy", "", "View", Scope::Schematic, "alt+h"),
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
    Row(Action::SchShowHiddenPins, "eeschema.EditorControl.showHiddenPins", "", "View", Scope::Schematic, ""),
    Row(Action::SchShowHiddenFields, "eeschema.EditorControl.showHiddenFields", "", "View", Scope::Schematic, ""),
    Row(Action::SchShowDirectiveLabels, "eeschema.EditorControl.showDirectiveLabels", "", "View", Scope::Schematic, ""),
    Row(Action::SchShowErcWarnings, "eeschema.EditorControl.showERCWarnings", "", "View", Scope::Schematic, ""),
    Row(Action::SchShowErcErrors, "eeschema.EditorControl.showERCErrors", "", "View", Scope::Schematic, ""),
    Row(Action::SchShowErcExclusions, "eeschema.EditorControl.showERCExclusions", "", "View", Scope::Schematic, ""),
    Row(Action::SchShowPinAltIcons, "eeschema.EditorControl.togglePinAltIcons", "", "View", Scope::Schematic, ""),
    Row(Action::DrcRuleEditor, "pcbnew.DRETool.drcRuleEditor", "", "Inspect", Scope::Board, ""),
];

/// The engine command that a KiCad action runs, from the `kicad_actions` of the command registry.
fn command_of(id: &str) -> Option<&'static str> {
    kelvin_engine::core::COMMANDS.iter().find(|def| def.kicad_actions.contains(&id)).map(|def| def.name)
}

/// A KiCad key code (`wxKeyCode` with the `MD_` modifier bits) as a Rune chord, or `None` for a key Rune has no name
/// for. KiCad's Ctrl is Cmd on macOS, as Rune's `mod` is.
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

/// KiCad's hotkeys by action name: the defaults, then the user's `user.hotkeys`, as `HotkeyStore` holds them.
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
                Binding { action, command: command_of(id), name, group, scope, keys }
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

    pub fn action(&self, ev: &KeyEvent, tx: &Tx, view: Scope) -> Option<Action> {
        self.binds
            .iter()
            .filter(|b| b.scope == Scope::Everywhere || b.scope == view)
            .find(|b| b.keys.matches_tx(ev, tx))
            .map(|b| b.action)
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
            let named = find_action(id).is_some_and(|a| !a.get_friendly_name().is_empty());
            assert!(if id.starts_with("kelvin.") { !label.is_empty() } else { named && label.is_empty() }, "{id}");
        }
        Keymap::new(Preset::KiCad);
    }
}
