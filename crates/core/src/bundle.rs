use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::ast::{Expr, ExprKind, Program, Stmt, StmtKind, TextPart};
use crate::parser;
use crate::source::{Diagnostic, Fault, Span};
use crate::token::keyword;

const HEADER: &str = "rustscript-bundle 1";

const MEDIA_TYPES: &[(&str, &str)] = &[
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("svg", "image/svg+xml"),
    ("webp", "image/webp"),
    ("ico", "image/x-icon"),
    ("bmp", "image/bmp"),
    ("wav", "audio/wav"),
    ("mp3", "audio/mpeg"),
    ("ogg", "audio/ogg"),
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bundle {
    pub entry: String,
    pub files: Vec<(String, String)>,
}

impl Bundle {
    pub fn single(entry: &str, source: &str) -> Self {
        Bundle {
            entry: entry.to_string(),
            files: vec![(entry.to_string(), source.to_string())],
        }
    }

    pub fn get(&self, path: &str) -> Option<&str> {
        self.files
            .iter()
            .find(|(known, _)| known == path)
            .map(|(_, content)| content.as_str())
    }

    pub fn paths(&self) -> Vec<&str> {
        self.files.iter().map(|(path, _)| path.as_str()).collect()
    }

    fn insert(&mut self, path: &str, content: String) {
        if self.get(path).is_none() {
            self.files.push((path.to_string(), content));
        }
    }

    pub fn encode(&self) -> String {
        let mut encoded = format!("{HEADER}\nentry {}\n", self.entry);

        for (path, content) in &self.files {
            encoded.push_str(&format!("file {} {path}\n{content}\n", content.len()));
        }

        encoded
    }

    pub fn decode(encoded: &str) -> Result<Bundle, String> {
        let malformed = || "this is not a RustScript bundle".to_string();

        let rest = encoded
            .strip_prefix(HEADER)
            .and_then(|rest| rest.strip_prefix('\n'))
            .ok_or_else(malformed)?;

        let (entry_line, mut rest) = rest.split_once('\n').ok_or_else(malformed)?;
        let entry = entry_line.strip_prefix("entry ").ok_or_else(malformed)?;

        let mut bundle = Bundle {
            entry: entry.to_string(),
            files: Vec::new(),
        };

        while !rest.is_empty() {
            let (header, body) = rest.split_once('\n').ok_or_else(malformed)?;
            let header = header.strip_prefix("file ").ok_or_else(malformed)?;
            let (length, path) = header.split_once(' ').ok_or_else(malformed)?;
            let length: usize = length.parse().map_err(|_| malformed())?;

            let content = body.get(..length).ok_or_else(malformed)?;
            rest = body.get(length + 1..).ok_or_else(malformed)?;

            bundle.files.push((path.to_string(), content.to_string()));
        }

        Ok(bundle)
    }
}

pub trait Loader {
    fn load(&self, path: &str) -> Result<String, String>;
}

impl Loader for Bundle {
    fn load(&self, path: &str) -> Result<String, String> {
        self.get(path)
            .map(str::to_string)
            .ok_or_else(|| format!("'{path}' is not part of this app"))
    }
}

pub struct Files {
    root: PathBuf,
}

impl Files {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Files { root: root.into() }
    }
}

impl Loader for Files {
    fn load(&self, path: &str) -> Result<String, String> {
        let full = self.root.join(path);
        let unreadable = |error: std::io::Error| format!("cannot read '{path}': {error}");

        match media_type(path) {
            Some(mime) => {
                let bytes = std::fs::read(&full).map_err(unreadable)?;
                Ok(format!("data:{mime};base64,{}", base64(&bytes)))
            }
            None => std::fs::read_to_string(&full).map_err(unreadable),
        }
    }
}

fn extension(path: &str) -> &str {
    path.rsplit_once('.')
        .map(|(_, extension)| extension)
        .unwrap_or("")
}

fn media_type(path: &str) -> Option<&'static str> {
    let extension = extension(path).to_lowercase();

    MEDIA_TYPES
        .iter()
        .find(|(known, _)| *known == extension)
        .map(|(_, mime)| *mime)
}

pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);

    for chunk in bytes.chunks(3) {
        let first = chunk[0] as u32;
        let second = chunk.get(1).copied().unwrap_or(0) as u32;
        let third = chunk.get(2).copied().unwrap_or(0) as u32;
        let group = (first << 16) | (second << 8) | third;

        let symbol = |shift: u32| ALPHABET[((group >> shift) & 63) as usize] as char;

        encoded.push(symbol(18));
        encoded.push(symbol(12));
        encoded.push(if chunk.len() > 1 { symbol(6) } else { '=' });
        encoded.push(if chunk.len() > 2 { symbol(0) } else { '=' });
    }

    encoded
}

fn resolve(importer: &str, target: &str) -> String {
    let directory = importer
        .rsplit_once('/')
        .map(|(directory, _)| directory)
        .unwrap_or("");
    let mut parts: Vec<&str> = directory.split('/').filter(|part| !part.is_empty()).collect();

    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            name => parts.push(name),
        }
    }

    parts.join("/")
}

fn variable_name(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    let stem = file.split('.').next().unwrap_or(file);

    stem.chars()
        .map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' })
        .collect()
}

fn is_usable(name: &str) -> bool {
    let starts_well = name
        .chars()
        .next()
        .is_some_and(|first| first.is_alphabetic() || first == '_');

    starts_well && keyword(name).is_none()
}

pub struct Linked {
    pub program: Program,
    pub bundle: Bundle,
}

pub fn link(entry: &str, loader: &dyn Loader) -> Result<Linked, Vec<Diagnostic>> {
    let mut linker = Linker {
        loader,
        program: Program::default(),
        bundle: Bundle {
            entry: entry.to_string(),
            files: Vec::new(),
        },
        visited: HashSet::new(),
        named: HashMap::new(),
        problems: Vec::new(),
    };

    match loader.load(entry) {
        Ok(source) => linker.module(entry, source),
        Err(message) => linker.problems.push(Diagnostic::general(message)),
    }

    if !linker.problems.is_empty() {
        return Err(linker.problems);
    }

    Ok(Linked {
        program: linker.program,
        bundle: linker.bundle,
    })
}

struct Linker<'a> {
    loader: &'a dyn Loader,
    program: Program,
    bundle: Bundle,
    visited: HashSet<String>,
    named: HashMap<String, String>,
    problems: Vec<Diagnostic>,
}

impl Linker<'_> {
    fn module(&mut self, path: &str, source: String) {
        if !self.visited.insert(path.to_string()) {
            return;
        }

        let file = self.program.sources.add(path);
        let parsed = parser::parse(&source, file);

        self.bundle.insert(path, source);

        let statements = match parsed {
            Ok(statements) => statements,
            Err(fault) => return self.report(&fault),
        };

        for statement in statements {
            match &statement.kind {
                StmtKind::Import { path: target, name } => {
                    self.import(path, target, name.as_deref(), statement.span);
                }
                _ => self.program.statements.push(statement),
            }
        }
    }

    fn report(&mut self, fault: &Fault) {
        let diagnostic = self.program.sources.diagnostic(fault);
        self.problems.push(diagnostic);
    }

    fn import(&mut self, importer: &str, target: &str, name: Option<&str>, span: Span) {
        let path = resolve(importer, target);

        let content = match self.loader.load(&path) {
            Ok(content) => content,
            Err(message) => return self.report(&Fault::new(span, message)),
        };

        let is_media = media_type(&path).is_some();

        if name.is_some() && !is_media {
            let message = format!("'as' names an image or a sound, and '{target}' is neither");
            return self.report(&Fault::new(span, message));
        }

        match extension(&path).to_lowercase().as_str() {
            "rsx" => self.module(&path, content),
            "css" => self.stylesheet(&path, content),
            _ if is_media => self.media(&path, target, content, name, span),
            other => {
                let message =
                    format!("'.{other}' files cannot be imported; use .rsx, .css, an image or a sound");
                self.report(&Fault::new(span, message));
            }
        }
    }

    fn stylesheet(&mut self, path: &str, content: String) {
        if self.visited.insert(path.to_string()) {
            self.program.stylesheets.push(content.clone());
            self.bundle.insert(path, content);
        }
    }

    fn media(&mut self, path: &str, written: &str, content: String, name: Option<&str>, span: Span) {
        let name = name.map(str::to_string).unwrap_or_else(|| variable_name(path));

        if !is_usable(&name) {
            let message = format!(
                "'{written}' would be called '{name}', which cannot be a name; pick one with: import \"{written}\" as picture"
            );
            return self.report(&Fault::new(span, message));
        }

        match self.named.get(&name) {
            Some(known) if known == path => return,
            Some(known) => {
                let message = format!(
                    "'{name}' is already '{known}'; give this file its own name with: import \"{written}\" as other_{name}"
                );
                return self.report(&Fault::new(span, message));
            }
            None => {}
        }

        self.named.insert(name.clone(), path.to_string());

        let value = Expr {
            kind: ExprKind::Text(vec![TextPart::Literal(content.clone())]),
            span,
        };

        self.program.statements.push(Stmt {
            kind: StmtKind::Let { name, value },
            span,
        });

        self.bundle.insert(path, content);
    }
}
