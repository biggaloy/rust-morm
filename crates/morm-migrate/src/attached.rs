//! What a table, a column, an index or a constraint holds that its
//! definition in the IR doesn't, and that its drop takes with it (step
//! 32's reviews, S32-3 and S32-21): a table's triggers, row security
//! policies, rules, extended statistics, grants, publication memberships,
//! security labels, replica identity and owner; a column's settings, its
//! sequence's name, comment, persistence and grants, and its named `NOT
//! NULL`; an index's tablespace, statistics targets and place as the one
//! the table is clustered on. Each is read from the catalog with the SQL
//! that makes it again, so the down puts it back
//! ([`OpKind::Attached`](crate::ops::OpKind::Attached)). What `CREATE
//! TABLE` alone can say is in [`TableForm`].
//!
//! This is a list someone wrote, so it can miss a property. The proof
//! doesn't rely on it: it compares the whole catalog before the up with
//! the one after the down (`snapshot`), and refuses what differs, naming
//! it.
//!
//! Every read runs with `search_path` set to `pg_catalog`, so each
//! definition names every object of the user's schemas with its schema, as
//! the reader prints the rest.

use tokio_postgres::Client;

use crate::error::Result;
use crate::ops::{AttachedItem, AttachedTo, TableForm, literal, qualified, quote};
use crate::schema::QualifiedName;

/// The table's `regclass`, from `$1` and `$2`.
const REL: &str = "pg_catalog.to_regclass(pg_catalog.format('%I.%I', $1::text, $2::text))";

/// What [`read`] found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// What the down can make again.
    pub items: Vec<AttachedItem>,
    /// What it can't, each naming the object and how to go on.
    pub refused: Vec<String>,
}

fn item(kind: &str, name: String, create: Vec<String>, drop: Option<String>) -> AttachedItem {
    AttachedItem {
        kind: kind.to_owned(),
        name,
        create,
        drop,
    }
}

fn comment(on: String, text: Option<String>) -> Option<String> {
    text.map(|t| format!("COMMENT ON {on} IS {}", literal(&t)))
}

/// `GRANT`s putting back an ACL's entries, as `aclexplode` gives them:
/// `(grantee, privilege, grantable)`, the grantee `None` for the owner.
/// The owner's are put back only when they aren't its default, by
/// revoking all from the role that makes the object again, which owns it,
/// and granting back what it had.
fn grants(
    on: &str,
    columns: Option<&str>,
    rows: &[(Option<String>, String, bool)],
    owner_default: bool,
) -> Vec<String> {
    let cols = columns.map(|c| format!(" ({c})")).unwrap_or_default();
    let mut out = Vec::new();
    if !owner_default {
        out.push(format!("REVOKE ALL{cols} ON {on} FROM CURRENT_USER"));
    }
    for (grantee, privilege, grantable) in rows {
        let to = match grantee {
            None if owner_default => continue,
            None => "CURRENT_USER".to_owned(),
            Some(g) => g.clone(),
        };
        out.push(format!(
            "GRANT {privilege}{cols} ON {on} TO {to}{}",
            if *grantable { " WITH GRANT OPTION" } else { "" }
        ));
    }
    out
}

/// The ACL entries of `acl_sql`, an `aclitem[]` expression over `c`, a
/// `pg_class` row, with whether the owner's match its default, `default`.
async fn acl(
    client: &Client,
    sql: &str,
    params: &[&(dyn tokio_postgres::types::ToSql + Sync)],
) -> Result<Vec<(Option<String>, String, bool)>> {
    Ok(client
        .query(sql, params)
        .await?
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2)))
        .collect())
}

/// What `table`, or the `of` of it, holds that its drop or change takes
/// with it, read on `client` (database A, at the chain's state).
pub async fn read(client: &Client, table: &QualifiedName, of: &AttachedTo) -> Result<Found> {
    client
        .batch_execute("BEGIN READ ONLY; SET LOCAL search_path = pg_catalog")
        .await?;
    let found = read_in(client, table, of).await;
    let end = client.batch_execute("COMMIT").await;
    let found = found?;
    end?;
    Ok(found)
}

/// `table`'s form: what `CREATE TABLE` says of it that the IR doesn't hold,
/// read with [`read`]'s `search_path` or any other.
pub async fn form(client: &Client, table: &QualifiedName) -> Result<TableForm> {
    let r = client
        .query_one(
            &format!(
                "SELECT ARRAY(SELECT a.attname::text FROM pg_catalog.pg_attribute a \
                 WHERE a.attrelid = c.oid AND a.attnum > 0 AND NOT a.attisdropped \
                 ORDER BY a.attnum), c.relpersistence = 'u', \
                 (SELECT amname::text FROM pg_catalog.pg_am WHERE oid = c.relam \
                  AND amname <> 'heap'), \
                 (SELECT spcname::text FROM pg_catalog.pg_tablespace \
                  WHERE oid = c.reltablespace), \
                 COALESCE((SELECT t.reloptions FROM pg_catalog.pg_class t \
                  WHERE t.oid = c.reltoastrelid), '{{}}') \
                 FROM pg_catalog.pg_class c WHERE c.oid = {REL}"
            ),
            &[&table.schema, &table.name],
        )
        .await?;
    Ok(TableForm {
        columns: r.get(0),
        unlogged: r.get(1),
        access_method: r.get(2),
        tablespace: r.get(3),
        toast: r.get(4),
    })
}

async fn read_in(client: &Client, table: &QualifiedName, of: &AttachedTo) -> Result<Found> {
    let t = qualified(table);
    let (s, n) = (table.schema.as_str(), table.name.as_str());
    let mut found = Found::default();
    let column = match of {
        AttachedTo::Table => {
            indexes(client, table, None, &mut found).await?;
            None
        }
        AttachedTo::Column(c) => Some(c.as_str()),
        AttachedTo::Index(i) => {
            indexes(client, table, Some(i), &mut found).await?;
            return Ok(found);
        }
        AttachedTo::Identity(c) => {
            // Its privileges and comment go with its next value
            // (`Op::given_value`).
            sequences(client, table, Some(c), false, &mut found).await?;
            return Ok(found);
        }
        AttachedTo::NotNull(c) => {
            not_nulls(client, table, Some(c), &mut found).await?;
            return Ok(found);
        }
        AttachedTo::Type(c) => {
            columns(client, table, Some(c), true, &mut found).await?;
            return Ok(found);
        }
    };
    sequences(client, table, column, true, &mut found).await?;
    not_nulls(client, table, column, &mut found).await?;
    if column.is_none() {
        // Triggers, other than Postgres's own and a partition's copies.
        for r in client
            .query(
                &format!(
                    "SELECT t.tgname::text, pg_catalog.pg_get_triggerdef(t.oid), \
                     t.tgenabled::text, pg_catalog.obj_description(t.oid, 'pg_trigger') \
                     FROM pg_catalog.pg_trigger t WHERE t.tgrelid = {REL} \
                     AND NOT t.tgisinternal AND t.tgparentid = 0 ORDER BY 1"
                ),
                &[&s, &n],
            )
            .await?
        {
            let name: String = r.get(0);
            let mut create = vec![r.get::<_, String>(1)];
            let enabled: String = r.get(2);
            let how = match enabled.as_str() {
                "D" => Some("DISABLE TRIGGER"),
                "R" => Some("ENABLE REPLICA TRIGGER"),
                "A" => Some("ENABLE ALWAYS TRIGGER"),
                _ => None,
            };
            if let Some(how) = how {
                create.push(format!("ALTER TABLE {t} {how} {}", quote(&name)));
            }
            create.extend(comment(
                format!("TRIGGER {} ON {t}", quote(&name)),
                r.get(3),
            ));
            let drop = format!("DROP TRIGGER {} ON {t}", quote(&name));
            found.items.push(item("trigger", name, create, Some(drop)));
        }
        // Row security policies.
        for r in client
            .query(
                &format!(
                    "SELECT p.polname::text, p.polpermissive, p.polcmd::text, \
                     COALESCE((SELECT pg_catalog.array_agg(q.r ORDER BY q.r) FROM (SELECT CASE \
                     WHEN o = 0 THEN 'PUBLIC' ELSE o::pg_catalog.regrole::text END AS r \
                     FROM pg_catalog.unnest(p.polroles) o) q), '{{}}'), \
                     pg_catalog.pg_get_expr(p.polqual, p.polrelid), \
                     pg_catalog.pg_get_expr(p.polwithcheck, p.polrelid), \
                     pg_catalog.obj_description(p.oid, 'pg_policy') \
                     FROM pg_catalog.pg_policy p WHERE p.polrelid = {REL} ORDER BY 1"
                ),
                &[&s, &n],
            )
            .await?
        {
            let name: String = r.get(0);
            let permissive: bool = r.get(1);
            let cmd = match r.get::<_, String>(2).as_str() {
                "r" => "SELECT",
                "a" => "INSERT",
                "w" => "UPDATE",
                "d" => "DELETE",
                _ => "ALL",
            };
            let roles: Vec<String> = r.get(3);
            let mut sql = format!(
                "CREATE POLICY {} ON {t} AS {} FOR {cmd} TO {}",
                quote(&name),
                if permissive {
                    "PERMISSIVE"
                } else {
                    "RESTRICTIVE"
                },
                roles.join(", ")
            );
            if let Some(q) = r.get::<_, Option<String>>(4) {
                sql.push_str(&format!(" USING ({q})"));
            }
            if let Some(w) = r.get::<_, Option<String>>(5) {
                sql.push_str(&format!(" WITH CHECK ({w})"));
            }
            let mut create = vec![sql];
            create.extend(comment(format!("POLICY {} ON {t}", quote(&name)), r.get(6)));
            let drop = format!("DROP POLICY {} ON {t}", quote(&name));
            found.items.push(item("policy", name, create, Some(drop)));
        }
        // Rules.
        for r in client
            .query(
                &format!(
                    "SELECT r.rulename::text, pg_catalog.pg_get_ruledef(r.oid), \
                     pg_catalog.obj_description(r.oid, 'pg_rewrite'), r.ev_enabled::text \
                     FROM pg_catalog.pg_rewrite r WHERE r.ev_class = {REL} \
                     AND r.rulename <> '_RETURN' ORDER BY 1"
                ),
                &[&s, &n],
            )
            .await?
        {
            let name: String = r.get(0);
            let def: String = r.get(1);
            let mut create = vec![def.trim_end_matches(';').to_owned()];
            let how = match r.get::<_, String>(3).as_str() {
                "D" => Some("DISABLE RULE"),
                "R" => Some("ENABLE REPLICA RULE"),
                "A" => Some("ENABLE ALWAYS RULE"),
                _ => None,
            };
            if let Some(how) = how {
                create.push(format!("ALTER TABLE {t} {how} {}", quote(&name)));
            }
            create.extend(comment(format!("RULE {} ON {t}", quote(&name)), r.get(2)));
            let drop = format!("DROP RULE {} ON {t}", quote(&name));
            found.items.push(item("rule", name, create, Some(drop)));
        }
        // Publications.
        for r in client
            .query(
                &format!(
                    "SELECT p.pubname::text, pg_catalog.pg_get_expr(r.prqual, r.prrelid), \
                     (SELECT pg_catalog.string_agg(pg_catalog.quote_ident(a.attname), ', ' \
                     ORDER BY k.i) FROM pg_catalog.unnest(r.prattrs::pg_catalog.int2[]) \
                     WITH ORDINALITY k(n, i) JOIN pg_catalog.pg_attribute a \
                     ON a.attrelid = r.prrelid AND a.attnum = k.n) \
                     FROM pg_catalog.pg_publication_rel r \
                     JOIN pg_catalog.pg_publication p ON p.oid = r.prpubid \
                     WHERE r.prrelid = {REL} ORDER BY 1"
                ),
                &[&s, &n],
            )
            .await?
        {
            let name: String = r.get(0);
            let mut sql = format!("ALTER PUBLICATION {} ADD TABLE {t}", quote(&name));
            if let Some(cols) = r.get::<_, Option<String>>(2) {
                sql.push_str(&format!(" ({cols})"));
            }
            if let Some(w) = r.get::<_, Option<String>>(1) {
                sql.push_str(&format!(" WHERE ({w})"));
            }
            let drop = format!("ALTER PUBLICATION {} DROP TABLE {t}", quote(&name));
            found
                .items
                .push(item("publication", name, vec![sql], Some(drop)));
        }
        // Its replica identity; one that uses an index is the index's.
        let replica: String = client
            .query_one(
                &format!(
                    "SELECT c.relreplident::text FROM pg_catalog.pg_class c WHERE c.oid = {REL}"
                ),
                &[&s, &n],
            )
            .await?
            .get(0);
        let replica = match replica.as_str() {
            "f" => Some("FULL"),
            "n" => Some("NOTHING"),
            _ => None,
        };
        if let Some(replica) = replica {
            found.items.push(item(
                "replica identity",
                replica.to_owned(),
                vec![format!("ALTER TABLE {t} REPLICA IDENTITY {replica}")],
                None,
            ));
        }
        // The table's grants.
        let rows = acl(
            client,
            &format!(
                "SELECT CASE WHEN a.grantee = 0 THEN 'PUBLIC' WHEN a.grantee = c.relowner \
                 THEN NULL ELSE a.grantee::pg_catalog.regrole::text END, a.privilege_type, \
                 a.is_grantable FROM pg_catalog.pg_class c, pg_catalog.aclexplode(c.relacl) a \
                 WHERE c.oid = {REL} ORDER BY 1 NULLS FIRST, 2"
            ),
            &[&s, &n],
        )
        .await?;
        let owner_default: bool = client
            .query_one(
                &format!(
                    "SELECT c.relacl IS NULL OR ARRAY(SELECT a.privilege_type FROM \
                     pg_catalog.aclexplode(c.relacl) a WHERE a.grantee = c.relowner ORDER BY 1) = \
                     ARRAY(SELECT a.privilege_type FROM pg_catalog.aclexplode(\
                     pg_catalog.acldefault('r', c.relowner)) a ORDER BY 1) \
                     FROM pg_catalog.pg_class c WHERE c.oid = {REL}"
                ),
                &[&s, &n],
            )
            .await?
            .get(0);
        let create = grants(&format!("TABLE {t}"), None, &rows, owner_default);
        if !create.is_empty() {
            found
                .items
                .push(item("grant", format!("on {t}"), create, None));
        }
        // A table's place under a parent, which making it again as a plain
        // table doesn't give back.
        for r in client
            .query(
                &format!(
                    "SELECT i.inhparent::pg_catalog.regclass::text FROM pg_catalog.pg_inherits i \
                     WHERE i.inhrelid = {REL}"
                ),
                &[&s, &n],
            )
            .await?
        {
            let parent: String = r.get(0);
            found.refused.push(format!(
                "{t} is a partition or inheritance child of {parent}, and the down makes it \
                 again as a plain table: drop it in an earlier migration of its own, written \
                 with makemigrations --empty, whose down attaches it again, then run \
                 makemigrations again"
            ));
        }
        let r = client
            .query_one(
                &format!(
                    "SELECT CASE WHEN c.relkind = 'p' THEN \
                     pg_catalog.pg_get_partkeydef(c.oid) END, \
                     CASE WHEN c.reloftype <> 0 THEN c.reloftype::pg_catalog.regtype::text END \
                     FROM pg_catalog.pg_class c WHERE c.oid = {REL}"
                ),
                &[&s, &n],
            )
            .await?;
        let plain = |what: String| {
            format!(
                "{t} is {what}, and the down would make it again as a plain table: drop it in an \
                 earlier migration of its own, written with makemigrations --empty, whose down \
                 makes it again as it was, then run makemigrations again"
            )
        };
        if let Some(key) = r.get::<_, Option<String>>(0) {
            found.refused.push(plain(format!("partitioned by {key}")));
        }
        if let Some(ty) = r.get::<_, Option<String>>(1) {
            found.refused.push(plain(format!("a typed table, OF {ty}")));
        }
    }
    columns(client, table, column, false, &mut found).await?;
    // Extended statistics on the table, or that name the column.
    for r in client
        .query(
            &format!(
                "SELECT pg_catalog.format('%I.%I', n.nspname, x.stxname), \
                 pg_catalog.pg_get_statisticsobjdef(x.oid), COALESCE(x.stxstattarget::int, -1), \
                 pg_catalog.obj_description(x.oid, 'pg_statistic_ext'), \
                 CASE WHEN x.stxowner <> (SELECT oid FROM pg_catalog.pg_roles \
                 WHERE rolname = CURRENT_USER) THEN x.stxowner::pg_catalog.regrole::text END \
                 FROM pg_catalog.pg_statistic_ext x \
                 JOIN pg_catalog.pg_namespace n ON n.oid = x.stxnamespace \
                 WHERE x.stxrelid = {REL} AND ($3::text IS NULL OR EXISTS (\
                 SELECT 1 FROM pg_catalog.pg_depend d JOIN pg_catalog.pg_attribute a \
                 ON a.attrelid = d.refobjid AND a.attnum = d.refobjsubid \
                 WHERE d.classid = 'pg_catalog.pg_statistic_ext'::pg_catalog.regclass \
                 AND d.objid = x.oid AND d.refobjid = x.stxrelid AND a.attname = $3::text)) \
                 ORDER BY 1"
            ),
            &[&s, &n, &column],
        )
        .await?
    {
        let name: String = r.get(0);
        let mut create = vec![r.get::<_, String>(1)];
        let target: i32 = r.get(2);
        if target >= 0 {
            create.push(format!("ALTER STATISTICS {name} SET STATISTICS {target}"));
        }
        create.extend(comment(format!("STATISTICS {name}"), r.get(3)));
        if let Some(owner) = r.get::<_, Option<String>>(4) {
            create.push(format!("ALTER STATISTICS {name} OWNER TO {owner}"));
        }
        let drop = format!("DROP STATISTICS {name}");
        found
            .items
            .push(item("statistics", name, create, Some(drop)));
    }
    // Security labels on the table or its columns.
    for r in client
        .query(
            &format!(
                "SELECT l.provider, l.label, a.attname::text FROM pg_catalog.pg_seclabel l \
                 LEFT JOIN pg_catalog.pg_attribute a ON a.attrelid = l.objoid \
                 AND a.attnum = l.objsubid AND l.objsubid > 0 \
                 WHERE l.classoid = 'pg_catalog.pg_class'::pg_catalog.regclass \
                 AND l.objoid = {REL} AND ($3::text IS NULL OR a.attname = $3::text) \
                 ORDER BY 3 NULLS FIRST, 1"
            ),
            &[&s, &n, &column],
        )
        .await?
    {
        let provider: String = r.get(0);
        let on = match r.get::<_, Option<String>>(2) {
            Some(c) => format!("COLUMN {t}.{}", quote(&c)),
            None => format!("TABLE {t}"),
        };
        found.items.push(item(
            "security label",
            format!("{provider} on {on}"),
            vec![format!(
                "SECURITY LABEL FOR {} ON {on} IS {}",
                quote(&provider),
                literal(&r.get::<_, String>(1))
            )],
            None,
        ));
    }
    if column.is_none() {
        // Its owner, last, since what came before is made and granted by
        // the role that makes it again: an owner's change carries its
        // grants, its indexes and the sequences its columns own.
        let owner: Option<String> = client
            .query_one(
                &format!(
                    "SELECT CASE WHEN c.relowner <> (SELECT oid FROM pg_catalog.pg_roles \
                     WHERE rolname = CURRENT_USER) THEN c.relowner::pg_catalog.regrole::text END \
                     FROM pg_catalog.pg_class c WHERE c.oid = {REL}"
                ),
                &[&s, &n],
            )
            .await?
            .get(0);
        if let Some(owner) = owner {
            found.items.push(item(
                "owner",
                owner.clone(),
                vec![format!("ALTER TABLE {t} OWNER TO {owner}")],
                None,
            ));
        }
    }
    Ok(found)
}

/// The name, comment, persistence and grants of each sequence `table`'s
/// columns own, or `column` alone's: an identity's, which the down makes
/// with the name Postgres gives one, and `serial`'s, whose definition the
/// op that makes the column holds. Without `all`, no comment or grants.
async fn sequences(
    client: &Client,
    table: &QualifiedName,
    column: Option<&str>,
    all: bool,
    found: &mut Found,
) -> Result<()> {
    let t = qualified(table);
    for r in client
        .query(
            &format!(
                "SELECT pg_catalog.format('%I.%I', n.nspname, s.relname), s.relname::text, \
                 a.attname::text, d.deptype = 'i', s.relpersistence::text, \
                 c.relpersistence::text, pg_catalog.obj_description(s.oid, 'pg_class'), \
                 s.relacl IS NULL OR ARRAY(SELECT a.privilege_type FROM \
                 pg_catalog.aclexplode(s.relacl) a WHERE a.grantee = s.relowner ORDER BY 1) = \
                 ARRAY(SELECT a.privilege_type FROM pg_catalog.aclexplode(\
                 pg_catalog.acldefault('s', s.relowner)) a ORDER BY 1), s.oid \
                 FROM pg_catalog.pg_depend d \
                 JOIN pg_catalog.pg_class s ON s.oid = d.objid AND s.relkind = 'S' \
                 JOIN pg_catalog.pg_namespace n ON n.oid = s.relnamespace \
                 JOIN pg_catalog.pg_class c ON c.oid = d.refobjid \
                 JOIN pg_catalog.pg_attribute a ON a.attrelid = d.refobjid \
                 AND a.attnum = d.refobjsubid \
                 WHERE d.classid = 'pg_catalog.pg_class'::pg_catalog.regclass \
                 AND d.refclassid = 'pg_catalog.pg_class'::pg_catalog.regclass \
                 AND d.refobjid = {REL} AND d.deptype IN ('a', 'i') \
                 AND ($3::text IS NULL OR a.attname = $3::text) ORDER BY 1"
            ),
            &[&table.schema, &table.name, &column],
        )
        .await?
    {
        let (seq, name, col): (String, String, String) = (r.get(0), r.get(1), r.get(2));
        let identity: bool = r.get(3);
        let mut create = Vec::new();
        if identity && name != format!("{}_{col}_seq", table.name) {
            create.push(format!(
                "DO $morm$ DECLARE s text := pg_catalog.pg_get_serial_sequence({}, {}); \
                 BEGIN IF s <> {} THEN EXECUTE pg_catalog.format('ALTER SEQUENCE %s RENAME TO \
                 %I', s, {}); END IF; END $morm$",
                literal(&t),
                literal(&col),
                literal(&seq),
                literal(&name)
            ));
        }
        let (kept, tables): (String, String) = (r.get(4), r.get(5));
        // An identity's sequence is made as its table is, `serial`'s logged.
        if kept != if identity { tables.as_str() } else { "p" } {
            create.push(format!(
                "ALTER SEQUENCE {seq} SET {}",
                if kept == "u" { "UNLOGGED" } else { "LOGGED" }
            ));
        }
        if identity && all {
            create.extend(comment(format!("SEQUENCE {seq}"), r.get(6)));
        }
        if !create.is_empty() {
            found
                .items
                .push(item("sequence", seq.clone(), create, None));
        }
        if !all {
            continue;
        }
        let oid: u32 = r.get(8);
        let rows = acl(
            client,
            "SELECT CASE WHEN a.grantee = 0 THEN 'PUBLIC' WHEN a.grantee = s.relowner \
             THEN NULL ELSE a.grantee::pg_catalog.regrole::text END, a.privilege_type, \
             a.is_grantable FROM pg_catalog.pg_class s, pg_catalog.aclexplode(s.relacl) a \
             WHERE s.oid = $1 ORDER BY 1 NULLS FIRST, 2",
            &[&oid],
        )
        .await?;
        let create = grants(&format!("SEQUENCE {seq}"), None, &rows, r.get(7));
        if !create.is_empty() {
            found
                .items
                .push(item("grant", format!("on {seq}"), create, None));
        }
    }
    Ok(())
}

/// The name, comment and `NO INHERIT` of each `NOT NULL` that isn't as
/// Postgres 18 makes one by default. An earlier version has none in its
/// catalog, and the statement does nothing there, so a migration made on
/// 18 runs on it.
async fn not_nulls(
    client: &Client,
    table: &QualifiedName,
    column: Option<&str>,
    found: &mut Found,
) -> Result<()> {
    let t = qualified(table);
    for r in client
        .query(
            &format!(
                "SELECT k.conname::text, a.attname::text, k.connoinherit, \
                 pg_catalog.obj_description(k.oid, 'pg_constraint') \
                 FROM pg_catalog.pg_constraint k JOIN pg_catalog.pg_attribute a \
                 ON a.attrelid = k.conrelid AND a.attnum = k.conkey[1] \
                 WHERE k.conrelid = {REL} AND k.contype = 'n' \
                 AND ($3::text IS NULL OR a.attname = $3::text) ORDER BY 1"
            ),
            &[&table.schema, &table.name, &column],
        )
        .await?
    {
        let (name, col): (String, String) = (r.get(0), r.get(1));
        let no_inherit: bool = r.get(2);
        let text: Option<String> = r.get(3);
        if name == format!("{}_{col}_not_null", table.name) && !no_inherit && text.is_none() {
            continue;
        }
        let mut then = format!(
            "IF n <> {name} THEN EXECUTE pg_catalog.format('ALTER TABLE {} RENAME CONSTRAINT %I \
             TO %I', n, {name}); END IF; ",
            t.replace('%', "%%").replace('\'', "''"),
            name = literal(&name)
        );
        if let Some(c) = comment(format!("CONSTRAINT {} ON {t}", quote(&name)), text) {
            then.push_str(&format!("EXECUTE {}; ", literal(&c)));
        }
        if no_inherit {
            then.push_str(&format!(
                "EXECUTE {}; ",
                literal(&format!(
                    "ALTER TABLE {t} ALTER CONSTRAINT {} NO INHERIT",
                    quote(&name)
                ))
            ));
        }
        found.items.push(item(
            "not null",
            name,
            vec![format!(
                "DO $morm$ DECLARE n text := (SELECT k.conname FROM pg_catalog.pg_constraint k \
                 JOIN pg_catalog.pg_attribute a ON a.attrelid = k.conrelid \
                 AND a.attnum = k.conkey[1] WHERE k.conrelid = {}::pg_catalog.regclass \
                 AND k.contype = 'n' AND a.attname = {}); \
                 BEGIN IF n IS NOT NULL THEN {then}END IF; END $morm$",
                literal(&t),
                literal(&col)
            )],
            None,
        ));
    }
    Ok(())
}

/// What an index, or each of a table's, holds that its definition doesn't:
/// the options and comment of a constraint's index, its tablespace, its
/// columns' statistics targets, and whether the table is clustered on it or
/// has it as its replica identity.
async fn indexes(
    client: &Client,
    table: &QualifiedName,
    index: Option<&str>,
    found: &mut Found,
) -> Result<()> {
    let t = qualified(table);
    for r in client
        .query(
            &format!(
                "SELECT pg_catalog.format('%I.%I', n.nspname, i.relname), i.relname::text, \
                 x.indisclustered, x.indisreplident, \
                 (SELECT pg_catalog.quote_ident(spcname) FROM pg_catalog.pg_tablespace \
                  WHERE oid = i.reltablespace), \
                 EXISTS (SELECT 1 FROM pg_catalog.pg_constraint k WHERE k.conindid = i.oid \
                  AND k.conrelid = x.indrelid AND k.contype IN ('p', 'u', 'x')), \
                 COALESCE(i.reloptions, '{{}}'), pg_catalog.obj_description(i.oid, 'pg_class'), \
                 ARRAY(SELECT a.attnum::int4 || ' SET STATISTICS ' || a.attstattarget \
                  FROM pg_catalog.pg_attribute a WHERE a.attrelid = i.oid \
                  AND a.attstattarget >= 0 ORDER BY a.attnum) \
                 FROM pg_catalog.pg_index x JOIN pg_catalog.pg_class i ON i.oid = x.indexrelid \
                 JOIN pg_catalog.pg_namespace n ON n.oid = i.relnamespace \
                 WHERE x.indrelid = {REL} AND ($3::text IS NULL OR i.relname = $3::text) \
                 ORDER BY 1"
            ),
            &[&table.schema, &table.name, &index],
        )
        .await?
    {
        let (full, name): (String, String) = (r.get(0), r.get(1));
        let mut create = Vec::new();
        let constraint: bool = r.get(5);
        let options: Vec<String> = r.get(6);
        if constraint && !options.is_empty() {
            create.push(format!("ALTER INDEX {full} SET ({})", options.join(", ")));
        }
        if let Some(space) = r.get::<_, Option<String>>(4) {
            create.push(format!("ALTER INDEX {full} SET TABLESPACE {space}"));
        }
        for target in r.get::<_, Vec<String>>(8) {
            create.push(format!("ALTER INDEX {full} ALTER COLUMN {target}"));
        }
        if constraint {
            create.extend(comment(format!("INDEX {full}"), r.get(7)));
        }
        if r.get(2) {
            create.push(format!("ALTER TABLE {t} CLUSTER ON {}", quote(&name)));
        }
        if r.get(3) {
            create.push(format!(
                "ALTER TABLE {t} REPLICA IDENTITY USING INDEX {}",
                quote(&name)
            ));
        }
        if !create.is_empty() {
            found.items.push(item("index settings", name, create, None));
        }
    }
    Ok(())
}

/// Each column's grants, settings and security labels: every column's
/// for a table, the one column's for a column, or, with `storage`, its
/// storage and compression alone. Of its options, the ones DDL can
/// set, `n_distinct` and `n_distinct_inherited`: Postgres's own `pg_attver`,
/// which 15.20, 16.16 and the later releases of both keep there, can't be.
async fn columns(
    client: &Client,
    table: &QualifiedName,
    column: Option<&str>,
    storage_only: bool,
    found: &mut Found,
) -> Result<()> {
    let t = qualified(table);
    let (s, n) = (table.schema.as_str(), table.name.as_str());
    for r in client
        .query(
            &format!(
                "SELECT a.attname::text, a.attnum, a.attacl IS NOT NULL, \
                 COALESCE(a.attstattarget::int, -1), \
                 pg_catalog.array_to_string(ARRAY(SELECT o FROM pg_catalog.unnest(a.attoptions) o \
                 WHERE pg_catalog.split_part(o, '=', 1) IN ('n_distinct', 'n_distinct_inherited') \
                 ORDER BY o), ', '), \
                 CASE WHEN a.attstorage <> ty.typstorage THEN a.attstorage::text END, \
                 NULLIF(a.attcompression::text, '') \
                 FROM pg_catalog.pg_attribute a JOIN pg_catalog.pg_type ty ON ty.oid = a.atttypid \
                 WHERE a.attrelid = {REL} AND a.attnum > 0 AND NOT a.attisdropped \
                 AND ($3::text IS NULL OR a.attname = $3::text) ORDER BY a.attnum"
            ),
            &[&s, &n, &column],
        )
        .await?
    {
        let name: String = r.get(0);
        let c = quote(&name);
        let mut create = Vec::new();
        let target: i32 = r.get(3);
        if target >= 0 && !storage_only {
            create.push(format!(
                "ALTER TABLE {t} ALTER COLUMN {c} SET STATISTICS {target}"
            ));
        }
        let options: String = r.get(4);
        if !options.is_empty() && !storage_only {
            create.push(format!("ALTER TABLE {t} ALTER COLUMN {c} SET ({options})"));
        }
        if let Some(storage) = r.get::<_, Option<String>>(5) {
            let storage = match storage.as_str() {
                "p" => "PLAIN",
                "e" => "EXTERNAL",
                "m" => "MAIN",
                _ => "EXTENDED",
            };
            create.push(format!(
                "ALTER TABLE {t} ALTER COLUMN {c} SET STORAGE {storage}"
            ));
        }
        if let Some(compression) = r.get::<_, Option<String>>(6) {
            let method = if compression == "l" { "lz4" } else { "pglz" };
            create.push(format!(
                "ALTER TABLE {t} ALTER COLUMN {c} SET COMPRESSION {method}"
            ));
        }
        if !create.is_empty() {
            found
                .items
                .push(item("column settings", name.clone(), create, None));
        }
        let has_acl: bool = r.get(2);
        if has_acl && !storage_only {
            let attnum: i16 = r.get(1);
            let rows = acl(
                client,
                &format!(
                    "SELECT CASE WHEN x.grantee = 0 THEN 'PUBLIC' WHEN x.grantee = c.relowner \
                     THEN NULL ELSE x.grantee::pg_catalog.regrole::text END, x.privilege_type, \
                     x.is_grantable FROM pg_catalog.pg_class c \
                     JOIN pg_catalog.pg_attribute a ON a.attrelid = c.oid, \
                     pg_catalog.aclexplode(a.attacl) x \
                     WHERE c.oid = {REL} AND a.attnum = $3 ORDER BY 1 NULLS FIRST, 2"
                ),
                &[&s, &n, &attnum],
            )
            .await?;
            // A column holds no grant of its owner's by default.
            let create = grants(&format!("TABLE {t}"), Some(&c), &rows, true);
            if !create.is_empty() {
                found
                    .items
                    .push(item("grant", format!("on {t}.{c}"), create, None));
            }
        }
    }
    Ok(())
}
