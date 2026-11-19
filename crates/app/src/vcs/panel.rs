// Port of KiCad 10.0.8 common/dialogs/git/dialog_git_commit.cpp, dialog_git_switch.cpp and dialog_git_repository.cpp and
// kicad/local_history_pane.cpp: their fields, labels and checks, laid out as Kelvin's version control panel.

use rune::{Cursor, El, GrowthSpec, ScrollSpec, col, el, icon, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, Kit, TextArea, TextInput};
use serde_json::json;

use super::{Branch, Change, Info, Section, Snapshot, Vcs};
use crate::setup::rule_editor::kit;
use crate::shell::chrome::{group_label, icon_button, surface};
use crate::shell::{State, icons};
use crate::theme::{Colors, motion, radius, space, text as ty};

pub const WIDTH: f32 = 360.0;
const VISIBLE_CHANGES: f32 = 8.0;
const VISIBLE_SNAPSHOTS: f32 = 5.0;
const VISIBLE_BRANCHES: f32 = 6.0;
const PAD: f32 = 12.0;

/// Why a command that rewrites the project files is off while the design has edits that no save wrote.
const SAVE_FIRST: &str = "Save or undo the edits first: this rewrites the project files.";

fn quiet(line: impl Into<String>, c: &Colors) -> El {
    text(line.into()).font(ty::LABEL).color(c.ink_muted).wrap()
}

fn hide_button(c: &Colors) -> El {
    icon_button(c, "vcs-hide".into(), &icons::PANEL_HIDE, space::ROW_H, false).help("Hide version control").on_press(|s: &mut State| s.vcs.open = false)
}

fn note(title: &str, line: impl Into<String>, c: &Colors) -> El {
    col().pb(8.0)
        .child(row().h(space::CONTROL).pl(PAD).pr(PAD - 6.0).items_center().child(text(title.to_owned()).font(ty::LABEL_STRONG).color(c.ink)).child(spacer()).child(hide_button(c)))
        .child(col().px(PAD).child(quiet(line, c)))
}

fn section_label(c: &Colors, title: &str) -> El {
    col().px(PAD - space::ROW_PAD).child(group_label(c, title))
}

fn field_label(label: &str, c: &Colors) -> El {
    text(label.to_owned()).font(ty::LABEL).color(c.ink_muted)
}

fn rule(c: &Colors) -> El {
    el().h(0.5).w_full().fill(c.rule)
}

/// The branch of the project beside its name in the identity pill, with the count of changed files. It opens the
/// version control panel.
pub fn branch_pill(s: &State) -> Option<El> {
    let info = s.vcs.info.as_ref().filter(|info| info.repository)?;
    let c = &s.theme.c;
    let changed = info.changes.len();
    Some(
        row().key("vcs-branch")
            .h(space::ROW_H)
            .px(8.0)
            .gap(6.0)
            .items_center()
            .radius(radius::ROW)
            .fill(if s.vcs.open { c.active } else { rune::Color::TRANSPARENT })
            .hover(c.hover)
            .press(c.active)
            .cursor(Cursor::Pointer)
            .motion(motion::FAST)
            .help("Version control")
            .on_press(|s: &mut State| s.vcs_toggle(Section::Changes))
            .child(icon(&icons::BRANCH, 14.0).color(c.ink_muted))
            .child(text(info.branch.clone()).font(ty::LABEL_STRONG).color(c.ink).max_w(140.0).truncate())
            .children((changed > 0).then(|| text(changed.to_string()).font(ty::FIGURE).color(c.ink_muted).help(format!("{changed} changed files")))),
    )
}

fn sync_line(info: &Info, c: &Colors) -> El {
    let line = match (info.has_remote, info.upstream.is_empty(), info.has_local_commits) {
        (false, _, _) => "No default remote".to_owned(),
        (true, true, _) => format!("No upstream branch for {}", info.branch),
        (true, false, true) => format!("Tracks {} \u{b7} local commits to push", info.upstream),
        (true, false, false) => format!("Tracks {}", info.upstream),
    };
    quiet(line, c)
}

fn header(s: &State, info: &Info, k: &Kit, c: &Colors) -> El {
    let idle = s.vcs.busy.is_none();
    let dirty = s.doc.dirty;
    let can_fetch = info.has_remote;
    let push_label = if info.upstream.is_empty() { "Push".to_owned() } else { format!("Push {} to {}", info.branch, info.upstream) };
    let pull_label = if info.upstream.is_empty() { "Pull".to_owned() } else { format!("Pull from {}", info.upstream) };
    let branch = row().key("vcs-branches")
        .h(space::ROW_H)
        .px(6.0)
        .gap(6.0)
        .items_center()
        .min_w(0.0)
        .shrink()
        .radius(radius::ROW)
        .fill(if s.vcs.section == Section::Branches { c.active } else { rune::Color::TRANSPARENT })
        .hover(c.hover)
        .press(c.active)
        .cursor(Cursor::Pointer)
        .motion(motion::FAST)
        .help("Switch to branch")
        .on_press(|s: &mut State| s.vcs.section = if s.vcs.section == Section::Branches { Section::Changes } else { Section::Branches })
        .child(icon(&icons::BRANCH, 16.0).color(c.ink_muted))
        .child(text(info.branch.clone()).font(ty::BODY_STRONG).color(c.ink).truncate());
    let pull = Button::new("Pull")
        .icon(&icons::PULL)
        .variant(ButtonVariant::Ghost)
        .disabled(!(idle && can_fetch && !dirty))
        .help(if dirty { SAVE_FIRST.to_owned() } else { pull_label.clone() })
        .on_press(move |s: &mut State| s.vcs_run("vcs.pull", json!({}), "Pulling"))
        .build(k)
        .key("vcs-pull");
    let push = Button::new("Push")
        .icon(&icons::PUSH)
        .variant(ButtonVariant::Ghost)
        .disabled(!(idle && can_fetch && info.has_local_commits))
        .help(push_label)
        .on_press(|s: &mut State| s.vcs_run("vcs.push", json!({}), "Pushing"))
        .build(k)
        .key("vcs-push");
    col().px(PAD - 6.0)
        .pt(4.0)
        .pb(8.0)
        .gap(2.0)
        .child(row().h(space::CONTROL).gap(4.0).items_center().child(branch).child(spacer()).child(pull).child(push).child(hide_button(c)))
        .child(
            row().px(6.0)
                .gap(8.0)
                .items_center()
                .child(col().grow(1.0).min_w(0.0).child(sync_line(info, c)))
                .child(
                    el().key("vcs-remote-open")
                        .cursor(Cursor::Pointer)
                        .help("Set or change the default remote URL and credentials")
                        .on_press(|s: &mut State| if s.vcs.section == Section::Remote { s.vcs.section = Section::Changes } else { s.vcs_open_section(Section::Remote) })
                        .child(text(if info.has_remote { "Remote" } else { "Set remote" }).font(ty::LABEL_STRONG).color(c.accent)),
                ),
        )
}

/// The progress or the result of the last command. A push that the remote rejects as diverged asks KiCad's
/// "Force Push?" question inline.
fn outcome(s: &State, k: &Kit, c: &Colors) -> Option<El> {
    if let Some(busy) = &s.vcs.busy {
        return Some(col().px(PAD).pb(8.0).child(quiet(format!("{busy}\u{2026}"), c)));
    }
    let o = s.vcs.outcome.as_ref()?;
    let color = match (o.ok, o.force_push) {
        (true, _) => c.ink_muted,
        (false, true) => c.warning,
        (false, false) => c.error,
    };
    let offer = o.force_push.then(|| {
        row().gap(8.0)
            .child(spacer())
            .child(Button::new("Cancel").variant(ButtonVariant::Ghost).on_press(|s: &mut State| s.vcs.outcome = None).build(k).key("vcs-force-cancel"))
            .child(
                Button::new("Force push")
                    .variant(ButtonVariant::Danger)
                    .on_press(|s: &mut State| s.vcs_run("vcs.push", json!({ "force": true }), "Force pushing"))
                    .build(k)
                    .key("vcs-force-push"),
            )
    });
    Some(col().px(PAD).pb(8.0).gap(8.0).child(text(o.text.clone()).font(ty::LABEL).color(color).wrap()).children(offer))
}

fn change_row(v: &Vcs, change: &Change, index: usize, k: &Kit, c: &Colors) -> El {
    let path = change.path.clone();
    let checked = v.checked(change);
    row().key(format!("vcs-change-{index}"))
        .h(space::ROW_H)
        .px(PAD)
        .gap(8.0)
        .items_center()
        .child(
            el().grow(1.0).min_w(0.0).child(
                Checkbox::new(checked)
                    .label(change.path.clone())
                    .disabled(v.busy.is_some())
                    .on_toggle(move |s: &mut State| {
                        s.vcs.toggled.insert(path.clone(), !checked);
                    })
                    .build(k),
            ),
        )
        .child(text(change.status).font(ty::LABEL).color(c.ink_muted))
}

fn select_all(v: &Vcs, changes: &[Change], k: &Kit) -> El {
    let checked = changes.iter().filter(|change| v.checked(change)).count();
    let all = checked == changes.len();
    let mixed = checked > 0 && !all;
    let paths: Vec<String> = changes.iter().map(|change| change.path.clone()).collect();
    let mut select = Checkbox::new(all)
        .indeterminate(mixed)
        .label("Select all")
        .hide_label()
        .disabled(v.busy.is_some())
        .on_toggle(move |s: &mut State| s.vcs.toggled = paths.iter().map(|p| (p.clone(), !all)).collect());
    if mixed {
        select = select.icon(&icons::MIXED);
    }
    select.build(k)
}

fn changes(s: &State, info: &Info, k: &Kit, c: &Colors) -> El {
    let v = &s.vcs;
    let count = info.changes.len();
    let title = if v.amend { "Files of the last commit and changes" } else { "Changes" };
    let head = row().h(space::ROW_H).px(PAD).items_center().children((count > 0).then(|| select_all(v, &info.changes, k))).child(text(title).font(ty::MICRO).color(c.ink_muted));
    let list = if count == 0 {
        col().px(PAD).pb(8.0).child(quiet(format!("No changes. The project files match {}.", info.branch), c))
    } else {
        let rows = col().key("vcs-changes").growth(GrowthSpec::default()).virtual_rows(
            count,
            space::ROW_H,
            |s: &State, i| s.vcs.info.as_ref().map_or_else(String::new, |info| info.changes[i].path.clone()).into(),
            |s: &State, i| {
                let info = s.vcs.info.as_ref().expect("a listed change has its info");
                change_row(&s.vcs, &info.changes[i], i, &kit(&s.theme.c), &s.theme.c)
            },
        );
        rows.max_h(space::ROW_H * (count as f32).min(VISIBLE_CHANGES)).scroll(ScrollSpec { stick_bottom: false })
    };
    let selected = v.selected().len();
    let published = v.amend && info.head_published();
    let label = match (v.amend, selected) {
        (true, _) if published => "Amend anyway".to_owned(),
        (true, _) => "Amend last commit".to_owned(),
        (false, 0) => "Commit".to_owned(),
        (false, 1) => "Commit 1 file".to_owned(),
        (false, n) => format!("Commit {n} files"),
    };
    let block = v.commit_block();
    let commit = Button::new(label)
        .variant(ButtonVariant::Submit)
        .disabled(block.is_some() || v.busy.is_some())
        .help(block.unwrap_or("Commit changes to the local repository"))
        .on_press(|s: &mut State| s.vcs_commit())
        .build(k)
        .key("vcs-commit");
    let message = TextArea::new(&v.message)
        .label("Commit message")
        .placeholder("What changed, and why")
        .rows(3)
        .width(None)
        .disabled(v.busy.is_some())
        .on_edit(|s: &mut State| &mut s.vcs.message)
        .on_submit(|s: &mut State, _| s.vcs_commit())
        .build(k)
        .key("vcs-message");
    let author = TextInput::new(&v.author)
        .label("Author")
        .width(None)
        .disabled(v.busy.is_some())
        .on_edit(|s: &mut State| &mut s.vcs.author)
        .build(k)
        .key("vcs-author");
    let amend = Checkbox::new(v.amend)
        .label("Amend last commit")
        .description("Rewrite the most recent commit on the current branch")
        .disabled(!info.has_head || v.busy.is_some())
        .on_toggle(|s: &mut State| {
            let amend = !s.vcs.amend;
            s.vcs_set_amend(amend);
        })
        .build(k)
        .key("vcs-amend");
    let warning = published.then(|| {
        text(format!(
            "The last commit has already been pushed to {}. Amending rewrites public history. Anyone who pulled this commit will need to reset their copy.",
            info.upstream
        ))
        .font(ty::LABEL)
        .color(c.warning)
        .wrap()
    });
    let unsaved = s.doc.dirty.then(|| {
        row().gap(8.0)
            .items_center()
            .child(col().grow(1.0).min_w(0.0).child(quiet("The open design has edits that no save wrote. The commit takes the files as saved.", c)))
            .child(Button::new("Save").variant(ButtonVariant::Outline).on_press(|s: &mut State| s.run(crate::shell::keymap::Action::Save)).build(k).key("vcs-save"))
    });
    col().child(head)
        .child(list)
        .child(
            col().px(PAD)
                .pt(8.0)
                .pb(PAD)
                .gap(8.0)
                .child(col().gap(4.0).child(field_label("Commit message", c)).child(message))
                .child(col().gap(4.0).child(field_label("Author", c)).child(author))
                .child(amend)
                .children(warning)
                .children(unsaved)
                .child(row().child(spacer()).child(commit)),
        )
}

fn snapshot_row(s: &State, snapshot: &Snapshot, index: usize, k: &Kit, c: &Colors) -> El {
    let hash = snapshot.hash.clone();
    let files = match snapshot.files {
        1 => "1 file".to_owned(),
        n => format!("{n} files"),
    };
    row().key(format!("vcs-snapshot-{index}"))
        .h(space::CONTROL)
        .px(PAD)
        .gap(8.0)
        .items_center()
        .child(
            col().grow(1.0)
                .min_w(0.0)
                .child(text(snapshot.title.clone()).font(ty::LABEL).color(if snapshot.title.starts_with("Autosave") { c.ink_muted } else { c.ink }).truncate().help_when_truncated(snapshot.title.clone()))
                .child(text(format!("{} \u{b7} {files}", snapshot.when)).font(ty::FIGURE).color(c.ink_muted)),
        )
        .child(
            Button::new("Restore")
                .variant(ButtonVariant::Ghost)
                .disabled(s.vcs.busy.is_some() || s.doc.dirty)
                .help(if s.doc.dirty { SAVE_FIRST } else { "Restore project files from local history" })
                .on_press(move |s: &mut State| s.vcs_run("vcs.history_restore", json!({ "hash": hash }), "Restoring the snapshot"))
                .build(k),
        )
}

fn history(s: &State, info: &Info, k: &Kit, c: &Colors) -> El {
    let body = if info.snapshots.is_empty() {
        col().px(PAD).pb(PAD).child(quiet("No snapshots yet. Kelvin takes one each time the project is saved.", c))
    } else {
        let rows = col().children(info.snapshots.iter().enumerate().map(|(i, snapshot)| snapshot_row(s, snapshot, i, k, c)));
        let tall = info.snapshots.len() as f32 > VISIBLE_SNAPSHOTS;
        col().pb(4.0).child(if tall { rows.max_h(space::CONTROL * VISIBLE_SNAPSHOTS).scroll(ScrollSpec { stick_bottom: false }) } else { rows })
    };
    col().child(section_label(c, "Local history")).child(body)
}

fn branch_row(s: &State, info: &Info, branch: &Branch, index: usize, c: &Colors) -> El {
    let dirty = s.doc.dirty;
    let busy = s.vcs.busy.is_some();
    let current = branch.name == info.branch;
    let tag = match (current, branch.remote) {
        (true, _) => Some("Current"),
        (false, true) => Some("Remote"),
        (false, false) => None,
    };
    let detail = if branch.line.is_empty() { branch.when.clone() } else { format!("{} \u{b7} {}", branch.line, branch.when) };
    let mut r = row().key(format!("vcs-branch-{index}"))
        .h(space::CONTROL)
        .mx(4.0)
        .px(PAD - 4.0)
        .gap(8.0)
        .items_center()
        .radius(radius::ROW)
        .child(
            col().grow(1.0)
                .min_w(0.0)
                .child(text(branch.name.clone()).font(if current { ty::LABEL_STRONG } else { ty::LABEL }).color(c.ink).truncate().help_when_truncated(branch.name.clone()))
                .child(text(detail.clone()).font(ty::LABEL).color(c.ink_muted).truncate().help_when_truncated(detail)),
        )
        .children(tag.map(|tag| text(tag).font(ty::LABEL).color(c.ink_muted)));
    if !current {
        let name = branch.name.clone();
        r = r.hover(c.hover).press(c.active).cursor(if dirty || busy { Cursor::NotAllowed } else { Cursor::Pointer }).help(if dirty {
            SAVE_FIRST.to_owned()
        } else {
            format!("Switch to branch {}", branch.name)
        });
        if !dirty && !busy {
            r = r.on_press(move |s: &mut State| s.vcs_switch(name.clone()));
        }
    }
    r
}

fn branches(s: &State, info: &Info, k: &Kit, c: &Colors) -> El {
    let v = &s.vcs;
    let dirty = s.doc.dirty;
    let typed = v.new_branch.text.trim().to_owned();
    let exists = info.all_branches.iter().any(|b| b.name == typed);
    let create = Button::new(if exists { "Switch" } else { "Add" })
        .variant(ButtonVariant::Outline)
        .disabled(typed.is_empty() || typed == info.branch || dirty || v.busy.is_some())
        .help(if dirty { SAVE_FIRST } else if exists { "Switch to this branch" } else { "Create this branch and switch to it" })
        .on_press(|s: &mut State| {
            let name = s.vcs.new_branch.text.trim().to_owned();
            s.vcs_switch(name);
        })
        .build(k)
        .key("vcs-branch-add");
    let field = TextInput::new(&v.new_branch)
        .label("Branch name")
        .placeholder("Select or enter a branch name")
        .width(None)
        .disabled(v.busy.is_some())
        .on_edit(|s: &mut State| &mut s.vcs.new_branch)
        .on_submit(|s: &mut State, _| {
            let name = s.vcs.new_branch.text.trim().to_owned();
            if !name.is_empty() && !s.doc.dirty {
                s.vcs_switch(name);
            }
        })
        .build(k)
        .key("vcs-branch-name");
    let list = col().children(info.all_branches.iter().enumerate().map(|(i, branch)| branch_row(s, info, branch, i, c)));
    let tall = info.all_branches.len() as f32 > VISIBLE_BRANCHES;
    col().child(section_label(c, "Branches"))
        .child(if tall { list.max_h(space::CONTROL * VISIBLE_BRANCHES).scroll(ScrollSpec { stick_bottom: false }) } else { list })
        .child(row().px(PAD).pt(8.0).pb(PAD).gap(8.0).items_center().child(col().grow(1.0).min_w(0.0).child(field)).child(create))
}

fn remote(s: &State, info: &Info, k: &Kit, c: &Colors) -> El {
    let v = &s.vcs;
    let url = TextInput::new(&v.remote_url)
        .label("Remote address")
        .placeholder("https://, ssh:// or a path")
        .width(None)
        .disabled(v.busy.is_some())
        .on_edit(|s: &mut State| &mut s.vcs.remote_url)
        .build(k)
        .key("vcs-remote-url");
    let user = TextInput::new(&v.remote_user)
        .label("User name")
        .placeholder("Optional")
        .width(None)
        .disabled(v.busy.is_some())
        .on_edit(|s: &mut State| &mut s.vcs.remote_user)
        .build(k)
        .key("vcs-remote-user");
    let typed = v.remote_url.text.trim();
    let unchanged = typed == info.remote_url && v.remote_user.text.trim().is_empty();
    let set = Button::new("Set remote")
        .variant(ButtonVariant::Submit)
        .disabled(typed.is_empty() || unchanged || v.busy.is_some())
        .help(if typed.is_empty() {
            "Enter the address of the remote repository"
        } else if unchanged {
            "This is the default remote"
        } else {
            "Make this the default remote for push and pull"
        })
        .on_press(|s: &mut State| {
            let mut args = json!({ "url": s.vcs.remote_url.text.trim() });
            let user = s.vcs.remote_user.text.trim().to_owned();
            if !user.is_empty() {
                args["username"] = user.into();
            }
            s.vcs_run("vcs.remote", args, "Setting the default remote");
        })
        .build(k)
        .key("vcs-remote-set");
    col().child(section_label(c, "Default remote")).child(
        col().px(PAD)
            .pb(PAD)
            .gap(8.0)
            .child(col().gap(4.0).child(field_label("Remote address", c)).child(url))
            .child(col().gap(4.0).child(field_label("User name", c)).child(user))
            .child(quiet("Passwords and keys stay with Git's credential helper.", c))
            .child(row().child(spacer()).child(set)),
    )
}

fn no_repository(s: &State, k: &Kit, c: &Colors) -> El {
    col().child(note("Not under version control", "This project is not in a Git repository. Adding it creates one in the project folder.", c)).child(
        row().px(PAD).pb(PAD).child(spacer()).child(
            Button::new("Add project to version control")
                .variant(ButtonVariant::Submit)
                .disabled(s.vcs.busy.is_some())
                .help("Initialize a new repository")
                .on_press(|s: &mut State| s.vcs_run("vcs.init", json!({}), "Adding the project to version control"))
                .build(k)
                .key("vcs-init"),
        ),
    )
}

/// The version control panel, in the left slot below the identity pill while it is open.
pub fn view(s: &State, room: f32) -> Option<El> {
    if !s.vcs.open || s.engine.is_none() {
        return None;
    }
    let c = &s.theme.c;
    let k = kit(c);
    let body = match (&s.vcs.info, &s.vcs.load_error) {
        (_, Some(error)) => col().child(note("Git did not answer", error.clone(), c)).child(
            row().px(PAD).pb(PAD).child(spacer()).child(Button::new("Try again").variant(ButtonVariant::Outline).on_press(|s: &mut State| s.vcs_refresh()).build(&k)),
        ),
        (None, None) => note("Reading the repository", "Git is reading the status of the project files.", c),
        (Some(info), None) if !info.repository => col().child(no_repository(s, &k, c)).children(outcome(s, &k, c)),
        (Some(info), None) => {
            let section = match s.vcs.section {
                Section::Changes => col().child(changes(s, info, &k, c)).child(rule(c)).child(history(s, info, &k, c)),
                Section::Branches => branches(s, info, &k, c),
                Section::Remote => remote(s, info, &k, c),
            };
            col().child(header(s, info, &k, c)).children(outcome(s, &k, c)).child(rule(c)).child(section)
        }
    };
    Some(
        surface(c)
            .key("vcs")
            .w(WIDTH)
            .max_h(room)
            .clip_rounded(radius::PANEL)
            .transition(motion::rise(motion::MODERATE, motion::MODERATE_EXIT, -6.0))
            .child(body.scroll(ScrollSpec { stick_bottom: false })),
    )
}
