// Port of KiCad 10.0.8 common/bitmap_base.cpp (BITMAP_BASE::updatePPI): the size and the resolution of a PNG, as wxImage gives them.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PngHeader {
    pub width: u32,
    pub height: u32,
    pub ppi: u32,
}

const DEFAULT_PPI: u32 = 300;
const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

fn be_u32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

impl PngHeader {
    pub fn read(data: &[u8]) -> Option<PngHeader> {
        if !data.starts_with(&SIGNATURE) {
            return None;
        }
        let (mut width_height, mut pixels_per_metre) = (None, None);
        let mut rest = &data[SIGNATURE.len()..];
        while rest.len() >= 12 {
            let length = be_u32(rest) as usize;
            let body = rest.get(8..8 + length)?;
            match &rest[4..8] {
                b"IHDR" if length >= 8 => width_height = Some((be_u32(body), be_u32(&body[4..]))),
                b"pHYs" if length == 9 && body[8] == 1 => pixels_per_metre = Some(be_u32(body)),
                b"IDAT" => break,
                _ => {}
            }
            rest = rest.get(12 + length..)?;
        }
        let (width, height) = width_height?;
        let ppi = match pixels_per_metre.map(|per_metre| per_metre / 100) {
            Some(per_cm) if per_cm > 1 => (f64::from(per_cm) * 2.54).round() as u32,
            _ => DEFAULT_PPI,
        };
        Some(PngHeader { width, height, ppi })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut bytes = (body.len() as u32).to_be_bytes().to_vec();
        bytes.extend_from_slice(kind);
        bytes.extend_from_slice(body);
        bytes.extend_from_slice(&[0; 4]);
        bytes
    }

    #[test]
    fn reads_size_and_resolution() {
        let mut png = SIGNATURE.to_vec();
        png.extend(chunk(b"IHDR", &[0, 0, 0, 40, 0, 0, 0, 20, 8, 6, 0, 0, 0]));
        png.extend(chunk(b"pHYs", &[0, 0, 0x2e, 0x23, 0, 0, 0x2e, 0x23, 1]));
        png.extend(chunk(b"IDAT", &[]));
        assert_eq!(PngHeader::read(&png), Some(PngHeader { width: 40, height: 20, ppi: 300 }));
        assert_eq!(PngHeader::read(b"not a png"), None);
    }
}
