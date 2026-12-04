use std::path::PathBuf;

use serde::Serialize;

use super::check::{Verification, verify};
use super::easyeda::{Component, component, model_step};
use super::footprint::{numbered_pads, pad_bounds};
use super::jlc::{PartData, part_data};
use super::library::Written;
use super::model::{Placement, extent_of, place};
use super::symbol::SymbolFields;
use super::{Fetcher, LIBRARY_NICKNAME, PartError, PartLibrary, PartNumber, file_safe_name, footprint, symbol};
use crate::pcb::footprint::{Footprint, Model3d};
use crate::pcb::text::FieldId;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImportOptions {
    pub replace: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ImportReport {
    pub number: String,
    pub mpn: String,
    pub manufacturer: String,
    pub package: String,
    pub description: String,
    pub datasheet: String,
    pub data: Option<PartData>,
    pub data_is_old: bool,
    pub symbol_id: String,
    pub footprint_id: String,
    pub already_present: bool,
    pub units: i32,
    pub model: Option<String>,
    pub verification: Verification,
    pub notes: Vec<String>,
    pub written: Vec<PathBuf>,
}

pub struct Prepared {
    number: PartNumber,
    component: Component,
    facts: Facts,
    data: Option<PartData>,
    data_is_old: bool,
    footprint: Footprint,
    model: Option<PreparedModel>,
    notes: Vec<String>,
}

struct PreparedModel {
    cached: PathBuf,
    file: String,
    placement: Placement,
}

pub fn prepare_import(fetcher: &Fetcher, number: &PartNumber) -> Result<Prepared, PartError> {
    let component = component(fetcher, number)?;
    let mut notes = Vec::new();
    let (data, data_is_old) = match part_data(fetcher, number) {
        Ok(Some((data, stale))) => (Some(data), stale),
        Ok(None) => {
            notes.push("JLCPCB lists no stock data for this number".to_string());
            (None, false)
        }
        Err(error) => {
            notes.push(format!("no stock and price: {error}"));
            (None, false)
        }
    };
    let facts = Facts::of(&component, data.as_ref());
    let keywords = format!("{} {number}", component.tags.join(" "));
    let drawn = footprint::build(&component, &format!("Land pattern for {}, LCSC {number}", facts.mpn), keywords.trim(), &mut notes)?;
    let model = prepare_model(fetcher, &component, &drawn, &mut notes);
    Ok(Prepared { number: number.clone(), component, facts, data, data_is_old, footprint: drawn, model, notes })
}

pub fn commit_import(library: &PartLibrary, prepared: Prepared, options: ImportOptions) -> Result<ImportReport, PartError> {
    library.check_tables()?;
    let Prepared { number, component, facts, data, data_is_old, footprint: mut drawn, model, mut notes } = prepared;
    let (footprint_name, footprint_state) = library.free_footprint_name(&drawn, number.as_str(), number.as_str(), options.replace);
    if let Some(value) = drawn.fields.iter_mut().find(|field| field.id == FieldId::Value) {
        value.text.base.text = footprint_name.clone();
    }
    let footprint_id = format!("{LIBRARY_NICKNAME}:{footprint_name}");
    let mut built = symbol::build(
        &component,
        &SymbolFields {
            number: number.as_str(),
            mpn: &facts.mpn,
            manufacturer: &facts.manufacturer,
            package: &facts.package,
            description: &facts.description,
            datasheet: &facts.datasheet,
            category: &facts.category,
            footprint: &footprint_id,
        },
        &mut notes,
    )?;
    let (symbol_name, existing) = library.free_symbol_name(&built)?;
    built.name = symbol_name.clone();
    built.lib_id.item_name = symbol_name.clone();
    let already_present = existing.is_some();

    let mut written = Vec::new();
    if footprint_state != Written::Kept {
        if let Some(model) = model {
            written.push(library.save_model(&model.cached, &model.file)?);
            drawn.models.push(Model3d {
                filename: PartLibrary::model_uri(&model.file),
                offset: model.placement.offset,
                scale: [1.0; 3],
                rotation: model.placement.rotation,
                opacity: 1.0,
                show: true,
            });
        }
        written.push(library.save_footprint(&drawn, &footprint_name)?);
    } else if let Some(mut shared) = library.footprint(&footprint_name)
        && !shared.keywords.split_whitespace().any(|word| word == number.as_str())
    {
        shared.keywords = format!("{} {number}", shared.keywords).trim().to_string();
        written.push(library.save_footprint(&shared, &footprint_name)?);
    }
    let saved_symbol = match existing {
        Some(existing) if !options.replace => {
            notes.push("the symbol is already in the library and is kept as it is; --replace draws it again".to_string());
            existing
        }
        _ => {
            written.push(library.save_symbol(built.clone())?);
            built
        }
    };
    written.extend(library.register()?);
    let linked = saved_symbol.field(crate::sch::field::FieldId::Footprint).map(|field| field.text.text.clone()).unwrap_or_default();
    let linked_name = linked.strip_prefix(&format!("{LIBRARY_NICKNAME}:")).unwrap_or(&footprint_name);
    let saved_footprint = library.footprint(linked_name);
    let verification = verify(Some(&saved_symbol), saved_footprint.as_ref());
    Ok(ImportReport {
        number: number.to_string(),
        mpn: facts.mpn,
        manufacturer: facts.manufacturer,
        package: facts.package,
        description: facts.description,
        datasheet: facts.datasheet,
        data,
        data_is_old,
        symbol_id: format!("{LIBRARY_NICKNAME}:{}", saved_symbol.name),
        footprint_id: if linked.is_empty() { footprint_id } else { linked },
        already_present,
        units: saved_symbol.unit_count,
        model: saved_footprint.as_ref().and_then(|footprint| footprint.models.first()).map(|model| model.filename.clone()),
        verification,
        notes,
        written,
    })
}

pub fn import_part(fetcher: &Fetcher, library: &PartLibrary, number: &PartNumber, options: ImportOptions) -> Result<ImportReport, PartError> {
    library.check_tables()?;
    commit_import(library, prepare_import(fetcher, number)?, options)
}

struct Facts {
    mpn: String,
    manufacturer: String,
    package: String,
    description: String,
    datasheet: String,
    category: String,
}

impl Facts {
    fn of(component: &Component, data: Option<&PartData>) -> Facts {
        let first = |candidates: [Option<&String>; 3]| candidates.into_iter().flatten().find(|text| !text.is_empty()).cloned().unwrap_or_default();
        let param = |name: &str| component.params.get(name);
        Facts {
            mpn: first([data.map(|data| &data.mpn), param("Manufacturer Part"), Some(&component.title)]),
            manufacturer: first([data.map(|data| &data.manufacturer), param("Manufacturer"), None]),
            package: first([data.map(|data| &data.package), param("package"), Some(&component.package)]),
            description: stroke_font_text(&first([data.map(|data| &data.description), Some(&component.description), Some(&component.title)])),
            datasheet: first([data.map(|data| &data.datasheet), component.package_params.get("link"), None]),
            category: first([data.map(|data| &data.category), None, None]),
        }
    }
}

fn stroke_font_text(text: &str) -> String {
    text.replace('\u{2103}', "\u{b0}C").replace('\u{2109}', "\u{b0}F").replace('\u{2126}', "\u{3a9}").replace(['\u{3001}', '\u{ff0c}'], ", ").replace('\u{ff08}', " (").replace('\u{ff09}', ")")
}

fn pad_extent_mm(footprint: &Footprint) -> ([f64; 2], [f64; 2]) {
    let mut low = [f64::MAX; 2];
    let mut high = [f64::MIN; 2];
    for pad in numbered_pads(footprint) {
        let bounds = pad_bounds(pad);
        let corners = [[f64::from(bounds.left()) / 1e6, -f64::from(bounds.bottom()) / 1e6], [f64::from(bounds.right()) / 1e6, -f64::from(bounds.top()) / 1e6]];
        for axis in 0..2 {
            low[axis] = low[axis].min(corners[0][axis]);
            high[axis] = high[axis].max(corners[1][axis]);
        }
    }
    if low[0] > high[0] { ([0.0; 2], [0.0; 2]) } else { (low, high) }
}

fn prepare_model(fetcher: &Fetcher, component: &Component, footprint: &Footprint, notes: &mut Vec<String>) -> Option<PreparedModel> {
    let Some(model) = &component.model else {
        notes.push("the part has no 3D model in the EasyEDA library".to_string());
        return None;
    };
    let cached = match model_step(fetcher, model) {
        Ok(path) => path,
        Err(error) => {
            notes.push(format!("no 3D model: {error}"));
            return None;
        }
    };
    let Some(extent) = extent_of(&cached) else {
        notes.push(format!("no 3D model: the STEP file of {} holds no solid", model.title));
        return None;
    };
    let placement = place(model, &component.footprint, extent, pad_extent_mm(footprint), notes);
    Some(PreparedModel { cached, file: format!("{}.step", file_safe_name(&model.title)), placement })
}
