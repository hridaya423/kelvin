// Port of KiCad 10.0.8 pcbnew/tools/drawing_tool.cpp (DrawDimension: the attributes at SET_ORIGIN, the end and
// height steps, constrainDimension) and pcbnew/board_design_settings.cpp (the `defaults.dimension*` parameters).

use crate::geom::V2;
use crate::geom::geometry_utils::get_vector_snapped45;
use crate::pcb::board::Board;
use crate::pcb::dimension::{ArrowDirection, Dimension, DimensionKind};
use crate::pcb::item::Drawing;
use crate::pcb::layer::PcbLayerId;
use crate::pcb::units::{mils_to_iu, mm_to_iu};
use crate::project::Project;
use crate::settings::params::{Param, ParamEnum, Spec};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::Design;
use super::pcb_draw::{DOCUMENT, add_drawing, drawing_layer_of, line_thickness, point, target_board};
use super::pcb_text::{is_back_layer, text_defaults};
use super::CommandError;

const ARROW_DOC: &str = "Where the arrow heads sit on the crossbar: outward, KiCad's default for a new dimension, or inward, as the Switch Dimension Arrows action sets it.";

const LAYER_DOC: &str = "The layer of the dimension, KiCad's active layer: a layer name of the board, such as Cmts.User.";

pub(super) const ADD_DIMENSION_ALIGNED: CommandDef = CommandDef {
    name: "board.add_dimension_aligned",
    effects: &[],
    title: "Draw an aligned dimension",
    description: "Draws a dimension that measures the distance from start to end along their line, as KiCad's \
                  aligned dimension tool commits it: the board setup's dimension defaults and the text defaults of \
                  the layer, with the crossbar at the signed height from the measured line.",
    args: &[
        ArgDef::new("layer", ArgKind::Text, LAYER_DOC).required(),
        ArgDef::new("start", ArgKind::Point, "The first measured point, [x, y] in nanometres.").required(),
        ArgDef::new("end", ArgKind::Point, "The second measured point, [x, y] in nanometres.").required(),
        ArgDef::new("height", ArgKind::Integer, "The signed distance of the crossbar from the measured line, in nanometres.")
            .required(),
        ArgDef::new("arrow_direction", ArgKind::Text, ARROW_DOC).default("\"outward\"").values(&["outward", "inward"]),
        DOCUMENT,
    ],
    kicad_actions: &["pcbnew.InteractiveDrawing.alignedDimension"],
    run: add_aligned,
};

pub(super) const ADD_DIMENSION_ORTHOGONAL: CommandDef = CommandDef {
    name: "board.add_dimension_orthogonal",
    effects: &[],
    title: "Draw an orthogonal dimension",
    description: "Draws a dimension that measures the horizontal or the vertical distance from start to end, as \
                  KiCad's orthogonal dimension tool commits it, with the board setup's dimension defaults and the \
                  text defaults of the layer.",
    args: &[
        ArgDef::new("layer", ArgKind::Text, LAYER_DOC).required(),
        ArgDef::new("start", ArgKind::Point, "The first measured point, [x, y] in nanometres.").required(),
        ArgDef::new("end", ArgKind::Point, "The second measured point, [x, y] in nanometres.").required(),
        ArgDef::new("height", ArgKind::Integer, "The signed offset of the crossbar from the start, in nanometres.")
            .required(),
        ArgDef::new("vertical", ArgKind::Bool, "Measure the vertical distance; otherwise the horizontal one.").required(),
        ArgDef::new("arrow_direction", ArgKind::Text, ARROW_DOC).default("\"outward\"").values(&["outward", "inward"]),
        DOCUMENT,
    ],
    kicad_actions: &["pcbnew.InteractiveDrawing.orthogonalDimension"],
    run: add_orthogonal,
};

pub(super) const ADD_DIMENSION_CENTER: CommandDef = CommandDef {
    name: "board.add_dimension_center",
    effects: &[],
    title: "Draw a center mark",
    description: "Draws a center mark at a centre, with the arm towards the end snapped to a multiple of 45 degrees, \
                  as KiCad's center dimension tool commits it.",
    args: &[
        ArgDef::new("layer", ArgKind::Text, LAYER_DOC).required(),
        ArgDef::new("center", ArgKind::Point, "The centre, [x, y] in nanometres.").required(),
        ArgDef::new("end", ArgKind::Point, "The end of one arm, [x, y] in nanometres.").required(),
        DOCUMENT,
    ],
    kicad_actions: &["pcbnew.InteractiveDrawing.centerDimension"],
    run: add_center,
};

pub(super) const ADD_DIMENSION_RADIAL: CommandDef = CommandDef {
    name: "board.add_dimension_radial",
    effects: &[],
    title: "Draw a radial dimension",
    description: "Draws a dimension that measures the radius from a centre to a point, as KiCad's radial dimension \
                  tool commits it: the text sits beyond the leader's knee, on the side of the point, with the board \
                  setup's dimension defaults and the text defaults of the layer.",
    args: &[
        ArgDef::new("layer", ArgKind::Text, LAYER_DOC).required(),
        ArgDef::new("center", ArgKind::Point, "The centre, [x, y] in nanometres.").required(),
        ArgDef::new("end", ArgKind::Point, "The measured point on the radius, [x, y] in nanometres.").required(),
        ArgDef::new("arrow_direction", ArgKind::Text, ARROW_DOC).default("\"outward\"").values(&["outward", "inward"]),
        DOCUMENT,
    ],
    kicad_actions: &["pcbnew.InteractiveDrawing.radialDimension"],
    run: add_radial,
};

pub(super) const ADD_DIMENSION_LEADER: CommandDef = CommandDef {
    name: "board.add_dimension_leader",
    effects: &[],
    title: "Draw a leader",
    description: "Draws a leader as KiCad's leader tool commits it: an arrow at the start, a line to the end and a text                   beyond the end, on the side of the end that faces away from the start. The text is the argument; it                   is not a measurement. A leader whose start and end are the same point is not valid.",
    args: &[
        ArgDef::new("layer", ArgKind::Text, LAYER_DOC).required(),
        ArgDef::new("start", ArgKind::Point, "The tip of the arrow, [x, y] in nanometres.").required(),
        ArgDef::new("end", ArgKind::Point, "The end of the line, [x, y] in nanometres.").required(),
        ArgDef::new("text", ArgKind::Text, "The text of the leader.").default("\"Leader\""),
        DOCUMENT,
    ],
    kicad_actions: &["pcbnew.InteractiveDrawing.leader"],
    run: add_leader,
};

pub(super) struct MeasurementDefaults {
    pub(super) units_mode: i32,
    pub(super) units_format: i32,
    pub(super) precision: i32,
    pub(super) suppress_zeroes: bool,
    pub(super) text_position: i32,
    pub(super) keep_text_aligned: bool,
}

pub(super) fn measurement_defaults(project: Option<&Project>) -> MeasurementDefaults {
    let settings = project.and_then(|project| project.file.get("board.design_settings"));
    let enumeration = |path: &str, default: i32, min: i32, max: i32| {
        let mut value = default;
        if let Some(settings) = settings {
            ParamEnum::new(path, default, min, max).load(&mut value, settings, true);
        }
        value
    };
    let flag = |path: &str, default: bool| {
        let mut value = default;
        if let Some(settings) = settings {
            Param::new(path, default).load(&mut value, settings, true);
        }
        value
    };
    MeasurementDefaults {
        units_mode: enumeration("defaults.dimension_units", 3, 0, 3),
        precision: enumeration("defaults.dimension_precision", 4, 0, 9),
        units_format: enumeration("defaults.dimensions.units_format", 0, 0, 2),
        suppress_zeroes: flag("defaults.dimensions.suppress_zeroes", true),
        text_position: enumeration("defaults.dimensions.text_position", 0, 0, 1),
        keep_text_aligned: flag("defaults.dimensions.keep_text_aligned", true),
    }
}

fn arrow_and_offset(project: Option<&Project>) -> (i32, i32) {
    let settings = project.and_then(|project| project.file.get("board.design_settings"));
    let value = |path: &str, default: i32| {
        let mut value = default;
        if let Some(settings) = settings {
            Param::new(path, default).load(&mut value, settings, true);
        }
        value
    };
    (value("defaults.dimensions.arrow_length", mils_to_iu(50.0)), value("defaults.dimensions.extension_offset", mm_to_iu(0.5)))
}

fn new_dimension(board: &Board, project: Option<&Project>, layer: PcbLayerId, kind: DimensionKind, origin: V2) -> Dimension {
    let mut dimension = Dimension::new(kind);
    if !matches!(dimension.kind, DimensionKind::Center | DimensionKind::Leader { .. }) {
        let defaults = measurement_defaults(project);
        dimension.set_units_mode(defaults.units_mode);
        dimension.units_format = defaults.units_format;
        dimension.precision = defaults.precision;
        dimension.suppress_zeroes = defaults.suppress_zeroes;
        dimension.text_position = defaults.text_position;
        dimension.keep_text_aligned = defaults.keep_text_aligned;
    }
    let text = text_defaults(project, layer);
    dimension.text.layer = layer;
    dimension.text.base.mirrored = is_back_layer(board, layer);
    dimension.text.base.size = text.size;
    dimension.text.base.stroke_width = text.thickness;
    dimension.text.base.italic = text.italic;
    dimension.line_thickness = line_thickness(project, layer);
    (dimension.arrow_length, dimension.extension_offset) = arrow_and_offset(project);
    (dimension.start, dimension.end) = (origin, origin);
    dimension.update();
    dimension
}

fn measured_points(args: &Args, origin: &str) -> Result<(V2, V2), CommandError> {
    let (start, end) = (point(args, origin)?, point(args, "end")?);
    if start == end {
        return Err(CommandError::argument("end", "a dimension whose origin and end are the same point is not valid".to_string()));
    }
    Ok((start, end))
}

fn set_arrow_direction(dimension: &mut Dimension, args: &Args) {
    dimension.arrow_direction = if args.text("arrow_direction") == "inward" { ArrowDirection::Inward } else { ArrowDirection::Outward };
}

fn add_dimension(commit: &mut Commit, args: &Args, dimension: Dimension) -> Result<(), CommandError> {
    add_drawing(commit, args, Drawing::Dimension(Box::new(dimension)))
}

fn height(args: &Args) -> Result<i32, CommandError> {
    let height = args.int("height");
    i32::try_from(height).map_err(|_| CommandError::argument("height", format!("{height} is out of range")))
}

pub fn dimension_preview(design: &Design, project: Option<&Project>, command: &str, json: &serde_json::Value) -> Result<Dimension, CommandError> {
    let definition = [ADD_DIMENSION_ALIGNED, ADD_DIMENSION_ORTHOGONAL, ADD_DIMENSION_CENTER, ADD_DIMENSION_RADIAL, ADD_DIMENSION_LEADER]
        .into_iter()
        .find(|definition| definition.name == command)
        .ok_or_else(|| CommandError::Refused(format!("{command} is not a dimension command")))?;
    let args = Args::parse(definition.args, json)?;
    match command {
        "board.add_dimension_aligned" => build_aligned(design, project, &args),
        "board.add_dimension_orthogonal" => build_orthogonal(design, project, &args),
        "board.add_dimension_center" => build_center(design, project, &args),
        "board.add_dimension_leader" => build_leader(design, project, &args),
        _ => build_radial(design, project, &args),
    }
}

fn add_aligned(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let dimension = build_aligned(commit.design(), commit.project(), args)?;
    add_dimension(commit, args, dimension)
}

fn build_aligned(design: &Design, project: Option<&Project>, args: &Args) -> Result<Dimension, CommandError> {
    let layer = drawing_layer_of(design, args)?;
    let board = target_board(design, args)?;
    let (start, end) = measured_points(args, "start")?;
    let height = height(args)?;
    let mut dimension = new_dimension(&board, project, layer, DimensionKind::Aligned { height: 0, extension_height: 0 }, start);
    dimension.end = end;
    if let DimensionKind::Aligned { height: h, .. } = &mut dimension.kind {
        *h = height;
    }
    set_arrow_direction(&mut dimension, args);
    dimension.update();
    Ok(dimension)
}

fn add_orthogonal(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let dimension = build_orthogonal(commit.design(), commit.project(), args)?;
    add_dimension(commit, args, dimension)
}

fn build_orthogonal(design: &Design, project: Option<&Project>, args: &Args) -> Result<Dimension, CommandError> {
    let layer = drawing_layer_of(design, args)?;
    let board = target_board(design, args)?;
    let (start, end) = measured_points(args, "start")?;
    let height = height(args)?;
    let kind = DimensionKind::Orthogonal { height: 0, extension_height: 0, vertical: false };
    let mut dimension = new_dimension(&board, project, layer, kind, start);
    dimension.end = end;
    if let DimensionKind::Orthogonal { height: h, vertical, .. } = &mut dimension.kind {
        (*h, *vertical) = (height, args.bool("vertical"));
    }
    set_arrow_direction(&mut dimension, args);
    dimension.update();
    Ok(dimension)
}

fn add_center(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let dimension = build_center(commit.design(), commit.project(), args)?;
    add_dimension(commit, args, dimension)
}

fn build_center(design: &Design, project: Option<&Project>, args: &Args) -> Result<Dimension, CommandError> {
    let layer = drawing_layer_of(design, args)?;
    let board = target_board(design, args)?;
    let (center, end) = measured_points(args, "center")?;
    let mut dimension = new_dimension(&board, project, layer, DimensionKind::Center, center);
    dimension.end = center + get_vector_snapped45(end - center, false);
    dimension.update();
    Ok(dimension)
}

fn add_radial(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let dimension = build_radial(commit.design(), commit.project(), args)?;
    add_dimension(commit, args, dimension)
}

fn build_radial(design: &Design, project: Option<&Project>, args: &Args) -> Result<Dimension, CommandError> {
    let layer = drawing_layer_of(design, args)?;
    let board = target_board(design, args)?;
    let (center, end) = measured_points(args, "center")?;
    let mut dimension = new_dimension(&board, project, layer, DimensionKind::Radial { leader_length: 0 }, center);
    dimension.end = end;
    let DimensionKind::Radial { leader_length } = dimension.kind else { unreachable!("a radial dimension") };
    let knee = end + (end - center).resize(leader_length);
    let offset = dimension.arrow_length * 10;
    dimension.text.base.pos = knee + V2::new(if end.x < center.x { -offset } else { offset }, 0);
    set_arrow_direction(&mut dimension, args);
    dimension.update();
    Ok(dimension)
}

fn add_leader(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let dimension = build_leader(commit.design(), commit.project(), args)?;
    add_dimension(commit, args, dimension)
}

fn build_leader(design: &Design, project: Option<&Project>, args: &Args) -> Result<Dimension, CommandError> {
    let layer = drawing_layer_of(design, args)?;
    let board = target_board(design, args)?;
    let (start, end) = measured_points(args, "start")?;
    let mut dimension = new_dimension(&board, project, layer, DimensionKind::Leader { text_border: 0 }, start);
    dimension.end = end;
    let offset = dimension.arrow_length * 10;
    dimension.text.base.pos = end + V2::new(if end.x < start.x { -offset } else { offset }, 0);
    dimension.override_text = Some(args.text("text").to_string());
    dimension.update();
    Ok(dimension)
}
