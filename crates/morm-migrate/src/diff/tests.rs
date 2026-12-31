//! Unit tests of the diff, the ops and the planner (T-0003), on schemas
//! built by hand; `tests/ops.rs` and `tests/identity.rs` run them on
//! Postgres.

use super::*;
use crate::ops::{DataEffect, KINDS, LockLevel, Preflight, StoredValue, TxMode};
use crate::plan::plan;
use crate::schema::{HeldKey, Identity, Index, Namespace, SequenceOptions};
use morm_core::meta::{ColumnMeta, ConstraintMeta, IndexMeta, ModelMeta};

fn q(name: &str) -> QualifiedName {
    QualifiedName::new("public", name)
}

fn col(type_name: &str) -> Column {
    Column {
        type_name: type_name.to_owned(),
        collation: None,
        not_null: false,
        not_null_validated: true,
        default: None,
        identity: None,
        generated: None,
        comment: None,
    }
}

fn table(columns: &[(&str, Column)]) -> Table {
    Table {
        columns: columns
            .iter()
            .map(|(n, c)| ((*n).to_owned(), c.clone()))
            .collect(),
        ..Table::default()
    }
}

fn key(name: &str, columns: &[&str]) -> Key {
    Key {
        name: name.to_owned(),
        columns: columns.iter().map(|c| (*c).to_owned()).collect(),
        definition: format!("PRIMARY KEY ({})", columns.join(", ")),
        deferrable: false,
        deferred: false,
        comment: None,
    }
}

fn fk(definition: &str) -> Constraint {
    Constraint {
        kind: ConstraintKind::ForeignKey,
        definition: definition.to_owned(),
        deferrable: false,
        deferred: false,
        validated: true,
        comment: None,
    }
}

fn schema(tables: Vec<(&str, Table)>) -> Schema {
    let mut s = Schema::default();
    s.schemas.insert("public".to_owned(), Namespace::default());
    for (n, t) in tables {
        s.tables.insert(q(n), t);
    }
    s
}

fn options() -> SequenceOptions {
    SequenceOptions {
        type_name: "integer".to_owned(),
        start: 1,
        increment: 1,
        min: 1,
        max: 2_147_483_647,
        cache: 1,
        cycle: false,
    }
}

fn identity() -> Identity {
    Identity {
        always: false,
        options: options(),
    }
}

fn names(ops: &[Op]) -> Vec<&'static str> {
    let mut n: Vec<_> = ops.iter().map(Op::name).collect();
    n.sort();
    n
}

// A new table is created with its foreign keys as ops of their own; two
// tables whose keys reference each other plan both tables first, then both
// keys, so the cycle needs no order. Dropping a table drops its foreign key
// first.
// covers: T-0003, R-0558
#[test]
fn a_cycle_of_foreign_keys_is_planned_with_the_keys_last() {
    let mut a = table(&[("id", col("integer")), ("b_id", col("integer"))]);
    a.primary_key = Some(key("a_pkey", &["id"]));
    a.constraints.insert(
        "a_b_fk".to_owned(),
        fk("FOREIGN KEY (b_id) REFERENCES public.b(id)"),
    );
    let mut b = table(&[("id", col("integer")), ("a_id", col("integer"))]);
    b.primary_key = Some(key("b_pkey", &["id"]));
    b.constraints.insert(
        "b_a_fk".to_owned(),
        fk("FOREIGN KEY (a_id) REFERENCES public.a(id)"),
    );
    let empty = schema(vec![]);
    let full = schema(vec![("a", a), ("b", b)]);
    let up = plan(diff(&empty, &full));
    let order: Vec<(&str, &str)> = up
        .ops()
        .map(|op| (op.name(), op.table().unwrap().name.as_str()))
        .collect();
    assert_eq!(
        order,
        [
            ("create_table", "a"),
            ("create_table", "b"),
            ("add_constraint", "a"),
            ("add_constraint", "b"),
        ]
    );
    let OpKind::CreateTable { table, .. } = up.ops().next().unwrap().kind() else {
        panic!()
    };
    assert!(
        table.constraints.is_empty(),
        "no foreign key in CREATE TABLE"
    );
    // The way back drops the keys first, then the tables.
    let down: Vec<&str> = up.inverse().ops().map(Op::name).collect();
    assert_eq!(
        down,
        [
            "drop_constraint",
            "drop_constraint",
            "drop_table",
            "drop_table"
        ]
    );
    assert_eq!(plan(diff(&full, &empty)), up.inverse());
}

// Columns: a type change with a default drops the default first and sets
// it after; a new NOT NULL comes after the type change and identity after
// that; a column not in the new schema is dropped, and a renamed one is a
// drop and an add, never guessed as a rename. Position isn't compared.
// covers: T-0003, R-0548
#[test]
fn column_changes_plan_in_the_order_each_needs() {
    let mut before = col("integer");
    before.default = Some("0".to_owned());
    let mut after = col("bigint");
    after.default = Some("1".to_owned());
    after.not_null = true;
    let old = schema(vec![(
        "t",
        table(&[("a", before), ("old_name", col("text"))]),
    )]);
    let new = schema(vec![(
        "t",
        table(&[("new_name", col("text")), ("a", after)]),
    )]);
    let order: Vec<String> = plan(diff(&old, &new))
        .ops()
        .map(|op| match op.kind() {
            OpKind::SetDefault { from, to, .. } => format!("set_default {from:?} {to:?}"),
            _ => op.name().to_owned(),
        })
        .collect();
    assert_eq!(
        order,
        [
            "set_default Some(\"0\") None",
            "drop_column",
            "add_column",
            "set_type",
            "set_default None Some(\"1\")",
            "set_not_null",
        ]
    );
    // Columns in another order read the same.
    let swapped = schema(vec![(
        "t",
        table(&[
            ("old_name", col("text")),
            ("a", {
                let mut c = col("integer");
                c.default = Some("0".to_owned());
                c
            }),
        ]),
    )]);
    assert!(diff(&old, &swapped).is_empty());
}

// Identity: added to a column with no default is R-1132's op, to one with a
// default R-1199's, which holds the sequence the column owns; taken off for
// a default it's R-1199's inverse as a forward op, and for none a plain
// drop. Both drops add R-1200's preflight.
// covers: T-0003, R-1132, R-1199, R-1200
#[test]
fn identity_changes_pick_their_op() {
    let mut serial = col("integer");
    serial.not_null = true;
    serial.default = Some("nextval('public.t_id_seq'::regclass)".to_owned());
    let mut ident = col("integer");
    ident.not_null = true;
    ident.identity = Some(identity());
    let mut plain = col("integer");
    plain.not_null = true;
    let mut with_serial = schema(vec![("t", table(&[("id", serial)]))]);
    with_serial.sequences.insert(
        q("t_id_seq"),
        Sequence {
            options: options(),
            owned_by: Some((q("t"), "id".to_owned())),
            comment: None,
        },
    );
    let with_identity = schema(vec![("t", table(&[("id", ident)]))]);
    let bare = schema(vec![("t", table(&[("id", plain)]))]);

    let ops = diff(&with_serial, &with_identity);
    assert_eq!(names(&ops), ["replace_default_with_identity"]);
    let OpKind::ReplaceDefaultWithIdentity(swap) = ops[0].kind() else {
        panic!()
    };
    assert_eq!(swap.owned.as_ref().unwrap().0, q("t_id_seq"));
    // The partitioned check of Q3 on Postgres 15 and 16, then R-1200's.
    assert_eq!(ops[0].preflight().len(), 2);
    assert_eq!(ops[0].inverse().preflight().len(), 1);
    assert_eq!(ops[0].inverse(), diff(&with_identity, &with_serial)[0]);
    assert_eq!(
        names(&diff(&with_identity, &with_serial)),
        ["replace_identity_with_default"]
    );
    // That forward op's down only puts back the identity the up took off,
    // so it carries R-1200's check and no partitioned one (S30-26).
    let back = diff(&with_identity, &with_serial)[0].inverse();
    assert_eq!(back.name(), "replace_default_with_identity");
    assert_eq!(back.preflight().len(), 1);
    assert!(!back.preflight()[0].to_op_data().contains("\"partitioned\""));
    assert_eq!(names(&diff(&bare, &with_identity)), ["add_identity"]);
    let drop = diff(&with_identity, &bare);
    assert_eq!(names(&drop), ["drop_identity"]);
    assert_eq!(drop[0].preflight().len(), 1);
    // drop_identity loses nothing: its inverse reads the next value it left
    // in a setting named for its table and column, the same on every run.
    assert_eq!(drop[0].data_effect(), DataEffect::None);
    let stored = drop[0].stored_value().unwrap();
    assert_eq!(
        stored,
        diff(&with_identity, &bare)[0].stored_value().unwrap()
    );
    assert!(stored.setting().starts_with("morm.next_"), "{stored:?}");
    assert!(drop[0].sql()[0].contains(stored.setting()));
    let down = drop[0].inverse().sql().join("\n");
    assert!(down.contains(stored.setting()), "{down}");
    assert!(down.contains("RAISE EXCEPTION"), "{down}");
    // The same setting carries the sequence's privileges and comment, which
    // the down gives the identity's new sequence (Q4).
    let up = drop[0].sql()[0].clone();
    assert!(
        up.contains("c.relacl") && up.contains("obj_description"),
        "{up}"
    );
    assert!(up.find("relacl") < up.find("DROP IDENTITY"), "{up}");
    assert!(down.contains("GRANT %s ON SEQUENCE"), "{down}");
    assert!(down.contains("COMMENT ON SEQUENCE"), "{down}");
    // In hand, the inverse gives the value to that setting itself.
    let held = drop[0]
        .clone()
        .with_stored_value(r#"{"next": 6}"#)
        .inverse()
        .sql();
    assert_eq!(held[0], stored.give_sql(r#"{"next": 6}"#));
    assert!(drop[0].inverse().stored_value().is_none());
    // The diff's add_identity reads the same setting when it's given one,
    // as migrate gives what rollback recorded, and runs as before when it
    // isn't (S30-17); the inverse refuses without it.
    let add = &diff(&bare, &with_identity)[0];
    assert_eq!(add.given_value().unwrap(), stored);
    assert_eq!(drop[0].inverse().given_value().unwrap(), stored);
    assert!(drop[0].given_value().is_none());
    let add_sql = add.sql().join("\n");
    assert!(add_sql.contains(stored.setting()), "{add_sql}");
    assert!(add_sql.contains("GRANT %s ON SEQUENCE"), "{add_sql}");
    assert!(
        !add_sql.contains("RAISE EXCEPTION 'the next value"),
        "{add_sql}"
    );
    let held = add.clone().with_stored_value(r#"{"next": 6}"#).sql();
    assert_eq!(held[0], stored.give_sql(r#"{"next": 6}"#));
    // The setting's name round-trips through StoredValue::new, which
    // refuses any other (S30-19).
    assert_eq!(StoredValue::new(stored.setting()).unwrap(), stored);
    for bad in [
        "morm.next_",
        "morm.next_0123456789ABCDEF",
        "morm.next_0123456789abcdef0",
        "search_path",
        "morm.next_0123456789abcde'",
    ] {
        let e = StoredValue::new(bad).unwrap_err();
        assert!(matches!(e, Error::OpData { .. }), "{bad}: {e:?}");
    }
    // Only the partitioned check of Q3 (S30-7), and none on the inverse of
    // drop_identity, which only puts back what the up took off (S30-20).
    assert_eq!(diff(&bare, &with_identity)[0].preflight().len(), 1);
    assert!(drop[0].inverse().preflight().is_empty());
    // Each check round-trips through its op_data form (S30-19).
    for op in [&ops[0], &ops[0].inverse(), add, &drop[0]] {
        for check in op.preflight() {
            let text = check.to_op_data();
            assert_eq!(Preflight::from_op_data(&text).unwrap(), check, "{text}");
        }
    }
    for bad in [
        "",
        "[]",
        r#"{"check": "sequence", "sql": "SELECT 1", "subject": "s"}"#,
        r#"{"check": "other", "sql": "SELECT 1", "subject": "s", "advice": "a"}"#,
        r#"{"check": "sequence", "sql": 1, "subject": "s", "advice": "a"}"#,
        r#"{"check": "sequence", "sql": "SELECT 1", "subject": "s", "advice": "a", "x": 1}"#,
    ] {
        let e = Preflight::from_op_data(bad).unwrap_err();
        assert!(matches!(e, Error::OpData { .. }), "{bad}: {e:?}");
    }
    // R-1132's op sets the sequence past the highest value in the same
    // statement block, through the identity's own sequence.
    let sql = diff(&bare, &with_identity)[0].sql().join("\n");
    assert!(
        sql.contains("ADD GENERATED BY DEFAULT AS IDENTITY"),
        "{sql}"
    );
    assert!(sql.contains("setval(ident, hi::bigint, true)"), "{sql}");
    assert!(sql.contains("d.deptype = 'i'"), "{sql}");
    // R-1199's takes the table's lock first and never asks
    // pg_get_serial_sequence.
    let sql = ops[0].sql();
    assert_eq!(
        sql[0],
        "LOCK TABLE \"public\".\"t\" IN ACCESS EXCLUSIVE MODE"
    );
    assert!(!sql[1].contains("pg_get_serial_sequence"));
    assert!(sql[1].contains("SEQUENCE NAME"));
}

// What a partition holds from its parent: its held key matches a model that
// declares it under <partition>_pkey, or leaves pk out, and gives no op; a
// held key under another name gives one op on the partition, a rename.
// Between plain tables a key added or removed is an op like any other.
// covers: T-0003, R-1175
#[test]
fn a_partition_held_key_gives_no_op_or_one_on_the_partition() {
    let columns = [("id", col("integer")), ("k", col("integer"))];
    let mut held = table(&columns);
    held.held_key = Some(HeldKey::new("p1_pkey", &["id", "k"], q("pt"), "pt_pkey"));
    let mut declared = table(&columns);
    declared.primary_key = Some(key("p1_pkey", &["id", "k"]));
    let live = schema(vec![("p1", held.clone())]);
    assert!(diff(&live, &schema(vec![("p1", declared.clone())])).is_empty());
    assert!(diff(&live, &schema(vec![("p1", table(&columns))])).is_empty());

    let mut other = held;
    other.held_key = Some(HeldKey::new("p3_other", &["id", "k"], q("pt"), "pt_pkey"));
    let mut p3 = table(&columns);
    p3.primary_key = Some(key("p3_pkey", &["id", "k"]));
    let ops = diff(
        &schema(vec![("p3", other)]),
        &schema(vec![("p3", p3.clone())]),
    );
    assert_eq!(names(&ops), ["change_primary_key"]);
    assert_eq!(
        ops[0].sql(),
        ["ALTER TABLE \"public\".\"p3\" RENAME CONSTRAINT \"p3_other\" TO \"p3_pkey\""]
    );
    assert_eq!(
        ops[0].inverse().sql(),
        ["ALTER TABLE \"public\".\"p3\" RENAME CONSTRAINT \"p3_pkey\" TO \"p3_other\""]
    );

    let plain = schema(vec![("p3", table(&columns))]);
    let keyed = schema(vec![("p3", p3)]);
    assert_eq!(names(&diff(&plain, &keyed)), ["add_primary_key"]);
    assert_eq!(names(&diff(&keyed, &plain)), ["drop_primary_key"]);
}

// A generated column whose expression changes is one set_expression, which
// on Postgres 15 and 16 drops the column and adds it back, so each index
// and constraint that names it is rebuilt too, since Postgres drops them
// with the column.
// covers: T-0003
#[test]
fn a_rebuilt_generated_column_rebuilds_what_names_it() {
    let mut g2 = col("integer");
    g2.generated = Some(crate::schema::Generated {
        expression: "(id * 2)".to_owned(),
        stored: true,
    });
    let mut g3 = g2.clone();
    g3.generated.as_mut().unwrap().expression = "(id * 3)".to_owned();
    let index = Index {
        definition: "CREATE INDEX t_g_idx ON public.t USING btree (g)".to_owned(),
        comment: None,
    };
    let other = Index {
        definition: "CREATE INDEX t_id_idx ON public.t USING btree (id)".to_owned(),
        comment: None,
    };
    let mut a = table(&[("id", col("integer")), ("g", g2)]);
    a.indexes.insert("t_g_idx".to_owned(), index);
    a.indexes.insert("t_id_idx".to_owned(), other);
    let mut b = a.clone();
    b.columns.get_mut("g").unwrap().generated = g3.generated;
    let ops = diff(&schema(vec![("t", a)]), &schema(vec![("t", b)]));
    assert_eq!(
        names(&ops),
        ["create_index", "drop_index", "set_expression"]
    );
    assert!(mentions("CREATE INDEX x ON public.t USING btree (g)", "g"));
    assert!(mentions("CHECK ((\"Odd\" > 0))", "Odd"));
    assert!(!mentions("CHECK ((name <> 'g'::text))", "g"));
    assert!(!mentions(
        "CREATE INDEX x ON public.t USING btree (gg)",
        "g"
    ));
}

fn every_kind() -> Vec<Op> {
    let t = q("t");
    let c = col("integer");
    let con = Constraint {
        kind: ConstraintKind::Check,
        definition: "CHECK ((a > 0))".to_owned(),
        deferrable: false,
        deferred: false,
        validated: true,
        comment: None,
    };
    let idx = Index {
        definition: "CREATE INDEX i ON public.t USING btree (a)".to_owned(),
        comment: None,
    };
    let swap = IdentitySwap {
        table: t.clone(),
        column: "a".to_owned(),
        default: "0".to_owned(),
        owned: None,
        identity: identity(),
        restores: false,
    };
    let ty = |n: &str| crate::ops::ColumnType {
        type_name: n.to_owned(),
        collation: None,
    };
    [
        OpKind::CreateSchema {
            name: "s".into(),
            comment: None,
        },
        OpKind::CreateExtension {
            name: "e".into(),
            schema: "s".into(),
        },
        OpKind::SetExtensionSchema {
            name: "e".into(),
            from: "a".into(),
            to: "b".into(),
        },
        OpKind::CreateTable {
            name: t.clone(),
            table: table(&[("a", c.clone())]),
            sequences: Vec::new(),
            form: Default::default(),
        },
        OpKind::AddColumn {
            table: t.clone(),
            name: "a".into(),
            column: c.clone(),
            sequences: Vec::new(),
        },
        OpKind::SetType {
            table: t.clone(),
            column: "a".into(),
            from: ty("integer"),
            to: ty("bigint"),
            generated: vec![],
            linked: vec![],
        },
        OpKind::DropExpression {
            table: t.clone(),
            name: "a".into(),
            column: Column {
                generated: Some(crate::schema::Generated {
                    expression: "1".into(),
                    stored: true,
                }),
                ..c.clone()
            },
        },
        OpKind::SetNotNull {
            table: t.clone(),
            column: "a".into(),
            from: false,
            to: true,
        },
        OpKind::ValidateNotNull {
            table: t.clone(),
            column: "a".into(),
        },
        OpKind::SetDefault {
            table: t.clone(),
            column: "a".into(),
            from: None,
            to: Some("1".into()),
        },
        OpKind::AddIdentity {
            table: t.clone(),
            column: "a".into(),
            identity: identity(),
            stored: false,
            next: None,
        },
        OpKind::SetIdentity {
            table: t.clone(),
            column: "a".into(),
            from: identity(),
            to: Identity {
                always: true,
                options: options(),
            },
        },
        OpKind::ReplaceDefaultWithIdentity(swap),
        OpKind::AddPrimaryKey {
            table: t.clone(),
            key: key("t_pkey", &["a"]),
        },
        OpKind::ChangePrimaryKey {
            table: t.clone(),
            from: key("x", &["a"]),
            to: key("t_pkey", &["a"]),
        },
        OpKind::AddConstraint {
            table: t.clone(),
            name: "c".into(),
            constraint: con.clone(),
        },
        OpKind::ValidateConstraint {
            table: t.clone(),
            name: "c".into(),
            constraint: con,
        },
        OpKind::CreateIndex {
            table: t.clone(),
            name: "i".into(),
            index: idx,
        },
        OpKind::SetTableOptions {
            table: t.clone(),
            from: vec![],
            to: vec!["fillfactor=90".into()],
        },
        OpKind::SetRowSecurity {
            table: t.clone(),
            from: (false, false),
            to: (true, true),
        },
        // Step 32's renames, which a rename decision or a `was` gives.
        OpKind::RenameTable {
            from: t.clone(),
            to: "u".into(),
            restores: false,
        },
        OpKind::RenameObject {
            table: t.clone(),
            what: crate::ops::Renamed::Constraint,
            from: "t_pkey".into(),
            to: "u_pkey".into(),
            restores: false,
        },
        OpKind::RenameObject {
            table: t.clone(),
            what: crate::ops::Renamed::Index,
            from: "__IDX_t_a_btree__".into(),
            to: "__IDX_u_a_btree__".into(),
            restores: false,
        },
        OpKind::RenameObject {
            table: t.clone(),
            what: crate::ops::Renamed::Sequence,
            from: "t_a_seq".into(),
            to: "u_a_seq".into(),
            restores: false,
        },
        OpKind::RenameColumn {
            table: t.clone(),
            from: "a".into(),
            to: "b".into(),
            restores: false,
        },
        OpKind::SetComment {
            target: CommentTarget::Table(t),
            from: None,
            to: Some("x".into()),
        },
    ]
    .into_iter()
    .map(Op::new)
    .collect()
}

// Every kind has an inverse, built from what it holds, whose inverse is the
// op again, and together they cover every kind's name.
// covers: T-0003, R-0553
#[test]
fn every_op_has_an_inverse_whose_inverse_is_the_op() {
    let mut seen = std::collections::BTreeSet::new();
    for op in every_kind() {
        let back = op.inverse();
        // drop_identity's inverse always reads the value it left, so the
        // diff's add_identity comes back as that inverse form.
        let again = match op.kind() {
            OpKind::AddIdentity {
                table,
                column,
                identity,
                stored: false,
                next,
            } => Op::new(OpKind::AddIdentity {
                table: table.clone(),
                column: column.clone(),
                identity: identity.clone(),
                stored: true,
                next: next.clone(),
            }),
            // Likewise replace_identity_with_default's inverse is the form
            // that restores, with no partitioned check (S30-26).
            OpKind::ReplaceDefaultWithIdentity(s) if !s.restores => {
                Op::new(OpKind::ReplaceDefaultWithIdentity(IdentitySwap {
                    restores: true,
                    ..s.clone()
                }))
            }
            _ => op.clone(),
        };
        assert_eq!(back.inverse(), again, "{}", op.name());
        assert!(
            !op.sql().is_empty() && !back.sql().is_empty(),
            "{}",
            op.name()
        );
        seen.insert(op.name());
        seen.insert(back.name());
    }
    for kind in KINDS {
        assert!(seen.contains(kind), "{kind}");
    }
}

// S30-28: the ops that drop or make t.a, either way, end the setting
// add_identity on t.a reads, and no other kind ends one.
// covers: T-0274, R-1132
#[test]
fn a_drop_or_a_make_ends_its_columns_stored_value() {
    let given = every_kind()
        .into_iter()
        .find_map(|op| op.given_value())
        .unwrap();
    let mut ending = std::collections::BTreeSet::new();
    for op in every_kind() {
        for op in [op.clone(), op.inverse()] {
            let ended = op.ended_values();
            if !ended.is_empty() {
                assert_eq!(ended, std::slice::from_ref(&given), "{}", op.name());
                ending.insert(op.name());
            }
        }
    }
    assert_eq!(
        ending.into_iter().collect::<Vec<_>>(),
        [
            "add_column",
            "create_table",
            "drop_column",
            "drop_table",
            "set_expression"
        ]
    );
}

// What each op does to data: a dropped table or column is lossy, a
// dropped generated column isn't, a type change is lossy unless it widens,
// and the rest change no row. Retires and irreversible are the values the
// steps that retire data and change it for good declare.
// covers: R-0556
#[test]
fn each_op_declares_its_data_effect() {
    let t = q("t");
    let ty = |n: &str| crate::ops::ColumnType {
        type_name: n.to_owned(),
        collation: None,
    };
    let set_type = |a: &str, b: &str| {
        Op::new(OpKind::SetType {
            table: t.clone(),
            column: "a".into(),
            from: ty(a),
            to: ty(b),
            generated: vec![],
            linked: vec![],
        })
        .data_effect()
    };
    assert_eq!(set_type("integer", "bigint"), DataEffect::None);
    assert_eq!(set_type("bigint", "integer"), DataEffect::Lossy);
    assert_eq!(
        set_type("character varying(5)", "character varying(8)"),
        DataEffect::None
    );
    assert_eq!(
        set_type("character varying(8)", "character varying(5)"),
        DataEffect::Lossy
    );
    assert_eq!(set_type("character varying(8)", "text"), DataEffect::None);
    assert_eq!(set_type("text", "integer"), DataEffect::Lossy);
    // Changes that keep every value, as Postgres only relabels most of them
    // (S30-14).
    assert_eq!(set_type("real", "double precision"), DataEffect::None);
    assert_eq!(set_type("double precision", "real"), DataEffect::Lossy);
    assert_eq!(set_type("numeric(10,2)", "numeric(12,2)"), DataEffect::None);
    assert_eq!(set_type("numeric(10,2)", "numeric"), DataEffect::None);
    assert_eq!(
        set_type("numeric(10,2)", "numeric(12,3)"),
        DataEffect::Lossy
    );
    assert_eq!(
        set_type("numeric(12,2)", "numeric(10,2)"),
        DataEffect::Lossy
    );
    assert_eq!(set_type("numeric", "numeric(12,2)"), DataEffect::Lossy);
    assert_eq!(
        set_type(
            "timestamp(3) without time zone",
            "timestamp without time zone"
        ),
        DataEffect::None
    );
    assert_eq!(
        set_type("timestamp(3) with time zone", "timestamp(5) with time zone"),
        DataEffect::None
    );
    assert_eq!(
        set_type(
            "timestamp without time zone",
            "timestamp(3) without time zone"
        ),
        DataEffect::Lossy
    );
    assert_eq!(
        set_type(
            "timestamp(3) without time zone",
            "timestamp(3) with time zone"
        ),
        DataEffect::Lossy
    );
    let mut generated = col("integer");
    generated.generated = Some(crate::schema::Generated {
        expression: "1".into(),
        stored: true,
    });
    let drop = |c: Column| {
        Op::new(OpKind::DropColumn {
            table: t.clone(),
            name: "a".into(),
            column: c,
            sequences: Vec::new(),
        })
    };
    assert_eq!(drop(col("integer")).data_effect(), DataEffect::Lossy);
    assert_eq!(drop(generated).data_effect(), DataEffect::None);
    assert_eq!(
        drop(col("integer")).inverse().data_effect(),
        DataEffect::None
    );
    for op in every_kind() {
        assert_eq!(op.data_effect(), DataEffect::None, "{}", op.name());
        match op.name() {
            // A column made generated again loses what was written to it. A
            // dropped identity's inverse starts from the next value read on
            // the database it ran on, so drop_identity loses nothing (fix 3).
            "create_table" | "drop_expression" => {
                assert_eq!(
                    op.inverse().data_effect(),
                    DataEffect::Lossy,
                    "{}",
                    op.name()
                )
            }
            _ => {}
        }
    }
    assert_eq!(
        [
            DataEffect::None,
            DataEffect::Retires,
            DataEffect::Lossy,
            DataEffect::Irreversible
        ]
        .map(DataEffect::as_str),
        ["none", "retires", "lossy", "irreversible"]
    );
}

// Each op declares how its step runs. Every kind here is tx; the planner
// keeps consecutive tx ops in one step, and puts a no-tx or batch op in a
// step of its own.
// covers: R-0555, R-0558
#[test]
fn each_op_declares_its_mode_and_the_planner_groups_by_it() {
    for op in every_kind() {
        assert_eq!(op.mode(), TxMode::Tx, "{}", op.name());
    }
    let mut ops = every_kind();
    ops.truncate(5);
    let one = plan(ops.clone());
    assert_eq!(one.steps.len(), 1);
    let mut no_tx = ops[4].clone();
    no_tx.set_mode(TxMode::NoTx);
    let mut batch = ops[4].clone();
    batch.set_mode(TxMode::Batch);
    let split = plan(vec![ops[0].clone(), no_tx, ops[1].clone(), batch]);
    let modes: Vec<TxMode> = split.steps.iter().map(|s| s.mode).collect();
    assert_eq!(modes, [TxMode::Tx, TxMode::NoTx, TxMode::Batch]);
    assert_eq!(split.steps[0].ops.len(), 2, "the two tx ops share a step");
    assert!(
        split
            .steps
            .iter()
            .all(|s| s.mode == TxMode::Tx || s.ops.len() == 1)
    );
    assert!(
        split.steps[1]
            .statements()
            .iter()
            .all(|s| !s.starts_with("LOCK"))
    );
    assert_eq!(
        [TxMode::Tx, TxMode::NoTx, TxMode::Batch].map(TxMode::as_str),
        ["tx", "no-tx", "batch"]
    );
}

// An op can declare that its step ends after it: whatever follows goes in
// a new transaction.
// covers: R-0987
#[test]
fn an_op_that_ends_its_step_starts_a_new_one_after_it() {
    let ops = every_kind();
    let first = ops[3].clone().ending_step();
    assert!(first.ends_step() && first.inverse().ends_step());
    let p = plan(vec![first, ops[4].clone(), ops[5].clone()]);
    let sizes: Vec<usize> = p.steps.iter().map(|s| s.ops.len()).collect();
    assert_eq!(sizes, [1, 2]);
    assert_eq!(p.steps[0].ops[0].name(), "create_table");
}

// A step's locks: each existing table its ops touch, at the strongest mode
// any of them takes there, sorted by name, leaving out what it creates.
// covers: R-0558, R-0554
#[test]
fn a_step_locks_each_table_once_at_its_strongest_mode() {
    let comment = Op::new(OpKind::SetComment {
        target: CommentTarget::Table(q("b")),
        from: None,
        to: Some("x".into()),
    });
    let fk = Op::new(OpKind::AddConstraint {
        table: q("b"),
        name: "f".into(),
        constraint: fk("FOREIGN KEY (x) REFERENCES public.a(id)"),
    });
    let drop = Op::new(OpKind::DropColumn {
        table: q("a"),
        name: "y".into(),
        column: col("integer"),
        sequences: Vec::new(),
    });
    let create = Op::new(OpKind::CreateTable {
        name: q("c"),
        table: table(&[]),
        sequences: Vec::new(),
        form: Default::default(),
    });
    let p = plan(vec![comment, fk, drop, create]);
    assert_eq!(
        p.steps[0].locks,
        [
            (q("a"), LockLevel::AccessExclusive),
            (q("b"), LockLevel::ShareRowExclusive),
        ]
    );
    // Two modes no one of which covers the other's conflicts take the
    // weakest that covers both (S30-11): an index and a comment on one
    // table, SHARE and SHARE UPDATE EXCLUSIVE, take SHARE ROW EXCLUSIVE.
    let index = Op::new(OpKind::CreateIndex {
        table: q("b"),
        name: "i".into(),
        index: Index {
            definition: "CREATE INDEX i ON public.b USING btree (x)".to_owned(),
            comment: None,
        },
    });
    let comment = Op::new(OpKind::SetComment {
        target: CommentTarget::Table(q("b")),
        from: None,
        to: Some("x".into()),
    });
    let p = plan(vec![index, comment]);
    assert_eq!(p.steps[0].locks, [(q("b"), LockLevel::ShareRowExclusive)]);
    use crate::plan::merge;
    use LockLevel::*;
    assert_eq!(merge(RowShare, ShareUpdateExclusive), ShareUpdateExclusive);
    assert_eq!(merge(AccessShare, RowExclusive), RowExclusive);
    assert_eq!(merge(RowShare, RowExclusive), RowExclusive);
    assert_eq!(merge(Share, Share), Share);
    assert_eq!(merge(Exclusive, AccessShare), Exclusive);
}

fn manifest(models: &[&'static ModelMeta]) -> Manifest {
    Manifest::new("/m", models, &[])
}

const fn column(name: &'static str, field: &'static str) -> ColumnMeta {
    ColumnMeta {
        name,
        field,
        sql_type: "integer",
        nullable: true,
        default: None,
        identity: false,
        generated: None,
        was: &[],
        comment: None,
        labels: &[],
        secret: false,
        decimal: false,
    }
}

const fn model(
    rust_name: &'static str,
    table: &'static str,
    columns: &'static [ColumnMeta],
    indexes: &'static [IndexMeta],
    constraints: &'static [ConstraintMeta],
) -> ModelMeta {
    ModelMeta {
        rust_name,
        schema: None,
        table,
        columns,
        primary_key: &[],
        indexes,
        constraints,
        was: &[],
        comment: None,
        extensions: &[],
        storage: None,
    }
}

// Two models' generated unique constraints that share a name, and an
// explicit index name equal to another model's table, are refused before
// any SQL runs, naming both models and fields and saying to give one an
// explicit name; the same names in two schemas are no clash.
// covers: R-0547
#[test]
fn two_objects_sharing_a_relation_name_are_refused() {
    static A: ModelMeta = model(
        "A",
        "a",
        &[column("b_c", "bc")],
        &[],
        &[ConstraintMeta {
            name: "__UNQ_a_b_c__",
            kind: MetaKind::Unique,
            definition: "UNIQUE (\"b_c\")",
        }],
    );
    static AB: ModelMeta = model(
        "AB",
        "a_b",
        &[column("c", "c")],
        &[],
        &[ConstraintMeta {
            name: "__UNQ_a_b_c__",
            kind: MetaKind::Unique,
            definition: "UNIQUE (\"c\")",
        }],
    );
    let e = check_names(&manifest(&[&A, &AB])).unwrap_err();
    assert_eq!(e.exit_code(), 2);
    let message = e.to_string();
    for part in [
        "`A`",
        "`AB`",
        "`bc`",
        "`c`",
        "__UNQ_a_b_c__",
        "explicit `name`",
    ] {
        assert!(message.contains(part), "{part}: {message}");
    }
    // Nothing is written: the DDL is refused before its first statement.
    assert!(matches!(
        crate::scratch::model_ddl(&manifest(&[&A, &AB])),
        Err(Error::NameClash { .. })
    ));

    static T: ModelMeta = model("Thing", "things", &[column("id", "id")], &[], &[]);
    static I: ModelMeta = model(
        "Other",
        "other",
        &[column("x", "x")],
        &[IndexMeta {
            name: "things",
            key: "\"x\"",
            unique: false,
            method: "btree",
            predicate: None,
            include: None,
            nulls_not_distinct: false,
        }],
        &[],
    );
    let message = check_names(&manifest(&[&T, &I])).unwrap_err().to_string();
    for part in [
        "table `things` of model `Thing`",
        "index `things` of model `Other`",
        "`x`",
    ] {
        assert!(message.contains(part), "{part}: {message}");
    }

    static S: ModelMeta = ModelMeta {
        schema: Some("other_schema"),
        ..model("Thing2", "things", &[column("id", "id")], &[], &[])
    };
    check_names(&manifest(&[&T, &S])).unwrap();
}
