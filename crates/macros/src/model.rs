use std::collections::HashSet;

use proc_macro2::Span;
use rustscript_core::{Contract, Field, FunctionKind, RecordSchema, Signature, Type};
use syn::spanned::Spanned;
use syn::{
    Error, Fields, FnArg, GenericArgument, Ident, Item, ItemFn, ItemMod, ItemStruct, Pat, PathArguments,
    ReturnType, Visibility,
};

pub struct Model {
    pub records: Vec<Record>,
    pub functions: Vec<Function>,
    pub state: Option<Ident>,
}

pub struct Record {
    pub name: Ident,
    pub fields: Vec<RecordField>,
    pub fully_public: bool,
}

pub struct RecordField {
    pub name: Ident,
    pub kind: Type,
}

pub struct Function {
    pub name: Ident,
    pub kind: FunctionKind,
    pub parameters: Vec<Parameter>,
    pub returns: Type,
    pub fails: bool,
}

pub struct Parameter {
    pub name: String,
    pub declared: syn::Type,
    pub kind: Type,
    pub borrowed: bool,
}

const START: &str = "start";

fn is_public(visibility: &Visibility) -> bool {
    matches!(visibility, Visibility::Public(_))
}

fn last_segment(kind: &syn::Type) -> Option<&syn::PathSegment> {
    match kind {
        syn::Type::Path(path) if path.qself.is_none() => path.path.segments.last(),
        _ => None,
    }
}

fn generic_argument(segment: &syn::PathSegment) -> Option<&syn::Type> {
    let PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return None;
    };

    arguments.args.iter().find_map(|argument| match argument {
        GenericArgument::Type(kind) => Some(kind),
        _ => None,
    })
}

fn fallible(kind: &syn::Type) -> Option<&syn::Type> {
    let segment = last_segment(kind).filter(|segment| segment.ident == "Result")?;

    generic_argument(segment)
}

fn is_str_reference(kind: &syn::Type) -> bool {
    match kind {
        syn::Type::Reference(reference) => {
            last_segment(&reference.elem).is_some_and(|segment| segment.ident == "str")
        }
        _ => false,
    }
}

fn crossing_type(kind: &syn::Type, records: &HashSet<String>) -> Result<Type, Error> {
    let unsupported = || {
        Error::new(
            kind.span(),
            "this type cannot cross to the page; use i64, f64, bool, String, Vec<T>, Option<T> or a pub struct from this module",
        )
    };

    if is_str_reference(kind) {
        return Ok(Type::Str);
    }

    if matches!(kind, syn::Type::Tuple(tuple) if tuple.elems.is_empty()) {
        return Ok(Type::None);
    }

    let segment = last_segment(kind).ok_or_else(unsupported)?;
    let name = segment.ident.to_string();

    let inner = || {
        generic_argument(segment)
            .ok_or_else(unsupported)
            .and_then(|inner| crossing_type(inner, records))
    };

    match name.as_str() {
        "i64" | "i32" | "u32" | "u64" | "usize" | "isize" => Ok(Type::Int),
        "f64" | "f32" => Ok(Type::Float),
        "bool" => Ok(Type::Bool),
        "String" => Ok(Type::Str),
        "Value" => Ok(Type::Any),
        "Vec" => Ok(Type::list(inner()?)),
        "Option" => Ok(Type::Optional(Box::new(inner()?))),
        record if records.contains(record) => Ok(Type::Record(name)),
        _ => Err(unsupported()),
    }
}

fn state_reference(kind: &syn::Type, state: Option<&Ident>) -> Option<FunctionKind> {
    let syn::Type::Reference(reference) = kind else {
        return None;
    };

    let names_state = last_segment(&reference.elem).is_some_and(|segment| Some(&segment.ident) == state);

    if !names_state {
        return None;
    }

    match reference.mutability {
        Some(_) => Some(FunctionKind::Action),
        None => Some(FunctionKind::Query),
    }
}

impl Model {
    pub fn read(module: &ItemMod) -> Result<Model, Error> {
        let Some((_, items)) = &module.content else {
            return Err(Error::new(
                module.span(),
                "#[rustscript::app] needs the module written out here: mod name { ... }",
            ));
        };

        let structs: Vec<&ItemStruct> = items
            .iter()
            .filter_map(|item| match item {
                Item::Struct(item) if is_public(&item.vis) => Some(item),
                _ => None,
            })
            .collect();

        let functions: Vec<&ItemFn> = items
            .iter()
            .filter_map(|item| match item {
                Item::Fn(item) if is_public(&item.vis) => Some(item),
                _ => None,
            })
            .collect();

        let names: HashSet<String> = structs.iter().map(|item| item.ident.to_string()).collect();
        let state = state_type(&functions, &names)?;

        let records = structs
            .iter()
            .map(|item| record(item, &names))
            .collect::<Result<Vec<Record>, Error>>()?;

        let functions = functions
            .iter()
            .filter(|item| item.sig.ident != START)
            .map(|item| function(item, state.as_ref(), &names))
            .collect::<Result<Vec<Function>, Error>>()?;

        Ok(Model {
            records,
            functions,
            state,
        })
    }

    pub fn contract(&self) -> Contract {
        Contract {
            state: self.state.as_ref().map(Ident::to_string),
            records: self.records.iter().map(Record::schema).collect(),
            functions: self.functions.iter().map(Function::signature).collect(),
        }
    }

    pub fn span_for(&self, message: &str) -> Option<Span> {
        let function = self
            .functions
            .iter()
            .find(|function| message.contains(&format!("{}()", function.name)))
            .map(|function| function.name.span());

        let record = self
            .records
            .iter()
            .find(|record| message.contains(&format!("{} has no field", record.name)))
            .map(|record| record.name.span());

        function.or(record)
    }
}

fn state_type(functions: &[&ItemFn], records: &HashSet<String>) -> Result<Option<Ident>, Error> {
    let Some(start) = functions.iter().find(|item| item.sig.ident == START) else {
        return Ok(None);
    };

    let wrong_shape = || {
        Error::new(
            start.sig.span(),
            "start() must take no arguments and return the state struct, like: pub fn start() -> State",
        )
    };

    let ReturnType::Type(_, returned) = &start.sig.output else {
        return Err(wrong_shape());
    };

    let segment = last_segment(returned).ok_or_else(wrong_shape)?;

    if !start.sig.inputs.is_empty() || !records.contains(&segment.ident.to_string()) {
        return Err(wrong_shape());
    }

    Ok(Some(segment.ident.clone()))
}

fn record(item: &ItemStruct, records: &HashSet<String>) -> Result<Record, Error> {
    let Fields::Named(named) = &item.fields else {
        return Err(Error::new(
            item.span(),
            "a struct shared with the page needs named fields",
        ));
    };

    if !item.generics.params.is_empty() {
        return Err(Error::new(
            item.generics.span(),
            "a struct shared with the page cannot be generic",
        ));
    }

    let mut fields = Vec::new();

    for field in named.named.iter().filter(|field| is_public(&field.vis)) {
        let Some(name) = field.ident.clone() else {
            continue;
        };

        fields.push(RecordField {
            name,
            kind: crossing_type(&field.ty, records)?,
        });
    }

    Ok(Record {
        name: item.ident.clone(),
        fully_public: fields.len() == named.named.len(),
        fields,
    })
}

fn function(item: &ItemFn, state: Option<&Ident>, records: &HashSet<String>) -> Result<Function, Error> {
    let signature = &item.sig;

    if signature.asyncness.is_some() || !signature.generics.params.is_empty() {
        return Err(Error::new(
            signature.span(),
            "a function shared with the page cannot be async or generic",
        ));
    }

    let mut kind = FunctionKind::Pure;
    let mut parameters = Vec::new();

    for (index, input) in signature.inputs.iter().enumerate() {
        let FnArg::Typed(input) = input else {
            return Err(Error::new(
                input.span(),
                "a function shared with the page cannot take self",
            ));
        };

        if index == 0
            && let Some(found) = state_reference(&input.ty, state)
        {
            kind = found;
            continue;
        }

        let Pat::Ident(pattern) = &*input.pat else {
            return Err(Error::new(input.pat.span(), "give this parameter a plain name"));
        };

        parameters.push(Parameter {
            name: pattern.ident.to_string(),
            declared: (*input.ty).clone(),
            kind: crossing_type(&input.ty, records)?,
            borrowed: is_str_reference(&input.ty),
        });
    }

    let returns = match &signature.output {
        ReturnType::Default => Type::None,
        ReturnType::Type(_, returned) => crossing_type(fallible(returned).unwrap_or(returned), records)?,
    };

    Ok(Function {
        name: signature.ident.clone(),
        kind,
        parameters,
        returns,
        fails: matches!(&signature.output, ReturnType::Type(_, returned) if fallible(returned).is_some()),
    })
}

impl Record {
    fn schema(&self) -> RecordSchema {
        RecordSchema {
            name: self.name.to_string(),
            fields: self
                .fields
                .iter()
                .map(|field| Field::new(&field.name.to_string(), field.kind.clone()))
                .collect(),
        }
    }
}

impl Function {
    fn signature(&self) -> Signature {
        Signature {
            name: self.name.to_string(),
            kind: self.kind,
            parameters: self
                .parameters
                .iter()
                .map(|parameter| Field::new(&parameter.name, parameter.kind.clone()))
                .collect(),
            returns: self.returns.clone(),
        }
    }
}
