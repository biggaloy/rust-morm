//! The manifest: what `morm-mgr` prints as JSON and `morm-admin` reads
//! (R-0045, R-0046, step 28).
//!
//! `morm-mgr` collects every model's [`ModelMeta`] and every `sql!` query's
//! [`QueryMeta`] that registered itself in its build, makes a [`Manifest`]
//! from them with [`Manifest::new`] and prints [`Manifest::to_json`].
//! `morm-admin`, which never links the user's models, reads it back with
//! [`Manifest::from_json`]. The JSON is versioned by its `format`; a reader
//! refuses any format but [`FORMAT`].
//!
//! The JSON is one object: `format`, `mgr_dir`, then `models`, `extensions`
//! and `queries`, each field named as in these types. A missing value is `null`,
//! a list is an array, and a constraint's kind and a parameter's kind are
//! the snake_case names of their variants.

use std::fmt;

use crate::json::{self, Value};
use crate::meta::{
    ColumnMeta, ConstraintKind, ConstraintMeta, IndexMeta, ModelMeta, ParamKind, ParamMeta,
    QueryMeta,
};

/// The manifest format this morm writes and reads.
pub const FORMAT: u32 = 1;

/// The exit code of a `morm-mgr` built without `--cfg morm_mgr`, which has
/// no manifest to print. `morm-admin` reads it as "the flag didn't reach the
/// build".
pub const NO_CFG_EXIT: u8 = 3;

/// Everything `morm-mgr` found registered in its build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    /// The format, [`FORMAT`].
    pub format: u32,
    /// The directory of the `morm-mgr` package that printed it, as cargo
    /// gave it when building: `morm-admin` refuses a manifest from any other
    /// package's `morm-mgr`.
    pub mgr_dir: String,
    /// The models, by schema, then table, then Rust name.
    pub models: Vec<Model>,
    /// Every extension a model needs, sorted, each once.
    pub extensions: Vec<String>,
    /// The `sql!` queries, by file, line and column.
    pub queries: Vec<Query>,
}

/// One model: [`ModelMeta`], owned.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Model {
    /// The Rust type's name.
    pub rust_name: String,
    /// The schema, or `None` for the connection's `search_path`.
    pub schema: Option<String>,
    /// The table.
    pub table: String,
    /// The columns, in the model's order.
    pub columns: Vec<Column>,
    /// The primary key's columns, in key order.
    pub primary_key: Vec<String>,
    /// The indexes.
    pub indexes: Vec<Index>,
    /// The constraints other than the primary key and `NOT NULL`.
    pub constraints: Vec<Constraint>,
    /// Names the table had before, newest first.
    pub was: Vec<String>,
    /// The table's comment.
    pub comment: Option<String>,
    /// The extensions the model needs.
    pub extensions: Vec<String>,
    /// The table's storage settings.
    pub storage: Option<String>,
}

/// One column: [`ColumnMeta`], owned.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Column {
    /// The column's name.
    pub name: String,
    /// The Rust field it's read into.
    pub field: String,
    /// Its SQL type.
    pub sql_type: String,
    /// Whether it may hold `NULL`.
    pub nullable: bool,
    /// Its default, as SQL text.
    pub default: Option<String>,
    /// Whether it's an identity column.
    pub identity: bool,
    /// A generated column's expression.
    pub generated: Option<String>,
    /// Names the column had before, newest first.
    pub was: Vec<String>,
    /// The column's comment.
    pub comment: Option<String>,
    /// An enum column's labels, in order.
    pub labels: Vec<String>,
    /// Whether it's `#[col(secret)]`.
    pub secret: bool,
    /// Whether its field is a `Decimal`, or a list or `Option` of one.
    pub decimal: bool,
}

/// One index: [`IndexMeta`], owned.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Index {
    /// Its name.
    pub name: String,
    /// Its key, as SQL text.
    pub key: String,
    /// Whether it's unique.
    pub unique: bool,
    /// Its access method.
    pub method: String,
    /// A partial index's condition.
    pub predicate: Option<String>,
    /// A covering index's extra columns.
    pub include: Option<String>,
    /// `NULLS NOT DISTINCT`.
    pub nulls_not_distinct: bool,
}

/// One constraint: [`ConstraintMeta`], owned.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Constraint {
    /// Its name.
    pub name: String,
    /// Its kind.
    pub kind: ConstraintKind,
    /// Its definition, as SQL text after the name.
    pub definition: String,
}

/// One `sql!` query: [`QueryMeta`], owned.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Query {
    /// Its text, every cast written in.
    pub text: String,
    /// The file it's written in.
    pub file: String,
    /// Its line.
    pub line: u32,
    /// Its column.
    pub column: u32,
    /// Its parameters, in number order.
    pub params: Vec<Param>,
}

/// One parameter of a [`Query`]: [`ParamMeta`], owned.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Param {
    /// Its number.
    pub number: u32,
    /// How it's bound.
    pub kind: ParamKind,
    /// Its cast.
    pub cast: String,
    /// The model whose field binds it; `None` for a free parameter.
    pub model: Option<String>,
    /// That field's column; `None` for a free parameter.
    pub column: Option<String>,
    /// Its `${..}` source.
    pub source: String,
}

/// Why [`Manifest::from_json`] refused its input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestError {
    message: String,
}

impl ManifestError {
    fn new(message: impl Into<String>) -> Self {
        ManifestError {
            message: message.into(),
        }
    }
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ManifestError {}

fn owned(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

fn opt(s: Option<&str>) -> Option<String> {
    s.map(str::to_owned)
}

impl From<&ModelMeta> for Model {
    fn from(m: &ModelMeta) -> Self {
        Model {
            rust_name: m.rust_name.to_owned(),
            schema: opt(m.schema),
            table: m.table.to_owned(),
            columns: m.columns.iter().map(Column::from).collect(),
            primary_key: owned(m.primary_key),
            indexes: m.indexes.iter().map(Index::from).collect(),
            constraints: m.constraints.iter().map(Constraint::from).collect(),
            was: owned(m.was),
            comment: opt(m.comment),
            extensions: owned(m.extensions),
            storage: opt(m.storage),
        }
    }
}

impl From<&ColumnMeta> for Column {
    fn from(c: &ColumnMeta) -> Self {
        Column {
            name: c.name.to_owned(),
            field: c.field.to_owned(),
            sql_type: c.sql_type.to_owned(),
            nullable: c.nullable,
            default: opt(c.default),
            identity: c.identity,
            generated: opt(c.generated),
            was: owned(c.was),
            comment: opt(c.comment),
            labels: owned(c.labels),
            secret: c.secret,
            decimal: c.decimal,
        }
    }
}

impl From<&IndexMeta> for Index {
    fn from(i: &IndexMeta) -> Self {
        Index {
            name: i.name.to_owned(),
            key: i.key.to_owned(),
            unique: i.unique,
            method: i.method.to_owned(),
            predicate: opt(i.predicate),
            include: opt(i.include),
            nulls_not_distinct: i.nulls_not_distinct,
        }
    }
}

impl From<&ConstraintMeta> for Constraint {
    fn from(c: &ConstraintMeta) -> Self {
        Constraint {
            name: c.name.to_owned(),
            kind: c.kind,
            definition: c.definition.to_owned(),
        }
    }
}

impl From<&QueryMeta> for Query {
    fn from(q: &QueryMeta) -> Self {
        Query {
            text: q.text.to_owned(),
            file: q.file.to_owned(),
            line: q.line,
            column: q.column,
            params: q.params.iter().map(Param::from).collect(),
        }
    }
}

impl From<&ParamMeta> for Param {
    fn from(p: &ParamMeta) -> Self {
        Param {
            number: p.number,
            kind: p.kind,
            cast: p.cast.to_owned(),
            model: opt(p.model),
            column: opt(p.column),
            source: p.source.to_owned(),
        }
    }
}

fn constraint_kind_name(kind: ConstraintKind) -> &'static str {
    match kind {
        ConstraintKind::Unique => "unique",
        ConstraintKind::Check => "check",
        ConstraintKind::ForeignKey => "foreign_key",
        ConstraintKind::Exclude => "exclude",
    }
}

fn param_kind_name(kind: ParamKind) -> &'static str {
    match kind {
        ParamKind::Field => "field",
        ParamKind::FieldList => "field_list",
        ParamKind::Free => "free",
    }
}

impl Manifest {
    /// The manifest of what registered itself in the `morm-mgr` package at
    /// `mgr_dir`: models sorted by schema, table and Rust name, queries by
    /// file, line and column, each tie broken by every other field, so the
    /// output never depends on link order; and the extensions every model
    /// needs.
    pub fn new(mgr_dir: &str, models: &[&ModelMeta], queries: &[&QueryMeta]) -> Manifest {
        let mut models: Vec<Model> = models.iter().map(|m| Model::from(*m)).collect();
        models.sort_by(|a, b| {
            (&a.schema, &a.table, &a.rust_name)
                .cmp(&(&b.schema, &b.table, &b.rust_name))
                .then_with(|| a.cmp(b))
        });
        let mut queries: Vec<Query> = queries.iter().map(|q| Query::from(*q)).collect();
        queries.sort_by(|a, b| {
            (&a.file, a.line, a.column)
                .cmp(&(&b.file, b.line, b.column))
                .then_with(|| a.cmp(b))
        });
        let mut extensions: Vec<String> = models
            .iter()
            .flat_map(|m| m.extensions.iter().cloned())
            .collect();
        extensions.sort();
        extensions.dedup();
        Manifest {
            format: FORMAT,
            mgr_dir: mgr_dir.to_owned(),
            models,
            extensions,
            queries,
        }
    }

    /// The manifest as JSON, one line of it, keys in a fixed order.
    pub fn to_json(&self) -> String {
        let mut w = Writer(String::new());
        w.open('{');
        w.key("format");
        w.0.push_str(&self.format.to_string());
        w.key("mgr_dir");
        w.str(&self.mgr_dir);
        w.key("models");
        w.list(&self.models, |w, m| {
            w.open('{');
            w.key("rust_name");
            w.str(&m.rust_name);
            w.key("schema");
            w.opt(m.schema.as_deref());
            w.key("table");
            w.str(&m.table);
            w.key("columns");
            w.list(&m.columns, |w, c| {
                w.open('{');
                w.key("name");
                w.str(&c.name);
                w.key("field");
                w.str(&c.field);
                w.key("sql_type");
                w.str(&c.sql_type);
                w.key("nullable");
                w.bool(c.nullable);
                w.key("default");
                w.opt(c.default.as_deref());
                w.key("identity");
                w.bool(c.identity);
                w.key("generated");
                w.opt(c.generated.as_deref());
                w.key("was");
                w.strs(&c.was);
                w.key("comment");
                w.opt(c.comment.as_deref());
                w.key("labels");
                w.strs(&c.labels);
                w.key("secret");
                w.bool(c.secret);
                w.key("decimal");
                w.bool(c.decimal);
                w.close('}');
            });
            w.key("primary_key");
            w.strs(&m.primary_key);
            w.key("indexes");
            w.list(&m.indexes, |w, i| {
                w.open('{');
                w.key("name");
                w.str(&i.name);
                w.key("key");
                w.str(&i.key);
                w.key("unique");
                w.bool(i.unique);
                w.key("method");
                w.str(&i.method);
                w.key("predicate");
                w.opt(i.predicate.as_deref());
                w.key("include");
                w.opt(i.include.as_deref());
                w.key("nulls_not_distinct");
                w.bool(i.nulls_not_distinct);
                w.close('}');
            });
            w.key("constraints");
            w.list(&m.constraints, |w, c| {
                w.open('{');
                w.key("name");
                w.str(&c.name);
                w.key("kind");
                w.str(constraint_kind_name(c.kind));
                w.key("definition");
                w.str(&c.definition);
                w.close('}');
            });
            w.key("was");
            w.strs(&m.was);
            w.key("comment");
            w.opt(m.comment.as_deref());
            w.key("extensions");
            w.strs(&m.extensions);
            w.key("storage");
            w.opt(m.storage.as_deref());
            w.close('}');
        });
        w.key("extensions");
        w.strs(&self.extensions);
        w.key("queries");
        w.list(&self.queries, |w, q| {
            w.open('{');
            w.key("text");
            w.str(&q.text);
            w.key("file");
            w.str(&q.file);
            w.key("line");
            w.0.push_str(&q.line.to_string());
            w.key("column");
            w.0.push_str(&q.column.to_string());
            w.key("params");
            w.list(&q.params, |w, p| {
                w.open('{');
                w.key("number");
                w.0.push_str(&p.number.to_string());
                w.key("kind");
                w.str(param_kind_name(p.kind));
                w.key("cast");
                w.str(&p.cast);
                w.key("model");
                w.opt(p.model.as_deref());
                w.key("column");
                w.opt(p.column.as_deref());
                w.key("source");
                w.str(&p.source);
                w.close('}');
            });
            w.close('}');
        });
        w.close('}');
        w.0
    }

    /// Reads a manifest `morm-mgr` printed. Refuses a format other than
    /// [`FORMAT`], naming both, so a `morm-mgr` built against another morm
    /// is never misread, and any key that's missing, unknown or of the wrong
    /// type, naming its path.
    pub fn from_json(text: &str) -> Result<Manifest, ManifestError> {
        let value = json::parse(text).map_err(|e| ManifestError::new(format!("manifest: {e}")))?;
        let root = Obj::new(&value, "manifest")?;
        let format = root.u32("format")?;
        if format != FORMAT {
            return Err(ManifestError::new(format!(
                "manifest: format {format}, but this morm-admin reads format {FORMAT}: \
                 build morm-mgr against the morm version morm-admin comes with"
            )));
        }
        let mgr_dir = root.str("mgr_dir")?;
        let models = root.list("models", |m| {
            Ok(Model {
                rust_name: m.str("rust_name")?,
                schema: m.opt("schema")?,
                table: m.str("table")?,
                columns: m.list("columns", |c| {
                    Ok(Column {
                        name: c.str("name")?,
                        field: c.str("field")?,
                        sql_type: c.str("sql_type")?,
                        nullable: c.bool("nullable")?,
                        default: c.opt("default")?,
                        identity: c.bool("identity")?,
                        generated: c.opt("generated")?,
                        was: c.strs("was")?,
                        comment: c.opt("comment")?,
                        labels: c.strs("labels")?,
                        secret: c.bool("secret")?,
                        decimal: c.bool("decimal")?,
                    })
                })?,
                primary_key: m.strs("primary_key")?,
                indexes: m.list("indexes", |i| {
                    Ok(Index {
                        name: i.str("name")?,
                        key: i.str("key")?,
                        unique: i.bool("unique")?,
                        method: i.str("method")?,
                        predicate: i.opt("predicate")?,
                        include: i.opt("include")?,
                        nulls_not_distinct: i.bool("nulls_not_distinct")?,
                    })
                })?,
                constraints: m.list("constraints", |c| {
                    let kind = c.str("kind")?;
                    let kind = [
                        ConstraintKind::Unique,
                        ConstraintKind::Check,
                        ConstraintKind::ForeignKey,
                        ConstraintKind::Exclude,
                    ]
                    .into_iter()
                    .find(|k| constraint_kind_name(*k) == kind)
                    .ok_or_else(|| c.bad("kind", "a constraint kind"))?;
                    Ok(Constraint {
                        name: c.str("name")?,
                        kind,
                        definition: c.str("definition")?,
                    })
                })?,
                was: m.strs("was")?,
                comment: m.opt("comment")?,
                extensions: m.strs("extensions")?,
                storage: m.opt("storage")?,
            })
        })?;
        let extensions = root.strs("extensions")?;
        let queries = root.list("queries", |q| {
            Ok(Query {
                text: q.str("text")?,
                file: q.str("file")?,
                line: q.u32("line")?,
                column: q.u32("column")?,
                params: q.list("params", |p| {
                    let kind = p.str("kind")?;
                    let kind = [ParamKind::Field, ParamKind::FieldList, ParamKind::Free]
                        .into_iter()
                        .find(|k| param_kind_name(*k) == kind)
                        .ok_or_else(|| p.bad("kind", "a parameter kind"))?;
                    Ok(Param {
                        number: p.u32("number")?,
                        kind,
                        cast: p.str("cast")?,
                        model: p.opt("model")?,
                        column: p.opt("column")?,
                        source: p.str("source")?,
                    })
                })?,
            })
        })?;
        root.done(&["format", "mgr_dir", "models", "extensions", "queries"])?;
        Ok(Manifest {
            format,
            mgr_dir,
            models,
            extensions,
            queries,
        })
    }
}

/// Builds the JSON text, with commas between the items of each level.
struct Writer(String);

impl Writer {
    fn open(&mut self, c: char) {
        self.0.push(c);
    }

    fn close(&mut self, c: char) {
        self.0.push(c);
    }

    fn sep(&mut self) {
        if !matches!(self.0.chars().last(), Some('{' | '[') | None) {
            self.0.push(',');
        }
    }

    fn key(&mut self, k: &str) {
        self.sep();
        json::write_str(&mut self.0, k);
        self.0.push(':');
    }

    fn str(&mut self, s: &str) {
        json::write_str(&mut self.0, s);
    }

    fn opt(&mut self, s: Option<&str>) {
        match s {
            Some(s) => self.str(s),
            None => self.0.push_str("null"),
        }
    }

    fn bool(&mut self, b: bool) {
        self.0.push_str(if b { "true" } else { "false" });
    }

    fn strs(&mut self, list: &[String]) {
        self.list(list, |w, s| w.str(s));
    }

    fn list<T>(&mut self, items: &[T], mut item: impl FnMut(&mut Self, &T)) {
        self.open('[');
        for i in items {
            self.sep();
            item(self, i);
        }
        self.close(']');
    }
}

/// One JSON object being read, with its path for error messages. Every key
/// must be read exactly as the format names it, and once: [`Obj::new`]
/// refuses a key written twice, whose meaning JSON leaves open, and
/// [`Obj::done`] any key the format doesn't name.
struct Obj<'v> {
    fields: &'v [(String, Value)],
    path: String,
}

impl<'v> Obj<'v> {
    fn new(value: &'v Value, path: &str) -> Result<Self, ManifestError> {
        match value {
            Value::Object(fields) => {
                for (n, (k, _)) in fields.iter().enumerate() {
                    if fields[..n].iter().any(|(earlier, _)| earlier == k) {
                        return Err(ManifestError::new(format!("{path}.{k}: written twice")));
                    }
                }
                Ok(Obj {
                    fields,
                    path: path.to_owned(),
                })
            }
            _ => Err(ManifestError::new(format!("{path}: not an object"))),
        }
    }

    fn bad(&self, key: &str, want: &str) -> ManifestError {
        ManifestError::new(format!("{}.{key}: not {want}", self.path))
    }

    fn get(&self, key: &str) -> Result<&'v Value, ManifestError> {
        self.fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
            .ok_or_else(|| ManifestError::new(format!("{}.{key}: missing", self.path)))
    }

    fn str(&self, key: &str) -> Result<String, ManifestError> {
        self.get(key)?
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| self.bad(key, "a string"))
    }

    fn opt(&self, key: &str) -> Result<Option<String>, ManifestError> {
        match self.get(key)? {
            Value::Null => Ok(None),
            Value::String(s) => Ok(Some(s.clone())),
            _ => Err(self.bad(key, "a string or null")),
        }
    }

    fn bool(&self, key: &str) -> Result<bool, ManifestError> {
        self.get(key)?
            .as_bool()
            .ok_or_else(|| self.bad(key, "true or false"))
    }

    fn u32(&self, key: &str) -> Result<u32, ManifestError> {
        self.get(key)?
            .as_u32()
            .ok_or_else(|| self.bad(key, "a whole number from 0 to 4294967295"))
    }

    fn strs(&self, key: &str) -> Result<Vec<String>, ManifestError> {
        let items = self
            .get(key)?
            .as_array()
            .ok_or_else(|| self.bad(key, "an array"))?;
        items
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| self.bad(key, "an array of strings"))
            })
            .collect()
    }

    fn list<T>(
        &self,
        key: &str,
        item: impl Fn(&Obj<'v>) -> Result<T, ManifestError>,
    ) -> Result<Vec<T>, ManifestError> {
        let items = self
            .get(key)?
            .as_array()
            .ok_or_else(|| self.bad(key, "an array"))?;
        items
            .iter()
            .enumerate()
            .map(|(n, v)| {
                let obj = Obj::new(v, &format!("{}.{key}[{n}]", self.path))?;
                let out = item(&obj)?;
                obj.done(
                    KEYS.iter()
                        .find(|(k, _)| *k == key)
                        .map_or(&[], |(_, v)| *v),
                )?;
                Ok(out)
            })
            .collect()
    }

    /// Refuses a key that isn't one of `known`.
    fn done(&self, known: &[&str]) -> Result<(), ManifestError> {
        match self
            .fields
            .iter()
            .find(|(k, _)| !known.contains(&k.as_str()))
        {
            Some((k, _)) => Err(ManifestError::new(format!(
                "{}.{k}: not a key of manifest format {FORMAT}",
                self.path
            ))),
            None => Ok(()),
        }
    }
}

/// The keys of each kind of object, by the list that holds it, for
/// [`Obj::done`]; [`Manifest::from_json`] names the root's.
const KEYS: &[(&str, &[&str])] = &[
    (
        "models",
        &[
            "rust_name",
            "schema",
            "table",
            "columns",
            "primary_key",
            "indexes",
            "constraints",
            "was",
            "comment",
            "extensions",
            "storage",
        ],
    ),
    (
        "columns",
        &[
            "name",
            "field",
            "sql_type",
            "nullable",
            "default",
            "identity",
            "generated",
            "was",
            "comment",
            "labels",
            "secret",
            "decimal",
        ],
    ),
    (
        "indexes",
        &[
            "name",
            "key",
            "unique",
            "method",
            "predicate",
            "include",
            "nulls_not_distinct",
        ],
    ),
    ("constraints", &["name", "kind", "definition"]),
    ("queries", &["text", "file", "line", "column", "params"]),
    (
        "params",
        &["number", "kind", "cast", "model", "column", "source"],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    const USER: ModelMeta = ModelMeta {
        rust_name: "User",
        schema: Some("app"),
        table: "user",
        columns: &[
            ColumnMeta {
                name: "id",
                field: "id",
                sql_type: "int8",
                nullable: false,
                default: None,
                identity: true,
                generated: None,
                was: &[],
                comment: None,
                labels: &[],
                secret: false,
                decimal: false,
            },
            ColumnMeta {
                name: "mood",
                field: "mood",
                sql_type: "mood",
                nullable: true,
                default: Some("'calm'"),
                identity: false,
                generated: None,
                was: &["feeling"],
                comment: Some("How they \"feel\".\nToday."),
                labels: &["calm", "cross"],
                secret: true,
                decimal: true,
            },
        ],
        primary_key: &["id"],
        indexes: &[IndexMeta {
            name: "user__IDX_mood",
            key: "\"mood\"",
            unique: false,
            method: "btree",
            predicate: Some("\"mood\" IS NOT NULL"),
            include: None,
            nulls_not_distinct: false,
        }],
        constraints: &[ConstraintMeta {
            name: "user__FK_team",
            kind: ConstraintKind::ForeignKey,
            definition: "FOREIGN KEY (\"team\") REFERENCES \"team\" (\"id\")",
        }],
        was: &["users"],
        comment: Some("People."),
        extensions: &["pg_trgm", "citext"],
        storage: Some("fillfactor=90"),
    };

    const TEAM: ModelMeta = ModelMeta {
        rust_name: "Team",
        schema: None,
        table: "team",
        columns: &[],
        primary_key: &[],
        indexes: &[],
        constraints: &[],
        was: &[],
        comment: None,
        extensions: &["citext"],
        storage: None,
    };

    const QUERY: QueryMeta = QueryMeta {
        text: "SELECT 1 WHERE \"id\" = ANY(($1::int8[])) AND $2::text <> ''",
        file: "src/a.rs",
        line: 7,
        column: 13,
        params: &[
            ParamMeta {
                number: 1,
                kind: ParamKind::FieldList,
                cast: "int8[]",
                model: Some("User"),
                column: Some("id"),
                source: "${ids: User::F.id[]}",
            },
            ParamMeta {
                number: 2,
                kind: ParamKind::Free,
                cast: "text",
                model: None,
                column: None,
                source: "${name}",
            },
        ],
    };

    const EARLIER: QueryMeta = QueryMeta {
        text: "SELECT 2",
        file: "src/a.rs",
        line: 3,
        column: 1,
        params: &[],
    };

    const DIR: &str = "/work/app/morm-mgr";

    // A manifest is sorted however its parts registered, keeps every
    // field, and reads back as it was written.
    // covers: R-0263, R-0427
    #[test]
    fn a_manifest_round_trips_through_json() {
        let m = Manifest::new(DIR, &[&USER, &TEAM], &[&QUERY, &EARLIER]);
        assert_eq!(m, Manifest::new(DIR, &[&TEAM, &USER], &[&EARLIER, &QUERY]));
        assert_eq!(m.format, FORMAT);
        assert_eq!(m.mgr_dir, DIR);
        // No schema sorts first.
        assert_eq!(m.models[0].table, "team");
        assert_eq!(m.models[1].columns[1].labels, ["calm", "cross"]);
        // The flags `lint` reads (R-0263, R-0427).
        assert!(m.models[1].columns[1].secret && m.models[1].columns[1].decimal);
        assert!(!m.models[1].columns[0].secret && !m.models[1].columns[0].decimal);
        assert_eq!(m.extensions, ["citext", "pg_trgm"]);
        assert_eq!(m.queries[0].line, 3);
        let json = m.to_json();
        assert!(
            json.starts_with("{\"format\":1,\"mgr_dir\":\"/work/app/morm-mgr\",\"models\":[{"),
            "{json}"
        );
        assert!(!json.contains('\n'));
        assert_eq!(Manifest::from_json(&json).unwrap(), m);
        let empty = Manifest::new(DIR, &[], &[]);
        assert_eq!(
            empty.to_json(),
            r#"{"format":1,"mgr_dir":"/work/app/morm-mgr","models":[],"extensions":[],"queries":[]}"#
        );
        assert_eq!(Manifest::from_json(&empty.to_json()).unwrap(), empty);
    }

    #[test]
    fn a_manifest_of_another_format_or_shape_is_refused() {
        let json = Manifest::new(DIR, &[&USER], &[&QUERY]).to_json();
        let err = |s: &str| Manifest::from_json(s).unwrap_err().to_string();
        assert!(
            err(&json.replacen("\"format\":1", "\"format\":2", 1))
                .contains("format 2, but this morm-admin reads format 1"),
        );
        assert_eq!(
            err(&json.replacen("\"nullable\":false", "\"nullable\":0", 1)),
            "manifest.models[0].columns[0].nullable: not true or false"
        );
        assert_eq!(
            err(&json.replacen("\"kind\":\"free\"", "\"kind\":\"loose\"", 1)),
            "manifest.queries[0].params[1].kind: not a parameter kind"
        );
        assert_eq!(
            err(&json.replacen("\"secret\":false,", "", 1)),
            "manifest.models[0].columns[0].secret: missing"
        );
        assert_eq!(
            err(&json.replacen("\"decimal\":false", "\"decimal\":\"no\"", 1)),
            "manifest.models[0].columns[0].decimal: not true or false"
        );
        assert_eq!(
            err(&json.replacen("\"labels\":[]", "\"tags\":[]", 1)),
            "manifest.models[0].columns[0].labels: missing"
        );
        assert_eq!(
            err(&json.replacen("\"storage\"", "\"extra\":1,\"storage\"", 1)),
            "manifest.models[0].extra: not a key of manifest format 1"
        );
        assert_eq!(
            err(&json.replacen("{", "{\"more\":[],", 1)),
            "manifest.more: not a key of manifest format 1"
        );
        assert_eq!(
            err(&json.replacen("\"mgr_dir\":", "\"dir\":", 1)),
            "manifest.mgr_dir: missing"
        );
        assert!(err("[]").contains("manifest: not an object"));
        assert!(err("{").starts_with("manifest: invalid JSON"));
    }

    // Two queries from one macro invocation share a file, line and column,
    // and two models of one name on one table share the sort key; every
    // other field breaks the tie, so registration order never shows.
    // covers: R-0046
    #[test]
    fn ties_are_broken_by_every_field_so_link_order_never_shows() {
        const A: QueryMeta = QueryMeta {
            text: "SELECT 1",
            ..EARLIER
        };
        const B: QueryMeta = QueryMeta {
            text: "SELECT 0",
            ..EARLIER
        };
        const C: QueryMeta = QueryMeta {
            params: &[ParamMeta {
                number: 1,
                kind: ParamKind::Free,
                cast: "int4",
                model: None,
                column: None,
                source: "${n}",
            }],
            ..B
        };
        const T1: ModelMeta = ModelMeta {
            comment: Some("one crate's"),
            ..TEAM
        };
        const T2: ModelMeta = ModelMeta {
            comment: Some("another's"),
            ..TEAM
        };
        let one = Manifest::new(DIR, &[&T1, &T2, &TEAM], &[&A, &B, &C]);
        let other = Manifest::new(DIR, &[&TEAM, &T2, &T1], &[&C, &B, &A]);
        assert_eq!(one.to_json(), other.to_json());
        let texts: Vec<_> = one.queries.iter().map(|q| q.text.as_str()).collect();
        assert_eq!(texts, ["SELECT 0", "SELECT 0", "SELECT 1"]);
        assert!(one.queries[0].params.is_empty());
        let comments: Vec<_> = one.models.iter().map(|m| m.comment.as_deref()).collect();
        assert_eq!(comments, [None, Some("another's"), Some("one crate's")]);
    }

    // A key written twice is refused, naming its path, at every level: the
    // writer never repeats one, and JSON leaves its meaning open.
    // covers: R-0046
    #[test]
    fn a_key_written_twice_is_refused() {
        let json = Manifest::new(DIR, &[&USER], &[&QUERY]).to_json();
        let err = |s: &str| Manifest::from_json(s).unwrap_err().to_string();
        assert_eq!(
            err(&json.replacen("\"format\":1", "\"format\":1,\"format\":2", 1)),
            "manifest.format: written twice"
        );
        assert_eq!(
            err(&json.replacen(
                "\"nullable\":false",
                "\"nullable\":false,\"nullable\":true",
                1
            )),
            "manifest.models[0].columns[0].nullable: written twice"
        );
        assert_eq!(
            err(&json.replacen("\"source\"", "\"cast\":\"int8\",\"source\"", 1)),
            "manifest.queries[0].params[0].cast: written twice"
        );
    }
}
