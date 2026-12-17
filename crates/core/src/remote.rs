use crate::dom::{Dom, NodeId};

const BODY: NodeId = NodeId(0);

pub enum Part<'a> {
    Node(NodeId),
    Number(usize),
    Text(&'a str),
}

#[derive(Default)]
pub struct RemoteDom {
    created: u64,
    operations: Vec<String>,
}

pub fn quoted(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);

    quoted.push('"');

    for character in text.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            control if (control as u32) < 0x20 => quoted.push_str(&format!("\\u{:04x}", control as u32)),
            other => quoted.push(other),
        }
    }

    quoted.push('"');
    quoted
}

impl RemoteDom {
    pub fn new() -> Self {
        RemoteDom::default()
    }

    pub fn send(&mut self, name: &str, parts: &[Part]) {
        let mut operation = format!("[{}", quoted(name));

        for part in parts {
            operation.push(',');

            match part {
                Part::Node(node) => operation.push_str(&node.0.to_string()),
                Part::Number(number) => operation.push_str(&number.to_string()),
                Part::Text(text) => operation.push_str(&quoted(text)),
            }
        }

        operation.push(']');
        self.operations.push(operation);
    }

    pub fn take(&mut self) -> String {
        let batch = format!("[{}]", self.operations.join(","));

        self.operations.clear();
        batch
    }

    fn create(&mut self, name: &str, content: &str) -> NodeId {
        self.created += 1;

        let node = NodeId(self.created);

        self.send(name, &[Part::Node(node), Part::Text(content)]);
        node
    }
}

impl Dom for RemoteDom {
    fn body(&mut self) -> NodeId {
        BODY
    }

    fn create_element(&mut self, tag: &str) -> NodeId {
        self.create("element", tag)
    }

    fn create_text(&mut self, text: &str) -> NodeId {
        self.create("text", text)
    }

    fn set_text(&mut self, node: NodeId, text: &str) {
        self.send("set_text", &[Part::Node(node), Part::Text(text)]);
    }

    fn set_attribute(&mut self, node: NodeId, name: &str, value: &str) {
        self.send(
            "set_attribute",
            &[Part::Node(node), Part::Text(name), Part::Text(value)],
        );
    }

    fn remove_attribute(&mut self, node: NodeId, name: &str) {
        self.send("remove_attribute", &[Part::Node(node), Part::Text(name)]);
    }

    fn append(&mut self, parent: NodeId, child: NodeId) {
        self.send("append", &[Part::Node(parent), Part::Node(child)]);
    }

    fn insert_before(&mut self, parent: NodeId, child: NodeId, before: NodeId) {
        self.send(
            "insert_before",
            &[Part::Node(parent), Part::Node(child), Part::Node(before)],
        );
    }

    fn remove(&mut self, node: NodeId) {
        self.send("remove", &[Part::Node(node)]);
    }

    fn forget(&mut self, node: NodeId) {
        self.send("forget", &[Part::Node(node)]);
    }

    fn listen(&mut self, node: NodeId, event: &str) {
        self.send("listen", &[Part::Node(node), Part::Text(event)]);
    }

    fn unlisten(&mut self, node: NodeId, event: &str) {
        self.send("unlisten", &[Part::Node(node), Part::Text(event)]);
    }

    fn load_image(&mut self, number: usize, source: &str) {
        self.send("picture", &[Part::Number(number), Part::Text(source)]);
    }

    fn draw(&mut self, node: NodeId, shapes: &str) {
        self.send("draw", &[Part::Node(node), Part::Text(shapes)]);
    }

    fn set_stylesheet(&mut self, css: &str) {
        self.send("stylesheet", &[Part::Text(css)]);
    }

    fn set_title(&mut self, title: &str) {
        self.send("title", &[Part::Text(title)]);
    }
}
