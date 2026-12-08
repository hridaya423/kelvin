pub mod args;
pub mod calc;
pub mod checks;
mod zone_fill_job;
pub use zone_fill_job::ZoneFillInput;
mod pcb_route_auto_job;
pub use pcb_route_auto_job::{AutorouteInput, Autorouted};
mod stamp;
pub use stamp::Stamp;
#[cfg(test)]
mod stamp_tests;
mod circuit;
mod circuit_routing;
mod inspection;
mod sch_inspection;
pub mod commands;
pub mod commit;
pub mod typed_items;
mod design_block;
mod parts_library;
pub mod design;
mod draft;
mod write_targets;
mod effects;
pub use effects::{Effect, FileArg, ReadScope};
pub mod drawing_sheet;
pub mod footprint_edit;
mod drc_rules;
pub mod job;
mod item_effects;
mod item_properties;
pub mod library;
pub mod listing;
mod board_project;
mod board_save_as;
mod embedded_sheets;
mod sch_embedded;
mod sch_project;
mod sch_save_as;
mod pcb_align;
mod pcb_carry;
mod pcb_commit;
pub(crate) mod pcb_edit;
mod pcb_footprint_children;
mod pcb_edit_attributes;
mod pcb_increment;
mod pcb_global_teardrops;
mod pcb_teardrops;
mod pcb_group;
mod pcb_pad_primitives;
mod pcb_pad_properties;
mod pcb_property;
pub use pcb_property::layer_by_name;
mod pcb_filter_selection;
mod pcb_select;
mod pcb_select_point;
mod pcb_select_unconnected;
mod pcb_append;
mod pcb_repair;
mod pcb_microwave;
mod pcb_style;
mod pcb_unroute;
mod pcb_corner;
mod pcb_embedded;
mod pcb_marker;
mod sch_symbol_editor;
#[cfg(test)]
mod board_project_tests;
#[cfg(test)]
mod save_tests;
#[cfg(test)]
mod bus_aliases_tests;
#[cfg(test)]
mod sch_symbol_editor_tests;
mod pcb_origin;
mod pcb_properties;
mod pcb_page;
mod pcb_snap;
pub use pcb_snap::snap_board;
mod pcb_inspect;
mod pcb_shape_edit;
mod pcb_modify_lines;
mod pcb_polygon_boolean;
mod pcb_delete;
mod pcb_fillet_tracks;
pub mod ar_autoplacer;
mod ar_matrix;
mod pcb_autoplace;
pub use pcb_autoplace::{AutoplaceJob, AutoplaceOutcome};
#[cfg(test)]
mod pcb_autoplace_tests;
#[cfg(test)]
mod pcb_autoroute_tests;
mod pcb_courtyard_conflicts;
mod board_facts;
pub use board_facts::CourtyardFacts;
#[cfg(test)]
mod board_items_tests;
#[cfg(test)]
mod board_facts_tests;
#[cfg(test)]
mod courtyard_build_tests;
pub use pcb_courtyard_conflicts::Conflict;
#[cfg(test)]
mod edit_speed_tests;
mod revision_cache;
pub use revision_cache::RevisionCache;
#[cfg(test)]
mod pcb_courtyard_conflicts_tests;
#[cfg(test)]
mod pcb_multichannel_tests;
mod pcb_clipboard;
mod pcb_copy_text;
mod pcb_outset;
mod pcb_convert;
mod pcb_convert_polys;
pub mod footprint_wizard;
mod pcb_array;
mod pcb_array_numbering;
mod pcb_pack;
mod pcb_swap;
mod pcb_specctra;
mod pcb_swap_nets;
mod pcb_expand;
mod pcb_sync_selection;
mod pcb_search;
#[cfg(test)]
mod pcb_search_tests;
mod pcb_find;
mod pcb_net_query;
mod pcb_net_colors;
#[cfg(test)]
mod pcb_net_colors_tests;
mod pcb_net_inspector;
#[cfg(test)]
mod pcb_net_inspector_tests;
mod pcb_create;
mod pcb_dimension;
mod pcb_table_board;
mod pcb_via;
mod stitch_vias;
mod impedance_targets;
mod stackup_preset;
mod pcb_via_drc;
pub mod pcb_draw;
mod pcb_barcode;
mod image_properties;
mod pcb_image;
pub mod pcb_import_graphics;
mod pcb_global_delete;
mod pcb_global_edit;
mod pcb_global_tracks;
mod pcb_track_via_net;
mod pcb_track_via_properties;
mod pcb_step_sizes;
mod pcb_unused_pad_layers;
mod pcb_footprint_fields;
#[cfg(test)]
mod pcb_footprint_fields_tests;
mod pcb_footprint_properties;
mod pcb_collect_models;
mod pcb_migrate_3d;
#[cfg(test)]
mod project_import_sheet_tests;
mod sch_back_annotate;
mod sch_back_annotate_nets;
mod sch_back_annotate_swaps;
mod pcb_footprint_embedded;
mod pcb_footprint_models;
mod pcb_zone_edit;
mod pcb_swap_layers;
pub(crate) mod pcb_text;
mod pcb_track;
mod pcb_point;
mod pcb_table_create;
mod pcb_table_cells;
mod pcb_table_paste;
mod pcb_table_edit;
mod project_ipc2581;
#[cfg(test)]
mod project_ipc2581_tests;
mod pcb_zone_create;
mod pcb_zone_derived;
mod pcb_cleanup_graphics;
mod pcb_multichannel;
mod pcb_multichannel_areas;
mod pcb_multichannel_copy;
mod pcb_multichannel_generate;
mod pcb_cleanup_tracks;
mod pcb_associations;
mod pcb_reannotate;
mod pcb_position_relative;
pub use pcb_position_relative::selection_anchor;
pub use pcb_select_point::{Coverage, Flashes, PickGeometry, coverage, coverage_ratios, pad_flashes, text_box_hits, text_hits};
pub use pcb_carry::{carry_connectivity, carry_connectivity_of_unique_items};
pub use pcb_via::ViaMagnetic;
mod pcb_zone_manager;
mod pcb_zone_priorities;
mod pcb_zone_damage;
mod pcb_zone_tools;
pub use pcb_zone_tools::zone_priority_room;
mod pcb_autoroute;
mod engine_apply;
mod engine_open;
pub use engine_open::BoardItems;
mod engine_route;
pub(crate) use engine_open::board_item_map;
use engine_open::{drawing_sheet_engine, no_libraries, read_project_settings, reload_drawing_sheet};
mod pcb_route_auto;
mod pcb_route_close;
mod pcb_route_connect;
mod pcb_route_explain;
mod pcb_route_field;
mod pcb_route_pairs;
mod pcb_route_limits;
mod pcb_route_spec;
mod pcb_route_tune;
mod pcb_route_verify;
pub mod pcb_item;
mod pcb_generators;
mod pcb_route;
mod pcb_route_pair;
mod route_loans;
mod route_steps;
mod save;
pub use save::{Editor, LaterWrites, TextKind};
pub mod pcb_transform;
pub mod project;
mod project_import;
mod project_import_board;
mod project_import_geda;
mod project_import_libs;
mod project_import_settings;
pub use project_import_settings::apply_loaded_net_settings;
mod project_import_sch;
mod project_pcm;
pub mod queries;
pub mod sch_align;
pub mod sch_annotate;
pub mod sch_bus;
pub mod sch_change_symbols;
pub mod sch_clipboard;
pub mod sch_bom;
pub mod sch_connection;
pub mod sch_move_to_sheet;
pub mod pcb_netclass_assign;
pub mod sch_netclass_assign;
pub mod sch_net_navigator;
pub mod sch_copy_text;
pub mod sch_create;
pub mod sch_label_orientation;
pub mod sch_cvpcb;
pub mod sch_delete;
mod sch_field_items;
pub mod sch_drag;
pub mod sch_draw;
mod sch_import_graphics;
pub mod sch_place;
pub mod sch_edit;
#[cfg(test)]
mod sch_group_boxes_tests;
pub mod sch_fields;
pub mod sch_fields_table;
#[cfg(test)]
mod sch_bom_tests;
#[cfg(test)]
mod sch_fields_table_tests;
pub mod sch_find;
mod sch_search;
pub mod sch_import;
pub mod sch_grid;
pub mod sch_terminal;
pub mod sch_increment;
pub mod sch_item;
pub mod sch_bus_migration;
pub mod sch_field_text;
mod sch_symbol_field_rows;
mod sch_pin_alt;
mod sch_pin_display;
pub mod sch_global_edit;
pub mod sch_justify;
pub mod sch_label;
pub mod sch_point_editor;
pub mod sch_properties;
pub mod sch_repeat;
pub mod sch_sheet;
mod sch_table_cells;
mod sch_table_edit;
mod sch_wire_label;
mod sch_page;
pub mod sch_swap;
pub mod sch_swap_labels;
mod sch_pin_helper;
pub mod sch_swap_pins;
mod sch_remap;
mod sch_rescue;
mod sch_rescue_legacy;
#[cfg(test)]
mod sch_rescue_tests;
#[cfg(test)]
mod sch_remap_tests;
pub mod sch_symbol;
pub mod sch_wire;
pub mod setup;
mod sim_model_editor;
#[cfg(test)]
mod sch_netlist_tests;
#[cfg(test)]
mod sim_model_editor_tests;
mod sim_tuner;
pub mod symbol_edit;
pub mod sync;
pub mod variants;
mod compare;
mod vcs;
#[cfg(test)]
mod project_import_altium_tests;
#[cfg(test)]
mod project_import_settings_tests;
#[cfg(test)]
mod project_import_layers_tests;
#[cfg(test)]
mod pcb_connectivity_tests;
#[cfg(test)]
mod pcb_vrml_tests;
#[cfg(test)]
mod checks_tests;
#[cfg(test)]
mod save_board_later_tests;
#[cfg(test)]
mod inspection_tests;
#[cfg(test)]
mod pcb_snap_tests;
#[cfg(test)]
mod pcb_shape_edit_tests;
#[cfg(test)]
mod pcb_delete_tests;
#[cfg(test)]
mod pcb_generators_tests;
#[cfg(test)]
mod pcb_array_tests;
#[cfg(test)]
mod pcb_array_numbering_tests;
#[cfg(test)]
mod pcb_embedded_tests;
#[cfg(test)]
mod embedded_sheets_tests;
#[cfg(test)]
mod sch_embedded_tests;
#[cfg(test)]
mod pcb_cleanup_tracks_tests;
#[cfg(test)]
mod pcb_clipboard_tests;
#[cfg(test)]
mod pcb_convert_footprint_tests;
#[cfg(test)]
mod pcb_convert_tests;
#[cfg(test)]
mod pcb_position_relative_tests;
#[cfg(test)]
mod pcb_find_tests;
#[cfg(test)]
mod pcb_reannotate_tests;
#[cfg(test)]
mod pcb_select_point_tests;
#[cfg(test)]
mod pcb_select_unconnected_tests;
#[cfg(test)]
mod pcb_corner_tests;
#[cfg(test)]
mod pcb_tests;
#[cfg(test)]
mod pcb_barcode_tests;
#[cfg(test)]
mod pcb_collect_models_tests;
#[cfg(test)]
mod pcb_migrate_3d_tests;
#[cfg(test)]
mod sch_back_annotate_tests;
#[cfg(test)]
mod sch_back_annotate_swaps_tests;
#[cfg(test)]
mod pcb_footprint_embedded_tests;
#[cfg(test)]
mod pcb_footprint_models_tests;
#[cfg(test)]
mod pcb_image_tests;
#[cfg(test)]
mod pcb_import_graphics_tests;
#[cfg(test)]
mod pcb_table_cells_tests;
#[cfg(test)]
mod pcb_table_paste_tests;
#[cfg(test)]
mod pcb_unroute_tests;
#[cfg(test)]
mod pcb_append_tests;
#[cfg(test)]
mod pcb_repair_tests;
#[cfg(test)]
mod pcb_zone_merge_tests;
#[cfg(test)]
mod pcb_microwave_tests;
#[cfg(test)]
mod pcb_increment_tests;
#[cfg(test)]
mod pcb_group_members_tests;
#[cfg(test)]
mod pcb_table_edit_tests;
#[cfg(test)]
mod pcb_inspect_tests;
#[cfg(test)]
mod route_command_tests;
#[cfg(test)]
mod route_tests;
#[cfg(test)]
mod route_attack_tests;
#[cfg(test)]
mod route_world_tests;
#[cfg(test)]
mod route_field_tests;
#[cfg(test)]
mod route_safety_tests;
#[cfg(test)]
mod sch_clipboard_tests;
#[cfg(test)]
mod sch_page_tests;
#[cfg(test)]
mod sch_import_tests;
#[cfg(test)]
mod sch_global_edit_tests;
#[cfg(test)]
mod sch_source_segment_tests;
#[cfg(test)]
mod sch_import_graphics_tests;
#[cfg(test)]
mod sch_move_to_sheet_tests;
#[cfg(test)]
mod sch_table_cells_tests;
#[cfg(test)]
mod sch_wire_label_tests;
#[cfg(test)]
mod sch_text_tests;
#[cfg(test)]
mod sch_net_navigator_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod variant_tests;
#[cfg(test)]
mod vcs_tests;

use std::collections::BTreeSet;
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::pcb::design_settings::BoardDesignSettings;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::board_connected_item::ItemRef;
use crate::pcb::connectivity::{ConnectivityData, RnDynamicLine};
use crate::project::local_settings::LocalSettings;
use crate::project::drawing_sheet::DrawingSheet;
use crate::pcb::lexer::PcbError;
use crate::library::LibraryManager;
use crate::project::{Project, ProjectError};
use crate::sch::{self, LoadError};

pub use args::{ArgDef, ArgKind, Args};
pub use commands::{COMMANDS, CommandDef, find_command};
pub use commit::Commit;
pub use board_save_as::ensure_board_extension;
pub use design::{Design, DocId, Item};
pub use draft::{Draft, DraftMark, Parked, Stale};
pub use sch_project::CREATE_PROJECT_CALL;
pub use pcb_property::completed as board_property_completed;
pub use pcb_teardrops::{free_teardrop_ids, teardrop_edit, teardrops_possible};
pub use pcb_text::{GraphicsDefault, graphics_defaults};
pub use project::{PROJECT_OPS, ProjectOpDef, project_op};
pub use queries::{QUERIES, QueryDef, find_query};
pub use route_steps::{ROUTE_STEPS, RouteLoan, RouteStep, StepDef, find_route_step};
pub use vcs::{VCS_COMMANDS, VCS_QUERIES, VcsCommandDef, VcsProject, find_vcs_command, vcs_call, vcs_command};

use commit::{Finished, Picker, diff, put_data_in_previous_state};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Call {
    pub command: String,
    #[serde(default)]
    pub args: Value,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Diff {
    pub added: Vec<ItemChange>,
    pub removed: Vec<ItemChange>,
    pub modified: Vec<ItemChange>,
}

impl Diff {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.modified.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ItemChange {
    pub document: String,
    pub id: String,
    pub kind: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Author {
    Human,
    Agent { name: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Transaction {
    pub label: String,
    pub author: Author,
    pub calls: Vec<Call>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Applied {
    pub revision: u64,
    pub description: String,
    pub diff: Diff,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub output: Vec<Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CommandError {
    UnknownCommand(String),
    Argument { name: String, reason: String },
    UnknownDocument(String),
    UnknownItem(Kiid),
    InsideItem { id: Kiid, parent: Kiid },
    AmbiguousItem(Kiid),
    DuplicateItem(Kiid),
    Text(String),
    Refused(String),
    UnknownProperty(String),
    ReadOnlyProperty(String),
    PropertyNotAvailable(String),
    PropertyOutOfRange { name: String, reason: String },
}

impl CommandError {
    pub fn argument(name: &str, reason: String) -> CommandError {
        CommandError::Argument { name: name.to_string(), reason }
    }
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CommandError::UnknownCommand(name) => write!(f, "no command or query is named {name:?}"),
            CommandError::Argument { name, reason } => write!(f, "argument `{name}`: {reason}"),
            CommandError::UnknownDocument(name) => write!(f, "no document is named {name:?}; summary lists the documents"),
            CommandError::UnknownItem(id) => write!(f, "no item has id {id}"),
            CommandError::InsideItem { id, parent } => {
                write!(f, "id {id} is inside item {parent}; commands take {parent}, and item.replace changes what is inside it")
            }
            CommandError::AmbiguousItem(id) => write!(f, "more than one item has id {id}"),
            CommandError::DuplicateItem(id) => write!(f, "id {id} is already in use"),
            CommandError::Text(message) => write!(f, "the item text does not parse: {message}"),
            CommandError::Refused(message) => f.write_str(message),
            CommandError::UnknownProperty(name) => write!(f, "the item has no property named {name:?}; item.properties lists them"),
            CommandError::ReadOnlyProperty(name) => write!(f, "property {name:?} is read-only"),
            CommandError::PropertyNotAvailable(name) => write!(f, "property {name:?} is not available for this item now"),
            CommandError::PropertyOutOfRange { name, reason } => write!(f, "property {name:?}: {reason}"),
        }
    }
}

impl std::error::Error for CommandError {}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchError {
    pub index: usize,
    pub command: String,
    pub error: CommandError,
}

impl fmt::Display for BatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "calls[{}] ({}): {}", self.index, self.command, self.error)
    }
}

impl std::error::Error for BatchError {}

#[derive(Debug)]
pub enum OpenError {
    Unsupported(PathBuf),
    Io { path: PathBuf, error: std::io::Error },
    Project(ProjectError),
    Schematic(LoadError),
    Board { path: PathBuf, error: PcbError },
    DrawingSheet { path: PathBuf, message: String },
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpenError::Unsupported(path) => write!(f, "{}: open takes a .kicad_pro, .kicad_sch, .kicad_pcb, or .kicad_wks file", path.display()),
            OpenError::Io { path, error } => write!(f, "{}: {error}", path.display()),
            OpenError::Project(error) => error.fmt(f),
            OpenError::Schematic(error) => error.fmt(f),
            OpenError::Board { path, error } => write!(f, "{}: {error}", path.display()),
            OpenError::DrawingSheet { path, message } => write!(f, "{}: {message}", path.display()),
        }
    }
}

impl std::error::Error for OpenError {}

#[derive(Debug)]
pub struct SaveError {
    pub path: PathBuf,
    pub error: std::io::Error,
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.error)
    }
}

impl std::error::Error for SaveError {}

#[derive(Debug)]
struct Entry {
    label: String,
    author: Author,
    pickers: Vec<Picker>,
    named: Named,
}

const EMPTY_DRAWING_SHEET_FILE: &str = "empty.kicad_wks";

#[derive(Debug)]
pub struct Engine {
    design: Design,
    fill_memo_owner: Option<crate::pcb::zone_fill::FillMemoOwner>,
    pub project: Option<Project>,
    route: route_steps::RouteSession,
    undo: Vec<Entry>,
    redo: Vec<Entry>,
    revision: u64,
    newest_revision: u64,
    modified: BTreeSet<DocId>,
    project_modified: bool,
    settings_moved: bool,
    local_settings_moved: bool,
    board_project_pending: bool,
    dirty_zones: BTreeSet<Kiid>,
    load_errors: Vec<String>,
    drc_rules_modified: bool,
    autoplace_hooks: ar_autoplacer::AutoplaceHooks,
    empty_drawing_sheet_pending: bool,
    free_pads: bool,
    pending_fill: Option<Board>,
    pending_autoroute: Option<pcb_route_auto::Routed>,
    drafting: Option<BTreeSet<DocId>>,
    courtyard_cache: std::sync::Arc<pcb_courtyard_conflicts::CourtyardCache>,
    courtyard_facts: std::sync::Arc<std::sync::Mutex<Option<(u64, Arc<CourtyardFacts>)>>>,
    snap_index: std::sync::Arc<revision_cache::RevisionCache<pcb_snap::SnapIndex>>,
    board_items: std::sync::Arc<revision_cache::RevisionCache<BoardItems>>,
    board_children: Arc<revision_cache::RevisionCache<rustc_hash::FxHashMap<Kiid, u32>>>,
    app_host: Option<fn(&str) -> bool>,
    app_requests: Vec<AppRequest>,
    first_save: crate::project::first_save::FirstSave,
    pub(crate) ax_cache: crate::ax::Cache,
    identity: Arc<()>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppRequest {
    MoveItems { ids: Vec<Kiid>, client: String },
    RunAction(String),
}

pub struct Early<'a> {
    pub board: Option<(PathBuf, Arc<Board>)>,
    pub schematic: Option<&'a sch::Schematic>,
    pub project: Option<&'a Project>,
}

impl Engine {
    pub fn aside(&self) -> Engine {
        Engine { design: self.design.snapshot(), project: self.project.clone(), revision: self.revision, newest_revision: self.newest_revision, ..Engine::empty() }
    }

    pub fn empty() -> Engine {
        Engine {
            identity: Arc::default(),
            design: Design::new(PathBuf::new(), None, None, no_libraries()),
            project: None,
            route: route_steps::RouteSession::default(),
            undo: Vec::new(),
            redo: Vec::new(),
            revision: 0,
            newest_revision: 0,
            modified: BTreeSet::new(),
            project_modified: false,
            settings_moved: false,
            local_settings_moved: false,
            board_project_pending: false,
            dirty_zones: BTreeSet::new(),
            load_errors: Vec::new(),
            drc_rules_modified: false,
            autoplace_hooks: Default::default(),
            empty_drawing_sheet_pending: false,
            free_pads: false,
            pending_fill: None,
            pending_autoroute: None,
            drafting: None,
            courtyard_cache: Default::default(),
            courtyard_facts: Default::default(),
            snap_index: Default::default(),
            board_items: Default::default(),
            board_children: Default::default(),
            app_host: None,
            app_requests: Vec::new(),
            first_save: Default::default(),
            ax_cache: Default::default(),
            fill_memo_owner: None,
        }
    }

    pub fn open(path: &Path) -> Result<Engine, OpenError> {
        Engine::open_early(path, None::<fn(Early<'_>)>).map(|(engine, _)| engine)
    }

    pub fn open_with<T: Send>(path: &Path, early: impl FnOnce(Early<'_>) -> T + Send) -> Result<(Engine, Option<T>), OpenError> {
        Engine::open_early(path, Some(early))
    }

    pub fn set_free_pads(&mut self, on: bool) {
        self.free_pads = on;
    }

    pub fn set_autoplace_options(&mut self, allow_rejustify: bool, align_to_grid: bool) {
        self.design.autoplace_options = crate::sch::autoplace_fields::AutoplaceOptions { allow_rejustify, align_to_grid };
    }

    pub fn hand_over_filled_board(&mut self, filled: Board, of: &Stamp) -> bool {
        let current = *of == self.stamp();
        if current {
            self.pending_fill = Some(filled);
        }
        current
    }

    pub fn set_autoplace_hooks(&mut self, hooks: ar_autoplacer::AutoplaceHooks) {
        self.autoplace_hooks = hooks;
    }

    pub fn load_errors(&self) -> Vec<String> {
        let sheets = self.design.schematic.iter().flat_map(|schematic| schematic.errors.iter());
        sheets.chain(&self.load_errors).cloned().collect()
    }

    pub fn design(&self) -> &Design {
        &self.design
    }

    pub fn set_keep_nets_on_commit(&mut self, keep: bool) {
        self.design.keep_nets_on_commit = keep;
    }

    pub fn set_ratsnest_later(&mut self, later: bool) {
        self.design.ratsnest_later = later;
    }

    pub fn libraries(&self) -> &LibraryManager {
        &self.design.library_manager
    }

    pub fn set_footprint_editor_defaults(&mut self, settings: &crate::settings::footprint_editor_settings::FootprintEditorSettings) {
        self.design.footprint_editor.settings = crate::pcb::footprint_editor::EditorDesignSettings::from_settings(settings);
    }

    pub fn set_global_field_templates(&mut self, serialized: &str) {
        let globals: Vec<(String, bool)> = crate::sch::field::parse_global_templates(serialized).into_iter().map(|field| (field.name, field.visible)).collect();
        let project = self.project.as_ref().map(|project| crate::sch::field::template_field_names(project.file.get("schematic.drawing.field_names"))).unwrap_or_default();
        self.design.drawing.template_field_names = crate::sch::field::resolve_templates(project, &globals);
        self.design.drawing.global_template_fields = globals;
    }

    pub fn board_item(&self, uuid: &crate::kiid::Kiid) -> Option<crate::pcb::expr::item::ItemId> {
        self.board_items().get(uuid).copied()
    }

    pub(crate) fn board_items(&self) -> std::sync::Arc<BoardItems> {
        let board = self.design.pcb();
        self.board_items.get(self.revision, || board_item_map(board))
    }

    pub fn prepare_board_lookups(&self) {
        if self.design.board.is_some() {
            self.board_items();
            pcb_snap::snap_index(self);
        }
    }

    pub fn warm_courtyards(&self) {
        if self.courtyard_cache.current(self.revision) {
            return;
        }
        if let Some(request) = self.courtyard_request() {
            pcb_courtyard_conflicts::warm(&self.courtyard_cache, request);
        }
    }

    fn courtyard_request(&self) -> Option<pcb_courtyard_conflicts::Request> {
        Some(pcb_courtyard_conflicts::Request {
            revision: self.revision,
            board: self.design.board_snapshot()?,
            file: self.project.as_ref().map(|project| project.file.clone()),
            rules_path: self.design.file(DocId::Board).with_extension("kicad_dru"),
        })
    }

    pub fn courtyard_conflicts_without_waiting(&self, items: &[Kiid], offset: crate::geom::V2, highlight_moved: bool, built: impl FnOnce() + Send + 'static) -> Option<Result<Vec<Conflict>, Kiid>> {
        let ready = pcb_courtyard_conflicts::moving_conflicts_if_built(self, items, offset, highlight_moved);
        if ready.is_none()
            && let Some(request) = self.courtyard_request()
        {
            pcb_courtyard_conflicts::warm_and_tell(&self.courtyard_cache, request, Box::new(built));
        }
        ready
    }

    pub fn prepare_board_lookups_later(&self) {
        if self.courtyard_cache.recently_used() {
            self.warm_courtyards();
        }
        let Some(board) = self.design.board_snapshot() else { return };
        let revision = self.revision;
        let (items, snap) = (self.board_items.clone(), self.snap_index.clone());
        let children = (!self.design.knows_board_children()).then(|| self.board_children.clone());
        std::thread::Builder::new()
            .name("kelvin-board-lookups".into())
            .spawn(move || {
                if let Some(children) = children {
                    children.prepare(revision, || design::board_child_counts(&board));
                }
                crate::trace::mark("board lookups: start");
                items.prepare(revision, || board_item_map(&board));
                crate::trace::mark("board lookups: item table");
                snap.prepare(revision, || pcb_snap::SnapIndex::build(&board));
                crate::trace::mark("board lookups: snap index");
            })
            .expect("the board lookup thread starts");
    }

    pub fn courtyard_facts(&self) -> Arc<CourtyardFacts> {
        let board = self.design.pcb();
        let mut held = self.courtyard_facts.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some((revision, facts)) = held.as_ref()
            && *revision == self.revision
        {
            return facts.clone();
        }
        let max_error = BoardDesignSettings::load(self.project.as_ref().map(|project| &project.file), board).max_error;
        let facts = Arc::new(match held.as_ref() {
            Some((_, facts)) => facts.patched(board, max_error),
            None => CourtyardFacts::build(board, max_error),
        });
        *held = Some((self.revision, facts.clone()));
        facts
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn host_app(&mut self, knows_action: fn(&str) -> bool) {
        self.app_host = Some(knows_action);
    }

    pub fn app_hosted(&self) -> bool {
        self.app_host.is_some()
    }

    pub fn app_knows_action(&self, name: &str) -> bool {
        self.app_host.is_some_and(|knows| knows(name))
    }

    pub fn post_app_request(&mut self, request: AppRequest) {
        self.app_requests.push(request);
    }

    pub fn take_app_requests(&mut self) -> Vec<AppRequest> {
        std::mem::take(&mut self.app_requests)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    pub fn history_entries(&self) -> impl Iterator<Item = (&str, &Author)> {
        self.undo.iter().chain(self.redo.iter().rev()).map(|entry| (entry.label.as_str(), &entry.author))
    }

    pub fn history_top(&self, redo: bool) -> Option<(&str, &Author)> {
        let entry = if redo { self.redo.last() } else { self.undo.last() }?;
        Some((&entry.label, &entry.author))
    }

    pub fn history_named(&self, redo: bool) -> Named {
        let entry = if redo { self.redo.last() } else { self.undo.last() };
        entry.map_or_else(Named::default, |entry| entry.named.clone())
    }

    pub fn merge_undo_since(&mut self, depth: usize, label: &str) {
        if self.drafting.is_some() || self.undo.len() <= depth + 1 || self.undo[depth..].iter().any(|entry| matches!(entry.author, Author::Human)) {
            return;
        }
        let mut merged = self.undo.drain(depth..);
        let first = merged.next().expect("an entry above the depth");
        let (author, mut pickers, mut named) = (first.author, first.pickers, first.named);
        for entry in merged {
            pickers.extend(entry.pickers);
            named.join(entry.named);
        }
        self.undo.push(Entry { label: label.to_owned(), author, pickers, named });
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn modified(&self) -> &BTreeSet<DocId> {
        &self.modified
    }

}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Named {
    pub ids: Vec<Kiid>,
    pub renets_connected: bool,
}

impl Named {
    pub fn of(calls: &[Call]) -> Named {
        let renets_connected = calls.iter().any(|call| pcb_swap_nets::RENETS_CONNECTED.contains(&call.command.as_str()));
        Named { ids: call_ids(calls), renets_connected }
    }

    fn join(&mut self, other: Named) {
        self.ids.extend(other.ids);
        self.renets_connected |= other.renets_connected;
    }
}

fn call_ids(calls: &[Call]) -> Vec<Kiid> {
    let mut ids = Vec::new();
    for call in calls {
        let Some(def) = find_command(&call.command) else { continue };
        for arg in def.args.iter().filter(|arg| matches!(arg.kind, ArgKind::Id | ArgKind::Ids)) {
            match call.args.get(arg.name) {
                Some(Value::String(text)) => ids.extend(Kiid::parse(text)),
                Some(Value::Array(list)) => ids.extend(list.iter().filter_map(Value::as_str).filter_map(Kiid::parse)),
                _ => {}
            }
        }
    }
    ids
}

pub fn describe(calls: &[Call]) -> String {
    let titles: Vec<&str> = calls.iter().map(|call| find_command(&call.command).map_or(call.command.as_str(), |def| def.title)).collect();
    titles.join(", ")
}

#[cfg(test)]
mod route_critic_tests;
