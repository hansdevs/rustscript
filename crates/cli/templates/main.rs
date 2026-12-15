use std::process::ExitCode;

fn main() -> ExitCode {
    rustscript::run({crate}::counter::app(), "{name}")
}
