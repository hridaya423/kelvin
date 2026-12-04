use std::fs;
use std::ops::Range;
use std::path::Path;

use kelvin_engine::sexpr::{self, List};

use super::board::{property, text_of};

pub fn edit_file(path: &Path, edit: impl FnOnce(&str) -> Result<String, String>) -> Result<(), String> {
    let text = fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let edited = edit(&text)?;
    fs::write(path, edited).map_err(|e| format!("write {}: {e}", path.display()))
}

pub fn splice(text: &str, mut edits: Vec<(Range<usize>, String)>) -> String {
    edits.sort_by_key(|(span, _)| std::cmp::Reverse(span.start));
    let mut out = text.to_string();
    for (span, replacement) in edits {
        out.replace_range(span, &replacement);
    }
    out
}

pub fn without_items(text: &str, mut drop: impl FnMut(&List) -> bool) -> Result<(String, usize), String> {
    let root = sexpr::parse(text).map_err(|e| e.to_string())?;
    let spans: Vec<Range<usize>> = root.children().filter(|item| drop(item)).map(|item| line_span(text, item.span.clone())).collect();
    let count = spans.len();
    Ok((splice(text, spans.into_iter().map(|span| (span, String::new())).collect()), count))
}

fn line_span(text: &str, span: Range<usize>) -> Range<usize> {
    let start = text[..span.start].rfind('\n').map_or(0, |i| i + 1);
    let end = text[span.end..].find('\n').map_or(text.len(), |i| span.end + i + 1);
    start..end
}

pub fn net_of(item: &List) -> String {
    item.child("net").and_then(|net| net.args().iter().rev().find_map(|a| a.as_atom())).map(|a| a.text().into_owned()).unwrap_or_default()
}

pub fn footprint<'a>(root: &'a List<'a>, reference: &str) -> Result<&'a List<'a>, String> {
    root.children()
        .find(|item| item.name() == "footprint" && property(item, "Reference").is_some_and(|p| text_of(p, 1) == reference))
        .ok_or_else(|| format!("no footprint {reference}"))
}

pub fn move_footprint(text: &str, reference: &str, dx: f64, dy: f64) -> Result<String, String> {
    let root = sexpr::parse(text).map_err(|e| e.to_string())?;
    let part = footprint(&root, reference)?;
    let at = part.child("at").ok_or("a footprint has an at")?;
    let x = at.atom(0).and_then(|a| a.f64()).ok_or("at x")? + dx;
    let y = at.atom(1).and_then(|a| a.f64()).ok_or("at y")? + dy;
    let rot = at.atom(2).map(|a| format!(" {}", a.raw)).unwrap_or_default();
    Ok(splice(text, vec![(at.span.clone(), format!("(at {} {}{rot})", short(x), short(y)))]))
}

pub fn short(value: f64) -> String {
    let rounded = (value * 1e6).round() / 1e6;
    let text = format!("{rounded}");
    if text == "-0" { "0".into() } else { text }
}

pub fn replace_once(text: &str, find: &str, replacement: &str) -> Result<String, String> {
    match text.matches(find).count() {
        1 => Ok(text.replacen(find, replacement, 1)),
        n => Err(format!("{find:?} occurs {n} times, expected once")),
    }
}

pub fn pad_net(text: &str, reference: &str, pad: &str, net: &str) -> Result<String, String> {
    let root = sexpr::parse(text).map_err(|e| e.to_string())?;
    let part = footprint(&root, reference)?;
    let pad = part.children().find(|p| p.name() == "pad" && text_of(p, 0) == pad).ok_or_else(|| format!("no pad {reference}.{pad}"))?;
    let net_list = pad.child("net").ok_or_else(|| format!("pad {reference} has no net"))?;
    Ok(splice(text, vec![(net_list.span.clone(), format!("(net \"{net}\")"))]))
}

#[cfg(test)]
mod tests {
    use super::{move_footprint, without_items};

    const BOARD: &str = "(kicad_pcb\n\t(footprint \"R\"\n\t\t(at 1 2 90)\n\t\t(property \"Reference\" \"R1\")\n\t)\n\t(segment\n\t\t(net \"A\")\n\t)\n\t(segment\n\t\t(net \"B\")\n\t)\n)\n";

    #[test]
    fn items_are_removed_with_their_lines() {
        let (text, count) = without_items(BOARD, |item| item.name() == "segment" && super::net_of(item) == "A").unwrap();
        assert_eq!(count, 1);
        assert!(!text.contains("\"A\"") && text.contains("\"B\"") && !text.contains("\n\n"));
    }

    #[test]
    fn a_footprint_moves_and_keeps_its_rotation() {
        assert!(move_footprint(BOARD, "R1", 0.5, -2.0).unwrap().contains("(at 1.5 0 90)"));
    }
}
