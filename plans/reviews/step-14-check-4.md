# Step 14, focused check 4 (fix 3): PR #35 at `c9da537`

A focused check under "Review cap", on fix 3 only: `git diff c96e170 origin/step-14-statements` (12 files, +644 −75). I read on `origin/main` `plans/reviews/step-14-review-3.md`, INDEX Decisions "Step 14's review 3 choices" and "Step 14's focused fix 3", and `plans/briefs/step-14-fix-3.md`. On the PR I read its body's fix 3 section (choices 34 to 37), R-1277, T-0323, R-0629, R-0642, R-0696 and R-1304 (steps 10 to 12), and the changed R-0981, R-1270 and T-0311. I also read tokio-postgres 0.7.19's `connect.rs`, `connect_socket.rs`, `keepalive.rs` and `cancel_query.rs`, the driver this branch locks, to compare what its connect did. I didn't read or run `plans/models/`, and started no subagents.

## Summary

- **Blocks:** 1 (S14-25). It makes the library behave wrongly in a narrow case, and makes R-1277's "as the driver checks it" untrue. It loses no data.
  - **S14-25:** morm's own connect tries a host name's other addresses only when the socket fails to open. tokio-postgres's connect, used before fix 3, also moved to the next address when the login or the `target_session_attrs` check failed. Shown on Postgres 18.6: with `localhost` resolving to `::1` and then `127.0.0.1`, `c96e170` reaches the server on `127.0.0.1` and `c9da537` fails.
- **Nits:** 3 (S14-26 to S14-28), for `plans/backlog.md`.
- **Is PR #35 ready to merge?** No. Under "Review cap" (5), S14-25 goes to the owner: fix it now with a focused check, or queue it with a loud README notice. I recommend fixing it now. The fix is small, and the same function already loops over the addresses.
- **The rest of fix 3 is right:**
  - S14-22 and S14-23 (b) are built as decided, and their tests pass on 17.11 and 18.6 here and on 15 to 18 in CI.
  - S14-24 is fixed.
  - Choices 34 to 37 are sound.
  - `socket2` is justified.
  - Every checker is clean, CI is green on both runs, and the PR merges cleanly with origin/main.

## Checks run

- **Checkers on `c9da537`:**
  - `check_coverage.py --step 14 --code crates tests benches fuzz .github` and the plain form: 1314 requirements, 348 test obligations, 0 problems each.
  - `check_step_refs.py`: 228 pairs (113 read, 115 explained), 0 gaps.
  - `budget.py`: 60 steps, 0 over the cap. Step 14 is at 174,954 (97%) and step 41 at 173,796 (97%), as the PR body says.
  - `decisions_by_step.py`: 449 Decisions, 1186 bindings, 0 gaps, with its file unchanged.
- **CI on `c9da537`:** green on both runs, push 51892192009 and pull_request 51892196810, all 26 jobs each.
- **Merge:** `git merge-tree --write-tree origin/main origin/step-14-statements`, with main at `d9dbe36`, merges cleanly (tree `c5dcaf3`).
- **Throwaway servers**, in this worktree's scratch with sockets under `~/.claude/scratch/s14c4`:
  - Two Postgres 18.6 servers on the same port, 55440: A listening on `::1` only and B on `127.0.0.1` only. B has `ssl = on` with a throwaway self-signed certificate, and `log_connections` and `log_disconnections` on.
  - One Postgres 17.11 server (`/opt/pgsql-17`) on 55441, with the same logging.
  - Probes were added as untracked test files in this worktree, run, then deleted. None was committed.
- **Probes:**
  - **P1, `target_session_attrs` across a name's addresses (S14-25).** Server A has `default_transaction_read_only = on`. `Db::connect_to("postgres://postgres@localhost:55440/postgres?sslmode=disable&target_session_attrs=read-write")`:
    - `c96e170`: opens, on `127.0.0.1/32` with `transaction_read_only` off.
    - `c9da537`: `connecting failed: error communicating with the server: database does not allow writes`.
  - **P2, a login refused on a name's first address (S14-25).** Server A is read-write again, and its `pg_hba.conf` rejects `::1`. The same URL, with and without `target_session_attrs`:
    - `c96e170`: opens on `127.0.0.1` both times.
    - `c9da537`: fails both times, with `db error: FATAL: pg_hba.conf rejects connection for host "::1" ...`.
  - **P3, cancel requests on their own socket** (18.6, server B, `tls` feature on). A `SELECT pg_sleep(30)` dropped after 500 ms ends within 56 ms over TLS (`pg_stat_ssl` true), 3 ms over plain TCP and 5 ms over the Unix socket. The server logged `canceling statement due to user request` three times, so each one was a real cancel request. `db.close()` returned within 7 ms each time.
  - **P4, `target_session_attrs` messages** (18.6 over TLS):
    - `read-only` against a read-write server: `connecting failed: error communicating with the server: database is not read only`.
    - `read-write`: opens.
  - **P5, keepalives** (18.6 over TCP). `ss -tnoi` on an idle pool's sockets shows `timer:(keepalive,7.46sec,0)` 23 s after the last ack. That's the 20 s idle and 10 s interval of R-0696.
  - **Fix 3's tests** on 18.6 and 17.11 over TCP, all passing:
    - `under_a_role_connection_limit_each_epoch_tries_the_extra_once_then_opens_in_the_slot`.
    - `at_max_a_replacement_is_the_momentary_extra_while_the_budget_has_room_and_in_the_slot_once_it_is_full`.
    - `a_pool_started_while_an_extra_fills_the_budget_waits_for_it_then_opens_unmarked`.
    - On 17.11 also `requests_dropped_mid_statement_are_cancelled_and_never_put_the_pool_over_max` and `close_stops_checkouts_waits_for_holds_then_closes_every_connection`.

## morm's own connect against the driver's, item by item

| What the driver's connect did | Now | Same? |
|---|---|---|
| TCP host: resolve the name, then for each address open the socket, log in and check `target_session_attrs`, moving to the next address on any failure | resolves the name, moves to the next address only when the socket fails to open; the login and the check run once, on the first address that opens | **No: S14-25** |
| Unix socket: `<dir>/.s.PGSQL.<port>`, within `connect_timeout` | the same path and timeout | Yes |
| Several hosts, in order | `Connector::open`'s loop, unchanged by fix 3 | Yes |
| `hostaddr` | morm's config has no `hostaddr`, and morm never set it | Nothing to lose |
| `connect_timeout` per socket open, inside morm's overall `connect_timeout` | the same (`within`), and the same overall bound | Yes |
| `TCP_NODELAY`, keepalives (`with_time`, `with_interval`, `with_retries` under the same `cfg`s), TCP user timeout on Linux | set by `connect_tcp` from the same `Config`, with the same `cfg`s (P5) | Yes |
| `sslmode` and TLS: `make_tls_connect(host name)`, `connect_raw` with the hostname flag set | `Tls::connect_for(name)` for a TCP host, then `connect_raw`, which passes the same flag; a socket host gets `NoTls` with `SslMode::Disable`, as R-1277 says; `prefer` falls back inside `connect_raw` as before | Yes, with the `tls` feature on and off |
| `target_session_attrs`: `SHOW transaction_read_only`, refusing `on` for `read-write` and `off` for `read-only` with "database does not allow writes" and "database is not read only" | the same query and texts (P4); only the error kind changed (choice 37) | Yes, except across addresses (S14-25) |
| `application_name`, `options`, user, database, password | sent from the same `Config` by `connect_raw` | Yes |
| Cancel requests: a socket to the address the connection used, the same keepalives and user timeout, TLS with the host's name, `ssl_mode` from the token | a socket to the connection's `SocketAddr`, which also keeps an IPv6 scope id the driver dropped, with TLS by the host's name and the token's `ssl_mode` (P3). Through PgBouncer it goes to PgBouncer's address, as before | Yes; its keepalives are S14-27 |

## S14-22, S14-23 (b), S14-24

- **S14-22 is fixed.**
  - **How the close is seen.**
    - The driver's socket is `Tracked`, which hands the socket back to the connection's task when the driver drops it.
    - The task reads the socket to the server's end-of-file, bounded by `CLOSE_LIMIT`.
    - `Statement` holds only a `Weak` client, so dropping the client does end the driver's connection.
  - **The in-slot replacement** drops the client, then waits on the task for at most `wait_timeout` (`Manager::closed`), then opens. So the old process has left the server's process array when the new one is authorized. Fix 3's tests show this by the role limit's `(1, 5)` and by the log order with 400 and 800 temporary tables, here on 17.11 and 18.6.
  - **No connection is held over budget, and none is refused under a limit**, except after `wait_timeout`, which R-0981 now says.
  - **Choice 35 is sound.**
    - The 60 s cap matches the keepalives' and user timeout's give-up time.
    - A task still draining belongs to a dropped `Slot`, so `db.close()`'s `end_all` no longer reaches it. But nothing else waits on it, and it ends within 60 s or at runtime shutdown.
    - The one corner is S14-26.
  - **`db.close()` and a release.**
    - `release()` frees the slot synchronously in `close(..)`, then waits at most `LOST_WAIT` (1 s) for the task.
    - `Pool::close` waits on slots, not tasks. So `db.close()` still returns once the hold is back, as steps 11 and 12 say.
    - `hold.rs`'s changed close test still proves that. Timing the release from its start is when the slot is freed, and a `close` that didn't wait would return about 100 ms before it.
    - `cancel_and_close` keeps sending cancels until the task ends, which now also means until the server has closed the connection. That only makes R-0629's "until it has closed" more exact.
- **S14-23 (b) is fixed.**
  - **The wait is only for this case.** `fit_or_wait` returns `None` only when nothing is left, an extra is open, and without the extras there would be room.
  - **No wakeup is lost.** `fit_waiting` registers its `Notify` waiter (`enable`) before each look at the table. `give_extra` and `Share::drop` call `notify_waiters`.
  - **No deadlock.** A waiting pool has no `Share` yet, so it holds no extra and can't be waited on. An extra's open runs no user code (`open_slot` has no hook), so it can't start a pool that waits on itself.
  - **No starvation.** Each look is bounded by the deadline, and past it the pool is sized with the extras counted (choice 36).
  - **What the wait costs.** The waiting pool holds its first connection, which isn't in the table yet. But that was true before the wait too, since `first` is opened before `fit`; the wait only lengthens it, by at most one open or `wait_timeout`.
  - **The tests.** The unit case and `stale.rs`'s case prove the wait, the wake, the unmarked start and the fourth pool's warning instead of a refusal.
- **S14-24 is fixed.** `drop_database`'s comment and the PR body's round 2b bullet now say what Postgres gives (a count, `55006`) and whose sessions the drop ends. INDEX "Step 14's fix round 2b" on main already says so.

## Choices 34 to 37, and `socket2`

- **34 is sound.** tokio-postgres's `Socket` gives no access to its stream, and its connect drops the socket after `Terminate`. Opening the socket in morm is the only way to see the server's close.
- **35 is sound:** see S14-22 above, and S14-26 for the one corner.
- **36 is sound.** It bounds the start, and the step text's "never past its `wait_timeout`, then is sized as any other" says it.
- **37 is sound.** No requirement, `contracts.md` entry, README text or test names "error connecting to server". I grepped `plans/plan-approved/steps`, `contracts.md`, `README.md`, `crates` and `tests`. `Error::Connect`'s display still shows the cause. One wording oddity is S14-28.
- **`socket2` is justified.**
  - It's the crate tokio-postgres itself sets keepalives with, at the same version (0.6.5) and with the same `all` feature, which `with_retries` needs.
  - It was already built for every user, so `ALLOWED_DEPS`' new entry adds no code to the build.
  - Its keepalive `cfg`s cover macOS, which `release.yml` builds `morm-admin` for.
  - The new `Sock::Unix` is no new limit on Windows, since the old `config.host_path` call was already Unix-only.

## Findings

### S14-25 · blocks · R-1277 ("`target_session_attrs` is checked on each as the driver checks it"), T-0323, R-0642 · `crates/morm/src/connect.rs` (`open_host`, `open_socket`)

**What's wrong.** `open_socket` loops over the addresses a TCP host's name resolves to, but only until a socket opens. `open_host` then logs in and checks `target_session_attrs` on that one socket, and any failure fails the host. tokio-postgres's `connect_host` ran `connect_once` for each address, and that is the socket, the login and the `SHOW transaction_read_only` check together. So it moved to the next address when the login or the check failed. Fix 3 lost that.

**Evidence.**

- P1: `localhost` resolves to `::1`, then `127.0.0.1`. The server on `::1` is read-only and the one on `127.0.0.1` read-write. With `target_session_attrs = "read-write"`, `c96e170` opens on `127.0.0.1` and `c9da537` fails with "database does not allow writes".
- P2: a server whose `pg_hba.conf` rejects `::1`. `c96e170` opens on `127.0.0.1`, and `c9da537` fails with the `FATAL` from `::1`, with or without `target_session_attrs`.

**Effect.**

- **Behaves wrongly:** a pool that opened before fix 3 now fails to start, or fails a later open. This happens when a host's name resolves to several addresses and the first that accepts TCP refuses the login, or doesn't meet `target_session_attrs`. Examples:
  - `localhost` where `::1` is rejected by `pg_hba.conf`, or is another server or a port forward.
  - A DNS name that lists both a primary and a standby. R-0642's "replacements find the new primary" then can't find a primary that is the name's second address.
- **Misleads:** R-1277's "as the driver checks it" is no longer true.
- No data is lost.
- **Not caught by the tests.** CI's host lists name each server by a socket path or an IP address, so no test covers a name with several addresses.

**For the record:** libpq doesn't move to a name's next address after a `target_session_attrs` mismatch or a `pg_hba` refusal. psql 18 fails on P1 and P2 too. So restoring the driver's behaviour keeps morm's own rule, and changing it would need the step text, and the owner, to say so.

**Recommended fix.**

- Run the socket, the login and `check_session_attrs` per address, moving to the next address on any error, as `connect_host` did. For example, `open_socket` yields one address at a time, and `open_host` loops over the addresses.
- Keep `connect_timeout` bounding the whole host, as now.
- Add an integration test that needs no DNS change. The test binds a listener on `[::1]:P` that accepts and closes at once, so the login fails. It also binds a TCP forwarder on `127.0.0.1:P` to the test server. Then `host = "localhost"`, `port = P` must open, and must report the real server.
- A second case: the forwarder on `[::1]:P` goes to a read-only session, which a role with `default_transaction_read_only = on` gives. With `target_session_attrs = "read-write"`, the open must reach `127.0.0.1`.
- No step text needs to change if the code goes back to what R-1277 says.

### S14-26 · nit · R-0981 ("at most the pool's `wait_timeout`, past which it opens anyway") · `crates/morm/src/connect.rs` (`CLOSE_LIMIT`)

The task stops reading after `CLOSE_LIMIT`, 60 s, so `Manager::closed` returns then, whatever `wait_timeout` is. With a `wait_timeout` over 60 s and a server that takes longer than 60 s to close, the in-slot open comes at 60 s, not at `wait_timeout`. Only a server that hasn't closed a socket for a minute after `Terminate` gets here, and the behaviour is fine there. The records (choice 35 in the PR body) could say the wait is the shorter of the two.

### S14-27 · nit · R-0696 · `crates/morm/src/connect.rs` (`Connector::cancel`)

A cancel request's socket is opened with `tokio_postgres::Config::new()`'s settings: keepalives after 2 h and no TCP user timeout. The driver used the connection's own (20 s, 10 s, 4 probes, 60 s). The whole request is bounded by `connect_timeout`, so this changes nothing a user sees, and R-0696 is about connections, not cancel requests. Passing the connection's config, or a `Config` built with `driver_config`'s TCP settings, would make it exact.

### S14-28 · nit · choice 37 · `crates/morm/src/connect.rs` (`check_session_attrs`)

A `target_session_attrs` refusal now reads "connecting failed: error communicating with the server: database does not allow writes" (P4). Before, it read "... error connecting to server: ...". No text names either, and the cause is kept, but "communicating" fits this refusal less well. That comes from choice 37's single error kind, and the PR body could say so.

## What I couldn't run

- Postgres 15 and 16 locally. Fix 3's tests there rest on CI's green runs.
- PgBouncer locally. A cancel request through PgBouncer goes to the connection's `SocketAddr`, which is PgBouncer's, as the driver's did (by reading the code). The pooler jobs don't run `pool.rs`'s cancel tests, before fix 3 or now. The pooler jobs that ran fix 3's connect path through 1.19.1, 1.20.1, 1.22 and 1.26.1 are green.
- macOS. `release.yml` builds `morm-admin` there, and only on a release. I compared the `cfg`s with socket2 0.6.5's source instead.
- S14-25 with a real DNS name listing two servers. P1 and P2 use `localhost`, which resolves the same way.
