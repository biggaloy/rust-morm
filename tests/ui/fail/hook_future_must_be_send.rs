// Step 03, proof 5: a hook that holds a value that isn't Send across an
// .await fails at the hook itself.
use std::rc::Rc;

use morm::{Bits, Conn, Decoders, Hook, Hooks, Model, Overrides};
use tokio_postgres::Row;

struct Note;

impl Model for Note {
    type Pk = ();
    type Global = ();
    type Scoped = Bits<1>;
    const TABLE: &'static str = "\"note\"";
    const SELECT: &'static str = "";

    fn from_row(_: &Row) -> morm::Result<Self> {
        Ok(Note)
    }

    fn from_row_named(_: &Row) -> morm::Result<Self> {
        Ok(Note)
    }

    fn from_row_as(_: &Row, _: &Decoders<Self>) -> morm::Result<Self> {
        Ok(Note)
    }
}

async fn later() {}

impl morm::__private::Rules for Note {}

impl Hooks for Note {
    const OVERRIDES: Overrides<Self> = morm::__private::overrides(&[Hook::PreInsert]);

    async fn pre_insert(rows: &mut [Self], _db: &impl Conn) -> morm::Result<()> {
        let held = Rc::new(rows.len());
        later().await;
        let _ = held;
        Ok(())
    }
}

fn main() {}
