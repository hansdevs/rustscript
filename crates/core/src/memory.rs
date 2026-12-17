use std::collections::HashMap;

use crate::dom::{Dom, NodeId};

const BODY: NodeId = NodeId(0);

const VOID_TAGS: &[&str] = &["br", "hr", "img", "input"];

enum Node {
    Text(String),
    Element(ElementNode),
}

#[derive(Default)]
struct ElementNode {
    tag: String,
    attributes: Vec<(String, String)>,
    children: Vec<NodeId>,
    listening: Vec<String>,
}

pub struct MemoryDom {
    nodes: HashMap<NodeId, Node>,
    parents: HashMap<NodeId, NodeId>,
    next: u64,
    stylesheet: String,
    title: String,
    drawings: HashMap<NodeId, String>,
    pictures: Vec<String>,
    changes: usize,
}

impl Default for MemoryDom {
    fn default() -> Self {
        let body = ElementNode {
            tag: "body".to_string(),
            ..ElementNode::default()
        };

        MemoryDom {
            nodes: HashMap::from([(BODY, Node::Element(body))]),
            parents: HashMap::new(),
            next: 1,
            stylesheet: String::new(),
            title: String::new(),
            drawings: HashMap::new(),
            pictures: Vec::new(),
            changes: 0,
        }
    }
}

impl MemoryDom {
    pub fn new() -> Self {
        MemoryDom::default()
    }

    pub fn changes(&self) -> usize {
        self.changes
    }

    pub fn reset_changes(&mut self) {
        self.changes = 0;
    }

    pub fn stylesheet(&self) -> &str {
        &self.stylesheet
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn drawing(&self, node: NodeId) -> Option<&str> {
        self.drawings.get(&node).map(String::as_str)
    }

    pub fn pictures(&self) -> &[String] {
        &self.pictures
    }

    pub fn body_attribute(&self, name: &str) -> Option<&str> {
        self.attribute(BODY, name)
    }

    pub fn attribute(&self, node: NodeId, name: &str) -> Option<&str> {
        self.element(node)?
            .attributes
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, value)| value.as_str())
    }

    pub fn find(&self, tag: &str, text: &str) -> Option<NodeId> {
        self.search(BODY, &|dom, node| {
            dom.element(node).is_some_and(|element| element.tag == tag) && dom.text(node) == text
        })
    }

    pub fn find_tag(&self, tag: &str) -> Option<NodeId> {
        self.search(BODY, &|dom, node| {
            dom.element(node).is_some_and(|element| element.tag == tag)
        })
    }

    pub fn listening(&self, node: NodeId, event: &str) -> bool {
        self.element(node)
            .is_some_and(|element| element.listening.iter().any(|known| known == event))
    }

    pub fn text(&self, node: NodeId) -> String {
        match self.nodes.get(&node) {
            Some(Node::Text(text)) => text.clone(),
            Some(Node::Element(element)) => element.children.iter().map(|child| self.text(*child)).collect(),
            None => String::new(),
        }
    }

    pub fn html(&self) -> String {
        let mut html = String::new();

        for child in self.children(BODY) {
            self.write(child, &mut html);
        }

        html
    }

    fn search(&self, node: NodeId, matches: &dyn Fn(&MemoryDom, NodeId) -> bool) -> Option<NodeId> {
        if node != BODY && matches(self, node) {
            return Some(node);
        }

        self.children(node)
            .into_iter()
            .find_map(|child| self.search(child, matches))
    }

    fn element(&self, node: NodeId) -> Option<&ElementNode> {
        match self.nodes.get(&node)? {
            Node::Element(element) => Some(element),
            Node::Text(_) => None,
        }
    }

    fn element_mut(&mut self, node: NodeId) -> Option<&mut ElementNode> {
        match self.nodes.get_mut(&node)? {
            Node::Element(element) => Some(element),
            Node::Text(_) => None,
        }
    }

    fn children(&self, node: NodeId) -> Vec<NodeId> {
        self.element(node)
            .map(|element| element.children.clone())
            .unwrap_or_default()
    }

    fn write(&self, node: NodeId, html: &mut String) {
        let element = match self.nodes.get(&node) {
            Some(Node::Element(element)) => element,
            Some(Node::Text(text)) => return html.push_str(&escape(text)),
            None => return,
        };

        html.push('<');
        html.push_str(&element.tag);

        for (name, value) in &element.attributes {
            html.push_str(&format!(" {name}=\"{}\"", escape(value)));
        }

        html.push('>');

        if VOID_TAGS.contains(&element.tag.as_str()) {
            return;
        }

        for child in &element.children {
            self.write(*child, html);
        }

        html.push_str(&format!("</{}>", element.tag));
    }

    fn insert(&mut self, node: Node) -> NodeId {
        let id = NodeId(self.next);

        self.next += 1;
        self.changes += 1;
        self.nodes.insert(id, node);

        id
    }

    fn detach(&mut self, node: NodeId) {
        let Some(parent) = self.parents.remove(&node) else {
            return;
        };

        if let Some(element) = self.element_mut(parent) {
            element.children.retain(|sibling| *sibling != node);
        }
    }
}

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

impl Dom for MemoryDom {
    fn body(&mut self) -> NodeId {
        BODY
    }

    fn create_element(&mut self, tag: &str) -> NodeId {
        self.insert(Node::Element(ElementNode {
            tag: tag.to_string(),
            ..ElementNode::default()
        }))
    }

    fn create_text(&mut self, text: &str) -> NodeId {
        self.insert(Node::Text(text.to_string()))
    }

    fn set_text(&mut self, node: NodeId, text: &str) {
        self.changes += 1;

        if let Some(Node::Text(current)) = self.nodes.get_mut(&node) {
            *current = text.to_string();
        }
    }

    fn set_attribute(&mut self, node: NodeId, name: &str, value: &str) {
        self.changes += 1;

        let Some(element) = self.element_mut(node) else {
            return;
        };

        match element.attributes.iter_mut().find(|(known, _)| known == name) {
            Some(slot) => slot.1 = value.to_string(),
            None => element.attributes.push((name.to_string(), value.to_string())),
        }
    }

    fn remove_attribute(&mut self, node: NodeId, name: &str) {
        self.changes += 1;

        if let Some(element) = self.element_mut(node) {
            element.attributes.retain(|(known, _)| known != name);
        }
    }

    fn append(&mut self, parent: NodeId, child: NodeId) {
        self.changes += 1;
        self.detach(child);
        self.parents.insert(child, parent);

        if let Some(element) = self.element_mut(parent) {
            element.children.push(child);
        }
    }

    fn insert_before(&mut self, parent: NodeId, child: NodeId, before: NodeId) {
        self.changes += 1;
        self.detach(child);
        self.parents.insert(child, parent);

        let Some(element) = self.element_mut(parent) else {
            return;
        };

        let index = element
            .children
            .iter()
            .position(|sibling| *sibling == before)
            .unwrap_or(element.children.len());

        element.children.insert(index, child);
    }

    fn remove(&mut self, node: NodeId) {
        self.changes += 1;
        self.detach(node);
        self.nodes.remove(&node);
        self.drawings.remove(&node);
    }

    fn forget(&mut self, node: NodeId) {
        self.parents.remove(&node);
        self.nodes.remove(&node);
        self.drawings.remove(&node);
    }

    fn listen(&mut self, node: NodeId, event: &str) {
        self.changes += 1;

        if let Some(element) = self.element_mut(node) {
            element.listening.push(event.to_string());
        }
    }

    fn unlisten(&mut self, node: NodeId, event: &str) {
        self.changes += 1;

        if let Some(element) = self.element_mut(node) {
            element.listening.retain(|known| known != event);
        }
    }

    fn load_image(&mut self, number: usize, source: &str) {
        self.pictures.resize(number + 1, String::new());
        self.pictures[number] = source.to_string();
    }

    fn draw(&mut self, node: NodeId, shapes: &str) {
        self.changes += 1;
        self.drawings.insert(node, shapes.to_string());
    }

    fn set_stylesheet(&mut self, css: &str) {
        self.stylesheet = css.to_string();
    }

    fn set_title(&mut self, title: &str) {
        self.title = title.to_string();
    }
}
