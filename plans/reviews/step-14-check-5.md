# Step 14, focused check 5 (fix 4): PR #35 at `af9b155`

A focused check under "Review cap", on fix 4 only: `git diff c9da537 origin/step-14-statements` (3 files, +547 −118: `connect.rs`, `error.rs`, `pool.rs`). I read on `origin/main` `plans/reviews/step-14-check-4.md`, INDEX Decisions "Step 14's focused check 4 choice" and "Step 14's focused fix 4", and `plans/briefs/step-14-fix-4.md`. On the PR I read its body's fix round 4 section (choices 38 and 39), R-1277 (step 10), R-0642 and R-0653 (step 11) and R-0981 (step 14). I compared the connect path with tokio-postgres 0.7.19's `connect.rs` (`connect_host`, `connect_once`), the driver this branch locks. I didn't read or run `plans/models/`, and started no subagents.

## Summary

- **Blocks:** none.
- **Nits:** 3 (S14-29 to S14-31), for `plans/backlog.md`. S14-29 carries an owner question for the hardening pass.
- **Is PR #35 ready to merge?** Yes.
- **S14-25 is fixed as the owner decided.**
  - Each address gets the socket, the login and the `target_session_attrs` check, and the next is tried when any of them fails, as `connect_host` and `connect_once` do.
  - `connect_timeout` bounds the whole host, as before fix 3.
  - Check 4's P1 and P2 now open on `127.0.0.1` on Postgres 18.6, with TLS and without.
  - The new tests fail on `c9da537` and pass on `af9b155`. They skip only where they say.
- **Choice 38 keeps everything the driver kept.**
  - The last address's error is returned as it is whenever the driver's would carry a SQLSTATE or the no-TLS text. So the pool's "too many clients" retry, the R-1277 notice and the old-PgBouncer `Error::Config` fire in every case where they fired before fix 3.
  - The list is new text where the driver gave only the last address's error. It is accurate and names each address. No requirement, README line or test matches the text it replaces.
  - One corner goes beyond the driver: S14-29.
- **Choice 39 and S14-28:** the refusal, a socket that doesn't open and a name that doesn't resolve read "connecting failed: error connecting to server: ...", as before fix 3, with the driver error kept inside. One morm-found failure is still unmarked: S14-30.
- **S14-26 and S14-27** are fixed as asked.
- Every checker is clean, CI is green on both runs, and the PR merges cleanly with origin/main.

## Checks run

- **Checkers on `af9b155`:**
  - `check_coverage.py --step 14 --code crates tests benches fuzz .github` and the plain form: 1314 requirements, 348 test obligations, 0 problems each.
  - `check_step_refs.py`: 228 pairs (113 read, 115 explained), 0 gaps.
  - `budget.py`: 60 steps, 0 over the cap. Step 14 is at 174,954 (97%) and step 41 at 173,796 (97%), as the PR body says.
  - `decisions_by_step.py`: 449 Decisions, 1186 bindings, 0 gaps, with its file unchanged.
- **CI on `af9b155`:** green on both runs, push 51899713713 and pull_request 51899717572, all 26 jobs each. The unit job ran the four new tests with the default features and with `--no-default-features` (log of job 160460086989).
- **Merge:** `git merge-tree --write-tree origin/main origin/step-14-statements`, with main at `6e97f2f`, merges cleanly (tree `6d0d410`).
- **Throwaway servers**, data in this worktree's scratch, sockets under `~/.claude/scratch/s14c5`:
  - A: Postgres 18.6 on `[::1]:55450` only, no TLS.
  - B: Postgres 18.6 on `127.0.0.1:55450` only, `ssl = on` with a throwaway self-signed certificate.
  - C: Postgres 17.11 (`/opt/pgsql-17`) on `localhost:55451`, both addresses, `ssl = on`.
  - D: Postgres 17.11 on `[::1]:55452` only, no TLS, nothing on `127.0.0.1:55452`.
  - All with `log_connections` on. Here `localhost` resolves to `::1`, then `127.0.0.1`.
  - Probes were an untracked test file in this worktree (`Db::connect_to` with a URL), run, then deleted. None was committed.

## Probes

| # | Setup | URL options | Result on `af9b155` |
|---|---|---|---|
| P1 | A read-only (`default_transaction_read_only`), B read-write | `target_session_attrs=read-write`, `sslmode=disable`; and `prefer` with `tls` | opens on `127.0.0.1`, read-write; TLS on the second (`pg_stat_ssl` true) |
| P1 | the same | `read-only`; `any` | opens on `::1` |
| P1 | A and B read-only | `read-write`, with and without `tls` | `connecting failed: error connecting to server: each address localhost:55450 resolves to failed: [::1]:55450: database does not allow writes; 127.0.0.1:55450: database does not allow writes` |
| P2 | A's `pg_hba.conf` rejects `::1` | no attrs; `read-write`; `prefer` with `tls` | opens on `127.0.0.1` each time |
| P2 | A rejects, B's role `lim` has `CONNECTION LIMIT 0` | user `lim` | `db error: FATAL: too many connections for role "lim"`, SQLSTATE `53300` kept, after 4.7 s: the pool's retry ran (R-0653) |
| P3 | C, role `lim` limited on both addresses | user `lim` | `53300` kept, retried for 4.7 s |
| P3 | D, `lim` limited, nothing on `127.0.0.1` | user `lim` | after 6 ms: `each address localhost:55452 resolves to failed: [::1]:55452: db error: FATAL: too many connections for role "lim"; 127.0.0.1:55452: Connection refused (os error 111)`, no SQLSTATE, no retry (S14-29) |
| P3 | D, `tls`, `sslmode=require` | by `localhost` | `each address ... failed: [::1]:55452: error performing TLS handshake: server does not support TLS; 127.0.0.1:55452: Connection refused`, without the R-1277 notice (S14-29) |
| P3 | D, `tls`, `sslmode=require` | by `ip6-localhost` (one address) | the R-1277 message naming the host and the README notice, as before |
| P3 | nothing on 55459 | | `each address localhost:55459 resolves to failed: [::1]:55459: Connection refused (os error 111); 127.0.0.1:55459: Connection refused (os error 111)` |
| P3 | C, `tls`, `require` and `read-write` | | opens on `::1` with TLS |
| P3 | C, `tls`, `read-only` | | each address `database is not read only` |
| P3 | C by `127.0.0.1`, `read-only` (one address) | | `connecting failed: error connecting to server: database is not read only` |
| P4 | A read-only, B read-write, `read-write` | a `pg_sleep(30)` dropped after 500 ms, with and without `tls` | the connection is on `127.0.0.1`; B logged `canceling statement due to user request` twice, A none; `db.close()` took 6 and 13 ms. The cancel goes to the address the connection used |
| P5 | host `nonexistent.invalid` | | `connecting failed: error connecting to server: failed to lookup address information: Name or service not known` |

- **Suites, over TCP:**
  - On 18.6 and on 17.11, each on a throwaway server from the test harness, all pass:
    - `config.rs` with `tls` (21 tests) and without it (19);
    - `pool.rs` (22);
    - `stale.rs` (24).
  - `morm`'s lib tests with `tls` (179) and with `--no-default-features` (153) pass.
- **Fix 4's tests against `c9da537`:** I put `c9da537`'s `connect.rs`, `error.rs` and `pool.rs` back in this worktree with fix 4's three connect tests added, and ran them. All three fail:
  - `a_name_s_next_address_is_tried_when_the_login_or_the_check_fails` fails to open.
  - `when_every_address_fails_the_error_says_what_each_failed_with` gets "error communicating with the server: database does not allow writes" from the first address only.
  - `a_session_attrs_refusal_and_a_closed_port_read_as_connect_errors` gets "error communicating with the server".
  - The files were restored with `git checkout` afterwards.

## S14-25: per address, as the driver did

| What the driver's `connect_host` and `connect_once` do | `af9b155` | Same? |
|---|---|---|
| Resolve the name with `lookup_host`, a failure being its connect error | `addresses`, the failure through `connect_error`, so it reads "error connecting to server: ..." | Yes |
| For each address: the socket with `connect_timeout`, keepalives and user timeout | `open_at`: `connect_tcp` with the same config | Yes |
| Then TLS by the host's name and the login (`connect_raw`) | the same, in `open_at` | Yes |
| Then `SHOW transaction_read_only`, refusing per `target_session_attrs` | `check_session_attrs`, in `open_at` | Yes |
| Any failure of those three moves to the next address | `failed.push`, next address | Yes (P1, P2) |
| After the last address, its error | choice 38: its error when it came from the server or is the no-TLS one, else the list | See below |
| A Unix socket: one path | one `PeerAddr::Unix` | Yes |
| No bound on the whole host; each socket open bounded | the whole host bounded by `connect_timeout`, each socket by the same, as `c96e170` did around the driver's connect | Yes, as before fix 3 |
| The cancel's socket config is the address that opened | `Peer` built per address in `open_at` | Yes (P4) |

- **What morm adds after the login stays as before fix 3:**
  - A server below 15 is `Ok(Err(ServerTooOld))` from `open_at` and fails the host at once, as when the driver returned that address's connection.
  - The `search_path` `set_config` now runs inside the per-address loop, so a failure there moves to the next address, where it failed the host before. Both servers would refuse it alike, so it changes no result.
- **The tests prove it.**
  - Three cases open on the second address, each checked by the `SocketAddr` it reached: a refused login (`28000`), `read-write` against a read-only first, `read-only` against a read-write first.
  - The all-fail case checks the list's exact text, and that a last `53300` still reads as too many clients to the pool.
  - The fake servers speak enough of the protocol for `connect_raw` and the simple-query `SHOW`. The real-server probes above agree with them.
- **The skips.** `localhost_pair` returns `None`, printing why, only when `[::1]` can't be bound or `localhost` doesn't resolve to both `::1` and `127.0.0.1`, as its comment and the PR body say. A port taken on `127.0.0.1` is retried 20 times, then panics, which is not a skip. They ran here: no "skipped" line with `--nocapture`, with and without `tls`. On CI they pass, but a passing test's output is captured, so the log can't show whether they skipped there (S14-31).

## Choice 38: the error when several addresses fail

- **The driver:** `connect_host` keeps only `last_err` and returns it, whatever it is. `connect` then keeps the last host's error the same way.
- **morm:**
  - With one address, its error.
  - With several, the last one's as it is when it's a server error (`as_db_error`) or the no-TLS one.
  - Otherwise, one marked error listing each address with its failure, as `Error::Connect` would show it alone.
- **Is "too many clients" always kept?** Whenever the driver kept it, yes: the driver kept a `53300` only when it was the last address's error, and morm then returns that same error (P2, P3, and the unit test). It isn't kept when an earlier address said `53300` and the last failed another way, such as `Connection refused` (P3 on D). The driver didn't keep it there either, nor did `c96e170`. So no retry that ran before fix 3 is lost. The corner where neither retries is S14-29.
- **The same holds for the other two readers of the error:**
  - `no_tls_offered` in `open_host`, for R-1277's message naming the README notice.
  - `old_pgbouncer`, for the `Error::Config` about PgBouncer refusing `options`.
- **Is any text the error must match broken?**
  - I grepped the step files, `contracts.md`, both READMEs, `crates` and `tests` for "connecting failed", "error connecting to server", "error communicating", "each address", "resolves to" and "too many clients".
  - No requirement or README line gives the multi-address text. R-1277 asks that the no-TLS refusal name the host, say so and name the notice, which still holds when the only or last address is the one without TLS (P3 by `ip6-localhost`).
  - R-0653 and R-0981 read the SQLSTATE, not the text.
  - `config.rs`'s `verify-full` case on `localhost`, which failed on `3d4d35f`, matches each address's "error performing TLS handshake", and passes on `af9b155`.
- **Does it mislead a user?**
  - No. Each listed failure is the one that address gave, by its `SocketAddr`, in the order tried.
  - "each address localhost:55450 resolves to failed" is true.
  - Where only the last error is shown, it is the same one the driver showed, and it is what made the open fail.
  - One loss against the driver: the list's cause is an `io::Error` of kind `Other`, so code that downcast the cause to read `ErrorKind::ConnectionRefused` now sees `Other` when every address was refused. No morm code reads that kind, and no doc offers it, so this is a note, not a finding.
- **Should it be exactly the driver's behaviour?** I don't think so. The owner's decision was per address as the driver did, and the brief asked for the error to say what each failed with. Choice 38 does both and changes nothing the driver's error was read for. Returning only the last error would lose the earlier addresses' causes, which check 4's P1 and P2 show users need, to no gain. So no finding.

## Choice 39 and S14-28

- **Before fix 3** the driver's connect kind read "error connecting to server: <cause>". `connect_error` wraps the cause in `Connecting`, and `Error::Connect`'s display then writes that text, then the cause.
- **On `af9b155` it does so for:**
  - a `target_session_attrs` refusal (P1, P3, the unit test);
  - a socket that doesn't open (P3; the unit test's closed port);
  - a name that doesn't resolve (P5);
  - the list.
- **What else reads as before:**
  - TLS failures keep the driver's own "error performing TLS handshake: ...".
  - Server errors keep "db error: ...".
  - The `connect_timeout` and no-TLS messages are `driver_error`s, unchanged since before fix 3.
- **The driver error inside** still displays as its I/O kind, as choice 39 says. `std::error::Error::source` on `Error::Connect` gives it, so the cause chain is unchanged.
- **`Connecting`'s `Display` and `source`** pass through to the wrapped `io::Error`. The `ErrorKind` is copied to the outer one, so a caller reading `kind()` sees the original.

## S14-26 and S14-27

- **S14-26 is fixed.**
  - `Pool::build`, the only place morm builds a `Connector` (morm-migrate has its own), calls `waiting_up_to(wait_timeout)`. Each connection's task then drains for `max(wait_timeout, 60 s)`.
  - `Manager::closed` still waits at most `wait_timeout`. So a replacement opens once the server closes or at `wait_timeout`, also past 60 s, as R-0981 says.
  - The 60 s floor keeps choice 35's bound on a task whose server never closes. The PR body corrects choice 35 in place, as "Review process" (2) asks.
  - The unit test checks both sides of the `max`.
- **S14-27 is fixed.**
  - `tcp_settings` is now the one place the keepalives and user timeout are set, for `driver_config` and for the cancel request's `Config`.
  - The unit test checks the cancel config's five values.
  - `connect_tcp` applies them as it does for a connection.
  - P4 shows the cancel still reaches the server, on the second address, over TLS and plain TCP.

## Findings

### S14-29 · nit · R-0653, R-1277, choice 38 · `crates/morm/src/connect.rs` (`each_failed`)

**What's wrong.** A server's answer on an address before the last drives nothing when the last address fails another way. Three readers miss it:

- the pool's retry on too many clients;
- R-1277's no-TLS message with the README notice;
- the old-PgBouncer `Error::Config`.

**Evidence.** P3 on D:

- `localhost`, a role at its connection limit on `::1` and nothing on `127.0.0.1`. The open fails after 6 ms with the list, which says "too many connections for role", and the pool didn't retry.
- With `sslmode=require` and no TLS on `::1`, the list says "server does not support TLS" but doesn't name the README notice. By `ip6-localhost` it does.

**Effect.**

- **Not a regression.** It is exactly what the driver's connect, and so `c96e170`, did. Each of them returned only `Connection refused` there, which said less.
- **It does read oddly in one case.** The list says "too many connections" for an open that R-0653 says is retried, and it wasn't.
- No data is lost.

**Owner question, for the hardening pass.**

- **(a)** Keep it as the driver did. Nothing changes.
- **(b)** When the last error isn't a server's, return the last earlier address's `53300` or no-TLS error instead of the list, so the retry and the notice fire. This hides the later addresses' causes, as the driver hid the earlier ones.
- **(c)** Keep the list, add R-1277's notice to it when any address said no TLS, and retry the open when any address said `53300`. This needs `too_many_clients` to read a mark on the list, not only `code()`.

**Recommendation:** (c) when the queue runs. It keeps every cause and fires both rules. (a) is fine until then, since it matches what the owner chose.

### S14-30 · nit · choice 39, S14-28 · `crates/morm/src/connect.rs` (`open_at`, `tls.connect_for`)

**What's wrong.** A TCP host name rustls can't take as a server name fails in `Tls::connect_for`, with `invalid dns name`. That failure goes through `io_error`, so it reads "connecting failed: error communicating with the server: invalid dns name".

**Before fix 3:** the driver's `make_tls_connect` failure was its TLS kind, "error performing TLS handshake: invalid dns name".

**Effect.** Choice 39 says morm marks the failures it finds itself while connecting, and this one isn't marked. Since rustls-pki-types 1.16 accepts underscores, only a malformed name, such as one with an empty label, gets here, and such a name rarely resolves.

**Fix:** `connect_error` instead of `io_error` there, or a TLS-kind display. Either way, a line in the PR body.

### S14-31 · nit · T-0323, R-1277 · `crates/morm/src/connect.rs` (`localhost_pair`)

**What's wrong.** The four tests' skip is an `eprintln!` and an early `return`, so a skipped test passes. Cargo captures a passing test's output, so CI's log can't show whether S14-25's tests ran on the runners or skipped.

**Effect.** They did run here. GitHub's `ubuntu-24.04` image normally lists `::1 localhost`, so they most likely run in CI too, but nothing shows it.

**Fix:** a CI-only variable, set in `ci.yml`'s unit job, that turns the skip into a failure. Or the unit job runs these four with `--nocapture` and greps for "skipped".

## What I couldn't run

- Postgres 15 and 16 locally. Fix 4's tests are unit tests with fake servers and pass in CI's unit job. The integration jobs on 15 to 18 are green.
- PgBouncer locally. Fix 4 changes, for PgBouncer:
  - the per-address loop, which a PgBouncer by IP or socket, as in CI, doesn't use;
  - the cancel socket's keepalives;
  - which error `old_pgbouncer` reads with several addresses (S14-29).

  CI's pooler jobs through 1.19.1, 1.20.1, 1.22 and 1.26.1 on 15 to 18 are green on `af9b155`.
- A real DNS name with two servers. `localhost` gives the same two-address lookup.
- `verify-full` against a CA-signed certificate locally. My self-signed certificate is refused by webpki as `CaUsedAsEndEntity`, on every address alike. CI's `config.rs` `verify-full` case passes.
- A first address that drops SYNs, to see `connect_timeout` end the host before the second address. From the code, the whole host is in one `timeout(connect_timeout)`, as `c96e170` put the driver's connect, so the second address isn't reached, as before fix 3.

## Cleanup

- All four servers are stopped.
- The probe test file is deleted, and the PR branch's files are unchanged in this worktree.
- Scratch is deleted: data, logs, the build's `CARGO_TARGET_DIR` and `~/.claude/scratch/s14c5`.
- No local branch is left but the one this file was committed from.
