# KPF runbook (testnet-10 only; 2 December 2026)

> The 171-byte family this page describes as live (side A always in the position, side B always behind a reserve) moved
> to `contracts/legacy/` on 7 December 2026 by the founder's decision; nothing of it is live (`docs/PRINCIPLES.md`).

**This is the testnet's runbook. Nothing here is for a mainnet, and the tool refuses one** (HELP of
`crates/kpf-cli/src/lib.rs`, line 22; the bilateral commands, `bilateral_cmds.rs` 118-122).

**As built, a reserve holds nothing of worth.** Anyone can empty any reserve of a registry at no risk, whatever its
owner watches: a position opened with a seed of its own and a dispute period of nothing states a ledger note that the
reserve pays, and it is applied at once (`ARCHITECTURE.md` open row X15, critical; shown by
`crates/kpf-protocol/tests/auditT30_statements.rs`). Put in a reserve only what you are ready to lose until the
corrections of `docs/THREAT_MODEL-WHOLE.md` 6 (a) are built.

**A bilateral position only with a counterparty you control**, until T29-8 (additions hold a hand-over) and
T29-10 (the watch judges at the last feed reading) are closed (`DESIGN-BILATERAL-STEP2.md` 14, 15).

**One binary, one entrance** (3 December 2026, `DESIGN-SWITCHES.md` Part A). Every build serves both forms; there is no
cargo feature to turn on. `buy` and `sell` with `--reserve FILE` enter a reserve-backed position, without it a bilateral
one; `--fee-bps N` (two decimals) is what your side pays its counterparty a day, in basis points of the entry's
notional: no flag, no fee. On a bilateral command `--fee-bps N` places an order in a fee book (`order place`) or meets
the lines of fee books within N (`buy`, `sell`): the position's leg carries the fee, counted from the later order's
landing and paid at each withdrawal, close or liquidation; such a position is merged by both keys alone and not netted yet
(`DESIGN-SWITCHES.md`, B.9). On a reserve-backed command `--fee-bps` is of either sign: below nothing, the side behind
the reserve pays you, until the fee's end (30 days at the most; B.5). One `book` lists both forms, each line with its
two switches. Before it signs, a command that enters says what its cell faces, what backs your gain and what you pay by
the day: read it.

What an operator does, as steps with the commands that exist. Every command named here is in the HELP of
`lib.rs` or of `bilateral_cmds.rs`, or in the dispatch of `lib.rs` 564-831; flags are as the HELP gives them. Where no
command does a step, it says "no command: by hand" and what that means. The threats behind each step are in
`docs/THREAT_MODEL-WHOLE.md` (row numbers such as CS1, TW5).

Common to every command: `--funder KEY` (who signs and pays), `--node ws://HOST:PORT` (no default node) or
`--funding FILE`, `--submit` (without it nothing is sent), `--out-dir DIR`. The chain's clock is the DAA score,
about 10 a second (`DESIGN-COMMITTEE.md` 6). Many commands in a row: `kpf shell` keeps one process and one
connection (a command alone spends most of its seconds starting: `lib.rs` 459-463).

## 0. Before anything

1. A key: `kpf key create --name NAME` (written to `~/.kpf/keys/NAME.json` with owner-only permissions, refused inside
   a git tree; the secret is never taken on the command line: `keys.rs` 1-5, 42-46). Keep one key per role.
2. Coins: `kpf node utxos --key FILE`; the chain's time: `kpf node daa --node URL` (`--listen` to watch it as the
   node notifies it, on one connection that is asked nothing more; `--follow MS` asks it every MS milliseconds).
3. The feed, if you will state, dispute or liquidate at a price: `python tools/feed/xag_kas.py --out FILE --tick 20
   --node URL` (venues Binance and Hyperliquid, nothing written where they are 3 % apart: `xag_kas.py` 34-44,
   131-138). Its ticks come from `kpf node daa --listen --every 20`: a `kpf` built after 3 December 2026. Its file is what `--feed-log` and `--price-file` read (unverified that one file serves both; live
   runs 27 and 34 used it so).
4. The library and registry you are given: `kpf library check --lib GENESIS-tx.json --registry REGISTRY-tx.json`
   (a genesis that wrote one output more makes every object anybody's: F4); `kpf library status ... --node URL`.
5. Your folder of the chain (of a reserve-backed registry, or of a bilateral one: the same command, the library's
   genesis telling which): `kpf registry sync --dir DIR --lib GENESIS-tx.json --registry REGISTRY-tx.json
   --node URL [--only YOURKEY]`; a folder begun from another's: `--begin-from OTHERDIR` (nothing of it believed:
   15.24a). A node keeps about a day and a half; after two days away, `--from-now` (15.24a). The chain is followed
   from `DIR/cursor.json` as the reference's Indexer follows it (`docs/LIVE-36.md`, "The chain followed as the
   reference follows it"): a block a reorganization takes out is undone first (what its transactions wrote goes to
   `DIR/undone/`, what they spent comes back from `DIR/spent/`, a trade's line is taken out) and read again where the
   new chain accepts it. A reading short of the node's present (it says so: 200 answers, or two minutes, a run) applies
   nothing past it: run it again. "The reading of the chain is stopped" (the node pruned the cursor, knows
   none of the stored blocks, or contradicts them) asks nothing more until you begin again: `--from-now`, or
   `--begin-from OTHERDIR`. The count's "N of M settled" is of objects 100 DAA deep: a reorganization can still undo
   the rest, and the folder follows it. The node's list of outputs is asked after the chain and is newer than it: what
   it shows is held to the chain read, never taken for it (`docs/LIVE-36.md`, "Live run 36, second part"). An `OWED:`
   line is what landed after the reading, an object spent whose spender is not read yet, or an output under the
   registry not rebuilt: run it again in a moment (a loop that keeps the folder does, and alarms each line every round).
   An `ALARM:` line names what went to `DIR/gone/` (its spender older than the chain read: never one that may lie just
   past the reading) and what is known from files only. The summary ends "it owes nothing" or "it OWES N". Of a
   bilateral registry, give `--market M.json` (each market traded): an order read from the chain shows its terms' hash
   alone, and its file gets its terms (`template`, what `book` and `buy` read) where they hash to it, in any book the
   market names (no fee, and its fee books); one of terms not known here is said as such, with its price and units.

## 1. A user of a reserve-backed position

**Before entering.**
1. `kpf market risk --reserve FILE --market M.json --committee R.json --price KAS`: who prices the market, with what
   at stake, and what a price moves under the reserve (15.27).
2. `kpf show --object RESERVE.json`: it prints "a statement on it waits N DAA and posts B KAS". Since step 1
   (`docs/DESIGN-STEP1-HARDENING.md`) the scripts take no statement on an object of N below 600 and the tool opens,
   enters and states on none. A reserve of a library made before step 1 is worth nothing. Remember X15: step 1 does
   not make a reserve safe (a leg nobody entered, a mark below nothing, a false call, an owner's own outputs).
3. `kpf book --dir DIR --reserve FILE --market M.json --price-file FEED` for the book (the folder's bilateral orders
   and offered sides are listed with it, each line saying "isolated" or the reserve, and its fee).

**Opening and entering.**
1. `kpf position open --reserve FILE --a YOURKEY --b OWNER-KEY --a-margin KAS --seed FILE --market1 M.json --registry
   R-tx.json` (5 KAS at least). Do not pass `--dispute-period` (accepted, not in the HELP; below 600 refused).
2. A leg: `kpf leg open --position FILE --reserve FILE --seed FILE --market M.json --direction long|short --units N
   --price KAS --key OWNER-KEY [--fee-bps N]` (the owner signs too; N up to 50 in size, two decimals, turned to a
   unit's fee at the entry and rounded toward nothing; below 0 the side behind the reserve pays; its end
   `--fee-days N` or `--fee-until DAA`, 30 days at the most), or `kpf buy --dir DIR --reserve FILE --market M.json --units N
   --price KAS [--fee-bps N] [--pay-max KAS] [--into FILE]` (`--pay-max` bounds what an offer's coins cost: Z6). Without
   `--fee-bps` no offered leg that charges a fee is taken: such rows are shown as NOT TAKEN; `--fee-bps N` takes those
   charging at most N basis points of the price a unit they are taken at.

**Every day.**
1. Watch your own position: `kpf registry sync --dir DIR ... --only YOURKEY`, then `kpf show --object FILE
   --prices FILE` on each file it writes (whether the feed's file serves as `--prices` is unverified). A statement on your position that you did not make is section 6.1.
2. Withdrawing a gain: `kpf position withdraw --position FILE --amount KAS` or a mark (`position mark`), stated, a dispute period.
   A statement of yours stated with `--feed-log FEED` and no `--t0` is of the feed's last reading (HELP 43-44).
3. Leaving: `kpf sell --dir DIR --reserve FILE --market M.json --units N --price KAS | --at-market [--slippage 3]
   --position FILE` (no wait, no committee), or `kpf offer place --position FILE --price KAS` (cancelled by `offer cancel
   --offer FILE`; until you cancel it, it is taken at its price however stale: BO1), or `kpf position hand-over --position
   FILE --to KEY` (both sign), or `kpf leg close --position FILE --leg N --feed-log FEED` (a statement: anyone
   disputes it within its period; then `statement apply --statement FILE`). Every statement is of a time of the members'
   grid (a multiple of 100 DAA): a `--t0` off it is refused, and the script refuses it too (`KpfStmtState`,
   `KpfBiState`); `--feed-log` takes the feed's last reading on it where it is no older than the max delay less 60 DAA
   (with no `--node`, by when the feed read it), else waits for the next (twelve seconds at the most with no `--node`,
   120 DAA with one), or refuses. With a `--node`, a feed whose newest reading is more than 80 DAA old at the node is
   not stated at: the command says so in one line and waits for the next reading on the node's DAA score, two of the
   feed's intervals at the most (the spacing of its log's two newest readings, else 100 DAA), and only then refuses
   ("the feed wrote no reading for N DAA: is it running?"); `--no-wait` refuses at once (live run 36, note 1).
   An entry with no `--t0` is of the last time of the grid no later than its funder's coin: with `--submit` and
   a node the coin is sent just after a time of the grid.
4. Under a silent committee (section 6.5), do not state on a reserve-backed position: a disputed price point that no
   citation answers costs you the whole bond (X14).

**What you cannot do.** Stop your reserve's holder's false liquidation or sale on your position except by disputing it in
time (a stranger states neither since step 1); be paid for a gain the reserve has not got (you are paid as far as that reserve holds: an IOU
waits); move the position to another reserve (no script does: `DESIGN-SHARD-SERVICES.md` review).

## 2. A reserve's holder

**Opening.**
1. `kpf reserve open --market1 M.json --held KAS --lib GENESIS-tx.json --registry REGISTRY-tx.json [--anchor
   FILE] --dispute-period 600 [--bond-bps 1000]`. Below 600 DAA the tool and `KpfResOpen` refuse it (step 1;
   T30 H1). `reserve open` refuses terms the rules do not mean (T23 L4).
2. Hold little (X15). `kpf reserve deposit --reserve FILE --amount KAS` adds.
3. Price X12 yourself until a close is checked on one side: the `--fee-bps` you sign on entries and the spread
   of the loop's `--jobs take` (open row X12). A user's `buy` takes your offered legs that charge a fee only where it
   says `--fee-bps` at or above it. A bid of yours that takes legs with a fee says `--fee-bps N` (turned at the bid's
   price) or `--fee-a-unit KAS` (it was `--fee-max-a-unit`).

**The loop.** One process a reserve; the feed beside it.

```
kpf executor run --dir DIR --reserve RESERVE.json --market M.json --registry R-tx.json --node URL --funder KEY
  --submit --jobs apply,void,lapse,dismiss,notes,expire,liquidate,dispute,take --price-file FEED
  --bond-max KAS --take-max KAS [--watch-bps 50] [--every 10 | --listen [--resync-daa 600]]
```

With `--listen` it keeps one connection: a round where the registry's outputs (the library's copies, its anchors, the
folder's objects) or the funder's coins change, and every `--resync-daa` DAA; nothing is asked between rounds. Duties
that only time brings (an apply after a period, a lapse, an expiry) wait for the slow round, a minute at the most.

What each act does (`reserve_cmds.rs` 564-578): `apply` applies a statement on a position of the reserve that stood its
period; `void` ends one that landed outside its max delay; `lapse` ends a disputed point nobody answered;
`dismiss` ends a dispute that came too late; `notes` applies one ledger note a round to the reserve; `expire` ends an
option leg whose day's leaf is written (X4); `liquidate` liquidates a position below its maintenance at the round's price
(the fee is the loop's; `--bond-max` required); `dispute` disputes a statement on a position of the reserve whose
price is more than `--watch-bps` from the round's (`--bond-max` required, and `--market` with a price); `take`
takes offers worth taking (`--take-max` required); `match` (in the code, `KEEP_DO` 562) matches
crossing orders. `--jobs all` is every job.

**What the loop does since step 1** (`docs/DESIGN-STEP1-HARDENING.md`): `answer` answers at once any disputed
end or row of a statement in `DIR`, yours or another's (a shield of a right point is undone); `dispute` disputes
any statement in `DIR`, on any reserve's position or reserve, whose end or a row is wrong whatever the prices are
(rebuilt with its own prices), and by price those on positions of futures legs of the round's market; `liquidate` liquidates
only positions whose user or reserve's holder the funder is, at a time of the members' grid.

**What the loop does NOT do**:
- It answers no disputed PRICE: a right statement of yours whose price point is disputed is answered by hand with
  a citation (section 6.2), or it lapses at your cost (half of the bond burned since step 1, half to the disputer).
- It stops a lie only where it runs within the lie's period (600 DAA at the least) with a bond of at most
  `--bond-max`: the scripts still apply what nobody disputes (X15 iii, iv by the owner, a mark below nothing, a
  false call: step 4). A gap in the watch is a gap in the reserve (`docs/DESIGN-WHOLE.md` 2.7 b).
- It applies nothing in a round with no price, and applies no statement on the reserve itself: that is yours
  (`statement apply --statement FILE --reserve FILE`).

**Withdraws.** `kpf reserve withdraw --reserve FILE --amount KAS [--leave KAS] --prices FILE --t0 DAA`: a statement, posting
the bond at the rate (1 KAS at least: `KpfStmtState.sil` 206-208), applied after the reserve's period by
`statement apply`. Anyone may dispute it; an unanswered price point costs you the bond (CS8); answer as in 6.2.
A withdraw waits for the reserve's time: entries one a max delay apart lock it out (W3, F103).

**A call** (a reserve that cannot pay). `kpf reserve call --reserve FILE --prices FILE --t0 DAA` (anyone's; bond at
most 100 keeper's fees), then each position `kpf reserve call-close`, then `kpf reserve call-end` (HELP 72). Claims are
paid at a share. A false call closes every position at its prices (CS13): watch for one on your reserve.

**Walking away.** Users sell on the book or leave by statements; their gains wait as IOUs; nobody
answers your disputes (`DESIGN-SHARD-SERVICES.md` review). Close the reserve only after its positions are gone
(no closing command was found in the HELP: unverified).

## 3. The two sides of a bilateral position

**Setting up.**
1. A library and a bilateral registry, once: `kpf library create --form bilateral [--anchors N] [--carrier KAS]` (85 scripts at 7 KAS a
   copy is 98 % of a block: LIVE-34).
2. Orders: `kpf order place --market M.json --direction long|short --units N --price KAS --margin KAS [--counter-margin-bps N]
   [--margin-cap-bps N] [--expiry DAA | --days N] --dispute-period 600 --registry R-tx.json --lib GENESIS-tx.json`. Keep the
   period at 600 or more: at 50 DAA (live run 34) no citation can answer a price, and the other side blocks your
   withdrawals for fees (TW16, P6). Only `order cancel --order FILE` protects an order whose limit went stale (S9).
3. A match by anyone: `kpf order match --long FILE --short FILE [--units N] [--price KAS]`.
4. Or the one entrance: `kpf buy | sell --dir DIR --market M.json --units N --price KAS --margin KAS --registry R-tx.json
   (--lib GENESIS-tx.json | --anchor FILE) [--committee FILE] [--rest]` (no `--reserve`). It takes the folder's offered
   sides whose effective entry crosses (whole, with `--committee`), then meets each resting order that crosses by an
   order of yours AT THAT ORDER'S PRICE, its least fill all of it, and their match at once. Between the two transactions
   (about 6 s each) anyone may match your order first: at no worse a price for you, but the resting order's tip is
   theirs; and where the resting order went first, yours rests until `order cancel`. The command says so and names the
   file. `--rest` places what is left as your order at the limit. Leaving by `buy`/`sell --position` is not built here:
   `offer place` or `position close`.

**Running it.**
- Deposit margin: `kpf position deposit --position FILE --side a|b --amount KAS` (0.2 KAS at least; anyone).
- Withdraw a gain: `kpf position withdraw --position FILE --side a|b --amount KAS --feed-log FEED` (refused before your side cooldown).
- Close alone: `kpf position close --position FILE --side a|b --feed-log FEED`; close by both: `kpf position close --both --position
  FILE --to-a KAS --to-b KAS --key A --key B`.
- Liquidate the other side: `kpf position liquidate --position FILE --side OTHER --feed-log FEED` (your key alone liquidates it).
- At the next reading of the grid: `--next-grid FEED` in place of `--feed-log FEED` (with `--node URL --submit`; of
  `position exit --execute` too): the connection opened and what the statement reads read first, then the next new
  reading of a time of the grid waited for in the log and the statement sent at once; it says the seconds from the
  reading's appearance to the node's acceptance (docs/LIVE-38.md, 3 and 5). One log a market for several markets.
- Hand your side on: the newcomer `kpf position hand-over --position FILE --side a|b --to KEY --price KAS --partial FILE`,
  you `kpf key sign --tx FILE --lib GENESIS --key YOURS --price KAS --node URL --submit` (refused below the
  price: T29-5). It waits for your side cooldown; additions can hold it (T29-8).
- Apply what stood its period: `kpf statement apply --statement FILE` (anyone).
- A typed `--price` is held to the feed's reading; `--force` passes it (T29-4). Do not force.

**The watch.** A statement on your position must be seen and judged within its dispute period.
1. Seeing it: no command finds a statement on a bilateral position (`executor run --position FILE` prints "nothing
   stands on the position" and sends nothing: `bilateral_cmds.rs` 1107-1127). No command: by hand, `kpf node status --object
   POSITION.json` until its output is spent, then the spending transaction's statement file (how that file is
   obtained for a bilateral position is unverified: `registry read --tx FILE --dir DIR` reads objects of reserve-backed positions; whether it
   reads bilateral objects is not checked).
2. Reading it: `kpf executor run --statement FILE --feed-log FEED` prints its kind, side, price, `t0`, bond, the point
   wrong at the price, and the last DAA to dispute (`bilateral_cmds.rs` 1129-1167).
3. Judging it at the statement's own feed reading: the tool judges at the feed's LAST reading (T29-10). No command: by
   hand, find the line of the feed log whose DAA is the statement's `t0` (or the two either side of it) and run
   `kpf executor run --statement FILE --price THAT-PRICE` (a price beyond the tolerance of the statement's own is
   refused unless `--force`). Dispute only where the price is beyond the tolerance by more than two readers of
   one feed reading differ (16 bp: `DESIGN-BILATERAL-REST.md` 5.1).
4. Disputing: `kpf statement dispute --statement FILE --point N` (posts the stater's bond). Where the point is an end or
   a row, answer it wrong yourself at once, `kpf statement answer --statement FILE --at N`: the half of the liar's bond
   goes to whoever answers first (N4). A wrong price point waits for the stater's citation; unanswered for a
   period, `kpf statement lapse --statement FILE` (both bonds back).
5. Letting it pass: a right statement is applied by anyone after its period.

Since step 3, part B (`DESIGN-STEP3-OFFERED.md`, "As built, part B"), the loop does 1 to 5 each round and never exits:
`kpf executor run --dir DIR --keys YOUR-KEY --feed-log M.json=FEED --bond-max KAS --coins 2 --node URL --funder KEY
--submit` (unless `--jobs` says otherwise your own loop runs `keep`, `watch`, `take`, `exits`, `settle`, `merge` and `net`, a delegate's `keep`, `watch` and `exits`; `liquidate`, `offers`, `--reoffer`, `close-both` and `sort` are yours to name; a `--jobs` list is the whole list, so one that names neither `merge` nor `net` turns them off: they make your positions with one counterparty one, and each ends the exit tickets of the positions it takes, which the loop places again). It
judges a price at the feed's line of the statement's own time, 16 basis points beyond the tolerance; it reads the
objects of your folder and their spenders, not the whole registry (keep DIR from each position's birth); a disputed
price of your own statement alarms with the commands to cite it. A delegate given your public keys and a copy of your
folder runs it with `--watch-for YOUR-KEY --begin-from YOUR-DIR` and no key of yours. Where the loop runs `exits` it draws a key of its own, of no side, into `DIR/executor.key.json` (review IR22-3): it states the execution of a ticket where your funder is a side's key, so that a part writes no time and your stop stands on what stays; its bonds and fees move to your funder after each apply. Keep that folder as you keep a key. A statement, a dispute and an
answer pay the node's fee estimate for the time they have (`--fee-rate N` instead; `--fee-max KAS`, 1 KAS unless said).
With `--listen` (in place of `--loop`) the loop keeps one connection and asks the node nothing between rounds: a round
comes where an output it watches changes (your positions, your funder's coins), where the DAA score reaches a time your
folder waits for (a dispute period's end, an offer's expiry, a cooldown), where a file is written into DIR (a position
your trading tool just opened), and `--resync-daa` DAA after the last round that read the chain (a third of the
shortest dispute period you watch at the most: 200 for a period of 600; a larger one is refused unless `--force`). A
duty that fails (a dispute the node refused, a chain not read) is tried again 5 DAA later, the pause doubling to 40
while it fails; a dispute whose copy of `KpfStmtDisputePoint` a waiting transaction holds waits for that one in a
block, within the dispute's time, and is built again; a dispute the node dropped is sent again. Add `--sync-dir DIR2
--sync-registry REGISTRY-tx.json --lib GENESIS-tx.json` to keep a registry's folder (`registry sync`, the Indexer;
`market candles --dir DIR2` draws it) on the same connection: of a bilateral registry (the library of 89), the loop
learns from it each round the positions of your keys that it does not hold (a second match, a taking), each said
"newly watched", and watches them from the next round on. The markets of `--feed-log MARKET=FILE` named by their files
are given to a bilateral registry's folder (the terms of its orders). What that folder owes (what landed after its
reading, a spender not read yet, an output not rebuilt) is an `ALARM` every round until it is read, and a round soon
reads on (5 DAA, the pause doubling to 40 while it owes). The registry's folder takes sixteen chain answers a round
at the most, after your own duties; a folder far behind is read on a round every 5 DAA until it is at the present. The
loop's own reading of the chain (`DIR/watch-cursor.json`) is followed as `registry sync`'s: what a reorganization takes
out is undone to `DIR/undone/` and read again from the new chain, with its new landing (every time the loop waits for is
counted from it again); a lie is disputed as soon as it is read, settled or not; a dispute of yours that a
reorganization removes and the new chain does not take is sent again on its coin, which stands again. `--from-now`
begins the loop's reading at the present (a stopped reading says so every round). What it asked and heard is the line in
`DIR/node-load.txt`, written after each round. Its own liquidations are not waited for: the next rounds see them land,
or kill them past their time; so its disputes past the last time to dispute.
6. A dispute of your own statement: `kpf executor run --statement FILE --feed-log FEED --jobs answer`, or by hand
   `kpf statement answer --statement FILE` (the end or a row); a price asks the committee's price note: section 6.2. You have one
   dispute period from the dispute's landing.
7. A loop: no command (`executor run` is one pass; REST 5.1's `--loop` is not built). By hand: a shell loop that
   runs step 2 to 6 over every statement file every few seconds while the position lives.

## 4. A watcher for others

- **Reserve-backed positions**: `executor run` on a folder of the reserve watched, with `--jobs dispute,apply,lapse,dismiss
  --bond-max KAS --price-file FEED` (section 2's limits apply: one reserve, futures of one market, by price). For
  the rest, by hand: `kpf statement dispute --statement FILE --point N | --prices FILE`; then `kpf statement answer
  --statement FILE --at N` for a wrong end or row (half the stater's bond, a race: `KpfBackedAnswerWithdrawClose` 123-133), or `kpf
  statement lapse --statement FILE` after a period where nobody cited (your bond back and half the stater's, less
  the 5 KAS of a ledger note it carries: `KpfStmtDisputePoint` 178-200).
- **Bilateral positions**: no key of the position is needed to dispute; the bond is the stater's (section 3, the watch).
- **What it pays**: only catches. Where lies lose, none is stated and a watcher is paid nothing
  (`DESIGN-STATEMENT-HARDENING.md` 5). A watcher's pay is arranged outside the scripts.
- **What it costs**: the bond for a life (0.2 KAS at the least; 1.2 KAS on margins of 6 at 10 %: LIVE-34), a
  dispute's fee (3.6 to 4.5 kB), and a dispute answered right loses that bond.

## 5. A committee member

1. Joining: `kpf member join --committee R.json --genesis COMMITTEE.json --member I --amount KAS`; epochs are
   started by anyone with `kpf committee roll --committee R.json`.
2. Signing on a grid: `kpf member run --market M.json --key MEMBER --price-file FEED --node URL [--grid DAA]`
   (signs the time at each whole multiple of the grid; nothing when the source fails).
3. **When asked for a citation.** A disputed price point is answered only by a price note of the statement's own `t0`
   (K2; `KpfStmtAnswerPrice.sil` 232-275). The dispute is the request (form P, `RESEARCH-COMMITTEE-ONCHAIN.md` 9): run
   `kpf member run ... --answer --lib GENESIS-tx.json --epoch-table T.json --committee R.json --submit`, and the loop
   posts the signature it kept of that `t0` on chain, from a coin of the member's own key (keep a few coins there; at most
   `--post-max` KAS a day), rolls the committee where no epoch table covers the present, and never posts a second price
   (its journal of posts beside the key, and the chain). By hand: `kpf price post --signed-price FILE --key MEMBER --node
   URL --submit`. The journal beside the key refuses a second price for a time it signed: keep it, or a restart is proof
   against you (`member forfeit`). Anyone then writes the price note from the posts: a loop does it by itself;
   `kpf price posts --market M.json --t0 T0 --epoch-table T.json --node URL` lists them, and `kpf price write
   --from-chain --market M.json --lib GENESIS-tx.json --t0 T0 --epoch-table T.json` writes it (6.1 kB, 20 s with its
   block: LIVE-26).
4. **What refusing does.** It cannot be charged (K2). With a third of the weight it is a silence: on a reserve-backed
   position the stater loses its whole bond, half to the disputer and half burned (step 1; it went through the
   copy to the fee pool that pays the members: K1); on a bilateral position both bonds come
   back and the stater waits two lives. A time not attested within one or two epochs is never answerable (17.8g D4).
5. **A charge.** `kpf legacy c-watch --me MEMBERKEY --scan DIR --node URL` raises a held member and a charge against your
   key (`DESIGN-COMMITTEE.md` 5a). A charge does not stop you signing. Answer a contest within its round (12 h)
   with judge stake aged before the charge and at least 1.25 times the contest: `kpf charge answer --dispute
   D.json --charge C.json --side yes --stake ST.json --key OWNER --committee R.json --member I`; then
   `charge decide` and `charge settle`. An unanswered contest is a verdict against you (C5-F1).
6. **Leaving**: `kpf member leave --committee R.json --member I --key MEMBER` (released after the epoch and the
   unbonding time, 2 h: `DESIGN-COMMITTEE.md` 6), then `kpf member withdraw --exit E.json`. A held unbonding stake is not withdrawn.
7. **The fees**: `kpf fees sweep --lib GENESIS-tx.json --node URL --funder KEY`, `kpf fees pay ... --epoch-table
   T.json --signed-price FILE...` (the sender keeps a twentieth of each).

## 6. Incidents

Each: how it is noticed, the clock, the act, what is lost if late.

### 6.1 A false statement seen on one's position

- **Noticed**: reserve-backed, `kpf registry sync ... --only YOURKEY` then `kpf show --object STATEMENT.json --prices
  FILE`; the loop's line "not applied by this loop" on its own reserve's positions. Bilateral: section 3, the watch.
- **Clock**: the dispute must land by `t0` + max delay + period (`KpfStmtDisputePoint.sil` 132-138): at 100 and 600 DAA,
  70 s after `t0`. A dispute takes about 4 s to land; keep 100 DAA in hand (T22 B2). **X15 (i): a position with a
  period of nothing gives no clock at all.**
- **Act**: dispute its first wrong point (`statement dispute --statement FILE --point N` or `--prices FILE`). A wrong end or row: answer it wrong at once
  yourself (`statement answer --at N`). A wrong price: wait one period for the stater's citation, then
  `statement lapse`.
- **Lost if late**: reserve-backed, what the statement says: the position's coins, and the reserve pays its ledger notes
  (X13); bilateral, all your margin (T29-9). Nothing applied is undone by any script.

### 6.2 A statement of one's own disputed

- **Noticed**: `kpf show --object STATEMENT.json` or `kpf executor run --statement FILE` ("disputed at its point
  N"); the loop does not tell you and does not answer (K1).
- **Clock**: one dispute period from the dispute's landing; then the point is anyone's to lapse (`KpfStmtDisputePoint.sil`
  161-162). A citation took about 40 s on a node (LIVE-26): below a period of 60 s there is no time.
- **Act**: a point that is computed (the end, a row): `kpf statement answer --statement FILE` (or `--jobs answer` of
  `executor run`). A price point: members sign the `t0` (section 5, step 3); `kpf
  price write --statement FILE --market M.json --epoch-table1 T.json --signed-price1 ...`; then `kpf statement answer
  --statement FILE --price-note PRICE-NOTE.json --seed RESERVE-SEED` (reserve-backed; `--seed` opens the reserve's id, `reserve_cmds.rs` 3756) or
  `kpf statement answer --statement FILE --price-note PRICE-NOTE.json --node URL`.
- **Lost if late**: reserve-backed, the whole bond (half to the disputer, half burned: X14), and you state again
  for another bond; bilateral, both bonds back, but your side cooldown is written two lives on (260 s at 600 DAA).

### 6.3 A counterparty that will not sign

- **Noticed**: a `position close --both` or a partly signed `position hand-over` that never comes back; an owner that does not sign an
  entry.
- **Clock**: none forces you; your own statements wait for your side cooldown (two lives after your last statement).
- **Act**, bilateral position: close alone (`position close --feed-log FEED`: a bond and a dispute period), withdraw your gain
  (`position withdraw`), or hand your side to a newcomer (`position hand-over` and `key sign`: the other side is not asked; it can
  hold this by additions every half max delay, T29-8: have the newcomer sign again at once after each addition).
  Reserve-backed: you close alone (`leg close`), sell (`sell`, `offer place`), or hand on (`position hand-over`); without the
  owner's signature no leg enters.
- **Lost**: time and fees; under a silent committee every priced exit is held (6.5).

### 6.4 A reserve that looks drained (X15)

- **Noticed**: `kpf show --object RESERVE.json` holds less than its positions' gains; IOUs unpaid;
  the loop takes nothing.
- **What to check**, in `DIR` after `registry sync`: a withdrawal (kind 5) stated on the reserve by a key not its owner's
  (X15 ii; disputable in the reserve's period); statements on positions whose `show` says a period below the
  reserve's, especially of nothing (X15 i); ledger notes applied at the reserve (`reserve apply-note`) that were written on positions
  of another reserve (H1); withdrawals or marks that wrote legs no entry made (X15 iii, T30 H3); liquidations by strangers that
  paid themselves (X15 iv).
- **What can be done**: dispute whatever still stands within its period (`statement dispute`); stop funding the
  reserve; tell its users to leave by the book, which asks nothing of the reserve.
- **What cannot**: undo an applied statement or an applied ledger note; dispute a statement whose period was nothing; get
  back what was paid. No script restores a reserve.
- **Lost**: what it held.

### 6.5 A committee that does not answer

- **Noticed**: `kpf price check --market M.json --epoch-table T.json --signed-price ...` finds no quorum;
  `price write` cannot be made; statements' price points lapse.
- **Clock**: each disputed price point lapses one period after its dispute.
- **Act**: use the exits that ask no price: reserve-backed, `sell`, `offer place`, `position hand-over`; bilateral, `position hand-over`,
  `position close --both`. Do not state on a reserve-backed position (each lapse costs the whole bond: X14). No statement of "no price
  since S" exists (LIMITS 3a, not built): a silence that lasts holds every priced exit for as long as it lasts.
- **Lost**: bonds on reserve-backed positions; time; a loser is not liquidated meanwhile, so a winner's gain beyond the loser's margin
  can be lost (`DESIGN-COMMITTEE.md` 7).

### 6.6 A transaction that waits at the node (live run 34)

- **Noticed**: the command reports no acceptance; `kpf node status --object FILE` says the object is not live;
  LIVE-34 saw a placement wait more than a minute, cause not understood.
- **Clock**: a statement must land within its max delay of `t0` (100 DAA, 10 s), or anyone voids it for
  half its bond, the other half burned (`statement void`). Since 3 December 2026, on a bilateral position one that
  landed late (not ahead) and within twice its life (2,600 DAA at the testnet's terms) gives you the bond back less
  0.1 KAS to whoever voids it and a quarter of the rest to the other side's margin in the position (the one your
  lateness held up): of a bond of 4 KAS, 2.925 back and 0.975 to the other side; void it yourself and the 0.1 KAS is
  yours too. Your side cooldown stays written. A dispute must land before `t0` + max delay +
  period, or it is dismissed and its bond split (LIVE-26: of 6 KAS, 1.5 to who dismissed, 1.5 to the stater, 3
  to the copy; since review T31-5 those 3 are burned).
- **Act**: do not send the same thing again by hand: the tool sends again only where its try sent nothing, three
  times (`lib.rs` 472-512). A bilateral statement sent with `--submit` and a node is waited for until its time and max
  delay; where it has not landed by then the tool kills it (a coin of its funding spent back to you, so that nobody can
  land it later, when it is void against you). Otherwise kill it yourself once its time has passed: `kpf statement
  kill --statement FILE --funder KEY --node URL --submit` (its transaction is the `-tx.json` beside the file; a node
  that still holds it waiting refuses the kill until it drops it). A statement that missed its max delay is stated
  again with a fresh `t0` once your side cooldown allows. A dispute that cannot land in time cannot be saved.
- **Lost**: half a statement's bond; a dismissed dispute's bond; the position to an undisputed lie.

### 6.7 A key thought leaked

- **Noticed**: by hand: spends you did not make (`kpf node utxos --key FILE`; `registry sync --only YOURKEY`).
- **Clock**: the thief's first transaction; nothing waits for you.
- **Act**: `kpf key create --name NEW`. Plain coins: `kpf key send --to NEWKEY --amount KAS --funder OLD`. Reserve-backed position:
  `kpf position hand-over --position FILE --to NEWKEY` (both keys yours); end offers and bids (`offer cancel`, `bid cancel`).
  Bilateral position: `kpf position hand-over` to the new key, from your side cooldown; end orders (`order cancel`). A reserve: no command
  changes a reserve's holder (none found in the HELP); `reserve withdraw` is a statement with a period, and the thief's
  withdraw with the same key is the rule's. A member's key: `member leave` at once; the thief can sign two prices
  and have nine tenths of the stake burned (`member forfeit`). Retire the old key file.
- **Lost**: whatever the key moves before you do: coins at once; a reserve's coins by a race of withdraws; a member's
  stake by a forfeit.
