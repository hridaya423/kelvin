// Port of KiCad 10.0.8 include/libeval_compiler/libeval_compiler.h and common/libeval_compiler/libeval_compiler.cpp (VALUE).

use std::cell::{Cell, RefCell};

use super::units::{EdaUnits, is_same_as_nocase, wild_compare_string};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarType {
    String = 1,
    Numeric,
    NumericDouble,
    Undefined,
    ParseError,
    Null,
}

type DeferredNumber = Box<dyn FnOnce() -> f64>;
type DeferredString = Box<dyn FnOnce() -> String>;

pub struct Value {
    ty: VarType,
    value_dbl: Cell<f64>,
    value_str: RefCell<String>,
    string_is_wildcard: bool,
    deferred_dbl: RefCell<Option<DeferredNumber>>,
    deferred_str: RefCell<Option<DeferredString>>,
    units: EdaUnits,
}

impl Default for Value {
    fn default() -> Value {
        Value::undefined()
    }
}

impl std::fmt::Debug for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.ty {
            VarType::String => write!(f, "Value::String({:?})", self.as_string()),
            VarType::Numeric | VarType::NumericDouble => write!(f, "Value::Number({})", self.as_double()),
            other => write!(f, "Value::{other:?}"),
        }
    }
}

impl Value {
    pub fn undefined() -> Value {
        Value {
            ty: VarType::Undefined,
            value_dbl: Cell::new(0.0),
            value_str: RefCell::new(String::new()),
            string_is_wildcard: false,
            deferred_dbl: RefCell::new(None),
            deferred_str: RefCell::new(None),
            units: EdaUnits::Unscaled,
        }
    }

    pub fn null() -> Value {
        Value { ty: VarType::Null, ..Value::undefined() }
    }

    pub fn from_f64(value: f64) -> Value {
        Value { ty: VarType::Numeric, value_dbl: Cell::new(value), ..Value::undefined() }
    }

    pub fn from_string(text: &str, is_wildcard: bool) -> Value {
        Value { ty: VarType::String, value_str: RefCell::new(text.to_string()), string_is_wildcard: is_wildcard, ..Value::undefined() }
    }

    pub fn var_type(&self) -> VarType {
        self.ty
    }

    pub fn as_double(&self) -> f64 {
        let lambda = self.deferred_dbl.borrow_mut().take();
        if let Some(lambda) = lambda {
            self.value_dbl.set(lambda());
        }
        self.value_dbl.get()
    }

    pub fn as_string(&self) -> String {
        let lambda = self.deferred_str.borrow_mut().take();
        if let Some(lambda) = lambda {
            let text = lambda();
            *self.value_str.borrow_mut() = text;
        }
        self.value_str.borrow().clone()
    }

    pub fn equal_to(&self, b: &Value) -> bool {
        if self.ty == VarType::Undefined || b.ty == VarType::Undefined {
            return false;
        }
        if self.ty == VarType::Null && b.ty == VarType::Null {
            return true;
        }
        if self.ty == VarType::Numeric && b.ty == VarType::Numeric {
            return self.as_double() == b.as_double();
        }
        if self.ty == VarType::String && b.ty == VarType::String {
            return if b.string_is_wildcard {
                wild_compare_string(&b.as_string(), &self.as_string(), false)
            } else {
                is_same_as_nocase(&self.as_string(), &b.as_string())
            };
        }
        false
    }

    /// Not the inverse of `equal_to`: both return false for undefined values.
    pub fn not_equal_to(&self, b: &Value) -> bool {
        if self.ty == VarType::Undefined || b.ty == VarType::Undefined {
            return false;
        }
        !self.equal_to(b)
    }

    pub fn set_f64(&mut self, value: f64) {
        self.ty = VarType::Numeric;
        self.value_dbl.set(value);
    }

    pub fn set_string(&mut self, text: &str) {
        self.ty = VarType::String;
        *self.value_str.borrow_mut() = text.to_string();
    }

    pub fn set_deferred_f64(&mut self, lambda: impl FnOnce() -> f64 + 'static) {
        self.ty = VarType::Numeric;
        *self.deferred_dbl.borrow_mut() = Some(Box::new(lambda));
    }

    pub fn set_deferred_string(&mut self, lambda: impl FnOnce() -> String + 'static) {
        self.ty = VarType::String;
        *self.deferred_str.borrow_mut() = Some(Box::new(lambda));
    }

    pub fn set_from(&mut self, other: &Value) {
        self.ty = other.ty;
        self.value_dbl.set(other.value_dbl.get());
        self.string_is_wildcard = other.string_is_wildcard;
        self.units = other.units;
        if self.ty == VarType::String {
            *self.value_str.borrow_mut() = other.value_str.borrow().clone();
        }
    }

    pub fn set_units(&mut self, units: EdaUnits) {
        self.units = units;
    }

    pub fn units(&self) -> EdaUnits {
        self.units
    }

    pub fn string_is_wildcard(&self) -> bool {
        self.string_is_wildcard
    }
}
