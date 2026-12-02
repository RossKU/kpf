# KPF runbook (testnet-10 only; 2 December 2026)

**This is the testnet's runbook. Nothing here is for a mainnet, and the tool refuses one** (HELP of
`crates/kpf-cli/src/lib.rs`, line 22; the commands of two, `twocmds.rs` 118-122).

**As built, a shard holds nothing of worth.** Anyone can empty any shard of a registry at no risk, whatever its
owner watches: an account opened with a seed of its own and a dispute period of nothing states a note that the
shard pays, and it settles at once (`ARCHITECTURE-CLEARING.md` open row X15, critical; shown by
`crates/kpf-protocol/tests/auditT30_statements.rs`). Put in a shard only what you are ready to lose until the
corrections of `docs/THREAT_MODEL-WHOLE.md` 6 (a) are built.

**An account of two only with a counterparty you control**, until T29-8 (additions hold a hand-over) and
T29-10 (the watch judges at the last tick) are closed (`DESIGN-BILATERAL-STEP2.md` 14, 15).

What an operator does, as steps with the commands that exist. Every command named here is in the HELP of
`lib.rs` or of `twocmds.rs`, or in the dispatch of `lib.rs` 564-831; flags are as the HELP gives them. Where no
command does a step, it says "no command: by hand" and what that means. The threats behind each step are in
`docs/THREAT_MODEL-WHOLE.md` (row numbers such as CS1, TW5).

Common to every command: `--funder KEY` (who signs and pays), `--node ws://HOST:PORT` (no default node) or
`--funding FILE`, `--submit` (without it nothing is sent), `--out-dir DIR`. The chain's clock is the DAA score,
about 10 a second (`DESIGN-COMMITTEE.md` 6). Many commands in a row: `kpf shell` keeps one process and one
connection (a command alone spends most of its seconds starting: `lib.rs` 459-463).

## 0. Before anything

1. A key: `kpf keygen --name NAME` (written to `~/.kpf/keys/NAME.json` with owner-only permissions, refused inside
   a git tree; the secret is never taken on the command line: `keys.rs` 1-5, 42-46). Keep one key per role.
2. Coins: `kpf utxos --key FILE`; the chain's time: `kpf daa --node URL` (`--follow MS` to watch it).
3. The feed, if you will state, dispute or step at a price: `python tools/feed/xag_kas.py --out FILE --tick 20
   --node URL` (venues Binance and Hyperliquid, nothing written where they are 3 % apart: `xag_kas.py` 34-44,
   131-138). Its file is what `--tick-log` and `--price-file` read (unverified that one file serves both; live
   runs 27 and 34 used it so).
4. The library and registry you are given: `kpf lib-check --lib GENESIS-tx.json --registry REGISTRY-tx.json`
   (a genesis that wrote one output more makes every object anybody's: F4); `kpf lib-status ... --node URL`.
5. Your folder of the chain: `kpf registry-sync --dir DIR --lib GENESIS-tx.json --registry REGISTRY-tx.json
   --node URL [--only YOURKEY]`; a folder begun from another's: `--begin-from OTHERDIR` (nothing of it believed:
   15.24a). A node keeps about a day and a half; after two days away, `--from-now` (15.24a).

## 1. A user of a covered account

**Before entering.**
1. `kpf board-risk --shard FILE --market M.json --committee R.json --price KAS`: who prices the market, with what
   at stake, and what a price moves under the shard (15.27).
2. `kpf acct-show --object SHARD.json`: it prints "a statement on it waits N DAA and posts B KAS". Since step 1
   (`docs/DESIGN-STEP1-HARDENING.md`) the scripts take no statement on an object of N below 600 and the tool opens,
   enters and states on none. A shard of a library made before step 1 is worth nothing. Remember X15: step 1 does
   not make a shard safe (a leg nobody entered, a mark below nothing, a false call, an owner's own outputs).
3. `kpf book --dir DIR --shard FILE --market M.json --price-file FEED` for the board.

**Opening and entering.**
1. `kpf acct-open --shard FILE --a YOURKEY --b OWNER-KEY --a-margin KAS --seed FILE --market1 M.json --registry
   R-tx.json` (5 KAS at least). Do not pass `--dispute-daa` (accepted, not in the HELP; below 600 refused).
2. A leg: `kpf acct-enter --account FILE --shard FILE --seed FILE --market M.json --dir long|short --units N
   --price KAS --key OWNER-KEY [--fee-bps N]` (the owner signs too), or `kpf buy --dir DIR --shard FILE --market
   M.json --units N --limit KAS [--pay-max KAS] [--into FILE]` (`--pay-max` bounds what an offer's coins cost: Z6).

**Every day.**
1. Watch your own account: `kpf registry-sync --dir DIR ... --only YOURKEY`, then `kpf acct-show --object FILE
   --prices FILE` on each file it writes (whether the feed's file serves as `--prices` is unverified). A statement on your account that you did not make is section 6.1.
2. Taking a gain: `kpf acct-take --account FILE --amount KAS` or a mark (`acct-mark`), stated, a dispute period.
   A statement of yours stated with `--tick-log FEED` and no `--t0` is of the feed's last tick (HELP 43-44).
3. Leaving: `kpf sell --dir DIR --shard FILE --market M.json --units N --limit KAS | --at-market [--slippage 3]
   --account FILE` (no wait, no committee), or `kpf acct-offer --account FILE --price KAS` (ended by `offer-off
   --offer FILE`; until you end it, it is taken at its price however stale: BO1), or `kpf acct-pass --account
   FILE --to KEY` (both sign), or `kpf acct-leave --account FILE --leg N --tick-log FEED` (a statement: anyone
   disputes it within its period; then `stated-settle --stated FILE`). Every statement is of a time of the members'
   grid (a multiple of 100 DAA): a `--t0` off it is refused, and the script refuses it too (`KpfTChange`,
   `KpfTChange2`); `--tick-log` takes the feed's last tick on it where it is no older than the lateness less 60 DAA
   (with no `--node`, by when the feed read it), else waits twelve seconds at the most for the next, or refuses.
   An entry with no `--t0` is of the last time of the grid no later than its funder's coin: with `--submit` and
   a node the coin is sent just after a time of the grid.
4. Under a silent committee (section 6.5), do not state on a covered account: a disputed price point that no
   citation answers costs you the whole bond (X14).

**What you cannot do.** Stop your shard's owner's false step or sale on your account except by disputing it in
time (a stranger states neither since step 1); be paid for a gain the shard has not got (a note of the rest
waits); move the account to another shard (no script does: `DESIGN-SHARD-SERVICES.md` review).

## 2. A shard's owner

**Opening.**
1. `kpf shard-open --market1 M.json --held KAS --lib GENESIS-tx.json --registry REGISTRY-tx.json [--anchor
   FILE] --dispute-daa 600 [--bond-bps 1000]`. Below 600 DAA the tool and `KpfTShardOpen` refuse it (step 1;
   T30 H1). `shard-open` refuses terms the rules do not mean (T23 L4).
2. Hold little (X15). `kpf shard-fund --shard FILE --amount KAS` adds.
3. Price X12 yourself until a leaving is checked on one side: the `--fee-bps` you sign on entries and the spread
   of the loop's `--do take` (open row X12).

**The loop.** One process a shard; the feed beside it.

```
kpf exec-accounts --dir DIR --shard SHARD.json --market M.json --registry R-tx.json --node URL --funder KEY
  --submit --do settle,late,lapse,dismiss,notes,days,liq,dispute,take --price-file FEED
  --bond-max KAS --take-max KAS [--watch-bps 50] [--every 10]
```

What each act does (`acmds.rs` 564-578): `settle` applies a statement on an account of the shard that stood its
period; `late` ends one that landed outside its lateness; `lapse` ends a disputed point nobody answered;
`dismiss` ends a dispute that came too late; `notes` applies one note a round to the shard; `days` ends an
option leg whose day's leaf is written (X4); `liq` steps an account below its maintenance at the round's price
(the fee is the loop's; `--bond-max` required); `dispute` disputes a statement on an account of the shard whose
price is more than `--watch-bps` from the round's (`--bond-max` required, and `--market` with a price); `take`
takes offers worth taking (`--take-max` required); `meet` (in the code, `KEEP_DO` 562, not in the HELP) meets
crossing orders. `--do all` is every act.

**What the loop does since step 1** (`docs/DESIGN-STEP1-HARDENING.md`): `answer` answers at once any disputed
end or row of a statement in `DIR`, yours or another's (a shield of a right point is undone); `dispute` disputes
any statement in `DIR`, on any shard's account or shard, whose end or a row is wrong whatever the prices are
(rebuilt with its own prices), and by price those on accounts of futures legs of the round's market; `liq` steps
only accounts whose user or shard's owner the funder is, at a time of the members' grid.

**What the loop does NOT do**:
- It answers no disputed PRICE: a right statement of yours whose price point is disputed is answered by hand with
  a citation (section 6.2), or it lapses at your cost (half of the bond burned since step 1, half to the disputer).
- It stops a lie only where it runs within the lie's period (600 DAA at the least) with a bond of at most
  `--bond-max`: the scripts still apply what nobody disputes (X15 iii, iv by the owner, a mark below nothing, a
  false call: step 4). A gap in the watch is a gap in the shard (`docs/DESIGN-WHOLE.md` 2.7 b).
- It applies nothing in a round with no price, and applies no statement on the shard itself: that is yours
  (`stated-settle --stated FILE --shard FILE`).

**Draws.** `kpf shard-draw --shard FILE --amount KAS [--keep KAS] --prices FILE --t0 DAA`: a statement, posting
the bond at the rate (1 KAS at least: `KpfTChange.sil` 206-208), applied after the shard's period by
`stated-settle`. Anyone may dispute it; an unanswered price point costs you the bond (CS8); answer as in 6.2.
A draw waits for the shard's time: entries one a lateness apart lock it out (W3, F103).

**A call** (a shard that cannot pay). `kpf shard-call --shard FILE --prices FILE --t0 DAA` (anyone's; bond at
most 100 keeper's fees), then each account `kpf acct-call-step`, then `kpf shard-call-end` (HELP 72). Claims are
paid at a share. A false call steps every account at its prices (CS13): watch for one on your shard.

**Walking away.** Users sell on the board or leave by statements; their gains wait as notes of the rest; nobody
answers your disputes (`DESIGN-SHARD-SERVICES.md` review). Close the shard only after its accounts are gone
(no closing command was found in the HELP: unverified).

## 3. The two sides of an account of two (a build with the cargo feature `two`)

**Setting up.**
1. A library and a registry of two, once: `kpf two-lib [--anchors N] [--script-value KAS]` (85 scripts at 7 KAS a
   copy is 98 % of a block: LIVE-34).
2. Orders: `kpf two-order --market M.json --way long|short --units N --limit KAS --margin KAS [--ask-bps N]
   [--keep-bps N] [--end DAA | --days N] --dispute-daa 600 --registry R-tx.json --lib GENESIS-tx.json`. Keep the
   period at 600 or more: at 50 DAA (live run 34) no citation can answer a price, and the other side blocks your
   takes for fees (TW16, P6). Only `two-off --order FILE` protects an order whose limit went stale (S9).
3. A match by anyone: `kpf two-match --long FILE --short FILE [--units N] [--price KAS]`.

**Running it.**
- Add margin: `kpf two-add --account FILE --side a|b --amount KAS` (0.2 KAS at least; anyone).
- Take a gain: `kpf two-take --account FILE --side a|b --amount KAS --tick-log FEED` (refused before your time).
- Close alone: `kpf two-leave --account FILE --side a|b --tick-log FEED`; close by both: `kpf two-close --account
  FILE --to-a KAS --to-b KAS --key A --key B`.
- Step the other side: `kpf two-liq --account FILE --side OTHER --tick-log FEED` (your key alone steps it).
- Hand your side on: the newcomer `kpf two-pass --account FILE --side a|b --to KEY --price KAS --partial FILE`,
  you `kpf two-cosign --tx FILE --lib GENESIS --key YOURS --price KAS --node URL --submit` (refused below the
  price: T29-5). It waits for your own time; additions can hold it (T29-8).
- Apply what stood its period: `kpf two-settle --stated FILE` (anyone).
- A typed `--price` is held to the feed's tick; `--force` passes it (T29-4). Do not force.

**The watch.** A statement on your account must be seen and judged within its dispute period.
1. Seeing it: no command finds a statement on an account of two (`two-watch --account FILE` prints "nothing
   stands on the account" and sends nothing: `twocmds.rs` 1107-1127). No command: by hand, `kpf status --object
   ACCOUNT.json` until its output is spent, then the spending transaction's statement file (how that file is
   obtained for an account of two is unverified: `acct-read --tx FILE --dir DIR` reads covered objects; whether it
   reads objects of two is not checked).
2. Reading it: `kpf two-watch --stated FILE --tick-log FEED` prints its kind, side, price, `t0`, bond, the point
   wrong at the price, and the last DAA to dispute (`twocmds.rs` 1129-1167).
3. Judging it at the statement's own tick: the tool judges at the feed's LAST tick (T29-10). No command: by
   hand, find the line of the tick log whose DAA is the statement's `t0` (or the two either side of it) and run
   `kpf two-watch --stated FILE --price THAT-PRICE` (a price beyond the tolerance of the statement's own is
   refused unless `--force`). Dispute only where the price is beyond the tolerance by more than two readers of
   one tick differ (16 bp: `DESIGN-BILATERAL-REST.md` 5.1).
4. Disputing: `kpf two-dispute --stated FILE --point N` (posts the claimer's bond). Where the point is an end or
   a row, answer it wrong yourself at once, `kpf two-answer --stated FILE --at N`: the half of the liar's bond
   goes to whoever answers first (N4). A wrong price point waits for the claimer's citation; unanswered for a
   period, `kpf two-lapse --stated FILE` (both bonds back).
5. Letting it pass: a right statement is applied by anyone after its period.
6. A dispute of your own statement: `kpf two-watch --stated FILE --tick-log FEED --do answer`, or by hand
   `kpf two-answer --stated FILE` (the end or a row); a price asks the committee's note: section 6.2. You have one
   dispute period from the dispute's landing.
7. A loop: no command (`two-watch` is one pass; REST 5.1's `--loop` is not built). By hand: a shell loop that
   runs step 2 to 6 over every statement file every few seconds while the account lives.

## 4. A watcher for others

- **Covered**: `exec-accounts` on a folder of the shard watched, with `--do dispute,settle,lapse,dismiss
  --bond-max KAS --price-file FEED` (section 2's limits apply: one shard, futures of one market, by price). For
  the rest, by hand: `kpf stated-dispute --stated FILE --point N | --prices FILE`; then `kpf stated-answer
  --stated FILE --at N` for a wrong end or row (half the claimer's bond, a race: `KpfTCEnd` 123-133), or `kpf
  stated-lapse --stated FILE` after a period where nobody cited (your bond back and half the claimer's, less
  the 5 KAS of a note it carries: `KpfTPoint` 178-200).
- **Two**: no key of the account is needed to dispute; the bond is the claimer's (section 3, the watch).
- **What it pays**: only catches. Where lies lose, none is stated and a watcher is paid nothing
  (`DESIGN-STATEMENT-HARDENING.md` 5). A watcher's pay is arranged outside the scripts.
- **What it costs**: the bond for a life (0.2 KAS at the least; 1.2 KAS on margins of 6 at 10 %: LIVE-34), a
  dispute's fee (3.6 to 4.5 kB), and a dispute answered right loses that bond.

## 5. A committee member

1. Joining: `kpf committee-join --committee R.json --genesis COMMITTEE.json --member I --amount KAS`; epochs are
   started by anyone with `kpf committee-roll --committee R.json`.
2. Signing on a grid: `kpf member-run --market M.json --key MEMBER --price-file FEED --node URL [--grid DAA]`
   (signs the time at each whole multiple of the grid; nothing when the source fails).
3. **When asked for a citation.** A disputed price point is answered only by a note of the statement's own `t0`
   (K2; `KpfTStepPrice.sil` 232-275). No command delivers the request: by hand, whoever needs the note asks the
   members off chain (`DESIGN-COMMITTEE.md` 7: "seats publish ticks off chain"). Read the feed at that `t0`, then
   `kpf price-sign --market M.json --price P --t0 T0 --key MEMBER --out TICK.json` and hand TICK.json over. The
   journal beside the key refuses a second price for a time it signed: keep it, or a restart is proof against you
   (`member-forfeit`). Anyone then writes the note: `kpf note-write --stated FILE --market M.json --epoch-table1
   T.json --signed-price1 TICK.json...` (6.1 kB, 20 s with its block: LIVE-26).
4. **What refusing does.** It cannot be charged (K2). With a third of the weight it is a silence: on a covered
   account the stater loses its whole bond, half to the disputer and half burned (step 1; it went through the
   copy to the fee pool that pays the members: K1); on an account of two both bonds come
   back and the stater waits two lives. A time not attested within one or two epochs is never answerable (17.8g D4).
5. **A charge.** `kpf c-watch --me MEMBERKEY --scan DIR --node URL` raises a held seat and a charge against your
   key (`DESIGN-COMMITTEE.md` 5a). A charge does not stop you signing. Answer a contest within its round (12 h)
   with judge stake aged before the charge and at least 1.25 times the contest: `kpf charge-answer --dispute
   D.json --charge C.json --side yes --stake ST.json --key OWNER --committee R.json --member I`; then
   `charge-decide` and `charge-settle`. An unanswered contest is a verdict against you (C5-F1).
6. **Leaving**: `kpf committee-leave --committee R.json --member I --key MEMBER` (released after the epoch and the
   exit time, 2 h: `DESIGN-COMMITTEE.md` 6), then `kpf exit-withdraw --exit E.json`. A held exit is not withdrawn.
7. **The fees**: `kpf fee-sweep --lib GENESIS-tx.json --node URL --funder KEY`, `kpf fee-pay ... --epoch-table
   T.json --signed-price FILE...` (the sender keeps a twentieth of each).

## 6. Incidents

Each: how it is noticed, the clock, the act, what is lost if late.

### 6.1 A false statement seen on one's account

- **Noticed**: covered, `kpf registry-sync ... --only YOURKEY` then `kpf acct-show --object STATED.json --prices
  FILE`; the loop's line "not applied by this loop" on its own shard's accounts. Two: section 3, the watch.
- **Clock**: the dispute must land by `t0` + lateness + period (`KpfTPoint.sil` 132-138): at 100 and 600 DAA,
  70 s after `t0`. A dispute takes about 4 s to land; keep 100 DAA in hand (T22 B2). **X15 (i): an account with a
  period of nothing gives no clock at all.**
- **Act**: dispute its first wrong point (`stated-dispute --stated FILE --point N` or `--prices FILE`;
  `two-dispute --stated FILE --point N`). A wrong end or row: answer it wrong at once yourself (`stated-answer
  --at N`, `two-answer --at N`). A wrong price: wait one period for the claimer's citation, then `stated-lapse`
  or `two-lapse`.
- **Lost if late**: covered, what the statement says: the account's coins, and the shard pays its notes (X13);
  two, all your margin (T29-9). Nothing settled is undone by any script.

### 6.2 A statement of one's own disputed

- **Noticed**: `kpf acct-show --object STATED.json` or `kpf two-watch --stated FILE` ("disputed at its point
  N"); the loop does not tell you and does not answer (K1).
- **Clock**: one dispute period from the dispute's landing; then the point is anyone's to lapse (`KpfTPoint.sil`
  161-162). A citation took about 40 s on a node (LIVE-26): below a period of 60 s there is no time.
- **Act**: a point that is computed (the end, a row): `kpf stated-answer --stated FILE` or `kpf two-answer
  --stated FILE` (or `--do answer` of `two-watch`). A price point: members sign the `t0` (section 5, step 3); `kpf
  note-write --stated FILE --market M.json --epoch-table1 T.json --signed-price1 ...`; then `kpf stated-answer
  --stated FILE --note NOTE.json --seed SHARD-SEED` (covered; `--seed` opens the shard's id, `acmds.rs` 3756) or
  `kpf two-answer --stated FILE --note NOTE.json --node URL`.
- **Lost if late**: covered, the whole bond (half to the disputer, half burned: X14), and you state again
  for another bond; two, both bonds back, but your time is written two lives on (260 s at 600 DAA).

### 6.3 A counterparty that will not sign

- **Noticed**: a `two-close` or a partly signed `two-pass` that never comes back; an owner that does not sign an
  entry.
- **Clock**: none forces you; your own statements wait for your time (two lives after your last statement).
- **Act**, account of two: close alone (`two-leave --tick-log FEED`: a bond and a dispute period), take your gain
  (`two-take`), or hand your side to a newcomer (`two-pass` and `two-cosign`: the other side is not asked; it can
  hold this by additions every half lateness, T29-8: have the newcomer sign again at once after each addition).
  Covered: you leave alone (`acct-leave`), sell (`sell`, `acct-offer`), or hand on (`acct-pass`); without the
  owner's signature no leg enters.
- **Lost**: time and fees; under a silent committee every priced exit is held (6.5).

### 6.4 A shard that looks drained (X15)

- **Noticed**: `kpf acct-show --object SHARD.json` holds less than its accounts' gains; notes of the rest unpaid;
  the loop takes nothing.
- **What to check**, in `DIR` after `registry-sync`: a draw (kind 5) stated on the shard by a key not its owner's
  (X15 ii; disputable in the shard's period); statements on accounts whose `acct-show` says a period below the
  shard's, especially of nothing (X15 i); notes applied at the shard (`shard-note`) that were written on accounts
  of another shard (H1); takes or marks that wrote legs no entry made (X15 iii, T30 H3); steps by strangers that
  paid themselves (X15 iv).
- **What can be done**: dispute whatever still stands within its period (`stated-dispute`); stop funding the
  shard; tell its users to leave by the board, which asks nothing of the shard.
- **What cannot**: undo a settled statement or an applied note; dispute a statement whose period was nothing; get
  back what was paid. No script restores a shard.
- **Lost**: what it held.

### 6.5 A committee that does not answer

- **Noticed**: `kpf price-check --market M.json --epoch-table T.json --signed-price ...` finds no quorum;
  `note-write` cannot be made; statements' price points lapse.
- **Clock**: each disputed price point lapses one period after its dispute.
- **Act**: use the exits that ask no price: covered, `sell`, `acct-offer`, `acct-pass`; two, `two-pass`,
  `two-close`. Do not state on a covered account (each lapse costs the whole bond: X14). No claim of "no price
  since S" exists (LIMITS 3a, not built): a silence that lasts holds every priced exit for as long as it lasts.
- **Lost**: covered bonds; time; a loser is not stepped meanwhile, so a winner's gain beyond the loser's margin
  can be lost (`DESIGN-COMMITTEE.md` 7).

### 6.6 A transaction that waits at the node (live run 34)

- **Noticed**: the command reports no acceptance; `kpf status --object FILE` says the object is not live;
  LIVE-34 saw a placement wait more than a minute, cause not understood.
- **Clock**: a statement must land within its lateness of `t0` (100 DAA, 10 s), or anyone ends it as late for
  half its bond, the other half burned (`two-late`, `stated-late`); a dispute must land before `t0` + lateness +
  period, or it is dismissed and its bond split (LIVE-26: of 6 KAS, 1.5 to who dismissed, 1.5 to the claimer, 3
  to the copy; since review T31-5 those 3 are burned).
- **Act**: do not send the same thing again by hand: the tool sends again only where its try sent nothing, three
  times (`lib.rs` 472-512). A statement that missed its lateness is stated again with a fresh `t0` once your time
  allows. A dispute that cannot land in time cannot be saved.
- **Lost**: half a statement's bond; a dismissed dispute's bond; the account to an undisputed lie.

### 6.7 A key thought leaked

- **Noticed**: by hand: spends you did not make (`kpf utxos --key FILE`; `registry-sync --only YOURKEY`).
- **Clock**: the thief's first transaction; nothing waits for you.
- **Act**: `kpf keygen --name NEW`. Plain coins: `kpf send --to NEWKEY --amount KAS --funder OLD`. Covered account:
  `kpf acct-pass --account FILE --to NEWKEY` (both keys yours); end offers and bids (`offer-off`, `bid-off`).
  Account of two: `kpf two-pass` to the new key, from your side's time; end orders (`two-off`). A shard: no command
  changes a shard's owner (none found in the HELP); `shard-draw` is a statement with a period, and the thief's
  draw with the same key is the rule's. A member's key: `committee-leave` at once; the thief can sign two prices
  and have nine tenths of the stake burned (`member-forfeit`). Retire the old key file.
- **Lost**: whatever the key moves before you do: coins at once; a shard's reserve by a race of draws; a seat's
  stake by a forfeit.
