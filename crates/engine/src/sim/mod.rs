// Port of KiCad 10.0.8 eeschema/sim: simulation values, models, SPICE libraries and the SPICE netlist generators.

pub mod behavioral;
pub mod generator;
pub mod ibis;
pub mod ideal;
pub mod kibis;
pub mod infer;
pub mod l_mutual;
pub mod library;
pub mod lib_mgr;
pub mod migrate;
pub mod model;
pub mod ngspice;
pub mod ngspice_data;
pub mod peg;
pub mod r_pot;
pub mod raw_spice;
pub mod serializer;
pub mod simulator;
pub mod source;
pub mod spice;
pub mod spice_grammar;
pub mod spice_model_parser;
pub mod spice_value;
pub mod subckt;
pub mod switch;
#[cfg(test)]
mod tests;
pub mod tline;
pub mod types;
pub mod value;
pub mod xspice_parser;

/// `IO_ERROR` as the simulation code throws it.
#[derive(Debug, Clone, PartialEq)]
pub struct SimError(pub String);

impl std::fmt::Display for SimError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SimError {}

/// `SEVERITY` of a report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Undefined,
    Info,
    Action,
    Warning,
    Error,
}

/// A `REPORTER` that keeps its messages (`WX_STRING_REPORTER`); `NULL_REPORTER` is one whose messages nobody reads.
#[derive(Debug, Clone, Default)]
pub struct Reporter {
    pub messages: Vec<(Severity, String)>,
}

impl Reporter {
    pub fn report(&mut self, text: &str, severity: Severity) {
        self.messages.push((severity, text.to_string()));
    }

    pub fn has_message(&self) -> bool {
        !self.messages.is_empty()
    }

    /// `HasMessageOfSeverity( RPT_SEVERITY_UNDEFINED | RPT_SEVERITY_ERROR )`.
    pub fn has_error(&self) -> bool {
        self.messages.iter().any(|(severity, _)| matches!(severity, Severity::Undefined | Severity::Error))
    }

    pub fn text(&self) -> String {
        self.messages.iter().map(|(_, m)| m.as_str()).collect::<Vec<_>>().join("\n")
    }
}
