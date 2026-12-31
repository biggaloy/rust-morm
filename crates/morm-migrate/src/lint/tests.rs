//! `lint`'s parsing, on definitions in the form Postgres prints them; the
//! integration tests (`tests/lint.rs`) read them from a real server.

use super::*;

// The catalog's flag and settings decide, not the printed text, whose
// header puts SECURITY DEFINER on one line with other attributes.
// covers: R-0110
#[test]
fn a_security_definer_function_needs_its_own_search_path() {
    let routine = |security_definer: bool, config: &[&str]| crate::schema::Routine {
        kind: crate::schema::RoutineKind::Function,
        definition: "CREATE OR REPLACE FUNCTION public.f()\n RETURNS integer\n LANGUAGE sql\n \
                     STABLE SECURITY DEFINER\nAS $function$SELECT 1$function$\n"
            .to_owned(),
        comment: None,
        security_definer,
        config: config.iter().map(|c| (*c).to_owned()).collect(),
    };
    assert!(security_definer_without_path(&routine(true, &[])));
    assert!(security_definer_without_path(&routine(
        true,
        &["work_mem=64MB"]
    )));
    assert!(!security_definer_without_path(&routine(
        true,
        &["search_path=pg_catalog, pg_temp"]
    )));
    assert!(!security_definer_without_path(&routine(false, &[])));
}

// covers: R-0263
#[test]
fn a_column_name_splits_into_words() {
    for (name, words) in [
        ("api_key", &["api", "key"][..]),
        ("apiKey", &["api", "key"]),
        ("APIKey", &["api", "key"]),
        ("ApiKey", &["api", "key"]),
        ("apikey", &["apikey"]),
        ("Password_Hash", &["password", "hash"]),
        ("ResetToken", &["reset", "token"]),
        ("max_tokens", &["max", "tokens"]),
        ("secretary-id", &["secretary", "id"]),
        ("oauth2Token", &["oauth2", "token"]),
        ("__x", &["x"]),
    ] {
        assert_eq!(name_words(name), words, "{name}");
    }
    assert_eq!(secret_word("stripe_api_key"), Some("apikey"));
    assert_eq!(secret_word("apiKeyId"), Some("apikey"));
    assert_eq!(secret_word("api_version"), None);
    assert_eq!(secret_word("keyApi"), None);
    // Plurals match: the word with an `s` after it, and `api` then `keys`.
    assert_eq!(secret_word("passwords"), Some("password"));
    assert_eq!(secret_word("refresh_tokens"), Some("token"));
    assert_eq!(secret_word("client_secrets"), Some("secret"));
    assert_eq!(secret_word("api_keys"), Some("apikey"));
    assert_eq!(secret_word("apiKeys"), Some("apikey"));
    assert_eq!(secret_word("apikeys"), Some("apikey"));
    assert_eq!(secret_word("max_tokens"), Some("token"));
    assert_eq!(secret_word("secretary_id"), None);
    assert_eq!(secret_word("tokenizer"), None);
    assert_eq!(secret_word("api_keyring"), None);
}

// covers: R-0318
#[test]
fn an_index_definition_parses_into_its_elements() {
    let c = parse_index(
        "i",
        "CREATE UNIQUE INDEX i ON public.t USING btree (a, \"B c\" DESC, lower(d), (e + 1)) \
         INCLUDE (f) WHERE (a > 0)",
    )
    .unwrap();
    assert!(c.unique && c.include);
    assert_eq!(c.method, "btree");
    assert_eq!(c.predicate.as_deref(), Some("(a > 0)"));
    assert_eq!(
        c.elements,
        [
            Element::Column("a".into(), String::new()),
            Element::Column("B c".into(), "DESC".into()),
            Element::Expression("lower(d)".into()),
            Element::Expression("(e + 1)".into()),
        ]
    );
    let c = parse_index("j", "CREATE INDEX j ON public.t USING hash (a)").unwrap();
    assert!(!c.unique && !c.include && c.predicate.is_none());
    assert_eq!(c.method, "hash");
}

#[test]
fn accepted_findings_are_left_out_and_unused_ones_named() {
    let f = |subject: &str| Finding {
        rule: Rule::RedundantIndex,
        subject: subject.to_owned(),
        message: "".into(),
        sized_by: None,
    };
    let accepted = vec![
        "redundant-index:public.t.a".to_owned(),
        "redundant-index:public.t.gone".to_owned(),
    ];
    let (kept, unused) = accept(vec![f("public.t.a"), f("public.t.b")], &accepted);
    assert_eq!(kept, [f("public.t.b")]);
    assert_eq!(unused, ["redundant-index:public.t.gone"]);
}

// Data loss is kept on a small table; a table the chain has and the
// database lacks is kept and named; one the pending migration creates is
// quiet.
// covers: R-0619, R-0988
#[test]
fn by_size_keeps_data_loss_and_tables_the_database_lacks() {
    let t = |name: &str| QualifiedName::new("public", name);
    let threshold = Threshold {
        rows: 10_000,
        bytes: 10 << 20,
    };
    let finding = |rule: Rule, table: &str, sized: bool| Finding {
        rule,
        subject: format!("op public.{table}"),
        message: "".into(),
        sized_by: sized.then(|| t(table)),
    };
    let mut sizes = Sizes::default();
    sizes.insert(
        t("small"),
        TableSize {
            rows: 9_999,
            bytes: (10 << 20) - 1,
        },
    );
    sizes.insert(
        t("rows"),
        TableSize {
            rows: 10_000,
            bytes: 0,
        },
    );
    sizes.insert(
        t("bytes"),
        TableSize {
            rows: 0,
            bytes: 10 << 20,
        },
    );
    let mut chain = Schema::default();
    for name in ["small", "rows", "bytes", "elsewhere"] {
        chain.tables.insert(t(name), Table::default());
    }
    let findings = vec![
        finding(Rule::TableRewrite, "small", true),
        finding(Rule::DataLoss, "small", false),
        finding(Rule::TableRewrite, "rows", true),
        finding(Rule::TableScan, "bytes", true),
        finding(Rule::TableRewrite, "elsewhere", true),
        finding(Rule::Op("declared"), "elsewhere", true),
        finding(Rule::TableRewrite, "created", true),
    ];
    let kept = by_size(findings, &sizes, threshold, &chain, &Default::default());
    let keys: Vec<String> = kept.findings.iter().map(Finding::key).collect();
    assert_eq!(
        keys,
        [
            "data-loss:op public.small",
            "table-rewrite:op public.rows",
            "table-scan:op public.bytes",
            "table-rewrite:op public.elsewhere",
            "declared:op public.elsewhere",
        ]
    );
    assert_eq!(kept.missing, [t("elsewhere")]);
}

// A finding's subject names the column, constraint or index its op names,
// so two ops of one kind on one table have two keys.
// covers: R-1315
#[test]
fn a_statement_subject_names_the_column() {
    use crate::ops::{ColumnType, OpKind};
    let orders = QualifiedName::new("public", "orders");
    let customers = QualifiedName::new("public", "customers");
    let ty = |name: &str| ColumnType {
        type_name: name.to_owned(),
        collation: None,
    };
    let set_type = |column: &str| {
        Op::new(OpKind::SetType {
            table: orders.clone(),
            column: column.to_owned(),
            from: ty("integer"),
            to: ty("bigint"),
            generated: Vec::new(),
            linked: vec![customers.clone()],
        })
    };
    let (a, b) = (set_type("a"), set_type("b"));
    let found = statements([&a, &b]);
    let keys: Vec<String> = found.iter().map(Finding::key).collect();
    assert!(
        keys.contains(&"table-rewrite:set_type public.orders.a".to_owned()),
        "{keys:#?}"
    );
    assert!(
        keys.contains(&"table-rewrite:set_type public.orders.b".to_owned()),
        "{keys:#?}"
    );
    assert!(
        keys.contains(&"table-rewrite:set_type public.orders.a on public.customers".to_owned()),
        "{keys:#?}"
    );
    let mut unique = keys.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), keys.len(), "{keys:#?}");
}

fn column(name: &str, sql_type: &str, secret: bool, decimal: bool) -> morm_core::manifest::Column {
    morm_core::manifest::Column {
        name: name.to_owned(),
        field: name.to_lowercase(),
        sql_type: sql_type.to_owned(),
        nullable: false,
        default: None,
        identity: false,
        generated: None,
        was: Vec::new(),
        comment: None,
        labels: Vec::new(),
        secret,
        decimal,
    }
}

// Each model rule fires on a column that breaks it and stays quiet on one
// that doesn't, in a model with a schema and one without.
// covers: R-0263, R-0427
#[test]
fn model_rules_fire_on_secret_names_and_unbounded_decimals() {
    let account = Model {
        rust_name: "Account".into(),
        schema: Some("app".into()),
        table: "account".into(),
        columns: vec![
            column("password", "text", false, false),
            column("ResetToken", "text", false, false),
            column("client_secret", "text", false, false),
            column("stripe_api_key", "text", false, false),
            column("password_hash", "text", true, false),
            column("apiKey", "text", false, false),
            column("auth_token", "jsonb", false, false),
            column("recovery_token", "varchar(64)[]", false, false),
            column("passwords", "text", false, false),
            column("refresh_tokens", "text[]", false, false),
            column("api_keys", "jsonb", false, false),
            column("apiKeys", "text", false, false),
            column("client_secrets", "jsonb", false, false),
            column("name", "text", false, false),
            // Quiet: no word is a secret's, or the type holds no text.
            column("secretary_id", "text", false, false),
            column("max_tokens", "integer", false, false),
            column("tokenizer", "text", false, false),
            column("token_count", "integer", false, false),
            column("password_changed_at", "timestamptz", false, false),
            column("token_expires_at", "timestamp with time zone", false, false),
            column("api_version", "text", false, false),
        ],
        primary_key: Vec::new(),
        indexes: Vec::new(),
        constraints: Vec::new(),
        was: Vec::new(),
        comment: None,
        extensions: Vec::new(),
        storage: None,
    };
    let mut prices = account.clone();
    prices.schema = None;
    prices.table = "prices".into();
    prices.columns = vec![
        column("a", "numeric", false, true),
        column("b", "DECIMAL", false, true),
        column("c", "pg_catalog.numeric", false, true),
        column("d", "numeric[]", false, true),
        column("e", "numeric(28,2)", false, true),
        column("f", "numeric(10)[]", false, true),
        column("g", "numeric", false, false),
        column("h", "text", false, true),
    ];
    let found = models(&[account, prices]);
    let keys: Vec<String> = found.iter().map(Finding::key).collect();
    assert_eq!(
        keys,
        [
            "secret-name:app.account.password",
            "secret-name:app.account.ResetToken",
            "secret-name:app.account.client_secret",
            "secret-name:app.account.stripe_api_key",
            "secret-name:app.account.apiKey",
            "secret-name:app.account.auth_token",
            "secret-name:app.account.recovery_token",
            "secret-name:app.account.passwords",
            "secret-name:app.account.refresh_tokens",
            "secret-name:app.account.api_keys",
            "secret-name:app.account.apiKeys",
            "secret-name:app.account.client_secrets",
            "unbounded-decimal:public.prices.a",
            "unbounded-decimal:public.prices.b",
            "unbounded-decimal:public.prices.c",
            "unbounded-decimal:public.prices.d",
        ]
    );
    assert!(found.iter().all(|f| f.sized_by.is_none()));
    assert!(
        found[0].message.contains("#[col(secret)]"),
        "{}",
        found[0].message
    );
    assert!(
        found[12].message.contains("morm::Numeric"),
        "{}",
        found[12].message
    );
}
