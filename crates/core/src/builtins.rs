use std::rc::Rc;

use crate::contract::Type;
use crate::value::Value;

pub type Called = Box<dyn FnMut(&str, &[Value], bool)>;

pub struct Hooks {
    pub print: Box<dyn FnMut(&str)>,
    pub now: Box<dyn Fn() -> f64>,
    pub copy: Box<dyn FnMut(&str)>,
    pub held: Box<dyn Fn(&str) -> bool>,
    pub random: Box<dyn FnMut() -> f64>,
    pub play: Box<dyn FnMut(&str)>,
    pub called: Option<Called>,
}

const FIXED_SEED: u64 = 0x9E37_79B9_7F4A_7C15;
const FRACTION_BITS: u32 = 53;

impl Default for Hooks {
    fn default() -> Self {
        Hooks {
            print: Box::new(|line| println!("{line}")),
            now: Box::new(|| 0.0),
            copy: Box::new(|_| {}),
            held: Box::new(|_| false),
            random: dice(FIXED_SEED),
            play: Box::new(|_| {}),
            called: None,
        }
    }
}

pub fn dice(seed: u64) -> Box<dyn FnMut() -> f64> {
    let mut state = seed | 1;

    Box::new(move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;

        (state >> (u64::BITS - FRACTION_BITS)) as f64 / (1u64 << FRACTION_BITS) as f64
    })
}

pub fn key_name(key: &str) -> String {
    let mut letters = key.chars();

    match (letters.next(), letters.next()) {
        _ if key == "Space" => " ".to_string(),
        (Some(letter), None) => letter.to_lowercase().collect(),
        _ => key.to_string(),
    }
}

pub struct Builtin {
    pub name: &'static str,
    pub minimum: usize,
    pub maximum: usize,
    pub returns: fn(&[Type]) -> Type,
}

pub struct Method {
    pub receiver: &'static str,
    pub name: &'static str,
    pub arity: usize,
    pub returns: fn(&Type) -> Type,
}

const UNLIMITED: usize = usize::MAX;

#[rustfmt::skip]
pub const BUILTINS: &[Builtin] = &[
    Builtin { name: "print", minimum: 0, maximum: UNLIMITED, returns: |_| Type::None },
    Builtin { name: "len", minimum: 1, maximum: 1, returns: |_| Type::Int },
    Builtin { name: "str", minimum: 1, maximum: 1, returns: |_| Type::Str },
    Builtin { name: "int", minimum: 1, maximum: 1, returns: |_| Type::Int },
    Builtin { name: "float", minimum: 1, maximum: 1, returns: |_| Type::Float },
    Builtin { name: "push", minimum: 2, maximum: 2, returns: first_argument },
    Builtin { name: "pop", minimum: 1, maximum: 1, returns: item_of_first },
    Builtin { name: "slice", minimum: 3, maximum: 3, returns: first_argument },
    Builtin { name: "range", minimum: 1, maximum: 2, returns: |_| Type::list(Type::Int) },
    Builtin { name: "keys", minimum: 1, maximum: 1, returns: |_| Type::list(Type::Str) },
    Builtin { name: "type", minimum: 1, maximum: 1, returns: |_| Type::Str },
    Builtin { name: "abs", minimum: 1, maximum: 1, returns: first_argument },
    Builtin { name: "min", minimum: 2, maximum: 2, returns: wider_number },
    Builtin { name: "max", minimum: 2, maximum: 2, returns: wider_number },
    Builtin { name: "round", minimum: 1, maximum: 1, returns: |_| Type::Int },
    Builtin { name: "floor", minimum: 1, maximum: 1, returns: |_| Type::Int },
    Builtin { name: "now", minimum: 0, maximum: 0, returns: |_| Type::Float },
    Builtin { name: "copy", minimum: 1, maximum: 1, returns: |_| Type::None },
    Builtin { name: "query", minimum: 1, maximum: 1, returns: |_| Type::Str },
    Builtin { name: "problem", minimum: 0, maximum: 0, returns: |_| Type::Str },
    Builtin { name: "held", minimum: 1, maximum: 1, returns: |_| Type::Bool },
    Builtin { name: "random", minimum: 0, maximum: 0, returns: |_| Type::Float },
    Builtin { name: "sin", minimum: 1, maximum: 1, returns: |_| Type::Float },
    Builtin { name: "cos", minimum: 1, maximum: 1, returns: |_| Type::Float },
    Builtin { name: "sqrt", minimum: 1, maximum: 1, returns: |_| Type::Float },
    Builtin { name: "pi", minimum: 0, maximum: 0, returns: |_| Type::Float },
    Builtin { name: "play", minimum: 1, maximum: 1, returns: |_| Type::None },
    Builtin { name: "rect", minimum: 5, maximum: 5, returns: |_| Type::None },
    Builtin { name: "circle", minimum: 4, maximum: 4, returns: |_| Type::None },
    Builtin { name: "line", minimum: 5, maximum: 6, returns: |_| Type::None },
    Builtin { name: "text", minimum: 4, maximum: 5, returns: |_| Type::None },
    Builtin { name: "image", minimum: 3, maximum: 5, returns: |_| Type::None },
];

#[rustfmt::skip]
pub const METHODS: &[Method] = &[
    Method { receiver: "str", name: "upper", arity: 0, returns: |_| Type::Str },
    Method { receiver: "str", name: "lower", arity: 0, returns: |_| Type::Str },
    Method { receiver: "str", name: "trim", arity: 0, returns: |_| Type::Str },
    Method { receiver: "str", name: "contains", arity: 1, returns: |_| Type::Bool },
    Method { receiver: "str", name: "starts_with", arity: 1, returns: |_| Type::Bool },
    Method { receiver: "str", name: "ends_with", arity: 1, returns: |_| Type::Bool },
    Method { receiver: "str", name: "replace", arity: 2, returns: |_| Type::Str },
    Method { receiver: "str", name: "split", arity: 1, returns: |_| Type::list(Type::Str) },
    Method { receiver: "list", name: "join", arity: 1, returns: |_| Type::Str },
    Method { receiver: "list", name: "contains", arity: 1, returns: |_| Type::Bool },
];

fn first_argument(arguments: &[Type]) -> Type {
    arguments.first().cloned().unwrap_or(Type::Any)
}

fn item_of_first(arguments: &[Type]) -> Type {
    match arguments.first() {
        Some(Type::List(item)) => (**item).clone(),
        _ => Type::Any,
    }
}

fn wider_number(arguments: &[Type]) -> Type {
    match arguments {
        [Type::Int, Type::Int] => Type::Int,
        [left, right] if left.is_number() && right.is_number() => Type::Float,
        _ => Type::Any,
    }
}

pub fn builtin(name: &str) -> Option<&'static Builtin> {
    BUILTINS.iter().find(|builtin| builtin.name == name)
}

pub fn method(receiver: &str, name: &str) -> Option<&'static Method> {
    METHODS
        .iter()
        .find(|method| method.receiver == receiver && method.name == name)
}

pub fn method_names(receiver: &str) -> String {
    let names: Vec<&str> = METHODS
        .iter()
        .filter(|method| method.receiver == receiver)
        .map(|method| method.name)
        .collect();

    names.join(", ")
}

pub fn call(name: &str, arguments: &[Value], hooks: &mut Hooks) -> Result<Value, String> {
    match (name, arguments) {
        ("print", values) => {
            let words: Vec<String> = values.iter().map(Value::to_string).collect();
            (hooks.print)(&words.join(" "));
            Ok(Value::None)
        }
        ("now", []) => Ok(Value::Float((hooks.now)())),
        ("copy", [value]) => {
            (hooks.copy)(&value.to_string());
            Ok(Value::None)
        }
        ("held", [key]) => Ok(Value::Bool((hooks.held)(&key_name(&key.to_string())))),
        ("random", []) => Ok(Value::Float((hooks.random)())),
        ("play", [sound]) => {
            (hooks.play)(&sound.to_string());
            Ok(Value::None)
        }
        ("pi", []) => Ok(Value::Float(std::f64::consts::PI)),
        ("sin", [value]) => measured(name, value, f64::sin),
        ("cos", [value]) => measured(name, value, f64::cos),
        ("sqrt", [value]) => root(value),
        ("len", [value]) => length(value),
        ("str", [value]) => Ok(Value::text(value.to_string())),
        ("int", [value]) => to_int(value),
        ("float", [value]) => to_float(value),
        ("type", [value]) => Ok(Value::text(value.type_name())),
        ("push", [Value::List(items), item]) => {
            let mut items = (**items).clone();
            items.push(item.clone());
            Ok(Value::list(items))
        }
        ("pop", [Value::List(items)]) => items
            .last()
            .cloned()
            .ok_or_else(|| "pop() needs a list with at least one item".to_string()),
        ("slice", [value, Value::Int(start), Value::Int(end)]) => slice(value, *start, *end),
        ("range", [Value::Int(end)]) => Ok(range(0, *end)),
        ("range", [Value::Int(start), Value::Int(end)]) => Ok(range(*start, *end)),
        ("keys", [Value::Record(record)]) => {
            Ok(Value::list(record.names().into_iter().map(Value::text).collect()))
        }
        ("abs", [Value::Int(number)]) => Ok(Value::Int(number.abs())),
        ("abs", [Value::Float(number)]) => Ok(Value::Float(number.abs())),
        ("min", [left, right]) => pick(left, right, |left, right| left <= right),
        ("max", [left, right]) => pick(left, right, |left, right| left >= right),
        ("round", [value]) => rounded(value, f64::round),
        ("floor", [value]) => rounded(value, f64::floor),
        _ => Err(wrong_arguments(name, arguments)),
    }
}

fn wrong_arguments(name: &str, arguments: &[Value]) -> String {
    let given: Vec<&str> = arguments.iter().map(Value::type_name).collect();
    format!("{name}() cannot be called with ({})", given.join(", "))
}

fn length(value: &Value) -> Result<Value, String> {
    let length = match value {
        Value::Str(text) => text.chars().count(),
        Value::List(items) => items.len(),
        Value::Record(record) => record.fields.len(),
        other => return Err(format!("len() needs a str or list, got {}", other.type_name())),
    };

    Ok(Value::Int(length as i64))
}

fn to_int(value: &Value) -> Result<Value, String> {
    match value {
        Value::Int(number) => Ok(Value::Int(*number)),
        Value::Float(number) => Ok(Value::Int(*number as i64)),
        Value::Bool(flag) => Ok(Value::Int(*flag as i64)),
        Value::Str(text) => text
            .trim()
            .parse()
            .map(Value::Int)
            .map_err(|_| format!("int() cannot read \"{text}\" as a whole number")),
        other => Err(format!("int() cannot convert {}", other.type_name())),
    }
}

fn to_float(value: &Value) -> Result<Value, String> {
    match value {
        Value::Int(number) => Ok(Value::Float(*number as f64)),
        Value::Float(number) => Ok(Value::Float(*number)),
        Value::Str(text) => text
            .trim()
            .parse()
            .map(Value::Float)
            .map_err(|_| format!("float() cannot read \"{text}\" as a number")),
        other => Err(format!("float() cannot convert {}", other.type_name())),
    }
}

fn range(start: i64, end: i64) -> Value {
    Value::list((start..end).map(Value::Int).collect())
}

fn bounds(length: usize, start: i64, end: i64) -> (usize, usize) {
    let clamp = |position: i64| position.clamp(0, length as i64) as usize;
    let start = clamp(start);

    (start, clamp(end).max(start))
}

fn slice(value: &Value, start: i64, end: i64) -> Result<Value, String> {
    match value {
        Value::List(items) => {
            let (start, end) = bounds(items.len(), start, end);
            Ok(Value::list(items[start..end].to_vec()))
        }
        Value::Str(text) => {
            let characters: Vec<char> = text.chars().collect();
            let (start, end) = bounds(characters.len(), start, end);
            Ok(Value::text(characters[start..end].iter().collect::<String>()))
        }
        other => Err(format!("slice() needs a str or list, got {}", other.type_name())),
    }
}

fn pick(left: &Value, right: &Value, keep_left: fn(f64, f64) -> bool) -> Result<Value, String> {
    match (left.as_number(), right.as_number()) {
        (Some(a), Some(b)) if keep_left(a, b) => Ok(left.clone()),
        (Some(_), Some(_)) => Ok(right.clone()),
        _ => Err(format!(
            "expected two numbers, got {} and {}",
            left.type_name(),
            right.type_name()
        )),
    }
}

fn measured(name: &str, value: &Value, measure: fn(f64) -> f64) -> Result<Value, String> {
    match value.as_number() {
        Some(number) => Ok(Value::Float(measure(number))),
        None => Err(format!("{name}() needs a number, got {}", value.type_name())),
    }
}

fn root(value: &Value) -> Result<Value, String> {
    match value.as_number() {
        Some(number) if number < 0.0 => Err(format!("sqrt() cannot take the negative number {number}")),
        Some(number) => Ok(Value::Float(number.sqrt())),
        None => Err(format!("sqrt() needs a number, got {}", value.type_name())),
    }
}

fn rounded(value: &Value, rounding: fn(f64) -> f64) -> Result<Value, String> {
    match value.as_number() {
        Some(number) => Ok(Value::Int(rounding(number) as i64)),
        None => Err(format!("expected a number, got {}", value.type_name())),
    }
}

pub fn call_method(receiver: &Value, name: &str, arguments: &[Value]) -> Result<Value, String> {
    match (receiver, name, arguments) {
        (Value::Str(text), "upper", []) => Ok(Value::text(text.to_uppercase())),
        (Value::Str(text), "lower", []) => Ok(Value::text(text.to_lowercase())),
        (Value::Str(text), "trim", []) => Ok(Value::text(text.trim())),
        (Value::Str(text), "contains", [Value::Str(part)]) => Ok(Value::Bool(text.contains(&**part))),
        (Value::Str(text), "starts_with", [Value::Str(part)]) => Ok(Value::Bool(text.starts_with(&**part))),
        (Value::Str(text), "ends_with", [Value::Str(part)]) => Ok(Value::Bool(text.ends_with(&**part))),
        (Value::Str(text), "replace", [Value::Str(from), Value::Str(to)]) => {
            Ok(Value::text(text.replace(&**from, to)))
        }
        (Value::Str(text), "split", [Value::Str(separator)]) => Ok(split(text, separator)),
        (Value::List(items), "join", [Value::Str(separator)]) => {
            let words: Vec<String> = items.iter().map(Value::to_string).collect();
            Ok(Value::text(words.join(separator)))
        }
        (Value::List(items), "contains", [item]) => Ok(Value::Bool(items.contains(item))),
        _ => Err(unknown_method(receiver, name, arguments)),
    }
}

fn split(text: &Rc<str>, separator: &Rc<str>) -> Value {
    if separator.is_empty() {
        return Value::list(text.chars().map(|c| Value::text(c.to_string())).collect());
    }

    Value::list(text.split(&**separator).map(Value::text).collect())
}

fn unknown_method(receiver: &Value, name: &str, arguments: &[Value]) -> String {
    let kind = receiver.type_name();

    if method(kind, name).is_some() {
        let given: Vec<&str> = arguments.iter().map(Value::type_name).collect();
        return format!(".{name}() cannot be called with ({})", given.join(", "));
    }

    let known = method_names(kind);

    if known.is_empty() {
        return format!("{kind} has no methods, so .{name}() cannot be called on it");
    }

    format!("{kind} has no method .{name}(); it has: {known}")
}
