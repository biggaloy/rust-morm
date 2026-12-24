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
//! The generated `morm-mgr`'s `main` calls [`mgr_main`] with its own
//! directory, and includes `src/crates.rs`, which morm-admin writes on every
//! manifest build: `use <crate> as _;` for each crate with models, since a
//! crate only listed in `Cargo.toml` is dropped by the linker with its
//! models (proof 10). A model or `sql!` query in a binary crate can't be
//! linked into `morm-mgr`, so under the cfg it's a compile error saying to
//! move it into a library.

use std::process::ExitCode;

/// What `morm-mgr` reports, exiting with `NO_CFG_EXIT`, when morm was
/// built without `--cfg morm_mgr`, as `cargo build --workspace` builds it.
#[cfg(not(morm_mgr))]
const NOT_MGR: &str = "morm-mgr: this build has no `--cfg morm_mgr`, so no model \
     registered itself and there is no manifest to print. A plain `cargo build` builds \
     morm-mgr this way only so the workspace builds. To get the manifest, run the \
     morm-admin command that needs it: morm-admin builds morm-mgr with the flag, added to \
     your own rustflags, in a target directory of its own.";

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

/// The manifest of everything registered in this build of the `morm-mgr`
/// package at `mgr_dir`.
#[cfg(morm_mgr)]
pub fn manifest(mgr_dir: &str) -> morm_core::manifest::Manifest {
    let mut models = Vec::new();
    let mut queries = Vec::new();
    for item in inventory::iter::<Registered> {
        match item {
            Registered::Model(m) => models.push(*m),
            Registered::Query(q) => queries.push(*q),
        }
    }
    morm_core::manifest::Manifest::new(mgr_dir, &models, &queries)
}

/// `morm-mgr`'s `main`, called as `mgr_main(env!("CARGO_MANIFEST_DIR"))`:
/// prints the manifest as one line of JSON on stdout, carrying `mgr_dir` so
/// morm-admin can tell it came from this workspace's `morm-mgr`, and exits
/// 0. A build without `--cfg morm_mgr` exits with
/// [`NO_CFG_EXIT`](morm_core::manifest::NO_CFG_EXIT) and says why; a closed
/// stdout exits 1.
pub fn mgr_main(mgr_dir: &str) -> ExitCode {
    #[cfg(morm_mgr)]
    {
        use std::io::Write as _;
        let mut json = manifest(mgr_dir).to_json();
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
        let _ = mgr_dir;
        eprintln!("{NOT_MGR}");
        ExitCode::from(morm_core::manifest::NO_CFG_EXIT)
    }
}

/// Registers a model (`model Type`) or an `sql!` query (`query PATH`, a
/// `QueryMeta` constant) in `morm-mgr`'s list. Expands to nothing unless
/// morm is built with `--cfg morm_mgr`, so user crates never see the cfg
/// and no `unexpected_cfgs` warning reaches them (proof 10). Under the cfg,
/// a model or query in a binary crate is a compile error: `morm-mgr` links
/// only libraries, so it would be left out of the manifest. Not public API.
#[cfg(morm_mgr)]
#[doc(hidden)]
#[macro_export]
macro_rules! __morm_register {
    (model $ty:ident) => {
        const _: () = ::core::assert!(
            ::core::option_env!("CARGO_BIN_NAME").is_none(),
            ::core::concat!(
                "model `",
                ::core::stringify!($ty),
                "` is in a binary crate, and morm-mgr, which reads every model for \
                 morm-admin, can link only libraries, so it would be left out of the \
                 manifest: move it into a library crate (the package's src/lib.rs, or \
                 a crate of its own) and use it from there",
            ),
        );
        $crate::__private::inventory::submit! {
            $crate::__private::Registered::Model(&$ty::__MORM_META)
        }
    };
    (query $meta:path) => {
        const _: () = ::core::assert!(
            ::core::option_env!("CARGO_BIN_NAME").is_none(),
            ::core::concat!(
                "`sql!` query `",
                ::core::stringify!($meta),
                "` is in a binary crate, and morm-mgr, which reads every query for \
                 morm-admin's check-sql, can link only libraries, so it would be left \
                 out of the manifest and never checked: move it into a library crate \
                 (the package's src/lib.rs, or a crate of its own) and use it from there",
            ),
        );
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
