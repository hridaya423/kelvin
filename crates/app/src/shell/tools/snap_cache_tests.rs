use kelvin_engine::core::Call;
use kelvin_render::LayerStyle;
use serde_json::json;

use super::*;
use crate::shell::BOARD;
use crate::shell::tools::screen;
use crate::shell::tools::smart_guides::tests::pic;

fn asked(s: &State) -> (u32, V2) {
    let snapped = s.tools.snapped.pointer(s).expect("the pointer is over the board");
    assert_eq!(snapped, pointer_snapped(s).unwrap(), "the kept point is the point of a fresh snap");
    (s.tools.snapped.computed.get(), snapped)
}

#[test]
fn the_idle_crosshair_snaps_once_until_something_it_reads_changes() {
    let mut s = pic("snap-cache");
    let at = s.engine.as_ref().unwrap().design().pcb().footprints[0].pos;
    s.ui.pointer = Some(screen(&s, at));
    let (first, held) = asked(&s);
    assert_eq!((first, asked(&s), asked(&s)), (1, (1, held), (1, held)));
    let mut computed = 1;
    let mut changed = |s: &mut State, what: &str, change: &dyn Fn(&mut State)| {
        change(s);
        computed += 1;
        assert_eq!(asked(s).0, computed, "{what}");
        assert_eq!(asked(s).0, computed, "{what}, asked again");
    };
    changed(&mut s, "pointer", &|s| s.ui.pointer = s.ui.pointer.map(|[x, y]| [x + 3.0, y]));
    changed(&mut s, "zoom", &|s| s.canvases[BOARD].points_per_nm *= 1.5);
    changed(&mut s, "pan", &|s| s.canvases[BOARD].center[0] += 1_000_000.0);
    changed(&mut s, "magnetic pads", &|s| s.ui.pcbnew.editing_magnetic_pads = 0);
    changed(&mut s, "all layers", &|s| s.ui.pcbnew.editing_magnetic_all_layers ^= true);
    changed(&mut s, "extension snaps", &|s| s.ui.advanced.enable_extension_snaps ^= true);
    changed(&mut s, "a hidden layer", &|s| {
        let scene = &mut s.canvases[BOARD].scene;
        let shown = (0..scene.layer_count() as u32).map(LayerId).find(|&layer| scene.layer_style(layer).visible).unwrap();
        let style = LayerStyle { visible: false, ..scene.layer_style(shown) };
        scene.set_layer_style(shown, style);
    });
    changed(&mut s, "the design", &|s| {
        let id = s.engine.as_ref().unwrap().design().pcb().footprints[1].uuid.to_string();
        s.engine_call(Call { command: "item.move".into(), args: json!({ "ids": [id], "dx": 1_000_000 }) });
    });
}
