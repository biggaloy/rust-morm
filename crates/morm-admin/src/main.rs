//! The admin tool for morm.

use std::process::ExitCode;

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
