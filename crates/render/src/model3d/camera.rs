// Port of KiCad 10.0.8 common/gal/3d/camera.cpp, 3d-viewer/3d_rendering/track_ball.cpp and
// 3d-viewer/3d_rendering/trackball.cpp: the camera of the 3D viewer.

use std::f32::consts::PI;

use super::glm::{self, Mat4, Quat, Vec3, IDENTITY};

const DEFAULT_MIN_ZOOM: f32 = 0.020;
const DEFAULT_MAX_ZOOM: f32 = 2.0;
const TRACKBALLSIZE: f64 = 0.8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectionType {
    Ortho,
    Perspective,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraInterpolation {
    Linear,
    EasingInOut,
    Bezier,
}

/// `VIEW3D_TYPE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View3dType {
    Top,
    Bottom,
    Left,
    Right,
    Front,
    Back,
    Flip,
}

/// `CAMERA_FRUSTUM` without the corner points.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CameraFrustum {
    pub near_d: f32,
    pub far_d: f32,
    pub angle: f32,
    pub ratio: f32,
    pub tang: f32,
    pub nw: f32,
    pub nh: f32,
    pub fw: f32,
    pub fh: f32,
}

/// `TRACK_BALL`, with the state of its `CAMERA`.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackBall {
    pub projection_type: ProjectionType,
    pub interpolation_mode: CameraInterpolation,
    pub window_size: [i32; 2],
    pub last_position: [i32; 2],
    pub frustum: CameraFrustum,
    pub focal_len: [f32; 2],
    pub min_zoom: f32,
    pub max_zoom: f32,
    pub zoom: f32,
    pub zoom_t0: f32,
    pub zoom_t1: f32,
    pub camera_pos_init: Vec3,
    pub camera_pos: Vec3,
    pub camera_pos_t0: Vec3,
    pub camera_pos_t1: Vec3,
    pub board_lookat_pos_init: Vec3,
    pub lookat_pos: Vec3,
    pub lookat_pos_t0: Vec3,
    pub lookat_pos_t1: Vec3,
    pub rotate_aux: Vec3,
    pub rotate_aux_t0: Vec3,
    pub rotate_aux_t1: Vec3,
    pub rotation_matrix: Mat4,
    pub rotation_matrix_aux: Mat4,
    pub view_matrix: Mat4,
    pub view_matrix_inverse: Mat4,
    pub projection_matrix: Mat4,
    pub right: Vec3,
    pub up: Vec3,
    pub dir: Vec3,
    pub pos: Vec3,
    pub parameters_changed: bool,
    quat_t0: [f64; 4],
    quat_t1: [f64; 4],
}

fn normalise_2pi(angle: &mut f32) {
    while *angle > 0.0 {
        *angle -= PI * 2.0;
    }
    while *angle < 0.0 {
        *angle += PI * 2.0;
    }
}

/// `BezierBlend`.
fn bezier_blend(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// `QuadricEasingInOut`.
fn quadric_easing_in_out(t: f32) -> f32 {
    if t <= 0.5 {
        t * t * 2.0
    } else {
        let t = t - 1.0;
        -2.0 * (t * t) + 1.0
    }
}

/// `tb_project_to_sphere`.
fn tb_project_to_sphere(r: f64, x: f64, y: f64) -> f64 {
    let d = (x * x + y * y).sqrt();
    if d < r * std::f64::consts::FRAC_1_SQRT_2 {
        (r * r - d * d).sqrt()
    } else {
        let t = r / f64::from(std::f32::consts::SQRT_2);
        t * t / d
    }
}

/// `trackball`.
fn trackball(p1x: f64, p1y: f64, p2x: f64, p2y: f64) -> [f64; 4] {
    if p1x == p2x && p1y == p2y {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let p1 = [p1x, p1y, tb_project_to_sphere(TRACKBALLSIZE, p1x, p1y)];
    let p2 = [p2x, p2y, tb_project_to_sphere(TRACKBALLSIZE, p2x, p2y)];
    let a = [p2[1] * p1[2] - p2[2] * p1[1], p2[2] * p1[0] - p2[0] * p1[2], p2[0] * p1[1] - p2[1] * p1[0]];
    let d = [p1[0] - p2[0], p1[1] - p2[1], p1[2] - p2[2]];
    let t = ((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() / (2.0 * TRACKBALLSIZE)).clamp(-1.0, 1.0);
    let phi = 2.0 * t.asin();
    let length = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    let factor = f64::from(1.0f32) / length;
    let sin = (phi / 2.0).sin();
    [a[0] * factor * sin, a[1] * factor * sin, a[2] * factor * sin, (phi / 2.0).cos()]
}

/// `build_rotmatrix`, read by `glm::make_mat4`.
fn build_rotmatrix(q: [f64; 4]) -> Mat4 {
    [
        [(1.0 - 2.0 * (q[1] * q[1] + q[2] * q[2])) as f32, (2.0 * (q[0] * q[1] - q[2] * q[3])) as f32, (2.0 * (q[2] * q[0] + q[1] * q[3])) as f32, 0.0],
        [(2.0 * (q[0] * q[1] + q[2] * q[3])) as f32, (1.0 - 2.0 * (q[2] * q[2] + q[0] * q[0])) as f32, (2.0 * (q[1] * q[2] - q[0] * q[3])) as f32, 0.0],
        [(2.0 * (q[2] * q[0] - q[1] * q[3])) as f32, (2.0 * (q[1] * q[2] + q[0] * q[3])) as f32, (1.0 - 2.0 * (q[1] * q[1] + q[0] * q[0])) as f32, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

impl TrackBall {
    /// `TRACK_BALL( float aInitialDistance )`.
    pub fn new(initial_distance: f32) -> TrackBall {
        let mut camera = TrackBall {
            projection_type: ProjectionType::Perspective,
            interpolation_mode: CameraInterpolation::Bezier,
            window_size: [0, 0],
            last_position: [0, 0],
            frustum: CameraFrustum::default(),
            focal_len: [0.0; 2],
            min_zoom: DEFAULT_MIN_ZOOM,
            max_zoom: DEFAULT_MAX_ZOOM,
            zoom: 1.0,
            zoom_t0: 1.0,
            zoom_t1: 1.0,
            camera_pos_init: [0.0, 0.0, -initial_distance],
            camera_pos: [0.0; 3],
            camera_pos_t0: [0.0; 3],
            camera_pos_t1: [0.0; 3],
            board_lookat_pos_init: [0.0; 3],
            lookat_pos: [0.0; 3],
            lookat_pos_t0: [0.0; 3],
            lookat_pos_t1: [0.0; 3],
            rotate_aux: [0.0; 3],
            rotate_aux_t0: [0.0; 3],
            rotate_aux_t1: [0.0; 3],
            rotation_matrix: IDENTITY,
            rotation_matrix_aux: IDENTITY,
            view_matrix: IDENTITY,
            view_matrix_inverse: IDENTITY,
            projection_matrix: IDENTITY,
            right: [0.0; 3],
            up: [0.0; 3],
            dir: [0.0; 3],
            pos: [0.0; 3],
            parameters_changed: true,
            quat_t0: [0.0, 0.0, 0.0, 1.0],
            quat_t1: [0.0, 0.0, 0.0, 1.0],
        };
        camera.reset();
        camera
    }

    /// `CAMERA::Reset`.
    pub fn reset(&mut self) {
        self.parameters_changed = true;
        self.projection_matrix = IDENTITY;
        self.rotation_matrix = IDENTITY;
        self.rotation_matrix_aux = IDENTITY;
        self.last_position = [0, 0];
        self.zoom = 1.0;
        self.zoom_t0 = 1.0;
        self.zoom_t1 = 1.0;
        self.camera_pos = self.camera_pos_init;
        self.camera_pos_t0 = self.camera_pos_init;
        self.camera_pos_t1 = self.camera_pos_init;
        self.lookat_pos = self.board_lookat_pos_init;
        self.lookat_pos_t0 = self.board_lookat_pos_init;
        self.lookat_pos_t1 = self.board_lookat_pos_init;
        self.rotate_aux = [0.0; 3];
        self.rotate_aux_t0 = [0.0; 3];
        self.rotate_aux_t1 = [0.0; 3];
        self.update_rotation_matrix();
        self.update_view_matrix();
        self.view_matrix_inverse = glm::inverse(&self.view_matrix);
        self.rebuild_projection();
    }

    /// `CAMERA::ViewCommand_T1`.
    pub fn view_command_t1(&mut self, view: View3dType) -> bool {
        match view {
            View3dType::Right => {
                self.set_t0_and_t1_current_t();
                self.reset_t1();
                self.rotate_z_t1((-90.0f32).to_radians());
                self.rotate_x_t1((-90.0f32).to_radians());
            }
            View3dType::Left => {
                self.reset_t1();
                self.rotate_z_t1(90.0f32.to_radians());
                self.rotate_x_t1((-90.0f32).to_radians());
            }
            View3dType::Front => {
                self.reset_t1();
                self.rotate_x_t1((-90.0f32).to_radians());
            }
            View3dType::Back => {
                self.reset_t1();
                self.rotate_x_t1((-90.0f32).to_radians());
                self.rotate_z_t1(179.999f32.to_radians());
            }
            View3dType::Top => self.reset_t1(),
            View3dType::Bottom => {
                self.reset_t1();
                self.rotate_y_t1(179.999f32.to_radians());
            }
            View3dType::Flip => self.rotate_y_t1(179.999f32.to_radians()),
        }
        true
    }

    /// `TRACK_BALL::Reset_T1`.
    pub fn reset_t1(&mut self) {
        self.camera_pos_t1 = self.camera_pos_init;
        self.zoom_t1 = 1.0;
        self.rotate_aux_t1 = [0.0; 3];
        self.lookat_pos_t1 = self.board_lookat_pos_init;
        for axis in 0..3 {
            if f64::from(self.rotate_aux_t0[axis]) > std::f64::consts::PI {
                self.rotate_aux_t1[axis] = 2.0 * PI;
            }
        }
        self.quat_t1 = trackball(0.0, 0.0, 0.0, 0.0);
    }

    /// `CAMERA::SetBoardLookAtPos`.
    pub fn set_board_look_at_pos(&mut self, board_pos: Vec3) {
        if self.board_lookat_pos_init != board_pos {
            self.board_lookat_pos_init = board_pos;
            self.lookat_pos = board_pos;
            self.parameters_changed = true;
            self.update_view_matrix();
            self.update_frustum();
        }
    }

    pub fn set_look_at_pos_t1(&mut self, look_at_pos: Vec3) {
        self.lookat_pos_t1 = look_at_pos;
    }

    /// `CAMERA::ResetXYpos_T1`.
    pub fn reset_xy_pos_t1(&mut self) {
        self.camera_pos_t1[0] = 0.0;
        self.camera_pos_t1[1] = 0.0;
    }

    /// `CAMERA::MakeRayAtCurrentMousePosition`: the origin and the direction of the ray under the pointer, `None` when
    /// the pointer is outside the window.
    pub fn make_ray_at_current_mouse_position(&self) -> Option<(Vec3, Vec3)> {
        let window_pos = [self.last_position[0], self.window_size[1] - self.last_position[1]];
        let inside = 0 < window_pos[0] && window_pos[0] < self.window_size[0] && 0 < window_pos[1] && window_pos[1] < self.window_size[1];
        inside.then(|| self.make_ray(window_pos))
    }

    /// `CAMERA::MakeRay( const SFVEC2I& )`, with the precomputed rows of `rebuildProjection` and `updateFrustum`.
    fn make_ray(&self, window_pos: [i32; 2]) -> (Vec3, Vec3) {
        let scr = |position: i32, size: i32| 2.0 * ((position as f32 + 0.5) / (size as f32 - 0.0)) - 1.0;
        let half_right_nw = glm::scale(self.right, self.frustum.nw * 0.5);
        let half_up_nh = glm::scale(self.up, self.frustum.nh * 0.5);
        let nc = glm::sub(self.pos, glm::scale(self.dir, self.frustum.near_d));
        let up_ny = glm::scale(half_up_nh, scr(window_pos[1], self.window_size[1]));
        let right_nx = glm::scale(half_right_nw, scr(window_pos[0], self.window_size[0]));
        let origin = glm::add(glm::add(nc, up_ny), right_nx);
        let direction = match self.projection_type {
            ProjectionType::Perspective => glm::normalize(glm::sub(origin, self.pos)),
            ProjectionType::Ortho => self.dir.map(|d| -d + f32::EPSILON),
        };
        (origin, direction)
    }

    fn update_view_matrix(&mut self) {
        self.view_matrix = glm::mul(
            &glm::mul(&glm::mul(&glm::translation(self.camera_pos), &self.rotation_matrix), &self.rotation_matrix_aux),
            &glm::translation([-self.lookat_pos[0], -self.lookat_pos[1], -self.lookat_pos[2]]),
        );
    }

    fn update_rotation_matrix(&mut self) {
        self.rotation_matrix_aux = glm::rotate(&IDENTITY, self.rotate_aux[0], [1.0, 0.0, 0.0]);
        normalise_2pi(&mut self.rotate_aux[0]);
        self.rotation_matrix_aux = glm::rotate(&self.rotation_matrix_aux, self.rotate_aux[1], [0.0, 1.0, 0.0]);
        normalise_2pi(&mut self.rotate_aux[1]);
        self.rotation_matrix_aux = glm::rotate(&self.rotation_matrix_aux, self.rotate_aux[2], [0.0, 0.0, 1.0]);
        normalise_2pi(&mut self.rotate_aux[2]);
        self.parameters_changed = true;
        self.update_view_matrix();
        self.update_frustum();
    }

    /// `CAMERA::GetRotationMatrix`.
    pub fn get_rotation_matrix(&self) -> Mat4 {
        glm::mul(&self.rotation_matrix, &self.rotation_matrix_aux)
    }

    /// `CAMERA::SetRotationMatrix`: the first three columns.
    pub fn set_rotation_matrix(&mut self, rotation: &Mat4) {
        self.parameters_changed = true;
        let matrix = glm::mul(rotation, &glm::inverse(&self.rotation_matrix_aux));
        self.rotation_matrix[..3].copy_from_slice(&matrix[..3]);
    }

    fn rebuild_projection(&mut self) {
        if self.window_size[0] == 0 || self.window_size[1] == 0 {
            return;
        }
        self.frustum.ratio = self.window_size[0] as f32 / self.window_size[1] as f32;
        self.frustum.far_d = glm::length(self.camera_pos_init) * self.max_zoom * 2.0;
        match self.projection_type {
            ProjectionType::Perspective => {
                self.frustum.near_d = 0.10;
                self.frustum.angle = 45.0;
                self.projection_matrix =
                    glm::perspective(self.frustum.angle.to_radians(), self.frustum.ratio, self.frustum.near_d, self.frustum.far_d);
                self.frustum.tang = (self.frustum.angle.to_radians() * 0.5).tan();
                self.focal_len[0] = (self.window_size[1] as f32 / self.window_size[0] as f32) / self.frustum.tang;
                self.focal_len[1] = 1.0 / self.frustum.tang;
                self.frustum.nh = 2.0 * self.frustum.near_d * self.frustum.tang;
                self.frustum.nw = self.frustum.nh * self.frustum.ratio;
                self.frustum.fh = 2.0 * self.frustum.far_d * self.frustum.tang;
                self.frustum.fw = self.frustum.fh * self.frustum.ratio;
            }
            ProjectionType::Ortho => {
                self.frustum.angle = 45.0;
                self.frustum.tang = (self.frustum.angle.to_radians() * 0.5).tan();
                self.frustum.near_d = -self.frustum.far_d;
                let ortho_reduction_factor = glm::length(self.camera_pos_init) * self.zoom * self.frustum.tang;
                self.projection_matrix = glm::ortho(
                    -self.frustum.ratio * ortho_reduction_factor,
                    self.frustum.ratio * ortho_reduction_factor,
                    -ortho_reduction_factor,
                    ortho_reduction_factor,
                    self.frustum.near_d,
                    self.frustum.far_d,
                );
                self.frustum.nw = ortho_reduction_factor * 2.0 * self.frustum.ratio;
                self.frustum.nh = ortho_reduction_factor * 2.0;
                self.frustum.fw = self.frustum.nw;
                self.frustum.fh = self.frustum.nh;
            }
        }
        self.update_frustum();
    }

    fn update_frustum(&mut self) {
        self.view_matrix_inverse = glm::inverse(&self.view_matrix);
        let axis = |v: [f32; 4]| {
            let r = glm::mul_vec4(&self.view_matrix_inverse, v);
            glm::normalize([r[0], r[1], r[2]])
        };
        self.right = axis([1.0, 0.0, 0.0, 0.0]);
        self.up = axis([0.0, 1.0, 0.0, 0.0]);
        self.dir = axis([0.0, 0.0, 1.0, 0.0]);
        let p = glm::mul_vec4(&self.view_matrix_inverse, [0.0, 0.0, 0.0, 1.0]);
        self.pos = [p[0], p[1], p[2]];
    }

    /// `CAMERA::SetCurWindowSize`.
    pub fn set_cur_window_size(&mut self, size: [i32; 2]) -> bool {
        if self.window_size != size {
            self.window_size = size;
            self.rebuild_projection();
            return true;
        }
        false
    }

    pub fn set_projection(&mut self, projection: ProjectionType) {
        self.projection_type = projection;
    }

    /// `CAMERA::ToggleProjection`.
    pub fn toggle_projection(&mut self) {
        self.projection_type = match self.projection_type {
            ProjectionType::Ortho => ProjectionType::Perspective,
            ProjectionType::Perspective => ProjectionType::Ortho,
        };
        self.rebuild_projection();
    }

    pub fn set_cur_mouse_position(&mut self, position: [i32; 2]) {
        self.last_position = position;
    }

    /// `CAMERA::ZoomReset`.
    pub fn zoom_reset(&mut self) {
        self.zoom = 1.0;
        self.camera_pos[2] = self.camera_pos_init[2];
        self.update_view_matrix();
        self.rebuild_projection();
    }

    /// `CAMERA::Zoom`.
    pub fn zoom(&mut self, mut factor: f32) -> bool {
        if (self.zoom <= self.min_zoom && factor > 1.0) || (self.zoom >= self.max_zoom && factor < 1.0) || factor == 1.0 {
            return false;
        }
        let zoom = self.zoom;
        self.zoom /= factor;
        if self.zoom <= self.min_zoom && factor > 1.0 {
            factor = zoom / self.min_zoom;
            self.zoom = self.min_zoom;
        } else if self.zoom >= self.max_zoom && factor < 1.0 {
            factor = zoom / self.max_zoom;
            self.zoom = self.max_zoom;
        }
        self.camera_pos[2] /= factor;
        self.update_view_matrix();
        self.rebuild_projection();
        true
    }

    /// `CAMERA::Zoom_T1`.
    pub fn zoom_t1(&mut self, factor: f32) -> bool {
        if (self.zoom <= self.min_zoom && factor > 1.0) || (self.zoom >= self.max_zoom && factor < 1.0) || factor == 1.0 {
            return false;
        }
        self.zoom_t1 = (self.zoom / factor).max(self.min_zoom).min(self.max_zoom);
        self.camera_pos_t1[2] = self.camera_pos_init[2] * self.zoom_t1;
        true
    }

    fn rotate(&mut self, angle: f32, axis: Vec3) {
        let rotated = glm::rotate(&self.get_rotation_matrix(), angle, axis);
        self.set_rotation_matrix(&rotated);
        self.update_rotation_matrix();
    }

    /// `CAMERA::RotateScreen`.
    pub fn rotate_screen(&mut self, angle: f32) {
        let dir = self.dir;
        self.rotate(angle, dir);
    }

    pub fn rotate_x(&mut self, angle: f32) {
        self.rotate(angle, [1.0, 0.0, 0.0]);
    }

    pub fn rotate_y(&mut self, angle: f32) {
        self.rotate(angle, [0.0, 1.0, 0.0]);
    }

    pub fn rotate_z(&mut self, angle: f32) {
        self.rotate(angle, [0.0, 0.0, 1.0]);
    }

    pub fn rotate_x_t1(&mut self, angle: f32) {
        self.rotate_aux_t1[0] += angle;
    }

    pub fn rotate_y_t1(&mut self, angle: f32) {
        self.rotate_aux_t1[1] += angle;
    }

    pub fn rotate_z_t1(&mut self, angle: f32) {
        self.rotate_aux_t1[2] += angle;
    }

    /// `TRACK_BALL::SetT0_and_T1_current_T`.
    pub fn set_t0_and_t1_current_t(&mut self) {
        self.camera_pos_t0 = self.camera_pos;
        self.lookat_pos_t0 = self.lookat_pos;
        self.rotate_aux_t0 = self.rotate_aux;
        self.zoom_t0 = self.zoom;
        self.camera_pos_t1 = self.camera_pos;
        self.lookat_pos_t1 = self.lookat_pos;
        self.rotate_aux_t1 = self.rotate_aux;
        self.zoom_t1 = self.zoom;
        let q = glm::conjugate(glm::quat_cast(&self.rotation_matrix));
        let quat = q.map(f64::from);
        self.quat_t0 = quat;
        self.quat_t1 = quat;
    }

    /// `TRACK_BALL::Interpolate`.
    pub fn interpolate(&mut self, t: f32) {
        let mut t = t.min(1.0);
        t = match self.interpolation_mode {
            CameraInterpolation::Bezier => bezier_blend(t),
            CameraInterpolation::EasingInOut => quadric_easing_in_out(t),
            CameraInterpolation::Linear => t,
        };
        let q0: Quat = [self.quat_t0[0] as f32, self.quat_t0[1] as f32, self.quat_t0[2] as f32, self.quat_t0[3] as f32];
        let mut q1: Quat = [self.quat_t1[0] as f32, self.quat_t1[1] as f32, self.quat_t1[2] as f32, self.quat_t1[3] as f32];
        if glm::quat_dot(q0, q1) < 0.0 {
            q1 = [-q1[0], -q1[1], -q1[2], -q1[3]];
        }
        let q = glm::quat_normalize(glm::slerp(q0, q1, t));
        self.rotation_matrix = glm::mat4_cast(glm::conjugate(q));
        self.camera_interpolate(t);
    }

    /// `CAMERA::Interpolate`.
    fn camera_interpolate(&mut self, t: f32) {
        let t0 = 1.0 - t;
        let mix = |a: Vec3, b: Vec3| glm::add(glm::scale(a, t0), glm::scale(b, t));
        self.camera_pos = mix(self.camera_pos_t0, self.camera_pos_t1);
        self.lookat_pos = mix(self.lookat_pos_t0, self.lookat_pos_t1);
        self.rotate_aux = mix(self.rotate_aux_t0, self.rotate_aux_t1);
        self.zoom = self.zoom_t0 * t0 + self.zoom_t1 * t;
        self.parameters_changed = true;
        self.update_rotation_matrix();
        self.rebuild_projection();
    }

    /// `CAMERA::ParametersChanged`.
    pub fn parameters_changed(&mut self) -> bool {
        std::mem::replace(&mut self.parameters_changed, false)
    }

    /// `TRACK_BALL::Drag`.
    pub fn drag(&mut self, new_mouse_position: [i32; 2]) {
        self.parameters_changed = true;
        let (w, h) = (f64::from(self.window_size[0]), f64::from(self.window_size[1]));
        let spin_quat = trackball(
            (2.0 * f64::from(self.last_position[0]) - w) / w,
            (h - 2.0 * f64::from(self.last_position[1])) / h,
            (2.0 * f64::from(new_mouse_position[0]) - w) / w,
            (h - 2.0 * f64::from(new_mouse_position[1])) / h,
        );
        self.rotation_matrix = glm::mul(&build_rotmatrix(spin_quat), &self.rotation_matrix);
        self.update_view_matrix();
        self.update_frustum();
    }

    /// `TRACK_BALL::Pan( const wxPoint& )`.
    pub fn pan_mouse(&mut self, new_mouse_position: [i32; 2]) {
        self.parameters_changed = true;
        let dx = (self.last_position[0] - new_mouse_position[0]) as f32;
        let dy = (new_mouse_position[1] - self.last_position[1]) as f32;
        let (w, h) = (self.window_size[0] as f32, self.window_size[1] as f32);
        match self.projection_type {
            ProjectionType::Ortho => {
                self.camera_pos[0] -= self.frustum.nw * dx / w;
                self.camera_pos[1] -= self.frustum.nh * dy / h;
            }
            ProjectionType::Perspective => {
                let pan_factor = -self.camera_pos[2] * self.frustum.tang * 2.0;
                self.camera_pos[0] -= pan_factor * self.frustum.ratio * dx / w;
                self.camera_pos[1] -= pan_factor * dy / h;
            }
        }
        self.update_view_matrix();
        self.update_frustum();
    }

    /// `TRACK_BALL::Pan( const SFVEC3F& )`.
    pub fn pan(&mut self, delta_offset_inc: Vec3) {
        self.parameters_changed = true;
        self.camera_pos = glm::add(self.camera_pos, delta_offset_inc);
        self.update_view_matrix();
        self.update_frustum();
    }

    /// `TRACK_BALL::Pan_T1`.
    pub fn pan_t1(&mut self, delta_offset_inc: Vec3) {
        self.camera_pos_t1 = glm::add(self.camera_pos, delta_offset_inc);
    }
}
