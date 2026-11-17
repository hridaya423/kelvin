use kelvin_engine::core::Engine;
use kelvin_engine::geom::V2;
use kelvin_engine::project::drawing_sheet::DrawingSheet;
use kelvin_engine::project::read_drawing_sheet;
use kelvin_render::Camera;
use kelvin_render::sch::{Connectivity, SchRenderSettings, SchematicSettings, SheetContext, build_sheet_scene, sheet_nets};
use serde_json::{Value, json};

use crate::mcp::ToolOutput;

const SCH_IU_PER_MM: f64 = 10_000.0;
const FIT_PIXELS: f64 = 1600.0;
const MAX_PIXELS: f64 = 8192.0;

pub const DESCRIPTION: &str = "Draws one schematic sheet as a PNG in KiCad's default colours and returns the picture with the sheet, the region, and the size. Boards are not drawn yet.";

pub fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "sheet": { "type": "string", "description": "The page number of the sheet. Default: the first sheet of the hierarchy." },
            "region": {
                "type": "array",
                "items": { "type": "number" },
                "minItems": 4,
                "maxItems": 4,
                "description": "[x1, y1, x2, y2] in mm on the page. Default: the whole page.",
            },
            "zoom": { "type": "number", "exclusiveMinimum": 0, "description": "Pixels per mm. Default: the region fits in 1600 by 1600 pixels." },
        },
        "additionalProperties": false,
    })
}

pub fn render(engine: &Engine, args: &Value) -> Result<ToolOutput, String> {
    let schematic = engine.design().schematic.as_ref().ok_or("the project has no schematic")?;
    let index = match args["sheet"].as_str() {
        Some(page) => schematic.hierarchy.iter().position(|path| path.page_number == page).ok_or_else(|| format!("no sheet has page number {page}"))?,
        None => 0,
    };
    let project = engine.project.as_ref();
    let settings = project.map_or_else(SchematicSettings::default, |p| SchematicSettings::from_project(&p.file));
    let mut context = SheetContext::new(schematic, index, &settings.text_vars);
    context.drawing_sheet = read_drawing_sheet(project.and_then(|p| p.schematic_drawing_sheet_file.as_deref())).unwrap_or_else(|_| DrawingSheet::default_sheet());
    let mut connectivity = Connectivity::defaults(&settings);
    if let Some(nets) = sheet_nets(schematic, project.map(|p| &p.file), &settings).get(index) {
        nets.apply(&mut connectivity);
    }
    let built = build_sheet_scene(&context, &SchRenderSettings::editor(&settings), &settings, &connectivity);
    let (lo, hi) = match args["region"].as_array() {
        Some(region) => {
            let mm: Vec<f64> = region.iter().filter_map(Value::as_f64).collect();
            let [x1, y1, x2, y2] = mm[..] else { return Err("argument `region`: expected four numbers".into()) };
            let iu = |v: f64| (v * SCH_IU_PER_MM).round() as i32;
            (V2::new(iu(x1.min(x2)), iu(y1.min(y2))), V2::new(iu(x1.max(x2)), iu(y1.max(y2))))
        }
        None => (V2::ZERO, built.page_size),
    };
    let span = [f64::from(hi.x - lo.x).max(1.0), f64::from(hi.y - lo.y).max(1.0)];
    let pixels_per_iu = match args["zoom"].as_f64() {
        Some(zoom) if zoom > 0.0 => zoom / SCH_IU_PER_MM,
        Some(_) => return Err("argument `zoom`: expected a positive number".into()),
        None => (FIT_PIXELS / span[0]).min(FIT_PIXELS / span[1]),
    };
    let (width, height) = ((span[0] * pixels_per_iu).round(), (span[1] * pixels_per_iu).round());
    if width > MAX_PIXELS || height > MAX_PIXELS {
        return Err(format!("the picture would be {width} by {height} pixels; the limit is {MAX_PIXELS} on each side"));
    }
    let size = (width.max(1.0) as u32, height.max(1.0) as u32);
    let camera = Camera { center: [(f64::from(lo.x) + f64::from(hi.x)) / 2.0, (f64::from(lo.y) + f64::from(hi.y)) / 2.0], pixels_per_nm: pixels_per_iu };
    let png = kelvin_render::render_png(&built.scene, &camera, size);
    let to_mm = |v: i32| f64::from(v) / SCH_IU_PER_MM;
    let structured = json!({
        "sheet": schematic.hierarchy[index].page_number,
        "region": [to_mm(lo.x), to_mm(lo.y), to_mm(hi.x), to_mm(hi.y)],
        "width": size.0,
        "height": size.1,
    });
    Ok(ToolOutput { structured: Some(structured), images: vec![png] })
}
