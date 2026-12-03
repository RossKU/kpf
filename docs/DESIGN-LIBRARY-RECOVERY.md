# What a library holds, given back: a rule for its copies (on paper)

amended after its reading (LR-1 to LR-15)

Status: on paper; read by one reviewer at `54fce3f` (the last section, kept as the record), then amended after that
reading by reading at `4e58483`; nothing built, compiled or run; no node asked. It answers two words of the founder:
earlier, "a library that has not moved for six months could give its coins back and close", and on 3 December 2026,
"for now, a library that is not used may be made recoverable after 24 hours". WHOLE is `DESIGN-WHOLE.md`, STEP3
`DESIGN-STEP3-OFFERED.md`, SWITCHES `DESIGN-SWITCHES.md`, 15.20 and 15.21 are `ARCHITECTURE-CLEARING.md`'s. Numbers are
marked (m) measured or read at a commit, with where; (c) computed, with how; (e) estimated. Time is DAA at ten a second
(testnet-10): a day is 864,000. The new script's name follows `NAMING-AUDIT.md` 10 and is proposed, not fixed. "Carrier"
is what a copy holds (GLOSSARY). A script is "bound to a time" where some party loses if its transaction lands late
(2.1). The section numbers of the review are those of the paper it read; this body keeps them where it could.

## 0. In short

1. **Nothing of the libraries standing on testnet-10 can be recovered** (1.6). Their scripts have no way out for it.
2. The floor a sweep leaves in a copy is in `KpfFeeSweep` alone. The `release` of the 87 scripts that have one is the
   same seven lines and asks only that another input under the library's id names the copy. No script holds a hash or
   an address of `KpfFeeSweep`, `KpfFeePay` or `KpfLibCopy`. So **a script added beside them changes no byte of the
   89**. It still needs a genesis: no script writes a new kind of script under an id.
3. **No script can know that no object of a library lives.** So no copy is ever taken whole (danger 1).
4. **A drained copy costs whoever spends it weight, fee and time**, per copy and per transaction (danger 2). Decided
   after the review (LR-15) and made exact here: **the copies of the 34 scripts bound to a time are never taken** (2.1).
   The script refuses them by a root over the addresses of the scripts it may take, in its own bytes (2.2). No copy on
   the path of a lie, a liquidation or an answer is ever below its genesis value.
5. Recommended: **`KpfLibRecover`, one script more in the next library a change of scripts forces**, once the fit table
   of 7.2 passes. After a copy of one of the other 53 scripts stood unspent N DAA, the key named at the genesis takes it
   down to a floor F, never lower; the copy goes on. N, F and the key are the library's terms, in that script's state,
   written at the genesis. In the script: F at least 1 KAS, N at least 864,000.
6. Testnet, N = 864,000 (24 hours), F = 1 KAS: **432 of 819 KAS back on a library of the 89, 440 of 846 on the 92**
   (4.4, c). A real library: none, or six months and 5 KAS. The founder's "close" (everything back) is not offered: it
   gives up danger (1).
7. **Not beside a fee pool** (6): the key would take the committee's fees. A fee pool whose floor is below the copies'
   value already drains every copy, those bound to a time too, with no new script (candidate H, 3): this tool never
   writes one, and warns where a genesis has one (5).

## 1. What holds today

### 1.1 How a copy goes on

| Entry | What it asks of the copy's output | Read in |
|---|---|---|
| an operation (`goesOn` and its kin) | the same script and id; **at least** its input and `ORACLE_FEE` (0.002 KAS). Eight scripts keep half of a lost bond in theirs: `KpfStmtVoidWrongKind`, `KpfResVoidWithdrawByNote`, `KpfResVoidWithdrawByOpenLeg`, and `KpfBackedAnswerRow`, `-WithdrawClose`, `-Split`, `-Mark`, `-TokenOut`; all eight are bound to a time (2.1) | e.g. `KpfBiState.sil` 110 to 117; (m) the eight sources at `4e58483` ("the other half stays in the copy") |
| `KpfLibCopy.copy`, `.more` | the copy: at least what it held; each new copy at least what the copied input holds; 1 to 8 a transaction | `KpfLibCopy.sil` 73-90 |
| `release(l, k)`, in 87 scripts | nothing of the output: input l carries the same id, its signature script begins with a push of 24 bytes (`0x18`) and names this input at place k, 0 to 2 | the 87 sources are the same seven lines (c: compared) |
| `KpfFeeSweep.sweep` | **exactly `floor`**, read from the fee pool's state; what was above, at least `SWEEP_MIN` (0.2 KAS), to the fee pool, less a twentieth to the sender | `KpfFeeSweep.sil` |

The 89 are the 75 of the default build and the fourteen (`thin_artifacts.rs` `SCRIPTS`, `bilateral_artifacts.rs`
`BILATERAL`). `KpfFeeSweep` and `KpfFeePay` have no `release`: they are spent only by their own entries, which need a
fee pool. So `release` gives a copy to whichever script under the id names it, and the named script answers for the
rest. Today two do: `KpfFeeSweep` (the copy at its floor) and `KpfLibCopy` (the copy no smaller). A third added beside
them is held by its own rules alone.

**What ties a script to another.** Four answer scripts pin `KpfPriceCite`'s address (`CITE_SPK`: `KpfBiAnswerPrice`,
`KpfResAnswerPrice`, `KpfStmtAnswerPrice`, `KpfStmtAnswerWithdrawTwoLegs`); `KpfFeePay` and the price writers pin the
epoch table's template. Nothing pins `KpfFeeSweep`, `KpfFeePay` or `KpfLibCopy` (m: the constructors of the 92 sources).
So a second script like `KpfFeeSweep` changes no other script's bytes, and neither does a change of `KpfFeeSweep`'s own.
`KpfLibRecover` would pin the addresses of the scripts it may take, in one root (2.2), and nothing would pin it: a change
of one of those scripts changes its root, never the reverse. The cost is the genesis: `KpfLibCopy` copies only an input
that is already a copy under the id (15.20).

### 1.2 What a library holds, and whose it is

| | Count | Holds | Read in |
|---|---|---|---|
| copies: the 89 and a second `KpfPriceCite` | 90 | 9 KAS each: **810 KAS** (c: 90 x 9) | `bilateral_lib_copy_least`: (89 + 2) x 4 x 10^12 / 450,000 = 8.09 x 10^8 sompi, rounded up to a KAS (`bilateral_build.rs` 57-60) |
| the genesis | one transaction | 8,096 bytes; storage mass 400,002 of 500,000 at 9 KAS | (m) at the engine, `offer_library`: STEP3 "As built, part A" |
| a fee pool | none | `library create --form bilateral` passes no committee; the oracle fees stay in the copies for good | `bilateral_cmds.rs` `lib_cmd` |
| a bilateral registry's anchors (its own id) | 4 where none is said | 1 KAS each (`ANCHOR_VALUE_MIN`); a reserve-backed registry's 5 KAS | `lib_cmd`; `tcmds.rs` `registry_create_cmd` |
| the scripts' bytes, carried by every spend of a copy | 220,479 for the 89 | 386 (`KpfFeeSweep`) to 12,629 (`KpfResApplyLeftManyOptionCalled`); 2,477 on average | (c) the two manifests' `script_len` |
| of which the 34 bound to a time (2.1) | 91,225 | the 53 others 126,793; the two collectors 2,461 | (c) the same, summed by list |

The copies were paid by the genesis's funder; copies written later by `KpfLibCopy`, by whoever wrote them. Copies also
gather what is not the funder's: oracle fees (0.002 KAS a use) and, in the eight scripts of 1.1, half of a lost bond.
An anchor is an object (`KpfObject`, state the hash of the number 28); every script that spends it writes it again
holding no less (`KpfOrderPlace.enters`). Nobody can take an anchor's coins.

### 1.3 What a script can read

| Reading | What it proves | Used today |
|---|---|---|
| `OpTxInputDaaScore(i)` | the DAA score of the block that accepted input i's output: for a copy, its last use, exactly | `KpfOrderCancel.refund` (an order's expiry) |
| `tx.daa >= x` (the lock time, CLTV; x may be computed) | now is at least x: a lower bound | `KpfFeePay.pay` (`tx.daa >= until`) |
| `this.ageDaa >= x` (CSV) | this input is at least x old (x below 2^32) | `KpfObject.go` (an object's age) |
| `OpTxLockTime`, `OpTxInputSeq` | the numbers; nothing about now unless CLTV or CSV holds them | none |
| values, counts and ids of this transaction | this transaction alone | everywhere |

Nothing proves "now is before X" (`DESIGN-ORACLE-IMPL.md` 27.1). And there is no global state: **no script can know how
many copies of a script stand, nor that no object of the library lives.** A copy's last use is the one fact a
script reads about time: `OpTxInputDaaScore(c)` against `tx.daa` gives "unspent at least N".

**`init_version`.** Every operation script opens with a state field `version = init_version`, a push of 8 bytes that
is 1, and every entry asks `version == 1`. It is not a term. It is the mark `KpfLibCopy` reads to tell a script from an
object: a script's redeem script begins with `0x6b 0x08` and the 8 bytes of 1 (`KpfLibCopy.sil` 69); an object's
carries a hash of 32 bytes from byte 2, its state.

**Terms written per library.** A state field is written per library into one compiled artifact today: `KpfObject` (its
state hash at byte 2; `LIB`, a constant, at 87), `KpfFeePool` (state at 2), `KpfPriceNote` (state at 2, its writer at
35); (m) `contracts/artifacts/manifest.json` at `4e58483`: `slot.state_at` 2, `slot.lib_at` 87, `note.owner_at` 35. The
tool writes the values (`thin_artifacts.rs` `TKit`). So a field is a push's opcode and then its bytes, one field after
another from byte 1 (`KpfPriceNote`: 1 + 32 bytes a field, the second's value at 35). A number of state is a push of 8
bytes, whatever its value, so a number term keeps every offset. So a library's terms can sit in one script's state, from
one source, as a price note's writer does (4.1).

### 1.4 What stops when every copy of a script is gone

| Script | What stops | Who loses |
|---|---|---|
| `KpfStmtApply` | no statement is applied: no withdrawal, close or liquidation by statement takes effect | every side of every position |
| `KpfStmtDisputePoint` | nothing is disputed: every statement stands after its period | the side lied about |
| an answer (`KpfBiAnswerClose`, `-Price`, `-Withdraw`, the `KpfStmtAnswer` five, the `KpfRes` and `KpfBacked` answers) | that point cannot be answered, so it lapses: the position is again; of kinds 5 and up (but 10) the disputer has half the stater's bond | every honest stater: a stranger with a bond blocks it |
| `KpfStmtVoid` | a late statement is not ended on chain | the other side |
| `KpfOrderCancel` | no order is cancelled or refunded (an order of no expiry is refunded after `IDLE_DAA`, 90 days) | the order's margin and tip, for good |
| `KpfLibCopy` | no copy more | the book's rate |

A copy is never written from nothing. So **a script with no copy is gone from the library for ever**, and with it every
object that needs it. A dispute must be answered within 600 DAA (about 60 s): no second transaction fits in that.

### 1.5 Copies that hold little

| A copy holds (KAS) | Its output in a use weighs (c: 4 x 10^12 / (F + 0.002 KAS) grams) | More than at 9 KAS | At 100 sompi a gram | At 1,000 |
|---|---|---|---|---|
| 9 (today) | 4,444 | 0 | 0 | 0 |
| 5 | 7,997 | 3,553 | 0.0036 KAS | 0.036 KAS |
| 1 | 39,920 | 35,476 | 0.035 KAS | 0.35 KAS |
| 0.5 | 79,681 | 75,237 | 0.075 KAS | 0.75 KAS |
| 0.2 | 198,020 | 193,576 | 0.19 KAS | 1.9 KAS |
| 0.08 | 487,805 | nearly a block alone | | |

These are per copy; a transaction pays them for each drained copy it spends (2). The fee columns apply only where a
transaction is priced on the mass a block counts: the transactions bound to a time (statements, disputes, answers;
`fees.rs` `sign_bound`), and storage is then its largest mass. Under 2.1 none of them ever spends a drained copy. A
transaction at will is signed at the relay floor of its compute mass, where storage is not priced (rusty-kaspa v2.1.0
`check_transaction_standard.rs`); a block ranks it by the mass a block counts, so a drained copy makes it wait longer
where blocks are full and costs it nothing more. 1,000 sompi a gram is ten times the floor (e).

**A use may write its copy back larger from its own coins** (the scripts ask a least), **but only to just below
`given`** (8.99999999 KAS weighs as 9): at `given` the copy is whole again and the key may take `given - floor` of it
after `wait` (4.3). Coins put there are nobody's for good, as today.

### 1.6 The libraries on testnet-10

**Nothing can be recovered from them** (read): every entry of a copy writes it back no smaller; `release` passes beside
`KpfFeeSweep`, which needs a fee pool and leaves `floor`, the genesis's value, or beside `KpfLibCopy`, which leaves the
copy no smaller. **Their carriers stay; their oracle fees stay where there is no fee pool** (LR-12): the libraries of
live runs 4 and 28 had one, and a sweep of live run 4 moved 1.1419 KAS to it (LIVE-4.md 586, 597; LIVE-28.md 6).

## 2. The three dangers, settled first

**(1) Locking a live object.** Any rule that takes a copy whole gives it up: no script can see the objects (1.3), and a
library idle for N may hold objects idle for N (a bilateral position has no periodic operation; an order of no expiry
waits 90 days for its refund). A rule that only takes a copy down to a floor keeps every script in the library and
every operation possible: it holds, where every transaction that frees a position still fits a block with its copies at
the floor. 7.2 checks that before any genesis (LR-4).

**(2) The creator weakening a copy before a lie, a liquidation or an exit.** A drained copy costs whoever spends it
three things (LR-1 to LR-3):

| Cost | Per copy | Per transaction | Read in |
|---|---|---|---|
| weight | at F = 1 KAS a copy weighs 39,920 grams in a use, 35,476 more than at 9 KAS (c, 1.5) | k x 35,476. k is 1 for an operation, 2 for a price answer (its copy and a cite's), 3 for the two-leg withdrawal's answer (its copy and two cites) | `KpfStmtAnswerWithdrawTwoLegs.sil` 24-25, 83, 166, 173; `lib_check`'s second cite |
| fee | a transaction bound to a time is priced on the mass a block counts; drained, its storage becomes its largest mass | a dispute about 7,300 grams becomes about 40,100 (x5.5); a price answer 17,100 about 79,900 (x4.7); the two-leg answer about 28,000 about 120,000 (x4.3, e). The cap of 1 KAS (`FEE_MAX_DEFAULT`) then refuses them above about 2,500, 1,250 and 850 sompi a gram, against 13,700, 5,800 and 3,500 today: the fee becomes a refusal | LR-2 (c and e); `fees.rs` 47, 210-218 |
| time | a take is the key's free spend of a whole idle copy. Where a pending transaction spends the same copy and the take is accepted first, it is rebuilt on the take's output: one round, 4.3 to 4.6 s (15.20); a statement needs a new grid time (10 s) | one race a whole copy (after it the copy is below `given`); three for the two-leg answer: about 14 s of a dispute period of 60 s (e) | LR-3 |

The idle clock does not help: an answer script is idle for days in a quiet library, so its copy is takeable exactly
when a lie comes. The floor bounds the weight; it bounds neither the refusal nor the race. Today the same race costs a
stranger a real use: an operation with objects, or `KpfLibCopy.copy` and 9 KAS parked in a new copy.

**Decided (LR-15): the copies of the scripts bound to a time are not recoverable.** 2.1 lists them and 2.2 says how the
script refuses them. Every copy that a statement, a dispute, an answer, a lapse, an apply that races or a void that races
an apply spends stays at its genesis value or above: `library check` holds every copy of a genesis at `given` (4.1,
LR-7), and `KpfLibCopy` writes no copy smaller than the one it copies (`KpfLibCopy.sil` 88). **On the path of a lie the
three costs are nothing**, and the tool's cap stays as today.

What stays falls on the operations at will (2.1, the 53): their weight, k x 35,476 with k = 1 for every builder today
(7.2 asserts it); their fee, unchanged at the relay floor of their compute mass, though a drained one waits longer where
blocks are full (1.5); and one race a whole idle copy, for instance on a cure (a deposit before a liquidation's
statement lands). Anyone runs that race today with an operation of its own on the same script (a deposit of a note's
least, 0.2 KAS, to a position of its own) or with `KpfLibCopy.copy`. The liquidation's own statement is bound to a time,
and its copy is whole.

**(3) Anybody but who paid taking it.** The script cannot tell who wrote a copy. A copy written by `KpfLibCopy` from a
copy at its genesis value holds that value and carries the same script and terms: the recovering key can take it. A
copier of a whole copy puts at least what it holds into each new copy (`KpfLibCopy.sil` 81-90), and the key may take 8
KAS of each spare that idles `wait` (24 hours: a weekend). Today those coins are locked for good, so the copier loses
nothing more; but the key gains, and holds the lever of whether a cheap (drained) source of that script stands (LR-9).
Every candidate below gives this up for such copies; 4.3 bounds it, the tool copies from a copy below `given` where one
stands and warns (5).

### 2.1 The scripts bound to a time (LR-15, made exact)

**The rule.** A script is bound to a time where one of its entries has a time after which a party that did nothing
wrong loses by the transaction's landing late: a bond, a payment, or a wrong change that then stands. The times are the
protocol's (a statement's max delay, a dispute period, a lapse's or a fallback's time), not the market's. The tool
already sorts them (`fees.rs` 90-103: `Land` for a statement and a dispute, `Before` for an answer, `Race` for a lapse;
a void and a dismiss "lose nothing where they land late", 24-27). Each of the 89 was read at `4e58483`, by its header
and the lines cited.

**Bound to a time: 34 of the 89.** Never taken.

| Scripts | Count | The time, and who loses by it |
|---|---|---|
| statements: `KpfStmtState`, `KpfBiState`, `KpfBackedOpenLeg`, `KpfBackedOpenLegOption` | 4 | a statement lands within the max delay of its time or is void: its stater loses its stake (on a bilateral position 0.1 KAS and a quarter of the rest of its bond); `fees.rs` `Bound::Land`. An opening (kind 10) is a statement: "a statement that lands late is its user's" (`KpfBackedOpenLeg.sil` header) |
| disputes: `KpfStmtDispute`, `KpfStmtDisputePoint` | 2 | a dispute lands by the last time to dispute or is dismissed and loses its bond; one not sent leaves the lie standing (`KpfStmtDisputePoint.sil` 137-143, 238-249). Their `lapse` races the stater's answer (`Bound::Race`) |
| answers: `KpfStmtAnswerRow`, `-Price`, `-Withdraw`, `-Close`, `-WithdrawTwoLegs`; `KpfBiAnswerWithdraw`, `-Close`, `-Price`; `KpfResAnswerWithdraw`, `-Row`, `-Call`, `-Price`, `-RowOption`; `KpfBackedAnswerRow`, `-WithdrawClose`, `-Split`, `-Mark`, `-TokenOut`, `-OpenLeg` | 19 | after a dispute period a lapse may come first (`Bound::Before`; `KpfStmtDisputePoint.sil` 166-167): the honest stater's change is lost and, of kinds 5 and up but 10, half its bond. `KpfBackedAnswerTokenOut.lapse` also ends a sale nobody applied |
| an apply that races: `KpfStmtApply` | 1 | a sale (kind 15) not applied within a max delay and a dispute period of its landing is lapsed by anyone, and its stater loses half its bond (`KpfBackedAnswerTokenOut` header, `lapse`) |
| voids that race an apply: `KpfStmtVoidWrongKind`, `KpfResVoidWithdrawByNote`, `KpfResVoidWithdrawByOpenLeg`, `KpfResCallVoidOpenLeg` | 4 | each ends a statement that must not be applied: a withdrawal on a form nobody can answer; a reserve's withdrawal over a ledger note or an ended opening not yet applied; an opening that landed after a call. After its dispute period `KpfStmtApply` applies it (it reads no note and no call), and the side it wrongs loses |
| the price an answer reads: `KpfPriceWrite`, `KpfPriceCite` | 2 | the committee signs on a dispute, so its note is written and accepted, then cited, within the dispute period; a cite's copies (two a library) are spent in the answer itself |
| an expiry's price: `KpfPriceWriteExpiry`, `KpfResWriteExpiry` | 2 | from `expiry + 2 x (max delay + 3 dispute periods)` the `fallback` may write "none" first, and an option leg in the money then ends at its entry, its holder paid nothing (`KpfBackedExpireLeg.sil` 306-321). A window of minutes, not seconds; listed for the rule |

**Not bound to a time: 55 of the 89.** The 53 that may be taken, and the two collectors.

| Scripts | Count | Why not |
|---|---|---|
| the collectors: `KpfFeeSweep`, `KpfFeePay` | 2 | no `release`: never taken by any candidate, never on the list (6) |
| `KpfStmtVoid` | 1 | it ends a statement that landed late. `KpfStmtApply` refuses a late one (`KpfStmtApply.sil` 100-104) and so does a dispute (`KpfStmtDisputePoint.sil` 131-135), so a void races only another void, and one that lands later loses nobody anything but the time the position stays under the statement (`fees.rs` 24-27). A take adds one round to that time. LR-15's "voids" are this one's four kin above |
| call closes: `KpfResCallClose`, `KpfResCallCloseOneLeg` | 2 | every leg leaves at the call's one price whenever the close lands, and a statement that landed after the call's time is ended whenever the close lands (`KpfResCallClose.sil` header, 304-313); nothing else ends a position of a called reserve. LR-15 counted them in; read here, nobody loses by their time |
| `KpfResCallPay` | 1 | it pays each claim the same share after the claims' wait: an earliest time, no latest |
| `KpfLibCopy` | 1 | at will, ahead of need |
| openings, orders, offers and bids placed: `KpfResOpen`, `KpfBackedOpen`, `KpfOrderPlace`, `KpfOrderMatch`, `KpfOfferPlace`, `KpfOfferPlaceBilateral`, `KpfBidPlace` | 7 | at will. An order's or an offer's expiry ends its standing, not a party's due: after it the owner is refunded (`KpfOrderCancel`, `KpfOfferPlaceBilateral` `refund`) |
| additions: `KpfBackedDeposit`, `KpfBiDeposit`, `KpfBackedDepositToken` | 3 | at will. A cure races a liquidation's statement: the market's race, not a time of the protocol, and one anyone runs on the copy today (2) |
| hand-overs, takes, fills and cancels: `KpfBackedHandOver`, `KpfBiHandOver`, `KpfOfferTake`, `KpfOfferTakePart`, `KpfOfferTakeBilateral`, `KpfOfferCancel`, `KpfBidHit`, `KpfBidHitPart`, `KpfBidHitOffered`, `KpfBidMatch`, `KpfBidMatchPart`, `KpfBidCancel`, `KpfOrderCancel` | 13 | at will, by both or by the leave a note or a bid gives. A refund after an expiry is anyone's and loses nobody anything when later |
| closes and reshaping: `KpfBiCloseBoth`, `KpfBackedCloseEmpty`, `KpfBackedMerge`, `KpfBackedNet`, `KpfBiMerge`, `KpfBiNet` | 6 | at will |
| ledger notes applied, paid or voided: `KpfResApplyLeft`, `-Called`, `-Many`, `-ManyCalled`, `-Option`, `-OptionCalled`, `-ManyOption`, `-ManyOptionCalled`; `KpfResApplyMark`, `-MarkCalled`; `KpfResPayIou`; `KpfBackedPayOwed`; `KpfBackedPayVaultNote`; `KpfResVoidLeft`, `KpfResVoidLeftOption` | 15 | anyone, whenever. Nothing ends a note that is not applied; a withdrawal stated over one is ended (`KpfResVoidWithdrawByNote`, bound); a call pays nothing while a row has a unit (`KpfResCallPay` header) |
| an option's rows and its end: `KpfResPutRowOption`, `KpfResRemoveRowOption`, `KpfBackedExpireLeg`, `KpfBackedCancelLeg` | 4 | at will, after their times; no latest time |

**Read differently from LR-15.** LR-15 counted about 27 copies (two statements, two disputes, the 19 answers, two cite
copies, the two call closes). Read entry by entry: the two call closes are out; the two statements of an opening, the
apply, the four voids that race an apply, the price writer and the expiry's two are in. **34 scripts, 35 copies with
the second cite.** No script of the 53 keeps a part of a bond in its copy (1.1).

**The 92** (SWITCHES B.9): `KpfBiAnswerRowHoldingFee` and `KpfBiAnswerPriceHoldingFee` are answers (bound);
`KpfOrderMatchHoldingFee` is a match at will (not): 36 bound, 54 that may be taken. **The 75 alone** (the default
build's library): 30 bound, 43 that may be taken.

**Kills.** The tool's `statement kill` spends a late statement's own coin, not a copy (STEP3 T35-7, T36-4): no script,
nothing to list.

### 2.2 How the script knows: the list in its bytes

The list is in `KpfLibRecover`'s own bytes, as four answer scripts pin `KpfPriceCite`'s address (1.1). The tool's
words are not what holds it.

- **The leaves.** For each script that may be taken, the 32 bytes its copies pay to: the hash of its redeem script
  (P2SH), the same in every library (`bilateral_script_spk`). In the order the genesis writes the scripts
  (`bilateral_lib_names`), less the 34 and the collectors: 53 leaves for the 89, 54 for the 92.
- **The root.** A tree of 64 places, as a reserve's tree of option rows (`KpfResPutRowOption`; the `up` of
  `KpfBackedExpireLeg.sil` 120-136, a leaf of 32 bytes in place of 138): a leaf is `blake2b(push8(LEAF) + the 32
  bytes)`, a node `blake2b(push8(NODE) + left + right)`, an empty place 32 zero bytes; `LEAF` and `NODE` two tags no
  other hash of the library uses. The root is a constant of the script, `RECOVERABLE`, 32 bytes.
- **The check.** `take` already reads c's redeem script `rs` from the last n bytes of c's signature script and holds c
  to pay to its hash (as `KpfLibCopy.sil` 64-68). It is shown the leaf's place `pl` (0 to 63) and its path `beside`
  (192 bytes), and recomputes the root from `blake2b(rs)`. A copy of a script of 2.1 has no place: no path reaches the
  root but by a second preimage of blake2b. Nor does an object, nor `KpfLibRecover` itself.
- **What ties it.** The tool builds the same root from the model's list (7.1) and a test asserts it equals the constant
  of the pinned artifact. `library check` holds `KpfLibRecover`'s code to the pinned artifact (4.1, 5), so a genesis
  whose copy of it carries another root is refused as any unknown script is.
- **What follows.** A script added to a later library is not on the list until a new `KpfLibRecover` names it: a list of
  what may be taken fails closed. `KpfLibRecover` is compiled after the other scripts of its library are pinned.

| Way to tell | Bytes | Fails | Kept or not |
|---|---|---|---|
| the root of the 53 that may be taken | 33 in the code; 192 + 9 a take | closed | **chosen** |
| a list of the 34 refused | about 1,120 in the code (c: 34 x 33) | open: a script bound to a time added later and forgotten is taken | rejected |
| a flat list of the 53 | 1,696 in the code (c: 53 x 32), carried by every take | closed | rejected: about 1,500 bytes more a take than the root (c), the same safety |
| a mark in the 34's own bytes (a version of 2) | one byte each and every `version == 1` of theirs | closed | rejected: 34 scripts and `KpfLibCopy`'s check of the version (`KpfLibCopy.sil` 69) change, and 34 addresses |

## 3. The candidates

### A. Per copy, after N unspent

A script beside `KpfFeeSweep` names one copy; the copy runs its `release`; the script asks
`tx.daa >= OpTxInputDaaScore(c) + N` and the named key's signature. **Whole**: gives up (1) and (2) for every object
that needs the script. **Down to a floor**: this is C with A's clock, the recommendation (4).

### B. Library-wide: every copy at once

| One transaction spending the 88 copies with `release` | Bytes and mass | Of a block |
|---|---|---|
| the copies' scripts, carried | 221,409 (c: 220,479 + the second `KpfPriceCite`, 3,391, less `KpfFeeSweep`'s 386 and `KpfFeePay`'s 2,075) | |
| naming inputs: `release` lets a copy go beside an input naming it at one of three places | 30 inputs of the naming script, 400 to 820 bytes each (e) | |
| the transaction | about 240,000 to 254,000 bytes (e) | |
| transient mass (four a byte) | about 960,000 to 1,015,000 (e) | at the limit of 1,000,000 either way: **not a reason** (LR-10) |
| storage mass, copies kept at 1 KAS | 3,512,960 (c: 88 x 39,920) | seven blocks: so B can only take copies whole |

A chain of transactions cannot be all or nothing: each stands alone, and a copy may be used between two of them. And
"every copy idle" proves nothing about objects, nor counts the copies `KpfLibCopy` wrote. **B gives up (1) and (2), and
its storage allows only whole copies.** Rejected.

### C. Down to a floor, never taken whole

The copy goes on with its script and the id, holding F or more; everything else is A's; only the copies of the 53 of
2.1 (2.2). Today's top-ups, read:

| A copy holds | Used, written back with the fee alone | Written back to just below `given` in the same use | Alone, through `KpfLibCopy.copy` (k = 1) |
|---|---|---|---|
| 0.2 KAS | 198,020 grams for the copy | 4,444; the payer puts 8.8 KAS in, nobody's for good | one copy more (at least 0.2 KAS; at 9 KAS, 13,333 in all, c: three outputs at 9 KAS) and 9 KAS parked in it |
| 1 KAS | 39,920 | 4,444; 8 KAS in | the same, 9 KAS parked |

No entry today adds to a copy without writing another copy: `KpfLibCopy.copy` asks k of 1 to 8. A pure top-up would be
`k = 0` (one constant of `KpfLibCopy`); none is needed when F is at least 1 KAS and 7.2 passes. Under C with the list
**(1) holds; (2) holds on every path of a lie, and costs an operation at will its weight and one race; (3) as above**.
What stays: F a copy, the 35 copies bound to a time and the two collectors' whole carriers (4.4, 6).

### D. A notice period

The key writes a notice under the library's id; after a period with no "keep", the copies are taken. A use of a copy
cannot cancel a notice: a script sees only its own transaction, and a use does not spend the notice. So a keep is its
own transaction that spends the notice, one a block. A stranger holds a notice for ever at one relay-floor transaction a
period (about 0.002 KAS (e)); that only keeps the carrier locked, which is today's state: acceptable. But a notice tells
no script whether objects live, and on C nothing needs a notice: each copy's own last use is its notice.
**D adds an object and an entry, and protects nothing that C does not.** Rejected; the tool shows the date instead (5).

### E. Terms chosen at the genesis

The recovering key, N and F, written at the genesis, from one source (1.3). In the recovering script's state alone:
the 89 keep their bytes and their addresses, the same in every library (`bilateral_script_spk`). A library without that
script is never recoverable; that is "N = 0, never", and costs no copy. **E is the frame for C**, not a mechanism.

### F. Added and rejected: the rule in every script's `release`

The idle clock and the key in all 87 `release` entries, as constants or state: every script changes (some 60 bytes
each, e), every operation carries them, and with terms in state every script's address differs per library. The same
rule as C at 87 times the review. Rejected.

### G. Added and rejected: whole copies taken where another copy of the script goes on

A copy taken whole beside a copy of the same script that stays keeps the script in the library. It recovers nothing of
a library of one copy each (but the second `KpfPriceCite`), and the extra copies are mostly not the funder's (3).

### H. Added after the review (LR-6): the sweep, with a fee pool whose floor is below the copies' value

`lib_check` refuses a copy holding less than the fee pool's floor and a floor below 1 KAS (`thin_build.rs` 173-174, 199;
`bilateral_build.rs` 117-118), but not a floor below the copies' value. A genesis written by another tool, with copies at
9 KAS and a fee pool whose floor is 1 KAS, passes it. Anyone then sweeps each copy to 1 KAS at once (8 KAS a copy, a
twentieth to the sender), and `KpfFeePay` pays the pool to the committee's seats by weight; a committee of one seat is
paid everything (REVIEW-T1b). This tool never writes such a genesis: its fee pool's floor is the copies' value
(`thin_build.rs` 129, `bilateral_build.rs` 85).

| | H | C with the list (`KpfLibRecover`) |
|---|---|---|
| a new script and its review | none: `KpfFeeSweep`, `KpfFeePay`, `KpfFeePool` stand reviewed | one script, one review |
| which copies | every copy with `release`: the 34 bound to a time too | the 53 of 2.1 |
| when | from the genesis on, at any time | after `wait` unspent |
| danger (2) | given up: a sweep is anyone's spend of a copy holding the floor and 0.2 KAS, so it races a pending answer, and every answer pays the weight and the fee factor | held on every path of a lie |
| a busy library | every copy at F for good: every use pays 2's weight | busy copies stay whole |
| whose coins | the committee's seats by weight, through an epoch table; the funder's only where it holds every seat | the key's; no roster |
| oracle fees | the committee's | where no fee pool, the key's in steps (6) |

H is real today and needs no new script, but it gives up what LR-15 decided. **Rejected as a recovery; warned of** (5).
Even with the floor at the copies' value, a copy that gathered `SWEEP_MIN` (0.2 KAS, 100 uses) is swept by anyone at any
time, so a sweep can race a pending answer once in 100 uses: today's state of every library with a fee pool, not
changed here.

### The candidates against the dangers

| | Scripts changed | New bytes | (1) a live object | (2) weakened before a lie | (3) only the payer | Fits a block |
|---|---|---|---|---|---|---|
| A whole | none of the 89 | about 650 (e) | **given up** | **given up** | given up for copies others wrote | yes |
| B | none | 21,000 (e) and 30 inputs | **given up** | **given up** | the same | not a reason (LR-10) |
| C as first written (no list) | none | about 700 (e) | holds | a fee factor of 4 to 5.5 and a race on every answer (2) | the same, bounded (4.3) | not checked |
| **C with the list, A's clock, E's terms** | none | about 1,100 (e) | holds | **holds on every path of a lie**; at will, up to 35,476 grams a copy and one race | the same, bounded (4.3) | if 7.2 passes |
| D over C | none | about 500 more (e) | holds | as C | the same; a stranger holds the notice | as C |
| F | all 87 with `release` | 87 x 60 (e) | as C | as C without a list | the same | as C |
| H | none | none | holds | **given up** | the coins are the committee's | as C without a list |

None touches `KpfOrderMatch` or any stack measured tight, but F.

## 4. The recommendation: `KpfLibRecover`

### 4.1 The script, for its builder

`KpfLibRecover(int init_version, byte[32] init_key, int init_wait, int init_floor, int init_given)`. One copy, written
by the genesis; no `release`, so `KpfLibCopy` never copies it and `KpfFeeSweep` never sweeps it.

**State.** Five fields, the version first as every script's; each a push, a number 8 bytes, the key 32. Laid as 1.3
reads `KpfPriceNote`'s two (m: `note.owner_at` 35, `slot.state_at` 2; `KpfLibCopy.sil` 69 for the version's push of 8):

| Field | Push's opcode at | Value at | Bytes |
|---|---|---|---|
| `version` (1) | 1 | 2 to 9 | 8 |
| `key` | 10 | 11 to 42 | 32 |
| `wait` (DAA) | 43 | 44 to 51 | 8 |
| `floor` (sompi) | 52 | 53 to 60 | 8 |
| `given` (sompi) | 61 | 62 to 69 | 8 |
| the code | from 70 | | about 1,030 (e) |

(c) from those two layouts; to be read in the script's own manifest entry (`recover`: `key_at`, `wait_at`, `floor_at`,
`given_at`), which 7.3's first test asserts, as `TKit` reads `owner_at` today. No term moves an offset. The terms are
also in the genesis's payload (5), so `library check` computes the script's address from the pinned code and the terms
and finds its one output, as it finds a fee pool's (`genesis_fee_pool`).

**Constants.** `FLOOR_LEAST` 100,000,000 (1 KAS, or what 7.2 sets); `WAIT_LEAST` 864,000; `WAIT_MOST` 2^32 - 1
(13.6 years, c: 4,294,967,295 / 864,000 / 365); `LOCK_LIMIT` 500,000,000,000 (a lock time at or above it is a time of
day, not a DAA score); `RECOVERABLE`, the root of 2.2; `LEAF` and `NODE`, its two tags.

**`take(byte[24] who, int n, int pl, byte[192] beside, sig s)`**: the key takes one copy down to the floor.

| # | Check, in words | Why |
|---|---|---|
| 1 | `version == 1`; `floor >= FLOOR_LEAST`; `WAIT_LEAST <= wait <= WAIT_MOST`; `given > floor` | terms no genesis can set lower |
| 2 | `s` is `key`'s signature and its last byte is SIGHASH_ALL | the key signs every output, as the family checks it (`KpfBiCloseBoth.sil` 59; LR-7 (b)) |
| 3 | the three places of `who` are one input c; c is an input of the transaction; c is not this input | as `KpfLibCopy.copy` (`KpfLibCopy.sil` 45-50) |
| 4 | `OpInputCovenantId(c) == lib`, lib being this input's id | LR-7 (a): no input under another id, or under none, is c |
| 5 | `OpCovInputCount(lib) == 2` and `OpCovOutputCount(lib) == 2` | nothing else under the id runs beside it (4.2) |
| 6 | `10 <= n <= ` c's signature script's length; rs is its last n bytes; c pays to `P2SH(rs)`; rs begins with the version's ten bytes | c is a script, not an object (`KpfLibCopy.sil` 64-69) |
| 7 | `up(blake2b(rs), pl, beside) == RECOVERABLE`, `pl` 0 to 63 | c is a copy of a script that may be taken (2.2) |
| 8 | `OpTxInputDaaScore(c) + wait < LOCK_LIMIT`, and `tx.daa >= OpTxInputDaaScore(c) + wait` | unspent `wait`: c's last use is the DAA score of the block that accepted it (1.3); CLTV of a computed value, as `KpfFeePay`'s `tx.daa >= until` |
| 9 | `tx.inputs[c].value >= given` | whole: a copy taken once stays below `given` until it gathers `given - floor` again (4.2) |
| 10 | output c pays to c's script, under lib, `value >= tx.inputs[c].value - (given - floor)` | c goes on at its own index (LR-7 (c)), at the floor at the least (with 9) |
| 11 | output self pays to this input's script, under lib, `value >= tx.inputs[self].value` | this copy goes on at its own index |

**`own(sig s)`**: the key takes this copy down to the floor.

| # | Check, in words | Why |
|---|---|---|
| 1 | as `take`'s 1 and 2 | |
| 2 | `OpCovInputCount(lib) == 1` and `OpCovOutputCount(lib) == 1` | alone under the id |
| 3 | `tx.inputs[self].value >= given` | once |
| 4 | output self pays to this input's script, under lib, `value >= tx.inputs[self].value - (given - floor)` | at the floor at the least |

**No wait for `own`** (LR-8): nothing but the key ever spends this copy, so a wait would protect nobody; it would only
hold `own` until `wait` after the last take, since each take writes this copy again. Where the taken coins go is the
key's to sign: the script asks nothing of the other outputs. One copy a transaction, as a sweep.

**What a take carries** (e): `who` 24 bytes, `n` and `pl` 9 each, `beside` 192, the signature 65 and this script (about
1,100); and c's `release(l, k)` with c's script, 2,392 bytes on average for the 53 (c: 126,793 / 53).

**Size.** About 1,100 bytes (e): `KpfLibCopy`'s 1,035 (m) less its loop of eight (about 300), with a signature (about
40), the tree's six levels (about 250, as `KpfBackedExpireLeg`'s `up`), the root (33), the time (about 30) and `own`
(about 150).

### 4.2 Why it takes no object, and no other script's coins

- It names one input at the three places; that input is under the library's id (4.1 row 4), begins as a script begins
  and pays to an address on the list. An object (a position, an anchor, a note, the fee pool) begins with a hash of 32
  bytes and has no place in the tree: it is never named, so its `go` never passes beside this script.
- Two inputs under the id, two outputs. `KpfFeeSweep.sweep` asks three (`KpfFeeSweep.sil` 93), `KpfLibCopy.copy` two in
  and at least three out (`KpfLibCopy.sil` 57-58), `more` one, a price note's `reclaim` none out (`KpfPriceNote.sil`
  33). So no other namer sits beside a take. Beside an operation of the very copy it names (c running its own entry, its
  objects under a registry's id), it takes nothing that operation's least does not already forbid: the operation keeps
  the copy at its input and the fee.
- **Whole** means `given` or more. A copy taken once holds `floor` and what it gathers, below `given`; it is taken
  **again each time it gathers `given - floor`** (4,000 uses at F = 1 KAS): the oracle fees of a library with no fee
  pool, which were nobody's (LR-5). A copy written by `KpfLibCopy` from a taken copy holds less than `given` until the
  same. No part of a bond is ever in a copy it may take (1.1).
- It takes at most `given - floor` a take.

### 4.3 New ways to cheat with numbers

| Way | Bound |
|---|---|
| a creator sets `floor` 1 sompi or `wait` 1 DAA | refused by the script's least; `library check` refuses such a genesis |
| `OpTxInputDaaScore(c) + wait` above the threshold, read as a time of day | `wait <= WAIT_MOST` and the sum held below `LOCK_LIMIT` (4.1 row 8) |
| the key drains a copy before a lie, a liquidation or an answer | none of their copies is on the list (2.1, 2.2) |
| a copy of a script bound to a time shown with a made-up path | a second preimage of blake2b over tagged nodes |
| a genesis with another root, two `KpfLibRecover`, a `given` not the copies' value, or one beside a fee pool | refused by `library check` (5, 6; LR-7 (d)) |
| a copy gathers `given - floor` in fees and stands whole again | the key takes again each time (4.2): only oracle fees, only where there is no fee pool (6) |
| a participant tops a drained copy up to `given` | the key may take `given - floor` of it after `wait`: the tool tops up only below `given` (1.5, 5) |
| a copier copies a whole copy (9 KAS) | the key may take 8 KAS of each new one after `wait`: the tool copies the copy that holds least, from one below `given` where one stands, and warns (2 (3), 5) |
| the key takes a copy a pending transaction at will spends (LR-3) | one rebuild a whole idle copy (4.3 to 4.6 s), on operations at will only; the builders rebuild at once on the take's output and prefer a copy that cannot be taken (5) |
| anyone keeps a copy from being taken (LR-13), by using it once a `wait`, or by spending it when a take shows in the mempool | a use costs the oracle fee and a relay fee, 0.005 to 0.012 KAS for 2.5 to 6 kB (e): about 0.6 to 1.8 KAS a `wait` for the 53 (c: LR-13's 1 to 3 for 88, x 53/88), some 220 to 660 KAS a year at 24 hours (e) against 424 takeable. Nobody's bargain on testnet; at six months a few KAS a year, so a real library's recovery is not assured against a determined party. Acceptable: it keeps today's state |

### 4.4 Sizes and coins

Copies hold what the tool's rule gives (`bilateral_lib_copy_least`, counting `KpfLibRecover`: (n + 2) x 4 x 10^12 /
450,000 sompi, rounded up to a KAS); one copy of each script, a second of `KpfPriceCite`, one of `KpfLibRecover`; no fee
pool (6). Back is what the takes and `own` give, at F.

| Library | Copies | Held | Never taken | Back at F = 1 KAS | Stays | How (c) |
|---|---|---|---|---|---|---|
| **the 89** and `KpfLibRecover` (90 scripts), 9 KAS | 91 | 819 KAS | 35 bound (315 KAS), 2 collectors (18) | **432 KAS** | 387 | 92 x 4 x 10^12 / 450,000 = 8.18 x 10^8 sompi, 9 KAS; 54 x 8 (the 53 and `own`); 315 + 18 + 54 x 1 |
| **the 92** of B.9 and it (93), 9 KAS | 94 | 846 KAS | 37 bound (333), 2 collectors (18) | **440 KAS** | 406 | 95 x 4 x 10^12 / 450,000 = 8.44 x 10^8 sompi, 9 KAS; 55 x 8; 333 + 18 + 55 |
| **the 75** and it (76), `--copies 1`, the default carrier of 10 KAS | 77 | 770 KAS | 31 bound (310), 2 collectors (20) | **396 KAS** | 374 | `tcmds.rs` 579; 44 x 9; 310 + 20 + 44. Only without `--committee` (6) |

| | Value | How |
|---|---|---|
| the 89, F = 0.5 / F = 5 | 459 / 216 KAS back | (c): 54 x 8.5; 54 x 4 |
| the 92, F = 0.5 / F = 5 | 467.5 / 220 KAS back | (c): 55 x 8.5; 55 x 4 |
| the same library without the list (the paper before LR-15) | 712 KAS back of 819 | (c): 89 x 8; the list costs 280 KAS (35 copies x 8) |
| the genesis of the 89 and it | storage 404,444 of 500,000 | (c): 91 x 4,444 |
| the genesis of the 92 and it | storage 417,778 | (c): 94 x 4,444 |
| one `take` | storage about 45,700 grams (e) | c's output at 1 KAS 39,920, this copy at 9 KAS 4,444, the key's 8 KAS 1,250 (a plain output: 10^12 / value), change; about 81,000 once `own` drained this copy (e) |
| `library recover --all` on the 89 | 54 transactions, about 216,000 bytes (e) | the 53 scripts' 126,793 bytes (c) and 54 x about 1,650 (this script and a take's own bytes, e) |
| its fee at 100 sompi a gram | 0.22 to 0.43 KAS (e) | a gram a byte where the relay floor charges the compute mass (`fees.rs` 11-13), two where it charges half the transient mass (LR-14); not settled here |
| its time | 54 rounds, 3 to 4 s each: about 3 minutes (e) | each take writes this script's copy again; the tool's round (15.20) |

## 5. The tool

| Command | What it does |
|---|---|
| `library create --form bilateral [--recover-after DAA --recover-floor KAS [--recover-key KEY]]` | writes `KpfLibRecover` with the terms, and the terms in the payload, in a form of its own (a magic other than the fee pool's `KPF\x02`; the key, `wait`, `floor` and `given`: 56 bytes after it); the key is the funder's where none is said; `given` is the carrier. `--recover-after` and `--recover-floor` both or neither; neither writes no such script. Refused: a wait below 864,000 or above 2^32 - 1; a floor below `FLOOR_LEAST` or not below the carrier; any `--recover-*` with `--committee` (6) |
| `library check` | accepts the 89 (the 92) with or without one `KpfLibRecover`, found at the address its pinned code and the payload's terms give. Refuses: two; one beside a fee pool (6); a `given` other than every copy's value in the genesis; terms below the least (LR-7 (d)). Prints H's line where a fee pool's floor is below the copies' value |
| `library status --lib G --node URL` | one query, as today. The terms: key, `wait` (and in days), `floor`, `given`. For each live copy: its script, its value, its last use (the UTXO's DAA score), its unspent time, and one of "takeable now: X KAS", "takeable from DAA d", "below given: taken again once it holds given", "bound to a time: never taken", "a collector: never taken". The total takeable now and at each later DAA. H's line where it applies |
| `library recover --lib G [--copy NAME \| --all] [--dry]` | one `take` a transaction, signed by the key, the fee from the key's coins, the coins to it; the lock time `OpTxInputDaaScore(c) + wait` and a non-final sequence, as for `KpfFeePay`. Refuses a copy unspent less than `wait`, below `given`, bound to a time or a collector's. `--all` takes each takeable copy in turn and then `own`, at once (LR-8) |
| `library copy` | in a recoverable library: "copies you write from a copy of 9 KAS can be taken down to F by key K after W unspent; the copies of scripts bound to a time never are"; copies the copy that holds least, from one below `given` where one stands (LR-9) |
| every command that enters through a library (`order place`, `offer place`, `bid place`, `position open`, `reserve open`, `offer take`, `buy`, `sell`) | the line below, where the library has `KpfLibRecover` and its `wait` is shorter than the horizon of what the command makes or joins; H's line where a fee pool's floor is below the copies' value |
| `executor run`, every builder | a drained copy is priced as any output; where several copies of a script stand, one that cannot be taken (below `given`, or used within `wait`) first; on a take of the copy a pending transaction spends, rebuilt at once on the take's output (LR-3); topped up only where the transaction would not fit a block, and then to the least that fits and below `given` |

**The horizon.** An order's or an offer's expiry, or 90 days (`IDLE_DAA`, 77,760,000) where it has none; a position
(opened, matched into, taken, bought) has none, so the line is printed for every position.

**The line** (its numbers from the genesis): "This library's copies of 53 scripts can be taken down to 1 KAS each by key
3f2a... after 864,000 DAA (24 h) unspent. The copies of the 34 scripts bound to a time (statements, disputes, answers)
never are. Nothing you hold is locked by it. An operation at will on a drained copy weighs up to 35,476 grams more a
copy; it pays the same at the relay floor, and may wait longer where blocks are full."

**H's line**: "WARNING: this library's fee pool keeps X KAS in a copy, below the Y KAS its copies hold: anyone may sweep
every copy down to X KAS at any time, those of statements, disputes and answers too. A statement, a dispute or an answer
here may weigh up to Z grams more a copy (4 x 10^12 / X less 4 x 10^12 / Y), meet a sweep racing it, and be refused by
--fee-max where the network is busy: raise --fee-max."

Under a rule that takes copies whole (A whole, B), the line would have to be a refusal: "an order of no expiry, or a
position you may leave untouched for W, may be locked for ever", unless `--force`. Under C it is information.

## 6. Anchors, the fee pool, and the collectors' two copies

- **Anchors**: under the registry's id, paid by whoever made the registry, often not the library's key. `KpfLibRecover`
  never takes one (they are objects). To recover them, the anchor's state would carry terms, its hash would change, and
  the five scripts that check it change (`KpfOrderPlace`, `KpfOfferPlaceBilateral`, `KpfBidPlace`, `KpfResOpen`,
  `KpfBackedOpen`). For 4 KAS a bilateral registry: not now.
- **The fee pool (LR-5): no `KpfLibRecover` beside one, refused by the tool, until what the committee loses is
  settled.** Beside a fee pool a take hands the committee's fees to the key: a drained copy (about 1 KAS) is not swept
  until it holds the pool's `floor` and 0.2 KAS (`KpfFeeSweep.sil` 110, 117), so the first 8 KAS of oracle fees after a
  take refill it (4,000 uses of 0.002), and after the next quiet `wait` the key takes them: up to 8 KAS of the
  committee's income a drained copy, each quiet period, for as long as the library lives. And `KpfLibCopy`'s rule that
  no copy keeps the oracle fees back stops holding for copies written from a drained one. The script cannot see a fee
  pool and does not try; the genesis shows it whole, since only a genesis writes one (`KpfFeePool.sil` header). So
  `library create` refuses `--recover-*` with `--committee`, and `library check` refuses a genesis that writes both. A
  library with a fee pool is told: "REFUSED: a library with a fee pool takes no KpfLibRecover: its key would take the
  committee's oracle fees, up to 8 KAS a drained copy each quiet wait (docs/DESIGN-LIBRARY-RECOVERY.md, 6). Not built."
  `library status` of one says "not recoverable: it has a fee pool; what its copies gather above X KAS is swept to the
  committee (fees sweep)". The library of the 75 made with `--committee` recovers nothing until then.
- **A fee pool whose floor is below the copies' value** (H, 3): never written by this tool; `library check`, `library
  status` and every entrance print H's line (5).
- **`KpfFeeSweep` and `KpfFeePay`**: no `release`, so no candidate that keeps their bytes takes their carriers (18 KAS
  a library, c). In a library with no fee pool they can never run. Either give them `release` (two scripts change, some
  60 bytes each, e; `KpfLibCopy` could then copy them, harmless) or leave them out of a library made with no committee
  (the tool's `bilateral_lib_check` and the count's pins; no script). Recommended: leave them out, with the next library.

## 7. What must exist first, and where it rides

### 7.1 The model

In `kpf-protocol`, beside `bilateral_lib_copy_least`, before any script: `recoverable(name)` (yes for the 53, or the
reason of 2.1), the tree of 2.2 built from it, and what a take gives back per copy and in all. Its tests: every name of
`bilateral_lib_names` falls in one class, 34 / 2 / 53 for the 89 and 36 / 2 / 54 for the 92; every script whose copy
keeps a part of a bond (1.1) is bound to a time; the sums of 4.4 (432 and 387 of 819; 440 and 406 of 846; 396 and 374 of
770; 459 and 216 at F = 0.5 and 5); and, once the artifact exists, its root equals `RECOVERABLE`.

### 7.2 The fit table at the engine (LR-4), before any genesis

**What.** One engine test that builds every transaction below with the tool's own builders and reads its three masses
against a block's limits: storage 500,000, compute 500,000, transient 1,000,000 (`fees.rs` 9-11). A drained copy moves
the storage mass alone.

**How a row is set.** Every value the other party (not the sender) chooses, at the least the scripts allow: a ledger
note at `NOTE_MIN` (0.2 KAS); a payment at `PAY_MIN` (0.1 KAS on a bilateral position, 0.2 on a reserve's); a bond at the
least its rate gives; a keeper's fee at the terms' least; `ENDER_PAY` (0.1 KAS); an order's rest at its min fill; an
offer's gift at nothing. The sender's own values at the tool's least. Every copy the transaction spends that may be taken
at `FLOOR_LEAST` and one oracle fee; every other copy at `given`. One payer input and its change at the tool's least.

| Group | Transactions | Copies that may be taken, spent |
|---|---|---|
| a position freed, at will | `KpfBiCloseBoth.close`; `KpfBiHandOver.handOver`; `KpfOfferTakeBilateral.take`; `KpfOfferPlaceBilateral.cancel`, `.refund`; `KpfOrderCancel.cancel`, `.refund`; `KpfBiNet.net` of two legs that cancel whole; `KpfStmtVoid.void` (bilateral and not); `KpfBackedCloseEmpty.close`; `KpfBackedHandOver.handOver`; `KpfOfferTake.take`, `KpfOfferTakePart.take`; `KpfBidHit`, `KpfBidHitPart`, `KpfBidHitOffered` `.hit`; `KpfBidMatch`, `KpfBidMatchPart` `.match`; `KpfOfferCancel.cancel`, `KpfBidCancel.cancel`; `KpfResCallClose.close`, `KpfResCallCloseOneLeg.close` (forms 0, 1, 2); `KpfResCallPay.pay`, `.end`; the eight `KpfResApplyLeft*` `.apply`; `KpfResPayIou.pay`; `KpfResApplyMark`, `-Called` `.apply`; `KpfBackedPayOwed.pay`, `.apply`; `KpfBackedPayVaultNote.pay`; `KpfBackedExpireLeg.expire`; `KpfBackedCancelLeg.cancel`; `KpfResVoidLeft`, `-Option` `.void` | one each (asserted) |
| a cure | `KpfBiDeposit.deposit`, `KpfBackedDeposit.deposit` at a note's least | one each (asserted) |
| a statement answered, bound to a time | `KpfStmtState`, `KpfBiState`, `KpfBackedOpenLeg`, `-Option` `.state`; `KpfStmtDispute` `.dispute`, `.lapse`; `KpfStmtDisputePoint` `.dispute`, `.lapse`, `.dismiss`; the 19 answers (the two-leg one with its two cites); `KpfStmtApply.apply` of each kind, the sale among them; the four voids that race an apply; `KpfPriceWrite.write` and a cite; `KpfPriceWriteExpiry.write`, `KpfResWriteExpiry.price`, `.fallback` | **none** (asserted): today's masses, at the other party's least |

**It asserts**: each row within the three limits at `FLOOR_LEAST`; no row of the third group spends a copy that may be
taken; every builder of the tool is in a row (the test names the builders, and one not covered fails it). **It prints**,
a row each: compute, storage with its copies at `given` and at F, transient, and the least F at which the row fits (c:
F >= 4 x 10^12 / (500,000 less the rest of its storage) less `ORACLE_FEE`).

**What a failure means for the floor.** A row that fits with its copies at `given` and not at `FLOOR_LEAST` raises
`FLOOR_LEAST` to the least whole KAS at which every row fits, before the genesis; where that is above 5 KAS, that row's
script goes on the list of 2.1 instead (the founder's, 8). A row that does not fit even at `given` is a gap of today: it
is reported, and its script goes on the list until it is closed. Either way the constant or the list changes, and with
it the root and the library; a failure never ships as a note.

**Known before it runs** (LR-4): a call close, 300,757 measured (ARCHITECTURE-CLEARING 3198), becomes 336,233 (c: +
35,476): fits, one a block as today. A late end at the least bond, 204,000 to 213,000 (DESIGN-STEP1-HARDENING 275),
becomes up to 248,476 (c): fits; two a block become one. A whole bid fill at 15.21's least, 404,000 under an id with its
copy at 10 KAS (ARCHITECTURE-CLEARING 2772-2776), becomes 439,920 (c: - 4,000 + 39,920), leaving 60,080 for the plain
outputs and the payer, where a payment at `PAY_MIN` 0.1 KAS weighs 100,000: the row most likely to set F, where its least
is another's to choose (it is mostly the bidder's and the leaver's own).

### 7.3 The script at the engine

- The manifest's offsets of 4.1 (`key_at` 11, `wait_at` 44, `floor_at` 53, `given_at` 62), read and asserted.
- `take` after `wait` and not one DAA before; the sum at `LOCK_LIMIT` refused.
- A copy of each of the 53 with its path: taken. A copy of each of the 34, of each collector and of `KpfLibRecover`, with
  any path: refused. An object, an anchor, the fee pool, a note named: refused.
- c under no id, under another id, a P2SH that begins as a script and is under another id (LR-7 (a)); a signature of
  another hash type (LR-7 (b)); c's output or this copy's at another index (LR-7 (c)): each refused.
- A copy below `given`; a second input or output under the id; a wrong key; c's output below the floor or below its input
  less `given - floor`: each refused.
- `own` at once after a take (no wait), once (refused below `given`), with a wrong key refused.
- A taken copy still used by its operation, written back with the fee alone, and to just below `given`.
- An operation at will whose copy is taken first, rebuilt on the take's output and accepted (LR-3).
- `library check`: two `KpfLibRecover`, one beside a fee pool, a `given` other than the copies' value, terms below the
  least, another root: each refused (LR-7 (d)).

### 7.4 The pieces, in order

| | Piece | Green by |
|---|---|---|
| 1 | the model (7.1) | its tests |
| 2 | the fit table (7.2) | every row within the limits at `FLOOR_LEAST` |
| 3 | the source, its pin, its manifest's offsets; `library check` | the artifact pinned; 7.3's first test |
| 4 | the script at the engine (7.3) | its tests |
| 5 | the tool (5) | stories at the command line: create with and without terms; refused with `--committee`; status; recover one, all, own; the entrance line; H's line on a genesis written by hand |
| 6 | one review at the engine of 1 to 5 (one reviewer; 2.1's list, 4.2 and 7.2 first) | its tests |
| 7 | testnet-10, in the library it rides in: a `take` the day after a live run, and one use of the drained copy | what only a node can show (below) |

**What only a node can show**: a take accepted at `OpTxInputDaaScore(c) + wait` and refused a DAA before, with the lock
time and sequence the tool sets (CLTV of a computed value); the DAA score the node reports for a copy's UTXO, as
`library status` reads it; one use of a drained copy at will and its storage mass against 1.5; a take sent while an
operation at will on the same copy waits in the mempool, which of the two lands, and the rebuild's round
(rusty-kaspa's replacement rules on testnet-10 were not read); how long a storage-heavy transaction at the relay floor
waits where blocks are full (live run 35's registry waited five minutes at 1.65 sompi a gram of the mass a block counts).

### 7.5 Where it rides

`KpfLibRecover` changes no other script (1.1) and is compiled last in its library (its root names the others). It rides
in **the next library a change of scripts forces: the library of 92 of SWITCHES B.9 if that is built first**: 93
scripts with it, 94 copies at 9 KAS, 846 KAS, storage 417,778, 440 KAS back at F = 1 (4.4, c). Its pieces 1 to 6 are
green before B.9's piece 5 (the 92 on testnet-10), or the 92 goes without it and it rides in the next: the 94 of B.9's
piece 6, or step 4's (WHOLE Part 5 and "Decided"). No library waits for it. A constant of the script changed later
(`FLOOR_LEAST`, `WAIT_LEAST`, the root) is a library.

## 8. For the founder to decide

1. **Does the next library carry `KpfLibRecover`?** Recommended: **yes, once 7.2 passes**. Yes: one script of about
   1,100 bytes (e), a review at the engine, 9 KAS a library (8 of it back); 432 of 819 KAS back on the 89, 440 of 846 on
   the 92 (c). No: every library made from now on locks 810 KAS or more for good, as today. A recoverable library may
   hold anything of worth as far as recovery goes; what bars worth now is elsewhere (WHOLE "Decided").
2. **A floor, or taken whole ("close")?** Recommended: **a floor, never whole**. The floor: F a copy stays for good (54
   KAS at 1 KAS on the 89, c) and an operation at will on a drained copy weighs up to 35,476 grams more. Whole: gives
   up (1) and (2), any statement blockable by a stranger, any order of no expiry locked (1.4); and no transaction does
   it (B).
3. **N, and testnet's default.** Recommended: **testnet 864,000 DAA (24 hours), and none unless `--recover-after` is
   said; a real library six months (155,520,000 DAA, c) or never.** Short: copies drained between two live runs, whose
   tables say so. Long: busy copies stay full, and nothing comes back for six months.
4. **F, and its least in the script.** Recommended: **least 1 KAS, or what 7.2 sets; testnet 1 KAS; a real library 5
   KAS** (15.21's least for an output under an id). Lower (0.5): 27 KAS more back on the 89 (c) and twice the weight a
   use. Higher (5): 216 KAS back, not 432.
5. **Who recovers.** Recommended: **a key named at the genesis, the funder's where none is said**. Named: a funder may
   use a cold key, and a key lost locks the carrier as today. The funder's alone: simpler, nothing to show.
6. **The list of 2.1.** Decided that the scripts bound to a time are left out (LR-15). Read entry by entry it is 34, not
   about 27: the call closes out, the openings' statements, the apply, four voids, the price writer and the expiry's two
   in. Recommended: **as listed**. Each script moved in keeps 8 KAS a library; each moved out puts its copy in a take's
   race.
7. **Copies others write** (2 (3)). Recommended: **accept, with the tool's warning and its choice of a copy below
   `given`**. The other way changes `KpfLibCopy` to write new copies at the floor, and loses the rule that keeps a fee
   pool's sweep whole on every copy.
8. **The collectors in a library with no fee pool** (6). Recommended: **left out**, by the tool alone: 18 KAS a library.
9. **`KpfLibRecover` beside a fee pool** (6). Recommended: **refused, until what the committee loses is settled**.
   Refused: a library with a committee recovers nothing. Allowed: the committee loses up to 8 KAS of fees a drained
   copy each quiet `wait`.
10. **A fee pool whose floor is below the copies' value** (H). Recommended: **H's line on every entrance and in `library
    check`, not a refusal**. A line: a participant may enter such a library knowing it. A refusal: no library made by
    another tool with such a floor can be used from this one.

## Not known

- `KpfLibRecover` is not written. Its bytes, its stack and its script units are estimates; the offsets of 4.1 are
  computed from `KpfPriceNote`'s and the version's layouts and are to be read in its artifact.
- That `tx.daa >= OpTxInputDaaScore(c) + wait` compiles to one lock-time check of a computed value, as `KpfFeePay`'s
  `tx.daa >= until` does, and that the tool sets the lock time and a non-final sequence for it, as it does for that one.
- The fit table of 7.2 has not been run. The storage masses of 1.5 count the copy's output alone; KIP-9's term of the
  inputs and of the other outputs was not recomputed for each operation.
- Whether the relay floor charges the compute mass alone (`fees.rs` 11-13) or half the transient mass where it is
  larger (LR-14): 4.4 gives both.
- B's bytes per input and the naming script's size were not read; B is rejected without them.
- Whether the 87 identical `release` sources compile to identical bytes: compared as source, not as artifacts.
- The default build's `library create` writes two copies of each of the 75 at 10 KAS where nothing is said (`tcmds.rs`
  578-579): 150 outputs under the id, 600,000 grams (c: 150 x 4 x 10^12 / 10^9), above a block's 500,000; the tool's
  own least for two copies is 14 KAS (c: `lib_copy_least(2)`). Not run here; 4.4's row of the 75 is at `--copies 1`.
- Which libraries stand on testnet-10, whether any has a fee pool, and how many copies `KpfLibCopy` added to them: no
  node was asked. 1.6 holds for every library made by this repo's scripts at any commit read, whatever their count.
- rusty-kaspa's mempool replacement rules and standard-mass limit on testnet-10 (LR-3's race and its rebuild).
- Whether a node's fee estimate prices a transaction whose storage is its largest mass as STEP3 says: measured for one
  registry of live run 35 only.

## Read against the code (3 December 2026; one reviewer; by reading at `54fce3f`, nothing compiled or run)

**What follows from it (the writer's choices after the review; the founder's to change):**

- **`KpfLibRecover` is built after six changes to this paper**, with the next library a change of scripts forces. No way
  was found to take or redirect another's coins with it as specified.
- **Danger (2) is not held off as section 2 says.** A drained copy costs its user fee and, where the key races a take
  against a pending statement, dispute or answer, time: up to about 14 s of a dispute period of 60 s (LR-1 to LR-3).
  So: the copies of the scripts bound to a time (about 27: the statements', disputes' and answers') are not
  recoverable (LR-15: 216 KAS less comes back, about 496 of 712), and the tool's fee cap is computed with copies at
  their full value.
- **Before the genesis, a table at the engine** of every transaction that frees a position or answers a statement,
  with the other party's smallest values and all its copies at the floor (LR-4).
- **No recover beside a fee pool** until what the committee loses is settled (LR-5); and the tool warns where a
  library's fee pool has a floor below its copies' value, which gives a recovery with no new script today (LR-6).
- The four lines the specification left implied are written out and tested (LR-7); the recover's own copy skips the
  wait or the timeline is corrected (LR-8).

Reviewer: one, independent. Read only: the paper from the working tree; every script, tool source and doc at `54fce3f`
(`git show` / `git grep`; no script changed since the paper's `344ada3`). Nothing compiled, run, or asked of a node.
Script sizes were summed from the two pinned manifests' `script_len` (no artifact printed).

### What holds (verified by reading)

- **4.2's core argument holds.** `KpfObject.go` (KpfObject.sil 25-50) lets any input under `LIB` whose signature script
  begins with `0x18` and names it spend an object; so safety rests on every script under the id answering for what it
  names. `KpfLibRecover` as specified names one input c at all three places and asks c to begin with the ten bytes of a
  script (`0x6b 0x08` + 1, as KpfLibCopy.sil 69). No object, anchor, fee pool or price note begins so (KpfObject,
  KpfFeePool, KpfPriceNote carry a 32-byte hash from byte 2). So no object's `go` or the fee pool's `go` ever passes
  beside it.
- **The count rule (two in, two out under the id) separates it from every other namer.** `KpfFeeSweep.sweep` asks 3
  (KpfFeeSweep.sil 93), `KpfLibCopy.copy` 2 with itself and its copy (KpfLibCopy.sil 57), `more` 1; a price note's
  `reclaim` asks no output under the id at all (KpfPriceNote.sil 33). So none can sit beside a `take`. Beside c's own
  operation (the 87 ask only in == out under the id) a take is harmless: the operation already holds c to its input
  and the fee. I found no way to place it beside an object, beside two things, or to mint under the id.
- **The clock.** `OpTxInputDaaScore(c)` is c's last spend (every entry of the 87 re-writes the copy; KpfLibCopy.copy
  re-writes the copied input). `tx.daa >= x` is CLTV: a lower bound; a transaction cannot claim a time ahead (it is
  not final before its lock time). `OpTxInputDaaScore` of another input is already used (KpfBackedDeposit.sil 119, 123).
- **The floor is a real invariant**: c.in >= given and c.out >= c.in - (given - floor) give c.out >= floor whatever
  the terms; a `given` set low only splits the take into several.
- **Numbers verified**: the 87 `release` bodies are the same seven lines (each line occurs exactly 87 times among the
  92 top-level sources; the five without are KpfFeePay, KpfFeePool, KpfFeeSweep, KpfObject, KpfPriceNote). Exactly four
  scripts take `CITE_SPK` (KpfBiAnswerPrice, KpfResAnswerPrice, KpfStmtAnswerPrice, KpfStmtAnswerWithdrawTwoLegs);
  KpfFeePay, KpfPriceWrite, KpfPriceWriteExpiry pin the epoch table's template; no constructor parameter or long hex
  constant names KpfFeeSweep, KpfFeePay or KpfLibCopy (the two 32-byte constants are `BURN` in KpfStmtVoid and
  KpfStmtDisputePoint). Scripts' bytes: the 75 sum to 195,246, the 14 to 25,233: 220,479, average 2,477; 386 to 12,629;
  221,409 = 220,479 + 3,391 - 386 - 2,075 (KpfFeePay). 819 = 91 x 9; 712 = 89 x 8 (87 with `release`, the second
  cite, and `own`); 107 = 89 x 1 + 2 x 9; 756.5, 356, 864/752, 44.5, 155,520,000: all right. The 1.5 table is right
  per copy (4 x 10^12 / value; `bilateral_lib_copy_least`, bilateral_build.rs 57-61). The bond parts in copies are at
  KpfStmtVoidWrongKind.sil 139 and KpfBackedAnswerTokenOut.sil 139 and 361, as cited.
- **1.6** holds for every library this repo's commands made: `lib_genesis` and `bilateral_lib_genesis` write the fee
  pool's floor equal to the copies' value (thin_build.rs 129, bilateral_build.rs 85), and a bilateral genesis passes no
  committee (`lib_cmd`). But see LR-6 and LR-12 for what `lib_check` itself accepts and for the fees.

### Findings

#### LR-1 (medium) "At most 35,476 grams more" is per copy; a transaction uses up to three

0.4, 2(2), 3's table and 4.3's last row bound the creator's worst at 35,476 grams. `KpfStmtAnswerWithdrawTwoLegs`
reads two copies of `KpfPriceCite` at places 1 and 2 of `who` (KpfStmtAnswerWithdrawTwoLegs.sil 24-25, 83, 166, 173),
and `lib_check` requires the second cite for it (thin_build.rs, "a withdrawal on a position of two legs ... answered
with two citations"). Every price answer uses two copies (the answer and one cite). With all at F = 1 KAS: a price
answer +70,952, the two-leg withdrawal answer +106,428 grams. Still far below 500,000 for the measured sizes (a price
answer 8,939, STEP2-LEGS 531), but the headline is wrong by 3x and so is the tool's line in 5.
**Change**: state the bound per copy and per transaction (k copies x 35,476; k <= 3 in the 89, the two-leg answer);
the tool's line: "... up to 35,476 grams more a copy; an answer with citations uses up to three".

#### LR-2 (medium) The fee is not only a fee: the tool's own cap refuses the honest answer earlier

A time-bound transaction pays the estimate on the mass a block counts, max(compute, storage, transient/2), never below
100 sompi a gram, and `--fee-max` (1 KAS where not said; only a larger `--fee-max` lifts it, review T35-6: fees.rs
18-19, 47) refuses above it. A dispute today is priced on its transient mass (3,658 bytes: about 7,300 grams; storage
4,607, DESIGN-STATEMENT-HARDENING 261); drained, its storage is about 40,100 (x5.5). A price answer (8,552 bytes:
about 17,100 grams) becomes about 79,900 with two copies drained (x4.7). The two-leg answer (about 14 kB with its two
cites (e): about 28,000) becomes about 120,000 (e) (x4.3). So the default cap refuses a dispute above about 2,500
sompi a gram (today 13,700), a price answer above about 1,250 (today 5,800), the two-leg answer above about 850 (e)
(today about 3,500). Ten times the floor already sends the two-leg answer to a refusal in a drained library. The
creator does not make the congestion, so this is not a freeze; but the paper's "a fee, never lost time" and 1.5's
"0.35 KAS at 1,000 sompi a gram" hide that the tool turns the fee into a refusal.
**Change**: give the factor (4 to 5.5x on the fee of a dispute or an answer), and in a recoverable library let the
tool's cap for a dispute, an answer and a statement be computed on the mass with its copies at `given` (or say the
user must raise `--fee-max`); the loop's defaults likewise.

#### LR-3 (medium) A take races a pending time-bound transaction: "never lost time" is false

A `take` is a free, objectless spend of a whole idle copy (key signature only). When the honest side's statement,
dispute or answer is in the mempool spending that copy, the key sends a take of the same copy (a replacement at a
higher feerate, or another node / a parallel block). If the take is accepted, the honest transaction is gone and is
rebuilt on the take's output: one round (4.3 to 4.6 s a command, ARCHITECTURE-CLEARING 15.20), and a statement needs a
new grid time (10 s). Each whole copy can be raced once (after it, the copy is below `given`); an answer with two cites
offers three collisions (answer, cite, cite): about 14 s of a 60 s window (e). Today the same collision costs a
stranger a real use (an operation with objects, or `KpfLibCopy.copy` and 9 KAS a new copy). A copy below `given`, or
used within the last `wait`, cannot be taken, so the race exists only on whole idle copies, i.e. exactly the quiet
library and the answer scripts of 2(2).
**Change**: add the row to 4.3 ("the key takes a copy a pending answer spends: one rebuild a whole copy, at most three
an answer"); in 5, every builder of a time-bound transaction rebuilds at once on the take's output (chained in the
mempool), and prefers a copy that cannot be taken when one exists; in 7.2 a test of an answer whose copy is taken
first and is then sent on the drained copy; in 7.5 the same on a node.

#### LR-4 (medium) The fit check is a precondition, not a "not known"

The paper's safety rests on "(1) holds": no operation stops fitting a block. It was not checked one by one. Measured
or tabulated today, with a copy at 1 KAS (+35,476 each copy): a call close 282,596 to 300,757
(ARCHITECTURE-CLEARING 3198) to 336,233, one a block, still one; a late end or dismiss at the least bond 204,000 to
213,000 (DESIGN-STEP1-HARDENING 275) to 248,476, two a block becomes one where its partner also uses a drained copy; a
statement applied that writes a 0.2 KAS note, up to 237,000 (15.20 row 7), to 272,476: two a block becomes one. At the
scripts' least, 15.21 (ARCHITECTURE-CLEARING 2772-2776) counts an offer, a close applied of one leg and a whole bid fill
at 404,000 with the copy at 10 KAS, outputs under an id alone: 440,000 drained, leaving 60,000 for plain outputs and
the payer, where a plain payment at `PAY_MIN` 0.1 KAS weighs 100,000. Most of those leasts are the sender's own choice
(the tool refuses below 5 KAS), but where a counterparty or a keeper chooses a least that another must spend (a note of
0.2 KAS a keeper writes, a payment of `PAY_MIN`, a bond of 0.2), a drain can push a transaction that fits today over
500,000: that is (1) given up through the back door, and it would be the creator's choice.
**Change**: before the genesis (7.2), a table at the engine of every transaction that frees a position or answers a
statement, at the least each script allows for what the OTHER party controls, with every copy it uses at F, each
<= 500,000 storage (and the multi-copy ones of LR-1); 0.1 and 8.6 conditional on it.

#### LR-5 (medium) Beside a fee pool, the key takes the committee's fees; "once" and "never" are wrong

`KpfFeeSweep` leaves exactly `floor` and needs at least 0.2 KAS above it (KpfFeeSweep.sil 110, 117). After a take a copy
holds about 1 KAS; it cannot be swept until it holds 9.2. So the first 8 KAS of oracle fees after a drain (4,000 uses
of the committee's 0.002) refill the deposit, and the next time the copy stands idle `wait` at `given` the key takes
them. Each drained copy diverts 8 KAS of committee income per quiet period, for as long as the library lives; and
KpfLibCopy's own rule ("no copy keeps the oracle fees back", KpfLibCopy.sil header) stops holding for copies written
from a drained one. In a library with no fee pool the same mechanism makes the key the collector of every oracle fee
and of the bonds' parts (KpfStmtVoidWrongKind 139, KpfBackedAnswerTokenOut 139/361) in 8 KAS steps, every 4,000
uses, not "once" (4.3 row 3); 4.2's "the oracle fees and the bonds' parts stay in the copy" and "the key never takes
it" (copies written from a taken copy) hold only until the copy gathers `given` again. No user loses more than today
(those coins were locked for good), but the committee does, and section 6 says it only "waits". The paper's section 7
puts the recover in step 4's library, the reserve-backed form, which is the one with a committee.
**Change**: the tool refuses `--recover-*` with `--committee` (one line in 5 and 6), or 6 says the committee loses up to
8 KAS of fees a copy each quiet `wait`; 4.2 and 4.3 say "again each time a copy gathers `given`".

#### LR-6 (medium) A candidate was missed: the existing sweep with a low floor; and `lib_check` already accepts it

`lib_check` refuses a copy holding LESS than the fee pool's floor (thin_build.rs 173-174, bilateral_build.rs 117-118)
and a floor below 1 KAS (`genesis_fee_pool`, thin_build.rs 199), but not a floor below the copies' value. A genesis
with copies at 9 KAS and a fee pool whose floor is 1 KAS passes it; then anyone sweeps every copy to 1 KAS at once (8
KAS a copy, 1/20 to the sender), and `KpfFeePay` pays the pool to the committee's seats; a committee of one seat (the
funder's) is paid everything (REVIEW-T1b, "a ticket of one seat ... pays that seat everything"). So "a floor, never
whole" already exists with no new script and no new review of a script under the id: candidate H, recovery to F with
no wait, the coins to the roster. By the paper's own argument ("the floor, not the wait, is the defence"), H is as safe
as C. C's real advantages are elsewhere and should be said: the coins go to a key without a roster and an epoch table;
a busy library's copies stay full under C, while under H every copy is at F for good and every use pays LR-1/LR-2;
fees stay a committee's under H. Also: a library made by someone else with such a floor is a drained library today,
with no warning to whoever enters it.
**Change**: add H to section 3 with that comparison; in 5, the entry warning also fires where a genesis's fee pool floor
is below its copies' value ("copies can be swept to F at any time by anyone").

#### LR-7 (low) Lines the script must have, written out

The safety of 4.2 is a count argument; the spec should not leave its pieces implied. (a) `OpInputCovenantId(c) ==
lib`, as KpfLibCopy.sil 56 and KpfFeeSweep.sil 102 write it: without it, the only thing stopping a take from writing
a non-library input c under the id with its own script (a script that names objects, i.e. every object of the
library) is that no other input under the id can be spent beside the take writing two outputs; I found none today
(a price note's `reclaim` asks no output under the id, the fee pool needs a namer), but that is one future entry away.
(b) The signature's last byte is SIGHASH_ALL, as the family checks it (e.g. KpfBiCloseBoth.sil 59). (c) c's output
at index c and this copy's at index self. (d) `library check`: exactly one `KpfLibRecover` copy, `given` equal to the
genesis value of the copies (`--carrier` sets it, bilateral_cmds.rs 419), terms at or above the least.
**Change**: four lines in 4.1's table; tests in 7.2: c under no id, under another id, a script-like P2SH; a signature
of another hash type; two recover copies in a genesis refused by `library check`.

#### LR-8 (low) `own` cannot end `recover --all`

Each `take` re-writes `KpfLibRecover`'s own copy ("this copy goes on ... holding no less"), so its
`OpTxInputDaaScore` is the last take. `own` asks it unspent `wait`: 24 h after the last take on testnet, six months on a
real library, and every later take restarts it. 4.4 and 5 ("`own` last", 89 transactions in about 5 minutes) are
wrong. **Change**: `own` asks no wait (nothing but the key ever uses that copy), or say `own` comes `wait` after the
last take.

#### LR-9 (low) Copies others write: no one is worse off than today, but the key gains and holds the lever

Under C a copier of a whole copy must put at least 9 KAS in each new copy (KpfLibCopy.sil, "each holds at least what
the copied input holds"); the key takes 8 of each spare that idles `wait` (24 h: a weekend). Today those 9 KAS are
locked for good, so the copier loses nothing more; but the key gains, and decides whether any cheap (drained) source of
that script exists. **Change**: say it so in 2(3) and 8.7; the `library copy` line should add "or write from a copy
below `given` where one stands".

#### LR-10 (low) B's "does not fit a block" rests on numbers that move

B can take only the 88 copies with `release` (not KpfFeeSweep's or KpfFeePay's): 221,409 script bytes, not 223,870.
Thirty naming inputs at 820 bytes (24,600) are the estimate's swing: a naming script near `KpfFeeSweep`'s 386 bytes
gives about 240,000 bytes, a transient mass of about 960,000, under the limit. B is rightly rejected on (1) and (2) and
on storage (copies kept at F: 88 x 39,920 = 3.5 M, so only whole), which the paper also says.
**Change**: drop "does not fit a block" as a reason, or mark it fragile.

#### LR-11 (low) 1.5 advises the pump 4.3 forbids

1.5: "the answering transaction may itself write the copy back at 9 KAS from its payer's coins ... 8 KAS of the
answerer's coins parked in the copy". At `given` that copy is whole again and the key takes the 8 KAS after `wait`
(4.3 row 4). **Change**: "to just below `given` (8.99999999 KAS weighs the same), and those coins are nobody's for good".

#### LR-12 (low) 1.6: "Their oracle fees stay too" is false for testnet libraries with a fee pool

The library of live run 28 had a fee pool (LIVE-28.md 6), as did live run 4's (LIVE-4.md 586, 597: a copy swept, 1.1419
KAS to the pool). Their carriers stay; their fees move. **Change**: "Their carriers stay; their oracle fees stay where
there is no fee pool."

#### LR-13 (low) Griefing and front-running, computed

Anyone keeps a copy unrecoverable by using it once a `wait`, or more cheaply by watching the mempool and using it only
when a take appears (a conflicting spend). A use costs the oracle fee and a relay fee at about two grams a byte of
transient mass (0.005 to 0.012 KAS for 2.5 to 6 kB), more where the script needs a set-up (an answer needs a position,
a statement and a dispute of one's own: about 0.03 KAS (e)). All 88: about 1 to 3 KAS a `wait` (e). At 24 h that is
some 400 to 1,000 KAS a year against 704 KAS held: nobody's bargain. At six months it is a few KAS a year: a real
library's recovery is not assured against a determined party. Acceptable (it keeps today's state), but say it.

#### LR-14 (low) `recover --all` costs about twice 4.4's figure

The relay floor charges max(compute, transient/2), and transient is four grams a byte: about two grams a byte for a
take. 315,000 bytes is about 0.63 KAS at 100 sompi a gram, not 0.32.

#### LR-15 (low, an option for the founder) Leave the time-bound scripts whole

LR-2 and LR-3 fall on the scripts bound to 60 s or 10 s: the two statements, the two disputes, the 19 answers, the two
cite copies, the two call closes: about 27 copies. A list of their addresses (the same in every library,
`bilateral_script_spk`) in the recover's terms or source, refused by `take`, removes the race and the fee factor from
every lie's path for 216 KAS (27 x 8) less back a library (about 496 of 712). Worth it for a real library; optional on
testnet.

### Verdict

**Build after these changes**:

1. LR-1, LR-2, LR-3: restate danger (2) (per copy, up to three a transaction; the 4 to 5.5x fee factor and the tool's
   cap; one race a whole copy), and the tool's warning, cap and rebuild-on-take.
2. LR-4: the engine table of every freeing or answering transaction at the other party's least with its copies at F,
   each <= 500,000, before the genesis; 0.1 and 8.6 conditional on it.
3. LR-5: no `KpfLibRecover` beside a fee pool (or say what the committee loses); fix "once"/"never".
4. LR-6: add candidate H and the comparison; warn on a fee pool floor below the copies' value.
5. LR-7: the four explicit lines and their tests.
6. LR-8: `own` without a wait (or the paper's timeline corrected).

The low findings LR-9 to LR-14 are wording and numbers; LR-15 is the founder's choice.

Verified only by reading (nothing compiled or run): the scripts' entry rules and counts, the constructors and
constants, the manifests' sizes, `lib_check`, the genesis builders, `fees.rs`'s cap. Estimates marked (e) are mine.
Not checked: rusty-kaspa's mempool replacement rules and standard-mass limit on testnet-10; the KIP-9 input-side term
of each transaction (it only lowers the per-copy figure); the exact byte size of the two-leg answer.
