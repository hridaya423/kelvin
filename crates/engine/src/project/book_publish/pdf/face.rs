use std::collections::{BTreeMap, BTreeSet};

use rustybuzz::ttf_parser::Tag;
use rustybuzz::{Face as Shaper, Feature, UnicodeBuffer};

pub(super) struct Face {
    data: &'static [u8],
    shaper: Shaper<'static>,
    units: f32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Glyph {
    pub id: u16,
    pub nominal: f32,
    pub advance: f32,
    pub start: usize,
}

impl Face {
    pub fn new(data: &'static [u8]) -> Option<Face> {
        let shaper = Shaper::from_slice(data, 0)?;
        let units = shaper.units_per_em() as f32;
        Some(Face { data, shaper, units })
    }

    pub fn has(&self, text: &str) -> bool {
        text.chars().all(|c| c.is_whitespace() || self.shaper.glyph_index(c).is_some())
    }

    pub fn shape(&self, text: &str) -> Vec<Glyph> {
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        let plain = [Tag::from_bytes(b"calt"), Tag::from_bytes(b"liga")].map(|tag| Feature::new(tag, 0, ..));
        let shaped = rustybuzz::shape(&self.shaper, &plain, buffer);
        let thousandths = 1000.0 / self.units;
        shaped
            .glyph_infos()
            .iter()
            .zip(shaped.glyph_positions())
            .map(|(info, position)| {
                let id = info.glyph_id as u16;
                let nominal = self.shaper.glyph_hor_advance(rustybuzz::ttf_parser::GlyphId(id)).unwrap_or(0);
                Glyph { id, nominal: f32::from(nominal) * thousandths, advance: position.x_advance as f32 * thousandths, start: info.cluster as usize }
            })
            .collect()
    }

    pub fn width(&self, text: &str, size: f32) -> f32 {
        self.shape(text).iter().map(|glyph| glyph.advance).sum::<f32>() * size / 1000.0
    }

    pub fn metrics(&self) -> [f32; 7] {
        let scale = 1000.0 / self.units;
        let bounds = self.shaper.global_bounding_box();
        [bounds.x_min, bounds.y_min, bounds.x_max, bounds.y_max, self.shaper.ascender(), self.shaper.descender(), self.shaper.capital_height().unwrap_or(700)].map(|value| f32::from(value) * scale)
    }

    fn table(&self, name: &[u8; 4]) -> Option<&'static [u8]> {
        let count = u16_at(self.data, 4)? as usize;
        (0..count).find_map(|at| {
            let record = self.data.get(12 + 16 * at..28 + 16 * at)?;
            let (offset, length) = (u32_at(record, 8)? as usize, u32_at(record, 12)? as usize);
            (&record[..4] == name).then(|| self.data.get(offset..offset + length)).flatten()
        })
    }

    pub fn subset(&self, used: &BTreeMap<u16, (f32, String)>) -> Option<Vec<u8>> {
        let (head, loca, glyf) = (self.table(b"head")?, self.table(b"loca")?, self.table(b"glyf")?);
        let long = u16_at(head, 50)? == 1;
        let count = u16_at(self.table(b"maxp")?, 4)? as usize;
        let place = |at: usize| if long { u32_at(loca, 4 * at).map(|offset| offset as usize) } else { u16_at(loca, 2 * at).map(|offset| 2 * offset as usize) };
        let outline = |id: usize| glyf.get(place(id)?..place(id + 1)?);
        let mut wanted: BTreeSet<usize> = used.keys().map(|id| usize::from(*id)).chain([0]).collect();
        let mut waiting: Vec<usize> = wanted.iter().copied().collect();
        while let Some(id) = waiting.pop() {
            for part in outline(id).map(parts_of).unwrap_or_default() {
                if wanted.insert(part) {
                    waiting.push(part);
                }
            }
        }
        let (mut outlines, mut places) = (Vec::new(), Vec::new());
        for id in 0..count {
            places.extend((outlines.len() as u32).to_be_bytes());
            if wanted.contains(&id) {
                outlines.extend_from_slice(outline(id)?);
                outlines.resize(outlines.len().next_multiple_of(4), 0);
            }
        }
        places.extend((outlines.len() as u32).to_be_bytes());
        let mut head = head.to_vec();
        head[50..52].copy_from_slice(&1u16.to_be_bytes());
        let mut tables: Vec<([u8; 4], Vec<u8>)> = vec![(*b"glyf", outlines), (*b"head", head), (*b"loca", places)];
        for name in [b"cvt ", b"fpgm", b"hhea", b"hmtx", b"maxp", b"prep"] {
            if let Some(table) = self.table(name) {
                tables.push((*name, table.to_vec()));
            }
        }
        tables.sort_by_key(|(name, _)| *name);
        Some(joined(&tables))
    }
}

fn joined(tables: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let count = tables.len() as u16;
    let power = 15 - count.leading_zeros() as u16;
    let mut file = vec![0, 1, 0, 0];
    for value in [count, 16 << power, power, 16 * count - (16 << power)] {
        file.extend(value.to_be_bytes());
    }
    let mut offset = 12 + 16 * tables.len();
    for (name, table) in tables {
        let sum = table.chunks(4).fold(0u32, |sum, word| sum.wrapping_add(word.iter().enumerate().fold(0, |value, (at, byte)| value | u32::from(*byte) << (24 - 8 * at))));
        file.extend_from_slice(name);
        for value in [sum, offset as u32, table.len() as u32] {
            file.extend(value.to_be_bytes());
        }
        offset += table.len().next_multiple_of(4);
    }
    for (_, table) in tables {
        file.extend_from_slice(table);
        file.resize(file.len().next_multiple_of(4), 0);
    }
    file
}

fn parts_of(outline: &[u8]) -> Vec<usize> {
    let mut parts = Vec::new();
    if u16_at(outline, 0).is_none_or(|contours| contours < 0x8000) {
        return parts;
    }
    let mut at = 10;
    while let (Some(flags), Some(id)) = (u16_at(outline, at), u16_at(outline, at + 2)) {
        parts.push(usize::from(id));
        at += 4 + if flags & 1 != 0 { 4 } else { 2 };
        at += if flags & 8 != 0 { 2 } else if flags & 0x40 != 0 { 4 } else if flags & 0x80 != 0 { 8 } else { 0 };
        if flags & 0x20 == 0 {
            break;
        }
    }
    parts
}

fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?))
}
