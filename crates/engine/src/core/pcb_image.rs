// Port of KiCad 10.0.8 pcbnew/tools/drawing_tool.cpp (PlaceReferenceImage) and common/bitmap_base.cpp (ReadImageFile).

use std::path::Path;

use crate::drawing_sheet::PngHeader;
use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::image::ReferenceImage;
use crate::pcb::item::Drawing;
use crate::pcb::layer::PcbLayerId;
use crate::sch::items::base64_encode;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::pcb_draw::{DOCUMENT, add_drawing, drawing_layer, point};
use super::CommandError;

pub(super) const ADD_REFERENCE_IMAGE: CommandDef = CommandDef {
    name: "board.add_reference_image",
    title: "Place a reference image",
    description: "Places an image file (PNG, JPEG, GIF or BMP; the board keeps it as PNG) as a reference image centred on a point, at its own resolution and scale 1, as \
                  KiCad's Place Reference Images tool does; a PNG file is kept byte for byte. Reference images \
                  are not in any output.",
    args: &[
        ArgDef::new("layer", ArgKind::Text, "The layer of the image: the active layer of the editor.").required(),
        ArgDef::new("file", ArgKind::Text, "The image file; a relative name is relative to the project folder.").required(),
        ArgDef::new("at", ArgKind::Point, "The centre of the image in nanometres; the origin when it is not given.").default("[0, 0]"),
        DOCUMENT,
    ],
    kicad_actions: &["pcbnew.InteractiveDrawing.placeReferenceImage"],
    run: add_reference_image,
};

fn add_reference_image(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let layer = drawing_layer(commit, args)?;
    let path = Path::new(args.text("file"));
    let path = if path.is_absolute() { path.to_path_buf() } else { commit.design().dir.join(path) };
    let refused = || CommandError::argument("file", format!("Could not load image from '{}'.", path.display()));
    let bytes = std::fs::read(&path).map_err(|_| refused())?;
    let bytes = as_png(bytes).ok_or_else(refused)?;
    let image = reference_image(&bytes, point(args, "at")?, layer).ok_or_else(refused)?;
    add_drawing(commit, args, Drawing::ReferenceImage(image))
}

pub(super) fn as_png(bytes: Vec<u8>) -> Option<Vec<u8>> {
    if PngHeader::read(&bytes).is_some() {
        return Some(bytes);
    }
    let decoded = image::load_from_memory(&bytes).ok()?;
    let mut png = std::io::Cursor::new(Vec::new());
    decoded.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

pub(super) fn reference_image(bytes: &[u8], pos: V2, layer: PcbLayerId) -> Option<ReferenceImage> {
    matches!(PngHeader::read(bytes), Some(header) if header.width > 0 && header.height > 0).then(|| ReferenceImage {
        pos,
        layer,
        scale: 1.0,
        locked: false,
        data: base64_encode(bytes),
        uuid: Kiid::random(),
        transform_origin_offset: Default::default(),
    })
}
