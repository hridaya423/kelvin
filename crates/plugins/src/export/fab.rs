use std::path::Path;

use kelvin_engine::core::Engine;
use kelvin_engine::fab::bundle::{Options, build};
use kelvin_engine::fab::checks::Level;
use kelvin_engine::fab::house::House;
use kelvin_render::export::Shot;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::Failure;
use crate::outputs::{self, Outputs, Reach};
use crate::picture::{self, Band, Image};

const OP: &str = "kelvin.export.fab";
const BUNDLE_ENDS: [&str; 7] = ["-gerbers.zip", "-bom.csv", "-cpl.csv", "-preflight.png", "-report.json", "-top.png", "-bottom.png"];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FabArgs {
    house: String,
    #[serde(default)]
    smd_only: bool,
    #[serde(default = "yes")]
    drc: bool,
    #[serde(default = "yes")]
    refill: bool,
    #[serde(default = "yes")]
    view3d: bool,
    #[serde(default)]
    folder: String,
}

fn yes() -> bool {
    true
}

fn links_stay_harmless(engine: &Engine, out: &Path) -> Result<(), Failure> {
    for folder in [out.to_path_buf(), out.join("gerbers")] {
        outputs::confined(engine, OP, &folder)?;
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let written = folder != out || BUNDLE_ENDS.iter().any(|end| name.ends_with(end));
            if written && entry.path().is_symlink() {
                outputs::confined(engine, OP, &entry.path())?;
                let writes = Path::new(&name).extension().map_or_else(String::new, |extension| extension.to_string_lossy().into_owned());
                outputs::replaceable(engine, OP, &entry.path(), &writes)?;
            }
        }
    }
    Ok(())
}

pub(crate) fn fab(engine: &Engine, reach: &Reach, written: &mut Outputs, args: FabArgs) -> Result<Value, Failure> {
    let house = House::from_id(&args.house.to_ascii_lowercase().replace(' ', ""))
        .ok_or_else(|| Failure::new("unknown board house", OP, format!("{:?} has no preset", args.house), "house is jlcpcb, pcbway or oshpark"))?;
    let folder = if args.folder.is_empty() { format!("fab/{}", house.id()) } else { args.folder.clone() };
    let root = outputs::project_dir(engine, OP)?;
    let out = outputs::inside(engine, OP, &folder)?;
    links_stay_harmless(engine, &out)?;
    if reach.dry {
        return Ok(json!({ "house": house.name(), "would_write": folder }));
    }
    let (_staged, board) = outputs::board_on_disk(engine, OP)?;
    let options = Options { house, board: board.clone(), out, check_zones: args.refill, smd_only: args.smd_only, drc: args.drc };
    let bundle = build(&options).map_err(|error| Failure::new("the fab export failed", OP, error.to_string(), ""))?;
    let mut sheet = std::fs::read(&bundle.preflight).map_err(|error| Failure::new("cannot read the preflight sheet", OP, error.to_string(), ""))?;
    let mut note = Value::Null;
    if args.view3d {
        let shot = Shot { width: 1536, height: Some(760), ..Shot::default() };
        let source = outputs::board_path(engine, OP)?;
        let composed = super::studio(engine, &source, shot).and_then(|view| {
            let flat = Image::decode(&sheet)?;
            picture::stack(&flat, &[Band { title: "3D view", note: "the board as made, with the parts that have a model or a stand-in", image: &view }])
        });
        match composed {
            Ok(png) => {
                outputs::write(OP, &bundle.preflight, &png)?;
                sheet = png;
            }
            Err(cause) => note = json!(format!("the preflight sheet has no 3D view: {cause}")),
        }
    }
    for path in [&bundle.zip, &bundle.bom, &bundle.cpl, &bundle.preflight, &bundle.report].into_iter().chain(&bundle.sides) {
        written.record(path);
    }
    written.picture = Some(sheet);
    let count = |level: Level| bundle.checks.iter().filter(|check| check.level == level).count();
    let problems: Vec<Value> = bundle
        .checks
        .iter()
        .filter(|check| matches!(check.level, Level::Warn | Level::Fail))
        .map(|check| json!({ "level": check.level.word().to_lowercase(), "check": check.title, "detail": check.detail }))
        .collect();
    let mut reply = json!({
        "house": house.name(),
        "folder": folder,
        "files": ([&bundle.zip, &bundle.bom, &bundle.cpl, &bundle.preflight, &bundle.report].into_iter().chain(&bundle.sides).map(|path| super::shown(&root, path)).collect::<Vec<_>>()),
        "bom_lines": bundle.assembly.bom_lines,
        "placements": bundle.assembly.placements,
        "passed": count(Level::Pass),
        "warnings": count(Level::Warn),
        "failed": count(Level::Fail),
        "problems": problems,
    });
    if !note.is_null() {
        reply["note"] = note;
    }
    Ok(reply)
}
