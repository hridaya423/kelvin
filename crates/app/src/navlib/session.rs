// Port of KiCad 10.0.8 thirdparty/3dxware_sdk/inc/SpaceMouse/CNavigation3D.hpp (Open with the accessor table, EnableNavigation, PutFrameTimingSource, AddCommandSet). Forced by the 3Dconnexion library: it calls the accessors from its own threads (NlCreate with bMultiThreaded), so each call goes to the thread of the window and is answered there.

use std::collections::VecDeque;
use std::ffi::{CStr, CString, c_long};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::abi::{self, Access, Accessor, ActionNode, CreateOptions, Handle, Param, Property, Value, ValueData};
use super::loader::Library;

pub use rune::Waker;

const ANSWER_TIME: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Profile {
    Viewer3d,
    FootprintProperties,
    Pcbnew,
    Schematic,
}

impl Profile {
    pub fn hint(self) -> &'static str {
        match self {
            Profile::Viewer3d => "KiCAD 3D",
            Profile::FootprintProperties => "KiCAD Footprint Properties",
            Profile::Pcbnew => "KiCAD PCB",
            Profile::Schematic => "KiCAD Eeschema",
        }
    }

    pub fn command_set(self) -> (&'static str, &'static str) {
        match self {
            Profile::Viewer3d | Profile::FootprintProperties => ("EDA_3D_CANVAS", "3D Viewer"),
            Profile::Pcbnew => ("PCB_DRAW_PANEL_GAL", "PCB Viewer"),
            Profile::Schematic => ("SCH_DRAW_PANEL", "Schematic Editor"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Data {
    None,
    Bool(bool),
    Long(i64),
    Double(f64),
    Point([f64; 3]),
    Plane([f64; 4]),
    Bounds([f64; 6]),
    Matrix([f64; 16]),
    Text(String),
}

pub type Answer = Result<Data, c_long>;

pub struct Call {
    pub profile: Profile,
    pub name: &'static str,
    pub write: bool,
    pub data: Data,
    reply: Sender<Answer>,
}

impl Call {
    pub fn answer(self, answer: Answer) {
        let _ = self.reply.send(answer);
    }
}

#[derive(Default)]
pub struct Mailbox {
    queue: Mutex<VecDeque<Call>>,
    waker: Mutex<Option<Waker>>,
}

impl Mailbox {
    pub fn connect(&self, waker: Waker) {
        *self.waker.lock().unwrap() = Some(waker);
    }

    pub fn take(&self) -> Vec<Call> {
        self.queue.lock().unwrap().drain(..).collect()
    }

    fn post(&self, call: Call) {
        self.queue.lock().unwrap().push_back(call);
        if let Some(waker) = self.waker.lock().unwrap().as_ref() {
            waker();
        }
    }
}

struct Shared {
    profile: Profile,
    mailbox: Arc<Mailbox>,
}

impl Shared {
    fn call(&self, name: &'static str, write: bool, data: Data) -> Answer {
        let (reply, answer) = channel();
        self.mailbox.post(Call { profile: self.profile, name, write, data, reply });
        answer.recv_timeout(ANSWER_TIME).unwrap_or(Err(abi::ERROR))
    }
}

fn property_name(name: Property) -> Option<(&'static str, i32)> {
    if name.is_null() {
        return None;
    }
    let name = unsafe { CStr::from_ptr(name) }.to_str().ok()?;
    abi::ACCESSORS.iter().find(|row| row.0 == name).map(|row| (row.0, row.2))
}

unsafe fn data_of(value: &Value) -> Data {
    unsafe {
        match value.kind {
            abi::BOOL => Data::Bool(value.data.b != 0),
            abi::LONG => Data::Long(i64::from(value.data.l)),
            abi::FLOAT => Data::Double(f64::from(value.data.f)),
            abi::DOUBLE => Data::Double(value.data.d),
            abi::POINT | abi::VECTOR => Data::Point(value.data.point),
            abi::PLANE => Data::Plane(value.data.plane),
            abi::BOX | abi::FRUSTUM => Data::Bounds(value.data.bounds),
            abi::MATRIX => Data::Matrix(value.data.matrix),
            abi::STRING | abi::CSTR => {
                let text = value.data.string;
                if text.p.is_null() {
                    Data::Text(String::new())
                } else {
                    Data::Text(String::from_utf8_lossy(std::slice::from_raw_parts(text.p.cast::<u8>(), text.length)).into_owned())
                }
            }
            _ => Data::None,
        }
    }
}

unsafe extern "C" fn get_property(param: Param, name: Property, value: *mut Value) -> c_long {
    let Some((name, kind)) = property_name(name) else { return abi::make_result_code(abi::PROPERTY_NOT_FOUND) };
    if value.is_null() {
        return abi::make_result_code(abi::INVALID_ARGUMENT);
    }
    let shared = unsafe { &*(param as *const Shared) };
    match shared.call(name, false, Data::None) {
        Ok(data) => {
            let written = match (kind, data) {
                (abi::BOOL, Data::Bool(b)) => ValueData { b: u32::from(b) },
                (abi::LONG, Data::Long(l)) => ValueData { l: l as c_long },
                (abi::DOUBLE, Data::Double(d)) => ValueData { d },
                (abi::POINT | abi::VECTOR, Data::Point(point)) => ValueData { point },
                (abi::PLANE, Data::Plane(plane)) => ValueData { plane },
                (abi::BOX | abi::FRUSTUM, Data::Bounds(bounds)) => ValueData { bounds },
                (abi::MATRIX, Data::Matrix(matrix)) => ValueData { matrix },
                _ => return abi::make_result_code(abi::INVALID_ARGUMENT),
            };
            unsafe {
                (*value).kind = kind;
                (*value).data = written;
            }
            0
        }
        Err(code) => code,
    }
}

unsafe extern "C" fn set_property(param: Param, name: Property, value: *const Value) -> c_long {
    let Some((name, _)) = property_name(name) else { return abi::make_result_code(abi::PROPERTY_NOT_FOUND) };
    if value.is_null() {
        return abi::make_result_code(abi::INVALID_ARGUMENT);
    }
    let shared = unsafe { &*(param as *const Shared) };
    let data = unsafe { data_of(&*value) };
    match shared.call(name, true, data) {
        Ok(_) => 0,
        Err(code) => code,
    }
}

pub struct Session {
    library: Arc<Library>,
    handle: Handle,
    _shared: Arc<Shared>,
    _names: Vec<CString>,
    _commands: Vec<CommandTree>,
}

unsafe impl Send for Session {}

impl Session {
    pub fn open(library: Arc<Library>, profile: Profile, mailbox: Arc<Mailbox>) -> Result<Session, String> {
        let shared = Arc::new(Shared { profile, mailbox });
        let param = Arc::as_ptr(&shared) as usize as Param;
        let names: Vec<CString> = abi::ACCESSORS.iter().map(|row| CString::new(row.0).unwrap()).collect();
        let accessors: Vec<Accessor> = abi::ACCESSORS
            .iter()
            .zip(&names)
            .map(|(row, name)| Accessor {
                name: name.as_ptr(),
                get: matches!(row.1, Access::Get | Access::Both).then_some(get_property as abi::Get),
                set: matches!(row.1, Access::Set | Access::Both).then_some(set_property as abi::Set),
                param,
            })
            .collect();
        let options = CreateOptions { size: std::mem::size_of::<CreateOptions>() as u32, multi_threaded: 1, options: 0 };
        let hint = CString::new(profile.hint()).unwrap();
        let mut handle: Handle = 0;
        let code = unsafe { (library.create)(&mut handle, hint.as_ptr(), accessors.as_ptr(), accessors.len(), &options) };
        if code != 0 {
            return Err(format!("NlCreate failed with {code:#x}"));
        }
        Ok(Session { library, handle, _shared: shared, _names: names, _commands: Vec::new() })
    }

    fn write(&self, name: &str, value: &Value) -> Result<(), c_long> {
        let name = CString::new(name).unwrap();
        match unsafe { (self.library.write)(self.handle, name.as_ptr(), value) } {
            0 => Ok(()),
            code => Err(code),
        }
    }

    pub fn write_bool(&self, name: &str, on: bool) -> Result<(), c_long> {
        let mut value = Value::empty(abi::BOOL);
        value.data.b = u32::from(on);
        self.write(name, &value)
    }

    pub fn write_long(&self, name: &str, number: i64) -> Result<(), c_long> {
        let mut value = Value::empty(abi::LONG);
        value.data.l = number as c_long;
        self.write(name, &value)
    }

    pub fn write_text(&self, name: &str, text: &str) -> Result<(), c_long> {
        let mut value = Value::empty(abi::STRING);
        value.data.string = abi::Str { p: text.as_ptr().cast(), length: text.len() };
        self.write(name, &value)
    }

    pub fn enable_navigation(&self, on: bool) -> Result<(), c_long> {
        self.write_bool(abi::ACTIVE, on)
    }

    pub fn set_focus(&self, focus: bool) -> Result<(), c_long> {
        self.write_bool(abi::FOCUS, focus)
    }

    pub fn put_frame_timing_source_space_mouse(&self) -> Result<(), c_long> {
        self.write_long(abi::FRAME_TIMING_SOURCE, 0)
    }

    pub fn add_command_set(&mut self, set: &CommandSet) -> Result<(), c_long> {
        self.write_text(abi::COMMANDS_ACTIVE_SET, &set.id)?;
        let tree = CommandTree::build(set);
        let mut value = Value::empty(abi::ACTIONNODEEXPTR);
        value.data.node = tree.root();
        let written = self.write(abi::COMMANDS_TREE, &value);
        self._commands.push(tree);
        written
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            (self.library.close)(self.handle);
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    pub id: String,
    pub label: String,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CommandSet {
    pub id: String,
    pub label: String,
    pub items: Vec<CommandItem>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CommandItem {
    Category { id: String, label: String, items: Vec<CommandItem> },
    Command(Command),
}

pub struct CommandTree {
    nodes: Vec<Box<ActionNode>>,
    strings: Vec<CString>,
}

impl CommandTree {
    pub fn build(set: &CommandSet) -> CommandTree {
        let mut tree = CommandTree { nodes: Vec::new(), strings: Vec::new() };
        let root = tree.node(abi::ACTIONSET_NODE, &set.id, Some(&set.label), None);
        let children = tree.items(&set.items);
        tree.nodes[root].children = children;
        tree
    }

    pub fn root(&self) -> *const ActionNode {
        &*self.nodes[0]
    }

    fn string(&mut self, text: &str) -> *const std::ffi::c_char {
        let owned = CString::new(text.replace('\0', "")).unwrap();
        let at = owned.as_ptr();
        self.strings.push(owned);
        at
    }

    fn node(&mut self, kind: i32, id: &str, label: Option<&str>, description: Option<&str>) -> usize {
        let (id, label, description) = (self.string(id), label.map_or(std::ptr::null(), |label| self.string(label)), description.map_or(std::ptr::null(), |description| self.string(description)));
        self.nodes.push(Box::new(ActionNode { size: std::mem::size_of::<ActionNode>() as u32, kind, next: std::ptr::null(), children: std::ptr::null(), id, label, description }));
        self.nodes.len() - 1
    }

    fn items(&mut self, items: &[CommandItem]) -> *const ActionNode {
        let mut previous: Option<usize> = None;
        let mut first: *const ActionNode = std::ptr::null();
        for item in items {
            let at = match item {
                CommandItem::Category { id, label, items } => {
                    let at = self.node(abi::CATEGORY_NODE, id, Some(label), None);
                    let children = self.items(items);
                    self.nodes[at].children = children;
                    at
                }
                CommandItem::Command(command) => self.node(abi::ACTION_NODE, &command.id, Some(&command.label), Some(&command.description)),
            };
            let pointer: *const ActionNode = &*self.nodes[at];
            match previous {
                Some(before) => self.nodes[before].next = pointer,
                None => first = pointer,
            }
            previous = Some(at);
        }
        first
    }
}

unsafe impl Send for CommandTree {}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(at: *const std::ffi::c_char) -> String {
        if at.is_null() { String::new() } else { unsafe { CStr::from_ptr(at) }.to_string_lossy().into_owned() }
    }

    fn walk(node: *const ActionNode, depth: usize, out: &mut Vec<String>) {
        let mut at = node;
        while !at.is_null() {
            let n = unsafe { &*at };
            out.push(format!("{}{}:{}:{}", " ".repeat(depth), n.kind, text(n.id), text(n.label)));
            walk(n.children, depth + 1, out);
            at = n.next;
        }
    }

    #[test]
    fn the_command_tree_links_siblings_by_next_and_children_by_children_in_the_order_given() {
        let command = |id: &str| CommandItem::Command(Command { id: id.into(), label: id.to_uppercase(), description: "d".into() });
        let set = CommandSet {
            id: "SET".into(),
            label: "Set".into(),
            items: vec![CommandItem::Category { id: "A".into(), label: "A".into(), items: vec![command("a.one"), command("a.two")] }, CommandItem::Category { id: "A.B".into(), label: "B".into(), items: vec![command("b.one")] }, command("top")],
        };
        let tree = CommandTree::build(&set);
        let mut lines = Vec::new();
        walk(tree.root(), 0, &mut lines);
        assert_eq!(lines, ["0:SET:Set", " 1:A:A", "  2:a.one:A.ONE", "  2:a.two:A.TWO", " 1:A.B:B", "  2:b.one:B.ONE", " 2:top:TOP"]);
    }
}
