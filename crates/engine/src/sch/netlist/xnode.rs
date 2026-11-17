// Port of KiCad 10.0.8 common/xnode.cpp (XNODE::Format, FormatContents) and OUTPUTFORMATTER::Quotes from
// common/richio.cpp.

use crate::sexpr::{self, FormatMode};

#[derive(Debug, Clone)]
pub enum Child {
    Text(String),
    Node(XNode),
}

/// An `XNODE` element: attributes in insertion order, then children.
#[derive(Debug, Clone)]
pub struct XNode {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Child>,
}

impl XNode {
    /// `NETLIST_EXPORTER_XML::node`: an element with a text child when the text is not empty.
    pub fn new(name: &str, text: &str) -> XNode {
        let mut node = XNode { name: name.to_string(), attributes: Vec::new(), children: Vec::new() };
        if !text.is_empty() {
            node.children.push(Child::Text(text.to_string()));
        }
        node
    }

    pub fn attr(&mut self, name: &str, value: &str) -> &mut XNode {
        self.attributes.push((name.to_string(), value.to_string()));
        self
    }

    pub fn add(&mut self, child: XNode) -> &mut XNode {
        self.children.push(Child::Node(child));
        match self.children.last_mut() {
            Some(Child::Node(node)) => node,
            _ => unreachable!("the child was just pushed"),
        }
    }

    pub fn text(&mut self, text: &str) {
        self.children.push(Child::Text(text.to_string()));
    }

    fn format(&self, out: &mut String, has_next: bool) {
        out.push('(');
        out.push_str(&self.name);
        for (name, value) in &self.attributes {
            out.push_str(&format!(" ({name} {})", quotes(value)));
        }
        for (i, child) in self.children.iter().enumerate() {
            match child {
                Child::Node(node) => {
                    if i == 0 {
                        out.push('\n');
                    }
                    node.format(out, i + 1 < self.children.len());
                }
                Child::Text(text) => {
                    out.push(' ');
                    out.push_str(&quotes(text));
                }
            }
        }
        out.push_str(if has_next { ")\n" } else { ")" });
    }

    /// The text `PRETTIFIED_FILE_OUTPUTFORMATTER` writes for the tree.
    pub fn to_sexpr(&self) -> String {
        let mut out = String::new();
        self.format(&mut out, false);
        sexpr::prettify(&out, FormatMode::Normal)
    }
}

/// `OUTPUTFORMATTER::Quotes`.
pub fn quotes(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}
