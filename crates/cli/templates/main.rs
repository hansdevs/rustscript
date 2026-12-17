use std::process::ExitCode;

fn main() -> ExitCode {
    rustscript::run({crate}::{module}::app, "{name}")
}
