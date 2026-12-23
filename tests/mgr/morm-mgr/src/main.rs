//! Step 28's minimal morm-mgr: prints the JSON manifest of every model and
//! `sql!` query that registered itself. morm-admin builds it in its own
//! target directory with `--cfg morm_mgr` (R-0046).

// Each crate with models, named so the linker keeps it with its models,
// though no code here uses them (proof 10).
use morm_mgr_audit as _;
use morm_mgr_billing as _;
use morm_mgr_shop as _;

fn main() -> std::process::ExitCode {
    morm::__private::mgr_main(env!("CARGO_MANIFEST_DIR"))
}
