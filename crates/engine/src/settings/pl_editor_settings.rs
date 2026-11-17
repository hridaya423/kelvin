// Port of KiCad 10.0.8 pagelayout_editor/pl_editor_settings.cpp.

use crate::settings_struct;
use super::params::{Param};
use super::app_settings::AppSettingsBase;

settings_struct! {
    pub struct PlEditorSettings {
        group base: AppSettingsBase = AppSettingsBase::new("pl_editor"),
        param properties_frame_width: i32 = Param::new("properties_frame_width", 150),
        param corner_origin: i32 = Param::new("corner_origin", 0),
        param black_background: bool = Param::new("black_background", false),
        param last_paper_size: String = Param::new("last_paper_size", "A3".to_string()),
        param last_custom_width: i32 = Param::new("last_custom_width", 17000),
        param last_custom_height: i32 = Param::new("last_custom_height", 11000),
        param last_was_portrait: bool = Param::new("last_was_portrait", false),
    }
}
