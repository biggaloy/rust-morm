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

/// `db_check` on each other column family it writes a CHECK for (S9-3):
/// `varchar(n)` and `citext` text, `smallint`, `numeric`, and `varchar`
/// with `choices`.
#[morm::model(table = "families", no_default)]
pub struct Families {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "varchar(8)", len = "2..=4", db_check)]
    pub short: String,
    #[col(sql = "citext", len = "2..=3", db_check)]
    pub name: String,
    #[col(sql = "smallint", min = -3, max = 3, db_check)]
    pub small: i16,
    #[col(sql = "numeric", min = 10, max = 20, db_check)]
    pub big: i64,
    #[col(sql = "character varying", choices = "on,off", db_check)]
    pub state: String,
}

/// The table as morm's DDL will write it from `Families`'s metadata, its
/// rules CHECKs as `rules_tests.rs` pins them.
const FAMILIES: &str = "CREATE TABLE families (
    \"id\" bigint PRIMARY KEY,
    \"short\" varchar(8) NOT NULL,
    \"name\" citext NOT NULL,
    \"small\" smallint NOT NULL,
    \"big\" numeric NOT NULL,
    \"state\" character varying NOT NULL,
    CONSTRAINT \"__CHK_families_short_rules__\"
        CHECK (char_length(\"short\") >= 2 AND char_length(\"short\") <= 4),
    CONSTRAINT \"__CHK_families_name_rules__\"
        CHECK (char_length(\"name\") >= 2 AND char_length(\"name\") <= 3),
    CONSTRAINT \"__CHK_families_small_rules__\" CHECK (\"small\" >= '-3' AND \"small\" <= '3'),
    CONSTRAINT \"__CHK_families_big_rules__\" CHECK (\"big\" >= '10' AND \"big\" <= '20'),
    CONSTRAINT \"__CHK_families_state_rules__\" CHECK (\"state\" IN ('on', 'off'))
)";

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

/// `text` as a quoted SQL literal.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

// covers: R-0302, R-0176
#[tokio::test]
async fn each_column_family_db_check_takes_agrees_with_the_app() {
    // S9-2 and S9-3: on varchar(n), citext (length only), smallint, numeric
    // and varchar with choices, Postgres and the app refuse the same values,
    // trailing spaces and case included.
    let client = connect().await;
    for sql in [
        "DROP SCHEMA IF EXISTS morm_step09_families CASCADE",
        "CREATE SCHEMA morm_step09_families",
        "SET search_path TO morm_step09_families, public",
        "CREATE EXTENSION IF NOT EXISTS citext",
        FAMILIES,
    ] {
        simple_rows(&client, sql).await;
    }
    let base = |id: i64| Families {
        id,
        short: "ab".to_owned(),
        name: "ab".to_owned(),
        small: 0,
        big: 10,
        state: "on".to_owned(),
    };
    type Change = Box<dyn Fn(&mut Families)>;
    let cases: Vec<(&str, Change, Option<&str>)> = vec![
        ("valid", Box::new(|_| {}), None),
        ("short 1", Box::new(|r| r.short = "a".into()), Some("short")),
        (
            "short 4 with spaces",
            Box::new(|r| r.short = "ab  ".into()),
            None,
        ),
        (
            "short 5 with spaces",
            Box::new(|r| r.short = "ab   ".into()),
            Some("short"),
        ),
        (
            "short 3 characters",
            Box::new(|r| r.short = "é😀a".into()),
            None,
        ),
        ("name 1", Box::new(|r| r.name = "a".into()), Some("name")),
        ("name capitals", Box::new(|r| r.name = "ABC".into()), None),
        ("name 4", Box::new(|r| r.name = "abcd".into()), Some("name")),
        (
            "name 2 characters",
            Box::new(|r| r.name = "é😀".into()),
            None,
        ),
        ("small -4", Box::new(|r| r.small = -4), Some("small")),
        ("small -3", Box::new(|r| r.small = -3), None),
        ("small 3", Box::new(|r| r.small = 3), None),
        ("small 4", Box::new(|r| r.small = 4), Some("small")),
        ("big 9", Box::new(|r| r.big = 9), Some("big")),
        ("big 20", Box::new(|r| r.big = 20), None),
        ("big 21", Box::new(|r| r.big = 21), Some("big")),
        ("state off", Box::new(|r| r.state = "off".into()), None),
        (
            "state On",
            Box::new(|r| r.state = "On".into()),
            Some("state"),
        ),
        (
            "state on with a space",
            Box::new(|r| r.state = "on ".into()),
            Some("state"),
        ),
        (
            "state empty",
            Box::new(|r| r.state = String::new()),
            Some("state"),
        ),
    ];
    for (i, (case, change, want)) in cases.into_iter().enumerate() {
        let mut row = base(i64::try_from(i).unwrap());
        change(&mut row);
        let app = match check_rules(&row) {
            Ok(()) => None,
            Err(Error::Validation(errors)) => errors.errors()[0].field,
            Err(other) => panic!("{other}"),
        };
        assert_eq!(app, want, "{case}: the app");
        let sql = format!(
            "INSERT INTO families (id, short, name, small, big, state) VALUES ({}, {}, {}, {}, {}, {})",
            row.id,
            quoted(&row.short),
            quoted(&row.name),
            row.small,
            row.big,
            quoted(&row.state),
        );
        let db = match client.simple_query(&sql).await {
            Ok(_) => None,
            Err(err) => {
                let db = err.as_db_error().unwrap_or_else(|| panic!("{err}"));
                assert_eq!(db.code().code(), "23514", "{case}: {db}");
                let name = db.constraint().unwrap().to_owned();
                Some(
                    name.strip_prefix("__CHK_families_")
                        .and_then(|n| n.strip_suffix("_rules__"))
                        .unwrap_or_else(|| panic!("{name}"))
                        .to_owned(),
                )
            }
        };
        assert_eq!(db.as_deref(), want, "{case}: Postgres");
    }
    simple_rows(&client, "DROP SCHEMA morm_step09_families CASCADE").await;
}

/// Literal defaults the rules take, each as Postgres stores it (S9-10), every
/// one of its column's own kind (S6-15): a bare number on a number field,
/// `'Infinity'::float8` beside a `min`, a list and `bytea` beside `len`, and
/// quoted text that reads as a number or a boolean on a text field; and a
/// literal cast to the column's own type, read as the literal inside
/// (S9-12), with a cast to `varchar(n)` cut as Postgres cuts it.
#[morm::model(table = "defaulted")]
pub struct Defaulted {
    #[col(pk)]
    pub id: i64,
    #[col(default = "5", min = 1, max = 9, db_check)]
    pub bare_int: Option<i32>,
    #[col(default = "'Infinity'::float8", min = 0, db_check)]
    pub top: Option<f64>,
    #[col(default = "'{a,\"b c\"}'", len = "1..=2", db_check)]
    pub list: Option<Vec<String>>,
    #[col(default = "'\\x0102'", len = "..=2", db_check)]
    pub bytes: Option<Vec<u8>>,
    #[col(default = "'5.0'", len = "3..=3", db_check)]
    pub num_text: Option<String>,
    #[col(default = "'true'", choices = "true,false", db_check)]
    pub flag_text: Option<String>,
    #[col(default = "'{}'::text[]", len = "..=3", db_check)]
    pub cast_list: Option<Vec<String>>,
    #[col(default = "'0'::integer", min = 0, max = 9, db_check)]
    pub cast_int: Option<i32>,
    #[col(
        sql = "varchar(3)",
        default = "'abcd'::varchar(3)",
        choices = "abc,xyz",
        db_check
    )]
    pub cut: Option<String>,
}

// covers: R-0302, R-0292
#[tokio::test]
async fn a_literal_default_the_rules_take_is_stored_as_they_take_it() {
    // S9-10: a row that leaves each field to the database passes the
    // CHECKs morm writes, and holds what the app's rules take.
    let client = connect().await;
    // Its CHECKs as the macro writes them, in the form `CHECKED` gives.
    let table = "CREATE TABLE defaulted (
    \"id\" bigint PRIMARY KEY,
    \"bare_int\" integer DEFAULT 5,
    \"top\" double precision DEFAULT 'Infinity'::float8,
    \"list\" text[] DEFAULT '{a,\"b c\"}',
    \"bytes\" bytea DEFAULT '\\x0102',
    \"num_text\" text DEFAULT '5.0',
    \"flag_text\" text DEFAULT 'true',
    \"cast_list\" text[] DEFAULT '{}'::text[],
    \"cast_int\" integer DEFAULT '0'::integer,
    \"cut\" varchar(3) DEFAULT 'abcd'::varchar(3),
    CONSTRAINT \"__CHK_defaulted_bare_int_rules__\"
        CHECK (\"bare_int\" >= '1' AND \"bare_int\" <= '9'),
    CONSTRAINT \"__CHK_defaulted_top_rules__\" CHECK (\"top\" >= '0' AND \"top\" <> 'NaN'),
    CONSTRAINT \"__CHK_defaulted_list_rules__\"
        CHECK (cardinality(\"list\") >= 1 AND cardinality(\"list\") <= 2),
    CONSTRAINT \"__CHK_defaulted_bytes_rules__\" CHECK (octet_length(\"bytes\") <= 2),
    CONSTRAINT \"__CHK_defaulted_num_text_rules__\" CHECK (char_length(\"num_text\") = 3),
    CONSTRAINT \"__CHK_defaulted_flag_text_rules__\"
        CHECK (\"flag_text\" IN ('true', 'false')),
    CONSTRAINT \"__CHK_defaulted_cast_list_rules__\" CHECK (cardinality(\"cast_list\") <= 3),
    CONSTRAINT \"__CHK_defaulted_cast_int_rules__\"
        CHECK (\"cast_int\" >= '0' AND \"cast_int\" <= '9'),
    CONSTRAINT \"__CHK_defaulted_cut_rules__\" CHECK (\"cut\" IN ('abc', 'xyz'))
)";
    for sql in [
        "DROP SCHEMA IF EXISTS morm_step09_defaults CASCADE",
        "CREATE SCHEMA morm_step09_defaults",
        "SET search_path TO morm_step09_defaults, public",
        table,
        "INSERT INTO defaulted (id) VALUES (1)",
    ] {
        simple_rows(&client, sql).await;
    }
    let row = client
        .query_one(
            "SELECT bare_int, top, list, bytes, num_text, flag_text, cast_list, cast_int, cut \
             FROM defaulted",
            &[],
        )
        .await
        .unwrap();
    let stored = Defaulted {
        id: 1,
        bare_int: row.get(0),
        top: row.get(1),
        list: row.get(2),
        bytes: row.get(3),
        num_text: row.get(4),
        flag_text: row.get(5),
        cast_list: row.get(6),
        cast_int: row.get(7),
        cut: row.get(8),
    };
    assert_eq!(stored.bare_int, Some(5));
    assert_eq!(stored.top, Some(f64::INFINITY));
    assert_eq!(stored.list, Some(vec!["a".to_owned(), "b c".to_owned()]));
    assert_eq!(stored.bytes, Some(vec![1, 2]));
    assert_eq!(stored.num_text.as_deref(), Some("5.0"));
    assert_eq!(stored.flag_text.as_deref(), Some("true"));
    assert_eq!(stored.cast_list, Some(Vec::new()));
    assert_eq!(stored.cast_int, Some(0));
    assert_eq!(stored.cut.as_deref(), Some("abc"));
    check_rules(&stored).unwrap();
    simple_rows(&client, "DROP SCHEMA morm_step09_defaults CASCADE").await;
}
