// Port of KiCad 10.0.8 kicad/pcm/dialogs/dialog_pcm_base.cpp, panel_packages_view_base.cpp, panel_package_base.cpp, dialog_pcm_progress_base.cpp and dialog_manage_repositories_base.cpp: the repository choice, the package lists, the details, the pending actions, the progress and the repositories in Kelvin's look.

use rune::{Color, Cursor, El, ScrollSpec, SurfaceFit, col, el, icon, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, Select, SelectAppearance, TextInput};

use super::manage::Manage;
use super::{Category, Kind, Pcm, Row, Step, TITLE};
use crate::shell::{State, icons};
use crate::shell::chrome::{caps, group_label};
use crate::theme::{Colors, motion, radius, space, text as ty};
use kelvin_engine::project::pcm::PackageState;

const WIDTH: f32 = 1180.0;
const HEIGHT: f32 = 760.0;
const HEADER_H: f32 = space::DIALOG_HEADER_H;
const TOOLBAR_H: f32 = 52.0;
const FOOTER_H: f32 = space::DIALOG_FOOTER_H;
const SIDE_W: f32 = 200.0;
const LIST_W: f32 = 380.0;
const ROW_H: f32 = 28.0;
const PACKAGE_H: f32 = 64.0;
const ICON: f32 = 40.0;

fn state_label(state: PackageState) -> &'static str {
    match state {
        PackageState::Available => "",
        PackageState::Unavailable => "Incompatible",
        PackageState::Installed => "Installed",
        PackageState::UpdateAvailable => "Update available",
        PackageState::PendingInstall => "Pending install",
        PackageState::PendingUninstall => "Pending uninstall",
        PackageState::PendingUpdate => "Pending update",
    }
}

fn size(bytes: Option<u64>) -> String {
    match bytes {
        None => "-".to_owned(),
        Some(b) if b >= 1024 * 1024 => format!("{:.1} MB", b as f64 / 1000.0 / 1000.0),
        Some(b) if b >= 1024 => format!("{} kB", b / 1000),
        Some(b) => format!("{b} B"),
    }
}

fn status_name(status: kelvin_engine::project::pcm_data::VersionStatus) -> &'static str {
    use kelvin_engine::project::pcm_data::VersionStatus::*;
    match status {
        Stable => "stable",
        Testing => "testing",
        Development => "development",
        Deprecated => "deprecated",
        Invalid => "invalid",
    }
}

fn categories(p: &Pcm, c: &Colors) -> El {
    let mut list = col().w(SIDE_W).border_sides([0.0, 0.5, 0.0, 0.0], c.rule).py(4.0);
    for (index, category) in Category::ALL.into_iter().enumerate() {
        if index == 0 {
            list = list.child(group_label(c, "Repository"));
        }
        if index == 5 {
            list = list.child(group_label(c, "This computer"));
        }
        let selected = p.category == category;
        let count = p.count(category);
        list = list.child(
            row().key(format!("pcm-category-{index}"))
                .h(ROW_H + 4.0)
                .mx(6.0)
                .px(10.0)
                .gap(8.0)
                .items_center()
                .radius(radius::ROW)
                .fill(if selected { c.accent_wash } else { c.accent_wash.alpha(0.0) })
                .hover(c.hover).press(c.pressed)
                .cursor(Cursor::Pointer)
                .role("tab")
                .label(category.label())
                .on_press_tx(move |s: &mut State, tx| {
            tx.instant();
            s.pcm_category(category);
        })
                .child(text(category.label()).font(if selected { ty::LABEL_STRONG } else { ty::LABEL }).color(c.ink).grow(1.0).min_w(0.0).truncate())
                .child(text(count.to_string()).font(ty::FIGURE).color(c.ink_muted)),
        );
    }
    list
}

fn package_row(p: &Pcm, c: &Colors, row_data: &Row, index: usize) -> El {
    let selected = p.selected.as_deref() == Some(row_data.package.identifier.as_str());
    let id = row_data.package.identifier.clone();
    let state = p.state_of(row_data);
    let label = state_label(state);
    let version = p.preferred_version(row_data).unwrap_or_default();
    let warn = matches!(state, PackageState::UpdateAvailable | PackageState::PendingInstall | PackageState::PendingUninstall | PackageState::PendingUpdate);
    let picture = match p.icon(&id) {
        Some(pixels) => el().key(format!("pcm-icon-{index}")).size(ICON, ICON).pixels_fit(pixels, SurfaceFit::Fit),
        None => el().size(ICON, ICON).center().child(icon(&icons::PACKAGE, 24.0).color(c.ink_muted)),
    };
    row().key(format!("pcm-package-{index}"))
        .h(PACKAGE_H)
        .mx(6.0)
        .px(10.0)
        .py(8.0)
        .gap(10.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if selected { c.accent_wash } else { c.accent_wash.alpha(0.0) })
        .hover(c.hover).press(c.pressed)
        .cursor(Cursor::Pointer)
        .role("option")
        .label(row_data.package.name.clone())
        .on_press({
            let id = id.clone();
            move |s: &mut State| s.pcm_select_package(&id)
        })
        .child(picture)
        .child(col().grow(1.0).min_w(0.0).gap(2.0).child(
            row().gap(8.0)
                .items_center()
                .child(text(row_data.package.name.clone()).font(ty::BODY_STRONG).color(c.ink).grow(1.0).min_w(0.0).truncate())
                .child(text(version).font(ty::FIGURE).color(c.ink_muted))
                .children((!label.is_empty()).then(|| text(label).font(ty::MICRO).color(if warn { c.warning } else { c.ink_muted }))),
        )
        .child(text(format!("{} \u{b7} {}", row_data.package.author.name, row_data.package.description)).font(ty::LABEL).color(c.ink_muted).truncate().min_w(0.0)))
}

fn list(p: &Pcm, c: &Colors) -> El {
    let rows = p.rows();
    let updatable = p.updatable().len();
    let mut body = col().key("pcm-list").grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(24.0).py(6.0);
    for (index, entry) in rows.iter().enumerate() {
        body = body.child(package_row(p, c, entry, index));
    }
    if rows.is_empty() {
        let message = if p.loading {
            "Reading the repository…"
        } else if p.category == Category::Pending {
            "No pending changes."
        } else if p.repositories.is_empty() && p.category != Category::Installed {
            "No repository is set. Choose Manage… to add one."
        } else {
            "No packages."
        };
        body = body.child(row().px(16.0).py(16.0).child(text(message).font(ty::LABEL).color(c.ink_muted).wrap()));
    }
    let update_all = Button::new(format!("Update All ({updatable})")).variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).disabled(updatable == 0).on_press(|s: &mut State| s.pcm_update_all()).build(&p.kit).key("pcm-update-all");
    let header = row().h(40.0).px(16.0).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.rule).child(text(p.category.label()).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).children((p.category != Category::Pending).then_some(update_all));
    col().w(LIST_W).border_sides([0.0, 0.5, 0.0, 0.0], c.rule).child(header).child(body)
}

fn fact(c: &Colors, name: &str, value: &str) -> El {
    let link = value.starts_with("http://") || value.starts_with("https://");
    let line = row().gap(8.0).min_h(18.0).child(text(format!("{name}:")).font(ty::LABEL).color(c.ink_muted).w(120.0).truncate());
    if link {
        let url = value.to_owned();
        line.child(text(value.to_owned()).font(ty::LABEL).color(c.accent).cursor(Cursor::Pointer).grow(1.0).min_w(0.0).truncate().on_press(move |_: &mut State| crate::project_manager::files::launch(std::path::Path::new(&url))))
    } else {
        line.child(text(value.to_owned()).font(ty::LABEL).color(c.ink).grow(1.0).min_w(0.0).wrap())
    }
}

fn versions(p: &Pcm, c: &Colors, entry: &Row) -> El {
    let selected = p.version.as_deref();
    let mut table = col().key("pcm-versions").gap(0.0).border(0.5, c.edge).radius(radius::ROW).clip_rounded(radius::ROW);
    let cell = |value: String, width: f32, ink, strong: bool| text(value).font(if strong { ty::LABEL_STRONG } else { ty::LABEL }).color(ink).w(width).truncate();
    table = table.child(row().h(ROW_H).px(10.0).gap(8.0).items_center().fill(c.well).child(cell("Version".into(), 90.0, c.ink_muted, false)).child(cell("Download".into(), 80.0, c.ink_muted, false)).child(cell("Install".into(), 80.0, c.ink_muted, false)).child(cell("Compatible".into(), 80.0, c.ink_muted, false)).child(cell("Status".into(), 90.0, c.ink_muted, false)));
    for (index, version) in entry.package.versions.iter().filter(|v| v.compatible || p.show_all_versions).enumerate() {
        let on = selected == Some(version.version.as_str());
        let current = entry.current == version.version;
        let number = version.version.clone();
        table = table.child(
            row().key(format!("pcm-version-{index}"))
                .h(ROW_H)
                .px(10.0)
                .gap(8.0)
                .items_center()
                .fill(if on { c.accent_wash } else { c.accent_wash.alpha(0.0) })
                .hover(c.hover).press(c.pressed)
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut State| s.pcm_select_version(&number))
                .child(cell(version.version.clone(), 90.0, c.ink, current))
                .child(cell(size(version.download_size), 80.0, c.ink, current))
                .child(cell(size(version.install_size), 80.0, c.ink, current))
                .child(cell(if version.compatible { "\u{2713}".into() } else { String::new() }, 80.0, c.ink, current))
                .child(cell(status_name(version.status).into(), 90.0, c.ink, current)),
        );
    }
    table
}

fn details(p: &Pcm, c: &Colors) -> El {
    let Some(entry) = p.selected_row() else {
        return col().grow(1.0).min_w(0.0).center().child(text("Select a package.").font(ty::LABEL).color(c.ink_muted));
    };
    let package = &entry.package;
    let mut info = col().gap(8.0).px(20.0).py(16.0).child(text(package.name.clone()).font(ty::BODY_STRONG).color(c.ink));
    info = info.child(text(package.description_full.clone()).font(ty::BODY).color(c.ink).wrap());
    info = info.child(text("Metadata").font(ty::LABEL_STRONG).color(c.ink));
    info = info.child(fact(c, "Package identifier", &package.identifier)).child(fact(c, "License", &package.license));
    if !package.tags.is_empty() {
        info = info.child(fact(c, "Tags", &package.tags.join(", ")));
    }
    info = info.child(fact(c, "Author", &package.author.name));
    for (name, value) in &package.author.contact {
        info = info.child(fact(c, &format!("  {name}"), value));
    }
    if let Some(maintainer) = &package.maintainer {
        info = info.child(fact(c, "Maintainer", &maintainer.name));
        for (name, value) in &maintainer.contact {
            info = info.child(fact(c, &format!("  {name}"), value));
        }
    }
    for (name, value) in &package.resources {
        info = info.child(fact(c, name, value));
    }
    let version = p.version.clone().unwrap_or_default();
    let action = p.action_for(entry, &version);
    let compatible = package.versions.iter().find(|v| v.version == version).is_some_and(|v| v.compatible);
    let label = action.map_or("Pending", Kind::label);
    let run = Button::new(label).variant(ButtonVariant::Submit).control_size(ControlSize::Regular).disabled(action.is_none()).on_press(|s: &mut State| s.pcm_run_action(false)).build(&p.kit).key("pcm-action");
    let download = Button::new("Download").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).disabled(version.is_empty()).on_press_tx(|s: &mut State, tx| s.pcm_choose_download(tx)).build(&p.kit).key("pcm-download");
    let show_all = Checkbox::new(p.show_all_versions).label("Show all versions").on_toggle(|s: &mut State| s.pcm_show_all_versions()).build(&p.kit).key("pcm-show-all");
    let installed = matches!(entry.state, PackageState::Installed | PackageState::UpdateAvailable);
    let pin = Checkbox::new(entry.pinned).label("Pin this version").on_toggle(|s: &mut State| s.pcm_pin()).build(&p.kit).key("pcm-pin");
    let note = (!compatible && !version.is_empty() && action.is_some_and(|a| a != Kind::Uninstall)).then(|| text("This version does not match your KiCad version or platform.").font(ty::LABEL).color(c.warning));
    let controls = row().gap(12.0).items_center().child(show_all).children(installed.then_some(pin)).child(spacer()).child(download).child(run);
    let versions = col().gap(8.0).px(20.0).py(12.0).border_sides([0.5, 0.0, 0.0, 0.0], c.rule).child(versions(p, c, entry)).children(note).child(controls);
    col().grow(1.0).min_w(0.0).child(col().key("pcm-info").grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(24.0).child(info)).child(versions)
}

fn pending_list(p: &Pcm, c: &Colors) -> Option<El> {
    if p.category != Category::Pending || p.pending.is_empty() {
        return None;
    }
    let mut table = col().key("pcm-pending").mx(20.0).my(8.0).border(0.5, c.edge).radius(radius::ROW).clip_rounded(radius::ROW);
    for (index, action) in p.pending.iter().enumerate() {
        let version = if action.kind == Kind::Update { format!("{} \u{2192} {}", action.from, action.version) } else { action.version.clone() };
        table = table.child(
            row().h(ROW_H + 4.0)
                .px(10.0)
                .gap(8.0)
                .items_center()
                .child(text(action.kind.label()).font(ty::LABEL_STRONG).color(c.ink).w(80.0))
                .child(text(action.package.name.clone()).font(ty::LABEL).color(c.ink).grow(1.0).min_w(0.0).truncate())
                .child(text(version).font(ty::FIGURE).color(c.ink_muted))
                .child(Button::new("Discard").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(move |s: &mut State| s.pcm_discard(Some(index))).build(&p.kit).key(format!("pcm-discard-{index}"))),
        );
    }
    Some(table)
}

fn toolbar(p: &Pcm, c: &Colors, layer: &mut Vec<El>) -> El {
    let names: Vec<&str> = p.repositories.iter().map(|(_, name, _)| name.as_str()).collect();
    let current = p.repositories.get(p.selected_repository).map(|(_, name, _)| name.as_str());
    let repository = Select::new("pcm-repository", &names)
        .appearance(SelectAppearance::Field)
        .width(260.0)
        .current(current)
        .placeholder("No repository")
        .label("Repository")
        .open(p.repository_menu)
        .on_toggle(|s: &mut State| {
            let pcm = s.pcm.as_mut().expect("open");
            pcm.repository_menu = !pcm.repository_menu;
        })
        .on_close(|s: &mut State| s.pcm.as_mut().expect("open").repository_menu = false)
        .on_choose(|s: &mut State, chosen, _| {
            let index = s.pcm.as_ref().and_then(|pcm| pcm.repositories.iter().position(|(_, name, _)| name == chosen));
            if let Some(index) = index {
                s.pcm_select_repository(index);
            }
        })
        .build(&p.kit, layer);
    let refresh = Button::new("Refresh").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).disabled(p.repositories.is_empty() || p.loading).on_press(|s: &mut State| s.pcm_load(true)).build(&p.kit).key("pcm-refresh");
    let manage = Button::new("Manage…").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(|s: &mut State| s.pcm_manage_open()).build(&p.kit).key("pcm-manage");
    let from_file = Button::new("Install from File…").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press_tx(|s: &mut State, tx| s.pcm_choose_archive(tx)).build(&p.kit).key("pcm-from-file");
    let directory = Button::new("Open Package Directory").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(|s: &mut State| {
        if let Some(p) = s.pcm.as_mut() {
            let path = p.setup.third_party.clone();
            p.status = if path.is_dir() { crate::project_manager::files::launch(&path); None } else { Some((format!("Package directory '{}' does not exist.", path.display()), true)) };
        }
    }).build(&p.kit).key("pcm-open-directory");
    let filter = TextInput::new(&p.filter)
        .width(Some(220.0))
        .label("Filter")
        .placeholder("Filter")
        .text_style(ty::LABEL)
        .height(ROW_H + 4.0)
        .on_edit(|s: &mut State| &mut s.pcm.as_mut().expect("open").filter)
        .on_change(|s: &mut State, _| s.pcm_filter_changed())
        .build(&p.kit)
        .key("pcm-filter");
    row().h(TOOLBAR_H).px(16.0).gap(8.0).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.rule).child(repository).child(refresh).child(manage).child(from_file).child(directory).child(spacer()).child(filter)
}

fn footer(p: &Pcm, c: &Colors) -> El {
    let (message, ink) = match &p.status {
        Some((text, error)) => (text.clone(), if *error { c.error } else { c.ink }),
        None if p.loading => ("Reading the repository…".to_owned(), c.ink_muted),
        None => (String::new(), c.ink_muted),
    };
    let pending = p.pending.len();
    let apply = Button::new(if pending == 0 { "Apply Pending Changes".to_owned() } else { format!("Apply Pending Changes ({pending})") }).variant(ButtonVariant::Submit).disabled(pending == 0).on_press(|s: &mut State| s.pcm_apply()).build(&p.kit).key("pcm-apply").default_button();
    let discard = Button::new("Discard Pending Changes").variant(ButtonVariant::Neutral).disabled(pending == 0).on_press(|s: &mut State| s.pcm_discard(None)).build(&p.kit).key("pcm-discard-all");
    row().h(FOOTER_H)
        .px(16.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(text(message).font(ty::LABEL).color(ink).truncate().min_w(0.0).shrink())
        .child(spacer())
        .child(discard)
        .child(apply)
        .child(Button::new("Close").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.close_pcm()).build(&p.kit).key("pcm-close"))
}

fn card(c: &Colors, key: &str, width: f32, label: &str) -> El {
    col().key(key.to_owned()).w(width).fill(c.raised).radius(radius::SHEET).border(0.5, c.edge).shadow(24.0, 64.0, c.shadow).clip_rounded(radius::SHEET).role("dialog").label(label.to_owned())
}

fn scrim(c: &Colors, key: &str, sheet: El) -> El {
    el().key(key.to_owned()).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(c.scrim).center().child(sheet)
}

fn gauge(c: &Colors, key: &str, fraction: f32, fill: Color) -> El {
    el().h(4.0).mx(20.0).my(4.0).radius(radius::FULL).fill(c.ink.alpha(0.1)).child(el().key(key.to_owned()).pin(Some(0.0), Some(0.0), None, Some(0.0)).w(420.0 * fraction.clamp(0.0, 1.0)).radius(radius::FULL).fill(fill).motion(motion::FAST))
}

fn progress(p: &Pcm, c: &Colors) -> Option<El> {
    let progress = p.progress.as_ref()?;
    let total = progress.steps.len().max(1);
    let finished = progress.steps.iter().filter(|(_, step)| matches!(step, Step::Done | Step::Failed)).count();
    let fraction = finished as f32 / total as f32;
    let failed = progress.steps.iter().any(|(_, step)| matches!(step, Step::Failed));
    let mut steps = col().gap(4.0).px(20.0).py(12.0);
    for (name, step) in &progress.steps {
        let (mark, ink) = match step {
            Step::Waiting => ("Waiting…", c.ink_muted),
            Step::Running => ("Working…", c.ink),
            Step::Done => ("Done", c.ink),
            Step::Failed => ("Failed", c.error),
        };
        steps = steps.child(row().h(ROW_H).gap(8.0).items_center().child(text(name.clone()).font(ty::LABEL).color(c.ink).grow(1.0).min_w(0.0).truncate()).child(text(mark).font(ty::LABEL).color(ink)));
    }
    let download_fraction = if progress.download_total == 0 { 0.0 } else { progress.downloaded as f32 / progress.download_total as f32 };
    let download_text = if progress.download_total == 0 { "No download in progress".to_owned() } else { format!("Downloaded {}/{} kB", (progress.downloaded + 999) / 1000, (progress.download_total + 999) / 1000) };
    let downloading = col().child(group_label(c, "Download progress").px(20.0)).child(row().h(20.0).px(20.0).items_center().child(text(download_text).font(ty::FIGURE).color(c.ink_muted))).child(gauge(c, "pcm-download-fill", download_fraction, c.accent));
    let overall = col().child(group_label(c, "Overall progress").px(20.0)).child(gauge(c, "pcm-progress-fill", fraction, if failed { c.error } else { c.accent }));
    let reports = col().key("pcm-reports").max_h(160.0).scroll(ScrollSpec { stick_bottom: true }).px(20.0).py(8.0).gap(2.0).children(progress.reports.iter().map(|report| match report {
        kelvin_engine::project::archiver::Report::Info(message) => text(message.clone()).font(ty::LABEL).color(c.ink_muted).wrap(),
        kelvin_engine::project::archiver::Report::Error(message) => text(error_words(p, message)).font(ty::LABEL).color(c.error).wrap(),
    }));
    let close = Button::new("Close").variant(ButtonVariant::Submit).disabled(!progress.finished).on_press(|s: &mut State| s.pcm_finish_progress()).build(&p.kit).key("pcm-progress-close").default_button();
    let sheet = card(c, "pcm-progress", 460.0, "Applying Package Changes")
        .child(row().h(HEADER_H).px(20.0).items_center().child(text("Applying Package Changes").font(ty::BODY_STRONG).color(c.ink)))
        .child(steps)
        .child(downloading)
        .child(overall)
        .child(reports)
        .child(row().h(FOOTER_H).px(20.0).items_center().child(spacer()).child(close));
    Some(scrim(c, "pcm-progress-scrim", sheet))
}

fn package_name(p: &Pcm, identifier: &str) -> String {
    p.repository_rows.iter().chain(&p.installed_rows).find(|row| row.package.identifier == identifier).map_or_else(|| identifier.to_owned(), |row| row.package.name.clone())
}

pub(crate) fn error_words(p: &Pcm, message: &str) -> String {
    let message = message.trim_end_matches('!');
    if let Some((version, identifier)) = message.strip_prefix("Version ").and_then(|rest| rest.split_once(" of package ")).map(|(v, rest)| (v, rest.strip_suffix(" not found").unwrap_or(rest))) {
        return format!("The repository no longer offers version {version} of {}. Press Refresh, then pick a version from the list.", package_name(p, identifier));
    }
    if let Some(identifier) = message.strip_prefix("Package ").and_then(|rest| rest.strip_suffix(" not found")) {
        return format!("The repository no longer lists {}. Press Refresh to update the list.", package_name(p, identifier));
    }
    if message.ends_with('.') { message.to_owned() } else { format!("{message}.") }
}

fn confirm_close(p: &Pcm, c: &Colors) -> Option<El> {
    if !p.confirm_close {
        return None;
    }
    let keep = Button::new("Keep Open").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.pcm_keep_open()).build(&p.kit).key("pcm-keep");
    let close = Button::new("Close and Discard").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.close_pcm()).build(&p.kit).key("pcm-close-discard");
    let sheet = card(c, "pcm-confirm", 420.0, TITLE)
        .child(row().h(HEADER_H).px(20.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)))
        .child(row().px(20.0).py(8.0).child(text("Are you sure you want to close the package manager and discard pending changes?").font(ty::BODY).color(c.ink).wrap()))
        .child(row().h(FOOTER_H).px(20.0).gap(8.0).items_center().child(spacer()).child(keep).child(close));
    Some(scrim(c, "pcm-confirm-scrim", sheet))
}

fn repositories(p: &Pcm, m: &Manage, c: &Colors) -> El {
    let mut rows = col().key("pcm-repository-rows").h(220.0).scroll(ScrollSpec { stick_bottom: false }).mx(20.0).border(0.5, c.edge).radius(radius::ROW);
    for (index, (name, url)) in m.rows.iter().enumerate() {
        let selected = m.selected == Some(index);
        rows = rows.child(
            row().key(format!("pcm-repository-{index}"))
                .h(ROW_H + 8.0)
                .px(10.0)
                .gap(12.0)
                .items_center()
                .fill(if selected { c.accent_wash } else { c.accent_wash.alpha(0.0) })
                .hover(c.hover).press(c.pressed)
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut State| s.pcm_manage_select(index))
                .child(text(name.clone()).font(ty::LABEL_STRONG).color(c.ink).w(200.0).truncate())
                .child(text(url.clone()).font(ty::LABEL).color(c.ink_muted).grow(1.0).min_w(0.0).truncate()),
        );
    }
    if m.rows.is_empty() {
        rows = rows.child(row().px(12.0).py(12.0).child(text("No repositories.").font(ty::LABEL).color(c.ink_muted)));
    }
    let url = TextInput::new(&m.url)
        .width(None)
        .label("Fully qualified repository url")
        .placeholder("Fully qualified repository url")
        .text_style(ty::LABEL)
        .height(ROW_H + 4.0)
        .disabled(m.busy)
        .on_edit(|s: &mut State| &mut s.pcm.as_mut().expect("open").manage.as_mut().expect("open").url)
        .on_submit(|s: &mut State, _| s.pcm_manage_add(None))
        .build(&p.kit)
        .key("pcm-repository-url");
    let small = |label: &'static str, key: &'static str, on: fn(&mut State)| Button::new(label).variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).disabled(m.busy).on_press(on).build(&p.kit).key(key);
    let tools = row()
        .px(20.0)
        .py(8.0)
        .gap(8.0)
        .items_center()
        .child(url.grow(1.0).min_w(0.0))
        .child(Button::new(if m.busy { "Reading…" } else { "Add" }).variant(ButtonVariant::Submit).control_size(ControlSize::Regular).disabled(m.busy).on_press(|s: &mut State| s.pcm_manage_add(None)).build(&p.kit).key("pcm-repository-add"))
        .child(small("Add Default Repository", "pcm-repository-default", |s| s.pcm_manage_add_default()));
    let order = row()
        .px(20.0)
        .py(8.0)
        .gap(8.0)
        .child(small("Move Up", "pcm-repository-up", |s| s.pcm_manage_move(false)))
        .child(small("Move Down", "pcm-repository-down", |s| s.pcm_manage_move(true)))
        .child(small("Remove", "pcm-repository-remove", |s| s.pcm_manage_remove()));
    let error = m.error.clone().map(|message| row().px(20.0).child(text(message).font(ty::LABEL).color(c.error).wrap()));
    let cancel = Button::new("Cancel").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.pcm_manage_cancel()).build(&p.kit).key("pcm-repository-cancel");
    let save = Button::new("Save").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.pcm_manage_save()).build(&p.kit).key("pcm-repository-save").default_button();
    let sheet = card(c, "pcm-manage-sheet", 720.0, "Manage Repositories")
        .child(row().h(HEADER_H).px(20.0).items_center().child(text("Manage Repositories").font(ty::BODY_STRONG).color(c.ink)))
        .child(rows)
        .child(order)
        .child(tools)
        .children(error)
        .child(row().h(FOOTER_H).px(20.0).gap(8.0).items_center().child(spacer()).child(cancel).child(save));
    scrim(c, "pcm-manage-scrim", sheet)
}

pub fn view(s: &State, p: &Pcm, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let room = h - HEADER_H - TOOLBAR_H - FOOTER_H;
    let mut layer = Vec::new();
    let title = row().h(HEADER_H).px(16.0).gap(16.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let right = col().grow(1.0).min_w(0.0).h(room).children(pending_list(p, c)).child(details(p, c));
    let body = row().h(room).child(categories(p, c).h(room)).child(list(p, c).h(room)).child(right);
    let sheet = col()
        .key("pcm")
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
        .child(toolbar(p, c, &mut layer))
        .child(body)
        .child(footer(p, c));
    el().key("pcm-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.close_pcm();
        })
        .center()
        .child(sheet)
        .children(layer)
        .children(p.manage.as_ref().map(|m| repositories(p, m, c)))
        .children(progress(p, c))
        .children(confirm_close(p, c))
}
