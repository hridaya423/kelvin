use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::board::Part;
use super::Verdict;

const LAYERS: [(&str, &[&str], &[&str]); 7] = [
    ("top copper", &["Copper,L1,Top"], &["f_cu", ".gtl"]),
    ("bottom copper", &["Copper,L2,Bot"], &["b_cu", ".gbl"]),
    ("top mask", &["Soldermask,Top"], &["f_mask", ".gts"]),
    ("bottom mask", &["Soldermask,Bot"], &["b_mask", ".gbs"]),
    ("top silkscreen", &["Legend,Top"], &["f_silk", ".gto"]),
    ("bottom silkscreen", &["Legend,Bot"], &["b_silk", ".gbo"]),
    ("outline", &["Profile"], &["edge_cuts", ".gm1", ".gko"]),
];

fn text(path: &Path) -> String {
    fs::read(path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default()
}

fn is_gerber(content: &str) -> bool {
    content.contains("%FS") && content.contains("M02")
}

pub fn gerbers(files: &[PathBuf]) -> Vec<Verdict> {
    let gerbers: Vec<(String, String)> = files
        .iter()
        .map(|path| (path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default(), text(path)))
        .filter(|(_, content)| is_gerber(content))
        .collect();
    LAYERS
        .iter()
        .map(|(layer, functions, names)| {
            let found = gerbers.iter().find(|(name, content)| {
                functions.iter().any(|f| content.contains(&format!("%TF.FileFunction,{f}"))) || names.iter().any(|n| name.contains(n))
            });
            Verdict::new(&format!("gerber {layer}"), found.is_some(), found.map_or("missing".to_string(), |(name, _)| name.clone()))
        })
        .collect()
}

pub fn drills(files: &[PathBuf], holes: usize) -> Verdict {
    let mut hits = 0;
    let mut names = Vec::new();
    for path in files {
        let content = text(path);
        if !content.starts_with("M48") && !content.contains("\nM48") {
            continue;
        }
        names.push(path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        let body = content.split_once("\n%").map_or(content.as_str(), |(_, body)| body);
        hits += body.lines().filter(|line| line.starts_with('X') || line.starts_with("G00X") || (line.starts_with('Y') && line.len() > 1)).count();
    }
    Verdict::new("drill", !names.is_empty() && hits == holes, format!("{hits} hits in {names:?}, board has {holes} holes"))
}

fn csv_files(files: &[PathBuf]) -> Vec<(PathBuf, String)> {
    files.iter().filter(|path| path.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv"))).map(|path| (path.clone(), text(path))).collect()
}

fn references_in(content: &str) -> BTreeSet<String> {
    content
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '#'))
        .filter(|word| {
            let letters = word.trim_end_matches(|c: char| c.is_ascii_digit());
            !letters.is_empty() && letters.len() < word.len() && letters.chars().all(|c| c.is_ascii_uppercase())
        })
        .map(str::to_string)
        .collect()
}

fn expected(parts: &[&Part], excluded: fn(&Part) -> bool) -> BTreeSet<String> {
    parts.iter().filter(|part| !excluded(part)).map(|part| part.reference.clone()).collect()
}

pub fn bom(files: &[PathBuf], parts: &[&Part]) -> Verdict {
    let wanted = expected(parts, |part| part.excluded_from_bom);
    let best = csv_files(files)
        .into_iter()
        .filter(|(_, content)| content.to_lowercase().contains("value"))
        .map(|(path, content)| (path, wanted.difference(&references_in(&content)).cloned().collect::<Vec<_>>()))
        .min_by_key(|(_, missing)| missing.len());
    match best {
        None => Verdict::new("bom", false, "no CSV with a value column in fab/"),
        Some((path, missing)) => Verdict::new("bom", missing.is_empty(), format!("{}: {} of {} parts missing {:?}", path.display(), missing.len(), wanted.len(), missing)),
    }
}

fn numbers(row: &str) -> Vec<f64> {
    row.split([',', ';', '\t']).filter_map(|cell| cell.trim().trim_matches('"').trim_end_matches("mm").parse::<f64>().ok()).collect()
}

pub fn placement(files: &[PathBuf], parts: &[&Part]) -> Verdict {
    let wanted: Vec<&&Part> = parts.iter().filter(|part| !part.excluded_from_pos).collect();
    let mut best: Option<(PathBuf, usize, String)> = None;
    for (path, content) in csv_files(files) {
        let rows: Vec<(String, Vec<f64>)> = content
            .lines()
            .filter_map(|line| {
                let first = line.split([',', ';', '\t']).next()?.trim().trim_matches('"').to_string();
                Some((first, numbers(line)))
            })
            .collect();
        for flip in [1.0, -1.0] {
            let anchor = wanted.iter().find_map(|part| rows.iter().find(|(r, n)| r == &part.reference && n.len() >= 2).map(|(_, n)| (part, n.clone())));
            let Some((anchor, at)) = anchor else { continue };
            let offset = (at[0] - anchor.x, at[1] - flip * anchor.y);
            let missing: Vec<&str> = wanted
                .iter()
                .filter(|part| {
                    !rows.iter().any(|(r, n)| {
                        r == &part.reference && n.windows(2).any(|xy| (xy[0] - offset.0 - part.x).abs() < 0.05 && (xy[1] - offset.1 - flip * part.y).abs() < 0.05)
                    })
                })
                .map(|part| part.reference.as_str())
                .collect();
            if best.as_ref().is_none_or(|(_, n, _)| missing.len() < *n) {
                best = Some((path.clone(), missing.len(), format!("{missing:?}")));
            }
        }
    }
    match best {
        None => Verdict::new("placement", false, "no CSV with part positions in fab/"),
        Some((path, missing, list)) => Verdict::new("placement", missing == 0, format!("{}: {missing} of {} parts missing or misplaced {list}", path.display(), wanted.len())),
    }
}

pub fn png_size(path: &Path) -> Option<(u32, u32, usize)> {
    let mut decoder = png::Decoder::new(std::io::BufReader::new(fs::File::open(path).ok()?));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buffer).ok()?;
    let channels = info.color_type.samples();
    let colours: BTreeSet<&[u8]> = buffer[..info.buffer_size()].chunks(channels).step_by(7).collect();
    Some((info.width, info.height, colours.len()))
}

pub fn pictures(files: &[PathBuf]) -> Verdict {
    let pictures: Vec<String> = files
        .iter()
        .filter(|path| path.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")))
        .filter_map(|path| png_size(path).filter(|(w, h, colours)| *w >= 200 && *h >= 200 && *colours > 2).map(|(w, h, _)| format!("{} {w}x{h}", path.display())))
        .collect();
    Verdict::new("layer pictures", !pictures.is_empty(), format!("{pictures:?}"))
}
