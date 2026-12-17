use std::cell::RefCell;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::rc::Rc;
use std::task::Context;
use std::time::Instant;

use blitz_dom::{BaseDocument, DocGuard, DocGuardMut, Document, DocumentConfig, EventDriver};
use blitz_traits::events::UiEvent;
use blitz_traits::shell::Viewport;
use rustscript_core::builtins::dice;
use rustscript_core::{App, Bundle, Diagnostic, Hooks};

use crate::dom::{Anchors, NativeDom, element_name};
use crate::events::Bridge;

type Clipboard = Rc<RefCell<Option<String>>>;

pub struct NativeDocument {
    document: BaseDocument,
    app: App,
    anchors: Anchors,
    clipboard: Clipboard,
}

fn hooks(clipboard: Clipboard) -> Hooks {
    let started = Instant::now();

    Hooks {
        print: Box::new(|line| println!("{line}")),
        now: Box::new(move || started.elapsed().as_secs_f64() * 1000.0),
        copy: Box::new(move |text| *clipboard.borrow_mut() = Some(text.to_string())),
        random: dice(RandomState::new().build_hasher().finish()),
        ..Hooks::default()
    }
}

fn skeleton(document: &mut BaseDocument, title: &str) -> Anchors {
    let root = document.root_node().id;
    let mut mutator = document.mutate();

    let mut element = |tag: &str| mutator.create_element(element_name(tag), Vec::new());

    let html = element("html");
    let head = element("head");
    let name = element("title");
    let style = element("style");
    let body = element("body");

    let title = mutator.create_text_node(title);
    let stylesheet = mutator.create_text_node("");

    mutator.append_children(name, &[title]);
    mutator.append_children(style, &[stylesheet]);
    mutator.append_children(head, &[name, style]);
    mutator.append_children(html, &[head, body]);
    mutator.append_children(root, &[html]);

    Anchors {
        body,
        stylesheet,
        title,
    }
}

impl NativeDocument {
    pub fn new(mut app: App, title: &str, viewport: Option<Viewport>) -> Result<Self, Diagnostic> {
        let mut document = BaseDocument::new(DocumentConfig {
            viewport,
            ..DocumentConfig::default()
        });

        let anchors = skeleton(&mut document, title);
        let clipboard = Clipboard::default();

        app.set_hooks(hooks(clipboard.clone()));
        app.start(&mut NativeDom::new(&mut document, anchors))?;

        Ok(NativeDocument {
            document,
            app,
            anchors,
            clipboard,
        })
    }

    pub fn reload(&mut self, bundle: &Bundle) -> Result<(), Vec<Diagnostic>> {
        let mut dom = NativeDom::new(&mut self.document, self.anchors);
        self.app.reload(bundle, &mut dom)
    }

    pub(crate) fn base(&mut self) -> &mut BaseDocument {
        &mut self.document
    }

    fn driver(&mut self) -> EventDriver<'_, Bridge<'_>> {
        let bridge = Bridge {
            app: &mut self.app,
            anchors: self.anchors,
        };

        EventDriver::new(&mut self.document, bridge)
    }

    fn hand_over_clipboard(&mut self) {
        if let Some(text) = self.clipboard.borrow_mut().take() {
            let _ = self.document.shell_provider.set_clipboard_text(text);
        }
    }
}

impl Document for NativeDocument {
    fn inner(&self) -> DocGuard<'_> {
        DocGuard::Ref(&self.document)
    }

    fn inner_mut(&mut self) -> DocGuardMut<'_> {
        DocGuardMut::Ref(&mut self.document)
    }

    fn handle_ui_event(&mut self, event: UiEvent) {
        self.driver().handle_ui_event(event);
        self.hand_over_clipboard();
    }

    fn poll(&mut self, _context: Option<Context>) -> bool {
        if !self.document.has_pending_events() {
            return false;
        }

        self.driver().flush_pending_events();
        self.hand_over_clipboard();

        true
    }
}
