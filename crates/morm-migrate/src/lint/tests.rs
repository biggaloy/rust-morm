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

// covers: R-0988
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
