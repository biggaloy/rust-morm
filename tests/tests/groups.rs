//! Step 08's end-to-end check: an app with global and scoped groups over 64
//! entries builds masks, converts names at run time, and reads a group view's
//! rows from Postgres. The app's `morm::groups!` is in another crate,
//! `morm_tests::groups`, which these models reach with a plain `use`
//! (R-0271). What must not compile, a scoped mask on another model among it,
//! is in `tests/ui/fail/group_*.rs`.

use std::mem::{size_of, size_of_val};

use morm::__private::{ModelGroups, field_open};
use morm::{Bits, GlobalGroups, Mask, MaskBits, Model, model};
use morm_tests::groups::{self as app, G};
use morm_tests::{connect, simple_rows};

/// The plan's example (R-0269): global, scoped, one of each, and `sudo`,
/// with two group views.
#[model(table = "users", base = "common", scoped_groups = "billing, support")]
#[view(pub Moderator, groups = "moderator")]
#[view(pub BillingDesk, groups = "billing, g066")]
pub struct UserAdmin {
    #[col(groups = "admin,moderator")]
    pub subscriptions: Vec<i32>, // global
    #[col(groups = "billing")]
    pub card_token: String, // scoped to this model
    #[col(groups = "staff,support")]
    pub notes: String, // one of each
    #[col(sudo)]
    pub password: String, // sugar for groups = "sudo"
    #[col(groups = "g066")]
    pub archive: Option<String>, // a group past the first word
    pub name: String, // open to everyone
}

/// A whole model in a global group, with one field in its own.
#[model(table = "audit_log", base = "common", groups = "staff")]
pub struct AuditLog {
    pub action: String,
    #[col(groups = "admin")]
    pub detail: String,
}

/// `#[model(sudo)]`, and both kinds on one field.
#[model(table = "secrets", base = "common", sudo, scoped_groups = "keeper")]
pub struct Secret {
    pub value: String,
    #[col(groups = "keeper, admin")]
    pub rotation: String,
}

/// Only scoped groups: no global group named, so `Global` is `()`.
#[model(table = "orders", base = "common", scoped_groups = "billing")]
pub struct Order {
    #[col(groups = "billing")]
    pub total: i64,
    pub note: String,
}

/// No groups at all, in a module with no `G`: it needs none (proof 3).
mod plain {
    use morm::model;

    #[model(table = "plain", base = "common")]
    pub struct Plain {
        pub a: i32,
    }

    /// The same fields with no groups, to compare sizes with.
    #[model(table = "plain_twin", base = "common")]
    pub struct UserTwin {
        pub subscriptions: Vec<i32>,
        pub card_token: String,
        pub notes: String,
        pub password: String,
        pub archive: Option<String>,
        pub name: String,
    }
}
use plain::{Plain, UserTwin};

/// 65 scoped groups: two words of scoped bits.
#[model(
    table = "wide",
    base = "common",
    scoped_groups = "s00, s01, s02, s03, s04, s05, s06, s07, s08, s09, s10, s11, s12, s13, s14, s15, s16, \
                     s17, s18, s19, s20, s21, s22, s23, s24, s25, s26, s27, s28, s29, s30, s31, s32, s33, \
                     s34, s35, s36, s37, s38, s39, s40, s41, s42, s43, s44, s45, s46, s47, s48, s49, s50, \
                     s51, s52, s53, s54, s55, s56, s57, s58, s59, s60, s61, s62, s63, s64"
)]
pub struct Wide {
    #[col(groups = "s64")]
    pub last: i32,
    #[col(groups = "s00")]
    pub first: i32,
}

/// 64 scoped groups: one word.
#[model(
    table = "narrow",
    base = "common",
    scoped_groups = "s00, s01, s02, s03, s04, s05, s06, s07, s08, s09, s10, s11, s12, s13, s14, s15, s16, \
                     s17, s18, s19, s20, s21, s22, s23, s24, s25, s26, s27, s28, s29, s30, s31, s32, s33, \
                     s34, s35, s36, s37, s38, s39, s40, s41, s42, s43, s44, s45, s46, s47, s48, s49, s50, \
                     s51, s52, s53, s54, s55, s56, s57, s58, s59, s60, s61, s62, s63"
)]
pub struct Narrow {
    #[col(groups = "s63")]
    pub last: i32,
}

/// A base whose field is grouped: the group resolves where the model is.
#[morm::base]
pub struct Owned {
    #[col(groups = "admin")]
    pub owner: i64,
}

/// A flattened set.
#[morm::columns]
pub struct Address {
    pub city: String,
}

/// A base's grouped field, and a flattened field in a group, its columns
/// with it.
#[model(table = "shops", base = Owned, groups = "staff")]
#[view(pub ShopPublic, groups = "moderator")]
pub struct Shop {
    #[col(flatten, groups = "moderator")]
    pub address: Address,
    #[col(sudo)]
    pub vault: String,
}

/// `flatten` beside `sudo`, and beside `name`, `was` and `groups` (T-0336):
/// each groups the whole field, every column of its set.
#[model(table = "depots", base = "common")]
pub struct Depot {
    #[col(flatten, sudo)]
    pub vault: Address,
    #[col(flatten, name = "ship", was = "shipping", groups = "staff, admin")]
    pub dock: Address,
    pub label: String,
}

/// A model of another app, the one with 200 groups.
mod many {
    use morm::model;
    use morm_tests::groups::many::G;

    #[model(table = "many", base = "common")]
    pub struct Many {
        #[col(groups = "m199")]
        pub last: i32,
        #[col(groups = "m000, m130")]
        pub some: i32,
    }

    pub fn g() -> G {
        G
    }
}

// covers: R-0271, R-0270, R-0283
#[test]
fn groups_counts_its_groups_and_numbers_them_in_order() {
    // sudo is bit 0 with no declaration; the rest in the order listed.
    assert_eq!(G.sudo.bit(), 0);
    assert_eq!((G.admin.bit(), G.staff.bit(), G.moderator.bit()), (1, 2, 3));
    assert_eq!((G.g063.bit(), G.g064.bit(), G.g066.bit()), (63, 64, 66));
    assert_eq!(app::only_sudo::G.sudo.bit(), 0);
    // The fewest words that fit: 64 entries in one, 65 in two (R-0283).
    assert_eq!(size_of::<app::exact64::Mask>(), 8);
    assert_eq!(app::exact64::G.e63.bit(), 63);
    assert_eq!(size_of::<app::exact65::Mask>(), 16);
    assert_eq!(app::exact65::G.e64.bit(), 64);
    assert_eq!(size_of::<app::only_sudo::Mask>(), 8);
    assert_eq!(size_of::<app::Mask>(), 16, "67 entries take two words");
    // G is both a type and a constant: one `use` brings in both.
    let _: <G as GlobalGroups>::Mask = app::Mask::new();
}

// covers: R-0285
#[test]
fn there_is_no_fixed_limit() {
    // 201 global groups take four words; a model's own 65 scoped groups two.
    assert_eq!(size_of::<app::many::Mask>(), 32);
    let g = many::g();
    assert_eq!(g.m199.bit(), 200);
    let m = Mask::<many::Many>::from_names(["m199"]).unwrap();
    assert!(field_open(&m, "last") && !field_open(&m, "some"));
    assert!(m.global().has(200));
    assert_eq!(size_of::<<Wide as Model>::Scoped>(), 16);
    assert_eq!(Wide::G.s64.scoped(), &Bits::<2>::__from_bits(&[64]));
}

// covers: R-0154, R-0155, R-0174, R-0267, R-0268, R-0272, R-0283
#[test]
fn global_names_resolve_to_g_and_scoped_ones_to_the_model() {
    // Scoped groups are numbered from 0 on their own model, apart from the
    // global ones: billing is scoped bit 0, support bit 1.
    assert_eq!(UserAdmin::G.billing.scoped(), &Bits::<1>::__from_bits(&[0]));
    assert_eq!(UserAdmin::G.support.scoped(), &Bits::<1>::__from_bits(&[1]));
    assert_eq!(UserAdmin::G.billing.global(), &app::Mask::new());
    // Order's billing is its own: another model's group of the same name.
    assert_eq!(Order::G.billing.scoped(), &Bits::<1>::__from_bits(&[0]));

    // A global group is the same group on every model (R-0267).
    let admin = app::Mask::new().with(G.admin);
    let on_users = Mask::<UserAdmin>::new().with(G.admin);
    let on_audit = Mask::<AuditLog>::new().with(G.admin);
    assert_eq!(on_users.global(), &admin);
    assert_eq!(on_audit.global(), &admin);
    assert!(field_open(&on_users, "subscriptions"));
    assert!(field_open(&on_audit, "detail"));

    // Each field's groups, as #[col(groups)] and #[col(sudo)] give them
    // (R-0174): the global ones in Global, the scoped ones in Scoped.
    let table = |f: &str| {
        let i = UserAdmin::GROUPED_FIELDS
            .iter()
            .position(|g| *g == f)
            .unwrap();
        UserAdmin::GROUPED_MASKS[i]
    };
    assert_eq!(
        table("subscriptions").global(),
        &app::Mask::new().with(G.admin).with(G.moderator)
    );
    assert_eq!(table("subscriptions").scoped(), &Bits::<1>::EMPTY);
    assert_eq!(table("card_token").global(), &app::Mask::new());
    assert_eq!(table("card_token").scoped(), &Bits::<1>::__from_bits(&[0]));
    assert_eq!(table("notes").global(), &app::Mask::new().with(G.staff));
    assert_eq!(table("notes").scoped(), &Bits::<1>::__from_bits(&[1]));
    assert_eq!(table("password").global(), &app::Mask::new().with(G.sudo));
    assert_eq!(table("archive").global(), &app::Mask::new().with(G.g066));

    // The model's mask types (R-0154, R-0155, R-0283): the app's mask when
    // a global group is named, Bits<N> for the scoped ones, () for none.
    assert_eq!(size_of::<<UserAdmin as Model>::Global>(), 16);
    assert_eq!(size_of::<<UserAdmin as Model>::Scoped>(), 8);
    assert_eq!(size_of::<<AuditLog as Model>::Scoped>(), 0);
    assert_eq!(size_of::<<Order as Model>::Global>(), 0);
    assert_eq!(size_of::<<Order as Model>::Scoped>(), 8);
    assert_eq!(size_of::<<Narrow as Model>::Scoped>(), 8);
    assert_eq!(size_of::<<Plain as Model>::Global>(), 0);
    assert_eq!(size_of::<<Plain as Model>::Scoped>(), 0);
}

// covers: R-0273, R-0287, R-0270
#[test]
fn a_grouped_field_needs_one_of_its_groups() {
    let none = Mask::<UserAdmin>::new();
    // A field with no groups is open to everyone, and has no entry: it's
    // never checked (R-0287).
    assert!(field_open(&none, "name"));
    assert!(!UserAdmin::GROUPED_FIELDS.contains(&"name"));
    assert_eq!(
        UserAdmin::GROUPED_FIELDS,
        [
            "subscriptions",
            "card_token",
            "notes",
            "password",
            "archive"
        ]
    );
    assert!(Plain::GROUPED_FIELDS.is_empty() && Plain::GROUPED_MASKS.is_empty());
    for f in [
        "subscriptions",
        "card_token",
        "notes",
        "password",
        "archive",
    ] {
        assert!(!field_open(&none, f), "{f}");
    }
    // One of a field's groups is enough.
    let moderator = Mask::<UserAdmin>::new().with(G.moderator);
    assert!(field_open(&moderator, "subscriptions"));
    assert!(!field_open(&moderator, "notes"));
    let support = Mask::<UserAdmin>::new().with(UserAdmin::G.support);
    assert!(field_open(&support, "notes"));
    assert!(!field_open(&support, "card_token"));
    let billing = Mask::<UserAdmin>::new().with(UserAdmin::G.billing);
    assert!(field_open(&billing, "card_token"));
    // sudo is an ordinary group: it opens what's in it, and nothing else.
    let sudo = Mask::<UserAdmin>::new().with(G.sudo);
    assert!(field_open(&sudo, "password"));
    assert!(!field_open(&sudo, "card_token"));
    // A bit in the second word.
    let archive = Mask::<UserAdmin>::new().with(G.g066);
    assert!(field_open(&archive, "archive") && !field_open(&archive, "password"));
}

// covers: R-0274
#[test]
fn a_whole_model_group_takes_the_fields_without_their_own() {
    // AuditLog: every field without groups of its own is in staff; detail's
    // own admin takes priority.
    let staff = Mask::<AuditLog>::new().with(G.staff);
    let admin = Mask::<AuditLog>::new().with(G.admin);
    assert_eq!(
        AuditLog::GROUPED_FIELDS,
        ["id", "created_at", "updated_at", "action", "detail"]
    );
    assert!(field_open(&staff, "action") && field_open(&staff, "id"));
    assert!(!field_open(&staff, "detail"));
    assert!(field_open(&admin, "detail") && !field_open(&admin, "action"));
    assert_eq!(
        AuditLog::group_fields("staff"),
        ["id", "created_at", "updated_at", "action"]
    );
    // #[model(sudo)] does the same with sudo.
    let sudo = Mask::<Secret>::new().with(G.sudo);
    assert!(field_open(&sudo, "value") && !field_open(&sudo, "rotation"));
    let keeper = Mask::<Secret>::new().with(Secret::G.keeper);
    assert!(field_open(&keeper, "rotation") && !field_open(&keeper, "value"));
}

// covers: R-0280
#[test]
fn a_model_lists_its_groups_and_their_fields() {
    assert_eq!(
        UserAdmin::groups(),
        [
            "admin",
            "moderator",
            "staff",
            "sudo",
            "g066",
            "billing",
            "support"
        ]
    );
    assert_eq!(UserAdmin::group_fields("moderator"), ["subscriptions"]);
    assert_eq!(UserAdmin::group_fields("billing"), ["card_token"]);
    assert_eq!(UserAdmin::group_fields("staff"), ["notes"]);
    assert_eq!(UserAdmin::group_fields("sudo"), ["password"]);
    assert!(UserAdmin::group_fields("nobody").is_empty());
    assert_eq!(AuditLog::groups(), ["staff", "admin"]);
    assert_eq!(Secret::groups(), ["sudo", "admin", "keeper"]);
    assert!(Plain::groups().is_empty());
}

// covers: R-0290
#[test]
fn names_convert_to_masks_at_run_time() {
    // The app's mask, from stored names.
    let m = app::Mask::from_names(["admin", "g066"]).unwrap();
    assert_eq!(m, app::Mask::new().with(G.admin).with(G.g066));
    assert!(m.contains(G.g066) && !m.contains(G.staff));
    let e = app::Mask::from_names(["admin", "admni"]).unwrap_err();
    assert_eq!(e.name(), "admni");
    assert_eq!(e.to_string(), "unknown group `admni`");
    // A model's mask takes both kinds.
    let names: Vec<String> = vec!["billing".into(), "moderator".into()];
    let m = Mask::<UserAdmin>::from_names(&names).unwrap();
    assert_eq!(
        m,
        Mask::<UserAdmin>::new()
            .with(UserAdmin::G.billing)
            .with(G.moderator)
    );
    assert!(Mask::<UserAdmin>::from_names(["billing", "biling"]).is_err());
    // Order names no global group, so its mask has no global bits; the
    // app's names are still known, and a typo still isn't.
    let m = Mask::<Order>::from_names(["billing", "admin"]).unwrap();
    assert_eq!(m, Order::G.billing);
    assert_eq!(
        Mask::<Order>::from_names(["admn"]).unwrap_err().name(),
        "admn"
    );
    // `G::from_names` is the app's `Mask::from_names` (R-0281's form).
    assert_eq!(
        G::from_names(["admin", "g066"]).unwrap(),
        app::Mask::from_names(["admin", "g066"]).unwrap()
    );
    assert_eq!(G::from_names(["admni"]).unwrap_err().name(), "admni");
}

// covers: R-0270, R-0290
#[test]
fn sudo_converts_on_every_model() {
    // `sudo` is known everywhere, a model with no groups included (S8-1).
    assert_eq!(
        Mask::<Plain>::from_names(["sudo"]).unwrap(),
        Mask::<Plain>::new()
    );
    assert!(Mask::<Plain>::from_names(std::iter::empty::<&str>()).is_ok());
    assert_eq!(
        Mask::<Order>::from_names(["sudo"]).unwrap(),
        Mask::<Order>::new()
    );
    assert!(
        Mask::<UserAdmin>::from_names(["sudo"])
            .unwrap()
            .global()
            .has(0)
    );
    assert_eq!(
        app::Mask::from_names(["sudo"]).unwrap(),
        app::Mask::new().with(G.sudo)
    );
    // Any other name on a model with no groups is refused, saying why and
    // where names are checked.
    let e = Mask::<Plain>::from_names(["sudo", "admin"]).unwrap_err();
    assert_eq!(e.name(), "admin");
    let text = e.to_string();
    assert!(
        text.starts_with("unknown group `admin` for `")
            && text.contains("Plain`, which has no groups and so knows only `sudo`")
            && text.ends_with("check a user's stored names with the app's `Mask::from_names`"),
        "{text}"
    );
    // A model with groups keeps the short message.
    assert_eq!(
        Mask::<Order>::from_names(["admn"]).unwrap_err().to_string(),
        "unknown group `admn`"
    );
}

// covers: R-0272, R-0290
#[test]
fn a_scoped_only_model_takes_global_groups_as_from_names_does() {
    // Order names no global group, so its `Global` is `()`: a global group
    // is taken and sets nothing, the same as its name in `from_names` (S8-2).
    let built = Mask::<Order>::new().with(G.staff).with(Order::G.billing);
    assert_eq!(
        built,
        Mask::<Order>::from_names(["staff", "billing"]).unwrap()
    );
    assert_eq!(built, Order::G.billing);
    assert_eq!(size_of::<Mask<Order>>(), 8);
    // R-0281's forms: a global group or the app's mask with a model's.
    assert_eq!(G.staff | Order::G.billing, built);
    assert_eq!(Order::G.billing | G.staff, built);
    assert_eq!((G.admin | G.staff) | Order::G.billing, built);
    // On a model whose `Global` is the app's mask, they set the bits.
    let m = G.staff | UserAdmin::G.billing;
    assert_eq!(
        m,
        Mask::<UserAdmin>::from_names(["staff", "billing"]).unwrap()
    );
    assert!(m.global().has(G.staff.bit()) && !m.global().has(G.admin.bit()));
    let m = (G.admin | G.g066) | UserAdmin::G.support;
    assert_eq!(
        m,
        Mask::<UserAdmin>::from_names(["admin", "g066", "support"]).unwrap()
    );
    // The app's mask, both ways.
    assert_eq!(
        G.admin | G.staff,
        app::Mask::new().with(G.admin).with(G.staff)
    );
    assert_eq!(
        (G.admin | G.staff) | G.g066,
        G::from_names(["admin", "staff", "g066"]).unwrap()
    );
    assert_eq!(
        (G.admin | G.staff) | app::Mask::from_names(["g066"]).unwrap(),
        G::from_names(["admin", "staff", "g066"]).unwrap()
    );
    // A model with no groups takes a global group too, and grants nothing.
    assert_eq!(Mask::<Plain>::new().with(G.admin), Mask::<Plain>::new());
}

// covers: R-0282, R-0286
#[test]
fn masks_are_words_held_by_value() {
    // 8 bytes per word, global and scoped apart; a model with no scoped
    // groups stores no scoped bits.
    assert_eq!(size_of::<Mask<UserAdmin>>(), 16 + 8);
    assert_eq!(size_of::<Mask<AuditLog>>(), 16);
    assert_eq!(size_of::<Mask<Order>>(), 8);
    assert_eq!(size_of::<Mask<Wide>>(), 16);
    assert_eq!(size_of::<Mask<Plain>>(), 0);
    // Each grouped field's entry in the static table is a mask's size.
    assert_eq!(
        size_of_val(UserAdmin::GROUPED_MASKS),
        UserAdmin::GROUPED_FIELDS.len() * size_of::<Mask<UserAdmin>>()
    );
    // Rows carry no extra bytes.
    assert_eq!(size_of::<UserAdmin>(), size_of::<UserTwin>());
    // A check ANDs word by word: bit n is bit n % 64 of word n / 64.
    let high = Bits::<2>::__from_bits(&[66]);
    let mut probe = Bits::<2>::EMPTY;
    probe.set(2);
    assert!(!morm::__private::MaskOps::intersects(&high, &probe));
    probe.set(66);
    assert!(morm::__private::MaskOps::intersects(&high, &probe));
    let w = Wide::G.s64;
    assert!(w.scoped().has(64) && !w.scoped().has(0));
    assert!(field_open(&w, "last") && !field_open(&w, "first"));
}

// covers: R-0275, R-0269
#[tokio::test]
async fn group_views_hold_the_ungrouped_fields_and_their_groups() {
    // An exhaustive pattern names every field, so a field too many or too
    // few fails to compile.
    let admin = || UserAdmin::new(vec![1], "tok".into(), "n".into(), "h".into(), "Ann".into());
    let Moderator {
        id: _,
        created_at: _,
        updated_at: _,
        subscriptions,
        name,
    } = Moderator::from(admin());
    assert_eq!((subscriptions, name.as_str()), (vec![1], "Ann"));
    let BillingDesk {
        id: _,
        created_at: _,
        updated_at: _,
        card_token,
        archive,
        name: _,
    } = BillingDesk::from(admin());
    assert_eq!((card_token.as_str(), archive), ("tok", None));
    // A view's groups and its table are over its own fields, with its
    // model's masks.
    assert_eq!(Moderator::groups(), ["admin", "moderator"]);
    assert_eq!(Moderator::GROUPED_FIELDS, ["subscriptions"]);
    assert_eq!(BillingDesk::groups(), ["g066", "billing"]);
    assert_eq!(size_of::<Mask<BillingDesk>>(), size_of::<Mask<UserAdmin>>());
    let billing = Mask::<BillingDesk>::from_names(["billing"]).unwrap();
    assert_eq!(billing, BillingDesk::G.billing);
    assert!(field_open(&billing, "card_token") && !field_open(&billing, "archive"));

    // Rows read back through each view's own SELECT, from Postgres.
    let client = connect().await;
    for sql in [
        "DROP SCHEMA IF EXISTS morm_step08 CASCADE",
        "CREATE SCHEMA morm_step08",
        "SET search_path TO morm_step08",
        "CREATE TABLE users (
            id int8 GENERATED BY DEFAULT AS IDENTITY PRIMARY KEY,
            created_at timestamptz NOT NULL DEFAULT now(),
            updated_at timestamptz NOT NULL DEFAULT now(),
            subscriptions int4[] NOT NULL,
            card_token text NOT NULL,
            notes text NOT NULL,
            password text NOT NULL,
            archive text,
            name text NOT NULL
        )",
        "INSERT INTO users (subscriptions, card_token, notes, password, archive, name)
         VALUES ('{1,2}', 'tok', 'n', 'h', 'old', 'Ann')",
    ] {
        simple_rows(&client, sql).await;
    }
    let row = client
        .query_one(&format!("SELECT {} FROM users", Moderator::SELECT), &[])
        .await
        .unwrap();
    let read = Moderator::from_row(&row).unwrap();
    assert_eq!(
        (read.subscriptions.as_slice(), read.name.as_str()),
        ([1, 2].as_slice(), "Ann")
    );
    assert!(!Moderator::SELECT.contains("card_token") && !Moderator::SELECT.contains("password"));
    let row = client
        .query_one(&format!("SELECT {} FROM users", BillingDesk::SELECT), &[])
        .await
        .unwrap();
    let read = BillingDesk::from_row(&row).unwrap();
    assert_eq!(
        (read.card_token.as_str(), read.archive.as_deref()),
        ("tok", Some("old"))
    );
    assert!(!BillingDesk::SELECT.contains("notes"));
    simple_rows(&client, "DROP SCHEMA morm_step08 CASCADE").await;
}

// covers: R-0174, T-0336
#[test]
fn flatten_takes_groups_and_sudo_beside_it() {
    assert_eq!(Depot::GROUPED_FIELDS, ["vault", "dock"]);
    assert_eq!(Depot::group_fields("sudo"), ["vault"]);
    assert_eq!(Depot::group_fields("admin"), ["dock"]);
    let staff = Mask::<Depot>::new().with(G.staff);
    assert!(field_open(&staff, "dock") && field_open(&staff, "label"));
    assert!(!field_open(&staff, "vault"));
    assert!(field_open(
        &Mask::<Depot>::from_names(["sudo"]).unwrap(),
        "vault"
    ));
    assert!(Depot::SELECT.contains("ship_city") && Depot::SELECT.contains("vault_city"));
}

// covers: R-0174, R-0274, R-0275
#[test]
fn base_fields_and_flattened_fields_take_groups() {
    assert_eq!(Shop::GROUPED_FIELDS, ["owner", "address", "vault"]);
    assert_eq!(Shop::groups(), ["staff", "admin", "moderator", "sudo"]);
    assert_eq!(Shop::group_fields("admin"), ["owner"]);
    assert_eq!(Shop::group_fields("moderator"), ["address"]);
    // Every field has groups of its own, so the model's staff takes none.
    assert!(Shop::group_fields("staff").is_empty());
    let moderator = Mask::<Shop>::new().with(G.moderator);
    assert!(field_open(&moderator, "address") && !field_open(&moderator, "owner"));
    // The group view: no field is ungrouped, so it holds moderator's only.
    let ShopPublic { address } = ShopPublic::from(Shop::new(
        7,
        Address {
            city: "Oslo".into(),
        },
        "v".into(),
    ));
    assert_eq!(address.city, "Oslo");
    assert_eq!(ShopPublic::GROUPED_FIELDS, ["address"]);
}
