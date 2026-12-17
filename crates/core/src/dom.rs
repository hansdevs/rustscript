#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub u64);

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EventData {
    pub value: String,
    pub key: String,
    pub checked: bool,
    pub x: f64,
    pub y: f64,
    pub dt: f64,
}

pub trait Dom {
    fn body(&mut self) -> NodeId;

    fn create_element(&mut self, tag: &str) -> NodeId;

    fn create_text(&mut self, text: &str) -> NodeId;

    fn set_text(&mut self, node: NodeId, text: &str);

    fn set_attribute(&mut self, node: NodeId, name: &str, value: &str);

    fn remove_attribute(&mut self, node: NodeId, name: &str);

    fn append(&mut self, parent: NodeId, child: NodeId);

    fn insert_before(&mut self, parent: NodeId, child: NodeId, before: NodeId);

    fn remove(&mut self, node: NodeId);

    fn forget(&mut self, node: NodeId);

    fn listen(&mut self, node: NodeId, event: &str);

    fn unlisten(&mut self, node: NodeId, event: &str);

    fn load_image(&mut self, number: usize, source: &str);

    fn draw(&mut self, node: NodeId, shapes: &str);

    fn set_stylesheet(&mut self, css: &str);

    fn set_title(&mut self, title: &str);
}
