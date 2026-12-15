use std::collections::{HashMap, HashSet};

use crate::address::parameters;
use crate::ast::{
    BinaryOp, Element, Expr, ExprKind, Function, Handler, Page, Program, Stmt, StmtKind, StyleProp, Tag,
    Target, TextPart, UnaryOp,
};
use crate::builtins;
use crate::contract::{Contract, Field, RecordSchema, STATE, Signature, Type};
use crate::source::{Diagnostic, Fault, Span};
use crate::style;

const EVENT: &str = "event";

type Types = HashMap<String, Type>;

pub fn check(program: &Program, contract: Option<&Contract>) -> Vec<Diagnostic> {
    let mut checker = Checker {
        contract,
        functions: HashMap::new(),
        imported: HashSet::new(),
        reassigned: HashSet::new(),
        globals: Types::new(),
        locals: Vec::new(),
        loops: 0,
        may_return: false,
        faults: Vec::new(),
    };

    checker.program(program);

    let mut diagnostics: Vec<Diagnostic> = checker
        .faults
        .iter()
        .map(|fault| program.sources.diagnostic(fault))
        .collect();

    diagnostics.sort_by(|a, b| (&a.file, a.line, a.column).cmp(&(&b.file, b.line, b.column)));
    diagnostics.dedup();
    diagnostics
}

struct Checker<'a> {
    contract: Option<&'a Contract>,
    functions: HashMap<String, usize>,
    imported: HashSet<String>,
    reassigned: HashSet<String>,
    globals: Types,
    locals: Vec<Types>,
    loops: usize,
    may_return: bool,
    faults: Vec<Fault>,
}

fn event_schema() -> RecordSchema {
    RecordSchema {
        name: EVENT.to_string(),
        fields: vec![
            Field::new("value", Type::Str),
            Field::new("key", Type::Str),
            Field::new("checked", Type::Bool),
        ],
    }
}

fn is_open(kind: &Type) -> bool {
    matches!(kind, Type::Any | Type::Optional(_))
}

fn wider(left: &Type, right: &Type) -> Type {
    match (left, right) {
        (Type::Int, Type::Int) => Type::Int,
        _ => Type::Float,
    }
}

fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

impl Checker<'_> {
    fn fault(&mut self, span: Span, message: impl Into<String>) {
        self.faults.push(Fault::new(span, message));
    }

    fn program(&mut self, program: &Program) {
        self.collect(program);

        for statement in &program.statements {
            match &statement.kind {
                StmtKind::Function(_) | StmtKind::Page(_) => {}
                _ => self.statement(statement),
            }
        }

        for statement in &program.statements {
            if let StmtKind::Function(function) = &statement.kind {
                self.function(function);
            }
        }

        let pages = program
            .statements
            .iter()
            .filter_map(|statement| match &statement.kind {
                StmtKind::Page(page) => Some((page, statement.span)),
                _ => None,
            });

        let mut claimed: Vec<Option<&str>> = Vec::new();

        for (page, span) in pages {
            let path = page.path.as_deref();

            match path {
                Some(path) if claimed.contains(&Some(path)) => {
                    self.fault(span, format!("two pages have the address '{path}'"));
                }
                None if claimed.contains(&None) => {
                    self.fault(
                        span,
                        "only one page can go without an address; give the others one, like page \"/about\"",
                    );
                }
                _ => {}
            }

            claimed.push(path);
            self.page(page);
        }
    }

    fn collect(&mut self, program: &Program) {
        for statement in &program.statements {
            if let StmtKind::Function(function) = &statement.kind {
                self.declare_function(function, statement.span);
            }
        }

        for name in program.rust_names() {
            self.import(&name.text, name.span);
        }

        collect_assignments(&program.statements, &mut self.reassigned);
    }

    fn declare_function(&mut self, function: &Function, span: Span) {
        let arity = function.parameters.len();

        if self.functions.insert(function.name.clone(), arity).is_some() {
            self.fault(span, format!("{}() is defined more than once", function.name));
        }
    }

    fn import(&mut self, name: &str, span: Span) {
        self.imported.insert(name.to_string());

        let Some(contract) = self.contract else {
            return;
        };

        if contract.offers(name) {
            return;
        }

        let offered = contract.names();

        let message = match offered.is_empty() {
            true => format!("this page asks Rust for '{name}', but no Rust is attached to it"),
            false => format!("Rust does not offer '{name}'; it offers: {}", offered.join(", ")),
        };

        self.fault(span, message);
    }

    fn schema(&self, name: &str) -> Option<RecordSchema> {
        if name == EVENT {
            return Some(event_schema());
        }

        self.contract?.record(name).cloned()
    }

    fn signature(&self, name: &str) -> Option<&Signature> {
        self.contract?.function(name)
    }

    fn state_type(&self) -> Type {
        match self.contract.and_then(|contract| contract.state.clone()) {
            Some(record) => Type::Record(record),
            None => Type::Any,
        }
    }

    fn declare(&mut self, name: &str, kind: Type) {
        let kind = match self.reassigned.contains(name) {
            true => Type::Any,
            false => kind,
        };

        match self.locals.last_mut() {
            Some(locals) => locals.insert(name.to_string(), kind),
            None => self.globals.insert(name.to_string(), kind),
        };
    }

    fn variable(&self, name: &str) -> Option<Type> {
        self.locals
            .last()
            .and_then(|locals| locals.get(name))
            .or_else(|| self.globals.get(name))
            .cloned()
    }

    fn function(&mut self, function: &Function) {
        let parameters = function
            .parameters
            .iter()
            .map(|parameter| (parameter.clone(), Type::Any))
            .collect();

        self.enter(parameters, |checker| checker.statements(&function.body));
    }

    fn enter(&mut self, locals: Types, body: impl FnOnce(&mut Self)) {
        let loops = std::mem::replace(&mut self.loops, 0);
        let may_return = std::mem::replace(&mut self.may_return, true);

        self.locals.push(locals);
        body(self);
        self.locals.pop();

        self.loops = loops;
        self.may_return = may_return;
    }

    fn statements(&mut self, statements: &[Stmt]) {
        for statement in statements {
            self.statement(statement);
        }
    }

    fn statement(&mut self, statement: &Stmt) {
        let span = statement.span;

        match &statement.kind {
            StmtKind::Import(_) => {}

            StmtKind::UseRust(_) => {
                if !self.locals.is_empty() {
                    self.fault(span, "'use rust' belongs at the top of the file");
                }
            }

            StmtKind::Page(_) => self.fault(span, "a page block belongs at the top of the file"),

            StmtKind::Function(function) => self.fault(
                span,
                format!(
                    "{}() must be declared at the top of the file, not inside a block",
                    function.name
                ),
            ),

            StmtKind::Let { name, value } => {
                let kind = self.infer(value);

                if self.imported.contains(name) {
                    self.fault(
                        span,
                        format!("'{name}' already comes from Rust; pick another name"),
                    );
                }

                self.declare(name, kind);
            }

            StmtKind::Assign { target, value } => {
                self.infer(value);
                self.target(target, span);
            }

            StmtKind::Expr(expression) => {
                self.infer(expression);
            }

            StmtKind::Return(value) => {
                if let Some(value) = value {
                    self.infer(value);
                }

                if !self.may_return {
                    self.fault(span, "'return' is only allowed inside a function");
                }
            }

            StmtKind::Break | StmtKind::Continue => {
                if self.loops == 0 {
                    self.fault(span, "'break' and 'continue' are only allowed inside a loop");
                }
            }

            StmtKind::If {
                condition,
                then_body,
                else_body,
            } => {
                self.infer(condition);
                self.statements(then_body);
                self.statements(else_body);
            }

            StmtKind::While { condition, body } => {
                self.infer(condition);
                self.looped(body);
            }

            StmtKind::For {
                variable,
                iterable,
                body,
            } => {
                let item = self.item_type(iterable);
                self.declare(variable, item);
                self.looped(body);
            }
        }
    }

    fn looped(&mut self, body: &[Stmt]) {
        self.loops += 1;
        self.statements(body);
        self.loops -= 1;
    }

    fn target(&mut self, target: &Target, span: Span) {
        let root = target.root();

        if let Target::Index { index, .. } = target {
            self.infer(index);
        }

        if self.variable(root).is_some() {
            return;
        }

        if root == STATE && self.imported.contains(STATE) {
            self.fault(
                span,
                "state belongs to Rust and cannot be changed here; call one of its functions",
            );
        } else if self.imported.contains(root) || self.functions.contains_key(root) {
            self.fault(span, format!("'{root}' is a function and cannot be assigned to"));
        } else {
            self.fault(span, format!("'{root}' is not defined; declare it with 'let'"));
        }
    }

    fn item_type(&mut self, iterable: &Expr) -> Type {
        match self.infer(iterable) {
            Type::List(item) => *item,
            Type::Str => Type::Str,
            kind if is_open(&kind) => Type::Any,
            kind => {
                self.fault(
                    iterable.span,
                    format!("'for' needs a list to loop over, got {kind}"),
                );
                Type::Any
            }
        }
    }

    fn page(&mut self, page: &Page) {
        self.locals.push(Types::new());

        for name in page.path.as_deref().map(parameters).unwrap_or_default() {
            self.declare(name, Type::Str);
        }

        if let Some(title) = &page.title {
            self.infer(title);
        }

        self.styles(&page.styles);
        self.elements(&page.children);

        self.locals.pop();
    }

    fn elements(&mut self, elements: &[Element]) {
        for element in elements {
            self.element(element);
        }
    }

    fn element(&mut self, element: &Element) {
        match element {
            Element::Tag(tag) => self.tag(tag),

            Element::If {
                condition,
                then_body,
                else_body,
            } => {
                self.infer(condition);
                self.elements(then_body);
                self.elements(else_body);
            }

            Element::For {
                variable,
                iterable,
                body,
            } => {
                let item = self.item_type(iterable);
                let outer = self
                    .locals
                    .last()
                    .and_then(|locals| locals.get(variable))
                    .cloned();

                self.declare(variable, item);
                self.elements(body);

                if let Some(locals) = self.locals.last_mut() {
                    match outer {
                        Some(kind) => locals.insert(variable.clone(), kind),
                        None => locals.remove(variable),
                    };
                }
            }
        }
    }

    fn tag(&mut self, tag: &Tag) {
        if let Some(text) = &tag.text {
            self.infer(text);
        }

        for attribute in &tag.attributes {
            self.infer(&attribute.value);
        }

        self.styles(&tag.styles);

        for handler in &tag.handlers {
            self.handler(handler);
        }

        self.elements(&tag.children);
    }

    fn styles(&mut self, styles: &[StyleProp]) {
        for property in styles {
            match &property.value {
                Some(value) => {
                    self.infer(value);
                }
                None if style::is_flag(&property.name) => {}
                None => self.fault(
                    property.span,
                    format!(
                        "'{}' needs a value, like {}: \"...\"; the flags without a value are: {}",
                        property.name,
                        property.name,
                        style::flag_names().join(", ")
                    ),
                ),
            }
        }
    }

    fn handler(&mut self, handler: &Handler) {
        let mut locals = self.locals.last().cloned().unwrap_or_default();
        locals.insert(EVENT.to_string(), Type::Record(EVENT.to_string()));

        self.enter(locals, |checker| checker.statements(&handler.body));
    }

    fn infer(&mut self, expression: &Expr) -> Type {
        let span = expression.span;

        match &expression.kind {
            ExprKind::None => Type::Any,
            ExprKind::Int(_) => Type::Int,
            ExprKind::Float(_) => Type::Float,
            ExprKind::Bool(_) => Type::Bool,

            ExprKind::Text(parts) => {
                for part in parts {
                    if let TextPart::Value(value) = part {
                        self.infer(value);
                    }
                }
                Type::Str
            }

            ExprKind::Name(name) => self.name(name, span),

            ExprKind::List(items) => {
                let kinds: Vec<Type> = items.iter().map(|item| self.infer(item)).collect();

                match kinds.split_first() {
                    Some((first, rest)) if rest.iter().all(|kind| kind == first) => Type::list(first.clone()),
                    _ => Type::list(Type::Any),
                }
            }

            ExprKind::Record(fields) => {
                for (_, value) in fields {
                    self.infer(value);
                }
                Type::Any
            }

            ExprKind::Unary { operator, operand } => {
                let operand = self.infer(operand);
                self.unary(*operator, operand, span)
            }

            ExprKind::Binary {
                operator,
                left,
                right,
            } => {
                let left = self.infer(left);
                let right = self.infer(right);
                self.binary(*operator, &left, &right, span)
            }

            ExprKind::Call { name, arguments } => {
                let arguments: Vec<Type> = arguments.iter().map(|argument| self.infer(argument)).collect();
                self.call(name, &arguments, span)
            }

            ExprKind::Method {
                receiver,
                name,
                arguments,
            } => {
                let receiver = self.infer(receiver);
                let count = arguments.iter().map(|argument| self.infer(argument)).count();
                self.method(&receiver, name, count, span)
            }

            ExprKind::Index { receiver, index } => {
                let receiver = self.infer(receiver);
                self.infer(index);

                match receiver {
                    Type::List(item) => *item,
                    Type::Str => Type::Str,
                    _ => Type::Any,
                }
            }

            ExprKind::Field { receiver, name } => {
                let receiver = self.infer(receiver);
                self.field(&receiver, name, span)
            }
        }
    }

    fn name(&mut self, name: &str, span: Span) -> Type {
        if let Some(kind) = self.variable(name) {
            return kind;
        }

        if name == STATE && self.imported.contains(STATE) {
            return self.state_type();
        }

        let message = if self.imported.contains(name) || self.functions.contains_key(name) {
            format!("'{name}' is a function; call it as {name}(...)")
        } else if self.contract.is_some_and(|contract| contract.offers(name)) {
            format!("'{name}' comes from Rust; add it to 'use rust {{ ... }}' at the top")
        } else {
            format!("'{name}' is not defined")
        };

        self.fault(span, message);

        Type::Any
    }

    fn unary(&mut self, operator: UnaryOp, operand: Type, span: Span) -> Type {
        match operator {
            UnaryOp::Not => Type::Bool,
            UnaryOp::Negate if operand.is_number() || is_open(&operand) => operand,
            UnaryOp::Negate => {
                self.fault(span, format!("cannot negate {operand}"));
                Type::Any
            }
        }
    }

    fn binary(&mut self, operator: BinaryOp, left: &Type, right: &Type, span: Span) -> Type {
        let open = is_open(left) || is_open(right);
        let numbers = left.is_number() && right.is_number();
        let text = *left == Type::Str || *right == Type::Str;

        let result = match operator {
            BinaryOp::Equal | BinaryOp::NotEqual | BinaryOp::And | BinaryOp::Or => Some(Type::Bool),

            BinaryOp::Less | BinaryOp::Greater | BinaryOp::LessEqual | BinaryOp::GreaterEqual => {
                let comparable = open || numbers || (*left == Type::Str && *right == Type::Str);
                comparable.then_some(Type::Bool)
            }

            BinaryOp::Add if text => Some(Type::Str),
            BinaryOp::Add if matches!((left, right), (Type::List(_), Type::List(_))) => Some(left.clone()),
            BinaryOp::Multiply if (left, right) == (&Type::Str, &Type::Int) => Some(Type::Str),

            _ if numbers => Some(wider(left, right)),
            _ if open => Some(Type::Any),
            _ => None,
        };

        result.unwrap_or_else(|| {
            self.fault(
                span,
                format!("'{}' does not work between {left} and {right}", operator.symbol()),
            );
            Type::Any
        })
    }

    fn call(&mut self, name: &str, arguments: &[Type], span: Span) -> Type {
        if let Some(arity) = self.functions.get(name).copied() {
            self.arity(name, arity, arity, arguments.len(), span);
            return Type::Any;
        }

        if let Some(signature) = self.signature(name).cloned() {
            return self.rust_call(&signature, arguments, span);
        }

        if self.imported.contains(name) {
            return Type::Any;
        }

        if let Some(builtin) = builtins::builtin(name) {
            self.arity(name, builtin.minimum, builtin.maximum, arguments.len(), span);
            return (builtin.returns)(arguments);
        }

        self.fault(span, format!("there is no function named '{name}'"));

        Type::Any
    }

    fn arity(&mut self, name: &str, minimum: usize, maximum: usize, given: usize, span: Span) {
        if (minimum..=maximum).contains(&given) {
            return;
        }

        let wanted = match (minimum, maximum) {
            (minimum, maximum) if minimum == maximum => format!("{minimum} argument{}", plural(minimum)),
            (minimum, usize::MAX) => format!("at least {minimum} argument{}", plural(minimum)),
            (minimum, maximum) => format!("{minimum} to {maximum} arguments"),
        };

        self.fault(span, format!("{name}() takes {wanted}, got {given}"));
    }

    fn rust_call(&mut self, signature: &Signature, arguments: &[Type], span: Span) -> Type {
        let name = &signature.name;
        let rust = signature.describe();

        if !self.imported.contains(name) {
            self.fault(
                span,
                format!("{name}() comes from Rust; add it to 'use rust {{ ... }}' at the top"),
            );
        }

        if arguments.len() != signature.parameters.len() {
            self.fault(
                span,
                format!(
                    "{name}() is called with {} argument{}, but the Rust function is {rust}",
                    arguments.len(),
                    plural(arguments.len()),
                ),
            );
            return signature.returns.clone();
        }

        for (parameter, given) in signature.parameters.iter().zip(arguments) {
            if !parameter.kind.accepts(given) {
                self.fault(
                    span,
                    format!(
                        "{name}() is given {given} for '{}', but the Rust function is {rust}",
                        parameter.name
                    ),
                );
            }
        }

        signature.returns.clone()
    }

    fn method(&mut self, receiver: &Type, name: &str, given: usize, span: Span) -> Type {
        let kind = match receiver {
            Type::Str => "str",
            Type::List(_) => "list",
            kind if is_open(kind) => return Type::Any,
            kind => {
                self.fault(
                    span,
                    format!("{kind} has no methods, so .{name}() cannot be called on it"),
                );
                return Type::Any;
            }
        };

        let Some(method) = builtins::method(kind, name) else {
            self.fault(
                span,
                format!(
                    "{kind} has no method .{name}(); it has: {}",
                    builtins::method_names(kind)
                ),
            );
            return Type::Any;
        };

        if given != method.arity {
            self.fault(
                span,
                format!(
                    ".{name}() takes {} argument{}, got {given}",
                    method.arity,
                    plural(method.arity)
                ),
            );
        }

        (method.returns)(receiver)
    }

    fn field(&mut self, receiver: &Type, name: &str, span: Span) -> Type {
        let record = match receiver {
            Type::Record(record) => record,
            Type::Optional(inner) => return self.field(inner, name, span),
            Type::List(_) | Type::Str if name == "length" => return Type::Int,
            Type::Any => return Type::Any,
            kind => {
                self.fault(span, format!("{kind} has no field '{name}'"));
                return Type::Any;
            }
        };

        let Some(schema) = self.schema(record) else {
            return Type::Any;
        };

        match schema.field(name) {
            Some(field) => field.kind.clone(),
            None => {
                self.fault(
                    span,
                    format!(
                        "{record} has no field '{name}'; its fields are: {}",
                        schema.field_names()
                    ),
                );
                Type::Any
            }
        }
    }
}

fn collect_assignments(statements: &[Stmt], names: &mut HashSet<String>) {
    for statement in statements {
        match &statement.kind {
            StmtKind::Assign { target, .. } => {
                names.insert(target.root().to_string());
            }
            StmtKind::Function(function) => collect_assignments(&function.body, names),
            StmtKind::If {
                then_body, else_body, ..
            } => {
                collect_assignments(then_body, names);
                collect_assignments(else_body, names);
            }
            StmtKind::While { body, .. } | StmtKind::For { body, .. } => collect_assignments(body, names),
            StmtKind::Page(page) => collect_in_elements(&page.children, names),
            _ => {}
        }
    }
}

fn collect_in_elements(elements: &[Element], names: &mut HashSet<String>) {
    for element in elements {
        match element {
            Element::Tag(tag) => {
                for handler in &tag.handlers {
                    collect_assignments(&handler.body, names);
                }
                collect_in_elements(&tag.children, names);
            }
            Element::If {
                then_body, else_body, ..
            } => {
                collect_in_elements(then_body, names);
                collect_in_elements(else_body, names);
            }
            Element::For { body, .. } => collect_in_elements(body, names),
        }
    }
}
