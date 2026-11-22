use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};

use kelvin_engine::project::pcm::PackageState;

use super::scenes::{package_zip, setup_at, write_repository};
use super::{Category, Kind, Setup};
use crate::shell::State;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kelvin-pcm-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the scratch folder is writable");
    dir
}

fn serve(directory: PathBuf) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free local port");
    let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut request = vec![0u8; 4096];
            let read = stream.read(&mut request).unwrap_or(0);
            let head = String::from_utf8_lossy(&request[..read]).into_owned();
            let target = head.split_whitespace().nth(1).unwrap_or("/").trim_start_matches('/').to_owned();
            let reply = match std::fs::read(directory.join(&target)) {
                Ok(body) => [format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).into_bytes(), body].concat(),
                Err(_) => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
            };
            let _ = stream.write_all(&reply);
        }
    });
    base
}

fn served(name: &str) -> (PathBuf, Setup) {
    let root = scratch(name);
    let base = serve(root.join("repo"));
    let url = write_repository(&root, &|file: &str| format!("{base}/{file}"));
    let setup = setup_at(&root, &url);
    (root, setup)
}

fn opened(name: &str) -> (State, PathBuf) {
    let (root, setup) = served(name);
    let mut s = State::blank();
    s.open_pcm_with(setup);
    (s, root)
}

fn installed_file(root: &Path) -> PathBuf {
    root.join("3rdparty/footprints/org_example_fancy/Fancy.pretty/A.kicad_mod")
}

fn pick(s: &mut State, category: Category, id: &str, version: &str) {
    s.pcm_category(category);
    s.pcm_select_package(id);
    s.pcm_select_version(version);
}

#[test]
fn the_progress_dialog_keeps_the_bytes_of_the_download_and_clears_them_when_the_next_package_starts() {
    use super::work::Message;
    use super::{Progress, Step};
    let (_, setup) = served("bytes");
    let mut s = State::blank();
    s.open_pcm_with(setup);
    let (tx, rx) = std::sync::mpsc::channel();
    let pcm = s.pcm.as_mut().unwrap();
    pcm.progress = Some(Progress { steps: vec![("Install A".to_owned(), Step::Running), ("Install B".to_owned(), Step::Waiting)], reports: Vec::new(), finished: false, downloaded: 0, download_total: 0 });
    pcm.inbox = Some(rx);
    tx.send(Message::Bytes { downloaded: 1_500_000, total: 4_500_000 }).unwrap();
    super::poll(&mut s);
    let progress = s.pcm.as_ref().unwrap().progress.as_ref().unwrap();
    assert_eq!((progress.downloaded, progress.download_total), (1_500_000, 4_500_000));
    tx.send(Message::Bytes { downloaded: 9_000_000, total: 4_500_000 }).unwrap();
    super::poll(&mut s);
    assert_eq!(s.pcm.as_ref().unwrap().progress.as_ref().unwrap().downloaded, 4_500_000, "more than the total is held at the total");
    tx.send(Message::Step { index: 1, step: Step::Running, reports: Vec::new() }).unwrap();
    super::poll(&mut s);
    let progress = s.pcm.as_ref().unwrap().progress.as_ref().unwrap();
    assert_eq!((progress.downloaded, progress.download_total), (0, 0));
}

#[test]
fn the_icon_of_a_package_comes_from_the_resources_of_the_repository_or_the_installed_folder_and_the_others_have_none() {
    let (root, setup) = served("icons");
    super::scenes::write_icons(&setup, &[("org.example.fancy", [196, 90, 70]), ("org.example.damaged", [1, 2, 3])]);
    let installed = root.join("3rdparty/resources/org_example_fab");
    std::fs::create_dir_all(&installed).unwrap();
    std::fs::write(installed.join("icon.png"), super::scenes::icon_png([90, 170, 110])).unwrap();
    let broken = root.join("3rdparty/resources/org_example_broken");
    std::fs::create_dir_all(&broken).unwrap();
    std::fs::write(broken.join("icon.png"), b"not a png").unwrap();
    let mut s = State::blank();
    s.open_pcm_with(setup);
    let pcm = s.pcm.as_ref().unwrap();
    assert!(pcm.icon("org.example.fancy").is_some(), "the repository icon");
    assert!(pcm.icon("org.example.fab").is_some(), "the installed icon shows in the repository list too");
    assert!(pcm.icon("org.example.connectors").is_none() && pcm.icon("org.example.broken").is_none());
    let mut s = s;
    s.pcm_category(Category::Installed);
    let pcm = s.pcm.as_ref().unwrap();
    assert!(pcm.icon("org.example.fancy").is_none() && pcm.icon("org.example.fab").is_some());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_packages_of_a_repository_on_a_local_server_sort_into_the_categories() {
    let (mut s, root) = opened("categories");
    let pcm = s.pcm.as_ref().unwrap();
    assert!(!pcm.loading && pcm.status.is_none(), "{:?}", pcm.status);
    let counts: Vec<usize> = Category::ALL.iter().map(|c| pcm.count(*c)).collect();
    assert_eq!(counts, [1, 1, 3, 1, 1, 0, 0]);
    assert_eq!(pcm.rows().len(), 3, "the dialog opens on the libraries");
    s.pcm_category(Category::Fab);
    assert_eq!(s.pcm.as_ref().unwrap().selected.as_deref(), Some("org.example.fab"));
    s.pcm_category(Category::Libraries);
    s.pcm.as_mut().unwrap().filter.replace_text("sockets");
    s.pcm_filter_changed();
    let ids: Vec<_> = s.pcm.as_ref().unwrap().rows().iter().map(|row| row.package.identifier.clone()).collect();
    assert_eq!(ids, ["org.example.connectors"], "a filter of three letters ranks and hides packages");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_pending_install_runs_in_the_progress_dialog_and_lands_in_the_third_party_folder() {
    let (mut s, root) = opened("install");
    pick(&mut s, Category::Libraries, "org.example.fancy", "1.1.0");
    s.pcm_run_action(false);
    let pcm = s.pcm.as_ref().unwrap();
    assert_eq!(pcm.pending.len(), 1);
    assert_eq!(pcm.pending[0].kind, Kind::Install);
    assert_eq!(pcm.state_of(pcm.selected_row().unwrap()), PackageState::PendingInstall);
    assert!(!installed_file(&root).exists(), "nothing runs before Apply");
    s.pcm_apply();
    let pcm = s.pcm.as_ref().unwrap();
    let progress = pcm.progress.as_ref().expect("the progress dialog opens");
    assert!(progress.finished, "{:?}", progress.reports);
    assert_eq!(progress.steps, [("Install Fancy Footprints".to_owned(), super::Step::Done)]);
    assert!(pcm.pending.is_empty());
    assert_eq!(std::fs::read_to_string(installed_file(&root)).unwrap(), "(footprint \"A2\")");
    assert_eq!(pcm.count(Category::Installed), 1);
    s.pcm_finish_progress();
    assert!(s.pcm.as_ref().unwrap().progress.is_none());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_all_and_uninstall_follow_the_installed_version() {
    let (mut s, root) = opened("update");
    pick(&mut s, Category::Libraries, "org.example.fancy", "1.0.0");
    s.pcm_run_action(false);
    s.pcm_apply();
    s.pcm_finish_progress();
    assert_eq!(std::fs::read_to_string(installed_file(&root)).unwrap(), "(footprint \"A\")");
    let pcm = s.pcm.as_ref().unwrap();
    assert_eq!(pcm.state_of(pcm.selected_row().unwrap()), PackageState::UpdateAvailable);
    assert_eq!(pcm.updatable().len(), 1);
    s.pcm_update_all();
    assert_eq!(s.pcm.as_ref().unwrap().pending[0].kind, Kind::Update);
    s.pcm_apply();
    s.pcm_finish_progress();
    assert_eq!(std::fs::read_to_string(installed_file(&root)).unwrap(), "(footprint \"A2\")");
    s.pcm_select_version("1.1.0");
    let pcm = s.pcm.as_ref().unwrap();
    assert_eq!(pcm.action_for(pcm.selected_row().unwrap(), "1.1.0"), Some(Kind::Uninstall));
    s.pcm_run_action(false);
    s.pcm_apply();
    s.pcm_finish_progress();
    assert!(!installed_file(&root).exists());
    assert_eq!(s.pcm.as_ref().unwrap().count(Category::Installed), 0);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn an_incompatible_version_asks_twice_and_a_pending_change_asks_before_the_dialog_closes() {
    let (mut s, root) = opened("confirm");
    pick(&mut s, Category::Libraries, "org.example.fancy", "2.0.0");
    s.pcm_run_action(false);
    let pcm = s.pcm.as_ref().unwrap();
    assert!(pcm.pending.is_empty() && pcm.status.as_ref().is_some_and(|(_, error)| *error));
    s.pcm_run_action(false);
    assert_eq!(s.pcm.as_ref().unwrap().pending.len(), 1, "the second press installs the incompatible version");
    s.close_pcm();
    assert!(s.pcm.as_ref().unwrap().confirm_close, "a pending change asks first");
    s.pcm_keep_open();
    s.pcm_discard(Some(0));
    s.close_pcm();
    assert!(s.pcm.is_none());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_download_keeps_the_file_only_when_the_hash_matches() {
    let (s, root) = opened("download");
    let row = s.pcm.as_ref().unwrap().rows().into_iter().find(|row| row.package.identifier == "org.example.fancy").unwrap().clone();
    let version = row.package.versions.iter().find(|v| v.download_url.is_some()).unwrap();
    let url = version.download_url.clone().unwrap();
    let file = root.join("saved.zip");
    super::work::download_to(&url, version.download_sha256.as_deref(), &file).unwrap();
    assert_eq!(std::fs::read(&file).unwrap().len() as u64, version.download_size.unwrap());
    std::fs::remove_file(&file).unwrap();
    let wrong = "0".repeat(64);
    assert!(super::work::download_to(&url, Some(&wrong), &file).unwrap_err().contains("hash does not match"));
    assert!(!file.exists(), "a mismatch writes no file");
    assert!(super::work::download_to(&format!("{}x", url), None, &file).is_err());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_package_archive_installs_from_a_file() {
    let (mut s, root) = opened("archive");
    let archive = root.join("fancy.zip");
    std::fs::write(&archive, package_zip("org.example.fancy", "Fancy Footprints", "1.0.0", &[("footprints/Fancy.pretty/A.kicad_mod", "(footprint \"A\")")])).unwrap();
    s.pcm_install_file(archive);
    let pcm = s.pcm.as_ref().unwrap();
    assert!(pcm.progress.as_ref().unwrap().finished);
    assert_eq!(std::fs::read_to_string(installed_file(&root)).unwrap(), "(footprint \"A\")");
    assert_eq!(pcm.count(Category::Installed), 1);
    s.pcm_finish_progress();
    s.pcm_install_file(root.join("missing.zip"));
    let progress = s.pcm.as_ref().unwrap().progress.as_ref().unwrap();
    assert_eq!(progress.steps[0].1, super::Step::Failed);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_repository_list_removes_adds_by_url_and_reloads_on_save() {
    let (mut s, root) = opened("repositories");
    let url = s.pcm.as_ref().unwrap().repositories[0].2.clone();
    s.pcm_manage_open();
    s.pcm_manage_remove();
    assert!(s.pcm.as_ref().unwrap().manage.as_ref().unwrap().rows.is_empty());
    s.pcm_manage_add(Some(url.clone()));
    let manage = s.pcm.as_ref().unwrap().manage.as_ref().unwrap();
    assert_eq!(manage.rows, [("Example repository".to_owned(), url.clone())], "the name comes from the repository file");
    s.pcm_manage_add(Some(url.clone()));
    assert_eq!(s.pcm.as_ref().unwrap().manage.as_ref().unwrap().rows.len(), 1, "the same url is not added twice");
    s.pcm_manage_add(Some(format!("{url}.missing")));
    assert!(s.pcm.as_ref().unwrap().manage.as_ref().unwrap().error.is_some());
    s.pcm_manage_save();
    let pcm = s.pcm.as_ref().unwrap();
    assert!(pcm.manage.is_none());
    assert_eq!(pcm.repositories.len(), 1);
    assert_eq!(pcm.count(Category::Libraries), 3);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn an_install_adds_the_library_to_the_global_table_and_an_uninstall_removes_the_row() {
    use kelvin_engine::project::library_table::{LibraryTable, LibraryTableType};
    let (mut s, root) = opened("library-table");
    let table = root.join("settings").join("fp-lib-table");
    std::fs::create_dir_all(table.parent().unwrap()).unwrap();
    std::fs::write(&table, LibraryTable { table_type: LibraryTableType::Footprint, version: Some(7), rows: Vec::new() }.write()).unwrap();
    let rows = || LibraryTable::read(&table, LibraryTableType::Footprint).unwrap().rows;
    pick(&mut s, Category::Libraries, "org.example.fancy", "1.1.0");
    s.pcm_run_action(false);
    s.pcm_apply();
    s.pcm_finish_progress();
    let added = rows();
    assert_eq!(added.len(), 1);
    assert_eq!((added[0].nickname.as_str(), added[0].uri.as_str()), ("PCM_Fancy", "${KICAD10_3RD_PARTY}/footprints/org_example_fancy/Fancy.pretty"));
    s.pcm_select_version("1.1.0");
    s.pcm_run_action(false);
    s.pcm_apply();
    s.pcm_finish_progress();
    assert!(rows().is_empty(), "the folder is gone, so the row goes");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn kicad_control_plugincontentmanager_is_a_manager_action_on_control_m_and_the_dialog_opens_from_a_setup() {
    use crate::shell::keymap::{Action, Scope};
    let (s, _root) = opened("action-row");
    let binding = s.keymap.binding(Action::PluginContentManager);
    assert_eq!((binding.id, binding.scope), ("kicad.Control.pluginContentManager", Scope::Manager));
    assert_eq!(s.keymap.caps(Action::PluginContentManager).last().map(String::as_str), Some("M"));
    assert!(s.pcm.is_some(), "the dialog that the action opens is on screen");
}
