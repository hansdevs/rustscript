use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use rustscript_core::{Bundle, Contract, Diagnostic, Files, Loader, check, link};

const DEFAULT_ENTRY: &str = "app.rsx";
const MACRO_CALL: &str = "rustscript::app(\"";
const MANIFEST: &str = "Cargo.toml";
const ICON: &str = "icon.png";
const NO_ICON: &str = "data:,";
const SEARCH_DEPTH: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Page,
    Rust,
}

pub struct Project {
    pub root: PathBuf,
    pub entry: String,
    pub kind: Kind,
    pub name: String,
}

pub fn describe(problems: &[Diagnostic]) -> String {
    let lines: Vec<String> = problems.iter().map(Diagnostic::to_string).collect();
    lines.join("\n")
}

fn display_name(root: &Path, entry: &str) -> String {
    let folder = root
        .canonicalize()
        .ok()
        .and_then(|root| root.file_name().map(|name| name.to_string_lossy().into_owned()));

    let page = entry.trim_end_matches(".rsx").to_string();

    match folder {
        Some(folder) if entry == DEFAULT_ENTRY => folder,
        _ => page,
    }
}

fn rust_files(folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();

        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

fn declared_entry(root: &Path) -> Option<String> {
    let mut sources = Vec::new();
    rust_files(&root.join("src"), &mut sources);

    sources.iter().find_map(|source| {
        let text = fs::read_to_string(source).ok()?;
        let after = text.split_once(MACRO_CALL)?.1;
        let (entry, _) = after.split_once('"')?;

        Some(entry.to_string())
    })
}

fn is_package(root: &Path) -> bool {
    fs::read_to_string(root.join(MANIFEST))
        .is_ok_and(|manifest| manifest.lines().any(|line| line.trim() == "[package]"))
}

fn projects_inside(folder: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();

        if !path.is_dir() || name.starts_with('.') || name == "target" {
            continue;
        }

        let has_page = declared_entry(&path).is_some_and(|entry| path.join(entry).is_file());

        if is_package(&path) && has_page {
            found.push(path);
        } else if depth > 0 {
            projects_inside(&path, depth - 1, found);
        }
    }
}

fn not_a_project(root: &Path) -> String {
    let mut found = Vec::new();
    projects_inside(root, SEARCH_DEPTH, &mut found);
    found.sort();

    let mut message = format!(
        "'{}' is a Cargo workspace, not one project; run this inside a project folder or name one",
        root.display()
    );

    if !found.is_empty() {
        message.push_str("\n\nProjects found here:");
    }

    for project in found {
        message.push_str(&format!("\n  {}", project.display()));
    }

    message
}

fn rust_entry(root: &Path) -> Result<String, String> {
    if !is_package(root) {
        return Err(not_a_project(root));
    }

    let entry = declared_entry(root).unwrap_or_else(|| DEFAULT_ENTRY.to_string());

    if !root.join(&entry).is_file() {
        return Err(format!(
            "'{}' has no {entry}; the page named in #[rustscript::app(\"...\")] must exist",
            root.display()
        ));
    }

    Ok(entry)
}

impl Project {
    pub fn open(path: &str) -> Result<Project, String> {
        let path = Path::new(path);

        if path.is_file() {
            return Project::from_page(path);
        }

        if !path.is_dir() {
            return Err(format!(
                "'{}' is not a .rsx file or a project folder",
                path.display()
            ));
        }

        let root = path.to_path_buf();

        let (kind, entry) = if root.join(MANIFEST).is_file() {
            (Kind::Rust, rust_entry(&root)?)
        } else if root.join(DEFAULT_ENTRY).is_file() {
            (Kind::Page, DEFAULT_ENTRY.to_string())
        } else {
            return Err(format!(
                "'{}' has no {MANIFEST} and no {DEFAULT_ENTRY}; give the .rsx file instead",
                root.display()
            ));
        };

        Ok(Project {
            name: display_name(&root, &entry),
            root,
            entry,
            kind,
        })
    }

    fn from_page(file: &Path) -> Result<Project, String> {
        let entry = file
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".rsx"))
            .ok_or_else(|| format!("'{}' is not a .rsx file", file.display()))?;

        let root = match file.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
            _ => PathBuf::from("."),
        };

        Ok(Project {
            name: display_name(&root, &entry),
            root,
            entry,
            kind: Kind::Page,
        })
    }

    pub fn title(&self) -> String {
        link(&self.entry, &Files::new(&self.root))
            .ok()
            .and_then(|linked| linked.program.fixed_title())
            .unwrap_or_else(|| self.name.clone())
    }

    pub fn icon(&self) -> String {
        Files::new(&self.root)
            .load(ICON)
            .unwrap_or_else(|_| NO_ICON.to_string())
    }

    pub fn bundle(&self) -> Result<Bundle, String> {
        let linked = link(&self.entry, &Files::new(&self.root)).map_err(|problems| describe(&problems))?;

        if self.kind == Kind::Page {
            let problems = check(&linked.program, Some(&Contract::default()));

            if !problems.is_empty() {
                return Err(describe(&problems));
            }
        }

        Ok(linked.bundle)
    }

    pub fn cargo(&self) -> Command {
        let mut cargo = Command::new("cargo");
        cargo.current_dir(&self.root);
        cargo
    }

    pub fn check(&self) -> Result<(), String> {
        match self.kind {
            Kind::Page => self.bundle().map(|_| println!("{} has no problems", self.entry)),
            Kind::Rust => finish(self.cargo().args(["check", "--lib"]), "cargo check"),
        }
    }

    pub fn run(&self) -> Result<(), String> {
        match self.kind {
            Kind::Page => self.open_window(),
            Kind::Rust => finish(
                self.cargo().args(["run", "--release", "--features", "native"]),
                "cargo run",
            ),
        }
    }

    pub fn serve(&self, port: u16, memory: Option<u64>, cores: Option<usize>) -> Result<(), String> {
        if matches!(self.kind, Kind::Page) {
            return Err(
                "run server needs Rust behind the page; start one with: rustscript new <name>".to_string(),
            );
        }

        let shell = std::env::temp_dir().join(format!("rustscript-server-{}.html", std::process::id()));

        fs::write(&shell, crate::site::server_index(self))
            .map_err(|error| format!("cannot write '{}': {error}", shell.display()))?;

        let mut cargo = self.cargo();

        cargo
            .args(["run", "--release", "--quiet"])
            .env("RUSTSCRIPT_SERVER", "1")
            .env("RUSTSCRIPT_PORT", port.to_string())
            .env("RUSTSCRIPT_SHELL", &shell);

        if let Some(memory) = memory {
            cargo.env("RUSTSCRIPT_MEMORY", memory.to_string());
        }

        if let Some(cores) = cores {
            cargo.env("RUSTSCRIPT_CORES", cores.to_string());
        }

        finish(&mut cargo, "cargo run")
    }

    #[cfg(feature = "native")]
    fn open_window(&self) -> Result<(), String> {
        let app = self.app()?;
        rustscript_native::launch(app, &self.name).map_err(|problem| problem.to_string())
    }

    #[cfg(not(feature = "native"))]
    fn open_window(&self) -> Result<(), String> {
        Err("this build of rustscript was made without the native runtime".to_string())
    }

    #[cfg(feature = "native")]
    fn app(&self) -> Result<rustscript_core::App, String> {
        rustscript_core::App::new(&self.entry, &Files::new(&self.root), rustscript_core::Host::new())
            .map_err(|problems| describe(&problems))
    }
}

pub fn finish(command: &mut Command, label: &str) -> Result<(), String> {
    let status = command
        .status()
        .map_err(|error| format!("{label} could not be started: {error}"))?;

    match status.success() {
        true => Ok(()),
        false => Err(format!("{label} failed")),
    }
}

#[cfg(feature = "native")]
pub fn shot(path: &str, output: &str, size: (u32, u32)) -> Result<(), String> {
    use rustscript_native::{Headless, Size};

    let project = Project::open(path)?;

    if project.kind == Kind::Rust {
        return Err("shot renders .rsx pages; a Rust project draws itself with 'rustscript run'".to_string());
    }

    let size = Size {
        width: size.0,
        height: size.1,
    };

    let mut headless = Headless::new(project.app()?, size).map_err(|problem| problem.to_string())?;
    let png = headless.png()?;

    fs::write(output, png).map_err(|error| format!("cannot write '{output}': {error}"))?;
    println!("wrote {output}");

    Ok(())
}

#[cfg(not(feature = "native"))]
pub fn shot(_path: &str, _output: &str, _size: (u32, u32)) -> Result<(), String> {
    Err("this build of rustscript was made without the native runtime".to_string())
}
