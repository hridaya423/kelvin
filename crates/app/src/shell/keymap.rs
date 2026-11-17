use rune::{KeyEvent, KeyPlatform, Keybind, Tx};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Palette,
    TogglePanels,
    ToggleLayers,
    ToggleInspector,
    ToggleChecks,
    ViewBoard,
    ViewSchematic,
    Select,
    Route,
    RouteDiffPair,
    PlaceFootprint,
    Measure,
    DrawWire,
    PlaceSymbol,
    PlaceLabel,
    PlacePower,
    PlaceNoConnect,
    Move,
    Rotate,
    RotateCw,
    Flip,
    Properties,
    Delete,
    ToggleLock,
    Undo,
    Redo,
    Save,
    ZoomFit,
    ZoomIn,
    ZoomOut,
    HighContrast,
    ToggleUnits,
    GridNext,
    GridPrev,
    HighlightNet,
    LayerNext,
    LayerPrev,
    LayerTop,
    LayerBottom,
    LayerToggle,
    OpacityUp,
    OpacityDown,
    CycleLayerColors,
    RunChecks,
    NextViolation,
    PrevViolation,
    AcceptProposal,
    RejectProposal,
    SwitchKeymap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    Everywhere,
    Board,
    Schematic,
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
    pub name: &'static str,
    pub group: &'static str,
    pub scope: Scope,
    pub keys: Keybind,
}

struct Row(Action, &'static str, &'static str, Scope, &'static str);

const ROWS: &[Row] = &[
    Row(Action::Palette, "Search or run a command", "General", Scope::Everywhere, "mod+k"),
    Row(Action::TogglePanels, "Hide or show all panels", "View", Scope::Everywhere, "mod+backslash"),
    Row(Action::ToggleLayers, "Hide or show the Layers panel", "View", Scope::Board, "alt+l"),
    Row(Action::ToggleInspector, "Hide or show the Inspector", "View", Scope::Everywhere, "alt+i"),
    Row(Action::ToggleChecks, "Hide or show Checks", "View", Scope::Board, "alt+c"),
    Row(Action::ViewBoard, "Show the board", "View", Scope::Everywhere, "mod+1"),
    Row(Action::ViewSchematic, "Show the schematic", "View", Scope::Everywhere, "mod+2"),
    Row(Action::Select, "Select", "Tools", Scope::Everywhere, "escape"),
    Row(Action::Route, "Route a track", "Tools", Scope::Board, "x"),
    Row(Action::RouteDiffPair, "Route a differential pair", "Tools", Scope::Board, "6"),
    Row(Action::PlaceFootprint, "Place a footprint", "Tools", Scope::Board, "a"),
    Row(Action::Measure, "Measure", "Tools", Scope::Board, "mod+shift+m"),
    Row(Action::DrawWire, "Draw a wire", "Tools", Scope::Schematic, "w"),
    Row(Action::PlaceSymbol, "Place a symbol", "Tools", Scope::Schematic, "a"),
    Row(Action::PlaceLabel, "Place a label", "Tools", Scope::Schematic, "l"),
    Row(Action::PlacePower, "Place a power symbol", "Tools", Scope::Schematic, "p"),
    Row(Action::PlaceNoConnect, "Place a no-connect flag", "Tools", Scope::Schematic, "q"),
    Row(Action::Move, "Move", "Edit", Scope::Everywhere, "m"),
    Row(Action::Rotate, "Rotate counterclockwise", "Edit", Scope::Everywhere, "r"),
    Row(Action::RotateCw, "Rotate clockwise", "Edit", Scope::Board, "shift+r"),
    Row(Action::Flip, "Flip to the other side", "Edit", Scope::Board, "f"),
    Row(Action::Properties, "Edit properties", "Edit", Scope::Everywhere, "e"),
    Row(Action::Delete, "Delete", "Edit", Scope::Everywhere, "delete"),
    Row(Action::ToggleLock, "Lock or unlock", "Edit", Scope::Board, "l"),
    Row(Action::Undo, "Undo", "Edit", Scope::Everywhere, "mod+z"),
    Row(Action::Redo, "Redo", "Edit", Scope::Everywhere, "mod+shift+z"),
    Row(Action::Save, "Save", "File", Scope::Everywhere, "mod+s"),
    Row(Action::ZoomFit, "Zoom to fit", "View", Scope::Everywhere, "shift+1"),
    Row(Action::ZoomIn, "Zoom in", "View", Scope::Everywhere, "mod+equal"),
    Row(Action::ZoomOut, "Zoom out", "View", Scope::Everywhere, "mod+minus"),
    Row(Action::HighContrast, "Cycle high contrast", "View", Scope::Board, "h"),
    Row(Action::ToggleUnits, "Switch units", "View", Scope::Everywhere, "mod+u"),
    Row(Action::GridNext, "Next grid size", "View", Scope::Everywhere, "n"),
    Row(Action::GridPrev, "Previous grid size", "View", Scope::Everywhere, "shift+n"),
    Row(Action::HighlightNet, "Highlight the net", "View", Scope::Board, "backquote"),
    Row(Action::LayerNext, "Next copper layer", "Layers", Scope::Board, "plus"),
    Row(Action::LayerPrev, "Previous copper layer", "Layers", Scope::Board, "minus"),
    Row(Action::LayerTop, "Make F.Cu active", "Layers", Scope::Board, "pageup"),
    Row(Action::LayerBottom, "Make B.Cu active", "Layers", Scope::Board, "pagedown"),
    Row(Action::LayerToggle, "Switch between the two routing layers", "Layers", Scope::Board, "v"),
    Row(Action::OpacityUp, "Raise the active layer's opacity", "Layers", Scope::Board, "shift+bracketright"),
    Row(Action::OpacityDown, "Lower the active layer's opacity", "Layers", Scope::Board, "shift+bracketleft"),
    Row(Action::CycleLayerColors, "Cycle layer colours", "Layers", Scope::Board, "alt+p"),
    Row(Action::RunChecks, "Run design rule checks", "Checks", Scope::Board, "mod+shift+r"),
    Row(Action::NextViolation, "Next violation", "Checks", Scope::Board, "bracketright"),
    Row(Action::PrevViolation, "Previous violation", "Checks", Scope::Board, "bracketleft"),
    Row(Action::AcceptProposal, "Accept the agent's proposal", "Agent", Scope::Everywhere, "mod+enter"),
    Row(Action::RejectProposal, "Reject the agent's proposal", "Agent", Scope::Everywhere, "mod+backspace"),
    Row(Action::SwitchKeymap, "Switch between Kelvin and KiCad keys", "General", Scope::Everywhere, "alt+k"),
];

fn kicad(action: Action) -> Option<Keybind> {
    let mac = KeyPlatform::Mac;
    Some(match action {
        Action::ZoomFit => Keybind::new("home").on(mac, "mod+0"),
        Action::ZoomIn => Keybind::new("f1").on(mac, "mod+plus"),
        Action::ZoomOut => Keybind::new("f2").on(mac, "mod+minus"),
        Action::Redo => Keybind::new("mod+y").on(mac, "mod+shift+z"),
        _ => return None,
    })
}

pub struct Keymap {
    pub preset: Preset,
    pub binds: Vec<Binding>,
}

impl Keymap {
    pub fn new(preset: Preset) -> Keymap {
        let binds = ROWS
            .iter()
            .map(|&Row(action, name, group, scope, spec)| {
                let mut keys = Keybind::new(spec);
                if action == Action::Delete {
                    keys = keys.on(KeyPlatform::Mac, "backspace");
                }
                if preset == Preset::KiCad {
                    keys = kicad(action).unwrap_or(keys);
                }
                Binding { action, name, group, scope, keys }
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

    pub fn action(&self, ev: &KeyEvent, tx: &Tx, schematic: bool) -> Option<Action> {
        self.binds
            .iter()
            .filter(|b| match b.scope {
                Scope::Everywhere => true,
                Scope::Board => !schematic,
                Scope::Schematic => schematic,
            })
            .find(|b| b.keys.matches_tx(ev, tx))
            .map(|b| b.action)
    }
}
