use std::collections::HashMap;

const STATIC_FULL: u32 = 0x400;
const MAX_RANGE: u32 = STATIC_FULL + 0x3FFF;
const HALF: u32 = 0x8000;
const QUARTER: u32 = 0x4000;

pub struct U3dMesh {
    pub group: String,
    pub name: String,
    pub diffuse: [f32; 4],
    pub triangles: Vec<[[f64; 3]; 3]>,
}

#[derive(Default)]
struct Contexts {
    symbols: HashMap<u32, Vec<u32>>,
    cumulative: HashMap<u32, Vec<u32>>,
}

impl Contexts {
    fn add(&mut self, context: u32, symbol: u32) {
        if context >= STATIC_FULL || context == 0 || symbol >= 0xffff {
            return;
        }
        let cumulative = self.cumulative.entry(context).or_default();
        let counts = self.symbols.entry(context).or_default();
        if cumulative.len() <= symbol as usize {
            let was_empty = cumulative.is_empty();
            cumulative.resize(symbol as usize + 32, 0);
            counts.resize(symbol as usize + 32, 0);
            if was_empty {
                cumulative[0] = 1;
                counts[0] = 1;
            }
        }
        if cumulative[0] >= 0x1fff {
            let mut accumulated = 0u32;
            for index in (0..cumulative.len()).rev() {
                counts[index] >>= 1;
                accumulated += counts[index];
                cumulative[index] = accumulated;
            }
            counts[0] += 1;
            cumulative[0] += 1;
        }
        counts[symbol as usize] += 1;
        for entry in cumulative.iter_mut().take(symbol as usize + 1) {
            *entry += 1;
        }
    }

    fn frequency(&self, context: u32, symbol: u32) -> u32 {
        if context >= STATIC_FULL || context == 0 {
            return 1;
        }
        match self.symbols.get(&context) {
            Some(counts) if (symbol as usize) < counts.len() => counts[symbol as usize],
            _ => u32::from(symbol == 0),
        }
    }

    fn cumulative_frequency(&self, context: u32, symbol: u32) -> u32 {
        if context >= STATIC_FULL || context == 0 {
            return symbol.wrapping_sub(1);
        }
        match self.cumulative.get(&context) {
            Some(cumulative) if (symbol as usize) < cumulative.len() => cumulative[0] - cumulative[symbol as usize],
            Some(cumulative) if !cumulative.is_empty() => cumulative[0],
            _ => 0,
        }
    }

    fn total(&self, context: u32) -> u32 {
        if context == 0 {
            256
        } else if context >= STATIC_FULL {
            context - STATIC_FULL
        } else {
            self.cumulative.get(&context).and_then(|cumulative| cumulative.first().copied()).unwrap_or(1)
        }
    }

    fn symbol_from_frequency(&self, context: u32, frequency: u32) -> u32 {
        if context >= STATIC_FULL || context == 0 {
            return frequency + 1;
        }
        let mut found = 0;
        if let Some(cumulative) = self.cumulative.get(&context) {
            if frequency != 0 && cumulative[0] >= frequency {
                for index in 0..cumulative.len() as u32 {
                    if self.cumulative_frequency(context, index) <= frequency {
                        found = index;
                    } else {
                        break;
                    }
                }
            }
        }
        found
    }
}

struct Arithmetic<'a> {
    data: &'a [u8],
    bit: usize,
    high: u32,
    low: u32,
    code: u32,
    contexts: Contexts,
}

impl<'a> Arithmetic<'a> {
    fn new(data: &'a [u8], start_byte: usize) -> Self {
        let mut decoder = Self { data, bit: start_byte * 8, high: 0xFFFF, low: 0, code: 0, contexts: Contexts::default() };
        for _ in 0..16 {
            decoder.code = (decoder.code << 1) | decoder.next_bit();
        }
        decoder
    }

    fn next_bit(&mut self) -> u32 {
        let value = self.data.get(self.bit / 8).map_or(0, |byte| u32::from((byte >> (self.bit % 8)) & 1));
        self.bit += 1;
        value
    }

    fn symbol(&mut self, context: u32) -> (u32, bool) {
        let total = self.contexts.total(context);
        let range = self.high.wrapping_add(1).wrapping_sub(self.low);
        let code_frequency = (self.code.wrapping_sub(self.low).wrapping_add(1).wrapping_mul(total).wrapping_sub(1)) / range;
        let symbol = self.contexts.symbol_from_frequency(context, code_frequency);
        let frequency = self.contexts.frequency(context, symbol);
        let cumulative = self.contexts.cumulative_frequency(context, symbol);
        self.high = self.low.wrapping_sub(1).wrapping_add(range.wrapping_mul(cumulative.wrapping_add(frequency)) / total);
        self.low = self.low.wrapping_add(range.wrapping_mul(cumulative) / total);
        self.contexts.add(context, symbol);
        while (self.high & HALF) == (self.low & HALF) {
            self.high = ((self.high & !HALF) << 1) | 1;
            self.low = (self.low & !HALF) << 1;
            self.code = ((self.code & !HALF) << 1) | self.next_bit();
        }
        while (self.high & QUARTER) == 0 && (self.low & QUARTER) == QUARTER {
            self.high = ((self.high & !HALF) << 1) | HALF | 1;
            self.low = (self.low << 1) & !HALF;
            self.code = ((self.code << 1).wrapping_sub(HALF) | self.next_bit()) & 0xFFFF;
        }
        (symbol, symbol == 0)
    }

    fn byte(&mut self) -> u32 {
        let (symbol, _) = self.symbol(0);
        let swapped = symbol - 1;
        (0..8).fold(0, |value, bit| value | (((swapped >> (7 - bit)) & 1) << bit))
    }

    fn u32_raw(&mut self) -> u32 {
        (0..4).fold(0, |value, index| value | (self.byte() << (8 * index)))
    }

    fn compressed(&mut self, context: u32) -> u32 {
        if context != 0 && context < MAX_RANGE {
            let (symbol, escape) = self.symbol(context);
            if escape {
                let value = self.u32_raw();
                self.contexts.add(context, value.wrapping_add(1));
                value
            } else {
                symbol - 1
            }
        } else {
            self.u32_raw()
        }
    }
}

struct Cursor<'a> {
    data: &'a [u8],
    at: usize,
}

impl Cursor<'_> {
    fn u32(&mut self) -> Result<u32, String> {
        let bytes = self.data.get(self.at..self.at + 4).ok_or("a U3D block ends early")?;
        self.at += 4;
        Ok(u32::from_le_bytes(bytes.try_into().expect("four bytes")))
    }

    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_bits(self.u32()?))
    }

    fn string(&mut self) -> Result<String, String> {
        let length = {
            let bytes = self.data.get(self.at..self.at + 2).ok_or("a U3D block ends early")?;
            self.at += 2;
            usize::from(u16::from_le_bytes(bytes.try_into().expect("two bytes")))
        };
        let bytes = self.data.get(self.at..self.at + length).ok_or("a U3D string ends early")?;
        self.at += length;
        Ok(String::from_utf8_lossy(bytes).into_owned())
    }

    fn align(&mut self) {
        self.at = self.at.div_ceil(4) * 4;
    }
}

#[derive(Default)]
struct Scene {
    parents: HashMap<String, String>,
    resources: HashMap<String, String>,
    shaders: HashMap<String, String>,
    materials: HashMap<String, String>,
    colours: HashMap<String, [f32; 4]>,
    continuations: Vec<(String, Vec<[f64; 3]>, Vec<u32>)>,
}

fn blocks(data: &[u8]) -> Result<Vec<(u32, &[u8])>, String> {
    let mut out = Vec::new();
    let mut cursor = Cursor { data, at: 0 };
    while cursor.at + 12 <= data.len() {
        let kind = cursor.u32()?;
        let size = cursor.u32()? as usize;
        let meta = cursor.u32()? as usize;
        let padded = size.div_ceil(4) * 4;
        let body = data.get(cursor.at..cursor.at + size).ok_or("a U3D block is cut off")?;
        out.push((kind, body));
        cursor.at += padded + meta.div_ceil(4) * 4;
    }
    Ok(out)
}

fn read_chain(body: &[u8], scene: &mut Scene) -> Result<(), String> {
    let mut cursor = Cursor { data: body, at: 0 };
    let _name = cursor.string()?;
    let _kind = cursor.u32()?;
    let attributes = cursor.u32()?;
    if attributes & 1 != 0 {
        cursor.at += 16;
    }
    if attributes & 2 != 0 {
        cursor.at += 24;
    }
    cursor.align();
    let count = cursor.u32()?;
    for _ in 0..count {
        let kind = cursor.u32()?;
        let size = cursor.u32()? as usize;
        let meta = cursor.u32()? as usize;
        let inner = body.get(cursor.at..cursor.at + size).ok_or("a nested U3D block is cut off")?;
        cursor.at += size.div_ceil(4) * 4 + meta.div_ceil(4) * 4;
        read_block(kind, inner, scene)?;
    }
    Ok(())
}

fn read_block(kind: u32, body: &[u8], scene: &mut Scene) -> Result<(), String> {
    let mut cursor = Cursor { data: body, at: 0 };
    match kind {
        0xffffff14 => read_chain(body, scene)?,
        0xffffff22 => {
            let name = cursor.string()?;
            let parents = cursor.u32()?;
            let mut parent = String::new();
            for _ in 0..parents {
                parent = cursor.string()?;
                cursor.at += 64;
            }
            let resource = cursor.string()?;
            scene.parents.insert(name.clone(), parent);
            scene.resources.insert(resource, name);
        }
        0xffffff45 => {
            let name = cursor.string()?;
            cursor.at += 16;
            let shader = cursor.string()?;
            scene.shaders.insert(name, shader);
        }
        0xffffff53 => {
            let shader = cursor.string()?;
            cursor.at += 4 + 4 + 4 + 4 + 4 + 4 + 4;
            let material = cursor.string()?;
            scene.materials.insert(shader, material);
        }
        0xffffff54 => {
            let name = cursor.string()?;
            cursor.at += 4 + 12;
            let (red, green, blue) = (cursor.f32()?, cursor.f32()?, cursor.f32()?);
            cursor.at += 12 + 12 + 4;
            let alpha = cursor.f32()?;
            scene.colours.insert(name, [red, green, blue, alpha]);
        }
        0xffffff3b => {
            let name = cursor.string()?;
            let _chain = cursor.u32()?;
            let faces = cursor.u32()? as usize;
            let positions = cursor.u32()? as usize;
            let (normals, diffuse, specular, textures) = (cursor.u32()?, cursor.u32()?, cursor.u32()?, cursor.u32()?);
            if normals + diffuse + specular + textures != 0 {
                return Err("a U3D mesh has normals, colours or textures".into());
            }
            let mut coords = Vec::with_capacity(positions);
            for _ in 0..positions {
                coords.push([f64::from(cursor.f32()?), f64::from(cursor.f32()?), f64::from(cursor.f32()?)]);
            }
            let mut decoder = Arithmetic::new(body, cursor.at);
            let mut indices = Vec::with_capacity(faces * 3);
            for _ in 0..faces {
                let _shading = decoder.compressed(1);
                for _ in 0..3 {
                    indices.push(decoder.compressed(STATIC_FULL + positions as u32));
                }
            }
            scene.continuations.push((name, coords, indices));
        }
        _ => {}
    }
    Ok(())
}

pub fn read_u3d(bytes: &[u8]) -> Result<Vec<U3dMesh>, String> {
    let mut scene = Scene::default();
    for (kind, body) in blocks(bytes)? {
        if kind != 0x00443355 {
            read_block(kind, body, &mut scene)?;
        }
    }
    let mut meshes = Vec::new();
    for (resource, coords, indices) in &scene.continuations {
        let node = scene.resources.get(resource).ok_or_else(|| format!("U3D mesh {resource} has no model node"))?;
        let group = scene.parents.get(node).cloned().unwrap_or_default();
        let shader = scene.shaders.get(resource).ok_or_else(|| format!("U3D mesh {resource} has no shader"))?;
        let material = scene.materials.get(shader).ok_or_else(|| format!("U3D shader {shader} has no material"))?;
        let diffuse = *scene.colours.get(material).ok_or_else(|| format!("U3D material {material} is missing"))?;
        let mut triangles = Vec::with_capacity(indices.len() / 3);
        for face in indices.chunks_exact(3) {
            let corner = |index: u32| coords.get(index as usize).copied().ok_or_else(|| format!("U3D index {index} is outside {} positions", coords.len()));
            triangles.push([corner(face[0])?, corner(face[1])?, corner(face[2])?]);
        }
        meshes.push(U3dMesh { group, name: node.clone(), diffuse, triangles });
    }
    Ok(meshes)
}
