// Port of KiCad 10.0.8 common/font/fontconfig.cpp (FONTCONFIG::FindFont). The fontconfig match itself is approximated on top of fontdb: the family list that the alias rules of KiCad's fontconfig configuration (etc/fonts/conf.d, in fontconfig_aliases.txt) give, then style string, slant and weight within the first family that exists.
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindResult {
    Ok,
    Substitute,
    MissingBold,
    MissingItal,
    MissingBoldItal,
}

#[derive(Debug, Clone)]
pub struct FoundFont {
    pub file: PathBuf,
    pub face_index: u32,
    pub name: String,
    pub result: FindResult,
}

const ALIASES: &str = include_str!("fontconfig_aliases.txt");

const GENERIC_FAMILIES: [&str; 3] = ["sans-serif", "serif", "monospace"];

fn family_list(name: &str) -> Vec<String> {
    let mut families = vec![name.to_string()];
    for rule in ALIASES.lines() {
        let mut fields = rule.split('\t');
        let kind = fields.next().unwrap_or_default();
        if kind == "append-sans-serif" {
            if !families.iter().any(|family| GENERIC_FAMILIES.contains(&family.as_str())) {
                families.push("sans-serif".to_string());
            }
            continue;
        }
        let (Some(family), Some(targets)) = (fields.next(), fields.next()) else { continue };
        let wanted = normalised(family);
        let Some(at) = families.iter().position(|candidate| normalised(candidate) == wanted) else { continue };
        let targets = targets.split('|').map(str::to_string);
        match kind {
            "prefer" => drop(families.splice(at..at, targets)),
            "accept" => drop(families.splice(at + 1..at + 1, targets)),
            _ => families.extend(targets),
        }
    }
    families
}

struct Fonts {
    database: fontdb::Database,
    loaded: Vec<PathBuf>,
    found: HashMap<(String, bool, bool), Option<FoundFont>>,
}

fn fonts(embedded_files: &[PathBuf]) -> MutexGuard<'static, Fonts> {
    static FONTS: OnceLock<Mutex<Fonts>> = OnceLock::new();
    let mut guard = FONTS
        .get_or_init(|| {
            let mut database = fontdb::Database::new();
            database.load_system_fonts();
            Mutex::new(Fonts { database, loaded: Vec::new(), found: HashMap::new() })
        })
        .lock()
        .expect("font database lock");
    for file in embedded_files {
        if !guard.loaded.contains(file) {
            guard.database.load_font_file(file).ok();
            guard.loaded.push(file.clone());
            guard.found.clear();
        }
    }
    guard
}

pub fn add_font_files(embedded_files: &[PathBuf]) -> bool {
    let known = fonts(&[]).loaded.len();
    fonts(embedded_files).loaded.len() > known
}

fn normalised(name: &str) -> String {
    name.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect()
}

fn fc_weight(open_type_weight: u16) -> i32 {
    match open_type_weight {
        0..=100 => 0,
        101..=200 => 40,
        201..=300 => 50,
        301..=399 => 75,
        400 => 80,
        401..=500 => 100,
        501..=600 => 180,
        601..=700 => 200,
        701..=800 => 205,
        801..=900 => 210,
        _ => 215,
    }
}

fn slant(style: fontdb::Style) -> i32 {
    match style {
        fontdb::Style::Normal => 0,
        fontdb::Style::Italic => 100,
        fontdb::Style::Oblique => 110,
    }
}

fn style_names(database: &fontdb::Database, id: fontdb::ID) -> Vec<String> {
    database
        .with_face_data(id, |data, index| {
            let Ok(face) = rustybuzz::ttf_parser::Face::parse(data, index) else {
                return Vec::new();
            };
            let mut names: Vec<_> = face.names().into_iter().filter(|name| (name.name_id == 2 || name.name_id == 17) && name.is_unicode()).collect();
            names.sort_by_key(|name| name.language_id != 0x0409);
            names.into_iter().filter_map(|name| name.to_string()).collect()
        })
        .unwrap_or_default()
}

fn legacy_families(database: &fontdb::Database, id: fontdb::ID) -> Vec<String> {
    database
        .with_face_data(id, |data, index| {
            let Ok(face) = rustybuzz::ttf_parser::Face::parse(data, index) else {
                return Vec::new();
            };
            face.names().into_iter().filter(|name| (name.name_id == 1 || name.name_id == 16) && name.is_unicode()).filter_map(|name| name.to_string()).collect()
        })
        .unwrap_or_default()
}

struct Candidate {
    id: fontdb::ID,
    score: (u32, i32, i32),
}

fn best_in_family(database: &fontdb::Database, family: &str, bold: bool, italic: bool, legacy: bool) -> Option<fontdb::ID> {
    let wanted = normalised(family);
    let mut pattern_styles = Vec::new();
    if bold {
        pattern_styles.push("bold");
    }
    if italic {
        pattern_styles.push("italic");
    }
    let mut best: Option<Candidate> = None;
    for face in database.faces() {
        let listed = face.families.iter().any(|(name, _)| normalised(name) == wanted);
        if !listed && !(legacy && legacy_families(database, face.id).iter().any(|name| normalised(name) == wanted)) {
            continue;
        }
        let style_score = if pattern_styles.is_empty() || style_names(database, face.id).iter().any(|style| pattern_styles.contains(&normalised(style).as_str())) { 0 } else { 1 };
        let score = (style_score, (slant(face.style) - 0).abs(), (fc_weight(face.weight.0) - 80).abs());
        if best.as_ref().is_none_or(|current| score < current.score) {
            best = Some(Candidate { id: face.id, score });
        }
    }
    best.map(|candidate| candidate.id)
}

fn contains_any(text: &str, words: &[&str]) -> bool {
    words.iter().any(|word| text.contains(word))
}

pub fn find_font(font_name: &str, bold: bool, italic: bool, embedded_files: &[PathBuf]) -> Option<FoundFont> {
    let mut fonts = fonts(embedded_files);
    let wanted = (font_name.to_string(), bold, italic);
    if let Some(known) = fonts.found.get(&wanted) {
        return known.clone();
    }
    let found = search(&fonts.database, font_name, bold, italic);
    fonts.found.insert(wanted, found.clone());
    found
}

fn search(database: &fontdb::Database, font_name: &str, bold: bool, italic: bool) -> Option<FoundFont> {
    let lower_name = font_name.to_lowercase();
    let bold = bold || contains_any(&lower_name, &["bold", "heavy", "black", "thick", "dark"]);
    let id = family_list(font_name).iter().enumerate().find_map(|(at, family)| best_in_family(database, family, bold, italic, false).or_else(|| if at == 0 { best_in_family(database, family, bold, italic, true) } else { None }))?;
    let face = database.face(id)?;
    let file = match &face.source {
        fontdb::Source::File(path) => path.clone(),
        _ => return None,
    };
    let style = style_names(database, id).into_iter().next().unwrap_or_default();
    let lower_style = style.to_lowercase();
    let has_bold = if contains_any(&lower_style, &["thin", "light", "regular", "roman", "book"]) {
        false
    } else if contains_any(&lower_style, &["medium", "semibold", "demibold"]) {
        bold
    } else {
        contains_any(&lower_style, &["bold", "heavy", "black", "thick", "dark"])
    };
    let has_italic = contains_any(&lower_style, &["italic", "oblique", "slant"]);
    let mut result = FindResult::Substitute;
    if face.families.iter().map(|(family, _)| family.clone()).chain(legacy_families(database, id)).any(|family| family.to_lowercase().starts_with(&lower_name)) {
        result = match (bold && !has_bold, italic && !has_italic) {
            (true, true) => FindResult::MissingBoldItal,
            (true, false) => FindResult::MissingBold,
            (false, true) => FindResult::MissingItal,
            (false, false) if bold != has_bold || italic != has_italic => FindResult::Substitute,
            (false, false) => FindResult::Ok,
        };
    }
    let family = face.families.first().map(|(name, _)| name.as_str()).unwrap_or_default();
    let name = if style.is_empty() { family.to_string() } else { format!("{family} {style}") };
    if result == FindResult::Substitute && name.to_lowercase() == lower_name {
        result = FindResult::Ok;
    }
    Some(FoundFont { file, face_index: face.index, name, result })
}

pub fn find_font_report(font_name: &str, bold: bool, italic: bool) -> Option<String> {
    match find_font(font_name, bold, italic, &[]) {
        None => Some(format!("Error loading font '{font_name}'.")),
        Some(found) if found.result == FindResult::Substitute => {
            Some(format!("Font '{font_name}' not found; substituting '{}'.", found.name))
        }
        Some(_) => None,
    }
}

pub fn list_fonts(embedded_files: &[PathBuf]) -> Vec<String> {
    let fonts = fonts(embedded_files);
    let mut families = std::collections::BTreeSet::new();
    for face in fonts.database.faces() {
        let family = face
            .families
            .iter()
            .find(|(_, language)| *language == fontdb::Language::English_UnitedStates)
            .or_else(|| face.families.first())
            .map(|(name, _)| name.clone());
        if let Some(family) = family.filter(|name| !name.is_empty() && !name.starts_with('.')) {
            families.insert(family);
        }
    }
    families.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_font_file_loaded_later_replaces_the_remembered_search() {
        let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../app/assets/fonts/IBMPlexMono-Regular.ttf");
        find_font("IBM Plex Mono", false, false, &[]);
        let found = find_font("IBM Plex Mono", false, false, &[file]).expect("the loaded file is a font");
        assert_eq!(found.result, FindResult::Ok);
    }

    #[test]
    fn a_remembered_font_match_equals_a_fresh_match() {
        let mut names: Vec<String> = list_fonts(&[]).into_iter().take(60).collect();
        names.extend(["KiCad Font", "Arial", "Arial Bold", "Helvetica Neue", "Noto Sans", "sans-serif", "monospace", "No Such Font 7"].map(String::from));
        for name in &names {
            for (bold, italic) in [(false, false), (true, false), (false, true), (true, true)] {
                let first = format!("{:?}", find_font(name, bold, italic, &[]));
                let again = format!("{:?}", find_font(name, bold, italic, &[]));
                let fresh = format!("{:?}", search(&fonts(&[]).database, name, bold, italic));
                assert_eq!(first, fresh, "{name} bold {bold} italic {italic}");
                assert_eq!(again, fresh, "{name} bold {bold} italic {italic}");
            }
        }
    }
}
