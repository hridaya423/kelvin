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
