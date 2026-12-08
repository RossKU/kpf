# The two switches: with a reserve or without, with a holding fee or without (on paper)

> Its reserve-backed half (B.5, and `--reserve FILE` of a reserve of the 171-byte family) moved to `contracts/legacy/` on
> 7 December 2026 by the founder's decision; `--reserve` is now my side behind my own reserve of the 249 form alone.

Status: read by one reviewer (the section "Read against the code"); Part A built as its review left it (the section
"As built, Part A"); Part B written again after that review, at `54fce3f`, read again at `3b81343` (the last section,
"Part B read again") and amended after that reading at `84173bc`. Its bilateral half is built: B.9's first piece and
the merge's twin (the section "As built, Part B"); the net's twin is not. Its reserve-backed half (B.5) was read a
third time ("B.5 read a third time"), written again after it, and built (the section "As built, B.5", at the end).
What is built of both is read by no reviewer. Parts B to E otherwise on paper. Read against the committed state
`4bb1ccd` (Part B: `84173bc`); the working tree's code was not read. It answers the founder's word of 3 December 2026, "first make the skeleton selectable: one chooses
reserve or isolated, and position fee yes or no", and the sentence at the head of `GLOSSARY.md`. WHOLE is `DESIGN-WHOLE.md`,
STEP1 `DESIGN-BILATERAL-STEP1.md`, LEGS `DESIGN-STEP2-LEGS.md`, STEP3 `DESIGN-STEP3-OFFERED.md`, REST
`DESIGN-BILATERAL-REST.md`, BEHIND `DESIGN-BOND-BEHIND.md`, 15.19 is `ARCHITECTURE.md` 15.19. Numbers are
marked (m) measured or read at `4bb1ccd`, with where; (c) computed, with how; (e) estimated. **CHOSEN HERE** marks a
choice with its reason. New script names follow `NAMING-AUDIT.md` 10 (`Kpf<Scope><Verb>[Qualifier]`) with one new
qualifier, `HoldingFee`; they are proposed, not fixed.

## 0. What this settles, and what stays unsafe

**Settled here.**
1. **One entrance** (Part A). `buy`, `sell`, `book`, `show` and `executor run` serve both forms. No `--reserve FILE`
   means a bilateral position; no `--fee-bps` means no fee. With no flag a user gets a bilateral position with no fee,
   the founder's nine tenths. All of it is tool, and the gate of the feature `bilateral` goes.
2. **A holding fee in every cell** (Part B, amended after its second reading). One signed number a unit a day, agreed
   by both sides at entry; above zero the long pays the short; either side may pay, in both forms. A bilateral leg with
   a fee is 129 bytes, the number coming from the orders' template; five twins, each refusing a position with no fee.
   Built first as three of them and a flag in the count, in a library of both families of 92, touching none of the 75:
   a position with a fee is then neither merged nor netted until the other two are built (B.9). A reserve-backed leg's
   number becomes signed; a fee a reserve pays is bounded by 30 days of it held in the reserve's basis, with a term of
   30 days at the most, and 20 of the 75 change (B.5): written again from the second reading's designs, and read once
   more before any code. That half rides in one library with steps 4 and 5.
3. **One flag** (Part C). `--fee-bps N` means in both forms "this side pays its counterparty N basis points of the
   entry's notional a day; below zero, what it is paid". The forms differ in where the number is written and in how
   long a cross payer's fee is counted between two payments.
4. **What stays asymmetric** (Part D), each row with what would reopen it.
5. **The order of building** (Part E for Part A; B.9 for Part B).

**Not given, said first.**
1. A reserve-backed position is backed by a reserve that a lie nobody disputes can still empty. Step 1 narrows X15 (a
   dispute period of 600 DAA at the least, a withdrawal by the holder alone) and does not close it: an attacker's own
   position still writes a ledger note another's reserve pays (T31-1, step 4). Decided: nothing of worth in a reserve
   before the payout limit (step 5). Cells 3 and 4 below carry this.
2. A bilateral position: a lie nobody disputes within 600 DAA takes the other side's margin in it (T29-9). Step 3's
   watch and delegate are built and have run on no node.
3. A holding fee protects nobody. It is a payment between two sides that agreed to it.
4. A fee a reserve pays, once built, is a flow its holder cannot end but by a call, unless the entry names a term (B.5,
   11): the holder is told so before it signs.

## 1. What this rests on

| Fact | Where (at `4bb1ccd`) |
|---|---|
| A bilateral position's moving part is 183 bytes; the form is the length; a byte more is a new form | STEP1 1.1, 1.2 |
| A leg is 111 bytes. A bilateral leg's 33..66 is its committee; a reserve-backed leg's 33..66 is its time, how long before that time its fee is counted from, its fee a unit a day, and nothing | `docs/spec/forms.md`, "The fixed part"; `KpfOrderMatch.sil` 277; `KpfBackedOpenLeg.sil` 207-246 |
| Four scripts show a bilateral leg whole, each typed 111 bytes: `KpfStmtAnswerRow` (`byte[111] leg`, line 151), `KpfBiAnswerPrice` (`byte[111] leg`), `KpfBiMerge` (`last1` and `legs2`), `KpfBiNet` (`legs`). `KpfOrderMatch` writes one | the scripts |
| No other bilateral script reads a leg: `KpfBiState` takes the terms and the root (`form`, 122 bytes, line 139); `KpfBiAnswerWithdraw` and `KpfBiAnswerClose` read the rows' sums and chains as given; the hand-over, the addition, the close by both, the offered side, apply, void and dispute see the root as a hash | `KpfBiState.sil` 139; `KpfBiAnswerWithdraw.sil` 217, 295 |
| A withdrawal writes the position again with the last row's second chain as its root and A's gain moved into A's margin | `KpfBiState.sil` 242-256 |
| `KpfStmtAnswerRow` is one of the default build's 75 | `thin_artifacts.rs`, `SCRIPTS` |
| Orders hold the hash of a 201-byte template; `KpfOrderPlace` and `KpfOrderCancel` see only the hash; `KpfOrderMatch` types it `byte[201]` | STEP1 1.4; `KpfOrderMatch.sil` 135 |
| `KpfOrderMatch`: 3,061 bytes (m, the pinned manifest), 25 arguments, 119 of 244 stack places at its deepest run (m, LEGS "As built"); its first writing asked 245 and was written again in blocks (LEGS 128) | as said |
| The reserve-backed fee: a unit a day, 0 to a two-hundredth of the entry, ticks of 864 DAA, 10^6 ticks at most, rounded up, off the user's gain, paid where the leg closes; a leg with a fee an eighth of the largest at most | 15.19; `KpfBackedOpenLeg.sil` 234-246; `KpfBackedAnswerRow.sil` 372-393 |
| A fee of nothing is taken wherever the reserve-backed form reads one, and runs no fee code | `KpfBackedOpenLeg` 241 (`hfu >= 0`); `KpfBackedAnswerRow` 381 and `KpfResCallClose` 219 (`if (hfu > 0)`); `KpfBackedNet` (`cs == 0` asks `fp == 0`); `KpfBidPlace` 118 (`fmax >= 0`) |
| `leg open --fee-bps N` turns N into a unit's fee at the entry, rounded down, and writes a negative N as nothing | `reserve_cmds.rs` 3693 |
| The default market: maintenance 500 basis points, tolerance 50, liquidation fee 50, max delay 100 DAA | `cmarket.rs` 134-142 |
| A library takes no script after its genesis: `KpfLibCopy` copies a script already under the id | `KpfLibCopy.sil`, its header |
| The library of both families: 89 scripts, 90 copies, 9 KAS a copy by the tool's rule (810 KAS); 8 KAS fits a block | STEP3 "As built, part A" |
| The default build passes 979 tests; the build with `bilateral` 1,182 | the message of commit `aae565d` (not run here) |
| 16 test targets ask for the feature (9 in `kpf-protocol`, 7 in `kpf-cli`); 39 lines under `crates/` say `cfg(feature = "bilateral")` | the two `Cargo.toml`; a search |

## Part A. The skeleton as the user meets it: one entrance, two switches

### A.1 The four cells as built

| | No holding fee | A holding fee |
|---|---|---|
| **Without a reserve** (both sides isolated: a bilateral position) | built, behind the feature: `order place`, `order match`, positions of 183 bytes | **not built**: Part B |
| **With a reserve** (the user's side isolated, the other side cross: a reserve-backed position) | built: a leg whose fee is nothing, at no cost (section 1) | built: `leg open --fee-bps N`, N from 1 to 50 |

### A.2 One entrance

The rules:
1. `--reserve FILE` given: the reserve-backed form, under that reserve. Not given: the bilateral form. A command that
   names an object's file reads the form from the file, as every verb of both forms does today (`lib.rs`, `form_of`).
2. `--fee-bps N` given: rows and entries with a holding fee, N being the most this side pays a day (negative: the
   least it is paid). Not given: no fee.
3. No flag: a bilateral position with no fee.

| What the user asks | Without `--reserve` (bilateral) | With `--reserve FILE` (reserve-backed) |
|---|---|---|
| `buy` / `sell` at a limit | first the offered sides of the market whose effective entry crosses the limit (`offer take`, a transaction each); then each resting order of the other direction that crosses, by an order of the user's own at the limit and a match sent at once (`order place`, `order match`); what is left rests as the user's order | as today: the best offered positions taken; what is left is said, or with `--rest` placed as a bid (`bid place`) |
| `buy` / `sell --position FILE` (to leave) | the side offered at the limit (`offer place`), taken by whoever pays; `--close` closes alone at the feed's price instead (a statement: about two minutes) | as today: the position handed to the best bids |
| `order place`, `order match`, `order cancel`, `order refund` | as today | refused, naming `bid place` and `offer place` |
| `offer`, `bid`, `position`, `leg`, `statement` | the form from the file, as today | the same |

**CHOSEN HERE: a bilateral `buy` is an order and a match until `KpfTFill2` exists.** The founder's tenth ("taken by
whoever chooses to take it") then needs no new script: a taker's loop takes a resting order by placing a crossing
order and matching it, two transactions of about 12 s together (m: 6.2 s and 5.9 s, LIVE-35 line 14; a second placement took 4.4 s). `KpfTFill2` makes it one
transaction; STEP3's open question 7 calls it convenience, not safety. Either way the resting order is matched at
any price within both limits: only `order cancel` protects a stale limit (the help of `order place`).

**CHOSEN HERE: no `--fee-bps` means no fee in both forms.** A reserve-backed `buy` today takes rows with a fee and
counts the fee owed into the price (`reserve_cmds.rs`, `trade_cmd`). Under one meaning it takes them only when told
the most it pays. This changes what a reserve-backed `buy` takes: it is in E.3 for the founder.

### A.3 One book

`book --dir DIR --market M.json [--reserve FILE ...] [--committee FILE] [--price KAS] [--form any|bilateral|reserve-backed]`:
every bilateral order, offered side, reserve-backed offer and bid of the folder in the market, on one price axis, best
first. Each line says its two switches and what it is:

```
XAG/KAS                                                 index 17.40 (feed)
ASKS (whoever takes it holds a long)
  17.46   2.0   isolated     no fee          order; expiry soft 13:05; counter margin asked 5 %
  17.47   1.0   isolated     pays 1.00 bp    order (the long pays the short 1 bp a day)
  17.48   1.0   isolated     no fee          offered side, effective entry, one leg
  17.50   3.0   reserve R1   no fee          offered long; R1 holds 2.1 times its requirement
BIDS (whoever takes it holds a short)
  ...
NOT RANKED: an offered side of a committee below the line; a max delay below 50 DAA
```

- A bilateral order stands at its limit; an offered side of one leg at its effective entry (STEP3 6.3), less the fee
  owed to the present where its leg carries one; one of several legs beside the book, as today.
- A reserve-backed line names its reserve by the file's name (never a hash) and says what it holds against its
  requirement (WHOLE 4.7).
- A fee is said as the taker of the line would pay it: of an ask, the long's; of a bid, the short's.
- `--form` narrows; `any` is the default. Today `book` without `--form` is the reserve-backed book and `--form any`
  is refused (`lib.rs`, the dispatcher).

### A.4 `show`, `executor run`, the watch's loop

- `show --object FILE` reads the form from the file. Today it sends every file to `reserve_cmds::show_cmd`. Of a
  bilateral position it says the legs, both margins and counter margins, both side cooldowns and their parity, the
  prices promised, and of each fee leg its fee a day and what is owed to the present; of an order, an offered side
  and a statement what it says; of a statement with `--prices`, its first wrong point, as for the reserve-backed form.
- `executor run --dir DIR` reads every object of the folder by its form. Over bilateral positions of `--keys` or
  `--watch-for` it is STEP3's loop (`bwatch.rs`); for each `--reserve FILE` given it does the reserve-backed duties
  in the same round. Today the presence of `--reserve` picks one loop or the other.
- A job's name means one thing: `keep` is every keeper's duty the form has (bilateral: apply, void, lapse, dismiss;
  reserve-backed: those, `notes` and `expire`); `watch` disputes and answers; `liquidate` uses the participant's own
  key; `take` is the taker's own (KOB's sense) with `--take-max`: offered sides and resting orders of the bilateral
  form, offers of the reserve-backed. `take` is never an Executor's act for another (GLOSSARY, "Chosen while
  renaming").

### A.5 The bilateral form in the default build

The gate's reason (STEP1, review S1): no library of the default build holds a bilateral script before step 2. Steps
2 and 3 are built; the tool refuses mainnet (the help's first line), and the bilateral commands every network but
testnet-10 (`bilateral_cmds.rs`, its help). Removing the
gate changes no compiled byte. What it costs, and the two ways to make the default library:

| | One binary, the library of both as the default (recommended) | One binary, the 75 as the default | The gate kept |
|---|---|---|---|
| `library create` writes | the library of both families: 94 scripts with Part B (89 today), 9 KAS a copy, 864 KAS with a fee pool (c: 96 outputs; SW-11), 855 without; of 89, 819 and 810; `--form reserve-backed` the 75 | the 75: 7 KAS a copy at the rule's least, 539 KAS with a fee pool (c: 77 outputs; SW-11), where its own default is 2 copies at 10 KAS (152 outputs, 608,000 of storage mass: SW-11); `--form bilateral` the library of both | the 75 |
| Its genesis's storage mass | 426,667 of 500,000 at 9 KAS with a fee pool (c: 96 x 4 x 10^12 / 9 x 10^8; SW-11) | 440,000 at 7 KAS with a fee pool (c: 77 x 4 x 10^12 / 7 x 10^8; SW-11) | |
| Tests in the default run | at `53bb77c` 988 and, with the feature, 1,204 (m); one run of both after the gate goes ("As built, Part A"): 17 targets lose `required-features` | the same | 988 |
| The help | one list: `BILATERAL_COMMANDS` joins `COMMANDS`; `help_cli.rs` holds it | the same | two |
| `kpf-artifacts check` | pins the 75 and the bilateral list in every build | the same | the bilateral list only with the feature |

**Recommended: one binary, and the library of both as the default.** The one entrance is the default; a library made
by default then serves all four cells, and a folder holds objects of one library. The cost is 325 KAS a library more
than the 75 alone (c: 864 - 539, both with a fee pool; SW-11), paid once by whoever makes it. The 75 stays for a deployment of reserves alone.

### A.6 What a user is told before it signs, cell by cell

| Cell | It faces | What backs its gain | What it pays by the day |
|---|---|---|---|
| **No reserve, no fee** | one participant, by key: the owner of the order matched, or later the taker of a side offered. A `buy` against a resting order is two transactions: until its match lands, anyone may match the user's crossing order first (at no worse a price: it stands at the resting order's limit, its least fill all of it), the resting order's tip going to whoever matches first; and a race can leave it resting at that price (SW-4) | the other side's margin in the position, at least the counter margin this order asked, at most all of that margin; nothing beyond it. "A lie nobody disputes within 600 DAA takes your margin: run your watch or a delegate" | nothing. Each operation pays its network fee and the oracle fee, 0.002 KAS (m: `ORACLE_FEE`), which stays in the copy of the script it used: the bilateral library has no fee pool, so it reaches no committee (SW-3) |
| **No reserve, a fee** | the same | the same; the fee it is paid is part of its gain, so also bounded by the other side's margin | "you pay (or are paid) N bps a day of the entry's notional: X KAS a day at this size; counted from the match; paid at each withdrawal, close or liquidation; at a constant price your margin above the maintenance less the tolerance lasts D days" |
| **A reserve, no fee** | the reserve's holder (one key), and through its reserve every other user of it (its gross shown) | that reserve, as far as it holds; and, once step 5 is built, at 5 % of it at once and 2 % an hour. "Nothing of worth in a reserve before step 5: a lie nobody disputes can still empty it (T31-1)" | nothing |
| **A reserve, a fee** | the same | the same | "you pay the reserve's holder N bps a day: X KAS a day, off what your leg gains, paid where the leg closes"; once B.5 is built, or "the reserve's holder pays you N bps a day until DAA d (30 days at the most), paid at your mark or where the leg closes; a leg that lost is marked at its own entry" (B.5, 13) |

Said beside the cells (SW-13): an offered side of a bilateral position is taken whole (`KpfOfferTakePart` is the
reserve-backed form's alone); a bilateral statement sent is waited for until its time and killed where it has not
landed, where a reserve-backed one is sent and the command returns; and only a reserve-backed library made with
`--committee` has a fee pool. A reserve-backed `buy` with no `--fee-bps` shows the offers whose leg charges a fee and
takes none of them unasked, saying the flag that takes them (SW-14).

### A.7 What is tool only

| Item | Tool only |
|---|---|
| The gate removed; the default library chosen | yes (no compiled byte) |
| `buy` / `sell` without `--reserve`; `--rest`; `--close` | yes |
| `--fee-bps` as one flag on the reserve-backed commands; a negative refused there as not built (B.9, piece 0) | yes |
| One `book`, `show` by the form, one `executor run` over both forms | yes |
| The four cells' sentences | yes |
| `--fee-bps` on a bilateral order, a bilateral position with a fee, and a fee a reserve pays | **no**: Part B, three twins and a library of 92 first, two twins later; 20 of the 75 changed, with steps 4 and 5 |

## Part B. A holding fee in every cell: one signed number (written again after its review)

Amended after its second reading (SB-1 to SB-12).

Written again on 3 December 2026, after the review below ("Read against the code") judged the first writing "not
yet"; read again the same day ("Part B read again", the last section: the bilateral half "build after these changes",
the reserve-backed half "not yet"); amended in place after that reading. Both readings stay below as the record. Read
at `84173bc` (scripts, Rust and docs by `git show`; no script or crate changed between `54fce3f` and `84173bc`;
nothing compiled, run or measured here), and by the founder's word of 3 December 2026: nobody takes a side as a role,
and "there are only users, and what is paid is the difference". Numbers are (m) measured or read, with where; (c)
computed, with how; (e) estimated. Nothing of this part is built.

**The bilateral half** (B.2 to B.4, B.6, B.7 rows 1 to 11) **is built first, as B.9's first piece**: three twins and a
flag in the count, in a library of both families of 92. **The half with one side behind a reserve** (B.5) **is built
from its third writing**, after the third reading (the last section) and with its changes.

### B.1 The principle

A holding fee is a term of a leg: one signed number, a unit a day, that the leg's two sides agree at its entry, as
they agree its price. Both sides are participants, isolated or cross, and the sign names which of them pays the
other; only that one number moves between them. No side is paid for standing on a side: it is paid what the other
side agreed to pay it, and nothing else.

So "the user pays the reserve's holder, never the reverse" is no rule. A fee that a reserve pays is designed here
(B.5) and is not built; until its scripts are built, the tool refuses it as "not built", as it refuses a bilateral fee
until B.9's first piece is built.

### B.2 Who pays: one rule for every form

**On chain by direction, to the user by side. CHOSEN HERE.** A leg's fee is signed: above zero the long pays the
short, below zero the short pays the long; a leg with no fee says none. The same number means the same in both forms.
By direction, because a leg says its direction and not its owner's side, and a merge turns the second position
(`KpfBiMerge` 177-179): the turn flips the direction and swaps the keys together, so "the long" names the same key
after it and no byte of the fee changes (c). To the user the tool says it by side, because that is what a user
signs: `--fee-bps N` is what this side pays its counterparty a day, N basis points of the entry's notional; below
zero, what it is paid. A long's N is the leg's +N, a short's N the leg's -N.

**Rounding follows the switch, not a role.** Against the payer where the payer is isolated (15.19: a day's fee
rounded down, its count rounded up). Against the payee where the payer is a reserve, so that what a reserve can owe
never passes what its basis holds for it (B.5).

**How two orders reach one number** (SB-11).

> REPLACED on 8 December 2026 by the founder's decision, one book a market: (b) and its three books a market (SW-5) are no more; (c) is built on the live forms, `docs/DESIGN-ONE-BOOK.md`.

| | How | Who fixes the number | Sound | Its cost |
|---|---|---|---|---|
| (a) Bounds, the sender picks | each order says the most it pays a day (below zero, the least it is paid); the match takes a number in both | the match's sender, anywhere in the band, for the position's life | no: the band is sold to the sender | the order's state 9 bytes more: `KpfOrderPlace`, `KpfOrderCancel` and `KpfOrderMatch` twinned; the match 27 arguments |
| (a') Asks, the second picks | each order says what it asks to be paid; the leg pays the difference | whoever crosses second: it reads the first's ask | no; with a bound it is (a) | as (a) |
| (c) One book: the resting order's fee | the resting order names the fee it asks; the order that crosses says the most it pays, and takes it | the resting order: the one whose output landed first (two landing reads; a tie at one DAA score to the long), price-time priority | yes (SB-11) | as (a), and SW-1 below |
| (c') The midpoint of two bounds | each order a bound; the match writes their midpoint | nobody | yes | as (a), and SW-1 below |
| (b) The book's number | the orders' template holds one signed number; both orders hash it | both owners, by signing the same template | yes | the template 201 to 210 bytes; `KpfOrderPlace` and `KpfOrderCancel` unchanged (they take its hash, `byte[32] tpl`: m, their entries); the match's twin takes no argument more; three books a market |

**Recommended: (b), first. Why, said plainly** (SB-11). Not the arguments: a match's twin of 27 arguments likely fits
(e: its twin of 25 asks 119 of 244 places at its deepest run, m, `KpfOrderMatch.md` 76-77). The reason is SW-1. Under
(c) or (c') an order's state changes, so the no-fee orders either take the new state too, and an unreviewed script
then makes positions on which no fee was agreed (two bounds that overlap at nothing), or they keep the old state, and
then no-fee orders and fee orders cannot meet: the books split again, as under (b). Under (b) every no-fee order,
match and position stays on today's reviewed scripts: a 201-byte template is the no-fee book, which `KpfOrderMatch`
alone opens; a 210-byte template is a fee book, which its twin alone opens. What (b) costs the founder's picture:
nothing for the nine in ten who share the no-fee book; a fee user never meets that book.

**The named alternative: (c), one book.** Its change: the three order scripts (`KpfOrderPlace`, `KpfOrderCancel` with
its refund, and the match) twinned, the order's state 9 bytes more (one signed number), the match's twin at 27
arguments with two landing reads, and the no-fee orders' state decided as above. It is reopened where the fee books
prove thin (B.11, 6).

> REPLACED on 8 December 2026 by the founder's decision, one book a market: (b) and its three books a market (SW-5) are no more; (c) is built on the live forms, `docs/DESIGN-ONE-BOOK.md`.

**How many books a market needs** (SW-5). The market file names its fee books, outside the body its id hashes
(`cmarket.rs` 90). CHOSEN HERE: three by default, no fee, +k and -k, k the market file's (1 bp unless it says). A fee
fixed for a position's life is a choice of which side pays for time, not a rate that follows a venue: one level each
way lets either side be paid, and more levels split thinner books. If nine users in ten agree no fee (the founder's
estimate), the two fee books share the tenth. `order place` refuses a book the market does not name, unless `--force`.

**What the user types and is shown.**
- `order place --fee-bps N` (bilateral): the order goes into the book of N for its side. Before it signs: "you pay
  1.00 bp of the entry's notional a day: 0.02 KAS a day at this size, counted from the later order's landing, paid at
  each withdrawal, close or liquidation; a fee you are paid is paid no further than the other side's margin; at a
  constant price your margin above the maintenance less the tolerance lasts 150 days" (c: 200 KAS of notional, a margin
  of 12 KAS, the line at 4.5 %, 9 KAS: 3 KAS over 0.02 a day); and "a position with a holding fee is not merged or
  netted: not built".
- `buy` / `sell --fee-bps N` (both forms): meets every no-fee line and each fee line whose fee for this side is N or
  less; with no flag, no-fee lines alone (as built, A.2). A line that pays the user is within any N of 0 or more. Lines
  passed over for their fee are listed with the flag that takes them.
- `book`: each line's fee as its taker would pay it ("you pay 1.00 bp a day", "you are paid 1.00 bp a day"); two lines
  of different books that cross are marked "of different fees: they do not match".
- `leg open --fee-bps N` and `bid place --fee-bps N` (reserve-backed): below zero, the reserve's holder pays the user
  (B.5). Both sign the entry, as today. Not built: refused until B.5 is.
- The taker of an order nobody matched sees that order's line and its fee for the taker's side. `buy` meets it by a
  crossing order of that order's template, so the taker signs exactly the number it was shown.

### B.3 The bilateral leg of 129 bytes, and when its fee is paid

| Bytes | Push | What | The row's twin reads it at |
|---|---|---|---|
| 0..33 | `0x20` + 32 | the market | the head of a leg that leaves (`said` 24..108), as `KpfStmtAnswerRow` 286 |
| 33..66 | `0x20` + 32 | the committee | the head; the price's twin, for the citation (`KpfBiAnswerPrice` 225) |
| 66..75 | `0x08` + 8 | the scale | 67..75 |
| 75..84 | `0x08` + 8 | the price limit | 76..84 |
| 84..93 | `0x08` + 8 | the size | 85..93 |
| 93..102 | `0x08` + 8 | the direction, 1 or 2 (A long or short) | 94..102 |
| 102..111 | `0x08` + 8 | the entry | 103..111 |
| 111..120 | `0x08` + 8 | the fee a unit a day: signed, never 0, its size at most the match's price over 200 | 112..120 |
| 120..129 | `0x08` + 8 | `from`: the DAA score it is counted from | 121..129 |

- **The first chain** folds `blake2b(prev + leg)`: a preimage of 161 bytes where a leg of 111 makes 143 (c). A script
  typed 111 cannot open a fee leg, and one typed 129 cannot open a leg of 111.
- **The second chain** writes the leg at the row's price with its clock moved: `lg[0..103] + row[0..8] + lg[111..120]
  + i9(from')`, 103 + 8 + 9 + 9 = 129 bytes (c). This closes SW-7: `lg[0..103]` already ends with the entry's push at
  102, as `KpfStmtAnswerRow` 344 writes `lg.slice(0, 103) + row.slice(0, 8)`.
- **What passes a fee leg on unread** (SW-8, SB-8): `KpfBiState`, `KpfBiAnswerWithdraw`, `KpfBiAnswerClose`,
  `KpfStmtApply`, `KpfStmtVoid`, `KpfBiDeposit`, `KpfBiHandOver`, `KpfBiCloseBoth` and the offered side's two scripts
  see the root as a hash. `KpfStmtAnswerRow` and `KpfBiAnswerPrice` (`byte[111] leg`) and `KpfBiNet`
  (`legs.length == 111 * n`, line 132) refuse one by its length. `KpfBiMerge` opens only `last1` and `legs2` (157, 166)
  and would pass on a fee leg hidden in `prev1`; the count's flag below makes it refuse every position with a fee,
  whatever its legs show. No built script misreads a fee leg.

**The count's flag** (SB-8; every reader read at `84173bc`). A bilateral moving part's count (bytes 157..165) is
`n + 1000 m`: n its legs, m its mark (0 or 1: it may be merged across markets). The match's twin writes
`1 + 1000 (2 + m)`. A search of `contracts/*.sil` for `MARK` and for the slice 157..165 finds these readers alone:

| Reader | What it does with the count | With the flag |
|---|---|---|
| `KpfOrderMatch` 278 | writes `1 + MARK (g / 3)` | unchanged: the twin writes the flag |
| `KpfBiMerge` 149-156, 258 | `n = count % MARK`, `mk = count / MARK`; asks the two marks equal and `mk <= 1` | refuses every flagged position, alone, with an unflagged one or with another flagged (`mk` is 2 or 3); the engine test "a mark of 2" (`bilateral_legs.rs` 571-574) already asks it of a count `1 + 2 MARK` (read, not run) |
| `KpfBiNet` 129-132, 353 | `n = count % MARK`; two legs or more, each 111 bytes; writes `left + MARK (count / MARK)` | refuses a fee position by its legs' length (in the first piece it has one leg); carries the flag where its twin nets |
| `KpfBiAnswerWithdraw` 220, `KpfBiAnswerClose` 219 | `count % MARK` is the number of rows | unchanged: `% 1000` is n |
| `KpfBiState` 233-256, `KpfBiDeposit` 113, `KpfBiHandOver` 137, `KpfOfferTakeBilateral` 129 and 176, `KpfBiCloseBoth` 75, `KpfBiAnswerPrice` 141 | carry the moving part by slices, or hash it whole | unchanged |
| The model, `bilateral.rs`: `legs_n` 413, `marked` 418, the check of a position 506, the match 685, the merge 1590-1591 and 1648, the net 1841 | `marked` is `count / MARK == 1`; the check refuses `count / MARK` outside 0 and 1 | `marked` becomes "`count / MARK` odd"; the check takes 0 to 3, a flag only with a 129-byte leg; the merge's model refuses a flag ("not built") |
| The tool, `bilateral_cmds.rs` 343, 639, 1958, 1965, 2457, 2805 | says "marked" from `marked()` and the legs from `legs_n()` | also says "a holding fee" of a flagged position |

So no built script merges or nets a position with a fee, and every other carries it as it carries any position. No
built script changes.

**The fee at a statement's time `t0`**, as `KpfBackedAnswerRow` counts it (372-393):

    day   = quoteAt(size, scale, |fee|)                              a day's fee for the leg, rounded down
    ticks = (t0 - from) / 864, rounded down; 0 where t0 <= from; 1,000,000 at the most
    F     = (day / 1000) x ticks + ((day % 1000) x ticks + 999) / 1000          rounded up
    from' = from + 864 x ticks

A pays where it is long and the fee is above zero, or short and the fee below: A's gain (`row[8..16]`) is then less by
F, and otherwise more by F. No other sum of the row changes. The prices promised are written from the counter margins
alone, as today: at the price promised a payer's loss is the counter margin and the fee owed, and `show` says both.

| Event | The fee | Where |
|---|---|---|
| A statement's row (a withdrawal, a liquidation, a close) | counted to `t0` in A's gain: the withdrawal floor, the maintenance and the dues see it | the row's twin |
| A withdrawal applied, either side's | **paid**: the last row's gain moves into the margins (`KpfBiState` 246-256) and the second chain writes `from'`; whole ticks, so the part of a tick stays owed | the row's twin; `KpfBiState` unchanged |
| A close alone, a liquidation | paid with the dues | unchanged |
| A close by both | what both sign | unchanged |
| A merge | nothing: each leg keeps its fee and `from` | the merge's twin; refused until it is built (the flag) |
| A net | B.4 | the net's twin; refused until it is built |
| A hand-over, an offered side taken, an addition | nothing: the newcomer has what is owed | unchanged |
| A match | `from` written: the later of the two orders' landings | the match's twin |

**Bounds** (SW-9's reason). A fee leg is an eighth of a leg's bound (`n / sc <= (MARGIN_MAX / pm - 1) / 8`, as
`KpfBackedOpenLeg` 245 holds it). Then a day is at most `MARGIN_MAX / 1,600` and F at most 1,000 days of it, 5/8 of
`MARGIN_MAX`; a fee leg's whole term in A's gain is at most 6/8, six legs at most 6 `MARGIN_MAX`, below the 8
`MARGIN_MAX` a 64-bit number holds (c: `MARGIN_MAX` is 2^60 - 1).

**The thousand days at an end** (SB-12). They are an overflow bound at a withdrawal, which moves `from'` only by the
ticks it pays. A close or a liquidation ends the position, and a fee more than 1,000 days unpaid is then forgiven. At
1 bp a day a payer gets there whose margin stays above 14.5 % of the notional (c: the 4.5 % line and 10 % for 1,000
days) where neither side withdraws for 1,000 days. The payee ends it by a withdrawal of its own, which pays the fee
(the table above); the tool says to either side how many of the thousand days are left.

### B.4 The five bilateral twins

Each is a twin of a built script, and **each refuses a position with no fee** (SW-1), so the reviewed scripts stay
the only ones that touch a position on which no fee was agreed. **The first piece is the first three** (B.9); the
merge's and the net's twins come after, in a later library.

| Twin (proposed name) | Of (m: its page or pinned manifest) | Refuses no fee by | What it asks beyond its twin | Bytes, arguments, stack of 244 |
|---|---|---|---|---|
| `KpfOrderMatchHoldingFee` (first piece) | `KpfOrderMatch`: 3,061 bytes, 25 arguments, 119 places at its deepest run | the template typed 210: a book of no fee (201) is not its | `k` at 201..210, hundredths of a basis point, signed, 1 to 5,000 in size; the unit's fee by the split product `(x / 10^6) k + ((x % 10^6) k) / 10^6`, rounded down, refused where 0 (SW-10); the eighth; `from` the later of `OpTxInputDaaScore(j1)` and `(j2)`; the leg's two numbers in the root; the count `1 + 1000 (2 + m)` (B.3) | about 3,200 (e); 25; about 125 (e) |
| `KpfBiAnswerRowHoldingFee` (first piece) | `KpfStmtAnswerRow`: 2,694, 20 arguments, stack not measured | `byte[129] leg`; it answers only a row whose chain it opens (a point beyond the trace and a row of the seed chain stay with its twin, which answers them with no leg) | B.3's count; the direction 1 or 2 alone, so the options' code is left out; a fee leg out of its bounds makes its row wrong | 2,600 to 2,900 (e: the options' code out, the fee's in, as `KpfBackedAnswerRow`'s fee and mark path cost 283 bytes (m: 7,778 to 8,061, 15.19)); 20; not known |
| `KpfBiAnswerPriceHoldingFee` (first piece) | `KpfBiAnswerPrice`: 1,599, 22 arguments, 111 places | `byte[129] leg` | the type alone: the price and the committee are at the same bytes | about 1,600 (e); 22; about 111 (e) |
| `KpfBiMergeHoldingFee` (later) | `KpfBiMerge`: 2,445, 12 arguments, 172 places (`KpfBiMerge.md` 50-52) | unless a position is flagged (SB-8) | the lengths (`last1` 111 or 129, a mask of `legs2`); the turn as built; **both sides sign where a position is flagged**: the flag says that a fee is there, not who pays it (B.10 row 5); the flag written | about 2,650 (e); 13; about 180 (e) |
| `KpfBiNetHoldingFee` (later) | `KpfBiNet`: 3,843, 12 arguments, 148 places (`KpfBiNet.md` 46-47) | unless the position is flagged | the table below; a netted fee leg an eighth of a leg's bound and its unit at most the limit over 200 (SW-9); the flag carried | about 4,350 (e); 13; about 170 (e) |

New script bytes: about 14,400 (e), of which the first piece 7,400 to 7,700 (e: 3,200, 2,600 to 2,900, and 1,600). The
library of both families goes from 89 scripts to 92 with the first piece, to 94 with the rest. On SW-10: `x * k`
alone passes 64 bits above `x` = 1.8 x 10^15 (c: 9.22 x 10^18 / 5,000), and a unit raised to 1 would pass the cap
where the price is below 200 sompi a unit; the split product stays within `x / 200` and 5 x 10^9.

**The net's twin, by pair** (SW-2, SB-9). **CHOSEN HERE: where `T` is read, one signature, of the side an early `T`
costs.** `T` is the landing of the net's input `f`, never after the transaction, so a sender can only choose it early.
`T` is held at or after both legs' clocks (c: a `T` before a clock would count a leg's fee from before its clock, and
`KpfBiNet` 258 holds `f` only to the position cooldown, which a withdrawal's `from'` can pass). Then an early `T` only
moves fee from the net to later (same direction) or forgives the cancelled part's fee between `T` and the net
(opposite directions); in both it costs the side the fee is paid to on balance, and that side's signature alone lets
the net read `T`. One side nets without the other online, under `KpfBiNet`'s own rule of times (T32-2).

| The pair | Their fees | The rule | Signed by |
|---|---|---|---|
| Same direction | one payer (fees of one sign, or one of them none) | one leg by `KpfBackedNet`'s fold (its fee's block, 186-228): the merged unit the least that charges the summed units no less a day than the two; `from` the later of the two less the earlier leg's part of a day's fee of the ticks between, both rounded up, against the payer. From the later `from` on it owes no less than the two and at most two ticks' fee more (m: 15.19, `tests/fee_model.rs`, 3,000 pairs at twelve times each). No time read | as `KpfBiNet` |
| Same direction | two payers | each leg paid to `T` (at or after both clocks), and the merged leg's fee the signed sum from `T`. What moves at the net changes with `T` by `T x (day1 - day2)`; the rest is owed from `T` | the side paid on balance: the payee of the larger day; with equal days `T` moves nothing, as `KpfBiNet` |
| Opposite directions | equal signed units (both none among them) | the cancelled units owe each other at one rate a day, so what moves is fixed by the two clocks alone: the side that pays on the older leg pays `day(u) x ceil(abs(from1 - from2) / 864) / 1,000`, rounded up; refused where the clocks are more than 10^6 ticks apart; the rest of the larger keeps its fee and `from`. No time read; within a tick of what any statement after both clocks counts (c) | as `KpfBiNet` |
| Opposite directions | unequal units (a fee against none among them) | each cancelled part paid to `T` (at or after both clocks) | the side the cancelled parts pay on balance |

So the review's case (a long at +f against a short at -f, or a fee leg against a no-fee one, untouched for 30 days on
1,000 KAS: 3 KAS forgiven at 1 bp a day, 150 at 50 (c)) needs the signature of the side it would cost, and no `T` is
read without it.

**Twins or branches, said again with the drift** (SW-1).

| | Twins, each refusing no fee (recommended) | Branches in the built scripts |
|---|---|---|
| New code that can touch a position with no fee | none | the branches, in four reviewed scripts |
| `KpfStmtAnswerRow`, one of the 75 | untouched | changed: every reserve-backed library with it |
| A no-fee merge, net, price answer | as today | heavier by 2.35 %, 7.58 % and 0.13 % (m: the review's SW-11, of 4,263, 5,280 and 7,989 bytes) |
| Drift | each later correction made twice. Findings named on their pages so far: `KpfBiNet` ten, `KpfBiMerge` seven, `KpfOrderMatch` seven (m: L1 to L10, T32-2 to T32-9, S2, S4, T28-3 to T28-7) | one copy |
| The library | 94 scripts (92 with the first piece) | 91: two new, three changed |

Twins are safer for the nine users in ten who agree no fee, and they leave the 75 alone; branches are cheaper to keep.
**Recommended: twins**, with one rule against drift: a correction to one of the five is made to its twin in the same
commit, and the engine test of the correction runs on both.

### B.5 The form with one side behind a reserve under the same rule (written again after SC-1 to SC-11)

**Built from this writing** (the third reading's verdict, "build after these changes", and its "What follows from it",
the last section of this page). It replaces the two writings before it, which stay in the history. B.7 rows 12 to 19,
B.10 row 2 and Part C's row "How long" speak of the writing before; where they differ from this, this holds. Lines
below are of the scripts at `4b9fa31`.

Words. Side A is the side whose margin is in the position; side B is the side behind a reserve (in the 171-byte form
side A is always the side in the position and side B the side behind the reserve: a gap of the principles' list, not
a rule). Every rule below is written by the payer's switch and holds for either direction.

**The one regime.**

1. **The number.** A futures leg's fee a unit a day, bytes 50..58, is signed and anchored on the direction (B.2):
   above zero the long pays the short, below zero the short pays the long; nothing is no fee. Side A pays where it is
   long and the fee is above zero, or short and the fee below; side B pays otherwise. Its size is at most the entry
   over 200, and a leg with a fee is an eighth of the largest leg, whichever side pays.

2. **The end.** Every leg with a fee, of either sign, says in bytes 58..66 the DAA score after which its fee counts no
   more: after its clock and at most 30 days after it (`t0 + 864 x 30,000`), signed by both at the entry with the
   rest. A leg with no fee says nothing there, as today. After the end the leg stays with no fee; to go on, the two
   sign a new entry. The end exists because side B states no close (`KpfStmtState` 182-186 lets side B state kinds 9
   and 15 alone): a fee it pays would otherwise run until side A leaves or a call. It is put on every fee leg so that
   both directions keep one rule.

3. **The count.** At a time `t` (a statement's `t0`, a call's time, a bid's time):

       day   = quoteAt(size, scale, |fee|)                     a day's fee, rounded down
       clock = time - before                                    bytes 34..42 less 42..50, signed
       ticks = (the earlier of t and the end - clock) / 864     rounded down; nothing where not above nothing;
                                                                10^6 at the most (an overflow bound alone)
       F(t)  = (day / 1000) x ticks + ((day % 1000) x ticks) / 1000      rounded down

   Side A's gain is less by F where side A pays and more by F where side B pays. Rounded down for both payers: one
   rounding (SC-5). A count never passes `F(end)`, and a fee past its end counts nothing.

4. **Paid** where the leg leaves (a close, a liquidation, a split's end, a cancel) or is called, for either payee: it
   is in what the leaving note asks or pays, as a gain is. A mark leaves it with the leg as built (`KpfBackedAnswerRow`
   659-662, with the sign): the mark that asks the fee alone is **not built** (SC-1, SC-6), for with an end nothing is
   lost by waiting, and it would have let a position below its maintenance take up to the bound to its key.

5. **The bound.** Where side B pays, the leg's bound is `B = F(end)`: its fee from its clock to its end. It is held
   in the reserve's basis (its moving part's 121..129, "what the legs were entered at"): added at the entry
   (`KpfBackedOpenLeg`), taken off where the leg leaves (the six `KpfResApplyLeft*` that take futures legs, each from
   the leg it is shown). `KpfResAnswerWithdraw` 251 and `KpfResAnswerCall` 252 read the equity `has + sn - basis` and
   so see every bound with no change to them or to their traces. Where side A pays nothing is held: a fee owed to the
   reserve is in no number of it and its equity reads low by it, the safe side. The bound is the fee to the end, not
   30 days held until the leaving (SC-3): nothing is counted twice and nothing stays held after the end but until the
   leg leaves. On 1,000 KAS of notional: 3 KAS at 1 bp a day, 150 KAS at 50 (c: 0.1 and 5 KAS a day, 30 days).

6. **Why the basis never reads high** (c, held at the engine in step 2). What a leg owes at any time is at most its
   `B` (item 3). A part's day is rounded down, so the parts' bounds sum to no more than the whole's
   (`floor(a T / 1000) + floor(b T / 1000) <= floor((a + b) T / 1000)`, `a + b <= day`). A net's merged bound is at
   most what the two owed at its end (item 8), which is at most their two bounds. So the basis holds, beyond the legs'
   entries, at least the bounds of the legs that remain, and at most a few sompi more: at most 30 sompi a unit a net
   or a part (SC-7), which read low.

7. **The gate** (`KpfBackedOpenLeg` 314) sees this row and this leg's `B`: `has - owed >= gneed + B`, or
   `gneed + B <= gneed0`. It reads neither the basis nor another leg's `B`, so the sum of the bounds may pass what the
   reserve holds (SC-2). Such a reserve is callable at once, as after a price move, and the call is what stops its
   fees: until it lands, right statements pay them out. **The tool of side B refuses an entry that leaves its
   reserve's equity, less every bound, below its requirement** (the equity the scripts read, the new `B` in its
   basis), and says what it signs (item 11).

8. **A net** (`KpfBackedNet`, side A alone, the reserve not shown, so the basis does not move). Fees of one sign, or
   one of them nothing: one payer. Refused, for side B does not sign a net: fees of two signs (two payers), and two
   fees of two ends. The reviews' "the earlier end" is not built: netted at the earlier end, a side A that pays ends
   alone, at that end, the later fee it agreed to pay side B; and a side A that is paid leaves the later leg's bound
   beyond that end in side B's basis for good, read low and held for nothing (found by the model, step 1: up to a
   leg's whole bound). Two fees net where their ends are one: the tool lets the two sides agree an end at the entry
   (`--fee-until`). The merged day is the greatest unit that charges the summed units no more a day than the two
   (`cs`, the two days), rounded down for both payers. The merged end is the fee legs' end. Its clock is `K` ticks
   before that end, `K = floor(1000 x S / cs)`, `S` what the two legs owe at that end by item 3, which is their two
   bounds: the merged leg owes there `floor(day x K / 1000)`, at most `S` (as `day x K <= cs x K <= 1000 S`), and
   from the later of the two clocks to that end no more than the two, within a tick's fee (c: its day is at most
   `cs`, and its clock is where `cs` a day reaches `S` at the end, which is no later than the later clock). So what
   stays in a basis is the rounding alone: a sompi a unit a day and a tick's fee at the most (measured on 8,000 random
   pairs: 0.14 KAS at the most, on legs of up to 700 units at 50 bps). "Before" may be below nothing (224 goes).
   Where the merged unit is nothing (the summed units charge less than a sompi a day at a unit), the merged leg has
   no fee and the two's `S` is forgiven, at most 30 sompi a unit. Where side A pays, rounding down costs side B, which
   does not sign a net, up to a sompi a unit a day and a tick's fee, where 15.19 rounded it against side A: the price
   of one rounding.

9. **A bid** (`KpfBidPlace`, the five fills). A bid's most fee `fmax` is what its bidder, who becomes side A, pays a
   unit a day; below zero, the least it is paid. A fill takes a leg whose fee as side A pays it (`fee` of a long,
   `-fee` of a short) is at most `fmax`, and pays the seller less by the signed `F` to the bid's time: more where side
   B pays. `KpfBidPlace` takes `fmax` from `-MARGIN_MAX`, where it took 0: without it no bid could ask to be paid.

10. **A call** (`KpfResCallClose`, `KpfResCallCloseOneLeg`): each futures leg's due at the call's price is less or
    more by its `F` to the call's time, paid in the call's order with the gains; its note is applied by the `Called`
    leaving scripts, which take its `B` off.

11. **What each side is told before it signs** (the tool; both directions).
    - Side A that pays: "you pay N bps of the entry's notional a day: X KAS a day, from DAA c until DAA d; paid where
      the leg leaves or is called".
    - Side A that is paid: "the reserve's holder pays you N bps a day: X KAS a day, from DAA c until DAA d; paid where
      the leg leaves or the reserve is called, nowhere else (no mark asks it); to go on after d, you and the holder sign
      a new entry".
    - Side B that pays (SC-4): "your reserve pays N bps a day: X KAS a day, until DAA d (30 days at the most); B KAS
      off your reserve's equity at the entry, until the leg leaves; at a constant price nothing more by this fee; it
      ends earlier only by the other side's leaving or your reserve's call". The entry is refused by its tool where
      the equity less every bound would be below the requirement (item 7).
    - Side B that is paid: "your reserve is paid N bps a day: X KAS a day, until DAA d; paid where the leg leaves or
      is called; nothing is held for it".

12. **The payout limit** (step 5, not built; SC-10): `KpfResAnswerWithdraw` and `KpfResAnswerCall` do not read `owed`.
    Under a limit an IOU, of a gain or of a fee, is written while the reserve holds coins, and side B could withdraw
    ahead of it. A fee side B pays is covered by its `B` until the leg leaves, not after. Step 5's to close.

**What forces what** (SC-5). Forced by a script: the bound in the payer's basis (the reserve's switch, not the
direction), and a net's day not above the two where side B pays (`KpfBackedNet` spends no reserve). Chosen here: one
rounding of the count and of a net's day (down); one cap, never reached by a leg a script wrote; payment where the
leg leaves for either payee; the end on every fee leg. The cost of the one regime, said plainly: a fee paid to the
side behind the reserve also ends within 30 days, and the two enter again to go on.

**The 17 scripts, of the 75** (each read at `4b9fa31` for this list; none other computes a fee, writes a leg's
58..66 or moves the basis by a leg that leaves):

| Script | Lines | What changes, and why |
|---|---|---|
| `KpfBackedOpenLeg` | 213-214, 240-246, 278-285, 314 | the fee signed (`hfu >= 0` goes; `abs(hfu) <= e / 200`); the eighth where it is not nothing; the end: nothing where no fee, else after `t0` and at most 25,920,000 after; `B` into the basis where side B pays; `B` into the gate (items 1, 2, 5, 7) |
| `KpfBackedAnswerRow` | 378-393 | the count of item 3, signed by the payer: `d - F` where side A pays, `d + F` where side B pays; to the earlier of `t0` and the end; rounded down. The mark's row (662) takes the same signed `F` with no change of its own |
| `KpfResCallClose` | 217-230 | the same count to the earlier of the call's time and the end, signed |
| `KpfResCallCloseOneLeg` | 220-233 | the same |
| `KpfBackedNet` | 186-234 | item 8: one payer (two signs refused) and one end (two ends refused); the merged day rounded down; the end written at 58..66 (234 wrote nothing); the clock `K` ticks before it; "before" below nothing taken (224 goes) |
| `KpfBidPlace` | 118 | `fmax` signed (item 9) |
| `KpfBidHit`, `KpfBidHitOffered`, `KpfBidHitPart`, `KpfBidMatch`, `KpfBidMatchPart` | `feeOf` (118-133, 104-120, 117-133, 96-112, 99-115); 198, 181, 214, 173, 193 | `feeOf` by item 3 to the earlier of `upto` and the end, signed; the leg's fee as side A pays it at most `fmax` |
| `KpfResApplyLeft`, `KpfResApplyLeftCalled`, `KpfResApplyLeftMany`, `KpfResApplyLeftManyCalled`, `KpfResApplyLeftManyOption`, `KpfResApplyLeftManyOptionCalled` | 154-160, 175-181, 173-179, 198-204, 221-227, 244-250 | each futures leg that leaves takes its `B` off the basis where side B pays (item 5) |

Read and unchanged: `KpfResAnswerWithdraw`, `KpfResAnswerCall` and `KpfResAnswerRow` (the basis read as it is);
`KpfBackedAnswerMark`, `KpfResApplyMark` and `KpfResApplyMarkCalled` (a mark moves the entry alone: the clock, the end
and the fee stay in 34..66, so the bound stays; the basis moves by the gain); `KpfBackedOpenLegOption`,
`KpfBackedExpireLeg`, `KpfResApplyLeftOption` and `KpfResApplyLeftOptionCalled` (option legs alone: no fee);
`KpfOfferTake`, `KpfOfferTakePart`, `KpfBackedMerge`, `KpfBackedHandOver`, `KpfBackedAnswerSplit` (they move or part a
leg, its 34..66 copied whole); `KpfBackedAnswerWithdrawClose` and `KpfBackedAnswerOpenLeg` (they read the rows' sums);
`KpfBackedCancelLeg` and `KpfResCallVoidOpenLeg` (the note of kind 8 is applied by `KpfResApplyLeft` or its `Called`
twin, which takes the `B` the opening added); `KpfResVoidLeft` (a note it voids moved no basis); `KpfBidCancel` (it
hashes `fmax` as it is).

**A fee of nothing costs nothing new in bytes of an object**: the leg's 34..66 stay its time and three nothings, no
bound enters the basis, and no state, argument or output changes. What changes for every transaction that spends one
of the 17 is that script's own size, carried in its input; As built says each.

**Not settled here:** the payout limit (item 12); whether the founder keeps one regime at its cost (a fee paid to side
B also ends within 30 days) rather than exact counting (B.5's second writing, item 12: about 35 to 40 of the 75).

### B.6 The reader of a fee leg (SW-15)

A watch judges a fee row only where it knows `from`, which the match's twin writes into the root alone: the later of
the two orders' landings. The reader has it four ways, in order:
1. **From the chain walk** (SB-12). A loop or a sync that reads the chain has each accepted transaction's chain block
   DAA score (`ChainTx.daa`, `node.rs` 897-904), which is the landing of every output the transaction wrote, so of each
   order. A reader that walked the chain past both orders need not search. This is reasoning about Kaspa (an output's
   `blockDaaScore` is that of the chain block that accepted it), not checked on a node.
2. **From the orders' coins.** A node lists each coin with its landing (`blockDaaScore`; `files.rs` 199-245,
   `ListedUtxo.daa`). `order match` and `buy` read both orders before they match them and write `from` into the
   position's file. A sync of the registry's folder keeps each order's landing in its file.
3. **From the notifications.** The watch's loop on one connection (`--listen`) hears an order's output land with its
   score.
4. **By search.** Where none of these was seen, the tool tries each DAA score back from the position's first landing
   and hashes the root, a blake2b of 161 bytes and one of the terms each: about 10^6 tries a second (e), a day of
   864,000 scores in about a second.

A loop that finds no `from` refuses to judge the position and says so (B.7, 10).

### B.7 Ways to cheat, with numbers

The bilateral form:

| | Way | Bound or answer |
|---|---|---|
| 1 | The stater picks `t0` within its max delay | `t0` is a grid time from its landing less 100 DAA to its landing: under a tick, a thousandth of a day's fee a statement: 0.00002 KAS at 1 bp a day on 200 KAS of notional, 0.001 at 50 (c); once a side cooldown, 2,601 DAA (c: 2 x (100 + 2 x 600) + 1) |
| 2 | The match's clock | the later order's landing: the error is that order's wait before its match. Matched in the loop's next round (2 s, 20 DAA) no tick is lost; an hour's wait is 41 ticks, 4.1 % of a day's fee (c: 36,000 / 864) |
| 3 | Rounding farmed by many withdrawals | at most a sompi a leg a withdrawal, to the payee; a withdrawal costs the payee about 0.0223 KAS of fees (m: STEP3 "As built, part A", `offer_dies`), 2.2 million times what it gains. The payer farms nothing: whole ticks keep the part of a tick owed, where a clock set to `t0` would forgive up to 23.8 % of its fee (c: 808 / 3,400: with `t0` on the grid of 100 and a side cooldown of 2,601 DAA, the worst gap is 3,400 DAA, 808 past three whole ticks; SB-12) |
| 4 | Rounding farmed by nets | the fold: from a sompi less to two ticks more than the two legs (m: 15.19's model); the set-off: within a tick. A net by nobody waits two max delays after the position landed and takes a leg away: five nets at most on six legs |
| 5 | The sender of a net picks `T` | no `T` is read unless the side it costs signs, and never before a leg's clock (B.4) |
| 6 | The payer made liquidatable by the fee, the payee timing it to the tick | on 200 KAS of notional with the payer's margin at 12 KAS, the line at 9 KAS (4.5 %) is 150 days away at 1 bp a day and 3 days at 50 (c); the payee states at the first grid time past it and takes the liquidation fee, 1 KAS (c: 50 bps of 200). The fee needs no price, so the payee knows the tick; it gains nothing a price move would not give it. The payer's answer is an addition or a close; the tool says the days left (B.2) |
| 7 | The fee and the late statement's credit | `KpfStmtVoid` reads no leg and writes no clock. A payer that states late gives the other side's margin a quarter of what is left of its bond: of a bond of 2.17 KAS, 0.5175 (c: (2.17 - 0.1) / 4), 1.5525 back (m: `4bb1ccd`'s message). Nothing of the fee moves |
| 8 | The fee and an offered side's note | the note is bound to the position's hash. A withdrawal a tick or more after `from` moves `from`, so the note dies even where every price is its entry (STEP3 2.5's exception holds no more); the stayer ends a note so once in 2,700 DAA (m: T32-6) for about 0.02 KAS (c: STEP3 2.5), as on a no-fee position. A taker has what is owed: a note's expiry is soft (SW-12), so the bound is the leaver's cancel or a refund, and the taker's tool counts the fee to the present: a day at 50 bps is 50 bps of the notional |
| 9 | A merge by nobody of a fee position and a no-fee one | refused: the match's twin writes the flag (B.3), and `KpfBiMerge` refuses every flagged position, whatever its legs show (SB-8). The merge's twin, when built, asks both signatures. The drag below is what a payer is told before it signs one |
| 10 | A watch whose model has no fee | it would dispute right rows and lose its bonds; the loop refuses a position with a fee leg until its model counts it and knows `from` (B.6) |
| 11 | Both keys of one owner | it pays itself |

The drag of #9 (c), at the default terms, the payer paying 50 bps a day on a fee leg of 100 KAS:

| | The fee position alone | Merged with a no-fee position of 1,000 KAS |
|---|---|---|
| The payer's margin, the notional | 10 KAS, 100 KAS | 110 KAS, 1,100 KAS |
| Days at a constant price before the line (4.5 %) | 11 (c: 5.5 / 0.5) | 121 (c: 60.5 / 0.5) |
| The fee paid before the line | 5.5 KAS (c: 11 x 0.5) | 60.5 KAS (c: 121 x 0.5): 55 KAS more (SB-8) |
| The liquidation fee then | 0.5 KAS | 5 KAS (the largest leg's, `KpfBiAnswerClose`'s rule) |
| The no-fee position | not touched | liquidated with it: a liquidation ends the whole position |

The merge makes the liquidation later, ten times dearer, and 55 KAS more fee is paid before it: twelve times the
4.5 KAS of liquidation fee more (c). **One-leg liquidation is not needed first** (SW-16): no merge by nobody takes in a
fee position (the flag), and a payer that signs one is told the rows above. `--apart` keeps a fee position on a key of
its own, and the merge job leaves fee positions alone. One-leg liquidation (WHOLE 4.1, a change to `KpfBiState` and
`KpfBiAnswerClose`) would close it whole.

The reserve-backed form (B.5; not built):

| | Way | Bound or answer |
|---|---|---|
| 12 | A holder and a user of one owner move the reserve's coins to the user by a fee | as by a price: `B` is in the gate and in the equity at the entry, so no such entry passes that the reserve cannot hold; with a term, at most `B` a leg over its life; paid inside the payout limit (step 5) |
| 13 | A user owed a fee never marks | with a term of 30 days, nothing is forfeited. Without one, at most 30 days are paid at its next mark and the rest is forfeited, its own loss; a net with a younger leg brings part back, within `B` (B.5, 9) |
| 14 | Rounding farmed by marks | the fee is rounded down and the clock set to `t0`: each mark forfeits the part of a tick; nothing to farm; each mark costs its user a statement and a note's least, 0.2 KAS |
| 15 | Nets and parts leave the bound below what is owed | never: where the reserve pays, both round against the user (B.5, 9 and 10); their leftovers stay in the basis, reading low. Piece 7's model holds this over random entries, parts, nets, marks and leavings |
| 16 | The holder cannot end a fee its reserve pays | the term (B.5, 11); without one the fee runs until the user leaves or the reserve is called, and the holder is told so before it signs |
| 17 | A lie that writes a fee owed into a leaving note | as any lie on this form (X15, step 4); a fee's part is at most the leg's `B` |
| 18 | A taker of an offered position inherits a claim older than 30 days | with a term, no claim is older than the term; without one, at most 30 days are paid at its next mark; the tool counts it to the present and says the days left |
| 19 | A losing leg's fee | marked at its own entry, which asks the fee alone (B.5, 5) |

### B.8 The reviews' findings, each closed on paper

The first reading:

| Finding | Closed by |
|---|---|
| SW-1 | each twin refuses a position with no fee (B.4); twins or branches said again with the drift counted |
| SW-2 | no time a sender chooses enters a net unless the side it costs signs; equal units set off by the clocks alone (B.4) |
| SW-3, SW-4, SW-6, SW-13, SW-14 | Part A, as built (the section "As built, Part A"); step 3 ran on the library of 89 (LIVE-36) |
| SW-5 | no fee for a role (B.1); one signed number, (b), three books a market, what the taker sees (B.2). The fourth candidate, (d), assumed the fee was the pay of a side's role, and so goes |
| SW-7 | 129 = 103 + 8 + 9 + 9 (B.3) |
| SW-8 | `KpfBiMerge` would pass on a fee leg in `prev1`; the flag makes it refuse every fee position (B.3) |
| SW-9 | the net's twin holds a netted fee leg to an eighth (B.4) |
| SW-10 | the split product; a unit of 0 refused, not raised (B.4) |
| SW-11 | the numbers in B.4 and B.9: 12 arguments, 13 for the twins; 172 places at 2,445 bytes; 6.2 s and 5.9 s measured (LIVE-35 line 14); 1,210 tests at `54fce3f`; library sums with and without a fee pool |
| SW-12 | B.7, 8: the bound is the leaver's cancel or a refund |
| SW-15 | B.6 |
| SW-16 | B.7, 9: no merge by nobody of a fee position; one-leg liquidation not first |

The second reading:

| Finding | Closed by |
|---|---|
| SB-1 | the bound in the reserve's basis, not a row; every writer and reader of the basis read (B.5, 2); `forms.md` corrected with this part |
| SB-2 | a mark sets the clock to `t0` and pays at most 30,000 ticks (B.5, 4; B.7, 13 and 14; Part C) |
| SB-3 | a mark at the leg's own entry; `KpfBackedAnswerMark` listed (B.5, 5 and 13; B.7, 19) |
| SB-4 | a term in bytes 58..66, and what the holder is told (B.5, 11; B.7, 16; B.10 row 2) |
| SB-5 | the leg's time does not move; "before" may be below nothing; only `KpfBackedNet` 224 changes for it (B.5, 4) |
| SB-6 | the list of 20, with why each and what is checked and unchanged (B.5) |
| SB-7 | three regimes with their costs; one recommended; who loses what (B.5, 12; B.10 row 2) |
| SB-8 | the count's flag and its every reader (B.3); the merge's twin keyed off it, both signing (B.4); the drag's fee row (B.7) |
| SB-9 | one signature, of the side an early `T` costs, and `T` at or after both clocks (B.4) |
| SB-10 | the first piece: three twins and the flag in a library of both of 92 (B.9) |
| SB-11 | why (b) first, and one book as the named alternative (B.2; B.10 row 1) |
| SB-12 | 23.8 % (B.7, 3); the thousand days at an end (B.3); a mark's cost (B.5, 13); `from` from the chain walk (B.6); `forms.md` (B.5, 2) |

### B.9 The order of building, the library, and the first piece

| | Piece | Scripts | Library | Green by |
|---|---|---|---|---|
| 0 | The words (tool alone; not done at `84173bc`): a bilateral `--fee-bps` refused with "a holding fee on a bilateral position is not built", a negative one on a reserve-backed command with "a holding fee the reserve's holder pays is not built"; no sentence says a user is never paid (`entrance.rs` 13, 32, 81-82; `lib.rs` 47-48): a cell says "a fee paid to you is not built on this form yet". The glossary's holding fee as B.1 words it, and the reserve's holder no more "for a spread and a holding fee" (its line 30) | none | none | the 1,210 (m: "As built, Part A"), `switches_cli.rs` asserting the new words |
| 1 | The model of the first piece (below) | none | none | its tests (below) |
| 2 | The first piece: the match's, the row's and the price's twins; the flag is the match's twin's | three new | the bilateral list 89 to 92 | the engine tests below |
| 3 | The first piece's commands (below) | none | none | stories at the command line |
| 4 | One review at the engine of the first piece | | | its tests |
| 5 | testnet-10 on a library of 92 | | 837 KAS (c, below) | "What only a node can show", below |
| 6 | The merge's and the net's twins: their model (mixed lengths, the flag, the four net rules), the twins, one review | two new | a later library of both, of 94 | the model's net tests (from the later clock on, no less owed than the two, within two ticks; a set-off within a tick of any later statement); each twin refuses an unflagged position |
| 7 | The reserve-backed half, after B.5 is read once more: its model (the bound in the basis, the mark at `t0`, the term), the 20 changed in place, one review | 20 changed | the 75 re-pinned, in one library with steps 4 and 5 | every engine test of the 75; 15.19's (`docs_15_19_*`) with both signs; the basis's bound at the engine |
| 8 | The reserve-backed commands with either sign; `book` and `show` of a reserve's fees a day and its days to a call | none | none | stories at the command line |

**Which library.** A library takes no script after its genesis (`KpfLibCopy`), and an object stays under the library
it was made in. The first piece touches none of the 75 and none of the 89, so it rides in a library of both families of
its own, of 92 scripts (SB-10), which takes nothing from steps 4 and 5. A fee position made on it is never merged or
netted: the merge's and the net's twins come in a later library. The reserve-backed half changes 20 of the 75 in place;
step 4 changes the 75 anyway, and step 5 opens its payers for the payout limit, eight of them among the 20 (the six
`KpfResApplyLeft*` that leave a futures row and the two `KpfResApplyMark*`; step 5's list is WHOLE's, not read again
here). **Recommended: the reserve-backed half in one library with steps 4 and 5**, so the payers are opened once.

**The library of the first piece** (c: the tool's rule, `bilateral_build.rs` 57-60: a copy holds
`(n + 2) x 4 x 10^12 / 450,000` sompi rounded up to a KAS, 9 KAS for 92; the genesis writes a copy of each script and a
second of `KpfPriceCite`; storage mass `outputs x 4 x 10^12 / 9 x 10^8`, below a block's 500,000):

| | Outputs | Cost | Storage mass |
|---|---|---|---|
| 92, no fee pool (as `library create --form bilateral` writes: `bilateral_cmds.rs` 420) | 93 | 837 KAS | 413,333 |
| 92, with a fee pool (after SW-3's 1b) | 94 | 846 KAS | 417,778 |
| 94 later, no fee pool / with one | 95 / 96 | 855 / 864 KAS | 422,222 / 426,667 |

The 75 stay 75. On testnet-10 alone: the bilateral commands refuse every other network (A.5).

#### The first piece, for its builder

**What it is.** Three new scripts and the flag the first of them writes; no script of the 75 or of the 89 changes; a
library of both families of 92. A bilateral position with a fee has one leg of 129 bytes, made by the match of two
orders of one fee book. It is stated on, disputed, answered, withdrawn from, closed, liquidated, handed over, offered,
added to and closed by both as any bilateral position. **What it is not:** a merge or a net of a position with a fee
(refused by the built scripts, said "not built" by the tool); a fee a reserve pays; a fee position on any other library.

**1. `KpfOrderMatchHoldingFee`.** Of `KpfOrderMatch`: 3,061 bytes, 25 arguments, 119 of 244 places at its deepest run
(m, `KpfOrderMatch.md` 76-77).
- Entries: `match(who, ageb, slotLen, tpl, lk, ll, lp, lm, lt, la, lkeep, ln, le, sk, sl, sp, sm, st, sa, skeep, sn,
  se, n, x, g)`, its twin's 25 with `tpl` typed `byte[210]`; `release(l, k)`, as every copy's.
- What it checks, in order (new items in bold):
  1. Two orders at `who[0]` and `who[1]`, `who[2]` naming the second, distinct; each order's state is its fields'
     `orderHash` under `blake2b(tpl)`, ways `1 + 10 (g % 2)` and `2 + 10 (g / 2)`, `g` 0 to 3; two keys. As its twin.
  2. One id, two inputs of it; every range a placement asks, of both orders. As its twin.
  3. The units within both orders' left and least fill; the price within both limits and the market's; the leg's bound
     `n / sc <= MARGIN_MAX / pm - 1`. As its twin. **And the eighth: `n / sc <= (MARGIN_MAX / pm - 1) / 8`.**
  4. The maintenance rate, the max delay, the dispute period (600 to 864,000) and the bond rate. As its twin.
  5. **The fee: `k` is the number at `tpl[202..210]`, read at its place and never by its push byte, as its twin reads
     the template (T28-5); `k != 0` and `-5,000 <= k <= 5,000`, in hundredths of a basis point (50 bps at the most).**
  6. **The unit's fee `u = (x / 10^6) |k| + ((x % 10^6) |k|) / 10^6`, rounded down; refused where 0 (SW-10). Then
     `u <= x / 200` (c). The leg's fee is `u` where `k > 0` (the long, A, pays) and `-u` where `k < 0`.**
  7. **The clock: `from` the later of `OpTxInputDaaScore(j1)` and `OpTxInputDaaScore(j2)`.**
  8. The shares, the counter margins, the margin caps, the prices promised and what rests. As its twin.
  9. The position, the first output of the id: **its root `blake2b(z32 + tpl[90..174] + i9(n) + i9(1) + i9(x) +
     i9(fee) + i9(from))`, a leg of 129 bytes**; its moving part as its twin's but **the count `1 + 1000 (2 + g / 3)`**.
  10. Each rest of the same template's hash, at its own way; a used-up order paid back from 0.1 KAS. As its twin.
  11. The copy goes on.
- Size and stack: about 3,200 bytes (e: its twin's 3,061 and about 140 for items 3, 5 to 7 and 9, by the length of
  `KpfBackedOpenLeg`'s fee checks, 240-246, and of a split product); 25 arguments; about 125 places (e: its twin's 119
  and five locals). The compiler is the gate: `KpfOrderMatch` at 24 arguments once asked 245 of 244 (m,
  `KpfOrderMatch.md` 46). Where it asks more, items 5 to 7 go in a block of their own, as its twin's blocks keep their
  helpers.

**2. `KpfBiAnswerRowHoldingFee`.** Of `KpfStmtAnswerRow`: 2,694 bytes, 20 arguments, stack never measured (m: the
pinned manifest; B.11, 2).
- Entries: `answer(who, ageb, slotLen, position, kind, t0, said, outs, bond, stater, disputePeriod, maxDelay, held,
  dkey, point, at, rkey, verdict, prev, leg)`, its twin's 20 with `leg` typed `byte[129]`; `release(l, k)`.
- What it checks, in order (new items in bold):
  1. The object at `who[0]`, the three places one input; `said` of a bilateral statement, kinds 2 to 4 (its rows from
     byte 116: the reserve-backed kinds its twin reads past are left out); the change `c0` and `c1`; the point disputed
     by `dkey`; `at == point` or the verdict wrong. As its twin.
  2. **The row is of the trace: `at` odd and `1 <= i <= n`, refused otherwise.** A point beyond the trace stays with
     `KpfStmtAnswerRow`, which answers it with no leg, as today.
  3. **The chain: `blake2b(prev + leg) == row[48..80]`, required** (a preimage of 161 bytes). A row of the seed chain
     cannot be opened by any leg, and stays with its twin, which answers it wrong. `prev` not the row before's chain
     makes the row wrong.
  4. The price above 0 and at most the leg's limit. As its twin.
  5. **The leg is a futures leg: direction 1 or 2; its fee nonzero and at most the limit over 200 in size; its size
     within the eighth; `0 <= from < 500,000,000,000`. Otherwise the row is wrong.** No script writes such a leg; a
     statement nobody disputed could, and these bounds keep item 7's count within 64 bits (B.3).
  6. The leg that leaves (`i == skip`): its head (`FUTURES_TAG` and its market, committee, scale and limit) and its
     units (the size, below zero where A is long) as `said` says them. Its twin's futures branch; the option branch out.
  7. **The sums. `d` is the leg's worth at the price less at its entry, turned for a short, as its twin's. Then the fee
     to `t0` (B.3): `day = quoteAt(size, scale, |fee|)`; `ticks = (t0 - from) / 864`, 0 where `t0 <= from`, 10^6 at the
     most; `F = (day / 1000) ticks + ((day % 1000) ticks + 999) / 1000`. A pays where it is long and the fee above
     zero, or short and the fee below: `d - F`; otherwise `d + F`.** Each side's notional is the row before's and the
     leg's worth; what each keeps whole is the row before's. As its twin's futures branch.
  8. **The second chain, where the leg stays: `blake2b(before[80..112] + leg[0..103] + row[0..8] + leg[111..120] +
     i9(from + 864 ticks))`;** where it leaves, the chain before. A wrong chain makes the row wrong.
  9. The verdict is the one found; `ends` as its twin's: the bonds, the statement again or the position again.
- Size and stack: 2,600 to 2,900 bytes (e: its twin's 2,694, less its options' code, about 300 by the length of
  its lines 247-259, 274-285 and 306-329, more the fee's, about 250 by `KpfBackedAnswerRow`'s fee block 372-391 with
  items 5 and 8); 20 arguments; its stack not known: measured at the engine before it is pinned (the compiler refuses
  past 244).

**3. `KpfBiAnswerPriceHoldingFee`.** Of `KpfBiAnswerPrice`: 1,599 bytes, 22 arguments, 111 of 244 places (m,
`KpfBiAnswerPrice.md` 22-23), with its constructor's `CITE_SPK`.
- Entries: `answer(who, ageb, slotLen, terms, root, moving, kind, t0, said, outs, bond, stater, disputePeriod,
  maxDelay, held, dkey, point, at, rkey, verdict, prev, leg)`, its twin's 22 with `leg` typed `byte[129]`;
  `release(l, k)`.
- What it checks, line for line as its twin: the position hashed from its terms, root and 183-byte moving part; the
  change and the point disputed; an even point `2i` of row `i` of the trace; `blake2b(prev + leg) == row[48..80]`
  with the 129-byte leg; the citation at `who[1]`: its script, its library, the leg's committee and market
  (`leg[33..66] + leg[0..33]`, the same bytes in both lengths), `t0`, a price and a spread not below zero, the spread
  four times within the tolerance; the price within the tolerance of the citation's, held to the leg's limit. Nothing
  reads the fee: the price is the price.
- Size and stack: about 1,600 bytes (e: the argument's type alone changes); 22 arguments; about 111 places (e: its
  twin's measure).

**The flag** needs no script changed: B.3's table is its every reader at `84173bc`.

**The model and its tests, before any script** (piece 1; `kpf-protocol`, `bilateral.rs`):

| Model | Tests that must exist first |
|---|---|
| The template of 210 bytes, `k` at 201..210; `--fee-bps N` (two decimals) to `k` = 100 N, a long's +, a short's - | 201 and 210 bytes read back; `k` of 0 or above 5,000 in size refused; the hash of a 210 differs from the 201 of the same terms |
| The unit's fee at the match: the split product, rounded down, 0 refused | over random `x` up to the market's limit and `k`: equal to `floor(x abs(k) / 10^6)` counted in 128 bits; never above `x / 200`; 0 refused |
| The leg of 129 bytes (B.3): its bytes, the first chain (a preimage of 161) and the second (`from'`) | the layout byte by byte; a reader typed 111 does not open it, and one typed 129 does not open a leg of 111 |
| The match: the leg, `from` the later landing, the eighth, the count `1 + 1000 (2 + m)` | a match of two fee orders by the twin's rules; the built match's model refuses a 210 template |
| The fee at a time (B.3): `day`, `ticks`, `F`, the payer by direction and sign | over random legs and times: `F` against a 128-bit count rounded up; 0 where `t0 <= from`; the cap at 10^6 ticks; a whole term within 6/8 of `MARGIN_MAX` |
| The row: A's gain less or more by `F`, no other sum | the four cases (A long or short, the fee's sign); a row the model builds is right at the twin, a sompi off is wrong |
| A withdrawal that pays: the last row's gain into the margins, `from'` in the root | `from` moves by whole ticks; the part of a tick stays owed; the next row counts from `from'` |
| The flag (`marked`, the check of a position, the merge, the net) | of a flagged position `legs_n` is its legs and `marked` its mark; the merge's and net's models refuse it, "not built" |
| The refusals | the built `KpfBiMerge` refuses a flagged position alone, with an unflagged one and with another flagged, marked or not; `KpfBiNet` refuses it; `KpfStmtAnswerRow` and `KpfBiAnswerPrice` cannot open its leg; the row's twin refuses a point beyond the trace and a row of the seed chain; each twin refuses a 111-byte leg; a fee leg out of its bounds makes its row wrong |

The engine tests (piece 2), each against the model: every check of each twin, right, and wrong by one sompi or one
byte; each refusal above at the engine, not in the model alone; each twin's size and its stack at its deepest run
measured, the match's against 244; the genesis of a library of 92 and `bilateral_lib_check` over it; every pin of 89
moved to 92 (`bilateral_cmds.rs` 61, 233, 244, 431; `bilateral_build.rs` 3, 56, 98-99; `bilateral_artifacts.rs` 4;
`bilateral_cli.rs` 218, `bilateral2_cli.rs` 228, `bilateral3_cli.rs` 261, `bilateral4_cli.rs` 242, `switches_cli.rs`
238; `bilateral_offer.rs`'s `offer_library`; the pinned bilateral manifest, its fourteen becoming seventeen).

**The tool's commands** (piece 3), and what they say:

| Command | What it does | What it says |
|---|---|---|
| `library create --form bilateral` | the 92 and a bilateral registry | "92 scripts: the 75, the fourteen and three of a holding fee (`KpfOrderMatchHoldingFee`, `KpfBiAnswerRowHoldingFee`, `KpfBiAnswerPriceHoldingFee`); 9 KAS a copy" |
| `order place --fee-bps N` | N two decimals, 50 at the most; a 210-byte template of `k`; a book the market file does not name refused unless `--force`; `--fee-bps 0` the no-fee book | B.2's sentence before it signs, and "a position with a holding fee is not merged or netted: not built (docs/DESIGN-SWITCHES.md, B.9)" |
| `order match` | a fee template matched by the twin; both orders' landings read (B.6) and `from` written into the position's file | the fee a day, who pays, and "counted from the later order's landing, N DAA before this match" |
| `buy` / `sell --fee-bps N` (no `--reserve`) | no-fee lines and each fee line whose fee for this side is N or less, each by a crossing order of its template | the lines passed over for their fee, with the flag that takes them; the cell's sentence with the fee |
| `book` | fee orders in their books | "you pay 1.00 bp a day" or "you are paid 1.00 bp a day"; "of different fees: they do not match" |
| `show --object` | of a fee leg: its fee a unit a day, `from`, who pays, what is owed to the present, the days to the line at a constant price | the same in words; the prices promised with "and the fee owed" |
| `position withdraw`, `position close --side`, `position liquidate` | the rows count the fee to `t0` (the model) | what the fee moves in the row |
| `statement dispute`, `statement answer` | a row or price of a 129-byte leg answered by its twin; a point beyond the trace by `KpfStmtAnswerRow` | which script answers |
| `position merge`, `leg net`, `executor run --jobs merge,net` | a flagged position refused before anything is sent; the jobs pass it by | "REFUSED: a position with a holding fee is not merged (netted): not built (docs/DESIGN-SWITCHES.md, B.9)" |
| `offer place`, `offer take` of a fee position | the taker's tool counts the fee owed to the present | "you take over a holding fee: you pay (or are paid) N bps a day; X KAS owed to now is yours" |
| `executor run` (the bilateral loop) | judges fee rows by the model; disputes a wrong one, answered by the twins; a position whose `from` it does not know is passed by | "no `from` for this position: not judged" (B.6) |

**What only a node can show:**
- A match by the twin landing: its mass and fee (e: about 4,800 bytes with one rest, the built match's 4,636 (m,
  `KpfOrderMatch.md` 77) with 9 bytes of template and about 140 of script more).
- That each order's `OpTxInputDaaScore` is the landing the tool read from the chain walk or the node's list (B.6, 1
  and 2), so the tool's `from` is the script's.
- The wait between an order's landing and its match on a busy node: the fee its payer pays for time before the
  position stood (B.7, 2: 41 ticks an hour).
- A withdrawal that pays a fee, a close and a liquidation by the fee, and a dispute of a fee row and of its price
  answered by the twins under a live committee.
- The loop's judgment of fee rows, with `from` found without a search.
- That `position merge` and `leg net` of a fee position are refused at the node as at the engine.

### B.10 For the founder to decide

| | The question | Recommended | Its cost | The other way's cost |
|---|---|---|---|---|
| 1 | How two orders agree the number | **(b)**, the template's, three books a market | fee orders never meet the no-fee book; a fee book may be thin | (c), one book: three order scripts twinned, the order's state 9 bytes more, the match's twin at 27 arguments (e: room, 119 of 244 used at 25, m); and either an unreviewed script making no-fee positions (SW-1) or no-fee orders that cannot meet fee orders |
| 2 | A fee a reserve pays: how long it runs and how it is counted | **a term of 30 days at the most, and 30 days of it, `B`, in the reserve's basis** | a user paid a fee enters again each 30 days to go on; the reserve holds `B` ahead: 0.3 % of the notional at 1 bp a day, 15 % at 50 (c); 20 of the 75 | no term: a flow the holder cannot end but by a call (SB-4), a user payee loses what is older than 30 days at a mark and marks monthly (a note's least each); exact counting: nobody loses, nothing held ahead, about 35 to 40 of the 75 opened (e); 1,000 days: 10 % of the notional held at 1 bp, five times it at 50 |
| 3 | Twins or branches | **twins** | each correction made twice; five copies, 45 KAS a library | `KpfStmtAnswerRow` (one of the 75) and three reviewed scripts opened again; a no-fee net 7.58 % heavier |
| 4 | Which library | **the first piece now, in a library of both of 92; the reserve-backed half with steps 4 and 5** | 837 KAS of testnet coin (846 with a fee pool) (c); a fee position on it is never merged or netted | the bilateral fee on no node until steps 4 and 5; one review of 20 changed scripts and five twins at once (SB-10) |
| 5 | A merge of a position with a fee (decided when the merge's twin is built: the first piece's positions are never merged) | **both sides sign** | no Executor merges a fee position unasked; both must be online | the flag names the payer (`m + 2p`, p 1, 2 or 3; every value still refused by `KpfBiMerge`): one signature, the payer's; or by nobody: the drag, 55 KAS more fee and a liquidation ten times dearer in B.7's example |
| 6 | The sign's anchor | **the direction, in both forms** | a reserve-backed leg's bytes 50..58 change meaning (no object carried over) | side A: a merge's turn must negate it, and the two forms' bytes differ |

### B.11 Not known

1. Every size and stack of the five twins is an estimate. The match's twin types a template of 210 bytes with 25
   arguments: the compiler's analysis is the gate (`KpfOrderMatch` asked 245 at its first writing).
2. `KpfStmtAnswerRow`'s stack: no measure in the documents; so none for the row's twin.
3. That no script writes a bilateral leg's direction other than 1 or 2: read in `KpfOrderMatch` (277), `KpfBiNet`
   (`wa == 1 || wa == 2`) and `KpfBiMerge` (`3 - dir`) alone. The row's twin makes such a row wrong.
4. The reserve-backed half: B.5's list of what it does not settle, and its 20 scripts, which come from reading, not
   writing.
5. Whether a node's chain walk gives each order's landing as `OpTxInputDaaScore` reads it (B.6, 1): reasoning about
   Kaspa. The search's speed (10^6 a second) is an estimate.
6. What fee levels a market wants, and how users split over three books: no venue's funding was read, no use measured.
   Thin fee books reopen one book (B.2).
7. The test count, 1,210, is "As built, Part A"'s; nothing was run. The engine test "a mark of 2" (`bilateral_legs.rs`
   571-574) was read at `84173bc`, not run. The working tree's uncommitted changes (another builder's: `bsync.rs`,
   `entrance.rs`, the commands) were not read: piece 0's words may be among them.
8. The payout limit is step 5's and not built: a reserve's fee as a payout follows its design.
9. Whether one library holds the 75 changed, the bilateral scripts and steps 4 and 5's: at 9 KAS a copy the tool's rule
   takes up to 99 scripts (c: E.2).

## Part C. Is the reserve-backed fee the same switch?

Yes, under Part B: one signed number, agreed at entry by both sides, the side it names paying the other. What differs
is where the number is written and how long a cross payer's fee is counted between two payments.

| Field | Reserve-backed (built: 15.19; Part B, B.5) | Bilateral (Part B) | One meaning? |
|---|---|---|---|
| The rate | a unit a day, written as a price; built 0 to a two-hundredth of the entry; signed under B.5 | the same, signed; at most a two-hundredth of the match's price in size | yes, once B.5 is built |
| Who sets it | both signatures of the entry (`leg open`); the command turns `--fee-bps` into a unit at the entry, rounded down | both orders' template, in hundredths of a bp; the match's twin turns it into a unit at the match's price, rounded down | yes: the command and the script round alike |
| Where it is written | the leg's 33..66: its time, how long before it the fee is counted from, the fee, nothing | after byte 111: the fee, the time it is counted from | no: a bilateral leg's 33..66 is its committee |
| The clock | the leg's time less "how long before" | `from` | the same instant at entry |
| Counted | ticks of 864, a day's fee x ticks / 1,000 | the same | yes; rounded against an isolated payer, against the payee where a reserve pays (B.2) |
| In a row | what the leg gained is less or more by it, by the sign | A's gain less or more by it | yes |
| Who pays | the side the sign names: the user or the reserve's holder (the holder's paying is B.5, not built) | the side the sign names | yes |
| When paid | where the leg closes, is liquidated or called; a fee the reserve pays also at the user's mark | at either side's withdrawal, a close, a liquidation, a net | the same rule: where a gain is realized. A reserve's holder states nothing on a user's position, so a fee owed to it waits for the close |
| How long | 1,000 days where the user pays; where the reserve pays, a term of 30 days at the most (recommended), and at most 30,000 ticks paid at a mark, the clock then set to the mark's `t0` (SB-2) | 1,000 days between two payments; at a close or a liquidation what is older is forgiven (B.3) | the bound is the payer's switch: an isolated payer's is an overflow bound; a cross payer's is what its basis holds (B.5) |
| A merge | legs side by side, unchanged | the same, by the merge's twin with both signatures where a position is flagged (B.4); not in the first piece | yes |
| A net | one payer: the fold; two payers: refused | one payer: the fold; equal units of opposite legs: a set-off by the clocks; else the side an early `T` costs signs (B.4); not in the first piece | the same fold |
| A fee leg's size | an eighth of the largest leg | the same | yes |
| A bid | its most fee a unit, signed under B.5, and the time it counts to | no bid of a side (Part D, 9); a fee book | n/a |

**What makes one word and one flag mean one thing:**
1. `--fee-bps N` (two decimals) on every command that sets or bounds a fee: `leg open`, `order place`, `buy` and
   `sell` (the most paid), `bid place`; `--fee-a-unit KAS` the exact form. Built on the reserve-backed commands (Part
   A, as built); on the bilateral ones with Part B.
2. One rounding of the unit: at the entry's price, rounded down, in the command and in the match's twin.
3. Until Part B's scripts are built, a direction not built is refused as "not built", alike in both forms: every
   `--fee-bps` on a bilateral command, a negative one on a reserve-backed command. No refusal says a user is never paid
   (B.9, piece 0).
4. The word. `GLOSSARY.md`'s holding fee becomes: "a leg's fee a day, one signed number a unit a day that its two
   sides agree at its entry; the side it names pays the other".
5. One showing in both: "you pay N bps a day: X KAS", or "you are paid N bps a day: X KAS".

**Where they cannot be one, plainly.**
- **The layout.** The committee holds the bilateral leg's 33..66.
- **How long a fee is counted between two payments.** A reserve keeps no clock of its fees, so what it can owe is held
  as a bound, 30 days of each fee it pays, in its basis (B.5, 2 and 3); an isolated payer's fee is bounded by its own
  margin, and its thousand days are an overflow bound.
- **When a fee owed to the cross side is paid.** The reserve's holder states nothing on a user's position, so a fee the
  user owes it is paid where the leg closes; a bilateral payee collects by its own withdrawal.

## Part D. What stays asymmetric after this, and why

| | Asymmetry | Bilateral | Reserve-backed | Why it stays | What would reopen it |
|---|---|---|---|---|---|
| 1 | Both sides cross | none | one side cross | a reserve against a reserve is not designed: every payment is a claim on the loser's reserve, no script reads two reserves, and one default can call the next with no bound on chain (BEHIND 4b; its review B9, B10) | a paper of its own, after BEHIND's claim, with a rule of exposure to one counterparty |
| 2 | A late statement's refund | 0.1 KAS to whoever ends it, a quarter of the rest into the other side's margin, the rest back (`KpfStmtVoid` at `4bb1ccd`) | half burned, half to whoever ends it | only the bilateral form writes the stater's side cooldown, which bounds how soon a late stater states again; the refund holds only up to that time | the reserve-backed twin writing the user's side cooldown (X11, step 4) |
| 3 | Who signs an entry | the order's owner at its placement; the match by nobody | the reserve's holder and the user, each leg opening (`KpfBackedOpenLeg`) | the reserve's gate is checked at each entry; a reserve that takes entries by rule is research (W1 to W7, N5) | a reserve by rule, after step 4 |
| 4 | The order nobody matched | taken by a taker as a participant: an order and a match by its loop (A.2), one transaction with `KpfTFill2` (designed, not built); the taker's side is isolated, outside any ledger (`DESIGN-SHARD-SERVICES.md` N8) | a reserve's holder's side is cross | an order cannot name a reserve: no place in `KpfOrderMatch`'s stack, and a fill into a reserve-backed position is a transaction of two ids (WHOLE 4.5) | a decision to let a resting order name a reserve |
| 5 | How long a fee is counted between two payments | 1,000 days, either payer | 1,000 days where the user pays; where the reserve pays, 30 days of it held in the basis and a term of 30 days at the most (B.5) | a reserve keeps no clock of its fees, so its basis holds a bound of them | two numbers a reserve (a day's fees and their clocks summed): exact counting, B.5 item 12, at about 35 to 40 of the 75 (e) |
| 6 | When a fee owed to the other side is paid | at either side's withdrawal | owed by the user: where the leg closes; owed by the reserve: also at the user's mark | the reserve's holder states nothing on a user's position | a statement of the holder's own fee |
| 7 | A liquidation | by the other side's key; the whole position ends (`KpfBiState`, kind 3) | by the user or the reserve's holder; a leg at a time (`position liquidate --leg N`) | a bilateral leg liquidated alone is in WHOLE 4.1 (R 1.6, U3) and not built | that change to `KpfBiState` and `KpfBiAnswerClose` |
| 8 | Options and token legs | none | built | WHOLE 4.5 | a paper of its own |
| 9 | Coins that wait to buy a side | none: an order opens a new position; a side is taken only by whoever pays its note | a bid (`KpfBidPlace`, `KpfBidMatch`) | not designed for the bilateral form | a bilateral bid: a note of coins that takes an offered side |
| 10 | What backs a gain | the other side's margin | the reserve, as far as it holds | this is the switch itself, not a gap | none |
| 11 | A fee pool for the committee (SW-13) | none: `library create --form bilateral` writes none and takes no `--committee`; each oracle fee stays in its copy | where the library was made with `--committee` | the library of both is made by the bilateral builder alone | `library create` of both taking `--committee` (SW-3's 1b) |
| 12 | A part of an offered side (SW-13) | taken whole | `KpfOfferTakePart` | not designed for the bilateral form (STEP3 open question 8) | a bilateral part-taking script |
| 13 | A statement sent (SW-13) | waited for until its time and killed where it has not landed | sent, and the command returns | the bilateral late rule pays the other side, so a statement that lands late costs its stater (STEP3, "Left") | the same wait on the reserve-backed form |

## Part E. The order of building

### E.1 The pieces, each leaving the tests green

| | Piece | Scripts | Library | Green by |
|---|---|---|---|---|
| 1 | The gate removed: one binary; `BILATERAL_COMMANDS` in `COMMANDS`; the default library stays the 75 (SW-3's 1a) | none | none | built ("As built, Part A") |
| 2 | One entrance (A.2 to A.6): `buy` and `sell` without `--reserve`; one `--fee-bps` on the reserve-backed commands, no flag no fee, a negative refused; one `book`; `show` and `executor run` by the file's form; the four cells' sentences; a bilateral `--fee-bps` refused as not built | none | none | built ("As built, Part A"); what is left of it is listed there |
| 3 | Part B's words (B.9, piece 0) | none | none | `switches_cli.rs` asserting them |
| 4 | Part B's bilateral first piece (B.9, pieces 1 to 5): the model, three twins and the flag, the commands, one review, testnet-10 | three new | a library of both of 92 | B.9 |
| 5 | The merge's and the net's twins (B.9, piece 6) | two new | a later library of both, of 94 | B.9 |
| 6 | The reserve-backed half (B.9, pieces 7 and 8), only after B.5 is read once more | 20 of the 75 changed | one library with steps 4 and 5 | B.9 |
| 7 | The library of both as the default (SW-3's 1b): `lib_of`, `lib_check`, `library status`, `fees sweep`, `registry sync`; `library create` of both with `--committee` and a fee pool | none | the default choice | the tests that make the 75 changed |

Pieces 1 and 2 were tool alone and needed no library: they made the skeleton selectable first, as asked.

### E.2 The library

Part B's libraries are said in B.9: the first piece in a library of both of 92 (837 KAS with no fee pool, 846 with
one, c); the merge's and net's twins in a later one of 94; the reserve-backed half in one library with steps 4 and 5.
Step 3 ran on the library of 89 (SW-6; LIVE-36). A library takes no script after its genesis (`KpfLibCopy`); at 9 KAS
a copy the tool's rule takes up to 99 scripts (c: (n + 2) x 4 x 10^12 / 450,000 <= 9 x 10^8 gives n <= 99).

### E.3 For the founder to decide

Part B's decisions are in B.10 (one book or three; how long a fee a reserve pays runs, and its term; twins; which
library; a merge of a fee position; the sign's anchor). Of Part A:

| | The question | Recommended | Its cost | The other way's cost |
|---|---|---|---|---|
| 3 | The default library | **of both families**, once SW-3's 1b is done (E.1, 7) | 846 KAS a library with a fee pool for 92 scripts, 307 more than the 75's 539 (c); 864 for 94, 325 more | the 75 by default: two libraries beside each other in one entrance. Two registries to read either way: a bilateral anchor has its own tag (SW-3) |
| 5 | No `--fee-bps` on a reserve-backed `buy` | **no fee rows** (built so) | a user who took fee rows unasked must say `--fee-bps`; where every holder charges, a default `buy` finds nothing (SW-14) and shows those rows with the flag that takes them | absence means "off" in one form and "any" in the other; tool alone to change |
| 7 | The cap, in both forms | **50 bps a day, as 15.19** | a payer at its maintenance is liquidatable in a day at the cap (c: a tolerance of 50 bps over a fee of 50 a day); a reserve that pays at the cap holds 15 % of the notional (c: B.5) | a lower cap for one form: two caps, two meanings |
| 8 | When the gate goes | **now** (built so): the bilateral commands refuse every network but testnet-10, so no value is at risk | the bilateral form in every user's help | the skeleton not selectable until step 3 ran on a node |

## Not known

Part B's are in B.11. Of Parts A and C to E:

4. The test counts of section 1 are the message of commit `aae565d`, and those of "As built, Part A" its builder's;
   nothing was run here.
5. Whether a market file can carry its fee books outside the body its id hashes, without a change elsewhere.
6. What fee a market wants: the funding of the venues behind the feed was not read, and no use is measured.
7. How a reserve-backed `buy` takes a row with a fee today was read in `trade_cmd` (the fee owed counted into the price),
   not run; how `show` meets a bilateral file was read in the dispatcher alone.
8. The working tree's uncommitted changes (another builder's: `bsync.rs`, `listen.rs`, `entrance.rs`, the commands)
   were not read. Anything they change in Part A's commands, or of B.9's piece 0, is not here.
(Items 1 to 3, 9 and 10 were the first writing of Part B's. The tenth, whether a fee pays a role, the founder answered
on 3 December 2026: it does not; B.1.)

## Read against the code (3 December 2026; one reviewer; by reading at `4bb1ccd`, nothing compiled or run)

**Part B was written again after this review** (Part B above, at `54fce3f`; its findings closed in B.8). The review
reads the first writing, which is gone from the paper; it stays as the record of why.

**What follows from it (the writer's choices after the review; the founder's to change):**

- **Part A is built, with four changes.** The gate of the feature goes now; the default library stays the 75 and the
  bilateral library stays its own (`--form`), each with its registry, until the reserve-backed commands, a fee pool
  and the default run's tests take a library of both (SW-3). A bilateral `buy` places one crossing order for each
  resting level, at that level's price, its least fill its whole size (SW-4). The numbers of SW-11 replace the
  paper's. SW-13 and SW-14 are written into A.6, Part D and E.3: a reserve-backed `buy` with no `--fee-bps` shows the
  offers that charge and takes none of them unasked.
- **Part B is not built.** Who pays is the founder's to decide, with a fourth candidate beside (a), (b) and (c):
  **(d) no fee on a bilateral position; the fee is a switch of the reserve-backed form alone**, which costs no script
  and leaves the fourth cell empty by choice (SW-5). Before any build of (a), (b) or (c): each twin refuses a position
  with no fee leg (SW-1); a net of legs of unequal signed fee needs both signatures (SW-2); SW-7, SW-9 and SW-10.
- **Step 3's run on a node does not wait for the fee** (SW-6): it runs on the library of 89.

Read against `4bb1ccd` (scripts, builders, CLI, docs by `git show`). Nothing built, run or compiled; no node touched.
Line numbers are at `4bb1ccd`.

### Findings

#### SW-1 (high): the merge and net twins accept positions with no fee leg, so "off is free" and "no reviewed script is opened again" do not hold

B.6 says the merge twin takes "each of the second's legs 111 or 129" and "the first's last leg of either length",
and B.5 says a 111-byte leg is "a fee of nothing" for the net twin. E.1 piece 7 tests "the twin and `KpfBiMerge` give
the same output for positions with no fee leg". So both twins accept today's no-fee positions.

- That makes two implementations with authority over every no-fee bilateral position. Both a merge and a net can be
  sent by anyone where both sides' times are even (`KpfBiMerge.sil` 16, `KpfBiNet.sil` header). A bug in an
  unreviewed twin (about 6,800 new bytes, E) can then be used on positions that never chose a fee.
- B.7's table ("Every transaction on it: today's scripts, 0 bytes") and E.3 row 2 ("no reviewed script is opened
  again") are the deciding argument for twins over branches, and they fail for risk. The piece-10 engine review must
  read the twins' whole merge and net logic anyway, so the review burden is about the same as for branches.
- A twin duplicates reviewed logic. Every later fix to `KpfBiMerge` or `KpfBiNet` must be made twice, plus a new
  library each time. The paper does not count this drift.
- "Off costs nothing" was not the project's rule before: the reserve-backed switch put 283 bytes (3.6 %) into every
  `KpfBackedAnswerRow` answer (7,778 to 8,061, 15.19).

**Smallest change:** each twin refuses any input with no 129-byte leg. For the merge twin, that means at least one of
`last1` or `legs2` is 129; for the net twin, at least one shown leg is 129. Today's scripts then remain the only path
for no-fee positions. Add drift to the twins-vs-branches row of E.3. Change the test of piece 7 to "the twin refuses
every all-111 pair".

#### SW-2 (medium): an opposite-direction net picks `T` freely and forgives fee across books; B.8 #9's bound assumes one book

In the net twin, `T` is the landing of input `f`. `KpfBiNet` holds `f` only to `>= will` and, where `will != 0`, to
`>= landing(j) + 2 x max delay` (`KpfBiNet.sil` 258-261). Whoever sends the net (anyone, if both times are even) can
pick any older coin. In the opposite case, the cancelled units are "paid to `T`" and then disappear, so the fee
between `T` and the net's landing is never paid.

- B.8 #9 bounds this by "the difference of the two legs' fees a unit, which for fills of one book is the difference
  of their prices: 1 %".
- But B.5 promotes netting a fee leg with a no-fee leg, and E.3 row 6 names books "no fee, and a fee each way". In
  those cases the difference is the whole fee. A long in +f against a short in -f is twice the fee, and the payer
  is the same side on both legs.
- The window is `now - (last landing of the position + 200 DAA)`, which can be days for a position nobody touched.
- Worked case (c): 30 days at 1 bp a day on a notional of 1,000 KAS is 3 KAS forgiven; at 50 bps it is 150 KAS.
- It is not a statement, so nothing can be disputed. The payee's only defences are to touch the position often or
  to net first itself.

The same-direction case is safe: the merged leg counts from `T`, and the fee is linear in time.

**Smallest change:** the net twin refuses an opposite-direction net of two legs whose signed fee a unit differs
(a 111-byte leg counts as 0) unless both sides sign. Rewrite B.8 #9's bound to say so.

#### SW-3 (medium): "one binary, the library of both as the default" is not tool-only as listed, and piece 1's "Green by" leaves most of it out

What I read at `4bb1ccd`:

- `tcmds::lib_of` checks every library with `tb::lib_check` (`tcmds.rs` 428). It refuses any output under the id that
  is not one of the 75 (`thin_build.rs` 156-178, "REFUSED: output i ... is not one of the family's scripts"). So every
  reserve-backed command given `--lib` (registry create, reserve open, ...) refuses a library of 89 or 94.
- `library status`, `fees sweep` (`tcmds.rs` 515, 611) and `registry sync` (`xcmds.rs` 309, 331, 381) walk
  `pinned::SCRIPTS`, the 75 only.
- `library create --form bilateral` writes no fee pool and takes no `--committee`:
  `bilateral_lib_genesis(1, value, None, ...)` (`bilateral_cmds.rs` 381, 389).
  - The library of both, made that way, sends no oracle fee to the committee; its 0.002 KAS stays in the copies "for
    good".
  - A.6's "0.002 KAS to the committee's pool" is false for it.
  - Part D misses this asymmetry.
- Bilateral anchors have their own tag (`bilateral.rs` 873-876, `ANCHOR_BILATERAL_TAG`; `KpfOrderPlace` reads "an
  anchor of a bilateral registry"). So the recommended default still needs two registries. E.3 row 3 counts "two
  registries to read" against the other option only.
- The default run creates libraries with `library create --copies 1` and then `registry create`: `clearing_cli` 20
  sites, `committee_cli` 10, `auditT20_cli`, `auditT26_orders`, `auditT27_cli`, `review_t22_exec`, `review_t22b`.
  - These break once the default changes, unless `lib_check` takes both families.
  - Their funding also changes: 810 to 864 KAS where it was about 532.
- The feature is in four `Cargo.toml` files, not two: kpf-protocol, kpf-cli, `kpf-artifacts` (its own `bilateral`,
  `lib.rs` 282-296) and `kpf-tests`.

**Smallest change:** split piece 1.

- **1a**: the gate goes (four `Cargo.toml` files, 39 `cfg` lines), and the default library stays the 75.
- **1b**: the library of both becomes the default only after these are done and listed under "Green by":
  - `lib_of`, `lib_check`, `library status`, `fees sweep` and `registry sync` accept it;
  - `library create` of both takes `--committee` and writes a fee pool;
  - the tests above are changed.

Say in E.3 row 3 that two registries are needed either way.

#### SW-4 (medium): a bilateral `buy` as "an order at the limit, then a match" sells the user's band to whoever sends the match

A.2 places "an order of the user's own **at the limit**" and then sends `order match`, about 6 s later. Once that
order has landed, anyone can match it first. They can use the intended resting order, or a short they place
themselves at the user's limit, at any price up to the user's limit (`KpfOrderMatch` 135-205: the price is the
sender's). They also take the order's tip.

REST 3.4 closed exactly this with `KpfTFill2`: "(i) a taker fills by `KpfTFill2`, at the resting order's limit, and
is itself the sender". The paper keeps STEP3's "convenience, not safety". That was true while no `buy` sent
marketable bilateral orders. Making `buy` do it by default makes it a price exposure of every bilateral `buy`. REST
3.4 (ii) also has `order place` refuse a marketable limit unless `--marketable`, which `buy` would have to force.

**Smallest change:** for each resting level, place the crossing order at that level's limit with min fill equal to
its size, so the band is zero. Say in A.6 that the tip goes to whoever matches first and that a race can leave the
order resting at that price. Or keep a bilateral `buy` to offered sides until `KpfTFill2`.

#### SW-5 (medium): who pays — (b) is direction-based, the built fee and the glossary are role-based, and a candidate is missing

> REPLACED on 8 December 2026 by the founder's decision, one book a market: (b) and its three books a market (SW-5) are no more; (c) is built on the live forms, `docs/DESIGN-ONE-BOOK.md`.

15.19's "Why" is "the price of being carried", charged because "the owner cannot end it". The glossary's clearing
party works "for a spread and a holding fee" (GLOSSARY 26). So the fee the founder has seen is paid to whoever
carries the other side.

(b) instead pays by direction:

- The tenth (a reserve's holder taking orders nobody matched, WHOLE 3.2.3) is paid only where it takes longs in a +f
  book and shorts in a -f book.
- So every fee level needs three books (0, +f, -f).
- This works only if `--fee-bps N` ("this side pays") is mapped to sign times direction. The paper implies that
  mapping (C) but never says it is what makes (b) serve the tenth.
- At nine parts in ten bilateral, splitting into three books per fee level is not quantified.

The candidate the paper misses:

- **(d) no fee on a bilateral position; the fee switch exists only with a reserve**, and the fourth cell is honestly
  empty.
- It costs no script and no library.
- "Make the skeleton selectable first" is met by three built cells and Part A.
- It keeps one meaning of "holding fee": the carrier is paid.

**Smallest change:** add (d) to B.2 and E.3 row 1 as the first option, with its cost (0 scripts, 0 KAS). State that
(b) serves the tenth only with books of both signs and the sign-times-direction mapping. Give the number of books
per market under (b).

#### SW-6 (medium): E.2 and E.3 row 4 tie step 3's first node run to an unreviewed feature

Step 3's watch and delegate are the only defence of a bilateral position ("Not given" 2). The recommendation makes
their first node run wait for pieces 3 to 10, which include a new engine review. The cost of the alternative is given
as 810 KAS, but that is testnet coin the project funds itself.

The cost of waiting also grows under SW-1. A library of 94 with twins that accept no-fee positions does not run step
3 "exactly as one of 89 would": the twins are reachable on every position in that run.

**Smallest change:** recommend running step 3 on a library of 89 now, and putting the five into the next library a
script change forces.

#### SW-7 (low): the second chain's fee leg is 130 bytes as written

B.6 gives the leg as `lg[0..103] + i9(price) + lg[111..120] + i9(from + 864 ticks)`. But `lg[0..103]` already ends
with the entry's push byte `0x08` at 102. `KpfStmtAnswerRow` 344 writes `lg.slice(0, 103) + row.slice(0, 8)`.

**Smallest change:** `lg[0..103] + price (8 bytes) + lg[111..120] + i9(from')`.

#### SW-8 (low): "today's scripts refuse a fee leg" is not true of `KpfBiMerge`

`KpfBiMerge` opens only `last1` and `legs2` (`legs2.length == 111 * n2`, line 157). The first position's earlier
legs come in `prev1`, an opaque chain (line 166). So a position whose fee leg is not its last merges with a no-fee
position under today's script, the fee leg carried untouched. This is harmless, since a merge moves no value.

Every other script was checked (list below): `KpfStmtAnswerRow` and `KpfBiAnswerPrice` (`byte[111] leg`) and
`KpfBiNet` (`legs.length == 111 * n`, line 132) refuse a fee leg. All the others carry the root as a hash. None of
them misreads a fee leg. I found no carrier that is a hole:

- the close by both (both sign);
- the hand-over (both sign, margins unchanged);
- the offer taking (margin unchanged, the leaver paid from the newcomer's coins);
- the deposit;
- the void's credit (raises a margin, reads no leg);
- the apply (writes what the row twin checked).

**Smallest change:** in section 1 and B.1, say that `KpfBiMerge` carries fee legs hidden in `prev1`, and that the
merge twin is needed only where `last1` or a leg of `legs2` is 129.

#### SW-9 (low): the net twin lacks a fee leg's eighth

`KpfBackedNet` holds a merged fee leg to an eighth of a leg's bound (15.19, held 7). The B.6 row for the net twin
says nothing of it. A same-direction net of two fee legs, each at most 1/8 of the bound, can reach 2/8. B.8 #11's
"within 5/8 of `MARGIN_MAX`" then fails: six legs of 1 + 5 times `MARGIN_MAX` could overflow a row's sums.

**Smallest change:** add "a netted fee leg is an eighth of a leg's bound, or the net is refused" to B.6.

#### SW-10 (low): the match twin's fee unit

- `x * |fee| / 10^6` overflows 64 bits for `x` above about 1.8 x 10^15 (c: 9.22 x 10^18 / 5,000). `KpfOrderMatch`
  bounds `x <= pm` with `pm` only below `MARGIN_MAX / (n/sc + 1)`. It needs the split product, as `quoteAt`.
- `max(1, ...)` contradicts "rounded down as `leg open --fee-bps` rounds": `reserve_cmds.rs` 3693 writes 0 and the
  command refuses. For a price below 200 sompi a unit, `max(1, ...)` passes the cap of a two-hundredth.

**Smallest change:** split the product; refuse a fee unit of 0 rather than raise it to 1.

#### SW-11 (low): numbers to correct

- **The genesis outputs.** The genesis writes `n + 1` copies, plus a fee pool where `--committee` is given
  (`thin_build.rs` 92-93 counts `n + 2`). With a fee pool:
  - 94 scripts: 96 x 9 = 864 KAS and a storage mass of 426,667 (c); at 8 KAS, 96 x 5,000 = 480,000, 4 % to spare;
  - the 75: 77 x 7 = 539 KAS and 440,000 (c);
  - 89 scripts: 819 KAS.

  The paper's 855, 532, 422,222, 434,286 and 475,000 hold only without a fee pool. A library of both, as built,
  never writes one (SW-3).
- **The 75's default.** A.5's "the 75: 7 KAS a copy" is the rule's least (`lib_copy_least`), not what `library
  create` writes. Its default is 2 copies at 10 KAS (`tcmds.rs` 573-574): 152 outputs, which by the same rule weigh
  608,000 (c), more than a block's 500,000. This is a default of the tool, not the paper's.
- **Arguments and stack.** `KpfBiMerge` and `KpfBiNet` take 12 arguments, not 13 (their entries;
  `KpfBiMerge.md` 50). Their twins take 13 with the length argument. The merge's 172 of 244 is measured at 2,445
  bytes (`KpfBiMerge.md` 52), not "at 2,403".
- **Timings.** "6.2 s and 5.9 s" are measured in LIVE-35 line 14 (m), not computed. The second placement took 4.4 s.
- **Test counts.** 979 and 1,182 are `aae565d`'s. `4bb1ccd` changed `auditT35_cli.rs`, `auditT35_void.rs`,
  `bilateral_step2.rs` and `stmt_void_refund.rs`, so E.1 piece 1's "1,182 (m)" is neither of `4bb1ccd` nor
  measured.

Every other number I recomputed holds:

- B.8 #1: 0.00002 and 0.001 KAS; 2,601 DAA.
- B.8 #7: 800 / 3,392 is 23.6 %.
- B.8 #8: 41 ticks, 4.1 %.
- B.8 #11: 5/8.
- B.4: 50 days and 1 day; 5 days.
- B.6: 4,650 bytes; about 14,300.
- B.7: 22,222; 0.13 %, 2.35 %, 7.58 %; 828 and 27 KAS.
- E.2: n <= 99.
- Script sizes against the pinned manifests: 3,061; 2,694; 1,599; 2,445; 3,843; 8,061.
- The 16 targets and the 39 `cfg` lines.

#### SW-12 (low): an offer note's "one hour" is the tool's default, not a bound

B.8 #6 bounds the fee a taker inherits by "the note's expiry of one hour". But `KpfOfferPlaceBilateral` takes any
expiry or none (148-149). `KpfOfferTakeBilateral` only hashes `expiry` (line 130) and takes a note after it, until
someone refunds it (STEP3 open question 9: "soft").

**Smallest change:** say that the bound is the leaver's cancel or a refund, and that the taker's tool counts the fee
to the present.

#### SW-13 (low): Part D misses three asymmetries

1. A committee fee pool exists for reserve-backed libraries only (SW-3).
2. A part of an offered side (`KpfOfferTakePart`) exists only for the reserve-backed form (STEP3 open question 8).
3. The bilateral statement commands wait and kill; the reserve-backed ones send and return (STEP3, "Left").
   `buy` and `sell` through one entrance meet this.

#### SW-14 (low): E.3 row 5 trades usability for one meaning

Under "no `--fee-bps`, no fee rows", a default reserve-backed `buy` refuses every offered position whose holder
charges. 15.19 and the glossary make that charge the holder's income, so the default `buy` may find nothing.
Usability is the founder's first measure.

**Smallest change:** state this cost in E.3 row 5's "Its cost".

#### SW-15 (low): piece 3's model cannot know `from` without rebuilding a match

STEP3 ("Left") says the reader rebuilds no match, hand-over, taking or close by both. A fee leg's `from` is the later
landing of the two orders. Without it, B.8 #12's loop cannot judge a fee row.

**Smallest change:** piece 3 includes rebuilding a match, with both orders' landing DAA.

#### SW-16 (low): the fee drags merged no-fee legs into liquidation

A bilateral liquidation ends the whole position (D 7) and is stated by the payee alone (`KpfBiAnswerClose`, kind 3,
the other side's key). The fee needs no price, so the payee knows to the tick when a payer crosses its maintenance
less the tolerance at a constant price. A no-fee position that anyone merged into a fee position (by nobody's
signature) is then liquidated with it.

**Smallest change:** add a sentence to B.5 and A.6 cell 2.

### Verdicts

- **Part A: build after these changes.**
  - SW-3: split piece 1. The gate goes now; the default library of both follows only when every reserve-backed
    command, the fee pool and the default-run tests take it.
  - SW-4: the crossing order at the resting level's limit.
  - SW-11: the library numbers with a fee pool, and the test counts as of `aae565d`.
  - SW-13 and SW-14: written into A.6, D and E.3.
- **Part B: not yet.**
  - Who pays is still open: SW-5's (d) is missing, and "Not known" 10 is the founder's.
  - Two design holes need to be closed on paper first: SW-1 (the twins' scope) and SW-2 (the opposite-direction net's `T`).
  - Smaller items: SW-7's bytes, SW-9's eighth, SW-10's overflow, and SW-6's decoupling of step 3's node run.

### Verified only by reading (nothing compiled, run or measured)

- **Scripts read whole or at the lines named:**
  - statements: `KpfStmtAnswerRow`, `KpfBiAnswerPrice`, `KpfBiAnswerWithdraw`, `KpfBiAnswerClose`, `KpfBiState`,
    `KpfStmtVoid`;
  - position changes: `KpfBiMerge`, `KpfBiNet`, `KpfBiCloseBoth`, `KpfBiHandOver`;
  - offers and orders: `KpfOfferTakeBilateral`, `KpfOfferPlaceBilateral` (expiry), `KpfOrderMatch`, `KpfOrderPlace`,
    `KpfOrderCancel` (hash only);
  - reserve-backed fee code: `KpfBackedOpenLeg` 200-246, `KpfBackedAnswerRow` 355-400 and 650-665,
    `KpfResCallClose` 210-225, `KpfBackedNet` 190-234, `KpfBidPlace` 112-122;
  - the generic answers' moving-length pins: `KpfStmtAnswerPrice` 145, `KpfStmtAnswerWithdraw` 145,
    `KpfStmtAnswerClose` 147 (a 183-byte position refused);
  - `KpfStmtApply`, `KpfStmtDispute`, `KpfStmtDisputePoint`, `KpfBiDeposit`: no leg read.
- **Rust read:**
  - kpf-cli: `lib.rs` (dispatcher 270-340, 494-505, 640-681), `tcmds.rs` (`lib_of` 417-431, `lib_create_cmd`
    568-590), `bilateral_cmds.rs` (`lib_cmd` 378-410, `opts` 190-205), `reserve_cmds.rs` 3675-3710 and `trade_cmd`
    2094-2220;
  - kpf-protocol: `bilateral_build.rs` 20-110, `thin_build.rs` 80-180, `bilateral.rs` 873-876;
  - the four `Cargo.toml` files.
- **Manifests:** script lengths read with a script that printed no hashes.
- **Docs:** ARCHITECTURE 15.19; REST 3.3-3.4; STEP3 (open questions, "Left", T35 rows); WHOLE 3.2;
  SHARD-SERVICES 1.4(e); LIVE-35 table; LEGS sizes; spec `KpfBiMerge.md`, `KpfBiNet.md`, `KpfBiAnswerPrice.md`;
  GLOSSARY head.
- **Reasoned, not run:**
  - the preimage argument that a 111-typed script cannot open a 129-byte leg (143- against 161-byte preimages);
  - SW-2's window from `KpfBiNet` 258-261;
  - SW-3's breakage from `lib_check` 178.

## As built, Part A (3 December 2026, on `53bb77c`; tool alone: no script, artifact or rule changed; read by no reviewer)

Pieces 1 and 2 of E.1, as the review's "What follows from it" left them: piece 1 as SW-3's 1a (the gate goes, the
default library stays the 75), and piece 2 with SW-4, SW-13 and SW-14. Nothing of Part B is built.

### What was built, and where

**1. The gate is gone: one binary serves both forms.**
- Removed under `crates/`: 39 lines `#[cfg(feature = "bilateral")]` (the review's count holds), 15
  `#[cfg(not(feature = "bilateral"))]` with the arms they chose, 9 `cfg_attr(not(feature = "bilateral"), ...)` in
  `ocmds.rs` and one `cfg!` in `args.rs`; `required-features = ["bilateral"]` of 17 test targets (9 in `kpf-protocol`,
  8 in `kpf-cli`: `listen_cli` came after the review counted 16); the feature itself from `kpf-protocol`, `kpf-cli` and
  `kpf-tests`.
- `kpf-artifacts` keeps `bilateral = []`, which gates nothing: the pinned `contracts/artifacts/bilateral/manifest.json`
  names it in its line "regenerate", and no artifact changes. Its `write` and `check` pin the 75 and the fourteen in
  every build.
- `BILATERAL_COMMANDS` joined `COMMANDS` (`lib.rs`); the bilateral form's switches are switches in every build
  (`args.rs`). The help is one text in two parts, both printed by `kpf help`, held to one list by `help_cli.rs`, each
  part's entries run as its form; a new test there holds every build to the bilateral commands.
- The default library stays the 75 (SW-3): `library create` writes it, and `library create --form bilateral` the 89 and
  its bilateral registry, as before.

**2. One entrance.**
- `crates/kpf-cli/src/entrance.rs` (new): `--fee-bps N` read in hundredths of a basis point (two decimals at the most);
  on a reserve-backed command below 0 refused with Part C item 3's words ("a user is never paid a holding fee on a
  reserve-backed position"), above 50 refused where the command bounds a fee; the one rounding, `fee_unit_at` (a unit's
  fee at a price, rounded down); the four cells' sentences (`told`); the one `book`.
- `buy` and `sell` without `--reserve` (`bilateral_cmds::trade_cmd`): the folder's offered sides of one leg whose
  effective entry crosses, taken whole (`offer take`, a transaction each); then each resting order of the other
  direction whose limit crosses, met by an order of the funder's at THAT order's limit, its least fill its whole size,
  no tip, and at once their match at that price (`order place`, `order match`; SW-4). Best first, at one price an
  offered side first. `--margin KAS` is for all the units, each order its share. Each match is checked by the model
  (`bilateral_match`) before its order is placed, so an order the match would refuse is never placed. With a node the
  order is waited for in a block before its match, and each step for the funder's coins of the one before. What is
  left is said, or with `--rest` placed as the funder's order at the limit; `--at-market [--slippage]` as on the other
  form. `--fee-bps` is refused with Part B's words, as on `order place`.
- What remains exposed between the two transactions is said once in the output before the first crossing order
  (`BETWEEN_THE_TWO`), and in the help and `RUNBOOK.md` 3: once the crossing order has landed anyone may match it before
  the user's match does, with that resting order or another of these terms, at a price no worse for the user than the
  level's (its limit is the level's price and its least fill all of it); whoever matches first has the resting order's
  tip; and where the resting order is gone first (matched, cancelled or refunded), the user's order rests at that price
  until `order cancel`. Where a match is not sent the command says the order rests, names its file and stops.
- `buy` and `sell` with `--reserve FILE` (`reserve_cmds::trade_cmd`): as before, and `--fee-bps N`, the most a leg taken
  pays a day, N basis points of the price a unit it is taken at. With no `--fee-bps` a row whose leg charges a fee is
  shown ("NOT TAKEN: ...") with the line that says how to take it, and none is taken (SW-14); with it, a row whose fee a
  unit is above N at its price is shown the same way. What a leg taken pays a day is said where it is taken. An order
  that closes (`--position`) refuses `--fee-bps`.
- `leg open --fee-bps N`: two decimals, turned to a unit's fee at the entry and rounded down; below 0 refused before
  anything is read (it was written as nothing, `.max(0)`); a fee that rounds to no sompi a unit refused; `--fee-a-unit
  KAS` the exact form, below 0 refused.
- `bid place --fee-bps N | --fee-a-unit KAS` in place of `--fee-max-a-unit` (Part C item 1): N turned to a unit's at the
  bid's price, rounded down; below 0 and above 50 refused.
- One `book` (`entrance::book_cmd`): the folder's bilateral orders and offered sides (`bilateral_cmds::book_rows`) and,
  for each `--reserve FILE` (given once or more), that reserve's offers and bids (`reserve_cmds::book_rows`), on one
  price axis, each line saying its two switches: "isolated" or "reserve NAME: holds X KAS" (and how many times its
  requirement, where the index prices every market of its ledger), and "no fee" or "pays N bp a day". `--form any`
  (the default) `| bilateral | reserve-backed`; a reserve-backed book asks `--reserve`.
- `show --object FILE` reads the form from the file: a bilateral position (legs, both margins and counter margins, both
  side cooldowns and their parity, the prices promised, the terms; no fee leg), order, offered side, anchor and statement
  (with `--prices`, its first wrong point) by `bilateral_cmds::show_cmd`.
- `executor run`: `--reserve FILE` the reserve-backed loop; `--keys`, `--watch-for`, or a file (`--position`,
  `--statement`) the bilateral one, the file's form read (a reserve-backed file is refused, pointing to the reserve's
  loop). Both given are refused (below).
- What a user is told before it signs (A.6): `buy` and `sell` of both forms, `order place` (the first cell) and `leg
  open` (the third and fourth) print the cell, what it faces, what backs its gain and what it pays by the day, with
  SW-13's three asymmetries and, for the bilateral cell, that its library has no fee pool (SW-3); the reserve-backed
  cell says its oracle fee reaches a fee pool only where the library was made with `--committee`.
- `GLOSSARY.md`: the holding fee's row as Part C item 4 words it, the bilateral half "not built"; "cross trader" and
  "clearing party" gone from the roles, "the reserve's holder" and "a taker" said; "What is not yet so in the code" as it
  stands now; a bullet of the one entrance's flags. `RUNBOOK.md` and the help follow.
- In this paper: SW-11's numbers in place in A.2 and A.5; SW-13 and SW-14 written into A.6, Part D (rows 11 to 13) and
  E.3 (rows 3 and 5), as "What follows from it" says.

### Departures from the paper and the review, and why

1. **The default library stays the 75** (A.5 recommended the library of both): SW-3, as "What follows from it" decides.
2. **A level is one resting order.** Two orders at one price are two levels: a match pairs two orders, and a crossing
   order whose least fill is all of it cannot be split between two.
3. **Which resting orders a bilateral `buy` meets**: those of the terms the user's own order would have (the market's,
   `--dispute-period` 600 and `--bond-bps` 1,000 unless said), of the same library and registry, not the funder's own
   and not past their expiry. Others that cross are said as passed over. A.2 said every resting order that crosses: a
   user would otherwise enter positions of terms it never chose.
4. **An offered side is taken only with `--committee FILE`** (`offer take` refuses one without the committee's line),
   whole (SW-13), with no delta, its maintenance judged at `--feed-log` or, with none, at the user's limit.
5. **`--fee-bps` on a reserve-backed `buy` is of the price a unit the leg is taken at**, the taker's entry; a leg's fee
   is fixed a unit a day at its holder's entry, so a leg of 25 basis points of 10 is 19.23 of 13 (the test's case). The
   book and the "NOT TAKEN" lines say a fee as bps of the line's price and in KAS a unit.
6. **`--fee-max-a-unit` is gone, with no alias** (Part C item 1, "in place of"); `--fee-a-unit KAS` is the exact form on
   `bid place` as on `leg open`.
7. **`--rest` on the bilateral form alone.** A reserve-backed order says what is left and the bid command, as before.
8. **Not built of A.2 and A.4**: `buy`/`sell --position` without `--reserve` (leaving by a side offered at the limit)
   and `--close` (refused, naming `offer place` and `position close`); and one `executor run` round over both forms.
   The two loops keep their folders by different readers (the reserve-backed one by `registry sync` of a reserve
   registry, the bilateral one by its own walk and `--sync-dir` of a bilateral registry), and their job names are each
   form's; whether one folder kept by both stays sound only a node can show. One process a form; both flags given are
   refused with the words "one round over both forms is not built".
9. **A bid's line in the book says "no fee"**: whoever hits it pays nothing a day; its text says the most fee a leg it
   takes may charge.
10. **The cells' sentences are printed** by the entering commands named above, not by `offer take` (which has its own
    lines) nor by `bid place`.

### The test counts

At `53bb77c`: the default build 988 passed, the build with `bilateral` 1,204 (the 216 more are the tests of the 17
gated targets). After the gate went (piece 1): one build, 1,205 passed (the 1,204 and one test in `help_cli.rs`,
`every_build_has_both_forms`). After piece 2: 1,210 passed, none failed: those and five tests in the new
`crates/kpf-cli/tests/switches_cli.rs` (each of the three built cells entered through `buy`, the fourth refused, two
resting levels met by two crossing orders at their prices, an offered side taken first where better, a negative
`--fee-bps` refused on `buy`, `leg open` and `bid place`, a reserve-backed `buy` with no `--fee-bps` showing and not
taking the row that charges, the one book of both forms). Changed tests: `help_cli.rs` (one list), `bilateral4_cli.rs`
(`book --form reserve-backed` with no reserve asks for one), `clearing_cli.rs` (`--fee-a-unit` in place of
`--fee-max-a-unit`). `kpf-artifacts check` passes, with and without `--features bilateral` (now empty);
`tools/check-sil-comments.py` is clean.

### What is left of Part A

- One `executor run` round over both forms, with `--listen` (A.4), and a job's name meaning one thing across them.
- `buy`/`sell --position` without `--reserve` and `--close` (A.2's second row).
- A reserve-backed `--rest` (a bid of what is left).
- The library of both as the default: SW-3's piece 1b (`lib_of`, `lib_check`, `library status`, `fees sweep` and
  `registry sync` taking it; `library create` of both with `--committee` and a fee pool; the tests that make the 75).
- `KpfTFill2`, which would make a taker's fill one transaction and end the exposure above (REST 3.4 (i)); and `order
  place` refusing a marketable limit unless `--marketable` (REST 3.4 (ii)), which a `buy` would then force.

### What only a node can show

- How often another sender matches a crossing order first, and how often a race leaves one resting; the two waits on a
  busy node (6.2 s and 5.9 s on LIVE-35's).
- Whether a `buy` of several levels finds an anchor for each order without waiting (each order spends one, found at
  the node), and the funder's coins back between steps.
- An offered side taken inside a `buy` with a node: its committee's line and its maintenance at `--feed-log`.
- A reserve-backed `buy`'s fee rows at the node's time (in the tests `--now` stands for it).

### What argues against it

- SW-4's exposure is narrowed, not closed: two transactions remain, a race can leave an order resting, and the user
  must cancel it; the command stops at the first match not sent.
- `--force` on a `buy` is passed to each order it places and each side it takes.
- One price axis ranks lines backed by different things; only the switches' columns tell a reserve's line from a
  margin's.
- A reserve-backed `buy` with no flag now takes fewer rows than before: a user who took fee rows unasked finds nothing
  until it says `--fee-bps` (SW-14's cost).
- Two readings of one fee in basis points: of the holder's entry where it is set, of the taker's price where it is
  bounded; both are shown with the KAS a unit.
- An empty feature named `bilateral` stays in `kpf-artifacts`.

## Part B read again (3 December 2026; one reviewer; by reading at `3b81343`, nothing compiled or run; SB-1 to SB-12)

**Part B was amended in place after this reading** (the line under its title; its findings closed in B.8's second
table). The reading stays as the record of why.

**What follows from it (the writer's choices after the review; the founder's to change):**

- **The bilateral half is built after four changes**, and first as its smallest piece (SB-10): the match's, the row's
  and the price's twins and the count's flag of SB-8, in a library of both of 92 scripts; a merge and a net of a
  position with a fee stay "not built" until their twins are. No script of the 75 and none of the 89 changes.
- **The reserve-backed half is not built as written.** The row's field B.5 took for the fee a reserve pays is the
  count of the market's option rows (SB-1), and a mark as B.5.4 words it defeats the 30-day bound (SB-2). B.5 is
  written again from the review's designs (the bound in the reserve's basis, the clock set to the mark's time, a mark at
  the leg's own entry, the list of 20 scripts) and read once more before any code. Until then the tool says "not
  built" for a fee a reserve pays, as for every direction not built.
- **One book or three** (SB-11): a rule by which the resting order names the fee it asks and the order that crosses
  takes it is sound with one book, at the cost of the three order scripts changed. (b), three books and no order
  script changed, is built first; the one book is reopened where the fee books prove thin.

Read at `3b81343` (`git show`); no script or crate changed between `54fce3f` (what the paper read) and `3b81343`
(`git diff --stat` empty). Nothing compiled, run or measured; no node touched. Line numbers are at `3b81343`.
(c) = recomputed here.

### Findings

| | Severity | One line |
|---|---|---|
| SB-1 | critical | The row field B.5 takes is not free: a futures row's ninth number is the count of its market's dated rows (17.8j, 2), read and written by two scripts and guarded by six |
| SB-2 | high | "The mark moves the clock by the whole ticks paid" keeps a backlog past 30 days payable mark after mark (30 days each 2,600 DAA), so the reserve owes more than its requirement holds; it contradicts B.7 #13 |
| SB-3 | medium | A leg that lost cannot be marked (`KpfBackedAnswerMark` 264, 268), so its user loses everything past 30 days while losing. `KpfBackedAnswerMark` is missing from the list of changed scripts |
| SB-4 | medium | The holder cannot end a fee its reserve pays. The 30 days cap the unpaid stock, not the flow: at a constant price the flow runs the reserve into a call for every user. Nothing says so |
| SB-5 | low | Unsettled point 4 is settled by reading: only `KpfBackedNet` 224 refuses a negative "before". The leg's time (34..42) must not move, because the call's young class reads it |
| SB-6 | medium | "23 to 25 of the 75" is wrong both ways: it misses `KpfBackedAnswerMark` and the trace's readers, and it counts two option-only scripts. Under SB-1's change it is 20, listed below |
| SB-7 | medium | Paying a reserve's fee over at most 30 days and a user's over 1,000 is a choice of capital and complexity, not of soundness. Only a user payee loses fees past the bound. The text should say so, and should name exact counting as the one-rule alternative and give its cost |
| SB-8 | medium | Once the payer signs one merge, the payer's signature on later merges is bypassed through `KpfBiMerge` (fee leg in `prev1`). A flag in the count closes this with no script change. The drag table leaves out about 55 KAS of fee |
| SB-9 | low | SW-2's "both sign" can be one signature: the side that an early `T` hurts |
| SB-10 | medium | B.9 ties the bilateral fee, which touches none of the 75, to steps 4 and 5. A smaller first piece (three twins and SB-8's flag, a library of 92) is consistent with "one rule" |
| SB-11 | low | Rejecting (a') is right only for "the second's ask". A maker rule or a midpoint is sound with one book. The real reason for (b) is SW-1, and B.2 should say that |
| SB-12 | low | Numbers and small claims: 23.6 % is 23.8 %; the 1,000 days are forgiven at an end; a mark's cost; `from` from the chain walk; forms.md is out of date |

---

#### SB-1 (critical): the futures row's last number is the count of its market's dated rows, not "nothing"

B.5.2 says `row[96..105]` is "nothing in a futures row" (it reads `forms.md` 248-250) and that only `KpfBackedOpenLeg`
319 and `KpfResApplyLeft` 168 touch it. That has been false since 17.8j was built:

- **The design.** `ARCHITECTURE.md` 6557 (17.8j, 2): "**the ninth field of a futures row** (what its legs were
  entered at: nothing, in a futures row, today) **is the count of the market's dated rows**". The futures row is the head
  of its market's option rows in the tree.
- **Written.** `KpfResPutRowOption` reads it at 223 (`count = row.slice(97, 105)`), raises it by 2 or 1 (273, 286) and
  writes it back (291).
- **Lowered.** `KpfResRemoveRowOption` lowers it by one (247-249) and empties the row only where the count is 0 and the
  row has no units (250-251).
- **Guarded.** `KpfResApplyLeft` 167, and the same test in the five other `KpfResApplyLeft*` scripts that leave a
  futures row (`Called` 188, `Many` 187, `ManyCalled` 212, `ManyOption` 235, `ManyOptionCalled` 258), empties a row
  "with no net, no gross and a last number of nothing". That guard exists so that a market's head is
  never emptied while it still counts dated rows. `KpfResCallPay` 117 and 276 say so: "A futures row may stand with no
  unit, as its market's head in the tree."
- **The Rust model.** `ledger.rs` 460-462, `count_of`: "what its futures row counts: docs 17.8j, 2".

What follows:

1. A fee number written there corrupts the count. `KpfResRemoveRowOption` 248 would then refuse, or accept, against the
   wrong count.
2. B.5.2's change "a futures row with no net and no gross is empty whatever that number holds" (and B.7 #16) would empty
   a market's head while dated rows still hang from it. After that, the scripts that need the head refuse:
   `KpfResRemoveRowOption` 246 (`row.slice(0, 60) == head`), `KpfResWriteExpiry` 232 and `KpfResPutRowOption`. The
   option rows are stranded.
3. Unsettled point 1 is answered no. Twelve of the 21 scripts that take `byte[420] rows` slice them, and two of the
   twelve read this field with another meaning.

**Smallest change.** Record the bound in the reserve's basis, not in a row. The basis is "what the legs were entered
at", 121..129 of the reserve's moving part.

- **Entry.** At an entry where the reserve pays, `KpfBackedOpenLeg` adds `30 x day` to the basis. It already writes the
  basis at 278-284 and 334.
- **Leaving.** The six `KpfResApplyLeft*` scripts that leave a futures row subtract the leaving leg's `30 x day`. They
  already write the basis and see each leg whole.
- **A mark.** It leaves the basis as it is.
- **Withdrawal and call.** `KpfResAnswerWithdraw` 251 (`has + sn - basis < need`) and `KpfResAnswerCall` 252 then see
  the bound with no change to the trace and no change to `KpfResAnswerRow`. Unsettled point 2 goes away.
- **No lying about it.** The basis is part of the reserve's state, which these scripts read, and not a number the holder
  states in a trace. A withdrawal cannot misstate the bound, as it could misstate a fourth sum in the trace (X15's class).
- **The gate.** It adds `30 x` the leg's day to `gneed` (314).
- **Costs.**
  - A leftover from rounding in nets and parts stays in the basis for good. It reads low, which is the safe side.
  - The per-row gate sees only this leg's bound, not the row's total.
  - The basis now means one thing more. Say so in `forms.md` and in 15.19.

The other way is to widen a row, which changes all 21 scripts that take `byte[420]`. Correct `forms.md` 248-250 either
way.

#### SB-2 (high): the mark's clock must move to `t0`, not "by the whole ticks paid"

B.5.4 says the mark "moves the leg's clock by the whole ticks paid", and the count is capped at 30,000 ticks.

- **Read literally**, a clock 300 days old is paid 30 days and moved 30 days, so it is still 270 days behind.
- **The next mark** pays another 30 days at once. A user states again after
  `when = t0 + 2 x (maxDelay + 2 x dispute period)` (`KpfBackedAnswerMark` 254): 2,600 DAA at a max delay of 100 and a
  dispute period of 600 (c), about 4.3 minutes.
- **So a 300-day backlog is paid in 10 marks in about 43 minutes** (c), while the requirement held 30 days of it.
- **That is the failure B.5 exists to prevent.** The reserve's real claim (the whole backlog) is above what its equity
  counts ("its equity reads high by it").
- **The bilateral half uses the same words on purpose.** There, "from' moves only by the ticks paid" makes the 1,000-day
  cap "not a forgiveness".
- **B.7 #13 assumes the opposite** ("owed 30 days at most ... the user's own loss"). The paper contradicts itself, and
  its literal sentence is the unsound one.

**Smallest change.** A mark of a leg the reserve pays sets the leg's clock to its `t0`: "before" becomes `time - t0`,
which is negative past the leg's time (SB-5). At most 30,000 ticks are paid, rounded down. The rest and the part of a
tick are forfeited. Write this in B.5.4, B.7 #13 and #14, and in Part C's "How long".

#### SB-3 (medium): a leg that lost cannot be marked; `KpfBackedAnswerMark` is not on the list

- **The end of a mark refuses a loss.** It is wrong where `gl <= 0` (264), and where what the leg keeps unrealized is
  below its band (268).
- **Its note carries the gain alone.** `i9(gl)` at 285.
- **The mark's row carries the clock unchanged.** It writes `lg[0..103] + ne` (`KpfBackedAnswerRow` 663).
- **So a user whose leg is under water cannot mark.** The fee the reserve owes it stops at 30 days, exactly while it is
  losing. It does help the user's maintenance meanwhile, through the rows.
- **A position at its maintenance cannot take the fee out either.** The fee is paid to the user's key
  (`KpfResApplyMark`), so the cushion would leave the position.
- **What the paper names.** Unsettled point 3 names `KpfResApplyMark` 131 (`asked > 0`), which is the lesser gate.

**Smallest change.**

- **A mark at the leg's own entry.** `ne` equal to the entry asks the fee alone.
- **`KpfBackedAnswerMark`.** It asks `asked > 0` in place of `gl > 0`, skips the band test where `ne` is the entry
  (nothing is realized), and writes `t0` and the total asked into the note.
- **`KpfResApplyMark` and `KpfResApplyMarkCalled`.** They recompute the fee from the leg shown and `t0` (at most 30,000
  ticks), hold `asked == gain + fee`, and move the basis by the gain alone. The trace row needs no new field.
- **The list.** Add `KpfBackedAnswerMark` to B.5's list.
- **What the user is told (A.6 cell 4).** A leg that lost is marked at its own entry. A position at its maintenance
  cannot take its fee out, and loses what is past 30 days, unless the fee is paid into its coins.

#### SB-4 (medium): a fee the reserve pays is a flow its holder cannot end

15.19 made the user pay because "the owner cannot end it". The reasoning now cuts the other way. No statement of the
holder closes a user's leg, and the holder's liquidation (kind 9) needs the user below its maintenance, which a fee the
user receives never brings about. So once the holder signs a fee its reserve pays, the fee runs for as long as the user
likes.

The 30 days bound the unpaid stock, not the flow. At a constant price the reserve is drawn down by the day's fee until it
reaches its requirement, and then anyone calls it, which ends every user's legs. Two examples (c):

| Surplus | Leg | Fee a day | Callable after |
|---|---|---|---|
| 30 KAS | 1,000 KAS at 1 bp | 0.1 KAS | 300 days |
| 30 KAS | 1,000 KAS at 10 bp | 1 KAS | 30 days |

Compare the other cases: in the bilateral form the payer closes alone (kind 4), and in the reserve-backed form a user
who pays closes its leg. Only this cell has a payer with no way out. B.7 #12 counts only the holder's own legs.

**Smallest change.**

- **What the holder is told.** "your reserve pays N bps a day for as long as the user holds; it ends only by the
  user's leaving or your reserve's call".
- **What `book` and `show` say of a reserve.** Its fee flow a day, and its days to a call at a constant price.
- **For the founder.** A term on the fee the reserve pays. A futures leg's bytes 58..66 are free: `KpfBackedOpenLeg` 214
  holds them to zero, `KpfBackedNet` writes zero, and they are read only for option legs (`KpfBackedAnswerRow` 426,
  `KpfBackedCancelLeg` 157, `KpfBackedExpireLeg` 318). Past the term both sign to go on, or the fee stops.

#### SB-5 (low): unsettled point 4 is settled by reading

**The leg's time cannot be moved.** 34..42 is the leg's age for the call's young class: `KpfResCallClose` 255,
`KpfResCallCloseOneLeg` 258, `KpfResApplyLeftCalled` 113 and `KpfResApplyMarkCalled` 180. So a mark must move "before"
(42..50) instead.

**A negative "before" is read correctly.** Every reader computes `time - before` with signed arithmetic:

- `KpfBackedAnswerRow` 384;
- `KpfResCallClose` 222 and `KpfResCallCloseOneLeg` 225;
- the `feeOf` of `KpfBidHit` 124, `KpfBidHitOffered` 110, `KpfBidHitPart` 123, `KpfBidMatch` 102 and `KpfBidMatchPart`
  105.

**One script refuses it.** Only `KpfBackedNet` 224 (`require(back >= 0)`), which is already in the sign group.
`KpfBackedOpenLeg` 213 asks for a "before" of nothing only at an opening.

**Change.** Move the point from "not settled" to B.5's design.

#### SB-6 (medium): the count of changed scripts

**As written, the 23 to 25:**

- miss `KpfBackedAnswerMark` (SB-3);
- would need, under the row design, `KpfResPutRowOption` and `KpfResRemoveRowOption` (SB-1);
- would need, for a fourth sum in the trace, all six scripts that parse the trace's 184-byte head and 40-byte rows.
  Three of them are not listed: `KpfStmtState` 273-293, `KpfResAnswerPrice` and `KpfResAnswerRowOption`. The other
  three are `KpfResAnswerRow`, `KpfResAnswerWithdraw` and `KpfResAnswerCall`;
- count "the eight `KpfResApplyLeft`", of which `KpfResApplyLeftOption` and `KpfResApplyLeftOptionCalled` take one option
  leg and no futures row (their headers). They change for step 5's payout limit, not for this.

**Under SB-1's basis design, it is 20 of the 75:**

| Group | Scripts |
|---|---|
| The sign | `KpfBackedOpenLeg` (with the gate and the basis), `KpfBackedAnswerRow` (with the mark's row), `KpfResCallClose`, `KpfResCallCloseOneLeg`, `KpfBackedNet`, `KpfBidPlace`, `KpfBidMatch`, `KpfBidMatchPart`, `KpfBidHit`, `KpfBidHitPart`, `KpfBidHitOffered` |
| The basis at a leaving | `KpfResApplyLeft`, `KpfResApplyLeftCalled`, `KpfResApplyLeftMany`, `KpfResApplyLeftManyCalled`, `KpfResApplyLeftManyOption`, `KpfResApplyLeftManyOptionCalled` |
| The mark | `KpfBackedAnswerMark`, `KpfResApplyMark`, `KpfResApplyMarkCalled` |

**Checked and unchanged:**

- the offers and the bids' moves of a position (`KpfOfferTake`, `KpfOfferTakePart`, `KpfBidMatch*`): they move a leg
  and add no claim;
- `KpfBackedAnswerWithdrawClose`, `KpfBackedAnswerSplit`, `KpfResVoidLeft` and `KpfBackedCancelLeg`: they read no fee,
  and a cancel's tag-8 note is applied by `KpfResApplyLeft`.

**Change.** Replace B.5's table and B.11 #5 with this list.

#### SB-7 (medium): the two directions' regimes, and whether one rule is possible

The question was whether the difference is the old rule under a new name or something soundness forces. It is neither:
it is a choice.

**Not forced by soundness.** Exact counting is sound in both directions and forfeits nothing. The reserve keeps, for the
fees it pays, the day's sum `D` and the sum of each day times its clock, both in ticks. What it owes at a statement's
`t0` is then `t0 x D - S`. Every entry, leaving and mark changes these two numbers by adding to them, so the order in
which notes are applied does not matter. Its costs:

- two fields, where SB-1 shows there is not even one free;
- a bound on `D` that keeps `ticks x D` within 64 bits;
- `KpfResApplyMark` must then write the row. Today it reads none (its header, lines 19-22).

Part D row 5 already names this as "what would reopen it".

**Not the old rule either.** The 30 days hold capital to a bound: 1,000 days would hold five times the notional at the
cap (B.10 #2). But the result is lopsided in a way the paper does not say:

- only a user payee loses what is past the bound, and loses it on any leg that lost (SB-3);
- a holder payee never loses its fee within 1,000 days and needs to do nothing;
- in the reserve-backed form the rounding always goes against the user, both ways (B.2). For the day this is forced: parts
  and nets do not touch the reserve, and `floor(a) + floor(b) <= floor(a + b)`. For the count of ticks it is not forced.

**Smallest change.** State the 30 days as a choice of capital, and say who loses what. Put exact counting in B.10 #2 as
the one-rule alternative, with its cost.

Correct B.7 #13 and #15 as well. A user can bring back a forfeited part by netting a stale leg with a younger one of the
same direction:

- **The case** (c). One leg's clock is 60 days old, so 30 days of it are payable. The other leg is new and charges the
  same day.
- **After the net.** The fold puts the merged clock 30 days back, so 60 days of the first leg's day are owed where 30
  were.
- **What still holds.** The bound in the requirement, because the merged day is at most the sum of the two.

#### SB-8 (medium): the payer's signature on a merge is bypassed after one merge; a count flag closes it

**The bypass.** `KpfBiMerge` opens only `last1` and `legs2` (157, 166). A fee position comes from a match with one leg,
so its first merge goes through the twin, which asks for the payer. After that merge, the position's last leg is the
second position's, a leg with no fee. From then on, `KpfBiMerge` merges any number of no-fee positions into it with
nobody's signature. B.7 #9 admits this, and leaves it to "said to the payer".

**The flag.**

- **What the built merge does.** `KpfBiMerge` holds the two marks equal (155) and asks `mk <= 1` (156).
- **The flag.** Let the match's twin write the count as `1 + 1000 x (2 + m)`.
- **The effect.** The built `KpfBiMerge` refuses every position with a fee leg, whatever its legs show.
- **No other built script changes:**
  - `KpfBiNet` carries `count / 1000` unchanged (353) and refuses a 129-byte leg by its length (132);
  - `KpfBiAnswerWithdraw` 220 and `KpfBiAnswerClose` 219 read `count % 1000` alone;
  - nothing else divides by `MARK` (search).
- **The tool's model changes:** `bilateral.rs` 418, 506 and 1591.
- **The merge twin.** It keys off the flag, not the lengths it can see. It accepts two flagged positions, or one flagged
  and one unflagged under the payer's signature, and writes the flag.

**The drag table (B.7 #9) understates it** (c). Merged, the payer at 0.5 KAS a day pays 110 days more fee:
`(121 - 11) x 0.5`, which is 55 KAS. That is twelve times the 4.5 KAS of extra liquidation fee the table shows. Its
1,000 KAS position is also liquidated, where alone it never would be. Add that row.

#### SB-9 (low): one signature is enough where SW-2 asks for both

An input's landing `T` is never after the transaction, so a sender can only choose `T` early.

- **Same direction, two payers.** The amount owed to `T` changes with `T` by `T x (dayA - dayB)`. Only one side's net
  receivable grows with `T`.
- **Opposite directions, unequal units.** The same holds for the net payee.

That side's signature alone is enough: an early `T` harms only the side that chose it.

**Change.** Write in B.4: "signed by the side that an early `T` costs". One side can then net without the other online,
with its own cooldown rule (T32-2).

#### SB-10 (medium): what to build first

**The coupling.** B.9 says "built together, or not at all" and makes this part wait for step 5's library. But the
bilateral twins touch none of the 75, and the library of both is already its own library (Part A as built).

**The smallest first piece.**

- **The scripts.** `KpfOrderMatchHoldingFee`, `KpfBiAnswerRowHoldingFee`, `KpfBiAnswerPriceHoldingFee`, and SB-8's
  flag.
- **What it leaves out.** The flag makes the built `KpfBiMerge` refuse fee positions, and `KpfBiNet` refuses them by
  length. Merging and netting a fee position stay "not built" and are said so.
- **The library.** A library of both of 92 (c):

  | | Outputs | Cost | Storage mass |
  |---|---|---|---|
  | No fee pool | 93 | 837 KAS | 413,333 |
  | With a fee pool | 94 | 846 KAS | 417,778 |

  No script of the 75 changes.

**Consistent with "one rule".** Part C item 3 already refuses a direction not built, alike in both forms. Piece 0's
words cover the fee a reserve pays.

**Review load.** One review of three twins. Compare the paper's plan: one library holding 20 or more scripts of the 75
changed in place, five twins, and steps 4 and 5. "A reviewer a feature" (B.9 piece 9) cannot keep up with that, and the
reserve's flow and monthly marks can be measured only on a node.

#### SB-11 (low): (b), and what "the difference" can mean

> REPLACED on 8 December 2026 by the founder's decision, one book a market: (b) and its three books a market (SW-5) are no more; (c) is built on the live forms, `docs/DESIGN-ONE-BOOK.md`.

**Where B.2 is right.** Rejecting (a') is right where the second order's ask decides.

**Two sound rules B.2 does not weigh:**

- **The maker rule.** The resting order's bound decides; a tie at one DAA score goes to the long. This is price-time
  priority, with one book a market.
- **The midpoint** of the two bounds.

**Why (b) still wins.** Neither rule's cost is the 27 arguments. Their cost is two things:

1. The order's state changes, so `KpfOrderPlace` and `KpfOrderCancel` (and the refund) need twins.
2. More important, SW-1. Two orders whose bounds overlap at zero would make a position with no fee through a new script.
   The other way out is to keep the old state for no-fee orders, and then no-fee orders and fee orders cannot meet, which
   splits the books again.

**What (b) costs the founder's picture.** Nothing for the nine tenths, who share one book. A fee user never meets that
book.

**Change.** Say these two things in B.2 and B.10 #1.

#### SB-12 (low): numbers and small claims

- **B.7 #3** (c). With `t0` on the grid of 100 and a side cooldown of 2,601, the worst a clock set to `t0` forgives is
  808/3,400 = 23.8 %, not 800/3,392.
- **B.3, the 1,000 days.** They are an overflow bound only at a withdrawal. At a close or a liquidation, a fee more than
  1,000 days old is forgiven. At 1 bp a day, a payer whose margin is above 14.5 % of the notional (the 4.5 % line plus
  10 %) gets there. Say it.
- **A mark's cost.** Whoever applies the note keeps a note's least, 0.2 KAS (`NOTE_MIN`, `KpfResApplyMark`). A mark
  applied by someone else pays for itself at 1 bp a day only above about 67 KAS of notional (c: 0.2 / 0.003). Say it in
  A.6 cell 4.
- **B.11 #6.** The chain walk gives each accepted transaction's chain block DAA (`node.rs`, `ChainTx.daa`, about line
  903). That is the coin's landing, which `OpTxInputDaaScore` reads. This is reasoning about Kaspa, not checked on a node.
  So a loop or sync that reads the chain need not search for `from`.
- **`forms.md` 248-250.** "nothing in a futures row" is out of date (SB-1).

### Verdicts

**Bilateral half: build after these changes.**

1. SB-8: the count flag, and the merge twin keyed off it. Or else drop the claim that the twin stops a payee. Add the
   fee row to the drag table.
2. SB-10: decouple from the reserve-backed library. First piece: three twins and the flag, in a library of both of 92.
   The merge and net twins come after.
3. SB-9, optional: one signature.
4. SB-12's numbers.

The 129-byte layout, the two chains, B.3's bounds, SW-1's refusals, SW-2's four cases and B.6's reader all hold as
written.

**Reserve-backed half: not yet.**

- SB-1: the chosen field is in use.
- SB-2: the mark, as written, defeats the bound.
- SB-3, SB-4, SB-6 and SB-7 need writing.

Each has a design above: the bound in the basis, the clock set to `t0`, a mark at the leg's own entry, and the list of
20. With those, B.5 should be written again and read once more before any code.

### Verified only by reading (nothing compiled, run or measured)

- **Paper.** The paper whole at `3b81343`, and its diff against `54fce3f` for Parts C, D and E.
- **Scripts read whole, or at the lines cited:**
  - `KpfBackedOpenLeg`, `KpfResAnswerRow`, `KpfResAnswerWithdraw`, `KpfResAnswerCall` (195-300);
  - `KpfBackedAnswerRow` (150-690), `KpfBackedAnswerMark`, `KpfResApplyMark`, `KpfResApplyLeft`,
    `KpfResApplyLeftMany`;
  - `KpfResPutRowOption` (180-300), `KpfResRemoveRowOption` (195-270), `KpfResCallPay` (`end`), `KpfResWriteExpiry`
    (225-245), `KpfBackedNet` (120-300), `KpfBidPlace` (110-125), `KpfBidHit` (105-145), `KpfResCallClose` (200-240),
    `KpfBackedCancelLeg` (150-160);
  - `KpfStmtAnswerRow` (145-370), `KpfBiMerge` (140-200), `KpfBiNet` header, `KpfBiState` (242-256);
  - the headers of `KpfResApplyLeftOption`, `KpfResApplyLeftManyOption`, `KpfResVoidLeft`, the bid and offer scripts.
- **Searched across `contracts/*.sil`:** the 105-byte row slices; `byte[420]`; the trace's 184/56 parse; the leg's
  bytes 34..42, 42..50 and 58..66; `MARK`; the basis.
- **Script lengths** from the pinned manifests, with no hashes printed. They match the paper: `KpfOrderMatch` 3,061,
  `KpfStmtAnswerRow` 2,694, `KpfBiAnswerPrice` 1,599, `KpfBiMerge` 2,445, `KpfBiNet` 3,843 and `KpfBackedAnswerRow`
  8,061.
- **Rust:**
  - `ledger.rs` 450-470, `bilateral.rs` (the `MARK` lines);
  - `entrance.rs` 13 and 75-90, `reserve_cmds.rs` 3085-3095, `lib.rs` 44-50, `node.rs` (the `ListedUtxo` and `ChainTx`
    definitions);
  - `fee_model.rs` exists, with its 3,000-pair loops.
- **Docs:** `ARCHITECTURE.md` 17.8j (6537-6560), `forms.md` 100-300, `GLOSSARY.md` 26-32, `KpfBiMerge.md`
  and `KpfBiNet.md` on their sizes and stack.
- **Recomputed:**
  - every (c) of B.2 to B.10: 150 days, 3 days, 11 and 121 days, 0.00002 and 0.001 KAS, 2,601 DAA, 41 ticks, 0.5175 and
    1.5525, 5/8 and 6/8 of `MARGIN_MAX`, 1.8 x 10^15, the 3 and 150 KAS, 0.3 %, 855, 864, 422,222, 426,667, n <= 99.
    All hold except 23.6 % (SB-12);
  - the 23-to-25 sum from B.5's table (it adds up, but its list is wrong: SB-6).
- **Reasoned, not run:**
  - SB-2's backlog arithmetic;
  - SB-4's flow;
  - SB-7's additivity, and that a net brings forfeited fee back;
  - SB-8's flag against every reader of `MARK`;
  - SB-9's argument that a chosen `T` is never after the present;
  - that the basis design keeps the equity tests exact.

## B.5 read a third time (3 December 2026; one reviewer; by reading at `4e58483`, nothing compiled or run; SC-1 to SC-11)

**What follows from it (the writer's choices after the review; the founder's to change):**

- **B.5 is built after these changes, with no further full reading**, and as ONE regime for both directions (the
  review's third point, lines 4 and 5), which is what "one rule for every combination" asks: every leg with a fee, of
  either sign, in a position with one side behind a reserve has an end at most 30 days after its clock, in the leg's
  bytes 58..66; every count runs from the clock to the earlier of its time and the end, rounded down, and so does a
  net's day; either side is paid where the leg leaves or is called; where the payer is the side behind a reserve, its
  fee from the clock to the end is held in that reserve's basis. 17 of the 75 scripts change and no byte is added.
- **The mark that asks the fee alone is not built** (SC-1, SC-6): with an end it is not needed, and it would have let
  a position below its maintenance take up to the bound to its key.
- **The bound is the fee from the clock to the end**, not 30 days held until the leg leaves (SC-3): nothing is
  counted twice and nothing stays locked after the end.
- **The entry gate does not protect a reserve from the sum of its own fees** (SC-2): a call is the defence, and the
  tool of the side behind the reserve refuses an entry that leaves its equity, less every bound, below its
  requirement. The sentence that side is told before it signs is corrected (SC-4).
- What the two directions still differ in is said as what a script forces (the bound in the payer's basis: that is
  the reserve's switch, not the direction) and nothing else (SC-5). The cost of the one regime, said plainly: a fee
  paid to the side behind the reserve also ends within 30 days, and the two enter again to go on.

Scope: Part B, B.5 as amended (paper lines 405-614), with what B.2 (226-228), A.6 cell 4 (170), B.7 rows 12-19
(669-680), B.8, B.9 piece 7, B.10 row 2 (889), Part C "How long" (930) and B.11 say of it. Read against
`docs/PRINCIPLES.md` at `4e58483` first. Every script was read at `4e58483` by `git show` (contracts did not change
between `84173bc` and `4e58483`: `git diff --stat` empty). **Nothing was executed**: no cargo, no test, no node, no
network; no file of the repository was edited. Line numbers below are at `4e58483`.

Words: "side A" is the side whose margin is in the position; "side B" is the side behind a reserve (in the 171-byte
form today always B, a gap the principles list).

### Findings

| | Severity | One line |
|---|---|---|
| SC-1 | high | The mark at the leg's own entry: `KpfBackedAnswerMark` is shown no leg, so it cannot tell "the new entry is the entry"; and skipping its line 268 leaves the marked leg's loss outside the test of line 273. A position below its maintenance, or bust, takes up to B (15 % of the leg's notional at the cap) to its key by a statement no watcher can dispute |
| SC-2 | medium | B.7 #12 and item 7 overclaim. The gate reads `has - owed` against one row and one leg's B, never the basis: the sum of B may pass what the reserve holds, the reserve is callable at once, and until someone calls, right statements pay the fees out. The defense is the call, not the gate |
| SC-3 | medium | With a term, 30 days of fee held in the basis until the leg leaves double-counts every fee paid at a mark (up to 2B over the term) and stays after the end. Hold the fee from the leg's clock to its end instead: same scripts, sound, half the capital at worst |
| SC-4 | medium | Item 11's table and the sentence side B is told ignore B, which B.5 itself takes off the equity at entry: 270 days, not 300; at 10 bp the entry eats the whole 30 KAS surplus (callable at the first fee paid), not "after 30 days" |
| SC-5 | medium | Principle 5: B.2's reason for rounding the count down where a reserve pays is false (rounded up it never passes B either). Of the differences between the two directions only the bound in the payer's basis and the net's day are forced by a script; the rounding of the count, the two caps and payment at marks are choices |
| SC-6 | medium | Principle 8: the fee mark (items 4, 5, 13) is machinery for side A alone (only A states kind 13), three scripts more, and with a term it is not needed. The term exists because side B cannot close a leg (the A/B gap), and B.5 writes it as a rule of "the reserve" rather than of the payer's switch |
| SC-7 | low | Unsettled point 5 settles by a bound, not "a few sompi": at most 30 sompi a part, at most 30 sompi a unit a net, read low |
| SC-8 | low | The list of 20 is complete by reading. `KpfBidPlace` need not change; the three mark scripts change only if fees are paid at marks. Item 4's list of young-class readers misses three (harmless) |
| SC-9 | low | Item 9's "the earlier end" reads nothing (0) where one leg has no fee and so no end |
| SC-10 | low | Unsettled point 7: the equity readers ignore `owed` (75..84). Under a payout limit an IOU, of a gain or of a fee, is written while the reserve holds coins and stands outside the equity a withdrawal is tested against: step 5's to close, not B.5's |
| SC-11 | low | Words and small claims: B.5 writes "the user" and "the reserve's holder" as the two sides; B.7 #17's "a fee's part is at most the leg's B" holds of a real leg only; `forms.md`'s reserve column lacks 75..138 |

---

#### SC-1 (high): the mark at the leg's own entry

**What the paper says** (item 5, 484-492): `KpfBackedAnswerMark` "asks `gain + fee > 0` in place of `gl > 0`, skips
268 where the new entry is the entry (nothing is realized)".

**What the script is shown.** `KpfBackedAnswerMark.answer` (`KpfBackedAnswerMark.sil`:142) takes `who, ageb,
slotLen, terms, root, moving, t0, said, outs, bond, stater, disputePeriod, maxDelay, held, dkey, point, at, rkey,
verdict`: no leg. The leg's entry is nowhere in what it reads (`said` holds the new entry at 0..8 and the leg's
chain at 16..48, line 285; the last row's sums at 204-208). So "where the new entry is the entry" cannot be tested
there without a new argument (the leg, held to `said[16..48]`) or a new field in the row, which item 5 says is not
needed.

**What skipping 268 lets through.** For the marked leg (`leaves == 1`, kind 13) `KpfBackedAnswerRow` puts what the
leg has beyond its new entry into the first sum (`dg = worth - wne`, 652-663) and adds nothing to LS: LS takes only
the losses of legs that stay (666-669). In `KpfBackedAnswerMark` the first sum is `kept` (204), read by 268 alone;
273 tests `coins - NOTE_MIN + tk >= R + premiums + LS`. At a new entry equal to the entry, `kept` is the leg's whole
unrealized result. Where it is a loss and 268 is skipped, the loss is in no test. A position whose marked leg has lost
more than its coins can still mark it at its entry and take the fee to its key (`KpfResApplyMark` pays the note's key,
171-176).

**What it costs.** With coins C, the leg's loss L and the fee F owed by side B's reserve: paid at the leaving, F is set
off against L and the reserve recovers `min(C, L - F)`; marked first, it recovers `min(C, L) - F`. Where `C < L - F`
the reserve loses F more. At the cap a 30-day fee is 15 % of the leg's notional (c: 50 bps x 30), three times the
default maintenance of 5 % (section 1): the fee is the larger number. The statement is right by B.5's rule, so no
dispute stops it; the maintenance test is bypassed.

**Smallest change.** Replace "skips 268 where the new entry is the entry" by: **268 goes; 273's right side takes
`max(0, row[80..88] - kept)` more.** Where `kept` is at least the band, nothing changes from today; where it is
below (a losing leg at its entry, or a mark too near the price), the shortfall is held by the coins. It needs no leg
and holds the test "the position stands without the fee". Or, with a term, drop the fee mark (SC-6) and this path
does not exist.

#### SC-2 (medium): the gate bounds one leg; the sum of B is bounded by the call

`KpfBackedOpenLeg.sil`:314 tests `iAt(sm, 67) - iAt(sm, 76) >= gneed || gneed <= gneed0`: what the reserve holds less
what it owes, against **this row's** requirement at the leg's entry. B.5 adds this leg's B. It reads neither the
basis (121..129) nor any other leg's B. An entry adds B to the basis but not to `owed`, so the next entry's gate sees
the same `has - owed`. N entries each with `B` up to `has - owed - gneed` pass; the sum of B is N times that.

- B.7 #12 ("`B` is in the gate and in the equity at the entry, so no such entry passes that the reserve cannot
  hold") and item 7 ("a call comes while the reserve still holds what its fees can be") are false as written. Unsettled
  point 4 says the true thing; the two sentences contradict it.
- **What it allows.** Side B signs entries to keys it owns (B.7 #12's case) or signs carelessly. The equity
  (`has + sn - basis`, `KpfResAnswerWithdraw.sil`:251, `KpfResAnswerCall.sil`:252) falls below the requirement at
  once, so anyone may call. Until the call lands, each fee is paid by right statements (a mark, or a leaving): a fee
  is a transfer with no counter-asset, where a price gain paid to one key is matched by a loss in another position
  the reserve can liquidate. Accrual is at most 50 bps of notional a day, so over a call's few minutes it is small;
  with nobody calling it runs to the sum of B (X13's class: a reserve nobody watches).
- **No field to do better.** A reserve's moving part has none free: 111..120 is the bond rate, hashed into the
  reserve's id (`KpfResOpen.sil`:144), 120..129 the basis, 129..138 the call time (`KpfResApplyLeft.sil`:108).

**Smallest change.** Rewrite B.7 #12 and item 7: "the gate bounds this row and this leg; the sum of B may pass what
the reserve holds; such a reserve is callable at once, and the call is what stops the fees, as after a price move".
Move unsettled point 4 into the design with that sentence. Add to B.5 item 11 (what side B is told) and to the tool:
side B's tool refuses to sign an entry that leaves its equity, less every B, below its requirement.

#### SC-3 (medium): with a term, hold the fee to the end, not 30 days until the leaving

Item 2 (453-459): B = 30 x day enters the basis at entry, "nothing else moves B: a mark leaves it", and it leaves
the basis at the leaving. Item 5: a mark moves the basis "by the gain alone".

- **Without a term** that is right: after a mark the stock can grow to 30 days again.
- **With the recommended term** it over-reserves. After a mark at `t0` pays F, `has` falls by F and B stays, though
  what can still be owed is the fee from `t0` to the end, at most B - F. Over a 30-day term with monthly marks the
  equity reads low by up to 2B: 6 KAS on 1,000 KAS at 1 bp, 300 KAS at 50 bp (c: 2 x 3, 2 x 150). After the end B
  stays until side A leaves, which side B cannot cause: 150 KAS held for nothing on that leg at 50 bp. Against "margin
  kept behind" (principles, the goal's sentence: capital behind matters).

**Smallest change** (with a term). Let a leg's bound be **its fee from its clock to its end**, counted as every count
is (ticks of 864, at most 30,000, rounded as the count). `KpfBackedOpenLeg` adds it at entry (at most 30 x day);
`KpfResApplyMark`, which is shown the leg and gets `t0` in the note, moves the basis by the bound before less the
bound after; the six `KpfResApplyLeft*` take off the bound of the leg they see. It is sound: with ticks rounded down,
`count(c, t0) + count(t0, end) <= count(c, end)`, so a mark never takes off more than it frees; a part's bound is no
more than its share (days rounded down); a net's merged leg owes from its clock no more than the two did from theirs
and ends at the earlier end, so its bound is at most the two bounds. Same 20 scripts. After a mark at or past the end
the bound is nothing, so B is freed by side A's last mark; without marks (SC-6) B stays equal to what is owed.

#### SC-4 (medium): item 11's numbers, and what side B is told

Item 11's table (521-524) and its sentence (541-546) count the surplus as if B were not taken off at entry. Under
B.5's own item 2 it is (c):

| Surplus | Leg | Fee a day | B at entry | Callable after (no term, marks taking each fee) | As written |
|---|---|---|---|---|---|
| 30 KAS | 1,000 KAS at 1 bp | 0.1 KAS | 3 KAS | (30 - 3) / 0.1 = 270 days | 300 days |
| 30 KAS | 1,000 KAS at 10 bp | 1 KAS | 30 KAS | 0: the entry leaves the reserve at its requirement; the first fee paid makes it callable | 30 days |

With a term and no mark the fee never makes the reserve callable (what is owed stays within the B already taken
off); with marks and B held whole, the low is S - 2B (SC-3). **Change:** correct the table; say in the holder's
sentence "B KAS off your equity at entry; at a constant price nothing more by this fee" (with SC-3), or "S - B, less
every fee paid, lasts D days" (without it).

#### SC-5 (medium): principle 5, what is forced and what is chosen

The amended B.5 still runs two regimes:

| | Side A pays (as built) | Side B pays from its reserve (B.5) |
|---|---|---|
| Cap between payments | 10^6 ticks | 30,000 |
| Count rounded | up | down |
| End | none | at most 30 days, in 58..66 |
| Held | nothing | B in the reserve's basis |
| Paid | where the leg leaves or is called | the same, and at side A's marks |

Forced, at the level of a script:
1. **The bound in the payer's basis.** `KpfResAnswerWithdraw.sil`:251 and `KpfResAnswerCall.sil`:252 judge
   `has + sn - basis`; a claim on the reserve outside that number makes both read high. A claim *of* the reserve (side
   A paying) reads low, the safe side. This is the reserve switch (principle 3), keyed on where the payer keeps its
   margin, not on the direction.
2. **A net's day not above the two where a reserve pays.** `KpfBackedNet` spends no reserve (its one input, 260-262),
   so it cannot move the basis. Rounding the merged day down is sound in both directions, so one rule serves.

Not forced:
3. **The count's rounding.** B.2 (226-228) says the count is rounded down where a reserve pays "so that what a reserve
   can owe never passes what its basis holds". False: with the count of `KpfBackedAnswerRow.sil`:388, rounded up, at
   30,000 ticks `(day / 1000) x 30,000 + ((day % 1000) x 30,000 + 999) / 1000 = 30 x day` exactly, because 30,000 is a
   multiple of 1,000, and it is smaller below. Either rounding keeps the stock within B. (Rounded up, a leg's life
   total may pass B by a sompi a mark; the bound is on the stock.)
4. **The two caps** differ only because side A's fee has no end. With an end on every fee leg neither cap is reached.
5. **Payment at marks.** With an end, what is owed never passes the bound held for it and nothing is forfeited at the
   leaving, so payment where the leg leaves is sound for either payee.
6. **The end itself** exists because side B cannot end a fee it pays: no statement of B's closes a leg
   (`KpfStmtState.sil`:182-186 lets side B state kinds 9 and 15 alone). That is the A/B gap of the principles' list,
   not a property of the fee. Side A ends its own fee by leaving.

**Change.** In B.2 and item 12, say exactly this: what is forced (1, 2), what is chosen (3 to 5) and why the end
exists (6). One rounding of the count and one rounding of a net's day for both payers.

#### SC-6 (medium): principle 8, and what B.5 adds of "A in the position, B behind the reserve"

- **The fee mark is side A's alone.** Kind 13 is stated by side A only (`KpfStmtState.sil`:182-186). Items 4, 5 and
  13 add machinery to it (`KpfBackedAnswerMark`, `KpfResApplyMark`, `KpfResApplyMarkCalled`, and the mark's row in
  `KpfBackedAnswerRow`) so that a payee in the position collects before its leaving, while a payee behind a reserve
  never can. With a term the fee mark is not needed for soundness (SC-5, 5); dropped, both payees are paid where the
  leg leaves, the mark stays as built (the fee stays with the leg, as for a fee side A pays today:
  `KpfBackedAnswerRow.sil`:659-662 with the sign), SC-1 and unsettled point 3 go, and three scripts leave the list.
- **The term is written as a rule of "the reserve"** ("where the reserve pays they hold the end ... where the user pays
  they stay nothing", 526-532). Under principle 8 a side behind a reserve may later be either side; write it as a rule
  of the payer's switch, or put an end on every fee leg (SC-5's one regime).
- **Nothing in bytes makes "both sides behind reserves" harder.** The bound lives in the payer's reserve's basis, which
  generalizes to two reserves; the end is a field of the leg, not of a side; the sign is anchored on direction
  (B.10 row 6). The rules' words are the remaining weight (SC-11).

**Change.** Write every rule of B.5 by the payer's switch ("a payer behind a reserve", "a payer whose margin is in
the position"); state that the end compensates for side B's missing close; make the fee mark a later feature, needed
only if the founder declines the term (then with SC-1's fix).

#### SC-7 (low): the leftovers of rounding (unsettled point 5)

A day is `quoteAt(size, sc, fee) = floor(size x fee / sc)` (`KpfBackedAnswerRow.sil`:85-89). A part copies the fee a
unit (`KpfOfferTakePart.sil`:115, `KpfBidHitPart.sil`:139, `KpfBidMatchPart.sil`:120): `floor(a) + floor(b) >=
floor(a + b) - 1`, so a part leaves at most one sompi a day, 30 sompi of B. A net takes the greatest unit `fp` that
charges no more than the two (B.5 item 9); one sompi of `fp` moves the day by about `size / sc` sompi
(`KpfBackedNet.sil`:206-207), so a net leaves up to 30 sompi a unit of B in the basis (on 10^7 units, 3 KAS a net)
and side A, the payee, loses up to a sompi a unit a day. Both read low. **Change:** state this bound; point 5 is
settled.

#### SC-8 (low): the list of 20

Read whole: every script that reads a futures leg's 42..50, 50..58 or 58..66, or a reserve's 121..129. The fee is
computed in eleven scripts and no other (`KpfBackedOpenLeg`, `KpfBackedAnswerRow`, `KpfBackedNet`, the five bid fills,
`KpfResCallClose`, `KpfResCallCloseOneLeg`; a search for the tick of 864 and the fee's names); the basis is written by
`KpfBackedOpenLeg`, `KpfBackedOpenLegOption`, `KpfBackedExpireLeg`, the eight `KpfResApplyLeft*`, the two
`KpfResApplyMark*`, held at `KpfResOpen`:136, and read by `KpfResAnswerWithdraw`:251 and `KpfResAnswerCall`:252
alone; no script asks it back to nothing. 58..66 of a futures leg is free: written nothing at `KpfBackedOpenLeg`:214 and
`KpfBackedNet`:234, read only under an option's direction (`KpfBackedAnswerRow`:426, `KpfBackedCancelLeg`:154-157,
`KpfBackedExpireLeg`:318, `KpfBackedOpenLegOption`:277-286), and copied by every part. The list is complete.

- `KpfBidPlace` (118, `fmax >= 0`) need not change: a bid's most fee is a bound on what it pays, and a leg that pays
  the bidder meets any bound of 0 or more. A signed `fmax` (a bid that asks to be paid) is a feature. 19.
- The three mark scripts change only if fees are paid at marks (SC-6). 17 with a term and no fee mark.
- Item 4's readers of the leg's time for the young class leave out `KpfResApplyLeftManyCalled`:126,
  `KpfResApplyLeftManyOptionCalled`:168 and `KpfResApplyLeftOptionCalled`:151. Harmless: the time does not move.
- Item 2 says the six leaving scripts see the leg "as a chain of one"; the four `Many` ones see a chain of several
  (`KpfResApplyLeftMany.sil`:120, 144). They do see each leg whole.

#### SC-9 (low): "the earlier end" in a net

Item 9 nets a fee leg with a leg of no fee ("one of them none") and writes "the earlier end". A leg with no fee has
nothing in 58..66, so the earlier is nothing and the merged leg has no fee. **Change:** "the earlier of two ends; the
fee leg's end where the other has none". Also: an end already past, netted with a live leg, ends the live leg's fee;
side A signs the net (`KpfBackedNet.sil`:256), and its tool says so.

#### SC-10 (low): unsettled point 7, the payout limit

`KpfResAnswerWithdraw.sil`:248-251 and `KpfResAnswerCall.sil`:250-252 read `has + sn - basis`; neither subtracts
`owed` (75..84). Today an IOU is written only when the reserve has paid all it holds (`KpfResApplyMark.sil`:165-170),
so nothing is left to withdraw ahead of it. Under step 5's limit an IOU, of a gain or of a fee, is written while the
reserve holds coins, and side B could then withdraw ahead of it. For a fee, B covers the IOU until the leg leaves, not
after. Not B.5's to close; the fit is otherwise clean (the eight payers B.9 names are the same scripts). **Change:**
one line in point 7 naming this for step 5.

#### SC-11 (low): words and small claims

- B.5 writes "the user" and "the reserve's holder" as the two sides (items 6, 11, 13; B.7 #12 to #19; A.6 cell 4),
  which the principles' table retires. Write side A / side B, or "the payer in the position" / "the payer behind a
  reserve".
- B.7 #17: "a fee's part is at most the leg's B" holds of a real leg. A statement nobody disputes chooses the leg
  its note shows (`KpfResApplyLeft.sil`:120 and `KpfResApplyMark.sil`:115 check only the leg's hash against the note
  the statement wrote), so a lie is unbounded, as today. Say "as today".
- `forms.md` 15-31 shows of a reserve's moving part only its key, what it holds, its periods and its id; 75..84
  (owed), 84..93 (its time), 111..120 (the bond rate), 120..129 (the basis, and under B.5 its fee bound) and 129..138
  (the call time) are missing. Add them with the correction B.5 already plans for 248-250.

### The brief's points

**1. Claims about built code.** Hold, except SC-1 (`KpfBackedAnswerMark` is shown no leg) and the small omissions of
SC-8. The basis's writers and readers are as item 2 lists; bytes 58..66 are free; the six leaving scripts see each
futures leg whole; `KpfResApplyMark` already computes what is asked from the leg and the new entry (130-145) and can
take `t0` from the note; the call's young class reads the leg's time (34..42), which the mark does not move; every
reader of "before" computes `time - before` signed and only `KpfBackedNet`:224 refuses one below nothing.

**2. The reserve as the weak point.**
- *The new claim*: a fee owed by side B's reserve to side A, at most B on a leg at any time (B at most 30/1,600 of
  `MARGIN_MAX`; 15 % of the leg's notional at the cap), and with a term at most B over the leg's life (counts rounded
  down).
- *Who creates it*: only an entry both sides sign, `KpfBackedOpenLeg` (s1 by side A's key, 360-364; s2 by the key at
  `mv[34..66]`, 365-368, which line 150 holds equal to the reserve's owner key). Offers, bids, parts, hand-overs,
  merges and splits carry a leg that exists, its claim with it (parts no larger). A position that names another's
  reserve gets no fee leg without that reserve's owner signing.
- *How large in sum*: not bounded by the gate (SC-2); bounded by the call.
- *A lie nobody disputes*: takes no more than before. A leaving note's amount is paid as written, and a mark's
  amount is computed from a leg the statement chose: both are unbounded today (X15).
- *The seven unsettled points*: none is a blocker.
  1. The term: the founder's. With it, SC-3 and SC-6 apply; without it, the fee mark with SC-1's fix is needed and
     side A, as payee, loses what is past 30,000 ticks at its leaving.
  2. The regime: the five lines below.
  3. A position at its maintenance owed a fee: with SC-1's test the mark is refused where the position does not
     stand without the fee; the fee stays in the rows and is paid at the leaving; with a term nothing is lost. Payment
     into the position's coins is not needed.
  4. The gate: SC-2.
  5. Rounding: SC-7.
  6. The 20: SC-8.
  7. The payout limit: SC-10.

**3. One rule.** SC-5, and the five lines below.

**4. Principle 8.** SC-6: nothing in bytes; the fee mark and the wording deepen A/B.

**5. Numbers marked computed, recomputed.**

| Claim | Result |
|---|---|
| B at most 30/1,600 of `MARGIN_MAX` (item 2) | holds: a day at most `size/sc x e/200` with `size/sc` at most an eighth of `MARGIN_MAX/pm` and `e <= pm` |
| One mark each 2,600 DAA; 300 days in 10 marks in about 43 minutes (item 4) | holds: `2 (100 + 2 x 600)`; 26,000 DAA at 10 a second is 2,600 s |
| 60 days owed where 30 were (item 9) | holds (fold of equal days: clock 30 days back, 2 days a day) |
| `floor(a) + floor(b) <= floor(a + b)` (item 10) | holds |
| Item 11's table: 300 and 30 days | **wrong under B.5's own B**: 270 days and 0 (SC-4) |
| `t0 + 864 x 30,000` (item 11) | 25,920,000 DAA, 30 days at 864,000 a day: holds |
| Item 12: 3 / 150 KAS; 100 / 5,000 KAS; a note's least 0.2 KAS | hold |
| Item 12 (m): 21 scripts take `byte[420]`; 28 `KpfRes` scripts | hold; "23 test the second key as nothing": a search finds 24 files (one is a branch of `KpfBackedDeposit`), not material |
| Item 13: about 67 KAS of notional | holds: 0.2 / 0.003 |
| B.5's table: 3 KAS at 1 bp, 150 at 50 | holds |
| B.10 row 2: 0.3 %, 15 %; 10 %, five times the notional | hold |
| E.3 row 7: liquidatable in a day at the cap; 15 % of the notional | hold |
| Unsettled 5: "a few sompi" | **understated**: up to 30 sompi a part, 30 a unit a net (SC-7) |

### Verdict for B.5: build after these changes

Taking the term as recommended (B.10 row 2 decided first):
1. SC-1: replace "skips 268" by the shortfall below the band in 273's test, or drop the fee mark (change 5).
2. SC-2: restate B.7 #12 and item 7; unsettled point 4 into the design; side B's tool refuses an entry that leaves its
   equity, less every B, below its requirement.
3. SC-3: the bound is the fee from the clock to the end, moved at a mark, freed by a mark past the end.
4. SC-4: item 11's table and side B's sentence with B.
5. SC-5 and SC-6: say what is forced and what is chosen; one rounding; write the rules by the payer's switch; the fee
   mark as a later feature (17 scripts), or kept with change 1.
6. SC-7 to SC-11: bounds, list, net's end, the note for step 5, words.

None needs another reading of the whole part: changes 1 and 3 are local to three scripts already on the list; the rest
is text.

### Point 3, in five lines

1. Two regimes remain: where side A pays, 10^6 ticks, rounded up, no end, paid where the leg leaves; where side B pays
   from its reserve, 30,000 ticks, rounded down, an end of at most 30 days, B in its basis, paid also at A's marks.
2. Forced by a script are only the bound in the payer's basis (`KpfResAnswerWithdraw`:251 and `KpfResAnswerCall`:252
   judge `has + sn - basis`: the reserve switch, not the direction) and a net's day not above the two
   (`KpfBackedNet` spends no reserve); the end is forced only by side B's missing close (`KpfStmtState`:182-186), the
   A/B gap.
3. The count's rounding (rounded up it is still exactly `30 x day` at 30,000 ticks), the two caps and payment at marks
   are choices, remnants of 15.19's one direction.
4. One regime: every fee leg, either sign, carries an end at most 30 days on in 58..66; every count runs from the clock
   to the earlier of its time and the end, rounded down, as does a net's day; paid where the leg leaves or is called,
   for either payee; where the payer is behind a reserve, its fee from the clock to the end sits in that reserve's
   basis.
5. It costs 17 of the 75 (the 20 without the three mark scripts), no byte, at most 3 / 150 KAS held on 1,000 KAS at
   1 / 50 bp and never counted twice, and a fee paid to side B also ends within 30 days. It is sound: what a leg owes
   never passes its fee to the end, which is in the payer's basis; and SC-1 and unsettled point 3 go.

### Verified only by reading (nothing compiled, run or measured)

- **The paper.** `docs/PRINCIPLES.md` whole; `docs/DESIGN-SWITCHES.md` lines 1-1023 and 1487-1892; `docs/spec/forms.md`
  whole. All at `4e58483`.
- **Scripts read whole.** `KpfBackedOpenLeg`, `KpfBackedAnswerMark`, `KpfResApplyMark`, `KpfResApplyMarkCalled`,
  `KpfResApplyLeft`, `KpfBackedNet`, `KpfResCallVoidOpenLeg`.
- **Scripts read at the lines cited.** `KpfBackedAnswerRow` (1-727), `KpfResCallClose` (1-440), `KpfResAnswerWithdraw`
  (150-276), `KpfResAnswerCall` (225-259), `KpfResOpen` (95-166), `KpfBackedAnswerSplit` (1-40, 200-299),
  `KpfBackedCancelLeg` (120-179), `KpfBidHit` (95-214), `KpfBackedExpireLeg` (header), `KpfStmtState` (150-312, by
  search).
- **Searched across the 96 `.sil` files.** Every slice and `iAt` of a leg's 34..66; every slice of 121..129 (35 files,
  each placed as a reserve's basis or a position's count of legs); the tick of 864 and the fee's names; `fmax` and
  `upto`; `byte[420]`; the second key tested as nothing; the four `Many` leaving scripts' legs and basis lines.
- **Recomputed.** Every number in the table above; SC-1's set-off; SC-3's 2B; SC-4's 270 and 0; SC-5's count at
  30,000 ticks; SC-7's bounds.
- **Reasoned, not run.** SC-1's path through `KpfBackedAnswerRow` and `KpfBackedAnswerMark`; SC-3's monotonicity and
  the net's bound; that the leaving scripts subtract no B that was not added (only an entry creates a fee leg, parts
  and nets only shrink a day, the sign and the direction never change but by a lie).

## As built, Part B (both margins in the position) (3 and 4 December 2026; read by no reviewer)

The bilateral half of Part B: B.9's pieces 0 to 3 and, of its piece 6, the merge's twin. Built on `4e58483` in a
worktree's branch, one commit a step, the suite green at each. Nothing of B.5 (a fee the reserve's holder pays) is built:
it is under review. No node was touched; nothing here ran on testnet-10. (m) measured at the engine or by the compiler,
with where; (c) computed.

### What was built, and where

**Piece 0, the words** (`entrance.rs`, `lib.rs`, `reserve_cmds.rs`, `GLOSSARY.md`). Every refusal of a direction that is
not built has one shape: "REFUSED: WHAT is not built (docs/DESIGN-SWITCHES.md, WHERE)", then what to do instead. Today:
a holding fee the reserve's holder pays (B.5: a negative `--fee-bps` on a reserve-backed command), and a net of a
bilateral position with a holding fee (B.9). No sentence says that a user is not paid as a rule; the reserve-backed cell with a fee
says "a fee paid to you is not built on this form yet". The glossary's holding fee is B.1's; its reserve's holder runs
no more "for a spread and a holding fee"; `reserve_cmds.rs` names the reserve's holder where it named a party by a role.

**Piece 1, the model** (`crates/kpf-protocol/src/bilateral.rs`, its section "the holding fee").
- A leg carries a fee or none: `Bilateral.fees`, one a leg or empty; `HoldingFee { fee, from }`. Its 129 bytes
  (`fee_leg_bytes`) fold into the first chain (a preimage of 161); a position's file keeps them, told from a leg of 111
  by the push of 8 that follows.
- `FeeTerms`: the 201 bytes and `k` at 201..210 (1 to 5,000 in size); `unit_at`, the split product, rounded down, never
  0. `bilateral_match_fee`: the eighth, the unit's fee signed by `k`, `from` the later landing, the count
  `1 + 1000 (2 + m)`.
- The fee at a time (`HoldingFee::paid_to`): a day's fee times whole ticks of 864 DAA over 1,000, rounded up, 10^6
  ticks at the most, 0 where `t0` is not after `from`; `from'` moved by the ticks. `fee_row_after` and `fee_row_judged`
  (the row's twin's rule); `trace_at`, `took_at`, `take_max_at`, `wrong_point_at`, `short_of_maintenance_at` take the
  statement's time; the forms without it are of a position with no fee leg (a debug assertion holds them to it).
- The flag: `marked()` is the count over 1,000 odd, `flagged()` 2 or 3. The check holds a fee leg to the flag and the
  flag to a fee leg, a fee leg to `fee_leg_ok`, and the sums of a trace with the most fee within 64 bits (`fee_sums_ok`).
  The models of `KpfBiMerge` and `KpfBiNet` refuse a flagged position; `merge_fee` and `merge_fee_refusal` are the
  merge's twin's.

**Piece 2, the twins** (`contracts/`; pinned under `contracts/artifacts/bilateral/`; builders `bilateral_match_fee`,
`bilateral_answer_row_fee`, `bilateral_merge_fee` in `bilateral_build.rs`; `bilateral_answer_price` takes the price's twin
for a fee leg).

| Script | Bytes (m) | Its twin (m) | The paper's estimate | Arguments | Stack at its deepest run, of 244 (m) | A transaction (m) |
|---|---|---|---|---|---|---|
| `KpfOrderMatchHoldingFee` | 3,220 | 3,061 | about 3,200 | 25 | 119 | a match: 4,804 bytes, storage mass 12,678 |
| `KpfBiAnswerRowHoldingFee` | 2,894 | 2,694 | 2,600 to 2,900 | 20 | 152 | a row answered: 4,386 bytes |
| `KpfBiAnswerPriceHoldingFee` | 1,600 | 1,599 | about 1,600 | 22 | 111 | a price answered: 8,009 bytes |
| `KpfBiMergeHoldingFee` | 2,599 | 2,445 | about 2,650 (its stack about 180) | 13 | 181 | a merge of two fee positions: 4,563 bytes, storage mass 4,061 |

(m: `bilateral_fee.rs`, `fee_library_of_93` and the tests that print "the most stack of these runs".) No built script's
bytes changed: the pinned artifacts of the 75 and of the fourteen are byte for byte as at `4e58483` (`git diff` lists
none of their files); the bilateral manifest and `SHA256SUMS` gain the four.

**Piece 3, the library and the commands.**
- The library of both is 93 (`bilateral_lib_names`): 9 KAS a copy by the tool's rule; its genesis at 9 KAS is within a
  block's storage mass, at 8 too, at 7 refused (m: `fee_library_of_93`; 92 scripts made 413,343 of 500,000 at 9 KAS).
  `bilateral_lib_check` reads a library of 89 or of 92 written before (no twin of a fee, or the three without the
  merge's), and refuses one with some of the three and not the rest.
- `order place --fee-bps N` (a fee book; a book the market file does not name refused unless `--force`; B.2's sentence
  before it signs), `order match` (the twin; the clock read from the orders' landings), `buy` and `sell --fee-bps N`,
  `book`, `show`, `position withdraw | close | liquidate`, `statement dispute | answer | apply`, `offer take`,
  `position merge` (the merge's twin, both keys), `leg net` and the jobs (refused or passed by: not built).
- The watch's loop (`bwatch.rs`) judges fee rows at the statement's time and answers them by the twin; the
  Indexer (`bsync.rs`) rebuilds a match of a fee book with its clock (SW-15, B.6): each order's landing the DAA score of
  the chain block that accepted the transaction that wrote it, as the chain follower walks it (`follow.rs`), else its
  file's; an order older than the chain read is searched for, a day on from the other's.

**Piece 6 in part, the merge's twin** (`KpfBiMergeHoldingFee`): as B.4 and B.10 row 5 recommend, keyed off the flag
(SB-8), both keys signing always.

### Departures from the paper, and why

1. **The row's twin is written compactly.** Written as its twin is, with one `if (...) { ok = 0; }` a condition, it was
   4,118 bytes (m); each such statement costs about 70 bytes in SilverScript. The conditions are joined by `||` within
   each paragraph: 2,894 bytes, and 152 places of stack where the long form asked 134 (m). The verdict is the same:
   480 random rows and the out-of-bounds rows answered alike at the engine.
2. **The leg's bounds in the row's twin** (B.9 item 5) also hold the scale to 1 to 10^9 and the limit and the size above
   zero, so that no division of the eighth fails: a leg out of them makes its row wrong. No script writes such a leg.
3. **A fee leg's whole term is within 6/8 of `MARGIN_MAX` and 5.25 times the leg's limit** (c: `fee_at_a_time_random`), not
   6/8 alone as B.3 says: the eighth bounds whole units, and a leg's part of a unit adds up to its limit a day. For a
   limit far below `MARGIN_MAX` (every market of the tool: 10^14 at the most) it is B.3's bound. One fee leg's row stays
   within 64 bits at any limit (c: at most 6 `MARGIN_MAX` with A's margin 7); the tool states on no position whose sums
   with the most fee pass 64 bits (`fee_sums_ok`), and several fee legs come only by the merge's twin, both keys signing.
4. **A library of 89 or 92 written before is still read** (B.9 says every pin of 89 moves): an object stays under the
   library it was made in, so the tool refuses no library the founder's testnet runs hold; a fee book is refused where
   the library has no twin of it (the node finds no copy).
5. **The market's fee books** (B.2): the market file's body, which its id hashes, is not changed: a key `fee_book_bps`
   beside it says the level (1 bp where it says none), and the books are none and that level each way.
6. **`--fee-bps` on `buy` and `sell`** is of the entry's notional as the match will write it: a fee book's `k` is a
   number of the book, so a line's fee for the taker is `k` (a long) or `-k` (a short), compared with 100 N. An offered
   side of a fee position is compared by its leg's fee over its entry.
7. **A dry run of `order match`** of a fee book with no node takes an order whose file says no landing to land at
   `--daa`, and says so; with a node the landings are read, as the script reads them.
8. **The merge's twin asks both keys always, and so no wait** of two max delays and no parity of the sides' times
   (B.10 row 5, recommended). The second position is shown with a mask of its legs of 129 bytes (13 arguments, as B.4).
   The count written is `n1 + n2 + 1000 (m + 2)`; a position with no flag on either side is refused (SW-1).
9. **The flag and a fee leg are held to each other** in the model's check (B.3: "a flag only with a 129-byte leg"). A
   net's twin that cancels the last fee leg would leave the flag on a position with no fee leg; the check is to be
   loosened with it.

### The test counts

One build, `cargo test --workspace` (m): 1,223 passed at `4e58483`; after the words, 1,223; after the model, 1,235 (12 in
`bilateral_fee_model.rs`); after the three twins, 1,241 (6 in `bilateral_fee.rs`; `two_forms_apart` rerun alone after its
count of the scripts that take 183 bytes by type was moved); after the commands, 1,243 (2 in `fee_cli.rs`); after the
merge's twin, 1,245 (`fee_merge_twin`, `fee_merge_model`). Brought onto the main line at `05fd727` (1,241 there:
1,223 and its own 18), with the terms' resolution trying the market's fee books and a fee match's clock read from the
chain follower's walk: 1,264 (1,223, its 18, these 22, and `a_fee_book_the_indexer_read_its_orders_and_its_match_at_its_clock`
in `indexer_cli.rs`). Then B.5's branch merged at `cae0b94` (1,257 there on `05fd727`: its 16 beyond the 1,241): 1,280
(1,241, its 16, these 23). None failed. `cargo run -p kpf-artifacts -- check`
passes; `tools/check-sil-comments.py` is clean over the 96 scripts; `tools/check-words.py` is clean over its living set
and this section.

### What is left, and why

- **`KpfBiNetHoldingFee` is not built**, and the tool says so (`leg net` and the net job: "REFUSED: a net of a position
  with a holding fee is not built"). It was not written in this run: the four rules of B.4's table (the fold of one
  payer, two payers paid to `T`, the set-off of equal units by the clocks, unequal units paid to `T`) on top of
  `KpfBiNet`'s 3,843 bytes and 148 places, with legs of two lengths shown by a mask, `T` read from an input and held at or
  after both clocks, and one side's signature by the rule. Two points the paper leaves to decide first: the merged
  unit of two payers (the signed sum of two days is not a unit times the summed size: rounded against the payer on
  balance, as the fold), and the flag where a net cancels the last fee leg (item 9). Its stack is the risk: the merge's
  twin, with one loop of two lengths, asks 181 places where `KpfBiMerge` asks 172.
- One review at the engine of the four twins (B.9 piece 4), and testnet-10 on a library of 93 (piece 5).
- B.5 and pieces 7 and 8: the reserve-backed half, after it is read once more.
- `KpfTFill2`, one book (B.2 (c)), and a part of an offered side of a fee position: as Part D says.

### What only a node can show

- A match by the twin landing (m: 4,804 bytes, storage mass 12,678), and that each order's `OpTxInputDaaScore` is the
  landing the tool read from the chain or the node, so that the tool's `from` is the script's (B.6, 1 and 2).
- The wait between an order's landing and its match: the fee its payer pays for time before the position stood.
- A withdrawal that pays a fee, a close and a liquidation by the fee, and a dispute of a fee row and of its price
  answered by the twins under a live committee; the loop's judgment of fee rows with `from` found without a search.
- That `KpfBiMerge` and `KpfBiNet` refuse a fee position at the node as at the engine, and a merge by the twin.

### What argues against it

- Nobody has reviewed the four twins. Each is a copy of a reviewed script with its additions: a correction to one of
  the pair is to be made to both (B.4's rule against drift), and nothing enforces that.
- The row's twin was rewritten compactly after its first form passed the tests: the conditions joined by `||` are
  evaluated whole (no short cut), so every division is under `ok == 1`; a reviewer should read that once more.
- The fee is counted in A's gain only: what a payer owes is bounded by the other side's margin like any gain, and a
  fee unpaid more than 1,000 days is forgiven at a close or a liquidation (B.3).
- The three books of a market split its depth; the fee books may be thin (B.11, 6).
- The Indexer's search for a clock (a day of DAA, one hash a try) is left for an order older than the chain read: it
  finds no clock where that order landed more than a day after the other, and where neither landing is known it
  searches nothing; it then writes no file of the position and says why.
- A library of 93 costs 9 KAS a copy, 846 KAS with no fee pool (c: 94 outputs).

## As built, B.5 (one side behind a reserve) (4 December 2026; read by no reviewer)

Built from `4b9fa31` in four commits besides this section: B.5 written again (step 0), the model before any script
(step 1), the 17 scripts with the live model (step 2), the tool (step 3). Nothing was run on a node. Words as B.5's:
side A is the side whose margin is in the position, side B the side behind the reserve.

### What was built, and where

- **The model**, `crates/kpf-protocol/src/holding.rs`: a leg's signed fee and its end, the count, side A's signed
  count, the bound, an entry's fee, what a leg adds to its reserve's basis, the gate's bound, a bid's signed most and
  a net. `backed.rs`'s fee functions are its (`fee_at` is side A's signed count; `fee_count`, `fee_bound`, `fee_end`,
  `fee_of_a`, `fee_paid_by_b`, `fee_entry_ok`, `leg_entered_until` are new). `reserve.rs` books a futures leg as its
  entry and its bound, so an entry adds the bound and every leaving takes it off, and adds the bound to the row's gate.
  `thin_build::open_leg_state_until` and `Position::c_enter_until` take the fee's end. A leg is in the books, for
  `KpfResVoidLeft`, by its head and its units alone, as that script reads it.
- **The 17 scripts**, each as B.5's table says. Sizes and stacks below.
- **The tool** (`crates/kpf-cli`): `leg open --fee-bps N | --fee-a-unit KAS` of either sign as side A pays it (the
  leg's number its negative where side A is short), with `--fee-until DAA | --fee-days N` (30 days where none is said)
  and `--reserve-prices P1,P2,P3,P4`; what each side is told before it signs, in both directions (B.5, item 11); the
  entry refused where side B pays and its reserve's equity, less every bound, would be below its requirement (at
  `--reserve-prices`, or at the entry for the leg's market where the reserve has no other market); `buy` / `sell
  --reserve --fee-bps N` of either sign (below 0, the least the taker is paid); `bid place --fee-bps N` of either sign;
  `book` says of an offered leg who pays whom a day and until when, and of a bid what fee it takes; `show` says a leg's
  fee by who pays it, from when until when; an offer's worth counts a fee owed to the position; the reserve-backed
  loop (`executor run`) says a leg whose fee has ended, and a reserve its fees make callable at the round's price. The
  refusal of a fee below nothing is gone, and its words with it.
- **Tests**: `tests/holding_model.rs` (6: the model alone, step 1); `tests/holding_engine.rs` (7: an entry of each sign
  and end, the bound in the basis, refused by hand; the gate; a net of each sign, two payers and two ends refused; the
  basis over random sequences of entries and leavings at the engine; a reserve made callable by its own fees, called,
  its call answered, its positions closed and paid their fee, the notes applied by the `Called` scripts; a bid that asks
  to be paid; a leg with no fee written as before); `tests/fee_model.rs` rewritten on the live model (9); rows of both
  signs (`auditT13_rows.rs`), the `ManyOption` leavings (`auditT18_option_entry.rs`), 15.19's bid, call and entry with an
  end (`auditT21_book.rs`, `auditT3_legtime.rs`, `thin_withdraw.rs`); the command line (`switches_cli.rs`,
  `clearing_cli.rs`). Every transaction of `holding_engine.rs` and `auditT21_book.rs`, the row answers of
  `auditT13_rows.rs` and the `ManyOption` leavings measure their stack (`tests/stack/mod.rs`).

### Sizes and stacks of the 17 (m: `kpf-artifacts size`, the engine's log)

| Script | Bytes before | After | More | Stack at its deepest run measured, of 244 |
|---|---|---|---|---|
| `KpfBackedOpenLeg` | 3,152 | 3,342 | 190 | 239 (an entry of each sign and of none) |
| `KpfBackedAnswerRow` | 8,061 | 8,139 | 78 | 186 (a mark's row; 174 the others) |
| `KpfResCallClose` | 7,413 | 7,665 | 252 | 93 |
| `KpfResCallCloseOneLeg` | 3,003 | 3,045 | 42 | 93 |
| `KpfBackedNet` | 2,190 | 2,344 | 154 | 84 |
| `KpfBidPlace` | 757 | 767 | 10 | 58 |
| `KpfBidHit` | 1,752 | 1,839 | 87 | 130 |
| `KpfBidHitOffered` | 2,093 | 2,181 | 88 | 164 |
| `KpfBidHitPart` | 1,992 | 2,065 | 73 | 161 |
| `KpfBidMatch` | 2,027 | 2,115 | 88 | 159 |
| `KpfBidMatchPart` | 2,363 | 2,440 | 77 | 189 |
| `KpfResApplyLeft` | 1,740 | 1,892 | 152 | 87 |
| `KpfResApplyLeftCalled` | 2,033 | 2,185 | 152 | 109 |
| `KpfResApplyLeftMany` | 4,511 | 5,369 | 858 | 77 |
| `KpfResApplyLeftManyCalled` | 5,218 | 6,076 | 858 | 99 |
| `KpfResApplyLeftManyOption` | 11,922 | 12,780 | 858 | 87 |
| `KpfResApplyLeftManyOptionCalled` | 12,629 | 13,487 | 858 | 91 |

4,875 bytes more in all, where B.5's second writing estimated about 2,000: the four `Many` scripts unroll their loop
of six legs, and carry the bound's few lines six times. The stack is the most the transaction's inputs held, the
script's copy among them. `KpfBackedOpenLeg` was first written with three new locals to its end and held 244 at an
entry, the engine's very limit: its fee's checks and its bound went into one block, one local more to its end, 239.

### What a fee of nothing costs

A leg with no fee says what it said (its 34..66: its time and three nothings) and adds nothing to a basis; no state,
argument or value changes. `b5_a_leg_with_no_fee_is_written_as_it_was_before` digests the objects, the statements and
the values but the change of an entry, a leaving stated and its note applied, a net, a call close and a bid's fill, and
they are the digests taken at step 1's commit, before any script changed. What changes is each changed script's own
bytes in the transaction that spends its copy, and its fee at the least rate (200 sompi a byte, m):

| Transaction of a leg with no fee | Bytes before | After | More |
|---|---|---|---|
| An entry (`KpfBackedOpenLeg`) | 5,946 | 6,136 | 190 |
| A leaving stated (`KpfStmtState`, unchanged) | 3,941 | 3,941 | 0 |
| Its note applied (`KpfResApplyLeft`) | 3,829 | 3,981 | 152 |
| A net (`KpfBackedNet`) | 3,560 | 3,714 | 154 |
| A call close (`KpfResCallClose`) | 9,269 | 9,521 | 252 |
| A bid's fill (`KpfBidHit`) | 3,468 | 3,555 | 87 |

The library: every library made before this has other scripts, 17 of its 75. An object stays under the library it
was made in, so a reserve, a position or a bid of an earlier library goes on with the scripts of 15.19 and never
meets these; a library of these scripts is a genesis of its own.

### Departures, and why

1. **Two fees of two ends are not netted** (B.5, item 8, amended at step 1). The third reading chose "the earlier of
   the two ends". The model showed what that does: netted at the earlier end, a side A that pays ends alone, at that
   end, the later fee it agreed to pay side B, who signs no net; and a side A that is paid leaves the later leg's
   bound beyond that end in side B's basis for good (up to a leg's whole bound, held for nothing). Two fees net where
   their ends are one (`--fee-until` lets two entries agree one); a fee leg with a leg of no fee nets to the fee leg's
   end. What then stays in a basis is the rounding alone: at most 0.14 KAS on 8,000 random pairs (m).
2. **The net's clock is counted back from the end**, `K = floor(1000 S / cs)` ticks before it, where 15.19 counted
   forward from the later clock. 15.19's fold, rounded either way, can leave the merged leg owing a sompi more at its
   end than the two (two roundings where there was one), and the basis would then read high by it: the count from the
   end holds the merged bound to what the two owe there in integers.
3. **A net's day rounded down for both payers**, as decided (SC-5): where side A pays, side B, which does not sign a
   net, is paid up to a sompi a unit a day and a tick's fee less to the end, where 15.19 rounded it against side A.
4. **`KpfBidPlace` changes** (17, not 16): a bid's most fee is signed, so that `bid place --fee-bps` below zero, a bid
   that asks to be paid, is built. The third reading counted 17 with it, and its finding SC-8 said it need not change:
   it need not for soundness; it does for the tool's either sign.
5. **The cap of 10^6 ticks stays** in every count, as an overflow bound alone. No leg a script writes reaches it (an
   entry's end is 30,000 ticks on at the most; a net's `K` is at most twice the longer count where a unit charges
   nearly two units' fee), and a lie that writes a leg whose count would overflow fails the script and the model alike.
6. **The gate keeps the bound** (`gneed + B`), as B.5's second writing had it: it bounds this leg as it bounds this row.
   The tool's refusal is what the third reading added, and it reads the reserve as its file stands.
7. **The tool's default bid** (no `--fee-bps`) has a most of nothing and counts a fee to DAA 0, that is not at all: it
   takes a leg that pays its bidder, and pays its seller nothing for the fee owed to the position. Its seller signs a
   hit, or asks its price in an offer, and sees what it is paid; `--fee-days` or `--fee-upto` counts the fee.
8. **Tests that booked a leg said before its entry** (its committee in its 32 bytes, where a standing leg now says a
   fee and an end) book the leg with those sixteen bytes nothing (`auditT7`, `auditT9`, `auditT17`, `auditT23`). They
   tested what an entry does to the books; a script never books such a leg.

### Two fees of two ends, in numbers (departure 1)

Both cases: one market, side A long in both legs, the price 10 KAS a unit, a fee of 10 basis points a day, each
leg's end 30 days after its entry (the tool's default). Leg 2 is small and old, leg 1 large and young:

| | Units | Notional | Fee a day | Entered | Its end | Its count at its end (its bound where side B pays) |
|---|---|---|---|---|---|---|
| Leg 2 | 1 | 10 KAS | 0.01 KAS | day 0 | day 30 | 0.30 KAS |
| Leg 1 | 100 | 1,000 KAS | 1 KAS | day 20 | day 50 | 30 KAS |

Side A nets the two on day 21, alone, as `KpfBackedNet` lets it (side B signs no net). Netted at the earlier end, the
merged leg's end is day 30, and it owes there what the two owe there: leg 2's 0.30 and leg 1's 10 (days 20 to 30),
10.30 KAS (c).

1. **Side A pays** (the fee above nothing on its long): unnetted, side A owes side B 0.30 + 30 = 30.30 KAS by day 50.
   Netted, 10.30 KAS: side B, which signed leg 1's entry for 30 days of 1 KAS, is paid 20 KAS less, and signed
   nothing that ended it. Side A needs no more than an old leg of any size with an earlier end; the loss is leg 1's
   fee from the earlier end to its own, at most its whole fee (30 days at 50 bps: 15 % of its notional).
2. **Side B pays** (the fee below nothing on side A's long): side B's basis holds leg 1's bound, 30 KAS, and leg 2's,
   0.30, from their entries. Netted, the merged leg's bound is at most 10.30 KAS, and its leaving takes off no more:
   20 KAS stay in the basis for good (c: 30.30 - 10.30). Side B's equity then reads 20 KAS low for as long as the
   reserve lives: it withdraws 20 KAS less, and is callable 20 KAS sooner, for a fee nobody owes. Side A gives up the
   same 20 KAS of fee it was owed: a cost to it, one for one, but the reserve's loss of use is without end, and no
   script frees a basis but by a leg that leaves.

With one end the merged leg owes there what the two owe there (`S`), which are their two bounds; nothing is ended
and nothing stays but the rounding (0.14 KAS at the most on 8,000 random pairs, m). The cost of the choice: two fee
legs net only where their entries agreed one end (`--fee-until`).

### The bound after the end

Past the leg's end the bound in the basis is exactly what the leg owes: the count stops at the end, so what is owed
then is `F(end) = B`, and it is owed until the leg leaves (or is called), where it is paid. Held past the end, it is
not capital locked for nothing; it is a debt of the reserve, unpaid. Let go at the end with nothing paid, the reserve's
equity would read high by that debt, which is what the bound is there to prevent (B.5, item 5).

Could anyone's transaction let it go at the end, sound? Only by paying it then: a transaction, sendable by anyone
after the end, that spends the reserve and the position, pays `F(end)` from the reserve into the position's coins (or
to its key by a note), writes the leg with no fee (so that its leaving takes off no bound) and takes `B` off the
basis. Not built, for four reasons:
- it is a script beyond the 17, and it changes a leg in place, which no script does but a mark and a net, each
  side A's own;
- paid into the position's coins, it raises the margin of a position nobody stated on, beside its statements'
  cooldowns; paid to side A's key, it is the fee mark that SC-1 found unsound for a position below its maintenance;
- under the payout limit (step 5, not built) a fee paid is a payout, whose rules are not written;
- the reason side B waits is that side B states no close (the A/B gap of the principles' list): side B's own close,
  when it is built, ends the wait for this fee and for every other claim at once.

What side B loses meanwhile is the use of what it owes, not the amount: at 1 KAS a day for 30 days, 30 KAS held from
the entry until side A leaves, of which nothing more is ever owed after the end.

### What is left

- The mark that asks the fee alone: not built (SC-1, SC-6). A fee is paid where its leg leaves or is called.
- Two fees of two ends netted: not built (departure 1).
- The payout limit (step 5): an IOU of a gain or of a fee, written while the reserve holds coins, is outside the
  equity a withdrawal is judged by (SC-10).
- Both sides behind reserves (the principles' gap list): the bound is in the payer's reserve's basis, a rule of the
  payer's switch, and needs no new byte for it; the scripts still fix side A in the position and side B behind the
  reserve.
- `show` of a reserve says no fee: a reserve's state holds the sum of the bounds in its basis, not the legs; the loop
  says what each position's legs owe, and a reserve's call where its fees make it callable.
- The tool's side-B refusal reads the reserve as its file stands: two entries signed against the same reserve state
  each see only their own bound. A call is what bounds their sum (SC-2).
- `docs/PRINCIPLES.md`'s list of gaps says a holding fee is built only as "the side in the position pays the side
  behind the reserve": no longer so of this form, and still so of the bilateral form. The page is the founder's; it is
  not changed here.
- The loop's two notes (a fee past its end, a reserve its fees make callable) are tested by no command-line test.

### What only a node can show

- Each changed script's transaction landing, and its mass and fee: an entry of each sign, a leaving and its note, a
  call close and its note under a call, a net, a bid placed below nothing and filled.
- A reserve made callable by its fees called by the loop's operator, and the call answered under a live committee.
- The tool's told words and its side-B refusal, with a reserve as a node lists it, and `--fee-days` against the
  chain's DAA (ten a second: 30 days are 25,920,000).
- `executor run` saying a leg past its end and a callable reserve on a chain that moves.

### What argues against it

- Nets of fee legs entered at different times are refused unless their ends were agreed one at entry: the net, which
  keeps a position under six legs, works for fees only where the users planned it.
- A fee paid to side A ends within 30 days, and the two sign a new entry to go on: a leg to collect for longer is
  several legs over time, and six legs at most in a position.
- What a reserve's side B pays is held in its basis whole from the entry until the leg leaves, past the end as well
  (the fee is owed then, not paid): side B cannot make side A leave ("The bound after the end", above).
- `KpfBackedOpenLeg` stands 5 items below the engine's stack limit.
- Every changed script is heavier for a leg with no fee: from 87 to 252 bytes a transaction, 0.0002 to 0.0005 KAS at
  the least rate (c).
- Built and tested by its builder alone: no reviewer has read the scripts, the model or the tool.

### The test counts

`CARGO_BUILD_JOBS=2 cargo test --workspace --jobs 2 --no-fail-fast`, the whole suite at each step, none failed:

| Step | Commit | Passed |
|---|---|---|
| 0, B.5 written again (the code of `4b9fa31`) | `0f69045` | 1,223 |
| 1, the model | `d8bde04` | 1,229: `holding_model.rs`, 6 |
| 2, the 17 scripts | `796ee2d` | 1,239: `holding_engine.rs` 7, `auditT18` 1, `fee_model.rs` 6 to 9, and 15.19's net test of `auditT21` gone (its rule is not the rule) |
| 3, the tool | `e281aff` | 1,239 |
| 4, this section | `412483a` | 1,239 (no code) |
| the main line at `05fd727` merged | `230ab0d` | 1,257: the main line's 1,241 and B.5's 16. One test of the main line's that counts a node's calls (`an_idle_hour_of_the_loop_listening_is_180_slow_rounds`) asked one call more once, under the load of the whole suite, and passed alone three times and with its binary twice; nothing of B.5 is in its path |

`cargo run -p kpf-artifacts -- check`: the pinned artifacts match a fresh compile. `python tools/check-sil-comments.py`:
92 files, no error. `python tools/check-words.py`: none of the words in what this work wrote (the living set keeps
seven lines it had).

## Read at the engine (review T38a; 4 December 2026; one reviewer; the holding fee with both margins in the position; `auditT38_bifee.rs` of nine tests, `auditT38_cli.rs` of two)

No finding is critical or high: over random sequences a fee takes and gives what the model says, no built script
misreads a leg with a fee or the count's flag, and the watch disputes a statement that leaves the fee out. To correct:
a merge by the fee's twin is not rebuilt by the watch's walk and the Indexer (T38a-1), and the tool merges two
positions with a fee only where one run holds both keys (T38a-2); four low findings.

Read and run at `da0a42f` (main checkout; Windows). Scope: `git diff 4e58483 42bc072` and what `b530135` and `da0a42f`
added in the same area: the four twins (`KpfOrderMatchHoldingFee`, `KpfBiAnswerRowHoldingFee`,
`KpfBiAnswerPriceHoldingFee`, `KpfBiMergeHoldingFee`), the model (`bilateral.rs`, its section "the holding fee"), the
builders, the tool (`bilateral_cmds.rs`, `entrance.rs`, `bwatch.rs`, `bsync.rs`) and the paper (DESIGN-SWITCHES.md Part
B and "As built, Part B"). No node was used. No script, source or existing test was changed; nothing was committed.

Tests added (registered as the other audit tests are):
- `crates/kpf-protocol/tests/auditT38_bifee.rs` (9 tests, engine and model)
- `crates/kpf-cli/tests/auditT38_cli.rs` (2 tests, the command line and the Indexer in process against a scripted node)

Suite: `CARGO_BUILD_JOBS=2 cargo test --workspace --jobs 2` at `da0a42f` with these two files: 1,291 passed, 0 failed (1,280 before, and these 11).

Words: side A and side B; "the payer" and "the payee" name the side that pays or is paid a leg's fee, never a kind of
party.

### Findings

| | Severity | One line |
|---|---|---|
| T38a-1 | medium | The watch's walk and the Indexer cannot rebuild a merge by `KpfBiMergeHoldingFee`: the merged fee position is "NOT rebuilt", so a delegate that learns from the Indexer never watches it |
| T38a-2 | medium | `position merge` of a fee position takes both secret keys in one run and refuses `--partial`: two participants who each hold one key cannot merge fee positions with the tool |
| T38a-3 | low | The row's twin bounds a fee leg but not its entry nor its limit's top (`<= MARGIN_MAX`): such a leg (a lie nobody disputed) makes its row unanswerable by either verdict, not wrong |
| T38a-4 | low | The taker of an offered side and the newcomer of a hand-over are shown fee-blind numbers: equity (`due_at`), the effective entry `buy` ranks by, one leg's fee only, no fee at all on a hand-over, and no fee counted without `--daa` or a node |
| T38a-5 | low | `order place` tells a short payer its fee "at your limit", which is the least it pays: the match's sender may price the match up to the long's limit, and the fee a unit is of the match's price |
| T38a-6 | low | `show` says "(the short pays where the fee is above zero)" of every leg whose fee is below zero |

No finding is critical or high. Money (brief point 1) holds at the engine in every case tried: below.

#### T38a-1 (medium): a merge by the fee twin is not rebuilt by the watch's walk nor by the Indexer

**What happens.** The chain's readers rebuild what a transaction made from the arguments its copy showed:
`bwatch::candidates` (`crates/kpf-cli/src/bwatch.rs:1673`), called by the watch's walk (`made_of`, 1639; the round at
2085) and by the Indexer (`crates/kpf-cli/src/bsync.rs:418`). For a position it has a branch for `"KpfBiMerge"`
(bwatch.rs:1709) and none for `"KpfBiMergeHoldingFee"`: the spender falls to `_ => {}` (1757), no candidate is made,
and the merged output is unread.

**Shown** (`auditT38_cli.rs`, `t38a_1_and_2_a_fee_merge_is_not_rebuilt_by_the_indexer_and_has_no_partial_for_the_other_key`):
two positions of A and B, each of two orders matched, merged by both keys at the command line, read by `registry sync`
from one chain. Of no fee (`KpfOrderMatch`, `KpfBiMerge`): the folder holds 1 position, the very one the tool wrote, and
the two merged in `spent/`. Of the fee book where the short pays 1 bp a day (`KpfOrderMatchHoldingFee`,
`KpfBiMergeHoldingFee`): both fee positions are rebuilt from their matches and put in `spent/` by the merge, and the
Indexer says `KpfBiMergeHoldingFee: made []; NOT rebuilt: output(s) [0]` and `it OWES 1`: its folder holds 0 positions.

**What it costs.** A delegate (`executor run --watch-for KEY --sync-dir DIR`) learns positions from the Indexer's folder,
so it never watches the merged fee position, which holds both positions' margins: a false withdrawal or close on it by
the other side is not disputed by that delegate. A loop on a folder that held the two positions raises "Unread: no
blind dispute" (bwatch.rs:2106) and leaves it to a human; it watches the merged position only where the merge's own
file was written into that folder. `book` and `show` from the Indexer's folder do not see it. Medium today because
the tool merges fee positions only for one holder of both keys (T38a-2); once two participants can merge them, a
counterparty's false close on the merged position goes undisputed by the other's delegate: high then. Fix it before or
with T38a-2.

**Smallest fix.** In `candidates`, a branch `"KpfBiMergeHoldingFee"` beside `"KpfBiMerge"`: for each other position of
the folder, both orders, `Bilateral::merge_fee(&s1, &s2, i64::MAX)` pushed as a candidate (each is held to an output's
script by `made_of` and `bsync::apply`, as now). The test then reads 1 position in the fee folder.

#### T38a-2 (medium): no `--partial` for a fee merge

**What happens.** `merge_fee_cmd` (`bilateral_cmds.rs:2268`) refuses unless both A's and B's secret keys are in the run
(2282-2284) and sends with `sent`, where the merge of no fee goes through `sent_or_partial` (`--partial FILE`: one key
signs, the other signs last). The twin itself asks both signatures always (departure 8), which is fine; the tool gives
two different participants no way to produce them.

**Shown** (same test): `position merge --position P1 --with P2 --both --partial FILE` with A's key alone is written for
B to sign last on positions of no fee; on fee positions it is `REFUSED: --both asks A's and B's keys (--key twice, or the
funder and --key)`.

**What it costs.** Principle 8 and GOAL's first line: a participant's margins with one counterparty are made one by a
merge. With a holding fee that is reachable by the tool only for one owner of both keys (B.7 row 11: "it pays
itself"). Every fee position between two people stays a position of its own, with its own margin and its own
liquidation.

**Smallest fix.** Build the fee merge through `sent_or_partial` with the same key swap `merge_cmd` uses (its `mk`), and
take `--partial` with one key; the B.7 row 9 words are already said before the signature.

#### T38a-3 (low): the row's twin's leg bounds leave out the entry and the limit's top

**What happens.** `KpfBiAnswerRowHoldingFee.sil:237-240` holds a fee leg's direction, scale, limit above zero, size,
the eighth, the fee and the clock "so that no sum of it is computed" outside them (B.9 item 5; departure 2). The entry
(`iAt(lg, 103)`, read at 257) is not bounded, and the eighth `(MARGIN_MAX / pm - 1) / 8` is 0 for any limit above
`MARGIN_MAX`, so a leg of no whole unit passes at any limit up to `i64::MAX`. The model's `fee_leg_ok`
(`bilateral.rs:2381-2391`) has the same bounds and takes the same legs.

**Shown** (`auditT38_bifee.rs`, `t38a_3_row_twin_leg_entry_or_limit_out_of_bounds_takes_no_verdict_engine`): a fee leg of
4 units whose entry is 2^62: the twin takes neither verdict on its row (both refused: `quoteAt` at the entry passes 64
bits); the same row of a leg at its limit gets exactly one. A leg of no whole unit at a limit of `i64::MAX`, its fee
that over 200, 10^6 ticks: neither verdict; at a limit of `MARGIN_MAX` the same row gets one.

**What it costs.** No script writes such a leg: a match holds the limit to `n / sc <= MARGIN_MAX / pm - 1` and writes the
entry at the price; a row's second chain writes the row's price, which a right row holds to the limit. Only a statement
nobody disputed (a lie that already took its money) can write such a second chain. Then every later row of that leg
is answered by nobody, and a dispute of it lapses (both bonds back): the position's statements are neither proven nor
refuted. `KpfStmtAnswerRow.sil:296` reads a leg of no fee's entry the same way: parity, not a regression; but the
twin's paragraph claims more than it holds.

**Smallest fix.** In the bounds line 237: `|| pm > MARGIN_MAX || iAt(lg, 103) <= 0 || iAt(lg, 103) > pm` (about 25
bytes); the same two terms in `fee_leg_ok`. The test then finds the row wrong.

#### T38a-4 (low): what the taker of an offered side and the newcomer of a hand-over are shown is fee-blind

**By reading** (`crates/kpf-cli/src/bilateral_cmds.rs` at `da0a42f`):
- `offer take` says the side's equity by `due_at` (2991; `bilateral.rs:1874`), which counts the legs' gain and no fee;
  its maintenance check right after counts the fee (`short_of_maintenance_at`, 2979).
- `buy` ranks and crosses offered sides by `BilateralOffer::effective_entry` (`bilateral.rs:2117`), which leaves out
  the fee owed since the clock. At 20 units at 10 KAS with 30 days unpaid at 50 bps a day paid by the side offered, 30
  KAS are owed, 1.5 KAS a unit: `buy --price 10.5 --fee-bps 50` takes it as at 10, where it stands at 11.5.
- "you take over a holding fee" reads leg 1 alone (`x.fee_of(0)`, 2973): of a merged position whose first leg has no
  fee nothing is said.
- `now_t` is 0 without `--daa` and a node (2970): the fee owed is then said as 0 and the maintenance check counts none.
- `position hand-over` (1773-1800) says nothing of a fee or of what is owed, which the newcomer takes on (B.3's table).

**Smallest fix.** Count `paid_to(l, now)` of each fee leg into the equity line and, per unit, into the effective
entry `buy` ranks by; say every fee leg; refuse a fee position's `offer take` without `--daa` or a node; print
`fee_lines(&x, now)` in `position hand-over`.

#### T38a-5 (low): a short payer is told the least it pays

**By reading.** `order place` (`bilateral_cmds.rs:733-741`) tells the payer "X KAS a day at this size and your limit"
and how many days its margin lasts. The match's sender picks the price anywhere within both limits
(`KpfOrderMatchHoldingFee.sil:189-192`), and the unit's fee is of that price (290). For a long payer its limit is the
most it pays; for a short payer (a fee below zero) its limit is the least: limit 10 KAS, matched at 12 KAS by a long
whose limit is 12, it pays 20 % more KAS a day than told, and its margin lasts less than told.

**Smallest fix.** For a short payer say "at least X KAS a day (at your limit; the match's price, up to the long's
limit, sets it)", and count the days at the market's limit or say they are the most.

#### T38a-6 (low): `show`'s words of a fee below zero

**What happens.** `fee_lines` (`bilateral_cmds.rs:318`) writes "(the {long|short} pays where the fee is above zero)",
naming the payer of the leg's own sign: of a fee below zero it says "the short pays where the fee is above zero", which
is false (the first half, "B pays A", is right).

**Shown** (`auditT38_cli.rs`, `t38a_6_show_of_a_fee_below_zero_says_the_short_pays_where_the_fee_is_above_zero`).

**Smallest fix.** A constant parenthesis: "(the long pays where the fee is above zero, the short where it is below)".

### Shown at the engine (no fault found)

All in `crates/kpf-protocol/tests/auditT38_bifee.rs`.

1. **N withdrawals against one** (`t38a_n_withdrawals_against_one_payee_gains_under_a_sompi_each_payer_never_less_model`,
   600 random sequences of 1 to 12 withdrawals by either side, fees of both signs, sizes with parts of a unit, times
   up to 900 days): the payer never pays less than one withdrawal at the last time takes; the payee gains at most one
   sompi a withdrawal (the most measured: 7 sompi over 12; 508 sequences gained something); the clock ends at the same
   whole tick. At the engine (`t38a_three_withdrawals_applied_in_a_row_pay_the_fee_once_engine`): three withdrawals by
   the payee, each stated by `KpfBiState`, its row answered RIGHT by the twin (the other verdict refused) and applied
   by `KpfStmtApply` on the position the one before wrote, on a leg whose day's fee is 182,712 sompi: 929,112 sompi
   moved against 929,111 for one withdrawal; the clock at `6,000 + 864 floor((t3 - 6,000) / 864)`. B.7 row 3 holds,
   and a payee collects nothing twice: each row counts from the clock the one before wrote.
2b. **The loop's judgment, one of each** (`t38a_the_loops_judgment_disputes_a_fee_blind_lie_and_not_a_right_fee_statement_engine`):
   a right withdrawal by the payer after ten days at 50 bps is judged right by `wrong_point_at` at its time (not
   disputed); the same with its row fee-blind (10 KAS less paid, the clock unmoved, its end made to fit) is judged wrong
   at row 1 and answered WRONG by the twin, the other verdict refused. Judged at the clock instead, the lie would pass:
   the loop passes the statement's time everywhere (by reading, below).
2. **The payer made liquidatable by the fee** (`t38a_liquidation_by_the_fee_at_the_tick_b7_row6_engine`), B.7 row 6
   recomputed: 200 KAS of notional, A paying with 12 KAS, the line 9 KAS. At 1 bp a day the 150,000th tick leaves A at
   the line exactly: a liquidation then is answered WRONG by `KpfBiAnswerClose` (its outs built as the model writes
   them a sompi lower, checked against the model); at 150,001 ticks it is RIGHT, stated by B's key, its fee 1 KAS to
   B. At 50 bps: 3,000 and 3,001 ticks. The row is the twin's, right both times. A cannot liquidate B by the fee it pays.
   Who may: the payee alone (kind 3 is the other side's key), from the first tick past the line, which it can
   compute exactly because the fee needs no price.
3. **The built scripts carry a fee leg untouched** (`t38a_built_scripts_carry_a_fee_leg_untouched_engine`): on a fee
   position, `KpfBiDeposit`, `KpfBiHandOver`, `KpfStmtVoid` (a late statement; the other side's quarter credited by
   bytes of the 216 shown, whose offsets are the moving part's and do not move with a 129-byte leg),
   `KpfOfferPlaceBilateral` and `KpfOfferTakeBilateral` each write the model's position with the same legs, fees,
   clock, count and root, and the same fee owed 40 days on; `KpfBiCloseBoth` ends it as both sign. No act of the
   payer's moves the clock or drops the fee.
4. **A 201-byte order and a 210-byte order never meet** (`t38a_orders_of_201_and_210_bytes_never_meet_in_either_match_engine`):
   `KpfOrderMatch` shown 201 bytes refuses the fee order, the twin shown 210 refuses the no-fee order, each by the order's
   state; two orders of one fee book match.
5. **The merge's twin moves nothing of a fee leg** (`t38a_merge_twin_moves_no_fee_legs_clock_payer_or_size_engine`): a
   clock a tick later, a fee a sompi less, a turned leg left unturned (the other key would pay), a fee's sign turned, a
   leg a unit smaller: each refused, both keys signing.
6. **Departure 3 at the far edge** (`t38a_departure3_far_edge_of_a_fee_legs_bounds_no_overflow_engine`): a limit of
   `MARGIN_MAX`, 10^9 - 1 of size at a scale of 10^9, the fee the limit over 200, from the limit to one sompi over
   10^6 ticks, A paying: A's gain -6,917,529,020,723,551,470, within 64 bits; the twin answers the row right, and
   `KpfBiAnswerWithdraw` gives the end its verdict (wrong: A under water) with the other refused, not both failed.

### By reading (not run)

- **No built script misreads a fee leg or the flag.** Every reader of the count reads `count % 1000` as the legs
  (`KpfBiAnswerWithdraw` 220, `KpfBiAnswerClose` 219) or refuses `count / 1000` above 1 (`KpfBiMerge`); `KpfBiNet`
  folds legs of 111 bytes over all of them (`legs.length == 111 n`, 132), so a 129 among them never opens the root;
  `KpfBiState`, `KpfBiDeposit`, `KpfBiHandOver`, `KpfBiCloseBoth`, `KpfOfferPlaceBilateral`, `KpfOfferTakeBilateral`,
  `KpfStmtApply`, `KpfStmtDisputePoint` and `KpfStmtVoid` carry the fixed part as a hash and the 183 by slices. No
  bilateral script and no generic statement script changed between `42bc072` and `da0a42f` (B.5's 17 are reserve-backed).
- **The answer script is the answerer's choice, and none answers the other's row.** A fee row's chain opens only with a
  preimage of 161 bytes (32 + 129), a no-fee row's only with 143; `KpfStmtAnswerRow` and `KpfBiAnswerPrice` are typed
  111, the twins 129 (refused by type, shown in `bilateral_fee.rs`). The other answer scripts of the library of 93 do
  not take a bilateral statement: `KpfStmtAnswerPrice`, `-Withdraw`, `-Close` take moving parts of 138, 171 or 180;
  `KpfBackedAnswerRow` kinds 7 and up; `KpfRes*` kinds 5 and 11. A stater cannot skip or invent a fee by script.
- **Every twin refuses a position with no fee** (SW-1): the match by its 210-byte type and both orders' hashes; the
  row and price twins by the 129-byte preimage; the merge by `k1 >= 2 || k2 >= 2`. The merge twin's result always
  carries the flag (`n1 + n2 + 1000 (m + 2)`); a flagged position with no fee leg is not reachable (a bilateral close
  ends the whole position; no net of a fee position is built).
- **The compacted row's twin**: every division (by `scale`, `pm`, `TICK`, 1,000, 200, 8) sits after line 237 has set
  `ok = 0` for `scale <= 0` or `pm <= 0`, inside `if (ok == 1)`; the `||` lines evaluated whole hold comparisons only.
  The overflow it leaves is T38a-3's.
- **The match's clock**: `OpTxInputDaaScore` of each order's input is its landing, never after the match's block; a rest
  of a partial fill is written in the match and lands with it; an order cancelled and placed again lands again. So
  `from` is never after the match, and is earlier only by the later order's wait before its match (B.7 row 2). The
  sender can choose which orders and when, not the clock beyond that wait. The match's price, chosen by the sender
  within both limits, sets the unit's fee (T38a-5).
- **The tool's sign** is one function (`entrance::fee_bps_signed`) and one rule (`FeeTerms::k_of`: a long's `h`, a
  short's `-h`): `order place`, the crossing order of `buy`/`sell` (`book.mine(buy)` turned back by `k_of`), `book`
  (`t.mine(!long)`) and the offered side's `(fee > 0) == long` agree; the merge's turn keeps the payer's key (shown at
  the engine in `bilateral_fee.rs` and item 5 above).
- **The watch's judgment** uses the model's time-aware forms everywhere it judges or states (`wrong_point_at` in
  `judged` and the round, `took_at` in `candidates`, `liq` at the grid time in the liquidation duty; `statement dispute`,
  `answer`, `show`, the withdrawal's `take_max_at`). The fee-blind forms remain only behind `leg net` (refused for a
  flagged position) and debug assertions. A right fee statement is not disputed and a fee-blind lie is (the model's
  `fee_withdrawal_pays_and_moves_the_clock` and `fee_statements_random`).
- **The Indexer's clock of a fee match**: both landings from the walk (or a file), else one known and a day searched
  forward. An order older than the chain read is the earlier one whenever the other was walked, so the first try fits;
  where both are known the result is not checked against the outputs before `made_of` is (it is then left unread, not
  misread).

### Departures 1 to 9 of "As built, Part B"

1. Compact row twin: sound (divisions under `ok == 1`; the builder's 480 random rows answered alike were not run again
   here; this review's rows of items 1, 2 and 6 were answered by it as the model says). Its paragraph's claim about
   bounds is T38a-3.
2. The leg's bounds: sound for what they list; missing the entry and the limit's top (T38a-3).
3. 6/8 of `MARGIN_MAX` and 5.25 times the limit: right for one leg, and shown at the far edge at the engine. The merge's
   twin bounds no sums, so two fee legs at a limit near `MARGIN_MAX` (both keys signing a template no tool market writes:
   `PRICE_CAP` is 10^14) make a second row past 64 bits, answered by nobody; `Bilateral::merge_fee` writes the merged
   position without `check()`, which a merged position of the tool's markets always passes (six legs at 10^14: about
   5.2 x 10^18 with the most fee). Nothing to do for the tool's markets.
4. Libraries of 89 and 92 still read: sound (a fee book refused where the library has no twin).
5. Fee books outside the market's hashed body: sound (the level is in the template both orders hash; two files that
   disagree only disagree on which books the tool offers).
6. `--fee-bps` on `buy`/`sell` and an offered side by its fee over its entry: sound as a comparison; the owed amount is
   left out of what the taker is shown (T38a-4).
7. A dry run's landing: sound and said.
8. The merge's twin by both keys always: sound on chain; the tool gives two people no way to sign it (T38a-2), and the
   readers cannot follow it (T38a-1).
9. The flag held to a fee leg: sound now (no reachable flagged position without a fee leg); the net's twin must loosen it.

**What the missing net's twin costs.** A fee position merged with an opposite one of the same two keys keeps both legs:
each side's floor is the maintenance of the gross notional and both fees keep running. Ten units long at 10 KAS and ten
short at 12 KAS of the +1 bp book: each side holds 5.5 % of 220 KAS, 12.1 KAS, where a net of the two would end the
position and free it; the fees run 0.010 KAS a day from A and 0.012 from B, which a net of equal units would settle by
the clocks (B.4). The ways out are a close by both (both keys are needed for the merge anyway), a close of the whole
position by one side, or an offered side; a net by nobody (an Executor's job) is not available to fee positions. With
T38a-2 the case barely arises: two people cannot merge fee positions with the tool at all.

### The brief's points, in one line each

1. Money: holds (items 1 to 3 of "Shown"); the liquidation by the fee is the payee's from the first tick past the line.
2. "No built script changed" and "no fee leg is byte for byte today's": hold (by reading; item 3 and 4 shown).
3. The compacted twin: no division by zero; overflow only from a leg's entry or a limit above `MARGIN_MAX` (T38a-3).
4. The match's clock: the later landing, at most the match's block; the price is the sender's (T38a-5).
5. The merge's twin: moves no fee leg's clock, payer or size; keeps the flag; built scripts never meet its result.
6. The tool: the sign holds; the readers miss the merge's twin (T38a-1), the merge has no partial (T38a-2), the taker's
   numbers are fee-blind (T38a-4), one sentence is wrong (T38a-6).
7. Departures: above.

## Read at the engine (review T38b; 4 December 2026; one reviewer; the holding fee with one side behind a reserve; `auditT38_resfee.rs` of seven tests)

No finding is critical, high or medium: the reserve's basis is the sum of the bounds of its legs over random entries,
nets, parts, leavings and calls; every way a leg leaves passes a script that takes its bound off; a fee owed by a
reserve is made by an entry of both signatures alone. To correct: a net rounds in favour of whoever pays, and the side
whose margin is in the position sends every net alone (T38b-1); three low findings in the tool.

Reviewer T38b, 4 December 2026, in its own worktree at `da0a42f` (branch `worktree-agent-a660111135cb1a786`). Scope:
`git diff 4b9fa31 412483a` and what `230ab0d`, `cae0b94`, `da0a42f` added there (no reserve-backed script changed after
`412483a`: the merges added the four bilateral `*HoldingFee` scripts only, so script lines below are the same at both).
Words as B.5's: side A is the side whose margin is in the position, side B the side behind the reserve.

New tests: `crates/kpf-protocol/tests/auditT38_resfee.rs` (7 tests, registered in `crates/kpf-protocol/Cargo.toml`). A
test `t38b_1_...` shows T38b-1 as it stands and is to turn when corrected; a test `t38b_held_...` is of what was
attacked and held. No CLI test was added (the tool findings are by reading).

### Summary

No critical or high finding. The basis invariant held at the engine over long random sequences of entries of both
signs, nets, parts, and leavings by the plain and the `Called` scripts; every way a leg leaves a reserve passes an
`ApplyLeft*` script; the only door to a fee side B pays is `KpfBackedOpenLeg` with both signatures; the count stops at
the end at the engine; `KpfBackedOpenLeg` stands at 239 of 244 on every branch; the heaviest payer fits a block many
times over. What is found is the net's rounding, which favours the payer and which side A alone can repeat (T38b-1),
and three small faults of the tool's words (T38b-2 to T38b-4).

| # | Severity | One line |
|---|---|---|
| T38b-1 | low | The net rounds the merged unit and its clock down for whoever pays, and side A alone nets: a cheap unit loses a third or all of a fee in one net; one's own part-merge-net cycles shave a tick's fee each, up to a day's fee a leg; B.5 item 6 omits the tick |
| T38b-2 | low | `book` lists every bid's second switch as "no fee", whatever its most fee |
| T38b-3 | low | A fee "to now" is silently nothing where no time is known: an offer of a leg paid by side B under-asks by the fee owed to it |
| T38b-4 | low | The loop's callable note blames the fees' bounds for any callable reserve, a price move as well |

### Findings

#### T38b-1 (low): the net's rounding is the payer's, and side A sends every net

**Where.** `contracts/KpfBackedNet.sil:207-215` (the merged unit `fu`, the greatest that charges the summed units no
more a day than the two), `:227-245` (the clock `K = floor(1000 ho / cs)` ticks before the end, 243; `fu == 0`
writes no fee and no end, 250); `crates/kpf-protocol/src/holding.rs:165-196` (`merged`); `docs/DESIGN-SWITCHES.md:456-461` (item 6) and
`:470-487` (item 8). Shown at the engine (one net each) and by the model the script is held to (the cycles).

**What happens, with numbers.**

1. *A sompi a unit a day is a share 1/u of the fee.* The paper bounds the merged day's rounding in sompi ("at most 30
   sompi a unit"), which is right, but the unit fee is an integer number of sompi, so where a unit's fee is a few
   sompi the rounding is a large share of it. A market whose unit is priced at 400 sompi (limit 10,000; a leg an
   entry takes: |u| <= e/200 = 2, the size within an eighth): two longs of 10^9 units each, fees 1 and 2 sompi a
   unit a day (25 and 50 bp), one end. `KpfBackedNet` writes a merged unit of 1: the merged leg owes 600 KAS to its
   end where the two owed 900. Where side B pays, 300 KAS of its basis are held for good for a fee nobody owes;
   where side A pays, side A owes side B, who signs no net, 300 KAS less.
   (`t38b_1_a_net_of_a_cheap_unit_forgives_a_third_or_all_of_a_fee`.)
2. *A fee forgiven whole.* The same market: a long of 10^9 units at 1 sompi a unit a day (side A pays; 300 KAS to its
   end) netted with a long of one unit and no fee. The merged unit is nothing (the summed units at 1 sompi charge a
   sompi more than the one leg), so the merged leg has no fee and no end: 300 KAS of fee forgiven, by side A alone.
   The merged leg, of no fee, then nets with a fee leg of any end, so this is also the one way round item 8's
   refusal of two ends (at the price of one fee forgiven whole). Same test.
3. *A tick's fee per net, repeatable by side A.* `K` is floored, so wherever a leg's count to its end is not whole
   (`c x ticks` not a multiple of 1000) the merged leg's clock moves a tick later. Side A parts its own leg at whole
   units (`KpfOfferTakePart` or `KpfBidHitPart` to its own key), merges the two positions (`KpfBackedMerge`, its
   signature) and nets the two legs (`KpfBackedNet`, its signature): each cycle cuts a tick's fee of the whole leg's
   day. A long of 1,000 units at 12.35 KAS, 50 bp a day (61.73 KAS a day), its end 29,999 ticks after its clock: one
   cycle, netted at the engine, owes 0.0617 KAS less to its end; 999 cycles (by the model) owe 61.67 KAS less of
   1,851.79, a day's fee, and then stop, for the ticks have reached a whole 29,000. An end a whole number of days after
   the clock (the tool's `--fee-days`, the default 30) loses nothing. A cycle is four transactions (about 0.03 KAS
   at the least rate with the oracle fees, c), so it pays where a leg's day is above some 30 KAS.
   (`t38b_1_parts_and_nets_of_ones_own_leg_shave_a_tick_each_until_a_whole_thousand`.)
4. *Item 6 understates what stays.* It says a net or a part leaves "at most 30 sompi a unit"; item 8 adds "a tick's
   fee", which item 6 leaves out. The tick is `cs / 1000`: 0.072 KAS a net on 14,410 KAS of notional at 50 bp, the
   most an eighth-size leg holds in a market of the default limit. At the engine the random run 2 left 30,232 sompi
   in the basis after its nets and parts (`t38b_held_the_basis_...`): within "a sompi a unit a day and a tick" (the
   test's bound, 31,496) and above what item 6 says.

**Why low.** The amounts are bounded by the paper's own terms: per net a sompi a unit a day and a tick; the cheap-unit
cases need a market whose limit is low (with the default limit, 10^14, a leg with a fee is at most 1,441 units and a
leg of none 11,528, so the sompi-a-unit rounding is under 0.0002 KAS a day and a fee is forgiven whole only where it is
below some 13,000 sompi a day); the tick farm stops at a whole thousand of ticks (under a day's fee a leg) and is
nothing with the tool's default end. It is still a reduction of the number both sides signed, made by the payer
alone where side A pays, which 15.19 had rounded against side A (B.5 item 8 says so: "the price of one rounding").

**Smallest fix.** Round the net against side A, who alone sends it (one rule, of the sender): where side A pays, the
least unit that charges the summed units no less a day and `K` rounded up (the merged leg owes no less than the two;
no bound of it is in a basis, so nothing reads low); where side B pays, as built. And refuse a net whose merged unit
is nothing while the two's day is not (`cs > 0 && fu == 0`). Write item 6 with the tick. In the script that is the
two inequalities of 213-214 turned where side A pays and the floor of 243 made a ceiling there.

#### T38b-2 (low): `book` says "no fee" of every bid

**Where.** `crates/kpf-cli/src/reserve_cmds.rs:2060`: a bid's `BookRow` is pushed with `fee: None`, and `book_cmd`
prints the second switch as `r.fee.unwrap_or("no fee")` (`crates/kpf-cli/src/entrance.rs`, the `second` column, "the
fee its taker pays a day"). By reading.

**What happens.** A bid that asks to be paid 5 bp a day (`fmax < 0`), or one that takes a leg its bidder pays (`fmax >
0`), is listed "no fee" in the switch column; only the text after it (2055-2058) says what fee it takes and to what
DAA its fills count the fee owed. Its taker, the seller who hands its position, is paid less or more by that fee
(`feeOf` to `upto`), so "no fee" is wrong for it. The brief's "who pays whom a day and until when" is right on the
offered rows (`fee_of_a`, "pays"/"is paid", "until DAA").

**Smallest fix.** `fee: Some(...)` on a bid's row where `fmax != 0`, or always "counts the leg's fee to DAA
`upto`", in the column's words.

#### T38b-3 (low): a fee "to now" is nothing where no time is known

**Where.** `crates/kpf-cli/src/reserve_cmds.rs:3231-3233` (`fee_to(l, None) = 0`), used by `offer place --unit-price`
(1505), the book's unit of an offered position (2042) and `buy`/`sell` (2355); `now_of` (3223-3228) is `None` with no
`--now` and no node. By reading.

**What happens.** Before B.5 a fee was only owed by the seller, so leaving it out over-asked (the taker's to judge).
Now a leg whose fee side B pays is owed to the seller: offline, `offer place --unit-price P` asks the coins and the
gain at P and nothing of the fee owed to the position, and the taker has it. The book's unit price of such an offer is
shown without it too.

**Smallest fix.** Where a leg of the position has a fee, refuse `--unit-price` (and the book's unit) without `--now`
or a node, as `bid place` does for its `--fee-days`.

#### T38b-4 (low): the loop's callable note blames the bounds

**Where.** `crates/kpf-cli/src/reserve_cmds.rs:705-722`. By reading.

**What happens.** The note prints "its equity, less the bounds of the fees it pays, is below its lower level" for any
reserve `call_due` finds callable at the round's price, a price move with no fee at all as well. The other note (701)
prints every round for every leg whose fee has ended, for as long as the leg stands. Neither misfires on the fact
(callable is callable, ended is ended), so no command-line test was written.

**Smallest fix.** Say the sum of the bounds (the positions' legs under the reserve are in `files`: their
`fee_bound`), and whether the reserve is callable without them; say an ended fee once (or only where it ended since
the last round).

### Attacked and held

#### Shown at the engine

- **The basis (point 1).** `t38b_held_the_basis_over_entries_nets_parts_and_leavings_called_or_not`: three runs of 26
  steps, 42 entries by `KpfBackedOpenLeg` (fees of either sign and none; most of one end so that they net), 6 nets by
  `KpfBackedNet` (none refused, all of one payer and end), 9 parts at whole units (modelled as `KpfOfferTakePart` and
  the part fills write them: 34..85 kept, the size parted), 15 leavings of one to three legs (8 on a called reserve
  by `KpfResApplyLeftCalled` / `ManyCalled`, the rest by `KpfResApplyLeft` / `Many`), then every leg out. Every
  leaving took off exactly the model's `basis_of` of its legs as they stood; no net or part raised the sum of the
  bounds; what stays at the end is the nets' and parts' rounding: 0, 30,232 and 7,432 sompi, each within a sompi a
  unit a day and a tick of each net and 33 sompi a part, never below nothing but a sompi a part of a long's notional
  (the floor of two parts' notionals, as before B.5, not the fee's).
- **The count past the end and before the clock (point 3).** `t38b_held_a_call_past_the_end_counts_to_the_end`: a
  call 100 days after the end of a leg side B pays (10 short at 10 KAS, 50 bp) pays side A 15 KAS, its bound; a call
  a tick before the end counts to the call.
- **`KpfBackedOpenLeg`'s stack (point 5).** `t38b_held_openleg_stack_on_every_branch`: 13 branches (no fee, side A
  pays, side B pays short and long; a new row with its loop over the four rows and the market's numbers, or the row
  standing; a position of no leg or of five; the gate passed by funds or by a leg that lowers its row, on a reserve
  of 0.01 KAS): 239 on every one. The deepest point does not depend on the branch (it is where every top-level local
  is live), so the builder's one measurement stands for all; the margin is five items against any new top-level
  local. No entry path the tests miss passes 244. (Were one to, an entry would fail, and nothing would be locked: no
  script that frees coins is near the limit; the payers stand at 77 to 109, `KpfBackedAnswerRow` at 186.)
- **The heaviest payer (point 6).** `t38b_held_the_heaviest_option_payer_fits_a_block`: a note of six legs (five
  written calls, a long whose fee side B pays) applied by `KpfResApplyLeftManyOption` (17,400 bytes; compute 21,300;
  transient 69,600; storage 3,938; stack 87) and by `KpfResApplyLeftManyOptionCalled` (18,107; 22,007; 72,428;
  3,938; stack 91): within a block's 500,000 compute, 1,000,000 transient and 500,000 storage, and within the
  wallet's 100,000 of a standard transaction (the node's mempool of this rusty-kaspa asks only the block's). The 858
  bytes are 858 of each mass's size share; the basis after takes the long's bound off with the five options' worth.

#### By reading

- **Every way a leg leaves (point 1).** A close, a liquidation, a sale and a split's leaving write a note of kind 6
  (`KpfResApplyLeft*`); a call close one of kind 9 (`*Called`); an opening answered wrong, lapsed or void under a
  call is undone by `KpfBackedCancelLeg` or `KpfResCallVoidOpenLeg` with a note of kind 8, applied by `KpfResApplyLeft`
  or its `Called` twin, which takes off the `B` the opening added (the leg in the note is the leg the opening said).
  A part (`KpfOfferTakePart`, `KpfBidHitPart`, `KpfBidMatchPart`: `lg.slice(0, 85)`, the size, `lg.slice(93, 111)`), a
  hand-over, a merge, a split (`KpfBackedAnswerSplit`) and a bid's fill keep the leg in the same reserve with its
  34..66 whole; a mark keeps 0..103 (`KpfBackedAnswerRow.sil:667`). An option leg leaves by `KpfBackedExpireLeg` or the
  option payers and carries no fee (its 42..66 are expiry, strike, premium; every fee reader is behind `dir <= 2` or
  a futures `require`). A note `gone` (a leg in no row, or a row of fewer units: `KpfResVoidLeft`) is one only a lie
  writes; it leaves its legs' bounds in the basis as it leaves their rows, as before. Token legs (34..66 their
  vault) are never read by a fee reader.
- **The only door (point 2).** A fee side B pays enters only by `KpfBackedOpenLeg`, signed by the user (s1) and by
  the position's second key (s2), which is the reserve's owner (`mv[33..66] == sm[0..33]`, line 150). A bid with a
  fee below nothing, an offer taken, a hand-over, a merge, a split move a claim that exists; a net never raises it
  (above). The cap |u| <= e/200 and an end in (t0, t0 + 25,920,000] are the entry's (`KpfBackedOpenLeg.sil:255-262`);
  a net inherits the end and its `K` is at most the longer of the two counts, so no leg a script writes runs past 30
  days. A lie nobody disputes already takes all of any reserve of the registry (X15); the fee adds no new way, and
  its bound (at most 15 % of the leg's notional) is counted in the equity a withdrawal and a call read.
- **The call of a reserve made callable by its fees (point 2).** A call closes each leg at the call's price with its
  fee to the call's time (not the bound to the end), paid as a gain in the call's classes (a young leg's in the
  second); the bound in the basis is the fee to the end, so a reserve called when its equity less the bounds reaches
  its lower level still holds every fee owed to the call's time. Side A loses the fee from the call to the end, as
  B.5 item 11 tells it ("ends earlier only by ... the reserve's call").
- **The net's other cases (point 4).** Two signs are refused by `KpfBackedNet.sil:198-199`; two ends by 226; a fee leg
  with one of no fee takes the fee leg's end; two clocks of one end: the merged count `max(0, S - cs (end - t))` is
  at no time above the two's `sum(max(0, S_i - c_i (end - t)))`, so the merged leg never owes more than the two (side B
  pays: the basis never reads low).
- **The scripts against the model (point 3).** The count is the same expression in every reader of the 17 (clock, the
  earlier of the time and the end, truncation, the cap, `hft > 0`, rounded down); `KpfBackedOpenLeg`'s `hb` and the
  six leavings' subtraction agree for a leg whose 34..66 is as entered; no reader assumes "before" non-negative.
  Overflow: at the caps `hfc <= MARGIN_MAX / 1600`, `hb <= 2.2 * 10^16`, `(hfc / 1000) * 10^6 <= 7.2 * 10^17`; the
  net's `(ho % cs) * 1000 < 1.5 * 10^18`.
- **A leg of no fee (point 6).** Every changed script reduces to its old arithmetic at a fee of nothing (OpenLeg 252-253
  and `hb = 0`; Net `cs == 0` writes the time, `0`, `0`, `0` at 34..66 (250) as `4b9fa31`'s 234 did; the leavings' `hfu > 0` false; the counts' `hfc > 0`
  false). The builder's digests are consistent with that; not re-taken at `4b9fa31` here.
- **The tool (point 7).** `leg open` writes `unit = mine` long, `-mine` short; `fee_told` and `told` say it as side A
  has it; `buy`/`sell` compare `fee_of_a` with `fee_unit_at(unit, h)` (rounded toward nothing: a leg paying less than
  asked by under a sompi a unit a day is taken, negligible); `bid place` and the fills read `fmax` as side A pays. Side
  B's refusal is in `leg open` alone; `leg open` signs with both keys on one machine and writes no partly signed entry
  (`reserve_cmds.rs:16-17`, `adone_with` 210-211), so whoever builds an entry holds side B's key: side A's tool cannot
  build one and skip it. A client of the library (`open_leg_state_until`) has no refusal, and the refusal reads the
  reserve's file and one entry, as B.5 says (SC-2).
- **The paper's two answers (point 8).** *The bound after the end*: sound. After the end the bound is exactly the debt
  (`F(end)`), owed until the leg leaves; letting it go unpaid would read the equity high. Side A delays its own
  collection at the cost of its own margin; side B's loss is the use of what it owes. *Two ends at a net*: the
  numbers check (10.30 against 30.30 KAS; 20 KAS ended or held for good), and the refusal is right; the one way round
  it is T38b-1's fee forgiven whole by a merged unit of nothing.

### Not done

- No command-line test (T38b-2 to T38b-4 are by reading; the notes do not misfire on the facts).
- The no-fee digests were not re-taken at `4b9fa31` (a second full build); checked by reading the reduction.
- No node: masses are the engine's calculator, not a node's acceptance.

### The suite

`CARGO_BUILD_JOBS=2 cargo test --workspace --jobs 2 --no-fail-fast` in this worktree with the new file: 1,317 passed,
0 failed, 0 ignored (the sum of every `test result` line; 7 of them this review's). The brief's 1,280 was counted
otherwise or elsewhere. Nothing else in the tree was changed.

## T38's findings corrected, and the net's twin (4 December 2026; one builder; read by no reviewer)

Built on `e8d8cff` (reviews T38a and T38b and their tests), in the main checkout, nothing committed by the builder. No
node was touched; nothing here ran on testnet-10. (m) measured at the engine or by the compiler, with where; (c)
computed. Words: side A and side B; "the payer" and "the payee" name the side that pays or is paid a sum, never a kind
of party. Where this section and an older one of this page disagree (B.4's table of the net's twin, B.5 items 6 and 8,
"As built, B.5" departure 3, "As built, Part B": "not built"), this section holds.

### What was done, and where

**T38a-1 and T38a-2** (`crates/kpf-cli/src/bwatch.rs`, `bilateral_cmds.rs`). `bwatch::candidates` rebuilds a merge by
`KpfBiMergeHoldingFee` as it rebuilds one by `KpfBiMerge` (`Bilateral::merge_fee` of each order of the two positions),
so the watch's walk and the Indexer read the merged position and a delegate watches it. `position merge` of positions
with a fee goes through `sent_or_partial` with the key swap the merge of no fee uses: `--both --partial FILE` with one
key writes it for the other to sign last (`key sign`). Turned: `auditT38_cli.rs`
(`t38a_1_and_2_a_fee_merge_is_rebuilt_by_the_indexer_and_written_for_the_other_key`).

**T38b-1** (`crates/kpf-protocol/src/holding.rs` `merged` first, then `contracts/KpfBackedNet.sil`). Every rounding of
a net of a position with one side behind a reserve is against side A, who alone sends it. The merged unit is the least
that charges the summed units no less a day than the two (`c`), of their sign: never nothing where `c` is not (a net
written with no fee where the two charge one is refused at the engine), never above the larger of the two units. Its
clock is `K` ticks before the fee legs' one end, `S` what the two owe there:
- where side A pays, `K = ceil(1000 S / c)`: the merged leg owes at the end no less than the two, and from the later
  clock on no less but a tick's fee and 3 sompi (the end's tick grid and the legs' own differ once; it does not repeat);
- where side B pays, `K = floor(1000 S / d)`, `d` the merged leg's own day: it owes at the end no more than the two and
  at most a tick's fee of `d` and a sompi less, which is all a net leaves in side B's basis, and at no time more than
  the two but 2 sompi (departure 1).

Turned: `auditT38_resfee.rs` (`t38b_1_a_net_of_a_cheap_unit_forgives_nothing`: in the reviewer's market of a 400-sompi
unit, two legs owing 900 KAS to their end net to one owing 900 KAS where side B pays, nothing left in its basis, and
1,200 KAS where side A pays; the fee leg netted with a leg of no fee keeps its unit; and
`t38b_1_parts_and_nets_of_ones_own_leg_gain_nothing_over_a_thousand_cycles`: the reviewer's tick farm, one cycle at the
engine and 1,000 by the model, owes to the end never less than the leg did; over 1,000 random legs of either payer a
part and a net never lower what side A pays to the end beyond the part's own sompi, and the net alone never does).
`holding_model.rs`'s test of a net is written again on the rule (8,000 random pairs).

**T38a-3** (`fee_leg_ok` first, then `contracts/KpfBiAnswerRowHoldingFee.sil`). The row's twin holds a fee leg's entry
above zero and within its limit, and the limit at most `MARGIN_MAX`, with the other bounds: outside them the row is
wrong. Turned: `auditT38_bifee.rs` (the row of an entry of 2^62 and the row of a limit of `i64::MAX` are each answered
wrong, the right verdict refused).

**T38a-4, T38a-5, T38a-6, T38b-2, T38b-3, T38b-4** (the tool).
- T38a-4: `offer take` of a position with a fee is refused without `--daa` or a node; it says every fee leg's fee, day
  and what is owed to the present, and the side's equity with the fees owed (`bilateral::due_at_t`); `buy` and `sell`
  rank and cross an offered side by its effective entry with the fee owed to the present
  (`BilateralOffer::effective_entry_at`); `book` does where `--now` or `--daa` is given and says it does not where
  neither is; `position hand-over` says that the side goes with its fee and what is owed, and the fee lines.
- T38a-5: `order place` says "at most X KAS a day" to a long and "at least" to a short (the match's price, within both
  limits, sets the unit), and the days a payer's margin lasts "at least" (a long) or "at most" (a short).
- T38a-6: `show` says "(the long pays where the fee is above zero, the short where it is below)". Turned:
  `auditT38_cli.rs` (`t38a_6_show_of_a_fee_below_zero_says_the_rule_of_both_signs`).
- T38b-2: `book` says a bid's second switch in its column: the fee it takes or asks and the DAA its fills count to.
- T38b-3: a leg with a fee whose time is not known is not valued as owing nothing: `offer place --unit-price` is refused
  without `--now` or a node, `book` sets such an offer beside the book, `buy` and `sell` pass it over with why, and the
  loop's valuation of an offer says it is not valued.
- T38b-4: the loop says a fee that ended once (the round that first sees it), and of a callable reserve the sum of the
  bounds of the fees it pays in the folder's positions and whether the price alone makes it callable.

### The net's twin, `KpfBiNetHoldingFee` (built)

The model first (`crates/kpf-protocol/src/bilateral.rs`: `net_fees`, `Bilateral::net_fee`, `net_fee_full`,
`net_fee_time`), then the script (`contracts/KpfBiNetHoldingFee.sil`), its builder (`bilateral_build::bilateral_net_fee`,
`_as`, `nets_fee_of`), the tool (`leg net` of a flagged position: `net_fee_cmd`; the loop's net job takes flagged
positions by `nets_fee_of`, its copy found by `--net-fee-script`, or in `--scripts`), and the readers
(`bwatch::candidates`, branch "KpfBiNetHoldingFee": who signed and `t` are read from its arguments). It is `KpfBiNet`
with the legs' fees; its price part is `KpfBiNet`'s line for line. For the pair at `ia < ib`, each leg of 111 or 129
bytes (a mask), with `qa`, `qb` what each is charged a day (of its whole size where the two become one, of the units
that cancel where they cancel), above zero where side A pays:

| The pair | What the fees do | A time read | Signed by |
|---|---|---|---|
| Both carry a fee | the leg of the earlier clock pays what its units owe from it to the later clock, the whole ticks between and the count rounded against its payer unless its payee signs; refused where the clocks are more than 10^6 ticks apart | none | as `KpfBiNet` |
| One direction | one leg, its fee the two days summed (`qa + qb`, one payer or two) from the later clock: the least unit that charges the summed units no less a day, or where its payee signs the greatest that charges no more; one at the least, the limit over 200 at the most, the leg an eighth of a leg's bound; no fee where the two days cancel | none | as `KpfBiNet` |
| Opposite directions, owing each other nothing on balance (`qa + qb = 0`: the same signed fee, or no fee) | the cancelled units stop their fees; what is left of the larger keeps its fee and its clock | none | as `KpfBiNet` |
| Opposite directions, a fee on balance | as above, and the cancelled units' balance is paid from the later clock to `t`, an argument at or after that clock and not after the coin shown landed, rounded down | `t` | the side it is paid to (alone or with the other) |

Each sum is rounded against its payer unless its payee signs; where both sign, each is rounded down (the brief's point
(1); for nobody's signature, departure 4). The input shown lands at or after both fee legs' clocks. No margin falls
below nothing. The count keeps the mark and the flag (`left + 1000 k`).

**Shown** (`crates/kpf-protocol/tests/bilateral_fee_net.rs`, four tests):
- `net_twin_against_the_model_engine`: 48 random pairs (one direction or two; fees of either sign or none; clocks up to
  30 days apart; whole and part units; a third leg sometimes; nobody, A, B or both signing; `t` random from the later
  clock to the coin's landing): every net the model takes is accepted at the engine as the model writes it, and refused
  with a margin a sompi off, the merged leg's fee a unit more or less, or its clock a tick earlier or later; every net
  the model refuses for want of the payee's signature is refused by the script.
- `net_twin_reads_a_time_only_with_its_receivers_signature_engine`: a fee on balance between two cancelled legs is not
  netted by nobody nor by its payer alone; by its receiver alone it is, paid 19 days of 6,000 sompi to its `t`; an
  earlier `t` pays the receiver less, never more; `t` before the later clock or after the coin is refused; a `t` where
  nothing is owed is refused; two legs of the same signed fee that cancel net by nobody from the clocks alone, and,
  where they are all the position has, end it with the earlier clock's two days paid.
- `the_flag_stays_where_the_last_fee_leg_is_netted_away_engine`: two legs of one direction whose fees of two payers
  cancel to a day of nothing net to a leg of no fee; the position keeps the flag with no fee leg, is a position by the
  check, is netted again by the twin and merged by the merge's twin; `KpfBiMerge` refuses it.
- `net_twin_owes_no_less_than_the_two_unless_its_payee_signs_model`: 20,000 random pairs. One direction, one payer:
  from the later clock on, what the payer pays (at the net and by the merged leg) is no less than what the two legs
  would have counted, within 2 sompi, unless its payee signs (then no more, within 2 sompi). Two payers: within a sompi
  a unit a day and a tick's fee of the earlier leg. Opposite directions: at `t`, the cancelled units are paid as the two
  would count them, within a tick's fee and 4 sompi. Where no time is read, the net is the same whenever its coin
  landed; where `t` is read, an earlier `t` pays its receiver no more.
- The command line (`crates/kpf-cli/tests/auditT38_cli.rs`,
  `the_nets_twin_by_leg_net_and_the_loop_rebuilt_by_the_indexer`): the two fee positions merged by both keys, `leg net`
  says what the fees move and write, A's loop (`executor run --dir DIR --jobs net`) nets the merged position by
  nobody's signature, and the Indexer reads the chain to it and rebuilds the netted position, the very one the loop
  wrote.

### Sizes and stacks (m)

| Script | Bytes before | After | Arguments | Stack at its deepest run measured, of 244 |
|---|---|---|---|---|
| `KpfBiNetHoldingFee` (new) | | 6,902 (`KpfBiNet` 3,843; B.4's estimate about 4,350) | 15 (B.4: 13) | 184 over 92 nets at the engine, a run of the engine test with 140 random pairs (it keeps 48 for the suite's time); `KpfBiNet` 148 |
| `KpfBackedNet` | 2,344 | 2,400 | 12 | 85 (84 before), each of the four ways the sign falls and a fee leg with one of none (`holding_engine.rs`) |
| `KpfBiAnswerRowHoldingFee` | 2,894 | 2,978 | 20 | 153 (152 before) over 480 random rows (`bilateral_fee.rs`) |

The largest net by the twin measured is a transaction of 8,521 bytes (m: the engine test); a net by `KpfBackedNet` is
3,774 bytes where it was 3,714, a row answered by the row's twin 4,470. The library of both is 94
(`bilateral_lib_names`; `BILATERAL` 19): its genesis of one copy each is 8,531 bytes, storage mass 422,238 of 500,000 at
9 KAS a copy (the tool's least, `bilateral_lib_copy_least`: (94 + 2) x 4 x 10^12 / 450,000 is 8.53 KAS), 475,031 at 8
KAS, and 542,849 at 7 KAS, refused (m: `fee_library_of_94`). A library of 93, 92 or 89 written before is still read; one with
the net's twin and not the merge's is refused (`bilateral_lib_check`). Pins moved: the bilateral manifest and
`SHA256SUMS`, the default manifest and `SHA256SUMS` (`KpfBackedNet`), the counts of 93 in the tool's words and in five
command-line tests, the Indexer's copies (95), and `fee_library_of_94`.

### Departures, and why

1. **T38b-1, where side B pays: the unit is rounded up too, and `K` is counted at the merged day.** The reviewer's fix
   kept the as-built rounding there (the greatest unit, `K` at the two's day). That leaves a sompi a unit a day for the
   whole term in side B's basis for good, a third of the fee in the reviewer's cheap market (300 KAS), where the brief
   asks for no more than rounding. Rounded up and counted at its own day, the merged leg's bound is the two's within a
   tick's fee of its day, and at every time it owes no more than the two but 2 sompi: the rounding falls on side A, the
   payee and the sender, whose fee runs on a later clock at a higher day.
2. **T38b-1, where side A pays: `K` is counted at the two's day, rounded up**, not at the merged day. Counted at its own
   day it would owe the end's sum and less than the two before the end, by `(d - c)` a day; counted at `c` it owes no
   less at any time, and at the end up to `(d - c)` a day more: 1,200 KAS where the two owed 900 in the reviewer's cheap
   market (a sompi a unit a day is a third of a unit's fee there; under 0.0002 KAS a day with the default limit). It is
   side A's own rounding, by its own net.
3. **The net's twin pays the earlier clock's fee to the later clock at the net**, where B.4 folded it into the merged
   leg's clock (no margin moved). The fold puts a clock before the legs' own (below nothing near the chain's start) and
   is a different rule for one payer, two payers and opposite legs; paying it gives one rule for all, needs no time, and
   moves a fee already counted in every statement's trace into the margins (each side's equity unchanged but the
   rounding). Where it would take a margin below nothing the net is refused.
4. **Who signs, and the rounding where nobody does.** The brief's (1) is "against the side that sends the net alone;
   where both sign, down". Built as one rule per sum: rounded against its payer unless its payee signs. With one side
   signing that is (1); with both, down; with nobody (a delegate's job), against the payer, B.2's rule for a side whose
   margin is in the position.
5. **Two payers of one direction need no time and no particular signature** (B.4 asked the payee of the larger day to
   sign and read `T`). What the two owe from the later clock on is linear in time with the summed day, so the merged
   leg counts it from that clock and no time a sender picks changes it; SB-9's "the amount owed to `T`" moves with `T`
   only where nothing carries the rest after `T`.
6. **`t` is an argument, held at or after the later clock and not after the coin shown landed**, not that coin's
   landing itself: an early `t` is as possible either way, and only its receiver signs it; as an argument the chain's
   readers rebuild the net from what the transaction shows.
7. **The merged unit at most the limit over 200** in the script as in the row's twin: where the payee signs and the
   merged leg is below a whole unit, the greatest unit can pass it and the net is refused (the least, where it does not
   sign, never does).
8. **A flagged position with no fee leg** stays with the twins (point (2)); the built `KpfBiNet` still nets one at the
   script (it reads legs of 111 bytes and carries the count), which moves no fee; the tool sends the twin, and the
   readers rebuild either.
9. **`leg net --withdraw-surplus`** is refused on a position with a fee (withdraw after the net lands).
10. **The row's twin grew 84 bytes, not about 25**: a local for the entry, read once, where the reviewer's estimate read
    it in each comparison (that was 152 bytes).

**What point (2) costs** (the flag stays once a position had a fee leg). Such a position is merged only by both keys
(`KpfBiMergeHoldingFee`): no merge by nobody's signature or one side's, so the loop's merge job passes it by; it is
netted by the twin, 6,902 bytes where `KpfBiNet` is 3,843, about 3,060 bytes more a net (0.006 KAS at the least rate,
c); the tool says "a holding fee" of it in `show` and notes that no leg carries one. Nothing is counted: no fee leg, no
fee; its rows are answered by `KpfStmtAnswerRow` as any leg of 111 bytes.

### What is left

- No reviewer has read the twin, the changed `KpfBackedNet` and the row's twin's bounds, nor the tool's new words.
- An object stays under the library it was made in: a reserve-backed position of a library made before this keeps the
  old `KpfBackedNet` (its nets round as T38b-1 found), and a bilateral position of a library of 93 the old row's twin
  and no net's twin (the tool says so of the library). Both changes are of libraries made from now on.
- A run on testnet-10 with a library of 94 (B.9's piece 5).
- A net of two fees of two ends with one side behind a reserve (B.5's departure 1), the payout limit, and both sides
  behind reserves: as before.
- Counts capped at 10^6 ticks from two clocks cap at two times; the property tests stay within 900 days.
- `python tools/check-sil-comments.py` holds the code lines of every script to `HEAD` (rule 7): until this is
  committed it names the code lines changed in `KpfBackedNet` and `KpfBiAnswerRowHoldingFee` and nothing else.

### What only a node can show

- A net by the twin landing (8.5 KB at the most measured), its mass and fee; a merge of fee positions written by one
  key and signed last by the other with `key sign`.
- The loop's net job and the Indexer on a chain that moves, with a fee net among the transactions they walk.
- `KpfBackedNet`'s rounding landing as the model says, and the tool's new words with a node's present.

### The test counts

`CARGO_BUILD_JOBS=2 cargo test --workspace --jobs 2 --no-fail-fast` (m): at the start 1,297 tests, 1,295 passed and 2
failed (`the_manifest_and_the_checksums_agree_with_the_sources` and
`the_models_hashes_and_scripts_are_the_ones_the_engine_tests_use` read the scripts' sources while they run, and two
sources were being edited during that run); after this work 1,302 passed, 0 failed: the 1,297 and five new
(`bilateral_fee_net.rs` four, `auditT38_cli.rs` one). The tests that showed T38a-1, T38a-2, T38a-3, T38a-6 and T38b-1 are
turned in place (three renamed), none removed. `cargo run -p kpf-artifacts -- check`: the pinned artifacts match a fresh
compile. `python tools/check-words.py`: clean over its living set and this section. `python tools/check-sil-comments.py`:
97 files, rules 1, 3 and 5 clean; rule 7 names the two scripts whose code changed, until it is committed.
