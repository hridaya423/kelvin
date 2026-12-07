use std::collections::HashSet;
use std::path::Path;
use std::time::Instant;

use kelvin_engine::kiid::Kiid;

use super::super::super::{SHEET, State, View, layout_tests, open};

type Drawn = (Vec<u64>, Vec<(Kiid, Vec<kelvin_render::Handle>)>, Vec<(Kiid, String)>, kelvin_engine::geom::V2, f64);

fn drawn(s: &State) -> Drawn {
    let sheets = s.sheets.as_ref().unwrap();
    let scene = &s.canvases[SHEET].scene;
    assert!(sheets.owns(scene), "the layers of the sheet belong to the shown scene");
    (
        scene.digest_drawn(),
        sheets.items.iter().map(|item| (item.uuid, item.handles.clone())).collect(),
        sheets.subs.iter().map(|sub| (sub.id, sub.label.clone())).collect(),
        sheets.page_size,
        sheets.zoom,
    )
}

fn projects() -> [&'static str; 4] {
    [
        crate::test_ref::demo("jetson-agx-thor-baseboard/jetson-agx-thor-baseboard.kicad_pro"),
        crate::test_ref::demo("vme-wren/vme-wren.kicad_pro"),
        crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"),
        crate::test_ref::demo("complex_hierarchy/complex_hierarchy.kicad_pro"),
    ]
}

#[test]
fn a_revisited_sheet_is_the_sheet_that_a_build_gives_and_an_edit_or_a_rebuild_forgets_it() {
    for project in projects() {
        if !Path::new(project).is_file() {
            continue;
        }
        let mut rt = layout_tests::runtime(1440.0, 900.0);
        rt.update(|s: &mut State, _| {
            s.install(open::open(Path::new(project), s.look(), None).unwrap());
            s.manager.shown = false;
            s.set_view(View::Schematic);
        });
        for _ in 0..60 {
            rt.frame(1.0 / 60.0);
        }
        let count = rt.state.sheets.as_ref().unwrap().entries.len();
        let order: Vec<usize> = (1..count).chain([0]).collect();
        let pass = |rt: &mut rune::Runtime<State>, forget: bool| -> (Vec<Drawn>, Vec<f64>) {
            order
                .iter()
                .map(|&index| {
                    if forget {
                        rt.state.sheets.as_mut().unwrap().forget_visits();
                    }
                    let started = Instant::now();
                    rt.state.go_to_sheet(index);
                    let ms = started.elapsed().as_secs_f64() * 1000.0;
                    rt.frame(1.0 / 60.0);
                    (drawn(&rt.state), ms)
                })
                .unzip()
        };
        pass(&mut rt, true);
        let (built, build_ms) = pass(&mut rt, true);
        for pair in order.windows(2) {
            for index in [pair[0], pair[1], pair[0], pair[1]] {
                rt.state.go_to_sheet(index);
            }
            rt.frame(1.0 / 60.0);
        }
        let hits_before = rt.state.sheets.as_ref().unwrap().revisits();
        let mut revisit_ms = Vec::new();
        for (at, pair) in order.windows(2).enumerate() {
            rt.state.go_to_sheet(pair[0]);
            rt.state.go_to_sheet(pair[1]);
            rt.frame(1.0 / 60.0);
            let started = Instant::now();
            rt.state.go_to_sheet(pair[0]);
            revisit_ms.push(started.elapsed().as_secs_f64() * 1000.0);
            rt.frame(1.0 / 60.0);
            assert_eq!(drawn(&rt.state), built[at], "{project} sheet {}", pair[0]);
        }
        let hits = rt.state.sheets.as_ref().unwrap().revisits() - hits_before;
        let median = |mut values: Vec<f64>| {
            values.sort_by(f64::total_cmp);
            (values.get(values.len() / 2).copied().unwrap_or(0.0), values.last().copied().unwrap_or(0.0))
        };
        let (b, r) = (median(build_ms), median(revisit_ms));
        eprintln!("sheet switch {project}: {count} sheets, build median {:.2} max {:.2} ms, revisit median {:.3} max {:.3} ms, {hits} hits", b.0, b.1, r.0, r.1);
        if count < 2 {
            continue;
        }
        assert!(hits >= count - 1, "{project}: {hits} hits of {count} sheets");

        let shown = rt.state.sheets.as_ref().unwrap().current;
        let other = (shown + 1) % count;
        rt.state.go_to_sheet(other);
        let first = rt.state.sheets.as_ref().unwrap().items.first().map(|item| item.uuid);
        let Some(first) = first else { continue };
        rt.state.go_to_sheet(shown);
        rt.state.go_to_sheet(other);
        let before = drawn(&rt.state);
        rt.state.set_selection(HashSet::from([first]));
        rt.state.run(super::super::super::keymap::Action::Delete);
        for _ in 0..120 {
            rt.frame(1.0 / 60.0);
        }
        rt.state.go_to_sheet(shown);
        rt.state.go_to_sheet(other);
        rt.frame(1.0 / 60.0);
        let after = drawn(&rt.state);
        rt.state.sheets.as_mut().unwrap().forget_visits();
        rt.state.go_to_sheet(shown);
        rt.state.go_to_sheet(other);
        rt.frame(1.0 / 60.0);
        assert_eq!(after, drawn(&rt.state), "{project}: the sheet after an edit is the built one");
        assert_ne!(before.1, after.1, "{project}: the delete changed the sheet");
    }
}

#[test]
fn a_sheet_comes_back_at_the_view_it_was_left_with_and_a_new_one_is_fitted() {
    let mut rt = layout_tests::runtime(1440.0, 900.0);
    rt.update(|s: &mut State, _| {
        s.install(open::open(Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")), s.look(), None).unwrap());
        s.manager.shown = false;
        s.set_view(View::Schematic);
        s.canvases[SHEET].set_viewport([1000.0, 700.0]);
        s.fit(View::Schematic, false);
    });
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    let view = |s: &State| (s.canvases[SHEET].center, s.canvases[SHEET].points_per_nm);
    let root = view(&rt.state);
    let moved_root = ([root.0[0] + 1000.0, root.0[1] - 500.0], root.1 * 3.0);
    rt.state.canvases[SHEET].jump_to(moved_root);
    rt.state.go_to_sheet(1);
    let child = view(&rt.state);
    rt.state.fit(View::Schematic, false);
    assert_eq!(view(&rt.state), child, "the first visit of a sheet fits its page");
    let moved_child = ([child.0[0] - 2000.0, child.0[1]], child.1 * 0.5);
    rt.state.canvases[SHEET].jump_to(moved_child);
    rt.state.go_to_sheet(0);
    assert_eq!(view(&rt.state), moved_root);
    rt.state.go_to_sheet(1);
    assert_eq!(view(&rt.state), moved_child);
}

#[test]
fn the_painter_gets_the_schematic_units_of_one_device_pixel() {
    let mut s = State::blank();
    s.install(open::open(Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")), s.look(), None).unwrap());
    let colors = s.look().sheet_colors;
    let sheets = s.sheets.as_mut().unwrap();
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    sheets.zoom = 0.25;
    sheets.pixels_per_point = 2.0;
    let context = kelvin_render::sch::SheetContext::new(schematic, 0, &sheets.settings.text_vars);
    assert_eq!(sheets.colored_settings(&context, colors, &s.ui.eeschema).world_per_pixel, 2.0);
    assert!(!sheets.zoom_dependent(schematic));
    sheets.highlight(schematic, "GND".to_owned());
    assert!(sheets.zoom_dependent(schematic), "the shadows of a highlighted net follow the zoom");
}
