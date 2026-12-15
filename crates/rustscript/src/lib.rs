pub use rustscript_core::host::failure;
pub use rustscript_core::{
    App, Bundle, Contract, Diagnostic, Field, FromValue, FunctionKind, Host, HostResult, RecordSchema,
    Signature, ToValue, Type, Typed, Value, expect_arguments,
};
pub use rustscript_macros::app;

pub mod visitor;

#[cfg(target_arch = "wasm32")]
pub mod web;

#[cfg(not(target_arch = "wasm32"))]
pub mod server;

#[cfg(all(feature = "axum", not(target_arch = "wasm32")))]
pub mod axum;

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
mod native;

#[cfg(not(target_arch = "wasm32"))]
#[global_allocator]
static METER: server::Meter = server::Meter;

#[cfg(not(target_arch = "wasm32"))]
pub fn run(build: fn() -> App, title: &str) -> std::process::ExitCode {
    if std::env::var_os("RUSTSCRIPT_SERVER").is_some() {
        return server::serve(build, title);
    }

    window(build, title)
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
fn window(build: fn() -> App, title: &str) -> std::process::ExitCode {
    native::open(build(), title)
}

#[cfg(all(not(feature = "native"), not(target_arch = "wasm32")))]
fn window(_build: fn() -> App, _title: &str) -> std::process::ExitCode {
    eprintln!("this app was built without the window; start it with: rustscript run");
    std::process::ExitCode::FAILURE
}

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
