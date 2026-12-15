use std::path::PathBuf;

use proc_macro2::TokenStream;
use quote::quote;
use rustscript_core::{Bundle, Diagnostic, Files, check, link};
use syn::{Error, LitStr};

use crate::model::Model;

pub struct Page {
    pub bundle: Bundle,
    pub tracked: Vec<String>,
    pub errors: TokenStream,
}

fn project_root() -> PathBuf {
    std::env::var("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .unwrap_or_default()
}

pub fn load(path: &LitStr, model: &Model) -> Page {
    let root = project_root();
    let entry = path.value();

    let (bundle, problems) = match link(&entry, &Files::new(&root)) {
        Ok(linked) => {
            let problems = check(&linked.program, Some(&model.contract()));
            (linked.bundle, problems)
        }
        Err(problems) => (Bundle::default(), problems),
    };

    let tracked = bundle
        .paths()
        .into_iter()
        .map(|file| root.join(file).to_string_lossy().into_owned())
        .collect();

    Page {
        errors: errors(&problems, path, model),
        bundle,
        tracked,
    }
}

fn errors(problems: &[Diagnostic], path: &LitStr, model: &Model) -> TokenStream {
    let errors = problems.iter().map(|problem| {
        let message = problem.to_string();
        let span = model.span_for(&message).unwrap_or_else(|| path.span());

        Error::new(span, message).to_compile_error()
    });

    quote! { #(#errors)* }
}
