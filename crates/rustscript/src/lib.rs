pub use rustscript_core::{
    App, Bundle, Contract, Diagnostic, Field, FromValue, FunctionKind, Host, HostResult, RecordSchema,
    Signature, ToValue, Type, Typed, Value, expect_arguments,
};
pub use rustscript_macros::app;

#[cfg(target_arch = "wasm32")]
pub mod web;

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
mod native;

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub use native::run;

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub use rustscript_native::{Headless, Size};

pub fn assemble(bundle: &str, host: Host) -> App {
    let assembled = Bundle::decode(bundle)
        .map_err(|problem| vec![Diagnostic::general(problem)])
        .and_then(|bundle| App::from_bundle(&bundle, host));

    match assembled {
        Ok(app) => app,
        Err(problems) => panic!("{}", describe(&problems)),
    }
}

pub fn describe(problems: &[Diagnostic]) -> String {
    let lines: Vec<String> = problems.iter().map(Diagnostic::to_string).collect();
    lines.join("\n")
}
