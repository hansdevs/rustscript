pub const HELP: &str = "\
rustscript: write the page in .rsx and the logic in Rust

Usage:
  rustscript new <name> [--page]     Start a project (--page for .rsx only, no Rust)
  rustscript dev [path] [-p port]    Serve with live reload (add --open to open a browser)
  rustscript build [path] [-o dir]   Build the web version into dist/
  rustscript run [path]              Open the app in a native window, with no browser
  rustscript check [path]            Check the page without building it
  rustscript shot <page> <png>       Render a .rsx page to an image (--size 800x600)

A path is a .rsx file or a project folder. It defaults to the current folder.";

const DEFAULT_PORT: u16 = 8080;
const DEFAULT_SIZE: (u32, u32) = (800, 600);

pub enum Command {
    Help,
    Version,
    New {
        name: String,
        page_only: bool,
    },
    Check {
        path: String,
    },
    Build {
        path: String,
        output: Option<String>,
    },
    Dev {
        path: String,
        port: u16,
        open: bool,
    },
    Run {
        path: String,
    },
    Shot {
        path: String,
        output: String,
        size: (u32, u32),
    },
}

struct Arguments {
    positional: Vec<String>,
    flags: Vec<String>,
    port: Option<String>,
    output: Option<String>,
    size: Option<String>,
}

fn split(arguments: Vec<String>) -> Result<Arguments, String> {
    let mut split = Arguments {
        positional: Vec::new(),
        flags: Vec::new(),
        port: None,
        output: None,
        size: None,
    };

    let mut arguments = arguments.into_iter();

    while let Some(argument) = arguments.next() {
        let mut value = || {
            arguments
                .next()
                .ok_or_else(|| format!("{argument} needs a value after it"))
        };

        match argument.as_str() {
            "-p" | "--port" => split.port = Some(value()?),
            "-o" | "--output" => split.output = Some(value()?),
            "--size" => split.size = Some(value()?),
            flag if flag.starts_with('-') => split.flags.push(argument),
            _ => split.positional.push(argument),
        }
    }

    Ok(split)
}

fn port(text: Option<String>) -> Result<u16, String> {
    match text {
        Some(text) => text.parse().map_err(|_| format!("'{text}' is not a port number")),
        None => Ok(DEFAULT_PORT),
    }
}

fn size(text: Option<String>) -> Result<(u32, u32), String> {
    let Some(text) = text else {
        return Ok(DEFAULT_SIZE);
    };

    text.split_once('x')
        .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)))
        .ok_or_else(|| format!("'{text}' is not a size; write it like 800x600"))
}

pub fn parse(arguments: Vec<String>) -> Result<Command, String> {
    let mut arguments = split(arguments)?;

    let has = |flag: &str| arguments.flags.iter().any(|given| given == flag);

    if has("--help") || has("-h") {
        return Ok(Command::Help);
    }

    if has("--version") || has("-V") {
        return Ok(Command::Version);
    }

    let page_only = has("--page");
    let open = has("--open");

    let mut positional = std::mem::take(&mut arguments.positional).into_iter();

    let Some(name) = positional.next() else {
        return Ok(Command::Help);
    };

    let mut path = || positional.next().unwrap_or_else(|| ".".to_string());

    let command = match name.as_str() {
        "help" => Command::Help,
        "version" => Command::Version,
        "new" => Command::New {
            name: positional
                .next()
                .ok_or("give the new project a name: rustscript new <name>")?,
            page_only,
        },
        "check" => Command::Check { path: path() },
        "build" => Command::Build {
            path: path(),
            output: arguments.output,
        },
        "dev" | "serve" | "preview" => Command::Dev {
            path: path(),
            port: port(arguments.port)?,
            open,
        },
        "run" => Command::Run { path: path() },
        "shot" => Command::Shot {
            path: positional
                .next()
                .ok_or("give the page to render: rustscript shot <page> <png>")?,
            output: positional
                .next()
                .ok_or("give the image to write: rustscript shot <page> <png>")?,
            size: size(arguments.size)?,
        },
        page if page.ends_with(".rsx") => Command::Dev {
            path: name.clone(),
            port: port(arguments.port)?,
            open: true,
        },
        other => return Err(format!("'{other}' is not a command\n\n{HELP}")),
    };

    Ok(command)
}
