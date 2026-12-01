// Port of KiCad 10.0.8 eeschema/dialogs/dialog_sim_model_base.cpp: the source, device and type lists, the parameter grid, the pin assignments, the code preview and the Value option of the Simulation Model Editor in Kelvin's look.

use rune::{Color, Cursor, El, FileDialogOptions, ScrollSpec, Tx, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, TextInput};
use serde_json::{Value, json};

use super::{SimModelDialog, SimTarget, TITLE};
use crate::shell::State;
use crate::shell::chrome::{caps, group_label};
use crate::theme::{Colors, radius, space, text as ty};

const WIDTH: f32 = 1080.0;
const LIBRARY_PATH_CHARS: usize = 34;
const HEIGHT: f32 = 700.0;
const HEADER_H: f32 = 48.0;
const FOOTER_H: f32 = 56.0;
const SIDE_W: f32 = 340.0;
const ROW_H: f32 = 28.0;
const SIDE_LIST_ROWS: usize = 16;
const TYPE_LIST_ROWS: usize = 8;
const CODE_H: f32 = 132.0;
const IBIS_CODE_H: f32 = 56.0;
const PINS_H: f32 = 168.0;
const IBIS_LIST_H: f32 = 146.0;

fn text_of<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

fn choice_row(c: &Colors, key: String, label: String, on: bool, edit: Value) -> El {
    row()
        .key(key)
        .h(ROW_H)
        .px(12.0)
        .items_center()
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("row")
        .checked(on)
        .label(label.clone())
        .fill(if on { c.accent_wash } else { Color::TRANSPARENT })
        .on_press(move |s: &mut State| s.sim_model_edit(edit.clone()))
        .child(text(label).font(ty::LABEL).color(c.ink).truncate().min_w(0.0))
}

fn whole_rows_list(key: &'static str, rows: Vec<El>, visible: usize) -> El {
    let shown = rows.len().clamp(1, visible.max(1));
    col().key(key).h(shown as f32 * ROW_H).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).children(rows)
}

fn scroll_list(key: &'static str, rows: Vec<El>) -> El {
    col().key(key).grow(rows.len().max(1) as f32).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).children(rows)
}

fn source_switch(d: &SimModelDialog) -> El {
    let library = text_of(&d.view, "source") == "library";
    let pick = |label: &'static str, key: &'static str, on: bool, source: &'static str| {
        Button::new(label)
            .variant(if on { ButtonVariant::Submit } else { ButtonVariant::Outline })
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State| s.sim_model_edit(json!({ "op": "set_source", "source": source })))
            .build(&d.kit)
            .key(key)
    };
    row().h(44.0).px(12.0).gap(8.0).items_center().child(pick("Library model", "sim-source-library", library, "library")).child(pick("Built-in model", "sim-source-builtin", !library, "builtin"))
}

fn choose_library(_: &mut State, tx: &mut Tx) {
    let options = FileDialogOptions { title: "Select Library File".into(), ..FileDialogOptions::default() };
    tx.open_file(options, |s: &mut State, result: rune::FileDialogResult, _: &mut Tx| {
        if let Ok(Some(path)) = result {
            let embed = s.sim_model_dialog.as_ref().is_some_and(|dialog| dialog.embed);
            s.sim_model_edit(json!({ "op": "set_library", "path": path.to_string_lossy(), "embed": embed }));
        }
    });
}

fn shortened(path: &str) -> String {
    let chars: Vec<char> = path.chars().collect();
    let tail: String = chars[chars.len() - (LIBRARY_PATH_CHARS - 1)..].iter().collect();
    let whole_names = tail.find(['\\', '/']).map_or(tail.as_str(), |at| &tail[at..]);
    format!("\u{2026}{whole_names}")
}

fn library_side(d: &SimModelDialog, c: &Colors) -> El {
    let input = TextInput::new(&d.library)
        .width(None)
        .label("Library file")
        .text_style(ty::FIGURE)
        .height(28.0)
        .on_edit(|s: &mut State| &mut s.sim_model_dialog.as_mut().expect("open").library)
        .on_change(|s: &mut State, _| s.sim_model_library_edited())
        .build(&d.kit)
        .key("sim-library-path");
    let cut = d.library.text.chars().count() > LIBRARY_PATH_CHARS && !d.library_editing;
    let field = if cut {
        el()
            .key("sim-library-path-short")
            .h(28.0)
            .px(8.0)
            .items_center()
            .grow(1.0)
            .min_w(0.0)
            .cursor(Cursor::Text)
            .on_press(|s: &mut State| {
                if let Some(dialog) = s.sim_model_dialog.as_mut() {
                    dialog.library_editing = true;
                }
            })
            .child(text(shortened(&d.library.text)).font(ty::FIGURE).color(c.ink).truncate())
    } else {
        input.grow(1.0).min_w(0.0)
    };
    let path = row()
        .h(44.0)
        .px(12.0)
        .gap(8.0)
        .items_center()
        .child(row().fill(c.well).radius(radius::ROW).border(0.5, c.edge).grow(1.0).min_w(0.0).help(d.library.text.clone()).items_center().child(field))
        .child(Button::new("Browse").variant(ButtonVariant::Outline).control_size(ControlSize::Small).on_press_tx(choose_library).build(&d.kit).key("sim-library-browse"));
    let embed_label = if matches!(d.target, SimTarget::Library { .. }) { "Embed the file in the library symbol" } else { "Embed the file in the schematic" };
    let embed_box = Checkbox::new(d.embed).label(embed_label).on_toggle(|s: &mut State| s.sim_model_toggle_embed()).build(&d.kit).key("sim-library-embed");
    let library = &d.view["library"];
    let chosen = text_of(library, "model");
    let rows: Vec<El> = library["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .enumerate()
        .map(|(index, name)| choice_row(c, format!("sim-model-{index}"), name.to_owned(), name == chosen, json!({ "op": "choose_model", "name": name })))
        .collect();
    let empty = rows.is_empty();
    col()
        .grow(1.0)
        .min_h(0.0)
        .child(group_label(c, "Library file"))
        .child(path)
        .child(row().h(32.0).px(12.0).items_center().child(embed_box))
        .child(group_label(c, "Model"))
        .children(empty.then(|| row().px(12.0).h(ROW_H).items_center().child(text("The library holds no model.").font(ty::LABEL).color(c.ink_muted))))
        .children((!empty).then(|| scroll_list("sim-models", rows)))
}

fn builtin_side(d: &SimModelDialog, c: &Colors) -> El {
    let devices: Vec<El> = d.view["devices"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(index, device)| {
            let field = text_of(device, "device");
            choice_row(c, format!("sim-device-{index}"), text_of(device, "description").to_owned(), device["selected"] == true, json!({ "op": "choose_device", "device": field }))
        })
        .collect();
    let types: Vec<El> = d.view["types"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(row_index, model)| {
            let description = text_of(model, "description");
            let label = if description.is_empty() { "Default".to_owned() } else { description.to_owned() };
            choice_row(c, format!("sim-type-{row_index}"), label, model["selected"] == true, json!({ "op": "choose_type", "type": model["index"] }))
        })
        .collect();
    let type_rows = types.len().min(TYPE_LIST_ROWS);
    let device_rows = SIDE_LIST_ROWS - type_rows;
    col()
        .grow(1.0)
        .min_h(0.0)
        .child(group_label(c, "Device"))
        .child(whole_rows_list("sim-devices", devices, device_rows))
        .child(group_label(c, "Device type"))
        .child(whole_rows_list("sim-types", types, type_rows))
}

fn side(d: &SimModelDialog, c: &Colors) -> El {
    let body = if text_of(&d.view, "source") == "library" { library_side(d, c) } else { builtin_side(d, c) };
    col().w(SIDE_W).shrink().border_sides([0.0, 0.0, 0.5, 0.0], c.rule).child(source_switch(d)).child(body)
}

fn param_input(d: &SimModelDialog, c: &Colors, index: usize, param: &Value) -> El {
    let choices: Vec<&str> = param["choices"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let name = text_of(param, "name").to_owned();
    if choices.is_empty() {
        let input = TextInput::new(&d.params[index].edit)
            .width(None)
            .label(text_of(param, "label"))
            .text_style(ty::FIGURE)
            .height(ROW_H)
            .on_edit(move |s: &mut State| &mut s.sim_model_dialog.as_mut().expect("open").params[index].edit)
            .on_change(move |s: &mut State, _| s.sim_model_param_edited(index))
            .on_submit(|s: &mut State, _| s.sim_model_edit(json!({ "op": "evaluate_params" })))
            .build(&d.kit)
            .key(format!("sim-param-{name}"));
        return row().fill(c.well).radius(radius::ROW).border(0.5, c.edge).w(200.0).shrink().child(input.grow(1.0).min_w(0.0));
    }
    let current = text_of(param, "value");
    let current = if current.is_empty() { text_of(param, "default") } else { current };
    let pills = choices.into_iter().enumerate().map(|(position, choice)| {
        let (label, value) = (choice.to_owned(), choice.to_owned());
        let param_name = name.clone();
        Button::new(label)
            .variant(if choice == current { ButtonVariant::Submit } else { ButtonVariant::Outline })
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State| s.sim_model_edit(json!({ "op": "set_param", "name": param_name, "value": value })))
            .build(&d.kit)
            .key(format!("sim-param-{name}-{position}"))
    });
    row().gap(4.0).items_center().children(pills)
}

fn ibis_list(c: &Colors, key: &'static str, title: &'static str, empty: &'static str, rows: Vec<El>) -> El {
    let body = if rows.is_empty() { row().px(12.0).h(ROW_H).items_center().child(text(empty).font(ty::LABEL).color(c.ink_muted)) } else { scroll_list(key, rows) };
    col().grow(1.0).min_w(0.0).h(IBIS_LIST_H).child(group_label(c, title)).child(body)
}

fn ibis_block(d: &SimModelDialog, c: &Colors) -> El {
    let ibis = &d.view["ibis"];
    let pins: Vec<El> = ibis["pins"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(index, pin)| choice_row(c, format!("sim-ibis-pin-{index}"), text_of(pin, "label").to_owned(), pin["selected"] == true, json!({ "op": "set_ibis_pin", "pin": text_of(pin, "number") })))
        .collect();
    let chosen = text_of(ibis, "model");
    let models: Vec<El> = ibis["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .enumerate()
        .map(|(index, name)| choice_row(c, format!("sim-ibis-model-{index}"), name.to_owned(), name == chosen, json!({ "op": "set_ibis_model", "name": name })))
        .collect();
    let waveforms = ibis["waveforms"].as_array().into_iter().flatten().enumerate().map(|(position, waveform)| {
        let on = waveform["selected"] == true;
        let edit = json!({ "op": "choose_waveform", "type": waveform["index"] });
        Button::new(text_of(waveform, "description").to_owned())
            .variant(if on { ButtonVariant::Submit } else { ButtonVariant::Outline })
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State| s.sim_model_edit(edit.clone()))
            .build(&d.kit)
            .key(format!("sim-ibis-waveform-{position}"))
    });
    let diff = ibis["can_diff"] == true;
    let on = ibis["diff"] == true;
    let differential = diff.then(|| Checkbox::new(on).label("Differential").on_toggle(move |s: &mut State| s.sim_model_edit(json!({ "op": "set_ibis_diff", "on": !on }))).build(&d.kit).key("sim-ibis-diff"));
    col()
        .border_sides([0.0, 0.0, 0.5, 0.0], c.rule)
        .child(row().gap(12.0).px(4.0).child(ibis_list(c, "sim-ibis-pins", "Pin", "The component has no pin.", pins)).child(ibis_list(c, "sim-ibis-models", "Pin model", "Choose a pin first, or the file defines no model for it.", models)))
        .child(row().h(44.0).px(12.0).gap(8.0).items_center().child(text("Waveform").font(ty::MICRO).color(c.ink_muted)).children(waveforms).child(spacer()).children(differential))
}

fn params(d: &SimModelDialog, c: &Colors) -> El {
    let list = params_list(d, c);
    if d.view["ibis"].is_object() {
        return col().grow(1.0).min_h(0.0).child(ibis_block(d, c)).child(list);
    }
    list
}

fn params_list(d: &SimModelDialog, c: &Colors) -> El {
    let mut index = 0;
    let mut sections = Vec::new();
    for group in d.view["groups"].as_array().into_iter().flatten() {
        let title = text_of(group, "title").to_owned();
        let open = d.open_group(group);
        let mark = if open { "\u{25be}" } else { "\u{25b8}" };
        let heading_title = title.clone();
        let heading = row()
            .key(format!("sim-group-{title}"))
            .h(ROW_H)
            .px(12.0)
            .gap(6.0)
            .items_center()
            .cursor(Cursor::Pointer)
            .focusable(true)
            .role("button")
            .label(title.clone())
            .on_press(move |s: &mut State| s.sim_model_toggle_group(&heading_title))
            .child(text(mark).font(ty::MICRO).color(c.ink_muted))
            .child(text(title.clone()).font(ty::MICRO).color(c.ink_muted));
        sections.push(heading);
        for param in group["params"].as_array().into_iter().flatten() {
            let position = index;
            index += 1;
            if !open {
                continue;
            }
            let unit = text_of(param, "unit");
            let default = text_of(param, "default");
            let hint = [(!default.is_empty()).then(|| format!("default {default}")), (!unit.is_empty()).then(|| unit.to_owned())].into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ");
            sections.push(
                row()
                    .h(ROW_H + 4.0)
                    .px(24.0)
                    .gap(12.0)
                    .items_center()
                    .child(text(text_of(param, "label").to_owned()).font(ty::LABEL).color(c.ink).truncate().grow(1.0).min_w(0.0))
                    .child(param_input(d, c, position, param))
                    .child(text(hint).font(ty::MICRO).color(c.ink_muted).w(120.0).shrink().truncate()),
            );
        }
    }
    col().key("sim-params").grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).children(sections)
}

fn pins(d: &SimModelDialog, c: &Colors) -> El {
    let model_pins: Vec<&str> = d.view["model_pins"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let lines: Vec<El> = d.view["pins"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|pin| {
            let number = text_of(pin, "pin").to_owned();
            let assigned = pin["model_pin"].as_u64();
            let mut pills = Vec::new();
            for (index, label) in model_pins.iter().enumerate() {
                let chosen_pin = number.clone();
                pills.push(
                    Button::new(*label)
                        .variant(if assigned == Some(index as u64) { ButtonVariant::Submit } else { ButtonVariant::Outline })
                        .control_size(ControlSize::Small)
                        .on_press(move |s: &mut State| s.sim_model_edit(json!({ "op": "set_pin", "pin": chosen_pin, "model_pin": index })))
                        .build(&d.kit)
                        .key(format!("sim-pin-{number}-{index}")),
                );
            }
            let none_pin = number.clone();
            pills.push(
                Button::new("Not Connected")
                    .variant(if assigned.is_none() { ButtonVariant::Submit } else { ButtonVariant::Outline })
                    .control_size(ControlSize::Small)
                    .on_press(move |s: &mut State| s.sim_model_edit(json!({ "op": "set_pin", "pin": none_pin, "model_pin": null })))
                    .build(&d.kit)
                    .key(format!("sim-pin-{number}-none")),
            );
            row()
                .h(ROW_H + 4.0)
                .px(12.0)
                .gap(8.0)
                .items_center()
                .child(text(text_of(pin, "label").to_owned()).font(ty::FIGURE).color(c.ink).w(150.0).shrink().truncate())
                .child(row().gap(4.0).items_center().children(pills))
        })
        .collect();
    let height = (ROW_H + 8.0 + lines.len() as f32 * (ROW_H + 4.0)).min(PINS_H);
    col().h(height).shrink().border_sides([0.5, 0.0, 0.0, 0.0], c.rule).child(group_label(c, "Pin assignments")).child(col().key("sim-pins").grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).children(lines))
}

fn code(d: &SimModelDialog, c: &Colors) -> El {
    let store = d.view["stored_in_value"] == true;
    let enabled = d.view["store_enabled"] == true;
    let label = text_of(&d.view, "store_label").to_owned();
    let check = Checkbox::new(store).disabled(!enabled).on_toggle(move |s: &mut State| s.sim_model_edit(json!({ "op": "set_stored_in_value", "on": !store }))).build(&d.kit).key("sim-store-in-value").label(label.clone());
    let preview = col()
        .key("sim-code")
        .h(if d.view["ibis"].is_object() { IBIS_CODE_H } else { CODE_H })
        .shrink()
        .fill(c.well)
        .radius(radius::ROW)
        .border(0.5, c.edge)
        .px(8.0)
        .py(8.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(text(text_of(&d.view, "code").to_owned()).font(ty::FIGURE).color(c.ink).wrap());
    col()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .px(12.0)
        .py(8.0)
        .gap(8.0)
        .child(row().h(ROW_H).gap(8.0).items_center().child(check).child(text(label).font(ty::LABEL).color(if enabled { c.ink } else { c.ink_muted }).truncate().grow(1.0).min_w(0.0)))
        .child(text("Code preview").font(ty::MICRO).color(c.ink_muted))
        .child(preview)
}

fn footer(d: &SimModelDialog, c: &Colors) -> El {
    let message = d.error.clone().unwrap_or_else(|| text_of(&d.view, "message").to_owned());
    row()
        .h(FOOTER_H)
        .px(16.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(text(message).font(ty::LABEL).color(if d.error.is_some() { c.error } else { c.ink_muted }).truncate().min_w(0.0).shrink())
        .child(spacer())
        .child(Button::new("Cancel").variant(ButtonVariant::Outline).on_press(|s: &mut State| s.close_sim_model_dialog()).build(&d.kit).key("sim-cancel"))
        .child(Button::new("OK").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.apply_sim_model_dialog()).build(&d.kit).key("sim-ok").default_button())
}

pub fn view(s: &State, d: &SimModelDialog, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let reference = text_of(&d.view, "reference").to_owned();
    let title = row()
        .h(HEADER_H)
        .px(16.0)
        .gap(16.0)
        .items_center()
        .child(text(TITLE).font(ty::BODY_STRONG).color(c.ink))
        .child(text(reference).font(ty::MONO).color(c.ink_muted))
        .child(spacer())
        .child(caps(c, &["Esc".into()]));
    let detail = col().grow(1.0).min_w(0.0).child(group_label(c, "Parameters")).child(params(d, c)).child(pins(d, c)).child(code(d, c));
    let sheet = col()
        .key("sim-model-dialog")
        .w(w)
        .h(h)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(TITLE)
        .child(title)
        .child(row().grow(1.0).min_h(0.0).border_sides([0.5, 0.0, 0.0, 0.0], c.rule).child(side(d, c)).child(detail))
        .child(footer(d, c));
    el().key("sim-model-dialog-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.close_sim_model_dialog();
        })
        .center()
        .child(sheet)
}
