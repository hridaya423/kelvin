#[path = "../drawing_sheet_editor/mod.rs"]
pub(crate) mod drawing_sheet_editor;
mod export;
pub(crate) mod board_files;
mod background_jobs;
mod board_outputs;
pub mod job_specs;
pub mod scene_dir;
mod netlist;
mod fab_board;
mod export_3d;
mod export_studio;
mod bom;
mod import;
mod import_board;
mod job_run;
mod plot;
mod plot_board;
mod print_board;
mod print_sch;
mod agent;
mod attach;
pub(crate) mod checks;
pub(crate) mod chrome;
#[path = "../gerbview/mod.rs"]
pub(crate) mod gerbview;
mod api_actions;
mod api_host;
#[cfg(test)]
pub(crate) use api_host::ONE_API_SERVER_AT_A_TIME;
mod groups;
mod auto_repeat;
mod console;
mod console_syntax;
mod find_bar;
mod zone_fill;
pub mod ghost_diff;
pub mod agentbar;
mod number_step;
mod states_scene;
mod reorderable;
mod repeat;
#[path = "../footprint_editor/mod.rs"]
mod footprint_editor;
#[path = "../symbol_editor/mod.rs"]
mod symbol_editor;
mod hierarchy;
mod net_inspector;
mod search_pane;
mod net_navigator;
mod sch_highlight;
mod edit_tail;
mod engine_away;
pub(crate) mod words;
pub(crate) mod workspace;
pub use engine_away::{holds, holds_input};
mod history;
mod hud;
pub(crate) mod icons;
pub(crate) mod inspector;
pub mod keymap;
mod bell;
pub(crate) mod classified;
pub mod leaving;
pub(crate) mod layers_panel;
#[cfg(test)]
mod frame_blocking_tests;
#[cfg(test)]
mod surface_tests;
#[cfg(test)]
mod surprise_tests;
#[cfg(test)]
mod frame_guard_tests;
#[cfg(test)]
mod export_frame_tests;
#[cfg(test)]
mod contrast_tests;
#[cfg(test)]
mod dialog_tests;
#[cfg(test)]
#[cfg(test)]
mod page_settings_tests;
#[cfg(all(test, windows))]
pub(crate) mod send_input;
#[cfg(all(test, windows))]
mod shell_interactive_tests;
#[cfg(test)]
mod view_control_tests;
#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod keyboard_tests;
#[cfg(test)]
mod stack_tests;
#[cfg(test)]
mod manager_tests;
#[cfg(test)]
pub(crate) mod test_keys;
#[cfg(test)]
mod track_via_tests;
#[cfg(test)]
mod zone_properties_tests;
#[cfg(test)]
mod editing_options_tests;
#[cfg(test)]
mod symbol_keys_tests;
#[cfg(test)]
mod symbol_menu_tests;
#[cfg(test)]
mod stackup_tests;
#[cfg(test)]
mod tool_events_tests;
#[cfg(test)]
mod sim_model_tests;
#[cfg(test)]
mod simulator_tests;
#[cfg(test)]
mod assign_tests;
#[cfg(test)]
mod update_pcb_tests;
#[cfg(test)]
mod footprint_viewer_tests;
mod symbol_viewer_tests;
pub mod model;
mod first_picture;
pub mod open;
pub(crate) mod palette;
mod pcb;
mod ratsnest;
mod probe;
mod sync_selection;
mod saving;
mod kiway;
mod view_events;
#[cfg(test)]
mod settings_events_tests;
#[cfg(test)]
mod view_events_tests;
#[cfg(test)]
mod click_tests;
#[cfg(test)]
mod palette_rank_tests;
#[cfg(test)]
mod right_drag_tests;
#[cfg(test)]
mod first_picture_tests;
#[cfg(test)]
mod chrome_feel_tests;
#[cfg(test)]
mod mouse_drag_tests;
#[cfg(test)]
mod kiway_tests;
#[cfg(test)]
mod sync_selection_tests;
mod props;
pub(crate) mod chooser;
pub(crate) mod library_load;
mod chooser_columns;
mod chooser_online;
#[cfg(test)]
mod chooser_online_tests;
mod append_board;
mod board_save;
mod project_less_save;
#[cfg(test)]
mod project_less_save_tests;
#[cfg(test)]
mod board_save_tests;
mod autoplace;
mod vertex_pane;
mod kicad_action;
mod repair_board;
mod clipboard;
mod sheet_image;
mod import_sheet;
#[cfg(test)]
mod find_board_tests;
#[cfg(test)]
mod focus_tests;
mod status_flash;
#[cfg(test)]
mod import_board_tests;
#[cfg(test)]
mod clipboard_tests;
#[cfg(test)]
mod footprint_text_table_tests;
#[cfg(test)]
mod footprint_library_tests;
#[cfg(test)]
mod pad_table_tests;
#[cfg(test)]
mod fp_fields_tests;
#[cfg(test)]
mod drill_origin_tests;
#[cfg(test)]
mod unconnected_tests;
#[cfg(test)]
mod inline_drag_tests;
#[cfg(test)]
mod tuning_move_tests;
#[cfg(test)]
mod move_variants_tests;
#[cfg(test)]
mod delete_tool_tests;
#[cfg(test)]
mod append_board_tests;
#[cfg(test)]
#[cfg(test)]
mod autoplace_tests;
#[cfg(test)]
mod kicad_action_tests;
#[cfg(test)]
mod navlib_command_tests;
#[cfg(test)]
mod footprint_menu_tests;
#[cfg(test)]
mod board_toolbar_tests;
#[cfg(test)]
mod toolbar_strip_tests;
#[cfg(test)]
mod sheet_toolbar_tests;
#[cfg(test)]
mod footprint_toolbar_tests;
mod footprint_wizard_tests;
mod board_group_tests;
mod repair_board_tests;
#[cfg(test)]
mod route_sizes_tests;
#[cfg(test)]
mod track_layer_tests;
#[cfg(test)]
mod placed_item_tests;
#[cfg(test)]
mod footprint_clipboard_tests;
#[cfg(test)]
mod footprint_draw_tests;
#[cfg(test)]
mod models_panel_tests;
#[cfg(test)]
mod fields_table_tests;
#[cfg(test)]
mod field_properties_tests;
#[cfg(test)]
mod bus_migration_tests;
#[cfg(test)]
mod bus_migration_view_tests;
#[cfg(test)]
mod footprint_iterate_tests;
#[cfg(test)]
mod pin_alternates_tests;
#[cfg(test)]
mod update_from_pcb_tests;
#[cfg(test)]
mod symbol_properties_tests;
#[cfg(test)]
mod sch_edit_text_tests;
#[cfg(test)]
mod layer_switch_tests;
#[cfg(test)]
mod layer_presets_tests;
#[cfg(test)]
mod switcher3d_tests;
#[cfg(test)]
mod net_highlight_tests;
#[cfg(test)]
mod layer_view_tests;
#[cfg(test)]
mod net_color_tests;
#[cfg(test)]
mod net_inspector_tests;
#[cfg(test)]
mod search_pane_tests;
#[cfg(test)]
mod net_navigator_tests;
#[cfg(test)]
mod sch_highlight_tests;
#[cfg(test)]
mod drag_setting_tests;
#[cfg(test)]
mod sch_display_flag_tests;
#[cfg(test)]
mod sheet_zoom_tests;
#[cfg(test)]
mod view_action_tests;
#[cfg(test)]
mod select_actions_tests;
#[cfg(test)]
mod edit_key_tests;
#[cfg(test)]
mod kicad_menu_source;
mod datasheet;
mod library_open;
mod web_help;
mod language;
mod plugin_directory;
pub(crate) mod plugin_runner;
mod plugins;
#[cfg(test)]
mod board_display_tests;
#[cfg(test)]
mod board_rebuild_tests;
#[cfg(test)]
mod edit_counts_tests;
#[cfg(test)]
mod pick_pin_tests;
#[cfg(test)]
mod shown_board_tests;
#[cfg(test)]
mod edit_tail_tests;
#[cfg(test)]
mod engine_away_tests;
#[cfg(test)]
mod cross_probing_tests;
mod cross_flash;
#[cfg(test)]
mod dialog_origin_tests;
#[cfg(test)]
mod cross_flash_tests;
#[cfg(test)]
mod footprint_to_board_tests;
#[cfg(test)]
mod plot_tests;
#[cfg(test)]
pub(crate) mod plot_board_tests;
#[cfg(test)]
mod output_actions_tests;
#[cfg(test)]
mod language_tests;
#[cfg(test)]
mod menu_reach_tests;
#[cfg(test)]
mod netlist_tests;
#[cfg(test)]
mod footprint_properties_tests;
#[cfg(test)]
mod route_drag_tests;
#[cfg(test)]
mod courtyard_tests;
#[cfg(test)]
mod footprint_chooser_tests;
#[cfg(test)]
mod chooser_search_tests;
#[cfg(test)]
mod find_things_tests;
#[cfg(test)]
mod audit_fix_tests;
#[cfg(test)]
mod tools_answer_tests;
#[cfg(test)]
mod chooser_columns_tests;
#[cfg(test)]
mod route_autoroute_tests;
pub(crate) mod design_blocks;
mod board_strip;
pub(crate) mod toolbar_config;
mod board_display;
pub mod origin;
mod sheet_pin;
mod sheet_sync;
#[cfg(test)]
mod sheet_sync_tests;
#[cfg(test)]
mod zone_fill_tests;
#[cfg(test)]
mod save_beside_tests;
mod sheet_strip;
pub(crate) mod view_strip;
pub(crate) mod confirm;
mod confirm_html;
#[cfg(test)]
pub(crate) mod gap_list;
#[cfg(test)]
pub(crate) mod kicad_source;
mod sheets;
mod stage;
mod toasts;
pub(crate) mod tools;
#[path = "../viewer3d/mod.rs"]
pub(crate) mod viewer3d;

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Instant;

use kelvin_app::canvas::{Canvas, FIT_MARGIN};
use kelvin_engine::core::{Call, Diff, DocId, Engine};
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::settings::app_settings::default_grid_size_list;
use kelvin_engine::settings::color4d::Color4d;
use kelvin_engine::threads::drop_later;
use kelvin_engine::settings::common_settings::{CommonSettings, new_common_settings};
use kelvin_engine::settings::eeschema_settings::{EeschemaSettings, new_eeschema_settings};
use kelvin_engine::settings::footprint_editor_settings::{FootprintEditorSettings, new_footprint_editor_settings};
use kelvin_engine::settings::pl_editor_settings::{PlEditorSettings, new_pl_editor_settings};
use kelvin_engine::settings::gerbview_settings::new_gerbview_settings;
use kelvin_engine::settings::pcbnew_settings::{PcbnewSettings, new_pcbnew_settings};
use kelvin_engine::settings::symbol_editor_settings::{SymbolEditorSettings, new_symbol_editor_settings};
use kelvin_render::Scene;
use kelvin_render::pcb::{ViewOptions, Visibility};
use rune::{Color, Cursor, Cx, El, HelpLook, Icon, KeyEvent, LiveText, Shadow, TextEdit, Tx, Waker, col, color, el, icon, row, text};
use serde_json::json;

pub use model::LayerId;
pub use stage::canvases;
pub use viewer3d::Viewer3dGpu;
pub use viewer3d::preview::slot as footprint_3d_slot;

use classified::{Class, classified};
use keymap::{Action, Keymap, Preset};
use model::{Document, Units, length};
use open::{Look, Opened, Opening};
use pcb::{Connected, Pcb, Rebuild, spawn_connectivity, spawn_rebuild, visible_layers};
use sheets::Sheets;
use toasts::Toast;

use crate::theme::schematic::sheet_colors;
use crate::theme::{LayerPalette, Theme, motion, radius, space, text as ty};

pub const BOARD: usize = 0;
pub const SHEET: usize = 1;
pub const GERBER: usize = 2;
pub const FOOTPRINT: usize = 3;
pub const SYMBOL: usize = 4;
pub const PREVIEW: usize = 5;
pub const PREVIEW_FOOTPRINT: usize = 6;
const HEADLESS_OPEN_AT: f64 = 0.3;
const COVER_PICTURE_SECONDS: f64 = 1.0;
const HEADLESS_REBUILD_WAIT: f64 = 0.5;
const SCHEMATIC_GRID: usize = 1;
const BOARD_GRID: usize = 15;
const POINTS_PER_INCH: f64 = 96.0;
const DEFAULT_VIEWPORT: [f64; 2] = [1280.0, 772.0];
const MARKER_REACH_NM: i32 = 2_540_000;
const SCH_IU_NM: i32 = 100;

pub static STARTED: OnceLock<Instant> = OnceLock::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum View {
    Board,
    Schematic,
    Gerber,
    Board3d,
    Footprint,
    Symbol,
}

impl View {
    pub fn name(self) -> &'static str {
        match self {
            View::Board => "board",
            View::Schematic => "schematic",
            View::Gerber => "Gerber",
            View::Board3d => "3D",
            View::Footprint => "footprint",
            View::Symbol => "symbol",
        }
    }

    fn canvas(self) -> usize {
        match self {
            View::Board | View::Board3d => BOARD,
            View::Schematic => SHEET,
            View::Gerber => GERBER,
            View::Footprint => FOOTPRINT,
            View::Symbol => SYMBOL,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum List {
    Layers,
    Checks,
    Sheets,
    Palette,
    Setup,
    Recent,
    Templates,
    Files,
    Gerbers,
    RuleEditor,
    Footprints,
    Symbols,
}

classified! {
pub struct Ui {
    Tab pub view: View,
    Window pub panels: bool,
    Window pub layers_open: bool,
    Window pub inspector_open: bool,
    Window pub inspector_rows: usize,
    Window pub library_tree_open: bool,
    Window pub focus_properties: bool,
    Window pub checks_open: bool,
    Window pub hierarchy_open: bool,
    Tab pub hierarchy_collapsed: HashSet<String>,
    Window pub technical_open: bool,
    Carried pub palette_open: bool,
    Window pub query: TextEdit,
    Window pub palette_index: usize,
    Tab pub hover: Option<(List, usize)>,
    Window pub layer_colors: LayerPalette,
    Window pub user_theme: Option<layers_panel::colors::Theme>,
    Window pub user_theme_file: String,
    Window pub theme_files: Vec<layers_panel::colors::ThemeFile>,
    Window pub footprint_theme: Option<layers_panel::colors::Theme>,
    Window pub layer_picker: Option<Box<inspector::color::Picker>>,
    Tab pub selected_violation: Option<u32>,
    Window pub toasts: Vec<Toast>,
    Window pub next_toast: u64,
    Window pub now: f64,
    Window pub status_flash: Option<(status_flash::Field, f64)>,
    Tab pub marquee: Option<[f32; 4]>,
    Window pub by_key: bool,
    Window pub control_states: bool,
    Window pub pointer: Option<[f32; 2]>,
    Window pub pointer_held: Option<[f32; 2]>,
    Window pub pointer_window: Option<[f32; 2]>,
    Window pub bounding_boxes: bool,
    Window pub advanced: kelvin_engine::project::advanced_config::AdvancedConfig,
    Window pub grids: [Vec<i64>; 3],
    Window pub grid: [usize; 3],
    Tab pub inspect: inspector::Draft,
    Window pub common: Box<CommonSettings>,
    Window pub toolbars: Box<toolbar_config::Toolbars>,
    Window pub eeschema: Box<EeschemaSettings>,
    Window pub move_keeps_wires: bool,
    Window pub pcbnew: Box<PcbnewSettings>,
    Window pub symbol_editor: Box<SymbolEditorSettings>,
    Window pub footprint_editor: Box<FootprintEditorSettings>,
    Window pub pl_editor: Box<PlEditorSettings>,
}
}

classified! {
pub struct State {
    Window pub theme: Theme,
    Handed pub ui: Ui,
    Window pub keymap: Keymap,
    Tab pub doc: Document,
    Tab doc_board: Option<std::sync::Arc<kelvin_engine::pcb::board::Board>>,
    Tab net_classes: Option<model::NetClassCache>,
    Tab pub engine: Option<Engine>,
    Tab pub engine_nonce: u64,
    Tab pub sheets: Option<Sheets>,
    Tab pub net_navigator: Option<Box<net_navigator::NetNavigator>>,
    Tab pub net_inspector: Option<Box<net_inspector::NetInspector>>,
    Tab pub search_pane: Option<Box<search_pane::SearchPane>>,
    Tab pub pcb: Option<Box<Pcb>>,
    Tab pub canvases: Vec<Canvas>,
    Tab pub opening: Opening,
    Tab pub selected: std::sync::Arc<HashSet<Kiid>>,
    Tab pub selection_order: Vec<Kiid>,
    Tab pub net: Option<i32>,
    Tab pub also_nets: Vec<i32>,
    Tab pub last_net: Option<i32>,
    Tab pub current_net: Option<i32>,
    Tab pub net_filter: rune::TextEdit,
    Tab probe_other: bool,
    Tab cross_flash: Option<cross_flash::CrossFlash>,
    Tab pub cursor: LiveText,
    Tab pub zoom: LiveText,
    Carried pub agents: Box<attach::Agents>,
    Tab pub checks: checks::Checks,
    Window pub api: Option<Box<api_host::ApiHost>>,
    Tab pub api_staged_shown: bool,
    Tab pub autoplace_run: Option<autoplace::Running>,
    Tab pub vertex_pane: Option<Box<vertex_pane::VertexPane>>,
    Tab pub tools: tools::Tools,
    Tab pub calculator: Option<Box<crate::calculator::Calculator>>,
    Tab pub report: Option<crate::report_dialog::Report>,
    Tab connecting: Option<Receiver<Connected>>,
    Tab rebuilding: Option<(Receiver<(Pcb, Scene)>, f64)>,
    Tab board_waiting: Option<BoardChange>,
    Tab board_view_replay: bool,
    Tab edit_tail: Option<edit_tail::EditTail>,
    Tab away: Option<engine_away::Away>,
    Tab next_step: Option<engine_away::Then>,
    Tab returned: Option<Box<engine_away::Prepared>>,
    Tab pub(crate) defer_refresh: bool,
    Tab net_colors: Option<Box<board_display::NetColors>>,
    Tab saving: Option<saving::Saving>,
    Tab after_backup: Option<saving::Deferred>,
    Tab library_load: Option<library_load::LibraryLoad>,
    Tab parts_job: Option<chooser_online::PartsJob>,
    Handed pub waker: Option<Waker>,
    Handed pub(crate) leaving: leaving::Leaving,
    Window pub(crate) updates: crate::update_notice::Updates,
    Window pub navlib: crate::navlib::Navlib,
    Window adapter: u64,
    Window presses_seen: u64,
    Window pub background_jobs: kelvin_engine::background_jobs::BackgroundJobsMonitor,
    Tab pub background_list: bool,
    Tab pending: Option<PathBuf>,
    Tab clipboard: Option<clipboard::Clip>,
    Tab pub pointer_warp: Option<[f32; 2]>,
    Tab paste_special: Option<(String, Option<String>)>,
    Tab append_board_requested: bool,
    Tab pub(crate) migrate_3d_file_requested: bool,
    Tab datasheet_choice: Option<std::path::PathBuf>,
    Tab save_board_requested: Option<bool>,
    Tab keep_view: Option<View>,
    Tab first_frame: bool,
    Tab loads_wait: bool,
    Tab cover_picture: Option<(first_picture::Shown, f64)>,
    Tab timed: bool,
    Carried pub palette: palette::Session,
    Window pub translations: kelvin_engine::i18n::Translations,
    Tab pub plugins: plugin_runner::Plugins,
    Tab native: plugins::Native,
    Tab pub appearance: layers_panel::Appearance,
    Tab pub setup: Option<Box<crate::setup::Dialog>>,
    Carried pub manager: Box<crate::project_manager::Manager>,
    Tab pub gerbview: Box<gerbview::Gerbview>,
    Tab pub footprint_editor: Box<footprint_editor::FootprintEditor>,
    Tab pub symbol_editor: Box<symbol_editor::SymbolEditor>,
    Tab pub chooser: Option<chooser::Chooser>,
    Tab pub design_blocks: Option<Box<design_blocks::Panel>>,
    Tab pub sheet_pin: Option<sheet_pin::Prompt>,
    Tab pub confirm: confirm::Confirm,
    Tab pub focus_items: Vec<Kiid>,
    Tab pub sheet_sync: Option<sheet_sync::Dialog>,
    Tab pub ds: Option<Box<drawing_sheet_editor::Editor>>,
    Tab pub viewer3d: Box<viewer3d::Viewer3d>,
    Tab pub rule_editor: Option<Box<crate::setup::rule_editor::RuleEditor>>,
    Tab pub fields_table: Option<Box<crate::fields_table::FieldsTable>>,
    Tab pub pin_table: Option<Box<crate::pin_table::PinTable>>,
    Tab pub symbol_checker: Option<Box<crate::symbol_checker::SymbolChecker>>,
    Tab pub lib_properties: Option<Box<crate::lib_properties::LibProperties>>,
    Tab pub pad_table: Option<Box<crate::pad_table::PadTable>>,
    Tab pub fp_fields: Option<Box<crate::fp_fields::FpFields>>,
    Tab pub empty_drawing_sheet_pending: bool,
    Tab pub kept_form: Option<Box<palette::form::Form>>,
    Tab pub lib_links: Option<Box<crate::lib_links::LibLinks>>,
    Tab pub lib_fields: Option<Box<crate::lib_fields::LibFields>>,
    Tab pub simulator: Option<Box<crate::simulator::Simulator>>,
    Tab pub assign: Option<Box<crate::footprint_assignment::Assign>>,
    Tab pub footprint_viewer: Option<Box<crate::footprint_viewer::Viewer>>,
    Tab pub symbol_viewer: Option<Box<crate::symbol_viewer::Viewer>>,
    Tab pub footprint_cache: Option<Box<(i64, kelvin_engine::sch::cvpcb::footprints::FootprintList)>>,
    Tab pub board_statistics: Option<Box<crate::board_statistics::BoardStatistics>>,
    Tab pub embedded_files: Option<Box<crate::embedded_files::EmbeddedFilesDialog>>,
    Tab pub generators_dialog: Option<Box<crate::generators_dialog::GeneratorsDialog>>,
    Tab pub database_settings: Option<Box<crate::database_settings::DatabaseSettingsDialog>>,
    Tab pub syntax_help: Option<Box<crate::syntax_help::SyntaxHelp>>,
    Tab pub image_converter: Option<Box<crate::image_converter::ImageConverter>>,
    Tab pub image_converter_settings: crate::image_converter::Settings,
    Tab pub image_converter_history: Vec<String>,
    Tab pub pcm: Option<Box<crate::pcm_dialog::Pcm>>,
    Tab pub remote_symbols: Option<Box<crate::remote_symbols::RemoteSymbols>>,
    Tab pub remote_panel: Option<Box<crate::remote_panel::RemotePanel>>,
    Tab pub start_wizard: Option<Box<crate::start_wizard::StartWizard>>,
    Window pub follow_system: bool,
    Window pub system_dark: std::cell::Cell<Option<bool>>,
    Window pub support: crate::support::Support,
    Tab pub intro: Option<crate::intro::Intro>,
    Tab pub check_job: Option<Box<crate::check_job::CheckJob>>,
    Tab pub render_job: Option<Box<crate::render_job::RenderJob>>,
    Tab pub job_settings: Option<Box<crate::job_settings::JobSettings>>,
    Tab pub destination_dialog: Option<Box<crate::destination_dialog::DestinationDialog>>,
    Tab pub preferences: Option<Box<crate::preferences::Preferences>>,
    Tab pub library_tables: Option<Box<crate::library_tables::LibraryTables>>,
    Tab pub configure_paths: Option<Box<crate::configure_paths::ConfigurePaths>>,
    Tab pub edit_advanced_config: Option<Box<crate::advanced_config_dialog::EditAdvancedConfig>>,
    Tab pub bom_dialog: Option<Box<crate::bom_dialog::BomDialog>>,
    Tab pub sim_model_dialog: Option<Box<crate::sim_model_dialog::SimModelDialog>>,
    Tab pub statistics_options: crate::board_statistics::Options,
    Tab pub find: crate::dialogs::sch::find::Tool,
    Tab pub last_output: serde_json::Value,
    Tab pub last_added: Vec<kelvin_engine::kiid::Kiid>,
    Tab pub updated_footprints: Vec<kelvin_engine::kiid::Kiid>,
    Tab pub last_changed: usize,
    Tab pub vcs: Box<crate::vcs::Vcs>,
    Tab pub autosave: crate::autosave::Autosave,
    Tab pub find_bar: Option<Box<find_bar::FindBar>>,
    Tab pub agent_bar: agentbar::Bar,
    Tab pub console: Option<Box<console::Console>>,
    Tab pub auto_repeat: Box<auto_repeat::AutoRepeat>,
    Tab pub local_origins: [V2; 5],
    Tab pub revert_armed: bool,
    Tab pub imperial_unit: Units,
    Tab pub idle_units: [(Units, Units); 6],
    Window pub workspace: Box<workspace::Workspace>,
    Tab pub sync: Box<workspace::sync::Sync>,
}
}

pub(crate) fn grid_nm(size: &str) -> i64 {
    let (value, unit) = size.trim().split_once(' ').unwrap_or((size, "mm"));
    let value: f64 = value.parse().unwrap_or(0.0);
    (value * if unit == "mil" { 25_400.0 } else { 1e6 }).round() as i64
}

fn grids(app: &str) -> Vec<i64> {
    default_grid_size_list(app).iter().map(|g| grid_nm(&g.x)).collect()
}

fn empty_canvas() -> Canvas {
    Canvas::new(Scene::new([0.0; 3]), [0.0; 2], 1e-5)
}

fn protect_user_settings() {
    if rune::is_headless() || cfg!(test) {
        kelvin_engine::project::protect_user_settings();
    }
}

pub fn init() -> State {
    protect_user_settings();
    let args = rune::tooling::Args::parse();
    let launch_args: &[String] = if cfg!(test) { &[] } else { rune::extra_args() };
    let new_drawing_sheet = launch_args.iter().any(|argument| argument == crate::project_manager::files::NEW_DRAWING_SHEET_FLAG);
    let extra: Vec<String> = launch_args.iter().filter(|argument| *argument != crate::project_manager::files::NEW_DRAWING_SHEET_FLAG).cloned().collect();
    let (calculator, path) = crate::calculator::from_args(&extra);
    let mut s = State::blank();
    if args.headless() {
        s.take_the_theme_of_a_snapshot(args.theme.as_deref());
    }
    s.loads_wait &= !std::env::args().any(|argument| argument == "--realtime");
    s.timed = args.trace.is_some();
    if let Some(dir) = kelvin_engine::project::user_settings_dir().filter(|_| !crate::dialogs::session_only()) {
        crate::dialogs::warn_of_unreadable_settings(&mut s, &dir);
    }
    s.calculator = calculator.map(Box::new);
    s.ui.advanced = kelvin_engine::project::advanced_config::AdvancedConfig::from_user_settings();
    s.ui.common = Box::new(crate::dialogs::app_settings(new_common_settings));
    s.ui.toolbars = Box::new(toolbar_config::Toolbars::load());
    s.ui.eeschema = Box::new(crate::dialogs::app_settings(new_eeschema_settings));
    s.ui.pcbnew = Box::new(crate::dialogs::app_settings(new_pcbnew_settings));
    s.appearance.set_visible(kelvin_engine::settings::layer_ids::LAYER_RATSNEST, s.ui.pcbnew.pcb_display_ratsnest_global);
    s.follow_system = crate::preferences::appearance::follows_system_at_start();
    s.check_start_wizard();
    *s.ui.symbol_editor = crate::dialogs::app_settings(new_symbol_editor_settings);
    *s.ui.footprint_editor = crate::dialogs::app_settings(new_footprint_editor_settings);
    *s.ui.pl_editor = crate::dialogs::app_settings(new_pl_editor_settings);
    s.symbol_editor.hide_electrical_types = !s.ui.symbol_editor.show_pin_electrical_type;
    if let (true, Some((width, height))) = (args.headless(), args.size) {
        for canvas in &mut s.canvases {
            canvas.set_viewport([f64::from(width), f64::from(height - space::STATUS_H)]);
        }
    }
    let paths: Vec<PathBuf> = extra.iter().map(PathBuf::from).collect();
    if gerbview::is_gerber_set(&paths) {
        s.queue_gerbers(paths);
        return s;
    }
    if new_drawing_sheet {
        drawing_sheet_editor::open_new(&mut s);
        return s;
    }
    let Some(path) = path else {
        if s.calculator.is_none() {
            crate::project_manager::launch(&mut s);
        }
        return s;
    };
    if path.extension().is_some_and(|extension| extension == "kicad_wks") {
        if let Err(message) = drawing_sheet_editor::open(&mut s, &path) {
            s.opening = Opening::Failed { path, message };
        }
        return s;
    }
    if !crate::project_manager::claim_at_launch(&mut s, &path) {
        return s;
    }
    let scene_needs_design = args.scene.as_deref().is_some_and(|scene| scene != "default");
    let at_once = scene_needs_design || (args.script.is_none() && args.strip.is_none() && (args.snap.is_some() || args.tree.is_some()));
    if at_once {
        match open::open(&path, s.look(), None) {
            Ok(opened) => {
                s.install(opened);
                if args.scene.as_deref().is_some_and(|scene| scene.starts_with("gerber-") && scene != "gerber-empty") {
                    s.open_plotted_board_in_gerber_viewer(&path);
                }
            }
            Err(message) => s.opening = Opening::Failed { path, message },
        }
    } else {
        s.pending = Some(path);
    }
    s
}

impl State {
    pub(crate) fn blank() -> State {
        protect_user_settings();
        let theme = Theme::of(crate::preferences::appearance::at_start());
        let mut gerbview = Box::<gerbview::Gerbview>::default();
        gerbview.theme = gerbview::shown_theme(false, LayerPalette::Kelvin, theme.c.appearance, None);
        gerbview.board_colors = gerbview::board_colors(false, LayerPalette::Kelvin, theme.c.appearance);
        State {
            theme,
            keymap: Keymap::new(Preset::Kelvin),
            ui: Ui {
                view: View::Board,
                panels: true,
                layers_open: true,
                inspector_open: true,
                inspector_rows: usize::MAX,
                library_tree_open: true,
                focus_properties: false,
                checks_open: false,
                hierarchy_open: true,
                hierarchy_collapsed: HashSet::new(),
                technical_open: false,
                palette_open: false,
                query: TextEdit::new(""),
                palette_index: 0,
                hover: None,
                layer_colors: LayerPalette::Kelvin,
                user_theme: layers_panel::colors::load_user_theme(),
                user_theme_file: layers_panel::colors::USER.to_owned(),
                theme_files: layers_panel::colors::theme_files(kelvin_engine::project::user_settings_dir()),
                footprint_theme: layers_panel::colors::load_footprint_theme(),
                layer_picker: None,
                selected_violation: None,
                toasts: Vec::new(),
                next_toast: 1,
                now: 0.0,
                status_flash: None,
                marquee: None,
                by_key: false,
                control_states: false,
                pointer: None,
                pointer_held: None,
                pointer_window: None,
                advanced: Default::default(),
                bounding_boxes: false,
                grids: [grids("pcbnew"), grids("eeschema"), grids("gerbview")],
                grid: [BOARD_GRID, SCHEMATIC_GRID, usize::try_from(crate::dialogs::app_settings(new_gerbview_settings).base.window.inner.grid.last_size_idx).unwrap_or(0)],
                inspect: inspector::Draft::default(),
                common: Box::default(),
                toolbars: Box::default(),
                eeschema: Box::default(),
                move_keeps_wires: crate::preferences::wires::at_start(),
                pcbnew: Box::default(),
                symbol_editor: Box::default(),
                footprint_editor: Box::default(),
                pl_editor: Box::default(),
            },
            doc: Document::default(),
            doc_board: None,
            net_classes: None,
            engine: None,
            engine_nonce: 0,
            sheets: None,
            net_navigator: None,
            net_inspector: None,
            search_pane: None,
            pcb: None,
            canvases: vec![empty_canvas(), empty_canvas(), empty_canvas(), empty_canvas(), empty_canvas(), empty_canvas(), empty_canvas(), empty_canvas(), empty_canvas(), empty_canvas()],
            opening: Opening::Empty,
            selected: Default::default(),
            selection_order: Vec::new(),
            net: None,
            also_nets: Vec::new(),
            last_net: None,
            current_net: None,
            net_filter: TextEdit::new(""),
            probe_other: false,
            cross_flash: None,
            cursor: LiveText::new(""),
            zoom: LiveText::new(""),
            agents: Box::default(),
            checks: checks::Checks::default(),
            api: None,
            api_staged_shown: false,
            autoplace_run: None,
            vertex_pane: None,
            tools: tools::Tools::default(),
            calculator: None,
            report: None,
            connecting: None,
            rebuilding: None,
            board_waiting: None,
            board_view_replay: false,
            edit_tail: None,
            away: None,
            next_step: None,
            returned: None,
            defer_refresh: false,
            net_colors: None,
            saving: None,
            after_backup: None,
            library_load: None,
            parts_job: None,
            waker: None,
            adapter: 0,
            presses_seen: 0,
            updates: Default::default(),
            navlib: crate::navlib::Navlib::default(),
            pending: None,
            clipboard: None,
            pointer_warp: None,
            paste_special: None,
            append_board_requested: false,
            migrate_3d_file_requested: false,
            datasheet_choice: None,
            save_board_requested: None,
            background_jobs: Default::default(),
            background_list: false,
            keep_view: None,
            first_frame: false,
            loads_wait: rune::is_headless(),
            cover_picture: None,
            timed: false,
            palette: palette::Session::default(),
            translations: language::load(),
            plugins: plugin_runner::Plugins::default(),
            native: plugins::Native::default(),
            appearance: layers_panel::Appearance::default(),
            setup: None,
            manager: Box::default(),
            gerbview,
            footprint_editor: Box::default(),
            symbol_editor: Box::default(),
            chooser: None,
            design_blocks: None,
            sheet_pin: None,
            confirm: confirm::Confirm::default(),
            focus_items: Vec::new(),
            sheet_sync: None,
            ds: None,
            viewer3d: Box::default(),
            rule_editor: None,
            fields_table: None,
            pin_table: None,
            symbol_checker: None,
            lib_properties: None,
            pad_table: None,
            fp_fields: None,
            empty_drawing_sheet_pending: false,
            kept_form: None,
            lib_links: None,
            lib_fields: None,
            simulator: None,
            assign: None,
            footprint_viewer: None,
            symbol_viewer: None,
            footprint_cache: None,
            board_statistics: None,
            embedded_files: None,
            generators_dialog: None,
            database_settings: None,
            syntax_help: None,
            image_converter: None,
            image_converter_settings: crate::image_converter::Settings::default(),
            image_converter_history: Vec::new(),
            pcm: None,
            remote_symbols: None,
            remote_panel: None,
            start_wizard: None,
            follow_system: false,
            system_dark: std::cell::Cell::new(None),
            support: Default::default(),
            intro: None,
            check_job: None,
            render_job: None,
            job_settings: None,
            destination_dialog: None,
            preferences: None,
            library_tables: None,
            configure_paths: None,
            edit_advanced_config: None,
            bom_dialog: None,
            sim_model_dialog: None,
            statistics_options: crate::board_statistics::Options::default(),
            find: crate::dialogs::sch::find::Tool::default(),
            last_output: serde_json::Value::Null,
            last_added: Vec::new(),
            updated_footprints: Vec::new(),
            last_changed: 0,
            vcs: Box::default(),
            autosave: Default::default(),
            leaving: Default::default(),
            find_bar: None,
            agent_bar: agentbar::Bar::default(),
            console: None,
            auto_repeat: Default::default(),
            local_origins: [V2::ZERO; 5],
            revert_armed: false,
            imperial_unit: Units::Inch,
            idle_units: [(Units::Mm, Units::Inch); 6],
            workspace: Box::default(),
            sync: Box::default(),
        }
    }
}

pub fn setup(s: &mut State, waker: Waker) {
    crate::intro::wake(s, waker.clone());
    if !rune::is_headless() || std::env::var_os(attach::PORT_VAR).is_some() {
        match attach::listen(attach::port(), kelvin_engine::project::user_settings_dir().as_deref(), waker.clone()) {
            Ok(listening) => s.agents.listening(listening),
            Err(error) if !cfg!(test) => eprintln!("kelvin: agents cannot attach on port {}: {error}", attach::port()),
            Err(_) => {}
        }
    }
    if let Some(path) = s.pending.take() {
        s.open_project(path, waker.clone());
    }
    s.background_jobs.set_notify(Some(waker.clone()));
    if s.start_wizard.is_none() {
        crate::update_notice::start(&mut s.updates, waker.clone());
    }
    s.count_start_for_support();
    s.waker = Some(waker);
    s.start_first_save_backup();
    s.sync_api_server();
    s.start_queued_gerbers();
}

impl State {
    #[cfg(test)]
    pub(crate) fn save_in_background_for_test(&mut self) -> bool {
        self.waker = Some(std::sync::Arc::new(|| {}));
        self.first_frame = true;
        self.save() && self.saving.is_some()
    }

    #[cfg(test)]
    pub(crate) fn open_for_test(&mut self, path: &std::path::Path) {
        self.install(open::open(path, self.look(), None).unwrap());
    }

    pub(crate) fn waits_for_loads(&self) -> bool {
        self.loads_wait
    }

    pub(crate) fn install(&mut self, mut opened: Opened) {
        kelvin_engine::trace::mark("install: start");
        self.agents_forget_project();
        self.finish_saving();
        self.forget_work_beside_the_frame();
        self.rebuilding = None;
        self.board_waiting = None;
        self.board_view_replay = false;
        if std::mem::take(&mut self.empty_drawing_sheet_pending) {
            opened.engine.use_empty_drawing_sheet();
            opened.doc.dirty = true;
            opened.sheet_ready = None;
            let colors = self.look();
            if let Some(sheets) = opened.sheets.as_mut() {
                sheets.set_drawing_sheet(kelvin_engine::project::drawing_sheet::DrawingSheet::empty_sheet());
                opened.sheet_scene = Some(sheets.build(opened.engine.design(), colors.sheet_colors, &colors.eeschema));
            }
        }
        eprintln!(
            "kelvin: {} opened: engine {:.0} ms, first sheet scene {:.0} ms, board scene {:.0} ms",
            opened.doc.project, opened.parse_ms, opened.scene_ms, opened.board_ms
        );
        for message in opened.engine.load_errors() {
            eprintln!("kelvin: {message}");
        }
        let incomplete: Vec<&str> = opened.engine.design().schematic.iter().flat_map(|schematic| &schematic.screens).filter_map(|loaded| Some(loaded.screen.load_error.as_ref()?.error.as_str())).collect();
        if !incomplete.is_empty() {
            self.toast("Sheet not loaded completely", incomplete.join("\n"), false);
        }
        self.doc = opened.doc;
        self.doc_board = opened.doc_board;
        self.net_classes = opened.net_classes;
        opened.engine.set_footprint_editor_defaults(&self.ui.footprint_editor);
        opened.engine.set_global_field_templates(&self.ui.eeschema.drawing_field_names);
        opened.engine.set_ratsnest_later(true);
        self.engine = Some(opened.engine);
        self.autosave.opened(opened.as_opened);
        self.engine_nonce = std::hash::BuildHasher::hash_one(&std::collections::hash_map::RandomState::new(), std::time::SystemTime::now());
        self.viewer3d = Box::default();
        self.sheets = opened.sheets;
        if let Some(scene) = opened.sheet_scene {
            self.canvases[SHEET].scene = scene;
            self.canvases[SHEET].prepared = opened.sheet_ready;
        }
        if let Some((pcb, scene)) = opened.pcb {
            self.canvases[BOARD].scene = scene;
            self.canvases[BOARD].prepared = opened.board_ready;
            self.pcb = Some(Box::new(pcb));
            self.read_layer_alphas();
        }
        self.appearance = self.engine.as_ref().map(layers_panel::Appearance::from_engine).unwrap_or_default();
        self.show_appearance();
        self.connecting = opened.connecting;
        if opened.connected {
            self.refresh_net_colors();
        }
        self.ui.view = if self.board_drawn() || self.sheets.is_none() { View::Board } else { View::Schematic };
        if let Some(view) = self.keep_view.take() {
            self.ui.view = view;
        }
        self.opening = Opening::Ready;
        self.fit(View::Board, false);
        self.fit(View::Schematic, false);
        self.vcs_refresh();
        self.plugins_opened();
        crate::dialogs::sch::bus_migration::open_after_load(self);
        crate::dialogs::pcb::migrate_3d_models::after_load(self);
        self.start_first_save_backup();
        workspace::sync::baseline(self);
        kelvin_engine::trace::mark("install: done");
    }

    pub fn reopen(&mut self) {
        self.finish_saving();
        let Some(engine) = self.engine.as_ref() else { return };
        let file = workspace::opened_file(self).unwrap_or_else(|| engine.design().file(DocId::DrawingSheet).to_path_buf());
        match self.waker.clone() {
            Some(waker) if !rune::is_headless() => self.opening = open::spawn(file, self.look(), waker),
            _ => match open::open(&file, self.look(), None) {
                Ok(opened) => self.install(opened),
                Err(message) => self.opening = Opening::Failed { path: file, message },
            },
        }
    }

    pub(crate) fn look(&self) -> Look {
        let viewport = self.canvases[BOARD].viewport();
        Look {
            sheet_colors: sheet_colors(self.ui.layer_colors, &self.theme.c, self.ui.user_theme.as_deref()),
            palette: self.ui.layer_colors.board(self.theme.c.appearance),
            theme: self.board_theme(),
            viewport: if viewport[0] > 0.0 { viewport } else { DEFAULT_VIEWPORT },
            eeschema: (*self.ui.eeschema).clone(),
            display: self.board_display_options(),
            hi_contrast_factor: 1.0 - self.ui.common.appearance_hicontrast_dimming_factor,
            ratsnest_global: self.ui.pcbnew.pcb_display_ratsnest_global,
            ratsnest_curved: self.ui.pcbnew.pcb_display_ratsnest_curved,
        }
    }

    pub fn layer_changed(&mut self) {
        if matches!(self.tools.active, Some(tools::Active::Draw(_)))
            && let Some(row) = self.doc.layers.iter_mut().find(|row| row.id == self.doc.active_layer)
        {
            row.visible = true;
        }
        self.show_layers();
    }

    pub(crate) fn board_view_after_rebuild(&mut self) -> bool {
        self.board_view_replay |= self.rebuilding.is_some();
        self.rebuilding.is_some()
    }

    pub fn show_layers(&mut self) {
        if self.board_view_after_rebuild() || self.restyle_later() {
            return;
        }
        let theme = self.board_theme();
        let Some(pcb) = self.pcb.as_mut() else { return };
        let board = pcb.board().clone();
        let layers = visible_layers(&self.doc.layers);
        pcb.show(&mut self.canvases[BOARD].scene, &board, layers, i32::from(self.doc.active_layer.0), self.ui.layer_colors.board(self.theme.c.appearance), theme);
        self.read_layer_alphas();
    }

    fn view_in_background(&self) -> bool {
        self.waker.is_some() && self.first_frame && !tools::any_active(self) && self.connecting.is_none() && self.rebuilding.is_none() && self.board_waiting.is_none() && self.pcb.is_some()
    }

    pub(crate) fn display_later(&mut self) -> bool {
        if !self.view_in_background() {
            return false;
        }
        let options = self.board_display_options();
        let Some(pcb) = self.pcb.as_deref() else { return false };
        let done = pcb::spawn_display(pcb.clone(), self.canvases[BOARD].scene.clone(), options, self.waker.clone());
        self.rebuilding = Some((done, self.ui.now));
        true
    }

    pub(crate) fn restyle_later(&mut self) -> bool {
        if !self.view_in_background() {
            return false;
        }
        let (net_color_mode, net_colors) = self.board_net_colors();
        let a = &self.appearance;
        let look = pcb::Look {
            layers: visible_layers(&self.doc.layers),
            active: i32::from(self.doc.active_layer.0),
            palette: self.ui.layer_colors.board(self.theme.c.appearance),
            theme: self.board_theme(),
            hidden: self.hidden_view_layers(),
            opacity: a.opacities(),
            mode: a.high_contrast,
            hi_contrast_factor: 1.0 - self.ui.common.appearance_hicontrast_dimming_factor,
            hidden_nets: self.hidden_net_codes(),
            rules: self.ratsnest_rules(),
            net_color_mode,
            net_colors,
        };
        let Some(pcb) = self.pcb.as_deref() else { return false };
        let scene = &self.canvases[BOARD].scene;
        let job = pcb::Restyle { pcb: pcb.clone(), scene: scene.clone(), uploaded: scene.clone(), look, stager: self.canvases[BOARD].stager.clone() };
        self.rebuilding = Some((pcb::spawn_restyle(job, self.waker.clone()), self.ui.now));
        true
    }

    fn read_layer_alphas(&mut self) {
        let Some(pcb) = &self.pcb else { return };
        for row in &mut self.doc.layers {
            row.opacity = (pcb.layer_color(i32::from(row.id.0)).a * 100.0).round() as u8;
        }
    }

    pub fn layer_color(&self, id: LayerId) -> Color {
        let c = self.pcb.as_ref().map_or(Color4d::new(0.5, 0.5, 0.5, 1.0), |p| p.layer_color(i32::from(id.0)));
        Color { r: color::srgb_decode(c.r as f32), g: color::srgb_decode(c.g as f32), b: color::srgb_decode(c.b as f32), a: c.a as f32 }
    }

    pub fn element_color(&self, layer: i32) -> Option<Color> {
        let pcb = self.pcb.as_ref().filter(|pcb| pcb.element_visible(layer))?;
        let c = pcb.layer_color(layer);
        Some(Color { r: color::srgb_decode(c.r as f32), g: color::srgb_decode(c.g as f32), b: color::srgb_decode(c.b as f32), a: c.a as f32 })
    }

    fn repaint_board_detail(&mut self) -> bool {
        if !workspace::split::shows(self, View::Board) {
            return false;
        }
        let Some(pcb) = self.pcb.as_mut() else { return false };
        let canvas = &mut self.canvases[BOARD];
        pcb.set_zoom(&mut canvas.scene, canvas.points_per_nm)
    }

    fn repaint_sheet_detail(&mut self) -> bool {
        if !workspace::split::shows(self, View::Schematic) || self.sheet_ghost_shown() {
            return false;
        }
        let now = self.ui.now;
        let zoom = self.canvases[SHEET].points_per_nm;
        let scale = self.canvases[SHEET].pixels_per_point;
        let Some(sheets) = self.sheets.as_mut() else { return false };
        if (zoom / sheets.zoom_seen).ln().abs() > 1e-9 {
            sheets.zoom_seen = zoom;
            sheets.zoom_moved_at = now;
        }
        let first = sheets.zoom <= 0.0;
        let stale = first || scale != sheets.pixels_per_point || (zoom / sheets.zoom).ln().abs() >= sheets::REPAINT_ZOOM_STEP;
        if !stale || !self.engine.as_ref().and_then(|engine| engine.design().schematic.as_ref()).is_some_and(|schematic| sheets.zoom_dependent(schematic)) {
            return false;
        }
        if !first && now - sheets.zoom_moved_at < sheets::ZOOM_SETTLE {
            return true;
        }
        self.paint_sheet();
        true
    }

    pub fn board_drawn(&self) -> bool {
        self.canvases[BOARD].scene.layer_count() > 0
    }

    fn take_opened(&mut self, now: f64) -> bool {
        if self.cover_picture.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.cover_picture = None;
            return true;
        }
        let Opening::Loading { result, path, gpu, picture } = &mut self.opening else { return false };
        if let Some(sender) = gpu.take() {
            match self.canvases[BOARD].gpu.clone() {
                Some(parts) => drop(sender.send(parts)),
                None if self.loads_wait && now >= HEADLESS_OPEN_AT => {}
                None => *gpu = Some(sender),
            }
        }
        let received = match (self.loads_wait, now >= HEADLESS_OPEN_AT) {
            (true, false) => return false,
            (true, true) => result.recv().map_err(|_| TryRecvError::Disconnected),
            (false, _) => result.try_recv(),
        };
        match received {
            Ok(Ok(opened)) => {
                let (capture, shown) = (picture.capture(self.adapter), picture.shown.take());
                self.install(opened);
                self.canvases[BOARD].capture = capture;
                self.canvases[BOARD].drawn_whole = false;
                self.cover_picture = shown.map(|shown| (shown, now + COVER_PICTURE_SECONDS));
            }
            Ok(Err(message)) => self.opening = Opening::Failed { path: path.clone(), message },
            Err(TryRecvError::Disconnected) => self.opening = Opening::Failed { path: path.clone(), message: "The loader stopped before it finished.".into() },
            Err(TryRecvError::Empty) => return picture.poll(),
        }
        true
    }

    fn take_connected(&mut self) -> bool {
        let Some(result) = &self.connecting else { return false };
        let received = if self.loads_wait { result.recv().map_err(|_| TryRecvError::Disconnected) } else { result.try_recv() };
        let connected = match received {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => None,
            Ok(connected) => Some(connected),
        };
        self.connecting = None;
        let rules = self.ratsnest_rules();
        let (Some(connected), Some(pcb)) = (connected, self.pcb.as_mut()) else { return false };
        if !pcb.holds_board(&connected.board) {
            return false;
        }
        let board = connected.board.clone();
        pcb.set_ratsnest_rules(&mut self.canvases[BOARD].scene, rules);
        pcb.connect(&mut self.canvases[BOARD].scene, &board, connected);
        self.refresh_net_colors();
        true
    }

    fn ratsnest_rules(&self) -> ratsnest::Rules {
        ratsnest::Rules { global: self.ui.pcbnew.pcb_display_ratsnest_global, mode: self.appearance.ratsnest_mode, curved: self.ui.pcbnew.pcb_display_ratsnest_curved }
    }

    pub(crate) fn rebuilding_board(&self) -> bool {
        self.rebuilding.is_some()
    }

    fn take_rebuilt(&mut self) -> bool {
        let Some((done, since)) = &self.rebuilding else { return false };
        let received = match (rune::is_headless(), self.ui.now >= since + HEADLESS_REBUILD_WAIT) {
            (true, false) => return false,
            (true, true) => {
                let started = std::time::Instant::now();
                let received = done.recv().map_err(|_| TryRecvError::Disconnected);
                eprintln!("kelvin: headless rebuild wait {:.3} ms at {:.3} ms", started.elapsed().as_secs_f64() * 1000.0, self.ui.now * 1000.0);
                received
            }
            (false, _) => done.try_recv(),
        };
        match received {
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                self.rebuilding = None;
                self.board_waiting = None;
                self.rebuild_board(BoardChange::Whole);
                true
            }
            Ok(built) => {
                self.rebuilding = None;
                self.install_board(built);
                true
            }
        }
    }

    pub(crate) fn finish_board_rebuild(&mut self) {
        loop {
            if let Some((done, _)) = self.rebuilding.take() {
                match done.recv() {
                    Ok(built) => self.install_board(built),
                    Err(_) => {
                        self.board_waiting = None;
                        self.rebuild_board(BoardChange::Whole);
                    }
                }
            }
            match self.board_waiting.take() {
                Some(change) => self.rebuild_board(change),
                None if self.rebuilding.is_none() => return,
                None => {}
            }
        }
    }

    fn install_board(&mut self, (pcb, mut scene): (Pcb, Scene)) {
        let canvas = &mut self.canvases[BOARD].scene;
        scene.inherit_upload(std::mem::replace(canvas, Scene::new([0.0; 3])));
        *canvas = scene;
        drop_later(self.pcb.replace(Box::new(pcb)));
        self.read_layer_alphas();
        self.mark_board();
        self.emphasize();
        let codes = self.hidden_net_codes();
        if let Some(pcb) = self.pcb.as_mut() {
            pcb.hide_nets(&mut self.canvases[BOARD].scene, codes);
        }
        let replay = self.board_view_replay && self.board_waiting.is_none();
        if replay {
            self.board_view_replay = false;
        }
        if !(replay && self.restyle_later()) {
            self.refresh_net_colors();
            if replay {
                self.show_layers();
                self.show_appearance();
            }
        }
        if let Some(change) = self.board_waiting.take() {
            self.rebuild_board(change);
        }
        let settled = self.rebuilding.is_none();
        tools::route::board_installed(self, settled);
    }

    pub(crate) fn refresh(&mut self, board: BoardChange) {
        self.refresh_parts(board, true);
    }

    pub(crate) fn refresh_after(&mut self, diff: &Diff) {
        let board = self.board_change(diff);
        let sheets = !self.board_only(diff);
        self.refresh_parts(board, sheets);
    }

    fn board_only(&self, diff: &Diff) -> bool {
        self.engine.as_ref().is_some_and(|engine| board_only(engine, diff))
    }

    fn refresh_parts(&mut self, board: BoardChange, sheets: bool) {
        self.finish_edit();
        let mut rebuild = None;
        let mut documents = Some(move |s: &mut State| s.refresh_documents(sheets));
        if board != BoardChange::None {
            rebuild = self.prepare_board_rebuild_beside(board, &mut documents);
            self.viewer3d.board_changed();
            tools::autoroute_follow_board(self);
            if (self.ui.view == View::Board3d || workspace::split::model_beside(self)) && self.ui.pcbnew.pcb_display_live_3d_refresh {
                self.start_3d_build(false);
            }
        }
        let refreshed = match documents.take() {
            Some(documents) => documents(self),
            None => self.engine.is_some(),
        };
        if !refreshed {
            return;
        }
        if sheets {
            self.rebuild_sheet();
        }
        self.rebuild_footprint(false);
        self.rebuild_symbol(false);
        let ids = std::sync::Arc::unwrap_or_clone(std::mem::take(&mut self.selected));
        self.set_selection(ids);
        self.sync_check_settings();
        net_navigator::refresh(self);
        net_inspector::refresh(self);
        search_pane::refresh(self);
        if let Some(job) = rebuild {
            self.start_board_rebuild(job);
        }
        self.returned = None;
    }

    fn refresh_documents(&mut self, sheets: bool) -> bool {
        if let Some(returned) = self.returned.as_mut().filter(|returned| returned.sheet.is_some() == sheets)
            && let Some(built) = returned.document.take()
        {
            if let (Some(sheet), Some(old)) = (returned.sheet.as_mut(), self.sheets.as_mut()) {
                std::mem::swap(old, &mut sheet.sheets);
            }
            self.adopt_document(built);
            return true;
        }
        let Some(engine) = &self.engine else { return false };
        if let (true, Some(schematic), Some(old)) = (sheets, engine.design().schematic.as_ref(), self.sheets.as_mut()) {
            *old = fresh_sheets(old, schematic, engine.project.as_ref());
        }
        let paths = self.sheet_paths();
        let (components, nets) = if sheets { (Vec::new(), Vec::new()) } else { (std::mem::take(&mut self.doc.components), std::mem::take(&mut self.doc.nets)) };
        let built = built_document(engine, &paths, self.doc_board.as_deref().filter(|_| !sheets), components, nets, &mut self.net_classes);
        self.adopt_document(built);
        true
    }

    fn adopt_document(&mut self, (mut doc, board_now): (Document, Option<std::sync::Arc<kelvin_engine::pcb::board::Board>>)) {
        self.doc_board = board_now;
        for layer in &mut doc.layers {
            if let Some(old) = self.doc.layer(layer.id) {
                layer.visible = old.visible;
                layer.opacity = old.opacity;
            }
        }
        doc.active_layer = self.doc.active_layer;
        doc.cursor = self.doc.cursor;
        doc.agent = std::mem::take(&mut self.doc.agent);
        doc.violations = std::mem::take(&mut self.doc.violations);
        self.doc = doc;
    }

    fn rebuild_board(&mut self, change: BoardChange) {
        if let Some(job) = self.prepare_board_rebuild(change) {
            self.start_board_rebuild(job);
        }
    }

    fn start_board_rebuild(&mut self, job: Rebuild) {
        self.rebuilding = Some((spawn_rebuild(job, self.waker.clone()), self.ui.now));
        if let Some(engine) = &self.engine {
            engine.prepare_board_lookups_later();
        }
    }

    fn prepare_board_rebuild(&mut self, change: BoardChange) -> Option<Rebuild> {
        self.prepare_board_rebuild_beside(change, &mut None::<fn(&mut State) -> bool>)
    }

    fn prepare_board_rebuild_beside(&mut self, change: BoardChange, beside: &mut Option<impl FnOnce(&mut State) -> bool>) -> Option<Rebuild> {
        let in_background = self.waker.is_some() && self.first_frame && (!tools::any_active(self) || tools::route::rebuilds_beside(self));
        if in_background && self.rebuilding.is_some() {
            self.board_waiting = Some(self.board_waiting.take().unwrap_or(BoardChange::None).and(change));
            return None;
        }
        self.finish_board_rebuild();
        let board = &self.ghost_board().or_else(|| self.engine.as_ref().and_then(|e| e.design().board.as_ref()).map(|(_, board)| board.clone()))?;
        let (drawing_sheet, file_name) = self.engine.as_ref().map(pcb::board_page_source).unwrap_or_default();
        let a = &self.appearance;
        let visibility = Visibility { layers: visible_layers(&self.doc.layers), hidden_elements: a.hidden.iter().copied().filter(|&layer| layer != kelvin_engine::settings::layer_ids::LAYER_RATSNEST).collect() };
        let active_layer = i32::from(self.doc.active_layer.0);
        let view = ViewOptions { visibility, active_layer, palette: self.ui.layer_colors.board(self.theme.c.appearance), high_contrast: a.high_contrast, flipped: a.flipped, display: self.board_display_options(), opacity: a.opacities(), hi_contrast_factor: 1.0 - self.ui.common.appearance_hicontrast_dimming_factor, theme: self.board_theme(), drawing_sheet, file_name, stepped_alphas: self.pcb.as_ref().map(|pcb| pcb.stepped_alphas()).unwrap_or_default(), ..ViewOptions::default() };
        let rules = self.ratsnest_rules();
        let hidden_nets = self.hidden_net_codes();
        let emphasis = self.board_emphasis();
        if in_background {
            let board = board.clone();
            let carried = self.returned.as_mut().and_then(|returned| returned.carried.take()).filter(|carried| carried.change == change && std::sync::Arc::ptr_eq(&carried.board, &board));
            let mut connected = None;
            let carry = match carried {
                Some(carried) => {
                    if let Some(beside) = beside.take() {
                        beside(self);
                    }
                    connected = carried.connected;
                    carried.carry
                }
                None => {
                    let mut scene = std::mem::replace(&mut self.canvases[BOARD].scene, Scene::new([0.0; 3]));
                    let pcb = self.pcb.take();
                    let (pcb, carry) = std::thread::scope(|scope| {
                        let carrying = scope.spawn(|| carry_over(pcb, &mut scene, &board, &change, |_, _| {}));
                        if let Some(beside) = beside.take() {
                            beside(self);
                        }
                        carrying.join().expect("the carry of the shown board ends")
                    });
                    self.pcb = pcb;
                    self.canvases[BOARD].scene = scene;
                    carry
                }
            };
            let canvas = &mut self.canvases[BOARD];
            let job = Rebuild { snapshot: board, view, viewport: canvas.viewport(), margin: FIT_MARGIN, carry, connected, rules, hidden_nets, emphasis, uploaded: canvas.scene.clone(), stager: canvas.stager.clone() };
            self.connecting = None;
            return Some(job);
        }
        let canvas = &mut self.canvases[BOARD];
        let carried = match (change, self.pcb.take()) {
            (BoardChange::Items(ids), Some(mut old)) => {
                let carry = old.carry(board, &ids, &mut canvas.scene).unwrap_or_else(|| old.hand_over(&mut canvas.scene, board, &ids));
                drop_later(old);
                Some(carry)
            }
            (_, old) => {
                drop_later(old);
                None
            }
        };
        let (mut pcb, mut scene) = Pcb::rebuilt(board, view, canvas.viewport(), FIT_MARGIN, carried);
        pcb.hide_nets(&mut scene, hidden_nets);
        drop_later(std::mem::replace(&mut canvas.scene, scene));
        self.pcb = Some(Box::new(pcb));
        self.connecting = Some(spawn_connectivity(board.clone(), self.waker.clone()));
        if let Some(engine) = &self.engine {
            engine.prepare_board_lookups_later();
        }
        self.read_layer_alphas();
        self.mark_board();
        None
    }

    fn board_change(&self, diff: &Diff) -> BoardChange {
        self.engine.as_ref().map_or(BoardChange::None, |engine| board_change(engine, diff))
    }

    fn sheet_paths(&self) -> Vec<String> {
        self.sheets.as_ref().map(|s| s.entries.iter().map(|e| e.path.clone()).collect()).unwrap_or_default()
    }

    pub(crate) fn rebuild_sheet(&mut self) {
        let mut displaced = false;
        if let Some(sheets) = self.sheets.as_mut() {
            sheets.forget_visits();
            displaced = std::mem::take(&mut sheets.displaced);
        }
        if displaced {
            self.restore_sheet_view();
        }
        self.paint_sheet();
    }

    fn paint_sheet(&mut self) {
        if self.ghost() {
            return;
        }
        let (Some(engine), Some(sheets)) = (&self.engine, self.sheets.as_mut()) else { return };
        if engine.design().schematic.is_none() {
            return;
        }
        let zoom = self.canvases[SHEET].points_per_nm;
        sheets.pixels_per_point = self.canvases[SHEET].pixels_per_point;
        let prepared = self.returned.as_mut().and_then(|returned| returned.sheet.as_mut()).filter(|sheet| sheet.zoom == zoom).and_then(|sheet| sheet.scene.take());
        self.canvases[SHEET].scene = match prepared {
            Some(scene) => scene,
            None => sheet_scene(sheets, engine.design(), engine.project.as_ref(), zoom, sheet_colors(self.ui.layer_colors, &self.theme.c, self.ui.user_theme.as_deref()), &self.ui.eeschema),
        };
        self.emphasize();
    }

    pub fn go_to_sheet(&mut self, index: usize) {
        self.navigate(|sheets| sheets.go(index));
    }

    fn show_sheet(&mut self) {
        hierarchy::reveal_current(self);
        self.arrive_at_sheet();
        self.doc.selection = None;
        let mut ids = std::sync::Arc::unwrap_or_clone(std::mem::take(&mut self.selected));
        if self.ui.view == View::Schematic && let Some(sheets) = &self.sheets {
            let parts = sheets.sub_selected(&ids);
            ids.retain(|id| parts.contains(id) || sheets.items.iter().any(|item| item.uuid == *id));
        }
        self.set_selection(ids);
    }

    fn navigate(&mut self, step: impl FnOnce(&mut Sheets) -> bool) {
        if tools::moving(self) {
            tools::selection_tool(self);
        }
        let left = self.sheet_view();
        if self.sheets.as_mut().is_some_and(step) {
            if let (Some((file, view)), Some(sheets)) = (left, self.sheets.as_mut()) {
                sheets.views.insert(file, view);
            }
            self.show_sheet();
        }
    }

    pub(crate) fn probing(&self) -> bool {
        tools::probing(self)
    }

    pub(crate) fn tuning(&self) -> bool {
        tools::tuning(self)
    }

    pub(crate) fn toast(&mut self, title: impl Into<String>, detail: impl Into<String>, undo: bool) {
        self.push_toast(title.into(), detail.into(), undo, None);
    }

    pub(crate) fn toast_with_action(&mut self, title: impl Into<String>, detail: impl Into<String>, action: (&'static str, Action)) {
        self.push_toast(title.into(), detail.into(), false, Some(action));
    }

    fn push_toast(&mut self, title: String, detail: String, undo: bool, action: Option<(&'static str, Action)>) {
        let id = self.ui.next_toast;
        self.ui.next_toast += 1;
        self.ui.toasts.retain(|t| t.title != title);
        self.ui.toasts.push(Toast { id, title, detail, undo, action, born: self.ui.now, leaving: false });
        if self.ui.toasts.len() > 3 {
            self.ui.toasts.remove(0);
        }
    }

    fn copper(&self) -> Vec<LayerId> {
        self.doc.layers.iter().map(|l| l.id).filter(|id| id.is_copper()).collect()
    }

    fn step_layer(&mut self, delta: isize) {
        let copper = self.copper();
        if copper.is_empty() {
            return;
        }
        let i = copper.iter().position(|&l| l == self.doc.active_layer).unwrap_or(0) as isize;
        self.doc.active_layer = copper[(i + delta).rem_euclid(copper.len() as isize) as usize];
    }

    fn step_palette(&mut self, delta: isize) {
        let n = palette::hits(self).len() as isize;
        if n > 0 {
            self.ui.palette_index = (self.ui.palette_index as isize + delta).rem_euclid(n) as usize;
        }
    }

    fn travel_to_component(&mut self, index: usize, animate: bool) {
        let Some(component) = self.doc.components.get(index) else { return };
        let ids: HashSet<Kiid> = component.symbols.iter().map(|r| r.id).chain(component.footprint_id).collect();
        let sheet = component.symbols.iter().map(|r| r.sheet).find(|&k| self.sheets.as_ref().is_some_and(|s| s.current == k)).or(component.symbols.first().map(|r| r.sheet));
        if self.ui.view == View::Schematic && component.symbols.is_empty() && self.board_drawn() {
            self.ui.view = View::Board;
        }
        if let (View::Schematic, Some(sheet)) = (self.ui.view, sheet) {
            self.go_to_sheet(sheet);
        }
        self.set_selection(ids);
        self.probe_other = true;
        self.start_cross_flash();
        match self.selection_bounds() {
            Some((lo, hi)) => self.go_to(lo, hi, animate),
            None => self.cross_probe(animate),
        }
    }

    pub fn area(&self) -> keymap::Area {
        if self.ds.is_some() {
            return keymap::Area::DrawingSheet;
        }
        if self.manager.shown {
            return keymap::Area::Manager;
        }
        match self.ui.view {
            View::Board => keymap::Area::Board,
            View::Schematic => keymap::Area::Schematic,
            View::Gerber => keymap::Area::Gerber,
            View::Board3d => keymap::Area::Viewer3d,
            View::Footprint => keymap::Area::Board,
            View::Symbol => keymap::Area::Symbol,
        }
    }

    pub(crate) fn set_view(&mut self, view: View) {
        if self.ui.view == view {
            return;
        }
        tools::selection_tool(self);
        self.idle_units[self.ui.view as usize] = (self.doc.cursor.units, self.imperial_unit);
        (self.doc.cursor.units, self.imperial_unit) = self.idle_units[view as usize];
        self.ui.view = view;
        self.ui.marquee = None;
        self.doc.selection = None;
        let marked = std::mem::take(&mut self.probe_other);
        let probe = marked && (!matches!(view, View::Schematic | View::Board) || self.cross_probing().cross_probing_on_selection);
        if probe && view == View::Schematic {
            self.go_to_selected_sheet();
        }
        let mut ids = std::sync::Arc::unwrap_or_clone(std::mem::take(&mut self.selected));
        if marked && !probe {
            ids.clear();
        }
        self.set_selection(ids);
        if probe {
            self.cross_probe(false);
        }
        if view == View::Schematic {
            self.restore_remote_panel();
        }
    }

    pub(crate) fn editor_units(&self, view: View) -> Units {
        if view == self.ui.view { self.doc.cursor.units } else { self.idle_units[view as usize].0 }
    }

    fn go_to_selected_sheet(&mut self) {
        let Some(current) = self.sheets.as_ref().map(|s| s.current) else { return };
        let sheets: Vec<usize> = self.doc.components.iter().flat_map(|c| &c.symbols).filter(|r| self.selected.contains(&r.id)).map(|r| r.sheet).collect();
        if let Some(&sheet) = sheets.first()
            && !sheets.contains(&current)
        {
            self.go_to_sheet(sheet);
        }
    }

    pub(crate) fn engine_apply(&mut self, call: Call) -> Result<Option<(String, usize)>, String> {
        self.engine_apply_calls(&[call], false)
    }

    pub(crate) fn engine_apply_with(&mut self, call: Call, append_undo: bool) -> Result<Option<(String, usize)>, String> {
        self.engine_apply_calls(&[call], append_undo)
    }

    pub(crate) fn engine_apply_all(&mut self, calls: &[Call]) -> Result<Option<(String, usize)>, String> {
        self.engine_apply_calls(calls, false)
    }

    fn engine_apply_calls(&mut self, calls: &[Call], append_undo: bool) -> Result<Option<(String, usize)>, String> {
        let command = self.engine_command(calls, append_undo)?;
        let Some(engine) = self.engine.as_mut() else { return Ok(None) };
        let started = std::time::Instant::now();
        let applied = command.run(engine);
        eprintln!("kelvin: engine command {:.1} ms on the frame ({})", started.elapsed().as_secs_f64() * 1000.0, calls.first().map_or("", |call| call.command.as_str()));
        self.engine_applied(calls, applied)
    }

    fn engine_command(&mut self, calls: &[Call], append_undo: bool) -> Result<engine_away::EngineCommand, String> {
        self.finish_edit();
        if self.plugin_locks_board() {
            return Err("A plugin is running: the board is locked until it ends.".to_owned());
        }
        self.last_added.clear();
        let auto_fill = self.ui.pcbnew.editing_auto_fill_zones && self.ui.view != View::Footprint;
        let sent: Vec<Call> = calls
            .iter()
            .map(|call| match call.command.as_str() {
                "item.rotate" | "field.set" | "symbol.set_unit" if !self.ui.eeschema.autoplace_fields_enable => {
                    let mut args = call.args.clone();
                    args["autoplace_fields"] = false.into();
                    Call { command: call.command.clone(), args }
                }
                "item.align" | "item.align_to_grid" | "label.convert" if self.ui.view == View::Schematic && call.args.get("grid_current").is_none() => {
                    Call { command: call.command.clone(), args: tools::grid::with_sheet_grids(self, call.args.clone()) }
                }
                _ => call.clone(),
            })
            .collect();
        Ok(engine_away::EngineCommand {
            sent,
            append_undo,
            free_pads: self.ui.pcbnew.editing_allow_free_pads,
            autoplace: (self.ui.eeschema.autoplace_fields_allow_rejustify, self.ui.eeschema.autoplace_fields_align_to_grid),
            fills: auto_fill && !calls.iter().any(|call| call.command.starts_with("zone.fill") || call.command == "zone.unfill" || call.command == "zone.merge_filled"),
        })
    }

    fn engine_applied(&mut self, calls: &[Call], applied: Result<kelvin_engine::core::Applied, kelvin_engine::core::BatchError>) -> Result<Option<(String, usize)>, String> {
        match applied {
            Ok(applied) if applied.diff.is_empty() => {
                self.last_changed = 0;
                self.last_output = applied.output.first().cloned().unwrap_or_default();
                if let [call] = calls
                    && let Some(title) = words::no_op_title(&call.command)
                {
                    self.toast(title, words::NOTHING_CHANGED, false);
                }
                Ok(None)
            }
            Ok(applied) => {
                self.last_output = applied.output.first().cloned().unwrap_or_default();
                self.last_added = applied.diff.added.iter().filter_map(|change| kelvin_engine::kiid::Kiid::parse(&change.id)).collect();
                repeat::remember(self, calls, &applied.diff);
                if calls.iter().any(|call| call.command == "board.update_from_schematic") {
                    self.updated_footprints = self.last_added.clone();
                }
                let count = applied.diff.removed.len() + applied.diff.modified.len() + applied.diff.added.len();
                self.last_changed = count;
                self.refresh_later(applied.diff);
                Ok(Some((applied.description, count)))
            }
            Err(error) => Err(self.command_error_words(&error.command, &error.error)),
        }
    }

    pub(crate) fn start_pick(&mut self, item: bool, x: &'static str, y: &'static str, then: Option<(&'static str, &'static str)>) {
        tools::start_pick(self, item, x, y, then);
    }

    pub(crate) fn start_pick_member(&mut self) {
        tools::start_pick_member(self);
    }

    pub(crate) fn start_move_at_origin(&mut self) {
        tools::start_move_at_origin(self);
    }

    pub(crate) fn place_updated_footprints(&mut self) {
        let new = std::mem::take(&mut self.updated_footprints);
        let Some((_, board)) = self.engine.as_ref().and_then(|engine| engine.design().board.as_ref()) else { return };
        let added: std::collections::HashSet<_> = board.footprints.iter().map(|footprint| footprint.uuid).filter(|id| new.contains(id)).collect();
        if added.is_empty() {
            return;
        }
        self.set_view(View::Board);
        self.set_selection(added);
        let [width, height] = self.canvases[BOARD].viewport();
        self.ui.pointer.get_or_insert([width as f32 / 2.0, height as f32 / 2.0]);
        self.start_move_at_origin();
    }

    pub(crate) fn engine_call(&mut self, call: Call) {
        let blocks = call.command.starts_with("design_block.");
        let name = call.command.clone();
        let is_apply_layout = call.command == "design_block.apply_layout";
        if !blocks && !is_apply_layout && self.send_call_away(&call) {
            return;
        }
        let applied = self.engine_apply(call);
        if blocks {
            design_blocks::reload(self);
        }
        if is_apply_layout {
            return self.apply_layout_summary(applied);
        }
        self.toast_applied(&[name.as_str()], applied);
    }

    pub(super) fn toast_applied(&mut self, commands: &[&str], applied: Result<Option<(String, usize)>, String>) {
        match applied {
            Ok(Some(_)) if commands.iter().all(|command| words::answers_in_place(command)) => {}
            Ok(Some((description, count))) => self.toast(description, format!("{count} {} changed.", if count == 1 { "item" } else { "items" }), true),
            Ok(None) => {}
            Err(error) => self.toast("Not done", error, false),
        }
    }

    fn apply_layout_summary(&mut self, applied: Result<Option<(String, usize)>, String>) {
        let output = std::mem::take(&mut self.last_output);
        let message = match &applied {
            Err(error) => confirm::html_lines(error),
            Ok(_) if output["failures"].as_array().is_some_and(|failures| !failures.is_empty()) || output["skipped"].as_u64().unwrap_or(0) > 0 || output["groups"].as_u64().unwrap_or(0) > 1 => confirm::apply_layout_html(&output),
            Ok(_) => String::new(),
        };
        if let Ok(Some((description, count))) = &applied {
            self.toast(description.clone(), format!("{count} {} changed.", if *count == 1 { "item" } else { "items" }), true);
        }
        if !message.is_empty() {
            confirm::html_message_box(self, "Apply Design Block Layout", &message);
        }
    }

    pub(crate) fn history_apply(&mut self, redo: bool) -> Result<String, &'static str> {
        self.history_ready()?;
        let Some(engine) = self.engine.as_mut() else { return Err("No project is open.") };
        let applied = if redo { engine.redo() } else { engine.undo() };
        self.history_applied(applied)
    }

    fn history_ready(&mut self) -> Result<(), &'static str> {
        self.finish_edit();
        if self.plugin_locks_board() {
            return Err("A plugin is running: the board is locked until it ends.");
        }
        Ok(())
    }

    fn history_applied(&mut self, applied: Option<kelvin_engine::core::Applied>) -> Result<String, &'static str> {
        let Some(applied) = applied else { return Err("The history has no step in that direction.") };
        self.refresh_later(applied.diff);
        Ok(applied.description)
    }

    fn history(&mut self, redo: bool) {
        if self.send_history_away(redo) {
            return;
        }
        let applied = self.history_apply(redo);
        self.history_toast(redo, applied);
    }

    fn history_toast(&mut self, redo: bool, applied: Result<String, &'static str>) {
        match applied {
            Ok(description) => self.toast(if redo { "Redone" } else { "Undone" }, description, false),
            Err(reason) => self.toast(if redo { "Nothing to redo" } else { "Nothing to undo" }, reason, false),
        }
    }

    fn revert(&mut self) {
        if !self.engine.as_ref().is_some_and(plot::unsaved) {
            self.toast("Nothing to revert", "The project has no unsaved changes.", false);
        } else if std::mem::replace(&mut self.revert_armed, true) {
            self.revert_armed = false;
            self.keep_view = Some(self.ui.view);
            self.reopen();
            self.toast("Reverted", "The project is back to its last saved version.", false);
        } else {
            self.toast("Revert discards the unsaved changes", "Run Revert again to confirm. Any other command cancels it.", false);
        }
    }

    fn expand_all_libraries(&mut self, expand: bool) {
        if chooser::expand_all(self, expand) {
            return;
        }
        match self.ui.view {
            View::Symbol => self.expand_all_symbol_libraries(expand),
            View::Footprint => self.expand_all_footprint_libraries(expand),
            View::Schematic => hierarchy::expand_all(self, expand),
            _ => {}
        }
    }

    fn quit_editor(&mut self) {
        if self.ui.view == View::Board3d {
            self.set_view(View::Board);
            return;
        }
        if self.symbol_editor.schematic_symbol.is_some() && self.symbol_editor.edited {
            return self.can_close_symbol_from_schematic(State::quit_editor);
        }
        let Some(engine) = self.engine.as_ref() else { return };
        if !plot::unsaved(engine) {
            self.manager.shown = true;
            return;
        }
        let name = self.manager.project().and_then(|project| project.file_name()).map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let close = |s: &mut State| {
            if s.engine.as_ref().is_some_and(plot::unsaved) {
                s.reopen();
            }
            s.manager.shown = true;
        };
        confirm::handle_unsaved_changes(
            self,
            &format!("Save changes to \"{name}\" before closing?"),
            move |s| {
                if project_less_save::drops_bus_aliases(s) {
                    project_less_save::save_then(s, kelvin_engine::core::Editor::Board, move |s| {
                        s.save_now();
                        if s.engine.as_ref().is_some_and(|engine| !plot::unsaved(engine)) {
                            close(s);
                        }
                    });
                    return false;
                }
                s.save_now();
                s.engine.as_ref().is_some_and(|engine| !plot::unsaved(engine))
            },
            close,
        );
    }

    pub fn run(&mut self, a: Action) {
        let before = self.ui.common.input_hotkey_feedback.then(|| status_flash::shown(self));
        self.run_unflashed(a);
        if let Some(before) = before {
            status_flash::note(self, &before);
        }
    }

    fn run_unflashed(&mut self, a: Action) {
        if self.vcs.compare.is_some() {
            if a != Action::QuitEditor {
                return;
            }
            self.compare_close();
        }
        if a != Action::Revert {
            self.revert_armed = false;
        }
        if self.ds.is_some() && drawing_sheet_editor::run(self, a) {
            return;
        }
        let view = self.ui.view.canvas();
        if self.ui.view == View::Footprint && tools::pad_action(self, a) {
            return;
        }
        if self.ui.view == View::Board && (tools::draw_action(self, a) || tools::route_action(self, a)) {
            return;
        }
        if self.ui.view == View::Footprint && tools::draw_action(self, a) {
            return;
        }
        if self.ui.view == View::Schematic && tools::sheet_draw_action(self, a) {
            return;
        }
        if self.ui.view == View::Gerber && self.gerbview_takes(a) {
            return;
        }
        if self.ui.view == View::Board3d && self.run_3d(a) {
            return;
        }
        if self.toggle_appearance(a) {
            return;
        }
        match a {
            Action::Find
                if (self.ui.view == View::Schematic && self.sheets.is_some())
                    || (self.ui.view == View::Board && self.engine.as_ref().is_some_and(|engine| engine.design().board.is_some())) =>
            {
                find_bar::open(self);
            }
            Action::Palette | Action::Find => {
                self.ui.palette_open = !self.ui.palette_open || a == Action::Find;
                self.ui.query = TextEdit::new(if a == Action::Find { "@" } else { "" });
                self.ui.palette_index = 0;
                crate::dialogs::remember(self);
                self.palette.form = None;
            }
            Action::TogglePanels => self.ui.panels = !self.ui.panels,
            Action::ToggleLayers => self.ui.layers_open = !self.ui.layers_open,
            Action::ToggleInspector => self.ui.inspector_open = !self.ui.inspector_open,
            Action::Properties if self.ui.view == View::Symbol => {
                if !crate::dialogs::sch::pin_properties::open(self) {
                    crate::dialogs::sch::lib_shape_properties::open(self);
                }
            }
            Action::Properties => {
                let dialog = self.doc.selection.as_ref().and_then(|selection| selection.actions.iter().copied().find(|action| action.is_properties_dialog()));
                if let Some(action) = dialog {
                    self.item_action(action);
                } else if !self.shown_selection().is_empty() {
                    self.ui.panels = true;
                    self.ui.inspector_open = true;
                    self.ui.focus_properties = true;
                }
            }
            Action::ToggleChecks => {
                self.ui.checks_open = !self.ui.checks_open;
                if self.ui.checks_open && self.checks.running.is_none() {
                    match self.ui.view {
                        View::Board => self.show_checker(checks::Checker::Design),
                        View::Schematic => self.show_checker(checks::Checker::Electrical),
                        _ => {}
                    }
                }
            }
            Action::RunErc => self.run_erc(),
            Action::CancelCheck => self.cancel_check(),
            Action::CancelAutoplace => self.cancel_autoplace(),
            Action::PrevMarker => self.step_marker(false),
            Action::NextMarker => self.step_marker(true),
            Action::ExcludeMarker => checks::edit::exclude_selected(self),
            Action::HighlightNet => self.highlight_net_under_pointer(),
            Action::ClearHighlight => self.clear_highlight(),
            Action::HighlightNetSelection => self.highlight_net_selection(),
            Action::ToggleNetHighlight => self.toggle_net_highlight(),
            Action::ToggleLastNetHighlight => self.toggle_last_net_highlight(),
            Action::ShowRatsnest => self.toggle_ratsnest(),
            Action::RatsnestMode => self.cycle_ratsnest_mode(),
            Action::RatsnestCurved => self.toggle_curved_ratsnest(),
            Action::NetColorMode => self.cycle_net_color_mode(),
            Action::LocalRatsnest => tools::start_local_ratsnest(self),
            Action::DeleteTool => tools::start_delete_tool(self),
            Action::AppendBoard => self.request_append_board(),
            Action::RepairBoard => self.repair_board(),
            Action::RepairFootprint => self.repair_footprint(),
            Action::Migrate3DModels => crate::dialogs::open(self, &crate::dialogs::pcb::MIGRATE_3D_MODELS),
            Action::AutoplaceSelected => self.autoplace(true),
            Action::AutoplaceOffboard => self.autoplace(false),
            Action::ShowNetInRatsnest => self.net_in_ratsnest(false),
            Action::HideNetInRatsnest => self.net_in_ratsnest(true),
            Action::ToggleHierarchy => self.ui.hierarchy_open = !self.ui.hierarchy_open,
            Action::ToggleNetNavigator => net_navigator::toggle(self),
            Action::ToggleNetInspector => net_inspector::toggle(self),
            Action::ToggleSearch => search_pane::toggle(self),
            Action::LayerPresetSwitcher => layers_panel::presets::open_switcher(self),
            Action::ViewportSwitcher => layers_panel::viewports::open_switcher(self),
            Action::V3dPresetSwitcher => self.open_switcher_3d(false),
            Action::V3dViewportSwitcher => self.open_switcher_3d(true),
            Action::SchHighlightNet => sch_highlight::highlight_net_under_pointer(self),
            Action::SchHighlightNets => tools::start_highlight_nets(self),
            Action::SchClearHighlight => sch_highlight::clear(self),
            Action::FindNetInNavigator => net_navigator::find_net(self),
            Action::NextNetItem => net_navigator::step(self, true),
            Action::PreviousNetItem => net_navigator::step(self, false),
            Action::ToggleDesignBlocks => design_blocks::toggle(self),
            Action::AssignFootprints => self.open_footprint_assignment(),
            Action::PageSettings => {
                palette::open_form(self, if self.ui.view == View::Schematic { "schematic.set_page_settings" } else { "board.set_page_settings" });
                self.ui.palette_open = true;
                palette::form::check(self);
            }
            Action::SymbolAddToSchematic => {
                if let Some(lib_id) = self.symbol_editor.open.clone()
                    && self.sheets.is_some()
                {
                    self.set_view(View::Schematic);
                    tools::start_symbol_place(self, lib_id, false);
                }
            }
            Action::SymbolNewSymbol => crate::dialogs::sch::new_symbol::open(self),
            Action::SymbolSaveLibraryAs => {
                palette::open_form(self, "symbol_library.save_as");
                self.ui.palette_open = true;
                palette::form::check(self);
            }
            Action::Swap if self.ui.view == View::Symbol => {
                self.symbol_edit_selection("lib_item.swap", json!({}));
            }
            Action::Swap => {
                let ids: Vec<String> = self.shown_selection().iter().map(Kiid::to_string).collect();
                if ids.len() > 1 {
                    self.engine_call(Call { command: "item.swap".into(), args: json!({ "ids": ids }) });
                }
            }
            Action::SymbolPreviousUnit => self.step_symbol_unit(-1),
            Action::SymbolNextUnit => self.step_symbol_unit(1),
            Action::SymbolShowHiddenPins | Action::SymbolShowHiddenFields => {
                let prefs = &mut self.ui.symbol_editor;
                let flag = if a == Action::SymbolShowHiddenPins { &mut prefs.show_hidden_lib_pins } else { &mut prefs.show_hidden_lib_fields };
                *flag = !*flag;
                crate::dialogs::save_app_settings(new_symbol_editor_settings, &self.ui.symbol_editor);
                self.rebuild_symbol(false);
            }
            Action::SymbolShowElectricalTypes => {
                self.symbol_editor.hide_electrical_types = !self.symbol_editor.hide_electrical_types;
                self.ui.symbol_editor.show_pin_electrical_type = !self.symbol_editor.hide_electrical_types;
                crate::dialogs::save_app_settings(new_symbol_editor_settings, &self.ui.symbol_editor);
                self.rebuild_symbol(false);
            }
            Action::SymbolShowPinNumbers => self.symbol_editor.pin_numbers_forced = !self.symbol_editor.pin_numbers_forced,
            Action::SymbolPreviousSymbol => self.step_symbol(-1),
            Action::SymbolNextSymbol => self.step_symbol(1),
            Action::SymbolSyncedPins => self.symbol_editor.synced_pins = Some(!self.synced_pins_on()),
            Action::LibraryTreeToggle | Action::LibraryTreeHide => self.ui.library_tree_open = !self.ui.library_tree_open,
            Action::LibraryTreeSearch => {
                self.ui.library_tree_open = true;
                if self.ui.view == View::Footprint {
                    self.footprint_editor.focus = true;
                } else {
                    self.symbol_editor.focus = true;
                }
            }
            Action::LibraryPin | Action::LibraryUnpin => {
                let pinned = a == Action::LibraryPin;
                if self.ui.view == View::Footprint {
                    self.footprint_pin_library(pinned);
                } else {
                    self.symbol_pin_library(pinned);
                }
            }
            Action::NewTab | Action::NextTab | Action::PreviousTab | Action::SplitView | Action::SplitViewModel | Action::FullWidthPane | Action::ToggleBoardCheck | Action::ToggleBom | Action::CopyCircuit | Action::PasteCircuit => workspace::run(self, a),
            Action::ViewBoard => self.set_view(View::Board),
            Action::ViewSchematic => self.set_view(View::Schematic),
            Action::FootprintEditor => self.show_footprint_editor(),
            Action::ExportFootprint if self.ui.view == View::Footprint => self.footprint_editor.export_requested = true,
            Action::InsertFootprint if self.ui.view == View::Footprint => self.save_footprint_to_board(true),
            Action::ImportSheetGraphics => self.open_sheet_import(),
            Action::SyncSheetPins => sheet_sync::open_selected(self),
            Action::SyncAllSheetsPins => sheet_sync::open_all(self),
            Action::SymbolEditor => self.show_symbol_editor(),
            Action::EditLibFpInFpEditor => self.edit_library_footprint(),
            Action::EditLibSymbol => self.edit_library_symbol(),
            Action::GroupEnter => self.enter_group(),
            Action::GroupLeave => self.leave_group(true),
            Action::ClearSelection => tools::cancel(self),
            Action::Measure => tools::start_measure(self),
            Action::DrawMicrowaveLine => tools::start_microwave_line(self),
            Action::SelectionTool if self.ui.view == View::Gerber => self.run_gerbview(Action::SelectionTool),
            Action::SelectionTool => tools::selection_tool(self),
            Action::SelectRect => tools::set_lasso_mode(self, false),
            Action::SelectLasso => tools::set_lasso_mode(self, true),
            Action::SelectNet => tools::select_net(self),
            Action::SelectConnection => tools::select_connection(self),
            Action::BoardEdit(edit) => tools::edit_keys::run(self, edit),
            Action::SelectNode => tools::select_node(self),
            Action::RepeatItem if self.ui.view == View::Symbol => self.symbol_repeat_pin(),
            Action::RepeatItem => repeat::repeat(self),
            Action::SelectOnSchematic | Action::SelectOnPcb if self.shown_selection().is_empty() => {}
            Action::SelectOnSchematic => self.set_view(View::Schematic),
            Action::SelectOnPcb => self.set_view(View::Board),
            Action::SelectSameSheet => tools::select_same_sheet(self),
            Action::DeselectNet => tools::deselect_net(self),
            Action::SelectUnconnected => tools::select_unconnected(self),
            Action::GrabUnconnected => tools::grab_unconnected(self),
            Action::SelectionFilter => tools::toggle_filter(self),
            Action::Move => tools::start_move(self),
            Action::MoveIndividually => tools::start_move_individually(self),
            Action::MoveWithReference => tools::start_reference(self, false),
            Action::CopyWithReference => tools::start_reference(self, true),
            Action::Command(id) => self.run_kicad_action(id),
            Action::Skip => tools::skip(self),
            Action::PlacePin => tools::start_symbol_draw(self, tools::SymbolDrawKind::Pin),
            Action::SymbolRectangle if self.ui.view == View::Schematic => tools::start_sheet_draw(self, tools::SheetDrawKind::Rectangle),
            Action::SymbolCircle if self.ui.view == View::Schematic => tools::start_sheet_draw(self, tools::SheetDrawKind::Circle),
            Action::SymbolArc if self.ui.view == View::Schematic => tools::start_sheet_draw(self, tools::SheetDrawKind::Arc),
            Action::SymbolRectangle => tools::start_symbol_draw(self, tools::SymbolDrawKind::Rectangle),
            Action::SymbolCircle => tools::start_symbol_draw(self, tools::SymbolDrawKind::Circle),
            Action::SymbolArc => tools::start_symbol_draw(self, tools::SymbolDrawKind::Arc),
            Action::SymbolLines => tools::start_symbol_draw(self, tools::SymbolDrawKind::Polyline),
            Action::SymbolPolygon => tools::start_symbol_draw(self, tools::SymbolDrawKind::Polygon),
            Action::SymbolTextBox => tools::start_symbol_draw(self, tools::SymbolDrawKind::TextBox),
            Action::SymbolAnchor => tools::start_symbol_draw(self, tools::SymbolDrawKind::Anchor),
            Action::PlaceText => tools::start_symbol_draw(self, tools::SymbolDrawKind::Text),
            Action::DragKeep => tools::start_drag(self),
            Action::UnfoldBus => chooser::open_unfold(self),
            Action::PlaceDesignBlock => chooser::open_blocks(self, false),
            Action::PlaceLinkedDesignBlock => design_blocks::place_linked(self),
            Action::EditDesignBlockProperties => palette::open_form(self, "design_block.set_properties"),
            Action::DrawSheetFromBlock => chooser::open_blocks(self, true),
            Action::DrawBezier if self.ui.view == View::Symbol => tools::start_symbol_draw(self, tools::SymbolDrawKind::Bezier),
            Action::DrawBezier => tools::start_sheet_draw(self, tools::SheetDrawKind::Bezier),
            Action::DrawTextBox => tools::start_sheet_draw(self, tools::SheetDrawKind::TextBox),
            Action::DrawTable => tools::start_sheet_draw(self, tools::SheetDrawKind::Table),
            Action::DrawRuleArea => tools::start_sheet_draw(self, tools::SheetDrawKind::RuleArea),
            Action::PlaceImage => tools::start_sheet_draw(self, tools::SheetDrawKind::Image),
            Action::ImportSheet => tools::request_sheet_file(self, false),
            Action::DrawSheetFromFile => tools::request_sheet_file(self, true),
            Action::PlaceClassLabel => tools::start_sheet_draw(self, tools::SheetDrawKind::ClassLabel),
            Action::PlaceSheetPin => tools::start_sheet_draw(self, tools::SheetDrawKind::SheetPin),
            Action::PlaceNextUnit => tools::start_next_unit(self),
            Action::PlaceSymbol if self.ui.common.input_immediate_actions => chooser::open(self, false),
            Action::PlaceSymbol => tools::start_sheet_draw(self, tools::SheetDrawKind::Symbol),
            Action::PlaceSchText => tools::start_sheet_draw(self, tools::SheetDrawKind::Text),
            Action::DrawSheet => tools::start_sheet_draw(self, tools::SheetDrawKind::Sheet),
            Action::PlaceBusEntry => tools::start_sheet_draw(self, tools::SheetDrawKind::BusEntry),
            Action::PlacePower if self.ui.common.input_immediate_actions => chooser::open(self, true),
            Action::PlacePower => tools::start_sheet_draw(self, tools::SheetDrawKind::Power),
            Action::DrawWires => tools::start_sheet_draw(self, tools::SheetDrawKind::Wire),
            Action::DrawBuses => tools::start_sheet_draw(self, tools::SheetDrawKind::Bus),
            Action::DrawGraphicLines => tools::start_sheet_draw(self, tools::SheetDrawKind::Line),
            Action::PlaceJunction => tools::start_sheet_draw(self, tools::SheetDrawKind::Junction),
            Action::PlaceNoConnect => tools::start_sheet_draw(self, tools::SheetDrawKind::NoConnect),
            Action::PlaceLabel => tools::start_sheet_draw(self, tools::SheetDrawKind::Label),
            Action::PlaceGlobalLabel => tools::start_sheet_draw(self, tools::SheetDrawKind::GlobalLabel),
            Action::PlaceHierLabel => tools::start_sheet_draw(self, tools::SheetDrawKind::HierLabel),
            Action::SheetUndoSegment => self.run(Action::Delete),
            Action::SheetPosture | Action::SheetDeleteLastPoint | Action::SheetCloseOutline => {}
            Action::AnnotateAuto => self.ui.eeschema.annotation_automatic = !self.ui.eeschema.annotation_automatic,
            Action::DrillOrigin => tools::start_drill_origin(self),
            Action::GridSetOrigin => tools::start_grid_origin(self),
            Action::ZoomTool => tools::start_zoom_area(self),
            Action::GridResetOrigin => tools::reset_grid_origin(self),
            Action::DrillResetOrigin => tools::set_drill_origin(self, kelvin_engine::geom::V2::ZERO),
            Action::MagneticSnapActiveLayer | Action::MagneticSnapAllLayers | Action::MagneticSnapToggle => self.change_snap_mode(a),
            Action::CycleArcEditMode => tools::cycle_arc_edit_mode(self),
            Action::ArcKeepCenter => tools::set_arc_edit_mode(self, 0),
            Action::ArcKeepEndpoint => tools::set_arc_edit_mode(self, 1),
            Action::ArcKeepRadius => tools::set_arc_edit_mode(self, 2),
            Action::BoardLineModeFree | Action::BoardLineMode90 | Action::BoardLineMode45 | Action::BoardLineModeNext => self.change_angle_snap_mode(a),
            Action::LineModeFree | Action::LineMode90 | Action::LineMode45 | Action::LineModeNext => {
                let mode = match a {
                    Action::LineModeFree => 0,
                    Action::LineMode90 => 1,
                    Action::LineMode45 => 2,
                    _ => (self.ui.eeschema.drawing_line_mode + 1) % 3,
                };
                self.ui.eeschema.drawing_line_mode = mode;
                tools::refresh_sheet_draw(self);
            }
            Action::Rotate | Action::RotateCw | Action::MirrorH | Action::MirrorV if self.ui.view == View::Schematic => {
                let ids: Vec<String> = self.shown_selection().iter().map(Kiid::to_string).collect();
                if !ids.is_empty() {
                    let (command, extra) = match a {
                        Action::Rotate => ("item.rotate", json!({ "clockwise": false })),
                        Action::RotateCw => ("item.rotate", json!({ "clockwise": true })),
                        Action::MirrorH => ("item.mirror", json!({ "flip": "left_right" })),
                        _ => ("item.mirror", json!({ "flip": "top_bottom" })),
                    };
                    if !tools::turn(self, command, extra.clone()) {
                        let mut args = extra;
                        args["ids"] = json!(ids);
                        self.engine_call(Call { command: command.into(), args });
                    }
                }
            }
            Action::Rotate | Action::RotateCw | Action::MirrorH | Action::MirrorV if self.ui.view == View::Symbol => {
                let (command, extra) = match a {
                    Action::Rotate => ("lib_item.rotate", json!({ "direction": "ccw" })),
                    Action::RotateCw => ("lib_item.rotate", json!({ "direction": "cw" })),
                    Action::MirrorH => ("lib_item.mirror", json!({ "flip": "left_right" })),
                    _ => ("lib_item.mirror", json!({ "flip": "top_bottom" })),
                };
                if !tools::turn(self, command, extra.clone()) {
                    self.symbol_edit_selection(command, extra);
                }
            }
            Action::View3d if self.ui.view == View::Board3d => self.set_view(View::Board),
            Action::View3d => self.show_3d_view(),
            Action::ExportIdf | Action::ExportHyperlynx | Action::ExportVrml | Action::ExportSpecctraDsn => self.export_board(a),
            Action::GenerateGerbers => self.generate_gerbers(),
            Action::GenerateDrill | Action::GeneratePosition => self.fab_board(a),
            Action::GenerateD356 | Action::GenerateReport | Action::GeneratePcbBom | Action::ExportGencad | Action::ExportCmp => self.board_outputs(a),
            Action::ExportIpc2581 | Action::ExportOdb => self.board_files(a),
            Action::ExportStep => self.export_3d_model(),
            Action::CollectModels => self.collect_3d_models(),
            Action::Plot => self.plot(),
            Action::Print => self.print(),
            Action::GenerateBom => self.generate_bom(),
            Action::ExportNetlist => self.export_netlist(),
            Action::GenerateBomLegacy => self.open_bom_dialog(),
            Action::ImportNonKicadSchematic => self.import_non_kicad_schematic(),
            Action::OpenNonKicadBoard => self.open_non_kicad_board(),
            Action::SelectAll => {
                let ids = match (self.ui.view, &self.sheets) {
                    (View::Symbol, _) => self.symbol_editor.parts.iter().map(|p| p.id).collect(),
                    (View::Board | View::Footprint | View::Schematic, _) => {
                        let everything = tools::Area::Rect { lo: V2::new(i32::MIN, i32::MIN), hi: V2::new(i32::MAX, i32::MAX), touching: false };
                        tools::editor(self).area(self, &everything).into_iter().collect()
                    }
                    _ => self.doc.components.iter().filter_map(|c| c.footprint_id).collect(),
                };
                self.set_selection(ids);
            }
            Action::UnselectAll => self.set_selection(HashSet::new()),
            Action::HelpOnline | Action::GettingStarted | Action::GetInvolved | Action::Donate => self.open_help(a),
            Action::ReportBug => self.report_bug(),
            Action::Redo | Action::Cut | Action::Paste | Action::PasteSpecial if tools::moving(self) => bell::ring(),
            Action::Copy => self.request_clipboard(clipboard::Clip::Copy),
            Action::DrawSheetOnClipboard => self.request_clipboard(clipboard::Clip::SheetImage),
            Action::CopyAsText => self.request_clipboard(clipboard::Clip::CopyAsText),
            Action::Cut => self.request_clipboard(clipboard::Clip::Cut),
            Action::Paste => self.request_clipboard(clipboard::Clip::Paste),
            Action::PasteSpecial => self.request_clipboard(clipboard::Clip::PasteSpecial),
            Action::Delete if tools::moving(self) => tools::delete_moving(self),
            Action::Delete if self.ui.view == View::Symbol => {
                if self.symbol_edit_selection("lib_item.delete", json!({})) {
                    std::sync::Arc::make_mut(&mut self.selected).clear();
                }
            }
            Action::Delete => {
                let ids: Vec<String> = self.shown_selection().iter().map(Kiid::to_string).collect();
                if !ids.is_empty() {
                    std::sync::Arc::make_mut(&mut self.selected).clear();
                    let command = if self.ui.view == View::Footprint { "footprint_item.delete" } else { "item.delete" };
                    self.engine_call(Call { command: command.into(), args: json!({ "ids": ids }) });
                }
            }
            Action::Undo if tools::moving(self) => tools::cancel(self),
            Action::Undo => self.history(false),
            Action::Redo => self.history(true),
            Action::Save if self.ui.view == View::Footprint => self.save_open_footprint(),
            Action::Save if self.ui.view == View::Symbol => self.save_open_symbol(),
            Action::Save => project_less_save::save(self),
            Action::New => self.run(Action::NewProject),
            Action::Open => self.run(Action::OpenProject),
            Action::SaveAs => self.request_save_board(false),
            Action::SaveCopy => self.request_save_board(true),
            Action::QuitEditor => self.quit_editor(),
            Action::SaveAll => self.save_all(),
            Action::ShowSymbolBrowser if self.engine.is_some() => self.open_symbol_viewer(),
            Action::ShowFootprintBrowser if self.engine.is_some() => self.open_footprint_viewer(),
            Action::FootprintExportView if self.ui.view == View::Footprint => self.footprint_editor.view_png_requested = true,
            Action::FootprintExportView => self.toast("Export View as PNG", "Open a footprint in the footprint editor first.", false),
            Action::PreviousFootprint => self.iterate_footprint(-1),
            Action::NextFootprint => self.iterate_footprint(1),
            Action::FootprintAutoZoom => self.toggle_footprint_autozoom(),
            Action::FinishInteractive => tools::finish_interactive(self),
            Action::ExpandAll => self.expand_all_libraries(true),
            Action::CollapseAll => self.expand_all_libraries(false),
            Action::Revert => self.revert(),
            Action::ZoomFit => self.fit(self.ui.view, !self.ui.by_key),
            Action::ZoomRedraw => self.refresh(if self.ui.view == View::Board { BoardChange::Whole } else { BoardChange::None }),
            Action::ZoomFitObjects => self.zoom_to_objects(!self.ui.by_key),
            Action::ZoomSelection => self.zoom_to_selection(!self.ui.by_key),
            Action::ZoomIn | Action::ZoomOut => {
                let factor = self.zoom_step_factor(a == Action::ZoomIn);
                let pointer = self.ui.pointer.map(|point| [f64::from(point[0]), f64::from(point[1])]);
                let canvas = &mut self.canvases[view];
                let inside = pointer.filter(|point| point[0] >= 0.0 && point[1] >= 0.0 && point[0] <= canvas.viewport()[0] && point[1] <= canvas.viewport()[1]);
                let target = canvas.zoom_target(inside, factor, self.ui.common.input_center_on_zoom);
                if self.ui.by_key { canvas.jump_to(target) } else { canvas.fly_to(target, motion::MODERATE) }
                if self.ui.common.input_center_on_zoom {
                    let [width, height] = self.canvases[view].viewport();
                    self.warp_pointer([width as f32 / 2.0, height as f32 / 2.0]);
                }
            }
            Action::ToggleUnits => {
                self.doc.cursor.units = if self.doc.cursor.units == Units::Mm { self.imperial_unit } else { Units::Mm };
            }
            Action::InchUnits | Action::MilUnits | Action::MetricUnits => {
                let unit = match a {
                    Action::InchUnits => Units::Inch,
                    Action::MilUnits => Units::Mil,
                    _ => Units::Mm,
                };
                if unit != Units::Mm {
                    self.imperial_unit = unit;
                }
                self.doc.cursor.units = unit;
            }
            Action::ShowDatasheet => self.show_datasheet(),
            Action::ShowContextMenu => tools::show_context_menu(self),
            Action::CursorSmallCrosshairs => tools::set_cursor_mode(self, 0),
            Action::CursorFullCrosshairs => tools::set_cursor_mode(self, 1),
            Action::Cursor45Crosshairs => tools::set_cursor_mode(self, 2),
            Action::ToggleCursor => tools::toggle_cursor(self),
            Action::ToggleBoundingBoxes => tools::toggle_bounding_boxes(self),
            Action::TogglePolarCoords => match self.ui.view {
                View::Board => self.ui.pcbnew.editing_polar_coords ^= true,
                View::Footprint => self.ui.footprint_editor.editing_polar_coords ^= true,
                _ => {}
            },
            Action::ResetLocalCoordinates => {
                if self.ui.view != View::Board3d
                    && let Some(at) = tools::pointer_snapped(self)
                {
                    self.local_origins[self.ui.view.canvas()] = at;
                }
            }
            Action::ToggleGrid => tools::toggle_grid(self),
            Action::ToggleGridOverrides => tools::toggle_grid_overrides(self),
            Action::GridFast1 | Action::GridFast2 | Action::GridFastCycle => {
                let index = if matches!(self.ui.view, View::Board | View::Footprint) { BOARD } else { SHEET };
                let (first, second) = tools::window(self).map_or((0, 0), |window| (window.grid.fast_grid_1.max(0) as usize, window.grid.fast_grid_2.max(0) as usize));
                let target = match a {
                    Action::GridFast1 => first,
                    Action::GridFast2 => second,
                    _ if self.ui.grid[index] == first => second,
                    _ => first,
                };
                self.ui.grid[index] = target.min(self.ui.grids[index].len() - 1);
            }
            Action::PanUp | Action::PanDown | Action::PanLeft | Action::PanRight if self.ui.view != View::Board3d => {
                let step = 10.0 * self.grid() as f64;
                let canvas = &mut self.canvases[view];
                let mirror = if canvas.scene.mirror { -1.0 } else { 1.0 };
                let (dx, dy) = match a {
                    Action::PanUp => (0.0, -step),
                    Action::PanDown => (0.0, step),
                    Action::PanLeft => (-mirror * step, 0.0),
                    _ => (mirror * step, 0.0),
                };
                canvas.jump_to(([canvas.center[0] + dx, canvas.center[1] + dy], canvas.points_per_nm));
            }
            Action::CursorStep(dx, dy, fast) if self.ui.view != View::Board3d => {
                tools::arrow_key(self, dx, dy, fast);
                let step = self.grid() as f64 * if fast { 10.0 } else { 1.0 };
                let [width, height] = self.canvases[view].viewport();
                let point = self.ui.pointer.unwrap_or([width as f32 / 2.0, height as f32 / 2.0]);
                let mirror = if self.canvases[view].scene.mirror { -1.0 } else { 1.0 };
                let from = self.canvases[view].world_at([f64::from(point[0]), f64::from(point[1])]);
                let moved = V2::new((from[0] + mirror * f64::from(dx) * step).round() as i32, (from[1] + f64::from(dy) * step).round() as i32);
                self.ui.pointer = Some(tools::screen(self, moved));
                let to = tools::pointer_snapped(self).unwrap_or(moved);
                let mut at = tools::screen(self, to);
                if at[0] < 0.0 || at[1] < 0.0 || f64::from(at[0]) > width || f64::from(at[1]) > height {
                    let canvas = &mut self.canvases[view];
                    canvas.jump_to(([canvas.center[0] + mirror * f64::from(dx) * step, canvas.center[1] + f64::from(dy) * step], canvas.points_per_nm));
                    at = tools::screen(self, to);
                }
                self.warp_pointer(at);
                self.tools.keyed = Some(at);
                tools::moved(self, at, &mut Tx::default());
            }
            Action::CursorClick | Action::CursorDblClick if self.ui.view != View::Board3d => tools::click_at_cursor(self, a == Action::CursorDblClick),
            Action::CenterOnCursor if self.ui.view != View::Board3d => {
                if let Some(at) = tools::pointer_snapped(self) {
                    let canvas = &mut self.canvases[view];
                    canvas.jump_to(([f64::from(at.x), f64::from(at.y)], canvas.points_per_nm));
                }
            }
            Action::CenterSelection if self.ui.view != View::Board3d => {
                if let Some((lo, hi)) = self.selection_bounds() {
                    let canvas = &mut self.canvases[view];
                    canvas.jump_to((
                        [(f64::from(lo.x) + f64::from(hi.x)) / 2.0, (f64::from(lo.y) + f64::from(hi.y)) / 2.0],
                        canvas.points_per_nm,
                    ));
                }
            }
            Action::GridNext | Action::GridPrev => {
                let n = self.ui.grids[view].len();
                let step = if a == Action::GridNext { 1 } else { n - 1 };
                self.ui.grid[view] = (self.ui.grid[view] + step) % n;
            }
            Action::LayerInner(n) => {
                let layer = LayerId(2 + 2 * n);
                if self.doc.active_layer != layer && self.copper().len() >= usize::from(n) + 2 {
                    self.doc.active_layer = layer;
                    self.layer_changed();
                }
            }
            Action::TrackLayerNext => self.change_track_layer(1),
            Action::TrackLayerPrev => self.change_track_layer(-1),
            Action::LayerNext | Action::LayerPrev | Action::LayerTop | Action::LayerBottom | Action::LayerToggle => {
                match a {
                    Action::LayerNext => self.step_layer(1),
                    Action::LayerPrev => self.step_layer(-1),
                    Action::LayerTop => self.doc.active_layer = LayerId::F_CU,
                    Action::LayerBottom => self.doc.active_layer = LayerId::B_CU,
                    _ => {
                        let pair = self.engine.as_ref().map(|engine| engine.route_layer_pairs().current_layer_pair());
                        let (top, bottom) = pair.map_or((LayerId::F_CU, LayerId::B_CU), |pair| (LayerId(pair.layer_a.0 as u8), LayerId(pair.layer_b.0 as u8)));
                        self.doc.active_layer = if self.doc.active_layer == top { bottom } else { top };
                    }
                }
                self.layer_changed();
            }
            Action::OpacityUp | Action::OpacityDown => {
                if self.rebuilding.is_some() {
                    self.finish_board_rebuild();
                }
                let layer = i32::from(self.doc.active_layer.0);
                let stepped = self.pcb.as_mut().is_some_and(|pcb| pcb.step_layer_alpha(&mut self.canvases[BOARD].scene, layer, a == Action::OpacityUp));
                if stepped {
                    self.read_layer_alphas();
                }
            }
            Action::CycleLayerColors => {
                let palettes = self.layer_palettes();
                let i = palettes.iter().position(|&p| p == self.ui.layer_colors).unwrap_or(0);
                self.ui.layer_colors = palettes[(i + 1) % palettes.len()];
                self.rebuild_sheet();
                self.rebuild_symbol(false);
                self.show_layers();
                self.show_gerbers();
                let name = self.ui.layer_colors.name();
                self.toast("Layer colours", format!("{name}. The interface colours stay the same."), false);
            }
            Action::EnterSheet => {
                let target = match (&self.sheets, self.selected.iter().next()) {
                    (Some(sheets), Some(&id)) if self.selected.len() == 1 => sheets.child(id),
                    _ => None,
                };
                if let Some(index) = target {
                    self.go_to_sheet(index);
                }
            }
            Action::LeaveSheet | Action::SheetUp => {
                if let Some(index) = self.sheets.as_ref().and_then(Sheets::parent) {
                    self.go_to_sheet(index);
                }
            }
            Action::SheetBack => self.navigate(Sheets::back),
            Action::SheetForward => self.navigate(Sheets::forward),
            Action::SheetPrevious | Action::SheetNext => {
                let step = if a == Action::SheetNext { 1 } else { -1 };
                if let Some(index) = self.sheets.as_ref().and_then(|s| s.by_page(step)) {
                    self.go_to_sheet(index);
                }
            }
            Action::AcceptProposal if self.proposal_stale() => self.toast("This proposal no longer applies", "Dismiss it, or ask the agent to propose it again.", false),
            Action::AcceptProposal => self.settle_proposal(true),
            Action::AgentBar => agentbar::toggle(self),
            Action::StopAgent => agentbar::stop(self),
            Action::RejectProposal => self.settle_proposal(false),
            Action::ProjectManager
            | Action::NewProject
            | Action::CloneProject
            | Action::OpenProject
            | Action::CloseProject
            | Action::OpenDemoProject
            | Action::ArchiveProject
            | Action::UnarchiveProject
            | Action::BrowseProject
            | Action::NewJobset
            | Action::OpenJobset
            | Action::ManagerSymbolEditor
            | Action::ManagerFootprintEditor
            | Action::OpenTextEditor
            | Action::EditDrawingSheet
            | Action::EditSchematic
            | Action::EditPcb
            | Action::ManagerCalculator => crate::project_manager::run(self, a),
            Action::DrcRuleEditor => self.open_rule_editor(),
            Action::SymbolFieldsTable => self.open_fields_table(),
            Action::ShowSimulator => self.open_simulator(),
            Action::SimProbe => tools::start_probe(self),
            Action::SimTune => tools::start_tune(self),
            Action::SimNewTab => self.simulator_analysis_open(true),
            Action::ZoomInHorizontally => self.simulator_plot_zoom(true, false, true),
            Action::ZoomOutHorizontally => self.simulator_plot_zoom(true, false, false),
            Action::ZoomInVertically => self.simulator_plot_zoom(false, true, true),
            Action::ZoomOutVertically => self.simulator_plot_zoom(false, true, false),
            Action::ZoomUndo => self.simulator_zoom_undo(),
            Action::ZoomRedo => self.simulator_zoom_redo(),
            Action::SimEditAnalysis => self.simulator_analysis_open(false),
            Action::SimSaveWorkbook => self.simulator_save_workbook(),
            Action::SimSaveWorkbookAs => {
                if let Some(simulator) = self.simulator.as_mut() {
                    simulator.save_as_requested = true;
                }
            }
            Action::VersionControl | Action::LocalHistory | Action::RestoreLocalHistory => self.vcs_toggle(crate::vcs::Section::Changes),
            Action::SwitchKeymap => {
                let preset = if self.keymap.preset == Preset::Kelvin { Preset::KiCad } else { Preset::Kelvin };
                self.keymap = Keymap::new(preset);
                self.toast("Keymap", format!("{}. Every tooltip and hint follows it.", preset.name()), false);
            }
            Action::RunDrc => self.run_drc(),
            Action::InspectClearance => self.inspect_clearance(),
            Action::InspectConstraints => self.inspect_constraints(),
            Action::DiffFootprint => self.diff_selected_footprint(),
            Action::BoardStatistics => self.open_board_statistics(),
            Action::EmbeddedFiles => self.open_embedded_files(),
            Action::ShowBusSyntaxHelp => self.show_bus_syntax_help(),
            Action::ConvertImage => self.open_image_converter(),
            Action::PluginContentManager => self.open_pcm(),
            Action::OpenPluginDirectory => self.open_plugin_directory(),
            Action::RefreshPlugins => self.refresh_plugins(),
            Action::ShowPythonConsole => self.toggle_python_console(),
            Action::ToggleRemoteSymbols => self.toggle_remote_panel(),
            Action::OpenPreferences => self.open_preferences(),
            Action::EditGrids => self.edit_grids(),
            Action::SelectLibTreeColumns => chooser_columns::open(self),
            Action::ManageSymbolLibraries => self.open_library_tables(kelvin_engine::library::LibraryKind::Symbol),
            Action::ManageFootprintLibraries => self.open_library_tables(kelvin_engine::library::LibraryKind::Footprint),
            Action::ManageDesignBlockLibraries => self.open_library_tables(crate::library_tables::TableKind::DesignBlock),
            Action::ConfigurePaths => self.open_configure_paths(),
            Action::EditAdvancedConfig => self.open_edit_advanced_config(),
            Action::ImportNetlist => crate::dialogs::open(self, &crate::dialogs::pcb::IMPORT_NETLIST),
            Action::UpdatePcbFromSchematic => crate::dialogs::open(self, &crate::dialogs::pcb::UPDATE_PCB),
            Action::UpdateSchematicFromPcb => crate::dialogs::open(self, &crate::dialogs::sch::UPDATE_FROM_PCB),
            Action::RescueSymbols => crate::dialogs::sch::open_rescue(self),
            Action::ToggleOverrideItemColors => self.toggle_override_item_colors(),
            Action::RemapSymbols => crate::dialogs::open(self, &crate::dialogs::sch::REMAP_SYMBOLS),
            Action::DiffSymbol => self.diff_selected_symbol(),
            Action::Hotkeys => palette::hotkeys::open(self),
            Action::About => palette::about::open(self),
            Action::AppearanceLight => self.set_appearance_of_app(crate::theme::Appearance::Porcelain),
            Action::AppearanceDark => self.set_appearance_of_app(crate::theme::Appearance::Cold),
            Action::HighContrastToggle => self.toggle_high_contrast(),
            Action::HighContrastCycle => self.cycle_high_contrast(),
            Action::FlipBoard => self.flip_board(),
            Action::SketchPads
            | Action::SketchVias
            | Action::SketchTracks
            | Action::SketchGraphics
            | Action::SketchText
            | Action::ShowPadNumbers
            | Action::ZoneFilled
            | Action::ZoneOutline
            | Action::ZoneFractured
            | Action::ZoneTriangulated
            | Action::ZoneToggle => self.display_mode(a),
            Action::BoardSetup => self.open_setup(crate::setup::Kind::Board),
            Action::GridOrigin => crate::dialogs::open(self, &crate::dialogs::pcb::GRID_ORIGIN),
            Action::MoveExact => crate::dialogs::open(self, &crate::dialogs::pcb::MOVE_EXACT),
            Action::PositionRelative => crate::dialogs::open(self, &crate::dialogs::pcb::POSITION_RELATIVE),
            Action::InteractiveOffset => tools::start_offset(self),
            Action::CreateArray => crate::dialogs::open(self, &crate::dialogs::pcb::CREATE_ARRAY),
            Action::EditTextAndGraphics if self.ui.view == View::Footprint => crate::dialogs::open(self, &crate::dialogs::pcb::EDIT_TEXT_AND_GRAPHICS_FOOTPRINT),
            Action::EditTextAndGraphics => crate::dialogs::open(self, &crate::dialogs::pcb::EDIT_TEXT_AND_GRAPHICS),
            Action::DeleteItems => crate::dialogs::open(self, &crate::dialogs::pcb::DELETE_ITEMS),
            Action::SwapLayers => crate::dialogs::open(self, &crate::dialogs::pcb::SWAP_LAYERS),
            Action::EditTracksAndVias => crate::dialogs::open(self, &crate::dialogs::pcb::EDIT_TRACKS_AND_VIAS),
            Action::EditTeardrops => crate::dialogs::open(self, &crate::dialogs::pcb::TEARDROPS),
            Action::RemoveUnusedPads => crate::dialogs::open(self, &crate::dialogs::pcb::UNUSED_PADS),
            Action::UpdateFootprints => crate::dialogs::open(self, &crate::dialogs::pcb::UPDATE_FOOTPRINTS),
            Action::ChangeFootprints => crate::dialogs::open(self, &crate::dialogs::pcb::CHANGE_FOOTPRINTS),
            Action::FilterSelectedItems => crate::dialogs::open(self, &crate::dialogs::pcb::FILTER_SELECTION),
            Action::ConvertToZone => crate::dialogs::pcb::open_convert_to_zone(self),
            Action::ZoneManager => crate::dialogs::open(self, &crate::dialogs::pcb::ZONE_MANAGER),
            Action::GeneratorsManager => self.open_generators_dialog(),
            Action::Reannotate => crate::dialogs::open(self, &crate::dialogs::pcb::REANNOTATE),
            Action::FootprintAssociations => {
                crate::dialogs::open(self, &crate::dialogs::pcb::FOOTPRINT_ASSOCIATIONS);
                if self.palette.form.is_some() {
                    palette::form::apply(self);
                }
            }
            Action::CleanupGraphics if self.ui.view == View::Footprint => crate::dialogs::open(self, &crate::dialogs::pcb::CLEANUP_GRAPHICS_FOOTPRINT),
            Action::CleanupGraphics => crate::dialogs::open(self, &crate::dialogs::pcb::CLEANUP_GRAPHICS),
            Action::CleanupTracks => crate::dialogs::open(self, &crate::dialogs::pcb::CLEANUP_TRACKS_AND_VIAS),
            Action::OutsetItems => crate::dialogs::open(self, &crate::dialogs::pcb::OUTSET),
            Action::PushPadSettings => self.push_pad_settings(),
            Action::FootprintProperties => self.footprint_properties(),
            Action::FootprintChecker => self.footprint_checker(),
            Action::GetAndMoveFootprint => crate::dialogs::open(self, &crate::dialogs::pcb::GET_FOOTPRINT),
            Action::Annotate => crate::dialogs::open(self, &crate::dialogs::sch::ANNOTATE),
            Action::UpdateSymbols => crate::dialogs::open(self, &crate::dialogs::sch::UPDATE_SYMBOLS),
            Action::ChangeSymbols => crate::dialogs::open(self, &crate::dialogs::sch::CHANGE_SYMBOLS),
            Action::IncrementAnnotations => crate::dialogs::open(self, &crate::dialogs::sch::INCREMENT),
            Action::AssignNetclass | Action::BoardAssignNetclass => crate::dialogs::sch::assign_netclass::open(self),
            Action::SchEditTextAndGraphics => crate::dialogs::open(self, &crate::dialogs::sch::SCH_EDIT_TEXT_AND_GRAPHICS),
            Action::SymbolPinTable => self.open_pin_table(),
            Action::SymbolUpdateFields => crate::dialogs::sch::update_symbol_fields::open(self),
            Action::EditWithSymbolEditor => self.edit_schematic_symbol(),
            Action::SymbolChecker => self.open_symbol_checker(),
            Action::SymbolProperties => self.open_lib_properties(),
            Action::PadTable => self.open_pad_table(),
            Action::EditSymbolLibraryLinks => self.open_lib_links(),
            Action::SymbolLibraryFieldsTable => self.open_lib_fields(false),
            Action::SymbolRelatedLibraryFieldsTable => self.open_lib_fields(true),
            Action::GroupProperties => crate::dialogs::pcb::group_properties::open(self),
            Action::SymbolExportView => self.symbol_editor.view_png_requested = true,
            Action::SymbolExportSvg => self.symbol_editor.svg_requested = true,
            Action::SymbolImportSymbol => self.symbol_editor.import_requested = true,
            Action::FindAndReplace => find_bar::open_replacing(self),
            Action::FindNext if self.ui.view == View::Board => find_bar::step(self, true),
            Action::FindPrevious if self.ui.view == View::Board => find_bar::step(self, false),
            Action::FindNext => crate::dialogs::sch::find::next(self, false),
            Action::ReplaceAndFindNext => crate::dialogs::sch::find::replace_and_find_next(self),
            Action::ReplaceAll => crate::dialogs::sch::find::replace_all(self),
            Action::FindPrevious => crate::dialogs::sch::find::next(self, true),
            Action::FindNextMarker => crate::dialogs::sch::find::next_marker(self),
            Action::SchematicSetup => self.open_setup(crate::setup::Kind::Schematic),
            Action::DsInspector | Action::DsPreviewSettings | Action::DsNormalMode | Action::DsEditMode | Action::DsAppend => {}
            Action::ShowCalculator => {
                self.ui.palette_open = false;
                self.calculator = self.calculator.is_none().then(|| Box::new(crate::calculator::Calculator::new(None, false)));
            }
            gerber => self.run_gerbview(gerber),
        }
    }

    fn update_readouts(&mut self) {
        if self.ui.view == View::Board3d {
            self.read_3d_status();
            return;
        }
        let (index, unit_nm) = match self.ui.view {
            View::Board | View::Board3d => (BOARD, 1.0),
            View::Schematic => (SHEET, 100.0),
            View::Gerber => (GERBER, 10.0),
            View::Footprint => (FOOTPRINT, 1.0),
            View::Symbol => (SYMBOL, 100.0),
        };
        let canvas = &self.canvases[index];
        let units = self.doc.cursor.units;
        let cursor = match (self.ui.pointer, &self.opening) {
            (Some(p), opening) if matches!(opening, Opening::Ready) || self.ui.view == View::Gerber => {
                let w = canvas.world_at([f64::from(p[0]), f64::from(p[1])]);
                let mirror = if index == BOARD && self.appearance.flipped { -1.0 } else { 1.0 };
                let shown = self.display_origin_transforms();
                let [shown_x, shown_y] = shown.to_display_abs([w[0] * unit_nm * mirror, w[1] * unit_nm]);
                let (x, unit) = length(shown_x.round() as i64, units);
                let y = length(shown_y.round() as i64, units).0;
                let origin = self.local_origins[index];
                let polar = match self.ui.view {
                    View::Board => self.ui.pcbnew.editing_polar_coords,
                    View::Footprint => self.ui.footprint_editor.editing_polar_coords,
                    _ => false,
                };
                if polar {
                    let [dx, dy] = shown.to_display_rel([(w[0] - f64::from(origin.x)) * unit_nm * mirror, (w[1] - f64::from(origin.y)) * unit_nm]);
                    let theta = (-dy).atan2(dx).to_degrees();
                    format!("X {x}  Y {y}  {unit}  r {}  theta {theta:.3}", length(dx.hypot(dy).round() as i64, units).0)
                } else if origin != V2::ZERO {
                    let [dx, dy] = shown.to_display_rel([(w[0] * unit_nm - f64::from(origin.x) * unit_nm) * mirror, w[1] * unit_nm - f64::from(origin.y) * unit_nm]);
                    format!("X {x}  Y {y}  {unit}  dx {}  dy {}", length(dx.round() as i64, units).0, length(dy.round() as i64, units).0)
                } else {
                    format!("X {x}  Y {y}  {unit}")
                }
            }
            _ => String::new(),
        };
        self.cursor.set(cursor);
        let one_to_one = POINTS_PER_INCH / 25.4e6 * unit_nm;
        self.zoom.set(format!("{:.0}%", canvas.points_per_nm / one_to_one * 100.0));
    }

    pub fn local_origin(&self) -> V2 {
        self.local_origins[self.ui.view.canvas()]
    }

    pub fn grid(&self) -> i64 {
        let index = grid_slot(self.ui.view);
        self.ui.grids[index].get(self.ui.grid[index]).copied().unwrap_or(0)
    }
}

pub fn grid_slot(view: View) -> usize {
    match view {
        View::Board | View::Footprint => BOARD,
        View::Gerber => GERBER,
        _ => SHEET,
    }
}

pub fn after_frame(rt: &mut rune::Runtime<State>, adapter: u64) {
    let presses = rt.pressed_and_typed();
    let adapter_before = std::mem::replace(&mut rt.state.adapter, adapter);
    let covered = rt.state.cover_picture.is_some();
    frame_drawn(&mut rt.state, presses);
    let undrawn = matches!(&rt.state.opening, Opening::Loading { picture, .. } if picture.shown.is_some() && !picture.drawn);
    if undrawn && rt.elements().iter().any(|element| element.key.as_deref() == Some("first-picture")) {
        if let Opening::Loading { picture, .. } = &mut rt.state.opening {
            picture.drawn = true;
        }
        kelvin_engine::trace::mark("first picture: shown");
    }
    if adapter_before != adapter || (covered && rt.state.cover_picture.is_none()) {
        rt.invalidate();
    }
}

pub fn frame_drawn(s: &mut State, presses: u64) {
    let presses_before = std::mem::replace(&mut s.presses_seen, presses);
    match &mut s.opening {
        Opening::Ready => {}
        Opening::Loading { picture, .. } => {
            picture.presses.get_or_insert(presses);
            return;
        }
        _ => return,
    }
    if let Some(pcb) = s.pcb.as_mut() {
        pcb.start_pick_fill();
    }
    if s.canvases[BOARD].drawn_whole {
        s.cover_picture = None;
    }
    let untouched = s.ui.view == View::Board && s.selected.is_empty() && s.engine.as_ref().is_some_and(|engine| engine.modified().is_empty());
    let applied = s.connecting.is_none() && s.rebuilding.is_none() && s.board_waiting.is_none();
    match &mut s.canvases[BOARD].capture {
        Some(capture) if untouched && capture.presses.unwrap_or(presses_before) == presses => {
            capture.presses = Some(presses);
            capture.settled = applied;
        }
        capture => *capture = None,
    }
    if s.first_frame {
        return;
    }
    s.first_frame = true;
    kelvin_engine::cache::release_writes();
    #[cfg(feature = "mem-probe")]
    crate::kprobe::first_full_frame();
    if let Some(started) = STARTED.get() {
        eprintln!("kelvin: first full frame {:.0} ms after start, board upload {:.1} ms", started.elapsed().as_secs_f64() * 1000.0, s.canvases[BOARD].timing.upload_cpu_ms);
        kelvin_engine::trace::mark("first full frame");
    }
}

fn key_beside_rebuild(s: &State, ev: &KeyEvent, tx: &Tx) -> bool {
    if s.tools.active.is_some() {
        return false;
    }
    let shown_board_current = || match (&s.pcb, s.engine.as_ref().and_then(|e| e.design().board.as_ref())) {
        (Some(pcb), Some((_, board))) if s.ui.view == View::Board => match s.shown_selection()[..] {
            [] => false,
            _ if pcb.indexes_board(board) => true,
            [id] => pcb::top_level(board, id) && s.selected.iter().all(|&other| other == id || s.doc.components.iter().any(|c| c.symbols.iter().any(|r| r.id == other))),
            _ => false,
        },
        _ => false,
    };
    let mut candidates = s.keymap.actions(ev, tx, s.area());
    if s.tools.active.is_none() {
        candidates.retain(|action| !matches!(action, Action::RouteUndoSegment | Action::DrawDeleteLastPoint));
    }
    if candidates.first() == Some(&Action::Delete) {
        candidates.truncate(1);
    }
    match candidates.as_slice() {
        [Action::Undo | Action::Redo] => true,
        [Action::HighContrastToggle | Action::HighContrastCycle | Action::LayerNext | Action::LayerPrev | Action::LayerTop | Action::LayerBottom] => s.ui.view == View::Board,
        [action] => edit_tail::defers(*action) && shown_board_current(),
        _ => false,
    }
}

pub fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.end_intro() {
        return true;
    }
    if !modal_open(s) && !s.confirm.is_open() && let Some(taken) = crate::vcs::compare::on_key(s, ev, tx) {
        return taken;
    }
    if palette::menu::bar_key(s, ev, tx) {
        return true;
    }
    s.finish_edit();
    if !key_beside_rebuild(s, ev, tx) {
        s.finish_board_rebuild();
    }
    if confirm::on_key(s, ev, tx) {
        return true;
    }
    if viewer3d::switcher::on_key(s, ev, tx) {
        return true;
    }
    if let Some(calculator) = s.calculator.as_mut() {
        if ev.key != rune::Key::Escape {
            return false;
        }
        if calculator.menu.take().is_none() && !calculator.standalone {
            s.calculator = None;
        }
        return true;
    }
    let modal = modal_open(s);
    if ev.key == rune::Key::Escape && !modal && !s.ui.palette_open && s.native.running() {
        s.cancel_plugin_run();
        return true;
    }
    if ev.key == rune::Key::Escape && !modal && !s.ui.palette_open && tx.focused().is_some_and(|key| !key.starts_with("canvas")) && let Some(canvas) = canvas_key(s) {
        tx.focus(canvas, tx.focus_visible());
        return true;
    }
    let plain_tab = ev.key == rune::Key::Tab && !ev.mods.ctrl && !ev.mods.alt && !ev.mods.cmd;
    let tab_is_a_tool_key = s.tools.active.is_some()
        || s.appearance.switcher.is_some()
        || (s.ui.view == View::Schematic && s.net_navigator.is_some())
        || (ev.mods.shift && s.ui.view == View::Board && !layers_panel::viewports::mru(s).is_empty());
    if plain_tab && (!tab_is_a_tool_key || tx.focused().is_some_and(|key| !key.starts_with("canvas"))) {
        return false;
    }
    s.auto_repeat.released();
    if !s.ui.palette_open && !modal && ev.key != rune::Key::Escape && s.auto_repeat.stale(&ev.key, tools::now_ms() as i64) {
        return true;
    }
    if !s.ui.palette_open && !modal && tools::on_key(s, ev, tx) {
        return true;
    }
    let candidates = s.keymap.actions(ev, tx, s.area());
    let Some(a) = candidates.iter().copied().find(|a| palette::disabled(s, &palette::Target::Command(*a)).is_none()).or_else(|| candidates.first().copied()) else { return false };
    if (s.ui.palette_open && a != Action::Palette) || modal {
        return false;
    }
    tx.instant();
    let idle = s.tools.active.is_none();
    s.run_deferred(a);
    if idle {
        tools::prime(s, tx);
    }
    tools::hint::watch(s);
    if s.edit_tail.is_some() || s.away.is_some() {
        tx.live_only();
    }
    true
}

fn board_only(engine: &Engine, diff: &Diff) -> bool {
    let design = engine.design();
    let Some(_) = &design.board else { return false };
    let name = design.name(DocId::Board);
    diff.added.iter().chain(&diff.removed).chain(&diff.modified).all(|change| change.document == name)
}

fn board_change(engine: &Engine, diff: &Diff) -> BoardChange {
    let design = engine.design();
    let Some(_) = &design.board else { return BoardChange::None };
    let name = design.name(DocId::Board);
    let project = engine.project.as_ref().and_then(|project| project.path.file_name()).map(|name| name.to_string_lossy().into_owned());
    let all = || diff.added.iter().chain(&diff.removed).chain(&diff.modified);
    if !all().any(|change| change.document == name || project.as_deref() == Some(change.document.as_str())) {
        return BoardChange::None;
    }
    if project.as_deref().is_some_and(|project| all().any(|change| change.document == project)) {
        return BoardChange::Whole;
    }
    let ids: Option<Vec<Kiid>> = all().filter(|change| change.document == name).map(|change| Kiid::parse(&change.id)).collect();
    ids.map_or(BoardChange::Whole, BoardChange::Items)
}

fn built_document(engine: &Engine, paths: &[String], shown: Option<&kelvin_engine::pcb::board::Board>, components: Vec<model::ComponentEntry>, nets: Vec<model::NetEntry>, classes: &mut Option<model::NetClassCache>) -> (Document, Option<std::sync::Arc<kelvin_engine::pcb::board::Board>>) {
    let board_now = engine.design().board_snapshot();
    let (kept, kept_nets) = match (shown, &board_now) {
        (Some(old), Some(new)) => (model::kept_components(old, new, components), model::kept_nets(old, new, nets)),
        _ => (None, None),
    };
    (Document::from_engine_keeping(engine, paths, kept, kept_nets, classes), board_now)
}

fn fresh_sheets(old: &mut Sheets, schematic: &kelvin_engine::sch::hierarchy::Schematic, project: Option<&kelvin_engine::project::Project>) -> Sheets {
    let mut fresh = Sheets::new(schematic, project);
    let path = &old.entries[old.current].path;
    let kept = fresh.entries.iter().position(|e| e.path == *path);
    fresh.current = kept.unwrap_or(0);
    fresh.displaced = old.displaced || kept.is_none();
    if fresh.entries == old.entries {
        fresh.back = std::mem::take(&mut old.back);
        fresh.forward = std::mem::take(&mut old.forward);
    }
    fresh.markers = std::mem::take(&mut old.markers);
    fresh.status_text = old.status_text.take();
    fresh.bus_members = old.bus_members;
    fresh.views = std::mem::take(&mut old.views);
    fresh.pixels_per_point = old.pixels_per_point;
    fresh.highlight(schematic, std::mem::take(&mut old.highlighted));
    fresh.set_operating_points(schematic, std::mem::take(&mut old.op_values));
    fresh
}

fn sheet_scene(sheets: &mut Sheets, design: &kelvin_engine::core::Design, project: Option<&kelvin_engine::project::Project>, zoom: f64, colors: Vec<(i32, Color4d)>, eeschema: &EeschemaSettings) -> Scene {
    sheets.zoom = zoom;
    let file = project.and_then(|project| project.schematic_drawing_sheet_file.clone());
    if file != sheets.drawing_sheet_file {
        sheets.drawing_sheet = design.drawing_sheet.clone();
        sheets.drawing_sheet_file = file;
    }
    sheets.build(design, colors, eeschema)
}

fn carry_over(mut pcb: Option<Box<Pcb>>, scene: &mut Scene, board: &std::sync::Arc<kelvin_engine::pcb::board::Board>, change: &BoardChange, carried: impl FnOnce(&mut Pcb, &mut Scene)) -> (Option<Box<Pcb>>, Option<pcb::Carry>) {
    if let Some(old) = &pcb {
        old.stop_fill();
    }
    let carry = match (change, pcb.as_mut()) {
        (BoardChange::Items(ids), Some(old)) => old.carry(board, ids, scene),
        _ => None,
    };
    match (carry, pcb) {
        (Some(carry), mut old) => {
            if let Some(shown) = old.as_mut() {
                carried(shown, scene);
            }
            (old, Some(carry))
        }
        (None, Some(mut old)) => {
            let carry = match change {
                BoardChange::Items(ids) => Some(old.hand_over(scene, board, ids)),
                _ => {
                    old.hide_removed(scene, board);
                    None
                }
            };
            carried(&mut old, scene);
            drop_later(old);
            (None, carry)
        }
        (None, None) => (None, None),
    }
}

pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let compared = s.compare_tick(now, tx);
    poll_shell(s, now, tx) || compared
}

pub(crate) fn scroll_settings(s: &State) -> kelvin_app::canvas::Scroll {
    stage::scroll(s)
}

fn poll_shell(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    if s.ds.is_some() {
        return drawing_sheet_editor::poll(s, now, tx);
    }
    crate::intro::poll(s, now, tx);
    let restyled = s.follow_system_appearance();
    s.ui.now = now;
    if s.engine_running() {
        s.hand_shown_board_over();
        return s.show_first_sheet();
    }
    let queued = s.next_step.is_some();
    if s.run_queued() {
        return true;
    }
    let toasts_before = (s.ui.toasts.len(), s.ui.next_toast);
    let finished = (s.take_engine_back() || s.finish_edit()) | queued | leaving::after_the_command(s);
    let opened = s.take_opened(now);
    if opened {
        tx.animated();
    }
    let connected = s.take_rebuilt() | s.take_connected() | s.take_libraries() | s.take_part() | tools::select::take_pick(s, tx) | tools::take_courtyards(s);
    s.take_preferences_reveal(tx);
    if let Some(point) = s.pointer_warp.take() {
        tx.warp_pointer(point);
    }
    if let Some(clipped) = s.canvases.iter_mut().find_map(|c| c.timing.clipped.take()) {
        s.toast("Layer too large to draw", format!("Layer {} holds {} primitives; the GPU draws the first {}.", clipped.layer, clipped.primitives, clipped.room), false);
    }
    let copied = s.take_clipboard(tx) | s.take_footprint_export(tx) | s.take_workbook_save_as(tx) | s.take_symbol_svg(tx) | s.take_symbol_import(tx) | s.take_symbol_view_png(tx) | s.take_footprint_view_png(tx) | s.take_append_board(tx) | s.take_migrate_3d_file(tx) | s.take_datasheet_choice(tx) | s.take_save_board(tx) | tools::take_sheet_file(s, tx) | drawing_sheet_editor::take_save_as(s, tx);
    let checked = s.take_check(tx) | s.take_simulation(tx) | s.take_footprints(tx) | s.take_autoplace(tx);
    let versioned = s.take_saved() | s.poll_backup() | s.vcs_take() | s.vcs_tick() | s.autosave_tick(now) | find_bar::poll(s) | s.take_zone_fill() | s.catch_up_sheet_emphasis() | tools::take_autoroute(s) | s.poll_stand_in_note() | workspace::poll(s, now);
    let asked = crate::project_manager::poll(s, now, tx) | s.take_python_check() | palette::form_export::poll(s) | crate::pcm_dialog::poll(s) | crate::update_notice::poll(&mut s.updates) | crate::start_wizard::poll(s) | restyled | crate::remote_symbols::poll(s) | crate::remote_panel::poll(s);
    let built = s.take_3d_build(now) | s.take_studio_capture() | s.take_stock_models() | s.take_footprint_3d(now) | s.take_3d_export(tx) | s.take_models_browse(tx) | s.take_3d_scene_aim() | s.take_3d_scene_viewports() | s.viewer3d.step_move(now);
    let gerbers = s.take_gerbers(tx) | s.track_measure() | crate::navlib::poll(s);
    let called = s.agent_events() | agentbar::poll(s) | s.plugins_poll() | s.take_plugin_run() | s.take_api() | s.take_console_output();
    let toasts_expired = toasts::expire(&mut s.ui.toasts, now);
    s.update_readouts();
    stage::stop_idle_auto_pan(s);
    let flashed = s.tick_cross_flash(now) | status_flash::tick(s, now, tx);
    let detailed = s.sync_vertex_pane() | s.repaint_board_detail() | s.repaint_gerber_detail() | s.repaint_sheet_detail() | s.reveal_inspector_rows();
    let tooled = tools::poll(s, now, tx);
    let ticked = match (s.doc.agent.session.as_mut(), s.agents.sessions.last()) {
        (Some(session), Some(last)) => {
            let elapsed = (now - last.2).max(0.0) as u32;
            std::mem::replace(&mut session.elapsed_s, elapsed) != elapsed
        }
        _ => false,
    };
    let inspected = s.commit_blurred(tx) | s.simulator_commit_blurred();
    s.reveal_footprint(tx);
    s.reveal_symbol(tx);
    s.reveal_library_row(tx);
    s.reveal_assignment(tx);
    s.reveal_footprint_viewer(tx);
    s.reveal_symbol_viewer(tx);
    s.reveal_select_model(tx);
    if std::mem::take(&mut s.ui.focus_properties)
        && let Some(first) = s.editable().into_iter().next()
    {
        tx.focus_when_shown(inspector::cell_key(&first), true);
    }
    if toasts_expired || toasts_before != (s.ui.toasts.len(), s.ui.next_toast) || tools::autoroute_running(s) {
        tx.animated();
    }
    finished || opened || connected || copied || checked || versioned || asked || built || called || ticked || detailed || tooled || flashed || gerbers || toasts_expired || inspected
}

fn tooltip(t: &Theme) -> HelpLook {
    let c = &t.c;
    HelpLook::system(true)
        .fill(c.ink)
        .ink(c.ground)
        .ring(0.0, c.ink)
        .radius(radius::TIP)
        .padding(8.0, 5.0)
        .font(ty::LABEL)
        .gap(6.0)
        .delay(0.2)
        .skip_delay(0.3)
        .fade(motion::TIP_ENTER, motion::FAST_EXIT.into(), motion::TIP_SCALE)
        .keycaps(c.ground.alpha(0.08), c.ground.alpha(0.62), ty::MICRO, false)
        .keycap_shape(16.0, 4.0, 3.0, 2.0, 8.0)
        .shadows([Shadow { y: 4.0, blur: 14.0, color: c.shadow, ..Shadow::default() }])
}

fn collapsed(s: &State, key: &str, glyph: &'static Icon, label: String, action: Action) -> El {
    let c = &s.theme.c;
    chrome::pill(c)
        .key(key.to_owned())
        .clip_rounded(radius::PANEL)
        .motion(motion::MODERATE)
        .px(12.0)
        .cursor(Cursor::Pointer)
        .hover(c.hover).press(c.pressed)
        .label(label.clone())
        .help(s.action_name(action))
        .help_keys(s.keymap.caps(action))
        .on_press(move |s: &mut State| s.run(action))
        .child(
            chrome::face(row(), &format!("{key}-pill-face"))
                .gap(8.0)
                .items_center()
                .child(icon(glyph, 16.0).color(c.ink_muted))
                .child(text(label).font(ty::LABEL_STRONG).color(c.ink))
                .child(chrome::caps(c, &s.keymap.caps(action))),
        )
}

fn left(s: &State, room: f32) -> Option<El> {
    if s.ui.view == View::Gerber {
        return (s.gerbview.loaded() > 0).then(|| if s.ui.layers_open { gerbview::panel(s, room) } else { gerbview::collapsed(s) });
    }
    if s.ui.view == View::Footprint {
        return (s.engine.is_some() && s.ui.library_tree_open).then(|| footprint_editor::panel(s, room));
    }
    if s.ui.view == View::Symbol {
        return (s.engine.is_some() && s.ui.library_tree_open).then(|| symbol_editor::panel(s, room));
    }
    if !matches!(s.opening, Opening::Ready) {
        return None;
    }
    match (s.ui.view, &s.sheets) {
        (View::Board, _) if !s.doc.layers.is_empty() => Some(match design_blocks::view(s) {
            Some(blocks) => col().gap(8.0).child(row().child(layers_panel::collapsed(s))).child(blocks),
            None if search_pane::shown(s, View::Board) => col().gap(8.0).child(row().child(layers_panel::collapsed(s))).children(search_pane::view(s)),
            None if s.net_inspector.is_some() => col().gap(8.0).child(row().child(layers_panel::collapsed(s))).children(net_inspector::view(s)),
            None if s.ui.layers_open => layers_panel::view(s, room),
            None => layers_panel::collapsed(s),
        }),
        (View::Schematic, Some(sheets)) => {
            let sheets = if s.ui.hierarchy_open { hierarchy::view(s, sheets) } else { hierarchy::collapsed(s, sheets) };
            Some(col().gap(8.0).child(sheets).children(net_navigator::view(s)).children(search_pane::view(s)).children(design_blocks::view(s)).children(s.remote_panel.as_ref().and_then(|p| crate::remote_panel::view(s, p))))
        }
        (View::Board3d, _) if s.viewer3d.built.is_some() => if s.viewer3d.panel_shown() { viewer3d::appearance::view(s, room) } else { Some(viewer3d::appearance::collapsed(s)) },
        _ => None,
    }
}

fn right(s: &State, room: f32) -> El {
    let mut column = col().key("right").max_h(room - toasts::lane(s)).gap(8.0).items_end();
    if s.ui.view == View::Gerber {
        return gerbview::right(s, room - toasts::lane(s), column);
    }
    if s.ui.view == View::Symbol {
        return symbol_editor::side(s, room - toasts::lane(s), column);
    }
    if s.ui.view == View::Board3d {
        return column;
    }
    if let Some(dock) = crate::simulator::dock(s, room).filter(|_| s.ui.view == View::Schematic) {
        return column.w(crate::simulator::DOCK_W).child(dock);
    }
    column = column.w(inspector::WIDTH);
    let room = room - toasts::lane(s);
    let plugin = matches!(s.opening, Opening::Ready).then(|| plugins::panel(s)).flatten().filter(|_| matches!(s.ui.view, View::Board | View::Schematic));
    let plugged = plugin.is_some();
    column = column.children(plugin);
    let checks_shown = matches!(s.opening, Opening::Ready) && !matches!(s.ui.view, View::Footprint | View::Symbol);
    let mut compact_checks = false;
    let violation_owns = checks_shown && violation_owns_selection(s);
    if let Some(sel) = s.doc.selection.as_ref() {
        column = column.child(if violation_owns {
            collapsed(s, "inspector", &icons::INSPECT, format!("Inspector \u{b7} {}", sel.reference), Action::ToggleInspector).on_press(|s: &mut State| s.ui.selected_violation = None)
        } else if s.ui.inspector_open && !plugged {
            const GAP: f32 = 8.0;
            let below = match (checks_shown, s.ui.checks_open) {
                (false, _) => 0.0,
                (true, false) => GAP + space::CONTROL,
                (true, true) if room - inspector::natural_height(sel) - GAP >= checks::FULL_H => GAP + checks::FULL_H,
                (true, true) => {
                    compact_checks = true;
                    GAP + checks::COMPACT_H
                }
            };
            inspector::view(s, sel, inspector::rows_within(sel, room - below).min(s.ui.inspector_rows))
        } else {
            collapsed(s, "inspector", &icons::INSPECT, format!("Inspector \u{b7} {}", sel.reference), Action::ToggleInspector)
        });
    }
    if checks_shown {
        column = column.child(match (s.ui.checks_open && !plugged, compact_checks) {
            (false, _) => collapsed(s, "checks", &icons::CHECKS, "Checks".into(), Action::ToggleChecks),
            (true, true) => checks::compact(s),
            (true, false) => checks::view(s),
        });
    }
    column
}

fn violation_owns_selection(s: &State) -> bool {
    s.ui.checks_open && s.ui.selected_violation.and_then(|id| s.doc.violations.iter().find(|v| v.id == id)).is_some_and(|v| !v.ids.is_empty() && v.ids.iter().all(|id| s.selected.contains(id)))
}

fn chrome_stop(region: El, rank: i32) -> El {
    region.tab_index(rank).preserve_focus_on_press(true)
}

pub(super) fn canvas_key(s: &State) -> Option<String> {
    (s.ui.view != View::Board3d).then(|| format!("canvas{}", s.ui.view.canvas()))
}

fn top_center(s: &State, window_w: f32) -> Option<El> {
    let (session, proposal) = (s.doc.agent.session.as_ref(), s.doc.agent.proposal.as_ref());
    if session.is_none() && proposal.is_none() {
        return None;
    }
    let sheet_side = s.ui.panels && workspace::split::sheet_beside(s);
    let panel = (s.panel_insets(s.ui.view)[0] as f32).max(if sheet_side { space::EDGE + layers_panel::WIDTH } else { 0.0 });
    let covers = proposal.is_some() && panel > 0.0 && (window_w - agent::CARD_W) / 2.0 < panel + space::BUTTON_GAP;
    let (left, right) = if covers { (panel + space::BUTTON_GAP, space::EDGE) } else { (0.0, 0.0) };
    let width = agent::CARD_W.min(window_w - left - right);
    let stack = col().gap(8.0).items_center().children(session.map(|session| agent::presence(s, session))).children(proposal.map(|p| agent::proposal(s, p, width)));
    Some(row().key("agent").pin(Some(left), Some(space::EDGE), Some(right), None).justify_center().child(stack))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    if s.ds.is_some() {
        return drawing_sheet_editor::view(s, cx);
    }
    let system_dark = cx.system_dark();
    if s.system_dark.replace(Some(system_dark)) != Some(system_dark)
        && s.follow_system
        && let Some(waker) = &s.waker
    {
        waker();
    }
    cx.help_look(tooltip(&s.theme));
    cx.web_focus();
    cx.focus_ring(2.0, 1.0, s.theme.c.accent);
    if !modal_open(s) && !s.confirm.is_open() && let Some(compare) = crate::vcs::compare::view(s, cx) {
        return compare;
    }
    let window_h = cx.layout_size("shell").map_or(900.0, |[_, h]| h);
    let (width, height) = cx.viewport();
    let stage_area = ([width, height - space::STATUS_H], cx.env().scale);
    let e = space::EDGE;
    let lead = e.max(cx.titlebar_inset() + 8.0);
    let below_top = e + space::CONTROL + 8.0;
    let bottom = space::STATUS_H + e;
    let simulator_over = s.simulator.as_ref().is_some_and(|simulator| simulator.expanded);
    let right_top = if board_strip::crowds_right_column(s, cx.layout_size("shell").map_or(1440.0, |[w, _]| w)) || workspace::split::beside_focused(s) > 0.0 { board_strip::BOTTOM + 8.0 } else { below_top };
    let mut root = el().key("shell").w_full().h_full().fill(s.theme.c.ground).children((!s.manager.shown).then(|| stage::view(s, stage_area)));
    let welcome = crate::project_manager::welcome_shown(s);
    let manager = (s.manager.shown && !welcome).then(|| crate::project_manager::view(s, cx.layout_size("shell").unwrap_or([1440.0, 900.0])));
    if welcome {
        root = root.child(chrome_stop(crate::project_manager::welcome::view(s, cx.layout_size("shell").unwrap_or([1440.0, 900.0])), 1));
    } else if manager.is_some() {
        let identity = if s.engine.is_some() { hud::identity(s) } else { crate::project_manager::identity(s) };
        root = root.children(manager).child(chrome_stop(identity, 1).pin(Some(lead), Some(e), None, None)).child(chrome_stop(hud::search_trigger(s), 3).pin(None, Some(e), Some(e), None));
    } else if s.ui.panels {
        root = root
            .child(chrome_stop(hud::identity(s), 1).pin(Some(lead), Some(e), None, None))
            .child(chrome_stop(hud::search_trigger(s), 3).pin(None, Some(e), Some(e), None))
            .children(crate::vcs::view(s, window_h - below_top - bottom).or_else(|| left(s, window_h - below_top - bottom - workspace::bom::covers(s))).map(|l| l.tab_index(4).pin(Some(e), Some(below_top), None, None)))
            .child(right(s, window_h - right_top - bottom - workspace::bom::covers(s)).tab_index(6).pin(None, Some(right_top), Some(e + workspace::split::beside_focused(s)), None))
            .children(history::view(s).map(|h| chrome_stop(row().key("history-row").pin(Some(0.0), None, Some(0.0), Some(bottom)).justify_center().child(h), 7)))
            .children(workspace::bom::view(s).map(|b| chrome_stop(row().key("bom-row").pin(Some(e), None, Some(e), Some(bottom + 8.0)).justify_center().child(b), 7)));
    }
    let strips = s.ui.panels && !s.manager.shown;
    root.children(strips.then(|| symbol_editor::tool_strip(s)).flatten().map(|strip| chrome_stop(strip, 2)))
        .children(strips.then(|| sheet_strip::row_of(s, cx.layout_size("shell").map_or(1440.0, |[w, _]| w))).flatten().map(|strip| chrome_stop(strip, 2)))
        .children(strips.then(|| board_strip::row_of(s)).flatten().map(|strip| chrome_stop(strip, 2)))
        .children(strips.then(|| gerbview::strip::row_of(s)).flatten().map(|strip| chrome_stop(strip, 2)))
        .children(strips.then(|| viewer3d::strip::row_of(s)).flatten().map(|strip| chrome_stop(strip, 2)))
        .children(find_bar::view(s).map(|bar| bar.tab_index(2)))
        .children(console::view(s))
        .children(vertex_pane::overlay(s))
        .children(workspace::sync::view(s).filter(|_| !workspace::split::showing_both(s) && !s.manager.shown).map(|badge| row().key("sync-row").pin(Some(0.0), Some(board_strip::BOTTOM + 8.0), Some(0.0), None).justify_center().child(badge)))
        .children(autoplace::panel(s).map(|p| row().key("autoplace").pin(Some(0.0), Some(board_strip::BOTTOM + 8.0), Some(0.0), None).justify_center().child(p)))
        .children(top_center(s, cx.layout_size("shell").map_or(1440.0, |[w, _]| w)))
        .children(agentbar::view(s).map(|bar| row().key("agent-bar-row").pin(Some(0.0), None, Some(0.0), Some(bottom + agentbar::LIFT)).justify_center().child(bar.tab_index(2))))
        .child(col().key("notices").pin(None, None, Some(e), Some(if welcome && s.support.due.is_some() { e } else { bottom + toasts::LIFT })).gap(8.0).items_end().children(crate::support::card(s)).child(toasts::view(s)))
        .children((!welcome).then(|| chrome_stop(hud::status(s).key("status"), 8).pin(Some(0.0), None, Some(0.0), Some(0.0))))
        .children(tools::layer(s))
        .children(s.calculator.as_ref().map(|calculator| crate::calculator::view(s, calculator)))
        .children(s.ui.palette_open.then(|| palette::view(s, window_h)))
        .children(chooser::view(s, window_h))
        .children(sheet_pin::view(s, window_h))
        .children(sheet_sync::view(s, window_h))
        .children(palette::menu::view(s, cx.layout_size("shell").unwrap_or([1440.0, window_h]), s.palette.menu.as_ref().and_then(|menu| menu.anchor).and_then(|key| cx.layout(key))).filter(|_| !simulator_over))
        .children(inspector::overlay(s))
        .children(layers_panel::colors::overlay(s))
        .children(viewer3d::appearance::overlay(s))
        .children(background_jobs::overlay(s))
        .children(s.setup.as_ref().map(|d| crate::setup::view(s, d, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(crate::project_manager::prompt(s))
        .children(s.rule_editor.as_ref().map(|e| crate::setup::rule_editor::view(s, e, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.fields_table.as_ref().map(|t| crate::fields_table::view(s, t, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.pin_table.as_ref().map(|t| crate::pin_table::view(s, t, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.symbol_checker.as_ref().map(|t| crate::symbol_checker::view(s, t, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.lib_properties.as_ref().map(|p| crate::lib_properties::view(s, p, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.pad_table.as_ref().map(|t| crate::pad_table::view(s, t, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.fp_fields.as_ref().map(|t| crate::fp_fields::view(s, t, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.lib_links.as_ref().map(|t| crate::lib_links::view(s, t, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.lib_fields.as_ref().map(|t| crate::lib_fields::view(s, t, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.simulator.as_ref().filter(|simulator| simulator.expanded).map(|_| crate::simulator::view(s, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(palette::menu::view(s, cx.layout_size("shell").unwrap_or([1440.0, window_h]), s.palette.menu.as_ref().and_then(|menu| menu.anchor).and_then(|key| cx.layout(key))).filter(|_| simulator_over))
        .children(s.embedded_files.as_ref().map(|p| crate::embedded_files::view(s, p, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.generators_dialog.as_ref().map(|p| crate::generators_dialog::view(s, p, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.database_settings.as_ref().map(|p| crate::database_settings::view(s, p, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.board_statistics.as_ref().map(|p| crate::board_statistics::view(s, p, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.syntax_help.as_ref().map(|p| crate::syntax_help::view(s, p, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.image_converter.as_ref().map(|p| crate::image_converter::view(s, p, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.pcm.as_ref().map(|p| crate::pcm_dialog::view(s, p, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.remote_symbols.as_ref().map(|p| crate::remote_symbols::view(s, p, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.check_job.as_ref().map(|p| crate::check_job::view(s, p, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.render_job.as_ref().map(|p| crate::render_job::view(s, p, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.job_settings.as_ref().map(|p| crate::job_settings::view(s, p, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.destination_dialog.as_ref().map(|p| crate::destination_dialog::view(s, p, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.preferences.as_ref().map(|p| crate::preferences::view(s, p, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(crate::preferences::picker_overlay(s, cx.layout_size("shell").unwrap_or([1280.0, window_h])))
        .children(viewer3d::export_dialog::view(s, cx.layout_size("shell").unwrap_or([1280.0, window_h])))
        .children(viewer3d::models_panel::view(s, cx.layout_size("shell").unwrap_or([1280.0, window_h])))
        .children(viewer3d::select_model::view(s, cx.layout_size("shell").unwrap_or([1280.0, window_h])))
        .children(viewer3d::switcher::view(s))
        .children(s.library_tables.as_ref().map(|p| crate::library_tables::view(s, p, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.assign.as_ref().map(|_| crate::footprint_assignment::view(s, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.footprint_viewer.as_ref().map(|_| crate::footprint_viewer::view(s, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.symbol_viewer.as_ref().map(|_| crate::symbol_viewer::view(s, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.configure_paths.as_ref().map(|p| crate::configure_paths::view(s, p, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.edit_advanced_config.as_ref().map(|p| crate::advanced_config_dialog::view(s, p, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.bom_dialog.as_ref().map(|d| crate::bom_dialog::view(s, d, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.sim_model_dialog.as_ref().map(|d| crate::sim_model_dialog::view(s, d, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(s.start_wizard.as_ref().map(|p| crate::start_wizard::view(s, p, cx.layout_size("shell").unwrap_or([1280.0, window_h]))))
        .children(confirm::view(s))
        .children(crate::report_dialog::view(s))
        .children(s.ui.control_states.then(|| states_scene::view(s)))
        .children(crate::intro::view(s, cx.is_reduced_motion()))
}

fn sheet_tool(s: &mut State, kind: tools::SheetDrawKind, points: &[(i32, i32)], cursor: (i32, i32), anchored: bool) {
    s.set_view(View::Schematic);
    tools::sheet_draw_scene(s, kind, points, cursor, anchored);
}

fn select_footprints(s: &mut State, references: &[&str]) {
    s.set_view(View::Board);
    let Some((_, board)) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()) else { return };
    s.selected = std::sync::Arc::new(board.footprints.iter().filter(|f| references.contains(&f.reference())).map(|f| f.uuid).collect());
}

fn dialog_scene(s: &mut State, action: Action, typed: &[(&str, &str)], switched: &[&'static str]) {
    select_footprints(s, &["U1", "U2"]);
    fill_dialog(s, action, typed, switched);
}

fn board_group_entered_scene(s: &mut State) {
    s.set_view(View::Board);
    let mut ids = Vec::new();
    for (y, width) in [(90_000_000_i64, 250_000_i64), (93_000_000, 400_000)] {
        s.engine_call(Call { command: "board.add_track".into(), args: json!({ "layer": "F.Cu", "start": [150_000_000, y], "end": [160_000_000, y], "width": width }) });
        ids.extend(std::mem::take(&mut s.last_added));
    }
    let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
    s.engine_call(Call { command: "board_item.group".into(), args: json!({ "ids": ids }) });
    let group = s.engine.as_ref().and_then(|engine| engine.design().pcb().groups.last().map(|group| group.uuid));
    s.engine_call(Call { command: "board_group.set".into(), args: json!({ "id": group.map(|id| id.to_string()), "name": "Power stage" }) });
    s.set_selection(group.into_iter().collect());
    s.run(Action::GroupEnter);
    s.zoom_to_selection(false);
}

fn footprint_wizard_scene(s: &mut State, second_page: bool) {
    s.show_footprint_editor();
    s.run(Action::Command("pcbnew.ModuleEditor.createFootprint"));
    if let Some(form) = s.palette.form.as_mut() {
        form.choose("wizard", "QFN");
        if let Some(dialog) = form.dialog {
            (dialog.changed)(form, "wizard");
        }
        if second_page {
            form.fill("page", "1");
        }
    }
    palette::form::check(s);
}

fn repeat_layout_scene(s: &mut State) {
    multichannel_scene(s, "pcbnew.Multichannel.repeatLayout", true);
}

fn generate_rule_areas_scene(s: &mut State) {
    multichannel_scene(s, "pcbnew.Multichannel.generatePlacementRuleAreas", false);
}

fn multichannel_scene(s: &mut State, action: &'static str, select_reference: bool) {
    let source = std::path::Path::new(crate::test_ref::corpus("kicad/qa/data/pcbnew/issue21184"));
    let dir = std::env::temp_dir().join(format!("kelvin-scene-repeat-layout-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    for name in ["issue21184.kicad_pcb", "issue21184.kicad_pro", "issue21184.kicad_sch", "Test.kicad_sch"] {
        let _ = std::fs::copy(source.join(name), dir.join(name));
    }
    let Ok(opened) = open::open(&dir.join("issue21184.kicad_pro"), s.look(), None) else { return };
    s.install(opened);
    s.set_view(View::Board);
    let reference = s.engine.as_ref().and_then(|engine| engine.design().pcb().zones.iter().find(|zone| zone.is_rule_area && zone.name == "Test1").map(|zone| zone.uuid));
    s.set_selection(reference.into_iter().filter(|_| select_reference).collect());
    s.run(Action::Command(action));
    let _ = std::fs::remove_dir_all(&dir);
}

fn paste_special_scene(s: &mut State) {
    let path = std::path::Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"));
    let Ok(opened) = open::open(path, s.look(), None) else { return };
    s.install(opened);
    s.set_view(View::Board);
    select_footprints(s, &["U1"]);
    if let Some(text) = s.selection_text_at(None) {
        s.open_paste_special(&text, None);
    }
}

fn board_fields_scene(s: &mut State, edited: bool) {
    select_footprints(s, &["U1"]);
    crate::dialogs::open(s, &crate::dialogs::pcb::BOARD_FOOTPRINT_PROPERTIES);
    s.open_board_fp_fields(&s.palette.form.as_ref().map(|form| form.ids.clone()).unwrap_or_default());
    if edited && s.fp_fields.is_some() {
        let mut tx = rune::Tx::default();
        let rows = s.fp_fields.as_ref().map_or(0, |table| table.rows.len());
        s.fp_fields_begin(1, 1, Some("74HC595"), &mut tx);
        s.fp_fields_commit(0, 0, &mut tx);
        s.fp_fields_add(&mut tx);
        s.fp_fields_commit(0, 1, &mut tx);
        s.fp_fields_begin(rows, 1, Some("Acme"), &mut tx);
        s.fp_fields_commit(0, 0, &mut tx);
        s.fp_fields_begin(rows, 3, None, &mut tx);
    }
}

fn zone_scene(s: &mut State, hatched: bool) {
    inspector::scene(s, "zone", false);
    s.item_action(model::ItemAction::ZoneProperties);
    if let Some(form) = s.palette.form.as_mut() {
        if hatched {
            form.choose("fill_mode", "hatched");
            let dialog = form.dialog.expect("a dialog form");
            (dialog.changed)(form, "fill_mode");
        }
        palette::form::check(s);
    }
}

fn board_tools_flyout_scene(s: &mut State) {
    s.set_view(View::Board);
    palette::menu::toggle_flyout(s, "board-tool-more", &board_strip::BOARD_FLYOUT[..]);
    if let Some(menu) = s.palette.menu.as_mut() {
        menu.open = Some(6);
    }
}

fn sheet_tools_flyout_scene(s: &mut State) {
    s.set_view(View::Schematic);
    palette::menu::toggle_flyout(s, "sch-tool-more", &sheet_strip::SHEET_FLYOUT[..]);
    if let Some(menu) = s.palette.menu.as_mut() {
        menu.open = Some(8);
    }
}

fn sch_selection_filter_scene(s: &mut State) {
    s.set_view(View::Schematic);
    s.tools.select.filter_open = true;
    tools::turn_filter_off(s, &[tools::Row::Symbols, tools::Row::Text]);
}

fn filter_selection_scene(s: &mut State) {
    let ids: std::collections::HashSet<_> = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).map(|(_, board)| {
        let track = board.tracks.iter().find_map(|item| match item {
            kelvin_engine::pcb::track::BoardTrack::Track(track) => Some(track.uuid),
            _ => None,
        });
        board.footprints.first().map(|f| f.uuid).into_iter().chain(track).chain(board.zones.first().map(|z| z.uuid)).collect()
    }).unwrap_or_default();
    s.set_view(View::Board);
    s.set_selection(ids);
    s.run(Action::FilterSelectedItems);
    if let Some(form) = s.palette.form.as_mut() {
        form.toggle("tracks", false);
        let dialog = form.dialog.expect("a dialog form");
        (dialog.changed)(form, "tracks");
        palette::form::check(s);
    }
}

fn convert_zone_scene(s: &mut State) {
    inspector::scene(s, "zone", false);
    s.run(Action::ConvertToZone);
    if let Some(form) = s.palette.form.as_mut() {
        form.choose("strategy", "bounding_hull");
        form.fill("gap", "0.5");
        let dialog = form.dialog.expect("a dialog form");
        (dialog.changed)(form, "strategy");
        palette::form::check(s);
    }
}

fn overlapping_zones(s: &mut State) {
    s.set_view(View::Board);
    let Some((at, nets)) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).and_then(|(_, board)| {
        let nets: Vec<String> = board.nets.iter().filter(|net| !net.is_empty()).take(2).cloned().collect();
        board.footprints.first().map(|f| (f.pos, nets))
    }) else {
        return;
    };
    let [first, second] = nets.as_slice() else { return };
    let corner = |dx: i32, dy: i32| json!([at.x + dx * 1_000_000, at.y + dy * 1_000_000]);
    let zones = [("Top supply", "F.Cu", first, 0, 0), ("Bottom supply", "B.Cu", second, 5, 4), ("Top return", "F.Cu", second, 9, -3), ("Bottom return", "B.Cu", first, -4, 7)];
    for (name, layer, net, dx, dy) in zones {
        let points = json!([corner(dx - 8, dy - 8), corner(dx + 8, dy - 8), corner(dx + 8, dy + 8), corner(dx - 8, dy + 8)]);
        s.engine_call(Call { command: "board.add_zone".into(), args: json!({ "layer": layer, "points": points, "net": net, "name": name }) });
    }
    let all: std::collections::HashSet<_> = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).map(|(_, board)| board.zones.iter().map(|zone| zone.uuid).collect()).unwrap_or_default();
    s.set_selection(all);
    s.zoom_to_selection(false);
}

pub(crate) fn rule_area_scene(s: &mut State, placement: bool) {
    s.set_view(View::Board);
    let Some(at) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).and_then(|(_, board)| board.footprints.first().map(|f| f.pos)) else { return };
    let corner = |dx: i32, dy: i32| json!([at.x + dx, at.y + dy]);
    let points = json!([corner(-6_000_000, -6_000_000), corner(6_000_000, -6_000_000), corner(6_000_000, 6_000_000), corner(-6_000_000, 6_000_000)]);
    s.engine_call(Call { command: "board.add_rule_area".into(), args: json!({ "layer": "F.Cu", "points": points, "name": "Keepout" }) });
    if placement {
        let assignment = json!({ "component_class": "Power", "conditions": [{ "type": "REFERENCE", "primary": "U1" }] });
        s.engine_call(Call { command: "component_classes.set".into(), args: json!({ "assignments": [assignment] }) });
    }
    let Some(area) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).and_then(|(_, board)| board.zones.iter().rev().find(|zone| zone.is_rule_area).map(|zone| zone.uuid)) else { return };
    s.set_selection(std::iter::once(area).collect());
    s.zoom_to_selection(false);
    s.item_action(model::ItemAction::RuleAreaProperties);
    if let (true, Some(form)) = (placement, s.palette.form.as_mut()) {
        form.choose("placement", "component_class");
        form.fill("component_class", "Power");
        let dialog = form.dialog.expect("a dialog form");
        (dialog.changed)(form, "placement");
        palette::form::check(s);
    }
}

fn sch_dialog_scene(s: &mut State, action: Action, typed: &[(&str, &str)], switched: &[&'static str]) {
    s.set_view(View::Schematic);
    fill_dialog(s, action, typed, switched);
}

fn pick_scene(s: &mut State, done: bool) {
    s.set_view(View::Board);
    dialog_scene(s, Action::CreateArray, &[], &["kind", "full_circle"]);
    let Some(at) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).and_then(|(_, board)| board.footprints.iter().find(|f| f.reference() == "U1").map(|f| f.pos)) else { return };
    (crate::dialogs::pcb::CREATE_ARRAY.buttons[0].press)(s);
    tools::pick_hover(s, at);
    if done {
        tools::pick_click(s, at);
    }
}

fn find_replace_scene(s: &mut State, find: &str, step: &str) {
    s.set_view(View::Schematic);
    s.run(Action::FindAndReplace);
    if let Some(bar) = s.find_bar.as_mut() {
        bar.edit = TextEdit::new(find);
        bar.replace = TextEdit::new("BAT54");
    }
    match step {
        "idle" => {}
        "found" => find_bar::search(s, true),
        _ => find_bar::replace(s, true),
    }
}

fn fill_dialog(s: &mut State, action: Action, typed: &[(&str, &str)], switched: &[&'static str]) {
    s.run(action);
    let Some(form) = s.palette.form.as_mut() else { return };
    for (name, text) in typed {
        form.fill(name, text);
    }
    for name in switched {
        if let Some(field) = form.fields.iter_mut().find(|f| f.def.name == *name) {
            match &mut field.input {
                palette::form::Input::Toggle(on) => *on = Some(true),
                palette::form::Input::Choice(index) => *index = Some(1),
                palette::form::Input::Text(_) | palette::form::Input::Many(_) => {}
            }
            let dialog = form.dialog.expect("a dialog form");
            (dialog.changed)(form, name);
        }
    }
    palette::form::check(s);
}

fn select_first_component(s: &mut State) {
    let current = s.sheets.as_ref().map_or(0, |x| x.current);
    let found = s.doc.components.iter().position(|c| c.symbols.iter().any(|r| r.sheet == current));
    if let Some(index) = found {
        s.travel_to_component(index, false);
    }
}

fn propose_move(s: &mut State) {
    let current = s.sheets.as_ref().map_or(0, |x| x.current);
    let Some((reference, id)) = s.doc.components.iter().find_map(|c| c.symbols.iter().find(|r| r.sheet == current).map(|r| (c.reference.clone(), r.id))) else { return };
    s.agents.sessions.push((1, "Agent".into(), 0.0));
    let (reply, _) = std::sync::mpsc::channel();
    let asked = Call { command: "item.move".into(), args: json!({ "ids": [reference], "dx": 2.54 }) };
    s.propose(1, vec![Call { command: "item.move".into(), args: json!({ "ids": [id.to_string()], "dx": 2_540_000 }) }], Some(vec![asked]), None, reply);
    s.agent_status("item move".into());
}

fn turned_3d(s: &mut State, actions: &[Action]) {
    s.run(Action::View3d);
    for &action in actions {
        s.run(action);
    }
    for action in [Action::V3dRotateXccw, Action::V3dRotateXccw, Action::V3dRotateXccw, Action::V3dRotateZccw, Action::V3dRotateZccw] {
        s.run(action);
    }
}

fn close_up_3d(s: &mut State) {
    turned_3d(s, &[]);
    for _ in 0..5 {
        s.run(Action::ZoomIn);
    }
}

pub const SCENES: &[(&str, fn(&mut State))] = &[
    ("default", |_| {}),
    ("workspace-tabs", workspace::scenes::tabs),
    ("workspace-split", workspace::scenes::split_view),
    ("workspace-split-full", workspace::scenes::split_full),
    ("workspace-split-board", workspace::scenes::split_board),
    ("workspace-split-model", workspace::scenes::split_model),
    ("workspace-split-model-selected", workspace::scenes::split_model_selected),
    ("workspace-sync-off", workspace::scenes::sync_off),
    ("workspace-sync-off-open", workspace::scenes::sync_off_open),
    ("workspace-sync-off-checked", workspace::scenes::sync_off_checked),
    ("workspace-sync", workspace::scenes::sync_badge),
    ("workspace-sync-open", workspace::scenes::sync_open),
    ("workspace-sync-split", workspace::scenes::sync_split),
    ("workspace-bom", workspace::scenes::bom_panel),
    ("workspace-circuit", workspace::scenes::circuit_pasted),
    ("workspace-edit", workspace::scenes::board_edits),
    ("plugin-palette", plugins::scenes::palette),
    ("plugin-form", plugins::scenes::form),
    ("plugin-suggestions", plugins::scenes::suggestions),
    ("plugin-proposal", plugins::scenes::proposal),
    ("plugin-aligned", plugins::scenes::aligned),
    ("plugin-failed", plugins::scenes::failed),
    ("plugin-proposal-sheet", plugins::scenes::sheet),
    ("plugin-running", plugins::scenes::running),
    ("plugin-stitch-preview", plugins::scenes::stitch_preview),
    ("plugin-panel-preview", plugins::scenes::panel_preview),
    ("plugin-panel-scored", plugins::scenes::panel_scored),
    ("plugin-panel-written", plugins::scenes::panel_written),
    ("plugin-fab-written", plugins::scenes::fab_written),
    ("plugin-part-form", plugins::scenes::part_form),
    ("assembly", plugins::scenes::assembly),
    ("assembly-search", plugins::scenes::assembly_search),
    ("assembly-nothing", plugins::scenes::assembly_nothing),
    ("plugin-panel-preview-dark", |s| {
        plugins::scenes::panel_preview(s);
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
    }),
    ("plugin-fab-written-dark", |s| {
        plugins::scenes::fab_written(s);
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
    }),
    ("assembly-dark", |s| {
        plugins::scenes::assembly(s);
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
    }),
    ("plugin-proposal-dark", |s| {
        plugins::scenes::proposal(s);
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
    }),
    ("plugin-form-dark", |s| {
        plugins::scenes::form(s);
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
    }),
    ("background-jobs", background_jobs::scene),
    ("zone-fill-jobs", background_jobs::fill_scene),
    ("pf-ux-notices", background_jobs::notices_scene),
    ("nets", |s| {
        s.set_view(View::Board);
        s.appearance.tab = layers_panel::appearance::Tab::Nets;
        let hidden: Vec<String> = s.doc.nets.iter().filter(|net| !net.name.is_empty()).map(|net| net.name.clone()).skip(2).take(3).collect();
        for name in hidden {
            s.toggle_net_ratsnest(&name);
        }
    }),
    ("net-row-colors", |s| {
        s.set_view(View::Board);
        s.appearance.tab = layers_panel::appearance::Tab::Nets;
        let nets: Vec<i32> = s.doc.nets.iter().filter(|net| !net.name.is_empty()).map(|net| net.code).take(8).collect();
        for (code, css) in nets.iter().zip(["rgb(230, 60, 60)", "rgb(60, 120, 240)", "rgb(60, 200, 120)", "rgb(240, 180, 40)"]) {
            s.set_net_color(*code, css);
        }
        if let Some(power) = layers_panel::nets::class_names(s).iter().position(|name| name == "POWER") {
            s.ui.layer_picker = Some(Box::new(inspector::color::Picker::new(kelvin_engine::settings::color4d::Color4d::from_string("rgb(190, 90, 220)"), kelvin_engine::settings::color4d::Color4d::UNSPECIFIED, inspector::color::Host::Class(power))));
            s.apply_class_color();
        }
        s.appearance.net_color_mode = ratsnest::NetColorMode::All;
        s.refresh_net_colors();
        if let Some(&code) = nets.get(2) {
            s.press_net_color(code);
        }
    }),
    ("net-display-options", |s| {
        s.set_view(View::Board);
        s.appearance.tab = layers_panel::appearance::Tab::Nets;
        s.appearance.net_display_open = true;
        layers_panel::nets::pick_ratsnest(s, 1);
    }),
    ("produce-pcb", |s| confirm::html_message_box(s, "Produce PCB", "Select Manufacturer
from %s
Details: %s
Send project directly
Sends production files to manufacturer from KiCad
Produce PCB")),
    ("report-html", crate::report_dialog::scenes::html),
    ("report-book", crate::report_dialog::scenes::book),
    ("layer-menu", |s| {
        s.set_view(View::Board);
        layers_panel::layer_menu::open(s, [110.0, 172.0]);
    }),
    ("nets-filtered", |s| {
        s.set_view(View::Board);
        s.appearance.tab = layers_panel::appearance::Tab::Nets;
        s.net_filter = TextEdit::new("v");
    }),
    ("palette", |s| {
        s.ui.palette_open = true;
        s.ui.query = TextEdit::new("r1");
    }),
    ("language-german", |s| {
        s.select_language(language::languages().find(|(_, label)| *label == "Deutsch").map_or(0, |(index, _)| index));
        s.ui.palette_open = true;
        s.ui.query = TextEdit::new("/Sprache");
    }),
    ("point-editor", tools::point_edit_scene),
    ("move-corner-to", tools::move_corner_scene),
    ("point-editor-angles", tools::polygon_point_edit_scene),
    ("point-editor-fixed-length", tools::fixed_length_point_edit_scene),
    ("point-editor-arc-keep-center", |s| tools::point_edit_arc_scene(s, 0)),
    ("point-editor-arc-keep-endpoints", |s| tools::point_edit_arc_scene(s, 1)),
    ("point-editor-arc-keep-radius", |s| tools::point_edit_arc_scene(s, 2)),
    ("point-editor-snap-lines", tools::point_edit_snap_lines_scene),
    ("point-editor-anchors-debug", tools::point_edit_anchors_debug_scene),
    ("point-editor-extension-snaps", tools::point_edit_extension_snap_scene),
    ("sheet-point-editor", tools::sheet_point_edit_scene),
    ("sheet-image-point-editor", tools::sheet_image_point_edit_scene),
    ("sheet-line-point-editor", tools::sheet_line_point_edit_scene),
    ("symbol-point-editor", tools::symbol_point_edit_scene),
    ("sheet-resize-editor", tools::hierarchical_sheet_point_edit_scene),
    ("plugins-menu", |s| {
        s.refresh_plugins();
        s.ui.palette_open = true;
        s.ui.query = TextEdit::new("/Nudge");
    }),
    ("plugins-toolbar", |s| {
        s.set_view(View::Board);
        let entry = |index: usize, name: &str| plugin_runner::Entry { index, name: name.to_owned(), category: String::new(), class_name: String::new(), description: String::new(), path: name.to_owned(), show_toolbar_button: true };
        s.plugins.entries = vec![entry(0, "Round Tracks"), entry(1, "Nudge R1")];
        let file = std::env::temp_dir().join("kelvin-plugin-scene-icon.png");
        let picture = image::RgbaImage::from_fn(24, 24, |x, y| if (x / 6 + y / 6) % 2 == 0 { image::Rgba([232, 120, 90, 255]) } else { image::Rgba([90, 140, 232, 255]) });
        if picture.save(&file).is_ok() {
            s.plugins.set_icons(vec![("Nudge R1".to_owned(), file)]);
        }
    }),
    ("plugins-run", |s| {
        s.refresh_plugins();
        s.run_plugin(0);
    }),
    ("control-states", |s| s.ui.control_states = true),
    ("palette-empty", |s| s.ui.palette_open = true),
    ("palette-commands", |s| {
        s.set_view(View::Schematic);
        s.ui.palette_open = true;
        s.ui.query = TextEdit::new(">sheet");
        s.ui.palette_index = 1;
    }),
    ("selection", select_first_component),
    ("edit-grids", |s| s.run(Action::EditGrids)),
    ("grid-menu", |s| palette::menu::open_grid_menu(s, [40.0, 1040.0])),
    ("chooser-header", |s| chooser::scene(s, "resistor", false)),
    ("parts-offer", |s| chooser_online::scene(s, "C25804", false, false)),
    ("parts-imported", |s| chooser_online::scene(s, "C25804", false, true)),
    ("parts-imported-footprint", |s| chooser_online::scene(s, "C165948", true, true)),
    ("parts-imported-3d", |s| {
        chooser_online::scene(s, "C165948", true, true);
        chooser::show_3d(s, true);
    }),
    ("parts-waiting", chooser_online::waiting_scene),
    ("parts-search", |s| chooser_online::scene(s, "AMS1117-3.3", false, true)),
    ("parts-offline", |s| chooser_online::scene(s, "C7777777", false, true)),
    ("parts-search-dark", |s| {
        chooser_online::scene(s, "AMS1117-3.3", false, true);
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
    }),
    ("parts-offline-dark", |s| {
        chooser_online::scene(s, "C7777777", false, true);
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
    }),
    ("parts-imported-dark", |s| {
        chooser_online::scene(s, "C20917", false, true);
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
    }),
    ("chooser-columns", |s| {
        chooser::scene(s, "resistor", false);
        s.run(Action::SelectLibTreeColumns);
    }),
    ("grid-origin", |s| dialog_scene(s, Action::GridOrigin, &[("x", "12.5"), ("y", "-3")], &[])),
    ("move-exact", |s| dialog_scene(s, Action::MoveExact, &[("x", "2.54"), ("rotate", "90")], &[])),
    ("move-exact-polar", |s| dialog_scene(s, Action::MoveExact, &[("x", "1"), ("y", "2")], &["polar"])),
    ("position-relative", |s| {
        dialog_scene(s, Action::PositionRelative, &[("x", "2.54"), ("y", "-1"), ("reference_x", "100"), ("reference_y", "80")], &[]);
        if let Some(form) = s.palette.form.as_mut() {
            form.choose("reference", "point");
        }
        palette::form::check(s);
    }),
    ("move-exact-error", |s| dialog_scene(s, Action::MoveExact, &[("x", "2.54 +"), ("y", "-1")], &[])),
    ("create-array", |s| dialog_scene(s, Action::CreateArray, &[], &[])),
    ("create-array-circular", |s| dialog_scene(s, Action::CreateArray, &[("centre_x", "100"), ("centre_y", "80")], &["kind", "full_circle"])),
    ("pick-tool", |s| pick_scene(s, false)),
    ("pick-tool-done", |s| pick_scene(s, true)),
    ("create-array-error", |s| dialog_scene(s, Action::CreateArray, &[("nx", "five")], &[])),
    ("dogbone-corners", |s| dialog_scene(s, Action::Command("pcbnew.InteractiveEdit.dogboneCorners"), &[("radius", "0.4")], &[])),
    ("dogbone-corners-no-slots", |s| dialog_scene(s, Action::Command("pcbnew.InteractiveEdit.dogboneCorners"), &[], &["add_slots"])),
    ("edit-text-graphics", |s| dialog_scene(s, Action::EditTextAndGraphics, &[("filter_reference", "U*"), ("text_height", "1.2")], &["selected_only"])),
    ("edit-text-graphics-defaults", |s| dialog_scene(s, Action::EditTextAndGraphics, &[], &["action"])),
    ("delete-items", |s| dialog_scene(s, Action::DeleteItems, &[], &["graphics", "layer_scope"])),
    ("swap-layers", |s| dialog_scene(s, Action::SwapLayers, &[("to_0", "bottom_layer"), ("to_31", "top_layer")], &[])),
    ("edit-tracks-vias", |s| dialog_scene(s, Action::EditTracksAndVias, &[("track_width", "0.3")], &[])),
    ("teardrops", |s| dialog_scene(s, Action::EditTeardrops, &[], &[])),
    ("teardrops-specified", |s| {
        dialog_scene(s, Action::EditTeardrops, &[("length_percent", "80"), ("max_length", "2.5")], &[]);
        if let Some(form) = s.palette.form.as_mut() {
            form.choose("action", "specified");
            form.choose("curved_edges", "yes");
        }
    }),
    ("zone-properties", |s| zone_scene(s, false)),
    ("zone-properties-hatched", |s| zone_scene(s, true)),
    ("convert-to-zone", convert_zone_scene),
    ("filter-selection", filter_selection_scene),
    ("schematic-selection-filter", sch_selection_filter_scene),
    ("board-bounding-boxes", |s| {
        s.set_view(View::Board);
        s.ui.advanced.draw_bounding_boxes = true;
        s.run(Action::ToggleBoundingBoxes);
    }),
    ("hierarchy-collapsed", |s| {
        s.set_view(View::Schematic);
        s.run(Action::CollapseAll);
    }),
    ("sheet-bounding-boxes", |s| {
        s.set_view(View::Schematic);
        s.ui.advanced.draw_bounding_boxes = true;
        s.run(Action::ToggleBoundingBoxes);
    }),
    ("board-tools-flyout", board_tools_flyout_scene),
    ("schematic-tools-flyout", sheet_tools_flyout_scene),
    ("rule-area-properties", |s| rule_area_scene(s, false)),
    ("rule-area-properties-placement", |s| rule_area_scene(s, true)),
    ("board-footprint-properties", |s| {
        inspector::scene(s, "footprint", false);
        s.item_action(model::ItemAction::FootprintProperties);
    }),
    ("ratsnest-curved", |s| s.ratsnest_scene(false)),
    ("net-colors", |s| s.net_colors_scene()),
    ("net-colors-all", |s| s.net_colors_all_scene()),
    ("net-colors-many", |s| s.net_colors_many_scene()),
    ("toolbar-icons-large", |s| {
        s.set_view(View::Board);
        s.ui.common.appearance_toolbar_icon_size = 32;
    }),
    ("net-colors-shape", |s| s.net_colors_shape_scene()),
    ("net-colors-highlight", |s| s.net_colors_highlight_scene()),
    ("ratsnest-local", |s| s.ratsnest_scene(true)),
    ("route-drag-ratsnest", |s| s.drag_ratsnest_scene()),
    ("move-individually", |s| tools::individually_scene(s)),
    ("bench-drag", tools::bench_drag_scene),
    ("move-free-pad", tools::free_pad_scene),
    ("move-reference", |s| tools::reference_scene(s)),
    ("layer-presets", |s| layers_panel::presets::scene(s, false)),
    ("update-notice", |s| crate::update_notice::scene(&mut s.updates)),
    ("layer-preset-switcher", |s| layers_panel::presets::scene(s, true)),
    ("layer-viewports", |s| layers_panel::viewports::scene(s, false)),
    ("layer-viewport-switcher", |s| layers_panel::viewports::scene(s, true)),
    ("net-inspector", |s| net_inspector::scene(s, false)),
    ("net-inspector-classes", |s| net_inspector::scene(s, true)),
    ("search-pane", |s| search_pane::scene(s, View::Board, 0)),
    ("search-pane-zones", |s| search_pane::scene(s, View::Board, 1)),
    ("search-pane-drills", |s| {
        search_pane::scene(s, View::Board, 6);
        search_pane::click(s, 0, search_pane::Click::Replace);
        search_pane::click(s, 2, search_pane::Click::Toggle);
    }),
    ("search-pane-symbols", |s| search_pane::scene(s, View::Schematic, 0)),
    ("search-pane-labels", |s| search_pane::scene(s, View::Schematic, 3)),
    ("footprint-3d-models", |s| {
        inspector::scene(s, "footprint", false);
        s.item_action(model::ItemAction::FootprintProperties);
        let ids = s.palette.form.as_ref().map(|form| form.ids.clone()).unwrap_or_default();
        s.open_footprint_models(&ids);
    }),
    ("select-3d-model", |s| {
        inspector::scene(s, "footprint", false);
        s.item_action(model::ItemAction::FootprintProperties);
        let ids = s.palette.form.as_ref().map(|form| form.ids.clone()).unwrap_or_default();
        s.open_footprint_models(&ids);
        viewer3d::select_model::scene(s);
    }),
    ("unused-pads", |s| dialog_scene(s, Action::RemoveUnusedPads, &[], &["selected_only"])),
    ("update-footprints", |s| dialog_scene(s, Action::UpdateFootprints, &[], &[])),
    ("migrate-3d-models", |s| dialog_scene(s, Action::Migrate3DModels, &[], &[])),
    ("migrate-3d-models-rows", |s| {
        use crate::dialogs::pcb::migrate_3d_models::{Missing, show_rows};
        dialog_scene(s, Action::Migrate3DModels, &[], &[]);
        let rows = [
            Missing { name: "R_0805.wrl".into(), candidates: vec![("R_0805_2012Metric.step   -   0.93".into(), "C:/m/R_0805_2012Metric.step".into()), ("R_0603_1608Metric.step   -   0.71".into(), "C:/m/R_0603_1608Metric.step".into())] },
            Missing { name: "LED_D5.0mm.wrl".into(), candidates: vec![("LED_D5.0mm.step   -   1.00".into(), "C:/m/LED_D5.0mm.step".into())] },
            Missing { name: "Mystery.wrl".into(), candidates: Vec::new() },
        ];
        if let Some(form) = s.palette.form.as_mut() {
            show_rows(form, &rows);
        }
        s.migrate_3d_external_file("D:/models/my_led.step");
    }),
    ("update-footprints-report", |s| {
        dialog_scene(s, Action::UpdateFootprints, &[], &[]);
        palette::form::apply(s);
    }),
    ("cleanup-graphics", |s| {
        for _ in 0..2 {
            s.engine_call(Call { command: "board.add_line".into(), args: json!({ "start": [100_000_000, 90_000_000], "end": [105_000_000, 90_000_000], "layer": "F.Silkscreen" }) });
        }
        dialog_scene(s, Action::CleanupGraphics, &[], &["merge_rects", "delete_redundant"]);
        (crate::dialogs::pcb::CLEANUP_GRAPHICS.buttons[0].press)(s);
    }),
    ("cleanup-tracks", |s| {
        for _ in 0..2 {
            s.engine_call(Call { command: "board.add_track".into(), args: json!({ "layer": "F.Cu", "start": [100_000_000, 90_000_000], "end": [105_000_000, 90_000_000], "width": 250_000 }) });
        }
        dialog_scene(s, Action::CleanupTracks, &[], &[]);
        (crate::dialogs::pcb::CLEANUP_TRACKS_AND_VIAS.buttons[0].press)(s);
    }),
    ("toast-long-title", |s| s.toast("Update or change footprints from the library", "2 items changed.", true)),
    ("toast-action", |s| s.toast_with_action("Fabrication files written", "12 files in fab/.", ("Open project folder", keymap::Action::BrowseProject))),
    ("hotkey-feedback", |s| {
        s.ui.common.input_hotkey_feedback = true;
        s.run(Action::MagneticSnapAllLayers);
    }),
    ("zone-manager", |s| {
        overlapping_zones(s);
        s.run(Action::ZoneManager);
        let rows = s.palette.form.as_ref().map(|form| crate::dialogs::pcb::zone_manager::order(s, form)).unwrap_or_default();
        if let Some(&row) = rows.get(1) {
            crate::dialogs::pcb::zone_manager::select(s, row);
        }
    }),
    ("reannotate", |s| {
        fill_dialog(s, Action::Reannotate, &[], &[]);
        (crate::dialogs::pcb::REANNOTATE.buttons[0].press)(s);
    }),
    ("footprint-associations", |s| dialog_scene(s, Action::FootprintAssociations, &[], &[])),
    ("find", |s| {
        s.set_view(View::Board);
        s.run(Action::Find);
        if let Some(bar) = s.find_bar.as_mut() {
            bar.edit = TextEdit::new("R18");
        }
        find_bar::search(s, true);
    }),
    ("find-options", |s| {
        s.set_view(View::Board);
        s.run(Action::Find);
        if let Some(bar) = s.find_bar.as_mut() {
            bar.edit = TextEdit::new("R18");
            bar.more = true;
        }
        find_bar::search(s, true);
    }),
    ("import-netlist", |s| {
        s.set_view(View::Board);
        let file = std::env::temp_dir().join("kelvin-scene-import.net");
        let netlist = r#"(export (version "E") (components (comp (ref "R1") (value "4k7") (footprint "") (libsource (lib "Device") (part "R")) (sheetpath (names "/") (tstamps "/")) (tstamps "00000000-0000-0000-0000-000000000000"))))"#;
        if std::fs::write(&file, netlist).is_ok() {
            crate::dialogs::open(s, &crate::dialogs::pcb::IMPORT_NETLIST);
            if let Some(form) = s.palette.form.as_mut() {
                form.fill("netlist", &file.to_string_lossy());
                form.choose("match", "reference");
            }
            (crate::dialogs::pcb::IMPORT_NETLIST.buttons[0].press)(s);
        }
    }),
    ("import-netlist-browse", |s| {
        s.set_view(View::Board);
        crate::dialogs::open(s, &crate::dialogs::pcb::IMPORT_NETLIST);
        if let Some(form) = s.palette.form.as_mut() {
            palette::form_import::show_browse(form);
        }
    }),
    ("find-schematic", |s| {
        s.set_view(View::Schematic);
        s.run(Action::Find);
        if let Some(bar) = s.find_bar.as_mut() {
            bar.edit = TextEdit::new("BAT43");
            bar.replace = TextEdit::new("BAT54");
            bar.replacing = true;
            bar.more = true;
        }
        find_bar::search(s, true);
    }),
    ("find-net-names", |s| {
        s.set_view(View::Schematic);
        s.run(Action::Find);
        if let Some(bar) = s.find_bar.as_mut() {
            bar.edit = TextEdit::new("GND");
            bar.options.net_names = true;
            bar.more = true;
        }
        find_bar::search(s, true);
    }),
    ("find-regex", |s| {
        s.set_view(View::Schematic);
        s.run(Action::Find);
        if let Some(bar) = s.find_bar.as_mut() {
            bar.edit = TextEdit::new("BAT[0-9]+");
            bar.options.regex = true;
        }
        find_bar::search(s, true);
    }),
    ("get-footprint", |s| {
        s.set_view(View::Board);
        s.run(Action::GetAndMoveFootprint);
        if let Some(form) = s.palette.form.as_mut() {
            form.fill("reference", "R1");
            form.picker = Some(0);
        }
        palette::form::check(s);
    }),
    ("generators-empty", |s| {
        s.set_view(View::Board);
        s.run(Action::GeneratorsManager);
    }),
    ("generators", crate::generators_dialog::scenes::open),
    ("generators-selected", crate::generators_dialog::scenes::selected),
    ("change-footprints", |s| dialog_scene(s, Action::ChangeFootprints, &[("footprint", "Resistor_SMD:R_0603_1608Metric")], &[])),
    ("outset", |s| dialog_scene(s, Action::OutsetItems, &[], &[])),
    ("footprint-pinned-library", |s| {
        s.show_footprint_editor();
        s.open_library_footprint("footprints:TO-92".into(), true);
        s.run(Action::LibraryPin);
        palette::menu::open_tree_menu(s, [330.0, 150.0], None, Some((kelvin_engine::library::LibraryKind::Footprint, "footprints".into())));
    }),
    ("push-pad-properties", |s| {
        s.show_footprint_editor();
        s.open_library_footprint("footprints:TO-92".into(), true);
        let odd = s.footprint_editor.board.as_ref().and_then(|board| board.footprints[0].pads.first()).map(|pad| pad.uuid);
        s.selected = std::sync::Arc::new(odd.into_iter().collect());
        s.run(Action::PushPadSettings);
    }),
    ("footprint-properties", |s| {
        s.show_footprint_editor();
        s.open_library_footprint("footprints:TO-92".into(), true);
        s.run(Action::FootprintProperties);
    }),
    ("footprint-properties-layers", |s| {
        s.show_footprint_editor();
        s.open_library_footprint("footprints:TO-92".into(), true);
        s.run(Action::FootprintProperties);
        if let Some(form) = s.palette.form.as_mut() {
            form.toggle("custom_stackup", true);
            form.choose("copper_layers", "4");
            form.fill("user_layers", "User.1, User.2");
            form.fill("private_layers", "Dwgs.User");
        }
        palette::form::check(s);
    }),
    ("board-group-entered", board_group_entered_scene),
    ("footprint-wizard", |s| footprint_wizard_scene(s, false)),
    ("footprint-wizard-page-2", |s| footprint_wizard_scene(s, true)),
    ("footprint-checker", |s| {
        s.show_footprint_editor();
        s.open_library_footprint("footprints:TO-92".into(), true);
        let pad = s.footprint_editor.board.as_ref().and_then(|board| board.footprints[0].pads.get(1)).map(|pad| pad.uuid);
        if let Some(pad) = pad {
            s.engine_call(Call { command: "footprint_item.move".into(), args: json!({ "ids": [pad.to_string()], "dx": -1_270_000 }) });
        }
        s.run(Action::FootprintChecker);
    }),
    ("footprint-checker-chosen", |s| {
        s.show_footprint_editor();
        s.open_library_footprint("footprints:TO-92".into(), true);
        let pad = s.footprint_editor.board.as_ref().and_then(|board| board.footprints[0].pads.get(1)).map(|pad| pad.uuid);
        if let Some(pad) = pad {
            s.engine_call(Call { command: "footprint_item.move".into(), args: json!({ "ids": [pad.to_string()], "dx": -1_270_000 }) });
        }
        s.run(Action::FootprintChecker);
        let first = s.palette.form.as_ref().and_then(|form| form.targets.first().cloned());
        if let (Some((message, at, items)), Some(checker)) = (first, s.palette.form.as_mut().and_then(|form| form.checker.as_deref_mut())) {
            checker.selected = Some(message);
            s.go_to_marker(at, &items);
        }
    }),
    ("outset-error", |s| dialog_scene(s, Action::OutsetItems, &[("width", "0")], &["round_to_grid"])),
    ("outset-presets", |s| {
        dialog_scene(s, Action::OutsetItems, &[], &["round_to_grid"]);
        if let Some(form) = s.palette.form.as_mut() {
            form.picker = form.fields.iter().position(|f| f.def.name == "outset");
        }
    }),
    ("outset-layer", |s| {
        dialog_scene(s, Action::OutsetItems, &[], &[]);
        if let Some(form) = s.palette.form.as_mut() {
            if let Some(field) = form.fields.iter_mut().find(|f| f.def.name == "copy_layers") {
                field.input = palette::form::Input::Toggle(Some(false));
            }
            form.fill("layer", "F.Silkscreen");
            let dialog = form.dialog.expect("a dialog form");
            (dialog.changed)(form, "copy_layers");
        }
        palette::form::check(s);
    }),
    ("update-pcb", |s| {
        s.set_view(View::Board);
        crate::dialogs::open(s, &crate::dialogs::pcb::UPDATE_PCB);
    }),
    ("update-pcb-report", |s| {
        s.set_view(View::Board);
        crate::dialogs::open(s, &crate::dialogs::pcb::UPDATE_PCB);
        (crate::dialogs::pcb::UPDATE_PCB.buttons[0].press)(s);
    }),
    ("annotate", |s| sch_dialog_scene(s, Action::Annotate, &[], &[])),
    ("sch-edit-text-graphics", |s| sch_dialog_scene(s, Action::SchEditTextAndGraphics, &[("filter_reference", "R*"), ("text_size", "1.5")], &[])),
    ("update-symbols", |s| sch_dialog_scene(s, Action::UpdateSymbols, &[], &[])),
    ("update-symbols-fields", |s| {
        s.set_view(View::Schematic);
        let symbol = s.engine.as_ref().and_then(|engine| {
            engine.design().schematic().screens.iter().flat_map(|loaded| loaded.screen.items.iter()).find_map(|item| match item {
                kelvin_engine::sch::screen::SchItem::Symbol(symbol) if !symbol.prefix.starts_with('#') => Some(symbol.uuid),
                _ => None,
            })
        });
        for name in ["MPN", "Supplier", "Tolerance"] {
            s.engine_call(kelvin_engine::core::Call { command: "symbol.field_add".into(), args: json!({ "id": symbol.map(|id| id.to_string()), "name": name }) });
        }
        sch_dialog_scene(s, Action::UpdateSymbols, &[], &[]);
        if let Some(form) = s.palette.form.as_mut() {
            form.tick("user_field_names", "Supplier", false);
        }
    }),
    ("update-symbols-match", |s| {
        sch_dialog_scene(s, Action::UpdateSymbols, &[], &[]);
        if let Some(form) = s.palette.form.as_mut() {
            form.choose("scope", "reference");
            form.fill("reference", "R*");
        }
        palette::form::check(s);
    }),
    ("update-symbols-messages", |s| {
        sch_dialog_scene(s, Action::UpdateSymbols, &[], &[]);
        if let Some(form) = s.palette.form.as_mut() {
            form.choose("scope", "reference");
            form.fill("reference", "R1*");
        }
        palette::form::apply(s);
    }),
    ("change-symbols", |s| sch_dialog_scene(s, Action::ChangeSymbols, &[("reference", "R*"), ("new_lib_id", "Device:R_Small")], &[])),
    ("annotate-messages", |s| {
        sch_dialog_scene(s, Action::Annotate, &[], &[]);
        palette::form::apply(s);
    }),
    ("annotate-cleared", |s| {
        sch_dialog_scene(s, Action::Annotate, &[], &[]);
        (crate::dialogs::sch::ANNOTATE.buttons[0].press)(s);
    }),
    ("annotate-reset", |s| sch_dialog_scene(s, Action::Annotate, &[], &["options", "order"])),
    ("annotate-error", |s| sch_dialog_scene(s, Action::Annotate, &[("start_number", "ten")], &[])),
    ("assign-netclass", crate::dialogs::sch::assign_netclass::scene),
    ("assign-netclass-wide", crate::dialogs::sch::assign_netclass::scene_wide),
    ("assign-netclass-board", crate::dialogs::sch::assign_netclass::scene_board),
    ("text-item-properties", crate::dialogs::sch::field_properties::scene),
    ("text-item-properties-unit", crate::dialogs::sch::field_properties::scene_unit),
    ("text-item-properties-footprint", crate::dialogs::sch::field_properties::scene_footprint_chooser),
    ("migrate-buses", crate::dialogs::sch::bus_migration::scene),
    ("pin-alternates", crate::dialogs::sch::pin_alternates::scene),
    ("migrate-buses-accepted", crate::dialogs::sch::bus_migration::scene_accepted),
    ("sheet-import-graphics", |s| import_sheet::scene(s, "form")),
    ("sheet-import-graphics-placed", |s| import_sheet::scene(s, "placed")),
    ("sheet-import-graphics-follow", |s| import_sheet::scene(s, "follow")),
    ("symbol-import-graphics", |s| import_sheet::symbol_scene(s, false)),
    ("symbol-import-graphics-follow", |s| import_sheet::symbol_scene(s, true)),
    ("increment", |s| sch_dialog_scene(s, Action::IncrementAnnotations, &[("first", "U1")], &["sheets"])),
    ("increment-error", |s| sch_dialog_scene(s, Action::IncrementAnnotations, &[("first", "U")], &[])),
    ("python-console", console::scene),
    ("find-replace", |s| find_replace_scene(s, "BAT43", "idle")),
    ("find-replace-found", |s| find_replace_scene(s, "BAT43", "found")),
    ("find-replace-done", |s| find_replace_scene(s, "BAT43", "all")),
    ("find-replace-none", |s| find_replace_scene(s, "QQQ", "found")),
    ("proposal", propose_move),
    ("agent-bar", agentbar::scenes::bar),
    ("agent-bar-empty", agentbar::scenes::empty),
    ("agent-bar-no-project", agentbar::scenes::no_project),
    ("agent-ghost", agentbar::scenes::ghost),
    ("agent-bar-waiting", agentbar::scenes::waiting),
    ("agent-bar-waiting-stale", agentbar::scenes::waiting_stale),
    ("agent-ghost-added", agentbar::scenes::added),
    ("agent-ghost-removed", agentbar::scenes::removed),
    ("agent-ghost-stale", agentbar::scenes::stale),
    ("agent-ghost-stale-unplaced", agentbar::scenes::stale_before_the_ghost),
    ("agent-bar-dark", |s| {
        agentbar::scenes::bar(s);
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
    }),
    ("agent-ghost-dark", |s| {
        agentbar::scenes::ghost(s);
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
    }),
    ("collapsed", |s| {
        s.ui.hierarchy_open = false;
        s.ui.layers_open = false;
    }),
    ("kicad-colors", |s| s.run(Action::CycleLayerColors)),
    ("kicad-classic", |s| {
        s.run(Action::CycleLayerColors);
        s.run(Action::CycleLayerColors);
    }),
    ("board", |s| s.ui.view = View::Board),
    ("board-dark", |s| {
        s.ui.view = View::Board;
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
    }),
    ("old-skool-via-color", |s| board_display::via_color_scene(s, true)),
    ("old-skool-via-color-off", |s| board_display::via_color_scene(s, false)),
    ("force-show-fields", |s| board_display::force_show_fields_scene(s, true)),
    ("force-show-fields-off", |s| board_display::force_show_fields_scene(s, false)),
    ("board-display-origin", |s| {
        s.ui.view = View::Board;
        s.engine_call(Call { command: "board.set_origin".into(), args: json!({ "type": "grid", "point": [100_000_000, 80_000_000] }) });
        s.ui.pcbnew.pcb_display_origin_mode = 2;
        s.ui.pcbnew.pcb_display_origin_invert_x_axis = true;
        s.ui.pointer = Some([700.0, 400.0]);
        s.update_readouts();
    }),
    ("board-page-limits", |s| {
        s.ui.view = View::Board;
        let Some((_, board)) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()) else { return };
        let mils_to_nm = 25_400.0;
        let corner = V2::new((board.page.width_mils * mils_to_nm) as i32, (board.page.height_mils * mils_to_nm) as i32);
        let insets = s.panel_insets(View::Board);
        s.canvases[BOARD].fit(V2::ZERO, corner, insets);
    }),
    ("move-courtyard-conflict", tools::courtyard_scene),
    ("craft-guides", |s| tools::guides_scene(s, [95.0, 115.0], 18.0)),
    ("craft-guides-short", |s| tools::gap_guides_scene(s, 1_000_000, 0, 24.0)),
    ("craft-guides-long", |s| tools::gap_guides_scene(s, 100_250_000, 0, 3.0)),
    ("craft-guides-rows", |s| tools::gap_guides_scene(s, 1_000_000, 1, 24.0)),
    ("craft-rubber", |s| tools::sheet_scene_at(s, [129.54, 129.54], 12.0)),
    ("move-ratsnest", |s| {
        s.ui.view = View::Board;
        s.engine_call(Call { command: "board.delete_items".into(), args: json!({ "tracks": true, "zones": true }) });
        while s.connecting.is_some() {
            s.take_connected();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        tools::courtyard_scene(s);
    }),
    ("move-track-ratsnest", |s| {
        s.ui.view = View::Board;
        while s.connecting.is_some() {
            s.take_connected();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let Some(board) = s.engine.as_ref().map(|e| e.design().pcb()) else { return };
        let Some((track, from)) = board.tracks.iter().find_map(|track| if let kelvin_engine::pcb::track::BoardTrack::Track(t) = track { (t.net > 0 && t.mid.is_none() && (t.end - t.start).x.abs() > 2_000_000).then_some((t.uuid, t.start)) } else { None }) else { return };
        let away = from + V2::new(-14_000_000, 10_000_000);
        s.ui.pcbnew.pcb_display_ratsnest_footprint = true;
        s.set_selection(std::iter::once(track).collect());
        s.canvases[BOARD].jump_to(([f64::from(from.x) - 7_000_000.0, f64::from(from.y) + 5_000_000.0], 300.0 / 30_000_000.0));
        s.ui.pointer = Some(tools::screen(s, from));
        tools::start_move(s);
        let target = tools::screen(s, away);
        tools::moved(s, target, &mut rune::Tx::default());
    }),
    ("clarify-highlight", tools::clarify_highlight_scene),
    ("route-tool-idle", |s| tools::route_scene(s, "idle")),
    ("route-tool", |s| tools::route_scene(s, "head")),
    ("route-selected", |s| tools::route_scene(s, "selected")),
    ("route-autoroute-failed", |s| tools::route_scene(s, "autoroute")),
    ("route-autoroute-running", |s| tools::route_scene(s, "autoroute-running")),
    ("route-shove", |s| tools::route_scene(s, "shove")),
    ("route-pair", |s| tools::route_scene(s, "pair")),
    ("route-highlight", |s| tools::route_scene(s, "highlight")),
    ("highlight-two-nets", |s| {
        s.set_view(View::Board);
        let Some((_, board)) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()) else { return };
        let mut seen = HashSet::new();
        let pads: Vec<Kiid> = board.footprints.iter().flat_map(|f| f.pads.iter()).filter(|pad| pad.net > 0 && seen.insert(pad.net)).take(2).map(|pad| pad.uuid).collect();
        s.selected = std::sync::Arc::new(pads.into_iter().collect());
        s.run(Action::HighlightNetSelection);
    }),
    ("route-sizes", |s| tools::sizes_scene(s, "open")),
    ("route-sizes-error", |s| tools::sizes_scene(s, "error")),
    ("route-sizes-walk", |s| tools::sizes_scene(s, "walk")),
    ("route-via-layer", tools::via_scene),
    ("break-track-locked", tools::break_scene),
    ("inspect-pick-clearance", tools::inspect_pick_scene),
    ("layer-pair", |s| tools::pair_scene(s, "open")),
    ("layer-pair-inner", |s| tools::pair_scene(s, "inner")),
    ("layer-pair-presets", |s| tools::pair_scene(s, "presets")),
    ("route-drag", |s| tools::route_scene(s, "drag")),
    ("route-drag-free", |s| tools::route_scene(s, "drag-free")),
    ("route-drag-footprint", |s| tools::route_scene(s, "drag-footprint")),
    ("draw-idle", |s| tools::draw_scene(s, "line", "idle")),
    ("draw-line", |s| tools::draw_scene(s, "line", "started")),
    ("draw-snap-line", |s| tools::draw_scene(s, "line", "snap-line")),
    ("draw-line-commit", |s| tools::draw_scene(s, "line", "commit")),
    ("draw-rectangle", |s| tools::draw_scene(s, "rectangle", "started")),
    ("draw-rectangle-commit", |s| tools::draw_scene(s, "rectangle", "commit")),
    ("draw-circle", |s| tools::draw_scene(s, "circle", "started")),
    ("draw-arc-radius", |s| tools::draw_scene(s, "arc", "arc-radius")),
    ("draw-arc", |s| tools::draw_scene(s, "arc", "started")),
    ("draw-arc-commit", |s| tools::draw_scene(s, "arc", "commit")),
    ("draw-textbox-idle", |s| tools::draw_scene(s, "textbox", "idle")),
    ("draw-textbox", |s| tools::draw_scene(s, "textbox", "started")),
    ("draw-textbox-form", |s| tools::draw_scene(s, "textbox", "commit")),
    ("draw-point", |s| tools::draw_scene(s, "point", "started")),
    ("draw-image-idle", |s| tools::draw_scene(s, "image", "idle")),
    ("draw-barcode-idle", |s| tools::draw_scene(s, "barcode", "idle")),
    ("draw-barcode-placed", |s| tools::draw_scene(s, "barcode", "commit")),
    ("draw-characteristics", |s| tools::draw_scene(s, "characteristics", "started")),
    ("draw-stackup", |s| tools::draw_scene(s, "stackup", "started")),
    ("draw-characteristics-idle", |s| tools::draw_scene(s, "characteristics", "idle")),
    ("draw-stackup-idle", |s| tools::draw_scene(s, "stackup", "idle")),
    ("draw-characteristics-commit", |s| tools::draw_scene(s, "characteristics", "commit")),
    ("draw-stackup-commit", |s| tools::draw_scene(s, "stackup", "commit")),
    ("long-command-form", |s| {
        palette::open_form(s, "board_defaults.set");
        s.ui.palette_open = true;
    }),
    ("paste-carry", |s| {
        s.ui.view = View::Board;
        select_footprints(s, &["U1"]);
        let reference = s.engine.as_ref().and_then(|engine| engine.design().pcb().footprints.iter().find(|footprint| footprint.reference() == "U1").map(|footprint| footprint.pos));
        if let Some(text) = s.selection_text_at(reference) {
            s.ui.pointer = Some([900.0, 520.0]);
            s.paste_text(&text);
            tools::moved(s, [900.0, 520.0], &mut Tx::default());
        }
    }),
    ("duplicate-carry", |s| {
        s.ui.view = View::Board;
        select_footprints(s, &["U1"]);
        s.ui.pointer = Some([700.0, 400.0]);
        s.run(Action::Command("common.Interactive.duplicate"));
        tools::moved(s, [980.0, 560.0], &mut Tx::default());
    }),
    ("draw-via-track", |s| {
        s.ui.view = View::Board;
        tools::via_track_scene(s);
    }),
    ("rehatch", |s| {
        s.ui.view = View::Board;
        s.engine_call(kelvin_engine::core::Call { command: "board.add_rectangle".into(), args: serde_json::json!({ "layer": "F.Silkscreen", "start": [100_000_000, 60_000_000], "end": [125_000_000, 75_000_000], "width": 300_000 }) });
        let Some(id) = s.engine.as_ref().and_then(|engine| engine.design().pcb().drawings.last().map(|drawing| drawing.uuid())) else { return };
        s.engine_call(kelvin_engine::core::Call { command: "item.set".into(), args: serde_json::json!({ "id": id.to_string(), "property": "Fill", "value": "Cross-hatch" }) });
        s.engine_call(kelvin_engine::core::Call { command: "item.move".into(), args: serde_json::json!({ "ids": [id.to_string()], "dx": 10_000_000, "dy": 8_000_000 }) });
    }),
    ("offset-tool", |s| {
        s.ui.view = View::Board;
        select_footprints(s, &["U1"]);
        tools::offset_scene(s, [620.0, 440.0], [760.0, 400.0]);
    }),
    ("microwave-line-preview", |s| {
        s.ui.view = View::Board;
        tools::start_microwave_line(s);
        tools::microwave_line_scene(s, [600.0, 430.0], [860.0, 380.0]);
    }),
    ("microwave-gap-carry", |s| {
        s.ui.palette_open = true;
        palette::open_form(s, "board.add_microwave_gap");
        if let Some(form) = s.palette.form.as_mut() {
            form.fill("size", "2000000");
            form.fill("track_width", "1500000");
        }
        palette::form::check(s);
        palette::form::apply(s);
        tools::moved(s, [720.0, 380.0], &mut Tx::default());
    }),
    ("reference-image-carry", |s| {
        s.ui.view = View::Board;
        tools::draw_action(s, Action::DrawReferenceImage);
        if let Some(form) = s.palette.form.as_mut() {
            form.fill("file", crate::test_ref::corpus("kicad/qa/tests/cli/resources/square_base.png"));
        }
        palette::form::check(s);
        palette::form::apply(s);
        tools::moved(s, [720.0, 420.0], &mut Tx::default());
    }),
    ("reference-image-point-editor", |s| {
        s.set_view(View::Board);
        s.engine_call(kelvin_engine::core::Call { command: "board.add_reference_image".into(), args: serde_json::json!({ "layer": "F.Fab", "at": [93_000_000, 52_000_000], "file": crate::test_ref::corpus("kicad/qa/tests/cli/resources/square_base.png") }) });
        let image = s.last_added.first().copied();
        if let Some(id) = image {
            s.engine_call(kelvin_engine::core::Call { command: "image.edit".into(), args: serde_json::json!({ "ids": [id.to_string()], "scale": 0.25 }) });
        }
        s.set_selection(image.into_iter().collect());
    }),
    ("paste-image-carry", |s| {
        s.ui.view = View::Board;
        let png = std::fs::read(crate::test_ref::corpus("kicad/qa/tests/cli/resources/square_base.png")).expect("the reference image is read");
        s.ui.pointer = Some([720.0, 420.0]);
        s.paste_content("", Some(kelvin_engine::sch::items::base64_encode(&png)));
        tools::moved(s, [720.0, 420.0], &mut Tx::default());
    }),
    ("table-cells-selected", tools::table_cells_scene),
    ("table-cell-point-editor", tools::table_cell_point_editor_scene),
    ("group-point-editor", |s| {
        s.set_view(View::Board);
        let mut ids = Vec::new();
        for (start, end) in [([100_000_000, 60_000_000], [125_000_000, 60_000_000]), ([100_000_000, 75_000_000], [125_000_000, 75_000_000]), ([100_000_000, 60_000_000], [112_000_000, 78_000_000])] {
            s.engine_call(kelvin_engine::core::Call { command: "board.add_line".into(), args: serde_json::json!({ "layer": "F.Silkscreen", "start": start, "end": end, "width": 400_000 }) });
            ids.extend(s.last_added.first().map(|id| id.to_string()));
        }
        s.engine_call(kelvin_engine::core::Call { command: "board_item.group".into(), args: serde_json::json!({ "ids": ids }) });
        let group = s.last_added.first().copied();
        s.set_selection(group.into_iter().collect());
    }),
    ("edit-vertices", |s| {
        s.set_view(View::Board);
        let Some(id) = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).and_then(|(_, board)| board.zones.first().map(|zone| zone.uuid)) else { return };
        s.set_selection(std::iter::once(id).collect());
        s.run_kicad_action("pcbnew.InteractiveEdit.editVertices");
    }),
    ("footprint-dimensions", |s| {
        s.show_footprint_editor();
        s.open_library_footprint("footprints:TO-92".into(), true);
        let Some(document) = s.footprint_editor.open.clone() else { return };
        let call = |command: &str, args: serde_json::Value| kelvin_engine::core::Call { command: command.into(), args };
        s.engine_call(call("board.add_dimension_aligned", serde_json::json!({ "document": document, "layer": "F.Fab", "start": [-2_540_000, 0], "end": [2_540_000, 0], "height": 4_500_000 })));
        s.engine_call(call("board.add_dimension_radial", serde_json::json!({ "document": document, "layer": "F.Fab", "center": [0, 0], "end": [2_540_000, 2_540_000] })));
        s.engine_call(call("board.add_point", serde_json::json!({ "document": document, "layer": "F.Fab", "at": [0, -3_000_000] })));
    }),
    ("footprint-point-editor", |s| {
        s.show_footprint_editor();
        s.open_library_footprint("footprints:TO-92".into(), true);
        let Some(document) = s.footprint_editor.open.clone() else { return };
        s.engine_call(kelvin_engine::core::Call { command: "board.add_arc".into(), args: serde_json::json!({ "document": document, "layer": "F.SilkS", "center": [0, 0], "start": [4_000_000, 0], "end": [0, 4_000_000], "clockwise": false }) });
        let arc = s.last_added.first().copied();
        s.set_selection(arc.into_iter().collect());
    }),
    ("footprint-pad-point-editor", |s| {
        s.show_footprint_editor();
        s.open_library_footprint("footprints:TO-92".into(), true);
        let Some(document) = s.footprint_editor.open.clone() else { return };
        let pad = s.engine.as_ref().and_then(|engine| {
            let doc = engine.design().document(&document).ok()?;
            engine.design().footprint(doc).pads.iter().find(|pad| pad.number == "2").map(|pad| pad.uuid)
        });
        s.set_selection(pad.into_iter().collect());
    }),
    ("footprint-text-box-point-editor", |s| {
        s.show_footprint_editor();
        s.open_library_footprint("footprints:TO-92".into(), true);
        let Some(document) = s.footprint_editor.open.clone() else { return };
        s.engine_call(kelvin_engine::core::Call { command: "board.add_text_box".into(), args: serde_json::json!({ "document": document, "layer": "F.Fab", "start": [-3_000_000, 1_200_000], "end": [3_000_000, 4_400_000], "text": "TO-92 pin 1 left" }) });
        let text_box = s.last_added.first().copied();
        s.set_selection(text_box.into_iter().collect());
    }),
    ("footprint-dimension-point-editor", |s| {
        s.show_footprint_editor();
        s.open_library_footprint("footprints:TO-92".into(), true);
        let Some(document) = s.footprint_editor.open.clone() else { return };
        s.engine_call(kelvin_engine::core::Call { command: "board.add_dimension_aligned".into(), args: serde_json::json!({ "document": document, "layer": "F.Fab", "start": [-2_540_000, 0], "end": [2_540_000, 0], "height": 2_800_000 }) });
        let dimension = s.last_added.first().copied();
        s.set_selection(dimension.into_iter().collect());
    }),
    ("footprint-rule-area", |s| {
        s.show_footprint_editor();
        s.open_library_footprint("footprints:TO-92".into(), true);
        let Some(document) = s.footprint_editor.open.clone() else { return };
        s.engine_call(kelvin_engine::core::Call { command: "board.add_rule_area".into(), args: serde_json::json!({ "document": document, "layer": "F.Cu", "points": [[-4_000_000, -4_000_000], [4_000_000, -4_000_000], [4_000_000, 4_000_000], [-4_000_000, 4_000_000]] }) });
    }),
    ("footprint-text-table", |s| {
        s.show_footprint_editor();
        s.open_library_footprint("footprints:TO-92".into(), true);
        let Some(document) = s.footprint_editor.open.clone() else { return };
        s.engine_call(kelvin_engine::core::Call { command: "board.add_text".into(), args: serde_json::json!({ "document": document, "layer": "F.SilkS", "at": [0, 2_500_000], "text": "TO-92" }) });
        s.engine_call(kelvin_engine::core::Call { command: "board.add_table".into(), args: serde_json::json!({ "document": document, "layer": "F.Fab", "start": [-4_000_000, 4_000_000], "end": [4_000_000, 7_000_000] }) });
        let table = s.engine.as_ref().and_then(|engine| {
            let doc = engine.design().document(&document).ok()?;
            engine.design().footprint(doc).drawings.iter().find_map(|drawing| if let kelvin_engine::pcb::item::Drawing::Table(table) = drawing { Some(table.uuid) } else { None })
        });
        s.set_selection(table.into_iter().collect());
    }),
    ("page-settings-schematic", |s| {
        s.set_view(View::Schematic);
        crate::dialogs::open(s, &crate::dialogs::page_settings::SCHEMATIC);
    }),
    ("board-page-fit", |s| {
        s.set_view(View::Board);
        s.zoom_to_area(V2::ZERO, V2::new(297_000_000, 210_000_000));
    }),
    ("page-settings-board", |s| {
        s.set_view(View::Board);
        crate::dialogs::open(s, &crate::dialogs::page_settings::BOARD);
        if let Some(form) = s.palette.form.as_mut() {
            form.choose("paper", "User");
        }
        palette::form::check(s);
    }),
    ("microwave-polygon-file", |s| {
        s.ui.view = View::Board;
        s.ui.palette_open = true;
        palette::open_form(s, "board.add_microwave_polygon");
        if let Some(form) = s.palette.form.as_mut() {
            palette::form_import::show_browse(form);
        }
    }),
    ("draw-import-form", |s| tools::import_scene(s, "form")),
    ("draw-import-dxf", |s| tools::import_scene(s, "dxf")),
    ("draw-import-error", |s| tools::import_scene(s, "error")),
    ("draw-import-browse", |s| tools::import_scene(s, "browse")),
    ("draw-import-position", |s| tools::import_scene(s, "position")),
    ("draw-import", |s| tools::import_scene(s, "started")),
    ("draw-import-commit", |s| tools::import_scene(s, "commit")),
    ("draw-table", |s| tools::draw_scene(s, "table", "started")),
    ("draw-table-commit", |s| tools::draw_scene(s, "table", "commit")),
    ("table-properties", |s| tools::table_properties_scene(s, true)),
    ("group-properties", tools::group_properties_scene),
    ("image-properties", tools::image_properties_scene),
    ("table-properties-empty", |s| tools::table_properties_scene(s, false)),
    ("footprint-context-menu", |s| {
        s.show_footprint_editor();
        s.open_library_footprint("Package_SO:SOIC-8_3.9x4.9mm_P1.27mm".into(), true);
        let ids = s.footprint_editor.board.as_ref().map(|board| board.footprints[0].pads.iter().take(3).map(|pad| pad.uuid).collect()).unwrap_or_default();
        s.set_selection(ids);
        palette::menu::open(s, [640.0, 260.0]);
    }),
    ("footprint-tools-menu", |s| {
        s.show_footprint_editor();
        s.open_library_footprint("Package_SO:SOIC-8_3.9x4.9mm_P1.27mm".into(), true);
        palette::menu::toggle_flyout(s, "board-tool-more", &board_strip::FLYOUT);
        if let Some(menu) = s.palette.menu.as_mut() {
            menu.open = Some(3);
        }
    }),
    ("autoplace-progress", autoplace::progress_scene),
    ("autoplace-selected", |s| {
        let ids = s.engine.as_ref().map(|engine| engine.design().pcb().footprints.iter().take(6).map(|footprint| footprint.uuid).collect()).unwrap_or_default();
        s.set_selection(ids);
        s.run(keymap::Action::AutoplaceSelected);
    }),
    ("table-properties-syntax-help", |s| {
        tools::table_properties_scene(s, true);
        crate::dialogs::pcb::table_syntax_help(s);
    }),
    ("draw-via", |s| tools::draw_scene(s, "via", "started")),
    ("draw-via-nets", tools::via_nets_scene),
    ("draw-via-commit", |s| tools::draw_scene(s, "via", "commit")),
    ("draw-dim-aligned", |s| tools::draw_scene(s, "aligned", "started")),
    ("draw-dim-orthogonal", |s| tools::draw_scene(s, "orthogonal", "started")),
    ("draw-dim-center", |s| tools::draw_scene(s, "center", "started")),
    ("draw-dim-radial", |s| tools::draw_scene(s, "radial", "started")),
    ("draw-leader-idle", |s| tools::draw_scene(s, "leader", "idle")),
    ("draw-leader", |s| tools::draw_scene(s, "leader", "started")),
    ("draw-dim-aligned-commit", |s| tools::draw_scene(s, "aligned", "commit")),
    ("draw-bezier-control", |s| tools::draw_scene(s, "bezier", "control")),
    ("draw-bezier", |s| tools::draw_scene(s, "bezier", "started")),
    ("draw-bezier-commit", |s| tools::draw_scene(s, "bezier", "commit")),
    ("draw-polygon", |s| tools::draw_scene(s, "polygon", "started")),
    ("draw-polygon-commit", |s| tools::draw_scene(s, "polygon", "commit")),
    ("draw-zone-idle", |s| tools::draw_scene(s, "zone", "idle")),
    ("draw-zone", |s| tools::draw_scene(s, "zone", "started")),
    ("draw-zone-commit", |s| tools::draw_scene(s, "zone", "commit")),
    ("draw-rule-area", |s| tools::draw_scene(s, "rule-area", "started")),
    ("tune-hover", |s| tools::tune_scene(s, "hover")),
    ("tune-preview", |s| tools::tune_scene(s, "preview")),
    ("tune-commit", |s| tools::tune_scene(s, "commit")),
    ("tune-drag", |s| tools::tune_scene(s, "drag")),
    ("tune-click", |s| tools::tune_scene(s, "click")),
    ("tune-settings", |s| tools::tuning_settings_scene(s, false)),
    ("tune-settings-target", |s| tools::tuning_settings_scene(s, true)),
    ("tune-settings-delay", tools::tuning_settings_delay_scene),
    ("place-footprint-chooser", |s| tools::footprint_place_scene(s, "chooser")),
    ("place-footprint-chooser-3d", |s| tools::footprint_place_scene(s, "chooser3d")),
    ("place-footprint", |s| tools::footprint_place_scene(s, "follow")),
    ("place-footprint-chooser-browse", |s| tools::footprint_place_scene(s, "browse")),
    ("place-footprint-chooser-recent", |s| tools::footprint_place_scene(s, "recent")),
    ("place-footprint-chooser-unselected", |s| tools::footprint_place_scene(s, "unselected")),
    ("tune-pair-preview", |s| tools::tune_scene(s, "pair-preview")),
    ("tune-skew-preview", |s| tools::tune_scene(s, "skew-preview")),
    ("draw-zone-settings", |s| tools::draw_scene(s, "zone", "settings")),
    ("draw-rule-area-settings", |s| tools::draw_scene(s, "rule-area", "settings")),
    ("technical", |s| {
        s.ui.view = View::Board;
        s.ui.technical_open = true;
    }),
    ("checks", |s| s.run(Action::RunErc)),
    ("compare-symbol", |s| {
        s.set_view(View::Schematic);
        s.selected = std::sync::Arc::new(s.doc.components.iter().flat_map(|c| c.symbols.iter()).map(|symbol| symbol.id).take(1).collect());
        s.diff_selected_symbol();
        if let Some(report) = s.checks.inspection.as_mut() {
            report.page = report.pages.len().saturating_sub(1);
        }
    }),
    ("compare-footprint", |s| {
        s.set_view(View::Board);
        let Some(engine) = s.engine.as_ref() else { return };
        let Some(id) = engine.design().pcb().footprints.iter().map(|footprint| footprint.uuid).find(|&id| engine.footprint_diff_pair(id).is_some()) else { return };
        s.selected = std::sync::Arc::new(std::iter::once(id).collect());
        s.diff_selected_footprint();
        if let Some(report) = s.checks.inspection.as_mut() {
            report.page = report.pages.len().saturating_sub(1);
        }
    }),
    ("compare-footprint-blend", |s| {
        SCENES.iter().find(|(name, _)| *name == "compare-footprint").map(|(_, build)| build(s));
        s.set_visual_blend(25);
    }),
    ("bare", |s| s.ui.panels = false),
    ("ds-grid", |s| {
        let grid = &mut s.ui.pl_editor.base.window.inner.grid;
        (grid.show, grid.style) = (true, 1);
        drawing_sheet_editor::scene(s, "Line");
    }),
    ("ds-crosshair", |s| {
        let cursor = &mut s.ui.pl_editor.base.window.inner.cursor;
        (cursor.always_show_cursor, cursor.cross_hair_mode) = (true, 1);
        s.ui.pointer = Some([700.0, 450.0]);
        drawing_sheet_editor::scene(s, "Line");
    }),
    ("ds-item", |s| drawing_sheet_editor::scene(s, "Text")),
    ("ds-user-theme", |s| drawing_sheet_editor::scene(s, "user-theme")),
    ("ds-line", |s| drawing_sheet_editor::scene(s, "Line")),
    ("ds-rect", |s| drawing_sheet_editor::scene(s, "Rectangle")),
    ("ds-polygon", |s| drawing_sheet_editor::scene(s, "Imported Shape")),
    ("ds-bitmap", |s| drawing_sheet_editor::scene(s, "Image")),
    ("ds-all", |s| drawing_sheet_editor::scene(s, "all")),
    ("ds-empty", |s| drawing_sheet_editor::scene(s, "empty")),
    ("ds-error", |s| drawing_sheet_editor::scene(s, "error")),
    ("ds-choice", |s| drawing_sheet_editor::scene(s, "choice")),
    ("ds-options", |s| drawing_sheet_editor::scene(s, "options")),
    ("ds-page", |s| drawing_sheet_editor::scene(s, "page")),
    ("ds-light", |s| drawing_sheet_editor::scene(s, "palette")),
    ("ds-keywords", |s| drawing_sheet_editor::scene(s, "keywords")),
    ("ds-append", |s| drawing_sheet_editor::scene(s, "append")),
    ("kicad-keys", |s| {
        s.keymap = Keymap::new(Preset::KiCad);
        s.ui.palette_open = true;
        s.ui.query = TextEdit::new(">zoom");
    }),
    ("drc", |s| {
        s.set_view(View::Board);
        s.run(Action::RunDrc);
    }),
    ("drc-path", |s| checks::scene(s, "drc-path")),
    ("checks-not-run", |s| checks::scene(s, "not-run")),
    ("checks-refill", |s| checks::scene(s, "refill")),
    ("checks-filtered", |s| checks::scene(s, "filtered")),
    ("checks-parity", |s| checks::scene(s, "parity")),
    ("checks-ignored", |s| checks::scene(s, "ignored")),
    ("checks-detail", |s| checks::scene(s, "detail")),
    ("checks-comment", |s| checks::scene(s, "comment")),
    ("checks-excluded", |s| checks::scene(s, "excluded")),
    ("checks-inspect-violation", |s| checks::scene(s, "inspect-violation")),
    ("checks-inspect-clearance", |s| checks::scene(s, "inspect-clearance")),
    ("checks-inspect-constraints", |s| checks::scene(s, "inspect-constraints")),
    ("checks-inspect-diff", |s| checks::scene(s, "inspect-diff")),
    ("checks-inspect-symbol", |s| checks::scene(s, "inspect-symbol")),
    ("checks-inspect-empty", |s| checks::scene(s, "inspect-empty")),
    ("checks-menu", |s| checks::scene(s, "menu")),
    ("checks-drc", |s| checks::scene(s, "drc")),
    ("palette-recent", palette::scenes::recent),
    ("palette-engine", palette::scenes::engine),
    ("palette-disabled", palette::scenes::disabled),
    ("palette-form", palette::scenes::form),
    ("palette-form-error", palette::scenes::form_error),
    ("palette-form-missing", palette::scenes::form_missing),
    ("palette-form-failed", palette::scenes::form_failed),
    ("about", palette::about::scene),
    ("about-version", palette::about::scene_version),
    ("about-license", palette::about::scene_license),
    ("hotkeys", palette::hotkeys::scene),
    ("hotkeys-conflict", palette::hotkeys::scene_conflict),
    ("hotkeys-capture", palette::hotkeys::scene_capture),
    ("hotkeys-changed", palette::hotkeys::scene_changed),
    ("context-menu", palette::scenes::context_menu),
    ("show-context-menu", palette::scenes::show_context_menu_action),
    ("context-zoom", palette::scenes::context_zoom),
    ("context-select", palette::scenes::context_select),
    ("context-footprint", palette::scenes::context_footprint),
    ("context-zone", palette::scenes::context_zone),
    ("context-footprint-editor-pad", palette::scenes::context_footprint_editor_pad),
    ("context-footprint-editor-zoom", palette::scenes::context_footprint_editor_zoom),
    ("context-symbol", palette::scenes::context_symbol),
    ("context-symbol-units", palette::scenes::context_symbol_units),
    ("context-table-cell", palette::scenes::context_table_cell),
    ("context-pins", palette::scenes::context_pins),
    ("probe-pin", palette::scenes::probe_pin),
    ("edit-symbol-copy", palette::scenes::edit_symbol_copy),
    ("wire-tool-menu", palette::scenes::wire_tool_menu),
    ("symbol-context-menu", palette::scenes::symbol_context_menu),
    ("symbol-context-zoom", palette::scenes::symbol_context_zoom),
    ("symbol-actions-flyout", |s| {
        s.show_symbol_editor();
        s.open_library_symbol("Device:R".into(), true);
        s.symbol_editor.actions_open = true;
    }),
    ("lib-shape-properties", |s| {
        s.show_symbol_editor();
        s.open_library_symbol("Amplifier_Operational:LM2904".into(), true);
        let shape = s.symbol_editor.parts.iter().find(|part| part.shape).map(|part| part.id);
        s.set_selection(shape.into_iter().collect());
        s.run(Action::Properties);
        if let Some(form) = s.palette.form.as_mut() {
            form.fill_length("stroke_width", 250_000);
            form.choose("fill", "color");
            form.fill("fill_color", "#c8e0ff");
        }
    }),
    ("symbol-editor-colors", |s| {
        s.show_symbol_editor();
        s.open_library_symbol("Device:R".into(), true);
        s.ui.symbol_editor.use_eeschema_color_settings = false;
        s.ui.symbol_editor.base.params.appearance_color_theme = "_builtin_classic".into();
        s.rebuild_symbol(true);
    }),
    ("preferences-symbol-colors", crate::preferences::scenes::symbol_colors),
    ("preferences-theme-files", crate::preferences::scenes::theme_files),
    ("new-symbol", |s| {
        s.show_symbol_editor();
        s.open_library_symbol("Amplifier_Operational:LM358".into(), true);
        s.run(Action::SymbolNewSymbol);
    }),
    ("new-symbol-derived", |s| {
        s.show_symbol_editor();
        s.open_library_symbol("Amplifier_Operational:LM358".into(), true);
        s.run(Action::SymbolNewSymbol);
        if let Some(form) = s.palette.form.as_mut() {
            form.fill("parent", "LM358");
        }
        crate::shell::palette::form::changed(s, "parent");
    }),
    ("update-schematic-from-pcb", |s| s.run(Action::UpdateSchematicFromPcb)),
    ("rescue-symbols", |s| s.run(Action::RescueSymbols)),
    ("remap-symbols", |s| s.run(Action::RemapSymbols)),
    ("select-connection-pins", |s| {
        s.set_view(View::Schematic);
        let (wires, pins): (Vec<Kiid>, HashSet<Kiid>) = {
            let Some(schematic) = s.engine.as_ref().and_then(|engine| engine.design().schematic.as_ref()) else { return };
            let screen = s.sheets.as_ref().expect("sheets").screen(schematic);
            let wires = screen.items.iter().filter_map(|item| match item { kelvin_engine::sch::screen::SchItem::Line(line) if line.layer == kelvin_engine::sch::items::LineLayer::Wire => Some(item.uuid()), _ => None }).collect();
            let pins = screen.items.iter().filter_map(|item| match item { kelvin_engine::sch::screen::SchItem::Symbol(symbol) => Some(symbol.pins.iter().map(|pin| pin.uuid)), _ => None }).flatten().collect();
            (wires, pins)
        };
        for wire in wires {
            s.set_selection([wire].into_iter().collect());
            s.run(Action::SelectConnection);
            if s.selected.iter().any(|id| pins.contains(id)) {
                break;
            }
        }
        s.run(Action::ZoomSelection);
    }),
    ("item-colors-own", |s| s.set_view(View::Schematic)),
    ("item-colors-theme", |s| {
        s.set_view(View::Schematic);
        s.run(Action::ToggleOverrideItemColors);
    }),
    ("pin-properties", |s| {
        s.show_symbol_editor();
        s.open_library_symbol("Device:R".into(), true);
        let pin = s.symbol_view("Device", "R").ok().and_then(|view| view.items.iter().find_map(|item| match item {
            kelvin_engine::sch::lib_symbol::LibItem::Pin(pin) if pin.unit == 1 => Some(pin.uuid),
            _ => None,
        }));
        if let Some(pin) = pin {
            s.set_selection([pin].into_iter().collect());
            s.run(Action::Properties);
        }
    }),
    ("pin-properties-alternates", |s| {
        use crate::shell::palette::form_alternates::{add, select};
        s.show_symbol_editor();
        s.open_library_symbol("Device:R".into(), true);
        let pin = s.symbol_view("Device", "R").ok().and_then(|view| view.items.iter().find_map(|item| match item {
            kelvin_engine::sch::lib_symbol::LibItem::Pin(pin) if pin.unit == 1 => Some(pin.uuid),
            _ => None,
        }));
        if let Some(pin) = pin {
            s.set_selection([pin].into_iter().collect());
            s.run(Action::Properties);
            for (name, kind) in [("SDA", "bidirectional"), ("MOSI", "output")] {
                add(s);
                if let Some(form) = s.palette.form.as_mut() {
                    form.fill("alt_name", name);
                    form.choose("alt_type", kind);
                }
                crate::shell::palette::form::changed(s, "alt_name");
            }
            select(s, 0);
        }
    }),
    ("import-symbols", |s| {
        s.show_symbol_editor();
        s.open_library_symbol("Amplifier_Operational:LM358".into(), true);
        s.choose_symbols_to_import("Amplifier_Operational".into(), crate::test_ref::corpus("kicad/qa/data/eeschema/spice_netlists/tlines/Transmission_Line.kicad_sym").into());
        confirm::mark_rows(s, None, false);
    }),
    ("update-symbol-fields", |s| {
        s.show_symbol_editor();
        s.open_library_symbol("Amplifier_Operational:LM358".into(), true);
        s.run(Action::SymbolUpdateFields);
        if let Some(form) = s.palette.form.as_mut() {
            form.tick("fields", "Reference", false);
        }
    }),
    ("draw-menu", palette::scenes::draw_menu),
    ("tune-menu", palette::scenes::tune_menu),
    ("via-menu", palette::scenes::via_menu),
    ("draw-zone-cutout", |s| tools::draw_scene(s, "zone-cutout", "started")),
    ("draw-zone-cutout-commit", |s| tools::draw_scene(s, "zone-cutout", "commit")),
    ("draw-zone-similar", |s| tools::draw_scene(s, "zone-similar", "started")),
    ("route-menu", palette::scenes::route_menu),
    ("route-menu-corners", palette::scenes::route_menu_corners),
    ("context-grid", palette::scenes::context_grid),
    ("palette-menus", palette::scenes::menus),
    ("palette-menus-search", palette::scenes::menus_search),
    ("footprint-dialog-display-origin", |s| {
        s.set_view(View::Board);
        s.engine_call(Call { command: "board.set_origin".into(), args: json!({ "type": "grid", "point": [100_000_000, 80_000_000] }) });
        s.ui.pcbnew.pcb_display_origin_mode = 2;
        s.ui.pcbnew.pcb_display_origin_invert_x_axis = true;
        select_footprints(s, &["U1"]);
        crate::dialogs::open(s, &crate::dialogs::pcb::BOARD_FOOTPRINT_PROPERTIES);
    }),
    ("footprint-editor-display-origin", |s| {
        s.show_footprint_editor();
        s.open_library_footprint("footprints:TO-92".into(), true);
        s.ui.footprint_editor.origin_invert_x_axis = true;
        s.ui.footprint_editor.origin_invert_y_axis = true;
        s.ui.pointer = Some([700.0, 400.0]);
        s.update_readouts();
    }),
    ("inspect-via-display-origin", |s| {
        s.engine_call(Call { command: "board.set_origin".into(), args: json!({ "type": "grid", "point": [100_000_000, 80_000_000] }) });
        s.ui.pcbnew.pcb_display_origin_mode = 2;
        s.ui.pcbnew.pcb_display_origin_invert_x_axis = true;
        inspector::scene(s, "via", false);
    }),
    ("inspect-track", |s| inspector::scene(s, "track", false)),
    ("inspect-track-edit", |s| inspector::scene(s, "track", true)),
    ("inspect-via", |s| inspector::scene(s, "via", false)),
    ("inspect-via-edit", |s| inspector::scene(s, "via", true)),
    ("inspect-footprint", |s| inspector::scene(s, "footprint", false)),
    ("inspect-footprint-edit", |s| inspector::scene(s, "footprint", true)),
    ("inspect-pad", |s| inspector::scene(s, "pad", false)),
    ("pad-properties", |s| {
        inspector::scene(s, "pad", false);
        s.item_action(model::ItemAction::PadProperties);
    }),
    ("pad-custom", |s| {
        inspector::scene(s, "pad", false);
        s.item_action(model::ItemAction::PadProperties);
        if let Some(form) = s.palette.form.as_mut() {
            form.choose("shape", "custom_circle");
            form.fill("primitives", "circle 0 0 0.5 0 0 filled; segment 0 0 2 0 0.2; poly 0.1 outline 0 0 1 0 0 1");
        }
    }),
    ("pad-backdrill", |s| {
        inspector::scene(s, "pad", false);
        s.item_action(model::ItemAction::PadProperties);
        if let Some(form) = s.palette.form.as_mut() {
            form.choose("backdrill", "both");
            form.fill("top_backdrill_size", "1.4");
            form.fill("bottom_backdrill_size", "1.3");
            form.choose("top_post_machining", "counterbore");
            form.fill("top_post_machining_size", "1.8");
            form.fill("top_post_machining_depth", "0.3");
        }
    }),
    ("pad-padstack", |s| {
        inspector::scene(s, "pad", false);
        s.item_action(model::ItemAction::PadProperties);
        if let Some(form) = s.palette.form.as_mut() {
            let changed = form.dialog.map(|dialog| dialog.changed);
            form.choose("padstack_mode", "front_inner_back");
            changed.map(|changed| changed(form, "padstack_mode"));
            form.choose("edit_layer", "Inner Layers");
            changed.map(|changed| changed(form, "edit_layer"));
        }
    }),
    ("track-properties", |s| crate::dialogs::pcb::track_via_properties::scene(s, 1, 0)),
    ("via-properties", |s| crate::dialogs::pcb::track_via_properties::scene(s, 0, 1)),
    ("track-via-properties", |s| crate::dialogs::pcb::track_via_properties::scene(s, 2, 2)),
    ("via-padstack", crate::dialogs::pcb::track_via_properties::scene_padstack),
    ("track-net-change", crate::dialogs::pcb::track_via_properties::scene_net_change),
    ("inspect-zone", |s| inspector::scene(s, "zone", false)),
    ("inspect-zone-edit", |s| inspector::scene(s, "zone", true)),
    ("inspect-dimension", |s| inspector::scene(s, "dimension", false)),
    ("inspect-dimension-edit", |s| inspector::scene(s, "dimension", true)),
    ("inspect-text", |s| inspector::scene(s, "text", false)),
    ("inspect-text-edit", |s| inspector::scene(s, "text", true)),
    ("inspect-symbol", |s| inspector::scene(s, "symbol", false)),
    ("inspect-symbol-edit", |s| inspector::scene(s, "symbol", true)),
    ("inspect-symbol-field", |s| inspector::scene(s, "symbol-field", true)),
    ("inspect-label", |s| inspector::scene(s, "label", false)),
    ("inspect-note", |s| inspector::scene(s, "note", false)),
    ("inspect-label-edit", |s| inspector::scene(s, "label", true)),
    ("inspect-sheet", |s| inspector::scene(s, "sheet", false)),
    ("inspect-sheet-edit", |s| inspector::scene(s, "sheet", true)),
    ("inspect-sheet-path", inspector::long_sheet_path),
    ("sheet-fields-dialog", |s| {
        inspector::scene(s, "sheet", false);
        for _ in 0..2 {
            s.engine_call(Call { command: "symbol.field_add".into(), args: json!({ "id": s.shown_selection()[0].to_string() }) });
        }
        s.item_action(model::ItemAction::FieldProperties);
        if let Some(form) = s.palette.form.as_mut() {
            form.choose("field", "Sheetname");
        }
    }),
    ("inspect-mixed", |s| inspector::scene(s, "mixed", false)),
    ("inspect-mixed-edit", |s| inspector::scene(s, "mixed", true)),
    ("inspect-error", |s| inspector::scene(s, "error", true)),
    ("board-setup", |s| s.run(Action::BoardSetup)),
    ("board-setup-constraints", |s| setup_page(s, Action::BoardSetup, "Constraints")),
    ("board-setup-sizes", |s| setup_page(s, Action::BoardSetup, "Pre-defined Sizes")),
    ("board-setup-netclasses", |s| setup_page(s, Action::BoardSetup, "Net Classes")),
    ("board-setup-netclass-picker", |s| {
        setup_page(s, Action::BoardSetup, "Net Classes");
        s.press_netclass_color(0, false);
    }),
    ("board-setup-severities", |s| setup_page(s, Action::BoardSetup, "Violation Severity")),
    ("board-setup-error", crate::setup::scene_error),
    ("board-setup-removed-layer-items", crate::setup::scene_removed_layer_items),
    ("board-setup-import", crate::setup::scene_import),
    ("schematic-setup-import", |s| {
        setup_page(s, Action::SchematicSetup, "Formatting");
        crate::setup::scene_import_sheet(s);
    }),
    ("schematic-setup", |s| s.run(Action::SchematicSetup)),
    ("schematic-setup-netclasses", |s| setup_page(s, Action::SchematicSetup, "Net Classes")),
    ("schematic-setup-textvars", |s| setup_page(s, Action::SchematicSetup, "Text Variables")),
    ("schematic-setup-embedded", |s| {
        let file = s.engine.as_ref().and_then(|engine| engine.project.as_ref()).map(|project| project.dir().join("pic_programmer.kicad_pro"));
        if let Some(file) = file {
            let _ = s.engine_apply(Call { command: "sch.add_embedded_file".into(), args: serde_json::json!({ "file": file.to_string_lossy() }) });
        }
        setup_page(s, Action::SchematicSetup, "Embedded Files")
    }),
    ("board-setup-maskpaste", |s| setup_page(s, Action::BoardSetup, "Solder Mask/Paste")),
    ("board-setup-teardrops", |s| setup_page(s, Action::BoardSetup, "Teardrops")),
    ("board-setup-tuning", |s| setup_page(s, Action::BoardSetup, "Length-tuning Patterns")),
    ("board-setup-formatting", |s| setup_page(s, Action::BoardSetup, "Formatting")),
    ("board-setup-classes", crate::setup::scene_component_classes),
    ("board-setup-layers", |s| setup_page(s, Action::BoardSetup, "Board Editor Layers")),
    ("board-setup-rules", |s| setup_page(s, Action::BoardSetup, "Custom Rules")),
    ("board-setup-rules-complete", crate::setup::scene_rules_complete),
    ("board-setup-defaults", |s| setup_page(s, Action::BoardSetup, "Defaults")),
    ("board-setup-stackup", |s| setup_page(s, Action::BoardSetup, "Physical Stackup")),
    ("board-setup-stackup-color", |s| {
        setup_page(s, Action::BoardSetup, "Physical Stackup");
        s.press_stackup_user_color(4, 0, "#336699D4", "#808080D4");
    }),
    ("board-setup-finish", |s| setup_page(s, Action::BoardSetup, "Board Finish")),
    ("board-setup-hatch", |s| setup_page(s, Action::BoardSetup, "Zone Hatch Offsets")),
    ("board-setup-profiles", |s| setup_page(s, Action::BoardSetup, "Tuning Profiles")),
    ("board-setup-tuning-profile", crate::setup::scene_tuning_profiles),
    ("schematic-setup-formatting", |s| setup_page(s, Action::SchematicSetup, "Formatting")),
    ("schematic-setup-annotation", |s| setup_page(s, Action::SchematicSetup, "Annotation")),
    ("schematic-setup-fieldnames", |s| {
        setup_page(s, Action::SchematicSetup, "Field Name Templates");
        crate::setup::scene_field_names(s);
    }),
    ("schematic-setup-pinmap", |s| setup_page(s, Action::SchematicSetup, "Pin Conflicts Map")),
    ("schematic-setup-bom", |s| {
        setup_page(s, Action::SchematicSetup, "BOM Presets");
        crate::setup::scene_bom_presets(s);
    }),
    ("schematic-setup-buses", |s| {
        setup_page(s, Action::SchematicSetup, "Bus Alias Definitions");
        crate::setup::scene_buses(s);
    }),
    ("schematic-setup-fieldnames-space", |s| {
        setup_page(s, Action::SchematicSetup, "Field Name Templates");
        crate::setup::scene_field_names_space(s);
    }),
    ("appearance-dark", |s| {
        s.ui.view = View::Board;
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
    }),
    ("appearance-dark-sheet", |s| {
        s.set_view(View::Schematic);
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
    }),
    ("appearance-dark-dialog", |s| {
        crate::board_statistics::scenes::open(s);
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
    }),
    ("appearance-dark-3d", |s| {
        s.run(Action::View3d);
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
    }),
    ("welcome-dark", |s| {
        crate::project_manager::welcome::scene(s, false);
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
    }),
    ("welcome", |s| crate::project_manager::welcome::scene(s, false)),
    ("welcome-first-run", |s| crate::project_manager::welcome::scene(s, true)),
    ("manager", |s| crate::project_manager::scene(s, "manager")),
    ("manager-jobset-unsaved", |s| crate::project_manager::scene(s, "jobset-unsaved")),
    ("manager-files", |s| crate::project_manager::scene(s, "files")),
    ("manager-tree-menu", |s| crate::project_manager::scene(s, "tree-menu")),
    ("manager-tree-rename", |s| crate::project_manager::scene(s, "tree-rename")),
    ("manager-tree-folder", |s| crate::project_manager::scene(s, "tree-folder")),
    ("manager-tree-select", |s| crate::project_manager::scene(s, "tree-select")),
    ("manager-jobset", |s| crate::project_manager::scene(s, "jobset")),
    ("manager-jobset-plot", |s| crate::project_manager::scene(s, "jobset-plot")),
    ("manager-jobset-drill", |s| crate::project_manager::scene(s, "jobset-drill")),
    ("manager-jobset-pos", |s| crate::project_manager::scene(s, "jobset-pos")),
    ("manager-jobset-log", |s| crate::project_manager::scene(s, "jobset-log")),
    ("manager-tree-jobs", |s| crate::project_manager::scene(s, "tree-jobs")),
    ("manager-tree-editor", |s| crate::project_manager::scene(s, "tree-editor")),
    ("manager-locked", |s| crate::project_manager::scene(s, "locked")),
    ("manager-overwrite", |s| crate::project_manager::scene(s, "overwrite")),
    ("manager-error", |s| crate::project_manager::scene(s, "error")),
    ("manager-template", |s| crate::project_manager::scene(s, "template")),
    ("manager-template-recent", |s| crate::project_manager::scene(s, "template-recent")),
    ("manager-template-search", |s| crate::project_manager::scene(s, "template-search")),
    ("manager-calculator", |s| crate::project_manager::scene(s, "calculator")),
    ("manager-vcs-menu", |s| crate::project_manager::scene(s, "vcs-menu")),
    ("manager-clone", |s| crate::project_manager::scene(s, "clone")),
    ("manager-clone-ssh", |s| crate::project_manager::scene(s, "clone-ssh")),
    ("manager-clone-local", |s| crate::project_manager::scene(s, "clone-local")),
    ("manager-clone-error", |s| crate::project_manager::scene(s, "clone-error")),
    ("checks-sheet", |s| {
        s.set_view(View::Schematic);
        s.run(Action::RunErc);
    }),
    ("gerber-empty", |s| s.ui.view = View::Gerber),
    ("collect-3d-models", |s| s.run(Action::CollectModels)),
    ("sheet-markers", |s| {
        s.set_view(View::Schematic);
        s.run(Action::RunErc);
    }),
    ("sheet-markers-errors", |s| {
        s.set_view(View::Schematic);
        s.run(Action::SchShowErcWarnings);
        s.run(Action::RunErc);
    }),
    ("sheet-sim-marked", |s| sheets::sim_exclusion_scene(s, true)),
    ("sheet-sim-unmarked", |s| sheets::sim_exclusion_scene(s, false)),
    ("sheet-hidden", |s| {
        s.set_view(View::Schematic);
        s.run(Action::SchShowHiddenPins);
        s.run(Action::SchShowHiddenFields);
    }),
    ("sheet-net-probe", |s| {
        let net = s.doc.nets.iter().filter(|n| n.code > 0).max_by_key(|n| n.pads).map(|n| n.code);
        if let Some(code) = net {
            s.travel_to_net(code);
        }
        s.set_view(View::Schematic);
    }),
    ("sheet-plain", |s| s.set_view(View::Schematic)),
    ("sheet-chooser", |s| chooser::scene(s, "lm358", false)),
    ("sheet-chooser-blocks", chooser::blocks_scene),
    ("sheet-design-blocks", design_blocks::scene),
    ("sheet-design-blocks-recent", design_blocks::recent_scene),
    ("board-design-blocks", design_blocks::board_scene),
    ("design-block-properties", design_blocks::properties_scene),
    ("board-design-block-ghost", design_blocks::board_ghost_scene),
    ("sheet-chooser-many", |s| chooser::scene(s, "stm32f407vg", false)),
    ("sheet-chooser-empty", |s| chooser::scene(s, "", false)),
    ("sheet-chooser-tree", |s| chooser::tree_scene(s, "Device")),
    ("sheet-chooser-units", chooser::units_scene),
    ("sheet-chooser-footprint", |s| chooser::scene(s, "NE555P", false)),
    ("sheet-chooser-none", |s| chooser::scene(s, "zzzzqq", false)),
    ("sheet-chooser-power", |s| chooser::scene(s, "power gnd", true)),
    ("sheet-tool-symbol", |s| chooser::place_scene(s, "Device:R", (1_905_000, 1_397_000))),
    ("sheet-tool-rectangle", |s| sheet_tool(s, tools::SheetDrawKind::Rectangle, &[(1_270_000, 1_016_000)], (1_905_000, 1_397_000), false)),
    ("sheet-tool-circle", |s| sheet_tool(s, tools::SheetDrawKind::Circle, &[(1_270_000, 1_016_000)], (1_524_000, 1_270_000), false)),
    ("sheet-tool-arc", |s| sheet_tool(s, tools::SheetDrawKind::Arc, &[(1_270_000, 1_016_000), (1_524_000, 889_000)], (1_778_000, 1_016_000), false)),
    ("sheet-tool-bezier", |s| sheet_tool(s, tools::SheetDrawKind::Bezier, &[(1_270_000, 1_016_000), (1_524_000, 635_000), (1_778_000, 1_397_000)], (2_032_000, 1_016_000), false)),
    ("sheet-tool-rule-area", |s| sheet_tool(s, tools::SheetDrawKind::RuleArea, &[(1_270_000, 1_016_000), (1_905_000, 1_016_000), (1_905_000, 1_397_000)], (1_270_000, 1_397_000), false)),
    ("sheet-tool-table", |s| sheet_tool(s, tools::SheetDrawKind::Table, &[(1_270_000, 1_016_000)], (1_905_000, 1_397_000), false)),
    ("sheet-tool-text-box", |s| sheet_tool(s, tools::SheetDrawKind::TextBox, &[(1_270_000, 1_016_000)], (1_905_000, 1_397_000), false)),
    ("sheet-tool-sheet", |s| sheet_tool(s, tools::SheetDrawKind::Sheet, &[(1_270_000, 1_016_000)], (1_905_000, 1_397_000), false)),
    ("sheet-form", |s| tools::sheet_form_scene(s, false)),
    ("label-staged", tools::label_staged_scene),
    ("image-staged", tools::image_staged_scene),
    ("sheet-from-file-corner", tools::sheet_from_file_scene),
    ("sheet-import-staged", tools::sheet_import_staged_scene),
    ("symbol-text-follows", tools::symbol_text_follows_scene),
    ("sheet-form-browse", |s| tools::sheet_form_scene(s, true)),
    ("sheet-tool-bus-entry", |s| sheet_tool(s, tools::SheetDrawKind::BusEntry, &[], (1_905_000, 1_397_000), false)),
    ("sheet-tool-wire-start", |s| sheet_tool(s, tools::SheetDrawKind::Wire, &[], (1_905_000, 1_397_000), false)),
    ("sheet-tool-wire", |s| sheet_tool(s, tools::SheetDrawKind::Wire, &[(1_270_000, 1_016_000)], (1_905_000, 1_397_000), true)),
    ("sheet-tool-wire-bent", |s| sheet_tool(s, tools::SheetDrawKind::Wire, &[(1_270_000, 1_016_000), (1_905_000, 1_397_000)], (2_286_000, 1_905_000), false)),
    ("sheet-tool-wire-45", |s| {
        s.ui.eeschema.drawing_line_mode = 2;
        sheet_tool(s, tools::SheetDrawKind::Wire, &[(1_270_000, 1_016_000)], (2_286_000, 1_524_000), true);
    }),
    ("sheet-tool-wire-free", |s| {
        s.ui.eeschema.drawing_line_mode = 0;
        sheet_tool(s, tools::SheetDrawKind::Wire, &[(1_270_000, 1_016_000)], (2_286_000, 1_524_000), true);
    }),
    ("sheet-tool-bus", |s| sheet_tool(s, tools::SheetDrawKind::Bus, &[(1_270_000, 1_016_000)], (1_905_000, 1_397_000), false)),
    ("sheet-tool-junction", |s| sheet_tool(s, tools::SheetDrawKind::Junction, &[], (1_905_000, 1_397_000), true)),
    ("sheet-tool-no-connect", |s| sheet_tool(s, tools::SheetDrawKind::NoConnect, &[], (1_905_000, 1_397_000), true)),
    ("sheet-tool-label", |s| sheet_tool(s, tools::SheetDrawKind::Label, &[], (1_905_000, 1_397_000), false)),
    ("class-label-form", tools::class_label_form_scene),
    ("sheet-unfold-menu", |s| tools::unfold_scene(s, false, "D[0..7]")),
    ("sheet-unfold-group", |s| tools::unfold_scene(s, false, "USB{DP[0..1] DM CLK}")),
    ("sheet-tool-unfold", |s| tools::unfold_scene(s, true, "D[0..7]")),
    ("sheet-tool-next-unit", tools::next_unit_scene),
    ("sheet-tool-drag", tools::drag_scene),
    ("sheet-tool-drag-collision", tools::drag_collision_scene),
    ("sheet-tool-drop", tools::drop_scene),
    ("sheet-pin-form", |s| tools::sheet_pin_scene(s, true, "")),
    ("sheet-sync", sheet_sync::scene),
    ("sheet-sync-placing", tools::sheet_pin_template_scene),
    ("sheet-pin-selected", |s| sheets::scene_inside(s, false)),
    ("sheet-pin-font-list", |s| {
        sheets::scene_inside(s, false);
        s.begin_edit("Font", &mut rune::Tx::default());
    }),
    ("table-cell-selected", |s| sheets::scene_inside(s, true)),
    ("sch-table-properties", |s| {
        sheets::scene_inside(s, true);
        s.item_action(model::ItemAction::TableProperties);
    }),
    ("table-cell-selected-notes", |s| {
        sheets::scene_inside(s, true);
        for title in ["Add sheet", "Add sheet pin", "Add table"] {
            s.toast(title, "1 item changed.", true);
        }
    }),
    ("sheet-pin-form-none", |s| tools::sheet_pin_scene(s, false, "")),
    ("sheet-pin-form-new", |s| tools::sheet_pin_scene(s, true, "CLK")),
    ("sheet-net-navigator", |s| net_navigator::scene(s, false)),
    ("sheet-net-highlight", |s| sch_highlight::scene(s, false)),
    ("sheet-net-highlight-thick", |s| {
        s.ui.eeschema.selection_highlight_thickness = 12;
        sch_highlight::scene(s, false);
    }),
    ("sheet-net-highlight-members", |s| sch_highlight::scene(s, true)),
    ("sheet-net-navigator-find", |s| net_navigator::scene(s, true)),
    ("sheet-group-selected", |s| groups::scene(s, false, false)),
    ("sheet-group-entered", |s| groups::scene(s, false, true)),
    ("sheet-group-inner", |s| groups::scene(s, true, false)),
    ("sheet-directive", |s| sheets::show_sheet_with(s, sheets::directive_label)),
    ("sheet-directive-hidden", |s| {
        sheets::show_sheet_with(s, sheets::directive_label);
        s.run(Action::SchShowDirectiveLabels);
    }),
    ("sheet-alt-icons", |s| sheets::show_sheet_with(s, sheets::alternate_pins)),
    ("sheet-alt-icons-off", |s| {
        sheets::show_sheet_with(s, sheets::alternate_pins);
        s.run(Action::SchShowPinAltIcons);
    }),
    ("sheet-exclusions", |s| {
        s.set_view(View::Schematic);
        s.run(Action::SchShowErcExclusions);
        s.run(Action::RunErc);
    }),
    ("sheet-errors-hidden", |s| {
        s.set_view(View::Schematic);
        s.run(Action::SchShowErcErrors);
        s.run(Action::RunErc);
    }),
    ("sheet-view-palette", |s| {
        s.set_view(View::Schematic);
        s.run(Action::SchShowHiddenPins);
        s.ui.palette_open = true;
        s.ui.query = TextEdit::new(">show");
    }),
    ("3d", |s| s.run(Action::View3d)),
    ("3d-front", |s| {
        s.run(Action::View3d);
        s.run(Action::V3dViewFront);
    }),
    ("3d-bottom", |s| {
        s.run(Action::View3d);
        s.run(Action::V3dViewBottom);
    }),
    ("3d-turned", |s| turned_3d(s, &[])),
    ("3d-appearance", |s| s.run(Action::View3d)),
    ("3d-filled", |s| {
        s.run(Action::View3d);
        s.run(Action::V3dClassicLook);
        s.show_synthesized_parts();
    }),
    ("3d-parts-hidden", |s| {
        s.run(Action::View3d);
        s.set_missing_model_parts(crate::shell::viewer3d::Parts { hide_synthesized: true, ..Default::default() });
    }),
    ("3d-switcher", |s| {
        s.run(Action::View3d);
        s.use_preset_3d("legacy colors");
        s.run(Action::V3dPresetSwitcher);
    }),
    ("3d-appearance-presets", |s| {
        s.run(Action::View3d);
        s.viewer3d.presets_open = true;
    }),
    ("3d-viewports", |s| {
        turned_3d(s, &[]);
        s.viewer3d.viewports_open = true;
        s.viewer3d.scene_viewports = true;
    }),
    ("3d-appearance-collapsed", |s| {
        s.run(Action::View3d);
        s.run(Action::V3dShowLayersManager);
    }),
    ("3d-grid", |s| turned_3d(s, &[Action::V3dGrid10mm])),
    ("3d-bboxes", |s| turned_3d(s, &[Action::V3dShowBboxes])),
    ("3d-cad", |s| turned_3d(s, &[Action::V3dMaterialCad])),
    ("3d-diffuse", |s| turned_3d(s, &[Action::V3dMaterialDiffuse])),
    ("3d-no-tht", |s| turned_3d(s, &[Action::V3dShowTht])),
    ("3d-no-navigator", |s| turned_3d(s, &[Action::V3dShowNavigator])),
    ("3d-menu", |s| {
        s.run(Action::View3d);
        s.run(Action::V3dGrid5mm);
        s.ui.palette_open = true;
        s.ui.query = TextEdit::new("/grid");
    }),
    ("3d-raytraced", |s| turned_3d(s, &[Action::V3dToggleRaytracing])),
    ("3d-classic", |s| turned_3d(s, &[Action::V3dClassicLook])),
    ("3d-dark-lab", |s| turned_3d(s, &[Action::V3dLightingDarkLab])),
    ("3d-warm-desk", |s| turned_3d(s, &[Action::V3dLightingWarmDesk])),
    ("3d-capture", |s| turned_3d(s, &[Action::V3dCaptureStill])),
    ("3d-capture-progress", |s| {
        turned_3d(s, &[]);
        s.capture_scene(viewer3d::studio::Shot::Turntable, 37, false);
    }),
    ("3d-capture-still", |s| {
        turned_3d(s, &[]);
        s.capture_scene(viewer3d::studio::Shot::Still, 0, false);
    }),
    ("3d-capture-cancelling", |s| {
        turned_3d(s, &[]);
        s.capture_scene(viewer3d::studio::Shot::Turntable, 71, true);
    }),
    ("3d-export", |s| turned_3d(s, &[Action::V3dExportImage])),
    ("3d-export-dialog", |s| {
        s.run(Action::View3d);
        s.viewer3d.camera.window_size = [1200, 700];
        s.open_export_dialog();
    }),
    ("3d-aa-off", |s| {
        s.viewer3d.scene_options(|cfg| cfg.render_opengl_aa_mode = 0, false);
        close_up_3d(s);
    }),
    ("3d-aa-on", |s| {
        s.viewer3d.scene_options(|cfg| cfg.render_opengl_aa_mode = 2, false);
        close_up_3d(s);
    }),
    ("3d-aa-2x", |s| {
        s.viewer3d.scene_options(|cfg| cfg.render_opengl_aa_mode = 1, false);
        close_up_3d(s);
    }),
    ("3d-aa-8x", |s| {
        s.viewer3d.scene_options(|cfg| cfg.render_opengl_aa_mode = 3, false);
        close_up_3d(s);
    }),
    ("3d-while-moving", |s| {
        s.viewer3d.scene_options(
            |cfg| {
                cfg.render_opengl_aa_disable_on_move = true;
                cfg.render_opengl_thickness_disable_on_move = true;
                cfg.render_opengl_holes_disable_on_move = true;
                cfg.render_opengl_vias_disable_on_move = true;
            },
            true,
        );
        close_up_3d(s);
    }),
    ("3d-hover-model", |s| {
        turned_3d(s, &[]);
        s.viewer3d.scene_aim = Some((false, "C1"));
    }),
    ("3d-selected-model", |s| {
        turned_3d(s, &[]);
        s.viewer3d.scene_aim = Some((true, "C2"));
    }),
    ("3d-raytraced-top", |s| {
        s.run(Action::View3d);
        s.run(Action::V3dToggleRaytracing);
    }),
    ("3d-context-menu", |s| {
        s.run(Action::View3d);
        palette::menu::open(s, [720.0, 300.0]);
        if let Some(menu) = s.palette.menu.as_mut() {
            menu.open = Some(10);
        }
    }),
    ("3d-ortho", |s| {
        s.run(Action::View3d);
        s.run(Action::V3dToggleOrtho);
        s.run(Action::V3dViewFront);
    }),
    ("3d-zoomed", |s| {
        s.run(Action::View3d);
        s.run(Action::ZoomIn);
        s.run(Action::ZoomIn);
        s.run(Action::V3dMoveLeft);
    }),
    ("3d-palette", |s| {
        s.run(Action::View3d);
        s.ui.palette_open = true;
        s.ui.query = TextEdit::new(">view");
    }),
    ("gerber-ghost", |s| s.run(Action::GerbNegative)),
    ("gerber-grid-cursor", |s| {
        s.ui.pointer = Some([640.0, 360.0]);
        s.run(Action::CursorFullCrosshairs);
    }),
    ("gerber-select", gerbview::select_middle_item),
    ("gerber-highlight", gerbview::highlight_middle_net),
    ("gerber-context-menu", gerbview::context_menu_scene),
    ("gerber-high-contrast", |s| s.run(Action::HighContrastCycle)),
    ("gerber-zoom-menu", |s| {
        gerbview::context_menu_scene(s);
        if let Some(menu) = s.palette.menu.as_mut() {
            menu.open = Some(2);
        }
    }),
    ("gerber-menu", |s| {
        s.ui.palette_open = true;
        s.ui.query = TextEdit::new("/");
    }),
    ("gerber-dcode", gerbview::highlight_middle_dcode),
    ("gerber-highlight-component", gerbview::highlight_middle_component),
    ("gerber-highlight-attribute", gerbview::highlight_middle_attribute),
    ("gerber-highlight-cleared", |s| {
        gerbview::highlight_middle_net(s);
        s.run(Action::GerbHighlightClear);
    }),
    ("gerber-reload", |s| s.run(Action::GerbReload)),
    ("gerber-hidden", gerbview::hide_every_other),
    ("gerber-active", |s| {
        s.run(Action::GerbLayerPrev);
        s.run(Action::GerbLayerPrev);
    }),
    ("gerber-front", |s| s.show_gerber_side(gerbview::Side::Front)),
    ("gerber-back", |s| s.show_gerber_side(gerbview::Side::Back)),
    ("gerber-other", |s| s.gerbview.other_open = true),
    ("gerber-options", |s| s.gerbview.options_open = true),
    ("gerber-alone", |s| {
        s.show_gerber_side(gerbview::Side::Front);
        let copper = s.gerbview.roles().iter().find(|(_, role)| role.name == "F.Cu").map(|(slot, _)| *slot);
        if let Some(file) = copper.and_then(|slot| s.gerbview.slots[slot]) {
            s.activate_gerber_slot(copper.unwrap_or_default());
            s.show_only_gerber_file(file);
        }
    }),
    ("gerber-moved", |s| s.run(Action::GerbMoveUp)),
    ("gerber-collapsed", |s| s.ui.layers_open = false),
    ("gerber-measure", gerbview::measure_across),
    ("gerber-export", |s| s.run(Action::GerbExportToPcbnew)),
    ("gerber-export-stored", gerbview::export::stored_choice_scene),
    ("gerber-draw-params", gerbview::draw_params_scene),
    ("gerber-print", gerbview::print_scene),
    ("gerber-export-pick", |s| {
        s.run(Action::GerbExportToPcbnew);
        gerbview::pick_first_export_layer(s);
    }),
    ("gerber-dcodes", |s| {
        gerbview::select_middle_item(s);
        s.run(Action::GerbShowDCodes);
    }),
    ("gerber-xor", |s| s.run(Action::GerbXor)),
    ("board-sketch-all", |s| {
        s.set_view(View::Board);
        for action in [Action::SketchPads, Action::SketchVias, Action::SketchTracks, Action::SketchGraphics, Action::SketchText, Action::ZoneOutline] {
            s.run(action);
        }
    }),
    ("board-sketch-none", |s| s.set_view(View::Board)),
    ("board-zone-fractured", |s| {
        s.set_view(View::Board);
        s.run(Action::ZoneFractured);
    }),
    ("board-zone-triangulated", |s| {
        s.set_view(View::Board);
        s.run(Action::ZoneTriangulated);
    }),
    ("gerber-sketch-lines", |s| s.run(Action::GerbSketchLines)),
    ("gerber-sketch-flashed", |s| s.run(Action::GerbSketchFlashed)),
    ("gerber-sketch-polygons", |s| s.run(Action::GerbSketchPolygons)),
    ("gerber-sketch-all", |s| {
        s.run(Action::GerbSketchLines);
        s.run(Action::GerbSketchFlashed);
        s.run(Action::GerbSketchPolygons);
    }),
    ("gerber-dcode-text", |s| s.run(Action::GerbDcodeDisplay)),
    ("gerber-flip", |s| s.run(Action::GerbFlipView)),
    ("gerber-flip-dcode-text", |s| {
        s.run(Action::GerbFlipView);
        s.run(Action::GerbDcodeDisplay);
    }),
    ("gerber-cleared", |s| s.run(Action::GerbClearLayer)),
    ("gerber-cleared-undo", |s| {
        s.run(Action::GerbClearLayer);
        s.run(Action::Undo);
    }),
    ("gerber-cleared-all", |s| s.run(Action::GerbClearAll)),
    ("gerber-cleared-all-undo", |s| {
        s.run(Action::GerbClearAll);
        s.run(Action::Undo);
    }),
    ("gerber-show-source", |s| s.run(Action::GerbShowSource)),
    ("gerber-view-palette", |s| {
        s.run(Action::GerbSketchFlashed);
        s.run(Action::GerbDcodeDisplay);
        s.run(Action::Palette);
        s.ui.query = TextEdit::new(">sketch");
    }),
    ("gerber-page-limits", |s| s.run(Action::GerbPageLimits)),
    ("gerber-page-sheet", |s| s.run(Action::GerbBorderTitleBlock)),
    ("gerber-page-both", |s| {
        s.run(Action::GerbBorderTitleBlock);
        s.run(Action::GerbPageLimits);
    }),
    ("gerber-page-zoom", |s| {
        s.run(Action::GerbBorderTitleBlock);
        s.run(Action::GerbZoomPage);
    }),
    ("gerber-page-a4", |s| {
        s.run(Action::GerbBorderTitleBlock);
        s.run(Action::GerbPageLimits);
        s.run(Action::GerbPageA4);
        s.run(Action::GerbZoomPage);
    }),
    ("gerber-page-a3", |s| {
        s.run(Action::GerbBorderTitleBlock);
        s.run(Action::GerbPageA3);
        s.run(Action::GerbZoomPage);
    }),
    ("gerber-page-flip", |s| {
        s.run(Action::GerbBorderTitleBlock);
        s.run(Action::GerbPageLimits);
        s.run(Action::GerbPageA4);
        s.run(Action::GerbFlipView);
        s.run(Action::GerbZoomPage);
    }),
    ("gerber-page-needs-sheet", |s| {
        s.run(Action::Palette);
        s.ui.query = TextEdit::new(">zoom to page");
    }),
    ("gerber-page-kicad", |s| {
        s.run(Action::CycleLayerColors);
        s.run(Action::GerbBorderTitleBlock);
        s.run(Action::GerbPageLimits);
        s.run(Action::GerbPageA4);
        s.run(Action::GerbZoomPage);
    }),
    ("gerber-page-palette", |s| {
        s.run(Action::GerbBorderTitleBlock);
        s.run(Action::Palette);
        s.ui.query = TextEdit::new(">page");
    }),
    ("gerber-opacity", |s| s.run(Action::GerbForceOpacity)),
    ("gerber-kicad", |s| s.run(Action::CycleLayerColors)),
    ("gerber-palette", |s| {
        s.ui.palette_open = true;
        s.ui.query = TextEdit::new(">layer");
    }),
    ("preferences", crate::preferences::scenes::open),
    ("preferences-hotkey-options", crate::preferences::scenes::hotkey_options),
    ("preferences-dimming", crate::preferences::scenes::dimming),
    ("preferences-mouse", crate::preferences::scenes::mouse),
    ("preferences-version-control", crate::preferences::scenes::version_control),
    ("preferences-version-control-own-author", crate::preferences::scenes::version_control_own_author),
    ("preferences-mouse-resets", crate::preferences::scenes::mouse_resets),
    ("preferences-spacemouse", crate::preferences::scenes::spacemouse),
    ("preferences-pcb", crate::preferences::scenes::pcb),
    ("preferences-footprint-defaults", crate::preferences::scenes::footprint_defaults),
    ("preferences-footprint-field-defaults", crate::preferences::scenes::footprint_field_defaults),
    ("preferences-hotkeys", crate::preferences::scenes::hotkeys),
    ("preferences-sheet-toolbars", crate::preferences::scenes::sheet_toolbars),
    ("preferences-footprint-layer-names", crate::preferences::scenes::footprint_layer_names),
    ("preferences-footprint-text-items", crate::preferences::scenes::footprint_text_items),
    ("preferences-toolbars", crate::preferences::scenes::toolbars),
    ("preferences-symbol-toolbars", crate::preferences::scenes::symbol_toolbars),
    ("preferences-field-names", crate::preferences::scenes::field_names),
    ("preferences-data-sources", crate::preferences::scenes::data_sources),
    ("preferences-display", crate::preferences::scenes::display),
    ("preferences-editing", crate::preferences::scenes::editing),
    ("preferences-symbol-display", crate::preferences::scenes::symbol_display),
    ("preferences-symbol-editing", crate::preferences::scenes::symbol_editing),
    ("preferences-invalid", crate::preferences::scenes::invalid),
    ("preferences-simulator", crate::preferences::scenes::simulator),
    ("preferences-packages", crate::preferences::scenes::packages),
    ("preferences-maintenance", crate::preferences::scenes::maintenance),
    ("preferences-maintenance-cleared", crate::preferences::scenes::maintenance_cleared),
    ("preferences-maintenance-confirm", crate::preferences::scenes::maintenance_confirm),
    ("preferences-search", crate::preferences::scenes::search),
    ("preferences-pcb-display", crate::preferences::scenes::pcb_display),
    ("preferences-cross-probing", crate::preferences::scenes::cross_probing),
    ("preferences-pcb-origin", crate::preferences::scenes::pcb_origin),
    ("preferences-pcb-grids", crate::preferences::scenes::pcb_grids),
    ("preferences-footprint-editing", crate::preferences::scenes::footprint_editing),
    ("preferences-footprint-origin", crate::preferences::scenes::footprint_origin),
    ("preferences-footprint-grids", crate::preferences::scenes::footprint_grids),
    ("preferences-pcb-colors", crate::preferences::scenes::pcb_colors),
    ("preferences-action-plugins", crate::preferences::scenes::action_plugins),
    ("preferences-schematic-colors", crate::preferences::scenes::schematic_colors),
    ("preferences-footprint-colors", crate::preferences::scenes::footprint_colors),
    ("preferences-gerber-colors", crate::preferences::scenes::gerber_colors),
    ("preferences-sheet-colors", crate::preferences::scenes::sheet_colors),
    ("preferences-sheet-grids", crate::preferences::scenes::sheet_grids),
    ("preferences-grid-list", crate::preferences::scenes::grid_list),
    ("preferences-gerbview-excellon", crate::preferences::scenes::gerbview_excellon),
    ("preferences-gerbview-display", crate::preferences::scenes::gerbview_display),
    ("preferences-footprint-display", crate::preferences::scenes::footprint_display),
    ("preferences-drawing-sheet-display", crate::preferences::scenes::drawing_sheet_display),
    ("preferences-plugins", crate::preferences::scenes::plugins),
    ("preferences-3d-general", crate::preferences::scenes::viewer3d_general),
    ("preferences-3d-opengl", crate::preferences::scenes::viewer3d_opengl),
    ("preferences-3d-raytracing", crate::preferences::scenes::viewer3d_raytracing),
    ("preferences-3d-lights", crate::preferences::scenes::viewer3d_lights),
    ("preferences-3d-swatch", crate::preferences::scenes::viewer3d_swatch),
    ("symbol-libraries", crate::library_tables::scenes::symbols),
    ("symbol-libraries-project", crate::library_tables::scenes::project),
    ("design-block-libraries", crate::library_tables::scenes::design_blocks),
    ("symbol-libraries-error", crate::library_tables::scenes::error),
    ("symbol-libraries-bad-row", crate::library_tables::scenes::bad_row),
    ("symbol-libraries-migrate", crate::library_tables::scenes::migrate),
    ("footprint-library-options", crate::library_tables::scenes::options),
    ("symbol-libraries-nested", crate::library_tables::scenes::nested),
    ("symbol-libraries-filter", crate::library_tables::scenes::filter),
    ("footprint-libraries", crate::library_tables::scenes::footprints),
    ("configure-paths", crate::configure_paths::scenes::open),
    ("configure-paths-striped", crate::configure_paths::scenes::striped),
    ("edit-advanced-config", crate::advanced_config_dialog::scenes::open),
    ("edit-advanced-config-filtered", crate::advanced_config_dialog::scenes::changed),
    ("bom-dialog", crate::bom_dialog::scenes::open),
    ("bom-dialog-run", crate::bom_dialog::scenes::run),
    ("bom-dialog-missing", crate::bom_dialog::scenes::missing),
    ("bom-dialog-help", crate::bom_dialog::scenes::help),
    ("bom-dialog-duplicate-sheets", crate::bom_dialog::scenes::duplicate_sheets),
    ("bom-dialog-unannotated", crate::bom_dialog::scenes::unannotated),
    ("sim-model-editor-button", crate::sim_model_dialog::scenes::selected),
    ("sim-model-editor", crate::sim_model_dialog::scenes::open),
    ("sim-model-editor-bjt", crate::sim_model_dialog::scenes::transistor),
    ("sim-model-editor-library", crate::sim_model_dialog::scenes::library),
    ("sim-model-editor-ibis", crate::sim_model_dialog::scenes::ibis),
    ("sim-model-editor-embedded", crate::sim_model_dialog::scenes::embedded),
    ("configure-paths-error", crate::configure_paths::scenes::error),
    ("syntax-help-bus", crate::syntax_help::scenes::bus),
    ("board-statistics", crate::board_statistics::scenes::open),
    ("embedded-files", crate::embedded_files::scenes::open),
    ("database-settings", crate::database_settings::scenes::open),
    ("database-settings-unreachable", crate::database_settings::scenes::unreachable),
    ("footprint-embedded-files", crate::embedded_files::scenes::footprint),
    ("board-statistics-options", crate::board_statistics::scenes::options),
    ("image-converter", crate::image_converter::scenes::open),
    ("image-converter-loaded", crate::image_converter::scenes::loaded),
    ("image-converter-footprint", crate::image_converter::scenes::footprint),
    ("image-converter-greyscale", crate::image_converter::scenes::greyscale),
    ("pcm", crate::pcm_dialog::scenes::open),
    ("pcm-details", crate::pcm_dialog::scenes::details),
    ("pcm-pending", crate::pcm_dialog::scenes::pending),
    ("pcm-progress", crate::pcm_dialog::scenes::progress),
    ("pcm-progress-failed", crate::pcm_dialog::scenes::progress_failed),
    ("pcm-progress-download", crate::pcm_dialog::scenes::progress_download),
    ("pcm-repositories", crate::pcm_dialog::scenes::repositories),
    ("destination-folder", crate::destination_dialog::scenes::folder),
    ("destination-archive", crate::destination_dialog::scenes::archive),
    ("destination-relative", crate::destination_dialog::scenes::relative),
    ("job-copy-files", crate::job_settings::scenes::copy),
    ("job-execute", crate::job_settings::scenes::execute),
    ("job-execute-complete", crate::job_settings::scenes::execute_completing),
    ("check-job-drc", crate::check_job::scenes::drc),
    ("check-job-erc", crate::check_job::scenes::erc),
    ("check-job-stats", crate::check_job::scenes::stats),
    ("check-job-nothing", crate::check_job::scenes::nothing),
    ("render-job", crate::render_job::scenes::open),
    ("render-job-invalid", crate::render_job::scenes::invalid),
    ("remote-panel", crate::remote_panel::scenes::empty),
    ("remote-panel-providers", crate::remote_panel::scenes::providers),
    ("remote-panel-showing", crate::remote_panel::scenes::showing),
    ("remote-panel-preparing", crate::remote_panel::scenes::preparing),
    ("remote-panel-failed", crate::remote_panel::scenes::failed),
    ("start-wizard", crate::start_wizard::scenes::welcome),
    ("start-wizard-kicad", crate::start_wizard::scenes::kicad),
    ("start-wizard-kicad-none", crate::start_wizard::scenes::kicad_none),
    ("start-wizard-agents", crate::start_wizard::scenes::agents),
    ("start-wizard-agents-connected", crate::start_wizard::scenes::agents_connected),
    ("start-wizard-agents-files", crate::start_wizard::scenes::agents_files),
    ("start-wizard-start", crate::start_wizard::scenes::start),
    ("start-wizard-cancel", crate::start_wizard::scenes::asking),
    ("intro", crate::start_wizard::scenes::intro),
    ("support-prompt", crate::support::scene),
    ("remote-symbols", crate::remote_symbols::scenes::open),
    ("remote-symbols-empty", crate::remote_symbols::scenes::empty),
    ("remote-symbols-invalid", crate::remote_symbols::scenes::invalid),
    ("remote-symbols-failed", crate::remote_symbols::scenes::failed),
    ("remote-symbols-signing-in", crate::remote_symbols::scenes::signing_in),
    ("footprint-viewer", crate::footprint_viewer::scenes::open),
    ("footprint-viewer-filtered", crate::footprint_viewer::scenes::filtered),
    ("footprint-viewer-3d", crate::footprint_viewer::scenes::three_d),
    ("symbol-viewer", crate::symbol_viewer::scenes::open),
    ("symbol-viewer-filtered", crate::symbol_viewer::scenes::filtered),
    ("symbol-viewer-units", crate::symbol_viewer::scenes::units),
    ("footprint-assignment", crate::footprint_assignment::scenes::open),
    ("footprint-assignment-loading", crate::footprint_assignment::scenes::loading),
    ("footprint-assignment-equ", crate::footprint_assignment::scenes::equ),
    ("footprint-assignment-filtered", crate::footprint_assignment::scenes::filtered),
    ("footprint-assignment-assigned", crate::footprint_assignment::scenes::assigned),
    ("footprint-assignment-3d", crate::footprint_assignment::scenes::three_d),
    ("footprint-assignment-pins", crate::footprint_assignment::scenes::pin_functions),
    ("simulator", crate::simulator::scenes::open),
    ("simulator-run", crate::simulator::scenes::run),
    ("simulator-dock", crate::simulator::scenes::dock),
    ("simulator-op", crate::simulator::scenes::op),
    ("simulator-op-zoom", crate::simulator::scenes::op_zoom),
    ("simulator-op-pins", crate::simulator::scenes::op_pins),
    ("simulator-tabs", crate::simulator::scenes::tabs),
    ("simulator-cursors", crate::simulator::scenes::cursors),
    ("simulator-probe", crate::simulator::scenes::probe),
    ("simulator-tune", crate::simulator::scenes::tune),
    ("simulator-tune-multi", crate::simulator::scenes::tune_multi),
    ("simulator-tune-wide", crate::simulator::scenes::tune_wide),
    ("simulator-tran", crate::simulator::scenes::tran),
    ("simulator-power", crate::simulator::scenes::power),
    ("simulator-ac", crate::simulator::scenes::ac),
    ("simulator-failed", crate::simulator::scenes::failed),
    ("simulator-dark", crate::simulator::scenes::dark),
    ("simulator-missing", crate::simulator::scenes::missing),
    ("simulator-focus", crate::simulator::scenes::focus),
    ("simulator-measure", crate::simulator::scenes::measure),
    ("simulator-cursor-format", crate::simulator::scenes::cursor_format),
    ("simulator-analysis", crate::simulator::scenes::analysis),
    ("simulator-analysis-new", crate::simulator::scenes::analysis_new),
    ("simulator-fixed-scale", crate::simulator::scenes::fixed_scale),
    ("simulator-wheel", crate::simulator::scenes::wheel),
    ("simulator-zoom", crate::simulator::scenes::zoom),
    ("kiway-lib-edit", kiway::lib_edit_scene),
    ("simulator-signal-menu", crate::simulator::scenes::signal_menu),
    ("simulator-format", crate::simulator::scenes::format),
    ("simulator-user-signal", crate::simulator::scenes::user_signal),
    ("simulator-user-signal-help", crate::simulator::scenes::user_signal_help),
    ("simulator-user-signal-edit", crate::simulator::scenes::user_signal_edit),
    ("simulator-user-signal-complete", crate::simulator::scenes::user_signal_complete),
    ("symbol-fields-table", crate::fields_table::scenes::open),
    ("symbol-fields-table-grouped", crate::fields_table::scenes::grouped),
    ("symbol-fields-table-inherited", crate::fields_table::scenes::inherited),
    ("symbol-fields-table-probe", crate::fields_table::scenes::probe),
    ("symbol-fields-table-variants", crate::fields_table::scenes::variants),
    ("symbol-fields-table-preset-name", crate::fields_table::scenes::preset_naming),
    ("symbol-fields-table-export", crate::fields_table::scenes::export),
    ("symbol-fields-table-export-tsv", crate::fields_table::scenes::export_tsv),
    ("symbol-fields-table-export-name", crate::fields_table::scenes::export_naming),
    ("symbol-fields-table-filter", crate::fields_table::scenes::filter),
    ("symbol-fields-table-edit", crate::fields_table::scenes::edit),
    ("symbol-fields-table-edited", crate::fields_table::scenes::edited),
    ("symbol-fields-table-field", crate::fields_table::scenes::field),
    ("symbol-fields-table-mandatory", crate::fields_table::scenes::mandatory),
    ("symbol-fields-table-none", crate::fields_table::scenes::none),
    ("plot-schematic", plot::scenes::open),
    ("plot-schematic-current", plot::scenes::current),
    ("plot-board", plot_board::scenes::open),
    ("print-board", print_board::scenes::open),
    ("print-board-scale", print_board::scenes::custom_scale),
    ("print-schematic", print_sch::scenes::open),
    ("autosave-recovery", crate::autosave::scenes::recovery),
    ("autosave-recovery-none", crate::autosave::scenes::recovery_none_checked),
    ("recover-unsaved", crate::autosave::scenes::unsaved_after_crash),
    ("recover-unsaved-newer-files", crate::autosave::scenes::unsaved_over_newer_files),
    ("plot-board-pdf", plot_board::scenes::pdf),
    ("plot-board-dxf", plot_board::scenes::dxf),
    ("plot-board-none", plot_board::scenes::none),
    ("plot-board-drc", plot_board::scenes::drc),
    ("plot-board-mask", plot_board::scenes::mask),
    ("generate-bom", bom::scenes::open),
    ("import-non-kicad", import::scenes::open),
    ("import-non-kicad-refused", import::scenes::refused),
    ("import-non-kicad-choose", import::scenes::choose),
    ("import-non-kicad-report", import::scenes::report),
    ("import-non-kicad-done", import::scenes::done),
    ("import-non-kicad-board", import_board::scenes::open),
    ("import-non-kicad-board-ready", import_board::scenes::eagle),
    ("import-non-kicad-board-layers", import_board::scenes::layers),
    ("drill-files", fab_board::scenes::drill),
    ("drill-files-gerber", fab_board::scenes::drill_gerber),
    ("placement-files", fab_board::scenes::position),
    ("export-ipc2581", board_files::scenes::ipc2581),
    ("export-odb", board_files::scenes::odb),
    ("export-gencad", |s| {
        s.set_view(View::Board);
        s.run(Action::ExportGencad);
    }),
    ("export-netlist", netlist::scenes::open),
    ("export-netlist-spice", netlist::scenes::spice),
    ("export-netlist-plugin", netlist::scenes::plugin),
    ("export-idf", export::scenes::idf),
    ("export-vrml", export::scenes::vrml),
    ("export-3d-model", export_3d::scenes::open),
    ("export-empty", export::scenes::empty),
    ("export-failed", export::scenes::failed),
    ("confirm-is-ok", |s| confirm::scene(s, "is-ok")),
    ("confirm-error", |s| confirm::scene(s, "error")),
    ("confirm-override-lock", |s| confirm::scene(s, "override-lock")),
    ("confirm-revert", |s| confirm::scene(s, "revert")),
    ("confirm-unsaved", |s| confirm::scene(s, "unsaved")),
    ("confirm-select", |s| confirm::scene(s, "select")),
    ("confirm-text-entry", |s| confirm::scene(s, "text-entry")),
    ("confirm-list", |s| confirm::scene(s, "list")),
    ("confirm-reorder", |s| confirm::scene(s, "reorder")),
    ("confirm-html-message", |s| confirm::scene(s, "html-message")),
    ("confirm-do-not-show", |s| confirm::scene(s, "do-not-show")),
    ("rule-editor", crate::setup::rule_editor::scenes::open),
    ("rule-editor-syntax-help", crate::setup::rule_editor::scenes::syntax_help),
    ("rule-editor-net-selector", crate::setup::rule_editor::scenes::net_selector),
    ("rule-editor-group", crate::setup::rule_editor::scenes::group),
    ("rule-editor-first-rule", crate::setup::rule_editor::scenes::first_rule),
    ("rule-editor-hole-size", crate::setup::rule_editor::scenes::hole_size),
    ("rule-editor-filter", crate::setup::rule_editor::scenes::filter),
    ("rule-editor-matches", crate::setup::rule_editor::scenes::matches),
    ("rule-editor-error", crate::setup::rule_editor::scenes::error),
    ("rule-editor-delete", crate::setup::rule_editor::scenes::delete),
    ("rule-editor-unsaved", crate::setup::rule_editor::scenes::unsaved),
    ("rule-editor-new-clearance", crate::setup::rule_editor::scenes::new_clearance),
    ("rule-editor-overlay-via-style", |s| crate::setup::rule_editor::scenes::new_numeric(s, "ViaStyle")),
    ("rule-editor-overlay-text-height", |s| crate::setup::rule_editor::scenes::new_numeric(s, "MinimumTextHeightAndThickness")),
    ("rule-editor-overlay-matched-length", |s| crate::setup::rule_editor::scenes::new_numeric(s, "MatchedLengthDiffPair")),
    ("rule-editor-overlay-diff-pair", |s| crate::setup::rule_editor::scenes::new_numeric(s, "RoutingDiffPair")),
    ("rule-editor-overlay-routing-width", |s| crate::setup::rule_editor::scenes::new_numeric(s, "RoutingWidth")),
    ("rule-editor-overlay-absolute-length", |s| crate::setup::rule_editor::scenes::new_numeric(s, "AbsoluteLength")),
    ("rule-editor-overlay-permitted-layers", |s| crate::setup::rule_editor::scenes::new_numeric(s, "PermittedLayers")),
    ("rule-editor-overlay-orientation", |s| crate::setup::rule_editor::scenes::new_numeric(s, "AllowedOrientation")),
    ("rule-editor-overlay-vias-under-smd", |s| crate::setup::rule_editor::scenes::new_numeric(s, "ViasUnderSmd")),
    ("rule-editor-overlay-copper-to-edge", |s| crate::setup::rule_editor::scenes::new_numeric(s, "CopperToEdgeClearance")),
    ("rule-editor-overlay-courtyard", |s| crate::setup::rule_editor::scenes::new_numeric(s, "CourtyardClearance")),
    ("rule-editor-overlay-physical", |s| crate::setup::rule_editor::scenes::new_numeric(s, "PhysicalClearance")),
    ("rule-editor-overlay-creepage", |s| crate::setup::rule_editor::scenes::new_numeric(s, "CreepageDistance")),
    ("rule-editor-overlay-connection-width", |s| crate::setup::rule_editor::scenes::new_numeric(s, "MinimumConnectionWidth")),
    ("rule-editor-overlay-copper-to-hole", |s| crate::setup::rule_editor::scenes::new_numeric(s, "CopperToHoleClearance")),
    ("rule-editor-overlay-spoke-count", |s| crate::setup::rule_editor::scenes::new_numeric(s, "MinimumThermalReliefSpokeCount")),
    ("rule-editor-overlay-annular-width", |s| crate::setup::rule_editor::scenes::new_numeric(s, "MinimumAnnularWidth")),
    ("rule-editor-overlay-drill-size", |s| crate::setup::rule_editor::scenes::new_numeric(s, "MinimumDrillSize")),
    ("rule-editor-overlay-hole-to-hole", |s| crate::setup::rule_editor::scenes::new_numeric(s, "HoleToHoleDistance")),
    ("rule-editor-overlay-silk-to-silk", |s| crate::setup::rule_editor::scenes::new_numeric(s, "SilkToSilkClearance")),
    ("rule-editor-overlay-silk-to-mask", |s| crate::setup::rule_editor::scenes::new_numeric(s, "SilkToSoldermaskClearance")),
    ("rule-editor-overlay-mask-sliver", |s| crate::setup::rule_editor::scenes::new_numeric(s, "MinimumSoldermaskSliver")),
    ("rule-editor-overlay-mask-expansion", |s| crate::setup::rule_editor::scenes::new_numeric(s, "SoldermaskExpansion")),
    ("rule-editor-overlay-paste-expansion", |s| crate::setup::rule_editor::scenes::new_numeric(s, "SolderpasteExpansion")),
    ("rule-editor-overlay-via-count", |s| crate::setup::rule_editor::scenes::new_numeric(s, "MaximumViaCount")),
    ("rule-editor-new-width", crate::setup::rule_editor::scenes::new_width),
    ("rule-editor-new-diff-pair", crate::setup::rule_editor::scenes::new_diff_pair),
    ("rule-editor-new-via-style", crate::setup::rule_editor::scenes::new_via_style),
    ("rule-editor-new-length", crate::setup::rule_editor::scenes::new_length),
    ("rule-editor-new-matched-length", crate::setup::rule_editor::scenes::new_matched_length),
    ("rule-editor-new-orientation", crate::setup::rule_editor::scenes::new_orientation),
    ("rule-editor-new-permitted-layers", crate::setup::rule_editor::scenes::new_permitted_layers),
    ("rule-editor-new-vias-under-smd", crate::setup::rule_editor::scenes::new_vias_under_smd),
    ("rule-editor-new-text-height", crate::setup::rule_editor::scenes::new_text_height),
    ("rule-editor-new-spoke-count", crate::setup::rule_editor::scenes::new_spoke_count),
    ("rule-editor-new-custom", crate::setup::rule_editor::scenes::new_custom),
    ("rule-editor-menu", crate::setup::rule_editor::scenes::menu),
    ("vcs-changes", crate::vcs::scenes::changes),
    ("vcs-ready", crate::vcs::scenes::ready),
    ("vcs-clean", crate::vcs::scenes::clean),
    ("vcs-amend", crate::vcs::scenes::amend),
    ("vcs-branches", crate::vcs::scenes::branches),
    ("vcs-branches-chosen", crate::vcs::scenes::branches_chosen),
    ("vcs-history-selected", crate::vcs::scenes::history_selected),
    ("vcs-remote", crate::vcs::scenes::remote),
    ("vcs-remote-https", crate::vcs::scenes::remote_https),
    ("vcs-remote-https-user-missing", crate::vcs::scenes::remote_https_user_missing),
    ("vcs-remote-ssh", crate::vcs::scenes::remote_ssh),
    ("vcs-remote-ssh-missing-key", crate::vcs::scenes::remote_ssh_missing_key),
    ("vcs-remote-ssh-encrypted", crate::vcs::scenes::remote_ssh_encrypted_key),
    ("vcs-remote-local", crate::vcs::scenes::remote_local),
    ("vcs-prefs", crate::vcs::scenes::preferences),
    ("vcs-prefs-own-author", crate::vcs::scenes::preferences_own_author),
    ("vcs-repository-edit", crate::vcs::scenes::repository_edit),
    ("vcs-repository-add-problem", crate::vcs::scenes::repository_add_problem),
    ("vcs-prefs-bad-interval", crate::vcs::scenes::preferences_bad_interval),
    ("vcs-tracking-off", crate::vcs::scenes::tracking_off),
    ("vcs-integration-off", crate::vcs::scenes::integration_off),
    ("vcs-none", crate::vcs::scenes::none),
    ("vcs-error", crate::vcs::scenes::error),
    ("vcs-dirty", crate::vcs::scenes::dirty),
    ("compare-board", crate::vcs::scenes::compare_board),
    ("compare-board-focus", crate::vcs::scenes::compare_board_focus),
    ("compare-board-swipe", crate::vcs::scenes::compare_board_swipe),
    ("compare-board-before", crate::vcs::scenes::compare_board_before),
    ("compare-board-buried", crate::vcs::scenes::compare_board_buried),
    ("compare-board-menu", crate::vcs::scenes::compare_board_menu),
    ("compare-board-pins", crate::vcs::scenes::compare_board_pins),
    ("compare-board-draft", crate::vcs::scenes::compare_board_draft),
    ("compare-schematic", crate::vcs::scenes::compare_schematic),
    ("compare-schematic-focus", crate::vcs::scenes::compare_schematic_focus),
    ("compare-board-dark", |s| {
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
        crate::vcs::scenes::compare_board_focus(s);
    }),
    ("compare-board-swipe-dark", |s| {
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
        crate::vcs::scenes::compare_board_swipe(s);
    }),
    ("compare-board-pins-dark", |s| {
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
        crate::vcs::scenes::compare_board_pins(s);
    }),
    ("compare-schematic-dark", |s| {
        s.show_appearance_of_app(crate::theme::Appearance::Cold);
        crate::vcs::scenes::compare_schematic_focus(s);
    }),
    ("footprint-empty", |s| footprint_editor::scene(s, "empty")),
    ("footprint-open", |s| footprint_editor::scene(s, "open")),
    ("footprint-filter", |s| footprint_editor::scene(s, "filter")),
    ("footprint-no-match", |s| footprint_editor::scene(s, "no-match")),
    ("footprint-edited", |s| footprint_editor::scene(s, "edited")),
    ("footprint-draw", |s| footprint_editor::scene(s, "draw")),
    ("footprint-import-graphics", |s| footprint_editor::scene(s, "import")),
    ("footprint-import-graphics-placed", |s| footprint_editor::scene(s, "import-placed")),
    ("footprint-menu", |s| footprint_editor::scene(s, "menu")),
    ("footprint-menu-file", |s| footprint_editor::scene(s, "menu-file")),
    ("symbol-empty", |s| symbol_editor::scene(s, "empty")),
    ("symbol-open", |s| symbol_editor::scene(s, "open")),
    ("symbol-export-view", |s| symbol_editor::scene(s, "export-view")),
    ("symbol-library-fields", crate::lib_fields::scenes::open),
    ("symbol-library-fields-related", crate::lib_fields::scenes::related),
    ("symbol-library-fields-edited", crate::lib_fields::scenes::edited),
    ("symbol-library-fields-field", crate::lib_fields::scenes::field),
    ("symbol-library-fields-grouped", crate::lib_fields::scenes::grouped),
    ("symbol-library-references", crate::lib_links::scenes::open),
    ("symbol-library-references-orphans", crate::lib_links::scenes::orphans),
    ("symbol-library-references-edited", crate::lib_links::scenes::edited),
    ("symbol-library-references-invalid", crate::lib_links::scenes::invalid),
    ("footprint-pad-table", crate::pad_table::scenes::open),
    ("footprint-pad-table-edited", crate::pad_table::scenes::edited),
    ("footprint-pad-table-duplicate", crate::pad_table::scenes::duplicate),
    ("footprint-fields", crate::fp_fields::scenes::open),
    ("footprint-cleanup-graphics", crate::fp_fields::scenes::cleanup),
    ("footprint-edit-text-graphics", crate::fp_fields::scenes::edit_text_graphics),
    ("repeat-multichannel-layout", repeat_layout_scene),
    ("paste-special", paste_special_scene),
    ("generate-multichannel-rule-areas", generate_rule_areas_scene),
    ("board-footprint-fields", |s| board_fields_scene(s, false)),
    ("board-footprint-fields-edited", |s| board_fields_scene(s, true)),
    ("footprint-fields-edited", crate::fp_fields::scenes::edited),
    ("footprint-fields-layers", crate::fp_fields::scenes::layers),
    ("footprint-fields-orientation", crate::fp_fields::scenes::orientations),
    ("symbol-pin-table", crate::pin_table::scenes::open),
    ("symbol-checker-warnings", crate::symbol_checker::scenes::warnings),
    ("symbol-checker-clean", crate::symbol_checker::scenes::clean),
    ("symbol-pin-table-striped", crate::pin_table::scenes::striped),
    ("symbol-pin-table-unit", crate::pin_table::scenes::unit_only),
    ("symbol-pin-table-edited", crate::pin_table::scenes::edited),
    ("symbol-pin-table-duplicate", crate::pin_table::scenes::duplicate),
    ("symbol-pin-table-grouped", crate::pin_table::scenes::grouped_by_name),
    ("symbol-pin-table-selected", crate::pin_table::scenes::grouped_selected),
    ("symbol-pin-table-import-errors", crate::pin_table::scenes::import_errors),
    ("symbol-properties", crate::lib_properties::scenes::general),
    ("symbol-properties-fields", crate::lib_properties::scenes::fields),
    ("symbol-properties-units", crate::lib_properties::scenes::units),
    ("symbol-properties-derived", crate::lib_properties::scenes::derived),
    ("symbol-properties-sim-model", crate::lib_properties::scenes::sim_model),
    ("symbol-units", |s| symbol_editor::scene(s, "units")),
    ("symbol-hidden-shown", |s| symbol_editor::scene(s, "hidden-shown")),
    ("symbol-hidden-pins", |s| symbol_editor::scene(s, "hidden-pins")),
    ("symbol-filter", |s| symbol_editor::scene(s, "filter")),
    ("symbol-no-match", |s| symbol_editor::scene(s, "no-match")),
    ("symbol-missing", |s| symbol_editor::scene(s, "missing")),
    ("symbol-broken", |s| symbol_editor::scene(s, "broken")),
    ("symbol-edited", |s| symbol_editor::scene(s, "edited")),
    ("symbol-field", |s| symbol_editor::scene(s, "field")),
    ("symbol-field-error", |s| symbol_editor::scene(s, "field-error")),
    ("symbol-selected", |s| symbol_editor::scene(s, "selected")),
    ("symbol-selected-field", |s| symbol_editor::scene(s, "selected-field")),
    ("symbol-selected-all", |s| symbol_editor::scene(s, "selected-all")),
    ("symbol-tool-pin", |s| symbol_editor::scene(s, "tool-pin")),
    ("symbol-tool-rectangle", |s| symbol_editor::scene(s, "tool-rectangle")),
    ("symbol-tool-circle", |s| symbol_editor::scene(s, "tool-circle")),
    ("symbol-tool-arc", |s| symbol_editor::scene(s, "tool-arc")),
    ("symbol-tool-lines", |s| symbol_editor::scene(s, "tool-lines")),
    ("symbol-tool-polygon", |s| symbol_editor::scene(s, "tool-polygon")),
    ("symbol-tool-textbox", |s| symbol_editor::scene(s, "tool-textbox")),
    ("symbol-tool-anchor", |s| symbol_editor::scene(s, "tool-anchor")),
    ("symbol-de-morgan", |s| symbol_editor::scene(s, "de-morgan")),
    ("symbol-derived", |s| symbol_editor::scene(s, "derived")),
    ("symbol-many-pins", |s| symbol_editor::scene(s, "many-pins")),
    ("footprint-pad-place", |s| {
        footprint_editor::scene(s, "open");
        tools::pad_scene(s, "place");
    }),
    ("footprint-pad-renumber-dialog", |s| {
        footprint_editor::scene(s, "open");
        tools::pad_scene(s, "dialog");
    }),
    ("footprint-pad-renumber", |s| {
        footprint_editor::scene(s, "open");
        tools::pad_scene(s, "renumber");
    }),
    ("route-settings", |s| tools::route_settings_scene(s, "walkaround")),
    ("route-settings-shove", |s| tools::route_settings_scene(s, "shove")),
    ("route-pair-dimensions", tools::pair_dimensions_scene),
    ("footprint-pad-edit", |s| {
        footprint_editor::scene(s, "open");
        tools::pad_scene(s, "edit");
    }),
    ("footprint-anchor", |s| {
        footprint_editor::scene(s, "open");
        tools::pad_scene(s, "anchor");
    }),
    ("footprint-edit-library", |s| footprint_editor::scene(s, "edit-library")),
    ("footprint-pad-inspector", |s| footprint_editor::scene(s, "pad-selected")),
    ("footprint-pad-form", |s| {
        footprint_editor::scene(s, "pad-selected");
        s.item_action(model::ItemAction::PadProperties);
    }),
];

pub(crate) fn modal_open(s: &State) -> bool {
    s.start_wizard.is_some() || s.setup.is_some() || s.manager.prompt.is_some() || s.rule_editor.is_some() || s.fields_table.is_some() || s.pin_table.is_some() || s.symbol_checker.is_some() || s.lib_properties.is_some() || s.pad_table.is_some() || s.fp_fields.is_some() || s.lib_links.is_some() || s.lib_fields.is_some() || s.simulator.as_ref().is_some_and(|simulator| simulator.expanded) || s.board_statistics.is_some() || s.embedded_files.is_some() || s.database_settings.is_some() || s.syntax_help.is_some() || s.image_converter.is_some() || s.pcm.is_some() || s.remote_symbols.is_some() || s.check_job.is_some() || s.render_job.is_some() || s.job_settings.is_some() || s.destination_dialog.is_some() || s.preferences.is_some() || s.library_tables.is_some() || s.configure_paths.is_some() || s.edit_advanced_config.is_some() || s.bom_dialog.is_some() || s.sim_model_dialog.is_some() || s.assign.is_some() || s.footprint_viewer.is_some() || s.symbol_viewer.is_some() || s.viewer3d.export_dialog.is_some() || s.viewer3d.models_panel.is_some()
}

fn setup_page(s: &mut State, action: Action, title: &str) {
    if action == Action::SchematicSetup {
        s.set_view(View::Schematic);
    }
    s.run(action);
    if let Some(d) = s.setup.as_mut() {
        d.current = d.page_index(title);
    }
}

impl State {
    pub fn switch_project(&mut self, path: Option<PathBuf>) {
        let mut fresh = State::blank();
        workspace::hand_app_to(self, &mut fresh);
        *self = fresh;
        let Some(path) = path else { return };
        match self.waker.clone() {
            Some(waker) => self.open_project(path, waker),
            None => self.pending = Some(path),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum BoardChange {
    None,
    Items(Vec<Kiid>),
    Whole,
}

impl BoardChange {
    fn and(self, other: BoardChange) -> BoardChange {
        match (self, other) {
            (BoardChange::None, other) | (other, BoardChange::None) => other,
            (BoardChange::Items(mut ids), BoardChange::Items(more)) => {
                ids.extend(more);
                BoardChange::Items(ids)
            }
            _ => BoardChange::Whole,
        }
    }
}
