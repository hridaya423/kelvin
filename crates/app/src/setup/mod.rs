// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_board_setup.cpp, eeschema/dialogs/dialog_schematic_setup.cpp,
// common/widgets/paged_dialog.cpp and pcbnew/dialogs/dialog_import_settings.cpp: the page tree, OK as one
// transaction, the first page error with its page and field, and the import from another project.

mod constraints;
mod fields;
mod net_classes;
mod severities;
mod sizes;
mod text_variables;

use std::path::{Path, PathBuf};

use kelvin_engine::core::{Author, Call, Transaction};
use kelvin_engine::libeval::units::EdaUnits;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::project::project_file::ProjectFile;
use rune::{Cursor, El, Key, ScrollSpec, TextEdit, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, Kit, PaletteFocus, PaletteSeed, TextInput};
use serde_json::{Value, json};

use crate::shell::chrome::{caps, glide, hovered};
use crate::shell::model::Units;
use crate::shell::{List, State};
use crate::theme::{Colors, motion, radius, space, text as ty};

const WIDTH: f32 = 980.0;
const HEIGHT: f32 = 600.0;
const TREE_W: f32 = 220.0;
const FOOTER_H: f32 = 56.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Board,
    Schematic,
}

impl Kind {
    fn title(self) -> &'static str {
        match self {
            Kind::Board => "Board Setup",
            Kind::Schematic => "Schematic Setup",
        }
    }

    fn import_label(self) -> &'static str {
        match self {
            Kind::Board => "Import Settings from Another Board...",
            Kind::Schematic => "Import Settings from Another Project...",
        }
    }
}

pub enum Body {
    TextVariables(text_variables::Draft),
    NetClasses(net_classes::Draft),
    Severities(severities::Draft),
    Constraints(constraints::Draft),
    Sizes(sizes::Draft),
}

pub struct Page {
    pub group: &'static str,
    pub title: &'static str,
    /// The page of the setup query that fills it.
    query: &'static str,
    /// The option of the import dialog that imports it.
    import: &'static str,
    pub body: Body,
}

/// A page error: KiCad's message, and the field that `PAGED_DIALOG::SetError` focuses.
#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub page: usize,
    pub field: String,
    pub message: String,
}

pub struct Import {
    pub path: TextEdit,
    pub chosen: Vec<bool>,
    pub error: Option<String>,
}

pub struct Dialog {
    pub kind: Kind,
    pub pages: Vec<Page>,
    pub current: usize,
    pub fault: Option<Fault>,
    pub import: Option<Import>,
    pub units: EdaUnits,
    kit: Kit,
}

pub fn units_of(units: Units) -> EdaUnits {
    match units {
        Units::Mm => EdaUnits::Mm,
        Units::Mil => EdaUnits::Mils,
    }
}

fn kit(c: &Colors) -> Kit {
    let mut kit = Kit::from_palette_focus(PaletteSeed { bg: c.raised, fg: c.ink, accent: c.accent }, PaletteFocus::Accent);
    kit.c.bg_accent = c.accent;
    kit.c.submit_fg = c.accent_ink;
    kit.c.submit_icon = c.accent_ink;
    kit.c.text_muted = c.ink_muted;
    kit.c.icon_muted = c.ink_muted;
    kit.radius = rune_kit::kit::Radius { xs: radius::KEYCAP, sm: radius::TIP, md: radius::ROW, lg: radius::PANEL, xl: radius::SHEET };
    kit.motion = rune_kit::kit::Motion { control: motion::FAST, overlay: motion::MODERATE, disclosure: motion::MODERATE };
    kit.ty.ui = ty::BODY;
    kit.ty.ui_medium = ty::BODY_STRONG;
    kit.ty.ui_compact = ty::BODY;
    kit.ty.small = ty::MICRO;
    kit.ty.small_medium = ty::MICRO;
    kit.ty.text_small = ty::LABEL;
    kit.ty.text_small_medium = ty::LABEL_STRONG;
    kit.ty.mono = ty::MONO;
    kit
}

pub fn dialog(s: &mut State) -> &mut Dialog {
    s.setup.as_mut().expect("the setup dialog is open")
}

/// The pages of each dialog in KiCad's tree order, limited to the pages that Kelvin has.
fn layout(kind: Kind) -> Vec<(&'static str, &'static str, &'static str, &'static str)> {
    match kind {
        Kind::Board => vec![
            ("Text & Graphics", "Text Variables", "text_variables", ""),
            ("Design Rules", "Constraints", "constraints", "Design rule constraints"),
            ("Design Rules", "Pre-defined Sizes", "predefined_sizes", "Predefined track & via dimensions"),
            ("Design Rules", "Net Classes", "net_classes", "Net classes"),
            ("Design Rules", "Violation Severity", "board_severities", "Violation severities"),
        ],
        Kind::Schematic => vec![
            ("Electrical Rules", "Violation Severity", "schematic_severities", "Violation severities"),
            ("Project", "Net Classes", "net_classes", "Net classes"),
            ("Project", "Text Variables", "text_variables", "Text variables"),
        ],
    }
}

fn body(kind: Kind, query: &str, value: &Value, units: EdaUnits) -> Body {
    match query {
        "text_variables" => Body::TextVariables(text_variables::Draft::load(value)),
        "net_classes" => Body::NetClasses(net_classes::Draft::load(value, units, kind == Kind::Schematic)),
        "board_severities" | "schematic_severities" => Body::Severities(severities::Draft::load(value, query)),
        "constraints" => Body::Constraints(constraints::Draft::load(value, units)),
        "predefined_sizes" => Body::Sizes(sizes::Draft::load(value, units)),
        _ => unreachable!("a page of the layout"),
    }
}

impl Body {
    /// The command of a page whose values differ from the values it opened with.
    fn call(&self, units: EdaUnits) -> Result<Option<Call>, (String, String)> {
        match self {
            Body::TextVariables(d) => d.call(),
            Body::NetClasses(d) => d.call(units),
            Body::Severities(d) => Ok(d.call()),
            Body::Constraints(d) => d.call(units),
            Body::Sizes(d) => d.call(units),
        }
    }
}

impl State {
    /// Opens Board Setup or Schematic Setup on the engine's values, as `ShowBoardSetupDialog` does.
    pub fn open_setup(&mut self, kind: Kind) {
        let Some(engine) = &self.engine else { return };
        if engine.project.is_none() {
            self.toast(kind.title(), "Project is missing or read-only. Settings will not be editable.", false);
            return;
        }
        let units = units_of(self.doc.cursor.units);
        let pages = layout(kind)
            .into_iter()
            .map(|(group, title, query, import)| {
                let value = engine.query("setup", &json!({ "page": query })).expect("the setup query reads every page");
                Page { group, title, query, import, body: body(kind, query, &value, units) }
            })
            .collect();
        self.ui.palette_open = false;
        self.setup = Some(Dialog { kind, pages, current: 0, fault: None, import: None, units, kit: kit(&self.theme.c) });
    }

    /// OK: every changed page as one transaction, so one undo takes the whole dialog back. The first page that
    /// fails shows its message and its field, and nothing applies.
    pub fn apply_setup(&mut self) {
        let Some(d) = self.setup.as_mut() else { return };
        let mut calls = Vec::new();
        let mut pages = Vec::new();
        for (index, page) in d.pages.iter().enumerate() {
            match page.body.call(d.units) {
                Ok(Some(call)) => {
                    calls.push(call);
                    pages.push(index);
                }
                Ok(None) => {}
                Err((field, message)) => {
                    d.current = index;
                    d.fault = Some(Fault { page: index, field, message });
                    return;
                }
            }
        }
        let label = d.kind.title().to_string();
        let Some(engine) = self.engine.as_mut() else { return };
        if calls.is_empty() {
            self.setup = None;
            return;
        }
        let net_classes = calls.iter().any(|call| call.command == "net_classes.set");
        match engine.apply(Transaction { label: label.clone(), author: Author::Human, calls }) {
            Ok(applied) => {
                self.setup = None;
                self.toast(label, format!("{} settings changed.", applied.diff.modified.len()), true);
                self.refresh(net_classes);
            }
            Err(error) => {
                let d = dialog(self);
                let page = pages[error.index];
                d.current = page;
                d.fault = Some(Fault { page, field: String::new(), message: error.error.to_string() });
            }
        }
    }
}

/// `DIALOG_IMPORT_SETTINGS`: the other board's project file, and the board itself for the pages that read it.
fn read_other(kind: Kind, path: &Path) -> Result<(ProjectFile, Option<Board>), String> {
    let project = path.with_extension("kicad_pro");
    let text = std::fs::read_to_string(&project).map_err(|_| match kind {
        Kind::Board => format!("Error importing settings from board:\nAssociated project file {} could not be loaded", project.display()),
        Kind::Schematic => format!("Error importing settings from project:\nProject file {} could not be read.", project.display()),
    })?;
    let file = ProjectFile::parse(&text).map_err(|error| format!("{}: {error}", project.display()))?;
    let board = match kind {
        Kind::Board => {
            let bytes = std::fs::read(path).map_err(|_| format!("Error loading board file:\n{}", path.display()))?;
            Some(kelvin_engine::pcb::parse_board(&String::from_utf8_lossy(&bytes)).map_err(|_| format!("Error loading board file:\n{}", path.display()))?)
        }
        Kind::Schematic => None,
    };
    Ok((file, board))
}

fn import_chosen(s: &mut State) {
    let d = dialog(s);
    let Some(import) = d.import.as_mut() else { return };
    let path = PathBuf::from(import.path.text.trim());
    if !path.is_file() {
        import.error = Some("File not found.".to_string());
        return;
    }
    let (file, board) = match read_other(d.kind, &path) {
        Ok(read) => read,
        Err(message) => {
            import.error = Some(message);
            return;
        }
    };
    let chosen: Vec<&'static str> = options(d).into_iter().zip(&import.chosen).filter(|(_, on)| **on).map(|(o, _)| o).collect();
    let (kind, units) = (d.kind, d.units);
    for page in &mut d.pages {
        if chosen.contains(&page.import)
            && let Some(value) = kelvin_engine::core::setup::read_page(page.query, &file, board.as_ref())
        {
            page.body = body(kind, page.query, &value, units);
            page.body.mark_imported(page.query, &file, board.as_ref(), units);
        }
    }
    d.fault = None;
    d.import = None;
}

impl Body {
    /// An imported page counts as changed against the values the dialog opened with, so OK writes it.
    fn mark_imported(&mut self, _: &str, _: &ProjectFile, _: Option<&Board>, _: EdaUnits) {
        match self {
            Body::TextVariables(d) => d.loaded = None,
            Body::NetClasses(d) => d.loaded = None,
            Body::Severities(d) => d.loaded.clear(),
            Body::Constraints(d) => d.loaded = None,
            Body::Sizes(d) => d.loaded = None,
        }
    }
}

/// The options of the import dialog for the pages that this dialog has, in KiCad's order.
fn options(d: &Dialog) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = d.pages.iter().map(|p| p.import).filter(|o| !o.is_empty()).collect();
    out.dedup();
    out
}

fn tree(s: &State, d: &Dialog, c: &Colors) -> El {
    let mut rows = Vec::new();
    let mut slots = Vec::new();
    let mut group = "";
    for (index, page) in d.pages.iter().enumerate() {
        if page.group != group {
            group = page.group;
            rows.push(row().h(space::ROW_H).px(space::ROW_PAD).items_center().child(text(group).font(ty::MICRO).color(c.ink_muted)));
            slots.push(None);
        }
        let current = index == d.current;
        let faulted = d.fault.as_ref().is_some_and(|f| f.page == index);
        rows.push(
            row()
                .key(format!("setup-page-{index}"))
                .h(space::ROW_H)
                .pl(space::ROW_PAD + 12.0)
                .pr(space::ROW_PAD)
                .gap(8.0)
                .items_center()
                .radius(radius::ROW)
                .fill(if current { c.active } else { rune::Color::TRANSPARENT })
                .cursor(Cursor::Pointer)
                .role("tab")
                .label(page.title)
                .on_press(move |s: &mut State| dialog(s).current = index)
                .child(text(page.title).font(if current { ty::LABEL_STRONG } else { ty::LABEL }).color(if current { c.ink } else { c.ink_muted }))
                .children(faulted.then(|| spacer()))
                .children(faulted.then(|| el().size(6.0, 6.0).radius(3.0).fill(c.error))),
        );
        slots.push(Some(index));
    }
    let hover = hovered(s, List::Setup).filter(|&i| slots.get(i).is_some_and(Option::is_some));
    let count = rows.len();
    col().key("setup-tree").w(TREE_W).p(radius::SHEET_INSET).child(glide(List::Setup, hover, space::ROW_H, count, rows, c))
}

fn footer(d: &Dialog, c: &Colors) -> El {
    let k = &d.kit;
    let message = d.fault.as_ref().map(|f| {
        row().gap(8.0).items_center().min_w(0.0).shrink().child(el().size(6.0, 6.0).radius(3.0).fill(c.error)).child(
            text(f.message.clone()).font(ty::LABEL).color(c.ink).max_lines(2).wrap(),
        )
    });
    row()
        .key("setup-footer")
        .h(FOOTER_H)
        .px(16.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(Button::new(d.kind.import_label()).variant(ButtonVariant::Ghost).on_press(|s: &mut State| open_import(s)).build(k))
        .child(spacer())
        .children(message)
        .child(Button::new("Cancel").variant(ButtonVariant::Ghost).on_press(|s: &mut State| s.setup = None).build(k))
        .child(Button::new("OK").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.apply_setup()).build(k))
}

fn open_import(s: &mut State) {
    let d = dialog(s);
    let count = options(d).len();
    d.import = Some(Import { path: TextEdit::new(""), chosen: vec![false; count], error: None });
}

fn import_view(d: &Dialog, import: &Import, c: &Colors) -> El {
    let k = &d.kit;
    let any = import.chosen.iter().any(|on| *on) && !import.path.text.trim().is_empty();
    let all = import.chosen.iter().all(|on| *on);
    let checks = options(d).into_iter().enumerate().map(|(i, option)| {
        Checkbox::new(import.chosen[i])
            .label(option)
            .on_toggle(move |s: &mut State| {
                if let Some(import) = dialog(s).import.as_mut() {
                    import.chosen[i] = !import.chosen[i];
                }
            })
            .build(k)
    });
    let filter = match d.kind {
        Kind::Board => "Board file (.kicad_pcb)",
        Kind::Schematic => "Project file (.kicad_pro)",
    };
    let sheet = col()
        .key("setup-import")
        .w(520.0)
        .p(20.0)
        .gap(16.0)
        .fill(c.overlay)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .role("dialog")
        .label("Import Settings")
        .child(text("Import Settings").font(ty::BODY_STRONG).color(c.ink))
        .child(
            col().gap(6.0).child(text("Import from:").font(ty::LABEL).color(c.ink_muted)).child(
                TextInput::new(&import.path)
                    .placeholder(filter)
                    .invalid(import.error.is_some())
                    .on_edit(|s: &mut State| &mut dialog(s).import.as_mut().expect("the import is open").path)
                    .build(k),
            ),
        )
        .children(import.error.clone().map(|e| text(e).font(ty::LABEL).color(c.error).wrap()))
        .child(col().gap(8.0).child(text("Import:").font(ty::LABEL).color(c.ink_muted)).children(checks))
        .child(
            row()
                .gap(12.0)
                .items_center()
                .child(
                    Button::new(if all { "Deselect All" } else { "Select All" })
                        .variant(ButtonVariant::Ghost)
                        .on_press(move |s: &mut State| {
                            if let Some(import) = dialog(s).import.as_mut() {
                                import.chosen.iter_mut().for_each(|on| *on = !all);
                            }
                        })
                        .build(k),
                )
                .child(spacer())
                .child(Button::new("Cancel").variant(ButtonVariant::Ghost).on_press(|s: &mut State| dialog(s).import = None).build(k))
                .child(Button::new("Import Settings").variant(ButtonVariant::Submit).disabled(!any).on_press(import_chosen).build(k)),
        );
    el().key("setup-import-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(true, |s: &mut State, tx| {
            tx.instant();
            dialog(s).import = None;
        })
        .center()
        .child(sheet)
}

fn page_view(s: &State, d: &Dialog, room: f32) -> El {
    let page = &d.pages[d.current];
    let fault = d.fault.as_ref().filter(|f| f.page == d.current);
    let content = match &page.body {
        Body::TextVariables(draft) => draft.view(s, &d.kit, fault),
        Body::NetClasses(draft) => draft.view(s, &d.kit, fault, d.kind),
        Body::Severities(draft) => draft.view(s, &d.kit),
        Body::Constraints(draft) => draft.view(s, &d.kit, fault),
        Body::Sizes(draft) => draft.view(s, &d.kit, fault),
    };
    col()
        .key(format!("setup-body-{}", d.current))
        .grow(1.0)
        .min_w(0.0)
        .h(room)
        .child(row().h(48.0).px(20.0).items_center().child(text(page.title).font(ty::BODY_STRONG).color(s.theme.c.ink)))
        .child(col().key("setup-scroll").grow(1.0).min_h(0.0).px(20.0).pb(16.0).scroll(ScrollSpec { stick_bottom: false }).child(content))
}

pub fn view(s: &State, d: &Dialog, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let room = h - FOOTER_H - 1.0;
    let sheet = col()
        .key("setup")
        .w(w)
        .h(h)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(d.kind.title())
        .child(
            row()
                .h(room)
                .child(col().h(room).border_sides([0.0, 0.5, 0.0, 0.0], c.rule).child(row().h(48.0).px(20.0).items_center().child(text(d.kind.title()).font(ty::BODY_STRONG).color(c.ink))).child(tree(s, d, c)))
                .child(page_view(s, d, room)),
        )
        .child(footer(d, c));
    el().key("setup-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(true, |s: &mut State, tx| {
            tx.instant();
            s.setup = None;
        })
        .on_key(|s: &mut State, ev, _tx| {
            if ev.key == Key::Escape && dialog(s).import.is_none() {
                s.setup = None;
                return true;
            }
            false
        })
        .center()
        .child(sheet)
        .children(d.import.as_ref().map(|import| import_view(d, import, c)))
        .child(row().pin(None, None, Some(space::EDGE), Some(space::EDGE)).child(caps(c, &["Esc".into()])))
}
