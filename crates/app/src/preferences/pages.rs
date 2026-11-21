// Port of KiCad 10.0.8 common/dialogs/panel_common_settings.cpp, common/dialogs/panel_mouse_settings.cpp, pcbnew/dialogs/panel_edit_options.cpp, eeschema/dialogs/panel_eeschema_display_options.cpp and eeschema/dialogs/panel_eeschema_editing_options.cpp, eeschema/dialogs/panel_sym_display_options.cpp and eeschema/dialogs/panel_sym_editing_options.cpp: the controls of the pages of Preferences, each with the setting that it reads and writes.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum File {
    Common,
    Pcbnew,
    Eeschema,
    SymbolEditor,
}

pub type Options = &'static [(i64, &'static str)];

pub enum Row {
    Group(&'static str),
    Check(&'static str, &'static str),
    Inverted(&'static str, &'static str),
    Flag(&'static str, &'static str, i64),
    Pick(&'static str, &'static str, Options),
    Number { label: &'static str, path: &'static str, unit: &'static str, scale: f64, whole: bool },
    Text(&'static str, &'static str),
}

pub struct Page {
    pub group: &'static str,
    pub title: &'static str,
    pub file: File,
    pub rows: &'static [Row],
}

const fn whole(label: &'static str, path: &'static str, unit: &'static str) -> Row {
    Row::Number { label, path, unit, scale: 1.0, whole: true }
}

const fn real(label: &'static str, path: &'static str, unit: &'static str, scale: f64) -> Row {
    Row::Number { label, path, unit, scale, whole: false }
}

const MODIFIERS: Options = &[(0, "None"), (307, "Alt"), (308, "Ctrl"), (306, "Shift")];
const ARC_EDIT: Options = &[(0, "Keep center, adjust radius"), (1, "Keep endpoints or direction of starting point"), (2, "Keep center and radius, adjust endpoints")];
const MAGNETIC: Options = &[(0, "Never"), (1, "When routing tracks"), (2, "Always")];
const DRAG_ACTION: Options = &[(2, "Pan"), (1, "Zoom"), (3, "None")];
const THEMES: Options = &[(0, "Light"), (1, "Dark"), (2, "Automatic")];

static COMMON: [Row; 31] = [
    Row::Group("Rendering Engine"),
    Row::Pick("Rendering engine", "graphics.canvas_type", &[(1, "Accelerated Graphics"), (2, "Fallback Graphics")]),
    Row::Pick("Antialiasing", "graphics.antialiasing_mode", &[(0, "No Antialiasing"), (1, "Fast Antialiasing"), (2, "High Quality Antialiasing")]),
    Row::Group("Helper Applications"),
    Row::Text("Text editor", "system.text_editor"),
    Row::Text("File manager", "system.file_explorer"),
    Row::Check("System default PDF viewer", "system.use_system_pdf_viewer"),
    Row::Text("Other", "system.pdf_viewer_name"),
    Row::Group("User Interface"),
    Row::Check("Show icons in menus", "appearance.use_icons_in_menus"),
    Row::Check("Show scrollbars in editors", "appearance.show_scrollbars"),
    Row::Check("Focus follows mouse between schematic and PCB editors", "input.focus_follow_sch_pcb"),
    Row::Check("Show popup indicator when toggling settings with hotkeys", "input.hotkey_feedback"),
    Row::Check("Use alternating row colors in tables", "appearance.grid_striping"),
    Row::Inverted("Disable custom cursors", "appearance.use_custom_cursors"),
    Row::Pick("Icon theme", "appearance.icon_theme", THEMES),
    Row::Pick("Toolbar icon size", "appearance.toolbar_icon_size", &[(16, "Small"), (24, "Normal"), (32, "Large")]),
    real("Canvas scale", "appearance.zoom_correction_factor", "", 1.0),
    real("High-contrast mode dimming factor", "appearance.hicontrast_dimming_factor", "", 1.0),
    Row::Pick("App theme", "appearance.app_theme", THEMES),
    Row::Group("Editing"),
    Row::Check("Warp mouse to anchor of moved object", "input.warp_mouse_on_move"),
    Row::Check("First hotkey selects tool", "input.immediate_actions"),
    Row::Group("Session"),
    Row::Check("Remember open files for next project launch", "session.remember_open_files"),
    whole("File history size", "system.file_history_size", ""),
    Row::Group("Project Backup"),
    Row::Check("Automatically backup projects", "auto_backup.enabled"),
    Row::Pick("Format", "auto_backup.format", &[(0, "Incremental"), (1, "Zip archive")]),
    Row::Pick("Location", "auto_backup.location", &[(0, "Project directory"), (1, "User data directory")]),
    real("Maximum total backup size", "auto_backup.limit_total_size", "MB", 1.0 / 1_048_576.0),
];

static MOUSE: [Row; 19] = [
    Row::Group("Pan and Zoom"),
    Row::Check("Center and warp cursor on zoom", "input.center_on_zoom"),
    Row::Check("Automatically pan while moving object", "input.auto_pan"),
    Row::Check("Use zoom acceleration", "input.zoom_acceleration"),
    Row::Check("Automatic", "input.zoom_speed_auto"),
    whole("Zoom speed", "input.zoom_speed", ""),
    whole("Auto pan speed", "input.auto_pan_acceleration", ""),
    Row::Group("Drag Gestures"),
    Row::Pick("Left button drag", "input.mouse_left", &[(0, "Draw selection rectangle"), (-1, "Drag selected objects; otherwise draw selection rectangle"), (-2, "Drag any object (selected or not)")]),
    Row::Pick("Middle button drag", "input.mouse_middle", DRAG_ACTION),
    Row::Pick("Right button drag", "input.mouse_right", DRAG_ACTION),
    Row::Pick("Pan on mouse movement with key", "input.motion_pan_modifier", MODIFIERS),
    Row::Group("Scroll Gestures"),
    Row::Pick("Zoom", "input.scroll_modifier_zoom", MODIFIERS),
    Row::Check("Reverse zoom", "input.reverse_scroll_zoom"),
    Row::Pick("Pan up/down", "input.scroll_modifier_pan_v", MODIFIERS),
    Row::Pick("Pan left/right", "input.scroll_modifier_pan_h", MODIFIERS),
    Row::Check("Reverse pan left/right", "input.reverse_scroll_pan_h"),
    Row::Check("Pan left/right with horizontal movement", "input.horizontal_pan"),
];

static PCB_EDITING: [Row; 22] = [
    Row::Group("Editing Options"),
    Row::Flag("Constrain actions to H, V, 45 degrees", "editing.pcb_angle_snap_mode", 1),
    real("Step for rotate commands", "editing.rotation_angle", "deg", 0.1),
    Row::Pick("Arc editing mode", "editing.arc_edit_mode", ARC_EDIT),
    Row::Pick("Track mouse-drag mode", "editing.track_drag_action", &[(0, "Move"), (1, "Drag (45 degree mode)"), (2, "Drag (free angle)")]),
    Row::Pick("Flip board items", "editing.flip_left_right", &[(1, "Left/right"), (0, "Top/bottom")]),
    Row::Check("Allow free pads", "editing.allow_free_pads"),
    Row::Group("Left Click Mouse Commands"),
    Row::Check("Ctrl: Highlight net (for pads/tracks)", "editing.ctrl_click_highlight"),
    Row::Group("Magnetic Points"),
    Row::Pick("Snap to pads", "editing.magnetic_pads", MAGNETIC),
    Row::Pick("Snap to tracks and vias", "editing.magnetic_tracks", MAGNETIC),
    Row::Pick("Snap to graphics", "editing.magnetic_graphics", &[(1, "Always"), (0, "Never")]),
    Row::Group("Ratsnest"),
    Row::Check("Show ratsnest with curved lines", "pcb_display.ratsnest_curved"),
    real("Ratsnest line thickness", "pcb_display.ratsnest_thickness", "px", 1.0),
    Row::Group("Miscellaneous"),
    Row::Check("<ESC> clears net highlighting", "editing.esc_clears_net_highlight"),
    Row::Check("Show page limits", "pcb_display.show_page_borders"),
    Row::Check("Show courtyard collisions when moving/dragging", "editing.show_courtyard_collisions"),
    Row::Check("Automatically refill zones", "editing.auto_fill_zones"),
    Row::Check("Keep KiCad layer names when importing", "import.keep_kicad_layer_names"),
];

static SCH_DISPLAY: [Row; 28] = [
    Row::Group("Cross-probing"),
    Row::Check("Select/highlight objects corresponding to PCB selection", "cross_probing.on_selection"),
    Row::Check("Center view on cross-probed items", "cross_probing.center_on_items"),
    Row::Check("Zoom to fit cross-probed items", "cross_probing.zoom_to_fit"),
    Row::Check("Highlight cross-probed nets", "cross_probing.auto_highlight"),
    Row::Check("Flash cross-probed selection", "cross_probing.flash_selection"),
    Row::Group("Appearance"),
    Row::Text("Default font", "appearance.default_font"),
    Row::Check("Show hidden pins", "appearance.show_hidden_pins"),
    Row::Check("Show hidden fields", "appearance.show_hidden_fields"),
    Row::Check("Show directive labels", "appearance.show_directive_labels"),
    Row::Check("Show ERC errors", "appearance.show_erc_errors"),
    Row::Check("Show ERC warnings", "appearance.show_erc_warnings"),
    Row::Check("Show ERC exclusions", "appearance.show_erc_exclusions"),
    Row::Check("Mark items which are excluded from simulation", "appearance.mark_sim_exclusions"),
    Row::Check("Show OP voltages", "appearance.show_op_voltages"),
    Row::Check("Show OP currents", "appearance.show_op_currents"),
    Row::Check("Show pin alternate mode indicator icons", "appearance.show_pin_alt_icons"),
    Row::Check("Show page limits", "appearance.show_page_limits"),
    Row::Group("Selection & Highlighting"),
    Row::Check("Draw selected child items", "selection.draw_selected_children"),
    Row::Check("Fill selected shapes", "selection.fill_shapes"),
    whole("Selection thickness", "selection.thickness", "px"),
    whole("Net collision marker width", "selection.drag_net_collision_width", "px"),
    whole("Highlight thickness", "selection.highlight_thickness", "px"),
    Row::Check("Highlight netclass colors", "selection.highlight_netclass_colors"),
    whole("Color highlight thickness", "selection.highlight_netclass_colors_thickness", "px"),
    real("Color highlight opacity", "selection.highlight_netclass_colors_alpha", "%", 100.0),
];

static SCH_EDITING: [Row; 21] = [
    Row::Group("Editing"),
    Row::Pick("Line drawing mode", "drawing.line_mode", &[(0, "Free Angle"), (1, "90 deg Angle"), (2, "45 deg Angle")]),
    Row::Pick("Arc editing mode", "editing.arc_edit_mode", ARC_EDIT),
    Row::Check("Mouse drag performs Drag (G) operation", "input.drag_is_move"),
    Row::Check("Automatically start wires on unconnected pins", "drawing.auto_start_wires"),
    Row::Check("<ESC> clears net highlighting", "input.esc_clears_net_highlight"),
    Row::Check("Automatically annotate symbols", "annotation.automatic"),
    Row::Check("Allow unconstrained pin swaps", "input.allow_unconstrained_pin_swaps"),
    Row::Group("Defaults for New Objects"),
    Row::Pick("Power Symbols", "drawing.new_power_symbols", &[(0, "Default"), (1, "Global"), (2, "Local")]),
    Row::Group("Symbol Field Automatic Placement"),
    Row::Check("Automatically place symbol fields", "autoplace_fields.enable"),
    Row::Check("Allow field autoplace to change justification", "autoplace_fields.allow_rejustify"),
    Row::Check("Always align autoplaced fields to the 50 mil grid", "autoplace_fields.align_to_grid"),
    Row::Group("Repeated Items"),
    whole("Horizontal pitch", "drawing.default_repeat_offset_x", "mils"),
    whole("Vertical pitch", "drawing.default_repeat_offset_y", "mils"),
    whole("Label increment", "drawing.repeat_label_increment", ""),
    Row::Group("Symbol Chooser"),
    Row::Check("Show footprint previews in Symbol Chooser", "appearance.footprint_preview"),
    Row::Check("Never show Rescue Symbols tool", "system.never_show_rescue_dialog"),
];

static SYM_DISPLAY: [Row; 5] = [
    Row::Group("Appearance"),
    Row::Check("Show hidden pins", "show_hidden_lib_pins"),
    Row::Check("Show hidden fields", "show_hidden_lib_fields"),
    Row::Check("Show pin electrical type", "show_pin_electrical_type"),
    Row::Check("Show pin alternate mode indicator icons", "show_pin_alt_icons"),
];

static SYM_EDITING: [Row; 11] = [
    Row::Group("Defaults for New Objects"),
    whole("Default line width", "defaults.line_width", "mils"),
    whole("Default text size", "defaults.text_size", "mils"),
    whole("Default pin length", "defaults.pin_length", "mils"),
    whole("Default pin name size", "defaults.pin_name_size", "mils"),
    whole("Default pin number size", "defaults.pin_num_size", "mils"),
    Row::Group("Repeated Items"),
    whole("Pin pitch", "repeat.pin_step", "mils"),
    whole("Label increment", "repeat.label_delta", ""),
    Row::Group("Editing"),
    Row::Check("Drag pins along with edges of rectangle", "drag_pins_along_with_edges"),
];

pub static PAGES: [Page; 7] = [
    Page { group: "Common", title: "Common", file: File::Common, rows: &COMMON },
    Page { group: "Common", title: "Mouse and Touchpad", file: File::Common, rows: &MOUSE },
    Page { group: "PCB Editor", title: "Editing Options", file: File::Pcbnew, rows: &PCB_EDITING },
    Page { group: "Schematic Editor", title: "Display Options", file: File::Eeschema, rows: &SCH_DISPLAY },
    Page { group: "Schematic Editor", title: "Editing Options", file: File::Eeschema, rows: &SCH_EDITING },
    Page { group: "Symbol Editor", title: "Display Options", file: File::SymbolEditor, rows: &SYM_DISPLAY },
    Page { group: "Symbol Editor", title: "Editing Options", file: File::SymbolEditor, rows: &SYM_EDITING },
];

impl Row {
    pub fn label(&self) -> Option<&'static str> {
        match self {
            Row::Group(_) => None,
            Row::Check(label, _) | Row::Inverted(label, _) | Row::Flag(label, _, _) | Row::Pick(label, _, _) | Row::Text(label, _) => Some(label),
            Row::Number { label, .. } => Some(label),
        }
    }
}
