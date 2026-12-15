use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::RefCell;
use std::collections::hash_map::RandomState;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, Hasher};
use std::io::{IsTerminal, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, ExitCode};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use rustscript_core::bridge;

use crate::visitor as seat;
use rustscript_core::remote::Part;
use rustscript_core::{App, EventData, Hooks, NodeId, RemoteDom, Value};

const GIB: u64 = 1024 * 1024 * 1024;
const HEADROOM: u64 = GIB;
const LARGEST_HEAD: usize = 16 * 1024;
const LARGEST_BODY: usize = 1024 * 1024;
const IDLE: Duration = Duration::from_secs(30 * 60);
const PATIENCE: Duration = Duration::from_secs(5);
const LONGEST_ARGUMENT: usize = 40;
const PORTS_TO_TRY: u16 = 20;
const VISIT: &str = "visit";

const TOO_MUCH: &str = "your PC is not that good.";
const FULL: &str = "This server is at its memory cap. Try again in a minute.";
const GONE: &str = "This page lost its place on the server.";

static USED: AtomicUsize = AtomicUsize::new(0);
static VISITORS: AtomicUsize = AtomicUsize::new(0);

pub struct Meter;

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        USED.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        USED.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        USED.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        USED.fetch_add(size, Ordering::Relaxed);
        USED.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.realloc(pointer, layout, size) }
    }
}

fn used() -> u64 {
    USED.load(Ordering::Relaxed) as u64
}

#[derive(Clone, Copy)]
struct Log {
    started: Instant,
    coloured: bool,
}

impl Log {
    fn new() -> Log {
        Log {
            started: Instant::now(),
            coloured: std::io::stdout().is_terminal(),
        }
    }

    fn paint(&self, code: &str, text: &str) -> String {
        match self.coloured {
            true => format!("\x1b[{code}m{text}\x1b[0m"),
            false => text.to_string(),
        }
    }

    fn say(&self, text: &str) {
        println!("{text}");
    }

    fn event(&self, visitor: usize, kind: &str, detail: &str) {
        let clock = format!("{:>8.1}s", self.started.elapsed().as_secs_f64());

        println!(
            "{}  visitor {visitor:<3} {kind:<7} {detail}",
            self.paint("2", &clock)
        );
    }
}

struct Limits {
    cores: usize,
    memory: u64,
}

fn setting<T: std::str::FromStr>(name: &str) -> Option<T> {
    std::env::var(name).ok()?.trim().parse().ok()
}

fn machine_cores() -> usize {
    let threads = thread::available_parallelism().map_or(1, |count| count.get());

    physical_cores()
        .filter(|cores| (1..=threads).contains(cores))
        .unwrap_or(threads)
}

fn physical_cores() -> Option<usize> {
    if let Ok(report) = std::fs::read_to_string("/proc/cpuinfo") {
        let value = |line: &str| line.split_once(':').map(|(_, value)| value.trim().to_string());

        let mut cores = HashSet::new();
        let mut package = String::new();

        for line in report.lines() {
            if line.starts_with("physical id") {
                package = value(line)?;
            }

            if line.starts_with("core id") {
                cores.insert((package.clone(), value(line)?));
            }
        }

        return (!cores.is_empty()).then_some(cores.len());
    }

    let output = Command::new("sysctl")
        .args(["-n", "hw.physicalcpu"])
        .output()
        .ok()?;

    String::from_utf8_lossy(&output.stdout).trim().parse().ok()
}

fn machine_memory() -> Option<u64> {
    if let Ok(report) = std::fs::read_to_string("/proc/meminfo") {
        let line = report.lines().find(|line| line.starts_with("MemTotal:"))?;
        let kilobytes: u64 = line.split_whitespace().nth(1)?.parse().ok()?;

        return Some(kilobytes * 1024);
    }

    let output = Command::new("sysctl").args(["-n", "hw.memsize"]).output().ok()?;

    String::from_utf8_lossy(&output.stdout).trim().parse().ok()
}

fn gib(bytes: u64) -> String {
    format!("{:.1} GiB", bytes as f64 / GIB as f64)
}

fn size(bytes: u64) -> String {
    match bytes < 1024 * 1024 {
        true => format!("{} KiB", bytes / 1024),
        false => format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0)),
    }
}

fn limits(log: Log) -> Limits {
    let cores = machine_cores();
    let memory = machine_memory();
    let spare = memory.map(|total| total.saturating_sub(HEADROOM).max(GIB / 2));

    let wanted_cores: Option<usize> = setting("RUSTSCRIPT_CORES");
    let wanted_memory = setting::<u64>("RUSTSCRIPT_MEMORY").map(|amount| amount.saturating_mul(GIB));

    let too_many_cores = wanted_cores.is_some_and(|wanted| wanted > cores);
    let too_much_memory = wanted_memory
        .zip(spare)
        .is_some_and(|(wanted, spare)| wanted > spare);

    let limits = Limits {
        cores: wanted_cores.unwrap_or(cores).clamp(1, cores),
        memory: match (wanted_memory, spare) {
            (Some(wanted), Some(spare)) => wanted.min(spare),
            (Some(wanted), None) => wanted,
            (None, Some(spare)) => spare,
            (None, None) => u64::MAX,
        },
    };

    if too_many_cores || too_much_memory {
        log.say(&log.paint("1;31", TOO_MUCH));
    }

    if too_many_cores {
        log.say(&format!(
            "  it has {cores} cores, so {} was turned down to {}",
            wanted_cores.unwrap_or_default(),
            limits.cores
        ));
    }

    if too_much_memory {
        log.say(&format!(
            "  it has {} of memory, so the cap is {} and the rest is left for everything else",
            gib(memory.unwrap_or_default()),
            gib(limits.memory)
        ));
    }

    let cap = match limits.memory {
        u64::MAX => "no cap".to_string(),
        memory => format!("capped at {}", gib(memory)),
    };

    log.say(&format!("  cores   {} of {cores}", limits.cores));
    log.say(&format!(
        "  memory  {cap}{}",
        memory.map_or(String::new(), |total| format!(" of {}", gib(total)))
    ));

    limits
}

struct Request {
    method: String,
    path: String,
    cookies: String,
    body: String,
}

fn position(bytes: &[u8], wanted: &[u8]) -> Option<usize> {
    bytes.windows(wanted.len()).position(|window| window == wanted)
}

fn receive(stream: &mut TcpStream) -> Option<Request> {
    stream.set_read_timeout(Some(PATIENCE)).ok()?;

    let mut received = Vec::new();
    let mut chunk = [0u8; 4096];

    let head_end = loop {
        if let Some(end) = position(&received, b"\r\n\r\n") {
            break end;
        }

        if received.len() > LARGEST_HEAD {
            return None;
        }

        let count = stream.read(&mut chunk).ok().filter(|count| *count > 0)?;

        received.extend_from_slice(&chunk[..count]);
    };

    let head = String::from_utf8_lossy(&received[..head_end]).into_owned();
    let mut lines = head.lines();
    let mut first = lines.next()?.split_whitespace();

    let method = first.next()?.to_string();
    let path = first.next()?.to_string();

    let headers: Vec<(&str, &str)> = lines.filter_map(|line| line.split_once(':')).collect();

    let header = |wanted: &str| {
        headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(wanted))
            .map(|(_, value)| value.trim())
    };

    let cookies = header("cookie").unwrap_or_default().to_string();

    let length = header("content-length")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);

    if length > LARGEST_BODY {
        return None;
    }

    let mut body = received[head_end + 4..].to_vec();

    while body.len() < length {
        let count = stream.read(&mut chunk).ok().filter(|count| *count > 0)?;

        body.extend_from_slice(&chunk[..count]);
    }

    body.truncate(length);

    Some(Request {
        method,
        path,
        cookies,
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}

const JSON: &str = "application/json; charset=utf-8";
const HTML: &str = "text/html; charset=utf-8";
const TEXT: &str = "text/plain; charset=utf-8";

pub struct Reply {
    pub status: u16,
    pub kind: &'static str,
    pub body: String,
    pub cookies: Vec<String>,
}

impl Reply {
    fn new(status: u16, kind: &'static str, body: impl Into<String>) -> Reply {
        Reply {
            status,
            kind,
            body: body.into(),
            cookies: Vec::new(),
        }
    }

    fn with_cookies(self, cookies: Vec<String>) -> Reply {
        Reply { cookies, ..self }
    }
}

pub type Respond = Box<dyn FnOnce(Reply) + Send>;

enum Job {
    Join(u64, String, String, Respond),
    Event(u64, String, String, Respond),
    Leave(u64),
}

struct Visitor {
    number: usize,
    app: App,
    dom: RemoteDom,
    calls: Rc<RefCell<Vec<String>>>,
    copies: Rc<RefCell<Vec<String>>>,
    reporting: bool,
    seen: Instant,
}

fn shown(value: &Value) -> String {
    let text = match value {
        Value::Str(text) => format!("\"{text}\""),
        other => other.to_string(),
    };

    match text.chars().count() > LONGEST_ARGUMENT {
        true => format!("{}…", text.chars().take(LONGEST_ARGUMENT).collect::<String>()),
        false => text,
    }
}

impl Visitor {
    fn new(build: fn() -> App, log: Log) -> Visitor {
        let number = VISITORS.fetch_add(1, Ordering::Relaxed) + 1;
        let calls = Rc::new(RefCell::new(Vec::new()));
        let copies = Rc::new(RefCell::new(Vec::new()));
        let started = Instant::now();

        let called = calls.clone();
        let copied = copies.clone();

        let mut app = build();

        app.set_hooks(Hooks {
            print: Box::new(move |line| log.event(number, "print", line)),
            now: Box::new(move || started.elapsed().as_secs_f64() * 1000.0),
            copy: Box::new(move |text| copied.borrow_mut().push(text.to_string())),
            called: Some(Box::new(move |name, arguments, worked| {
                let arguments: Vec<String> = arguments.iter().map(shown).collect();
                let outcome = if worked { "" } else { " refused" };

                called
                    .borrow_mut()
                    .push(format!("{name}({}){outcome}", arguments.join(", ")));
            })),
        });

        Visitor {
            number,
            app,
            dom: RemoteDom::new(),
            calls,
            copies,
            reporting: false,
            seen: Instant::now(),
        }
    }

    fn settle(&mut self, outcome: Result<(), rustscript_core::Diagnostic>, log: Log) {
        match outcome {
            Err(problem) => {
                let problem = problem.to_string();

                log.event(self.number, "error", &log.paint("31", &problem));
                self.dom.send("report", &[Part::Text(&problem)]);
                self.reporting = true;
            }
            Ok(()) if self.reporting => {
                self.dom.send("report", &[Part::Text("")]);
                self.reporting = false;
            }
            Ok(()) => {}
        }
    }

    fn reply(&mut self) -> Reply {
        for text in self.copies.borrow_mut().drain(..) {
            self.dom.send("copy", &[Part::Text(&text)]);
        }

        Reply::new(200, JSON, self.dom.take())
    }

    fn join(&mut self, session: u64, path: &str, log: Log) -> Reply {
        let pages = self.app.paths().join("\n");

        self.app.set_path(path);
        self.dom.send("session", &[Part::Text(&session.to_string())]);
        self.dom.send("pages", &[Part::Text(&pages)]);

        let outcome = self.app.start(&mut self.dom);

        self.settle(outcome, log);
        self.calls.borrow_mut().clear();
        self.reply()
    }

    fn handle(&mut self, event: &str, log: Log) -> Reply {
        let mut parts = event.splitn(5, '\n');
        let mut part = || parts.next().unwrap_or_default();

        let node = part().parse().unwrap_or(u64::MAX);
        let name = part();

        let data = EventData {
            key: part().to_string(),
            checked: part() == "1",
            value: part().to_string(),
        };

        let before = Instant::now();
        let outcome = match name {
            VISIT => self.app.navigate(&mut self.dom, &data.value),
            _ => self.app.dispatch(&mut self.dom, NodeId(node), name, &data),
        };

        let quiet = match name {
            VISIT => data.value.as_str(),
            _ => "page only",
        };
        let took = format!("{:.0?}", before.elapsed());

        self.seen = Instant::now();
        self.settle(outcome, log);

        let calls: Vec<String> = self.calls.borrow_mut().drain(..).collect();

        let ran = match calls.is_empty() {
            true => log.paint("2", &format!("{quiet:<22}")),
            false => log.paint("38;5;208", &format!("{:<22}", calls.join(", "))),
        };

        let cost = log.paint("2", &format!("{took:>6}  {}", size(used())));

        let is_idle_tick = matches!(name, "frame" | "second") && calls.is_empty();

        if !is_idle_tick {
            log.event(self.number, name, &format!("{ran}  {cost}"));
        }
        self.reply()
    }
}

fn work(jobs: Receiver<Job>, build: fn() -> App, log: Log, cap: u64) {
    let mut visitors: HashMap<u64, Visitor> = HashMap::new();

    for job in jobs {
        match job {
            Job::Join(_, _, _, respond) if used() > cap => {
                log.say(&log.paint("31", "memory cap reached, a visitor was turned away"));
                respond(Reply::new(503, TEXT, FULL));
            }

            Job::Join(session, path, cookies, respond) => {
                seat::enter(&cookies);

                let mut visitor = Visitor::new(build, log);
                let reply = visitor.join(session, &path, log);

                respond(reply.with_cookies(seat::leave()));
                log.event(visitor.number, "joined", &log.paint("2", &size(used())));
                visitors.insert(session, visitor);
            }

            Job::Event(session, event, cookies, respond) => match visitors.get_mut(&session) {
                Some(visitor) => {
                    seat::enter(&cookies);

                    let reply = visitor.handle(&event, log);

                    respond(reply.with_cookies(seat::leave()));
                }
                None => respond(Reply::new(410, TEXT, GONE)),
            },

            Job::Leave(session) => {
                if let Some(visitor) = visitors.remove(&session) {
                    log.event(visitor.number, "left", "");
                }
            }
        }

        visitors.retain(|_, visitor| {
            let stays = visitor.seen.elapsed() < IDLE;

            if !stays {
                log.event(visitor.number, "left", "idle for half an hour");
            }

            stays
        });
    }
}

fn fresh_session() -> u64 {
    RandomState::new().build_hasher().finish() >> 1
}

#[derive(Clone)]
pub struct Sessions {
    workers: Arc<Vec<Sender<Job>>>,
    page: Arc<str>,
}

impl Sessions {
    pub fn new(build: fn() -> App, title: &str) -> Sessions {
        let log = Log::new();
        let limits = limits(log);

        let workers = (0..limits.cores)
            .map(|_| {
                let (sender, jobs) = channel();
                let cap = limits.memory;

                thread::spawn(move || work(jobs, build, log, cap));
                sender
            })
            .collect();

        Sessions {
            workers: Arc::new(workers),
            page: bridge::server_page(title).into(),
        }
    }

    fn worker(&self, session: u64) -> &Sender<Job> {
        &self.workers[(session % self.workers.len() as u64) as usize]
    }

    pub fn page(&self) -> Reply {
        Reply::new(200, HTML, &*self.page)
    }

    pub fn join(&self, path: &str, cookies: &str, respond: impl FnOnce(Reply) + Send + 'static) {
        let session = fresh_session();

        drop(self.worker(session).send(Job::Join(
            session,
            path.to_string(),
            cookies.to_string(),
            Box::new(respond),
        )));
    }

    pub fn event(&self, body: &str, cookies: &str, respond: impl FnOnce(Reply) + Send + 'static) {
        let (first, rest) = body.split_once('\n').unwrap_or((body, ""));

        match first.trim().parse::<u64>() {
            Ok(session) => {
                let job = Job::Event(session, rest.to_string(), cookies.to_string(), Box::new(respond));
                drop(self.worker(session).send(job));
            }
            Err(_) => respond(Reply::new(410, TEXT, GONE)),
        }
    }

    pub fn leave(&self, body: &str) {
        if let Ok(session) = body.trim().parse::<u64>() {
            drop(self.worker(session).send(Job::Leave(session)));
        }
    }
}

fn status_line(status: u16) -> &'static str {
    match status {
        200 => "200 OK",
        204 => "204 No Content",
        404 => "404 Not Found",
        410 => "410 Gone",
        503 => "503 Service Unavailable",
        _ => "500 Internal Server Error",
    }
}

fn send(mut stream: TcpStream, reply: Reply) {
    let cookies: String = reply
        .cookies
        .iter()
        .map(|cookie| format!("Set-Cookie: {cookie}\r\n"))
        .collect();

    let head = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n{cookies}Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        status_line(reply.status),
        reply.kind,
        reply.body.len()
    );

    let _ = stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(reply.body.as_bytes()));
}

fn route(mut stream: TcpStream, sessions: &Sessions) {
    let Some(request) = receive(&mut stream) else {
        return;
    };

    let answer = move |reply: Reply| send(stream, reply);

    match (request.method.as_str(), request.path.as_str()) {
        ("GET", path) if !path.starts_with("/rustscript/") => answer(sessions.page()),
        ("POST", "/rustscript/join") => sessions.join(&request.body, &request.cookies, answer),
        ("POST", "/rustscript/event") => sessions.event(&request.body, &request.cookies, answer),
        ("POST", "/rustscript/leave") => {
            sessions.leave(&request.body);
            answer(Reply::new(204, TEXT, ""));
        }
        _ => answer(Reply::new(404, TEXT, "There is nothing here.")),
    }
}

fn open(first: u16) -> Result<(TcpListener, u16), String> {
    let last = first.saturating_add(PORTS_TO_TRY - 1);
    let bind = |port: u16| TcpListener::bind(("127.0.0.1", port)).ok();

    (first..=last)
        .find_map(|port| bind(port).map(|listener| (listener, port)))
        .ok_or_else(|| format!("ports {first} to {last} are all taken; pick another with -p"))
}

pub fn serve(build: fn() -> App, title: &str) -> ExitCode {
    let log = Log::new();
    let wanted: u16 = setting("RUSTSCRIPT_PORT").unwrap_or(8080);

    let (listener, port) = match open(wanted) {
        Ok(opened) => opened,
        Err(problem) => {
            eprintln!("{problem}");
            return ExitCode::FAILURE;
        }
    };

    log.say(&format!(
        "{} is running on the server at {}",
        log.paint("1", title),
        log.paint("38;5;208", &format!("http://localhost:{port}"))
    ));

    if port != wanted {
        log.say(&format!("  port    {wanted} is taken, so this one is on {port}"));
    }

    let sessions = Sessions::new(build, title);

    for stream in listener.incoming().flatten() {
        route(stream, &sessions);
    }

    ExitCode::SUCCESS
}
