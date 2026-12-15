use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const TARGET: &str = "wasm32-unknown-unknown";

fn main() {
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let workspace = manifest.join("../..");
    let bundled = out.join("runtime.wasm");

    for watched in [
        "crates/core/src",
        "crates/rustscript/src",
        "crates/runtime/src",
        "Cargo.toml",
    ] {
        println!("cargo:rerun-if-changed={}", workspace.join(watched).display());
    }

    match build_runtime(&workspace, &out.join("runtime-target")) {
        Ok(built) => {
            fs::copy(built, &bundled).expect("the runtime should be copied");
        }
        Err(reason) => {
            println!("cargo:warning=the web runtime was not bundled: {reason}");
            fs::write(&bundled, []).expect("the placeholder should be written");
        }
    }
}

fn build_runtime(workspace: &Path, target_dir: &Path) -> Result<PathBuf, String> {
    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());

    let status = Command::new(cargo)
        .current_dir(workspace)
        .args([
            "build",
            "--package",
            "rustscript-runtime",
            "--profile",
            "web",
            "--target",
            TARGET,
        ])
        .arg("--target-dir")
        .arg(target_dir)
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("RUSTFLAGS")
        .status()
        .map_err(|error| format!("cargo could not be started: {error}"))?;

    if !status.success() {
        return Err(format!("building for {TARGET} failed; is that target installed?"));
    }

    Ok(target_dir
        .join(TARGET)
        .join("web")
        .join("rustscript_runtime.wasm"))
}
