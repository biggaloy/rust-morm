//! Review 2's probe, local only.
#![allow(missing_docs, dead_code)]

use morm::convert::{Arg, Field};
use morm_tests::{connect, simple_rows};
use tokio_postgres::types::{ToSql, Type};

#[morm::model(table = "p_us", no_default)]
pub struct PUs {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "_tstzrange")]
    pub a: String,
    #[col(sql = "_cid")]
    pub b: Vec<String>,
    #[col(sql = "_tsvector")]
    pub c: String,
    #[col(sql = "pg_class")]
    pub d: String,
    #[col(sql = "serial")]
    pub e: String,
}

#[tokio::test]
async fn probe() {
    let c = connect().await;
    simple_rows(&c, "DROP SCHEMA IF EXISTS pr2 CASCADE; CREATE SCHEMA pr2; SET search_path = pr2;
      CREATE TABLE p_us (id int8 primary key, a tstzrange[], b cid[], c tsvector[])").await;
    let f = PUs::F;
    println!("casts: {} {} {} {} {}", f.a.cast(), f.b.cast(), f.c.cast(), f.d.cast(), f.e.cast());
    let id = 1i64;
    let a = String::from("{\"[2020-01-01 00:00:00.0000005+00,)\"}");
    let b = vec![String::from("-1")];
    let cc = String::from("{\"b a a\"}");
    let v0 = Field::<i64, i64>::new(&id, f.id.carrier());
    let v1 = Field::<String, _>::new(&a, f.a.carrier());
    let v2 = Field::<Vec<String>, _>::new(&b, f.b.carrier());
    let v3 = Field::<String, _>::new(&cc, f.c.carrier());
    let text = format!(
        "INSERT INTO p_us VALUES (($1::{}), ($2::{}), ($3::{}), ($4::{}))",
        f.id.cast(), f.a.cast(), f.b.cast(), f.c.cast()
    );
    let params: Vec<(&(dyn ToSql + Sync), Type)> = vec![v0.arg(), v1.arg(), v2.arg(), v3.arg()];
    println!("{text}: {:?}", c.query_typed(&text, &params).await.map(|_| ()));
    let rows = c
        .query("SELECT a::text, b::text, c::text FROM p_us", &[])
        .await
        .unwrap();
    for row in rows {
        println!(
            "stored: {:?} {:?} {:?}",
            row.get::<_, String>(0),
            row.get::<_, String>(1),
            row.get::<_, String>(2)
        );
    }
}
