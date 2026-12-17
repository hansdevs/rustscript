use std::collections::HashMap;
use std::rc::Rc;

use crate::ast::{
    BinaryOp, Component, Expr, ExprKind, Function, Program, Step, Stmt, StmtKind, Target, TextPart, UnaryOp,
};
use crate::builtins::{self, Hooks};
use crate::contract::STATE;
use crate::draw::{self, Pictures};
use crate::host::FAILED;
use crate::host::Host;
use crate::source::{Fault, Outcome, Span};
use crate::value::{Record, Value};

const RECURSION_LIMIT: usize = 200;

pub type Scope = HashMap<String, Value>;

pub enum Flow {
    Next,
    Break,
    Continue,
    Return(Value),
}

pub struct Interpreter {
    globals: Scope,
    frames: Vec<Scope>,
    functions: HashMap<String, Rc<Function>>,
    components: HashMap<String, Rc<Component>>,
    host: Host,
    hooks: Hooks,
    query: Vec<(String, String)>,
    problem: String,
    failed: bool,
    canvas: Option<String>,
    pictures: Pictures,
}

enum Key {
    Index(Value),
    Field(String),
}

impl Interpreter {
    pub fn new(host: Host) -> Self {
        Interpreter {
            globals: Scope::new(),
            frames: Vec::new(),
            functions: HashMap::new(),
            components: HashMap::new(),
            host,
            hooks: Hooks::default(),
            query: Vec::new(),
            problem: String::new(),
            failed: false,
            canvas: None,
            pictures: Pictures::default(),
        }
    }

    pub fn draw(&mut self, body: &[Stmt]) -> Outcome<String> {
        let outer = self.canvas.replace(String::new());
        let outcome = self.run_handler(body, self.locals());
        let drawn = std::mem::replace(&mut self.canvas, outer).unwrap_or_default();

        outcome.map(|()| drawn)
    }

    pub fn pictures(&self) -> &[Rc<str>] {
        self.pictures.sources()
    }

    fn sketch(&mut self, name: &str, arguments: &[Value]) -> Result<Value, String> {
        let Some(canvas) = self.canvas.as_mut() else {
            return Err(format!(
                "{name}() draws on a canvas, so it only works while a draw block is running"
            ));
        };

        let shape = draw::command(name, arguments, &mut self.pictures)?;

        canvas.push_str(&shape);
        canvas.push('\n');

        Ok(Value::None)
    }

    pub fn begin_event(&mut self, forgets_problem: bool) {
        self.failed = false;

        if forgets_problem {
            self.problem.clear();
        }
    }

    pub fn failed(&self) -> bool {
        self.failed
    }

    fn refusal(&mut self, span: Span, message: String) -> Fault {
        let Some(problem) = message.strip_prefix(FAILED) else {
            return Fault::new(span, message);
        };

        self.problem = problem.to_string();
        self.failed = true;
        self.sync_state();

        Fault::new(span, problem)
    }

    pub fn set_query(&mut self, query: Vec<(String, String)>) {
        self.query = query;
    }

    fn asked(&self, arguments: &[Value]) -> Value {
        let wanted = arguments.first().map(Value::to_string).unwrap_or_default();

        let found = self
            .query
            .iter()
            .find(|(name, _)| *name == wanted)
            .map(|(_, value)| value.as_str());

        Value::text(found.unwrap_or_default())
    }

    pub fn host(&self) -> &Host {
        &self.host
    }

    pub fn set_hooks(&mut self, hooks: Hooks) {
        self.hooks = hooks;
    }

    pub fn globals(&self) -> &Scope {
        &self.globals
    }

    pub fn set_global(&mut self, name: &str, value: Value) {
        self.globals.insert(name.to_string(), value);
    }

    pub fn reset(&mut self) -> Scope {
        self.functions.clear();
        self.components.clear();
        self.frames.clear();
        std::mem::take(&mut self.globals)
    }

    pub fn run(&mut self, program: &Program) -> Outcome<()> {
        self.sync_state();

        for statement in &program.statements {
            match &statement.kind {
                StmtKind::Function(function) => {
                    self.functions.insert(function.name.clone(), function.clone());
                }
                StmtKind::Component(component) => {
                    self.components.insert(component.name.clone(), component.clone());
                }
                _ => {}
            }
        }

        for statement in &program.statements {
            if let Flow::Return(_) = self.execute(statement)? {
                return Err(Fault::new(
                    statement.span,
                    "'return' is only allowed inside a function",
                ));
            }
        }

        Ok(())
    }

    pub fn run_handler(&mut self, body: &[Stmt], scope: Scope) -> Outcome<()> {
        self.frames.push(scope);
        let outcome = self.execute_all(body);
        self.frames.pop();

        outcome.map(|_| ())
    }

    pub fn component(&self, name: &str) -> Option<Rc<Component>> {
        self.components.get(name).cloned()
    }

    pub fn push_frame(&mut self, scope: Scope) {
        self.frames.push(scope);
    }

    pub fn pop_frame(&mut self) -> Scope {
        self.frames.pop().unwrap_or_default()
    }

    pub fn locals(&self) -> Scope {
        self.frames.last().cloned().unwrap_or_default()
    }

    pub fn set_local(&mut self, name: &str, value: Value) -> Option<Value> {
        match self.frames.last_mut() {
            Some(frame) => frame.insert(name.to_string(), value),
            None => self.globals.insert(name.to_string(), value),
        }
    }

    pub fn restore_local(&mut self, name: &str, previous: Option<Value>) {
        let scope = match self.frames.last_mut() {
            Some(frame) => frame,
            None => &mut self.globals,
        };

        match previous {
            Some(value) => scope.insert(name.to_string(), value),
            None => scope.remove(name),
        };
    }

    fn sync_state(&mut self) {
        if let Some(state) = self.host.state_value() {
            self.globals.insert(STATE.to_string(), state);
        }
    }

    fn owns_state(&self) -> bool {
        self.host.contract().state.is_some()
    }

    fn execute_all(&mut self, statements: &[Stmt]) -> Outcome<Flow> {
        for statement in statements {
            match self.execute(statement)? {
                Flow::Next => {}
                interrupted => return Ok(interrupted),
            }
        }

        Ok(Flow::Next)
    }

    fn execute(&mut self, statement: &Stmt) -> Outcome<Flow> {
        match &statement.kind {
            StmtKind::Import { .. } | StmtKind::UseRust(_) | StmtKind::Page(_) | StmtKind::Component(_) => {}

            StmtKind::Function(function) => {
                self.functions.insert(function.name.clone(), function.clone());
            }

            StmtKind::Let { name, value } => {
                let value = self.evaluate(value)?;
                self.set_local(name, value);
            }

            StmtKind::Assign { target, value } => {
                let value = self.evaluate(value)?;
                self.assign(target, value, statement.span)?;
            }

            StmtKind::Expr(expression) => {
                self.evaluate(expression)?;
            }

            StmtKind::Return(value) => {
                let value = match value {
                    Some(expression) => self.evaluate(expression)?,
                    None => Value::None,
                };
                return Ok(Flow::Return(value));
            }

            StmtKind::Break => return Ok(Flow::Break),
            StmtKind::Continue => return Ok(Flow::Continue),

            StmtKind::If {
                condition,
                then_body,
                else_body,
            } => {
                let body = match self.evaluate(condition)?.is_truthy() {
                    true => then_body,
                    false => else_body,
                };
                return self.execute_all(body);
            }

            StmtKind::While { condition, body } => {
                while self.evaluate(condition)?.is_truthy() {
                    match self.execute_all(body)? {
                        Flow::Break => break,
                        Flow::Return(value) => return Ok(Flow::Return(value)),
                        Flow::Next | Flow::Continue => {}
                    }
                }
            }

            StmtKind::For {
                variable,
                iterable,
                body,
            } => {
                for item in self.items(iterable)? {
                    self.set_local(variable, item);

                    match self.execute_all(body)? {
                        Flow::Break => break,
                        Flow::Return(value) => return Ok(Flow::Return(value)),
                        Flow::Next | Flow::Continue => {}
                    }
                }
            }
        }

        Ok(Flow::Next)
    }

    pub fn items(&mut self, iterable: &Expr) -> Outcome<Vec<Value>> {
        match self.evaluate(iterable)? {
            Value::List(items) => Ok((*items).clone()),
            Value::Str(text) => Ok(text.chars().map(|c| Value::text(c.to_string())).collect()),
            other => Err(Fault::new(
                iterable.span,
                format!("'for' needs a list to loop over, got {}", other.type_name()),
            )),
        }
    }

    fn lookup(&self, name: &str) -> Option<&Value> {
        self.frames
            .last()
            .and_then(|frame| frame.get(name))
            .or_else(|| self.globals.get(name))
    }

    fn slot(&mut self, name: &str, span: Span) -> Outcome<&mut Value> {
        if name == STATE && self.owns_state() {
            return Err(Fault::new(
                span,
                "state belongs to Rust and cannot be changed here; call one of its functions",
            ));
        }

        let in_frame = self.frames.last().is_some_and(|frame| frame.contains_key(name));

        let scope = match in_frame {
            true => self.frames.last_mut().unwrap_or(&mut self.globals),
            false => &mut self.globals,
        };

        scope
            .get_mut(name)
            .ok_or_else(|| Fault::new(span, format!("'{name}' is not defined; declare it with 'let'")))
    }

    fn assign(&mut self, target: &Target, value: Value, span: Span) -> Outcome<()> {
        let mut keys = Vec::with_capacity(target.path.len());

        for step in &target.path {
            keys.push(match step {
                Step::Index(index) => Key::Index(self.evaluate(index)?),
                Step::Field(name) => Key::Field(name.clone()),
            });
        }

        let slot = self.slot(&target.name, span)?;

        store(slot, &keys, value).map_err(|message| Fault::new(span, message))
    }

    pub fn evaluate(&mut self, expression: &Expr) -> Outcome<Value> {
        let span = expression.span;
        let fail = |message: String| Fault::new(span, message);

        match &expression.kind {
            ExprKind::None => Ok(Value::None),
            ExprKind::Int(number) => Ok(Value::Int(*number)),
            ExprKind::Float(number) => Ok(Value::Float(*number)),
            ExprKind::Bool(flag) => Ok(Value::Bool(*flag)),
            ExprKind::Text(parts) => self.text(parts),

            ExprKind::Name(name) => self
                .lookup(name)
                .cloned()
                .ok_or_else(|| fail(format!("'{name}' is not defined"))),

            ExprKind::List(items) => {
                let items: Outcome<Vec<Value>> = items.iter().map(|item| self.evaluate(item)).collect();
                Ok(Value::list(items?))
            }

            ExprKind::Record(fields) => {
                let mut record = Record::default();

                for (name, value) in fields {
                    let value = self.evaluate(value)?;
                    record.set(name, value);
                }

                Ok(Value::Record(Rc::new(record)))
            }

            ExprKind::Unary { operator, operand } => {
                let operand = self.evaluate(operand)?;
                unary(*operator, operand).map_err(fail)
            }

            ExprKind::Binary {
                operator,
                left,
                right,
            } => self.binary(*operator, left, right, span),

            ExprKind::Call { name, arguments } => {
                let arguments = self.evaluate_all(arguments)?;
                self.call(name, arguments, span)
            }

            ExprKind::Method {
                receiver,
                name,
                arguments,
            } => {
                let receiver = self.evaluate(receiver)?;
                let arguments = self.evaluate_all(arguments)?;
                builtins::call_method(&receiver, name, &arguments).map_err(fail)
            }

            ExprKind::Index { receiver, index } => {
                let receiver = self.evaluate(receiver)?;
                let index = self.evaluate(index)?;
                get_index(&receiver, &index).map_err(fail)
            }

            ExprKind::Field { receiver, name } => {
                let receiver = self.evaluate(receiver)?;
                get_field(&receiver, name).map_err(fail)
            }
        }
    }

    fn evaluate_all(&mut self, expressions: &[Expr]) -> Outcome<Vec<Value>> {
        expressions
            .iter()
            .map(|expression| self.evaluate(expression))
            .collect()
    }

    fn text(&mut self, parts: &[TextPart]) -> Outcome<Value> {
        let mut text = String::new();

        for part in parts {
            match part {
                TextPart::Literal(literal) => text.push_str(literal),
                TextPart::Value(expression) => {
                    let value = self.evaluate(expression)?;
                    text.push_str(&value.to_string());
                }
            }
        }

        Ok(Value::text(text))
    }

    fn binary(&mut self, operator: BinaryOp, left: &Expr, right: &Expr, span: Span) -> Outcome<Value> {
        let left = self.evaluate(left)?;

        match operator {
            BinaryOp::And if !left.is_truthy() => return Ok(Value::Bool(false)),
            BinaryOp::Or if left.is_truthy() => return Ok(Value::Bool(true)),
            _ => {}
        }

        let right = self.evaluate(right)?;

        binary(operator, &left, &right).map_err(|message| Fault::new(span, message))
    }

    pub fn call(&mut self, name: &str, arguments: Vec<Value>, span: Span) -> Outcome<Value> {
        if let Some(function) = self.functions.get(name).cloned() {
            return self.call_function(&function, arguments, span);
        }

        if let Some(outcome) = self.host.call(name, &arguments) {
            let called = match outcome {
                Ok(called) => called,
                Err(message) => {
                    if let Some(report) = self.hooks.called.as_mut() {
                        report(name, &arguments, false);
                    }

                    return Err(self.refusal(span, message));
                }
            };

            if called.changed_state {
                self.sync_state();

                if let Some(report) = self.hooks.called.as_mut() {
                    report(name, &arguments, true);
                }
            }

            return Ok(called.value);
        }

        if builtins::builtin(name).is_none() {
            return Err(Fault::new(span, format!("there is no function named '{name}'")));
        }

        if name == "query" {
            return Ok(self.asked(&arguments));
        }

        if name == "problem" {
            return Ok(Value::text(&self.problem));
        }

        if draw::is_shape(name) {
            return self
                .sketch(name, &arguments)
                .map_err(|message| Fault::new(span, message));
        }

        builtins::call(name, &arguments, &mut self.hooks).map_err(|message| Fault::new(span, message))
    }

    fn call_function(&mut self, function: &Function, arguments: Vec<Value>, span: Span) -> Outcome<Value> {
        if arguments.len() != function.parameters.len() {
            return Err(Fault::new(
                span,
                format!(
                    "{}() takes {} argument{}, got {}",
                    function.name,
                    function.parameters.len(),
                    if function.parameters.len() == 1 { "" } else { "s" },
                    arguments.len()
                ),
            ));
        }

        if self.frames.len() >= RECURSION_LIMIT {
            return Err(Fault::new(
                span,
                format!("{}() called itself too many times", function.name),
            ));
        }

        let frame: Scope = function.parameters.iter().cloned().zip(arguments).collect();

        self.frames.push(frame);
        let outcome = self.execute_all(&function.body);
        self.frames.pop();

        match outcome? {
            Flow::Return(value) => Ok(value),
            _ => Ok(Value::None),
        }
    }
}

fn unary(operator: UnaryOp, operand: Value) -> Result<Value, String> {
    match (operator, operand) {
        (UnaryOp::Not, operand) => Ok(Value::Bool(!operand.is_truthy())),
        (UnaryOp::Negate, Value::Int(number)) => Ok(Value::Int(-number)),
        (UnaryOp::Negate, Value::Float(number)) => Ok(Value::Float(-number)),
        (UnaryOp::Negate, other) => Err(format!("cannot negate {}", other.type_name())),
    }
}

fn binary(operator: BinaryOp, left: &Value, right: &Value) -> Result<Value, String> {
    match operator {
        BinaryOp::Equal => Ok(Value::Bool(equal(left, right))),
        BinaryOp::NotEqual => Ok(Value::Bool(!equal(left, right))),
        BinaryOp::And | BinaryOp::Or => Ok(Value::Bool(right.is_truthy())),

        BinaryOp::Less | BinaryOp::Greater | BinaryOp::LessEqual | BinaryOp::GreaterEqual => {
            compare(operator, left, right)
        }

        BinaryOp::Add => add(left, right),

        BinaryOp::Subtract | BinaryOp::Multiply | BinaryOp::Divide | BinaryOp::Remainder => {
            arithmetic(operator, left, right)
        }
    }
}

fn equal(left: &Value, right: &Value) -> bool {
    match (left.as_number(), right.as_number()) {
        (Some(left), Some(right)) => left == right,
        _ => left == right,
    }
}

fn compare(operator: BinaryOp, left: &Value, right: &Value) -> Result<Value, String> {
    let ordering = match (left, right) {
        (Value::Str(left), Value::Str(right)) => left.partial_cmp(right),
        _ => match (left.as_number(), right.as_number()) {
            (Some(left), Some(right)) => left.partial_cmp(&right),
            _ => None,
        },
    };

    let Some(ordering) = ordering else {
        return Err(mismatched(operator, left, right));
    };

    let holds = match operator {
        BinaryOp::Less => ordering.is_lt(),
        BinaryOp::Greater => ordering.is_gt(),
        BinaryOp::LessEqual => ordering.is_le(),
        _ => ordering.is_ge(),
    };

    Ok(Value::Bool(holds))
}

fn mismatched(operator: BinaryOp, left: &Value, right: &Value) -> String {
    format!(
        "'{}' does not work between {} and {}",
        operator.symbol(),
        left.type_name(),
        right.type_name()
    )
}

fn add(left: &Value, right: &Value) -> Result<Value, String> {
    match (left, right) {
        (Value::Str(_), _) | (_, Value::Str(_)) => Ok(Value::text(format!("{left}{right}"))),
        (Value::List(left), Value::List(right)) => {
            let mut items = (**left).clone();
            items.extend(right.iter().cloned());
            Ok(Value::list(items))
        }
        _ => arithmetic(BinaryOp::Add, left, right),
    }
}

fn arithmetic(operator: BinaryOp, left: &Value, right: &Value) -> Result<Value, String> {
    match (left, right) {
        (Value::Int(left), Value::Int(right)) => whole(operator, *left, *right),
        (Value::Str(text), Value::Int(count)) if operator == BinaryOp::Multiply => {
            Ok(Value::text(text.repeat((*count).max(0) as usize)))
        }
        _ => match (left.as_number(), right.as_number()) {
            (Some(left), Some(right)) => Ok(Value::Float(fractional(operator, left, right))),
            _ => Err(mismatched(operator, left, right)),
        },
    }
}

fn whole(operator: BinaryOp, left: i64, right: i64) -> Result<Value, String> {
    let divides = matches!(operator, BinaryOp::Divide | BinaryOp::Remainder);

    if divides && right == 0 {
        return Err("cannot divide by zero".to_string());
    }

    let result = match operator {
        BinaryOp::Add => left.checked_add(right),
        BinaryOp::Subtract => left.checked_sub(right),
        BinaryOp::Multiply => left.checked_mul(right),
        BinaryOp::Divide => left.checked_div(right),
        _ => left.checked_rem(right),
    };

    result
        .map(Value::Int)
        .ok_or_else(|| "the result is too large for an int".to_string())
}

fn fractional(operator: BinaryOp, left: f64, right: f64) -> f64 {
    match operator {
        BinaryOp::Add => left + right,
        BinaryOp::Subtract => left - right,
        BinaryOp::Multiply => left * right,
        BinaryOp::Divide => left / right,
        _ => left % right,
    }
}

fn position(index: i64, length: usize) -> Result<usize, String> {
    let resolved = if index < 0 { index + length as i64 } else { index };

    if resolved < 0 || resolved >= length as i64 {
        return Err(format!("index {index} is out of range for length {length}"));
    }

    Ok(resolved as usize)
}

fn get_index(receiver: &Value, index: &Value) -> Result<Value, String> {
    match (receiver, index) {
        (Value::List(items), Value::Int(index)) => {
            let position = position(*index, items.len())?;
            Ok(items[position].clone())
        }
        (Value::Str(text), Value::Int(index)) => {
            let characters: Vec<char> = text.chars().collect();
            let position = position(*index, characters.len())?;
            Ok(Value::text(characters[position].to_string()))
        }
        (Value::Record(_), Value::Str(name)) => get_field(receiver, name),
        _ => Err(format!(
            "{} cannot be indexed with {}",
            receiver.type_name(),
            index.type_name()
        )),
    }
}

fn store(slot: &mut Value, keys: &[Key], value: Value) -> Result<(), String> {
    match keys.split_first() {
        Some((key, deeper)) => store(member(slot, key, deeper.is_empty())?, deeper, value),
        None => {
            *slot = value;
            Ok(())
        }
    }
}

fn member<'a>(slot: &'a mut Value, key: &Key, is_last: bool) -> Result<&'a mut Value, String> {
    match (slot, key) {
        (Value::List(items), Key::Index(Value::Int(index))) => {
            let position = position(*index, items.len())?;
            Ok(&mut Rc::make_mut(items)[position])
        }
        (Value::Record(record), Key::Index(Value::Str(name))) => field(Rc::make_mut(record), name, is_last),
        (Value::Record(record), Key::Field(name)) => field(Rc::make_mut(record), name, is_last),
        (slot, Key::Index(index)) => Err(format!(
            "{} cannot be indexed with {}",
            slot.type_name(),
            index.type_name()
        )),
        (slot, Key::Field(_)) => Err(format!("{} has no fields to set", slot.type_name())),
    }
}

fn field<'a>(record: &'a mut Record, name: &str, may_add: bool) -> Result<&'a mut Value, String> {
    if may_add || record.get(name).is_some() {
        return Ok(record.entry(name));
    }

    Err(format!(
        "there is no field '{name}' here; the fields are: {}",
        record.names().join(", ")
    ))
}

fn get_field(receiver: &Value, name: &str) -> Result<Value, String> {
    match (receiver, name) {
        (Value::Record(record), name) => record.get(name).cloned().ok_or_else(|| {
            format!(
                "there is no field '{name}' here; the fields are: {}",
                record.names().join(", ")
            )
        }),
        (Value::List(items), "length") => Ok(Value::Int(items.len() as i64)),
        (Value::Str(text), "length") => Ok(Value::Int(text.chars().count() as i64)),
        (other, name) => Err(format!("{} has no field '{name}'", other.type_name())),
    }
}
