use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{SystemTime, UNIX_EPOCH};

use kelvin_engine::update_check::{self, Release};
use rune::{Cursor, El, Waker, row, text};
use serde_json::{Value, json};

use crate::shell::State;
use crate::theme::{radius, space, text as ty};

const FILE: &str = "kelvin.json";
const RUNNING: &str = env!("CARGO_PKG_VERSION");

#[derive(Default)]
pub struct Updates {
    pub found: Option<Release>,
    asked: Option<(mpsc::Receiver<Release>, PathBuf)>,
}

fn read(dir: &Path) -> Value {
    std::fs::read_to_string(dir.join(FILE)).ok().and_then(|text| serde_json::from_str(&text).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}

fn remember(dir: &Path, key: &str, value: Value) {
    let mut settings = read(dir);
    let mut update = settings.get("update").and_then(Value::as_object).cloned().unwrap_or_default();
    update.insert(key.to_owned(), value);
    settings["update"] = Value::Object(update);
    let text = serde_json::to_string_pretty(&settings).expect("a JSON value serializes");
    if let Err(error) = std::fs::create_dir_all(dir).and_then(|()| kelvin_engine::atomic_file::write(&dir.join(FILE), text.as_bytes())) {
        eprintln!("kelvin: the update check could not be saved to {FILE}: {error}");
    }
}

fn remembered(settings: &Value) -> Option<Release> {
    let release = settings.pointer("/update/release")?;
    Some(Release { version: release["version"].as_str()?.to_owned(), page: release["page"].as_str()?.to_owned() })
}

pub fn answer(dir: &Path) -> Option<bool> {
    read(dir).pointer("/update/enabled").and_then(Value::as_bool)
}

pub fn set_answer(dir: &Path, allowed: bool) {
    remember(dir, "enabled", json!(allowed));
}

pub fn start(updates: &mut Updates, waker: Waker) {
    if crate::dialogs::session_only() || kelvin_engine::offline::network_is_forbidden() {
        return;
    }
    let Some(dir) = kelvin_engine::project::user_settings_dir() else { return };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
    check(updates, &dir, now, waker, update_check::latest_release);
}

fn check(updates: &mut Updates, dir: &Path, now: u64, waker: Waker, ask: impl FnOnce() -> Result<Release, String> + Send + 'static) {
    if answer(dir) != Some(true) {
        return;
    }
    let settings = read(dir);
    updates.found = remembered(&settings).filter(|release| update_check::is_newer(release, RUNNING));
    if !update_check::due(settings.pointer("/update/checked").and_then(Value::as_u64), now) {
        return;
    }
    remember(dir, "checked", json!(now));
    let (send, receive) = mpsc::channel();
    updates.asked = Some((receive, dir.to_path_buf()));
    let started = std::thread::Builder::new().name("kelvin-update-check".into()).spawn(move || match ask() {
        Ok(release) => {
            if send.send(release).is_ok() {
                waker();
            }
        }
        Err(error) => eprintln!("kelvin: the update check got no answer: {error}"),
    });
    if let Err(error) = started {
        eprintln!("kelvin: the update check did not start: {error}");
    }
}

pub fn poll(updates: &mut Updates) -> bool {
    let Some((receive, dir)) = &updates.asked else { return false };
    let release = match receive.try_recv() {
        Ok(release) => release,
        Err(mpsc::TryRecvError::Empty) => return false,
        Err(mpsc::TryRecvError::Disconnected) => {
            updates.asked = None;
            return false;
        }
    };
    remember(dir, "release", json!({ "version": release.version, "page": release.page }));
    updates.asked = None;
    updates.found = Some(release).filter(|release| update_check::is_newer(release, RUNNING));
    updates.found.is_some()
}

pub fn scene(updates: &mut Updates) {
    let version = "0.3.0".to_owned();
    updates.found = Some(Release { page: format!("https://github.com/hridaya423/kelvin/releases/tag/v{version}"), version });
}

pub fn notice(s: &State) -> Option<El> {
    let release = s.updates.found.as_ref()?;
    let c = &s.theme.c;
    let page = release.page.clone();
    let words = format!("Kelvin {} is available", release.version);
    Some(
        row().key("status-update")
            .px(6.0)
            .h(space::STATUS_H - 4.0)
            .gap(6.0)
            .items_center()
            .radius(radius::ROW)
            .hover(c.hover).press(c.pressed)
            .cursor(Cursor::Pointer)
            .role("button")
            .label(words.clone())
            .help("Open the release page in the browser")
            .on_press(move |s: &mut State| {
                if !crate::remote_symbols::open_in_browser(&page) {
                    s.toast("Update", format!("The release page could not be opened: {page}"), false);
                }
            })
            .child(rune::el().size(6.0, 6.0).radius(radius::FULL).fill(c.accent))
            .child(text(words).font(ty::LABEL).color(c.ink)),
    )
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use super::*;

    fn release(version: &str) -> Release {
        Release { version: version.to_owned(), page: format!("https://github.com/hridaya423/kelvin/releases/tag/v{version}") }
    }

    fn settle(updates: &mut Updates) {
        let started = Instant::now();
        while updates.asked.is_some() {
            poll(updates);
            assert!(started.elapsed() < Duration::from_secs(10), "the check did not end");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn a_settings_file_edited_into_another_shape_does_not_stop_the_start() {
        let dir = std::env::temp_dir().join(format!("kelvin-update-shape-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for text in ["[]", r#"{"update":5}"#] {
            std::fs::write(dir.join(FILE), text).unwrap();
            remember(&dir, "checked", json!(7));
            assert_eq!(read(&dir).pointer("/update/checked"), Some(&json!(7)), "{text}");
            std::fs::write(dir.join(FILE), text).unwrap();
            crate::preferences::appearance::save(&dir, crate::theme::Appearance::Cold).unwrap();
            assert_eq!(crate::preferences::appearance::load(&dir), crate::theme::Appearance::Cold, "{text}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_request_goes_out_before_the_question_of_the_first_run_is_answered_with_yes() {
        let dir = std::env::temp_dir().join(format!("kelvin-update-consent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let asked = Arc::new(AtomicUsize::new(0));
        let waker: Waker = Arc::new(|| {});
        let mut at = 1_000_000;
        let mut requests = move |dir: &Path| {
            at += 100_000;
            let counted = asked.clone();
            let mut updates = Updates::default();
            check(&mut updates, dir, at, waker.clone(), move || {
                counted.fetch_add(1, Ordering::SeqCst);
                Ok(release("99.0.0"))
            });
            settle(&mut updates);
            asked.load(Ordering::SeqCst)
        };
        assert_eq!(requests(&dir), 0, "nothing is asked of the network on a first start");
        assert!(!dir.join(FILE).exists(), "and nothing is recorded as checked");

        let mut s = State::blank();
        let wizard = crate::start_wizard::StartWizard::new(dir.clone(), kelvin_engine::project::env_vars::Environment::new(), vec![], crate::theme::kit(&s.theme.c)).unwrap();
        s.open_start_wizard(wizard);
        assert_eq!(requests(&dir), 0, "not while the wizard is open");
        for _ in 0..3 {
            s.start_wizard_next();
        }
        s.start_wizard_finish();
        assert_eq!(requests(&dir), 1, "yes was answered");
        let kicad: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("kicad.json")).unwrap()).unwrap();
        assert_eq!(kicad.pointer("/system/check_for_kicad_updates"), Some(&Value::Bool(true)), "the switch of KiCad keeps its default");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_newer_release_is_noticed_once_a_day_remembered_and_switched_off_by_the_preference() {
        let dir = std::env::temp_dir().join(format!("kelvin-update-notice-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::preferences::appearance::save(&dir, crate::theme::Appearance::Cold).unwrap();
        set_answer(&dir, true);
        let asked = Arc::new(AtomicUsize::new(0));
        let ask = |version: &'static str| {
            let asked = asked.clone();
            move || {
                asked.fetch_add(1, Ordering::SeqCst);
                Ok(release(version))
            }
        };
        let waker: Waker = Arc::new(|| {});

        let mut first = Updates::default();
        check(&mut first, &dir, 1_000_000, waker.clone(), ask("99.0.0"));
        settle(&mut first);
        assert_eq!(first.found, Some(release("99.0.0")));

        let mut same_day = Updates::default();
        check(&mut same_day, &dir, 1_000_000 + 3_600, waker.clone(), ask("99.1.0"));
        settle(&mut same_day);
        assert_eq!((asked.load(Ordering::SeqCst), same_day.found), (1, Some(release("99.0.0"))), "no second request on the same day; the notice stays");

        let mut next_day = Updates::default();
        check(&mut next_day, &dir, 1_000_000 + 90_000, waker.clone(), ask(RUNNING));
        settle(&mut next_day);
        assert_eq!((asked.load(Ordering::SeqCst), next_day.found), (2, None), "the running version is the latest one: no notice");
        assert_eq!(crate::preferences::appearance::load(&dir), crate::theme::Appearance::Cold, "the other settings of kelvin.json stay");

        set_answer(&dir, false);
        let mut off = Updates::default();
        check(&mut off, &dir, 9_000_000, waker, ask("99.2.0"));
        settle(&mut off);
        assert_eq!((asked.load(Ordering::SeqCst), off.found), (2, None), "switched off: no request and no notice");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
