use blitz_dom::{Document, EventHandler};
use blitz_traits::events::{DomEvent, DomEventData, EventState};
use rustscript_core::{App, EventData, NodeId};

use crate::dom::{Anchors, NativeDom, outward};

pub(crate) struct Bridge<'a> {
    pub app: &'a mut App,
    pub anchors: Anchors,
}

fn translate(data: &DomEventData) -> Option<(&'static str, EventData)> {
    let plain = EventData::default;

    let key = |key: &blitz_traits::events::BlitzKeyEvent| EventData {
        key: key.key.to_string(),
        ..EventData::default()
    };

    match data {
        DomEventData::Click(_) => Some(("click", plain())),
        DomEventData::DoubleClick(_) => Some(("dblclick", plain())),
        DomEventData::Focus(_) => Some(("focus", plain())),
        DomEventData::Blur(_) => Some(("blur", plain())),
        DomEventData::KeyDown(event) => Some(("keydown", key(event))),
        DomEventData::KeyUp(event) => Some(("keyup", key(event))),
        DomEventData::Input(input) => Some((
            "input",
            EventData {
                value: input.value.clone(),
                ..EventData::default()
            },
        )),
        _ => None,
    }
}

fn alternatives(event: &'static str) -> &'static [&'static str] {
    match event {
        "input" => &["input", "change"],
        "click" => &["click"],
        "dblclick" => &["dblclick"],
        "focus" => &["focus"],
        "blur" => &["blur"],
        "keydown" => &["keydown"],
        "keyup" => &["keyup"],
        _ => &[],
    }
}

impl Bridge<'_> {
    fn listener(&self, chain: &[blitz_dom::NodeId], event: &'static str) -> Option<(NodeId, &'static str)> {
        alternatives(event).iter().find_map(|name| {
            chain
                .iter()
                .map(|node| outward(*node))
                .find(|node| self.app.listens(*node, name))
                .map(|node| (node, *name))
        })
    }
}

impl EventHandler for Bridge<'_> {
    fn handle_event(
        &mut self,
        chain: &[blitz_dom::NodeId],
        event: &mut DomEvent,
        document: &mut dyn Document,
        state: &mut EventState,
    ) {
        let Some((event, data)) = translate(&event.data) else {
            return;
        };

        let Some((node, event)) = self.listener(chain, event) else {
            return;
        };

        let mut guard = document.inner_mut();
        let mut dom = NativeDom::new(&mut guard, self.anchors);

        if let Err(problem) = self.app.dispatch(&mut dom, node, event, &data) {
            eprintln!("{problem}");
        }

        drop(dom);
        state.request_redraw();
    }
}
