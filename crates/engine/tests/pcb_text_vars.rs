// Port of KiCad 10.0.8 qa/tests/pcbnew/test_text_variable_resolution.cpp, the text variable cases of
// qa/tests/pcbnew/test_variant.cpp (FootprintFieldShownTextForVariant, BoardVariantTextVars) and of
// qa/tests/pcbnew/test_footprint.cpp (the VALUE token of a footprint without its mandatory fields).

use kelvin_engine::pcb::board::{Board, BoardVariant};
use kelvin_engine::pcb::footprint::Footprint;
use kelvin_engine::pcb::text::{FieldId, Text};
use kelvin_engine::pcb::text_vars::{board_resolve, field_shown_text, footprint_resolve, shown_text, BoardProject};

fn board_with_project() -> Board {
    Board { project: Some(BoardProject::default()), ..Board::default() }
}

fn project_var(board: &mut Board, name: &str, value: &str) {
    board.project.as_mut().expect("the fixture has a project").vars.text_vars.insert(name.into(), value.into());
}

fn resolve(board: &Board, name: &str) -> Option<String> {
    let mut token = name.to_string();
    board_resolve(board, &mut token, 0).then_some(token)
}

#[test]
fn pcb_var_precedence_cases() {
    let cases: [(&str, fn()); 3] = [
        ("project_text_vars_take_precedence", || {
            let mut board = board_with_project();
            project_var(&mut board, "MYVAR", "project_value");
            board.properties.insert("MYVAR".into(), "cached_board_value".into());
            assert_eq!(resolve(&board, "MYVAR").as_deref(), Some("project_value"));
        }),
        ("title_block_vars_take_precedence", || {
            let mut board = board_with_project();
            board.title_block.title = "board_title".into();
            project_var(&mut board, "TITLE", "project_title");
            board.properties.insert("TITLE".into(), "cached_board_value".into());
            assert_eq!(resolve(&board, "TITLE").as_deref(), Some("board_title"));
        }),
        ("board_properties_fallback", || {
            let mut board = board_with_project();
            board.properties.insert("LEGACY_VAR".into(), "legacy_value".into());
            assert_eq!(resolve(&board, "LEGACY_VAR").as_deref(), Some("legacy_value"));
        }),
    ];
    for (label, case) in cases {
        if let Err(payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(case)) {
            let message = payload.downcast_ref::<&str>().map(|text| (*text).to_owned()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_default();
            panic!("{label}: {message}");
        }
    }
}

#[test]
fn pcb_text_resolves_project_vars() {
    let mut board = board_with_project();
    project_var(&mut board, "VERSION", "3.5");
    board.properties.insert("VERSION".into(), "cached_board_value".into());
    let mut text = Text::new_on_board();
    text.base.text = "Version: ${VERSION}".into();
    assert_eq!(shown_text(&board, None, &text, 0), "Version: 3.5");
    project_var(&mut board, "VERSION", "4.0");
    assert_eq!(shown_text(&board, None, &text, 0), "Version: 4.0");
}

#[test]
fn footprint_field_shown_text_for_variant() {
    let mut board = Board::default();
    board.variants.push(BoardVariant { name: "Production".into(), description: String::new() });
    board.set_current_variant("Production");
    let mut footprint = Footprint::new();
    let value = footprint.fields.iter_mut().find(|field| field.id == FieldId::Value).expect("a footprint has a value");
    value.text.base.text = "10K".into();
    footprint.add_variant("Production").expect("a variant name").fields.insert("Value".into(), "22K".into());
    let value = footprint.fields.iter().find(|field| field.id == FieldId::Value).expect("a footprint has a value");
    assert_eq!(field_shown_text(&board, &footprint, value, 0), "22K");
    board.set_current_variant("");
    assert_eq!(field_shown_text(&board, &footprint, value, 0), "10K");
}

#[test]
fn board_variant_text_vars() {
    let mut board = Board::default();
    board.variants.push(BoardVariant { name: "Production".into(), description: "Production build".into() });
    board.set_current_variant("Production");
    assert_eq!(resolve(&board, "VARIANT").as_deref(), Some("Production"));
    assert_eq!(resolve(&board, "VARIANT_DESC").as_deref(), Some("Production build"));
    board.set_current_variant("");
    assert_eq!(resolve(&board, "VARIANT").as_deref(), Some(""));
}

#[test]
fn value_token_of_a_footprint_without_mandatory_fields() {
    let board = Board::default();
    let mut footprint = Footprint::new();
    footprint.fields.retain(|field| !matches!(field.id, FieldId::Reference | FieldId::Value));
    let mut token = "VALUE".to_string();
    assert!(footprint_resolve(&board, &footprint, &mut token, 0));
    assert!(token.is_empty());
}
