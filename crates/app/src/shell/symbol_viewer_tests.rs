use super::{State, View};

fn property(name: &str, value: &str, hidden: bool) -> String {
    format!("(property \"{name}\" \"{value}\" (at 0 0 0) (effects (font (size 1.27 1.27)){}))\n", if hidden { " hide" } else { "" })
}

fn pin(number: usize, unit: usize, body_style: usize) -> (String, String) {
    let part = format!("(pin passive line (at -5.08 {} 0) (length 2.54) (name \"P{number}\" (effects (font (size 1.27 1.27)))) (number \"{number}\" (effects (font (size 1.27 1.27)))))\n", number as f64 * 2.54);
    (format!("(symbol \"S_{unit}_{body_style}\" (rectangle (start -2.54 7.62) (end 2.54 -2.54) (stroke (width 0.254) (type default)) (fill (type background)))\n{part})\n"), part)
}

fn symbol(name: &str, tags: &str, description: &str, units: usize, demorgan: bool) -> String {
    let mut parts = String::new();
    for unit in 1..=units {
        for body_style in 1..=if demorgan { 2 } else { 1 } {
            parts.push_str(&pin(unit, unit, body_style).0.replace("S_", &format!("{name}_")));
        }
    }
    let fields = [property("Reference", "U", false), property("Value", name, false), property("Footprint", "", true), property("Datasheet", "", true), property("Description", description, true), property("ki_keywords", tags, true)].concat();
    let style = if demorgan { "(body_styles demorgan)\n" } else { "" };
    format!("(symbol \"{name}\" {style}(in_bom yes) (on_board yes)\n{fields}{parts})\n")
}

fn viewer_state(name: &str) -> (State, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("kelvin-symbol-viewer-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mini = [symbol("Gate", "logic nand", "quad gate", 4, true), symbol("Amp2", "opamp", "dual amp", 2, false), symbol("Amp10", "opamp", "tenfold amp", 1, false), symbol("Amp9", "opamp", "ninefold amp", 1, false)].concat();
    let other = symbol("Plug", "socket", "a plug", 1, false);
    for (library, parts) in [("Mini", mini), ("Other", other)] {
        std::fs::write(dir.join(format!("{library}.kicad_sym")), format!("(kicad_symbol_lib (version 20241209) (generator \"kicad_symbol_editor\") (generator_version \"9.0\")\n{parts})\n")).unwrap();
    }
    std::fs::write(dir.join("p.kicad_pro"), "{ \"libraries\": { \"pinned_symbol_libs\": [\"Other\"] } }\n").unwrap();
    std::fs::write(
        dir.join("sym-lib-table"),
        "(sym_lib_table (version 7)\n(lib (name \"Mini\") (type \"KiCad\") (uri \"${KIPRJMOD}/Mini.kicad_sym\") (options \"\") (descr \"\"))\n(lib (name \"Other\") (type \"KiCad\") (uri \"${KIPRJMOD}/Other.kicad_sym\") (options \"\") (descr \"\")))\n",
    )
    .unwrap();
    std::fs::write(dir.join("p.kicad_sch"), "(kicad_sch (version 20250114) (generator \"eeschema\") (generator_version \"9.0\") (uuid \"11111111-1111-1111-1111-111111111111\") (paper \"A4\") (lib_symbols))\n").unwrap();
    let mut s = State::blank();
    s.install(crate::shell::open::open(&dir.join("p.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    (s, dir)
}

fn libraries(s: &State) -> Vec<(String, bool)> {
    s.symbol_viewer.as_ref().unwrap().libraries.iter().map(|entry| (entry.name.clone(), entry.pinned)).collect()
}

fn symbols(s: &State) -> Vec<String> {
    s.symbol_viewer.as_ref().unwrap().symbols.iter().map(|entry| entry.name.clone()).collect()
}

#[test]
fn the_browser_lists_pinned_libraries_first_and_the_symbols_in_natural_order_with_nothing_selected() {
    let (mut s, dir) = viewer_state("lists");
    s.run(super::keymap::Action::ShowSymbolBrowser);
    let listed = libraries(&s);
    assert_eq!(listed[0], ("Other".to_owned(), true), "a pinned library comes first");
    assert!(listed[1..].iter().all(|(_, pinned)| !pinned) && listed.iter().any(|(name, _)| name == "Mini"));
    let viewer = s.symbol_viewer.as_ref().unwrap();
    assert_eq!((viewer.library.as_str(), viewer.symbol.as_str(), viewer.drawn), ("Other", "", false), "no symbol is selected until one is clicked");
    s.sv_click_library("Mini");
    assert_eq!(symbols(&s), ["Amp2", "Amp9", "Amp10", "Gate"], "the numbers inside names sort as numbers");
    s.sv_step_symbol(true);
    assert_eq!(s.symbol_viewer.as_ref().unwrap().symbol, "", "Down with nothing selected selects nothing");
    s.sv_click_symbol("Amp9");
    s.sv_step_symbol(true);
    assert_eq!(s.symbol_viewer.as_ref().unwrap().symbol, "Amp10");
    s.sv_step_symbol(true);
    assert_eq!(s.symbol_viewer.as_ref().unwrap().symbol, "Gate");
    s.sv_step_symbol(true);
    assert_eq!(s.symbol_viewer.as_ref().unwrap().symbol, "Gate", "the last symbol stays");
    assert!(s.symbol_viewer.as_ref().unwrap().drawn, "the symbol is drawn in the preview");
    assert!(s.symbol_viewer.as_ref().unwrap().library_path.ends_with("Mini.kicad_sym"), "the title names the library file");
    s.sv_close();
    s.ui.common.session_pinned_symbol_libs = vec!["Mini".to_owned()];
    s.run(super::keymap::Action::ShowSymbolBrowser);
    let names: Vec<_> = libraries(&s).into_iter().filter(|(_, pinned)| *pinned).map(|(name, _)| name).collect();
    assert_eq!(names, ["Mini", "Other"], "a library pinned in the session settings of the common file is pinned too");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_filters_keep_the_matching_libraries_and_the_symbols_that_match_a_term_or_the_pin_count() {
    let (mut s, dir) = viewer_state("filters");
    s.open_symbol_viewer();
    s.sv_click_library("Mini");
    s.sv_click_symbol("Amp2");
    s.symbol_viewer.as_mut().unwrap().symbol_filter = rune::TextEdit::new("opamp");
    s.sv_recreate_symbols();
    assert_eq!(symbols(&s), ["Amp2", "Amp9", "Amp10"], "a keyword matches");
    assert_eq!(s.symbol_viewer.as_ref().unwrap().symbol, "Amp2", "a symbol that stays in the list stays selected");
    s.symbol_viewer.as_mut().unwrap().symbol_filter = rune::TextEdit::new("4");
    s.sv_recreate_symbols();
    assert_eq!(symbols(&s), ["Gate"], "a number matches the pin count");
    assert_eq!(s.symbol_viewer.as_ref().unwrap().symbol, "", "the symbol that the filter drops is no longer selected");
    s.symbol_viewer.as_mut().unwrap().symbol_filter = rune::TextEdit::new("nothing");
    s.sv_recreate_symbols();
    assert!(symbols(&s).is_empty() && !s.symbol_viewer.as_ref().unwrap().drawn);
    s.symbol_viewer.as_mut().unwrap().symbol_filter = rune::TextEdit::new("");
    s.symbol_viewer.as_mut().unwrap().library_filter = rune::TextEdit::new("oth");
    s.sv_recreate_libraries();
    let kept = libraries(&s);
    assert!(kept[0] == ("Other".to_owned(), true) && kept.iter().all(|(name, _)| name != "Mini"), "the pinned match comes first and the library without the term is gone");
    assert_eq!(s.symbol_viewer.as_ref().unwrap().library, "Other", "the library that the filter drops is replaced by the first one left");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_unit_and_body_style_choices_follow_the_symbol_and_reset_when_another_symbol_is_chosen() {
    let (mut s, dir) = viewer_state("units");
    s.open_symbol_viewer();
    s.sv_click_library("Mini");
    s.sv_click_symbol("Amp9");
    let viewer = s.symbol_viewer.as_ref().unwrap();
    assert!(viewer.unit_labels.is_empty() && viewer.body_style_labels.is_empty(), "a symbol with one unit and one body style has no choice");
    s.sv_click_symbol("Gate");
    let viewer = s.symbol_viewer.as_ref().unwrap();
    assert_eq!(viewer.unit_labels, ["Unit A", "Unit B", "Unit C", "Unit D"]);
    assert_eq!(viewer.body_style_labels, ["Standard", "Alternate"]);
    s.sv_choose_unit("Unit C");
    s.sv_choose_body_style("Alternate");
    let viewer = s.symbol_viewer.as_ref().unwrap();
    assert_eq!((viewer.unit, viewer.body_style, viewer.drawn), (3, 2, true));
    s.sv_click_symbol("Amp2");
    let viewer = s.symbol_viewer.as_ref().unwrap();
    assert_eq!((viewer.unit, viewer.body_style, viewer.unit_labels.len(), viewer.body_style_labels.len()), (1, 1, 2, 0), "a new symbol shows its first unit and its first body style");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn add_symbol_to_schematic_closes_the_browser_and_starts_placing_the_shown_unit_and_body_style() {
    let (mut s, dir) = viewer_state("add");
    s.open_symbol_viewer();
    s.sv_click_library("Mini");
    s.sv_click_symbol("Gate");
    s.sv_choose_unit("Unit B");
    s.sv_choose_body_style("Alternate");
    s.sv_add_to_schematic();
    assert!(s.symbol_viewer.is_none() && s.ui.view == View::Schematic);
    let Some(super::tools::Active::SheetDraw(draw)) = &s.tools.active else { panic!("the symbol placement tool runs") };
    let placing = draw.placing.as_ref().expect("a symbol is held");
    assert_eq!((placing.lib_id.as_str(), placing.unit, placing.body_style), ("Mini:Gate", Some(2), Some(2)));
    let _ = std::fs::remove_dir_all(dir);
}
