use std::cell::{Cell, RefCell};

use rustscript_core::{App, Bundle, Diagnostic, Dom, EventData, Hooks, NodeId};

use crate::describe;

mod bridge {
    #[link(wasm_import_module = "rustscript")]
    unsafe extern "C" {
        pub fn create_element(tag: *const u8, length: usize) -> u32;
        pub fn create_text(text: *const u8, length: usize) -> u32;
        pub fn set_text(node: u32, text: *const u8, length: usize);
        pub fn set_attribute(
            node: u32,
            name: *const u8,
            name_length: usize,
            value: *const u8,
            value_length: usize,
        );
        pub fn remove_attribute(node: u32, name: *const u8, length: usize);
        pub fn append(parent: u32, child: u32);
        pub fn insert_before(parent: u32, child: u32, before: u32);
        pub fn remove(node: u32);
        pub fn forget(node: u32);
        pub fn listen(node: u32, event: *const u8, length: usize);
        pub fn unlisten(node: u32, event: *const u8, length: usize);
        pub fn load_image(number: usize, source: *const u8, length: usize);
        pub fn draw(node: u32, shapes: *const u8, length: usize);
        pub fn set_stylesheet(css: *const u8, length: usize);
        pub fn set_title(title: *const u8, length: usize);
        pub fn print(text: *const u8, length: usize);
        pub fn report(text: *const u8, length: usize);
        pub fn now() -> f64;
        pub fn copy(text: *const u8, length: usize);
        pub fn held(key: *const u8, length: usize) -> u32;
        pub fn random() -> f64;
        pub fn play(sound: *const u8, length: usize);
        pub fn pages(paths: *const u8, length: usize);
    }
}

const BODY: NodeId = NodeId(0);

struct WebDom;

fn handle(node: NodeId) -> u32 {
    node.0 as u32
}

fn node(handle: u32) -> NodeId {
    NodeId(handle as u64)
}

impl Dom for WebDom {
    fn body(&mut self) -> NodeId {
        BODY
    }

    fn create_element(&mut self, tag: &str) -> NodeId {
        node(unsafe { bridge::create_element(tag.as_ptr(), tag.len()) })
    }

    fn create_text(&mut self, text: &str) -> NodeId {
        node(unsafe { bridge::create_text(text.as_ptr(), text.len()) })
    }

    fn set_text(&mut self, node: NodeId, text: &str) {
        unsafe { bridge::set_text(handle(node), text.as_ptr(), text.len()) }
    }

    fn set_attribute(&mut self, node: NodeId, name: &str, value: &str) {
        unsafe {
            bridge::set_attribute(
                handle(node),
                name.as_ptr(),
                name.len(),
                value.as_ptr(),
                value.len(),
            )
        }
    }

    fn remove_attribute(&mut self, node: NodeId, name: &str) {
        unsafe { bridge::remove_attribute(handle(node), name.as_ptr(), name.len()) }
    }

    fn append(&mut self, parent: NodeId, child: NodeId) {
        unsafe { bridge::append(handle(parent), handle(child)) }
    }

    fn insert_before(&mut self, parent: NodeId, child: NodeId, before: NodeId) {
        unsafe { bridge::insert_before(handle(parent), handle(child), handle(before)) }
    }

    fn remove(&mut self, node: NodeId) {
        unsafe { bridge::remove(handle(node)) }
    }

    fn forget(&mut self, node: NodeId) {
        unsafe { bridge::forget(handle(node)) }
    }

    fn listen(&mut self, node: NodeId, event: &str) {
        unsafe { bridge::listen(handle(node), event.as_ptr(), event.len()) }
    }

    fn unlisten(&mut self, node: NodeId, event: &str) {
        unsafe { bridge::unlisten(handle(node), event.as_ptr(), event.len()) }
    }

    fn load_image(&mut self, number: usize, source: &str) {
        unsafe { bridge::load_image(number, source.as_ptr(), source.len()) }
    }

    fn draw(&mut self, node: NodeId, shapes: &str) {
        unsafe { bridge::draw(handle(node), shapes.as_ptr(), shapes.len()) }
    }

    fn set_stylesheet(&mut self, css: &str) {
        unsafe { bridge::set_stylesheet(css.as_ptr(), css.len()) }
    }

    fn set_title(&mut self, title: &str) {
        unsafe { bridge::set_title(title.as_ptr(), title.len()) }
    }
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static REPORTING: Cell<bool> = const { Cell::new(false) };
    static PATH: RefCell<String> = RefCell::new(String::from("/"));
}

fn hooks() -> Hooks {
    Hooks {
        print: Box::new(|line| unsafe { bridge::print(line.as_ptr(), line.len()) }),
        now: Box::new(|| unsafe { bridge::now() }),
        copy: Box::new(|text| unsafe { bridge::copy(text.as_ptr(), text.len()) }),
        held: Box::new(|key| unsafe { bridge::held(key.as_ptr(), key.len()) != 0 }),
        random: Box::new(|| unsafe { bridge::random() }),
        play: Box::new(|sound| unsafe { bridge::play(sound.as_ptr(), sound.len()) }),
        called: None,
    }
}

fn report(text: &str) {
    REPORTING.set(!text.is_empty());
    unsafe { bridge::report(text.as_ptr(), text.len()) }
}

fn settle(outcome: Result<(), Vec<Diagnostic>>) {
    match outcome {
        Err(problems) => report(&describe(&problems)),
        Ok(()) if REPORTING.get() => report(""),
        Ok(()) => {}
    }
}

fn with_app(action: impl FnOnce(&mut App) -> Result<(), Vec<Diagnostic>>) {
    let outcome = APP.with(|slot| slot.borrow_mut().as_mut().map(action));

    if let Some(outcome) = outcome {
        settle(outcome);
    }
}

fn received(pointer: *mut u8, length: usize) -> String {
    let bytes = unsafe { Vec::from_raw_parts(pointer, length, length) };
    String::from_utf8_lossy(&bytes).into_owned()
}

fn announce_pages(app: &App) {
    let paths = app.paths().join("\n");

    unsafe { bridge::pages(paths.as_ptr(), paths.len()) }
}

pub fn start(build: fn() -> App) {
    let mut app = build();

    app.set_hooks(hooks());
    app.set_path(&PATH.with(|path| path.borrow().clone()));
    announce_pages(&app);

    let started = app.start(&mut WebDom).map_err(|problem| vec![problem]);

    APP.with(|slot| *slot.borrow_mut() = Some(app));
    settle(started);
}

#[unsafe(no_mangle)]
pub extern "C" fn rustscript_alloc(length: usize) -> *mut u8 {
    let mut buffer = Vec::<u8>::with_capacity(length);
    let pointer = buffer.as_mut_ptr();

    std::mem::forget(buffer);

    pointer
}

#[unsafe(no_mangle)]
pub extern "C" fn rustscript_dispatch(
    target: u32,
    event: *mut u8,
    event_length: usize,
    value: *mut u8,
    value_length: usize,
    key: *mut u8,
    key_length: usize,
    checked: u32,
    x: f64,
    y: f64,
    dt: f64,
) {
    let event = received(event, event_length);

    let data = EventData {
        value: received(value, value_length),
        key: received(key, key_length),
        checked: checked != 0,
        x,
        y,
        dt,
    };

    with_app(|app| {
        app.dispatch(&mut WebDom, node(target), &event, &data)
            .map_err(|problem| vec![problem])
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rustscript_load(bundle: *mut u8, length: usize) {
    let encoded = received(bundle, length);

    with_app(|app| {
        let bundle = Bundle::decode(&encoded).map_err(|problem| vec![Diagnostic::general(problem)])?;
        let reloaded = app.reload(&bundle, &mut WebDom);

        announce_pages(app);
        reloaded
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rustscript_navigate(path: *mut u8, length: usize) {
    let path = received(path, length);

    PATH.with(|kept| kept.borrow_mut().clone_from(&path));

    with_app(|app| app.navigate(&mut WebDom, &path).map_err(|problem| vec![problem]));
}
