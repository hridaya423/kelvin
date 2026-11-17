// Port of KiCad 10.0.8 eeschema/netlist_exporters/netlist_generator.cpp.

use std::path::Path;

use crate::jobs::SchNetlistFormat;

pub fn export_file(_file: &Path, _format: SchNetlistFormat) -> Result<String, String> {
    Err("not implemented yet".to_string())
}
