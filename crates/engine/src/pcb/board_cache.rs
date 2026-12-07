use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use super::board::Board;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reader {
    Strict,
    Lossy,
}

struct Entry {
    length: u64,
    modified: Option<SystemTime>,
    board: Board,
}

static PARSED: Mutex<Option<HashMap<(PathBuf, Reader), Entry>>> = Mutex::new(None);

pub struct BoardCacheScope(());

impl BoardCacheScope {
    pub fn open() -> BoardCacheScope {
        *PARSED.lock().expect("no thread panics while it holds the board cache") = Some(HashMap::new());
        BoardCacheScope(())
    }

    pub fn forget_all(&self) {
        if let Some(entries) = PARSED.lock().expect("no thread panics while it holds the board cache").as_mut() {
            entries.clear();
        }
    }
}

impl Drop for BoardCacheScope {
    fn drop(&mut self) {
        *PARSED.lock().expect("no thread panics while it holds the board cache") = None;
    }
}

pub fn parse_cached<E>(path: &Path, reader: Reader, parse: impl FnOnce() -> Result<Board, E>) -> Result<Board, E> {
    let key = match std::fs::metadata(path) {
        Ok(meta) if PARSED.lock().expect("no thread panics while it holds the board cache").is_some() => {
            std::path::absolute(path).ok().map(|absolute| (absolute, meta.len(), meta.modified().ok()))
        }
        _ => None,
    };
    let Some((absolute, length, modified)) = key else { return parse() };
    if let Some(entries) = PARSED.lock().expect("no thread panics while it holds the board cache").as_ref() {
        if let Some(entry) = entries.get(&(absolute.clone(), reader)) {
            if entry.length == length && entry.modified == modified && modified.is_some() {
                return Ok(entry.board.clone());
            }
        }
    }
    let board = parse()?;
    if let Some(entries) = PARSED.lock().expect("no thread panics while it holds the board cache").as_mut() {
        entries.insert((absolute, reader), Entry { length, modified, board: board.clone() });
    }
    Ok(board)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::pcb::{parse_board, write_board};

    fn parse_file(path: &Path, calls: &Cell<u32>) -> Result<Board, String> {
        parse_cached(path, Reader::Strict, || {
            calls.set(calls.get() + 1);
            std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|text| parse_board(&text).map_err(|e| e.to_string()))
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
        drop(scope);
        parse_file(&path, &calls).unwrap();
        parse_file(&path, &calls).unwrap();
        assert_eq!(calls.get(), 5);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
