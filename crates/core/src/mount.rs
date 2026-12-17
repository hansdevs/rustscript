use std::collections::HashMap;
use std::rc::Rc;

use crate::dom::{Dom, NodeId};
use crate::render::{VElement, VNode};
use crate::safe;

struct Mounted {
    node: NodeId,
    kind: Kind,
}

enum Kind {
    Text(String),
    Element(MountedElement),
}

impl Mounted {
    fn fits(&self, wanted: &VNode) -> bool {
        match (&self.kind, wanted) {
            (Kind::Text(_), VNode::Text(_)) => true,
            (Kind::Element(current), VNode::Element(element)) => current.tag == element.tag,
            _ => false,
        }
    }
}

#[derive(Default)]
struct MountedElement {
    tag: String,
    attributes: Vec<(String, String)>,
    listening: Vec<String>,
    drawing: Option<String>,
    children: Vec<Mounted>,
}

pub struct Tree {
    root: Mounted,
    listeners: HashMap<(NodeId, String), usize>,
    pictures: usize,
}

impl Tree {
    pub fn new(dom: &mut dyn Dom) -> Self {
        let body = MountedElement {
            tag: "body".to_string(),
            ..MountedElement::default()
        };

        Tree {
            root: Mounted {
                node: dom.body(),
                kind: Kind::Element(body),
            },
            listeners: HashMap::new(),
            pictures: 0,
        }
    }

    pub fn handler(&self, node: NodeId, event: &str) -> Option<usize> {
        self.listeners.get(&(node, event.to_string())).copied()
    }

    pub fn patch(&mut self, root: &VElement, pictures: &[Rc<str>], dom: &mut dyn Dom) {
        for (number, source) in pictures.iter().enumerate().skip(self.pictures) {
            dom.load_image(number, source);
        }

        self.pictures = pictures.len();
        self.listeners.clear();

        let mut patcher = Patcher {
            dom,
            listeners: &mut self.listeners,
        };

        if let Kind::Element(body) = &mut self.root.kind {
            patcher.element(self.root.node, body, root);
        }
    }
}

struct Patcher<'a> {
    dom: &'a mut dyn Dom,
    listeners: &'a mut HashMap<(NodeId, String), usize>,
}

impl Patcher<'_> {
    fn node(&mut self, mounted: &mut Mounted, wanted: &VNode) {
        match (&mut mounted.kind, wanted) {
            (Kind::Text(current), VNode::Text(text)) => {
                if current != text {
                    self.dom.set_text(mounted.node, text);
                    *current = text.clone();
                }
            }

            (Kind::Element(current), VNode::Element(element)) => {
                self.element(mounted.node, current, element);
            }

            _ => {}
        }
    }

    fn element(&mut self, node: NodeId, current: &mut MountedElement, wanted: &VElement) {
        let touched = self.attributes(node, current, wanted);

        self.listen(node, current, wanted);
        self.children(node, current, wanted);
        self.draw(node, current, wanted, touched);
    }

    fn attributes(&mut self, node: NodeId, current: &mut MountedElement, wanted: &VElement) -> bool {
        let mut touched = false;

        for (name, value) in &wanted.attributes {
            let unchanged = current
                .attributes
                .iter()
                .any(|(known, held)| known == name && held == value);

            if !unchanged {
                self.dom.set_attribute(node, name, safe::attribute(name, value));
                touched = true;
            }
        }

        for (name, _) in &current.attributes {
            let kept = wanted.attributes.iter().any(|(wanted, _)| wanted == name);

            if !kept {
                self.dom.remove_attribute(node, name);
                touched = true;
            }
        }

        current.attributes = wanted.attributes.clone();

        touched
    }

    fn listen(&mut self, node: NodeId, current: &mut MountedElement, wanted: &VElement) {
        for (event, handler) in &wanted.listeners {
            if !current.listening.contains(event) {
                self.dom.listen(node, event);
                current.listening.push(event.clone());
            }

            self.listeners.insert((node, event.clone()), *handler);
        }

        let dom = &mut *self.dom;

        current.listening.retain(|event| {
            let still_wanted = wanted.listeners.iter().any(|(name, _)| name == event);

            if !still_wanted {
                dom.unlisten(node, event);
            }

            still_wanted
        });
    }

    fn draw(&mut self, node: NodeId, current: &mut MountedElement, wanted: &VElement, touched: bool) {
        let wiped = touched && wanted.drawing.is_some();

        if current.drawing == wanted.drawing && !wiped {
            return;
        }

        self.dom.draw(node, wanted.drawing.as_deref().unwrap_or_default());
        current.drawing = wanted.drawing.clone();
    }

    fn children(&mut self, node: NodeId, current: &mut MountedElement, wanted: &VElement) {
        let mut leading = std::mem::take(&mut current.children);
        let wanted = &wanted.children;

        let head = leading
            .iter()
            .zip(wanted)
            .take_while(|(mounted, child)| mounted.fits(child))
            .count();

        let tail = leading[head..]
            .iter()
            .rev()
            .zip(wanted[head..].iter().rev())
            .take_while(|(mounted, child)| mounted.fits(child))
            .count();

        let mut removed = leading.split_off(head);
        let mut trailing = removed.split_off(removed.len() - tail);
        let (wanted_head, rest) = wanted.split_at(head);
        let (inserted, wanted_tail) = rest.split_at(rest.len() - tail);

        for (mounted, child) in leading.iter_mut().zip(wanted_head) {
            self.node(mounted, child);
        }

        for surplus in removed.drain(..).rev() {
            self.forget_children(&surplus);
            self.dom.remove(surplus.node);
        }

        let anchor = trailing.first().map(|mounted| mounted.node);

        for child in inserted {
            let mounted = self.create(child);

            match anchor {
                Some(anchor) => self.dom.insert_before(node, mounted.node, anchor),
                None => self.dom.append(node, mounted.node),
            }

            leading.push(mounted);
        }

        for (mounted, child) in trailing.iter_mut().zip(wanted_tail) {
            self.node(mounted, child);
        }

        leading.append(&mut trailing);
        current.children = leading;
    }

    fn create(&mut self, wanted: &VNode) -> Mounted {
        let element = match wanted {
            VNode::Element(element) => element,
            VNode::Text(text) => {
                return Mounted {
                    node: self.dom.create_text(text),
                    kind: Kind::Text(text.clone()),
                };
            }
        };

        let node = self.dom.create_element(&element.tag);

        let mut mounted = MountedElement {
            tag: element.tag.clone(),
            ..MountedElement::default()
        };

        self.element(node, &mut mounted, element);

        Mounted {
            node,
            kind: Kind::Element(mounted),
        }
    }

    fn forget_children(&mut self, mounted: &Mounted) {
        let Kind::Element(element) = &mounted.kind else {
            return;
        };

        for child in &element.children {
            self.forget_children(child);
            self.dom.forget(child.node);
        }
    }
}
