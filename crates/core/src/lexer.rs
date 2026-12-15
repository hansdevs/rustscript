use crate::source::{Fault, Outcome, Span};
use crate::token::{Piece, Spanned, Token, keyword};

pub struct Lexer {
    characters: Vec<char>,
    position: usize,
    file: u16,
    line: u32,
    column: u32,
    line_has_token: bool,
}

impl Lexer {
    pub fn new(source: &str, file: u16) -> Self {
        Lexer::starting_at(source, Span::new(file, 1, 1))
    }

    pub fn starting_at(source: &str, origin: Span) -> Self {
        Lexer {
            characters: source.chars().collect(),
            position: 0,
            file: origin.file,
            line: origin.line,
            column: origin.column,
            line_has_token: false,
        }
    }

    pub fn tokenize(mut self) -> Outcome<Vec<Spanned>> {
        let mut tokens = Vec::new();

        loop {
            self.skip_blank();

            let span = self.span();
            let first_on_line = !self.line_has_token;
            let token = self.next_token()?;
            let finished = token == Token::End;

            self.line_has_token = true;
            tokens.push(Spanned {
                token,
                span,
                first_on_line,
            });

            if finished {
                return Ok(tokens);
            }
        }
    }

    fn span(&self) -> Span {
        Span::new(self.file, self.line, self.column)
    }

    fn peek(&self) -> Option<char> {
        self.characters.get(self.position).copied()
    }

    fn peek_next(&self) -> Option<char> {
        self.characters.get(self.position + 1).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let character = self.peek()?;
        self.position += 1;

        if character == '\n' {
            self.line += 1;
            self.column = 1;
            self.line_has_token = false;
        } else {
            self.column += 1;
        }

        Some(character)
    }

    fn skip_blank(&mut self) {
        while let Some(character) = self.peek() {
            if character == '#' {
                self.skip_line();
            } else if character.is_whitespace() {
                self.advance();
            } else {
                return;
            }
        }
    }

    fn skip_line(&mut self) {
        while let Some(character) = self.peek() {
            if character == '\n' {
                return;
            }
            self.advance();
        }
    }

    fn next_token(&mut self) -> Outcome<Token> {
        let Some(character) = self.peek() else {
            return Ok(Token::End);
        };

        if character.is_ascii_digit() {
            return self.number();
        }

        if character.is_alphabetic() || character == '_' {
            return Ok(self.word());
        }

        if character == '"' {
            return self.text();
        }

        self.symbol()
    }

    fn number(&mut self) -> Outcome<Token> {
        let span = self.span();
        let mut digits = String::new();

        self.take_digits(&mut digits);

        let is_float = self.peek() == Some('.') && self.peek_next().is_some_and(|c| c.is_ascii_digit());

        if !is_float {
            return digits
                .parse()
                .map(Token::Int)
                .map_err(|_| Fault::new(span, format!("{digits} is too large for an int")));
        }

        digits.push('.');
        self.advance();
        self.take_digits(&mut digits);

        digits
            .parse()
            .map(Token::Float)
            .map_err(|_| Fault::new(span, format!("{digits} is not a valid number")))
    }

    fn take_digits(&mut self, digits: &mut String) {
        while let Some(character) = self.peek() {
            if !character.is_ascii_digit() {
                return;
            }
            digits.push(character);
            self.advance();
        }
    }

    fn word(&mut self) -> Token {
        let mut word = String::new();

        while let Some(character) = self.peek() {
            if !character.is_alphanumeric() && character != '_' {
                break;
            }
            word.push(character);
            self.advance();
        }

        keyword(&word).unwrap_or(Token::Ident(word))
    }

    fn text(&mut self) -> Outcome<Token> {
        let start = self.span();
        let mut pieces = Vec::new();
        let mut literal = String::new();

        self.advance();

        loop {
            let Some(character) = self.advance() else {
                return Err(Fault::new(start, "this string is never closed"));
            };

            match character {
                '"' => break,
                '\\' => literal.push(self.escape(start)?),
                '{' => {
                    if !literal.is_empty() {
                        pieces.push(Piece::Literal(std::mem::take(&mut literal)));
                    }
                    pieces.push(self.code(start)?);
                }
                other => literal.push(other),
            }
        }

        if !literal.is_empty() {
            pieces.push(Piece::Literal(literal));
        }

        Ok(Token::Text(pieces))
    }

    fn escape(&mut self, start: Span) -> Outcome<char> {
        let span = self.span();

        let Some(character) = self.advance() else {
            return Err(Fault::new(start, "this string is never closed"));
        };

        match character {
            'n' => Ok('\n'),
            't' => Ok('\t'),
            '\\' | '"' | '{' | '}' => Ok(character),
            other => Err(Fault::new(span, format!("unknown escape '\\{other}'"))),
        }
    }

    fn code(&mut self, start: Span) -> Outcome<Piece> {
        let span = self.span();
        let mut source = String::new();
        let mut depth = 0;

        loop {
            let Some(character) = self.advance() else {
                return Err(Fault::new(start, "this string is never closed"));
            };

            match character {
                '}' if depth == 0 => break,
                '}' => depth -= 1,
                '{' => depth += 1,
                '"' => {
                    source.push('"');
                    self.nested_text(start, &mut source)?;
                    continue;
                }
                _ => {}
            }

            source.push(character);
        }

        if source.trim().is_empty() {
            return Err(Fault::new(span, "there is nothing between the braces"));
        }

        Ok(Piece::Code { source, span })
    }

    fn nested_text(&mut self, start: Span, source: &mut String) -> Outcome<()> {
        loop {
            let Some(character) = self.advance() else {
                return Err(Fault::new(start, "this string is never closed"));
            };

            source.push(character);

            if character == '\\' {
                if let Some(escaped) = self.advance() {
                    source.push(escaped);
                }
            } else if character == '"' {
                return Ok(());
            }
        }
    }

    fn symbol(&mut self) -> Outcome<Token> {
        let span = self.span();
        let character = self.advance().unwrap_or_default();
        let followed_by_equals = self.peek() == Some('=');

        let pair = |lexer: &mut Lexer, double: Token, single: Token| {
            if followed_by_equals {
                lexer.advance();
                double
            } else {
                single
            }
        };

        let token = match character {
            '+' => pair(self, Token::PlusAssign, Token::Plus),
            '-' => pair(self, Token::MinusAssign, Token::Minus),
            '*' => pair(self, Token::StarAssign, Token::Star),
            '/' => pair(self, Token::SlashAssign, Token::Slash),
            '=' => pair(self, Token::Equal, Token::Assign),
            '<' => pair(self, Token::LessEqual, Token::Less),
            '>' => pair(self, Token::GreaterEqual, Token::Greater),
            '!' if followed_by_equals => {
                self.advance();
                Token::NotEqual
            }
            '%' => Token::Percent,
            '(' => Token::LeftParen,
            ')' => Token::RightParen,
            '{' => Token::LeftBrace,
            '}' => Token::RightBrace,
            '[' => Token::LeftBracket,
            ']' => Token::RightBracket,
            ',' => Token::Comma,
            ':' => Token::Colon,
            '.' => Token::Dot,
            other => {
                return Err(Fault::new(span, format!("unexpected character '{other}'")));
            }
        };

        Ok(token)
    }
}
