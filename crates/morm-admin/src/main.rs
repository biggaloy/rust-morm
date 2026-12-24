//! The admin tool for morm.

use std::process::ExitCode;

// Builds and runs the project's morm-mgr for the manifest (step 28). The
// commands that need the models call it; step 31 adds them, with the
// dispatcher, so until then only its tests do.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "step 31's commands that need the models call it")
)]
mod mgr;

fn main() -> ExitCode {
    // Every command reads the same config the app does, through morm-core, so
    // a file the app refuses stops morm-admin with the same message (R-1275).
    // Step 31 adds the commands.
    match morm_migrate::load_config() {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("morm-admin: configuration: {e}");
            ExitCode::from(1)
        }
    }
}
