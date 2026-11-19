// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_import_settings.cpp, eeschema/dialogs/dialog_sch_import_settings.cpp,
// and the onAuxiliaryAction of dialog_board_setup.cpp and dialog_schematic_setup.cpp.

use std::path::{Path, PathBuf};

use kelvin_engine::core::setup::read_page;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::project::project_file::ProjectFile;
use rune::{El, TextEdit, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, TextInput};

use super::{Body, Dialog, Kind, dialog, fill};
use crate::shell::State;
use crate::theme::{radius, text as ty};

const WIDTH: f32 = 520.0;
/// `m_BomFmtPresetsOpt`: the second import option of the BOM Presets page.
const BOM_FORMATS: &str = "BOM format presets";

pub struct Import {
    pub path: TextEdit,
    pub chosen: Vec<bool>,
    pub error: Option<String>,
}

pub fn label(kind: Kind) -> &'static str {
    match kind {
        Kind::Board => "Import Settings from Another Board...",
        Kind::Schematic => "Import Settings from Another Project...",
    }
}

/// The check boxes of `DIALOG_IMPORT_SETTINGS_BASE` in its order.
const BOARD_OPTIONS: [&str; 14] = [
    "Board layers and physical stackup",
    "Solder mask/paste defaults",
    "Zone hatched fill offsets",
    "Text & graphics default properties",
    "Text & graphics formatting",
    "Design rule constraints",
    "Predefined track & via dimensions",
    "Teardrop defaults",
    "Length-tuning pattern defaults",
    "Net classes",
    "Component classes",
    "Tuning Profiles",
    "Custom rules",
    "Violation severities",
];

/// The options of the import dialog for the pages that this dialog has, in KiCad's order.
fn options(d: &Dialog) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for page in &d.pages {
        if !page.import.is_empty() && !out.contains(&page.import) {
            out.push(page.import);
            if matches!(page.body, Body::BomPresets(_)) {
                out.push(BOM_FORMATS);
            }
        }
    }
    if matches!(d.kind, Kind::Board) {
        out.sort_by_key(|option| BOARD_OPTIONS.iter().position(|known| known == option));
    }
    out
}

pub fn open(s: &mut State) {
    let d = dialog(s);
    let count = options(d).len();
    d.menu = None;
    d.import = Some(Import { path: TextEdit::new(""), chosen: vec![false; count], error: None });
}

fn sheet(s: &mut State) -> &mut Import {
    dialog(s).import.as_mut().expect("the import sheet is open")
}

/// The other project's file, and for a board its board, for the pages that read it.
fn read_other(kind: Kind, path: &Path) -> Result<(ProjectFile, Option<Board>), String> {
    let project = path.with_extension("kicad_pro");
    let unloaded = || match kind {
        Kind::Board => format!("Error importing settings from board:\nAssociated project file {} could not be loaded", project.display()),
        Kind::Schematic => format!("Error importing settings from project:\nProject file {} could not be loaded.", project.display()),
    };
    let text = std::fs::read_to_string(&project).map_err(|_| unloaded())?;
    let file = ProjectFile::parse(&text).map_err(|_| unloaded())?;
    let board = match kind {
        Kind::Board => {
            let failed = || format!("Error loading board file:\n{}", path.display());
            let source = std::fs::read_to_string(path).map_err(|_| failed())?;
            Some(kelvin_engine::pcb::parse_board(&source).map_err(|_| failed())?)
        }
        Kind::Schematic => None,
    };
    Ok((file, board))
}

/// Puts the other project's values on the chosen pages. Nothing is written until OK.
fn run(s: &mut State) {
    let d = dialog(s);
    let offered = options(d);
    let Some(import) = d.import.as_mut() else { return };
    let path = PathBuf::from(import.path.text.trim());
    if !path.is_file() {
        import.error = Some("File not found.".to_owned());
        return;
    }
    let (file, board) = match read_other(d.kind, &path) {
        Ok(read) => read,
        Err(message) => {
            import.error = Some(message);
            return;
        }
    };
    let chosen: Vec<&'static str> = offered.into_iter().zip(&import.chosen).filter(|(_, on)| **on).map(|(o, _)| o).collect();
    let (kind, units) = (d.kind, d.units);
    for page in &mut d.pages {
        let presets = chosen.contains(&page.import);
        let formats = matches!(page.body, Body::BomPresets(_)) && chosen.contains(&BOM_FORMATS);
        if (presets || formats)
            && let Some(value) = read_page(page.query, &file, board.as_ref().map(|board| (path.as_ref(), board)))
        {
            match &mut page.body {
                Body::SchFormatting(draft) => draft.import(&value),
                Body::BomPresets(draft) => draft.import(&value, presets, formats),
                body => *body = fill(kind, page.query, &value, units),
            }
        }
    }
    d.fault = None;
    d.import = None;
}

pub fn view(s: &State, d: &Dialog, import: &Import) -> El {
    let c = &s.theme.c;
    let k = &d.kit;
    let ready = import.chosen.iter().any(|on| *on) && !import.path.text.trim().is_empty();
    let all = import.chosen.iter().all(|on| *on);
    let checks = options(d).into_iter().enumerate().map(|(i, option)| {
        Checkbox::new(import.chosen[i])
            .label(option)
            .on_toggle(move |s: &mut State| {
                let import = sheet(s);
                import.chosen[i] = !import.chosen[i];
            })
            .build(k)
    });
    let placeholder = match d.kind {
        Kind::Board => "Path of a .kicad_pcb file",
        Kind::Schematic => "Path of a .kicad_pro file",
    };
    let sheet = col()
        .key("setup-import")
        .w(WIDTH)
        .padding(20.0)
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
                    .width(None)
                    .placeholder(placeholder)
                    .label("Import from")
                    .invalid(import.error.is_some())
                    .on_edit(|s: &mut State| &mut sheet(s).path)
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
                        .on_press(move |s: &mut State| sheet(s).chosen.iter_mut().for_each(|on| *on = !all))
                        .build(k),
                )
                .child(spacer())
                .child(Button::new("Cancel").variant(ButtonVariant::Ghost).on_press(|s: &mut State| dialog(s).import = None).build(k))
                .child(Button::new("Import Settings").variant(ButtonVariant::Submit).disabled(!ready).on_press(run).build(k)),
        );
    el().key("setup-import-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            dialog(s).import = None;
        })
        .center()
        .child(sheet)
}
