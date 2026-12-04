use std::path::Path;

use super::keymap::Action;
use super::palette::form::Input;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn opened() -> Option<State> {
    Path::new(PIC).parent().filter(|directory| directory.is_dir())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.run(Action::SchEditTextAndGraphics);
    Some(s)
}

fn typed(s: &State, name: &str) -> String {
    let field = s.palette.form.as_ref().unwrap().fields.iter().find(|field| field.def.name == name).unwrap();
    match &field.input {
        Input::Text(edit) => edit.text.clone(),
        _ => panic!("{name} is not a text field"),
    }
}

#[test]
fn the_length_controls_show_their_unit_beside_the_value() {
    let Some(s) = opened() else { return crate::test_skip::skipped() };
    let form = s.palette.form.as_ref().unwrap();
    for name in ["text_size", "line_width", "junction_size"] {
        let field = form.fields.iter().find(|field| field.def.name == name).unwrap();
        assert!(field.unit(form.units).is_some(), "{name} shows a unit");
    }
}

#[test]
fn the_filters_come_back_when_the_dialog_opens_again() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let form = s.palette.form.as_mut().unwrap();
    for (name, text) in [("filter_field_name", "Val*"), ("filter_reference", "R*"), ("filter_symbol", "Device:*"), ("filter_net", "GND")] {
        assert!(form.fill(name, text));
    }
    crate::dialogs::remember(&mut s);
    s.palette.form = None;
    s.run(Action::SchEditTextAndGraphics);
    for (name, text) in [("filter_field_name", "Val*"), ("filter_reference", "R*"), ("filter_symbol", "Device:*"), ("filter_net", "GND")] {
        assert_eq!(typed(&s, name), text, "{name} is remembered");
    }
}

#[test]
fn the_bold_italic_and_visible_controls_are_three_state_boxes_that_cycle_through_unchecked_checked_and_leave() {
    let Some(s) = opened() else { return crate::test_skip::skipped() };
    let form = s.palette.form.as_ref().unwrap();
    for field in &form.fields {
        let expected = matches!(field.def.name, "bold" | "italic" | "visible" | "show_field_names");
        assert_eq!(field.three_state, expected, "{}", field.def.name);
    }
    let bold = form.fields.iter().find(|field| field.def.name == "bold").unwrap();
    assert!(matches!(bold.input, Input::Choice(Some(0))), "the box starts on Leave unchanged, the indeterminate state");
    assert_eq!(bold.choice_labels, ["Leave unchanged", "Yes", "No"]);
    let cycle: Vec<usize> = std::iter::successors(Some(0), |&state| Some(super::palette::form::three_state_next(Some(state)))).skip(1).take(4).collect();
    assert_eq!(cycle, [2, 1, 0, 2], "as the three-state box of wxWidgets: indeterminate, unchecked, checked, indeterminate");
}

#[test]
fn the_color_controls_are_swatches_that_show_the_typed_color_and_offer_the_color_table_of_kicad() {
    use super::palette::form::swatch_color;
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let form = s.palette.form.as_mut().unwrap();
    for field in &form.fields {
        let expected = matches!(field.def.name, "text_color" | "line_color" | "fill_color" | "junction_color");
        assert_eq!(field.swatch, expected, "{}", field.def.name);
    }
    let field = form.fields.iter().find(|field| field.def.name == "text_color").unwrap();
    assert_eq!(field.pick_empty, "No change");
    assert_eq!(field.picks.len(), 1 + kelvin_engine::settings::color4d::NBCOLORS as usize, "Default and the 35 colors of the table");
    assert_eq!((field.picks[0].value.as_str(), field.picks[0].color.is_none()), ("default", true));
    let black = field.picks.iter().find(|pick| pick.label == "Black").unwrap();
    assert_eq!(black.value, "#000000");
    let red = field.picks.iter().find(|pick| pick.label == "Red 4").unwrap();
    assert_eq!((red.value.as_str(), red.color.is_some()), ("#FF0000", true));
    assert!(swatch_color("#FF0000").is_some_and(|color| color.r > 0.99 && color.g < 0.01), "the preview shows the typed color");
    assert!(swatch_color("#00FF0080").is_some_and(|color| (color.a - 0.5).abs() < 0.01), "with its opacity");
    assert!(swatch_color("").is_none() && swatch_color("default").is_none() && swatch_color("not a color").is_none(), "no preview for no change, the default and a text that is no color");
    assert!(form.fill("text_color", "#336699"));
    assert_eq!(typed(&s, "text_color"), "#336699");
}
