use kelvin_engine::core::Engine;
use kelvin_render::export::Shot;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::Failure;
use crate::outputs::{self, Outputs, Reach};
use crate::picture::Image;

const OP: &str = "kelvin.export.render3d";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Side {
    Top,
    Bottom,
}

impl Side {
    fn word(self) -> &'static str {
        match self {
            Side::Top => "top",
            Side::Bottom => "bottom",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Render3dArgs {
    #[serde(default = "top")]
    side: Side,
    #[serde(default)]
    file: String,
    #[serde(default = "wide")]
    width: u32,
    #[serde(default)]
    angled: bool,
    #[serde(default)]
    picture: bool,
}

fn top() -> Side {
    Side::Top
}

fn wide() -> u32 {
    1600
}

fn flat(engine: &Engine, side: Side, width: u32, angled: bool) -> Result<Image, String> {
    let board = outputs::board_path(engine, OP).map_err(|failure| failure.to_string())?;
    let outline = engine.ax().outline();
    let aspect = outline.map_or(0.75, |outline| (outline.height() as f64 / (outline.width() as f64).max(1.0)).clamp(0.2, 3.0));
    let height = ((f64::from(width) * aspect * 1.2).round() as u32).max(240);
    let shot = if angled { Shot { size: (width, height), bottom: side == Side::Bottom, ..Shot::default() } } else { Shot { size: (width, height), tilt_degrees: 0.0, turn_degrees: 0.0, bottom: side == Side::Bottom, ..Shot::default() } };
    super::studio(engine, &board, shot)
}

pub(crate) fn render3d(engine: &Engine, reach: &Reach, written: &mut Outputs, args: Render3dArgs) -> Result<Value, Failure> {
    let board = outputs::board_path(engine, OP)?;
    let file = if args.file.is_empty() { format!("3d/{}-{}.png", outputs::stem(&board), args.side.word()) } else { args.file.clone() };
    let root = outputs::project_dir(engine, OP)?;
    let target = outputs::target(engine, OP, &file, "png")?;
    if reach.dry {
        return Ok(json!({ "would_write": file }));
    }
    let width = args.width.clamp(200, 4000);
    let image = flat(engine, args.side, width, args.angled).map_err(|cause| Failure::new("the 3D render failed", OP, cause, ""))?;
    let png = crate::picture::stack(&image, &[]).map_err(|cause| Failure::new("the 3D render failed", OP, cause, ""))?;
    outputs::write(OP, &target, &png)?;
    written.record(&target);
    if args.picture {
        written.picture = Some(png);
        written.asked_to_show = true;
    }
    Ok(json!({ "file": super::shown(&root, &target), "side": args.side.word(), "size": [image.size.0, image.size.1] }))
}
