// Port of KiCad 10.0.8 common/libeval/numeric_evaluator.cpp and common/libeval/grammar.lemon.

use std::collections::HashMap;

use super::units::{EdaUnits, atof, ui_double_2_str};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unit {
    Invalid,
    Um,
    Mm,
    Cm,
    Inch,
    Mil,
    Degrees,
    Si,
    Femtoseconds,
    Picoseconds,
    PsPerInch,
    PsPerCm,
    PsPerMm,
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ends,
    Value(f64),
    Unit(f64),
    Var(String),
    Plus,
    Minus,
    Mult,
    Divide,
    ParenL,
    ParenR,
    Assign,
    Semcol,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Assoc {
    Left,
    Nonassoc,
}

#[derive(Debug, Clone, Copy)]
struct Expr {
    value: f64,
    valid: bool,
}

type Context = Option<(i32, Assoc)>;

const VAR_NAME_LIMIT: usize = 31;
const STACK_SYMBOLS: usize = 99;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    Syntax,
    Overflow,
}

fn old_school_scaler(ch: u8) -> Option<f64> {
    Some(match ch {
        b'p' => 1.0e-12,
        b'n' => 1.0e-9,
        b'u' => 1.0e-6,
        b'm' => 1.0e-3,
        b'L' => 1.0e-3,
        b'R' => 1.0,
        b'F' => 1.0,
        b'k' => 1.0e3,
        b'K' => 1.0e3,
        b'M' => 1.0e6,
        b'G' => 1.0e9,
        b'T' => 1.0e12,
        _ => return None,
    })
}

fn is_decimal_separator(ch: u8, allow_infix: bool) -> bool {
    ch == b'.' || ch == b',' || (allow_infix && old_school_scaler(ch).is_some())
}

pub struct NumericEvaluator {
    default_units: Unit,
    input: Vec<u8>,
    pos: usize,
    result: String,
    parse_error: bool,
    original_text: String,
    vars: HashMap<String, f64>,
    cur: Tok,
    depth: usize,
}

impl NumericEvaluator {
    pub fn new(units: EdaUnits) -> NumericEvaluator {
        let mut evaluator = NumericEvaluator {
            default_units: Unit::Mm,
            input: Vec::new(),
            pos: 0,
            result: "0".into(),
            parse_error: false,
            original_text: String::new(),
            vars: HashMap::new(),
            cur: Tok::Ends,
            depth: 0,
        };
        evaluator.set_default_units(units);
        evaluator
    }

    pub fn clear(&mut self) {
        self.input.clear();
        self.pos = 0;
        self.parse_error = true;
        self.original_text.clear();
    }

    pub fn set_default_units(&mut self, units: EdaUnits) {
        self.default_units = match units {
            EdaUnits::Mm => Unit::Mm,
            EdaUnits::Mils => Unit::Mil,
            EdaUnits::Inch => Unit::Inch,
            EdaUnits::Degrees => Unit::Degrees,
            EdaUnits::Fs => Unit::Femtoseconds,
            EdaUnits::Ps => Unit::Picoseconds,
            EdaUnits::PsPerInch => Unit::PsPerInch,
            EdaUnits::PsPerCm => Unit::PsPerCm,
            EdaUnits::PsPerMm => Unit::PsPerMm,
            EdaUnits::Unscaled => Unit::Si,
            _ => Unit::Mm,
        };
    }

    pub fn is_valid(&self) -> bool {
        !self.parse_error
    }

    pub fn result(&self) -> &str {
        &self.result
    }

    pub fn original_text(&self) -> &str {
        &self.original_text
    }

    pub fn set_var(&mut self, name: &str, value: f64) {
        self.vars.insert(name.to_string(), value);
    }

    pub fn get_var(&mut self, name: &str) -> f64 {
        match self.vars.get(name) {
            Some(&value) => value,
            None => {
                self.parse_error = true;
                0.0
            }
        }
    }

    pub fn remove_var(&mut self, name: &str) {
        self.vars.remove(name);
    }

    pub fn clear_var(&mut self) {
        self.vars.clear();
    }

    pub fn process(&mut self, text: &str) -> bool {
        self.clear();
        self.original_text = text.to_string();
        self.input = text.as_bytes().to_vec();
        self.pos = 0;
        self.result = "0".into();
        self.parse_error = false;

        if text.is_empty() {
            return true;
        }

        self.depth = 0;
        self.cur = self.get_token();
        loop {
            match self.parse_statements() {
                Ok(()) => break,
                Err(Stop::Overflow) => {}
                Err(Stop::Syntax) => {
                    self.parse_error = true;
                    break;
                }
            }
        }

        !self.parse_error
    }

    fn at(&self, index: usize) -> u8 {
        self.input.get(index).copied().unwrap_or(0)
    }

    fn set_result(&mut self, value: f64) {
        self.result = if value.is_nan() { "NaN".into() } else { ui_double_2_str(value) };
    }

    fn extract_number(&mut self, allow_infix: bool) -> f64 {
        let mut scaler = 1.0;
        let mut have_separator = false;
        let mut text = String::new();
        let mut ch = self.at(self.pos);

        loop {
            if is_decimal_separator(ch, allow_infix) {
                if have_separator {
                    break;
                }
                have_separator = true;
                if let Some(s) = old_school_scaler(ch) {
                    scaler = s;
                }
                text.push('.');
            } else {
                text.push(ch as char);
            }
            self.pos += 1;
            ch = self.at(self.pos);
            if !(ch.is_ascii_digit() || is_decimal_separator(ch, allow_infix)) {
                break;
            }
        }

        atof(&text) * scaler
    }

    fn check_unit(&mut self, allow_infix: bool, si_scaler: &mut f64) -> Unit {
        let ch = self.at(self.pos);
        let size_left = self.input.len() - self.pos.min(self.input.len());
        let c = |i: usize| self.at(self.pos + i);
        let not_alnum = |i: usize| !c(i).is_ascii_alphanumeric();

        let (unit, length) = if ch == b'"' {
            (Unit::Inch, 1)
        } else if size_left >= 2 && ch == 0xC2 && c(1) == 0xB0 {
            (Unit::Degrees, 2)
        } else if size_left >= 2 && ch == b'u' && c(1) == b'm' && not_alnum(2) {
            (Unit::Um, 2)
        } else if size_left >= 5 && ch == b'p' && c(1) == b's' && c(2) == b'/' && c(3) == b'i' && c(4) == b'n' && not_alnum(5) {
            (Unit::PsPerInch, 5)
        } else if size_left >= 5 && ch == b'p' && c(1) == b's' && c(2) == b'/' && c(3) == b'c' && c(4) == b'm' && not_alnum(5) {
            (Unit::PsPerCm, 5)
        } else if size_left >= 5 && ch == b'p' && c(1) == b's' && c(2) == b'/' && c(3) == b'm' && c(4) == b'm' && not_alnum(5) {
            (Unit::PsPerMm, 5)
        } else if size_left >= 2 && ch == b'f' && c(1) == b's' && not_alnum(2) {
            (Unit::Femtoseconds, 2)
        } else if size_left >= 2 && ch == b'p' && c(1) == b's' && not_alnum(2) {
            (Unit::Picoseconds, 2)
        } else if size_left >= 2 && ch == b'm' && c(1) == b'm' && not_alnum(2) {
            (Unit::Mm, 2)
        } else if size_left >= 2 && ch == b'c' && c(1) == b'm' && not_alnum(2) {
            (Unit::Cm, 2)
        } else if size_left >= 2 && ch == b'i' && c(1) == b'n' && not_alnum(2) {
            (Unit::Inch, 2)
        } else if size_left >= 3 && ch == b'm' && c(1) == b'i' && c(2) == b'l' && not_alnum(3) {
            (Unit::Mil, 3)
        } else if size_left >= 4 && ch == b't' && c(1) == b'h' && c(2) == b'o' && c(3) == b'u' && not_alnum(4) {
            (Unit::Mil, 4)
        } else if allow_infix && size_left >= 1 && old_school_scaler(ch).is_some() {
            *si_scaler = old_school_scaler(ch).expect("checked above");
            (Unit::Si, 1)
        } else {
            return Unit::Invalid;
        };

        self.pos += length;
        unit
    }

    fn unit_factor(&self, from: Unit, si_scaler: f64) -> f64 {
        use Unit::*;
        let table = |pairs: &[(Unit, f64)]| pairs.iter().find(|(u, _)| *u == from).map_or(0.0, |(_, f)| *f);
        match self.default_units {
            Mm => table(&[(Inch, 25.4), (Mil, 25.4 / 1000.0), (Um, 1.0 / 1000.0), (Mm, 1.0), (Cm, 10.0)]),
            Inch => table(&[(Inch, 1.0), (Mil, 1.0 / 1000.0), (Um, 1.0 / 25400.0), (Mm, 1.0 / 25.4), (Cm, 1.0 / 2.54)]),
            Mil => table(&[(Inch, 1.0 * 1000.0), (Mil, 1.0), (Um, 1.0 / 25.4), (Mm, 1000.0 / 25.4), (Cm, 1000.0 / 2.54)]),
            Degrees if from == Degrees => 1.0,
            Si => si_scaler,
            Picoseconds => table(&[(Picoseconds, 1.0), (Femtoseconds, 1.0 / 1000.0)]),
            Femtoseconds => table(&[(Picoseconds, 1000.0), (Femtoseconds, 1.0)]),
            PsPerInch => table(&[(PsPerInch, 1.0), (PsPerCm, 2.54), (PsPerMm, 25.4)]),
            PsPerCm => table(&[(PsPerInch, 1.0 / 2.54), (PsPerCm, 1.0), (PsPerMm, 10.0)]),
            PsPerMm => table(&[(PsPerInch, 1.0 / 25.4), (PsPerCm, 1.0 / 10.0), (PsPerMm, 1.0)]),
            _ => 0.0,
        }
    }

    fn get_token(&mut self) -> Tok {
        let allow_infix = self.default_units == Unit::Si;

        if self.pos >= self.input.len() {
            return Tok::Ends;
        }

        while self.at(self.pos) == b' ' {
            self.pos += 1;
        }
        let ch = self.at(self.pos);

        if ch == 0 {
            return Tok::Ends;
        }

        if ch.is_ascii_digit() || is_decimal_separator(ch, allow_infix) {
            return Tok::Value(self.extract_number(allow_infix));
        }

        let mut si_scaler = 1.0;
        let from = self.check_unit(allow_infix, &mut si_scaler);
        if from != Unit::Invalid {
            return Tok::Unit(self.unit_factor(from, si_scaler));
        }

        if ch.is_ascii_alphabetic() {
            let mut end = self.pos + 1;
            while self.at(end).is_ascii_alphanumeric() {
                end += 1;
            }
            let length = (end - self.pos).min(VAR_NAME_LIMIT);
            let name = String::from_utf8_lossy(&self.input[self.pos..self.pos + length]).into_owned();
            self.pos = end;
            return Tok::Var(name);
        }

        self.pos += 1;
        match ch {
            b'+' => Tok::Plus,
            b'-' => Tok::Minus,
            b'*' => Tok::Mult,
            b'/' => Tok::Divide,
            b'(' => Tok::ParenL,
            b')' => Tok::ParenR,
            b'=' => Tok::Assign,
            b';' => Tok::Semcol,
            _ => {
                self.parse_error = true;
                Tok::Ends
            }
        }
    }

    fn advance(&mut self) {
        self.cur = self.get_token();
    }

    fn shift(&mut self) -> Result<(), Stop> {
        let full = self.depth == STACK_SYMBOLS;
        self.depth = if full { 0 } else { self.depth + 1 };
        self.advance();
        if full { Err(Stop::Overflow) } else { Ok(()) }
    }

    fn parse_statements(&mut self) -> Result<(), Stop> {
        loop {
            if self.cur == Tok::Ends {
                return Ok(());
            }
            let expr = self.parse_expr(None)?;
            match self.cur {
                Tok::Semcol => {
                    self.shift()?;
                    self.set_result(f64::NAN);
                    self.depth = 1;
                }
                Tok::Ends => {
                    self.set_result(if expr.valid { expr.value } else { f64::NAN });
                    return Ok(());
                }
                _ => return Err(Stop::Syntax),
            }
        }
    }

    fn parse_expr(&mut self, ctx: Context) -> Result<Expr, Stop> {
        let mut left = self.parse_prefix()?;

        loop {
            let (prec, op) = match self.cur {
                Tok::Unit(_) => (3, None),
                Tok::Plus => (2, Some('+')),
                Tok::Minus => (2, Some('-')),
                Tok::Mult => (4, Some('*')),
                Tok::Divide => (4, Some('/')),
                _ => break,
            };

            if let Some((rule_prec, rule_assoc)) = ctx {
                if prec < rule_prec {
                    break;
                }
                if prec == rule_prec {
                    match rule_assoc {
                        Assoc::Left => break,
                        Assoc::Nonassoc => return Err(Stop::Syntax),
                    }
                }
            }

            let Some(op) = op else {
                let Tok::Unit(factor) = self.cur else { unreachable!() };
                self.shift()?;
                self.depth -= 1;
                left = Expr { value: left.value * factor, valid: left.valid };
                continue;
            };

            self.shift()?;
            let right = self.parse_expr(Some((prec, Assoc::Left)))?;
            self.depth -= 2;
            let value = match op {
                '+' => left.value + right.value,
                '-' => left.value - right.value,
                '*' => left.value * right.value,
                _ => {
                    if right.value != 0.0 {
                        left.value / right.value
                    } else {
                        self.parse_error = true;
                        0.0
                    }
                }
            };
            left = Expr { value, valid: right.valid };
        }

        Ok(left)
    }

    fn parse_prefix(&mut self) -> Result<Expr, Stop> {
        match self.cur.clone() {
            Tok::Value(value) => {
                self.shift()?;
                Ok(Expr { value, valid: true })
            }
            Tok::Minus => {
                self.shift()?;
                let operand = self.parse_expr(Some((2, Assoc::Left)))?;
                self.depth -= 1;
                Ok(Expr { value: -operand.value, valid: operand.valid })
            }
            Tok::Plus => {
                self.shift()?;
                let operand = self.parse_expr(Some((2, Assoc::Left)))?;
                self.depth -= 1;
                Ok(operand)
            }
            Tok::Var(name) => {
                self.shift()?;
                if self.cur == Tok::Assign {
                    self.shift()?;
                    let rhs = self.parse_expr(Some((1, Assoc::Nonassoc)))?;
                    self.depth -= 2;
                    self.set_var(&name, rhs.value);
                    Ok(Expr { value: rhs.value, valid: false })
                } else {
                    Ok(Expr { value: self.get_var(&name), valid: true })
                }
            }
            Tok::ParenL => {
                self.shift()?;
                let inner = self.parse_expr(None)?;
                if self.cur != Tok::ParenR {
                    return Err(Stop::Syntax);
                }
                self.shift()?;
                self.depth -= 2;
                Ok(inner)
            }
            _ => Err(Stop::Syntax),
        }
    }
}
