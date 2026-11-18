// Port of KiCad 10.0.8 cvpcb/auto_associate.cpp (GetQuotedText, sortListbyCmpValue, buildEquivalenceList) and GetLine of
// common/string_utils.cpp.

use std::path::{Path, PathBuf};

use crate::project::env_vars::Environment;
use crate::sch::std_sort;

/// `FOOTPRINT_EQUIVALENCE`: a component value and the footprint that goes with it.
#[derive(Debug, Clone, PartialEq)]
pub struct FootprintEquivalence {
    pub component_value: String,
    pub footprint_fpid: String,
}

/// The text between the next pair of single quotes of `text`, which then holds what follows the closing quote.
fn quoted_text(text: &mut String) -> String {
    let Some(open) = text.find('\'') else { return String::new() };
    let rest = text[open + 1..].to_string();
    let Some(close) = rest.find('\'') else { return String::new() };
    *text = rest[close + 1..].to_string();
    rest[..close].to_string()
}

/// `buildEquivalenceList` over the file names of the project: the equivalences in file order, and the error messages.
/// A name that is not absolute and not a file of the working directory is looked up in `search`, the folders of KiCad's
/// search stack.
pub fn build_equivalence_list(files: &[String], environment: &Environment, search: &[PathBuf]) -> (Vec<FootprintEquivalence>, Vec<String>) {
    let mut list = Vec::new();
    let mut errors = Vec::new();
    for file in files {
        let name = PathBuf::from(environment.expand(file, true));
        let path = if name.is_absolute() || name.is_file() { Some(name.clone()) } else { search.iter().map(|dir| dir.join(&name)).find(|path| path.is_file()) };
        let full_name = name.file_name().map_or(String::new(), |name| name.to_string_lossy().into_owned());
        let Some(path) = path else {
            errors.push(format!("Equivalence file '{full_name}' could not be found."));
            continue;
        };
        match read_file(&path) {
            Some(equivalences) => list.extend(equivalences),
            None => errors.push(format!("Error opening equivalence file '{}'.", path.display())),
        }
    }
    (list, errors)
}

fn read_file(path: &Path) -> Option<Vec<FootprintEquivalence>> {
    let bytes = std::fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let mut list = Vec::new();
    for line in text.split_inclusive('\n') {
        if line.starts_with(['#', '\n', '\r']) {
            continue;
        }
        let mut line = line.split(['\n', '\r']).next().unwrap_or_default().to_string();
        let value = quoted_text(&mut line);
        if value.is_empty() {
            continue;
        }
        let footprint = quoted_text(&mut line);
        if footprint.is_empty() {
            continue;
        }
        list.push(FootprintEquivalence { component_value: value.replace(' ', "_"), footprint_fpid: footprint });
    }
    Some(list)
}

/// `std::sort( equivList, sortListbyCmpValue )`: the values in descending order.
pub fn sort_by_component_value(list: &mut [FootprintEquivalence]) {
    std_sort::sort_by(list, |reference, test| reference.component_value.cmp(&test.component_value).is_gt());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_gives_a_value_and_a_footprint() {
        let mut line = "'FT232 BL'\t'QFP:LQFP-32_7x7mm_Pitch0.8mm'".to_string();
        assert_eq!(quoted_text(&mut line), "FT232 BL");
        assert_eq!(quoted_text(&mut line), "QFP:LQFP-32_7x7mm_Pitch0.8mm");
        assert_eq!(quoted_text(&mut line), "");
    }

    #[test]
    fn values_sort_in_descending_order() {
        let item = |value: &str| FootprintEquivalence { component_value: value.to_string(), footprint_fpid: String::new() };
        let mut list = vec![item("1k"), item("4k7"), item("10k")];
        sort_by_component_value(&mut list);
        let values: Vec<&str> = list.iter().map(|e| e.component_value.as_str()).collect();
        assert_eq!(values, ["4k7", "1k", "10k"]);
    }
}
