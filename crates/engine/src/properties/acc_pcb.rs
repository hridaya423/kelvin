// Getters and setters of PAD (pcbnew/pad.cpp).

use super::access::*;
use super::core::Accessor;
use super::item::{ItemMut, ItemRef};
use super::value::Value;
use crate::pcb::pad::Pad;

pub fn accessor(class: &str, name: &str) -> Option<Accessor> {
    match class {
        "PAD" => pad(name),
        _ => None,
    }
}

fn pad_of<'a>(item: &'a ItemRef) -> &'a Pad {
    match item {
        ItemRef::Pad(p) => p,
        _ => wrong_item(),
    }
}

fn pad_mut<'a>(item: &'a mut ItemMut) -> &'a mut Pad {
    match item {
        ItemMut::Pad(p) => p,
        _ => wrong_item(),
    }
}

fn pad(name: &str) -> Option<Accessor> {
    match name {
        "Pad Number" => read_write(|_, i| Ok(Value::Str(pad_of(i).number.clone())), |i, v| {
            pad_mut(i).number = string(v);
            Ok(())
        }),
        "Pin Function" => read_write(|_, i| Ok(Value::Str(pad_of(i).pin_function.clone())), |i, v| {
            pad_mut(i).pin_function = string(v);
            Ok(())
        }),
        "Pin Type" => read_write(|_, i| Ok(Value::Str(pad_of(i).pin_type.clone())), |i, v| {
            pad_mut(i).pin_type = string(v);
            Ok(())
        }),
        "Pad To Die Length" => read_write(|_, i| Ok(Value::Int(pad_of(i).pad_to_die_length)), |i, v| {
            pad_mut(i).pad_to_die_length = int(v);
            Ok(())
        }),
        "Pad To Die Delay" => read_write(|_, i| Ok(Value::Int(pad_of(i).pad_to_die_delay)), |i, v| {
            pad_mut(i).pad_to_die_delay = int(v);
            Ok(())
        }),
        _ => None,
    }
}
