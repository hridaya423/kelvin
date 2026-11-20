// Port of KiCad 10.0.8 eeschema/dialogs/dialog_symbol_fields_table_base.cpp: the view controls grid (Show, Group by, label), the Add, Rename and Remove Field buttons, and the DNP and BOM items of the menu, as a list that opens its field in place.

use rune::{Color, Cursor, El, Key, ScrollSpec, col, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, IconButton, IconButtonVariant, TextInput};

use super::{Column, FieldsTable, table};
use crate::shell::chrome::group_label;
use crate::shell::{State, icons};
use crate::theme::{Colors, motion, radius, space, text as ty};

pub const SIDE_W: f32 = 300.0;
const ROW_H: f32 = 28.0;

fn field_row(t: &FieldsTable, at: usize, column: &Column, c: &Colors) -> El {
    let k = &t.kit;
    let selected = t.selected == Some(at);
    let show = Checkbox::new(column.show)
        .on_toggle(move |s: &mut State| s.fields_table_toggle(at, false))
        .build(k)
        .key(format!("fields-show-{at}"))
        .label(format!("Show {}", column.label));
    let group = Checkbox::new(column.group_by)
        .on_toggle(move |s: &mut State| s.fields_table_toggle(at, true))
        .build(k)
        .key(format!("fields-group-{at}"))
        .label(format!("Group by {}", column.label));
    let name = row()
        .key(format!("fields-field-{at}"))
        .grow(1.0)
        .min_w(0.0)
        .h(ROW_H - 4.0)
        .px(4.0)
        .items_center()
        .radius(radius::TIP)
        .hover(c.hover)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("button")
        .label(format!("Edit field {}", column.label))
        .help(if selected { "Close the field." } else { "Rename, relabel, reorder or remove this field." })
        .motion(motion::FAST)
        .child(text(column.label.clone()).font(ty::LABEL).color(c.ink).truncate().grow(1.0).min_w(0.0))
        .on_press(move |s: &mut State| s.fields_table_select_field(at));
    let line = row().h(ROW_H).px(space::ROW_PAD).gap(8.0).items_center().child(show).child(name).child(group);
    let body = col().child(line);
    if !selected {
        return body;
    }
    col().mx(4.0).my(2.0).radius(radius::ROW).fill(c.well).child(body).child(detail(t, at, column, c))
}

fn labelled(c: &Colors, name: &str, input: El) -> El {
    row().gap(8.0).items_center().child(text(name.to_owned()).font(ty::LABEL).color(c.ink_muted).w(40.0).shrink()).child(input.grow(1.0).min_w(0.0))
}

fn detail(t: &FieldsTable, at: usize, column: &Column, c: &Colors) -> El {
    let k = &t.kit;
    let user = column.user_field();
    let invalid = t.field_error.is_some();
    let name = TextInput::new(&t.name_edit)
        .width(None)
        .label("Field name")
        .text_style(ty::LABEL)
        .height(ROW_H)
        .disabled(!user)
        .invalid(invalid)
        .on_edit(|s: &mut State| &mut table(s).name_edit)
        .on_submit(|s: &mut State, _| s.fields_table_commit_name())
        .on_key(|s: &mut State, ev: &rune::KeyEvent, _| {
            let t = table(s);
            let revert = ev.key == Key::Escape && (t.field_error.is_some() || t.selected.and_then(|at| t.columns.get(at)).is_some_and(|c| c.name != t.name_edit.text));
            if revert {
                let name = t.selected.and_then(|at| t.columns.get(at)).map(|c| c.name.clone()).unwrap_or_default();
                t.name_edit = rune::TextEdit::new(name);
                t.field_error = None;
            }
            revert
        })
        .build(k)
        .key("fields-name");
    let name = if user {
        name
    } else {
        let reason = if column.mandatory() { "A mandatory field keeps its name." } else { "A generated column has a fixed name." };
        name.help(reason)
    };
    let label = TextInput::new(&t.label_edit)
        .width(None)
        .label("Column label")
        .text_style(ty::LABEL)
        .height(ROW_H)
        .on_edit(|s: &mut State| &mut table(s).label_edit)
        .on_submit(|s: &mut State, _| s.fields_table_commit_label())
        .build(k)
        .key("fields-label");
    let error = t.field_error.as_ref().map(|message| text(message.clone()).font(ty::LABEL).color(c.error).wrap().w_full());
    let last = t.columns.len().saturating_sub(1);
    let up = IconButton::new(&icons::MOVE_UP)
        .variant(IconButtonVariant::Ghost)
        .label("Move up")
        .help("Move the column left")
        .disabled(at == 0)
        .on_press(|s: &mut State| s.fields_table_move_field(false))
        .build(k)
        .key("fields-up");
    let down = IconButton::new(&icons::MOVE_DOWN)
        .variant(IconButtonVariant::Ghost)
        .label("Move down")
        .help("Move the column right")
        .disabled(at >= last)
        .on_press(|s: &mut State| s.fields_table_move_field(true))
        .build(k)
        .key("fields-down");
    let remove = Button::new("Remove")
        .variant(ButtonVariant::Ghost)
        .control_size(ControlSize::Small)
        .icon(&icons::REMOVE)
        .disabled(!user)
        .help(if user { "Every symbol loses this field. Undo brings it back." } else { "Mandatory and generated columns cannot be removed. Untick Show to hide one." })
        .on_press(|s: &mut State| s.fields_table_remove_field())
        .build(k)
        .key("fields-remove");
    col().px(8.0).pb(8.0).gap(6.0).child(labelled(c, "Name", name)).children(error).child(labelled(c, "Label", label)).child(row().gap(2.0).child(up).child(down).child(spacer()).child(remove))
}

fn add_field(t: &FieldsTable, c: &Colors) -> El {
    let k = &t.kit;
    let input = TextInput::new(&t.new_field)
        .width(None)
        .label("New field name")
        .placeholder("New field name")
        .text_style(ty::LABEL)
        .height(ROW_H)
        .invalid(t.new_error.is_some())
        .on_edit(|s: &mut State| &mut table(s).new_field)
        .on_change(|s: &mut State, _| table(s).new_error = None)
        .on_submit(|s: &mut State, tx| s.fields_table_add_field(tx))
        .build(k)
        .key("fields-new");
    let button = Button::new("Add field")
        .control_size(ControlSize::Small)
        .icon(&icons::ADD)
        .disabled(t.new_field.text.is_empty())
        .help("Every symbol gets the field, and the column shows in the table.")
        .on_press_tx(|s: &mut State, tx| s.fields_table_add_field(tx))
        .build(k)
        .key("fields-add");
    let error = t.new_error.as_ref().map(|message| text(message.clone()).font(ty::LABEL).color(c.error).wrap().w_full());
    col().px(space::ROW_PAD).py(8.0).gap(6.0).border_sides([0.5, 0.0, 0.0, 0.0], c.rule).child(row().gap(6.0).items_center().child(input.grow(1.0).min_w(0.0)).child(button)).children(error)
}

fn include(t: &FieldsTable, c: &Colors) -> El {
    let k = &t.kit;
    let dnp = Checkbox::new(t.includes_dnp()).on_toggle(|s: &mut State| s.fields_table_include(true)).build(k).key("fields-include-dnp").label("Include symbols marked Do not populate");
    let bom = Checkbox::new(t.includes_excluded_from_bom())
        .on_toggle(|s: &mut State| s.fields_table_include(false))
        .build(k)
        .key("fields-include-bom")
        .label("Include symbols excluded from the BOM");
    let line = |check: El, name: &str| row().h(ROW_H).px(space::ROW_PAD).gap(8.0).items_center().child(check).child(text(name.to_owned()).font(ty::LABEL).color(c.ink).truncate().grow(1.0).min_w(0.0));
    col().border_sides([0.5, 0.0, 0.0, 0.0], c.rule).child(group_label(c, "Include in the table")).child(line(dnp, "Do not populate (DNP)")).child(line(bom, "Excluded from the BOM"))
}

fn preset_row(at: usize, name: &str, on: bool, c: &Colors) -> El {
    row().key(format!("fields-preset-{at}"))
        .h(ROW_H)
        .px(space::ROW_PAD)
        .items_center()
        .radius(radius::ROW)
        .fill(if on { c.accent_wash } else { Color::TRANSPARENT })
        .hover(c.hover)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("radio")
        .checked(on)
        .label(name.to_owned())
        .motion(motion::FAST)
        .child(text(name.to_owned()).font(if on { ty::LABEL_STRONG } else { ty::LABEL }).color(if on { c.ink } else { c.ink_muted }).truncate().grow(1.0).min_w(0.0))
        .on_press({
            let name = name.to_owned();
            move |s: &mut State| s.fields_table_apply_preset(&name)
        })
}

fn presets(t: &FieldsTable, c: &Colors) -> El {
    let k = &t.kit;
    let current = t.current_preset();
    let list = t.presets.iter().enumerate().map(|(at, preset)| preset_row(at, &preset.name, current == Some(at), c));
    let list = col().px(4.0).max_h(ROW_H * 5.0).scroll(ScrollSpec { stick_bottom: false }).children(list);
    let title = row().h(space::ROW_H).px(space::ROW_PAD).items_center().child(text("Preset").font(ty::MICRO).color(c.ink_muted)).child(spacer()).children(current.is_none().then(|| text("Custom view").font(ty::MICRO).color(c.ink_muted)));
    let user = current.and_then(|at| t.presets.get(at)).is_some_and(|p| !p.read_only);
    let actions = match &t.naming {
        None => {
            let save = Button::new("Save as preset...")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .help("Keep the fields, the grouping, the sort and the filter of the table as a preset of the project.")
                .on_press(|s: &mut State| s.fields_table_begin_preset())
                .build(k)
                .key("fields-preset-save");
            let delete = Button::new("Delete preset")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .icon(&icons::REMOVE)
                .disabled(!user)
                .help(if user { "Undo brings the preset back." } else { "A built-in preset cannot be deleted." })
                .on_press(|s: &mut State| s.fields_table_delete_preset())
                .build(k)
                .key("fields-preset-delete");
            row().gap(4.0).child(save).child(spacer()).child(delete)
        }
        Some(edit) => {
            let input = TextInput::new(edit)
                .width(None)
                .label("Preset name")
                .placeholder("Preset name")
                .text_style(ty::LABEL)
                .height(ROW_H)
                .invalid(t.preset_error.is_some())
                .on_edit(|s: &mut State| table(s).naming.as_mut().expect("a preset is being named"))
                .on_change(|s: &mut State, _| table(s).preset_error = None)
                .on_submit(|s: &mut State, _| s.fields_table_save_preset())
                .on_key(|s: &mut State, ev: &rune::KeyEvent, _| {
                    let cancel = ev.key == Key::Escape;
                    if cancel {
                        s.fields_table_cancel_preset();
                    }
                    cancel
                })
                .build(k)
                .key("fields-preset-name")
                .autofocus();
            let save = Button::new("Save").control_size(ControlSize::Small).disabled(edit.text.trim().is_empty()).on_press(|s: &mut State| s.fields_table_save_preset()).build(k).key("fields-preset-ok");
            row().gap(6.0).items_center().child(input.grow(1.0).min_w(0.0)).child(save)
        }
    };
    let error = t.preset_error.as_ref().map(|message| text(message.clone()).font(ty::LABEL).color(c.error).wrap().w_full());
    col().pb(8.0).gap(6.0).child(title).child(list).child(col().px(space::ROW_PAD).gap(6.0).child(actions).children(error))
}

pub fn controls(t: &FieldsTable, c: &Colors) -> El {
    let rows = t.columns.iter().enumerate().map(|(at, column)| field_row(t, at, column, c));
    let titles = row().h(space::ROW_H).px(space::ROW_PAD).gap(8.0).items_center().child(text("Show").font(ty::MICRO).color(c.ink_muted)).child(spacer()).child(text("Group by").font(ty::MICRO).color(c.ink_muted));
    col().w(SIDE_W)
        .border_sides([0.0, 0.5, 0.0, 0.0], c.rule)
        .child(presets(t, c))
        .child(group_label(c, "Fields"))
        .child(titles)
        .child(col().grow(1.0).min_h(0.0).px(4.0).scroll(ScrollSpec { stick_bottom: false }).children(rows))
        .child(add_field(t, c))
        .child(include(t, c))
}
