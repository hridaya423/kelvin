// Port of KiCad 10.0.8 eeschema/dialogs/dialog_lib_edit_pin_table.cpp (PIN_TABLE_DATA_MODEL: RebuildRows, GetValue of a row of pins, SetValue of the Number column of a group).

use std::collections::HashSet;

use kelvin_engine::sch::pin_numbers::compare;

use super::{BODY, Draft, NAME, NUMBER, PinTable, UNIT, X, Y};

pub const MIXED: &str = "-- mixed values --";

const PIN_STEP_NM_PER_MIL: i64 = 25_400;

impl PinTable {
    fn included(&self, at: usize) -> bool {
        let draft = &self.rows[at];
        let number = |column: usize| draft.cells[column].parse::<i32>().unwrap_or(0);
        draft.id.is_none()
            || ((!self.by_unit || [0, self.current_unit].contains(&number(UNIT)))
                && (!self.by_body || [0, 1].contains(&number(BODY)))
                && (!self.by_selection || draft.id.as_ref().is_some_and(|id| self.selection.contains(id))))
    }

    pub fn rebuild(&mut self, group_by_name: bool, group_rows: Option<&[usize]>) {
        let candidates: Option<HashSet<usize>> = group_rows.map(|rows| rows.iter().flat_map(|&row| self.layout[row].iter().copied()).collect());
        let mut layout: Vec<Vec<usize>> = if candidates.is_some() { vec![Vec::new()] } else { Vec::new() };
        for at in (0..self.rows.len()).filter(|&at| self.included(at)) {
            let target = if group_by_name {
                layout.iter().position(|row| row.first().is_some_and(|&first| self.rows[first].cells[NAME] == self.rows[at].cells[NAME]))
            } else {
                candidates.as_ref().filter(|candidates| candidates.contains(&at)).map(|_| 0)
            };
            match target {
                Some(row) => layout[row].push(at),
                None => layout.push(vec![at]),
            }
        }
        layout.retain(|row| !row.is_empty());
        for row in &mut layout {
            row.sort_by(|&a, &b| compare(&self.rows[a].cells[NUMBER], &self.rows[b].cells[NUMBER]).cmp(&0));
        }
        if candidates.is_none() {
            layout.sort_by(|a, b| compare(&self.joined_numbers(a), &self.joined_numbers(b)).cmp(&0));
        }
        self.layout = layout;
        self.marked.clear();
        self.active.0 = self.active.0.min(self.layout.len().saturating_sub(1));
    }

    fn joined_numbers(&self, row: &[usize]) -> String {
        row.iter().map(|&at| self.rows[at].cells[NUMBER].as_str()).collect::<Vec<_>>().join(", ")
    }

    pub fn row_value(&self, row: usize, column: usize) -> (String, bool) {
        let drafts = &self.layout[row];
        if column == NUMBER {
            return (self.joined_numbers(drafts), false);
        }
        let first = &self.rows[drafts[0]].cells[column];
        if drafts.iter().any(|&at| self.rows[at].cells[column] != *first) {
            (String::new(), true)
        } else {
            (first.clone(), false)
        }
    }

    pub fn row_text(&self, row: usize, column: usize) -> String {
        match self.row_value(row, column) {
            (_, true) => MIXED.to_owned(),
            (raw, false) => self.shown_text(column, &raw),
        }
    }

    pub fn row_changed(&self, row: usize, column: usize) -> bool {
        self.layout[row].iter().any(|&at| {
            let draft = &self.rows[at];
            draft.id.is_none() || draft.cells[column] != draft.original[column]
        })
    }

    pub fn row_is_duplicate(&self, row: usize) -> bool {
        self.layout[row].iter().any(|&at| self.is_duplicate(at))
    }

    pub(super) fn set_row(&mut self, row: usize, column: usize, value: &str) {
        for &at in &self.layout[row] {
            self.rows[at].cells[column] = value.to_owned();
        }
    }

    pub(super) fn remove_rows(&mut self, rows: &[usize]) {
        let gone: Vec<usize> = rows.iter().flat_map(|&row| self.layout[row].iter().copied()).collect();
        self.remove_drafts(gone);
        self.marked.clear();
        self.active.0 = self.active.0.min(self.layout.len().saturating_sub(1));
    }

    fn remove_drafts(&mut self, mut gone: Vec<usize>) {
        gone.sort_unstable();
        gone.dedup();
        for &at in gone.iter().rev() {
            if let Some(id) = self.rows.remove(at).id {
                self.removed.push(id);
            }
        }
        let moved = |at: usize| at - gone.iter().filter(|&&g| g < at).count();
        for row in &mut self.layout {
            row.retain(|at| !gone.contains(at));
            for at in row.iter_mut() {
                *at = moved(*at);
            }
        }
        self.layout.retain(|row| !row.is_empty());
    }

    pub(super) fn renumber_row(&mut self, row: usize, value: &str) {
        let mut tokens: Vec<&str> = value.split(',').map(str::trim).collect();
        if tokens.last().is_some_and(|last| last.is_empty()) {
            tokens.pop();
        }
        let mut pins = self.layout[row].clone();
        for (i, token) in tokens.iter().enumerate() {
            if i < pins.len() {
                self.rows[pins[i]].cells[NUMBER] = (*token).to_owned();
            } else {
                let last = self.rows[*pins.last().expect("a row holds a pin")].cells.clone();
                let mut draft = self.new_draft();
                draft.cells[NUMBER] = (*token).to_owned();
                for column in [NAME, 2, 3, 4, UNIT] {
                    draft.cells[column] = last[column].clone();
                }
                let step = self.pin_step * PIN_STEP_NM_PER_MIL;
                let (x, y) = (last[X].parse::<i64>().unwrap_or_default(), last[Y].parse::<i64>().unwrap_or_default());
                let (x, y) = if ["left", "right"].contains(&last[4].as_str()) { (x, y - step) } else { (x + step, y) };
                draft.cells[X] = x.to_string();
                draft.cells[Y] = y.to_string();
                self.rows.push(draft);
                pins.push(self.rows.len() - 1);
            }
        }
        let kept = tokens.len();
        let dropped: Vec<usize> = pins.split_off(kept.min(pins.len()));
        self.layout[row] = pins;
        if !dropped.is_empty() {
            self.remove_drafts(dropped);
        }
        self.layout.retain(|row| !row.is_empty());
    }

    pub(super) fn new_draft(&self) -> Draft {
        let unit = if self.units > 1 { self.current_unit.to_string() } else { "1".to_owned() };
        let cells = [self.next_number(), String::new(), "input".into(), "line".into(), "right".into(), "1270000".into(), "1270000".into(), "2540000".into(), "0".into(), "0".into(), "true".into(), unit, "1".into()];
        Draft { id: None, cells: cells.to_vec(), original: Vec::new() }
    }

    fn next_number(&self) -> String {
        self.rows.iter().filter_map(|draft| draft.cells[NUMBER].parse::<u32>().ok()).max().map_or(1, |largest| largest + 1).to_string()
    }
}
