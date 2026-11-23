// Port of KiCad 10.0.8 thirdparty/3dxware_sdk/inc/navlib/navlib_types.h (value_t, accessor_t, nlCreateOptions_t, property types), navlib_error.h and navlib.h (property names), and thirdparty/3dxware_sdk/inc/siappcmd_types.h (SiActionNodeEx_t).

use std::ffi::{c_char, c_long, c_void};

pub type Handle = u64;
pub type Param = u64;
pub type Property = *const c_char;

pub const BOOL: i32 = 1;
pub const LONG: i32 = 2;
pub const FLOAT: i32 = 3;
pub const DOUBLE: i32 = 4;
pub const POINT: i32 = 5;
pub const VECTOR: i32 = 6;
pub const MATRIX: i32 = 7;
pub const STRING: i32 = 8;
pub const ACTIONNODEEXPTR: i32 = 9;
pub const PLANE: i32 = 10;
pub const BOX: i32 = 11;
pub const FRUSTUM: i32 = 12;
pub const CSTR: i32 = 13;

pub const ERROR: c_long = 5;
pub const INVALID_ARGUMENT: c_long = 22;
pub const NO_DATA_AVAILABLE: c_long = 120;
pub const INVALID_OPERATION: c_long = 1;
#[cfg(windows)]
pub const FUNCTION_NOT_SUPPORTED: c_long = 40;
#[cfg(target_os = "macos")]
pub const FUNCTION_NOT_SUPPORTED: c_long = 78;
#[cfg(not(any(windows, target_os = "macos")))]
pub const FUNCTION_NOT_SUPPORTED: c_long = 38;
pub const PERMISSION_DENIED: c_long = 13;
pub const PROPERTY_NOT_FOUND: c_long = 0x201;

pub const fn make_result_code(code: c_long) -> c_long {
    if code <= 0 { code } else { ((code & 0xFFFF) | (4 << 16) | 0x8000_0000u32 as c_long) as c_long }
}

pub const ACTIVE: &str = "active";
pub const FOCUS: &str = "focus";
pub const MOTION: &str = "motion";
pub const COORDINATE_SYSTEM: &str = "coordinateSystem";
pub const TRANSACTION: &str = "transaction";
pub const FRAME_TIMING_SOURCE: &str = "frame.timingSource";
pub const COMMANDS_TREE: &str = "commands.tree";
pub const COMMANDS_ACTIVE_COMMAND: &str = "commands.activeCommand";
pub const COMMANDS_ACTIVE_SET: &str = "commands.activeSet";
pub const VIEW_AFFINE: &str = "view.affine";
pub const VIEW_CONSTRUCTION_PLANE: &str = "view.constructionPlane";
pub const VIEW_EXTENTS: &str = "view.extents";
pub const VIEW_FOV: &str = "view.fov";
pub const VIEW_FRUSTUM: &str = "view.frustum";
pub const VIEW_PERSPECTIVE: &str = "view.perspective";
pub const VIEW_TARGET: &str = "view.target";
pub const VIEW_ROTATABLE: &str = "view.rotatable";
pub const VIEWS_FRONT: &str = "views.front";
pub const PIVOT_POSITION: &str = "pivot.position";
pub const PIVOT_USER: &str = "pivot.user";
pub const PIVOT_VISIBLE: &str = "pivot.visible";
pub const HIT_LOOKFROM: &str = "hit.lookfrom";
pub const HIT_DIRECTION: &str = "hit.direction";
pub const HIT_APERTURE: &str = "hit.aperture";
pub const HIT_LOOKAT: &str = "hit.lookat";
pub const HIT_SELECTION_ONLY: &str = "hit.selectionOnly";
pub const SELECTION_AFFINE: &str = "selection.affine";
pub const SELECTION_EMPTY: &str = "selection.empty";
pub const SELECTION_EXTENTS: &str = "selection.extents";
pub const MODEL_EXTENTS: &str = "model.extents";
pub const POINTER_POSITION: &str = "pointer.position";
pub const EVENTS_KEY_PRESS: &str = "events.keyPress";
pub const EVENTS_KEY_RELEASE: &str = "events.keyRelease";
pub const SETTINGS_CHANGED: &str = "settings.changed";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Access {
    Get,
    Set,
    Both,
}

pub const ACCESSORS: [(&str, Access, i32); 29] = [
    (MOTION, Access::Set, BOOL),
    (TRANSACTION, Access::Set, LONG),
    (COORDINATE_SYSTEM, Access::Get, MATRIX),
    (VIEWS_FRONT, Access::Get, MATRIX),
    (VIEW_AFFINE, Access::Both, MATRIX),
    (VIEW_CONSTRUCTION_PLANE, Access::Get, PLANE),
    (VIEW_EXTENTS, Access::Both, BOX),
    (VIEW_FOV, Access::Both, DOUBLE),
    (VIEW_FRUSTUM, Access::Both, FRUSTUM),
    (VIEW_PERSPECTIVE, Access::Get, BOOL),
    (VIEW_TARGET, Access::Both, POINT),
    (VIEW_ROTATABLE, Access::Get, BOOL),
    (POINTER_POSITION, Access::Both, POINT),
    (PIVOT_POSITION, Access::Both, POINT),
    (PIVOT_USER, Access::Get, BOOL),
    (PIVOT_VISIBLE, Access::Both, BOOL),
    (HIT_LOOKFROM, Access::Set, POINT),
    (HIT_DIRECTION, Access::Set, VECTOR),
    (HIT_APERTURE, Access::Set, DOUBLE),
    (HIT_LOOKAT, Access::Get, POINT),
    (HIT_SELECTION_ONLY, Access::Set, BOOL),
    (MODEL_EXTENTS, Access::Get, BOX),
    (SELECTION_EMPTY, Access::Get, BOOL),
    (SELECTION_EXTENTS, Access::Get, BOX),
    (SELECTION_AFFINE, Access::Both, MATRIX),
    (COMMANDS_ACTIVE_COMMAND, Access::Set, STRING),
    (EVENTS_KEY_PRESS, Access::Set, LONG),
    (EVENTS_KEY_RELEASE, Access::Set, LONG),
    (SETTINGS_CHANGED, Access::Set, LONG),
];

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Str {
    pub p: *const c_char,
    pub length: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union ValueData {
    pub p: *mut c_void,
    pub b: u32,
    pub l: c_long,
    pub f: f32,
    pub d: f64,
    pub point: [f64; 3],
    pub plane: [f64; 4],
    pub bounds: [f64; 6],
    pub matrix: [f64; 16],
    pub node: *const ActionNode,
    pub string: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Value {
    pub kind: i32,
    pub data: ValueData,
}

impl Value {
    pub fn empty(kind: i32) -> Value {
        Value { kind, data: ValueData { matrix: [0.0; 16] } }
    }
}

pub type Get = unsafe extern "C" fn(param: Param, name: Property, value: *mut Value) -> c_long;
pub type Set = unsafe extern "C" fn(param: Param, name: Property, value: *const Value) -> c_long;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Accessor {
    pub name: Property,
    pub get: Option<Get>,
    pub set: Option<Set>,
    pub param: Param,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CreateOptions {
    pub size: u32,
    pub multi_threaded: i8,
    pub options: i32,
}

pub type Create = unsafe extern "C" fn(handle: *mut Handle, name: *const c_char, accessors: *const Accessor, count: usize, options: *const CreateOptions) -> c_long;
pub type Close = unsafe extern "C" fn(handle: Handle) -> c_long;
pub type Write = unsafe extern "C" fn(handle: Handle, name: Property, value: *const Value) -> c_long;

pub const ACTIONSET_NODE: i32 = 0;
pub const CATEGORY_NODE: i32 = 1;
pub const ACTION_NODE: i32 = 2;

#[repr(C)]
pub struct ActionNode {
    pub size: u32,
    pub kind: i32,
    pub next: *const ActionNode,
    pub children: *const ActionNode,
    pub id: *const c_char,
    pub label: *const c_char,
    pub description: *const c_char,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_value_is_136_bytes_with_the_type_first_and_the_union_on_an_eight_byte_boundary() {
        assert_eq!(std::mem::size_of::<Value>(), 136);
        assert_eq!(std::mem::align_of::<Value>(), 8);
        assert_eq!(std::mem::offset_of!(Value, data), 8);
        assert_eq!(std::mem::size_of::<Accessor>(), 32);
        assert_eq!(std::mem::size_of::<CreateOptions>(), 12);
        assert_eq!(std::mem::size_of::<ActionNode>(), 48);
    }

    #[test]
    fn the_result_codes_follow_make_result_code_of_the_sdk() {
        assert_eq!(make_result_code(0), 0);
        assert_eq!(make_result_code(-3), -3);
        assert_eq!(make_result_code(INVALID_OPERATION) as u32, 0x8004_0001);
        assert_eq!(make_result_code(NO_DATA_AVAILABLE) as u32, 0x8004_0078);
    }

    #[test]
    fn kicad_registers_twenty_nine_accessors_and_a_property_has_one_type() {
        assert_eq!(ACCESSORS.len(), 29);
        let mut names: Vec<_> = ACCESSORS.iter().map(|row| row.0).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 29);
    }
}
