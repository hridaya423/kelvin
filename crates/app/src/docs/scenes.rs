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

pub fn draft(s: &mut State) {
    go(s, |chapter| chapter.page.is_none().then(|| At::Draft(chapter.title.clone())));
}

pub fn naming(s: &mut State) {
    s.open_docs();
    if s.docs.is_some() {
        docs(s).naming = Some(super::Naming { parent: None, edit: rune::TextEdit::new("Assembly notes"), error: None });
    }
}
