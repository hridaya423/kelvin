use rune::El;
use rune_kit::glyphs;

use super::edit::Format;
use super::tree::DocsPick;
use super::Docs;
use crate::shell::chrome::{ellipsis, labeled_tool_button, pill, tool_button};
use crate::shell::frame::{Frame, PALETTE_BOTTOM};
use crate::shell::palette::menu::{Pick, Row, toggle_rows};
use crate::shell::view_strip::separator;
use crate::shell::{State, agentbar, icons};
use crate::theme::{space, step};

const MORE: &str = "docs-more";
const TOOL_W: f32 = space::ICON_BUTTON + space::STRIP_GAP;
const GAP_W: f32 = 1.0 + 2.0 * space::DIVIDER_MARGIN + space::STRIP_GAP;
const EDIT_W: f32 = 76.0;
const DISCARD_W: f32 = 92.0;
const NEW_W: f32 = 132.0;
const TIGHT: f32 = 360.0;

struct Tool(Format, &'static rune::Icon, &'static str, &'static str);

const TOOLS: [&[Tool]; 3] = [
    &[Tool(Format::Heading, &icons::HEADING, "Heading", "Make the lines a heading, then a smaller one"), Tool(Format::Bold, &icons::BOLD, "Bold", ""), Tool(Format::Italic, &icons::ITALIC, "Italic", ""), Tool(Format::Code, &icons::CODE, "Code", "")],
    &[Tool(Format::Bullets, &icons::BULLETS, "Bulleted list", ""), Tool(Format::Numbers, &icons::NUMBERS, "Numbered list", ""), Tool(Format::Tasks, &icons::TASKS, "Task list", ""), Tool(Format::Quote, &icons::QUOTE, "Quote", "")],
    &[Tool(Format::Link, &icons::LINK, "Link", "A link to a page or a web address"), Tool(Format::Part, &icons::PART, "Link to a part", "Selects the part on the board when pressed"), Tool(Format::Table, &icons::TABLE, "Table", ""), Tool(Format::Diagram, &icons::DIAGRAM, "Diagram", "Boxes and arrows, written as text")],
];

fn format_button(s: &State, &Tool(format, glyph, name, help): &Tool) -> El {
    let words = if help.is_empty() { s.tr(name).to_owned() } else { format!("{}: {}", s.tr(name), s.tr(help)) };
    tool_button(&s.theme.c, format!("docs-tool-{format:?}"), glyph, space::ICON_BUTTON, false).label(s.tr(name)).help(words).preserve_focus_on_press(true).on_press_tx(move |s: &mut State, tx| s.docs_format(format, tx))
}

fn formats(s: &State, mut room: f32) -> Vec<El> {
    let c = &s.theme.c;
    let whole: f32 = TOOLS.iter().map(|tools| GAP_W + tools.len() as f32 * TOOL_W).sum();
    let cut = whole > room;
    if cut {
        room -= GAP_W + TOOL_W;
    }
    let mut items = Vec::new();
    let mut hidden: Vec<&'static Tool> = Vec::new();
    for (group, tools) in TOOLS.iter().enumerate() {
        room -= GAP_W + tools.len() as f32 * TOOL_W;
        if room < 0.0 {
            hidden.extend(tools.iter());
            continue;
        }
        items.push(separator(s, format!("docs-gap-{group}")));
        items.extend(tools.iter().map(|tool| format_button(s, tool)));
    }
    if cut {
        let open = s.palette.menu.as_ref().is_some_and(|menu| menu.anchor == Some(MORE));
        items.push(separator(s, "docs-gap-more".into()));
        items.push(tool_button(c, MORE.to_owned(), &icons::MORE, space::ICON_BUTTON, open).label(s.tr("More formats")).help(s.tr("More formats")).on_press(move |s: &mut State| {
            let rows = hidden.iter().map(|tool| Row::Item { label: ellipsis(s.tr(tool.2)), keys: Vec::new(), pick: Pick::Docs(DocsPick::Format(tool.0)), disabled: None, checked: None }).collect();
            toggle_rows(s, MORE, rows);
        }));
    }
    items
}

fn bar(s: &State, d: &Docs, room: f32) -> El {
    let c = &s.theme.c;
    let editing = d.draft.is_some();
    let changed = d.draft.as_ref().is_some_and(super::Draft::changed);
    let key = if cfg!(target_os = "macos") { ["\u{2318}", "E"] } else { ["Ctrl", "E"] };
    let mut items = Vec::new();
    if d.text.is_some() && d.review.is_none() {
        let (name, glyph, help) = if changed { ("Save", &glyphs::CHECK, "Save and show the page") } else if editing { ("Done", &glyphs::CHECK, "Show the page") } else { ("Edit", &icons::RENAME, "Edit this page") };
        items.push(labeled_tool_button(c, "docs-edit".into(), glyph, s.tr(name), EDIT_W, false).label(s.tr(name)).help(s.tr(help)).help_keys(key).on_press_tx(|s: &mut State, tx| s.docs_toggle_edit(tx)));
    }
    if changed {
        items.push(labeled_tool_button(c, "docs-discard".into(), &glyphs::CLOSE, s.tr("Discard"), DISCARD_W, false).label(s.tr("Discard")).help(s.tr("Leave the editor with the page as it was before you pressed Edit")).on_press_tx(|s: &mut State, tx| {
            s.docs_discard();
            tx.focus_when_shown("docs-edit", true);
        }));
    }
    let agent = agentbar::palette_button(s);
    let agent_w = if agent.is_some() { GAP_W + TOOL_W } else { 0.0 };
    if editing {
        items.extend(formats(s, room - 2.0 * step::S1 - EDIT_W - space::STRIP_GAP - if changed { DISCARD_W + space::STRIP_GAP } else { 0.0 } - agent_w));
    } else {
        let parent = d.page().filter(|page| d.holds_subpages(page)).map(str::to_owned);
        let (name, help) = if parent.is_some() { ("New subpage", "Add a page under this one") } else { ("New page", "Add a page to the index") };
        if !items.is_empty() {
            items.push(separator(s, "docs-gap-new".into()));
        }
        let new = if room < TIGHT { tool_button(c, "docs-new".into(), &icons::ADD, space::ICON_BUTTON, false) } else { labeled_tool_button(c, "docs-new".into(), &icons::ADD, s.tr(name), NEW_W, false) };
        items.push(new.label(s.tr(name)).help(s.tr(help)).on_press_tx(move |s: &mut State, tx| s.docs_begin_page(parent.clone(), tx)));
    }
    if let Some(agent) = agent {
        items.push(separator(s, "docs-gap-agent".into()));
        items.push(agent);
    }
    pill(c).key("docs-tools").px(step::S1).gap(space::STRIP_GAP).children(items)
}

pub fn row_of(s: &State, frame: &Frame) -> Option<El> {
    let d = s.docs.as_ref().filter(|_| s.page() == Some(crate::shell::Page::Docs) && !agentbar::occupies_palette(s))?;
    let room = frame.free()[2] - 2.0 * space::EDGE;
    let row = rune::row().key("docs-strip").justify_center().child(bar(s, d, room));
    Some(frame.pin_in_free(row, None, Some(0.0), Some(PALETTE_BOTTOM), Some(0.0)))
}
