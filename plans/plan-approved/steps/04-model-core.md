# Step 04: `#[model]`, names and types

- **Phase:** Models
- **Depends on:** 03
- **Can run beside:** 10, 11, 12
- **Crates:** `morm-macros`, `morm`, `morm-core`
- **PR approval:** CI and an independent review

Read `../rules.md`, `../contracts.md`, this file and the sections under "Reads" first, and nothing else. Everything needed for this step is in those.

## Reads

Besides `../rules.md`, `../contracts.md` and this file, a session for this step, and its review, reads only these sections, each from the heading that starts as named to the next heading, or for an INDEX Decisions entry, that entry:

- `../proofs.md` › 8. Upsert conflict targets: pass, with a refinement

Every other owner decision in INDEX's Decisions that binds this step is already written into this file's text (`tools/decisions_by_step.md` shows how that was checked).

## Goal

Generate everything a model needs at compile time, with no runtime cost, from a plain struct.

## Deliverables

- `#[model]`, every struct and field option assigned here, `F`, generated SQL constants, `Default`, `new`, `HasPk`
- Name rules, `db_set` with its loud README notice, `flatten` with `#[morm::columns]`, metadata for each model

## End-to-end check

A model using every option assigned here expands to the expected SQL and metadata, and each compile-time rule is proven with `trybuild`.

## Out of scope

- Types and decoding (step 05)
- Indexes and bases (step 06)
- A column's `check` and the names of generated constraints and indexes (step 06)
- Reading an `OrDefault<T>` field from a row, and its `Serialize` and `Deserialize` (step 17)
- Running queries through `db`

## Requirements

Copied word for word from the approved plan. Every ID must end with a test tagged with it, as `rules.md` describes. Section references such as "section 8" mean the frozen `plans/rust-morm-plan.md`; everything a step needs is copied here or in `contracts.md`.

### Models

**R-0119**

```rust
use morm::{model, Timestamp};

#[model(
    table = "products",
    base = "common",                 // adds id (identity bigint pk), created_at, updated_at
    ordering = "name, -price",       // default ORDER BY
    was = "items",                   // rename hint: table used to be called "items"
    hooks,                           // this model implements Hooks itself
    extensions = "pg_trgm",
    indexes(
        index(cols = "vendor_id, sku", unique),
        index(cols = "name", using = "gin", ops = "gin_trgm_ops"),
        index(cols = "vendor_id", filter = "deleted_at IS NULL"),
    )
)]
pub struct Product {
    #[col(fk = Vendor::id, on_delete = "cascade", index)]
    pub vendor_id: i64,

    #[col(sql = "varchar(64)", len = "1..=64")]
    pub sku: String,

    #[col(sql = "varchar(255)", was = "title", clean = "trim_name")]
    pub name: String,

    #[col(sql = "numeric(12,2)", default = "0", min = 0)]
    pub price: rust_decimal::Decimal,

    #[col(default = "0", min = 0)]
    pub stock: i32,

    #[col(default = "true")]
    pub active: bool,

    pub attrs: Option<serde_json::Value>,          // jsonb, nullable

    #[col(expr = "price * stock", sql = "numeric")]  // computed in SELECT, not stored
    pub stock_value: rust_decimal::Decimal,

    pub deleted_at: Option<Timestamp>,
}
```

### Models / Table and column names

**R-0120** Generated SQL always quotes every table and column name, so reserved words like `order` and `type` work as they are.

**R-0121** **Names are lowercase only.** Postgres folds unquoted names to lowercase but keeps quoted ones exactly, so `userID` in hand-written SQL means `userid`, while `"userID"` is a different column. With lowercase names, quoted and unquoted always match, and the trap can't happen.

- **R-0122** An uppercase letter in `table` or `name` is a compile error. The defaults are already lowercase snake_case.
- **R-0123** morm can't treat everything as lowercase, because `"userID"` and `userid` are separate names in Postgres, and folding one would point at a column that doesn't exist.
- **R-0124** `keep_case` is the exception for existing tables, as in `#[col(name = "userID", keep_case)]`.
- **R-0128** A table or column name over 63 bytes is a compile error, because Postgres would silently cut it.

### Models / Struct options (`#[model(...)]`)

| ID | Option | Meaning |
|---|---|---|
| R-0145 | `table` | table name (default: snake_case of the struct name); lowercase only unless `keep_case` is set |
| R-0146 | `keep_case` | allow uppercase in an existing table's name |
| R-0149 | `ordering` | default sort, `-` prefix for descending |
| R-0150 | `was` | previous table name (rename hint for migrations) |
| R-0156 | `no_default` | don't generate `Default` |

### Models / Field options (`#[col(...)]`)

| ID | Option | Meaning |
|---|---|---|
| R-0160 | `sql` | SQL type; inferred from the Rust type when omitted |
| R-0161 | `default` | SQL default expression |
| R-0163 | `pk` | primary key (with `base = "bare"`; several fields make a composite PK) |
| R-0166 | `not_null` | `Option<T>` field that is still NOT NULL in the DB (filled by a default) |
| R-0168 | `expr` | read-only computed column; excluded from writes and migrations |
| R-0169 | `flatten` | embed a reusable column set: the nested struct is declared with `#[morm::columns]`, and a `#[col(flatten)] shipping: Address` field embeds its columns, each named `<field>_<column>` (`shipping_city`) and reached as `F.shipping.city`. Each prefixed name goes through the 63-byte, lowercase and one-name-per-column checks, so two embeddings of one struct don't collide. Beside `flatten`, `name = "<prefix>"` names the columns `<prefix>_<column>` instead, the prefix going through the same name checks, and `was = "<old field>"` is the rename hint for the prefix the columns had, the field's old name or its old `name`: each column's previous names are `<old field>_<column>` and its set's own `was` under the old prefix and the new |
| R-0170 | `generated`, `identity` | generated column, identity column. A generated column is never written |
| R-0173 | `deprecated` | removes the field from reads and writes while the column remains (rolling deploys) |
| R-0179 | `help` | description, used in schemas; defaults to the field's `///` doc comment |
| R-0180 | `auto_now` | set to `now()` on every update |
| R-0181 | `db_set` | Postgres always sets it on insert: the field's value is ignored, and the result is filled in place. Bases set it on `created_at` and `updated_at` |
| R-0183 | `name` | column name override, for example `type_` with `name = "type"`; lowercase only unless `keep_case` is set |
| R-0184 | `keep_case` | allow uppercase in an existing column's name |
| R-0185 | `was` | previous column name (rename hint) |

### Models / Plain structs, no `save`

**R-0209** There is no `save`. It would force either change tracking or full-row writes, and both are costs nobody asked for. Models are plain structs with public fields, and rows carry **zero** extra bytes.

**R-0210**

```rust
let mut p = Product { vendor_id: 1, sku: "A-1".into(), name: "Lamp".into(), ..Default::default() };
db.insert(&mut p).run().await?;  // fills id and timestamps in place
```

- **R-0211** `p.price = dec!(34)` is allowed, because it only changes your local copy. Nothing reaches the database without an explicit `update`.
- **R-0212** **Forgotten required fields:** `..Default::default()` hides them, so `no_default` removes `Default` when you want the compiler to insist. `Product::new(...)` takes required fields as arguments.

### Models / Generated per model

- **R-0214** compile-time SQL constants (`SELECT`, `GET`, `INSERT`, `DELETE`, `RETURNING`, `ORDER BY`)
- **R-0216** `Product::F.<field>`: typed, quoted column references, checked at compile time
- **R-0218** `Default` (unless `no_default`), `Product::new(...)`, `Debug`, `Serialize`. `Deserialize` only as described in section 5
- **R-1300** **A model has no write-only field.** A model reads every field, and `morm::WriteOnly<T>` has no reader, so `#[model]` refuses a field written as one, alone or inside `Option` or `OrDefault`, and `#[morm::columns]` refuses one on a set's field, with an error saying a write-only field belongs in a view, whose `read_hide` makes one.
- **R-0223** schema metadata, compiled only into `morm-mgr`, with no model list to maintain

### Reading and writing / Insert and update

- **R-0367** **A non-`Option` field is always sent,** so generated `Default` and `new` must agree with its SQL default, or `active: bool` with `default = "true"` would quietly insert `false` through `..Default::default()`. The macro reads literal defaults (numbers, `true`, `false`, quoted strings) into `Default`. A quoted string is read only on a column type that keeps text as written: `text`, `citext`, `json`, `varchar` and `bpchar` with no length, and `char(n)` and `varchar(n)` under R-0775's check; with no `sql`, the column is the type the field's Rust type maps to, and where `Default` and `new` hold the string, a compile-time check requires it to be one of the first five. On any other type in `sql`, such as `jsonb`, `bytea`, the one-byte `"char"`, a type morm doesn't know (`hstore`) or a domain, Postgres may rewrite the text on the way in, so a quoted default there counts as a non-literal one. A quoted string goes through morm's hidden `DefaultText`, which only morm's text types implement (`String`, `&str`, `Box<str>` and `Cow<str>`), so on a type that reads text as something else, such as `serde_json::Value` (a JSON string) or `Vec<u8>` (`bytea` decodes `'\x41'` to one byte), one `Default` and `new` would hold is a compile error. A number goes through morm's hidden `DefaultLiteral`, which Rust's integer and float types implement, so it reaches any type that implements it, and one the type can't hold exactly is a compile error; a float holds the literal rounded to its nearest value, and Postgres rounds it to the column's float, so for a float one past its range, or so small it would be zero, is the compile error, and so, on a column of the other float (an `f32` on `double precision`), is one whose nearest `f32` and nearest `f64` differ. A non-literal default such as `gen_random_uuid()` on a non-`Option` field is a compile error, unless the field is `db_set`, the model has `no_default`, or it's written as `Option<T>` with `not_null`, or as `morm::OrDefault<T>`, whose `Default` state sends nothing. morm's wrapper `OrDefault<T>` takes `T`'s nullability; `Default` and `new` start it as `OrDefault::Default`, and `new` never takes it as an argument. A literal they don't hold (on an `Option`, however spelled, `OrDefault` or `db_set` field) must still be of its column's kind: a bare number on a numeric column, `true` or `false` on `boolean`, quoted text on neither; a type morm doesn't know takes any. An integer one, written in decimal (`100000`, `-1`, `1e10`), must also be within its `int2`, `int4` or `int8` column's range and within its integer type's range, which the column's range CHECK holds it to (`-1` on `Option<u8>`, `0` on a `NonZero*` type); one with digits after the point is left to Postgres, where an integer column rounds it, and on a `numeric` column the range CHECK refuses the row if a fraction is left after the column's scale (all of it on a `numeric` with no scale). A number default in hex, octal or binary (`0x186A0`, `0o17`, `0b101`, any case) or with `_` (`100_000`) is a compile error on every field, saying to write it in decimal: Postgres 15 doesn't read these forms.

### Hard to misuse

| ID | Mistake | Caught by |
|---|---|---|
| R-0775 | A generated `Default` disagreeing with a SQL default | Literals are read into `Default`; other defaults on non-`Option` fields are compile errors, and a quoted literal is one of those on any column type but `text`, `citext`, `json`, `varchar` and `bpchar` with no length, `char(n)` and `varchar(n)`, because Postgres may rewrite text of any other type on the way in. A quoted literal `Default` and `new` would hold is a compile error on a field type other than morm's text types, and with no `sql`, unless the field's type maps to one of the first five. On any field, a literal its `numeric(p, s)` column would store rounded is a compile error: more digits after the point than the scale, or under a negative scale, not a multiple of `10^-s`; and so is a quoted literal its `char(n)` column would pad or cut, or its `varchar(n)` column would cut: one that isn't `n` characters, or is more than `n`, counted in characters as Postgres counts them in every server encoding but `SQL_ASCII`, which step 41's startup check refuses; and so is a number on a `real` or `double precision` column that the field's type rounds to the other float, when its nearest `f32` and nearest `f64` differ; and so is a bare number on one of the text types above, or a quoted literal on a `numeric` column. Every spelling Postgres takes for these types counts, `dec(p,s)`, `"pg_catalog".numeric(p, s)` and `float(53)` among them, and a literal on one whose precision, scale or length morm can't read is a compile error too |

## Test obligations

| ID | Type | Obligation |
|---|---|---|
| T-0001 | suite | Unit: macro output |
| T-0006 | trybuild | `HasPk` |
| T-0011 | trybuild | a non-literal default on a non-`Option` field |
| T-0022 | trybuild | uppercase names without `keep_case` |
| T-0336 | trybuild | **`flatten`:** one `#[morm::columns]` struct flattened twice into a model, and from another crate, compiles, each embedding's columns named `<field>_<column>` and each its own type in `F`; a prefixed name over 63 bytes, one with an uppercase letter, one equal to another column's name, `flatten` beside an option other than `name` and `was`, a `name` prefix with an uppercase letter, and a type that isn't a `#[morm::columns]` struct each fail; `flatten` with `name = "<prefix>"` and `was = "<old field>"` compiles, its columns named `<prefix>_<column>`, each with `<old field>_<column>` among its previous names |
