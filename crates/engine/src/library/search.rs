// Port of KiCad 10.0.8 common/lib_tree_model.cpp (LIB_TREE_NODE_ITEM::UpdateScore, LIB_TREE_NODE::Compare),
// common/lib_tree_model_adapter.cpp (UpdateSearchString) and common/footprint_filter.cpp with the footprint filter of pcbnew/pcbnew.cpp.

use std::cmp::Ordering;

use serde::Serialize;

use crate::sch::lib_symbol::str_num_cmp_ignore_case;

use super::pattern::{CombinedMatcher, PatternMatch, SearchTerm};
use super::tables::LibraryRow;
use super::{LibraryError, LibraryKind, LibraryManager};

/// `MAX_TERMS` of `UpdateSearchString`: a longer search text is cut to this many words.
const MAX_TERMS: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchHit {
    pub lib_id: String,
    pub library: String,
    pub name: String,
    pub description: String,
    pub keywords: String,
    pub score: i32,
    pub exact: bool,
    /// Pins of a symbol, or the electrical pads of a footprint.
    pub pins: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchResult {
    pub total: usize,
    pub hits: Vec<SearchHit>,
    /// Libraries that did not load, with the reason; their items are not searched.
    pub problems: Vec<String>,
}

/// What a footprint search keeps: the footprints that fit a symbol's filters and pin count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FootprintFilter {
    pub patterns: Vec<String>,
    pub pin_count: usize,
}

impl FootprintFilter {
    /// The filters of a library symbol, as the footprint chooser of the schematic editor sends them to pcbnew
    /// (`FOOTPRINT_SELECT_WIDGET::UpdateList`).
    pub fn for_symbol(manager: &LibraryManager, lib_id: &str) -> Result<FootprintFilter, LibraryError> {
        let (nickname, name) = super::split_lib_id(lib_id)?;
        let library = manager.symbol_library(nickname)?;
        let info = library
            .infos
            .iter()
            .find(|info| info.name == name)
            .ok_or_else(|| LibraryError::NoSuchItem { library: nickname.to_string(), name: name.to_string() })?;
        Ok(FootprintFilter { patterns: info.footprint_filters.clone(), pin_count: info.pins })
    }

    /// With neither a pattern nor a pin count nothing passes (`zero_filters` of `filterFootprints`).
    fn accepts(&self, nickname: &str, name: &str, unique_pad_count: usize, matchers: &[PatternMatch]) -> bool {
        if matchers.is_empty() && self.pin_count == 0 {
            return false;
        }
        if self.pin_count > 0 && unique_pad_count != self.pin_count {
            return false;
        }
        if matchers.is_empty() {
            return true;
        }
        let name = name.to_lowercase();
        let qualified = format!("{}:{name}", nickname.to_lowercase());
        matchers.iter().zip(&self.patterns).any(|(matcher, pattern)| {
            let candidate = if pattern.contains(':') { &qualified } else { &name };
            matcher.find(candidate).is_some()
        })
    }

    fn matchers(&self) -> Vec<PatternMatch> {
        self.patterns.iter().map(|pattern| PatternMatch::wildcard_anchored(&pattern.to_lowercase())).collect()
    }
}

struct Scored {
    hit: SearchHit,
    library_order: usize,
}

/// `LIB_TREE_NODE::Compare` on item nodes with scores: an exact name match first, then the higher score, then the
/// name in natural order (the intrinsic rank), then the library's place in the table (KiCad ends on a pointer).
fn compare(a: &Scored, b: &Scored) -> Ordering {
    b.hit
        .exact
        .cmp(&a.hit.exact)
        .then(b.hit.score.cmp(&a.hit.score))
        .then_with(|| str_num_cmp_ignore_case(&a.hit.name, &b.hit.name))
        .then(a.library_order.cmp(&b.library_order))
}

/// The ranked items of every library that a chooser lists (not disabled, not hidden) for the words of `text`.
/// Every word must score; the score of an item is 1 plus the sum of the scores of its words.
pub fn search(
    manager: &LibraryManager,
    kind: LibraryKind,
    text: &str,
    limit: usize,
    filter: Option<&FootprintFilter>,
) -> SearchResult {
    manager.load_all(kind);
    let words: Vec<String> = text.split_whitespace().take(MAX_TERMS).map(str::to_lowercase).collect();
    let matchers: Vec<CombinedMatcher> = words.iter().map(|word| CombinedMatcher::new(word)).collect();
    let filter_matchers = filter.map(FootprintFilter::matchers).unwrap_or_default();
    let mut scored: Vec<Scored> = Vec::new();
    let mut problems = Vec::new();
    for (library_order, row) in manager.chooser_rows(kind).enumerate() {
        let mut keep = |hit: SearchHit, terms: &[SearchTerm], pad_count: usize| {
            if let Some(filter) = filter
                && !filter.accepts(&row.nickname, &hit.name, pad_count, &filter_matchers)
            {
                return;
            }
            if let Some((score, exact)) = score_item(&matchers, terms) {
                scored.push(Scored { hit: SearchHit { score, exact, ..hit }, library_order });
            }
        };
        match kind {
            LibraryKind::Symbol => match manager.symbol_library(&row.nickname) {
                Ok(library) => {
                    for (info, terms) in library.infos.iter().zip(&library.terms) {
                        let hit = hit(row, &info.name, &info.description, &info.keywords, info.pins);
                        keep(hit, terms, info.pins);
                    }
                }
                Err(error) => problems.push(format!("{}: {error}", row.nickname)),
            },
            LibraryKind::Footprint => match manager.footprint_library(&row.nickname) {
                Ok(library) => {
                    for (info, terms) in library.infos.iter().zip(&library.terms) {
                        let hit = hit(row, &info.name, &info.description, &info.keywords, info.unique_pad_count);
                        keep(hit, terms, info.unique_pad_count);
                    }
                }
                Err(error) => problems.push(format!("{}: {error}", row.nickname)),
            },
        }
    }
    scored.sort_by(compare);
    let total = scored.len();
    SearchResult { total, hits: scored.into_iter().take(limit).map(|item| item.hit).collect(), problems }
}

fn hit(row: &LibraryRow, name: &str, description: &str, keywords: &str, pins: usize) -> SearchHit {
    SearchHit {
        lib_id: format!("{}:{name}", row.nickname),
        library: row.nickname.clone(),
        name: name.to_string(),
        description: description.to_string(),
        keywords: keywords.to_string(),
        score: 0,
        exact: false,
        pins,
    }
}

/// `LIB_TREE_NODE_ITEM::UpdateScore`: the item starts at 1; a word with no score drops it.
fn score_item(matchers: &[CombinedMatcher], terms: &[SearchTerm]) -> Option<(i32, bool)> {
    let (mut total, mut exact) = (1, false);
    for matcher in matchers {
        let (score, word_exact) = matcher.score_terms(terms);
        if score == 0 {
            return None;
        }
        total += score;
        exact |= word_exact;
    }
    Some((total, exact))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `LibTreeModelAdapter.SingleLetterSearchMatchesDeviceNameOverKeywordCollision` of `qa/tests/common/test_lib_tree_model_adapter.cpp`:
    /// a letter lands on the Device symbol of that name, not on a busier symbol whose keywords hold the same letter.
    /// The decoys are the real keywords and descriptions that KiCad's test names.
    #[test]
    fn single_letter_search_matches_device_name_over_keyword_collision() {
        let items = [
            ("Device", "R", "R res resistor", "Resistor"),
            ("Device", "L", "inductor choke coil reactor magnetic", "Inductor"),
            ("Device", "C", "cap capacitor", "Unpolarized capacitor"),
            ("Device", "D", "diode", "Diode"),
            ("Potentiometer_Digital", "AD5293", "R POT", "Digital potentiometer 1024 pos (SPI), TSSOP-14"),
            (
                "Interface_USB",
                "AP33771",
                "USB Type C PD Sink Converter Controller CMOS Clock capacitor charger coupled",
                "USB Type-C PD Sink Controller, QFN-24",
            ),
            ("74xGxx", "74AUC1G74", "Single D Flip-Flop D CMOS", "Single D Flip-Flop, Low-Voltage CMOS"),
        ];
        for letter in ["r", "l", "c", "d"] {
            let matchers = [CombinedMatcher::new(letter)];
            let mut scored: Vec<Scored> = Vec::new();
            for (order, (library, name, keywords, description)) in items.iter().enumerate() {
                let mut terms = vec![
                    SearchTerm::new(library, 4, false),
                    SearchTerm::new(name, 8, true),
                    SearchTerm::new(&format!("{library}:{name}"), 16, true),
                ];
                terms.extend(keywords.split_whitespace().map(|word| SearchTerm::new(word, 4, false)));
                terms.push(SearchTerm::new(keywords, 1, false));
                terms.push(SearchTerm::new(description, 1, false));
                if let Some((score, exact)) = score_item(&matchers, &terms) {
                    let hit = SearchHit {
                        lib_id: format!("{library}:{name}"),
                        library: library.to_string(),
                        name: name.to_string(),
                        description: String::new(),
                        keywords: String::new(),
                        score,
                        exact,
                        pins: 0,
                    };
                    scored.push(Scored { hit, library_order: order });
                }
            }
            scored.sort_by(compare);
            let top = &scored[0].hit;
            assert_eq!(top.lib_id, format!("Device:{}", letter.to_uppercase()), "search letter {letter:?}");
            assert!(top.exact);
        }
    }

    #[test]
    fn a_word_without_a_score_drops_the_item() {
        let terms = vec![SearchTerm::new("Device", 4, false), SearchTerm::new("R", 8, true)];
        assert!(score_item(&[CombinedMatcher::new("r"), CombinedMatcher::new("zzz")], &terms).is_none());
        assert_eq!(score_item(&[], &terms), Some((1, false)));
    }

    #[test]
    fn footprint_filters_use_the_name_and_the_pin_count() {
        let filter = FootprintFilter { patterns: vec!["R_*".to_string(), "Resistor_SMD:C_*".to_string()], pin_count: 2 };
        let matchers = filter.matchers();
        assert!(filter.accepts("Resistor_SMD", "R_0603_1608Metric", 2, &matchers));
        assert!(!filter.accepts("Resistor_SMD", "R_0603_1608Metric", 3, &matchers));
        assert!(filter.accepts("Resistor_SMD", "C_0603", 2, &matchers));
        assert!(!filter.accepts("Capacitor_SMD", "C_0603", 2, &matchers));
        assert!(!FootprintFilter { patterns: vec![], pin_count: 0 }.accepts("L", "n", 2, &[]));
        assert!(FootprintFilter { patterns: vec![], pin_count: 2 }.accepts("L", "n", 2, &[]));
    }
}
