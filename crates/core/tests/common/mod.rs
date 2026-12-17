#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;

use rustscript_core::{
    App, Bundle, Contract, Diagnostic, Dom, EventData, Hooks, Host, MemoryDom, NodeId, check, link,
};

pub struct Session {
    pub app: App,
    pub dom: MemoryDom,
    pub printed: Rc<RefCell<Vec<String>>>,
    pub copied: Rc<RefCell<Vec<String>>>,
    pub played: Rc<RefCell<Vec<String>>>,
    pub held: Rc<RefCell<Vec<String>>>,
}

impl Session {
    pub fn start(source: &str) -> Session {
        Session::with_host(source, Host::new())
    }

    pub fn with_host(source: &str, host: Host) -> Session {
        let bundle = Bundle::single("app.rsx", source);
        let app =
            App::from_bundle(&bundle, host).unwrap_or_else(|problems| panic!("{}", describe(&problems)));

        Session::launch(app)
    }

    pub fn launch(mut app: App) -> Session {
        let printed = Rc::new(RefCell::new(Vec::new()));
        let copied = Rc::new(RefCell::new(Vec::new()));
        let played = Rc::new(RefCell::new(Vec::new()));
        let held = Rc::new(RefCell::new(Vec::<String>::new()));
        let sink = printed.clone();
        let clipboard = copied.clone();
        let speaker = played.clone();
        let keyboard = held.clone();

        app.set_hooks(Hooks {
            print: Box::new(move |line| sink.borrow_mut().push(line.to_string())),
            now: Box::new(|| 0.0),
            copy: Box::new(move |text| clipboard.borrow_mut().push(text.to_string())),
            held: Box::new(move |key| keyboard.borrow().iter().any(|held| held == key)),
            play: Box::new(move |sound| speaker.borrow_mut().push(sound.to_string())),
            ..Hooks::default()
        });

        let mut dom = MemoryDom::new();

        app.start(&mut dom).unwrap_or_else(|problem| panic!("{problem}"));
        dom.reset_changes();

        Session {
            app,
            dom,
            printed,
            copied,
            played,
            held,
        }
    }

    pub fn html(&self) -> String {
        self.dom.html()
    }

    pub fn printed(&self) -> Vec<String> {
        self.printed.borrow().clone()
    }

    pub fn copied(&self) -> Vec<String> {
        self.copied.borrow().clone()
    }

    pub fn played(&self) -> Vec<String> {
        self.played.borrow().clone()
    }

    pub fn hold(&mut self, keys: &[&str]) {
        *self.held.borrow_mut() = keys.iter().map(|key| key.to_string()).collect();
    }

    pub fn canvas(&self) -> String {
        let node = self
            .dom
            .find_tag("canvas")
            .unwrap_or_else(|| panic!("no <canvas>"));

        self.dom.drawing(node).unwrap_or_default().to_string()
    }

    pub fn frame(&mut self, seconds: f64) -> usize {
        let body = self.dom.body();
        let data = EventData {
            dt: seconds,
            ..EventData::default()
        };

        self.fire(body, "frame", data)
    }

    pub fn click(&mut self, tag: &str, text: &str) -> usize {
        let node = self
            .dom
            .find(tag, text)
            .unwrap_or_else(|| panic!("no <{tag}> with text '{text}'"));
        self.fire(node, "click", EventData::default())
    }

    pub fn type_into(&mut self, tag: &str, value: &str) -> usize {
        let node = self.dom.find_tag(tag).unwrap_or_else(|| panic!("no <{tag}>"));
        let data = EventData {
            value: value.to_string(),
            ..EventData::default()
        };

        self.fire(node, "input", data)
    }

    pub fn fire(&mut self, node: NodeId, event: &str, data: EventData) -> usize {
        self.dom.reset_changes();
        self.app
            .dispatch(&mut self.dom, node, event, &data)
            .unwrap_or_else(|problem| panic!("{problem}"));
        self.dom.changes()
    }
}

pub fn printed(source: &str) -> Vec<String> {
    Session::start(source).printed()
}

pub fn runtime_error(source: &str) -> String {
    let mut app = App::from_source(source).unwrap_or_else(|problems| panic!("{}", describe(&problems)));
    let mut dom = MemoryDom::new();

    app.set_hooks(Hooks {
        print: Box::new(|_| {}),
        ..Hooks::default()
    });

    match app.start(&mut dom) {
        Ok(()) => panic!("expected a runtime error"),
        Err(problem) => problem.to_string(),
    }
}

pub fn problems(source: &str) -> Vec<String> {
    problems_with(source, &Contract::default())
}

pub fn problems_with(source: &str, contract: &Contract) -> Vec<String> {
    let bundle = Bundle::single("app.rsx", source);

    let diagnostics = match link(&bundle.entry, &bundle) {
        Ok(linked) => check(&linked.program, Some(contract)),
        Err(problems) => problems,
    };

    diagnostics.iter().map(Diagnostic::to_string).collect()
}

pub fn describe(problems: &[Diagnostic]) -> String {
    let lines: Vec<String> = problems.iter().map(Diagnostic::to_string).collect();
    lines.join("\n")
}

pub fn body(dom: &mut MemoryDom) -> NodeId {
    dom.body()
}
