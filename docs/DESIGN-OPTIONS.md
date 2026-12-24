# Design: options on the live forms (12 December 2026)

Status: a design on paper by one protocol designer, from `main` at `1e9f0a8`; revised the same day after review R1 (one
reviewer, by reading and by its own scripts), from `562f130`, and after its second round R2, from `1ca8856`. Nothing
compiled, run or sent to a node; no script or source changed. `docs/PRINCIPLES.md` holds over this page. It is the paper
of `docs/GOAL.md`'s fifth item of work ("5. Options") on the forms as they stand after token legs
(`docs/DESIGN-TOKEN-LIVE.md`: T1 and T2 built, T2 run on testnet-10 in live run 40): positions of 183 bytes with both
margins in them, and of 249 bytes with a side behind its own reserve. Where it differs from `docs/DESIGN-PORTS-LIVE.md`
section 1 (options O1 and O2, 8 December 2026), this page holds; section 1.2 says what changed and why. Sections 14 and
15 list the findings of review R1 and R2 and where each fix is written; the sections above carry the fixes. The
founder's rule stands: the whole of it is read once before any of it is built. Step O0 (no script) was built the same
day: "As built, O0", at the end, with the numbers above it did not reproduce as written. Of O1, the new committee, the
seven scripts of 3.1 in the library, the command line of a series and the loop's duties on an option position (8.1: its
statements judged, disputed, answered, applied and voided, the other side liquidated by R, the position closed at its
day at a day note's price; not the day note's writing, the roll, the coins before D - T or the line by the loop) are
built: "As built, O1"; the companion takes a position of one leg. Before O2, the migration (a futures market's book on
the new committee), and O2 (the merge, a companion of several legs and its two ends, five legs at the most; a merged
position's ended options settled and dropped at their day) are built: "As built: before O2, the migration, and O2".
After live run 49, a day note spent and written again by a drop is followed by every folder that holds it, and two
drops on one note go one after the other (decisions 67 to 69, at the end). Reviews IR24 to IR26 are ported to the option
forms once the review line was joined (decisions 70 to 75, at the end). O3a, the holder behind its reserve (4.2: four
scripts, O1's row, price and companion taking the 249 bytes), is built: "As built, O3a", decisions 76 to 91, at the end.
O3b, the writer behind its reserve (4.3: three scripts and the match's `write`, the four of O3a taking its cell), is
built: "As built, O3b", decisions 92 to 106, at the end; and what it left, the taker that values a writer's order, the
reserve owner's loop on its written options and the Indexer's reading of O3a and O3b, with no script: "As built, O3c",
decisions 107 to 115. A send kept from its submit to its files, the chain's reading of the 249 form's option statements and
their applies, a catch-up read in pieces, and one transaction read into a folder by hand, after live run 54's lost mark:
"As built, after the lost statement", decisions 120 to 124. The chain read through the covenant index of rusty-kaspa
v2.3.0 (the catch-up and the chain's store removed), and a member's day posts kept through a failed connection: "As
built, the covenant index", decisions 128 to 138.

Marks on numbers: **(c)** computed here with Python, in integer sompi with the ends' own rounding where it matters, from
the reference terms of `docs/ECONOMICS-AS-BUILT.md` (maintenance 500 bp, tolerance g 50 bp, liquidation fee 50 bp, bond
rate 1,000 bp, grid and max delay 100 DAA, dispute period 600 DAA, `P_PRICE` 1,800 DAA; ten DAA a second); **(m)**
measured or read, with where; **(e)** estimated; **(a)** assumed. Bytes are given twice: my reading, and the copied part
plus four times the new part (`docs/DESIGN-MARK-LIVE.md` 3.9's rule). Plan on the second. The sizes of built scripts are
the manifests' (`contracts/artifacts/*/manifest.json`, m).

Words: **the holder**, the side that holds an option and paid its premium; **the writer**, the side that wrote it; **a
series**, a market, a call or a put, a strike **K** and a day **D**; **x** its premium a unit, **n** its units; **the
day**, the grid time D, at its market's hour of the day (2.2); **the day note**, the committee's price of a market at a
day, kept as an object under the committee's id, and **the day table**, the committee's object that writes it (2.8);
**R**, a side's risk number (2.6); **L** and **U**, a row's price moved down and up by the rate a test uses; **the
line**, how a held option is counted (2.6); **the base**, what a statement's bond is counted from (2.4). **P183-O**, the
example throughout (PORTS-LIVE 1.3's): A holds a call of 10 units at K 10 and x 0.5; A brings 5 KAS of premium and 0.2
more, B brings 10 and holds 15 after the match.

## 0. The answer first

1. **The product: European options, settled in KAS at the committee's price of their day.** Calls and puts on a market
   the committee prices; one price a series, at one grid time; no exercise before the day by anybody; the payoff moves
   between the two margins as a futures leg's gain does. An American exercise would ask a price at a time the holder
   picks: a free option on the path (2.1).
2. **The leg is the 138 bytes `docs/DESIGN-LAYOUT-W3.md` 6.1 reserved**: a futures leg's 111 with the direction `code +
   8 K` and the entry K at the match, then D, x and the holder's line. A series is a book of its own (the market's 201
   bytes of terms and `code`, K, D: 228 bytes); its orders are the one order form, unchanged. A new match moves the
   premium from the holder's order into the writer's margin at once, keeps the built counter margins as they are, and
   writes a statement's bond base apart, in the fixed part, capped by the holder's order (2.2 to 2.5).
3. **One position, one risk number, netted.** A side is asked R: for each market, the worse of its two losses at L and
   at U, every leg priced at the same two prices by the ends' own arithmetic (futures, options it wrote) or along a line
   below its payoff that the holder fixes in the leg (options it holds: worthless or exercised); the markets summed. R
   is the liquidation line. The withdrawal's floor is the greatest of R, the maintenance's rate of what a side has
   written and not yet ended, and the counter margin asked of it, so that no writer leaves with the premium while its
   option is out of the money (review R2, N1). With options the sum is concave in the price, so its worst point over the
   move is one of the two ends: R was never below the worst loss (0 of 20,000 random groups; 0 of 3,000 more at every
   integer price; c). For futures alone it is never below the built rule and above it by less than a sompi a unit;
   opposite legs of one market net. A covered call is liquidated at 5 KAS where the built gross rule asks 10, and 0.75
   where it asks 11.5 at a price of 11.5; it keeps 5.75 where the asks summed keep 10.75 (2.6, 3.4).
4. **The day's price is a note that stays, written by a table that stays.** Each market's days fall at an hour of the
   day of its own, from its id. The roll writes a day table for each such hour that serves that one grid time and lives
   thirty days; at every spend it writes itself a day note under the committee's id, which stays for good; members post
   their kept signatures at their markets' hours unasked. Holding a day table busy for its life leaves 2.6 million KAS
   of day notes behind (c), against 3.6 to 7.2 KAS of fees to hold an epoch table's window. Its members' stakes stay
   chargeable as long as it lives (review R2, N2). No rule ends an option worthless where no note stands (2.8).
5. **The 183 form first (O1): seven new scripts in the library and a new committee (its roll, a day table, a day note,
   and an exit of thirty days); no built script of the library changes** (27,600 bytes by my reading, 51,050 at four
   times; e). R is computed once, by a companion the ends are shown (`KpfBiRiskOption`). A mark in the fixed part (tag
   38) keeps every built script that opens a position off an option position; the four that take one unopened (an
   addition, a close by both, a hand-over, taking an offered side) are wanted. **O2, merges: one script** (3,200;
   5,119), which is where the netting pays, after the futures markets it nets with have moved to the new committee (3).
6. **The 249 form (O3)**: the holder behind its reserve first (four scripts; the reserve is not spent and owes nothing:
   the premium comes from the holder's order, the payoff goes into the reserve), then the writer behind (three more: a
   written call counted as a short row entered at K for the owner's withdrawal and at K + x for the floor and the gate,
   a written put as a long row at K; the holder in the position marking its gain out of the writer's reserve near the
   floor). A series' order naming a reserve ends at its expiry by the new match's `end`. Both behind: not now (4).
7. **Corrections to PORTS-LIVE's O1, from the code as it stands**: the built end refuses to read a 138-byte leg in a
   liquidation, so a writer's whole liquidation could be held off by disputes for good; parts and steps divide by side
   A's notional, which is nothing where A holds an option alone; the exit ticket reads legs of 111 or 129 bytes only; no
   script can refuse a match that lands after the day; the day's price can be proved only within about ten minutes of
   it unless a note that stays is written (1.2).
8. **Safety in numbers** (c): P183-O's writer is below its line from 10.9005 and liquidated from 11.0048; at 9 it is
   asked nothing where the gross rule asks 4.05; at 11.1 the least step that restores it is four of its ten units. A lie
   at the day by either side stakes 3 KAS against the writer's 15 (break-even 0.833, as a futures position of 10 and
   10). A hedged side's whole liquidation is refused where any step restores, which a test of the deepest steps alone
   missed (review R1, M1: a cut of two to seven calls restores where nine does not).
9. **The order** (10): O0 now, with no script (the series file, the market's hour, the model of R, the members' posts
   at their markets' hours, a log of realized volatility); O1, the new committee first, then a testnet run; the futures
   markets moved to the new committee; O2; O3a; O3b once the taker values options; both behind and a token leg beside
   an option leg later. Sixteen questions for the founder, each with a recommendation (11).

## 1. What was there

### 1.1 The 171 family, and what its reviews decided

| What | Where |
|---|---|
| An option leg of a reserve-backed position: direction 3 (a call side A holds), 4 (a call A wrote), 5 (a put A holds), 6 (a put A wrote), the strike above the code (`code + 8 K`); its day, strike and premium a unit where a bilateral leg keeps its committee | `contracts/legacy/backed/KpfBackedOpenLegOption.sil` 1-20; `docs/ARCHITECTURE.md` 17.2 |
| Entered by a statement both keys sign; a reserve's rows in a tree of 64 leaves; the day's price written once into the reserve; an ended leg closed by a script at that price; eleven scripts, 66,383 bytes | ARCHITECTURE 17.3 to 17.8j; PORTS-LIVE 1.1 |
| What a position is asked: two sums a group of legs of one underlying (what it gains from the price to L and to U), a held option along one of two lines, no credit within a time T of its day, a liquidation due by one price that shows it | ARCHITECTURE 17.4 (N47, N65, N68, N69, N80) |
| What the reviews found: an entry as a free number (N43), a premium counted early (N44, N46), nothing netted (N47), the exercise by statement (N53), a leg leaving a netted group (N65), a hedge that ends by the clock (N68), a cliff at the strike (N69), a liquidator picking the line (N80) | `docs/audit/REVIEW-T2-options.md`; ARCHITECTURE 17.1 |
| Run at the engine only, never on a node; moved to `contracts/legacy/` with the family on 7 December 2026 | `auditT15_options` to `auditT19_options_call_day`, `research_options`; PRINCIPLES' gaps |

**Kept**: the codes and the strike in the direction (the shared row arithmetic reads them); two sums made a scenario of
two prices, the line fixed in the leg (N69 and N80 closed); no exercise before the day (N53); the position that stays
tested as it stays (N65); no credit near the day (N68). **Dropped**: the tree of rows, a price written into a reserve,
the ended leg's script, the entry by a statement, a reserve that is priced.

### 1.2 What the live forms have, and what PORTS-LIVE's O1 missed

| Piece | As it stands | Read at |
|---|---|---|
| An option row's arithmetic | `KpfStmtAnswerRow` has it: the worth exercised at the row's price and at the entry, the writer asked its underlying's notional, the holder keeping its worth whole. Typed `byte[111] leg`: it opens no 138-byte leg | `contracts/KpfStmtAnswerRow.sil` 248-330 |
| The ends read those sums | `KpfBiAnswerClose` and `KpfBiAnswerWithdraw` add what a side keeps whole to its line | `KpfBiAnswerClose.sil` 225-332; `KpfBiAnswerWithdraw.sil` 310-316 |
| The counter margins | bytes 121 and 130 are each side's ask: the floor the other side keeps in a withdrawal, and the least a statement's bond is counted from | `KpfBiAnswerWithdraw.sil` 333-336; `KpfBiState.sil` 324-336 |
| The layout reserved | a leg of 138 bytes; a reserve's row keyed by `push(market) + i9(D) + i9(code) + i9(K)` (nothing in a futures row, held by every take and payer); the ledger's 53..61 for premiums | LAYOUT-W3 6.1; `KpfResTakeLeg.sil` 233-245 |
| A day's price that stays | `KpfPriceWriteExpiry` (761 bytes) writes it beside the epoch table's attest, tag 22, no owner. It left the live library with the 171 family and has no band | `contracts/KpfPriceWriteExpiry.sil` 1-42; PRINCIPLES' gaps |
| Orders | `KpfOrderPlace` hashes any template; a side behind shows it whole; an order naming a reserve is not cancelled and is refunded by `KpfOrderCancel` only after 90 days unchanged, its end at its expiry being `KpfOrderMatchBehind.end`, typed `byte[201]` | `KpfOrderPlace.sil` 151-162; `KpfOrderCancel.sil` 122-161; `KpfOrderMatchBehind.sil` 280 |

PORTS-LIVE's O1 (three scripts, the built ends serving) does not hold as the code now stands:

1. **A writer's whole liquidation cannot be answered.** Since STEP-LEGS, `KpfBiAnswerClose` is shown a liquidation's
   legs and `require`s them to fold to the root, each of 111 or 129 bytes (`KpfBiAnswerClose.sil` 268-290). A position
   with a 138-byte leg is answered neither way, so its writer disputes every whole liquidation and each lapses with both
   bonds back.
2. **Parts and steps divide by side A's notional** (`KpfBiState.sil` 413-426; `KpfBiAnswerWithdraw.sil` 296-305).
   PORTS-LIVE put the holder at A, whose notional in the row is nothing: every part and step of the writer fails.
3. **The exit ticket reads leg k as 111 or 129 bytes** (`KpfBiState.sil` 251-252): no ticket at the day on a position
   of one option leg.
4. **The built rule "an option leaves by its holder's side alone"** (`KpfStmtAnswerRow.sil` 276-285, the 171 family's)
   answers a writer's liquidation of a position of one leg WRONG.
5. **No script refuses a match that lands after the day.** A script reads lower bounds of the present (an input's
   landing, `tx.daa`), never an upper one (`docs/RESEARCH-UNIFIED-MARGIN.md` 205).
6. **The day's price perishes.** A note of D is written only while an epoch table whose window holds D stands (one
   epoch after D's, two with the roll one epoch back: five to ten minutes), and a citation reads it within the finality
   depth, about twelve hours (`docs/DESIGN-BOND-BEHIND.md` 97-100; `docs/RESEARCH-COMMITTEE-ONCHAIN.md` 183-200).
   Members keep a signature 200 grid times, about 33 minutes (same, 97). A close stated a day after D is answerable only
   from an object written in time, and a window of minutes is one a writer can hold busy (2.8).
7. **Nothing is netted**: one option leg a position, never merged, where the goal's first row nets options with futures.

## 2. The rule

### 2.1 The product

**European, cash-settled in KAS, at the committee's price of the day's grid time.**

- **European.** The committee signs a grid time only when asked (posts on a dispute). An American option needs a price
  at every exercise, at a time the holder picks: a free option on the path, beyond the tolerance's
  (`docs/DESIGN-IR-CORRECTIONS.md` E5). The 171 family decided the same (N53). Before the day a side leaves by selling
  its side or by a close both sign (2.7).
- **Cash, in KAS.** A market is a price the committee signs, not a thing delivered. The payoff is a number of KAS that
  moves between the two margins, as a futures leg's gain does; ends, notes and a reserve's rows are KAS. Delivery into a
  futures leg at K (an option on the perpetual) was weighed: at the day it leaves the same value as cash, and forces a
  leg on a writer that did not ask for one.
- **One price a series**: the committee's of grid time D, read from the day note (2.8). Every series of a market on a
  day reads the same price (the goal's third row).
- **Calls and puts, written and held.** The holder pays the premium once, at the match; a held option asks nothing of
  its holder beyond it.

### 2.2 The series and its book

- **A series** is a market's 201 bytes of terms (`docs/spec/forms.md`, "An order of a market's one book") and `i9(code)
  + i9(K) + i9(D)`: 228 bytes. `code` 3 a call, 5 a put; K above nothing, below the market's limit; D one of its
  market's days. The terms name the committee, so a series stands only on a market of a committee that writes day
  tables (2.8): the new committee. No script can tell a committee's version from its id; the tool refuses a series on
  any other, whose day could never be proved (review R2, N4; S16).
- **A market's days.** D is a grid time at its market's hour of the day: `D mod 864,000 = 36,000 h`, h the first eight
  bytes of the market's id read as a number, modulo 24. 864,000 DAA (a day at ten a second), 36,000 (an hour) and 24
  are library numbers. Markets' days are spread over the day, so no two markets' notes need the same table at the same
  moment unless they share an hour, about one in 24 (review R1, C1); the members know each market's hour without a list.
- **One book a series.** Its orders are the one order form, placed by `KpfOrderPlace` unchanged (it hashes any
  template); the template is the series' hash. No futures match can be shown 201 bytes that hash to a series, so none
  takes its orders; `KpfOrderCancel` serves those naming no reserve as built. Direction 1 buys (the holder), 2 sells
  (the writer); 11 and 12 carry the mark of a merge across markets, as for futures. `price` is the premium a unit.
  `fee` is 0 (2.5). `counterMargin` and `marginCap` keep their meaning, of the series' notional (2.4).
- **The tool** writes a series' 228 bytes in its order's payload (`kpf series 1`), which no script reads, so that the
  Indexer and `book --series` read a series without its file.
- **An order's expiry.** The tool refuses a series' order with no expiry, or with one later than D less a statement's
  life. One naming no reserve is cancelled by its owner's loop at its expiry and refunded by anyone from then
  (`KpfOrderCancel.refund`, as built). One naming a reserve (O3) is ended at its expiry by anyone through the option
  match's own `end` (4.2): `KpfOrderCancel` neither cancels it nor refunds it before 90 days unchanged, and
  `KpfOrderMatchBehind.end` takes 201 bytes only (review R1, M5). No script refuses a match landing after the day
  (1.2, 5): a stale order matched late is its owner's loss, no more than the order (S4).

### 2.3 The option leg (138 bytes)

| Bytes | What |
|---|---|
| 0..33 | `push(market)` |
| 33..66 | `push(committee)`: the market's |
| 66..75, 75..84 | the scale; the price limit, 10^14 sompi a unit at the most (S11) |
| 84..93 | n, the units: 1 to 2,000,000,000 |
| 93..102 | the direction `code + 8 K`: 3 a call side A holds, 4 a call A wrote, 5 a put A holds, 6 a put A wrote (`KpfStmtAnswerRow.sil` 250-260 reads it) |
| 102..111 | the entry: K at the match; after a withdrawal, the price it entered again at |
| 111..120 | D, the day |
| 120..129 | x, the premium a unit the match moved (read by a writer's floor behind a reserve, 4.3; nothing on the 183 form reads it) |
| 129..138 | the holder's line: 0 worthless (the match writes it), 1 exercised (2.6). Changed only by the holder's own withdrawal; 2, entered again at its day, written by every row at or after D on a position of both margins, the only line `drop` takes (decision 216 of `docs/DESIGN-STAKE-CAP.md`) |

With the entry at K, what the leg gained at a price is what it is worth exercised there (at K it is worth nothing), so
the match reads no price and no entry is a free number (N43). The chain of legs is `blake2b(prev + leg)` as for every
leg. A row's second chain carries the tail (111..138) as it is, the line excepted (2.7).

### 2.4 The match, the premium, the counter margins and the bond base

`KpfOrderMatchOption` matches two orders of one series, as `KpfOrderMatch` matches two of a market, and writes a
position of 183 bytes with one option leg. N_s below is the series' notional: (K + x) n for a call, K n for a put, at
the scale.

1. **Side A is the holder** (the buying order's owner, as A is the long order's owner on every book); side B the writer.
   The leg's code is 3 or 5.
2. **The price is the resting order's limit**, between the two limits, as built. **The premium** P = x n at the scale
   (`quoteAt`, rounded down) moves at the match from A's share into B's margin, whole. A's share must hold P: the match
   is refused where it does not, not clamped (review R1, L4).
3. **The writer's own share**, before the premium, is at least the counter margin A's order asks of N_s, and at least
   the maintenance's rate of N_s where A's order asks 0 (L4: checked after the premium, a deep in-the-money write at K
   5, a price of 10 and x 5.1 would start at a due of 1.00 against R of 4.50; checked before it, at 6.05; c).
4. **The counter margins are the built ones** (bytes 121 and 130): A's ask, what B keeps in a withdrawal, is A's order's
   counter margin of N_s, nothing where it asks 0; B's ask, what A keeps, is B's order's counter margin of N_s, nothing
   where it asks 0, and no more than A's `marginCap` of N_s. They are floors and the least of a bond as built, and
   nothing else (review R1, H1). An ask of nothing does not leave R alone as a writer's floor: the floor keeps the
   maintenance's rate of N_s while the option stands (2.6, 4; review R2, N1).
5. **The bond base** is written in the fixed part (2.5): the lesser of B's margin after the premium and A's `marginCap`
   of N_s (0: the maintenance's rate), the most A accepts to stake (review R1, M3). Every statement on the position, and
   its dispute, stakes twice the greatest of the base, the lesser margin and the counter margin asked of the stater, at
   the bond rate, 0.2 KAS at the least (S1). The tool's default `marginCap` for a holder's series order is 1,500 bp,
   which on P183-O (N_s 105) leaves the base at B's 15. The cap is the holder's alone and goes no lower than the
   maintenance's rate (5.25 on P183-O: a bond of 1.05, break-even 0.935 against 0.833; c); the writer names no least
   base, and sees the holder's cap before the match only where it takes the holder's resting order. That is how a
   futures order's counter margins stand too, and it is said so at the order (review R2, L-a).
6. **D** is one of its market's days (2.2), after both orders' landings: an order placed after its day is refused. Both
   orders' fee is 0. The limit is 10^14 or below; K below it; a put's x at most K, a call's at most the limit (L4).
   **Every push byte of the terms** (0, 9, ... 81) is `0x08` (review R1, L3: 2.5).
7. **The position**: the leg (entry K, D, x, line 0), the fixed part with the option mark and the base, the count
   `1 + 1000 m` (m where both orders carry the mark), the births as built.

### 2.5 The position: its mark, and what sits beside an option leg

- **The mark.** An option position's fixed part is `blake2b(push8(38) + push8(base) + terms(90) + push(root))`, as a
  token position's is `push8(35)` first (`docs/DESIGN-TOKEN-LIVE.md`, "As built, T1", decision 1). A built script that
  opens a fixed part from a `form` of any length (`KpfBiState`: `form[0..90] + 0x20 + form[90..]`) would open this one
  only where byte 90 of what it hashes, here the terms' ninth push byte, were `0x20`; the match holds every push byte of
  the terms to `0x08`, so none does (review R1, L3). 36 and 37 are the vault note's and the vault's; 39 is the day
  note's (2.8). The base changes only where the fixed part is written again by an option script: a step scales it as the
  asks (to (N - w) / N, rounded up), a merge sums it (3.4).
- **Why a mark, not the built ends.** An option position's line is R (2.6), not the built notional's. If the built ends
  could open it, one point would have two answer scripts with two verdicts, and the first to land would decide. With
  the mark every point of an option position has one script that can answer it (3.2).
- **Beside futures legs**: legs of 111 bytes of the same two participants, joined by a merge (O2, 3.4). Their rows are
  answered by the built `KpfStmtAnswerRow`, which rebuilds no fixed part; their prices by the option price answer. They
  are netted with the options of their market by R; markets are summed.
- **No holding fee.** A holding fee is a perpetual's; an option's price is its premium, paid once. The match refuses a
  fee and O2's merge refuses a leg of 129 bytes. The switch of the holding fee is off for an option position; the
  switch of the reserve is each side's (4).
- **Beside a token leg: not in these steps.** The token family's mark (35) and this one (38) refuse each other's
  positions. Joining them asks the option ends to count TK in a side's standing as the token ends do and to write the
  vault note's entry; each family's end is near the stack budget (the token's at 208 of 244), so it waits (question 11).

### 2.6 The risk number

For a side s and each market M of the position, with a the price of M's unended rows and r the rate of the test (the
maintenance less the tolerance for a liquidation; more for a close's line, a withdrawal's floor and a step's restore,
as built), **L = a (10,000 - r) / 10,000 rounded down and U = a (10,000 + r) / 10,000 rounded up**, one pair for every
leg of M:

1. **What each unended leg of M gains s from a to P**, P being L or U, by the ends' own arithmetic (`quoteAt`'s floors):
   - a futures leg: its worth at P less at a, signed by its direction;
   - an option s wrote: minus what it is worth exercised at P less at a;
   - an option s holds, along its line: the worthless line adds nothing; the exercised line adds as a futures leg of
     its units would, long for a call and short for a put.
   An ended option (t0 at or after D) adds nothing: its payoff is fixed at D's price and is in the gain. Each sum is one
   sompi a leg less, against s, for the floors between two prices (review R1, L1).
2. **R_s(M)** is the greater of nothing, the loss at L and the loss at U (a loss is minus the sum of 1).
3. **The line's part**: for each unended option s holds, what it is worth exercised at a less its line's worth at a:
   its whole worth exercised on the worthless line (the built "kept whole"); how far it is out of the money on the
   exercised line. Less what the pot cannot pay s and not below nothing, as built.
4. **R_s** is the sum of R_s(M) over the markets and of the lines' parts. A side is liquidated where its due (its margin
   and its whole gain at the rows' prices) is below R_s at the liquidation's rate. **A withdrawal's floor is the
   greatest of R_s at the line's rate, W_s and the counter margin asked of s**, no more than its due, W_s being the
   maintenance's rate of N_s summed over the unended options s wrote (review R1, H1; R2, N1). Without W_s a writer out
   of the money withdraws its premium: P183-O's writer at a price of 9 has R of nothing at the line's rate (U is 9.495)
   and would take all 15, then be liquidated at 9.6 (R 0.32 at 4.5 %) with the option closed at its worth exercised,
   nothing, the holder getting 0.2 of its 5.2; with W_s it keeps 5.25 and takes 9.75 (c). R alone stays the
   liquidation's line.
5. **Near the day** (N68): within T of D, T the position's own statement life (its max delay, its dispute period and
   the longer of that period and `P_PRICE`: 2,500 DAA at the tool's terms, 4,100 with a period of 2,000), a held option
   counts on the worthless line whatever its leg says, so that no hedge that ends by the clock is credited while a
   statement on it can still be pending. A hedged holder's R rises there (a protective put at a price of 9: from 0 to
   9.50, c); its loop adds coins before D - T (8.1; review R1, L6).
6. **One price a market, one a day.** The unended rows of a market's legs carry one price; the ended rows of a market
   and one day carry one price, that day's (2.8); else point 0 is WRONG (the end's answer or the withdrawal's; every
   pair compared, as `KpfBiAnswerCloseLegsBehind` compares markets; review R1, M2). Legs of one market that are not next
   to each other are counted as separate groups: more is asked, never less.

**Why it is safe.** A futures leg is a line; a written option, seen by its writer, is concave; a held option along a
fixed line is a line at or below its payoff at every price. So what s is credited with is concave in the price and lies
at or below what it holds, and its least over [L, U] is at L or U. Every leg is priced at the same L and U, which lie
outside the move a (1 - r) to a (1 + r), and each sum is rounded against s, so R_s is never below what a move of r can
take from s by the ends' arithmetic. The first writing priced futures at the exact rate and options at the rounded
prices, and fell short by up to 18,911 sompi in 387 of 20,000 random groups (review R1, L1); this writing in none (c,
below). The line is fixed in the leg and set by the holder's own statement, so no liquidator chooses it (N80), and R is
continuous in the price, with no cliff at the strike (N69). Each market is taken to move its own worst way, as the
built rule sums notionals.

**Futures alone** (review R1, L2): R is never below the built rule and above it by less than a sompi a unit (the
rounding of L and U, and a sompi a leg): in 5,000 random books of one to six legs of one direction, above it in all, by
43,832 sompi at the most (c). Where a market has legs both ways R nets them and asks less (in 5,000 of 5,000 with an
opposite leg), which the built gross rule does not.

**What it asks** (c; r 5 %, ten units; the gross column is the built notional and "kept whole"):

| Position | Side | Price | Gross | R, worthless line | R, exercised line |
|---|---|---|---|---|---|
| P183-O: a call written at 10 | B, the writer | 9; 9.6; 10; 11 | 4.50; 4.80; 5.00; 5.50 | 0; 0.80; 5.00; 5.50 | |
| A long 10 at 10, and A wrote a call at 11 | A | 10; 11.5 | 10.00; 11.50 | 5.00; 0.75 | |
| the same | B, short and holding the call | 10; 11.5 | 5.00; 10.75 | 5.00; 10.75 | 10.00; 0 |
| A long 10 at 10, and A holds a put at 9.5 | A | 9; 10; 11 | 9.50; 5.00; 5.50 | 9.50; 5.00; 5.50 | 0; 5.00; 15.00 |

R is what a side is liquidated at, and its floor where W_s and the counter margins asked of it are below R (4 above: a
series' order that asks 0 writes no counter margin, 2.4, but W_s stays while the option stands). The holder's loop sets
the line that asks less by a withdrawal of its own, of no amount where it takes nothing out (a protective put:
exercised below its strike, worthless well above it).

**The model** (c): 20,000 random groups of one to six legs (futures both ways, options written and held on either line,
strikes from half to one and a half times the price, prices of 10^6 to 10^10 sompi a unit): R never below the worst
loss over the move found on 401 prices and every strike and its neighbours; 3,000 more at prices of 2,000 to 40,000
sompi a unit, against every integer price of the move: never below. The review's case (long 2 x 10^9 futures, wrote
10^9 calls at 900, prices of 1,001 to 1,033 sompi a unit): R 460 or 470 KAS against a worst of 450 or 460 (the first
writing: 440.9 at 1,001).

### 2.7 Statements on an option position

| Kind | Before D | At or after D |
|---|---|---|
| 2, a withdrawal (every leg entered again at its row's price, the gain moved between the margins), of an amount or of none | yes; of no amount, a mark or the holder's change of its line (in the holder's own only) | yes; ended options leave by it (the chain passes them by, their payoff in the gain, the count less them) |
| 2, a part that cuts an option leg | WRONG at its row: an exercise before the day | WRONG at its row: it counts in no notional, and the cut would scale the asks and the base by it (review SP-4, decision 279 of `docs/DESIGN-SPLIT.md`) |
| 2, a part that cuts a futures leg | yes; the side tested as it stays (R of what stays: N65) | yes |
| 3, a step (the other side's key; the side below its line) | yes: the least u that restores, R after the cut; options cut close at their worth exercised, and the holder loses their time value (told at the match) | futures legs only |
| 3, a whole liquidation | only where no step of any leg restores (below) | the same |
| 4, a close | WRONG at the row of every unended option (an exercise before the day), but a close of a side behind a called writer's reserve (O3b, below) | yes: each ended option at its day's price, every other leg at t0 |
| a close by both (`KpfBiCloseBoth`) | yes: an early close at any split both sign (an option sold back, N61) | yes |
| a side sold (`KpfOfferTakeBilateral`, `KpfBiHandOver`; `position exit --at`) | yes: how a side leaves before its day | yes |

- **The day's rule is a row's**, as PORTS-LIVE chose: the option row's answer is shown the kind and t0, and a close or a
  part before D is a wrong row, which the other side's loop disputes. The state script is shown no leg (`form`, the
  terms and the root); showing every leg to every statement costs more than the row's rule (PORTS-LIVE question 5:
  about 9,600 bytes more at four times).
- **The one exception, and its mark** (review R1, H2). Under a call of a writer's reserve, anyone closes a side behind
  it, as built for futures (O3b). The row's answer takes a close before D only where `said` carries the called mark:
  its 16..24, the leg an end names (1 of one leg, 0 of several), 1,000 more. Only `KpfBiStateOptionBehind` writes it,
  and only where it is shown that reserve called behind the side closed; `KpfBiStateOption` and the 249 state otherwise
  refuse 16..24 above 1; the option ends read it less the 1,000. The built row answer, which answers the futures rows of
  an option position, finds no row of that index and, the field not being nothing, reads no cut: it answers them as of
  an end of several. (`said`'s 100..108 would not serve: of an end of one leg they hold the leg's price limit.) A close
  by a key of neither side through a ticket, or a friend's key, is therefore WRONG before D like any other.
- **A whole liquidation's refusal** (review R1, M1). With a hedge R is not monotone in a cut: on the review's position
  (B wrote 10 calls at 10 and is long 5 futures; a price of 11; B's due 2.00 against R 2.475 at 4.5 %) the deepest
  steps do not restore (nine calls: 1.505 against 2.42; four futures: 1.78 against 5.445), but cuts of two to seven
  calls do (two: 1.89 against 1.815, fee 0.11) (c). So the whole is WRONG where any u of any leg restores, and the
  companion tries, for each leg, the least cut, the deepest, and the cuts either side of each corner of R and of the fee
  in u (where the losses at L and at U are equal, where either is nothing, where the fee meets its least or the
  whole's): on the review's position it finds two, four, five and six calls; over 18,829 random sides below their line,
  a step restored in 16,014 and the search missed none (c). It is exact where it finds one (each candidate is tested
  whole), so it never refuses a whole liquidation that no step could replace.
- **A step's least.** u restores and u - 1 does not, as built; the u that restore form a run (the due less the fee less
  R is concave in u, to the floors), so the least is one number.
- **The stater's margin on the cut** (review R1, L5). A step pays its stater its own margin on the cut units, f = its
  margin x w / N as built, **no more than its due less its own R after the cut**, not below nothing. Without the cap a
  stater that holds an option kept whole is paid out of what keeps it whole: A long 10 futures and holding 10 calls at
  8.5 (a price of 10), due 20.505 against R 20.500, stepping 4 futures of B's would be paid 4.101 and left 16.404
  against 18.300; capped, it is paid 2.205 and stands at 18.300 (c).
- **Who closes at the day**: either side's own close, its loop's job at the first grid time at or after D; or anyone
  through the side's ticket whose time is D (`after`, `docs/DESIGN-EXIT-ONE.md` 2.1, 2.3), paid the ticket's fee out of
  the side's own share. **A ticket that names an option leg has `after` at or after that leg's day**, which the option
  state scripts hold (the leg is shown in `xn`, its day is bound by `h`, which they rebuild; `KpfOfferPlaceBilateral`
  does not read `h`, so the binding is theirs: review R1, H2). A level on an option leg is refused, since it would fire
  before the day. A level on a futures leg of a position that holds an unended option fires a part only: one that
  keeps nothing would fire a close, WRONG before the day. The tool refuses to place such a level, and an Executor's loop
  judges a ticket's statement by the day's rule before it states it, as it judges any, since a close it stated before
  D would cost it its bond (8.1; review R2, L-d).
- **After the day** an option leg asks no maintenance and keeps nothing whole: its payoff is final and in the gain. A
  position whose legs have all ended takes no part (its notional is nothing): it is closed whole.
- **A side's exit before the day** is its sale (`position exit --at`) or a close both sign; `position exit --now` is
  refused before the day, and says so.

### 2.8 The day's price

1. **Members post at their markets' hours, unasked.** At each grid time that is the day of a market it serves (2.2), a
   member's loop posts its kept signature of that market and time on chain (`kpf-post-1`,
   `docs/RESEARCH-COMMITTEE-ONCHAIN.md` 2.1), as it posts on a dispute, and keeps it until a day note of it stands.
2. **The day table** (`KpfDayTable`, of the committee; review R1, C1). The roll that writes the epoch tables of an epoch
   holding a day-hour time D (or the roll of the epoch after it, the roll one epoch back) writes beside them one day
   table: the epoch's members, weights and quorum, **its window D alone**, **retired by anyone only thirty days after
   D** (25,920,000 DAA, a number of the committee). One a day-hour: 24 a day, 720 standing, each holding what an epoch
   table holds (1 KAS, back to the roll's key at its retire). It is a change of the committee's roll and new scripts of
   its family: a new committee, as the roll one epoch back was (`docs/RESEARCH-COMMITTEE-ONCHAIN.md` 10). Anyone rolls;
   a committee rolled by nobody for two epochs across D leaves D without a table, so each side's loop rolls in D's epoch
   where no roll has (8.1; review R2, L-c).
3. **The day note** (`KpfDayNote`, of the committee; review R2, N3): **written by the day table itself**, at every spend
   of its `attest` (which takes nothing else), as an output under the committee's own id: a committee script sees an
   output's script and value but not its covenant id, so a note it only asked to stand beside it could be written under
   any genesis, or none, and its coin taken back. Its state, with the band as `KpfPriceWrite` writes it:
   `blake2b(push8(39) + push(committee) + push(market) + push8(D) + push8(p) + push8(spread) + push8(lo) + push8(hi))`;
   it holds 1 KAS (as the vault note holds, for its storage mass: TOKEN-LIVE S6), has no owner, and leaves its place
   only written again as it was (`read`, which the price answer spends beside it) or beside a second of the same state
   (`copy`, anyone's, so that two answers in one block each read one). An answer holds it by the leg's committee id
   (33..66) and its script: no note under another id is read. No epoch table writes one.
4. **Holding it busy.** A day table is one output; a writer that wants no note of D can chain spends of it (about 600
   every ten minutes, review R1), but every spend writes a day note of a market whose day is D, signed by its quorum and
   holding 1 KAS under the committee's id for good: a market alone at its hour cannot be held at all, and one that
   shares its hour is held only by writing the others' notes, 2.6 million KAS of them in thirty days (2,592,000 sends;
   c), and fees. The epoch tables' window of the first writing was held for 3.6 to 7.2 KAS of fees.
5. **Its signers stay chargeable while it lives** (review R2, N2). A signature says no time of signing; a stake leaves
   `exitDaa` after the last epoch its member sat in (72,000 DAA, two hours, as built). So a quorum of D's members gone
   for two hours could sign another price of D with nothing to lose and spend the day table for a second note, under
   which a statement right by the first is WRONG, and the first answer to land decides. **The new committee's `exitDaa`
   is the day table's life and two epochs at the least, 25,926,000 DAA**, for a member that leaves and for one whose
   seat is taken alike (both leave by `KpfExit` at `exitDaa`), and its roll writes no day table that would outlive it: a
   second price of D is then two prices of one time from stakes still under the committee, which `member forfeit`
   charges. Told to members: a seat binds its stake thirty days past its last epoch.
6. **Who writes it**: any loop that holds an option of that market and day, and any member's, whichever first sees the
   quorum's posts, by spending the day table. Two honest notes of one day may stand; no price is RIGHT by one and WRONG
   by the other (the band's rule, `docs/spec/forms.md`, "A price point and its note").
7. **The answer of an ended price** (point 2i of an option row stated at or after D) is by the day note, shown and
   written again in the answer's transaction: a stater of either side's key held to the spread in its favour (by the
   code) and to g against it, a stranger to the spread both ways, as built. An unended option's price (a liquidation
   before the day) is answered by a citation of the statement's own time, as any price.
8. **Where no day note stands** (the members holding the quorum silent for the day table's thirty days), no ended price
   of that day can be answered: a loser disputes every close, and each lapses with both bonds back. **No rule ends the
   option worthless**: that pays the writer the whole payoff for a silence, which the first writing's fallback did and
   which made holding the table worth its cost (review R1, C1). The ways out are a close both sign and the sale of a
   side; the committee's general fallback for a silence, when built ("no price since S",
   `docs/DESIGN-COMMITTEE-LIMITS.md` 3a), is to unwind an option leg (its premium back to its holder, each side its
   margin otherwise as it stands), so that a silence pays neither side the payoff (question 7). **A fallback day** (the
   next day's price where none of D was written) was weighed and refused: no script can show that a day note of D does
   not exist, so a stater could state the later price while D's stands, and two answers would race.

## 3. The 183 form (steps O1 and O2)

### 3.1 Scripts (O1)

| Script (new) | From (bytes, m) | What it adds | Mine | Four times |
|---|---|---|---|---|
| `KpfOrderMatchOption` | `KpfOrderMatch` 3,022 | the series' 228 bytes; A the holder; the premium out of A's share (refused where short) into B's margin; B's share before it at least A's counter margin of N_s; the asks of 2.4, nothing for 0; the base, capped by A's `marginCap`; D a day of the market's hour, after both landings; no fee; the limit, K and x bounded; the terms' push bytes; the 138-byte leg; the mark | 3,820 | 6,222 |
| `KpfBiStateOption` | `KpfBiState` 3,858 | the mark and the base; N the greater of the two notionals (parts, steps); a withdrawal of no amount; f no more than the proportional (its cap held by the answer); the called mark refused; a ticket naming a leg of 111 or 138 bytes, `after` at or after an option leg's day; the bond of 2.4, 5 | 4,350 | 5,858 |
| `KpfBiAnswerRowOption` | `KpfStmtAnswerRow` 2,871 | a 138-byte leg; the option arithmetic without the 171 rule of the holder's side alone; the day's rules, the called mark's exception; an ended row (no notional, nothing kept whole); the tail in the second chain, the line changed only in the holder's own withdrawal (the moving part shown) | 3,520 | 5,471 |
| `KpfBiAnswerPriceOption` | `KpfBiAnswerPrice` 1,764 | the mark and the base; legs of 111 or 138 bytes; the favour by the code; an ended row by the day note, held by the leg's committee id; a moving part of 183 or 249 bytes (O3) | 2,510 | 4,764 |
| `KpfBiRiskOption` | an answer's head of `KpfBiAnswerClose`, about 1,000 | the companion (review R1, M4): shown the statement and the legs, held to the root and the rows; one price a market and a day; R of both sides at both rates; W of both sides (R2, N1); of a cut, the stepped side's R after u and u - 1 and the stater's after u; of a whole liquidation, the search of 2.7; of 183 or 249 bytes. Writes nothing: its head holds the change's hash and those numbers, which the ends read and hold, as a citation's head is read | 5,250 | 18,000 |
| `KpfBiAnswerCloseOption` | `KpfBiAnswerClose` 4,077 | the mark and the base; the companion's head in place of the notional and the whole's refusal; ended options; the fee on the greater gross notional | 3,900 | 5,277 |
| `KpfBiAnswerWithdrawOption` | `KpfBiAnswerWithdraw` 3,858 | the mark and the base; the floor of R, W and the ask, and the other side's line, by the companion's head; a withdrawal of no amount; a part of an option leg only from D; a step's least u; f capped | 4,250 | 5,458 |
| **O1, the library** | | seven new; no built script of the library changes | **27,600** | **51,050** |
| `KpfDayTable` (the committee's) | `KpfEpochTable` 3,249 | a window of one time; its attest writing the day note under the committee's id, in its state's form; its retire thirty days after D | 3,700 | 5,049 |
| `KpfDayNote` (the committee's) | new | the day note: `read` (written again as it was) and `copy`; no owner, no retire | 450 | 1,800 |
| `KpfCommittee.roll` (changed) | `KpfCommittee` 16,796 | the day table of each day-hour time of its epoch, or of the epoch before it, only where `exitDaa` outlasts it; `exitDaa` of 25,926,000 a parameter of the new committee's genesis | +350 | +1,400 |

**Stacks and bytes** (e): the review judged the first writing's two ends 1.5 to 2 times low, each computing R three
times or more (review R1, M4). Here R is computed once, by the companion, and the ends stay near the built ones (121
and 122 of 244: LAYOUT-W3 8): the doubt is the companion, a loop of six legs with eight running sums and the search's
second loop, written from nothing (planned at four times its estimate). An answer that needs R carries the companion in
its transaction: about 5 kB more in a disputed end.

### 3.2 Which built scripts take an option position

- **Refuse it** (they rebuild an unmarked fixed part, or open legs of 111 or 129 bytes alone): `KpfBiState`,
  `KpfBiAnswerClose`, `KpfBiAnswerWithdraw`, the price answers, the merges and nets, every script of the 249 form, the
  token family. Shown by review R1, with the condition of L3 that the match now holds.
- **Cannot open its option row**: `KpfStmtAnswerRow` (typed 111) and `KpfBiAnswerRowHoldingFee` (129: why the leg is not
  129 bytes, LAYOUT-W3 6.1).
- **Answer its futures rows**: `KpfStmtAnswerRow`, which rebuilds no fixed part. Wanted: a futures row has one answer
  whatever position it is in, and one price a market is held by the end, not by the row, so no row has two verdicts.
- **Take it, the fixed part unopened**: `KpfBiDeposit` (an addition), `KpfBiCloseBoth` (both sign),
  `KpfBiHandOver` and `KpfOfferTakeBilateral` (a side sold with its option), as they take a token position
  (TOKEN-LIVE 2.5), and `KpfOfferPlaceBilateral` (an offer, a ticket), which reads no `h` (review R1). Wanted.
- **Take it by its hash**: `KpfStmtDisputePoint`, `KpfStmtApply`, `KpfStmtVoid` (shown a marked fixed part, as for a
  token statement).

### 3.3 P183-O (c)

At the day (A brought 5.2, B 10; B's margin 15 after the premium; the base 15, A's cap of 1,500 bp of N_s being 15.75):

| D's price | A's due | A's net | B's due | B's net |
|---|---|---|---|---|
| 9 | 0.20 | -5.00 | 15.00 | +5.00 |
| 10.5 | 5.20 | 0 | 10.00 | 0 |
| 11 | 10.20 | +5.00 | 5.00 | -5.00 |
| 11.5 and above | 15.20 | +10.00 | 0 | -10.00 |

**Before the day**: B's R at the liquidation's 4.5 % is nothing at 9 (gross 4.05), 0.32 at 9.6 (4.32), 4.50 at 10 and
4.95 at 11 (from the strike up, as gross). B is below its line (5.5 %) from 10.9005 and liquidated from 11.0048.
**A step at 11.1**: B's due 4.00 against R 4.995; the least step that restores cuts four units (the fee 0.222; B's due
after it 3.778 against R of six units at 5.5 %, 3.663; at three units 3.834 against 4.274). The four units close at
their worth exercised, 1.1 each; A, the stater, is paid its margin on them, 4.48 (below its surplus after the cut,
4.60: its due 11.20 less the six calls' worth kept whole, 6.60), with the fee. **A gap**: at a day's price of 12, A is
paid B's 15, not 20, as a gap on every position of the 183 form.

### 3.4 Merges (O2)

`KpfBiMergeOption`, from `KpfBiMerge` (2,559 bytes, m): legs of 111 or 138 bytes and no fee leg; the mark written; the
counts summed, the bases summed; **the counter margins summed by a merge of one key or of none, as built, and each the
greater of the two by a merge both sign** (each side then agrees to net what it asked of the other); the built merge's
rules of signatures, parity and cooldowns; across markets only where both positions carry the mark (the founder's
decision 2 of 3 December 2026). **3,200 bytes by my reading, 5,119 at four times.** No net is needed: R sets a market's
legs against each other without setting them off. **Legs of one market and one committee are netted**; the futures
positions an option position merges with must be of a market of the new committee (2.2), so before O2 the futures
markets that options stand on move to it (10; review R2, N4). As built: four scripts, the merge (with the drop of an ended
option), a companion of several legs and its two ends, five legs at the most (decision 58).

A merge never puts a side below its line where it stood in both positions: R of the sum is at most the sum of the R's
(the greater of two sums is at most the sum of the greater of each), and the margins add. **What it gives** (2.6's
table; c): the covered call (A long 10 futures at 10, wrote 10 calls at 11, x 0.5) is liquidated at 5 KAS against
10, and keeps 5.75, W_A of N_s 115, against the 10.75 of the asks summed (the futures position's 5 and the call's 5.75);
at a price of 11.5 its R is 1.325 at the line's rate and it still keeps 5.75 (review R1, H1; R2, N1). A merge of one
key leaves the counter margins summed and so keeps more.

## 4. The 249 form (step O3)

### 4.1 The cells, and what the reserve does or refuses

| Cell | Built in | What the reserve does |
|---|---|---|
| The holder behind its reserve, the writer in the position | O3a | Nothing at entry: the owner's order pays the premium out of its own coins and the reserve is not spent; it takes no row (it backs nothing). At the end the payoff comes into it as coins (a note of no legs) |
| The writer behind its reserve, the holder in the position | O3b | Takes a row of the series (LAYOUT-W3's key), its floor and gate counting the written option; receives the premium; pays the payoff by the end's note, the leg's floor at once and the rest as any note; the holder in the position marks its gain out of it near the floor |
| Both behind | not now | |

**What the reserve refuses, in every cell**: a stated price (it takes none, as built: all it counts of an option is
counted without one); netting an option row with a futures row of its market (its rows are counted apart, price-free;
a reserve backs four rows, markets and series together); a held option as margin for its other rows; a premium paid out
of it for a held option (the premium is the order's coins, so no premium overpaid leaves a reserve).

### 4.2 O3a: the holder behind its reserve

- **The match** (`KpfOrderMatchBehindOption`): the holder's order names its reserve and holds the premium for its units
  beside `BEHIND_LEAST`; the position of 249 bytes names that reserve at A; the premium moves into B's margin. The
  reserve is not spent: it owes nothing and risks nothing, so neither the rest nor the quiet of the exposure rule
  applies. **Its `end`**: a series' order that names a reserve is ended by anyone from its expiry, its coins to its
  owner, as `KpfOrderMatchBehind.end` ends a market's (review R1, M5), and by its owner's signature before that: at any
  time for a holder's order (O3a: no reserve is spent, so no exposure rule holds it firm), and for a writer's order
  from the end of the minute and more the exposure rule keeps it open to anyone (O3b) (review R2, L-b).
- **The end** (`KpfBiAnswerCloseOptionBehind`): the writer in the position is measured by R with its whole gain (RE-2),
  liquidated by the holder's key, closes by its own from the day; the holder behind is never liquidated and closes from
  the day. Its note brings what the writer pays (the payoff, a liquidation's fee) into the holder's reserve as coins: a
  note of no legs, root 32 zero bytes, applied as built. It asks nothing: a held option entered at its strike and never
  marked behind gains nothing below zero.
- **Withdrawals and steps** (`KpfBiAnswerWithdrawOptionBehind`): the writer's, by R, as on the 183 form. No mark of the
  holder behind: its gain is held by the writer's margin in the position, as on the 183 form.
- **The statement** (`KpfBiStateOptionBehind`): the mark and the base on 249 bytes, one to four legs; N the greater
  notional; the holder's note of no legs; the called mark of 2.7, written only where shown the writer's reserve called.
- **The reserve named is not read.** A match cannot read a reserve without spending it, so nothing holds that the
  reserve the holder's order names is its owner's. A holder that names another's reserve gives its payoff to that
  reserve: its own loss, never another's (the reserve is asked nothing). The tool names only the order owner's own.

### 4.3 O3b: the writer behind its reserve

- **The take** (`KpfResTakeOption`): the series' row (market, D, code, K). A written call is a short row of n entered at
  K and a written put a long row of n at K, so that the owner's withdrawal (`KpfResWithdrawBilateral`, unchanged)
  keeps exactly the most it can owe, (limit - K) n and K n. Its floor is the maintenance, 5 % at the least, of
  (K + x) n for a call and K n for a put: at K alone 50,026 of 200,000 random written calls passed the floor in a 5 %
  move, at K + x none (PORTS-LIVE 1.4). The gate counts the leg's row at the same; the other rows' part of the gate
  reads a row's entries (K n for a written call), the premium in the reserve covering the difference; the premium comes
  into the reserve, counted as coins the transaction brings.
- **The payer** (`KpfResApplyLeftOption`): a written option that leaves, by its series' row; its floor paid at once,
  called or not; the rest as any note.
- **The mark** (`KpfBiAnswerWithdrawOptionBehind`, `KpfBiApplyWithdrawOptionBehind`): the holder in the position marks
  the option's worth exercised out of the writer's reserve where its gain nears the leg's floor (the loop's trigger, as
  for a holding fee), by a withdrawal of no amount. The leg enters again at the mark's price, the row's entries and F
  with it. What the holder banks stays kept whole by its line, so it leaves the position no sooner than the day.
- **A call of the writer's reserve**: anyone closes the option at its worth exercised before its day, the reserve shown
  (N48: its worth beyond that is lost to the holder, which has paid the premium; told at the match). The state writes
  the called mark only then (2.7), and the row's answer takes a close before D by that mark alone.
- **The exposure rule.** The writer's order stands a minute in the clear before its take, open to anyone first, as
  built. An order that writes far below an option's value moves the reserve's capital to whoever takes it; for a future
  the market's price shows that, for an option only a value does. So O3b waits for a taker that values options: the
  tool's `buy` and the loop's taker reading a realized volatility from the market's own price log (O0), and taking a
  writer's order behind a reserve that is below its value by more than a margin. A held option needs none of this (O3a).

### 4.4 Scripts (O3)

| Script (new) | From (bytes, m) | Step | What it adds | Mine | Four times |
|---|---|---|---|---|---|
| `KpfOrderMatchBehindOption` | `KpfOrderMatchBehind` 4,594 | O3a | O1's match on 249 bytes; the holder behind paying from its order, no take; the writer behind through `KpfResTakeOption`; `end` of a series' order naming a reserve, by anyone from its expiry and by its owner before it | 5,700 | 8,994 |
| `KpfBiStateOptionBehind` | `KpfBiStateLegsBehind` 4,577 | O3a | the mark and the base on 249 bytes; N the greater notional; the holder's note of no legs; the called mark where shown the writer's reserve called | 5,100 | 6,657 |
| `KpfBiAnswerCloseOptionBehind` | `KpfBiAnswerCloseLegsBehind` 5,204 | O3a | the companion's R for the side in the position with its whole gain; the note's coins and ask; ended options | 5,600 | 6,804 |
| `KpfBiAnswerWithdrawOptionBehind` | `KpfBiAnswerWithdrawBehind` 4,322 | O3a | the writer in the position by the companion's R; the holder's mark in the position (O3b) | 4,900 | 6,642 |
| `KpfResTakeOption` | `KpfResTakeLeg` 3,771 | O3b | the series' row; the floor and the gate by the code; the premium in | 4,400 | 6,287 |
| `KpfBiApplyWithdrawOptionBehind` | `KpfBiApplyWithdrawBehind` 6,678 | O3b | the holder's mark applied out of the writer's reserve | 7,300 | 9,166 |
| `KpfResApplyLeftOption` | `KpfResApplyLeftBilateral` 4,760 | O3b | a written option leaving its reserve | 5,300 | 6,920 |
| **O3** | | | seven new; O1's row and price answers and the companion serve both forms, as the committee's day note does; `KpfResWithdrawBilateral` unchanged | **38,300** | **51,470** |

## 5. With the rest

- **Marks** (`docs/DESIGN-MARK-LIVE.md`). On the 183 form an option position's mark is the option family's withdrawal,
  of no amount where nothing leaves: every leg entered again at its row's price, so an option's gain moves into the
  holder's margin and stays kept whole there by its line until the day. On the 249 form, the holder's mark out of a
  writer's reserve (O3b).
- **Exits and tickets** (`docs/DESIGN-EXIT-ONE.md`): as 2.7. "Close and sell are one" holds: before its day an option
  side's way out is its sale.
- **Steps** (the goal's fifth row): a writer in trouble is cut a few units at a time, each at its worth exercised; a
  whole liquidation only where no step of any leg restores.
- **Hand-overs, offers, additions, a close by both**: the built scripts take an option position (3.2).
- **The holding fee**: none on an option leg; no fee leg in an option position (2.5).
- **Token legs**: not beside an option leg in these steps (2.5, question 11).
- **The Indexer**: series from orders' payloads, option positions, day notes and day tables; `book --series`.

## 6. Safety

**S1, the bond** (review R1, H1 and M3). A lie at the day moves at most the writer's margin, which holds the holder's
payoff, whichever side lies. A holder brings its premium and little else, so the built bond (twice the lesser margin,
or the counter margin asked of the stater) would stake almost nothing. Every statement on an option position, and its
dispute, stakes twice the base at the bond rate where that is the greatest (2.4, 5): 3 KAS on P183-O whichever side
states, break-even 0.833 against 0.986 at the least (PORTS-LIVE 1.5, c). The base is written at the match, scaled down
by a step and summed by a merge, so nothing either side adds later moves it: a writer that adds margin raises no bond
its holder must post to dispute it. At the match the writer raises it only to the holder's cap: on the review's deep
out-of-the-money call (K 20, a price of 10, x 0.01, n 1,000: a premium of 10 KAS) a writer's 1,010.5 makes a bond of
202 KAS under the tool's default cap of 1,500 bp (3,001.5); a holder that will not post that much sets its cap lower,
as low as the maintenance's rate of N_s. The cap is the holder's alone: on P183-O a cap of 0 makes the base 5.25, the
bond 1.05 and the break-even 0.935 (c); the writer names no least, and sees the cap before the match only where it
takes the holder's order, as with a futures order's counter margins (review R2, L-a). The counter margins stay floors
and nothing more: the holder's floor is its R and what the writer asked of it, so it withdraws its least and changes its
line; the writer's keeps W besides (S17).

**S2, the day's evidence** (review R1, C1; R2, N2 and N3). A day note is written by a day table that serves D alone for
thirty days and writes a note under the committee's id at every spend (2.8): denying it means writing other markets'
notes of the same hour, 1 KAS each kept for good, 2.6 million KAS in thirty days (c), and is impossible for a market
alone at its hour. Its signers' stakes stay under the committee as long as it lives, so a second price of D is charged.
Members post at their markets' hours and each side's loop writes the note, and rolls where nobody has. Where no note
stands, the position waits for a close both sign; no rule pays a side for a silence (2.8, 8). How often a note is
written in its first minutes on a node is O0's first measure.

**S3, an exercise before the day.** A close, or a part that cuts an option, stated before D is WRONG at the option row,
which the other side's loop disputes (2.7), whoever states it, through a ticket or not; the one exception is a called
writer's reserve, by a mark only its state writes (S14). Undisputed, a wrong statement stands, as every unwatched lie
does on these forms (`docs/DESIGN-WHOLE.md` 2.6). Either lie moves the option's time value at most: a holder's early
exercise takes from the writer the right to exercise early, a writer's early close takes the time value from the
holder.

**S4, a stale order after the day.** No script refuses a match landing after D (1.2, 5). Every series' order carries an
expiry before D (the tool); one naming no reserve is cancelled by its owner's loop then and refunded by anyone from
then, as built; one naming a reserve is ended by anyone from then through the option match's `end` (M5). What a late
match takes is bounded by the order's own units and limit, and only its owner loses.

**S5, a gap.** A writer's R covers a move of the rate. A jump beyond it pays the holder the writer's margin and no more,
as a gap does on every position of the 183 form (3.3: at 12, 15 paid of 20 owed).

**S6, a step closes time value.** A writer's step closes the cut options at their worth exercised; their time value is
the holder's loss, as a call closes them under a writer's reserve (N48). Told at the match. A whole liquidation is
refused while any step of any leg restores (2.7, M1).

**S7, R.** Safe by concavity, lines below payoffs, every leg at one pair of prices outside the move and each sum rounded
against the side (2.6, L1); never below the built rule for futures and above it by less than a sompi a unit (L2);
markets summed; the tolerance by the test's rate as built. The model of 2.6 and the engine's test of 9.

**S8, the line.** Fixed in the leg, changed only by the holder's own withdrawal, of no amount where nothing leaves (the
row's answer is shown the moving part and holds it). A liquidator states the line the leg says, and within T of the day
the worthless line holds whatever the leg says (N68, N80).

**S9, one answer a point.** The mark keeps the built ends, price answers and merges off; the option row is opened only
by the option row's answer; a futures row only by the built row answer; the one-price rules only by the end. No point of
an option position has two answer scripts that disagree (the engine's test of 9).

**S10, the premium's price.** O1 and O2: the two orders' own, as any match's price; no reserve is spent. O3a: the
holder's order pays out of its own coins; no reserve is spent. O3b: the exposure rule, with the taker's value (4.3).

**S11, 64 bits.** A market of options has a limit of 10^14 sompi a unit or below (as a market of fee legs): a price
times 10,000 stays below 2^63, and every worth is `quoteAt`'s, which passes no product past 64 bits.

**S12, a hedge whose writer is stepped.** In a merged position, B's step can cut a put that A holds against its long.
A is paid the cut puts' worth exercised and then may be asked more by R; the step's answer tests the stepped side, and
of the stater only that it stands after the cut with f paid (2.7, L5), so A may be below its line after the cut where it
was paid nothing of the hedge's loss, and is then liquidated or stepped in turn, at stated prices, nobody unpaid while
the margins hold. Said at the merge.

**S13, a lying quorum at the day** signs a false price of D: as any lie of the quorum (`docs/THREAT_MODEL-WHOLE.md`
TW14), bounded by what the committee's stake and limits bound (`docs/DESIGN-COMMITTEE-LIMITS.md`). One day's price
settles every series of a market on that day, so the day is a lie's best time: the members' forfeit of two prices of one
time (`member forfeit`, built) is its check.

**S14, the called mark** (review R1, H2). The first writing let the shared row answer take any close before D by a key
of neither side, for the 249 form's call; a writer could then place a ticket on its own side with `after` now and have
a friend's key close an at-the-money call before its day (the holder paying 5 of premium for 0.2 back). Now the
exception opens only on `said`'s called mark, which only the 249 state writes and only shown the called reserve, and
every ticket naming an option leg has `after` at or after its day.

**S15, the stater's margin on the cut** (review R1, L5): capped at the stater's surplus after the cut (2.7), so a step
never leaves its stater below its line by what it was paid.

**S16, the committee of a series** (review R2, N4). The terms name the committee; a series on a committee that writes no
day tables could never prove its day, and no script can tell a committee's version from its id. The tool refuses such
a series, and the futures markets options stand on move to the new committee before O2 (10): a leg's market and
committee together make the market R nets.

**S17, the writer's floor** (review R2, N1). R covers a move of the rate and nothing of an option's worth beyond it, so
a writer far out of the money at R alone could withdraw its premium and leave the holder an option that a liquidation
then closes at nothing. W, the maintenance's rate of what it wrote, stays in its floor until the option ends (2.6, 4).

## 7. Economics

- **Who pays what.** The holder pays the premium, a price the two orders agree at the match; it gets the payoff at the
  day. The writer is paid the premium and pays the payoff. Bonds are returned; an Executor's close through a ticket is
  paid the ticket's fee out of the side's share. Nobody is paid for a role (principle 5).
- **Capital.** The writer is liquidated at R, about 5.5 % of the underlying's notional at the money and nothing far out
  of it (2.6), and keeps in a withdrawal the greatest of R, W (5 % of N_s: 5.25 on P183-O) and what the holder's order
  asked of it (review R2, N1); the holder locks its premium and a least, and posts a bond in coins when it states or
  disputes, at most twice its cap at the bond rate (S1; review R1, M3). Merged with futures of its market (O2), a
  covered call is liquidated at 5 against 10 and keeps 5.75 against 10.75 (3.4).
- **The members** (review R2, N2): a seat of the new committee binds its stake thirty days and two epochs past its
  last epoch, not two hours.
- **Sizes against the measure** (1 kB reasonable, over 3 kB large; e, from the measured futures path,
  `docs/DESIGN-OPEN.md` "Why paper first", and the token's, TOKEN-LIVE "As built, T1"): a match about 5.1 kB (futures
  4.4, m); a close stated about 5.7 kB (a futures close about 5.4, e: its script and about 1.5 kB); the apply 2.7 kB (m,
  as built); the end answered about 10 kB with its companion; an ended price answered from the day note about 4 kB, an
  unended one with a citation about 8.6 kB (the token's, m); a day note written by its day table about 6 kB
  (`KpfPriceWrite`'s note 5.8 to 6.1, m). Every one is above 1 kB and most above 3 kB, as is every operation of the live
  forms: the measure is matter H, left by decision to the last phase. An option's undisputed life (match, close, apply)
  is about 13.5 kB against a futures position's 12.5: about 8 % more.
- **Fees** (e, at the relay floor, 100 sompi a gram): about 0.01 KAS an operation; about 0.03 KAS an undisputed option.
- **The committee** (c): one post a member a market a day, 0.0018 to 0.0036 KAS each
  (`docs/RESEARCH-COMMITTEE-ONCHAIN.md` 0): 2.0 to 3.9 KAS a year a market with three members, 9.9 to 19.7 with
  fifteen. A disputed price, 0.05 to 0.09 KAS as for any. The day tables: 720 standing, 720 KAS kept by the rollers and
  returned at each retire (c).
- **The day note**: about 0.006 KAS and 1 KAS kept for good under the committee's id, once a market a day where an
  option of that day is open: 365 KAS a year a market with options every day (question 6).
- **The library** (c, the tool's rule of 4 x 10^12 grams over 450,000 an output): 64 names and 74 outputs now, 7 KAS a
  copy (m: TOKEN-LIVE, "As built, T2"); with O1, 71 and 81, 8 KAS (405,000 grams); with O2, 72, 8 KAS (as built, 78 and
88: "As built: before O2, the migration, and O2"); with O3, 79 and
  89, 8 KAS (445,000 grams, 712 KAS kept). As built with O3a: 83 names and 93 outputs, 9 KAS a copy (8.27; 408,851 grams
  at the least copy), the review line's sort's out among them ("As built, O3a"). As built with O3b: 86 names and 96
  outputs, 9 KAS a copy (8.53; 345,425 grams at 11 KAS, 422,183 at the least copy: "As built, O3b"). Within a block's 500,000 grams throughout. The day table and the day note are
  the committee's, not the library's.

## 8. Duties

### 8.1 The loop's (`executor run --dir`, each side's, and an Executor's for others)

1. **Before the day**: judge every statement on an option position exactly (the day's rules, the called mark, every
   row, the end by R); dispute a close or a part of an option before D; answer disputes of its own statements;
   liquidate or step the other side below its line by R at the market's grid reading (job liquidate), stepping where a
   step restores; withdraw a writer's margin above its floor where its owner says (job keep); set the holder's line
   that asks less by a withdrawal of no amount; **add coins before D - T** where a held option's credit lapses there and
   would leave its side below its line (review R1, L6). An Executor's loop states no close through a ticket of a
   position with an unended option before its day, whatever level fired (review R2, L-d).
2. **Orders of a series**: place them with an expiry before D; cancel or end them at it (job `days`).
3. **In D's epoch**: where no roll has written D's day table by the epoch's middle, roll the committee (a roll costs
   0.023 to 0.055 KAS: `docs/RESEARCH-COMMITTEE-ONCHAIN.md` 3; review R2, L-c).
4. **At the day**: where no day note of a market and day it holds stands once the members' posts reach the quorum, write
   it by spending the day table (job `days`); close its option positions at the first grid time at or after D, by its
   own key or, for others, through their tickets.
5. **After the day**: answer a disputed ended price from the day note; apply what stood; drop ended options from a
   merged position by a withdrawal.
6. **On the 249 form**: the holder in the position marks its gain out of a writer's reserve near the floor (O3b); the
   reserve's owner's loop takes its writer's orders off the market as for futures; the taker values a writer's order
   behind a reserve before taking it (O3b; built in O3c, decisions 107 to 114).

### 8.2 The members'

1. Sign every grid time and keep 200 of them, as now.
2. **At each grid time that is the day of a market it serves, post its kept signature of it at once, unasked**, and keep
   it until a day note of it stands.
3. Answer disputes from posts as now, including the price of an unended option.
4. **Roll every epoch**, so that each day-hour time has its day table (a roll that jumps past an epoch and the one after
   it leaves that hour's day without one); the roll one epoch back is built. Each side's loop rolls too where nobody has
   (8.1, 3).
5. Optionally, write the day note: any member's loop may, as any loop.
6. **Keep its stake under the committee thirty days and two epochs past its last epoch**, as the new committee's exit
   holds it, whether it left or its seat was taken (2.8, 5).

## 9. Tests to write

At the engine (`crates/kpf-protocol/tests/auditO1_options.rs`, then `auditO2_merge.rs` and `auditO3_options_249.rs`; the
committee's in its own crate's tests):

| What | Shown by |
|---|---|
| The match: the premium moved to the sompi; the 138-byte leg (entry K, D, x, line 0); the mark and the base; the asks of 2.4, nothing for an order asking 0; refused: a futures template, a fee, D off its market's hour or before an order's landing, K at the limit or nothing, a put's x above K, a call's above the limit, a share that does not hold the premium, the writer's share before the premium below the counter margin (the review's K 5 write), a push byte of the terms other than `0x08`, a limit above 10^14; the honest forgery taken, so each refusal is of one thing | `match_*` |
| The built scripts on an option position: those of 3.2 refuse, cannot open, answer or take it, each shown, `KpfBiState` with terms whose push bytes the match refuses; no point with two answer scripts of different verdicts | `built_scripts` |
| The day's rules: a close before D WRONG at the option row, by a side's key, a stranger's through a ticket with `after` before D (refused by the state) or a friend's key; a part of the option before D WRONG; a step and a withdrawal of no amount before D RIGHT; a close at and after D RIGHT at its day's price; an ended price other than the day note's WRONG; the called mark refused by the 183 state and by the 249 state without a called reserve, taken with one (O3b) | `day_rules`, `called_mark` |
| R: every row of 2.6's table and 3.3's to the sompi, each line a sompi off WRONG; the thresholds 10.90/10.91 and 11.00/11.01; the review's rounding cases (1,001 to 1,033 sompi a unit) never below the worst; futures alone never below the built rule; the two lines; no credit within the position's T of D; one price a market and one a day, two prices WRONG; ended rows of two days at two prices RIGHT; legs of one market apart counted apart; 20,000 random positions of up to six legs against a brute grid, never below | `risk_*`, `risk_model` |
| Steps and the whole's refusal: 3.3's step of four units, three not restoring, five not least; the review's hedged side (cuts of two to seven calls restore, the deepest steps do not): its whole liquidation WRONG and a step of two RIGHT; a whole liquidation RIGHT where no step restores; the stater's f capped (2.7's case); a gap | `steps_*` |
| The bond: either side's statement and its dispute at twice the base; a writer's addition after the match moving no bond; the base capped by the holder's `marginCap` (the review's deep out-of-the-money call), and at a cap of 0 at the maintenance's rate (5.25 on P183-O); a step scaling it, a merge summing it | `bond_*` |
| The writer's floor (R2, N1): P183-O's writer at a price of 9 withdrawing 9.75 and refused 9.76 (W 5.25 where R is nothing); the covered call keeping 5.75 at 10 and at 11.5; W gone once the option has ended | `floor_*` |
| The day table and note (the committee's): the roll writing a day table at each day-hour time, and none where `exitDaa` is shorter than its life; its attest refused for another time, and taken only with the day note written under the committee's id in its form; a chain of spends each leaving a note of 1 KAS that nothing takes back; the retire refused before thirty days; `read` and `copy`; a note of the same state under another genesis, or none, not read by the price answer | `day_table_*`, `day_note_*` |
| The exit (R2, N2): a member that leaves and one whose seat is taken each released at 25,926,000 DAA after its last epoch, not before; two prices of D from such a member charged by `member forfeit` within the day table's life | `exit_*` |
| Tickets: an Executor's close from D through a ticket naming the option leg, its fee from the side's share; a level on an option leg refused; a close level on a futures leg of a position with an unended option refused by the tool, and a close through it before D WRONG (R2, L-d) | `ticket_day` |
| The line: changed by the holder's own withdrawal of no amount, refused in another's, held to the worthless line near the day | `line_*` |
| O2: merges of futures and option positions; 2.6's covered call and protective put; asks summed by one key and the greater by both; a merge that never puts a side below its line (4,000 random pairs) | `merge_*` |
| O3: each cell's entry, end, steps and notes; a series' order naming a reserve ended at its expiry, a holder's taken back by its owner at any time and a writer's only after its open minute (R2, L-b); a written call's keep (limit - K) n by the built withdrawal; the floor at K + x; the holder's mark; a called writer's reserve closed by anyone before the day | `behind_*` |
| Sizes, stacks (each within 230 of 244, the companion first) and masses of every operation | `sizes_and_masses` |

At the command line (`crates/kpf-cli/tests/options_cli.rs`): a series file; `order place --series` (its expiry, its
cap), `buy` and `sell --series`, `book --series`; `position show` (the payoff at the day, R, the line, the bond);
`position close` refused before D and taken at it; `position exit --at` before D and `--now` refused; `day write`;
`statement answer` of an ended price from a day note; the loop's `days` job (orders cancelled or ended at their expiry,
the day note written, positions closed), its disputes of an early close, its step of a writer where a step restores,
its line set by a withdrawal of no amount, its coins added before D - T, its roll in D's epoch where nobody rolled;
`member run` posting at its markets' hours; `committee roll` writing day tables; a series on an old committee refused.

## 10. The order of steps, and whether to build now

**Recommended: O0 at once; O1 after this page is read once more**, the reviewer's verdict after R2 (O0 may start; O1
once N1 and N2 are on paper, which they now are; N3 decided before the roll and the day table are written, which it
now is: the day note is the committee's). Token legs ran on a node (T2, live run 40), so nothing else waits.

- **O0, now, no script**: the series file, the market's hour and `book --series` from orders' payloads; the model of R
  in Rust (`kpf_protocol::options`) with the companion's search and its random tests against a brute grid; the members'
  posts at their markets' hours and a note written by `KpfPriceWrite` as a stand-in on testnet-10, to measure how soon
  one is written; a log of each market's realized volatility (O3b's taker).
- **O1**: the new committee first (the roll, `KpfDayTable`, `KpfDayNote`, `exitDaa` of thirty days and two epochs; its
  members joining it), then the seven scripts of 3.1, the model, builders, commands, the loop's and members' duties, the
  engine's and command line's tests; then a testnet run: a series matched, a close at the day answered from the day
  note, a lie of D's price disputed and answered, a writer's step and whole liquidation, an Executor's close through a
  ticket.
- **Before O2, the migration** (review R2, N4): each futures market options stand on gets its book on the new committee
  (the same market's terms with the new committee: a new book). The tool lists the new book and takes no new order on
  the old; the members serve both committees until the old one's positions have ended; positions are not moved (a
  position's terms are its own), but closed and entered again by their sides where they want them netted. **Built**
  (decision 56).
- **O2**: the merge (3.4) and its tests; a run of a covered call and a protective put. **Built** (decisions 57 to 66),
  with a companion of several legs and its two ends, five legs at the most, and the ended options of a merged position
  settled and dropped at their day; the run waits for the founder.
- **O3a**: the holder behind its reserve (4.2), four scripts; a run. **Built** (decisions 76 to 91: "As built, O3a"),
  of one option leg, the leg never entered again, the library of 83 at 9 KAS a copy; ran on the node (live run 52).
- **O3b**: the writer behind its reserve (4.3), three scripts, once O0's volatility log gives the taker a value; a run.
  **Built** (decisions 92 to 106: "As built, O3b"), of one option leg, the library of 86 at 9 KAS a copy; ran on the
  node (live run 53). The taker that values a writer's order (in `buy` and the loop), the reserve owner's loop (its
  writer's orders ended firm, the notes applied) and the Indexer's reading of O3a and O3b: **built**, no script
  (decisions 107 to 115: "As built, O3c"); not run on the node.
- **Later, each on its own word**: both behind; a token leg beside an option leg; several option legs behind a reserve
  in one position beyond what O3 takes.

**Why this order.** O1 is the product whole on the form with no reserve, and it carries R from its first build, so
that O2 needs one script and no position of the gross rule is left to serve. Merges come before the reserve because
they are what the goal's first row asks of options and cost one script; the holder behind comes before the writer
behind because it risks no reserve and needs no value of an option. The committee's new roll comes first because no
option should be matched whose day cannot be proved.

## 11. Questions for the founder

1. **European options, settled in KAS at the committee's price of their day?** Recommended: yes (2.1). American
   exercise and delivery are not goals.
2. **The netted risk number from the first build, computed once by a companion?** Recommended: yes. A gross first step
   was weighed: five scripts (about 14,700 bytes by my reading, 21,100 at four times; e), the built ends serving, side A
   the writer so that N is not nothing; but it leaves a second kind of option position, asks a writer far out of the
   money the whole maintenance (4.05 KAS where R asks nothing, 3.3), and needs the netted family anyway.
3. **A held option counted along a line its holder fixes by its own statement (worthless or exercised)?** Recommended:
   yes: safe at every price, no choice for a liquidator, no cliff (2.6).
4. **The premium into the writer's margin at once; the counter margins as built; the bond counted from a base written
   apart at the match and capped by the holder's order alone?** Recommended: yes, all three (2.4; review R1, H1 and M3;
   R2, L-a), the cap's effect said at the order.
5. **Each market's days at an hour of its own, and a day table written by the roll for each such hour, serving that time
   alone for thirty days: a new committee?** Recommended: yes (2.8; review R1, C1). An hour's slots keep the standing
   day tables at 720; a slot an epoch would spread markets further at 8,640.
6. **The day note a committee object written by its day table, kept for good, 1 KAS a market a day, with no owner?**
   Recommended: yes (2.8, 3; review R2, N3). A note the library writes beside the table was the first choice and is
   refused: the table cannot see the id it is written under. A take-back after 90 days was weighed: it saves the coin
   and makes every settlement later than that unanswerable.
7. **No rule that ends an option worthless where no day note stands; the close by both meanwhile; and the committee's
   general fallback, when built, unwinding an option (its premium back)?** Recommended: yes, told at the match (2.8, 8).
8. **A match after the day left to the order's owner (an expiry before the day; its loop cancelling, anyone refunding
   or ending it)?** Recommended: yes; no script can refuse it (S4).
9. **Side A the holder, as on every book, with N the greater notional in the option scripts?** Recommended: yes.
10. **The day's rule kept by the row's answer (a dispute), its one exception opened by a mark only the 249 state writes
    under a call?** Recommended: yes (2.7; review R1, H2).
11. **A token leg beside an option leg: not in these steps?** Recommended: yes; joined later, after both families have
    run, as one paper.
12. **The 249 form: the holder behind first, the writer behind once a taker values options, both behind not now?**
    Recommended: yes (4).
13. **Who closes at the day: each side's own loop at the first grid time, and anyone through the side's ticket?**
    Recommended: yes; the ticket placed with the position by the tool, `after = D` and no level on the option.
14. **A merge of one key sums the counter margins as built, a merge both sign keeps the greater of each?** Recommended:
    yes (3.4): what a side asked of the other is netted only with that side's signature.
15. **A writer keeps the maintenance's rate of what it wrote (W) in every withdrawal until the option ends, beside R and
    what was asked of it?** Recommended: yes (2.6, 4; review R2, N1): R alone let a writer out of the money take its
    premium and leave the holder nothing.
16. **The new committee's exit of thirty days and two epochs, and the futures markets options stand on moved to it
    before O2?** Recommended: yes, both (2.8, 5; 10; review R2, N2 and N4). Members' stakes are bound a month past their
    seats; a market's old book ends by its positions ending, none moved by script.

## 12. Not goals

- An American exercise, or any exercise before the day.
- Delivery: an option that becomes a futures leg or a token at its day.
- A price of an option, or a volatility, signed by the committee: it signs markets' prices only.
- A premium paid by the day (an everlasting option), or an option with a holding fee.
- Options with barriers, averages, or on another option.
- Options netted across counterparties: within a position only, in every form here. A reserve does not net them
  either: it counts an option row apart from the futures rows of its market and nets nothing (4.1; review R1, L7), so
  for options the goal's first row stops at the position, and its first item of work (one bond behind many positions)
  stays deferred.
- A party that writes options for everyone by role, a pool of writers, an insurance fund shared by everyone, a funding
  rate from the open interest, an operator or an admin key (`docs/GOAL.md`, "Not goals").

## 13. Not known

- Every byte and stack on this page: nothing was compiled. The first doubt is the companion (R, the search of 2.7,
  both forms, from nothing); then the match (`KpfOrderMatch` once asked 245 of 244 places); then the committee's roll,
  already the largest script of the committee (16,796 bytes, m).
- Whether members post at their markets' hours and roll every epoch, and how soon a day note is written on a node (O0).
- Whether members accept a stake bound a month past their seats, and how many leave the committee for it.
- How long the old committee must be served beside the new one before its futures positions have ended.
- Whether series find holders and writers on testnet, which strikes and days they ask, and what caps holders set.
- Whether a realized volatility of a market's own grid prices is a fair enough value for O3b's taker.
- Whether a node relays a match of about 5 kB and an end answered with its companion of about 10 kB at the floor fee.
- How much the exercised line is used, and whether the holder's loop switching it is enough.
- The catch probability p and the answering probability q (`docs/ECONOMICS-AS-BUILT.md`), on which every break-even here
  rests.

## 14. Review R1 and what changed (12 December 2026)

One reviewer read the first writing (`562f130`) against the code and with scripts of its own; its verdict was that O1
could not be built as written. Each finding, and where its fix now stands:

| Finding | What it found | Fix | Where |
|---|---|---|---|
| C1 (critical) | The day's note could be written only in the epoch table's window of minutes; a writer could hold the table busy with spends that reuse the members' posts (about 600 every ten minutes, at fees), freeze every close after the day and bargain; the worthless fallback paid it for that; every market's day fell at one moment | Each market's days at an hour of its own; a day table written by the roll, serving that time alone, writing a day note at every spend, retired thirty days after; no rule ends an option worthless (a general fallback would unwind it) | 2.2, 2.8, S2, 7, 8.2, 3.1, Q5, Q7 |
| H1 (high) | Bytes 121 and 130 are both floors and the bond's least: the writer's margin written there made the holder's floor its whole margin, so it withdrew nothing, could not change its line or mark (a withdrawal asks 0.1 KAS); a merge summed it; "half" held for the liquidation line only | The counter margins stay the built ones (nothing where a series' order asks 0); the base of the bond is apart, in the fixed part; the floor is R or the counter margin asked, the greater; withdrawals of no amount; a merge both sign keeps the greater ask | 2.4, 2.5, 2.6, 2.7, 3.4, S1, Q4, Q14 |
| H2 (high) | The shared row answer took any close before the day by a key of neither side (for the 249 call), and so a writer's own ticket with `after` now closed through a friend's key | The exception opens only on a called mark in `said` that only the 249 state writes, shown the called reserve; a ticket naming an option leg has `after` at its day or later | 2.7, 4.2, 4.3, S14, Q10 |
| M1 (medium) | With a hedge R is not monotone in a cut: testing each leg's deepest step alone took a whole liquidation where cuts of two to seven calls restored | The whole is refused where any cut of any leg restores, found by the companion among the cuts either side of each corner; the review's case: found (c); 18,829 random sides: none missed (c) | 2.7, S6, 3.1 |
| M2 (medium) | "One price a market" made every close after a day WRONG (ended rows say D's price) or left ended rows unbound | One price a market for unended rows, one a market and a day for ended rows | 2.6 |
| M3 (medium) | The writer alone set the bond's size at the match (deep out of the money: 202 KAS for the holder to post); "nothing of the holder locked" was wrong | The base is capped by the holder's order (`marginCap` of the series' notional; the tool's default 1,500 bp); said plainly what the holder posts | 2.4, S1, 7 |
| M4 (medium) | The ends computed R three times or more: 5,500 to 5,700 bytes was likely 1.5 to 2 times low | A companion computes R once a statement and the ends read it; O1 now 28,710 by my reading, 53,211 at four times | 3.1, 4.4, 13 |
| M5 (medium) | A series' order naming a reserve has no cancel, is refunded only after 90 days, and the definite end is typed for 201 bytes | The behind match has an `end` of its own | 2.2, 4.2, S4 |
| L1 (low) | Futures at the exact rate, options at rounded prices: R below the worst loss (440.9 against 450 KAS; 387 of 20,000 random groups, up to 18,911 sompi) | Every leg at the same L and U, by the ends' arithmetic, a sompi a leg against the side: 0 of 20,000, 0 of 3,000 at every integer price (c) | 2.6, S7 |
| L2 (low) | "Equal to the built rule for futures, to the sompi" was false | Said as it is: never below it, above by less than a sompi a unit (c); opposite legs net | 2.6 |
| L3 (low) | "Byte 90 is never 0x20" rested on a push byte of the terms no script checks | The match holds every push byte of the terms to `0x08` | 2.4, 2.5 |
| L4 (low) | The premium was clamped, the writer's counter margin checked after the premium (a deep in-the-money write started below its line), a call's x unbounded | A share that does not hold the premium is refused; the counter margin is checked on the share before it (6.05 against 1.00, c); a call's x at most the limit | 2.4 |
| L5 (low) | A step paid its stater a share of its margin that could leave it below its line (paid 4.101, short 1.896; c) | f capped at the stater's surplus after the cut (2.205, standing; c) | 2.7, S15 |
| L6 (low) | A hedged holder's R jumps at D - T (0 to 9.50); T was a fixed 2,500 | T from the position's own times; the loop adds coins before D - T | 2.6, 8.1 |
| L7 (low) | "Across counterparties, a reserve" disagreed with 4.1 | Said: a reserve nets no option either | 12 |

**Where this writing differs from the review's words.** The review asked for days spread per market; they are spread by
the hour (24 slots), not by the epoch (288), so that 720 day tables stand and not 8,640; markets that share an hour can
still crowd one table, which the every-spend-writes-a-note rule makes costly rather than cheap (question 5). It asked
for a cap in the holder's order; the order form is unchanged, so the cap is its `marginCap`, read for a series' holder
as the most the holder is held to as counter margin or as the base of its bonds. Nothing in the review was found wrong.

Two of these fixes were themselves corrected by R2 (section 15): H1's floor of "R or the counter margin" (N1: the
writer's floor keeps W) and C1's cost of holding a day table, which a note the library writes beside the table did not
bear (N3: the note is the committee's and stays). The table above is kept as R1's record.

## 15. Review R2 and what changed (12 December 2026)

The same reviewer read the revision (`1ca8856`) and confirmed the fixes of L1, L2, M1, L3, L4, L5, H2, the merge's
asks, M2 and M5. Its verdict: O0 may start now; O1 after N1 and N2 are on paper; N3 decided before the new roll and the
day table are written. Each new finding, and where its fix now stands:

| Finding | What it found | Fix | Where |
|---|---|---|---|
| N1 (high) | "An order asking 0, no floor" left R alone as a writer's floor: P183-O's writer at 9 (R nothing at the line's rate) takes all 15, is liquidated at 9.6 (R 0.32), and the holder gets 0.2 of its 5.2; the first writing kept 5.25 | The withdrawal's floor is the greatest of R, W (the maintenance's rate of N_s over the unended options a side wrote) and the ask: 5.25 kept on P183-O, 9.75 withdrawn at 9 (c); the covered call keeps 5.75 against the 10.75 of asks summed (c) | 0.3, 2.4, 2.6, 3.4, S17, 7, Q15 |
| N2 (high) | A signature says no time; a stake leaves two hours after its member's last epoch, and the day table keeps that epoch's members thirty days: a gone quorum could sign another price of D with nothing to lose and write a second note | The new committee's `exitDaa` is the day table's life and two epochs, 25,926,000 DAA, for a member that leaves and one whose seat is taken; the roll writes no day table that outlives it; a second price of D is charged by `member forfeit` | 2.8, 3.1, S2, 7, 8.2, Q16 |
| N3 (medium) | A committee script sees an output's script and value, not its covenant id: a note it asks to stand beside it could be written under any genesis and its coin taken back, so holding a table cost fees only and a market alone at its hour could be held | The day note is the committee's own object (`KpfDayNote`), written by the day table at every spend under the committee's id, kept for good, read by the leg's committee id; `KpfPriceWriteDay` leaves the library; holding a table thirty days leaves 2.6 million KAS of notes (c) | 2.8, 3.1, S2, 7, Q6 |
| N4 (medium) | The terms name the committee, so options stand only on the new committee's markets, and O2 nets them only with futures of those markets | The tool refuses a series on another committee; before O2 the futures markets options stand on get books on the new committee, the old served until their positions end | 2.2, 3.4, 10, S16, Q16 |
| L-a (low) | The holder alone sets the cap, down to the maintenance's rate (P183-O: a bond of 1.05, break-even 0.935 against 0.833; c); the writer names no least and sees the cap only as the taker | Said at 2.4 and S1, and at the order, as for a futures order's counter margins | 2.4, S1, Q4 |
| L-b (low) | The behind match's `end` had no owner's cancel before the expiry | The owner takes back a holder's order at any time and a writer's after its open minute | 4.2, 4.4 |
| L-c (low) | A roll is anyone's; two epochs unrolled across D leave no day table | Each side's loop rolls in D's epoch where nobody has | 2.8, 8.1, 8.2 |
| L-d (low) | A close through a ticket on a futures leg of a position with an unended option, before the day, is WRONG | The tool refuses a close level there; an Executor's loop states no such close before the day | 2.7, 8.1 |

**Sizes after R2** (e): the library's O1 is seven scripts, 27,600 bytes by my reading and 51,050 at four times (the
day note leaves it, the companion counts W); the committee's part is `KpfDayTable` (3,700; 5,049), `KpfDayNote` (450;
1,800) and the roll (+350; +1,400); O3 is 38,300 and 51,470 (the owner's cancel in the behind match). The library holds
71 names after O1, 72 after O2, 79 after O3, each at 8 KAS a copy (c). The order is unchanged but for the migration of
futures markets before O2.

**Where this writing differs from the review's words.** N2's fix is taken as the review's first choice, a longer exit,
rather than its second (no exit until the last day table that holds the key retires), because the exit then needs to
read no table. N3's day note keeps 1 KAS for good, as the first writing's did, so that each spend that would hold the
table costs that coin; the review's figure of about 2.6 million KAS in thirty days is reproduced (c).

## As built, O0 (12 December 2026)

Built from `a27fc8f` by one builder: no script, no library or registry code, no token file changed; nothing run on a
node. What section 10 lists for O0, and where it is:

| Piece | Where |
|---|---|
| The series (2.2): its 228 bytes, its hash (the book's template), the payload an order of it carries (`kpf-series-1` and the bytes), what the tool and O1's match ask of it (a call or a put, K above nothing and below the limit, a limit of 10^14 or below, D a day of its market's hour), N_s, P, the premium's bound (L4), the leg a match writes | `kpf_protocol::options::Series` (`crates/kpf-protocol/src/options.rs`) |
| A market's hour and days | `options::market_hour`, `is_day`, `next_day_of`, `days_between`; `exit_daa` and `DAY_TABLE_LIFE` |
| The series' file | `kpf series create`, `series show`, `series check`, `series days` (`crates/kpf-cli/src/series_cmds.rs`); the file holds the 228 bytes and what they say, each field held to them when read |
| The model of R and what reads it | `options::risk` (2.6, with L and U per leg against the side and a sompi a leg), `Position::line`, `liquidated`, `written` (W), `floor` (R2's greatest of R, W and the ask), `take_max`, `fee`, `restores`, `candidates` and `restoring_cuts` (the companion's search, M1), `least_step`, `whole_refused`, `stater_paid` (L5's cap), `bond` and `bond_base`, `writer_least` (L4), `statement_life` (T, L6), `price_refusal` (M2) |
| The members' posts at their markets' hours | `kpf member run --answer --post-days [--day-daa N]` (`crates/kpf-cli/src/posts.rs`, the member's round): each grid time of the last 6,000 DAA that is a day of its market is asked of the member as a dispute asks it, its kept signature posted once within `--post-max`; a day its journal says it posted is not read at the node again |
| A note of a day written by `KpfPriceWrite` as a stand-in, and how soon | `tools/options/day_note_probe.py`: in one `kpf shell`, from each day D the members' posts read every five seconds until they attest a price, then (`--write`) the note written from them (`price write --from-chain`); a line a day of when D was passed, each post seen and landed, the quorum and the note sent |
| A log of each market's realized volatility (O3b's taker) | `tools/feed/volatility.py`: from a feed's `oracle.jsonl`, the log returns over the seconds between readings, a window's (a day by default) volatility a year, a day and a grid time, a line each `--every` seconds; `--grid` the market's own grid readings, `--sample S` a coarser sampling, `--follow S` beside a running feed |
| Tests | `crates/kpf-protocol/tests/options_model.rs` (18), `crates/kpf-cli/tests/options_cli.rs` (2), `posts_cli.rs`'s `a_member_posts_its_markets_day_unasked` |

**Left to O1, and why.** `order place --series` (an expiry before D less T, the holder's default cap of 1,500 bp) and
`buy` and `sell --series`: an order of a series has no match before O1, and its rules are the match's. `book --series`
from orders' payloads: no order of a series stands before O1 to read, and a payload is read by `registry sync`, the
registry's code, which this step does not touch; the codec it reads is here (`Series::from_payload`). The committee of a
series (2.2, S16): no committee of this build writes day tables and none can be told from its id, so `series create` and
`series check` say so in one line and refuse nothing for it; the refusal is `order place --series`'s, with O1's committee.

**Decided while building** (the page leaves each open; each is the model's, and O1's scripts are to read it so):

1. **A market's hour** reads the id's first eight bytes as a script reads `int(byte[8])` (little-endian, the top bit the
   sign), modulo 24 and not below nothing (a script adds 24 to a remainder below nothing). `--day-daa N`, a multiple of
   2,400 (so that every hour of it is a grid time), is a shorter day of a measurement alone; a series' day is of 864,000.
2. **The sompi a leg** (2.6, 1) is counted for every unended leg of a group, a held option on the worthless line too; so
   the page's "nothing" is a sompi a leg, and every figure of 2.6's table is the model's less that.
3. **W** is the maintenance's rate of each written option's N_s, rounded up, summed (not the rate of the sum).
4. **The base**: the holder's cap of N_s is rounded up, as a counter margin is.
5. **Near the day**: from D - T on (`t0 + T >= D`), a held option counts on the worthless line.
6. **Groups** are runs of legs next to each other of one market and committee; an ended leg within a run does not break it
   (it adds nothing); the one-price rules compare every pair, as M2 asks.
7. **What the pot cannot pay** (as built) is taken off the lines' part alone; a step's line after the cut counts it as
   before the cut, as `step_restores` counts what a side keeps whole.
8. **The search's corners** are found on the line through the cut of none and the cut of all of the leg: where the
   group's losses at L and at U are equal, where each is nothing, where the lines' part meets what the pot cannot pay,
   where the fee meets its least and the whole's; the candidates are 1, n - 1 and the whole numbers either side of each
   corner. `least_step` bisects below the least candidate that restores.
9. **The stater's cap** is its due less its line after the cut at the step's rate (5.5 %); f is the least of its margin on
   the cut, the room above a note's least and that, not below nothing; below a payment with the fee, minus the fee, as
   built.

**The page's (c) numbers** (each test names its section): reproduced to the page's decimals, every R of the model being
the page's and a sompi a leg: 2.6's table whole (four positions, the gross, both lines); 3.3 (the writer's R at 4.5 %,
the thresholds 10.9004/10.9005 and 11.0047/11.0048, the dues at the day, the gap at 12, the step at 11.1: least four, fee
0.222, 3.778 against 3.663, 3.8335 against 4.2735, A paid 4.48 below 4.60); 3.4 and 0.3 (the covered call's 5 and 0.75,
W 5.75, R 1.325 at the line's rate); M1's hedged side (2.475; 1.505 against 2.42; 1.78 against 5.445; 1.89 against 1.815,
fee 0.11; cuts of two to seven restore); L5 (4.101 and 16.404 uncapped; capped 2.205 less two sompi, the sompi a leg of
the stater's two legs); N1 (W 5.25, 9.75 taken at 9, R a sompi there, U 9.495); L4 (5.05, 6.05, 1.00, R 4.50); 2.6, 5
(0 to 9.50; T 2,500 and 4,100); the bond (base 15, cap 15.75, 3 KAS; 5.25, 1.05; the deep call's 3,001.5 and 202.1);
the review's rounding case (460 and 470 against 450 and 460, never below from 1,001 to 1,033; the first writing's
440.9); the day's arithmetic (25,920,000; 25,926,000 at epochs of 3,000; 720 tables; 2,592,000 notes; the posts' 2.0 to
3.9 and 9.9 to 19.7 KAS a year). **Not reproduced as written**:

- **The break-even 0.935** (2.4, 5; S1; L-a) is 0.9346 with no fee; with the fee of 0.011 KAS a try that PORTS-LIVE's
  0.833 and 0.986 count, it is **0.934**.
- **The search on the review's hedged side** (2.7) finds cuts of **four, five and six** calls, not "two, four, five and
  six": the corners there are the losses' equality and zeros at five, and the fee's least below one; two, the least
  step, is found by the bisection below four. The whole is refused either way.
- **The random runs' counts** are of the page's writer's draws, not reproducible as numbers. The model's own: R below the
  worst loss of the move in 0 of 23,000 groups (20,000 at 10^6 to 10^10 sompi a unit on 401 prices and every strike and
  its neighbours, 3,000 at 2,000 to 40,000 on every whole price); futures alone above the built rule in 5,000 of 5,000
  books, by 4,558,144 sompi at the most (books of up to six million units: less than a sompi a unit and three a leg, the
  bound the test holds), and with an opposite leg below it in 5,000 of 5,000; 4,000 sides below their line, 2,457 of
  them restorable by a step, the search missing none and finding no cut that does not restore, the cuts that restore one
  run in every leg.
- The sizes, stacks and library figures (3.1, 7) are O1's: no script was written.

**For the node** (run by the founder; nothing here was): members of a market, on its committee, run `kpf member run
--answer --post-days --day-daa 7200 --submit ...` (a day of twelve minutes on testnet-10: five days an hour, each at the
market's hour of it, `kpf series days --day-daa 7200` lists them); beside them `python tools/options/day_note_probe.py
--kpf target/release/kpf --node URL --market M.json --lib GENESIS-tx.json --epoch-table T.json --out DIR --day-daa 7200
--days 10 --write --funder KEY.json`; and `python tools/feed/volatility.py --log DIR/oracle.jsonl --sample 300 --follow
600` beside each feed (the five minutes the taker reads: decision 107). What they measure is section 13's: how soon a quorum's posts land after a day, and how soon a note of
it is written. On W3's 45 hours of XAG/KAS (`run/w3/feed`), the tool read 63.7 % a year at the grid of ten seconds, 70.5
sampled at a minute and 67.6 at five: which sampling a taker reads is O3b's question.

## As built, O1 (12 December 2026)

Built from `0eb9760`, then from `5b4a009`, and the loop's duties from `5864c50`, by builders of the tool; nothing run on a
node. Of section 10's O1: **the new committee** (its roll, the day table, the day note, the exit of thirty days and two
epochs, the members' posting and the note's writing), **the seven scripts of 3.1** in the library of the live forms (74
names, 8 KAS a copy), their model and builders and the engine's tests, **the command line of a series** (its orders,
their match, the book, an option position shown, its statements, disputes, answers, application and void), **the
loop's duties on an option position** (8.1, 1 to 5 but what follows: decisions 22 to 31 and 35 to 40 below), and **the
registry's folder and the Indexer** (`registry sync`, a loop's `--sync-dir`: a series' orders, the option position their
match writes and every option object after it, the matches and the closes at the day in `options.jsonl`, the series and
the day notes; decisions 49 to 55). **Not built**: of 8.1, an Executor's close through a ticket (no ticket names an
option position: `position exit` of one is refused in O1), the ended options dropped from a merged position (5, O2: built
there, decision 59); the
retire by the loop of the tables its roll wrote (decision 39: by hand, `day retire`), and a coin the loop sends itself to
refund an order (decision 35: it waits for one); of the Indexer, the day tables (2.8, 2: no reading of the committee's
rolls is kept in a registry's folder; a day table is looked for only to find a note, decision 53) and an option's end
before its day in `options.jsonl` (decision 52); a companion of several legs (below; built in O2, decision 58); and the
testnet run of decisions
35 to 40 and 49 to 55.

| Piece | Where |
|---|---|
| The committee that writes day tables: `KpfCommitteeDay` (`KpfCommittee` with its roll writing day tables), `KpfDayTable`, `KpfDayNote`; `KpfExit` and `KpfCharge` compiled again with its constants | `contracts/committee/`, pinned in `contracts/artifacts/committee-day/` |
| Its model and builders: `ChargeParams.days`, `Committee::roll_days` and `day_tables`, `DayTable` (its attest), `DayNote` (its hash); `roll_days`, `day_write`, `day_retire`, `day_note_copy` | `kpf_protocol::committee`, `committee_build`, `committee_artifacts::day_kit` |
| The committee's commands: `committee create --days`, `committee roll` writing day tables, `day write`, `day retire`, `day show`; the members' `member run --answer --post-days --day-notes` (the note's file written to the member's `--dir` as well) | `crates/kpf-cli/src/ccmds.rs`, `posts.rs` |
| The seven: `KpfOrderMatchOption`, `KpfBiStateOption`, `KpfBiAnswerRowOption`, `KpfBiAnswerPriceOption`, `KpfBiRiskOption`, `KpfBiAnswerCloseOption`, `KpfBiAnswerWithdrawOption` | `contracts/`, pinned in `contracts/artifacts/option/`; the library's genesis writes them after the token scripts (`bilateral_build::bilateral_lib_names`, `lib_has_option`) |
| Their model: the trace (`row_after`, `OptionBilateral::trace`), the companion's head (`risk_head`), the ends (`withdraw_end`, `close_end`, `end_right`), the rows' and prices' verdicts (`row_right`, `price_verdict`), the tool's statements (`take`, `take_max`, `close`, `liquidate`, `step`, `liq_or_step`), an option object's file (`OptionObj`) | `kpf_protocol::option_stmt` |
| Their builders: `option_state`, `option_answer_row`, `option_answer_price` (a citation, or the day note spent by `read` and written again), `option_answer_end` (beside the companion), `option_void`; disputes, applications and lapses are the built ones | `kpf_protocol::option_build` |
| The command line: `order place --series` (its expiry before the day less a statement's life, no fee, the holder's cap 1,500 bp by default, a market of a committee that writes day tables only: S16; a writer's order held to R at a price given, decision 32), `order match --series`, `buy` and `sell --series`, `book --series`, `order cancel` and `order refund` of a series' order (decision 34), `show` of an option object, `position withdraw` (`--line`, `--units`), `position close` and `position liquidate` (`--day-note`; a step where one restores; each with `--next-grid` in place of `--t0`, decision 33), `statement dispute`, `answer` (a price at or after the day by `--day-note`), `apply` and `void` of an option statement | `crates/kpf-cli/src/option_cmds.rs` |
| The loop's duties (8.1): the option files of the folder judged, disputed, answered (a price before the day by a citation, an ended price by a day note of the folder), lapsed, dismissed, applied and voided; the other side liquidated by R (job liquidate); the position closed at its day at a day note's price (job keep); option objects followed on the chain (`made_of`, the five scripts of `WALKED_OPTION`); a day note the folder lacks found on chain from its day table and its file written to the folder (`notes_found`, decision 31); before the day, job keep, coins added before D - T, the holder's line written, the writer's surplus withdrawn with `--withdraw-surplus` (`keeps`, decisions 36 to 38); job `days`, the series' orders ended at their expiry, the roll in D's epoch and the day note written (`days_duties`, `notes_found`, decisions 35, 39 and 40; the note's building shared with the members' loops, `posts::day_note_due`); the committee of the option legs followed on chain each round, every roll since read, a day table looked for by every member's key (`committees`, `cfollow::follow_at`, decisions 45 to 48); an addition to an option position (`option_build::option_deposit`) | `crates/kpf-cli/src/bwatch_option.rs`, beside `bwatch.rs` and `bwatch_token.rs`; `posts.rs`; `cfollow.rs`; `kpf_protocol::option_build` |
| A day note's writing read back from its transaction (`day_note_written`: the table spent and where, the note's fields from the attest's arguments held to its output's script); the notes of a market and day found at the node (`day_notes_found`), where a note stands (`day_note_standing`), its file as `day write` writes it (`day_note_file`) | `kpf_protocol::committee_build`, `crates/kpf-cli/src/ccmds.rs` |
| A member's reading of a disputed option price: `post::state_shown` takes `KpfBiStateOption` (no fixed part shown: built from the base and the form), `Shown::holds` the option's mark | `kpf_protocol::post` |
| The registry's folder and the Indexer (decisions 49 to 55): the option objects under the registry read by the loop's own reading (`bwatch::option_candidates`, the part of `made_of` that lists what a spender may have made), a series' order from its payload, a match of a series' book from its copy's arguments (`option_match_made`), the day note an answer read (`option_note_read`), the notes of the days passed found on chain with `--epoch-table` or `--committee` (`notes_found_in`, the loop's finding through `NoteHome`); `DIR/options.jsonl` (`follow::OPTIONS`, its lines kept under their acts), `DIR/series/`, `listing.json`'s `series` and `dayNotes`; `market candles`' `options.json` and the page's table | `crates/kpf-cli/src/bsync.rs`, `bsync_option.rs`; `bwatch_option.rs`; `follow.rs`; `reserve_cmds.rs` (`candles_cmd`); `web/chart/index.html` |
| Tests | `crates/kpf-protocol/tests/auditO1_committee.rs` (10, `day_note_read_back_from_its_writing` among them), `auditO1_options.rs` (4), `auditO1_statements.rs` (7, `a_members_reading_of_an_option_statement` among them); `crates/kpf-cli/tests/options_cli.rs` (`a_committee_that_writes_day_tables`, `an_option_from_its_order_to_its_day`: the orders, the book, the match, B's 9.75 at 9 disputed and answered RIGHT beside the companion, a close before the day refused, A's close at the day applied, a series of an old committee refused; after live run 44 the writer's guard, a series' order cancelled and refunded, `--next-grid` refused offline); `options_loop_cli.rs` (9: the loop's duties below, and `the_loop_ends_a_series_order_at_its_expiry`, `the_loop_withdraws_the_writers_surplus`, `the_loop_sets_the_holders_line`, `the_loop_adds_coins_before_the_day_less_t`: decisions 35 to 38); `bwatch::opt::tests::option_objects_are_rebuilt_from_their_spenders`, `bwatch::opt::tests::day_notes_are_found_on_chain_from_the_day_table`, `bwatch::opt::tests::the_roll_of_a_days_epoch`, `bwatch::opt::tests::the_loop_writes_the_day_note_where_none_stands` (decisions 39 and 40); `option_cmds::tests` (4: decisions 32 and 33); `options_indexer_cli.rs` (`the_indexer_keeps_an_option_from_its_orders_to_its_close`), `bwatch::opt::tests::a_series_match_is_rebuilt_from_its_arguments`, `follow::tests::an_option_line_is_kept_under_its_act_and_taken_out_when_undone` (decisions 49 to 55) |

**Bytes and stacks** (m: the manifests; the deepest stack each script asked in `auditO1_statements`, of 244; the paper's
3.1, mine and four times):

| Script | Built | Stack | The paper |
|---|---|---|---|
| `KpfOrderMatchOption` | 3,620 | 107 | 3,820; 6,222 |
| `KpfBiStateOption` | 4,161 | 144 | 4,350; 5,858 |
| `KpfBiAnswerRowOption` | 3,455 | 140 | 3,520; 5,471 |
| `KpfBiAnswerPriceOption` | 2,293 | 124 | 2,510; 4,764 |
| `KpfBiRiskOption` | 21,779 | 87 | 5,250; 18,000 |
| `KpfBiAnswerCloseOption` | 2,709 | 136 | 3,900; 5,277 |
| `KpfBiAnswerWithdrawOption` | 4,159 | 141 | 4,250; 5,458 |
| **O1, the library** | **42,176** | | **27,600; 51,050** |
| `KpfCommitteeDay` | 17,305 (`KpfCommittee` 16,796: +509) | | +350; +1,400 |
| `KpfDayTable` | 4,621 | | 3,700; 5,049 |
| `KpfDayNote` | 202 | | 450; 1,800 |

**Transactions** (m, `auditO1_statements`): a statement 5,839 to 5,882 bytes; its dispute 3,794; a row's answer 5,237; a
price at the day answered by the day note 4,442 (the paper: about 4 kB); an end's answer beside the companion 27,109 to
28,475 (the paper: "about 10 kB"); P183-O's match 5,219. **The library**: 74 names and 84
outputs at the genesis (the change, a copy each, a second of `KpfPriceCite`, of `KpfOrderMatchBehind` and of
`KpfResTakeLeg`, three more of `KpfStmtDisputePoint` and of `KpfBiState`); the tool's least copy (74 + 2 + 2 + 6) x 4 x
10^12 / 450,000 = 7.47 KAS, **8 KAS a copy** (the paper's 8 KAS of 71 names; 7 KAS for the 67 before O1). The genesis at
8 KAS stands within a block (its size and storage mass pinned in `either_engine.rs`).

**Decided while building** (the page leaves each open, or the compiler decided it; each leans its way):

1. **A committee's version is its template alone.** The model carries it as `ChargeParams.days` (no byte of a state),
   so a committee's, an exit's and a charge's objects and builders take their family's templates. A charge names its
   committee's script by length (`KpfCharge`), so the new committee has its own charge and exit; its epoch tables are
   `KpfEpochTable`'s, unchanged.
2. **Which day tables a roll writes.** One for each multiple of 36,000 DAA (every hour is some market's) in the days'
   window: the new epoch, and the epoch before it where the window reaches back (the table unchanged) and the roll
   jumped past that epoch or is the first, so that each hour has one day table where every epoch is rolled. The new
   committee's epochs are an hour at the most (`checkParams`), so a roll writes two day tables at the most.
3. **"Only where `exitDaa` outlasts it"**: a roll writes day tables only where `exitDaa` is thirty days and two epochs
   or more (25,926,000 at epochs of 3,000); a shorter one rolls as the old committee. `committee create --days` writes
   that exit by default and refuses a shorter one.
4. **The day table holds an epoch table's value** (`epochTableValue`, 1 KAS at the tool's terms), back to the roller's
   key at its retire; the note 1 KAS for good.
5. **The note's band is the day table's own count**: the least and the most price its attest includes, not numbers its
   sender gives (as `KpfPriceWrite` takes them). The note of one attestation is one note.
6. **Where the note stands**: the output after the day table's own; the table is the only input of the id in its
   attest. `read` takes other inputs of the id beside it where the outputs of the id are as many as its inputs;
   `copy` is alone.
7. **Finding a day table**: by the members and the roller of an epoch table known (a roll writes its day tables with
   its epoch tables' members and payee), at the node, as `table_for` finds an epoch table of another epoch.
8. **The members' notes** are written only with `--day-notes` (one a day a loop, marked in its folder), and only of
   days of 864,000 DAA: a shorter day of a measurement falls at no day table.
9. **The match**: an ask above what the other side's cap accepts is refused, as the futures match refuses it (the
   page's "no more than"); the writer's least is checked on B's share before the premium (L4); A's share may be the
   premium alone (A's margin then nothing); D is after both orders' first landings, strictly.
10. **The companion takes a position of one leg.** This compiler unrolls every loop and inlines every call, so code grows
    as the product of the loops: a companion of six legs measured 78,175 bytes (48,916 without the search; each leg
    about 7,400 bytes more than one), against 21,779 of one. O1's positions hold one leg (the match writes one; no merge
    joins option positions before O2), so the companion of O1 takes one leg (or none, a statement of no row) and refuses
    more. R over several legs, with its groups and the one-price rules of every pair, stays the model's
    (`options::risk`, held to the companion where they meet); O2 brings a companion of several legs with its merge: two
    scripts in O2, not one (section 10's "O2 needs one script" no longer holds as written).
11. **The search of one leg** tries the cuts 1 and n - 1 and four whole numbers around each of three corners: where the
    line's part meets what the pot cannot pay, where the fee meets its least and where it meets the whole's (14
    candidates). Of one leg alone in its group, the losses at L and at U are each a line in the units, so the corners of
    their equality and of each reaching nothing fall at the ends of the cut, which 1 and n - 1 cover. A corner is
    `m num / den` in 64 bits: exact where `den` is below 2^32, else with both divided first, within two units of the
    real corner, so four whole numbers around it cover its floor and its ceiling (`option_stmt::corner`).
12. **What the companion's head is of**: `blake2b(push(position) + push8(kind) + push8(t0) + push(blake2b(said)))`, the
    position as the statement binds it. The ends compute the same from what they are shown and read the head of the
    copy at the second place of `who` (`RISK_SPK`, the companion's address, a constant of each end), as a price answer
    reads a citation's: ten numbers of eight bytes after the hash, each push held to `0x08`.
13. **The stater's margin on the cut** (L5) is capped the same in a part and in a step: what is paid to the side that does
    not state is no more than its due less its line at the line's rate after the cut (the companion's `cou`). The
    statement holds it no more than the proportional and reads it from its last entry; the end holds it exactly.
14. **The base** is scaled as the counter margins by a part as well as by a step (2.5 names the step).
15. **A withdrawal of no amount** with no cut is taken (a mark, or the holder's line); one below a payment otherwise is
    refused, as built.
16. **An ended option stays in the position at a withdrawal**, entered again at its day's price: it adds nothing more
    (its row's price is the day note's at every later statement, within the note's band). Its count does not change;
    it leaves at the end. Dropping ended legs from a merged position (8.1, 5) is O2's, with the merge.
17. **The least step is in the leg's base units**: u restores and u - 1 does not, of the leg's size in base units (10^8 a
    unit here). P183-O at 11.1 is stepped by 3.79 units (379,279,278 base units), not the page's four whole units; three
    units do not restore, and a base unit less or more is answered wrong.
18. **A whole liquidation of several legs is answered wrong** (not built: no O1 position has several legs).
19. **The day's rules are the row's** (2.7): before D a close is wrong at the option's row unless `said`'s 16..24 carries
    the called mark (1,000 more; only O3's state will write it, and `KpfBiStateOption` refuses 16..24 above 1), and a
    part that cuts the option is wrong; at or after D a step or a part that cuts it is wrong. A ticket that names an
    option leg has no level and its time at or after the leg's day (the state holds both), and takes that leg out alone
    of a position of several (decision 277 of `docs/DESIGN-SPLIT.md`).
20. **An option's price at or after its day** is read from the day note under the leg's committee's id, spent by `read`
    and written again at its own index in the answer's transaction, its state rebuilt from the leg (`NOTE_PRE`,
    `NOTE_SUF`, constants of the answer compiled from the day note's script). Whose favour a higher price is: side A's
    where A is long in the leg (direction 1, a call A holds, a put A wrote).
21. **At the command line**, a price before the day (a citation at a node) is answered by the loop, not the command:
    `statement answer` refuses it and says so. A close by both, an addition, a hand-over, an offer and an exit of an
    option position are refused at the command line in O1, said (the built scripts take them: 3.2). Built since, with both
    margins in the position: its ticket (docs/DESIGN-SPLIT.md, decisions 278 and 282), its addition, hand-over, offered
    side and close by both (docs/GOAL-COVERAGE.md, H1).

**The loop's duties** (8.1; `executor run --dir`, `crates/kpf-cli/src/bwatch_option.rs`), decided while building:

22. **What the loop watches**: every option file of its folder (`option_cmds`' files: a position, a statement on one, that
    statement disputed) of a position whose key is watched, as a token file is watched. A position is learnt from the
    folder's files (the tool's `order match --series` writes one, and a registry's folder that is the loop's own, its
    `--sync-dir` its `--dir`, writes every one of the registry: decision 49).
23. **An ended option's price** (a statement at or after its day) is judged at a day note of the folder of the leg's
    committee, market and day (right where any note's band proves it right: two honest notes never part, 2.8, 6), else
    at the committee's price of the day the loop holds, else at its feed's reading of the day's grid time D (not the
    statement's t0), with the tolerance and the margin of any price. It is answered by a day note alone, one whose band
    proves the verdict, spent by `read` and written again; with a node its output is found at its address under the
    committee's id, since every answer that reads a note moves it. With a node the loop finds a note on chain and writes
    its file to the folder (decision 31), and with job `days` writes one where none stands (decision 40); else a note's
    file is given to the folder (`day write --from-chain --out-dir DIR`, or a member's `--day-notes`).
24. **A disputed price before the day** is answered as any price: by the committee's price note of the statement's time,
    cited, or written first by the loop from the members' posts. For this a member reads an option statement's market
    from its own transaction: `post::state_shown` takes `KpfBiStateOption`, which shows no fixed part, the reader building
    the marked one from the base and the form; `Shown::holds` the legs of that fixed part. The dispute's hint names the
    statement's time (the members post for that time alone), the legs after it.
25. **The favour of a price** is the option row's (`option_stmt::favours_up`: side A where A is long in the leg, a call A
    holds, a put A wrote), in judging, in the posts read and in the loop's own statements.
26. **The liquidation by R** (job liquidate, the watched side's own key): of a position of one market and committee, at
    the newest grid reading of its log moved against the liquidator by the most spread a citation carries (the first
    leg's favour; one price for every leg of the market), only where no option of it has ended at that time (an ended
    option's price is its day's: the close settles it); the least step that restores the other side, else the whole
    (`liq_or_step`). Built by the loop and sent on its connection, not through `position liquidate`; kept as a statement
    not waited for (`ocmds::Unwaited`), killed past its max delay; a position one of them spends is not stated on again.
27. **The close at the day** (job keep, the side's own key; a delegate holds none and closes nothing): from the first
    round at or after its last option's day, by the loop of either side, at the round's grid time t0 (the present
    rounded down to the grid), every ended option at a day note's price; where t0 leaves less than 50 DAA of the max
    delay, at the next grid time, where the loop is woken. With no day note in the folder (nor found on chain: decision
    31) it is said, an alarm 1,800 DAA after the day (live run 42: a note 84 to 92 s after it). The first close to land ends the position; the other side's
    is refused by the node or killed. A futures leg beside an option is not closed by the loop (no O1 position holds one).
28. **No connection is opened ahead of a statement** (as `--next-grid` opens one for a command): the loop's statements go on its own connection,
    open between rounds (`cmds::connect` keeps it), reading at the node only the funder's coins, listed once a round; the
    four to eight seconds `--next-grid` saves a command are not paid. The close needs no feed's reading (its price is the
    day note's) and is stated with at least half its delay left; the liquidation reads the feed's newest grid reading, the
    loop woken at the next grid time as for futures.
29. **A dispute nobody answered is lapsed at once**, in the round it may be, as on every form (decision 260 of
    docs/DESIGN-STAKE-CAP.md, which replaced items 6 and 14's drawn time and `lapse_now`).
30. **On the chain** an option object is followed as any (`opt::made_of`): where the folder holds an option file the five
    scripts of `WALKED_OPTION` are listed and walked, `KpfBiStateOption` among the scripts walked first. A statement, a
    dispute, an answer, a lapse, a dismiss, an apply and a void are shown at the engine; an addition and a hand-over are
    read by the built arithmetic, and no test shows one (no builder writes one of an option position in O1).
31. **A day note the folder lacks is found on chain** (live run 44: a member writes the note on chain and keeps its file
    in its own folder, so the loops of a holder and a writer saw none, and a person copied the file). Each round with a
    node, before the duties above, for each watched option leg whose day has come and of whose committee, market and
    day the folder holds no note: the day table of D found at the node by the epoch tables the loop holds (its members
    and roller: decision 7; the tables of `--epoch-table` and those of the committee followed on chain from
    `--committee` or the loop's record, as the posts are read). A roll writes its day tables after the committee and
    its epoch tables, so a day table standing at the first output of a transaction was written again there by an
    attest, which wrote a note at the next output; each attest spent the table as the one before it wrote it. The
    writings are read back along those spends: the newest from the chain block of the DAA score the node lists the
    table with, each earlier one from the loop's log of the chain (`posts::body`, five minutes back), 24 at the most.
    A note's fields are rebuilt from its attest's own arguments (the price claimed, the band of the prices included,
    the table's day and spread, the committee the output's id) and held to the hash its output's script carries
    (`committee_build::day_note_written`); the notes of the leg's market are kept (another market of the hour writes
    its note on the same table), each found where it stands now at its address under the committee's id, and its file
    written to the folder as `day write` writes it, where `day_note_of` reads it. A note's file given to the folder that
    says no DAA (`day write` and a member's loop write theirs before the transaction lands; the loop read none such, live
    run 44) is first confirmed at the node, standing at its address under the committee's id, and the node's facts are
    written into it; without a node it is said and not read. A member's loop writes its note's file to its own folder
    (`--dir`) as well as to the out dir (live run 44: `kpf-out` alone). Rebuilding the note from the members'
    posts instead (`Attestation::collect`) was weighed and not taken as the way: two notes of one day differ by the
    signatures their writers collected, so a note rebuilt from the posts the loop reads may be none that stands, and
    the posts too are read only within the log. Not found, it is said (an alarm 1,800 DAA after the day): no epoch
    table of the committee held; no day table of D at the node for the tables held (a roll by other members or another
    roller than the tables known); the table where its roll wrote it (no note yet); a writing of the leg's market
    older than the log behind a later writing of another market of the hour; a note at no output. Each round looks
    again while the folder holds none; with job `days` the loop writes one where none stands (decision 40).

**After live run 44** (docs/LIVE-44.md, its first, seventh and eighth findings), at the command line; no script changed:

32. **The writer's guard.** A call written in the money at the least the match asks (the maintenance's rate of N_s) stood
    below its line from the match and was liquidated in the loop's first round. `order place --series --direction short`
    and `sell --series` take a price of the market, `--price-file FILE` (one price, as `book` reads its index) or
    `--feed-log FILE` (the feed's newest reading; `--feed` names a feed's definition elsewhere), and refuse the order
    where the writer's due there, its margin and the premium at its own limit less what the option is worth exercised
    there, is below R at the liquidation's rate as the companion counts it (`Position::line`), saying the least margin
    that stands at that price: R and that worth less the premium, or the maintenance's rate of N_s that a match asks
    where it is more (`option_cmds::writer_at`). `--force` sends it, said; with no price given, one WARNING line. The
    match's script reads no price and is not changed: whether a match should hold the writer to R stays open (the run's
    question). A match at a better premium than the writer's limit only adds to its due.
33. **A statement's time from the node.** A close given a grid time two steps ahead was refused before its lock time
    ("usable from ... about 5.0 s"); one given the present grid time landed late. `position withdraw`, `position close`
    and `position liquidate` of an option position take `--next-grid` with no log in place of `--t0`: the node's DAA
    score read on the connection the command keeps, the present grid time where it leaves 50 DAA or more of the max
    delay (the loop's room at the day, decision 27), else the next, no earlier than the stater's own time; the price is
    `--price` or the day note's. Every option command waits for its transaction's lock where it is 120 DAA or less ahead
    of the node (a statement's `t0`, given or chosen; an input's age), then sends; further ahead it is refused as built.
    A futures or token position's `--next-grid LOG` is unchanged; the parser takes `--next-grid` with no value where
    another option or the end follows.
34. **A series' order cancelled.** `order cancel` (its owner's key) and `order refund` (anyone, from its expiry) of an
    order of a series' book are `KpfOrderCancel`'s, as of any order that names no reserve (2.2): its `cancel` and
    `refund` read the order's fields and its template's hash, no terms. The series is the one the order's file keeps, or
    `--series` where it keeps none, held to the order's hash; `--market`, where given, to the series' terms. A market's
    order's cancel and refund take the same end (`bilateral_cmds::order_ended`).

**The loop's other duties of 8.1** (`bwatch_option.rs`: `keeps`, `days_duties`, `notes_found`), decided while building:

35. **A series' order ended at its expiry** (8.1, 2; 2.2). A new job, `days` (`--jobs ...,days`), off unless named, as
    `close-both` is: its duties spend the funder's coins on other participants' orders and on the committee (decisions 39
    and 40). From its expiry, each order of a series' book in the folder (its file keeps the series) is ended by
    `order cancel`'s and `order refund`'s builders (decision 34): cancelled where the loop holds its owner's key (`--key`,
    or the funder's), all it holds back to it; else refunded, its owner paid all but one min fill's share of its tip,
    which is the funder's, on a coin of the funder that landed at or after the expiry (the script reads one; where the
    funder has none, an alarm each round until one comes: the loop sends itself no coin). With a node, an order that
    stands at its address no more (matched, cancelled or refunded) goes to `spent/`. What the loop sent of the days is
    kept in its state (`done`) and not sent again for 600 DAA while it may land, never again offline. A delegate's loop
    refunds; it holds no owner's key to cancel with.
36. **The writer's surplus, where its owner says** (8.1, 1, job keep): the futures loop withdraws nothing, and the one
    surplus the tool withdraws by itself is the futures one-pass's after a net, by `--withdraw-surplus` (review T32-5),
    refused to a delegate. The owner says it so here too: `executor run ... --withdraw-surplus`. Where the loop holds the
    key of a side that wrote an unended option of a watched position, all above its floor (`take_max`: the greatest of R
    at the line's rate, W and the ask) is withdrawn, at the newest grid reading of its market moved against the side by
    the most spread a citation carries (as the liquidation's), at that grid time where it leaves 50 DAA or more of the
    max delay (decision 33's room; else at the next), no earlier than the side's own time; only where it is 1 KAS or
    more (the futures pass takes 0.1 KAS, once; the loop looks every grid time, and a withdrawal and its apply cost
    about 0.0175 KAS). Sent and not waited for, as the liquidation. P183-O's writer at 9: 9.75 KAS (W keeps 5.25),
    judged right by the holder's loop.
37. **The holder's line set by the loop** (8.1, 1; 2.6). Where the loop holds the key of a side that holds an unended
    option more than T before its day (within T the worthless line counts whatever the leg says), a withdrawal of no
    amount writing the other line, at the reading and time of 36, where the side stands below its line at the line's
    rate on the line its leg says and the other asks less there. Not whenever the other asks less: each writing is a
    statement (a bond held a dispute period, about 0.0175 KAS of fees, the position busy meanwhile), and a line matters
    only near it. Not where the side stands below its line at the liquidation's rate: the end reads R of the line as it
    stands, so that withdrawal would be WRONG; said, an alarm. So on a position of one option leg a holder with any
    margin beside its premium is never below its worthless line (its due is its margin and the option's worth, R the
    worth and a sompi), and one with none is below it by a sompi and cannot write its line; the line matters with a
    hedge (O2), and on the exercised line out of the money: a call at 10 held on the exercised line with 9.7 KAS, at
    9.5 (9.4886 moved against it), R 10.3327 KAS on that line at the line's rate and a sompi on the worthless:
    written worthless, which the writer's loop judges right.
38. **Coins before D - T** (8.1, 1; review R1, L6). T is the position's statement life (`options::statement_life`, 2,500
    DAA at the tool's terms). Where the loop holds the key of a side that holds an unended option on the exercised line,
    from D - 2T to D - T, at the newest grid reading moved against the side: where its due would stand below its line at
    the line's rate counted at D - T (the option then on the worthless line), the shortfall, a note's least (0.2 KAS) at
    the least, is added to its margin by `KpfBiDeposit`, which takes the marked fixed part unopened (3.2): a builder of
    its own, `option_build::option_deposit` (the futures one's with the option position's hash). On a coin of the
    funder that landed at or after the position's cooldown and holds the amount, the fees and 1 KAS of change; sent and
    not waited for, killed past D - T; the position busy meanwhile. The window is T long so that the coins land with a
    statement's life to spare; a move after the window's last round is not covered (each round in it adds what the
    price then asks). On the worthless line nothing lapses. `position deposit` of an option position stays refused at
    the command line (O1).
39. **The roll in D's epoch** (8.1, 3; 2.8, 2; job `days`): from the middle of the epoch holding D (the members' loops
    roll where no epoch table covers the present, so at its start) to the end of the epoch after it (whose roll writes
    D's table one epoch back, decision 2), read from the committee's file of `--committee` (its epoch and its start:
    needed; without it, said within an hour of D), with a node: where no day table of D stands for the epoch tables the
    loop holds (those of `--epoch-table` and of the rolls followed on chain), the committee followed on chain is rolled
    to the present's epoch where that roll writes D's table (`committee_build::roll_days`, as a member's loop rolls it).
    The funder pays the tables (epoch tables and day tables of 1 KAS each and the fee, about 6 KAS at the tool's
    terms), which name its key, so their retires pay it back; the day tables are kept in `DIR/rolled.jsonl`, and the
    loop retires none (`day retire` by hand, thirty days after the day). Where the committee stands in the present's
    epoch already, D's table was written by a roll whose members or roller the loop's tables do not name, or by none:
    said, no roll. Once (`done`).
40. **The day note written by the loop** (8.1, 4; job `days`), from 1,800 DAA after the day (`NOTE_LATE`, the alarm's
    time: members' notes came 84 to 92 s after the day in live run 42, so the loop seldom writes a second): where the
    finding of decision 31 finds no note of the leg's committee, market and day, the note is built as a member's
    `--day-notes` builds it, the code now one (`posts::day_note_due`): the members' posts of D at the quorum of D's epoch
    table, the day table found by the tables known, a table spent already read back for a note of the market (another
    market's notes alone leave this one to write; writings not all read back wait a round), another writing waiting at
    the node waited for. Paid by the funder (1 KAS kept for good, and the fee); its file written to the folder before it
    lands (no DAA) and confirmed by the next round's finding. Once (`done`). The alarm of decision 31 stands where none
    is written.

**After live run 45** (its three findings in the loop; `bwatch.rs`: `spent_by_folder`, `stands_at`, `refused_aside`,
`unlanded_aside`, `Spent::order`; `bwatch_option.rs`: `bound_spends`, `landings`, `series_orders`), as the reference
holds it (`vendor/kob`: outputs followed by their outpoint, the node's list of outputs the truth); no script changed:

41. **An object a file of the folder spent goes to `spent/`** (the first finding: a holder's withdrawal sent by hand,
    `position withdraw --line exercised`, spent the position about 1,300 DAA before the loops began, which begin their
    reading of the chain at the node's present; its files were copied into the folder, read and applied, and the
    position stayed in the folder as live). Every object file the tool writes says what its transaction spent
    (`spends`: the outpoints of its inputs, `tcmds::file_of`). An object file of the folder (a bilateral object of
    either form, a series' order, a token object, an option object) goes to `spent/` where a file of the folder whose
    landing is known (its DAA, or the node lists it) or a file of `spent/` (it stood, so what wrote it landed) says its
    transaction spent that object's output. An option statement whose file says nothing of it (written before, as the
    run's) spent the option position of its covenant id whose amount it holds and which, bound by its kind, side, time
    and stater, is the position it binds; a disputed statement, the statement of its id it disputes
    (`opt::bound_spends`). An output the node lists is never moved. With a node, after the round's reading of the chain
    (what the reading follows it moves itself, what it did kept under the block that accepted it); with none, each
    round. A move by a file given by hand is kept under no block: a reorganization that takes its spender out brings the
    object back only where the reading read that spender (its act, docs/LIVE-36.md "Undone means"); else by hand.
42. **What stands no more and whose spender is not found goes to `gone/`, said once** (the same finding: at the day
    both loops closed that position every round, 255 refusals "an orphan where orphan is disallowed", tried again 5 to
    40 DAA apart until killed). Where an output is, `bwatch::Stands`: the node's list; else whether the transaction that
    writes it waits there, whether a waiting transaction spends it, and the list again (a transaction taken in a block
    between the questions). (a) At the loop's first reading of the chain that reaches the present, of each process (one
    that begins at the present knows nothing before it; one of a folder read before, nothing older than the chain it
    keeps): an object the node does not list whose spender is found neither waiting nor in the chain read (the walk not
    cut, nothing ahead), and that no file of the folder spent (41), goes to `gone/`; so does an object of no landing
    that the node does not list, whose transaction does not wait there and that nothing waiting spends (spent before,
    or never landed). At the later readings such an object is said every round, as before (review T36-1: a lie's
    spender is read whatever it costs). (b) A send of the loop refused by the node as spending what is not there
    (`refused_input`: an orphan, an output already spent): each of its inputs that is a folder object's output is
    looked for at the node, and one of `Stands::No` goes to `gone/`, said in the send's error (the round's one alarm of
    it); one a waiting transaction spends stays, its spender read when it lands. To `gone/`, not `spent/`: the place
    the registry's reader keeps for what stood and stands no more with no spender read (docs/LIVE-36.md), not undone by
    a reorganization (there, difference 8). The alarm names the output, and says: where it was a position of the
    participant's or a statement on one, find what spent it and dispute it by hand by its last time, or give the folder
    the files of what spent it; a file of `gone/` comes back by hand.
43. **A watched option file of no landing confirmed at the node, each round** (the second finding: a statement copied
    in with `daa` null alarmed "an option statement on your position has no landing in its file: give --node, or its
    DAA" every round, 473 times, though the loop had a node). With a node, before the duties on option objects, each
    such file that is not of a send of the loop's waiting to land (`landings`): listed, its landing written into it,
    as decision 31 confirms a day note's file, and read this round; its transaction or a spender waiting at the node,
    said; neither, to `gone/`, said once (42). The alarm "give --node" is said with no node alone.
44. **A series' order followed on the chain** (the third finding: the owner's loop cancelled its order at the expiry,
    the cancel landed and the order's file stayed in the folder; the other side's loop said twice "not refunded: no
    coin of the funder landed ..." of an order the cancel was ending). The reading of the chain lists the folder's
    orders of a series' book with the watched objects, of any owner (and a loop that listens watches their addresses):
    an order's landing is written as the node lists it, and one that stands no more is followed to its spender (a cancel and a refund spend a copy of `KpfOrderCancel`,
    which the walk reads) and moved to `spent/`, what was done kept under the block that accepted it; one whose spender
    is not found (a match: the copies of `KpfOrderMatchOption` are not walked) goes to `spent/` as well, said. Decision
    35's look at the node now comes before what was sent lately: an order a waiting transaction spends is ended by it,
    nothing sent and nothing said as failed; one not listed goes to `spent/` where it landed, else to `gone/`.

**After live run 46** (the market of hour 12, its day D at DAA 647,568,000, epochs of 3,000 DAA; the six loops given
`--committee` of a roll about ten rolls before the day, the members rolling each epoch in turn, each with its own key as
the tables' payee; the roll into D's epoch, which wrote D's day table, landed at about D + 1,200): no loop found or wrote
the note, and every round from D alarmed "no day table of DAA D stands at the node for the members and the roller of
the epoch tables known", "the committee stands in the present's epoch ... already", later "the day's epoch and the one
after it passed unrolled", and once "the roll of the committee to DAA D was not read (its transaction ... is older than
this reader's log)". The loop followed its committee only from the day on (decisions 31 and 39), and then: the roll into
D's epoch had landed after the loop's log was read that round, so its transaction was not read (`posts::body_at` walked
back from the log's oldest block, never forward); its output then stood, and a standing output is not read again, so its
tables (named by the member that rolled) were never known; and a follow that jumps several rolls at once (from a file,
after a restart) reads the newest alone. In `cfollow.rs`, `posts.rs`, `ccmds.rs` and `bwatch_option.rs` (`committees`,
`roll_built`); no script changed:

45. **The committee followed each round, its record in the folder.** With a node, each round before the day notes and
    job days (8.1, 3 and 4), the committee of each watched option leg whose note the folder lacks, of a day to come or
    passed, is followed on chain from `--committee`, `--epoch-table` or the folder's record (`committee-ID16.json`)
    (`bwatch_option::committees`, `cfollow::follow_at`): while the newest output known stands, one listing a round and
    no reading of the chain; once it is spent, the log is read and the committee followed to its newest output, each
    roll read as it comes. The record keeps the newest output, the tables learned and what is not read yet, so a
    restart begins where it stopped, whatever file `--committee` names (a later file given is followed from instead).
    `Followed::standing` says whether the newest output known was seen standing this round: the committee followed to
    the present.
46. **A roll not read is read again.** A transaction listed at a DAA score no older than the log's window and not in it
    (it landed after the log was read this round) is read on along the chain from the log's newest block
    (`posts::body_at`, `accepted_after`: `getVirtualChainFromBlock` with the accepted ids, eight answers at the most).
    A roll whose transaction is still not read (or any transaction of the committee the follow needs) is kept in the
    record (`unread`) and read each round (at the chain block of its DAA score, else on the chain from its epoch, as
    47 reads), eight a round at the most, until it is read, its tables serve no more (three
    epochs; a day table's life for a committee that writes them) or it was looked for 32 rounds (said, given up). A
    committee file's own output that stands and was never read is read once for its tables.
47. **The rolls between, and every member's key.** From the newest step found (at its address or in the log's blocks),
    the steps between it and the output followed from are read back along the committee's own inputs (the input that
    runs the committee's entry spends the output before), each from the chain whatever the log holds
    (`posts::tx_since`: the chain read on from a block at or below the epoch of the committee it spent, which a roll's
    lock time and every later step land at or after), 64 back at the most, their tables learned. And a day table (and an
    epoch table of another epoch, `posts::table_for`) is looked for by every payee a table known names and by every
    member's key of that table (a member's loop rolls with its own key: `roll_duty`), the addresses listed together (one
    listing where none stands); the committee's member table as followed (`Followed::seed`, naming no payee) is one of
    the tables it is looked for by. Not looked for: a roller that is neither a member nor named by a roll read (another
    participant's loop rolling with its funder's key, decision 39), whose roll is found only by its reading.
48. **Decision 39 on the committee followed to the present.** Where D's day table stands for a roller known, no roll.
    Where the committee's newest output known was not seen standing this round, nothing is concluded and nothing built:
    said, not alarmed, looked at again next round (a roll of a spent output is refused by the node as an orphan; before,
    it was built). Followed to the present: where it stands rolled at or past D's epoch, the roll into that epoch (or
    one past it) wrote D's table where the committee writes any, so a table not found is said as such, an alarm (no
    roll now writes it), never "passed unrolled" (the run's alarm of an epoch a member had rolled); "passed unrolled" is
    said only where the committee followed to the present stands before D's epoch and the roll now writes no table of
    D (its member table changed since its last roll, or the two epochs passed).

**The registry's folder and the Indexer** (`bsync.rs`, `bsync_option.rs`; the loop's code shared, no script changed),
decided while building:

49. **What an option object is on the chain, to a registry's folder.** Every option object is under the registry's id: a
    series' order is placed through one of its anchors, the match spends two of them and writes the position under the
    same id, and every later object keeps it. Its file is `option_cmds`' (`option`), read where its library and id are
    the folder's. Nothing new is walked: every option operation spends a copy of a script of the library (the seven are
    among `bilateral_lib_known`), which the registry's walk already follows. What a transaction made of an option object
    it spent (one of the folder's, or one a loop keeping the same folder put in `spent/` first, as live run 37 for the
    bilateral ones) is read by the loop's own reading, `bwatch::option_candidates` (what `made_of` holds to the outputs:
    a statement, an addition and a hand-over of a position; a dispute, an apply and a void of a statement; an answer, a
    lapse and a dismiss of a disputed one), each candidate held to an output's script; an output nothing rebuilds is
    said and owed, as any. The objects go to `spent/` and `gone/`, come back from `spent/`, and their files go to
    `undone/`, by the rules of the others (`classify`; `follow.rs`'s acts). A loop whose `--dir` is its `--sync-dir`
    follows every option object of the registry on the chain, as it follows every option file of its folder (decision
    30), and acts on the watched keys' alone.
50. **A series' order and its match.** A placement through an anchor whose payload is a series (`kpf-series-1`,
    `Series::from_payload`) of the order's template is written as `order place --series` writes it (its `series`, kind
    series order) and is never said "of terms not known here"; the series is kept in `DIR/series/HASH.json` as `series
    create` writes it (not undone by a reorganization: a fact of its bytes, as `terms/`). A match (`KpfOrderMatchOption`)
    is rebuilt from its copy's arguments (the series' 228 bytes, each order's owner and numbers, the units, the premium:
    `bwatch::option_match_made`) at its two orders' landings, read as a futures match's are (`order_landings`: the
    walk's, else the folder's files'); with one known alone the other is tried at it and a DAA either side, and no
    further (an option order has no fee clock to search by; only an order placed before the reading began and whose file
    was not given lacks one), else said. What rests of an order is written with its series. With the orders' files
    written so, `book --series --dir DIR` reads the registry's folder.
51. **An option trade is a line of `DIR/options.jsonl`, not of `trades.jsonl`**: `market candles` draws `trades.jsonl`'s
    prices as the market's, and a premium is not one. A match's line: `kind` "option match", the market, the series'
    hash, call or put, the strike, the day, the premium a unit as `price` (sompi, a string as a trade's), the units and
    the scale, the DAA and the transaction; written where the position is rebuilt. The file's lines are kept under the
    act of the transaction that added them, as the trades' are (`follow::OPTIONS`; `Shot` counts both files), so a
    reorganization takes them out.
52. **A close at the day.** Where `KpfStmtApply` spends an option statement and writes nothing under the registry (its
    end's payments alone), and the statement is a close stated at or after its option's day, each option leg ended at
    that time is a line `option close`: its series (the position's terms and the leg's, as the match wrote them), the
    price the close stated for it (its row's: the day note's, else it would have been disputed and answered wrong), its
    units and scale, the statement's `t0`, the apply's DAA. Not a line: an end before the day (a whole liquidation, at no
    day's price), a withdrawal or a step applied (the position goes on), a close answered wrong or voided (no apply ends
    it).
53. **The day notes.** A note stands under the committee's id and is written by a day table's attest, which the
    registry's walk does not read. (a) An answer of an ended price (`KpfBiAnswerPriceOption` spending a disputed option
    statement of the folder, its point an ended option's price) shows the note's band in its arguments: the note is
    rebuilt from the leg's committee, market and day and that band, held to the output the answer wrote it again at (its
    script, under the committee's id: `bwatch::option_note_read`), and its file written as `day write` writes it, the file
    of the output it spent moved to `spent/`. (b) With `--epoch-table FILE ...` or `--committee FILE ...`, after each
    reading, the notes the folder lacks of the option legs of its objects (standing or in `spent/`) whose day has come,
    within a day table's life, are found on chain as the loop finds them (decisions 31 and 45 to 48: `notes_found_at`,
    which takes the folder through `NoteHome`) and written; the folder writes none (no job days, no funder), and what is
    not found is said, an alarm three minutes after the day. (c) A note's file given to the folder, or written there by a
    loop that keeps it, is read as any. A loop's `--sync-dir` passes neither flag to its registry's reading: the loop finds
    its own legs' notes, and every leg of the registry each round is a load on the node nobody asked the loop for.
54. **The page.** `market candles --dir DIR` writes `options.json` beside `trades.json`: the market's lines of
    `options.jsonl` and its day notes of `listing.json`, the newest first and two hundred at the most, each with its time
    counted from its DAA as a trade's, the strike and the price in KAS, the units at the scale, and whether it is settled
    (100 DAA deep). `web/chart/index.html` draws them in a table below the trades' (time, what, series, day, price,
    units), hidden where there are none.
55. **The folder's listing and line.** `listing.json` keeps `series` (each as `series create` writes it) and `dayNotes`
    (by market and day: the file, the committee, the price, the band, the landing). The line of each reading counts the
    series' orders (no more among the bilateral orders), the series learnt, the option positions, statements, disputed
    ones and day notes; the settled count includes the option objects.

**The registry's folder, shown** (`options_indexer_cli.rs`, the chain built at the command line, read in the process
against a node of a script): A's order for 12 calls at 0.5 and B's for 10, placed through two anchors; their match read
at the orders' landings, the position the match's, A's 2 units resting with their series, both orders in `spent/`, the
series in `DIR/series/`, one line `option match` (10 units at 0.5, the day, the strike); with `--committee`, the note of
the day passed looked for and said not found (no epoch table of the committee); B's close stating 12 at the day, A's
dispute, the day note of 11 answering it WRONG: the position again, the note's file written from the answer (11 KAS,
its landing the answer's) and listed by market and day; A's close at 11 applied: the position gone, one line `option
close` at 11; `market candles` writing the close, the note and the match; a reorganization taking the apply out: the
close's line taken out, the statement back from `spent/`. A match rebuilt from its copy's arguments at one landing alone
and not at a wrong one (`a_series_match_is_rebuilt_from_its_arguments`); a line of `options.jsonl` kept under its act and
taken out when undone (`an_option_line_is_kept_under_its_act_and_taken_out_when_undone`).

**The page's (c) numbers at the scripts**: 2.6's withdrawal floor (P183-O's writer at 9 withdraws 9.75, R a sompi, W 5.25;
9.76 answered wrong), 3.3's step at 11.1 (above, in base units) and its whole liquidation refused there (a step
restores) and taken at 11.45 (none does), the close at the day at 11 paying A 10.2 and B 5 and its price answered by the
day note, the bond of 3 KAS either side, the holder's line written by its own withdrawal and refused in B's, and R, W and
the lines of 400 random positions of one option leg each side at both rates as `options::Position` counts them
(`auditO1_statements`).

**The loop's duties at the command line** (`options_loop_cli.rs`, from files, no node; every transaction run in the
engine, none refused): A's close at 11 before the day (forged: the tool refuses it) judged WRONG by B's loop at its
option row (an exercise before the day), its end alone right, the point 1 disputed and answered WRONG at once, chained;
B's withdrawal of 9.75 at 9 judged right by A's loop, its end disputed by A and answered RIGHT by B's loop beside the
companion, applied after its period (B at 5.25), voided where it landed 150 DAA after its time; B's 9.76 at 9 (forged)
disputed at point 0 and answered WRONG at once; B's withdrawal stated at 8 where the feed reads 9 disputed at point 2,
its hint and the position's legs in the dispute's payload, said unanswered with no committee's price held, lapsed after
its period; A's loop at the feed's 11.1 states B's least step (between three units and four of base units: 3.3), at 11.5
the whole, at 9 nothing; at the day, with a day note of 11 in the folder, A's loop closes at it (A 10.2, B 5), at the
next grid time where its own has less than 50 DAA of delay left, and without a note says so (an alarm 1,800 DAA after
the day); B's close at the day stating 12 disputed by A's loop at its price and the dispute answered WRONG by the day
note, read and written again. Decisions 35 to 38: a series' order of A's cancelled by A's loop from its expiry and
refunded by B's on a coin landed after it (said where it has none); B's 9.75 at 9 withdrawn with `--withdraw-surplus`
alone and judged right by A's loop, waiting for the next grid time where under 50 DAA of delay is left; A's line written
worthless at 9.5 (exercised, 9.7 KAS) and judged right by B's loop, nothing at 11, and with no margin beside the premium
said at 11, not written; 0.2 KAS added to A's margin (exercised, no margin beside the premium) at 11 within T before
D - T, nothing before that window or on the worthless line.

**Live run 45's findings** (`live45_loop_cli.rs`, the loop run in the process on a node of a chain, every transaction a
command's dry run; each fails at the build before decisions 41 to 44): B's withdrawal landed before the loop's reading
began and its file given with no landing and no `spends`: the node confirms its landing and the position goes to
`spent/` by what the statement binds, nothing sent on it; not given, at the day with a day note: the position goes to
`gone/` at the first reading, no close sent (before: a close each round, refused); spent while the loop runs by a
transaction it does not read: the close at the day refused once, the position to `gone/`, no close again (before: seven
in 300 DAA). The withdrawal given with no landing, applied before the reading: with the file of the apply's position,
to `spent/`; without, to `gone/` (before: in the folder, said every round). A's series' order at its expiry in A's
folder and B's: A's loop cancels it, B's sends nothing while the cancel waits (before: a refund, refused), and once the
cancel landed both read it from the chain and move the order to `spent/` (before: it stayed in both). Three tests of
before leaned on what the decisions end: `posts_cli` and `auditIR13_posts_cli` wrote a disputed statement's file whose
outpoint was not its transaction's (the id written under a key the file is not read by; the loop acted on an output its
node did not list): corrected; `auditIR9_exposure_cli`'s close of a taken position gave the folder the match's position
and not the reserve the match wrote again, so the old reserve's file, which the match spent, now goes to `spent/`: the
reserve's new file given too.

**Live run 46's findings** (`bwatch_option.rs`'s tests, against a node of a chain answered from a table: a chain block
every 100 DAA accepting the transactions that land at it, its listing apart from its chain; each test fails before
decisions 45 to 48 with the run's own alarm): a committee given by its file ten rolls back, rolled each epoch by rollers
no table known or member's key names, the roll into D's epoch writing D's table; that roll listed while the chain the
node answers stops before it (the run's race): not read that round, read the next from the record, and the note a member
wrote at D + 1,500 found and written into the folder (before: "the loop holds no epoch table of the committee"), the
record standing where a restart begins; with no note and the members' posts of D at the quorum, the loop's note built
(decision 40); the transaction read on from the log's newest block once the chain reaches it (before: none); followed
after the roll past D's epoch landed, by its address or by the log's blocks, the roll into D's epoch read back along the
committee's inputs, D's table standing (no roll) and the note found (before: "stands in the present's epoch already");
after the race, in the epoch after D's with no roll of it, no roll and nothing said (before: "passed unrolled"); the
committee's output spent and no roll of it found: no roll built, said (before: a roll of the spent output built); a day
table a member's roll wrote found by a table that names another roller (before: none).

**Not verified**: anything on a node (the roll with a day table, a note's writing, a series matched, an end answered
beside a companion of 21,779 bytes at the floor fee: about 28.5 kB, above the paper's 10; the loop's statements and its
reading of option objects on the chain; a member's post for a disputed option price; decision 33's choice of a grid
time and its wait for a lock); a companion of several legs; the loop's finding of a day note on chain (decision 31:
shown against a node answered from a table in `day_notes_are_found_on_chain_from_the_day_table`, not run on testnet-10);
the loop's roll and note (decisions 39 and 40: their transactions built against such a node, signed, not run in the
engine nor on testnet-10); decisions 35 to 38 run in the engine from files, not on a node; decisions 41 to 44 on a
node run in the process, not on testnet-10; decisions 45 to 48 against a node answered from a table, not on testnet-10
(the loop's following each round, `committees`, is not run in a test: it reaches a node over its connection alone);
decisions 49 to 55 in the process against a node of a script, not on testnet-10 (a registry's folder that a loop keeps
too, `--sync-dir` its `--dir`, is not shown with option objects; the notes found with `--epoch-table` are the loop's
code, shown against a node of a table there, and only said not found here).

**For the node** (run by the founder): a committee of the new version, `kpf committee create --days ...`, its members
joined, rolled every epoch by their loops (`member run --answer ... --submit`); a market of it whose hour comes within
the run (`kpf series days --market M.json --node URL` says its next day); the members with `--post-days --day-notes`; a
library of 74 (`library create --form bilateral`); a series (`series create`), two orders (`order place --series`,
expiry before the day less 2,500 DAA), matched (`order match --series`); each side's loop over a folder holding the
position (`executor run --dir DIR --keys KEY --key KEY --feed-log MARKET=LOG --committee R.json --node URL --submit`,
or `--epoch-table T.json` of the committee, with `--jobs keep,watch,liquidate` where it liquidates); at the day a
member's note (`--day-notes`), or one written by hand (`day write --market M.json --day D --epoch-table T.json
--from-chain --node URL --submit`), which each loop finds on chain and writes to its folder (decision 31): the first
loop to round closes at it, the other judges that close. With `--jobs keep,watch,days` and `--committee R.json`, a loop
rolls the committee in D's epoch where no member has by its middle (decision 39; stop the members' loops for it), writes
the note three minutes after the day where no member has (decision 40; members without `--day-notes`), and ends the
series' orders of its folder at their expiry (decision 35); with `--withdraw-surplus` the writer's loop withdraws above
its floor (decision 36). Beside them, `registry sync --dir REG --lib GENESIS-tx.json --registry R-tx.json --node URL
--committee R.json` from before the orders (decisions 49 to 55): the series' orders with their series and `DIR/series/`,
the match's position (the same bytes as the command's file) and its line in `options.jsonl`, every statement, dispute and
answer after it, the day note found on chain once a member wrote it (or rebuilt from an answer that read it), the close
at the day's line once applied, `listing.json`'s `series` and `dayNotes`, and `market candles --dir REG` with the page
showing the options' table; the folder owing nothing at each reading. The holder's line (37) and the coins before D - T (38) ask a held option on the exercised line
or near its line: a put held against futures waits for O2; on one leg, a call held on the exercised line by hand
(`position withdraw --line exercised`), the price then out of the money.

## As built: before O2, the migration, and O2 (13 December 2026)

Built from `c3d1dac` by one builder of the tool; nothing run on a node. Of section 10: **the migration** (a futures
market's book on the committee that writes day tables, the old book taking no new order; decision 56) and **O2** (the
merge of 3.4, the companion of several legs and its two ends, the merged position's statements at the command line and
in the loop, its ended options settled and dropped at their day; decisions 57 to 66), in the library of the live forms
(**78 names**, 8 KAS a copy). Not built: the reading of a merge or a drop on the chain, by the loop and by a registry's
folder and the Indexer (decision 65); a price a market for a position of legs of several markets at the command line
(decision 60); a drop by a withdrawal as 8.1, 5 wrote it (decision 59: by an entry of the merge beside the day note);
the testnet run (below).

| Piece | Where |
|---|---|
| The migration: `market create --from OLD.json --committee NEW.json` (the old market's terms, feed and index on the new committee; OLD marked `movedTo`); `order place`, `buy` and `sell` on OLD refused, `book --market OLD` listing the new book | `crates/kpf-cli/src/ccmds.rs` (`market_moved_cmd`, `book_moved`, `book_open`), `bilateral_cmds.rs`, `either_cmds.rs`, `entrance.rs` |
| `KpfBiMergeOption` (its `merge` and `drop`), `KpfBiRiskOptionLegs`, `KpfBiAnswerCloseOptionLegs`, `KpfBiAnswerWithdrawOptionLegs` (`KpfBiAnswerWithdrawOption.sil` compiled with the address of the companion of several legs) | `contracts/`, pinned in `contracts/artifacts/option2/`; the library's genesis writes them after the seven (`option_artifacts::OPTION_LEGS`, `bilateral_build::lib_has_option_legs`) |
| Their model: the companion's head of two rows or more (`risk_head_legs`, `leg_of`, `eval_at`), the merge and its refusals (`option_merge`, `merge_refusal`, `MergeIn`, `OptionBilateral::of_futures`, `plain_hash`, `turned`, `shape`), the drop (`option_drop`); `option_stmt::risk_head` of two rows or more; `liq_or_step` of several legs | `kpf_protocol::option_legs`, `option_stmt` |
| Their builders: `option_merge_tx` and `option_merge_as`, `option_drop_tx`; `end_names` (the end and the companion of a statement by its rows); `risk_args` with the legs' shape | `kpf_protocol::option_build` |
| The command line: `position merge` of a position of options (`--position`, `--with`; `--alone`, `--both`), `position drop --leg K --day-note N.json`; `position withdraw`, `position close` and `position liquidate` of several legs (a price a leg: decision 60; `--leg K` of a part); `statement answer` beside the companion of several legs | `crates/kpf-cli/src/option_cmds.rs` (`merge_cmd`, `drop_cmd`, `leg_prices`) |
| The loop: an end of several legs answered beside its companion; the ends of several legs walked; a merged position's ended options settled at their day and dropped (decision 59) | `crates/kpf-cli/src/bwatch_option.rs` (`answer_built`, `closes`, `settle`, `dropped`), `bwatch.rs` (`WALKED_OPTION`) |
| Tests | `crates/kpf-cli/tests/options_cli.rs` (`a_futures_market_moves_its_book_to_the_new_committee`); `crates/kpf-protocol/tests/auditO2_merge.rs` (7: `merge_covered_call`, `merge_protective_put`, `merge_asks`, `merge_never_below_line`, `merge_companion_is_the_model`, `merge_drop_an_ended_option`, `merge_sizes_and_masses`); `crates/kpf-cli/tests/options_merge_cli.rs` (`a_covered_call_merged_and_withdrawn`); `options_loop_cli.rs` (`the_loop_settles_a_merged_positions_options_at_their_day`); the library of 78 pinned in `either_engine.rs` |

**Bytes** (m: the manifests; the paper's 3.4 asked one script of 3,200 by my reading and 5,119 at four times, and
decision 10 two):

| Script | Built | Stack (of 244) |
|---|---|---|
| `KpfBiMergeOption` | 5,819 (its `merge` alone, before `drop`: 4,120) | 202 |
| `KpfBiRiskOptionLegs` | 71,871 | 95 |
| `KpfBiAnswerCloseOptionLegs` | 2,671 | 136 |
| `KpfBiAnswerWithdrawOptionLegs` | 4,159 | 141 |
| **O2, the library** | **84,520** | |

**Transactions** (m, `auditO2_merge`, size; compute mass; storage mass): a merge 7,749; 10,249; 4,319. A statement of two
legs 6,106; of five 6,833. An end of two legs answered beside the companion 78,908 to 78,910; 84,298 to 84,598; 17,524 to
34,417. An end of five legs 78,608 to 79,971; 85,798 to 86,261; 10,477 to 17,177. A drop 7,526; 10,196; 44,319 (the day
note written again, as an answer by the note). **The library**: 78 names and 88 outputs at the genesis, 7,835 bytes and
316,336 grams at 11 KAS a copy, 435,002 at the least copy, (78 + 2 + 2 + 6) x 4 x 10^12 / 450,000 = 7.82 KAS: **8 KAS a
copy** (7.47 for the 74 of O1).

**Decided while building** (the page leaves each open, or the compiler decided it):

56. **The migration** (review R2, N4; 10). `market create --from OLD.json --committee NEW.json` writes the old market's
    terms whole (its feed's hash, its parameters, its index) on a committee that writes day tables, a new market id: a
    new book. A parameter beside `--from`, the old committee itself, a committee that writes no day tables, a feed not
    the old one's and a second move are refused. The old file is marked (`movedTo`: the new file, its id and committee),
    and from then `order place`, `buy` and `sell` (either form, a side behind a reserve or not) on it are refused, saying
    the new book's file; `book --market OLD` lists the new book. No position is moved: the old book's end as they are,
    and their sides close and enter again on the new book where they want them netted with options. The members serve
    both committees (a `member run` for each) until the old book's positions have ended: no command of the tool knows
    when that is, so it is said, not held.
57. **A futures leg beside options is of an option leg's committee** (S16): `position merge` refuses a futures leg of a
    committee no option leg of the merge is of, saying the book moved. The script does not hold it: a leg of another
    committee is a market of its own in R (its group never nets with the options), so the merge is safe and only useless.
58. **Five legs at the most.** The companion of several legs unrolls its loops, so it grows with the most legs it
    takes, not with the legs shown: measured at the first compile 30,642 bytes for two, 44,438 for three, 58,428 for
    four, 72,612 for five and 86,990 for six. Its end beside it is the companion and about 8,000 bytes: five legs measure
    79,971 bytes and a compute mass of 86,261 (storage 17,177), within the node's standard 100,000 (LIVE-44's finding 11
    had a 28,479-byte end accepted); six would be about 95,000 bytes and above 100,000. So `KpfBiRiskOptionLegs` and the
    merge take five, the merge refuses more, and every end of a position of two to five legs carries the companion of
    five (about 84,000 of mass, 0.08 KAS at the floor fee, whatever its legs). A statement of one row is answered by
    O1's ends beside `KpfBiRiskOption`, of two or more by the ends of several legs beside `KpfBiRiskOptionLegs`: each
    refuses the other's rows, so each point has one answer (S9).
59. **A merged position at its options' day** (8.1, 4 and 5). The loop does not close a position that holds a futures
    leg at its options' day: the futures leg goes on. Its ended options are settled by the side's withdrawal of no amount
    at the newest grid reading moved against the side (as decision 36's), every ended option at its day note's price
    (their payoff moves between the margins; an ended option adds nothing after). Then each option whose entry is its
    day note's price is dropped, by anyone, beside that note: `KpfBiMergeOption.drop`, the note spent by its own `read`
    and written again; the position keeps one leg at the least, its count one less, all else as it was. The page asked
    the drop of a withdrawal; the built statement writes the count as it was and its row answers pass no leg by in a
    withdrawal, so a drop by a withdrawal is a new statement, row answer and end, where the drop beside the note is an
    entry of 1,700 bytes and needs no price: the leg entered again at the committee's price of its day moves no more. It
    is neutral but for this: kept, a later row of that option could be stated within the note's band rather than at its
    price.
60. **A price a leg at the command line.** A statement on a position of options states each leg's row at `--price`, but
    an option ended at `--t0` at the price of `--day-note` (of its market, committee and day); the legs are of one
    market (a position of several markets is refused at the command line, the loop stating it from each market's feed).
    `--leg K` names the leg a part cuts, the first by default.
61. **The loop's step of several legs**: of every leg whose least cut restores the side, the one whose cut is worth
    least (its fee and what leaves are least); else the whole.
62. **The search of several legs** tries, for every unended leg of two units or more, one unit, all but one and the four
    whole numbers around each of five corners on the line through the cut of none and the cut of all: the group's losses
    at L and at U equal, each nothing, the lines' part at what the pot cannot pay, the fee at its least. The fee at the
    whole's is no corner here: a cut below a leg's units is worth less than that leg, which is in the greater notional, so
    that bound never binds. Over random positions of two to five legs the companion found a cut wherever the model's
    search (which keeps that corner, and two numbers around each) found one (`merge_companion_is_the_model`: 179 of 1,026
    sides below their line).
63. **A cut counted by multiples.** Each leg is kept as the multiples, -1, 0 or 1, of its worth at a, at the line's L and
    U and at K that make its gain to each side and its line's part: an option's worth exercised at a price keeps its
    sign for every number of units (the notional rounds down alike at p and at K), so the multiples of the whole leg hold
    for every cut. A cut changes its leg's group alone; the others' worse losses stand.
64. **The counter margins and the base** (3.4, Q14): summed by a merge of one key or of none, each the greater of the two
    by a merge both sign; the bases summed, a futures position's base nothing.
65. **What the loop reads of a merge.** The loop's walk does not rebuild a merge from the chain: the merged position's
    cooldown is the later of the two positions' landings and two max delays, and the walk of one object holds the other's
    landing nowhere. The merge's file, given to a loop's folder, moves the two positions to `spent/` by the outpoints it
    names (decision 41); without it they go to `gone/`, said (42). The drop's file the same.
66. **A futures position read by the merge** is its built fixed part (`blake2b(terms + push(root))`), legs of 111 bytes,
    no base, and no flag of a holding fee (an option position has no fee leg: 2.5); the one position is of options at the
    first's object, the first's keys and periods, its fixed part marked with the bases summed.

**The page's (c) numbers at the scripts**: 2.6's table of the covered call (P's R 5.00 at 10 and 0.75 at 11.5 at 5 %, two
sompi more: one a leg) and the protective put (9.50 at 9 on the worthless line, nothing on the exercised), on positions
the merge wrote; the covered call keeping W, 5.75 of N_s 115, in a withdrawal at 10 (3.4: 19.25 of 25 taken, a sompi
more WRONG); a step of its futures at 8.5 RIGHT and its whole WRONG there, the whole at 7 RIGHT; its close at the day
(P 35, Q 0.2 at 12) RIGHT, its call's price by the day note and its futures row RIGHT; a merge never puts a side below its
line in 4,000 random pairs (3,618 sides standing in both, all standing in the one); R, W and the lines of 2,400 random
sides of two to five legs, of two markets, cuts among them, the companion's and the model's alike.

**Not verified**: anything on a node; the loop's settlement and drop against a node (shown from files, its transactions
run in the engine); a merge by `--both` signed by two parties apart (the command takes both keys in one process).

**For the node** (run by the founder): the committee of the new version and its members; a futures market of it, made by
`market create --from OLD.json --committee NEW.json` where an old one stands (its old file then refuses new orders); a
library of 78 (`library create --form bilateral`).
- **The covered call.** P writes Q calls of a series of that market (`order place --series`, `order match --series`); P
  long futures against Q on the same market (`order place --market`, `order match`); `position merge --position FUT
  --with OPT --script COPY` (by nobody where neither side stated; `--alone` or `--both` else); P and Q's loops over a
  folder holding the merged position, the day note's file found on chain as before. Before the day: P's withdrawal of
  its surplus (`--withdraw-surplus`: W kept), disputed by hand at point 0 and answered by the end of several legs
  (about 79,000 bytes, a mass of about 84,000: whether the node relays it at the floor fee is the run's first measure);
  Q's loop with `--jobs liquidate` stepping P's futures on a fall. At the day (with `--feed-log` for the futures price
  and `--jobs keep`): the call settled by a withdrawal of no amount at the note's price, applied, then dropped
  (`position drop` by hand where the loop's is not wanted); the position goes on with the futures leg alone.
- **The protective put.** P holds Q's puts and is long futures against Q; merged the same way. P's loop writes its line
  exercised where P stands below its line on the worthless one (decision 37 on the merged position: the hedge counted),
  and adds coins before D - T where the credit lapses (decision 38); at the day the put settled and dropped as above.

## After live run 49: a day note spent and written again (13 December 2026)

Live run 49 (testnet-10): two merged positions, a covered call and a protective put, of one market and day, each in its
own folder holding the day note's file (`0559ba7b-out1-day-note.json`), both settled at the note's price. The covered
call's loop dropped its call (decision 59): the drop spent the note and wrote it again at its output 1. The loop wrote
that note's file into its out dir alone, not into its folder, and left the old file there. The protective put's two loops
then built their drops on the old note's output: the node refused 84 sends as "an orphan where orphan is disallowed",
tried again up to 40 DAA apart, until a person copied the new note's file into the folder and moved the old one to
`spent/`; the drop then landed at once. Decision 42's look at a refused send's inputs took no day note for a folder
object. In `bwatch_option.rs` (`notes_followed`, `note_again`, `dropped`), `bwatch.rs` (the round, `refused_aside`,
`spent_by_folder`), `ccmds.rs` (`day_note_free`) and `option_cmds.rs` (`position drop --dir`); no script changed. Tests:
`crates/kpf-cli/tests/live49_drop_cli.rs` (`two_drops_on_one_day_note_are_sent_one_after_the_other`,
`position_drop_reads_the_note_where_it_stands_now`), on a node of a chain run in the process. Not run on a node.

67. **A day note's file followed to where the note stands.** Every spend of a day note is a reading that writes it again
    (2.8, 3; decision 59), of the same fields, so at the same address and under the same id: the note's newest writing
    is what the node lists at that address, whoever spent it (a drop of another folder's position, an answer, anyone's).
    It is followed by that listing, not by reading its spender. With a node, each round of the loop (before the day
    notes are looked for, decision 31), at each reading of a registry's folder that looks for notes (decision 53), and
    for a send of the loop the node refused as spending what is not there (decision 42, b; of the notes it read): the
    folder's note files are listed at their addresses, one listing. A file whose output is listed has the node's landing
    written where it said none. A file whose output is not listed, and whose transaction does not wait at the node: the
    note of its fields standing at another output is written into the folder as `day write` writes it (decision 31's
    file, its landing the node's), and the old file goes to `spent/`, said; where none stands, the file is kept and that
    said (not to `gone/`: its fields are still the day's price a close states, and a drop or an answer that would spend
    the note finds none at the node and is not built). So a note found spent at the loop's first reading, or later, is
    found where it stands, and so is a note found on chain (decision 31 lists its address: its current output, the
    newest writing, not the original). The confirmation of a note's file of no landing (decision 31) writes the node's
    facts only where its own output is listed (before: any output of the note, after a drop another writing's). Without
    a node, decision 41: a note's file goes to `spent/` where a file of the folder whose landing is known says its
    transaction spent it. Its
    cost: one listing a round of the folder's note addresses.
68. **A transaction that writes a note again writes its file into the folder.** The loop's drop (decision 59) and its
    answer of an ended price by the note (decision 23), sent with `--submit` and a node, write the file of the note
    written again into the loop's folder as well as the out dir: of no landing, saying what the transaction spent (as
    every object file since live run 45); read once the node lists it (67). The old file stays until the transaction
    lands (then 67 or 41 moves it): a round between reads the old file's fields, which are the same; only the output
    moved. `position drop --dir DIR` (with `--submit` and `--node`; refused otherwise) writes the files of the position
    left and of the note written again into DIR, the loop's folder.
69. **One reading of a note at a time; none on a spent note.** A drop, the loop's or `position drop`'s with a node,
    reads the note where it stands now (`ccmds::day_note_free`): an output at its address under the committee's id that
    no transaction waiting at the node spends, whatever output the folder's file names (said where it differs). Where
    every output listed is spent by a waiting transaction (another drop, or an answer that reads the note), the loop
    sends nothing on it that round, said, and looks again 20 DAA later (`RETRY_DAA`); the command refuses, saying to send
    again once that lands. So two drops of different positions on one note are sent one after the other, the second on
    the first's writing once it has landed (a round or more apart), never both on one output, and none is built again
    on an output spent. A drop is not chained on the waiting transaction's output: a chain on another's waiting
    transaction falls with it. The loop's answer by the note keeps reading the output no waiting transaction spends
    where there is one, else the one listed (`day_note_at`); one refused is tried again the next round on the note as it
    then stands (an answer has its dispute's deadline, so it does not wait a round where it need not).

## As built, the review line joined (13 December 2026)

The review line (`review/2026-12-07`: the sort's out S1, the leg out, reviews IR22 to IR26 and their corrections) was
merged into main after O2. What changed of the options' side:

- **The library is of 79 names** (78 before): the sort's out `KpfBiOut` is the nineteenth of both margins in the position
  (the 29th name), so every name after it moves one place; the eleven of token collateral and the eleven of options
  follow as before. 89 outputs at the genesis, 7,922 bytes and 319,972 grams at 11 KAS a copy, 440,002 at the least copy;
  (79 + 2 + 2 + 6) x 4 x 10^12 / 450,000 = 7.91 KAS: **8 KAS a copy** still. `library create` writes seven `library copy`
  transactions after the genesis (three more copies each of the exit's three, the three applies of review IR22-6 and
  `KpfBiOut`). A library of 78 written before the joining is read (`bilateral_lib_check`); it re-pairs no position
  (`lib_has_out`). Every hash of the library moves: a new library is written for a node.
- **`KpfBiStateOption`** holds `said` to six rows (`SAID_MAX`, 788 bytes), as review IR26-5 holds the other state
  scripts: an end's answer carries the statement (4,161 to 4,174 bytes).
- **The loop on option positions** (`bwatch_option.rs`), as reviews IR25-2 and IR26-1/2 had the other forms: its judging
  runs under `unpanicked`, and a statement whose judging failed is never applied by it (written among what it judged
  wrong) nor disputed or answered; each point's own verdict is under `unpanicked`; the option duties of the round (the
  committees followed, the notes, the day duties, the duties, the closes and keeps) run under `unpanicked`, so that an
  option object the model does not count never stops the round; the chain's walk reads a spent option object under
  `unpanicked` (a panic moves it aside to `spent/`, said), and so does the Indexer (`registry sync`). In a debug build the
  option model panics on 6 of 56 statements whose last row carries numbers at the edges of 64 bits (`risk_head`'s gain,
  `close_end`'s margin and gain): caught now (`bwatch::opt::tests::ir26_joined_an_option_statement_is_judged_without_a_panic`).
- **Not done here, done since** ("As built, reviews IR24 to IR26 on the option forms", below, decisions 70 to 75): the
  option model's arithmetic as the scripts' (engine arithmetic, `None` where a script fails whatever verdict:
  `risk_head`, `withdraw_end`, `close_end`) **done** (70); the option ends reading their last row only on the root
  (`KpfBiAnswerCloseOption`, `KpfBiAnswerWithdrawOption`, `KpfBiRiskOption`, and O2's three, review IR25-1's rule)
  **done** (71, 72, 73); a step's scale held below `SCALE_MAX` in `KpfBiStateOption` (review IR24-1: its piece at `u - 1`
  may pass 64 bits) **done** (74); an option row opened by its own chain whatever its place and the loop's answer built
  before its dispute (review IR26-3's `answer_first`) **done** (75). Before, in a release build the model's arithmetic
  wrapped where a debug one panicked: its verdict of such a statement could differ from the script's, and the loop
  could dispute or answer it wrongly.

## As built, reviews IR24 to IR26 on the option forms (13 December 2026)

Built from `0e24c99` (main, the review line joined) by one builder of the tool; nothing run on a node. What the
section above left for the option forms: the option model counts as its scripts, the option ends and their companions
read no number of a trace not the position's, a step's scale is held at the statement, and the option loop builds the
answer of a point before it disputes it. The library keeps its **79 names**, 8 KAS a copy (a copy's cost is counted by
outputs, which hold a script's hash: no name or output moves); every hash of the option scripts moves, so a new library
is written for a node.

| Piece | Where |
|---|---|
| The scripts: the ends read the last row only on the root, the withdrawal's end the cut only of a trace found right so far; the companions read a row only of its own chain where the trace has a row a leg, of the position's legs, and a cut only of a withdrawal or a liquidation; the statement holds a step's scale and cut | `contracts/KpfBiAnswerWithdrawOption.sil` (and `KpfBiAnswerWithdrawOptionLegs`), `KpfBiAnswerCloseOption.sil`, `KpfBiAnswerCloseOptionLegs.sil`, `KpfBiRiskOption.sil`, `KpfBiRiskOptionLegs.sil`, `KpfBiStateOption.sil`; pinned in `contracts/artifacts/option/` and `option2/` |
| The model: the companions' heads by the engine's arithmetic (`risk_head`, `option_legs::risk_head_legs`, `leg_of`, `corner`, `qe`, `moved`); the ends' twins in their scripts' order (`withdraw_made`, `close_made`), their verdict `end_judged` (`None`: no verdict), `end_right` its `Some(true)`; `withdraw_end` and `close_end` the tool's, on the twins; the rows' verdict `row_judged` (`KpfBiAnswerRowOption`'s order, `thin::row_judged_cut` of a futures row), `row_right` by the place, `row_by_chain` and `opening` by the chain; `chain_wrong`, `wrong_row`; `line_written` without the tool's trace | `kpf_protocol::option_stmt`, `option_legs` |
| The builders: the ends and the companion by the position's legs (`several(on)`, `end_names(kind, tk, on)`); a row answered by its own chain (`row_opening`, `row_answer_name`); an end no verdict answers not built but where a verdict is forced | `kpf_protocol::option_build` |
| The loop: `exact` by `end_judged` and `row_by_chain`; `judged` names the first wrong row of a dead end (point 0 where none), then the chain check, then the rows and prices; `dispute` builds the answer first (`answer_first`), within a node's standard compute and storage masses; a disputed end or row no verdict answers left to lapse, said; `statement answer` at the command line opens a row by its chain | `crates/kpf-cli/src/bwatch_option.rs`, `option_cmds.rs` |
| Tests | `crates/kpf-protocol/tests/auditIR26_options.rs` (4: `ir26_options_the_sweep_of_ends`, `ir25_1_an_option_trace_not_the_positions`, `ir26_4_an_option_trace_of_another_count`, `ir24_1_an_option_step_said_past_the_scale`); `kpf-cli`'s `bwatch::opt::tests::ir25_1_joined_an_option_trace_not_the_positions_is_disputed_where_it_is_answered`. Run against the pins before (the scripts as they were, the model as it is), the four engine tests fail: the made-up row and the trace of another count answered by neither verdict, the step at `SCALE_MAX` + 1 taken, the sweep's first dead end answered at the engine by neither verdict where the model says WRONG |

**Bytes** (m: the manifests):

| Script | Before | Now |
|---|---|---|
| `KpfBiStateOption` | 4,174 | 4,190 |
| `KpfBiRiskOption` | 21,779 | 21,770 |
| `KpfBiAnswerCloseOption` | 2,709 | 2,716 |
| `KpfBiAnswerWithdrawOption` | 4,159 | 4,171 |
| `KpfBiRiskOptionLegs` | 71,871 | 72,239 |
| `KpfBiAnswerCloseOptionLegs` | 2,671 | 2,678 |
| `KpfBiAnswerWithdrawOptionLegs` | 4,159 | 4,171 |

**The end of several legs beside its companion** (m, `auditO2_merge`, size; compute mass; storage mass): of two legs
77,837 to 79,290 bytes; 83,271 to 84,978; 17,524 to 34,417 (before: 78,908 to 78,910; 84,298 to 84,598; live run 49's
on the node 78,911 and 84,301); of five, the most a position holds, 78,983 to 80,351; 86,003 to 86,838; 10,477 to
27,253 (before 78,608 to 79,971; 85,798 to 86,261). Every one under the node's standard compute mass of 100,000 (13,000
or more to spare), its fee at the floor still about 0.16 KAS by the transient mass (decision 75). An end of one leg
beside `KpfBiRiskOption`: 28,454 bytes; 32,444; 34,102.

**Decided while building:**

70. **The option model counts as its scripts** (review IR24-1 and IR26-1). Each sum, difference, product and quotient
    a verdict reaches is the engine's (`bilateral::engine`: past 64 bits, or the least number, or a division by nothing,
    the script fails), in the script's order where the order matters (the companion of several legs' cut and search,
    summed as the script sums them), and computed wherever the script computes it, taken branch or not (the corners of
    a leg that is not cut, the price moved of an ended leg). `end_judged` is `None` where the end or its companion fails
    whatever verdict it is given (the companion's head is the model's: a companion that fails has none), and the
    outputs' bytes are the script's, the position after from the last row's second chain (`row.h`), not rebuilt from
    the legs: a trace whose second chain is not the legs entered again is RIGHT at its end where the script says so (its
    row is WRONG). The tool's own statements count in plain arithmetic at the prices it states. Over 512 statements
    (the tool's eight on one leg and two, each number of a trace and the amount at eight edges of 64 bits) the model's
    verdict is the engine's both ways: 227 RIGHT, 72 by neither verdict, the rest WRONG (`ir26_options_the_sweep_of_ends`).
71. **No number of a trace not the position's is read** (review IR25-1). The three ends read the last row only where
    its chain is the root, zeros otherwise, and `KpfBiAnswerWithdrawOption` the cut only of a trace found right so far
    (`u` times `ok`: a row read as zeros has no notional to scale by). The companions read every row's price, so the
    rule is theirs row by row: a row is read only where the trace has a row a leg and the row carries its leg's chain
    (the fold of the legs to it), else its price is nothing (`fine` 0, the end WRONG); the last row's gain and notionals
    only where it carries the root. So a trace of a leg of the stater's own, at any price and any sum, is WRONG at point
    0 and no row of it is named; before, the companion failed on its price (2^62 x 10^4), and the withdrawal's end on
    its gain, and nobody could answer it.
72. **The companion of the position's legs, whatever rows are said** (review IR26-4's class). `KpfBiRiskOption` takes a
    position of one leg and any trace (its one row read as 71 says), `KpfBiRiskOptionLegs` a position of two to five legs
    (its count less the mark) and any trace; the end is chosen by the position's legs (`several(on)`). A trace of
    another count is read as no row: WRONG at point 0, its count not the rows' (each end holds it). Before, the
    companion of one leg took one row or none and that of several a row a leg, so that every trace of another count (a
    row more than the legs, a close of no row) had both fail: its point 0 answered by neither verdict, a dispute that
    lapsed and held the position. Decision 58's "each refuses the other's rows, so each point has one answer" stands as
    "each refuses the other's positions": one end and one companion for each statement.
73. **A close's cut is read by no companion** (review IR25-3's class). A companion reads the cut said (16..24 nothing,
    100..116) only of a withdrawal or a liquidation; a close that says one is WRONG at its end (`cuts`), and its
    companion no longer fails on units no state script holds (size - u past 64 bits).
74. **A step's scale and cut at the statement** (review IR24-1, STEP). `KpfBiStateOption`, where it reads a piece (a part,
    a step), holds the scale said to 1 to `SCALE_MAX` (`SCALE_MAX / sc > 0`) and the cut above nothing (`u > 0`), as
    `KpfBiState`: then the end's piece at u - 1 is no more than the piece at u, which the statement computed. A cut past
    the leg's units stays row k's to answer. 16 bytes.
75. **Rows opened by their own chain, and the answer before the dispute** (reviews IR25-1, IR26-3 to IR26-5). A row is
    opened by the position's chain that hashes to it, whatever its place (`opening`), its leg that chain's (an option's
    by `KpfBiAnswerRowOption`, a futures leg's by `KpfStmtAnswerRow`); of the seed, wrong whatever is shown; of no
    chain of the position, not answered. The loop judges the end first (its first wrong row, by the chain check then
    in order, where no verdict answers it; point 0 where none is), then the chain check (the row after the last row of
    another chain), then each row and price. It builds the answer of an end or a row before it disputes it, and disputes
    the point only where that answer is WRONG within a node's standard compute and storage masses (an end's answer past
    them: its first wrong row instead), point 0 of an end no verdict answers (it lapses), and nothing otherwise, said
    with the last time to dispute by hand. A disputed end or row no verdict answers is left to lapse, said. The
    transient mass is not held there, as review IR26-5 holds it on the other forms: an option end's answer carries its
    companion (about 28,000 bytes of one leg, a transient mass about 114,000; about 79,000 of several), and the node
    relayed such answers (live run 49: of two legs, transient 157,822, accepted); `SAID_MAX` holds `said` as there.

**Totals** (release builds): `cargo test -p kpf-protocol`, 1,018 passed and none failed; `cargo test -p kpf-cli`, 409
passed and none failed; `kpf-artifacts check` matches.

**Not verified**: anything on a node. A library written before (its option scripts the old ones) is still read and its
positions still answered by its own copies; the loop's model now counts as the new scripts, so on such a library a
statement the old companion failed on is judged WRONG at point 0 where its old end could answer neither verdict (the
loop's answer of it is then refused, and the dispute lapses as before).

## As built, O3a: the holder behind its reserve (13 December 2026)

Built from `f5df17a` (main: O1, O2, the review line joined, reviews IR24 to IR26 on the option forms) by one builder of
the tool; nothing run on a node. Of section 10's O3a: **the four scripts of 4.2** in the library of the live forms (**83
names**, 9 KAS a copy), O1's row, price and companion scripts taking the 249 bytes, their model and builders, the
engine's tests of section 9's `behind_*` rows of this cell, **the command line** (a holder's order naming its reserve,
its match, the statements and answers, the note into the reserve, a series' order naming a reserve ended) and **the
loop's duties** on such a position. A position of one option leg, A the holder behind its own reserve, B the writer in
the position. **Not built**: the writer behind (O3b: its take, its floor, the holder's mark out of its reserve, the
called mark, the taker's value), both behind; a position of several legs on this form (no merge writes one); an exit,
an offer, a hand-over, an addition or a close by both of such a position at the command line; the registry's folder and
the Indexer's reading of this match and of a series' order naming a reserve (decision 91); the testnet run.

| Piece | Where |
|---|---|
| `KpfOrderMatchBehindOption` (`match`, `end`), `KpfBiStateOptionBehind`, `KpfBiAnswerCloseOptionBehind`, `KpfBiAnswerWithdrawOptionBehind`; `KpfBiAnswerRowOption`, `KpfBiAnswerPriceOption` and `KpfBiRiskOption` taking a moving part of 183 or 249 bytes | `contracts/`, pinned in `contracts/artifacts/option3/` (the four) and `option/` (O1's seven again: three sources changed, the two ends by the companion's address); the library's genesis writes the four after the four of O2 (`option_artifacts::OPTION_BEHIND`, `bilateral_build::lib_has_option_behind`) |
| The model: `OptionBilateral::sid_a` (the holder's reserve; nothing on the 183 form), `behind`, `holds`, its 249 bytes; the match (`option_behind::option_match_behind`), an order's end (`order_end`), the ends (`withdraw_made`, `close_made`, `close_outs`, `end_judged`), the note (`holder_note`); O1's `option_stmt` (`end_judged`, `withdraw_end`, `close_end`, `close_outs`, `take`, `take_max`) branching to them; an option object's file of the 249 form (kinds 11 to 13) | `kpf_protocol::option_behind`, `options`, `option_stmt` |
| The builders: `option_match_behind_tx`, `option_order_end_tx`, `holder_note_of`; `option_state`, `end_names` and `option_answer_end` by the position's form | `kpf_protocol::option_build` |
| The command line: `order place --series --reserve R.json` (the holder's), `order match --series` of a holder's order naming its reserve, `book --series` listing it, `order cancel` and `order refund` of a series' order naming a reserve, `position withdraw`, `position close`, `position liquidate` (`KpfBiStateOptionBehind`), `statement answer` (the ends of the 249 form), `statement apply` (the note's file), `reserve apply-note` of the note as built | `crates/kpf-cli/src/option_cmds.rs` |
| The loop: the 249 form's statements stated, judged, disputed, answered, applied (the note's file written), walked on the chain (`WALKED_OPTION`, `candidates`); a series' order naming a reserve ended at its expiry (job days); the holder behind writes no line and adds no coins | `crates/kpf-cli/src/bwatch_option.rs`, `bwatch.rs` |
| Tests | `crates/kpf-protocol/tests/auditO3_options_249.rs` (6: `behind_entry`, `behind_withdrawals`, `behind_steps_and_the_whole`, `behind_the_day`, `behind_bond`, `behind_sizes_and_masses`); `option_behind::tests::the_holders_note_is_a_note_of_coins`; `crates/kpf-cli/tests/options_behind_cli.rs` (`an_option_with_the_holder_behind_its_reserve`); `options_loop_cli.rs` (`the_loop_on_the_holder_behind_its_reserve`); the library of 83 pinned in `either_engine.rs` |

**Bytes and stacks** (m: the manifests; the deepest stack each asked in `auditO3_options_249`, of 244; the paper's 4.4,
mine and four times):

| Script | Built | Stack | The paper |
|---|---|---|---|
| `KpfOrderMatchBehindOption` | 4,196 | 111 | 5,700; 8,994 |
| `KpfBiStateOptionBehind` | 2,831 | 147 | 5,100; 6,657 |
| `KpfBiAnswerCloseOptionBehind` | 2,423 | 133 | 5,600; 6,804 |
| `KpfBiAnswerWithdrawOptionBehind` | 3,478 | 137 | 4,900; 6,642 |
| **O3a, the library** | **12,928** | | **21,300; 29,097** |
| `KpfBiRiskOption` (O1's, now of both forms; 21,770 before) | 21,792 | 89 | |
| `KpfBiAnswerRowOption` (3,455 before) | 3,477 | 135 | |
| `KpfBiAnswerPriceOption` (2,293 before) | 2,315 | 124 | |

**Transactions** (m, `auditO3_options_249`, size; compute mass; storage mass; the node's standard compute mass 100,000):
P249-O's match 5,828; 8,328; 5,669. A statement 4,714 to 4,757; 8,114 to 8,256; 5,510. Its dispute 3,794; 5,994;
5,223. An end's answer beside the companion: a withdrawal or a step 28,079; 32,169 to 32,269; 18,874 to 35,146; a close
or a whole liquidation 26,926 to 26,970; 30,860 to 31,158; 18,874 to 35,146. A row's answer 5,325; 8,345; a price at the
day by the day note 4,530; 7,920; 71,511. The step applied 2,691; 5,611; 12,462; the close applied 2,692; 5,612;
12,374; the note applied to the reserve 6,693; 9,093; 3,836. A series' order naming a reserve ended by its owner 5,439;
8,629; by anyone at its expiry 5,374; 7,564. **The library**: 83 names and 93 outputs at the genesis, 8,270 bytes and
334,517 grams at 11 KAS a copy, 408,851 at the least copy; (83 + 2 + 2 + 6) x 4 x 10^12 / 450,000 = 8.27 KAS: **9 KAS a
copy** (8 for the 79 before). Every hash of the library moves: a new library is written for a node.

**P249-O at the scripts** (3.3's numbers on this form): the match writes A at nothing and B at 15 KAS, the base 15, the
output 16 KAS (B's 15 and A's least), the reserve not spent; B withdraws 9.75 KAS at 9 (W 5.25 kept) RIGHT, 9.76 WRONG;
B's least step at 11.1 RIGHT (between three units and four), a base unit less or more WRONG, its payment to A's key
applied; the whole at 11.1 WRONG (a cut restores), at 11.45 RIGHT; A's close before the day WRONG at its row; at the day
A's close at 11 RIGHT, its price RIGHT by the day note, its row RIGHT, applied: a note of 11 KAS to A's reserve and B
paid 5; the note applied brings 10.8 KAS into the reserve; the bond 3 KAS either side.

**Decided while building** (the page leaves each open, or the code as it stands decided it):

76. **The leg is never entered again on this form.** 4.2 says the holder's gain "is held by the writer's margin in the
    position": nothing re-enters the leg at a price, since the holder behind has no margin a gain could move into and
    its reserve is asked nothing. A withdrawal's position after keeps its root (B's margin less alone); a step's keeps
    the leg u units fewer at its entry K. The row's answer (O1's) still holds the second chain it writes (the leg at the
    row's price), which no end of this form reads; so `KpfBiStateOptionBehind` and `KpfBiAnswerWithdrawOptionBehind` are
    shown the leg (138 bytes, folded to the root) for a step, to write the root after.
77. **One leg.** No merge writes a position of several legs on this form (`KpfBiMergeOption` is typed for 183 bytes), so
    the statement and both ends take a position of one leg (its count less the mark 1) and refuse more.
78. **Who states what.** The holder behind states a close (kind 4) and the writer's liquidation or step (kind 3, its
    key); it takes nothing out and writes no line (its line stays worthless: the holder behind is never measured, its R
    not read). The writer states its withdrawal (an amount of 0.1 KAS or more; no part: a part of an option is an
    exercise before its day, and after it the position closes) and its close. No ticket on this form (no exit note is
    shown to the statement).
79. **The holder behind is never measured.** O1's withdrawal end also asks that the other side stand at its line at the
    liquidation's rate; a holder with no margin stands a sompi below its worthless line always (decision 37), so that
    rule would refuse every writer's withdrawal here: `KpfBiAnswerWithdrawOptionBehind` does not ask it, and a close of
    the holder is not measured. A close of the writer below its line at the line's rate is WRONG (before the day the row
    refuses a close anyway; at or after it the writer's R is nothing).
80. **What a step pays.** The holder's due on the cut, its due (its gain at the row's price, no more than B's margin)
    scaled as the 183 form scales the other side's margin, `due - ceil(due (N - w) / N)`, and the fee, as one payment to
    the stater's key (the holder's) where together 0.1 KAS or more; below that nothing moves and B keeps it. No cap of
    L5: the holder behind has no line to keep. The step's FEE_MIN is O1's 1,960,000 (an O3a step costs as a 183 step: no
    reserve is applied), not the 249 futures' 3,680,000; the companion's search uses it on both forms.
81. **What an end pays.** The note of the holder's reserve first (kind 33, no legs, side, payee or key, asking nothing),
    holding the least the position held for it, the holder's due and a liquidation's fee (the fee into the stater's
    reserve, as 4.2 says), and the writer's due below a payment; the writer's due at its key where it is a payment.
    `KpfStmtApply` writes the note under the registry's id; `KpfResApplyLeftBilateral` as built applies it (a note with
    no key brings what it holds less the applier's 0.2 KAS into the reserve, called or not, asking nothing).
82. **The match.** The holder's order brings exactly the premium of the units and one least (not a share of its margin
    by the units, which would leave a surplus no side behind can hold); what rests of it keeps a least or more. The
    writer's order may be of any direction of its side (2, 12, 22, 32): it is never paid by the reserve, so it opts into
    nothing. The count is `1 + 1000 m` (no `kA`, `kB`: nothing on this form reads them). No take, so no rest of the
    order and no quiet of the copies (4.2); the reserve named is not read (a holder that names another's reserve gives it
    its payoff; the tool names only the owner's own).
83. **The end of a series' order naming a reserve** (`KpfOrderMatchBehindOption.end`, typed for 228 bytes): its owner's
    signature at any time where it is a holder's, and from its landing and 1,200 DAA (its rest and open minute) where it
    is a writer's (O3b's order, which no match takes yet); anyone from its expiry, keeping one min fill's share of the
    tip (as `KpfOrderMatchBehind.end`); no reserve or take shown (no reserve is read). The owner is paid at the order's
    index; nothing of the id is written. (O3b: a writer's order's end is firm, its reserve and the take's copy shown:
    decision 103.)
84. **O1's row, price and companion take both forms**: `byte[] moving`, its length 183 or 249, the numbers read of the
    first 183 (keys, margins, periods, asks, count): what 3.1 and 4.4 asked ("O1's row and price answers and the
    companion serve both forms"). Their hashes, and the two O1 ends' (the companion's address), move; O2's four do not.
    On the 249 form the companion's dues come out as this form's: A's margin nothing, so B's due is its margin less A's
    gain (no less than nothing), A's its gain (no more than B's margin).
85. **The bond** is O1's: twice the greatest of the lesser margin (nothing, A having none), the counter margin asked of
    the stater and the base, at the bond rate; no note of this form asks a reserve, so nothing more is staked.
86. **The library** holds the four after the four of O2: 83 names, 93 outputs, 9 KAS a copy (8.27). A library of 79
    written before is read and holds no position of this form; one with some of the four and not all, or the four
    without the four of O2, is refused (`bilateral_lib_check`).
87. **Files.** An option object of the 249 form is encoded with its kind 10 more (11 a position, 12 a statement, 13 a
    disputed one) and its 249 bytes; a series' order naming a reserve is an order file of the 249 form's family with its
    series (`series-order-behind`); the note an end writes is a note file of that family (`either-note`), as
    `reserve apply-note` reads it.
88. **At the command line** `order place --series --reserve` is the holder's alone (a writer's naming a reserve is O3b:
    refused), its margin the premium at its limit and a least of 1 KAS a match at the least, the reserve the owner's;
    `book --series` lists the holder's orders naming a reserve, not the writer's; `order match --series` refuses a
    writer's order naming a reserve. (O3b lifts these refusals: decision 104.)
89. **The loop's duties** (8.1 on this form): every statement of the 249 form stated, judged, disputed, answered and
    applied as O1's, by `KpfBiStateOptionBehind` and the ends of this form; the liquidation by R (the holder's loop on
    the writer: the least step, else the whole) and the close at the day by either side; the apply of an end writes the
    note's file into the folder; the holder behind writes no line and adds no coins before D - T (it is never
    measured); a series' order naming a reserve is ended at its expiry by `KpfOrderMatchBehindOption.end` (job days), its
    owner's key or anyone's. 8.1, 6 is O3b's (the holder's mark, the reserve's writer's orders, the taker's value): none
    applies to the holder behind.
90. **The note's application** is the reserve's: `reserve apply-note` by hand, or the reserve owner's loop where it
    applies the notes of its reserve; the option loop writes the note's file and does not apply it (shown at the command
    line, not in a loop's test). (O3c shows the loop applying it: decision 112.)
91. **Not read by the registry's folder and the Indexer**: a match of `KpfOrderMatchBehindOption` is not rebuilt from
    its copy's arguments, nor a series' order naming a reserve from its placement's payload (`bsync_option` reads
    `KpfOrderMatchOption`'s and orders that name none); the statements, answers and applies of this form are walked (the
    loop's walk, `WALKED_OPTION`). (O3c reads them: decision 115.)

**Totals** (release builds): `cargo test -p kpf-protocol`, 1,025 passed and none failed (run in three batches of its
binaries); `cargo test -p kpf-cli`, 411 passed and none failed; `kpf-artifacts check` matches. The library's pins of
eleven test files moved with it (83 names, 93 outputs, 9 KAS a copy), and `bilateral_step1`'s list of scripts that take
a moving part of any length holds the three of decision 84.

**Not verified**: anything on a node (the match of about 5.8 kB, an end answered beside the companion of about 28 kB
and a compute mass of about 32,000, the note's application); the loop's reading of the 249 form's objects on the chain
(shown from files); the reserve owner's loop applying the note.

**For the node** (run by the founder): the committee of the new version and its members, a market of it whose day
comes within the run, a library of 83 (`library create --form bilateral`); A's reserve (`reserve open --form bilateral
--market M.json --held 50`); a series (`series create`); A's order `order place --series S.json --reserve RA.json
--direction long --units 10 --price 0.5 --margin 6 --expiry DAA` and B's `--direction short --margin 10`; `order match
--series` (`KpfOrderMatchBehindOption`): the position of 249 bytes holding 16 KAS, A's reserve untouched. Each side's
loop over a folder holding the position (`executor run --dir DIR --keys KEY --key KEY --feed-log M=LOG --committee
R.json --node URL --submit`, A's with `--jobs keep,watch,liquidate`). Before the day: B's `position withdraw --side b
--price P --next-grid` of its surplus (W kept), disputed by hand at point 0 and answered by
`KpfBiAnswerWithdrawOptionBehind` beside `KpfBiRiskOption` (its relay at the floor fee is the run's first measure); A's
loop stepping B on a rise past its line. At the day: the first loop to round closes at the day note's price; the other
judges it; the apply writes the note's file; `reserve apply-note --note N.json --reserve RA.json` brings the payoff into
A's reserve. A holder's order naming its reserve taken back by `order cancel`, and one left to its expiry ended by the
loop's job days.

## As built, O3b: the writer behind its reserve (16 December 2026)

Built from `f960076` (main: O3a) by one builder of the tool; nothing run on a node. Of section 10's O3b: **the three
scripts of 4.4** (`KpfResTakeOption`, `KpfBiApplyWithdrawOptionBehind`, the payer `KpfResApplyLeftOptionBilateral`) in
the library of the live forms (**86 names**, 9 KAS a copy), **the match's `write`** in O3a's `KpfOrderMatchBehindOption`
(4.4's row) and **the four of O3a taking the cell of the writer behind** (the statement, its two ends; the firm end of a
writer's order), their model and builders, the engine's tests of section 9's `behind_*` rows of this cell, **the command
line** (a writer's order naming its reserve, a holder's facing one, their match, the holder's mark and its apply with the
reserve, a close and anyone's close behind a called reserve, the note applied to the reserve, the firm end) and **the
loop's duties** on it (8.1, 6: the holder's mark near the floor, its apply, the close at the day showing the reserve). A
position of one option leg, A the holder in the position, B the writer behind its own reserve. **Not built**: the taker
that values a writer's order behind a reserve (decision 106); both behind; several legs on this form; a hand-over, an
offer, an exit, an addition or a close by both of such a position at the command line; the registry's folder and the
Indexer's reading of the `write` match and of a writer's order naming a reserve; the testnet run.

| Piece | Where |
|---|---|
| `KpfResTakeOption` (`take`), `KpfBiApplyWithdrawOptionBehind` (`apply`, `back`), `KpfResApplyLeftOptionBilateral` (`apply`); `KpfOrderMatchBehindOption` with `write` and its constructor the take's address (`TAKE_SPK`), its `end` firm of a writer's order; `KpfBiStateOptionBehind`, `KpfBiAnswerCloseOptionBehind`, `KpfBiAnswerWithdrawOptionBehind` of both cells | `contracts/`, pinned in `contracts/artifacts/option3/` (seven); the library's genesis writes the three after the four of O3a (`option_artifacts::OPTION_WRITER`, `bilateral_build::lib_has_option_writer`) |
| The model: `OptionBilateral::sid_b`, `writer_behind`, `holder_behind`; the option's row and its counted entry (`written_key`, `written_head`, `held_entry`, `written_units`, `written_floor_in`, `written_floor_out`, `written_row`); the take (`take_written`); the match (`option_match_written`); the firm end (`order_end_firm`); the note (`written_note`); the ends of the cell b (`mark_made`, `close_made` and `close_outs_asking` of both cells); the bond (`bond_written`); the tool's statements (`mark_by`, `mark_max`, `close_by`); the mark's apply (`mark_written_applied`, `given_back`); the payer (`apply_written`); O1's `option_stmt` (`take`, `take_max`, `end`, `liq_or_step`, the ends) branching to them | `kpf_protocol::option_behind`, `options`, `option_stmt` |
| The builders: `option_match_written_tx` (`Writer`), `option_order_end_firm_tx`, `option_state_shown`, `option_mark_apply_tx`, `option_mark_back_tx`, `apply_written_tx`, `written_note_of` | `kpf_protocol::option_build` |
| The command line: `order place --series --reserve R.json --direction short`, `--takes-behind`; `order match --series --reserve R.json --take-script FILE`; `order cancel` and `order refund --reserve R.json --take-script FILE` of a writer's order; `book --series`; `position withdraw --side a [--reserve R.json]` (the mark); `statement apply --reserve R.json` (its apply); `position close [--called --reserve R.json]`; `statement apply` of a close (the note's file, `written-note`); `reserve apply-note` of that file | `crates/kpf-cli/src/option_cmds.rs` |
| The loop: the holder's mark near the floor (job keep), its apply with the reserve the folder keeps, the close at the day showing it, the note's file at the close's apply, the bonds counting the ask; no liquidation of either side | `crates/kpf-cli/src/bwatch_option.rs` |
| Tests | `crates/kpf-protocol/tests/auditO3_options_249.rs` (4 more: `writer_entry`, `writer_mark`, `writer_the_day`, `writer_called`; `behind_sizes_and_masses` of the seven); `crates/kpf-cli/tests/options_behind_cli.rs` (`an_option_with_the_writer_behind_its_reserve`); `options_loop_cli.rs` (`the_loop_on_the_writer_behind_its_reserve`); the library of 86 pinned in `either_engine.rs` and the older suites |

**Bytes and stacks** (m: the manifests; the deepest stack each asked in `auditO3_options_249`, of 244; the paper's 4.4,
mine and four times):

| Script | Built | Stack | The paper |
|---|---|---|---|
| `KpfResTakeOption` | 3,520 | 159 | 4,400; 6,287 |
| `KpfBiApplyWithdrawOptionBehind` | 5,448 | 202 | 7,300; 9,166 |
| `KpfResApplyLeftOptionBilateral` | 3,594 | 190 | 5,300; 6,920 |
| **O3b, the library's three** | **12,562** | | **17,000; 22,373** |
| `KpfOrderMatchBehindOption` (O3a's with `write` and the firm end; 4,196 before) | 8,157 | 111 | 5,700; 8,994 (both cells) |
| `KpfBiStateOptionBehind` (2,831 before) | 3,806 | 157 (a step), 134 | 5,100; 6,657 |
| `KpfBiAnswerCloseOptionBehind` (2,423 before) | 2,723 | 149 | 5,600; 6,804 |
| `KpfBiAnswerWithdrawOptionBehind` (3,478 before) | 3,941 | 134 | 4,900; 6,642 |
| **O3, the seven** | **31,189** | | **38,300; 51,470** |

**Transactions** (m, `auditO3_options_249`, size; compute mass; storage mass; the node's standard compute mass 100,000):
P249-W's match (the take beside) 15,157; 18,997; 40,216. The writer's order's firm end by its owner 13,630; 17,660;
12,317, by anyone at its expiry 13,565; 16,595; 12,317. The holder's mark stated (the reserve shown) 6,249; 10,119;
11,596; its dispute 3,794; 5,994; 7,747; its end answered beside the companion 28,542; 32,632; 33,944 to 47,085; applied
with the reserve 8,135; 11,565; 8,687, given back there 8,135; 11,365; 39,737; given back by anyone after its grid step
7,092; 10,112; 139,297. A close stated with the reserve shown 6,291 to 6,292; 10,161 to 10,162; 13,099, without 5,938;
9,338; 12,595; its end answered 27,268 to 27,270; 31,260 to 31,358; 40,947; its row 5,326; 8,346; 37,536; its price at the
day by the day note 4,530; 7,920; 77,305; applied 2,692; 5,612; 96,574. The note applied to the reserve 5,708; 8,928;
5,072, to a called reserve (a claim written) 5,743; 8,973; 205,869. **O3a's own grow with the `write` entry**: P249-O's
match 9,789; 12,289; 5,669 (5,828; 8,328 before), a statement 5,895 to 5,938; 9,295 to 9,437 (4,714 to 4,757 before),
its end answered 27,226 to 28,542. **The library**: 86 names and 96 outputs at the genesis, 8,531 bytes and 345,425
grams at 11 KAS a copy, 422,183 at the least copy; (86 + 2 + 2 + 6) x 4 x 10^12 / 450,000 = 8.53 KAS: **9 KAS a copy**.
Every hash of the library moves: a new library is written for a node.

**P249-W at the scripts** (P249-O with the writer behind): A's order (direction 21) brings 5.2 KAS, B's its least, B's
reserve 50 KAS. The match writes A at 0.2 KAS, the base 15.75 (A's cap of 1,500 bp of N_s 105), the position holding
1.2; the reserve 55 (the premium of 5 in), its row short 10 units entered at 100, its basis -100, F 5.25 (5 % of 105);
the built withdrawal keeps the limit less 10 of each unit; a put written there keeps 100 and F 5. The gate: 9.0615 KAS
(5.5 % and 3.13 % of 105): a reserve of 4.0615 takes the call with the premium, a sompi less is refused at the take. At
12 A's mark moves 20 KAS out of the reserve, its bond 4 KAS (the ask of 20, the reserve shown), RIGHT at point 0; A taking
its whole 0.2, a sompi above its floor, WRONG; applied: A at 20.2, the reserve 35, its basis -120, its entries 120, F 6.25;
the withdrawal keeps the limit less 12 of each unit; given back where the reserve holds 26, and where the row writes the
exercised line. Before D A's close is WRONG at its row; at D A's close at 11 asks the reserve 10 (bond 3.15: the base),
RIGHT at its end, price and row, B's close the same; applied, A paid its 0.2 and the note of 1 KAS written; the note
applied pays A 10 out of the reserve, its row empty, F and basis nothing, 45.8 left. Called, C closes B's side before D
at 11 with the called mark, RIGHT at its row and end; not called, the statement refuses it; the note of 10 to the called
reserve is paid its floor of 5.25 at once and 4.75 is a claim.

**Decided while building** (the page leaves each open, or the code as it stands decided it):

92. **The payer's name**: `KpfResApplyLeftOptionBilateral`. The paper's `KpfResApplyLeftOption` is the 171 family's payer
    in `contracts/legacy/backed/`, which the tool's lookups by name (`backed_artifacts::is_backed`, the pinned kits) would
    take for it. The three of 4.4 are the library's three new names; the match of the writer behind is O3a's script's
    `write` entry, as 4.4's row of `KpfOrderMatchBehindOption` says.
93. **The option's row**: `push(market) + i9(D) + i9(of) + i9(K)`, `of` 1 calls and 2 puts (the ledger's `Key` of the 171
    family; the paper's "code" read as what the row is of), then the leg's scale and limit. One series a row, a written
    call short and a written put long, and no option of the other way in it (the holder behind takes no row: O3a). A
    reserve's four rows hold markets and series together; a futures take or payer never opens an option row (its three
    numbers are nothing in a futures row) nor the reverse.
94. **The reserve counts a written option at its entry held to the strike's side** (e: a call's entry at K at the least, a
    put's at K at the most; the entry K at the match, the row's price after a mark). Its basis, its row's entries and F
    move with e. The holder's gain at a mark is the move of e times its units (its worth exercised from K), so the
    reserve's held and basis move alike, and the built withdrawal (`KpfResWithdrawBilateral`, unchanged) keeps exactly
    what the option can still owe: of a call the limit less e of each unit, of a put e of each unit. The paper's "the
    leg enters again at the mark's price, the row's entries and F with it": the leg in the position does; the reserve's
    numbers at the clamped price, so that a mark out of the money (its gain nothing) moves nothing in the reserve and
    locks no more of the writer's capital.
95. **The floor**: the floor's rate (the maintenance, 5 % at the least) of (e + x) n of a call and e n of a put, rounded
    up in (the take, a mark's new entry), down out (a mark's old entry, the payer): (K + x) n and K n at the take, as 4.3.
96. **The take's gate**: the option's row with it at K + x of a call and K of a put, at the rates on the net and the
    gross; every other row at its entries; the premium counted in what the reserve holds (the match holds the reserve's
    output to the premium more than its input). No "asks no more" alternative: an option row only grows by a take.
97. **The match of a writer behind** (`write`): the holder's order names no reserve and faces a side behind (direction
    21, 31 marked), its share holding the premium, which goes into the reserve; the writer's names its reserve and
    brings one least, its counter margin the maintenance at the most and its expiry a minute after its rest at the least
    (the take's exposure rule); the asks as O1's (the writer's reserve meets the holder's by its gate); the base the
    holder's cap of N_s, the maintenance at the least (no writer's margin in the position caps it); the count `1 + 1000
    m`; the match's copy, the take's and the reserve each `QUIET` unspent. In one script with `match`, every O3a match
    carries the entry's bytes (its transaction 9,789 bytes, 5,828 before): a script of its own is left to the last phase.
98. **Statements of the cell b**: the holder's mark (kind 2, its own key, one row, no cut, an amount nothing or a
    payment), one entry of flag 3 that only `KpfBiApplyWithdrawOptionBehind` applies; a close by either side's own key,
    or of the writer's side by any key where its reserve is shown called (the called mark, 1,001, said; the row's answer
    then takes a close before the day: 2.7); its note asks the writer's reserve the holder's gain where it won and holds
    the least and the holder's loss as far as its margin goes, the holder's due at its key. No liquidation or step of
    either side (decision 100); the writer behind takes nothing out of the position (its reserve's owner withdraws from
    the reserve).
99. **The bond of the cell b**: O1's (twice the greatest of the lesser margin, the ask of the stater and the base) and,
    where the stater is not the writer, what the note asks of the writer's reserve, no more than it holds where shown;
    where that ask is above the bond's other parts and the position's coins, the statement shows the reserve (as
    `KpfBiStateBehind` holds it: no stater chooses a bond a reserve's coins do not bound). The writer's own close counts
    no ask of its own reserve.
100. **The holder's line stays worthless on this form**: the mark's apply gives back a mark whose row writes the exercised
    line (its end does not read the line; the apply holds the leg after to line 0). With one option leg and no merge
    on the 249 form, the exercised line hedges nothing; on the worthless line the holder's banked gains stay kept whole,
    so it is never below its line but by a sompi, and no liquidation or step of it is built.
101. **The mark's apply** (`KpfBiApplyWithdrawOptionBehind`): of a stood mark of the cell b, with the reserve of side B's
    id (its terms the position's, as its takes hold them); applied where the row states the holder's gain and the leg at
    the row's price with the line worthless, the reserve not called, holding what it owes and F after it (the option's
    floor out at its old e, in at its new), and passing the test of its other rows (each row's net's part of its entries
    asked the holder's gain over the option's notional at e, a sompi more), as `KpfBiApplyWithdrawBehind`; else the
    position given back with the stater's time, the bond back. `back` one grid step after its first time, 0.1 KAS of the
    bond to whoever sends it.
102. **The payer** (`KpfResApplyLeftOptionBilateral`): a note of one option leg, side B, no payee, a key: the option out of
    its row at e (units, gross, entries, the ledger's gross; the basis, a call's rounded up), its floor (rounded down)
    out of F and paid at once, called or not, as far as the note asks; the whole ask where the reserve, not called, holds
    it free of its floors and claims and passes the note's own move over the rows of the option's side (a call's short
    rows, a put's long rows), else the rest a claim as `KpfResApplyLeftBilateral` writes one and the reserve called. Its
    claims are applied and paid as any (`KpfResApplyLeftBilateral`, `KpfResCallPayBilateral`).
103. **The end of a writer's order naming its reserve is firm** (decision 83 amended): `end` of a writer's order shows its
    reserve (its state, of the owner and the id, written again as it was) and a copy of `KpfResTakeOption` (written
    again), and lands no sooner than the order's landing and 1,200 DAA and twice `QUIET` after the reserve, the take's
    copy and this copy landed, as `KpfOrderMatchBehind.end` ends a futures order behind a reserve. With no reserve shown
    an owner spending its reserve every `QUIET` held every take back and ended its order at its open minute's end: a
    free option on its own price. `end` takes `rshown` (203 bytes; zeros of a holder's order).
104. **At the command line**: `order place --series --reserve R.json --direction short` (the owner's reserve, a least of 1
    KAS a match, the exposure rule; whether the reserve takes the whole order as it stands, said); `--takes-behind` writes
    a holder's order facing a reserve (direction 21, 31 marked), which O1's match takes too; without it a holder's order
    faces a writer in the position alone, as before. `order match --series --reserve R.json --take-script FILE`;
    `order cancel`/`order refund --reserve R.json --take-script FILE` of a writer's order; `position withdraw --side a` of
    the cell b is the holder's mark (`--amount`, nothing by default; `--reserve` shows the reserve), applied by `statement
    apply --reserve R.json`; `position close` by either side, `--called --side b --reserve R.json` anyone's behind a called
    reserve; `statement apply` of a close writes the note's file (`written-note`, its leg beside it: a note of this family
    with a leg of 138 bytes is no `EitherObj`), which `reserve apply-note --note FILE --reserve R.json` applies.
105. **The loop** (8.1, 6): the holder's loop (job keep, its key) marks where its gain at the newest grid reading moved
    against it reaches half the option's floor in the writer's reserve (what a close is paid at once, called or not) and
    0.2 KAS, so that what stands unpaid beyond the floor stays below half of it; it shows the reserve whose file its folder
    keeps (needed where the gain is above the bond's other parts); it applies its mark with that reserve after its period
    (given back where the reserve does not pay; with no file of it, said: anyone gives it back a grid step later); its
    close at the day shows the reserve where the folder keeps it; the close's apply writes the note's file; its bound of a
    price point's bond counts the ask of the writer's reserve at what its file holds (decision 99). Neither side's loop
    liquidates on this form. (After live run 55 the mark is stated only where the reserve pays it, and a called
    reserve's writer's side is closed: decisions 125 and 126.)
106. **Not built: the taker that values a writer's order** (4.3's last point; 8.1, 6: the tool's `buy` and the loop's
    taker reading O0's realized volatility, taking a writer's order behind a reserve only below its value by a margin).
    The exposure rule stands as for futures: the order rests a minute in the clear and is firm a minute after, and its
    premium is its writer's own risk; a writer's order is taken here only by `order match` of a holder's order its owner
    chose. Nor: the reserve owner's loop taking its writer's orders off the market (the firm end, by hand) and applying the
    written option's notes (`reserve apply-note`, by hand), as decision 90 left the holder's. (O3c builds them: decisions
    107 to 114.)

**Totals** (release builds): `cargo test -p kpf-protocol`, 1,029 passed and none failed; `cargo test -p kpf-cli`, 413
passed and none failed; `kpf-artifacts check` matches; `tools/check-words.py` 0; `tools/check-sil-comments.py` 0 errors
of 96 files. The library's pins moved in the files 7fe6e1b moved (86 names, 96 outputs, 9 KAS a copy).

**Not verified**: anything on a node (the match with its take, 15.2 kB; an end answered beside the companion, about 27
to 29 kB; the mark's apply; the payer); storage masses above 100,000 grams of the give-back after a grid step (its
ender's 0.1 KAS) and of a note applied to a called reserve (its claim's 0.2 KAS), as the futures form's same outputs; the
loop's reading of the cell b's objects on the chain (shown from files); the reserve owner's loop.

**For the node** (run by the founder): a library of 86 (`library create --form bilateral`); B's reserve (`reserve open
--form bilateral --market M.json --held 50`); a series (`series create`); B's order `order place --series S.json
--reserve RB.json --direction short --units 10 --price 0.5 --margin 1 --expiry DAA` (an expiry a minute after its rest
at the least) and A's `--direction long --takes-behind --margin 5.2`; after B's order rested a minute, `order match
--series S.json --long A.json --short B.json --reserve RB.json --take-script T.json` (the position of 249 bytes holding
1.2 KAS, the reserve 55). A's loop over a folder holding the position and the reserve's file (`executor run --dir DIR
--keys KEY --key KEY --feed-log M=LOG --committee R.json --node URL --submit --jobs keep,watch`): its mark where its gain
reaches half the floor, applied after its period; at the day its close at the day note's price, applied; `reserve
apply-note --note N.json --reserve RB.json` pays A out of B's reserve. B's other order ended firm by `order cancel
--reserve RB.json --take-script T.json`.

## As built, O3c: the taker that values a writer's order, the reserve owner's loop, the Indexer (16 December 2026)

Built from `0616dbe` (main: O3b, live runs 52 and 53) by one builder of the tool; nothing run on a node. What O3b left
"not built" (decisions 91, 106, and 90's "by hand"): **the taker that values a writer's order behind a reserve** (4.3's
last point; 8.1, 6), in the tool's `buy --series` and in the loop's job take; **the reserve owner's loop** taking its
writer's orders off the market by the firm end and applying the written and the held options' notes into its reserve;
**the registry's folder and the Indexer** reading O3a's and O3b's matches and a series' order naming a reserve. No
script, no library and no pinned artifact changed: the library stays of 86 names at 9 KAS a copy, and every
transaction is one the scripts of O3a and O3b already take. **Not built**: both behind; a `sell --series` naming a
reserve; a hedge of an option the taker took (it is held to its day: see decision 111); a value read of the
committee's own prices (the taker reads its feed's log, as the futures taker reads its feed).

| Piece | Where |
|---|---|
| The value: `black` (Black's, no drift, no rate), `norm_cdf`, `Series::value`, `value_taken`, `below_value`; `YEAR_DAA`, `VALUE_SAMPLE_S` (300), `VALUE_HAIRCUT_BPS` (2,500) | `kpf_protocol::options` |
| The volatility log read (`vol_read`: the newest line not thin, of the five-minute sampling, two hours old at the most), `VALUE_LEAST` (0.1 KAS); `buy --series` taking a writer's order behind its reserve below its value (`buy_pick`), its own order facing a reserve, its match waiting for its order's landing | `crates/kpf-cli/src/option_cmds.rs` |
| The log saying its sampling (`"sample"`, `"grid"` in each line) | `tools/feed/volatility.py` |
| The loop's option taker (job take), the owner's duties (job keep: the written notes applied, its writer's orders a taker would take ended firm), `--vol-log MARKET=FILE` | `crates/kpf-cli/src/bwatch_option_take.rs` (new, a module of `bwatch_option.rs`); `bwatch.rs` (the state's `optionTaking`, `optionTook`; the round) |
| A writer's order naming a reserve ended firm at its expiry (job days) | `bwatch_option.rs` (`series_orders`) |
| The futures taker passing a series' order by | `bwatch_either.rs` (`takes`) |
| The Indexer: a match of `KpfOrderMatchBehindOption` rebuilt (`behind_made`, both entries), a series' order naming a reserve written with its series, a firm end's reserve written again | `bwatch_option.rs` (`behind_made`), `bsync.rs`, `bsync_option.rs` |
| Tests | `crates/kpf-protocol/tests/options_model.rs` (`the_takers_value`); `crates/kpf-cli/tests/options_behind_cli.rs` (`a_buy_takes_a_writers_order_behind_its_reserve_below_its_value`); `options_loop_cli.rs` (`the_option_taker_takes_a_writers_order_below_its_value`, `the_reserve_owner_ends_its_writers_order`; the notes applied by the loop in `the_loop_on_the_holder_behind_its_reserve` and `the_loop_on_the_writer_behind_its_reserve`); `options_indexer_cli.rs` (`the_indexer_keeps_the_options_behind_a_reserve`) |

**Sizes** (m; nothing new on chain): the taker's holder's order is `order place --series --takes-behind`'s
(`KpfOrderPlace`: 2,353 bytes, compute mass 5,923, a dry run); its match is O3b's with the take beside, 15,157 bytes
(`auditO3_options_249`); the owner's firm end 13,630; the written note applied 5,708; a take is so two transactions,
about 17.5 kB and 0.04 KAS at the relay floor. The volatility log's line is some 30 bytes longer (`"sample": 300,
"grid": false`). The Rust: the value 66 lines in the model, the loop's taker and the owner's duties 491 (a new module),
the Indexer's rebuild about 120.

**Decided while building** (the page leaves each open, or the code as it stands decided it):

107. **The value, and its sampling.** A writer's order is valued by Black's value of a European option on the market's
    own price with no drift and no rate (`options::black`: settled in KAS at the market's price of KAS, nothing earns
    on either side; never below its worth exercised, which it is with no time or volatility left), the years to the day
    at ten DAA a second and 365 days a year (`YEAR_DAA`, the log's year), a unit's value in sompi rounded down and no
    more than the premium's bound. The volatility is the market's log's a year (`tools/feed/volatility.py`), **sampled
    at five minutes** (`--sample 300`, a window of a day): on W3's 45 hours of XAG/KAS the grid's ten seconds read 63.7
    % (a feed whose readings repeat between moves reads low), a minute 70.5 and five minutes 67.6, the usual compromise
    between a sampling's noise and its count. Each line of the log now says its sampling (`"sample"`, `"grid"`), and a
    taker reads its newest line that is not thin, of the five minutes alone, no older than 72,000 DAA (two hours; the
    log writes a line an hour) at the present; any other is refused, said.
108. **The margin: a quarter of the volatility, and 0.1 KAS.** A writer's order is taken only where its premium is below
    the value at three quarters of the log's volatility (`VALUE_HAIRCUT_BPS` 2,500, `Series::value_taken`) by more than
    0.1 KAS for the units taken (`VALUE_LEAST`, the futures taker's least, about its costs). The margin is taken off the
    volatility, not the price: out of the money the value halves where the volatility loses a quarter (K 12 at 10, a
    month, 80 % a year: 0.309 against 0.143), so the margin is widest where a misread volatility costs most; a quarter
    covers the samplings' spread (±5 %), a day's window's error (288 returns, about 4 %) and a day's change of the
    volatility. P249-W's call (K 10, 0.5 a unit) at the money 30 days before its day at 67.6 % is worth 0.772 KAS and read
    at 0.579: ten units at 0.5 are below it by 0.79 KAS and taken; at 0.58, not.
109. **`buy --series`** takes a writer's order behind its reserve only from its rest's end, its reserve's file in
    `--dir`, and only below its value by the margin: `--vol-log FILE`, the market's price of `--price-file` or
    `--feed-log`, the present of `--daa` or the node; else it is passed over and said (its reserve's file lacking, its
    rest not ended, no volatility, a line of another sampling or too old, no price, not below its value), and the buy
    takes the next crossing order or rests its own. An order in the position is taken at its limit as before. Its own
    order then faces a reserve (`--takes-behind`, direction 31) and is matched beside a copy of the take
    (found at the node, or `--take-script`: decision 117). A match reads its orders' landings, so the buy's own order is matched once it is in a block:
    waited for thirty seconds where it was sent to a node, as the futures `buy` waits; else the match is said, to send
    once it landed (O1's `buy --series` built the match at once and was refused for the landing unknown).
110. **The loop's taker** (job take, on by default where the loop holds the participant's keys): every writer's order of
    a series' book behind a reserve that backs the other side of a position of the keys (of the 249 form's futures, or
    of options: the holder in the position faces the writer's reserve, the writer the holder's), not the keys' own, is
    valued each round at the present as the futures taker reads it (its feed's newest reading no older than 150 DAA, the
    committee's note of that time where the folder holds one) and by `--vol-log MARKET=FILE`. One below its value by the
    margin, its day beyond a statement's life, is taken as the futures taker takes: a holder's order of the key facing
    it, placed 100 DAA before the rest's end, at the order's limit (it rests, so every match of it writes that), its
    margin the premium and a note's least (0.2 KAS, the holder's in the position), its cap 0 (the base of its bonds the
    maintenance's rate of N_s), expiring two minutes after the rest's end or at the day less a statement's life, of the
    most units within `--take-budget` (one budget with the futures taker's: a take counted at its margin and the bond of
    one statement) that the reserve takes (`take_written`); matched at the rest's end beside quiet copies of the match and
    the take, built again on others where the node refuses a copy another spent. The futures taker passes a series'
    order by (it names no market's terms). A holder's order of the loop's whose aim is gone, or no longer below its value,
    is cancelled by its key (`KpfOrderCancel`).
111. **What the taker holds.** The position a take makes is the key's as the holder in the position, the writer behind
    its reserve, as any of the cell b: the loop's option duties mark its gain out of the reserve near the floor and close
    it at its day (decision 105). Unlike a futures take, it is not closed at the next grid time (an option is not closed
    before its day: "close and sell are one"), so its gain is the value's expectation and not a price's difference
    locked in; it is counted in the take budget until its day. That is the margin's reason.
112. **The notes, applied by the loop** (decisions 90 and 106, "by hand"): with job keep, a written option's note of the
    folder (`written-note`) is applied to its reserve (`KpfResApplyLeftOptionBilateral`, as `reserve apply-note`) where
    the reserve is the keys' or the note pays a key of theirs, the reserve's file in the folder (one that pays the keys
    and whose reserve's file the folder lacks is said); with a node a note that stands no more goes to `spent/`, and one
    sent is not sent again while it may land. A held option's note (O3a, of no legs) was applied already by the 249
    form's duty on a note into a reserve of the keys (`bwatch_either`, as any note of no legs): a loop's test shows it
    now. Two loops on one funder build the same apply; the node's own copy is counted sent (LIVE-53, 1).
113. **The owner's writer's orders off the market.** With job keep, the keys' own writer's order behind their reserve
    that a taker would take at the present (the same value and margin: placed so, or the market moved since; decision
    119) is ended by its owner's key, firm (decision 103: its reserve shown, a copy of the take beside), from its firm
    time (its rest, its open minute and twice the quiet after the reserve and the copies landed: during the minute the
    exposure rule keeps it open to anyone, the takers' minute); before it, said and looked at again then. Nothing is
    ended where the loop holds no volatility log of its market, nor an order past its expiry (job days ends it).
114. **At its expiry** (job days): a writer's order naming a reserve is ended firm, its reserve's file the folder's and a
    copy of the take beside, by its owner's key or by anyone's (the sender keeping one min fill's share of the tip). O3a's
    loop ended it by the plain end, which O3b's script refuses for a writer's order (decision 103): a gap of O3b's.
115. **The Indexer reads O3a and O3b** (decision 91): a series' order naming a reserve, placed (the series its payload)
    or what rests of one after a match, is written as `order place --series --reserve` writes it (`series-order-behind`,
    its series kept) and listed by `book --series`; a match of `KpfOrderMatchBehindOption` is rebuilt from its copy's
    arguments at its orders' landings, as a match of `KpfOrderMatchOption` is: `match` (eleven arguments: the holder's
    order naming its reserve, the writer's in the position; `option_behind::option_match_behind`) and `write` (twelve:
    the holder's facing a reserve, the writer's naming its reserve, the reserve as its take shows it, its rows, books and
    moving part with the series' first 90 bytes its terms, its seed and row; `option_match_written`): the position of 249
    bytes, the rests, the reserve after its take; a line of `options.jsonl` each. A writer's order's firm end (nine
    arguments) writes the reserve it shows again as it was, which the folder's file of it is.

**Totals** (release builds): `cargo test -p kpf-protocol`, 1,030 passed and none failed (its binaries in batches, the
last ones beside each other; `legout_w3` alone 2,415 s); `cargo test -p kpf-cli`, 417 passed and none failed;
`kpf-artifacts check` matches (no artifact changed); `tools/check-words.py` 0; `tools/check-sil-comments.py` 0 errors
of 96 files (no script changed).

**Not verified**: anything on a node (the taker's two transactions, the owner's firm end and note's apply by a loop, the
Indexer on testnet-10's chain); a volatility log of the five-minute sampling beside a running feed.

**For the node** (run by the founder): beside each feed of a market with options, `python tools/feed/volatility.py --log
DIR/oracle.jsonl --sample 300 --follow 600` (its `volatility.jsonl`). P249-W as in O3b, and B's second writer's order at
a premium below the call's value (deep in the money, or a long day out): A's loop with `--jobs keep,watch,take --vol-log
M.json=DIR/volatility.jsonl --anchor A.json --registry REGISTRY-tx.json` places its holder's order 100 DAA before the
rest's end and matches it at it; B's loop with `--jobs keep,days --vol-log ...` ends a writer's order a taker would take
from its firm time, ends one at its expiry, and applies the written note at the close's apply. `registry sync` beside them
rebuilds both matches, the rests and the reserve.

## As built, after live run 54: the reserve's addition, the take's copy at the node, the taker's lines (17 December 2026)

Built from `9a9935c` (main: O3c, live run 54) by one builder of the tool; nothing run on a node. Three findings of
docs/LIVE-54.md ("What the run found", 1 to 4). **No script, no library and no pinned artifact changed**: the library
stays of 86 names at 9 KAS a copy; every transaction is one the library of 86 already takes.

| Finding | What was so | Now | Where |
|---|---|---|---|
| 2: "a reserve of the 249 form takes no deposit" | The addition was built (`reserve deposit`, `KpfBackedDeposit`, review T39-5), but three refusals said otherwise: `position deposit` of a side behind said "`reserve deposit` is not built at the command line", and of an option position "not built" with no pointer; a reserve's command given a file it could not read (a path moved to `spent/` or never written) answered "of the 171-byte family". Which of them the run met is not recorded | The two `position deposit` refusals name `reserve deposit --reserve R.json --amount KAS`; a file not read is said so, with why; an addition below 0.2 KAS refused with the least said (the builder refused it in other words) | `either_cmds.rs` (`deposit`, `deposit_reserve`, the help), `option_cmds.rs` (`route`), `lib.rs` |
| 3: the take's script passed by hand, a stale copy refused | A copy given by a file was refused where the node no longer held it (`UTXO ... is not at the node`); the help and `buy`'s line named `--take-script FILE` as if needed | A copy given that the node does not hold gives way to one found there, said in one line; with no file it is found there as before; the help and `buy`'s line no longer ask for one; the loop's take looks at the node where its `--scripts` files give no copy the node holds | `bilateral_cmds.rs` (`script_in_as`, `script_file_in`), `bwatch.rs` (`quiet_copy`, `other_copy`), `option_cmds.rs` |
| 1: an ALARM every round for an order the budget cannot take | `alarms.push` each round, about every 100 DAA | Said once, a plain line, and again only where it changed; of the futures taker too | `bwatch_option_take.rs`, `bwatch_either.rs` (`told_once`), `bwatch.rs` (`Runtime::takes_told`) |
| 4: the owner's line | "the market moved since it was placed", of an order that may have been placed below its value | What is so now | `bwatch_option_take.rs` (`own_orders`) |

**Decided while building:**

116. **The reserve's addition is `reserve deposit`, by `KpfBackedDeposit`** (one of the ten shared scripts every library
    of the live forms holds, the 86 among them; the 171 family took it too: it reads a moving part of 171 bytes, which a
    reserve of the 249 form is). Its owner's key alone, 0.2 KAS at the least (a note's least, the script's), the
    reserve's id kept. It raises what the reserve holds and nothing else, so what it must not break stands: **its rows
    and floors** as they were (an option's row, the call's floor at K and the premium, the gate's requirement: a test
    shows them the same before and after); **a called reserve** stays called, its claims as they were, and is brought
    back by anyone's `reserve back` once it holds what they ask (a test shows both); **orders resting on it**: the addition
    spends and writes the reserve's output, so a take of an order on it waits `QUIET_DAA` (20 DAA) after the addition
    lands, and the order's firm end `2 x QUIET_DAA` (`firm_until`): an addition ends no order sooner, and an owner that
    adds every two seconds holds its orders off the takers no more than a withdrawal or any spend of the reserve already
    could (the jam the exposure rule names; its own end waits as long). The loop and the Indexer read the addition
    (`KpfBackedDeposit`'s arguments, review T39-5). The writer of live run 54 that wanted more room behind its orders adds
    to the reserve its takers face; it needs no second reserve. Not built: an addition by the loop (at the command line
    only, as the brief asks); a deposit into the position of a side behind (it keeps no margin there).
117. **A script's copy at the node.** Every use of a copy writes it again at a new output, so a copy's file is stale
    after the next use of that script by anyone (live run 53's match spent the library's `KpfResTakeOption`, and live run
    54's match, given that file, was refused). With a node, a copy given by a file (`--script`, `--take-script`,
    `--settle-script`, `--risk-script`, the files of the loop's `--scripts DIR`) that the node does not hold gives way to
    a copy of the same script under the same library found at the node (`tcmds::found`: none a waiting transaction
    spends where another is free), said in one line ("--take-script FILE is not at the node ...: script
    KpfResTakeOption: the copy at TXID:I, found at the node in its place"), as an anchor gives way (live run 38). Every
    copy of a script under one library is the same bytes under the same id, so nothing but the outpoint changes; a file
    of another script's bytes or another library's is refused as before. Without a node a file is taken as it stands.
    The loop's take (`quiet_copy`) looks at the node, for a copy that stood `QUIET_DAA`, where the folder's files give
    none the node holds; `other_copy` skips a file the node does not hold. The help, `buy --series`'s line of a match to
    send later and the owner's ALARM name no `--take-script FILE`.
118. **The taker's line of an order it cannot take.** Where what is left of `--take-budget`, or the reserve, covers no
    take of a writer's order below its value (the option taker) or of a reserve's order off the market (the futures
    taker), it is said once, a plain line `take: ...: not taken: ...`, not an ALARM: nothing failed. It is said again
    only where the order (its hash: a part filled writes another), its reserve's output or what is left of the budget
    changed (`told_once`, kept in the loop's process: a loop started again says it once more). An ALARM stays for what
    failed or waits on someone: an order or a match not sent, a cancel not sent, a reserve's file the folder lacks, a
    reserve with no row for the series.
119. **The owner's line says what is so now.** The loop knows the market's present, not the market at the order's
    placing: "its premium is below that value now by X KAS for all its units, so a taker takes it" (decision 113 so
    worded: placed below its value, or the market moved since).

**Sizes** (m): the addition to a reserve of the 249 form, 1,716 bytes, compute mass 4,816 (0.004816 KAS at the relay
floor; the same whatever rows the reserve keeps: the script reads its moving part and the hash of its fixed part).
Nothing else on chain changed. The Rust: the lookup some 40 lines, the once-said line 15, the refusals 15.

**Tests**: `options_behind_cli.rs` (`a_writers_reserve_is_added_to_by_its_owner`: B's reserve of 1 KAS does not take
its writer's order of 12 calls, B adds 49 KAS with the order resting on it, the match then takes 10, a second addition
leaves the row and floors as they were and the rest's firm end counts from the new landing, A's key and 0.1 KAS
refused, `position deposit` of B's side behind pointing to `reserve deposit`); `either_cli.rs`
(`an_addition_to_a_called_reserve`: called by a note, `reserve back` refused, 30 KAS added, still called with its claim of
25, then brought back); `options_indexer_cli.rs` (in
`the_indexer_keeps_the_options_behind_a_reserve`: a writer's order's firm end against the test's node, given the
library's spent copies of the match and the take or no take at all, spending the copies the match wrote);
`bwatch.rs` (`a_spent_copy_of_the_folder_gives_way_to_the_nodes`); `options_loop_cli.rs`
(`the_option_taker_says_once_an_order_its_budget_cannot_take`: two rounds of one process, one line and no ALARM; the
owner's line in `the_reserve_owner_ends_its_writers_order`); `help_cli.rs` (a reserve's command of a file not read).

**Totals** (debug builds, which hold every sum to overflow): `cargo test -p kpf-protocol`, 1,030 passed and none
failed (`legout_w3` alone 2,466 s, the last 36 binaries beside it); `cargo test -p kpf-cli`, 421 passed and none failed
(417 and the four new: a unit test and three of the command line, beside the asserts added to four); `kpf-artifacts
check` matches (no artifact changed); `tools/check-words.py` 0; `tools/check-sil-comments.py` 0 errors of 96 files (no
script changed).

**Not verified**: anything on a node (the addition to a reserve with orders on it, a match whose take's file is stale,
the loop's lines over many rounds).

**For the node** (run by the founder): B adds to its reserve of live run 54 while a writer's order rests on it
(`reserve deposit --reserve R.json --amount 30 --node URL --submit`), and A's `buy --series` takes it with no
`--take-script`; A's loop with `--take-budget 8` facing a 10-unit order says it once.

## As built, after the lost statement (17 December 2026)

Built from `4811e8f` by one builder of the tool; nothing run on a node. Live run 54's follow-up: A's loop (job keep, the
holder's key) stated the holder's mark on a position of O3b (`KpfBiStateOptionBehind`: the position at input and output
0, the writer's reserve shown at 2), the node took it (it landed at DAA 651,168,782), and the process was stopped (by
its PID, to swap binaries) after the submit and before it wrote the transaction's files. Every folder then lost the
statement, the position and the reserve: the restarted loops said both files "spent by the transaction ...
KpfBiStateOptionBehind made an object under the id at output 0 that is not rebuilt", later "its spender was not
found"; `registry sync --catch-up` of a registry's folder stopped 198 minutes was refused one answer of the chain over
16 MiB, and its cursor file had grown to 39 MB (169 MB by the time it was looked at); and a mark already applied stayed
in the folder, its apply tried every round ("the writer's reserve's file is not in the folder"). **No script, no
library and no pinned artifact changed**: the library stays of 86 names at 9 KAS a copy.

| Finding | What was so | Now | Where |
|---|---|---|---|
| A send lost between its submit and its files | `finish_signed` submitted, then the command (or the loop's `send`) wrote the files; nothing was written before the node was asked | A record of the send is written first, in every folder its files go to (`DIR/sending/TXID.json`: the transaction, the addresses of what it spends and writes, the files planned); deleted once they are written, or once the node refused it. The loop's next reading of the chain, or `registry read-tx --dir DIR --node URL`, resolves a record left behind (decision 120) | `sending.rs` (new), `ocmds.rs` (`finish_signed`), the `sent` of `bilateral_cmds.rs`, `option_cmds.rs`, `token_cmds.rs` (their files computed apart: `bilateral_files`, `made_files`), the loop's sends (`bwatch.rs`, `bwatch_option.rs`, `bwatch_token.rs`), `files.rs` (`write_named`) |
| A statement of the 249 form not read from the chain | The reading of `KpfBiStateOption` and `KpfBiStateOptionBehind` took thirteen arguments; the 249 form's copy shows fifteen (the writer's reserve's fixed part's hash and moving part), so no statement of O3a or O3b was ever rebuilt by anyone's reading; the reserve it shows, written again, was an output "not rebuilt" for both files; nor was a mark's apply (`KpfBiApplyWithdrawOptionBehind`), an end's note to a reserve, or a writer's order's firm end or match read for its reserve | Rebuilt: the statement (fifteen arguments, its outputs read as the 249 form's, its bond what its output holds beyond the position's coins, bound or of a stranger), the reserve shown written again as it was, the mark applied or given back and the reserve after it (from the apply's arguments), the written option's note and the holder's note of an end, the reserve of a firm end and after a match's take (decision 121) | `bwatch_option.rs` (`candidates`, `made_of`, `beside_of`), `bwatch_either.rs` (`candidates`, `mark_written_of`), `bwatch.rs` (`candidates`, `made_of`, `Spent::option`), `bsync.rs` (the Indexer's notes) |
| A catch-up refused at one answer, its cursor growing | An answer over the connection's 16 MiB refused the reading, at the same answer every time; nothing read was walked, and each run kept every accepted id it read | The window of blue score opens or narrows as after a timeout, the connection is taken again, and the reading goes on in the same run; an answer over 4 MiB opens or halves the window (decision 122) | `follow.rs` (`read`, `Window`, `too_large`, `BYTES_TARGET`), `node.rs` (`reopen`) |
| A statement applied, applied again | Its spender was read but not rebuilt (the apply of the cell b): the file stayed, an alarm; the position its apply wrote went to `gone/`, whose files said nothing to `spent_by_folder` | An option statement or a disputed one whose spender was read is moved to `spent/` whatever that made (said, as a bilateral statement is); a file of `gone/` that says its landing says what its transaction spent (decision 123) | `bwatch.rs` (`Spent::option`, `spent_by_folder`) |
| No way to read one transaction by hand | A human was told to "read that transaction and dispute by hand" | `registry read-tx`: one transaction read into a folder as the loop reads a spender, the folder's objects it spent (and those of its `gone/`) followed to it, what it made written at its landing (decision 124) | `bwatch.rs` (`read_tx_cmd`, `read_tx_into`, `SpentHome`), `lib.rs` |

**Decided while building:**

120. **A send is written down before it is sent.** Every submission goes through `ocmds::finish_signed`, so the record is
    written there: with `--submit`, before the node is asked, `DIR/sending/TXID.json` in each folder the send's files go
    to (the out dir, and the loop's folder for its own sends), holding the transaction (`kpf-tx/1`'s), the address of
    each input and output, and the files of what it made as the command would write them, each planned by the command
    for this transaction alone (`sending::plan`, `take_plan`: a plan of another transaction is dropped). The node took
    it: the files are written, then the record deleted; refused: the record deleted. A process stopped in between
    leaves the record, and a reader of that folder with a node resolves it (`sending::resolve`): the transaction waits
    at the node, its files written of no landing; an output of it is listed, or its id is in the chain the reader read,
    its files written with that landing; it waits no more and an input of it stands, it did not land and cannot now, the
    record deleted and nothing written; none of these, the record kept and said, with the command that reads it by
    hand. The loop resolves its folder's records each reading of the chain, after the chain is read and before the
    folder is listed, so the files of a send its last process lost are read in the same round as any other. A command
    run by hand leaves its record in its out dir; `registry read-tx --dir OUT-DIR --node URL` resolves it. The cost: a
    file a submission, of about twice the transaction's size, written and deleted.
121. **The 249 form's option transactions are read from the chain.** `KpfBiStateOptionBehind`'s copy shows fifteen
    arguments (decision 99's reserve: its fixed part's hash and moving part, zeros where none is shown); a statement is
    rebuilt from them as O1's is, its outputs read as the 249 form's (`Outs::read_249`: a mark's one entry), its bond
    O1's or what the statement's output holds beyond the position's coins (decision 99 counts the ask, and the
    reserve's coins where shown, which nothing else shows), bound by its stater's time where its key is the side's, and
    as it is where a stranger closes the writer's side behind a called reserve; each held to the output's script. The
    reserve it shows is written again as it was (its moving part the arguments' fourteenth): the reserve's file is read
    to that output, and the option file to the statement, each skipping what the other follows. The holder's mark
    applied (`KpfBiApplyWithdrawOptionBehind`, `apply` or `back`): the position its end leaves or given back, and the
    reserve after it, rebuilt from the apply's arguments (the position as the mark binds it, the statement, the words,
    the reserve's parts: `option_behind::mark_written_applied`). An end applied of the cell b writes the written option's
    note, and of the cell a the holder's note of no legs: both rebuilt and written as the loop's apply writes them
    (`beside_of`), by the loop and by the Indexer. A writer's order's firm end shows its reserve and writes it again as
    it was, and a match's `write` the reserve after its take (`behind_made`, at the two orders' landings). A reserve read
    to an option transaction must be rebuilt among what it made, or the reading says so. Not read from the chain: a
    written option's note applied to its reserve (`KpfResApplyLeftOptionBilateral`): what the note held is not shown by
    the transaction, and the reserve after it hangs on it; the reserve owner's loop writes it when it sends it, and its
    record keeps it from a stop (decision 120).
122. **A catch-up in pieces.** The connection takes a message of 16 MiB at the most (`tungstenite`'s frame); the node
    answers `getVirtualChainFromBlock` with up to 2,480 chain blocks and every id they accepted, and on testnet-10 in the
    run some 52 ids a chain block made one answer 16.9 MB. An answer refused for its size ("Space limit exceeded:
    Message too long") opens the window of blue score the reading asks within (`minConfirmationCount`, as after a
    timeout: a quarter of 600 at first), the connection is taken again (the refused frame's bytes are still on the old
    one: `Node::reopen`, its network checked again), and the reading goes on in the same run. An answer over
    `BYTES_TARGET` (4 MiB) asked whole short of the present opens the window; one of a window halves it, and the window
    doubles only below half of that and half the time target. Why the cursor grew: a reading short of the present walks
    nothing (the walk holds the chain read to the node's list at the present), so every block read keeps every id it
    accepted, which the walk needs to find a transaction; each run of the catch-up stopped at the same refused answer,
    kept what it had read, and asked again from there. The run's store held 42,091 chain blocks, 41,091 not walked, with
    2,124,277 ids. Now the reading reaches the present, walks, and prunes the store to its newest 1,000 blocks and 20,000
    ids (`DENSE`, `RECENT_IDS`); while a catch-up is under way its store holds the ids of what it read, and no more. A
    store's check of a block added already is one set an answer, not a scan of the store a block.
123. **A statement whose output is spent is not tried again.** An option statement, or a disputed one, whose spender
    the loop read is moved to `spent/` whatever its spender made, and said where it is not rebuilt, as a bilateral
    statement is (review IR25-2): an output spent is spent, and no duty of it can be sent. And a file of `gone/` that
    says its landing says what its transaction spent (`spent_by_folder`): the run's apply wrote the position, which a
    loop put in `gone/` once the lost mark spent it, and the mark that apply had spent stayed and was applied every
    round.
124. **`registry read-tx`.** One transaction read into a folder (a loop's or a registry's) as the loop's reading reads a
    spender (`Spent`, its folder its own: `SpentHome`): the folder's objects it spent, of the folder and of its `gone/`,
    each followed to it, what it made rebuilt and written at its landing, and they moved to `spent/`; kept under its
    accepting block where the folder's store holds that block. The transaction: `--tx FILE --daa DAA` (a file of this
    tool, or the node's JSON of it); `--txid ID --block HASH` (the chain block that accepted it, its landing that block's
    DAA; or a block that holds it, its landing `--daa`, else that block's own); `--txid ID` with the stores of the folder
    and of `--store CURSOR.json` (another folder's, a registry's) holding its accepting block. With no transaction named,
    the folder's records of sends are resolved (decision 120). A transaction that spends nothing of the folder is said
    and refused.

**Sizes** (m): nothing new on chain. The record of a send: the transaction's JSON (the mark: 6,249 bytes, some 13 kB as
JSON) and its files (about 2 to 4 kB each), written and deleted at each submission. The Rust: the record and its
resolving some 230 lines (a new module), the readings of decision 121 some 150, the window 30, the command 150.

**Tests**: `lost_statement_cli.rs` (new, on a node of a chain in this process; P249-W):
`a_mark_sent_by_a_stopped_loop_is_written_again_and_read_by_the_other` (A's loop marks, the node takes it, the process
stops before its files (a test's stop, `sending::set_test_stop`): its record stands and nothing is written; the node puts
it in a block at 31,035 and A's loop started again writes its files landed there, the position and the reserve to
`spent/`, no second mark; B's loop, its folder holding the position and the reserve alone, reads the mark from the chain:
the statement, the reserve written again as it was); `a_transaction_is_read_into_a_folder_by_hand` (`registry read-tx`
of the mark, the position in `gone/`, and of its apply: the position the mark leaves and the reserve after it, the
loop's own files; read again, refused; a folder holding the statement and its apply's position in `gone/`: the
statement to `spent/`, no apply sent). `follow.rs` (`an_answer_too_large_for_the_connection_is_read_in_pieces`),
`sending.rs` (`a_plan_is_taken_once_by_its_own_transaction`).

**Totals** (debug builds): `cargo test -p kpf-cli`, 425 passed and none failed, twice (421 and the four new); the
protocol's tests are not run (nothing of `kpf-protocol` changed). `kpf-artifacts check` is not run (no artifact changed); `tools/check-words.py` 0;
`tools/check-sil-comments.py` 0 errors (no script changed).

**Not verified**: anything on a node (a record resolved after a real stop, a catch-up read in pieces on testnet-10's
chain, `registry read-tx` of the lost mark).

**For the node** (run by the founder's operator): the lost mark of live run 54. Stop the loops of `run/w3/o1/c` first.
Then `kpf registry read-tx --dir run/w3/o1/c --txid TXID --store run/w3/o3c-reg/cursor.json --node URL` (TXID the
spender of the loop's ALARM line; the registry's store read the chain over DAA 651,052,800 to 651,173,213, which holds
its accepting block); else `--txid TXID --block HASH --daa 651168782 --node URL`, HASH the block that accepted it or
holds it (an explorer of testnet-10 says it). It says how many objects of the folder and of its `gone/` it spends (the
position and the writer's reserve: 2), writes the statement and the reserve written again at DAA 651,168,782, and
moves the two to `spent/`. Then start the loops again: the mark stood long ago, and the holder's loop applies it with
the writer's reserve (or anyone gives it back a grid step after its first time). `kpf registry sync --dir
run/w3/o3c-reg --lib ... --registry ... --node URL --catch-up` reads on in pieces, run again until it says it is at the
present.

## As built, after the marks the reserve does not pay (17 December 2026)

Built from `4623fbc` by one builder of the tool; nothing run on a node. Live run 55, on the node: an O3b position (B
writes a call at K 42, 10 units, behind its reserve, which backs other rows too; A holds in the position). With the
market near 43.9 to 44.0, A's loop (job keep) stated the holder's mark ("gains 9.93 KAS ..., half the option's floor of
10.625 KAS ... or more") every few minutes; after each dispute period its apply found the mark "given back (the reserve
does not pay it)", 1.2 KAS of bond back; and the next grid time it stated the same mark again: 84 marks and 75
give-backs in about 90 minutes, 153 transactions, each paid. **No script, no library and no pinned artifact changed**:
the library stays of 86 names at 9 KAS a copy; nothing of `kpf-protocol` changed.

**What the design says happens when the writer's reserve does not pay the holder's mark.** A mark is paid only from
the reserve's free coins, and only where, after it and with every floor kept (the option's at its new entry), the
reserve still holds free the same move for every other row it keeps (decision 101; `docs/DESIGN-MARK-LIVE.md` 0, 4, and
the founder's answers 2 and 3 there: R2, every other row on either side). Otherwise nothing moves: the position is
given back as it was, the stater's bond back. **A mark never takes a floor, never writes a claim and never calls a
reserve.** What protects the holder then is what the reserve keeps for it whatever its owner does (`TOLD_FLOOR`, "KEPT
FOR YOU WHATEVER THE RESERVE'S OWNER DOES"): the option's floor F (the maintenance, 5 % at the least, of (e + x) n of a
call: decisions 94 and 95), paid at once at the leg's end, called or not (decision 102); beyond it, the close's note is
paid whole where the reserve passes its test, else the rest is a claim and the reserve called, every claim paid its
floor and then the same multiple of its floor. The owner's withdrawal keeps what the written option can still owe from
its counted entry, (limit - e) n of a call (decision 94), so the gain stays in the reserve; what is not sure is its
share beside the reserve's other rows'. On futures, a side whose mark is given back may close at the next grid time
(DESIGN-MARK-LIVE 0, 4); an option is not closed before its day (S3, 2.7), so the holder's close comes at the day. The
one exception the design writes is a called reserve: anyone closes the writer's side before the day by the called
mark, the reserve shown (4.3; decisions 98 and 104; N48: the worth beyond the worth exercised is lost to the holder),
as every loop closes a called reserve's positions on futures. No liquidation or step of either side is built on this
form (decisions 98, 100 and 105), and no rule lets the holder call the reserve: a reserve is called by a note it cannot
pay. A partial mark (a mark at a price nearer the entry than the grid's) is no statement the scripts take: its price is
the grid reading's, disputed otherwise.

So the design leaves nothing to state while the reserve does not pay: the loop's churn was the loop's alone (decision
105 marked at the trigger without asking whether the reserve pays). Decided:

125. **The holder's loop states only a mark the writer's reserve pays.** Before stating, the loop runs the apply's own
    test (`option_behind::mark_written_applied`, decision 101) on the statement it would send and the writer's reserve
    as its folder's file of it stands (`writer_reserve`: with a node, its output unspent there). Where it would be given
    back, nothing is sent; the loop says so once, a plain line (why: what the reserve holds against the gain, its
    claims and its floors after the mark, or the test of its other rows; and what stays kept for the holder: the
    option's floor, paid at once at the close at the day, the rest as far as the reserve then pays, and the owner's
    withdrawal keeping what the option can still owe), and again only where the position's or the reserve's output
    changed. Each round the test runs again at the newest reading, on the loop's machine and for no fee, so a deposit
    into the reserve, its other rows leaving or a price at which the mark is smaller states it. With no file of the
    reserve the loop cannot test it: a mark that must show the reserve (its gain above the bond's other parts and the
    position's coins) is refused by the tool, an ALARM said once; one that need not is stated, and where the position
    comes back at the leg's entry it was stated from (given back), no mark is stated again until its gain is half the
    option's floor above the one given back, or the folder holds the reserve's file. The memory of what was said and
    stated is the loop's process's (a loop started again says it once more). Why this and not another way: it is the
    founder's answer for marks (nothing happens; a mark never calls), it changes no script, and a mark the loop can
    tell will be given back buys the holder nothing and costs it two fees.
126. **Where the writer's reserve is called, the holder's loop closes the writer's side before the day** (job keep):
    by the called mark, the funder stating it, the reserve shown, as `position close --called --side b --reserve R.json`
    and as the futures loop closes a called reserve's positions; its note asks the reserve the option's worth
    exercised, its floor paid at once and the rest a claim sharing with the reserve's other claims (N48 told). A mark
    is given back while a reserve is called, so none is stated then. The close's apply (any loop) writes the note's file
    (`written-note`), applied to the reserve as any written note (decision 112, or `reserve apply-note`).
127. **The writer's side.** The writer behind its reserve takes nothing out of the position (decision 98), so its loop
    no longer looks at a "surplus" of it with `--withdraw-surplus` (a reading short of its room said that every round).
    B's loop states nothing on such a position before the day; it applies a holder's mark that stood (after its drawn
    time; the holder's own loop at once), and where its own reserve gives it back, says once a mark why ("your reserve
    ... does not pay the holder's mark ...": a deposit lets it be paid). The other refusals of the holder's mark and of
    the called close (the tool's, `--bond-max`) are said once a state of the position and the reserve, not each round.

| Finding | What was so | Now | Where |
|---|---|---|---|
| A mark stated again and again, given back each time | The trigger (decision 105) looked at the gain alone; the apply's test ran only at the apply | The apply's test before the statement; a plain line once; stated when it passes (decision 125) | `bwatch_option.rs` (`mark_written_duty`, `unpaid_why`), `bwatch.rs` (`Runtime::marks_held`, `marks_blind`) |
| A called writer's reserve and the holder's loop | Nothing: the mark given back while called, the called close by hand only | The writer's side closed by the called mark (decision 126) | `bwatch_option.rs` (`called_close`) |
| The writer behind with `--withdraw-surplus` | Looked at every round, said where the reading was short | Not looked at (decision 127) | `bwatch_option.rs` (`keeps`) |
| The reserve's owner, its reserve short | "given back (the reserve does not pay it)" alone | And why, and that a deposit lets it be paid (decision 127) | `bwatch_option.rs` (`apply_mark_written`) |

**Tests** (`options_loop_cli.rs`, P249-W: B's reserve of 55 KAS behind 10 calls at K 10):
`the_holder_states_no_mark_the_reserve_does_not_pay` (at 15 the gain, 50 KAS, is more than the reserve pays after its
floors: two rounds of one process, no statement, the line once, saying "55 KAS ... short" and what is kept; at 14, a
gain of 40 it pays, the mark stated; B's loop applies that mark with its reserve 20 KAS lower: given back, B told why;
with no file of the reserve the tool's refusal said once over two rounds; B's loop with `--withdraw-surplus` says
nothing of the writer behind) and `the_holder_closes_the_writer_behind_a_called_reserve` (the reserve's file written
called: A's loop states no mark and closes B's side by the called mark, its statement the writer's side with the called
mark said; B's loop finds nothing wrong in it; past its period A's loop applies it, the written note's file made).

**Totals** (debug builds): `cargo test -p kpf-cli --no-fail-fast`, 427 passed and none failed (425 and the two new); the protocol's tests are not run (nothing of `kpf-protocol` changed); `tools/check-words.py` 0; `tools/check-sil-comments.py` 0 errors (no script changed).

**Not verified**: anything on a node; the blind path of decision 125 (a mark stated with no file of the reserve and given
back by another loop) in a test (one process cannot see the position come back between its rounds offline); a called
close's note applied to a called reserve and its claim's share paid by the holder's loop (the futures call duties pay
claims of a called reserve's futures legs; an option's claim is the payer's as decision 102 writes it, not run here).

**For the node** (run by the founder's operator; folder `run/w3/o1/c`, market `run/w3/o1/m-o3b.json`, library
`run/w3/lib10.env`): stop A's loop of folder c, build this commit's release, start A's loop again as before (job keep,
A's key, the writer's reserve's file in the folder). Where the reserve still does not pay at the market's price, the
loop prints once "the holder's mark of ... is not stated: ... the writer's reserve ... would give it back (...)" and
sends no `position withdraw (the loop's, the holder's mark)` and no `statement apply (the holder's mark)` in the rounds
after; `kpf show --object RB.json --node URL` of B's reserve file shows what it holds and its floors. Then `reserve deposit` into B's
reserve enough to pay the mark (the line's "KAS short", or more where it names the other rows' test): within a round or
two of the deposit landing, the loop states the mark ("the reserve's file in the folder pays it") and applies it after
its period ("applied with the writer's reserve").

## As built, the covenant index (17 December 2026)

Built from `1445c40` (the workspace on rusty-kaspa v2.3.0) by one builder of the tool; nothing run on a node: the
public node of the runs is of v2.1.0 and has neither call. Two calls of v2.3.0 change how the tool reads the chain.
`getUtxosByCovenantIds` (rusty-kaspa PR #1152) lists the outputs that stand under covenant ids, by pages of a budget of
weighted reads, each output with its landing (`blockDaaScore`). `getTransactionsByAcceptingBlock` (PR #1164) gives
transactions whole by the chain block that accepted them, named by its hash or its DAA score, every input populated
with what it held and where it landed. Every script of a library stands under the library's id, every object of a
registry under the registry's, and every object of the committee under the committee's (docs/ARCHITECTURE.md 15.20,
`contracts/KpfObject.sil`). **No script, no library and no pinned artifact changed.**

Read in the sources (`~/.cargo/git/checkouts/rusty-kaspa-*/2607c46`), not asked of a node:

- The JSON method names are `getUtxosByCovenantIds` and `getTransactionsByAcceptingBlock` (`RpcApiOps`, camelCase;
  both in the wRPC router). The first's params are `{"covenantIds", "scriptPublicKeys", "fromDaaScore", "toDaaScore",
  "cursor", "budget"}` (the scripts a list always sent, empty for every script; the range inclusive); its answer
  `{"entries": [{"address", "outpoint", "utxoEntry"}], "nextCursor"}`, the cursor of four fields sent back as it came,
  null at the last page. The entries come in the index's order: the id, the landing, the script, the outpoint. A page's
  budget: a seek 10, a step 1; 1,000 where none is said, above 5,000 refused without `--unsaferpc`; a page's entries
  never more than its budget. It needs a node started with **`--utxoindex --covenant-index`** (else "NoCovenantIndex";
  the founder's note named `--utxoindex` alone).
- The second's params `{"acceptingBlock": {"daaScore": N} | {"hash": HEX}, "transactionIds": [...]}` (1 to 8,192
  ids), its answer `{"transactions": [...]}` in the order asked, each with `verboseData.transactionId` and every input's
  `verboseData.utxoEntry` (`amount`, `scriptPublicKey`, `blockDaaScore`, `covenantId`). A DAA score names the chain
  block of exactly that score in the node's selected chain when asked (a binary search of the selected chain store);
  none there, or an id the block did not accept, or older than the node's retention root, and the whole request is
  refused.
- **A UTXO entry's `blockDaaScore` is the DAA score of the chain block whose merge set accepted the transaction that
  wrote it** (`consensus/src/pipeline/virtual_processor/utxo_validation.rs`, `calculate_utxo_state`: each accepted
  transaction is added to the diff at the accepting block's score; the populated inputs of the second call come from
  that block's diff). So `getTransactionsByAcceptingBlock({daaScore: entry.blockDaaScore}, [txid])` gives the
  transaction that wrote an output listed, and an input's populated entry gives the landing of the one before it. One
  exception: the virtual block's own merge set is applied at the virtual's score, so an output it accepted is listed
  with that score until a chain block takes it, and no chain block of that score holds it yet.

Decided while building:

128. **A transaction is asked by its landing.** Every reader of the chain (the registry's folder, the loop, the
    committee's follow, the members' posts and disputes, a day's notes) reads a transaction by the DAA score of the
    chain block that accepted it (`Node::accepted_at`): the landing an output is listed with, or the landing the input
    that spent it shows (`ChainTx::landed`). So what happened in a registry since a reading is walked back from where the
    library's copies stand to where they stood (`follow::walk`, the loop's `walk_with`), as before, but each step is one
    request of a few kilobytes, and nothing else is read: no chain of accepted ids, no block's merge set and bodies. The
    walk ends at an outpoint that stood (the reader's place, `stood`), and orders what it read by landing and, at one
    landing, each transaction after those whose outputs it spends (`follow::chain_order`). A match's two orders' landings
    are the landings its inputs show (`bsync::landings_of`): no search for an order older than the reading is needed
    where the node populated them.
129. **The copies listed under the library's id.** The loop's copies (`snapshot`), the registry's folder's copies,
    anchors and objects (`bsync::look`), and a copy a command takes (`tcmds::found`, so `script_in_as`, `copy_at`, the
    take's copy of `buy` and `order match`) are listed by covenant id (`Node::under`, its pages, a budget of 5,000 a
    page), not by the P2SH address of each script: one request whatever the number of scripts, and no output another
    sends to a script's address is listed. A command's copy is listed with its script as a filter (each landing under
    the id a seek of the node's). What waits at the node is still asked by address (`getMempoolEntriesByAddresses`),
    and the notifications stay by address: the index notifies nothing (`UtxosChanged` of the watched objects and the
    funder, the DAA score).
130. **What a reader cannot read is ahead or older.** A copy listed whose transaction no chain block of its landing
    gives, landed within `AHEAD_DAA` (100) of the present, was accepted by the virtual block: ahead, owed, read in a round
    soon; the place stays where it stood so the next walk reaches it. Older, or an input of a transaction read whose
    transaction the node does not give: older than the node keeps (its retention, about a day and a half on
    testnet-10), or than the reader's first reading; taken as standing and said, what it made known from files only.
    So **no reading stops** (the gaps of the chain reading, a pruned cursor, a contradicting removed list, are gone), and
    a reader away a day reads its registry's day, not the chain's: `--catch-up` and the cursor's stored chain (303 MB in
    live run 55) are removed.
131. **A reorganization is found by the outputs.** The reader keeps what its folder did of each transaction it read
    (`follow::Act`, an hour after its landing: `ACTS_KEEP_DAA`), with what it spent. Where an output an act spent is
    listed again, or a transaction a walk reads spends one of them (a conflict), and the node no longer gives the act's
    transaction at its landing (`follow::gone_from`, one request an act so shown: lists of two moments, a watched
    address's and the copies', never undo what the node still gives), that transaction is no longer accepted: it is
    undone, and every act that spent what it wrote, the newest first, as before (files to `undone/`, those it spent back
    from `spent/` or found by the outpoint it spent, its lines out, the place given back), and read again where the new
    chain accepts it. The loop ends its round there and reads again in a round soon (the undo moved files it had
    listed). A transaction accepted again at another landing with the same outputs is not undone: the listing's new
    landing is written into the file of a watched object (the loop) and of the registry's (`classify`).
132. **The registry's folder reads no object older than its place from the index.** The listing shows every object
    under the registry's id, but the folder reads only what its walk passes. Reading each object it does not hold from
    its own transaction would read every user's object at a folder's first reading, and those older than the node keeps
    not at all; it was built (`9794543`) and taken out (`2ab0444`). A folder begun at the present knows what was written before it
    from files only, as before: `--begin-from DIR`, a file given, `registry read-tx` (decision 133), and its own sends'
    records (decision 120). An object of the folder that stands no more and whose spender no walk read is owed, then put
    in `gone/`, as before (live run 36, rule 1).
133. **`registry read-tx` asks the accepting block.** `--txid ID --daa DAA` (the DAA score of the chain block that
    accepted it: an output of it the node lists says it) or `--block HASH` (that block's hash, its landing the block's
    score); `--store CURSOR.json` and a block that only holds the transaction are gone with the chain store. The records
    of sends (`DIR/sending`, decision 120) stay: a reading rebuilds from the chain what the transaction shows, and a
    record keeps what it does not (decision 121's note applied to its reserve). They are resolved by the folder's
    reader (the loop's round, `registry sync` of a registry's folder, `registry read-tx --dir DIR`), a transaction the
    reader read found by its act (`Store::landings`) where none of its outputs is listed.
134. **The members' posts and disputes are read by their landings.** The posts' log of the chain (`posts-chain.json`,
    3,000 DAA of accepted ids read forward each round, begun by walking headers back) is removed. A member's posts are
    its coins listed at its address, each asked by its landing, and back along its coins by the landings its inputs
    show, `KEEP_DAA` back; a dispute by the copies of the dispute scripts, the same way; a statement a dispute spends by
    the landing the dispute's input shows (one waiting at the node: the statement's output listed at its address);
    a note's writings of a table and of a day table back along the table's spends. Each transaction is read once a
    process (`posts::tx_at`).
135. **The committee is followed under its id.** Each round where the newest output known does not stand at its
    address, or something is unread: one listing under the committee's id, and each transaction that wrote an output
    there and was not read before (kept in the record, `committee-ID16.json`) asked by its landing, the newest first,
    32 a round: a step of the committee gives its tables, and the committee it wrote is the newest where it stands; from a
    roll the steps before it are read back by the landings its committee input shows (live run 46's rolls jumped
    past). A roll the virtual block accepted is read the next round. The scan of the log's blocks is gone. A reader
    given nothing of the committee follows it the same way from the id a leg or a dispute names: the loop that reads
    the members' posts takes the tables of the roll that wrote the committee's newest output (before: it said to give
    an epoch table, the roll that wrote a `--committee FILE` never read).
136. **What the virtual chain is still read for.** A citation's witness (`price cite`, `ncmds::witness_of`) proves a
    transaction among everything its chain block accepted, so it still asks `getVirtualChainFromBlock` once, and the
    block. Nothing else reads it.
137. **A member's answers on a connection of their own, a fresh one where one fails.** On 17 December 2026 three of
    the four members of the market m-o3b (`member run --answer --post-days`, a node of v2.1.0) failed every answer
    round at the node's present: "Message too long: 17 to 20 MB > 16777216", a frame over the websocket's limit on
    the connection that also listened to the dispute scripts' addresses (most likely an answer of the posts' log of the
    chain, `getVirtualChainFromBlock`, of that size on a busy testnet: not verified). Nothing reopened it, and their day posts for DAA 651,636,000
    were never sent: no day note, and the option positions of that day could not close at it. Now: the answers' requests
    run on a connection that listens to nothing, and the dispute scripts' addresses are listened to on another
    (`ccmds::answer_turn`, `own_connection`); a websocket whose read or send failed is never read again
    (`TungWire::dead`: the rest of a frame over the limit would be read as the next frame), every later use failing at
    once with the first error; a round that failed on its connection, or whose connection does not answer after it,
    lets it go and runs once more at once on a fresh one; a listening connection that failed is let go, the rest of
    its wait slept, and opened again the next round; the signer's connection likewise (`signer_again`). Disputes not
    read leave the round's days to post (said; the round's error after them). And nothing the member reads is a reply
    of unbounded size any more: its posts and the disputes by the covenant index's pages (a budget of 5,000) and one
    transaction a request (decisions 128 and 134).
138. **A day's signature kept until its post is seen.** 2.8, 1 and 8.2, 2 said "keeps it until a day note of it
    stands"; the signer kept 200 grid times (about half an hour), and a round looked ten minutes back, so on 17
    December 2026 a member begun again after its failed rounds held no signature of the day and looked no further.
    Now, with `--post-days`, the signer keeps a signature whose time is a day of its market until the member's post of
    it is read in the chain (`day-post-D-MARKET8.seen` in `--dir`, written by the round that reads it), within the day
    table's thirty days (`DAY_TABLE_LIFE`); the marks leave after those. Each round asks, beside the days of the last
    ten minutes, every day whose signature it keeps and has not seen (`posts::kept_days`): posted where it was not;
    waited for where its post waits at the node; sent again, the same signature (two identical signatures are no
    proof), where its journal says it was sent and it is neither waiting nor in the chain `DAY_REPOST` (600 DAA) after.
    So a day missed by failed rounds or a stopped process is posted by the next round, of this process or the next,
    while the day table may still write its note. A signature let go before this change is not made again: a past time
    is never signed anew.

| What was so | Now | Where |
|---|---|---|
| The registry's folder followed the virtual chain from its cursor (every user's accepted ids, about 70 bytes each), its store growing (303 MB in live run 55) and its answers over the connection's 16 MiB; a folder half an hour behind asked `--catch-up` | One listing under the library's id and the registry's, and the registry's own transactions by their landings (decisions 128 to 130); `--catch-up` removed | `follow.rs` (rewritten), `bsync.rs` (`look`, `walk`, `sync_read`), `xcmds.rs` (the legacy reading the same way) |
| The loop read the same chain from `watch-cursor.json` each round, and the copies by fifty addresses a request | The copies under the library's id (decision 129), its place in `watch-place.json`, the walk by landings | `bwatch.rs` (`read_chain`, `snapshot`, `walk_with`) |
| A reorganization found by the removed chain blocks | By the outputs: an input of an act listed again, or spent by another (decision 131) | `follow.rs` (`Store::undo_reorganized`) |
| A lost object read by hand (`registry read-tx --block`, `--store`) | `read-tx` by `--daa` or `--block`, no store (decisions 132 and 133) | `bwatch.rs` (`read_tx_cmd`) |
| A copy found at its P2SH address, any output there listed | Under the library's id, its script given (decision 129) | `tcmds.rs` (`found`) |
| The members' posts, disputes and day notes from a log of the chain | By their landings (decision 134) | `posts.rs`, `ccmds.rs` (`day_notes_found`) |
| The committee followed by the log's blocks | Under its id (decision 135) | `cfollow.rs` |
| A member's answers on the connection that listens, never reopened; a websocket read again after a failed read | A connection of their own, a fresh one where one fails, a failed websocket never read again (decision 137) | `ccmds.rs` (`answer_turn`, `signer_again`), `node.rs` (`TungWire::dead`) |
| A day's signature let go with the 200 grid times kept, a missed day looked for ten minutes back | Kept until its post is seen, posted by the next round within the day table's life (decision 138) | `ccmds.rs` (the signer's folder), `posts.rs` (`kept_days`, `day_seen_mark`) |

**What a reader does not see, and what the loops do of it.** The index lists what stands, at the moment of each page
(a listing of several pages is not one moment: an output written while they are read is listed where its id and landing
come after the page read, else next time). An object written and spent between two readings stands at neither; it is
read all the same where it went through a copy of the library, which every operation does: the walk passes the
transaction that wrote it and the one that spent it, and the loop follows what a spender read this round made to its
own spender in the same round (live run W3). So a counterparty's statement on a watched position, and its dispute and
answer, are read even where all landed between two rounds: the position stands no more (its address's notification
wakes the round), the walk reads the copies of the statement's and the dispute's scripts first (review IR3-5) and newest
first by landing (review T36-1), and a dispute's deadline is counted from the landings read. What a reader cannot read
is said: ahead (read in a round soon, the loop's round unfinished) or older than the node keeps. What is older than a
folder's place is known from files (decision 132). The loop's own sends are resolved from their records first
(decision 120).

**Removed**: the chain store (`follow::Store`'s blocks, `Window`, `Budget`, `read`, `Read`, `Stop`, `gap_said`,
`too_large`, the stored chain's map), `node::IdStep`, `Cursor`, `chain_ids_at`, `sink_blue`, `bwatch::fetch_accepted`,
`posts::ChainLog`, `Bodies`, `body`, `body_at`, `back_to`, `accepted_after`, `tx_since`, `block_txs`, `cfollow::scan`,
`xcmds::read_on`, `standing_at`, `BEHIND_MAX`, `budget_of`, `SYNC_SHORT`; the flag `--catch-up` (`registry sync`,
`executor run --sync-dir`, `legacy exec-run`), and `--store` of `registry read-tx`; the files `cursor.json`,
`watch-cursor.json` and `posts-chain.json` (a folder's place is now `place.json`, a loop's `watch-place.json`; a cursor
of before is no place, and its reading begins at the present).

**Tests**: the CLI's suite 426 (119 of the library's own), all passed: the tests' nodes answer the two calls
(`node::fake`); the reorganizations of the Indexer and the loop read by the outputs (`indexer_cli`, `listen_cli`); the
members' committee followed under its id (`auditIR13_posts_cli`); a reply over the connection's limit and a day missed
(`posts_cli`, decisions 137 and 138). `bilateral5_cli`'s shell of two statements passes alone and failed under the
machine's load of two suites at once (its feed's readings are written at the test's start).

**Not verified** (until a node of v2.3.0 with `--utxoindex --covenant-index` runs it): every answer's shape as the node
writes it (read from the sources' serde and their own tests, not from a node); the refusals' words (any refusal of
`getTransactionsByAcceptingBlock` but a transitional state is taken for "not given there"); how far back the node gives
transactions on testnet-10 (its retention root); how the budget of 5,000 serves a library of some 300 copies with a
script given (each landing under the id one seek); the time of a reading against the chain reading it replaces; a
reorganization on the node.

## As built, the library compiled for size (17 December 2026)

Built from `1445c40` (rusty-kaspa v2.3.0) by one builder of the tool; nothing run on a node. The library's scripts and
the transactions that run them made smaller; the tables, what was tried and what is next are in `docs/SIZE-V23.md`.
**A new library**: every script of the library of the live forms (86 names, the same as before, at 9 KAS a copy) and
the object's script `KpfObject` compiled anew, so every address changes; the committee's scripts and every pinned
artifact of the legacy families are as they were (but `KpfResAnswerPrice` of the 171-byte family, which holds
`KpfPriceCite`'s address). Decided:

139. **The engine of v2.3.0 is v2.1.0's for KPF's opcodes.** `crypto/txscript/src` of rusty-kaspa v2.1.0 (`01b532e`)
    and v2.3.0 (`2607c46`), file by file: a stack item caches its truthiness (`OP_CAT` drops the cache; the rule of a
    true item is the same), `OP_TXINPUTSPKSUBSTR` and `OP_TXOUTPUTSPKSUBSTR` read the parts of a script public key in
    place of its bytes (a test there holds them equal for every range), `OP_ZKPRECOMPILE` is deprecated (no KPF script
    uses it), errors carry their own type; the covenant opcodes (`OP_INPUTCOVENANTID`, `OP_COVINPUTCOUNT`,
    `OP_COVINPUTIDX`, `OP_COVOUTPUTCOUNT`, `OP_COVOUTPUTIDX`, `OP_OUTPUTCOVENANTID`), the meter (a pushed byte a script
    unit; a move between the stacks and `ROLL` push nothing) and `consensus/core/src/mass` (the compute mass: the
    bytes, ten a byte of the outputs' scripts, 100 a compute budget unit) are unchanged.
140. **The library is compiled for size.** The SilverScript fork has `CompileOptions::optimize_size`, off by default
    (vendor/silverscript/UPSTREAM.md, change 5); `kpf-artifacts` compiles the library's scripts and `KpfObject` with it
    (`LIBRARY_OPTIONS`), and the committee's, `KpfPriceNote`, `KpfFeePool` and the legacy families' with the default,
    so their bytes and the lengths other scripts are written for (`NOTE_PRE`, `NOTE_SUF`, `NOTE_MID_LEN`,
    `DAY_SUF_LEN`) stay. Each rewrite leaves the same stacks and fails on the same inputs; the compiler's tests run
    contracts compiled both ways in the engine on random inputs. The library is 27.2 % smaller (371,646 bytes to
    270,483 with the object), a match behind a written option 19.5 % (15,157 bytes to 12,195, its compute mass 18,997 to 15,835).
141. **An index a script reads an input by is the engine's to hold.** `OP_INPUTCOVENANTID`, `OP_TXINPUTSCRIPTSIGLEN`,
    `OP_TXINPUTSCRIPTSIGSUBSTR`, `OP_TXINPUTDAASCORE` and `tx.inputs[i]` fail on an index below zero or past the
    inputs, which fails the transaction as a `require` does. So `KpfObject` holds no range of `l` (it reads its id at
    once) and no `slotOf` a range of `j` (it reads its signature script at once); each still holds the index to be
    another input than its own. `k` of `KpfObject` stays held to 0, 1 or 2 (a place 3 would read the age's push), and
    the places of `who` stay of eight bytes (docs/spec/forms.md, "Indices the engine refuses").
142. **`OP_COVINPUTIDX` finds the take and the order.** A match behind a reserve (`KpfOrderMatchBehind.match`,
    `KpfOrderMatchBehindOption.write`) is told its take as a place among the inputs of the library's id (`ta`, `tb`:
    1, and 2 where both sides are behind, after the match's own copy), and a take (`KpfResTakeLeg`,
    `KpfResTakeOption`) its side's order as a place among the inputs of the reserve's id (`jo`: 0 the long's, 1 the
    short's, as before since the orders are inputs 0 and 1). The engine's own reading makes the input one of that id,
    so neither holds its range or its id; the take still holds its order to be another input than the reserve, and
    the match the reserve the take names to be of the orders' id and neither order.
143. **What is on chain for readers stays in this branch.** The live forms' deposits, matches, applies and answers
    carry no payload; a statement carries the position's legs (155 to 182 bytes), which the committee's members read
    to find the market of a disputed price (the statement shows the legs' root alone); an option's order carries its
    series (240 bytes), which the registry's and the Indexer's readers take (decisions 49 to 51 and 115). An order
    naming a reserve shows its series whole in `tpl` already: once the readers (`bsync.rs`, on the covenant index since
    decisions 128 to 138) read it there, its payload goes, and an order in the position may show its terms whole in
    place of their hash and the payload (231 bytes in place of 273).
144. **Not done** (docs/SIZE-V23.md, "Tried and rejected"): places of one byte, `who` replaced by the covenant, the
    entries' size checks of their arguments, the committee's scripts compiled for size. **The largest cut left** is
    one script an entry: a match carries its script's `end` and `release` too.
145. **The pins are the new library's.** The tests that pin a script's bytes, its deepest stack, a transaction's bytes
    or a fee at the relay floor pin the new values (each test's comment keeps the history); a padded liquidation's
    point 0 answer of a library written before (review IR26-5) fits the standard masses at 176 rows of the seed now,
    so the two tests of it (`auditIR26_dead.rs`, the loop's in `bwatch.rs`) pad 184 rows, where it does not and the
    loop disputes a row. `size_v23_cli.rs` holds the typical transactions at or below
    `docs/SIZE-V23.md`'s sizes, and `size_v23_indices.rs` the indices of decisions 141 and 142 refused at the engine.

| Finding | What was so | Now | Where |
|---|---|---|---|
| Code the compiler emitted for an `if` that assigns | The assigned variable sunk back under every binding above its old slot (three bytes a binding) | The two paths meet in the cheaper layout (decision 140) | `vendor/silverscript/.../compile/statement.rs` |
| A helper of one `return` | Its arguments copied and kept to the entry's end, its result held in a temporary | Inlined as an expression | `.../inline_functions.rs` |
| A binding's last read | A copy (`PICK`), the binding dropped at the end | A move (`ROLL`) | `.../compile/expression.rs`, `statement.rs` |
| Ranges of an index in every script | `require(j >= 0)`, `require(j < tx.inputs.length)` | The engine's (decision 141) | the 86 `slotOf`, `KpfObject` |
| The take's input and the order's | Told and held to their range and id | Found by `OpCovInputIdx` (decision 142) | `KpfOrderMatchBehind*`, `KpfResTake*`, `either_build.rs`, `option_build.rs` |

**Tests**: `silverscript-lang` (the peephole's, the constants', the reorderings' and the sweep's; `size_tests.rs`:
contracts compiled both ways accepting the same on random inputs, an argument evaluated where the body does not read
it), `size_v23_indices.rs` (new: a take's place naming the match's own copy, past the library's inputs or below zero,
an order's place naming the other order, the reserve, past the id's inputs or below zero, an object named by an input
past the inputs, below zero or itself, a place of `who` past the inputs: each refused at the script that reads it),
`size_v23_cli.rs` (new: the typical transactions built, verified and held to their sizes).

**Totals** (debug builds): `cargo test --workspace --no-fail-fast`, then `cargo test -p kpf-cli --no-fail-fast` again
on the merge of main (the covenant index's readers): 1,746 passed and none failed (`kpf-cli` 427, `kpf-protocol` 1,033,
`kpf-tests` 159, `silverscript-*` 125, `kpf-artifacts` 2, the pinned artifacts matching a fresh compile);
`tools/check-words.py` 0 on the changed documents; `tools/check-sil-comments.py` 0 errors.

**Not verified**: anything on a node.

**For the node** (run by the founder's operator): this is a new library. `library create --form bilateral` writes
it (the 86 scripts at 9 KAS a copy, as before); a reserve, an order and a position of the library before stay there
and are worked with the tool built before this commit. The committee and its markets are the same files.
