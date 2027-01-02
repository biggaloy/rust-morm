//! `makemigrations` on a real Postgres (step 32): the five-part proof,
//! decisions and their IDs, the files, exit codes, and the `min_postgres`
//! and extension checks.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use common::{run, user};
use morm_core::config::{Config, File};
use morm_core::manifest::Manifest;
use morm_core::meta::{ColumnMeta, ConstraintKind, ConstraintMeta, IndexMeta, ModelMeta};
use morm_migrate::decision::{Answers, Declared, Direction, Object};
use morm_migrate::files::{self, Meta};
use morm_migrate::fingerprint;
use morm_migrate::makemigrations::{
    Options, Outcome, Rebased, Status, Stopped, guarded, makemigrations, rebase_chain,
};
use morm_migrate::ops::{CommentTarget, Op, OpKind};
use morm_migrate::proof::{ProofCheck, RowRule};
use morm_migrate::schema::{QualifiedName, Schema};
use morm_migrate::scratch::Scratch;

fn leak(s: impl Into<String>) -> &'static str {
    Box::leak(s.into().into_boxed_str())
}

fn col(name: &str, sql_type: &str, nullable: bool) -> ColumnMeta {
    ColumnMeta {
        name: leak(name),
        field: leak(name),
        sql_type: leak(sql_type),
        nullable,
        default: None,
        identity: false,
        generated: None,
        was: &[],
        comment: None,
        labels: &[],
        secret: false,
        decimal: false,
    }
}

fn identity(mut c: ColumnMeta) -> ColumnMeta {
    c.identity = true;
    c
}

fn was(mut c: ColumnMeta, old: &str) -> ColumnMeta {
    c.was = Box::leak(vec![leak(old)].into_boxed_slice());
    c
}

fn labels(mut c: ColumnMeta, l: &[&str]) -> ColumnMeta {
    c.labels = Box::leak(
        l.iter()
            .map(|s| leak(*s))
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    c
}

fn default(mut c: ColumnMeta, d: &str) -> ColumnMeta {
    c.default = Some(leak(d));
    c
}

struct M {
    meta: ModelMeta,
}

fn model(table: &str, columns: Vec<ColumnMeta>) -> M {
    M {
        meta: ModelMeta {
            rust_name: leak(table),
            schema: None,
            table: leak(table),
            columns: Box::leak(columns.into_boxed_slice()),
            primary_key: &["id"],
            indexes: &[],
            constraints: &[],
            was: &[],
            comment: None,
            extensions: &[],
            storage: None,
        },
    }
}

impl M {
    fn schema(mut self, s: &str) -> M {
        self.meta.schema = Some(leak(s));
        self
    }
    fn extension(mut self, e: &str) -> M {
        self.meta.extensions = Box::leak(vec![leak(e)].into_boxed_slice());
        self
    }
    fn index(mut self, i: IndexMeta) -> M {
        self.meta.indexes = Box::leak(vec![i].into_boxed_slice());
        self
    }
    fn check(mut self, name: &str, definition: &str) -> M {
        self.meta.constraints = Box::leak(
            vec![ConstraintMeta {
                name: leak(name),
                kind: ConstraintKind::Check,
                definition: leak(definition),
            }]
            .into_boxed_slice(),
        );
        self
    }
    fn was(mut self, old: &str) -> M {
        self.meta.was = Box::leak(vec![leak(old)].into_boxed_slice());
        self
    }
}

fn manifest(models: Vec<M>) -> Manifest {
    let metas: Vec<&'static ModelMeta> = models
        .into_iter()
        .map(|m| &*Box::leak(Box::new(m.meta)))
        .collect();
    Manifest::new("/m", &metas, &[])
}

fn config_as(role: &str, toml: &str) -> Config {
    let text = format!(
        "[migrations]\nscratch_url = \"{}\"\n{toml}",
        common::socket_url(role)
    );
    let file = File {
        path: "morm.toml",
        text: &text,
    };
    morm_migrate::load_config_from(Some(file), &|_| None).unwrap()
}

fn config(toml: &str) -> Config {
    config_as(user(), toml)
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("morm-mm-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

async fn mm(config: &Config, dir: &Path, manifest: &Manifest, options: Options) -> Outcome {
    let scratch = Scratch::from_config(config).unwrap();
    let out = makemigrations(&scratch, config, manifest, dir, options).await;
    scratch.finish().await.unwrap();
    out.unwrap()
}

fn answered(list: &[&str]) -> Options {
    let mut answers = Answers::new();
    for a in list {
        answers.add(a).unwrap();
    }
    Options {
        answers,
        ..Options::default()
    }
}

fn plan(mut o: Options) -> Options {
    o.plan_only = true;
    o
}

/// A chain migration written by hand, with a valid checksum.
fn hand(dir: &Path, folder: &str, id: &str, parent: Option<&str>, up: &str, down: &str) {
    let mut meta = Meta {
        format: files::FORMAT,
        id: id.to_owned(),
        parent: parent.map(str::to_owned),
        phase: None,
        pg_major: 15,
        schema_before: String::new(),
        schema_after: String::new(),
        objects: Vec::new(),
        checksum: String::new(),
        decisions: Vec::new(),
        data_effect: "none".to_owned(),
        down_data_effect: "none".to_owned(),
        hand_written: false,
        op_data: morm_core::json::parse("{\"up\": [], \"down\": []}").unwrap(),
    };
    let up = format!("-- morm:step tx\n{up}\n");
    let down = format!("-- morm:step tx\n{down}\n");
    meta.checksum = files::checksum(&up, &down, &meta);
    files::write(dir, folder, &up, &down, &meta).unwrap();
}

fn read(dir: &Path) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for m in files::read_chain(dir).unwrap() {
        let f = |n: &str| std::fs::read_to_string(m.dir.join(n)).unwrap();
        out.push((f("up.sql"), f("down.sql"), f("meta.json")));
    }
    out
}

fn ids_of(o: &Outcome) -> Vec<String> {
    o.decisions.iter().map(|(d, _)| d.id.clone()).collect()
}

fn open_of(o: &Outcome, kind: &str) -> String {
    o.open()
        .find(|d| d.kind == kind)
        .unwrap_or_else(|| panic!("no open {kind} decision in {o:#?}"))
        .id
        .clone()
}

fn id_col() -> ColumnMeta {
    col("id", "bigint", false)
}

// The end-to-end check: a changed model writes byte-identical files on
// repeat runs, and a run whose proof fails writes nothing.
// covers: R-0589, R-0590, R-0591, R-0592, R-0595, R-0596, R-0949
#[tokio::test]
async fn a_changed_model_writes_the_same_files_and_a_failed_proof_none() {
    let cfg = config("");
    let dir = temp("e2e");
    let v1 = manifest(vec![model(
        "item",
        vec![identity(id_col()), col("name", "text", false)],
    )]);
    let first = mm(&cfg, &dir, &v1, Options::default()).await;
    assert!(matches!(first.status, Status::Written(_)), "{first:#?}");
    assert_eq!(first.exit_code(), 0);
    let again = mm(&cfg, &dir, &v1, Options::default()).await;
    assert_eq!(again.status, Status::NoChanges, "{again:#?}");

    let v2 = manifest(vec![model(
        "item",
        vec![
            identity(id_col()),
            col("name", "text", false),
            col("price", "numeric(12,2)", true),
            col("note", "character varying(20)", true),
        ],
    )]);
    let copy = temp("e2e-copy");
    std::fs::create_dir_all(&copy).unwrap();
    let only = files::read_chain(&dir).unwrap();
    let folder = only[0].dir.file_name().unwrap().to_owned();
    std::fs::create_dir(copy.join(&folder)).unwrap();
    for f in ["up.sql", "down.sql", "meta.json"] {
        std::fs::copy(only[0].dir.join(f), copy.join(&folder).join(f)).unwrap();
    }
    let named = |n: &str| Options {
        name: Some(n.to_owned()),
        ..Options::default()
    };
    // --plan proves and writes nothing.
    let planned = mm(&cfg, &dir, &v2, plan(named("add_price"))).await;
    assert_eq!(planned.status, Status::Planned, "{planned:#?}");
    assert_eq!(files::read_chain(&dir).unwrap().len(), 1);
    let a = mm(&cfg, &dir, &v2, named("add_price")).await;
    let b = mm(&cfg, &copy, &v2, named("add_price")).await;
    assert!(
        matches!(&a.status, Status::Written(p) if p.ends_with("0002_add_price")),
        "{a:#?}"
    );
    assert!(matches!(b.status, Status::Written(_)), "{b:#?}");
    let (ra, rb) = (read(&dir), read(&copy));
    assert_eq!(ra, rb, "byte-identical on a repeat run");
    assert!(
        ra[1].0.contains("ADD COLUMN \"price\" numeric(12,2)"),
        "{}",
        ra[1].0
    );
    assert!(ra[1].1.contains("DROP COLUMN"), "{}", ra[1].1);
    let chain = files::read_chain(&dir).unwrap();
    assert_eq!(
        chain[1].meta.parent.as_deref(),
        Some(chain[0].meta.id.as_str())
    );
    assert_eq!(chain[1].meta.schema_before, chain[0].meta.schema_after);
    assert_ne!(chain[1].meta.schema_before, chain[1].meta.schema_after);
    assert_eq!(chain[1].meta.format, 1);
    assert_eq!(chain[1].meta.data_effect, "none");
    // Its down drops the columns it added, with their values: lossy, as the
    // first one's, which drops the table (step 32's question 6).
    assert_eq!(chain[1].meta.down_data_effect, "lossy");
    assert_eq!(chain[0].meta.down_data_effect, "lossy");
    std::fs::remove_dir_all(&copy).unwrap();

    // A proof that fails: an op whose down doesn't put back what its up
    // changed, so the down doesn't return to the previous schema.
    let v3 = manifest(vec![model(
        "item",
        vec![
            identity(id_col()),
            col("name", "text", false),
            col("price", "numeric(12,2)", true),
            col("note", "character varying(20)", true),
            col("extra", "integer", true),
        ],
    )]);
    let broken = Options {
        extra_ops: Some(Arc::new(|_: &Schema| {
            vec![Op::new(OpKind::SetComment {
                target: CommentTarget::Table(QualifiedName::new("public", "item")),
                from: Some("not what it was".to_owned()),
                to: None,
            })]
        })),
        ..Options::default()
    };
    let failed = mm(&cfg, &dir, &v3, broken).await;
    assert_eq!(failed.status, Status::Refused, "{failed:#?}");
    assert_eq!(failed.exit_code(), 2);
    assert!(
        failed
            .refusals
            .iter()
            .any(|r| r.contains("the down doesn't return")),
        "{failed:#?}"
    );
    assert_eq!(files::read_chain(&dir).unwrap().len(), 2, "nothing written");
    std::fs::remove_dir_all(&dir).unwrap();
}

// Rows go in before the up and come back after up and down; a trigger the
// up breaks fails on the rows written after the up.
// covers: R-0593
#[tokio::test]
async fn rows_are_kept_through_up_and_down_and_a_broken_trigger_fails() {
    // R-0594: the widening's rewrite is a lint finding, accepted here.
    let cfg = config("[lint]\naccept = [\"table-rewrite:set_type public.t.n\"]\n");
    let dir = temp("rows");
    hand(
        &dir,
        "0001_init",
        "c0",
        None,
        "CREATE TYPE mood AS ENUM ('sad', 'ok', 'happy');
         CREATE TABLE t (id bigint PRIMARY KEY, n integer, m mood, s text NOT NULL);",
        "DROP TABLE t; DROP TYPE mood;",
    );
    // A widening keeps every value: the rows' checksums match.
    let wide = || {
        manifest(vec![model(
            "t",
            vec![
                id_col(),
                col("n", "bigint", true),
                labels(col("m", "public.mood", true), &["sad", "ok", "happy"]),
                col("s", "text", false),
            ],
        )])
    };
    // An op's own rows and checks: a value that must not appear, and an
    // enum column's rows hold its labels.
    let mut opts = plan(Options::default());
    opts.extra_ops = Some(Arc::new(|_: &Schema| {
        vec![
            Op::new(OpKind::SetComment {
                target: CommentTarget::Table(QualifiedName::new("public", "t")),
                from: None,
                to: None,
            })
            .with_rows(RowRule {
                table: QualifiedName::new("public", "t"),
                column: "s".to_owned(),
                must: vec!["'marked'".to_owned()],
                must_not: vec!["''".to_owned()],
            })
            .with_check(ProofCheck {
                sql:
                    "SELECT 'no marked row' WHERE NOT EXISTS (SELECT 1 FROM t WHERE s = 'marked') \
                      UNION ALL SELECT 'an empty s' WHERE EXISTS (SELECT 1 FROM t WHERE s = '') \
                      UNION ALL SELECT 'no happy row' WHERE NOT EXISTS \
                      (SELECT 1 FROM t WHERE m = 'happy') \
                      UNION ALL SELECT 'no big n' WHERE NOT EXISTS \
                      (SELECT 1 FROM t WHERE n = 2147483647)"
                        .to_owned(),
                subject: "the rows".to_owned(),
                opens: None,
            }),
        ]
    }));
    let out = mm(&cfg, &dir, &wide(), opts).await;
    assert_eq!(out.status, Status::Planned, "{out:#?}");

    // A check of an op's own that fails refuses, and one that opens a
    // decision leaves it open until it's answered.
    let failing = |opens: Option<Declared>| {
        let mut o = plan(Options::default());
        o.extra_ops = Some(Arc::new(move |_: &Schema| {
            vec![
                Op::new(OpKind::SetComment {
                    target: CommentTarget::Table(QualifiedName::new("public", "t")),
                    from: None,
                    to: None,
                })
                .with_check(ProofCheck {
                    sql: "SELECT 'always'".to_owned(),
                    subject: "an op's check".to_owned(),
                    opens: opens.clone(),
                }),
            ]
        }));
        o
    };
    let refused = mm(&cfg, &dir, &wide(), failing(None)).await;
    assert_eq!(refused.exit_code(), 2, "{refused:#?}");
    assert!(
        refused
            .refusals
            .iter()
            .any(|r| r.contains("an op's check: always"))
    );
    let decl = Declared {
        kind: "check".into(),
        object: Object::Table(QualifiedName::new("public", "t")),
        direction: Direction::Up,
        question: "go on?".into(),
        evidence: Vec::new(),
        options: vec!["yes".into(), "no".into()],
        refusing: vec!["no".into()],
    };
    let open = mm(&cfg, &dir, &wide(), failing(Some(decl.clone()))).await;
    assert_eq!(open.exit_code(), 3, "{open:#?}");
    let id = open_of(&open, "check");
    let mut o = failing(Some(decl.clone()));
    o.answers.add(&format!("{id}=yes")).unwrap();
    assert_eq!(mm(&cfg, &dir, &wide(), o).await.exit_code(), 0);
    let mut o = failing(Some(decl));
    o.answers.add(&format!("{id}=no")).unwrap();
    assert_eq!(mm(&cfg, &dir, &wide(), o).await.exit_code(), 2);

    // A narrowing that changes stored values: the rows don't come back.
    // A trigger that reads the column the up drops fails after the up.
    let dir2 = temp("rows-trigger");
    hand(
        &dir2,
        "0001_init",
        "c1",
        None,
        "CREATE TABLE t (id bigint PRIMARY KEY, a integer);
         CREATE FUNCTION f() RETURNS trigger LANGUAGE plpgsql AS
         $$ BEGIN IF NEW.a IS NULL THEN NEW.a := 0; END IF; RETURN NEW; END $$;
         CREATE TRIGGER g BEFORE INSERT OR UPDATE ON t FOR EACH ROW EXECUTE FUNCTION f();",
        "DROP TABLE t; DROP FUNCTION f();",
    );
    let dropped = manifest(vec![model("t", vec![id_col()])]);
    let open = mm(&cfg, &dir2, &dropped, plan(Options::default())).await;
    let lossy = open_of(&open, "lossy");
    let out = mm(
        &cfg,
        &dir2,
        &dropped,
        plan(answered(&[&format!("{lossy}=accept")])),
    )
    .await;
    assert_eq!(out.status, Status::Refused, "{out:#?}");
    assert!(
        out.refusals
            .iter()
            .any(|r| r.contains("after the up failed") && r.contains("public.t")),
        "{out:#?}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::remove_dir_all(&dir2).unwrap();
}

// T-0209: a refusal beside an open decision exits 2, answering the decision
// alone still exits 2, with the refusal fixed and the decision open it
// exits 3, and answered it exits 0. Step 30's checks hold too.
// covers: T-0209, R-0549, R-0588, R-0989, R-0587
#[tokio::test]
async fn a_refusal_and_an_open_decision_together() {
    // R-0594: giving a key identity reads the table under its lock, a lint
    // finding accepted here.
    let cfg =
        config("[lint]\naccept = [\"table-scan:replace_default_with_identity public.s.id\"]\n");
    let dir = temp("t0209");
    hand(
        &dir,
        "0001_init",
        "d0",
        None,
        "CREATE TABLE t (id bigint PRIMARY KEY, gone text);",
        "DROP TABLE t;",
    );
    let missing = || {
        manifest(vec![
            model("t", vec![id_col()]).extension("morm_no_such_ext"),
        ])
    };
    let fixed = || manifest(vec![model("t", vec![id_col()])]);
    // The run has both a refusal and an open decision, the drop of `gone`,
    // and exits 2. The refusal comes first: the models can't be built
    // without the extension, so the decision isn't built either, and the
    // user meets it once the extension is there, as the next run shows
    // (S32-12).
    let both = mm(&cfg, &dir, &missing(), Options::default()).await;
    assert_eq!(both.exit_code(), 2, "{both:#?}");
    assert!(
        both.refusals[0].contains("morm_no_such_ext") && both.refusals[0].contains("t need"),
        "{both:#?}"
    );
    assert!(both.decisions.is_empty(), "{both:#?}");
    let open = mm(&cfg, &dir, &fixed(), Options::default()).await;
    assert_eq!(open.exit_code(), 3, "{open:#?}");
    let lossy = open_of(&open, "lossy");
    let answer = format!("{lossy}=accept");
    let still = mm(&cfg, &dir, &missing(), answered(&[&answer])).await;
    assert_eq!(still.exit_code(), 2, "{still:#?}");
    assert_eq!(files::read_chain(&dir).unwrap().len(), 1, "nothing written");
    let done = mm(&cfg, &dir, &fixed(), answered(&[&answer])).await;
    assert_eq!(done.exit_code(), 0, "{done:#?}");
    let chain = files::read_chain(&dir).unwrap();
    assert_eq!(chain[1].meta.data_effect, "lossy");
    assert_eq!(chain[1].meta.down_data_effect, "none");
    assert_eq!(chain[1].meta.decisions[0].id, lossy);
    assert_eq!(chain[1].meta.decisions[0].direction, "up");
    std::fs::remove_dir_all(&dir).unwrap();

    // Step 30's checks: another table's default on a serial key's
    // sequence refuses the migration giving the key identity.
    let dir2 = temp("t0209-seq");
    hand(
        &dir2,
        "0001_init",
        "e0",
        None,
        "CREATE TABLE s (id serial PRIMARY KEY);
         CREATE TABLE u (id bigint PRIMARY KEY, n integer DEFAULT nextval('s_id_seq'));",
        "DROP TABLE u; DROP TABLE s;",
    );
    let ident = manifest(vec![
        model("s", vec![identity(col("id", "integer", false))]),
        model(
            "u",
            vec![
                id_col(),
                default(col("n", "integer", true), "nextval('s_id_seq'::regclass)"),
            ],
        ),
    ]);
    let refused = mm(&cfg, &dir2, &ident, Options::default()).await;
    assert_eq!(refused.exit_code(), 2, "{refused:#?}");
    let r = refused.refusals.join("\n");
    assert!(
        r.contains("s_id_seq") && r.contains("\"s\".\"id\"") && r.contains("column n of table u"),
        "{r}"
    );
    assert_eq!(files::read_chain(&dir2).unwrap().len(), 1);
    std::fs::remove_dir_all(&dir2).unwrap();

    // A migration that passes holds each op's checks under op_data, both
    // ways: serial to identity, and back is the down.
    let dir3 = temp("t0209-opdata");
    hand(
        &dir3,
        "0001_init",
        "f0",
        None,
        "CREATE TABLE s (id serial PRIMARY KEY);",
        "DROP TABLE s;",
    );
    let ident = manifest(vec![model(
        "s",
        vec![identity(col("id", "integer", false))],
    )]);
    let out = mm(&cfg, &dir3, &ident, Options::default()).await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");
    let m = &files::read_chain(&dir3).unwrap()[1].meta;
    let up = m.op_data.get("up").unwrap().as_array().unwrap();
    let down = m.op_data.get("down").unwrap().as_array().unwrap();
    for side in [up, down] {
        let checks = side[0].get("preflight").unwrap().as_array().unwrap();
        assert!(!checks.is_empty(), "{:?}", m.op_data);
        let text = morm_core::json::parse(&files_value(&checks[0])).unwrap();
        assert!(text.get("check").is_some());
    }
    std::fs::remove_dir_all(&dir3).unwrap();

    // Taking identity off a column holds its setting under op_data, and the
    // proof's down, which gives it back, passes.
    let dir4 = temp("t0209-drop-identity");
    hand(
        &dir4,
        "0001_init",
        "g0",
        None,
        "CREATE TABLE v (id bigint GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY);",
        "DROP TABLE v;",
    );
    let plain = manifest(vec![model("v", vec![id_col()])]);
    let out = mm(&cfg, &dir4, &plain, Options::default()).await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");
    let m = &files::read_chain(&dir4).unwrap()[1].meta;
    let up = m.op_data.get("up").unwrap().as_array().unwrap();
    let op = up
        .iter()
        .find(|o| o.get("name").unwrap().as_str() == Some("drop_identity"))
        .unwrap();
    let setting = op.get("stored_value").unwrap().as_str().unwrap();
    assert!(setting.starts_with("morm.next_"), "{setting}");
    let down = m.op_data.get("down").unwrap().as_array().unwrap();
    assert!(
        down.iter()
            .any(|o| o.get("given_value").unwrap().as_str() == Some(setting)),
        "{:?}",
        m.op_data
    );
    std::fs::remove_dir_all(&dir4).unwrap();
}

fn files_value(v: &morm_core::json::Value) -> String {
    let mut out = String::new();
    files::write_value(&mut out, v, 0);
    out
}

/// The chain T-0210 reads its objects from, with `body` for the plpgsql
/// function's body, `atomic` for the `BEGIN ATOMIC` one's, `ret` for the
/// `RETURN` one's, `view`, `def`, `chk` and `dchk` for the view, the
/// default, the table's check and the domain's.
fn objects_chain(dir: &Path, parts: [&str; 7]) {
    let [body, atomic, ret, view, def, chk, dchk] = parts;
    let _ = std::fs::remove_dir_all(dir);
    hand(
        dir,
        "0001_init",
        "h0",
        None,
        &format!(
            "CREATE SCHEMA app;
             CREATE TYPE app.ty AS (a integer);
             CREATE FUNCTION app.sf(app.ty, integer) RETURNS integer LANGUAGE plpgsql AS
             $f$ BEGIN {body}
             END $f$;
             CREATE FUNCTION public.\"a =b\"(integer) RETURNS integer LANGUAGE sql
             BEGIN ATOMIC SELECT $1 + {atomic}; END;
             CREATE FUNCTION app.r(integer) RETURNS integer LANGUAGE sql RETURN $1 * {ret};
             CREATE TABLE app.t (id bigint PRIMARY KEY, n integer DEFAULT {def},
               CONSTRAINT t_n CHECK (n > {chk}));
             CREATE VIEW app.v AS SELECT id, n + {view} AS m FROM app.t;
             CREATE DOMAIN app.d AS integer CONSTRAINT d_c CHECK (VALUE > {dchk});"
        ),
        "DROP SCHEMA app CASCADE; DROP FUNCTION public.\"a =b\"(integer);",
    );
}

fn objects_models() -> Manifest {
    let t = model("t", vec![id_col(), default(col("n", "integer", true), "0")])
        .schema("app")
        .check("t_n", "CHECK (n > 0)");
    manifest(vec![t, model("marker", vec![id_col()])])
}

fn t(name: &str) -> QualifiedName {
    QualifiedName::new("app", name)
}

/// The decisions T-0210's test-only op declares, in that order: the
/// plpgsql, BEGIN ATOMIC and RETURN functions, the view, the default, the
/// check and the domain's check, a list of two, the same list the other
/// way round, a list of three, and one on the down only.
fn declared() -> Vec<Declared> {
    let d = |kind: &'static str, object: Object, direction: Direction| Declared {
        kind: kind.into(),
        object,
        direction,
        question: "accept it?".into(),
        evidence: vec![("why".into(), "a test".to_owned())],
        options: vec!["accept".into(), "other".into()],
        refusing: Vec::new(),
    };
    let f = |schema: &str, name: &str, args: &str| Object::Function {
        schema: schema.to_owned(),
        name: name.to_owned(),
        arguments: args.to_owned(),
    };
    let sf = f("app", "sf", "app.ty, integer");
    let atomic = f("public", "a =b", "integer");
    let view = Object::View(t("v"));
    vec![
        d("fn", sf.clone(), Direction::Up),
        d("atomic", atomic.clone(), Direction::Up),
        d("ret", f("app", "r", "integer"), Direction::Up),
        d("view", view.clone(), Direction::Up),
        d(
            "default",
            Object::Default {
                table: t("t"),
                column: "n".to_owned(),
            },
            Direction::Up,
        ),
        d(
            "check",
            Object::Check {
                table: t("t"),
                name: "t_n".to_owned(),
            },
            Direction::Up,
        ),
        d(
            "domain",
            Object::DomainCheck {
                domain: t("d"),
                name: "d_c".to_owned(),
            },
            Direction::Up,
        ),
        d(
            "list2",
            Object::List(vec![sf.clone(), view.clone()]),
            Direction::Up,
        ),
        d(
            "list2r",
            Object::List(vec![view.clone(), sf.clone()]),
            Direction::Up,
        ),
        d("list3", Object::List(vec![sf, view, atomic]), Direction::Up),
        d("downonly", Object::Table(t("t")), Direction::Down),
    ]
}

fn with_declared(mut o: Options) -> Options {
    o.extra_ops = Some(Arc::new(|_: &Schema| {
        let mut op = Op::new(OpKind::SetComment {
            target: CommentTarget::Schema("app".to_owned()),
            from: None,
            to: None,
        });
        for d in declared() {
            op = op.with_decision(d);
        }
        vec![op]
    }));
    o
}

/// Each declared decision's ID, by kind, from a `--plan` run on `dir`.
async fn ids(cfg: &Config, dir: &Path) -> std::collections::BTreeMap<String, String> {
    let out = mm(
        cfg,
        dir,
        &objects_models(),
        with_declared(plan(Options::default())),
    )
    .await;
    assert_eq!(out.exit_code(), 3, "{out:#?}");
    out.decisions
        .iter()
        .map(|(d, _)| (d.kind.clone(), d.id.clone()))
        .collect()
}

fn hash(id: &str) -> &str {
    id.rsplit('/').next().unwrap()
}

const BASE: [&str; 7] = ["RETURN $1; -- note", "1", "2", "1", "0", "0", "0"];

// T-0210: decision IDs hold across runs and search_path settings, change
// with the object's source, and are answered by pasting what morm printed.
// covers: T-0210, R-1095, R-0587
#[tokio::test]
async fn decision_ids_hold_across_runs_and_change_with_their_source() {
    common::role("morm_mm_path", "LOGIN CREATEDB").await;
    run(
        &common::admin().await,
        "ALTER ROLE morm_mm_path SET search_path = app, public",
    )
    .await;
    // An edit to the check makes the models add it again, a lint finding
    // accepted here, so the run stops only on its open decisions.
    let accept = "[lint]\naccept = [\"table-scan:add_constraint app.t.t_n\"]\n";
    let cfg = config(accept);
    let other = config_as("morm_mm_path", accept);
    let dir = temp("t0210");
    objects_chain(&dir, BASE);
    let first = ids(&cfg, &dir).await;
    assert_eq!(first, ids(&cfg, &dir).await, "the same ID on a rerun");
    // The migration's id is the same, the decision open or answered.
    let mid = |m: &str| m.split('/').next().unwrap().to_owned();
    let migration = mid(&first["fn"]);
    assert!(first.values().all(|i| mid(i) == migration));
    assert!(
        first["fn"].contains("/fn/app.sf(app.ty,integer)/"),
        "{first:?}"
    );
    assert!(first["list2"].contains("/list2/list/"), "{first:?}");
    assert_eq!(hash(&first["list2"]), hash(&first["list2r"]), "any order");
    assert_ne!(
        hash(&first["list2"]),
        hash(&first["list3"]),
        "a third joins"
    );
    // Under another search_path, set on the scratch role the URL names.
    let theirs = {
        let out = mm(
            &other,
            &dir,
            &objects_models(),
            with_declared(plan(Options::default())),
        )
        .await;
        out.decisions
            .iter()
            .map(|(d, _)| (d.kind.clone(), d.id.clone()))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    for kind in [
        "fn", "atomic", "ret", "view", "default", "check", "domain", "list2",
    ] {
        assert_eq!(
            hash(&first[kind]),
            hash(&theirs[kind]),
            "{kind}: {} and {}",
            first[kind],
            theirs[kind]
        );
        let sig = |i: &str| {
            i.rsplit_once('/')
                .unwrap()
                .0
                .split_once('/')
                .unwrap()
                .1
                .to_owned()
        };
        assert_eq!(sig(&first[kind]), sig(&theirs[kind]), "{kind}");
    }
    // An edit to each object's source gives it a new hash, and the lists
    // holding it too; a comment in a plpgsql body counts.
    let edits: [(usize, &str, &[&str]); 7] = [
        (0, "RETURN $1; -- another note", &["fn", "list2", "list3"]),
        (1, "2", &["atomic", "list3"]),
        (2, "3", &["ret"]),
        (3, "2", &["view", "list2", "list3"]),
        (4, "1", &["default"]),
        (5, "1", &["check"]),
        (6, "1", &["domain"]),
    ];
    for (part, text, changed) in edits {
        let mut parts = BASE;
        parts[part] = text;
        objects_chain(&dir, parts);
        let now = ids(&cfg, &dir).await;
        for kind in [
            "fn", "atomic", "ret", "view", "default", "check", "domain", "list2", "list3",
        ] {
            let same = hash(&now[kind]) == hash(&first[kind]);
            assert_eq!(
                !same,
                changed.contains(&kind),
                "editing part {part}: {kind}"
            );
        }
    }
    objects_chain(&dir, BASE);
    // Answered by pasting the IDs morm printed, through a shell, every
    // one, the function whose name holds a space and an `=` among them.
    let out = mm(
        &cfg,
        &dir,
        &objects_models(),
        with_declared(plan(Options::default())),
    )
    .await;
    let mut answers = Answers::new();
    for d in out.open() {
        let printed = d.quoted_id();
        assert!(printed.starts_with('\''), "{printed}");
        let pasted = std::process::Command::new("sh")
            .arg("-c")
            .arg(format!("printf %s {printed}=accept"))
            .output()
            .unwrap();
        answers
            .add(&String::from_utf8(pasted.stdout).unwrap())
            .unwrap();
    }
    assert!(answers.get(&first["atomic"]).is_some(), "{first:?}");
    let written = mm(
        &cfg,
        &dir,
        &objects_models(),
        with_declared(Options {
            answers: answers.clone(),
            ..Options::default()
        }),
    )
    .await;
    assert_eq!(written.exit_code(), 0, "{written:#?}");
    let meta = &files::read_chain(&dir).unwrap()[1].meta;
    assert_eq!(meta.id, migration, "the same id, answered");
    let downs: Vec<&str> = meta
        .decisions
        .iter()
        .filter(|d| d.direction == "down")
        .map(|d| d.kind.as_str())
        .collect();
    assert_eq!(downs, ["downonly"], "{:#?}", meta.decisions);
    assert!(
        meta.decisions
            .iter()
            .any(|d| d.kind == "list2" && d.lines.len() == 2)
    );
    // Answered another way, the migration's id is still the same.
    let mut other_way = Answers::new();
    for id in answers.ids() {
        other_way.add(&format!("{id}=other")).unwrap();
    }
    let dir2 = temp("t0210-other");
    objects_chain(&dir2, BASE);
    let out = mm(
        &cfg,
        &dir2,
        &objects_models(),
        with_declared(Options {
            answers: other_way,
            ..Options::default()
        }),
    )
    .await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");
    assert_eq!(files::read_chain(&dir2).unwrap()[1].meta.id, migration);
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::remove_dir_all(&dir2).unwrap();
    let _ = ids_of(&out);
}

/// The chain the other kinds' decisions read, with `parts` for the
/// constraint's columns, the index's, the trigger's condition, the rule's
/// action, the statistics' kind and the partition method.
fn kinds_chain(dir: &Path, parts: [&str; 6]) {
    let [con, idx, trg, rule, stx, part] = parts;
    let _ = std::fs::remove_dir_all(dir);
    hand(
        dir,
        "0001_init",
        "k0",
        None,
        &format!(
            "CREATE SCHEMA k;
             CREATE TABLE k.q (id bigint PRIMARY KEY, a integer, b integer,
               CONSTRAINT q_u UNIQUE ({con}));
             CREATE INDEX q_i ON k.q ({idx});
             CREATE FUNCTION k.tf() RETURNS trigger LANGUAGE plpgsql AS
             $f$ BEGIN RETURN NEW; END $f$;
             CREATE TRIGGER q_t BEFORE INSERT ON k.q FOR EACH ROW WHEN ({trg})
               EXECUTE FUNCTION k.tf();
             CREATE RULE q_r AS ON DELETE TO k.q DO ALSO NOTIFY {rule};
             CREATE STATISTICS k.q_s ({stx}) ON a, b FROM k.q;
             CREATE TABLE k.p (id bigint NOT NULL) PARTITION BY {part} (id);"
        ),
        "DROP SCHEMA k CASCADE;",
    );
}

/// The models for [`kinds_chain`] with the constraint on `con` and the
/// index on `idx`, as the chain has them, so the diff has nothing to do.
fn kinds_models(con: &str, idx: &str) -> Manifest {
    let mut q = model(
        "q",
        vec![
            id_col(),
            col("a", "integer", true),
            col("b", "integer", true),
        ],
    )
    .schema("k")
    .index(IndexMeta {
        name: "q_i",
        key: leak(idx),
        unique: false,
        method: "btree",
        predicate: None,
        include: None,
        nulls_not_distinct: false,
    });
    q.meta.constraints = Box::leak(Box::new([ConstraintMeta {
        name: "q_u",
        kind: ConstraintKind::Unique,
        definition: leak(format!("UNIQUE ({con})")),
    }]));
    let mut p = model("p", vec![id_col()]).schema("k");
    p.meta.primary_key = &[];
    manifest(vec![q, p])
}

/// The decisions of the other kinds, about [`kinds_chain`]'s objects, and
/// one open in both directions.
fn kinds_declared() -> Vec<Declared> {
    let d = |kind: &'static str, object: Object, direction: Direction| Declared {
        kind: kind.into(),
        object,
        direction,
        question: "accept it?".into(),
        evidence: Vec::new(),
        options: vec!["accept".into(), "other".into()],
        refusing: Vec::new(),
    };
    let q = QualifiedName::new("k", "q");
    vec![
        d(
            "trigger",
            Object::Trigger {
                table: q.clone(),
                name: "q_t".to_owned(),
            },
            Direction::Up,
        ),
        d(
            "index",
            Object::Index(QualifiedName::new("k", "q_i")),
            Direction::Up,
        ),
        d(
            "constraint",
            Object::Constraint {
                table: q.clone(),
                name: "q_u".to_owned(),
            },
            Direction::Up,
        ),
        d(
            "rule",
            Object::Rule {
                table: q.clone(),
                name: "q_r".to_owned(),
            },
            Direction::Up,
        ),
        d(
            "statistics",
            Object::Statistics(QualifiedName::new("k", "q_s")),
            Direction::Up,
        ),
        d(
            "partkey",
            Object::Table(QualifiedName::new("k", "p")),
            Direction::Up,
        ),
        d("both", Object::Table(q.clone()), Direction::Both),
        // A list `other` refuses: its lines are kept only when accepted.
        Declared {
            refusing: vec!["other".into()],
            ..d(
                "list",
                Object::List(vec![
                    Object::Table(q),
                    Object::Table(QualifiedName::new("k", "p")),
                ]),
                Direction::Up,
            )
        },
    ]
}

/// Each declared decision's ID, by kind and direction, from a `--plan` run.
async fn kinds_ids(
    cfg: &Config,
    dir: &Path,
    models: &Manifest,
    options: Options,
) -> (
    Outcome,
    std::collections::BTreeMap<(String, String), String>,
) {
    let mut o = options;
    o.extra_ops = Some(Arc::new(|_: &Schema| {
        let mut op = Op::new(OpKind::SetComment {
            target: CommentTarget::Schema("k".to_owned()),
            from: None,
            to: None,
        });
        for d in kinds_declared() {
            op = op.with_decision(d);
        }
        vec![op]
    }));
    let out = mm(cfg, dir, models, o).await;
    let ids = out
        .decisions
        .iter()
        .map(|(d, _)| {
            (
                (d.kind.clone(), d.direction.as_str().to_owned()),
                d.id.clone(),
            )
        })
        .collect();
    (out, ids)
}

// R-1095's other kinds: a trigger, an index, a constraint, a rule, an
// extended statistics object and a table's partition key each take
// `pg_identify_object`'s identity as their signature and their definition
// as their source, so each ID changes with its own source alone; a
// decision open in both directions is asked and recorded in each (S32-11).
// covers: R-1095, T-0210
#[tokio::test]
async fn decisions_of_every_kind_and_both_directions() {
    let cfg = config("");
    let dir = temp("kinds");
    let base = ["a", "b", "NEW.a > 0", "q", "ndistinct", "RANGE"];
    kinds_chain(&dir, base);
    let (out, first) = kinds_ids(
        &cfg,
        &dir,
        &kinds_models("a", "b"),
        plan(Options::default()),
    )
    .await;
    assert_eq!(out.exit_code(), 3, "{out:#?}");
    let up = |k: &str| first[&(k.to_owned(), "up".to_owned())].clone();
    assert!(up("trigger").contains("/trigger/q_t on k.q/"), "{first:?}");
    assert!(up("index").contains("/index/k.q_i/"), "{first:?}");
    assert!(
        up("constraint").contains("/constraint/q_u on k.q/"),
        "{first:?}"
    );
    assert!(up("rule").contains("/rule/q_r on k.q/"), "{first:?}");
    assert!(up("statistics").contains("/statistics/k.q_s/"), "{first:?}");
    assert!(up("partkey").contains("/partkey/k.p/"), "{first:?}");
    // Both directions: one decision for each, the same ID.
    let both_down = &first[&("both".to_owned(), "down".to_owned())];
    assert_eq!(&up("both"), both_down);
    // Each edit changes its own kind's ID alone.
    let kinds = [
        "constraint",
        "index",
        "trigger",
        "rule",
        "statistics",
        "partkey",
    ];
    let edits = ["a, b", "b, a", "NEW.a > 1", "r", "dependencies", "LIST"];
    for (i, (kind, edit)) in kinds.iter().zip(edits).enumerate() {
        let mut parts = base;
        parts[i] = edit;
        kinds_chain(&dir, parts);
        let models = kinds_models(parts[0], parts[1]);
        let (out, now) = kinds_ids(&cfg, &dir, &models, plan(Options::default())).await;
        assert_eq!(out.exit_code(), 3, "{kind}: {out:#?}");
        for k in kinds {
            let key = (k.to_owned(), "up".to_owned());
            assert_eq!(
                hash(&now[&key]) != hash(&first[&key]),
                k == *kind,
                "editing the {kind}: {k} is {} and was {}",
                now[&key],
                first[&key]
            );
        }
    }
    // Answered, the decision open both ways is recorded for both.
    kinds_chain(&dir, base);
    let mut answers = Answers::new();
    for id in first.values() {
        answers.add(&format!("{id}=accept")).unwrap();
    }
    let (out, _) = kinds_ids(
        &cfg,
        &dir,
        &kinds_models("a", "b"),
        Options {
            answers,
            ..Options::default()
        },
    )
    .await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");
    let meta = &files::read_chain(&dir).unwrap()[1].meta;
    let both: Vec<&str> = meta
        .decisions
        .iter()
        .filter(|d| d.kind == "both")
        .map(|d| d.direction.as_str())
        .collect();
    assert_eq!(both, ["down", "up"], "{:#?}", meta.decisions);
    let list = meta.decisions.iter().find(|d| d.kind == "list").unwrap();
    assert_eq!(list.lines.len(), 2, "an accepted list keeps its lines");
    // Answered with an option that refuses: the run stops, and the lines
    // aren't kept with that answer (S32-19).
    let dir2 = temp("kinds-refused");
    kinds_chain(&dir2, base);
    let mut answers = Answers::new();
    for ((kind, _), id) in &first {
        let option = if kind == "list" { "other" } else { "accept" };
        answers.add(&format!("{id}={option}")).unwrap();
    }
    let (out, _) = kinds_ids(
        &cfg,
        &dir2,
        &kinds_models("a", "b"),
        Options {
            answers,
            ..Options::default()
        },
    )
    .await;
    assert_eq!(out.exit_code(), 2, "{out:#?}");
    let recorded = out.meta.as_ref().unwrap();
    let list = recorded
        .decisions
        .iter()
        .find(|d| d.kind == "list")
        .unwrap();
    assert!(list.lines.is_empty(), "{list:?}");
    std::fs::remove_dir_all(&dir2).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}

// R-0587: a rename is a decision with evidence, a `was` answers it, and is
// ignored once the old name is gone; a missing backfill is one too.
// covers: R-0587
#[tokio::test]
async fn renames_and_backfills_are_decisions() {
    let cfg = config("");
    let dir = temp("rename");
    hand(
        &dir,
        "0001_init",
        "r0",
        None,
        "CREATE TABLE t (id bigint PRIMARY KEY, old_name text);
         CREATE TABLE a (id bigint PRIMARY KEY, x integer);",
        "DROP TABLE t; DROP TABLE a;",
    );
    let renamed = |hint: bool| {
        let c = col("new_name", "text", true);
        let c = if hint { was(c, "old_name") } else { c };
        manifest(vec![
            model("t", vec![id_col(), c]),
            model("a", vec![id_col(), col("x", "integer", true)]),
        ])
    };
    let open = mm(&cfg, &dir, &renamed(false), plan(Options::default())).await;
    assert_eq!(open.exit_code(), 3, "{open:#?}");
    let rename = open.open().find(|d| d.kind == "rename").unwrap().clone();
    let evidence: Vec<&str> = rename.evidence.iter().map(|(k, _)| k.as_str()).collect();
    for k in [
        "type match",
        "name similarity",
        "row presence",
        "dependents",
        "size",
    ] {
        assert!(evidence.contains(&k), "{evidence:?}");
    }
    assert!(
        rename.id.contains("/rename/public.t.old_name/"),
        "{}",
        rename.id
    );
    let out = mm(
        &cfg,
        &dir,
        &renamed(false),
        answered(&[&format!("{}=rename", rename.id)]),
    )
    .await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");
    assert!(
        out.up
            .contains("RENAME COLUMN \"old_name\" TO \"new_name\""),
        "{}",
        out.up
    );
    assert!(
        out.down
            .contains("RENAME COLUMN \"new_name\" TO \"old_name\""),
        "{}",
        out.down
    );
    assert!(!out.up.contains("DROP COLUMN"), "{}", out.up);

    // A `was` answers it: nothing is open.
    let dir2 = temp("rename-was");
    hand(
        &dir2,
        "0001_init",
        "r1",
        None,
        "CREATE TABLE t (id bigint PRIMARY KEY, old_name text);
         CREATE TABLE a (id bigint PRIMARY KEY, x integer);",
        "DROP TABLE t; DROP TABLE a;",
    );
    let out = mm(&cfg, &dir2, &renamed(true), Options::default()).await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");
    assert!(out.up.contains("RENAME COLUMN"), "{}", out.up);
    // Once the old name is gone, the `was` is ignored: it's a plain add.
    let dir3 = temp("rename-gone");
    hand(
        &dir3,
        "0001_init",
        "r2",
        None,
        "CREATE TABLE t (id bigint PRIMARY KEY);
         CREATE TABLE a (id bigint PRIMARY KEY, x integer);",
        "DROP TABLE t; DROP TABLE a;",
    );
    let out = mm(&cfg, &dir3, &renamed(true), Options::default()).await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");
    assert!(out.up.contains("ADD COLUMN \"new_name\""), "{}", out.up);

    // A table renamed by its model's `was`. Its key's name follows it.
    let dir4 = temp("rename-table");
    hand(
        &dir4,
        "0001_init",
        "r3",
        None,
        "CREATE TABLE t (id bigint PRIMARY KEY, old_name text);
         CREATE TABLE a (id bigint PRIMARY KEY, x integer);",
        "DROP TABLE t; DROP TABLE a;",
    );
    let moved = manifest(vec![
        model("t", vec![id_col(), col("old_name", "text", true)]),
        model("b", vec![id_col(), col("x", "integer", true)]).was("a"),
    ]);
    let out = mm(&cfg, &dir4, &moved, plan(Options::default())).await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");
    assert!(
        out.up
            .contains("ALTER TABLE \"public\".\"a\" RENAME TO \"b\""),
        "{}",
        out.up
    );
    assert!(
        out.up
            .contains("ALTER TABLE \"public\".\"b\" RENAME CONSTRAINT \"a_pkey\" TO \"b_pkey\""),
        "{}",
        out.up
    );
    assert!(!out.up.contains("PRIMARY KEY"), "{}", out.up);

    // A NOT NULL column with no default is a backfill decision.
    let filled = manifest(vec![
        // `dir`'s chain has the rename written by now.
        model(
            "t",
            vec![
                id_col(),
                col("new_name", "text", true),
                col("n", "integer", false),
            ],
        ),
        model("a", vec![id_col(), col("x", "integer", true)]),
    ]);
    let open = mm(&cfg, &dir, &filled, plan(Options::default())).await;
    let backfill = open_of(&open, "backfill");
    assert!(backfill.contains("/backfill/public.t.n/"), "{backfill}");
    let ok = mm(
        &cfg,
        &dir,
        &filled,
        plan(answered(&[&format!("{backfill}=empty-table")])),
    )
    .await;
    assert_eq!(ok.exit_code(), 0, "{ok:#?}");
    let no = mm(
        &cfg,
        &dir,
        &filled,
        plan(answered(&[&format!("{backfill}=refuse")])),
    )
    .await;
    assert_eq!(no.exit_code(), 2, "{no:#?}");
    for d in [dir, dir2, dir3, dir4] {
        std::fs::remove_dir_all(d).unwrap();
    }
}

// Step 32's question 4: a table rename renames the table's key,
// constraint, index and sequence names that follow morm's naming from the
// old table name, in the up, and the down names them back; a name written
// by hand is left alone, even one that starts with the old table's name,
// and so is another table's foreign key pointing at it. Every Postgres 15
// to 18 runs it in CI; on 18 the NOT NULL constraints' names follow too.
// covers: R-0587, R-0590, R-0591
#[tokio::test]
async fn a_table_rename_carries_the_names_morm_gave_it() {
    let cfg = config(
        "[lint]\naccept = [\"fk-without-index:public.new(self)\", \
         \"fk-without-index:public.other(o)\"]\n",
    );
    let dir = temp("rename-names");
    hand(
        &dir,
        "0001_init",
        "q0",
        None,
        "CREATE TABLE old (id integer GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY, \
         n serial, p integer NOT NULL, c integer, h integer, self integer, \
         CONSTRAINT \"__UNQ_old_p__\" UNIQUE (p), \
         CONSTRAINT \"__CHK_old_c__\" CHECK (c > 0), \
         CONSTRAINT old_h_by_hand CHECK (h > 0), \
         CONSTRAINT \"__FK_old_self__\" FOREIGN KEY (self) REFERENCES old (id));
         CREATE INDEX \"__IDX_old_c_btree__\" ON old (c);
         CREATE TABLE other (id bigint PRIMARY KEY, o integer, \
         CONSTRAINT \"__FK_other_o__\" FOREIGN KEY (o) REFERENCES old (id));",
        "DROP TABLE other; DROP TABLE old;",
    );
    let constraints = |list: Vec<(&str, ConstraintKind, &str)>| -> &'static [ConstraintMeta] {
        Box::leak(
            list.into_iter()
                .map(|(name, kind, definition)| ConstraintMeta {
                    name: leak(name),
                    kind,
                    definition: leak(definition),
                })
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        )
    };
    let mut new = model(
        "new",
        vec![
            identity(col("id", "integer", false)),
            col("n", "serial", false),
            col("p", "integer", false),
            col("c", "integer", true),
            col("h", "integer", true),
            col("self", "integer", true),
        ],
    )
    .was("old")
    .index(IndexMeta {
        name: "__IDX_new_c_btree__",
        key: "c",
        unique: false,
        method: "btree",
        predicate: None,
        include: None,
        nulls_not_distinct: false,
    });
    new.meta.constraints = constraints(vec![
        ("__UNQ_new_p__", ConstraintKind::Unique, "UNIQUE (p)"),
        ("__CHK_new_c__", ConstraintKind::Check, "CHECK (c > 0)"),
        ("old_h_by_hand", ConstraintKind::Check, "CHECK (h > 0)"),
        (
            "__FK_new_self__",
            ConstraintKind::ForeignKey,
            "FOREIGN KEY (self) REFERENCES public.new (id)",
        ),
    ]);
    let mut other = model("other", vec![id_col(), col("o", "integer", true)]);
    other.meta.constraints = constraints(vec![(
        "__FK_other_o__",
        ConstraintKind::ForeignKey,
        "FOREIGN KEY (o) REFERENCES public.new (id)",
    )]);
    let models = manifest(vec![new, other]);
    let out = mm(&cfg, &dir, &models, Options::default()).await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");
    let major = common::major(&common::admin().await).await;
    let mut carried = vec![
        ("CONSTRAINT", "old_pkey", "new_pkey"),
        ("CONSTRAINT", "__UNQ_old_p__", "__UNQ_new_p__"),
        ("CONSTRAINT", "__CHK_old_c__", "__CHK_new_c__"),
        ("CONSTRAINT", "__FK_old_self__", "__FK_new_self__"),
        ("INDEX", "__IDX_old_c_btree__", "__IDX_new_c_btree__"),
        ("SEQUENCE", "old_id_seq", "new_id_seq"),
        ("SEQUENCE", "old_n_seq", "new_n_seq"),
    ];
    if major >= 18 {
        for c in ["id", "n", "p"] {
            carried.push((
                "CONSTRAINT",
                leak(format!("old_{c}_not_null")),
                leak(format!("new_{c}_not_null")),
            ));
        }
    }
    let sql = |what: &str, from: &str, to: &str| match what {
        "CONSTRAINT" => {
            format!("ALTER TABLE \"public\".\"new\" RENAME CONSTRAINT \"{from}\" TO \"{to}\"")
        }
        _ => format!("ALTER {what} \"public\".\"{from}\" RENAME TO \"{to}\""),
    };
    let table_up = out
        .up
        .find("ALTER TABLE \"public\".\"old\" RENAME TO \"new\"")
        .unwrap_or_else(|| panic!("{}", out.up));
    let table_down = out
        .down
        .find("ALTER TABLE \"public\".\"new\" RENAME TO \"old\"")
        .unwrap_or_else(|| panic!("{}", out.down));
    for (what, from, to) in &carried {
        // In the up after the table's rename, and in the down before it.
        let up = out
            .up
            .find(&sql(what, from, to))
            .unwrap_or_else(|| panic!("no {what} {from} in {}", out.up));
        assert!(up > table_up, "{}", out.up);
        let down = out
            .down
            .find(&sql(what, to, from))
            .unwrap_or_else(|| panic!("no {what} {to} in {}", out.down));
        assert!(down < table_down, "{}", out.down);
    }
    let renames = out.up.matches(" RENAME ").count();
    assert_eq!(renames, carried.len() + 1, "{}", out.up);
    // Nothing dropped and added again, and the hand-named check and the
    // other table's foreign key keep their names.
    for word in ["DROP ", "ADD ", "CREATE "] {
        assert!(!out.up.contains(word), "{}", out.up);
        assert!(!out.down.contains(word), "{}", out.down);
    }
    for kept in ["old_h_by_hand", "__FK_other_o__"] {
        assert!(!out.up.contains(kept), "{}", out.up);
    }
    // The written migration runs: up, a row through both sequences and the
    // foreign keys, and down back to the old names.
    let db = common::database("").await;
    let client = db.session().client();
    for (up, _, _) in read(&dir) {
        client.batch_execute(&files_sql(&up)).await.unwrap();
    }
    client
        .batch_execute(
            "INSERT INTO new (p, c, h) VALUES (1, 1, 1); \
             INSERT INTO other VALUES (1, (SELECT id FROM new))",
        )
        .await
        .unwrap();
    let row = client
        .query_one("SELECT id, n FROM new", &[])
        .await
        .unwrap();
    assert_eq!((row.get::<_, i32>(0), row.get::<_, i32>(1)), (1, 1));
    let last = read(&dir).pop().unwrap();
    client.batch_execute(&files_sql(&last.1)).await.unwrap();
    let names: Vec<String> = client
        .query(
            "SELECT conname::text FROM pg_constraint WHERE conrelid = 'old'::regclass \
             UNION ALL SELECT relname::text FROM pg_class WHERE relname LIKE '%old%' \
             AND relkind IN ('i', 'S') ORDER BY 1",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    for (_, from, _) in &carried {
        assert!(
            names.iter().any(|n| n == from),
            "{from} not back in {names:?}"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// Step 32's question 5: a column rename, by `was` here (a rename decision
// answered `rename` gives the same ops), alone or with its table's rename,
// renames the names morm derived from the old column name, in the up, and
// the down names them back: a `serial` column's and an identity column's
// sequence (so the default's `nextval` follows), single-column unique,
// index, foreign key and check names, and on Postgres 18 the NOT NULL
// names. A hand-written name is left alone, and so is a name of several
// columns. Every Postgres 15 to 18 runs it in CI.
// covers: R-0587, R-0590, R-0591
#[tokio::test]
async fn a_column_rename_carries_the_names_morm_gave_it() {
    // The unique key and the index on one column are what's renamed.
    let cfg = config(
        "[lint]\naccept = [\"fk-without-index:public.t(b)\", \
         \"redundant-index:public.t.__IDX_t_b_btree__\"]\n",
    );
    let dir = temp("rename-columns");
    hand(
        &dir,
        "0001_init",
        "c0",
        None,
        "CREATE TABLE p (id text PRIMARY KEY);
         CREATE TABLE t (id bigint PRIMARY KEY, n serial, \
         g bigint GENERATED BY DEFAULT AS IDENTITY, a text, x text, \
         CONSTRAINT \"__UNQ_t_a__\" UNIQUE (a), \
         CONSTRAINT \"__UNQ_t_x_a__\" UNIQUE (x, a), \
         CONSTRAINT \"__CHK_t_a__\" CHECK (a <> ''), \
         CONSTRAINT t_a_by_hand CHECK (a <> 'z'), \
         CONSTRAINT \"__FK_t_a__\" FOREIGN KEY (a) REFERENCES p (id));
         CREATE INDEX \"__IDX_t_a_btree__\" ON t (a);
         CREATE TABLE old (id bigint PRIMARY KEY, n serial);",
        "DROP TABLE old; DROP TABLE t; DROP TABLE p;",
    );
    let constraints = |list: Vec<(&str, ConstraintKind, &str)>| -> &'static [ConstraintMeta] {
        Box::leak(
            list.into_iter()
                .map(|(name, kind, definition)| ConstraintMeta {
                    name: leak(name),
                    kind,
                    definition: leak(definition),
                })
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        )
    };
    let p = model("p", vec![col("id", "text", false)]);
    let mut t = model(
        "t",
        vec![
            id_col(),
            was(col("m", "serial", false), "n"),
            was(identity(col("k", "bigint", false)), "g"),
            was(col("b", "text", true), "a"),
            col("x", "text", true),
        ],
    )
    .index(IndexMeta {
        name: "__IDX_t_b_btree__",
        key: "b",
        unique: false,
        method: "btree",
        predicate: None,
        include: None,
        nulls_not_distinct: false,
    });
    t.meta.constraints = constraints(vec![
        ("__UNQ_t_b__", ConstraintKind::Unique, "UNIQUE (b)"),
        ("__UNQ_t_x_a__", ConstraintKind::Unique, "UNIQUE (x, b)"),
        ("__CHK_t_b__", ConstraintKind::Check, "CHECK (b <> '')"),
        ("t_a_by_hand", ConstraintKind::Check, "CHECK (b <> 'z')"),
        (
            "__FK_t_b__",
            ConstraintKind::ForeignKey,
            "FOREIGN KEY (b) REFERENCES public.p (id)",
        ),
    ]);
    // The table's rename and its column's together.
    let new = model("new", vec![id_col(), was(col("m", "serial", false), "n")]).was("old");
    let models = manifest(vec![p, t, new]);
    let out = mm(&cfg, &dir, &models, Options::default()).await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");
    // The decision on a column of a renamed table is about the column on
    // database A, under the table's old name.
    assert!(
        ids_of(&out)
            .iter()
            .any(|id| id.contains("/rename/public.old.n/")),
        "{:?}",
        ids_of(&out)
    );
    let major = common::major(&common::admin().await).await;
    let mut carried = vec![
        ("t", "SEQUENCE", "t_n_seq", "t_m_seq"),
        ("t", "SEQUENCE", "t_g_seq", "t_k_seq"),
        ("t", "CONSTRAINT", "__UNQ_t_a__", "__UNQ_t_b__"),
        ("t", "CONSTRAINT", "__CHK_t_a__", "__CHK_t_b__"),
        ("t", "CONSTRAINT", "__FK_t_a__", "__FK_t_b__"),
        ("t", "INDEX", "__IDX_t_a_btree__", "__IDX_t_b_btree__"),
        ("new", "CONSTRAINT", "old_pkey", "new_pkey"),
        ("new", "SEQUENCE", "old_n_seq", "new_m_seq"),
    ];
    if major >= 18 {
        carried.extend([
            ("t", "CONSTRAINT", "t_n_not_null", "t_m_not_null"),
            ("t", "CONSTRAINT", "t_g_not_null", "t_k_not_null"),
            ("new", "CONSTRAINT", "old_id_not_null", "new_id_not_null"),
            ("new", "CONSTRAINT", "old_n_not_null", "new_m_not_null"),
        ]);
    }
    let sql = |table: &str, what: &str, from: &str, to: &str| match what {
        "CONSTRAINT" => {
            format!("ALTER TABLE \"public\".\"{table}\" RENAME CONSTRAINT \"{from}\" TO \"{to}\"")
        }
        _ => format!("ALTER {what} \"public\".\"{from}\" RENAME TO \"{to}\""),
    };
    for (table, what, from, to) in &carried {
        assert!(
            out.up.contains(&sql(table, what, from, to)),
            "no {what} {from} in {}",
            out.up
        );
        assert!(
            out.down.contains(&sql(table, what, to, from)),
            "no {what} {to} in {}",
            out.down
        );
    }
    // The table and its three columns, and the other table and its column,
    // plus the carried names: nothing else is renamed, dropped or added.
    assert_eq!(
        out.up.matches(" RENAME ").count(),
        carried.len() + 5,
        "{}",
        out.up
    );
    for word in ["DROP ", "ADD ", "CREATE ", "SET DEFAULT"] {
        assert!(!out.up.contains(word), "{}", out.up);
        assert!(!out.down.contains(word), "{}", out.down);
    }
    for kept in ["t_a_by_hand", "__UNQ_t_x_a__", "t_id_not_null"] {
        assert!(!out.up.contains(kept), "{}", out.up);
    }
    // The written migration runs: up, rows through both sequences and the
    // identity, and down back to the old names.
    let db = common::database("").await;
    let client = db.session().client();
    for (up, _, _) in read(&dir) {
        client.batch_execute(&files_sql(&up)).await.unwrap();
    }
    client
        .batch_execute("INSERT INTO p VALUES ('q'); INSERT INTO new (id) VALUES (1)")
        .await
        .unwrap();
    let row = client
        .query_one(
            "INSERT INTO t (id, b) VALUES (1, 'q') RETURNING m, k, \
             pg_get_serial_sequence('public.t', 'm'), pg_get_serial_sequence('public.t', 'k'), \
             (SELECT pg_get_expr(adbin, adrelid) FROM pg_attrdef \
              WHERE adrelid = 'public.t'::regclass AND adnum = (SELECT attnum FROM pg_attribute \
              WHERE attrelid = 'public.t'::regclass AND attname = 'm'))",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, i32>(0), 1);
    assert_eq!(row.get::<_, i64>(1), 1);
    assert_eq!(row.get::<_, String>(2), "public.t_m_seq");
    assert_eq!(row.get::<_, String>(3), "public.t_k_seq");
    assert_eq!(row.get::<_, String>(4), "nextval('t_m_seq'::regclass)");
    let last = read(&dir).pop().unwrap();
    client.batch_execute(&files_sql(&last.1)).await.unwrap();
    let names: Vec<String> = client
        .query(
            "SELECT conname::text FROM pg_constraint WHERE conrelid IN \
             ('public.t'::regclass, 'public.old'::regclass) \
             UNION ALL SELECT relname::text FROM pg_class \
             WHERE relnamespace = 'public'::regnamespace AND relkind IN ('i', 'S') ORDER BY 1",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    for (_, _, from, _) in &carried {
        assert!(
            names.iter().any(|n| n == from),
            "{from} not back in {names:?}"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();

    // S32-1: a check whose own name merely matches a renamed column keeps
    // it: one on another column, and one on that column the model still
    // names as it was. The migration is the column's rename alone.
    for check in ["amount > 0", "price > 0"] {
        let dir = temp("rename-own-check");
        hand(
            &dir,
            "0001_init",
            "s0",
            None,
            &format!(
                "CREATE TABLE t (id bigint PRIMARY KEY, price integer, amount integer, \
                 CONSTRAINT \"__CHK_t_price__\" CHECK ({check}));"
            ),
            "DROP TABLE t;",
        );
        let renamed = check.replace("price", "cost");
        let t = model(
            "t",
            vec![
                id_col(),
                was(col("cost", "integer", true), "price"),
                col("amount", "integer", true),
            ],
        )
        .check("__CHK_t_price__", leak(format!("CHECK ({renamed})")));
        let out = mm(
            &config(""),
            &dir,
            &manifest(vec![t]),
            plan(Options::default()),
        )
        .await;
        assert_eq!(out.exit_code(), 0, "{check}: {out:#?}");
        assert!(
            out.up.contains("RENAME COLUMN \"price\" TO \"cost\""),
            "{}",
            out.up
        );
        assert_eq!(out.up.matches(" RENAME ").count(), 1, "{check}: {}", out.up);
        for word in ["CONSTRAINT", "DROP ", "ADD "] {
            assert!(!out.up.contains(word), "{check}: {}", out.up);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
// S32-2: "up reaches the models exactly" compares every object the models
// build, not only tables: `serial` becoming `bigserial` widens the column's
// sequence too, to `bigint` and its maximum, and its down narrows it back;
// an enum's added label, which no op of this step makes, is refused, naming
// the type, never written or reported as nothing to do.
// covers: R-0590, R-0589
#[tokio::test]
async fn up_reaches_every_object_the_models_declare() {
    let cfg = config(
        "[lint]\naccept = [\"table-rewrite:set_type public.t.n\", \
         \"table-rewrite:add_column public.t.o\"]\n",
    );
    let dir = temp("reach");
    hand(
        &dir,
        "0001_init",
        "r0",
        None,
        "CREATE TABLE t (id bigint PRIMARY KEY, n serial);",
        "DROP TABLE t;",
    );
    let wide = manifest(vec![model(
        "t",
        vec![id_col(), col("n", "bigserial", false)],
    )]);
    let out = mm(&cfg, &dir, &wide, Options::default()).await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");
    assert!(
        out.up
            .contains("ALTER SEQUENCE \"public\".\"t_n_seq\" AS bigint"),
        "{}",
        out.up
    );
    assert!(
        out.down
            .contains("ALTER SEQUENCE \"public\".\"t_n_seq\" AS integer"),
        "{}",
        out.down
    );
    let db = common::database("").await;
    let client = db.session().client();
    for (up, _, _) in read(&dir) {
        client.batch_execute(&files_sql(&up)).await.unwrap();
    }
    let row = client
        .query_one(
            "SELECT format_type(seqtypid, NULL), seqmax FROM pg_sequence \
             WHERE seqrelid = 'public.t_n_seq'::regclass",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "bigint");
    assert_eq!(row.get::<_, i64>(1), i64::MAX);
    // Rows go in past 2^31.
    client
        .batch_execute("SELECT setval('public.t_n_seq', 2147483647); INSERT INTO t (id) VALUES (1)")
        .await
        .unwrap();
    // A new table with a `serial` column, and a `serial` column added to
    // one: each sequence is made before its column and owned by it, and
    // goes with it in the down.
    let more = manifest(vec![
        model(
            "t",
            vec![
                id_col(),
                col("n", "bigserial", false),
                col("o", "serial", false),
            ],
        ),
        model("s", vec![id_col(), col("k", "serial", false)]),
    ]);
    let out = mm(&cfg, &dir, &more, Options::default()).await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");
    for made in [
        "CREATE SEQUENCE \"public\".\"s_k_seq\" AS integer",
        "ALTER SEQUENCE \"public\".\"s_k_seq\" OWNED BY \"public\".\"s\".\"k\"",
        "CREATE SEQUENCE \"public\".\"t_o_seq\" AS integer",
        "ALTER SEQUENCE \"public\".\"t_o_seq\" OWNED BY \"public\".\"t\".\"o\"",
    ] {
        assert!(out.up.contains(made), "no {made:?} in {}", out.up);
    }
    std::fs::remove_dir_all(&dir).unwrap();

    // An enum's added label: refused, naming the type and how to go on,
    // and nothing is written.
    let dir = temp("reach-enum");
    hand(
        &dir,
        "0001_init",
        "e0",
        None,
        "CREATE TYPE mood AS ENUM ('sad', 'ok');
         CREATE TABLE t (id bigint PRIMARY KEY, m mood);",
        "DROP TABLE t; DROP TYPE mood;",
    );
    let more = manifest(vec![model(
        "t",
        vec![
            id_col(),
            labels(col("m", "public.mood", true), &["sad", "ok", "happy"]),
        ],
    )]);
    let out = mm(&cfg, &dir, &more, Options::default()).await;
    assert_eq!(out.status, Status::Refused, "{out:#?}");
    assert_eq!(out.exit_code(), 2);
    assert!(
        out.refusals
            .iter()
            .any(|r| r.contains("enum public.mood differs")
                && r.contains("this version of morm has no op")
                && r.contains("makemigrations --empty")
                && !r.contains("step")),
        "{out:#?}"
    );
    assert_eq!(files::read_chain(&dir).unwrap().len(), 1, "nothing written");
    std::fs::remove_dir_all(&dir).unwrap();
}

// S32-3 (owner: the down restores them): a dropped table's triggers, their
// comment and state, its policies, rules, extended statistics, grants (an
// owner's revoke among them), its sequence's grants, a column's settings,
// its replica identity and its publication, and a dropped column's grant,
// are made again by the down from what the catalog held, so the proof
// passes and the migration is written; what the down can't make again, a
// partition's place under its parent, is refused, naming it and how to go
// on.
// covers: R-0591, R-0589
#[tokio::test]
async fn a_dropped_tables_triggers_grants_and_policies_come_back_in_its_down() {
    common::role("morm_mm_reader", "NOLOGIN").await;
    let cfg = config("");
    let dir = temp("attached");
    hand(
        &dir,
        "0001_init",
        "a0",
        None,
        "CREATE TABLE t (id bigint PRIMARY KEY, b text);
         GRANT SELECT (b) ON t TO morm_mm_reader;
         CREATE FUNCTION stamp() RETURNS trigger LANGUAGE plpgsql AS
         $f$ BEGIN RETURN NEW; END $f$;
         CREATE TABLE u (id bigint PRIMARY KEY, n serial, v integer, w integer);
         CREATE TRIGGER u_stamp BEFORE UPDATE ON u FOR EACH ROW EXECUTE FUNCTION stamp();
         CREATE TRIGGER u_off AFTER INSERT ON u FOR EACH ROW EXECUTE FUNCTION stamp();
         ALTER TABLE u DISABLE TRIGGER u_off;
         COMMENT ON TRIGGER u_stamp ON u IS 'stamps';
         GRANT SELECT, INSERT ON u TO morm_mm_reader;
         GRANT USAGE ON SEQUENCE u_n_seq TO morm_mm_reader;
         REVOKE TRUNCATE ON u FROM CURRENT_USER;
         CREATE POLICY u_p ON u FOR SELECT TO morm_mm_reader USING (v > 0);
         CREATE RULE u_r AS ON DELETE TO u DO ALSO NOTIFY u_gone;
         CREATE STATISTICS u_s (dependencies) ON v, w FROM u;
         ALTER TABLE u ALTER COLUMN v SET STATISTICS 500;
         ALTER TABLE u ALTER COLUMN w SET (n_distinct = 5);
         ALTER TABLE u REPLICA IDENTITY FULL;
         CREATE PUBLICATION morm_mm_pub FOR TABLE u;",
        "DROP PUBLICATION morm_mm_pub; DROP TABLE u; DROP FUNCTION stamp(); DROP TABLE t;",
    );
    let models = manifest(vec![model("t", vec![id_col()])]);
    let first = mm(&cfg, &dir, &models, plan(Options::default())).await;
    assert_eq!(first.exit_code(), 3, "{first:#?}");
    let mut answers = Vec::new();
    for d in first.open() {
        assert_eq!(d.kind, "lossy", "{d:?}");
        answers.push(format!("{}=accept", d.id));
    }
    let refs: Vec<&str> = answers.iter().map(String::as_str).collect();
    let out = mm(&cfg, &dir, &models, answered(&refs)).await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");
    for made in [
        "CREATE TRIGGER u_stamp BEFORE UPDATE ON public.u",
        "CREATE TRIGGER u_off AFTER INSERT ON public.u",
        "ALTER TABLE \"public\".\"u\" DISABLE TRIGGER \"u_off\"",
        "COMMENT ON TRIGGER \"u_stamp\" ON \"public\".\"u\" IS 'stamps'",
        "CREATE POLICY \"u_p\" ON \"public\".\"u\" AS PERMISSIVE FOR SELECT TO morm_mm_reader",
        "CREATE RULE u_r AS",
        "CREATE STATISTICS public.u_s (dependencies) ON v, w FROM public.u",
        "ALTER TABLE \"public\".\"u\" ALTER COLUMN \"v\" SET STATISTICS 500",
        "ALTER TABLE \"public\".\"u\" ALTER COLUMN \"w\" SET (n_distinct=5)",
        "ALTER TABLE \"public\".\"u\" REPLICA IDENTITY FULL",
        "ALTER PUBLICATION \"morm_mm_pub\" ADD TABLE \"public\".\"u\"",
        "REVOKE ALL ON TABLE \"public\".\"u\" FROM CURRENT_USER",
        "GRANT SELECT ON TABLE \"public\".\"u\" TO morm_mm_reader",
        "GRANT USAGE ON SEQUENCE public.u_n_seq TO morm_mm_reader",
        "GRANT SELECT (\"b\") ON TABLE \"public\".\"t\" TO morm_mm_reader",
    ] {
        assert!(out.down.contains(made), "no {made:?} in\n{}", out.down);
    }
    assert!(
        out.up
            .contains("DROP TRIGGER \"u_stamp\" ON \"public\".\"u\""),
        "{}",
        out.up
    );
    std::fs::remove_dir_all(&dir).unwrap();

    // A partition the models drop: the down would make it again as a plain
    // table, so it's refused, naming it.
    let dir = temp("attached-partition");
    hand(
        &dir,
        "0001_init",
        "a1",
        None,
        "CREATE TABLE pp (id bigint NOT NULL) PARTITION BY RANGE (id);
         CREATE TABLE pp1 PARTITION OF pp FOR VALUES FROM (0) TO (10);",
        "DROP TABLE pp;",
    );
    let mut pp = model("pp", vec![id_col()]);
    pp.meta.primary_key = &[];
    let models = manifest(vec![pp]);
    let first = mm(&cfg, &dir, &models, plan(Options::default())).await;
    let answers: Vec<String> = first.open().map(|d| format!("{}=accept", d.id)).collect();
    let refs: Vec<&str> = answers.iter().map(String::as_str).collect();
    let out = mm(&cfg, &dir, &models, plan(answered(&refs))).await;
    assert_eq!(out.exit_code(), 2, "{out:#?}");
    assert!(
        out.refusals.iter().any(|r| r
            .contains("\"public\".\"pp1\" is a partition or inheritance child")
            && r.contains("makemigrations --empty")),
        "{out:#?}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// What a database's tables, columns, indexes, rules and sequences hold,
/// each property by a line of its own, read with SQL written for this test
/// alone: neither the list the down's restore reads (`attached`) nor the
/// proof's own comparison (`snapshot`) is behind it, so a property both
/// missed would show here (S32-21).
async fn everything(client: &tokio_postgres::Client) -> Vec<String> {
    const SQL: &[&str] = &[
        "SELECT 'rel ' || oid::regclass || ' ' || concat_ws('|', relkind, relpersistence, \
         relreplident, relrowsecurity, relforcerowsecurity, relowner::regrole, reloptions::text, \
         reltablespace, reloftype::regtype, relispartition, relacl::text, \
         obj_description(oid, 'pg_class')) FROM pg_class \
         WHERE relnamespace = 'public'::regnamespace AND relkind <> 'c'",
        "SELECT 'toast ' || c.oid::regclass || ' ' || COALESCE(t.reloptions::text, '') \
         FROM pg_class c JOIN pg_class t ON t.oid = c.reltoastrelid \
         WHERE c.relnamespace = 'public'::regnamespace",
        "SELECT 'column ' || c.oid::regclass || '.' || a.attname || ' ' || concat_ws('|', \
         format_type(a.atttypid, a.atttypmod), a.attnotnull, a.attidentity, a.attgenerated, \
         a.attstorage, a.attcompression, COALESCE(NULLIF(a.attstattarget, -1)::text, ''), \
         a.attacl::text, col_description(c.oid, a.attnum), \
         (SELECT string_agg(o, ',') FROM unnest(a.attoptions) o WHERE o LIKE 'n_distinct%')) \
         FROM pg_attribute a JOIN pg_class c ON c.oid = a.attrelid \
         WHERE c.relnamespace = 'public'::regnamespace AND a.attnum > 0 AND NOT a.attisdropped",
        // A dropped column comes back last, so the order is a whole table's.
        "SELECT 'order ' || string_agg(a.attname, ',' ORDER BY a.attnum) \
         FROM pg_attribute a WHERE a.attrelid = to_regclass('public.u') AND a.attnum > 0 \
         AND NOT a.attisdropped",
        "SELECT 'index ' || pg_get_indexdef(indexrelid) || concat_ws('|', indisclustered, \
         indisreplident, indisvalid) FROM pg_index WHERE indrelid IN (SELECT oid FROM pg_class \
         WHERE relnamespace = 'public'::regnamespace)",
        "SELECT 'constraint ' || conrelid::regclass || ' ' || conname || ' ' || \
         pg_get_constraintdef(oid, false) || COALESCE(obj_description(oid, 'pg_constraint'), '') \
         FROM pg_constraint WHERE connamespace = 'public'::regnamespace AND conrelid <> 0",
        "SELECT 'rule ' || ev_class::regclass || ' ' || rulename || ev_enabled::text || \
         pg_get_ruledef(oid) FROM pg_rewrite WHERE ev_class IN (SELECT oid FROM pg_class \
         WHERE relnamespace = 'public'::regnamespace)",
        "SELECT 'trigger ' || tgenabled::text || pg_get_triggerdef(oid) FROM pg_trigger \
         WHERE NOT tgisinternal",
        "SELECT 'sequence ' || s.seqrelid::regclass || ' ' || concat_ws('|', \
         s.seqtypid::regtype, s.seqstart, s.seqincrement, s.seqmin, s.seqmax, s.seqcache, \
         s.seqcycle, (SELECT pg_describe_object(refclassid, refobjid, refobjsubid) FROM pg_depend \
         WHERE objid = s.seqrelid AND refobjsubid > 0 AND deptype = 'i')) FROM pg_sequence s",
        "SELECT 'statistics ' || stxname || stxowner::regrole || \
         COALESCE(NULLIF(stxstattarget, -1)::text, '') || stxkind::text || \
         (SELECT string_agg(attname, ',' ORDER BY attname) FROM pg_attribute \
         WHERE attrelid = stxrelid AND attnum = ANY (stxkeys)) FROM pg_statistic_ext",
    ];
    let mut out = Vec::new();
    for sql in SQL {
        for r in client.query(*sql, &[]).await.unwrap() {
            out.push(r.get::<_, Option<String>>(0).unwrap_or_default());
        }
    }
    out.sort();
    out
}

/// Runs makemigrations for `models` on a chain whose one migration is
/// `sql`, every loss accepted, and gives the outcome; one that's written
/// is run up and down on a database of its own, and what [`everything`]
/// reads before and after must be the same.
async fn there_and_back(name: &str, sql: &str, models: Vec<M>) -> Outcome {
    let cfg = config("[lint]\naccept = [\"table-scan:set_type public.keep.x\"]\n");
    let dir = temp(name);
    let models = manifest(models);
    // The down of a chain's first migration isn't run here.
    hand(&dir, "0001_init", "h0", None, sql, "SELECT 1;");
    let first = mm(&cfg, &dir, &models, plan(Options::default())).await;
    let answers: Vec<String> = first
        .open()
        .map(|d| {
            assert_eq!(d.kind, "lossy", "{name}: {d:?}");
            format!("{}=accept", d.id)
        })
        .collect();
    let refs: Vec<&str> = answers.iter().map(String::as_str).collect();
    let out = mm(&cfg, &dir, &models, answered(&refs)).await;
    if out.exit_code() == 0 {
        assert!(matches!(out.status, Status::Written(_)), "{name}: {out:#?}");
        let db = common::database("").await;
        let client = db.session().client();
        client.batch_execute(sql).await.unwrap();
        let before = everything(client).await;
        // One transaction, which keeps the setting a dropped identity's next
        // value is given to its down in.
        client.batch_execute("BEGIN").await.unwrap();
        client.batch_execute(&files_sql(&out.up)).await.unwrap();
        assert_ne!(
            everything(client).await,
            before,
            "{name}: the up did something"
        );
        client.batch_execute(&files_sql(&out.down)).await.unwrap();
        client.batch_execute("COMMIT").await.unwrap();
        let after = everything(client).await;
        let lost: Vec<_> = before.iter().filter(|l| !after.contains(l)).collect();
        let new: Vec<_> = after.iter().filter(|l| !before.contains(l)).collect();
        assert!(
            lost.is_empty() && new.is_empty(),
            "{name}: lost {lost:#?}, new {new:#?}, in\n{}",
            out.down
        );
    } else {
        assert_eq!(out.exit_code(), 2, "{name}: {out:#?}");
        assert_eq!(files::read_chain(&dir).unwrap().len(), 1, "nothing written");
    }
    std::fs::remove_dir_all(&dir).unwrap();
    out
}

// S32-21: whatever a dropped table, column, index, constraint or identity
// had comes back in the down, compared with SQL that shares nothing with
// what morm restores or compares.
// covers: R-0591
#[tokio::test]
async fn a_down_puts_back_everything_what_it_dropped_had() {
    common::role("morm_mm_reader", "NOLOGIN").await;
    let major = common::major(common::database("").await.session().client()).await;
    let keep = || model("keep", vec![id_col()]);
    const KEEP: &str = "CREATE TABLE keep (id bigint PRIMARY KEY);";
    let k = |sql: &str| format!("{KEEP} {sql}");
    // A whole table: its form, its indexes, its identity's sequence, its
    // rules' states.
    let not_null = if major >= 18 {
        "ALTER TABLE u RENAME CONSTRAINT \"u_Req_not_null\" TO req_there;
         COMMENT ON CONSTRAINT req_there ON u IS 'must';
         ALTER TABLE u ALTER CONSTRAINT req_there NO INHERIT;"
    } else {
        ""
    };
    let out = there_and_back(
        "back-table",
        &k(&format!(
            "CREATE UNLOGGED TABLE u (z text, id bigint GENERATED ALWAYS AS IDENTITY \
             (SEQUENCE NAME u_ids START 7) PRIMARY KEY WITH (fillfactor = 70), \"Req\" text NOT \
             NULL, a integer, n serial) WITH (fillfactor = 80, toast.autovacuum_enabled = false);
             CREATE INDEX u_expr ON u ((a + 1), a);
             ALTER INDEX u_expr ALTER COLUMN 1 SET STATISTICS 300;
             ALTER TABLE u CLUSTER ON u_expr;
             COMMENT ON INDEX u_pkey IS 'the key';
             COMMENT ON SEQUENCE u_ids IS 'ids';
             GRANT USAGE ON SEQUENCE u_ids TO morm_mm_reader;
             GRANT SELECT ON SEQUENCE u_n_seq TO morm_mm_reader;
             ALTER SEQUENCE u_ids SET LOGGED;
             ALTER SEQUENCE u_n_seq SET UNLOGGED;
             CREATE UNIQUE INDEX u_req ON u (\"Req\");
             ALTER TABLE u REPLICA IDENTITY USING INDEX u_req;
             CREATE RULE u_off AS ON INSERT TO u DO INSTEAD NOTHING;
             ALTER TABLE u DISABLE RULE u_off;
             CREATE RULE u_always AS ON DELETE TO u DO ALSO NOTIFY gone;
             ALTER TABLE u ENABLE ALWAYS RULE u_always;
             CREATE STATISTICS u_s (ndistinct) ON z, a FROM u;
             ALTER STATISTICS u_s SET STATISTICS 50;
             {not_null}"
        )),
        vec![keep()],
    )
    .await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");
    assert!(
        out.down.contains("CREATE UNLOGGED TABLE") && out.down.contains("DISABLE RULE \"u_off\""),
        "{}",
        out.down
    );
    // Its columns are in the order they were in.
    let at = |c: &str| out.down.find(&format!("\"{c}\" ")).unwrap();
    assert!(at("z") < at("id") && at("id") < at("Req") && at("Req") < at("a"));

    // Names that need quoting, in a statement, a literal and a `DO` block.
    let named = if major >= 18 {
        "ALTER TABLE \"U %I 'q'\" RENAME CONSTRAINT \"U %I 'q'_select_not_null\" TO \"n '%I'\";
         COMMENT ON CONSTRAINT \"n '%I'\" ON \"U %I 'q'\" IS 'a%s''b';"
    } else {
        ""
    };
    let out = there_and_back(
        "back-names",
        &k(&format!(
            "CREATE TABLE \"U %I 'q'\" (\"i \"\"d %s\" integer GENERATED ALWAYS AS IDENTITY \
             (SEQUENCE NAME \"S 'q' %I\"), \"select\" integer NOT NULL CONSTRAINT \"k %L\" \
             UNIQUE WITH (fillfactor = 50));
             ALTER TABLE \"U %I 'q'\" CLUSTER ON \"k %L\";
             COMMENT ON SEQUENCE \"S 'q' %I\" IS 'it''s \\ %s';
             CREATE RULE \"r '%\" AS ON UPDATE TO \"U %I 'q'\" DO INSTEAD NOTHING;
             ALTER TABLE \"U %I 'q'\" ENABLE REPLICA RULE \"r '%\"; {named}"
        )),
        vec![keep()],
    )
    .await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");

    // Another role's table: its owner goes back last, so its grants do too.
    let out = there_and_back(
        "back-owner",
        &k("CREATE TABLE u (id bigint PRIMARY KEY, n serial);
            GRANT morm_mm_reader TO CURRENT_USER;
            ALTER TABLE u OWNER TO morm_mm_reader;
            GRANT SELECT ON u TO PUBLIC;
            CREATE STATISTICS u_s ON id, n FROM u;"),
        vec![keep()],
    )
    .await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");

    // Dropped columns: an identity's and a `serial`'s grants, and
    // statistics that name both a dropped column and one that stays, or two
    // dropped ones.
    let out = there_and_back(
        "back-columns",
        "CREATE TABLE keep (a integer, b integer, n serial, i integer GENERATED BY DEFAULT AS \
         IDENTITY (SEQUENCE NAME keep_other), id bigint PRIMARY KEY, c integer, x text);
         GRANT USAGE ON SEQUENCE keep_n_seq TO morm_mm_reader;
         GRANT USAGE ON SEQUENCE keep_other TO morm_mm_reader;
         COMMENT ON SEQUENCE keep_other IS 'other';
         ALTER TABLE keep ALTER COLUMN x SET STATISTICS 9;
         ALTER TABLE keep ALTER COLUMN x SET STORAGE MAIN;
         CREATE STATISTICS k1 (dependencies) ON a, c FROM keep;
         CREATE STATISTICS k2 (dependencies) ON a, b FROM keep;
         CREATE INDEX keep_c ON keep ((c + 1));
         ALTER INDEX keep_c ALTER COLUMN 1 SET STATISTICS 11;
         ALTER TABLE keep CLUSTER ON keep_c;",
        vec![model("keep", vec![id_col(), col("c", "integer", true)])],
    )
    .await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");
    assert_eq!(
        out.up.matches("DROP STATISTICS public.k2").count(),
        1,
        "dropped once: {}",
        out.up
    );

    // Not dropped, but changed: a type change sets the storage and
    // compression back, a dropped identity takes its sequence's name, and
    // on 18 a dropped NOT NULL has a name.
    let named = if major >= 18 {
        "ALTER TABLE keep RENAME CONSTRAINT keep_r_not_null TO r_there;"
    } else {
        ""
    };
    let out = there_and_back(
        "back-changed",
        &format!(
            "CREATE TABLE keep (id bigint GENERATED BY DEFAULT AS IDENTITY (SEQUENCE NAME ids) \
             PRIMARY KEY, x varchar(20), r integer NOT NULL, q integer);
             ALTER TABLE keep ALTER COLUMN x SET STORAGE EXTERNAL;
             ALTER TABLE keep ALTER COLUMN x SET COMPRESSION pglz;
             ALTER TABLE keep ADD CONSTRAINT keep_q UNIQUE (q) WITH (fillfactor = 60);
             ALTER TABLE keep CLUSTER ON keep_q; {named}"
        ),
        vec![model(
            "keep",
            vec![
                id_col(),
                col("x", "text", true),
                col("r", "integer", true),
                col("q", "integer", true),
            ],
        )],
    )
    .await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");
    assert!(
        out.up.contains("SET STORAGE EXTERNAL"),
        "the up keeps it too: {}",
        out.up
    );
}

// S32-21: what the down can't put back is refused, naming the object and
// the property, and nothing is written, a property no list of morm's holds
// among them.
// covers: R-0591, R-0590
#[tokio::test]
async fn what_a_down_cant_put_back_is_refused_by_name() {
    common::role("morm_mm_reader", "NOLOGIN").await;
    common::role("morm_mm_other", "NOLOGIN").await;
    let keep = || model("keep", vec![id_col()]);
    const KEEP: &str = "CREATE TABLE keep (id bigint PRIMARY KEY);";
    for (name, sql, says) in [
        (
            "partitioned",
            "CREATE TABLE u (id bigint, at date) PARTITION BY RANGE (at);",
            vec!["\"public\".\"u\" is partitioned by RANGE (at)"],
        ),
        (
            "typed",
            "CREATE TYPE ty AS (id bigint, a text); CREATE TABLE u OF ty;",
            vec!["\"public\".\"u\" is a typed table, OF public.ty"],
        ),
        (
            "child",
            "CREATE TABLE u (a integer) INHERITS (keep);",
            vec!["\"public\".\"u\" is a partition or inheritance child of"],
        ),
        (
            "row-type",
            "CREATE TABLE u (id bigint); GRANT USAGE ON TYPE u TO morm_mm_reader;
             COMMENT ON TYPE u IS 'row';",
            vec![
                "table public.u: its grants on its row type",
                "type public.u: its comment was row",
            ],
        ),
        (
            "grantor",
            "CREATE TABLE u (id bigint);
             GRANT SELECT ON u TO morm_mm_reader WITH GRANT OPTION;
             SET ROLE morm_mm_reader; GRANT SELECT ON u TO morm_mm_other; RESET ROLE;",
            vec!["table public.u: its grants was", "by morm_mm_reader"],
        ),
        (
            "key-triggers",
            "CREATE TABLE u (id bigint, k bigint CONSTRAINT u_k REFERENCES keep);
             ALTER TABLE u DISABLE TRIGGER ALL;",
            vec!["constraint u_k on public.u on public.u: its state (tgenabled) was D, and is O"],
        ),
        (
            "extension",
            "CREATE FUNCTION f() RETURNS trigger LANGUAGE plpgsql AS 'BEGIN RETURN NEW; END';
             CREATE TABLE u (id bigint);
             CREATE TRIGGER u_t BEFORE INSERT ON u FOR EACH ROW EXECUTE FUNCTION f();
             ALTER TRIGGER u_t ON u DEPENDS ON EXTENSION plpgsql;",
            vec![
                "trigger u_t on table public.u",
                "depends on extension plpgsql",
            ],
        ),
        (
            "schema",
            "CREATE SCHEMA s AUTHORIZATION morm_mm_other; CREATE TABLE s.u (id bigint);",
            vec!["schema s: its owner was morm_mm_other"],
        ),
        (
            "extension-version",
            "CREATE EXTENSION citext VERSION '1.4';",
            vec!["extension citext: its version was 1.4"],
        ),
        // S32-34: a publication of every table in the schema goes with it,
        // and an extension's script doesn't put back what a person changed.
        (
            "schema-publication",
            "CREATE SCHEMA s; CREATE TABLE s.u (id bigint);
             CREATE PUBLICATION morm_mm_p FOR TABLES IN SCHEMA s;",
            vec!["publication morm_mm_p of the tables in schema s is gone"],
        ),
        (
            "extension-function",
            "CREATE EXTENSION citext;
             REVOKE EXECUTE ON FUNCTION citext_larger(citext, citext) FROM PUBLIC;
             ALTER FUNCTION citext_smaller(citext, citext) COST 77;",
            vec![
                "function public.citext_larger(public.citext,public.citext): its grants was",
                "function public.citext_smaller(public.citext,public.citext): its procost was 77",
            ],
        ),
        (
            "extension-type",
            "CREATE EXTENSION citext; REVOKE USAGE ON TYPE citext FROM PUBLIC;",
            vec!["type public.citext: its grants was"],
        ),
        (
            "extension-wrapper",
            "CREATE EXTENSION postgres_fdw;
             GRANT USAGE ON FOREIGN DATA WRAPPER postgres_fdw TO morm_mm_reader;",
            vec!["foreign-data wrapper postgres_fdw: its grants was"],
        ),
        // S32-28: a statement of Postgres's that fails says how to go on.
        (
            "view",
            "CREATE TABLE u (id bigint); CREATE VIEW v AS SELECT id FROM u;",
            vec!["other objects depend on it", "makemigrations --empty"],
        ),
    ] {
        let out = there_and_back(
            &format!("cant-{name}"),
            &format!("{KEEP} {sql}"),
            vec![keep()],
        )
        .await;
        assert_eq!(out.exit_code(), 2, "{name}: {out:#?}");
        for s in says {
            assert!(
                out.refusals
                    .iter()
                    .any(|r| r.contains(s) && r.contains("makemigrations --empty")),
                "{name}: no {s:?} in {:#?}",
                out.refusals
            );
        }
    }
    // S32-28: an integer column made serial has no sequence, and no op
    // makes one.
    let out = there_and_back(
        "cant-serial",
        "CREATE TABLE keep (id bigint PRIMARY KEY, n integer NOT NULL);",
        vec![model("keep", vec![id_col(), col("n", "serial", false)])],
    )
    .await;
    assert!(
        out.refusals
            .iter()
            .any(|r| r.contains("keep_n_seq") && r.contains("OWNED BY")),
        "{out:#?}"
    );
}

/// A foreign key as the model macro writes it (`schema.rs`'s
/// `constraint_tokens`, pinned by morm's own `schema_tests`): `column`'s, to
/// `table`'s `id`.
fn foreign_key(name: &str, column: &str, table: &str) -> ConstraintMeta {
    ConstraintMeta {
        name: leak(name),
        kind: ConstraintKind::ForeignKey,
        definition: leak(format!(
            "FOREIGN KEY (\"{column}\") REFERENCES \"{table}\" (\"id\")"
        )),
    }
}

/// Runs makemigrations for `models`, then again with every lint finding it
/// refused accepted in `morm.toml` and every loss accepted.
async fn accepting(dir: &Path, models: &Manifest) -> Outcome {
    accepting_as(user(), dir, models).await
}

/// [`accepting`], on the scratch server as `role`.
async fn accepting_as(role: &str, dir: &Path, models: &Manifest) -> Outcome {
    let first = mm(&config_as(role, ""), dir, models, plan(Options::default())).await;
    let keys: Vec<String> = first
        .refusals
        .iter()
        .filter_map(|r| {
            r.strip_prefix("lint: ")?
                .split_once("accept it by adding ")?
                .1
                .split_once(" to [lint]")
                .map(|(key, _)| key.to_owned())
        })
        .collect();
    let cfg = config_as(role, &format!("[lint]\naccept = [{}]\n", keys.join(", ")));
    let answers: Vec<String> = first.open().map(|d| format!("{}=accept", d.id)).collect();
    let answers: Vec<&str> = answers.iter().map(String::as_str).collect();
    mm(&cfg, dir, models, answered(&answers)).await
}

// S32-33: a foreign key to a table whose name a newer Postgres has a
// function of is written at the default min_postgres, and a real call of
// that function on a column of that name is still refused.
// covers: R-0602
#[tokio::test]
async fn a_foreign_key_to_a_table_named_as_a_function_is_written() {
    let cfg = config("");
    let dir = temp("named");
    let mut account = model(
        "account",
        vec![
            id_col(),
            col("timezone", "bigint", false),
            col("gamma", "bigint", false),
        ],
    );
    account.meta.constraints = Box::leak(Box::new([
        foreign_key("__FK_account_timezone__", "timezone", "timezone"),
        foreign_key("__FK_account_gamma__", "gamma", "gamma"),
    ]));
    let models = manifest(vec![
        account,
        model("timezone", vec![id_col()]),
        model("gamma", vec![id_col()]),
    ]);
    let out = accepting(&dir, &models).await;
    assert!(matches!(out.status, Status::Written(_)), "{out:#?}");
    for table in ["timezone", "gamma"] {
        let key = format!("REFERENCES public.{table}(id)");
        assert!(out.up.contains(&key), "no {key} in {}", out.up);
    }
    let called = manifest(vec![
        model("zone", vec![id_col(), col("timezone", "timestamptz", true)])
            .check("c", "CHECK (timezone(\"timezone\") > '2000-01-01')"),
    ]);
    let out = mm(&cfg, &temp("named-called"), &called, Options::default()).await;
    assert_eq!(out.exit_code(), 2, "{out:#?}");
    assert!(
        out.refusals[0].contains("timezone() with one argument")
            && out.refusals[0].contains("write its schema before its name"),
        "{out:#?}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Writes an empty migration into `dir` and gives it `up` and `down`, each
/// with its own markers.
async fn by_hand(cfg: &Config, dir: &Path, models: &Manifest, up: &str, down: &str) -> PathBuf {
    let empty = mm(
        cfg,
        dir,
        models,
        Options {
            empty: true,
            ..Options::default()
        },
    )
    .await;
    let Status::Written(folder) = empty.status else {
        panic!("{empty:#?}");
    };
    std::fs::write(folder.join("up.sql"), format!("{up}\n")).unwrap();
    std::fs::write(folder.join("down.sql"), format!("{down}\n")).unwrap();
    folder
}

/// Applies `chain` to `live` as step 33's gate does, checking both reads.
async fn gated(live: &mut morm_migrate::scratch::ScratchDb, chain: &[files::Migration]) {
    let mut parent: &[String] = &[];
    for m in chain {
        let before = live.read().await.unwrap().restrict(parent).fingerprint();
        assert_eq!(before, m.meta.schema_before, "before {}", m.dir.display());
        live.replay(&[m.chain_migration().unwrap()]).await.unwrap();
        let objects = fingerprint::read_after(&m.meta.objects, parent);
        let after = live.read().await.unwrap().restrict(&objects).fingerprint();
        assert_eq!(after, m.meta.schema_after, "after {}", m.dir.display());
        parent = &m.meta.objects;
    }
}

// S32-35: what step 33's gate reads, the live database restricted to the
// parent's `objects` before an up, none for the first, and to its own and
// its parent's after it, gives each migration's fingerprints, on a database
// with objects the chain doesn't manage, over a chain that drops a table.
// S32-34's way on too: a publication's schema taken out by hand first.
// covers: R-0595, R-0591
#[tokio::test]
async fn a_restricted_live_read_matches_every_migration_from_the_first() {
    let cfg = config("");
    let dir = temp("gate");
    let item = || model("item", vec![id_col(), col("name", "text", true)]);
    let both = manifest(vec![item(), model("log", vec![id_col()]).schema("s")]);
    let one = manifest(vec![item()]);
    let first = mm(&cfg, &dir, &both, Options::default()).await;
    assert_eq!(first.exit_code(), 0, "{first:#?}");
    by_hand(
        &cfg,
        &dir,
        &both,
        "-- morm:step tx\nCREATE PUBLICATION morm_mm_gate FOR TABLES IN SCHEMA s;",
        "-- morm:step tx\nDROP PUBLICATION morm_mm_gate;",
    )
    .await;
    let sealed = mm(&cfg, &dir, &both, Options::default()).await;
    assert_eq!(sealed.status, Status::NoChanges, "{sealed:#?}");
    let accept = async || {
        let open = mm(&cfg, &dir, &one, plan(Options::default())).await;
        let answers: Vec<String> = open.open().map(|d| format!("{}=accept", d.id)).collect();
        let answers: Vec<&str> = answers.iter().map(String::as_str).collect();
        mm(&cfg, &dir, &one, answered(&answers)).await
    };
    let refused = accept().await;
    assert_eq!(refused.exit_code(), 2, "{refused:#?}");
    assert!(
        refused.refusals.iter().any(|r| r.contains(
            "publication morm_mm_gate of the tables in schema s is gone; no op of morm's \
             restores that, so drop or change it in an earlier migration of your own"
        )),
        "{refused:#?}"
    );
    by_hand(
        &cfg,
        &dir,
        &both,
        "-- morm:step tx\nALTER PUBLICATION morm_mm_gate DROP TABLES IN SCHEMA s;",
        "-- morm:step tx\nALTER PUBLICATION morm_mm_gate ADD TABLES IN SCHEMA s;",
    )
    .await;
    let sealed = mm(&cfg, &dir, &both, Options::default()).await;
    assert_eq!(sealed.status, Status::NoChanges, "{sealed:#?}");
    let dropped = accept().await;
    assert!(matches!(dropped.status, Status::Written(_)), "{dropped:#?}");

    let chain = files::read_chain(&dir).unwrap();
    assert_eq!(chain.len(), 4);
    let mut live = common::database(
        "CREATE SCHEMA other; CREATE TABLE other.mine (a int); CREATE TABLE theirs (b text);",
    )
    .await;
    gated(&mut live, &chain).await;
    live.drop().await.unwrap();

    // A chain whose first migration is written by hand.
    let hand_first = temp("gate-hand");
    by_hand(
        &cfg,
        &hand_first,
        &one,
        "-- morm:step tx\nCREATE TABLE item (id bigint PRIMARY KEY, name text);",
        "-- morm:step tx\nDROP TABLE item;",
    )
    .await;
    let sealed = mm(&cfg, &hand_first, &one, Options::default()).await;
    assert_eq!(sealed.status, Status::NoChanges, "{sealed:#?}");
    let m = &files::read_chain(&hand_first).unwrap()[0].meta;
    assert_eq!(m.schema_before, Schema::default().fingerprint());
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::remove_dir_all(&hand_first).unwrap();
}

// S32-43: what a fresh database has of its own, the schema `public`, its
// comment and grants, and `plpgsql`, is in neither fingerprint of a
// migration until one changes it, so step 33's gate takes each migration on
// a database where an administrator locked `public` down, changed it or
// dropped it, or dropped `plpgsql`; `rebase-chain` keeps it so. A
// migration that changes one of them manages it from then on.
// covers: R-0595, R-0596
#[tokio::test]
async fn a_database_whose_own_objects_an_administrator_changed_matches_too() {
    let cfg = config("");
    let item = |more: &[&str]| {
        let mut cols = vec![id_col()];
        cols.extend(more.iter().map(|c| col(c, "text", true)));
        model("item", cols).schema("app")
    };
    let dir = temp("own");
    for more in [&["name"][..], &["name", "note"]] {
        let out = mm(&cfg, &dir, &manifest(vec![item(more)]), Options::default()).await;
        assert!(matches!(out.status, Status::Written(_)), "{out:#?}");
    }
    // Another branch's, after the first, which rebase-chain then moves.
    let side = temp("own-side");
    copy_dir(&dir.join("0001_migration"), &side.join("0001_migration"));
    let log = || model("log", vec![id_col()]).schema("app");
    let out = mm(
        &cfg,
        &side,
        &manifest(vec![item(&["name"]), log()]),
        Options {
            name: Some("z_log".to_owned()),
            ..Options::default()
        },
    )
    .await;
    assert!(matches!(out.status, Status::Written(_)), "{out:#?}");
    copy_dir(&side.join("0002_z_log"), &dir.join("0002_z_log"));
    let scratch = Scratch::from_config(&cfg).unwrap();
    let rebased = rebase_chain(&scratch, &dir).await.unwrap();
    scratch.finish().await.unwrap();
    assert!(matches!(rebased, Rebased::Moved { .. }), "{rebased:?}");
    let models = || manifest(vec![item(&["name", "note"]), log()]);
    by_hand(
        &cfg,
        &dir,
        &models(),
        "-- morm:step tx\nCREATE TABLE app.extra (id int);",
        "-- morm:step tx\nDROP TABLE app.extra;",
    )
    .await;
    let sealed = mm(&cfg, &dir, &models(), plan(Options::default())).await;
    assert!(sealed.sealed.is_some(), "{sealed:#?}");
    mm(&cfg, &dir, &models(), Options::default()).await;
    let chain = files::read_chain(&dir).unwrap();
    assert_eq!(chain.len(), 4);
    for m in &chain {
        assert!(
            !m.meta
                .objects
                .iter()
                .any(|o| o.contains("\"public\"") || o.contains("plpgsql")),
            "{:?}",
            m.meta.objects
        );
    }
    for sql in [
        "",
        "REVOKE ALL ON SCHEMA public FROM PUBLIC",
        "REVOKE ALL ON SCHEMA public FROM PUBLIC; DROP SCHEMA public",
        "COMMENT ON SCHEMA public IS 'ours'",
        "COMMENT ON SCHEMA public IS NULL; GRANT ALL ON SCHEMA public TO PUBLIC",
        "DROP EXTENSION plpgsql",
        "DROP SCHEMA public; DROP EXTENSION plpgsql",
    ] {
        let mut live = common::database(sql).await;
        gated(&mut live, &chain).await;
        live.drop().await.unwrap();
    }

    // One that changes `public`'s comment manages it from then on.
    let dir2 = temp("own-changed");
    let none = manifest(vec![]);
    by_hand(
        &cfg,
        &dir2,
        &none,
        "-- morm:step tx\nCOMMENT ON SCHEMA public IS 'ours';",
        "-- morm:step tx\nCOMMENT ON SCHEMA public IS 'standard public schema';",
    )
    .await;
    let out = mm(&cfg, &dir2, &none, Options::default()).await;
    assert!(out.sealed.is_some(), "{out:#?}");
    let chain = files::read_chain(&dir2).unwrap();
    assert_eq!(chain[0].meta.objects, ["schema \"public\""]);
    let mut live = common::database("COMMENT ON SCHEMA public IS 'theirs'").await;
    gated(&mut live, &chain).await;
    live.drop().await.unwrap();
    for d in [dir, side, dir2] {
        std::fs::remove_dir_all(&d).unwrap();
    }
}

// Question 10 (owner: (a)): a grant Postgres gives a new object by itself is
// in neither a migration's `objects` nor its fingerprints, so step 33's gate
// takes each migration on a database whose `ALTER DEFAULT PRIVILEGES` gives
// more or fewer. One the chain grants or revokes itself is, and one changed
// by hand since is seen.
// covers: R-0595, R-0596
#[tokio::test]
async fn a_new_objects_default_grants_are_managed_only_once_the_chain_sets_them() {
    const ROLE: &str = "morm_mm_grants";
    const OWNER: &str = "morm_mm_grants_owner";
    const READER: &str = "morm_mm_grants_reader";
    common::role(OWNER, "NOLOGIN").await;
    common::role(READER, "NOLOGIN").await;
    common::role(ROLE, "LOGIN CREATEDB").await;
    common::admin()
        .await
        .batch_execute(&format!("GRANT {OWNER} TO {ROLE}"))
        .await
        .unwrap();
    let cfg = config_as(ROLE, "");
    let dir = temp("grants");
    let t = || {
        manifest(vec![model(
            "t",
            vec![
                id_col(),
                labels(col("m", "public.mood", true), &["sad", "ok"]),
            ],
        )])
    };
    // The type by hand, and the table from the models, in the same run.
    let type_up = "-- morm:step tx\nCREATE TYPE mood AS ENUM ('sad', 'ok');";
    let type_down = "-- morm:step tx\nDROP TYPE mood;";
    by_hand(&cfg, &dir, &t(), type_up, type_down).await;
    let out = mm(&cfg, &dir, &t(), Options::default()).await;
    assert!(matches!(out.status, Status::Written(_)), "{out:#?}");
    let function =
        |name: &str| format!("CREATE FUNCTION {name} RETURNS int LANGUAGE sql AS 'SELECT 1';");
    for (up, down) in [
        (
            format!(
                "{} CREATE PROCEDURE p() LANGUAGE sql AS 'SELECT 1'; CREATE DOMAIN d AS int; \
                 CREATE TYPE c AS (a int); \
                 {} GRANT EXECUTE ON FUNCTION granted() TO PUBLIC; \
                 {} REVOKE EXECUTE ON FUNCTION revoked() FROM PUBLIC; \
                 {} GRANT EXECUTE ON FUNCTION shared() TO {READER}; \
                 CREATE SCHEMA s; GRANT ALL ON SCHEMA s TO {OWNER}; SET LOCAL ROLE {OWNER}; \
                 {} GRANT EXECUTE ON FUNCTION s.theirs() TO {READER}; RESET ROLE;",
                function("plain(a int)"),
                function("granted()"),
                function("revoked()"),
                function("shared()"),
                function("s.theirs()"),
            ),
            format!(
                "SET LOCAL ROLE {OWNER}; DROP FUNCTION s.theirs(); RESET ROLE; DROP SCHEMA s; \
                 DROP FUNCTION shared(), revoked(), granted(), plain(int); DROP PROCEDURE p(); \
                 DROP TYPE c; DROP DOMAIN d;"
            ),
        ),
        // Made again, a function has its default grants again.
        (
            format!(
                "DROP FUNCTION granted(), revoked(); {} {}",
                function("granted()"),
                function("revoked()")
            ),
            format!(
                "DROP FUNCTION granted(), revoked(); {} {} \
                 GRANT EXECUTE ON FUNCTION granted() TO PUBLIC; \
                 REVOKE EXECUTE ON FUNCTION revoked() FROM PUBLIC;",
                function("granted()"),
                function("revoked()")
            ),
        ),
        (
            "REVOKE EXECUTE ON FUNCTION plain(int) FROM PUBLIC; \
             GRANT USAGE ON TYPE mood TO PUBLIC;"
                .to_owned(),
            "GRANT EXECUTE ON FUNCTION plain(int) TO PUBLIC;".to_owned(),
        ),
    ] {
        let sql = |s: &str| format!("-- morm:step tx\n{s}");
        by_hand(&cfg, &dir, &t(), &sql(&up), &sql(&down)).await;
        let out = mm(&cfg, &dir, &t(), Options::default()).await;
        assert!(out.sealed.is_some(), "{out:#?}");
    }
    let chain = files::read_chain(&dir).unwrap();
    assert_eq!(chain.len(), 5);
    let to = |kind: &str, schema: &str, name: &str, args: &str, who: &str| {
        let privilege = if kind == "type" { "USAGE" } else { "EXECUTE" };
        format!(
            "grant \"{kind}\" \"{schema}\" \"{name}\" \"-\" \"{args}\" \"{who}\" \"{privilege}\" \"-\""
        )
    };
    let reader = format!("role:{READER}");
    let shared = [
        to("function", "public", "shared", "", &reader),
        to("function", "s", "theirs", "", &reader),
    ];
    let first = [
        to("function", "public", "granted", "", "public"),
        to("function", "public", "revoked", "", "public"),
    ];
    let last = [
        to("function", "public", "plain", "a integer", "public"),
        to("type", "public", "mood", "-", "public"),
    ];
    let none = &[][..];
    for (i, own) in [none, none, &first[..], none, &last[..]]
        .into_iter()
        .enumerate()
    {
        let m = &chain[i];
        let mut want = own.to_vec();
        if i > 1 {
            want.extend(shared.clone());
            want.push(format!(
                "grant \"schema\" \"s\" \"-\" \"-\" \"-\" \"role:{OWNER}\" \"CREATE\" \"-\""
            ));
            want.push(format!(
                "grant \"schema\" \"s\" \"-\" \"-\" \"-\" \"role:{OWNER}\" \"USAGE\" \"-\""
            ));
        }
        want.sort();
        let got = m.meta.objects.iter().filter(|o| o.starts_with("grant "));
        let got: Vec<&String> = got.collect();
        assert_eq!(got, want.iter().collect::<Vec<_>>(), "{}", m.dir.display());
    }
    let less = |of: &str| {
        format!(
            "ALTER DEFAULT PRIVILEGES {of} REVOKE EXECUTE ON FUNCTIONS FROM PUBLIC; \
             ALTER DEFAULT PRIVILEGES {of} REVOKE USAGE ON TYPES FROM PUBLIC;"
        )
    };
    for sql in [
        String::new(),
        less(""),
        less(&format!("FOR ROLE CURRENT_USER, {OWNER}")),
        "ALTER DEFAULT PRIVILEGES REVOKE EXECUTE ON FUNCTIONS FROM CURRENT_USER; \
         ALTER DEFAULT PRIVILEGES REVOKE USAGE ON TYPES FROM CURRENT_USER; \
         ALTER DEFAULT PRIVILEGES REVOKE TRUNCATE ON TABLES FROM CURRENT_USER;"
            .to_owned(),
        format!(
            "ALTER DEFAULT PRIVILEGES GRANT EXECUTE ON FUNCTIONS TO {READER}; \
             ALTER DEFAULT PRIVILEGES GRANT SELECT ON TABLES TO PUBLIC;"
        ),
    ] {
        let mut live = common::database(&sql).await;
        gated(&mut live, &chain).await;
        live.drop().await.unwrap();
    }
    // Changed by hand after the third, one it set itself is seen.
    let meta = &chain[2].meta;
    for (sql, seen) in [
        ("REVOKE EXECUTE ON FUNCTION granted() FROM PUBLIC", true),
        ("GRANT EXECUTE ON FUNCTION revoked() TO PUBLIC", true),
        ("REVOKE EXECUTE ON FUNCTION plain(int) FROM PUBLIC", false),
        ("REVOKE USAGE ON TYPE mood FROM PUBLIC", false),
    ] {
        let mut live = common::database("").await;
        gated(&mut live, &chain[..3]).await;
        common::run(live.session().client(), sql).await;
        let now = live.read().await.unwrap().restrict(&meta.objects);
        assert_eq!(now.fingerprint() != meta.schema_after, seen, "{sql}");
        live.drop().await.unwrap();
    }

    // Moved after another branch's, a migration's grants stay its own.
    let side = temp("grants-side");
    for m in &chain[..2] {
        copy_dir(&m.dir, &side.join(m.dir.file_name().unwrap()));
    }
    for m in &chain[2..] {
        std::fs::remove_dir_all(&m.dir).unwrap();
    }
    for (dir, name, grant) in [
        (
            &dir,
            "one()",
            "REVOKE EXECUTE ON FUNCTION one() FROM PUBLIC;",
        ),
        (&side, "two()", "GRANT EXECUTE ON FUNCTION two() TO PUBLIC;"),
    ] {
        let up = format!("-- morm:step tx\n{} {grant}", function(name));
        let down = format!("-- morm:step tx\nDROP FUNCTION {name};");
        let named = Options {
            empty: true,
            name: Some(name[..3].to_owned()),
            ..Options::default()
        };
        let Status::Written(folder) = mm(&cfg, dir, &t(), named).await.status else {
            panic!("{name} isn't written");
        };
        std::fs::write(folder.join("up.sql"), up).unwrap();
        std::fs::write(folder.join("down.sql"), down).unwrap();
        let out = mm(&cfg, dir, &t(), Options::default()).await;
        assert!(out.sealed.is_some(), "{out:#?}");
    }
    copy_dir(&side.join("0003_two"), &dir.join("0003_two"));
    let scratch = Scratch::from_config(&cfg).unwrap();
    let rebased = rebase_chain(&scratch, &dir).await.unwrap();
    scratch.finish().await.unwrap();
    assert!(matches!(rebased, Rebased::Moved { .. }), "{rebased:?}");
    let chain = files::read_chain(&dir).unwrap();
    let last = &chain.last().unwrap().meta.objects;
    for name in ["one", "two"] {
        assert!(
            last.contains(&to("function", "public", name, "", "public")),
            "{last:?}"
        );
    }
    let mut live = common::database(&less("")).await;
    gated(&mut live, &chain).await;
    live.drop().await.unwrap();
    for d in [dir, side] {
        std::fs::remove_dir_all(&d).unwrap();
    }
}

/// A table of prices, the chain's first migration, and a trigger on it when
/// `trigger` gives its body.
fn prices(dir: &Path, more: &str, trigger: Option<&str>) {
    let mut up = format!(
        "CREATE TABLE item (id bigint PRIMARY KEY, name text NOT NULL, price numeric(10,2)); {more}"
    );
    if let Some(body) = trigger {
        up.push_str(&format!(
            "CREATE FUNCTION f() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN {body} \
             RETURN NEW; END $$;
             CREATE TRIGGER g BEFORE UPDATE ON item FOR EACH ROW EXECUTE FUNCTION f();"
        ));
    }
    hand(dir, "0001_init", "p0", None, &up, "SELECT 1;");
}

fn item_columns() -> Vec<ColumnMeta> {
    vec![
        id_col(),
        col("name", "text", false),
        col("price", "numeric(10,2)", true),
    ]
}

// S32-36 (owner: (a)): a made-up row a constraint the migration adds
// refuses is left out of the proof, and the run says so; one a constraint
// the chain had already refuses is still refused.
// covers: R-0593, R-0587, R-0589
#[tokio::test]
async fn made_up_rows_a_new_constraint_refuses_are_left_out() {
    const ROLE: &str = "morm_mm_plain";
    common::role(ROLE, "LOGIN CREATEDB").await;
    let checked = || {
        manifest(vec![
            model("item", item_columns()).check("c", "CHECK (price >= 0)"),
        ])
    };
    let unique = || {
        let mut m = model("item", item_columns());
        m.meta.constraints = Box::leak(
            vec![ConstraintMeta {
                name: "u",
                kind: ConstraintKind::Unique,
                definition: "UNIQUE (\"price\")",
            }]
            .into_boxed_slice(),
        );
        manifest(vec![m])
    };
    let dropped = || model("item", vec![id_col(), col("price", "numeric(10,2)", true)]);
    let coded = || {
        let mut columns = item_columns();
        columns.push(ColumnMeta {
            default: Some("'x'"),
            ..col("code", "text", false)
        });
        manifest(vec![
            model("item", columns).check("c", "CHECK (code ~ '^[A-Z]{3}$')"),
        ])
    };
    let line = || {
        let mut m = model("line", vec![id_col(), col("item", "bigint", false)]);
        m.meta.constraints =
            Box::leak(vec![foreign_key("line_item_fkey", "item", "item")].into_boxed_slice());
        m
    };
    // The chain's trigger breaks on rows the new CHECK takes, as before.
    let broken = Some("IF NEW.price > 0 THEN PERFORM 1 / 0; END IF;");
    struct Case {
        name: &'static str,
        more: &'static str,
        trigger: Option<&'static str>,
        models: Manifest,
        /// What the refusal says, or `None` when it's written.
        refused: Option<&'static str>,
        /// What the run says was left out.
        left_out: &'static [&'static str],
    }
    let cases = [
        Case {
            name: "check",
            more: "",
            trigger: None,
            models: checked(),
            refused: None,
            left_out: &[
                "1 of the ",
                "rows made up for public.item left out of the proof",
                "the constraint c the migration adds to public.item",
            ],
        },
        // The same name with another condition is another constraint.
        Case {
            name: "check-changed",
            more: "ALTER TABLE item ADD CONSTRAINT c CHECK (price > -10);",
            trigger: None,
            models: checked(),
            refused: None,
            left_out: &["the constraint c the migration adds to public.item"],
        },
        Case {
            name: "unique",
            more: "",
            trigger: None,
            models: unique(),
            refused: None,
            left_out: &["the constraint u the migration adds to public.item"],
        },
        // The rows of \"line\" that name no item.
        Case {
            name: "foreign-key",
            more: "CREATE TABLE line (id bigint PRIMARY KEY, item bigint NOT NULL);
                   ALTER TABLE item ADD CHECK (id <> 1);",
            trigger: None,
            models: manifest(vec![
                model("item", item_columns()).check("item_id_check", "CHECK (id <> 1)"),
                line(),
            ]),
            refused: None,
            left_out: &[
                "1 of the 16 rows made up for public.line left out",
                "the constraint line_item_fkey the migration adds to public.line",
            ],
        },
        Case {
            name: "required-dropped",
            more: "CREATE TABLE line (id bigint PRIMARY KEY, item bigint NOT NULL REFERENCES item);",
            trigger: None,
            models: manifest(vec![dropped(), line()]),
            refused: None,
            left_out: &[
                "no rows made up for public.item, since the down makes name again",
                "a rollback fails on a database where public.item holds a row",
            ],
        },
        // A required column made a generated one, which the row with no price
        // has no value for; the down keeps the others' values.
        Case {
            name: "made-generated",
            more: "",
            trigger: None,
            models: manifest(vec![model(
                "item",
                vec![
                    id_col(),
                    ColumnMeta {
                        generated: Some("(price)::text"),
                        ..col("name", "text", false)
                    },
                    col("price", "numeric(10,2)", true),
                ],
            )]),
            refused: None,
            left_out: &[
                // A row with the same id went in once it was left out, and
                // counts as there (S32-45).
                "1 of the 16 rows made up for public.item left out",
                "the NOT NULL the migration adds to public.item.name",
            ],
        },
        // Constraints on two tables: each refuses rows of its own.
        Case {
            name: "two-tables",
            more: "CREATE TABLE line (id bigint PRIMARY KEY, item bigint NOT NULL);",
            trigger: None,
            models: manifest(vec![
                model("item", item_columns()).check("c", "CHECK (price >= 0)"),
                model("line", vec![id_col(), col("item", "bigint", false)])
                    .check("l", "CHECK (item >= 0)"),
            ]),
            refused: None,
            left_out: &[
                "1 of the 16 rows made up for public.item left out",
                "the constraint c the migration adds to public.item",
                "2 of the 16 rows made up for public.line left out",
                "the constraint l the migration adds to public.line",
            ],
        },
        // A column the down can only make again with one value, where each
        // row needs its own.
        Case {
            name: "unique-dropped",
            more: "ALTER TABLE item ADD COLUMN code text NOT NULL DEFAULT '' UNIQUE;",
            trigger: None,
            models: manifest(vec![model("item", item_columns())]),
            refused: None,
            left_out: &["no rows made up for public.item, since the down makes code again"],
        },
        // A column whose own default its new constraint refuses (S32-42), and
        // what the refusal says to do, the constraint in the next one.
        Case {
            name: "default",
            more: "",
            trigger: None,
            models: coded(),
            refused: Some("gives public.item.code, which the constraint c"),
            left_out: &[],
        },
        Case {
            name: "default-then",
            more: "ALTER TABLE item ADD code text NOT NULL DEFAULT 'x';",
            trigger: None,
            models: coded(),
            refused: None,
            left_out: &["refused by the constraint c", "none is left"],
        },
        Case {
            name: "broken-trigger",
            more: "",
            trigger: broken,
            models: checked(),
            refused: None,
            left_out: &[
                "the constraint c the migration adds to public.item",
                "an error in the trigger function f (ERROR: division by zero)",
            ],
        },
    ];
    for c in cases {
        let dir = temp(&format!("left-{}", c.name));
        prices(&dir, c.more, c.trigger);
        // A scratch server's role is usually no superuser.
        let out = accepting_as(ROLE, &dir, &c.models).await;
        match c.refused {
            None => assert!(
                matches!(out.status, Status::Written(_)),
                "{}: {out:#?}",
                c.name
            ),
            Some(why) => {
                assert_eq!(out.status, Status::Refused, "{}: {out:#?}", c.name);
                assert!(
                    out.refusals.iter().any(|r| r.contains(why)),
                    "{}: {out:#?}",
                    c.name
                );
            }
        }
        for l in c.left_out {
            assert!(
                out.left_out.iter().any(|n| n.contains(l)),
                "{}: no {l:?} in {:#?}",
                c.name,
                out.left_out
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

// S32-36 and question 8 (owner: (a)): the same for a migration written by
// hand, for a constraint added `NOT VALID` too, whose rows only a later
// update refuses, and for one a concurrent index or an enum's new label
// puts in steps of their own. What a constraint the chain had already
// refuses stays refused.
// covers: R-0593, R-0949
#[tokio::test]
async fn a_hand_written_constraints_rows_are_left_out_too() {
    let cfg = config("");
    const DROP_C: &str = "-- morm:step tx\nALTER TABLE item DROP CONSTRAINT c;";
    let broken = Some("IF NEW.price > 0 THEN PERFORM 1 / 0; END IF;");
    for (name, more, trigger, up, down, says) in [
        (
            "not-valid",
            "",
            None,
            "-- morm:step tx\nALTER TABLE item ADD CONSTRAINT c CHECK (price >= 0) NOT VALID;",
            DROP_C,
            Ok("rows made up for public.item left out after the up, 1 of 16 when updated"),
        ),
        // The rows left still run the trigger.
        (
            "not-valid-broken",
            "",
            broken,
            "-- morm:step tx\nALTER TABLE item ADD CONSTRAINT c CHECK (price >= 0) NOT VALID;",
            DROP_C,
            Ok("an error in the trigger function f (ERROR: division by zero)"),
        ),
        (
            "check",
            "",
            None,
            "-- morm:step tx\nALTER TABLE item ADD CONSTRAINT c CHECK (price >= 0);",
            DROP_C,
            Ok("the constraint c the migration adds to public.item"),
        ),
        (
            "validated-later",
            "",
            None,
            "-- morm:step tx\nALTER TABLE item ADD CONSTRAINT c CHECK (price >= 0) NOT VALID;\n\
             -- morm:step tx\nALTER TABLE item VALIDATE CONSTRAINT c;",
            DROP_C,
            Ok("the constraint c the migration adds to public.item"),
        ),
        (
            "concurrently",
            "",
            None,
            "-- morm:step no-tx\nCREATE UNIQUE INDEX CONCURRENTLY u ON item (price);",
            "-- morm:step no-tx\nDROP INDEX CONCURRENTLY u;",
            Ok("the constraint u the migration adds to public.item"),
        ),
        (
            "not-null",
            "",
            None,
            "-- morm:step tx\nALTER TABLE item ALTER price SET NOT NULL;",
            "-- morm:step tx\nALTER TABLE item ALTER price DROP NOT NULL;",
            Ok("the NOT NULL the migration adds to public.item.price"),
        ),
        // The label is used in a step after the one that adds it, and the
        // down loses the column, so only the up's second run breaks it for
        // some rows.
        (
            "label",
            "CREATE TYPE mood AS ENUM ('sad'); ALTER TABLE item ADD m mood;",
            None,
            "-- morm:step no-tx\nALTER TYPE mood ADD VALUE 'ok';\n\
             -- morm:step tx\nUPDATE item SET m = 'ok' WHERE m IS NULL; \
             ALTER TABLE item ADD CONSTRAINT c CHECK (m <> 'ok' OR price >= 0);",
            "-- morm:step tx\nALTER TABLE item DROP CONSTRAINT c; ALTER TABLE item DROP m; \
             DROP TYPE mood; CREATE TYPE mood AS ENUM ('sad'); ALTER TABLE item ADD m mood;",
            Ok("the constraint c the migration adds to public.item"),
        ),
        // The rows come through a copy into a table the migration makes.
        (
            "copied",
            "",
            None,
            "-- morm:step tx\nCREATE TABLE cheap (p numeric CHECK (p < 2)); \
             INSERT INTO cheap SELECT price FROM item;",
            "-- morm:step tx\nDROP TABLE cheap;",
            Ok("rows made up for public.item left out"),
        ),
        // A domain's constraint comes to the table with the column's type.
        (
            "domain",
            "CREATE DOMAIN pos AS numeric CONSTRAINT d CHECK (VALUE >= 0);",
            None,
            "-- morm:step tx\nALTER TABLE item ALTER price TYPE pos;",
            "-- morm:step tx\nALTER TABLE item ALTER price TYPE numeric(10,2);",
            Ok("the constraint d of public.pos, which the migration gives a column"),
        ),
        // A column of a domain holds only NULL, which this refuses.
        (
            "domain-check",
            "CREATE DOMAIN money2 AS numeric; ALTER TABLE item ADD m money2;",
            None,
            "-- morm:step tx\nALTER DOMAIN money2 ADD CONSTRAINT d CHECK (VALUE IS NOT NULL);",
            "-- morm:step tx\nALTER DOMAIN money2 DROP CONSTRAINT d;",
            Ok("the check the migration adds to the domain of public.item's column m"),
        ),
        // The values the constraint reads are the up's own, and none is right
        // (S32-42): of a column it adds, with nothing to fill it, a backfill
        // that matches no row, or a wrong default;
        (
            "required-added",
            "",
            None,
            "-- morm:step tx\nALTER TABLE item ADD m integer NOT NULL;",
            "-- morm:step tx\nALTER TABLE item DROP m;",
            Err(
                "by the value this migration gives public.item.m, which the NOT NULL the \
                 migration adds to public.item.m reads: give it one the constraint takes; or do \
                 it in two migrations",
            ),
        ),
        (
            "backfill-none",
            "",
            None,
            "-- morm:step tx\nALTER TABLE item ADD m int; UPDATE item SET m = 1 WHERE false; \
             ALTER TABLE item ALTER m SET NOT NULL;",
            "-- morm:step tx\nALTER TABLE item DROP m;",
            Err("gives public.item.m"),
        ),
        (
            "default",
            "",
            None,
            "-- morm:step tx\nALTER TABLE item ADD code text NOT NULL DEFAULT 'x', \
             ADD CONSTRAINT c CHECK (code ~ '^[A-Z]{3}$');",
            "-- morm:step tx\nALTER TABLE item DROP code;",
            Err("gives public.item.code, which the constraint c"),
        ),
        // and what it says to do then, the constraint in the next one.
        (
            "default-then",
            "ALTER TABLE item ADD code text NOT NULL DEFAULT 'x';",
            None,
            "-- morm:step tx\nALTER TABLE item ADD CONSTRAINT c CHECK (code ~ '^[A-Z]{3}$');",
            DROP_C,
            Ok("the constraint c the migration adds to public.item"),
        ),
        (
            "domain-added",
            "CREATE DOMAIN code AS text CONSTRAINT d CHECK (VALUE ~ '^[A-Z]{3}$');",
            None,
            "-- morm:step tx\nALTER TABLE item ADD m code DEFAULT 'x';",
            "-- morm:step tx\nALTER TABLE item DROP m;",
            Err("gives public.item.m, which the constraint d of public.code"),
        ),
        // of one it had, before the constraint or after it;
        (
            "backfill",
            "",
            None,
            "-- morm:step tx\nUPDATE item SET price = -5; \
             ALTER TABLE item ADD CONSTRAINT c CHECK (price >= 0);",
            DROP_C,
            Err("gives public.item.price"),
        ),
        (
            "backfill-after",
            "",
            None,
            "-- morm:step tx\nALTER TABLE item ADD CONSTRAINT c CHECK (price >= 0) NOT VALID;\n\
             -- morm:step tx\nDO $$ BEGIN UPDATE item SET price = -5; END $$;",
            DROP_C,
            Err("gives public.item.price"),
        ),
        // with the table's triggers off, by a trigger it makes, by another
        // table's key, under a new name or with the type;
        (
            "backfill-off",
            "",
            Some("PERFORM 1;"),
            "-- morm:step tx\nALTER TABLE item DISABLE TRIGGER USER; UPDATE item SET price = -5; \
             ALTER TABLE item ENABLE TRIGGER USER; \
             ALTER TABLE item ADD CONSTRAINT c CHECK (price >= 0);",
            DROP_C,
            Err("gives public.item.price"),
        ),
        // where a `DO` block or a function the up calls turns them off itself,
        // which only its body shows, and under a setting that stops them
        // (S32-65);
        (
            "backfill-off-do",
            "",
            Some("PERFORM 1;"),
            "-- morm:step tx\nDO $$ BEGIN ALTER TABLE item DISABLE TRIGGER USER; \
             UPDATE item SET price = -5; ALTER TABLE item ENABLE TRIGGER USER; END $$; \
             ALTER TABLE item ADD CONSTRAINT c CHECK (price >= 0);",
            DROP_C,
            Err(
                "gives public.item.price, as far as can be told where a DO block or a function \
                 turns triggers off, which the constraint c",
            ),
        ),
        (
            "backfill-off-function",
            "CREATE FUNCTION quiet() RETURNS void LANGUAGE plpgsql AS $$ BEGIN \
             ALTER TABLE item DISABLE TRIGGER USER; UPDATE item SET price = -5; \
             ALTER TABLE item ENABLE TRIGGER USER; END $$; \
             CREATE FUNCTION via() RETURNS void BEGIN ATOMIC SELECT quiet(); END;",
            None,
            "-- morm:step tx\nSELECT via(); \
             ALTER TABLE item ADD CONSTRAINT c CHECK (price >= 0);",
            DROP_C,
            Err("gives public.item.price, as far as"),
        ),
        // and not where nothing runs what turns them off (S32-69);
        (
            "backfill-off-uncalled",
            "",
            None,
            "-- morm:step tx\nCOMMENT ON TABLE item IS 'disable trigger audit first'; \
             CREATE FUNCTION price() RETURNS void LANGUAGE plpgsql AS \
             $$ BEGIN ALTER TABLE item DISABLE TRIGGER USER; END $$; \
             ALTER TABLE item ADD CONSTRAINT c CHECK (price IS NOT NULL AND price = 12345);",
            "-- morm:step tx\nALTER TABLE item DROP CONSTRAINT c; DROP FUNCTION price(); \
             COMMENT ON TABLE item IS NULL;",
            Ok(
                "16 of the 16 rows made up for public.item left out of the proof, refused by the \
                constraint c",
            ),
        ),
        (
            "backfill-off-step",
            "",
            Some("PERFORM 1;"),
            "-- morm:step no-tx\nALTER TABLE item DISABLE TRIGGER USER;\n\
             -- morm:step tx\nUPDATE item SET price = -5; \
             ALTER TABLE item ENABLE TRIGGER USER; \
             ALTER TABLE item ADD CONSTRAINT c CHECK (price >= 0);",
            DROP_C,
            Err("gives public.item.price, which"),
        ),
        (
            "backfill-replica",
            "",
            None,
            "-- morm:step tx\nALTER TABLE item DISABLE TRIGGER USER; \
             ALTER TABLE item ENABLE TRIGGER USER; SET LOCAL session_replication_role = replica; \
             UPDATE item SET price = -5; \
             ALTER TABLE item ADD CONSTRAINT c CHECK (price >= 0);",
            DROP_C,
            Err("gives public.item.price, which"),
        ),
        (
            "backfill-replica-do",
            "",
            None,
            "-- morm:step tx\nDO $$ BEGIN SET LOCAL session_replication_role = replica; \
             UPDATE item SET price = -5; END $$; \
             ALTER TABLE item ADD CONSTRAINT c CHECK (price >= 0);",
            DROP_C,
            Err("gives public.item.price, which"),
        ),
        (
            "backfill-trigger",
            "",
            None,
            "-- morm:step tx\nCREATE FUNCTION h() RETURNS trigger LANGUAGE plpgsql AS \
             $$ BEGIN NEW.price := -1; RETURN NEW; END $$; CREATE TRIGGER h BEFORE UPDATE ON item \
             FOR EACH ROW EXECUTE FUNCTION h(); UPDATE item SET name = name; \
             ALTER TABLE item ADD CONSTRAINT c CHECK (price >= 0);",
            "-- morm:step tx\nALTER TABLE item DROP CONSTRAINT c; DROP TRIGGER h ON item; \
             DROP FUNCTION h();",
            Err("gives public.item.price"),
        ),
        (
            "backfill-cascade",
            "CREATE TABLE kind (id text PRIMARY KEY); \
             ALTER TABLE item ADD kind text NOT NULL REFERENCES kind ON UPDATE CASCADE;",
            None,
            "-- morm:step tx\nUPDATE kind SET id = '#' || id; \
             ALTER TABLE item ADD CONSTRAINT c CHECK (kind !~ '^#');",
            "-- morm:step tx\nALTER TABLE item DROP CONSTRAINT c; \
             UPDATE kind SET id = substr(id, 2);",
            Err("gives public.item.kind"),
        ),
        (
            "backfill-renamed",
            "",
            None,
            "-- morm:step tx\nALTER TABLE item RENAME price TO cost; UPDATE item SET cost = -5; \
             ALTER TABLE item RENAME TO items; \
             ALTER TABLE items ADD CONSTRAINT c CHECK (cost >= 0);",
            "-- morm:step tx\nALTER TABLE items RENAME TO item; \
             ALTER TABLE item DROP CONSTRAINT c; ALTER TABLE item RENAME cost TO price;",
            Err("gives public.items.cost"),
        ),
        (
            "backfill-type",
            "",
            None,
            "-- morm:step tx\nALTER TABLE item ALTER price TYPE numeric(11,2) USING -1, \
             ADD CONSTRAINT c CHECK (price >= 0);",
            "-- morm:step tx\nALTER TABLE item DROP CONSTRAINT c, \
             ALTER price TYPE numeric(10,2);",
            Err("gives public.item.price"),
        ),
        // through a partitioned table; through a generated column; and of
        // another table, one it makes or
        // one it had.
        (
            "backfill-partition",
            "CREATE TABLE parts (id bigint PRIMARY KEY, price numeric) PARTITION BY RANGE (id); \
             CREATE TABLE parts_all PARTITION OF parts DEFAULT;",
            None,
            "-- morm:step tx\nUPDATE parts SET price = -5; \
             ALTER TABLE parts ADD CONSTRAINT c CHECK (price >= 0);",
            "-- morm:step tx\nALTER TABLE parts DROP CONSTRAINT c;",
            Err("gives public.parts"),
        ),
        (
            "backfill-generated",
            "ALTER TABLE item ADD total numeric GENERATED ALWAYS AS (price * 2) STORED;",
            None,
            "-- morm:step tx\nUPDATE item SET price = -5; \
             ALTER TABLE item ADD CONSTRAINT c CHECK (total >= 0);",
            DROP_C,
            Err("gives public.item.total"),
        ),
        (
            "backfill-copied",
            "",
            None,
            "-- morm:step tx\nCREATE TABLE archive (id bigint, label text NOT NULL); \
             INSERT INTO archive SELECT id, NULL FROM item;",
            "-- morm:step tx\nDROP TABLE archive;",
            Err("gives public.archive.label"),
        ),
        (
            "backfill-copied-to",
            "CREATE TABLE archive (id bigint, label text);",
            None,
            "-- morm:step tx\nINSERT INTO archive SELECT id, NULL FROM item; \
             ALTER TABLE archive ALTER label SET NOT NULL;",
            "-- morm:step tx\nDELETE FROM archive; \
             ALTER TABLE archive ALTER label DROP NOT NULL;",
            Err("gives public.archive.label"),
        ),
        // Some of its values are right, so it's named.
        (
            "backfill-sign",
            "",
            None,
            "-- morm:step tx\nUPDATE item SET price = -price; \
             ALTER TABLE item ADD CONSTRAINT c CHECK (price >= 0);",
            "-- morm:step tx\nALTER TABLE item DROP CONSTRAINT c; UPDATE item SET price = -price;",
            Ok("where up.sql itself writes the value the constraint refuses"),
        ),
        // No row is left either, but by the rows' own values: what it writes
        // is another column, the same value, or a cast of it.
        (
            "no-row-fits",
            "",
            None,
            "-- morm:step tx\nUPDATE item SET name = name || '!', price = price; \
             ALTER TABLE item ADD CONSTRAINT c CHECK (price IS NOT NULL AND price = 1234.5);",
            DROP_C,
            Ok("the constraint c the migration adds to public.item"),
        ),
        (
            "no-row-casts",
            "CREATE DOMAIN code AS text CONSTRAINT d CHECK (VALUE ~ '^[A-Z]{3}$');",
            None,
            "-- morm:step tx\nALTER TABLE item ALTER name TYPE code USING name::code;",
            "-- morm:step tx\nALTER TABLE item ALTER name TYPE text;",
            Ok("the constraint d of public.code"),
        ),
        // The down's value is why, so a database that never had the migration
        // runs it.
        (
            "second-run",
            "",
            None,
            "-- morm:step tx\nALTER TABLE item ADD m int DEFAULT 0, \
             ADD CONSTRAINT c CHECK (m > 0 OR name <> 'down');",
            "-- morm:step tx\nALTER TABLE item DROP m; UPDATE item SET name = 'down';",
            Ok("the constraint c the migration adds to public.item"),
        ),
        // The up itself runs on every database: a column added with a check
        // of it that's `NOT VALID` is filled later.
        (
            "filled-later",
            "",
            None,
            "-- morm:step tx\nALTER TABLE item ADD m int, \
             ADD CONSTRAINT c CHECK (m IS NOT NULL) NOT VALID;",
            "-- morm:step tx\nALTER TABLE item DROP m;",
            Ok("the constraint c the migration adds to public.item"),
        ),
        // A constraint the chain had already refuses what the up writes.
        (
            "own-mistake",
            "ALTER TABLE item ADD CONSTRAINT old CHECK (price > -100);",
            None,
            "-- morm:step tx\nUPDATE item SET price = -500;",
            "-- morm:step tx\n",
            Err("violates check constraint \"old\""),
        ),
        // Renamed, it's still the one it had.
        (
            "own-mistake-renamed",
            "ALTER TABLE item ADD CONSTRAINT old CHECK (price > -100);",
            None,
            "-- morm:step tx\nALTER TABLE item RENAME CONSTRAINT old TO new; \
             UPDATE item SET price = -500;",
            "-- morm:step tx\nALTER TABLE item RENAME CONSTRAINT new TO old;",
            Err("violates check constraint \"new\""),
        ),
        // A new constraint the up's own statement breaks, on any row.
        (
            "own-row",
            "",
            None,
            "-- morm:step tx\nALTER TABLE item ADD CONSTRAINT c CHECK (id <> 5); \
             INSERT INTO item VALUES (5, 'x', 1);",
            "-- morm:step tx\nDELETE FROM item WHERE id = 5; \
             ALTER TABLE item DROP CONSTRAINT c;",
            Err("violates check constraint \"c\""),
        ),
        // A trigger that raises what reads as a constraint's refusal.
        (
            "own-trigger",
            "",
            Some(
                "RAISE check_violation USING TABLE = 'item', SCHEMA = 'public', \
                  CONSTRAINT = 'none';",
            ),
            "-- morm:step tx\nALTER TABLE item ADD CONSTRAINT c CHECK (price >= 0) NOT VALID;",
            DROP_C,
            Ok(
                "16 of 16 when updated and 15 of 15 when changed, refused by an error in the trigger function f",
            ),
        ),
        // S32-34: a schema's place in a publication, which a down written by
        // hand doesn't put back either.
        (
            "schema-publication",
            "CREATE SCHEMA s; CREATE PUBLICATION p FOR TABLES IN SCHEMA s;",
            None,
            "-- morm:step tx\nDROP SCHEMA s;",
            "-- morm:step tx\nCREATE SCHEMA s;",
            Err("publication p of the tables in schema s"),
        ),
        // The down can't fill a column it makes again, and a person can.
        (
            "down",
            "",
            None,
            "-- morm:step tx\nALTER TABLE item DROP name;",
            "-- morm:step tx\nALTER TABLE item ADD name text NOT NULL;",
            Err("give a column down.sql adds its values before the constraint that needs them"),
        ),
    ] {
        let dir = temp(&format!("by-hand-{name}"));
        prices(&dir, more, trigger);
        let none = manifest(vec![]);
        let folder = by_hand(&cfg, &dir, &none, up, down).await;
        // The models drop the table, whose decision stays open: the
        // hand-written migration is sealed all the same.
        let out = mm(&cfg, &dir, &none, Options::default()).await;
        match says {
            Ok(left) => {
                assert_eq!(out.sealed.as_ref(), Some(&folder), "{name}: {out:#?}");
                assert!(
                    out.left_out.iter().any(|n| n.contains(left)),
                    "{name}: {out:#?}"
                );
                assert_eq!(
                    out.left_out.iter().any(|n| n.contains(
                        "none is left, so nothing about public.item's rows or its triggers was \
                         proven"
                    )),
                    [
                        "backfill-off-uncalled",
                        "domain-check",
                        "default-then",
                        "no-row-fits",
                        "no-row-casts",
                        "second-run"
                    ]
                    .contains(&name),
                    "{name}: {out:#?}"
                );
            }
            Err(why) => {
                assert_eq!(out.status, Status::Refused, "{name}: {out:#?}");
                assert!(
                    out.refusals.iter().any(|r| r.contains(why)),
                    "{name}: {out:#?}"
                );
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// A statement trigger function `f`, `body`, and a trigger `g` on `item` that
/// runs it, `when`.
fn trigger(when: &str, body: &str) -> String {
    format!(
        "CREATE FUNCTION f() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN {body} RETURN NEW; \
         END $$; CREATE TRIGGER g {when} ON item FOR EACH ROW EXECUTE FUNCTION f();"
    )
}

// The one rule for triggers and made-up rows (S32-42, S32-50 to S32-53),
// over every case the reviews found: a row that can't be written is left out
// and named, whatever refused it, and the proof fails only when a trigger
// leaves a table no row to write, that took some before or that the
// migration makes. Each case is a chain on `prices`' table, the migration,
// by hand or from the models, and what's expected of it.
// covers: R-0593, R-0949
#[tokio::test]
async fn every_trigger_case_is_refused_or_written_by_one_rule() {
    enum By {
        Hand(String, String),
        Models(Box<Manifest>),
    }
    enum Want {
        /// Each part one refusal holds.
        Refused(&'static [&'static str]),
        /// Each part a line of what's left out holds: none, when nothing is.
        Goes(&'static [&'static str]),
    }
    use Want::{Goes, Refused};
    const LOG: &str = "CREATE TABLE log (who text NOT NULL);";
    const OFF: &str = "DROP TRIGGER g ON item; DROP FUNCTION f();";
    const TO_LOG: &str = "INSERT INTO log VALUES (NULL);";
    const BY: &str = "the trigger or rule g on public.item makes of";
    const FIX: &str = "change the trigger's function so that the rows it should take go through";
    const WHO: &[&str] = &[
        "after the up failed: ERROR: null value in column \"who\"",
        "no row the proof made up can be",
        "though some could before this migration",
        "the NOT NULL the migration adds to public.log.who refuses what",
        BY,
        FIX,
        "or change the constraint",
    ];
    const C: &[&str] = &["the constraint c the migration adds to public.", BY, FIX];
    const COMMENT: &str = "COMMENT ON TABLE item IS 'x';";
    const UNCOMMENT: &str = "COMMENT ON TABLE item IS NULL;";
    const ADD_C: &str = "ALTER TABLE item ADD CONSTRAINT c CHECK";
    const DROP_C: &str = "ALTER TABLE item DROP CONSTRAINT c;";
    const AUDIT: &str = "CREATE TABLE audit (id bigint GENERATED BY DEFAULT AS IDENTITY \
                         PRIMARY KEY, item bigint);";
    const TO_AUDIT: &str = "INSERT INTO audit (item) VALUES (NEW.id);";
    const NO_PRICE: &str = "IF NEW.price IS NULL THEN RAISE EXCEPTION 'a price is needed'; END IF;";
    const NEEDED: &[&str] = &[
        "rows made up for public.item left out after the up, 1 of 16 when inserted",
        "an error in the trigger function f (ERROR: a price is needed): once this",
    ];
    const AS_BEFORE: &[&str] = &[
        "rows made up for public.item left out after the up, 1 of 16 when inserted, refused by an \
         error in the trigger function f (ERROR: a price is needed)",
        "before this migration, its triggers or an error refused 1 of 16 when inserted",
    ];
    const STRICT: &str = "DECLARE w bigint; BEGIN SELECT id INTO STRICT w FROM warehouse \
                          WHERE id = 1; END;";
    const NORMAL: &str = "NEW.price := abs(round(NEW.price)); NEW.name := lower(trim(NEW.name));";
    const NORMAL_C: &str = "ALTER TABLE item ADD CONSTRAINT c CHECK (price >= 0), \
                            ADD CONSTRAINT d CHECK (name = lower(name));";
    const NORMAL_DROP: &str = "ALTER TABLE item DROP CONSTRAINT c, DROP CONSTRAINT d;";
    const PARTS: &str = "CREATE TABLE parts (id bigint PRIMARY KEY, price numeric) \
                         PARTITION BY RANGE (id); \
                         CREATE TABLE parts_all PARTITION OF parts DEFAULT;";
    const VIEW: &str = "CREATE VIEW v AS SELECT id FROM item; \
                        CREATE FUNCTION vf() RETURNS trigger LANGUAGE plpgsql AS \
                        $$ BEGIN WRITE RETURN NEW; END $$; \
                        CREATE TRIGGER vg INSTEAD OF INSERT ON v FOR EACH ROW \
                        EXECUTE FUNCTION vf();";
    const EVERY_UPDATE: &[&str] = &[
        "rows made up for public.item left out after the up, 16 of 16 when updated",
        "(ERROR: append only): that's every row the proof made up",
        "before this migration, its triggers or an error refused 0 of 16 when updated",
    ];
    const CHANGED: &str = "FOR EACH ROW WHEN (OLD::text IS DISTINCT FROM NEW::text)";
    const SEALED_OFF: &[&str] = &[
        "rows made up for public.item left out after the up, 16 of 16 when changed, refused by an \
         error in the trigger function f (ERROR: append only)",
        "before this migration, its triggers or an error refused 0 of 16 when changed",
    ];
    const STAY: &str = "CREATE TABLE stay (id bigint PRIMARY KEY, starts date NOT NULL, \
                        ends date NOT NULL);";
    const DATES: &str = "IF NEW.ends <= NEW.starts THEN RAISE EXCEPTION 'ends first'; END IF;";
    const OFF_STAY: &str = "DROP TRIGGER g ON stay; DROP FUNCTION f();";
    const SETTING: &str = "current_setting('...', true) and a value for when that's NULL or empty";
    const CIRCLE: &str = "CREATE TABLE hen (id bigint PRIMARY KEY, egg bigint NOT NULL, note \
                          text); CREATE TABLE egg (id bigint PRIMARY KEY, hen bigint NOT NULL \
                          REFERENCES hen DEFERRABLE INITIALLY DEFERRED); ALTER TABLE hen ADD \
                          FOREIGN KEY (egg) REFERENCES egg DEFERRABLE INITIALLY DEFERRED;";
    const UNCIRCLE: &str = "ALTER TABLE hen DROP CONSTRAINT hen_egg_fkey; DROP TABLE egg; \
                            DROP TABLE hen;";
    const DROPS: &str = "weren't written when";
    const EXPRESSION: &str = "CREATE FUNCTION h(numeric) RETURNS numeric IMMUTABLE LANGUAGE \
                              plpgsql AS 'BEGIN RETURN 1 / ($1 + 1.5); END';";
    const INDEX: &str = "CREATE INDEX i ON item (h(price));";
    const ORDERED: &str = "CREATE TABLE line (id bigint PRIMARY KEY, item bigint NOT NULL \
                           REFERENCES item DEFERRABLE INITIALLY DEFERRED);";
    let hand = |up: &str, down: &str| By::Hand(up.to_owned(), down.to_owned());
    let undo = |more: &str| format!("{OFF} {more}");
    let models = |m: Vec<M>| By::Models(Box::new(manifest(m)));
    let noted = || {
        let mut cols = item_columns();
        cols.push(col("note", "text", true));
        model("item", cols)
    };
    let with = |name: &'static str, sql_type: &'static str| {
        let mut cols = item_columns();
        cols.push(col(name, sql_type, true));
        model("item", cols)
    };
    let unique = |mut m: M, name: &'static str, on: &str| {
        m.meta.constraints = Box::leak(
            vec![ConstraintMeta {
                name,
                kind: ConstraintKind::Unique,
                definition: leak(format!("UNIQUE (\"{on}\")")),
            }]
            .into_boxed_slice(),
        );
        m
    };
    let log = || model("log", vec![identity(id_col()), col("p", "numeric", true)]);
    let warehouse = || model("warehouse", vec![id_col()]);
    let item = || model("item", item_columns());
    let stamp = |when: &str| {
        format!(
            "ALTER TABLE item ADD updated_at timestamptz NOT NULL DEFAULT now(); {}",
            trigger(when, "NEW.updated_at := NULL;")
        )
    };
    let unstamp = undo("ALTER TABLE item DROP updated_at;");
    let keyed_log =
        "CREATE TABLE log (id bigint GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY, p numeric);";
    let to_price_log = "INSERT INTO log (p) VALUES (NEW.price);";
    let both = "AFTER INSERT OR UPDATE";
    let slug = |make: &str| {
        format!(
            "ALTER TABLE item ADD slug text; {}",
            trigger("BEFORE INSERT OR UPDATE", &format!("NEW.slug := {make};"))
        )
    };
    let balance = "CREATE TABLE balance (id int PRIMARY KEY, n numeric NOT NULL); ".to_owned()
        + &trigger(
            "AFTER INSERT",
            "INSERT INTO balance VALUES (1000, COALESCE(NEW.price, 0)) \
             ON CONFLICT (id) DO UPDATE SET n = balance.n + EXCLUDED.n;",
        );
    let deferred = "CREATE FUNCTION f() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN \
                    INSERT INTO log VALUES (NULL); RETURN NULL; END $$; \
                    CREATE CONSTRAINT TRIGGER g AFTER INSERT ON item DEFERRABLE INITIALLY DEFERRED \
                    FOR EACH ROW EXECUTE FUNCTION f();";
    let has_line = "CREATE FUNCTION f() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN \
                    IF NOT EXISTS (SELECT 1 FROM line WHERE item = NEW.id) THEN \
                    RAISE EXCEPTION 'no line'; END IF; RETURN NULL; END $$; \
                    CREATE CONSTRAINT TRIGGER g AFTER INSERT ON item DEFERRABLE INITIALLY DEFERRED \
                    FOR EACH ROW EXECUTE FUNCTION f();";
    let refuse_all = "RAISE EXCEPTION 'append only';";
    // One function guards `item` against one event and `line` against
    // another, and `line` follows `item`'s key.
    let guarded = |item: &str, line: &str, more: &str| {
        format!(
            "CREATE TABLE line (id bigint PRIMARY KEY, item bigint NOT NULL REFERENCES item \
             ON UPDATE CASCADE ON DELETE CASCADE) {more}; \
             CREATE FUNCTION f() RETURNS trigger LANGUAGE plpgsql AS \
             $$ BEGIN {refuse_all} END $$; \
             CREATE TRIGGER r BEFORE {item} ON item FOR EACH ROW EXECUTE FUNCTION f(); \
             CREATE TRIGGER r BEFORE {line} ON line FOR EACH ROW EXECUTE FUNCTION f();"
        )
    };
    const PARTED: &str = "PARTITION BY RANGE (id); CREATE TABLE line_all PARTITION OF line DEFAULT";
    let typo = "NEW.updatd_at := now();";
    let cases: Vec<(&str, String, By, Want)> = vec![
        // Check 4's faults, that stop every write to `item`.
        (
            "after-both",
            String::new(),
            hand(
                &format!("{LOG} {}", trigger(both, TO_LOG)),
                &undo("DROP TABLE log;"),
            ),
            Refused(WHO),
        ),
        (
            "after-insert",
            String::new(),
            hand(
                &format!("{LOG} {}", trigger("AFTER INSERT", TO_LOG)),
                &undo("DROP TABLE log;"),
            ),
            Refused(WHO),
        ),
        (
            "after-update",
            String::new(),
            hand(
                &format!("{LOG} {}", trigger("AFTER UPDATE", TO_LOG)),
                &undo("DROP TABLE log;"),
            ),
            Refused(WHO),
        ),
        (
            "before-both",
            String::new(),
            hand(&stamp("BEFORE INSERT OR UPDATE"), &unstamp),
            Refused(&[
                "the NOT NULL the migration adds to public.item.updated_at refuses",
                BY,
            ]),
        ),
        (
            "before-insert",
            String::new(),
            hand(&stamp("BEFORE INSERT"), &unstamp),
            Refused(&[
                "the NOT NULL the migration adds to public.item.updated_at refuses",
                BY,
            ]),
        ),
        (
            "always",
            trigger("BEFORE INSERT OR UPDATE", "NEW.price := -1;"),
            hand(&format!("{ADD_C} (price >= 0);"), DROP_C),
            Refused(C),
        ),
        (
            "always-insert",
            trigger("BEFORE INSERT", "NEW.price := -1;"),
            hand(&format!("{ADD_C} (price >= 0) NOT VALID;"), DROP_C),
            Refused(C),
        ),
        (
            "always-models",
            trigger("BEFORE INSERT OR UPDATE", "NEW.price := -1;"),
            models(vec![item().check("c", "CHECK (price >= 0)")]),
            Refused(C),
        ),
        (
            "rule",
            String::new(),
            hand(
                &format!(
                    "{LOG} CREATE RULE g AS ON INSERT TO item DO ALSO \
                     INSERT INTO log VALUES (NULL);"
                ),
                "DROP RULE g ON item; DROP TABLE log;",
            ),
            Refused(WHO),
        ),
        (
            "old-constraint",
            LOG.to_owned(),
            hand(&trigger("AFTER INSERT", TO_LOG), OFF),
            Refused(&["the NOT NULL of public.log.who refuses what", BY]),
        ),
        (
            "log-always",
            format!(
                "{keyed_log} {}",
                trigger(both, "INSERT INTO log (p) VALUES (-1);")
            ),
            models(vec![item(), log().check("c", "CHECK (p >= 0)")]),
            Refused(C),
        ),
        // Its faults of one row, which is left out and named.
        (
            "log-checked",
            format!("{keyed_log} {}", trigger(both, to_price_log)),
            models(vec![item(), log().check("c", "CHECK (p >= 0)")]),
            Goes(&[
                "1 of the 16 rows made up for public.item left out",
                "the constraint c the migration adds to public.log",
                BY,
            ]),
        ),
        (
            "copies-null",
            String::new(),
            hand(
                &format!(
                    "CREATE TABLE log (p numeric NOT NULL); {}",
                    trigger(both, "INSERT INTO log VALUES (NEW.price);")
                ),
                &undo("DROP TABLE log;"),
            ),
            Goes(&[
                "rows made up for public.item left out after the up, 1 of 16 when inserted and 1 \
                 of 16 when updated, refused by the NOT NULL the migration adds to public.log.p, of what",
                "check that it should",
            ]),
        ),
        (
            "copies-null-old",
            "CREATE TABLE log (p numeric NOT NULL);".to_owned(),
            hand(
                &trigger("AFTER INSERT", "INSERT INTO log VALUES (NEW.price);"),
                OFF,
            ),
            Goes(&[
                "rows made up for public.item left out after the up, 1 of 16 when inserted, \
                 refused by the NOT NULL of public.log.p, of what",
            ]),
        ),
        // Triggers that work.
        (
            "audit",
            String::new(),
            hand(
                &format!("{AUDIT} {}", trigger(both, TO_AUDIT)),
                &undo("DROP TABLE audit;"),
            ),
            Goes(&[]),
        ),
        (
            "audit-update",
            String::new(),
            hand(
                &format!("{AUDIT} {}", trigger("AFTER UPDATE", TO_AUDIT)),
                &undo("DROP TABLE audit;"),
            ),
            Goes(&[]),
        ),
        (
            "audit-in-chain",
            format!("{AUDIT} {}", trigger(both, TO_AUDIT)),
            hand(COMMENT, UNCOMMENT),
            Goes(&[]),
        ),
        // A `jsonb` copy beside a key to the row, a counter, a version, a
        // transition table, a check put off, and a rule that always fires.
        (
            "audit-json",
            String::new(),
            hand(
                &format!(
                    "CREATE TABLE audit (id bigint GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY, \
                     item bigint NOT NULL REFERENCES item, doc jsonb NOT NULL); {}",
                    trigger(
                        both,
                        "INSERT INTO audit (item, doc) VALUES (NEW.id, to_jsonb(NEW));"
                    )
                ),
                &undo("DROP TABLE audit;"),
            ),
            Goes(&[]),
        ),
        (
            "counter",
            String::new(),
            hand(
                &format!(
                    "CREATE TABLE counter (id int PRIMARY KEY, n numeric NOT NULL); {}",
                    trigger(
                        "AFTER INSERT",
                        "INSERT INTO counter VALUES (1, 1) \
                         ON CONFLICT (id) DO UPDATE SET n = counter.n + 1;"
                    )
                ),
                &undo("DROP TABLE counter;"),
            ),
            Goes(&[]),
        ),
        (
            "version",
            String::new(),
            hand(
                &format!(
                    "ALTER TABLE item ADD version numeric NOT NULL DEFAULT 0; {}",
                    trigger("BEFORE UPDATE", "NEW.version := OLD.version + 1;")
                ),
                &undo("ALTER TABLE item DROP version;"),
            ),
            Goes(&[]),
        ),
        (
            "statement",
            String::new(),
            hand(
                &format!(
                    "{AUDIT} CREATE FUNCTION f() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN \
                     INSERT INTO audit (item) SELECT id FROM news; RETURN NULL; END $$; \
                     CREATE TRIGGER g AFTER INSERT ON item REFERENCING NEW TABLE AS news \
                     FOR EACH STATEMENT EXECUTE FUNCTION f();"
                ),
                &undo("DROP TABLE audit;"),
            ),
            Goes(&[]),
        ),
        (
            "deferred-works",
            String::new(),
            hand(&deferred.replace("INSERT INTO log VALUES (NULL);", ""), OFF),
            Goes(&[]),
        ),
        (
            "rule-always",
            String::new(),
            hand(
                &format!(
                    "{AUDIT} CREATE RULE g AS ON INSERT TO item DO ALSO \
                     INSERT INTO audit (item) VALUES (NEW.id); \
                     ALTER TABLE item ENABLE ALWAYS RULE g;"
                ),
                "DROP RULE g ON item; DROP TABLE audit;",
            ),
            Goes(&[]),
        ),
        // One that makes the values the new constraints take, in the chain,
        // and with them: the rows already there aren't made so.
        (
            "normal",
            trigger("BEFORE INSERT OR UPDATE", NORMAL),
            hand(NORMAL_C, NORMAL_DROP),
            Goes(&[]),
        ),
        (
            "normal-new",
            String::new(),
            hand(
                &format!("{} {NORMAL_C}", trigger("BEFORE INSERT OR UPDATE", NORMAL)),
                &format!("{NORMAL_DROP} {OFF}"),
            ),
            Goes(&["the constraint c the migration adds to public.item"]),
        ),
        // On a partitioned table, and through a view's own.
        (
            "partitioned",
            PARTS.to_owned(),
            hand(
                &format!(
                    "{AUDIT} {}",
                    trigger(both, TO_AUDIT).replace("ON item", "ON parts")
                ),
                "DROP TRIGGER g ON parts; DROP FUNCTION f(); DROP TABLE audit;",
            ),
            Goes(&[]),
        ),
        (
            "partitioned-broken",
            PARTS.to_owned(),
            hand(
                &format!("{LOG} {}", trigger(both, TO_LOG).replace("ON item", "ON parts")),
                "DROP TRIGGER g ON parts; DROP FUNCTION f(); DROP TABLE log;",
            ),
            Refused(&[
                "the NOT NULL the migration adds to public.log.who refuses what the trigger or \
                 rule g on public.parts makes of",
                FIX,
            ]),
        ),
        (
            "view",
            String::new(),
            hand(
                &format!(
                    "{AUDIT} {} {}",
                    VIEW.replace("WRITE", "INSERT INTO audit (item) VALUES (NEW.id);"),
                    trigger("AFTER INSERT", "INSERT INTO v VALUES (NEW.id);")
                ),
                &undo("DROP VIEW v; DROP FUNCTION vf(); DROP TABLE audit;"),
            ),
            Goes(&[]),
        ),
        (
            "view-broken",
            String::new(),
            hand(
                &format!(
                    "{LOG} {} {}",
                    VIEW.replace("WRITE", TO_LOG),
                    trigger("AFTER INSERT", "INSERT INTO v VALUES (NEW.id);")
                ),
                &undo("DROP VIEW v; DROP FUNCTION vf(); DROP TABLE log;"),
            ),
            Refused(WHO),
        ),
        // `a_seen`'s own made-up rows hold the ids the trigger writes.
        (
            "other-rows",
            String::new(),
            hand(
                &format!(
                    "CREATE TABLE a_seen (item bigint PRIMARY KEY); {}",
                    trigger("AFTER INSERT", "INSERT INTO a_seen VALUES (NEW.id);")
                ),
                &undo("DROP TABLE a_seen;"),
            ),
            Goes(&[]),
        ),
        // And `item`'s rows need another table's, so can't go in first.
        (
            "other-rows-key",
            "CREATE TABLE kind (id bigint PRIMARY KEY); \
             ALTER TABLE item ADD kind bigint NOT NULL REFERENCES kind;"
                .to_owned(),
            hand(
                &format!(
                    "CREATE TABLE a_seen (item bigint PRIMARY KEY); {}",
                    trigger("AFTER INSERT", "INSERT INTO a_seen VALUES (NEW.id);")
                ),
                &undo("DROP TABLE a_seen;"),
            ),
            Goes(&[]),
        ),
        (
            "fills",
            trigger("BEFORE INSERT OR UPDATE", "RETURN NEW;"),
            hand(
                "ALTER TABLE item ADD label text; \
                 CREATE OR REPLACE FUNCTION f() RETURNS trigger LANGUAGE plpgsql AS \
                 $$ BEGIN NEW.label := NEW.name; RETURN NEW; END $$; \
                 UPDATE item SET name = name; ALTER TABLE item ALTER label SET NOT NULL;",
                "ALTER TABLE item DROP label; \
                 CREATE OR REPLACE FUNCTION f() RETURNS trigger LANGUAGE plpgsql AS \
                 $$ BEGIN RETURN NEW; RETURN NEW; END $$;",
            ),
            Goes(&[]),
        ),
        // Rows that go in only with the trigger's help: the new CHECK is on
        // the price as it was made up.
        (
            "helped",
            format!(
                "ALTER TABLE item ADD total numeric CHECK (total IS NOT DISTINCT FROM price * 2); {}",
                trigger("BEFORE INSERT OR UPDATE", "NEW.total := NEW.price * 2;")
            ),
            hand(&format!("{ADD_C} (price >= 0);"), DROP_C),
            Goes(&["the constraint c the migration adds to public.item"]),
        ),
        // And the trigger then breaks each (S32-56).
        (
            "helped-broken",
            format!(
                "ALTER TABLE item ADD total numeric NOT NULL CHECK (total = COALESCE(price, 0) + \
                 1234.5), ADD seal int; {}",
                trigger(
                    "BEFORE INSERT OR UPDATE",
                    "NEW.total := COALESCE(NEW.price, 0) + 1234.5; NEW.seal := -1;"
                )
            ),
            hand(&format!("{ADD_C} (seal >= 0);"), DROP_C),
            Refused(C),
        ),
        // S32-50: the chain's trigger refuses a row, or reads one of a table
        // written later; the migration has nothing to do with it.
        (
            "raises",
            trigger("AFTER INSERT", NO_PRICE),
            hand(COMMENT, UNCOMMENT),
            Goes(AS_BEFORE),
        ),
        (
            "raises-models",
            trigger("AFTER INSERT", NO_PRICE),
            models(vec![noted()]),
            Goes(AS_BEFORE),
        ),
        (
            "raises-before",
            trigger("BEFORE INSERT", NO_PRICE),
            models(vec![noted()]),
            Goes(AS_BEFORE),
        ),
        (
            "reads-later",
            format!(
                "CREATE TABLE warehouse (id bigint PRIMARY KEY); {}",
                trigger("AFTER INSERT", STRICT)
            ),
            hand(COMMENT, UNCOMMENT),
            Goes(&[]),
        ),
        (
            "reads-later-models",
            format!(
                "CREATE TABLE warehouse (id bigint PRIMARY KEY); {}",
                trigger("AFTER INSERT", STRICT)
            ),
            models(vec![noted(), warehouse()]),
            Goes(&[]),
        ),
        (
            "writes-from-later",
            "CREATE TABLE warehouse (id bigint PRIMARY KEY);".to_owned(),
            hand(
                &format!(
                    "CREATE TABLE stock (w bigint NOT NULL); {}",
                    trigger(
                        "AFTER INSERT",
                        "INSERT INTO stock VALUES ((SELECT min(id) FROM warehouse));"
                    )
                ),
                &undo("DROP TABLE stock;"),
            ),
            Goes(&[]),
        ),
        (
            "writes-from-later-old",
            "CREATE TABLE warehouse (id bigint PRIMARY KEY); CREATE TABLE stock (w bigint NOT NULL);"
                .to_owned(),
            hand(
                &trigger(
                    "AFTER INSERT",
                    "INSERT INTO stock VALUES ((SELECT min(id) FROM warehouse));",
                ),
                OFF,
            ),
            Goes(&[]),
        ),
        // A broken trigger on a table whose rows need those of one such
        // trigger.
        (
            "needs-later-broken",
            format!(
                "CREATE TABLE warehouse (id bigint PRIMARY KEY); \
                 CREATE TABLE a_kind (id bigint PRIMARY KEY); \
                 ALTER TABLE item ADD kind bigint NOT NULL REFERENCES a_kind; \
                 CREATE FUNCTION kf() RETURNS trigger LANGUAGE plpgsql AS \
                 $$ {STRICT} RETURN NEW; END $$; \
                 CREATE TRIGGER kg AFTER INSERT ON a_kind FOR EACH ROW EXECUTE FUNCTION kf();"
            )
            .replace("$$ DECLARE", "$$ BEGIN DECLARE"),
            hand(
                &format!("{LOG} {}", trigger("AFTER INSERT", TO_LOG)),
                &undo("DROP TABLE log;"),
            ),
            Refused(WHO),
        ),
        // S32-51: a trigger that refuses a write with an error of its own.
        (
            "raises-instead",
            String::new(),
            hand(
                &format!(
                    "CREATE TABLE log (p numeric NOT NULL); {}",
                    trigger(
                        both,
                        &format!("{NO_PRICE} INSERT INTO log VALUES (NEW.price);")
                    )
                ),
                &undo("DROP TABLE log;"),
            ),
            Goes(NEEDED),
        ),
        (
            "raises-instead-before",
            String::new(),
            hand(&trigger("BEFORE INSERT OR UPDATE", NO_PRICE), OFF),
            Goes(NEEDED),
        ),
        (
            "raises-slug",
            format!(
                "ALTER TABLE item ADD slug text; {}",
                trigger(
                    "BEFORE INSERT OR UPDATE",
                    "NEW.slug := lower(NEW.name); IF NEW.slug = '' THEN \
                     RAISE EXCEPTION 'no slug'; END IF;"
                )
            ),
            models(vec![with("slug", "text").check("c", "CHECK (slug <> '')")]),
            Goes(&["(ERROR: no slug)", "before this migration, its triggers or an error refused 1 of 16"]),
        ),
        // The up's own statement meets it.
        (
            "raises-in-up",
            trigger("BEFORE UPDATE", NO_PRICE),
            hand("UPDATE item SET name = name;", ""),
            Goes(&[
                "1 of the 16 rows made up for public.item left out of the proof, refused by an \
                 error in the trigger function f (ERROR: a price is needed): on a database where \
                 public.item holds such rows, this migration fails, so look for them first",
            ]),
        ),
        (
            "raises-in-up-all",
            trigger("BEFORE UPDATE", refuse_all),
            hand("UPDATE item SET name = name;", ""),
            Goes(&[
                "16 of the 16 rows made up for public.item left out of the proof, refused by an \
                 error in the trigger function f (ERROR: append only)",
                "that's every row the proof made up, so this migration most likely fails on any \
                 database where public.item holds a row: change the trigger, or, if the migration \
                 may do what it stops, turn it off for that statement, in the same `tx` step \
                 (ALTER TABLE public.item DISABLE TRIGGER g before it, ALTER TABLE public.item \
                 ENABLE TRIGGER g after); none is left",
            ]),
        ),
        // Another table's trigger that runs the same function isn't named
        // (S32-67), nor is one the error doesn't show, as a write through a
        // view fires.
        (
            "raises-in-up-shared",
            format!(
                "CREATE TABLE audit (id bigint PRIMARY KEY); {} CREATE TRIGGER g BEFORE UPDATE \
                 ON audit FOR EACH ROW EXECUTE FUNCTION f();",
                trigger("BEFORE UPDATE", refuse_all)
            ),
            hand("UPDATE item SET name = name;", ""),
            Goes(&[
                "`tx` step (ALTER TABLE public.item DISABLE TRIGGER g before it, ALTER TABLE \
                 public.item ENABLE TRIGGER g after); none is left",
            ]),
        ),
        (
            "raises-in-up-elsewhere",
            format!(
                "CREATE TABLE pay (id bigint PRIMARY KEY); CREATE VIEW pays AS SELECT id FROM pay; {} \
                 CREATE FUNCTION h() RETURNS trigger LANGUAGE plpgsql AS \
                 $$ BEGIN INSERT INTO pays VALUES (1000); RETURN NEW; END $$; \
                 CREATE TRIGGER h BEFORE UPDATE ON item FOR EACH ROW EXECUTE FUNCTION h();",
                trigger("BEFORE INSERT", refuse_all).replace("ON item", "ON pay")
            ),
            hand("UPDATE item SET name = name;", ""),
            Goes(&[
                "refused by an error in the trigger function f (ERROR: append only): that's every \
                 row the proof made up, so this migration most likely fails on any database where \
                 public.item holds a row: change the trigger, which isn't on public.item itself, \
                 or, if the migration may do what it stops, turn it off for that statement, in the \
                 same `tx` step; none is left",
            ]),
        ),
        // A write to another table fired it: a key's `CASCADE`, or a
        // trigger's own statement, though `item` has one on the same
        // function (S32-72).
        (
            "raises-in-up-cascade",
            guarded("DELETE", "UPDATE", ""),
            hand("UPDATE item SET id = CASE WHEN id > 0 THEN id - 100000 ELSE id + 100000 END;", ""),
            Goes(&[
                "rows made up for public.item left out",
                "`tx` step (ALTER TABLE public.line DISABLE TRIGGER r before it, ALTER TABLE \
                 public.line ENABLE TRIGGER r after); none is left",
            ]),
        ),
        (
            "raises-in-up-cascade-delete",
            guarded("UPDATE", "DELETE", ""),
            hand("DELETE FROM item;", ""),
            Goes(&[
                "rows made up for public.item left out",
                "`tx` step (ALTER TABLE public.line DISABLE TRIGGER r before it, ALTER TABLE \
                 public.line ENABLE TRIGGER r after); none is left",
            ]),
        ),
        (
            "raises-in-up-cascade-partition",
            guarded("DELETE", "UPDATE", PARTED),
            hand("UPDATE item SET id = CASE WHEN id > 0 THEN id - 100000 ELSE id + 100000 END;", ""),
            Goes(&[
                "rows made up for public.item left out",
                "`tx` step (ALTER TABLE public.line DISABLE TRIGGER r before it, ALTER TABLE \
                 public.line ENABLE TRIGGER r after); none is left",
            ]),
        ),
        (
            "raises-in-up-cascade-part",
            guarded("DELETE", "UPDATE", PARTED).replace("UPDATE ON line", "UPDATE ON line_all"),
            hand("UPDATE item SET id = CASE WHEN id > 0 THEN id - 100000 ELSE id + 100000 END;", ""),
            Goes(&[
                "rows made up for public.item left out",
                "`tx` step (ALTER TABLE public.line_all DISABLE TRIGGER r before it, ALTER TABLE \
                 public.line_all ENABLE TRIGGER r after); none is left",
            ]),
        ),
        (
            "raises-in-up-cascade-copy",
            guarded(
                "DELETE",
                "UPDATE",
                &format!(
                    "{PARTED}; ALTER TABLE line DROP CONSTRAINT line_item_fkey; ALTER TABLE \
                     line_all ADD FOREIGN KEY (item) REFERENCES item ON UPDATE CASCADE"
                ),
            ),
            hand(
                "UPDATE item SET id = CASE WHEN id > 0 THEN id - 100000 ELSE id + 100000 END;",
                "",
            ),
            Goes(&[
                "rows made up for public.item left out",
                "`tx` step (ALTER TABLE public.line DISABLE TRIGGER r before it, ALTER TABLE \
                 public.line ENABLE TRIGGER r after); none is left",
            ]),
        ),
        // The last write is the one that counts.
        (
            "raises-in-up-cascade-twice",
            format!(
                "{} CREATE TABLE sub (id bigint PRIMARY KEY, line bigint NOT NULL \
                 REFERENCES line ON DELETE CASCADE); \
                 CREATE TRIGGER r BEFORE DELETE ON sub FOR EACH ROW EXECUTE FUNCTION f(); \
                 CREATE SCHEMA s; CREATE TABLE s.sub (id bigint PRIMARY KEY); \
                 CREATE TRIGGER r BEFORE DELETE ON s.sub FOR EACH ROW EXECUTE FUNCTION f();",
                guarded("UPDATE", "UPDATE", "")
            ),
            hand("DELETE FROM item;", ""),
            Goes(&[
                "rows made up for public.item left out",
                "`tx` step (ALTER TABLE public.sub DISABLE TRIGGER r before it, ALTER TABLE \
                 public.sub ENABLE TRIGGER r after); none is left",
            ]),
        ),
        (
            "raises-in-up-inner",
            format!(
                "{} CREATE TABLE mid (id bigint PRIMARY KEY); \
                 CREATE TRIGGER r BEFORE DELETE ON mid FOR EACH ROW EXECUTE FUNCTION f(); \
                 CREATE FUNCTION h() RETURNS trigger LANGUAGE plpgsql AS \
                 $$ BEGIN WITH n AS (SELECT 1) UPDATE line SET id = id; RETURN NEW; END $$; \
                 CREATE TRIGGER h BEFORE UPDATE ON mid FOR EACH ROW EXECUTE FUNCTION h(); \
                 CREATE FUNCTION k() RETURNS trigger LANGUAGE plpgsql AS \
                 $$ BEGIN UPDATE mid SET id = id; RETURN NEW; END $$; \
                 CREATE TRIGGER k BEFORE UPDATE ON item FOR EACH ROW EXECUTE FUNCTION k();",
                guarded("DELETE", "UPDATE", "")
            ),
            hand("UPDATE item SET name = name;", ""),
            Goes(&[
                "rows made up for public.item left out",
                "`tx` step (ALTER TABLE public.line DISABLE TRIGGER r before it, ALTER TABLE \
                 public.line ENABLE TRIGGER r after); none is left",
            ]),
        ),
        // A partition's copy goes off with its parent's (S32-71).
        (
            "raises-in-up-partition",
            format!(
                "{PARTS} {}",
                trigger("BEFORE UPDATE", refuse_all).replace("ON item", "ON parts")
            ),
            hand("UPDATE parts SET price = price;", ""),
            Goes(&[
                "16 of the 16 rows made up for public.parts_all left out",
                "`tx` step (ALTER TABLE public.parts DISABLE TRIGGER g before it, ALTER TABLE \
                 public.parts ENABLE TRIGGER g after); none is left",
            ]),
        ),
        // One that's always on is turned on again as it was (S32-68).
        (
            "raises-in-up-always",
            format!(
                "{} ALTER TABLE item ENABLE ALWAYS TRIGGER g;",
                trigger("BEFORE UPDATE", refuse_all)
            ),
            hand("UPDATE item SET name = name;", ""),
            Goes(&["ALTER TABLE public.item ENABLE ALWAYS TRIGGER g after); none is left"]),
        ),
        (
            "raises-in-up-always-off",
            format!(
                "{} ALTER TABLE item ENABLE ALWAYS TRIGGER g;",
                trigger("BEFORE UPDATE", refuse_all)
            ),
            hand(
                "ALTER TABLE public.item DISABLE TRIGGER g; UPDATE item SET name = name || '!'; \
                 ALTER TABLE public.item ENABLE ALWAYS TRIGGER g;",
                "",
            ),
            Goes(&["left out after the up, 16 of 16 when updated"]),
        ),
        // The trigger off wouldn't be enough here.
        (
            "raises-in-up-and-a-check",
            trigger("BEFORE UPDATE", NO_PRICE),
            hand(
                "UPDATE item SET name = name; \
                 ALTER TABLE item ADD CONSTRAINT c CHECK (price IS NULL);",
                "ALTER TABLE item DROP CONSTRAINT c;",
            ),
            Goes(&[
                "16 of the 16 rows made up for public.item left out of the proof, refused by an \
                 error in the trigger function f (ERROR: a price is needed) and by the constraint c",
                "this migration fails, so look for them first; where up.sql itself writes",
            ]),
        ),
        // What the line says to do (S32-64).
        (
            "raises-in-up-off",
            trigger("BEFORE UPDATE", refuse_all),
            hand(
                "ALTER TABLE public.item DISABLE TRIGGER g; UPDATE item SET name = name || '!'; \
                 ALTER TABLE public.item ENABLE TRIGGER g;",
                "",
            ),
            Goes(&[
                "left out after the up, 16 of 16 when updated",
                "refused 16 of 16 when updated",
            ]),
        ),
        // A row the chain's own constraint refuses isn't counted with those
        // its trigger did (S32-66).
        (
            "before-beside-a-check",
            format!(
                "ALTER TABLE item ADD CONSTRAINT old CHECK (price >= 0); {}",
                trigger("BEFORE INSERT OR UPDATE", NO_PRICE)
            ),
            hand(COMMENT, UNCOMMENT),
            Goes(AS_BEFORE),
        ),
        // S32-52: a new constraint on what the chain's trigger works out.
        (
            "slug-unique",
            slug("lower(left(NEW.name, 2))"),
            models(vec![unique(with("slug", "text"), "u", "slug")]),
            Goes(&[
                "rows made up for public.item left out of the proof, refused by the constraint u \
                 the migration adds to public.item, of what the trigger or rule g on public.item",
                "look for them first",
            ]),
        ),
        // A change to another row's name gives two rows one slug: the made-up
        // value is why.
        (
            "slug-in-chain",
            format!(
                "{} ALTER TABLE item ADD UNIQUE (slug);",
                slug("lower(NEW.name)")
            ),
            hand(COMMENT, UNCOMMENT),
            Goes(&[]),
        ),
        (
            "slug-check",
            slug("lower(regexp_replace(NEW.name, '[^a-zA-Z0-9]+', '-', 'g'))"),
            models(vec![with("slug", "text").check("c", "CHECK (slug <> '')")]),
            Goes(&["the constraint c the migration adds to public.item, of what"]),
        ),
        (
            "slug-empty",
            slug("''"),
            models(vec![with("slug", "text").check("c", "CHECK (slug <> '')")]),
            Refused(C),
        ),
        (
            "margin",
            format!(
                "ALTER TABLE item ADD margin numeric; {}",
                trigger("BEFORE INSERT OR UPDATE", "NEW.margin := NEW.price - 1;")
            ),
            hand(&format!("{ADD_C} (margin >= 0);"), DROP_C),
            Goes(&["the constraint c the migration adds to public.item, of what"]),
        ),
        (
            "balance",
            balance,
            hand(
                "ALTER TABLE balance ADD CONSTRAINT c CHECK (n >= 0);",
                "ALTER TABLE balance DROP CONSTRAINT c;",
            ),
            Goes(&["the constraint c the migration adds to public.balance"]),
        ),
        // S32-53: what shows only when the transaction commits.
        (
            "deferred-key",
            String::new(),
            hand(
                &format!(
                    "CREATE TABLE person (who text PRIMARY KEY); CREATE TABLE log (who text NOT \
                     NULL REFERENCES person DEFERRABLE INITIALLY DEFERRED); {}",
                    trigger("AFTER INSERT", "INSERT INTO log VALUES ('nobody');")
                ),
                &undo("DROP TABLE log; DROP TABLE person;"),
            ),
            Refused(&["the constraint log_who_fkey the migration adds to public.log refuses", BY]),
        ),
        (
            "deferred-trigger",
            String::new(),
            hand(&format!("{LOG} {deferred}"), &undo("DROP TABLE log;")),
            Refused(WHO),
        ),
        (
            "deferred-trigger-update",
            String::new(),
            hand(
                &format!("{LOG} {deferred}").replace("AFTER INSERT", "AFTER UPDATE"),
                &undo("DROP TABLE log;"),
            ),
            Refused(WHO),
        ),
        // One in the chain refuses a row as the up commits.
        (
            "deferred-in-up",
            deferred
                .replace("INSERT INTO log VALUES (NULL);", NO_PRICE)
                .replace("AFTER INSERT", "AFTER UPDATE"),
            hand("UPDATE item SET name = name;", ""),
            Goes(&[
                "1 of the 16 rows made up for public.item left out of the proof, refused by an \
                 error in the trigger function f (ERROR: a price is needed)",
            ]),
        ),
        // Rows that satisfy a deferred check only together.
        (
            "deferred-together",
            ORDERED.to_owned(),
            hand(has_line, OFF),
            Goes(&[]),
        ),
        // A trigger that refuses every update, which the chain has; which
        // comes to a table that took them, and the way on; and which comes
        // with its table.
        (
            "append-only",
            trigger("BEFORE UPDATE", refuse_all),
            hand(COMMENT, UNCOMMENT),
            Goes(&[
                "16 of 16 when updated and 16 of 16 when changed, refused by an error in the trigger \
                 function f (ERROR: append only)",
                "before this migration, its triggers or an error refused 16 of 16 when updated",
            ]),
        ),
        (
            "append-only-new",
            String::new(),
            hand(&trigger("BEFORE UPDATE", refuse_all), OFF),
            Goes(EVERY_UPDATE),
        ),
        // In each shape such a trigger has (S32-61).
        (
            "append-only-row",
            String::new(),
            hand(&trigger("BEFORE UPDATE OR DELETE", refuse_all), OFF),
            Goes(EVERY_UPDATE),
        ),
        (
            "append-only-statement",
            String::new(),
            hand(
                &trigger("BEFORE UPDATE OR DELETE OR TRUNCATE", refuse_all)
                    .replace("FOR EACH ROW", "FOR EACH STATEMENT"),
                OFF,
            ),
            Goes(EVERY_UPDATE),
        ),
        (
            "append-only-when",
            String::new(),
            hand(
                &trigger("AFTER UPDATE", refuse_all).replace("FOR EACH ROW", CHANGED),
                OFF,
            ),
            Goes(SEALED_OFF),
        ),
        (
            "append-only-row-when",
            String::new(),
            hand(
                &format!(
                    "{} CREATE TRIGGER g2 AFTER UPDATE ON item {CHANGED} EXECUTE FUNCTION f();",
                    trigger("BEFORE DELETE", refuse_all)
                ),
                "DROP TRIGGER g2 ON item; DROP TRIGGER g ON item; DROP FUNCTION f();",
            ),
            Goes(SEALED_OFF),
        ),
        (
            "append-only-statement-when",
            "ALTER TABLE item ADD doc json, ADD twice numeric GENERATED ALWAYS AS (price * 2) STORED;"
                .to_owned(),
            hand(
                &format!(
                    "{} CREATE TRIGGER g2 AFTER UPDATE ON item {CHANGED} EXECUTE FUNCTION f();",
                    trigger("BEFORE DELETE OR TRUNCATE", refuse_all)
                        .replace("FOR EACH ROW", "FOR EACH STATEMENT")
                ),
                "DROP TRIGGER g2 ON item; DROP TRIGGER g ON item; DROP FUNCTION f();",
            ),
            Goes(SEALED_OFF),
        ),
        // The same of inserts.
        (
            "frozen",
            String::new(),
            hand(&trigger("BEFORE INSERT", refuse_all), OFF),
            Goes(&[
                "left out after the up, 16 of 16 when inserted",
                "(ERROR: append only): that's every row the proof made up",
                "before this migration, its triggers or an error refused 0 of 16 when inserted",
                "none is left, so nothing about public.item's rows or its triggers was proven",
            ]),
        ),
        (
            "append-only-table",
            String::new(),
            hand(
                &format!(
                    "CREATE TABLE ledger (id int); {}",
                    trigger("BEFORE UPDATE", refuse_all).replace("ON item", "ON ledger")
                ),
                "DROP TABLE ledger; DROP FUNCTION f();",
            ),
            Goes(&["rows made up for public.ledger left out after the up, 16 of 16 when updated"]),
        ),
        // A trigger that fails, on every row of a table the migration makes,
        // and on some of one it had.
        (
            "typo-new-table",
            String::new(),
            hand(
                &format!(
                    "CREATE TABLE ledger (id int); {}",
                    trigger("BEFORE INSERT", typo).replace("ON item", "ON ledger")
                ),
                "DROP TABLE ledger; DROP FUNCTION f();",
            ),
            Refused(&["public.ledger", "which this migration makes", FIX]),
        ),
        (
            "typo",
            String::new(),
            hand(&trigger("BEFORE UPDATE", typo), OFF),
            Refused(&["updating public.item's rows after the up failed", FIX]),
        ),
        (
            "typo-some",
            String::new(),
            hand(
                &trigger("BEFORE UPDATE", &format!("IF NEW.price > 0 THEN {typo} END IF;")),
                OFF,
            ),
            Goes(&["an error in the trigger function f (ERROR: record \"new\" has no field"]),
        ),
        // S32-57: a condition over two columns that made-up rows meet; one
        // that none does; and a setting, and what the refusal says of it.
        (
            "dates",
            STAY.to_owned(),
            hand(&trigger("BEFORE INSERT", DATES).replace("ON item", "ON stay"), OFF_STAY),
            Goes(&["of 16 when inserted, refused by an error in the trigger function f (ERROR: ends"]),
        ),
        (
            "dates-in-chain",
            format!("{STAY} {}", trigger("BEFORE INSERT", DATES).replace("ON item", "ON stay")),
            hand(COMMENT, UNCOMMENT),
            Goes(&["(ERROR: ends first)", "before this migration"]),
        ),
        (
            "dates-new-table",
            String::new(),
            hand(
                &format!("{STAY} {}", trigger("BEFORE INSERT", DATES).replace("ON item", "ON stay")),
                "DROP TABLE stay; DROP FUNCTION f();",
            ),
            Goes(&["(ERROR: ends first)"]),
        ),
        (
            "nights",
            format!(
                "{STAY} ALTER TABLE stay ADD nights int; {}",
                trigger(
                    "BEFORE INSERT OR UPDATE",
                    "NEW.nights := CASE WHEN isfinite(NEW.starts) AND isfinite(NEW.ends) \
                     THEN NEW.ends - NEW.starts ELSE 0 END;"
                )
                .replace("ON item", "ON stay")
            ),
            hand(
                "ALTER TABLE stay ADD CONSTRAINT c CHECK (nights > 0);",
                "ALTER TABLE stay DROP CONSTRAINT c;",
            ),
            Goes(&["the constraint c the migration adds to public.stay, of what"]),
        ),
        (
            "equal",
            STAY.to_owned(),
            hand(
                &trigger(
                    "BEFORE INSERT",
                    "IF NEW.ends <> NEW.starts THEN RAISE EXCEPTION 'one day only'; END IF;",
                )
                .replace("ON item", "ON stay"),
                OFF_STAY,
            ),
            Goes(&["12 of 16 when inserted, refused by an error in the trigger function f"]),
        ),
        (
            "code",
            String::new(),
            hand(
                &trigger(
                    "BEFORE INSERT",
                    "IF NEW.name !~ '^[A-Z]{3}-[0-9]+$' THEN RAISE EXCEPTION 'no code'; END IF;",
                ),
                OFF,
            ),
            Goes(&["(ERROR: no code): that's every row the proof made up", "the wrong way round"]),
        ),
        (
            "setting",
            LOG.to_owned(),
            hand(
                &trigger(
                    "AFTER INSERT",
                    "INSERT INTO log VALUES (current_setting('app.user'));",
                ),
                OFF,
            ),
            Refused(&["unrecognized configuration parameter", SETTING]),
        ),
        (
            "setting-null",
            LOG.to_owned(),
            hand(
                &trigger(
                    "AFTER INSERT",
                    "INSERT INTO log VALUES (current_setting('app.user', true));",
                ),
                OFF,
            ),
            Refused(&["the NOT NULL of public.log.who refuses what", SETTING]),
        ),
        (
            "setting-fallback",
            LOG.to_owned(),
            hand(
                &trigger(
                    "AFTER INSERT",
                    "INSERT INTO log VALUES (COALESCE(NULLIF(current_setting('app.user', true), \
                     ''), 'nobody'));",
                ),
                OFF,
            ),
            Goes(&[]),
        ),
        // S32-58: what's right only when everything is in, beside a row
        // that's wrong; and the deferred checks check 6 found right.
        (
            "deferred-beside-bad",
            format!(
                "{ORDERED} {}",
                trigger(
                    "AFTER INSERT",
                    "IF NEW.price < 0 THEN RAISE EXCEPTION 'negative'; END IF;"
                )
                .replace("f()", "pf()")
                .replace("TRIGGER g ", "TRIGGER pg ")
            ),
            hand(has_line, OFF),
            Goes(&["1 of 16 when inserted, refused by an error in the trigger function pf"]),
        ),
        (
            "circular",
            String::new(),
            hand(CIRCLE, UNCIRCLE),
            Goes(&[]),
        ),
        (
            "circular-in-chain",
            CIRCLE.to_owned(),
            hand(&trigger("AFTER INSERT", ""), OFF),
            Goes(&[]),
        ),
        (
            "circular-beside-bad",
            CIRCLE.to_owned(),
            hand(
                &deferred
                    .replace(
                        "INSERT INTO log VALUES (NULL);",
                        "IF NEW.note IS NULL THEN RAISE EXCEPTION 'no note'; END IF;",
                    )
                    .replace("ON item", "ON hen"),
                "DROP TRIGGER g ON hen; DROP FUNCTION f();",
            ),
            Goes(&["1 of 16 when inserted, refused by an error in the trigger function f"]),
        ),
        (
            "deferred-nested-bad",
            "CREATE TABLE person (who numeric PRIMARY KEY); CREATE TABLE log (who numeric \
             REFERENCES person DEFERRABLE INITIALLY DEFERRED);"
                .to_owned(),
            hand(
                &deferred.replace(
                    "INSERT INTO log VALUES (NULL);",
                    "INSERT INTO log VALUES (CASE WHEN NEW.price < 0 THEN 7777 END);",
                ),
                OFF,
            ),
            Goes(&["1 of 16 when inserted, refused by the constraint log_who_fkey of public.log"]),
        ),
        (
            "line-update",
            format!("{ORDERED} {}", has_line.replace("AFTER INSERT", "AFTER UPDATE")),
            hand(COMMENT, UNCOMMENT),
            Goes(&[]),
        ),
        (
            "line-new-tables",
            String::new(),
            hand(
                &format!(
                    "CREATE TABLE ord (id bigint PRIMARY KEY); {} {}",
                    ORDERED.replace("REFERENCES item", "REFERENCES ord"),
                    has_line.replace("ON item", "ON ord")
                ),
                "DROP TABLE line; DROP TABLE ord; DROP FUNCTION f();",
            ),
            Goes(&[]),
        ),
        (
            "two-keys",
            "CREATE TABLE pair (id bigint PRIMARY KEY, a bigint NOT NULL REFERENCES item \
             DEFERRABLE INITIALLY DEFERRED, b bigint NOT NULL REFERENCES item DEFERRABLE \
             INITIALLY DEFERRED);"
                .to_owned(),
            hand(
                &deferred
                    .replace(
                        "INSERT INTO log VALUES (NULL);",
                        "IF (SELECT count(*) FROM item WHERE id IN (NEW.a, NEW.b)) = 0 \
                         THEN RAISE EXCEPTION 'none'; END IF;",
                    )
                    .replace("ON item", "ON pair"),
                "DROP TRIGGER g ON pair; DROP FUNCTION f();",
            ),
            Goes(&[]),
        ),
        (
            "deferred-unique",
            "ALTER TABLE item ADD code numeric UNIQUE DEFERRABLE INITIALLY DEFERRED;".to_owned(),
            hand(
                &format!("{AUDIT} {}", trigger(both, TO_AUDIT)),
                &undo("DROP TABLE audit;"),
            ),
            Goes(&[]),
        ),
        (
            "ledger",
            "CREATE TABLE entry (id bigint PRIMARY KEY, txn bigint NOT NULL, amount numeric NOT \
             NULL);"
                .to_owned(),
            hand(
                &deferred
                    .replace(
                        "INSERT INTO log VALUES (NULL);",
                        "IF (SELECT sum(amount) FROM entry WHERE txn = NEW.txn) <> 0 THEN RAISE \
                         EXCEPTION 'unbalanced'; END IF;",
                    )
                    .replace("ON item", "ON entry"),
                "DROP TRIGGER g ON entry; DROP FUNCTION f();",
            ),
            Goes(&["15 of 16 when inserted, refused by an error in the trigger function f"]),
        ),
        // S32-59: the chain's trigger refuses more, through a function it
        // calls: the line says how many it was before.
        (
            "helper",
            format!(
                "CREATE FUNCTION ok(numeric) RETURNS boolean LANGUAGE sql AS \
                 'SELECT $1 IS NOT NULL'; {}",
                trigger(
                    "BEFORE INSERT OR UPDATE",
                    "IF NOT ok(NEW.price) THEN RAISE EXCEPTION 'bad price'; END IF;"
                )
            ),
            hand(
                "CREATE OR REPLACE FUNCTION ok(numeric) RETURNS boolean LANGUAGE sql AS \
                 'SELECT COALESCE($1 = 1.5, false)';",
                "CREATE OR REPLACE FUNCTION ok(numeric) RETURNS boolean LANGUAGE sql AS \
                 'SELECT $1 IS NOT NULL';",
            ),
            Goes(&[
                "left out after the up, 15 of 16 when inserted and",
                "before this migration, its triggers or an error refused 1 of 16 when inserted",
            ]),
        ),
        // S32-60: writes that are dropped with no error, and changes; what
        // the proof doesn't see is pinned too, as the README lists it.
        (
            "returns-null",
            String::new(),
            hand(&trigger("BEFORE INSERT OR UPDATE", "RETURN NULL;"), OFF),
            Goes(&["16 of the 16 rows made up for public.item", DROPS, "0 of 16"]),
        ),
        (
            "returns-null-update",
            String::new(),
            hand(&trigger("BEFORE UPDATE", "RETURN NULL;"), OFF),
            Goes(&["16 of the 16 rows made up for public.item", DROPS, "changed after the up"]),
        ),
        (
            "rule-instead",
            String::new(),
            hand(
                "CREATE RULE g AS ON INSERT TO item DO INSTEAD NOTHING;",
                "DROP RULE g ON item;",
            ),
            Goes(&["16 of the 16 rows made up for public.item", DROPS]),
        ),
        (
            "suppress",
            String::new(),
            hand(
                "CREATE TRIGGER g BEFORE UPDATE ON item FOR EACH ROW EXECUTE FUNCTION \
                 suppress_redundant_updates_trigger();",
                "DROP TRIGGER g ON item;",
            ),
            Goes(&[]),
        ),
        (
            "update-of",
            LOG.to_owned(),
            hand(&trigger("AFTER UPDATE OF price", TO_LOG), OFF),
            Goes(&["16 of 16 when changed, refused by the NOT NULL of public.log.who, of what"]),
        ),
        (
            "update-when",
            LOG.to_owned(),
            hand(
                &trigger("AFTER UPDATE", TO_LOG).replace("FOR EACH ROW", CHANGED),
                OFF,
            ),
            Goes(&["16 of 16 when changed, refused by the NOT NULL of public.log.who, of what"]),
        ),
        (
            "update-if",
            LOG.to_owned(),
            hand(
                &trigger(
                    "AFTER UPDATE",
                    &format!("IF NEW.price IS DISTINCT FROM OLD.price THEN {TO_LOG} END IF;"),
                ),
                OFF,
            ),
            Goes(&["when changed, refused by the NOT NULL of public.log.who, of what"]),
        ),
        (
            "own-check",
            String::new(),
            hand(
                &format!(
                    "CREATE TABLE ledger (a int NOT NULL, b int NOT NULL, CHECK (b > a)); {}",
                    trigger("AFTER INSERT", typo).replace("ON item", "ON ledger")
                ),
                "DROP TABLE ledger; DROP FUNCTION f();",
            ),
            Refused(&["public.ledger", "which this migration makes", FIX]),
        ),
        (
            "none-in",
            String::new(),
            hand(
                &format!(
                    "CREATE TABLE ledger (id int NOT NULL CHECK (id = 12345)); {}",
                    trigger("AFTER INSERT", typo).replace("ON item", "ON ledger")
                ),
                "DROP TABLE ledger; DROP FUNCTION f();",
            ),
            Goes(&["no row made up for public.ledger could be inserted after the up"]),
        ),
        (
            "delete",
            LOG.to_owned(),
            hand(&trigger("AFTER DELETE", TO_LOG), OFF),
            Goes(&[]),
        ),
        // Another table's made-up rows are why: the ids they hold are
        // refused, or taken by what an update writes (S32-63).
        (
            "blocked",
            "CREATE TABLE blocked (id bigint PRIMARY KEY);".to_owned(),
            hand(
                &trigger(
                    "BEFORE INSERT",
                    "IF EXISTS (SELECT 1 FROM blocked WHERE id = NEW.id) THEN \
                     RAISE EXCEPTION 'blocked'; END IF;",
                ),
                OFF,
            ),
            Goes(&[]),
        ),
        (
            "blocked-update",
            "CREATE TABLE blocked (id bigint PRIMARY KEY);".to_owned(),
            hand(
                &trigger(
                    "BEFORE UPDATE",
                    "IF EXISTS (SELECT 1 FROM blocked WHERE id = NEW.id) THEN \
                     RAISE EXCEPTION 'blocked'; END IF;",
                ),
                OFF,
            ),
            Goes(&["16 of 16 when updated, refused by an error in the trigger function f"]),
        ),
        (
            "other-rows-update-old",
            "CREATE TABLE a_seen (item bigint PRIMARY KEY);".to_owned(),
            hand(
                &trigger("AFTER UPDATE", "INSERT INTO a_seen VALUES (NEW.id);"),
                OFF,
            ),
            Goes(&[]),
        ),
        // And one that needs a third table's rows too.
        (
            "other-rows-read",
            "CREATE TABLE warehouse (id bigint PRIMARY KEY);".to_owned(),
            hand(
                &format!(
                    "CREATE TABLE a_seen (item bigint PRIMARY KEY); {}",
                    trigger(
                        "AFTER INSERT",
                        &format!("{STRICT} INSERT INTO a_seen VALUES (NEW.id);")
                    )
                ),
                &undo("DROP TABLE a_seen;"),
            ),
            Goes(&[]),
        ),
        (
            "other-rows-update",
            String::new(),
            hand(
                &format!(
                    "CREATE TABLE a_seen (item bigint PRIMARY KEY); {}",
                    trigger("AFTER UPDATE", "INSERT INTO a_seen VALUES (NEW.id);")
                ),
                &undo("DROP TABLE a_seen;"),
            ),
            Goes(&[]),
        ),
        // A write of one row that worked, and that nothing explains.
        (
            "expression-changed",
            format!("{} {INDEX}", EXPRESSION.replace("1.5", "1.25")),
            hand(
                &EXPRESSION.replace("CREATE", "CREATE OR REPLACE"),
                &EXPRESSION
                    .replace("CREATE", "CREATE OR REPLACE")
                    .replace("1.5", "1.25"),
            ),
            Refused(&["after the up failed: ERROR: division by zero"]),
        ),
        // Something no trigger and no new constraint explains, and the same
        // in the chain.
        (
            "expression",
            String::new(),
            hand(
                &format!("{EXPRESSION} {INDEX}"),
                "DROP INDEX i; DROP FUNCTION h(numeric);",
            ),
            Refused(&["division by zero"]),
        ),
        (
            "expression-in-chain",
            format!("{EXPRESSION} {INDEX}"),
            hand(COMMENT, UNCOMMENT),
            Goes(&[
                "1 of 16 when inserted, refused by an error (ERROR: division by zero)",
                "before this migration, its triggers or an error refused 1 of 16 when inserted",
            ]),
        ),
    ];
    // A scratch server's role is usually no superuser.
    const ROLE: &str = "morm_mm_trigger";
    common::role(ROLE, "LOGIN CREATEDB").await;
    // A few at a time.
    let lane = async |k: usize| {
        let mut wrong = Vec::new();
        for (name, more, by, want) in cases.iter().skip(k).step_by(4) {
            let dir = temp(&format!("trigger-{name}"));
            prices(&dir, more, None);
            let (out, went) = match &by {
                By::Hand(up, down) => {
                    let cfg = config_as(ROLE, "");
                    let none = manifest(vec![]);
                    let (up, down) = (
                        format!("-- morm:step tx\n{up}"),
                        format!("-- morm:step tx\n{down}"),
                    );
                    by_hand(&cfg, &dir, &none, &up, &down).await;
                    let out = mm(&cfg, &dir, &none, Options::default()).await;
                    let sealed = out.sealed.is_some();
                    (out, sealed)
                }
                By::Models(m) => {
                    let out = accepting_as(ROLE, &dir, m).await;
                    let written = matches!(out.status, Status::Written(_));
                    (out, written)
                }
            };
            let right = match want {
                Refused(parts) => {
                    !went
                        && out.status == Status::Refused
                        && out
                            .refusals
                            .iter()
                            .any(|r| parts.iter().all(|p| r.contains(p)))
                }
                Goes(parts) => {
                    went && out.left_out.is_empty() == parts.is_empty()
                        && (parts.is_empty()
                            || out
                                .left_out
                                .iter()
                                .any(|l| parts.iter().all(|p| l.contains(p))))
                }
            };
            if !right {
                wrong.push(format!(
                    "{name}: went: {went}, {:?}\n  refusals: {:#?}\n  left out: {:#?}",
                    out.status, out.refusals, out.left_out
                ));
            }
            std::fs::remove_dir_all(&dir).unwrap();
        }
        wrong
    };
    let (a, b, c, d) = tokio::join!(lane(0), lane(1), lane(2), lane(3));
    let wrong = [a, b, c, d].concat();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// The way on a refusal names works (S32-51): the chain's trigger that breaks
// every row is mended in a migration by hand, and the models then go on.
// And a scratch role that may not turn a trigger off itself does it as the
// table's owner (S32-54); where it may not do that either, a migration that
// leaves rows to write is written, with a line that says so, and one that
// leaves none is refused, with what's missing.
// covers: R-0593, R-0949
#[tokio::test]
async fn what_a_trigger_refusal_says_to_do_works() {
    let cfg = config("");
    let none = manifest(vec![]);
    let dir = temp("way-on");
    prices(
        &dir,
        &trigger("BEFORE INSERT OR UPDATE", "NEW.price := -1;"),
        None,
    );
    let checked = manifest(vec![
        model("item", item_columns()).check("c", "CHECK (price >= 0)"),
    ]);
    let out = accepting(&dir, &checked).await;
    assert_eq!(out.status, Status::Refused, "{out:#?}");
    assert!(
        out.refusals[0].contains("in a migration of your own, written with makemigrations --empty"),
        "{out:#?}"
    );
    let body = |price: &str| {
        format!(
            "-- morm:step tx\nCREATE OR REPLACE FUNCTION f() RETURNS trigger LANGUAGE plpgsql AS \
             $$ BEGIN NEW.price := {price}; RETURN NEW; END $$;"
        )
    };
    by_hand(&cfg, &dir, &none, &body("abs(NEW.price)"), &body("-1")).await;
    let out = accepting(&dir, &checked).await;
    assert!(out.sealed.is_some(), "{out:#?}");
    assert!(matches!(out.status, Status::Written(_)), "{out:#?}");
    std::fs::remove_dir_all(&dir).unwrap();

    const ROLE: &str = "morm_mm_noinherit";
    const OWNER: &str = "morm_mm_owner";
    common::role(OWNER, "NOLOGIN").await;
    common::role(ROLE, "LOGIN CREATEDB NOINHERIT").await;
    common::admin()
        .await
        .batch_execute(&format!("GRANT {OWNER} TO {ROLE}"))
        .await
        .unwrap();
    // `locked` leaves the owner no right on the schema, so that it may not
    // turn the trigger off either.
    for (name, locked, up, down, want) in [
        (
            "check",
            false,
            "ALTER TABLE s.item ADD CONSTRAINT c CHECK (price >= 0);",
            "ALTER TABLE s.item DROP CONSTRAINT c;",
            Ok("the constraint c the migration adds to s.item"),
        ),
        (
            "comment",
            false,
            "COMMENT ON TABLE s.item IS 'x';",
            "COMMENT ON TABLE s.item IS NULL;",
            Ok(""),
        ),
        (
            "required",
            false,
            "ALTER TABLE s.item ALTER price SET NOT NULL;",
            "ALTER TABLE s.item ALTER price DROP NOT NULL;",
            Ok("the NOT NULL the migration adds to s.item.price"),
        ),
        (
            "backfill",
            false,
            "UPDATE s.item SET price = -5; ALTER TABLE s.item ADD CONSTRAINT c CHECK (price >= 0);",
            "ALTER TABLE s.item DROP CONSTRAINT c;",
            Err("gives s.item.price"),
        ),
        (
            "locked-check",
            true,
            "ALTER TABLE s.item ADD CONSTRAINT c CHECK (price >= 0) NOT VALID;",
            "ALTER TABLE s.item DROP CONSTRAINT c;",
            Ok("which the scratch role may not turn off (ERROR: permission denied for schema s"),
        ),
        (
            "locked-every-row",
            true,
            "ALTER TABLE s.item ADD CONSTRAINT c CHECK (id IS NULL) NOT VALID;",
            "ALTER TABLE s.item DROP CONSTRAINT c;",
            Err(
                "couldn't be told, since the scratch role may not turn it off (ERROR: permission \
                 denied for schema s",
            ),
        ),
    ] {
        let dir = temp(&format!("role-{name}"));
        // Only the schema's own rights are in the way of the migration's
        // statements, which run as the owner.
        let (open, close) = (
            format!("GRANT ALL ON SCHEMA s TO {OWNER}; SET LOCAL ROLE {OWNER};"),
            if locked {
                format!("RESET ROLE; REVOKE ALL ON SCHEMA s FROM {OWNER};")
            } else {
                "RESET ROLE;".to_owned()
            },
        );
        hand(
            &dir,
            "0001_init",
            "p0",
            None,
            &format!(
                "CREATE SCHEMA s; {open} CREATE TABLE s.item (id bigint PRIMARY KEY, name text NOT \
                 NULL, price numeric(10,2)); GRANT ALL ON s.item TO {ROLE}; \
                 CREATE FUNCTION s.f() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; \
                 END $$; CREATE TRIGGER g BEFORE INSERT OR UPDATE ON s.item FOR EACH ROW EXECUTE \
                 FUNCTION s.f(); {close}"
            ),
            "SELECT 1;",
        );
        let run_as =
            async |role: &str| mm(&config_as(role, ""), &dir, &none, Options::default()).await;
        let by = |sql: &str| format!("-- morm:step tx\n{open} {sql} {close}");
        by_hand(&config_as(ROLE, ""), &dir, &none, &by(up), &by(down)).await;
        let out = run_as(ROLE).await;
        match want {
            Ok(says) => {
                assert!(out.sealed.is_some(), "{name}: {out:#?}");
                assert_eq!(out.left_out.is_empty(), says.is_empty(), "{name}: {out:#?}");
                assert!(
                    says.is_empty() || out.left_out.iter().any(|l| l.contains(says)),
                    "{name}: {out:#?}"
                );
            }
            Err(says) => {
                assert_eq!(out.status, Status::Refused, "{name}: {out:#?}");
                assert!(out.refusals[0].contains(says), "{name}: {out:#?}");
                // What it says to do, where the role is why.
                let out = run_as(user()).await;
                assert_eq!(out.sealed.is_some(), locked, "{name}: {out:#?}");
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

// S32-44: a down that fails on a constraint that isn't the dropped
// column's names what it's from, and a way on that works: for a foreign key
// to a table or a column the up drops, the key first, in a migration of its
// own. No other dropped column is blamed.
// covers: R-0593, R-0949
#[tokio::test]
async fn a_down_a_foreign_key_stops_names_the_key_and_the_way_on() {
    let item = |more: Vec<ColumnMeta>, key: Option<&str>| {
        let mut cols = vec![id_col(), col("category", "bigint", true)];
        cols.extend(more);
        let mut m = model("item", cols);
        if let Some(on) = key {
            m.meta.constraints = Box::leak(
                vec![ConstraintMeta {
                    name: "item_category_fkey",
                    kind: ConstraintKind::ForeignKey,
                    definition: leak(format!(
                        "FOREIGN KEY (\"category\") REFERENCES \"category\" (\"{on}\")"
                    )),
                }]
                .into_boxed_slice(),
            );
        }
        m
    };
    let category = |code: bool| {
        let mut m = model("category", vec![id_col()]);
        if code {
            m = model("category", vec![id_col(), col("code", "bigint", true)]);
            m.meta.constraints = Box::leak(
                vec![ConstraintMeta {
                    name: "category_code_key",
                    kind: ConstraintKind::Unique,
                    definition: "UNIQUE (\"code\")",
                }]
                .into_boxed_slice(),
            );
        }
        m
    };
    let note = || vec![col("note", "text", true)];
    let by_id = "CREATE TABLE category (id bigint PRIMARY KEY);
                 CREATE TABLE item (id bigint PRIMARY KEY, category bigint, note text,
                 CONSTRAINT item_category_fkey FOREIGN KEY (category) REFERENCES category (id));";
    let by_code = "CREATE TABLE category (id bigint PRIMARY KEY, code bigint,
                   CONSTRAINT category_code_key UNIQUE (code));
                   CREATE TABLE item (id bigint PRIMARY KEY, category bigint, note text,
                   CONSTRAINT item_category_fkey FOREIGN KEY (category) REFERENCES category (code));";
    for (name, chain, both, first, last, says) in [
        (
            "table",
            by_id,
            manifest(vec![item(note(), None)]),
            manifest(vec![item(note(), None), category(false)]),
            manifest(vec![item(note(), None)]),
            "the down makes public.category again with none of its rows, so public.item's rows \
             name nothing there and its foreign key item_category_fkey refuses them",
        ),
        // `note` takes NULL, and isn't why.
        (
            "table-and-column",
            by_id,
            manifest(vec![item(vec![], None)]),
            manifest(vec![item(note(), None), category(false)]),
            manifest(vec![item(vec![], None)]),
            "the down makes public.category again with none of its rows",
        ),
        (
            "column",
            by_code,
            manifest(vec![item(note(), None), category(false)]),
            manifest(vec![item(note(), None), category(true)]),
            manifest(vec![item(note(), None), category(false)]),
            "the down makes code of public.category again with none of its values",
        ),
    ] {
        let dir = temp(&format!("undone-{name}"));
        hand(&dir, "0001_init", "k0", None, chain, "SELECT 1;");
        let out = accepting(&dir, &both).await;
        assert_eq!(out.status, Status::Refused, "{name}: {out:#?}");
        assert!(
            out.refusals.iter().any(|r| r.contains(says)
                && r.contains("two migrations, the key first")
                && !r.contains("change the rows")),
            "{name}: {out:#?}"
        );
        assert!(
            !out.left_out.iter().any(|l| l.contains("note")),
            "{name}: {out:#?}"
        );
        // What it says to do.
        for models in [&first, &last] {
            let out = accepting(&dir, models).await;
            assert!(matches!(out.status, Status::Written(_)), "{name}: {out:#?}");
            assert!(out.left_out.is_empty(), "{name}: {out:#?}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // Written by hand, down.sql can put the rows back itself.
    let cfg = config("");
    let dir = temp("undone-hand");
    hand(&dir, "0001_init", "k0", None, by_id, "SELECT 1;");
    let none = manifest(vec![]);
    let up = "-- morm:step tx\nALTER TABLE item DROP CONSTRAINT item_category_fkey; \
              DROP TABLE category;";
    let down = |rows: &str| {
        format!(
            "-- morm:step tx\nCREATE TABLE category (id bigint PRIMARY KEY); {rows} ALTER TABLE \
             item ADD CONSTRAINT item_category_fkey FOREIGN KEY (category) REFERENCES category (id);"
        )
    };
    let folder = by_hand(&cfg, &dir, &none, up, &down("")).await;
    let out = mm(&cfg, &dir, &none, Options::default()).await;
    assert!(
        out.refusals.iter().any(
            |r| r.contains("its foreign key item_category_fkey refuses them")
                && r.contains("or have down.sql put those rows back before the key")
        ),
        "{out:#?}"
    );
    std::fs::write(
        folder.join("down.sql"),
        down("INSERT INTO category SELECT DISTINCT category FROM item WHERE category IS NOT NULL;"),
    )
    .unwrap();
    let out = mm(&cfg, &dir, &none, Options::default()).await;
    assert_eq!(out.sealed.as_ref(), Some(&folder), "{out:#?}");
    std::fs::remove_dir_all(&dir).unwrap();
}

// S32-45 to S32-48: the counts a run gives add up, a unique index on a
// materialized view the migration makes leaves rows out as one on a table
// does, each way's data effect comes with what makes it so, and a search
// for the rows says so first.
// covers: R-0593, R-0949
#[tokio::test]
async fn a_hand_written_migration_says_what_it_left_out_and_why_its_lossy() {
    let cfg = config("");
    for (name, more, up, down, left_out, why_up, why_down) in [
        (
            "matview",
            "",
            "CREATE MATERIALIZED VIEW m AS SELECT price FROM item; CREATE UNIQUE INDEX u ON m (price);",
            "DROP MATERIALIZED VIEW m;",
            Some("the constraint u the migration adds to public.m"),
            &[][..],
            &["`DROP MATERIALIZED VIEW m` isn't known to keep every row and value"][..],
        ),
        // A row whose id another has went in once that one was left out.
        (
            "counts",
            "ALTER TABLE item ALTER price TYPE numeric;",
            "ALTER TABLE item ADD CONSTRAINT c CHECK (price > 1);",
            "ALTER TABLE item DROP CONSTRAINT c;",
            Some("the constraint c the migration adds to public.item"),
            &[],
            &[],
        ),
        // Every row is, and the one that went in late isn't counted twice.
        (
            "counts-all",
            "",
            "ALTER TABLE item ADD CONSTRAINT c CHECK (id IS NULL);",
            "ALTER TABLE item DROP CONSTRAINT c;",
            Some("the constraint c the migration adds to public.item"),
            &[],
            &[],
        ),
        (
            "function-set",
            "",
            "CREATE FUNCTION touch() RETURNS trigger LANGUAGE plpgsql AS \
             $$ BEGIN RETURN NEW; END $$; ALTER FUNCTION touch() SET search_path = '';",
            "DROP FUNCTION touch();",
            None,
            &[],
            &[],
        ),
        (
            "called",
            "CREATE FUNCTION tidy(text) RETURNS text IMMUTABLE LANGUAGE sql AS 'SELECT $1';",
            "CREATE INDEX i ON item (tidy(name)); UPDATE item SET name = 'x';",
            "DROP INDEX i;",
            None,
            &[
                "`CREATE INDEX i ON item (tidy(name))` calls tidy(), and a function of that name \
                 isn't known to change no row",
                "`UPDATE item SET name = 'x'` isn't known to keep every row and value",
                "the rows made up for public.item hold other values in name after it",
            ],
            &[],
        ),
        (
            "swapped",
            "CREATE TABLE t (a int, b int);",
            "ALTER TABLE t RENAME a TO c; ALTER TABLE t RENAME b TO a; ALTER TABLE t RENAME c TO b;",
            "ALTER TABLE t RENAME a TO c; ALTER TABLE t RENAME b TO a; ALTER TABLE t RENAME c TO b;",
            None,
            &["public.t.a is another column's name after it"],
            &["public.t.b is another column's name after it"],
        ),
    ] {
        let dir = temp(&format!("says-{name}"));
        prices(&dir, more, None);
        let none = manifest(vec![]);
        let folder = by_hand(
            &cfg,
            &dir,
            &none,
            &format!("-- morm:step tx\n{up}"),
            &format!("-- morm:step tx\n{down}"),
        )
        .await;
        let told = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let tell = told.clone();
        let out = mm(
            &cfg,
            &dir,
            &none,
            Options {
                progress: Some(Arc::new(move |l: &str| {
                    tell.lock().unwrap().push(l.to_owned());
                })),
                ..Options::default()
            },
        )
        .await;
        assert_eq!(out.sealed.as_ref(), Some(&folder), "{name}: {out:#?}");
        let told = told.lock().unwrap().clone();
        match left_out {
            None => assert!(
                out.left_out.is_empty() && told.is_empty(),
                "{name}: {told:?} {out:#?}"
            ),
            Some(l) => {
                let line = &out.left_out[0];
                assert!(line.contains(l), "{name}: {line}");
                assert!(
                    line.contains("where up.sql itself writes the value"),
                    "{name}: {line}"
                );
                let n: Vec<usize> = line
                    .split(' ')
                    .filter_map(|w| w.parse().ok())
                    .take(2)
                    .collect();
                assert!(n[0] > 0 && n[0] <= n[1], "{name}: {line}");
                assert!(
                    told.iter()
                        .any(|t| t.contains(l) && t.contains("looking for which")),
                    "{name}: {told:?}"
                );
            }
        }
        for (effect, direction, why) in [
            (&out.effects[0], Direction::Up, why_up),
            (&out.effects[1], Direction::Down, why_down),
        ] {
            assert_eq!(effect.direction, direction, "{name}");
            for w in why {
                assert!(effect.why.iter().any(|e| e == w), "{name}: {effect:#?}");
            }
            let lossy = if why.is_empty() { "none" } else { "lossy" };
            assert_eq!(effect.effect, lossy, "{name}: {effect:#?}");
            assert_eq!(effect.why.is_empty(), why.is_empty(), "{name}: {effect:#?}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

// S32-4 (a): a migration `--empty` wrote, given SQL by hand, is proven by
// the next makemigrations, up, down and up again with rows, and its
// fingerprints, data effects and checksum are written again: a data fix
// is lossy, a comment none; a hand-written down that doesn't return is
// refused, writing nothing; an edit after a later migration is refused.
// covers: R-0949, R-0589, R-0595
#[tokio::test]
async fn a_hand_written_migration_is_proven_and_sealed() {
    let cfg = config("");
    let dir = temp("hand-written");
    let models = manifest(vec![model(
        "item",
        vec![id_col(), col("name", "text", true)],
    )]);
    assert_eq!(
        mm(&cfg, &dir, &models, Options::default())
            .await
            .exit_code(),
        0
    );
    let empty = mm(
        &cfg,
        &dir,
        &models,
        Options {
            empty: true,
            name: Some("fix".to_owned()),
            ..Options::default()
        },
    )
    .await;
    let Status::Written(folder) = &empty.status else {
        panic!("{empty:#?}");
    };
    let meta = files::read_chain(&dir).unwrap()[1].meta.clone();
    assert!(meta.hand_written);
    // Before an edit it reads as proven: nothing to prove, nothing to do.
    let again = mm(&cfg, &dir, &models, Options::default()).await;
    assert_eq!(again.status, Status::NoChanges, "{again:#?}");
    assert_eq!(again.sealed, None);
    let edit = |up: &str, down: &str| {
        std::fs::write(folder.join("up.sql"), format!("-- morm:step tx\n{up}\n")).unwrap();
        std::fs::write(
            folder.join("down.sql"),
            format!("-- morm:step tx\n{down}\n"),
        )
        .unwrap();
    };
    // Every other command refuses the edited files, naming makemigrations.
    edit(
        "COMMENT ON TABLE item IS 'x';",
        "COMMENT ON TABLE item IS NULL;",
    );
    let e = files::read_chain(&dir).unwrap_err().to_string();
    assert!(e.contains("run `morm-admin mgr makemigrations`"), "{e}");
    // --plan proves it and writes nothing.
    let planned = mm(&cfg, &dir, &models, plan(Options::default())).await;
    assert_eq!(planned.sealed.as_ref(), Some(folder), "{planned:#?}");
    assert!(files::read_chain(&dir).is_err(), "not written with --plan");
    // Proven and sealed; the models have no comment, so the same run writes
    // the next migration, which takes it off.
    let sealed = mm(&cfg, &dir, &models, Options::default()).await;
    assert_eq!(sealed.exit_code(), 0, "{sealed:#?}");
    assert_eq!(sealed.sealed.as_ref(), Some(folder));
    assert!(
        sealed
            .up
            .contains("COMMENT ON TABLE \"public\".\"item\" IS NULL"),
        "{sealed:#?}"
    );
    let chain = files::read_chain(&dir).unwrap();
    let m = &chain[1].meta;
    assert_eq!(m.id, meta.id, "its id stays");
    assert_eq!(m.schema_before, chain[0].meta.schema_after);
    assert_ne!(m.schema_after, m.schema_before, "the comment is in it");
    assert_eq!(chain[2].meta.schema_before, m.schema_after);
    assert_eq!(
        (m.data_effect.as_str(), m.down_data_effect.as_str()),
        ("none", "none")
    );
    assert!(
        m.objects.iter().any(|o| o == "table \"public\" \"item\""),
        "{:?}",
        m.objects
    );

    // A data fix: the up changes rows, so it's marked lossy, and the down,
    // which does nothing, isn't.
    let dir2 = temp("hand-written-fix");
    assert_eq!(
        mm(&cfg, &dir2, &models, Options::default())
            .await
            .exit_code(),
        0
    );
    let empty = mm(
        &cfg,
        &dir2,
        &models,
        Options {
            empty: true,
            ..Options::default()
        },
    )
    .await;
    let Status::Written(folder2) = &empty.status else {
        panic!("{empty:#?}");
    };
    std::fs::write(
        folder2.join("up.sql"),
        "-- morm:step tx\nUPDATE item SET name = upper(name);\n",
    )
    .unwrap();
    let out = mm(&cfg, &dir2, &models, Options::default()).await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");
    let m = &files::read_chain(&dir2).unwrap()[1].meta;
    assert_eq!(m.data_effect, "lossy");
    assert_eq!(m.down_data_effect, "none");
    // A down that doesn't return is refused, and nothing is written.
    std::fs::write(
        folder2.join("down.sql"),
        "-- morm:step tx\nALTER TABLE item ADD COLUMN extra integer;\n",
    )
    .unwrap();
    let refused = mm(&cfg, &dir2, &models, Options::default()).await;
    assert_eq!(refused.exit_code(), 2, "{refused:#?}");
    assert!(
        refused
            .refusals
            .iter()
            .any(|r| r.contains("the down doesn't return") && r.contains("table public.item")),
        "{refused:#?}"
    );
    assert!(files::read_chain(&dir2).is_err(), "still unproven");

    // Edited once a later migration follows it: refused, as any edit is.
    std::fs::write(
        folder.join("down.sql"),
        "-- morm:step tx\nCOMMENT ON TABLE item IS NULL; SELECT 1;\n",
    )
    .unwrap();
    let scratch = Scratch::from_config(&cfg).unwrap();
    let e = makemigrations(&scratch, &cfg, &models, &dir, Options::default())
        .await
        .unwrap_err()
        .to_string();
    scratch.finish().await.unwrap();
    assert!(e.contains("a migration follows it"), "{e}");
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::remove_dir_all(&dir2).unwrap();
}

// S32-22: a hand-written migration's data effect is never `none` where rows
// or values are lost, either way: by what its SQL says, for a statement no
// row of the proof's shows, such as on a table none fits; and by its rows,
// for one the SQL can't show, such as two tables' names swapped.
// covers: R-0949, R-0595
#[tokio::test]
async fn a_hand_written_migrations_data_effect_never_hides_a_loss() {
    /// A table no made-up row fits.
    const NO_ROW: &str = "CREATE TABLE t (a text NOT NULL CHECK (a ~ '^[a-e]{5}-[0-9]{7}$'));";
    let cfg = config("");
    for (name, before, up, down, effects) in [
        // The route the refusal of an enum's added label names: no row
        // before the up has the label the down has no place for.
        (
            "enum",
            "CREATE TYPE mood AS ENUM ('sad', 'ok'); CREATE TABLE t (id bigint, m mood);",
            "ALTER TYPE mood ADD VALUE 'happy';",
            "ALTER TYPE mood RENAME TO mood_new; CREATE TYPE mood AS ENUM ('sad', 'ok');
             ALTER TABLE t ALTER COLUMN m TYPE mood USING
             (CASE WHEN m::text = 'happy' THEN NULL ELSE m::text END)::mood;
             DROP TYPE mood_new;",
            ("none", "lossy"),
        ),
        (
            "table",
            "CREATE TABLE t (id bigint);",
            "COMMENT ON TABLE t IS 'x';",
            "DROP TABLE t; CREATE TABLE t (id bigint);",
            ("none", "lossy"),
        ),
        (
            "parenthesis",
            "CREATE TABLE t (id bigint);
             CREATE FUNCTION wipe() RETURNS void LANGUAGE sql AS 'DELETE FROM t';",
            "COMMENT ON TABLE t IS 'x';",
            "COMMENT ON TABLE t IS NULL; (SELECT wipe());",
            ("none", "lossy"),
        ),
        // No synthetic row fits the CHECK, so no row shows the rewrite.
        (
            "no-row",
            "CREATE TABLE t (a text NOT NULL CHECK (a ~ '^[a-e]{5}-[0-9]{7}$'));",
            "ALTER TABLE t ALTER COLUMN a TYPE text USING 'abcde-1234567';",
            "COMMENT ON TABLE t IS NULL;",
            ("lossy", "none"),
        ),
        // Nor does one show a function called over the rows of a table.
        (
            "called",
            "CREATE TABLE t (a text NOT NULL CHECK (a ~ '^[a-e]{5}-[0-9]{7}$'));
             CREATE FUNCTION wipe() RETURNS int LANGUAGE sql AS 'DELETE FROM t; SELECT 1';",
            "ALTER TABLE t ADD COLUMN b int DEFAULT wipe();",
            "ALTER TABLE t DROP COLUMN b;",
            ("lossy", "lossy"),
        ),
        // Every statement keeps its rows, and `t` has other ones after.
        (
            "swapped",
            "CREATE TABLE t (id bigint); CREATE TABLE u (id bigint CHECK (id > 100));",
            "ALTER TABLE t RENAME TO x; ALTER TABLE u RENAME TO t; ALTER TABLE x RENAME TO u;",
            "ALTER TABLE t RENAME TO x; ALTER TABLE u RENAME TO t; ALTER TABLE x RENAME TO u;",
            ("lossy", "lossy"),
        ),
        // S32-37: each way the SQL hid a drop, on a table no made-up row
        // fits, so no row shows it.
        (
            "carriage-return",
            NO_ROW,
            "COMMENT ON TABLE t IS 'x';",
            "COMMENT ON TABLE t IS 'y'; -- it's\rDROP TABLE t; CREATE TABLE t (a text NOT NULL \
             CHECK (a ~ '^[a-e]{5}-[0-9]{7}$'));\n-- '\nCOMMENT ON TABLE t IS NULL;",
            ("none", "lossy"),
        ),
        (
            "continued",
            NO_ROW,
            "COMMENT ON TABLE t IS 'x';",
            "COMMENT ON TABLE t IS E'a'\n'\\''; DROP TABLE t; CREATE TABLE t (a text NOT NULL \
             CHECK (a ~ '^[a-e]{5}-[0-9]{7}$')); --'\nCOMMENT ON TABLE t IS NULL;",
            ("none", "lossy"),
        ),
        (
            "dollar-tag",
            NO_ROW,
            "COMMENT ON TABLE t IS 'x';",
            "COMMENT ON TABLE t IS $é$ it's $é$; DROP TABLE t; CREATE TABLE t (a text NOT NULL \
             CHECK (a ~ '^[a-e]{5}-[0-9]{7}$')); -- '\nCOMMENT ON TABLE t IS NULL;",
            ("none", "lossy"),
        ),
        (
            "strings-setting",
            NO_ROW,
            "COMMENT ON TABLE t IS 'x';",
            "SET standard_conforming_strings = off;\n-- morm:step tx\n\
             COMMENT ON TABLE t IS '\\''; DROP TABLE t; CREATE TABLE t (a text NOT NULL \
             CHECK (a ~ '^[a-e]{5}-[0-9]{7}$')); --'\nRESET standard_conforming_strings;",
            ("none", "lossy"),
        ),
        // A function that isn't volatile calls one that is.
        (
            "stable",
            "CREATE TABLE t (a text NOT NULL CHECK (a ~ '^[a-e]{5}-[0-9]{7}$'));
             CREATE FUNCTION wipe() RETURNS int LANGUAGE sql VOLATILE AS 'DELETE FROM t; SELECT 1';
             CREATE FUNCTION calm() RETURNS int LANGUAGE plpgsql STABLE AS
             'BEGIN RETURN wipe(); END';",
            "ALTER TABLE t ADD COLUMN b int DEFAULT calm();",
            "ALTER TABLE t DROP COLUMN b;",
            ("lossy", "lossy"),
        ),
        // S32-38: names that swap, whose made-up rows are the same.
        (
            "swapped-columns",
            "CREATE TABLE t (a int, b int);",
            "COMMENT ON TABLE t IS 'x';",
            "ALTER TABLE t RENAME a TO c; ALTER TABLE t RENAME b TO a; ALTER TABLE t RENAME c TO b;
             COMMENT ON TABLE t IS NULL;",
            ("none", "lossy"),
        ),
        (
            "swapped-tables",
            "CREATE TABLE t (a int); CREATE TABLE u (a int);",
            "ALTER TABLE t RENAME TO x; ALTER TABLE u RENAME TO t; ALTER TABLE x RENAME TO u;",
            "ALTER TABLE t RENAME TO x; ALTER TABLE u RENAME TO t; ALTER TABLE x RENAME TO u;",
            ("lossy", "lossy"),
        ),
        (
            "identity",
            "CREATE TABLE t (a int GENERATED BY DEFAULT AS IDENTITY);",
            "COMMENT ON TABLE t IS 'x';",
            "ALTER TABLE t ALTER a DROP IDENTITY;
             ALTER TABLE t ALTER a ADD GENERATED BY DEFAULT AS IDENTITY;
             COMMENT ON TABLE t IS NULL;",
            ("none", "lossy"),
        ),
        // What keeps every row stays `none`, so no flag is asked for.
        (
            "kept",
            "CREATE TABLE t (id bigint);",
            "ALTER TABLE t ADD CONSTRAINT c CHECK (id = id) NOT VALID; CREATE INDEX i ON t (id);",
            "DROP INDEX i; ALTER TABLE t DROP CONSTRAINT c;",
            ("none", "none"),
        ),
    ] {
        let dir = temp(&format!("effect-{name}"));
        hand(&dir, "0001_init", "f0", None, before, "SELECT 1;");
        let none = manifest(vec![]);
        let empty = mm(
            &cfg,
            &dir,
            &none,
            Options {
                empty: true,
                ..Options::default()
            },
        )
        .await;
        let Status::Written(folder) = &empty.status else {
            panic!("{name}: {empty:#?}");
        };
        std::fs::write(folder.join("up.sql"), format!("-- morm:step tx\n{up}\n")).unwrap();
        std::fs::write(
            folder.join("down.sql"),
            format!("-- morm:step tx\n{down}\n"),
        )
        .unwrap();
        // The models drop the tables, which leaves a decision open: the
        // hand-written migration is sealed all the same.
        let out = mm(&cfg, &dir, &none, Options::default()).await;
        assert_eq!(out.sealed.as_ref(), Some(folder), "{name}: {out:#?}");
        let chain = files::read_chain(&dir).unwrap();
        let m = &chain[1].meta;
        assert_eq!(
            (m.data_effect.as_str(), m.down_data_effect.as_str()),
            effects,
            "{name}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

// S32-10 (owner: the fuller table): each function and syntax min_postgres
// knows runs on the server from the version its entry names and is
// refused on an older one; CI runs this on Postgres 15 to 18, so each
// entry is proven both ways.
// covers: R-0602
#[tokio::test]
async fn every_feature_runs_from_its_version_and_not_before() {
    use morm_migrate::makemigrations::{FEATURES, UNTOLD};
    let major = common::major(&common::admin().await).await;
    let db = common::database("").await;
    let client = db.session().client();
    let known = FEATURES.iter().map(|f| (f.name, f.needs, f.probe));
    // What the README says a model's text can't show is as true.
    for (name, needs, probe) in known.chain(UNTOLD.iter().copied()) {
        let ran = client
            .batch_execute(&format!("BEGIN; {probe}; ROLLBACK"))
            .await;
        if ran.is_err() {
            client.batch_execute("ROLLBACK").await.unwrap();
        }
        assert_eq!(
            ran.is_ok(),
            major >= i32::try_from(needs).unwrap(),
            "{name} (needs {needs}) on Postgres {major}: {ran:?}"
        );
    }
}

/// Every folder in `dir` and its `meta.json`, to see nothing changed.
fn snapshot(dir: &Path) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            let meta = std::fs::read_to_string(e.path().join("meta.json")).unwrap_or_default();
            (e.file_name().to_string_lossy().into_owned(), meta)
        })
        .collect();
    out.sort();
    out
}

// S32-5: the same change made on two branches is one migration in two
// folders, found as diverged with the way on; when their files match,
// rebase-chain keeps one, and when they don't (one answered rename, the
// other drop), it refuses, saying to keep one. S32-6: default folder names
// renumber without colliding, and a refusal leaves the chain unchanged.
// covers: R-0596, R-0949
#[tokio::test]
async fn the_same_change_on_two_branches_and_default_names_rebase() {
    use morm_migrate::makemigrations::{Rebased, rebase_chain};
    let cfg = config("");
    let base = manifest(vec![model("t", vec![id_col(), col("a", "integer", true)])]);
    let main = temp("twins-main");
    assert_eq!(
        mm(&cfg, &main, &base, Options::default()).await.exit_code(),
        0
    );
    let side = temp("twins-side");
    copy_dir(&main, &side);
    let named = |n: &str| Options {
        name: Some(n.to_owned()),
        ..Options::default()
    };
    let wider = manifest(vec![model(
        "t",
        vec![id_col(), col("a", "integer", true), col("b", "text", true)],
    )]);
    assert_eq!(mm(&cfg, &main, &wider, named("a")).await.exit_code(), 0);
    assert_eq!(mm(&cfg, &side, &wider, named("b")).await.exit_code(), 0);
    let merged = temp("twins-merged");
    copy_dir(&main, &merged);
    copy_dir(&side, &merged);
    let e = files::read_chain(&merged).unwrap_err().to_string();
    assert!(
        e.contains("diverged") && e.contains("same migration") && e.contains("rebase-chain"),
        "{e}"
    );
    let scratch = Scratch::from_config(&cfg).unwrap();
    let rebased = rebase_chain(&scratch, &merged).await.unwrap();
    scratch.finish().await.unwrap();
    let Rebased::Moved { moved, removed } = &rebased else {
        panic!("{rebased:?}");
    };
    assert!(moved.is_empty(), "{rebased:?}");
    assert!(
        removed.len() == 1 && removed[0].0.ends_with("0002_b") && removed[0].1.ends_with("0002_a"),
        "{rebased:?}"
    );
    assert_eq!(files::read_chain(&merged).unwrap().len(), 2);

    // The same change made two ways: a rename on one branch, a drop and an
    // add on the other. One id, other files: refused, nothing changed.
    let renamed = manifest(vec![model("t", vec![id_col(), col("c", "integer", true)])]);
    let one = temp("twins-one");
    let two = temp("twins-two");
    copy_dir(&main, &one);
    std::fs::remove_dir_all(one.join("0002_a")).unwrap();
    copy_dir(&one, &two);
    let first = mm(&cfg, &one, &renamed, plan(Options::default())).await;
    let rename = open_of(&first, "rename");
    assert_eq!(
        mm(
            &cfg,
            &one,
            &renamed,
            answered(&[&format!("{rename}=rename")])
        )
        .await
        .exit_code(),
        0
    );
    let dropped = mm(&cfg, &two, &renamed, answered(&[&format!("{rename}=drop")])).await;
    let lossy = open_of(&dropped, "lossy");
    let mut answers = answered(&[&format!("{rename}=drop"), &format!("{lossy}=accept")]);
    answers.name = Some("other".to_owned());
    assert_eq!(mm(&cfg, &two, &renamed, answers).await.exit_code(), 0);
    let clash = temp("twins-clash");
    copy_dir(&one, &clash);
    copy_dir(&two, &clash);
    let e = files::read_chain(&clash).unwrap_err().to_string();
    assert!(
        e.contains("made it differently") && e.contains("keep one"),
        "{e}"
    );
    let before = snapshot(&clash);
    let scratch = Scratch::from_config(&cfg).unwrap();
    let refused = rebase_chain(&scratch, &clash).await.unwrap();
    scratch.finish().await.unwrap();
    assert!(
        matches!(&refused, Rebased::Refused(why) if why.contains("keep one")),
        "{refused:?}"
    );
    assert_eq!(snapshot(&clash), before, "nothing changed");

    // S32-6: default names on the moved branch, 0002_migration and
    // 0003_migration, after a kept 0002_add_a: renumbered to 0003 and 0004.
    let kept = temp("names-kept");
    let moving = temp("names-moving");
    copy_dir(&main, &kept);
    std::fs::remove_dir_all(kept.join("0002_a")).unwrap();
    copy_dir(&kept, &moving);
    let add_a = manifest(vec![model(
        "t",
        vec![
            id_col(),
            col("a", "integer", true),
            col("x", "integer", true),
        ],
    )]);
    assert_eq!(mm(&cfg, &kept, &add_a, named("add_a")).await.exit_code(), 0);
    let y = |cols: &[&str]| {
        let mut c = vec![id_col(), col("a", "integer", true)];
        c.extend(cols.iter().map(|n| col(n, "integer", true)));
        manifest(vec![model("t", c)])
    };
    assert_eq!(
        mm(&cfg, &moving, &y(&["y"]), Options::default())
            .await
            .exit_code(),
        0
    );
    assert_eq!(
        mm(&cfg, &moving, &y(&["y", "z"]), Options::default())
            .await
            .exit_code(),
        0
    );
    let both = temp("names-both");
    copy_dir(&kept, &both);
    copy_dir(&moving, &both);
    let scratch = Scratch::from_config(&cfg).unwrap();
    let rebased = rebase_chain(&scratch, &both).await.unwrap();
    scratch.finish().await.unwrap();
    let Rebased::Moved { moved, .. } = &rebased else {
        panic!("{rebased:?}");
    };
    let names: Vec<(String, String)> = moved
        .iter()
        .map(|(a, b)| {
            (
                a.file_name().unwrap().to_string_lossy().into_owned(),
                b.file_name().unwrap().to_string_lossy().into_owned(),
            )
        })
        .collect();
    assert_eq!(
        names,
        [
            ("0002_migration".to_owned(), "0003_migration".to_owned()),
            ("0003_migration".to_owned(), "0004_migration".to_owned()),
        ]
    );
    let chain = files::read_chain(&both).unwrap();
    assert_eq!(chain.len(), 4);
    for w in chain.windows(2) {
        assert_eq!(w[1].meta.schema_before, w[0].meta.schema_after);
    }
    assert!(!both.join(files::REBASE).exists());

    // A target another folder already is: refused before anything is
    // written, the chain as it was.
    let blocked = temp("names-blocked");
    copy_dir(&kept, &blocked);
    copy_dir(&moving, &blocked);
    // The kept branch's folder is 0003_m, and the moved branch's first,
    // 0005_m, would be renumbered to it.
    std::fs::rename(blocked.join("0002_add_a"), blocked.join("0003_m")).unwrap();
    std::fs::rename(blocked.join("0002_migration"), blocked.join("0005_m")).unwrap();
    let before = snapshot(&blocked);
    let scratch = Scratch::from_config(&cfg).unwrap();
    let refused = rebase_chain(&scratch, &blocked).await.unwrap();
    scratch.finish().await.unwrap();
    assert!(
        matches!(&refused, Rebased::Refused(why) if why.contains("already is")),
        "{refused:?}"
    );
    assert_eq!(snapshot(&blocked), before, "nothing changed");
    for d in [
        main, side, merged, one, two, clash, kept, moving, both, blocked,
    ] {
        std::fs::remove_dir_all(d).unwrap();
    }
}

// Step 32's question 6: `meta.json` records the down's effect on data
// beside the up's, under the checksum, so `rollback` knows a lossy down
// with the files gone: a widening's down narrows, and loses what doesn't
// fit, while its up loses nothing.
// covers: R-0595
#[tokio::test]
async fn a_lossy_down_is_recorded_in_meta_json() {
    // `lint` reports the up's `set_type` as a table scan.
    let cfg = config("[lint]\naccept = [\"table-scan:set_type public.t.v\"]\n");
    let dir = temp("lossy-down");
    hand(
        &dir,
        "0001_init",
        "w0",
        None,
        "CREATE TABLE t (id bigint PRIMARY KEY, v character varying(5));",
        "DROP TABLE t;",
    );
    let wider = manifest(vec![model(
        "t",
        vec![id_col(), col("v", "character varying(8)", true)],
    )]);
    let out = mm(&cfg, &dir, &wider, Options::default()).await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");
    let chain = files::read_chain(&dir).unwrap();
    let meta = &chain[1].meta;
    assert_eq!(
        (meta.data_effect.as_str(), meta.down_data_effect.as_str()),
        ("none", "lossy")
    );
    let text = std::fs::read_to_string(chain[1].dir.join("meta.json")).unwrap();
    assert!(
        text.contains("  \"data_effect\": \"none\",\n  \"down_data_effect\": \"lossy\",\n"),
        "{text}"
    );
    // The checksum covers it: an edit to it is refused.
    std::fs::write(
        chain[1].dir.join("meta.json"),
        text.replace(
            "\"down_data_effect\": \"lossy\"",
            "\"down_data_effect\": \"none\"",
        ),
    )
    .unwrap();
    assert!(files::read_chain(&dir).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

/// A migration's SQL without its `-- morm:step` markers, to run as one
/// batch.
fn files_sql(sql: &str) -> String {
    sql.lines()
        .filter(|l| !l.starts_with("-- morm:step"))
        .collect::<Vec<_>>()
        .join("\n")
}

// R-0225 and R-0602: Postgres checks an index's filter and expression on
// scratch, and a feature min_postgres can't run is refused.
// covers: R-0225, R-0602
#[tokio::test]
async fn scratch_checks_filters_and_min_postgres_refuses_new_features() {
    let cfg = config("");
    let dir = temp("filter");
    let bad = |key: &str, predicate: Option<&str>| {
        manifest(vec![
            model("t", vec![id_col(), col("n", "integer", true)]).index(IndexMeta {
                name: leak("t_n"),
                key: leak(key),
                unique: false,
                method: "btree",
                predicate: predicate.map(leak),
                include: None,
                nulls_not_distinct: false,
            }),
        ])
    };
    for (key, predicate) in [("n", Some("nope > 1")), ("lower(nope)", None)] {
        let scratch = Scratch::from_config(&cfg).unwrap();
        let e = makemigrations(
            &scratch,
            &cfg,
            &bad(key, predicate),
            &dir,
            Options::default(),
        )
        .await
        .unwrap_err();
        scratch.finish().await.unwrap();
        assert_eq!(e.exit_code(), 1);
        let text = e.to_string();
        assert!(text.contains("t_n") && text.contains("nope"), "{text}");
    }
    assert!(!dir.exists(), "nothing written");
    let uuid = manifest(vec![model(
        "u",
        vec![default(col("id", "uuid", false), "uuidv7()")],
    )]);
    let out = mm(&cfg, &dir, &uuid, Options::default()).await;
    assert_eq!(out.exit_code(), 2, "{out:#?}");
    assert!(out.refusals[0].contains("uuidv7()"), "{out:#?}");
    // --empty writes an empty migration, for hand-written steps.
    let out = mm(
        &cfg,
        &dir,
        &uuid,
        Options {
            empty: true,
            name: Some("by_hand".to_owned()),
            ..Options::default()
        },
    )
    .await;
    assert!(
        matches!(&out.status, Status::Written(p) if p.ends_with("0001_by_hand")),
        "{out:#?}"
    );
    let chain = files::read_chain(&dir).unwrap();
    assert_eq!(chain[0].up, "-- morm:step tx\n");
    // The chain's first, and empty: the chain manages nothing before it
    // (S32-35), nor after it (S32-43).
    let m = &chain[0].meta;
    assert_eq!(m.schema_before, Schema::default().fingerprint());
    assert_eq!(m.schema_after, m.schema_before);
    assert!(m.objects.is_empty(), "{:?}", m.objects);
    std::fs::remove_dir_all(&dir).unwrap();
}

async fn scratch_dbs(names: &[String]) -> usize {
    let admin = common::admin().await;
    let rows = admin
        .query(
            "SELECT 1 FROM pg_database WHERE datname = ANY($1)",
            &[&names],
        )
        .await
        .unwrap();
    rows.len()
}

// R-0595: the work runs in a spawned task, and Scratch::finish runs after
// it on every path: an error, a timeout, a panic and Ctrl-C, after which
// none of its temporary databases is left. Ctrl-C comes once the database
// is made, whatever the server's speed. A timeout is a fixed time, so it
// runs as a role of its own with a timeout of 0 ms, then 1, 2, 4 and so on:
// each stops the work wherever it is, before, during or after
// `CREATE DATABASE`, and leaves the role no database, until one stops it
// after its database is made, which is then gone too.
// covers: R-0595
#[tokio::test]
async fn every_path_drops_the_runs_temporary_databases() {
    let cfg = config("");
    for path in ["error", "panic", "stop"] {
        let scratch = Arc::new(Scratch::from_config(&cfg).unwrap());
        let made = Arc::new(std::sync::Mutex::new(Vec::new()));
        // Ctrl-C comes once the database is made, however slow the server.
        let ready = Arc::new(tokio::sync::Notify::new());
        let (s, m, r) = (scratch.clone(), made.clone(), ready.clone());
        let work = async move {
            let db = s.create().await?;
            m.lock().unwrap().push(db.name().to_owned());
            r.notify_one();
            match path {
                "error" => {
                    drop(db);
                    Err(morm_migrate::Error::Chain {
                        message: "stopped".into(),
                    })
                }
                "panic" => panic!("a test panic"),
                _ => {
                    let _db = db;
                    std::future::pending::<()>().await;
                    Ok(())
                }
            }
        };
        let stop = async move {
            if path == "stop" {
                ready.notified().await;
            } else {
                std::future::pending::<()>().await;
            }
        };
        let (result, finished) = guarded(&scratch, work, stop, None).await;
        finished.unwrap();
        match (path, result) {
            ("error", Err(Stopped::Error(_)))
            | ("panic", Err(Stopped::Panicked(_)))
            | ("stop", Err(Stopped::Interrupted)) => {}
            (p, r) => panic!("{p}: {r:?}"),
        }
        let names = made.lock().unwrap().clone();
        assert_eq!(names.len(), 1, "{path}");
        assert_eq!(scratch_dbs(&names).await, 0, "{path}: {names:?} left");
    }

    const ROLE: &str = "morm_mm_guard";
    common::role(ROLE, "LOGIN CREATEDB").await;
    let cfg = config_as(ROLE, "");
    let owned = || async {
        let admin = common::admin().await;
        let n: i64 = admin
            .query_one(
                "SELECT count(*) FROM pg_database d JOIN pg_roles r ON r.oid = d.datdba \
                 WHERE r.rolname = $1",
                &[&ROLE],
            )
            .await
            .unwrap()
            .get(0);
        n
    };
    assert_eq!(owned().await, 0);
    let mut ms = 0;
    loop {
        let scratch = Arc::new(Scratch::from_config(&cfg).unwrap());
        let made = Arc::new(std::sync::Mutex::new(Vec::new()));
        let (s, m) = (scratch.clone(), made.clone());
        let work = async move {
            let db = s.create().await?;
            m.lock().unwrap().push(db.name().to_owned());
            let _db = db;
            std::future::pending::<()>().await;
            Ok(())
        };
        let timeout = Some(Duration::from_millis(ms));
        let (result, finished) = guarded(&scratch, work, std::future::pending(), timeout).await;
        finished.unwrap();
        assert!(
            matches!(result, Err(Stopped::TimedOut)),
            "{ms} ms: {result:?}"
        );
        assert_eq!(owned().await, 0, "{ms} ms: a database is left");
        if !made.lock().unwrap().is_empty() {
            break;
        }
        assert!(ms < 120_000, "no database was made in 2 minutes");
        ms = (ms * 2).max(1);
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        if e.path().is_dir() {
            copy_dir(&e.path(), &to.join(e.file_name()));
        } else {
            std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    }
}

// R-0596: two branches each adding a migration on the same parent, merged,
// are found diverged, and rebase-chain puts one after the other; when the
// moved one can't follow, it's refused and nothing changes.
// covers: R-0596, R-0949
#[tokio::test]
async fn a_diverged_chain_is_found_and_rebased() {
    use morm_migrate::makemigrations::{Rebased, rebase_chain};
    let cfg = config("");
    let main = temp("rebase-main");
    let base = manifest(vec![model("t", vec![id_col()])]);
    assert_eq!(
        mm(&cfg, &main, &base, Options::default()).await.exit_code(),
        0
    );
    let side = temp("rebase-side");
    copy_dir(&main, &side);
    let left = || manifest(vec![model("t", vec![id_col(), col("a", "integer", true)])]);
    let right = || manifest(vec![model("t", vec![id_col()]), model("u", vec![id_col()])]);
    let named = |n: &str| Options {
        name: Some(n.to_owned()),
        ..Options::default()
    };
    assert_eq!(mm(&cfg, &main, &left(), named("left")).await.exit_code(), 0);
    assert_eq!(
        mm(&cfg, &side, &right(), named("right")).await.exit_code(),
        0
    );
    let merged = temp("rebase-merged");
    copy_dir(&main, &merged);
    copy_dir(&side, &merged);
    let both = manifest(vec![
        model("t", vec![id_col(), col("a", "integer", true)]),
        model("u", vec![id_col()]),
    ]);
    let scratch = Scratch::from_config(&cfg).unwrap();
    let e = makemigrations(&scratch, &cfg, &both, &merged, Options::default())
        .await
        .unwrap_err();
    assert_eq!(e.exit_code(), 1);
    assert!(e.to_string().contains("diverged"), "{e}");
    let rebased = rebase_chain(&scratch, &merged).await.unwrap();
    scratch.finish().await.unwrap();
    let Rebased::Moved { moved, removed } = rebased else {
        panic!("{rebased:?}");
    };
    assert_eq!(moved.len(), 1);
    assert!(removed.is_empty());
    assert!(
        moved[0].0.ends_with("0002_right") && moved[0].1.ends_with("0003_right"),
        "{moved:?}"
    );
    let chain = files::read_chain(&merged).unwrap();
    assert_eq!(chain.len(), 3);
    assert_eq!(
        chain[2].meta.parent.as_deref(),
        Some(chain[1].meta.id.as_str())
    );
    assert_eq!(chain[2].meta.schema_before, chain[1].meta.schema_after);
    let again = mm(&cfg, &merged, &both, Options::default()).await;
    assert_eq!(again.status, Status::NoChanges, "{again:#?}");
    // A rebase that stopped before its last file went is finished, and said
    // so, not reported as nothing to do (S32-31).
    let left = merged.join(files::REBASE);
    std::fs::create_dir_all(left.join(files::NEW)).unwrap();
    std::fs::create_dir(left.join(files::OLD)).unwrap();
    std::fs::write(left.join(files::READY), "0002_right\n").unwrap();
    copy_dir(&side, &left.join(files::OLD));
    let scratch = Scratch::from_config(&cfg).unwrap();
    let finished = rebase_chain(&scratch, &merged).await.unwrap();
    let nothing = rebase_chain(&scratch, &merged).await.unwrap();
    scratch.finish().await.unwrap();
    assert_eq!(finished, Rebased::Finished);
    assert_eq!(nothing, Rebased::NotDiverged);
    assert!(!left.exists());
    assert_eq!(files::read_chain(&merged).unwrap().len(), 3);

    // Both branches add the same column: the moved one can't follow.
    let side2 = temp("rebase-side2");
    copy_dir(&side, &side2);
    std::fs::remove_dir_all(side2.join("0002_right")).unwrap();
    let wider = manifest(vec![model("t", vec![id_col(), col("a", "bigint", true)])]);
    assert_eq!(mm(&cfg, &side2, &wider, named("same")).await.exit_code(), 0);
    let clash = temp("rebase-clash");
    copy_dir(&main, &clash);
    copy_dir(&side2, &clash);
    let scratch = Scratch::from_config(&cfg).unwrap();
    let refused = rebase_chain(&scratch, &clash).await.unwrap();
    scratch.finish().await.unwrap();
    assert!(
        matches!(&refused, Rebased::Refused(why) if why.contains("can't follow")),
        "{refused:?}"
    );
    assert!(clash.join("0002_same").exists() && clash.join("0002_left").exists());
    for d in [main, side, merged, side2, clash] {
        std::fs::remove_dir_all(d).unwrap();
    }
}
