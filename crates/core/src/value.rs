use std::fmt;
use std::rc::Rc;

use crate::contract::Type;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    None,
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(Rc<str>),
    List(Rc<Vec<Value>>),
    Record(Rc<Record>),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Record {
    pub fields: Vec<(Rc<str>, Value)>,
}

impl Record {
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.fields
            .iter()
            .find(|(field, _)| &**field == name)
            .map(|(_, value)| value)
    }

    pub fn set(&mut self, name: &str, value: Value) {
        match self.fields.iter_mut().find(|(field, _)| &**field == name) {
            Some(slot) => slot.1 = value,
            None => self.fields.push((Rc::from(name), value)),
        }
    }

    pub fn entry(&mut self, name: &str) -> &mut Value {
        let position = match self.fields.iter().position(|(field, _)| &**field == name) {
            Some(position) => position,
            None => {
                self.fields.push((Rc::from(name), Value::None));
                self.fields.len() - 1
            }
        };

        &mut self.fields[position].1
    }

    pub fn names(&self) -> Vec<&str> {
        self.fields.iter().map(|(name, _)| &**name).collect()
    }
}

impl Value {
    pub fn text(text: impl AsRef<str>) -> Value {
        Value::Str(Rc::from(text.as_ref()))
    }

    pub fn list(items: Vec<Value>) -> Value {
        Value::List(Rc::new(items))
    }

    pub fn record(fields: Vec<(&str, Value)>) -> Value {
        let fields = fields
            .into_iter()
            .map(|(name, value)| (Rc::from(name), value))
            .collect();

        Value::Record(Rc::new(Record { fields }))
    }

    pub fn is_truthy(&self) -> bool {
        match self {
            Value::None => false,
            Value::Int(number) => *number != 0,
            Value::Float(number) => *number != 0.0,
            Value::Bool(flag) => *flag,
            Value::Str(text) => !text.is_empty(),
            Value::List(items) => !items.is_empty(),
            Value::Record(_) => true,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::None => "none",
            Value::Int(_) => "int",
            Value::Float(_) => "float",
            Value::Bool(_) => "bool",
            Value::Str(_) => "str",
            Value::List(_) => "list",
            Value::Record(_) => "record",
        }
    }

    pub fn as_number(&self) -> Option<f64> {
        match self {
            Value::Int(number) => Some(*number as f64),
            Value::Float(number) => Some(*number),
            _ => None,
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Value::None => write!(formatter, "none"),
            Value::Int(number) => write!(formatter, "{number}"),
            Value::Float(number) => write!(formatter, "{number}"),
            Value::Bool(flag) => write!(formatter, "{flag}"),
            Value::Str(text) => write!(formatter, "{text}"),
            Value::List(items) => {
                let items: Vec<String> = items.iter().map(Value::to_string).collect();
                write!(formatter, "[{}]", items.join(", "))
            }
            Value::Record(record) => {
                let fields: Vec<String> = record
                    .fields
                    .iter()
                    .map(|(name, value)| format!("{name}: {value}"))
                    .collect();
                write!(formatter, "{{{}}}", fields.join(", "))
            }
        }
    }
}

pub trait ToValue {
    fn to_value(&self) -> Value;
}

pub trait FromValue: Sized {
    fn from_value(value: &Value) -> Result<Self, String>;
}

pub trait Typed {
    fn value_type() -> Type;
}

fn mismatch<T>(wanted: &str, value: &Value) -> Result<T, String> {
    Err(format!("expected {wanted}, got {}", value.type_name()))
}

impl ToValue for Value {
    fn to_value(&self) -> Value {
        self.clone()
    }
}

impl FromValue for Value {
    fn from_value(value: &Value) -> Result<Self, String> {
        Ok(value.clone())
    }
}

impl Typed for Value {
    fn value_type() -> Type {
        Type::Any
    }
}

impl ToValue for () {
    fn to_value(&self) -> Value {
        Value::None
    }
}

impl Typed for () {
    fn value_type() -> Type {
        Type::None
    }
}

macro_rules! integer {
    ($($kind:ty),*) => {
        $(
            impl ToValue for $kind {
                fn to_value(&self) -> Value {
                    Value::Int(*self as i64)
                }
            }

            impl FromValue for $kind {
                fn from_value(value: &Value) -> Result<Self, String> {
                    match value {
                        Value::Int(number) => <$kind>::try_from(*number)
                            .map_err(|_| format!("{number} does not fit in {}", stringify!($kind))),
                        other => mismatch("int", other),
                    }
                }
            }

            impl Typed for $kind {
                fn value_type() -> Type {
                    Type::Int
                }
            }
        )*
    };
}

macro_rules! float {
    ($($kind:ty),*) => {
        $(
            impl ToValue for $kind {
                fn to_value(&self) -> Value {
                    Value::Float(*self as f64)
                }
            }

            impl FromValue for $kind {
                fn from_value(value: &Value) -> Result<Self, String> {
                    match value.as_number() {
                        Some(number) => Ok(number as $kind),
                        None => mismatch("a number", value),
                    }
                }
            }

            impl Typed for $kind {
                fn value_type() -> Type {
                    Type::Float
                }
            }
        )*
    };
}

integer!(i64, i32, u32, u64, usize, isize);
float!(f64, f32);

impl ToValue for bool {
    fn to_value(&self) -> Value {
        Value::Bool(*self)
    }
}

impl FromValue for bool {
    fn from_value(value: &Value) -> Result<Self, String> {
        match value {
            Value::Bool(flag) => Ok(*flag),
            other => mismatch("bool", other),
        }
    }
}

impl Typed for bool {
    fn value_type() -> Type {
        Type::Bool
    }
}

impl ToValue for String {
    fn to_value(&self) -> Value {
        Value::text(self)
    }
}

impl ToValue for &str {
    fn to_value(&self) -> Value {
        Value::text(self)
    }
}

impl FromValue for String {
    fn from_value(value: &Value) -> Result<Self, String> {
        match value {
            Value::Str(text) => Ok(text.to_string()),
            other => mismatch("str", other),
        }
    }
}

impl Typed for String {
    fn value_type() -> Type {
        Type::Str
    }
}

impl Typed for &str {
    fn value_type() -> Type {
        Type::Str
    }
}

impl<T: ToValue> ToValue for Vec<T> {
    fn to_value(&self) -> Value {
        Value::list(self.iter().map(ToValue::to_value).collect())
    }
}

impl<T: FromValue> FromValue for Vec<T> {
    fn from_value(value: &Value) -> Result<Self, String> {
        match value {
            Value::List(items) => items.iter().map(T::from_value).collect(),
            other => mismatch("list", other),
        }
    }
}

impl<T: Typed> Typed for Vec<T> {
    fn value_type() -> Type {
        Type::List(Box::new(T::value_type()))
    }
}

impl<T: ToValue> ToValue for Option<T> {
    fn to_value(&self) -> Value {
        match self {
            Some(inner) => inner.to_value(),
            None => Value::None,
        }
    }
}

impl<T: FromValue> FromValue for Option<T> {
    fn from_value(value: &Value) -> Result<Self, String> {
        match value {
            Value::None => Ok(None),
            other => T::from_value(other).map(Some),
        }
    }
}

impl<T: Typed> Typed for Option<T> {
    fn value_type() -> Type {
        Type::Optional(Box::new(T::value_type()))
    }
}
