use std::path::{Path, PathBuf};

use kelvin_engine::ax::{AxError, Compared, DEFAULT_LIMIT, DiffPicture, DiffReport, DocumentDiff, Fault, diff_fault, diff_targets};
use kelvin_engine::vcs::diff::{DocKind, named_design};
use kelvin_render::diff::StripOptions;
use serde::Deserialize;
use serde_json::{Value, json};

use super::shell::find_project;
use super::{Out, parse};
use crate::diff::compare;

const DEFAULT_STRIP: &str = "kelvin-diff.png";
const MOST_CROPS: usize = 40;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DiffArgs {
    #[serde(default)]
    versions: Vec<String>,
    #[serde(default)]
    view: Option<String>,
    #[serde(default)]
    limit: Option<usize>,
    #[serde(default)]
    out: Option<PathBuf>,
    #[serde(default)]
    theme: Option<String>,
    #[serde(default)]
    crops: Option<usize>,
}

pub(super) struct Answer {
    pub(super) text: String,
    pub(super) undrawn: bool,
}

pub(super) fn diff(args: Value, project: Option<&str>, cwd: &Path, out: Out) -> Result<Answer, AxError> {
    let args: DiffArgs = parse("diff", args)?;
    let view = match args.view.as_deref() {
        None => None,
        Some("board") => Some(DocKind::Board),
        Some("schematic") => Some(DocKind::Schematic),
        Some(other) => return Err(AxError::argument("view", format!("{other:?} is not a view"), "pass board or schematic, or leave it out for both")),
    };
    let limit = match args.limit {
        Some(0) => return Err(AxError::argument("limit", "the limit is 1 or more", format!("leave it out for {DEFAULT_LIMIT}"))),
        limit => limit.unwrap_or(DEFAULT_LIMIT),
    };
    let dark = match args.theme.as_deref() {
        None | Some("light") => false,
        Some("dark") => true,
        Some(other) => return Err(AxError::argument("theme", format!("{other:?} is not a theme"), "pass light or dark")),
    };
    let strip = StripOptions { dark, crops: args.crops.map_or(StripOptions::default().crops, |crops| crops.min(MOST_CROPS)) };
    let given = [
        (!args.versions.is_empty()).then(|| ("versions", json!(args.versions))),
        project.map(|path| ("project", json!(path))),
        args.view.as_ref().map(|view| ("view", json!(view))),
        args.out.as_ref().map(|path| ("out", json!(path))),
        args.theme.as_ref().map(|theme| ("theme", json!(theme))),
        args.crops.map(|crops| ("crops", json!(crops))),
    ];
    let recall: Vec<(&'static str, Value)> = given.into_iter().flatten().collect();
    let mut sources = args.versions;
    let named = sources.iter().any(|source| named_design(source, cwd).is_some());
    match project {
        Some(_) if named => return Err(AxError::argument("project", "the files to compare are named already", "leave --project out")),
        Some(path) => sources.push(path.to_owned()),
        None if named => {}
        None => sources.push(find_project(cwd)?.to_string_lossy().into_owned()),
    }
    let targets = diff_targets(&sources, view, cwd)?;
    let strips = targets.iter().filter(|target| matches!(target, Compared::Both(_))).count();
    let base = args.out.unwrap_or_else(|| PathBuf::from(DEFAULT_STRIP));
    let mut report = DiffReport { compared: String::new(), documents: Vec::new(), limit, pictures: Vec::new(), picture_error: None };
    for target in targets {
        let document = match target {
            Compared::OneSided { kind, file, absent } => DocumentDiff { kind, file, outcome: Err(absent) },
            Compared::Both(pair) => {
                let (diff, picture) = compare(&pair, |diff| (!diff.is_empty()).then_some(strip)).map_err(diff_fault)?;
                report.compared = format!("{} \u{2192} {}", pair.before.label(), pair.after.label());
                match picture {
                    Some(Ok(png)) => {
                        let path = strip_path(&base, pair.kind, strips);
                        std::fs::write(cwd.join(&path), png).map_err(|error| AxError::new(Fault::Refused, Some(&path.to_string_lossy()), error.to_string(), "pass --out with a path that can be written"))?;
                        report.pictures.push(DiffPicture { view: pair.kind.noun(), png: path.display().to_string() });
                    }
                    Some(Err(failure)) => report.picture_error = Some(format!("no GPU device for rendering: {failure}")),
                    None => {}
                }
                DocumentDiff { kind: pair.kind, file: pair.name(), outcome: Ok(diff) }
            }
        };
        report.documents.push(document);
    }
    if report.compared.is_empty() {
        report.compared = sources.join(" ");
    }
    Ok(Answer { text: out.text(&report, &report.next(&recall)), undrawn: report.picture_error.is_some() })
}

fn strip_path(base: &Path, kind: DocKind, strips: usize) -> PathBuf {
    if strips < 2 {
        return base.to_owned();
    }
    let stem = base.file_stem().unwrap_or_default().to_string_lossy();
    let extension = base.extension().map_or("png".into(), |extension| extension.to_string_lossy());
    base.with_file_name(format!("{stem}-{}.{extension}", kind.noun()))
}

#[cfg(test)]
mod tests {
    use kelvin_engine::ax::Hint;

    use super::super::{Format, Syntax};
    use super::*;

    #[test]
    fn two_documents_get_a_strip_each() {
        let base = Path::new("out/pr.png");
        assert_eq!(strip_path(base, DocKind::Board, 1), base);
        assert_eq!(strip_path(base, DocKind::Board, 2), Path::new("out/pr-board.png"));
        assert_eq!(strip_path(Path::new("pr"), DocKind::Schematic, 2), Path::new("pr-schematic.png"));
    }

    #[test]
    fn the_recovery_call_repeats_the_revisions_as_words() {
        let hint = Hint::new("diff", "").arg("versions", json!(["main..HEAD"])).arg("project", "hw/x.kicad_pro").arg("view", "board").arg("limit", 412);
        assert_eq!(Out { format: Format::Toon, syntax: Syntax::Shell }.call(&hint), "kelvin ax diff main..HEAD --project hw/x.kicad_pro --view board --limit 412");
    }
}
