// Port of KiCad 10.0.8 eeschema/sim/kibis/ibis_parser.cpp (IbisParser).

use crate::sim::{Reporter, Severity};

use super::ibis_types::*;

/// `isspace` in the C locale; a byte above 127 is not a space.
fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// `IbisParser::compareIbisWord`: equal lengths and equal bytes after `tolower`.
pub fn compare_ibis_word(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// `std::stod`: the number that `strtod` reads at the start of `text` and the bytes it used; `None` where `stod`
/// throws (nothing read, or out of range).
fn stod(text: &str) -> Option<(f64, usize)> {
    let bytes = text.as_bytes();
    let start = bytes.iter().take_while(|&&b| is_space(b)).count();
    let mut at = start;
    if matches!(bytes.get(at), Some(b'+' | b'-')) {
        at += 1;
    }
    let rest = text[at..].to_ascii_lowercase();
    for word in ["infinity", "inf", "nan"] {
        if rest.starts_with(word) {
            let end = at + word.len();
            let value: f64 = text[start..end].to_ascii_lowercase().parse().ok()?;
            return Some((value, end));
        }
    }
    let digits = |from: usize| bytes[from..].iter().take_while(|b| b.is_ascii_digit()).count();
    let int_digits = digits(at);
    at += int_digits;
    let mut frac_digits = 0;
    if bytes.get(at) == Some(&b'.') {
        frac_digits = digits(at + 1);
        if int_digits + frac_digits > 0 {
            at += 1 + frac_digits;
        }
    }
    if int_digits + frac_digits == 0 {
        return None;
    }
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        let mut exp = at + 1;
        if matches!(bytes.get(exp), Some(b'+' | b'-')) {
            exp += 1;
        }
        let exp_digits = digits(exp);
        if exp_digits > 0 {
            at = exp + exp_digits;
        }
    }
    let literal = &text[start..at];
    let value: f64 = literal.parse().ok()?;
    let nonzero = literal.split(['e', 'E']).next().is_some_and(|mantissa| mantissa.bytes().any(|b| (b'1'..=b'9').contains(&b)));
    if value.is_infinite() || (value == 0.0 && nonzero) {
        return None;
    }
    Some((value, at))
}

/// `std::stoi`: the integer that `strtol` reads in base 10 and the bytes it used; `None` where `stoi` throws.
fn stoi(text: &str) -> Option<(i32, usize)> {
    let bytes = text.as_bytes();
    let start = bytes.iter().take_while(|&&b| is_space(b)).count();
    let mut at = start;
    if matches!(bytes.get(at), Some(b'+' | b'-')) {
        at += 1;
    }
    let count = bytes[at..].iter().take_while(|b| b.is_ascii_digit()).count();
    if count == 0 {
        return None;
    }
    let value: i64 = text[start..at + count].parse().unwrap_or(i64::MAX);
    i32::try_from(value).ok().map(|value| (value, at + count))
}

/// `(int) aDouble` of MSVC on x86-64 (`cvttsd2si`): NaN and values out of range give `INT_MIN`.
fn double_to_int(value: f64) -> i32 {
    if value.is_nan() || value >= 2147483648.0 || value < -2147483648.0 { i32::MIN } else { value as i32 }
}

/// `IbisParser::readString` on a string: `text` appended, then trailing white space removed by KiCad's loop, which
/// keeps one byte of a string that is all white space.
fn append_and_trim(dest: &mut String, text: &str) {
    dest.push_str(text);
    let bytes = dest.as_bytes();
    let len = bytes.len();
    if len < 1 {
        return;
    }
    let mut c = bytes[len - 1];
    let mut i = 0;
    while is_space(c) && i < len {
        c = bytes[len - 1 - i];
        i += 1;
    }
    let keep = len - i + 1;
    if keep < len {
        dest.truncate(keep);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IbisParserContinue {
    None,
    String,
    ComponentPackage,
    ComponentPinmapping,
    ComponentDiffpin,
    ComponentSeriesPinMapping,
    ComponentPin,
    Matrix,
    Modelselector,
    Model,
    ModelSpec,
    Submodel,
    SubmodelSpec,
    RxThresholds,
    AlgorithmicModel,
    AddSubmodel,
    IvTable,
    Waveform,
    Ramp,
    PackagemodelPins,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IbisParserContext {
    Header,
    Component,
    Modelselector,
    Model,
    Submodel,
    Packagemodel,
    PackagemodelModeldata,
    AlgorithmicModel,
    End,
}

/// The model or submodel that holds a table or a waveform.
#[derive(Debug, Clone, PartialEq)]
enum Owner {
    Model(usize),
    Submodel(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IvTableField {
    GndClamp,
    PowerClamp,
    Pullup,
    Pulldown,
    IssoPu,
    IssoPd,
    CompositeCurrent,
    GndPulse,
    PowerPulse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Matrix {
    Resistance,
    Capacitance,
    Inductance,
}

/// The string that a multi-line keyword continues (`m_continuingString`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StringTarget {
    HeaderFileName,
    HeaderSource,
    HeaderNotes,
    HeaderDisclaimer,
    HeaderCopyright,
    HeaderDate,
    ComponentManufacturer(usize),
    ComponentPackageModel(usize),
    PackageModelManufacturer(usize),
    PackageModelOem(usize),
    PackageModelDescription(usize),
}

/// An error that the parse cannot recover from: KiCad's `std::vector::at` throws `std::out_of_range` there.
struct OutOfRange;

/// `IbisParser`: reads an IBIS file into an `IbisFile`. The raw pointers of KiCad's parser to the item being read are
/// indices here.
pub struct IbisParser<'r> {
    reporter: &'r mut Reporter,
    line_counter: i64,
    comment_char: u8,
    buffer: Vec<u8>,
    buffer_index: usize,
    line_offset: usize,
    line_index: usize,
    line_length: usize,
    pub ibis_file: IbisFile,
    current_component: Option<usize>,
    current_model_selector: Option<usize>,
    current_model: Option<usize>,
    current_submodel: Option<String>,
    current_package_model: Option<usize>,
    current_matrix: Option<(usize, Matrix)>,
    current_matrix_row: i32,
    current_matrix_col: i32,
    current_iv_table: Option<(Owner, IvTableField)>,
    current_waveform: Option<(Owner, IbisWaveformType, usize)>,
    continuing_string: Option<StringTarget>,
    continue_: IbisParserContinue,
    context: IbisParserContext,
}

impl<'r> IbisParser<'r> {
    pub fn new(reporter: &'r mut Reporter) -> IbisParser<'r> {
        IbisParser {
            reporter,
            line_counter: 0,
            comment_char: b'|',
            buffer: Vec::new(),
            buffer_index: 0,
            line_offset: 0,
            line_index: 0,
            line_length: 0,
            ibis_file: IbisFile::default(),
            current_component: None,
            current_model_selector: None,
            current_model: None,
            current_submodel: None,
            current_package_model: None,
            current_matrix: None,
            current_matrix_row: 0,
            current_matrix_col: 0,
            current_iv_table: None,
            current_waveform: None,
            continuing_string: None,
            continue_: IbisParserContinue::None,
            context: IbisParserContext::Header,
        }
    }

    fn report(&mut self, message: &str, severity: Severity) {
        self.reporter.report(message, severity);
    }

    /// The byte at `offset` of the current line; the terminating 0 past the end of the file.
    fn at(&self, offset: usize) -> u8 {
        self.buffer.get(self.line_offset + offset).copied().unwrap_or(0)
    }

    /// `IbisParser::ParseFile` on the contents of a file. KIBIS turns the echo of each line (`m_parrot`) off, so it is
    /// not ported.
    pub fn parse_file(&mut self, file_name: &str) -> bool {
        let contents = match std::fs::read(file_name) {
            Ok(contents) => contents,
            Err(_) => {
                self.report(&format!("Cannot open file {file_name}"), Severity::Error);
                return false;
            }
        };
        self.buffer = contents;
        self.buffer.push(0);
        let size = self.buffer.len();
        self.line_counter = 0;
        self.buffer_index = 0;
        let mut status = true;
        while self.buffer_index < size && status {
            if !self.get_next_line() {
                self.report("Unexpected end of file. Missing [END] ?", Severity::Error);
                status = false;
            }
            if status && !self.on_new_line().unwrap_or(false) {
                self.report(&format!("Error on line {}", self.line_counter), Severity::Error);
                status = false;
            }
            if self.context == IbisParserContext::End {
                break;
            }
        }
        if status {
            let missing = self
                .ibis_file
                .models
                .iter()
                .flat_map(|model| &model.submodels)
                .find(|submodel| !self.ibis_file.submodels.contains_key(&submodel.name))
                .map(|submodel| submodel.name.clone());
            if let Some(name) = missing {
                self.report(&format!("{name} submodel not found."), Severity::Error);
                status = false;
            }
        }
        self.buffer.clear();
        status
    }

    fn skip_whitespaces(&mut self) {
        while is_space(self.at(self.line_index)) && self.line_index < self.line_length {
            self.line_index += 1;
        }
    }

    fn check_end_of_line(&mut self) -> bool {
        self.skip_whitespaces();
        if self.line_index < self.line_length {
            self.report("A line did not end properly.", Severity::Error);
            return false;
        }
        true
    }

    fn is_line_empty_from_cursor(&self) -> bool {
        let mut cursor = self.line_index;
        while is_space(self.at(cursor)) && cursor < self.line_length {
            cursor += 1;
        }
        cursor >= self.line_length
    }

    fn parse_dvdt(&mut self, dest: &mut Dvdt, text: &str) -> bool {
        if text == "NA" {
            dest.dv = NAN_NA;
            dest.dt = NAN_NA;
            return true;
        }
        let bytes = text.as_bytes();
        let mut i = 1;
        while i < bytes.len() && bytes[i] != b'/' {
            i += 1;
        }
        let mut status = true;
        if bytes.get(i) == Some(&b'/') {
            let (first, second) = (&text[..i], &text[i + 1..]);
            if !self.parse_double(&mut dest.dv, first) || !self.parse_double(&mut dest.dt, second) {
                status = false;
            }
        }
        status
    }

    fn read_dvdt(&mut self, dest: &mut Dvdt) -> bool {
        match self.read_word() {
            Some(word) => {
                if !self.parse_dvdt(dest, &word) {
                    self.report(&format!("{word} is not a valid dV/dt value."), Severity::Warning);
                    return false;
                }
                true
            }
            None => {
                self.report("A dV/dt value is missing.", Severity::Warning);
                false
            }
        }
    }

    /// `IbisParser::parseDouble` with its modifiers: a value such as `1.23e-12`, `1.23p` or `1.23pF`; `NA`.
    fn parse_double(&mut self, dest: &mut f64, text: &str) -> bool {
        self.skip_whitespaces();
        if text == "NA" {
            *dest = NAN_NA;
            return true;
        }
        let Some((mut result, size)) = stod(text) else {
            *dest = NAN_INVALID;
            return false;
        };
        if size < text.len() {
            result *= match text.as_bytes()[size] {
                b'T' => 1e12,
                b'G' => 1e9,
                b'M' => 1e6,
                b'k' => 1e3,
                b'm' => 1e-3,
                b'u' => 1e-6,
                b'n' => 1e-9,
                b'p' => 1e-12,
                b'f' => 1e-15,
                _ => 1.0,
            };
        }
        *dest = result;
        true
    }

    fn get_next_line(&mut self) -> bool {
        self.line_counter += 1;
        let tmp_index = self.buffer_index;
        self.line_offset = self.buffer_index;
        if self.buffer_index >= self.buffer.len() {
            return false;
        }
        let byte = |index: usize| self.buffer.get(index).copied().unwrap_or(0);
        let mut c = byte(self.buffer_index);
        self.buffer_index += 1;
        let mut i = 1;
        while c != self.comment_char && c != 0 && c != b'\n' && i < IBIS_MAX_LINE_LENGTH {
            c = byte(self.buffer_index);
            self.buffer_index += 1;
            i += 1;
        }
        if i == IBIS_MAX_LINE_LENGTH {
            self.report("Line exceeds maximum length.", Severity::Error);
            return false;
        }
        self.line_length = self.buffer_index - tmp_index - 1;
        self.line_index = 0;
        if c == self.comment_char {
            while c != 0 && c != b'\n' {
                c = self.buffer.get(self.buffer_index).copied().unwrap_or(0);
                self.buffer_index += 1;
            }
        }
        true
    }

    fn read_double(&mut self, dest: &mut f64) -> bool {
        match self.read_word() {
            Some(word) => {
                if !self.parse_double(dest, &word) {
                    self.report("Failed to read a double.", Severity::Warning);
                    return false;
                }
                true
            }
            None => {
                self.report("Failed to read a word.", Severity::Warning);
                false
            }
        }
    }

    fn read_int(&mut self, dest: &mut i32) -> bool {
        let Some(word) = self.read_word() else {
            self.report("Failed to read a word.", Severity::Warning);
            return false;
        };
        let mut status = true;
        let (result, size) = match stoi(&word) {
            Some((value, size)) => (f64::from(value), size),
            None if word == "NA" => (NAN_NA, 0),
            None => {
                status = false;
                (NAN_INVALID, 0)
            }
        };
        if size != word.len() {
            status = false;
            self.report("Number is not an integer", Severity::Warning);
        }
        *dest = double_to_int(result);
        status
    }

    /// `IbisParser::readWord`: the next run of bytes that are not white space, or `None` at the end of the line.
    fn read_word(&mut self) -> Option<String> {
        self.skip_whitespaces();
        let start = self.line_index;
        while !is_space(self.at(self.line_index)) && self.line_index < self.line_length {
            self.line_index += 1;
        }
        let word = String::from_utf8_lossy(&self.buffer[self.line_offset + start..self.line_offset + self.line_index]).into_owned();
        (!word.is_empty()).then_some(word)
    }

    /// `IbisParser::readString`: the rest of the line appended to `dest`.
    fn read_string(&mut self, dest: &mut String) -> bool {
        let start = self.line_index.min(self.line_length);
        let text = String::from_utf8_lossy(&self.buffer[self.line_offset + start..self.line_offset + self.line_length]).into_owned();
        self.line_index = self.line_index.max(self.line_length);
        append_and_trim(dest, &text);
        true
    }

    fn string_mut(&mut self, target: StringTarget) -> &mut String {
        let file = &mut self.ibis_file;
        match target {
            StringTarget::HeaderFileName => &mut file.header.file_name,
            StringTarget::HeaderSource => &mut file.header.source,
            StringTarget::HeaderNotes => &mut file.header.notes,
            StringTarget::HeaderDisclaimer => &mut file.header.disclaimer,
            StringTarget::HeaderCopyright => &mut file.header.copyright,
            StringTarget::HeaderDate => &mut file.header.date,
            StringTarget::ComponentManufacturer(index) => &mut file.components[index].manufacturer,
            StringTarget::ComponentPackageModel(index) => &mut file.components[index].package_model,
            StringTarget::PackageModelManufacturer(index) => &mut file.package_models[index].manufacturer,
            StringTarget::PackageModelOem(index) => &mut file.package_models[index].oem,
            StringTarget::PackageModelDescription(index) => &mut file.package_models[index].description,
        }
    }

    /// `IbisParser::storeString` into a string of the file.
    fn store_field(&mut self, target: StringTarget, multiline: bool) -> bool {
        let mut text = std::mem::take(self.string_mut(target));
        let status = self.store_string(&mut text, multiline);
        *self.string_mut(target) = text;
        self.continuing_string = Some(target);
        status
    }

    /// `IbisParser::storeString`.
    fn store_string(&mut self, dest: &mut String, multiline: bool) -> bool {
        self.skip_whitespaces();
        let mut status = self.read_string(dest);
        self.continue_ = if multiline { IbisParserContinue::String } else { IbisParserContinue::None };
        self.continuing_string = None;
        status &= self.check_end_of_line();
        status
    }

    fn change_comment_char(&mut self) -> bool {
        self.skip_whitespaces();
        let mut next = || {
            let c = self.at(self.line_index);
            self.line_index += 1;
            c
        };
        let mut c = next();
        let d = c;
        let valid = b"!\"#$%&'()*,:;<>?@\\^`{|}~";
        let mut invalid_char = false;
        if !valid.contains(&c) {
            invalid_char = true;
        }
        c = next();
        let mut word = Vec::new();
        while !is_space(c) && c != 0 && c != b'\n' {
            word.push(c);
            c = next();
        }
        while is_space(c) && c != 0 && c != b'\n' && c != d {
            c = next();
        }
        if invalid_char {
            self.report("New comment character is invalid.", Severity::Error);
        }
        if word != b"_char" {
            self.report("Invalid syntax. Should be |_char or &_char, etc...", Severity::Error);
            return false;
        }
        if !is_space(c) && c != d {
            self.report("No extra argument was expected", Severity::Error);
            return false;
        }
        self.comment_char = d;
        self.continue_ = IbisParserContinue::None;
        true
    }

    /// `IbisParser::getKeyword`: the keyword between `[` and `]` at the start of the line, with spaces as
    /// underscores; empty when the line does not start with `[`.
    fn get_keyword(&mut self) -> String {
        let mut keyword = Vec::new();
        if self.at(self.line_index) != b'[' {
            return String::new();
        }
        self.line_index += 1;
        let mut c = self.at(self.line_index);
        self.line_index += 1;
        while c != b']' && self.line_index < self.line_length {
            keyword.push(if c == b' ' { b'_' } else { c });
            c = self.at(self.line_index);
            self.line_index += 1;
        }
        String::from_utf8_lossy(&keyword).into_owned()
    }

    fn change_context(&mut self, keyword: &str) -> bool {
        let mut status = true;
        let reporter = &mut *self.reporter;
        match self.context {
            IbisParserContext::Header => status &= self.ibis_file.header.check(reporter),
            IbisParserContext::Component => status &= self.ibis_file.components[self.current_component.expect("a component")].check(reporter),
            IbisParserContext::Model => status &= self.ibis_file.models[self.current_model.expect("a model")].check(reporter),
            IbisParserContext::Submodel => {
                status &= self.ibis_file.submodels[self.current_submodel.as_ref().expect("a submodel")].check(reporter)
            }
            IbisParserContext::Modelselector => {}
            IbisParserContext::Packagemodel => {
                status &= self.ibis_file.package_models[self.current_package_model.expect("a package model")].check(reporter)
            }
            IbisParserContext::End => {
                reporter.report("Cannot change context after [END]", Severity::Info);
                status = false;
            }
            IbisParserContext::PackagemodelModeldata | IbisParserContext::AlgorithmicModel => {
                reporter.report("Changing context from an undefined context", Severity::Info)
            }
        }
        if compare_ibis_word(keyword, "End") || !status {
            self.context = IbisParserContext::End;
            return status;
        }
        if compare_ibis_word(keyword, "Component") {
            self.ibis_file.components.push(IbisComponent::default());
            let mut name = String::new();
            status &= self.store_string(&mut name, false);
            let index = self.ibis_file.components.len() - 1;
            self.ibis_file.components[index].name = name;
            self.current_component = Some(index);
            self.context = IbisParserContext::Component;
        } else if compare_ibis_word(keyword, "Model_Selector") {
            let mut selector = IbisModelSelector::default();
            status &= self.store_string(&mut selector.name, false);
            self.ibis_file.model_selectors.push(selector);
            self.current_model_selector = Some(self.ibis_file.model_selectors.len() - 1);
            self.context = IbisParserContext::Modelselector;
            self.continue_ = IbisParserContinue::Modelselector;
        } else if compare_ibis_word(keyword, "Model") {
            let mut model = IbisModel::default();
            model.temperature_range.value = [50.0, 0.0, 100.0];
            status &= self.store_string(&mut model.name, false);
            self.ibis_file.models.push(model);
            self.current_model = Some(self.ibis_file.models.len() - 1);
            self.context = IbisParserContext::Model;
            self.continue_ = IbisParserContinue::Model;
        } else if compare_ibis_word(keyword, "Submodel") {
            let mut submodel = IbisSubmodel::default();
            status &= self.store_string(&mut submodel.name, false);
            let name = submodel.name.clone();
            if self.ibis_file.submodels.contains_key(&name) {
                self.report(&format!("Submodel name is not unique: {name}"), Severity::Error);
                status = false;
            } else {
                self.ibis_file.submodels.insert(name.clone(), submodel);
            }
            self.current_submodel = Some(name);
            self.context = IbisParserContext::Submodel;
            self.continue_ = IbisParserContinue::Submodel;
        } else if compare_ibis_word(keyword, "Define_Package_Model") {
            let mut package_model = IbisPackageModel::default();
            status &= self.store_string(&mut package_model.name, false);
            self.ibis_file.package_models.push(package_model);
            self.current_package_model = Some(self.ibis_file.package_models.len() - 1);
            self.context = IbisParserContext::Packagemodel;
        } else if compare_ibis_word(keyword, "End_Package_Model") {
            self.context = if self.current_component.is_some() { IbisParserContext::Component } else { IbisParserContext::Header };
            self.continue_ = IbisParserContinue::None;
        } else {
            status = false;
            let context = match self.context {
                IbisParserContext::Header => "HEADER",
                IbisParserContext::Component => "COMPONENT",
                IbisParserContext::Modelselector => "MODEL_SELECTOR",
                IbisParserContext::Model => "MODEL",
                IbisParserContext::Packagemodel => "PACKAGE_MODEL",
                IbisParserContext::PackagemodelModeldata => "PACKAGE_MODEL_MODEL_DATA",
                _ => "???",
            };
            self.report(&format!("Unknown keyword in {context} context: {keyword}"), Severity::Error);
        }
        status
    }

    fn read_ramp_dvdt(&mut self, dest: &mut DvdtTypMinMax) -> bool {
        let mut status = true;
        for corner in [IbisCorner::Typ, IbisCorner::Min, IbisCorner::Max] {
            status &= self.read_dvdt(&mut dest.value[corner as usize]);
        }
        status
    }

    fn ramp_mut(&mut self) -> &mut IbisRamp {
        match self.context {
            IbisParserContext::Model => &mut self.ibis_file.models[self.current_model.expect("a model")].ramp,
            IbisParserContext::Submodel => {
                let name = self.current_submodel.as_ref().expect("a submodel");
                &mut self.ibis_file.submodels.get_mut(name).expect("the current submodel").ramp
            }
            _ => unreachable!("a ramp is read in a model or a submodel"),
        }
    }

    fn read_ramp(&mut self) -> bool {
        self.continue_ = IbisParserContinue::Ramp;
        let mut ramp = *self.ramp_mut();
        let mut status = true;
        if !self.read_numeric_subparam("R_load", &mut ramp.r_load) {
            if let Some(word) = self.read_word() {
                if word == "dV/dt_r" {
                    status &= self.read_ramp_dvdt(&mut ramp.rising);
                } else if word == "dV/dt_f" {
                    status &= self.read_ramp_dvdt(&mut ramp.falling);
                } else {
                    self.report("Invalid ramp data", Severity::Error);
                    status = false;
                }
            }
        }
        *self.ramp_mut() = ramp;
        status
    }

    fn read_add_submodel(&mut self) -> bool {
        self.continue_ = IbisParserContinue::AddSubmodel;
        self.skip_whitespaces();
        if self.line_index < self.line_length {
            let Some(name) = self.read_word() else {
                self.report("The submodel name is missing.", Severity::Info);
                return false;
            };
            let Some(word) = self.read_word() else {
                self.report("The submodel mode is missing.", Severity::Info);
                return false;
            };
            let mode = match word.as_str() {
                "All" => IbisSubmodelMode::All,
                "Driving" => IbisSubmodelMode::Driving,
                "Non-Driving" => IbisSubmodelMode::NonDriving,
                _ => {
                    self.report(&format!("{word} is not a recognised submodel mode."), Severity::Warning);
                    return false;
                }
            };
            let model = self.current_model.expect("a model");
            self.ibis_file.models[model].submodels.push(IbisAddedSubmodel { name, mode });
        }
        true
    }

    fn parse_model(&mut self, keyword: &str) -> bool {
        let model = self.current_model.expect("a model");
        let owner = Owner::Model(model);
        let value_of = |name: &str| -> Option<fn(&mut IbisModel) -> &mut TypMinMaxValue> {
            let fields: [(&str, fn(&mut IbisModel) -> &mut TypMinMaxValue); 10] = [
                ("Voltage_Range", |m| &mut m.voltage_range),
                ("Temperature_Range", |m| &mut m.temperature_range),
                ("Pullup_Reference", |m| &mut m.pullup_reference),
                ("Pulldown_Reference", |m| &mut m.pulldown_reference),
                ("POWER_Clamp_Reference", |m| &mut m.power_clamp_reference),
                ("GND_Clamp_Reference", |m| &mut m.gnd_clamp_reference),
                ("Rac", |m| &mut m.rac),
                ("Cac", |m| &mut m.cac),
                ("Rpower", |m| &mut m.rpower),
                ("Rgnd", |m| &mut m.rgnd),
            ];
            fields.into_iter().find(|(field, _)| compare_ibis_word(name, field)).map(|(_, get)| get)
        };
        let table = [
            ("GND_Clamp", IvTableField::GndClamp),
            ("POWER_Clamp", IvTableField::PowerClamp),
            ("Pulldown", IvTableField::Pulldown),
            ("Pullup", IvTableField::Pullup),
            ("ISSO_PD", IvTableField::IssoPd),
            ("ISSO_PU", IvTableField::IssoPu),
            ("Composite_Current", IvTableField::CompositeCurrent),
        ];
        if compare_ibis_word(keyword, "Voltage_Range") || compare_ibis_word(keyword, "Temperature_Range") {
            let get = value_of(keyword).expect("a model value");
            return self.read_model_value(model, get);
        }
        if let Some((_, field)) = table.iter().find(|(name, _)| compare_ibis_word(keyword, name)) {
            return self.read_iv_table_entry(owner, *field);
        }
        if compare_ibis_word(keyword, "Rising_Waveform") {
            return self.read_waveform(None, IbisWaveformType::Rising);
        }
        if compare_ibis_word(keyword, "Falling_Waveform") {
            return self.read_waveform(None, IbisWaveformType::Falling);
        }
        if compare_ibis_word(keyword, "Ramp") {
            return self.read_ramp();
        }
        if compare_ibis_word(keyword, "Model_Spec") {
            self.continue_ = IbisParserContinue::ModelSpec;
            return true;
        }
        if compare_ibis_word(keyword, "Receiver_Thresholds") {
            self.continue_ = IbisParserContinue::RxThresholds;
            return true;
        }
        if let Some(get) = value_of(keyword) {
            return self.read_model_value(model, get);
        }
        if compare_ibis_word(keyword, "Algorithmic_Model") {
            self.context = IbisParserContext::AlgorithmicModel;
            self.continue_ = IbisParserContinue::AlgorithmicModel;
            return true;
        }
        if compare_ibis_word(keyword, "Add_Submodel") {
            return self.read_add_submodel();
        }
        self.change_context(keyword)
    }

    fn read_model_value(&mut self, model: usize, get: fn(&mut IbisModel) -> &mut TypMinMaxValue) -> bool {
        let mut value = *get(&mut self.ibis_file.models[model]);
        let status = self.read_typ_min_max_value(&mut value);
        *get(&mut self.ibis_file.models[model]) = value;
        status
    }

    fn read_submodel_spec(&mut self) -> bool {
        self.continue_ = IbisParserContinue::SubmodelSpec;
        self.skip_whitespaces();
        let Some(subparam) = self.read_word() else { return true };
        let name = self.current_submodel.clone().expect("a submodel");
        let mut submodel = self.ibis_file.submodels[&name].clone();
        let status = match subparam.as_str() {
            "Off_delay" => self.read_typ_min_max_value(&mut submodel.off_delay),
            "V_trigger_r" => self.read_typ_min_max_value(&mut submodel.v_trigger_r),
            "V_trigger_f" => self.read_typ_min_max_value(&mut submodel.v_trigger_f),
            _ => {
                self.report(&format!("{subparam} is not a recognised Submodel Spec subparameter."), Severity::Error);
                false
            }
        };
        self.ibis_file.submodels.insert(name, submodel);
        status
    }

    fn parse_submodel(&mut self, keyword: &str) -> bool {
        let owner = Owner::Submodel(self.current_submodel.clone().expect("a submodel"));
        let table = [
            ("Pullup", IvTableField::Pullup),
            ("Pulldown", IvTableField::Pulldown),
            ("GND_Clamp", IvTableField::GndClamp),
            ("POWER_Clamp", IvTableField::PowerClamp),
            ("GND_Pulse", IvTableField::GndPulse),
            ("POWER_Pulse", IvTableField::PowerPulse),
        ];
        if compare_ibis_word(keyword, "Submodel_Spec") {
            self.read_submodel_spec()
        } else if let Some((_, field)) = table.iter().find(|(name, _)| compare_ibis_word(keyword, name)) {
            self.read_iv_table_entry(owner, *field)
        } else if compare_ibis_word(keyword, "Rising_Waveform") {
            self.read_waveform(None, IbisWaveformType::Rising)
        } else if compare_ibis_word(keyword, "Falling_Waveform") {
            self.read_waveform(None, IbisWaveformType::Falling)
        } else if compare_ibis_word(keyword, "Ramp") {
            self.read_ramp()
        } else {
            self.change_context(keyword)
        }
    }

    fn read_package_model_pins(&mut self) -> bool {
        self.continue_ = IbisParserContinue::PackagemodelPins;
        if let Some(word) = self.read_word() {
            let package_model = &mut self.ibis_file.package_models[self.current_package_model.expect("a package model")];
            let index = package_model.pins.len() as i32;
            package_model.pins.insert(word, index);
        }
        true
    }

    fn read_matrix_pin_index(&mut self) -> Option<i32> {
        let Some(word) = self.read_word() else {
            self.report("Missing pin name/number for matrix row.", Severity::Info);
            return None;
        };
        let package_model = &self.ibis_file.package_models[self.current_package_model.expect("a package model")];
        match package_model.pins.get(&word) {
            Some(&index) => Some(index),
            None => {
                self.report("Invalid pin name/number in matrix row.", Severity::Info);
                None
            }
        }
    }

    fn matrix_mut(&mut self, (package_model, matrix): (usize, Matrix)) -> &mut IbisMatrix {
        let package_model = &mut self.ibis_file.package_models[package_model];
        match matrix {
            Matrix::Resistance => &mut package_model.resistance_matrix,
            Matrix::Capacitance => &mut package_model.capacitance_matrix,
            Matrix::Inductance => &mut package_model.inductance_matrix,
        }
    }

    fn read_matrix_type(&mut self, matrix: Matrix) -> bool {
        let matrix = (self.current_package_model.expect("a package model"), matrix);
        self.current_matrix = Some(matrix);
        {
            let current = self.matrix_mut(matrix);
            current.matrix_type = IbisMatrixType::Undefined;
            current.rows = -1;
            current.cols = -1;
        }
        self.current_matrix_row = -1;
        self.current_matrix_col = -1;
        self.continue_ = IbisParserContinue::None;
        let Some(word) = self.read_word() else {
            self.report("The matrix type is missing.", Severity::Error);
            return false;
        };
        let matrix_type = if compare_ibis_word(&word, "Banded_matrix") {
            IbisMatrixType::Banded
        } else if compare_ibis_word(&word, "Full_matrix") {
            IbisMatrixType::Full
        } else if compare_ibis_word(&word, "Sparse_matrix") {
            IbisMatrixType::Sparse
        } else {
            self.report(&word, Severity::Warning);
            return false;
        };
        let num_pins = self.ibis_file.package_models[self.current_package_model.expect("a package model")].number_of_pins;
        let current = self.matrix_mut(matrix);
        current.matrix_type = matrix_type;
        if matrix_type != IbisMatrixType::Banded {
            current.rows = num_pins;
            current.cols = num_pins;
            current.data.resize((num_pins * num_pins).max(0) as usize, 0.0);
        }
        true
    }

    fn read_matrix_bandwidth(&mut self) -> bool {
        let unexpected = match self.current_matrix {
            None => true,
            Some(matrix) => {
                let current = self.matrix_mut(matrix);
                current.matrix_type != IbisMatrixType::Banded || current.cols > 0
            }
        };
        if unexpected {
            self.report("Unexpected [Bandwidth] keyword.", Severity::Error);
            return false;
        }
        let mut bandwidth = 0;
        let status = self.read_int(&mut bandwidth);
        if status {
            if bandwidth < 0 {
                self.report("Matrix bandwidth must be >= 0.", Severity::Error);
                return false;
            }
            let num_pins = self.ibis_file.package_models[self.current_package_model.expect("a package model")].number_of_pins;
            let current = self.matrix_mut(self.current_matrix.expect("a matrix"));
            current.rows = num_pins;
            current.cols = 1 + bandwidth;
            current.data.resize((num_pins * (1 + bandwidth)).max(0) as usize, 0.0);
        }
        status
    }

    fn read_matrix_row(&mut self) -> bool {
        let unexpected = match self.current_matrix {
            None => true,
            Some(matrix) => self.matrix_mut(matrix).rows < 0,
        };
        if unexpected {
            self.report("Unexpected [Row] keyword.", Severity::Error);
            return false;
        }
        let Some(index) = self.read_matrix_pin_index() else { return false };
        self.current_matrix_row = index;
        let full = self.matrix_mut(self.current_matrix.expect("a matrix")).matrix_type == IbisMatrixType::Full;
        self.current_matrix_col = if full { index } else { 0 };
        self.continue_ = IbisParserContinue::Matrix;
        true
    }

    fn read_matrix_banded_or_full(&mut self) -> bool {
        let values = self.read_table_line();
        let matrix = self.current_matrix.expect("a matrix");
        for value in values {
            let cols = self.matrix_mut(matrix).cols;
            if self.current_matrix_col >= cols {
                self.report("Too much data for this matrix row.", Severity::Error);
                return false;
            }
            let index = self.current_matrix_row * cols + self.current_matrix_col;
            if index < 0 || index as usize >= self.matrix_mut(matrix).data.len() {
                self.report("Element location is outside the matrix.", Severity::Error);
                return false;
            }
            let mut element = self.matrix_mut(matrix).data[index as usize];
            let parsed = self.parse_double(&mut element, &value);
            self.matrix_mut(matrix).data[index as usize] = element;
            if !parsed {
                self.report("Failed to read a matrix element.", Severity::Error);
                return false;
            }
            self.current_matrix_col += 1;
        }
        true
    }

    fn read_matrix_sparse(&mut self) -> bool {
        let Some(mut index) = self.read_matrix_pin_index() else {
            self.report("Failed to read a matrix pin name.", Severity::Error);
            return false;
        };
        let mut value = 0.0;
        if !self.read_double(&mut value) {
            self.report("Failed to read a matrix element.", Severity::Error);
            return false;
        }
        let matrix = self.current_matrix.expect("a matrix");
        index += self.current_matrix_row * self.matrix_mut(matrix).cols;
        if index < 0 || index as usize >= self.matrix_mut(matrix).data.len() {
            self.report("Element location is outside the matrix.", Severity::Error);
            return false;
        }
        self.matrix_mut(matrix).data[index as usize] = value;
        true
    }

    fn read_matrix_data(&mut self) -> bool {
        let Some(matrix) = self.current_matrix else { return false };
        match self.matrix_mut(matrix).matrix_type {
            IbisMatrixType::Banded | IbisMatrixType::Full => self.read_matrix_banded_or_full(),
            IbisMatrixType::Sparse => self.read_matrix_sparse(),
            IbisMatrixType::Undefined => false,
        }
    }

    fn parse_package_model_model_data(&mut self, keyword: &str) -> bool {
        if compare_ibis_word(keyword, "Resistance_Matrix") {
            self.read_matrix_type(Matrix::Resistance)
        } else if compare_ibis_word(keyword, "Capacitance_Matrix") {
            self.read_matrix_type(Matrix::Capacitance)
        } else if compare_ibis_word(keyword, "Inductance_Matrix") {
            self.read_matrix_type(Matrix::Inductance)
        } else if compare_ibis_word(keyword, "Bandwidth") {
            self.read_matrix_bandwidth()
        } else if compare_ibis_word(keyword, "Row") {
            self.read_matrix_row()
        } else if compare_ibis_word(keyword, "End_Model_Data") {
            self.context = IbisParserContext::Packagemodel;
            self.continue_ = IbisParserContinue::None;
            true
        } else {
            self.change_context(keyword)
        }
    }

    fn parse_package_model(&mut self, keyword: &str) -> bool {
        let index = self.current_package_model.expect("a package model");
        if compare_ibis_word(keyword, "Manufacturer") {
            self.store_field(StringTarget::PackageModelManufacturer(index), false)
        } else if compare_ibis_word(keyword, "OEM") {
            self.store_field(StringTarget::PackageModelOem(index), false)
        } else if compare_ibis_word(keyword, "Description") {
            self.store_field(StringTarget::PackageModelDescription(index), false)
        } else if compare_ibis_word(keyword, "Number_of_Pins") {
            let mut pins = self.ibis_file.package_models[index].number_of_pins;
            let status = self.read_int(&mut pins);
            self.ibis_file.package_models[index].number_of_pins = pins;
            status
        } else if compare_ibis_word(keyword, "Pin_Numbers") {
            self.read_package_model_pins()
        } else if compare_ibis_word(keyword, "Model_Data") {
            self.context = IbisParserContext::PackagemodelModeldata;
            self.continue_ = IbisParserContinue::None;
            true
        } else {
            self.change_context(keyword)
        }
    }

    fn read_model_selector(&mut self) -> bool {
        let Some(model_name) = self.read_word() else { return false };
        let mut entry = IbisModelSelectorEntry { model_name, model_description: String::new() };
        let status = self.read_string(&mut entry.model_description);
        self.ibis_file.model_selectors[self.current_model_selector.expect("a model selector")].models.push(entry);
        status
    }

    /// `IbisParser::readNumericSubparam`: `name = value` at the start of the line; the cursor stays where it was when
    /// the line holds another subparameter.
    fn read_numeric_subparam(&mut self, subparam: &str, dest: &mut f64) -> bool {
        if subparam.len() >= self.line_length {
            return false;
        }
        let old_index = self.line_index;
        self.line_index = subparam.len();
        if &self.buffer[self.line_offset..self.line_offset + subparam.len()] != subparam.as_bytes() {
            self.line_index = old_index;
            return false;
        }
        self.skip_whitespaces();
        let mut status = self.at(self.line_index) == b'=';
        self.line_index += 1;
        if status {
            self.skip_whitespaces();
            status &= self.read_double(dest);
        }
        if !status {
            self.line_index = old_index;
        }
        status
    }

    fn read_typ_min_max_value(&mut self, dest: &mut TypMinMaxValue) -> bool {
        self.skip_whitespaces();
        if !self.read_double(&mut dest.value[IbisCorner::Typ as usize]) {
            self.report("Typ-Min-Max Values requires at least Typ.", Severity::Error);
            return false;
        }
        self.read_double(&mut dest.value[IbisCorner::Min as usize]);
        self.read_double(&mut dest.value[IbisCorner::Max as usize]);
        true
    }

    /// `IbisParser::readTypMinMaxValueSubparam`: `name` and a space at the start of the line, then the values. The
    /// cursor is left at the start of the line otherwise.
    fn read_typ_min_max_value_subparam(&mut self, subparam: &str, dest: &mut TypMinMaxValue) -> bool {
        self.line_index = 0;
        if subparam.len() >= self.line_length {
            return false;
        }
        self.line_index = subparam.len();
        let name_matches = &self.buffer[self.line_offset..self.line_offset + subparam.len()] == subparam.as_bytes();
        if self.at(self.line_index) == b' ' && name_matches {
            self.read_typ_min_max_value(dest);
            true
        } else {
            false
        }
    }

    fn read_model(&mut self) -> bool {
        let Some(subparam) = self.read_word() else { return true };
        if self.continue_ != IbisParserContinue::Model {
            self.report("Continued reading a model that did not begin. ( internal error )", Severity::Error);
            return false;
        }
        let index = self.current_model.expect("a model");
        let mut model = std::mem::take(&mut self.ibis_file.models[index]);
        let status = self.read_model_line(&subparam, &mut model);
        self.ibis_file.models[index] = model;
        self.continue_ = IbisParserContinue::Model;
        status
    }

    fn read_model_line(&mut self, subparam: &str, model: &mut IbisModel) -> bool {
        if subparam.starts_with("Model_type") {
            let Some(word) = self.read_word() else {
                self.report("Internal Error while reading model_type", Severity::Error);
                return false;
            };
            let types = [
                ("Input", IbisModelType::InputStd),
                ("Output", IbisModelType::Output),
                ("I/O", IbisModelType::Io),
                ("3-state", IbisModelType::ThreeState),
                ("Open_drain", IbisModelType::OpenDrain),
                ("I/O_Open_drain", IbisModelType::IoOpenDrain),
                ("Open_sink", IbisModelType::OpenSink),
                ("I/O_open_sink", IbisModelType::IoOpenSink),
                ("Open_source", IbisModelType::OpenSource),
                ("I/O_open_source", IbisModelType::IoOpenSource),
                ("Input_ECL", IbisModelType::InputEcl),
                ("Output_ECL", IbisModelType::OutputEcl),
                ("I/O_ECL", IbisModelType::IoEcl),
                ("3-state_ECL", IbisModelType::ThreeStateEcl),
                ("Terminator", IbisModelType::Terminator),
                ("Series", IbisModelType::Series),
                ("Series_switch", IbisModelType::SeriesSwitch),
            ];
            match types.iter().find(|(name, _)| compare_ibis_word(&word, name)) {
                Some((_, model_type)) => model.model_type = *model_type,
                None => {
                    self.report(&format!("Unknown Model_type {word}"), Severity::Error);
                    return false;
                }
            }
            return true;
        }
        if subparam == "Enable" {
            let Some(word) = self.read_word() else {
                self.report("Internal Error while reading Enable", Severity::Error);
                return false;
            };
            match word.as_str() {
                "Active-High" => model.enable = IbisModelEnable::ActiveHigh,
                "Active-Low" => model.enable = IbisModelEnable::ActiveLow,
                _ => {
                    self.report(&format!("Unknown Enable: {word}"), Severity::Error);
                    return false;
                }
            }
            return true;
        }
        if subparam == "Polarity" {
            let Some(word) = self.read_word() else {
                self.report("Internal Error while reading Enable", Severity::Error);
                return false;
            };
            match word.as_str() {
                "Inverting" => model.polarity = IbisModelPolarity::Inverting,
                "Non-Inverting" => model.polarity = IbisModelPolarity::NonInverting,
                _ => {
                    self.report(&format!("Unknown polarity {word}"), Severity::Error);
                    return false;
                }
            }
            return true;
        }
        let numeric: [(&str, &mut f64); 6] = [
            ("Vinl", &mut model.vinl),
            ("Vinh", &mut model.vinh),
            ("Vref", &mut model.vref),
            ("Rref", &mut model.rref),
            ("Cref", &mut model.cref),
            ("Vmeas", &mut model.vmeas),
        ];
        for (name, dest) in numeric {
            if self.read_numeric_subparam(name, dest) {
                return true;
            }
        }
        let values: [(&str, &mut TypMinMaxValue); 5] = [
            ("C_comp", &mut model.c_comp),
            ("C_comp_gnd_clamp", &mut model.c_comp_gnd_clamp),
            ("C_comp_power_clamp", &mut model.c_comp_power_clamp),
            ("C_comp_pullup", &mut model.c_comp_pullup),
            ("C_comp_pulldown", &mut model.c_comp_pulldown),
        ];
        for (name, dest) in values {
            if self.read_typ_min_max_value_subparam(name, dest) {
                return true;
            }
        }
        false
    }

    fn read_submodel(&mut self) -> bool {
        let Some(subparam) = self.read_word() else { return true };
        if subparam != "Submodel_type" {
            self.report(&format!("{subparam} is not a recognised Submodel subparameter."), Severity::Error);
            return false;
        }
        let Some(word) = self.read_word() else {
            self.report("The Submodel_type value is missing.", Severity::Error);
            return false;
        };
        let submodel_type = match word.as_str() {
            "Dynamic_clamp" => IbisSubmodelType::DynamicClamp,
            "Bus_hold" => IbisSubmodelType::BusHold,
            "Fall_back" => IbisSubmodelType::FallBack,
            _ => {
                self.report(&format!("{word} is not a recognised submodel type."), Severity::Error);
                return false;
            }
        };
        let name = self.current_submodel.as_ref().expect("a submodel");
        self.ibis_file.submodels.get_mut(name).expect("the current submodel").submodel_type = submodel_type;
        true
    }

    fn parse_header(&mut self, keyword: &str) -> bool {
        if compare_ibis_word(keyword, "IBIS_Ver") {
            let mut version = self.ibis_file.header.ibis_version;
            let status = self.read_double(&mut version);
            self.ibis_file.header.ibis_version = version;
            status
        } else if compare_ibis_word(keyword, "Comment_char") {
            self.change_comment_char()
        } else if compare_ibis_word(keyword, "File_Name") {
            self.store_field(StringTarget::HeaderFileName, false)
        } else if compare_ibis_word(keyword, "File_Rev") {
            let mut revision = self.ibis_file.header.file_revision;
            let status = self.read_double(&mut revision);
            self.ibis_file.header.file_revision = revision;
            status
        } else if compare_ibis_word(keyword, "Source") {
            self.store_field(StringTarget::HeaderSource, true)
        } else if compare_ibis_word(keyword, "Notes") {
            self.store_field(StringTarget::HeaderNotes, true)
        } else if compare_ibis_word(keyword, "Disclaimer") {
            self.store_field(StringTarget::HeaderDisclaimer, true)
        } else if compare_ibis_word(keyword, "Copyright") {
            self.store_field(StringTarget::HeaderCopyright, true)
        } else if compare_ibis_word(keyword, "Date") {
            self.store_field(StringTarget::HeaderDate, false)
        } else {
            self.change_context(keyword)
        }
    }

    fn parse_component(&mut self, keyword: &str) -> Result<bool, OutOfRange> {
        let index = self.current_component.expect("a component");
        Ok(if compare_ibis_word(keyword, "Manufacturer") {
            self.store_field(StringTarget::ComponentManufacturer(index), true)
        } else if compare_ibis_word(keyword, "Package") {
            self.read_package()
        } else if compare_ibis_word(keyword, "Pin") {
            self.read_pin()?
        } else if compare_ibis_word(keyword, "Pin_Mapping") {
            self.read_pin_mapping()
        } else if compare_ibis_word(keyword, "Diff_Pin") {
            self.read_diff_pin()
        } else if compare_ibis_word(keyword, "Series_Pin_Mapping") {
            self.read_series_pin_mapping()
        } else if compare_ibis_word(keyword, "Package_Model") {
            self.store_field(StringTarget::ComponentPackageModel(index), true)
        } else {
            self.change_context(keyword)
        })
    }

    /// `IbisParser::readTableLine`: the words from the cursor to the end of the line.
    fn read_table_line(&mut self) -> Vec<String> {
        let mut fields = Vec::new();
        while self.line_index < self.line_length {
            let start = self.line_index;
            while !is_space(self.at(self.line_index)) && self.line_index < self.line_length {
                self.line_index += 1;
            }
            if self.line_index > start {
                fields.push(String::from_utf8_lossy(&self.buffer[self.line_offset + start..self.line_offset + self.line_index]).into_owned());
            }
            while is_space(self.at(self.line_index)) && self.line_index < self.line_length {
                self.line_index += 1;
            }
        }
        fields
    }

    fn read_package(&mut self) -> bool {
        let fields = self.read_table_line();
        let extra_arg = usize::from(self.continue_ == IbisParserContinue::None);
        let index = self.current_component.expect("a component");
        let mut status = true;
        if fields.len() == 4 + extra_arg {
            let mut package = self.ibis_file.components[index].package;
            let value = match fields[0].as_str() {
                "R_pkg" => &mut package.r_pkg,
                "L_pkg" => &mut package.l_pkg,
                "C_pkg" => &mut package.c_pkg,
                _ => {
                    self.report("Invalid field in [Package]", Severity::Info);
                    return false;
                }
            };
            status &= self.parse_double(&mut value.value[IbisCorner::Typ as usize], &fields[1]);
            self.parse_double(&mut value.value[IbisCorner::Min as usize], &fields[2]);
            self.parse_double(&mut value.value[IbisCorner::Max as usize], &fields[3]);
            self.ibis_file.components[index].package = package;
        } else if !fields.is_empty() {
            self.report("A [Package] line requires exactly 4 elements.", Severity::Error);
            status = false;
        }
        self.continue_ = IbisParserContinue::ComponentPackage;
        status
    }

    fn read_pin(&mut self) -> Result<bool, OutOfRange> {
        self.line_index = 0;
        let fields = self.read_table_line();
        let field = |i: usize| fields.get(i).cloned().ok_or(OutOfRange);
        let index = self.current_component.expect("a component");
        let continued = self.continue_ == IbisParserContinue::ComponentPin;
        let mut pin = IbisComponentPin::default();
        let mut status = true;
        if continued {
            pin.pin_name = field(0)?;
            pin.signal_name = field(1)?;
            pin.model_name = field(2)?;
            let previous = self.ibis_file.components[index].pins.last().expect("a [Pin] line before");
            (pin.r_col, pin.l_col, pin.c_col) = (previous.r_col, previous.l_col, previous.c_col);
        }
        if fields.len() == 3 {
            if !continued {
                pin.dummy = true;
            }
        } else if continued {
            if pin.r_col == 0 || pin.l_col == 0 || pin.c_col == 0 {
                self.report("Invalid pin entry: 6 values from a table with only 3.", Severity::Error);
                status = false;
            } else {
                let (r, l, c) = (field(pin.r_col as usize)?, field(pin.l_col as usize)?, field(pin.c_col as usize)?);
                if !self.parse_double(&mut pin.r_pin, &r) || !self.parse_double(&mut pin.l_pin, &l) || !self.parse_double(&mut pin.c_pin, &c) {
                    self.report("Can't read a R, L or C value for a pin.", Severity::Error);
                    status = false;
                }
            }
        } else {
            for i in 3..6 {
                match field(i)?.as_str() {
                    "R_pin" => pin.r_col = i as i32,
                    "L_pin" => pin.l_col = i as i32,
                    "C_pin" => pin.c_col = i as i32,
                    _ => {
                        self.report("Invalid field name in [Pin]", Severity::Error);
                        status = false;
                    }
                }
            }
            if pin.r_col == 0 || pin.l_col == 0 || pin.c_col == 0 {
                self.report("Missing argument in [Pin]", Severity::Error);
                status = false;
            }
            pin.dummy = true;
        }
        self.ibis_file.components[index].pins.push(pin);
        self.continue_ = IbisParserContinue::ComponentPin;
        Ok(status)
    }

    fn read_pin_mapping(&mut self) -> bool {
        let fields = self.read_table_line();
        let mut status = true;
        if self.continue_ == IbisParserContinue::None {
            self.continue_ = IbisParserContinue::ComponentPinmapping;
        } else if !fields.is_empty() {
            let mut mapping = IbisComponentPinMapping::default();
            if fields.len() > 6 || fields.len() < 3 {
                self.report("Wrong number of columns for pin mapping.", Severity::Error);
                status = false;
            } else {
                mapping.pin_name = fields[0].clone();
                mapping.pd_ref = fields[1].clone();
                mapping.pu_ref = fields[2].clone();
                mapping.gnd_clamp_ref = fields.get(3).cloned().unwrap_or_default();
                mapping.power_clamp_ref = fields.get(4).cloned().unwrap_or_default();
                mapping.ext_ref = fields.get(5).cloned().unwrap_or_default();
            }
            self.ibis_file.components[self.current_component.expect("a component")].pin_mappings.push(mapping);
        }
        status
    }

    fn read_diff_pin(&mut self) -> bool {
        self.line_index = 0;
        if self.continue_ == IbisParserContinue::None {
            self.continue_ = IbisParserContinue::ComponentDiffpin;
            return true;
        }
        let mut status = true;
        let mut entry = IbisDiffPinEntry::default();
        match self.read_word() {
            Some(word) => entry.pin_a = word,
            None => {
                self.report("Incorrect diff pin name", Severity::Error);
                status = false;
            }
        }
        match self.read_word() {
            Some(word) => entry.pin_b = word,
            None => {
                self.report("Incorrect inv_pin name", Severity::Error);
                status = false;
            }
        }
        if status {
            self.ibis_file.components[self.current_component.expect("a component")].diff_pin.push(entry);
        }
        status
    }

    fn read_series_pin_mapping(&mut self) -> bool {
        let fields = self.read_table_line();
        if self.continue_ == IbisParserContinue::None {
            self.continue_ = IbisParserContinue::ComponentSeriesPinMapping;
        } else if !fields.is_empty() {
            if fields.len() >= 3 {
                let mapping = IbisComponentSeriesPinMapping {
                    pin1: fields[0].clone(),
                    pin2: fields[1].clone(),
                    model_name: fields[2].clone(),
                    function_table_group: fields.get(3).cloned().unwrap_or_default(),
                };
                self.ibis_file.components[self.current_component.expect("a component")].series_pin_mappings.push(mapping);
            } else {
                self.report("Wrong number of columns for series pin mapping.", Severity::Warning);
            }
        }
        true
    }

    fn iv_table_mut(&mut self, owner: &Owner, field: IvTableField) -> &mut IvTable {
        match owner {
            Owner::Model(index) => {
                let model = &mut self.ibis_file.models[*index];
                match field {
                    IvTableField::GndClamp => &mut model.gnd_clamp,
                    IvTableField::PowerClamp => &mut model.power_clamp,
                    IvTableField::Pullup => &mut model.pullup,
                    IvTableField::Pulldown => &mut model.pulldown,
                    IvTableField::IssoPu => &mut model.isso_pu,
                    IvTableField::IssoPd => &mut model.isso_pd,
                    IvTableField::CompositeCurrent => &mut model.composite_current,
                    IvTableField::GndPulse | IvTableField::PowerPulse => unreachable!("a model has no pulse table"),
                }
            }
            Owner::Submodel(name) => {
                let submodel = self.ibis_file.submodels.get_mut(name).expect("the current submodel");
                match field {
                    IvTableField::GndClamp => &mut submodel.gnd_clamp,
                    IvTableField::PowerClamp => &mut submodel.power_clamp,
                    IvTableField::Pullup => &mut submodel.pullup,
                    IvTableField::Pulldown => &mut submodel.pulldown,
                    IvTableField::GndPulse => &mut submodel.gnd_pulse,
                    IvTableField::PowerPulse => &mut submodel.power_pulse,
                    IvTableField::IssoPu | IvTableField::IssoPd | IvTableField::CompositeCurrent => {
                        unreachable!("a submodel has no ISSO or composite current table")
                    }
                }
            }
        }
    }

    fn read_iv_table_entry(&mut self, owner: Owner, field: IvTableField) -> bool {
        let mut status = true;
        self.skip_whitespaces();
        let mut entry = IvTableEntry::default();
        if self.line_index < self.line_length {
            status &= self.read_double(&mut entry.v);
            if status && self.read_typ_min_max_value(&mut entry.i) {
                self.iv_table_mut(&owner, field).entries.push(entry);
            }
        }
        self.continue_ = IbisParserContinue::IvTable;
        self.current_iv_table = Some((owner, field));
        status
    }

    fn waveforms_mut(&mut self, owner: &Owner, waveform_type: IbisWaveformType) -> &mut Vec<IbisWaveform> {
        let (rising, falling) = match owner {
            Owner::Model(index) => {
                let model = &mut self.ibis_file.models[*index];
                (&mut model.rising_waveforms, &mut model.falling_waveforms)
            }
            Owner::Submodel(name) => {
                let submodel = self.ibis_file.submodels.get_mut(name).expect("the current submodel");
                (&mut submodel.rising_waveforms, &mut submodel.falling_waveforms)
            }
        };
        match waveform_type {
            IbisWaveformType::Rising => rising,
            IbisWaveformType::Falling => falling,
        }
    }

    /// `IbisParser::readWaveform`: a new waveform on its keyword line, then its subparameters and V-t rows. A row
    /// on the keyword line goes to the waveform read before, as in KiCad.
    fn read_waveform(&mut self, dest: Option<(Owner, IbisWaveformType, usize)>, waveform_type: IbisWaveformType) -> bool {
        let wf = if self.continue_ != IbisParserContinue::Waveform {
            let owner = match self.context {
                IbisParserContext::Model => Owner::Model(self.current_model.expect("a model")),
                IbisParserContext::Submodel => Owner::Submodel(self.current_submodel.clone().expect("a submodel")),
                _ => return false,
            };
            let waveforms = self.waveforms_mut(&owner, waveform_type);
            waveforms.push(IbisWaveform { waveform_type, ..IbisWaveform::default() });
            (owner, waveform_type, waveforms.len() - 1)
        } else {
            match dest {
                Some(dest) => dest,
                None => {
                    self.report("Internal error detected, a waveform should exist", Severity::Error);
                    return false;
                }
            }
        };
        let mut status = true;
        if !self.is_line_empty_from_cursor() {
            let (owner, kind, index) = wf.clone();
            let mut waveform = std::mem::take(&mut self.waveforms_mut(&owner, kind)[index]);
            let subparams: [(&str, fn(&mut IbisWaveform) -> &mut f64); 9] = [
                ("R_fixture", |w| &mut w.r_fixture),
                ("L_fixture", |w| &mut w.l_fixture),
                ("C_fixture", |w| &mut w.c_fixture),
                ("V_fixture", |w| &mut w.v_fixture),
                ("V_fixture_min", |w| &mut w.v_fixture_min),
                ("V_fixture_max", |w| &mut w.v_fixture_max),
                ("R_dut", |w| &mut w.r_fixture),
                ("L_dut", |w| &mut w.l_fixture),
                ("C_dut", |w| &mut w.c_fixture),
            ];
            let read = subparams.iter().any(|(name, get)| self.read_numeric_subparam(name, get(&mut waveform)));
            self.waveforms_mut(&owner, kind)[index] = waveform;
            if !read {
                let Some((current_owner, current_kind, current_index)) = self.current_waveform.clone() else {
                    self.current_waveform = Some(wf);
                    self.continue_ = IbisParserContinue::Waveform;
                    return false;
                };
                let mut table = std::mem::take(&mut self.waveforms_mut(&current_owner, current_kind)[current_index].table);
                if !self.read_vt_table_entry(&mut table) {
                    status = false;
                }
                self.waveforms_mut(&current_owner, current_kind)[current_index].table = table;
            }
        }
        self.current_waveform = Some(wf);
        self.continue_ = IbisParserContinue::Waveform;
        status
    }

    fn read_vt_table_entry(&mut self, dest: &mut VtTable) -> bool {
        let mut status = true;
        self.skip_whitespaces();
        let mut entry = VtTableEntry::default();
        if self.line_index < self.line_length {
            status &= self.read_double(&mut entry.t);
            status &= self.read_typ_min_max_value(&mut entry.v);
        }
        self.continue_ = IbisParserContinue::IvTable;
        if status {
            dest.entries.push(entry);
        }
        status
    }

    fn on_new_line(&mut self) -> Result<bool, OutOfRange> {
        let mut status = true;
        let keyword = self.get_keyword();
        if !keyword.is_empty() {
            self.continue_ = IbisParserContinue::None;
            status &= match self.context {
                IbisParserContext::Header => self.parse_header(&keyword),
                IbisParserContext::Component => self.parse_component(&keyword)?,
                IbisParserContext::Modelselector => self.change_context(&keyword),
                IbisParserContext::Model => self.parse_model(&keyword),
                IbisParserContext::Submodel => self.parse_submodel(&keyword),
                IbisParserContext::Packagemodel => self.parse_package_model(&keyword),
                IbisParserContext::PackagemodelModeldata => self.parse_package_model_model_data(&keyword),
                IbisParserContext::AlgorithmicModel => {
                    if compare_ibis_word(&keyword, "End_Algorithmic_Model") {
                        self.context = IbisParserContext::Model;
                        self.continue_ = IbisParserContinue::None;
                        true
                    } else {
                        self.change_context(&keyword)
                    }
                }
                IbisParserContext::End => {
                    self.report("Internal error: Bad parser context.", Severity::Error);
                    false
                }
            };
            return Ok(status);
        }
        self.skip_whitespaces();
        if self.line_index == self.line_length {
            return Ok(true);
        }
        status &= match self.continue_ {
            IbisParserContinue::String => {
                self.skip_whitespaces();
                let target = self.continuing_string.expect("a multi-line string");
                let mut text = std::mem::take(self.string_mut(target));
                text.push('\n');
                let status = self.read_string(&mut text);
                *self.string_mut(target) = text;
                status
            }
            IbisParserContinue::ComponentPackage => self.read_package(),
            IbisParserContinue::ComponentPin => self.read_pin()?,
            IbisParserContinue::ComponentPinmapping => self.read_pin_mapping(),
            IbisParserContinue::ComponentDiffpin => self.read_diff_pin(),
            IbisParserContinue::ComponentSeriesPinMapping => self.read_series_pin_mapping(),
            IbisParserContinue::Modelselector => self.read_model_selector(),
            IbisParserContinue::Model => self.read_model(),
            IbisParserContinue::Submodel => self.read_submodel(),
            IbisParserContinue::IvTable => {
                let (owner, field) = self.current_iv_table.clone().expect("an IV table");
                self.read_iv_table_entry(owner, field)
            }
            IbisParserContinue::Waveform => {
                let current = self.current_waveform.clone().expect("a waveform");
                let kind = current.1;
                self.read_waveform(Some(current), kind)
            }
            IbisParserContinue::Ramp => self.read_ramp(),
            IbisParserContinue::ModelSpec | IbisParserContinue::RxThresholds | IbisParserContinue::AlgorithmicModel => true,
            IbisParserContinue::AddSubmodel => self.read_add_submodel(),
            IbisParserContinue::SubmodelSpec => self.read_submodel_spec(),
            IbisParserContinue::PackagemodelPins => self.read_package_model_pins(),
            IbisParserContinue::Matrix => self.read_matrix_data(),
            IbisParserContinue::None => {
                self.report("Missing keyword.", Severity::Error);
                return Ok(false);
            }
        };
        Ok(status)
    }
}
