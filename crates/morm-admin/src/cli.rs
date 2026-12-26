//! The dispatcher (R-0956): every command is its own module, registered in
//! one table, [`COMMANDS`], so a step adding a command adds a module and a
//! line there and edits no other command. No CLI framework.
//!
//! Every command reads the same config the app does, through morm-core,
//! before it does its work, so a file the app refuses stops morm-admin with
//! the same message (R-1275); so does `morm-admin`, or `morm-admin mgr`,
//! with no more arguments. An explicit help request (`--help`, `-h` or
//! `help`, at any level), `--version` and an unknown command need no
//! config, so they work in a folder whose `morm.toml` is broken. A
//! relative `[migrations] dir` is the loaded `morm.toml`'s folder's
//! ([`migrations_dir`]).

use std::cell::OnceCell;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use morm_core::config::Config;

pub mod mgr;

/// What a command runs with: the config, loaded the first time it's asked
/// for, so a command that only prints its usage never reads it.
pub struct Context {
    config: OnceCell<Result<Config, String>>,
}

impl Context {
    /// A context that loads `morm.toml`, or the file `MORM_CONFIG` names,
    /// and the environment, through morm-core, when first asked.
    pub fn load() -> Context {
        Context {
            config: OnceCell::new(),
        }
    }

    /// The config, loaded the first time; a file the app refuses is named
    /// on stderr, with the app's message, and gives exit code `1`.
    pub fn config(&self) -> Result<&Config, ExitCode> {
        let loaded = self.config.get_or_init(|| {
            morm_migrate::load_config().map_err(|e| format!("morm-admin: configuration: {e}"))
        });
        loaded.as_ref().map_err(fail)
    }
}

/// One command: its name, a line saying what it does, and its entry point,
/// which takes the context and the arguments after its name.
pub struct Command {
    /// What it's called on the command line.
    pub name: &'static str,
    /// What it does, for the usage text.
    pub about: &'static str,
    /// Runs it.
    pub run: fn(&Context, &[String]) -> ExitCode,
}

/// morm-admin's commands.
pub const COMMANDS: &[Command] = &[mgr::COMMAND];

/// Whether `arg` asks for help.
pub fn is_help(arg: &str) -> bool {
    matches!(arg, "--help" | "-h" | "help")
}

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

/// Runs the command `args` names among `commands`, under `prefix`: with
/// no arguments it prints the usage once the config loads, and for an
/// explicit help request without loading it.
pub fn dispatch(
    prefix: &str,
    commands: &[Command],
    context: &Context,
    args: &[String],
) -> ExitCode {
    match args.first().map(String::as_str) {
        None => match context.config() {
            Ok(_) => {
                print!("{}", usage(prefix, commands));
                ExitCode::SUCCESS
            }
            Err(code) => code,
        },
        Some(help) if is_help(help) => {
            print!("{}", usage(prefix, commands));
            ExitCode::SUCCESS
        }
        Some(name) => match find(prefix, commands, name) {
            Ok(command) => (command.run)(context, &args[1..]),
            Err(e) => fail(e),
        },
    }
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

/// `config`'s `[migrations] dir`, for every command that reads it: a
/// relative one resolved against the folder of the `morm.toml` that was
/// loaded, the file `MORM_CONFIG` names or the one in `cwd`, the current
/// directory, and against `cwd` when none was. It never asks cargo, so it
/// works on a host with no Rust toolchain. The folder is made absolute,
/// and canonical when it exists, so messages name it in full.
pub fn migrations_dir(config: &Config, cwd: &Path) -> PathBuf {
    let base = cwd.join(Path::new(config.path()).parent().unwrap_or(Path::new("")));
    let base = std::fs::canonicalize(&base).unwrap_or(base);
    base.join(&config.migrations.dir)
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
                return fail(format!("morm-admin: the argument {a:?} isn't valid UTF-8"));
            }
        }
    }
    if matches!(list.first().map(String::as_str), Some("--version" | "-V")) {
        println!("morm-admin {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    dispatch("morm-admin", COMMANDS, &Context::load(), &list)
}
