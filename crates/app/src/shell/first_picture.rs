use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::SystemTime;

use kelvin_app::canvas::picture::Capture;
use kelvin_engine::cache::{Cache, Key, kpic};
use rune::{El, Pixels, Waker, el};

use super::open::{self, Look};
use crate::theme::motion;

const SIDE_EXTENSIONS: [&str; 4] = ["kicad_pro", "kicad_prl", "kicad_wks", "kicad_dru"];

struct Entry {
    cache: Cache,
    key: Key,
    project: PathBuf,
    looks: String,
}

type Found = (Entry, Option<kpic::Picture>);

pub struct Shown {
    pixels: Pixels,
    points: [f32; 2],
}

impl Shown {
    pub fn new(picture: kpic::Picture) -> Shown {
        let pixels = Pixels::new();
        pixels.set(picture.size[0], picture.size[1], picture.rgba);
        Shown { pixels, points: [picture.points[0] as f32, picture.points[1] as f32] }
    }

    pub fn view(&self) -> El {
        let [width, height] = self.points;
        el().size(width, height).pixels(&self.pixels).key("first-picture").transition(motion::at_once()).role("img").label("The board as it was drawn when it was last opened")
    }
}

#[derive(Default)]
pub struct Lookup {
    found: Option<Receiver<Found>>,
    missing: Option<Entry>,
    pub shown: Option<Shown>,
}

fn looks(look: &Look) -> String {
    let theme: Option<BTreeMap<i32, String>> = look.theme.as_ref().map(|theme| theme.iter().map(|(layer, color)| (*layer, format!("{color:?}"))).collect());
    format!("{:?} {theme:?} {:?} {:?} {:?} {} {}", look.palette, look.display, look.hi_contrast_factor, look.viewport, look.ratsnest_global, look.ratsnest_curved)
}

fn file_identity(path: &Path) -> String {
    let meta = std::fs::metadata(path).ok();
    let modified = meta.as_ref().and_then(|meta| meta.modified().ok()).and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(0, |since| since.as_nanos());
    format!("{} {} {modified}", path.display(), meta.map_or(0, |meta| meta.len()))
}

fn font_inputs(board: &[u8]) -> Vec<(String, Vec<u8>)> {
    const FACE: &str = "(face \"";
    let text = kelvin_engine::richio::utf8_text(board);
    let mut names: Vec<&str> = text.match_indices(FACE).filter_map(|(at, _)| text[at + FACE.len()..].split('"').next()).collect();
    names.sort_unstable();
    names.dedup();
    let mut inputs = Vec::new();
    for name in names {
        for (bold, italic) in [(false, false), (true, false), (false, true), (true, true)] {
            let found = kelvin_engine::font::fontconfig::find_font(name, bold, italic, &[]);
            let identity = found.map_or_else(String::new, |font| format!("{} {}", file_identity(&font.file), font.face_index));
            inputs.push((format!("font {name} {bold} {italic}"), identity.into_bytes()));
        }
    }
    inputs
}

fn key(project: &Path, looks: &str) -> Option<Key> {
    let board = std::fs::read(project.with_extension("kicad_pcb")).ok()?;
    kelvin_engine::trace::mark("first picture: board read");
    let mut inputs: Vec<(String, Vec<u8>)> = std::fs::read_dir(project.parent()?)
        .ok()?
        .flatten()
        .filter(|entry| entry.path().extension().and_then(|extension| extension.to_str()).is_some_and(|extension| SIDE_EXTENSIONS.contains(&extension)))
        .filter_map(|entry| Some((entry.file_name().to_string_lossy().into_owned(), std::fs::read(entry.path()).ok()?)))
        .collect();
    inputs.sort();
    if let Some(sheet) = kelvin_engine::project::Project::open(project).ok().and_then(|opened| opened.board_drawing_sheet_file) {
        inputs.push((format!("sheet {}", sheet.display()), std::fs::read(&sheet).unwrap_or_default()));
    }
    inputs.extend(font_inputs(&board));
    kelvin_engine::trace::mark("first picture: inputs");
    inputs.push(("looks".into(), looks.as_bytes().to_vec()));
    inputs.push(("board".into(), board));
    let borrowed: Vec<(&str, &[u8])> = inputs.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice())).collect();
    Some(kpic::key(&borrowed))
}

fn find(path: &Path, looks: String) -> Option<Found> {
    let cache = Cache::open()?;
    let project = open::project_file(path).ok()?;
    let key = key(&project, &looks)?;
    kelvin_engine::trace::mark("first picture: key");
    let picture = kpic::load(&cache, &key).ok();
    kelvin_engine::trace::mark("first picture: read");
    Some((Entry { cache, key, project, looks }, picture))
}

impl Lookup {
    pub fn start(path: &Path, look: &Look, waker: Waker) -> Lookup {
        let (send, receive) = channel();
        let (path, looks) = (path.to_path_buf(), looks(look));
        let spawned = std::thread::Builder::new().name("kelvin-first-picture".into()).spawn(move || {
            if let Some(found) = find(&path, looks) {
                if send.send(found).is_ok() {
                    waker();
                }
            }
        });
        Lookup { found: spawned.ok().map(|_| receive), ..Lookup::default() }
    }

    pub fn poll(&mut self) -> bool {
        let Some((entry, picture)) = self.found.as_ref().and_then(|found| found.try_recv().ok()) else { return false };
        self.found = None;
        match picture {
            Some(picture) => {
                self.shown = Some(Shown::new(picture));
                kelvin_engine::trace::mark("first picture: shown");
                true
            }
            None => {
                self.missing = Some(entry);
                false
            }
        }
    }

    pub fn capture(&mut self) -> Option<Capture> {
        self.poll();
        let Entry { cache, key: wanted, project, looks } = self.missing.take()?;
        Some(Capture::new(move |size, points, rgba| {
            if key(&project, &looks) == Some(wanted) {
                kpic::store(cache, wanted, kpic::Picture { size, points, rgba });
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::key;

    #[test]
    fn the_picture_key_moves_with_the_board_every_side_file_and_the_looks_and_with_nothing_else() {
        let dir = std::env::temp_dir().join(format!("kelvin-first-picture-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the folder is made");
        let project = dir.join("p.kicad_pro");
        let files = ["p.kicad_pcb", "p.kicad_pro", "p.kicad_prl", "p.kicad_dru", "sheet.kicad_wks"];
        for name in files {
            std::fs::write(dir.join(name), "{}").expect("the file is written");
        }
        let base = key(&project, "light").expect("a key");
        assert_eq!(key(&project, "light"), Some(base));
        assert_ne!(key(&project, "dark"), Some(base), "looks");
        for name in files {
            std::fs::write(dir.join(name), "{ }").expect("the file is changed");
            assert_ne!(key(&project, "light"), Some(base), "{name}");
            std::fs::write(dir.join(name), "{}").expect("the file is restored");
        }
        std::fs::write(dir.join("notes.txt"), "x").expect("an unread file");
        assert_eq!(key(&project, "light"), Some(base));
        std::fs::remove_file(dir.join("p.kicad_pcb")).expect("the board goes");
        assert_eq!(key(&project, "light"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
