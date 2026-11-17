// Port of KiCad 10.0.8 pcbnew/board.cpp (ResolveTextVar, SetCurrentVariant, GetVariantDescription,
// SynchronizeProperties), pcbnew/footprint.cpp (ResolveTextVar), the GetShownText of pcbnew/pcb_text.cpp,
// pcb_field.cpp, pcb_textbox.cpp and pcb_tablecell.cpp, EDA_SHAPE::GetCornersInSequence of common/eda_shape.cpp,
// and the project half of LoadBoard in pcbnew/python/scripting/pcbnew_scripting_helpers.cpp.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::drawing_sheet::title_block::{Clock, ProjectVars, TitleBlock as SheetTitleBlock};
use crate::font::get_font;
use crate::font::strings::{resolve_text_vars, restore_escaped_markers, unescape_string, ExpandFlags};
use crate::geom::V2;
use crate::kiid::Kiid;
use crate::project::project_file::ProjectFile;
use crate::text_eval::vcs;

use super::board::Board;
use super::footprint::Footprint;
use super::layer::PcbLayerId;
use super::net_settings::NetSettings;
use super::netclass::DEFAULT;
use super::shape::{poly_set_vertices, EdaShape, ShapeType};
use super::table::Table;
use super::text::{Field, FieldId, Text};
use super::textbox::TextBox;
use super::trigo::{EdaAngle, ANGLE_0, ANGLE_180, ANGLE_270, ANGLE_90};

const DEFAULT_VARIANT_NAME: &str = "< Default >";

/// `BOARD::m_project`: the parts of the project that the text variables of a board read.
#[derive(Debug, Clone, Default)]
pub struct BoardProject {
    pub vars: ProjectVars,
    pub net_classes: HashMap<String, String>,
}

/// `LoadBoard`: the project of the same name next to the board file, as `SETTINGS_MANAGER::LoadProject` reads it, and
/// the net class that `SynchronizeNetsAndNetClasses` gives each net.
pub fn set_project(board: &mut Board, path: &Path) {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let project_path = path.with_extension("kicad_pro");
    let project_file = fs::read_to_string(&project_path).ok().and_then(|text| ProjectFile::parse(&text).ok());
    let net_settings = NetSettings::load(project_file.as_ref(), &board.legacy);
    let net_classes = board.nets.iter().map(|net| (net.clone(), net_settings.effective_net_class(net).name())).collect();
    let vars = ProjectVars {
        name: project_path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default(),
        text_vars: project_file.map(|file| file.text_variables().into_iter().collect()).unwrap_or_default(),
        vcs_hash: vcs::current_hash(&project_path, false),
        vcs_short_hash: vcs::current_hash(&project_path, true),
    };
    board.file_name = path.to_string_lossy().into_owned();
    board.project = Some(BoardProject { vars, net_classes });
}

impl Board {
    /// `BOARD::SynchronizeProperties`.
    pub fn synchronize_properties(&mut self) {
        if let Some(project) = &self.project {
            self.properties = project.vars.text_vars.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        }
    }

    fn variant_name(&self, name: &str) -> Option<&str> {
        let lower = name.to_lowercase();
        self.variants.iter().find(|variant| variant.name.to_lowercase() == lower).map(|variant| variant.name.as_str())
    }

    fn is_default_variant(name: &str) -> bool {
        name.is_empty() || name.to_lowercase() == DEFAULT_VARIANT_NAME.to_lowercase()
    }

    /// `BOARD::SetCurrentVariant`.
    pub fn set_current_variant(&mut self, name: &str) {
        self.current_variant = if Board::is_default_variant(name) { String::new() } else { self.variant_name(name).unwrap_or("").to_string() };
    }

    /// `BOARD::GetVariantDescription`.
    pub fn variant_description(&self, name: &str) -> String {
        if Board::is_default_variant(name) {
            return String::new();
        }
        let Some(actual) = self.variant_name(name) else { return String::new() };
        self.variants.iter().find(|variant| variant.name == actual).map(|variant| variant.description.clone()).unwrap_or_default()
    }

    fn sheet_title_block(&self) -> SheetTitleBlock {
        let block = &self.title_block;
        SheetTitleBlock {
            title: block.title.clone(),
            date: block.date.clone(),
            revision: block.revision.clone(),
            company: block.company.clone(),
            comments: block.comments.clone(),
        }
    }
}

/// `BOARD::ResolveTextVar`.
pub fn board_resolve(board: &Board, token: &mut String, depth: i32) -> bool {
    if let Some((reference, remainder)) = token.clone().split_once(':') {
        match Kiid::parse(reference).and_then(|id| board.footprints.iter().find(|fp| fp.uuid == id)) {
            Some(footprint) => {
                let mut resolved = remainder.to_string();
                if footprint_resolve(board, footprint, &mut resolved, depth + 1) {
                    *token = resolved;
                    return true;
                }
            }
            None => {
                let lower = reference.to_lowercase();
                *token = match board.footprints.iter().find(|fp| fp.reference().to_lowercase() == lower) {
                    Some(footprint) => {
                        let mut resolved = remainder.to_string();
                        if footprint_resolve(board, footprint, &mut resolved, depth + 1) {
                            resolved
                        } else {
                            format!("<Unresolved: {}:{remainder}>", footprint.reference())
                        }
                    }
                    None => format!("<Unknown reference: {reference}>"),
                };
                return true;
            }
        }
    }
    let project = board.project.as_ref().map(|project| &project.vars);
    let value = match token.as_str() {
        "FILENAME" => Some(Path::new(&board.file_name).file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()),
        "FILEPATH" => Some(board.file_name.clone()),
        "VARIANT" => Some(board.current_variant.clone()),
        "VARIANT_DESC" => Some(board.variant_description(&board.current_variant)),
        "PROJECTNAME" => project.map(|project| project.name.clone()),
        _ => None,
    };
    if let Some(value) = value {
        *token = value;
        return true;
    }
    let var = token.clone();
    let clock = Clock::utc_now();
    let no_project = ProjectVars::default();
    if board.sheet_title_block().text_var_resolver(token, project.unwrap_or(&no_project), &clock, ExpandFlags::default()) {
        return true;
    }
    if project.is_some_and(|project| project.text_var_resolver(token, &clock)) {
        return true;
    }
    match board.properties.get(&var) {
        Some(value) => {
            *token = value.clone();
            true
        }
        None => false,
    }
}

/// `FOOTPRINT::ResolveTextVar`.
pub fn footprint_resolve(board: &Board, footprint: &Footprint, token: &mut String, depth: i32) -> bool {
    let mandatory = |id: FieldId| footprint.fields.iter().find(|field| field.id == id).map(|field| field_shown_text(board, footprint, field, depth + 1));
    match token.as_str() {
        "REFERENCE" => *token = mandatory(FieldId::Reference).unwrap_or_default(),
        "VALUE" => *token = mandatory(FieldId::Value).unwrap_or_default(),
        "LAYER" => *token = board.layer_name(footprint.layer),
        "FOOTPRINT_LIBRARY" => *token = footprint.fpid.library.clone(),
        "FOOTPRINT_NAME" => *token = footprint.fpid.item.clone(),
        pad_token if ["SHORT_NET_NAME(", "NET_NAME(", "NET_CLASS(", "PIN_NAME("].iter().any(|prefix| pad_token.starts_with(prefix)) => {
            let after = pad_token.split_once('(').map_or("", |(_, after)| after);
            let number = after.rsplit_once(')').map_or("", |(before, _)| before);
            let Some(pad) = footprint.pads.iter().find(|pad| pad.number == number) else {
                return board_resolve(board, token, depth + 1);
            };
            let net_name = board.net_name(pad.net);
            *token = if pad_token.starts_with("SHORT_NET_NAME") {
                net_name.rsplit('/').next().unwrap_or("").to_string()
            } else if pad_token.starts_with("NET_NAME") {
                net_name.to_string()
            } else if pad_token.starts_with("NET_CLASS") {
                board.project.as_ref().and_then(|project| project.net_classes.get(net_name)).map_or(DEFAULT.to_string(), String::clone)
            } else {
                pad.pin_function.clone()
            };
        }
        name => match footprint.fields.iter().find(|field| field.name() == name) {
            Some(field) => *token = field_shown_text(board, footprint, field, depth + 1),
            None => return board_resolve(board, token, depth + 1),
        },
    }
    true
}

fn resolve(board: &Board, footprint: Option<&Footprint>, layer: PcbLayerId, text: &str, depth: i32) -> String {
    let resolver = |token: &mut String| -> bool {
        if token == "LAYER" {
            *token = board.layer_name(layer);
            return true;
        }
        if footprint.is_some_and(|footprint| footprint_resolve(board, footprint, token, depth + 1)) {
            return true;
        }
        board_resolve(board, token, depth + 1)
    };
    let mut depth = depth;
    resolve_text_vars(text, Some(&resolver), &mut depth)
}

fn has_text_vars(text: &str) -> bool {
    text.contains("${") || text.contains("@{")
}

/// `PCB_TEXT::GetShownText( true, aDepth )`.
pub fn shown_text(board: &Board, footprint: Option<&Footprint>, text: &Text, depth: i32) -> String {
    let mut shown = unescape_string(&text.base.text);
    if has_text_vars(&shown) {
        shown = resolve(board, footprint, text.layer, &shown, depth);
    }
    restore_escaped_markers(&shown)
}

/// `PCB_FIELD::GetShownText`: the value of the current variant, else the field's text.
pub fn field_shown_text(board: &Board, footprint: &Footprint, field: &Field, depth: i32) -> String {
    let name = field.name();
    let variant_value = Some(&board.current_variant)
        .filter(|variant| !Board::is_default_variant(variant))
        .and_then(|variant| footprint.variant(variant))
        .and_then(|variant| variant.fields.get(&name));
    let mut shown = unescape_string(variant_value.unwrap_or(&field.text.base.text));
    if has_text_vars(&shown) {
        shown = resolve(board, Some(footprint), field.text.layer, &shown, depth);
    }
    restore_escaped_markers(&shown)
}

/// `EDA_SHAPE::GetCornersInSequence` of a text box.
fn corners_in_sequence(shape: &EdaShape, angle: EdaAngle) -> [V2; 4] {
    let angle = angle.normalized();
    let points: Vec<V2> = match shape.shape {
        ShapeType::Poly => poly_set_vertices(&shape.poly).collect(),
        _ => vec![shape.start, shape.end],
    };
    let (left, right) = (points.iter().map(|p| p.x).min().unwrap_or(0), points.iter().map(|p| p.x).max().unwrap_or(0));
    let (top, bottom) = (points.iter().map(|p| p.y).min().unwrap_or(0), points.iter().map(|p| p.y).max().unwrap_or(0));
    let corner = V2::new;
    if angle == ANGLE_0 {
        return [corner(left, top), corner(right, top), corner(right, bottom), corner(left, bottom)];
    } else if angle == ANGLE_90 {
        return [corner(left, bottom), corner(left, top), corner(right, top), corner(right, bottom)];
    } else if angle == ANGLE_180 {
        return [corner(right, bottom), corner(left, bottom), corner(left, top), corner(right, top)];
    } else if angle == ANGLE_270 {
        return [corner(right, top), corner(right, bottom), corner(left, bottom), corner(left, top)];
    }
    let mut corners: Vec<V2> = poly_set_vertices(&shape.poly).collect();
    while corners.len() < 4 {
        let last = corners.last().copied().unwrap_or_default();
        corners.push(last + V2::new(10, 10));
    }
    let pick = |better: fn(V2, V2) -> bool| corners.iter().copied().fold(corners[0], |best, c| if better(c, best) { c } else { best });
    let (min_x, max_x) = (pick(|c, m| c.x < m.x), pick(|c, m| c.x > m.x));
    let (min_y, max_y) = (pick(|c, m| c.y < m.y), pick(|c, m| c.y > m.y));
    if angle < ANGLE_90 {
        [min_x, min_y, max_x, max_y]
    } else if angle < ANGLE_180 {
        [max_y, min_x, min_y, max_x]
    } else if angle < ANGLE_270 {
        [max_x, max_y, min_x, min_y]
    } else {
        [min_y, max_x, max_y, min_x]
    }
}

fn linebreak(textbox: &TextBox, text: &str, pen_width: i32) -> String {
    let t = &textbox.text;
    let corners = corners_in_sequence(&textbox.shape, t.angle);
    let mut column_width = (corners[1] - corners[0]).euclidean_norm();
    if t.angle.normalized() == ANGLE_0 || t.angle.normalized() == ANGLE_180 {
        column_width -= textbox.margin_left + textbox.margin_right;
    } else {
        column_width -= textbox.margin_top + textbox.margin_bottom;
    }
    get_font(&t.font_name, t.bold, t.italic, &[]).linebreak_text(text, column_width, t.size, pen_width, t.bold, t.italic)
}

/// `PCB_TEXTBOX::GetShownText( true, aDepth )`.
pub fn textbox_shown_text(board: &Board, footprint: Option<&Footprint>, textbox: &TextBox, depth: i32) -> String {
    let mut shown = unescape_string(&textbox.text.text);
    if has_text_vars(&shown) {
        shown = resolve(board, footprint, textbox.layer, &shown, depth);
    }
    restore_escaped_markers(&linebreak(textbox, &shown, textbox.text.stroke_width))
}

/// `PCB_TABLECELL::GetShownText( true, aDepth )` of the cell at `index` of `table`.
pub fn table_cell_shown_text(board: &Board, footprint: Option<&Footprint>, table: &Table, index: usize, depth: i32) -> String {
    let cell = &table.cells[index].textbox;
    let columns = table.col_count.max(1) as usize;
    let (row, column) = (index / columns, index % columns);
    let resolver = |token: &mut String| -> bool {
        match token.as_str() {
            "ROW" => *token = (row + 1).to_string(),
            "COL" => *token = (column + 1).to_string(),
            "ADDR" => *token = format!("{}{}", char::from(b'A' + (column % 26) as u8), row + 1),
            "LAYER" => *token = board.layer_name(cell.layer),
            _ => {
                return footprint.is_some_and(|footprint| footprint_resolve(board, footprint, token, depth + 1))
                    || board_resolve(board, token, depth + 1);
            }
        }
        true
    };
    let mut shown = unescape_string(&cell.text.text);
    if has_text_vars(&shown) {
        let mut depth = depth;
        shown = resolve_text_vars(&shown, Some(&resolver), &mut depth);
    }
    restore_escaped_markers(&linebreak(cell, &shown, cell.text.effective_pen_width()))
}
