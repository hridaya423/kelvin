// Port of KiCad 10.0.8 common/dialogs/panel_setup_netclasses.cpp: the class grid as a list and the fields of the
// selected class, the columns that each editor shows by default, and the pattern assignments.

use kelvin_engine::core::setup::{LINE_STYLES, NetClassRow, check_net_classes};
use kelvin_engine::libeval::units::EdaUnits;
use crate::shell::inspector::color::{self, Host, Picker};
use kelvin_engine::pcb::length_delay::tuning_profiles::read_tuning_profiles;
use kelvin_engine::settings::color4d::Color4d;
use rune::color::srgb_decode;
use rune::{Color, Cursor, El, TextEdit, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit, Select, glyphs};
use serde_json::{Value, json};

use super::fields::{INPUT_W, Length, input, labelled_at, units_label};
use super::{Body, Fault, body_mut, dialog, toggle_menu};
use crate::shell::{State, icons};
use crate::theme::{Colors, radius, space, text as ty};

const DEFAULT: &str = "Default";
const LIST_W: f32 = 200.0;
const FORM_LABEL_W: f32 = 112.0;
const LENGTHS: [(&str, &str, bool); 10] = [
    ("clearance", "Clearance", true),
    ("track_width", "Track Width", true),
    ("via_diameter", "Via Size", true),
    ("via_drill", "Via Hole", true),
    ("microvia_diameter", "uVia Size", true),
    ("microvia_drill", "uVia Hole", true),
    ("diff_pair_width", "DP Width", true),
    ("diff_pair_gap", "DP Gap", true),
    ("wire_width", "Wire Thickness", false),
    ("bus_width", "Bus Thickness", false),
];

pub struct Class {
    pub name: TextEdit,
    pub lengths: Vec<Length>,
    pub tuning_profile: TextEdit,
    pub pcb_color: String,
    pub schematic_color: String,
    pub line_style: Option<i64>,
}

pub struct Pattern {
    pub pattern: TextEdit,
    pub netclass: String,
}

pub struct Draft {
    pub classes: Vec<Class>,
    pub patterns: Vec<Pattern>,
    pub selected: usize,
    pub schematic: bool,
    saved_colors: Vec<(String, String)>,
}

fn draft(s: &mut State) -> &mut Draft {
    match body_mut(s) {
        Body::NetClasses(d) => d,
        _ => unreachable!("the current page is Net Classes"),
    }
}

const NO_PROFILE: &str = "(none)";

fn tuning_profile_choices(board_profiles: &[String], current: &str) -> Vec<String> {
    let mut choices = vec![NO_PROFILE.to_owned()];
    choices.extend(board_profiles.iter().cloned());
    if !current.is_empty() && !choices.iter().any(|choice| choice == current) {
        choices.push(current.to_owned());
    }
    choices
}

fn length_of(row: &NetClassRow, key: &str) -> Option<i64> {
    match key {
        "clearance" => row.clearance,
        "track_width" => row.track_width,
        "via_diameter" => row.via_diameter,
        "via_drill" => row.via_drill,
        "microvia_diameter" => row.microvia_diameter,
        "microvia_drill" => row.microvia_drill,
        "diff_pair_width" => row.diff_pair_width,
        "diff_pair_gap" => row.diff_pair_gap,
        "wire_width" => row.wire_width,
        _ => row.bus_width,
    }
}

impl Draft {
    pub fn load(value: &Value, units: EdaUnits, schematic: bool) -> Draft {
        let rows: Vec<NetClassRow> = serde_json::from_value(value["classes"].clone()).expect("the setup query writes net class rows");
        let classes = rows
            .iter()
            .map(|row| Class {
                name: TextEdit::new(&row.name),
                lengths: LENGTHS.iter().map(|(key, _, _)| Length::new(length_of(row, key), units)).collect(),
                tuning_profile: TextEdit::new(&row.tuning_profile),
                pcb_color: row.pcb_color.clone(),
                schematic_color: row.schematic_color.clone(),
                line_style: row.line_style,
            })
            .collect();
        let patterns = value["patterns"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| Pattern { pattern: TextEdit::new(p["pattern"].as_str().unwrap_or_default()), netclass: p["netclass"].as_str().unwrap_or_default().to_owned() })
            .collect();
        let saved_colors = rows.iter().map(|row| (row.name.clone(), row.schematic_color.clone())).collect();
        Draft { classes, patterns, selected: 0, schematic, saved_colors }
    }

    fn rows(&self, units: EdaUnits) -> Vec<NetClassRow> {
        self.classes
            .iter()
            .map(|class| {
                let get = |key: &str| class.lengths[LENGTHS.iter().position(|(k, _, _)| *k == key).expect("a length column")].get(units);
                NetClassRow {
                    name: class.name.text.trim().to_owned(),
                    clearance: get("clearance"),
                    track_width: get("track_width"),
                    via_diameter: get("via_diameter"),
                    via_drill: get("via_drill"),
                    microvia_diameter: get("microvia_diameter"),
                    microvia_drill: get("microvia_drill"),
                    diff_pair_width: get("diff_pair_width"),
                    diff_pair_gap: get("diff_pair_gap"),
                    tuning_profile: class.tuning_profile.text.clone(),
                    pcb_color: class.pcb_color.clone(),
                    wire_width: get("wire_width"),
                    bus_width: get("bus_width"),
                    schematic_color: class.schematic_color.clone(),
                    line_style: class.line_style,
                }
            })
            .collect()
    }

    pub fn args(&self, units: EdaUnits) -> Result<Value, (String, String)> {
        let rows = self.rows(units);
        check_net_classes(&rows, units).map_err(|(row, column, message)| (format!("classes[{row}].{column}"), message))?;
        let patterns: Vec<Value> = self.patterns.iter().map(|p| json!({ "pattern": p.pattern.text, "netclass": p.netclass })).collect();
        Ok(json!({ "classes": rows, "patterns": patterns }))
    }

    pub fn view(&self, s: &State, k: &Kit, fault: Option<&Fault>, units: EdaUnits, layer: &mut Vec<El>) -> El {
        let c = &s.theme.c;
        if let Some(picker) = s.ui.layer_picker.as_ref().filter(|picker| matches!(picker.host, Host::NetClass(..))) {
            layer.push(row().key("netclass-picker-scrim").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).items_center().justify_center().modal(true, |s: &mut State| s.ui.layer_picker = None).child(color::view(picker, &s.theme)));
        }
        let selected = fault.and_then(|f| f.field.strip_prefix("classes[")?.split(']').next()?.parse().ok()).unwrap_or(self.selected).min(self.classes.len() - 1);
        col()
            .gap(24.0)
            .child(row().gap(20.0).items_start().child(self.list(c, k, selected)).child(self.form(s, k, fault, units, selected, layer)))
            .child(self.patterns_view(s, k, layer))
    }

    fn list(&self, c: &Colors, k: &Kit, selected: usize) -> El {
        let rows = self.classes.iter().enumerate().map(|(i, class)| {
            let on = i == selected;
            row()
                .key(format!("netclass-{i}"))
                .h(space::ROW_H)
                .px(space::ROW_PAD)
                .items_center()
                .radius(radius::ROW)
                .fill(if on { c.active } else { Color::TRANSPARENT })
                .hover(if on { c.active } else { c.hover }).press(c.pressed)
                .cursor(Cursor::Pointer)
                .role("option")
                .label(class.name.text.clone())
                .on_press(move |s: &mut State| {
                    let d = dialog(s);
                    d.fault = None;
                    draft(s).selected = i;
                })
                .child(text(class.name.text.clone()).font(if on { ty::LABEL_STRONG } else { ty::LABEL }).color(c.ink).max_lines(1).truncate())
        });
        let default = self.classes.get(selected).is_some_and(|class| class.name.text == DEFAULT);
        let last_other = self.classes.len().saturating_sub(2);
        let actions = row()
            .gap(2.0)
            .child(
                IconButton::new(&icons::ADD)
                    .variant(IconButtonVariant::Ghost)
                    .label("Add Net Class")
                    .on_press(|s: &mut State| {
                        let units = dialog(s).units;
                        let d = draft(s);
                        let at = d.classes.len() - 1;
                        d.classes.insert(at, Class {
                            name: TextEdit::new(""),
                            lengths: LENGTHS.iter().map(|_| Length::new(None, units)).collect(),
                            tuning_profile: TextEdit::new(""),
                            pcb_color: String::new(),
                            schematic_color: String::new(),
                            line_style: None,
                        });
                        d.selected = at;
                    })
                    .build(k),
            )
            .child(
                IconButton::new(&icons::REMOVE)
                    .variant(IconButtonVariant::Ghost)
                    .label("Delete Net Class")
                    .disabled(default)
                    .on_press(move |s: &mut State| {
                        let d = draft(s);
                        d.classes.remove(selected);
                        d.selected = selected.min(d.classes.len() - 1);
                    })
                    .build(k),
            )
            .child(spacer())
            .child(
                IconButton::new(&glyphs::CHEVRON_UP)
                    .variant(IconButtonVariant::Ghost)
                    .label("Move Up")
                    .disabled(default || selected == 0)
                    .on_press(move |s: &mut State| {
                        let d = draft(s);
                        d.classes.swap(selected, selected - 1);
                        d.selected = selected - 1;
                    })
                    .build(k),
            )
            .child(
                IconButton::new(&glyphs::CHEVRON_DOWN)
                    .variant(IconButtonVariant::Ghost)
                    .label("Move Down")
                    .disabled(default || selected >= last_other)
                    .on_press(move |s: &mut State| {
                        let d = draft(s);
                        d.classes.swap(selected, selected + 1);
                        d.selected = selected + 1;
                    })
                    .build(k),
            );
        let help = if self.schematic { "Set color to transparent to use KiCad default color." } else { "Set color to transparent to use layer default color." };
        let import = (!self.schematic).then(|| {
            row().child(Button::new("Import colors from schematic").variant(ButtonVariant::Ghost).on_press(|s: &mut State| draft(s).import_colors()).build(k))
        });
        col()
            .key("netclass-list")
            .w(LIST_W)
            .gap(6.0)
            .child(text("Netclasses").font(ty::MICRO).color(c.ink_muted))
            .child(col().padding(4.0).radius(radius::PANEL).border(0.5, c.edge).children(rows))
            .child(actions)
            .child(text(help).font(ty::LABEL).color(c.ink_muted).wrap())
            .children(import)
    }

    fn import_colors(&mut self) {
        let last = self.classes.len() - 1;
        for class in &mut self.classes[..last] {
            if let Some((_, color)) = self.saved_colors.iter().find(|(name, _)| *name == class.name.text) {
                class.pcb_color = color.clone();
            }
        }
    }

    fn form(&self, s: &State, k: &Kit, fault: Option<&Fault>, units: EdaUnits, selected: usize, layer: &mut Vec<El>) -> El {
        let c = &s.theme.c;
        let class = &self.classes[selected];
        let default = class.name.text == DEFAULT;
        let unit = units_label(units);
        let invalid = |column: &str| fault.is_some_and(|f| f.field == format!("classes[{selected}].{column}"));
        let name = if default {
            text(DEFAULT).font(ty::BODY).color(c.ink_muted).h(28.0)
        } else {
            input(k, &class.name, format!("classes[{selected}].name"), invalid("name"), 220.0, move |s: &mut State| &mut draft(s).classes[selected].name)
        };
        let mut rows = vec![field_row(c, "Name", name, None)];
        for (index, (key, label, board)) in LENGTHS.iter().enumerate() {
            if *board == self.schematic {
                continue;
            }
            let field = input(k, &class.lengths[index].edit, format!("classes[{selected}].{key}"), invalid(key), INPUT_W, move |s: &mut State| &mut draft(s).classes[selected].lengths[index].edit);
            rows.push(field_row(c, label, field, Some(unit)));
        }
        if self.schematic {
            let menu = dialog_menu(s);
            let open = menu == Some("netclass-line-style");
            let current = class.line_style.and_then(|i| LINE_STYLES.get(i as usize)).copied();
            let style = Select::new("netclass-line-style", &LINE_STYLES)
                .width(INPUT_W + 40.0)
                .current(current)
                .placeholder("Default")
                .label("Line Style")
                .open(open)
                .on_toggle(|s: &mut State| toggle_menu(s, "netclass-line-style"))
                .on_close(|s: &mut State| dialog(s).menu = None)
                .on_choose(move |s: &mut State, choice, _| {
                    dialog(s).menu = None;
                    draft(s).classes[selected].line_style = LINE_STYLES.iter().position(|l| *l == choice).map(|i| i as i64);
                })
                .build(k, layer);
            rows.push(field_row(c, "Color", color_field(c, k, &class.schematic_color, selected, true), None));
            rows.push(field_row(c, "Line Style", style, None));
        } else {
            let board_profiles = profile_names(s);
            let choices = tuning_profile_choices(&board_profiles, &class.tuning_profile.text);
            let current = if class.tuning_profile.text.is_empty() { NO_PROFILE } else { class.tuning_profile.text.as_str() };
            let profile = Select::new("netclass-tuning", &choices)
                .width(220.0)
                .current(Some(current))
                .label("Tuning Profile")
                .open(dialog_menu(s) == Some("netclass-tuning"))
                .on_toggle(|s: &mut State| toggle_menu(s, "netclass-tuning"))
                .on_close(|s: &mut State| dialog(s).menu = None)
                .on_choose(move |s: &mut State, choice, _| {
                    dialog(s).menu = None;
                    draft(s).classes[selected].tuning_profile = TextEdit::new(if choice == NO_PROFILE { "" } else { choice });
                })
                .build(k, layer);
            rows.push(field_row(c, "Tuning Profile", profile, None));
            rows.push(field_row(c, "PCB Color", color_field(c, k, &class.pcb_color, selected, false), None));
        }
        col().key(format!("netclass-form-{selected}")).gap(8.0).grow(1.0).min_w(0.0).children(rows)
    }

    fn patterns_view(&self, s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
        let c = &s.theme.c;
        let names: Vec<String> = self.classes.iter().map(|class| class.name.text.clone()).collect();
        let menu = dialog_menu(s).map(str::to_owned);
        let rows: Vec<El> = self
            .patterns
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let key = format!("pattern-class-{i}");
                let netclass = Select::new(key.clone(), &names)
                    .width(200.0)
                    .current(Some(p.netclass.as_str()))
                    .label("Net Class")
                    .open(menu.as_deref() == Some(key.as_str()))
                    .on_toggle({
                        let key = key.clone();
                        move |s: &mut State| toggle_menu(s, &key)
                    })
                    .on_close(|s: &mut State| dialog(s).menu = None)
                    .on_choose(move |s: &mut State, choice, _| {
                        dialog(s).menu = None;
                        draft(s).patterns[i].netclass = choice.to_owned();
                    })
                    .build(k, layer);
                row()
                    .key(format!("pattern-{i}"))
                    .gap(8.0)
                    .items_center()
                    .child(input(k, &p.pattern, format!("pattern-{i}-text"), false, 300.0, move |s: &mut State| &mut draft(s).patterns[i].pattern))
                    .child(netclass)
                    .child(
                        IconButton::new(&icons::REMOVE)
                            .variant(IconButtonVariant::Ghost)
                            .label("Delete Assignment")
                            .on_press(move |s: &mut State| {
                                draft(s).patterns.remove(i);
                            })
                            .build(k),
                    )
            })
            .collect();
        let empty = rows.is_empty().then(|| text("No pattern assigns a net class.").font(ty::BODY).color(c.ink_muted));
        col()
            .key("netclass-patterns")
            .gap(8.0)
            .child(text("Netclass Assignments").font(ty::MICRO).color(c.ink_muted))
            .child(row().gap(8.0).child(text("Pattern").font(ty::MICRO).color(c.ink_muted).w(300.0)).child(text("Net Class").font(ty::MICRO).color(c.ink_muted)))
            .children(rows)
            .children(empty)
            .child(
                row().child(
                    Button::new("Add Assignment")
                        .icon(&icons::ADD)
                        .variant(ButtonVariant::Ghost)
                        .on_press(|s: &mut State| draft(s).patterns.push(Pattern { pattern: TextEdit::new(""), netclass: DEFAULT.into() }))
                        .build(k),
                ),
            )
    }
}

fn field_row(c: &Colors, label: &str, field: El, units: Option<&str>) -> El {
    labelled_at(c, label, FORM_LABEL_W, field, units)
}

fn profile_names(s: &State) -> Vec<String> {
    let edited = s.setup.as_ref().and_then(|d| d.pages.iter().find_map(|page| if let Body::Profiles(draft) = &page.body { Some(draft.names()) } else { None }));
    edited.unwrap_or_else(|| s.engine.as_ref().and_then(|engine| engine.project.as_ref()).map(|project| read_tuning_profiles(&project.file).into_iter().map(|profile| profile.profile_name).collect()).unwrap_or_default())
}

fn dialog_menu(s: &State) -> Option<&str> {
    s.setup.as_ref().and_then(|d| d.menu.as_deref())
}


fn color_field(c: &Colors, k: &Kit, css: &str, class: usize, schematic: bool) -> El {
    row().gap(12.0).items_center().child(swatch(c, css)).child(Button::new("Choose…").variant(ButtonVariant::Ghost).on_press(move |s: &mut State| s.press_netclass_color(class, schematic)).build(k))
}

impl State {
    pub fn press_netclass_color(&mut self, class: usize, schematic: bool) {
        let d = draft(self);
        let css = if schematic { d.classes[class].schematic_color.clone() } else { d.classes[class].pcb_color.clone() };
        let current = if css.is_empty() { Color4d::UNSPECIFIED } else { Color4d::from_string(&css) };
        self.ui.layer_picker = Some(Box::new(Picker::new(current, Color4d::UNSPECIFIED, Host::NetClass(class, schematic))));
    }

    pub fn apply_netclass_color(&mut self) {
        let Some(picker) = self.ui.layer_picker.take() else { return };
        let Host::NetClass(class, schematic) = picker.host else { return };
        let css = picker.color().to_css_string();
        let class = &mut draft(self).classes[class];
        if schematic { class.schematic_color = css } else { class.pcb_color = css }
    }
}

fn swatch(c: &Colors, css: &str) -> El {
    let k = Color4d::from_string(css);
    let shown = (!css.is_empty() && k.a > 0.0).then(|| Color { r: srgb_decode(k.r as f32), g: srgb_decode(k.g as f32), b: srgb_decode(k.b as f32), a: k.a as f32 });
    row().gap(8.0)
        .items_center()
        .child(el().size(20.0, 20.0).radius(radius::INSET).border(0.5, c.edge).fill(shown.unwrap_or(Color::TRANSPARENT)))
        .child(text(if shown.is_some() { css.to_owned() } else { "Unspecified".into() }).font(ty::LABEL).color(c.ink_muted))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_color_picker_of_a_net_class_writes_the_pcb_or_schematic_color_of_the_draft_and_a_transparent_color_means_unspecified() {
        use crate::shell::{View, open};
        use crate::setup::Kind;
        let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
        if !path.is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        s.open_setup(Kind::Board);
        let dialog = s.setup.as_mut().unwrap();
        dialog.current = dialog.page_index("Net Classes");
        s.press_netclass_color(0, false);
        assert!(matches!(s.ui.layer_picker.as_ref().map(|picker| picker.host), Some(Host::NetClass(0, false))), "the button opens the picker for the class");
        let red = Color4d::new(1.0, 0.0, 0.0, 1.0);
        s.ui.layer_picker = Some(Box::new(Picker::new(red.clone(), Color4d::UNSPECIFIED, Host::NetClass(0, false))));
        s.apply_netclass_color();
        assert_eq!(draft(&mut s).classes[0].pcb_color, red.to_css_string());
        assert!(s.ui.layer_picker.is_none(), "OK closes the picker");
        let clear = Color4d::new(0.0, 0.0, 0.0, 0.0);
        s.ui.layer_picker = Some(Box::new(Picker::new(clear.clone(), Color4d::UNSPECIFIED, Host::NetClass(1, true))));
        s.apply_netclass_color();
        assert_eq!(draft(&mut s).classes[1].schematic_color, clear.to_css_string(), "a transparent colour stands for the default colour");
        assert_eq!(draft(&mut s).classes[0].schematic_color.is_empty() || draft(&mut s).classes[0].schematic_color != red.to_css_string(), true, "the other colour of the class is not touched");
    }

    #[test]
    fn the_tuning_profile_choice_lists_none_the_profiles_of_the_board_and_a_value_that_the_board_does_not_know() {
        let board = ["90 ohm".to_owned(), "100 ohm".to_owned()];
        assert_eq!(tuning_profile_choices(&board, ""), ["(none)", "90 ohm", "100 ohm"]);
        assert_eq!(tuning_profile_choices(&board, "100 ohm"), ["(none)", "90 ohm", "100 ohm"]);
        assert_eq!(tuning_profile_choices(&board, "50 ohm"), ["(none)", "90 ohm", "100 ohm", "50 ohm"], "a class that names a missing profile keeps the name until the user chooses another");
    }

    #[test]
    fn the_tuning_profile_choice_lists_the_unsaved_profiles_of_the_tuning_profiles_page_of_the_same_dialog() {
        use crate::shell::{View, open};
        let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
        if !path.is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        crate::setup::scene_tuning_profiles(&mut s);
        let dialog = s.setup.as_mut().unwrap();
        dialog.current = dialog.page_index("Net Classes");
        assert!(profile_names(&s).contains(&"DDR4 data".to_owned()), "a profile that the page adds is a choice before OK: {:?}", profile_names(&s));
    }

    #[test]
    fn import_colors_copies_the_schematic_color_to_each_class_that_the_saved_settings_know_by_name_and_leaves_the_default_row() {
        let unset = "rgba(0, 0, 0, 0)";
        let value = json!({ "classes": [
            { "name": "Power", "pcb_color": unset, "schematic_color": "rgba(255, 0, 0, 1)" },
            { "name": "Signal", "pcb_color": "rgba(1, 2, 3, 1)", "schematic_color": "rgba(0, 255, 0, 1)" },
            { "name": "Default", "pcb_color": unset, "schematic_color": "rgba(10, 20, 30, 1)" },
        ] });
        let mut draft = Draft::load(&value, EdaUnits::Mm, false);
        draft.classes[1].name = TextEdit::new("Renamed");
        draft.import_colors();
        assert_eq!(draft.classes[0].pcb_color, "rgba(255, 0, 0, 1)");
        assert_eq!(draft.classes[1].pcb_color, "rgba(1, 2, 3, 1)", "a renamed class is unknown to the saved settings");
        assert_eq!(draft.classes[2].pcb_color, unset, "the loop of KiCad stops before the last row, the Default class");
    }
}
