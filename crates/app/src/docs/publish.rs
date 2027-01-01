use std::path::PathBuf;

use kelvin_engine::project::book_publish::{self, ACCENTS, Accent, Faces, Format, Labels, Print, PublishError, Shelf, Split, Volume};
use kelvin_engine::settings::color4d::Color4d;
use rune::{Cursor, El, FileDialogOptions, FileDialogResult, TextEdit, Tx, col, row, text};
use rune_kit::{Checkbox, TextInput};

use super::agent::counted;
use super::docs;
use crate::shell::State;
use crate::shell::chrome::{Weight, button};
use crate::shell::confirm::{self, Dialog, Reply};
use crate::shell::dialog_shell::{self, Body, Footer, Primary, Spec, Width};
use crate::shell::feedback::Kind;
use crate::shell::inspector::color::swatch;
use crate::shell::palette::form::chip;
use crate::shell::palette::form_export;
use crate::shell::parts;
use crate::theme::{radius, space, step, text as ty};

const FACES: Faces = Faces {
    text: include_bytes!("../../assets/fonts/Inter-Regular.ttf"),
    strong: include_bytes!("../../assets/fonts/Inter-SemiBold.ttf"),
    mono: include_bytes!("../../assets/fonts/IBMPlexMono-Regular.ttf"),
};
const TITLE: &str = "Publish the pages";
const WIDTH: f32 = 560.0;
const LINKS_SHOWN: usize = 4;
const COLOR_W: f32 = 104.0;
const SWATCH: f32 = 20.0;

pub struct Publishing {
    shelf: Shelf,
    chosen: Vec<bool>,
    format: Format,
    split: Split,
    accent: TextEdit,
    volumes: Vec<Volume>,
    left_out: Vec<(String, String)>,
}

impl Publishing {
    fn of(shelf: Shelf, only: Option<usize>, accent: Accent) -> Publishing {
        let chosen = (0..shelf.sections.len()).map(|at| only.is_none_or(|only| only == at)).collect();
        let mut made = Publishing { shelf, chosen, format: Format::Pdf, split: Split::Together, accent: TextEdit::new(accent.hex()), volumes: Vec::new(), left_out: Vec::new() };
        made.changed();
        made
    }

    fn changed(&mut self) {
        self.volumes = self.shelf.volumes(&self.chosen, self.split, self.format);
        self.left_out = self.shelf.left_out(&self.volumes);
    }

    fn count(&self) -> usize {
        self.chosen.iter().filter(|chosen| **chosen).count()
    }
}

fn change(s: &mut State, edit: impl FnOnce(&mut Publishing)) {
    if let Some(open) = docs(s).publishing.as_mut() {
        edit(open);
        open.changed();
    }
}

pub(super) fn open_button(s: &State) -> El {
    button(&s.theme.kit, "docs-publish", s.tr("Publish"), Weight::Secondary).help(s.tr("Write the pages as a website or a PDF")).on_press(|s: &mut State| s.docs_open_publish(None))
}

pub fn is_open(s: &State) -> bool {
    s.docs.as_ref().is_some_and(|d| d.publishing.is_some())
}

fn choice<T: PartialEq + Copy + 'static>(s: &State, label: &str, now: T, choices: [(&str, &str, T); 2], pick: fn(&mut Publishing, T)) -> El {
    let c = &s.theme.c;
    let chips = choices.map(|(key, words, value)| chip(format!("docs-publish-{key}"), s.tr(words).to_owned(), value == now, c).on_press(move |s: &mut State| change(s, |open| pick(open, value))));
    col().gap(step::S1H).child(parts::section_heading(c, s.tr(label))).child(row().role("radiogroup").label(s.tr(label)).gap(step::S1H).children(chips))
}

fn sections(s: &State, open: &Publishing) -> El {
    let c = &s.theme.c;
    let k = &s.theme.kit;
    let all = |key: &str, words: &str, on: bool| button(k, format!("docs-publish-{key}"), s.tr(words), Weight::Secondary).on_press(move |s: &mut State| change(s, |open| open.chosen.fill(on)));
    let count = text(s.tr_with("%s of %s", &[&open.count().to_string(), &open.chosen.len().to_string()])).font(ty::LABEL).color(c.ink);
    let rows = open.shelf.sections.iter().zip(&open.chosen).enumerate().map(|(at, (section, chosen))| {
        let name = section.number.as_ref().map_or_else(|| section.title.clone(), |number| format!("{number} {}", section.title));
        let check = Checkbox::new(*chosen).label(name).on_toggle(move |s: &mut State| change(s, |open| open.chosen[at] ^= true)).build(k).key(format!("docs-publish-section-{at}"));
        row().h(space::ROW_H).gap(step::S2).items_center().child(row().grow(1.0).min_w(0.0).child(check)).child(text(counted(section.pages, "page", "pages")).font(ty::LABEL).color(c.ink_muted))
    });
    col().gap(step::S1H)
        .child(parts::section_heading(c, s.tr("Sections")))
        .child(row().gap(step::S1H).items_center().child(all("all", "All", true)).child(all("none", "None", false)).child(rune::spacer()).child(count))
        .child(col().role("group").label(s.tr("Sections")).children(rows))
}

fn accent_row(s: &State, open: &Publishing) -> El {
    let c = &s.theme.c;
    let now = Accent::parse(&open.accent.text);
    let swatches = ACCENTS.into_iter().map(|(name, accent)| {
        let [red, green, blue] = accent.0.map(i32::from);
        let on = now == Some(accent);
        row().key(format!("docs-publish-accent-{name}")).role("radio").checked(on).label(s.tr(name)).help(s.tr(name)).size(space::FIELD_H, space::FIELD_H).center().radius(radius::ROW)
            .border(1.0, if on { c.ink } else { c.raised }).hover(c.hover).press(c.pressed).cursor(Cursor::Pointer).focusable(true)
            .child(swatch(&Color4d::css_rgba(red, green, blue, 1.0), SWATCH, c))
            .on_press(move |s: &mut State| change(s, |open| open.accent = TextEdit::new(accent.hex())))
    });
    let field = TextInput::new(&open.accent).width(Some(COLOR_W)).label(s.tr("Accent color")).text_style(ty::MONO).height(space::FIELD_H).invalid(now.is_none())
        .on_edit(|s: &mut State| &mut docs(s).publishing.as_mut().expect("the publish dialog is open").accent)
        .build(&s.theme.kit).key("docs-publish-accent");
    col().gap(step::S1H)
        .child(parts::section_heading(c, s.tr("Accent color")))
        .child(row().gap(step::S1).items_center().child(row().role("radiogroup").label(s.tr("Accent color")).gap(step::S1).children(swatches)).child(rune::spacer()).child(field))
}

fn left_out(s: &State, open: &Publishing) -> Option<El> {
    let c = &s.theme.c;
    if open.left_out.is_empty() {
        return None;
    }
    let line = |words: String| text(words).font(ty::LABEL).color(c.ink_muted).wrap();
    let more = open.left_out.len().saturating_sub(LINKS_SHOWN);
    Some(
        col().key("docs-publish-links").role("status").gap(step::S1).px(step::S3).py(step::S2).radius(radius::ROW).fill(c.well)
            .child(text(s.tr("Some links lead to pages that are left out")).font(ty::LABEL_STRONG).color(c.warning).wrap())
            .children(open.left_out.iter().take(LINKS_SHOWN).map(|(from, to)| line(format!("{from} \u{2192} {to}"))))
            .children((more > 0).then(|| line(s.tr_with("and %s more", &[&more.to_string()]))))
            .child(line(s.tr("They become plain text in the file.").to_owned())),
    )
}

pub fn view(s: &State, window: [f32; 2]) -> Option<El> {
    let open = s.docs.as_ref()?.publishing.as_ref()?;
    let format = choice(s, "Format", open.format, [("pdf", "PDF", Format::Pdf), ("html", "Website", Format::Html)], |open, format| open.format = format);
    let files = (open.count() > 1).then(|| choice(s, "Files", open.split, [("together", "All in one", Split::Together), ("apart", "One for each section", Split::Apart)], |open, split| open.split = split));
    let content = col().w_full().padding(space::DIALOG_PAD).gap(step::S3).child(format).child(sections(s, open)).children(files).child(accent_row(s, open)).children(left_out(s, open));
    let (key, label) = ("docs-publish-ok".to_owned(), s.tr("Publish...").to_owned());
    let missing = if open.volumes.is_empty() { Some("Choose a section.") } else { Accent::parse(&open.accent.text).is_none().then_some("Write the color as #2E7D4F.") };
    let primary = if let Some(reason) = missing { Primary::Blocked { key, label, reason: s.tr(reason).to_owned() } } else { Primary::Built(button(&s.theme.kit, key, &label, Weight::Primary).default_button().on_press_tx(|s: &mut State, tx| s.docs_publish(tx))) };
    let summary = match open.volumes.as_slice() {
        [] => None,
        [only] => Some(only.file_name(open.format)),
        many if open.format == Format::Pdf => Some(s.tr_with("%s files", &[&many.len().to_string()])),
        many => Some(s.tr_with("%s websites", &[&many.len().to_string()])),
    };
    let spec = Spec { key: "docs-publish-dialog", scrim: "docs-publish-scrim", content: "docs-publish-content", width: Width::Fixed(WIDTH), ..crate::dialogs::sheet_spec(s.tr("Publish"), State::docs_close_publish) };
    let footer = Footer::Actions { summary, error: false, extra: Vec::new(), cancel: Some(("Cancel", State::docs_close_publish)), primary };
    Some(dialog_shell::dialog(s, window, spec, Body::Scroll(content), footer))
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

    pub fn docs_open_publish(&mut self, entry: Option<usize>) {
        if !self.docs_keep_draft() {
            return;
        }
        let home = self.tr("Home").to_owned();
        let d = docs(self);
        d.load();
        match Shelf::read(&d.dir, &d.project, &home).and_then(|shelf| Ok((shelf, Accent::remembered(&d.dir)?))) {
            Ok((shelf, accent)) => {
                let only = entry.and_then(|entry| shelf.section_of(entry));
                let open = Publishing::of(shelf, only, accent);
                if open.volumes.is_empty() {
                    self.say(Kind::Refusal { near: None }, TITLE, PublishError::NoPages.to_string());
                } else {
                    d.publishing = Some(open);
                }
            }
            Err(error) => self.say(Kind::Refusal { near: None }, TITLE, error.to_string()),
        }
    }

    pub fn docs_close_publish(&mut self) {
        if let Some(d) = self.docs.as_mut() {
            d.publishing = None;
        }
    }

    fn docs_publish(&mut self, tx: &mut Tx) {
        let d = docs(self);
        let Some(open) = d.publishing.as_ref() else { return };
        let (format, volumes, Some(accent)) = (open.format, open.volumes.clone(), Accent::parse(&open.accent.text)) else { return };
        let options = FileDialogOptions { directory: Some(d.dir.clone()), ..FileDialogOptions::default() };
        match volumes.as_slice() {
            [only] if format == Format::Pdf => {
                let options = FileDialogOptions { title: self.tr("Save the pages as a PDF").into(), file_name: Some(only.file_name(format)), ..options }.filter("PDF", &["pdf"]);
                tx.save_file(options, move |s: &mut State, result: FileDialogResult, _| s.docs_publish_chosen(result, |s, path| s.docs_publish_to(format, accent, volumes.into_iter().map(|volume| (volume, path.clone())).collect())));
            }
            _ => {
                let title = if format == Format::Pdf { "Choose the folder for the PDF files" } else { "Choose the folder for the website" };
                let options = FileDialogOptions { title: self.tr(title).into(), ..options };
                tx.open_folder(options, move |s: &mut State, result: FileDialogResult, _| s.docs_publish_chosen(result, |s, folder| s.docs_publish_into(format, accent, volumes, folder)));
            }
        }
    }

    fn docs_publish_chosen(&mut self, result: FileDialogResult, then: impl FnOnce(&mut State, PathBuf)) {
        match result {
            Ok(Some(path)) => {
                self.docs_close_publish();
                then(self, path);
            }
            Ok(None) => {}
            Err(error) => self.say(Kind::Refusal { near: None }, TITLE, error.to_string()),
        }
    }

    pub(super) fn docs_publish_into(&mut self, format: Format, accent: Accent, volumes: Vec<Volume>, folder: PathBuf) {
        let whole_site = |volume: &Volume| if volume.section.is_none() { book_publish::site_folder(&folder, &volume.file_name(format)) } else { Ok(folder.join(volume.file_name(format))) };
        let targets: Result<Vec<PathBuf>, PublishError> = volumes.iter().map(|volume| if format == Format::Html { whole_site(volume) } else { Ok(folder.join(volume.file_name(format))) }).collect();
        let targets = match targets {
            Ok(targets) => targets,
            Err(error) => return self.say(Kind::Refusal { near: None }, TITLE, error.to_string()),
        };
        let covered: Vec<String> = volumes.iter().zip(&targets).filter(|(_, target)| format == Format::Pdf && target.exists()).map(|(volume, _)| volume.section.clone().unwrap_or_else(|| volume.file_name(format))).collect();
        let work: Vec<(Volume, PathBuf)> = volumes.into_iter().zip(targets).collect();
        if covered.is_empty() {
            return self.docs_publish_to(format, accent, work);
        }
        let title = self.tr_with("Replace %s?", &[&counted(covered.len(), "file", "files")]);
        let place = folder.file_name().unwrap_or(folder.as_os_str()).to_string_lossy();
        let words = self.tr_with("The folder %s already has the PDF of: %s.", &[&place, &covered.join(", ")]);
        let dialog = Dialog::new(&title, &words, move |s: &mut State, answer| {
            if answer.reply == Reply::Yes {
                s.docs_publish_to(format, accent, work);
            }
        });
        confirm::show(self, dialog.buttons(&[(Reply::Yes, "Replace"), (Reply::Cancel, "Cancel")], Some(Reply::Cancel)).destructive(Reply::Yes));
    }

    fn docs_publish_to(&mut self, format: Format, accent: Accent, work: Vec<(Volume, PathBuf)>) {
        let (labels, details) = (self.docs_labels(), self.docs_details());
        let (Some(d), Some((_, first))) = (self.docs.as_ref(), work.first()) else { return };
        let (dir, claimed, count) = (d.dir.clone(), first.clone(), work.len());
        let shown = if count == 1 { first.clone() } else { first.parent().unwrap_or(first).to_path_buf() };
        let run = move || {
            let painter = super::diagrams::Painter::default();
            let print = Print { labels: &labels, draw: &|source| painter.draw(source), faces: FACES, details: &details, accent };
            accent.remember(&dir)?;
            work.iter().try_fold(0, |pages, (volume, to)| book_publish::publish(&dir, volume, &print, format, to).map(|outcome| pages + outcome.pages))
        };
        let then = move |s: &mut State, done: Result<usize, PublishError>| match done {
            Ok(pages) => {
                let place = shown.file_name().unwrap_or(shown.as_os_str()).to_string_lossy().into_owned();
                let detail = if count == 1 { s.tr_with("%s pages in %s", &[&pages.to_string(), &place]) } else { s.tr_with(if format == Format::Pdf { "%s files in %s" } else { "%s websites in %s" }, &[&count.to_string(), &place]) };
                let title = s.tr("Pages published").to_owned();
                s.say(Kind::Info, title, detail);
            }
            Err(error) => s.say(Kind::Refusal { near: None }, TITLE, error.to_string()),
        };
        if let Err(refusal) = form_export::off_the_frame(self, TITLE, claimed, run, then) {
            self.say(Kind::Refusal { near: None }, TITLE, refusal);
        }
    }
}

pub mod scenes {
    use super::*;

    fn published(s: &mut State, format: Format, split: Split, folder: &str) {
        s.open_docs();
        if s.docs.is_none() {
            return;
        }
        s.docs_open_publish(None);
        let d = docs(s);
        let Some(mut open) = d.publishing.take() else { return };
        (open.format, open.split) = (format, split);
        open.changed();
        let folder = d.dir.join(folder);
        let Some(accent) = Accent::parse(&open.accent.text) else { return };
        s.docs_publish_into(format, accent, open.volumes, folder);
    }

    pub fn site(s: &mut State) {
        published(s, Format::Html, Split::Together, "site");
    }

    pub fn pdf(s: &mut State) {
        published(s, Format::Pdf, Split::Together, "pdf");
    }

    pub fn apart(s: &mut State) {
        published(s, Format::Pdf, Split::Apart, "pdf");
    }

    pub fn sites(s: &mut State) {
        published(s, Format::Html, Split::Apart, "sites");
    }

    pub fn dialog(s: &mut State) {
        s.open_docs();
        if s.docs.is_some() {
            s.docs_open_publish(None);
        }
    }
}
