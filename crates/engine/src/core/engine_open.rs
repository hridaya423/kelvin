use super::*;

#[derive(Debug, Default)]
pub struct BoardItems {
    pub(super) keys: Vec<Kiid>,
    pub(super) items: Vec<crate::pcb::expr::item::ItemId>,
    pub(super) shared: std::collections::BTreeMap<Kiid, Vec<crate::pcb::expr::item::ItemId>>,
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

impl Engine {
    pub(super) fn open_early<T: Send>(path: &Path, early: Option<impl FnOnce(Early<'_>) -> T + Send>) -> Result<(Engine, Option<T>), OpenError> {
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
        let mut board = board.map(|(file, mut board)| {
            if let Some(project) = &project {
                crate::pcb::design_settings::BoardDesignSettings::load(Some(&project.file), &board).write_margins_to(&mut board);
            }
            (file, Arc::new(board))
        });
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
            kept_sheets: Vec::new(),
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
            board_lineage: Default::default(),
            board_children: Default::default(),
            app_host: None,
            app_requests: Vec::new(),
            first_save: Default::default(),
            ax_cache: Default::default(),
            fill_memo_owner,
        };
        engine.note_design_files();
        crate::trace::mark("engine open: done");
        Ok((engine, early))
    }
}

pub(super) fn reload_drawing_sheet(design: &mut Design, project: &mut Project) {
    if project.resolve_drawing_sheets() {
        design.drawing_sheet = crate::project::read_drawing_sheet(project.schematic_drawing_sheet_file.as_deref()).unwrap_or_else(|_| DrawingSheet::default_sheet());
    }
}

pub(super) fn read_project_settings(design: &mut Design, file: &crate::project::project_file::ProjectFile) {
    design.annotation = sch::annotate::AnnotationSettings::from_project(|key| file.get(key).and_then(|value| value.as_i64()));
    let globals = std::mem::take(&mut design.drawing.global_template_fields);
    design.drawing = sch::bounding_box::DrawingSettings::from_project(|key| file.get(key).and_then(|value| value.as_f64()));
    design.drawing.intersheets_ref_show = file.get("schematic.drawing.intersheets_ref_show").and_then(|value| value.as_bool()).unwrap_or(false);
    design.drawing.template_field_names = crate::sch::field::resolve_templates(crate::sch::field::template_field_names(file.get("schematic.drawing.field_names")), &globals);
    design.drawing.global_template_fields = globals;
    design.text_vars = file.text_variables();
    design.refdes_tracker.reuse_ref_des = file.get("schematic.reuse_designators").and_then(|value| value.as_bool()).unwrap_or(true);
}

pub(super) fn open_drawing_sheet(path: PathBuf, dir: PathBuf) -> Result<Engine, OpenError> {
    let bytes = std::fs::read(&path).map_err(|error| OpenError::Io { path: path.clone(), error })?;
    let sheet = DrawingSheet::parse(&String::from_utf8_lossy(&bytes)).map_err(|error| OpenError::DrawingSheet { path: path.clone(), message: error.to_string() })?;
    Ok(drawing_sheet_engine(path, dir, sheet))
}

pub(super) fn drawing_sheet_engine(path: PathBuf, dir: PathBuf, sheet: DrawingSheet) -> Engine {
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
        kept_sheets: Vec::new(),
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
            board_lineage: Default::default(),
            board_children: Default::default(),
            app_host: None,
            app_requests: Vec::new(),
            first_save: Default::default(),
            ax_cache: Default::default(),
            fill_memo_owner: None,
    }
}

pub(super) fn no_libraries() -> LibraryManager {
    LibraryManager::new(crate::project::env_vars::Environment::from_process(), None, None, None)
}

pub(super) fn load_fixed(root: &Path) -> Result<sch::Schematic, LoadError> {
    sch::eeschema_helpers::load_schematic(root).map(|loaded| loaded.schematic)
}

pub(crate) fn board_item_map(board: &Board) -> BoardItems {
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

pub(super) fn load_board(path: PathBuf, prefetched: Option<(PathBuf, Vec<u8>)>) -> Result<(PathBuf, Board), OpenError> {
    crate::trace::mark("load_board: start");
    let bytes = match prefetched {
        Some((file, bytes)) if file == path => bytes,
        _ => std::fs::read(&path).map_err(|error| OpenError::Io { path: path.clone(), error })?,
    };
    crate::trace::mark("load_board: read");
    let parsed = crate::pcb::parse_board(&crate::richio::utf8_text(&bytes));
    crate::trace::mark("load_board: parsed");
    match parsed {
        Ok(board) => Ok((path, board)),
        Err(error) => Err(OpenError::Board { path, error }),
    }
}
