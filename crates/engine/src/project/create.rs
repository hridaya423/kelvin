// Port of KICAD_MANAGER_FRAME::CreateNewProject in KiCad 10.0.8 kicad/kicad_manager_frame.cpp and the project path
// rules of KICAD_MANAGER_CONTROL::newProjectDirectory and NewProject in kicad/tools/kicad_manager_control.cpp.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::kiid::Kiid;
use crate::pcb::board::SEXPR_BOARD_FILE_VERSION;
use crate::sch::{GENERATOR_VERSION, SEXPR_SCHEMATIC_FILE_VERSION};

use super::env_vars::{Environment, versioned_env_var_name};
use super::template::ProjectTemplate;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreateError {
    Folder(PathBuf),
    NotWritable(PathBuf),
    Template(Vec<String>),
    Write(PathBuf),
}

impl fmt::Display for CreateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CreateError::Folder(dir) => {
                write!(f, "Folder '{}' could not be created.\n\nMake sure you have write permissions and try again.", dir.display())
            }
            CreateError::NotWritable(dir) => write!(f, "Insufficient permissions to write to folder '{}'.", dir.display()),
            CreateError::Template(lines) => write!(f, "A problem occurred creating new project from template.\n{}", lines.join("\n")),
            CreateError::Write(file) => write!(f, "Cannot write file '{}'.", file.display()),
        }
    }
}

impl std::error::Error for CreateError {}

/// The project file that a path from the new-project dialog names: an extension other than `.kicad_pro` stays part
/// of the name, and "Create a new folder for the project" adds a folder of the project's name.
pub fn new_project_file(chosen: &Path, create_new_dir: bool) -> PathBuf {
    let name = chosen.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let name = name.strip_suffix(".kicad_pro").unwrap_or(&name).to_string();
    let dir = chosen.parent().unwrap_or(Path::new(""));
    let dir = if create_new_dir { dir.join(&name) } else { dir.to_path_buf() };
    dir.join(format!("{name}.kicad_pro"))
}

/// `wxDir::HasFiles` on the folder of a new project: KiCad asks before it creates a project in a folder with files.
pub fn folder_has_files(project_file: &Path) -> bool {
    let Some(dir) = project_file.parent() else { return false };
    std::fs::read_dir(dir).is_ok_and(|entries| entries.flatten().any(|e| e.path().is_file()))
}

fn ensure_folder(project_file: &Path) -> Result<(), CreateError> {
    let dir = project_file.parent().unwrap_or(Path::new("")).to_path_buf();
    if !dir.is_dir() && std::fs::create_dir_all(&dir).is_err() {
        return Err(CreateError::Folder(dir));
    }
    if std::fs::metadata(&dir).is_ok_and(|m| m.permissions().readonly()) {
        return Err(CreateError::NotWritable(dir));
    }
    Ok(())
}

/// The minimal schematic that `CreateNewProject` writes when the project has none.
pub fn stub_schematic(uuid: Kiid) -> String {
    format!(
        "(kicad_sch\n\t(version {SEXPR_SCHEMATIC_FILE_VERSION})\n\t(generator \"eeschema\")\n\t(generator_version \"{GENERATOR_VERSION}\")\n\
         \t(uuid {uuid})\n\t(paper \"A4\")\n\t(lib_symbols)\n\t(sheet_instances\n\t\t(path \"/\"\n\t\t\t(page \"1\")\n\t\t)\n\t)\n\
         \t(embedded_fonts no)\n)"
    )
}

/// The minimal board that `CreateNewProject` writes when the project has none.
pub fn stub_board() -> String {
    format!("(kicad_pcb (version {SEXPR_BOARD_FILE_VERSION}) (generator \"pcbnew\") (generator_version \"{GENERATOR_VERSION}\")\n)")
}

/// `sys_search().FindValidPath( "kicad.kicad_pro" )`: the stock project file of the template folder.
pub fn stock_project_file(environment: &Environment) -> Option<PathBuf> {
    let dir = environment.get(&versioned_env_var_name("TEMPLATE_DIR"))?;
    Some(PathBuf::from(dir).join("kicad.kicad_pro")).filter(|p| p.is_file())
}

/// `KICAD_MANAGER_FRAME::CreateNewProject`: the project file from the stock template (or `{}` when there is none),
/// and, with `stubs`, an empty schematic and board of the project's name when they are missing.
pub fn create_new_project(project_file: &Path, stubs: bool, environment: &Environment) -> Result<(), CreateError> {
    ensure_folder(project_file)?;
    let write = |path: &Path, text: &str| std::fs::write(path, text).map_err(|_| CreateError::Write(path.to_path_buf()));
    if !project_file.exists() {
        let copied = stock_project_file(environment).is_some_and(|src| std::fs::copy(src, project_file).is_ok());
        if !copied {
            write(project_file, "{\n}\n")?;
        }
    }
    if stubs {
        let schematic = project_file.with_extension("kicad_sch");
        if !schematic.exists() {
            write(&schematic, &stub_schematic(Kiid::random()))?;
        }
        let board = project_file.with_extension("kicad_pcb");
        if !board.exists() && !project_file.with_extension("brd").exists() {
            write(&board, &stub_board())?;
        }
    }
    Ok(())
}

/// The template's files that already exist where the new project goes, by name, for the overwrite question.
pub fn overwritten_files(template: &ProjectTemplate, project_file: &Path) -> Vec<PathBuf> {
    template.destination_files(project_file).into_iter().filter(|f| f.is_file()).collect()
}

/// `NewProject` with a chosen template: the folder, the template's files, then `CreateNewProject`.
pub fn create_from_template(template: &ProjectTemplate, project_file: &Path, environment: &Environment) -> Result<(), CreateError> {
    ensure_folder(project_file)?;
    let errors = template.create_project(project_file);
    if !errors.is_empty() {
        return Err(CreateError::Template(errors));
    }
    create_new_project(project_file, true, environment)
}
