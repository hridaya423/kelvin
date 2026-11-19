const ENTITIES: &[(&str, &str)] = &[("&middot;", "\u{b7}"), ("&Delta;", "\u{394}"), ("&deg;", "\u{b0}"), ("&nbsp;", " "), ("&Omega;", "\u{3a9}"), ("&#x2126;", "\u{3a9}"), ("&minus;", "\u{2212}"), ("&radic;", "\u{221a}")];

/// The help files of `pcb_calculator/` are Markdown with a few HTML tags and entities. The panels show them as plain
/// paragraphs.
pub fn plain(source: &str) -> String {
    let mut text = source.replace("\r\n", "\n").replace("<br>", "").replace("<center>", "").replace("</center>", "").replace("<sub>", "").replace("</sub>", "").replace("<sup>", "^").replace("</sup>", "");
    for (entity, character) in ENTITIES {
        text = text.replace(entity, character);
    }
    let text = text.replace("___", "");
    let lines: Vec<String> = text
        .lines()
        .map(|line| match (line.strip_prefix("- "), line.strip_prefix("### ")) {
            (Some(item), _) => format!("\u{2022} {item}"),
            (None, Some(heading)) => heading.to_owned(),
            _ => line.to_owned(),
        })
        .collect();
    lines.join("\n")
}

pub fn paragraphs(plain: &str) -> Vec<String> {
    let mut paragraphs: Vec<String> = Vec::new();
    for block in plain.split("\n\n") {
        let block = block.trim_end();
        if !block.is_empty() {
            paragraphs.push(block.to_owned());
        }
    }
    paragraphs
}

pub fn track_width() -> String {
    plain(include_str!("help/tracks_width_versus_current_formula.md"))
}

pub fn attenuator(topology: usize) -> String {
    plain(match topology {
        0 => include_str!("help/pi_formula.md"),
        1 => include_str!("help/tee_formula.md"),
        2 => include_str!("help/bridget_tee_formula.md"),
        _ => include_str!("help/splitter_formula.md"),
    })
}

pub fn fusing_current() -> String {
    plain(include_str!("help/fusing_current_help.md"))
}

pub fn resistor_calculator() -> String {
    plain(include_str!("help/r_calculator_help.md"))
}

pub fn eseries() -> String {
    plain(include_str!("help/eseries_display_help.md"))
}

pub fn galvanic_corrosion() -> String {
    plain(include_str!("help/galvanic_corrosion_help.md"))
}

pub fn iec60664() -> String {
    plain(include_str!("help/iec60664_help.md"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_formula_help_reads_as_plain_text() {
        let text = track_width();
        assert!(text.contains("I = K \u{b7} \u{394}T^0.44 \u{b7} (W \u{b7} H)^0.725"), "{text}");
        assert!(!text.contains('<') && !text.contains('&'));
        assert!(iec60664().contains("\u{2022} For frequencies higher than 30kHz"));
    }
}
