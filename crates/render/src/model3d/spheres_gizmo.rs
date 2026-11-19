// Port of KiCad 10.0.8 3d-viewer/3d_rendering/opengl/3d_spheres_gizmo.cpp. The spheres are those of gluSphere in the
// SGI GLU with GLU_SMOOTH normals, GLU_OUTSIDE and no texture coordinates: a fan at each pole and quad strips between.

use kelvin_engine::pcb::model3d::viewer::board_adapter::RANGE_SCALE_3D;

use super::glm::{self, Mat4, Vec3};
use super::grid::LineSegment;
use super::layer_triangles::Vertex;

const ARROW_SIZE: f32 = RANGE_SCALE_3D * 0.20;
pub const SPHERE_RADIUS: f32 = 0.05 * RANGE_SCALE_3D;
const FOV: f32 = 60.0;
const SLICES: usize = 32;
const STACKS: usize = 32;
const CIRCLE_SEGMENTS: usize = 64;
const LABEL_SIZE: f32 = 0.30;

/// The vertices of one billboard circle: its triangle strip as a list.
pub const RING_VERTICES: u32 = (CIRCLE_SEGMENTS * 6) as u32;

/// The centres and colours of `m_spheres`, in the order of `GizmoSphereSelection`: +X, -X, +Y, -Y, +Z, -Z.
const SPHERES: [(Vec3, Vec3); 6] = [
    ([ARROW_SIZE, 0.0, 0.0], [0.9, 0.0, 0.0]),
    ([-ARROW_SIZE, 0.0, 0.0], [0.4, 0.0, 0.0]),
    ([0.0, ARROW_SIZE, 0.0], [0.0, 0.9, 0.0]),
    ([0.0, -ARROW_SIZE, 0.0], [0.0, 0.4, 0.0]),
    ([0.0, 0.0, ARROW_SIZE], [0.0, 0.0, 0.9]),
    ([0.0, 0.0, -ARROW_SIZE], [0.0, 0.0, 0.4]),
];

pub struct SpheresGizmo {
    gizmo_pos: [i32; 2],
    viewport: [i32; 4],
    ndc: [f32; 2],
    camera_rotation_matrix: Mat4,
    colors: [Vec3; 6],
    selected: Option<usize>,
}

/// One frame of `render3dSpheresGizmo`: the viewport from the bottom left, the camera in GL's depth range, and the
/// geometry that follows the camera.
pub struct GizmoFrame {
    pub viewport: [i32; 4],
    pub projection: Mat4,
    pub view: Mat4,
    pub spheres: [(Vec3, [f32; 4]); 6],
    pub rings: Vec<Vertex>,
    pub ring_colors: [[f32; 4]; 6],
    pub labels: Vec<LineSegment>,
    pub axes: Vec<LineSegment>,
}

impl Default for SpheresGizmo {
    /// `new SPHERES_GIZMO( 4, 4 )` of `RENDER_3D_OPENGL`.
    fn default() -> SpheresGizmo {
        SpheresGizmo { gizmo_pos: [4, 4], viewport: [0; 4], ndc: [-1.0, -1.0], camera_rotation_matrix: glm::IDENTITY, colors: SPHERES.map(|(_, color)| color), selected: None }
    }
}

fn view_matrix(camera_rotation_matrix: &Mat4) -> Mat4 {
    glm::mul(&glm::translation([0.0, 0.0, -(ARROW_SIZE * 2.75)]), camera_rotation_matrix)
}

fn projection() -> Mat4 {
    glm::perspective(super::render_3d_opengl::radians(FOV), 1.0, 0.001, 2.0 * RANGE_SCALE_3D)
}

/// The normal that GL holds after `gluSphere`: the second normal of the last quad strip, at the first slice.
pub fn last_sphere_normal() -> Vec3 {
    let angle = std::f64::consts::PI * (STACKS - 2) as f64 / STACKS as f64;
    [0.0, angle.sin() as f32, angle.cos() as f32]
}

/// The triangles of `gluSphere( m_quadric, m_sphereRadius, 32, 32 )` about the origin, in the order that GL draws them.
pub fn sphere_vertices() -> Vec<Vertex> {
    let radius = f64::from(SPHERE_RADIUS);
    let slice_angle = |i: usize| 2.0 * std::f64::consts::PI * (i % SLICES) as f64 / SLICES as f64;
    let stack_angle = |j: usize| std::f64::consts::PI * j as f64 / STACKS as f64;
    let sin_cache_1a: Vec<f32> = (0..=SLICES).map(|i| slice_angle(i).sin() as f32).collect();
    let cos_cache_1a: Vec<f32> = (0..=SLICES).map(|i| slice_angle(i).cos() as f32).collect();
    let sin_cache_2b: Vec<f32> = (0..=STACKS).map(|j| stack_angle(j).sin() as f32).collect();
    let cos_cache_2b: Vec<f32> = (0..=STACKS).map(|j| stack_angle(j).cos() as f32).collect();
    let mut sin_cache_1b: Vec<f32> = (0..=STACKS).map(|j| (radius * stack_angle(j).sin()) as f32).collect();
    let cos_cache_1b: Vec<f32> = (0..=STACKS).map(|j| (radius * stack_angle(j).cos()) as f32).collect();
    sin_cache_1b[0] = 0.0;
    sin_cache_1b[STACKS] = 0.0;
    let vertex = |position: Vec3, normal: Vec3| Vertex { position, normal, uv: [0.0; 2] };
    let ring = |j: usize, i: usize| {
        vertex(
            [sin_cache_1b[j] * sin_cache_1a[i], sin_cache_1b[j] * cos_cache_1a[i], cos_cache_1b[j]],
            [sin_cache_1a[i] * sin_cache_2b[j], cos_cache_1a[i] * sin_cache_2b[j], cos_cache_2b[j]],
        )
    };
    let mut triangles = Vec::new();
    let mut fan = |apex: Vertex, rim: Vec<Vertex>| {
        for pair in rim.windows(2) {
            triangles.extend([apex, pair[0], pair[1]]);
        }
    };
    let north = vertex([0.0, 0.0, SPHERE_RADIUS], [0.0, 0.0, cos_cache_2b[0]]);
    fan(north, (0..=SLICES).rev().map(|i| ring(1, i)).collect());
    let south = vertex([0.0, 0.0, -SPHERE_RADIUS], [0.0, 0.0, cos_cache_2b[STACKS]]);
    fan(south, (0..=SLICES).map(|i| ring(STACKS - 1, i)).collect());
    for j in 1..STACKS - 1 {
        for i in 0..SLICES {
            let (a, b, c, d) = (ring(j + 1, i), ring(j, i), ring(j, i + 1), ring(j + 1, i + 1));
            triangles.extend([a, b, c, a, c, d]);
        }
    }
    triangles
}

impl SpheresGizmo {
    pub fn set_viewport(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.viewport = [x, y, width, height];
    }

    pub fn viewport(&self) -> [i32; 4] {
        self.viewport
    }

    fn size(&self) -> i32 {
        self.viewport[3] / 8
    }

    pub fn handle_mouse_input(&mut self, mouse_x: i32, mouse_y: i32) {
        let size = self.size();
        let [x, y] = self.gizmo_pos;
        let inside = mouse_x >= x && mouse_x <= x + size && mouse_y >= y && mouse_y <= y + size;
        self.ndc = if inside { [2.0 * (mouse_x - x) as f32 / size as f32 - 1.0, 2.0 * (mouse_y - y) as f32 / size as f32 - 1.0] } else { [-1.0, -1.0] };
    }

    /// `updateSelection`: the nearest sphere on the ray through the pointer, which turns white.
    pub fn update_selection(&mut self, camera_rotation_matrix: &Mat4) {
        self.camera_rotation_matrix = *camera_rotation_matrix;
        let inv_vp = glm::inverse(&glm::mul(&projection(), &view_matrix(camera_rotation_matrix)));
        let unproject = |z: f32| {
            let p = glm::mul_vec4(&inv_vp, [self.ndc[0], self.ndc[1], z, 1.0]);
            [p[0] / p[3], p[1] / p[3], p[2] / p[3]]
        };
        let ray_origin = unproject(-1.0);
        let ray_direction = glm::normalize(glm::sub(unproject(1.0), ray_origin));
        let mut closest_dist = f32::MAX;
        self.selected = None;
        for (i, (position, _)) in SPHERES.iter().enumerate() {
            let l = glm::sub(*position, ray_origin);
            let tca = glm::dot(l, ray_direction);
            let d2 = glm::dot(l, l) - tca * tca;
            if d2 <= SPHERE_RADIUS * SPHERE_RADIUS && tca >= 0.0 && tca < closest_dist {
                closest_dist = tca;
                self.selected = Some(i);
            }
        }
        for (i, color) in self.colors.iter_mut().enumerate() {
            *color = if self.selected == Some(i) { [1.0; 3] } else { SPHERES[i].1 };
        }
    }

    /// `getSelectedGizmoSphere`: the index of `GizmoSphereSelection`, `None` for `None`.
    pub fn selected_gizmo_sphere(&self) -> Option<usize> {
        self.selected
    }

    pub fn reset_selected_gizmo_sphere(&mut self) {
        self.selected = None;
        self.ndc = [-1.0, -1.0];
    }

    /// The viewport, camera and geometry of `render3dSpheresGizmo`.
    pub fn frame(&self, camera_rotation_matrix: &Mat4) -> GizmoFrame {
        let size = self.size();
        let r = camera_rotation_matrix;
        let cam_right = [r[0][0], r[1][0], r[2][0]];
        let cam_up = [r[0][1], r[1][1], r[2][1]];
        let normal = last_sphere_normal();
        let mut rings = Vec::with_capacity(RING_VERTICES as usize * SPHERES.len());
        for (center, _) in SPHERES {
            let thickness = SPHERE_RADIUS * 0.4;
            let point = |i: usize, offset: f32| {
                let angle = 2.0 * std::f32::consts::PI * i as f32 / CIRCLE_SEGMENTS as f32;
                let dir = glm::add(glm::scale(cam_right, angle.cos()), glm::scale(cam_up, angle.sin()));
                Vertex { position: glm::add(center, glm::scale(dir, SPHERE_RADIUS + offset)), normal, uv: [0.0; 2] }
            };
            for i in 0..CIRCLE_SEGMENTS {
                let (outer, inner) = (point(i, thickness * 0.5), point(i, -thickness * 0.5));
                let (next_outer, next_inner) = (point(i + 1, thickness * 0.5), point(i + 1, -thickness * 0.5));
                rings.extend([outer, inner, next_outer, inner, next_outer, next_inner]);
            }
        }
        let m = &self.camera_rotation_matrix;
        let offset = glm::scale([m[0][2], m[1][2], m[2][2]], 0.02);
        let black = [0.0, 0.0, 0.0, 1.0];
        let line = |start: Vec3, end: Vec3, color: [f32; 4]| LineSegment { start, end, color };
        let h = LABEL_SIZE * 0.5;
        let (right, up) = (glm::scale(cam_right, h), glm::scale(cam_up, h));
        let mut labels = Vec::new();
        let at = |i: usize| glm::add(SPHERES[i].0, offset);
        let x = at(0);
        let (dir1, dir2) = (glm::sub(up, right), glm::sub(glm::scale(right, -1.0), up));
        labels.push(line(glm::sub(x, dir1), glm::add(x, dir1), black));
        labels.push(line(glm::sub(x, dir2), glm::add(x, dir2), black));
        let y = at(2);
        labels.push(line(glm::sub(glm::add(y, up), right), y, black));
        labels.push(line(glm::add(glm::add(y, up), right), y, black));
        labels.push(line(y, glm::sub(y, up), black));
        let z = at(4);
        let strip = [glm::sub(glm::add(z, up), right), glm::add(glm::add(z, up), right), glm::sub(glm::sub(z, up), right), glm::add(glm::sub(z, up), right)];
        labels.extend(strip.windows(2).map(|pair| line(pair[0], pair[1], black)));
        let axes = vec![
            line([0.0; 3], [ARROW_SIZE, 0.0, 0.0], [0.9, 0.0, 0.0, 1.0]),
            line([0.0; 3], [0.0, ARROW_SIZE, 0.0], [0.0, 0.9, 0.0, 1.0]),
            line([0.0; 3], [0.0, 0.0, ARROW_SIZE], [0.0, 0.0, 0.9, 1.0]),
        ];
        let with_alpha = |color: Vec3, alpha: f32| [color[0], color[1], color[2], alpha];
        GizmoFrame {
            viewport: [self.gizmo_pos[0], self.gizmo_pos[1], size, size],
            projection: projection(),
            view: view_matrix(camera_rotation_matrix),
            spheres: std::array::from_fn(|i| (SPHERES[i].0, with_alpha(self.colors[i], 0.3))),
            rings,
            ring_colors: std::array::from_fn(|i| with_alpha(self.colors[i], 1.0)),
            labels,
            axes,
        }
    }
}
