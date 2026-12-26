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
use morm_migrate::makemigrations::{Options, Outcome, Status, Stopped, guarded, makemigrations};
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
        checksum: String::new(),
        decisions: Vec::new(),
        data_effect: "none".to_owned(),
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
    let both = mm(&cfg, &dir, &missing(), Options::default()).await;
    assert_eq!(both.exit_code(), 2, "{both:#?}");
    assert!(
        both.refusals[0].contains("morm_no_such_ext") && both.refusals[0].contains("t need"),
        "{both:#?}"
    );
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
    assert_eq!(chain[1].meta.decisions[0].id, lossy);
    assert_eq!(chain[1].meta.decisions[0].direction, "up");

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

    // A table renamed by its model's `was`. Its key keeps the old name, so
    // the models' key under the new one is added again, a lint finding.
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
    let cfg_b = config("[lint]\naccept = [\"table-scan:add_primary_key public.b\"]\n");
    let moved = manifest(vec![
        model("t", vec![id_col(), col("old_name", "text", true)]),
        model("b", vec![id_col(), col("x", "integer", true)]).was("a"),
    ]);
    let out = mm(&cfg_b, &dir4, &moved, plan(Options::default())).await;
    assert_eq!(out.exit_code(), 0, "{out:#?}");
    assert!(
        out.up
            .contains("ALTER TABLE \"public\".\"a\" RENAME TO \"b\""),
        "{}",
        out.up
    );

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
    assert_eq!(chain[0].meta.schema_before, chain[0].meta.schema_after);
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
// none of its temporary databases is left.
// covers: R-0595
#[tokio::test]
async fn every_path_drops_the_runs_temporary_databases() {
    let cfg = config("");
    for path in ["error", "timeout", "panic", "stop"] {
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
        // Long enough for the database to be made first.
        let timeout = (path == "timeout").then_some(Duration::from_secs(10));
        let (result, finished) = guarded(&scratch, work, stop, timeout).await;
        finished.unwrap();
        match (path, result) {
            ("error", Err(Stopped::Error(_)))
            | ("timeout", Err(Stopped::TimedOut))
            | ("panic", Err(Stopped::Panicked(_)))
            | ("stop", Err(Stopped::Interrupted)) => {}
            (p, r) => panic!("{p}: {r:?}"),
        }
        let names = made.lock().unwrap().clone();
        assert_eq!(names.len(), 1, "{path}");
        assert_eq!(scratch_dbs(&names).await, 0, "{path}: {names:?} left");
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
    let Rebased::Moved(moved) = rebased else {
        panic!("{rebased:?}");
    };
    assert_eq!(moved.len(), 1);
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

    // Both branches add the same column: the moved one can't follow.
    let side2 = temp("rebase-side2");
    copy_dir(&side, &side2);
    std::fs::remove_dir_all(side2.join("0002_right")).unwrap();
    // (The very same change on both would have the same id, which the
    // chain refuses on its own.)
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
