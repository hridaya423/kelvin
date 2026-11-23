// Port of KiCad 10.0.8 pagelayout_editor, the scene of the drawing sheet editor: the engine's drawing sheet drawn on its page, and the selection's emphasis.

use kelvin_engine::drawing_sheet::{Clock, SheetContext, build_draw_items};
use kelvin_engine::geom::V2;
use kelvin_engine::settings::layer_ids::{LAYER_SCHEMATIC_BACKGROUND, LAYER_SCHEMATIC_DRAWINGSHEET, LAYER_SCHEMATIC_PAGE_LIMITS};
use kelvin_render::Emphasis;
use kelvin_render::sch::{DrawingSheetScene, DsLook, build_drawing_sheet_scene};
use kelvin_app::canvas;
use rune::{Cursor, Drag, El, Tx};

use crate::shell::{SHEET, State, canvases};
use crate::theme::schematic::{sheet_colors, to_color4d};
use crate::theme::LayerPalette;

const IU_PER_MM: f64 = 1e4;
const DEFAULT_PEN_WIDTH: i32 = 100_000;

pub fn build(s: &State) -> DrawingSheetScene {
    let state = &s.engine.as_ref().expect("the drawing sheet editor holds an engine").design().drawing_sheet_doc().state;
    let items = build_draw_items(&state.sheet, &state.page, &state.title_block, &context(s));
    let page = V2::new((state.page.width_mm() * IU_PER_MM).round() as i32, (state.page.height_mm() * IU_PER_MM).round() as i32);
    build_drawing_sheet_scene(&items, &state.sheet, &look(s), page)
}

pub fn context(s: &State) -> SheetContext {
    let mut context = SheetContext::new(IU_PER_MM);
    context.default_pen_width = DEFAULT_PEN_WIDTH;
    context.kicad_version = Some("10.0.8".to_string());
    context.clock = Clock::utc_now();
    context.edit_mode = s.ds.as_ref().is_some_and(|ed| ed.edit_mode);
    context
}

pub fn look(s: &State) -> DsLook {
    let colors = sheet_colors(s.ui.layer_colors, &s.theme.c, s.ui.user_theme.as_deref());
    let theme = s.board_theme();
    let color = |layer: i32| {
        theme.as_ref().and_then(|theme| theme.get(&layer).cloned()).or_else(|| colors.iter().find(|(l, _)| *l == layer).map(|(_, c)| c.clone())).expect("the theme colours every layer")
    };
    DsLook {
        background: color(LAYER_SCHEMATIC_BACKGROUND),
        line: if s.ui.layer_colors == LayerPalette::Kelvin { to_color4d(s.theme.c.ink) } else { color(LAYER_SCHEMATIC_DRAWINGSHEET) },
        page_limits: if s.ui.layer_colors == LayerPalette::Kelvin { to_color4d(s.theme.c.ink_muted.alpha(0.6)) } else { color(LAYER_SCHEMATIC_PAGE_LIMITS) },
        default_font: "KiCad Font".to_owned(),
    }
}

pub fn emphasize(s: &mut State) {
    let Some(ed) = s.ds.as_ref() else { return };
    let scene = &mut s.canvases[SHEET].scene;
    scene.dim_normal = !ed.selected.is_empty();
    for handle in &ed.handles {
        scene.set_emphasis(handle.handle, if ed.selected.contains(&handle.item) { Emphasis::Highlight } else { Emphasis::Normal });
    }
}

pub fn stage(primary: fn(&mut State, &Drag, &mut Tx), cursor: Cursor) -> El {
    canvas::slot(SHEET, canvases, primary).key("canvas1").cursor(cursor).on_pointer_move_local(|s: &mut State, e, tx: &mut Tx| {
        s.ui.pointer = Some([e.x, e.y]);
        if let Some(ed) = s.ds.as_mut() {
            ed.tools.free = tx.mods().ctrl;
        }
        tx.live_only();
    })
    .on_hover_change(|s: &mut State, inside, tx| {
        if !inside {
            s.ui.pointer = None;
        }
        tx.live_only();
    })
}
