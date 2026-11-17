use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use kelvin_engine::geom::V2;
use kelvin_engine::project::drawing_sheet::DrawingSheet;
use kelvin_engine::project::project_file::ProjectFile;
use kelvin_engine::sch::load_schematic;
use kelvin_render::sch::{build_sheet_scene, Connectivity, SchRenderSettings, SchematicSettings, SheetContext};
use kelvin_render::{render_png, Camera};

const USAGE: &str = "usage: sch_snap <file.kicad_sch> <sheet path | page number> <width>x<height> <scale> <out.png> [--view x0,y0,x1,y1 (mm)] [--plot-bw] [--time]";

struct Args {
    file: PathBuf,
    sheet: String,
    size: (u32, u32),
    scale: f64,
    out: PathBuf,
    view: Option<[f64; 4]>,
    plot_bw: bool,
    time: bool,
}

fn parse_args() -> Result<Args, String> {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let positional: Vec<&String> = raw.iter().filter(|a| !a.starts_with("--")).collect();
    if positional.len() < 5 {
        return Err(USAGE.to_string());
    }
    let (w, h) = positional[2].split_once('x').ok_or(USAGE)?;
    let size = (w.parse().map_err(|_| USAGE)?, h.parse().map_err(|_| USAGE)?);
    let scale = positional[3].parse().map_err(|_| USAGE)?;
    let mut view = None;
    if let Some(k) = raw.iter().position(|a| a == "--view") {
        let numbers: Vec<f64> = raw.get(k + 1).ok_or(USAGE)?.split(',').map(|v| v.parse().map_err(|_| USAGE.to_string())).collect::<Result<_, _>>()?;
        let [x0, y0, x1, y1] = numbers[..] else { return Err(USAGE.to_string()) };
        view = Some([x0, y0, x1, y1]);
    }
    let positional: Vec<&String> = positional.into_iter().filter(|a| view.is_none() || !a.contains(',')).collect();
    Ok(Args {
        file: PathBuf::from(positional[0]),
        sheet: positional[1].clone(),
        size,
        scale,
        out: PathBuf::from(positional[4]),
        view,
        plot_bw: raw.iter().any(|a| a == "--plot-bw"),
        time: raw.iter().any(|a| a == "--time"),
    })
}

fn project_settings(file: &Path) -> (SchematicSettings, Option<DrawingSheet>) {
    let project = file.with_extension("kicad_pro");
    let Ok(text) = std::fs::read_to_string(&project) else { return (SchematicSettings::default(), None) };
    let Ok(project_file) = ProjectFile::parse(&text) else { return (SchematicSettings::default(), None) };
    let settings = SchematicSettings::from_project(&project_file);
    let sheet_file = project_file.schematic_drawing_sheet_file();
    let drawing_sheet = (!sheet_file.is_empty())
        .then(|| {
            let dir = file.parent().unwrap_or(Path::new("."));
            let resolved = sheet_file.replace("${KIPRJMOD}", &dir.to_string_lossy());
            let path = if Path::new(&resolved).is_absolute() { PathBuf::from(resolved) } else { dir.join(resolved) };
            std::fs::read_to_string(path).ok().and_then(|text| DrawingSheet::parse(&text).ok())
        })
        .flatten();
    (settings, drawing_sheet)
}

fn run(args: Args) -> Result<(), String> {
    let project_name = args.file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let schematic = load_schematic(&args.file, &project_name).map_err(|e| format!("{}: {e:?}", args.file.display()))?;
    let (schematic_settings, drawing_sheet) = project_settings(&args.file);
    let index = (0..schematic.hierarchy.len())
        .find(|&k| {
            let context = SheetContext::new(&schematic, k, &schematic_settings.text_vars);
            context.path_human_readable() == args.sheet || context.page_number() == args.sheet
        })
        .ok_or_else(|| format!("no sheet {} in {}", args.sheet, args.file.display()))?;
    let mut context = SheetContext::new(&schematic, index, &schematic_settings.text_vars);
    if let Some(sheet) = drawing_sheet {
        context.drawing_sheet = sheet;
    }
    let mut settings = if args.plot_bw { SchRenderSettings::black_and_white_plot(&schematic_settings) } else { SchRenderSettings::editor(&schematic_settings) };
    let page = &context.screen.page;
    let page_size = V2::new(kelvin_engine::sch::format::mils_to_iu(page.width_mils), kelvin_engine::sch::format::mils_to_iu(page.height_mils));
    let pixels = ((f64::from(args.size.0) * args.scale).round() as u32, (f64::from(args.size.1) * args.scale).round() as u32);
    let camera = match args.view {
        Some([x0, y0, x1, y1]) => {
            let mm = |v: f64| (v * 10_000.0).round() as i32;
            Camera::fit(V2::new(mm(x0), mm(y0)), V2::new(mm(x1), mm(y1)), pixels, 0.0)
        }
        None => Camera::fit(V2::new(0, 0), page_size, pixels, 0.0),
    };
    settings.world_per_pixel = 1.0 / camera.pixels_per_nm;
    let connectivity = Connectivity::defaults(&schematic_settings);
    let started = Instant::now();
    let built = build_sheet_scene(&context, &settings, &schematic_settings, &connectivity);
    let build_time = started.elapsed();
    if args.time {
        let items = context.screen.items.len();
        println!("{} items {} primitives build {:.1} ms", items, built.scene.primitive_count(), build_time.as_secs_f64() * 1000.0);
    }
    std::fs::write(&args.out, render_png(&built.scene, &camera, pixels)).map_err(|e| format!("{}: {e}", args.out.display()))?;
    Ok(())
}

fn main() -> ExitCode {
    match parse_args().and_then(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
