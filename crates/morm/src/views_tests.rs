//! Step 07: views, input, patch and secret, as `#[model]` writes them.
//! Reading views from Postgres, and the end-to-end check, are in
//! `tests/tests/views.rs`; what must not compile is in `tests/ui/fail`.

use serde_json::json;

use crate::{Column, HasPk, Model, Patch, Timestamp, WriteOnly, model};

pub(crate) mod auth {
    use crate::{Timestamp, model};

    /// A user, with every column, private to this module.
    #[model(table = "users", base = "common")]
    #[view(pub User,
           read_hide  = "password, expires, is_super_user",
           write_hide = "is_super_user, expires")]
    #[view(pub UserOut, fields = "id, name, email")]
    #[view(pub UserIn, input = "name, email, password")]
    #[view(pub UserPatch, patch = "name, email, bio, password")]
    #[view(pub(crate) UserAll)]
    pub(in crate::views_tests) struct UserAdmin {
        /// The user's name.
        pub name: String,
        pub email: String,
        #[col(secret)]
        pub password: String,
        pub bio: Option<String>,
        #[col(default = "false")]
        pub is_admin: bool,
        #[col(default = "false")]
        pub is_super_user: bool,
        pub expires: Option<Timestamp>,
    }
}

use auth::{User, UserAdmin, UserAll, UserIn, UserOut, UserPatch};

fn admin() -> UserAdmin {
    UserAdmin {
        name: "Ann".into(),
        email: "ann@example.org".into(),
        password: "hash".into(),
        bio: None,
        is_admin: true,
        ..UserAdmin::new("x".into(), "y".into(), "z".into())
    }
}

/// Column names of a view's `F`, so a test reads which columns it holds.
fn name<M, T, C>(c: Column<M, T, C>) -> &'static str {
    c.name()
}

// covers: R-0226, R-0228
#[test]
fn each_view_is_its_own_struct_with_its_own_f_select_and_decoder() {
    // Same table, its own columns.
    assert_eq!(<User as Model>::TABLE, <UserAdmin as Model>::TABLE);
    assert_eq!(<UserOut as Model>::TABLE, "\"users\"");
    assert_eq!(UserOut::SELECT, "\"id\", \"name\", \"email\"");
    assert_eq!(<UserOut as Model>::SELECT, UserOut::SELECT);
    // The hide view reads every column but the hidden ones.
    assert_eq!(
        User::SELECT,
        "\"id\", \"created_at\", \"updated_at\", \"name\", \"email\", \"bio\", \"is_admin\""
    );
    // Columns are typed by the view, not the model (proof 1).
    let _: Column<UserOut, String, _> = UserOut::F.name;
    assert_eq!(name(UserOut::F.email), "email");
    assert_eq!(name(User::F.is_admin), "is_admin");
    // Same primary key as the model, so reads by key work on a view.
    fn pk<M: HasPk>() {}
    pk::<User>();
    pk::<UserOut>();
    let _: <User as Model>::Pk = 1_i64;
}

// covers: R-0229, R-0230, R-0753
#[test]
fn hidden_fields_are_absent_and_a_write_only_one_is_set_but_never_shown() {
    let u = User::from(admin());
    // `password` is write-only: it holds what to write, with no reader.
    assert_eq!(u.password.for_write().map(String::as_str), Some("hash"));
    let json = serde_json::to_value(&u).unwrap();
    let keys: Vec<&str> = json
        .as_object()
        .unwrap()
        .keys()
        .map(|k| k.as_str())
        .collect();
    assert_eq!(
        keys,
        [
            "bio",
            "created_at",
            "email",
            "id",
            "is_admin",
            "name",
            "updated_at"
        ]
    );
    assert!(!format!("{u:?}").contains("hash"));
    assert!(format!("{u:?}").contains("password: ***"));
    // `expires` and `is_super_user` are absent; writing one is
    // tests/ui/fail/view_hidden_fields.rs.
    let _: User = User {
        id: 1,
        created_at: Timestamp::default(),
        updated_at: Timestamp::default(),
        name: "a".into(),
        email: "b".into(),
        password: WriteOnly::new("c".into()),
        bio: None,
        is_admin: false,
    };
}

// covers: R-0233
#[test]
fn a_model_narrows_into_each_view() {
    let out = UserOut::from(admin());
    assert_eq!(
        (out.name.as_str(), out.email.as_str()),
        ("Ann", "ann@example.org")
    );
    let patch = UserPatch::from(admin());
    assert_eq!(patch.name, Patch::Set("Ann".to_owned()));
    assert_eq!(patch.bio, Patch::Set(None));
    assert!(matches!(patch.password, Patch::Set(_)));
    let all = UserAll::from(admin());
    assert_eq!(all.password, "hash");
}

// covers: R-0240, R-0238
#[test]
fn fields_is_an_allow_list_for_reads() {
    let json = serde_json::to_value(UserOut::from(admin())).unwrap();
    assert_eq!(
        json,
        json!({"id": 0, "name": "Ann", "email": "ann@example.org"})
    );
}

// covers: R-0241, R-0242, R-0244, R-0754, T-0068
#[test]
fn input_takes_only_its_fields_and_refuses_any_other() {
    let body = r#"{"name": "Ann", "email": "a@b.c", "password": "pw"}"#;
    let input: UserIn = serde_json::from_str(body).unwrap();
    assert_eq!(input.name, "Ann");
    assert_eq!(input.password.for_write().map(String::as_str), Some("pw"));
    // The secret is write-only here: never printed or sent back.
    assert!(!format!("{input:?}").contains("pw"));
    assert_eq!(
        serde_json::to_value(&input).unwrap(),
        json!({"name": "Ann", "email": "a@b.c"})
    );
    // A client sending is_admin gets a clear error.
    let body = r#"{"name": "Ann", "email": "a@b.c", "password": "pw", "is_admin": true}"#;
    let e = serde_json::from_str::<UserIn>(body)
        .unwrap_err()
        .to_string();
    assert!(
        e.starts_with("unknown field `is_admin`, expected one of `name`, `email`, `password`"),
        "{e}"
    );
    // Missing, repeated, wrong shape.
    let e = serde_json::from_str::<UserIn>(r#"{"name": "Ann", "email": "a"}"#)
        .unwrap_err()
        .to_string();
    assert!(e.starts_with("missing field `password`"), "{e}");
    let e = serde_json::from_str::<UserIn>(r#"{"name": "A", "name": "B"}"#)
        .unwrap_err()
        .to_string();
    assert!(e.starts_with("duplicate field `name`"), "{e}");
    let e = serde_json::from_str::<UserIn>("[1]")
        .unwrap_err()
        .to_string();
    assert!(
        e.starts_with("invalid type: sequence, expected struct UserIn"),
        "{e}"
    );
}

// covers: R-0247, R-0249, R-0250, R-0251
#[test]
fn a_patch_keeps_missing_null_and_a_value_apart() {
    // Missing: not touched.
    let p: UserPatch = serde_json::from_str("{}").unwrap();
    assert_eq!(
        (p.name, p.email, p.bio),
        (Patch::Missing, Patch::Missing, Patch::Missing)
    );
    assert!(matches!(p.password, Patch::Missing));
    // A value: Set(v) on a NOT NULL column, Set(Some(v)) on a nullable one.
    let p: UserPatch =
        serde_json::from_str(r#"{"name": "Bo", "bio": "hi", "password": "pw"}"#).unwrap();
    assert_eq!(p.name, Patch::Set("Bo".to_owned()));
    assert_eq!(p.bio, Patch::Set(Some("hi".to_owned())));
    match &p.password {
        Patch::Set(w) => assert_eq!(w.for_write().map(String::as_str), Some("pw")),
        Patch::Missing => panic!("password was sent"),
    }
    // null: Set(None) on a nullable column, refused on a NOT NULL one.
    let p: UserPatch = serde_json::from_str(r#"{"bio": null}"#).unwrap();
    assert_eq!(p.bio, Patch::Set(None));
    let e = serde_json::from_str::<UserPatch>(r#"{"name": null}"#)
        .unwrap_err()
        .to_string();
    assert!(
        e.starts_with("invalid type: null, expected a string"),
        "{e}"
    );
    // Unknown fields are refused here too.
    let e = serde_json::from_str::<UserPatch>(r#"{"is_admin": true}"#)
        .unwrap_err()
        .to_string();
    assert!(e.starts_with("unknown field `is_admin`"), "{e}");
    // Only what was sent is serialized, and never the secret; Debug shows
    // whether it was sent, not its value.
    let p: UserPatch = serde_json::from_str(r#"{"bio": null, "password": "pw"}"#).unwrap();
    assert_eq!(serde_json::to_value(&p).unwrap(), json!({"bio": null}));
    let debug = format!("{p:?}");
    assert!(
        debug.contains("password: Set(***)") && !debug.contains("pw"),
        "{debug}"
    );
}

// covers: R-0258, R-0260, R-0261, R-0175, R-0758
#[test]
fn a_secret_is_readable_but_never_printed_or_serialized() {
    let a = admin();
    // Code can still read it, as a login must.
    assert_eq!(a.password, "hash");
    let debug = format!("{a:?}");
    assert!(
        debug.contains("password: ***") && !debug.contains("hash"),
        "{debug}"
    );
    let json = serde_json::to_value(&a).unwrap();
    assert!(json.get("password").is_none(), "{json}");
    assert_eq!(json["name"], "Ann");
    // A view that keeps the field reads it too, and still never shows it.
    let all = UserAll::from(admin());
    assert_eq!(all.password, "hash");
    assert!(!format!("{all:?}").contains("hash"));
    assert!(
        serde_json::to_value(&all)
            .unwrap()
            .get("password")
            .is_none()
    );
}

/// A model with no views: the secret is protected all the same (R-0258).
#[model(table = "tokens", deserialize)]
pub struct Token {
    #[col(pk)]
    pub id: i64,
    #[col(secret)]
    pub token: String,
    pub note: Option<String>,
    #[col(deprecated)]
    pub old: Option<String>,
}

// covers: R-0157, R-0245, R-0258
#[test]
fn deserialize_opts_a_full_model_in_for_trusted_data() {
    let t: Token = serde_json::from_str(r#"{"id": 1, "token": "t0k"}"#).unwrap();
    assert_eq!((t.id, t.token.as_str(), &t.note), (1, "t0k", &None));
    assert_eq!(format!("{t:?}").matches("***").count(), 1);
    let e = serde_json::from_str::<Token>(r#"{"id": 1, "token": "t", "old": "x"}"#)
        .unwrap_err()
        .to_string();
    assert!(e.starts_with("unknown field `old`"), "{e}");
}

/// morm's own types in a request body: an input view's fields parse as the
/// model's `Serialize` writes them.
#[model(table = "events")]
#[view(pub EventIn, input = "at, span, amount")]
pub struct Event {
    #[col(pk)]
    pub id: i64,
    pub at: Timestamp,
    pub span: Option<crate::Range<i64>>,
    #[col(sql = "numeric(1000, 2)")]
    pub amount: crate::Numeric,
}

// covers: R-0241
#[test]
fn morms_own_types_parse_as_they_serialize() {
    for micros in [
        0,
        1_777_636_800_250_000,
        -1,
        -62_167_219_200_000_000, // 0000-01-01
        -62_198_755_200_000_001, // in year -1
        253_402_300_800_000_000, // 10000-01-01
        1_777_636_800_123_456,
    ] {
        let t = Timestamp::from_unix_micros(micros);
        let text = serde_json::to_string(&t).unwrap();
        let back: Timestamp = serde_json::from_str(&text).unwrap();
        assert_eq!(back, t, "{text}");
    }
    let at = |s: &str| serde_json::from_value::<Timestamp>(json!(s));
    assert_eq!(
        at("2026-05-01T14:00:00+02:00").unwrap(),
        at("2026-05-01T12:00:00Z").unwrap()
    );
    assert_eq!(
        at("2026-05-01t12:00:00.250000000z").unwrap(),
        at("2026-05-01T12:00:00.25Z").unwrap()
    );
    // Past the microsecond is refused, never rounded; so is a bad date.
    for bad in [
        "2026-05-01T12:00:00.0000001Z",
        "2026-02-30T12:00:00Z",
        "2026-05-01T12:00:00",
        "2026-05-01",
        "26-05-01T12:00:00Z",
        "2026-05-01T24:00:00Z",
    ] {
        assert!(at(bad).is_err(), "{bad}");
    }

    let body = json!({
        "at": "2026-05-01T12:00:00Z",
        "span": {"lower": 1, "upper": null, "lower_inclusive": true, "upper_inclusive": false},
        "amount": "-12.50",
    });
    let e: EventIn = serde_json::from_value(body).unwrap();
    assert_eq!(
        e.span,
        Some(crate::Range::Bounds {
            lower: std::ops::Bound::Included(1),
            upper: std::ops::Bound::Unbounded,
        })
    );
    assert_eq!(e.amount.to_string(), "-12.50");
    // The input view round-trips, and the model writes what it reads.
    let back: EventIn = serde_json::from_value(serde_json::to_value(&e).unwrap()).unwrap();
    assert_eq!((back.at, back.span), (e.at, e.span));
    let full = serde_json::to_value(Event::from_parts(e)).unwrap();
    assert_eq!(full["amount"], "-12.50");
    let empty: crate::Range<i64> = serde_json::from_value(json!("empty")).unwrap();
    assert_eq!(empty, crate::Range::Empty);
    assert!(serde_json::from_value::<crate::Range<i64>>(json!({"lower": 1})).is_err());
    assert!(serde_json::from_value::<crate::Numeric>(json!(1.5)).is_err());
    assert_eq!(
        serde_json::from_value::<crate::Numeric>(json!(7))
            .unwrap()
            .to_string(),
        "7"
    );
}

impl Event {
    fn from_parts(e: EventIn) -> Event {
        Event {
            id: 1,
            at: e.at,
            span: e.span,
            amount: e.amount,
        }
    }
}

/// Secrets of several types, in an `input` view, a `patch` view and a
/// model with `deserialize`.
#[model(table = "logins", deserialize, no_default)]
#[view(pub LoginIn, input = "password, pin, since, window")]
#[view(pub LoginPatch, patch = "password, pin, since, window")]
pub struct Login {
    #[col(pk)]
    pub id: i64,
    #[col(secret)]
    pub password: String,
    #[col(secret)]
    pub pin: i32,
    #[col(secret)]
    pub since: Timestamp,
    #[col(secret)]
    pub window: crate::Range<i64>,
}

// covers: R-0175, R-0244, R-0758, R-0157
#[test]
fn a_secret_sent_in_the_wrong_shape_is_named_but_never_echoed() {
    let good = json!({
        "password": "pw",
        "pin": 1,
        "since": "2026-05-01T12:00:00Z",
        "window": "empty",
    });
    // Each wrong shape, with a value that must not come back.
    let wrong: &[(&str, serde_json::Value, &str)] = &[
        ("password", json!(12345678), "12345678"),
        ("password", json!(true), "true"),
        ("password", json!(["hunter2"]), "hunter2"),
        ("password", json!({"hunter2": 1}), "hunter2"),
        ("password", json!(1.5), "1.5"),
        ("pin", json!("hunter2"), "hunter2"),
        ("pin", json!(99999999999_i64), "99999999999"),
        ("pin", json!(-99999999999_i64), "99999999999"),
        ("pin", json!(1.5), "1.5"),
        ("pin", json!(null), "null"),
        ("since", json!("hunter2"), "hunter2"),
        ("since", json!(4242), "4242"),
        ("window", json!("hunter2"), "hunter2"),
        ("window", json!({"lower": 4242}), "4242"),
        ("window", json!(4242), "4242"),
    ];
    for (field, value, shown) in wrong {
        let mut body = good.clone();
        body[*field] = value.clone();
        let text = body.to_string();
        let mut model_body = body.clone();
        model_body["id"] = json!(1);
        let model_text = model_body.to_string();
        let errors = [
            serde_json::from_str::<LoginIn>(&text).map(|_| ()),
            serde_json::from_str::<LoginPatch>(&text).map(|_| ()),
            serde_json::from_str::<Login>(&model_text).map(|_| ()),
        ];
        for e in errors {
            let e = e.expect_err(&text).to_string();
            assert!(
                e.starts_with(&format!(
                    "invalid value for the secret field `{field}`: its value isn't shown"
                )),
                "{text}: {e}"
            );
            assert!(!e.contains(shown), "{text}: {e}");
        }
    }
    // The right shapes parse.
    let i: LoginIn = serde_json::from_value(good.clone()).unwrap();
    assert_eq!(i.pin.for_write(), Some(&1));
    let p: LoginPatch = serde_json::from_value(json!({"pin": 2})).unwrap();
    assert!(matches!(p.pin, Patch::Set(_)) && matches!(p.password, Patch::Missing));
    let mut model_body = good;
    model_body["id"] = json!(1);
    let m: Login = serde_json::from_value(model_body).unwrap();
    assert_eq!((m.pin, m.window), (1, crate::Range::Empty));
}

// covers: R-0241
#[test]
fn a_timestamp_with_a_multi_byte_character_is_an_error_never_a_panic() {
    let at = |s: &str| serde_json::from_value::<Timestamp>(json!(s));
    // The review's input: byte 14 after the year starts a two-byte `é`.
    assert!(at("2026-05-01T12:00:0\u{e9}Z").is_err());
    // A multi-byte character at each byte of a valid timestamp, and in
    // place of each character.
    let valid = "2026-05-01T12:00:00.250000+02:00";
    assert!(at(valid).is_ok());
    for odd in ['\u{e9}', '\u{65e5}', '\u{1f600}'] {
        for i in 0..=valid.len() {
            let mut s = valid.to_owned();
            s.insert(i, odd);
            assert!(at(&s).is_err(), "{s}");
            if i < valid.len() {
                let mut s = valid.to_owned();
                s.replace_range(i..=i, &odd.to_string());
                assert!(at(&s).is_err(), "{s}");
            }
        }
    }
    // A fuzz-style sweep: every string of up to 4 characters from a small
    // alphabet, and 200 000 pseudo-random ones of up to 40, near a valid
    // timestamp, each an error or a timestamp, never a panic.
    let alphabet: Vec<char> = "0129-:T.Z+ \u{e9}\u{65e5}\u{1f600}".chars().collect();
    let mut short = vec![String::new()];
    for _ in 0..4 {
        let next: Vec<String> = short
            .iter()
            .flat_map(|s| alphabet.iter().map(move |c| format!("{s}{c}")))
            .collect();
        for s in &next {
            let _ = at(s);
        }
        short = next;
    }
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut rand = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let base: Vec<char> = valid.chars().collect();
    for _ in 0..200_000 {
        let len = (rand() % 41) as usize;
        let s: String = (0..len)
            .map(|i| {
                if rand() % 4 == 0 {
                    alphabet[(rand() % alphabet.len() as u64) as usize]
                } else {
                    base.get(i).copied().unwrap_or('0')
                }
            })
            .collect();
        let _ = at(&s);
    }
}

/// A `not_null` `Option` field, filled by its default on insert, in an
/// `input` and a `patch` view.
#[model(table = "stock")]
#[view(pub StockIn, input = "n, note")]
#[view(pub StockPatch, patch = "n, note, code")]
pub struct Stock {
    #[col(pk)]
    pub id: i64,
    #[col(not_null, default = "0")]
    pub n: Option<i32>,
    pub note: Option<String>,
    #[col(not_null, default = "'x'", secret)]
    pub code: Option<String>,
}

// covers: R-0251, R-0248, R-0247
#[test]
fn a_not_null_option_is_a_plain_patch_so_null_is_refused() {
    // The field's type is Patch<i32>, not Patch<Option<i32>>.
    let p: StockPatch = serde_json::from_str(r#"{"n": 5}"#).unwrap();
    let n: Patch<i32> = p.n;
    assert_eq!(n, Patch::Set(5));
    let missing: StockPatch = serde_json::from_str("{}").unwrap();
    assert_eq!(missing.n, Patch::Missing);
    assert!(matches!(missing.code, Patch::Missing));
    let e = serde_json::from_str::<StockPatch>(r#"{"n": null}"#)
        .unwrap_err()
        .to_string();
    assert!(e.starts_with("invalid type: null, expected i32"), "{e}");
    // A secret one is refused too, without the value.
    let e = serde_json::from_str::<StockPatch>(r#"{"code": null}"#)
        .unwrap_err()
        .to_string();
    assert!(
        e.starts_with("invalid value for the secret field `code`"),
        "{e}"
    );
    let p: StockPatch = serde_json::from_str(r#"{"code": "c"}"#).unwrap();
    let code: Patch<WriteOnly<String>> = p.code;
    assert!(matches!(code, Patch::Set(w) if w.for_write().map(String::as_str) == Some("c")));
    // A nullable column next to it still takes null.
    let p: StockPatch = serde_json::from_str(r#"{"note": null}"#).unwrap();
    assert_eq!(p.note, Patch::Set(None));
    // From the model: None is the default, not yet written, so Missing.
    let stock = |n, code: Option<&str>| Stock {
        id: 1,
        n,
        note: None,
        code: code.map(str::to_owned),
    };
    let p = StockPatch::from(stock(None, None));
    assert_eq!(p.n, Patch::Missing);
    assert!(matches!(p.code, Patch::Missing));
    let p = StockPatch::from(stock(Some(3), Some("c")));
    assert_eq!(p.n, Patch::Set(3));
    assert!(matches!(p.code, Patch::Set(_)));
    assert_eq!(
        serde_json::to_value(&p).unwrap(),
        json!({"n": 3, "note": null})
    );
    // An input view keeps Option<T>: missing or null is the default.
    let i: StockIn = serde_json::from_str("{}").unwrap();
    let n: Option<i32> = i.n;
    assert_eq!(n, None);
    let i: StockIn = serde_json::from_str(r#"{"n": null, "note": null}"#).unwrap();
    assert_eq!(i.n, None);
    let i: StockIn = serde_json::from_str(r#"{"n": 7}"#).unwrap();
    assert_eq!(i.n, Some(7));
}

#[cfg(feature = "decimal")]
use crate::{Decimal, Range};

/// A set of columns holding `Decimal`s, flattened into [`Amount`]: its
/// fields take the strict path too, at a set's depth.
#[cfg(feature = "decimal")]
#[crate::columns]
pub struct Money {
    #[col(sql = "numeric(28, 2)")]
    pub amount: Decimal,
    #[col(sql = "numeric(28, 2)", not_null, default = "0")]
    pub fee: Option<Decimal>,
    pub bands: Vec<Option<Range<Decimal>>>,
}

/// Every shape a `numeric` and a `numrange` column take, six each, and a
/// set holding them, in an `input` view, a `patch` view and a model with
/// `deserialize` (S7-4, S7-11).
#[cfg(feature = "decimal")]
#[model(table = "amounts", deserialize, no_default)]
#[view(pub AmountIn,
       input = "d, od, vd, vod, ovd, ovod, r, or_, vr, vor, ovr, ovor, money")]
#[view(pub AmountPatch,
       patch = "d, od, vd, vod, ovd, ovod, r, or_, vr, vor, ovr, ovor, money")]
pub struct Amount {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "numeric(28, 2)")]
    pub d: crate::Decimal,
    #[col(sql = "numeric(28, 2)")]
    pub od: Option<crate::Decimal>,
    #[col(sql = "numeric(28, 2)[]")]
    pub vd: Vec<crate::Decimal>,
    #[col(sql = "numeric(28, 2)[]")]
    pub vod: Vec<Option<crate::Decimal>>,
    #[col(sql = "numeric(28, 2)[]")]
    pub ovd: Option<Vec<crate::Decimal>>,
    #[col(sql = "numeric(28, 2)[]")]
    pub ovod: Option<Vec<Option<crate::Decimal>>>,
    pub r: crate::Range<crate::Decimal>,
    pub or_: Option<crate::Range<crate::Decimal>>,
    pub vr: Vec<crate::Range<crate::Decimal>>,
    pub vor: Vec<Option<crate::Range<crate::Decimal>>>,
    pub ovr: Option<Vec<crate::Range<crate::Decimal>>>,
    pub ovor: Option<Vec<Option<crate::Range<crate::Decimal>>>>,
    #[col(flatten)]
    pub money: Money,
}

/// [`Amount`]'s fields, each as a list shape (`[`), a range shape (`r`)
/// or both, around one number; the set's fields are under `money.`.
#[cfg(feature = "decimal")]
const AMOUNT_SHAPES: &[(&str, &str)] = &[
    ("d", ""),
    ("od", ""),
    ("vd", "["),
    ("vod", "["),
    ("ovd", "["),
    ("ovod", "["),
    ("r", "r"),
    ("or_", "r"),
    ("vr", "[r"),
    ("vor", "[r"),
    ("ovr", "[r"),
    ("ovor", "[r"),
    ("money.amount", ""),
    ("money.fee", ""),
    ("money.bands", "[r"),
];

/// A body with `x` in every field of [`AMOUNT_SHAPES`], in each field's
/// shape, as `Serialize` writes it: a range is `[x, ∞)`.
#[cfg(feature = "decimal")]
fn amount_body(x: impl Fn(&str) -> serde_json::Value) -> serde_json::Value {
    let mut b = json!({"id": 1, "money": {}});
    for (path, shape) in AMOUNT_SHAPES {
        let mut v = x(path);
        if shape.contains('r') {
            v = json!({"lower": v, "upper": null, "lower_inclusive": true, "upper_inclusive": false});
        }
        if shape.contains('[') {
            v = json!([v]);
        }
        match path.strip_prefix("money.") {
            Some(f) => b["money"][f] = v,
            None => b[*path] = v,
        }
    }
    b
}

#[cfg(feature = "decimal")]
fn field(v: &serde_json::Value, path: &str) -> serde_json::Value {
    match path.strip_prefix("money.") {
        Some(f) => v["money"][f].clone(),
        None => v[path].clone(),
    }
}

/// Every field of a parsed [`AmountIn`] or [`AmountPatch`] as JSON, so it
/// compares with what was sent.
#[cfg(feature = "decimal")]
macro_rules! amount_fields {
    ($v:expr, $get:ident) => {{
        let v = &$v;
        json!({
            "d": $get(&v.d), "od": $get(&v.od), "vd": $get(&v.vd), "vod": $get(&v.vod),
            "ovd": $get(&v.ovd), "ovod": $get(&v.ovod), "r": $get(&v.r), "or_": $get(&v.or_),
            "vr": $get(&v.vr), "vor": $get(&v.vor), "ovr": $get(&v.ovr), "ovor": $get(&v.ovor),
            "money": $get(&v.money),
        })
    }};
}

#[cfg(feature = "decimal")]
fn set<T: serde::Serialize>(p: &Patch<T>) -> serde_json::Value {
    match p {
        Patch::Set(v) => serde_json::to_value(v).unwrap(),
        Patch::Missing => panic!("missing"),
    }
}

#[cfg(feature = "decimal")]
fn plain<T: serde::Serialize>(v: &T) -> serde_json::Value {
    serde_json::to_value(v).unwrap()
}

#[cfg(feature = "decimal")]
fn without_id(mut v: serde_json::Value) -> serde_json::Value {
    v.as_object_mut().unwrap().remove("id");
    v
}

// covers: R-0241, R-0157
#[cfg(feature = "decimal")]
#[test]
fn a_decimal_takes_a_string_or_an_integer_and_refuses_a_float() {
    // A string is read exactly, and an integer as it is, in every shape.
    for (sent, want) in [
        (json!("12345678901234567.89"), "12345678901234567.89"),
        (json!("-0.10"), "-0.10"),
        (json!(7), "7"),
        (json!(-3), "-3"),
    ] {
        let b = amount_body(|_| sent.clone());
        let read = amount_body(|_| json!(want));
        let m: Amount = serde_json::from_value(b.clone()).unwrap();
        // The model reads back what it writes.
        assert_eq!(serde_json::to_value(&m).unwrap(), read, "{b}");
        let i: AmountIn = serde_json::from_value(without_id(b.clone())).unwrap();
        assert_eq!(amount_fields!(i, plain), without_id(read.clone()), "{b}");
        let p: AmountPatch = serde_json::from_value(without_id(b.clone())).unwrap();
        assert_eq!(amount_fields!(p, set), without_id(read), "{b}");
    }
    // A float is refused in every shape, in every place, even one that
    // would read back unchanged; every other field is sent as a string.
    for (path, _) in AMOUNT_SHAPES {
        for v in [12_345_678_901_234_567.89, 0.1, 1.0, 1e3] {
            let b = amount_body(|p| if p == *path { json!(v) } else { json!("1") });
            assert!(field(&b, path).to_string().contains(&json!(v).to_string()));
            let errors = [
                serde_json::from_value::<Amount>(b.clone()).map(|_| ()),
                serde_json::from_value::<AmountIn>(without_id(b.clone())).map(|_| ()),
                serde_json::from_value::<AmountPatch>(without_id(b.clone())).map(|_| ()),
            ];
            for e in errors {
                let e = e.expect_err(&b.to_string()).to_string();
                assert!(
                    e.starts_with(
                        "a decimal is sent as a string, such as \"12.50\", or an integer"
                    ),
                    "{path}: {b}: {e}"
                );
            }
        }
    }
    // A string past what a Decimal holds is refused, never rounded.
    let b = amount_body(|p| {
        json!(if p == "vor" {
            "1.00000000000000000000000000001"
        } else {
            "1"
        })
    });
    let e = serde_json::from_value::<Amount>(b).unwrap_err().to_string();
    assert!(e.starts_with("invalid value: string"), "{e}");
}

/// Every field type a model takes that holds a `Decimal` is an `ExactShape`,
/// so `Body` parses it strictly; `bypasses_exact` refuses, behind the plain
/// path, any type built from the standard library's, morm's and
/// rust_decimal's types that holds one and isn't (S7-11).
// covers: R-0241, R-0157
#[cfg(feature = "decimal")]
#[test]
fn no_decimal_shape_falls_back_to_rust_decimals_own_deserialize() {
    use crate::__private::{Body, ExactSeed, PlainBody, PlainSeed, bypasses_exact};
    use crate::{Decimal, Range};
    use serde::de::DeserializeSeed;
    fn exact<T>(_: ExactSeed<T>) {}
    exact(Body::<Decimal>::SEED);
    exact(Body::<Option<Decimal>>::SEED);
    exact(Body::<Vec<Decimal>>::SEED);
    exact(Body::<Vec<Option<Decimal>>>::SEED);
    exact(Body::<Option<Vec<Decimal>>>::SEED);
    exact(Body::<Option<Vec<Option<Decimal>>>>::SEED);
    exact(Body::<Range<Decimal>>::SEED);
    exact(Body::<Option<Range<Decimal>>>::SEED);
    exact(Body::<Vec<Range<Decimal>>>::SEED);
    exact(Body::<Vec<Option<Range<Decimal>>>>::SEED);
    exact(Body::<Option<Vec<Range<Decimal>>>>::SEED);
    exact(Body::<Option<Vec<Option<Range<Decimal>>>>>::SEED);
    // Any other type takes the plain path, as before.
    fn plain<T>(_: PlainSeed<T>) {}
    plain(Body::<String>::SEED);
    plain(Body::<Option<Vec<i64>>>::SEED);
    plain(Body::<Range<i32>>::SEED);
    plain(Body::<crate::Numeric>::SEED);

    // The guard: a Decimal shape reaching the plain path is refused, never
    // rounded, so a new shape missing from `ExactShape` fails loudly. This
    // also checks the type names it reads still name their crates.
    let float =
        r#"[{"lower": 1.5, "upper": null, "lower_inclusive": true, "upper_inclusive": false}]"#;
    let mut de = serde_json::Deserializer::from_str(float);
    let e = <Body<Vec<Option<Range<Decimal>>>> as PlainBody<_>>::SEED
        .deserialize(&mut de)
        .unwrap_err()
        .to_string();
    assert!(e.starts_with("morm can't parse a `alloc::vec::Vec<"), "{e}");
    assert!(e.contains("this is a morm bug"), "{e}");
    for name in [
        std::any::type_name::<Decimal>(),
        std::any::type_name::<Box<Decimal>>(),
        std::any::type_name::<std::collections::BTreeMap<String, Decimal>>(),
        std::any::type_name::<(i32, Option<Range<Decimal>>)>(),
        std::any::type_name::<[Decimal; 2]>(),
    ] {
        assert!(bypasses_exact(name), "{name}");
    }
    // An application's own type is left to its own `Deserialize`, and a
    // type without a Decimal to its.
    for name in [
        "app::Money<rust_decimal::decimal::Decimal>",
        "alloc::vec::Vec<app::Money<rust_decimal::decimal::Decimal>>",
        std::any::type_name::<Option<Vec<String>>>(),
        std::any::type_name::<crate::Numeric>(),
        std::any::type_name::<serde_json::Value>(),
    ] {
        assert!(!bypasses_exact(name), "{name}");
    }
}
