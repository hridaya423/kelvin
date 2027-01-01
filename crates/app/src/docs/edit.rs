use kelvin_engine::project::book::{self, BookError};
use rune::{TextEdit, Tx};

use super::{At, docs};
use crate::shell::State;
use crate::shell::confirm::{self, Reply};
use crate::shell::feedback::Kind;

pub(crate) const SOURCE: &str = "docs-source";

pub struct Draft {
    pub edit: TextEdit,
    pub started: String,
    pub opened: String,
    pub changed_on_disk: bool,
}

impl Draft {
    pub fn of(text: String) -> Draft {
        Draft { edit: TextEdit::new(text.clone()), started: text.clone(), opened: text, changed_on_disk: false }
    }

    pub fn changed(&self) -> bool {
        self.edit.text != self.started
    }

    pub fn dirty(&self) -> bool {
        self.edit.text != self.opened
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Heading,
    Bold,
    Italic,
    Code,
    Bullets,
    Numbers,
    Tasks,
    Quote,
    Link,
    Part,
    Table,
    Diagram,
}

fn line_block(text: &str, (a, b): (usize, usize)) -> (usize, usize) {
    let start = text[..a].rfind('\n').map_or(0, |at| at + 1);
    let end = if b > a && text[..b].ends_with('\n') { b - 1 } else { text[b..].find('\n').map_or(text.len(), |at| b + at) };
    (start, end.max(start))
}

fn marker_of(line: &str) -> Option<&str> {
    let rest = line.trim_start();
    let indent = line.len() - rest.len();
    for marker in ["- [ ] ", "- [x] ", "- ", "* ", "> "] {
        if rest.starts_with(marker) {
            return Some(&line[..indent + marker.len()]);
        }
    }
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    (digits > 0 && rest[digits..].starts_with(". ")).then(|| &line[..indent + digits + 2])
}

fn prefixed(block: &str, format: Format) -> String {
    let wanted = |n: usize| match format {
        Format::Numbers => format!("{n}. "),
        Format::Tasks => "- [ ] ".to_owned(),
        Format::Quote => "> ".to_owned(),
        _ => "- ".to_owned(),
    };
    let lines: Vec<&str> = block.split('\n').collect();
    let all_have = lines.iter().enumerate().all(|(at, line)| marker_of(line).is_some_and(|marker| marker.trim_start() == wanted(at + 1) || (format == Format::Tasks && marker.trim_start() == "- [x] ")));
    lines
        .iter()
        .enumerate()
        .map(|(at, line)| {
            let body = marker_of(line).map_or(*line, |marker| &line[marker.len()..]);
            let indent = &line[..line.len() - line.trim_start().len()];
            if all_have { format!("{indent}{body}") } else { format!("{indent}{}{body}", wanted(at + 1)) }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn headed(line: &str) -> String {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    let body = line[hashes..].trim_start();
    match hashes {
        0 => format!("# {line}"),
        1 | 2 => format!("{} {body}", "#".repeat(hashes + 1)),
        _ => body.to_owned(),
    }
}

fn wrapped(edit: &mut TextEdit, marker: &str, empty: &str) {
    let (a, b) = edit.range();
    let inner = if a == b { empty.to_owned() } else { edit.text[a..b].to_owned() };
    let inside = inner.strip_prefix(marker).and_then(|rest| rest.strip_suffix(marker)).filter(|_| a != b && inner.len() >= 2 * marker.len());
    let (words, from, to) = match inside {
        Some(plain) => (plain.to_owned(), a, a + plain.len()),
        None => (format!("{marker}{inner}{marker}"), a + marker.len(), a + marker.len() + inner.len()),
    };
    edit.insert(&words);
    edit.set_selection(from, to);
}

fn linked(edit: &mut TextEdit, target: &str, empty: &str) {
    let (a, b) = edit.range();
    let shown = if a == b { empty.to_owned() } else { edit.text[a..b].to_owned() };
    let words = format!("[{shown}]({target})");
    edit.insert(&words);
    if a == b {
        edit.set_selection(a + 1, a + 1 + shown.len());
    } else {
        let at = a + shown.len() + 3;
        edit.set_selection(at, at + target.len());
    }
}

pub fn apply(edit: &mut TextEdit, format: Format, board: Option<&str>) {
    edit.undo_group(|edit| match format {
        Format::Bold => wrapped(edit, "**", "bold"),
        Format::Italic => wrapped(edit, "*", "italic"),
        Format::Code => wrapped(edit, "`", "code"),
        Format::Link => linked(edit, "page.md", "text"),
        Format::Part => {
            let (a, b) = edit.range();
            let reference = if a == b { "U1".to_owned() } else { edit.text[a..b].trim().to_owned() };
            let file = board.unwrap_or("board.kicad_pcb");
            let words = format!("[{reference}]({file}#{reference})");
            edit.insert(&words);
            edit.set_selection(a + 1, a + 1 + reference.len());
        }
        Format::Diagram => {
            let (a, _) = edit.range();
            let start = edit.text[..a].rfind('\n').map_or(0, |at| at + 1);
            let lead = if edit.text[start..a].trim().is_empty() { "" } else { "\n\n" };
            edit.insert(&format!("{lead}```mermaid\nflowchart LR\n    A[Input] --> B[Regulator] --> C[Logic]\n```\n"));
            let at = a + lead.len() + "```mermaid\nflowchart LR\n    A[".len();
            edit.set_selection(at, at + "Input".len());
        }
        Format::Table => {
            let (a, _) = edit.range();
            let start = edit.text[..a].rfind('\n').map_or(0, |at| at + 1);
            let lead = if edit.text[start..a].trim().is_empty() { "" } else { "\n\n" };
            let table = format!("{lead}| Column | Column |\n| --- | --- |\n|  |  |\n");
            edit.insert(&table);
            let at = a + lead.len() + 2;
            edit.set_selection(at, at + "Column".len());
        }
        Format::Heading | Format::Bullets | Format::Numbers | Format::Tasks | Format::Quote => {
            let (start, end) = line_block(&edit.text, edit.range());
            let block = edit.text[start..end].to_owned();
            let changed = if format == Format::Heading { block.split('\n').map(headed).collect::<Vec<_>>().join("\n") } else { prefixed(&block, format) };
            edit.set_selection(start, end);
            edit.insert(&changed);
            edit.set_selection(start + changed.len(), start + changed.len());
        }
    });
}

fn draft(s: &mut State) -> Option<&mut Draft> {
    s.docs.as_mut()?.draft.as_mut()
}

impl State {
    pub fn docs_editing(&self) -> bool {
        self.docs.as_ref().is_some_and(|d| d.draft.is_some())
    }

    pub fn docs_edit(&mut self, tx: &mut Tx) {
        let d = docs(self);
        let Some(text) = d.text.clone().filter(|_| matches!(d.at, At::Page(_))) else { return };
        d.draft = Some(Draft::of(text));
        d.forget_discarded();
        tx.focus_when_shown(SOURCE, true);
    }

    pub fn docs_done(&mut self) {
        if self.docs_keep_draft() {
            docs(self).load();
        }
    }

    pub fn docs_tick(&mut self, at: usize, done: bool) {
        let mark = if done { "x" } else { " " };
        let is_box = |text: &str| matches!(text.as_bytes().get(at..at + 3), Some([b'[', b' ' | b'x' | b'X', b']']));
        let d = docs(self);
        if let Some(draft) = d.draft.as_mut() {
            if is_box(&draft.edit.text) {
                let caret = draft.edit.range();
                draft.edit.set_selection(at + 1, at + 2);
                draft.edit.insert(mark);
                draft.edit.set_selection(caret.0, caret.1);
                self.docs_changed();
            }
            return;
        }
        let (Some(page), Some(old)) = (d.page().map(str::to_owned), d.text.clone().filter(|text| is_box(text))) else { return };
        let mut new = old.clone();
        new.replace_range(at + 1..at + 2, mark);
        match book::save_page(&d.dir, &page, &new, Some(&old)) {
            Ok(()) => d.text = Some(new),
            Err(error) => {
                d.load();
                let words = if matches!(error, BookError::Changed(_)) { self.tr("The page changed on disk. It now shows that version.").to_owned() } else { error.to_string() };
                self.say(Kind::Refusal { near: None }, "The task was not saved", words);
            }
        }
    }

    pub fn docs_escape(&mut self, tx: &mut Tx) {
        if docs(self).draft.as_ref().is_some_and(Draft::dirty) {
            let words = self.tr("Save your changes to this page?").to_owned();
            confirm::unsaved_changes(self, &words, false, |s: &mut State, reply, _| match reply {
                Reply::Yes => s.docs_done(),
                Reply::No => s.docs_discard(),
                _ => {}
            });
            return;
        }
        self.docs_done();
        tx.focus_when_shown("docs-edit", true);
    }

    pub fn docs_discard(&mut self) {
        let d = docs(self);
        let (Some(page), Some(draft)) = (d.page().map(str::to_owned), d.draft.as_mut()) else { return };
        if draft.opened != draft.started
            && let Err(error) = book::save_page(&d.dir, &page, &draft.started, Some(&draft.opened))
        {
            draft.changed_on_disk = matches!(error, BookError::Changed(_));
            d.error = Some(error.to_string());
            return;
        }
        let (typed, started) = (draft.edit.text.clone(), draft.started.clone());
        d.discarded(page, typed, started);
        d.error = None;
        d.load();
    }

    pub fn docs_toggle_edit(&mut self, tx: &mut Tx) {
        if self.docs_editing() {
            self.docs_done();
        } else {
            self.docs_edit(tx);
        }
    }

    pub fn docs_keep_draft(&mut self) -> bool {
        let Some(d) = self.docs.as_mut() else { return true };
        if d.draft.as_ref().is_none_or(|draft| !draft.dirty()) {
            d.draft = None;
            return true;
        }
        if !self.docs_save() {
            return false;
        }
        docs(self).draft = None;
        true
    }

    pub fn docs_save(&mut self) -> bool {
        self.docs_write(false)
    }

    pub fn docs_keep_mine(&mut self) {
        self.docs_write(true);
    }

    fn docs_write(&mut self, over: bool) -> bool {
        let Some(d) = self.docs.as_mut() else { return true };
        let (Some(page), Some(draft)) = (d.page().map(str::to_owned), d.draft.as_ref()) else { return true };
        if !draft.dirty() && !over {
            return true;
        }
        let text = draft.edit.text.clone();
        let opened = (!over).then(|| draft.opened.clone());
        match book::save_page(&d.dir, &page, &text, opened.as_deref()) {
            Ok(()) => {
                d.headings = book::headings(&text);
                d.text = Some(text.clone());
                d.error = None;
                if let Some(draft) = d.draft.as_mut() {
                    draft.opened = text;
                    draft.changed_on_disk = false;
                }
                d.reload_book();
                true
            }
            Err(BookError::Changed(_)) => {
                if let Some(draft) = d.draft.as_mut() {
                    draft.changed_on_disk = true;
                }
                false
            }
            Err(error) => {
                d.error = Some(error.to_string());
                false
            }
        }
    }

    pub fn docs_take_disk(&mut self) {
        let d = docs(self);
        let Some(page) = d.page().map(str::to_owned) else { return };
        match book::read_page(&d.dir, &page) {
            Ok(text) => {
                let text = text.unwrap_or_default();
                if let Some(draft) = d.draft.as_mut() {
                    draft.edit = TextEdit::new(text.clone());
                    draft.opened = text.clone();
                    draft.changed_on_disk = false;
                }
                d.headings = book::headings(&text);
                d.text = Some(text);
                d.hold_pictures();
            }
            Err(error) => d.error = Some(error.to_string()),
        }
    }

    pub fn docs_changed(&mut self) {
        let d = docs(self);
        if let Some(draft) = d.draft.as_ref() {
            d.headings = book::headings(&draft.edit.text);
        }
        d.hold_pictures();
    }

    pub fn docs_format(&mut self, format: Format, tx: &mut Tx) {
        let board = self.engine.as_ref().and_then(|engine| engine.project.as_ref()).and_then(|project| project.board_file.as_ref()).and_then(|file| file.file_name()).map(|name| name.to_string_lossy().into_owned());
        let page = self.docs.as_ref().and_then(|d| d.page()).unwrap_or(book::HOME).to_owned();
        let board = board.map(|board| kelvin_engine::project::book_rename::relative(&page, &board).replace(' ', "%20"));
        let Some(draft) = draft(self) else { return };
        apply(&mut draft.edit, format, board.as_deref());
        self.docs_changed();
        tx.focus(SOURCE, true);
    }

    pub fn docs_undo(&mut self, redo: bool) {
        let Some(draft) = draft(self) else { return };
        if redo {
            draft.edit.redo();
        } else {
            draft.edit.undo();
        }
        self.docs_changed();
    }

    pub fn commit_docs_to_leave(&mut self) -> bool {
        if self.docs_keep_draft() {
            return true;
        }
        self.manager.shown = false;
        false
    }
}
