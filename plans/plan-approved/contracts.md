# Contracts

What parallel steps share. Signatures here are the starting point, taken from the approved plan. Steps 02 and 55 corrected them from the proofs, and step 03 froze them as compiling Rust, in `crates/`. Changing anything here now follows "Changing the plan" in `rules.md`.

## Crates

| Crate | Depends on | Holds |
|---|---|---|
| `morm-core` | no async or database crates | Code several crates need: config loading (`morm.toml`, environment), the 63-byte name function, the connection budget function, and the manifest types |
| `morm-macros` | `morm-core` | Procedural macros |
| `morm` | `morm-macros`, `morm-core`, `tokio-postgres`, `deadpool` | Runtime |
| `morm-migrate` | `morm-core`, `tokio-postgres` | Migration engine. Doesn't depend on `morm`. Always built with rustls, from step 29, where it first connects, in every build, used on its own as a library too, so `sslmode`'s default works for every TCP connection it opens (R-1286) |
| `morm-admin` | `morm-migrate`, `morm-core` | The binary. Doesn't depend on the user's models. Always built with rustls, in every build and the release binaries, so `sslmode`'s default works for every TCP connection it opens (R-1285) |
| `morm-mgr` | generated per project; `morm` and the user's models | Prints the manifest as JSON, and runs a migration's Rust data hooks. A member of the app's Cargo workspace, with one `Cargo.lock`. `init` always writes its `morm` dependency with `features = ["tls"]`, so its hooks reach a TCP database with TLS (R-1287) |

## Conventions

- Rust 2024, MSRV 1.99.1, Tokio only, PostgreSQL 15 and later only.
- Tool prefix `morm-`. Config `morm.toml`. Environment `MORM_*` and `DATABASE_URL`. Migrations in `morm-migrations/`. Ledger schema `_morm`.
- `_morm` is owned by the migrating role and holds the database's statement generation in its comment, `morm statement generation <n>`, which any role reads from `pg_description` with no grant; a database with no `_morm` or no such comment reads as `0` (SE). Every migration `tx` step ends, in its own transaction, with the reset `CREATE OPERATOR _morm.### (LEFTARG = int4, RIGHTARG = int4, FUNCTION = int4eq); DROP OPERATOR _morm.### (int4, int4); COMMENT ON SCHEMA _morm IS 'morm statement generation <n>'`, `<n>` one more than before, which marks every cached plan in every session invalid at commit (SA, step 33). Behind a pooler with the statement caches on, the text of each cached statement starts with `/* morm g<n> */`, or `/* morm g<n>.<salt> */` after DDL made outside morm (SD, step 14).
- Enum labels starting `_morm_` are reserved: a retired enum type's labels are renamed `_morm_retired_<random>_<label>`, `<random>` being the 16 hex digits the ledger records for the run that retired it (SA, step 38).
- Exit codes: `0` ok, `1` error or drift, `2` refused by a guard, `3` open decisions. A run with both a refusal and an open decision exits `2`.
- Generated SQL always quotes names. Generated code uses static dispatch.
- Macro-generated items are public API: names below don't change without following `rules.md`.

## Shared types

Frozen in step 03: this matches the code in `crates/`, whose doc comments give the rest. Hidden items are for macros and later steps.

```rust
// morm. Implemented by #[model] and #[view]
pub type Result<T, E = Error> = std::result::Result<T, E>;

pub trait Model: Sized + Send + Sync + 'static {
    type Pk: PkValue;                 // () for a model with no primary key
    type Global: MaskBits;            // the app's global mask, from morm::groups!
    type Scoped: MaskBits;            // scoped group mask, () when the model has none
    const TABLE: &'static str;
    const SELECT: &'static str;
    fn from_row(row: &tokio_postgres::Row) -> Result<Self>;
    fn from_row_named(row: &tokio_postgres::Row) -> Result<Self>;
    // A column whose type changed: reads each field through the decoder the
    // statement chose once, from the column's real type, when it was prepared
    fn from_row_as(row: &tokio_postgres::Row, decoders: &Decoders<Self>) -> Result<Self>;
    // Each unique constraint's and unique index's name, the primary key's included, with
    // its fields, none for an expression: #[model] writes it in every build, not only
    // morm-mgr's, and a write maps a 23505 to Unique's field through it (step 14, Q3)
    #[doc(hidden)] const __UNIQUES: &'static [(&'static str, &'static [&'static str])] = &[];
    // Step 15 (R-1309): the statement's choice from its row description, None when every
    // column has the built type (rows read through from_row); #[model] and #[view] write it.
    // __decoders serves rows in SELECT's order only; __decoders_named finds each field's
    // column by name (any order, extra columns), None when each has the built type or one is
    // missing (rows read through from_row_named, which names it)
    #[doc(hidden)] fn __decoders(columns: &[tokio_postgres::Column]) -> Option<Decoders<Self>> { None }
    #[doc(hidden)] fn __decoders_named(columns: &[tokio_postgres::Column]) -> Option<Decoders<Self>> { None }
    // R-0716: each read column's type, by __private::lookup_type, when it has no read cast, so
    // the type reaches the driver; behind a pooler with the caches off a read is refused when
    // one isn't built in; #[model] and #[view] write Some
    #[doc(hidden)] const __LOOKUPS: Option<&'static [&'static str]> = None;
}
// One statement's choice, per field: its column's position and real type, kept with the
// statement in its cache entry (hidden from_slots; slot(i), slots())
pub struct Decoders<M: Model> { /* private */ }
pub struct DecodeSlot { pub column: usize, pub ty: tokio_postgres::types::Type }
pub trait HasPk: Model {              // absent on models with no primary key
    // Step 15, written by #[model] and #[view]: one row by key, each key column ($n::cast) in
    // key order, and each key column's carrier in that order, which KeyArg::args binds with
    #[doc(hidden)] const __GET: &'static str;
    #[doc(hidden)] const __KEY: &'static [&'static tokio_postgres::types::Type];
}
// One Param, or a tuple for a composite key: for (), tuples of 2 to 12, and each scalar
// key type beside its SqlType
pub trait PkValue: Send + Sync + 'static {}

// Product::F.<field>. Cap is a zero-sized marker type generated for that one column, so
// every column is its own type (proof 8). morm::cap's traits on the marker let a column
// take .set() (Set), .by() and .any() (By) or set_expr (SetExpr). The macro writes the column's typing as constants, with const fn accessors, so sql! can
// concatenate them at compile time (DH2, proof 9): cast and cast_list, the column's type,
// an explicit `sql` included, with no length, precision or scale and then with [] (char(n)
// as bpchar, bit(n) as varbit, an enum, domain, composite or citext by its name, quoted as
// morm's DDL quotes it); and carrier and list_carrier, the built-in types the parameter is
// declared as in Parse and encoded as (text for an enum, composite, citext or extension
// type; a domain's base type's carrier for a domain), as &'static Type. A parameter bound
// through a field (builders, F, sql!'s ${v: M::F.field}, model inserts and updates) is
// written into the SQL as ($n::cast) and declared as the carrier, so Postgres never infers
// its type. A list field's column (Vec<T>, Option<Vec<T>>) has cast_list "" and
// list_carrier unknown, since a list of lists has none: sql!'s [] form and .any refuse
// such a column at compile time, naming the field
pub struct Column<M, T, Cap> { /* private */ }  // Copy; hidden const fn new(..); const fn
                                                // name(), cast(), cast_list(), carrier(), list_carrier()
pub mod cap { pub trait Set {} pub trait By {} pub trait SetExpr {} }

// A Rust type's own SQL type (DH2, DH3): the cast morm writes for a free parameter, and the
// built-in carrier it's declared and encoded as. Every type with no fixed OID (PgEnum,
// PgDomain, PgComposite, and arrays of them) travels as text, or a domain as its base
// type's carrier, and is cast to its name, so no OID is ever looked up or sent and a type
// swap can't leave one stale. Every other type uses its own built-in type.
// It's also DH3's column-type trait: CARRIES lists the column types (cast names) a field
// of this type can sit on without loss, each encoded by the conversion layer as that
// column's carrier, and a type with TEXT_FORM (String, &str, Box<str>, Cow<str>, and a list
// of one) may also sit on a SQL type morm doesn't know, carried as text: one that isn't a
// Postgres built-in (an extension's type, a domain, a type of the user's). A built-in morm
// maps nothing to sits only on a type whose CARRIES lists it, but for xml, bit, varbit,
// macaddr and pg_lsn, whose text input refuses what it can't hold (S13-4). PgEnum, PgDomain,
// PgComposite and TextEnum have no text form and sit only on their own types (DJ5). Every
// integer type, unsigned and NonZero* included, carries every wider integer column and
// numeric, and u128 also uuid; Vec<T> carries each of T's types with [] (DJ1, R-1213), from
// T's CARRIES_LIST. #[model] checks a field's `sql` against them in a const
// assertion, so a type alias resolves, and the error names the field, its type and the
// `sql`. A user type implements it to be a field or a free parameter (steps 13 and 56),
// with a Fits<Self>, through which it's encoded as a field of its own type and as a free
// parameter (Param), and morm::field_value!, which adds Fits<&Self>; step 56's derives
// write both
pub trait SqlType {
    const CAST: &'static str;
    const CAST_LIST: &'static str;
    const CARRIER: tokio_postgres::types::Type;
    const LIST_CARRIER: tokio_postgres::types::Type;
    const CARRIES: &'static [&'static str];
    const CARRIES_LIST: &'static [&'static str];   // each of CARRIES with []
    const TEXT_FORM: bool;
    // EA, EF2: the cast written after a result column of this type in every column list morm
    // writes, as "col"::text, or "" for none, so the driver never looks a type up with named
    // statements of its own, which fail behind PgBouncer with no prepared statements: "text"
    // for PgEnum, PgComposite and a PgDomain over one of them, "text[]" for a list of any of
    // these, and for a list of a PgDomain over a built-in type its base type's array, such as
    // "int4[]", because Postgres sends an array of a domain as the domain's own array type
    // (a scalar domain comes as its base type). #[model] and #[view] also read as text a
    // TEXT_FORM field whose sql names a type morm doesn't know (R-1241, step 56)
    const READ_AS: &'static str;
    // EG4: the same for a list of this type, beside CAST_LIST, because stable Rust can't build
    // a generic Vec<T>'s string from T's: "text[]" for PgEnum, PgComposite and a PgDomain
    // over either, T::CAST_LIST (such as "int4[]") for a PgDomain over a built-in T, and ""
    // for every other type. Vec<T> and &[T] take T::READ_AS_LIST as their READ_AS
    const READ_AS_LIST: &'static str;
    const LABELS: &'static [&'static str] = &[];   // an enum's labels, in order
    fn is_null(&self) -> bool { false }             // Option overrides it
}
// For &T and Option<T>, T's constants; for Vec<T> and [T], T's list ones as their own. A
// list of lists has none: using one is a compile error
// A parameter, object safe for &dyn Param in runtime fragments (R-0723), with a blanket
// impl from SqlType and Fits<Self>: it encodes through the conversion layer as its own
// carrier (owner decision, "Step 13's question"), so every type morm maps is a free
// parameter in sql_unchecked, set_local and emit_keyed, u8, u16, u32, u64, i8, i128, u128
// and NonZero* among them, which have no ToSql of their own or whose ToSql writes oid or
// "char". Option<T> and &T take T's cast and carrier, Vec<T> and [T] T's list ones; str
// and [T] through Fits<&str> and Fits<&[T]>, and &T through Fits<&T>, which
// morm::field_value! writes for every type with a Fits<Self>. A type that isn't an
// SqlType may implement it by hand, writing encode. Every carrier is built in, so every
// parameter goes in binary format, from &[&dyn Param] into query_typed_raw or a prepared
// statement through an iterator (convert::Free's ToSql calls encode), with nothing boxed
// or collected
pub trait Param: Sync {
    fn cast(&self) -> &'static str;
    fn carrier(&self) -> tokio_postgres::types::Type;
    fn is_null(&self) -> bool;
    fn encode(&self, carrier: &tokio_postgres::types::Type, out: &mut bytes::BytesMut)
        -> std::result::Result<tokio_postgres::types::IsNull, Box<dyn std::error::Error + Sync + Send>>;
}
impl<T: SqlType + Fits<T> + Sync> Param for T { .. }
impl Param for str { .. }
impl<T: SqlType + Fits<T> + Sync> Param for [T] { .. }
// Hidden (S4-1): a numeric literal `default` reaches a field's type through
// __private::DefaultLiteral { BELOW_ZERO, ABOVE_ZERO, DECIMAL: Digits, ROUNDS: Rounds; int(negative,
// magnitude), decimal(text) }, checked at compile time against the consts; ROUNDS (Never, or ToF32
// or ToF64 for a float) checks it by value (FloatFit, S4-11), and on a real or double precision
// column by __private::rounds_as_column (S4-17). Rust's integers and floats implement it, Decimal
// and Numeric in step 13. A quoted one goes through __private::DefaultText { text(text) }, which
// only String, &str, Box<str> and Cow<str> implement (question 7)
// #[morm::columns]: a column set #[col(flatten)] embeds, its columns named <field>_<column>, or
// <prefix>_<column> with name = "<prefix>" beside flatten; was = "<old prefix>" beside it is the
// prefix's rename hint.
// Hidden: a macro_rules! at the set's path handing #[model] its fields (proof 2),
// __private::FlatColumn<I> for its field types, and __morm_new(..)
// Proof 13 (step 55) and EA: a PgEnum's ToSql accepts only the text carrier and writes the
// label; its FromSql accepts only text, because every enum result column is read as ::text,
// and never reads a variant list. A PgComposite's ToSql writes its text form into a text
// carrier, and its FromSql parses Postgres's text form, (a,b): nothing between delimiters is
// NULL, "" an empty string, a backslash escapes the next character, "" inside quotes is one
// ", each position and length is checked, and bad input is an error, never a panic (EE9).
// Lists are Vec<T> with the text[] carrier, read as ::text[]. tokio-postgres never sees an
// enum or composite result column, so it never looks one up (R-1241, R-1242, R-1243)
// A value fits a field of type T without loss, and is encoded as that column's carrier.
// An Option value fits only an Option field, so NULL is bound only through a nullable
// field; a non-Option value fits an Option field (K). FitsList<T> does the same element
// by element, for a list bound with [] (sql!'s ${v: M::F.field[]}, .any). Both are object
// safe and Sync (DJ4): comp's values are &[&dyn Fits<T>] (R-1222, R-1227), held across an
// .await in a future that must be Send under tokio::spawn
pub trait Fits<T>: Sync {
    fn encode(&self, carrier: &tokio_postgres::types::Type, out: &mut bytes::BytesMut)
        -> std::result::Result<tokio_postgres::types::IsNull, Box<dyn std::error::Error + Sync + Send>>;
    #[doc(hidden)] fn is_list(&self) -> bool { false }  // true only for List: the list cast and carrier
    // Step 13 (S13-8): a list of u8 on bytea, copied as its bytes in one go; Some only for u8
    #[doc(hidden)] fn bytes(list: &[Self]) -> Option<&[u8]> where Self: Sized { None }
}   // an impl that wraps another value (Option's, &V's) forwards is_list()
// A reference fits wherever its value does, so reads by key and by a column take &v as they
// take v: step 13's impl, brought forward (owner decision, "Step 03's question 16")
impl<T, V: Fits<T> + ?Sized> Fits<T> for &V { .. }
pub trait FitsList<T>: Sync { /* the same, element by element, as the column's list carrier */ }
// A list inside get_where's or delete_where's comp, as in <> ALL($1), with no signature change:
// &[&morm::List(&ids)]. Fits<T> when L is FitsList<T>, encoded element by element as the
// column's list carrier, with its list cast; a bare list isn't Fits<T>, so it doesn't compile
// there, and a list of values can't be confused with an array value (owner decision, "Step 03's
// questions 10 to 12"). Copy; its Debug prints no value. Anywhere else one value is bound, List
// still compiles, so every such place checks is_list() first and returns
// Error::ListOutsideComp { call } naming itself before anything is sent (owner decision, "Step
// 03's question 13"): get, get_by and tx.get_for_update (built in step 03); the endings of
// get_all_by and of get_q's and select's .by and .qc (15), load_related's keys and raw's and
// sql's values (16, sql!'s ${v: M::F.field}, through Params' hidden has_list()), delete_by,
// .version(v) and update_q's and delete_q's .by (18), tx.lock (22), each with a test in that step
// (T-0330 to T-0333); every statement that renders a Condition calls its hidden check() first.
// Writes by key and .set refuse it at compile time
pub struct List<'a, L: ?Sized>(pub &'a L);
impl<T, L: FitsList<T> + ?Sized> Fits<T> for List<'_, L> { .. }
// K's Option half, which the orphan rule leaves to morm; T's crate writes Fits<Option<T>> for T.
// It forwards is_list(), so Some(List(..)) is a list and None one value
impl<T, V: Fits<T>> Fits<Option<T>> for Option<V> { .. }
// What sql! returns (DJ3): the text with every cast written in, where sql! was written,
// and P, that query's own set of values, a tuple the compiler fills in at each sql!, each
// value a borrow tagged with its carrier (through its field by Fits, free by SqlType), so
// nothing is boxed or allocated. sql! writes it as nested struct literals (hence the
// #[doc(hidden)] public fields), so `let q = sql!(..)` keeps any temporary a value makes
// alive as long as q. A query can be stored in a variable, passed around and run
// elsewhere, or run several times; a function returning one writes
// `-> Sql<'a, impl Params>`. db.sql() and db.raw() are generic over P and take a Sql or a
// reference to one (B). sql_unchecked(String, &[&dyn Param]) is the visible escape hatch,
// with the scanner's casts. Proven on rustc 1.99.1 (proofs.md, DJ3)
pub struct Sql<'a, P> { /* hidden pub: text: Cow<'static, str>, site: Option<&'static
    SqlSite>, params: P, borrows: PhantomData<&'a ()> */ }   // text(), site(), params()
pub struct SqlSite { pub file: &'static str, pub line: u32, pub column: u32 }
// One sql! query's values: implemented for flat tuples of 0 to 64 convert::Arg values;
// sql! refuses a 65th at compile time, naming the limit (DK6).
// Send + Sync (DK3): Sync so a &Sql held across an .await keeps the future Send, and Send
// so a Sql taken by value does, as Conn's entry points, declared + Send for every P, need
// under &impl Conn in a hook. bind() hands each value to query_typed_raw or a prepared
// statement from an array iterator, with nothing collected (64 values proven on rustc
// 1.99.1, DK6)
pub trait Params: Send + Sync {
    fn bind(&self) -> impl ExactSizeIterator<Item = (&(dyn tokio_postgres::types::ToSql + Sync), tokio_postgres::types::Type)> + Send;
    #[doc(hidden)] fn has_list(&self) -> bool { false }   // a value's Arg::is_list, for db.sql and db.raw
}
// The conversion layer (Defined in step 03, below) encodes a value bound through a field
// as that column's carrier where the value's own encoder doesn't take it (DG1): a narrower
// integer as the wider column's, f32 as float8, an instant (DateTime<Utc>, OffsetDateTime,
// Timestamp) on timestamp as its UTC wall time, a naive time (NaiveDateTime,
// PrimitiveDateTime) on timestamptz as UTC, IpAddr on cidr,
// String on json or jsonb as a text carrier cast to the column's type, each element alike
// for a list or an array. Sessions always run with TimeZone = 'UTC', sent through PgBouncer
// in transaction mode too (DJ2, step 12), and nothing overrides it (DH1, step 10; a
// `timezone` key is Error::Config, DI2), and the startup check refuses a
// pool whose session reports another zone (DI1, step 41), so raw SQL converts times as
// these encodings do. Step 03 freezes the
// layer's shape; step 13 builds the conversions and the refusal (R-1207, R-1208, T-0278)
// morm::convert: Arg, for Free(&v), Field::<T, V>::new(&v, carrier) and FieldList, the
// borrows a query holds (hidden is_list(), true for a Field holding a List); OwnedArg, for
// Owned<T, V> and OwnedList<T, V>, the values Changes and Condition keep

// Product::UK.<name>, and columns that are unique keys. Implemented for a unique
// column's Column type and for Key<M, K>, one per expression, partial or composite key
pub trait UniqueKey<M> { const CONFLICT: &'static str; }
pub struct Key<M, K>(/* marker */);

pub enum Patch<T> { Missing, Set(T) }
// A model field: #[model] takes T's nullability, and Default and new start it as
// OrDefault::Default, which new never takes. Step 17 gives it FromSql (a read is Set(v)),
// Serialize and Deserialize; a model's Serialize leaves its key out while it is Default, and
// a model's Deserialize reads a missing key as Default, and so does a #[morm::columns] set's
// (R-1301)
pub enum OrDefault<T> { Default, Set(T) }
// A view's field only: #[model] and #[morm::columns] refuse one, since a model reads every
// field and WriteOnly has no reader (R-1300)
pub struct WriteOnly<T>(/* private */);        // new(T); no Debug

pub struct Bits<const N: usize>(/* private [u64; N] */);
// What generic code needs from a mask of any size: implemented for every Bits<N> and ()
// (which panics on set). morm::groups! emits its mask as its own
// newtype over Bits<N>, not an alias, so a group from another groups! is a type error
// (proof 3)
pub trait MaskBits: Copy + Send + Sync + 'static { const EMPTY: Self; fn set(&mut self, bit: u16); fn has(&self, bit: u16) -> bool; }
pub struct Mask<M: Model> { global: M::Global, scoped: M::Scoped }   // EMPTY, global(), scoped()
// morm::groups! emits `G` as both a struct, one GlobalGroup<Mask> field per group, and
// `pub const G: G`, so one `use crate::groups::G;` brings in both, plus
// `impl GlobalGroups for G { type Mask = Mask; }`. #[model] fills Model::Global from the
// G in scope: `type Global = <G as GlobalGroups>::Mask;`, and each group's bit from
// `G.<name>`. A model that names no global group gets `type Global = ()` (proof 3, DF5)
pub trait GlobalGroups { type Mask: MaskBits; }
pub struct GlobalGroup<K> { /* bit */ }        // hidden const fn new(bit); const fn bit()
// What db.groups() takes: Mask<M> (works on M only), GlobalGroup<K>, Sudo (every group), and
// the app's mask, for which groups! emits `impl GroupMask for Mask {}`
pub trait GroupMask: Copy + Send + Sync + 'static {}

// Connection-like: db, a held connection, tx, db.extra_conn() or db.groups(..). Every query
// entry point is a provided method built on run, the internal one: a statement through the
// caches, each row to a sink while the connection is held; uncounted is the loop detector's
// flag (proof 11, DD, R-0785). Step 03's fix round froze the public ones (owner decision,
// "Step 03's questions"), each marked with the step that builds it; M is the one type a
// turbofish names, and a call that takes a column has none, M coming from the column (owner
// decision, "Step 03's API questions"). One returning a builder stores its arguments, and the
// builder's step adds its methods, how it runs and any typestate, as defaulted type
// parameters after these. No builder is awaited directly or implements IntoFuture: each ends
// in an inherent method returning impl Future<Output = Result<..>> + Send, so nothing is
// boxed, which the builder's step writes where its typestate allows, with what it returns:
// .run() for a write or statement (every insert, upsert, update and delete form, sql's
// statements, tx.lock); for a read .fetch(), .fetch_ref(), .fetch_json(), .fetch_raw(),
// .stream(), .stream_json(), .fetch_one(), .fetch_opt(), .fetch_val(), .exists(), .count(),
// .fetch_page() (select, raw, sql, get_all_by), .one() (get_q), .fetch() (load_related)
pub trait Conn: Send + Sync {
    fn tx(&self) -> Option<&Tx>;
    #[doc(hidden)]
    fn run<P: Params + ?Sized, S: RowSink>(&self, query: Query<'_, P>, sink: S) -> impl Future<Output = Result<S::Output>> + Send;
    fn get<M: HasPk>(&self, id: impl KeyArg<M::Pk>) -> impl Future<Output = Result<Option<M>>> + Send; // 15
    fn get_by<M: Model, T, Cap: cap::By, V: Fits<T> + ?Sized>(&self, column: Column<M, T, Cap>, value: &V)
        -> impl Future<Output = Result<Option<M>>> + Send;                                // 15
    fn get_where<'v, M: Model, T, Cap: cap::By>(&self, column: Column<M, T, Cap>, comp: &'static str,
        values: &'v [&'v dyn Fits<T>]) -> impl Future<Output = Result<Option<M>>> + Send; // 15
    fn get_all_by<'a, M: Model, T, Cap: cap::By, V: Fits<T> + ?Sized>(&'a self, column: Column<M, T, Cap>,
        value: &'a V) -> GetAllBy<'a, Self, M, T, Cap, V>;                                // 15
    fn get_q<M: Model>(&self) -> GetQ<'_, Self, M>;                                       // 15
    fn select<M: Model>(&self) -> Select<'_, Self, M>;                                    // 15
    fn raw<M: Model>(&self, query: impl AsSql) -> Raw<'_, Self, M, impl AsSql>;           // 16
    fn sql<Q: AsSql>(&self, query: Q) -> SqlQuery<'_, Self, Q>;                           // 16
    fn load_related<'a, M: Model, T, Cap: cap::By, P: Sync, K: Fits<T>, F: Fn(&P) -> K + Send + Sync>(
        &'a self, column: Column<M, T, Cap>, parents: &'a [P], key: F) -> LoadRelated<'a, Self, M, T, Cap, P, F>; // 16
    fn insert<'a, M: Hooks>(&'a self, row: &'a mut M) -> Insert<'a, Self, M>;             // 17
    fn insert_many<'a, M: Hooks>(&'a self, rows: &'a mut [M]) -> InsertMany<'a, Self, M>; // 17
    fn insert_stream<M: Hooks>(&self, rows: impl Stream<Item = M> + Send)                 // 17
        -> InsertStream<'_, Self, M, impl Stream<Item = M> + Send>;                       // futures_core
    // Upsert<.., L = ()> and UpsertMany: .update_only(columns) takes an UpdateOnly<M>, a tuple of 1 to
    // 12 columns that take .set(), never an array, and sets L to it
    fn upsert<'a, M: Hooks, U: UniqueKey<M>>(&'a self, row: &'a mut M, target: U) -> Upsert<'a, Self, M, U>;     // 19
    fn upsert_many<'a, M: Hooks, U: UniqueKey<M>>(&'a self, rows: &'a mut [M], target: U) -> UpsertMany<'a, Self, M, U>;
    // Writes by key take IntoKey too, so the hooks' Target holds M::Pk (owner decision, "Step 03's S3-2"),
    // and a reference converts as its value does: db.delete::<User>(&id) (owner decisions, "Step 03's
    // question 15" and "Step 03's question 16")
    fn update<M: Hooks + HasPk>(&self, id: impl KeyArg<M::Pk> + IntoKey<M::Pk>)
        -> Update<'_, Self, M, impl KeyArg<M::Pk> + IntoKey<M::Pk>>;                       // 18
    fn update_q<M: Hooks>(&self) -> UpdateQ<'_, Self, M>;                                 // 18
    fn update_each<'a, M: Hooks + HasPk>(&'a self, rows: &'a [M], columns: impl SetColumns<M>)
        -> UpdateEach<'a, Self, M, impl SetColumns<M>>;                                   // 18
    fn update_all<M: Hooks>(&self) -> UpdateAll<'_, Self, M>;                             // 18
    fn delete<M: Hooks + HasPk>(&self, id: impl KeyArg<M::Pk> + IntoKey<M::Pk>)
        -> Delete<'_, Self, M, impl KeyArg<M::Pk> + IntoKey<M::Pk>>;                       // 18
    fn delete_ids<'a, M: Hooks + HasPk>(&'a self, ids: &'a [impl KeyArg<M::Pk> + IntoKey<M::Pk>])
        -> DeleteIds<'a, Self, M, impl KeyArg<M::Pk> + IntoKey<M::Pk>>;                    // 18
    fn delete_by<'a, M: Hooks, T, Cap: cap::By, V: Fits<T> + ?Sized>(&'a self, column: Column<M, T, Cap>,
        value: &'a V) -> DeleteBy<'a, Self, M, T, Cap, V>;                                // 18
    fn delete_where<'a, M: Hooks, T, Cap: cap::By>(&'a self, column: Column<M, T, Cap>, comp: &'static str,
        values: &'a [&'a dyn Fits<T>]) -> DeleteWhere<'a, Self, M, T, Cap>;               // 18
    fn delete_q<M: Hooks>(&self) -> DeleteQ<'_, Self, M>;                                 // 18
    fn delete_all<M: Hooks>(&self) -> DeleteAll<'_, Self, M>;                             // 18
}
// morm::query holds the builders and what entry points take: KeyArg<K>, a value that fits key
// type K, or a tuple of them for a composite key (db.get::<Line>((1, 2))), with a hidden
// is_list(); hidden IntoKey<K>, a value that also converts to K (into_key(), and to_key() for a
// slice), for every IntoField<K> + Clone value and tuples element by element, so an i32 or an
// &i32 becomes an i64 key, an i64 no i32 key, and a List nothing; AsSql, a Sql or a &Sql;
// SetColumns<M>, one column that takes .set() or a tuple of up to 12, never an array,
// which is refused naming the tuple form, as UpdateOnly's refusal is (owner decision, "Step 03's
// questions 10 to 12"). morm implements them. Step 18's .set(column, v) takes v: IntoField<T> that
// also fits the field, as Changes::set does, so .set(F.price, &price) compiles
//
// Registering a value type (owner decision, "Step 03's question 16"): stable Rust can't have a
// blanket impl for every Into<T> value beside one for a reference to such a value, so the
// hidden IntoField<T> (into_field(self), and to_field(&self) where Self: Clone) is implemented
// once per value type, by the hidden macro morm::field_value!(T), converting with Into. The macro
// writes that bound as for<'m> Self: Clone, so a type that isn't Clone registers and converts by
// value; by reference it needs Clone, as any type does (owner decision, "Step 03's question 17").
// A generic type names its lifetimes, type parameters and const parameters in that order, then an
// optional where clause with the bounds on its declaration: field_value!(impl<T> W<T>),
// field_value!(impl<T> Json<T> where T: Serialize), field_value!(impl<const N: usize> Fixed<N>),
// field_value!(impl<'a, T, const N: usize> X<'a, T, N> where T: Clone) (review 3's S3-10).
// Beside those, morm has &W for every registered W, which copies or clones it, so a plain key
// allocates nothing; Option<V> for whatever Option<V> converts into with Into, so None names no
// type and None, Some(v), v, &v and &Some(v) all fit an Option field; and &str and &[T] for
// whatever they convert into, such as String and Vec<T>.
// A type that isn't registered, a List among them, isn't IntoField, and the error names the
// macro. Who registers:
//   step 03: i8 to i128, u8 to u128 and their NonZero forms, f32, f64, bool, char, String, Box<str>,
//     Cow<str>, Vec<T>, IpAddr, Uuid, Timestamp, Range<T>, OrDefault<T> and WriteOnly<T>
//   step 13: each type it adds (Decimal, Numeric, DateTime<Utc>, NaiveDateTime, NaiveDate,
//     NaiveTime, OffsetDateTime, PrimitiveDateTime, Date, Time, serde_json::Value), tested
//     by T-0334
//   step 56: each derive (TextEnum, PgEnum, PgDomain, PgComposite) registers its type, tested
//     by T-0335
//   a hand-written impl morm::SqlType (R-1218) adds the one line beside it, as the README says
//     (R-1296); without it the type can't be a key in a write by key or a .set value
pub struct Query<'q, P: ?Sized> { pub text: &'q str, pub params: &'q P, pub cache: Cache, pub uncounted: bool }
pub enum Cache { Statement, Shape, None }
pub trait RowSink: Send { type Output: Send; fn row(&mut self, row: Row) -> Result<()>; fn finish(self, rows: u64) -> Result<Self::Output>;
    // Step 15 (R-1309), defaulted for a sink that reads no model: run calls choose once per
    // prepare (or an unnamed run's first row) and keeps the Choice in the cache entry, and
    // chosen before the first row; false (another model's choice) makes run choose again
    #[doc(hidden)] fn choose(&self, columns: &[tokio_postgres::Column]) -> __private::Choice { .. }
    #[doc(hidden)] fn chosen(&mut self, choice: &__private::Choice) -> bool { true }
    // R-0716: a model's __LOOKUPS; None (raw SQL) has an unnamed run behind a pooler with the
    // caches off described and run in one transaction; and the table a model read names in errors
    #[doc(hidden)] fn lookups(&self) -> Option<&'static [&'static str]> { None }
    #[doc(hidden)] fn table(&self) -> &'static str { "" }
}
// Step 15, hidden: KeyArg<K> also has type Args<'s>: Params and args(&self, carriers) -> Args,
// each value as a convert::Field with its key column's carrier (from HasPk::__KEY), for one
// value or a tuple. And #[model] and #[view] implement __private::Reads (ORDER_BY; ITEMS, each
// read column's name, select-list source and read cast; from_row_at(row, at), for F.alias),
// __private::Borrowed (type Ref<'r>, the ProductRef; ref_from_row, ref_from_row_as) and
// __private::ColumnRead<T> on each F marker (ITEM; FIELD, the Rust field's name; type Ref<'r>;
// accepts; read, read_ref, read_as, read_ref_as at a position).
// Steps 16, 18, 20 and 22 may rely on them as written: a by-key statement (update, delete,
// get_for_update, tx.lock) binds its key through __KEY and KeyArg::args, as get does with
// __GET; a read of rows in M::SELECT's order (step 15's, a RETURNING of the same list) runs
// through run with __private::ModelRead<M>, and a read by name (step 16's raw::<M>, sql) with
// __private::ModelReadNamed<M>, so each gets R-1309's choice; a select list is built from
// Reads::ITEMS, so it keeps EA's read casts
pub struct Db { /* private */ }                // Conn
pub struct Tx { /* private */ }                // Conn, tx() is Some(self)
pub enum Isolation { ReadCommitted, RepeatableRead, Serializable }

// Transactions (proof 4, DA, DF2). Every option goes before the closure, on one prefix
// builder, and the closure is always last, because a postfix modifier needs a named or
// boxed future that isn't Send for a borrowing closure on stable:
//   db.transaction(async |tx| ..)
//   db.isolation(Serializable).retry(3).transaction(async |tx| ..)
// db.isolation(..), db.retry(n) and each per-transaction setting start a TxOptions, and
// they chain in any order
// Opening a pool and holding a connection (owner decision, "Step 03's questions 10 to 12"): a
// call with no options is a plain async fn (db.hold() a #[track_caller] fn returning the future,
// below), not a builder, so nothing is boxed; with options, a
// builder that isn't a future and ends in the verb itself, each ending returning
// impl Future<Output = Result<..>> + Send:
//   Db::options().min(10).max(90).connect_to(url).await?, or .connect() or .connect_as(name)
//   db.hold_options().on_connect(..).hold().await?
// Each builder's step writes its endings and options: step 10 .connect(), .connect_as(name),
// .connect_to(url), and .min(n) and .max(n), which set the pool's min and max as [pool] does
// (R-0333, R-0334), on ConnectOptions; step 11 applies them and writes .recycle_when(..); and
// step 12 .on_connect(..) on HoldOptions, applied by its .hold()
// Holding records where (owner decision, "Step 03's question 14"; R-0700): db.hold() and
// HoldOptions::hold() are ordinary functions marked #[track_caller] that return the future,
// unboxed and with no IntoFuture, since #[track_caller] does nothing on an async fn. Callers
// still write db.hold().await?; each hold keeps Location::caller() as HoldStat::created_at,
// at no run-time cost. This is decision 10's plain call in form, not a builder
impl Db {
    pub async fn connect() -> Result<Db>;                          // [database] and [pool], or MORM_POOL; step 10
    pub async fn connect_as(name: &str) -> Result<Db>;             // [pools.<name>]; step 10
    pub async fn connect_to(url: &str) -> Result<Db>;              // step 10
    pub fn options() -> ConnectOptions;
    #[track_caller]
    pub fn hold(&self) -> impl Future<Output = Result<Held>> + Send; // step 12
    pub fn hold_options(&self) -> HoldOptions<'_>;
    pub async fn release(&self, held: Held);                          // step 12: held.release()
    pub async fn transaction<F, T>(&self, f: F) -> Result<T> where F: AsyncFnOnce(&Tx) -> Result<T>;
    pub fn isolation(&self, i: Isolation) -> TxOptions<'_, Once>;
    pub fn retry(&self, n: u32) -> TxOptions<'_, Retry>;
    // and statement_timeout, lock_timeout, transaction_timeout(d: Duration) -> TxOptions<'_, Once>;
    // hidden confirmed_transaction(f), the internal transaction with confirmed commit
    pub async fn pool(&self, name: &str) -> Result<Db>;                // opens and checks it; step 11
    pub fn extra_conn(&self) -> ExtraConn<'_>;                        // a Conn; step 21
    pub fn groups<K: GroupMask>(&self, mask: K) -> Groups<'_, K>;     // a Conn; step 26
    pub fn sudo(&self) -> Groups<'_, Sudo>;                           // every group
    pub async fn close(&self);                                        // step 12, then 25
    pub fn pool_stats(&self) -> PoolStats;                            // step 11
    // Hidden accessors for morm's own tests, not public API (owner decision S10-4 (a)). Until
    // step 11, Db is step 10's interim one: the opened pool's resolved settings and one
    // connection opened at the call. Step 11 replaces that connection with the pool and keeps
    // __opened(), reading its pool's settings; __client() then checks a connection out of the
    // pool; step 14 moves the tests that read a session's settings, such as SHOW timezone, to
    // Conn::run and removes __client(). __limits() and __raise_generation() stay, for tests
    #[doc(hidden)]
    pub fn __opened(&self) -> &morm_core::config::Opened;   // step 10, kept by step 11
    #[doc(hidden)]
    pub async fn __client(&self) -> Result<__private::Pooled<'_>>; // step 10, pooled by 11, removed by 14
    #[doc(hidden)]
    pub fn __limits(&self) -> (u32, u32);                   // step 11: min and max as the pool runs them
    #[doc(hidden)]
    pub fn __raise_generation(&self);                       // step 11: what step 14's replace action does
    #[doc(hidden)]
    pub fn __runs(&self) -> Vec<u64>;                       // step 14: the connection each run used since the last call
    #[doc(hidden)]
    pub fn __opens(&self) -> Vec<(u64, Option<__private::Under>)>; // step 14: each open since, its read at open
}
pub struct ConnectOptions { /* private */ }   // fields from steps 10 (min, max) and 11
impl ConnectOptions {                         // and min, max and the verbs (step 10)
    pub fn recycle_when(self, rule: impl Fn(&ConnInfo) -> bool + Send + Sync + 'static) -> Self; // step 11
}
pub struct ConnInfo { pub queries: u64, pub age: Duration }   // non_exhaustive; recycle_when sees it; step 11
pub struct HoldOptions<'d> { /* db */ }       // fields from step 12
impl HoldOptions<'_> {
    #[track_caller]
    pub fn hold(self) -> impl Future<Output = Result<Held>> + Send; // db.hold() until step 12 applies the options
    pub fn on_connect<F>(self, setup: F) -> Self  // step 12: run on each connection the hold opens
    where F: for<'h> Fn(&'h Held) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'h>> + Send + Sync + 'static;
}
pub struct Held { /* private */ }             // Conn
impl Held {                                   // step 12
    pub async fn listen(&self, channel: &str) -> Result<()>;
    pub async fn notification(&self) -> Result<Notification>;
    pub async fn release(self);
}
pub struct Notification { pub channel: String, pub payload: String, pub process_id: i32 }
pub struct TxOptions<'d, R> { /* db, isolation, settings, R */ }
pub struct Once;                 // no retry: the closure runs once and may move or mutate captures
pub struct Retry(/* n */);       // with retry: the closure must be Clone
impl<'d> TxOptions<'d, Once> {
    pub fn retry(self, n: u32) -> TxOptions<'d, Retry>;
    pub async fn transaction<F, T>(self, f: F) -> Result<T> where F: AsyncFnOnce(&Tx) -> Result<T>;
}
impl TxOptions<'_, Retry> {
    // An attempt that could still be retried runs a clone; the last allowed runs the original.
    // A closure mutating a capture holds a &mut, which isn't Clone, so it doesn't compile
    pub async fn transaction<F, T>(self, f: F) -> Result<T> where F: AsyncFnOnce(&Tx) -> Result<T> + Clone;
}
// Both TxOptions impls also have isolation(..) and each setting, returning Self

// Inside a transaction (DH5). tx has every Conn query entry point, and these:
impl Tx {
    // A savepoint: released when the closure returns Ok, rolled back to when it returns an
    // error (R-0441). There's no TxOptions on tx: no tx.isolation(..) or tx.retry(n), so
    // both are compile errors, because the isolation level is fixed before a transaction's
    // first query, and a savepoint can't recover from 40001 or 40P01; an Error::SchemaChanged
    // inside it fails the whole transaction too: morm rolls the whole transaction back and sends
    // nothing more on it (R-0441)
    pub async fn transaction<F, T>(&self, f: F) -> Result<T> where F: AsyncFnOnce(&Tx) -> Result<T>;
    // Each setting is immediate, one SET LOCAL, and holds for the rest of the transaction,
    // through savepoints that are released; rolling back to a savepoint opened before it
    // undoes it, as Postgres does: tx.lock_timeout(d).await?. On 15 and 16,
    // transaction_timeout moves morm's client-side timer instead (R-0471)
    pub async fn statement_timeout(&self, d: Duration) -> Result<()>;
    pub async fn lock_timeout(&self, d: Duration) -> Result<()>;
    pub async fn transaction_timeout(&self, d: Duration) -> Result<()>;
    // set_config(name, (value cast to its own type)::text, true), for RLS
    pub async fn set_local(&self, name: &'static str, value: &dyn Param) -> Result<()>;
    pub async fn get_for_update<M: HasPk>(&self, id: impl KeyArg<M::Pk>) -> Result<Option<M>>;  // 20
    pub fn lock<'a, M: HasPk>(&'a self, ids: &'a [impl KeyArg<M::Pk>]) -> Lock<'a, M, impl KeyArg<M::Pk>>; // 22
    pub async fn advisory_lock(&self, keys: &[&str]) -> Result<()>;  // 22
    // With the outbox feature, step 27; E: serde::Serialize + Sync + ?Sized
    pub async fn emit<E>(&self, name: &'static str, event: &E) -> Result<()>;
    pub async fn emit_keyed<E>(&self, name: &'static str, key: &dyn Param, event: &E) -> Result<()>;
}

// Every hook has an empty default body, so an empty `impl Hooks` compiles away.
// #[model] emits an empty impl for every model, unless the model says #[model(hooks)];
// then #[morm::hooks] on the user's impl writes OVERRIDES, which has no default, so an
// impl without the attribute doesn't compile. #[morm::hooks] refuses a macro call among
// the impl's items and a hand-written OVERRIDES. Overrides<M> has no public constructor
// or constant and is typed by its model; the macros build it through a #[doc(hidden)]
// morm::__private::overrides(&[Hook::..]). Generic
// code asks M::OVERRIDES.has(Hook::..) and calls only those hooks (proof 5,
// DB, DF3)
pub struct Overrides<M: ?Sized>(/* private */);
pub enum Hook { Validate, PreInsert, PostInsert, ValidateChanges, PreUpdate, PostUpdate, PreDelete, PostDelete, AfterCommit }
// Hidden, step 09: #[model] implements __private::Rules for every model (RULES, CLEAN,
// CLEAN_BLOCKING; check_rules(&self, &mut ValidationErrors), clean(&mut self),
// clean_blocking(&mut self), all defaulted), the sum of its columns' FieldRules<T>, which it
// implements on each column's marker C in Column<M, T, C> (RULES, CLEAN, BLOCKING;
// check(&T, &mut ValidationErrors), clean(T) -> Result<T>), with CleanNow on every marker
// whose clean isn't blocking. check_field(column, &value, errors) and clean_field(column,
// value) reach one column's. Step 24 calls these: for an update's .set() and .apply(), only
// on the fields sent; in changes.set, whose C: CleanNow bound refuses a blocking field at
// compile time, while set_blocking runs C::clean off the async threads; and in the Rules it
// implements for each view, from its model's columns for the fields the view holds. min and
// max read a field through __private::Ruled and RuleBound: Rust's integers and floats, Decimal
// and Numeric in step 13
pub trait Hooks: Model + __private::Rules {
    const OVERRIDES: Overrides<Self>;
    fn validate(&self) -> Result<()> { Ok(()) }
    fn pre_insert(rows: &mut [Self], db: &impl Conn) -> impl Future<Output = Result<()>> + Send { async { Ok(()) } }
    fn post_insert(rows: &[Self], db: &impl Conn) -> impl Future<Output = Result<()>> + Send { async { Ok(()) } }
    fn validate_changes(changes: &Changes<Self>) -> Result<()> { Ok(()) }
    fn pre_update(changes: &mut Changes<Self>, target: &Target<Self>, db: &impl Conn) -> impl Future<Output = Result<()>> + Send { async { Ok(()) } }
    fn post_update(changes: &Changes<Self>, target: &Target<Self>, affected: u64, db: &impl Conn) -> impl Future<Output = Result<()>> + Send { async { Ok(()) } }
    fn pre_delete(target: &Target<Self>, db: &impl Conn) -> impl Future<Output = Result<()>> + Send { async { Ok(()) } }
    fn post_delete(target: &Target<Self>, affected: u64, db: &impl Conn) -> impl Future<Output = Result<()>> + Send { async { Ok(()) } }
    fn after_commit(event: Committed<Self>) -> impl Future<Output = Result<()>> + Send { async { Ok(()) } }
}
pub enum Target<M: Model> { Id(M::Pk), Ids(Vec<M::Pk>), Filter(Condition<M>), All }
// The by/any builder: Condition::new().by(M::F.a, v).any(M::F.b, list), AND-joined, each
// value bound through its field and owned, so a Target outlives its statement
pub struct Condition<M: Model> { /* private */ }
pub enum Change<'a, T> { Value(&'a T), Expr }
// An update's changes: set(column, value), value: IntoField<T> that fits the field, kept as T;
// set_expr(column), get(column), contains, remove, columns(), len(), is_empty()
pub struct Changes<M: Model> { /* private */ }
pub enum Committed<M: Model> {
    Inserted(Vec<M>),
    Copied { count: u64 },
    Updated { changes: Changes<M>, target: Target<M> },
    Upserted { inserted: u64, updated: u64 },
    Deleted { target: Target<M> },
}
pub enum Upserted { Inserted, Updated, Unchanged }
// db.upsert returns Upserted; db.upsert_many returns counts

// #[non_exhaustive]; each variant's fields are fixed, so a user's crate can build one
pub enum Error {
    Unique { constraint: String, field: Option<&'static str> },
    ForeignKey { constraint: String },
    NotNull { column: String },
    Check { constraint: String },
    Serialization, Deadlock, LockTimeout,
                                               // Serialization also: a FATAL 40001 recovery conflict on a hot standby that
                                               // ended the connection inside a transaction, before COMMIT (SG, step 20)
    TransactionTimeout, TransactionAborted, CommitUnknown, NestedConnection,
    PoolerMode { feature: &'static str },      // what was asked for
    NotFound, EmptyPatch, Conflict,
    Forbidden { field: Option<&'static str> }, // None: the whole model
    Validation(Box<ValidationErrors>),         // FieldError { field, code, message }
    PoolBusy,
    PoolClosed,                                // after db.close() (step 12)
    ConnectionLost { recovery_conflict: bool },
                                               // ConnectionLost on a held connection names a recovery conflict when one ended it (SG, step 12)
    ReadOnly,
    OutOfRange { field: Option<&'static str> },
    InvalidText { field: Option<&'static str> },
    ListOutsideComp { call: &'static str },    // a List where one value is bound, before anything is sent
    InvalidQuery { call: &'static str, message: Cow<'static, str> },  // a call written wrong, before anything is sent: an unreadable
                                               // .q() fragment, Alias::read without the prefix's columns, a None key, a negative limit (step 15)
    InvalidOrder, InvalidCursor,
    Decimal { field: Option<&'static str> },
    SchemaChanged,                             // a stale statement or session inside a transaction or on a held connection, after a type swap
                                               // or a column type change, or, with no schema change, a cached statement's 0A000 on a
                                               // search_path switch or its 22P02 from enum_in for a bad enum value (R-1245's first and
                                               // second rows); inside a transaction it fails the whole transaction, a savepoint's
                                               // included (R-0441); recognised by SQLSTATE with the routine, an identifier or an
                                               // untranslated elog message, never translated text (SC, R-1245): 0A000, the three plpgsql
                                               // 42804 routines, XX000 cache lookup, and 22P02 from enum_in naming a _morm_retired_ type
                                               // or from any cached statement (proofs 14 to 17). Returned when the next
                                               // attempt may succeed: where morm repaired something for it (a statement evicted, a pending
                                               // entry made, or a connection discarded or marked for replacement), or, behind a pooler, a result couldn't be read (R-1317); behind PgBouncer on a
                                               // session-class failure outside the cool-down (row D2), whose next attempt may reach another server
                                               // session; on the transient XX000 "could not open relation with OID", which doesn't repeat;
                                               // and behind PgBouncer with pending entries off, on row D1. Otherwise the server's error is
                                               // returned as Error::Postgres, so .retry(n) stops (the stale-session machine, MA, MB, EQ3)
    UnknownEnumValue { type_name: &'static str, label: String },  // a label this binary's enum doesn't have
    SchemaMismatch(Box<[SchemaFinding]>),      // check_schema's findings, from a pool's start or db.check_schema(), each naming the table, column, both definitions and what's wrong; or a column whose type an
                                               // unnamed run can't read behind a pooler (R-0716)
    Config { message: Cow<'static, str> },     // naming the setting
    Connect(Box<tokio_postgres::Error>),
    ServerTooOld { version_num: u32 },         // the server's server_version_num, below 150000
    Postgres(Box<tokio_postgres::Error>),      // any other database error
}

// Types, before step 13 adds their encodings
pub struct Timestamp { /* private: microseconds since 1970-01-01 00:00:00 UTC */ }  // from_unix_micros, unix_micros;
                                               // Default is the epoch, what a db_set field holds until inserted (S4-2)
pub use uuid::Uuid;
pub enum Range<T> { Empty, Bounds { lower: std::ops::Bound<T>, upper: std::ops::Bound<T> } }
// #[non_exhaustive], Default, Clone, Eq; every counter the plan names, each filled by its step:
// R-0647 (11): wait_time: Duration (total), busy, idle, waiting, size: usize;
// R-0700 (12): holds: Vec<HoldStat>, oldest first, its length R-0647's holds;
// R-0474 (22): deadlocks, retries, lock_timeouts, nested_connection_errors: u64;
// R-0515 (27), with the outbox feature: outbox_pending, outbox_failed: u64,
//   outbox_oldest_pending_age: Option<Duration> (None before a poll or with none pending);
// SD, MA, MB (11, 14): replaced_stale_generation, stale_statements, pending_unnamed_direct,
//   pending_unnamed_pooler, stale_epochs, stale_replacements, pool_actions_taken,
//   pool_actions_deferred, salts_added, markers_adopted: u64; pending_entries,
//   cool_down_entries: usize; marker: Option<String>; and the four stale-session settings in
//   force (R-1262): stale_cooldown: Duration, stale_cooldown_max: usize, stale_pending_expiry:
//   Option<Duration> (None when off), stale_pending_max: usize
pub struct PoolStats { .. }
// #[non_exhaustive], Clone, Eq: age: Duration; created_at: &'static std::panic::Location<'static>,
// the file, line and column of the db.hold() or HoldOptions::hold() call (question 14)
pub struct HoldStat { .. }
```

The `morm-core` and `morm-macros` items are listed in the table below, each in its module; a `#[non_exhaustive]` struct there gets its fields from the step named.

## Defined in step 03

These are shared by steps that can run side by side, so step 03 froze each before any of them starts. An entry point or `morm-core` function a later step fills in panics with `unimplemented!("step NN")`; that step removes it.

| Item | Lives in | Shared by |
|---|---|---|
| `Db`, `Tx` and every `Conn` entry point, with the types they take and return, and opening a pool and holding a connection | `morm` and `morm::query`: transactions, settings, `set_local` and `get_for_update` step 20, `run` step 14 on `Db`, 17 on `Tx` and 12 on `Held`; the rest as marked above | All runtime steps |
| `Changes<M>` | `morm::Changes` | Updates, hooks |
| The `by`/`any` filter builder | `morm::Condition` | Reads, updates |
| The internal query entry point, which runs SQL through the caches. It can carry a "don't count this" flag for the loop detector, so step 45's exclusions (R-0785) need no signature change (proof 11, DD). Behind a pooler with the caches on, the text it prepares for a cached statement carries the statement generation's marker (SD) | `Conn::run`, with `morm::{Query, Cache, RowSink}` (hidden), on step 11's hidden `morm::__private::Pooled`: `start()` gives the client for one statement, `finished(result)` takes its result; every `run` maps a statement's error through `__private::pg_error` | Pool, statements, every query step |
| Macro field IR: the parsed form of `#[model]`, `#[col]`, `#[view]` and `#[morm::columns]` | `morm-macros`'s `ir` module | All model steps |
| The conversion layer between a field and its column | `morm::convert`, `Fits` and `FitsList` impls; step 13 builds the conversions | Models, types, reads, writes |
| Registering a value type, so a write by key and `.set` take it by value or by reference (owner decision, "Step 03's question 16") | hidden `morm::query::IntoField<T>` and `morm::field_value!(T)`; step 13 registers the types it adds, step 56's derives theirs | Types, derives, updates, deletes |
| `SqlType`, the trait that gives a column and a free parameter its cast, carrier and the column types it carries without loss (DH2, DH3), and, for an enum, its labels as a constant; `Param`, `Fits`, `FitsList`, `Sql<'a, P>` and `Params` | `morm` | Models, types, statements, reads, writes, manifest |
| The cast-name function: a column type to its cast, with no length, precision or scale (`char(n)` to `bpchar`, `bit(n)` to `varbit`), which `#[model]` and `sql!` call at compile time | `morm_core::cast::cast_name`, step 13 | Macros, types, statements, `check_schema` |
| `ModelMeta`, the metadata every model emits | `morm_core::meta` | Models, manifest, migrations |
| The name function, with the 63-byte rule, for each `NameKind`: `Unique`, `Index`, `ForeignKey` and `NameKind::Check` (`__CHK_`, R-0326's name, added by step 04's fix round) | `morm_core::names`: `fit_name` and `object_name`, step 06 | Macros, migrations |
| The connection budget function, implemented in step 11 | `morm_core::budget`, fields from step 11 | Pool, `doctor`, `size` |
| `Timestamp`, re-exported `Uuid`, `Range<T>` as types | `morm` | Bases and inference, before `types` adds their encoding |
| The internal transaction with confirmed commit, implemented in step 17 for `insert_many` and chunked paths, before `db.transaction` exists | `Db::confirmed_transaction` (hidden) | Inserts, updates, upsert, transactions |
| `PoolStats`, with every counter the plan names, as listed above: the pool's wait time and busy, idle and waiting connections (R-0647), each hold with its age and where it was created (R-0700), deadlocks, retries, lock timeouts and `NestedConnection` errors (R-0474), the outbox's pending, failed and oldest-pending age (R-0515), connections replaced for a stale generation, stale statements and pending statements run unnamed, straight to Postgres and behind a pooler, the stale-session machine's epochs started, stale-driven replacements, pool-wide actions taken and deferred, salts added and markers adopted, the sizes of the pending and cool-down tables, the four stale-session settings in force, and the pool's current marker, `g<n>` or `g<n>.<salt>` (SD, MA, MB) | `morm::PoolStats`, `morm::HoldStat` | Pool, hold-pooler, locks, outbox, telemetry |
| The internal warning sink: stderr now, `tracing` when enabled | `morm_core::warn` | Every step that warns |
| Expansion layout: `#[model]` calls one module per feature, so model steps add a module and don't edit one shared function. `model_core` takes two hooks from the features: each feature's column constraints, which it collects from every feature into the metadata's `constraints`, and the row reader each of `Model`'s readers calls per field, which one feature gives (type inference's). A field's column type and `F`'s casts come from `SqlType` and `morm::__private::Probe`, which a step extends in `morm` | `morm-macros`'s `expand` module | Model steps, `manifest`, `rolling` |
| The config structs | `morm_core::config`, fields from step 10; `Lint`, `[lint]`, from step 31 | `morm`, `morm-migrate`, `morm-admin` |
| The SQL text scanner, which renumbers each `$n` in a fragment and writes its cast as `($n::cast)` (DH2) | `morm_core::scan`, step 14 | Statements, `sql!` |

`Op`, the typed migration operation, is defined in step 30. Migration steps run one at a time, so it needs no earlier freeze.

## Groups (step 08)

What step 08 built beyond "Shared types", for step 26 to build on; proof 3 has the sizes.

- **`morm::groups!(a, b, ..)`** emits `pub struct Mask(pub Bits<N>)`, `N` the fewest words for `sudo` (bit 0) and the listed groups in order, deriving `Clone, Copy, PartialEq, Eq, Hash, Debug`, with `MaskBits`, `GroupMask`, `Default`, hidden `MaskOps`, `new()`, `with(GlobalGroup<Mask>)`, `contains(GlobalGroup<Mask>)`, `from_names(names) -> Result<Mask, UnknownGroup>`, `From<GlobalGroup<Mask>>`, `|` with a `GlobalGroup<Mask>`, a `Mask` or a `morm::Mask<M>` (giving `Mask<M>`), and hidden `TakesGlobal<Mask>` for `Mask` (sets bits) and `()` (sets none). `G` is the struct and `pub const G: G` with `impl GlobalGroups`, plus `G::from_names` (the same call) and hidden `G::__morm_mask(&self, &[u16]) -> Mask`, `G::__morm_bit(&str) -> Option<u16>` and one `IsGlobal` constant `G::<group>` per group, how `#[model]` catches a scoped name hiding a global one. A group's name is a plain identifier, not `sudo` (always there), `from_names` or `__morm..`. Each kind holds at most 65,536 groups, since a bit is a `u16`: the only bound (R-0285).
- **`Mask<M>`** adds `new()`, `with(impl Into<Mask<M>>)`, `intersects(&Mask<M>)`, `from_names(names) -> Result<Self, UnknownGroup>`, `Default`, `Copy`, and `PartialEq`, `Eq`, `Debug` when its parts have them; `From<GlobalGroup<K>>` where `M::Global: TakesGlobal<K>`; `|` with anything `Into<Mask<M>>`; `GlobalGroup<K> | Mask<M>`, and `GlobalGroup<K> | GlobalGroup<K>` giving `K`; hidden `__from_parts(global, scoped)` and `__with_global(&K)`. `Bits::__from_bits(&[u16])` is a hidden const constructor.
- **A model's mask types:** `Global` is the app's `Mask` when the model or a field names a global group, else `()`; `Scoped` is `Bits<N>` for its scoped groups, else `()`. A model with scoped groups needs `G` in scope (owner, step 08's question 1 (a)); one with no groups needs none. On a `()` `Global`, a global group in `with` or `|` is taken and sets nothing; with scoped groups, as its name is in `from_names`; with no groups, `from_names` takes only `sudo`.
- **`morm::UnknownGroup`** (`name()`, `Display`, `Error`) is `from_names`'s error, not a `morm::Error` variant (owner, question 2 (a)). `Mask::<M>::from_names` takes `M`'s scoped names and the app's global ones; `sudo` works on every model, and a model with no groups refuses every other name, its message saying why.
- **Per model and view:** `groups()`, `group_fields(&str)`, and with scoped groups `Model::G.<group>`, a `Mask<Model>` each (hidden type `__<Model>Groups`). The hidden `__private::ModelGroups` table: `HAS_GROUPS`; `GROUPED_FIELDS`, the grouped fields by field name in field order, a grouped `#[col(flatten)]` field one entry for all its set's columns; `GROUPED_MASKS`, one `Mask<Self>` each; `scoped_bit(&str) -> Option<u16>`; `global_bit(&str) -> Option<Option<u16>>`, `Some(Some(bit))` for a global group `Global` holds, `Some(None)` for one it holds no bit for (and `sudo` on a model with no groups), `None` for an unknown name. Hidden `field_open(&Mask<M>, field) -> bool` is R-0273's rule; a field not in the table is open.
- **A view is its own `Mask<View>` type**, with its model's `Global` and `Scoped`, so a `Mask<Model>` isn't a `Mask<View>`; whether a model's mask works on its views is step 26's to settle.

## Between `morm-mgr` and `morm-admin`

Registration is proven in `proofs.md`, proof 10: `#[model]` calls a `macro_rules!` that `morm` defines under `cfg(morm_mgr)` and `cfg(not(morm_mgr))`, so user crates never see the cfg, and `morm-mgr` names each crate with models as `use <crate> as _;`, because a crate only listed in `Cargo.toml` is dropped with its models.

Step 28's interface, which `sql!` (step 45) and managed objects (step 35) register through:

- `morm::__morm_register!` (hidden), arms `model Type`, `query PATH` (a `morm_core::meta::QueryMeta`, with `ParamMeta`s) and step 35's `object`; under the cfg a model or query in a binary crate is a compile error.
- `morm::__private::mgr_main(env!("CARGO_MANIFEST_DIR"))`, `morm-mgr`'s `main`; without the cfg it exits with `morm_core::manifest::NO_CFG_EXIT`.
- `morm_core::manifest`, format 1: keys `format`, `mgr_dir`, `models`, `extensions`, `queries`, and step 35's `objects`; a column's keys hold step 31's `secret` and `decimal` flags. The reader refuses a missing, unknown, repeated or mistyped key.
- `morm-admin` writes `morm-mgr`'s crate list between its `Cargo.toml`'s `# morm-admin: crates` and `# morm-admin: end of crates` lines and in `src/crates.rs`, which `main.rs` includes; it builds in `<target>/morm-mgr/<workspace key>/` and refuses a manifest whose `mgr_dir` isn't this workspace's.

`morm-mgr` prints one JSON manifest: `format`, then models (table, schema, columns, types, nullability, defaults, flags, indexes, constraints, enum labels, `was` hints, comments), managed objects, extensions, and registered `sql!` queries, each with its text, file and line, and for each parameter its number, kind (field, field list or free), cast, model and column, and its `${..}` source (DH2). Step 28 defines it, in `morm-core`. Everything else reads it, and it's versioned by `format`.

## `morm-admin` layout

Each command is its own module, registered in one table, so steps adding commands don't edit the same code. Step 31 creates this dispatcher. It uses no CLI framework. A command takes a `cli::Context`, whose config loads when the command first asks for it, so an explicit help request (`--help`, `-h`, `help`) works beside a broken `morm.toml`.

Every command that reads `[migrations] dir` resolves a relative one, a relative `MORM_MIGRATIONS_DIR` too, with `cli::migrations_dir`: against the folder of the `morm.toml` that was loaded, the file `MORM_CONFIG` names or the current directory's, and against the current directory when none was loaded. It never asks cargo, so `migrate`, `rollback`, `status` and `purge` resolve it on a production host with no Rust toolchain (step 33). A `MORM_CONFIG` naming the workspace root's `morm.toml` finds the same folder from any member's folder. A command that says the folder names it in full (step 31's review 1, S31-7, and review 2, S31-17).

## Approved key decisions

These are context for every step. Details live in the step files.

### 

**R-0001** A complete re-engineering of morm in Rust: define PostgreSQL models in code, track them with rock-solid up and down migrations, and write queries in plain SQL. There is no extra query language. This is a new design, not a port. python-morm is a reference for what real projects need, and nothing is kept just for compatibility.

- **R-0002** **Repo:** `biggaloy/rust-morm`
- **R-0003** **Crates:** `morm`, `morm-macros`, `morm-migrate`, `morm-admin`.
- **R-0004** **Database:** PostgreSQL 15 and later only.
- **R-0005** **Naming:** everything in the project uses the `morm-` prefix.

### Goals (in priority order)

- **R-0006** **Highest raw performance:** minimal work per query; everything that can be decided at compile time is.
- **R-0007** **Lowest memory footprint:** no per-row overhead, no unnecessary allocations, few dependencies, small binary, few Postgres connections.
- **R-0008** **Rock-solid up and down migrations:** proven before they're written, checked when they run, recoverable from any failure.
- **R-0009** **Hard to misuse:** the cheap, correct way is the obvious way, and costly mistakes fail at compile time or in tests.
- **R-0010** **morm's ergonomics:** models in code, automatic migrations, raw SQL for queries.

**R-0011** Non-goals: other databases, a query language that replaces SQL, runtime reflection, automatic or lazy relation loading, implicit soft-delete filters, automatic change tracking.

### Key decisions

| ID | Topic | Decision |
|---|---|---|
| R-0012 | Driver | `tokio-postgres` |
| R-0013 | Pool | `morm::Pool`: the `deadpool` core crate with our own connection manager. Dynamic size, one exclusive checkout per query |
| R-0014 | Configuration | `morm.toml`, shared by the app and `morm-admin`, so settings need no Rust |
| R-0015 | Long-running work | Jobs and crons use the pool normally. `db.hold()` is only for session state |
| R-0016 | Deadlocks and commits | Commits are confirmed, a second connection on a task is refused, pool and lock waits are finite, and single statements retry once on a reported deadlock (section 8) |
| R-0017 | Statement cache | Two bounded per-connection LRUs: `statement_cache` for compile-time SQL, `shape_cache` for SQL built at runtime, so a client's choice of fields can't evict fixed queries. `query_typed` for dynamic SQL and overflow |
| R-0018 | Connection | Unix socket by default (`host=/var/run/postgresql`), the lowest latency and allows peer auth. TCP also supported |
| R-0019 | TLS | Optional cargo feature `tls` (rustls) of `morm`. Not compiled in unless enabled. Compiling it in costs binary size and build time; RAM and CPU are only spent on connections that use TLS. `morm-admin` and `morm-migrate` always carry rustls (R-1285, R-1286), and the `morm-mgr` package `init` creates turns `tls` on (R-1287), which, as a member of the app's workspace, gives the app's own `morm` `tls` too in a build that includes it, such as `cargo build --workspace`, but not in a build of the app alone, such as `cargo build -p <app>` |
| R-0020 | Default primary key | `bigint GENERATED BY DEFAULT AS IDENTITY` (`base = "common"`), the fastest and smallest. Same size and speed as `bigserial`, and the app role needs no separate sequence grant |
| R-0021 | Alternative primary key | UUIDv7 (`base = "common_uuid"`), generated in the app or by Postgres 18's `uuidv7()`. For ids in public URLs and offline clients |
| R-0022 | Custom primary key | `base = "bare"`: no columns added; you define your own single, composite, or no PK |
| R-0023 | Base models | Built-in `common`, `common_uuid`, `pk_only`, `pk_uuid_only`, `bare`, plus your own with `#[morm::base]` |
| R-0024 | Change tracking | None. There is no `save`. Updates name their columns, and never load a row first |
| R-0025 | Rows | Plain structs with public fields and zero per-row overhead |
| R-0026 | Field access control | Views at compile time, groups at runtime. Global groups mean the same everywhere and apply to fields and whole models; model-scoped groups apply to one model's fields. `sudo` is a built-in global group |
| R-0027 | Validation | One mechanism: declarative rules and `clean`, generated inline, run only on write |
| R-0028 | Hooks | Trait with zero-cost default methods. Update and delete hooks receive only what the statement contains |
| R-0029 | JSON | Direct from a row, with no intermediate `Value` or map. Postgres-built JSON also available |
| R-0030 | Production migrations | Forward only by default. A database is treated as production until marked otherwise, and `revert` undoes a migration with a new forward migration |
| R-0031 | Reliable events | A built-in transactional outbox: `tx.emit` saves an event with the data, and a worker delivers it at least once |
| R-0032 | Migration source of truth | Models and chain replayed in scratch databases, compared through the Postgres catalog. No snapshots |
| R-0033 | Admin | One tool, `morm-admin`, for everything administrative |
| R-0034 | Rust edition / MSRV | 2024 edition; MSRV 1.99.1, the current stable. Moves up to the latest stable until the first release |
| R-0035 | Decimal | `numeric` maps to `Decimal` where it fits exactly and to `morm::Numeric` otherwise. Values are never silently rounded |
| R-0036 | Names | morm's `__UNQ_`, `__IDX_`, `__FK_` convention, shortened with a hash at Postgres's 63-byte limit |
| R-0037 | License | BSD-3-Clause (same as python-morm) |
