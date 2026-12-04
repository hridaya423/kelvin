use std::sync::OnceLock;

use regex::Regex;

const TABLE: &str = include_str!("jlc_rotations.csv");

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Correction {
    pub rotation: f64,
    pub offset: (f64, f64),
}

struct Entry {
    matcher: Matcher,
    correction: Correction,
}

struct Matcher {
    include: Regex,
    exclude: Option<Regex>,
}

impl Matcher {
    fn new(pattern: &str) -> Option<Matcher> {
        let Some(start) = pattern.find("(?!") else { return Some(Matcher { include: Regex::new(pattern).ok()?, exclude: None }) };
        let end = start + pattern[start..].find(')')?;
        let prefix = &pattern[..start];
        let excluded = format!("{prefix}{}", &pattern[start + 3..end]);
        Some(Matcher { include: Regex::new(prefix).ok()?, exclude: Some(Regex::new(&excluded).ok()?) })
    }

    fn matches(&self, text: &str) -> bool {
        self.include.is_match(text) && !self.exclude.as_ref().is_some_and(|exclude| exclude.is_match(text))
    }
}

fn entries() -> &'static [Entry] {
    static ENTRIES: OnceLock<Vec<Entry>> = OnceLock::new();
    ENTRIES.get_or_init(|| {
        TABLE
            .lines()
            .filter(|line| !line.starts_with('#'))
            .skip(1)
            .map(|line| {
                let (pattern, numbers) = line.trim().strip_prefix('"').and_then(|rest| rest.split_once('"')).expect("each row of the table starts with a quoted pattern");
                let mut numbers = numbers.split(',').skip(1).map(|cell| cell.trim().parse::<f64>().unwrap_or(0.0));
                let mut next = || numbers.next().unwrap_or(0.0);
                let correction = Correction { rotation: next(), offset: (next(), next()) };
                Entry { matcher: Matcher::new(pattern).expect("each pattern of the table compiles"), correction }
            })
            .collect()
    })
}

pub fn lookup(footprint: &str, library: &str) -> Option<Correction> {
    let find = |text: &str| entries().iter().find(|entry| entry.matcher.matches(text)).map(|entry| entry.correction);
    find(footprint).or_else(|| (!library.is_empty()).then(|| find(library)).flatten())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_community_table_corrects_common_packages() {
        let rotation = |name: &str| lookup(name, "").map(|c| c.rotation);
        assert_eq!(rotation("SOT-23"), Some(180.0));
        assert_eq!(rotation("SOIC-8_3.9x4.9mm_P1.27mm"), Some(270.0));
        assert_eq!(rotation("QFN-32-1EP_5x5mm_P0.5mm"), Some(90.0));
        assert_eq!(rotation("CP_Elec_6.3x7.7"), Some(180.0));
        assert_eq!(rotation("SOP-18_7.5x11.6mm"), Some(0.0));
        assert_eq!(rotation("SOP-8_3.9x4.9mm"), Some(270.0));
        assert_eq!(rotation("R_0402_1005Metric"), None);
    }
}
