use std::fs;
use std::path::Path;

const CHECKOUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../rustscript");
const RELEASE: &str = "{ git = \"https://github.com/hansdevs/rustscript\", tag = \"v0.2.0\" }";

const MANIFEST: &str = include_str!("../templates/Cargo.toml");
const LIBRARY: &str = include_str!("../templates/lib.rs");
const BINARY: &str = include_str!("../templates/main.rs");
const RUST_PAGE: &str = include_str!("../templates/app.rsx");
const PLAIN_PAGE: &str = include_str!("../templates/page.rsx");
const STYLES: &str = include_str!("../templates/app.css");
const IGNORED: &str = include_str!("../templates/gitignore");

fn dependency() -> String {
    match Path::new(CHECKOUT).canonicalize() {
        Ok(checkout) => format!("{{ path = \"{}\" }}", checkout.display()),
        Err(_) => RELEASE.to_string(),
    }
}

fn is_valid(name: &str) -> bool {
    let mut characters = name.chars();

    let starts_well = characters.next().is_some_and(|first| first.is_ascii_lowercase());
    let continues_well =
        characters.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');

    starts_well && continues_well
}

fn write(folder: &Path, file: &str, content: &str) -> Result<(), String> {
    let path = folder.join(file);

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create '{}': {error}", parent.display()))?;
    }

    fs::write(&path, content).map_err(|error| format!("cannot write '{}': {error}", path.display()))
}

pub fn create(name: &str, page_only: bool) -> Result<(), String> {
    if !is_valid(name) {
        return Err(format!(
            "'{name}' cannot be a project name; use lowercase letters, digits, '-' and '_', starting with a letter"
        ));
    }

    let folder = Path::new(name);

    if folder.exists() {
        return Err(format!("'{name}' already exists"));
    }

    let fill = |template: &str| {
        template
            .replace("{name}", name)
            .replace("{crate}", &name.replace('-', "_"))
            .replace("{dependency}", &dependency())
    };

    write(folder, "app.css", STYLES)?;

    if page_only {
        write(folder, "app.rsx", PLAIN_PAGE)?;
    } else {
        write(folder, "app.rsx", RUST_PAGE)?;
        write(folder, "Cargo.toml", &fill(MANIFEST))?;
        write(folder, "src/lib.rs", LIBRARY)?;
        write(folder, "src/main.rs", &fill(BINARY))?;
        write(folder, ".gitignore", IGNORED)?;
    }

    println!("Created {name}\n");
    println!("  cd {name}");
    println!("  rustscript dev      serve it with live reload");
    println!("  rustscript run      open it in a native window");
    println!("  rustscript build    build the web version into dist/");

    Ok(())
}
