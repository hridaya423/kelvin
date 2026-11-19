// Port of KiCad 10.0.8 pcbnew/dialogs/panel_setup_tracks_and_vias.cpp.

use kelvin_engine::core::setup::check_via;
use kelvin_engine::libeval::units::EdaUnits;
use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit};
use serde_json::{Value, json};

use super::fields::{INPUT_W, Length, input, units_label};
use super::{Body, Fault, body_mut};
use crate::shell::{State, icons};
use crate::theme::text as ty;

/// The three grids of the page, with their argument, title, and columns.
const GRIDS: [(&str, &str, &[(&str, &str)]); 3] = [
    ("track_widths", "Tracks", &[("width", "Width")]),
    ("via_dimensions", "Vias", &[("diameter", "Diameter"), ("drill", "Hole")]),
    ("diff_pair_dimensions", "Differential Pairs", &[("width", "Width"), ("gap", "Gap"), ("via_gap", "Via Gap")]),
];

pub struct Draft {
    pub grids: [Vec<Vec<Length>>; 3],
}

fn draft(s: &mut State) -> &mut Draft {
    match body_mut(s) {
        Body::Sizes(d) => d,
        _ => unreachable!("the current page is Pre-defined Sizes"),
    }
}

impl Draft {
    pub fn load(value: &Value, units: EdaUnits) -> Draft {
        let grids = GRIDS.map(|(arg, _, columns)| {
            value[arg]
                .as_array()
                .into_iter()
                .flatten()
                .map(|entry| {
                    columns
                        .iter()
                        .map(|(key, _)| Length::new(if columns.len() == 1 { entry.as_i64() } else { entry[*key].as_i64() }, units))
                        .collect()
                })
                .collect()
        });
        Draft { grids }
    }

    /// `Validate` and then `TransferDataFromWindow`: a row whose first cell is empty is left out.
    pub fn args(&self, units: EdaUnits) -> Result<Value, (String, String)> {
        let rows = |grid: usize| self.grids[grid].iter().enumerate().filter(|(_, cells)| !cells[0].edit.text.trim().is_empty());
        let tracks: Vec<Value> = rows(0).map(|(_, cells)| json!(cells[0].get(units))).collect();
        let mut vias = Vec::new();
        for (index, cells) in self.grids[1].iter().enumerate() {
            let (diameter, drill) = (cells[0].get(units), cells[1].get(units));
            check_via(diameter, drill).map_err(|(on_drill, message)| (format!("via_dimensions[{index}].{}", if on_drill { "drill" } else { "diameter" }), message.to_owned()))?;
            if diameter.is_some() {
                vias.push(json!({ "diameter": diameter, "drill": drill }));
            }
        }
        let mut pairs = Vec::new();
        for (index, cells) in self.grids[2].iter().enumerate() {
            let (width, gap, via_gap) = (cells[0].get(units), cells[1].get(units), cells[2].get(units));
            if width.is_some() && gap.is_none() {
                return Err((format!("diff_pair_dimensions[{index}].gap"), "No differential pair gap defined.".to_owned()));
            }
            if width.is_some() {
                pairs.push(json!({ "width": width, "gap": gap, "via_gap": via_gap }));
            }
        }
        Ok(json!({ "track_widths": tracks, "via_dimensions": vias, "diff_pair_dimensions": pairs }))
    }

    pub fn view(&self, s: &State, k: &Kit, fault: Option<&Fault>, units: EdaUnits) -> El {
        let c = &s.theme.c;
        let sections = GRIDS.iter().enumerate().map(|(g, (arg, title, columns))| {
            let header = row().gap(8.0).children(columns.iter().map(|(_, name)| text(format!("{name} ({})", units_label(units))).font(ty::MICRO).color(c.ink_muted).w(INPUT_W)));
            let rows = self.grids[g].iter().enumerate().map(move |(r, cells)| {
                row()
                    .key(format!("{arg}-{r}"))
                    .gap(8.0)
                    .items_center()
                    .children(cells.iter().enumerate().map(|(col_index, cell)| {
                        let field = format!("{arg}[{r}].{}", columns[col_index].0);
                        let invalid = fault.is_some_and(|f| f.field == field);
                        input(k, &cell.edit, field, invalid, INPUT_W, move |s: &mut State| &mut draft(s).grids[g][r][col_index].edit)
                    }))
                    .child(
                        IconButton::new(&icons::REMOVE)
                            .variant(IconButtonVariant::Ghost)
                            .label(format!("Delete {title} row"))
                            .on_press(move |s: &mut State| {
                                draft(s).grids[g].remove(r);
                            })
                            .build(k),
                    )
            });
            let count = columns.len();
            col()
                .gap(8.0)
                .child(text(*title).font(ty::LABEL_STRONG).color(c.ink))
                .children((!self.grids[g].is_empty()).then_some(header))
                .children(rows)
                .child(
                    row().child(
                        Button::new(format!("Add {}", title.trim_end_matches('s')))
                            .icon(&icons::ADD)
                            .variant(ButtonVariant::Ghost)
                            .on_press(move |s: &mut State| {
                                let units = super::dialog(s).units;
                                draft(s).grids[g].push((0..count).map(|_| Length::new(None, units)).collect());
                            })
                            .build(k),
                    ),
                )
        });
        col().gap(24.0).children(sections)
    }
}
