# morm

Define PostgreSQL models in Rust, track them with rock-solid up and down migrations, and write queries in plain SQL.

morm is under construction and has no public API yet.

```rust
use morm as _;
```

## Notices

> **`keep_case` turns off the lowercase-name check.** Table and column names are lowercase only, and an uppercase letter is a compile error. `#[model(table = "Users", keep_case)]` or `#[col(name = "userID", keep_case)]` allows one and keeps the name exactly as written, quoted in every statement morm writes.
>
> - **When it's right:** only for an existing table or column whose name already has uppercase letters.
> - **What you give up:** Postgres folds unquoted names to lowercase, so your own SQL must quote the name every time. Written as `userID` without quotes, it means `userid`: another column, or none.
> - **How to proceed:** quote the name in hand-written SQL (`"userID"`), or rename it to lowercase with a migration, using `was` so the data is kept.

> **`db_set` drops the field's value on insert.** `#[col(db_set)]` never sends the column on insert: Postgres sets it, and the insert reads Postgres's value back into the field. It also lets a field with a default such as `now()` compile without a literal the generated `Default` can copy.
>
> - **When it's right:** only when Postgres always sets the value, through a default, an identity or a trigger, and the app never chooses it, as with `created_at`.
> - **What you give up:** a value you set on the field before `insert` is discarded, with no error, and replaced by Postgres's.
> - **How to proceed:** for a value you sometimes set and otherwise leave to the default, declare the field `Option<T>` with `not_null`, or `morm::OrDefault<T>`, instead of `db_set`.

## Requirements

- Rust 1.99.1 or later
- PostgreSQL 15 or later

## License

BSD-3-Clause
