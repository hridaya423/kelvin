// Port of KiCad 10.0.8 common/font/fontconfig.cpp (FONTCONFIG::FindFont). The fontconfig match itself is approximated on top of fontdb: family, then style string, slant and weight. The fallback families follow the fontconfig configuration that KiCad ships: the metric aliases of 30-metric-aliases.conf, the generic family of 40-nonlatin.conf, 45-generic.conf and 45-latin.conf, the preference lists of 60-latin.conf, and sans-serif last.
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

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
    pub result: FindResult,
}

const SANS_SERIF: [&str; 12] = [
    "Noto Sans",
    "DejaVu Sans",
    "Verdana",
    "Arial",
    "Albany AMT",
    "Luxi Sans",
    "Nimbus Sans L",
    "Nimbus Sans",
    "Helvetica",
    "Lucida Sans Unicode",
    "BPG Glaho International",
    "Tahoma",
];

const SERIF: [&str; 8] = ["Noto Serif", "DejaVu Serif", "Times New Roman", "Thorndale AMT", "Luxi Serif", "Nimbus Roman No9 L", "Nimbus Roman", "Times"];

const MONOSPACE: [&str; 11] = [
    "Noto Sans Mono",
    "DejaVu Sans Mono",
    "Inconsolata",
    "Andale Mono",
    "Courier New",
    "Cumberland AMT",
    "Luxi Mono",
    "Nimbus Mono L",
    "Nimbus Mono",
    "Nimbus Mono PS",
    "Courier",
];

const METRIC_ALIASES: [(&str, &str); 63] = [
    ("Helvetica LT Std", "Helvetica"),
    ("Nimbus Sans L", "Helvetica"),
    ("Nimbus Sans", "Helvetica"),
    ("TeX Gyre Heros", "Helvetica"),
    ("Nimbus Sans Narrow", "Helvetica Narrow"),
    ("TeX Gyre Heros Cn", "Helvetica Narrow"),
    ("Nimbus Roman No9 L", "Times"),
    ("Nimbus Roman", "Times"),
    ("TeX Gyre Termes", "Times"),
    ("Nimbus Mono L", "Courier"),
    ("Nimbus Mono", "Courier"),
    ("Nimbus Mono PS", "Courier"),
    ("TeX Gyre Cursor", "Courier"),
    ("Avant Garde", "ITC Avant Garde Gothic"),
    ("URW Gothic L", "ITC Avant Garde Gothic"),
    ("URW Gothic", "ITC Avant Garde Gothic"),
    ("TeX Gyre Adventor", "ITC Avant Garde Gothic"),
    ("Bookman", "ITC Bookman"),
    ("URW Bookman L", "ITC Bookman"),
    ("Bookman URW", "ITC Bookman"),
    ("URW Bookman", "ITC Bookman"),
    ("TeX Gyre Bonum", "ITC Bookman"),
    ("Bookman Old Style", "ITC Bookman"),
    ("Zapf Chancery", "ITC Zapf Chancery"),
    ("URW Chancery L", "ITC Zapf Chancery"),
    ("Chancery URW", "ITC Zapf Chancery"),
    ("Z003", "ITC Zapf Chancery"),
    ("TeX Gyre Chorus", "ITC Zapf Chancery"),
    ("URW Palladio L", "Palatino"),
    ("Palladio URW", "Palatino"),
    ("P052", "Palatino"),
    ("TeX Gyre Pagella", "Palatino"),
    ("Palatino Linotype", "Palatino"),
    ("Century Schoolbook L", "New Century Schoolbook"),
    ("Century SchoolBook URW", "New Century Schoolbook"),
    ("C059", "New Century Schoolbook"),
    ("TeX Gyre Schola", "New Century Schoolbook"),
    ("Century Schoolbook", "New Century Schoolbook"),
    ("Arimo", "Arial"),
    ("Liberation Sans", "Arial"),
    ("Liberation Sans Narrow", "Arial Narrow"),
    ("Albany", "Arial"),
    ("Albany AMT", "Arial"),
    ("Tinos", "Times New Roman"),
    ("Liberation Serif", "Times New Roman"),
    ("Thorndale", "Times New Roman"),
    ("Thorndale AMT", "Times New Roman"),
    ("Cousine", "Courier New"),
    ("Liberation Mono", "Courier New"),
    ("Cumberland", "Courier New"),
    ("Cumberland AMT", "Courier New"),
    ("Gelasio", "Georgia"),
    ("Caladea", "Cambria"),
    ("Carlito", "Calibri"),
    ("SymbolNeu", "Symbol"),
    ("Helvetica", "Arial"),
    ("Helvetica Narrow", "Arial Narrow"),
    ("Times", "Times New Roman"),
    ("Courier", "Courier New"),
    ("Arial", "Helvetica"),
    ("Arial Narrow", "Helvetica Narrow"),
    ("Times New Roman", "Times"),
    ("Courier New", "Courier"),
];

const GENERIC_FAMILIES: [(&str, &str); 102] = [
    ("Nazli", "serif"),
    ("Lotoos", "serif"),
    ("Mitra", "serif"),
    ("Ferdosi", "serif"),
    ("Badr", "serif"),
    ("Zar", "serif"),
    ("Titr", "serif"),
    ("Jadid", "serif"),
    ("Kochi Mincho", "serif"),
    ("AR PL SungtiL GB", "serif"),
    ("AR PL Mingti2L Big5", "serif"),
    ("ＭＳ 明朝", "serif"),
    ("NanumMyeongjo", "serif"),
    ("UnBatang", "serif"),
    ("Baekmuk Batang", "serif"),
    ("MgOpen Canonica", "serif"),
    ("Sazanami Mincho", "serif"),
    ("AR PL ZenKai Uni", "serif"),
    ("ZYSong18030", "serif"),
    ("FreeSerif", "serif"),
    ("SimSun", "serif"),
    ("Arshia", "sans-serif"),
    ("Elham", "sans-serif"),
    ("Farnaz", "sans-serif"),
    ("Nasim", "sans-serif"),
    ("Sina", "sans-serif"),
    ("Roya", "sans-serif"),
    ("Koodak", "sans-serif"),
    ("Terafik", "sans-serif"),
    ("Kochi Gothic", "sans-serif"),
    ("AR PL KaitiM GB", "sans-serif"),
    ("AR PL KaitiM Big5", "sans-serif"),
    ("ＭＳ ゴシック", "sans-serif"),
    ("NanumGothic", "sans-serif"),
    ("UnDotum", "sans-serif"),
    ("Baekmuk Dotum", "sans-serif"),
    ("MgOpen Modata", "sans-serif"),
    ("Sazanami Gothic", "sans-serif"),
    ("AR PL ShanHeiSun Uni", "sans-serif"),
    ("ZYSong18030", "sans-serif"),
    ("FreeSans", "sans-serif"),
    ("NSimSun", "monospace"),
    ("ZYSong18030", "monospace"),
    ("NanumGothicCoding", "monospace"),
    ("FreeMono", "monospace"),
    ("Bitstream Vera Serif", "serif"),
    ("Cambria", "serif"),
    ("Constantia", "serif"),
    ("DejaVu Serif", "serif"),
    ("Elephant", "serif"),
    ("Garamond", "serif"),
    ("Georgia", "serif"),
    ("Liberation Serif", "serif"),
    ("Luxi Serif", "serif"),
    ("MS Serif", "serif"),
    ("Nimbus Roman No9 L", "serif"),
    ("Nimbus Roman", "serif"),
    ("Palatino Linotype", "serif"),
    ("Thorndale AMT", "serif"),
    ("Thorndale", "serif"),
    ("Times New Roman", "serif"),
    ("Times", "serif"),
    ("Albany AMT", "sans-serif"),
    ("Albany", "sans-serif"),
    ("Arial Unicode MS", "sans-serif"),
    ("Arial", "sans-serif"),
    ("Bitstream Vera Sans", "sans-serif"),
    ("Britannic", "sans-serif"),
    ("Calibri", "sans-serif"),
    ("Candara", "sans-serif"),
    ("Century Gothic", "sans-serif"),
    ("Corbel", "sans-serif"),
    ("DejaVu Sans", "sans-serif"),
    ("Helvetica LT Std", "sans-serif"),
    ("Helvetica", "sans-serif"),
    ("Haettenschweiler", "sans-serif"),
    ("Liberation Sans", "sans-serif"),
    ("MS Sans Serif", "sans-serif"),
    ("Nimbus Sans L", "sans-serif"),
    ("Nimbus Sans", "sans-serif"),
    ("Luxi Sans", "sans-serif"),
    ("Tahoma", "sans-serif"),
    ("Trebuchet MS", "sans-serif"),
    ("Twentieth Century", "sans-serif"),
    ("Verdana", "sans-serif"),
    ("Andale Mono", "monospace"),
    ("Bitstream Vera Sans Mono", "monospace"),
    ("Consolas", "monospace"),
    ("Courier New", "monospace"),
    ("Courier Std", "monospace"),
    ("Courier", "monospace"),
    ("Cumberland AMT", "monospace"),
    ("Cumberland", "monospace"),
    ("DejaVu Sans Mono", "monospace"),
    ("Fixedsys", "monospace"),
    ("Inconsolata", "monospace"),
    ("Liberation Mono", "monospace"),
    ("Luxi Mono", "monospace"),
    ("Nimbus Mono L", "monospace"),
    ("Nimbus Mono", "monospace"),
    ("Nimbus Mono PS", "monospace"),
    ("Terminal", "monospace"),
];

fn database(embedded_files: &[PathBuf]) -> std::sync::MutexGuard<'static, (fontdb::Database, Vec<PathBuf>)> {
    static DATABASE: OnceLock<Mutex<(fontdb::Database, Vec<PathBuf>)>> = OnceLock::new();
    let mut guard = DATABASE
        .get_or_init(|| {
            let mut database = fontdb::Database::new();
            database.load_system_fonts();
            Mutex::new((database, Vec::new()))
        })
        .lock()
        .expect("font database lock");
    for file in embedded_files {
        if !guard.1.contains(file) {
            guard.0.load_font_file(file).ok();
            guard.1.push(file.clone());
        }
    }
    guard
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
            face.names()
                .into_iter()
                .filter(|name| (name.name_id == 2 || name.name_id == 17) && name.is_unicode())
                .filter_map(|name| name.to_string())
                .collect()
        })
        .unwrap_or_default()
}

struct Candidate {
    id: fontdb::ID,
    score: (u32, i32, i32),
}

fn best_in_family(database: &fontdb::Database, family: &str, bold: bool, italic: bool) -> Option<fontdb::ID> {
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
        if !face.families.iter().any(|(name, _)| normalised(name) == wanted) {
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

fn fallback_families(font_name: &str) -> Vec<&'static str> {
    let mut names = vec![normalised(font_name)];
    let mut families = Vec::new();
    for (family, alias) in METRIC_ALIASES {
        if names.contains(&normalised(family)) && !names.contains(&normalised(alias)) {
            names.push(normalised(alias));
            families.push(alias);
        }
    }
    let generic = match normalised(font_name).as_str() {
        "sans-serif" | "sansserif" | "sans" => Some("sans-serif"),
        "serif" => Some("serif"),
        "monospace" | "mono" => Some("monospace"),
        _ => GENERIC_FAMILIES.iter().find(|(family, _)| names.contains(&normalised(family))).map(|(_, generic)| *generic),
    };
    match generic {
        Some("serif") => families.extend(SERIF),
        Some("monospace") => families.extend(MONOSPACE),
        _ => {}
    }
    families.extend(SANS_SERIF);
    families
}

fn contains_any(text: &str, words: &[&str]) -> bool {
    words.iter().any(|word| text.contains(word))
}

pub fn find_font(font_name: &str, bold: bool, italic: bool, embedded_files: &[PathBuf]) -> Option<FoundFont> {
    let lower_name = font_name.to_lowercase();
    let bold = bold || contains_any(&lower_name, &["bold", "heavy", "black", "thick", "dark"]);
    let database = database(embedded_files);
    let database = &database.0;
    let id = best_in_family(database, font_name, bold, italic)
        .or_else(|| fallback_families(font_name).into_iter().find_map(|family| best_in_family(database, family, bold, italic)))?;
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
    if face.families.iter().any(|(family, _)| family.to_lowercase().starts_with(&lower_name)) {
        result = match (bold && !has_bold, italic && !has_italic) {
            (true, true) => FindResult::MissingBoldItal,
            (true, false) => FindResult::MissingBold,
            (false, true) => FindResult::MissingItal,
            (false, false) if bold != has_bold || italic != has_italic => FindResult::Substitute,
            (false, false) => FindResult::Ok,
        };
    }
    if result == FindResult::Substitute {
        let family = face.families.first().map(|(name, _)| name.as_str()).unwrap_or_default();
        let full_name = if style.is_empty() { family.to_string() } else { format!("{family} {}", style.replace(' ', " ")) };
        if full_name.to_lowercase() == lower_name {
            result = FindResult::Ok;
        }
    }
    Some(FoundFont { file, face_index: face.index, result })
}
