//! Scratch databases (R-0543): `makemigrations` never touches staging or
//! production. It replays the migration chain into temporary database A
//! (R-0544), creates the models in temporary database B (R-0545), and reads
//! both through the same catalog queries into the [`Schema`] IR (R-0546).
//!
//! The scratch server is `[migrations] scratch_url`, `MORM_SCRATCH_URL`, a
//! Postgres where the role can `CREATE DATABASE` (R-0918). Each temporary
//! database is created from `template0`, so nothing a server's `template1`
//! holds reads into either, under a name of its own, `morm_scratch_` and 16
//! hex digits: the scratch server's clock when it was made, in seconds since
//! 1970, as 8, then 8 that set it apart from any other made in that second.
//! It's dropped with `WITH (FORCE)` when it's done, or, when the server
//! refuses that because an autovacuum worker the role may not signal is on
//! it, after ending its own sessions on it, without `FORCE`, which ends
//! the worker.
//!
//! A cancel or a panic leaves its drop to a task, which [`Scratch::finish`]
//! waits for, so a caller that awaits `finish` before it exits, on every
//! path, leaves nothing (R-0543). A process killed where no destructor runs
//! can't drop its database, a drop the server refuses leaves it, and so does
//! a run that doesn't await `finish`; [`Scratch::sweep`] drops such
//! leftovers later, once no session is on them and they're over an hour old.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::task::JoinHandle;

use morm_core::config::{Config, Connection};
use morm_core::manifest::{Column as ModelColumn, Manifest, Model};
use morm_core::meta::ConstraintKind;

use crate::connect::{Connector, Session};
use crate::error::{Error, Result};
use crate::schema::Schema;

/// The prefix of every temporary database's name.
pub const PREFIX: &str = "morm_scratch_";

/// How old a temporary database with no session must be before
/// [`Scratch::sweep`] drops it: older than any run's database, which a run
/// holds a session on from just after it's made until it's dropped.
pub const SWEEP_AGE: Duration = Duration::from_secs(60 * 60);

/// One migration of a chain, as replayed into database A: its id and its
/// up steps, as `up.sql` splits them at its `-- morm:step` markers
/// (R-0544). Step 32's `makemigrations` reads `morm-migrations/` and splits
/// each `up.sql`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainMigration {
    /// The migration's id.
    pub id: String,
    /// Its up steps, in order.
    pub steps: Vec<ChainStep>,
}

/// One step of a migration: its kind and its SQL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainStep {
    /// `tx`, `no-tx` or `batch`.
    pub kind: StepKind,
    /// Its SQL.
    pub sql: String,
}

impl ChainStep {
    /// A step of `kind` running `sql`.
    pub fn new(kind: StepKind, sql: impl Into<String>) -> ChainStep {
        ChainStep {
            kind,
            sql: sql.into(),
        }
    }
}

/// How a step runs, as its `-- morm:step` marker says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum StepKind {
    /// `tx`: in a transaction of its own.
    Tx,
    /// `no-tx`: its one statement on its own, outside any transaction, as
    /// `CREATE INDEX CONCURRENTLY` must run.
    NoTx,
    /// `batch size=N`: a data step. Scratch holds no rows, so it runs once,
    /// in a transaction of its own, which reaches the same schema.
    Batch,
}

/// The scratch server, from a URL given on its own: every part of it,
/// `sslmode` among them, comes from that URL (R-1277), and TCP gets TLS by
/// default, which the engine always carries (R-1286).
#[derive(Debug)]
pub struct Scratch {
    connector: Connector,
    pending: Arc<Pending>,
}

/// The drops of temporary databases a cancel, a panic or a [`ScratchDb`]
/// let go left to a task, each with its database's name, for
/// [`Scratch::finish`] to wait for.
#[derive(Debug, Default)]
struct Pending(Mutex<Vec<(String, JoinHandle<Result<()>>)>>);

impl Pending {
    fn push(&self, name: String, task: JoinHandle<Result<()>>) {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((name, task));
    }

    fn pop(&self) -> Option<(String, JoinHandle<Result<()>>)> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pop()
    }
}

impl Scratch {
    /// The scratch server `connection` reaches.
    pub fn new(connection: Connection) -> Result<Scratch> {
        Ok(Scratch {
            connector: Connector::new(connection)?,
            pending: Arc::default(),
        })
    }

    /// The scratch server `[migrations] scratch_url` names, or
    /// `MORM_SCRATCH_URL`.
    pub fn from_config(config: &Config) -> Result<Scratch> {
        match &config.migrations.scratch {
            Some(connection) => Scratch::new(connection.clone()),
            None => Err(Error::Config {
                message: "no scratch server is set: set [migrations] scratch_url in morm.toml, \
                          or MORM_SCRATCH_URL, to a Postgres where this role can CREATE \
                          DATABASE, never staging or production"
                    .into(),
            }),
        }
    }

    /// Creates a temporary database and connects to it. From before its
    /// `CREATE DATABASE` is sent, a guard drops it if this is cancelled, and
    /// the [`ScratchDb`] it returns drops it when it's dropped: on an error,
    /// before this returns, and after a cancel, a panic or a `ScratchDb` let
    /// go, from a task [`Scratch::finish`] waits for. So none is left on the
    /// scratch server once `finish` has returned `Ok`. Without `finish`, a
    /// runtime that shuts down before that task runs leaves the database to
    /// [`Scratch::sweep`].
    pub async fn create(&self) -> Result<ScratchDb> {
        self.create_from("template0").await
    }

    /// Creates a temporary database, as [`Scratch::create`] does, that's a
    /// copy of `template`.
    pub(crate) async fn copy(&self, template: &Template) -> Result<ScratchDb> {
        self.create_from(&template.guard.name).await
    }

    async fn create_from(&self, template: &str) -> Result<ScratchDb> {
        let admin = self.connector.open().await?;
        // The server's clock, which every run on it shares, for the name.
        let now: i64 = admin
            .client()
            .query_one(
                "SELECT EXTRACT(epoch FROM pg_catalog.statement_timestamp())::pg_catalog.int8",
                &[],
            )
            .await?
            .get(0);
        let mut guard = Guard {
            name: fresh_name(now),
            admin: Some(admin),
            pending: self.pending.clone(),
        };
        // A name another run made in the same second gets a new name.
        let mut tries = 0;
        loop {
            let sql = format!(
                "CREATE DATABASE {} TEMPLATE {}",
                quote(&guard.name),
                quote(template)
            );
            let Err(e) = guard.admin().client().batch_execute(&sql).await else {
                break;
            };
            tries += 1;
            if e.code() == Some(&tokio_postgres::error::SqlState::DUPLICATE_DATABASE) && tries < 5 {
                guard.name = fresh_name(now);
                continue;
            }
            // Nothing to drop.
            if let Some(admin) = guard.admin.take() {
                admin.close().await;
            }
            return Err(Error::ScratchRefused(Box::new(e)));
        }
        let mut connection = self.connector.connection().clone();
        connection.name = Some(guard.name.clone());
        let opened = async { Connector::new(connection)?.open().await }.await;
        match opened {
            Ok(session) => Ok(ScratchDb { session, guard }),
            Err(e) => {
                let _ = guard.drop_now().await;
                Err(e)
            }
        }
    }

    /// Database A: the chain replayed into a temporary database, read into
    /// the IR, then dropped (R-0544).
    pub async fn chain_schema(&self, chain: &[ChainMigration]) -> Result<Schema> {
        let mut db = self.create().await?;
        let read = async {
            db.replay(chain).await?;
            db.read().await
        }
        .await;
        db.drop().await?;
        read
    }

    /// Database B: the models created in a temporary database, read into
    /// the IR, then dropped (R-0545). A default that could reach past its
    /// column is refused before anything is written.
    pub async fn models_schema(&self, manifest: &Manifest) -> Result<Schema> {
        let statements = model_ddl(manifest)?;
        let mut db = self.create().await?;
        let read = async {
            db.run_ddl(&statements).await?;
            db.read().await
        }
        .await;
        db.drop().await?;
        read
    }

    /// Waits until every temporary database whose drop a cancel, a panic or
    /// a [`ScratchDb`] let go left to a task is dropped, so a caller that
    /// awaits this before it exits leaves nothing on the scratch server,
    /// whether it ends with a result, an error, a timeout or Ctrl-C (R-0543).
    /// It waits for every one, then returns the first that couldn't be
    /// dropped as [`Error::ScratchLeft`]. Called again, it waits for the
    /// drops left since.
    pub async fn finish(&self) -> Result<()> {
        let mut first = None;
        while let Some((name, task)) = self.pending.pop() {
            let reason = match task.await {
                Ok(Ok(())) => continue,
                Ok(Err(e)) => e.to_string(),
                Err(e) => format!("its drop didn't finish: {e}"),
            };
            first.get_or_insert(Error::ScratchLeft {
                database: name,
                reason,
            });
        }
        first.map_or(Ok(()), Err)
    }

    /// Drops this role's temporary databases that no session is on and
    /// that are older than [`SWEEP_AGE`], by the server's clock and the
    /// time in their names, and returns their names, sorted. They're what a
    /// killed process (SIGKILL, a power cut), a drop that failed, or a run
    /// that didn't await [`Scratch::finish`] (a panic outside the task it
    /// waits on) leaves:
    /// a run holds a session on its database from just after it's made until
    /// it's dropped, so this never takes a concurrent run's. A session that
    /// connects between the check and the drop keeps it, since the drop is
    /// without `FORCE`. Step 32's `makemigrations` runs this at start
    /// (R-0543).
    pub async fn sweep(&self) -> Result<Vec<String>> {
        let admin = self.connector.open().await?;
        let swept = sweep_on(&admin).await;
        admin.close().await;
        swept
    }
}

async fn sweep_on(admin: &Session) -> Result<Vec<String>> {
    let rows = admin
        .client()
        .query(
            "SELECT d.datname::text, \
             EXTRACT(epoch FROM pg_catalog.statement_timestamp())::pg_catalog.int8 \
             FROM pg_catalog.pg_database d \
             WHERE d.datdba = (SELECT r.oid FROM pg_catalog.pg_roles r \
             WHERE r.rolname = current_user) \
             AND NOT EXISTS (SELECT 1 FROM pg_catalog.pg_stat_activity a \
             WHERE a.datid = d.oid) \
             ORDER BY 1",
            &[],
        )
        .await?;
    let mut swept = Vec::new();
    for row in rows {
        let name: String = row.get(0);
        let now: i64 = row.get(1);
        let Some(made) = made_at(&name) else {
            continue;
        };
        if now - made <= SWEEP_AGE.as_secs() as i64 {
            continue;
        }
        let sql = format!("DROP DATABASE IF EXISTS {}", quote(&name));
        match admin.client().batch_execute(&sql).await {
            Ok(()) => swept.push(name),
            // A session reached it after the check: it's in use.
            Err(e) if e.code() == Some(&tokio_postgres::error::SqlState::OBJECT_IN_USE) => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(swept)
}

/// When the temporary database `name` was made, in the server's seconds
/// since 1970, or `None` when `name` isn't one's.
fn made_at(name: &str) -> Option<i64> {
    let hex = name.strip_prefix(PREFIX)?;
    if hex.len() != 16
        || !hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return None;
    }
    i64::from_str_radix(&hex[..8], 16).ok()
}

/// A temporary database: a session on it, and one on the server's own
/// database that drops it. Dropped without [`ScratchDb::drop`], by a
/// cancel, a panic or a caller that lets it go, it still drops its database,
/// from a task spawned on the current Tokio runtime, which ends the session
/// on it with `WITH (FORCE)`, and which [`Scratch::finish`] waits for. A
/// runtime that shuts down before that task runs cancels it, and outside a
/// runtime none is spawned, its sessions' sockets gone with the runtime
/// that drove them; either way the database stays until [`Scratch::sweep`].
#[derive(Debug)]
pub struct ScratchDb {
    session: Session,
    guard: Guard,
}

/// A temporary database no session is on, which [`Scratch::copy`] copies. It
/// drops its database as a [`ScratchDb`] does.
#[derive(Debug)]
pub(crate) struct Template {
    guard: Guard,
}

impl Template {
    /// Drops it.
    pub(crate) async fn drop(self) -> Result<()> {
        let Template { mut guard } = self;
        guard.drop_now().await
    }
}

/// Drops a temporary database: now, by [`Guard::drop_now`], or else when
/// it's dropped, from a spawned task its [`Scratch`]'s `finish` waits for.
#[derive(Debug)]
struct Guard {
    name: String,
    /// The session on the server's own database; `None` once the database
    /// is dropped or was never made.
    admin: Option<Session>,
    pending: Arc<Pending>,
}

impl Guard {
    fn admin(&self) -> &Session {
        self.admin
            .as_ref()
            .expect("a live guard holds its admin session")
    }

    async fn drop_now(&mut self) -> Result<()> {
        // A cancel during the DROP leaves the guard armed, and Drop tries
        // again.
        let dropped = drop_database(self.admin(), &self.name).await;
        if let Some(admin) = self.admin.take() {
            admin.close().await;
        }
        dropped
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        let Some(admin) = self.admin.take() else {
            return;
        };
        let name = std::mem::take(&mut self.name);
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            let task = runtime.spawn({
                let name = name.clone();
                async move {
                    let dropped = drop_database(&admin, &name).await;
                    admin.close().await;
                    dropped
                }
            });
            self.pending.push(name, task);
        }
    }
}

impl ScratchDb {
    /// Its name.
    pub fn name(&self) -> &str {
        &self.guard.name
    }

    /// The session on it.
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// The session on it, to start a transaction on.
    pub fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    /// The session on the server's own database, which created it.
    pub fn admin(&self) -> &Session {
        self.guard.admin()
    }

    /// Replays `chain` into it, each migration's up steps in order, as
    /// `migrate` runs them (R-0544): a `tx` or `batch` step in a transaction
    /// of its own, a `no-tx` step's statement on its own, outside any.
    pub async fn replay(&mut self, chain: &[ChainMigration]) -> Result<()> {
        for migration in chain {
            for (i, step) in migration.steps.iter().enumerate() {
                if let Err(e) = self.run_step(step).await {
                    return Err(Error::Replay {
                        migration: migration.id.clone(),
                        step: i + 1,
                        source: Box::new(e),
                    });
                }
            }
        }
        Ok(())
    }

    async fn run_step(
        &mut self,
        step: &ChainStep,
    ) -> std::result::Result<(), tokio_postgres::Error> {
        match step.kind {
            // One statement in a simple query of its own runs outside any
            // transaction block.
            StepKind::NoTx => self.session.client().batch_execute(&step.sql).await,
            StepKind::Tx | StepKind::Batch => {
                let tx = self.session.client_mut().transaction().await?;
                tx.batch_execute(&step.sql).await?;
                tx.commit().await
            }
        }
    }

    /// Creates `manifest`'s models in it (R-0545): it checks every default
    /// first, so a refused one writes nothing, then sets
    /// `standard_conforming_strings = on` and writes the DDL.
    pub async fn create_models(&self, manifest: &Manifest) -> Result<()> {
        let statements = model_ddl(manifest)?;
        self.run_ddl(&statements).await
    }

    async fn run_ddl(&self, statements: &[String]) -> Result<()> {
        for statement in statements {
            if let Err(e) = self.session.client().batch_execute(statement).await {
                return Err(Error::Build {
                    statement: statement.clone(),
                    source: Box::new(e),
                });
            }
        }
        Ok(())
    }

    /// Reads it into the IR, through the catalog reader (R-0546).
    pub async fn read(&mut self) -> Result<Schema> {
        crate::catalog::read(self.session.client_mut()).await
    }

    /// Closes its session, so it can be copied.
    pub(crate) async fn into_template(self) -> Template {
        let ScratchDb { session, guard } = self;
        session.close().await;
        Template { guard }
    }

    /// Closes its session and drops it.
    pub async fn drop(self) -> Result<()> {
        let ScratchDb { session, mut guard } = self;
        session.close().await;
        guard.drop_now().await
    }
}

/// Drops `name`, ending every session on it. `WITH (FORCE)` refuses, with
/// `insufficient_privilege`, a role that may not signal every process on
/// the database, and on Postgres 15 to 18 an autovacuum worker is one a
/// `CREATEDB` role may not signal (its process has no role), so a scratch
/// role's drop failed whenever autovacuum was working there. Refused, it
/// ends the sessions on it of every role that isn't a superuser and whose
/// privileges this role has, its own among them, and drops it without
/// `FORCE`, which ends an autovacuum worker on its own and waits up to 5
/// seconds for the ended sessions to exit. A session of any other role
/// still on it fails that drop with `55006`, which gives only a count of
/// the sessions left, not which they are (review 3's S14-24).
async fn drop_database(admin: &Session, name: &str) -> Result<()> {
    let client = admin.client();
    let forced = client
        .batch_execute(&format!(
            "DROP DATABASE IF EXISTS {} WITH (FORCE)",
            quote(name)
        ))
        .await;
    match forced {
        Ok(()) => return Ok(()),
        Err(e) if e.code() == Some(&tokio_postgres::error::SqlState::INSUFFICIENT_PRIVILEGE) => {}
        Err(e) => return Err(e.into()),
    }
    client
        .query(
            "SELECT pg_catalog.pg_terminate_backend(a.pid) \
             FROM pg_catalog.pg_stat_activity a \
             JOIN pg_catalog.pg_roles r ON r.oid = a.usesysid \
             WHERE a.datname::text = $1 AND a.pid <> pg_catalog.pg_backend_pid() \
             AND NOT r.rolsuper AND pg_catalog.pg_has_role(a.usesysid, 'USAGE')",
            &[&name],
        )
        .await?;
    client
        .batch_execute(&format!("DROP DATABASE IF EXISTS {}", quote(name)))
        .await?;
    Ok(())
}

/// A name no other run uses: `now`, the server's seconds since 1970, as 8
/// hex digits, then the local clock, the process and a counter, hashed to 8.
fn fresh_name(now: i64) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    let mut x = nanos
        ^ (u64::from(std::process::id()) << 32)
        ^ COUNTER
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15);
    // splitmix64's finalizer, so names made close together differ in every
    // digit.
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    format!("{PREFIX}{:08x}{:08x}", now as u32, x as u32)
}

/// A name quoted as generated SQL always quotes it.
fn quote(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// A string literal, under `standard_conforming_strings = on`.
fn literal(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

fn table_name(model: &Model) -> String {
    match &model.schema {
        Some(s) => format!("{}.{}", quote(s), quote(&model.table)),
        None => quote(&model.table),
    }
}

fn column_ddl(c: &ModelColumn) -> String {
    let mut s = format!("{} {}", quote(&c.name), c.sql_type);
    if c.identity {
        s.push_str(" GENERATED BY DEFAULT AS IDENTITY");
    }
    if let Some(expr) = &c.generated {
        s.push_str(&format!(" GENERATED ALWAYS AS ({expr}) STORED"));
    }
    if !c.nullable {
        s.push_str(" NOT NULL");
    }
    if let Some(d) = &c.default {
        // A newline before the closing parenthesis, so a `--` comment at the
        // text's end ends there, and the parentheses keep the default inside
        // its column (R-0545).
        s.push_str(&format!(" DEFAULT ({d}\n)"));
    }
    s
}

/// Every statement that builds `manifest`'s models in database B, after
/// checking every relation name (R-0547) and every default (R-0545). The first sets
/// `standard_conforming_strings = on`, which the check reads the defaults
/// under.
pub(crate) fn model_ddl(manifest: &Manifest) -> Result<Vec<String>> {
    // Two objects of one schema sharing a relation name are refused before
    // any SQL runs (R-0547).
    crate::diff::check_names(manifest)?;
    for model in &manifest.models {
        for c in &model.columns {
            if let Some(d) = &c.default
                && let Err(reason) = crate::default_text::check(d)
            {
                return Err(Error::Default {
                    model: model.rust_name.clone(),
                    field: c.field.clone(),
                    reason,
                });
            }
        }
    }
    let mut out = vec!["SET standard_conforming_strings = on".to_owned()];
    let schemas: BTreeSet<&str> = manifest
        .models
        .iter()
        .filter_map(|m| m.schema.as_deref())
        .collect();
    for s in schemas {
        out.push(format!("CREATE SCHEMA IF NOT EXISTS {}", quote(s)));
    }
    for e in &manifest.extensions {
        out.push(format!("CREATE EXTENSION IF NOT EXISTS {}", quote(e)));
    }
    // An enum column's type, from its labels (step 28's manifest), once.
    let mut enums = BTreeSet::new();
    for model in &manifest.models {
        for c in &model.columns {
            if c.labels.is_empty() {
                continue;
            }
            let ty = c.sql_type.trim_end_matches("[]").to_owned();
            if enums.insert(ty.clone()) {
                let labels: Vec<String> = c.labels.iter().map(|l| literal(l)).collect();
                out.push(format!("CREATE TYPE {ty} AS ENUM ({})", labels.join(", ")));
            }
        }
    }
    let mut later = Vec::new();
    for model in &manifest.models {
        let table = table_name(model);
        let mut items: Vec<String> = model.columns.iter().map(column_ddl).collect();
        if !model.primary_key.is_empty() {
            let pk: Vec<String> = model.primary_key.iter().map(|c| quote(c)).collect();
            items.push(format!("PRIMARY KEY ({})", pk.join(", ")));
        }
        for c in &model.constraints {
            let item = format!("CONSTRAINT {} {}", quote(&c.name), c.definition);
            if c.kind == ConstraintKind::ForeignKey {
                // After every table exists, so a key can reference any.
                later.push(format!("ALTER TABLE {table} ADD {item}"));
            } else {
                items.push(item);
            }
        }
        let with = model
            .storage
            .as_ref()
            .map(|s| format!(" WITH ({s})"))
            .unwrap_or_default();
        out.push(format!("CREATE TABLE {table} ({}){with}", items.join(", ")));
        for i in &model.indexes {
            let mut s = format!(
                "CREATE {}INDEX {} ON {table} USING {} ({})",
                if i.unique { "UNIQUE " } else { "" },
                quote(&i.name),
                i.method,
                i.key
            );
            if let Some(inc) = &i.include {
                s.push_str(&format!(" INCLUDE ({inc})"));
            }
            if i.nulls_not_distinct {
                s.push_str(" NULLS NOT DISTINCT");
            }
            if let Some(p) = &i.predicate {
                s.push_str(&format!(" WHERE {p}"));
            }
            later.push(s);
        }
        if let Some(c) = &model.comment {
            later.push(format!("COMMENT ON TABLE {table} IS {}", literal(c)));
        }
        for c in &model.columns {
            if let Some(t) = &c.comment {
                later.push(format!(
                    "COMMENT ON COLUMN {table}.{} IS {}",
                    quote(&c.name),
                    literal(t)
                ));
            }
        }
    }
    out.extend(later);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use morm_core::meta::{ColumnMeta, ModelMeta};

    const fn col(name: &'static str, default: Option<&'static str>) -> ColumnMeta {
        ColumnMeta {
            name,
            field: name,
            sql_type: "integer",
            nullable: true,
            default,
            identity: false,
            generated: None,
            was: &[],
            comment: None,
            labels: &[],
            secret: false,
            decimal: false,
        }
    }

    fn manifest(columns: &'static [ColumnMeta]) -> Manifest {
        let meta = Box::leak(Box::new(ModelMeta {
            rust_name: "Thing",
            schema: None,
            table: "thing",
            columns,
            primary_key: &[],
            indexes: &[],
            constraints: &[],
            was: &[],
            comment: None,
            extensions: &[],
            storage: None,
        }));
        Manifest::new("/m", &[meta], &[])
    }

    // covers: R-0545
    #[test]
    fn a_default_is_wrapped_and_a_bad_one_is_refused_naming_the_model_and_field() {
        const OK: &[ColumnMeta] = &[col("a", Some("5 -- five")), col("b", Some("7"))];
        let ddl = model_ddl(&manifest(OK)).unwrap();
        assert_eq!(ddl[0], "SET standard_conforming_strings = on");
        assert!(
            ddl.iter()
                .any(|s| s
                    .contains("\"a\" integer DEFAULT (5 -- five\n), \"b\" integer DEFAULT (7\n)")),
            "{ddl:?}"
        );
        const BAD: &[ColumnMeta] = &[col("a", Some("1")), col("y", Some("1), y int DEFAULT (2"))];
        let e = model_ddl(&manifest(BAD)).unwrap_err();
        let message = e.to_string();
        assert!(message.contains("Thing.y"), "{message}");
        assert!(matches!(e, Error::Default { ref model, ref field, .. }
            if model == "Thing" && field == "y"));
    }

    // covers: R-0543
    #[test]
    fn names_are_fresh_and_hold_when_they_were_made() {
        let a = fresh_name(1_800_000_000);
        let b = fresh_name(1_800_000_000);
        assert_ne!(a, b);
        assert!(a.starts_with(PREFIX) && a.len() == PREFIX.len() + 16);
        assert!(a.starts_with("morm_scratch_6b49d200"), "{a}");
        assert_eq!(made_at(&a), Some(1_800_000_000));
        for other in [
            "morm_scratch_6b49d20000000",
            "morm_scratch_6B49D20000000000",
            "morm_scratch_6b49d2000000000g",
            "morm_scratch_6b49d200000000000",
            "other_6b49d20000000000",
        ] {
            assert_eq!(made_at(other), None, "{other}");
        }
    }
}
