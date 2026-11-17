// Port of KiCad 10.0.8 pcbnew/tools/drawing_tool.cpp (PlaceText), pcbnew/dialogs/dialog_text_properties.cpp
// (TransferDataFromWindow for a new board text), pcbnew/board.cpp (ConvertCrossReferencesToKIIDs, IsBackLayer),
// pcbnew/board_design_settings.cpp (GetTextSize, GetTextThickness, GetTextItalic, GetTextUpright and their
// `defaults` parameters) and include/gr_text.h (InferBold).

use serde_json::Value;

use crate::font::strings::{EscapeContext, escape_string};
use crate::font::text::{clamp_text_pen_size, pen_size_for_bold, pen_size_for_normal};
use crate::geom::V2;
use crate::pcb::board::Board;
use crate::pcb::item::Drawing;
use crate::pcb::layer::{B_CRTYD, B_FAB, B_SILKS, EDGE_CUTS, F_CRTYD, F_FAB, F_SILKS, LayerType, PcbLayerId};
use crate::pcb::text::{HAlign, Text, VAlign};
use crate::pcb::footprint::Footprint;
use crate::pcb::text_polygons::footprint_resolve;
use crate::pcb::units::mm_to_iu;
use crate::project::Project;
use crate::settings::params::{ParamScaled, Spec};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_draw::{drawing_layer, point};
use super::pcb_item::BoardItem;
use super::CommandError;

pub(super) const ADD_TEXT: CommandDef = CommandDef {
    name: "board.add_text",
    title: "Place a text",
    description: "Places a board text as KiCad's Draw Text tool does after its dialog closes with OK: the text size, \
                  thickness, italic and keep-upright defaults of the layer's class in the board setup, bold when the \
                  thickness is nearer to a bold pen than to a normal one, mirrored on a back layer, aligned left and \
                  bottom, at angle 0. A cross-reference such as ${R1:VALUE} is stored with the footprint's id, as the \
                  dialog stores it. A text with no printable character is refused.",
    args: &[
        ArgDef::new("layer", ArgKind::Text, "The layer of the text: a layer name of the board, such as F.SilkS.").required(),
        ArgDef::new("at", ArgKind::Point, "The text position, [x, y] in nanometres.").required(),
        ArgDef::new("text", ArgKind::Text, "The text; a line break starts a new line.").required(),
    ],
    kicad_actions: &["pcbnew.InteractiveDrawing.text"],
    run: add_text,
};

/// The text defaults of one layer class: size, thickness, italic, keep upright.
struct TextDefaults {
    size: V2,
    thickness: i32,
    italic: bool,
    upright: bool,
}

/// The `defaults` text parameters of the layer's class (`GetLayerClass`), read as `PARAM_SCALED` and `PARAM<bool>`
/// read them. Edge and courtyard layers have no parameters and keep the values of the settings constructor.
fn text_defaults(project: Option<&Project>, layer: PcbLayerId) -> TextDefaults {
    let class = if layer == F_SILKS || layer == B_SILKS {
        Some(("silk", 1.0, 0.1))
    } else if layer.is_copper() {
        Some(("copper", 1.5, 0.3))
    } else if layer == EDGE_CUTS || layer == F_CRTYD || layer == B_CRTYD {
        None
    } else if layer == F_FAB || layer == B_FAB {
        Some(("fab", 1.0, 0.15))
    } else {
        Some(("other", 1.0, 0.15))
    };
    let Some((class, size_mm, thickness_mm)) = class else {
        let size = mm_to_iu(1.0);
        return TextDefaults { size: V2::new(size, size), thickness: mm_to_iu(0.15), italic: false, upright: false };
    };
    let settings = project.and_then(|project| project.file.get("board.design_settings"));
    let scaled = |key: &str, default_mm: f64, min: i32, max: i32| {
        let param = ParamScaled::new(format!("defaults.{class}_{key}"), mm_to_iu(default_mm), 1e-6).limits(min, max);
        let mut value = param.default_value();
        if let Some(settings) = settings {
            param.load(&mut value, settings, true);
        }
        value
    };
    let flag = |key: &str, default: bool| {
        let path = format!("defaults.{class}_{key}");
        settings.and_then(|settings| crate::project::json::at(settings, &path)).and_then(Value::as_bool).unwrap_or(default)
    };
    let (min_size, max_size) = (mm_to_iu(0.001), mm_to_iu(250.0));
    let max_stroke = mm_to_iu(100.0);
    TextDefaults {
        size: V2::new(scaled("text_size_h", size_mm, min_size, max_size), scaled("text_size_v", size_mm, min_size, max_size)),
        thickness: scaled("text_thickness", thickness_mm, 1, max_stroke),
        italic: flag("text_italic", false),
        upright: flag("text_upright", true),
    }
}

/// `BOARD::IsBackLayer`: a back layer by id, or an enabled user layer of type back.
fn is_back_layer(board: &Board, layer: PcbLayerId) -> bool {
    layer.is_back()
        || board.enabled_layers.contains(layer)
            && board.layers.get(layer.0 as usize).is_some_and(|descr| descr.layer_type == LayerType::Back)
}

/// `NoPrintableChars`.
fn no_printable_chars(text: &str) -> bool {
    text.trim_matches([' ', '\t', '\n', '\r', '\u{b}', '\u{c}']).is_empty()
}

/// Whether `FOOTPRINT::ResolveTextVar` resolves the token: a pad token names a pad of the footprint, or the
/// resolver of the text renderer resolves it.
fn footprint_resolves(board: &Board, footprint: &Footprint, token: &str) -> bool {
    if ["SHORT_NET_NAME(", "NET_NAME(", "NET_CLASS(", "PIN_NAME("].iter().any(|prefix| token.starts_with(prefix)) {
        let after = token.split_once('(').map_or("", |(_, rest)| rest);
        let number = after.rsplit_once(')').map_or("", |(number, _)| number);
        if footprint.pads.iter().any(|pad| pad.number == number) {
            return true;
        }
    }
    footprint_resolve(board, footprint, &mut token.to_string(), 0)
}

/// `BOARD::ConvertCrossReferencesToKIIDs`: `${REF:TOKEN}` becomes `${UUID:TOKEN}` when the footprint with that
/// reference resolves the token.
fn convert_cross_references_to_kiids(board: &Board, source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut newbuf = String::with_capacity(source.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '$' && i + 1 < chars.len() && chars[i + 1] == '{' {
            let mut token = String::new();
            let mut is_cross_ref = false;
            let mut nesting = 0;
            i += 2;
            while i < chars.len() {
                if chars[i] == '{' && matches!(chars[i - 1], '_' | '^' | '$') {
                    nesting += 1;
                }
                if chars[i] == '}' {
                    nesting -= 1;
                    if nesting < 0 {
                        break;
                    }
                }
                if chars[i] == ':' {
                    is_cross_ref = true;
                }
                token.push(chars[i]);
                i += 1;
            }
            if is_cross_ref {
                let (reference, remainder) = token.split_once(':').map_or((token.as_str(), ""), |(r, rest)| (r, rest));
                let found = board.footprints.iter().find(|footprint| footprint.reference().to_lowercase() == reference.to_lowercase());
                if let Some(footprint) = found
                    && footprint_resolves(board, footprint, remainder)
                {
                    token = format!("{}:{remainder}", footprint.uuid);
                }
            }
            newbuf.push_str("${");
            newbuf.push_str(&token);
            newbuf.push('}');
        } else {
            newbuf.push(chars[i]);
        }
        i += 1;
    }
    newbuf
}

/// `PlaceText`: a text with the attributes of the layer, then `DIALOG_TEXT_PROPERTIES::TransferDataFromWindow` on
/// the multi-line text of a board text (the Windows build drops carriage returns) with every other field unchanged.
fn add_text(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let layer = drawing_layer(commit, args)?;
    let at = point(args, "at")?;
    let input = args.text("text").replace('\r', "");
    if no_printable_chars(&input) {
        return Err(CommandError::argument("text", "a text with no printable character is not placed".to_string()));
    }
    let board = commit.design().pcb();
    let defaults = text_defaults(commit.project(), layer);
    let mut text = Text::new_on_board();
    text.layer = layer;
    let base = &mut text.base;
    base.size = defaults.size;
    base.stroke_width = defaults.thickness;
    let min_size = defaults.size.x.min(defaults.size.y);
    base.bold = (defaults.thickness - pen_size_for_bold(min_size)).abs() < (defaults.thickness - pen_size_for_normal(min_size)).abs();
    base.italic = defaults.italic;
    base.keep_upright = defaults.upright;
    base.mirrored = is_back_layer(board, layer);
    base.h_align = HAlign::Left;
    base.v_align = VAlign::Bottom;
    base.pos = at;
    base.text = escape_string(&convert_cross_references_to_kiids(board, &input), EscapeContext::QuotedStr);
    base.stroke_width = clamp_text_pen_size(base.stroke_width, base.size);
    commit.add(DocId::Board, Item::Board(BoardItem::Drawing(Drawing::Text(text))))
}
