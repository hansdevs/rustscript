use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, SystemTime};

use rustscript_core::Bundle;

use crate::project::{Kind, Project};
use crate::serve::{Shared, Site, listen};
use crate::site::{Mode, index, wasm};
use crate::sources;

const POLL: Duration = Duration::from_millis(250);
const PAGE_FILES: &[&str] = &[
    "rsx", "css", "png", "jpg", "jpeg", "gif", "svg", "webp", "ico", "bmp", "wav", "mp3", "ogg",
];
const RUST_FILES: &[&str] = &["rs", "toml", "md", "txt"];
const SKIPPED_FOLDERS: &[&str] = &["target", "dist", "node_modules"];

type Stamp = Vec<(PathBuf, SystemTime, u64)>;

fn is_skipped(path: &Path) -> bool {
    path.file_name()
        .map(|name| name.to_string_lossy())
        .is_some_and(|name| name.starts_with('.') || SKIPPED_FOLDERS.contains(&name.as_ref()))
}

fn collect(folder: &Path, extensions: &[&str], stamp: &mut Stamp) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();

        if is_skipped(&path) {
            continue;
        }

        if path.is_dir() {
            collect(&path, extensions, stamp);
            continue;
        }

        let wanted = path
            .extension()
            .is_some_and(|extension| extensions.contains(&extension.to_string_lossy().as_ref()));

        if let (true, Ok(metadata)) = (wanted, entry.metadata()) {
            let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            stamp.push((path, modified, metadata.len()));
        }
    }
}

fn stamp(root: &Path, extensions: &[&str]) -> Stamp {
    let mut stamp = Stamp::new();

    collect(root, extensions, &mut stamp);
    stamp.sort();

    stamp
}

fn open_browser(url: &str) {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(target_os = "windows") {
        "explorer"
    } else {
        "xdg-open"
    };

    let _ = Command::new(opener).arg(url).spawn();
}

struct Session {
    project: Project,
    shared: Shared,
}

impl Session {
    fn refresh_page(&self) {
        match self.project.bundle() {
            Ok(bundle) => {
                self.publish(&bundle);
                self.shared.announce("page", "");
                println!("reloaded the page");
            }
            Err(problem) => self.report(&problem),
        }
    }

    fn publish(&self, bundle: &Bundle) {
        let mut site = self.shared.site();

        site.bundle = bundle.encode();
        site.sources = sources::map(bundle);
        site.problem = None;
    }

    fn rebuild_rust(&self) {
        println!("rebuilding the Rust side");

        match wasm(&self.project, Mode::Development) {
            Ok(wasm) => {
                let mut site = self.shared.site();
                site.wasm = wasm;
                site.problem = None;
                drop(site);

                self.shared.announce("restart", "");
                println!("restarted the app");
            }
            Err(problem) => self.report(&format!("{problem}; the details are in the terminal")),
        }
    }

    fn report(&self, problem: &str) {
        eprintln!("{problem}");

        self.shared.site().problem = Some(problem.to_string());
        self.shared.announce("problem", problem);
    }
}

pub fn run(path: &str, port: u16, open: bool) -> Result<(), String> {
    let project = Project::open(path)?;

    let site = Site::new(index(&project, true, true), wasm(&project, Mode::Development)?);

    let session = Session {
        shared: Shared::new(site),
        project,
    };

    match session.project.bundle() {
        Ok(bundle) => session.publish(&bundle),
        Err(problem) => session.report(&problem),
    }

    let port = listen(port, session.shared.clone(), session.project.root.clone())?;
    let url = format!("http://localhost:{port}");

    println!("Serving {} at {url}", session.project.name);
    println!("Edits to .rsx and .css files show up without a rebuild. Press Ctrl+C to stop.");

    if open {
        open_browser(&url);
    }

    watch(&session)
}

fn watch(session: &Session) -> Result<(), String> {
    let root = &session.project.root;
    let watches_rust = session.project.kind == Kind::Rust;

    let mut page = stamp(root, PAGE_FILES);
    let mut rust = stamp(root, RUST_FILES);

    loop {
        thread::sleep(POLL);

        let page_now = stamp(root, PAGE_FILES);
        let rust_now = stamp(root, RUST_FILES);

        if watches_rust && rust_now != rust {
            rust = rust_now;
            session.rebuild_rust();
        }

        if page_now != page {
            page = page_now;
            session.refresh_page();
        }
    }
}
