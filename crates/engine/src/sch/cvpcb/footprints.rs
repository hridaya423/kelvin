// Port of KiCad 10.0.8 common/footprint_info.cpp, pcbnew/footprint_info_impl.cpp (FOOTPRINT_INFO_IMPL::load) and
// common/footprint_filter.cpp.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::pcb::layer::Lset;
use crate::pcb::pad::PadAttrib;
use crate::sch::lib_symbol::str_num_cmp;
use crate::sch::std_sort;

use super::LibId;
use super::pattern_match::{CombinedMatcher, SearchTerm, WildcardAnchored};

struct Details {
    pad_count: u32,
    unique_pad_count: u32,
    keywords: String,
    description: String,
}

/// `FOOTPRINT_INFO`: the nickname and the name come from the library listing; the pad counts, the keywords, and the
/// description load on first use, as `ensure_loaded` does.
pub struct FootprintInfo {
    pub nickname: String,
    pub name: String,
    file: PathBuf,
    details: OnceLock<Details>,
}

impl FootprintInfo {
    fn new(nickname: &str, name: &str, file: PathBuf) -> FootprintInfo {
        FootprintInfo { nickname: nickname.to_string(), name: name.to_string(), file, details: OnceLock::new() }
    }

    fn details(&self) -> &Details {
        self.details.get_or_init(|| load_details(&self.file))
    }

    pub fn lib_id(&self) -> String {
        format!("{}:{}", self.nickname, self.name)
    }

    pub fn pad_count(&self) -> u32 {
        self.details().pad_count
    }

    pub fn unique_pad_count(&self) -> u32 {
        self.details().unique_pad_count
    }

    pub fn keywords(&self) -> &str {
        &self.details().keywords
    }

    pub fn description(&self) -> &str {
        &self.details().description
    }

    pub fn in_library(&self, library: &str) -> bool {
        library == self.nickname
    }

    /// `FOOTPRINT_INFO::GetSearchTerms`.
    fn search_terms(&self) -> Vec<SearchTerm> {
        let mut terms = vec![SearchTerm::new(&self.nickname, 4, false), SearchTerm::new(&self.name, 8, true), SearchTerm::new(&self.lib_id(), 16, true)];
        terms.extend(self.keywords().split([' ', '\t', '\r', '\n']).filter(|word| !word.is_empty()).map(|word| SearchTerm::new(word, 4, false)));
        terms.push(SearchTerm::new(self.keywords(), 1, false));
        terms.push(SearchTerm::new(self.description(), 1, false));
        terms
    }
}

/// `FOOTPRINT_INFO_IMPL::load`: a footprint that does not read counts no pads.
fn load_details(file: &Path) -> Details {
    let footprint = std::fs::read_to_string(file).ok().and_then(|text| crate::pcb::parse_footprint(&text).ok());
    let Some(footprint) = footprint else { return Details { pad_count: 0, unique_pad_count: 0, keywords: String::new(), description: String::new() } };
    let pad_count = footprint.pads.iter().filter(|pad| pad.attribute != PadAttrib::Npth).count() as u32;
    let unique: BTreeSet<&str> = footprint
        .pads
        .iter()
        .filter(|pad| pad.padstack.layer_set.and(Lset::all_cu()).any() && !pad.number.is_empty() && pad.attribute != PadAttrib::Npth)
        .map(|pad| pad.number.as_str())
        .collect();
    Details { pad_count, unique_pad_count: unique.len() as u32, keywords: footprint.keywords, description: footprint.lib_description }
}

/// The footprints of one library, from the files of its folder (`FP_CACHE::Load` names a footprint by its file). The
/// `library` stream owns the library adapter; this is the one function that its API replaces, with `load_details`.
fn list_library(nickname: &str, library_type: &str, dir: &Path) -> Result<Vec<FootprintInfo>, String> {
    if library_type != "KiCad" {
        return Err(format!("library {nickname:?} is of type {library_type}; only KiCad .pretty libraries are ported"));
    }
    let entries = std::fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let mut infos = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|extension| extension == "kicad_mod")
            && let Some(name) = path.file_stem().and_then(|stem| stem.to_str())
        {
            infos.push(FootprintInfo::new(nickname, name, path.clone()));
        }
    }
    Ok(infos)
}

/// `FOOTPRINT_LIST`: every footprint of the enabled libraries, sorted by nickname and name.
pub struct FootprintList {
    items: Vec<FootprintInfo>,
    pub errors: Vec<String>,
}

impl FootprintList {
    /// `ReadFootprintFiles` over the nickname, type, and folder of each library.
    pub fn read(libraries: &[(String, String, PathBuf)]) -> FootprintList {
        let mut items = Vec::new();
        let mut errors = Vec::new();
        for (nickname, library_type, dir) in libraries {
            match list_library(nickname, library_type, dir) {
                Ok(infos) => items.extend(infos),
                Err(error) => errors.push(error),
            }
        }
        std_sort::sort_by(&mut items, |a, b| match str_num_cmp(&a.nickname, &b.nickname) {
            std::cmp::Ordering::Equal => str_num_cmp(&a.name, &b.name).is_lt(),
            order => order.is_lt(),
        });
        FootprintList { items, errors }
    }

    pub fn items(&self) -> &[FootprintInfo] {
        &self.items
    }

    /// `GetFootprintInfo( aLibNickname, aFootprintName )`.
    pub fn footprint_info_in(&self, nickname: &str, name: &str) -> Option<&FootprintInfo> {
        if name.is_empty() {
            return None;
        }
        self.items.iter().find(|info| info.nickname == nickname && info.name == name)
    }

    /// `GetFootprintInfo( aFootprintName )`: a name that is not a valid `LIB_ID` finds nothing.
    pub fn footprint_info(&self, id: &str) -> Option<&FootprintInfo> {
        let id = LibId::parse(id, false).ok()?;
        self.footprint_info_in(&id.library, &id.item)
    }
}

/// `FOOTPRINT_FILTER`: each filter that is set narrows the list; the list keeps its order.
#[derive(Default)]
pub struct FootprintFilter {
    footprint_filters: Option<Vec<WildcardAnchored>>,
    pin_count: Option<i32>,
    library: Option<String>,
    text: Option<Vec<CombinedMatcher>>,
}

impl FootprintFilter {
    pub fn new() -> FootprintFilter {
        FootprintFilter::default()
    }

    pub fn filter_by_footprint_filters(&mut self, filters: &[String]) {
        self.footprint_filters = Some(filters.iter().map(|filter| WildcardAnchored::new(&filter.to_lowercase())).collect());
    }

    pub fn filter_by_pin_count(&mut self, pin_count: i32) {
        self.pin_count = Some(pin_count);
    }

    pub fn filter_by_library(&mut self, library: &str) {
        self.library = Some(library.to_string());
    }

    pub fn filter_by_text_pattern(&mut self, pattern: &str) {
        let terms = pattern.to_lowercase();
        self.text = Some(terms.split([' ', '\t', '\r', '\n']).filter(|term| !term.is_empty()).map(CombinedMatcher::new).collect());
    }

    /// `FOOTPRINT_FILTER_IT::FootprintFilterMatch`: the match is case-insensitive, and a filter with a colon sees the
    /// library nickname too.
    fn footprint_filter_match(&self, info: &FootprintInfo) -> bool {
        let Some(filters) = self.footprint_filters.as_ref().filter(|filters| !filters.is_empty()) else { return true };
        filters.iter().any(|filter| {
            let mut name = String::new();
            if filter.pattern().contains(':') {
                name = info.nickname.to_lowercase() + ":";
            }
            name += &info.name.to_lowercase();
            filter.find(&name)
        })
    }

    /// The footprints that pass every filter that is set.
    pub fn apply<'a>(&self, list: &'a FootprintList) -> Vec<&'a FootprintInfo> {
        list.items()
            .iter()
            .filter(|candidate| {
                if let Some(pin_count) = self.pin_count
                    && !(pin_count >= 0 && pin_count as u32 == candidate.unique_pad_count())
                {
                    return false;
                }
                if let Some(library) = &self.library
                    && !library.is_empty()
                    && !candidate.in_library(library)
                {
                    return false;
                }
                if self.footprint_filters.is_some() && !self.footprint_filter_match(candidate) {
                    return false;
                }
                if let Some(matchers) = &self.text {
                    let terms = candidate.search_terms();
                    if matchers.iter().any(|matcher| matcher.score_terms(&terms) == 0) {
                        return false;
                    }
                }
                true
            })
            .collect()
    }
}
