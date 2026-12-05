use std::path::PathBuf;

use super::{TEST_LOCKING, open};
use crate::shell::workspace::close_active as close;
use crate::shell::State;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("kelvin-lock-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_project_owns_its_lock_when_it_is_announced_and_releases_it_when_it_is_closed() {
    TEST_LOCKING.set(true);
    let scratch = Scratch::new("owns");
    let project = scratch.0.join("unversioned.kicad_pro");
    std::fs::write(&project, "{}").unwrap();
    let lock = scratch.0.join("~unversioned.kicad_pro.lck");
    let mut s = State::blank();

    open(&mut s, &project, false);

    assert_eq!(s.manager.project(), Some(project.as_path()), "the project is the one that the shell opens");
    assert_eq!(s.manager.locks.len(), 1, "the manager holds the lock of the announced project");
    assert!(s.manager.locks[0].valid());
    assert!(lock.is_file(), "the lock file stands next to the project");

    close(&mut s);
    assert!(s.manager.locks.is_empty() && !lock.exists(), "closing the project releases the lock");
    TEST_LOCKING.set(false);
}

#[test]
fn a_second_holder_of_a_locked_project_gets_no_valid_lock_and_the_first_lock_stays() {
    TEST_LOCKING.set(true);
    let scratch = Scratch::new("second");
    let project = scratch.0.join("busy.kicad_pro");
    std::fs::write(&project, "{}").unwrap();
    let mut first = State::blank();
    open(&mut first, &project, false);
    assert_eq!(first.manager.locks.len(), 1);

    let lock = kelvin_engine::project::lockfile::Lockfile::new(&project);
    assert!(!lock.valid(), "a second holder does not get a valid lock while the first one has it");
    drop(lock);
    assert!(scratch.0.join("~busy.kicad_pro.lck").is_file(), "the failed attempt leaves the first lock in place");
    TEST_LOCKING.set(false);
}
