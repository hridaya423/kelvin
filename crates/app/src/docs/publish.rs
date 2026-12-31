use std::path::PathBuf;

use kelvin_engine::project::book_publish::{self, Faces, Format, Labels, Print};
use rune::{El, FileDialogOptions, FileDialogResult, Tx};
use rune_kit::{Menu, MenuItem};

use super::docs;
use crate::shell::chrome::{Weight, button};
use crate::shell::feedback::Kind;
use crate::shell::palette::form_export;
use crate::shell::State;

const FACES: Faces = Faces {
    text: include_bytes!("../../assets/fonts/Inter-Regular.ttf"),
    strong: include_bytes!("../../assets/fonts/Inter-SemiBold.ttf"),
    mono: include_bytes!("../../assets/fonts/IBMPlexMono-Regular.ttf"),
};
const TITLE: &str = "Publish the pages";

pub(super) fn button_with_menu(s: &State, open: bool, layer: &mut Vec<El>) -> El {
    let item = |words: &str, format: Format| {
        MenuItem::new(words).on_select_tx(move |s: &mut State, tx| {
            docs(s).publishing = false;
            s.docs_publish(format, tx);
        })
    };
    let trigger = button(&s.theme.kit, "docs-publish", s.tr("Publish"), Weight::Secondary).help(s.tr("Write the pages as a website or a PDF")).on_press(|s: &mut State| docs(s).publishing ^= true);
    Menu::new("docs-publish-menu")
        .item(item(s.tr("Website (HTML)\u{2026}"), Format::Html))
        .item(item(s.tr("PDF\u{2026}"), Format::Pdf))
        .trigger(trigger)
        .open(open)
        .on_close(|s: &mut State| docs(s).publishing = false)
        .build(&s.theme.kit, layer)
}

impl State {
    fn docs_labels(&self) -> Labels {
        let words = |text: &str| self.tr(text).to_owned();
        Labels { home: words("Home"), unlisted: words("Not in the index"), contents: words("Contents"), documentation: words("Documentation"), alerts: super::view::NOTICES.map(words) }
    }

    fn docs_details(&self) -> Vec<(String, String)> {
        let board = self.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).map(|(_, board)| &board.title_block).map(|block| [&block.revision, &block.date, &block.company]);
        let sheet = self.sheets.as_ref().and_then(|sheets| sheets.facts.first()).map(|facts| &facts.title_block).map(|block| [&block.revision, &block.date, &block.company]);
        ["Revision", "Date", "Company"].into_iter().enumerate().filter_map(|(at, name)| {
            let value = [board, sheet].into_iter().flatten().map(|block| block[at]).find(|value| !value.trim().is_empty())?;
            Some((self.tr(name).to_owned(), value.clone()))
        }).collect()
    }

    pub fn docs_publish(&mut self, format: Format, tx: &mut Tx) {
        if !self.docs_keep_draft() {
            return;
        }
        let d = docs(self);
        d.load();
        let project = d.project.clone();
        let options = FileDialogOptions { directory: Some(d.dir.clone()), ..FileDialogOptions::default() };
        match format {
            Format::Html => {
                let options = FileDialogOptions { title: self.tr("Choose the folder for the website").into(), ..options };
                tx.open_folder(options, move |s: &mut State, result: FileDialogResult, _| s.docs_publish_chosen(format, result));
            }
            Format::Pdf => {
                let options = FileDialogOptions { title: self.tr("Save the pages as a PDF").into(), file_name: Some(format!("{project}.pdf")), ..options }.filter("PDF", &["pdf"]);
                tx.save_file(options, move |s: &mut State, result: FileDialogResult, _| s.docs_publish_chosen(format, result));
            }
        }
    }

    fn docs_publish_chosen(&mut self, format: Format, result: FileDialogResult) {
        match result {
            Ok(Some(path)) => self.docs_publish_to(format, path),
            Ok(None) => {}
            Err(error) => self.say(Kind::Refusal { near: None }, TITLE, error.to_string()),
        }
    }

    pub fn docs_publish_to(&mut self, format: Format, chosen: PathBuf) {
        let (labels, details) = (self.docs_labels(), self.docs_details());
        let Some(d) = self.docs.as_ref() else { return };
        let (dir, project) = (d.dir.clone(), d.project.clone());
        let claimed = chosen.clone();
        let work = move || {
            let to = if format == Format::Html { book_publish::site_folder(&chosen, &format!("{project}-docs"))? } else { chosen };
            let painter = super::diagrams::Painter::default();
            book_publish::publish(&dir, &project, &Print { labels: &labels, draw: &|source| painter.draw(source), faces: FACES, details: &details }, format, &to).map(|outcome| (outcome, to))
        };
        let then = |s: &mut State, done: Result<(book_publish::Outcome, PathBuf), book_publish::PublishError>| match done {
            Ok((outcome, to)) => {
                let detail = s.tr_with("%s pages in %s", &[&outcome.pages.to_string(), &to.file_name().unwrap_or(to.as_os_str()).to_string_lossy()]);
                let title = s.tr("Pages published").to_owned();
                s.say(Kind::Info, title, detail);
            }
            Err(error) => s.say(Kind::Refusal { near: None }, TITLE, error.to_string()),
        };
        if let Err(refusal) = form_export::off_the_frame(self, TITLE, claimed, work, then) {
            self.say(Kind::Refusal { near: None }, TITLE, refusal);
        }
    }
}
