use super::fontconfig::{database, find_font, list_fonts, match_font};

#[test]
fn a_remembered_font_match_equals_a_fresh_match() {
    let mut names: Vec<String> = list_fonts(&[]).into_iter().take(60).collect();
    names.extend(["KiCad Font", "Arial", "Arial Bold", "Helvetica Neue", "Noto Sans", "sans-serif", "monospace", "No Such Font 7"].map(String::from));
    for name in &names {
        for (bold, italic) in [(false, false), (true, false), (false, true), (true, true)] {
            let first = format!("{:?}", find_font(name, bold, italic, &[]));
            let again = format!("{:?}", find_font(name, bold, italic, &[]));
            let fresh = format!("{:?}", match_font(&database(&[]).0, name, bold, italic));
            assert_eq!(first, fresh, "{name} bold {bold} italic {italic}");
            assert_eq!(again, fresh, "{name} bold {bold} italic {italic}");
        }
    }
}

#[test]
fn an_embedded_font_file_replaces_a_remembered_substitute() {
    let file = std::path::PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad/qa/resources/fonts/symbol_pua_test.ttf");
    let before = find_font("KiCadSymbolTest", false, false, &[]);
    assert!(before.as_ref().is_none_or(|found| found.file != file), "the family is not installed: {before:?}");
    let after = find_font("KiCadSymbolTest", false, false, std::slice::from_ref(&file)).expect("the embedded face matches its family");
    assert_eq!(after.file, file);
    assert_eq!(format!("{:?}", find_font("KiCadSymbolTest", false, false, &[])), format!("{:?}", Some(&after)), "the new match is remembered");
}
