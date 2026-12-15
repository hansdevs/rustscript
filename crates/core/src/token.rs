use crate::source::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Int(i64),
    Float(f64),
    Text(Vec<Piece>),
    Ident(String),

    Let,
    Fn,
    Return,
    If,
    Else,
    While,
    For,
    In,
    Break,
    Continue,
    True,
    False,
    None,
    And,
    Or,
    Not,
    Page,
    Style,
    On,
    Import,
    Use,

    Plus,
    Minus,
    Star,
    Slash,
    Percent,

    Assign,
    PlusAssign,
    MinusAssign,
    StarAssign,
    SlashAssign,

    Equal,
    NotEqual,
    Less,
    Greater,
    LessEqual,
    GreaterEqual,

    LeftParen,
    RightParen,
    LeftBrace,
    RightBrace,
    LeftBracket,
    RightBracket,

    Comma,
    Colon,
    Dot,

    End,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    Literal(String),
    Code { source: String, span: Span },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Spanned {
    pub token: Token,
    pub span: Span,
    pub first_on_line: bool,
}

pub fn keyword(word: &str) -> Option<Token> {
    let token = match word {
        "let" => Token::Let,
        "fn" => Token::Fn,
        "return" => Token::Return,
        "if" => Token::If,
        "else" => Token::Else,
        "while" => Token::While,
        "for" => Token::For,
        "in" => Token::In,
        "break" => Token::Break,
        "continue" => Token::Continue,
        "true" => Token::True,
        "false" => Token::False,
        "none" => Token::None,
        "and" => Token::And,
        "or" => Token::Or,
        "not" => Token::Not,
        "page" => Token::Page,
        "style" => Token::Style,
        "on" => Token::On,
        "import" => Token::Import,
        "use" => Token::Use,
        _ => return None,
    };

    Some(token)
}

pub fn describe(token: &Token) -> String {
    match token {
        Token::Int(value) => value.to_string(),
        Token::Float(value) => value.to_string(),
        Token::Text(_) => "a string".to_string(),
        Token::Ident(name) => format!("'{name}'"),
        Token::End => "the end of the file".to_string(),
        other => format!("'{}'", symbol(other)),
    }
}

pub fn as_word(token: &Token) -> Option<String> {
    match token {
        Token::Ident(name) => Some(name.clone()),
        other => Some(symbol(other))
            .filter(|word| word.chars().all(char::is_alphabetic) && !word.is_empty())
            .map(str::to_string),
    }
}

fn symbol(token: &Token) -> &'static str {
    match token {
        Token::Let => "let",
        Token::Fn => "fn",
        Token::Return => "return",
        Token::If => "if",
        Token::Else => "else",
        Token::While => "while",
        Token::For => "for",
        Token::In => "in",
        Token::Break => "break",
        Token::Continue => "continue",
        Token::True => "true",
        Token::False => "false",
        Token::None => "none",
        Token::And => "and",
        Token::Or => "or",
        Token::Not => "not",
        Token::Page => "page",
        Token::Style => "style",
        Token::On => "on",
        Token::Import => "import",
        Token::Use => "use",
        Token::Plus => "+",
        Token::Minus => "-",
        Token::Star => "*",
        Token::Slash => "/",
        Token::Percent => "%",
        Token::Assign => "=",
        Token::PlusAssign => "+=",
        Token::MinusAssign => "-=",
        Token::StarAssign => "*=",
        Token::SlashAssign => "/=",
        Token::Equal => "==",
        Token::NotEqual => "!=",
        Token::Less => "<",
        Token::Greater => ">",
        Token::LessEqual => "<=",
        Token::GreaterEqual => ">=",
        Token::LeftParen => "(",
        Token::RightParen => ")",
        Token::LeftBrace => "{",
        Token::RightBrace => "}",
        Token::LeftBracket => "[",
        Token::RightBracket => "]",
        Token::Comma => ",",
        Token::Colon => ":",
        Token::Dot => ".",
        Token::Int(_) | Token::Float(_) | Token::Text(_) | Token::Ident(_) | Token::End => "",
    }
}

const TAGS: &[&str] = &[
    "a",
    "article",
    "aside",
    "audio",
    "b",
    "blockquote",
    "br",
    "button",
    "canvas",
    "code",
    "details",
    "dialog",
    "div",
    "em",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "i",
    "img",
    "input",
    "label",
    "li",
    "main",
    "nav",
    "ol",
    "option",
    "p",
    "pre",
    "section",
    "select",
    "small",
    "span",
    "strong",
    "summary",
    "table",
    "tbody",
    "td",
    "text",
    "textarea",
    "tfoot",
    "th",
    "thead",
    "tr",
    "u",
    "ul",
    "video",
];

pub fn is_tag(name: &str) -> bool {
    TAGS.binary_search(&name).is_ok()
}

pub fn tags() -> &'static [&'static str] {
    TAGS
}
