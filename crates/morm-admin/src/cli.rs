//! The dispatcher (R-0956): every command is its own module, registered in
//! one table, [`COMMANDS`], so a step adding a command adds a module and a
//! line there and edits no other command. No CLI framework.
//!
//! Every command reads the same config the app does, through morm-core,
//! before it runs, so a file the app refuses stops morm-admin with the same
//! message (R-1275).

use std::ffi::OsString;
use std::process::ExitCode;

use morm_core::config::Config;

pub mod mgr;

/// One command: its name, a line saying what it does, and its entry point,
/// which takes the config and the arguments after its name.
pub struct Command {
    /// What it's called on the command line.
    pub name: &'static str,
    /// What it does, for the usage text.
    pub about: &'static str,
    /// Runs it.
    pub run: fn(&Config, &[String]) -> ExitCode,
}

/// morm-admin's commands.
pub const COMMANDS: &[Command] = &[mgr::COMMAND];

/// The usage text for `commands`, under `prefix` (`morm-admin`, or
/// `morm-admin mgr`).
pub fn usage(prefix: &str, commands: &[Command]) -> String {
    let mut out = format!("usage: {prefix} <command> [options]\n\ncommands:\n");
    let width = commands.iter().map(|c| c.name.len()).max().unwrap_or(0);
    for c in commands {
        out.push_str(&format!("  {:width$}  {}\n", c.name, c.about));
    }
    out
}

/// Finds `name` among `commands`, or says which there are.
pub fn find<'c>(prefix: &str, commands: &'c [Command], name: &str) -> Result<&'c Command, String> {
    commands.iter().find(|c| c.name == name).ok_or_else(|| {
        let names: Vec<&str> = commands.iter().map(|c| c.name).collect();
        format!(
            "{prefix}: unknown command `{name}`; the commands are: {}",
            names.join(", ")
        )
    })
}

/// Prints `message` to stderr and gives exit code `1`.
pub fn fail(message: impl std::fmt::Display) -> ExitCode {
    eprintln!("{message}");
    ExitCode::from(1)
}

/// Runs the command `args` names.
pub fn main(args: impl Iterator<Item = OsString>) -> ExitCode {
    let mut list = Vec::new();
    for arg in args {
        match arg.into_string() {
            Ok(a) => list.push(a),
            Err(a) => {
                return fail(format!(
                    "morm-admin: the argument {a:?} isn't valid UTF-8"
                ));
            }
        }
    }
    if matches!(list.first().map(String::as_str), Some("--version" | "-V")) {
        println!("morm-admin {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let config = match morm_migrate::load_config() {
        Ok(c) => c,
        Err(e) => return fail(format!("morm-admin: configuration: {e}")),
    };
    match list.first().map(String::as_str) {
        None | Some("--help" | "-h" | "help") => {
            print!("{}", usage("morm-admin", COMMANDS));
            ExitCode::SUCCESS
        }
        Some(name) => match find("morm-admin", COMMANDS, name) {
            Ok(command) => (command.run)(&config, &list[1..]),
            Err(e) => fail(e),
        },
    }
}
