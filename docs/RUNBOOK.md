# KPF runbook (testnet-10 only; 11 December 2026)

> The 171-byte family this page once described as live (side A always in the position, side B always behind a reserve)
> moved to `contracts/legacy/` on 7 December 2026 by the founder's decision; nothing of it is live (`docs/PRINCIPLES.md`).
> Every command and flag of it answers one `REFUSED:` line (`kpf help`, "THE 171-BYTE FAMILY IS LEGACY"). Three kinds of
> position stand: both margins in the position (183 bytes); one side in the position and one behind its own reserve; both
> sides behind their own reserves (these two of 249 bytes). One verb serves every kind: the kind is read from the file.

**This is the testnet's runbook. Nothing here is for a mainnet, and the tool refuses one** (the first lines of the HELP in
`crates/kpf-cli/src/lib.rs`; `opts` of `bilateral_cmds.rs`, `net_of` of `either_cmds.rs`).

**As built, a reserve promises what it holds free and no more.** A note that asks more than the reserve holds free of its
floors and its claims calls it: its legs' floors are paid at once, the rest is a claim, and every claim is paid one share.
Its owner can pay all it holds free to anyone by an entry far from the market and a true close (`docs/DESIGN-IR-CORRECTIONS.md`
section 6; the tool says these LIMITS before every entry). Nobody states anything on a reserve (its dispute period is
nothing), so nobody can state a withdrawal of it: the open row X15 of `ARCHITECTURE.md` is of the 171 family's reserve,
now legacy. Put in a reserve only what you are ready to lose.

**A position only with a counterparty you control**, until T29-8 (additions hold a hand-over; narrowed, not closed: a
side offered by a note is not held by them) is closed (`DESIGN-BILATERAL-STEP2.md` 14, 15; `DESIGN-STEP3-OFFERED.md` 9).
T29-10 (judging at the last feed reading) is closed in the loop, not in the one pass `executor run --statement`.

**One binary, one entrance** (`DESIGN-SWITCHES.md` Part A). Every build serves every kind; there is no cargo feature to
turn on. `buy` and `sell` with `--reserve MY-RESERVE.json` put my side behind my own reserve, whatever the other side
chose; without it my side is in the position. `--fee-bps N` (two decimals, 500 at the most) is what my side pays its
counterparty a day, in basis points of the match's price a unit; below nothing, my side is paid; no flag, no fee. One
book a market (`DESIGN-ONE-BOOK.md`): every order carries its own number; the order that landed first rests and its
number is the fee written, a crossing order's number the most it pays. A leg with a fee is counted from the later order's
landing and paid at each withdrawal, close or liquidation; it is merged only with both keys' signatures and netted by
`leg net`. `buy` and `sell` take lines of no fee unless `--fee-bps N` says what you bear. One `book` lists every kind, each line
with its two switches. Before it signs, a command that enters says what its cell faces, what backs your gain and what you
pay by the day: read it.

What an operator does, as steps with the commands that exist. Every command named here is in the HELP of `lib.rs`,
`bilateral_cmds.rs`, `either_cmds.rs` or `token_cmds.rs` (`kpf help` prints the four) and dispatched by `run_one` of
`lib.rs`, `either_cmds::route` or `token_cmds::route`; flags are as the HELP gives them. Where no command does a step, it
says "no command: by hand" and what that means. The threats behind each step are in `docs/THREAT_MODEL-WHOLE.md` (row
numbers such as CS1, TW5).

Common to every command that sends: `--funder KEY` (who signs and pays), `--node ws://HOST:PORT` (no default node) or
`--funding FILE`, `--submit` (without it nothing is sent), `--out-dir DIR`. The chain's clock is the DAA score, about 10 a
second (`DESIGN-COMMITTEE.md` 6). Many commands in a row: `kpf shell` keeps one process and one connection (a command
alone spends most of its seconds starting).

## 0. Before anything

1. A key: `kpf key create --name NAME` (written to `~/.kpf/keys/NAME.json` with owner-only permissions, refused inside
   a git tree; the secret is never taken on the command line: the head of `keys.rs`). Keep one key per role.
2. Coins: `kpf node utxos --key FILE`; the chain's time: `kpf node daa --node URL` (`--listen` to watch it as the
   node notifies it, on one connection that is asked nothing more; `--follow MS` asks it every MS milliseconds). Several
   coins a loop can spend at once: `kpf key coins --count N --each KAS --funder KEY`.
3. The feed, if you will state, dispute or liquidate at a price: `python tools/feed/xag_kas.py --out DIR --tick 20
   --node URL` (venues Binance and Hyperliquid, nothing written where they are 3 % apart, `--apart`). Its ticks come from
   `kpf node daa --listen --every 20`. It writes `DIR/oracle.jsonl`, a line a reading with its tick: that is what
   `--feed-log` and `--next-grid` read (a log of its own for each market), and `DIR/price.txt`, which `--price-file` reads.
4. The library and registry you are given: `kpf library check --lib GENESIS-tx.json --registry REGISTRY-tx.json` (a
   genesis that wrote one output more makes every object anybody's: F4; it says how many scripts the genesis writes, 132
   today; a library is read only by the tool of its own scripts' bytes, so one written before is refused: its positions
   are operated and closed with that version of the tool); `kpf library status --lib GENESIS-tx.json --node URL` says the live copies of each script.
   The default library (`library create` with no `--form`) is the 171 family's: refused.
5. Your folder of the chain: `kpf registry sync --dir DIR --lib GENESIS-tx.json --registry REGISTRY-tx.json --node URL
   [--market M.json ...]`; a folder begun from another's: `--begin-from OTHERDIR` (nothing of it believed: 15.24a). The
   registry sync of a library of the live forms rebuilds orders, positions, statements, disputes, offered sides, tickets,
   reserves and notes; its `--only` is of the retired registry and is refused. It reads through the node's covenant
   index (a node of rusty-kaspa v2.3.0 started with `--utxoindex --covenant-index`; `docs/DESIGN-OPTIONS.md`, "As built,
   the covenant index"): the outputs under the library's id and the registry's are listed, and where a copy of a script
   or an anchor moved since the folder's last reading (`DIR/place.json`) the transactions that moved it are walked back,
   each asked by its landing. Nothing of the chain's other traffic is read, so a folder that stood still a day reads
   what its registry did, not the chain; the node keeps about a day and a half of transactions, and what is older is
   said and known from files only (`--from-now` begins the reading again at the present). A transaction the folder read
   whose input stands again (a reorganization) is undone first (what it wrote goes to `DIR/undone/`, what it spent
   comes back from `DIR/spent/`, a trade's line is taken out) and read again where the new chain accepts it. The
   count's "N of M settled" is of objects 100 DAA deep: a reorganization can still undo the rest, and the folder follows it. A copy
   the node lists whose transaction no chain block of its landing gives yet (the virtual block accepted it) is owed and
   read on. An `OWED:`
   line is what landed after the reading, an object spent whose spender is not read yet, or an output under the
   registry not rebuilt: run it again in a moment (a loop that keeps the folder does, and alarms each line every round).
   An `ALARM:` line names what went to `DIR/gone/` (its spender older than the chain read: never one that may lie just
   past the reading) and what is known from files only. The summary ends "it owes nothing" or "it OWES N". `--market M.json`
   (each market traded): an order read from the chain shows its terms' hash alone, and its file gets its terms
   (`template`, what `book` and `buy` read) where they hash to it; one of terms not known here is said as such, with its
   price and units. Each exit ticket is told as a `TICKET` line (its levels, time, fee and coins; live, live under a
   statement, or dead by its side's bytes), and a side's time later than a statement of the present writes as a `LOCK`
   (both kept in `DIR/listing.json`).

**Whose object it is.** Before you pay into, or post a bond on, an object no key of yours is a side of, the tool reads who
made it: `--lib GENESIS-tx.json` and `--registry REGISTRY-tx.json`, the genesis files you trust. It asks both of `offer
take`, of a hand-over you buy by, of `position deposit`, `statement dispute`, `statement freeze`, `position exit --execute`
and anyone's close of a side behind a called reserve, where you are a stranger there. Of your own position it asks both
where you add coins (`position deposit`), and where you post a bond on one whose file is in no folder that `registry sync`
or your loop keeps: a file of a forged registry can name your key. `key sign` asks `--registry` of
whoever takes a side or pays. A registry's genesis writes whatever its maker likes: beside a sound position for sale, a
second one that already names your key at an entry far from the market, which anyone then merges into the one you bought
(tests/origin_cli.rs). `--lib-unchecked` and `--registry-unchecked` waive them, said each time: only for files you made. An
order placed with `--anchor FILE` and no `--lib` is refused for the same reason. A loop executes another key's ticket only
under the registry of `--registry` or `--sync-registry`, or one it holds a position of its own in.

## 1. A side behind its own reserve

A participant keeps each side's margin in the position (section 3) or behind, in a reserve of its own (section 2). With
a side behind, a position has 249 bytes and the same verbs serve it. `MY-RESERVE.json` is yours alone: an order behind a
reserve is placed by its owner's key (`KpfResTakeLeg` refuses another's).

**Before entering.**
1. `kpf show --object RESERVE.json`: what it holds, what its legs keep and what it owes; `kpf show --object ORDER.json`
   says each side's switch. `kpf book --dir DIR --market M.json [--price-file FEED] [--fee-bps N]` for the book: every
   kind on one price axis, each line saying "isolated" or the reserve behind it, and its fee; a line behind a reserve is
   taken only from its rest's end (600 DAA after it landed).
2. Read the LIMITS and WATCH the tool says before every entry of this kind (they are in the HELP of `either_cmds.rs`): the
   gain of a side facing a reserve is paid only from what the reserve holds free when its note is applied; a lie loses on
   average only where it is caught and answered more than `1/(1 + 2r)` of the time (`r` the bond rate, `--bond-bps`).

**Entering.**
1. `kpf order place --reserve MY-RESERVE.json --direction long|short --market M.json --units N --price KAS [--positions N]
   [--coins-only] [--fee-bps N] --registry R-tx.json --lib GENESIS-tx.json [--anchor FILE]`: my side behind my reserve,
   whatever the other side chose. It brings no margin, and 1 KAS a position (`--positions`, 1 unless said); `--coins-only`
   faces only a side in the position. THE WAIT: it shows its terms whole and a match may take it only 600 DAA (a minute)
   after it lands, by anyone, at its own limit; a part filled waits again; you cancel it (`order cancel --order FILE
   --reserve R --take T`, in a copy of the match of a side behind beside a copy of the take) no sooner than 1,200 DAA
   after it lands; its expiry, where it has one, is at least 1,200 DAA after it lands. A side behind that pays a fee
   keeps in its reserve thirty days of it while the leg is open.
2. Or `kpf buy|sell --reserve MY-RESERVE.json --dir DIR --market M.json --units N --price LIMIT [--scripts DIR]`: the best
   resting order of tag 32 in DIR that crosses and takes a side behind is aimed at: your order behind your reserve at THAT
   order's limit, which rests a minute; with `--submit --node` the tool waits and then matches it, if that order still
   stands; without `--dir`, your order at your limit. An order behind a reserve never crosses at once: to trade at once,
   keep your margin in the position.
3. A match by anyone: `kpf order match --long F --short G [--reserve R]... [--take T]...` (a copy of `KpfResTakeLeg`
   for each side behind, found at the node or in `--scripts DIR`; at the resting order's limit and fee).

**Every day.**
1. Watch your own positions: your loop (section 3, "The loop"), or `kpf registry sync --dir DIR ...` then `kpf show
   --object FILE` on each statement file it writes. A statement on your position that you did not make is section 6.1.
2. A gain is banked, not paid out: `kpf position mark --position FILE --price KAS --t0 DAA [--reserve R]` is the side
   behind's own mark, taking nothing out (its gain becomes room in its reserve); both sides behind: `--side a|b --reserve RA
   --reserve RB [--settle-script S]`. The side in the position: `kpf position withdraw --position FILE --side a|b --amount
   KAS --price KAS --t0 DAA [--reserve R]` (`--amount 0` settles only). A statement that stood is applied with the reserve
   behind in one transaction (`kpf statement apply --statement FILE [--reserve R | --give-back]`; `--give-back`, by
   anyone, one grid step after it could first be applied, gives the position back where the reserve does not pay it). The
   loop's job `settle` marks a leg whose fee a reserve pays, once the fee's clock is 25 days old.
3. Leaving: `kpf position exit --position FILE --side a|b` (section 3, "One exit": your own close at the last grid time,
   a part `--units N`, a ticket, or `--ask-counterparty`; a sale at a limit, `--at`, is refused for a side behind: an exit
   is a close), `kpf position close --position FILE --side a|b ... [--reserve R]` (with `--leg K | --market M`, one leg
   out of two to four), `kpf offer place --position FILE --side a|b --price KAS` (a newcomer in the position takes the
   side with `offer take ... [--leaver-reserve R]`, and you are paid into your reserve), or `kpf position hand-over
   --position FILE --side a|b --to KEY [--paid KAS] [--leaver-reserve R]` (both keys sign; the same payment). Either of
   the last two only where the reserve holds what its owner's withdrawal keeps. A close by both: `kpf position close --both
   --position FILE (--price KAS | --prices X,Y,...) --key OTHER`, only where it asks no reserve anything.
4. Under a silent committee (section 6.5) a priced statement lapses, both bonds back, and the stater waits two lives.

**What you cannot do.** Hand your side to, or sell it to, a newcomer who is behind a reserve (the leaver closes and the
newcomer enters by a match); mark several legs with both sides behind; hold two markets in one position with both sides
behind (`position merge` refuses it). A reserve is not called by a statement: `reserve call`, `call-close` and `call-end`
are not of this kind (section 2).

## 2. A reserve's owner

Anyone may hold a reserve; the owner is a participant like any other, and the reserve is where its side keeps its margin.

**Opening.**
1. `kpf reserve open --form bilateral --market M.json --held KAS --lib GENESIS-tx.json --anchor FILE --registry R-tx.json
   [--bond-bps 1000]` (the reserve is of one market's terms and committee, and an order behind it takes that market's
   file and the same `--bond-bps`; its dispute period is nothing, and the tool writes none: no `--dispute-period`).
2. Hold little (header). `kpf reserve deposit --reserve FILE --amount KAS --lib GENESIS-tx.json --registry REGISTRY-tx.json` adds (its owner's key).
3. Price your entries yourself: the `--fee-bps` you sign on your orders and the `--positions` each may become. A side
   behind that pays a fee keeps thirty days of it in the reserve.

**The loop.** One loop a funder, the feed beside it (section 3, "The loop"): `kpf executor run --dir DIR --keys OWNER-KEY
...`. Its job `keep` applies the notes that pay your keys or your reserves (the reserve's file in DIR, or learnt with
`--sync-dir`) and the statements that stood; `watch` disputes lies on your positions and answers disputes of your own.
A claimant's loop (`--sync-dir`) also watches, closes and judges a called reserve's other positions and applies their
notes. Nobody states on the reserve itself.

**Withdraws.** `kpf reserve withdraw --reserve FILE [--amount KAS]`: at once, no statement, what it holds beyond what each
leg's other side can gain and thirty days of every fee it pays, while it owes nothing.

**A call** (a reserve that cannot pay). A reserve of this kind is called by the note it cannot pay: anyone applies the
note (`kpf reserve apply-note --note FILE --reserve FILE [--counter FILE]`), the legs' floors are paid at once, the rest is
a claim, and every claim is then paid one share (`reserve apply-note --note CLAIM --reserve FILE`; its key ends a claim at
once with `--end`). Once it is called anyone closes the side behind it: `kpf position close --position FILE --side a|b
(--price KAS | --prices X,Y,...) --reserve R` (the funder states it and holds its bond). `kpf reserve back --reserve FILE`,
by anyone, brings it back where it holds what its claims are owed, after its owner's `reserve deposit`, in two steps: the
first writes when it was called, the second, run 3,600 DAA (six minutes) later, counts every claim whole. The owner's loop
does both. Whoever faces a called reserve closes within that wait: a leg closed after it may be left its floor.

**Walking away.** Close or hand on your sides (section 1), let the notes be applied, then `reserve withdraw`; their gains
wait as claims where the reserve could not pay. No command ends the reserve's output itself (none in the HELP:
unverified).

## 3. The two sides of a bilateral position (both margins in the position)

**Setting up.**
1. A library and a bilateral registry, once: `kpf library create --form bilateral [--anchors N] [--carrier KAS]
   [--no-copies]` (the genesis is near a block's limit, 13 KAS a copy at the least, 1,872 KAS in all:
   `DESIGN-SPLIT.md`, 3). It then writes three more copies each of twenty-four scripts (what a ticket and a statement behind
   a reserve run, a side's own withdrawal, a token position's step, a side's sale, `KpfBiOut`), so that four of each stand at once; `--no-copies` leaves them to
   `library copy --lib GENESIS-tx.json --copy NAME --count 3` and prints them. The loop's job `exits` alarms while fewer
   than four copies stand (`library status`). `library create --form bilateral --lib GENESIS-tx.json` writes a registry
   of an existing library.
2. Orders: `kpf order place --market M.json --direction long|short --units N --price KAS --margin KAS [--counter-margin-bps N]
   [--margin-cap-bps N] [--fee-bps N] [--expiry DAA | --days N] --dispute-period 600 --registry R-tx.json --lib
   GENESIS-tx.json`. The library's genesis, the registry's and the committee's (in the market's file) are read before your
   coins go in, and one that is missing or false refuses the order: take the three files from whoever you trust, never
   from the other side (`--lib-unchecked`, `--registry-unchecked`, `--market-unchecked` only for one you checked
   yourself; the same for `buy`, `sell` and `reserve open`). A command given again on the same coins says `ALREADY SENT`
   and sends nothing. The order is marked by default (its position merges with every position of this key and the
   counterparty's, across markets whose orders were marked); `--market-only` keeps it to its market. It may face a side
   behind a reserve unless `--coins-only`. Keep the period at 600 or more: below, no citation can answer a price, and the
   other side blocks your withdrawals for fees (TW16, P6). Only `order cancel --order FILE` protects an order whose limit
   went stale (S9).
3. A match by anyone: `kpf order match --long FILE --short FILE [--units N]` (or `--dir DIR`), at the price and fee of the
   order that landed first.
4. Or the one entrance: `kpf buy | sell --dir DIR --market M.json --units N (--price KAS | --at-market [--slippage 3])
   --margin KAS --registry R-tx.json --lib GENESIS-tx.json [--anchor FILE] [--committee FILE] [--fee-bps N] [--rest]` (no
   `--reserve`). It takes the folder's offered sides whose effective entry crosses (whole, with `--committee`), then meets
   each resting order that crosses by an order of yours AT THAT ORDER'S PRICE, its least fill all of it, and their match at
   once. Between the two transactions (about 6 s each) anyone may match your order first: at no worse a price for you, but
   the resting order's tip is theirs; and where the resting order went first, yours rests until `order cancel`. The
   command says so and names the file. `--rest` places what is left as your order at the limit. Leaving by `buy`/`sell
   --position` is not built: use `position exit` or `offer place`.

**Running it.** A statement is of a time of the members' grid (a multiple of 100 DAA): a `--t0` off it is refused. Give it
`--t0 DAA --price KAS`, or `--feed-log FEED` (the feed's last reading on the grid no older than the max delay less 60 DAA,
else the next; with a node, a feed whose newest reading is over 80 DAA old is waited for, two of its intervals at the
most, then refused: "is it running?"; `--no-wait` refuses at once), or `--next-grid FEED` (below). A typed `--price` is
held to the feed's reading; `--force` passes it (T29-4): do not force. A position of several markets takes a price a
market (`--prices X,Y,...`, one a leg, or one log a market).
- Deposit margin: `kpf position deposit --position FILE --side a|b --amount KAS` (0.2 KAS at least; anyone).
- Withdraw a gain: `kpf position withdraw --position FILE --side a|b --amount KAS --feed-log FEED` (refused before your
  side cooldown). With `--cut UNITS [--leg K]` a part: leg K cut by UNITS, every leg entered again at its price, both
  counter margins scaled to the notional that stays.
- Close alone: `kpf position close --position FILE --side a|b --feed-log FEED`; close by both: `kpf position close --both
  --position FILE --to-a KAS --to-b KAS --key A --key B`.
- One leg out of a position of several (docs/DESIGN-LEG-OUT.md): `kpf position close --position FILE --side a|b --leg K |
  --market MARKET [--take KAS] --feed-log FEED`. Your own withdrawal that takes that leg out whole at its price, the position
  going on with the others (each entered again at its price; both counter margins and the other side's margin scaled to the
  notional that stays, the rest of that margin paid to it); `--take KAS` is out of your margin (by default all above its
  floor on what stays). Refused of one leg, above the most, and where either side stands below its line; it ends your own
  tickets. Behind a reserve: two to four legs, one side behind, one leg a row, no two legs of one market (net them first:
  `leg net`); with both sides behind, or five or six legs, close the whole.
- Liquidate the other side: `kpf position liquidate --position FILE --side OTHER --feed-log FEED` (your key alone). By
  default a STEP: the least cut of one leg that leaves the side at its floor on what stays, your margin on the cut paid to
  you, the position going on (your next step from t0 + 701); `--leg K` steps leg K; `--whole` ends the position and is
  refused where a step restores.
- At the next reading of the grid: `--next-grid FEED[,FEED]` in place of `--t0`, `--price`, `--prices` and `--feed-log`,
  with `--node URL` (of `position close`, `liquidate`, `withdraw`, `mark` and `exit`'s own close, part or `--execute`): the
  connection opened and what the statement reads read first, then the next new reading of a time of the grid waited for in
  the log (35 s at the most, nothing sent past it) and the statement built, signed and sent at once; it says the seconds
  from the reading's appearance to the node's acceptance (docs/LIVE-38.md, 3 and 5). One log a market, in the order the
  position's legs first name their markets. Two commands of one machine at one moment take different copies of a script
  (a copy another took within 30 s passed over where another is free), and a statement refused for a copy a waiting
  transaction spends is built again at once, of the same reading, while its max delay allows (docs/DESIGN-STAKE-CAP.md,
  decision 259): two closes of one key pair at one grid time need no `--script` each.
- One exit: `kpf position exit --position FILE --side a|b` is every way out of a position of any kind, the form read from
  the file: by default your own close at the last grid time (`--now`; coins about 75 s after its time, its bond held
  meanwhile); `--units N [--leg K] [--amount KAS | --leave KAS]` a part; `--ask-counterparty [--pay-bps 5]` a close by both,
  written partly signed, which the counterparty's loop signs (job `close-both`) or `key sign --price KAS` does (the least it is paid); `--at PRICE` a sale at a
  limit (`offer place`). A stop and a take-profit nobody has to watch, a ticket: `--stop X --take Y [--stop-keep N]
  [--take-keep N] [--after DAA | --anyone] [--leg K | --market MARKET] [--fee KAS] [--ticket-coins KAS] [--dir DIR]
  --registry R-tx.json` places an offer note addressed to the exit's mark, with your own coins in it (1 KAS) and a fee for
  whoever executes it (0.2 KAS). Anyone executes it when a price is half the tolerance past a level, or at its time
  (`position exit --execute --ticket FILE (--price KAS --t0 DAA | --next-grid FEED)`; the loop's job `exits`). A level that
  keeps units parts that leg down to them; a level that keeps nothing, and the time, take the ticket's leg out of a position
  of several legs and close a position of one. One ticket a position side and market: `--replace`, `--cancel [--leg K |
  --market MARKET]`; `--dir DIR` also keeps the levels a market and direction in `DIR/exits.json`, where your loop keeps a
  ticket on every position side of yours. A stop that fills within two grid moves of the close band is refused unless
  `--force`. `kpf show --object TICKET.json --position FILE` says whether a ticket is live. Of a position of options with
  both margins in it the same command places, executes (`--price KAS | --day-note N.json`) and cancels a ticket, and the
  loop's job `exits` keeps, places and executes them: a stop of the futures leg still works after a merge with options
  (`DESIGN-SPLIT.md`, decisions 278 and 282).
- Take yourself out of the middle (the sort): where you are long against one participant and short against another, in
  positions of both margins in the position, one leg each, no holding fee, of one market and terms: `kpf position out
  --long FILE --short FILE --price KAS`. The two others face each other after it; the smaller is re-paired whole, what
  stays of the larger stays yours. Refused where your line in either stands below its maintenance less the tolerance at
  `--price`. It is signed over the whole transaction to send at once (`--submit`): a signed out is an option on your
  limit until it lands. The loop's job `sort` runs it (off unless named).
- Merge and net: `kpf position merge --position FILE --with FILE [--alone | --both [--partial FILE]]` makes two positions
  of the same two keys one (one market, or both marked; margins summed; no price; nobody signs where neither side ever
  stated on them), and `kpf leg net --position FILE [--legs I,J] [--alone | --both]` sets two legs of one market off. The
  loop does both by default for positions of both margins in the position (jobs `merge`, `net`); each ends the exit
  tickets of the positions it takes, which the loop places again. It merges positions with one side behind too, those of
  one counterparty and one reserve, where the one position still takes a mark (one leg a market, four at the most) and,
  across markets, where every order was marked; it sets off two legs of one market there only where you name the job
  `net`, since the margin that stood behind them stays in the position until you withdraw it. With both sides behind
  nothing is merged but by hand, and both sign: `--both --partial FILE`, the other last (`key sign --agree-merge`). Both keys sign for a merge with a holding fee or with both sides behind; a holding fee is netted by
  `KpfBiNetHoldingFee`.
- Hand your side on: the newcomer `kpf position hand-over --position FILE --side a|b --to KEY --price KAS --partial FILE`,
  its key by `--funder KEY` (whose coins) and by `--key KEY` (who signs), you `kpf key sign --tx FILE --lib GENESIS --key YOURS --price KAS --node URL --submit` (refused below the price:
  T29-5). With a side behind its reserve the side that stays signs too where the leaver is the one behind: the newcomer
  writes the file (`--partial`, with `--lib` and `--registry`: it reads whose library and registry it buys in), the
  leaver signs it on (`key sign --price KAS --out NEXT.json`), the side that stays lands it (`key sign --least-margin KAS`,
  the least the newcomer brings beside what the leaver owes). Whoever buys a side with a side behind a reserve gives the
  committee and the market's price (`--committee FILE`; `offer take --price KAS`, `position hand-over --mark KAS`), and the
  reserve that answers for the other side is read (`--facing FILE`, or its file beside the position's): refused where that
  is called or holds less free than the side has gained, `--force` apart. It waits for your side cooldown; additions can hold it (T29-8). Or offer the side by a note, which additions
  do not end: `kpf offer place --position FILE --price KAS [--gift KAS] [--to KEY]`, taken by `offer take --offer FILE
  --position FILE --committee FILE ...`, ended by `offer cancel` (you) or `offer refund` (anyone, after its expiry).
- Apply what stood its period: `kpf statement apply --statement FILE` (anyone).
- An option's side (facing a reserve the side in the position; `--reserve FILE` is that reserve, read before you buy; the close by
  both then pays the side behind by a note into its reserve): `offer place`, `offer take`, `position hand-over`, `position close
  --both --to-a KAS --to-b KAS [--partial FILE]` and `position deposit` take its file. The buyer's `offer take` asks
  `--price KAS`, `--committee FILE`, `--lib` and `--registry`, and says before it signs: each leg's day, strike and kind,
  whether the side HOLDS or WROTE it, that the premium is paid, both margins, where each side stands against its line, and
  the price. An option whose day has come, or a side below its line, is refused unless `--force`.
- Token collateral (docs/DESIGN-TOKEN-LIVE.md): `kpf token create --amount N [--to
  KEY]` makes a token of KOB's reference KCC-20 program, its whole supply one holding; `kpf token send --tokens FILE
  --amount N --to KEY` splits a holding. `kpf position deposit-token --position FILE --tokens FILE --amount N --cap KAS
  --haircut BP --depth KAS [--side a|b]` (both sides sign) enters a side's tokens as a token leg counted for its standing
  alone: no coin leaves against it; facing a reserve, the tokens of the side in the position. Two people: `--partial FILE`
  and the other side's `key sign --token ID --cap KAS --haircut BP --depth KAS`, its own terms; or `--ask-counterparty`,
  carried on chain, signed by the other side's loop (`--jobs ...,deposit-token --accept-token
  TOKEN=CAP:HAIRCUT:DEPTH`). DEPTH is what that token's market pays for the units: name what you could sell. Close or liquidate it with `--token-price KAS` beside `--price`, and `kpf vault pay
  --vault FILE --note FILE --tokens FILE` (anyone) pays the vault note its end writes. With both margins
  in the position a token position is withdrawn from and parted (`position withdraw [--cut N] [--token-out]`), its side
  offered, taken and handed over, and given a ticket (`position exit --stop KAS`, which closes the whole, so of one futures leg alone); facing a
  reserve its side is handed over. None is merged, netted, closed by both or sorted. The loop judges, disputes, answers,
  applies and pays them, and liquidates one (`--feed-log TOKEN-MARKET=FILE` is its token's log): in steps with both margins in
  the position, what the side's coins do not pay paid in its tokens by a note of a part of the vault, which any loop pays
  before a payment to its own key; whole where no step can be stated, and on the 249 form.

**The watch.** A statement on your position must be seen and judged within its dispute period. By hand:
1. Seeing it: `kpf registry sync --dir DIR ...` writes each statement on the chain as a file; or `kpf node status --object
   POSITION.json` until its output is spent. (`executor run --position FILE` prints the position's state and what each
   side may do; with `--jobs` it says "nothing stands on the position" and sends nothing.)
2. Reading it: `kpf executor run --statement FILE --feed-log FEED` prints its kind, side, price, `t0`, bond, the point
   wrong at the price, and the last DAA to dispute.
3. Judging it at the statement's own feed reading: the one pass judges at the feed's LAST reading (T29-10). By hand, find
   the line of the feed log whose DAA is the statement's `t0` (or the two either side of it) and run `kpf executor run
   --statement FILE --price THAT-PRICE` (a price beyond the tolerance of the statement's own is refused unless
   `--force`). Dispute only where the price is beyond the tolerance by more than two readers of one feed reading differ
   (16 bp: `DESIGN-BILATERAL-REST.md` 5.1).
4. Disputing: `kpf statement dispute --statement FILE (--point N | --price KAS | --price-note FILE)` (posts the stater's
   bond). Where the point is an end or a row, answer it wrong yourself at once, `kpf statement answer --statement FILE
   --at N`: the half of the liar's bond goes to whoever answers first (N4). A wrong price point waits for the stater's
   citation; unanswered for 1,800 DAA (`P_PRICE`, whatever the point; the period where longer), `kpf statement lapse --statement FILE` (both bonds back).
5. Letting it pass: a right statement is applied by anyone after its period.
6. A dispute of your own statement: `kpf executor run --statement FILE --feed-log FEED --jobs answer`, or by hand `kpf
   statement answer --statement FILE` (the end or a row); a price asks the committee's price note: section 6.2. You have
   one dispute period from the dispute's landing (1,800 DAA at the least, whatever the point). An answer RIGHT lands no sooner than 1,200 DAA
   after it; one WRONG at once, at any point (`--at N`).

**The loop.** The loop does 1 to 6 each round and never exits:
`kpf executor run --dir DIR --keys YOUR-KEY --feed-log M.json=FEED --coins 2 --registry REGISTRY-tx.json --node URL --funder
KEY --submit [--bond-max KAS] [--listen]` (`--registry`, or `--anchor FILE`, is what the job `exits` places tickets through).
The files of what the loop sends are written into DIR, where its jobs read them (`--out-dir` is DIR unless you give
another: docs/DESIGN-STAKE-CAP.md, decision 241); give no other where the loop charges, contests, decides and settles.
Unless `--jobs` says otherwise your own loop runs `keep` (applies statements that stood, the counterparty's
too; voids late ones; lapses unanswered points in the round they may be, docs/DESIGN-STAKE-CAP.md, decision 260;
dismisses late disputes; applies the notes that pay your keys or your
reserves), `watch` (disputes the other side's wrong statements, answers disputes of your own), `take` (an order behind a
reserve that your key faces and that is worth more than the tolerance and `--margin-bps`, matched within `--take-budget`),
`exits` (executes tickets), `settle`, `merge` and `net`, `days` (a series' order ended at its expiry; three minutes after
an option's day, a day note nobody wrote written, which keeps 1 KAS of the funder's for good; with `--committee`, the
committee rolled in the day's epoch where nobody has), `liquidate` (the other side of a position that one of the loop's own
keys is a side of stepped or liquidated: nobody but that key may, so without this job a loser in your position is left to
run; the bond comes back at the apply), and the hold's `freeze`, `void`, `thaw`, `charge` and `decide`
(`docs/DESIGN-STAKE-CAP.md` 8: a statement that stands again on your position, the other side's and WRONG at the feed,
frozen at once with F of its bond (judged at your feed alone, never at the committee's price it stood on:
docs/DESIGN-STAKE-CAP.md, decision 254); the members that signed it charged, the heaviest first, each only where a free
judge stake the loop holds is left to contest it (`--judge-stake FILE`, or a stake its pools paid back into DIR), aged
as the committee's judge asks (a week at the testnet's) and at least what that member joined with, the others said (a
charge nobody contests burns its bond: decision 252); a liar that left, was outbid, forfeited itself or was slashed is
charged in its exit, which the loop reads from the chain, where no record holds the lie yet, and a charge the liar
contested first is followed, decided and settled all the same (docs/DESIGN-PQ.md 3.7, decision 339); a charge of
yours answered on YES is raised on NO with your free judge stake while your feed still says it was a lie, up to
`--answer-max` KAS (500) that has not come back in thirty days; an ALARM says where the cap or the stake stops it, and
the command by hand (docs/DESIGN-STAKE-CAP.md, decision 349); a charge or a contest the node dropped is sent again, and
dropped twice is an ALARM (decision 343); each contested with its stake a minute after it lands; the verdict
decided after its round and settled a minute after it lands, a charge nobody contested settled once its window passed, a
settle no block takes replaced a minute after it was sent; after the verdict the pool pays your receipts back as free
stakes, aged again from then, and the paid pool is closed, its base back (decision 251; by hand `kpf charge settle-pool
--pool P.json --receipt R.json`, then `--pool` alone); a frozen statement voided beside a record of the folder, or one
another's slash wrote, read from the chain in the loop's first round and every twentieth after, or thawed thirty days
after; of futures, of an option or of a token, either form: decision 265, and `statement freeze`,
`void-struck` and `thaw` take the files of all three). The charges and settles of one round go one on another, so do
its voids beside one record; what a transaction waiting at the node spends is left to it and said in a plain line
(decision 253), by every job: an object a send of the loop's own spends, waiting or landed and not read yet, is built on by none until that send lands and the
chain is read, and the object the loop's own landed send spent is read from that send's files (decisions 255 and 256); a
verdict or a settle is built once its lock time has passed at the node's score (decision 257). A key that signed a lie
and holds no member is said once: where a record holds the lie's time, a plain line (one record voids the lie); else its
exit is charged, or where the loop knows none an alarm (decision 258). `market risk
--judge-stake` counts a free stake alone and says a contest's receipt apart, as the loop's first round says each
`--judge-stake` file it cannot contest with (decision 250). A delegate's loop runs `keep`, `watch`, `exits` and the hold's
five.
A loop given no key of its `--keys` (`--key`) leaves `liquidate` out and says so; one that names `liquidate` without a key
is refused. Positions of strangers are never liquidated: only a side's own key can, and naming the job changes nothing of
it. `offers` (`--reoffer`), `close-both`, `deposit-token` (`--accept-token`) and `sort` are yours to name. A `--jobs` list is the whole list, so
one that names neither `merge` nor `net` turns them off: they make your positions with one counterparty one (of both
margins in the position, or facing one reserve), and each ends the exit tickets of the positions it takes, which the loop places again. A merge
is not made where it would end a ticket the loop would not place again (one placed without `--dir`, one with a time, or
the job `exits` off). A
delegate never liquidates, offers, sets off, takes or marks. The loop judges a price at the feed's line of the statement's
own time, 16 basis points beyond the tolerance; it reads the objects of your folder and their spenders, not the whole
registry (keep DIR from each position's birth); a disputed price of your own statement alarms with the commands to cite
it, and is answered where the loop holds the committee's note (written from the members' posts, or from `--signed-prices
DIR`). A delegate given your public keys and a copy of your folder runs it with `--watch-for YOUR-KEY --begin-from
YOUR-DIR` and no key of yours. A dispute of the loop's answered right stops nothing (docs/DESIGN-STAKE-CAP.md, decision
246): the loop alarms it once a statement that stands again, then says it in a short plain line every 20 rounds
(decision 264), until that statement leaves the folder, a verdict of its lie, or a day, and disputes
every later statement it judges wrong, on that position and on any new one of the same keys and terms; the statement
that stands again is disputed at each of its prices once (decision 364), and else not (the job `freeze` holds it where the
loop judges it a lie, from half a dispute period after it stood again: once, F burned where no record comes in thirty days). Where the answers
right are your feed parting from an honest committee, each costs a bond: mend the feed, or raise `--margin-bps`.
`--resume FILE` is no longer needed; it ends what is said of that position.

Where the loop runs `exits` it draws a key of its own, of no side, into `DIR/executor.key.json` (review IR22-3; a folder
inside a git tree is refused a key file): it states the execution of a ticket where your funder is a side's key, so that a
part writes no time and your stop stands on what stays; its bonds and fees move to your funder after each apply. Keep that
folder as you keep a key. Every send of a round is funded from one coin of your funder's, chained on the change of the send
before and recorded with the round's own sends, so that no two sends of the loop collide (review IR22-2): `--coins N` keeps
N coins of a bond and fees, so that N disputes of a round each have their own, and the loop alarms where the funder
holds fewer. A statement, a dispute and an answer pay the node's fee estimate for the time they have (`--fee-rate N`
instead; `--fee-max KAS`, 1 KAS unless said). What is bound to no time (an apply, a charge, a verdict) pays the relay floor,
or where the node is busy its estimate for landing within half a minute (docs/LIVE-61.md, finding 10).

With `--listen` (in place of `--loop`) the loop keeps one connection and asks the node nothing between rounds: a round
comes where an output it watches changes (your positions, your funder's coins), where the DAA score reaches a time your
folder waits for (a dispute period's end, an offer's expiry, a cooldown), where a file is written into DIR (a position
your trading tool just opened), and `--resync-daa` DAA after the last round that read the chain (a third of the
shortest dispute period you watch at the most: 200 for a period of 600; a larger one is refused unless `--force`). A
duty that fails (a dispute the node refused, a chain not read) is tried again 5 DAA later, the pause doubling to 40
while it fails; a dispute whose copy of `KpfStmtDisputePoint` a waiting transaction holds waits for that one in a
block, within the dispute's time, and is built again; a dispute the node dropped is sent again. A disputed price whose
answer waits for the members' posts is looked at again a quarter of the time left before its deadline (20 DAA apart at
the end), and a member's post wakes a round at once: nineteen rounds over the 1,800 DAA, where every 20 DAA made
ninety (decision 248); the folder's charges, judge stakes and records are listed at the node in one request a round
(decision 249). Add `--sync-dir DIR2
--sync-registry REGISTRY-tx.json --lib GENESIS-tx.json` to keep a registry's folder (`registry sync`, the Indexer;
`market candles --dir DIR2` draws it) on the same connection: the loop
learns from it each round the positions of your keys that it does not hold (a second match, a taking), each said
"newly watched", and watches them from the next round on. The markets of `--feed-log MARKET=FILE` named by their files
are given to a bilateral registry's folder (the terms of its orders). What that folder owes (what landed after its
reading, a spender not read yet, an output not rebuilt) is an `ALARM` every round until it is read, and a round soon
reads on (5 DAA, the pause doubling to 40 while it owes). The registry's folder is read after your own duties. The
loop's own reading of the chain (`DIR/watch-place.json`) is through the covenant index as `registry sync`'s: what a
reorganization takes out is undone to `DIR/undone/` and read again from the new chain, with its new landing (every
time the loop waits for is counted from it again); what one round reads is applied to the end of each chain of spends
(a statement read again and your dispute of it read with it: the statement to `DIR/spent/` in that round); a lie is
disputed as soon as it is read, settled or not; a dispute of yours that a reorganization removes and the new chain does
not take is sent again on its coin, which stands again. An object of yours whose spender the loop has not read yet (the
other side's close or answer the node lists ahead of the chain block of its landing) is said in a plain line and read a
round later; it is an alarm only past three readings and 100 DAA (decision 262). `--from-now` begins the loop's
reading at the present. What it asked and heard is the line in
`DIR/node-load.txt`, written after each round. Its own liquidations are not waited for: the next rounds see them land,
or kill them past their time; so its disputes past the last time to dispute.

## 4. A watcher for others

- **Positions of any kind**: no key of the position is needed to dispute; the bond is the stater's (section 3, the watch).
  A watcher given the participant's public keys and a copy of its folder runs `kpf executor run --dir DIR --watch-for
  KEY[,KEY] --begin-from DIR0 --feed-log M.json=FEED --bond-max KAS --node URL --funder KEY --submit` (jobs `keep`, `watch`
  and `exits` unless it names others; `liquidate`, `offers`, `take`, `settle`, `close-both`, `deposit-token` and `sort` are refused). By
  hand: `kpf statement dispute --statement FILE --point N | --price KAS`; then `kpf statement answer --statement FILE --at N`
  for a wrong end or row (half the stater's bond, a race), or `kpf statement lapse --statement FILE` after a period where
  nobody cited (both bonds back). On a position with a side behind, `lapse`, `dismiss` and `kill` are not at the command
  line: the loop sends them.
- **What it pays**: only catches (half the liar's bond to whoever answers a wrong end or row first), and the fee of each
  ticket it executes. Where lies lose, none is stated and a watcher is paid nothing (`DESIGN-STATEMENT-HARDENING.md` 5).
  A watcher's other pay is arranged outside the scripts.
- **What it costs**: the bond for a life (0.2 KAS at the least; 1.2 KAS on margins of 6 at 10 %: LIVE-34), a
  dispute's fee (3.6 to 4.5 kB), and a dispute answered right loses that bond.

## 5. A committee member

1. Joining: `kpf member join --committee R.json --genesis COMMITTEE.json --member I --amount KAS`; epochs are
   started by anyone with `kpf committee roll --committee R.json`. A roll takes the epoch to a later one, so a new
   committee's first epoch table comes once the epoch that holds its `--from` has ended: `committee create` and
   `committee show` say from which DAA. For a first table as soon as the members join, create it with `--from` an epoch
   before the present epoch's start (the line `committee create` prints says the number; docs/DESIGN-STAKE-CAP.md,
   decision 263).
2. Signing on a grid: `kpf member run --market M.json --key MEMBER --price-file FEED --node URL [--grid DAA]`
   (signs the time at each whole multiple of the grid; nothing when the source fails).
   **A charge on your key.** Anyone may charge you with a true price and contest that itself: unanswered for a round, it
   is a verdict against you. Keep aged judge stake (`kpf charge stake`, a week before at the testnet's judge) and give the
   loop of step 3 `--judge-stake FILE` (of your key, or of a `--judge-key KEY`) and `--feed-log FILE`: it answers while
   your feed agrees with what you signed, up to `--answer-max` KAS (500). **An ALARM "on your member's key was contested"
   needs you within the round it names**: it says what stopped the loop and the command by hand
   (docs/DESIGN-STAKE-CAP.md, decision 349).
3. **When asked for a citation.** A disputed price point is answered only by a price note of the statement's own `t0`
   (K2; `KpfStmtAnswerPrice.sil`). The dispute is the request (form P, `RESEARCH-COMMITTEE-ONCHAIN.md` 9): run
   `kpf member run ... --answer --lib GENESIS-tx.json --epoch-table T.json --committee R.json --submit`, and the loop
   posts the signature it kept of that `t0` on chain, from a coin of the member's own key (keep a few coins there; at most
   `--post-max` KAS a day a market, 30 unless said: three quarters for the disputes, a sixtieth for its options' days, the
   rest for the statements of no price; an alarm where a tenth of one is left. It is a bound: with nobody attacking a
   member pays 0.0026 KAS a disputed price), rolls the committee where no epoch table covers the present, and never posts a second price
   (its journal of posts beside the key, and the chain). By hand: `kpf price post --signed-price FILE --key MEMBER --node
   URL --submit`. The journal beside the key refuses a second price for a time it signed: keep it, or a restart is proof
   against you (`member forfeit`). It posts for a statement of no price (`position no-price`) once, while it stands. Its
   place in what it reads is in `--dir` (`reading-*.json`): keep that folder too. **`ALARM: the disputes: BEHIND`** says
   that more landed than a round reads: it reads on by itself, the oldest first; where the age it says nears a dispute's
   period (1,800 DAA), post by hand for the statements you know of. Anyone then writes the price note from the posts: a loop does it by itself;
   `kpf price posts --market M.json --t0 T0 --epoch-table T.json --node URL` lists them, and `kpf price write
   --from-chain --market M.json --lib GENESIS-tx.json --t0 T0 --epoch-table T.json` writes it (6.1 kB, 20 s with its
   block: LIVE-26).
4. **What refusing does.** It cannot be charged (K2). With a third of the weight it is a silence: on a position of any
   live kind both bonds come back and the stater waits two lives. A time not attested within one or two epochs is never
   answerable (17.8g D4).
5. **A charge.** `kpf legacy c-watch --me MEMBERKEY --scan DIR --node URL` raises a held member and a charge against your
   key (`DESIGN-COMMITTEE.md` 5a). A charge does not stop you signing. Answer a contest within its round (12 h)
   with judge stake aged before the charge and at least 1.25 times the contest: `kpf charge answer --dispute
   D.json --charge C.json --side yes --stake ST.json --key OWNER --committee R.json --member I`; then
   `charge decide` and `charge settle`; then the pool pays the receipts that won back as free stakes (`charge
   settle-pool --pool P.json --receipt R.json`, anyone). An unanswered contest is a verdict against you (C5-F1). On a committee of
   `committee create --struck` every refuted charge ends your membership, takes your stake but for 1 KAS (no more than
   the contest had at risk), and writes the committee's record of the price, which gives back every frozen statement of
   that market from the charged time to the last time your signature counts, the end of the epoch tables of the
   committee's last roll (`docs/DESIGN-PQ.md` 3.7). What is left waits in your exit for thirty days and two epochs, and
   can be charged there for any price you signed as a member. A contest of a charge of you brings at least what you
   joined with (`committee show` says it, and since when your signature counts); `member top-up` takes a place to twice
   that at the most, and a second place, or leaving and joining again, adds more. Several charges are settled in any
   order: `charge settle` finds each one's seal at the node (`--seal FILE` without one).
   **A committee of `committee create --struck` made before 23 December 2026 is of other scripts** (its record is had
   only by a slash that empties a member, which a liar escapes: `docs/DESIGN-PQ.md` 2.3). It is operated by a tool of its
   own bytes (a build of `d11f9b8c`, or of `f907c5b6` for one made before 21 December), as an older library is (decision
   225). Make a new one, with its judge stakes and its markets; nothing is moved over.
6. **Leaving**: `kpf member leave --committee R.json --member I --key MEMBER` (released after the epoch and the
   unbonding time, 2 h: `DESIGN-COMMITTEE.md` 6), then `kpf member withdraw --exit E.json`. A held unbonding stake is not withdrawn.
7. **The fees**: none are paid. The library of the live forms has no fee pool (the oracle fee of an operation stays in the
   copy it used), and `fees sweep` and `fees pay` are of the 171 family: refused.

## 6. Incidents

Each: how it is noticed, the clock, the act, what is lost if late.

### 6.1 A false statement seen on one's position

- **Noticed**: your loop's alarm; or `kpf registry sync --dir DIR ...` then `kpf show --object STATEMENT.json`. By hand:
  section 3, the watch.
- **Clock**: the dispute must land by `t0` + max delay + period (`KpfStmtDisputePoint.sil`): at 100 and 600 DAA,
  70 s after `t0`. A dispute takes about 4 s to land; keep 100 DAA in hand (T22 B2).
- **Act**: dispute its first wrong point (`statement dispute --statement FILE --point N` or `--price KAS`). A wrong end or
  row: answer it wrong at once yourself (`statement answer --at N`). A wrong price: wait one period (1,800 DAA at the least
  for a price point) for the stater's citation, then `statement lapse` (on a position with a side behind, the loop lapses).
- **Lost if late**: what the statement says: with both margins in the position, all your margin (T29-9); with a side
  behind, what the statement takes and what the reserve pays at the apply. Nothing applied is undone by any script.

### 6.2 A statement of one's own disputed

- **Noticed**: `kpf show --object STATEMENT.json` or `kpf executor run --statement FILE` ("disputed at its point
  N"); the loop alarms, and answers an end or a row at once and a price where it holds the committee's note.
- **Clock**: one dispute period from the dispute's landing (1,800 DAA at the least, whatever the point); then the point is
  anyone's to lapse (`KpfStmtDisputePoint.sil`). A citation took about 40 s on a node (LIVE-26): below a period of 60 s
  there is no time.
- **Act**: a point that is computed (the end, a row): `kpf statement answer --statement FILE` (or `--jobs answer` of
  `executor run`). A price point: members sign the `t0` (section 5, step 3); `kpf price write --from-chain --market M.json
  --lib GENESIS-tx.json --t0 T0 --epoch-table T.json`; then `kpf statement answer --statement FILE --price-note
  PRICE-NOTE.json --node URL`.
- **Lost if late**: both bonds back, but your side cooldown is written two lives on (260 s at 600 DAA).

### 6.3 A counterparty that will not sign

- **Noticed**: a `position close --both` or a partly signed `position hand-over` or `position exit --ask-counterparty`
  that never comes back.
- **Clock**: none forces you; your own statements wait for your side cooldown (two lives after your last statement).
- **Act**: close alone (`position exit --position FILE --side a|b`, or `position close --feed-log FEED`: a bond and a
  dispute period; one leg alone with `--leg K`), withdraw your gain (`position withdraw`), offer your side (`offer place`)
  or hand it to a newcomer (`position hand-over` and `key sign`: the other side is not asked; it can hold this by
  additions every half max delay, T29-8: have the newcomer sign again at once after each addition). A stop you cannot
  watch: a ticket (`position exit --stop X`).
- **Lost**: time and fees; under a silent committee every priced exit is held (6.5).

### 6.4 A reserve that looks drained

- **Noticed**: `kpf show --object RESERVE.json` holds less than its legs' floors, or says CALLED; an applied note paid a
  part and left a claim (the loop's `apply-note` line says so).
- **What to check**, in `DIR` after `registry sync`: the reserve's owner's `reserve withdraw` (at once, beyond what its
  legs keep); an entry of the owner far from the market followed by a true close (the HELP's LIMITS); the notes applied to
  it and whether it is called (`show`).
- **What can be done**: leave by `position exit`, `position close` or a close by both; once it is called anyone closes the
  side behind it (`position close ... --reserve R`) and each claim is paid one share (`reserve apply-note`).
- **What cannot**: make a reserve hold what it does not, undo an applied note or a withdrawal, or dispute a statement on it
  (none is made).
- **Lost**: what it held, beyond what its floors keep.

### 6.5 A committee that does not answer

- **Noticed**: `kpf price check --market M.json --epoch-table T.json --signed-price ...` finds no quorum;
  `price write` cannot be made; statements' price points lapse.
- **Clock**: each disputed price point lapses one period after its dispute (1,800 DAA at the least).
- **Act**: use the exits that ask no price: `offer place`, `position hand-over`, `position close --both` and
  `position exit --ask-counterparty` (a close by both asks no reserve anything). Where the silence lasts, a side
  states that no price came since a time (`position no-price`; the loop's job `no-price` states it an hour after a
  close or liquidation whose disputed price lapsed, or after an option's day with no day note, never while its side
  is below its line): unanswered for Q (a day at the least), anyone applies the fallback close at the last strike
  (`docs/DESIGN-SILENCE.md`).
- **Lost**: time; a loser is not liquidated meanwhile, so a winner's gain beyond the loser's margin
  can be lost (`DESIGN-COMMITTEE.md` 7).

### 6.6 A transaction that waits at the node (live run 34)

- **Noticed**: the command reports no acceptance; `kpf node status --object FILE` says the object is not live;
  LIVE-34 saw a placement wait more than a minute, cause not understood.
- **Clock**: a statement must land within its max delay of `t0` (100 DAA, 10 s), or anyone voids it for
  half its bond, the other half burned (`statement void`). One that landed late (not ahead) and within twice its life (2,600
  DAA at the testnet's terms) gives you the bond back less 0.1 KAS to whoever voids it and a quarter of the rest to the
  other side's margin in the position (the one your lateness held up): of a bond of 4 KAS, 2.925 back and 0.975 to the
  other side; void it yourself and the 0.1 KAS is yours too. Your side cooldown stays written. A dispute must land before
  `t0` + max delay + period, or it is dismissed and its bond split (LIVE-26: of 6 KAS, 1.5 to who dismissed, 1.5 to the
  stater, 3 to the copy; since review T31-5 those 3 are burned).
- **Act**: do not send the same thing again by hand: the tool sends again only where its try sent nothing, three
  times (`run` of `lib.rs`: it waits a minute at the most for the spender the node names). A statement sent with
  `--submit` and a node is waited for until its time and max delay; where it has not landed by then the tool kills it (a
  coin of its funding spent back to you, so that nobody can land it later, when it is void against you). Otherwise kill it
  yourself once its time has passed: `kpf statement kill --statement FILE --funder KEY --node URL --submit` (its
  transaction is the `-tx.json` beside the file; a node that still holds it waiting refuses the kill until it drops it; of
  a position with a side behind, not at the command line). A statement that missed its max delay is stated again with a
  fresh `t0` once your side cooldown allows. A dispute that cannot land in time cannot be saved.
- **Lost**: half a statement's bond; a dismissed dispute's bond; the position to an undisputed lie.

### 6.7 A key thought leaked

- **Noticed**: by hand: spends you did not make (`kpf node utxos --key FILE`; `registry sync`).
- **Clock**: the thief's first transaction; nothing waits for you.
- **Act**: `kpf key create --name NEW`. Plain coins: `kpf key send --to NEWKEY --amount KAS --funder OLD`. A position: `kpf
  position hand-over --position FILE --side a|b --to NEWKEY` from your side cooldown (a side behind: both keys yours); end
  orders (`order cancel`), offered sides (`offer cancel`) and tickets (`position exit --cancel`). A reserve: no command
  changes a reserve's owner (none found in the HELP); `reserve withdraw` takes what it holds free at once, to the owner's
  key, so do it before the thief and move the coins with `key send`. A member's key: `member leave` at once; the thief
  can sign two prices and have nine tenths of the stake burned (`member forfeit`), in the exit too. Retire the old key file.
- **Lost**: whatever the key moves before you do: coins at once; a reserve's coins by a race of withdraws; a member's
  stake by a forfeit.
