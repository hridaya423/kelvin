use serde_json::{json, Value};

use crate::core::{Call, Engine};

fn board_engine() -> Engine {
    let dir = std::env::temp_dir().join(format!("kelvin-model3d-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("b.kicad_pcb");
    std::fs::write(&file, crate::pcb::write_board(&crate::pcb::board::Board::default())).unwrap();
    let mut engine = Engine::open(&file).unwrap();
    let outline = "(gr_rect (start 0 0) (end 20 10) (stroke (width 0.05) (type default)) (fill no) (layer \"Edge.Cuts\") \
                   (uuid \"cccccccc-0000-4000-8000-000000000001\"))";
    let footprint = "(footprint \"R\" (layer \"F.Cu\") (uuid \"cccccccc-0000-4000-8000-000000000002\") (at 10 5 90) \
                     (attr smd) \
                     (pad \"1\" smd rect (at 0 0 90) (size 1 1) (layers \"F.Cu\" \"F.Mask\" \"F.Paste\") \
                     (uuid \"cccccccc-0000-4000-8000-000000000003\")) \
                     (model \"r.wrl\" (offset (xyz 1 2 3)) (scale (xyz 1 1 1)) (rotate (xyz 0 0 0))))";
    let add = |text: &str| Call { command: "item.add".into(), args: json!({ "document": "b.kicad_pcb", "text": text }) };
    engine.apply_batch(&[add(outline), add(footprint)]).unwrap();
    engine
}

fn assert_extent(shape: &Value, axis: usize, expected: (f64, f64)) {
    let values: Vec<f64> = shape["coords"].as_array().unwrap().iter().map(|p| p[axis].as_f64().unwrap()).collect();
    let actual = (values.iter().copied().fold(f64::MAX, f64::min), values.iter().copied().fold(f64::MIN, f64::max));
    assert!((actual.0 - expected.0).abs() < 1e-9 && (actual.1 - expected.1).abs() < 1e-9, "axis {axis}: {actual:?}");
}

#[test]
fn the_board_scene_is_in_mm_centred_with_one_shape_set_per_layer() {
    let scene = board_engine().query("board.model3d", &json!({})).unwrap();
    assert_eq!(scene["units"], "mm");
    let layers: Vec<&str> = scene["layers"].as_array().unwrap().iter().map(|l| l["layer"].as_str().unwrap()).collect();
    assert_eq!(layers, ["Board", "TopCopper", "TopPaste", "TopSolderMask", "BottomSolderMask"]);
    let layer = |name: &str| scene["layers"].as_array().unwrap().iter().find(|l| l["layer"] == name).unwrap()["shapes"].clone();
    let body = &layer("Board")[0];
    assert_extent(body, 0, (-10.0, 10.0));
    assert_extent(body, 1, (-5.0, 5.0));
    let copper = &layer("TopCopper")[0];
    assert_extent(copper, 0, (-0.5, 0.5));
    assert_extent(copper, 1, (-0.5, 0.5));
    assert_extent(copper, 2, (0.8, 0.8));
    assert_eq!(copper["triangles"].as_array().unwrap().len(), 6);
    assert_eq!(copper["normals"][0], json!([0.0, 0.0, 1.0]));

    let model = &scene["models"][0];
    assert_eq!((model["filename"].as_str(), model["unspecified"].as_bool(), model["dnp"].as_bool()), (Some("r.wrl"), Some(false), Some(false)));
    let numbers = |value: &Value| -> Vec<f64> { value.as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect() };
    let near = |actual: &[f64], expected: &[f64]| actual.iter().zip(expected).all(|(a, e)| (a - e).abs() < 1e-6);
    assert!(near(&numbers(&model["translation"]), &[-2.0, 1.0, 3.8]), "{}", model["translation"]);
    assert!(near(&numbers(&model["rotation_axis"]), &[0.0, 0.0, 1.0]), "{}", model["rotation_axis"]);
    assert!((model["rotation_angle"].as_f64().unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
}

#[test]
fn get_model_keeps_the_used_vertices_in_first_use_order_and_appearances_after_the_default_material() {
    use super::sg::{Appearance, FaceSet, Link, Scene, Shape, Transform};
    let transform = Transform {
        rotation_angle: std::f64::consts::FRAC_PI_2,
        translation: [10.0, 0.0, 0.0],
        shapes: vec![Link::Child(0)],
        ..Transform::default()
    };
    let scene = Scene {
        transforms: vec![transform],
        shapes: vec![Shape { appearance: Some(Link::Child(0)), face_set: Some(Link::Child(0)) }],
        appearances: vec![Appearance { diffuse: [1.0, 0.5, 0.0], ambient: [0.5, 0.5, 0.5], ..Appearance::default() }],
        face_sets: vec![FaceSet { coords: Some(Link::Child(0)), coord_index: Some(0), normals: Some(Link::Child(0)), colors: None }],
        coords: vec![vec![[9.0, 9.0, 9.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]],
        coord_indices: vec![vec![2, 1, 3, 3, 1, 2]],
        normals: vec![vec![[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]],
        colors: Vec::new(),
    };
    let model = scene.get_model().unwrap();
    assert_eq!(model.materials.len(), 2);
    assert_eq!(model.materials[0].diffuse, [0.6; 3]);
    assert_eq!(model.materials[1].ambient, [0.5, 0.25, 0.0]);
    let mesh = &model.meshes[0];
    assert_eq!((mesh.material_idx, &mesh.face_idx), (1, &vec![0, 1, 2, 2, 1, 0]));
    let rounded = |v: &Vec<[f32; 3]>| v.iter().map(|p| p.map(|x| (x * 1e5).round() / 1e5)).collect::<Vec<_>>();
    assert_eq!(rounded(&mesh.positions), [[9.0, 0.0, 0.0], [10.0, 1.0, 0.0], [10.0, 0.0, 1.0]]);
    assert_eq!(rounded(&mesh.normals), [[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
}

#[test]
fn is_footprint_shown_hides_each_model_type_by_its_setting() {
    use std::sync::Arc;

    use crate::pcb::board::Board;
    use crate::pcb::connectivity::ConnectivityData;
    use crate::pcb::footprint::{Footprint, FP_DNP, FP_EXCLUDE_FROM_POS_FILES, FP_SMD, FP_THROUGH_HOLE};
    use crate::pcb::model3d::viewer::board_adapter::BoardAdapter;
    use crate::settings::eda_3d_viewer_settings::Eda3dViewerSettings;

    let kinds = [FP_THROUGH_HOLE, FP_SMD, 0, FP_SMD | FP_EXCLUDE_FROM_POS_FILES, FP_THROUGH_HOLE | FP_DNP];
    let footprints: Vec<Footprint> = kinds.iter().map(|&attributes| Footprint { attributes, ..Footprint::default() }).collect();
    let toggles: [(fn(&mut Eda3dViewerSettings), [bool; 5]); 6] = [
        (|_| {}, [true, true, true, true, false]),
        (|cfg| cfg.render_show_footprints_normal = false, [false, true, true, true, false]),
        (|cfg| cfg.render_show_footprints_insert = false, [true, false, true, false, false]),
        (|cfg| cfg.render_show_footprints_virtual = false, [true, true, false, true, false]),
        (|cfg| cfg.render_show_footprints_not_in_posfile = false, [true, true, true, false, false]),
        (|cfg| cfg.render_show_footprints_dnp = true, [true, true, true, true, true]),
    ];
    for (toggle, expected) in toggles {
        let mut cfg = Eda3dViewerSettings::default();
        toggle(&mut cfg);
        let adapter = BoardAdapter::new(Arc::new(Board::default()), Arc::new(ConnectivityData::default()), |_, _| Vec::new(), cfg);
        let shown: Vec<bool> = footprints.iter().map(|footprint| adapter.is_footprint_shown(footprint)).collect();
        assert_eq!(shown, expected);
    }
}

#[test]
fn idf_outlines_load_as_extrusions_with_the_palette_in_load_order() {
    use crate::pcb::model3d::PluginManager;

    let dir = std::env::temp_dir().join(format!("kelvin-idf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let rect = ".ELECTRICAL\ncc1210 pn-cc1210 THOU 67.0\n0 -40.0 56.0 0.0\n0 -40.0 -56.0 0.0\n0 182.0 -56.0 0.0\n0 182.0 56.0 0.0\n\
                0 -40.0 56.0 0.0\nPROP CAPACITANCE 0.1\n.END_ELECTRICAL\n";
    let circle = "# a comment line\n.MECHANICAL\n\"CYL\" \"\" MM -2.0\n0 0 0 0\n0 1.5 0 360\n.END_MECHANICAL\n";
    let library = ".HEADER\nLIBRARY_FILE 3.0 \"x\" 2014/02/01.15:09:15 1\n.END_HEADER\n";
    for (name, text) in [("rect.idf", rect), ("rect.Idf", rect), ("circle.IDF", circle), ("library.idf", library)] {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let range = |points: &[[f64; 3]], axis: usize| {
        let values = points.iter().map(|p| p[axis]);
        (values.clone().fold(f64::MAX, f64::min), values.fold(f64::MIN, f64::max))
    };
    let mut plugins = PluginManager::default();

    let rect = plugins.load_3d_model(&dir.join("rect.idf")).unwrap();
    assert_eq!(rect.appearances[0].diffuse, [0.6, 0.0, 0.6]);
    assert_eq!(rect.shapes[1].appearance, Some(crate::pcb::model3d::sg::Link::Ref(0)));
    let (x, z) = (range(&rect.coords[0], 0), range(&rect.coords[0], 2));
    assert!((x.0 + 1.016).abs() < 1e-9 && (x.1 - 4.6228).abs() < 1e-9, "{x:?}");
    assert!(z.0.abs() < 1e-9 && (z.1 - 1.7018).abs() < 1e-9, "{z:?}");
    assert_eq!(rect.coord_indices[0].len(), 12);
    assert_eq!(rect.coords[1].len(), 24);
    assert!(rect.normals[0][..rect.coords[0].len() / 2].iter().all(|n| *n == [0.0, 0.0, 1.0]));

    let circle = plugins.load_3d_model(&dir.join("circle.IDF")).unwrap();
    assert_eq!(circle.appearances[0].diffuse, [0.69, 0.14, 0.14]);
    let (x, z) = (range(&circle.coords[0], 0), range(&circle.coords[0], 2));
    assert!((x.0 + 1.5).abs() < 1e-9 && (x.1 - 1.5).abs() < 1e-9, "{x:?}");
    assert!((z.0 + 2.0).abs() < 1e-9 && z.1.abs() < 1e-9, "{z:?}");

    assert!(plugins.load_3d_model(&dir.join("rect.Idf")).is_none());
    assert!(plugins.load_3d_model(&dir.join("library.idf")).is_none());
}

#[test]
fn backdrilled_vias_give_polygons_cutouts_and_per_layer_holes_over_their_layer_range() {
    use std::sync::Arc;

    use crate::geom::box2::Box2I;
    use crate::pcb::connectivity::ConnectivityData;
    use crate::pcb::export::Reporter;
    use crate::pcb::model3d::viewer::board_adapter::BoardAdapter;
    use crate::settings::eda_3d_viewer_settings::Eda3dViewerSettings;

    let text = include_str!("../../../../../xtask/fixtures/render3d/backdrill/backdrill.kicad_pcb");
    let board = crate::pcb::parse_board(text).unwrap();
    let mut adapter = BoardAdapter::new(Arc::new(board), Arc::new(ConnectivityData::default()), |_, _| Vec::new(), Eda3dViewerSettings::default());
    adapter.init_settings(&|_| Box2I::default(), &mut Reporter::default()).unwrap();
    let layers = &adapter.layers;
    assert_eq!(adapter.copper_layers_count, 10);
    assert_eq!(layers.backdrill_polys.outline_count(), 8);
    assert_eq!(layers.tertiary_drill_polys.outline_count(), 11);
    assert_eq!(layers.backdrill_cutouts.len(), 2);
    assert_eq!(layers.tertiary_drill_cutouts.len(), 2);
    let per_layer: Vec<(i32, i32)> = layers.layer_hole_od_polys.iter().map(|(layer, polys)| (layer.0, polys.outline_count())).collect();
    assert_eq!(per_layer, [(0, 2), (2, 2), (4, 2), (6, 2), (8, 3), (10, 1), (12, 1), (14, 2), (16, 2), (18, 2)]);
}

#[test]
fn the_hidden_mask_and_silk_layers_build_alone_as_a_full_adapter_builds_them() {
    use std::sync::Arc;

    use crate::geom::box2::Box2I;
    use crate::pcb::connectivity::ConnectivityData;
    use crate::pcb::export::Reporter;
    use crate::pcb::layer::{F_MASK, F_SILKS};
    use crate::pcb::model3d::viewer::board_adapter::{BoardAdapter, LayerFlags};
    use crate::settings::eda_3d_viewer_settings::Eda3dViewerSettings;
    use crate::settings::layer_ids::{LAYER_3D_SILKSCREEN_TOP, LAYER_3D_SOLDERMASK_TOP};

    let text = "(kicad_pcb (version 20241229) (generator \"pcbnew\") (generator_version \"9.0\") (general (thickness 1.6)) \
                (layers (0 \"F.Cu\" signal) (2 \"B.Cu\" signal) (5 \"F.SilkS\" user) (1 \"F.Mask\" user) (25 \"Edge.Cuts\" user)) \
                (gr_rect (start 0 0) (end 20 10) (stroke (width 0.05) (type default)) (fill no) (layer \"Edge.Cuts\")) \
                (footprint \"R\" (layer \"F.Cu\") (at 10 5) (attr smd) \
                (fp_line (start -2 -1) (end 2 -1) (stroke (width 0.15) (type solid)) (layer \"F.SilkS\")) \
                (pad \"1\" smd rect (at 0 0) (size 1 1) (layers \"F.Cu\" \"F.Mask\"))))";
    let board = Arc::new(crate::pcb::parse_board(text).unwrap());
    let built = |flags: &LayerFlags| {
        let mut adapter = BoardAdapter::new(board.clone(), Arc::new(ConnectivityData::default()), |_, _| Vec::new(), Eda3dViewerSettings::default());
        adapter.cfg.current_layer_preset = String::new();
        adapter.set_visible_layers(flags);
        adapter.init_settings(&|_| Box2I::default(), &mut Reporter::default()).unwrap();
        adapter
    };
    let shown = BoardAdapter::default_visible_layers();
    let mut hidden = shown.clone();
    hidden.set(LAYER_3D_SOLDERMASK_TOP, false);
    hidden.set(LAYER_3D_SILKSCREEN_TOP, false);
    let (full, partial) = (built(&shown), built(&hidden));
    let alone = partial.tech_layer_objects(&[F_MASK, F_SILKS], &shown).unwrap();
    for layer in [F_MASK, F_SILKS] {
        let want = &full.layers.layer_map[&layer];
        assert!(!want.is_empty());
        assert_ne!(partial.layers.layer_map.get(&layer).map_or(0, Vec::len), want.len());
        assert_eq!(format!("{:?}", alone[&layer]), format!("{want:?}"));
    }
}
