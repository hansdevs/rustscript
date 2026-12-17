use crate::address::captures;
use std::rc::Rc;

use crate::source::{SourceMap, Span};

#[derive(Debug, Clone, Default)]
pub struct Program {
    pub statements: Vec<Stmt>,
    pub stylesheets: Vec<String>,
    pub sources: SourceMap,
}

pub fn clean_path(path: &str) -> String {
    let path = path
        .split(['?', '#'])
        .next()
        .unwrap_or(path)
        .trim_end_matches('/');

    match path.is_empty() {
        true => "/".to_string(),
        false => path.to_string(),
    }
}

impl Expr {
    pub fn address(&self) -> Option<String> {
        let ExprKind::Text(parts) = &self.kind else {
            return None;
        };

        parts
            .iter()
            .map(|part| match part {
                TextPart::Literal(text) => Some(text.clone()),
                TextPart::Value(Expr {
                    kind: ExprKind::Name(name),
                    ..
                }) => Some(format!("{{{name}}}")),
                _ => None,
            })
            .collect()
    }
}

impl Program {
    pub fn pages(&self) -> impl Iterator<Item = &Page> {
        self.statements
            .iter()
            .filter_map(|statement| match &statement.kind {
                StmtKind::Page(page) => Some(page),
                _ => None,
            })
    }

    pub fn page(&self) -> Option<&Page> {
        self.pages().next()
    }

    pub fn page_at(&self, path: &str) -> Option<(&Page, Vec<(String, String)>)> {
        let exact = self.pages().find(|page| page.path.as_deref() == Some(path));
        let fallback = || self.pages().find(|page| page.path.is_none());

        let fitting = || {
            self.pages()
                .find_map(|page| Some((page, captures(page.path.as_deref()?, path)?)))
        };

        exact
            .map(|page| (page, Vec::new()))
            .or_else(fitting)
            .or_else(|| fallback().map(|page| (page, Vec::new())))
    }

    pub fn paths(&self) -> Vec<String> {
        self.pages().filter_map(|page| page.path.clone()).collect()
    }

    pub fn fixed_title(&self) -> Option<String> {
        let ExprKind::Text(parts) = &self.page()?.title.as_ref()?.kind else {
            return None;
        };

        parts
            .iter()
            .map(|part| match part {
                TextPart::Literal(text) => Some(text.as_str()),
                TextPart::Value(_) => None,
            })
            .collect()
    }

    pub fn rust_names(&self) -> Vec<&Name> {
        self.statements
            .iter()
            .filter_map(|statement| match &statement.kind {
                StmtKind::UseRust(names) => Some(names),
                _ => None,
            })
            .flatten()
            .collect()
    }
}

#[derive(Debug, Clone)]
pub struct Name {
    pub text: String,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum StmtKind {
    Import {
        path: String,
        name: Option<String>,
    },
    UseRust(Vec<Name>),
    Let {
        name: String,
        value: Expr,
    },
    Assign {
        target: Target,
        value: Expr,
    },
    Function(Rc<Function>),
    Component(Rc<Component>),
    Return(Option<Expr>),
    If {
        condition: Expr,
        then_body: Vec<Stmt>,
        else_body: Vec<Stmt>,
    },
    While {
        condition: Expr,
        body: Vec<Stmt>,
    },
    For {
        variable: String,
        iterable: Expr,
        body: Vec<Stmt>,
    },
    Break,
    Continue,
    Page(Page),
    Expr(Expr),
}

#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub parameters: Vec<String>,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub struct Component {
    pub name: String,
    pub parameters: Vec<String>,
    pub body: Vec<Element>,
}

#[derive(Debug, Clone)]
pub struct Target {
    pub name: String,
    pub path: Vec<Step>,
}

#[derive(Debug, Clone)]
pub enum Step {
    Index(Expr),
    Field(String),
}

impl Target {
    pub fn root(&self) -> &str {
        &self.name
    }
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    None,
    Int(i64),
    Float(f64),
    Bool(bool),
    Text(Vec<TextPart>),
    Name(String),
    List(Vec<Expr>),
    Record(Vec<(String, Expr)>),
    Unary {
        operator: UnaryOp,
        operand: Box<Expr>,
    },
    Binary {
        operator: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Call {
        name: String,
        arguments: Vec<Expr>,
    },
    Method {
        receiver: Box<Expr>,
        name: String,
        arguments: Vec<Expr>,
    },
    Index {
        receiver: Box<Expr>,
        index: Box<Expr>,
    },
    Field {
        receiver: Box<Expr>,
        name: String,
    },
}

#[derive(Debug, Clone)]
pub enum TextPart {
    Literal(String),
    Value(Expr),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Negate,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Equal,
    NotEqual,
    Less,
    Greater,
    LessEqual,
    GreaterEqual,
    And,
    Or,
}

impl BinaryOp {
    pub fn symbol(self) -> &'static str {
        match self {
            BinaryOp::Add => "+",
            BinaryOp::Subtract => "-",
            BinaryOp::Multiply => "*",
            BinaryOp::Divide => "/",
            BinaryOp::Remainder => "%",
            BinaryOp::Equal => "==",
            BinaryOp::NotEqual => "!=",
            BinaryOp::Less => "<",
            BinaryOp::Greater => ">",
            BinaryOp::LessEqual => "<=",
            BinaryOp::GreaterEqual => ">=",
            BinaryOp::And => "and",
            BinaryOp::Or => "or",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Page {
    pub path: Option<String>,
    pub title: Option<Expr>,
    pub styles: Vec<StyleProp>,
    pub handlers: Vec<Handler>,
    pub children: Vec<Element>,
}

#[derive(Debug, Clone)]
pub enum Element {
    Tag(Tag),
    If {
        condition: Expr,
        then_body: Vec<Element>,
        else_body: Vec<Element>,
    },
    For {
        variable: String,
        iterable: Expr,
        body: Vec<Element>,
    },
    Use {
        name: String,
        arguments: Vec<Expr>,
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub struct Tag {
    pub name: String,
    pub text: Option<Expr>,
    pub attributes: Vec<Attribute>,
    pub styles: Vec<StyleProp>,
    pub handlers: Vec<Handler>,
    pub drawing: Option<Drawing>,
    pub children: Vec<Element>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Attribute {
    pub name: String,
    pub value: Expr,
}

#[derive(Debug, Clone)]
pub struct StyleProp {
    pub name: String,
    pub value: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Handler {
    pub event: String,
    pub body: Rc<Vec<Stmt>>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Drawing {
    pub body: Vec<Stmt>,
    pub span: Span,
}
