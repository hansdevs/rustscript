use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span {
    pub file: u16,
    pub line: u32,
    pub column: u32,
}

impl Span {
    pub fn new(file: u16, line: u32, column: u32) -> Self {
        Span { file, line, column }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    pub span: Span,
    pub message: String,
}

impl Fault {
    pub fn new(span: Span, message: impl Into<String>) -> Self {
        Fault {
            span,
            message: message.into(),
        }
    }
}

pub type Outcome<T> = Result<T, Fault>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub message: String,
}

impl Diagnostic {
    pub fn general(message: impl Into<String>) -> Self {
        Diagnostic {
            file: String::new(),
            line: 0,
            column: 0,
            message: message.into(),
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        if self.file.is_empty() {
            return write!(formatter, "{}", self.message);
        }

        write!(
            formatter,
            "{}:{}:{}: {}",
            self.file, self.line, self.column, self.message
        )
    }
}

impl std::error::Error for Diagnostic {}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceMap {
    files: Vec<String>,
}

impl SourceMap {
    pub fn add(&mut self, path: &str) -> u16 {
        if let Some(index) = self.files.iter().position(|known| known == path) {
            return index as u16;
        }

        self.files.push(path.to_string());
        (self.files.len() - 1) as u16
    }

    pub fn path(&self, file: u16) -> &str {
        self.files.get(file as usize).map(String::as_str).unwrap_or("")
    }

    pub fn diagnostic(&self, fault: &Fault) -> Diagnostic {
        Diagnostic {
            file: self.path(fault.span.file).to_string(),
            line: fault.span.line,
            column: fault.span.column,
            message: fault.message.clone(),
        }
    }
}
