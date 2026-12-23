//! Step 09's checks of the rules and `clean` `#[model]` writes, in morm's
//! own tests so the schema metadata is compiled in, as in `model_tests.rs`:
//! every rule accepts and rejects at its boundary, `clean` replaces what it
//! cleans, and `db_check` writes each rule into a CHECK (word for word
//! here; `tests/tests/rules.rs` runs them on Postgres).

use std::borrow::Cow;

use morm_core::meta::{ConstraintKind, ModelMeta};

use crate::__private::{CleanNow, FieldRules, Rules, check_field, check_rules, clean_field};
use crate::{
    Column, Error, FieldError, Hooks, OrDefault, Overrides, Result, ValidationErrors, model,
};

/// A stand-in for a slow password hash: refuses an empty password.
pub fn hash_password(password: String) -> Result<String> {
    if password.is_empty() {
        let mut errors = ValidationErrors::new();
        errors.push(FieldError::new(Some("password"), "empty", "is empty"));
        return Err(errors.into());
    }
    Ok(format!("hashed:{}", password.len()))
}

/// Trims surrounding spaces.
pub fn trim(s: String) -> Result<String> {
    Ok(s.trim().to_owned())
}

/// Lowercases an optional value.
fn lower(s: Option<String>) -> Result<Option<String>> {
    Ok(s.map(|s| s.to_lowercase()))
}

/// R-0292's example, as written.
#[rustfmt::skip]
#[model(table = "account", no_default)]
pub struct Account {
    #[col(pk)]
    pub id: i64,
    #[col(min = 1, max = 100)]            pub qty: i32,      // declarative, generated inline
    #[col(len = "3..=65")]                pub username: String,
    #[col(choices = "admin,user,system")] pub kind: String,
    #[col(clean = "hash_password", blocking)] pub password: String,  // fn(T) -> Result<T>
    /// No rules: nothing is written for it.
    pub note: String,
}

fn account() -> Account {
    Account {
        id: 1,
        qty: 1,
        username: "abc".to_owned(),
        kind: "admin".to_owned(),
        password: "secret".to_owned(),
        note: String::new(),
    }
}

/// The codes of the rules `row` breaks, with their fields, in order.
fn broken<M: Rules>(row: &M) -> Vec<(&'static str, &'static str)> {
    let mut errors = ValidationErrors::new();
    row.check_rules(&mut errors);
    errors
        .errors()
        .iter()
        .map(|e| (e.field.unwrap(), e.code))
        .collect()
}

// covers: R-0176, R-0291, R-0292
#[test]
fn the_plans_example_accepts_and_rejects_at_each_boundary() {
    const { assert!(<Account as Rules>::RULES) };
    const { assert!(!<Account as Rules>::CLEAN) };
    const { assert!(<Account as Rules>::CLEAN_BLOCKING) };
    assert!(check_rules(&account()).is_ok());

    // min = 1, max = 100.
    for (qty, ok) in [
        (0, false),
        (1, true),
        (100, true),
        (101, false),
        (-1, false),
    ] {
        let row = Account { qty, ..account() };
        assert_eq!(broken(&row).is_empty(), ok, "qty = {qty}");
    }
    assert_eq!(
        broken(&Account {
            qty: 0,
            ..account()
        }),
        [("qty", "min")]
    );
    assert_eq!(
        broken(&Account {
            qty: 101,
            ..account()
        }),
        [("qty", "max")]
    );

    // len = "3..=65", in characters, as Postgres's char_length counts.
    for (name, ok) in [
        ("ab".to_owned(), false),
        ("abc".to_owned(), true),
        ("a".repeat(65), true),
        ("a".repeat(66), false),
        // Two bytes each: 3 characters in 6 bytes, 65 in 130, 66 in 132.
        ("é".repeat(2), false),
        ("é".repeat(3), true),
        ("é".repeat(65), true),
        ("é".repeat(66), false),
        // Four bytes each: 16 characters in 64 bytes, 17 in 68.
        ("😀".repeat(2), false),
        ("😀".repeat(3), true),
        ("😀".repeat(65), true),
        ("😀".repeat(66), false),
        // Mixed: 65 characters in 66 bytes, and 2 in 5.
        (format!("é{}", "a".repeat(64)), true),
        ("😀a".to_owned(), false),
    ] {
        let row = Account {
            username: name.clone(),
            ..account()
        };
        let got = broken(&row);
        assert_eq!(got.is_empty(), ok, "{} characters", name.chars().count());
        if !ok {
            assert_eq!(got, [("username", "len")]);
        }
    }

    // choices = "admin,user,system": exactly one of them.
    for (kind, ok) in [
        ("admin", true),
        ("user", true),
        ("system", true),
        ("Admin", false),
        ("admin ", false),
        ("", false),
        ("admin,user", false),
    ] {
        let row = Account {
            kind: kind.to_owned(),
            ..account()
        };
        assert_eq!(broken(&row).is_empty(), ok, "kind = {kind:?}");
    }

    // Every broken rule is reported, in field order, with its message.
    let row = Account {
        qty: 0,
        username: "ab".to_owned(),
        kind: "root".to_owned(),
        ..account()
    };
    let Err(Error::Validation(errors)) = check_rules(&row) else {
        panic!("rules passed");
    };
    let all: Vec<_> = errors
        .errors()
        .iter()
        .map(|e| (e.field, e.code, e.message.as_ref()))
        .collect();
    assert_eq!(
        all,
        [
            (Some("qty"), "min", "must be at least 1"),
            (Some("username"), "len", "length must be 3 to 65"),
            (
                Some("kind"),
                "choices",
                "must be one of: admin, user, system"
            ),
        ]
    );

    // The password's clean is blocking: only clean_blocking runs it.
    let mut row = account();
    row.clean().unwrap();
    assert_eq!(row.password, "secret");
    row.clean_blocking().unwrap();
    assert_eq!(row.password, "hashed:6");
}

/// `min` and `max` on each kind of number, and inside `Option`.
#[model(table = "bounds", no_default)]
pub struct Bounds {
    #[col(pk)]
    pub id: i64,
    #[col(min = -128, max = 127)]
    pub small: i16,
    #[col(min = 0.5, max = 2.5)]
    pub ratio: f64,
    #[col(min = 0.1)]
    pub single: f32,
    #[col(min = 1e3, max = 1.5e3)]
    pub thousand: i64,
    #[col(min = -170141183460469231731687303715884105728)]
    pub huge: i128,
    #[col(max = 340282366920938463463374607431768211455)]
    pub unsigned: u128,
    #[col(min = 1)]
    pub maybe: Option<i32>,
    #[col(min = 5, max = 5)]
    pub five: u8,
}

fn bounds() -> Bounds {
    Bounds {
        id: 1,
        small: 0,
        ratio: 1.0,
        single: 1.0,
        thousand: 1000,
        huge: 0,
        unsigned: 0,
        maybe: None,
        five: 5,
    }
}

/// The float just below `x`, and just above it.
fn around(x: f64) -> (f64, f64) {
    (
        f64::from_bits(x.to_bits() - 1),
        f64::from_bits(x.to_bits() + 1),
    )
}

// covers: R-0176, R-0292
#[test]
fn min_and_max_hold_at_their_bounds_for_every_number() {
    assert!(broken(&bounds()).is_empty());
    let small = |small| Bounds { small, ..bounds() };
    assert!(broken(&small(-128)).is_empty());
    assert!(broken(&small(127)).is_empty());
    assert_eq!(broken(&small(-129)), [("small", "min")]);
    assert_eq!(broken(&small(128)), [("small", "max")]);

    let ratio = |ratio| Bounds { ratio, ..bounds() };
    assert!(broken(&ratio(0.5)).is_empty());
    assert!(broken(&ratio(2.5)).is_empty());
    let (below, _) = around(0.5);
    let (_, above) = around(2.5);
    assert_eq!(broken(&ratio(below)), [("ratio", "min")]);
    assert_eq!(broken(&ratio(above)), [("ratio", "max")]);
    // NaN is neither at least 0.5 nor at most 2.5.
    assert_eq!(
        broken(&ratio(f64::NAN)),
        [("ratio", "min"), ("ratio", "max")]
    );
    assert_eq!(broken(&ratio(f64::INFINITY)), [("ratio", "max")]);

    // An f32 bound is the literal as f32 reads it, as `real` reads it.
    let single = |single| Bounds { single, ..bounds() };
    assert!(broken(&single(0.1)).is_empty());
    let below = f32::from_bits(0.1f32.to_bits() - 1);
    assert_eq!(broken(&single(below)), [("single", "min")]);

    // An exponent is written out: 1e3 is 1000, 1.5e3 is 1500.
    let thousand = |thousand| Bounds {
        thousand,
        ..bounds()
    };
    assert!(broken(&thousand(1500)).is_empty());
    assert_eq!(broken(&thousand(999)), [("thousand", "min")]);
    assert_eq!(broken(&thousand(1501)), [("thousand", "max")]);

    // The widest bounds a type holds.
    assert!(
        broken(&Bounds {
            huge: i128::MIN,
            ..bounds()
        })
        .is_empty()
    );
    assert!(
        broken(&Bounds {
            unsigned: u128::MAX,
            ..bounds()
        })
        .is_empty()
    );

    // None leaves the column NULL, so there's nothing to check; a value
    // inside is checked.
    let maybe = |maybe| Bounds { maybe, ..bounds() };
    assert!(broken(&maybe(Some(1))).is_empty());
    assert_eq!(broken(&maybe(Some(0))), [("maybe", "min")]);

    // min = max: exactly one value.
    let five = |five| Bounds { five, ..bounds() };
    assert_eq!(broken(&five(4)), [("five", "min")]);
    assert_eq!(broken(&five(6)), [("five", "max")]);
}

/// `len` on text and lists, each range form.
#[model(table = "lens", no_default)]
pub struct Lens {
    #[col(pk)]
    pub id: i64,
    #[col(len = "..=3")]
    pub tags: Vec<String>,
    #[col(len = "2..")]
    pub nick: Option<String>,
    #[col(len = "4..5")]
    pub code: String,
    #[col(len = "1..=2")]
    pub bytes: Vec<u8>,
}

fn lens() -> Lens {
    Lens {
        id: 1,
        tags: Vec::new(),
        nick: None,
        code: "abcd".into(),
        bytes: vec![1],
    }
}

// covers: R-0176, R-0292
#[test]
fn len_counts_characters_and_elements_at_its_bounds() {
    assert!(broken(&lens()).is_empty());
    let tags = |n: usize| Lens {
        tags: vec![String::new(); n],
        ..lens()
    };
    assert!(broken(&tags(3)).is_empty());
    assert_eq!(broken(&tags(4)), [("tags", "len")]);

    let nick = |s: &str| Lens {
        nick: Some(s.to_owned()),
        ..lens()
    };
    assert!(broken(&nick("ab")).is_empty());
    assert!(broken(&nick(&"x".repeat(10_000))).is_empty());
    assert_eq!(broken(&nick("a")), [("nick", "len")]);
    // One character in four bytes is still one.
    assert_eq!(broken(&nick("😀")), [("nick", "len")]);

    // "4..5" is exactly 4.
    let code = |s: &str| Lens {
        code: s.into(),
        ..lens()
    };
    assert_eq!(broken(&code("abc")), [("code", "len")]);
    assert_eq!(broken(&code("abcde")), [("code", "len")]);
    assert!(broken(&code("ééé😀")).is_empty());

    let bytes = |b: Vec<u8>| Lens { bytes: b, ..lens() };
    assert!(broken(&bytes(vec![1, 2])).is_empty());
    assert_eq!(broken(&bytes(vec![])), [("bytes", "len")]);
    assert_eq!(broken(&bytes(vec![1, 2, 3])), [("bytes", "len")]);

    let mut errors = ValidationErrors::new();
    tags(4).check_rules(&mut errors);
    code("abc").check_rules(&mut errors);
    nick("a").check_rules(&mut errors);
    let messages: Vec<_> = errors.errors().iter().map(|e| e.message.as_ref()).collect();
    assert_eq!(
        messages,
        [
            "length must be at most 3",
            "length must be 4",
            "length must be at least 2"
        ]
    );
}

/// `clean` on several fields, by any path, beside rules.
#[model(table = "people", no_default)]
pub struct People {
    #[col(pk)]
    pub id: i64,
    #[col(clean = "trim", len = "1..")]
    pub name: String,
    #[col(clean = "lower")]
    pub email: Option<String>,
    #[col(clean = "crate::rules_tests::hash_password")]
    pub password: String,
    #[col(clean = "Self::stars", blocking)]
    pub secret: String,
}

impl People {
    fn stars(s: String) -> Result<String> {
        Ok("*".repeat(s.len()))
    }
}

fn people() -> People {
    People {
        id: 1,
        name: "  Ann ".to_owned(),
        email: Some("Ann@Example.org".to_owned()),
        password: "pw".to_owned(),
        secret: "abc".to_owned(),
    }
}

// covers: R-0176, R-0291, R-0292, R-0295
#[test]
fn clean_replaces_each_field_with_what_its_function_returns() {
    const { assert!(<People as Rules>::RULES) };
    const { assert!(<People as Rules>::CLEAN) };
    const { assert!(<People as Rules>::CLEAN_BLOCKING) };
    let mut row = people();
    row.clean().unwrap();
    assert_eq!(row.name, "Ann");
    assert_eq!(row.email.as_deref(), Some("ann@example.org"));
    assert_eq!(row.password, "hashed:2");
    // The blocking one is left to clean_blocking.
    assert_eq!(row.secret, "abc");
    row.clean_blocking().unwrap();
    assert_eq!(row.secret, "***");

    // Rules and clean are separate calls: here the rule sees what clean
    // left.
    let mut row = People {
        name: "   ".to_owned(),
        ..people()
    };
    assert!(broken(&row).is_empty());
    row.clean().unwrap();
    assert_eq!(broken(&row), [("name", "len")]);

    // A failing clean returns its error; its field holds its type's Default,
    // since the function took the value, and later fields aren't cleaned.
    let mut row = People {
        password: String::new(),
        ..people()
    };
    let Err(Error::Validation(errors)) = row.clean() else {
        panic!("clean passed");
    };
    assert_eq!(errors.errors()[0].code, "empty");
    assert_eq!(row.name, "Ann");
    assert_eq!(row.password, "");
}

/// `FieldRules`'s consts for `column`: rules, clean, blocking.
fn field_consts<M, T, C: FieldRules<T>>(_: Column<M, T, C>) -> (bool, bool, bool) {
    (C::RULES, C::CLEAN, C::BLOCKING)
}

/// The codes `value` breaks in `column`'s rules.
fn field_broken<M, T, C: FieldRules<T>>(column: Column<M, T, C>, value: &T) -> Vec<&'static str> {
    let mut errors = ValidationErrors::new();
    check_field(column, value, &mut errors);
    errors.errors().iter().map(|e| e.code).collect()
}

/// Only a column whose `clean` may run where its value is set.
fn clean_now<M, T, C: FieldRules<T> + CleanNow>(column: Column<M, T, C>, value: T) -> Result<T> {
    clean_field(column, value)
}

// covers: R-0291, R-0292, R-0295
#[test]
fn each_columns_rules_and_clean_work_on_their_own() {
    // What an update's .set(), changes.set and a view reach: one column's
    // rules and clean, through its marker in F.
    assert_eq!(field_consts(Account::F.qty), (true, false, false));
    assert_eq!(field_consts(Account::F.password), (false, true, true));
    assert_eq!(field_consts(Account::F.note), (false, false, false));
    assert_eq!(field_consts(Account::F.id), (false, false, false));
    assert_eq!(field_consts(People::F.name), (true, true, false));
    assert_eq!(field_broken(Account::F.qty, &0), ["min"]);
    assert_eq!(field_broken(Account::F.qty, &1), Vec::<&str>::new());
    assert_eq!(field_broken(Account::F.qty, &101), ["max"]);
    assert_eq!(field_broken(Account::F.username, &"ab".to_owned()), ["len"]);
    assert_eq!(
        field_broken(Account::F.kind, &"root".to_owned()),
        ["choices"]
    );
    assert_eq!(
        field_broken(Account::F.note, &"anything".to_owned()),
        Vec::<&str>::new()
    );
    // Each field's checks are what the whole row's check_rules reports.
    let mut row = account();
    row.qty = 0;
    row.kind = "root".to_owned();
    assert_eq!(broken(&row), [("qty", "min"), ("kind", "choices")]);
    // clean through the column, blocking or not; a column without one
    // gives the value back.
    assert_eq!(
        clean_field(People::F.name, "  Ann ".to_owned()).unwrap(),
        "Ann"
    );
    assert_eq!(clean_now(People::F.name, " B ".to_owned()).unwrap(), "B");
    assert_eq!(
        clean_field(People::F.secret, "abc".to_owned()).unwrap(),
        "***"
    );
    assert_eq!(
        clean_field(Account::F.password, "pw".to_owned()).unwrap(),
        "hashed:2"
    );
    assert!(clean_field(Account::F.password, String::new()).is_err());
    assert_eq!(clean_now(Account::F.note, " x ".to_owned()).unwrap(), " x ");
    assert_eq!(
        clean_field(People::F.email, Some("A@B.org".to_owned()))
            .unwrap()
            .as_deref(),
        Some("a@b.org")
    );
}

/// A model with a hand-written `impl Hooks`, as `#[model(hooks)]` gives.
#[model(table = "hooked", no_default)]
pub struct Hooked {
    #[col(pk)]
    pub id: i64,
    #[col(min = 1)]
    pub qty: i32,
}

impl Hooks for Hooked {
    const OVERRIDES: Overrides<Self> = crate::__private::overrides(&[]);
}

/// Generic code over `Hooks`, as step 24's writes are.
fn rules_of<M: Hooks>(row: &M) -> Result<()> {
    check_rules(row)
}

// covers: R-0291
#[test]
fn generic_code_reaches_the_rules_through_hooks() {
    assert!(rules_of(&Hooked { id: 1, qty: 1 }).is_ok());
    let Err(Error::Validation(errors)) = rules_of(&Hooked { id: 1, qty: 0 }) else {
        panic!("qty = 0 breaks min = 1");
    };
    assert_eq!(errors.errors()[0].code, "min");
}

/// No rules on any field.
#[model(table = "plain", no_default)]
pub struct Plain {
    #[col(pk)]
    pub id: i64,
    pub name: String,
}

// covers: R-0176, R-0292
#[test]
fn rules_read_through_each_wrapper_and_text_type() {
    use crate::__private::{RuleLen, RuleText, Ruled};
    // OrDefault::Default and None leave the column to the database or
    // NULL: nothing to check.
    assert_eq!(Ruled::ruled(&OrDefault::<i32>::Default), None);
    assert_eq!(Ruled::ruled(&OrDefault::Set(3i32)), Some(&3));
    assert_eq!(Ruled::ruled(&None::<i32>), None);
    assert_eq!(Ruled::ruled(&Some(OrDefault::Set(4u8))), Some(&4));
    assert_eq!(Ruled::ruled(&&5i64), Some(&5));
    // Each text type is read as str, each list as a slice.
    let boxed: Box<str> = "éé".into();
    let cow: Cow<'_, str> = Cow::Borrowed("abc");
    for (text, n) in [
        (Ruled::ruled(&boxed).unwrap(), 2),
        (Ruled::ruled(&cow).unwrap(), 3),
        (Ruled::ruled(&"x".to_owned()).unwrap(), 1),
        (Ruled::ruled("😀😀").unwrap(), 2),
    ] {
        assert!(text.len_in(n, n), "{text}");
        assert!(!text.len_in(n + 1, usize::MAX), "{text}");
        assert!(!text.len_in(0, n - 1), "{text}");
        assert_eq!(text.rule_text(), text);
    }
    let list = vec![1u8, 2, 3];
    assert!(Ruled::ruled(&list).unwrap().len_in(3, 3));
    assert!(Ruled::ruled(&list[..]).unwrap().len_in(0, 3));
    assert!(!Ruled::ruled(&list).unwrap().len_in(4, 9));
    assert_eq!(<str as RuleLen>::SQL, "char_length");
    assert_eq!(<[u8] as RuleLen>::SQL, "cardinality");
}

// covers: R-0295
#[test]
fn a_model_without_rules_has_only_the_empty_defaults() {
    const { assert!(!<Plain as Rules>::RULES) };
    const { assert!(!<Plain as Rules>::CLEAN) };
    const { assert!(!<Plain as Rules>::CLEAN_BLOCKING) };
    let mut row = Plain {
        id: 1,
        name: String::new(),
    };
    assert!(broken(&row).is_empty());
    assert!(check_rules(&row).is_ok());
    row.clean().unwrap();
    row.clean_blocking().unwrap();
}

/// `db_check` on each rule, beside fields without it.
#[model(table = "checked", no_default)]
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
    #[col(sql = "double precision", min = 0.5, max = 1e10, db_check)]
    pub wide: f32,
    #[col(min = 1)]
    pub unchecked: i32,
}

/// `db_check` on each other column family it writes a CHECK for (S9-3):
/// `varchar(n)` and `citext` text, `smallint`, `numeric`, and `varchar`
/// with `choices`.
#[model(table = "families", no_default)]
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

/// Literal defaults the rules take (S9-10), as in `tests/tests/rules.rs`.
#[model(table = "defaulted")]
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

// covers: R-0302
#[test]
fn the_defaults_test_pins_the_checks_the_macro_writes() {
    // `tests/tests/rules.rs` writes these into its table by hand.
    let meta = Defaulted::__MORM_META;
    let def = |column| rules_check(&meta, column);
    assert_eq!(
        def("bare_int"),
        Some("CHECK (\"bare_int\" >= '1' AND \"bare_int\" <= '9')")
    );
    assert_eq!(
        def("top"),
        Some("CHECK (\"top\" >= '0' AND \"top\" <> 'NaN')")
    );
    assert_eq!(
        def("list"),
        Some("CHECK (cardinality(\"list\") >= 1 AND cardinality(\"list\") <= 2)")
    );
    assert_eq!(def("bytes"), Some("CHECK (octet_length(\"bytes\") <= 2)"));
    assert_eq!(
        def("num_text"),
        Some("CHECK (char_length(\"num_text\") = 3)")
    );
    assert_eq!(
        def("flag_text"),
        Some("CHECK (\"flag_text\" IN ('true', 'false'))")
    );
    assert_eq!(
        def("cast_list"),
        Some("CHECK (cardinality(\"cast_list\") <= 3)")
    );
    assert_eq!(
        def("cast_int"),
        Some("CHECK (\"cast_int\" >= '0' AND \"cast_int\" <= '9')")
    );
    assert_eq!(def("cut"), Some("CHECK (\"cut\" IN ('abc', 'xyz'))"));
}

/// The rules CHECK on `column`, if there is one.
fn rules_check(meta: &ModelMeta, column: &str) -> Option<&'static str> {
    let name = format!("__CHK_{}_{column}_rules__", meta.table);
    meta.constraints.iter().find(|c| c.name == name).map(|c| {
        assert_eq!(c.kind, ConstraintKind::Check);
        c.definition
    })
}

// covers: R-0302, R-0176
#[test]
fn db_check_writes_each_rule_as_a_check() {
    let meta = Checked::__MORM_META;
    let def = |column| rules_check(&meta, column);
    assert_eq!(
        def("qty"),
        Some("CHECK (\"qty\" >= '1' AND \"qty\" <= '100')")
    );
    assert_eq!(
        def("username"),
        Some("CHECK (char_length(\"username\") >= 3 AND char_length(\"username\") <= 65)")
    );
    assert_eq!(
        def("kind"),
        Some("CHECK (\"kind\" IN ('admin', 'user', 'o''brien'))")
    );
    assert_eq!(def("tags"), Some("CHECK (cardinality(\"tags\") <= 3)"));
    assert_eq!(
        def("bytes"),
        Some("CHECK (octet_length(\"bytes\") >= 1 AND octet_length(\"bytes\") <= 2)")
    );
    assert_eq!(
        def("code"),
        Some("CHECK (char_length(\"code\") = 4 AND \"code\" IN ('abcd', 'wxyz'))")
    );
    assert_eq!(
        def("ratio"),
        Some("CHECK (\"ratio\" >= '0.1' AND \"ratio\" <= '2.5')")
    );
    assert_eq!(def("delta"), Some("CHECK (\"delta\" >= '-5')"));
    // A float's min alone also refuses NaN, which Postgres orders above every
    // number, as the app refuses it.
    assert_eq!(
        def("floor"),
        Some("CHECK (\"floor\" >= '0.5' AND \"floor\" <> 'NaN')")
    );
    // An f32 on double precision, with bounds both read alike.
    assert_eq!(
        def("wide"),
        Some("CHECK (\"wide\" >= '0.5' AND \"wide\" <= '10000000000')")
    );
    // Without db_check, a rule is the app's only.
    assert_eq!(def("unchecked"), None);
    // The other column families a CHECK is written for, each with an
    // explicit `sql` (S9-3); `tests/tests/rules.rs` runs these too.
    let meta = Families::__MORM_META;
    let family = |column| rules_check(&meta, column);
    assert_eq!(
        family("short"),
        Some("CHECK (char_length(\"short\") >= 2 AND char_length(\"short\") <= 4)")
    );
    assert_eq!(
        family("name"),
        Some("CHECK (char_length(\"name\") >= 2 AND char_length(\"name\") <= 3)")
    );
    assert_eq!(
        family("small"),
        Some("CHECK (\"small\" >= '-3' AND \"small\" <= '3')")
    );
    assert_eq!(
        family("big"),
        Some("CHECK (\"big\" >= '10' AND \"big\" <= '20')")
    );
    assert_eq!(family("state"), Some("CHECK (\"state\" IN ('on', 'off'))"));
    let meta = Checked::__MORM_META;
    let rules = meta
        .constraints
        .iter()
        .filter(|c| c.name.ends_with("_rules__"))
        .count();
    assert_eq!(rules, 10);
    // R-0292's example has no db_check, so no rules CHECK.
    assert!(
        Account::__MORM_META
            .constraints
            .iter()
            .all(|c| !c.name.ends_with("_rules__"))
    );
}
