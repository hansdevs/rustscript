use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use crate::sources::MAP_NAME;

const PORTS_TO_TRY: u16 = 20;
const REQUEST_LIMIT: usize = 8192;
const PATIENCE: Duration = Duration::from_secs(5);
const LOCAL_NAMES: &[&str] = &["localhost", "127.0.0.1", "[::1]"];
const PRIVATE_FOLDERS: &[&str] = &["target", "node_modules"];

const TYPES: &[(&str, &str)] = &[
    ("html", "text/html; charset=utf-8"),
    ("css", "text/css; charset=utf-8"),
    ("js", "text/javascript; charset=utf-8"),
    ("wasm", "application/wasm"),
    ("json", "application/json"),
    ("svg", "image/svg+xml"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("ico", "image/x-icon"),
    ("woff2", "font/woff2"),
    ("wav", "audio/wav"),
    ("mp3", "audio/mpeg"),
    ("ogg", "audio/ogg"),
];

#[derive(Default)]
pub struct Site {
    pub index: String,
    pub wasm: Vec<u8>,
    pub bundle: String,
    pub sources: String,
    pub problem: Option<String>,
    listeners: Vec<TcpStream>,
}

impl Site {
    pub fn new(index: String, wasm: Vec<u8>) -> Self {
        Site {
            index,
            wasm,
            ..Site::default()
        }
    }
}

#[derive(Clone)]
pub struct Shared {
    site: Arc<Mutex<Site>>,
}

fn event(name: &str, data: &str) -> String {
    let mut message = format!("event: {name}\n");

    for line in data.lines() {
        message.push_str(&format!("data: {line}\n"));
    }

    if data.is_empty() {
        message.push_str("data:\n");
    }

    message.push('\n');
    message
}

impl Shared {
    pub fn new(site: Site) -> Self {
        Shared {
            site: Arc::new(Mutex::new(site)),
        }
    }

    pub fn site(&self) -> MutexGuard<'_, Site> {
        self.site.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn announce(&self, name: &str, data: &str) {
        let message = event(name, data);

        self.site()
            .listeners
            .retain_mut(|listener| listener.write_all(message.as_bytes()).is_ok());
    }

    fn subscribe(&self, mut stream: TcpStream) {
        let opening = "HTTP/1.1 200 OK\r\n\
                       Content-Type: text/event-stream\r\n\
                       Cache-Control: no-store\r\n\
                       Connection: keep-alive\r\n\r\n";

        let mut site = self.site();

        let greeting = match &site.problem {
            Some(problem) => event("problem", problem),
            None => String::new(),
        };

        if stream
            .write_all(format!("{opening}{greeting}").as_bytes())
            .is_ok()
        {
            site.listeners.push(stream);
        }
    }
}

fn respond(stream: &mut TcpStream, status: &str, kind: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {status}\r\n\
         Content-Type: {kind}\r\n\
         Content-Length: {}\r\n\
         X-Content-Type-Options: nosniff\r\n\
         Cache-Control: no-store\r\n\
         Connection: close\r\n\r\n",
        body.len()
    );

    let _ = stream
        .write_all(head.as_bytes())
        .and_then(|_| stream.write_all(body));
}

fn is_local(host: &str) -> bool {
    let name = match host.rsplit_once(':') {
        Some((name, port)) if port.parse::<u16>().is_ok() => name,
        _ => host,
    };

    LOCAL_NAMES.iter().any(|local| name.eq_ignore_ascii_case(local))
}

fn requested_path(stream: &mut TcpStream) -> Option<String> {
    let mut buffer = vec![0; REQUEST_LIMIT];
    let mut filled = 0;

    stream.set_read_timeout(Some(PATIENCE)).ok()?;

    while filled < buffer.len() && !buffer[..filled].windows(4).any(|window| window == b"\r\n\r\n") {
        match stream.read(&mut buffer[filled..]) {
            Ok(0) | Err(_) => break,
            Ok(read) => filled += read,
        }
    }

    let request = String::from_utf8_lossy(&buffer[..filled]);

    let host = request
        .lines()
        .skip(1)
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("host"))
        .map(|(_, value)| value.trim())?;

    if !is_local(host) {
        return None;
    }

    let mut words = request.lines().next()?.split_whitespace();

    match (words.next()?, words.next()?) {
        ("GET", target) => Some(target.split('?').next().unwrap_or(target).to_string()),
        _ => None,
    }
}

fn content_type(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    TYPES
        .iter()
        .find(|(known, _)| *known == extension)
        .map(|(_, kind)| *kind)
        .unwrap_or("application/octet-stream")
}

fn static_file(root: &Path, target: &str) -> Option<(PathBuf, Vec<u8>)> {
    let relative = Path::new(target.trim_start_matches('/'));

    let is_public = relative.components().all(|component| match component {
        Component::Normal(name) => {
            let name = name.to_string_lossy();

            !name.starts_with('.') && !PRIVATE_FOLDERS.contains(&name.as_ref())
        }
        _ => false,
    });

    if !is_public {
        return None;
    }

    let home = root.canonicalize().ok()?;
    let path = root.join(relative).canonicalize().ok()?;

    if !path.starts_with(&home) {
        return None;
    }

    let content = fs::read(&path).ok()?;

    Some((path, content))
}

fn handle(mut stream: TcpStream, shared: Shared, root: PathBuf) {
    let Some(target) = requested_path(&mut stream) else {
        return respond(&mut stream, "400 Bad Request", "text/plain", b"bad request");
    };

    if target == "/events" {
        return shared.subscribe(stream);
    }

    let site = shared.site();

    match target.as_str() {
        "/" | "/index.html" => respond(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            site.index.as_bytes(),
        ),
        "/app.wasm" => respond(&mut stream, "200 OK", "application/wasm", &site.wasm),
        map if map.trim_start_matches('/') == MAP_NAME => {
            respond(&mut stream, "200 OK", "application/json", site.sources.as_bytes())
        }
        "/app.bundle" if site.bundle.is_empty() => respond(
            &mut stream,
            "404 Not Found",
            "text/plain",
            b"the page has problems",
        ),
        "/app.bundle" => respond(
            &mut stream,
            "200 OK",
            "text/plain; charset=utf-8",
            site.bundle.as_bytes(),
        ),
        other => match static_file(&root, other) {
            Some((path, content)) => respond(&mut stream, "200 OK", content_type(&path), &content),
            None if !other.rsplit('/').next().unwrap_or_default().contains('.') => respond(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                site.index.as_bytes(),
            ),
            None => respond(&mut stream, "404 Not Found", "text/plain", b"not found"),
        },
    }
}

pub fn listen(first: u16, shared: Shared, root: PathBuf) -> Result<u16, String> {
    let last = first.saturating_add(PORTS_TO_TRY - 1);
    let bind = |port: u16| TcpListener::bind(("127.0.0.1", port)).ok();

    let (listener, port) = (first..=last)
        .find_map(|port| bind(port).map(|listener| (listener, port)))
        .ok_or_else(|| format!("ports {first} to {last} are all taken; pick another with -p"))?;

    if port != first {
        println!("Port {first} is taken, so this one is on {port}.");
    }

    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let shared = shared.clone();
            let root = root.clone();

            thread::spawn(move || handle(stream, shared, root));
        }
    });

    Ok(port)
}
