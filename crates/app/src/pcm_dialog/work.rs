// Port of KiCad 10.0.8 kicad/pcm/pcm_task_manager.cpp (RunQueue, DownloadAndInstall, Uninstall, InstallFromFile) and kicad/pcm/dialogs/dialog_pcm.cpp (setRepositoryData, setInstalledPackages) on a worker thread.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use kelvin_engine::project::archiver::Report;
use kelvin_engine::project::backup::sha256_hex;
use kelvin_engine::project::env_vars::{Environment, versioned_env_var_name};
use kelvin_engine::project::history::ManagerSettings;
use kelvin_engine::project::pcm::{ContentManager, PackageState, download, third_party_path, user_cache_path};
use kelvin_engine::project::pcm_data::PackageType;
use kelvin_engine::project::pcm_libraries::load_global_tables;
use kelvin_engine::project::user_settings_dir;

use super::{Kind, Pcm, Pending, Row, Step};
use crate::shell::State;

const DOWNLOAD_LIMIT: u64 = 1 << 30;
const MIN_SHOWN_DOWNLOAD: u64 = 1024;
const REPORT_EVERY: std::time::Duration = std::time::Duration::from_millis(250);

#[derive(Clone, Debug)]
pub struct Setup {
    pub third_party: PathBuf,
    pub settings_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub repositories: Vec<(String, String)>,
}

impl Setup {
    pub fn from_environment() -> Result<Setup, String> {
        let third_party = third_party_path(&Environment::from_process()).ok_or("KiCad's documents folder is unknown.")?;
        let settings_dir = user_settings_dir().ok_or("KiCad's settings folder is unknown.")?;
        let cache_dir = user_cache_path().ok_or("KiCad's cache folder is unknown.")?;
        Ok(Setup { third_party, settings_dir, cache_dir, repositories: repository_list() })
    }

    pub fn update_library_tables(&self) {
        let mut environment = Environment::new();
        environment.set(&versioned_env_var_name("3RD_PARTY"), &self.third_party.to_string_lossy());
        let _ = load_global_tables(&self.settings_dir, &environment);
    }

    pub fn manager(&self) -> (ContentManager, Vec<Report>) {
        let (mut manager, reports) = ContentManager::new(self.third_party.clone(), self.settings_dir.clone(), self.cache_dir.clone());
        manager.set_repository_list(&self.repositories);
        (manager, reports)
    }
}

pub fn repository_list() -> Vec<(String, String)> {
    let settings = ManagerSettings::load();
    settings.settings.values.pcm_repositories.as_array().into_iter().flatten().filter_map(|r| Some((r["name"].as_str()?.to_string(), r["url"].as_str()?.to_string()))).collect()
}

pub enum Job {
    Load { repository: String, discard: bool },
    Apply(Vec<Pending>),
    InstallFile(PathBuf),
    Fetch(String),
}

pub enum Message {
    Loaded { repository: String, result: Result<Vec<Row>, String>, reports: Vec<Report>, icons: BTreeMap<String, Vec<u8>> },
    Step { index: usize, step: Step, reports: Vec<Report> },
    Bytes { downloaded: u64, total: u64 },
    Applied { installed: Vec<Row>, icons: BTreeMap<String, Vec<u8>> },
    Fetched { url: String, result: Result<String, String> },
}

pub fn installed_rows(setup: &Setup) -> Vec<Row> {
    let (mut manager, _) = setup.manager();
    let entries: Vec<_> = manager.installed_packages().into_iter().cloned().collect();
    entries
        .into_iter()
        .map(|entry| {
            let state = manager.package_state(&entry.repository_id, &entry.package.identifier);
            let update = (state == PackageState::UpdateAvailable).then(|| manager.package_update_version(&entry.package)).flatten();
            Row { package: entry.package, state, current: entry.current_version, update, pinned: entry.pinned, repository_id: entry.repository_id, repository_name: entry.repository_name }
        })
        .collect()
}

pub fn installed_icons(setup: &Setup) -> BTreeMap<String, Vec<u8>> {
    setup.manager().0.installed_package_icons()
}

fn load(setup: &Setup, repository: &str, discard: bool) -> (Result<Vec<Row>, String>, Vec<Report>) {
    let (mut manager, mut reports) = setup.manager();
    if discard {
        manager.discard_repository_cache(repository);
    }
    match manager.cache_repository(repository) {
        Ok(more) => reports.extend(more),
        Err(error) => return (Err(error.to_string()), reports),
    }
    let name = manager.repositories.iter().find(|(id, ..)| id == repository).map(|(_, name, _)| name.clone()).unwrap_or_default();
    let packages: Vec<_> = manager.repository_packages(repository).to_vec();
    let rows = packages
        .into_iter()
        .filter(|package| package.kind != PackageType::Invalid)
        .map(|package| {
            let state = manager.package_state(repository, &package.identifier);
            let entry = manager.installed.get(&package.identifier);
            let (current, pinned) = entry.map(|e| (e.current_version.clone(), e.pinned)).unwrap_or_default();
            let update = (state == PackageState::UpdateAvailable).then(|| manager.package_update_version(&package)).flatten();
            Row { package, state, current, update, pinned, repository_id: repository.to_owned(), repository_name: name.clone() }
        })
        .collect();
    (Ok(rows), reports)
}

fn apply(setup: &Setup, queue: &[Pending], tx: &Sender<Message>) {
    let (mut manager, _) = setup.manager();
    let mut cached: Vec<String> = Vec::new();
    for (index, action) in queue.iter().enumerate() {
        let _ = tx.send(Message::Step { index, step: Step::Running, reports: Vec::new() });
        let outcome: Result<Vec<Report>, String> = match action.kind {
            Kind::Uninstall => Ok(manager.uninstall(&action.package.identifier)),
            Kind::Install | Kind::Update => {
                let ready = cached.contains(&action.repository_id) || manager.cache_repository(&action.repository_id).map(|_| cached.push(action.repository_id.clone())).map_err(|e| e.to_string()).is_ok();
                if ready {
                    let mut latest = (0u64, 0u64);
                    let mut last_sent = std::time::Instant::now();
                    let outcome = manager
                        .download_and_install_with_progress(&action.repository_id, &action.package.identifier, &action.version, action.kind == Kind::Update, &mut |done, total| {
                            latest = (done, total.unwrap_or(0));
                            if latest.1 > MIN_SHOWN_DOWNLOAD && last_sent.elapsed() >= REPORT_EVERY {
                                last_sent = std::time::Instant::now();
                                let _ = tx.send(Message::Bytes { downloaded: done, total: latest.1 });
                            }
                        })
                        .map_err(|e| e.to_string());
                    if latest.1 > MIN_SHOWN_DOWNLOAD {
                        let _ = tx.send(Message::Bytes { downloaded: latest.1, total: latest.1 });
                    }
                    outcome
                } else {
                    Err(format!("Unable to read the repository '{}'.", action.repository_name))
                }
            }
        };
        let (step, reports) = match outcome {
            Ok(reports) => (if reports.iter().any(|r| matches!(r, Report::Error(_))) { Step::Failed } else { Step::Done }, reports),
            Err(message) => (Step::Failed, vec![Report::Error(message)]),
        };
        let mut reports = reports;
        if let Err(error) = manager.save_installed_packages() {
            reports.push(Report::Error(format!("Could not save the list of installed packages: {error}")));
        }
        let _ = tx.send(Message::Step { index, step, reports });
    }
    setup.update_library_tables();
    let _ = tx.send(Message::Applied { installed: installed_rows(setup), icons: installed_icons(setup) });
}

fn install_file(setup: &Setup, path: &Path, tx: &Sender<Message>) {
    let (mut manager, _) = setup.manager();
    let _ = tx.send(Message::Step { index: 0, step: Step::Running, reports: Vec::new() });
    let outcome = std::fs::read(path).map_err(|_| "Could not open archive file.".to_owned()).and_then(|bytes| manager.install_from_file(&bytes).map_err(|e| e.to_string()));
    let (step, reports) = match outcome {
        Ok((_, _, reports)) => (if reports.iter().any(|r| matches!(r, Report::Error(_))) { Step::Failed } else { Step::Done }, reports),
        Err(message) => (Step::Failed, vec![Report::Error(message)]),
    };
    let mut reports = reports;
    if let Err(error) = manager.save_installed_packages() {
        reports.push(Report::Error(format!("Could not save the list of installed packages: {error}")));
    }
    let _ = tx.send(Message::Step { index: 0, step, reports });
    setup.update_library_tables();
    let _ = tx.send(Message::Applied { installed: installed_rows(setup), icons: installed_icons(setup) });
}

pub fn spawn(pcm: &mut Pcm, job: Job) {
    let (tx, rx): (Sender<Message>, Receiver<Message>) = channel();
    pcm.inbox = Some(rx);
    let setup = pcm.setup.clone();
    let run = move || match job {
        Job::Load { repository, discard } => {
            let (result, reports) = load(&setup, &repository, discard);
            let icons = if result.is_ok() { setup.manager().0.repository_package_icons(&repository) } else { BTreeMap::new() };
            let _ = tx.send(Message::Loaded { repository, result, reports, icons });
        }
        Job::Apply(queue) => apply(&setup, &queue, &tx),
        Job::InstallFile(path) => install_file(&setup, &path, &tx),
        Job::Fetch(url) => {
            let result = ContentManager::fetch_repository(&url).map(|repository| repository.name).map_err(|e| e.to_string());
            let _ = tx.send(Message::Fetched { url, result });
        }
    };
    if rune::is_headless() || cfg!(test) {
        run();
    } else {
        kelvin_engine::threads::run_on_thread_or_here("kelvin-pcm", run);
    }
}

pub fn download_to(url: &str, hash: Option<&str>, path: &Path) -> Result<(), String> {
    let bytes = download(url, DOWNLOAD_LIMIT).map_err(|e| e.to_string())?;
    if hash.is_some_and(|expected| expected != sha256_hex(&bytes)) {
        return Err("Integrity of the downloaded package could not be verified, the hash does not match. The file is not kept.".to_owned());
    }
    std::fs::write(path, bytes).map_err(|_| format!("Could not write '{}'.", path.display()))
}

pub fn poll(s: &mut State) -> bool {
    if s.pcm.as_ref().is_none_or(|pcm| pcm.inbox.is_none()) {
        return false;
    }
    drain(s)
}

pub fn drain(s: &mut State) -> bool {
    let mut changed = false;
    let mut reload = false;
    loop {
        let Some(pcm) = s.pcm.as_mut() else { return changed };
        let Some(inbox) = pcm.inbox.as_ref() else { break };
        let message = match inbox.try_recv() {
            Ok(message) => message,
            Err(TryRecvError::Empty) => break,
            Err(TryRecvError::Disconnected) => {
                pcm.inbox = None;
                break;
            }
        };
        changed = true;
        match message {
            Message::Loaded { repository, result, reports, icons } => {
                if pcm.repositories.get(pcm.selected_repository).is_some_and(|(id, ..)| *id == repository) {
                    pcm.loading = false;
                    match result {
                        Ok(rows) => {
                            pcm.repository_rows = rows;
                            pcm.repository_icons = super::decode_icons(&icons);
                            pcm.status = reports.iter().find_map(|r| match r {
                                Report::Error(text) => Some((text.clone(), true)),
                                Report::Info(_) => None,
                            });
                            let known = pcm.selected.as_deref().is_some_and(|id| pcm.rows().iter().any(|row| row.package.identifier == id));
                            if !known {
                                pcm.selected = pcm.rows().first().map(|row| row.package.identifier.clone());
                                pcm.version = None;
                            }
                            pcm.sync_version();
                        }
                        Err(message) => {
                            pcm.repository_rows.clear();
                            pcm.status = Some((message, true));
                        }
                    }
                }
            }
            Message::Bytes { downloaded, total } => {
                if let Some(progress) = pcm.progress.as_mut() {
                    progress.download_total = total;
                    progress.downloaded = downloaded.min(total);
                }
            }
            Message::Step { index, step, reports } => {
                if let Some(progress) = pcm.progress.as_mut() {
                    if step == Step::Running {
                        progress.downloaded = 0;
                        progress.download_total = 0;
                    }
                    if let Some(entry) = progress.steps.get_mut(index) {
                        entry.1 = step;
                    }
                    progress.reports.extend(reports);
                }
            }
            Message::Applied { installed, icons } => {
                pcm.installed_rows = installed;
                pcm.installed_icons = super::decode_icons(&icons);
                pcm.pending.clear();
                if let Some(progress) = pcm.progress.as_mut() {
                    progress.finished = true;
                }
                reload = true;
            }
            Message::Fetched { url, result } => super::manage::fetched(pcm, &url, result),
        }
    }
    if reload && s.pcm.is_some() {
        s.pcm_load(false);
    }
    changed
}

pub fn queue_fetch(pcm: &mut Pcm, url: String) {
    spawn(pcm, Job::Fetch(url));
}
