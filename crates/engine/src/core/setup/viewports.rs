// Port of KiCad 10.0.8 pcbnew/widgets/appearance_controls.cpp: the Viewports choice of the appearance manager
// (SetUserViewports and GetUserViewports keep the list in the "board.viewports" parameter of the project file).

use serde_json::Value;

use crate::project::viewports::{PATH, Viewport};

use super::super::CommandError;
use super::super::args::{ArgDef, ArgKind, Args};
use super::super::commands::CommandDef;
use super::super::commit::Commit;

pub const VIEWPORTS: CommandDef = CommandDef {
    name: "viewports.set",
    title: "Set the board viewports",
    description: "Replaces the project's saved board viewports, as the Viewports choice of the board editor's appearance \
                  manager does with Save viewport and Delete viewport. `viewports` is a list of objects with a `name` and \
                  the visible rectangle of the view: `x`, `y`, `w` and `h` in nanometres. The first viewport of a name \
                  wins; the list is stored sorted by name.",
    args: &[ArgDef::new("viewports", ArgKind::Json, "The viewports, in the form that the project file stores.").required()],
    kicad_actions: &[],
    run: viewports_set,
};

fn viewports_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let refused = || CommandError::argument("viewports", "is a list of objects with a name and a rectangle".to_string());
    let Some(Value::Array(items)) = args.opt_json("viewports") else { return Err(refused()) };
    let mut viewports: Vec<Viewport> = Vec::new();
    for item in items {
        let viewport = Viewport::from_json(item).ok_or_else(refused)?;
        if !viewports.iter().any(|existing| existing.name == viewport.name) {
            viewports.push(viewport);
        }
    }
    viewports.sort_by(|a, b| a.name.cmp(&b.name));
    let value = Value::Array(viewports.iter().map(Viewport::to_json).collect());
    commit.edit_project(|file| {
        file.set(PATH, value);
        Ok(())
    })
}
