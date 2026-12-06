// Port of KiCad 10.0.8 common/project/board_project_settings.cpp (PARAM_LAYER_PRESET::presetsToJson, the "board.layer_presets" list of the project file) and pcbnew/widgets/appearance_controls.cpp (GetUserLayerPresets: the user presets in the order of their names).

use serde_json::{Value, json};

use crate::project::project_file::LayerPreset;
use crate::settings::layer_settings_utils::render_layer_from_visibility_string;

use super::super::CommandError;
use super::super::args::{ArgDef, ArgKind, Args};
use super::super::commands::CommandDef;
use super::super::commit::Commit;

pub const PATH: &str = "board.layer_presets";

pub const LAYER_PRESETS: CommandDef = CommandDef {
    name: "layer_presets.set",
    effects: &[],
    title: "Set the layer presets",
    description: "Replaces the project's saved layer presets, as the Presets choice of the PCB editor's appearance panel does with \
                  Save preset and Delete preset. `presets` is a list of objects with a `name`, `activeLayer` (-2 for none), \
                  `flipBoard`, `layers` (layer numbers) and `renderLayers` (names of the visibility layers, for example \
                  `tracks`). A name that a preset has already is ignored (the first wins). The presets are written in the order \
                  of their names.",
    args: &[ArgDef::new("presets", ArgKind::Json, "The presets, in the form that the project file stores.").required()],
    kicad_actions: &[],
    run: layer_presets_set,
};

fn layer_presets_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let refused = || CommandError::argument("presets", "is a list of objects with a name, an active layer, a flip, layers and render layers".to_string());
    let Some(Value::Array(items)) = args.opt_json("presets") else { return Err(refused()) };
    let mut presets: Vec<LayerPreset> = Vec::new();
    for item in items {
        let mut preset: LayerPreset = serde_json::from_value(item.clone()).map_err(|_| refused())?;
        preset.render_layers.retain(|name| render_layer_from_visibility_string(name).is_some());
        if !presets.iter().any(|existing| existing.name == preset.name) {
            presets.push(preset);
        }
    }
    presets.sort_by(|a, b| a.name.cmp(&b.name));
    let value = Value::Array(
        presets
            .iter()
            .map(|preset| json!({ "name": preset.name, "activeLayer": preset.active_layer, "flipBoard": preset.flip_board, "layers": preset.layers, "renderLayers": preset.render_layers }))
            .collect(),
    );
    commit.edit_project(|file| {
        file.set(PATH, value);
        Ok(())
    })
}
