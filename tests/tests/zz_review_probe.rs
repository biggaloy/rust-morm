//! Reviewer's probe (step 05 review 1). Not committed.
#![allow(dead_code)]

use chrono::{DateTime, NaiveDateTime, Utc};
use morm::Model;
use morm_tests::{connect, simple_rows};

// P3: a scalar integer field on an array sql.
#[morm::model(table = "p3", no_default)]
pub struct P3 {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "int4[]")]
    pub scalar_on_list: u16,
}

// P4: a list field on a scalar sql.
#[morm::model(table = "p4", no_default)]
pub struct P4 {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "int4")]
    pub list_on_scalar: Vec<u16>,
}

// P5: explicit sql of another type the field carries (R-1213's pairs).
#[morm::model(table = "p5", no_default)]
pub struct P5 {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "timestamp")]
    pub at: DateTime<Utc>,
    #[col(sql = "timestamptz")]
    pub wall: NaiveDateTime,
    #[col(sql = "jsonb")]
    pub doc: String,
    #[col(sql = "double precision")]
    pub ratio: f32,
    #[col(sql = "varchar(10)")]
    pub name: String,
    #[col(sql = "json")]
    pub value: serde_json::Value,
}

// P6: char on a non-text column.
#[morm::model(table = "p6", no_default)]
pub struct P6 {
    #[col(pk)]
    pub id: i64,
    #[col(sql = "int4")]
    pub letter: char,
}

#[tokio::test]
async fn probes() {
    let client = connect().await;
    for sql in [
        "DROP SCHEMA IF EXISTS morm_probe CASCADE",
        "CREATE SCHEMA morm_probe",
        "SET search_path TO morm_probe",
        "CREATE TABLE p5 (id int8 PRIMARY KEY, at timestamp NOT NULL, wall timestamptz NOT NULL,
            doc jsonb NOT NULL, ratio float8 NOT NULL, name varchar(10) NOT NULL, value json NOT NULL)",
        "INSERT INTO p5 VALUES (1, '2026-01-01 00:00', '2026-01-01 00:00+00', '{}', 0.5, 'x', '1')",
        "CREATE TABLE p4 (id int8 PRIMARY KEY, list_on_scalar int4 NOT NULL)",
        "INSERT INTO p4 VALUES (1, 5)",
    ] {
        simple_rows(&client, sql).await;
    }
    let rows = client
        .query(&format!("SELECT {} FROM p5", P5::SELECT), &[])
        .await
        .unwrap();
    // Decode each column alone, by name, to see which fail.
    for (i, c) in rows[0].columns().iter().enumerate() {
        println!("p5 column {i} {} is {}", c.name(), c.type_());
    }
    let r = &rows[0];
    println!("at {:?}", r.try_get::<_, DateTime<Utc>>(1).map(|_| ()));
    println!("wall {:?}", r.try_get::<_, NaiveDateTime>(2).map(|_| ()));
    println!("doc {:?}", r.try_get::<_, String>(3).map(|_| ()));
    println!("ratio {:?}", r.try_get::<_, f32>(4).map(|_| ()));
    println!("name {:?}", r.try_get::<_, String>(5).map(|_| ()));
    println!("value {:?}", r.try_get::<_, serde_json::Value>(6).map(|_| ()));
    match P5::from_row(&rows[0]) {
        Ok(_) => println!("P5 decoded"),
        Err(e) => println!("P5 error: {e:?}"),
    }
    let rows = client
        .query(&format!("SELECT {} FROM p4", P4::SELECT), &[])
        .await
        .unwrap();
    match P4::from_row(&rows[0]) {
        Ok(_) => println!("P4 decoded"),
        Err(e) => println!("P4 error: {e:?}"),
    }
}
