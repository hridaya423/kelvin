use kelvin_engine::project::start_wizard::{LibrariesMode, source_name};
use rune::{Cursor, El, ScrollSpec, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, RadioGroup, RadioItem, TextInput};

use super::{Page, StartWizard, TITLE};
use crate::project_manager::welcome::home_relative;
use crate::shell::State;
use crate::theme::{Appearance, Colors, motion, radius, space, text as ty};

const WIDTH: f32 = 640.0;
const HEIGHT: f32 = 600.0;
const HEADER_H: f32 = space::DIALOG_HEADER_H;
const FOOTER_H: f32 = space::DIALOG_FOOTER_H;
const FIELD_H: f32 = 32.0;

fn paragraph(c: &Colors, value: impl Into<String>) -> El {
    text(value.into()).font(ty::BODY).color(c.ink_muted).wrap()
}

fn heading(c: &Colors, value: &str) -> El {
    text(value.to_owned()).font(ty::BODY_STRONG).color(c.ink)
}

fn page_title(page: Page) -> &'static str {
    match page {
        Page::Welcome => "Welcome",
        Page::Settings => "Configuration",
        Page::Libraries => "Libraries",
        Page::Privacy => "Updates & Privacy",
    }
}

fn step_summary(page: Page) -> &'static str {
    match page {
        Page::Welcome => "",
        Page::Settings => "Bring in your settings from KiCad, or start with the defaults.",
        Page::Libraries => "Choose how Kelvin creates the global symbol and footprint library tables.",
        Page::Privacy => "Decide whether Kelvin checks for updates of itself and of packages. Kelvin sends no usage data.",
    }
}

fn step_row(c: &Colors, number: usize, page: Page) -> El {
    let badge = el().w(24.0).h(24.0).radius(radius::FULL).fill(c.active).center().child(text(number.to_string()).font(ty::LABEL).color(c.ink));
    row().gap(12.0)
        .items_center()
        .child(badge)
        .child(col().gap(2.0).grow(1.0).min_w(0.0).child(text(page_title(page)).font(ty::BODY_STRONG).color(c.ink)).child(text(step_summary(page)).font(ty::LABEL).color(c.ink_muted).wrap()))
}

const SWATCH_H: f32 = 84.0;

fn appearance_tile(c: &Colors, appearance: Appearance) -> El {
    let look = appearance.colors();
    let on = c.appearance == appearance;
    let line = |w: f32, ink: rune::Color| el().w(w).h(3.0).radius(radius::MARK).fill(ink);
    let panel = col().gap(6.0).w(64.0).px(8.0).py(8.0).radius(radius::TIP).fill(look.raised).border(0.5, look.edge).child(line(32.0, look.ink)).child(line(44.0, look.ink_muted.alpha(0.5))).child(line(24.0, look.ink_muted.alpha(0.5)));
    let trace = col().gap(7.0).grow(1.0).min_w(0.0).items_end().child(line(72.0, look.wire)).child(line(48.0, look.bus)).child(el().size(6.0, 6.0).radius(radius::FULL).fill(look.accent));
    let swatch = row().h(SWATCH_H).px(12.0).py(12.0).gap(12.0).items_center().radius(radius::ROW).fill(look.ground).border(0.5, c.edge).child(panel).child(trace);
    col().key(format!("wizard-appearance-{}", appearance.name()))
        .grow(1.0)
        .min_w(0.0)
        .gap(8.0)
        .px(radius::INSET).py(radius::INSET)
        .radius(radius::PANEL)
        .fill(if on { c.active } else { rune::Color::TRANSPARENT })
        .hover(c.hover)
        .press(c.pressed)
        .press_scale(motion::PRESS_SCALE)
        .cursor(Cursor::Pointer)
        .role("radio")
        .label(format!("{} appearance", appearance.name()))
        .checked(on)
        .focus_ring(2.0, 2.0, c.accent)
        .motion(motion::FAST)
        .on_press(move |s: &mut State| s.set_appearance_of_app(appearance))
        .child(swatch)
        .child(row().px(4.0).pb(4.0).gap(6.0).items_center().child(text(appearance.name()).font(if on { ty::BODY_STRONG } else { ty::BODY }).color(c.ink)))
}

fn welcome(p: &StartWizard, c: &Colors) -> El {
    let steps = p.pages.iter().skip(1).enumerate().map(|(at, page)| step_row(c, at + 1, *page));
    col().gap(16.0)
        .child(text("Welcome to Kelvin").font(ty::QUERY).color(c.ink))
        .child(paragraph(c, "A few choices set Kelvin up for you. You can change each of them later in Preferences."))
        .child(el().h(0.5).fill(c.rule))
        .child(heading(c, "Appearance"))
        .child(row().role("radiogroup").label("Appearance").gap(8.0).children(Appearance::ALL.into_iter().map(|appearance| appearance_tile(c, appearance))))
        .child(el().h(0.5).fill(c.rule))
        .child(heading(c, "What happens next"))
        .child(col().gap(14.0).children(steps))
}

fn found_rows(p: &StartWizard, c: &Colors) -> Vec<El> {
    p.found
        .iter()
        .enumerate()
        .map(|(at, path)| {
            let shown = path.to_string_lossy().into_owned();
            let place = home_relative(path);
            let name = source_name(path);
            let current = p.import_settings && p.path.text.trim() == shown;
            row().key(format!("wizard-found-{at}"))
                .h(space::ROW_H)
                .px(space::ROW_PAD)
                .items_center()
                .radius(radius::ROW)
                .fill(if current { c.active } else { c.raised })
                .hover(c.hover)
                .press(c.pressed)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(format!("Bring in settings from {name}"))
                .motion(motion::FAST)
                .on_press(move |s: &mut State| s.start_wizard_use_found(at))
                .gap(12.0)
                .child(text(name).font(ty::LABEL_STRONG).color(c.ink))
                .child(text(place).font(ty::LABEL).color(c.ink_muted).truncate_head().grow(1.0).min_w(0.0))
        })
        .collect()
}

fn settings(p: &StartWizard, c: &Colors) -> El {
    let import = RadioGroup::new()
        .item(RadioItem::new(p.previous_version_label(), p.import_settings).on_select(|s: &mut State| s.start_wizard_import(true)))
        .build(&p.kit);
    let defaults = RadioGroup::new().item(RadioItem::new("Start with default settings", !p.import_settings).on_select(|s: &mut State| s.start_wizard_import(false))).build(&p.kit);
    let path = TextInput::new(&p.path)
        .width(None)
        .label("Settings path")
        .text_style(ty::LABEL)
        .height(FIELD_H)
        .invalid(p.import_settings && !p.path_is_valid())
        .disabled(!p.import_settings)
        .on_edit(|s: &mut State| super::path_edit(s))
        .build(&p.kit)
        .key("wizard-path");
    let browse = Button::new("Browse…").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).disabled(!p.import_settings).on_press_tx(|s: &mut State, tx| s.start_wizard_browse(tx)).build(&p.kit).key("wizard-browse");
    let error = (p.import_settings && !p.path_is_valid()).then(|| text("This folder holds no KiCad or Kelvin settings.").font(ty::LABEL).color(c.error));
    let listed = p.source().is_some();
    let place = match p.source() {
        Some(path) if p.found.len() == 1 => Some(text(home_relative(path)).font(ty::LABEL).color(c.ink_muted).truncate_head()),
        _ => None,
    };
    let other = Button::new("Choose Another Folder…").variant(ButtonVariant::Ghost).control_size(ControlSize::Regular).on_press_tx(|s: &mut State, tx| s.start_wizard_browse(tx)).build(&p.kit).key("wizard-other");
    col().gap(12.0)
        .child(heading(c, if p.offers_kicad() { "Bring in your KiCad settings?" } else { "How would you like to configure Kelvin?" }))
        .child(paragraph(c, "Kelvin keeps its settings in its own folder. It copies your preferences, colour themes and library tables there. The folder that you bring them in from stays as it is."))
        .child(import)
        .child(
            col().gap(8.0)
                .pl(24.0)
                .children(place)
                .children((p.found.len() > 1).then(|| col().gap(2.0).children(found_rows(p, c))))
                .children((!listed).then(|| row().gap(8.0).items_center().child(el().grow(1.0).min_w(0.0).child(path)).child(browse)))
                .children(error)
                .children(listed.then(|| row().child(other))),
        )
        .child(defaults)
}

fn import_note(p: &StartWizard) -> &'static str {
    match (p.has(Page::Settings), p.import_settings) {
        (false, _) => "Off: no previous version of Kelvin was found, so there are no tables to import.",
        (true, false) => "Off: on the previous page, choose to bring in settings to import their tables.",
        (true, true) => "Tables that cannot be imported are created with the built-in libraries.",
    }
}

fn libraries(p: &StartWizard, c: &Colors) -> El {
    let mode = |mode: LibrariesMode| move |s: &mut State| s.start_wizard_libraries(mode);
    let choice = RadioGroup::new()
        .item(RadioItem::new("Start with the built-in libraries", p.libraries_mode == LibrariesMode::UseDefaults).on_select(mode(LibrariesMode::UseDefaults)))
        .item(RadioItem::new("Start with no libraries", p.libraries_mode == LibrariesMode::CreateBlank).on_select(mode(LibrariesMode::CreateBlank)))
        .item(
            RadioItem::new("Import the tables of the settings that you bring in", p.libraries_mode == LibrariesMode::Import)
                .description(import_note(p))
                .disabled(!p.can_import_libraries())
                .on_select(mode(LibrariesMode::Import)),
        )
        .build(&p.kit);
    let migrate = (p.libraries_mode == LibrariesMode::Import).then(|| {
        row().pl(24.0).child(Checkbox::new(p.migrate_built_in).label("Migrate built-in libraries to the latest version (recommended)").on_toggle(|s: &mut State| s.start_wizard_toggle_migrate()).build(&p.kit).key("wizard-migrate"))
    });
    let tables = p.table_names().into_iter().map(|name| text(format!("\u{2022} {name}")).font(ty::LABEL).color(c.ink));
    let warning = p.stock_tables_missing().then(|| {
        paragraph(c, "The built-in library tables could not be found in the expected location. This usually means that Kelvin was installed without the libraries. You can continue, but you must install the libraries separately to use them.")
            .color(c.error)
    });
    col().gap(12.0)
        .child(paragraph(c, "Kelvin uses a large set of symbol and footprint libraries. You can also create your own libraries and install third-party ones from the Plugin and Content Manager."))
        .child(paragraph(c, "Library tables are the configuration files that list the libraries to load. Global libraries are available in every project."))
        .child(heading(c, "These global library tables must be created:"))
        .child(col().gap(2.0).pl(8.0).children(tables))
        .child(heading(c, "How would you like Kelvin to create them?"))
        .child(choice)
        .children(migrate)
        .children(warning)
}

fn privacy(p: &StartWizard, c: &Colors) -> El {
    col().gap(12.0)
        .child(heading(c, "Updates"))
        .child(paragraph(c, "Allow connections to the Internet to check for updated versions of Kelvin and of the packages installed through the Plugin and Content Manager?"))
        .child(Checkbox::new(p.kelvin_updates).label("Check for Kelvin updates on startup").on_toggle(|s: &mut State| s.start_wizard_toggle_kelvin_updates()).build(&p.kit).key("wizard-kelvin-updates"))
        .child(Checkbox::new(p.package_updates).label("Check for package updates on startup").on_toggle(|s: &mut State| s.start_wizard_toggle_package_updates()).build(&p.kit).key("wizard-package-updates"))
}

fn question(s: &State, p: &StartWizard) -> El {
    let c = &s.theme.c;
    let sheet = col()
        .key("start-wizard-question")
        .w(440.0)
        .px(24.0)
        .py(24.0)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .role("dialog")
        .label("Cancel the setup?")
        .child(asking(p, c));
    el().key("start-wizard-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.start_wizard_keep_going();
        })
        .center()
        .child(sheet)
}

fn asking(p: &StartWizard, c: &Colors) -> El {
    col().gap(16.0)
        .child(heading(c, "Cancel the setup?"))
        .child(paragraph(c, "If you cancel the setup, Kelvin chooses default settings for you."))
        .child(
            row().gap(8.0)
                .child(Button::new("Keep going").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.start_wizard_keep_going()).build(&p.kit).key("wizard-keep-going"))
                .child(Button::new("Use default settings").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.start_wizard_cancel()).build(&p.kit).key("wizard-use-defaults")),
        )
}

fn footer(p: &StartWizard, c: &Colors) -> El {
    let back = (p.at > 0).then(|| Button::new("Back").variant(ButtonVariant::Neutral).disabled(p.asking_cancel).on_press(|s: &mut State| s.start_wizard_back()).build(&p.kit).key("wizard-back"));
    let go = if p.last() {
        Button::new("Finish").variant(ButtonVariant::Submit).disabled(!p.can_go_on() || p.asking_cancel).on_press(|s: &mut State| s.start_wizard_finish()).build(&p.kit).key("wizard-finish")
    } else {
        Button::new("Next").variant(ButtonVariant::Submit).disabled(!p.can_go_on() || p.asking_cancel).on_press(|s: &mut State| s.start_wizard_next()).build(&p.kit).key("wizard-next")
    };
    let cancel = Button::new("Cancel").variant(ButtonVariant::Neutral).disabled(p.asking_cancel).on_press(|s: &mut State| s.start_wizard_ask_cancel()).build(&p.kit).key("wizard-cancel");
    row().h(FOOTER_H).px(16.0).gap(8.0).items_center().border_sides([0.5, 0.0, 0.0, 0.0], c.rule).child(cancel).child(spacer()).children(back).child(go)
}

pub fn view(s: &State, p: &StartWizard, window: [f32; 2]) -> El {
    if p.asking_cancel {
        return question(s, p);
    }
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let page = p.page();
    let step = p.step().map(|(at, of)| text(format!("Step {at} of {of}")).font(ty::LABEL).color(c.ink_muted));
    let title = row().h(HEADER_H).px(16.0).gap(12.0).items_center().child(text(format!("{TITLE}: {}", page_title(page))).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).children(step);
    let content = match page {
        Page::Welcome => welcome(p, c),
        Page::Settings => settings(p, c),
        Page::Libraries => libraries(p, c),
        Page::Privacy => privacy(p, c),
    };
    let sheet = col()
        .key("start-wizard")
        .w(w)
        .h(h)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(TITLE)
        .child(title)
        .child(col().key("wizard-body").grow(1.0).min_h(0.0).border_sides([0.5, 0.0, 0.0, 0.0], c.rule).scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(24.0).child(col().px(24.0).py(24.0).child(content)))
        .child(footer(p, c));
    el().key("start-wizard-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.start_wizard_ask_cancel();
        })
        .center()
        .child(sheet)
}
