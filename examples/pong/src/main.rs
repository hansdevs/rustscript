use std::process::ExitCode;

fn main() -> ExitCode {
    rustscript::run(pong::pong::app, "Pong")
}
