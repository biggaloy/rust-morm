// covers: T-0283, R-1222
//! Step 15: a get_where whose comp holds a value bound through its field and
//! a list passed as morm::List(&ids) compiles, awaited inside tokio::spawn,
//! so its future is Send.
use morm::{Conn, List, Timestamp, model};

/// A row with a time.
#[model(table = "p")]
pub struct P {
    /// The key.
    #[col(pk)]
    pub id: i64,
    /// When.
    pub at: Timestamp,
}

fn spawn(db: &'static morm::Db, ids: Vec<i64>, at: Timestamp) {
    let _ = tokio::spawn(async move {
        let p = db
            .get_where(P::F.id, "<> ALL($1)", &[&List(&ids)])
            .await;
        let q = db
            .get_where(P::F.at, "BETWEEN $1 AND $2", &[&at, &Timestamp::from_unix_micros(0)])
            .await;
        (p.map(|p| p.map(|p| p.id)), q.map(|q| q.is_some()))
    });
}

fn main() {
    let _ = spawn;
}
