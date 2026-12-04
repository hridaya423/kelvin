// Port of KiCad 10.0.8 common/dialogs/dialog_configure_preferences.cpp: the page list and the page of Preferences in Kelvin's look.

use kelvin_engine::settings::color4d::Color4d;
use rune::{Color, Cursor, El, Key, ScrollSpec, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, TextInput};

use super::pages::{FP_LAYERS, Maintenance, PAGES, Row};
use super::text_items::text_item_of;
use super::toolbars::toolbar_filter_of;
use crate::shell::toolbar_config::ToolbarEditor;
use super::{COLOR_PREVIEW_SIZE, Preferences, TITLE, edit_of, filter_of};
use kelvin_app::canvas::CANVAS_MARK;
use crate::shell::{PREVIEW, State};
use crate::shell::chrome::{caps, group_label};
use crate::shell::inspector::color::{self, Host};
use crate::shell::palette::form::chip;
use crate::theme::{Colors, motion, radius, space, text as ty};

const WIDTH: f32 = 980.0;
const HEIGHT: f32 = 680.0;
const HEADER_H: f32 = space::DIALOG_HEADER_H;
const FOOTER_H: f32 = space::DIALOG_FOOTER_H;
const TREE_W: f32 = 220.0;
const LABEL_W: f32 = 340.0;
const FIELD_W: f32 = 120.0;
const TEXT_W: f32 = 340.0;
const OPTION_H: f32 = 26.0;
const ROW_H: f32 = 30.0;

fn tree(p: &Preferences, c: &Colors) -> El {
    let search = TextInput::new(&p.filter).width(None).label("Search settings").placeholder(" Search settings").text_style(ty::LABEL).height(28.0).on_edit(filter_of).build(&p.kit).key("preferences-search");
    let mut pages = col().key("preferences-pages").grow(1.0).min_h(0.0).gap(2.0).scroll(ScrollSpec { stick_bottom: false });
    let mut groups: Vec<&str> = Vec::new();
    for page in &PAGES {
        if !groups.contains(&page.group) {
            groups.push(page.group);
        }
    }
    let listed = groups.iter().flat_map(|&group| PAGES.iter().enumerate().filter(move |(_, page)| page.group == group));
    let mut group = "";
    for (index, page) in listed {
        if page.group != group {
            group = page.group;
            pages = pages.child(group_label(c, group));
        }
        let on = index == p.page && p.matches().is_none();
        let broken = p.invalid.iter().any(|(bad, _)| *bad == index);
        pages = pages.child(
            row().key(format!("preferences-page-{index}"))
                .h(ROW_H)
                .px(12.0)
                .gap(8.0)
                .items_center()
                .radius(radius::ROW)
                .fill(if on { c.accent_wash } else { Color::TRANSPARENT })
                .hover(c.hover).press(c.pressed)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .role("tab")
                .checked(on)
                .label(page.title)
                .motion(motion::FAST)
                .child(text(page.title).font(if on { ty::LABEL_STRONG } else { ty::LABEL }).color(if on { c.ink } else { c.ink_muted }))
                .children(broken.then(|| el().w(6.0).h(6.0).radius(radius::FULL).fill(c.error)))
                .on_press_tx(move |s: &mut State, tx| {
            tx.instant();
            s.preferences_page(index);
        }),
        );
    }
    col().w(TREE_W).px(8.0).pt(8.0).gap(2.0).border_sides([0.0, 0.5, 0.0, 0.0], c.rule).child(row().pb(6.0).child(search.grow(1.0).min_w(0.0))).child(pages.pb(8.0))
}

fn labelled(c: &Colors, label: impl AsRef<str>, control: El) -> El {
    row().gap(12.0).items_start().px(space::ROW_PAD).min_h(OPTION_H).child(row().min_h(OPTION_H).items_center().w(LABEL_W).shrink().child(text(label.as_ref().to_owned()).font(ty::LABEL).color(c.ink).wrap())).child(control)
}

fn option(c: &Colors, (page, index): (usize, usize), value: i64, label: &str, on: bool) -> El {
    chip(format!("preferences-{page}-{index}-{value}"), label.to_owned(), on, c).on_press(move |s: &mut State| s.preferences_pick(page, index, value))
}

fn field(p: &Preferences, (page, index): (usize, usize), unit: &'static str, width: f32, c: &Colors) -> El {
    let input = TextInput::new(&p.edits[page][index])
        .width(Some(width))
        .label("Value")
        .text_style(ty::LABEL)
        .height(28.0)
        .disabled(p.greyed(page, index))
        .on_edit(move |s: &mut State| edit_of(s, page, index))
        .on_change(move |s: &mut State, _| s.preferences_edited(page, index))
        .build(&p.kit)
        .key(format!("preferences-field-{page}-{index}"));
    let invalid = p.invalid.contains(&(page, index));
    row().gap(8.0).items_center().child(input).children((!unit.is_empty()).then(|| text(unit).font(ty::LABEL).color(c.ink_muted))).children(invalid.then(|| text("Enter a number.").font(ty::LABEL).color(c.error)))
}

fn body_row(p: &Preferences, at: (usize, usize), t: &crate::theme::Theme) -> El {
    let c = &t.c;
    let (page, index) = at;
    let file = PAGES[page].file;
    let item = &PAGES[page].rows[index];
    match item {
        Row::Group(title) => group_label(c, title).mt(10.0),
        Row::Note(note) => text(*note).font(ty::LABEL).color(c.ink_muted).wrap().px(space::ROW_PAD),
        Row::Check(label, _) | Row::Inverted(label, _) | Row::Flag(label, _, _) | Row::Sketch(label, _) => {
            let on = p.flag(item, file);
            let check = Checkbox::new(on).disabled(p.greyed(page, index)).on_toggle(move |s: &mut State| s.preferences_toggle(page, index)).build(&p.kit).key(format!("preferences-check-{page}-{index}")).label(*label);
            row().gap(8.0).items_center().px(space::ROW_PAD).min_h(ROW_H).child(check).child(text(*label).font(ty::LABEL).color(c.ink).wrap().grow(1.0).min_w(0.0))
        }
        Row::Pick(label, path, options) => {
            let now = p.number_of(file, path);
            labelled(c, label, row().role("radiogroup").label(*label).flex_wrap().gap(6.0).grow(1.0).min_w(0.0).children(options.iter().map(|(value, name)| option(c, at, *value, name, *value == now)))).pb(8.0)
        }
        Row::Grid(label, path) => {
            let now = p.number_of(file, path);
            let sizes = p.grid_names(file);
            let shown = match *label {
                "Grid 1 (Alt+1)" => format!("Grid 1 ({})", p.fast_grid_keys[0]),
                "Grid 2 (Alt+2)" => format!("Grid 2 ({})", p.fast_grid_keys[1]),
                other => other.to_owned(),
            };
            labelled(c, &shown, row().role("radiogroup").label(shown.clone()).flex_wrap().gap(6.0).grow(1.0).min_w(0.0).children(sizes.iter().enumerate().map(|(value, name)| option(c, at, value as i64, name, value as i64 == now)))).pb(8.0)
        }
        Row::Name(label, path, names) => {
            let now = p.json(file, path).and_then(serde_json::Value::as_str).unwrap_or_default();
            let files = p.colors.choices.iter().filter_map(|choice| choice.file.as_ref().map(|file| (file.clone(), choice.name.clone())));
            let listed = names.iter().flat_map(|&(value, name)| if value == super::pages::THEME_FILES { files.clone().collect::<Vec<_>>() } else { vec![(value.to_owned(), name.to_owned())] });
            let chips = listed.map(|(value, name)| {
                let on = value == now;
                chip(format!("preferences-{page}-{index}-{value}"), name, on, c).on_press(move |s: &mut State| s.preferences_name(page, index, &value))
            });
            labelled(c, label, row().role("radiogroup").label(*label).flex_wrap().gap(6.0).grow(1.0).min_w(0.0).children(chips)).pb(8.0)
        }
        Row::Number { label, unit, .. } => labelled(c, label, field(p, at, unit, FIELD_W, c)),
        Row::Text(label, _) => labelled(c, label, field(p, at, "", TEXT_W, c)),
        Row::Preset(label, _) => row().px(space::ROW_PAD).py(2.0).child(chip(format!("preferences-preset-{page}-{index}"), (*label).to_owned(), false, c).on_press(move |s: &mut State| s.preferences_preset(page, index))),
        Row::Button(label, kind) => {
            let kind = *kind;
            let asking = kind == Maintenance::ResetAll && p.confirm_reset;
            let button = chip(format!("preferences-maintain-{page}-{index}"), (*label).to_owned(), asking, c);
            let button = if kind == Maintenance::BrowsePython {
                button.on_press_tx(|_: &mut State, tx| super::plugin_status::browse_python(tx))
            } else {
                button.on_press(move |s: &mut State| s.preferences_maintain(kind))
            };
            let confirm = asking.then(|| {
                row().gap(8.0)
                    .items_center()
                    .flex_wrap()
                    .child(text("Every setting of every program returns to its default. The Open Recent history stays.").font(ty::LABEL).color(c.error).wrap().min_w(0.0))
                    .child(chip("preferences-reset-confirm".to_owned(), "Reset all settings".to_owned(), false, c).on_press(|s: &mut State| s.preferences_reset_all()))
                    .child(chip("preferences-reset-cancel".to_owned(), "Keep my settings".to_owned(), false, c).on_press(|s: &mut State| s.preferences_cancel_reset()))
            });
            col().gap(6.0).items_start().px(space::ROW_PAD).py(2.0).child(button).children(confirm)
        }
        Row::LayerColors => layer_colors(p, c),
        Row::SchematicColors => schematic_colors(p, c),
        Row::GerberColors => gerber_colors(p, c),
        Row::FootprintColors => footprint_colors(p, c),
        Row::SheetColors => theme_controls(p, c).0,
        Row::GridList => grid_list(p, c),
        Row::LayerNames => layer_names(p, c),
        Row::TextItems => text_items(p, c),
        Row::Toolbars(editor) => toolbars(p, c, *editor),
        Row::DataSources => super::data_sources::view(p, c),
        Row::FieldNames => super::field_names::view(p, c),
        Row::ActionPlugins => super::action_plugins::view(p, c),
        Row::Hotkeys => p.hotkeys.as_ref().map_or_else(el, |editor| crate::shell::palette::hotkeys::page(editor, t)),
        Row::KelvinUpdates => {
            let check = Checkbox::new(p.updates).on_toggle(move |s: &mut State| s.preferences_toggle(page, index)).build(&p.kit).key(format!("preferences-check-{page}-{index}")).label("Check for Kelvin updates on startup");
            row().gap(8.0).items_center().px(space::ROW_PAD).min_h(ROW_H).child(check).child(text("Check for Kelvin updates on startup").font(ty::LABEL).color(c.ink).wrap().grow(1.0).min_w(0.0))
        }
        Row::KelvinModelCache => {
            let line = match p.stock_models {
                0 => "Downloaded 3D models: none. The 3D view offers to get missing stock models from KiCad's library.".to_owned(),
                bytes => format!("Downloaded 3D models: {} from KiCad's library, used by the 3D view and the studio exports.", kelvin_engine::pcb::model3d::stock::megabytes(bytes)),
            };
            let clear = (p.stock_models > 0).then(|| chip("preferences-stock-models-clear".to_owned(), "Delete downloaded 3D models".to_owned(), false, c).on_press(|s: &mut State| s.preferences_clear_stock_models()));
            let forget = (p.stock_absent > 0).then(|| {
                let label = if p.stock_absent == 1 { "Look again for 1 model the library lacked".to_owned() } else { format!("Look again for {} models the library lacked", p.stock_absent) };
                chip("preferences-stock-models-forget-absent".to_owned(), label, false, c).on_press(|s: &mut State| s.preferences_forget_absent_stock_models())
            });
            col().gap(6.0).items_start().px(space::ROW_PAD).py(2.0).child(text(line).font(ty::LABEL).color(c.ink).wrap().min_w(0.0)).child(row().gap(6.0).flex_wrap().children(clear).children(forget))
        }
        Row::MoveKeepsWires => {
            let check = Checkbox::new(p.move_keeps_wires).on_toggle(|s: &mut State| s.preferences_toggle_move_keeps_wires()).build(&p.kit).key("preferences-move-keeps-wires").label(super::wires::LABEL);
            row().gap(8.0).items_center().px(space::ROW_PAD).min_h(ROW_H).child(check).child(text(super::wires::LABEL).font(ty::LABEL).color(c.ink).wrap().grow(1.0).min_w(0.0))
        }
        Row::Appearance => {
            let chips = crate::theme::Appearance::ALL.into_iter().map(|appearance| chip(format!("preferences-appearance-{}", appearance.name()), appearance.name().to_owned(), c.appearance == appearance, c).on_press(move |s: &mut State| s.show_appearance_of_app(appearance)));
            labelled(c, "Appearance", row().role("radiogroup").label("Appearance").gap(6.0).grow(1.0).min_w(0.0).children(chips))
        }
        Row::Adapter => {
            let chips = p.adapter_choices().into_iter().enumerate().map(|(n, (name, choice))| {
                let on = choice == p.adapter;
                chip(format!("preferences-adapter-{n}"), name, on, c).on_press(move |s: &mut State| s.preferences_adapter(choice.clone()))
            });
            let note = text("Takes effect the next time Kelvin starts.").font(ty::LABEL).color(c.ink_muted).wrap().min_w(0.0);
            col().child(labelled(c, "Graphics adapter", row().role("radiogroup").label("Graphics adapter").flex_wrap().gap(6.0).grow(1.0).min_w(0.0).children(chips))).child(note.px(space::ROW_PAD)).pb(8.0)
        }
        Row::ApiStatus => text(p.api_status()).font(ty::LABEL).color(c.ink_muted).wrap().px(space::ROW_PAD),
        Row::PythonStatus => text(p.python_status()).font(ty::LABEL).color(c.ink_muted).wrap().px(space::ROW_PAD),
        Row::Swatch(label, path, _) => {
            let current = p.json(file, path).and_then(Color4d::from_json).unwrap_or(Color4d::UNSPECIFIED);
            let swatch = color::swatch(&current, 24.0, c)
                .key(swatch_key(at))
                .cursor(Cursor::Pointer)
                .focusable(true)
                .role("button")
                .label(*label)
                .help("Change color")
                .on_press(move |s: &mut State| s.press_preference_swatch(page, index));
            labelled(c, label, swatch)
        }
    }
}

fn toolbars(p: &Preferences, c: &Colors, editor: ToolbarEditor) -> El {
    let items = p.toolbar_items(editor);
    let selected = p.toolbar.selected;
    let list = items.into_iter().enumerate().map(|(index, name)| {
        let on = selected == Some(index);
        row()
            .key(format!("preferences-toolbar-item-{index}"))
            .h(ROW_H)
            .px(12.0)
            .items_center()
            .radius(radius::ROW)
            .fill(if on { c.accent_wash } else { Color::TRANSPARENT })
            .hover(c.hover).press(c.pressed)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .role("option")
            .checked(on)
            .label(name.clone())
            .child(text(name).font(ty::LABEL).color(c.ink))
            .on_press(move |s: &mut State| s.preferences_toolbar_select(index))
    });
    let button = |key: &str, label: &str, on_press: fn(&mut State, ToolbarEditor)| chip(format!("preferences-toolbar-{key}"), label.to_owned(), false, c).on_press(move |s: &mut State| on_press(s, editor));
    let actions = row()
        .gap(6.0)
        .px(space::ROW_PAD)
        .flex_wrap()
        .child(button("up", "Move up", |s, e| s.preferences_toolbar_move(e, true)))
        .child(button("down", "Move down", |s, e| s.preferences_toolbar_move(e, false)))
        .child(button("delete", "Delete", State::preferences_toolbar_delete))
        .child(button("separator", "Insert separator", State::preferences_toolbar_separator))
        .child(button("spacer", "Insert spacer", State::preferences_toolbar_spacer))
        .child(button("reset", "Reset to defaults", State::preferences_toolbar_reset));
    let filter = TextInput::new(&p.toolbar.filter).width(Some(TEXT_W)).label("Filter actions").placeholder(" Filter actions").text_style(ty::LABEL).height(28.0).on_edit(toolbar_filter_of).build(&p.kit).key("preferences-toolbar-filter");
    let hits = p.toolbar.hits(editor).into_iter().map(|(id, name)| chip(format!("preferences-toolbar-add-{id}"), name.to_owned(), false, c).on_press(move |s: &mut State| s.preferences_toolbar_add(editor, id)));
    col()
        .gap(6.0)
        .child(col().key("preferences-toolbar-list").gap(1.0).px(space::ROW_PAD).max_h(220.0).scroll(ScrollSpec { stick_bottom: false }).children(list))
        .child(actions)
        .child(row().px(space::ROW_PAD).child(filter))
        .child(row().key("preferences-toolbar-hits").flex_wrap().gap(6.0).px(space::ROW_PAD).children(hits))
}

fn text_items(p: &Preferences, c: &Colors) -> El {
    let items = p.text_items.iter().enumerate().map(|(item, edit)| {
        let input = TextInput::new(edit)
            .width(Some(TEXT_W))
            .label("Text item")
            .text_style(ty::LABEL)
            .height(28.0)
            .on_edit(move |s: &mut State| text_item_of(s, item))
            .on_change(move |s: &mut State, _| s.preferences_text_item_edited(item))
            .build(&p.kit)
            .key(format!("preferences-text-item-{item}"));
        let layer = p.text_item_layer(item);
        let chips = FP_LAYERS.iter().map(|(value, name)| {
            let value: &'static str = value;
            chip(format!("preferences-text-item-{item}-{value}"), (*name).to_owned(), value == layer, c).on_press(move |s: &mut State| s.preferences_text_item_layer(item, value))
        });
        let delete = chip(format!("preferences-text-item-{item}-delete"), "Delete".to_owned(), false, c).on_press(move |s: &mut State| s.preferences_text_item_delete(item));
        col().gap(4.0).pb(8.0).child(row().gap(8.0).items_center().px(space::ROW_PAD).child(input).child(delete)).child(row().role("radiogroup").label("Layer").flex_wrap().gap(6.0).px(space::ROW_PAD).children(chips))
    });
    let add = chip("preferences-text-item-add".to_owned(), "Add text item".to_owned(), false, c).on_press(|s: &mut State| s.preferences_text_item_add());
    col().gap(4.0).children(items).child(row().px(space::ROW_PAD).child(add))
}

fn grid_list(p: &Preferences, c: &Colors) -> El {
    let names = p.grid_names(PAGES[p.page].file);
    let selected = p.grid_selected.min(names.len().saturating_sub(1));
    let items = names.into_iter().enumerate().map(|(index, name)| {
        let on = index == selected;
        row()
            .key(format!("preferences-grid-{index}"))
            .h(ROW_H)
            .px(12.0)
            .items_center()
            .radius(radius::ROW)
            .fill(if on { c.accent_wash } else { Color::TRANSPARENT })
            .hover(c.hover).press(c.pressed)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .role("option")
            .checked(on)
            .label(name.clone())
            .child(text(name).font(ty::LABEL).color(c.ink))
            .on_press(move |s: &mut State| s.grid_list_select(index))
    });
    let button = |key: &str, label: &str, on_press: fn(&mut State)| chip(format!("preferences-grid-{key}"), label.to_owned(), false, c).on_press(on_press);
    let actions = row()
        .gap(6.0)
        .px(space::ROW_PAD)
        .flex_wrap()
        .child(button("add", "Add", State::grid_list_add))
        .child(button("edit", "Edit", State::grid_list_edit))
        .child(button("remove", "Remove", State::grid_list_remove))
        .child(button("up", "Move up", |s| s.grid_list_move(true)))
        .child(button("down", "Move down", |s| s.grid_list_move(false)));
    let form = p.grid_form.as_ref().map(|form| grid_form(p, form, c));
    col().gap(4.0).child(col().key("preferences-grid-list").gap(1.0).px(space::ROW_PAD).max_h(170.0).scroll(ScrollSpec { stick_bottom: false }).children(items)).child(actions).children(form)
}

fn layer_names(p: &Preferences, c: &Colors) -> El {
    let names = p.layer_name_list();
    let selected = p.layer_name_selected.min(names.len().saturating_sub(1));
    let items = names.into_iter().enumerate().map(|(index, (layer, name))| {
        let on = index == selected;
        let shown = format!("{layer}: {name}");
        row()
            .key(format!("preferences-layer-name-{index}"))
            .h(ROW_H)
            .px(12.0)
            .items_center()
            .radius(radius::ROW)
            .fill(if on { c.accent_wash } else { Color::TRANSPARENT })
            .hover(c.hover).press(c.pressed)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .role("option")
            .checked(on)
            .label(shown.clone())
            .child(text(shown).font(ty::LABEL).color(c.ink))
            .on_press(move |s: &mut State| s.layer_name_select(index))
    });
    let button = |key: &str, label: &str, on_press: fn(&mut State)| chip(format!("preferences-layer-name-{key}"), label.to_owned(), false, c).on_press(on_press);
    let actions = row()
        .gap(6.0)
        .px(space::ROW_PAD)
        .flex_wrap()
        .child(button("add", "Add", State::layer_name_add))
        .child(button("edit", "Edit", State::layer_name_edit))
        .child(button("remove", "Remove", State::layer_name_remove));
    let form = p.layer_name_form.as_ref().map(|form| layer_name_form(p, form, c));
    let empty = p.layer_name_list().is_empty().then(|| text("No user layer has a name.").font(ty::LABEL).color(c.ink_muted).px(12.0));
    col().gap(4.0).child(col().key("preferences-layer-names").gap(1.0).px(space::ROW_PAD).max_h(220.0).scroll(ScrollSpec { stick_bottom: false }).children(items).children(empty)).child(actions).children(form)
}

fn layer_name_form(p: &Preferences, form: &super::layer_names::LayerNameForm, c: &Colors) -> El {
    let input = |edit: &rune::TextEdit, label: &'static str, key: &'static str, on_edit: fn(&mut State) -> &mut rune::TextEdit| {
        TextInput::new(edit).width(Some(FIELD_W)).label(label).text_style(ty::LABEL).height(28.0).on_edit(on_edit).build(&p.kit).key(key)
    };
    col()
        .gap(6.0)
        .px(space::ROW_PAD)
        .py(8.0)
        .child(group_label(c, if form.editing.is_some() { "Edit layer name" } else { "Add layer name" }))
        .child(labelled(c, "Layer", row().role("radiogroup").label("Layer").flex_wrap().gap(4.0).grow(1.0).min_w(0.0).children(super::layer_names::user_layers().into_iter().map(|layer| {
            chip(format!("preferences-layer-name-layer-{}", layer.name()), layer.name(), layer == form.layer, c).on_press(move |s: &mut State| s.layer_name_pick(layer))
        }))))
        .child(labelled(c, "Name", input(&form.name, "Name", "preferences-layer-name-name", super::layer_names::name_of_form)))
        .children(form.error.as_ref().map(|error| text(error.clone()).font(ty::LABEL).color(c.error).wrap().px(space::ROW_PAD)))
        .child(row().gap(6.0).child(chip("preferences-layer-name-ok".to_owned(), "OK".to_owned(), false, c).on_press(|s: &mut State| s.layer_name_ok())).child(chip("preferences-layer-name-cancel".to_owned(), "Cancel".to_owned(), false, c).on_press(|s: &mut State| s.layer_name_cancel())))
}

fn grid_form(p: &Preferences, form: &super::grid_list::GridForm, c: &Colors) -> El {
    let input = |edit: &rune::TextEdit, label: &'static str, key: &'static str, on_edit: fn(&mut State) -> &mut rune::TextEdit| {
        TextInput::new(edit).width(Some(FIELD_W)).label(label).text_style(ty::LABEL).height(28.0).on_edit(on_edit).build(&p.kit).key(key)
    };
    let linked = Checkbox::new(form.linked).on_toggle(|s: &mut State| s.grid_form_linked()).build(&p.kit).key("preferences-grid-linked").label("Linked");
    col()
        .gap(6.0)
        .px(space::ROW_PAD)
        .py(8.0)
        .child(group_label(c, if form.editing.is_some() { "Edit grid" } else { "Add grid" }))
        .child(labelled(c, "Name (optional)", input(&form.name, "Name", "preferences-grid-name", super::grid_list::name_of)))
        .child(labelled(c, "X (mm)", input(&form.x, "X", "preferences-grid-x", super::grid_list::x_of)))
        .child(labelled(c, "Y (mm)", input(&form.y, "Y", "preferences-grid-y", super::grid_list::y_of).disabled(form.linked)))
        .child(row().gap(8.0).items_center().px(space::ROW_PAD).child(linked).child(text("Linked").font(ty::LABEL).color(c.ink)))
        .children(form.error.as_ref().map(|error| text(error.clone()).font(ty::LABEL).color(c.error).wrap().px(space::ROW_PAD)))
        .child(row().gap(6.0).child(chip("preferences-grid-form-ok".to_owned(), "OK".to_owned(), false, c).on_press(|s: &mut State| s.grid_form_ok())).child(chip("preferences-grid-form-cancel".to_owned(), "Cancel".to_owned(), false, c).on_press(|s: &mut State| s.grid_form_cancel())))
}

fn theme_controls(p: &Preferences, c: &Colors) -> (El, El, Option<El>) {
    let themes = p.colors.choices.iter().map(|choice| {
        let on = choice.palette == p.colors.current && choice.file.as_ref().is_none_or(|file| *file == p.colors.current_file);
        let key = choice.file.as_ref().map_or_else(|| format!("preferences-theme-{}", choice.name), |file| format!("preferences-theme-file-{file}"));
        let choice = choice.clone();
        chip(key, choice.name.clone(), on, c).on_press(move |s: &mut State| s.preferences_theme_choice(&choice))
    });
    let themes = labelled(c, "Color theme", row().role("radiogroup").label("Color theme").flex_wrap().gap(6.0).grow(1.0).min_w(0.0).children(themes)).pb(8.0);
    let actions = row().gap(6.0).px(space::ROW_PAD).py(4.0)
        .child(chip("preferences-new-theme".to_owned(), "New Theme".to_owned(), false, c).on_press(|s: &mut State| s.new_color_theme()))
        .child(chip("preferences-open-theme-folder".to_owned(), "Open Theme Folder".to_owned(), false, c).on_press(|s: &mut State| s.open_theme_folder()));
    let note = (!p.colors.editable).then(|| text("This theme is read-only. New Theme makes a copy that you can edit.").font(ty::LABEL).color(c.ink_muted).wrap().px(space::ROW_PAD));
    (themes, actions, note)
}

fn layer_swatch(layer: i32, name: &str, color: &Color4d, c: &Colors) -> El {
    let swatch = color::swatch(color, 24.0, c)
        .key(crate::shell::layers_panel::colors::swatch_key(layer))
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("button")
        .label(name.to_owned())
        .help("Change color")
        .on_press(move |s: &mut State| s.press_swatch(layer));
    labelled(c, name, swatch)
}

fn schematic_colors(p: &Preferences, c: &Colors) -> El {
    let (themes, actions, note) = theme_controls(p, c);
    let swatches = p.colors.schematic.iter().map(|(layer, name, color)| layer_swatch(*layer, name, color, c));
    let label = "Override individual item colors";
    let check = Checkbox::new(p.colors.override_item_colors).on_toggle(|s: &mut State| s.toggle_override_item_colors()).build(&p.kit).key("preferences-override-item-colors").label(label);
    let override_colors = row().gap(8.0).items_center().px(space::ROW_PAD).min_h(ROW_H).child(check).child(text(label).font(ty::LABEL).color(c.ink).wrap().grow(1.0).min_w(0.0));
    let preview = row().key("preferences-color-preview").w_full().h(COLOR_PREVIEW_SIZE.1 as f32).radius(radius::ROW).justify_center().child(rune::effect(CANVAS_MARK + PREVIEW as u32).w(COLOR_PREVIEW_SIZE.0 as f32).h_full());
    col().gap(2.0).child(group_label(c, "Preview").mt(10.0)).child(preview).child(group_label(c, "Theme").mt(10.0)).child(themes).child(actions).children(note).child(override_colors).child(group_label(c, "Layers and objects").mt(10.0)).children(swatches)
}

fn footprint_swatch(layer: i32, name: &str, color: &Color4d, c: &Colors) -> El {
    let swatch = color::swatch(color, 24.0, c)
        .key(format!("footprint-swatch{layer}"))
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("button")
        .label(name.to_owned())
        .help("Change color")
        .on_press(move |s: &mut State| s.press_footprint_swatch(layer));
    labelled(c, name, swatch)
}

fn footprint_colors(p: &Preferences, c: &Colors) -> El {
    let editable = p.colors.footprint_editable;
    let note = (!editable).then(|| text("This theme is read-only. New Theme makes a copy that you can edit.").font(ty::LABEL).color(c.ink_muted).wrap().px(space::ROW_PAD));
    let new_theme = row().px(space::ROW_PAD).py(4.0).child(chip("preferences-new-footprint-theme".to_owned(), "New Theme".to_owned(), false, c).on_press(|s: &mut State| s.new_footprint_theme()));
    let swatches = p.colors.footprint_layers().into_iter().map(|(layer, name, color)| footprint_swatch(layer, name, color, c));
    col().gap(2.0).child(new_theme).children(note).child(group_label(c, "Layers and objects").mt(10.0)).children(swatches)
}

fn gerber_colors(p: &Preferences, c: &Colors) -> El {
    let note = (!p.colors.editable).then(|| text("Colors can be edited when the PCB editor uses a user theme (New Theme on the PCB Editor page).").font(ty::LABEL).color(c.ink_muted).wrap().px(space::ROW_PAD));
    let swatches = p.colors.gerber.iter().map(|(layer, name, color)| layer_swatch(*layer, name, color, c));
    col().gap(2.0).children(note).child(group_label(c, "Layers and objects").mt(10.0)).children(swatches)
}

fn layer_colors(p: &Preferences, c: &Colors) -> El {
    let (themes, actions, note) = theme_controls(p, c);
    let swatches = p.colors.layers.iter().map(|(layer, name, color)| layer_swatch(*layer, name, color, c));
    let preview = row().key("preferences-color-preview").w_full().h(COLOR_PREVIEW_SIZE.1 as f32).radius(radius::ROW).justify_center().child(rune::effect(CANVAS_MARK + PREVIEW as u32).w(COLOR_PREVIEW_SIZE.0 as f32).h_full());
    col().gap(2.0).child(group_label(c, "Preview").mt(10.0)).child(preview).child(group_label(c, "Theme").mt(10.0)).child(themes).child(actions).children(note).child(group_label(c, "Layers and objects").mt(10.0)).children(swatches)
}

fn swatch_key((page, index): (usize, usize)) -> String {
    format!("preferences-swatch-{page}-{index}")
}

pub fn picker_overlay(s: &State, window: [f32; 2]) -> Option<El> {
    let picker = s.ui.layer_picker.as_ref()?;
    if !matches!(picker.host, Host::Preference(..) | Host::Layer(_) | Host::FootprintLayer(_)) {
        return None;
    }
    s.preferences.as_ref()?;
    let inset = (window[0] - WIDTH.min(window[0] - 2.0 * space::EDGE)) / 2.0 + 16.0;
    Some(row().key("preferences-picker-scrim").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).items_center().justify_end().pr(inset).modal(true, |s: &mut State| s.ui.layer_picker = None).child(color::view(picker, &s.theme)))
}

fn found(p: &Preferences, t: &crate::theme::Theme, hits: &[(usize, usize)]) -> Vec<El> {
    let c = &t.c;
    if hits.is_empty() {
        return vec![text("No setting matches the search.").font(ty::LABEL).color(c.ink_muted).px(space::ROW_PAD).py(8.0)];
    }
    let mut rows = Vec::new();
    let mut page = usize::MAX;
    for &at in hits {
        if at.0 != page {
            page = at.0;
            rows.push(group_label(c, &format!("{}: {}", PAGES[page].group, PAGES[page].title)).mt(10.0));
        }
        rows.push(body_row(p, at, t));
    }
    rows
}

fn body(p: &Preferences, t: &crate::theme::Theme, room: f32) -> El {
    let rows = match p.matches() {
        Some(hits) => found(p, t, &hits),
        None => (0..PAGES[p.page].rows.len()).map(|index| body_row(p, (p.page, index), t)).collect(),
    };
    col().grow(1.0).min_w(0.0).h(room).child(col().key("preferences-rows").grow(1.0).min_h(0.0).py(8.0).gap(4.0).scroll(ScrollSpec { stick_bottom: false }).children(rows))
}

fn footer(p: &Preferences, c: &Colors) -> El {
    let note = (!p.invalid.is_empty()).then(|| {
        row().key("preferences-invalid")
            .min_w(0.0)
            .shrink()
            .h(ROW_H)
            .px(8.0)
            .items_center()
            .radius(radius::ROW)
            .hover(c.hover).press(c.pressed)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .role("button")
            .label("Show the field")
            .child(text(p.invalid_message()).font(ty::LABEL).color(c.error).truncate().min_w(0.0))
            .on_press_tx(|s: &mut State, tx| s.preferences_show_invalid(tx))
    });
    let notice = p.notice.filter(|_| p.invalid.is_empty()).map(|message| row().key("preferences-notice").min_w(0.0).shrink().role("status").label(message).child(text(message).font(ty::LABEL).color(c.ink_muted).truncate().min_w(0.0)));
    row().h(FOOTER_H)
        .px(16.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .children(note)
        .children(notice)
        .child(spacer())
        .child(Button::new("Cancel").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.close_preferences()).build(&p.kit).key("preferences-cancel"))
        .child(Button::new("OK").variant(ButtonVariant::Submit).disabled(!p.invalid.is_empty()).on_press(|s: &mut State| s.preferences_ok()).build(&p.kit).key("preferences-ok").default_button())
}

pub fn view(s: &State, p: &Preferences, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let room = h - FOOTER_H - HEADER_H;
    let title = row().h(HEADER_H).px(16.0).gap(16.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let sheet = col()
        .key("preferences")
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
        .child(row().h(room).child(tree(p, c).h(room)).child(body(p, &s.theme, room)))
        .child(footer(p, c))
        .on_key(|s: &mut State, ev, tx| {
            let broken = s.preferences.as_ref().is_some_and(|p| !p.invalid.is_empty());
            if ev.key == Key::Enter && broken {
                tx.instant();
                s.preferences_show_invalid(tx);
            }
            ev.key == Key::Enter && broken
        });
    el().key("preferences-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.close_preferences();
        })
        .center()
        .child(sheet)
}
