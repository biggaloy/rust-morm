//! `lint`'s parsing, on definitions in the form Postgres prints them; the
//! integration tests (`tests/lint.rs`) read them from a real server.

use super::*;

// covers: R-0110
#[test]
fn a_security_definer_function_needs_its_own_search_path() {
    let bare = "CREATE OR REPLACE FUNCTION public.f()\n RETURNS integer\n LANGUAGE sql\n \
                SECURITY DEFINER\nAS $function$SELECT 1$function$\n";
    assert!(security_definer_without_path(bare));
    let set = "CREATE OR REPLACE FUNCTION public.f()\n RETURNS integer\n LANGUAGE sql\n \
               SECURITY DEFINER\n SET search_path TO 'pg_catalog', 'pg_temp'\nAS \
               $function$SELECT 1$function$\n";
    assert!(!security_definer_without_path(set));
    let invoker = "CREATE OR REPLACE FUNCTION public.f()\n RETURNS integer\n LANGUAGE sql\nAS \
                   $function$SELECT 1$function$\n";
    assert!(!security_definer_without_path(invoker));
    // The words in the body don't count.
    let body = "CREATE OR REPLACE FUNCTION public.f()\n RETURNS text\n LANGUAGE sql\nAS \
                $function$\n SECURITY DEFINER\n$function$\n";
    assert!(!security_definer_without_path(body));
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
            column("apikey", "text", false, false),
            column("name", "text", false, false),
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
            "unbounded-decimal:prices.a",
            "unbounded-decimal:prices.b",
            "unbounded-decimal:prices.c",
            "unbounded-decimal:prices.d",
        ]
    );
    assert!(found.iter().all(|f| f.sized_by.is_none()));
    assert!(
        found[0].message.contains("#[col(secret)]"),
        "{}",
        found[0].message
    );
    assert!(
        found[4].message.contains("morm::Numeric"),
        "{}",
        found[4].message
    );
}
