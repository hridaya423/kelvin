use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use super::board::Board;

struct Entry {
    length: u64,
    modified: Option<SystemTime>,
    board: Board,
}

#[derive(Default)]
struct Cache {
    entries: HashMap<PathBuf, Entry>,
    no_later_reader: bool,
}

static PARSED: Mutex<Option<Cache>> = Mutex::new(None);

fn parsed() -> std::sync::MutexGuard<'static, Option<Cache>> {
    PARSED.lock().expect("no thread panics while it holds the board cache")
}

pub struct BoardCacheScope(());

impl BoardCacheScope {
    pub fn open() -> BoardCacheScope {
        *parsed() = Some(Cache::default());
        BoardCacheScope(())
    }

    pub fn forget_all(&self) {
        if let Some(cache) = parsed().as_mut() {
            cache.entries.clear();
        }
    }

    pub fn no_later_reader(&self) {
        if let Some(cache) = parsed().as_mut() {
            cache.no_later_reader = true;
        }
    }
}

impl Drop for BoardCacheScope {
    fn drop(&mut self) {
        *parsed() = None;
    }
}

pub fn parse_cached<E>(path: &Path, parse: impl FnOnce() -> Result<(Board, bool), E>) -> Result<Board, E> {
    let key = match std::fs::metadata(path) {
        Ok(meta) if parsed().is_some() => std::path::absolute(path).ok().zip(meta.modified().ok()).map(|(absolute, modified)| (absolute, meta.len(), Some(modified))),
        _ => None,
    };
    let Some((absolute, length, modified)) = key else { return parse().map(|(board, _)| board) };
    if let Some(cache) = parsed().as_mut() {
        let unchanged = cache.entries.get(&absolute).is_some_and(|entry| entry.length == length && entry.modified == modified);
        if unchanged {
            if cache.no_later_reader {
                return Ok(cache.entries.remove(&absolute).expect("the entry that was just found").board);
            }
            return Ok(cache.entries[&absolute].board.clone());
        }
        cache.entries.remove(&absolute);
    }
    let (board, same_for_every_reader) = parse()?;
    if let Some(cache) = parsed().as_mut() {
        if same_for_every_reader && !cache.no_later_reader {
            cache.entries.insert(absolute, Entry { length, modified, board: board.clone() });
        }
    }
    Ok(board)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::pcb::{parse_board, write_board};

    fn parse_file(path: &Path, calls: &Cell<u32>) -> Result<Board, String> {
        parse_cached(path, || {
            calls.set(calls.get() + 1);
            std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|text| parse_board(&text).map(|board| (board, true)).map_err(|e| e.to_string()))
        })
    }

    #[test]
    fn a_job_that_changes_its_board_does_not_change_the_next_jobs_board() {
        let dir = std::env::temp_dir().join(format!("kelvin-board-cache-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cached.kicad_pcb");
        std::fs::write(&path, write_board(&Board::default())).unwrap();
        let calls = Cell::new(0);
        let scope = BoardCacheScope::open();
        let pristine = write_board(&parse_file(&path, &calls).unwrap());
        let mut first = parse_file(&path, &calls).unwrap();
        first.current_variant = "changed".to_string();
        first.design.max_error = 7;
        first.nets.push("leaked".to_string());
        first.footprints.push(Default::default());
        first.zones.clear();
        first.tracks.clear();
        let second = parse_file(&path, &calls).unwrap();
        assert_eq!(calls.get(), 1);
        assert_eq!(write_board(&second), pristine);
        assert_ne!(write_board(&first), pristine);
        scope.forget_all();
        parse_file(&path, &calls).unwrap();
        assert_eq!(calls.get(), 2);
        std::fs::write(&path, format!("{}\n", write_board(&Board::default()))).unwrap();
        parse_file(&path, &calls).unwrap();
        assert_eq!(calls.get(), 3);
        scope.no_later_reader();
        parse_file(&path, &calls).unwrap();
        assert_eq!(calls.get(), 3);
        parse_file(&path, &calls).unwrap();
        parse_file(&path, &calls).unwrap();
        assert_eq!(calls.get(), 5);
        drop(scope);
        parse_file(&path, &calls).unwrap();
        parse_file(&path, &calls).unwrap();
        assert_eq!(calls.get(), 7);
        let scope = BoardCacheScope::open();
        let lossy = || parse_cached(&path, || parse_board(&write_board(&Board::default())).map(|board| (board, false)).map_err(|e| e.to_string()));
        lossy().unwrap();
        parse_file(&path, &calls).unwrap();
        assert_eq!(calls.get(), 8, "a board read with replaced bytes is not shared");
        drop(scope);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
