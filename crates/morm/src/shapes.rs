//! What runtime-built SQL shares: query tags (R-0711 to R-0714) and the
//! built-SQL map (R-0715). The builders that use them come in steps 15 to 18.

use std::any::TypeId;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Writes `.tag("orders.list")`'s fixed comment, `/* orders.list */ `, so
/// server logs, `auto_explain` and `pg_stat_activity` show which code ran a
/// query (R-0711). It takes only `&'static str`, so it can't hold a request
/// id (R-0712, R-0755); a character outside letters, digits, `.`, `_`, `:`
/// and `-` becomes `_`, so a tag can't close the comment. The same SQL under
/// two tags is two texts, so two statements (R-0713), and goes to
/// `shape_cache`; `pg_stat_statements` ignores comments, so it merges them
/// (R-0714).
pub fn push_tag(out: &mut String, tag: &'static str) {
    out.push_str("/* ");
    out.extend(tag.chars().map(|c| {
        if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '-') {
            c
        } else {
            '_'
        }
    }));
    out.push_str(" */ ");
}

/// How many built texts the map keeps per process, the oldest dropped.
pub const BUILT_MAX: usize = 1024;

/// A built text's key: the model, the statement kind and the column bitmask.
type Shape = (TypeId, u32, [u64; 2]);

/// Built SQL text, kept by model and column bitmask, so a repeated shape
/// doesn't rebuild its string (R-0715): a small bounded map, its text with
/// every cast written in (R-1220). One per process; a lookup takes one short
/// lock and clones an `Arc`, with no allocation.
pub struct BuiltSql {
    map: Mutex<Option<Built>>,
}

#[derive(Default)]
struct Built {
    texts: HashMap<Shape, (Arc<str>, u64)>,
    tick: u64,
}

impl BuiltSql {
    pub const fn new() -> BuiltSql {
        BuiltSql {
            map: Mutex::new(None),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Built>> {
        self.map.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The text for `M`'s statement kind `kind` over the columns in `mask`,
    /// built by `build` only the first time, or after it was dropped.
    pub fn get<M: 'static>(
        &self,
        kind: u32,
        mask: [u64; 2],
        build: impl FnOnce() -> String,
    ) -> Arc<str> {
        let key = (TypeId::of::<M>(), kind, mask);
        let mut guard = self.lock();
        let built = guard.get_or_insert_with(Built::default);
        built.tick += 1;
        let tick = built.tick;
        if let Some((text, used)) = built.texts.get_mut(&key) {
            *used = tick;
            return Arc::clone(text);
        }
        if built.texts.len() >= BUILT_MAX {
            let oldest = built
                .texts
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(k, _)| *k)
                .expect("full");
            built.texts.remove(&oldest);
        }
        let text: Arc<str> = build().into();
        built.texts.insert(key, (Arc::clone(&text), tick));
        text
    }

    /// How many texts it keeps.
    pub fn len(&self) -> usize {
        self.lock().as_ref().map_or(0, |b| b.texts.len())
    }

    /// Whether it keeps none.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Default for BuiltSql {
    fn default() -> Self {
        BuiltSql::new()
    }
}

/// The process's built-SQL map.
pub static BUILT: BuiltSql = BuiltSql::new();

#[cfg(test)]
mod tests {
    use super::*;

    // covers: R-0711, R-0712, R-0755, T-0002
    #[test]
    fn a_tag_is_a_fixed_comment_that_cant_close_itself() {
        let mut out = String::new();
        push_tag(&mut out, "orders.list");
        assert_eq!(out, "/* orders.list */ ");
        let mut out = String::new();
        push_tag(&mut out, "a*/; DROP TABLE x; --b:c-d_e");
        assert_eq!(out, "/* a____DROP_TABLE_x__--b:c-d_e */ ");
        assert!(!out[3..out.len() - 4].contains("*/"));
        let mut out = String::new();
        push_tag(&mut out, "ünï");
        assert_eq!(out, "/* _n_ */ ");
    }

    // covers: R-0715
    #[test]
    fn a_repeated_shape_doesnt_rebuild_its_text() {
        struct A;
        struct B;
        let map = BuiltSql::new();
        let mut builds = 0;
        let mut get = |mask| {
            map.get::<A>(1, mask, || {
                builds += 1;
                format!("UPDATE a SET .. {mask:?}")
            })
        };
        let one = get([0b101, 0]);
        let again = get([0b101, 0]);
        assert!(Arc::ptr_eq(&one, &again));
        get([0b011, 0]);
        assert_eq!(builds, 2);
        // Another model, the same mask: its own text.
        let b = map.get::<B>(1, [0b101, 0], || "UPDATE b".into());
        assert_eq!(&*b, "UPDATE b");
        assert_eq!(map.len(), 3);
        // Bounded: the oldest is dropped.
        for i in 0..(BUILT_MAX as u64 + 10) {
            map.get::<A>(2, [i, 0], || i.to_string());
        }
        assert_eq!(map.len(), BUILT_MAX);
    }
}
