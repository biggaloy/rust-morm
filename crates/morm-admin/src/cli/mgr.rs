//! `morm-admin mgr <command>`: migration and schema work (R-0956). Each
//! command is its own module, registered in [`COMMANDS`].

use std::process::ExitCode;

use super::{Command, Context, dispatch};

pub mod lint;
pub mod makemigrations;
pub mod rebase_chain;

/// `mgr` itself, in morm-admin's table.
pub const COMMAND: Command = Command {
    name: "mgr",
    about: "migration and schema work: mgr <command>",
    run,
};

/// The `mgr` commands.
pub const COMMANDS: &[Command] = &[
    lint::COMMAND,
    makemigrations::COMMAND,
    rebase_chain::COMMAND,
];

fn run(context: &Context, args: &[String]) -> ExitCode {
    dispatch("morm-admin mgr", COMMANDS, context, args)
}
