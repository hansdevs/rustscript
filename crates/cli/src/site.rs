use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::project::{Kind, Project};
use crate::sources;

const BRIDGE: &str = include_str!("../assets/rustscript.js");

const RUNTIME: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/runtime.wasm"));
const TARGET: &str = "wasm32-unknown-unknown";

const SMALL: &[&str] = &[
    "profile.release.opt-level=\"z\"",
    "profile.release.lto=true",
    "profile.release.codegen-units=1",
    "profile.release.panic=\"abort\"",
    "profile.release.strip=true",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Development,
    Release,
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

pub fn index(project: &Project, bundle: bool, live: bool) -> String {
    let bundle = if bundle { " data-bundle=\"app.bundle\"" } else { "" };
    let live = if live { " data-live=\"events\"" } else { "" };

    shell(project, &format!("data-app=\"app.wasm\"{bundle}{live}"))
}

pub fn server_index(project: &Project) -> String {
    shell(project, "data-server=\"rustscript\"")
}

fn shell(project: &Project, settings: &str) -> String {
    format!(
        "<!doctype html>\n\
         <html lang=\"en\">\n\
         <head>\n\
         <meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{}</title>\n\
         <link rel=\"icon\" href=\"{}\">\n\
         <script {settings}>\n{BRIDGE}</script>\n\
         </head>\n\
         <body></body>\n\
         </html>\n",
        escape(&project.title()),
        project.icon()
    )
}

fn artifact(messages: &str) -> Option<PathBuf> {
    messages
        .lines()
        .rev()
        .filter(|line| line.contains("\"compiler-artifact\""))
        .find_map(|line| {
            let end = line.find(".wasm\"")? + ".wasm".len();
            let start = line[..end].rfind('"')? + 1;

            Some(PathBuf::from(line[start..end].replace("\\\\", "\\")))
        })
}

fn compile(project: &Project, mode: Mode) -> Result<Vec<u8>, String> {
    let mut cargo = project.cargo();

    cargo.args(["build", "--lib", "--release", "--target", TARGET]);
    cargo.arg("--message-format=json-render-diagnostics");

    if mode == Mode::Release {
        for setting in SMALL {
            cargo.args(["--config", setting]);
        }
    }

    let output = cargo
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .output()
        .map_err(|error| format!("cargo could not be started: {error}"))?;

    if !output.status.success() {
        return Err("the Rust build failed".to_string());
    }

    let built = artifact(&String::from_utf8_lossy(&output.stdout))
        .ok_or("the build produced no .wasm file; the crate needs crate-type = [\"cdylib\", \"rlib\"]")?;

    fs::read(&built).map_err(|error| format!("cannot read '{}': {error}", built.display()))
}

pub fn wasm(project: &Project, mode: Mode) -> Result<Vec<u8>, String> {
    let wasm = match project.kind {
        Kind::Rust => compile(project, mode)?,
        Kind::Page if RUNTIME.is_empty() => {
            return Err(format!(
                "this build of rustscript has no web runtime; rebuild it with the {TARGET} target installed"
            ));
        }
        Kind::Page => RUNTIME.to_vec(),
    };

    Ok(sources::attach(wasm))
}

fn write(folder: &Path, name: &str, content: &[u8]) -> Result<(), String> {
    let path = folder.join(name);

    fs::write(&path, content).map_err(|error| format!("cannot write '{}': {error}", path.display()))?;
    println!("  {:<14} {:>9} bytes", name, content.len());

    Ok(())
}

pub fn build(path: &str, output: Option<&str>) -> Result<(), String> {
    let project = Project::open(path)?;
    let folder = output
        .map(PathBuf::from)
        .unwrap_or_else(|| project.root.join("dist"));
    let ships_bundle = project.kind == Kind::Page;

    let bundle = project.bundle()?;
    let wasm = wasm(&project, Mode::Release)?;

    fs::create_dir_all(&folder).map_err(|error| format!("cannot create '{}': {error}", folder.display()))?;

    println!("Built {} into {}", project.name, folder.display());

    write(
        &folder,
        "index.html",
        index(&project, ships_bundle, false).as_bytes(),
    )?;
    write(&folder, "app.wasm", &wasm)?;
    write(&folder, sources::MAP_NAME, sources::map(&bundle).as_bytes())?;

    if ships_bundle {
        write(&folder, "app.bundle", bundle.encode().as_bytes())?;
    }

    Ok(())
}
