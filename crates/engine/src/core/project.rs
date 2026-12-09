use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::pcb::layer::PcbLayerId;
use crate::project::archiver::{self, Report};
use crate::project::backup::{self, AutoBackup, BackupOutcome};
use crate::project::create::{self, new_project_file};
use crate::project::env_vars::Environment;
use crate::project::history::ManagerSettings;
use crate::project::lockfile::lock_path;
use crate::project::platform::LocalTime;
use crate::project::template::{Category, ProjectTemplate, TemplateFolders};
use crate::project::tree::{self, in_git_repository};

use super::CommandError;
use super::project_import_sch::SchematicFormat;
use super::project_pcm as pcm;
use super::args::{ArgDef, ArgKind, Args};

pub struct ProjectOpDef {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub args: &'static [ArgDef],
    pub run: fn(&Args) -> Result<Value, CommandError>,
}

const PROJECT: ArgDef = ArgDef::new("project", ArgKind::Text, "The .kicad_pro file.").required();

pub static PROJECT_OPS: &[ProjectOpDef] = &[
    ProjectOpDef {
        name: "project.templates",
        title: "Project templates",
        description: "Lists the project templates as KiCad's template selector does: the user folder (KICAD_USER_TEMPLATE_DIR), \
                      the stock folder (KICAD10_TEMPLATE_DIR), an optional browsed folder, and the built-in default template; \
                      sorted by title with default first. A template is a folder with a meta/info.html file.",
        args: &[ArgDef::new("browsed", ArgKind::Text, "Another folder of templates to scan.")],
        run: templates,
    },
    ProjectOpDef {
        name: "project.new",
        title: "New project",
        description: "Creates an empty project as KiCad's project manager does: the stock kicad.kicad_pro (or {} when KiCad's \
                      template folder is unknown), an empty schematic and an empty board. Returns the project file.",
        args: &[
            ArgDef::new("path", ArgKind::Text, "The project file or the path the new-project dialog gives; .kicad_pro is added.").required(),
            ArgDef::new("create_folder", ArgKind::Json, "true puts the project in a new folder of its name.").default("false"),
        ],
        run: new,
    },
    ProjectOpDef {
        name: "project.from_template",
        title: "New project from template",
        description: "Creates a project from a template folder with KiCad's rules: every file is copied, and the template's \
                      project name is replaced by the new name in file and folder names, except drawing sheets, legacy \
                      symbol libraries and the files of .pretty folders. Then the missing schematic and board are added. \
                      Refuses to overwrite files unless `overwrite` is true; the error lists them.",
        args: &[
            ArgDef::new("template", ArgKind::Text, "The template folder, as project.templates lists it.").required(),
            ArgDef::new("path", ArgKind::Text, "The project file or the path the new-project dialog gives; .kicad_pro is added.").required(),
            ArgDef::new("create_folder", ArgKind::Json, "true puts the project in a new folder of its name.").default("false"),
            ArgDef::new("overwrite", ArgKind::Json, "true replaces files that already exist.").default("false"),
        ],
        run: from_template,
    },
    ProjectOpDef {
        name: "project.import",
        title: "Import project",
        description: "Imports a non-KiCad project into a new project as KiCad's project manager does. Format `eagle` reads the .sch and the .brd of the input's name: the schematic pages, the project symbol library <project>-eagle-import.kicad_sym, the board, and a footprint cache <project>-import-fps.pretty that the schematic's footprint fields and the board's footprints point to. Format `cadstar` reads the .csa of the input's name and format `pads` the PADS Logic schematic of the input's folder (the input itself, or the one that goes with a PADS PCB file); format `altium` reads one .SchDoc file with its sheet hierarchy; format `easyeda` reads an EasyEDA Std schematic (one page, or one sheet per schematic of the file); format `easyedapro` reads an EasyEDA Pro .epro or .zip project (one schematic, chosen by `sch_id` when there are several, with its sheets) and writes the project symbol library; all five write the schematic pages, and CADSTAR also its project library, text variables and bus aliases. Both tables get their rows. Returns the files written and the import log (`log` as lines, `log_text` as one text).",
        args: &[
            ArgDef::new("format", ArgKind::Text, "The source format: eagle, cadstar, pads, altium, easyeda or easyedapro.").required(),
            ArgDef::new("input", ArgKind::Text, "The .sch or .brd file of an Eagle project, the .csa file of a CADSTAR project, a PADS .asc or .txt file, an Altium .SchDoc file, an EasyEDA Std .json or .zip file, or an EasyEDA Pro .epro or .zip file.").required(),
            ArgDef::new("path", ArgKind::Text, "The project file or the path the new-project dialog gives; .kicad_pro is added.").required(),
            ArgDef::new("create_folder", ArgKind::Json, "true puts the project in a new folder of its name.").default("false"),
            ArgDef::new("sch_id", ArgKind::Text, "Format easyedapro: the id of the schematic to import when the project holds several."),
        ],
        run: import,
    },
    ProjectOpDef {
        name: "project.import_schematic",
        title: "Import schematic into project",
        description: "Replaces the schematic of an existing project with a schematic imported from another application, as the schematic editor's File > Import > Non-KiCad Schematic does when a project is open: the root page takes the name <project>.kicad_sch, the pages, the symbol library of the format and the project's top-level sheet list are written, and the footprint fields stay as the loader made them. Pages of the old schematic with other names stay on disk, as after a save. Formats: eagle (.sch), cadstar (.csa), pads (a PADS Logic .asc or .txt file), altium (a .SchDoc file), easyeda (an EasyEDA Std .json or .zip file), easyedapro (an EasyEDA Pro .epro or .zip file), geda (a gEDA or Lepton-EDA .sch file; the sub-schematics that its source= attributes name become pages of the project), ltspice (an LTspice .asc file; each BLOCK symbol with an .asc file of its name becomes a sub-sheet page). Returns the files written and the import log (`log` as lines, `log_text` as one text, for the report that KiCad shows).",
        args: &[
            PROJECT,
            ArgDef::new("format", ArgKind::Text, "The source format: eagle, cadstar, pads, altium, easyeda, easyedapro, geda or ltspice.").required(),
            ArgDef::new("input", ArgKind::Text, "The schematic file to import (an absolute path).").required(),
            ArgDef::new("sch_id", ArgKind::Text, "Format easyedapro: the id of the schematic to import when the project holds several."),
        ],
        run: import_schematic,
    },
    ProjectOpDef {
        name: "project.import_board",
        title: "Import board into project",
        description: "Replaces the board of an existing project with a board imported from another application, as the board editor's File > Import > Non-KiCad Board File does when a project is open: the importer is the first one that reads the file (Allegro, Altium Designer, Altium Circuit Maker, Altium Circuit Studio, CADSTAR PCB Archive, EasyEDA Std, EasyEDA Pro, Eagle, Fabmaster, gEDA PCB, P-CAD, PADS, SolidWorks PCB, legacy KiCad), the board is written to <project>.kicad_pcb, and the net classes and design rules that the loader found go to the project file. Returns the board file, the format name and the import log.",
        args: &[
            PROJECT,
            ArgDef::new("input", ArgKind::Text, "The board file to import (an absolute path).").required(),
            ArgDef::new("layer_mapping", ArgKind::Json, "The layer mapping of the layer dialog: an object from the name of each imported layer to the name of the KiCad layer that takes it. A layer that the object does not name is not imported. Without it each layer takes the guess of the importer."),
            ArgDef::new("keep_kicad_layer_names", ArgKind::Bool, "True clears the layer names that the importer set, so that the layers keep their KiCad names."),
        ],
        run: import_board,
    },
    ProjectOpDef {
        name: "project.import_board_layers",
        title: "Layers of a board to import",
        description: "Lists the layers that the importer of a board file hands to the layer dialog (DIALOG_MAP_LAYERS) of File > Import > Non-KiCad Board File: for each the name, the KiCad layer that the importer guesses (empty when none), the KiCad layers that the layer may take and whether the layer must be matched. The list is empty for a format that has no layer dialog. Returns the format name and the layers.",
        args: &[ArgDef::new("input", ArgKind::Text, "The board file to import (an absolute path).").required()],
        run: import_board_layers,
    },
    ProjectOpDef {
        name: "project.tree",
        title: "Project tree",
        description: "Lists one folder of the project tree as KiCad's project manager shows it: the file kinds it shows, \
                      folders first, then the project's own files, then by name. Without `dir` it lists the project folder.",
        args: &[PROJECT, ArgDef::new("dir", ArgKind::Text, "A folder inside the project to list.")],
        run: project_tree,
    },
    ProjectOpDef {
        name: "project.recent",
        title: "Recent projects",
        description: "Lists the recently opened projects of KiCad's project manager (kicad.json, system.file_history), \
                      newest first, with whether each file still exists.",
        args: &[],
        run: recent,
    },
    ProjectOpDef {
        name: "project.remember",
        title: "Add to recent projects",
        description: "Puts a project file at the top of the recent projects, as opening it in the project manager does.",
        args: &[PROJECT],
        run: remember,
    },
    ProjectOpDef {
        name: "project.forget",
        title: "Remove from recent projects",
        description: "Removes a project file from the recent projects.",
        args: &[PROJECT],
        run: forget,
    },
    ProjectOpDef {
        name: "project.archive",
        title: "Archive project",
        description: "Writes a zip of the project folder as KiCad's Archive Project does: KiCad files, library tables, \
                      and with `extra` also fabrication outputs, 3D models, legacy files, netlists and reports.",
        args: &[
            PROJECT,
            ArgDef::new("output", ArgKind::Text, "The zip file. Default: <project>.zip in the project folder."),
            ArgDef::new("extra", ArgKind::Json, "false archives only the files a backup holds.").default("true"),
        ],
        run: archive,
    },
    ProjectOpDef {
        name: "project.unarchive",
        title: "Unarchive project",
        description: "Extracts a zip archive into a folder, refusing entries that point outside it.",
        args: &[
            ArgDef::new("archive", ArgKind::Text, "The zip file.").required(),
            ArgDef::new("dest", ArgKind::Text, "The folder to extract into.").required(),
        ],
        run: unarchive,
    },
    ProjectOpDef {
        name: "project.backup",
        title: "Back up project",
        description: "Runs KiCad's automatic backup for a project with the settings of kicad_common.json: a new \
                      <project>-<date>.zip in the backups folder unless it equals the newest one, then the size limit. With \
                      `force` it writes a backup whatever the settings say.",
        args: &[PROJECT, ArgDef::new("force", ArgKind::Json, "true always writes a new archive.").default("false")],
        run: backup,
    },
    ProjectOpDef {
        name: "project.lock",
        title: "Lock owner",
        description: "Returns the lock file of a project or document file and who holds it, if a lock file exists.",
        args: &[ArgDef::new("file", ArgKind::Text, "The .kicad_pro, .kicad_sch or .kicad_pcb file.").required()],
        run: lock,
    },
    ProjectOpDef {
        name: "pcm.repositories",
        title: "Package repositories",
        description: "Lists the repositories of the plugin and content manager (kicad.json, pcm.repositories) with their ids.",
        args: &[],
        run: pcm::repositories,
    },
    ProjectOpDef {
        name: "pcm.packages",
        title: "Repository packages",
        description: "Reads a repository as KiCad's plugin and content manager does (the local cache when it is current) and                       lists its packages with their versions, compatibility with this KiCad, and state: available,                       unavailable, installed or update_available. With `search` it ranks them as KiCad's search box does.",
        args: &[
            ArgDef::new("repository", ArgKind::Text, "The repository id, name or URL.").required(),
            ArgDef::new("search", ArgKind::Text, "Words to search for."),
        ],
        run: pcm::packages,
    },
    ProjectOpDef {
        name: "pcm.installed",
        title: "Installed packages",
        description: "Lists the installed packages (installed_packages.json and the package folders of KICAD10_3RD_PARTY).",
        args: &[],
        run: pcm::installed,
    },
    ProjectOpDef {
        name: "pcm.install",
        title: "Install package",
        description: "Downloads a package version from a repository, checks its SHA-256, extracts it into the package folders                       and records it. Without `version` it takes the newest compatible version. An installed package is                       updated: its files go, except those its keep_on_update patterns match.",
        args: &[
            ArgDef::new("repository", ArgKind::Text, "The repository id, name or URL.").required(),
            ArgDef::new("package", ArgKind::Text, "The package identifier.").required(),
            ArgDef::new("version", ArgKind::Text, "The version to install."),
        ],
        run: pcm::install,
    },
    ProjectOpDef {
        name: "pcm.install_file",
        title: "Install package from file",
        description: "Installs a package archive whose metadata.json defines one version, as KiCad's Install from File does.",
        args: &[ArgDef::new("archive", ArgKind::Text, "The package zip.").required()],
        run: pcm::install_file,
    },
    ProjectOpDef {
        name: "pcm.uninstall",
        title: "Uninstall package",
        description: "Removes an installed package's folders and its record.",
        args: &[ArgDef::new("package", ArgKind::Text, "The package identifier.").required()],
        run: pcm::uninstall,
    },
    ProjectOpDef {
        name: "pcm.pin",
        title: "Pin package",
        description: "Pins or unpins an installed package; KiCad's update all leaves a pinned package as it is.",
        args: &[
            ArgDef::new("package", ArgKind::Text, "The package identifier.").required(),
            ArgDef::new("pinned", ArgKind::Json, "true or false.").required(),
        ],
        run: pcm::pin,
    },
];

pub fn find_project_op(name: &str) -> Option<&'static ProjectOpDef> {
    PROJECT_OPS.iter().find(|def| def.name == name)
}

pub fn project_op(name: &str, args: &Value) -> Result<Value, CommandError> {
    let def = find_project_op(name).ok_or_else(|| CommandError::UnknownCommand(name.to_string()))?;
    (def.run)(&Args::parse(def.args, args)?)
}

fn flag(args: &Args, name: &str) -> Result<bool, CommandError> {
    args.json(name).as_bool().ok_or_else(|| CommandError::argument(name, "expected true or false".into()))
}

fn existing_project(args: &Args) -> Result<PathBuf, CommandError> {
    let path = PathBuf::from(args.text("project"));
    if path.extension().is_none_or(|e| e != "kicad_pro") {
        return Err(CommandError::argument("project", "expected a .kicad_pro file".into()));
    }
    Ok(path)
}

fn reports(list: Vec<Report>) -> Value {
    Value::Array(
        list.into_iter()
            .map(|r| match r {
                Report::Info(text) => json!({ "severity": "info", "message": text }),
                Report::Error(text) => json!({ "severity": "error", "message": text }),
            })
            .collect(),
    )
}

fn to_json<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).expect("project results serialize")
}

fn templates(args: &Args) -> Result<Value, CommandError> {
    let folders = TemplateFolders::resolve(&Environment::from_process());
    let list = folders.templates(args.opt_text("browsed").map(Path::new));
    Ok(json!({ "folders": to_json(&folders), "templates": to_json(list) }))
}

fn refused(error: impl std::fmt::Display) -> CommandError {
    CommandError::Refused(error.to_string())
}

fn new(args: &Args) -> Result<Value, CommandError> {
    let file = new_project_file(Path::new(args.text("path")), flag(args, "create_folder")?);
    create::create_new_project(&file, true, &Environment::from_process()).map_err(refused)?;
    Ok(json!({ "project": file }))
}

fn schematic_format(args: &Args) -> Result<SchematicFormat, CommandError> {
    let name = args.text("format");
    SchematicFormat::parse(name).ok_or_else(|| CommandError::argument("format", format!("{name:?} is not an import format; the formats are eagle, cadstar, pads, altium, easyeda, easyedapro, geda and ltspice")))
}

fn import(args: &Args) -> Result<Value, CommandError> {
    let format = schematic_format(args)?;
    if !format.is_project_format() {
        return Err(CommandError::argument("format", "ltspice imports a schematic only; use project.import_schematic".to_string()));
    }
    super::project_import::import_project(format, Path::new(args.text("input")), Path::new(args.text("path")), flag(args, "create_folder")?, args.opt_text("sch_id").filter(|id| !id.is_empty()))
}

fn import_schematic(args: &Args) -> Result<Value, CommandError> {
    let project = existing_project(args)?;
    super::project_import_sch::import_into_project(schematic_format(args)?, Path::new(args.text("input")), &project, args.opt_text("sch_id"))
}

fn import_board(args: &Args) -> Result<Value, CommandError> {
    let project = existing_project(args)?;
    let chosen = args.opt_json("layer_mapping").filter(|value| !value.is_null()).map(chosen_layers).transpose()?;
    let keep = args.opt_bool("keep_kicad_layer_names").unwrap_or(false);
    super::project_import_board::import_into_project(Path::new(args.text("input")), &project, chosen, keep)
}

fn chosen_layers(value: &Value) -> Result<BTreeMap<String, PcbLayerId>, CommandError> {
    let object = value.as_object().ok_or_else(|| CommandError::argument("layer_mapping", "expected an object".into()))?;
    let mut chosen = BTreeMap::new();
    for (name, layer) in object {
        let layer = layer.as_str().ok_or_else(|| CommandError::argument("layer_mapping", format!("the layer of '{name}' is not a name")))?;
        if layer.is_empty() {
            continue;
        }
        let id = PcbLayerId::name_to_layer(layer).ok_or_else(|| CommandError::argument("layer_mapping", format!("'{layer}' is not a KiCad layer")))?;
        chosen.insert(name.clone(), id);
    }
    Ok(chosen)
}

fn import_board_layers(args: &Args) -> Result<Value, CommandError> {
    super::project_import_board::describe_board_layers(Path::new(args.text("input")))
}

fn from_template(args: &Args) -> Result<Value, CommandError> {
    let dir = PathBuf::from(args.text("template"));
    let template = ProjectTemplate::new(&dir, Category::Browsed);
    if let Some(error) = &template.error {
        return Err(CommandError::Refused(error.clone()));
    }
    let file = new_project_file(Path::new(args.text("path")), flag(args, "create_folder")?);
    let existing = create::overwritten_files(&template, &file);
    if !existing.is_empty() && !flag(args, "overwrite")? {
        let names: Vec<String> = existing.iter().filter_map(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned()).collect();
        return Err(CommandError::Refused(format!("Similar files already exist in the destination folder.\nOverwriting files:\n\n{}", names.join("\n"))));
    }
    create::create_from_template(&template, &file, &Environment::from_process()).map_err(refused)?;
    ManagerSettings::load().push_template(&dir);
    Ok(json!({ "project": file }))
}

fn project_tree(args: &Args) -> Result<Value, CommandError> {
    let project = existing_project(args)?;
    let all = in_git_repository(&project);
    Ok(match args.opt_text("dir") {
        Some(dir) => json!({ "items": to_json(tree::list_dir(Path::new(dir), &project, all)) }),
        None => to_json(tree::project_tree(&project, all)),
    })
}

fn recent(_: &Args) -> Result<Value, CommandError> {
    let settings = ManagerSettings::load();
    let list: Vec<Value> = settings.file_history().iter().map(|f| json!({ "project": f, "exists": Path::new(f).is_file() })).collect();
    Ok(Value::Array(list))
}

fn remember(args: &Args) -> Result<Value, CommandError> {
    let project = existing_project(args)?;
    let mut settings = ManagerSettings::load();
    settings.push_project(&project);
    Ok(to_json(settings.file_history()))
}

fn forget(args: &Args) -> Result<Value, CommandError> {
    let mut settings = ManagerSettings::load();
    settings.remove_project(args.text("project"));
    Ok(to_json(settings.file_history()))
}

fn archive(args: &Args) -> Result<Value, CommandError> {
    let project = existing_project(args)?;
    let output = args.opt_text("output").map(PathBuf::from).unwrap_or_else(|| project.with_extension("zip"));
    let dir = project.parent().unwrap_or(Path::new(""));
    let list = archiver::archive(dir, &output, true, flag(args, "extra")?).map_err(refused)?;
    Ok(json!({ "archive": output, "report": reports(list) }))
}

fn unarchive(args: &Args) -> Result<Value, CommandError> {
    let list = archiver::unarchive(Path::new(args.text("archive")), Path::new(args.text("dest"))).map_err(refused)?;
    Ok(json!({ "report": reports(list) }))
}

fn backup(args: &Args) -> Result<Value, CommandError> {
    let project = existing_project(args)?;
    let settings = AutoBackup::load();
    let now = LocalTime::now();
    if flag(args, "force")? {
        let root = backup::backup_root(&project, settings.location).ok_or_else(|| CommandError::Refused("KiCad's settings folder is unknown".into()))?;
        let (file, unread) = backup::backup_project(&project, &root, now).map_err(refused)?;
        return Ok(to_json(BackupOutcome::Written { file, removed: Vec::new(), unread }));
    }
    Ok(to_json(backup::trigger_backup_if_needed(&project, &settings, now).map_err(refused)?))
}

fn lock(args: &Args) -> Result<Value, CommandError> {
    let path = lock_path(Path::new(args.text("file")));
    let owner: Option<Value> = std::fs::read_to_string(&path).ok().map(|text| serde_json::from_str(&text).unwrap_or(Value::Null));
    Ok(json!({ "lock_file": path, "exists": path.is_file(), "owner": owner }))
}
