pub mod agent;
pub mod erase;
mod compose;
mod diagrams;
mod edit;
pub mod publish;
pub mod strip;
pub mod tree;
pub mod keys;
pub mod panel;
pub mod scenes;
mod view;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use kelvin_engine::project::book::{self, Book, BookError, Chapter, Heading, Link};
use kelvin_engine::project::book_edit::Done;
use kelvin_engine::project::book_rename::Moves;
use kelvin_engine::project::book_reorder::{self, Shift};
use kelvin_engine::project::book_start;
use rune::{Image, ImageCache, TextEdit, Tx};

pub use edit::{Draft, Format};
pub use view::page;
pub(crate) use view::notice_looks;

use crate::shell::feedback::Kind;
use crate::shell::{State, View};

const TITLE: &str = "Docs";
const PICTURE_SCALE: f32 = 2.0;
pub(crate) const NEW_PAGE: &str = "docs-new-page";
pub(crate) const RENAME: &str = "docs-rename-field";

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
    pub draft: Option<Draft>,
    pub renaming: Option<Naming>,
    pub error: Option<String>,
    pub images: ImageCache,
    pub pictures: Rc<HashMap<String, Image>>,
    pub dragged: bool,
    pub lifted: Option<tree::Lifted>,
    pub publishing: Option<publish::Publishing>,
    pub offer_link: bool,
    asked_for_book: bool,
    pub review: Option<agent::Review>,
    written: Vec<agent::Review>,
    landing: Option<Done>,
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
        let listed = self.book.chapters().find(|chapter| chapter.page.as_deref() == Some(page)).map(|chapter| chapter.title.clone());
        listed.or_else(|| (page == book::HOME).then(|| "Home".to_owned())).or_else(|| self.titles.iter().find(|(of, _)| of == page).map(|(_, title)| title.clone())).unwrap_or_else(|| page.to_owned())
    }

    fn chapter(&self) -> Option<&Chapter> {
        self.book.chapters().find(|chapter| match &self.at {
            At::Page(page) => chapter.page.as_ref() == Some(page),
            At::Draft(title) => chapter.page.is_none() && chapter.title == *title,
        })
    }

    fn hold_pictures(&mut self) {
        let words = self.draft.as_ref().map(|draft| draft.edit.text.as_str()).or(self.text.as_deref()).unwrap_or_default();
        let from = self.page().unwrap_or(book::HOME);
        let picture = |src: String| match book::resolve(from, &src) {
            Link::File(file) | Link::Page { page: file, .. } => {
                let held = self.pictures.get(&src).cloned();
                Some((src, held.unwrap_or_else(|| self.images.file(book::page_path(&self.dir, &file), view::COLUMN_W, PICTURE_SCALE))))
            }
            _ => None,
        };
        let proposed = self.reviewed().map(|review| book::images(review.proposed())).unwrap_or_default();
        self.pictures = Rc::new(book::images(words).into_iter().chain(proposed).filter_map(picture).collect());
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

    fn follow(&mut self, moves: &Moves) {
        for at in self.back.iter_mut().chain(std::iter::once(&mut self.at)) {
            if let At::Page(page) = at {
                *page = moves.of(page);
            }
        }
    }

    fn reordered(&mut self, done: Result<Vec<Moves>, BookError>) {
        match done {
            Ok(moves) => {
                self.reload_book();
                moves.iter().for_each(|moves| self.follow(moves));
                if !moves.is_empty() {
                    self.load();
                }
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn show(&mut self, at: At) {
        if self.at != at {
            let from = std::mem::replace(&mut self.at, at);
            self.back.push(from);
            self.forget_discarded();
        }
        self.error = None;
        self.load();
    }

    fn land(&mut self) {
        let Some(done) = self.landing.take() else { return };
        if !matches!(done.happened(&self.dir), Ok(true)) {
            self.written.retain(|held| held.edit.as_ref() != Some(&done));
            return;
        }
        done.moves.iter().for_each(|moves| self.follow(moves));
        if done.page == book::HOME {
            self.back.retain(|at| *at != At::Page(done.from.clone()));
            if self.at == At::Page(done.from.clone()) {
                self.at = At::Page(book::HOME.to_owned());
            }
        }
    }

    fn resume(&mut self) {
        self.land();
        self.reload_book();
        let now = self.page().and_then(|page| book::read_page(&self.dir, page).ok().flatten());
        match self.draft.as_mut() {
            Some(draft) if now.as_deref() != Some(&draft.opened) => {
                let text = now.unwrap_or_default();
                *draft = Draft::of(text);
                self.hold_pictures();
            }
            None if now != self.text => self.load(),
            _ => {}
        }
    }

    fn load(&mut self) {
        self.headings.clear();
        self.text = None;
        self.draft = None;
        let At::Page(page) = &self.at else { return };
        match book::read_page(&self.dir, page) {
            Ok(text) => {
                self.headings = text.as_deref().map(book::headings).unwrap_or_default();
                self.text = text;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
        self.pictures = Rc::default();
        self.hold_pictures();
    }
}

impl State {
    pub fn toggle_docs(&mut self) {
        if self.docs.is_some() {
            self.close_docs();
        } else {
            self.open_docs();
        }
    }

    pub fn close_docs(&mut self) -> bool {
        if !self.docs_save() {
            return false;
        }
        if let Some(mut docs) = self.docs.take() {
            (docs.dragged, docs.lifted, docs.publishing) = (false, None, None);
            self.docs_aside = Some(docs);
        }
        true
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
        let awaits = self.agents.pending.is_some();
        if let Some(mut docs) = self.docs_aside.take().filter(|docs| docs.dir == dir && docs.project == project) {
            docs.review = docs.review.take().filter(|_| awaits);
            docs.resume();
            self.docs = Some(docs);
            return;
        }
        let images = ImageCache::new(self.waker.clone().unwrap_or_else(|| std::sync::Arc::new(|| {})));
        let mut docs = Docs { dir, project, book: Book::default(), titles: Vec::new(), at: At::Page(book::HOME.to_owned()), text: None, headings: Vec::new(), back: Vec::new(), naming: None, draft: None, renaming: None, error: None, images, pictures: Rc::default(), dragged: false, lifted: None, publishing: None, offer_link: false, asked_for_book: false, review: None, written: Vec::new(), landing: None };
        docs.reload_book();
        if docs.book.is_empty() && docs.dir.join(book::FRONT).exists() {
            docs.at = At::Page(book::FRONT.to_owned());
        }
        docs.load();
        self.docs = Some(Box::new(docs));
    }

    pub fn docs_open_file(&mut self, path: &Path) -> bool {
        let inside = self.engine.as_ref().and_then(|engine| engine.project.as_ref()).and_then(|project| path.strip_prefix(project.dir()).ok());
        let Some(page) = inside.map(|inside| inside.components().map(|part| part.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")) else { return false };
        self.manager.shown = false;
        if self.docs.is_none() {
            self.open_docs();
        }
        if self.docs.is_some() && self.docs_keep_draft() {
            docs(self).show(At::Page(page));
        }
        true
    }

    pub fn docs_go(&mut self, at: At, tx: &mut Tx) {
        if !self.docs_keep_draft() {
            return;
        }
        let d = docs(self);
        if d.at == at {
            tx.scroll_to(view::BODY, 0.0, 0.0);
            return;
        }
        d.show(at);
        tx.scroll_to(view::BODY, 0.0, 0.0);
    }

    pub fn docs_back(&mut self, tx: &mut Tx) {
        if !self.docs_keep_draft() {
            return;
        }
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
        let part = item.map(|reference| self.doc.components.iter().find(|component| component.reference == reference));
        let here = match part {
            Some(Some(part)) if view == View::Board => part.footprint_id.is_some(),
            Some(Some(part)) => !part.symbols.is_empty(),
            Some(None) => false,
            None => true,
        };
        if !here {
            let title = self.tr_with(if view == View::Board { "%s is not on the board" } else { "%s is not in the schematic" }, &[item.unwrap_or_default()]);
            let detail = self.tr("The link names a part that the design does not have, or has under another reference.").to_owned();
            return self.say(Kind::Refusal { near: None }, title, detail);
        }
        let placed: Vec<usize> = part.flatten().map(|part| part.symbols.iter().map(|symbol| symbol.sheet).collect()).unwrap_or_default();
        let sheet = (view == View::Schematic).then(|| self.docs_sheet_of(file, &placed)).flatten();
        if !self.close_docs() {
            return;
        }
        self.set_view(view);
        if let Some(sheet) = sheet.filter(|sheet| self.sheets.as_ref().is_some_and(|sheets| sheets.current != *sheet)) {
            self.go_to_sheet(sheet);
        }
        if let Some(reference) = item
            && crate::shell::workspace::scenes::select_reference(self, reference)
        {
            self.cross_probe(true);
        }
    }

    fn docs_sheet_of(&self, file: &str, placed: &[usize]) -> Option<usize> {
        let schematic = self.engine.as_ref()?.design().schematic.as_ref()?;
        let dir = &self.docs.as_ref()?.dir;
        let path = book::page_path(dir, file);
        let named = |sheet: &usize| schematic.hierarchy.get(*sheet).and_then(|entry| schematic.screens.get(entry.screen)).is_some_and(|loaded| dir.join(&loaded.file) == path);
        if placed.is_empty() { (0..schematic.hierarchy.len()).find(named) } else { placed.iter().find(|sheet| named(sheet)).or(placed.first()).copied() }
    }

    fn docs_made(&mut self, made: Result<(String, Option<Moves>), BookError>, tx: &mut Tx) {
        let made = made.map(|(page, moves)| {
            moves.iter().for_each(|moves| docs(self).follow(moves));
            page
        });
        self.docs_created(made, tx);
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

    pub fn docs_make_book(&mut self) -> Result<String, BookError> {
        let [home, documentation] = ["Home", "Documentation"].map(|words| self.tr(words).to_owned());
        let d = docs(self);
        let made = book_start::create_book(&d.dir, &d.project, &home, &documentation);
        d.offer_link = made.is_ok() && book_start::front_leads_here(&d.dir).is_ok_and(|leads| !leads);
        made
    }

    pub fn docs_create_book(&mut self, tx: &mut Tx) {
        if self.docs_keep_draft() {
            let made = self.docs_make_book();
            self.docs_created(made, tx);
        }
    }

    pub fn docs_link_front(&mut self) {
        let words = self.tr("Documentation").to_owned();
        let d = docs(self);
        match book_start::link_front(&d.dir, &words) {
            Ok(()) => d.offer_link = false,
            Err(error) => d.error = Some(error.to_string()),
        }
    }

    pub fn docs_create_here(&mut self, tx: &mut Tx) {
        if docs(self).page() == Some(book::HOME) {
            self.docs_create_book(tx);
            return;
        }
        let d = docs(self);
        let made = match &d.at {
            At::Draft(title) => {
                let made = book::create_draft(&d.dir, title);
                self.docs_made(made, tx);
                return;
            }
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

    pub fn docs_move_open(&mut self, shift: Shift) {
        if let Some(chapter) = docs(self).chapter().cloned() {
            self.docs_move(&chapter, shift);
        }
    }

    pub fn docs_move(&mut self, chapter: &Chapter, shift: Shift) {
        if docs(self).review.is_none() && self.docs_keep_draft() {
            let moved = book_reorder::move_chapter(&docs(self).dir, chapter, shift);
            docs(self).reordered(moved);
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
        if !self.docs_keep_draft() {
            return;
        }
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
        self.docs_made(made, tx);
    }

    pub fn docs_can_rename(&self) -> bool {
        self.docs.as_ref().is_some_and(|d| d.review.is_none() && d.draft.is_none() && d.text.is_some() && d.page().is_some_and(book::is_inner))
    }

    pub fn docs_begin_rename(&mut self, tx: &mut Tx) {
        if !self.docs_can_rename() {
            return;
        }
        let d = docs(self);
        let title = d.page().map(|page| d.title_of(page)).unwrap_or_default();
        let mut edit = TextEdit::new(title.clone());
        edit.set_selection(0, title.len());
        d.renaming = Some(Naming { parent: None, edit, error: None });
        tx.focus_when_shown(RENAME, true);
    }

    pub fn docs_cancel_rename(&mut self) {
        docs(self).renaming = None;
    }

    pub fn docs_commit_rename(&mut self, tx: &mut Tx) {
        let unnamed = self.tr("Give the page a name.").to_owned();
        let d = docs(self);
        let (Some(page), Some(naming)) = (d.page().map(str::to_owned), d.renaming.as_mut()) else { return };
        let title = naming.edit.text.trim().to_owned();
        if title.is_empty() {
            naming.error = Some(unnamed);
            return;
        }
        if title == d.title_of(&page) {
            d.renaming = None;
            return;
        }
        match kelvin_engine::project::book_rename::rename_page(&d.dir, &page, &title) {
            Ok(moves) => {
                d.follow(&moves);
                d.renaming = None;
                d.reload_book();
                d.load();
                tx.focus_when_shown("docs-rename", true);
            }
            Err(error) => {
                if let Some(naming) = d.renaming.as_mut() {
                    naming.error = Some(error.to_string());
                }
            }
        }
    }
}
