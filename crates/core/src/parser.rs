use std::rc::Rc;

use crate::address::is_well_formed;
use crate::ast::{
    Attribute, BinaryOp, Component, Drawing, Element, Expr, ExprKind, Function, Handler, Name, Page, Step,
    Stmt, StmtKind, StyleProp, Tag, Target, TextPart, UnaryOp, clean_path,
};
use crate::lexer::Lexer;
use crate::source::{Fault, Outcome, Span};
use crate::token::{Piece, Spanned, Token, as_word, describe, is_tag};

const ADDRESS: &str = "a page's address starts with '/' and is plain text, with a name in braces for a part that varies, \
                       like page \"/about\" or page \"/notes/{id}\"";

const COMPONENT: &str = "component";

pub struct Parser {
    tokens: Vec<Spanned>,
    position: usize,
}

pub fn parse(source: &str, file: u16) -> Outcome<Vec<Stmt>> {
    let tokens = Lexer::new(source, file).tokenize()?;
    Parser::new(tokens).statements()
}

impl Parser {
    pub fn new(tokens: Vec<Spanned>) -> Self {
        Parser { tokens, position: 0 }
    }

    pub fn statements(&mut self) -> Outcome<Vec<Stmt>> {
        let mut statements = Vec::new();

        while !self.check(&Token::End) {
            statements.push(self.statement()?);
        }

        Ok(statements)
    }

    fn current(&self) -> &Spanned {
        let last = self.tokens.len() - 1;
        &self.tokens[self.position.min(last)]
    }

    fn peek(&self) -> &Token {
        &self.current().token
    }

    fn peek_at(&self, offset: usize) -> &Token {
        let last = self.tokens.len() - 1;
        &self.tokens[(self.position + offset).min(last)].token
    }

    fn span(&self) -> Span {
        self.current().span
    }

    fn starts_line(&self) -> bool {
        self.current().first_on_line
    }

    fn opens_brackets(&self, offset: usize) -> bool {
        let last = self.tokens.len() - 1;
        let bracket = &self.tokens[(self.position + offset).min(last)];

        bracket.token == Token::LeftParen && !bracket.first_on_line
    }

    fn advance(&mut self) -> Token {
        let token = self.peek().clone();

        if self.position < self.tokens.len() - 1 {
            self.position += 1;
        }

        token
    }

    fn check(&self, token: &Token) -> bool {
        self.peek() == token
    }

    fn accept(&mut self, token: &Token) -> bool {
        if self.check(token) {
            self.advance();
            return true;
        }

        false
    }

    fn expect(&mut self, token: Token) -> Outcome<Span> {
        let span = self.span();

        if self.accept(&token) {
            return Ok(span);
        }

        Err(self.unexpected(&describe(&token)))
    }

    fn unexpected(&self, wanted: &str) -> Fault {
        Fault::new(
            self.span(),
            format!("expected {wanted}, found {}", describe(self.peek())),
        )
    }

    fn at_word(&self, word: &str) -> bool {
        matches!(self.peek(), Token::Ident(name) if name == word)
    }

    fn identifier(&mut self, wanted: &str) -> Outcome<String> {
        match self.peek().clone() {
            Token::Ident(name) => {
                self.advance();
                Ok(name)
            }
            _ => Err(self.unexpected(wanted)),
        }
    }

    fn statement(&mut self) -> Outcome<Stmt> {
        let span = self.span();

        let kind = match self.peek() {
            Token::Import => self.import()?,
            Token::Use => self.use_rust()?,
            Token::Let => self.declaration()?,
            Token::Fn => self.function()?,
            Token::Return => self.return_statement()?,
            Token::If => self.if_statement()?,
            Token::While => self.while_statement()?,
            Token::For => self.for_statement()?,
            Token::Page => self.page()?,
            Token::Ident(word) if word == COMPONENT && self.defines_component() => self.component()?,
            Token::Break => {
                self.advance();
                StmtKind::Break
            }
            Token::Continue => {
                self.advance();
                StmtKind::Continue
            }
            _ => self.expression_statement()?,
        };

        Ok(Stmt { kind, span })
    }

    fn import(&mut self) -> Outcome<StmtKind> {
        self.advance();

        let span = self.span();

        let path = match self.advance() {
            Token::Text(pieces) => match pieces.as_slice() {
                [Piece::Literal(path)] => path.clone(),
                _ => return Err(Fault::new(span, "an import path must be a plain string")),
            },
            _ => return Err(Fault::new(span, "expected a file path in quotes after 'import'")),
        };

        let renamed = self.at_word("as") && !self.starts_line();

        let name = match renamed {
            true => {
                self.advance();
                Some(self.identifier("a name for the imported file")?)
            }
            false => None,
        };

        Ok(StmtKind::Import { path, name })
    }

    fn use_rust(&mut self) -> Outcome<StmtKind> {
        self.advance();

        let span = self.span();
        let source = self.identifier("'rust'")?;

        if source != "rust" {
            return Err(Fault::new(
                span,
                format!("'use {source}' is not known; write 'use rust {{ ... }}'"),
            ));
        }

        self.expect(Token::LeftBrace)?;

        let mut names = Vec::new();

        while !self.check(&Token::RightBrace) {
            let span = self.span();
            let text = self.identifier("a name from Rust")?;

            names.push(Name { text, span });
            self.accept(&Token::Comma);
        }

        self.expect(Token::RightBrace)?;

        Ok(StmtKind::UseRust(names))
    }

    fn declaration(&mut self) -> Outcome<StmtKind> {
        self.advance();

        let name = self.identifier("a variable name")?;
        self.expect(Token::Assign)?;
        let value = self.expression()?;

        Ok(StmtKind::Let { name, value })
    }

    fn parameters(&mut self) -> Outcome<Vec<String>> {
        let mut parameters = Vec::new();

        self.expect(Token::LeftParen)?;

        while !self.check(&Token::RightParen) {
            parameters.push(self.identifier("a parameter name")?);

            if !self.accept(&Token::Comma) {
                break;
            }
        }

        self.expect(Token::RightParen)?;

        Ok(parameters)
    }

    fn function(&mut self) -> Outcome<StmtKind> {
        self.advance();

        let name = self.identifier("a function name")?;
        let parameters = self.parameters()?;
        let body = self.block()?;

        Ok(StmtKind::Function(Rc::new(Function {
            name,
            parameters,
            body,
        })))
    }

    fn defines_component(&self) -> bool {
        matches!(self.peek_at(1), Token::Ident(_)) && self.opens_brackets(2)
    }

    fn component(&mut self) -> Outcome<StmtKind> {
        self.advance();

        let name = self.identifier("a component name")?;
        let parameters = self.parameters()?;
        let body = self.elements()?;

        Ok(StmtKind::Component(Rc::new(Component {
            name,
            parameters,
            body,
        })))
    }

    fn return_statement(&mut self) -> Outcome<StmtKind> {
        self.advance();

        let has_value = !self.starts_line() && !self.check(&Token::RightBrace) && !self.check(&Token::End);

        if !has_value {
            return Ok(StmtKind::Return(None));
        }

        Ok(StmtKind::Return(Some(self.expression()?)))
    }

    fn if_statement(&mut self) -> Outcome<StmtKind> {
        self.advance();

        let condition = self.expression()?;
        let then_body = self.block()?;
        let mut else_body = Vec::new();

        if self.accept(&Token::Else) {
            if self.check(&Token::If) {
                let span = self.span();
                let kind = self.if_statement()?;
                else_body.push(Stmt { kind, span });
            } else {
                else_body = self.block()?;
            }
        }

        Ok(StmtKind::If {
            condition,
            then_body,
            else_body,
        })
    }

    fn while_statement(&mut self) -> Outcome<StmtKind> {
        self.advance();

        let condition = self.expression()?;
        let body = self.block()?;

        Ok(StmtKind::While { condition, body })
    }

    fn for_statement(&mut self) -> Outcome<StmtKind> {
        self.advance();

        let variable = self.identifier("a loop variable")?;
        self.expect(Token::In)?;
        let iterable = self.expression()?;
        let body = self.block()?;

        Ok(StmtKind::For {
            variable,
            iterable,
            body,
        })
    }

    fn block(&mut self) -> Outcome<Vec<Stmt>> {
        let mut statements = Vec::new();

        self.expect(Token::LeftBrace)?;

        while !self.check(&Token::RightBrace) {
            if self.check(&Token::End) {
                return Err(self.unexpected("'}'"));
            }
            statements.push(self.statement()?);
        }

        self.expect(Token::RightBrace)?;

        Ok(statements)
    }

    fn expression_statement(&mut self) -> Outcome<StmtKind> {
        let span = self.span();
        let expression = self.expression()?;

        let operator = match self.peek() {
            Token::Assign => None,
            Token::PlusAssign => Some(BinaryOp::Add),
            Token::MinusAssign => Some(BinaryOp::Subtract),
            Token::StarAssign => Some(BinaryOp::Multiply),
            Token::SlashAssign => Some(BinaryOp::Divide),
            _ => return Ok(StmtKind::Expr(expression)),
        };

        self.advance();

        let target = assignment_target(&expression)?;
        let right = self.expression()?;

        let value = match operator {
            None => right,
            Some(operator) => Expr {
                kind: ExprKind::Binary {
                    operator,
                    left: Box::new(expression),
                    right: Box::new(right),
                },
                span,
            },
        };

        Ok(StmtKind::Assign { target, value })
    }

    fn page(&mut self) -> Outcome<StmtKind> {
        self.advance();

        let mut page = Page::default();

        if !self.check(&Token::LeftBrace) {
            let span = self.span();
            let address = self.expression()?.address();

            page.path = match address {
                Some(path) if is_well_formed(&path) => Some(clean_path(&path)),
                _ => return Err(Fault::new(span, ADDRESS)),
            };
        }

        self.expect(Token::LeftBrace)?;

        while !self.check(&Token::RightBrace) {
            if self.check(&Token::Style) {
                page.styles.extend(self.style_block()?);
            } else if self.check(&Token::On) {
                page.handlers.push(self.handler()?);
            } else if self.at_page_title() {
                self.advance();
                self.advance();
                page.title = Some(self.expression()?);
            } else {
                page.children.push(self.element()?);
            }
        }

        self.expect(Token::RightBrace)?;

        Ok(StmtKind::Page(page))
    }

    fn at_page_title(&self) -> bool {
        self.at_word("title") && *self.peek_at(1) == Token::Colon
    }

    fn elements(&mut self) -> Outcome<Vec<Element>> {
        let mut elements = Vec::new();

        self.expect(Token::LeftBrace)?;

        while !self.check(&Token::RightBrace) {
            elements.push(self.element()?);
        }

        self.expect(Token::RightBrace)?;

        Ok(elements)
    }

    fn element(&mut self) -> Outcome<Element> {
        match self.peek() {
            Token::If => self.if_element(),
            Token::For => self.for_element(),
            Token::Ident(_) if self.opens_brackets(1) => self.placement(),
            _ => self.tag().map(Element::Tag),
        }
    }

    fn placement(&mut self) -> Outcome<Element> {
        let span = self.span();
        let name = self.identifier("a component name")?;
        let arguments = self.arguments()?;

        Ok(Element::Use {
            name,
            arguments,
            span,
        })
    }

    fn if_element(&mut self) -> Outcome<Element> {
        self.advance();

        let condition = self.expression()?;
        let then_body = self.elements()?;
        let mut else_body = Vec::new();

        if self.accept(&Token::Else) {
            if self.check(&Token::If) {
                else_body.push(self.if_element()?);
            } else {
                else_body = self.elements()?;
            }
        }

        Ok(Element::If {
            condition,
            then_body,
            else_body,
        })
    }

    fn for_element(&mut self) -> Outcome<Element> {
        self.advance();

        let variable = self.identifier("a loop variable")?;
        self.expect(Token::In)?;
        let iterable = self.expression()?;
        let body = self.elements()?;

        Ok(Element::For {
            variable,
            iterable,
            body,
        })
    }

    fn tag(&mut self) -> Outcome<Tag> {
        let span = self.span();
        let name = self.identifier("an element such as div, p or button")?;

        if !is_tag(&name) {
            return Err(Fault::new(
                span,
                format!("'{name}' is not an element; use one such as div, p, h1 or button"),
            ));
        }

        let mut tag = Tag {
            name,
            text: None,
            attributes: Vec::new(),
            styles: Vec::new(),
            handlers: Vec::new(),
            drawing: None,
            children: Vec::new(),
            span,
        };

        if matches!(self.peek(), Token::Text(_)) {
            tag.text = Some(self.expression()?);
        }

        if self.accept(&Token::LeftBrace) {
            while !self.check(&Token::RightBrace) {
                self.tag_item(&mut tag)?;
            }
            self.expect(Token::RightBrace)?;
        }

        Ok(tag)
    }

    fn tag_item(&mut self, tag: &mut Tag) -> Outcome<()> {
        if self.check(&Token::Style) {
            tag.styles.extend(self.style_block()?);
        } else if self.check(&Token::On) {
            tag.handlers.push(self.handler()?);
        } else if self.at_drawing() {
            tag.drawing = Some(self.drawing(tag)?);
        } else if self.at_attribute() {
            tag.attributes.push(self.attribute()?);
        } else if self.check(&Token::End) {
            return Err(self.unexpected("'}'"));
        } else {
            tag.children.push(self.element()?);
        }

        Ok(())
    }

    fn at_attribute(&self) -> bool {
        let mut offset = match self.peek() {
            Token::Ident(_) | Token::For => 1,
            _ => return false,
        };

        while *self.peek_at(offset) == Token::Minus && as_word(self.peek_at(offset + 1)).is_some() {
            offset += 2;
        }

        *self.peek_at(offset) == Token::Colon
    }

    fn attribute(&mut self) -> Outcome<Attribute> {
        let name = self.dashed_name()?;
        self.expect(Token::Colon)?;
        let value = self.expression()?;

        Ok(Attribute { name, value })
    }

    fn dashed_name(&mut self) -> Outcome<String> {
        let Some(mut name) = as_word(self.peek()) else {
            return Err(self.unexpected("a name"));
        };

        self.advance();

        while self.check(&Token::Minus) {
            let Some(part) = as_word(self.peek_at(1)) else {
                break;
            };

            self.advance();
            self.advance();

            name.push('-');
            name.push_str(&part);
        }

        Ok(name)
    }

    fn style_block(&mut self) -> Outcome<Vec<StyleProp>> {
        let mut styles = Vec::new();

        self.advance();
        self.expect(Token::LeftBrace)?;

        while !self.check(&Token::RightBrace) {
            let span = self.span();

            let prefix = match self.accept(&Token::Minus) {
                true => "-",
                false => "",
            };

            if as_word(self.peek()).is_none() {
                return Err(self.unexpected("a style name"));
            }

            let name = format!("{prefix}{}", self.dashed_name()?);
            let value = match self.accept(&Token::Colon) {
                true => Some(self.expression()?),
                false => None,
            };

            styles.push(StyleProp { name, value, span });
        }

        self.expect(Token::RightBrace)?;

        Ok(styles)
    }

    fn at_drawing(&self) -> bool {
        self.at_word("draw") && *self.peek_at(1) == Token::LeftBrace
    }

    fn drawing(&mut self, tag: &Tag) -> Outcome<Drawing> {
        let span = self.span();

        if tag.name != "canvas" {
            return Err(Fault::new(
                span,
                format!("draw only works on a canvas, and this is a {}", tag.name),
            ));
        }

        if tag.drawing.is_some() {
            return Err(Fault::new(
                span,
                "a canvas takes one draw block; put all of the drawing in it",
            ));
        }

        self.advance();

        Ok(Drawing {
            body: self.block()?,
            span,
        })
    }

    fn handler(&mut self) -> Outcome<Handler> {
        let span = self.span();

        self.advance();

        let event = self.identifier("an event such as click or input")?;
        let body = self.block()?;

        Ok(Handler {
            event,
            body: Rc::new(body),
            span,
        })
    }

    pub fn expression(&mut self) -> Outcome<Expr> {
        self.binary(0)
    }

    fn binary(&mut self, level: usize) -> Outcome<Expr> {
        const LEVELS: &[&[(Token, BinaryOp)]] = &[
            &[(Token::Or, BinaryOp::Or)],
            &[(Token::And, BinaryOp::And)],
            &[
                (Token::Equal, BinaryOp::Equal),
                (Token::NotEqual, BinaryOp::NotEqual),
                (Token::Less, BinaryOp::Less),
                (Token::Greater, BinaryOp::Greater),
                (Token::LessEqual, BinaryOp::LessEqual),
                (Token::GreaterEqual, BinaryOp::GreaterEqual),
            ],
            &[(Token::Plus, BinaryOp::Add), (Token::Minus, BinaryOp::Subtract)],
            &[
                (Token::Star, BinaryOp::Multiply),
                (Token::Slash, BinaryOp::Divide),
                (Token::Percent, BinaryOp::Remainder),
            ],
        ];

        let Some(operators) = LEVELS.get(level) else {
            return self.unary();
        };

        let mut left = self.binary(level + 1)?;

        loop {
            let found = operators
                .iter()
                .find(|(token, _)| token == self.peek())
                .map(|(_, operator)| *operator);

            let Some(operator) = found else {
                return Ok(left);
            };

            if operator == BinaryOp::Subtract && self.starts_line() {
                return Ok(left);
            }

            let span = self.span();
            self.advance();
            let right = self.binary(level + 1)?;

            left = Expr {
                kind: ExprKind::Binary {
                    operator,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            };
        }
    }

    fn unary(&mut self) -> Outcome<Expr> {
        let span = self.span();

        let operator = match self.peek() {
            Token::Minus => UnaryOp::Negate,
            Token::Not => UnaryOp::Not,
            _ => return self.postfix(),
        };

        self.advance();

        let operand = self.unary()?;

        Ok(Expr {
            kind: ExprKind::Unary {
                operator,
                operand: Box::new(operand),
            },
            span,
        })
    }

    fn postfix(&mut self) -> Outcome<Expr> {
        let mut expression = self.primary()?;

        loop {
            let span = self.span();

            if self.accept(&Token::Dot) {
                expression = self.member(expression, span)?;
            } else if self.check(&Token::LeftBracket) && !self.starts_line() {
                self.advance();
                let index = self.expression()?;
                self.expect(Token::RightBracket)?;

                expression = Expr {
                    kind: ExprKind::Index {
                        receiver: Box::new(expression),
                        index: Box::new(index),
                    },
                    span,
                };
            } else {
                return Ok(expression);
            }
        }
    }

    fn member(&mut self, receiver: Expr, span: Span) -> Outcome<Expr> {
        let name = self.identifier("a field or method name")?;
        let receiver = Box::new(receiver);

        let kind = if self.check(&Token::LeftParen) && !self.starts_line() {
            ExprKind::Method {
                receiver,
                name,
                arguments: self.arguments()?,
            }
        } else {
            ExprKind::Field { receiver, name }
        };

        Ok(Expr { kind, span })
    }

    fn arguments(&mut self) -> Outcome<Vec<Expr>> {
        let mut arguments = Vec::new();

        self.expect(Token::LeftParen)?;

        while !self.check(&Token::RightParen) {
            arguments.push(self.expression()?);

            if !self.accept(&Token::Comma) {
                break;
            }
        }

        self.expect(Token::RightParen)?;

        Ok(arguments)
    }

    fn primary(&mut self) -> Outcome<Expr> {
        let span = self.span();

        let kind = match self.peek().clone() {
            Token::Int(value) => {
                self.advance();
                ExprKind::Int(value)
            }
            Token::Float(value) => {
                self.advance();
                ExprKind::Float(value)
            }
            Token::True => {
                self.advance();
                ExprKind::Bool(true)
            }
            Token::False => {
                self.advance();
                ExprKind::Bool(false)
            }
            Token::None => {
                self.advance();
                ExprKind::None
            }
            Token::Text(pieces) => {
                self.advance();
                ExprKind::Text(text_parts(pieces)?)
            }
            Token::Ident(name) => {
                self.advance();
                self.name_or_call(name)?
            }
            Token::LeftParen => {
                self.advance();
                let inner = self.expression()?;
                self.expect(Token::RightParen)?;
                return Ok(inner);
            }
            Token::LeftBracket => self.list()?,
            Token::LeftBrace => self.record()?,
            _ => return Err(self.unexpected("a value")),
        };

        Ok(Expr { kind, span })
    }

    fn name_or_call(&mut self, name: String) -> Outcome<ExprKind> {
        if self.check(&Token::LeftParen) && !self.starts_line() {
            return Ok(ExprKind::Call {
                name,
                arguments: self.arguments()?,
            });
        }

        Ok(ExprKind::Name(name))
    }

    fn list(&mut self) -> Outcome<ExprKind> {
        let mut items = Vec::new();

        self.advance();

        while !self.check(&Token::RightBracket) {
            items.push(self.expression()?);

            if !self.accept(&Token::Comma) {
                break;
            }
        }

        self.expect(Token::RightBracket)?;

        Ok(ExprKind::List(items))
    }

    fn record(&mut self) -> Outcome<ExprKind> {
        let mut fields = Vec::new();

        self.advance();

        while !self.check(&Token::RightBrace) {
            let key = self.record_key()?;
            self.expect(Token::Colon)?;
            fields.push((key, self.expression()?));

            if !self.accept(&Token::Comma) {
                break;
            }
        }

        self.expect(Token::RightBrace)?;

        Ok(ExprKind::Record(fields))
    }

    fn record_key(&mut self) -> Outcome<String> {
        let span = self.span();

        match self.advance() {
            Token::Ident(name) => Ok(name),
            Token::Text(pieces) => match pieces.as_slice() {
                [Piece::Literal(name)] => Ok(name.clone()),
                _ => Err(Fault::new(span, "a record key must be a plain name")),
            },
            _ => Err(Fault::new(span, "expected a field name")),
        }
    }
}

fn assignment_target(expression: &Expr) -> Outcome<Target> {
    let mut path = Vec::new();
    let mut current = expression;

    loop {
        match &current.kind {
            ExprKind::Name(name) => {
                path.reverse();

                return Ok(Target {
                    name: name.clone(),
                    path,
                });
            }

            ExprKind::Index { receiver, index } => {
                path.push(Step::Index((**index).clone()));
                current = receiver;
            }

            ExprKind::Field { receiver, name } => {
                path.push(Step::Field(name.clone()));
                current = receiver;
            }

            _ => return Err(Fault::new(expression.span, "this cannot be assigned to")),
        }
    }
}

fn text_parts(pieces: Vec<Piece>) -> Outcome<Vec<TextPart>> {
    pieces
        .into_iter()
        .map(|piece| match piece {
            Piece::Literal(text) => Ok(TextPart::Literal(text)),
            Piece::Code { source, span } => embedded_expression(&source, span).map(TextPart::Value),
        })
        .collect()
}

fn embedded_expression(source: &str, origin: Span) -> Outcome<Expr> {
    let tokens = Lexer::starting_at(source, origin).tokenize()?;
    let mut parser = Parser::new(tokens);
    let expression = parser.expression()?;

    if !parser.check(&Token::End) {
        return Err(Fault::new(
            parser.span(),
            format!("unexpected {} inside {{ }}", describe(parser.peek())),
        ));
    }

    Ok(expression)
}
