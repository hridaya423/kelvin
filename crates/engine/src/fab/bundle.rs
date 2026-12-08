use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::jobs::Job;
use crate::pcb::zone_fill::is_refused_zone_warning;
use crate::pcb::export::jobs::JobOutcome;
use crate::pcb::export::{archive, DateTime, Reporter, Severity};
use crate::pcb::board::Board;

use super::assembly::{assembly, parts, Assembly};
use super::checks::{assembly_checks, board_checks, drc_checks, outline, Check, Level};
use super::house::{safe_name, House};
use super::preflight::{self, Sheet};
use super::{mm, write, FabError, Staging};

pub struct Options {
    pub house: House,
    pub board: PathBuf,
    pub out: PathBuf,
    pub check_zones: bool,
    pub smd_only: bool,
    pub drc: bool,
}

pub struct Bundle {
    pub zip: PathBuf,
    pub zipped: Vec<String>,
    pub bom: PathBuf,
    pub cpl: PathBuf,
    pub preflight: PathBuf,
    pub sides: [PathBuf; 2],
    pub report: PathBuf,
    pub checks: Vec<Check>,
    pub assembly: Assembly,
}

impl Bundle {
    pub fn failures(&self) -> usize {
        self.checks.iter().filter(|check| check.level == Level::Fail).count()
    }
}

pub fn load(path: &Path) -> Result<Board, FabError> {
    let mut reporter = Reporter::default();
    crate::pcb::export::jobs::get_board(&path.to_string_lossy(), &mut reporter).map(|(board, _)| board).ok_or_else(|| FabError::Load(messages(&reporter)))
}

fn messages(reporter: &Reporter) -> String {
    reporter.messages.iter().filter(|(severity, _)| *severity == Severity::Error).map(|(_, message)| message.trim().to_string()).collect::<Vec<_>>().join("; ")
}

fn ran(outcome: Option<JobOutcome>, what: &str) -> Result<(), FabError> {
    let outcome = outcome.ok_or_else(|| FabError::Export(format!("no runner for the {what} job")))?;
    if outcome.code != 0 {
        return Err(FabError::Export(format!("{what} export failed with code {}: {}", outcome.code, messages(&outcome.reporter))));
    }
    Ok(())
}

fn directory(path: &Path) -> Result<(), FabError> {
    fs::create_dir_all(path).map_err(|error| FabError::Io(path.to_path_buf(), error))
}

fn entries(path: &Path) -> Result<Vec<String>, FabError> {
    let mut names = Vec::new();
    for entry in fs::read_dir(path).map_err(|error| FabError::Io(path.to_path_buf(), error))? {
        let entry = entry.map_err(|error| FabError::Io(path.to_path_buf(), error))?;
        names.push(entry.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    Ok(names)
}

type Exported = (Vec<(String, Vec<u8>)>, Vec<Check>);

fn export(options: &Options, board: &Board, stem: &str) -> Result<Exported, FabError> {
    let staging = Staging::create(options.out.join(format!(".fab-staging-{}", std::process::id())))?;
    let layers = options.house.layers(board.enabled_layers);
    let gerbers = options.house.gerber_job(&options.board, &layers, staging.path(), options.check_zones);
    let plotted = crate::pcb::plot::jobs::run(&Job::ExportPcbGerbers(gerbers));
    let refused = plotted.iter().flat_map(|outcome| &outcome.reporter.messages).filter(|(_, message)| is_refused_zone_warning(message));
    let refused: Vec<Check> = refused.map(|(_, message)| Check::new(Level::Warn, "Zone not filled", message.clone())).collect();
    ran(plotted, "Gerber")?;
    let drill = options.house.drill_job(&options.board, staging.path());
    ran(crate::pcb::export::jobs::run(&Job::ExportPcbDrill(drill)), "drill")?;
    let produced = entries(staging.path())?;
    let renamed = produced.iter().any(|name| options.house.upload_name(stem, name) != *name);
    let mut files = Vec::new();
    for name in produced {
        if renamed && name.ends_with(".gbrjob") {
            continue;
        }
        let path = staging.path().join(&name);
        let bytes = fs::read(&path).map_err(|error| FabError::Io(path.clone(), error))?;
        files.push((options.house.upload_name(stem, &name), bytes));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    Ok((files, refused))
}

fn design_rules(options: &Options, board: &Board) -> Vec<Check> {
    let mut checked = board.clone();
    if options.check_zones {
        crate::pcb::zone_fill::fill_board_zones(&mut checked, &options.board);
    }
    drc_checks(options.house, &options.board, &checked)
}

pub fn build(options: &Options) -> Result<Bundle, FabError> {
    let absolute = |path: &Path| std::path::absolute(path).map_err(|error| FabError::Io(path.to_path_buf(), error));
    let options = Options { board: absolute(&options.board)?, out: absolute(&options.out)?, ..*options };
    let house = options.house;
    let board = load(&options.board)?;
    let stem = options.board.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    directory(&options.out)?;
    let (files, design_rules) = rayon::join(|| export(&options, &board, &stem), || options.drc.then(|| design_rules(&options, &board)));
    let (files, not_filled) = files?;

    let gerber_directory = options.out.join("gerbers");
    directory(&gerber_directory)?;
    for (name, bytes) in &files {
        write(&gerber_directory.join(name), bytes)?;
    }
    let unrelated: Vec<String> = entries(&gerber_directory)?.into_iter().filter(|name| !files.iter().any(|(written, _)| written == name)).collect();

    let base = format!("{}-{}", safe_name(&stem), house.id());
    let output = |suffix: &str| options.out.join(format!("{base}{suffix}"));
    let zip = output("-gerbers.zip");
    let archived: Vec<(&str, &[u8])> = files.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice())).collect();
    write(&zip, &archive::zip(&archived, &DateTime::now()).map_err(|error| FabError::Export(error.to_string()))?)?;

    let assembly = assembly(house, &board, &parts(&board, &options.board), options.smd_only).map_err(FabError::Invalid)?;
    let (bom, cpl) = (output("-bom.csv"), output("-cpl.csv"));
    write(&bom, assembly.bom.as_bytes())?;
    write(&cpl, assembly.cpl.as_bytes())?;

    let produced = preflight::read(&files);
    let mut checks = board_checks(house, &board);
    checks.extend(not_filled);
    checks.extend(design_rules.into_iter().flatten());
    checks.extend(assembly_checks(house, &assembly));
    if !unrelated.is_empty() {
        checks.push(Check::new(Level::Warn, "Other files", format!("gerbers/ also holds files that are not in the zip: {}", unrelated.join(", "))));
    }

    let size = outline(&board);
    let thickness = mm(i64::from(board.design.board_thickness));
    let facts = format!(
        "{:.2} x {:.2} mm, {} copper layers, {thickness:.2} mm thick, {} files in the zip{}",
        mm(i64::from(size.width)),
        mm(i64::from(size.height)),
        board.copper_layer_count,
        files.len(),
        if options.check_zones { ", zones refilled before plotting" } else { "" }
    );
    let title = format!("{stem} for {}", house.name());
    let png = preflight::render(&Sheet { title: &title, facts: &facts, files: &produced, checks: &checks }).map_err(FabError::Export)?;
    let preflight = output("-preflight.png");
    write(&preflight, &png)?;
    let sides = [output("-top.png"), output("-bottom.png")];
    for (path, side) in sides.iter().zip([preflight::Side::Top, preflight::Side::Bottom]) {
        write(path, &preflight::side_picture(&produced, side).map_err(FabError::Export)?)?;
    }

    let file_name = |path: &Path| path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let zipped: Vec<String> = files.iter().map(|(name, _)| name.clone()).collect();
    let layers = house.layers(board.enabled_layers);
    let equivalent = [house.gerber_cli_args(&options.board, &layers, &gerber_directory, options.check_zones), house.drill_cli_args(&options.board, &gerber_directory)];
    let report = output("-report.json");
    let listed: Vec<Value> = checks.iter().map(|check| json!({ "level": check.level.word().to_lowercase(), "title": check.title, "detail": check.detail })).collect();
    let tally = |level: Level| checks.iter().filter(|check| check.level == level).count();
    let summary = json!({
        "house": house.id(),
        "board": file_name(&options.board),
        "size_mm": [mm(i64::from(size.width)), mm(i64::from(size.height))],
        "copper_layers": board.copper_layer_count,
        "thickness_mm": thickness,
        "zip": file_name(&zip),
        "zip_contents": zipped,
        "bom": file_name(&bom),
        "placements": file_name(&cpl),
        "bom_lines": assembly.bom_lines,
        "placement_count": assembly.placements,
        "preflight": file_name(&preflight),
        "counts": { "pass": tally(Level::Pass), "info": tally(Level::Info), "warn": tally(Level::Warn), "fail": tally(Level::Fail) },
        "checks": listed,
        "requirements": house.sources(),
        "kicad_cli_equivalent": equivalent,
    });
    write(&report, format!("{summary:#}\n").as_bytes())?;
    Ok(Bundle { zip, zipped, bom, cpl, preflight, sides, report, checks, assembly })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bundle_names_a_zone_the_filler_refused() {
        let zone = "(zone (net \"GND\") (layer \"F.Cu\") (uuid \"99999999-0000-4000-8000-000000000001\") (hatch edge 0.5) (connect_pads yes (clearance 0.2)) (min_thickness 0.2) (fill yes (mode hatch) (thermal_gap 0.5) (thermal_bridge_width 0.5) (hatch_thickness 0.3) (hatch_gap -0.3) (hatch_orientation 0)) (polygon (pts (xy 102 102) (xy 110 102) (xy 110 108) (xy 102 108))))";
        let (_, board) = super::super::house_rules::tests::board("refused-zone", None, &[zone]);
        let directory = std::env::temp_dir().join(format!("kelvin-fab-refused-zone-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let file = directory.join("r.kicad_pcb");
        std::fs::write(&file, crate::pcb::write_board(&board)).unwrap();
        let built = build(&Options { house: House::Jlcpcb, board: file, out: directory.join("out"), check_zones: true, smd_only: false, drc: false }).unwrap();
        let named: Vec<&str> = built.checks.iter().filter(|check| check.title == "Zone not filled").map(|check| check.detail.as_str()).collect();
        assert_eq!(named.len(), 1, "{named:?}");
        assert!(named[0].contains("99999999-0000-4000-8000-000000000001"), "{named:?}");
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn the_report_counts_facts_apart_from_passes() {
        let part = "(footprint \"R_0402_1005Metric\" (layer \"F.Cu\") (uuid \"bbbbbbbb-0000-4000-8000-000000000001\") (at 5 5) (attr smd exclude_from_bom) \
                    (property \"Reference\" \"TP1\" (at 0 -1 0) (layer \"F.SilkS\") (uuid \"bbbbbbbb-0000-4000-8000-000000000002\")) \
                    (pad \"1\" smd rect (at 0 0) (size 0.5 0.5) (layers \"F.Cu\")))";
        let (_, board) = super::super::house_rules::tests::board("report", None, &[part]);
        let directory = std::env::temp_dir().join(format!("kelvin-fab-report-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let file = directory.join("r.kicad_pcb");
        std::fs::write(&file, crate::pcb::write_board(&board)).unwrap();
        let built = build(&Options { house: House::Jlcpcb, board: file, out: directory.join("out"), check_zones: false, smd_only: false, drc: false }).unwrap();
        for side in &built.sides {
            let png = std::fs::read(side).unwrap();
            assert!(png.starts_with(&[0x89, b'P', b'N', b'G']), "{}", side.display());
        }
        assert_ne!(std::fs::read(&built.sides[0]).unwrap(), std::fs::read(&built.sides[1]).unwrap());
        let report: Value = serde_json::from_str(&std::fs::read_to_string(&built.report).unwrap()).unwrap();
        let rows = report["checks"].as_array().unwrap();
        let graded = |level: &str| rows.iter().filter(|row| row["level"] == level).count();
        assert!(rows.iter().any(|row| row["title"] == "Assembly files" && row["level"] == "info"), "{report:#}");
        assert!(rows.iter().any(|row| row["title"] == "Left out of assembly" && row["level"] == "warn"), "{report:#}");
        assert_eq!(report["counts"], json!({ "pass": graded("pass"), "info": graded("info"), "warn": graded("warn"), "fail": graded("fail") }), "{report:#}");
        std::fs::remove_dir_all(&directory).unwrap();
    }
}
