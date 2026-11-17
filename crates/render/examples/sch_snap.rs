use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use kelvin_engine::geom::V2;
use kelvin_engine::project::drawing_sheet::DrawingSheet;
use kelvin_engine::project::project_file::ProjectFile;
use kelvin_engine::sch::load_schematic;
use kelvin_render::sch::{build_sheet_scene, Connectivity, SchRenderSettings, SchematicSettings, SheetContext};
use kelvin_render::{render_png, render_rgba, Camera};

const USAGE: &str = "usage: sch_snap <file.kicad_sch> <sheet path | page number> <width>x<height> <scale> <out.png | out.pbm> [--view x0,y0,x1,y1 (mm)] [--plot-bw] [--time]";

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
    let mut positional = Vec::new();
    let (mut view, mut plot_bw, mut time) = (None, false, false);
    let mut raw = std::env::args().skip(1);
    while let Some(arg) = raw.next() {
        match arg.as_str() {
            "--view" => {
                let numbers: Vec<f64> = raw.next().ok_or(USAGE)?.split(',').map(|v| v.parse().map_err(|_| USAGE.to_string())).collect::<Result<_, _>>()?;
                let [x0, y0, x1, y1] = numbers[..] else { return Err(USAGE.to_string()) };
                view = Some([x0, y0, x1, y1]);
            }
            "--plot-bw" => plot_bw = true,
            "--time" => time = true,
            _ => positional.push(arg),
        }
    }
    let [file, sheet, size, scale, out] = &positional[..] else { return Err(USAGE.to_string()) };
    let (w, h) = size.split_once('x').ok_or(USAGE)?;
    Ok(Args {
        file: PathBuf::from(file),
        sheet: sheet.clone(),
        size: (w.parse().map_err(|_| USAGE)?, h.parse().map_err(|_| USAGE)?),
        scale: scale.parse().map_err(|_| USAGE)?,
        out: PathBuf::from(out),
        view,
        plot_bw,
        time,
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

/// A binary PBM of the pixels whose mean channel value is below 128.
fn pbm(rgba: &[u8], (w, h): (u32, u32)) -> Vec<u8> {
    let row_bytes = w.div_ceil(8) as usize;
    let mut out = format!("P4\n{w} {h}\n").into_bytes();
    let header = out.len();
    out.resize(header + row_bytes * h as usize, 0);
    for y in 0..h as usize {
        for x in 0..w as usize {
            let p = &rgba[(y * w as usize + x) * 4..][..3];
            if (u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])) / 3 < 128 {
                out[header + y * row_bytes + x / 8] |= 0x80 >> (x % 8);
            }
        }
    }
    out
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
    let page_size = context.page_size();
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
    let bytes = if args.out.extension().is_some_and(|e| e == "pbm") {
        pbm(&render_rgba(&built.scene, &camera, pixels), pixels)
    } else {
        render_png(&built.scene, &camera, pixels)
    };
    std::fs::write(&args.out, bytes).map_err(|e| format!("{}: {e}", args.out.display()))?;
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
