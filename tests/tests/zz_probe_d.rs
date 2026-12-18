//! Temporary probe, never committed: run inside `unshare -rn`. A held
//! connection over TCP listening on a channel, its packets dropped, then a
//! notification sent to it: how long until the server clears the session.

use std::process::Command;
use std::time::{Duration, Instant};

use morm::{Conn, Db, Query, RowSink};
use morm_tests::{connect, endpoints, simple_rows};
use tokio_postgres::Row;

struct Rows(Vec<Row>);

impl RowSink for Rows {
    type Output = Vec<Row>;
    fn row(&mut self, row: Row) -> morm::Result<()> {
        self.0.push(row);
        Ok(())
    }
    fn finish(self, _: u64) -> morm::Result<Vec<Row>> {
        Ok(self.0)
    }
}

#[tokio::test]
async fn probe_d() {
    let e = endpoints();
    let (host, port) = e.tcp.clone();
    let dir = std::env::temp_dir().join("probe-d");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("morm.toml");
    std::fs::write(
        &path,
        format!(
            "[database]\nhost = \"{host}\"\nport = {port}\nuser = \"{}\"\nname = \
             \"postgres\"\nsslmode = \"disable\"\n\n[pool]\nmin = 1\nmax = 4\n",
            e.user
        ),
    )
    .unwrap();
    unsafe { std::env::set_var("MORM_CONFIG", &path) };
    let db = Db::connect().await.unwrap();
    let held = db.hold().await.unwrap();
    held.listen("ch").await.unwrap();
    if std::env::var("PROBE_OFF").is_ok() {
        held.run(
            Query {
                text: "SET tcp_user_timeout = 0",
                params: &(),
                cache: morm::Cache::None,
                uncounted: false,
            },
            Rows(Vec::new()),
        )
        .await
        .unwrap();
    }
    let rows = held
        .run(
            Query {
                text: "SELECT pg_backend_pid(), current_setting('tcp_user_timeout')",
                params: &(),
                cache: morm::Cache::None,
                uncounted: false,
            },
            Rows(Vec::new()),
        )
        .await
        .unwrap();
    let pid: i32 = rows[0].get(0);
    let timeout: String = rows[0].get(1);
    println!("held pid {pid}, server tcp_user_timeout {timeout}");
    let admin = connect().await;
    let rules = format!(
        "add table inet probe\n\
         add chain inet probe i {{ type filter hook input priority 0; policy accept; }}\n\
         add chain inet probe o {{ type filter hook output priority 0; policy accept; }}\n\
         add rule inet probe i tcp dport {port} drop\n\
         add rule inet probe i tcp sport {port} drop\n\
         add rule inet probe o tcp dport {port} drop\n\
         add rule inet probe o tcp sport {port} drop\n"
    );
    let rules_path = dir.join("rules.nft");
    std::fs::write(&rules_path, rules).unwrap();
    assert!(Command::new("nft").arg("-f").arg(&rules_path).status().unwrap().success());
    let start = Instant::now();
    simple_rows(&admin, "NOTIFY ch, 'a'; NOTIFY ch, 'b'; NOTIFY ch, 'c'").await;
    loop {
        let n = simple_rows(
            &admin,
            &format!("SELECT count(*) FROM pg_stat_activity WHERE pid = {pid}"),
        )
        .await[0]
            .get(0)
            .unwrap()
            .to_owned();
        if n == "0" {
            println!("session gone after {:?}", start.elapsed());
            break;
        }
        if start.elapsed() > Duration::from_secs(400) {
            println!("session still there after {:?}", start.elapsed());
            break;
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    std::mem::forget(held);
}
