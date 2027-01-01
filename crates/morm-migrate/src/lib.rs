//! Migration engine for morm, used by `morm-admin`, and on its own as a
//! library.
//!
//! From step 29: the [`Schema`] IR, the catalog reader that reads any
//! database into it ([`catalog`]), and the scratch databases `makemigrations`
//! builds the chain and the models in ([`scratch`]). From step 30: the diff
//! of two schemas into typed operations ([`diff`](mod@diff), [`ops`]) and the planner
//! that orders them into steps ([`plan`](mod@plan)). From step 31: [`lint`],
//! risky statements and weak schemas. Every connection the
//! engine opens carries TLS, which it always builds in (R-1286).

mod attached;
pub mod catalog;
pub mod connect;
pub mod decision;
mod default_text;
pub mod diff;
mod effect;
mod error;
pub mod features;
pub mod files;
pub mod fingerprint;
pub mod lint;
pub mod makemigrations;
pub mod ops;
pub mod plan;
pub mod proof;
mod rows;
pub mod schema;
pub mod scratch;
mod snapshot;
mod tls;
mod writes;

pub use diff::{check_names, diff};
pub use error::{Error, Result};
pub use ops::Op;
pub use plan::{Plan, plan};
pub use schema::Schema;

use morm_core::config::{Config, ConfigError, File};

/// Loads `morm.toml`, or the file `MORM_CONFIG` names, and the environment,
/// through `morm-core`, so the engine reads the same config the app does and
/// refuses the same file the same way (R-1275).
pub fn load_config() -> Result<Config, ConfigError> {
    Config::load()
}

/// [`load_config`] with the file and the environment given.
pub fn load_config_from(
    file: Option<File<'_>>,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<Config, ConfigError> {
    Config::load_from(file, env)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(text: &str) -> String {
        let file = File {
            path: "morm.toml",
            text,
        };
        let from_engine = load_config_from(Some(file), &|_| None).unwrap_err();
        let from_core = Config::load_from(Some(file), &|_| None).unwrap_err();
        assert_eq!(from_engine, from_core, "the same message as the app's");
        from_engine.message().to_owned()
    }

    // covers: T-0322, R-1275, R-1235
    #[test]
    fn the_engine_refuses_the_file_the_app_refuses() {
        let e = refused("[pool]\nstale_cooldwn = \"60s\"\n");
        assert!(e.contains("unknown key `stale_cooldwn` in [pool]"), "{e}");
        assert!(e.contains("Did you mean `stale_cooldown`?"), "{e}");
        assert!(e.contains("the morm.toml morm ships"), "{e}");
        let e = refused("[migrations]\ntimezone = \"UTC\"\n");
        assert!(e.contains("`timezone` in [migrations]") && e.contains("always run in UTC"));
        let e = refused("[migrations]\nstale_first_failure_max = 4\n");
        assert!(e.contains("was removed"), "{e}");
        let shipped = include_str!("../../morm-core/morm.toml");
        let file = File {
            path: "morm.toml",
            text: shipped,
        };
        load_config_from(Some(file), &|_| None).unwrap();
    }
}
