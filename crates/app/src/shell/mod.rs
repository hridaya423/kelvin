mod agent;
mod board;
mod checks;
mod chrome;
mod hud;
mod icons;
mod inspector;
mod keymap;
mod layers_panel;
mod mock;
pub mod model;
mod palette;
mod sheet;
mod toasts;

use rune::{Cursor, Cx, El, HelpLook, Icon, KeyEvent, Shadow, TextEdit, Tx, col, el, icon, row, text};

pub use model::LayerId;

use board::{Board, Frame, Look};
use keymap::{Action, Keymap, Preset};
use model::{Document, Units};
use palette::Target;
use toasts::Toast;

use crate::theme::{LayerPalette, Theme, motion, radius, space, text as ty};

const FIT_ZOOM: u32 = 14_000;
const GRIDS: [i32; 5] = [50_000, 100_000, 250_000, 500_000, 1_000_000];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum View {
    Board,
    Schematic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum List {
    Layers,
    Inspector,
    Checks,
    Palette,
}

pub struct Ui {
    pub view: View,
    pub tool: Action,
    pub panels: bool,
    pub layers_open: bool,
    pub inspector_open: bool,
    pub checks_open: bool,
    pub technical_open: bool,
    pub palette_open: bool,
    pub query: TextEdit,
    pub palette_index: usize,
    pub hover: Option<(List, usize)>,
    pub layer_colors: LayerPalette,
    pub zoom: u32,
    pub high_contrast: bool,
    pub selected_violation: Option<u32>,
    pub toasts: Vec<Toast>,
    pub next_toast: u64,
    pub now: f64,
}

pub struct State {
    pub theme: Theme,
    pub board: Board,
    pub sheet: sheet::Drawing,
    pub doc: Document,
    pub ui: Ui,
    pub keymap: Keymap,
}

pub fn init() -> State {
    let board = Board::load();
    let doc = mock::document(&board);
    State {
        theme: Theme::cold(),
        keymap: Keymap::new(Preset::Kelvin),
        ui: Ui {
            view: View::Board,
            tool: Action::Select,
            panels: true,
            layers_open: true,
            inspector_open: true,
            checks_open: true,
            technical_open: false,
            palette_open: false,
            query: TextEdit::new(""),
            palette_index: 0,
            hover: None,
            layer_colors: LayerPalette::Kelvin,
            zoom: FIT_ZOOM,
            high_contrast: false,
            selected_violation: None,
            toasts: Vec::new(),
            next_toast: 1,
            now: 0.0,
        },
        doc,
        board,
        sheet: sheet::Drawing::load(),
    }
}

const COPPER: [LayerId; 8] = [
    LayerId::F_CU,
    LayerId(4),
    LayerId(6),
    LayerId(8),
    LayerId(10),
    LayerId(12),
    LayerId(14),
    LayerId::B_CU,
];

impl State {
    fn toast(&mut self, title: impl Into<String>, detail: impl Into<String>, undo: bool) {
        let id = self.ui.next_toast;
        self.ui.next_toast += 1;
        self.ui.toasts.push(Toast { id, title: title.into(), detail: detail.into(), undo, born: self.ui.now });
        if self.ui.toasts.len() > 3 {
            self.ui.toasts.remove(0);
        }
    }

    fn step_layer(&mut self, delta: isize) {
        let i = COPPER.iter().position(|&l| l == self.doc.active_layer).unwrap_or(0) as isize;
        self.doc.active_layer = COPPER[(i + delta).rem_euclid(COPPER.len() as isize) as usize];
    }

    fn step_violation(&mut self, delta: isize) {
        let n = self.doc.violations.len() as isize;
        if n == 0 {
            return;
        }
        let i = self.ui.selected_violation.and_then(|id| self.doc.violations.iter().position(|v| v.id == id)).map_or(if delta > 0 { -1 } else { 0 }, |i| i as isize);
        self.ui.selected_violation = Some(self.doc.violations[(i + delta).rem_euclid(n) as usize].id);
        self.ui.checks_open = true;
    }

    fn step_palette(&mut self, delta: isize) {
        let n = palette::hits(self).len() as isize;
        if n > 0 {
            self.ui.palette_index = (self.ui.palette_index as isize + delta).rem_euclid(n) as usize;
        }
    }

    fn activate_hit(&mut self) {
        let Some(hit) = palette::hits(self).into_iter().nth(self.ui.palette_index) else { return };
        self.ui.palette_open = false;
        match hit.target {
            Target::Command(a) => self.run(a),
            Target::Net(n) => self.toast("Net highlighted", n, false),
            Target::Part(r) => self.toast(format!("{r} selected"), "Only U5 carries mock properties until the engine is wired.", false),
            Target::Violation(id) => {
                self.ui.selected_violation = Some(id);
                self.ui.checks_open = true;
            }
        }
    }

    fn tool_in_view(&self, a: Action) -> bool {
        let board = matches!(a, Action::Route | Action::RouteDiffPair | Action::PlaceFootprint | Action::Measure);
        let sheet = matches!(a, Action::DrawWire | Action::PlaceSymbol | Action::PlaceLabel | Action::PlacePower | Action::PlaceNoConnect);
        a == Action::Select || (board && self.ui.view == View::Board) || (sheet && self.ui.view == View::Schematic)
    }

    pub fn run(&mut self, a: Action) {
        match a {
            Action::Palette => {
                self.ui.palette_open = !self.ui.palette_open;
                self.ui.query = TextEdit::new("");
                self.ui.palette_index = 0;
            }
            Action::TogglePanels => self.ui.panels = !self.ui.panels,
            Action::ToggleLayers => self.ui.layers_open = !self.ui.layers_open,
            Action::ToggleInspector => self.ui.inspector_open = !self.ui.inspector_open,
            Action::ToggleChecks => self.ui.checks_open = !self.ui.checks_open,
            Action::ViewBoard | Action::ViewSchematic => {
                self.ui.view = if a == Action::ViewBoard { View::Board } else { View::Schematic };
                if !self.tool_in_view(self.ui.tool) {
                    self.ui.tool = Action::Select;
                }
            }
            Action::Select
            | Action::Route
            | Action::RouteDiffPair
            | Action::PlaceFootprint
            | Action::Measure
            | Action::DrawWire
            | Action::PlaceSymbol
            | Action::PlaceLabel
            | Action::PlacePower
            | Action::PlaceNoConnect => {
                if self.tool_in_view(a) {
                    self.ui.tool = a;
                }
            }
            Action::ZoomFit => self.ui.zoom = FIT_ZOOM,
            Action::ZoomIn => self.ui.zoom = (self.ui.zoom * 5 / 4).min(FIT_ZOOM * 4),
            Action::ZoomOut => self.ui.zoom = (self.ui.zoom * 4 / 5).max(FIT_ZOOM / 4),
            Action::HighContrast => self.ui.high_contrast = !self.ui.high_contrast,
            Action::ToggleUnits => {
                self.doc.cursor.units = match self.doc.cursor.units {
                    Units::Mm => Units::Mil,
                    Units::Mil => Units::Mm,
                }
            }
            Action::GridNext | Action::GridPrev => {
                let i = GRIDS.iter().position(|&g| g == self.doc.cursor.grid).unwrap_or(1) as isize;
                let d = if a == Action::GridNext { 1 } else { -1 };
                self.doc.cursor.grid = GRIDS[(i + d).rem_euclid(GRIDS.len() as isize) as usize];
            }
            Action::LayerNext => self.step_layer(1),
            Action::LayerPrev => self.step_layer(-1),
            Action::LayerTop => self.doc.active_layer = LayerId::F_CU,
            Action::LayerBottom => self.doc.active_layer = LayerId::B_CU,
            Action::LayerToggle => self.doc.active_layer = if self.doc.active_layer == LayerId::F_CU { LayerId::B_CU } else { LayerId::F_CU },
            Action::OpacityUp | Action::OpacityDown => {
                let active = self.doc.active_layer;
                if let Some(l) = self.doc.layers.iter_mut().find(|l| l.id == active) {
                    l.opacity = if a == Action::OpacityUp { (l.opacity + 10).min(100) } else { l.opacity.saturating_sub(10).max(10) };
                }
            }
            Action::CycleLayerColors => {
                let i = LayerPalette::ALL.iter().position(|&p| p == self.ui.layer_colors).unwrap_or(0);
                self.ui.layer_colors = LayerPalette::ALL[(i + 1) % LayerPalette::ALL.len()];
                let name = self.ui.layer_colors.name();
                self.toast("Layer colours", format!("{name}. The interface colours stay the same."), false);
            }
            Action::RunChecks => {
                let (e, w) = (self.doc.errors(), self.doc.warnings());
                self.toast("Checks finished", format!("{e} errors and {w} warnings on {} nets.", self.doc.nets.len()), false);
                self.ui.checks_open = true;
            }
            Action::NextViolation => self.step_violation(1),
            Action::PrevViolation => self.step_violation(-1),
            Action::AcceptProposal => {
                if let Some(p) = self.doc.agent.proposal.take() {
                    self.doc.violations.retain(|v| v.id != 1 && v.id != 2);
                    self.ui.selected_violation = None;
                    self.toast("Proposal accepted", format!("{}. Errors {} \u{2192} {}.", p.title, p.errors_before, p.errors_after), true);
                }
            }
            Action::RejectProposal => {
                if let Some(p) = self.doc.agent.proposal.take() {
                    self.toast("Proposal rejected", p.title, false);
                }
            }
            Action::SwitchKeymap => {
                let preset = if self.keymap.preset == Preset::Kelvin { Preset::KiCad } else { Preset::Kelvin };
                self.keymap = Keymap::new(preset);
                self.toast("Keymap", format!("{}. Every tooltip and hint follows it.", preset.name()), false);
            }
            Action::Save => {
                self.doc.dirty = false;
                self.toast("Saved", format!("{}.kicad_pcb", self.doc.project), false);
            }
            Action::Undo
            | Action::Redo
            | Action::Move
            | Action::Rotate
            | Action::RotateCw
            | Action::Flip
            | Action::Properties
            | Action::Delete
            | Action::ToggleLock
            | Action::HighlightNet => {
                let name = self.keymap.binding(a).name;
                self.toast(name, "This command runs once the engine is wired to the shell.", false);
            }
        }
    }
}

pub fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(a) = s.keymap.action(ev, tx, s.ui.view == View::Schematic) else { return false };
    if s.ui.palette_open && a != Action::Palette {
        return false;
    }
    tx.instant();
    s.run(a);
    true
}

pub fn poll(s: &mut State, now: f64, _tx: &mut Tx) -> bool {
    s.ui.now = now;
    let before = s.ui.toasts.len();
    s.ui.toasts.retain(|t| now - t.born < toasts::LIFETIME);
    before != s.ui.toasts.len()
}

fn tooltip(t: &Theme) -> HelpLook {
    let c = &t.c;
    HelpLook::system(true)
        .fill(c.ink)
        .ink(c.ground)
        .ring(0.0, c.ink)
        .radius(radius::TIP)
        .padding(8.0, 5.0)
        .font(ty::LABEL)
        .gap(6.0)
        .delay(0.2)
        .skip_delay(0.3)
        .fade(0.08, 0.06, 0.97)
        .keycaps(c.ground.alpha(0.08), c.ground.alpha(0.62), ty::MICRO, false)
        .keycap_shape(16.0, 4.0, 3.0, 2.0, 8.0)
        .shadows([Shadow { y: 4.0, blur: 14.0, color: c.shadow, ..Shadow::default() }])
}

fn collapsed(s: &State, key: &str, glyph: &'static Icon, label: String, action: Action) -> El {
    let c = &s.theme.c;
    chrome::pill(c)
        .key(key.to_owned())
        .clip_rounded(radius::PANEL)
        .motion(motion::MODERATE)
        .px(12.0)
        .cursor(Cursor::Pointer)
        .hover(c.hover)
        .help(s.keymap.binding(action).name)
        .help_keys(s.keymap.caps(action))
        .on_press(move |s: &mut State| s.run(action))
        .child(
            chrome::face(row(), &format!("{key}-pill-face"))
                .gap(8.0)
                .items_center()
                .child(icon(glyph, 16.0).color(c.ink_muted))
                .child(text(label).font(ty::LABEL_STRONG).color(c.ink))
                .child(chrome::caps(c, &s.keymap.caps(action))),
        )
}

fn canvas(s: &State) -> El {
    let c = &s.theme.c;
    let picture = match s.ui.view {
        View::Board => {
            let nets: Vec<u16> = s.doc.agent.proposal.iter().flat_map(|p| p.nets.iter()).filter_map(|n| s.board.net(n)).collect();
            let look = Look {
                palette: s.ui.layer_colors,
                frame: Frame { zoom: s.ui.zoom },
                hidden_nets: &nets,
                ghost_nets: &nets,
                selected: s.doc.selection.as_ref().map(|sel| sel.reference.as_str()),
                selected_violation: s.ui.selected_violation,
                high_contrast: s.ui.high_contrast,
            };
            board::view(&s.board, &s.doc, &look, c)
        }
        View::Schematic => sheet::view(&s.sheet, c),
    };
    let ground = if s.ui.view == View::Board { s.ui.layer_colors.background(c.ground) } else { c.ground };
    el().key("canvas").pin(Some(0.0), Some(0.0), Some(0.0), Some(space::STATUS_H)).fill(ground).center().clip_rounded(0.0).child(picture.transition(motion::fade(motion::MODERATE, motion::MODERATE_EXIT)))
}

fn left(s: &State) -> Option<El> {
    (s.ui.view == View::Board).then(|| if s.ui.layers_open { layers_panel::view(s) } else { layers_panel::collapsed(s) })
}

fn right(s: &State) -> El {
    let mut column = col().key("right").gap(8.0).items_end();
    if let Some(sel) = s.doc.selection.as_ref().filter(|_| s.ui.view == View::Board) {
        column = column.child(if s.ui.inspector_open {
            inspector::view(s, sel)
        } else {
            collapsed(s, "inspector", &icons::INSPECT, format!("Inspector \u{b7} {}", sel.reference), Action::ToggleInspector)
        });
    }
    if s.ui.view == View::Board {
        column = column.child(if s.ui.checks_open {
            checks::view(s)
        } else {
            collapsed(s, "checks", &icons::CHECKS, format!("Checks \u{b7} {} errors", s.doc.errors()), Action::ToggleChecks)
        });
    }
    column
}

fn top_center(s: &State) -> Option<El> {
    let session = s.doc.agent.session.as_ref()?;
    Some(col().gap(8.0).items_center().child(agent::presence(s, session)).children(s.doc.agent.proposal.as_ref().map(|p| agent::proposal(s, p))))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    cx.help_look(tooltip(&s.theme));
    let window_h = cx.layout_size("shell").map_or(900.0, |[_, h]| h);
    let e = space::EDGE;
    let below_top = e + space::CONTROL + 8.0;
    let bottom = space::STATUS_H + e;
    let mut root = el().key("shell").w_full().h_full().fill(s.theme.c.ground).child(canvas(s));
    if s.ui.panels {
        root = root
            .child(hud::identity(s).pin(Some(e), Some(e), None, None))
            .child(hud::search_trigger(s).pin(None, Some(e), Some(e), None))
            .children(left(s).map(|l| l.pin(Some(e), Some(below_top), None, None)))
            .child(right(s).pin(None, Some(below_top), Some(e), None))
            .child(row().key("tools").pin(Some(0.0), None, Some(0.0), Some(bottom)).justify_center().child(hud::tool_strip(s)));
    }
    root.children(top_center(s).map(|t| row().key("agent").pin(Some(0.0), Some(e), Some(0.0), None).justify_center().child(t)))
        .child(toasts::view(s).pin(None, None, Some(e), Some(bottom + space::CONTROL + 16.0)))
        .child(hud::status(s).key("status").pin(Some(0.0), None, Some(0.0), Some(0.0)))
        .children(s.ui.palette_open.then(|| palette::view(s, window_h)))
}

fn with_proposal(s: &mut State) {
    s.doc.agent.proposal = Some(mock::proposal());
}

pub const SCENES: &[(&str, fn(&mut State))] = &[
    ("default", |_| {}),
    ("palette", |s| {
        s.ui.palette_open = true;
        s.ui.query = TextEdit::new("usb");
    }),
    ("palette-empty", |s| s.ui.palette_open = true),
    ("palette-commands", |s| {
        s.ui.palette_open = true;
        s.ui.query = TextEdit::new(">lay");
        s.ui.palette_index = 1;
    }),
    ("proposal", with_proposal),
    ("violation", |s| s.ui.selected_violation = Some(1)),
    ("collapsed", |s| {
        s.ui.layers_open = false;
        s.ui.checks_open = false;
    }),
    ("technical", |s| {
        s.ui.technical_open = true;
        for l in s.doc.layers.iter_mut().filter(|l| l.id == LayerId::F_CRTYD || l.id == LayerId::F_FAB) {
            l.visible = true;
        }
    }),
    ("kicad-colors", |s| s.ui.layer_colors = LayerPalette::KiCad),
    ("kicad-classic", |s| s.ui.layer_colors = LayerPalette::KiCadClassic),
    ("back-layer", |s| s.doc.active_layer = LayerId::B_CU),
    ("schematic", |s| s.ui.view = View::Schematic),
    ("bare", |s| s.ui.panels = false),
    ("kicad-keys", |s| {
        s.keymap = Keymap::new(Preset::KiCad);
        s.ui.palette_open = true;
        s.ui.query = TextEdit::new(">zoom");
    }),
    ("toast", |s| {
        with_proposal(s);
        s.run(Action::AcceptProposal);
    }),
];
