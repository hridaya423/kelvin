// Port of KiCad 10.0.8 common/bitmap_base.cpp (ReadImageFile, Mirror, Rotate, ConvertToGreyscale) and common/reference_image.cpp (Flip, Rotate) over the PNG bytes that an image item keeps: the pixels change, the resolution stays.

use std::io::Cursor;

use image::{DynamicImage, ImageFormat};

use crate::drawing_sheet::PngHeader;
use crate::geom::V2;
use crate::geom::shape::FlipDirection;

use super::items::Bitmap;
use super::transform as tf;

const SIGNATURE_LENGTH: usize = 8;
const HEADER_CHUNK_LENGTH: usize = 25;
const CHUNK_OVERHEAD: usize = 12;

pub fn as_png(bytes: Vec<u8>) -> Option<Vec<u8>> {
    if PngHeader::read(&bytes).is_some() {
        return Some(bytes);
    }
    let decoded = image::load_from_memory(&bytes).ok()?;
    let mut png = Cursor::new(Vec::new());
    decoded.write_to(&mut png, ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

pub fn jfif_ppi(bytes: &[u8]) -> Option<i32> {
    if !bytes.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut at = 2;
    while at + 4 <= bytes.len() && bytes[at] == 0xff {
        let marker = bytes[at + 1];
        let length = usize::from(u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]));
        if marker == 0xe0 && bytes.get(at + 4..at + 9) == Some(b"JFIF\0") && length >= 16 && at + 2 + length <= bytes.len() {
            let unit = bytes[at + 11];
            let x_density = i32::from(u16::from_be_bytes([bytes[at + 12], bytes[at + 13]]));
            return match unit {
                1 if x_density > 1 => Some(x_density),
                2 if x_density > 1 => Some(super::format::ki_round(f64::from(x_density) * 2.54)),
                _ => None,
            };
        }
        if marker == 0xda {
            return None;
        }
        at += 2 + length;
    }
    None
}

pub fn picture_ppi(original_density: Option<i32>, png: &[u8]) -> i32 {
    original_density.unwrap_or_else(|| super::items::png_ppi(png))
}

fn physical_dimensions_chunk(data: &[u8]) -> Option<&[u8]> {
    let mut at = SIGNATURE_LENGTH;
    while at + 8 <= data.len() {
        let length = u32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]) as usize;
        let kind = &data[at + 4..at + 8];
        let end = at + CHUNK_OVERHEAD + length;
        if kind == b"pHYs" {
            return data.get(at..end);
        }
        if kind == b"IDAT" || kind == b"IEND" {
            return None;
        }
        at = end;
    }
    None
}

fn changed(data: &[u8], change: impl FnOnce(DynamicImage) -> DynamicImage) -> Option<Vec<u8>> {
    let decoded = image::load_from_memory_with_format(data, ImageFormat::Png).ok()?;
    let mut png = Cursor::new(Vec::new());
    change(decoded).write_to(&mut png, ImageFormat::Png).ok()?;
    let mut bytes = png.into_inner();
    let resolution = physical_dimensions_chunk(data);
    let header_end = SIGNATURE_LENGTH + HEADER_CHUNK_LENGTH;
    if let Some(chunk) = resolution.filter(|_| physical_dimensions_chunk(&bytes).is_none() && bytes.len() >= header_end) {
        bytes.splice(header_end..header_end, chunk.iter().copied());
    }
    Some(bytes)
}

pub fn rotate_png(data: &[u8], ccw: bool) -> Option<Vec<u8>> {
    changed(data, |image| if ccw { image.rotate270() } else { image.rotate90() })
}

fn grey(red: u8, green: u8, blue: u8) -> u8 {
    (0.299 * f64::from(red) + 0.587 * f64::from(green) + 0.114 * f64::from(blue) + 0.5) as u8
}

pub fn greyscale_png(data: &[u8]) -> Option<Vec<u8>> {
    changed(data, |image| {
        if image.color().has_alpha() {
            let mut pixels = image.to_rgba8();
            for pixel in pixels.pixels_mut() {
                let value = grey(pixel[0], pixel[1], pixel[2]);
                pixel.0 = [value, value, value, pixel[3]];
            }
            DynamicImage::ImageRgba8(pixels)
        } else {
            let mut pixels = image.to_rgb8();
            for pixel in pixels.pixels_mut() {
                let value = grey(pixel[0], pixel[1], pixel[2]);
                pixel.0 = [value, value, value];
            }
            DynamicImage::ImageRgb8(pixels)
        }
    })
}

pub fn mirror_png(data: &[u8], direction: FlipDirection) -> Option<Vec<u8>> {
    changed(data, |image| match direction {
        FlipDirection::LeftRight => image.fliph(),
        FlipDirection::TopBottom => image.flipv(),
    })
}

impl Bitmap {
    pub fn rotate(&mut self, centre: V2, ccw: bool) -> bool {
        let Some(data) = rotate_png(&self.data, ccw) else { return false };
        tf::point_rotate(&mut self.position, centre, ccw);
        self.data = data;
        let rotations = if ccw { 1 } else { 3 };
        for _ in 0..rotations {
            tf::point_rotate(&mut self.transform_origin_offset, V2::ZERO, true);
        }
        true
    }

    pub fn mirror(&mut self, centre: i32, direction: FlipDirection) -> bool {
        let Some(data) = mirror_png(&self.data, direction) else { return false };
        tf::point_mirror(&mut self.position, centre, direction);
        self.data = data;
        tf::point_mirror(&mut self.transform_origin_offset, 0, direction);
        true
    }
}
