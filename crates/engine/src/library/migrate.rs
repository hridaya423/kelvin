// Port of KiCad 10.0.8 pcbnew/pcb_io/pcb_io_mgr.cpp and eeschema/sch_io/sch_io_mgr.cpp (ConvertLibrary), as the Migrate Libraries buttons of panel_fp_lib_table.cpp and panel_sym_lib_table.cpp call it.

use std::path::Path;

use crate::import::common::eeschema_jobs_handler::{self, SYMBOL_LIBRARY_PLUGINS};
use crate::import::common::pcbnew_jobs_handler::{self, LIBRARY_PLUGINS, LibraryPlugin};
use crate::import::common::wx_log::WxLog;
use crate::import::kicad_legacy;
use crate::pcb::export::Reporter;
use crate::sch::legacy_lib::LegacyLibCache;
use crate::sch::write_symbol_lib;

pub struct Migration {
    pub done: bool,
    pub messages: Vec<String>,
}

const LEGACY_FOOTPRINTS: LibraryPlugin = LibraryPlugin {
    name: "Legacy",
    can_read_library: |path| path.is_file() && path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("mod")),
    footprint_enumerate: |path, _| kicad_legacy::library::footprint_enumerate(path).map_err(|error| error.0),
    footprint_load: |path, name, _| kicad_legacy::library::footprint_load(path, name).map_err(|error| error.0),
};

pub fn migrate_footprint_library(old_path: &Path, new_path: &Path) -> Migration {
    let plugin = std::iter::once(&LEGACY_FOOTPRINTS).chain(LIBRARY_PLUGINS).find(|plugin| (plugin.can_read_library)(old_path));
    let Some(plugin) = plugin else { return Migration { done: false, messages: vec![format!("No plugin reads '{}'.", old_path.display())] } };
    let mut reporter = Reporter::default();
    let done = pcbnew_jobs_handler::convert_library(plugin, old_path, new_path, &mut reporter);
    Migration { done, messages: reporter.messages.into_iter().map(|(_, message)| message.trim_end().to_owned()).collect() }
}

pub fn migrate_symbol_library(old_path: &Path, new_path: &Path) -> Migration {
    let legacy = old_path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("lib"));
    if legacy {
        let converted = LegacyLibCache::load(old_path).map_err(|error| error.to_string()).and_then(|cache| {
            std::fs::write(new_path, crate::jobs::upgrade::text_mode(&write_symbol_lib(&cache.convert()))).map_err(|error| error.to_string())
        });
        return match converted {
            Ok(()) => Migration { done: true, messages: Vec::new() },
            Err(message) => Migration { done: false, messages: vec![message] },
        };
    }
    let Some(plugin) = SYMBOL_LIBRARY_PLUGINS.iter().find(|plugin| (plugin.can_read_library)(old_path)) else {
        return Migration { done: false, messages: vec![format!("No plugin reads '{}'.", old_path.display())] };
    };
    let mut log = WxLog::default();
    let done = eeschema_jobs_handler::convert_library(plugin, old_path, new_path, &mut log);
    Migration { done, messages: log.lines }
}
