# Design: options on the live forms (12 December 2026)

Status: a design on paper by one protocol designer, from `main` at `1e9f0a8`. Nothing compiled, run or sent to a node;
no script or source changed. `docs/PRINCIPLES.md` holds over this page. It is the paper of `docs/GOAL.md`'s fifth item
of work ("5. Options") on the forms as they stand after token legs (`docs/DESIGN-TOKEN-LIVE.md`: T1 and T2 built, T2
run on testnet-10 in live run 40): positions of 183 bytes with both margins in them, and of 249 bytes with a side behind
its own reserve. Where it differs from `docs/DESIGN-PORTS-LIVE.md` section 1 (options O1 and O2, 8 December 2026), this
page holds; section 1.2 says what changed and why. The founder's rule stands: the whole of it is read once before any
of it is built.

Marks on numbers: **(c)** computed here with Python from the reference terms of `docs/ECONOMICS-AS-BUILT.md`
(maintenance 500 bp, tolerance g 50 bp, liquidation fee 50 bp, bond rate 1,000 bp, grid and max delay 100 DAA, dispute
period 600 DAA, `P_PRICE` 1,800 DAA; ten DAA a second); **(m)** measured or read, with where; **(e)** estimated;
**(a)** assumed. Bytes are given twice: my reading, and the copied part plus four times the new part
(`docs/DESIGN-MARK-LIVE.md` 3.9's rule). Plan on the second. The sizes of built scripts are the manifests'
(`contracts/artifacts/*/manifest.json`, m).

Words: **the holder**, the side that holds an option and paid its premium; **the writer**, the side that wrote it; **a
series**, a market, a call or a put, a strike **K** and a day **D**; **x** its premium a unit, **n** its units; **the
day**, the grid time D, a multiple of the day grid (2.2); **the day note**, the committee's price of a market at a day,
kept as an object (2.8); **R**, a side's risk number (2.6); **L** and **U**, a row's price moved down and up by the rate
a test uses; **the line**, how a held option is counted (2.6). **P183-O**, the example throughout (PORTS-LIVE 1.3's): A
holds a call of 10 units at K 10 and x 0.5; A brings 5 KAS of premium and 0.2 more, B brings 10 and holds 15 after the
match.

## 0. The answer first

1. **The product: European options, settled in KAS at the committee's price of their day.** Calls and puts on a market
   the committee prices; one price a series, at one grid time; no exercise before the day by anybody; the payoff moves
   between the two margins as a futures leg's gain does. An American exercise would ask a price at a time the holder
   picks: a free option on the path (2.1).
2. **The leg is the 138 bytes `docs/DESIGN-LAYOUT-W3.md` 6.1 reserved**: a futures leg's 111 with the direction `code +
   8 K` and the entry K at the match, then D, x and the holder's line. A series is a book of its own (the market's 201
   bytes of terms and `code`, K, D: 228 bytes); its orders are the one order form, unchanged. A new match moves the
   premium from the holder's order into the writer's margin at once (2.2 to 2.4).
3. **One position, one risk number, netted.** A side is asked R: for each market, the worse of its two losses at L and
   at U, each leg counted exactly (futures, options it wrote) or along a line below its payoff that the holder fixes in
   the leg (options it holds: worthless or exercised), the markets summed. For futures alone R is the built maintenance
   to the sompi. With options the sum is concave in the price, so its worst point over the move is one of the two ends,
   and R is never below what that move can take (200,000 random groups: never below, equal in 97,138; c). A covered call
   is asked 5 KAS where the built gross rule asks 10, and 0.75 where it asks 11.5 at a price of 11.5 (2.6, 3.4).
4. **The day's price is a note that stays.** Members post their kept signature of every day-grid time of the markets
   they serve, unasked; anyone writes the day note from the posts while the epoch table stands (about ten minutes); an
   ended option's price is answered from that note at any time after. Where none is written, no ended price of that day
   can be answered: the close by both, and later the general fallback of a committee's silence (2.8, question 7).
5. **The 183 form first (O1): seven new scripts, no built script changes** (26,200 bytes by my reading, 44,163 at four
   times; e). A mark in the fixed part (tag 38) keeps every built script that opens a position off an option position;
   the four that take one unopened (an addition, a close by both, a hand-over, taking an offered side) are wanted.
   **O2, merges: one script** (3,100; 4,723): an option position joined to futures positions of the same two
   participants, which is where the netting pays (3).
6. **The 249 form (O3)**: the holder behind its reserve first (four scripts; the reserve is not spent and owes nothing:
   the premium comes from the holder's order, the payoff goes into the reserve); then the writer behind (three more: a
   written call counted as a short row entered at K for the owner's withdrawal and at K + x for the floor and the gate,
   a written put as a long row at K; the holder in the position marking its gain out of the writer's reserve near the
   floor). Both behind: not now (4).
7. **Corrections to PORTS-LIVE's O1, from the code as it stands**: the built end refuses to read a 138-byte leg in a
   liquidation, so a writer's whole liquidation could be held off by disputes for good; parts and steps divide by side
   A's notional, which is nothing where A holds an option alone; the exit ticket reads legs of 111 or 129 bytes only; no
   script can refuse a match that lands after the day; the day's price can be proved only within about ten minutes of
   it unless a note that stays is written (1.2).
8. **Safety in numbers** (c): P183-O's writer is below its line from 10.9005 and liquidated from 11.0048; at 9 it is
   asked nothing where the gross rule asks 4.05; at 11.1 the least step that restores it is four of its ten units. A lie
   at the day by either side stakes 3 KAS against the writer's 15 (break-even 0.833, as a futures position of 10 and
   10), because the match writes the writer's margin as the counter margin the holder keeps and the bond reads the
   greater ask (6, S1).
9. **The order** (10): O0 now, with no script (the series file, the model of R, the members' day posts, a log of
   realized volatility); O1 after this page is read, then a testnet run; O2; O3a; O3b once the taker values options;
   both behind and a token leg beside an option leg later. Thirteen questions for the founder, each with a
   recommendation (11).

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
| The layout reserved | a leg of 138 bytes; a reserve's row keyed by `push(market) + i9(D) + i9(code) + i9(K)` (nothing in a futures row, held by every take and payer); the ledger's 53..61 for premiums | LAYOUT-W3 6.1; `KpfResTakeLeg.sil` 233-245 |
| A day's price that stays | `KpfPriceWriteExpiry` (761 bytes) writes it beside the epoch table's attest, tag 22, no owner. It left the live library with the 171 family and has no band | `contracts/KpfPriceWriteExpiry.sil` 1-42; PRINCIPLES' gaps |
| Orders | `KpfOrderPlace` hashes any template; a side behind shows it whole | `KpfOrderPlace.sil` 151-162 |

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
   from an object written in time.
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
  + i9(K) + i9(D)`: 228 bytes. `code` 3 a call, 5 a put; K above nothing, below the market's limit; D on the day grid.
- **The day grid**: 864,000 DAA (a day at ten a second), a library number. A day on the grid lets members post every
  such time of the markets they serve without a list of days (2.8); an hour's grid would ask 24 times their posts.
- **One book a series.** Its orders are the one order form, placed by `KpfOrderPlace` unchanged (it hashes any
  template); the template is the series' hash. No futures match can be shown 201 bytes that hash to a series, so none
  takes its orders; `KpfOrderCancel` serves them as built. Direction 1 buys (the holder), 2 sells (the writer); 11 and
  12 carry the mark of a merge across markets, as for futures. `price` is the premium a unit. `fee` is 0 (2.5).
- **The tool** writes a series' 228 bytes in its order's payload (`kpf series 1`), which no script reads, so that the
  Indexer and `book --series` read a series without its file.
- **An order's expiry.** The tool refuses a series' order with no expiry, or with one later than D less a statement's
  life, and its owner's loop cancels it at its expiry (anyone refunds it from then). No script refuses a match landing
  after the day (1.2, 5): a stale order matched late is its owner's loss, no more than the order (S4).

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
| 129..138 | the holder's line: 0 worthless (the match writes it), 1 exercised (2.6). Changed only by the holder's own withdrawal |

With the entry at K, what the leg gained at a price is what it is worth exercised there (at K it is worth nothing), so
the match reads no price and no entry is a free number (N43). The chain of legs is `blake2b(prev + leg)` as for every
leg. A row's second chain carries the tail (111..138) as it is, the line excepted (2.7).

### 2.4 The match and the premium

`KpfOrderMatchOption` matches two orders of one series, as `KpfOrderMatch` matches two of a market, and writes a
position of 183 bytes with one option leg:

1. **Side A is the holder** (the buying order's owner, as A is the long order's owner on every book); side B the writer.
   The leg's code is 3 or 5.
2. **The price is the resting order's limit**, between the two limits, as built. **The premium** P = x n at the scale
   (`quoteAt`, rounded down) moves at the match from A's order into B's margin, whole. A's margin is its share less P,
   not below nothing.
3. **The writer's margin** is at least the counter margin A's order asks, in basis points of the series' notional:
   (K + x) n for a call, K n for a put (0 asks the maintenance). The match reads no price; K + x is at least the price
   wherever x is at least the call's worth exercised.
4. **The asks.** A's ask (120..129, what B keeps in a withdrawal) is that counter margin. **B's ask (129..138, what A
   keeps) is B's margin after the premium** (PORTS-LIVE's rule 4): every statement on the position then stakes twice it
   at the bond rate, as a futures statement of that size does, with no coin of the holder locked (S1).
5. **D** is on the day grid and after both orders' landings: an order placed after its day is refused. Both orders' fee
   is 0. The limit is 10^14 or below, K below it, and a put's x at most K.
6. **The position**: the leg (entry K, D, x, line 0), the fixed part with the option mark (2.5), the count `1 + 1000 m`
   (m where both orders carry the mark), the births as built.

### 2.5 The position: its mark, and what sits beside an option leg

- **The mark.** An option position's fixed part is `blake2b(push8(38) + terms(90) + push(root))`, as a token position's
  is `push8(35)` first (`docs/DESIGN-TOKEN-LIVE.md`, "As built, T1", decision 1): byte 90 of what it hashes is the
  terms' last push, never `0x20`, so no script that rebuilds an unmarked fixed part opens it. 36 and 37 are the vault
  note's and the vault's; 39 is the day note's (2.8).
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

For a side s and each market M of the position, with a the price of M's rows and r the rate of the test (the
maintenance less the tolerance for a liquidation; more for a close's line, a withdrawal's floor and a step's restore,
as built), L = a (1 - r) and U = a (1 + r):

1. **What each unended leg of M gains s from a to P**, P being L or U:
   - a futures leg: its notional at a times r, gained one way and lost the other by its direction (a loss rounded up,
     as the built line counts it);
   - an option s wrote: minus what it is worth exercised at P less at a, exactly;
   - an option s holds, along its line: the worthless line adds nothing; the exercised line adds as a futures leg of
     its units would, long for a call and short for a put.
   An ended option (t0 at or after D) adds nothing: its payoff is fixed at D's price and is in the gain.
2. **R_s(M)** is the greater of nothing, the loss at L and the loss at U (a loss is minus the sum of 1).
3. **The line's part**: for each unended option s holds, what it is worth exercised at a less its line's worth at a:
   its whole worth exercised on the worthless line (the built "kept whole"); how far it is out of the money on the
   exercised line. Less what the pot cannot pay s and not below nothing, as built.
4. **R_s** is the sum of R_s(M) over the markets and of the lines' parts. A side stands where its due (its margin and
   its whole gain at the rows' prices) is at least R_s at the rate of its test.
5. **Near the day** (N68): within T of D (a statement's life: the max delay, the dispute period and the longer of the
   period and `P_PRICE`, 2,500 DAA at the tool's terms), a held option counts on the worthless line whatever its leg
   says, so that no hedge that ends by the clock is credited while a statement on it can still be pending.
6. **Legs of one market say one price.** The rows of a market's legs carry one price, else point 0 is WRONG (the end's
   answer or the withdrawal's; every pair compared, as `KpfBiAnswerCloseLegsBehind` compares markets); an ended option's
   row says D's price (2.8). Legs of one market that are not next to each other are counted as separate groups: more is
   asked, never less.

**Why it is safe.** A futures leg is a line. A written option, seen by its writer, is concave. A held option along a
fixed line is a line at or below its payoff at every price. So what s is credited with is concave in the price and lies
at or below what it holds, and its least over [L, U] is at L or U: R_s is never below what a move of r can take from s.
The line is fixed in the leg and set by the holder's own statement, so no liquidator chooses it (N80), and R is
continuous in the price, with no cliff at the strike (N69). Each market is taken to move its own worst way, as the
built rule sums notionals.

**For futures alone it is the built rule**: a futures leg loses r times its notional one way and gains it the other, so
R is r times the notional, to the sompi, since each leg's loss is rounded as the built line rounds it. L and U are
rounded outward (L down, U up) for the options' worth.

**What it asks** (c; r 5 %, ten units; the gross column is the built notional and "kept whole"):

| Position | Side | Price | Gross | R, worthless line | R, exercised line |
|---|---|---|---|---|---|
| P183-O: a call written at 10 | B, the writer | 9; 9.6; 10; 11 | 4.50; 4.80; 5.00; 5.50 | 0; 0.80; 5.00; 5.50 | |
| A long 10 at 10, and A wrote a call at 11 | A | 10; 11.5 | 10.00; 11.50 | 5.00; 0.75 | |
| the same | B, short and holding the call | 10; 11.5 | 5.00; 10.75 | 5.00; 10.75 | 10.00; 0 |
| A long 10 at 10, and A holds a put at 9.5 | A | 9; 10; 11 | 9.50; 5.00; 5.50 | 9.50; 5.00; 5.50 | 0; 5.00; 15.00 |

The holder's loop sets the line that asks less by a withdrawal of its own (a protective put: exercised below its strike,
worthless well above it).

**The model** (c): 200,000 random groups of one to six legs (futures, options written and held on either line, strikes
from half to one and a half times the price): R was never below the worst loss over [L, U] found on 401 prices and the
strikes, and equal to it in 97,138. The engine's test repeats it (9).

### 2.7 Statements on an option position

| Kind | Before D | At or after D |
|---|---|---|
| 2, a withdrawal (every leg entered again at its row's price, the gain moved between the margins) | yes; the holder's line changes only in the holder's own | yes; ended options leave by it (the chain passes them by, their payoff in the gain, the count less them) |
| 2, a part that cuts an option leg | WRONG at its row: an exercise before the day | yes, at D's price |
| 2, a part that cuts a futures leg | yes; the side tested as it stays (R of what stays: N65) | yes |
| 3, a step (the other side's key; the side below its line) | yes: the least u that restores, by R after the cut; options cut close at their worth exercised, and the holder loses their time value (told at the match) | futures legs only |
| 3, a whole liquidation | only where no leg's deepest step restores (the built whole's refusal, by R) | the same |
| 4, a close | WRONG at the row of every unended option: an exercise before the day | yes: each ended option at D's price, every other leg at t0 |
| a close by both (`KpfBiCloseBoth`) | yes: an early close at any split both sign (an option sold back, N61) | yes |
| a side sold (`KpfOfferTakeBilateral`, `KpfBiHandOver`; `position exit --at`) | yes: how a side leaves before its day | yes |

- **The day's rule is a row's**, as PORTS-LIVE chose: the option row's answer is shown the kind and t0, and a close or a
  part before D is a wrong row, which the other side's loop disputes. The state script is shown no leg (`form`, the
  terms and the root); showing every leg to every statement costs more than the row's rule (PORTS-LIVE question 5:
  about 9,600 bytes more at four times).
- **Who closes at the day**: either side's own close, its loop's job at the first grid time at or after D; or anyone
  through the side's ticket whose time is D (`after = D`; `docs/DESIGN-EXIT-ONE.md` 2.1, 2.3), paid the ticket's fee
  out of the side's own share. The ticket's `h` binds the leg's day beside what it binds of any leg. A level on an
  option leg is refused, since it would fire before the day; levels on a futures leg of a merged position fire parts.
- **After the day** an option leg asks no maintenance and keeps nothing whole: its payoff is final and in the gain. A
  position whose legs have all ended takes no part (its notional is nothing): it is closed whole.
- **A side's exit before the day** is its sale (`position exit --at`) or a close both sign; `position exit --now` is
  refused before the day, and says so.

### 2.8 The day's price

1. **Members post at the day, unasked.** At every day-grid time of every market it serves, a member's loop posts its
   kept signature of that time on chain (`kpf-post-1`, `docs/RESEARCH-COMMITTEE-ONCHAIN.md` 2.1), as it posts on a
   dispute, and keeps it until a day note of that time stands or its epoch table retires.
2. **The day note** (`KpfPriceWriteDay`, anyone): written beside the epoch table's attest for that market and time, as
   `KpfPriceWriteExpiry` was, with the band as `KpfPriceWrite` writes it:
   `blake2b(push8(39) + push(committee) + push(market) + push8(D) + push8(p) + push8(spread) + push8(lo) + push8(hi))`,
   under the library's id in the fee pool's form, holding 1 KAS (as the vault note holds, for its storage mass:
   TOKEN-LIVE S6), with no owner. `copy` writes another of the same state, so that two answers in one block each read
   one.
3. **Its window**: while an epoch table whose window holds D stands: an epoch after D's at the least, two with the roll
   one epoch back (`docs/RESEARCH-COMMITTEE-ONCHAIN.md` 3 and 10). After it nothing of D can be proved anew, and the day
   note is the proof that stays.
4. **Who writes it**: any loop that holds an option of that market and day, and any member's, whichever first sees the
   quorum's posts. Two notes of one day may stand; no price is RIGHT by one and WRONG by the other (the band's rule,
   `docs/spec/forms.md`, "A price point and its note").
5. **The answer of an ended price** (point 2i of an option row stated at or after D) is by the day note, shown and
   written again in the answer's transaction: a stater of either side's key held to the spread in its favour (by the
   code) and to g against it, a stranger to the spread both ways, as built. An unended option's price (a liquidation
   before the day) is answered by a citation of the statement's own time, as any price.
6. **Where no day note was written** (the members holding the quorum silent at the day, or nobody writing it in its
   window), no ended price of that day can be answered: a loser disputes every close, and each lapses with both bonds
   back. The ways out are a close both sign, the sale of a side, and the general fallback of a committee's silence once
   built ("no price since S", `docs/DESIGN-COMMITTEE-LIMITS.md` 3a), which would end the option at its entry: worthless,
   each side its margin as it stands (question 7). **A fallback day** (the next day's price where none of D was
   written) was weighed and refused: no script can show that a day note of D does not exist, so a stater could state
   the later price while D's stands, and two answers would race.

## 3. The 183 form (steps O1 and O2)

### 3.1 Scripts (O1)

| Script (new) | From (bytes, m) | What it adds | Mine | Four times |
|---|---|---|---|---|
| `KpfOrderMatchOption` | `KpfOrderMatch` 3,022 | the series' 228 bytes; A the holder; the premium into B's margin; B's margin at least A's counter margin of (K + x) n or K n; A's ask that, B's ask B's margin; D on the grid, after both orders' landings; no fee; the limit, K and x bounded; the 138-byte leg; the mark | 3,650 | 5,530 |
| `KpfBiStateOption` | `KpfBiState` 3,858 | the mark; N the greater of the two notionals (parts, steps); a ticket naming a leg of 111 or 138 bytes, its `h` with the day; the bond twice the greater of the two asks (S1) | 4,200 | 5,226 |
| `KpfBiAnswerRowOption` | `KpfStmtAnswerRow` 2,871 | a 138-byte leg; the option arithmetic without the 171 rule of the holder's side alone; the day's rules; an ended row (no notional, nothing kept whole); the tail in the second chain, the line changed only in the holder's own withdrawal (the moving part shown) | 3,400 | 4,987 |
| `KpfBiAnswerPriceOption` | `KpfBiAnswerPrice` 1,764 | the mark; legs of 111 or 138 bytes; the favour by the code; an ended row by the day note; a moving part of 183 or 249 bytes (O3) | 2,500 | 4,708 |
| `KpfBiAnswerCloseOption` | `KpfBiAnswerClose` 4,077 | the mark; the legs shown for every kind; one price a market; R of both sides at both rates; ended options; no credit near the day; the whole's refusal by each leg's deepest step under R; the fee on the greater gross notional | 5,700 | 10,569 |
| `KpfBiAnswerWithdrawOption` | `KpfBiAnswerWithdraw` 3,858 | the mark; the legs shown; the floor and the other side's line by R; a part of an option leg only from D; a step's least u by R after the cut; ended options dropped | 5,500 | 10,426 |
| `KpfPriceWriteDay` | `KpfPriceWriteExpiry` 761 | the band; the day grid; tag 39; 1 KAS; `copy` | 1,250 | 2,717 |
| **O1** | | seven new; no built script changes | **26,200** | **44,163** |

**Stacks** (e): the two ends are the deepest. The built ones stand at 121 and 122 of 244 (LAYOUT-W3 8); R adds a loop of
six legs with eight running sums, and the whole's refusal a second. Past the project's budget of 230, R moves to a
companion spent beside the end, which the end is shown and holds (review IR11-4's shape, as `KpfResSettleBilateral`
beside `KpfBiApplyWithdrawBehind`): about 2,000 bytes more in the library, the same bytes in a disputed end.

### 3.2 Which built scripts take an option position

- **Refuse it** (they rebuild an unmarked fixed part, or open legs of 111 or 129 bytes alone): `KpfBiState`,
  `KpfBiAnswerClose`, `KpfBiAnswerWithdraw`, the price answers, the merges and nets, every script of the 249 form, the
  token family.
- **Cannot open its option row**: `KpfStmtAnswerRow` (typed 111) and `KpfBiAnswerRowHoldingFee` (129: why the leg is not
  129 bytes, LAYOUT-W3 6.1).
- **Answer its futures rows**: `KpfStmtAnswerRow`, which rebuilds no fixed part. Wanted: a futures row has one answer
  whatever position it is in, and one price a market is held by the end, not by the row, so no row has two verdicts.
- **Take it, the fixed part unopened**: `KpfBiDeposit` (an addition), `KpfBiCloseBoth` (both sign),
  `KpfBiHandOver` and `KpfOfferTakeBilateral` (a side sold with its option), as they take a token position
  (TOKEN-LIVE 2.5). Wanted. `KpfOfferPlaceBilateral` (an offer, a ticket) is to be read at the build: it should take
  one, as it is shown the fixed part's hash; where it does not, the option state script's ticket waits for a twin.
- **Take it by its hash**: `KpfStmtDisputePoint`, `KpfStmtApply`, `KpfStmtVoid` (shown a marked fixed part, as for a
  token statement).

### 3.3 P183-O (c)

At the day (A brought 5.2, B 10; B's margin 15 after the premium):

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
their worth exercised, 1.1 each; A, the stater, is paid its margin on them, 4.48, with the fee. **A gap**: at a day's
price of 12, A is paid B's 15, not 20, as a gap on every position of the 183 form.

### 3.4 Merges (O2)

`KpfBiMergeOption`, from `KpfBiMerge` (2,559 bytes, m): legs of 111 or 138 bytes and no fee leg; the mark written; the
counts and asks summed; the built merge's rules of signatures, parity and cooldowns; across markets only where both
positions carry the mark (the founder's decision 2 of 3 December 2026). **3,100 bytes by my reading, 4,723 at four
times.** No net is needed: R sets a market's legs against each other without setting them off.

A merge never puts a side below its line where it stood in both positions: R of the sum is at most the sum of the R's
(the greater of two sums is at most the sum of the greater of each), and the margins add. The table of 2.6 is what it
gives: a covered call asked half, a protective put asked nothing below its strike.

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
  applies.
- **The end** (`KpfBiAnswerCloseOptionBehind`): the writer in the position is measured by R with its whole gain (RE-2),
  liquidated by the holder's key, closes by its own from the day; the holder behind is never liquidated and closes from
  the day. Its note brings what the writer pays (the payoff, a liquidation's fee) into the holder's reserve as coins: a
  note of no legs, root 32 zero bytes, applied as built. It asks nothing: a held option entered at its strike and never
  marked behind gains nothing below zero.
- **Withdrawals and steps** (`KpfBiAnswerWithdrawOptionBehind`): the writer's, by R, as on the 183 form. No mark of the
  holder behind: its gain is held by the writer's margin in the position, as on the 183 form.
- **The statement** (`KpfBiStateOptionBehind`): the mark on 249 bytes, one to four legs; N the greater notional; the
  holder's note of no legs.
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
  for a holding fee). The leg enters again at the mark's price, the row's entries and F with it. What the holder banks
  stays kept whole by its line, so it leaves the position no sooner than the day.
- **A call of the writer's reserve**: anyone closes the option at its worth exercised before its day, the reserve shown
  (N48: its worth beyond that is lost to the holder, which has paid the premium; told at the match). The option row's
  answer takes a close before D by a key of neither side, which only a called reserve's close admits.
- **The exposure rule.** The writer's order stands a minute in the clear before its take, open to anyone first, as
  built. An order that writes far below an option's value moves the reserve's capital to whoever takes it; for a future
  the market's price shows that, for an option only a value does. So O3b waits for a taker that values options: the
  tool's `buy` and the loop's taker reading a realized volatility from the market's own price log (O0), and taking a
  writer's order behind a reserve that is below its value by more than a margin. A held option needs none of this (O3a).

### 4.4 Scripts (O3)

| Script (new) | From (bytes, m) | Step | What it adds | Mine | Four times |
|---|---|---|---|---|---|
| `KpfOrderMatchBehindOption` | `KpfOrderMatchBehind` 4,594 | O3a | O1's match on 249 bytes; the holder behind paying from its order, no take; the writer behind through `KpfResTakeOption` | 5,300 | 7,418 |
| `KpfBiStateOptionBehind` | `KpfBiStateLegsBehind` 4,577 | O3a | the mark on 249 bytes; N the greater notional; the holder's note of no legs; a called writer's reserve closed by anyone before the day | 5,000 | 6,269 |
| `KpfBiAnswerCloseOptionBehind` | `KpfBiAnswerCloseLegsBehind` 5,204 | O3a | R of the side in the position with its whole gain; the note's coins and ask; ended options | 6,900 | 11,988 |
| `KpfBiAnswerWithdrawOptionBehind` | `KpfBiAnswerWithdrawBehind` 4,322 | O3a | the writer in the position by R; the holder's mark in the position (O3b) | 5,900 | 10,634 |
| `KpfResTakeOption` | `KpfResTakeLeg` 3,771 | O3b | the series' row; the floor and the gate by the code; the premium in | 4,400 | 6,287 |
| `KpfBiApplyWithdrawOptionBehind` | `KpfBiApplyWithdrawBehind` 6,678 | O3b | the holder's mark applied out of the writer's reserve | 7,300 | 9,166 |
| `KpfResApplyLeftOption` | `KpfResApplyLeftBilateral` 4,760 | O3b | a written option leaving its reserve | 5,300 | 6,920 |
| **O3** | | | seven new; O1's row and price answers and the day note serve both forms; `KpfResWithdrawBilateral` unchanged | **40,100** | **58,682** |

## 5. With the rest

- **Marks** (`docs/DESIGN-MARK-LIVE.md`). On the 183 form an option position's mark is the option family's withdrawal:
  every leg entered again at its row's price, so an option's gain moves into the holder's margin and stays kept whole
  there by its line until the day. On the 249 form, the holder's mark out of a writer's reserve (O3b).
- **Exits and tickets** (`docs/DESIGN-EXIT-ONE.md`): as 2.7. "Close and sell are one" holds: before its day an option
  side's way out is its sale.
- **Steps** (the goal's fifth row): a writer in trouble is cut a few units at a time, each at its worth exercised; a
  whole liquidation only where no leg's step restores.
- **Hand-overs, offers, additions, a close by both**: the built scripts take an option position (3.2).
- **The holding fee**: none on an option leg; no fee leg in an option position (2.5).
- **Token legs**: not beside an option leg in these steps (2.5, question 11).
- **The Indexer**: series from orders' payloads, option positions, day notes; `book --series`.

## 6. Safety

**S1, the bond.** A lie at the day moves at most the writer's margin, which holds the holder's payoff, whichever side
lies. A holder brings its premium and little else, so the built bond (twice the lesser margin, or the counter margin
asked of the stater) would stake almost nothing. The match writes the writer's margin as what the holder keeps (2.4, 4),
and `KpfBiStateOption` stakes every statement on an option position at twice the greater of the two asks at the bond
rate, the lesser margin where larger: 3 KAS on P183-O whichever side states, break-even 0.833 against 0.986 at the least
(PORTS-LIVE 1.5, c). A dispute posts the same. The asks are written at the match and only scaled down by a step or
summed by a merge, so nothing either side adds later moves a bond, as built: a writer that adds margin raises no bond
its holder must post to dispute it. A writer whose margin at the match was its premium and a least stakes little; the
holder's order sets what it asks of the writer (2.4, 3).

**S2, the day's evidence.** A day note must be written within its window (2.8): the members' posts at the day and two
loops at least (each side's) make it so where the members answer. Where they do not, no ended price is answerable, and
the position waits for a close both sign (question 7). How often a note of a listed time gets written in time on a node
is O0's first measure.

**S3, an exercise before the day.** A close, or a part that cuts an option, stated before D is WRONG at the option row,
which the other side's loop disputes (2.7). Undisputed, it stands, as every unwatched lie does on these forms
(`docs/DESIGN-WHOLE.md` 2.6). Either lie moves the option's time value at most: a holder's early exercise takes from the
writer the right to exercise early, a writer's early close takes the time value from the holder.

**S4, a stale order after the day.** No script refuses a match landing after D (1.2, 5). Every series' order carries an
expiry before D (the tool), its owner's loop cancels it then, and anyone refunds it from then. What a late match takes
is bounded by the order's own units and limit, and only its owner loses.

**S5, a gap.** A writer's R covers a move of the rate. A jump beyond it pays the holder the writer's margin and no more,
as a gap does on every position of the 183 form (3.3: at 12, 15 paid of 20 owed).

**S6, a step closes time value.** A writer's step closes the cut options at their worth exercised; their time value is
the holder's loss, as a call closes them under a writer's reserve (N48). Told at the match.

**S7, R.** Safe by concavity, lines below payoffs and exact written options (2.6), equal to the built rule for futures,
markets summed, the tolerance by the test's rate as built. The model of 2.6 and the engine's test of 9.

**S8, the line.** Fixed in the leg, changed only by the holder's own withdrawal (the row's answer is shown the moving
part and holds it). A liquidator states the line the leg says, and near the day the worthless line holds whatever the
leg says (N68, N80).

**S9, one answer a point.** The mark keeps the built ends, price answers and merges off; the option row is opened only
by the option row's answer; a futures row only by the built row answer; the one-price rule only by the end. No point of
an option position has two answer scripts that disagree (the engine's test of 9).

**S10, the premium's price.** O1 and O2: the two orders' own, as any match's price; no reserve is spent. O3a: the
holder's order pays out of its own coins; no reserve is spent. O3b: the exposure rule, with the taker's value (4.3).

**S11, 64 bits.** A market of options has a limit of 10^14 sompi a unit or below (as a market of fee legs): a price
times 10,000 stays below 2^63, and every worth is `quoteAt`'s, which passes no product past 64 bits.

**S12, a hedge whose writer is stepped.** In a merged position, B's step can cut a put that A holds against its long.
A is paid the cut puts' worth exercised and then may be asked more by R; the step's answer tests the stepped side only,
as built, so A may be below its line after it and is then liquidated or stepped in turn, at stated prices, nobody
unpaid while the margins hold. Said at the merge.

**S13, a lying quorum at the day** signs a false price of D: as any lie of the quorum (`docs/THREAT_MODEL-WHOLE.md`
TW14), bounded by what the committee's stake and limits bound (`docs/DESIGN-COMMITTEE-LIMITS.md`). One day's price
settles every series of a market on that day, so the day is a lie's best time: the members' forfeit of two prices of one
time (`member forfeit`, built) is its check.

## 7. Economics

- **Who pays what.** The holder pays the premium, a price the two orders agree at the match; it gets the payoff at the
  day. The writer is paid the premium and pays the payoff. Bonds are returned; an Executor's close through a ticket is
  paid the ticket's fee out of the side's share. Nobody is paid for a role (principle 5).
- **Capital.** The writer keeps R, about 5.5 % of the underlying's notional at the money and nothing far out of it
  (2.6); the holder its premium and a least. Merged with futures of its market (O2), a covered call or a protective put
  is asked half or less.
- **Sizes against the measure** (1 kB reasonable, over 3 kB large; e, from the measured futures path,
  `docs/DESIGN-OPEN.md` "Why paper first", and the token's, TOKEN-LIVE "As built, T1"): a match about 5.1 kB (futures
  4.4, m); a close stated about 5.7 kB (a futures close about 5.4, e: its script and about 1.5 kB); the apply 2.7 kB
  (m, as built); the end answered about 7.5 kB; an ended price answered from the day note about 4 kB, an unended one
  with a citation about 8.6 kB (the token's, m); a day note about 6 kB (`KpfPriceWrite`'s note 5.8 to 6.1, m). Every
  one is above 1 kB and most above 3 kB, as is every operation of the live forms: the measure is matter H, left by
  decision to the last phase. An option's undisputed life (match, close, apply) is about 13.5 kB against a futures
  position's 12.5: about 8 % more.
- **Fees** (e, at the relay floor, 100 sompi a gram): about 0.01 KAS an operation; about 0.03 KAS an undisputed option.
- **The committee** (c): one post a member a market a day, 0.0018 to 0.0036 KAS each
  (`docs/RESEARCH-COMMITTEE-ONCHAIN.md` 0): 2.0 to 3.9 KAS a year a market with three members, 9.9 to 19.7 with
  fifteen. A disputed price, 0.05 to 0.09 KAS as for any.
- **The day note**: about 0.006 KAS and 1 KAS kept for good, once a market a day where an option of that day is open:
  365 KAS a year a market with options every day (question 6).
- **The library** (c, the tool's rule of 4 x 10^12 grams over 450,000 an output): 64 names and 74 outputs now, 7 KAS a
  copy (m: TOKEN-LIVE, "As built, T2"); with O1, 71 and 81, 8 KAS (405,000 grams at 8 KAS); with O2, 72, 8 KAS; with O3,
  79 and 89, 8 KAS (445,000 grams, 712 KAS kept). Within a block's 500,000 grams throughout.

## 8. Duties

### 8.1 The loop's (`executor run --dir`, each side's, and an Executor's for others)

1. **Before the day**: judge every statement on an option position exactly (the day's rules, every row, the end by R);
   dispute a close or a part of an option before D; answer disputes of its own statements; liquidate or step the other
   side below its line by R at the market's grid reading (job liquidate); withdraw a writer's margin above its floor
   where its owner says (job keep); set the holder's line that asks less by a withdrawal of its own.
2. **Orders of a series**: place them with an expiry before D; cancel them at it (job `days`).
3. **At the day**: where no day note of a market and day it holds stands once the members' posts reach the quorum, write
   it (job `days`); close its option positions at the first grid time at or after D, by its own key or, for others,
   through their tickets.
4. **After the day**: answer a disputed ended price from the day note; apply what stood; drop ended options from a
   merged position by a withdrawal.
5. **On the 249 form**: the holder in the position marks its gain out of a writer's reserve near the floor (O3b); the
   reserve's owner's loop takes its writer's orders off the market as for futures; the taker values a writer's order
   behind a reserve before taking it (O3b).

### 8.2 The members'

1. Sign every grid time and keep 200 of them, as now.
2. **At every day-grid time of every market it serves, post its kept signature of that time at once, unasked**, and keep
   it until a day note of it stands or its epoch table retires.
3. Answer disputes from posts as now, including the price of an unended option.
4. Roll the committee so that a table stands over every day-grid time (the roll one epoch back is built).
5. Optionally, write the day note: any member's loop may, as any loop.

## 9. Tests to write

At the engine (`crates/kpf-protocol/tests/auditO1_options.rs`, then `auditO2_merge.rs` and `auditO3_options_249.rs`):

| What | Shown by |
|---|---|
| The match: the premium moved to the sompi; the 138-byte leg (entry K, D, x, line 0); the mark; the asks of 2.4; refused: a futures template, a fee, D off the grid or before an order's landing, K at the limit or nothing, a put's x above K, the writer's margin below the counter margin, a limit above 10^14; the honest forgery taken, so each refusal is of one thing | `match_*` |
| The built scripts on an option position: those of 3.2 refuse, cannot open, answer or take it, each shown; no point with two answer scripts of different verdicts | `built_scripts` |
| The day's rules: a close before D WRONG at the option row, a part of the option before D WRONG, a step and a withdrawal before D RIGHT, a close at and after D RIGHT at D's price, an ended price other than the day note's WRONG; a close before D by a key of neither side refused but under a called reserve (O3b) | `day_rules` |
| R: every row of 2.6's table and 3.3's to the sompi, each line a sompi off WRONG; the thresholds 10.90/10.91 and 11.00/11.01; equal to the built rule on futures alone; the two lines; no credit within T of D; one price a market, two prices WRONG; legs of one market apart counted apart; 4,000 random positions of up to six legs against a brute grid, R never below the worst loss | `risk_*`, `risk_model` |
| Steps and the whole's refusal by R: 3.3's step of four units, three not restoring, five not least; a whole liquidation WRONG where a step restores and RIGHT where none does; a gap | `steps_*` |
| The day note: written from posts through the attest with its band, copied, read by the price answer; refused: another market, committee or time, a write after the table retired | `day_note_*` |
| Tickets: an Executor's close from D through a ticket naming the option leg, its fee from the side's share; a level on an option leg refused | `ticket_day` |
| The line: changed by the holder's own withdrawal, refused in another's, held to the worthless line near the day | `line_*` |
| The bond of S1: either side's statement and its dispute at twice the greater ask; a writer's addition after the match moving no bond | `bond_*` |
| O2: merges of futures and option positions; 2.6's covered call and protective put; a merge that never puts a side below its line (4,000 random pairs) | `merge_*` |
| O3: each cell's entry, end, steps and notes; a written call's keep (limit - K) n by the built withdrawal; the floor at K + x; the holder's mark; a called writer's reserve closed by anyone before the day | `behind_*` |
| Sizes, stacks (each within 230 of 244) and masses of every operation | `sizes_and_masses` |

At the command line (`crates/kpf-cli/tests/options_cli.rs`): a series file; `order place --series`, `buy` and `sell
--series`, `book --series`; `position show` (the payoff at the day, R, the line); `position close` refused before D and
taken at it; `position exit --at` before D and `--now` refused; `day write`; `statement answer` of an ended price from a
day note; the loop's `days` job (orders cancelled at their expiry, the day note written, positions closed), its disputes
of an early close, its step of a writer, its line set by a withdrawal; `member run` posting at a day-grid time.

## 10. The order of steps, and whether to build now

**Recommended: read this page once, then O0 at once and O1 after.** Token legs ran on a node (T2, live run 40), so
nothing else waits.

- **O0, now, no script**: the series file and `book --series` from orders' payloads; the model of R in Rust
  (`kpf_protocol::options`) with its random test against a brute grid; the members' posts at every day-grid time and a
  day note written by `KpfPriceWrite` as a stand-in (a plain note of that time) on testnet-10, to measure how often one
  is written within its window; a log of each market's realized volatility (O3b's taker).
- **O1**: seven scripts (3.1), the model, builders, commands, the loop's and members' duties, the engine's and command
  line's tests; then a testnet run: a series matched, a close at the day answered from the day note, a lie of D's
  price disputed and answered, a writer's step and whole liquidation, an Executor's close through a ticket.
- **O2**: the merge (3.4) and its tests; a run of a covered call and a protective put.
- **O3a**: the holder behind its reserve (4.2), four scripts; a run.
- **O3b**: the writer behind its reserve (4.3), three scripts, once O0's volatility log gives the taker a value; a run.
- **Later, each on its own word**: both behind; a token leg beside an option leg; several option legs behind a reserve
  in one position beyond what O3 takes.

**Why this order.** O1 is the product whole on the form with no reserve, and it carries R from its first build, so
that O2 needs one script and no position of the gross rule is left to serve. Merges come before the reserve because
they are what the goal's first row asks of options and cost one script; the holder behind comes before the writer
behind because it risks no reserve and needs no value of an option.

## 11. Questions for the founder

1. **European options, settled in KAS at the committee's price of their day?** Recommended: yes (2.1). American
   exercise and delivery are not goals.
2. **The netted risk number from the first build, rather than the built gross rule first?** Recommended: netted. A gross
   first step was weighed: five scripts (about 14,700 bytes by my reading, 21,100 at four times; e), the built ends
   serving, side A the writer so that N is not nothing; but it leaves a second kind of option position, asks a writer
   far out of the money the whole maintenance (4.05 KAS where R asks nothing, 3.3), and needs the netted family anyway
   for the goal's first row.
3. **A held option counted along a line its holder fixes by its own statement (worthless or exercised)?** Recommended:
   yes: safe at every price, no choice for a liquidator, no cliff (2.6).
4. **The premium into the writer's margin at once, and the writer's margin written as what the holder keeps?**
   Recommended: yes, both (2.4, S1).
5. **Days on a day grid of 864,000 DAA, with members posting at every such time of their markets, unasked?**
   Recommended: yes; an hour's grid if testnet shows a call for short options.
6. **The day note kept for good, 1 KAS a market a day, with no owner?** Recommended: yes. A take-back after 90 days was
   weighed: it saves the coin and makes every settlement later than that unanswerable.
7. **Where no day note is written: no rule in these steps, the close by both, and the committee's general fallback
   ("no price since S") when it is built?** Recommended: yes, told at the match. A fallback day was refused (2.8, 6).
8. **A match after the day left to the order's owner (an expiry before the day, its loop cancelling)?** Recommended:
   yes; no script can refuse it (S4).
9. **Side A the holder, as on every book, with N the greater notional in the option scripts?** Recommended: yes.
10. **The day's rule kept by the row's answer (a dispute), not by the state script?** Recommended: yes (2.7).
11. **A token leg beside an option leg: not in these steps?** Recommended: yes; joined later, after both families have
    run, as one paper.
12. **The 249 form: the holder behind first, the writer behind once a taker values options, both behind not now?**
    Recommended: yes (4).
13. **Who closes at the day: each side's own loop at the first grid time, and anyone through the side's ticket?**
    Recommended: yes; the ticket placed with the position by the tool, `after = D` and no level on the option.

## 12. Not goals

- An American exercise, or any exercise before the day.
- Delivery: an option that becomes a futures leg or a token at its day.
- A price of an option, or a volatility, signed by the committee: it signs markets' prices only.
- A premium paid by the day (an everlasting option), or an option with a holding fee.
- Options with barriers, averages, or on another option.
- Options netted across counterparties: within a position only; across them, a reserve (the goal's first item of work,
  deferred).
- A party that writes options for everyone by role, a pool of writers, an insurance fund shared by everyone, a funding
  rate from the open interest, an operator or an admin key (`docs/GOAL.md`, "Not goals").

## 13. Not known

- Every byte and stack on this page: nothing was compiled. The first doubt is the end with R and the whole's refusal
  (3.1, its companion if past 230); then the match (`KpfOrderMatch` once asked 245 of 244 places).
- Whether members post at every day-grid time, and how often a day note is written in its window on a node (O0).
- Whether series find holders and writers on testnet, and which strikes and days they ask.
- Whether a realized volatility of a market's own grid prices is a fair enough value for O3b's taker.
- Whether a node relays a match of about 5 kB and an end answered of about 7.5 kB at the floor fee, as it relays the
  heaviest built ones.
- Whether `KpfOfferPlaceBilateral` takes a marked fixed part (3.2).
- How much the exercised line is used, and whether the holder's loop switching it is enough or a choice in the end is
  wanted.
- The catch probability p and the answering probability q (`docs/ECONOMICS-AS-BUILT.md`), on which every break-even here
  rests.
