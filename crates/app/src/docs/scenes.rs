use super::{At, docs};
use crate::shell::State;

pub fn open(s: &mut State) {
    s.open_docs();
}

fn go(s: &mut State, pick: impl Fn(&kelvin_engine::project::book::Chapter) -> Option<At>) {
    s.open_docs();
    let Some(d) = s.docs.as_mut() else { return };
    let Some(at) = d.book.chapters().find_map(pick) else { return };
    d.back.push(std::mem::replace(&mut d.at, at));
    d.load();
}

pub fn chapter(s: &mut State) {
    go(s, |chapter| chapter.page.clone().filter(|_| chapter.depth > 0).map(At::Page));
}

pub fn first_chapter(s: &mut State) {
    go(s, |chapter| chapter.page.clone().filter(|_| chapter.number.is_some()).map(At::Page));
}

pub fn open_page(s: &State) -> Option<(String, String)> {
    let d = s.docs.as_ref()?;
    Some((d.page()?.to_owned(), d.text.clone()?))
}

pub fn draft(s: &mut State) {
    go(s, |chapter| chapter.page.is_none().then(|| At::Draft(chapter.title.clone())));
}

pub fn naming(s: &mut State) {
    s.open_docs();
    if s.docs.is_some() {
        docs(s).naming = Some(super::Naming { parent: None, edit: rune::TextEdit::new("Assembly notes"), error: None });
    }
}

fn editing(s: &mut State, more: &str, changed_on_disk: bool) {
    s.open_docs();
    let Some(d) = s.docs.as_mut() else { return };
    let Some(page) = d.book.chapters().find(|chapter| chapter.depth == 0 && chapter.number.is_some()).and_then(|chapter| chapter.page.clone()) else { return };
    d.at = At::Page(page);
    d.load();
    let Some(text) = d.text.clone() else { return };
    let mut edit = rune::TextEdit::new(format!("{text}{more}"));
    edit.set_caret(edit.text.len());
    d.draft = Some(super::Draft { edit, started: text.clone(), opened: text, changed_on_disk });
    s.docs_changed();
}

pub fn edit(s: &mut State) {
    editing(s, "\n## Medidas\n\n- [ ] Rizado en VPP\n", false);
}

pub fn changed_on_disk(s: &mut State) {
    editing(s, "\nUna línea nueva.\n", true);
}

fn published(s: &mut State, format: kelvin_engine::project::book_publish::Format, name: &str) {
    s.open_docs();
    if let Some(to) = s.docs.as_ref().map(|d| d.dir.join(name)) {
        s.docs_publish_to(format, to);
    }
}

pub fn publish(s: &mut State) {
    published(s, kelvin_engine::project::book_publish::Format::Html, "site");
}

pub fn publish_pdf(s: &mut State) {
    published(s, kelvin_engine::project::book_publish::Format::Pdf, "pages.pdf");
}
