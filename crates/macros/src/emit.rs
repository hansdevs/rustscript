use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use rustscript_core::{FunctionKind, Type};
use syn::ItemMod;

use crate::model::{Function, Model, Parameter, Record};
use crate::page::Page;

fn kind(kind: &Type) -> TokenStream {
    match kind {
        Type::Any => quote! { ::rustscript::Type::Any },
        Type::None => quote! { ::rustscript::Type::None },
        Type::Int => quote! { ::rustscript::Type::Int },
        Type::Float => quote! { ::rustscript::Type::Float },
        Type::Bool => quote! { ::rustscript::Type::Bool },
        Type::Str => quote! { ::rustscript::Type::Str },
        Type::Record(name) => quote! { ::rustscript::Type::Record(::std::string::String::from(#name)) },
        Type::List(item) => {
            let item = self::kind(item);
            quote! { ::rustscript::Type::List(::std::boxed::Box::new(#item)) }
        }
        Type::Optional(inner) => {
            let inner = self::kind(inner);
            quote! { ::rustscript::Type::Optional(::std::boxed::Box::new(#inner)) }
        }
    }
}

fn field(name: &str, field_kind: &Type) -> TokenStream {
    let field_kind = kind(field_kind);
    quote! { ::rustscript::Field::new(#name, #field_kind) }
}

fn record_conversions(record: &Record) -> TokenStream {
    let name = &record.name;
    let label = name.to_string();
    let fields: Vec<_> = record.fields.iter().map(|field| &field.name).collect();
    let labels: Vec<String> = fields.iter().map(|field| field.to_string()).collect();

    let reading = record.fully_public.then(|| {
        quote! {
            impl ::rustscript::FromValue for #name {
                fn from_value(value: &::rustscript::Value) -> ::std::result::Result<Self, ::std::string::String> {
                    let ::rustscript::Value::Record(record) = value else {
                        return ::std::result::Result::Err(::std::format!("expected {}, got {}", #label, value.type_name()));
                    };

                    ::std::result::Result::Ok(#name {
                        #(
                            #fields: ::rustscript::FromValue::from_value(
                                record
                                    .get(#labels)
                                    .ok_or_else(|| ::std::format!("{} is missing the field '{}'", #label, #labels))?,
                            )?,
                        )*
                    })
                }
            }
        }
    });

    quote! {
        impl ::rustscript::ToValue for #name {
            fn to_value(&self) -> ::rustscript::Value {
                ::rustscript::Value::record(::std::vec![
                    #( (#labels, ::rustscript::ToValue::to_value(&self.#fields)), )*
                ])
            }
        }

        impl ::rustscript::Typed for #name {
            fn value_type() -> ::rustscript::Type {
                ::rustscript::Type::Record(::std::string::String::from(#label))
            }
        }

        #reading
    }
}

fn record_schema(record: &Record) -> TokenStream {
    let label = record.name.to_string();
    let fields = record
        .fields
        .iter()
        .map(|record_field| field(&record_field.name.to_string(), &record_field.kind));

    quote! {
        host.add_record(::rustscript::RecordSchema {
            name: ::std::string::String::from(#label),
            fields: ::std::vec![ #(#fields),* ],
        });
    }
}

fn argument(function: &str, index: usize, parameter: &Parameter) -> (TokenStream, TokenStream) {
    let binding = format_ident!("argument_{}", index);
    let label = &parameter.name;
    let declared = &parameter.declared;

    let target = match parameter.borrowed {
        true => quote! { ::std::string::String },
        false => quote! { #declared },
    };

    let conversion = quote! {
        let #binding = <#target as ::rustscript::FromValue>::from_value(&arguments[#index])
            .map_err(|problem| ::std::format!("{}(): '{}' {}", #function, #label, problem))?;
    };

    let passed = match parameter.borrowed {
        true => quote! { &#binding },
        false => quote! { #binding },
    };

    (conversion, passed)
}

fn registration(function: &Function, state: Option<&syn::Ident>) -> TokenStream {
    let name = &function.name;
    let label = name.to_string();
    let count = function.parameters.len();
    let returns = kind(&function.returns);

    let parameters = function
        .parameters
        .iter()
        .map(|parameter| field(&parameter.name, &parameter.kind));

    let (conversions, passed): (Vec<_>, Vec<_>) = function
        .parameters
        .iter()
        .enumerate()
        .map(|(index, parameter)| argument(&label, index, parameter))
        .unzip();

    let signature = quote! {
        ::rustscript::Signature {
            name: ::std::string::String::from(#label),
            kind: ::rustscript::FunctionKind::Pure,
            parameters: ::std::vec![ #(#parameters),* ],
            returns: #returns,
        }
    };

    let checks = quote! {
        ::rustscript::expect_arguments(#label, arguments, #count)?;
        #(#conversions)*
    };

    let finish = match function.fails {
        true => quote! {
            match returned {
                ::std::result::Result::Ok(value) => ::std::result::Result::Ok(::rustscript::ToValue::to_value(&value)),
                ::std::result::Result::Err(problem) => ::std::result::Result::Err(::rustscript::failure(&problem)),
            }
        },
        false => quote! {
            ::std::result::Result::Ok(::rustscript::ToValue::to_value(&returned))
        },
    };

    let wrong_state = quote! {
        ::std::string::String::from("the app state has an unexpected type")
    };

    match function.kind {
        FunctionKind::Pure => quote! {
            host.add_pure(#signature, |arguments: &[::rustscript::Value]| {
                #checks
                let returned = #name(#(#passed),*);
                #finish
            });
        },

        FunctionKind::Query => quote! {
            host.add_query(#signature, |state: &dyn ::std::any::Any, arguments: &[::rustscript::Value]| {
                #checks
                let state = state.downcast_ref::<#state>().ok_or_else(|| #wrong_state)?;
                let returned = #name(state #(, #passed)*);
                #finish
            });
        },

        FunctionKind::Action => quote! {
            host.add_action(#signature, |state: &mut dyn ::std::any::Any, arguments: &[::rustscript::Value]| {
                #checks
                let state = state.downcast_mut::<#state>().ok_or_else(|| #wrong_state)?;
                let returned = #name(state #(, #passed)*);
                #finish
            });
        },
    }
}

fn state_setup(state: Option<&syn::Ident>) -> TokenStream {
    let Some(state) = state else {
        return TokenStream::new();
    };

    let label = state.to_string();

    quote! {
        host.set_state(#label, start(), |state: &#state| ::rustscript::ToValue::to_value(state));
    }
}

pub fn module(module: &ItemMod, model: &Model, page: &Page) -> TokenStream {
    let attributes = &module.attrs;
    let visibility = &module.vis;
    let name = &module.ident;
    let items = module.content.iter().flat_map(|(_, items)| items);

    let state = model.state.as_ref();
    let conversions = model.records.iter().map(record_conversions);
    let schemas = model.records.iter().map(record_schema);
    let registrations = model
        .functions
        .iter()
        .map(|function| registration(function, state));
    let state_setup = state_setup(state);

    let bundle = page.bundle.encode();
    let tracked = &page.tracked;
    let errors = &page.errors;

    quote! {
        #(#attributes)*
        #visibility mod #name {
            #(#items)*

            #(#conversions)*

            #( const _: &[u8] = ::std::include_bytes!(#tracked); )*

            const RUSTSCRIPT_BUNDLE: &str = #bundle;

            fn rustscript_host() -> ::rustscript::Host {
                let mut host = ::rustscript::Host::new();

                #(#schemas)*
                #state_setup
                #(#registrations)*

                host
            }

            pub fn app() -> ::rustscript::App {
                ::rustscript::assemble(RUSTSCRIPT_BUNDLE, rustscript_host())
            }

            #[cfg(target_arch = "wasm32")]
            #[unsafe(export_name = "rustscript_start")]
            pub extern "C" fn rustscript_start() {
                ::rustscript::web::start(app);
            }
        }

        #errors
    }
}
