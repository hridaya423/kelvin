// Port of KiCad 10.0.8 3d-viewer/3d_navlib/nl_3d_viewer_plugin_impl.cpp (the properties that the 3Dconnexion library reads and writes: camera matrix, view extents, pivot, hit test, fixed matrices, and SetActiveCommand).

use kelvin_render::model3d::camera::{ProjectionType, TrackBall};
use kelvin_render::model3d::glm::{self, Mat4, Vec3};

pub type Matrix = [f64; 16];
pub type Point = [f64; 3];
pub type Box3 = [f64; 6];
pub type Frustum = [f64; 6];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavError {
    InvalidOperation,
    NoDataAvailable,
    Error,
}

const EPSILON: f32 = f32::EPSILON * 10.0;

pub const FRONT_VIEW: Matrix = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
pub const COORDINATE_SYSTEM: Matrix = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];

#[derive(Debug, Clone, PartialEq)]
pub struct NavlibPlugin {
    camera_matrix: Mat4,
    ray_origin: Vec3,
    ray_direction: Vec3,
    pub pivot_position: Vec3,
    pub pivot_visible: bool,
    pub moving: bool,
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= EPSILON
}

fn matrices_close(a: &Mat4, b: &Mat4) -> bool {
    a.iter().flatten().zip(b.iter().flatten()).all(|(x, y)| close(*x, *y))
}

fn to_matrix(m: &Mat4) -> Matrix {
    let mut out = [0.0; 16];
    for (i, value) in m.iter().flatten().enumerate() {
        out[i] = f64::from(*value);
    }
    out
}

fn from_matrix(m: &Matrix) -> Mat4 {
    let mut out = glm::IDENTITY;
    for (i, value) in m.iter().enumerate() {
        out[i / 4][i % 4] = *value as f32;
    }
    out
}

fn point(v: Vec3) -> Point {
    v.map(f64::from)
}

impl NavlibPlugin {
    pub fn new(camera: &TrackBall) -> NavlibPlugin {
        NavlibPlugin { camera_matrix: camera.view_matrix, ray_origin: [0.0; 3], ray_direction: [0.0; 3], pivot_position: [0.0; 3], pivot_visible: false, moving: false }
    }

    pub fn get_camera_matrix(&mut self, camera: &TrackBall) -> Matrix {
        self.camera_matrix = camera.view_matrix;
        to_matrix(&glm::inverse(&self.camera_matrix))
    }

    pub fn get_pointer_position(&self, camera: &TrackBall) -> Option<Point> {
        camera.make_ray_at_current_mouse_position().map(|(origin, _)| point(origin))
    }

    pub fn get_view_extents(&self, camera: &TrackBall) -> Result<Box3, NavError> {
        if camera.projection_type == ProjectionType::Perspective {
            return Err(NavError::InvalidOperation);
        }
        let f = &camera.frustum;
        let (half_width, half_height) = (f64::from(f.fw) / 2.0, f64::from(f.fh) / 2.0);
        Ok([-half_width, -half_height, f64::from(f.near_d), half_width, half_height, f64::from(f.far_d)])
    }

    pub fn get_view_fov(&self, camera: &TrackBall) -> f64 {
        f64::from(camera.frustum.angle).to_radians()
    }

    pub fn get_view_frustum(&self, camera: &TrackBall) -> Result<Frustum, NavError> {
        if camera.projection_type != ProjectionType::Perspective {
            return Err(NavError::InvalidOperation);
        }
        let f = &camera.frustum;
        let (half_width, half_height) = (f64::from(f.nw) / 2.0, f64::from(f.nh) / 2.0);
        Ok([-half_width, half_width, -half_height, half_height, f64::from(f.near_d), f64::from(f.far_d)])
    }

    pub fn is_view_perspective(&self, camera: &TrackBall) -> bool {
        camera.projection_type == ProjectionType::Perspective
    }

    pub fn set_camera_matrix(&mut self, camera: &mut TrackBall, camera_matrix: &Matrix) -> Result<(), NavError> {
        let mut view_matrix = glm::inverse(&from_matrix(camera_matrix));
        let current = camera.view_matrix;
        if camera.projection_type == ProjectionType::Ortho {
            let lookat = [camera.lookat_pos[0], camera.lookat_pos[1], camera.lookat_pos[2], 1.0];
            let lookat_new = glm::mul_vec4(&view_matrix, lookat);
            let lookat_old = glm::mul_vec4(&current, lookat);
            view_matrix[3][2] += lookat_old[2] - lookat_new[2];
        }
        if !matrices_close(&current, &self.camera_matrix) {
            camera.set_view_matrix(glm::mul(&glm::mul(&view_matrix, &glm::inverse(&self.camera_matrix)), &current));
            self.camera_matrix = view_matrix;
            return Err(NavError::Error);
        }
        camera.set_view_matrix(view_matrix);
        self.camera_matrix = camera.view_matrix;
        if !close(self.camera_matrix[3][2], view_matrix[3][2]) {
            return Err(NavError::Error);
        }
        Ok(())
    }

    pub fn set_view_extents(&mut self, camera: &mut TrackBall, extents: &Box3) -> Result<(), NavError> {
        let factor = camera.frustum.nw / (extents[3] - extents[0]) as f32;
        let zoom = camera.zoom / factor;
        camera.zoom(factor);
        self.camera_matrix[3][2] = camera.view_matrix[3][2];
        if zoom != camera.zoom {
            return Err(NavError::Error);
        }
        Ok(())
    }

    pub fn get_model_extents(&self, bounding_box: (Vec3, Vec3)) -> Box3 {
        let (min, max) = bounding_box;
        [min[0], min[1], min[2], max[0], max[1], max[2]].map(f64::from)
    }

    pub fn get_pivot_position(&self, camera: &TrackBall) -> Point {
        point(camera.lookat_pos)
    }

    pub fn set_pivot_position(&mut self, camera: &mut TrackBall, position: &Point) {
        let pivot = position.map(|v| v as f32);
        self.pivot_position = pivot;
        camera.set_look_at_pos_t1(pivot);
    }

    pub fn set_hit_direction(&mut self, direction: &Point) {
        self.ray_direction = direction.map(|v| v as f32);
    }

    pub fn set_hit_look_from(&mut self, eye: &Point) {
        self.ray_origin = eye.map(|v| v as f32);
    }

    pub fn get_hit_look_at(&self, bounding_box: (Vec3, Vec3)) -> Result<Point, NavError> {
        let (min, max) = bounding_box;
        let hit = super::intersect(min, max, self.ray_origin, self.ray_direction).ok_or(NavError::NoDataAvailable)?;
        Ok(point(glm::add(self.ray_origin, glm::scale(self.ray_direction, hit))))
    }
}

pub fn set_active_command(state: &mut crate::shell::State, command_id: &str) -> Result<(), NavError> {
    state.run_named_action(command_id).map_err(|()| NavError::InvalidOperation)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera(projection: ProjectionType) -> TrackBall {
        let mut camera = TrackBall::new(16.0);
        camera.set_projection(projection);
        camera.set_cur_window_size([800, 600]);
        camera
    }

    fn drive(matrix: &Matrix, dx: f64, dy: f64, dz: f64) -> Matrix {
        let mut moved = *matrix;
        moved[12] += dx;
        moved[13] += dy;
        moved[14] += dz;
        moved
    }

    #[test]
    fn the_camera_matrix_is_the_inverse_of_the_view_matrix_and_a_pan_of_the_cap_moves_the_view_by_the_same_delta() {
        let mut camera = camera(ProjectionType::Perspective);
        let mut plugin = NavlibPlugin::new(&camera);
        let before = camera.view_matrix;
        let matrix = plugin.get_camera_matrix(&camera);
        let inverse = glm::inverse(&before);
        assert!((0..16).all(|i| (matrix[i] as f32 - inverse[i / 4][i % 4]).abs() < 1e-4));
        assert_eq!(plugin.set_camera_matrix(&mut camera, &matrix), Ok(()));
        assert!((0..16).all(|i| (camera.view_matrix[i / 4][i % 4] - before[i / 4][i % 4]).abs() < 1e-3), "writing the matrix that was read leaves the view as it was");
        let moved = drive(&matrix, 1.5, 0.0, 0.0);
        assert!(plugin.set_camera_matrix(&mut camera, &moved).is_ok());
        let again = plugin.get_camera_matrix(&camera);
        assert!((again[12] - matrix[12] - 1.5).abs() < 1e-3, "the camera moved by the commanded x delta: {} to {}", matrix[12], again[12]);
    }

    #[test]
    fn another_device_that_moved_the_camera_makes_the_plugin_apply_only_the_delta_and_report_the_conflict() {
        let mut camera = camera(ProjectionType::Perspective);
        let mut plugin = NavlibPlugin::new(&camera);
        let matrix = plugin.get_camera_matrix(&camera);
        camera.pan_t1([2.0, 0.0, 0.0]);
        camera.interpolate(1.0);
        let by_mouse = camera.view_matrix;
        let moved = drive(&matrix, 0.0, 1.0, 0.0);
        assert_eq!(plugin.set_camera_matrix(&mut camera, &moved), Err(NavError::Error));
        assert!(!matrices_close(&camera.view_matrix, &by_mouse), "the delta of the cap applies on top of the move of the mouse");
    }

    #[test]
    fn view_extents_exist_only_in_the_orthographic_projection_and_the_frustum_only_in_the_perspective_one() {
        let mut camera = camera(ProjectionType::Ortho);
        let plugin = NavlibPlugin::new(&camera);
        let extents = plugin.get_view_extents(&camera).unwrap();
        assert_eq!(extents[0], -extents[3]);
        assert_eq!(extents[1], -extents[4]);
        assert_eq!(plugin.get_view_frustum(&camera), Err(NavError::InvalidOperation));
        assert!(!plugin.is_view_perspective(&camera));
        camera.set_projection(ProjectionType::Perspective);
        camera.set_cur_window_size([801, 600]);
        assert_eq!(plugin.get_view_extents(&camera), Err(NavError::InvalidOperation));
        let frustum = plugin.get_view_frustum(&camera).unwrap();
        assert_eq!(frustum[0], -frustum[1]);
        assert!(plugin.is_view_perspective(&camera));
        assert!((plugin.get_view_fov(&camera) - 45.0_f64.to_radians()).abs() < 1e-6);
    }

    #[test]
    fn setting_the_view_extents_zooms_the_camera_by_the_ratio_of_the_widths_and_clamps_at_the_zoom_limits() {
        let mut camera = camera(ProjectionType::Ortho);
        let mut plugin = NavlibPlugin::new(&camera);
        let extents = plugin.get_view_extents(&camera).unwrap();
        let before = camera.zoom;
        let narrower = [extents[0] / 2.0, extents[1] / 2.0, extents[2], extents[3] / 2.0, extents[4] / 2.0, extents[5]];
        assert_eq!(plugin.set_view_extents(&mut camera, &narrower), Ok(()));
        assert!((camera.zoom - before / 2.0).abs() < 1e-5, "half the width, twice the zoom in: {} to {}", before, camera.zoom);
        let tiny = [-1.0e-6, -1.0e-6, extents[2], 1.0e-6, 1.0e-6, extents[5]];
        assert_eq!(plugin.set_view_extents(&mut camera, &tiny), Err(NavError::Error), "the zoom limit refuses and the plugin says so");
    }

    #[test]
    fn the_pivot_goes_to_the_look_at_target_and_the_hit_test_uses_the_board_box() {
        let mut camera = camera(ProjectionType::Perspective);
        let mut plugin = NavlibPlugin::new(&camera);
        let board = ([-10.0, -10.0, 0.0], [10.0, 10.0, 1.6]);
        plugin.set_hit_look_from(&[0.0, 0.0, 20.0]);
        plugin.set_hit_direction(&[0.0, 0.0, -1.0]);
        let hit = plugin.get_hit_look_at(board).unwrap();
        assert!(hit[0] == 0.0 && hit[1] == 0.0 && (hit[2] - 1.6).abs() < 1e-5, "{hit:?}");
        plugin.set_hit_direction(&[0.0, 0.0, 1.0]);
        assert_eq!(plugin.get_hit_look_at(board), Err(NavError::NoDataAvailable));
        plugin.set_pivot_position(&mut camera, &[3.0, 4.0, 0.5]);
        assert_eq!(camera.lookat_pos_t1, [3.0, 4.0, 0.5]);
        assert_eq!(plugin.get_pivot_position(&camera), point(camera.lookat_pos));
        assert_eq!(plugin.get_model_extents(board), [-10.0, -10.0, 0.0, 10.0, 10.0, 1.6f32 as f64]);
    }

    #[test]
    fn the_pointer_position_is_the_origin_of_the_ray_at_the_mouse() {
        let mut camera = camera(ProjectionType::Perspective);
        let plugin = NavlibPlugin::new(&camera);
        assert_eq!(plugin.get_pointer_position(&camera), camera.make_ray_at_current_mouse_position().map(|(origin, _)| point(origin)));
        camera.set_cur_mouse_position([400, 300]);
        let at = plugin.get_pointer_position(&camera).expect("a ray exists once the mouse has a position");
        assert!(at.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn the_fixed_matrices_are_those_of_kicad() {
        assert_eq!(FRONT_VIEW[9], -1.0);
        assert_eq!(COORDINATE_SYSTEM[6], -1.0);
        assert_eq!(COORDINATE_SYSTEM[9], 1.0);
    }
}
