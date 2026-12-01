use kelvin_engine::kiid::Kiid;

use super::super::tools;
use super::super::State;

pub type Named = Vec<(String, String)>;

fn item_name(s: &State, id: Kiid) -> Option<String> {
    if let Some(reference) = s.names().reference(id) {
        return Some(reference);
    }
    if let Some((kind, label)) = tools::board::description(s, id) {
        return Some(if label.is_empty() { kind } else { format!("{kind} {label}") });
    }
    tools::sheet_item_label(s, id)
}

pub(super) fn named_selection(s: &State, selected: &[String]) -> Named {
    selected
        .iter()
        .map(|id| {
            let name = Kiid::parse(id).and_then(|kiid| item_name(s, kiid)).map_or_else(|| id.clone(), |name| name.replace([',', ';'], " "));
            (id.clone(), name)
        })
        .collect()
}

pub(super) fn shown(named: &Named) -> String {
    named.iter().map(|(_, name)| name.as_str()).collect::<Vec<_>>().join(", ")
}

pub(super) fn ids_of(named: &Named, text: &str) -> String {
    if text == shown(named) {
        return named.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>().join(", ");
    }
    let mut used = vec![false; named.len()];
    text.split(',')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .map(|token| match (0..named.len()).find(|&k| !used[k] && named[k].1 == token) {
            Some(k) => {
                used[k] = true;
                named[k].0.clone()
            }
            None => token.to_owned(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}
