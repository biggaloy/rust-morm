//! Scratch databases (R-0543): `makemigrations` never touches staging or
//! production. It replays the migration chain into temporary database A
//! (R-0544), creates the models in temporary database B (R-0545), and reads
//! both through the same catalog queries into the [`Schema`] IR (R-0546).
//!
//! The scratch server is `[migrations] scratch_url`, `MORM_SCRATCH_URL`, a
//! Postgres where the role can `CREATE DATABASE` (R-0918). Each temporary
//! database is created from `template0`, so nothing a server's `template1`
//! holds reads into either, under a name of its own, `morm_scratch_` and 16
//! hex digits, and dropped with `WITH (FORCE)` when it's done.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use morm_core::config::{Config, Connection};
use morm_core::manifest::{Column as ModelColumn, Manifest, Model};
use morm_core::meta::ConstraintKind;

use crate::connect::{Connector, Session};
use crate::error::{Error, Result};
use crate::schema::Schema;

/// The prefix of every temporary database's name.
pub const PREFIX: &str = "morm_scratch_";

/// One migration of a chain, as replayed into database A: its id and its
/// up SQL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainMigration {
    /// The migration's id.
    pub id: String,
    /// Its up SQL, run as one script.
    pub up: String,
}

/// The scratch server, from a URL given on its own: every part of it,
/// `sslmode` among them, comes from that URL (R-1277), and TCP gets TLS by
/// default, which the engine always carries (R-1286).
#[derive(Debug)]
pub struct Scratch {
    connector: Connector,
}

impl Scratch {
    /// The scratch server `connection` reaches.
    pub fn new(connection: Connection) -> Result<Scratch> {
        Ok(Scratch {
            connector: Connector::new(connection)?,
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

    /// Creates a temporary database and connects to it.
    pub async fn create(&self) -> Result<ScratchDb> {
        let admin = self.connector.open().await?;
        let name = fresh_name();
        let sql = format!("CREATE DATABASE {} TEMPLATE template0", quote(&name));
        if let Err(e) = admin.client().batch_execute(&sql).await {
            return Err(Error::ScratchRefused(Box::new(e)));
        }
        let mut connection = self.connector.connection().clone();
        connection.name = Some(name.clone());
        let opened = async { Connector::new(connection)?.open().await }.await;
        match opened {
            Ok(session) => Ok(ScratchDb {
                name,
                admin,
                session,
            }),
            Err(e) => {
                let _ = drop_database(&admin, &name).await;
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
}

/// A temporary database: a session on it, and one on the server's own
/// database that drops it.
#[derive(Debug)]
pub struct ScratchDb {
    name: String,
    admin: Session,
    session: Session,
}

impl ScratchDb {
    /// Its name.
    pub fn name(&self) -> &str {
        &self.name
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
        &self.admin
    }

    /// Replays `chain` into it, each migration's up SQL in order (R-0544).
    pub async fn replay(&self, chain: &[ChainMigration]) -> Result<()> {
        for migration in chain {
            if let Err(e) = self.session.client().batch_execute(&migration.up).await {
                return Err(Error::Replay {
                    migration: migration.id.clone(),
                    source: Box::new(e),
                });
            }
        }
        Ok(())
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

    /// Closes its session and drops it.
    pub async fn drop(self) -> Result<()> {
        let ScratchDb {
            name,
            admin,
            session,
        } = self;
        session.close().await;
        let dropped = drop_database(&admin, &name).await;
        admin.close().await;
        dropped
    }
}

async fn drop_database(admin: &Session, name: &str) -> Result<()> {
    admin
        .client()
        .batch_execute(&format!(
            "DROP DATABASE IF EXISTS {} WITH (FORCE)",
            quote(name)
        ))
        .await?;
    Ok(())
}

/// A name no other run uses: the clock, the process and a counter, hashed
/// to 16 hex digits.
fn fresh_name() -> String {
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
    format!("{PREFIX}{x:016x}")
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
/// checking every default (R-0545). The first sets
/// `standard_conforming_strings = on`, which the check reads the defaults
/// under.
pub(crate) fn model_ddl(manifest: &Manifest) -> Result<Vec<String>> {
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

    #[test]
    fn names_are_fresh() {
        let a = fresh_name();
        let b = fresh_name();
        assert_ne!(a, b);
        assert!(a.starts_with(PREFIX) && a.len() == PREFIX.len() + 16);
    }
}
