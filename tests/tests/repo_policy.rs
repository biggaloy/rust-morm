//! Checks the workflow files and repo files against the plan's rules.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_owned()
}

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

// covers: R-0265, R-0245
#[test]
fn the_readme_says_to_return_views_and_marks_deserialize_unsafe_for_requests() {
    let readme = read("README.md");
    // R-0265: plainly, in its own section.
    assert!(readme.contains("## Views and secrets"));
    assert!(readme.contains("- **Return a view from public endpoints, never a full model.**"));
    // R-0245: the loud notice, with its "use this when" line, and the
    // macro's own docs.
    assert!(readme.contains(
        "> **`#[model(deserialize)]` lets JSON set every column of the model, so never parse a \
         request body into it.**"
    ));
    assert!(readme.contains("> Use `#[model(deserialize)]` when"));
    let docs = read("crates/morm-macros/src/lib.rs");
    assert!(docs.contains(
        "/// full model in, **for trusted data only, such as a cache or a file;\n\
         /// never for a request body**"
    ));
}

fn workflow_files() -> Vec<PathBuf> {
    let dir = root().join(".github/workflows");
    fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect()
}

/// The lines of a top-level YAML block, from `name:` to the next top-level key.
fn top_level_block<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let header = format!("{name}:");
    let mut lines = text.lines().skip_while(|line| *line != header);
    let first = lines
        .next()
        .unwrap_or_else(|| panic!("no top-level {header}"));
    let is_body = |line: &&str| line.starts_with(' ') || line.is_empty();
    std::iter::once(first)
        .chain(lines.take_while(is_body))
        .collect()
}

/// The lines of a job, from its header to the next job.
fn job<'a>(workflow: &'a str, name: &str) -> Vec<&'a str> {
    let header = format!("  {name}:");
    let mut lines = workflow.lines().skip_while(|line| *line != header);
    let first = lines.next().unwrap_or_else(|| panic!("no job {name}"));
    let is_body = |line: &&str| line.starts_with("    ") || line.is_empty();
    std::iter::once(first)
        .chain(lines.take_while(is_body))
        .collect()
}

/// The job names under the `jobs:` key.
fn job_names(workflow: &str) -> Vec<String> {
    top_level_block(workflow, "jobs")
        .iter()
        .filter(|line| line.starts_with("  ") && !line.starts_with("   ") && line.ends_with(':'))
        .filter(|line| !line.trim_start().starts_with('#'))
        .map(|line| line.trim().trim_end_matches(':').to_owned())
        .collect()
}

/// The permissions a job sets, as trimmed lines. Empty if it sets none.
fn job_permissions(job: &[&str]) -> Vec<String> {
    let Some(start) = job.iter().position(|l| l.starts_with("    permissions:")) else {
        return Vec::new();
    };
    let deeper = |line: &&&str| line.starts_with("      ");
    let scopes = job[start + 1..].iter().take_while(deeper);
    std::iter::once(&job[start])
        .chain(scopes)
        .map(|line| line.trim().to_owned())
        .collect()
}

/// Every workflow step, as its lines.
fn steps(workflow: &str) -> Vec<Vec<&str>> {
    let mut steps: Vec<Vec<&str>> = Vec::new();
    let mut in_steps = false;
    for line in workflow.lines() {
        if line.trim_start().starts_with('#') {
            continue;
        }
        if line.starts_with("      - ") && in_steps {
            steps.push(vec![line]);
        } else if line == "    steps:" {
            in_steps = true;
        } else if line.starts_with("        ") && in_steps {
            steps.last_mut().unwrap().push(line);
        } else if !line.is_empty() {
            in_steps = false;
        }
    }
    steps
}

/// The one step in `workflow` holding `text`.
fn step<'a>(workflow: &'a str, text: &str) -> Vec<&'a str> {
    let mut found = steps(workflow);
    found.retain(|lines| holds(lines, text));
    assert_eq!(found.len(), 1, "expected one step with {text}");
    found.remove(0)
}

/// Every file under `.github`.
fn github_files() -> Vec<PathBuf> {
    fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, found);
            } else {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    walk(&root().join(".github"), &mut found);
    found
}

/// Every `action.yml` under `.github/actions`.
fn local_actions() -> Vec<PathBuf> {
    let mut found = github_files();
    found.retain(|path| {
        path.starts_with(root().join(".github/actions"))
            && matches!(
                path.file_name().and_then(|name| name.to_str()),
                Some("action.yml" | "action.yaml")
            )
    });
    found
}

fn run_script(script: &str, args: &[&Path]) -> Output {
    Command::new("python3")
        .arg(root().join(".github/scripts").join(script))
        .args(args)
        .output()
        .expect("python3 should run")
}

/// Whether one line is exactly `text`, so a comment or a neutered form doesn't count.
fn has_line(lines: &[&str], text: &str) -> bool {
    lines
        .iter()
        .any(|line| line.trim().trim_start_matches("- ") == text)
}

/// Every command in a job or action, in order: each `run:` value, and each line
/// of a `run: |` block.
fn commands(lines: &[&str]) -> Vec<String> {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let mut found = Vec::new();
    let mut block = None;
    for line in lines {
        if let Some(run_indent) = block {
            if line.trim().is_empty() {
                continue;
            }
            if indent(line) > run_indent {
                found.push(line.trim().to_owned());
                continue;
            }
            block = None;
        }
        match line.trim().trim_start_matches("- ").strip_prefix("run: ") {
            Some("|") => block = Some(indent(line)),
            Some(command) => found.push(command.to_owned()),
            None => {}
        }
    }
    found
}

/// Setup and tool-install lines. No list pins them, so a tool's version lives in
/// one place and can be bumped there.
const SETUP: &[&str] = &[
    "cargo install --locked cargo-",
    "mkdir ",
    "pg_isready ",
    "pgbouncer ",
    "sudo ",
];

/// Fails unless the job runs exactly these commands, setup lines aside. A later
/// step that changes a job's commands changes this list in the same PR.
fn assert_commands(workflow: &str, name: &str, expected: &[&str]) {
    let mut found = commands(&job(workflow, name));
    found.retain(|command| !SETUP.iter().any(|setup| command.starts_with(setup)));
    assert_eq!(found, expected, "job {name}");
}

/// Whether a line of shell turns a failure into a pass. After `||` only `exit`
/// with a failing status may follow, and `true`, `:`, `exit 0`, `return 0`, a
/// leading `!` and `set +...` may not start a command.
fn hides_failure(line: &str) -> bool {
    if line.contains("exit(0)") || line.contains("exit()") {
        return true;
    }
    let mut spaced = line.to_owned();
    for operator in ["||", "&&", ";", "(", ")"] {
        spaced = spaced.replace(operator, &format!(" {operator} "));
    }
    let words: Vec<&str> = spaced
        .split_whitespace()
        .map(|word| word.trim_matches(['"', '\'']))
        .collect();
    let zero = |word: Option<&&str>| word.is_some_and(|w| w.parse() == Ok(0_u32));
    let failing = |word: Option<&&str>| word.is_some_and(|w| w.parse::<u32>().is_ok_and(|n| n > 0));
    let starts_command = |i: usize| {
        i == 0
            || matches!(
                words[i - 1],
                ";" | "||" | "&&" | "|" | "(" | "{" | "then" | "else" | "do" | "run:"
            )
    };
    words.iter().enumerate().any(|(i, word)| match *word {
        "||" => !(words.get(i + 1) == Some(&"exit") && failing(words.get(i + 2))),
        "true" | ":" | "/bin/true" | "/usr/bin/true" | "!" => starts_command(i),
        "exit" | "return" => starts_command(i) && zero(words.get(i + 1)),
        "set" => starts_command(i) && words.get(i + 1).is_some_and(|w| w.starts_with('+')),
        _ => false,
    })
}

/// The `minute hour day month weekday` fields of a workflow's one cron line.
fn cron_fields(workflow: &str) -> Vec<String> {
    let triggers = top_level_block(workflow, "on");
    let cron = triggers
        .iter()
        .find(|line| line.trim().starts_with("- cron: "))
        .expect("no schedule");
    let fields: Vec<String> = cron
        .split('"')
        .nth(1)
        .unwrap()
        .split(' ')
        .map(str::to_owned)
        .collect();
    let fixed = |field: &String| field.parse::<u32>().is_ok();
    assert!(
        fixed(&fields[0]) && fixed(&fields[1]),
        "not one fixed time a day: {cron}"
    );
    fields
}

/// Puts an executable stub called `name` in `dir`, with the given `sh` body.
fn stub(dir: &Path, name: &str, body: &str) {
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A clean scratch directory for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// `PATH` with `dir` first, so a stub replaces the real tool.
fn path_with(dir: &Path) -> String {
    format!("{}:{}", dir.display(), std::env::var("PATH").unwrap())
}

fn holds(lines: &[&str], text: &str) -> bool {
    lines.iter().any(|line| line.contains(text))
}

/// `uses:` values in a file, without any trailing comment.
fn used_actions(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            line.trim_start()
                .trim_start_matches("- ")
                .strip_prefix("uses: ")
        })
        .map(|used| used.split_whitespace().next().unwrap().to_owned())
        .collect()
}

fn pinned_to_a_commit(action: &str) -> bool {
    action.split_once('@').is_some_and(|(_, rev)| {
        rev.len() == 40
            && rev
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

// covers: R-0792
#[test]
fn ci_runs_every_check_the_plan_names() {
    let ci = read(".github/workflows/ci.yml");
    for (name, expected) in [
        (
            "coverage",
            &[
                "python3 plans/plan-approved/tools/check_coverage.py --code crates tests benches fuzz .github",
            ][..],
        ),
        ("fmt", &["cargo fmt --all --check"]),
        (
            "clippy",
            &["cargo clippy --locked --workspace --all-targets --all-features -- -D warnings"],
        ),
        (
            "unit",
            &[
                "cargo test --locked --workspace --exclude morm-tests --all-targets",
                // Step 13: morm's type features off, each alone, and all of
                // them (R-0049, S13-6).
                "cargo test --locked -p morm --lib --no-default-features",
                "cargo test --locked -p morm --lib --no-default-features --features chrono",
                "cargo test --locked -p morm --lib --no-default-features --features uuid",
                "cargo test --locked -p morm --lib --no-default-features --features decimal",
                "cargo test --locked -p morm --lib --no-default-features --features time",
                "cargo test --locked -p morm --lib --features chrono",
                "cargo test --locked -p morm --doc --no-default-features --features time,decimal",
                // Step 14: the stale-session machine under loom.
                "cargo test --locked --release -p morm --lib stale::loom",
                "cargo test --locked -p morm-tests --features mgr --test model_meta 2>&1 | tee model_meta.out",
                "grep -q \"test result: ok. 2 passed\" model_meta.out",
                "cargo install --locked --path crates/morm-admin --root \"$RUNNER_TEMP/install\"",
                "\"$RUNNER_TEMP/install/bin/morm-admin\"",
            ],
        ),
        (
            "trybuild",
            &["cargo test --locked -p morm-tests --features ui --test ui"],
        ),
        ("doc", &["cargo test --locked --workspace --doc"]),
        (
            "integration",
            &[
                SPACE_LOCALE,
                MESSAGE_LOCALES,
                "cargo test --locked -p morm-tests",
                // Step 06: tables built from the schema metadata.
                "cargo test --locked -p morm-tests --features mgr --test schema 2>&1 | tee \
                 schema.out",
                "grep -q \"test result: ok. 4 passed\" schema.out",
                // Step 30: the models' CHECKs migrated through the diff.
                "cargo test --locked -p morm-tests --features mgr --test model_checks 2>&1 | tee \
                 model_checks.out",
                "grep -q \"test result: ok. 2 passed\" model_checks.out",
                "cargo test --locked -p morm-tests --features tls --test config",
                // Step 13: chrono's types on Postgres, with its opt-in
                // feature; time's ran in the default run above.
                "cargo test --locked -p morm-tests --features chrono --test types",
                // Step 56: chrono's types inside a composite.
                "cargo test --locked -p morm-tests --features chrono --test enum_types",
                // Step 29: morm-migrate on its own, with its default
                // features and with none, and rustls among its normal
                // dependencies with no features (T-0327). Its reader test
                // needs MONEY_LOCALE.
                MONEY_LOCALE,
                // Step 30: and the op tests, which the grep proves ran
                // (T-0135).
                "cargo test --locked -p morm-migrate --all-features 2>&1 | tee migrate.out",
                "grep -q \"test every_op_and_its_inverse_move_a_database_between_both_states ... \
                 ok\" migrate.out",
                // Step 32: makemigrations' end-to-end check, T-0209's and
                // T-0210's tests, and a table's and a column's rename's
                // carried names on Postgres 15 to 18, which the greps prove
                // ran.
                "grep -q \"test a_changed_model_writes_the_same_files_and_a_failed_proof_none ... \
                 ok\" migrate.out",
                "grep -q \"test decision_ids_hold_across_runs_and_change_with_their_source ... \
                 ok\" migrate.out",
                "grep -q \"test a_refusal_and_an_open_decision_together ... ok\" migrate.out",
                "grep -q \"test a_table_rename_carries_the_names_morm_gave_it ... ok\" \
                 migrate.out",
                "grep -q \"test a_column_rename_carries_the_names_morm_gave_it ... ok\" \
                 migrate.out",
                // Step 32's review 1: min_postgres's table of features on
                // each version, and the fixes' own tests.
                "grep -q \"test every_feature_runs_from_its_version_and_not_before ... ok\" \
                 migrate.out",
                "grep -q \"test up_reaches_every_object_the_models_declare ... ok\" migrate.out",
                "grep -q \"test a_dropped_tables_triggers_grants_and_policies_come_back_in_its_down \
                 ... ok\" migrate.out",
                "grep -q \"test a_down_puts_back_everything_what_it_dropped_had ... ok\" migrate.out",
                "grep -q \"test what_a_down_cant_put_back_is_refused_by_name ... ok\" migrate.out",
                "grep -q \"test a_hand_written_migrations_data_effect_never_hides_a_loss ... ok\" migrate.out",
                "grep -q \"test a_hand_written_migration_is_proven_and_sealed ... ok\" \
                 migrate.out",
                "grep -q \"test decisions_of_every_kind_and_both_directions ... ok\" migrate.out",
                "grep -q \"test the_same_change_on_two_branches_and_default_names_rebase ... ok\" \
                 migrate.out",
                // Its review 3's.
                "grep -q \"test a_foreign_key_to_a_table_named_as_a_function_is_written ... ok\" \
                 migrate.out",
                "grep -q \"test a_restricted_live_read_matches_every_migration_from_the_first ... ok\" \
                 migrate.out",
                "grep -q \"test made_up_rows_a_new_constraint_refuses_are_left_out ... ok\" \
                 migrate.out",
                "grep -q \"test a_hand_written_constraints_rows_are_left_out_too ... ok\" \
                 migrate.out",
                // Its check 4's.
                "grep -q \"test a_database_whose_own_objects_an_administrator_changed_matches_too ... ok\" \
                 migrate.out",
                "grep -q \"test a_new_objects_default_grants_are_managed_only_once_the_chain_sets_them ... ok\" \
                 migrate.out",
                "grep -q \"test every_trigger_case_is_refused_or_written_by_one_rule ... ok\" \
                 migrate.out",
                "grep -q \"test what_a_trigger_refusal_says_to_do_works ... ok\" \
                 migrate.out",
                "grep -q \"test a_down_a_foreign_key_stops_names_the_key_and_the_way_on ... ok\" \
                 migrate.out",
                "grep -q \"test a_hand_written_migration_says_what_it_left_out_and_why_its_lossy ... ok\" \
                 migrate.out",
                "cargo test --locked -p morm-migrate --no-default-features --features \
                 postgres-tests",
                // Step 31: `mgr lint` end to end, which the grep proves ran.
                "cargo test --locked -p morm-admin --features postgres-tests --bins lint 2>&1 | \
                 tee lint.out",
                "grep -q \"test cli::mgr::lint::pg_tests::\
                 lint_reports_the_pending_migration_and_with_url_only_big_tables ... ok\" \
                 lint.out",
                "grep -q \"test cli::mgr::lint::pg_tests::lint_plans_the_renames_was_answers ... \
                 ok\" lint.out",
                "grep -q \"test cli::mgr::lint::pg_tests::lint_sizes_a_table_a_was_renames_by_its_old_name ... ok\" lint.out",
                "cargo tree --locked -p morm-migrate --no-default-features -e normal | tee \
                 migrate-tree.out",
                "grep -q \"rustls v\" migrate-tree.out",
            ],
        ),
        (
            "pooler",
            &[
                "bash .github/scripts/start_pgbouncer.sh",
                "cargo test --locked -p morm-tests --features pooler --test pooler_old",
                "cargo test --locked -p morm-tests --features pooler --test smoke --test pooler \
                 --test pooler_stale --test pooler_reads",
                "cargo test --locked -p morm-tests --features pooler --test smoke --test pooler \
                 --test pooler_stale",
                "cargo test --locked -p morm-tests --features pooler --test smoke --test pooler \
                 --test pooler_timezone --test pooler_stale --test pooler_reads",
            ],
        ),
        (
            "standby",
            &[
                "bash .github/scripts/start_standby.sh",
                "bash .github/scripts/start_wrapped.sh",
                "cargo test --locked -p morm-tests --features standby --test standby --test standby_stale",
            ],
        ),
        ("msrv", &["cargo build --locked --workspace --all-targets"]),
        ("features", &["python3 .github/scripts/feature_combos.py"]),
    ] {
        assert_commands(&ci, name, expected);
    }
}

/// Step 10's `search_path` test: a locale in the server's container whose
/// `isspace()` counts 0x85 and 0xA0 as spaces.
const SPACE_LOCALE: &str = "docker exec -i \"$SERVER\" sh -s /usr/lib/locale/morm_space.ISO-8859-1 \
     < .github/scripts/space_locale.sh";

/// Step 14's stale-session tests: German and Spanish locales in the server's
/// container, for `lc_messages`.
const MESSAGE_LOCALES: &str =
    "docker exec -i \"$SERVER\" sh -s < .github/scripts/message_locales.sh";

/// Step 29's reader test: a locale in the server's container whose `money`
/// prints otherwise than `C`'s, for `lc_monetary`; the image builds only
/// `en_US`, whose `money` prints as `C`'s does.
const MONEY_LOCALE: &str =
    "docker exec \"$SERVER\" localedef --no-archive -i de_DE -f UTF-8 de_DE.UTF-8";

/// What step 10's tests need beside `MORM_TEST_DSN`, in every job that runs
/// them: the server's socket and a second server's, and the variables naming
/// them and the locale `SPACE_LOCALE` builds.
const STEP_10_SETUP: &[&str] = &[
    "/tmp/morm-pg:/var/run/postgresql",
    "postgres-second:",
    "/tmp/morm-pg2:/var/run/postgresql",
    "MORM_TEST_TCP: 127.0.0.1:5432",
    "MORM_TEST_SOCKET: /tmp/morm-pg:5432",
    "MORM_TEST_SECOND_SOCKET: /tmp/morm-pg2:5432",
    "MORM_TEST_SPACE_LOCALE: morm_space.ISO-8859-1",
    "SERVER: ${{ job.services.postgres.id }}",
];

fn assert_step_10_setup(job: &[&str], name: &str) {
    for line in STEP_10_SETUP {
        assert!(has_line(job, line), "{name} lacks {line}");
    }
}

// covers: R-0792, R-1238, R-1244
#[test]
fn integration_targets_each_version_and_transport() {
    let ci = read(".github/workflows/ci.yml");
    let integration = job(&ci, "integration");
    for line in [
        "pg: [15, 16, 17, 18]",
        "transport: [tcp, unix]",
        "transport: tcp",
        "host: 127.0.0.1",
        "transport: unix",
        "host: /tmp/morm-pg",
        "image: postgres:${{ matrix.pg }}",
        "/tmp/morm-pg:/var/run/postgresql",
        "MORM_TEST_TRANSPORT: ${{ matrix.transport }}",
        "MORM_TEST_PG_MAJOR: ${{ matrix.pg }}",
        "MORM_TEST_DSN: host=${{ matrix.host }} port=5432 user=postgres dbname=postgres",
    ] {
        assert!(has_line(&integration, line), "integration lacks {line}");
    }
    assert_step_10_setup(&integration, "integration");
    // The pooler job: each supported PgBouncer in front of each Postgres.
    let pooler = job(&ci, "pooler");
    for line in [
        "pg: [15, 16, 17, 18]",
        "image: postgres:${{ matrix.pg }}",
        "MORM_TEST_TRANSPORT: pgbouncer",
        "MORM_TEST_PG_MAJOR: ${{ matrix.pg }}",
        "MORM_TEST_DIRECT_DSN: host=127.0.0.1 port=5432 user=postgres dbname=postgres",
        "PG_MAJOR: ${{ matrix.pg }}",
    ] {
        assert!(has_line(&pooler, line), "pooler lacks {line}");
    }
    for (version, port) in [("1.20.1", 6420), ("1.22", 6422), ("1.26.1", 6426)] {
        let step = step(&ci, &format!("name: PgBouncer {version}"));
        for line in [
            format!("MORM_TEST_DSN: host=127.0.0.1 port={port} user=postgres dbname=postgres"),
            format!(
                "MORM_TEST_PGBOUNCER_ADMIN_DSN: host=127.0.0.1 port={port} user=postgres \
                 dbname=pgbouncer"
            ),
        ] {
            assert!(
                has_line(&step, &line),
                "PgBouncer {version}'s step lacks {line}"
            );
        }
    }
    let old = step(&ci, "name: PgBouncer 1.19.1");
    assert!(has_line(
        &old,
        "MORM_TEST_PGBOUNCER_REFUSES: 127.0.0.1:6419"
    ));
    assert!(has_line(
        &old,
        "MORM_TEST_PGBOUNCER_IGNORES: 127.0.0.1:6409"
    ));
    let newest = step(&ci, "name: PgBouncer 1.26.1");
    assert!(has_line(
        &newest,
        "MORM_TEST_PGBOUNCER_DROPS_TIMEZONE: 127.0.0.1:6436"
    ));
    // The standby job: the primary as the job's postgres service, so its
    // container is job.services.postgres.id, and the standby beside it.
    let standby = job(&ci, "standby");
    for line in [
        "pg: [15, 16, 17, 18]",
        "image: postgres:${{ matrix.pg }}",
        "MORM_TEST_PG_MAJOR: ${{ matrix.pg }}",
        "MORM_TEST_DSN: host=127.0.0.1 port=5432 user=postgres dbname=postgres",
        "MORM_TEST_STANDBY: 127.0.0.1:5433",
        "SERVER: ${{ job.services.postgres.id }}",
        "PG_MAJOR: ${{ matrix.pg }}",
    ] {
        assert!(has_line(&standby, line), "standby lacks {line}");
    }
}

// covers: R-1244
#[test]
fn the_standby_is_a_streaming_hot_standby_of_the_primary_that_ends_conflicts_in_seconds() {
    let script = read(".github/scripts/start_standby.sh");
    for text in [
        "image=postgres:$PG_MAJOR",
        "pg_basebackup -h 127.0.0.1 -p 5432 -U postgres -D /tmp/standby -R -X stream",
        "-c hot_standby=on -c hot_standby_feedback=off -c max_standby_streaming_delay=3s",
        "--network host --user postgres",
        "SELECT pg_is_in_recovery()",
    ] {
        assert!(script.contains(text), "start_standby.sh lacks {text}");
    }
    let tests = read("tests/Cargo.toml");
    assert!(
        tests.contains("[[test]]\nname = \"standby\"\nrequired-features = [\"standby\"]"),
        "the standby tests run behind their own feature"
    );
}

/// Each PgBouncer instance's config, by file name without `.ini`.
fn pgbouncer_configs() -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = fs::read_dir(root().join(".github/pgbouncer"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "ini"))
        .map(|path| {
            (
                path.file_stem().unwrap().to_str().unwrap().to_owned(),
                fs::read_to_string(&path).unwrap(),
            )
        })
        .collect();
    found.sort();
    found
}

/// A config's `key = value`, outside comments; `None` when it's unset.
fn ini_value<'a>(config: &'a str, key: &str) -> Option<&'a str> {
    config
        .lines()
        .filter(|line| !line.starts_with(';'))
        .find_map(|line| line.strip_prefix(&format!("{key} =")))
        .map(str::trim)
}

// covers: R-1238
#[test]
fn each_pgbouncer_instance_has_its_own_fixed_config_as_the_plan_sets_it() {
    let configs = pgbouncer_configs();
    let names: Vec<&str> = configs.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "1.19.1-ignores-options",
            "1.19.1-refuses",
            "1.20.1",
            "1.20.1-reconnect",
            "1.22",
            "1.22-reconnect",
            "1.26.1",
            "1.26.1-drops-timezone",
            "1.26.1-no-prepared",
            "1.26.1-reconnect",
            "1.26.1-reconnect-caches",
            "1.26.1-reconnect-reuseport-1",
            "1.26.1-reconnect-reuseport-2",
        ]
    );
    let mut ports = Vec::new();
    for (name, config) in &configs {
        let version = name.split('-').next().unwrap();
        let value = |key| ini_value(config, key);
        assert_eq!(value("pool_mode"), Some("transaction"), "{name}");
        // Several server sessions per pool, reached in turn (EA).
        let size: u32 = value("default_pool_size").unwrap().parse().unwrap();
        assert!(size >= 3, "{name}");
        assert_eq!(value("min_pool_size"), value("default_pool_size"), "{name}");
        assert_eq!(value("server_round_robin"), Some("1"), "{name}");
        // 1.24.0 changed max_prepared_statements' default, so 1.22 and 1.26.1
        // set it; 1.19.1 and 1.20.1 don't know it.
        let prepared = value("max_prepared_statements");
        match (version, name.as_str()) {
            ("1.19.1" | "1.20.1", _) => assert_eq!(prepared, None, "{name}"),
            (_, "1.26.1-no-prepared" | "1.22-reconnect" | "1.26.1-reconnect")
            | (_, "1.26.1-reconnect-reuseport-1" | "1.26.1-reconnect-reuseport-2") => {
                assert_eq!(prepared, Some("0"), "{name}")
            }
            _ => assert_eq!(prepared, Some("200"), "{name}"),
        }
        let ignored = value("ignore_startup_parameters");
        let expected = match name.as_str() {
            "1.19.1-refuses" => Some(""),
            "1.19.1-ignores-options" => Some("options"),
            "1.26.1-drops-timezone" => Some("TimeZone, standard_conforming_strings"),
            _ => None,
        };
        assert_eq!(ignored, expected, "{name}");
        // The RECONNECT test's instances: a long server_lifetime, and on
        // each, the single-connection database alone below three.
        if name.contains("reconnect") {
            assert_eq!(value("server_lifetime"), Some("86400"), "{name}");
        } else {
            assert_eq!(value("server_lifetime"), None, "{name}");
        }
        for line in config.lines().filter(|l| l.contains(" = host=")) {
            if line.starts_with("reconnect_one ") {
                assert!(line.ends_with("pool_size=1 min_pool_size=1"), "{line}");
            } else if line.contains("pool_size=") {
                assert!(line.ends_with("pool_size=3 min_pool_size=3"), "{line}");
            }
        }
        if name.contains("reuseport") {
            assert_eq!(value("so_reuseport"), Some("1"), "{name}");
            assert!(value("unix_socket_dir").is_some_and(|d| d.ends_with(&name[name.len() - 1..])));
        } else {
            ports.push(value("listen_port").unwrap().to_owned());
        }
    }
    let mut unique = ports.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), ports.len(), "each instance has its own port");
}

/// The SHA-256 the plan pins for each tarball.
const SHA_1_19_1: &str = "58c3eff9bb72c18133b28e1f034fd59356ea76281c65e127432ca101c208a394";
const SHA_1_20_1: &str = "24992cf557d73426d7048698dffc7b019e6364d4d8757ae2cf5e2471286a2088";

/// What one run of `start_pgbouncer.sh` did, under stubs.
struct PgBouncerRun {
    ok: bool,
    calls: String,
    log: String,
    /// What it wrote to `$GITHUB_OUTPUT`, as `name=value` lines.
    outputs: Vec<String>,
}

/// Runs `start_pgbouncer.sh` with stubs for `sudo`, `apt-get`, `systemctl`,
/// `pgbouncer`, `curl`, `sha256sum`, `docker` (pulling, building and running),
/// `pg_isready` and `psql` (which runs `SHOW VERSION`), each recording its
/// call. `faults` names what goes wrong, each `<what>=<how>`: `apt`, `pull`,
/// `build-inputs`, `curl-<version>` and `build-<version>` with `once` or
/// `always`; `sha-<version>=wrong`; `ready-<port>=never`; and
/// `version-<port>=<version reported>`.
fn run_start_pgbouncer(name: &str, faults: &[&str]) -> PgBouncerRun {
    let dir = scratch(&format!("start-pgbouncer-{name}"));
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let record = r#"echo "$(basename "$0") $*" >> "$STUB_DIR/calls""#;
    // Fails as STUB_FAULTS says for $1: once, then works; always; or not.
    let fault = r#"fault() {
  case " $STUB_FAULTS " in
  *" $1=always "*) return 1 ;;
  *" $1=once "*) [ -f "$STUB_DIR/failed-$1" ] && return 0; touch "$STUB_DIR/failed-$1"; return 1 ;;
  esac
}
"#;
    stub(&bin, "sudo", "exec \"$@\"\n");
    // The socket directories the configs name are under /tmp, which a test
    // leaves alone: recorded, not made.
    for tool in ["mkdir", "chmod"] {
        stub(
            &bin,
            tool,
            &format!(
                "case \"$*\" in *\" /tmp/\"*) {record} ;; *) exec /usr/bin/{tool} \"$@\" ;; esac\n"
            ),
        );
    }
    stub(
        &bin,
        "apt-get",
        &format!("{record}\n{fault}[ \"$1\" != install ] || fault apt || exit 100\n"),
    );
    stub(&bin, "systemctl", &format!("{record}\n"));
    stub(&bin, "pgbouncer", &format!("{record}\n"));
    stub(
        &bin,
        "curl",
        &format!(
            r#"{record}
{fault}while [ "$1" != -o ]; do shift; done
file=$2
version=${{3#https://www.pgbouncer.org/downloads/files/}}
version=${{version%%/*}}
fault "curl-$version" || exit 22
case " $STUB_FAULTS " in
*" sha-$version=wrong "*) echo 0000000000000000000000000000000000000000000000000000000000000bad > "$file" ;;
*) eval "echo \$STUB_SHA_$(echo "$version" | tr . _)" > "$file" ;;
esac
"#
        ),
    );
    stub(&bin, "sha256sum", "echo \"$(cat \"$1\")  $1\"\n");
    stub(
        &bin,
        "docker",
        &format!(
            r#"{record}
{fault}case "$1" in
pull) fault pull || exit 1 ;;
build) cat > /dev/null; fault build-inputs || exit 1 ;;
run)
  case "$*" in
  *" --rm "*) for v in 1.19.1 1.20.1; do case "$*" in *"pgbouncer-$v "*) fault "build-$v" || exit 2 ;; esac; done ;;
  esac ;;
logs) echo "FATAL cannot load config file" ;;
esac
"#
        ),
    );
    stub(
        &bin,
        "pg_isready",
        &format!(
            r#"{record}
case " $STUB_FAULTS " in *" ready-$4=never "*) exit 2 ;; esac
"#
        ),
    );
    stub(
        &bin,
        "psql",
        &format!(
            r#"{record}
case "$*" in *"SHOW VERSION"*) ;; *) exit 0 ;; esac
port=${{1#*port=}}
port=${{port%% *}}
for fault in $STUB_FAULTS; do
  case "$fault" in "version-$port="*) echo "PgBouncer ${{fault#*=}}"; exit 0 ;; esac
done
for entry in $STUB_VERSIONS; do
  case "$entry" in "$port="*) echo "PgBouncer ${{entry#*=}}"; exit 0 ;; esac
done
exit 2
"#
        ),
    );
    // Each instance's port, and the version it reports: apt's 1.22 as
    // Ubuntu's archive has it.
    let versions: Vec<String> = pgbouncer_configs()
        .iter()
        .map(|(name, config)| {
            let version = match name.split('-').next().unwrap() {
                "1.22" => "1.22.0",
                other => other,
            };
            format!("{}={version}", ini_value(config, "listen_port").unwrap())
        })
        .collect();
    let output_file = dir.join("github_output");
    fs::write(&output_file, "").unwrap();
    let runner_temp = dir.join("runner_temp");
    fs::create_dir_all(&runner_temp).unwrap();
    let output = Command::new("bash")
        .arg(root().join(".github/scripts/start_pgbouncer.sh"))
        .current_dir(root())
        .env("PATH", path_with(&bin))
        .env("RETRY_DELAY", "0")
        .env("READY_PAUSE", "0")
        .env("PG_MAJOR", "17")
        .env("GITHUB_OUTPUT", &output_file)
        .env("RUNNER_TEMP", &runner_temp)
        .env("STUB_DIR", &dir)
        .env("STUB_FAULTS", faults.join(" "))
        .env("STUB_VERSIONS", versions.join(" "))
        .env("STUB_SHA_1_19_1", SHA_1_19_1)
        .env("STUB_SHA_1_20_1", SHA_1_20_1)
        .output()
        .expect("bash should run");
    let calls = fs::read_to_string(dir.join("calls")).unwrap_or_default();
    let mut log = String::from_utf8(output.stdout.clone()).unwrap();
    log.push_str(&String::from_utf8(output.stderr.clone()).unwrap());
    let outputs = fs::read_to_string(&output_file)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    PgBouncerRun {
        ok: output.status.success(),
        calls,
        log,
        outputs,
    }
}

fn outputs(ran: &[&str], skipped: &[&str]) -> Vec<String> {
    let mut all: Vec<String> = ran
        .iter()
        .map(|v| format!("pgbouncer_{}=ran", v.replace('.', "_")))
        .chain(
            skipped
                .iter()
                .map(|v| format!("pgbouncer_{}=skipped", v.replace('.', "_"))),
        )
        .collect();
    all.sort();
    all
}

fn sorted(mut lines: Vec<String>) -> Vec<String> {
    lines.sort();
    lines
}

const VERSIONS: [&str; 4] = ["1.19.1", "1.20.1", "1.22", "1.26.1"];

// covers: R-1238
#[test]
fn start_pgbouncer_runs_each_version_or_skips_it_with_a_warning_and_fails_one_that_misbehaves() {
    let script = read(".github/scripts/start_pgbouncer.sh");
    // Each source pinned: the image by digest, the Debian image by digest, the
    // tarballs by SHA-256, and apt's version.
    for line in [
        "image=ghcr.io/cloudnative-pg/pgbouncer:1.26.1-202610260932-trixie@sha256:7e21afe7cfd4f77fde5bcf80237b99538ac9c35550faae6b1ff8cf744188dd7c",
        &format!("sha_1_19_1={SHA_1_19_1}"),
        &format!("sha_1_20_1={SHA_1_20_1}"),
    ] {
        assert!(script.lines().any(|l| l == line), "{line}");
    }
    let debian = script
        .lines()
        .find_map(|line| line.strip_prefix("debian=debian:"))
        .expect("a Debian image");
    let digest = debian.split_once("@sha256:").map(|(_, d)| d).unwrap_or("");
    assert!(
        digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
        "the Debian image isn't pinned by digest: {debian}"
    );
    assert!(script.contains(
        "sudo timeout 300 apt-get update && sudo timeout 300 apt-get install -y 'pgbouncer=1.22.*'"
    ));
    assert!(
        !script.lines().any(|l| l.trim() == "exit 0"),
        "it finishes normally, with no exit 0 line"
    );

    // Everything works: every version runs.
    let run = run_start_pgbouncer("ok", &[]);
    assert!(run.ok, "{}", run.log);
    assert_eq!(sorted(run.outputs), outputs(&VERSIONS, &[]));
    assert!(!run.log.contains("::warning::"), "{}", run.log);
    let configs = root().join(".github/pgbouncer");
    for (name, _) in pgbouncer_configs() {
        if name.starts_with("1.22") {
            assert!(
                run.calls
                    .contains(&format!("pgbouncer -d {}/{name}.ini\n", configs.display())),
                "{name}: {}",
                run.calls
            );
        } else {
            // In a container, as a non-root user.
            let started = run
                .calls
                .lines()
                .find(|l| {
                    l.starts_with("docker run -d --name morm-pgbouncer-")
                        && l.ends_with(&format!("/etc/pgbouncer/morm/{name}.ini"))
                })
                .unwrap_or_else(|| panic!("{name} isn't started: {}", run.calls));
            assert!(started.contains(" --user "), "{started}");
        }
    }
    // Each instance's SHOW VERSION, on its port and on its socket.
    assert!(run.calls.contains(
        "psql host=127.0.0.1 port=6419 user=postgres dbname=pgbouncer -tAc SHOW VERSION\n"
    ));
    assert!(run.calls.contains("psql host=/tmp/morm-pgbouncer-reuseport-2 port=6546 user=postgres dbname=pgbouncer -tAc SHOW VERSION\n"));
    // 1.19.1 and 1.20.1 built from their tarballs in the Debian image.
    for version in ["1.19.1", "1.20.1"] {
        assert!(run.calls.contains(&format!(
            "curl -fsSL -o {}/pgbouncer/pgbouncer-{version}.tar.gz https://www.pgbouncer.org/downloads/files/{version}/pgbouncer-{version}.tar.gz\n",
            run_temp("ok").display()
        )), "{}", run.calls);
    }
    assert!(
        run.calls
            .contains("docker build -t morm-pgbouncer-builder -\n")
    );

    // Installed on the second try: each runs.
    let run = run_start_pgbouncer(
        "second-try",
        &[
            "apt=once",
            "pull=once",
            "build-inputs=once",
            "curl-1.20.1=once",
            "build-1.19.1=once",
        ],
    );
    assert!(run.ok, "{}", run.log);
    assert_eq!(sorted(run.outputs), outputs(&VERSIONS, &[]));
    assert!(!run.log.contains("::warning::"), "{}", run.log);

    // Failing twice: skipped, with a warning naming the PgBouncer and
    // Postgres versions, and the script still finishes with status 0.
    let run = run_start_pgbouncer(
        "down",
        &["apt=always", "pull=always", "build-inputs=always"],
    );
    assert!(run.ok, "{}", run.log);
    assert_eq!(sorted(run.outputs), outputs(&[], &VERSIONS));
    for version in VERSIONS {
        assert!(
            run.log.contains(&format!(
                "::warning::PgBouncer {version} skipped on Postgres 17: install failed"
            )),
            "{version}: {}",
            run.log
        );
    }
    assert!(!run.calls.contains("docker run -d"), "{}", run.calls);
    assert!(!run.calls.contains("pgbouncer -d"), "{}", run.calls);
    let run = run_start_pgbouncer("no-download", &["curl-1.20.1=always"]);
    assert!(run.ok, "{}", run.log);
    assert_eq!(
        sorted(run.outputs),
        outputs(&["1.19.1", "1.22", "1.26.1"], &["1.20.1"])
    );
    assert!(run.log.contains("::warning::PgBouncer 1.20.1 skipped on Postgres 17: install failed: pgbouncer-1.20.1.tar.gz couldn't be downloaded"), "{}", run.log);

    // A tarball with the wrong SHA-256: skipped the same way, its warning
    // naming the file, the expected hash and the one found.
    let run = run_start_pgbouncer("wrong-sha", &["sha-1.19.1=wrong"]);
    assert!(run.ok, "{}", run.log);
    assert_eq!(
        sorted(run.outputs),
        outputs(&["1.20.1", "1.22", "1.26.1"], &["1.19.1"])
    );
    let warning = run
        .log
        .lines()
        .find(|l| l.starts_with("::warning::PgBouncer 1.19.1 skipped on Postgres 17: "))
        .unwrap_or_else(|| panic!("{}", run.log));
    for part in [
        "pgbouncer-1.19.1.tar.gz",
        SHA_1_19_1,
        "0000000000000000000000000000000000000000000000000000000000000bad",
    ] {
        assert!(warning.contains(part), "{warning}");
    }
    assert!(
        !run.calls.contains("pgbouncer-1.19.1 &&"),
        "never built: {}",
        run.calls
    );

    // Installed but not answering, or reporting another version: the job
    // fails, with the container's log for an image's.
    for (name, faults) in [
        ("apt-not-ready", &["ready-6422=never"][..]),
        ("image-not-ready", &["ready-6426=never"]),
        ("built-not-ready", &["ready-6409=never"]),
        ("wrong-version", &["version-6420=1.21.0"]),
        ("wrong-apt-version", &["version-6522=1.23.1"]),
    ] {
        let run = run_start_pgbouncer(name, faults);
        assert!(!run.ok, "{name}: {}", run.log);
        assert!(run.log.contains("::error::"), "{name}: {}", run.log);
        if name.ends_with("version") {
            assert!(
                run.log.contains("reports \"PgBouncer 1.2"),
                "{name}: {}",
                run.log
            );
        }
        if name == "image-not-ready" {
            assert!(
                run.log.contains("FATAL cannot load config file"),
                "{}",
                run.log
            );
        }
    }
}

/// `RUNNER_TEMP` of a stubbed run.
fn run_temp(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("start-pgbouncer-{name}"))
        .join("runner_temp")
}

// covers: R-1238
#[test]
fn the_readme_ends_with_contributing_and_its_notice_on_skipped_versions() {
    let readme = read("README.md");
    let (_, last) = readme
        .rsplit_once("\n## ")
        .expect("the README has sections");
    assert!(
        last.starts_with("Contributing\n"),
        "the README's last section is Contributing: {last}"
    );
    assert!(
        last.contains(
            "> **A green `pooler` job can have skipped a PgBouncer version.** When a version \
             can't be installed in a run, after one retry, or its download doesn't match its \
             pinned SHA-256, its cases are skipped, not failed, and the job writes a \
             `::warning::` naming the PgBouncer and Postgres versions, such as `PgBouncer 1.22 \
             skipped on Postgres 17: install failed`. Open the run's summary and read its \
             annotations before trusting a green run. If a version was skipped, rerun the job; \
             if it's skipped again, say so in the PR, and don't merge a change to pooler \
             behaviour until a run has covered every version."
        ),
        "{last}"
    );
}

// covers: R-1238
#[test]
fn each_version_s_test_step_runs_unless_the_start_step_skipped_that_version() {
    let ci = read(".github/workflows/ci.yml");
    let start = step(&ci, "run: bash .github/scripts/start_pgbouncer.sh");
    let id = start
        .iter()
        .find_map(|line| line.trim().strip_prefix("id: "))
        .expect("the start step has an id");
    let written: Vec<String> = run_start_pgbouncer("workflow", &[])
        .outputs
        .iter()
        .map(|line| line.split_once('=').unwrap().0.to_owned())
        .collect();
    let pooler = job(&ci, "pooler");
    let mut read_outputs = Vec::new();
    for lines in steps(&pooler.join("\n")) {
        let Some(condition) = lines
            .iter()
            .find_map(|line| line.trim().trim_start_matches("- ").strip_prefix("if: "))
        else {
            continue;
        };
        // One condition, comparing with != 'skipped', so a missing or
        // misspelled output, an empty string, runs the step.
        let (output, rest) = condition
            .strip_prefix(&format!("steps.{id}.outputs."))
            .and_then(|c| c.split_once(' '))
            .unwrap_or_else(|| panic!("{condition} doesn't read the start step's outputs"));
        assert_eq!(rest, "!= 'skipped'", "{condition}");
        assert!(
            written.iter().any(|w| w == output),
            "{output} isn't an output start_pgbouncer.sh writes: {written:?}"
        );
        let version = output.trim_start_matches("pgbouncer_").replace('_', ".");
        assert!(
            has_line(&lines, &format!("name: PgBouncer {version}")),
            "{condition} guards another version's step"
        );
        assert!(
            commands(&lines)
                .iter()
                .all(|c| c.starts_with("cargo test --locked -p morm-tests --features pooler")),
            "{lines:?}"
        );
        read_outputs.push(output.to_owned());
    }
    read_outputs.sort();
    let mut written = written;
    written.sort();
    assert_eq!(read_outputs, written, "one step per version");
}

// covers: R-0792
#[test]
fn trybuild_and_msrv_run_on_the_msrv() {
    let ci = read(".github/workflows/ci.yml");
    let manifest = read("Cargo.toml");
    let rust_version = manifest
        .lines()
        .find_map(|line| line.strip_prefix("rust-version = "))
        .expect("no rust-version in the workspace");
    let msrv = format!("MSRV: {rust_version}");
    assert!(
        has_line(&top_level_block(&ci, "env"), &msrv),
        "ci.yml's MSRV differs from rust-version, {rust_version}"
    );
    for name in ["msrv", "trybuild"] {
        assert!(
            has_line(&job(&ci, name), "toolchain: ${{ env.MSRV }}"),
            "{name} doesn't run on the MSRV"
        );
    }
}

// covers: R-0792
#[test]
fn setup_rust_installs_the_toolchain_it_is_given() {
    let action = read(".github/actions/setup-rust/action.yml");
    let lines: Vec<&str> = action.lines().collect();
    assert!(has_line(&lines, "TOOLCHAIN: ${{ inputs.toolchain }}"));
    let found = commands(&lines);
    assert!(
        found
            .iter()
            .any(|command| command.starts_with("rustup toolchain install \"$TOOLCHAIN\" ")),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .any(|command| command == "rustup default \"$TOOLCHAIN\""),
        "{found:?}"
    );
}

// covers: R-0792
#[test]
fn feature_combos_checks_every_combination_and_stops_on_a_failure() {
    let dir = scratch("feature-combos");
    let metadata = serde_json::json!({"packages": [
        {"name": "morm", "publish": null, "features": {"default": [], "a": [], "b": []}},
        {"name": "morm-tests", "publish": [], "features": {"pooler": []}},
    ]});
    fs::write(dir.join("metadata.json"), metadata.to_string()).unwrap();
    stub(
        &dir,
        "cargo",
        "case \"$1\" in\n\
         metadata) cat \"$STUB_DIR/metadata.json\" ;;\n\
         check) echo \"$*\" >> \"$STUB_DIR/calls\"\n\
         case \"$*\" in *\"$STUB_FAIL\"*) exit 1 ;; esac ;;\n\
         esac\n",
    );
    let run = |fail_on: &str| {
        let _ = fs::remove_file(dir.join("calls"));
        Command::new("python3")
            .arg(root().join(".github/scripts/feature_combos.py"))
            .env("PATH", path_with(&dir))
            .env("STUB_DIR", &dir)
            .env("STUB_FAIL", fail_on)
            .output()
            .expect("python3 should run")
    };

    assert!(run("no such argument").status.success());
    let calls = fs::read_to_string(dir.join("calls")).unwrap();
    let base = "check --locked -p morm --all-targets";
    let none = "--no-default-features --features";
    assert_eq!(
        calls.lines().collect::<Vec<_>>(),
        [
            format!("{base} {none} "),
            format!("{base} {none} a"),
            format!("{base} {none} b"),
            format!("{base} {none} a,b"),
            base.to_owned(),
        ]
    );

    assert!(!run("--features a,b").status.success());
    let calls = fs::read_to_string(dir.join("calls")).unwrap();
    assert_eq!(calls.lines().count(), 4, "it must stop at the failure");
}

// covers: R-0049
#[test]
fn only_a_chrono_build_ignores_chronos_advisory() {
    // deny.toml, which checks the default build, ignores nothing, and
    // deny-chrono.toml is it with one advisory ignored, chrono's, for a
    // stated reason (owner decision, "chrono unmaintained").
    let deny = read("deny.toml");
    assert!(!deny.contains("[advisories]") && !deny.contains("ignore"));
    let chrono = read("deny-chrono.toml");
    let extra = chrono
        .strip_prefix(deny.as_str())
        .expect("deny-chrono.toml starts with deny.toml, unchanged");
    let lines: Vec<&str> = extra
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    assert_eq!(lines.len(), 4, "{lines:?}");
    assert_eq!(lines[0], "[advisories]");
    assert_eq!(lines[1], "ignore = [");
    assert!(
        lines[2].starts_with("{ id = \"RUSTSEC-2026-0543\", reason = \"chrono is deprecated")
            && lines[2].ends_with("\" },"),
        "{}",
        lines[2]
    );
    assert_eq!(lines[3], "]");
    // The README's loud notice, with its "use this when" line.
    let readme = read("README.md");
    assert!(readme.contains(
        "> **chrono is unmaintained upstream, so morm's `chrono` feature is off by default.**"
    ));
    assert!(readme.contains("> Use this when an app's code already passes chrono values"));
    // morm's default features leave chrono out.
    let cargo = read("crates/morm/Cargo.toml");
    let cargo: Vec<&str> = cargo.lines().collect();
    assert!(has_line(&cargo, r#"default = ["time", "uuid", "decimal"]"#));
    assert!(has_line(
        &cargo,
        r#"chrono = ["dep:chrono", "tokio-postgres/with-chrono-0_4"]"#
    ));
}

// covers: R-0793
#[test]
fn nightly_runs_daily_and_on_demand_with_every_long_check() {
    let nightly = read(".github/workflows/nightly.yml");
    assert!(has_line(
        &top_level_block(&nightly, "on"),
        "workflow_dispatch:"
    ));
    assert_eq!(cron_fields(&nightly)[2..], ["*", "*", "*"], "not daily");
    // It runs step 10's tests too, so it has their setup (the owner's answer
    // to step 10's question 3).
    assert_commands(
        &nightly,
        "property",
        &[
            SPACE_LOCALE,
            MESSAGE_LOCALES,
            "cargo test --locked --workspace",
            "cargo test --locked -p morm-tests --features chrono --test types",
            // Step 29: morm-migrate's Postgres tests, behind their feature;
            // its reader test needs MONEY_LOCALE.
            MONEY_LOCALE,
            "cargo test --locked -p morm-migrate --features postgres-tests",
        ],
    );
    assert_commands(
        &nightly,
        "fuzz",
        &[
            "if [ ! -d fuzz ]; then",
            "echo \"No fuzz targets yet.\"",
            "else",
            "targets=$(cargo fuzz list)",
            "if [ -z \"$targets\" ]; then",
            "echo \"::error::cargo fuzz list found no targets.\"",
            "exit 1",
            "fi",
            "for target in $targets; do",
            "cargo fuzz run \"$target\" -- -max_total_time=300",
            "done",
            "fi",
        ],
    );
    assert_commands(
        &nightly,
        "full-chain",
        &[
            MONEY_LOCALE,
            "cargo test --locked -p morm-migrate --all-features",
        ],
    );
    assert_commands(&nightly, "audit", &["cargo audit"]);
    assert_commands(
        &nightly,
        "deny",
        &[
            "cargo deny --locked check",
            "cargo deny --locked --features morm/chrono --config deny-chrono.toml check",
        ],
    );
    let property = job(&nightly, "property");
    assert!(has_line(&property, "PROPTEST_CASES: 100000"));
    assert!(has_line(&property, "MORM_TEST_PG_MAJOR: 18"));
    assert_step_10_setup(&property, "property");
    let full_chain = job(&nightly, "full-chain");
    for line in [
        "pg: [15, 16, 17, 18]",
        "image: postgres:${{ matrix.pg }}",
        "MORM_TEST_PG_MAJOR: ${{ matrix.pg }}",
    ] {
        assert!(has_line(&full_chain, line), "full-chain lacks {line}");
    }
}

/// How a workflow restarts its target server for the restart tests.
const RESTART: &str = "MORM_TEST_RESTART: docker restart ${{ job.services.postgres.id }}";

/// Whether a `cargo test` command runs `hold.rs` or `pool.rs`, whose restart
/// checks need `MORM_TEST_RESTART` when the target is a service container.
fn runs_restart_tests(command: &str) -> bool {
    let words: Vec<&str> = command.split_whitespace().collect();
    if !command.starts_with("cargo test ") || words.contains(&"--doc") {
        return false;
    }
    if words.contains(&"--workspace") {
        return !words.windows(2).any(|w| w == ["--exclude", "morm-tests"]);
    }
    if words.windows(2).any(|w| w == ["-p", "morm-tests"]) {
        let targets: Vec<&str> = words
            .windows(2)
            .filter(|w| w[0] == "--test")
            .map(|w| w[1])
            .collect();
        return targets.is_empty() || targets.iter().any(|t| *t == "hold" || *t == "pool");
    }
    false
}

/// The trimmed lines of a job's own `env:` block.
fn job_env<'a>(job: &[&'a str]) -> Vec<&'a str> {
    let Some(start) = job.iter().position(|l| *l == "    env:") else {
        return Vec::new();
    };
    job[start + 1..]
        .iter()
        .take_while(|l| l.starts_with("      ") || l.is_empty())
        .copied()
        .collect()
}

// Steps 11's and 12's restart checks (the pool's and a lost hold's) restart
// the server; against a service container that is MORM_TEST_RESTART, so every
// step that runs them there sets it. nightly.yml and release.yml once lacked
// it, and their test runs failed.
// covers: R-0697, R-0792, R-0793, R-0795
#[test]
fn every_test_run_against_a_service_container_can_restart_it() {
    let mut checked = Vec::new();
    for path in workflow_files() {
        let workflow = fs::read_to_string(&path).unwrap();
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        for name in job_names(&workflow) {
            let lines = job(&workflow, &name);
            let env = job_env(&lines);
            if !env.iter().any(|l| l.trim().starts_with("MORM_TEST_DSN:")) {
                continue;
            }
            let text = lines.join("\n");
            for step in steps(&text) {
                if !commands(&step).iter().any(|c| runs_restart_tests(c)) {
                    continue;
                }
                assert!(
                    has_line(&step, RESTART) || has_line(&env, RESTART),
                    "{file} job {name} runs the restart tests without {RESTART}"
                );
                checked.push(format!("{file} {name}"));
            }
        }
    }
    checked.sort();
    assert_eq!(
        checked,
        [
            "ci.yml integration",
            "nightly.yml property",
            "release.yml test"
        ],
        "the jobs that run the restart tests against a service container"
    );
}

// Step 13: tests/types.rs, chrono's round trips, needs morm's opt-in chrono
// feature, so a plain `cargo test` leaves it out. Every job that runs the
// integration tests against a service container also runs it with the
// feature; nightly.yml and release.yml once didn't.
// covers: R-0049
#[test]
fn every_integration_run_also_runs_chrono_types() {
    const CHRONO: &str = "cargo test --locked -p morm-tests --features chrono --test types";
    let mut checked = Vec::new();
    for path in workflow_files() {
        let workflow = fs::read_to_string(&path).unwrap();
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        for name in job_names(&workflow) {
            let lines = job(&workflow, &name);
            if !job_env(&lines)
                .iter()
                .any(|l| l.trim().starts_with("MORM_TEST_DSN:"))
            {
                continue;
            }
            let text = lines.join("\n");
            let commands: Vec<String> = steps(&text).iter().flat_map(|s| commands(s)).collect();
            if !commands.iter().any(|c| runs_restart_tests(c)) {
                continue;
            }
            assert!(
                commands.iter().any(|c| c == CHRONO),
                "{file} job {name} runs the integration tests without `{CHRONO}`"
            );
            checked.push(format!("{file} {name}"));
        }
    }
    checked.sort();
    assert_eq!(
        checked,
        [
            "ci.yml integration",
            "nightly.yml property",
            "release.yml test"
        ]
    );
}

#[test]
fn runs_restart_tests_knows_which_commands_reach_hold_and_pool() {
    for command in [
        "cargo test --locked --workspace",
        "cargo test --locked -p morm-tests",
        "cargo test --locked -p morm-tests --test hold",
        "cargo test --locked -p morm-tests --test smoke --test pool",
    ] {
        assert!(runs_restart_tests(command), "{command}");
    }
    for command in [
        "cargo test --locked --workspace --exclude morm-tests --all-targets",
        "cargo test --locked --workspace --doc",
        "cargo test --locked -p morm-tests --features pooler --test smoke --test pooler",
        "cargo test --locked -p morm-migrate --all-features",
        "cargo install --locked cargo-audit",
    ] {
        assert!(!runs_restart_tests(command), "{command}");
    }
}

// The job's own script, run the way Actions runs a step with no `shell:`.
// covers: R-0793
#[test]
fn fuzz_fails_on_a_failed_or_empty_list_and_skips_without_a_fuzz_folder() {
    let nightly = read(".github/workflows/nightly.yml");
    let dir = scratch("fuzz-job");
    let script = dir.join("job.sh");
    fs::write(&script, commands(&job(&nightly, "fuzz")).join("\n")).unwrap();
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    stub(
        &bin,
        "cargo",
        "echo \"$*\" >> \"$STUB_DIR/calls\"\n\
         if [ \"$*\" = 'fuzz list' ]; then\n\
         [ \"$STUB_MODE\" = empty ] || printf 'one\\ntwo\\n'\n\
         [ \"$STUB_MODE\" != list-fails ] || exit 1\n\
         fi\n",
    );
    let run = |mode: &str, fuzz_folder: bool| {
        let work = scratch("fuzz-job/work");
        if fuzz_folder {
            fs::create_dir(work.join("fuzz")).unwrap();
        }
        let _ = fs::remove_file(dir.join("calls"));
        let output = Command::new("bash")
            .arg("-e")
            .arg(&script)
            .current_dir(&work)
            .env("PATH", path_with(&bin))
            .env("STUB_DIR", &dir)
            .env("STUB_MODE", mode)
            .output()
            .expect("bash should run");
        let calls = fs::read_to_string(dir.join("calls")).unwrap_or_default();
        (output, calls)
    };

    let (output, calls) = run("targets", false);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(calls, "", "no fuzz folder means nothing to run");

    let (output, calls) = run("targets", true);
    assert!(output.status.success(), "{output:?}");
    let fuzz_calls: Vec<&str> = calls.lines().filter(|l| l.starts_with("fuzz ")).collect();
    assert_eq!(
        fuzz_calls,
        [
            "fuzz list",
            "fuzz run one -- -max_total_time=300",
            "fuzz run two -- -max_total_time=300",
        ]
    );

    for mode in ["list-fails", "empty"] {
        let (output, calls) = run(mode, true);
        assert!(!output.status.success(), "{mode} must fail the job");
        assert!(!calls.contains("fuzz run"), "{mode}: {calls}");
    }
}

// covers: R-0794
#[test]
fn bench_runs_weekly_and_on_demand_and_compares_with_the_last_run() {
    let bench = read(".github/workflows/bench.yml");
    assert!(has_line(
        &top_level_block(&bench, "on"),
        "workflow_dispatch:"
    ));
    let cron = cron_fields(&bench);
    assert_eq!(cron[2..4], ["*", "*"], "not weekly");
    assert!(cron[4].parse::<u32>().is_ok(), "not weekly");
    assert_commands(
        &bench,
        "bench",
        &[
            "cargo bench --locked --workspace --exclude morm-tests | tee bench-results/cargo-bench.txt",
            "bash .github/scripts/install_time.sh",
            "cargo build --locked --release -p morm-admin",
            "/usr/bin/time -f %M -o bench-results/rss.txt target/release/morm-admin --version > /dev/null",
            "python3 .github/scripts/bench_metrics.py target/release/morm-admin bench-results/rss.txt bench-results/cargo-bench.txt bench-results/metrics.json",
            "bash .github/scripts/fetch_last_bench.sh",
            "python3 .github/scripts/bench_compare.py bench-results/metrics.json previous/metrics.json | tee -a \"$GITHUB_STEP_SUMMARY\"",
        ],
    );
    let job = job(&bench, "bench");
    for line in [
        "GH_TOKEN: ${{ github.token }}",
        "name: bench-results",
        "path: bench-results",
        "retention-days: 90",
    ] {
        assert!(has_line(&job, line), "bench lacks {line}");
    }
}

// covers: R-0794
// Stubs stand in for `sudo`, `apt-get`, `curl`, `sha256sum`, `dpkg-deb` and
// `install`, and record each call, so every path of the script runs here.
#[test]
fn bench_installs_gnu_time_from_another_source_when_apt_fails() {
    let bench = read(".github/workflows/bench.yml");
    let install_step = step(&bench, "Install GNU time");
    assert!(
        has_line(&install_step, "run: bash .github/scripts/install_time.sh"),
        "the bench job doesn't install GNU time through install_time.sh"
    );
    assert!(
        !commands(&job(&bench, "bench"))
            .iter()
            .any(|command| command.contains("apt-get")),
        "the bench job runs apt-get outside install_time.sh"
    );
    let script = read(".github/scripts/install_time.sh");
    let sha = script
        .lines()
        .find_map(|line| line.strip_prefix("deb_sha256="))
        .expect("install_time.sh pins no SHA-256");
    assert!(
        sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_hexdigit()),
        "the fallback package isn't pinned by SHA-256: {sha}"
    );
    let urls: Vec<&str> = script
        .lines()
        .skip_while(|line| *line != "urls=(")
        .skip(1)
        .take_while(|line| *line != ")")
        .map(str::trim)
        .collect();
    assert_eq!(urls.len(), 2, "install_time.sh needs two download sources");
    assert!(
        urls.iter().all(|url| url.starts_with("https://")),
        "{urls:?}"
    );

    let dir = scratch("install-time");
    let bin = dir.join("bin");
    let tmp = dir.join("tmp");
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(&tmp).unwrap();
    let record = r#"echo "$(basename "$0") $*" >> "$STUB_DIR/calls""#;
    let last = r#"for a in "$@"; do last=$a; done"#;
    stub(&bin, "sudo", "exec \"$@\"\n");
    stub(
        &bin,
        "apt-get",
        &format!(
            r#"{record}
case "$STUB_MODE" in
flaky) [ ! -f "$STUB_DIR/failed" ] || exit 0; touch "$STUB_DIR/failed"; exit 100 ;;
ok) ;;
*) exit 100 ;;
esac
"#
        ),
    );
    stub(
        &bin,
        "curl",
        &format!(
            r#"{last}
echo "curl $last" >> "$STUB_DIR/calls"
case "$STUB_MODE" in
all-down) exit 6 ;;
mirror-down) case "$last" in https://deb.debian.org/*) exit 6 ;; esac ;;
esac
"#
        ),
    );
    stub(
        &bin,
        "sha256sum",
        r#"read -r sum file
echo "sha256sum $sum" >> "$STUB_DIR/calls"
[ "$STUB_MODE" != bad-sha ] || exit 1
"#,
    );
    stub(
        &bin,
        "dpkg-deb",
        r#"echo "dpkg-deb $1" >> "$STUB_DIR/calls"
mkdir -p "$3/usr/bin" && touch "$3/usr/bin/time"
"#,
    );
    stub(
        &bin,
        "install",
        &format!("{last}\necho \"install $last\" >> \"$STUB_DIR/calls\"\n"),
    );
    let run = |mode: &str| {
        let _ = fs::remove_file(dir.join("calls"));
        let _ = fs::remove_file(dir.join("failed"));
        let output = Command::new("bash")
            .arg(root().join(".github/scripts/install_time.sh"))
            .current_dir(root())
            .env("PATH", path_with(&bin))
            .env("RETRY_DELAY", "0")
            .env("TMPDIR", &tmp)
            .env("STUB_DIR", &dir)
            .env("STUB_MODE", mode)
            .output()
            .expect("bash should run");
        let calls = fs::read_to_string(dir.join("calls")).unwrap_or_default();
        let log = String::from_utf8(output.stdout.clone()).unwrap();
        (output.status.success(), calls, log)
    };
    let update = "apt-get update\n";
    let apt = "apt-get install -y time\n";
    let fetch = |url: &str| format!("curl {url}\nsha256sum {sha}\n");
    let unpack = "dpkg-deb -x\ninstall /usr/bin/time\n";

    let (ok, calls, _) = run("ok");
    assert!(ok);
    assert_eq!(calls, format!("{update}{apt}"));

    let (ok, calls, _) = run("flaky");
    assert!(ok, "one failure is retried");
    assert_eq!(calls, format!("{update}{update}{apt}"));

    let (ok, calls, log) = run("down");
    assert!(ok, "two failures install the pinned package: {log}");
    assert_eq!(calls, format!("{update}{update}{}{unpack}", fetch(urls[0])));
    assert!(log.contains("::warning::"), "{log}");

    let (ok, calls, log) = run("mirror-down");
    assert!(ok, "a failed download tries the other source: {log}");
    assert_eq!(
        calls,
        format!(
            "{update}{update}curl {}\n{}{unpack}",
            urls[0],
            fetch(urls[1])
        )
    );

    let (ok, calls, log) = run("bad-sha");
    assert!(
        !ok,
        "a package that doesn't match the pin is never installed"
    );
    assert_eq!(
        calls,
        format!("{update}{update}{}{}", fetch(urls[0]), fetch(urls[1]))
    );
    assert!(log.contains("::error::"), "{log}");

    let (ok, calls, log) = run("all-down");
    assert!(!ok, "every source failing fails the step");
    assert_eq!(
        calls,
        format!("{update}{update}curl {}\ncurl {}\n", urls[0], urls[1])
    );
    assert!(log.contains("::error::"), "{log}");

    assert!(
        script.contains(
            "sudo timeout 300 apt-get update && sudo timeout 300 apt-get install -y time"
        ),
        "each apt command must be cut off, so a hung mirror counts as a failure"
    );
    assert!(
        script.contains("curl -fsSL --max-time 120 "),
        "each download must be cut off, so a hung source counts as a failure"
    );
}

// The stub runs each `--jq` filter with real `jq` on sample JSON, so a wrong filter
// fails here. Real `gh` prints nothing for a null, and the stub does the same.
// covers: R-0794
#[test]
fn bench_fetches_the_last_results_into_the_folder_it_compares() {
    let dir = scratch("fetch-last-bench");
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    stub(
        &bin,
        "gh",
        r#"echo "$*" >> "$STUB_DIR/calls"
for last in "$@"; do :; done
filter() {
  out=$(printf '%s' "$1" | jq -r "$last") || exit 1
  [ "$out" = null ] || printf '%s\n' "$out"
}
case "$1 $2" in
'run list')
  case "$STUB_MODE" in
  list-fails) exit 1 ;;
  no-run) filter '[]' ;;
  *) filter '[{"databaseId": 123}, {"databaseId": 99}]' ;;
  esac ;;
'api repos/owner/repo/actions/runs/123/artifacts')
  case "$STUB_MODE" in
  api-fails) exit 1 ;;
  no-artifact) filter '{"artifacts": []}' ;;
  expired) filter '{"artifacts": [{"name": "other", "expired": false}, {"name": "bench-results", "expired": true}]}' ;;
  *) filter '{"artifacts": [{"name": "other", "expired": true}, {"name": "bench-results", "expired": false}]}' ;;
  esac ;;
'run download')
  [ "$STUB_MODE" != download-fails ] || exit 1
  mkdir -p "$last"
  [ "$STUB_MODE" = no-metrics ] || echo '{}' > "$last/metrics.json" ;;
*) exit 1 ;;
esac
"#,
    );
    let run = |mode: &str| {
        let work = scratch("fetch-last-bench/work");
        let _ = fs::remove_file(dir.join("calls"));
        let output = Command::new("bash")
            .arg(root().join(".github/scripts/fetch_last_bench.sh"))
            .current_dir(&work)
            .env("PATH", path_with(&bin))
            .env("STUB_DIR", &dir)
            .env("STUB_MODE", mode)
            .env("GITHUB_REF_NAME", "the-branch")
            .env("GITHUB_REPOSITORY", "owner/repo")
            .output()
            .expect("bash should run");
        let calls = fs::read_to_string(dir.join("calls")).unwrap_or_default();
        (output, work.join("previous/metrics.json").exists(), calls)
    };

    let (output, fetched, calls) = run("present");
    assert!(output.status.success(), "{output:?}");
    assert!(fetched, "bench compares previous/metrics.json");
    let calls: Vec<&str> = calls.lines().collect();
    assert_eq!(calls.len(), 3, "{calls:?}");
    assert_eq!(
        calls[0],
        "run list --workflow bench.yml --branch the-branch --status success --limit 1 --json databaseId --jq .[0].databaseId"
    );
    assert_eq!(
        calls[2],
        "run download 123 --name bench-results --dir previous"
    );

    for mode in ["expired", "no-artifact"] {
        let (output, fetched, calls) = run(mode);
        assert!(output.status.success(), "{mode} is a first run: {output:?}");
        assert!(!fetched && !calls.contains("run download"), "{calls}");
        let log = String::from_utf8(output.stdout).unwrap();
        assert!(
            log.contains("::warning::") && log.contains("first run"),
            "{log}"
        );
    }

    let (output, fetched, calls) = run("no-run");
    assert!(output.status.success() && !fetched, "{output:?}");
    assert!(!calls.contains("run download"), "{calls}");

    for mode in ["list-fails", "api-fails", "download-fails", "no-metrics"] {
        let (output, _, _) = run(mode);
        assert!(!output.status.success(), "{mode} must fail the step");
    }
    let (output, _, _) = run("no-metrics");
    let log = String::from_utf8(output.stdout).unwrap();
    assert!(
        log.contains("::error::") && log.contains("metrics.json"),
        "{log}"
    );
}

// covers: R-0794
#[test]
fn bench_scripts_compare_benchmarks_with_the_last_run() {
    let dir = scratch("bench-scripts");
    let file = |name: &str, text: &str| {
        let path = dir.join(name);
        fs::write(&path, text).unwrap();
        path
    };
    let binary = file("binary", "12345678");
    let rss = file("rss.txt", "2048\n");
    let output = file(
        "output.txt",
        "running 1 test\n\
         test decode_row ... bench:       1,250 ns/iter (+/- 80)\n\
         a bench name with spaces  time:   [1.0 ns 2.0 ns 3.0 ns]\n\
         in ps  time:   [1.0 ps 2.0 ps 3.0 ps]\n\
         in us  time:   [1.0 us 3.0 us 4.0 us]\n\
         in micro  time:   [1.0 µs 5.0 µs 6.0 µs]\n\
         in ms  time:   [1.0 ms 7.0 ms 8.0 ms]\n\
         in s  time:   [1.0 s 9.0 s 10.0 s]\n",
    );
    let metrics = dir.join("metrics.json");
    let result = run_script("bench_metrics.py", &[&binary, &rss, &output, &metrics]);
    assert!(result.status.success(), "{result:?}");
    let written: serde_json::Value = serde_json::from_slice(&fs::read(&metrics).unwrap()).unwrap();
    assert_eq!(
        written,
        serde_json::json!({
            "morm-admin binary bytes": 8,
            "morm-admin peak RSS KiB": 2048,
            "bench decode_row ns": 1250.0,
            "bench a bench name with spaces ns": 2.0,
            "bench in ps ns": 0.002,
            "bench in us ns": 3_000.0,
            "bench in micro ns": 5_000.0,
            "bench in ms ns": 7_000_000.0,
            "bench in s ns": 9_000_000_000.0,
        })
    );

    let previous = file(
        "previous.json",
        r#"{"bench decode_row ns": 1000.0, "bench gone ns": 5.0}"#,
    );
    let result = run_script("bench_compare.py", &[&metrics, &previous]);
    assert!(result.status.success(), "{result:?}");
    let table = String::from_utf8(result.stdout).unwrap();
    for row in [
        "| bench decode_row ns | 1000.0 | 1250.0 | +25.0% |",
        "| bench gone ns | 5.0 | removed | n/a |",
        "| morm-admin peak RSS KiB | n/a | 2048 | n/a |",
    ] {
        assert!(table.contains(row), "{row} isn't in\n{table}");
    }

    let first_run = run_script("bench_compare.py", &[&metrics, &dir.join("missing.json")]);
    assert!(first_run.status.success(), "{first_run:?}");

    let unreadable = file("bad.txt", "test decode_row ... bench: fast\n");
    let result = run_script("bench_metrics.py", &[&binary, &rss, &unreadable, &metrics]);
    assert!(!result.status.success(), "a lost result must fail the run");
    let duplicate = file(
        "duplicate.txt",
        "test decode_row ... bench: 1 ns/iter (+/- 0)\n\
         decode_row  time:   [1.0 ns 2.0 ns 3.0 ns]\n",
    );
    let result = run_script("bench_metrics.py", &[&binary, &rss, &duplicate, &metrics]);
    assert!(!result.status.success(), "a lost result must fail the run");
    let stderr = String::from_utf8(result.stderr).unwrap();
    assert!(stderr.contains("share the name: decode_row"), "{stderr}");
    let bad_rss = file("bad-rss.txt", "Hello\n2048\n");
    let result = run_script("bench_metrics.py", &[&binary, &bad_rss, &output, &metrics]);
    assert!(!result.status.success(), "a bad RSS file must fail the run");
}

// The fixture is real output: Criterion 0.8.2's second run of a throwaway project,
// holding `change:` blocks, a wrapped name and a throughput bench.
// covers: R-0794
#[test]
fn bench_metrics_reads_real_criterion_output() {
    let dir = scratch("bench-criterion");
    let binary = dir.join("binary");
    let rss = dir.join("rss.txt");
    fs::write(&binary, "1234").unwrap();
    fs::write(&rss, "2048\n").unwrap();
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/criterion-0.8.2-second-run.txt");
    let metrics = dir.join("metrics.json");
    let result = run_script("bench_metrics.py", &[&binary, &rss, &fixture, &metrics]);
    assert!(result.status.success(), "{result:?}");
    let written: serde_json::Value = serde_json::from_slice(&fs::read(&metrics).unwrap()).unwrap();
    assert_eq!(
        written,
        serde_json::json!({
            "morm-admin binary bytes": 4,
            "morm-admin peak RSS KiB": 2048,
            "bench short ns": 52689.0,
            "bench a_group_of_benches/with_a_really_quite_long_name_that_wraps/1000 ns": 52784.0,
            "bench tp/bytes ns": 52816.0,
        })
    );
}

// covers: R-0794
#[test]
fn rss_is_read_from_its_own_file_and_not_from_program_output() {
    let bench = read(".github/workflows/bench.yml");
    let measure = step(&bench, "/usr/bin/time");
    assert!(
        !holds(&measure, "2>&1"),
        "program output mixes with the RSS"
    );
    assert!(holds(&measure, "-o bench-results/rss.txt"));
    assert!(holds(&measure, "morm-admin --version"));
    assert!(holds(
        &step(&bench, "bench_metrics.py"),
        "bench-results/rss.txt"
    ));
}

// covers: R-0794
#[test]
fn a_failure_on_the_left_of_a_pipe_fails_the_step() {
    let mut piped = 0;
    for path in workflow_files() {
        let text = fs::read_to_string(&path).unwrap();
        for step in steps(&text) {
            if holds(&step, " | ") {
                piped += 1;
                assert!(
                    has_line(&step, "shell: bash"),
                    "{}: without `shell: bash` there's no pipefail: {step:?}",
                    path.display()
                );
            }
        }
    }
    assert!(piped > 0, "found no pipes: the check is broken");
}

// covers: R-0795
#[test]
fn release_tests_publishes_and_builds_binaries_on_a_tag() {
    let release = read(".github/workflows/release.yml");
    // It runs step 10's tests too, so it has their setup (the owner's answer
    // to step 10's question 3).
    assert_commands(
        &release,
        "test",
        &[
            SPACE_LOCALE,
            MESSAGE_LOCALES,
            "cargo test --locked --workspace",
            "cargo test --locked -p morm-tests --features chrono --test types",
            // Step 29: morm-migrate's Postgres tests, behind their feature;
            // its reader test needs MONEY_LOCALE.
            MONEY_LOCALE,
            "cargo test --locked -p morm-migrate --features postgres-tests",
        ],
    );
    assert_commands(&release, "publish", &["cargo publish --locked --workspace"]);
    assert_commands(
        &release,
        "binaries",
        &[
            "cargo build --locked --release -p morm-admin",
            "tar -czf \"morm-admin-$GITHUB_REF_NAME-$TARGET.tar.gz\" -C target/release morm-admin",
        ],
    );
    assert_commands(
        &release,
        "github-release",
        &[
            "gh release create \"$GITHUB_REF_NAME\" --repo \"$GITHUB_REPOSITORY\" --verify-tag binaries/*",
        ],
    );
    let test = job(&release, "test");
    for line in [
        "pg: [15, 16, 17, 18]",
        "image: postgres:${{ matrix.pg }}",
        "MORM_TEST_PG_MAJOR: ${{ matrix.pg }}",
    ] {
        assert!(has_line(&test, line), "test lacks {line}");
    }
    assert_step_10_setup(&test, "test");
    assert!(has_line(
        &job(&release, "publish"),
        "needs: [verify, test, binaries]"
    ));
    assert!(has_line(&job(&release, "binaries"), "needs: test"));
}

// covers: R-0957
#[test]
fn release_runs_the_tag_check_with_full_history_before_publishing() {
    let release = read(".github/workflows/release.yml");
    assert_commands(
        &release,
        "verify",
        &["python3 .github/scripts/check_release_tag.py \"$GITHUB_REF_NAME\""],
    );
    let verify = job(&release, "verify");
    assert!(
        has_line(&verify, "fetch-depth: 0"),
        "the check needs all history"
    );
    assert!(
        !release.contains("continue-on-error"),
        "a failed check would count as passing"
    );

    let publish = job(&release, "publish");
    assert!(has_line(&publish, "needs: [verify, test, binaries]"));
    let github_release = job(&release, "github-release");
    assert!(has_line(&github_release, "needs: publish"));
    for lines in [&publish, &github_release] {
        for status_check in ["always()", "failure()", "cancelled()"] {
            assert!(
                !holds(lines, status_check),
                "{status_check} would run the job after a failed check"
            );
        }
    }
}

/// Runs the release check in `repo`, returning whether it passed and its stderr.
fn check_tag(repo: &Path, tag: &str) -> (bool, String) {
    let script = root().join(".github/scripts/check_release_tag.py");
    let output = Command::new("python3")
        .arg(script)
        .arg(tag)
        .current_dir(repo)
        .output()
        .expect("python3 should run");
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    (output.status.success(), stderr)
}

fn git(repo: &Path, args: &[&str]) {
    let config = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
    let output = Command::new("git")
        .args(config)
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(repo)
        .output()
        .expect("git should run");
    assert!(output.status.success(), "git {args:?}: {output:?}");
}

// covers: R-0957
#[test]
fn the_tag_check_refuses_anything_but_a_matching_tag_on_main() {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join("release-check");
    let _ = fs::remove_dir_all(&base);
    let repo = base.join("repo");
    fs::create_dir_all(&repo).unwrap();
    fs::write(
        repo.join("Cargo.toml"),
        "[workspace.package]\nversion = \"1.2.3\"\n",
    )
    .unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["add", "Cargo.toml"]);
    git(&repo, &["commit", "-q", "-m", "first"]);
    git(&repo, &["commit", "-q", "--allow-empty", "-m", "second"]);

    let (passed, stderr) = check_tag(&repo, "v1.2.3");
    assert!(!passed, "origin/main is missing, so the check can't pass");
    assert!(stderr.contains("missing"), "{stderr}");

    git(&repo, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let (passed, stderr) = check_tag(&repo, "v1.2.3");
    assert!(passed, "a matching tag on main must pass: {stderr}");

    git(&repo, &["checkout", "-q", "HEAD~1"]);
    let (passed, stderr) = check_tag(&repo, "v1.2.3");
    assert!(passed, "an older commit on main must pass: {stderr}");

    for tag in ["v1.2.4", "1.2.3", "v1.2.3-rc1"] {
        let (passed, stderr) = check_tag(&repo, tag);
        assert!(!passed, "{tag} doesn't match the version");
        assert!(stderr.contains("doesn't match"), "{stderr}");
    }

    git(&repo, &["checkout", "-q", "--detach", "main"]);
    git(&repo, &["commit", "-q", "--allow-empty", "-m", "off main"]);
    let (passed, stderr) = check_tag(&repo, "v1.2.3");
    assert!(!passed, "a commit off main must be refused");
    assert!(stderr.contains("isn't on main"), "{stderr}");

    git(&repo, &["checkout", "-q", "main"]);
    let url = format!("file://{}", repo.display());
    git(&base, &["clone", "-q", "--depth=1", &url, "shallow"]);
    let (passed, stderr) = check_tag(&base.join("shallow"), "v1.2.3");
    assert!(!passed, "a shallow checkout must be refused");
    assert!(stderr.contains("shallow"), "{stderr}");
}

// covers: R-0796
#[test]
fn the_ci_job_fails_unless_every_other_job_passed() {
    let ci = read(".github/workflows/ci.yml");
    let gate = job(&ci, "ci");
    assert!(
        has_line(&gate, "if: always()"),
        "a skipped required check counts as passing"
    );
    assert!(
        has_line(&gate, "RESULTS: ${{ join(needs.*.result, ' ') }}"),
        "the gate has to read the results of the jobs it needs"
    );
    assert_commands(
        &ci,
        "ci",
        &[
            "echo \"$RESULTS\"",
            "for result in $RESULTS; do",
            "[ \"$result\" = success ] || exit 1",
            "done",
        ],
    );
    let mut files = local_actions();
    files.push(root().join(".github/workflows/ci.yml"));
    for path in files {
        let text = fs::read_to_string(&path).unwrap();
        assert!(
            !text.contains("continue-on-error"),
            "{}: a job that's allowed to fail counts as passing",
            path.display()
        );
    }
    let needs = gate
        .iter()
        .find_map(|line| line.trim().strip_prefix("needs: "))
        .expect("no needs");
    let needs: Vec<&str> = needs.trim_matches(['[', ']']).split(", ").collect();
    for name in job_names(&ci) {
        assert!(
            name == "ci" || needs.contains(&name.as_str()),
            "ci doesn't wait for {name}"
        );
    }
}

// covers: R-0797
#[test]
fn the_full_matrix_runs_on_every_push_and_pr_on_standard_runners() {
    let ci = read(".github/workflows/ci.yml");
    assert_eq!(
        top_level_block(&ci, "on")
            .iter()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>(),
        ["on:", "push:", "pull_request:"],
        "no filter may narrow which pushes and PRs run"
    );
    assert!(has_line(&job(&ci, "integration"), "pg: [15, 16, 17, 18]"));
    for line in ci
        .lines()
        .filter(|line| line.trim_start().starts_with("runs-on:"))
    {
        let runner = line.trim().trim_start_matches("runs-on: ");
        assert!(
            runner.starts_with("ubuntu-"),
            "not a standard runner: {line}"
        );
    }
}

// covers: R-0957
#[test]
fn every_workflow_starts_with_read_only_permissions() {
    for path in workflow_files() {
        let text = fs::read_to_string(&path).unwrap();
        let mut block = top_level_block(&text, "permissions");
        block.retain(|line| !line.is_empty());
        assert_eq!(
            block,
            ["permissions:", "  contents: read"],
            "{}",
            path.display()
        );
    }
}

// covers: R-0957
#[test]
fn only_the_jobs_that_need_it_raise_permissions() {
    let mut jobs_seen = 0;
    for path in workflow_files() {
        let text = fs::read_to_string(&path).unwrap();
        let file = path.file_name().unwrap().to_str().unwrap();
        for name in job_names(&text) {
            jobs_seen += 1;
            let expected: &[&str] = match (file, name.as_str()) {
                ("bench.yml", "bench") => &["permissions:", "contents: read", "actions: read"],
                ("release.yml", "github-release") => &["permissions:", "contents: write"],
                _ => &[],
            };
            assert_eq!(
                job_permissions(&job(&text, &name)),
                expected,
                "{file}: {name}"
            );
        }
    }
    assert!(jobs_seen > 0, "found no jobs: the check is broken");
}

// covers: R-0957
#[test]
fn every_action_is_pinned_to_a_full_commit() {
    let mut files = workflow_files();
    files.extend(local_actions());
    let mut seen = 0;
    for path in files {
        for action in used_actions(&fs::read_to_string(&path).unwrap()) {
            seen += 1;
            assert!(
                action.starts_with("./") || pinned_to_a_commit(&action),
                "{}: {action}",
                path.display()
            );
        }
    }
    assert!(seen > 0, "found no actions: the check is broken");
}

// covers: R-0957
#[test]
fn no_workflow_uses_pull_request_target() {
    for path in workflow_files() {
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains("pull_request_target"), "{}", path.display());
    }
}

// covers: R-0957
#[test]
fn only_a_tag_runs_release_and_publishing_uses_the_protected_environment() {
    let release = read(".github/workflows/release.yml");
    assert_eq!(
        top_level_block(&release, "on")
            .iter()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>(),
        ["on:", "push:", "tags:", "- \"v*\""],
    );
    let publish = job(&release, "publish");
    assert!(has_line(&publish, "environment: crates-io"));
    assert!(has_line(
        &publish,
        "CARGO_REGISTRY_TOKEN: ${{ secrets.CARGO_REGISTRY_TOKEN }}"
    ));
    assert!(has_line(
        &publish,
        "if: github.repository == 'biggaloy/rust-morm'"
    ));
    let uses_token = |name: &String| holds(&job(&release, name), "secrets.");
    let with_secrets: Vec<String> = job_names(&release).into_iter().filter(uses_token).collect();
    assert_eq!(with_secrets, ["publish"]);
    for path in workflow_files()
        .iter()
        .filter(|path| !path.ends_with("release.yml"))
    {
        let text = fs::read_to_string(path).unwrap();
        assert!(!text.contains("secrets."), "{}", path.display());
        assert!(!text.contains("cargo publish"), "{}", path.display());
    }
}

// covers: R-0958
#[test]
fn security_md_gives_a_private_way_to_report() {
    let security = read("SECURITY.md");
    assert!(security.contains("don't report a vulnerability in a public issue"));
    assert!(
        security.contains("`biggodev@gmail.com`"),
        "no private address"
    );
    assert!(security.contains("private"));
}

/// The directories Dependabot's entry for `ecosystem` covers.
fn dependabot_directories<'a>(dependabot: &'a str, ecosystem: &str) -> Vec<&'a str> {
    let header = format!("  - package-ecosystem: {ecosystem}");
    let mut entry = dependabot.lines().skip_while(|line| *line != header);
    entry
        .next()
        .unwrap_or_else(|| panic!("no {ecosystem} entry"));
    entry
        .take_while(|line| !line.starts_with("  - "))
        .filter_map(|line| {
            let line = line.trim();
            line.strip_prefix("directory: ")
                .or_else(|| line.strip_prefix("- "))
        })
        .collect()
}

// covers: R-0958
#[test]
fn dependabot_covers_cargo_and_actions() {
    let dependabot = read(".github/dependabot.yml");
    let cargo = dependabot_directories(&dependabot, "cargo");
    assert!(cargo.contains(&"/"), "the workspace root isn't covered");
    let actions = dependabot_directories(&dependabot, "github-actions");
    assert!(actions.contains(&"/"), ".github/workflows isn't covered");
    for action in local_actions() {
        let dir = action.parent().unwrap().strip_prefix(root()).unwrap();
        let entry = format!("/{}", dir.display());
        assert!(
            actions.contains(&entry.as_str()),
            "dependabot misses {entry}"
        );
    }
}

// `exclude:` drops matrix entries, and `working-directory` or another shell can
// leave a command green without running it, so all three count as switching off.
// covers: R-0792, R-0793, R-0794, R-0795, R-0797
#[test]
fn nothing_switches_a_job_or_step_off() {
    const ALLOWED: &[(&str, &str)] = &[
        ("ci.yml", "if: always()"),
        // The pooler job's per-version steps, skipped when start_pgbouncer.sh
        // skipped that version (R-1238).
        (
            "ci.yml",
            "if: steps.pgbouncer.outputs.pgbouncer_1_19_1 != 'skipped'",
        ),
        (
            "ci.yml",
            "if: steps.pgbouncer.outputs.pgbouncer_1_20_1 != 'skipped'",
        ),
        (
            "ci.yml",
            "if: steps.pgbouncer.outputs.pgbouncer_1_22 != 'skipped'",
        ),
        (
            "ci.yml",
            "if: steps.pgbouncer.outputs.pgbouncer_1_26_1 != 'skipped'",
        ),
        (
            "release.yml",
            "if: github.repository == 'biggaloy/rust-morm'",
        ),
    ];
    const ALLOWED_SHELLS: &[&str] = &["shell: bash"];
    let mut files = workflow_files();
    files.extend(local_actions());
    for path in files {
        let file = path.file_name().unwrap().to_str().unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains("continue-on-error"), "{}", path.display());
        for line in text.lines() {
            let line = line.trim().trim_start_matches("- ");
            if line.starts_with('#') {
                continue;
            }
            if line.starts_with("if:") {
                assert!(ALLOWED.contains(&(file, line)), "{file}: {line}");
            }
            if line.contains("shell:") {
                assert!(ALLOWED_SHELLS.contains(&line), "{file}: {line}");
            }
            assert!(!line.contains("exclude:"), "{file}: {line}");
            assert!(!line.contains("working-directory"), "{file}: {line}");
        }
    }
}

// covers: R-0792, R-0793, R-0794, R-0795
#[test]
fn no_file_under_github_hides_a_failure() {
    for line in [
        "cargo test || true",
        "cargo test ||true",
        "cargo test || :",
        "cargo test || echo skipped",
        "cargo test || exit 0",
        "cargo test ||",
        "cargo test; true",
        "cargo test;true",
        "cargo test ; :",
        "cargo test; exit 0",
        "exit 0",
        "return 0",
        "true",
        "run: true",
        "- run: cargo test || true",
        "set +e",
        "set +o pipefail",
        "! cargo test",
        "sys.exit(0)",
    ] {
        assert!(hides_failure(line), "not refused: {line}");
    }
    for line in [
        "cargo test",
        "[ \"$result\" = success ] || exit 1",
        "if [ ! -d fuzz ]; then",
        "exit 1",
        "cargo bench | tee out.txt",
        "persist-credentials: false",
        "fail-fast: false",
        "merge-multiple: true",
    ] {
        assert!(!hides_failure(line), "refused: {line}");
    }

    let files = github_files();
    let count = |dir: &str| {
        files
            .iter()
            .filter(|p| p.starts_with(root().join(dir)))
            .count()
    };
    assert!(count(".github/workflows") > 0 && count(".github/scripts") > 0);
    for path in &files {
        let text = fs::read_to_string(path).unwrap();
        for line in text.lines() {
            assert!(
                line.trim_start().starts_with(['#', ';']) || !hides_failure(line),
                "{}: {line}",
                path.display()
            );
        }
    }
}
