// Port of KiCad 10.0.8 3d-viewer/3d_viewer/eda_3d_viewer_settings.cpp.

use serde_json::Value;
use crate::settings_struct;
use super::color4d::Color4d;
use super::params::{Param, ParamEnum};
use super::app_settings::AppSettingsBase;
use super::json_settings::{at_mut, erase, JsonSettings, SettingsLoc};
use crate::project::json;

settings_struct! {
    pub struct Eda3dViewerSettings {
        group base: AppSettingsBase = AppSettingsBase::new("3d_viewer"),
        param aui_show_layer_manager: bool = Param::new("aui.show_layer_manager", true),
        param aui_right_panel_width: i32 = Param::new("aui.right_panel_width", -1),
        param render_engine: i32 = ParamEnum::new("render.engine", 0, 0, 1),
        param render_grid_type: i32 = ParamEnum::new("render.grid_type", 0, 0, 4),
        param render_material_mode: i32 = ParamEnum::new("render.material_mode", 0, 0, 2),
        param render_opengl_aa_mode: i32 = ParamEnum::new("render.opengl_AA_mode", 3, 0, 3),
        param render_opengl_selection_color: Color4d = Param::new("render.opengl_selection_color", Color4d::new(0.0, 1.0, 0.0, 1.0)),
        param render_opengl_copper_thickness: bool = Param::new("render.opengl_copper_thickness", false),
        param render_opengl_show_model_bbox: bool = Param::new("render.opengl_show_model_bbox", false),
        param render_opengl_show_off_board_silk: bool = Param::new("render.opengl_show_off_board_silk", false),
        param render_opengl_highlight_on_rollover: bool = Param::new("render.opengl_highlight_on_rollover", true),
        param render_opengl_aa_disable_on_move: bool = Param::new("render.opengl_AA_disableOnMove", false),
        param render_opengl_thickness_disable_on_move: bool = Param::new("render.opengl_thickness_disableOnMove", false),
        param render_opengl_vias_disable_on_move: bool = Param::new("render.opengl_vias_disableOnMove", false),
        param render_opengl_holes_disable_on_move: bool = Param::new("render.opengl_holes_disableOnMove", false),
        param render_opengl_render_bbox_only_on_move: bool = Param::new("render.opengl_render_bbox_only_OnMove", false),
        param render_raytrace_anti_aliasing: bool = Param::new("render.raytrace_anti_aliasing", true),
        param render_raytrace_backfloor: bool = Param::new("render.raytrace_backfloor", false),
        param render_raytrace_post_processing: bool = Param::new("render.raytrace_post_processing", true),
        param render_raytrace_procedural_textures: bool = Param::new("render.raytrace_procedural_textures", true),
        param render_raytrace_reflections: bool = Param::new("render.raytrace_reflections", true),
        param render_raytrace_refractions: bool = Param::new("render.raytrace_refractions", true),
        param render_raytrace_shadows: bool = Param::new("render.raytrace_shadows", true),
        param render_raytrace_nrsamples_shadows: i32 = Param::new("render.raytrace_nrsamples_shadows", 3),
        param render_raytrace_nrsamples_reflections: i32 = Param::new("render.raytrace_nrsamples_reflections", 3),
        param render_raytrace_nrsamples_refractions: i32 = Param::new("render.raytrace_nrsamples_refractions", 4),
        param render_raytrace_recursivelevel_reflections: i32 = Param::new("render.raytrace_recursivelevel_reflections", 3),
        param render_raytrace_recursivelevel_refractions: i32 = Param::new("render.raytrace_recursivelevel_refractions", 2),
        param render_raytrace_spread_shadows: f32 = Param::new("render.raytrace_spread_shadows", 0.05f32),
        param render_raytrace_spread_reflections: f32 = Param::new("render.raytrace_spread_reflections", 0.025f32),
        param render_raytrace_spread_refractions: f32 = Param::new("render.raytrace_spread_refractions", 0.025f32),
        param render_raytrace_light_color_camera: Color4d = Param::new("render.raytrace_lightColorCamera", Color4d::new(0.2, 0.2, 0.2, 1.0)),
        param render_raytrace_light_color_top: Color4d = Param::new("render.raytrace_lightColorTop", Color4d::new(0.247, 0.247, 0.247, 1.0)),
        param render_raytrace_light_color_bottom: Color4d = Param::new("render.raytrace_lightColorBottom", Color4d::new(0.247, 0.247, 0.247, 1.0)),
        param render_raytrace_light_color: Vec<Color4d> = Param::new("render.raytrace_lightColor", vec![Color4d::new(0.168, 0.168, 0.168, 1.0); 8]),
        param render_raytrace_light_elevation: Vec<i32> = Param::new("render.raytrace_lightElevation", vec![67, 67, 67, 67, -67, -67, -67, -67]),
        param render_raytrace_light_azimuth: Vec<i32> = Param::new("render.raytrace_lightAzimuth", vec![45, 135, 225, 315, 45, 135, 225, 315]),
        param render_show_adhesive: bool = Param::new("render.show_adhesive", true),
        param render_show_navigator: bool = Param::new("render.show_navigator", true),
        param render_show_board_body: bool = Param::new("render.show_board_body", true),
        param render_show_plated_barrels: bool = Param::new("render.show_plated_barrels", true),
        param render_show_comments: bool = Param::new("render.show_comments", true),
        param render_show_drawings: bool = Param::new("render.show_drawings", true),
        param render_show_eco1: bool = Param::new("render.show_eco1", true),
        param render_show_eco2: bool = Param::new("render.show_eco2", true),
        param render_show_footprints_insert: bool = Param::new("render.show_footprints_insert", true),
        param render_show_footprints_normal: bool = Param::new("render.show_footprints_normal", true),
        param render_show_footprints_virtual: bool = Param::new("render.show_footprints_virtual", true),
        param render_show_footprints_not_in_posfile: bool = Param::new("render.show_footprints_not_in_posfile", true),
        param render_show_footprints_dnp: bool = Param::new("render.show_footprints_dnp", false),
        param render_show_silkscreen_top: bool = Param::new("render.show_silkscreen_top", true),
        param render_show_silkscreen_bottom: bool = Param::new("render.show_silkscreen_bottom", true),
        param render_show_soldermask_top: bool = Param::new("render.show_soldermask_top", true),
        param render_show_soldermask_bottom: bool = Param::new("render.show_soldermask_bottom", true),
        param render_show_solderpaste: bool = Param::new("render.show_solderpaste", true),
        param render_show_copper_top: bool = Param::new("render.show_copper_top", true),
        param render_show_copper_bottom: bool = Param::new("render.show_copper_bottom", true),
        param render_show_zones: bool = Param::new("render.show_zones", true),
        param render_show_fp_references: bool = Param::new("render.show_fp_references", true),
        param render_show_fp_values: bool = Param::new("render.show_fp_values", true),
        param render_show_fp_text: bool = Param::new("render.show_fp_text", true),
        param render_subtract_mask_from_silk: bool = Param::new("render.subtract_mask_from_silk", false),
        param render_clip_silk_on_via_annulus: bool = Param::new("render.clip_silk_on_via_annulus", false),
        param render_plated_and_bare_copper: bool = Param::new("render.plated_and_bare_copper", false),
        param render_use_board_editor_copper_colors: bool = Param::new("render.use_board_editor_copper_colors", false),
        param render_preview_show_board_body: bool = Param::new("render.preview_show_board_body", true),
        param camera_animation_enabled: bool = Param::new("camera.animation_enabled", true),
        param camera_moving_speed_multiplier: i32 = Param::new("camera.moving_speed_multiplier", 3),
        param camera_rotation_increment: f64 = Param::new("camera.rotation_increment", 10.0),
        param camera_projection_mode: i32 = Param::new("camera.projection_mode", 1),
        param export_image_width: i32 = Param::new("export_image.width", 0),
        param export_image_height: i32 = Param::new("export_image.height", 0),
        param export_image_x_resolution: f64 = Param::new("export_image.x_resolution", 300.0),
        param export_image_y_resolution: f64 = Param::new("export_image.y_resolution", 300.0),
        param export_image_size_units: i32 = Param::new("export_image.size_units", 0),
        param export_image_resolution_units: i32 = Param::new("export_image.resolution_units", 0),
        param export_image_lock_aspect_ratio: bool = Param::new("export_image.lock_aspect_ratio", true),
        param use_stackup_colors: bool = Param::new("use_stackup_colors", true),
        param current_layer_preset: String = Param::new("current_layer_preset", "legacy_preset_flag".to_string()),
        param render_show_user1: bool = Param::new("render.show_user1", false),
        param render_show_user2: bool = Param::new("render.show_user2", false),
        param render_show_user3: bool = Param::new("render.show_user3", false),
        param render_show_user4: bool = Param::new("render.show_user4", false),
        param render_show_user5: bool = Param::new("render.show_user5", false),
        param render_show_user6: bool = Param::new("render.show_user6", false),
        param render_show_user7: bool = Param::new("render.show_user7", false),
        param render_show_user8: bool = Param::new("render.show_user8", false),
        param render_show_user9: bool = Param::new("render.show_user9", false),
        param render_show_user10: bool = Param::new("render.show_user10", false),
        param render_show_user11: bool = Param::new("render.show_user11", false),
        param render_show_user12: bool = Param::new("render.show_user12", false),
        param render_show_user13: bool = Param::new("render.show_user13", false),
        param render_show_user14: bool = Param::new("render.show_user14", false),
        param render_show_user15: bool = Param::new("render.show_user15", false),
        param render_show_user16: bool = Param::new("render.show_user16", false),
        param render_show_user17: bool = Param::new("render.show_user17", false),
        param render_show_user18: bool = Param::new("render.show_user18", false),
        param render_show_user19: bool = Param::new("render.show_user19", false),
        param render_show_user20: bool = Param::new("render.show_user20", false),
        param render_show_user21: bool = Param::new("render.show_user21", false),
        param render_show_user22: bool = Param::new("render.show_user22", false),
        param render_show_user23: bool = Param::new("render.show_user23", false),
        param render_show_user24: bool = Param::new("render.show_user24", false),
        param render_show_user25: bool = Param::new("render.show_user25", false),
        param render_show_user26: bool = Param::new("render.show_user26", false),
        param render_show_user27: bool = Param::new("render.show_user27", false),
        param render_show_user28: bool = Param::new("render.show_user28", false),
        param render_show_user29: bool = Param::new("render.show_user29", false),
        param render_show_user30: bool = Param::new("render.show_user30", false),
        param render_show_user31: bool = Param::new("render.show_user31", false),
        param render_show_user32: bool = Param::new("render.show_user32", false),
        param render_show_user33: bool = Param::new("render.show_user33", false),
        param render_show_user34: bool = Param::new("render.show_user34", false),
        param render_show_user35: bool = Param::new("render.show_user35", false),
        param render_show_user36: bool = Param::new("render.show_user36", false),
        param render_show_user37: bool = Param::new("render.show_user37", false),
        param render_show_user38: bool = Param::new("render.show_user38", false),
        param render_show_user39: bool = Param::new("render.show_user39", false),
        param render_show_user40: bool = Param::new("render.show_user40", false),
        param render_show_user41: bool = Param::new("render.show_user41", false),
        param render_show_user42: bool = Param::new("render.show_user42", false),
        param render_show_user43: bool = Param::new("render.show_user43", false),
        param render_show_user44: bool = Param::new("render.show_user44", false),
        param render_show_user45: bool = Param::new("render.show_user45", false),
        param layer_presets: Value = Param::new("layer_presets", serde_json::json!([])),
    }
}

macro_rules! show_user {
    ($($field:ident),*) => {
        impl Eda3dViewerSettings {
            /// `m_Render.show_user`: the visibility of the 45 user layers.
            pub fn show_user(&self) -> [bool; 45] {
                [$(self.$field),*]
            }

            pub fn show_user_mut(&mut self) -> [&mut bool; 45] {
                [$(&mut self.$field),*]
            }
        }
    };
}

show_user!(render_show_user1, render_show_user2, render_show_user3, render_show_user4, render_show_user5, render_show_user6, render_show_user7, render_show_user8, render_show_user9, render_show_user10, render_show_user11, render_show_user12, render_show_user13, render_show_user14, render_show_user15, render_show_user16, render_show_user17, render_show_user18, render_show_user19, render_show_user20, render_show_user21, render_show_user22, render_show_user23, render_show_user24, render_show_user25, render_show_user26, render_show_user27, render_show_user28, render_show_user29, render_show_user30, render_show_user31, render_show_user32, render_show_user33, render_show_user34, render_show_user35, render_show_user36, render_show_user37, render_show_user38, render_show_user39, render_show_user40, render_show_user41, render_show_user42, render_show_user43, render_show_user44, render_show_user45);

pub const VIEWER_3D_SCHEMA_VERSION: i32 = 4;

pub fn new_eda_3d_viewer_settings() -> JsonSettings<Eda3dViewerSettings> {
    let mut settings = JsonSettings::new("3d_viewer", SettingsLoc::User, VIEWER_3D_SCHEMA_VERSION);
    settings.register_migration(0, 1, migrate_drop_colors);
    settings.register_migration(1, 2, migrate_opengl_copper_thickness);
    settings.register_migration(2, 3, migrate_split_layer_visibility);
    settings.register_migration(3, 4, migrate_preset_color_names);
    settings
}

fn migrate_drop_colors(internals: &mut Value) -> bool {
    erase(internals, "colors");
    true
}

fn migrate_opengl_copper_thickness(internals: &mut Value) -> bool {
    json::set(internals, "render.opengl_copper_thickness", Value::Bool(false));
    true
}

fn migrate_split_layer_visibility(internals: &mut Value) -> bool {
    let splits = [
        ("render.show_copper", &["render.show_copper_top", "render.show_copper_bottom"][..]),
        ("render.show_silkscreen", &["render.show_silkscreen_top", "render.show_silkscreen_bottom"][..]),
        ("render.show_soldermask", &["render.show_soldermask_top", "render.show_soldermask_bottom"][..]),
        ("render.show_comments", &["render.show_drawings"][..]),
        ("render.show_eco", &["render.show_eco1", "render.show_eco2"][..]),
    ];
    for (old, new) in splits {
        if let Some(shown) = json::at(internals, old).and_then(Value::as_bool) {
            for path in new {
                json::set(internals, path, Value::Bool(shown));
            }
        }
    }
    true
}

fn legacy_color_name(layer: i64) -> &'static str {
    match layer {
        142 => "fp_values",
        143 => "fp_references",
        130 => "fp_text",
        466 => "background_bottom",
        467 => "background_top",
        468 => "board",
        469 => "copper",
        470 => "copper_bottom",
        471 => "silkscreen_bottom",
        472 => "silkscreen_top",
        473 => "soldermask_bottom",
        474 => "soldermask_top",
        475 => "solderpaste",
        476 => "adhesive",
        477 => "user_comments",
        478 => "user_drawings",
        479 => "user_eco1",
        480 => "user_eco2",
        481 => "th_models",
        482 => "smd_models",
        483 => "virtual_models",
        484 => "non_pos_file_models",
        485 => "dnp_models",
        486 => "3d_navigator",
        487 => "bounding_boxes",
        488 => "off_board_silk",
        _ => "",
    }
}

fn migrate_preset_color_names(internals: &mut Value) -> bool {
    let Some(presets) = at_mut(internals, "layer_presets").and_then(Value::as_array_mut) else {
        return true;
    };
    for preset in presets.iter_mut() {
        if let Some(colors) = preset.get_mut("colors").and_then(Value::as_array_mut) {
            for color in colors.iter_mut() {
                if let Some(layer) = color.get("layer").and_then(Value::as_i64) {
                    color["layer"] = Value::String(legacy_color_name(layer).to_string());
                }
            }
        }
        if let Some(layers) = preset.get("layers").and_then(Value::as_array) {
            let mapped: Vec<Value> = layers.iter().filter_map(Value::as_i64).map(|layer| Value::String(legacy_color_name(layer).to_string())).collect();
            preset["layers"] = Value::Array(mapped);
        }
    }
    true
}
