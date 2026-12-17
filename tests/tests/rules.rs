//! Step 09's `db_check` on Postgres (R-0302): the CHECKs `#[model]` writes
//! into the metadata for each declarative rule (checked word for word in
//! morm's `rules_tests.rs`) accept and refuse each value at each boundary
//! exactly as the rule does in the app.

use morm::__private::check_rules;
use morm::Error;
use morm_tests::{connect, simple_rows};
use tokio_postgres::Client;

/// `db_check` on each rule, as in morm's `rules_tests.rs`.
#[morm::model(table = "checked", no_default)]
#[derive(Clone)]
pub struct Checked {
    #[col(pk)]
    pub id: i64,
    #[col(min = 1, max = 100, db_check)]
    pub qty: i32,
    #[col(len = "3..=65", db_check)]
    pub username: String,
    #[col(choices = "admin,user,o'brien", db_check)]
    pub kind: String,
    #[col(len = "..=3", db_check)]
    pub tags: Vec<String>,
    #[col(len = "1..=2", db_check)]
    pub bytes: Vec<u8>,
    #[col(len = "4..=4", choices = "abcd,wxyz", db_check)]
    pub code: Option<String>,
    #[col(min = 0.1, max = 2.5, db_check)]
    pub ratio: f32,
    #[col(min = -5, db_check)]
    pub delta: Option<i64>,
    #[col(min = 0.5, db_check)]
    pub floor: f64,
    #[col(min = 1)]
    pub unchecked: i32,
}

/// The table as morm's DDL will write it from `Checked`'s metadata, its
/// rules CHECKs as `rules_tests.rs` pins them.
const CHECKED: &str = "CREATE TABLE checked (
    \"id\" bigint PRIMARY KEY,
    \"qty\" integer NOT NULL,
    \"username\" text NOT NULL,
    \"kind\" text NOT NULL,
    \"tags\" text[] NOT NULL,
    \"bytes\" bytea NOT NULL,
    \"code\" text,
    \"ratio\" real NOT NULL,
    \"delta\" bigint,
    \"floor\" double precision NOT NULL,
    \"unchecked\" integer NOT NULL,
    CONSTRAINT \"__CHK_checked_qty_rules__\" CHECK (\"qty\" >= '1' AND \"qty\" <= '100'),
    CONSTRAINT \"__CHK_checked_username_rules__\"
        CHECK (char_length(\"username\") >= 3 AND char_length(\"username\") <= 65),
    CONSTRAINT \"__CHK_checked_kind_rules__\" CHECK (\"kind\" IN ('admin', 'user', 'o''brien')),
    CONSTRAINT \"__CHK_checked_tags_rules__\" CHECK (cardinality(\"tags\") <= 3),
    CONSTRAINT \"__CHK_checked_bytes_rules__\"
        CHECK (octet_length(\"bytes\") >= 1 AND octet_length(\"bytes\") <= 2),
    CONSTRAINT \"__CHK_checked_code_rules__\"
        CHECK (char_length(\"code\") = 4 AND \"code\" IN ('abcd', 'wxyz')),
    CONSTRAINT \"__CHK_checked_ratio_rules__\" CHECK (\"ratio\" >= '0.1' AND \"ratio\" <= '2.5'),
    CONSTRAINT \"__CHK_checked_delta_rules__\" CHECK (\"delta\" >= '-5'),
    CONSTRAINT \"__CHK_checked_floor_rules__\" CHECK (\"floor\" >= '0.5' AND \"floor\" <> 'NaN')
)";

fn base(id: i64) -> Checked {
    Checked {
        id,
        qty: 1,
        username: "abc".to_owned(),
        kind: "admin".to_owned(),
        tags: Vec::new(),
        bytes: vec![0],
        code: None,
        ratio: 1.0,
        delta: None,
        floor: 0.5,
        unchecked: 1,
    }
}

/// The field whose rules the app refuses `row` by, if any: each case breaks
/// one field's.
fn app_refuses(row: &Checked) -> Option<&'static str> {
    match check_rules(row) {
        Ok(()) => None,
        Err(Error::Validation(errors)) => {
            // Several of one field's rules may break, such as `len` and
            // `choices` on "abc".
            let field = errors.errors()[0].field;
            assert!(errors.errors().iter().all(|e| e.field == field), "{errors}");
            field
        }
        Err(other) => panic!("{other}"),
    }
}

/// The field whose CHECK Postgres refuses `row` by, if any.
async fn database_refuses(client: &Client, row: &Checked) -> Option<String> {
    let sql = format!(
        "INSERT INTO checked ({}) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        Checked::SELECT
    );
    let result = client
        .execute(
            &sql,
            &[
                &row.id,
                &row.qty,
                &row.username,
                &row.kind,
                &row.tags,
                &row.bytes,
                &row.code,
                &row.ratio,
                &row.delta,
                &row.floor,
                &row.unchecked,
            ],
        )
        .await;
    let err = result.err()?;
    let db = err.as_db_error().unwrap_or_else(|| panic!("{err}"));
    assert_eq!(db.code().code(), "23514", "{db}");
    let name = db.constraint().unwrap();
    let field = name
        .strip_prefix("__CHK_checked_")
        .and_then(|n| n.strip_suffix("_rules__"))
        .unwrap_or_else(|| panic!("{name}"));
    Some(field.to_owned())
}

// covers: R-0302, R-0176, R-0292
#[tokio::test]
async fn each_db_check_refuses_what_its_rule_refuses_at_each_boundary() {
    let client = connect().await;
    for sql in [
        "DROP SCHEMA IF EXISTS morm_step09_rules CASCADE",
        "CREATE SCHEMA morm_step09_rules",
        "SET search_path TO morm_step09_rules",
        CHECKED,
    ] {
        simple_rows(&client, sql).await;
    }
    let below = |x: f32| f32::from_bits(x.to_bits() - 1);
    let above = |x: f32| f32::from_bits(x.to_bits() + 1);
    // Each change to a valid row, and the field that refuses it, if any.
    type Change = Box<dyn Fn(&mut Checked)>;
    let cases: Vec<(&str, Change, Option<&str>)> = vec![
        ("valid", Box::new(|_| {}), None),
        ("qty 0", Box::new(|r| r.qty = 0), Some("qty")),
        ("qty 1", Box::new(|r| r.qty = 1), None),
        ("qty 100", Box::new(|r| r.qty = 100), None),
        ("qty 101", Box::new(|r| r.qty = 101), Some("qty")),
        (
            "username 2",
            Box::new(|r| r.username = "ab".into()),
            Some("username"),
        ),
        ("username 3", Box::new(|r| r.username = "é😀a".into()), None),
        (
            "username 65",
            Box::new(|r| r.username = "é".repeat(65)),
            None,
        ),
        (
            "username 66",
            Box::new(|r| r.username = "é".repeat(66)),
            Some("username"),
        ),
        ("kind user", Box::new(|r| r.kind = "user".into()), None),
        (
            "kind o'brien",
            Box::new(|r| r.kind = "o'brien".into()),
            None,
        ),
        (
            "kind Admin",
            Box::new(|r| r.kind = "Admin".into()),
            Some("kind"),
        ),
        (
            "kind empty",
            Box::new(|r| r.kind = String::new()),
            Some("kind"),
        ),
        (
            "tags 3",
            Box::new(|r| r.tags = vec![String::new(); 3]),
            None,
        ),
        (
            "tags 4",
            Box::new(|r| r.tags = vec![String::new(); 4]),
            Some("tags"),
        ),
        ("bytes 0", Box::new(|r| r.bytes = vec![]), Some("bytes")),
        ("bytes 2", Box::new(|r| r.bytes = vec![1, 2]), None),
        (
            "bytes 3",
            Box::new(|r| r.bytes = vec![1, 2, 3]),
            Some("bytes"),
        ),
        (
            "code abcd",
            Box::new(|r| r.code = Some("abcd".into())),
            None,
        ),
        (
            "code wxyz",
            Box::new(|r| r.code = Some("wxyz".into())),
            None,
        ),
        (
            "code abc",
            Box::new(|r| r.code = Some("abc".into())),
            Some("code"),
        ),
        (
            "code abce",
            Box::new(|r| r.code = Some("abce".into())),
            Some("code"),
        ),
        // An f32 bound is the literal as `real` reads it, on both sides.
        ("ratio 0.1", Box::new(|r| r.ratio = 0.1), None),
        (
            "ratio below 0.1",
            Box::new(move |r| r.ratio = below(0.1)),
            Some("ratio"),
        ),
        ("ratio 2.5", Box::new(|r| r.ratio = 2.5), None),
        (
            "ratio above 2.5",
            Box::new(move |r| r.ratio = above(2.5)),
            Some("ratio"),
        ),
        (
            "ratio infinity",
            Box::new(|r| r.ratio = f32::INFINITY),
            Some("ratio"),
        ),
        // Postgres orders NaN above every number, so `max` refuses it there;
        // the app refuses it by `min` and `max` both, reported as one field.
        ("ratio NaN", Box::new(|r| r.ratio = f32::NAN), Some("ratio")),
        ("delta -5", Box::new(|r| r.delta = Some(-5)), None),
        ("delta -6", Box::new(|r| r.delta = Some(-6)), Some("delta")),
        // A float's min alone refuses NaN in its CHECK too.
        ("floor NaN", Box::new(|r| r.floor = f64::NAN), Some("floor")),
        (
            "floor below 0.5",
            Box::new(|r| r.floor = f64::from_bits(0.5f64.to_bits() - 1)),
            Some("floor"),
        ),
        (
            "floor infinity",
            Box::new(|r| r.floor = f64::INFINITY),
            None,
        ),
        // A rule without db_check is the app's only.
        ("unchecked 0", Box::new(|r| r.unchecked = 0), None),
    ];
    for (i, (case, change, want)) in cases.into_iter().enumerate() {
        let mut row = base(i64::try_from(i).unwrap());
        change(&mut row);
        let db = database_refuses(&client, &row).await;
        assert_eq!(db.as_deref(), want, "{case}: Postgres");
        if case == "ratio NaN" {
            let Err(Error::Validation(errors)) = check_rules(&row) else {
                panic!("{case}: the app took NaN");
            };
            let codes: Vec<_> = errors.errors().iter().map(|e| e.code).collect();
            assert_eq!(codes, ["min", "max"], "{case}");
            continue;
        }
        let app = if case == "unchecked 0" {
            // Only the unchecked rule breaks, so the database takes it.
            Some("unchecked")
        } else {
            want
        };
        assert_eq!(app_refuses(&row), app, "{case}: the app");
    }
    let rows = simple_rows(&client, "SELECT count(*) FROM checked").await;
    let taken = rows[0].get(0).unwrap();
    assert_eq!(taken, "16");
}
