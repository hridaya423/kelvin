use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};

use super::*;
use crate::project::backup::sha256_hex;

const CUBE: &[u8] = include_bytes!("step/cube.step");

struct Served {
    body: Vec<u8>,
    sha256: String,
}

fn serve(files: HashMap<String, Served>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a local port");
    let base = format!("http://{}/files/", listener.local_addr().expect("an address"));
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream);
            let mut request = String::new();
            if reader.read_line(&mut request).is_err() {
                continue;
            }
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|read| read > 2) {
                line.clear();
            }
            let target = request.split_whitespace().nth(1).unwrap_or("");
            let relative = target.trim_start_matches("/files/").split("/raw?").next().unwrap_or("").replace("%2F", "/");
            let mut stream = reader.into_inner();
            let reply = match files.get(&relative) {
                Some(file) => {
                    let mut head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nx-gitlab-size: {}\r\nx-gitlab-content-sha256: {}\r\n\r\n", file.body.len(), file.body.len(), file.sha256).into_bytes();
                    head.extend_from_slice(&file.body);
                    head
                }
                None => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_vec(),
            };
            let _ = stream.write_all(&reply);
        }
    });
    base
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kelvin-stock-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn wanted(relative: &str, names: &[&str]) -> Wanted {
    Wanted { relative: relative.to_owned(), names: names.iter().map(|name| (*name).to_owned()).collect(), parts: vec!["U1".to_owned()] }
}

fn leftovers(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.path().is_dir() {
            found.extend(leftovers(&entry.path()));
        } else if entry.file_name().to_string_lossy().contains(PARTIAL) {
            found.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    found
}

#[test]
fn a_fetch_keeps_only_verified_readable_models_and_the_board_then_finds_them() {
    let good = sha256_hex(CUBE);
    let junk = b"ISO-10303-21; not a model".to_vec();
    let mut files = HashMap::new();
    files.insert("Lib.3dshapes/Cube.step".to_owned(), Served { body: CUBE.to_vec(), sha256: good.clone() });
    files.insert("Lib.3dshapes/Twin.step".to_owned(), Served { body: CUBE.to_vec(), sha256: good.clone() });
    files.insert("Lib.3dshapes/Tampered.step".to_owned(), Served { body: CUBE.to_vec(), sha256: sha256_hex(b"other") });
    files.insert("Lib.3dshapes/Junk.step".to_owned(), Served { sha256: sha256_hex(&junk), body: junk });
    let source = Source { base: serve(files), tag: LIBRARY_TAG.to_owned() };
    let dir = scratch("fetch");
    let plan = Plan {
        wanted: vec![wanted("Lib.3dshapes/Cube.step", &["Cube.step"]), wanted("Lib.3dshapes/Twin.wrl", &[]), wanted("Lib.3dshapes/Tampered.step", &[]), wanted("Lib.3dshapes/Junk.step", &[]), wanted("Lib.3dshapes/Gone.step", &[])],
        unmatched: Vec::new(),
    };
    let steps = Mutex::new(Vec::new());
    let outcome = fetch(&plan, &source, &dir, &[], &AtomicBool::new(false), &|done, total| steps.lock().unwrap().push((done, total)));

    let fetched: Vec<&str> = outcome.fetched.iter().map(|file| file.relative.as_str()).collect();
    assert_eq!(fetched, ["Lib.3dshapes/Cube.step", "Lib.3dshapes/Twin.step"], "a missing .wrl falls back to the .step of the same name");
    assert_eq!(outcome.fetched[0].sha256, good);
    let reasons: Vec<(&str, &str)> = outcome.failed.iter().map(|(relative, reason)| (relative.as_str(), reason.as_str())).collect();
    assert_eq!(
        reasons,
        [
            ("Lib.3dshapes/Tampered.step", "the download does not match the library's checksum"),
            ("Lib.3dshapes/Junk.step", "the download is not a readable 3D model"),
            ("Lib.3dshapes/Gone.step", "not in KiCad's model library 10.0.8"),
        ]
    );
    assert!(!outcome.offline());
    assert_eq!(steps.lock().unwrap().last(), Some(&(5, 5)));
    assert!(leftovers(&dir).is_empty(), "{:?}", leftovers(&dir));
    assert!(!dir.join("Lib.3dshapes/Tampered.step").exists() && !dir.join("Lib.3dshapes/Junk.step").exists());

    let cache = ModelCache::new(None, &dir).with_stock_models(&dir);
    assert_eq!(cache.resolve_loadable("${ANT3DMDL}/Cube.step", ""), Some(dir.join("Lib.3dshapes/Cube.step")), "a fetched name stands in for the private library's file");
    assert_eq!(cache.resolve_loadable("${KICAD10_3DMODEL_DIR}/Lib.3dshapes/Twin.wrl", ""), Some(dir.join("Lib.3dshapes/Twin.step")));
    assert_eq!(cache.resolve_loadable("${ANT3DMDL}/Twin.step", ""), None, "only names that the plan matched are taken");
    assert_eq!(ModelCache::new(None, &dir).resolve_loadable("${ANT3DMDL}/Cube.step", ""), None, "KiCad's own resolution is unchanged");
    assert!(cache.absent_from_stock_library("Lib.3dshapes/Gone.step") && !cache.absent_from_stock_library("Lib.3dshapes/Junk.step"), "only a model the library lacks is kept out of the next plan");

    let again = fetch(&plan, &source, &dir, &[], &AtomicBool::new(false), &|_, _| {});
    assert_eq!((again.fetched.len(), again.present), (0, 2), "what is cached is not fetched again");

    let size = cache_size(&dir);
    assert!(size > 2 * CUBE.len() as u64, "{size}");
    assert_eq!(clear(&dir).expect("the cache is cleared"), size);
    assert!(!dir.exists());
    assert_eq!(cache_size(&dir), 0);
}

#[test]
fn offline_a_fetch_writes_nothing_and_says_so() {
    let dir = scratch("offline");
    let source = Source { base: format!("https://{}/files/", crate::offline::SELF_TEST_HOST), tag: LIBRARY_TAG.to_owned() };
    crate::offline::forbid_network();
    let outcome = fetch(&Plan { wanted: vec![wanted("Lib.3dshapes/Cube.step", &["Cube.step"])], unmatched: Vec::new() }, &source, &dir, &[], &AtomicBool::new(false), &|_, _| {});
    assert!(outcome.offline(), "{outcome:?}");
    assert!(outcome.failed[0].1.contains("Network access is off"), "{outcome:?}");
    assert!(!dir.exists());
}

#[test]
fn a_private_model_name_finds_the_stock_model_of_the_footprint_with_that_name() {
    let root = scratch("footprints");
    let library = root.join("Resistor_SMD.pretty");
    fs::create_dir_all(&library).unwrap();
    fs::write(library.join("R_0402_1005Metric.kicad_mod"), "(footprint \"R_0402_1005Metric\"\n\t(model \"${KICAD10_3DMODEL_DIR}/Resistor_SMD.3dshapes/R_0402_1005Metric.step\"\n\t\t(offset (xyz 0 0 0))))").unwrap();
    fs::write(library.join("Odd.kicad_mod"), "(footprint \"Odd\" (model \"${KICAD10_3DMODEL_DIR}/Resistor_SMD.3dshapes/Other.step\"))").unwrap();
    let libraries = footprint_libraries(&root);
    assert_eq!(stock_model_named(&libraries, "R_0402_1005Metric.step").as_deref(), Some("Resistor_SMD.3dshapes/R_0402_1005Metric.step"));
    assert_eq!(stock_model_named(&libraries, "R_0402_1005Metric.wrl").as_deref(), Some("Resistor_SMD.3dshapes/R_0402_1005Metric.wrl"));
    assert_eq!(stock_model_named(&libraries, "r_0402_1005metric.step"), None, "names match exactly");
    assert_eq!(stock_model_named(&libraries, "Odd.step"), None, "a footprint whose model has another name is no match");
    assert_eq!(Source::kicad().url("Resistor_SMD.3dshapes/R 1.step"), format!("{REPOSITORY}Resistor_SMD.3dshapes%2FR%201.step/raw?ref=10.0.8"));
    let _ = fs::remove_dir_all(&root);
}
