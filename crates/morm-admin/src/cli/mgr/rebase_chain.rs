//! `morm-admin mgr rebase-chain` (R-0596, R-0949): fixes a migration chain
//! marked `diverged`, two branches that each added migrations on the same
//! parent and were merged, by putting the branch whose first folder sorts
//! last after the other, proven on the scratch server, through
//! `morm_migrate::makemigrations::rebase_chain`. It needs no models.

use std::process::ExitCode;

use morm_migrate::makemigrations::{Rebased, rebase_chain};
use morm_migrate::scratch::Scratch;

use crate::cli::{Command, Context, fail};

/// `rebase-chain`, in `mgr`'s table.
pub const COMMAND: Command = Command {
    name: "rebase-chain",
    about: "put one branch of a diverged migration chain after the other",
    run,
};

const USAGE: &str = "usage: morm-admin mgr rebase-chain\n\n\
    When two branches each added migrations on the same parent and were merged,\n\
    the chain is diverged. This puts the branch whose first folder sorts last\n\
    after the other, renumbering its folders, once its migrations' up and down\n\
    replay after it on the scratch server. The same migration in two folders, as\n\
    when two branches made the same change, keeps the folder that sorts first.\n\
    One that stopped part way is finished first.\n\
    Exit codes: 0 ok, 1 error, 2 refused.\n";

fn run(context: &Context, args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some(a) if crate::cli::is_help(a) => {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Some(a) => {
            return fail(format!(
                "morm-admin mgr rebase-chain: unknown argument `{a}`\n\n{USAGE}"
            ));
        }
        None => {}
    }
    let config = match context.config() {
        Ok(c) => c,
        Err(code) => return code,
    };
    let project = match std::env::current_dir() {
        Ok(p) => p,
        Err(e) => {
            return fail(format!(
                "morm-admin mgr rebase-chain: the current directory: {e}"
            ));
        }
    };
    let dir = crate::cli::migrations_dir(config, &project);
    let scratch = match Scratch::from_config(config) {
        Ok(s) => s,
        Err(e) => return fail(format!("morm-admin mgr rebase-chain: {e}")),
    };
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(r) => r,
        Err(e) => return fail(format!("morm-admin mgr rebase-chain: {e}")),
    };
    let (result, finished) = runtime.block_on(async {
        let result = rebase_chain(&scratch, &dir).await;
        (result, scratch.finish().await)
    });
    if let Err(e) = finished {
        eprintln!("morm-admin mgr rebase-chain: {e}");
    }
    match result {
        Ok(Rebased::NotDiverged) => {
            eprintln!(
                "morm-admin mgr rebase-chain: the chain in {} isn't diverged: nothing to do",
                dir.display()
            );
            ExitCode::SUCCESS
        }
        Ok(Rebased::Finished) => {
            println!(
                "finished the rebase-chain that stopped part way: the chain in {} is whole",
                dir.display()
            );
            ExitCode::SUCCESS
        }
        Ok(Rebased::Moved { moved, removed }) => {
            for (gone, kept) in removed {
                println!(
                    "{} removed: the same migration as {}",
                    gone.display(),
                    kept.display()
                );
            }
            for (from, to) in moved {
                println!("{} -> {}", from.display(), to.display());
            }
            ExitCode::SUCCESS
        }
        Ok(Rebased::Refused(why)) => {
            eprintln!("morm-admin mgr rebase-chain: refused: {why}");
            ExitCode::from(2)
        }
        Err(e) => {
            eprintln!("morm-admin mgr rebase-chain: {e}");
            ExitCode::from(u8::try_from(e.exit_code()).unwrap_or(1))
        }
    }
}
