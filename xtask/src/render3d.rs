//! `cargo xtask render3d-compare [filter]`: Kelvin's `pcb render` pictures against `kicad-cli pcb render`.
//! `cargo xtask render3d-compare-models [filter]`: the same with the footprint models in the project directory.
//! `cargo xtask render3d-compare-step [filter]`: the same with every model kept, the STEP models of KiCad's library too, on
//! `STEP_BOARDS`, which name library models that this machine's install has.
//! `cargo xtask render3d-compare-presets [filter]`: the same with the user presets of `--preset`.
//! `cargo xtask render3d-bench [board]`: the frame time of the 3D viewer's renderer.
//!
//! The compare uses the ten boards of `model3d-compare`, copied without their `(model ...)` blocks to
//! `$KELVIN_ORACLE/3d-render/<name>/`, so the pictures show the boards without component models. The models compare
//! uses the five boards of `model3d-compare vrml-models` in `$KELVIN_ORACLE/3d-render-models/<name>/`: the copies keep
//! the VRML models of their project directory and drop the models of KiCad's library, which kicad-cli takes as STEP
//! files (a loader that Kelvin does not have yet). The report counts the dropped library models, and among them those
//! whose STEP file is not in this machine's partial KiCad install. The models compare also draws the boards of
//! `xtask/fixtures/render3d` (`FIXTURE_BOARDS`), copied with every file of their directory: `idf` has IDF component
//! outlines cut from KiCad's `utils/idftools/idf_examples`. After a change of a fixture, delete its work directory, so
//! that kicad-cli draws it again. Each board is drawn
//! from its six sides with the default options: 1600 x 900 pixels in the window, a transparent background. kicad-cli
//! runs once per picture and its output is kept as `kicad-<side>.png`; Kelvin writes `kelvin-<side>.png` through the
//! same command line.
//!
//! The presets compare draws `PRESET_BOARDS` without models from the top and the bottom with each preset of
//! `xtask/fixtures/render3d/presets/3d_viewer.json`. Both programs read that file as the user's `3d_viewer.json` from the
//! private settings directory `$KELVIN_ORACLE/3d-render-presets/config` (`KICAD_CONFIG_HOME`), which the gate sets up
//! before each run and gives to a second run of itself. The preset `legacy colors` is drawn with
//! `--use-board-stackup-colors`, which that name turns off; the pictures are `kicad-<preset>-<side>.png`.
//!
//! kicad-cli always draws with the ray tracer and Kelvin with the OpenGL renderer of the 3D viewer, so the shading
//! differs. The gate measures two things per picture. Coverage: the pixels with an alpha of 128 or more in one picture
//! and no such pixel in their 3 x 3 neighbourhood in the other picture, as a fraction of the pixels with an alpha of
//! 128 or more in either picture (1 or more in the models compare: `MODELS_COVERAGE_ALPHA`). The neighbourhood absorbs edges that the two kinds of anti-aliasing put one pixel
//! apart, such as the copper on the board edge, 0.6 pixels thick in a side view. Colour: the mean absolute
//! difference of the alpha-premultiplied RGBA channels (0 to 255) over the pixels that either picture covers. A picture
//! fails when an output is missing, the sizes differ, or the coverage differs by more than `COVERAGE_TOLERANCE`. The
//! report gives the largest colour difference: the tolerance that the two renderers reach. `compare-<side>.png` puts
//! Kelvin's picture above kicad-cli's on grey, for judging by eye.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs};

use kelvin_engine::jobs::Job;

use crate::model3d::{prepare, Models, BOARDS, MODEL_BOARDS, STEP_BOARDS};

const SIDES: [&str; 6] = ["top", "bottom", "left", "right", "front", "back"];

const PRESET_BOARDS: &[&str] = &["pic_programmer/pic_programmer.kicad_pcb", "microwave/microwave.kicad_pcb", "stickhub/StickHub.kicad_pcb"];

const PRESETS: [(&str, &[&str]); 3] = [("Blue mask", &[]), ("Bare copper", &[]), ("legacy colors", &["--use-board-stackup-colors"])];

const PRESET_SIDES: [&str; 2] = ["top", "bottom"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gate {
    Plain,
    Models,
    Step,
    Presets,
}

const FIXTURE_BOARDS: &[&str] = &["idf/idf.kicad_pcb"];

const COVERAGE_TOLERANCE: f64 = 0.02;

const COVERAGE_ALPHA: u8 = 128;

/// The models compare counts every pixel with some alpha as covered. The OpenGL renderer blends a transparent material
/// (the glass of a valve) into the alpha channel, so a pixel with glass alone keeps a low alpha; the ray tracer gives
/// every pixel that a ray hits the full alpha.
const MODELS_COVERAGE_ALPHA: u8 = 1;

const TIMEOUT: Duration = Duration::from_secs(600);

const BENCH_FRAMES: usize = 120;

struct Picture {
    size: (usize, usize),
    rgba: Vec<u8>,
}

fn read_png(path: &Path) -> Option<Picture> {
    let mut decoder = png::Decoder::new(std::io::BufReader::new(fs::File::open(path).ok()?));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    (info.color_type == png::ColorType::Rgba).then_some(())?;
    buf.truncate(info.buffer_size());
    Some(Picture { size: (info.width as usize, info.height as usize), rgba: buf })
}

fn premultiplied(pixel: &[u8]) -> [f64; 4] {
    let alpha = f64::from(pixel[3]) / 255.0;
    [f64::from(pixel[0]) * alpha, f64::from(pixel[1]) * alpha, f64::from(pixel[2]) * alpha, f64::from(pixel[3])]
}

/// The pixels with an alpha of at least `threshold`.
fn coverage(picture: &Picture, threshold: u8) -> Vec<bool> {
    picture.rgba.chunks_exact(4).map(|pixel| pixel[3] >= threshold).collect()
}

/// The pixels with a covered pixel in their 3 x 3 neighbourhood.
fn near(covered: &[bool], (width, height): (usize, usize)) -> Vec<bool> {
    (0..width * height)
        .map(|i| {
            let (x, y) = (i % width, i / width);
            (y.saturating_sub(1)..(y + 2).min(height)).any(|ny| (x.saturating_sub(1)..(x + 2).min(width)).any(|nx| covered[ny * width + nx]))
        })
        .collect()
}

/// The coverage difference and the colour difference of two pictures of the same size.
fn difference(ours: &Picture, theirs: &Picture, threshold: u8) -> (f64, f64) {
    let (covered_ours, covered_theirs) = (coverage(ours, threshold), coverage(theirs, threshold));
    let (near_ours, near_theirs) = (near(&covered_ours, ours.size), near(&covered_theirs, theirs.size));
    let (mut either, mut one, mut sum) = (0usize, 0usize, 0.0);
    for (i, (a, b)) in ours.rgba.chunks_exact(4).zip(theirs.rgba.chunks_exact(4)).enumerate() {
        if !covered_ours[i] && !covered_theirs[i] {
            continue;
        }
        either += 1;
        if covered_ours[i] && !near_theirs[i] || covered_theirs[i] && !near_ours[i] {
            one += 1;
        }
        let (a, b) = (premultiplied(a), premultiplied(b));
        sum += (0..4).map(|c| (a[c] - b[c]).abs()).sum::<f64>() / 4.0;
    }
    if either == 0 {
        return (0.0, 0.0);
    }
    (one as f64 / either as f64, sum / either as f64)
}

/// Kelvin's picture above kicad-cli's, both on grey.
fn write_comparison(ours: &Picture, theirs: &Picture, path: &Path) {
    let (width, height) = ours.size;
    let on_grey = |pixel: &[u8]| -> [u8; 3] {
        let alpha = u32::from(pixel[3]);
        [0, 1, 2].map(|c| ((u32::from(pixel[c]) * alpha + 128 * (255 - alpha)) / 255) as u8)
    };
    let rgb: Vec<u8> = ours.rgba.chunks_exact(4).chain(theirs.rgba.chunks_exact(4)).flat_map(on_grey).collect();
    let file = fs::File::create(path).expect("create the comparison picture");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width as u32, (height * 2) as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("comparison PNG header");
    writer.write_image_data(&rgb).expect("comparison PNG data");
}

/// The library models of a board, `${KICAD...}` names, and how many of them have no STEP file in `models_dir`, the 3D
/// model folder of the KiCad install.
fn library_models(board: &Path, models_dir: &Path) -> (usize, usize) {
    let text = fs::read_to_string(board).expect("read the board");
    let names: Vec<&str> = text
        .match_indices("(model \"${KICAD")
        .filter_map(|(at, found)| text[at + found.len()..].split('"').next())
        .filter_map(|name| name.split_once("_3DMODEL_DIR}/").map(|(_, path)| path))
        .collect();
    let absent = names.iter().filter(|path| !models_dir.join(Path::new(path).with_extension("step")).exists()).count();
    (names.len(), absent)
}

/// The numbers of a summary line of `compare` after `label`: pictures, pictures within the tolerance, the largest
/// colour difference, failures.
fn summary_numbers(line: &str, label: &str) -> Option<Vec<f64>> {
    let rest = line.strip_prefix(label)?;
    Some(rest.split([' ', ',']).filter_map(|word| word.parse().ok()).collect())
}

/// Runs the compare of each board in a child process of its own, so that each board's GPU device is gone before the
/// next board starts: the lanes share one GPU, and a long run in one process ran out of GPU memory.
fn compare_each(command: &str, boards: &[&str]) -> ExitCode {
    let exe = env::current_exe().expect("the path of the xtask binary");
    let (mut totals, mut failed_boards) = ([0.0f64; 6], Vec::new());
    for relative in boards {
        let output = Command::new(&exe).args([command, relative]).stderr(Stdio::inherit()).output().expect("start a child compare");
        let text = String::from_utf8_lossy(&output.stdout);
        print!("{text}");
        let mut summarised = false;
        for line in text.lines() {
            if let Some(n) = summary_numbers(line, "render3d-compare: ").filter(|n| n.len() == 5) {
                (totals[0], totals[1], totals[2], totals[3]) = (totals[0] + n[0], totals[1] + n[1], totals[2].max(n[3]), totals[3] + n[4]);
                summarised = true;
            }
            if let Some(n) = summary_numbers(line, "library models dropped: ").filter(|n| n.len() == 2) {
                (totals[4], totals[5]) = (totals[4] + n[0], totals[5] + n[1]);
            }
        }
        if !summarised || !output.status.success() {
            failed_boards.push(*relative);
        }
    }
    println!(
        "{command}, one process per board: {} pictures, {} within {:.0} % coverage, largest colour difference {:.1}, {} failed",
        totals[0],
        totals[1],
        COVERAGE_TOLERANCE * 100.0,
        totals[2],
        totals[3]
    );
    if command.ends_with("models") {
        println!("library models dropped: {}, {} of them without a STEP file in the partial KiCad install", totals[4], totals[5]);
    }
    for board in &failed_boards {
        println!("FAIL {board}");
    }
    if failed_boards.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// Copies every file of the fixture board's directory to `work` once. Returns the board copy.
fn copy_fixture(board: &Path, work: &Path) -> PathBuf {
    let copy = work.join(board.file_name().expect("a board has a name"));
    if !copy.exists() {
        fs::create_dir_all(work).expect("create the work directory");
        for entry in fs::read_dir(board.parent().expect("a board has a directory")).expect("list the fixture directory") {
            let path = entry.expect("a fixture file").path();
            fs::copy(&path, work.join(path.file_name().expect("a file has a name"))).expect("copy a fixture file");
        }
    }
    copy
}

/// Writes the presets fixture as the user's `3d_viewer.json` of the private settings directory and drops the theme
/// that an earlier kicad-cli run saved there. Then runs the gate again with that directory as `KICAD_CONFIG_HOME`,
/// unless this run already has it. `None` when this run has it.
fn with_preset_settings(oracle: &Path, args: &[&str]) -> Option<ExitCode> {
    let config = oracle.join("config");
    if env::var_os("KICAD_CONFIG_HOME").is_some_and(|home| Path::new(&home) == config) {
        return None;
    }
    let version = config.join("10.0");
    let _ = fs::remove_dir_all(version.join("colors"));
    fs::create_dir_all(&version).expect("create the settings directory");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/render3d/presets/3d_viewer.json");
    fs::copy(fixture, version.join("3d_viewer.json")).expect("copy the presets fixture");
    let exe = env::current_exe().expect("the path of the xtask binary");
    let status = Command::new(exe).args(args).env("KICAD_CONFIG_HOME", &config).status().expect("start the gate with the settings directory");
    Some(if status.success() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// The pictures of a board: their name, and the options of `pcb render` that draw them.
fn pictures_of(gate: Gate) -> Vec<(String, Vec<&'static str>)> {
    match gate {
        Gate::Plain | Gate::Models | Gate::Step => SIDES.iter().map(|&side| (side.to_owned(), vec!["--side", side])).collect(),
        Gate::Presets => PRESETS
            .iter()
            .flat_map(|&(preset, flags)| {
                PRESET_SIDES.iter().map(move |&side| {
                    let name = format!("{}-{side}", preset.replace(' ', "-"));
                    (name, [&["--side", side, "--preset", preset][..], flags].concat())
                })
            })
            .collect(),
    }
}

/// Without a filter, each board runs in a process of its own (`compare_each`).
pub fn compare(gate: Gate, filter: Option<&str>) -> ExitCode {
    let (command, directory, boards, kind) = match gate {
        Gate::Models => ("render3d-compare-models", "3d-render-models", [MODEL_BOARDS, FIXTURE_BOARDS].concat(), Models::Project),
        Gate::Step => ("render3d-compare-step", "3d-render-step", STEP_BOARDS.to_vec(), Models::Library),
        Gate::Plain => ("render3d-compare", "3d-render", BOARDS.to_vec(), Models::None),
        Gate::Presets => ("render3d-compare-presets", "3d-render-presets", PRESET_BOARDS.to_vec(), Models::None),
    };
    let models = gate == Gate::Models || gate == Gate::Step;
    let dropping = gate == Gate::Models;
    let oracle = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join(directory);
    if gate == Gate::Presets {
        let args: Vec<&str> = [command].into_iter().chain(filter).collect();
        if let Some(code) = with_preset_settings(&oracle, &args) {
            return code;
        }
    }
    let Some(filter) = filter else { return compare_each(command, &boards) };
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/render3d");
    let demos = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad/demos");
    let cli = env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml");
    let models_dir = Path::new(&cli).parent().and_then(Path::parent).map(|root| root.join("share/kicad/3dmodels")).unwrap_or_default();
    let (mut pictures, mut largest, mut failed) = (0, 0.0f64, Vec::new());
    let (mut dropped, mut absent) = (0, 0);
    for relative in boards.iter().filter(|b| b.contains(filter)) {
        let fixture = FIXTURE_BOARDS.contains(relative);
        let board = if fixture { fixtures.join(relative) } else { demos.join(relative) };
        let stem = board.file_stem().expect("a board has a name").to_string_lossy().into_owned();
        let work = oracle.join(&stem);
        let copy = if fixture { copy_fixture(&board, &work) } else { prepare(&board, &work, kind, &demos, &cli) };
        if dropping {
            let (board_dropped, board_absent) = library_models(&board, &models_dir);
            println!("{stem}: {board_dropped} library models dropped, {board_absent} of them without a STEP file in the install");
            (dropped, absent) = (dropped + board_dropped, absent + board_absent);
        }
        for (side, options) in pictures_of(gate) {
            pictures += 1;
            let name = format!("{stem} {side}");
            let expected_path = work.join(format!("kicad-{side}.png"));
            if !expected_path.exists() {
                let started = Instant::now();
                let mut command = Command::new(&cli);
                command.args(["pcb", "render"]).args(&options).arg("-o").arg(&expected_path).arg(&copy);
                let finished = super::run_with_timeout(command.stdout(Stdio::null()).stderr(Stdio::null()), TIMEOUT);
                println!("{name}: kicad-cli {} in {:.1} s", if finished { "finished" } else { "timed out" }, started.elapsed().as_secs_f64());
            }
            let actual_path = work.join(format!("kelvin-{side}.png"));
            let _ = fs::remove_file(&actual_path);
            let started = Instant::now();
            let argv: Vec<String> = ["kelvin", "pcb", "render"]
                .into_iter()
                .chain(options.iter().copied())
                .chain(["-o"])
                .map(|s| s.to_string())
                .chain([actual_path.to_string_lossy().into_owned(), copy.to_string_lossy().into_owned()])
                .collect();
            let outcome = kelvin_cli::cli::execute(&argv);
            let seconds = started.elapsed().as_secs_f64();
            let (Some(theirs), Some(ours)) = (read_png(&expected_path), read_png(&actual_path)) else {
                failed.push(format!("{name}: an output is missing (Kelvin exit {}: {}{})", outcome.code, outcome.stdout, outcome.stderr));
                continue;
            };
            if ours.size != theirs.size {
                failed.push(format!("{name}: Kelvin {:?} pixels, kicad-cli {:?}", ours.size, theirs.size));
                continue;
            }
            write_comparison(&ours, &theirs, &work.join(format!("compare-{side}.png")));
            let (coverage, colour) = difference(&ours, &theirs, if models { MODELS_COVERAGE_ALPHA } else { COVERAGE_ALPHA });
            largest = largest.max(colour);
            println!("{name}: coverage differs in {:.2} %, colour difference {colour:.1} (Kelvin {seconds:.1} s)", coverage * 100.0);
            if coverage > COVERAGE_TOLERANCE {
                failed.push(format!("{name}: coverage differs in {:.2} %", coverage * 100.0));
            }
        }
    }
    println!(
        "render3d-compare: {pictures} pictures, {} within {:.0} % coverage, largest colour difference {largest:.1}, {} failed",
        pictures - failed.len(),
        COVERAGE_TOLERANCE * 100.0,
        failed.len()
    );
    if dropping {
        println!("library models dropped: {dropped}, {absent} of them without a STEP file in the partial KiCad install");
    }
    for failure in &failed {
        println!("FAIL {failure}");
    }
    if failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// Loads the board as `kelvin pcb render` does, then draws `BENCH_FRAMES` frames of 1600 x 900 pixels while the
/// camera turns once about the board normal.
pub fn bench(board: Option<&str>) -> ExitCode {
    let demos = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad/demos");
    let board = board.map_or_else(|| demos.join("jetson-agx-thor-baseboard/jetson-agx-thor-baseboard.kicad_pcb"), PathBuf::from);
    let argv: Vec<String> = ["kelvin", "pcb", "render", "-o", "bench.png"].iter().map(|s| s.to_string()).chain([board.to_string_lossy().into_owned()]).collect();
    let job = match kelvin_cli::cli::job_from_argv(&argv) {
        Ok(Job::PcbRender(job)) => job,
        Ok(_) => unreachable!("pcb render makes a render job"),
        Err(failure) => {
            eprintln!("render3d-bench: {}", failure.message.unwrap_or_default());
            return ExitCode::FAILURE;
        }
    };
    let times = match kelvin_cli::cli::pcb_render::frame_times(&job, BENCH_FRAMES, std::f32::consts::TAU / BENCH_FRAMES as f32) {
        Ok(times) => times,
        Err(messages) => {
            eprintln!("render3d-bench: {messages}");
            return ExitCode::FAILURE;
        }
    };
    let mut frames = times.frames.clone();
    frames.sort();
    let ms = |duration: Duration| duration.as_secs_f64() * 1000.0;
    let mean = frames.iter().map(|frame| ms(*frame)).sum::<f64>() / frames.len() as f64;
    println!(
        "render3d-bench {}: {} triangles, load {:.1} s; {} frames of {}x{}: median {:.2} ms, mean {mean:.2} ms, 95th percentile {:.2} ms, slowest {:.2} ms",
        board.file_stem().expect("a board has a name").to_string_lossy(),
        times.triangles,
        times.load.as_secs_f64(),
        frames.len(),
        job.width,
        job.height,
        ms(frames[frames.len() / 2]),
        ms(frames[frames.len() * 95 / 100]),
        ms(frames[frames.len() - 1]),
    );
    ExitCode::SUCCESS
}
