use crate::project::Project;
use crate::project::embedded_sheet::embedded_sheet_path;

use super::design::Design;

pub(super) fn sync_embedded_sheets(design: &Design, project: &mut Project) {
    project.board_embedded_sheets = embedded_sheet_path(&project.file.board_drawing_sheet_file(), |name| {
        design.board.as_ref()?.1.embedded_files.get(name).map(|file| (file.data_hash.clone(), file.compressed_encoded_data.clone()))
    })
    .into_iter()
    .collect();
    project.schematic_embedded_sheets = embedded_sheet_path(&project.file.schematic_drawing_sheet_file(), |name| {
        design.schematic.as_ref()?.embedded_files.0.get(name).map(|file| (file.data_hash.clone(), file.compressed_encoded_data.clone()))
    })
    .into_iter()
    .collect();
}
