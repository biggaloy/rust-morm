//! The admin tool for morm.

use std::process::ExitCode;

mod cli;
// Builds and runs the project's morm-mgr for the manifest (step 28), for
// the commands that need the models, such as `mgr lint`.
mod mgr;

fn main() -> ExitCode {
    cli::main(std::env::args_os().skip(1))
}
