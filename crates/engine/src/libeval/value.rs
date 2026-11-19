// Port of KiCad 10.0.8 include/libeval_compiler/libeval_compiler.h and common/libeval_compiler/libeval_compiler.cpp (VALUE).

use std::any::Any;
use std::sync::Mutex;
use std::sync::Arc;

use super::units::{EdaUnits, is_same_as_nocase, wild_compare_string};

/// The `EqualTo` and `NotEqualTo` overrides of a `VALUE` subclass. `as_any` stands in for `dynamic_cast` on the other value.
pub trait Comparison: Send + Sync {
    fn equal_to(&self, value: &Value, b: &Value) -> bool;
    fn not_equal_to(&self, value: &Value, b: &Value) -> bool;
    fn as_any(&self) -> &dyn Any;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarType {
    String = 1,
    Numeric,
    NumericDouble,
    Undefined,
    ParseError,
    Null,
}

type DeferredNumber = Box<dyn FnOnce() -> f64 + Send>;
type DeferredString = Box<dyn FnOnce() -> String + Send>;

pub struct Value {
    ty: VarType,
    value_dbl: Mutex<f64>,
    value_str: Mutex<String>,
    string_is_wildcard: bool,
    deferred_dbl: Mutex<Option<DeferredNumber>>,
    deferred_str: Mutex<Option<DeferredString>>,
    units: EdaUnits,
    comparison: Option<Arc<dyn Comparison>>,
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
            value_dbl: Mutex::new(0.0),
            value_str: Mutex::new(String::new()),
            string_is_wildcard: false,
            deferred_dbl: Mutex::new(None),
            deferred_str: Mutex::new(None),
            units: EdaUnits::Unscaled,
            comparison: None,
        }
    }

    pub fn with_comparison(mut self, comparison: Arc<dyn Comparison>) -> Value {
        self.comparison = Some(comparison);
        self
    }

    pub fn comparison(&self) -> Option<&dyn Comparison> {
        self.comparison.as_deref()
    }

    pub fn null() -> Value {
        Value { ty: VarType::Null, ..Value::undefined() }
    }

    pub fn from_f64(value: f64) -> Value {
        Value { ty: VarType::Numeric, value_dbl: Mutex::new(value), ..Value::undefined() }
    }

    pub fn from_string(text: &str, is_wildcard: bool) -> Value {
        Value { ty: VarType::String, value_str: Mutex::new(text.to_string()), string_is_wildcard: is_wildcard, ..Value::undefined() }
    }

    pub fn var_type(&self) -> VarType {
        self.ty
    }

    pub fn as_double(&self) -> f64 {
        let lambda = self.deferred_dbl.lock().expect("the lock is not poisoned").take();
        let mut value = self.value_dbl.lock().expect("the lock is not poisoned");
        if let Some(lambda) = lambda {
            *value = lambda();
        }
        *value
    }

    pub fn as_string(&self) -> String {
        let lambda = self.deferred_str.lock().expect("the lock is not poisoned").take();
        let mut text = self.value_str.lock().expect("the lock is not poisoned");
        if let Some(lambda) = lambda {
            *text = lambda();
        }
        text.clone()
    }

    pub fn equal_to(&self, b: &Value) -> bool {
        match &self.comparison {
            Some(comparison) => comparison.equal_to(self, b),
            None => self.base_equal_to(b),
        }
    }

    pub fn not_equal_to(&self, b: &Value) -> bool {
        match &self.comparison {
            Some(comparison) => comparison.not_equal_to(self, b),
            None => self.base_not_equal_to(b),
        }
    }

    /// `VALUE::EqualTo` of the base class.
    pub fn base_equal_to(&self, b: &Value) -> bool {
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

    /// `VALUE::NotEqualTo` of the base class, which calls the overridden `EqualTo`. Not the inverse of `equal_to`: both
    /// return false for undefined values.
    pub fn base_not_equal_to(&self, b: &Value) -> bool {
        if self.ty == VarType::Undefined || b.ty == VarType::Undefined {
            return false;
        }
        !self.equal_to(b)
    }

    pub fn set_f64(&mut self, value: f64) {
        self.ty = VarType::Numeric;
        *self.value_dbl.get_mut().expect("the lock is not poisoned") = value;
    }

    pub fn set_string(&mut self, text: &str) {
        self.ty = VarType::String;
        *self.value_str.get_mut().expect("the lock is not poisoned") = text.to_string();
    }

    pub fn set_deferred_f64(&mut self, lambda: impl FnOnce() -> f64 + Send + 'static) {
        self.ty = VarType::Numeric;
        *self.deferred_dbl.get_mut().expect("the lock is not poisoned") = Some(Box::new(lambda));
    }

    pub fn set_deferred_string(&mut self, lambda: impl FnOnce() -> String + Send + 'static) {
        self.ty = VarType::String;
        *self.deferred_str.get_mut().expect("the lock is not poisoned") = Some(Box::new(lambda));
    }

    pub fn set_from(&mut self, other: &Value) {
        self.ty = other.ty;
        *self.value_dbl.get_mut().expect("the lock is not poisoned") = *other.value_dbl.lock().expect("the lock is not poisoned");
        self.string_is_wildcard = other.string_is_wildcard;
        self.units = other.units;
        if self.ty == VarType::String {
            self.value_str.get_mut().expect("the lock is not poisoned").clone_from(&other.value_str.lock().expect("the lock is not poisoned"));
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
