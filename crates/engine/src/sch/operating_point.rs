// Port of KiCad 10.0.8 eeschema/sch_symbol.cpp: the operating point tokens of SCH_SYMBOL::ResolveTextVar before a
// simulation, where SCHEMATIC::GetOperatingPoint (eeschema/schematic.cpp) has no results and gives "--".

use std::collections::BTreeMap;
use std::path::Path;

use crate::sch::symbol::Symbol;
use crate::sim::Reporter;
use crate::sim::lib_mgr::{SimLibMgr, SymbolModelInput, sim_environment};
use crate::sim::model::Resolve;

/// The pin group of `^OP(:[^.]*)?(.([0-9])?([a-zA-Z]*))?$`, the operating point token of `SCH_SYMBOL::ResolveTextVar`;
/// `None` when the token does not match.
pub fn operating_point_pin(token: &str) -> Option<&str> {
    let rest = token.strip_prefix("OP")?;
    let pin_end = if rest.starts_with(':') { rest.find('.').unwrap_or(rest.len()) } else { 0 };
    let (pin, rest) = rest.split_at(pin_end);
    let mut chars = rest.chars();
    if chars.next().is_none() {
        return Some(pin);
    }
    let rest = chars.as_str();
    let rest = rest.strip_prefix(|c: char| c.is_ascii_digit()).unwrap_or(rest);
    rest.chars().all(|c| c.is_ascii_alphabetic()).then_some(pin)
}

/// The project whose libraries the simulation model of a symbol reads, as `SIM_LIB_MGR( &schematic->Project() )`.
pub struct SimProject<'a> {
    pub dir: Option<&'a Path>,
    pub text_vars: &'a BTreeMap<String, String>,
}

/// The shown text of an operating point token whose pin group is `pin`. The symbol and its power give "--". A pin
/// gives "--" when it is the symbol pin of a pin of the symbol's simulation model, by name or by number in any case,
/// and "?" otherwise. `input` builds the input of `SIM_LIB_MGR::CreateModel( aPath, aSymbol, true, aDepth + 1 )`.
pub fn shown_operating_point<'s>(
    symbol: &Symbol,
    pin: &str,
    input: impl FnOnce() -> SymbolModelInput<'s>,
    resolve: Resolve,
    depth: i32,
    project: &SimProject,
) -> String {
    let pin = pin.to_lowercase();
    let Some(wanted) = pin.strip_prefix(':').filter(|pin| *pin != "power") else { return "--".to_string() };
    let mut lib_mgr = SimLibMgr::new(project.dir.map(Path::to_path_buf), sim_environment(project.text_vars, project.dir));
    let Ok(model) = lib_mgr.create_symbol_model(input(), resolve, depth + 1, &mut Reporter::default()) else { return "?".to_string() };
    let is_model_pin = model.model.get_pins().iter().any(|model_pin| {
        symbol.pins.iter().find(|symbol_pin| symbol_pin.number == model_pin.symbol_pin_number).is_some_and(|symbol_pin| {
            let name = if symbol_pin.alt.is_empty() { &symbol_pin.base_name } else { &symbol_pin.alt };
            name.to_lowercase() == wanted || symbol_pin.number.to_lowercase() == wanted
        })
    });
    if is_model_pin { "--" } else { "?" }.to_string()
}
