//! `morm-admin mgr <command>`: migration and schema work (R-0956). Each
//! command is its own module, registered in [`COMMANDS`].

use std::process::ExitCode;

use morm_core::config::Config;

use super::{Command, fail, find, usage};

pub mod lint;

/// `mgr` itself, in morm-admin's table.
pub const COMMAND: Command = Command {
    name: "mgr",
    about: "migration and schema work: mgr <command>",
    run,
};

/// The `mgr` commands.
pub const COMMANDS: &[Command] = &[lint::COMMAND];

fn run(config: &Config, args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        None | Some("--help" | "-h" | "help") => {
            print!("{}", usage("morm-admin mgr", COMMANDS));
            ExitCode::SUCCESS
        }
        Some(name) => match find("morm-admin mgr", COMMANDS, name) {
            Ok(command) => (command.run)(config, &args[1..]),
            Err(e) => fail(e),
        },
    }
}
