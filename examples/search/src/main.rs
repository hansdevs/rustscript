use std::process::ExitCode;

fn main() -> ExitCode {
    rustscript::run(search::places::app(), "Places")
}
