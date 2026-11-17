// Port of KiCad 10.0.8 PCB_IO_KICAD_SEXPR::FootprintSave (pcbnew/pcb_io/kicad_sexpr/pcb_io_kicad_sexpr.cpp) for the
// orientation reset, with FOOTPRINT::SetOrientation (pcbnew/footprint.cpp).

use std::fmt;

use super::footprint::Footprint;
use super::item::Drawing;
use super::layer::F_CU;
use super::shape::ARC_HIGH_DEF;
use super::trigo::ANGLE_0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FootprintSaveError {
    /// A back-side footprint needs `FOOTPRINT::Flip`, which is not ported.
    BackSide,
    /// The footprint holds an item that `Rotate` is not ported for.
    Item(&'static str),
}

impl fmt::Display for FootprintSaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FootprintSaveError::BackSide => write!(f, "a footprint on the back side needs FOOTPRINT::Flip, which is not ported"),
            FootprintSaveError::Item(kind) => write!(f, "FOOTPRINT::SetOrientation is not ported for {kind}"),
        }
    }
}

impl std::error::Error for FootprintSaveError {}

impl Footprint {
    /// The footprint that `FootprintSave` writes: orientation 0 on the front layer. The nets of its items are not
    /// written, because the library writer omits them (`CTL_OMIT_PAD_NETS`).
    pub fn for_library(&self) -> Result<Footprint, FootprintSaveError> {
        if self.layer != F_CU {
            return Err(FootprintSaveError::BackSide);
        }
        let mut footprint = self.clone();
        if footprint.orient == ANGLE_0 {
            return Ok(footprint);
        }
        if !footprint.zones.is_empty() {
            return Err(FootprintSaveError::Item("zones"));
        }
        if !footprint.points.is_empty() {
            return Err(FootprintSaveError::Item("points"));
        }
        let centre = footprint.pos;
        let change = ANGLE_0 - footprint.orient;
        for drawing in &footprint.drawings {
            match drawing {
                Drawing::Shape(_) | Drawing::Text(_) | Drawing::TextBox(_) => {}
                Drawing::Dimension(_) => return Err(FootprintSaveError::Item("dimensions")),
                Drawing::Target(_) => return Err(FootprintSaveError::Item("targets")),
                Drawing::ReferenceImage(_) => return Err(FootprintSaveError::Item("reference images")),
                Drawing::Table(_) => return Err(FootprintSaveError::Item("tables")),
                Drawing::Barcode(_) => return Err(FootprintSaveError::Item("barcodes")),
            }
        }
        footprint.orient = ANGLE_0;
        for field in &mut footprint.fields {
            field.text.rotate(centre, change);
        }
        for pad in &mut footprint.pads {
            pad.rotate(centre, change);
        }
        for drawing in &mut footprint.drawings {
            match drawing {
                Drawing::Shape(shape) => shape.base.rotate(centre, change, ARC_HIGH_DEF),
                Drawing::Text(text) => text.rotate(centre, change),
                Drawing::TextBox(textbox) => textbox.rotate(centre, change, ARC_HIGH_DEF),
                _ => unreachable!("the other kinds returned an error above"),
            }
        }
        Ok(footprint)
    }
}

#[cfg(test)]
mod tests {
    use crate::geom::V2;

    use super::super::{parse_footprint, write_footprint};
    use super::super::trigo::EdaAngle;
    use super::*;

    const SOURCE: &str = "(footprint \"Test\" (version 20260206) (generator \"pcbnew\") (layer \"F.Cu\") \
        (pad \"1\" smd rect (at 2 0) (size 1 1) (layers \"F.Cu\" \"F.Mask\") (uuid \"00000000-0000-4000-8000-000000000001\")))";

    #[test]
    fn library_save_resets_the_orientation_and_omits_the_nets() {
        let mut footprint = parse_footprint(SOURCE).expect("the footprint loads");
        footprint.pos = V2 { x: 1_000_000, y: 1_000_000 };
        footprint.pads[0].pos = V2 { x: 1_000_000, y: -1_000_000 };
        footprint.pads[0].net = 1;
        footprint.orient = EdaAngle(90.0);
        let saved = footprint.for_library().expect("the footprint is on the front");
        assert_eq!(saved.orient, ANGLE_0);
        assert_eq!(saved.pads[0].pos, V2 { x: 3_000_000, y: 1_000_000 });
        assert!(!write_footprint(&saved).contains("(net "));
    }

    #[test]
    fn library_save_refuses_the_back_side() {
        let mut footprint = parse_footprint(SOURCE).expect("the footprint loads");
        footprint.layer = super::super::layer::B_CU;
        assert_eq!(footprint.for_library(), Err(FootprintSaveError::BackSide));
    }
}
