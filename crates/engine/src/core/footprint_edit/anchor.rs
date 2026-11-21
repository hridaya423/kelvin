// Port of KiCad 10.0.8 pcbnew/tools/drawing_tool.cpp (DRAWING_TOOL::SetAnchor, the click) and pcbnew/footprint.cpp (FOOTPRINT::MoveAnchorPosition).

use crate::pcb::trigo::{rotate_point, EdaAngle};
use crate::pcb::units::IU_PER_MM;

use super::super::args::{ArgDef, ArgKind, Args};
use super::super::commands::CommandDef;
use super::super::commit::Commit;
use super::super::pcb_item;
use super::super::CommandError;
use super::{footprint_document, modify_footprint};

pub(in super::super) const SET_ANCHOR: CommandDef = CommandDef {
    name: "footprint.set_anchor",
    title: "Move footprint anchor",
    description: "Makes the given point the anchor of a library footprint, as a click of Place the Footprint Anchor does: \
                  the fields, pads, graphics, keepout zones and 3D models move so that the point becomes the position of \
                  the footprint, and the footprint itself stays where it is.",
    args: &[
        ArgDef::new("document", ArgKind::Text, "The footprint document, as Nickname:Name.").required(),
        ArgDef::new("at", ArgKind::Point, "The new anchor, [x, y] in nanometres.").required(),
    ],
    kicad_actions: &["pcbnew.InteractiveDrawing.setAnchor"],
    run: set_anchor,
};

fn set_anchor(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let doc = footprint_document(commit.design(), args.text("document"))?;
    let [x, y] = args.point("at");
    let at = commit.design().offset(doc, x, y)?;
    modify_footprint(commit, doc, |footprint| {
        let delta = rotate_point(footprint.pos - at, EdaAngle(-footprint.orient.0));
        for field in &mut footprint.fields {
            pcb_item::offset(&mut field.text.base, delta);
        }
        for pad in &mut footprint.pads {
            pad.pos += delta;
        }
        for drawing in &mut footprint.drawings {
            pcb_item::move_drawing(drawing, delta);
        }
        for zone in &mut footprint.zones {
            pcb_item::move_zone(zone, delta);
        }
        for model in &mut footprint.models {
            model.offset[0] += delta.x as f64 / IU_PER_MM;
            model.offset[1] -= delta.y as f64 / IU_PER_MM;
        }
        Ok(())
    })
}
