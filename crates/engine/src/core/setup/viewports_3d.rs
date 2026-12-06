// Port of KiCad 10.0.8 3d-viewer/dialogs/appearance_controls_3D.cpp: the Viewports choice of the appearance manager
// (SetUserViewports and GetUserViewports keep the list in the "board.3dviewports" parameter of the project file).

use serde_json::Value;

use crate::project::viewports_3d::{PATH, Viewport3d};

use super::super::CommandError;
use super::super::args::{ArgDef, ArgKind, Args};
use super::super::commands::CommandDef;
use super::super::commit::Commit;

pub const VIEWPORTS_3D: CommandDef = CommandDef {
    name: "viewports_3d.set",
    effects: &[],
    title: "Set the 3D viewports",
    description: "Replaces the project's saved 3D viewer viewports, as the Viewports choice of the 3D viewer's appearance \
                  manager does with Save viewport and Delete viewport. `viewports` is a list of objects with a `name` and \
                  the 16 elements of the view matrix: `xx`, `xy`, `xz`, `xw`, `yx` up to `ww`. An element that is absent \
                  is the element of the identity matrix. The first viewport of a name wins.",
    args: &[ArgDef::new("viewports", ArgKind::Json, "The viewports, in the form that the project file stores.").required()],
    kicad_actions: &[],
    run: viewports_3d_set,
};

fn viewports_3d_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let refused = || CommandError::argument("viewports", "is a list of objects with a name and the elements of a view matrix".to_string());
    let Some(Value::Array(items)) = args.opt_json("viewports") else { return Err(refused()) };
    let mut viewports: Vec<Viewport3d> = Vec::new();
    for item in items {
        let viewport = Viewport3d::from_json(item).ok_or_else(refused)?;
        if !viewports.iter().any(|existing| existing.name == viewport.name) {
            viewports.push(viewport);
        }
    }
    viewports.sort_by(|a, b| a.name.cmp(&b.name));
    let value = Value::Array(viewports.iter().map(Viewport3d::to_json).collect());
    commit.edit_project(|file| {
        file.set(PATH, value);
        Ok(())
    })
}
