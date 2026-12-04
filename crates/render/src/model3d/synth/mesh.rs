use std::collections::HashMap;

use kelvin_engine::pcb::model3d::s3d_model::{S3dModel, SMesh};

use super::palette::Finish;

pub type V2f = [f32; 2];
pub type V3 = [f32; 3];

const CREASE_COSINE: f32 = 0.766;
const SHARP_CORNER: f32 = 1e-3;
const WELD_STEP: f32 = 1e-4;

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn length(a: V3) -> f32 {
    dot(a, a).sqrt()
}

pub fn normalized(a: V3) -> V3 {
    let l = length(a);
    if l > 0.0 { scale(a, 1.0 / l) } else { [0.0, 0.0, 1.0] }
}

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub origin: V3,
    pub x: V3,
    pub y: V3,
    pub z: V3,
}

impl Frame {
    pub const IDENTITY: Frame = Frame { origin: [0.0; 3], x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], z: [0.0, 0.0, 1.0] };

    pub fn at(origin: V3) -> Frame {
        Frame { origin, ..Frame::IDENTITY }
    }

    pub fn rotated(origin: V3, angle: f32) -> Frame {
        let (s, c) = angle.sin_cos();
        Frame { origin, x: [c, s, 0.0], y: [-s, c, 0.0], z: [0.0, 0.0, 1.0] }
    }

    pub fn side(origin: V3, outward: V2f) -> Frame {
        let o = normalized([outward[0], outward[1], 0.0]);
        Frame { origin, x: o, y: [0.0, 0.0, 1.0], z: cross(o, [0.0, 0.0, 1.0]) }
    }

    pub fn point(&self, p: V3) -> V3 {
        add(self.origin, add(scale(self.x, p[0]), add(scale(self.y, p[1]), scale(self.z, p[2]))))
    }

    fn handedness(&self) -> f32 {
        dot(cross(self.x, self.y), self.z).signum()
    }
}

#[derive(Default)]
pub struct Builder {
    groups: Vec<(Finish, Vec<[V3; 3]>)>,
    estimated: bool,
}

impl Builder {
    fn group(&mut self, finish: Finish) -> &mut Vec<[V3; 3]> {
        let index = match self.groups.iter().position(|(existing, _)| *existing == finish) {
            Some(index) => index,
            None => {
                self.groups.push((finish, Vec::new()));
                self.groups.len() - 1
            }
        };
        &mut self.groups[index].1
    }

    pub fn estimate(&mut self) {
        self.estimated = true;
    }

    pub fn estimated(&self) -> bool {
        self.estimated
    }

    pub fn triangle(&mut self, finish: Finish, a: V3, b: V3, c: V3) {
        if length(cross(sub(b, a), sub(c, a))) > 1e-9 {
            self.group(finish).push([a, b, c]);
        }
    }

    pub fn quad(&mut self, finish: Finish, a: V3, b: V3, c: V3, d: V3) {
        self.triangle(finish, a, b, c);
        self.triangle(finish, a, c, d);
    }

    pub fn flat(&mut self, finish: Finish, frame: &Frame, triangles: &[[V2f; 3]], z: f32) {
        let mirrored = frame.handedness() < 0.0;
        for [a, b, c] in triangles {
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            let [b, c] = if (area >= 0.0) != mirrored { [b, c] } else { [c, b] };
            self.triangle(finish, frame.point([a[0], a[1], z]), frame.point([b[0], b[1], z]), frame.point([c[0], c[1], z]));
        }
    }

    pub fn loft(&mut self, finish: Finish, frame: &Frame, rings: &[(Vec<V2f>, f32)], cap_low: bool, cap_high: bool) {
        let mirrored = frame.handedness() < 0.0;
        let emit = |builder: &mut Builder, a: V3, b: V3, c: V3| {
            let (a, b, c) = (frame.point(a), frame.point(b), frame.point(c));
            if mirrored { builder.triangle(finish, a, c, b) } else { builder.triangle(finish, a, b, c) }
        };
        for pair in rings.windows(2) {
            let ((low, z0), (high, z1)) = (&pair[0], &pair[1]);
            let n = low.len();
            for i in 0..n {
                let j = (i + 1) % n;
                let a = [low[i][0], low[i][1], *z0];
                let b = [low[j][0], low[j][1], *z0];
                let c = [high[j][0], high[j][1], *z1];
                let d = [high[i][0], high[i][1], *z1];
                emit(self, a, b, c);
                emit(self, a, c, d);
            }
        }
        let first = &rings[0];
        let last = &rings[rings.len() - 1];
        if cap_low {
            for [a, b, c] in triangulate(&first.0) {
                emit(self, [a[0], a[1], first.1], [c[0], c[1], first.1], [b[0], b[1], first.1]);
            }
        }
        if cap_high {
            for [a, b, c] in triangulate(&last.0) {
                emit(self, [a[0], a[1], last.1], [b[0], b[1], last.1], [c[0], c[1], last.1]);
            }
        }
    }

    pub fn extrude(&mut self, finish: Finish, frame: &Frame, outline: &[V2f], z0: f32, z1: f32) {
        let ring = counter_clockwise(outline);
        self.loft(finish, frame, &[(ring.clone(), z0), (ring, z1)], true, true);
    }

    pub fn boxed(&mut self, finish: Finish, frame: &Frame, min: V3, max: V3) {
        if max[0] > min[0] && max[1] > min[1] && max[2] > min[2] {
            let outline = rect(min[0], min[1], max[0], max[1]);
            self.extrude(finish, frame, &outline, min[2], max[2]);
        }
    }

    pub fn body(&mut self, finish: Finish, frame: &Frame, center: V2f, size: V2f, z: [f32; 2], corner: f32, bevel: f32) {
        let [z0, z1] = z;
        if size[0] <= 0.0 || size[1] <= 0.0 || z1 <= z0 {
            return;
        }
        let bevel = bevel.min((z1 - z0) * 0.45).min(size[0] * 0.2).min(size[1] * 0.2).max(0.0);
        let corner = corner.min(size[0] * 0.45).min(size[1] * 0.45);
        let corner = if corner < SHARP_CORNER { 0.0 } else { corner };
        let ring = |inset: f32| shift(&rounded_rect(size[0] - 2.0 * inset, size[1] - 2.0 * inset, (corner - inset).max(corner * 0.3), 5), center);
        let rings = if bevel > 0.0 {
            vec![(ring(bevel), z0), (ring(0.0), z0 + bevel), (ring(0.0), z1 - bevel), (ring(bevel), z1)]
        } else {
            vec![(ring(0.0), z0), (ring(0.0), z1)]
        };
        self.loft(finish, frame, &rings, true, true);
    }

    pub fn revolve(&mut self, finish: Finish, frame: &Frame, profile: &[V2f], segments: u32) {
        let low = profile.first().is_some_and(|point| point[0] > 0.0);
        let high = profile.last().is_some_and(|point| point[0] > 0.0);
        self.turned(finish, frame, profile, segments, [low, high]);
    }

    pub fn revolve_open(&mut self, finish: Finish, frame: &Frame, profile: &[V2f], segments: u32) {
        self.turned(finish, frame, profile, segments, [false, false]);
    }

    fn turned(&mut self, finish: Finish, frame: &Frame, profile: &[V2f], segments: u32, caps: [bool; 2]) {
        let ring = |radius: f32| -> Vec<V2f> {
            (0..segments)
                .map(|i| {
                    let angle = i as f32 / segments as f32 * std::f32::consts::TAU;
                    [angle.cos() * radius.max(0.0), angle.sin() * radius.max(0.0)]
                })
                .collect()
        };
        let rings: Vec<(Vec<V2f>, f32)> = profile.iter().map(|point| (ring(point[0]), point[1])).collect();
        self.loft(finish, frame, &rings, caps[0], caps[1]);
    }

    pub fn arc_shell(&mut self, finish: Finish, frame: &Frame, radius: f32, z0: f32, z1: f32, from: f32, to: f32, segments: u32) {
        for i in 0..segments {
            let a = from + (to - from) * i as f32 / segments as f32;
            let b = from + (to - from) * (i + 1) as f32 / segments as f32;
            let p = |angle: f32, z: f32| frame.point([angle.cos() * radius, angle.sin() * radius, z]);
            self.quad(finish, p(a, z0), p(b, z0), p(b, z1), p(a, z1));
        }
    }

    pub fn tube(&mut self, finish: Finish, path: &[V3], radius: f32, segments: u32) {
        if path.len() < 2 {
            return;
        }
        let mut rings: Vec<Vec<V3>> = Vec::with_capacity(path.len());
        let mut side = [0.0f32; 3];
        for (i, &point) in path.iter().enumerate() {
            let incoming = if i > 0 { normalized(sub(point, path[i - 1])) } else { normalized(sub(path[1], point)) };
            let outgoing = if i + 1 < path.len() { normalized(sub(path[i + 1], point)) } else { incoming };
            let tangent = normalized(add(incoming, outgoing));
            if length(side) < 0.5 {
                let reference = if tangent[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
                side = normalized(cross(reference, tangent));
            } else {
                side = normalized(sub(side, scale(tangent, dot(side, tangent))));
            }
            let up = cross(tangent, side);
            let stretch = 1.0 / dot(tangent, incoming).max(0.5);
            rings.push(
                (0..segments)
                    .map(|k| {
                        let angle = k as f32 / segments as f32 * std::f32::consts::TAU;
                        add(point, add(scale(side, angle.cos() * radius), scale(up, angle.sin() * radius * stretch)))
                    })
                    .collect(),
            );
        }
        let n = segments as usize;
        for pair in rings.windows(2) {
            for k in 0..n {
                let j = (k + 1) % n;
                self.quad(finish, pair[0][k], pair[0][j], pair[1][j], pair[1][k]);
            }
        }
        let (first, last) = (&rings[0], &rings[rings.len() - 1]);
        for k in 1..n - 1 {
            self.triangle(finish, first[0], first[k + 1], first[k]);
            self.triangle(finish, last[0], last[k], last[k + 1]);
        }
    }

    pub fn ribbon(&mut self, finish: Finish, frame: &Frame, path: &[V2f], thickness: f32, width: f32) {
        let half = thickness / 2.0;
        let mut left = Vec::with_capacity(path.len());
        let mut right = Vec::with_capacity(path.len());
        for i in 0..path.len() {
            let direction = |a: V2f, b: V2f| -> V2f {
                let d = [b[0] - a[0], b[1] - a[1]];
                let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-9);
                [d[0] / l, d[1] / l]
            };
            let incoming = if i > 0 { direction(path[i - 1], path[i]) } else { direction(path[0], path[1]) };
            let outgoing = if i + 1 < path.len() { direction(path[i], path[i + 1]) } else { incoming };
            let mean = [incoming[0] + outgoing[0], incoming[1] + outgoing[1]];
            let l = (mean[0] * mean[0] + mean[1] * mean[1]).sqrt().max(1e-9);
            let tangent = [mean[0] / l, mean[1] / l];
            let normal = [-tangent[1], tangent[0]];
            let stretch = half / (tangent[0] * incoming[0] + tangent[1] * incoming[1]).max(0.5);
            left.push([path[i][0] + normal[0] * stretch, path[i][1] + normal[1] * stretch]);
            right.push([path[i][0] - normal[0] * stretch, path[i][1] - normal[1] * stretch]);
        }
        let mirrored = frame.handedness() < 0.0;
        let (w0, w1) = (-width / 2.0, width / 2.0);
        let emit = |builder: &mut Builder, a: V3, b: V3, c: V3, d: V3| {
            let (a, b, c, d) = (frame.point(a), frame.point(b), frame.point(c), frame.point(d));
            if mirrored { builder.quad(finish, a, d, c, b) } else { builder.quad(finish, a, b, c, d) }
        };
        let at = |p: V2f, w: f32| [p[0], p[1], w];
        for i in 0..path.len() - 1 {
            emit(self, at(left[i], w0), at(left[i + 1], w0), at(left[i + 1], w1), at(left[i], w1));
            emit(self, at(right[i], w1), at(right[i + 1], w1), at(right[i + 1], w0), at(right[i], w0));
            emit(self, at(right[i], w1), at(left[i], w1), at(left[i + 1], w1), at(right[i + 1], w1));
            emit(self, at(left[i], w0), at(right[i], w0), at(right[i + 1], w0), at(left[i + 1], w0));
        }
        let end = path.len() - 1;
        emit(self, at(right[0], w0), at(left[0], w0), at(left[0], w1), at(right[0], w1));
        emit(self, at(left[end], w0), at(right[end], w0), at(right[end], w1), at(left[end], w1));
    }

    pub fn finish(self) -> S3dModel {
        let mut materials = Vec::new();
        let mut meshes = Vec::new();
        for (finish, triangles) in self.groups {
            if triangles.is_empty() {
                continue;
            }
            let mut mesh = smooth_mesh(&triangles);
            mesh.material_idx = materials.len() as u32;
            materials.push(finish.material());
            meshes.push(mesh);
        }
        S3dModel { materials, meshes }
    }
}

fn weld_key(p: V3) -> [i64; 3] {
    p.map(|v| (v / WELD_STEP).round() as i64)
}

fn smooth_mesh(triangles: &[[V3; 3]]) -> SMesh {
    let areas: Vec<V3> = triangles.iter().map(|[a, b, c]| cross(sub(*b, *a), sub(*c, *a))).collect();
    let mut around: HashMap<[i64; 3], Vec<u32>> = HashMap::new();
    for (index, triangle) in triangles.iter().enumerate() {
        for &corner in triangle {
            around.entry(weld_key(corner)).or_default().push(index as u32);
        }
    }
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::with_capacity(triangles.len() * 3);
    let mut seen: HashMap<([i64; 3], [i16; 3]), u32> = HashMap::new();
    for (index, triangle) in triangles.iter().enumerate() {
        let face = normalized(areas[index]);
        for &corner in triangle {
            let key = weld_key(corner);
            let mut sum = [0.0; 3];
            for &other in &around[&key] {
                if dot(face, normalized(areas[other as usize])) >= CREASE_COSINE {
                    sum = add(sum, areas[other as usize]);
                }
            }
            let normal = if length(sum) > 0.0 { normalized(sum) } else { face };
            let quantised = normal.map(|v| (v * 1000.0).round() as i16);
            let vertex = *seen.entry((key, quantised)).or_insert_with(|| {
                positions.push(corner);
                normals.push(normal);
                positions.len() as u32 - 1
            });
            indices.push(vertex);
        }
    }
    SMesh { positions, normals, colors: None, face_idx: indices, material_idx: 0 }
}

pub fn signed_area(points: &[V2f]) -> f32 {
    let mut sum = 0.0;
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum / 2.0
}

pub fn counter_clockwise(points: &[V2f]) -> Vec<V2f> {
    let mut ring = points.to_vec();
    if signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    ring
}

pub fn triangulate(ring: &[V2f]) -> Vec<[V2f; 3]> {
    if ring.len() < 3 || signed_area(ring).abs() < 1e-9 {
        return Vec::new();
    }
    let mut earcut = earcut::Earcut::new();
    let mut indices: Vec<u32> = Vec::new();
    earcut.earcut(ring.iter().copied(), &[], &mut indices);
    indices
        .chunks_exact(3)
        .map(|t| {
            let [a, b, c] = [ring[t[0] as usize], ring[t[1] as usize], ring[t[2] as usize]];
            if signed_area(&[a, b, c]) >= 0.0 { [a, b, c] } else { [a, c, b] }
        })
        .collect()
}

pub fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<V2f> {
    vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

pub fn shift(points: &[V2f], by: V2f) -> Vec<V2f> {
    points.iter().map(|p| [p[0] + by[0], p[1] + by[1]]).collect()
}

pub fn rounded_rect(width: f32, height: f32, radius: f32, segments: u32) -> Vec<V2f> {
    let (hw, hh) = (width.max(0.0) / 2.0, height.max(0.0) / 2.0);
    let radius = radius.max(0.0).min(hw.min(hh));
    let corners = [(hw - radius, hh - radius, 0.0f32), (-hw + radius, hh - radius, 90.0), (-hw + radius, -hh + radius, 180.0), (hw - radius, -hh + radius, 270.0)];
    let segments = if radius > 1e-4 { segments.max(1) } else { 0 };
    let mut ring = Vec::new();
    for (x, y, start) in corners {
        if segments == 0 {
            ring.push([x, y]);
            continue;
        }
        for i in 0..=segments {
            let angle = (start + 90.0 * i as f32 / segments as f32).to_radians();
            ring.push([x + angle.cos() * radius, y + angle.sin() * radius]);
        }
    }
    ring
}

pub fn circle(radius: f32, segments: u32) -> Vec<V2f> {
    (0..segments)
        .map(|i| {
            let angle = i as f32 / segments as f32 * std::f32::consts::TAU;
            [angle.cos() * radius, angle.sin() * radius]
        })
        .collect()
}
