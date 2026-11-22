// Port of KiCad 10.0.8 common/paths.cpp: GetStockDataPath, GetStockEDALibraryPath and the stock folders below them, and getWindowsKiCadRoot, for the install folder of Kelvin.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub struct Sources<'a> {
    pub env: &'a dyn Fn(&str) -> Option<OsString>,
    pub executable_directory: Option<PathBuf>,
}

pub fn process_sources<R>(use_sources: impl FnOnce(&Sources) -> R) -> R {
    let executable_directory = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf));
    use_sources(&Sources { env: &|name| std::env::var_os(name), executable_directory })
}

fn non_empty(sources: &Sources, name: &str) -> Option<OsString> {
    (sources.env)(name).filter(|value| !value.is_empty())
}

pub fn install_root(sources: &Sources) -> Option<PathBuf> {
    sources.executable_directory.as_deref()?.parent().map(Path::to_path_buf)
}

pub fn get_stock_data_path(sources: &Sources) -> Option<PathBuf> {
    if let Some(home) = non_empty(sources, "KICAD_STOCK_DATA_HOME") {
        return Some(PathBuf::from(home));
    }
    Some(install_root(sources)?.join("share").join("kicad"))
}

pub fn get_stock_eda_library_path(sources: &Sources) -> Option<PathBuf> {
    match non_empty(sources, "APPDIR") {
        Some(appdir) => Some(PathBuf::from(appdir).join("share").join("kicad")),
        None => get_stock_data_path(sources),
    }
}

fn below(base: Option<PathBuf>, folder: &str) -> Option<PathBuf> {
    base.map(|base| base.join(folder))
}

pub fn get_stock_symbols_path(sources: &Sources) -> Option<PathBuf> {
    below(get_stock_eda_library_path(sources), "symbols")
}

pub fn get_stock_footprints_path(sources: &Sources) -> Option<PathBuf> {
    below(get_stock_eda_library_path(sources), "footprints")
}

pub fn get_stock_design_blocks_path(sources: &Sources) -> Option<PathBuf> {
    below(get_stock_eda_library_path(sources), "blocks")
}

pub fn get_stock_3dmodels_path(sources: &Sources) -> Option<PathBuf> {
    below(get_stock_eda_library_path(sources), "3dmodels")
}

pub fn get_stock_scripting_path(sources: &Sources) -> Option<PathBuf> {
    below(get_stock_data_path(sources), "scripting")
}

pub fn get_stock_templates_path(sources: &Sources) -> Option<PathBuf> {
    below(get_stock_eda_library_path(sources), "template")
}

pub fn get_locale_data_path(sources: &Sources) -> Option<PathBuf> {
    below(get_stock_data_path(sources), "internat")
}

pub fn get_stock_plugins_path(sources: &Sources) -> Option<PathBuf> {
    let base = if cfg!(windows) { sources.executable_directory.clone().map(|directory| directory.join("scripting")) } else { get_stock_data_path(sources) };
    below(base, "plugins")
}

pub fn installed_stock_data_path() -> Option<PathBuf> {
    let stock = process_sources(get_stock_data_path)?;
    stock.is_dir().then_some(stock)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn resolved(environment: &[(&str, &str)], executable_directory: Option<&str>) -> Vec<Option<PathBuf>> {
        let variables: BTreeMap<String, OsString> = environment.iter().map(|(name, value)| ((*name).to_owned(), OsString::from(value))).collect();
        let sources = Sources { env: &|name| variables.get(name).cloned(), executable_directory: executable_directory.map(PathBuf::from) };
        vec![
            get_stock_data_path(&sources),
            get_stock_symbols_path(&sources),
            get_stock_footprints_path(&sources),
            get_stock_design_blocks_path(&sources),
            get_stock_3dmodels_path(&sources),
            get_stock_scripting_path(&sources),
            get_stock_templates_path(&sources),
            get_locale_data_path(&sources),
        ]
    }

    fn paths(base: &str, folders: [&str; 7]) -> Vec<Option<PathBuf>> {
        std::iter::once(base.to_owned()).chain(folders.iter().map(|folder| format!("{base}/{folder}"))).map(|path| Some(PathBuf::from(path))).collect()
    }

    #[test]
    fn the_stock_folders_lie_below_the_install_folder_of_the_program_and_do_not_need_a_kicad_install() {
        assert_eq!(
            resolved(&[], Some("/opt/kelvin/bin")),
            paths("/opt/kelvin/share/kicad", ["symbols", "footprints", "blocks", "3dmodels", "scripting", "template", "internat"]),
        );
    }

    #[test]
    fn the_stock_plugins_lie_below_the_scripting_folder_of_the_program_on_windows_and_below_the_stock_data_elsewhere() {
        let sources = Sources { env: &|_| None, executable_directory: Some(PathBuf::from("/opt/kelvin/bin")) };
        let expected = if cfg!(windows) { "/opt/kelvin/bin/scripting/plugins" } else { "/opt/kelvin/share/kicad/plugins" };
        assert_eq!(get_stock_plugins_path(&sources), Some(PathBuf::from(expected)));
    }

    #[test]
    fn the_stock_data_home_variable_and_the_appdir_variable_move_the_folders_as_in_kicad() {
        assert_eq!(
            resolved(&[("KICAD_STOCK_DATA_HOME", "/data/stock")], Some("/opt/kelvin/bin")),
            paths("/data/stock", ["symbols", "footprints", "blocks", "3dmodels", "scripting", "template", "internat"]),
        );
        let moved = resolved(&[("APPDIR", "/tmp/image")], Some("/opt/kelvin/bin"));
        assert_eq!(moved[0], Some(PathBuf::from("/opt/kelvin/share/kicad")));
        assert_eq!(moved[1], Some(PathBuf::from("/tmp/image/share/kicad/symbols")));
        assert_eq!(moved[5], Some(PathBuf::from("/opt/kelvin/share/kicad/scripting")));
        assert_eq!(resolved(&[("KICAD_STOCK_DATA_HOME", "")], None), vec![None; 8]);
    }
}
