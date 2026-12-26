//! `morm-admin mgr <command>`: migration and schema work (R-0956). Each
//! command is its own module, registered in [`COMMANDS`].

use std::process::ExitCode;

use super::{Command, Context, dispatch};

pub mod lint;

/// `mgr` itself, in morm-admin's table.
pub const COMMAND: Command = Command {
    name: "mgr",
    about: "migration and schema work: mgr <command>",
    run,
};

/// The `mgr` commands.
pub const COMMANDS: &[Command] = &[lint::COMMAND];

fn run(context: &Context, args: &[String]) -> ExitCode {
    dispatch("morm-admin mgr", COMMANDS, context, args)
}
