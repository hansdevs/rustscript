use blitz_dom::{BaseDocument, DocumentMutator, LocalName, QualName, ns};
use rustscript_core::{Dom, NodeId};

#[derive(Clone, Copy)]
pub(crate) struct Anchors {
    pub body: blitz_dom::NodeId,
    pub stylesheet: blitz_dom::NodeId,
    pub title: blitz_dom::NodeId,
}

pub(crate) struct NativeDom<'a> {
    mutator: DocumentMutator<'a>,
    anchors: Anchors,
}

pub(crate) fn element_name(tag: &str) -> QualName {
    QualName::new(None, ns!(html), LocalName::from(tag))
}

fn attribute_name(name: &str) -> QualName {
    QualName::new(None, ns!(), LocalName::from(name))
}

pub(crate) fn outward(node: blitz_dom::NodeId) -> NodeId {
    NodeId(node.as_u64())
}

fn inward(node: NodeId) -> blitz_dom::NodeId {
    blitz_dom::NodeId::from_u64(node.0)
}

impl<'a> NativeDom<'a> {
    pub fn new(document: &'a mut BaseDocument, anchors: Anchors) -> Self {
        NativeDom {
            mutator: document.mutate(),
            anchors,
        }
    }
}

impl Dom for NativeDom<'_> {
    fn body(&mut self) -> NodeId {
        outward(self.anchors.body)
    }

    fn create_element(&mut self, tag: &str) -> NodeId {
        outward(self.mutator.create_element(element_name(tag), Vec::new()))
    }

    fn create_text(&mut self, text: &str) -> NodeId {
        outward(self.mutator.create_text_node(text))
    }

    fn set_text(&mut self, node: NodeId, text: &str) {
        self.mutator.set_node_text(inward(node), text);
    }

    fn set_attribute(&mut self, node: NodeId, name: &str, value: &str) {
        self.mutator
            .set_attribute(inward(node), attribute_name(name), value);
    }

    fn remove_attribute(&mut self, node: NodeId, name: &str) {
        self.mutator.clear_attribute(inward(node), attribute_name(name));
    }

    fn append(&mut self, parent: NodeId, child: NodeId) {
        self.mutator.append_children(inward(parent), &[inward(child)]);
    }

    fn insert_before(&mut self, _parent: NodeId, child: NodeId, before: NodeId) {
        self.mutator.insert_nodes_before(inward(before), &[inward(child)]);
    }

    fn remove(&mut self, node: NodeId) {
        self.mutator.remove_and_drop_node(inward(node));
    }

    fn forget(&mut self, _node: NodeId) {}

    fn listen(&mut self, _node: NodeId, _event: &str) {}

    fn unlisten(&mut self, _node: NodeId, _event: &str) {}

    fn load_image(&mut self, _number: usize, _source: &str) {}

    fn draw(&mut self, _node: NodeId, _shapes: &str) {}

    fn set_stylesheet(&mut self, css: &str) {
        self.mutator.set_node_text(self.anchors.stylesheet, css);
    }

    fn set_title(&mut self, title: &str) {
        self.mutator.set_node_text(self.anchors.title, title);
    }
}
