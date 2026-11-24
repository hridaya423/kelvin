// Port of KiCad 10.0.8 common/bitmap_base.cpp (ReadImageFile, Mirror, Rotate, ConvertToGreyscale) and common/reference_image.cpp (Flip, Rotate) over the PNG bytes that an image item keeps: the pixels change, the resolution stays.

use crate::geom::V2;
use crate::geom::shape::FlipDirection;

use super::items::Bitmap;
use super::wx_image::{self, WxImage};
use super::transform as tf;

pub fn read_image(bytes: Vec<u8>) -> Option<Vec<u8>> {
    wx_image::decode(&bytes).map(|_| bytes)
}

fn changed(data: &[u8], change: impl FnOnce(WxImage) -> WxImage) -> Option<Vec<u8>> {
    Some(wx_image::encode_png(&change(wx_image::decode(data)?)))
}

pub fn rotate_png(data: &[u8], ccw: bool) -> Option<Vec<u8>> {
    changed(data, |image| image.rotate90(!ccw))
}

pub fn greyscale_png(data: &[u8]) -> Option<Vec<u8>> {
    changed(data, |image| image.convert_to_greyscale())
}

pub fn mirror_png(data: &[u8], direction: FlipDirection) -> Option<Vec<u8>> {
    changed(data, |mut image| {
        match direction {
            FlipDirection::LeftRight => image.mirror_left_right(),
            FlipDirection::TopBottom => image.mirror_top_bottom(),
        }
        image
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
