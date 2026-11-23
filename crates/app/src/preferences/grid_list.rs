// Port of KiCad 10.0.8 common/dialogs/panel_grid_settings.cpp (OnAddGrid, OnEditGrid, OnRemoveGrid, OnMoveGridUp, OnMoveGridDown, RebuildGridSizes) and common/dialogs/dialog_grid_settings.cpp (the grid form).

use kelvin_engine::settings::grid_settings::Grid;
use rune::TextEdit;
use serde_json::Value;

use super::pages::{File, PAGES};
use super::{Preferences, panel};
use crate::shell::State;
use crate::shell::model::Units;
use crate::shell::palette::form::{exact_length, length_nm};

const LIST: &str = "window.grid.sizes";
const INDEX_PATHS: [&str; 8] = [
    "window.grid.last_size_idx",
    "window.grid.fast_grid_1",
    "window.grid.fast_grid_2",
    "window.grid.override_connected_idx",
    "window.grid.override_wires_idx",
    "window.grid.override_vias_idx",
    "window.grid.override_text_idx",
    "window.grid.override_graphics_idx",
];
const MIN_MM: f64 = 0.001;
const MAX_MM: f64 = 1000.0;

pub struct GridForm {
    pub editing: Option<usize>,
    pub name: TextEdit,
    pub x: TextEdit,
    pub y: TextEdit,
    pub linked: bool,
    pub error: Option<String>,
}

fn shown_size(size: &str, units: Units) -> String {
    let suffix = match units {
        Units::Mm => "mm",
        Units::Mil => "mil",
        Units::Inch => "in",
    };
    format!("{} {suffix}", exact_length(crate::shell::grid_nm(size), units))
}

pub fn label_of(grid: &Grid, units: Units) -> String {
    let size = if grid.x == grid.y { shown_size(&grid.x, units) } else { format!("{} x {}", shown_size(&grid.x, units), shown_size(&grid.y, units)) };
    if grid.name.is_empty() { size } else { format!("{}: {size}", grid.name) }
}

fn plain_millimetres(value: f64) -> String {
    let text = format!("{value:.6}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn clamp_index(preferences: &Preferences, file: File, path: &str, len: usize) -> usize {
    let index = preferences.number_of(file, path);
    usize::try_from(index).ok().filter(|&index| index < len).unwrap_or(0)
}

fn store(preferences: &mut Preferences, file: File, old: &[Grid], new: Vec<Grid>) {
    let remembered: Vec<(&'static str, Option<&Grid>)> = INDEX_PATHS
        .iter()
        .map(|&path| {
            let index = usize::try_from(preferences.number_of(file, path)).ok().filter(|&index| index < old.len()).unwrap_or(0);
            (path, old.get(index))
        })
        .collect();
    let remapped: Vec<(&'static str, usize)> = remembered.into_iter().map(|(path, grid)| (path, grid.and_then(|grid| new.iter().position(|other| other == grid)).unwrap_or(0))).collect();
    preferences.put(file, LIST, Value::Array(new.iter().map(|grid| serde_json::json!({ "name": grid.name, "x": grid.x, "y": grid.y })).collect()));
    for (path, index) in remapped {
        preferences.put(file, path, Value::from(index));
    }
}

fn duplicate(list: &[Grid], grid: &Grid, units: Units) -> Option<String> {
    list.iter().find(|other| *other == grid).map(|other| format!("Grid size '{}' already exists.", label_of(other, units)))
}

impl Preferences {
    fn grid_file(&self) -> File {
        PAGES[self.page].file
    }
}

pub fn name_of(s: &mut State) -> &mut TextEdit {
    &mut form(s).name
}

pub fn x_of(s: &mut State) -> &mut TextEdit {
    &mut form(s).x
}

pub fn y_of(s: &mut State) -> &mut TextEdit {
    &mut form(s).y
}

fn form(s: &mut State) -> &mut GridForm {
    panel(s).grid_form.as_mut().expect("the grid form is open")
}

impl State {
    pub fn grid_list_select(&mut self, index: usize) {
        panel(self).grid_selected = index;
    }

    pub fn grid_list_add(&mut self) {
        panel(self).grid_form = Some(GridForm { editing: None, name: TextEdit::new(""), x: TextEdit::new(""), y: TextEdit::new(""), linked: true, error: None });
    }

    pub fn grid_list_edit(&mut self) {
        let units = self.doc.cursor.units;
        let preferences = panel(self);
        let list = preferences.grid_list(preferences.grid_file());
        let Some(grid) = list.get(preferences.grid_selected) else { return };
        let linked = grid.x == grid.y;
        let millimetres = |size: &str| exact_length(crate::shell::grid_nm(size), units);
        preferences.grid_form = Some(GridForm {
            editing: Some(preferences.grid_selected),
            name: TextEdit::new(grid.name.clone()),
            x: TextEdit::new(millimetres(&grid.x)),
            y: TextEdit::new(if linked { String::new() } else { millimetres(&grid.y) }),
            linked,
            error: None,
        });
    }

    pub fn grid_form_linked(&mut self) {
        let form = form(self);
        form.linked = !form.linked;
    }

    pub fn grid_form_cancel(&mut self) {
        panel(self).grid_form = None;
    }

    pub fn grid_form_ok(&mut self) {
        let units = self.doc.cursor.units;
        let preferences = panel(self);
        let file = preferences.grid_file();
        let Some(form) = preferences.grid_form.as_mut() else { return };
        let parse = |text: &str| length_nm(text.trim(), units).map(|nm| nm as f64 / 1e6).filter(|value| (MIN_MM..=MAX_MM).contains(value));
        let Some(x) = parse(&form.x.text) else {
            form.error = Some("Grid size X out of range.".to_owned());
            return;
        };
        let y = if form.linked { Some(x) } else { parse(&form.y.text) };
        let Some(y) = y else {
            form.error = Some("Grid size Y out of range.".to_owned());
            return;
        };
        let grid = Grid::new(form.name.text.trim(), &plain_millimetres(x), &plain_millimetres(y));
        let editing = form.editing;
        let old = preferences.grid_list(file);
        if editing.is_some_and(|row| old.get(row) == Some(&grid)) {
            preferences.grid_form = None;
            return;
        }
        if let Some(message) = duplicate(&old, &grid, units) {
            preferences.grid_form.as_mut().expect("the form is open").error = Some(message);
            return;
        }
        let mut new = old.clone();
        let row = match editing {
            Some(row) => {
                new[row] = grid;
                row
            }
            None => {
                let row = clamp_index(preferences, file, "window.grid.last_size_idx", old.len());
                new.insert(row, grid);
                row
            }
        };
        store(preferences, file, &old, new);
        preferences.put(file, "window.grid.last_size_idx", Value::from(row));
        preferences.grid_selected = row;
        preferences.grid_form = None;
    }

    pub fn grid_list_remove(&mut self) {
        let preferences = panel(self);
        let file = preferences.grid_file();
        let old = preferences.grid_list(file);
        let row = preferences.grid_selected;
        if old.len() <= 1 || row >= old.len() {
            return;
        }
        let mut new = old.clone();
        new.remove(row);
        store(preferences, file, &old, new);
        preferences.grid_selected = row.saturating_sub(1);
    }

    pub fn grid_list_move(&mut self, up: bool) {
        let preferences = panel(self);
        let file = preferences.grid_file();
        let old = preferences.grid_list(file);
        let row = preferences.grid_selected;
        let other = if up { row.checked_sub(1) } else { Some(row + 1).filter(|&other| other < old.len()) };
        let Some(other) = other.filter(|_| row < old.len()) else { return };
        let mut new = old.clone();
        new.swap(row, other);
        store(preferences, file, &old, new);
        preferences.grid_selected = other;
    }
}
