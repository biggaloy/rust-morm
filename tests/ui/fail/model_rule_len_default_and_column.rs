// covers: R-0292, R-0302
// A literal `default` is checked against the field's `len` as Postgres
// stores it (S9-10): a list's elements as `array_in` counts them, a
// `bytea`'s bytes in hex or escape form, and quoted text on a text field
// as that text (S6-15 refuses a bare number there); a list or `bytea`
// default the macro can't count for certain is refused, saying why. A
// text's `len` is refused over a type that rewrites text (`jsonb`, the
// one-byte `"char"`, `name`), and a `len` whose minimum is past a
// `varchar(n)`'s `n` (S9-11). Step 13 (S13-4): a string field on `"char"`
// or `name`, whose text input cuts, is refused too, and an `sql` with a
// collation after the type isn't one column type, so it's refused before
// its `len` is read (S9-13's case).
use morm::model;

#[model]
pub struct Lengths {
    #[col(pk)]
    pub id: i64,
    #[col(default = "'{}'", len = "1..=3", db_check)]
    pub empty_list: Option<Vec<String>>,
    #[col(default = "'\\x010203'", len = "..=2", db_check)]
    pub long_bytes: Option<Vec<u8>>,
    #[col(default = "'abc\\000'", len = "..=3")]
    pub escaped_bytes: Option<Vec<u8>>,
    #[col(default = "'5'", len = "2..", db_check)]
    pub num_text: Option<String>,
    #[col(default = "'{{a},{b}}'", len = "..=4")]
    pub nested: Option<Vec<String>>,
    #[col(sql = "ltree[]", default = "'{a}'", len = "..=4")]
    pub unknown_separator: Option<Vec<String>>,
    #[col(default = "'\\x0'", len = "..=4")]
    pub odd_hex: Option<Vec<u8>>,
    #[col(sql = "jsonb", len = "..=8")]
    pub doc: String,
    #[col(sql = "\"char\"", len = "1..=1")]
    pub one_byte: String,
    #[col(sql = "name", len = "..=70")]
    pub label: String,
    #[col(sql = "varchar(3)", len = "4..=5")]
    pub short_len: String,
    #[col(sql = "varchar(3) collate \"C\"", len = "4..=5")]
    pub short_collated: String,
}

fn main() {}
