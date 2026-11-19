//! `cargo xtask render3d-compare [filter]`: Kelvin's `pcb render` pictures against `kicad-cli pcb render`.
//! `cargo xtask render3d-bench [board]`: the frame time of the 3D viewer's renderer.
//!
//! The compare uses the ten boards of `model3d-compare`, copied without their `(model ...)` blocks to
//! `$KELVIN_ORACLE/3d-render/<name>/`, so the pictures show the boards without component models. Each board is drawn
//! from its six sides with the default options: 1600 x 900 pixels in the window, a transparent background. kicad-cli
//! runs once per picture and its output is kept as `kicad-<side>.png`; Kelvin writes `kelvin-<side>.png` through the
//! same command line.
//!
//! kicad-cli always draws with the ray tracer and Kelvin with the OpenGL renderer of the 3D viewer, so the shading
//! differs. The gate measures two things per picture. Coverage: the pixels with an alpha of 128 or more in one picture
//! and no such pixel in their 3 x 3 neighbourhood in the other picture, as a fraction of the pixels with an alpha of
//! 128 or more in either picture. The neighbourhood absorbs edges that the two kinds of anti-aliasing put one pixel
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

use crate::model3d::{prepare, Models, BOARDS};

const SIDES: [&str; 6] = ["top", "bottom", "left", "right", "front", "back"];

const COVERAGE_TOLERANCE: f64 = 0.02;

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

fn coverage(picture: &Picture) -> Vec<bool> {
    picture.rgba.chunks_exact(4).map(|pixel| pixel[3] >= 128).collect()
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
fn difference(ours: &Picture, theirs: &Picture) -> (f64, f64) {
    let (covered_ours, covered_theirs) = (coverage(ours), coverage(theirs));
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

pub fn compare(filter: Option<&str>) -> ExitCode {
    let demos = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad/demos");
    let oracle = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join("3d-render");
    let cli = env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml");
    let (mut pictures, mut largest, mut failed) = (0, 0.0f64, Vec::new());
    for relative in BOARDS.iter().filter(|b| filter.is_none_or(|f| b.contains(f))) {
        let board = demos.join(relative);
        let stem = board.file_stem().expect("a board has a name").to_string_lossy().into_owned();
        let work = oracle.join(&stem);
        let copy = prepare(&board, &work, Models::None, &demos, &cli);
        for side in SIDES {
            pictures += 1;
            let name = format!("{stem} {side}");
            let expected_path = work.join(format!("kicad-{side}.png"));
            if !expected_path.exists() {
                let started = Instant::now();
                let mut command = Command::new(&cli);
                command.args(["pcb", "render", "--side", side, "-o"]).arg(&expected_path).arg(&copy);
                let finished = super::run_with_timeout(command.stdout(Stdio::null()).stderr(Stdio::null()), TIMEOUT);
                println!("{name}: kicad-cli {} in {:.1} s", if finished { "finished" } else { "timed out" }, started.elapsed().as_secs_f64());
            }
            let actual_path = work.join(format!("kelvin-{side}.png"));
            let _ = fs::remove_file(&actual_path);
            let started = Instant::now();
            let argv: Vec<String> = ["kelvin", "pcb", "render", "--side", side, "-o"]
                .iter()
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
            let (coverage, colour) = difference(&ours, &theirs);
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
