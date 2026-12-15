use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    Any,
    None,
    Int,
    Float,
    Bool,
    Str,
    List(Box<Type>),
    Optional(Box<Type>),
    Record(String),
}

impl Type {
    pub fn list(item: Type) -> Type {
        Type::List(Box::new(item))
    }

    pub fn is_number(&self) -> bool {
        matches!(self, Type::Int | Type::Float)
    }

    pub fn accepts(&self, given: &Type) -> bool {
        match (self, given) {
            (Type::Any, _) | (_, Type::Any) => true,
            (Type::Float, Type::Int) => true,
            (Type::Optional(_), Type::None) => true,
            (Type::Optional(inner), other) => inner.accepts(other),
            (wanted, Type::Optional(inner)) => wanted.accepts(inner),
            (Type::List(wanted), Type::List(given)) => wanted.accepts(given),
            (wanted, given) => wanted == given,
        }
    }
}

impl fmt::Display for Type {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Type::Any => write!(formatter, "any"),
            Type::None => write!(formatter, "none"),
            Type::Int => write!(formatter, "int"),
            Type::Float => write!(formatter, "float"),
            Type::Bool => write!(formatter, "bool"),
            Type::Str => write!(formatter, "str"),
            Type::List(item) => write!(formatter, "list<{item}>"),
            Type::Optional(inner) => write!(formatter, "{inner} or none"),
            Type::Record(name) => write!(formatter, "{name}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub kind: Type,
}

impl Field {
    pub fn new(name: &str, kind: Type) -> Self {
        Field {
            name: name.to_string(),
            kind,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordSchema {
    pub name: String,
    pub fields: Vec<Field>,
}

impl RecordSchema {
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|field| field.name == name)
    }

    pub fn field_names(&self) -> String {
        let names: Vec<&str> = self.fields.iter().map(|field| field.name.as_str()).collect();
        names.join(", ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FunctionKind {
    Pure,
    Query,
    Action,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub name: String,
    pub kind: FunctionKind,
    pub parameters: Vec<Field>,
    pub returns: Type,
}

impl Signature {
    pub fn describe(&self) -> String {
        let parameters: Vec<String> = self
            .parameters
            .iter()
            .map(|parameter| format!("{}: {}", parameter.name, parameter.kind))
            .collect();

        format!("{}({})", self.name, parameters.join(", "))
    }
}

pub const STATE: &str = "state";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Contract {
    pub state: Option<String>,
    pub records: Vec<RecordSchema>,
    pub functions: Vec<Signature>,
}

impl Contract {
    pub fn is_empty(&self) -> bool {
        self.state.is_none() && self.functions.is_empty()
    }

    pub fn record(&self, name: &str) -> Option<&RecordSchema> {
        self.records.iter().find(|record| record.name == name)
    }

    pub fn function(&self, name: &str) -> Option<&Signature> {
        self.functions.iter().find(|function| function.name == name)
    }

    pub fn offers(&self, name: &str) -> bool {
        self.function(name).is_some() || (name == STATE && self.state.is_some())
    }

    pub fn names(&self) -> Vec<&str> {
        let state = self.state.iter().map(|_| STATE);
        let functions = self.functions.iter().map(|function| function.name.as_str());

        state.chain(functions).collect()
    }
}
