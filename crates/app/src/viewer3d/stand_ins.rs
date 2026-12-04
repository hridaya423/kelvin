use std::path::Path;

use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::footprint::Footprint;
use kelvin_engine::pcb::model3d::cache::ModelCache;
use kelvin_engine::pcb::model3d::viewer::board_adapter::BoardAdapter;
use kelvin_render::model3d::synth::{self, StandIn};

use crate::shell::State;
use crate::shell::model::StandInNote;
use super::models_panel::ModelsPanel;

pub(super) fn apply(adapter: &mut BoardAdapter, cache: &mut ModelCache) -> std::io::Result<Vec<StandIn>> {
    let (display, made) = synth::with_stand_ins(&adapter.board, cache)?;
    adapter.board = std::sync::Arc::new(display);
    Ok(made)
}

pub(super) fn summary(stand_ins: &[StandIn], missing: &[(String, String)]) -> Option<(String, Vec<String>)> {
    let tried = |reference: &str| missing.iter().find(|(owner, _)| owner == reference).map(|(_, path)| path.as_str());
    let mut lines: Vec<String> = stand_ins
        .iter()
        .map(|part| match tried(&part.reference) {
            Some(path) => format!("{}: synthesized {}, not found: {path}", part.reference, part.package.label()),
            None => format!("{}: synthesized {}", part.reference, part.package.label()),
        })
        .collect();
    let lost: Vec<String> = missing.iter().filter(|(owner, _)| !stand_ins.iter().any(|part| part.reference == *owner)).map(|(owner, path)| format!("{owner}: {path}")).collect();
    let synthesized = match stand_ins.len() {
        0 => None,
        1 => Some("1 synthesized 3D part".to_owned()),
        count => Some(format!("{count} synthesized 3D parts")),
    };
    let not_found = match lost.len() {
        0 => None,
        1 => Some("1 3D model not found".to_owned()),
        count => Some(format!("{count} 3D models not found")),
    };
    lines.extend(lost);
    let title = [synthesized, not_found].into_iter().flatten().collect::<Vec<_>>().join(", ");
    (!title.is_empty()).then_some((title, lines))
}

impl State {
    pub fn toggle_synthesized_marks(&mut self) {
        self.viewer3d.mark_synthesized = !self.viewer3d.mark_synthesized;
    }

    pub(crate) fn panel_stand_in(&self, panel: &ModelsPanel) -> Option<&'static str> {
        let engine = self.engine.as_ref()?;
        let (path, board) = match &panel.document {
            Some(_) => (None, self.footprint_editor.board.as_ref()?),
            None => engine.design().board.as_ref().map(|(path, board)| (path.parent(), &**board))?,
        };
        let found = match &panel.document {
            Some(_) => board.footprints.first(),
            None => board.footprints.iter().find(|footprint| footprint.uuid == panel.footprint),
        };
        let mut footprint = Footprint::clone(found?);
        footprint.models = panel.models()?;
        let cache = self.model_resolution(path.unwrap_or(Path::new("")));
        synth::unresolved(board, &footprint, &cache?).map(|package| package.label())
    }

    fn model_resolution(&self, board_dir: &Path) -> Option<ModelCache> {
        let engine = self.engine.as_ref()?;
        Some(ModelCache::new(engine.project.as_ref(), board_dir).with_installed_libraries())
    }

    pub(crate) fn stand_in_note(&self, id: Kiid) -> Option<StandInNote> {
        let engine = self.engine.as_ref()?;
        let (path, board) = engine.design().board.as_ref()?;
        let footprint = board.footprints.iter().find(|footprint| footprint.uuid == id)?;
        let cache = self.model_resolution(path.parent().unwrap_or(Path::new("")))?;
        let package = synth::unresolved(board, footprint, &cache)?;
        let base_path = cache.footprint_library_path(footprint);
        let tried = footprint.models.iter().filter(|model| model.show && !model.filename.is_empty()).find_map(|model| cache.not_found(&model.filename, &base_path));
        Some(StandInNote { package: package.label(), tried })
    }
}

#[cfg(test)]
mod tests {
    use kelvin_render::model3d::synth::{Package, StandIn};

    use super::summary;

    #[test]
    fn the_pill_counts_synthesized_parts_apart_from_models_nothing_replaced() {
        let part = StandIn { footprint: 0, reference: "R1".into(), package: Package::PinHeader, file: "r.wrl".into() };
        let missing = vec![("R1".to_owned(), "a.step".to_owned()), ("H1".to_owned(), "b.step".to_owned())];
        let (title, lines) = summary(std::slice::from_ref(&part), &missing).expect("a pill");
        assert_eq!(title, "1 synthesized 3D part, 1 3D model not found");
        assert_eq!(lines, ["R1: synthesized pin header, not found: a.step", "H1: b.step"]);
        assert!(summary(&[], &[]).is_none());
    }
}
