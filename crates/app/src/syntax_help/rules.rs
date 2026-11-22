// Port of KiCad 10.0.8 pcbnew/drc/rule_editor/panel_drc_rule_editor.cpp (onSyntaxHelp): the eight markdown parts of the rule language help, read into lines.

use std::sync::OnceLock;

use super::Line;

pub const TITLE: &str = "Syntax Help";

const PARTS: [&str; 8] = [
    include_str!("rules/panel_setup_condition_help_1clauses.md"),
    include_str!("rules/panel_setup_rules_help_3items.md"),
    include_str!("rules/panel_setup_rules_help_5examples.md"),
    include_str!("rules/panel_setup_rules_help_6notes.md"),
    include_str!("rules/panel_setup_rules_help_7properties.md"),
    include_str!("rules/panel_setup_rules_help_8expression_functions.md"),
    include_str!("rules/panel_setup_rules_help_9more_examples.md"),
    include_str!("rules/panel_setup_rules_help_10documentation.md"),
];

pub fn lines() -> &'static [Line] {
    static LINES: OnceLock<Vec<Line>> = OnceLock::new();
    LINES.get_or_init(|| PARTS.iter().flat_map(|part| read(part)).collect())
}

fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn plain(text: &str) -> String {
    text.replace("&nbsp;", " ").replace('`', "").replace("<br>", "")
}

fn read(markdown: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut code: Vec<String> = Vec::new();
    let mut paragraph: Vec<String> = Vec::new();
    let mut quote = false;
    let mut fenced = false;
    let flush_code = |code: &mut Vec<String>, lines: &mut Vec<Line>| {
        while code.last().is_some_and(|line| line.trim().is_empty()) {
            code.pop();
        }
        if !code.is_empty() {
            lines.push(Line::Code(leak(code.join("\n"))));
        }
        code.clear();
    };
    let flush_text = |paragraph: &mut Vec<String>, quote: &mut bool, lines: &mut Vec<Line>| {
        if !paragraph.is_empty() {
            let words = leak(plain(&paragraph.join(" ")));
            lines.push(if *quote { Line::Quote(words) } else { Line::Text(words) });
        }
        paragraph.clear();
        *quote = false;
    };
    for raw in markdown.lines() {
        if raw.trim_start().starts_with("```") {
            flush_text(&mut paragraph, &mut quote, &mut lines);
            if fenced {
                flush_code(&mut code, &mut lines);
            }
            fenced = !fenced;
            continue;
        }
        if fenced {
            code.push(raw.trim_start().to_owned());
            continue;
        }
        let indented = raw.starts_with("    ");
        if indented || (raw.trim().is_empty() && !code.is_empty()) {
            code.push(raw.strip_prefix("    ").unwrap_or(raw).to_owned());
            continue;
        }
        flush_code(&mut code, &mut lines);
        let line = raw.trim();
        if line.is_empty() || line.starts_with("<br>") {
            flush_text(&mut paragraph, &mut quote, &mut lines);
            if line.starts_with("<br>") {
                lines.push(Line::Gap);
            }
        } else if let Some(heading) = line.strip_prefix("### ") {
            flush_text(&mut paragraph, &mut quote, &mut lines);
            lines.push(Line::Heading(leak(plain(heading))));
        } else if let Some(item) = line.strip_prefix("* ") {
            flush_text(&mut paragraph, &mut quote, &mut lines);
            lines.push(Line::Bullet(leak(plain(item).split_whitespace().collect::<Vec<_>>().join(" ").replace('_', ""))));
        } else if let Some(quoted) = line.strip_prefix('>') {
            flush_text(&mut paragraph, &mut quote, &mut lines);
            quote = true;
            paragraph.push(quoted.trim().to_owned());
        } else {
            paragraph.push(line.to_owned());
        }
    }
    flush_code(&mut code, &mut lines);
    flush_text(&mut paragraph, &mut quote, &mut lines);
    lines
}
