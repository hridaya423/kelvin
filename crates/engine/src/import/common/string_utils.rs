// Port of KiCad 10.0.8 common/string_utils.cpp (UnescapeHTML, RemoveHTMLTags, ReplaceIllegalFileNameChars).

use regex::Regex;

const ILLEGAL_FILE_NAME_CHARS: &str = "\\/:\"<>|*?";

/// `ReplaceIllegalFileNameChars( aName, aReplaceChar )` with a replacement character.
pub fn replace_illegal_file_name_chars(name: &str, replace: char) -> String {
    name.chars().map(|c| if ILLEGAL_FILE_NAME_CHARS.contains(c) { replace } else { c }).collect()
}

/// `UnescapeHTML`: numeric references and the five named entities.
pub fn unescape_html(text: &str) -> String {
    let regex = Regex::new("&(#(\\d*)|#x([a-zA-Z0-9]{4})|amp|apos|gt|lt|quot);").expect("valid pattern");
    let mut result = String::new();
    let mut rest = text;
    while let Some(captures) = regex.captures(rest) {
        let whole = captures.get(0).expect("match");
        result.push_str(&rest[..whole.start()]);
        let code = captures.get(1).map_or("", |m| m.as_str());
        let dec = captures.get(2).map_or("", |m| m.as_str());
        let hex = captures.get(3).map_or("", |m| m.as_str());
        if !dec.is_empty() || !hex.is_empty() {
            let value = if !dec.is_empty() { dec.parse::<u32>().unwrap_or(0) } else { u32::from_str_radix(hex, 16).unwrap_or(0) };
            if value != 0 {
                if let Some(c) = char::from_u32(value) {
                    result.push(c);
                }
            }
        } else {
            result.push_str(match code {
                "quot" => "\"",
                "apos" => "'",
                "amp" => "&",
                "lt" => "<",
                "gt" => ">",
                _ => "",
            });
        }
        rest = &rest[whole.end()..];
    }
    result.push_str(rest);
    result
}

/// `RemoveHTMLTags`.
pub fn remove_html_tags(text: &str) -> String {
    Regex::new("<[^>]*>").expect("valid pattern").replace_all(text, "").into_owned()
}
