//! Registration and `morm-mgr`'s output (R-0045, R-0046, proof 10).
//!
//! Every model, and every `sql!` query, registers its metadata in a
//! distributed static list through `inventory`, so there's no central list
//! to maintain. All of it exists only when morm is built with
//! `--cfg morm_mgr`, as `morm-admin` builds `morm-mgr`: it's a cfg, not a
//! cargo feature, because `cargo build --workspace` unifies features and
//! would pull the metadata into the app. `morm::__morm_register!`, which
//! `#[model]` calls, expands to nothing in any other build, so the app
//! carries none of it, and `inventory` isn't even a dependency there.
//!
//! The generated `morm-mgr`'s `main` calls [`mgr_main`], and names each
//! crate with models as `use <crate> as _;`: a crate only listed in its
//! `Cargo.toml` is dropped by the linker with its models (proof 10).

use std::process::ExitCode;

/// What `morm-mgr` reports when morm was built without `--cfg morm_mgr`.
#[cfg(not(morm_mgr))]
const NOT_MGR: &str = "morm-mgr: built without `--cfg morm_mgr`, so no model registered \
     itself. morm-admin builds morm-mgr in its own target directory with that flag; to \
     build it by hand, set RUSTFLAGS=\"--cfg morm_mgr\" and use a target directory of \
     its own.";

/// One registered item, as `__morm_register!` submits it.
#[cfg(morm_mgr)]
pub enum Registered {
    /// A model's metadata.
    Model(&'static morm_core::meta::ModelMeta),
    /// An `sql!` query's metadata.
    Query(&'static morm_core::meta::QueryMeta),
}

#[cfg(morm_mgr)]
inventory::collect!(Registered);

/// The manifest of everything registered in this build.
#[cfg(morm_mgr)]
pub fn manifest() -> morm_core::manifest::Manifest {
    let mut models = Vec::new();
    let mut queries = Vec::new();
    for item in inventory::iter::<Registered> {
        match item {
            Registered::Model(m) => models.push(*m),
            Registered::Query(q) => queries.push(*q),
        }
    }
    morm_core::manifest::Manifest::new(&models, &queries)
}

/// `morm-mgr`'s `main`: prints the manifest as one line of JSON on stdout
/// and exits 0, or exits 1 naming what went wrong: a build without
/// `--cfg morm_mgr`, or stdout closed.
pub fn mgr_main() -> ExitCode {
    #[cfg(morm_mgr)]
    {
        use std::io::Write as _;
        let mut json = manifest().to_json();
        json.push('\n');
        let mut out = std::io::stdout().lock();
        match out.write_all(json.as_bytes()).and_then(|()| out.flush()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("morm-mgr: writing the manifest: {e}");
                ExitCode::from(1)
            }
        }
    }
    #[cfg(not(morm_mgr))]
    {
        eprintln!("{NOT_MGR}");
        ExitCode::from(1)
    }
}

/// Registers a model (`model Type`) or an `sql!` query (`query PATH`, a
/// `QueryMeta` constant) in `morm-mgr`'s list. Expands to nothing unless
/// morm is built with `--cfg morm_mgr`, so user crates never see the cfg
/// and no `unexpected_cfgs` warning reaches them (proof 10). Not public API.
#[cfg(morm_mgr)]
#[doc(hidden)]
#[macro_export]
macro_rules! __morm_register {
    (model $ty:ident) => {
        $crate::__private::inventory::submit! {
            $crate::__private::Registered::Model(&$ty::__MORM_META)
        }
    };
    (query $meta:path) => {
        $crate::__private::inventory::submit! {
            $crate::__private::Registered::Query(&$meta)
        }
    };
}

/// Registers a model (`model Type`) or an `sql!` query (`query PATH`, a
/// `QueryMeta` constant) in `morm-mgr`'s list. Expands to nothing unless
/// morm is built with `--cfg morm_mgr`, so user crates never see the cfg
/// and no `unexpected_cfgs` warning reaches them (proof 10). Not public API.
#[cfg(not(morm_mgr))]
#[doc(hidden)]
#[macro_export]
macro_rules! __morm_register {
    (model $ty:ident) => {};
    (query $meta:path) => {};
}
