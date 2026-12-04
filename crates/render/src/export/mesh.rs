pub type V2 = [f32; 2];
pub type V3 = [f32; 3];

pub fn from_z_up(p: V3) -> V3 {
    [p[0], p[2], -p[1]]
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn unit(a: V3) -> Option<V3> {
    let length = dot(a, a).sqrt();
    (length > 1e-20 && length.is_finite()).then(|| a.map(|v| v / length))
}

#[derive(Clone, Debug, Default)]
pub struct Primitive {
    pub material: usize,
    pub positions: Vec<V3>,
    pub normals: Vec<V3>,
    pub uvs: Vec<V2>,
    pub tangents: Vec<[f32; 4]>,
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}

impl Primitive {
    pub fn new(material: usize) -> Primitive {
        Primitive { material, ..Primitive::default() }
    }

    pub fn vertex(&mut self, position: V3, normal: V3) -> u32 {
        self.positions.push(position);
        self.normals.push(normal);
        self.positions.len() as u32 - 1
    }

    pub fn quad(&mut self, corners: [V3; 4], normals: [V3; 4]) {
        let first = self.positions.len() as u32;
        for (corner, normal) in corners.into_iter().zip(normals) {
            self.vertex(corner, normal);
        }
        self.indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }

    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }
}

#[derive(Clone, Debug)]
pub struct Mesh {
    pub name: String,
    pub primitives: Vec<Primitive>,
}

impl Mesh {
    pub fn triangles(&self) -> usize {
        self.primitives.iter().map(Primitive::triangles).sum()
    }
}
