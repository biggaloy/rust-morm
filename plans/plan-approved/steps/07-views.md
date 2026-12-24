# Step 07: Views, input, patch and secret

- **Phase:** Models
- **Depends on:** 06, 05
- **Can run beside:** 10, 11, 12, 14, 29, 30
- **Crates:** `morm-macros`, `morm`
- **PR approval:** CI and an independent review

Read `../rules.md`, `../contracts.md`, this file and the sections under "Reads" first, and nothing else. Everything needed for this step is in those.

## Reads

Besides `../rules.md`, `../contracts.md` and this file, a session for this step, and its review, reads only these sections, each from the heading that starts as named to the next heading, or for an INDEX Decisions entry, that entry:

- `../proofs.md` › 1. `#[view]`: pass

Every other owner decision in INDEX's Decisions that binds this step is already written into this file's text (`tools/decisions_by_step.md` shows how that was checked).

## Goal

Generate restricted views and safe public input and output types.

## Deliverables

- `#[view]` with `read_hide`, `write_hide`, `fields`, `input`, `patch`
- `WriteOnly<T>`, `Patch<T>`, `#[col(secret)]`, generated `Serialize`, `Debug` and `Deserialize`, `#[model(deserialize)]`

## End-to-end check

A request body parses into an `input` and a `patch` view with every field state, unknown fields are rejected, and every forbidden form fails to compile.

## Out of scope

- `.apply()` running an update (step 18)
- `groups =` on views (step 08)

## Requirements

Copied word for word from the approved plan. Every ID must end with a test tagged with it, as `rules.md` describes. Section references such as "section 8" mean the frozen `plans/rust-morm-plan.md`; everything a step needs is copied here or in `contracts.md`.

### Models / Struct options (`#[model(...)]`)

| ID | Option | Meaning |
|---|---|---|
| R-0157 | `deserialize` | generate `Deserialize` for the full model, for trusted data only (section 5) |

### Models / Field options (`#[col(...)]`)

| ID | Option | Meaning |
|---|---|---|
| R-0175 | `secret` | never in JSON output or a response schema, listed only in an `input` or `patch` view's request schema, as `writeOnly`, redacted in `Debug` (section 5) |

### Views and groups / Views: restricted models

**R-0226** A view is a restricted model over the same table. Views are declared on the full definition, because an attribute macro can't read another struct's fields.

**R-0227**

```rust
#[model(table = "users", base = "common")]
#[view(pub User,
       read_hide  = "password, expires, is_super_user",
       write_hide = "is_super_user, expires")]
#[view(pub UserProfile, groups = "staff")]
pub(in crate::auth) struct UserAdmin { /* every column */ }
```

- **R-0228** Each view is a real generated plain struct with its own columns, `F`, `SELECT` constant and decoder.
- **R-0229** **Hidden means absent.** `user.password` and `User::F.password` are compile errors, and JSON output can't include the field.
- **R-0230** **Write-only works:** `read_hide` without `write_hide` generates a `WriteOnly<T>` field, which can be set but has no reader, `Debug` or `Serialize`.
- **R-0232** **Privilege follows Rust visibility.** With `UserAdmin` private to `crate::auth`, the compiler proves no other module touches passwords.
- **R-0233** **Narrowing is one-way.** `From<UserAdmin> for User` exists; nothing goes the other way.
- **R-0234** **Raw SQL stays safe.** Named decoding ignores columns a view lacks.

### Views and groups / Public input and output

**R-0238** Hide lists fail open: a column added later is exposed until someone remembers to hide it. So public-facing views list what they allow.

**R-0239**

```rust
#[model(table = "users", base = "common")]
#[view(pub UserOut, fields = "id, name, email")]                 // response body
#[view(pub UserIn, input = "name, email, password")]             // request body
#[view(pub UserPatch, patch = "name, email, bio")]               // partial update body
pub(in crate::auth) struct UserAdmin {
    pub name: String,
    pub email: String,
    #[col(secret)] pub password: String,
    pub bio: Option<String>,
    #[col(default = "false")] pub is_admin: bool,
}
```

- **R-0240** **`fields`** is an allow-list for reads, the opposite of `read_hide`. A new column stays out until it's added.
- **R-0241** **`input`** is an allow-list for request bodies. **Only views with `input` or `patch` get `Deserialize`**, and only those fields are accepted, so a client can't set `id`, `is_admin` or `created_at`. This closes mass assignment by default: parsing a request into a model or any other view is a compile error.
- **R-0242** **Unknown JSON fields are rejected,** so a client sending `is_admin` gets a clear error.
- **R-0243** `input` and `patch` can't list a primary key, identity, generated, `expr`, `version`, `auto_now` or `deprecated` column, or `created_at` and `updated_at`. That's a compile error.
- **R-0244** A `secret` field can be listed in `input` or `patch`, because a password has to arrive somewhere. It's write-only in that view, so it can't be read back or printed.
- **R-0245** `#[model(deserialize)]` opts a full model in, for trusted data such as a cache or a file. It's marked as unsafe for request bodies in the docs.
- **R-1307** **A `#[morm::columns]` set in a body.** A set gets a `Deserialize` the macro writes, which refuses unknown fields, so a flattened set in an `input` view or under `#[model(deserialize)]` parses as a nested object, whole, and in a `patch` view as `Patch<Set>`: missing, or sent whole with every key present, `null` refused on a field whose column is `NOT NULL`. A set's field can't be `secret`: `#[col(secret)]` on one is a compile error at the key, saying a set has no hidden form and to make the secret a field of the model, so every secret is a model's own field and keeps every rule above. `input` and `patch` can't list a flattened set holding a column they can't list.

**R-0247** **Partial updates.** A PATCH field has three states: missing, null or a value. A `patch` view holds them with one small enum, not `Option<Option<T>>`:

**R-0248**

```rust
pub enum Patch<T> { Missing, Set(T) }

// generated from the view above
pub struct UserPatch {
    pub name: Patch<String>,          // NOT NULL column
    pub email: Patch<String>,
    pub bio: Patch<Option<String>>,   // nullable column
}

db.update::<UserPatch>(id).apply(body).run().await?;
```

| ID | JSON field | NOT NULL column | Nullable column |
|---|---|---|---|
| R-0249 | Missing | `Missing`, not touched | `Missing`, not touched |
| R-0250 | A value | `Set(v)` | `Set(Some(v))` |
| R-0251 | `null` | Rejected while parsing | `Set(None)`, stored as NULL |

**R-0258** **`#[col(secret)]` protects a field on every model, including one with no views:**

- **R-0260** `Debug` prints it as `***`.
- **R-0261** Code can still read it, because a login has to check a hash. Keep such models private with Rust visibility.
- **R-0262** `Serialize` and `Debug` are generated by the macro, so deriving your own on a model is a compile error, and a secret can't be exposed by accident.

**R-0265** **Return a view from public endpoints, never a full model.** The README says so plainly.

### Hard to misuse

| ID | Mistake | Caught by |
|---|---|---|
| R-0753 | Reading a hidden field | Compile error |
| R-0754 | Parsing a request body into a model | Compile error: only views with `input` or `patch` have `Deserialize` |
| R-0758 | Returning a password in JSON | `secret` is never serialized, even with `sudo` |

## Test obligations

| ID | Type | Obligation |
|---|---|---|
| T-0005 | trybuild | hidden view fields |
| T-0018 | trybuild | `Deserialize` on models and on views without `input` or `patch` |
| T-0019 | trybuild | protected columns in `input` and `patch` |
| T-0020 | trybuild | a derived `Serialize` or `Debug` on a model |
| T-0068 | integration | unknown input fields rejected |
