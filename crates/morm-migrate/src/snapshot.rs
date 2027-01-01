//! Everything the catalog holds of a database's own relations, what hangs
//! on them, and its schemas and extensions, for the proof's comparison
//! after up and down (R-0591, step 32's review 2, S32-21).
//!
//! The [`Schema`](crate::Schema) IR holds what models declare, and
//! `attached` what the down of a dropped table or column makes again: each
//! is a list of properties someone wrote, so neither can find what neither
//! knows. This reads it the other way round: each catalog row whole, as
//! `to_jsonb` gives it, less the columns named here as not a property of
//! the schema, with each reference to another object replaced by its name.
//! A property not thought of, or one a later Postgres adds a column for,
//! is compared like the rest, and so refused, not lost.
//!
//! **Left out**, since they say nothing a schema means: OIDs, file nodes
//! and transaction horizons; sizes and row estimates; `relhas...` flags
//! Postgres clears lazily; the physical number and size of a column, its
//! declared list dimensions, which Postgres ignores, and the values it
//! filled in when added (`attmissingval`); an index's own column names;
//! gathered statistics; a sequence's position, which goes with the data;
//! and the column options named `pg_...`, which Postgres keeps for itself
//! and no DDL can set: `pg_attver`, in 15 from 15.20 and 16 from 16.16. Of an extension's own objects, which its script makes, each function is
//! read whole, and each other's owner and grants: a person may have changed
//! either, and the script doesn't put it back (S32-34). A dropped column comes back
//! last, so a table's column order is compared only where the whole table
//! was dropped ([`lost`]).

use std::collections::BTreeMap;

use tokio_postgres::Client;

use crate::error::Result;
use crate::schema::QualifiedName;

/// What [`read`] found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    /// Each object, by what it is and its name, with its properties.
    objects: BTreeMap<String, BTreeMap<String, String>>,
    /// Each table's OID, which says whether it's the same table, and its
    /// columns, in order.
    orders: BTreeMap<QualifiedName, (u32, Vec<String>)>,
}

/// The relations read: every one of the database's own, but its schemas'
/// that Postgres and morm's ledger own.
const RELS: &str = "WITH rel AS MATERIALIZED (SELECT c.*, n.nspname, \
     format('%I.%I', n.nspname, c.relname) AS full_name, \
     CASE c.relkind WHEN 'S' THEN 'sequence' WHEN 'v' THEN 'view' \
     WHEN 'm' THEN 'materialized view' WHEN 'i' THEN 'index' WHEN 'I' THEN 'index' \
     WHEN 'c' THEN 'type' WHEN 'f' THEN 'foreign table' ELSE 'table' END AS what, c.oid AS id \
     FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
     WHERE n.nspname !~ '^pg_' AND n.nspname NOT IN ('information_schema', '_morm')) ";

/// An ACL's entries, sorted, with the default filled in: who holds what,
/// whether they can grant it, and who granted it.
fn acl(acl: &str, default: &str) -> String {
    format!(
        "(SELECT to_jsonb(array_agg(e ORDER BY e)) FROM (SELECT CASE WHEN x.grantee = 0 THEN \
         'PUBLIC' ELSE x.grantee::regrole::text END || ' ' || x.privilege_type || \
         CASE WHEN x.is_grantable THEN ' with grant option' ELSE '' END || ' by ' || \
         x.grantor::regrole::text AS e FROM aclexplode(COALESCE({acl}, {default})) x) q)"
    )
}

/// What makes the `pg_depend` row `d` one of an extension's own object.
const MEMBER: &str = "d.refclassid = 'pg_extension'::regclass AND d.deptype = 'e'";

/// The SQL that reads the owner and grants of each object of an extension
/// in `catalog`, whose columns start with `prefix`, its kind for
/// `acldefault()` being `kind`, where `also` holds.
fn rights(catalog: &str, prefix: &str, kind: char, also: &str) -> String {
    format!(
        "SELECT pg_describe_object(d.classid, d.objid, 0), jsonb_build_object(\
         'owner', o.{prefix}owner::regrole, 'grants', {}) \
         FROM pg_depend d JOIN {catalog} o ON o.oid = d.objid \
         WHERE d.classid = '{catalog}'::regclass AND d.objsubid = 0 AND {MEMBER}{also}",
        acl(
            &format!("o.{prefix}acl"),
            &format!("acldefault('{kind}', o.{prefix}owner)")
        )
    )
}

/// The SQL that reads each kind: an object's name and its properties, a
/// `jsonb` object.
fn queries() -> Vec<String> {
    let names = |list: &str, rel: &str| {
        format!(
            "(SELECT to_jsonb(array_agg(a.attname ORDER BY k.i)) FROM unnest({list}) \
             WITH ORDINALITY k(n, i) JOIN pg_attribute a ON a.attrelid = {rel} AND a.attnum = k.n)"
        )
    };
    let sorted = |list: &str, rel: &str| {
        format!(
            "(SELECT to_jsonb(array_agg(a.attname ORDER BY a.attname)) FROM pg_attribute a \
             WHERE a.attrelid = {rel} AND a.attnum = ANY ({list}))"
        )
    };
    vec![
        // Relations.
        format!(
            "SELECT c.what || ' ' || c.full_name, (to_jsonb(r) - '{{oid, relname, relnamespace, \
             reltype, reloftype, relowner, relam, relfilenode, reltablespace, relpages, \
             reltuples, relallvisible, relallfrozen, reltoastrelid, relhasindex, relnatts, \
             relchecks, relhasrules, relhastriggers, relhassubclass, relrewrite, relfrozenxid, \
             relminmxid, relacl, reloptions, relpartbound}}'::text[]) || jsonb_build_object(\
             'owner', c.relowner::regrole, \
             'access method', (SELECT amname FROM pg_am WHERE oid = c.relam), \
             'tablespace', (SELECT spcname FROM pg_tablespace WHERE oid = c.reltablespace), \
             'type (OF)', NULLIF(c.reloftype, 0)::regtype, \
             'partition bound', pg_get_expr(c.relpartbound, c.oid), \
             'partition key', CASE WHEN c.relkind = 'p' THEN pg_get_partkeydef(c.oid) END, \
             'options', (SELECT to_jsonb(array_agg(o ORDER BY o)) FROM unnest(c.reloptions) o), \
             'toast options', (SELECT to_jsonb(array_agg(o ORDER BY o)) FROM pg_class t, \
               unnest(t.reloptions) o WHERE t.oid = c.reltoastrelid), \
             'parents', (SELECT to_jsonb(array_agg(i.inhparent::regclass ORDER BY i.inhseqno)) \
               FROM pg_inherits i WHERE i.inhrelid = c.oid), \
             'subscriptions', (SELECT to_jsonb(array_agg(s.subname ORDER BY s.subname)) \
               FROM pg_subscription_rel sr JOIN pg_subscription s ON s.oid = sr.srsubid \
               WHERE sr.srrelid = c.oid), \
             'foreign server', (SELECT s.srvname || ' ' || COALESCE(f.ftoptions::text, '') \
               FROM pg_foreign_table f JOIN pg_foreign_server s ON s.oid = f.ftserver \
               WHERE f.ftrelid = c.oid), \
             'grants', CASE WHEN c.relkind NOT IN ('i', 'I', 'c') THEN {grants} END, \
             'grants on its row type', (SELECT {type_grants} FROM pg_type t \
               WHERE t.oid = c.reltype)) \
             FROM rel c JOIN pg_class r ON r.oid = c.oid",
            grants = acl(
                "c.relacl",
                "acldefault(CASE c.relkind WHEN 'S' THEN 's' ELSE 'r' END::\"char\", c.relowner)"
            ),
            type_grants = acl("t.typacl", "acldefault('T', t.typowner)"),
        ),
        // Columns.
        format!(
            "SELECT 'column ' || c.full_name || '.' || quote_ident(a.attname), \
             (to_jsonb(a) - '{{attrelid, attname, atttypid, atttypmod, attstattarget, attlen, \
             attnum, attndims, attcacheoff, attbyval, attalign, atthasdef, atthasmissing, \
             attmissingval, attisdropped, attcollation, attacl, attoptions}}'::text[]) \
             || jsonb_build_object('type', format_type(a.atttypid, a.atttypmod), \
             'collation', NULLIF(a.attcollation, 0)::regcollation, \
             'default', (SELECT pg_get_expr(d.adbin, d.adrelid) FROM pg_attrdef d \
               WHERE d.adrelid = a.attrelid AND d.adnum = a.attnum), \
             'statistics target', NULLIF(a.attstattarget, -1), \
             'options', (SELECT to_jsonb(array_agg(o ORDER BY o)) FROM unnest(a.attoptions) o \
               WHERE o !~ '^pg_'), \
             'grants', {}) \
             FROM rel c JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum > 0 \
             AND NOT a.attisdropped WHERE c.relkind NOT IN ('i', 'I', 'S')",
            acl("a.attacl", "acldefault('c', c.relowner)")
        ),
        // Indexes.
        "SELECT 'index ' || c.full_name, (to_jsonb(x) - '{indexrelid, indrelid, indcheckxmin, \
         indkey, indcollation, indclass, indoption, indexprs, indpred}'::text[]) \
         || jsonb_build_object('definition', pg_get_indexdef(x.indexrelid), \
         'statistics targets', (SELECT to_jsonb(array_agg(NULLIF(a.attstattarget, -1) \
           ORDER BY a.attnum)) FROM pg_attribute a WHERE a.attrelid = x.indexrelid)) \
         FROM rel c JOIN pg_index x ON x.indexrelid = c.oid"
            .to_owned(),
        // Constraints, Postgres 18's NOT NULL ones among them.
        "SELECT 'constraint ' || quote_ident(k.conname) || ' on ' || c.full_name, \
         (to_jsonb(k) - '{oid, conname, connamespace, conrelid, contypid, conindid, conparentid, \
         confrelid, conkey, confkey, conpfeqop, conppeqop, conffeqop, confdelsetcols, conexclop, \
         conbin}'::text[]) || jsonb_build_object('definition', pg_get_constraintdef(k.oid), \
         'index', NULLIF(k.conindid, 0)::regclass, \
         'parent', (SELECT p.conname FROM pg_constraint p WHERE p.oid = k.conparentid), \
         'operators', concat_ws(' ', k.conpfeqop::regoperator[]::text, \
           k.conppeqop::regoperator[]::text, k.conffeqop::regoperator[]::text, \
           k.conexclop::regoperator[]::text)) \
         FROM rel c JOIN pg_constraint k ON k.conrelid = c.oid"
            .to_owned(),
        // Triggers; one of Postgres's own is named by its constraint, since
        // its name holds an OID.
        "SELECT CASE WHEN t.tgisinternal THEN 'the trigger ' || t.tgfoid::regproc || ' of ' || \
         COALESCE((SELECT 'constraint ' || quote_ident(k.conname) || ' on ' || \
           k.conrelid::regclass FROM pg_constraint k WHERE k.oid = t.tgconstraint), 'its parent') \
         ELSE 'trigger ' || quote_ident(t.tgname) END || ' on ' || c.full_name, \
         (to_jsonb(t) - '{oid, tgrelid, tgparentid, tgname, tgfoid, tgconstrrelid, \
         tgconstrindid, tgconstraint, tgattr, tgargs, tgqual}'::text[]) \
         || jsonb_build_object('definition', CASE WHEN NOT t.tgisinternal \
           THEN pg_get_triggerdef(t.oid) END) \
         FROM rel c JOIN pg_trigger t ON t.tgrelid = c.oid"
            .to_owned(),
        // Rules, a view's own aside, which is its definition.
        "SELECT 'rule ' || quote_ident(r.rulename) || ' on ' || c.full_name, \
         (to_jsonb(r) - '{oid, rulename, ev_class, ev_qual, ev_action}'::text[]) \
         || jsonb_build_object('definition', pg_get_ruledef(r.oid)) \
         FROM rel c JOIN pg_rewrite r ON r.ev_class = c.oid AND r.rulename <> '_RETURN'"
            .to_owned(),
        // Policies.
        "SELECT 'policy ' || quote_ident(p.polname) || ' on ' || c.full_name, \
         (to_jsonb(p) - '{oid, polname, polrelid, polroles, polqual, polwithcheck}'::text[]) \
         || jsonb_build_object('roles', (SELECT to_jsonb(array_agg(e ORDER BY e)) FROM \
           (SELECT CASE WHEN o = 0 THEN 'PUBLIC' ELSE o::regrole::text END AS e \
           FROM unnest(p.polroles) o) q), \
         'using', pg_get_expr(p.polqual, p.polrelid), \
         'with check', pg_get_expr(p.polwithcheck, p.polrelid)) \
         FROM rel c JOIN pg_policy p ON p.polrelid = c.oid"
            .to_owned(),
        // Extended statistics, their columns as a set: Postgres keeps them
        // in the table's column order.
        format!(
            "SELECT 'statistics ' || format('%I.%I', (SELECT nspname FROM pg_namespace \
             WHERE oid = x.stxnamespace), x.stxname), (to_jsonb(x) - '{{oid, stxrelid, stxname, \
             stxnamespace, stxowner, stxstattarget, stxkeys, stxkind, stxexprs}}'::text[]) \
             || jsonb_build_object('table', c.full_name, 'owner', x.stxowner::regrole, \
             'statistics target', NULLIF(x.stxstattarget, -1), \
             'kinds', (SELECT to_jsonb(array_agg(k ORDER BY k)) FROM unnest(x.stxkind) k), \
             'columns', {}, \
             'expressions', (SELECT to_jsonb(array_agg(e ORDER BY e)) \
               FROM unnest(pg_get_statisticsobjdef_expressions(x.oid)) e)) \
             FROM rel c JOIN pg_statistic_ext x ON x.stxrelid = c.oid",
            sorted("x.stxkeys::int2[]", "x.stxrelid")
        ),
        // Sequences.
        "SELECT 'sequence ' || c.full_name, (to_jsonb(s) - '{seqrelid, seqtypid}'::text[]) \
         || jsonb_build_object('type', s.seqtypid::regtype, 'column', \
         (SELECT to_jsonb(format('%s.%I', d.refobjid::regclass, a.attname) || \
           CASE d.deptype WHEN 'i' THEN ' (identity)' ELSE '' END) \
           FROM pg_depend d JOIN pg_attribute a ON a.attrelid = d.refobjid \
           AND a.attnum = d.refobjsubid WHERE d.classid = 'pg_class'::regclass \
           AND d.objid = c.oid AND d.refclassid = 'pg_class'::regclass \
           AND d.deptype IN ('a', 'i'))) \
         FROM rel c JOIN pg_sequence s ON s.seqrelid = c.oid"
            .to_owned(),
        // Publication memberships.
        format!(
            "SELECT 'publication ' || (SELECT quote_ident(pubname) FROM pg_publication \
             WHERE oid = p.prpubid) || ' of ' || c.full_name, \
             (to_jsonb(p) - '{{oid, prpubid, prrelid, prqual, prattrs}}'::text[]) \
             || jsonb_build_object('where', pg_get_expr(p.prqual, p.prrelid), 'columns', {}) \
             FROM rel c JOIN pg_publication_rel p ON p.prrelid = c.oid",
            names("p.prattrs::int2[]", "p.prrelid")
        ),
        // The schemas whose tables a publication publishes, all of them: it
        // goes with the schema, and making that again doesn't bring it back.
        "SELECT 'publication ' || (SELECT quote_ident(pubname) FROM pg_publication \
         WHERE oid = p.pnpubid) || ' of the tables in schema ' || quote_ident(n.nspname), \
         jsonb_build_object('tables in schema', true) \
         FROM pg_publication_namespace p JOIN pg_namespace n ON n.oid = p.pnnspid"
            .to_owned(),
        // Schemas and extensions, which a model's going can drop too.
        format!(
            "SELECT 'schema ' || quote_ident(n.nspname), jsonb_build_object(\
             'owner', n.nspowner::regrole, 'grants', {grants}, 'default grants', \
             (SELECT to_jsonb(array_agg(d.defaclrole::regrole || ' ' || d.defaclobjtype::text \
               || ' ' || d.defaclacl::text ORDER BY d.oid)) FROM pg_default_acl d \
               WHERE d.defaclnamespace = n.oid)) \
             FROM pg_namespace n WHERE n.nspname !~ '^pg_' \
             AND n.nspname NOT IN ('information_schema', '_morm')",
            grants = acl("n.nspacl", "acldefault('n', n.nspowner)")
        ),
        "SELECT 'extension ' || quote_ident(e.extname), jsonb_build_object(\
         'version', e.extversion, 'owner', e.extowner::regrole, \
         'schema', e.extnamespace::regnamespace, 'condition', e.extcondition) \
         FROM pg_extension e"
            .to_owned(),
        // An extension's functions, and the rights on its other objects. A
        // relation of its own in no schema of Postgres's is read above.
        format!(
            "SELECT pg_describe_object(d.classid, d.objid, 0), (to_jsonb(p) - '{{oid, proname, \
             pronamespace, proowner, prolang, provariadic, prosupport, prorettype, proargtypes, \
             proallargtypes, protrftypes, proargdefaults, prosqlbody, proacl}}'::text[]) \
             || jsonb_build_object('owner', p.proowner::regrole, 'grants', {}) \
             FROM pg_depend d JOIN pg_proc p ON p.oid = d.objid \
             WHERE d.classid = 'pg_proc'::regclass AND {MEMBER}",
            acl("p.proacl", "acldefault('f', p.proowner)")
        ),
        rights("pg_type", "typ", 'T', ""),
        rights("pg_language", "lan", 'l', ""),
        rights("pg_foreign_data_wrapper", "fdw", 'F', ""),
        rights("pg_foreign_server", "srv", 'S', ""),
        rights(
            "pg_class",
            "rel",
            'r',
            " AND o.relkind <> 'S' AND o.relnamespace::regnamespace::text ~ '^pg_'",
        ),
        // Comments, security labels, and what depends on an extension or
        // belongs to one, on any object that isn't Postgres's own.
        "SELECT pg_describe_object(classoid, objoid, objsubid), \
         jsonb_build_object('comment', description) \
         FROM pg_description WHERE objoid >= 16384"
            .to_owned(),
        "SELECT pg_describe_object(classoid, objoid, objsubid), \
         jsonb_build_object('security label for ' || provider, label) \
         FROM pg_seclabel WHERE objoid >= 16384"
            .to_owned(),
        "SELECT pg_describe_object(d.classid, d.objid, d.objsubid), \
         jsonb_build_object(CASE d.deptype WHEN 'x' THEN 'depends on extension ' ELSE \
         'belongs to extension ' END || (SELECT quote_ident(extname) FROM pg_extension \
         WHERE oid = d.refobjid), true) FROM pg_depend d \
         WHERE d.refclassid = 'pg_extension'::regclass AND d.deptype IN ('x', 'e') \
         AND NOT (d.classid = 'pg_trigger'::regclass AND EXISTS (SELECT 1 FROM pg_trigger t \
         WHERE t.oid = d.objid AND t.tgisinternal))"
            .to_owned(),
    ]
}

/// Reads `client`'s database.
pub async fn read(client: &Client) -> Result<Snapshot> {
    client
        .batch_execute("BEGIN READ ONLY; SET LOCAL search_path = pg_catalog")
        .await?;
    let read = read_in(client).await;
    let end = client.batch_execute("COMMIT").await;
    let read = read?;
    end?;
    Ok(read)
}

async fn read_in(client: &Client) -> Result<Snapshot> {
    let mut out = Snapshot::default();
    for q in queries() {
        let sql = format!(
            "{RELS}, q(object, props) AS ({q}) SELECT object, key, value \
             FROM q, jsonb_each_text(props) ORDER BY 1, 2, 3"
        );
        for r in client.query(sql.as_str(), &[]).await? {
            let object: Option<String> = r.get(0);
            let value: Option<String> = r.get(2);
            // A property that isn't there reads as one Postgres lacks.
            let (Some(object), Some(mut value)) = (object, value) else {
                continue;
            };
            let props = out.objects.entry(object).or_default();
            let key: String = r.get(1);
            // Two of one name, such as a self-referencing key's triggers.
            if let Some(first) = props.get(&key) {
                value = format!("{first}, {value}");
            }
            props.insert(key, value);
        }
    }
    for r in client
        .query(
            &format!(
                "{RELS} SELECT c.nspname::text, c.relname::text, \
                 array_agg(a.attname::text ORDER BY a.attnum), c.id FROM rel c \
                 JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum > 0 \
                 AND NOT a.attisdropped WHERE c.relkind IN ('r', 'p') GROUP BY 1, 2, 4"
            ),
            &[],
        )
        .await?
    {
        let (schema, name): (String, String) = (r.get(0), r.get(1));
        out.orders
            .insert(QualifiedName::new(schema, name), (r.get(3), r.get(2)));
    }
    Ok(out)
}

/// What `now` holds otherwise than `was`, each naming the object and the
/// property: what up and down together lost or changed. The column order
/// is compared for a table that was dropped and made again alone: a column
/// dropped from a table that stayed comes back last.
pub fn lost(was: &Snapshot, now: &Snapshot) -> Vec<String> {
    let mut out = Vec::new();
    for (object, props) in &was.objects {
        let none = BTreeMap::new();
        let have = match now.objects.get(object) {
            Some(have) => have,
            // Read for what's on it alone, a comment, a label or its
            // extension: it may well be there without it.
            None if props.keys().all(|k| noted(k)) => &none,
            None => {
                out.push(format!("{object} is gone"));
                continue;
            }
        };
        for (key, value) in props {
            match have.get(key) {
                Some(v) if v == value => {}
                Some(v) => out.push(format!(
                    "{object}: its {} was {value}, and is {v}",
                    named(key)
                )),
                None => out.push(format!("{object}: its {} was {value}", named(key))),
            }
        }
        for (key, value) in have {
            if !props.contains_key(key) {
                out.push(format!(
                    "{object}: its {} is {value}, and there was none",
                    named(key)
                ));
            }
        }
    }
    for (object, props) in &now.objects {
        if was.objects.contains_key(object) {
            continue;
        }
        out.push(match props.first_key_value() {
            Some((key, value)) if props.keys().all(|k| noted(k)) => {
                format!("{object}: its {key} is {value}, and there was none")
            }
            _ => format!("{object} is there, and wasn't"),
        });
    }
    for (table, (oid, a)) in &was.orders {
        if let Some((again, b)) = now.orders.get(table)
            && oid != again
            && a != b
        {
            out.push(format!(
                "table {table}: its columns were in the order {}, and are in {}",
                a.join(", "),
                b.join(", ")
            ));
        }
    }
    out
}

/// Whether `key` is what a catalog of notes on other objects gives.
fn noted(key: &str) -> bool {
    [
        "comment",
        "security label for ",
        "depends on extension ",
        "belongs to extension ",
    ]
    .iter()
    .any(|p| key.starts_with(p))
}

/// A catalog column's name as a person would say it, where one wouldn't
/// guess it.
fn named(key: &str) -> &str {
    match key {
        "relpersistence" => "persistence (relpersistence)",
        "ev_enabled" => "state (ev_enabled)",
        "tgenabled" => "state (tgenabled)",
        "attstorage" => "storage (attstorage)",
        "attcompression" => "compression (attcompression)",
        "relreplident" => "replica identity (relreplident)",
        "relkind" => "kind (relkind)",
        k => k,
    }
}
