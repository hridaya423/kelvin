use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const ORACLE: &str = "D:/kelvin/oracle/plot";
const ROOTS: &str = "D:/kelvin/oracle/plot_roots.txt";
const REF: &str = "D:/kelvin/ref/kicad";
const OUT: &str = "D:/kelvin/plot-out";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Class {
    Equal,
    Order,
    Different,
    Missing,
    Extra,
}

/// The text without CR and without the lines that carry the date, the version or a path.
fn normalise(text: &str, format: &str) -> String {
    let text = text.replace('\r', "");
    text.lines()
        .filter(|line| match format {
            "svg" => !line.starts_with("<title>SVG Image created as "),
            _ => true,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The drawing elements of an SVG, each with the style of its enclosing group, so that a different item order with the
/// same content compares equal.
fn svg_elements(text: &str) -> Vec<String> {
    let mut styles: Vec<String> = vec![String::new()];
    let mut elements = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        let Some(len) = rest[start..].find('>') else { break };
        let tag = rest[start..start + len + 1].split_whitespace().collect::<Vec<_>>().join(" ");
        rest = &rest[start + len + 1..];
        if tag.starts_with("<g") {
            let style = tag.find("style=").map(|at| tag[at..].to_string()).unwrap_or_else(|| styles.last().cloned().unwrap_or_default());
            styles.push(style);
        } else if tag.starts_with("</g") {
            styles.pop();
        } else if tag.starts_with("<text") || tag.starts_with("<desc") {
            let end = rest.find('<').unwrap_or(rest.len());
            elements.push(format!("{} {tag}{}", styles.last().cloned().unwrap_or_default(), &rest[..end]));
        } else if !tag.starts_with("</") && !tag.starts_with("<?") && !tag.starts_with("<!") && !tag.starts_with("<svg") && !tag.starts_with("<title") {
            elements.push(format!("{} {tag}", styles.last().cloned().unwrap_or_default()));
        }
    }
    elements.sort();
    elements
}

fn first_difference(ours: &str, theirs: &str) -> String {
    for (index, (a, b)) in ours.lines().zip(theirs.lines()).enumerate() {
        if a != b {
            return format!("line {}: kicad `{}` kelvin `{}`", index + 1, b.trim(), a.trim());
        }
    }
    format!("lengths {} (kicad) and {} (kelvin) lines", theirs.lines().count(), ours.lines().count())
}

fn compare_file(ours: &Path, theirs: &Path, format: &str) -> (Class, String) {
    let (Ok(a), Ok(b)) = (fs::read_to_string(ours), fs::read_to_string(theirs)) else {
        return (Class::Different, "unreadable".into());
    };
    let (a, b) = (normalise(&a, format), normalise(&b, format));
    if a == b {
        return (Class::Equal, String::new());
    }
    if format == "svg" {
        let (ea, eb) = (svg_elements(&a), svg_elements(&b));
        if ea == eb {
            return (Class::Order, first_difference(&a, &b));
        }
        let only_kicad = eb.iter().filter(|e| ea.binary_search(e).is_err()).count();
        let only_kelvin = ea.iter().filter(|e| eb.binary_search(e).is_err()).count();
        return (Class::Different, format!("{only_kicad} elements only in kicad, {only_kelvin} only in kelvin; {}", first_difference(&a, &b)));
    }
    (Class::Different, first_difference(&a, &b))
}

fn files_in(dir: &Path, extension: &str) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .filter(|name| name.ends_with(&format!(".{extension}")))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

fn variant_args(variant: &str) -> Vec<String> {
    match variant {
        "bw" => vec!["--black-and-white".into()],
        "nosheet" => vec!["--exclude-drawing-sheet".into()],
        _ => Vec::new(),
    }
}

/// `cargo xtask plot-compare [format] [variant] [filter]`: plot every corpus root that the oracle holds and compare.
pub fn compare(args: &[&str]) -> ExitCode {
    let format = args.first().copied().unwrap_or("svg");
    let variant = args.get(1).copied().unwrap_or("default");
    let filter = args.get(2).copied();
    let roots = fs::read_to_string(ROOTS).unwrap_or_default();
    let mut tally: BTreeMap<Class, usize> = BTreeMap::new();
    let (mut kicad_failed, mut kelvin_failed, mut roots_run) = (0, 0, 0);
    let mut reports = Vec::new();
    for rel in roots.lines().filter(|line| !line.is_empty()) {
        if filter.is_some_and(|filter| !rel.starts_with(filter)) {
            continue;
        }
        let rel_path = Path::new(rel);
        let dir = rel_path.parent().unwrap_or(Path::new(""));
        let stem = rel_path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let oracle = Path::new(ORACLE).join(variant).join(format).join(dir).join(&stem);
        if !oracle.join(".done").exists() {
            continue;
        }
        roots_run += 1;
        let status = fs::read_to_string(oracle.join(".status")).unwrap_or_default();
        if status.trim() != "0" {
            kicad_failed += 1;
            reports.push(format!("KICAD FAILED {rel}: exit {}", status.trim()));
            continue;
        }
        let out: PathBuf = Path::new(OUT).join(variant).join(format).join(dir).join(&stem);
        let _ = fs::remove_dir_all(&out);
        let _ = fs::create_dir_all(&out);
        let mut argv: Vec<String> = vec!["kelvin".into(), "sch".into(), "export".into(), format.into()];
        argv.extend(variant_args(variant));
        argv.push("-o".into());
        argv.push(if format == "pdf" { out.join(format!("{stem}.pdf")) } else { out.clone() }.to_string_lossy().into_owned());
        argv.push(Path::new(REF).join(rel).to_string_lossy().into_owned());
        let outcome = kelvin_cli::cli::execute(&argv);
        if outcome.code != 0 {
            kelvin_failed += 1;
            reports.push(format!("KELVIN FAILED {rel}: exit {} {}", outcome.code, outcome.stderr.trim()));
            continue;
        }
        let theirs = files_in(&oracle, format);
        let ours = files_in(&out, format);
        for name in &theirs {
            let (class, detail) = if ours.contains(name) {
                compare_file(&out.join(name), &oracle.join(name), format)
            } else {
                (Class::Missing, String::new())
            };
            *tally.entry(class).or_default() += 1;
            if class != Class::Equal {
                reports.push(format!("{class:?} {rel} {name}: {detail}"));
            }
        }
        for name in ours.iter().filter(|name| !theirs.contains(name)) {
            *tally.entry(Class::Extra).or_default() += 1;
            reports.push(format!("Extra {rel} {name}"));
        }
    }
    for report in &reports {
        println!("{report}");
    }
    println!("plot-compare {format} {variant}: {roots_run} roots, {kicad_failed} KiCad failed, {kelvin_failed} Kelvin failed");
    for (class, count) in &tally {
        println!("  {class:?}: {count}");
    }
    let clean = tally.keys().all(|class| *class == Class::Equal) && kelvin_failed == 0;
    if clean { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
