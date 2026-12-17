mod arguments;
mod dev;
mod project;
mod scaffold;
mod serve;
mod site;
mod sources;

use std::process::ExitCode;

use arguments::Command;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> ExitCode {
    let command = match arguments::parse(std::env::args().skip(1).collect()) {
        Ok(command) => command,
        Err(problem) => return fail(&problem),
    };

    let outcome = match command {
        Command::Help => print(arguments::HELP),
        Command::Version => print(&format!("rustscript {VERSION}")),
        Command::New { name, starter } => scaffold::create(&name, starter),
        Command::Check { path } => project::Project::open(&path).and_then(|project| project.check()),
        Command::Build { path, output } => site::build(&path, output.as_deref()),
        Command::Dev { path, port, open } => dev::run(&path, port, open),
        Command::Run { path } => project::Project::open(&path).and_then(|project| project.run()),
        Command::Serve {
            path,
            port,
            memory,
            cores,
            visitors,
        } => project::Project::open(&path).and_then(|project| {
            project.serve(
                port,
                project::Limits {
                    memory,
                    cores,
                    visitors,
                },
            )
        }),
        Command::Shot { path, output, size } => project::shot(&path, &output, size),
    };

    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => fail(&problem),
    }
}

fn print(text: &str) -> Result<(), String> {
    println!("{text}");
    Ok(())
}

fn fail(problem: &str) -> ExitCode {
    eprintln!("{problem}");
    ExitCode::FAILURE
}
