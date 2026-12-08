use std::sync::Arc;

use kelvin_engine::pcb::export::Reporter;
use kelvin_engine::pcb::model3d::viewer::board_adapter::RANGE_SCALE_3D;

use crate::model3d::camera::{ProjectionType, TrackBall, View3dType};
use crate::model3d::pbr::scene::model_arrays;
use crate::model3d::pbr::{instances, place_key, Backdrop, ModelArrays, Preset, StudioHeadless, StudioScene, View};
use crate::model3d::{create_scene, synth};

use super::{board3d, model_cache, sanitize, ExportError, Input};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub size: (u32, u32),
    pub tilt_degrees: f32,
    pub turn_degrees: f32,
    pub zoom: f32,
    pub bottom: bool,
}

impl Default for Shot {
    fn default() -> Shot {
        Shot { size: (1200, 800), tilt_degrees: -42.0, turn_degrees: -24.0, zoom: 0.95, bottom: false }
    }
}

pub fn studio_picture(input: &Input, shot: Shot, reporter: &mut Reporter) -> Result<Vec<u8>, ExportError> {
    let mut adapter = board3d::adapter(&sanitize::without_placeholder_drills(input.board), input.project, false, reporter)?;
    let mut cache = model_cache(input);
    if let Ok((display, _)) = synth::with_stand_ins(&adapter.board, &mut cache) {
        adapter.board = Arc::new(display);
    }
    let mut camera = TrackBall::new(2.0 * RANGE_SCALE_3D);
    camera.set_projection(ProjectionType::Perspective);
    camera.set_cur_window_size([shot.size.0 as i32, shot.size.1 as i32]);
    let mut scene = create_scene::reload(&adapter, &mut camera);
    scene.models = create_scene::load_3d_models(&adapter, &mut cache);
    camera.view_command_t1(if shot.bottom { View3dType::Bottom } else { View3dType::Top });
    camera.zoom_t1(shot.zoom);
    camera.rotate_x_t1(shot.tilt_degrees.to_radians());
    camera.rotate_z_t1(shot.turn_degrees.to_radians());
    camera.interpolate(1.0);
    camera.set_t0_and_t1_current_t();
    camera.parameters_changed();
    let studio = StudioScene::new(&adapter, &scene, None);
    let (vertices, indices) = model_arrays(&scene);
    let mut headless = StudioHeadless::new(&studio, ModelArrays { vertices: &vertices, indices: &indices }, shot.size);
    let view = View { camera: &camera, preset: Preset::default(), key: place_key(&adapter, &studio, &[]), backdrop: Backdrop::Studio, selection: [0.0; 3] };
    headless.draw(&studio, &view, &|| instances(&adapter, &studio, &[]));
    Ok(headless.rgba())
}
