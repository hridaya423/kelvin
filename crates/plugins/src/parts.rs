use std::path::{Path, PathBuf};

use kelvin_engine::core::Engine;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::parts::datasheet::{Hint, read};
use kelvin_engine::parts::{Fetcher, FileWrite, ImportOptions, PartError, PartLibrary, PartNumber, parse_spec, plan_import, plan_part, prepare_import, write_all};
use kelvin_render::library::{Preview, footprint_preview, symbol_preview};
use kelvin_render::pcb::Palette;
use kelvin_render::render_rgba;
use serde::Deserialize;
use serde_json::Value;

use crate::error::Failure;
use crate::outputs::{self, Outputs, Reach};
use crate::picture::{self, Image};

const OP: &str = "kelvin.parts.datasheet";
const PANE: (u32, u32) = (720, 560);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DatasheetArgs {
    file: String,
    #[serde(default)]
    package: String,
    #[serde(default)]
    mpn: String,
}

pub(crate) fn datasheet(engine: &Engine, reach: &Reach, args: DatasheetArgs) -> Result<Value, Failure> {
    let chosen = reach.reads.iter().find(|path| path.as_os_str() == args.file.as_str()).cloned();
    let path = match chosen {
        Some(path) if path.is_absolute() => path,
        Some(path) => outputs::project_dir(engine, OP)?.join(path),
        None => outputs::inside(engine, OP, &args.file)?,
    };
    let bytes = std::fs::read(&path).map_err(|error| Failure::new("cannot read the datasheet", OP, format!("{}: {error}", path.display()), ""))?;
    let stem = outputs::stem(&path).to_ascii_uppercase();
    let mpn = if args.mpn.trim().is_empty() { stem.as_str() } else { args.mpn.trim() };
    let reading = read(&bytes, &Hint { package: &args.package, mpn }).map_err(|error| Failure::new("cannot read a part from the datasheet", OP, error.to_string(), "choose another package column, or write the part spec by hand and apply part.create"))?;
    Ok(serde_json::to_value(reading).expect("a reading serializes"))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ImportArgs {
    number: String,
    #[serde(default)]
    replace: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CreateArgs {
    spec: Value,
    #[serde(default)]
    replace: bool,
}

fn refused(op: &str, error: PartError) -> Failure {
    Failure::new("the part was not added", op, error.to_string(), "")
}

fn library(engine: &Engine, op: &str) -> Result<PartLibrary, Failure> {
    if engine.parts_library_has_unsaved_edits() {
        return Err(Failure::new("the library has unsaved edits", op, "libs/kelvin-parts is open with changes", "save or revert it in the symbol editor first"));
    }
    PartLibrary::open(&outputs::project_dir(engine, op)?).map_err(|error| refused(op, error))
}

fn confined(engine: &Engine, op: &str, writes: &[FileWrite]) -> Result<(), Failure> {
    writes.iter().try_for_each(|write| outputs::confined(engine, op, &write.path))
}

fn added<T: serde::Serialize>(engine: &mut Engine, written: &mut Outputs, report: &T, files: &[PathBuf]) -> Value {
    engine.reread_parts_library();
    for file in files {
        written.record(file);
    }
    let report = serde_json::to_value(report).expect("a part report serializes");
    let id = |key: &str| report.get(key).and_then(Value::as_str);
    if let Some((symbol, footprint)) = id("symbol_id").zip(id("footprint_id")) {
        written.picture = sheet(&engine.design().dir, symbol, footprint);
    }
    report
}

pub(crate) fn import(engine: &mut Engine, written: &mut Outputs, args: ImportArgs) -> Result<Value, Failure> {
    const OP: &str = "kelvin.parts.import";
    let library = library(engine, OP)?;
    let number = PartNumber::parse(&args.number).map_err(|error| refused(OP, error))?;
    library.check_tables().map_err(|error| refused(OP, error))?;
    let prepared = prepare_import(&Fetcher::for_user(), &number).map_err(|error| refused(OP, error))?;
    let planned = plan_import(&library, prepared, ImportOptions { replace: args.replace }).map_err(|error| refused(OP, error))?;
    confined(engine, OP, &planned.writes)?;
    let files = write_all(&planned.writes).map_err(|error| refused(OP, error))?;
    let mut report = planned.report;
    report.written = files.clone();
    Ok(added(engine, written, &report, &files))
}

pub(crate) fn create(engine: &mut Engine, reach: &Reach, written: &mut Outputs, args: CreateArgs) -> Result<Value, Failure> {
    const OP: &str = "kelvin.parts.create";
    let library = library(engine, OP)?;
    let spec = parse_spec(&args.spec.to_string()).map_err(|error| refused(OP, error))?;
    let planned = plan_part(&library, &spec, args.replace).map_err(|error| refused(OP, error))?;
    confined(engine, OP, &planned.writes)?;
    if reach.dry {
        return Ok(serde_json::to_value(planned.report).expect("a part report serializes"));
    }
    let mut report = planned.report;
    report.written = write_all(&planned.writes).map_err(|error| refused(OP, error))?;
    Ok(added(engine, written, &report, &report.written))
}

fn pane(preview: Preview) -> Image {
    Image { size: PANE, rgba: render_rgba(&preview.scene, &preview.camera, PANE) }
}

pub(crate) fn sheet(project: &Path, symbol_id: &str, footprint_id: &str) -> Option<Vec<u8>> {
    let library = PartLibrary::open(project).ok()?;
    let item = |id: &str| id.split_once(':').map(|(_, name)| name.to_string());
    let (symbol_name, footprint_name) = (item(symbol_id)?, item(footprint_id)?);
    let symbol = library.symbols().ok()?.symbols.into_iter().find(|symbol| symbol.name == symbol_name)?;
    let mut footprint = library.footprint(&footprint_name)?;
    footprint.fields.iter_mut().for_each(|field| field.text.base.visible = false);
    footprint.drawings.retain(|drawing| !matches!(drawing, Drawing::Text(_)));
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let left = pane(symbol_preview(&symbol, 1, 1, PANE, |_| {})?);
        let right = pane(footprint_preview(&footprint, Palette::Kelvin, PANE)?);
        let title = format!("{symbol_name}: symbol and footprint {footprint_name}");
        picture::beside(&title, &left, &right).ok()
    }))
    .ok()
    .flatten()
}
