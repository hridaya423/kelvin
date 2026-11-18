// Port of KiCad 10.0.8 eeschema/sim/sim_lib_mgr.cpp, with the parts of common/filename_resolver.cpp
// (FILENAME_RESOLVER::ResolvePath) that a simulation library path reaches.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::project::env_vars::{Environment, versioned_env_var_name};
use crate::sch::lib_symbol::str_num_cmp_ignore_case;
use crate::sch::std_sort;

use super::infer::infer_sim_model;
use super::library::{LIBRARY_FIELD, NAME_FIELD, SimLibrary};
use super::model::{
    Resolve, SIM_DEVICE_FIELD, SIM_DEVICE_SUBTYPE_FIELD, SIM_PARAMS_FIELD, SIM_PINS_FIELD, SimField, SimModel, get_field_value,
};
use super::value::Notation;
use super::{Reporter, Severity, SimError};

/// `SIM_LIBRARY::MODEL` with its own model: the base model name and the model.
pub struct LibModel {
    pub name: String,
    pub model: SimModel,
}

/// The symbol data that `SIM_LIB_MGR::CreateModel( aSheetPath, aSymbol, ... )` reads.
pub struct SymbolModelInput<'a> {
    /// The Reference, Value and `Sim.*` fields, copied as user fields with their shown text.
    pub fields: Vec<SimField>,
    pub prefix: &'a str,
    /// `SCH_SYMBOL::GetPins( nullptr )`: the pin numbers of the unit of the current sheet.
    pub unit_pin_numbers: Vec<String>,
    /// `SCH_SYMBOL::GetAllLibPins()`: the numbers of every library pin.
    pub lib_pin_numbers: Vec<String>,
}

/// `SIM_LIB_MGR`: the libraries that the models of one export read, by resolved path.
pub struct SimLibMgr {
    project_dir: Option<PathBuf>,
    environment: Environment,
    pub libraries: BTreeMap<String, SimLibrary>,
}

/// The variables that `ExpandEnvVarSubstitutions( aPath, aProject )` sees: the project's text variables and
/// `KIPRJMOD`, then the process environment.
pub fn sim_environment(text_variables: &BTreeMap<String, String>, project_dir: Option<&Path>) -> Environment {
    let mut environment = Environment::from_process();
    for (name, value) in text_variables {
        environment.set(name, value);
    }
    if let Some(dir) = project_dir {
        environment.set("KIPRJMOD", &dir.to_string_lossy());
    }
    environment
}

fn full_path(path: &Path) -> String {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()).to_string_lossy().into_owned()
}

impl SimLibMgr {
    /// A manager for a project in `project_dir`; without a project, relative paths resolve against the working
    /// directory. The environment holds the project's text variables and `KIPRJMOD`.
    pub fn new(project_dir: Option<PathBuf>, environment: Environment) -> SimLibMgr {
        SimLibMgr { project_dir, environment, libraries: BTreeMap::new() }
    }

    /// `ExpandEnvVarSubstitutions( aPath, aProject )`.
    pub fn expand(&self, path: &str) -> String {
        self.environment.expand(path, false)
    }

    /// `PROJECT::AbsolutePath`.
    fn project_absolute_path(&self, path: &str) -> String {
        let path = Path::new(path);
        if path.is_absolute() {
            return full_path(path);
        }
        match &self.project_dir {
            Some(dir) => full_path(&dir.join(path)),
            None => full_path(path),
        }
    }

    /// `FILENAME_RESOLVER::ResolvePath( aFileName, wxEmptyString, ... )` for a project, without embedded files
    /// and path aliases.
    fn resolve_path(&self, file_name: &str) -> String {
        if file_name.is_empty() {
            return String::new();
        }
        let name = self.expand(file_name);
        if name.starts_with("kicad-embed://") {
            return String::new();
        }
        if Path::new(&name).is_file() {
            return full_path(Path::new(&name));
        }
        if file_name.starts_with("${") || file_name.starts_with("$(") {
            return String::new();
        }
        if let Some(dir) = self.project_dir.as_ref().filter(|_| !name.starts_with(':')) {
            let mut base = dir.to_string_lossy().into_owned();
            if !base.ends_with(std::path::MAIN_SEPARATOR) {
                base.push(std::path::MAIN_SEPARATOR);
            }
            let candidate = self.expand(&(base + &name));
            if Path::new(&candidate).is_file() {
                return full_path(Path::new(&candidate));
            }
        }
        if !name.starts_with(':') {
            let candidate = self.expand(&format!("${{{}}}{}{name}", versioned_env_var_name("3DMODEL_DIR"), std::path::MAIN_SEPARATOR));
            if Path::new(&candidate).is_file() {
                return full_path(Path::new(&candidate));
            }
        }
        String::new()
    }

    /// `ResolveFile( aFileName, &Pgm().GetLocalEnvVariables(), aProject )` (`common/env_paths.cpp`): an absolute
    /// name, else the first existing file under the project directory or under a KiCad path variable, else empty.
    pub fn resolve_file(&self, file_name: &str) -> String {
        let create_file_path = |path: &str| {
            let mut path = path.to_string();
            if !path.ends_with(std::path::MAIN_SEPARATOR) {
                path.push(std::path::MAIN_SEPARATOR);
            }
            path + file_name
        };
        if Path::new(file_name).is_absolute() {
            return full_path(Path::new(file_name));
        }
        let project_dir = self.project_dir.iter().map(|dir| dir.to_string_lossy().into_owned());
        let local_variables = self.environment.variables.iter().filter(|(name, _)| name.starts_with("KICAD")).map(|(_, value)| value.clone());
        project_dir
            .chain(local_variables)
            .map(|dir| create_file_path(&dir))
            .find(|candidate| Path::new(candidate).exists())
            .map(|candidate| full_path(Path::new(&candidate)))
            .unwrap_or_default()
    }

    /// `SIM_LIB_MGR::ResolveLibraryPath`.
    pub fn resolve_library_path(&self, library_path: &str, reporter: &mut Reporter) -> String {
        let resolved = self.resolve_path(library_path);
        if !resolved.is_empty() && Path::new(&resolved).is_absolute() {
            return resolved;
        }
        let expanded = self.expand(library_path).replace('\\', "/");
        let path = Path::new(&expanded);
        if path.is_absolute() && path.exists() {
            return full_path(path);
        }
        let project_path = self.project_absolute_path(&expanded);
        if Path::new(&project_path).exists() {
            return project_path;
        }
        let spice_lib_dir = std::env::var("SPICE_LIB_DIR").unwrap_or_default();
        let spice_lib_path = if spice_lib_dir.is_empty() { None } else { Some(full_path(&Path::new(&spice_lib_dir).join(&expanded))) };
        if let Some(found) = spice_lib_path.as_ref().filter(|p| Path::new(p).exists()) {
            return found.clone();
        }
        match spice_lib_path.filter(|p| *p != project_path) {
            Some(spice_lib_path) => reporter.report(
                &format!("Simulation model library not found at '{project_path}' or '{spice_lib_path}'"),
                Severity::Undefined,
            ),
            None => reporter.report(&format!("Simulation model library not found at '{project_path}'"), Severity::Undefined),
        }
        library_path.to_string()
    }

    /// `SIM_LIB_MGR::ResolveEmbeddedLibraryPath`: a library that another library includes, relative to it.
    pub fn resolve_embedded_library_path(&self, lib_path: &str, relative_lib: &str, reporter: &mut Reporter) -> String {
        let mut full = lib_path.to_string();
        if !Path::new(lib_path).is_absolute() && !relative_lib.is_empty() {
            let relative = self.resolve_library_path(relative_lib, reporter);
            let dir = Path::new(&relative).parent().map(Path::to_path_buf).unwrap_or_default();
            full = full_path(&dir.join(lib_path));
        }
        if !Path::new(&full).exists() {
            full = lib_path.to_string();
        }
        self.resolve_library_path(&full, reporter)
    }

    /// `SIM_LIB_MGR::CreateModel( aSheetPath, aSymbol, aResolve, aDepth, ... )`: infers an R, L, C, V or I model
    /// when the fields name none.
    pub fn create_symbol_model(&mut self, input: SymbolModelInput, resolve: Resolve, depth: i32, reporter: &mut Reporter) -> Result<LibModel, SimError> {
        let SymbolModelInput { mut fields, prefix, mut unit_pin_numbers, mut lib_pin_numbers } = input;
        unit_pin_numbers.sort();
        let mut store_in_value = false;
        if let Some(inferred) = infer_sim_model(prefix, &unit_pin_numbers, &fields, resolve, depth, Notation::Si) {
            let mut set = |name: &str, text: &str| match fields.iter_mut().find(|f| f.name == name) {
                Some(field) => field.text = text.to_string(),
                None => fields.push(SimField::new(name, text)),
            };
            set(SIM_DEVICE_FIELD, &inferred.device_type);
            if !inferred.model_type.is_empty() {
                set(SIM_DEVICE_SUBTYPE_FIELD, &inferred.model_type);
            }
            set(SIM_PARAMS_FIELD, &inferred.model_params);
            set(SIM_PINS_FIELD, &inferred.pin_map);
            store_in_value = true;
        }
        std_sort::sort_by(&mut lib_pin_numbers, |a, b| str_num_cmp_ignore_case(a, b).is_lt());
        let mut model = self.create_model_from_fields(&fields, resolve, depth, &lib_pin_numbers, reporter)?;
        model.model.set_is_stored_in_value(store_in_value);
        Ok(model)
    }

    /// `SIM_LIB_MGR::CreateModel( aFields, aResolve, aDepth, aPins, aReporter )`.
    pub fn create_model_from_fields(
        &mut self,
        fields: &[SimField],
        resolve: Resolve,
        depth: i32,
        pins: &[String],
        reporter: &mut Reporter,
    ) -> Result<LibModel, SimError> {
        let library_path = get_field_value(Some(fields), LIBRARY_FIELD, resolve, depth);
        let base_model_name = get_field_value(Some(fields), NAME_FIELD, resolve, depth);
        if !library_path.is_empty() {
            return self.create_library_model(&library_path, &base_model_name, fields, resolve, depth, pins, reporter);
        }
        let model = SimModel::create_from_fields(fields, resolve, depth, pins, reporter);
        Ok(LibModel { name: base_model_name, model })
    }

    /// `SIM_LIB_MGR::CreateModel( aLibraryPath, aBaseModelName, ... )`.
    #[allow(clippy::too_many_arguments)]
    pub fn create_library_model(
        &mut self,
        library_path: &str,
        base_model_name: &str,
        fields: &[SimField],
        resolve: Resolve,
        depth: i32,
        pins: &[String],
        reporter: &mut Reporter,
    ) -> Result<LibModel, SimError> {
        let path = self.resolve_library_path(library_path, reporter);
        if !self.libraries.contains_key(&path) {
            let library = SimLibrary::create(&path, reporter, &mut |lib_path, relative_lib, reporter| {
                self.resolve_embedded_library_path(lib_path, relative_lib, reporter)
            })?;
            self.libraries.insert(path.clone(), library);
        }
        let library = &self.libraries[&path];
        let mut base_model: Option<Arc<SimModel>> = None;
        let model_name = if base_model_name.is_empty() {
            reporter.report(&format!("Error loading simulation model: no '{NAME_FIELD}' field"), Severity::Error);
            "unknown".to_string()
        } else {
            base_model = library.find_shared_model(base_model_name).cloned();
            if base_model.is_none() {
                reporter.report(
                    &format!("Error loading simulation model: could not find base model '{base_model_name}' in library '{path}'"),
                    Severity::Error,
                );
            }
            base_model_name.to_string()
        };
        let model = SimModel::create_with_base_and_fields(base_model.as_ref(), pins, fields, resolve, depth, reporter);
        Ok(LibModel { name: model_name, model })
    }
}
