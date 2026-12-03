# Step 55's stale-session model, after the thirty-eighth review's fix

Started from `plans/models/step-55/` on `main` (the thirty-seventh review's fix, PR #3 `96cffad`), copied to `plans/wip/step-55/`. FP1 states spare (ii)'s tail: once every transaction the condition counts has ended on a server, each connection opened there while one ran and still open counts as changed once more, at its next read, at most `max + 1` per server and end, and in the crossing on a quiet server that's the whole cost. The model already counted those reads ("(h) spare (ii) replacements and closes after it ended", `xolder_now` false at the read) but checked no bound on them.

What changed:

- `xid.rs`: `XState::sp2a` records each spare (ii) after its transaction ended, with its pool, server, the connection's open time and the end it follows, `xlast_end`: the latest end on that server, at or before the read, of a transaction the condition counts now (its xid at or before `xlim`, the write's xid or, since FO1, the last xid seen there with the version's 32 bits). `xlim` is `xolder_now`'s limit, factored out; it only rises, so every transaction that held the connection's open is among them. `XState::olds` lists the records that can hold H0 back. `xsp2` records a spare (ii) for `byn_class` and `calls::end_read`, which now pass the connection's open time.
- `world.rs`, `end_checks`: "(p) spare (ii) after it ended of a connection opened after that end" (each such connection must have been open at that end), "I4 (p) spare (ii) after it ended past max + 1 per server and end", the counters "(p) spare (ii) after it ended: ends with any, per server" and "(p) spare (ii) after it ended, most per server and end (max)", and the older wording's check "lit FP1 spare (ii) counted after its transaction ended". `fo_alias` takes a third script, 9.
- `main.rs`: "(p) the alias held, quiet", the review's probe P1: as "(o) the alias held" with no xid burnt at 0.35 s, so the alias's holder L is the first at or after it to end, at 0.55 s.
- `machine.rs`: break 131 (`brk131`), a replacement of a connection a spare (ii) made count as changed keeping the old connection's read at open on the same server, so connections opened after the end count too. `breaks.py` runs it on four settings.
- `fp.sh` prints the spares' counts and this round's counters and checks for the xid settings; `cmpfp.py` compares outputs with the last round's, `-q` setting aside this round's own lines, the new script's block and break 131's runs.

Results: no check fails at fault 0 in the 112 settings over 256, 2,048 and 20,000 sequences, apart from older wordings'; "lit FP1" fails wherever spare (ii) has a tail. `cmpfp.py -q` against the last round's outputs (`results/cmpfp.txt`): every file the same line for line outside this round's own lines; the switches (`faults256.txt`, `faults2048.txt`) byte for byte. The tail (`results/fp20000.txt`): at most 4 per server and end in the random settings (`max` 4), 1 in the scripts (`max` 1); no connection opened after its end counted. "(p) the alias held, quiet": 0 crossing replacements while the transaction ran, 256 after it ended over 256 sequences. Break 131 fails "(p) spare (ii) after it ended of a connection opened after that end" in 256, 256, 196 and 94 of 256 on its four settings.

# Step 55's stale-session model, after the thirty-fourth review's fix

Started from `plans/models/step-55/` on `main` (the thirty-third review's fix, PR #3 `7743813`), copied to `plans/wip/step-55/`. FL2 changes what the model counts: row B2's `XX000` runs the old-connection test (`on_error`, `old`), so a connection that spare (i), (ii) or (iii) makes count as changed, or a write did, is discarded there; `session` classed rows A2 to A4, B3 and B4's discards into `xs.sp1`, `sp2`, `sp3` or `byn_t`, but B2's went only to `byn_repl`. Now `byn_class` does it for both, and B2's are counted apart. FL1 and FL3 are wording: the model's horizon is already the snapshot's lowest running xid, the next xid with none running, and `fk1_removal` already burns its xid at 0.07 s with `xs.force` 1 ms on both servers.

Results: no check fails at fault 0 in the 109 settings over 256, 2,048 and 20,000 sequences, apart from older wordings'. Switches and breaks: the same counts, `faults256.txt`, `faults2048.txt` and `breaks.txt` byte for byte. B2's discards per 256 sequences: by a write 152 to 561 in six settings; spare (i) 68 and (ii) 90 at "(h) several, one server, wraparound and long transactions"; spare (iii) 368 at "(k) several, one server, no comment, removals" (625, 807 and 2,736 over 2,048). `FL2_OFF=1` gives the last round's output line for line but the new counters.

# Step 55's stale-session model, after the thirty-first review's fix

Started from `plans/models/step-55/` on `main` (the thirtieth review's fix, PR #3 `77c3d50`), copied to `plans/wip/step-55/`. FI1 changes what the model checks: "I4 span" allowed `4 × max + 4` stale-driven opens in a span of `W` plus `2 × max` per move of the pool's last-read `<n>`, but a move lets one more epoch start, of up to `max + 2` opens, and one more *replace* action through a closed window, of up to `max`, so `2 × max + 2` per move. FI2 and FI3 are wording and a record; nothing the model checks changes for them.

What changed:

- `model/world.rs`, `end_checks`: "I4 span" allows `2 × max + 2` per move; "lit FI1 I4 span opens, 2 × max per move" is the thirtieth round's term, as an older wording's check; the counter "FI1 most opens past 4 × max + 4 per move in a span, thousandths (max)".
- `model/world.rs`, `fi1_driver`: the review's trace, scripted, when `Cfg::fi1` is set. `max` 1, a budget of two, a role limit of one, `W` = 1 s; a call at 0.1 s opens the one connection; at 0.5 s, and after a move of `<n>` (`bump`, no swap) at each 0.1 s step from 0.6 s to 1.1 s, the stored text holds `_morm_retired_x` and a call fails on it, and a call 60 ms later replaces the connection at checkout. `Sim::fi1_arm`: the next open that succeeds, the slot's after the `53300` beside, changes the stored text to a good label before the run on it, so that run confirms (`machine.rs`, `open_try`).
- `model/core.rs`: `Cfg::fi1`, `Cfg::read_hi` (the longest read of `<n>`, 200 ms, the same draw as before, 2 ms in the trace so each step's calls end before the next), `Sim::fi1_arm`.
- `model/main.rs`: three settings straight to Postgres, "max 1, role limit 1, moves and stored text" and "role limit, moves and stored text" (statement `ST`, world events at 30%, migrations, lowerings and stored-text toggles 1 : 1 : 2) and "FI1 the review's trace"; 89 settings, 50 straight and 39 behind PgBouncer.
- `model/fi.sh <binary> [count] [seed0]` prints FI1's lines (`results/fi.txt`); `model/cmp.py` also sets aside FI1's lines and the three settings.

Results:

- **The review's trace,** seed 0: 7 epochs, 7 actions, 7 `53300`, 6 moves, 21 stale-driven opens in a span of `W`, 14 replacements of which 7 an epoch's. "lit FI1" fails ("21 opens, 6 moves", past 20), "I4 span" passes (32). "lit FI1" fails in 224 of 256 seeds, 1,783 of 2,048 and 17,345 of 20,000, and in no other setting; in the rest the random run and open times push one step's checkout replacement past the next step's start, its open takes the stored-text change, and that step's call meets a good label, so the span holds 18. The most opens past `4 × max + 4` per move: 2.166.
- **The random settings** don't reach the older term: the most opens past `4 × max + 4` per move are 1.5 at "max 1, role limit 1, moves and stored text" (19 in a span) and 3.25 at "role limit, moves and stored text" (40, `max` 4), against `2 × max` = 2 and 8 (`results/fi.txt`).
- **No fault, 89 settings,** over 256, 2,048 and 20,000 sequences: no check fails apart from the older wordings'. `cmp.py` against `77c3d50`'s outputs: the same at 256 and 2,048 sequences (756 and 806 lines) and at 20,000, once FI1's lines and the three settings are set aside.
- **Switches:** every one caught in exactly the counts at `77c3d50` (`results/switches.txt`, the same file); switch 2's catches by "I4 span" alone fall from 284 to 278 of 2,048, as the check is looser. **Breaks:** the same counts (`results/breaks.txt`).

Not run: Postgres and PgBouncer. FI1 to FI3 are wording of morm's own procedure and records.

# Step 55's stale-session model, after the thirtieth review's fix

Started from `plans/models/step-55/` on `main` (the twenty-ninth review's fix, PR #3 `2fcbbcd`), copied to `plans/wip/step-55/`. Both findings change what the model checks:

- **FH1:** a stored-text function whose run on the new connection (row A2) or next attempt (row B3) ends in another `22P02` doesn't confirm, by R-1245's same-SQLSTATE rule, and the world never drove that case.
- **FH2:** the span checks counted, per span, the larger of the changes committed from `W` before it and the pool's moves of `<n>` from `W` before it. The text now names the count, the moves of the pool's last-read `<n>` from `W` before the span to its end, so the checks count those alone.

What changed:

- `model/core.rs`: `Err::N22`, a `22P02` from a routine other than `enum_in` (code 4, the same SQLSTATE as `Err::P22`, never the second row's). `Db::stored_alt` 4, another bad label: the function's conversion fails in `enum_in` on every session, naming the type that session compiled, so a stale session's error names the retired type and holds `_morm_retired_`. `stored_alt` 5, a good label and then bad text for a number: a stale session fails at the label first, and any other fails with `Err::N22`. The oracle gives code 4 for both.
- `model/world.rs`: world event 6, when it draws `stored_alt` 3 (a value its function fails on another way), draws again: a third stay 3, a third 4 and a third 5. `FH1_OFF=1` draws nothing more, so it gives the last round's world. The draw before it gives a good label two times in five, and `NULL`, no row and 3 one time in five each. The last round's notes and `proofs.md` said half.
- `model/world.rs`, the span checks: "I4 span" (opens), "I4 span replacements, FF1", "I3 span, an epoch's replacements, R-0981" and "lit FF1" count the moves of the pool's last-read `<n>` from `W` before the span's first open or replacement to its last. That is the fewest any span of `W` holding them can count. The commit-time counts are older readings' checks:
  - "lit FH2 I4 span opens, per change committed in the span", which is what "I4 span" counted before;
  - "lit FH2 I4 span replacements, per change committed from W before";
  - "lit FH2 R-0981 span, an epoch's, per change committed from W before".
- `model/machine.rs`:
  - `fh1_note`, at row A2's run on the new connection and at the next attempt's run that row B3 marked, after a first `22P02`: the counters "FH1 A2/B3 another 22P02, another bad label (enum_in) / bad text for a number (another routine): nothing requested". It also fails "lit FH1 R-1249 and R-1250, a run failing another way off the stopping errors confirms", R-1249's and R-1250's older wording.
  - `fg1_count`, the check "FH1 a run ending in another 22P02 brought a replace", only after a first `22P02`. After row B2's `XX000`, a `22P02` is another SQLSTATE and confirms; the first version of this check missed that and failed with no fault.
  - Break 129, `fh1_break`: a run ending in another `22P02` taken for a confirmation at those two places.
- `model/breaks.py`: break 129 at "defaults", "stored text only, no schema change" and "transactions without retry", straight to Postgres. `model/fh.sh <binary> [count]` prints FH1's and FH2's counts (`results/fh.txt`). `model/cmp.py` also sets aside FH1's and FH2's lines.

Results:

- **No fault, 86 settings,** over 256, 2,048 and 20,000 sequences (seeds 0 to 255, 1,000 to 3,047, 10,000 to 29,999): no check fails apart from the older wordings'. "lit FH1" fails in 37 of the 47 settings straight to Postgres at each count, the ones with client input. That's 3 to 213 of 256 and 264 to 15,704 of 20,000. "lit FH2" fails in none of the 86, but see below.
- **FH1's counts** at "stored text only, no schema change", 256 sequences:
  - another bad label requested nothing 289 times at A2 and 71 at B3;
  - bad text for a number requested nothing 283 times at A2 and 59 at B3;
  - no run that ended in another `22P02` after a `22P02` requested *replace*.
- **Break 129** is caught by the new check in 47, 213 and 22 of 256.
- **FH2:** at switch 16's setting with no fault, over 2,048 sequences, "lit FH2 R-0981 span, an epoch's, per change committed from W before" fails once. That's seed 2,480, and with `FH1_OFF=1` seed 2,889, the one the last round met: 9 of an epoch's replacements in a span of `W`, with no change committed from `W` before it. The moves-based check passes both.
- **The last round's world, `FH1_OFF=1`:** every setting's output at 256 sequences is the last round's line for line (`cmp.py`, 765 lines), apart from FF1's, FG1's, FG2's, FH1's and FH2's lines. "lit FF1" fails in more sequences, because it now counts moves alone.
- **Switches:** every one is caught, all 39, in 69 to 256 of 256 and 422 to 2,048 of 2,048 (`results/switches.txt`). At `2fcbbcd` it was 55 to 256 and 396 to 2,048; the counts move with the world's draws. Every break is caught (`results/breaks.txt`).

Not run: Postgres and PgBouncer. FH1 and FH2 are wording of morm's own procedure, and the review's probes on 17.11 and 18.6 show the server's side.

# Step 55's stale-session model, after the twenty-ninth review's fix

Started from `plans/models/step-55/` on `main` (the twenty-eighth review's fix, PR #3 `3686e86`), copied to `plans/wip/step-55/`. FG1 changes what the model checks: stored text toggled only between a good label and `_morm_retired_x`, so only one kind of confirming change was driven, where any change that makes the next run confirm brings a *replace* action. FG2 changes nothing a check bounds (the model already replaces every connection behind the connection generation at checkout), but nothing checked it.

What changed:

- `model/core.rs`: `Err::OT` (code 8, off the no-confirm list); `Db::stored_alt`, what the stored text holds when it isn't `_morm_retired_x` (0 a good label, 1 `NULL`, 2 no row, 3 a value its function fails on another way); statement `ST`'s run and oracle: `NULL` and no row answer on any session, 3 gives `Err::OT` on any, a dropped type's stale session gives its `XX000` first; `Pool::req_conn`, each connection whose own confirming run requested *replace*; `Pool::repl_dbg`, a debugging record printed with `DBGR=1`.
- `model/world.rs`: world event 6 draws `stored_alt` (half 0, else 1, 2 or 3) when the text stops holding `_morm_retired_x`, with client input only; `FG1_OFF=1` keeps the earlier world. The FF1 span checks ("I4 span replacements, FF1", "I3 span, an epoch's replacements, R-0981", "lit FF1") count, per span, the larger of the changes committed from `W` before it and the pool's moves of `<n>` from `W` before it, since the pool learns a change only at a read, which comes only on a failure: FG1's world met a span with three migrations committed 1.4 s before it and learned inside it, once, at switch 16's setting with no fault (seed 2,889).
- `model/machine.rs`: `fg1_count`, counters "FG1 A2/B3 replace by stored text: a good label / NULL / no row / the function fails another way / other", and "lit FG1 R-0981 a replace from stored text only when it changes to a good label", the older wording; `fg2_record`, counters "FG2 requester behind at once (action taken)" and "... not yet behind (action due)".
- `model/calls.rs`, the checkout: "FG2 the requesting connection replaced at its next checkout"; "lit FG2 R-1249 the action replaces every other connection", the older wording; the check "FG2 a checkout kept a connection behind the connection generation"; break 128, the action sparing the connection whose own run requested it.
- `model/breaks.py`: break 128 at "defaults", "stored text only, no schema change" and "transactions without retry", straight to Postgres. `model/fg1.sh <binary> [count]` prints the counts (`results/fg1.txt`). `model/cmp.py` also sets aside FG1's and FG2's lines.

This round ran, with the binary in the worktree's `.claude/scratch/`, `FG1_OFF=1` at 256 sequences for every setting and switch against the last round's outputs, then `run-all.sh`, `switches.py` and `fg1.sh`.

Results: see `proofs.md`'s record of the twenty-ninth review's fix on PR #3, and `results/`.

# Step 55's stale-session model, after the twenty-eighth review's fix

Started from `plans/models/step-55/` on `main` (the twenty-seventh review's fix, PR #3 `c458987`). FF1 changes nothing I4 checks: I4 already fails more than `4 × max + 4` stale-driven opens in any span of `W`, plus `2 × max` per change, and the default load already has a client's `42804` with no schema change (statement `H`, a record shape chosen per call, `Cause::Data`) and stored text toggled at the client's pace. FF1 and FF2 are README wording; what's new shows the bound by kind of replacement, and a case the sweep found: stored text changed to a good label between a failure and its confirming run requests *replace* too.

What changed:

- `model/core.rs`, `Pool::repl_t`: each stale-driven replacement, at the time it's counted, and its kind, 0 an epoch's (a replacement, a discard, a held connection's release), 1 a *replace* action's at checkout; `machine.rs` and `calls.rs` push it beside every `ep_repl` and `cg_repl` count.
- `model/machine.rs`: counters "FF1 replace requested: a 42804 or XX000 at its failure", "... a confirming run on the new connection, row A2" and "... a confirming next attempt, row B3".
- `model/world.rs`, `end_checks`, over the span of `W` ending at each replacement, a change counting when it came up to `W` before the span began (a standby's replay or a read can trail its commit): "I4 span replacements, FF1", more than `4 × max + 2 × max` per change, R-1268's new "Shorter:"; "I3 span, an epoch's replacements, R-0981", an epoch's more than `2 × max + max` per change; "lit FF1 R-1268 shorter stale_cooldown, 2 × max replacements per span", the older wording, which doesn't count; counters for each kind's total and the most in a span.
- `model/main.rs`: two settings in both modes, "stored text only, no schema change" (statement `ST`, world events only toggling the stored text) and "record shapes only, no schema change" (statement `H`, no world events); 86 settings, 47 straight to Postgres and 39 behind PgBouncer.
- `model/ff1.sh <binary> [count]` prints the counts straight to Postgres (`results/ff1.txt`); `model/cmp.py` also sets aside FF1's and R-0981's lines and the two new settings.

This round ran `run-all.sh` with the binary in the worktree's `.claude/scratch/`, then `switches.py` and `ff1.sh`.

Results:

- **No check fails with no fault** in the 86 settings over 256, 2,048 and 20,000 sequences (seeds 0 to 255, 1,000 to 3,047, 10,000 to 29,999), but the older wordings' ("lit ", "ez ", "mid "). `cmp.py` against `c458987`'s outputs: the same, once FF1's lines, the two settings, timings and example seeds are set aside. "lit FF1" fails in 37 of the 47 straight-to-Postgres settings at 256 sequences, 40 at 2,048 and 42 at 20,000 (6 to 19,869 of 20,000).
- **Switches:** every one caught exactly as before (`results/switches.txt`, the same counts); the new checks also catch switch 2 (255 and 221 of 256), 3, 9, 14 and 19. **Breaks:** the same counts (`results/breaks.txt`).
- **FF1,** 256 sequences of 40 s straight to Postgres, `max` = 4, `W` = 1 s, the most replacements in a span / of an epoch's / *replace* requests by a `42804`, A2, B3 / "lit FF1": stored text only 11 / 8 / 0, 4,110, 1,027 / 219 of 256; record shapes only 11 / 7 / 39,037, 0, 0 / 255; defaults 19 / 15 / 7,766, 1,217, 521 / 30; transactions without retry 21 / 16 / 12,466, 693, 0 / 156 (`results/ff1.txt`).

Not run: Postgres and PgBouncer (FF1 and FF2 are wording of morm's own procedure), `fe1.sh` and the earlier rounds' scripts, as nothing they count changed and the outputs are the same.

# Step 55's stale-session model, after the twenty-seventh review's fix

Started from `plans/models/step-55/` on `main` (the twenty-sixth review's fix, PR #3 `b98bada`). FE1 changes what the model checks: behind PgBouncer a stale session's cool-down ends at every pool-wide action, adoption or push-out by the cap as well as at its expiry, so R-1249's "once" and R-1258's "for `stale_cooldown`" were wrong, and T-0319's I8 now states the bound the procedure gives. FE1's sweep straight to Postgres is I3's and I4's bounds, already checked; FE2 is I8's stale-statement bound behind PgBouncer, already checked; FE3 is the PR body.

What changed:

- `model/core.rs`, `Pool`: `cool_rm`, each cool-down entry removed before its expiry, with when and why (1 a pool-wide action, 2 an adoption or a moved `<n>`, 3 the cap), and `d2_sc`, each statement's last row D2 `Error::SchemaChanged`.
- `model/machine.rs`: `clear_tables_k` records the removals, `on_moved` with kind 2, every take with kind 1; `session`'s `add` records a push-out by the cap. At each row D2 `Error::SchemaChanged` inside a transaction, against the statement's last one in that pool: "new I8 FE1 two D2 SchemaChanged of a statement within stale_cooldown, no removal between" fails one within `stale_cooldown` of the last with no removal between, counted when it came before that entry's expiry; "lit FE1 R-1249 and R-1258, a stale session's SchemaChanged once per stale_cooldown", the older wording, fails any one within `stale_cooldown`, and doesn't count; counters "FE1 D2 SchemaChanged: the first", "after a pool-wide action", "after an adoption or a moved <n>", "after a push-out by the cap" and "after the expiry".
- Breaks: 125, D2 never putting the statement in the cool-down inside a transaction; 126, D2 putting it there a step after its failure; 127, a cool-down entry lasting half of `stale_cooldown`. `model/breaks.py` runs each behind PgBouncer at "defaults" and "transactions without retry".
- `model/fe1.sh <binary> [count] [faults...]` prints the counts at seven settings behind PgBouncer (`results/fe1.txt`, fault 0); `model/run-all.sh <binary> <results dir>` is `full.sh`'s commands with both given; `model/cmp.py OLD NEW` compares two outputs, setting aside timings, example seeds and FE1's lines.

This round ran `run-all.sh` with the binary in the worktree's `.claude/scratch/`, then `switches.py` and `fe1.sh`; `cost.sh`, `fa2.sh`, `fb1.sh`, `fc.sh` and `fd1.sh` weren't run again, as nothing they count changed.

Results:

- **No check fails with no fault** in the 82 settings over 256, 2,048 and 20,000 sequences (seeds 0 to 255, 1,000 to 3,047, 10,000 to 29,999), but the older wordings' ("lit ", "ez ", "mid "). `cmp.py` against `b98bada`'s outputs: the same, once FE1's lines, timings and example seeds are set aside.
- **Switches:** every one caught exactly as before (`results/switches.txt`, the same counts). **Breaks:** the earlier ones as before; 125 in 256 and 256 of 256, 126 in 173 and 239, 127 in 256 and 256, at "defaults" and "transactions without retry" (`results/breaks.txt`).
- **FE1,** 256 sequences of 40 s behind PgBouncer, `W` = 1 s, row D2's `Error::SchemaChanged`, first / after an action / after an adoption / after a push-out / after the expiry: "defaults" 1,278 / 6,651 / 6,260 / 0 / 1,569; "transactions without retry" 1,280 / 12,091 / 11,286 / 0 / 1,892; "caps of 1" 1,280 / 3,675 / 3,637 / 22,502 / 141; "heavy" 1,280 / 2,915 / 11,413 / 0 / 712; "two processes" 2,554 / 8,047 / 7,601 / 0 / 4,381; "three processes, heavy" 3,810 / 4,615 / 11,763 / 0 / 5,700; "hand relabels without the reset" 1,633 / 8,108 / 3,316 / 0 / 2,049. "lit FE1" fails in 256 of 256 at each, and in 31 of the 37 settings behind PgBouncer in `all256.txt`, 6 to 256 of 256.

Not run: Postgres and PgBouncer (FE1 to FE3 are wording of morm's own procedure), and the 60-second defaults, which the review's own trace ran.

# Step 55's stale-session model, after the twenty-sixth review's fix

Started from `plans/models/step-55/` on `main` (the twenty-fifth review's fix, PR #3 `e217a1c`). FD1 changes what the model counts, not what it checks: R-1253's and R-1272's gap clauses now count the transactions that run the statement before morm marks it pending, which is I8's set ("new I8 a failure begun while its entry exists", unchanged). FD2 and FD3 are wording the model already agreed with: R-1268's and R-1292's rate for a bad enum value is I14's, R-1271's kept function's "once per pending entry, beyond calls that begin before its entry is made" is I14's too, and R-1288's per-connection bound straight to Postgres is I8's ("I8 once per connection") and R-1271's ("R-1271 a stale copy failing twice").

What changed:

- `model/core.rs`, `Pool::path_fx`, and `model/calls.rs`, `check_sc`: each `search_path` `Error::SchemaChanged` with entries on and no `.retry(n)` also records its transaction's start, before its checkout (`machine.rs`, `Cx::tx_t`, set in `call_tx`).
- `model/world.rs`, `end_checks`: FD1's classes. Against the earliest other such failure whose error came before its own and whose entry wasn't made when its run began: "in flight at an earlier one's error" (its run began before that error), "in a transaction started before it" (its transaction began before that error, its run after), "in a transaction started in the gap" (its transaction began after that error); with no such failure, "the first". The last round's two counters stay, and "begun after another's error" is the sum of the middle two.
- `model/world.rs`: "lit FD1 R-1253 and R-1272 gap clause, transactions that start while morm rolls back", the older README wording, fails a sequence with any failure of the first two extra kinds. It's an older wording's check, so it doesn't count.
- `model/main.rs`: one setting in both modes, "search_path only, no retry, up to 100 ms to the run": the `search_path` setting with `co_gap` 100 ms, a random gap of up to 100 ms between a transaction's checkout and its statement's run, as when it runs other statements first. 82 settings, 45 straight to Postgres and 37 behind PgBouncer.
- `model/fd1.sh <binary> [fault] [count]` prints the counts (`results/fd1.txt`).

This round ran `full.sh`'s commands with the binary in the worktree's `.claude/scratch/`, then `switches.py` and `fd1.sh`; `cost.sh`, `fa2.sh`, `fb1.sh` and `fc.sh` weren't run again, as nothing they count changed.

Results:

- **No check fails with no fault** in the 82 settings over 256, 2,048 and 20,000 sequences (seeds 0 to 255, 1,000 to 3,047, 10,000 to 29,999), but the older wordings' ("lit ", "ez ", "mid "). The 80 earlier settings give the same results as at `e217a1c` once "lit FD1" lines, timings and example seeds are set aside.
- **Switches:** every one caught exactly as before (`results/switches.txt`, the same counts). **Breaks:** the same counts (`results/breaks.txt`).
- **FD1,** 256 sequences of 40 s, `E` = `W` = 1 s, 50 transactions a second on a pool of four, per `E`:
  - "search_path only, no retry", straight to Postgres: 2.00 in all, 0.93 the first, 0.04 in flight, 0.00 begun before, 1.03 begun in the gap; "lit FD1" in 194 of 256.
  - The same behind PgBouncer: 2.20, 0.96, 0.04, 0.00, 1.20; 199 of 256.
  - "up to 100 ms to the run", straight to Postgres: 1.92, 0.93, 0.03, 0.57, 0.39; 248 of 256.
  - The same behind PgBouncer: 2.13, 0.96, 0.03, 0.72, 0.41; 256 of 256.
  - So with the run at checkout nearly every extra failure begins in the gap, which is why FC1's counts, by when the run began, matched the older clause; with transactions that reach the statement later, more than half begin before the earlier failure's error. None came from a run begun while its entry existed.

Not run: Postgres and PgBouncer (FD1 to FD3 are wording of morm's own procedure), and the 60-second defaults, which the review's own model ran.

# Step 55's stale-session model, after the twenty-fifth review's fix

Started from `plans/models/step-55/` on `main` (the twenty-fourth review's fix, PR #3 `59286dc`). No finding changes what the model checks, so no check, setting or switch changed, and the switches weren't run again:

- **FC1** moves R-1271's, R-0984's and R-1272's `search_path` bound to the moment the pending entry is made. That's the bound I8 already stated and the model already checked ("new I8 a failure begun while its entry exists"); "lit I8 search_path once per E", an older wording's check kept to show what it fails, excuses only calls begun before the last failure's check.
- **FC2** says that with entries off behind PgBouncer a stale statement fails until the next salt or adoption, which a `0A000` requests at its failure. I8's clearing clause ("I8 clearing": no cached run uses a copy a change left stale once a pool-wide action or an adoption was taken after that change and before the run's read of the generation word) already checks that in every setting, entries off included.
- FC3 and FC4 are wording.

What's new is counting only:

- `model/core.rs`, `Pool::path_fx`, and `model/calls.rs`, `check_sc`: each `search_path` `Error::SchemaChanged` with entries on and no `.retry(n)`, as its run's error time and its call's start. `model/world.rs`, `end_checks`, classes each: "begun after another's error, before its entry", when its call began after another such failure's error and before the first entry made at or after that error, which is FC1's case; or "otherwise".
- `model/calls.rs`, `check_sc`: with entries off behind PgBouncer, "a stale statement's SchemaChanged, no retry", and "one begun after a pool-wide action taken since its change", which should stay at zero, as I8's clearing clause fails it.
- `model/fc.sh <binary> [fault] [count]` prints them (`results/fc.txt`).

Results, 256 sequences of 40 seconds each, fault 0:

- **`all`:** the 80 settings give the same output as `results/all256.txt` at `59286dc`, byte for byte, so the counters change nothing: no check fails but the older wordings' ("lit ", "ez ", "mid ").
- **FC1, "search_path only, no retry"** (`E` = `W` = 1 s, a transaction about every 20 ms on a pool of four): straight to Postgres 20,529 `Error::SchemaChanged` in 10,264 s, 2.00 per `E`, of which 10,610, 1.03 per `E`, began after another's error and before its entry, and 9,919, 0.97 per `E`, otherwise; behind PgBouncer 22,590, 2.20 per `E`, 12,350 (1.20 per `E`) and 10,240 (1.00 per `E`). So about one per `E` plus about one more begun while the entry wasn't made yet, as R-1271 now says. At "transactions without retry" 2,138 of 8,541 and 2,653 of 8,933.
- **FC2,** with entries off behind PgBouncer: 3,104 stale statements' `Error::SchemaChanged` at "entries off" and 20,319 at "transactions without retry, entries off", none begun after a pool-wide action taken since its change; "I8 clearing" fails nowhere.

Not run: the switches (no check changed), 2,048 and 20,000 sequences, and the defaults' `E` = `W` = 60 s, which the review's own model ran (1.57 and 2.46 per `E`).

# Step 55's stale-session model, after the twenty-fourth review's fix

Started from `plans/models/step-55/` on `main` (the twenty-third review's fix, PR #3 `018b3fb`). FB1 changes what the model checks; FB3's outcome while an entry lasts was already checked by I14 and is now counted too; FB2, FB4 to FB7 are wording and Postgres tests the model already agreed with.

- `model/machine.rs`, `run_call`: I8's entries-off clause. With pending entries off and the caches on, no run a call starts, outside `.retry(n)`'s later attempts, is unnamed, so a statement under a per-transaction `search_path` meets the copy its connection, or behind PgBouncer its server session, prepared under whatever path, and fails inside a transaction at every switch from it ("I8 entries off: a run with no entry not cached").
- `model/calls.rs`, `call_tx`: counts "search_path: transactions, no retry", "search_path: SchemaChanged, no retry" and "entries off: search_path SchemaChanged, no retry"; `check_pg`: "a 22P02 the second row takes, as it is in a savepoint while its entry lasts" (FB3's in-between outcome; I14 fails the other one).
- `model/world.rs`, `end_checks`: "ms simulated", to give the rates per second.
- `model/main.rs`: three settings, "search_path only, no retry", the same with entries off by `stale_pending_max = 0`, and by `stale_pending_expiry = "0s"`: one statement under a per-transaction `search_path`, two paths at random, every call a transaction with no `.retry(n)`, no bursts and no world events; 80 settings, 44 straight to Postgres and 36 behind PgBouncer.
- `model/breaks.py`: break 124 (entries off keeping an entry) also at the new entries-off setting, against I8's new clause.
- `model/fb1.sh <binary> [fault] [count]` prints FB1's counts (`results/fb1.txt`).
- `probes/run10.sh <bindir> <scratch> <socketdir>`: FB1's case on a throwaway cluster, `results/probe10-17.txt` (17.11, `/opt/pgsql-17`) and `probe10-18.txt` (18.6, the Manjaro package), the same but the line numbers.
- This round ran `full.sh`'s commands directly with the binary in the worktree's `.claude/scratch/`, and `fb1.sh`; `cost.sh` and `fa2.sh` were not run again (nothing they count changed).

Results: no check fails with no fault in the 80 settings over 256, 2,048 and 20,000 sequences (seeds 0 to 255, 1,000 to 3,047, 10,000 to 29,999); every switch caught exactly as at `018b3fb` (`switches.txt`, the same file); break 124 caught by I8's new clause in 256 of 256 at every entries-off setting, beside I14 (`breaks.txt`). FB1's counts at 256 sequences of 40 s (`fb1.txt`), one statement under a per-transaction `search_path`, 50 transactions a second with no `.retry(n)`, a pool of four: with entries on and `E` = `W` = 1 s, `Error::SchemaChanged` 2.00 a second straight to Postgres and 2.20 behind PgBouncer (4.0% and 4.4% of transactions), the extra over one per `E` being, in the sequences read one by one, calls already running, queued for the pool, when the first failed, which the bound excludes (no failure begins while an entry exists); with entries off, by either setting, 15.6 a second straight to Postgres (31.3%, about a third, as a connection's copy exists only after a success there) and 22.3 behind PgBouncer (44.9%, about half, as the server statement stays).


# Step 55's stale-session model, after the twenty-third review's fix

Started from `plans/models/step-55/` on `main` (the answer to the two answers' question, PR #3 `e417bc8`). FA1, FA3 and FA4 are wording the model already agreed with; FA2 changes what it checks:

- `model/calls.rs`, `check_pg`: I14 with pending entries off and the caches on, no `22P02` the second row takes (`ret: false`) comes back as it is from an attempt before one that returned `Error::SchemaChanged`, in a savepoint or not. `call_tx`: no attempt after one that did returns `Error::SchemaChanged` for bad text or a kept function's error (I14's later half, every setting). Counters: "entries off: SchemaChanged for bad text or a kept function's error" and "entries off: a 22P02 as it is on a later attempt".
- `model/machine.rs`, `entry`: break 124, entries off still keeping an entry (64, `E` = 1 s).
- `model/main.rs`: two settings, "transactions without retry, entries off" and "transactions without retry, E a fifth of W"; 74 settings.
- `model/breaks.py`: 124 at "entries off" and the new entries-off setting, and switch 28 at "entries off".
- `model/fa2.sh <binary>` prints the cost counters at the FA2 settings (`results/fa2.txt`); `model/fa2breaks.sh <binary>` the breaks (`results/fa2breaks.txt`).
- `probes/run9.sh <bindir> <scratch> <socketdir>`: FA3's savepoint case on a throwaway cluster, `results/probe9-17.txt` (17.11, `/opt/pgsql-17`) and `probe9-18.txt` (18.6, the Manjaro package), the same.
- FA4 needs nothing new: I14 already fails a bad text's `Error::SchemaChanged` from a run begun while its statement's entry exists, which is what the corrected tests state.
- `build.sh`, `full.sh` and `cost.sh` find the worktree with `git rev-parse`; this round ran their commands directly with the binary in the worktree's `.claude/scratch/`, as `full.sh` lists them, `cost.txt` not run again (nothing it counts changed).

Results: no check fails with no fault in the 74 settings over 256, 2,048 and 20,000 sequences; the switches as at `e417bc8` but the 28th and 33rd, also caught by I14's later half now (`switches.txt`); break 124 caught in 249 to 256 of 256.

# Step 55's stale-session model, after the owner's answer to the two answers' question

Started from `plans/models/step-55/` on `main` (the two answers' round's, PR #3 `64820fe`). The answer is in by default, with no option for it: R-1245's second row takes every cached statement's `22P02` from `enum_in`, by its SQLSTATE and routine alone, and the name test is gone. What changed:

- `model/machine.rs`, `Sim::class`: a cached statement's `22P02` is the second row's whatever its message names and whatever the statement casts; the seventh row (`_morm_retired_`) still goes first, and choice I is as it was. Nothing reads a message. Break 120: only a statement that casts a parameter takes the second row (as before). Switch 36, reworded: the second row reading the message again, a `22P02` whose message names a type the statement casts to now taken for a client's label. Break 123: the procedure before the answer, the name test reading a statement that casts one parameter, here statement 10's conversion form (odd values), its two-cast form always taken.
- `model/rule.rs` and `model/ruletest.rs` are gone, and with them `core.rs`'s message machinery: the language, the type's name, its printing, `quote_all_identifiers`, how a kept type is renamed or moved (`how`), the labels holding the type's name (`Label::NewName`, now `Newest`), and the settings that served the test: "English, a type named as a word", "a type named as a word" (Spanish), "messages the test can't read" and the `onpath` setting. `OPT=onpath` is gone.
- `model/core.rs`: statement 10 (`TWO`) stands for a parameter's cast beside a second type, by a second parameter's cast or by a conversion of the statement's own SQL, its stale conversion's message naming the type of the first cast, as after an exchange of names or a kept composite or domain. To the procedure as decided the two forms are the same; break 123 tells them apart by the value.
- `model/calls.rs`: the language exceptions of I7 and I9's loud half are gone. I14, which said an error naming the cast's own type is never the second row's, is gone; what was the cost check is I14 now ("I14 the second row's cost"), and a single cast's bad label taking `Error::SchemaChanged` is counted, not failed.
- `model/main.rs`: a new setting, "every call a cast beside a second type", the conversion case the answer decides; switch 36's setting is that load too; settings 108 to 119, 121 and 122 are gone, 123 added.
- `model/breaks.py`: the name test's breaks (110 to 119, 121, 122) and 43 (the answer itself) are gone; 120 and 123 at their settings, at the defaults and, for 123, at the new setting; 107 (pending runs cached) against I14.
- `model/cost.sh`: runs per call and `Error::SchemaChanged` for bad text at the load, beside break 123 and break 120.

Paths: the scripts put the binary, and `run7.sh` its throwaway cluster, in `.claude/scratch/` of the git worktree they're in (`git rev-parse --show-toplevel`), wherever this folder sits. `bash model/build.sh` builds `.claude/scratch/model`; `model <setting|all|faults|setNN> <switch or break> <seed0> <count> [straight|pooled|both]`; `V=1` prints counts, `T=` threads. `python3 model/breaks.py <binary>`; `bash model/full.sh`; `python3 model/switches.py results`.

Check names starting "lit ", "ez " and "mid " are older wordings, kept to show what they failed; only the others count.

Probes: `probes/probe7.py` and `run7.sh` run the decision itself beside asyncpg on Postgres 17.11 (built from ftp.postgresql.org's `postgresql-17.11.tar.bz2`, SHA-256 `dd27f2b3c59e73ed14aa3324901242bf69a032a6347805f274e6260322d42979`, with `--enable-nls`, so it speaks Spanish and German) and 18.6 (the Manjaro package): `results/probe7-17.txt`, `probe7-18.txt`, the same but the version line. `probes/src8.py` reads every C, yacc, lex and header file of 15.20, 16.16, 17.12 and 18.7 (ftp.postgresql.org's tarballs, checked by their published SHA-256) for functions named `enum_in` and their error sites, and `enum.c` in each of the 58 release tags from GitHub: `results/src8.txt`.

Earlier rounds' files, kept as their record: `probe.py` to `probe4.py`, `po.py`, `probes/po2.py`, `probes/probe5.py`, `probes/probe6.py` and `run5.sh`, `run6.sh`, with `results/probe2-*` to `probe6-*`, `po*.txt`, `msgstr.json`, `rule*.txt` and `cost-q.txt`; the `rule*` results and `msgstr.json` served the name test, which is gone, and `rule.rs` that read them is gone with it. This round's runs are `all*.txt`, `faults*.txt`, `breaks.txt`, `switches.txt`, `cost.txt`, `probe7-*.txt` and `src8.txt`.

## The `<n>`-returns case, option (b) (since `2d012b6`): probes only

- The owner chose (b): read the comment row's `xmin` beside `<n>` and count a connection's server changed when either differs. Probed on 17.11 and 18.6 before writing it in.
- `xmin_probe1.sh`: every committed `COMMENT ON SCHEMA _morm` gives a new `xmin`, the same text included, a write in a savepoint its subtransaction's xid; a rolled-back write none. `VACUUM`, `VACUUM FREEZE`, `VACUUM FULL`, `VACUUM (FULL, FREEZE)`, `CLUSTER`, `vacuumdb --all --freeze` and autovacuum's freezing (relfrozenxid moved, `pageinspect` shows `HEAP_XMIN_FROZEN` set) leave the `xmin` column as it was: it's the raw xmin. A hot standby reads the same values, and one standby session sees each change.
- `xmin_probe2.sh`: comment written at xid 755 (18.6; 741 on 17.11), three `pg_resetwal` hops with `vacuumdb --all --freeze` (template0 opened) between them to epoch 1, xid 754; a session opens and reads `2 | 755`; another session lowers to 1 (xid 754) and migrates back to 2 (xid 755, full 4294968051); the first session reads `2 | 755` again. (b) can't tell. The horizon check (`N > C`) does.
- So wraparound breaks (b) whenever the version a connection opened under is at least 2^32 xids older than a write that brings `<n>` back, and that write's 32-bit xid equals it; the connection's own lifetime doesn't bound it, since the version can be old before the connection opens.
- `xmin_probe3.sh`: `pg_upgrade` restores the comment with an xid after the old cluster's next xid (742 before, 5767 after, next 5743 before), so no restored row's xmin lies ahead of the counter; connections don't survive it. `pg_restore` into a new database writes a new xmin; `pg_restore --clean` under a live session gives `<n>` back at a new xmin, which (b) sees.
- `xmin_probe4.sh`: the horizon. `C - N0` is 2^32 - 1 with no transaction running; with a transaction holding an xid from before the last write, `C` is that write's own xid, below `N0`, so the first read counts it changed (a spare); after it ends, no spare on the primary, while the 18.6 standby's snapshot xmin still lagged at the next session (until its next running-xacts record).
- No model change: (b) wasn't written in.
- `xmin_probe5.sh`: a subtransaction's xid in progress (754 under 753 on 18.6) isn't in another session's `pg_current_snapshot()` list (`753:756:753`), `pg_visible_in_snapshot` calls it visible, `pg_xact_status` in progress; so spare (ii) of the horizon can't be told apart from SQL without a race.

## The owner's option (b) on xid wraparound (since `d4e23d9`): the horizon written in

- `xid.rs` is new. A server's snapshot: next xid = one past the highest xid it has seen end (records that aren't long transactions or parents end in WAL order, so the scan from the newest stops at the first such one ended); lowest running xid = the lowest live record below that not yet ended there. Long transactions and slow cutovers' parents are the only records that run; burnt blocks and instantaneous writes end as they're seen.
- Soundness in the model's terms: a later version visible at the read has its writer's record ended there at or before the read, so the read's next xid is above it; not visible at the open, so its record hadn't ended there, so it's at or above the open's next xid or a live record running then, either way at or above `H0`.
- Spare (ii) generalises: `C < N0` iff some xid in `[H0, N0)` has the `xmin`'s low bits, which is the last write's xid if it's within the modulus of `N0`, or else the last crossing. The model's own record (`OpenRd::older`) checks a long transaction or parent ran at the open with an xid at or below the last xid below `N0` with those bits; no failure.
- `xverdict` reclasses `N > C` with a later version read as a write ("(h) a later version with the same xmin, caught by the horizon"), so spare counts are true spares.
- `world::lag_times` now also keeps to `XState::wal_last`; with the xid world off nothing else writes it, so other settings' times are as before (all256 and all2048 the same line for line, `cmpxh.py`).
- `FJ2_OPT=c` reproduces option (c)'s outputs at 256 (counts the same as `results/fjc.txt`, examples apart).
- Switch 48 is now judged by the bound per committed write (it was per change of `<n>`): still 256/256 and 2048/2048. Switch 14's two-server I1 count moved by one (256 to 255 at 256, 2048 to 2047 at 2048), still caught in every sequence.
- The I8 clause on a written comment judged unchanged never fails under the procedure; it catches switch 50 (256/256, 2048/2048) and 51 (250/256, 1988/2048).
- Probe 6 on 17.11, after the long transaction ended, still read `H0` 748 after `pg_log_standby_snapshot()`: the sync waits for the primary's WAL write position, and a no-write transaction's commit isn't flushed at once. Probe 7: read at once a standby can lag; within 2 s it caught up on both versions.

## The thirty-third review's fix (since `db94975`): FK1(a), FK2, FK3

- FK1(a): with no comment row at a connection's open, `C` = the open's `H0`. In the model a version can be no row (`NOROW` as its `xmin`, `cv`'s fifth field); `Cfg::nocom` starts with none, `Cfg::xrm` removes the comment by hand (DROP SCHEMA / COMMENT ... IS NULL), a share slow (xid taken before commit, `slow_rm`; if the comment is already gone it deletes nothing and ends).
- Switch 52: `C` as for an `xmin` of 0 with no row (the gap). `FK1_OPT=n0`: `C` = the open's next xid (rejected option; the review's probe 5). Both fail I8 (h)'s clause on the scripts in 252/256, 2028/2048.
- Verdict 4 = spare (iii) (no row at open, next xid past `H0`, same version); `XState::sp3` counts replacements and closes, apart from I4's per-write bound. A later version with no row again is reclassed as a write: "(k) no row at the open and again, the comment written and removed between, caught by C = H0".
- `inc_by` of spare (iii)'s total only in settings with `nocom` or `xrm`, so other settings' verbose output is unchanged. No other setting draws differently: `cmpfk.py` gives the same lines for all256, all2048, all20000 (both), faults256, faults2048, breaks, and `xh.sh`'s output matches `results/xh.txt`.
- No check fails with no fault in the 109 settings at 256, 2,048, 20,000 but older wordings' ("lit ", "ez ", "mid ").
- Switch 52 at f52: 256/256, 2047/2048 by I8 (h). Switches 47 to 51 also fail the (k) settings (fk.txt); 50 and 51 fail both scripts.
- Churn, spare (iii), 256 sequences: 5,455 ((k) two servers, stored text), 18,195 ((k) several, one server), 2,980 ((k) three servers), 0 ((k) two servers, the function).
- FK2 (prepared transactions): the model's long transaction already holds an xid with no session; nothing to add.
- Probe 8 (`xmin_probe8.sh`): A, probe 1 four ways (primary/standby x DROP SCHEMA/COMMENT IS NULL): as written changed, the gap unchanged, the function's `22P02` in the same session, a new session answers; quiet: unchanged; unrelated xid: spare (iii). B, probe 5: as written changed; the gap and `C` = N0 unchanged, primary and standby (the standby told T1, T2 run by `pg_log_standby_snapshot()` and waiting for the insert LSN after `pg_switch_wal()`). C, prepared xact: spare (ii) with the timeout set and no session, after restarting both servers; gone after COMMIT PREPARED.

## The thirty-seventh review's fix (since `5046398`): FO1, FO2

- FO1: the crossing counts a transaction at or before `A`, the last xid since with the write's 32 bits (one holding `A` itself too). FO2: a connection opened in it counts as changed once an xid at or after `A` has ended there; `C` is `A` itself (open's `h0` is above the write and at or below `A`), and the next xid is `xmax`, latest completed + 1.
- The model classed verdicts past `C` as spare (i) when `C >= N0` (open's next xid), spare (ii) when below. So a crossing connection opened while nothing at or after `A` had ended was spare (i) in the model, crossing (spare (ii)) in the text. Spare (i)'s bound held anyway: such connections are all open when the first xid at or after `A` ends.
- Now `xopen` records `last` = the last xid seen on the server (`seen[k] <= now`) with the version's bits, `older` = a running long transaction seen there with `x0 <= last`, `strict` (`x0 < last`, FO1's old word), `pre` (`x0 < write`). `xjudge` classes 3 when `older`, else 2. `FO_OFF=1`: old classing and old `older` record (`last` from the open's `xmax`, no `seen` test), checks as before. `xolder_now` counts `x0 <= last` too.
- Checks: "(o) spare (i) with C below the open's next xid" (no class covers it; break 130 = `x0 < last` hits it, and I4's spare (i) bound, 249/256 on the script); "(o) spare (ii) by the comment's last write with C at or above the open's next xid"; "... judged unchanged"; "(o) the crossing with C above the last xid with the 32 bits". With the small modulus `C` can be an earlier xid with the bits (a transaction outliving a round), so only "above" is checked, and the earlier ones are counted.
- Older wordings: "lit FO1" (crossing held only by the transaction holding `A`), "lit FO2" (crossing read unchanged).
- Scripts (`world::fo_alias`, fj2c 7 and 8, xq 16): R1 and R2. L holds `A` (or L1 `A-1`, L2 `A`), stored text fails on B every 0.1 s, an xid burnt at 0.35 s, L ends at 0.55 s. Opens at 0.1 s: `C = N0 = A` (R2: `N0 = A-1`), reads at 0.2 and 0.3 unchanged, changed from 0.4.
- Results: no check fails but older wordings' in any setting at 256, 2,048 and 20,000; `cmpfo.py -q` same for all256, all2048, all20000 both, faults256, faults2048; breaks differ only by break 130's rows. `FO_OFF=1` all256 and faults256 match the last round's but the two new settings' headers.
