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
pub use pcb_carry::carry_connectivity;
pub use pcb_via::ViaMagnetic;
mod pcb_zone_manager;
mod pcb_zone_priorities;
mod pcb_zone_damage;
mod pcb_zone_tools;
pub use pcb_zone_tools::zone_priority_room;
mod pcb_autoroute;
mod pcb_route_auto;
mod pcb_route_explain;
mod pcb_route_field;
mod pcb_route_pairs;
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

    fn open_early<T: Send>(path: &Path, early: Option<impl FnOnce(Early<'_>) -> T + Send>) -> Result<(Engine, Option<T>), OpenError> {
        crate::trace::mark("engine open: start");
        let mut load_errors = Vec::new();
        let path = std::path::absolute(path).map_err(|error| OpenError::Io { path: path.to_path_buf(), error })?;
        let path = sch::hierarchy::normalize(&path);
        let dir = path.parent().unwrap_or(Path::new("")).to_path_buf();
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_string();
        if !["kicad_pro", "kicad_sch", "kicad_pcb", "kicad_wks"].contains(&extension.as_str()) {
            return Err(OpenError::Unsupported(path));
        }
        if extension == "kicad_wks" {
            return open_drawing_sheet(path, dir).map(|engine| (engine, None));
        }
        let project_file = path.with_extension("kicad_pro");
        let (project, schematic, board) = if project_file.is_file() {
            let guess = project_file.with_extension("kicad_pcb");
            let prefetch = std::thread::spawn(move || std::fs::read(&guess).map(|bytes| (guess, bytes)));
            let project = Project::open(&project_file).map_err(OpenError::Project)?;
            crate::trace::mark("engine open: project opened");
            let json = std::fs::read_to_string(&project_file).map_err(|error| OpenError::Io { path: project_file.clone(), error })?;
            let sheets = sch::project_top_level_sheets(&json, &dir, &project.name);
            let root = match sheets.is_empty() {
                true => Some(project_file.with_extension("kicad_sch")).filter(|file| file.is_file()),
                false => sheets.iter().map(|sheet| dir.join(&sheet.file_name)).find(|file| file.is_file()),
            };
            let (schematic, board) = rayon::join(
                || root.map(|root| load_fixed(&root)),
                || {
                    let prefetched = prefetch.join().ok().and_then(Result::ok);
                    project.board_file.clone().map(|file| load_board(file, prefetched))
                },
            );
            crate::trace::mark("engine open: schematic and board loaded");
            let schematic = match (schematic, extension.as_str()) {
                (None, _) => None,
                (Some(schematic), "kicad_sch") => Some(schematic.map_err(OpenError::Schematic)?),
                (Some(schematic), _) => schematic.map_err(|error| load_errors.push(error.to_string())).ok(),
            };
            let board = match board {
                Some(Ok(board)) => Some(board),
                Some(Err(error)) if extension == "kicad_pcb" => return Err(error),
                Some(Err(error)) => {
                    load_errors.push(error.to_string());
                    None
                }
                None => None,
            };
            (Some(project), schematic, board)
        } else if !path.is_file() {
            return Err(OpenError::Io { path, error: std::io::Error::from(std::io::ErrorKind::NotFound) });
        } else if extension == "kicad_sch" {
            (None, Some(load_fixed(&path).map_err(OpenError::Schematic)?), None)
        } else if extension == "kicad_pcb" {
            (None, None, Some(load_board(path, None)?))
        } else {
            return Err(OpenError::Io { path, error: std::io::Error::from(std::io::ErrorKind::NotFound) });
        };
        let (mut project, mut board) = (project, board);
        let legacy_view = board.as_ref().is_some_and(|(_, board)| board.legacy.visible_layers.is_some() || board.legacy.visible_items.is_some());
        let board_modified = legacy_view || board.as_ref().is_some_and(|(_, board)| board.legacy.design_settings_loaded);
        let mut settings_moved = false;
        if let (Some(project), Some((_, board))) = (project.as_mut(), board.as_mut()) {
            if board_project::legacy_settings_loaded(board) {
                board_project::set_project(&mut project.file, board);
                settings_moved = true;
            }
            let (layers, items) = (board.legacy.visible_layers.take(), board.legacy.visible_items.take());
            if layers.is_some() || items.is_some() {
                let name = format!("{}.kicad_prl", project.name);
                project.local_settings.get_or_insert_with(|| LocalSettings::new_default(&name)).set_legacy_view(layers, items.as_ref());
            }
        }
        let local_settings_moved = legacy_view && project.is_some();
        let board_project_pending = project.is_none() && board.is_some();
        if let Some(project) = project.as_mut() {
            embedded_sheets::sync_embedded_sheets_of(board.as_ref().map(|(_, board)| board), schematic.as_ref(), project);
            project.resolve_drawing_sheets();
        }
        crate::trace::mark("engine open: legacy and drawing sheets done");
        let mut board = board.map(|(file, board)| (file, Arc::new(board)));
        let seen = early.as_ref().and(board.as_ref()).map(|(_, board)| board.clone());
        let (early, connectivity, library_manager) = std::thread::scope(|scope| {
            let early = early.map(|early| {
                let args = Early { board: board.clone(), schematic: schematic.as_ref(), project: project.as_ref() };
                scope.spawn(move || early(args))
            });
            let libraries = scope.spawn(|| {
                let made = match &project {
                    Some(project) => LibraryManager::for_project(project),
                    None => LibraryManager::for_directory(Some(&dir)),
                };
                crate::trace::mark("engine open: libraries");
                made
            });
            let connectivity = board.as_mut().map(|(_, board)| design::board_connectivity(board));
            crate::trace::mark("engine open: connectivity built");
            let library_manager = libraries.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic));
            (early.map(|early| early.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))), connectivity, library_manager)
        });
        drop(seen);
        crate::trace::mark("engine open: early joined");
        load_errors.extend(library_manager.problems().iter().map(|problem| format!("{}: {}", problem.table.display(), problem.message)));
        let (connectivity, stale) = connectivity.unzip();
        let board = board.zip(connectivity).map(|((file, board), connectivity)| (file, board, connectivity));
        let mut design = Design::new(dir, schematic, board, library_manager);
        if let Some(stale) = stale {
            design.rebuild_ratsnest_after_open(stale);
        }
        crate::trace::mark("engine open: design new");
        design.net_settings = project.as_ref().map(|project| project.file.net_settings());
        design.drc_rules = design.drc_rules_file().and_then(|file| std::fs::read_to_string(file).ok());
        if let Some(project) = project.as_mut() {
            read_project_settings(&mut design, &project.file);
            settings_moved |= sch_project::update_project_bus_aliases(&design, &mut project.file);
            design.drawing_sheet = crate::project::read_drawing_sheet(project.schematic_drawing_sheet_file.as_deref())
                .unwrap_or_else(|_| crate::project::drawing_sheet::DrawingSheet::default_sheet());
            design.refdes_tracker.deserialize(project.file.get("schematic.used_designators").and_then(|value| value.as_str()).unwrap_or_default());
        }
        let fill_memo_owner = design.board.as_ref().map(|(file, _)| crate::pcb::zone_fill::FillMemoOwner::new(file.clone()));
        let engine = Engine {
            identity: Arc::default(),
            design,
            project,
            route: route_steps::RouteSession::default(),
            undo: Vec::new(),
            redo: Vec::new(),
            revision: 0,
            newest_revision: 0,
            modified: if board_modified { BTreeSet::from([DocId::Board]) } else { BTreeSet::new() },
            project_modified: false,
            settings_moved,
            local_settings_moved,
            board_project_pending,
            dirty_zones: BTreeSet::new(),
            load_errors,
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
            fill_memo_owner,
        };
        crate::trace::mark("engine open: done");
        Ok((engine, early))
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

    pub fn apply_batch(&mut self, calls: &[Call]) -> Result<Applied, BatchError> {
        crate::frame_guard::touch("edit", || describe(calls));
        self.apply(Transaction { label: describe(calls), author: Author::Human, calls: calls.to_vec() })
    }

    pub fn apply_without_undo(&mut self, calls: &[Call]) -> Result<Applied, BatchError> {
        let depth = self.undo.len();
        let applied = self.apply_batch(calls)?;
        self.undo.truncate(depth);
        Ok(applied)
    }

    pub fn apply(&mut self, tx: Transaction) -> Result<Applied, BatchError> {
        self.apply_typed(tx, typed_items::Typed::default())
    }

    pub fn apply_appending(&mut self, calls: &[Call]) -> Result<Applied, BatchError> {
        self.apply_with(Transaction { label: describe(calls), author: Author::Human, calls: calls.to_vec() }, typed_items::Typed::default(), true)
    }

    pub fn apply_typed(&mut self, tx: Transaction, typed: typed_items::Typed) -> Result<Applied, BatchError> {
        self.apply_with(tx, typed, false)
    }

    pub fn dirty_zones(&self) -> &BTreeSet<Kiid> {
        &self.dirty_zones
    }

    fn apply_with(&mut self, mut tx: Transaction, typed: typed_items::Typed, append_undo: bool) -> Result<Applied, BatchError> {
        if self.drafting.is_some() {
            let command = tx.calls.first().map_or(String::new(), |call| call.command.clone());
            return Err(BatchError { index: 0, command, error: CommandError::Refused(draft::BUSY.to_string()) });
        }
        let lend = self.lends_route_tool(&tx.calls);
        if !lend {
            self.end_route();
        }
        let fills_dirty = tx.calls.iter().any(|call| call.command == "zone.fill_dirty");
        if fills_dirty && !self.dirty_zones.is_empty() {
            let dirty: Vec<String> = self.dirty_zones.iter().map(Kiid::to_string).collect();
            for call in tx.calls.iter_mut().filter(|call| call.command == "zone.fill_dirty") {
                if call.args.get("zones").is_none() {
                    call.args = serde_json::json!({ "zones": dirty });
                }
            }
        }
        let (pickers, output, files) = self.run_with(&tx.calls, typed, lend)?;
        if fills_dirty {
            self.dirty_zones.clear();
        }
        let refuse = |error: String| {
            let command = tx.calls.last().map_or(String::new(), |call| call.command.clone());
            BatchError { index: tx.calls.len().saturating_sub(1), command, error: CommandError::Refused(error) }
        };
        let parts = files.iter().any(|op| matches!(op, crate::design_block::FileOp::Parts(_)));
        if parts && self.parts_library_has_unsaved_edits() {
            self.put_back(pickers);
            return Err(refuse(format!("the library {} has unsaved edits; save or revert it first", crate::parts::LIBRARY_NICKNAME)));
        }
        if let Err(error) = crate::design_block::apply(&files) {
            self.put_back(pickers);
            return Err(refuse(error.0));
        }
        if let Some(project_file) = self.created_project(&files) {
            self.adopt_created_project(&project_file).map_err(|error| refuse(error.to_string()))?;
        }
        let table_written = |op: &crate::design_block::FileOp| {
            matches!(op, crate::design_block::FileOp::Write { path, .. } | crate::design_block::FileOp::WriteText { path, .. } if path.file_name().is_some_and(|name| name == "sym-lib-table" || name == "fp-lib-table"))
        };
        if files.iter().any(table_written) {
            self.design.library_manager.reload_tables();
        }
        if parts {
            self.reread_parts_library();
        }
        if pickers.is_empty() {
            return Ok(Applied { revision: self.revision, description: tx.label, diff: Diff::default(), output });
        }
        let diff = self.diff(&pickers);
        self.record(&pickers);
        if !tx.calls.iter().all(|call| pcb_zone_damage::FILL_COMMANDS.contains(&call.command.as_str())) {
            pcb_zone_damage::mark_dirty(&self.design, &pickers, &mut self.dirty_zones);
        }
        match self.undo.last_mut() {
            Some(previous) if append_undo => {
                previous.pickers.extend(pickers);
                previous.named.join(Named::of(&tx.calls));
            }
            _ => self.undo.push(Entry { label: tx.label.clone(), author: tx.author, pickers, named: Named::of(&tx.calls) }),
        }
        self.redo.clear();
        Ok(Applied { revision: self.revision, description: tx.label, diff, output })
    }

    pub fn preview_batch(&mut self, calls: &[Call]) -> Result<Diff, BatchError> {
        self.preview_batch_with(calls, |_, _| ()).map(|(diff, ())| diff)
    }

    pub fn preview_batch_output(&mut self, calls: &[Call]) -> Result<(Diff, Vec<Value>), BatchError> {
        let (pickers, output, _) = self.run(calls, typed_items::Typed::default())?;
        let diff = self.diff(&pickers);
        self.put_back(pickers);
        Ok((diff, output))
    }

    pub fn preview_batch_with<R>(&mut self, calls: &[Call], look: impl FnOnce(&Design, &Diff) -> R) -> Result<(Diff, R), BatchError> {
        self.preview_batch_staged(calls, look).map(|(diff, seen, _)| (diff, seen))
    }

    pub fn undo(&mut self) -> Option<Applied> {
        if self.drafting.is_some() {
            return None;
        }
        self.end_route();
        let entry = self.undo.pop()?;
        let applied = self.restore(entry, "Undo", false);
        Some(applied)
    }

    pub fn redo(&mut self) -> Option<Applied> {
        if self.drafting.is_some() {
            return None;
        }
        self.end_route();
        let entry = self.redo.pop()?;
        let applied = self.restore(entry, "Redo", true);
        Some(applied)
    }

    pub fn project_modified(&self) -> bool {
        self.project_modified
    }

    pub fn drc_rules_modified(&self) -> bool {
        self.drc_rules_modified
    }

    pub fn route_step(&mut self, name: &str, args: &Value) -> Result<RouteStep, CommandError> {
        let def = find_route_step(name).ok_or_else(|| CommandError::UnknownCommand(name.to_string()))?;
        if self.drafting.is_some() {
            return Err(CommandError::Refused(draft::BUSY.to_string()));
        }
        let args = Args::parse(def.args, args)?;
        self.route_tool()?;
        let tool = self.route.tool.as_mut().expect("the tool was made above");
        let note = (def.run)(tool, self.design.pcb(), &args)?;
        self.route_stepped(name, note)
    }

    fn route_stepped(&mut self, name: &str, note: Option<String>) -> Result<RouteStep, CommandError> {
        let tool = self.route.tool.as_mut().expect("a step ran on the tool");
        let status = tool.status();
        let nets = tool.highlight();
        let changes = tool.take_changes();
        if name == "route.set_layer_pairs"
            && let Some(project) = self.project.as_mut()
        {
            project.file.set("board.layer_pairs", tool.layer_pairs().layer_pairs_json());
            self.project_modified = true;
        }
        let applied = if changes.is_empty() { None } else { Some(self.commit_route(changes)?) };
        Ok(RouteStep {
            applied,
            routing: status.routing,
            corner_mode: route_steps::corner_mode_name(status.corner_mode),
            nets,
            layer: self.design.pcb().layer_name(status.active_layer).to_string(),
            start: [status.start.x, status.start.y],
            end: [status.end.x, status.end.y],
            placing_via: status.placing_via,
            note,
        })
    }

    fn route_tool(&mut self) -> Result<&mut crate::router::router_tool::RouterTool, CommandError> {
        if self.design.board.is_some() {
            self.route.expire(self.design.pcb());
        } else {
            self.route.reclaim();
        }
        if self.route.tool.as_mut().is_some_and(|tool| tool.dirty() && !tool.routing_in_progress()) {
            self.route.drop_tool();
        }
        if self.route.tool.is_none() {
            let inputs = self.router_inputs();
            self.route.inputs = Some(inputs.clone());
            let tool = match self.design.board.as_ref().map(|(_, board)| board.clone()) {
                Some(board) => self.route.make(&board, inputs).tool(&board)?,
                None => inputs.build(self.design.pcb())?,
            };
            self.route.tool = Some(tool);
            if self.design.board.is_some() {
                self.route.stamp(self.design.pcb());
            }
        }
        let tool = self.route.tool.as_mut().expect("the tool was made above");
        if let Some(settings) = self.route.settings.take() {
            tool.change_settings(|current| *current = settings);
        }
        Ok(tool)
    }

    #[cfg(test)]
    pub(super) fn route_world_digests(&mut self) -> Option<(u64, u64)> {
        self.route.tool.as_ref()?;
        let fresh = self.router_inputs().build(self.design.pcb()).ok()?.world_digest();
        Some((self.route.tool.as_mut()?.world_digest(), fresh))
    }

    pub fn route_allows_drc_violations(&mut self) -> bool {
        if let Some(pending) = self.route.settings.as_ref().or(self.route.lent_settings.as_ref()) {
            return pending.allow_drc_violations();
        }
        self.route.tool.as_mut().is_some_and(|tool| tool.settings().allow_drc_violations())
    }

    pub fn route_settings(&mut self) -> Result<serde_json::Value, CommandError> {
        Ok(route_steps::settings_json(self.route_tool()?))
    }

    pub fn tuning_defaults(&self, mode: &str) -> serde_json::Value {
        let mode = match mode {
            "diff_pair" => crate::pcb::generator::TuningMode::DiffPair,
            "diff_pair_skew" => crate::pcb::generator::TuningMode::DiffPairSkew,
            _ => crate::pcb::generator::TuningMode::Single,
        };
        crate::router::pcb_tuning_pattern::defaults_json(self.project.as_ref().map(|project| &project.file), mode)
    }

    pub fn route_layer_pairs(&self) -> crate::project::layer_pairs::LayerPairSettings {
        match (&self.route.tool, &self.route.layer_pairs) {
            (Some(tool), _) => tool.layer_pairs(),
            (None, Some(settings)) => settings.clone(),
            (None, None) => crate::project::layer_pairs::LayerPairSettings::from_project(self.project.as_ref().map(|p| &p.file)),
        }
    }

    pub fn route_sizes(&self) -> crate::router::pns_kicad_iface::SizeChoice {
        match (&self.route.tool, &self.route.size_choice) {
            (Some(tool), _) => tool.size_choice(),
            (None, Some(choice)) => choice.clone(),
            (None, None) => pcb_route::default_sizes(self.project.as_ref()),
        }
    }

    pub fn via_size(&self) -> (i32, i32) {
        match self.route_sizes().chosen_via_size() {
            Some(size) if size.drill > 0 => (size.diameter, size.drill),
            Some(size) => (size.diameter, -1),
            None => pcb_via::current_via_size(self.project.as_ref()),
        }
    }

    pub fn chosen_via_size(&self) -> Option<(i32, i32)> {
        self.route_sizes().chosen_via_size().filter(|size| size.drill > 0 && size.diameter > size.drill).map(|size| (size.diameter, size.drill))
    }

    pub fn zone_template(&self, layer: crate::pcb::layer::PcbLayerId, rule_area: bool) -> Option<crate::pcb::zone::Zone> {
        let board = self.design.board.as_ref().map(|(_, board)| board)?;
        Some(pcb_zone_create::zone_template(self.project.as_ref(), board, layer, rule_area))
    }

    pub fn via_snap_position(&self, mouse: crate::geom::V2, helper: &crate::action::grid_helper::GridHelper, magnetic: ViaMagnetic) -> Option<crate::geom::V2> {
        self.design.board.as_ref()?;
        pcb_via::via_snap(&self.design, self.project.as_ref(), self.chosen_via_size(), mouse, helper, magnetic)
    }

    pub fn via_zone_nets(&self, at: crate::geom::V2) -> Vec<String> {
        self.design.board.as_ref().map_or_else(Vec::new, |(_, board)| pcb_via::ambiguous_zone_nets(board, self.project.as_ref(), at))
    }

    pub fn board_table_preview(&self, command: &str, args: &serde_json::Value) -> Result<crate::pcb::table::Table, CommandError> {
        pcb_table_board::board_table_preview(&self.design, self.project.as_ref(), command, args)
    }

    pub fn import_graphics_preview(&self, args: &serde_json::Value) -> Result<pcb_import_graphics::Imported, CommandError> {
        pcb_import_graphics::import_preview(&self.design, args)
    }

    pub fn dimension_preview(&self, command: &str, args: &serde_json::Value) -> Result<crate::pcb::dimension::Dimension, CommandError> {
        pcb_dimension::dimension_preview(&self.design, self.project.as_ref(), command, args)
    }

    pub fn table_preview(&self, args: &serde_json::Value) -> Result<crate::pcb::table::Table, CommandError> {
        pcb_table_create::table_preview(&self.design, self.project.as_ref(), args)
    }

    pub fn route_preview(&self) -> Option<crate::router::pns_kicad_iface::Preview> {
        self.route.tool.as_ref().map(|tool| tool.preview())
    }

    pub fn route_meter(&mut self) -> Option<crate::router::router_tool::RouteMeter> {
        self.route.tool.as_mut().and_then(|tool| tool.meter())
    }

    pub fn courtyard_conflicts(&self, items: &[Kiid], offset: crate::geom::V2, highlight_moved: bool) -> Result<Vec<Conflict>, Kiid> {
        pcb_courtyard_conflicts::moving_conflicts(self, items, offset, highlight_moved)
    }

    pub fn route_courtyard_conflicts(&self) -> Result<Vec<Kiid>, CommandError> {
        let Some((moved, offset)) = self.route.tool.as_ref().and_then(|tool| tool.footprint_drag()) else {
            return Ok(Vec::new());
        };
        Ok(checks::DrcInput::new(self)?.footprint_move_conflicts(moved, offset))
    }

    pub fn route_dynamic_ratsnest(&mut self) -> Vec<RnDynamicLine> {
        let dragged = self.route.tool.as_ref().and_then(|tool| tool.footprint_drag()).map(|(moved, offset)| (moved.to_vec(), offset));
        let Some((moved, offset)) = dragged else {
            self.clear_route_ratsnest();
            return Vec::new();
        };
        self.dynamic_ratsnest(&moved, offset)
    }

    pub fn dynamic_ratsnest(&mut self, moved: &[Kiid], offset: crate::geom::V2) -> Vec<RnDynamicLine> {
        let Some((connectivity, board)) = self.design.live() else { return Vec::new() };
        let mut pads: Vec<ItemRef> = board
            .footprints
            .iter()
            .enumerate()
            .filter(|(_, footprint)| moved.contains(&footprint.uuid))
            .flat_map(|(footprint, moving)| (0..moving.pads.len()).map(move |pad| ItemRef::Pad { footprint: footprint as u32, pad: pad as u32 }))
            .filter(|&pad| !connectivity.ratsnest_for_pad(board, pad).is_empty())
            .collect();
        pads.extend(board.tracks.iter().enumerate().filter(|(_, track)| moved.contains(&track.uuid())).map(|(index, _)| ItemRef::Track(index as u32)));
        if pads.is_empty() {
            return Vec::new();
        }
        let mut shared = crate::pcb::connectivity::algo::ReadOnly { board, wrote: false };
        let mut dynamic = ConnectivityData::local_build(&mut shared, &pads);
        if shared.wrote {
            let (board, _) = self.design.board_and_connectivity_mut().expect("the board and its connectivity were just read");
            dynamic = ConnectivityData::local_build(board, &pads);
        }
        let (connectivity, board) = self.design.live().expect("the board and its connectivity were just read");
        dynamic.move_by(offset);
        connectivity.block_ratsnest_items(&pads);
        connectivity.compute_local_ratsnest(board, &pads, &dynamic, offset);
        self.route.ratsnest_blocked = true;
        connectivity.local_ratsnest().to_vec()
    }

    pub fn clear_dynamic_ratsnest(&mut self) {
        self.clear_route_ratsnest();
    }

    fn clear_route_ratsnest(&mut self) {
        if std::mem::take(&mut self.route.ratsnest_blocked)
            && let Some((connectivity, _)) = self.design.live()
        {
            connectivity.clear_local_ratsnest();
        }
    }

    fn drop_route_tool(&mut self) {
        self.route.drop_tool();
        self.clear_route_ratsnest();
    }

    fn end_route(&mut self) {
        self.route.reclaim();
        let Some(tool) = self.route.tool.as_mut() else { return };
        if tool.routing_in_progress() {
            tool.cancel();
        }
        let changes = tool.take_changes();
        self.drop_route_tool();
        if !changes.is_empty() {
            self.commit_route(changes).expect("the router's changes name items of the board it was made from");
        }
    }

    fn commit_route(&mut self, changes: Vec<crate::router::pns_kicad_iface::BoardChange>) -> Result<Applied, CommandError> {
        let mut kept = self.route.take_for_commit();
        self.clear_route_ratsnest();
        if let Some(mut tool) = kept.take() {
            if tool.routing_in_progress() {
                self.route.retire(tool);
            } else {
                kept = Some(tool);
            }
        }
        let shape = route_steps::BoardShape::of(self.design.pcb());
        let replay = kept.is_some().then(|| changes.clone());
        if !self.design.knows_board_children()
            && let Some(children) = self.board_children.take(self.revision)
        {
            self.design.adopt_board_children(std::sync::Arc::unwrap_or_clone(children));
        }
        let mut commit = Commit::new(&mut self.design, self.project.as_ref());
        if let Err(error) = pcb_route::apply(&mut commit, changes).and_then(|()| pcb_teardrops::push_hook(&mut commit)) {
            commit.revert();
            if let Some(tool) = kept {
                self.route.retire(tool);
            }
            return Err(error);
        }
        let Finished { pickers, outputs: output, .. } = commit.finish();
        let keep = match (kept.as_mut(), replay.as_ref()) {
            (Some(tool), Some(replay)) => !tool.dirty() && shape == route_steps::BoardShape::of(self.design.pcb()) && tool.committed(replay),
            _ => false,
        };
        match kept {
            Some(tool) if keep && !tool.dirty() => self.route.keep(tool, self.design.pcb()),
            Some(tool) => self.route.retire(tool),
            None => {}
        }
        let label = "Routing".to_string();
        let diff = self.diff(&pickers);
        self.record(&pickers);
        self.undo.push(Entry { label: label.clone(), author: Author::Human, pickers, named: Named::default() });
        self.redo.clear();
        Ok(Applied { revision: self.revision, description: label, diff, output })
    }

    pub fn query(&self, name: &str, args: &Value) -> Result<Value, CommandError> {
        crate::frame_guard::touch("query", || name.to_owned());
        let def = find_query(name).ok_or_else(|| CommandError::UnknownCommand(name.to_string()))?;
        (def.run)(self, &Args::parse(def.args, args)?)
    }

    fn run(&mut self, calls: &[Call], typed: typed_items::Typed) -> Result<(Vec<Picker>, Vec<Value>, Vec<crate::design_block::FileOp>), BatchError> {
        self.run_with(calls, typed, false)
    }

    fn lends_route_tool(&mut self, calls: &[Call]) -> bool {
        if calls.is_empty() || !calls.iter().all(|call| pcb_route::REUSING_COMMANDS.contains(&call.command.as_str())) {
            return false;
        }
        if self.design.board.is_some() {
            self.route.expire(self.design.pcb());
        } else {
            self.route.reclaim();
        }
        let inputs = self.router_inputs();
        let known = self.route.inputs.as_ref().is_some_and(|known| known.same_rules(&inputs));
        known && self.route.tool.as_mut().is_some_and(|tool| tool.idle())
    }

    fn run_with(&mut self, calls: &[Call], typed: typed_items::Typed, lend: bool) -> Result<(Vec<Picker>, Vec<Value>, Vec<crate::design_block::FileOp>), BatchError> {
        let current_track_width = self.route_sizes().chosen_track_width();
        let reuses = calls.iter().all(|call| pcb_route::REUSING_COMMANDS.contains(&call.command.as_str())) && !calls.is_empty();
        if !lend {
            self.route.drop_tool();
        }
        let mut lent = if lend { self.route.tool.take() } else { None };
        let saved = lent.as_mut().map(|tool| (tool.size_choice(), tool.layer_pairs(), tool.settings()));
        let shape = (reuses && self.design.board.is_some()).then(|| route_steps::BoardShape::of(self.design.pcb()));
        let mut commit = Commit::new(&mut self.design, self.project.as_ref()).with_typed(typed).with_autoplace_hooks(self.autoplace_hooks.clone()).with_current_track_width(current_track_width).with_free_pads(self.free_pads).with_pending_fill(self.pending_fill.take()).with_pending_autoroute(self.pending_autoroute.take()).with_route_tool(lent.take());
        match catch_unwind(AssertUnwindSafe(|| run_calls(&mut commit, calls))) {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                commit.revert();
                self.route.generation += u64::from(saved.is_some());
                self.route.restore(saved);
                return Err(error);
            }
            Err(panic) => {
                commit.revert();
                self.route.restore(saved);
                resume_unwind(panic)
            }
        }
        let kept = commit.take_route_tool();
        let Finished { mut pickers, edited, outputs, files } = commit.finish();
        if saved.is_some() && kept.is_none() {
            self.route.generation += 1;
            self.route.restore(saved.clone());
        }
        if let (Some(mut tool), Some(shape)) = (kept, shape) {
            if shape == route_steps::BoardShape::of(self.design.pcb()) {
                let project = self.project.as_ref();
                let (sizes, pairs, settings) = saved.unwrap_or_else(|| {
                    let sizes = self.route.size_choice.clone().unwrap_or_else(|| pcb_route::default_sizes(project));
                    let pairs = self.route.layer_pairs.clone().unwrap_or_else(|| crate::project::layer_pairs::LayerPairSettings::from_project(project.map(|p| &p.file)));
                    (sizes, pairs, self.route.settings.take().unwrap_or_else(crate::router::router_tool::RouterTool::command_settings))
                });
                tool.reset_session(sizes, pairs, settings);
                self.route.inputs = Some(self.router_inputs());
                self.route.keep(tool, self.design.pcb());
            } else {
                self.route.retire(tool);
            }
        }
        let embedded_changed = pickers.iter().any(|picker| matches!(picker, Picker::BoardEmbeddedFiles { .. } | Picker::SchEmbeddedFiles { .. }));
        if let (Some(file), Some(project)) = (edited, self.project.as_mut()) {
            pickers.push(Picker::Project { other: std::mem::replace(&mut project.file, file) });
            read_project_settings(&mut self.design, &project.file);
            sch_project::reload_bus_aliases(&mut self.design, &project.file);
            embedded_sheets::sync_embedded_sheets(&self.design, project);
            reload_drawing_sheet(&mut self.design, project);
        } else if let (true, Some(project)) = (embedded_changed, self.project.as_mut()) {
            embedded_sheets::sync_embedded_sheets(&self.design, project);
            reload_drawing_sheet(&mut self.design, project);
        }
        Ok((pickers, outputs, files))
    }

    fn put_back(&mut self, pickers: Vec<Picker>) -> Vec<Picker> {
        self.drop_route_tool();
        let pickers = put_data_in_previous_state(&mut self.design, self.project.as_mut().map(|p| &mut p.file), pickers);
        if let Some(project) = self.project.as_mut() {
            if pickers.iter().any(|picker| matches!(picker, Picker::Project { .. })) {
                read_project_settings(&mut self.design, &project.file);
                sch_project::reload_bus_aliases(&mut self.design, &project.file);
            }
            if pickers.iter().any(|picker| matches!(picker, Picker::Project { .. } | Picker::BoardEmbeddedFiles { .. } | Picker::SchEmbeddedFiles { .. })) {
                embedded_sheets::sync_embedded_sheets(&self.design, project);
                reload_drawing_sheet(&mut self.design, project);
            }
        }
        pickers
    }

    fn restore(&mut self, entry: Entry, verb: &str, redo: bool) -> Applied {
        let pickers = self.put_back(entry.pickers);
        let diff = self.diff(&pickers);
        self.record(&pickers);
        let description = format!("{verb} {}", entry.label);
        let entry = Entry { label: entry.label, author: entry.author, pickers, named: entry.named };
        if redo { self.undo.push(entry) } else { self.redo.push(entry) }
        Applied { revision: self.revision, description, diff, output: Vec::new() }
    }

    fn next_revision(&mut self) {
        self.newest_revision += 1;
        self.revision = self.newest_revision;
    }

    fn record(&mut self, pickers: &[Picker]) {
        self.next_revision();
        let loaded = |picker: &&Picker| {
            matches!(picker, Picker::New { doc: DocId::Footprint(index), .. } if self.design.library_footprints[*index].on_disk.is_some())
        };
        self.modified.extend(pickers.iter().filter(|picker| !loaded(picker)).filter_map(Picker::doc));
        self.drc_rules_modified |= pickers.iter().any(Picker::is_drc_rules);
        self.project_modified |= pickers.iter().any(Picker::changes_project);
    }

    fn diff(&self, pickers: &[Picker]) -> Diff {
        let project = self.project.as_ref().map(|p| (p.path.file_name().and_then(|n| n.to_str()).unwrap_or_default(), &p.file));
        diff(&self.design, project, pickers)
    }
}

fn run_calls(commit: &mut Commit, calls: &[Call]) -> Result<(), BatchError> {
    for (index, call) in calls.iter().enumerate() {
        let result = match typed_items::run(commit, &call.command, &call.args) {
            Some(result) => result,
            None => match find_command(&call.command) {
                Some(def) => {
                    let staged = commit.staged_files();
                    let ran = Args::parse(def.args, &call.args).and_then(|args| (def.run)(commit, &args));
                    debug_assert!(commit.staged_files() == staged || def.effects.contains(&Effect::StagesFiles), "{} stages files and does not declare Effect::StagesFiles", def.name);
                    ran
                }
                None => Err(CommandError::UnknownCommand(call.command.clone())),
            },
        };
        result.map_err(|error| BatchError { index, command: call.command.clone(), error })?;
    }
    sch_wire::push_hook(commit).and_then(|()| pcb_teardrops::push_hook(commit)).map_err(|error| {
        let index = calls.len().saturating_sub(1);
        BatchError { index, command: calls.last().map_or(String::new(), |call| call.command.clone()), error }
    })
}

fn reload_drawing_sheet(design: &mut Design, project: &mut Project) {
    if project.resolve_drawing_sheets() {
        design.drawing_sheet = crate::project::read_drawing_sheet(project.schematic_drawing_sheet_file.as_deref()).unwrap_or_else(|_| DrawingSheet::default_sheet());
    }
}

fn read_project_settings(design: &mut Design, file: &crate::project::project_file::ProjectFile) {
    design.annotation = sch::annotate::AnnotationSettings::from_project(|key| file.get(key).and_then(|value| value.as_i64()));
    let globals = std::mem::take(&mut design.drawing.global_template_fields);
    design.drawing = sch::bounding_box::DrawingSettings::from_project(|key| file.get(key).and_then(|value| value.as_f64()));
    design.drawing.intersheets_ref_show = file.get("schematic.drawing.intersheets_ref_show").and_then(|value| value.as_bool()).unwrap_or(false);
    design.drawing.template_field_names = crate::sch::field::resolve_templates(crate::sch::field::template_field_names(file.get("schematic.drawing.field_names")), &globals);
    design.drawing.global_template_fields = globals;
    design.text_vars = file.text_variables();
    design.refdes_tracker.reuse_ref_des = file.get("schematic.reuse_designators").and_then(|value| value.as_bool()).unwrap_or(true);
}

fn open_drawing_sheet(path: PathBuf, dir: PathBuf) -> Result<Engine, OpenError> {
    let bytes = std::fs::read(&path).map_err(|error| OpenError::Io { path: path.clone(), error })?;
    let sheet = DrawingSheet::parse(&String::from_utf8_lossy(&bytes)).map_err(|error| OpenError::DrawingSheet { path: path.clone(), message: error.to_string() })?;
    Ok(drawing_sheet_engine(path, dir, sheet))
}

fn drawing_sheet_engine(path: PathBuf, dir: PathBuf, sheet: DrawingSheet) -> Engine {
    let mut design = Design::new(dir, None, None, no_libraries());
    design.drawing_sheet_doc = Some(design::DsDocument { path, state: design::DsState::new(sheet) });
    Engine {
        identity: Arc::default(),
        design,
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

fn no_libraries() -> LibraryManager {
    LibraryManager::new(crate::project::env_vars::Environment::from_process(), None, None, None)
}

fn load_fixed(root: &Path) -> Result<sch::Schematic, LoadError> {
    sch::eeschema_helpers::load_schematic(root).map(|loaded| loaded.schematic)
}

#[derive(Debug, Default)]
pub struct BoardItems {
    keys: Vec<Kiid>,
    items: Vec<crate::pcb::expr::item::ItemId>,
    shared: std::collections::BTreeMap<Kiid, Vec<crate::pcb::expr::item::ItemId>>,
}

impl BoardItems {
    pub fn get(&self, uuid: &Kiid) -> Option<&crate::pcb::expr::item::ItemId> {
        self.keys.binary_search(uuid).ok().map(|at| &self.items[at])
    }

    pub fn contains_key(&self, uuid: &Kiid) -> bool {
        self.keys.binary_search(uuid).is_ok()
    }

    pub fn sharing(&self, uuid: &Kiid) -> &[crate::pcb::expr::item::ItemId] {
        self.shared.get(uuid).map_or(&[], Vec::as_slice)
    }
}

fn board_item_map(board: &Board) -> BoardItems {
    let all = crate::pcb::expr::item::all_items(board);
    let mut pairs: Vec<(Kiid, crate::pcb::expr::item::ItemId)> = all.iter().map(|&item| (item.uuid(board), item)).collect();
    drop(all);
    pairs.sort_by_key(|&(uuid, _)| uuid);
    let mut found = BoardItems { keys: Vec::with_capacity(pairs.len()), items: Vec::with_capacity(pairs.len()), shared: Default::default() };
    for &(uuid, item) in &pairs {
        if found.keys.last() == Some(&uuid) {
            let first = found.items[found.items.len() - 1];
            found.shared.entry(uuid).or_insert_with(|| vec![first]).push(item);
        } else {
            found.keys.push(uuid);
            found.items.push(item);
        }
    }
    found
}

fn load_board(path: PathBuf, prefetched: Option<(PathBuf, Vec<u8>)>) -> Result<(PathBuf, Board), OpenError> {
    crate::trace::mark("load_board: start");
    let bytes = match prefetched {
        Some((file, bytes)) if file == path => bytes,
        _ => std::fs::read(&path).map_err(|error| OpenError::Io { path: path.clone(), error })?,
    };
    crate::trace::mark("load_board: read");
    let parsed = crate::pcb::parse_board(&String::from_utf8_lossy(&bytes));
    crate::trace::mark("load_board: parsed");
    match parsed {
        Ok(board) => Ok((path, board)),
        Err(error) => Err(OpenError::Board { path, error }),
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
