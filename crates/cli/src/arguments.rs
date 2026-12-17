pub const HELP: &str = "\
rustscript: write the page in .rsx and the logic in Rust

Usage:
  rustscript new <name> [--page]     Start a project (--page for .rsx only, no Rust; --pong for a small game)
  rustscript dev [path] [-p port]    Serve with live reload (add --open to open a browser)
  rustscript build [path] [-o dir]   Build the web version into dist/
  rustscript run [path]              Open the app in a native window, with no browser
  rustscript run server [path]       Run the Rust on a server and log every call (r4 c4 s500 caps memory at 4 GiB, cores at 4 and visitors at 500)
  rustscript check [path]            Check the page without building it
  rustscript shot <page> <png>       Render a .rsx page to an image (--size 800x600)

A path is a .rsx file or a project folder. It defaults to the current folder.";

const DEFAULT_PORT: u16 = 8080;
const DEFAULT_SIZE: (u32, u32) = (800, 600);

const MEMORY: char = 'r';
const CORES: char = 'c';
const VISITORS: char = 's';
const LIMITS: &[char] = &[MEMORY, CORES, VISITORS];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Starter {
    Counter,
    Page,
    Pong,
}

pub enum Command {
    Help,
    Version,
    New {
        name: String,
        starter: Starter,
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
    Serve {
        path: String,
        port: u16,
        memory: Option<u64>,
        cores: Option<usize>,
        visitors: Option<usize>,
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

fn limit(word: &str, letter: char) -> Option<u64> {
    let amount = word.strip_prefix(letter)?;

    amount.strip_prefix('-').unwrap_or(amount).parse().ok()
}

fn run(words: Vec<String>, given_port: Option<String>) -> Result<Command, String> {
    let here = || ".".to_string();

    if words.first().map(String::as_str) != Some("server") {
        return Ok(Command::Run {
            path: words.into_iter().next().unwrap_or_else(here),
        });
    }

    let words = &words[1..];
    let is_limit = |word: &&String| LIMITS.iter().any(|letter| limit(word, *letter).is_some());

    Ok(Command::Serve {
        path: words
            .iter()
            .find(|word| !is_limit(word))
            .cloned()
            .unwrap_or_else(here),
        port: port(given_port)?,
        memory: words.iter().find_map(|word| limit(word, MEMORY)),
        cores: words
            .iter()
            .find_map(|word| limit(word, CORES))
            .map(|cores| cores as usize),
        visitors: words
            .iter()
            .find_map(|word| limit(word, VISITORS))
            .map(|visitors| visitors as usize),
    })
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

    let starter = match (has("--page"), has("--pong")) {
        (true, true) => return Err("--page and --pong are two different starters; pick one".to_string()),
        (true, false) => Starter::Page,
        (false, true) => Starter::Pong,
        (false, false) => Starter::Counter,
    };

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
            starter,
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
        "run" => run(positional.collect(), arguments.port)?,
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
