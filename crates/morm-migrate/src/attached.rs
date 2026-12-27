//! What a table or a column holds that its definition in the IR doesn't,
//! and that its drop takes with it (step 32's review 1, S32-3): its
//! triggers, row security policies, rules, extended statistics, grants,
//! publication memberships, security labels, replica identity, owner and
//! per-column settings, each read from the catalog with the SQL that makes
//! it again, so a dropped table's or column's down puts them back
//! ([`OpKind::Attached`](crate::ops::OpKind::Attached)).
//!
//! Every read runs with `search_path` set to `pg_catalog`, so each
//! definition names every object of the user's schemas with its schema, as
//! the reader prints the rest.

use tokio_postgres::Client;

use crate::error::Result;
use crate::ops::{AttachedItem, literal, qualified, quote};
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

/// What `table`, or its `column`, holds that its drop takes with it, read
/// on `client` (database A, at the chain's state).
pub async fn read(client: &Client, table: &QualifiedName, column: Option<&str>) -> Result<Found> {
    client
        .batch_execute("BEGIN READ ONLY; SET LOCAL search_path = pg_catalog")
        .await?;
    let found = read_in(client, table, column).await;
    let end = client.batch_execute("COMMIT").await;
    let found = found?;
    end?;
    Ok(found)
}

async fn read_in(client: &Client, table: &QualifiedName, column: Option<&str>) -> Result<Found> {
    let t = qualified(table);
    let (s, n) = (table.schema.as_str(), table.name.as_str());
    let mut found = Found::default();
    let whole = column.is_none();
    if whole {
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
                     pg_catalog.obj_description(r.oid, 'pg_rewrite') \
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
        // Its owner, when the chain gave it one other than the role that
        // built it, and its replica identity.
        let r = client
            .query_one(
                &format!(
                    "SELECT CASE WHEN c.relowner <> (SELECT oid FROM pg_catalog.pg_roles \
                     WHERE rolname = CURRENT_USER) THEN c.relowner::pg_catalog.regrole::text END, \
                     c.relreplident::text, (SELECT i.relname::text FROM pg_catalog.pg_index x \
                     JOIN pg_catalog.pg_class i ON i.oid = x.indexrelid \
                     WHERE x.indrelid = c.oid AND x.indisreplident) \
                     FROM pg_catalog.pg_class c WHERE c.oid = {REL}"
                ),
                &[&s, &n],
            )
            .await?;
        if let Some(owner) = r.get::<_, Option<String>>(0) {
            found.items.push(item(
                "owner",
                owner.clone(),
                vec![format!("ALTER TABLE {t} OWNER TO {owner}")],
                None,
            ));
        }
        let replica = match r.get::<_, String>(1).as_str() {
            "f" => Some("FULL".to_owned()),
            "n" => Some("NOTHING".to_owned()),
            "i" => r
                .get::<_, Option<String>>(2)
                .map(|i| format!("USING INDEX {}", quote(&i))),
            _ => None,
        };
        if let Some(replica) = replica {
            found.items.push(item(
                "replica identity",
                replica.clone(),
                vec![format!("ALTER TABLE {t} REPLICA IDENTITY {replica}")],
                None,
            ));
        }
        // The table's grants, and those of the sequences its columns own.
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
        for r in client
            .query(
                &format!(
                    "SELECT pg_catalog.format('%I.%I', n.nspname, s.relname), \
                     s.relacl IS NULL OR ARRAY(SELECT a.privilege_type FROM \
                     pg_catalog.aclexplode(s.relacl) a WHERE a.grantee = s.relowner ORDER BY 1) = \
                     ARRAY(SELECT a.privilege_type FROM pg_catalog.aclexplode(\
                     pg_catalog.acldefault('s', s.relowner)) a ORDER BY 1), s.oid \
                     FROM pg_catalog.pg_depend d \
                     JOIN pg_catalog.pg_class s ON s.oid = d.objid AND s.relkind = 'S' \
                     JOIN pg_catalog.pg_namespace n ON n.oid = s.relnamespace \
                     WHERE d.classid = 'pg_catalog.pg_class'::pg_catalog.regclass \
                     AND d.refclassid = 'pg_catalog.pg_class'::pg_catalog.regclass \
                     AND d.refobjid = {REL} AND d.deptype IN ('a', 'i') \
                     AND s.relacl IS NOT NULL ORDER BY 1"
                ),
                &[&s, &n],
            )
            .await?
        {
            let seq: String = r.get(0);
            let oid: u32 = r.get(2);
            let rows = acl(
                client,
                "SELECT CASE WHEN a.grantee = 0 THEN 'PUBLIC' WHEN a.grantee = s.relowner \
                 THEN NULL ELSE a.grantee::pg_catalog.regrole::text END, a.privilege_type, \
                 a.is_grantable FROM pg_catalog.pg_class s, pg_catalog.aclexplode(s.relacl) a \
                 WHERE s.oid = $1 ORDER BY 1 NULLS FIRST, 2",
                &[&oid],
            )
            .await?;
            let create = grants(&format!("SEQUENCE {seq}"), None, &rows, r.get(1));
            if !create.is_empty() {
                found
                    .items
                    .push(item("grant", format!("on {seq}"), create, None));
            }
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
    }
    // Each column's grants, settings and security labels: every column's
    // for a table, the one column's for a column. Of its options, only
    // Postgres's own, `n_distinct` and `n_distinct_inherited`: one a module
    // or event trigger of the server's keeps there is its own to set again.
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
        if target >= 0 {
            create.push(format!(
                "ALTER TABLE {t} ALTER COLUMN {c} SET STATISTICS {target}"
            ));
        }
        let options: String = r.get(4);
        if !options.is_empty() {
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
        if has_acl {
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
    // Extended statistics on the table, or that name the column.
    for r in client
        .query(
            &format!(
                "SELECT pg_catalog.format('%I.%I', n.nspname, x.stxname), \
                 pg_catalog.pg_get_statisticsobjdef(x.oid), COALESCE(x.stxstattarget::int, -1), \
                 pg_catalog.obj_description(x.oid, 'pg_statistic_ext') \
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
    Ok(found)
}
