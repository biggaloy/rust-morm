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
