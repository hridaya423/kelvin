pub mod keys;
pub mod panel;
pub mod scenes;
mod view;

use std::fs;
use std::io;
use std::path::PathBuf;
use std::rc::Rc;

use kelvin_engine::project::book::{self, Book, BookError, Heading, Link};
use rune::{ImageCache, TextEdit, Tx};

pub use view::page;

use crate::shell::feedback::Kind;
use crate::shell::{State, View};

const TITLE: &str = "Docs";
pub(crate) const NEW_PAGE: &str = "docs-new-page";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum At {
    Page(String),
    Draft(String),
}

pub struct Naming {
    pub parent: Option<String>,
    pub edit: TextEdit,
    pub error: Option<String>,
}

pub struct Docs {
    pub dir: PathBuf,
    pub project: String,
    pub book: Book,
    pub titles: Vec<(String, String)>,
    pub at: At,
    pub text: Option<String>,
    pub headings: Vec<Heading>,
    pub back: Vec<At>,
    pub naming: Option<Naming>,
    pub error: Option<String>,
    pub images: Rc<ImageCache>,
}

fn docs(s: &mut State) -> &mut Docs {
    s.docs.as_mut().expect("the docs page is open")
}

impl Docs {
    pub fn page(&self) -> Option<&str> {
        match &self.at {
            At::Page(page) => Some(page),
            At::Draft(_) => None,
        }
    }

    pub fn title_of(&self, page: &str) -> String {
        if page == book::HOME {
            return "Home".to_owned();
        }
        let listed = self.book.chapters().find(|chapter| chapter.page.as_deref() == Some(page)).map(|chapter| chapter.title.clone());
        listed.or_else(|| self.titles.iter().find(|(of, _)| of == page).map(|(_, title)| title.clone())).unwrap_or_else(|| page.to_owned())
    }

    fn reload_book(&mut self) {
        match book::read(&self.dir) {
            Ok(book) => {
                self.titles = book.unlisted.iter().map(|page| (page.clone(), fs::read_to_string(book::page_path(&self.dir, page)).map(|text| book::title_of(&text, page)).unwrap_or_else(|_| page.clone()))).collect();
                self.book = book;
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn load(&mut self) {
        self.headings.clear();
        self.text = None;
        let At::Page(page) = &self.at else { return };
        match fs::read_to_string(book::page_path(&self.dir, page)) {
            Ok(text) => {
                self.headings = book::headings(&text);
                self.text = Some(text);
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => self.error = Some(BookError::Io { path: book::page_path(&self.dir, page), error }.to_string()),
        }
    }
}

impl State {
    pub fn toggle_docs(&mut self) {
        if self.docs.is_some() {
            self.docs = None;
        } else {
            self.open_docs();
        }
    }

    pub fn open_docs(&mut self) {
        let Some((dir, project)) = self.engine.as_ref().and_then(|engine| engine.project.as_ref()).map(|project| (project.dir().to_path_buf(), project.name.clone())) else {
            let words = self.tr("Open a project first.").to_owned();
            self.say(Kind::Refusal { near: None }, TITLE, words);
            return;
        };
        if !self.leave_fields_table() {
            return;
        }
        let images = Rc::new(ImageCache::new(self.waker.clone().unwrap_or_else(|| std::sync::Arc::new(|| {}))));
        let mut docs = Docs { dir, project, book: Book::default(), titles: Vec::new(), at: At::Page(book::HOME.to_owned()), text: None, headings: Vec::new(), back: Vec::new(), naming: None, error: None, images };
        docs.reload_book();
        docs.load();
        self.docs = Some(Box::new(docs));
    }

    pub fn docs_go(&mut self, at: At, tx: &mut Tx) {
        let d = docs(self);
        if d.at == at {
            tx.scroll_to(view::BODY, 0.0, 0.0);
            return;
        }
        let from = std::mem::replace(&mut d.at, at);
        d.back.push(from);
        d.error = None;
        d.load();
        tx.scroll_to(view::BODY, 0.0, 0.0);
    }

    pub fn docs_back(&mut self, tx: &mut Tx) {
        let d = docs(self);
        let Some(at) = d.back.pop() else { return };
        d.at = at;
        d.error = None;
        d.load();
        tx.scroll_to(view::BODY, 0.0, 0.0);
    }

    pub fn docs_follow(&mut self, target: &str, tx: &mut Tx) {
        let from = docs(self).page().unwrap_or(book::HOME).to_owned();
        match book::resolve(&from, target) {
            Link::Anchor(anchor) => Self::docs_reveal(&anchor, tx),
            Link::Page { page, anchor } => {
                self.docs_go(At::Page(page), tx);
                if let Some(anchor) = anchor {
                    Self::docs_reveal(&anchor, tx);
                }
            }
            Link::Design { file, item } => self.docs_show_in_design(&file, item.as_deref()),
            Link::File(file) => {
                let path = book::page_path(&docs(self).dir, &file);
                if !crate::remote_symbols::open_in_browser(&path.to_string_lossy()) {
                    let words = format!("{file}: {}", self.tr("Kelvin cannot open this file."));
                    docs(self).error = Some(words);
                }
            }
            Link::External(url) => {
                crate::remote_symbols::open_in_browser(&url);
            }
        }
    }

    pub fn docs_reveal(anchor: &str, tx: &mut Tx) {
        tx.scroll_into_view(view::heading_key(anchor));
    }

    fn docs_show_in_design(&mut self, file: &str, item: Option<&str>) {
        let view = if file.ends_with(".kicad_sch") { View::Schematic } else { View::Board };
        self.docs = None;
        self.set_view(view);
        if let Some(reference) = item
            && crate::shell::workspace::scenes::select_reference(self, reference)
        {
            self.cross_probe(true);
        }
    }

    fn docs_created(&mut self, made: Result<String, BookError>, tx: &mut Tx) {
        match made {
            Ok(page) => {
                let d = docs(self);
                d.naming = None;
                d.reload_book();
                if d.at == At::Page(page.clone()) {
                    d.load();
                } else {
                    self.docs_go(At::Page(page), tx);
                }
            }
            Err(error) => docs(self).error = Some(error.to_string()),
        }
    }

    pub fn docs_create_here(&mut self, tx: &mut Tx) {
        let d = docs(self);
        let made = match &d.at {
            At::Draft(title) => book::create_draft(&d.dir, title),
            At::Page(page) if page == book::HOME => book::create_home(&d.dir, &d.project),
            At::Page(page) => {
                let title = d.title_of(page);
                let listed = d.book.lists(page) || !page.starts_with(&format!("{}/", book::DOC_DIR));
                book::create_listed(&d.dir, page, &title).and_then(|page| if listed { Ok(page) } else { book::add_to_summary(&d.dir, &page, &title).map(|()| page) })
            }
        };
        self.docs_created(made, tx);
    }

    pub fn docs_add_to_index(&mut self) {
        let d = docs(self);
        let Some(page) = d.page().map(str::to_owned) else { return };
        let title = d.title_of(&page);
        match book::add_to_summary(&d.dir, &page, &title) {
            Ok(()) => d.reload_book(),
            Err(error) => d.error = Some(error.to_string()),
        }
    }

    pub fn docs_begin_page(&mut self, parent: Option<String>, tx: &mut Tx) {
        docs(self).naming = Some(Naming { parent, edit: TextEdit::new(""), error: None });
        tx.focus_when_shown(NEW_PAGE, true);
    }

    pub fn docs_cancel_page(&mut self) {
        docs(self).naming = None;
    }

    pub fn docs_commit_page(&mut self, tx: &mut Tx) {
        let unnamed = self.tr("Give the page a name.").to_owned();
        let d = docs(self);
        let Some(naming) = d.naming.as_mut() else { return };
        let title = naming.edit.text.trim().to_owned();
        if title.is_empty() {
            naming.error = Some(unnamed);
            return;
        }
        let parent = naming.parent.clone();
        let made = book::create_page(&d.dir, &title, parent.as_deref());
        if let Err(error) = &made
            && let Some(naming) = docs(self).naming.as_mut()
        {
            naming.error = Some(error.to_string());
            return;
        }
        self.docs_created(made, tx);
    }
}
