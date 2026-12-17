use crate::address;
use crate::ast::{Page, Program, clean_path};
use crate::builtins::Hooks;
use crate::bundle::{Bundle, Loader, link};
use crate::check::check;
use crate::contract::{Contract, STATE};
use crate::dom::{Dom, EventData, NodeId};
use crate::host::Host;
use crate::interp::Interpreter;
use crate::interp::Scope;
use crate::mount::Tree;
use crate::render::{Bound, render};
use crate::source::{Diagnostic, Fault};
use crate::style;
use crate::value::Value;

pub struct App {
    program: Program,
    bundle: Bundle,
    interpreter: Interpreter,
    tree: Option<Tree>,
    handlers: Vec<Bound>,
    title: Option<String>,
    path: String,
}

fn load(entry: &str, loader: &dyn Loader, contract: &Contract) -> Result<(Program, Bundle), Vec<Diagnostic>> {
    let linked = link(entry, loader)?;
    let problems = check(&linked.program, Some(contract));

    if !problems.is_empty() {
        return Err(problems);
    }

    Ok((linked.program, linked.bundle))
}

impl App {
    pub fn new(entry: &str, loader: &dyn Loader, host: Host) -> Result<App, Vec<Diagnostic>> {
        let (program, bundle) = load(entry, loader, host.contract())?;

        Ok(App {
            program,
            bundle,
            interpreter: Interpreter::new(host),
            tree: None,
            handlers: Vec::new(),
            title: None,
            path: "/".to_string(),
        })
    }

    pub fn from_bundle(bundle: &Bundle, host: Host) -> Result<App, Vec<Diagnostic>> {
        App::new(&bundle.entry, bundle, host)
    }

    pub fn from_source(source: &str) -> Result<App, Vec<Diagnostic>> {
        App::from_bundle(&Bundle::single("app.rsx", source), Host::new())
    }

    pub fn empty(host: Host) -> App {
        App {
            program: Program::default(),
            bundle: Bundle::default(),
            interpreter: Interpreter::new(host),
            tree: None,
            handlers: Vec::new(),
            title: None,
            path: "/".to_string(),
        }
    }

    pub fn set_path(&mut self, address: &str) {
        self.path = clean_path(address);
        self.interpreter.set_query(address::query(address));
    }

    pub fn paths(&self) -> Vec<String> {
        self.program.paths()
    }

    pub fn navigate(&mut self, dom: &mut dyn Dom, path: &str) -> Result<(), Diagnostic> {
        self.set_path(path);
        self.refresh(dom)
    }

    pub fn set_hooks(&mut self, hooks: Hooks) {
        self.interpreter.set_hooks(hooks);
    }

    pub fn contract(&self) -> &Contract {
        self.interpreter.host().contract()
    }

    pub fn bundle(&self) -> &Bundle {
        &self.bundle
    }

    pub fn global(&self, name: &str) -> Option<&Value> {
        self.interpreter.globals().get(name)
    }

    pub fn listens(&self, node: NodeId, event: &str) -> bool {
        self.tree
            .as_ref()
            .is_some_and(|tree| tree.handler(node, event).is_some())
    }

    pub fn start(&mut self, dom: &mut dyn Dom) -> Result<(), Diagnostic> {
        self.interpreter
            .run(&self.program)
            .map_err(|fault| self.diagnose(&fault))?;

        dom.set_stylesheet(&self.stylesheet());

        self.refresh(dom)
    }

    pub fn dispatch(
        &mut self,
        dom: &mut dyn Dom,
        node: NodeId,
        event: &str,
        data: &EventData,
    ) -> Result<(), Diagnostic> {
        let handler = self
            .tree
            .as_ref()
            .and_then(|tree| tree.handler(node, event))
            .and_then(|index| self.handlers.get(index));

        let Some(handler) = handler else {
            return Ok(());
        };

        let body = handler.body.clone();
        let mut scope = handler.scope.clone();

        scope.insert("event".to_string(), event_value(data));

        self.interpreter.begin_event(!matches!(event, "frame" | "second"));

        let handled = self.interpreter.run_handler(&body, scope);
        let excused = handled.is_err() && self.interpreter.failed() && self.shows_problems();
        let refreshed = self.refresh(dom);

        if !excused {
            handled.map_err(|fault| self.diagnose(&fault))?;
        }

        refreshed
    }

    pub fn reload(&mut self, bundle: &Bundle, dom: &mut dyn Dom) -> Result<(), Vec<Diagnostic>> {
        let (program, bundle) = load(&bundle.entry, bundle, self.contract())?;

        self.program = program;
        self.bundle = bundle;

        let previous = self.interpreter.reset();

        self.interpreter
            .run(&self.program)
            .map_err(|fault| vec![self.diagnose(&fault)])?;

        for (name, value) in previous {
            let survives = name != STATE && self.interpreter.globals().contains_key(&name);

            if survives {
                self.interpreter.set_global(&name, value);
            }
        }

        dom.set_stylesheet(&self.stylesheet());

        self.refresh(dom).map_err(|problem| vec![problem])
    }

    fn refresh(&mut self, dom: &mut dyn Dom) -> Result<(), Diagnostic> {
        let empty = Page::default();
        let (page, values) = self.program.page_at(&self.path).unwrap_or((&empty, Vec::new()));

        let scope: Scope = values
            .into_iter()
            .map(|(name, value)| (name, Value::text(value)))
            .collect();

        let rendered = render(page, scope, &mut self.interpreter)
            .map_err(|fault| self.program.sources.diagnostic(&fault))?;

        self.tree.get_or_insert_with(|| Tree::new(dom)).patch(
            &rendered.root,
            self.interpreter.pictures(),
            dom,
        );

        self.handlers = rendered.handlers;

        if rendered.title.is_some() && rendered.title != self.title {
            dom.set_title(rendered.title.as_deref().unwrap_or_default());
            self.title = rendered.title;
        }

        Ok(())
    }

    fn shows_problems(&self) -> bool {
        self.bundle
            .files
            .iter()
            .any(|(_, content)| content.contains("problem("))
    }

    fn stylesheet(&self) -> String {
        let authored = self.program.stylesheets.join("\n");
        let is_import = |line: &&str| line.trim_start().starts_with("@import");

        let imports: Vec<&str> = authored.lines().filter(is_import).collect();
        let rules: Vec<&str> = authored.lines().filter(|line| !is_import(line)).collect();

        [imports.join("\n"), style::BASE.to_string(), rules.join("\n")].join("\n")
    }

    fn diagnose(&self, fault: &Fault) -> Diagnostic {
        self.program.sources.diagnostic(fault)
    }
}

fn event_value(data: &EventData) -> Value {
    Value::record(vec![
        ("value", Value::text(&data.value)),
        ("key", Value::text(&data.key)),
        ("checked", Value::Bool(data.checked)),
        ("x", Value::Float(data.x)),
        ("y", Value::Float(data.y)),
        ("dt", Value::Float(data.dt)),
    ])
}
