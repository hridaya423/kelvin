// Port of the parts of wxWidgets 3.2 src/xml/xml.cpp that KiCad 10.0.8 pcbnew/pcb_io/ipc2581/pcb_io_ipc2581.cpp
// uses: element nodes with attributes, child insertion and removal, and wxXmlDocument::Save with an indent step of 2.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeId(usize);

#[derive(Debug, Default)]
struct Node {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<NodeId>,
    parent: Option<NodeId>,
}

#[derive(Debug, Default)]
pub struct XmlDoc {
    nodes: Vec<Node>,
}

impl XmlDoc {
    /// A node without a parent, as `new wxXmlNode( wxXML_ELEMENT_NODE, name )`.
    pub fn new_node(&mut self, name: &str) -> NodeId {
        self.nodes.push(Node { name: name.to_string(), ..Node::default() });
        NodeId(self.nodes.len() - 1)
    }

    pub fn name(&self, node: NodeId) -> &str {
        &self.nodes[node.0].name
    }

    pub fn add_attribute(&mut self, node: NodeId, name: &str, value: &str) {
        self.nodes[node.0].attributes.push((name.to_string(), value.to_string()));
    }

    pub fn attribute(&self, node: NodeId, name: &str) -> String {
        self.nodes[node.0].attributes.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone()).unwrap_or_default()
    }

    pub fn children(&self, node: NodeId) -> &[NodeId] {
        &self.nodes[node.0].children
    }

    pub fn has_children(&self, node: NodeId) -> bool {
        !self.nodes[node.0].children.is_empty()
    }

    pub fn parent(&self, node: NodeId) -> Option<NodeId> {
        self.nodes[node.0].parent
    }

    /// `wxXmlNode::AddChild`.
    pub fn add_child(&mut self, parent: NodeId, child: NodeId) {
        self.nodes[parent.0].children.push(child);
        self.nodes[child.0].parent = Some(parent);
    }

    /// `PCB_IO_IPC2581::insertNode`: the child becomes the first one.
    pub fn insert_first(&mut self, parent: NodeId, child: NodeId) {
        self.nodes[parent.0].children.insert(0, child);
        self.nodes[child.0].parent = Some(parent);
    }

    /// `wxXmlNode::InsertChild`: `child` goes before `before`.
    pub fn insert_before(&mut self, parent: NodeId, child: NodeId, before: NodeId) {
        let index = self.position(parent, before);
        self.nodes[parent.0].children.insert(index, child);
        self.nodes[child.0].parent = Some(parent);
    }

    /// `PCB_IO_IPC2581::insertNodeAfter`.
    pub fn insert_after(&mut self, prev: NodeId, child: NodeId) {
        let parent = self.nodes[prev.0].parent.expect("the previous node has a parent");
        let index = self.position(parent, prev) + 1;
        self.nodes[parent.0].children.insert(index, child);
        self.nodes[child.0].parent = Some(parent);
    }

    /// `wxXmlNode::RemoveChild`.
    pub fn remove_child(&mut self, parent: NodeId, child: NodeId) {
        let index = self.position(parent, child);
        self.nodes[parent.0].children.remove(index);
        self.nodes[child.0].parent = None;
    }

    fn position(&self, parent: NodeId, child: NodeId) -> usize {
        self.nodes[parent.0].children.iter().position(|&c| c == child).expect("the node is a child of its parent")
    }

    /// `wxXmlDocument::Save( stream, 2 )` of a document whose root is `root`.
    pub fn save(&self, root: NodeId) -> String {
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        self.output_node(&mut out, root, 0);
        out.push('\n');
        out
    }

    fn output_node(&self, out: &mut String, node: NodeId, indent: usize) {
        let node = &self.nodes[node.0];
        out.push('<');
        out.push_str(&node.name);
        for (name, value) in &node.attributes {
            out.push(' ');
            out.push_str(name);
            out.push_str("=\"");
            escape(out, value);
            out.push('"');
        }
        if node.children.is_empty() {
            out.push_str("/>");
            return;
        }
        out.push('>');
        for &child in &node.children {
            indentation(out, indent + 2);
            self.output_node(out, child, indent + 2);
        }
        indentation(out, indent);
        out.push_str("</");
        out.push_str(&node.name);
        out.push('>');
    }
}

fn indentation(out: &mut String, indent: usize) {
    out.push('\n');
    out.extend(std::iter::repeat_n(' ', indent));
}

/// `OutputStringEnt( …, XML_ESCAPE_QUOTES )`.
fn escape(out: &mut String, value: &str) {
    for c in value.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#x9;"),
            '\n' => out.push_str("&#xA;"),
            '\r' => out.push_str("&#xD;"),
            c => out.push(c),
        }
    }
}
