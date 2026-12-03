# What a library holds, given back: a rule for its copies (on paper)

Status: on paper; read by no reviewer; nothing built, compiled or run; no node asked. Read against the committed state
`344ada3`; the working tree was not read. It answers two words of the founder: earlier, "a library that has not moved
for six months could give its coins back and close", and on 3 December 2026, "for now, a library that is not used may
be made recoverable after 24 hours". WHOLE is `DESIGN-WHOLE.md`, STEP3 `DESIGN-STEP3-OFFERED.md`, SWITCHES
`DESIGN-SWITCHES.md`, 15.20 and 15.21 are `ARCHITECTURE-CLEARING.md`'s. Numbers are marked (m) measured or read at
`344ada3`, with where; (c) computed, with how; (e) estimated. Time is DAA at ten a second (testnet-10): a day is 864,000.
The new script's name follows `NAMING-AUDIT.md` 10 and is proposed, not fixed. "Carrier" is what a copy holds (GLOSSARY).

## 0. In short

1. **Nothing of the libraries standing on testnet-10 can be recovered** (1.6). Their scripts have no way out for it.
2. The floor a sweep leaves in a copy is in `KpfFeeSweep` alone. The `release` of the 87 scripts that have one is the
   same seven lines and asks only that another input under the library's id names the copy. No script holds a hash or
   an address of `KpfFeeSweep`, `KpfFeePay` or `KpfLibCopy`. So **a script added beside them changes no byte of the
   89**. It still needs a genesis: no script writes a new kind of script under an id.
3. **No script can know that no object of a library lives.** A library idle for six months may hold a position nobody
   touched or an order of no expiry. The last copy of a script taken locks every object that needs that script.
   So no copy is ever taken whole.
4. **Every operation writes its copy back at least as large as it was, with the oracle fee.** A copy that holds
   little is still used: the transaction pays its storage mass, or writes the copy back larger from its own coins.
   With a floor of 1 KAS the creator's worst before a lie is a fee (at most 35,476 grams more), never lost time.
5. Recommended: **`KpfLibRecover`, one script more in the next library**. After a copy stood unspent N DAA, the key
   named at the genesis takes it down to a floor F, never lower; the copy goes on. N, F and the key are the library's
   terms, in that script's state, written at the genesis. In the script: F at least 1 KAS, N at least 864,000.
6. Testnet: N = 864,000 (24 hours), F = 1 KAS: **712 of 819 KAS back a library (c)**. A real library: none, or six
   months and 5 KAS. The founder's "close" (everything back) is not offered: it gives up danger (1).

## 1. What holds today

### 1.1 How a copy goes on

| Entry | What it asks of the copy's output | Read in |
|---|---|---|
| an operation (`goesOn` and its kin) | the same script and id; **at least** its input and `ORACLE_FEE` (0.002 KAS); two scripts add a part of a bond (`KpfStmtVoidWrongKind` 139, `KpfBackedAnswerTokenOut` 139, 361) | e.g. `KpfBiState.sil` 110 to 117 |
| `KpfLibCopy.copy`, `.more` | the copy: at least what it held; each new copy at least what the copied input holds; 1 to 8 a transaction | `KpfLibCopy.sil` |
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
The cost is the genesis: `KpfLibCopy` copies only an input that is already a copy under the id (15.20).

### 1.2 What a library holds, and whose it is

| | Count | Holds | Read in |
|---|---|---|---|
| copies: the 89 and a second `KpfPriceCite` | 90 | 9 KAS each: **810 KAS** (c: 90 x 9) | `bilateral_lib_copy_least`: (89 + 2) x 4 x 10^12 / 450,000 = 8.09 x 10^8 sompi, rounded up |
| the genesis | one transaction | 8,096 bytes; storage mass 400,002 of 500,000 at 9 KAS | (m) at the engine, `offer_library`: STEP3 "As built, part A" |
| a fee pool | none | `library create --form bilateral` passes no committee; the oracle fees stay in the copies for good | `bilateral_cmds.rs` `lib_cmd` |
| a bilateral registry's anchors (its own id) | 4 where none is said | 1 KAS each (`ANCHOR_VALUE_MIN`); a reserve-backed registry's 5 KAS | `lib_cmd`; `tcmds.rs` `registry_create_cmd` |
| the scripts' bytes, carried by every spend of a copy | 220,479 for the 89 | 386 (`KpfFeeSweep`) to 12,629 (`KpfResApplyLeftManyOptionCalled`); 2,477 on average | (c) the two manifests' `script_len` |

The copies were paid by the genesis's funder; copies written later by `KpfLibCopy`, by whoever wrote them. Copies also
gather what is not the funder's: oracle fees (0.002 KAS a use) and, in two scripts, part of a lapsed bond.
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
object: a script's redeem script begins with `0x6b 0x08` and the 8 bytes of 1; an object's carries a hash of 32 bytes
from byte 2, its state.

**Terms without a source a library.** A state field is written per library into one compiled artifact today:
`KpfObject` (its state hash at byte 2; `LIB`, a constant, at 87), `KpfFeePool` (state at 2), `KpfPriceNote` (state at
2, its writer at 35); the tool writes the values (`thin_artifacts.rs` `TKit`). A number of state is a push of 8 bytes,
whatever its value, so a number term keeps every offset. So a library's terms can sit in one script's state, from one
source, as a price note's writer does.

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

The fee columns apply only where a transaction is priced on the mass a block counts (the transactions bound to a time:
statements, disputes, answers, voids; STEP3 "The fee of a transaction bound to a time") and storage is its largest mass.
At the relay floor storage mass is not priced (rusty-kaspa v2.1.0 `check_transaction_standard.rs`). 1,000 sompi a gram
is ten times the floor (e). **And no answer needs a top-up first**: the scripts ask a least, so the answering transaction
may itself write the copy back at 9 KAS from its payer's coins, at today's 4,444 grams. A copy at 1 KAS costs a time-bound
answer at most 0.035 KAS at the floor's rate, or 8 KAS of the answerer's coins parked in the copy.

### 1.6 The libraries on testnet-10

**Nothing can be recovered from them** (read): every entry of a copy writes it back no smaller; `release` passes beside
`KpfFeeSweep`, which needs a fee pool (the bilateral genesis writes none, and none is written after it) and leaves
`floor`, the genesis's value, or beside `KpfLibCopy`, which leaves the copy no smaller. Their oracle fees stay too.

## 2. The three dangers, settled first

**(1) Locking a live object.** Any rule that takes a copy whole gives it up: no script can see the objects (1.3), and a
library idle for N may hold objects idle for N (a bilateral position has no periodic operation; an order of no expiry
waits 90 days for its refund). A rule that only takes a copy down to a floor keeps every script in the library and
every operation possible: it holds.

**(2) The creator weakening a copy before a lie or a liquidation.** The idle clock does not help: an answer script is
idle for days in a quiet library, so its copy is takeable exactly when a lie comes. What helps is the floor. Taken
whole, the answer cannot be written and the honest side loses its bond or its exit. Taken down to F, the answer lands
in the same transaction as before, at a fee bounded by 1.5 (35,476 grams at F = 1 KAS). **The floor, not the wait,
is the defence**, and it must be in the script, not in the creator's terms.

**(3) Anybody but who paid taking it.** The script cannot tell who wrote a copy. A copy written by `KpfLibCopy` from a
copy at its genesis value holds that value and carries the same script and terms: the recovering key can take it.
Every candidate below gives this up for such copies; 4.3 bounds it, the tool warns (5).

## 3. The candidates

### A. Per copy, after N unspent

A script beside `KpfFeeSweep` names one copy; the copy runs its `release`; the script asks
`tx.daa >= OpTxInputDaaScore(c) + N` and the named key's signature. **Whole**: gives up (1) and (2) for every object
that needs the script. **Down to a floor**: this is C with A's clock, the recommendation (4).

### B. Library-wide: every copy at once

| One transaction spending the 90 copies | Bytes and mass | Of a block |
|---|---|---|
| the copies' scripts, carried | 223,870 (c: 220,479 + the second `KpfPriceCite`, 3,391) | |
| naming inputs: `release` lets a copy go beside an input naming it at one of three places | 30 inputs of the naming script, some 700 bytes each (e) | |
| the transaction | about 254,000 bytes (e: 90 x 58 of each input's own bytes, 30 x 820) | |
| transient mass (four a byte) | about 1,015,000 (e) | **above 1,000,000: no block takes it** |
| compute mass (a gram a byte, scripts' units aside) | about 254,000 (e) | 51 % |
| storage mass, copies kept at 1 KAS | 3,592,800 (c: 90 x 39,920) | seven blocks: so B can only take copies whole |

The library of 94 (SWITCHES E.2) is some 14,300 bytes larger (SWITCHES, e). A chain of transactions cannot be all or
nothing: each stands alone, and a copy may be used between two of them. And "every copy idle" proves nothing about
objects, nor counts the copies `KpfLibCopy` wrote. **B gives up (1) and (2), and does not fit a block.** Rejected.

### C. Down to a floor, never taken whole

The copy goes on with its script and the id, holding F or more; everything else is A's. Today's top-ups, read:

| A copy holds | Used, written back with the fee alone | Written back at 9 KAS in the same use | Alone, through `KpfLibCopy.copy` (k = 1) |
|---|---|---|---|
| 0.2 KAS | 198,020 grams for the copy | 4,444; the payer puts 8.8 KAS in | one copy more (at least 0.2 KAS; at 9 KAS, 13,333 in all, c: three outputs at 9 KAS) and 9 KAS parked in it |
| 1 KAS | 39,920 | 4,444; 8 KAS in | the same, 9 KAS parked |

No entry today adds to a copy without writing another copy: `KpfLibCopy.copy` asks k of 1 to 8. A pure top-up would be
`k = 0` (one constant of `KpfLibCopy`); none is needed when F is at least 1 KAS. Under C **(1) holds; (2) is a fee
bounded by F; (3) as above**. What stays: F a copy, and the two collectors' whole carriers (6).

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

### The candidates against the dangers

| | Scripts changed | New bytes | (1) a live object | (2) weakened before a lie | (3) only the payer | Fits a block |
|---|---|---|---|---|---|---|
| A whole | none of the 89 | about 650 (e) | **given up** | **given up** | given up for copies others wrote | yes |
| B | none | 21,000 (e) and 30 inputs | **given up** | **given up** | the same | **no** |
| C on A's clock, E's terms | none | about 700 (e) | holds | a fee, at most 35,476 grams a use | the same, bounded (4.3) | yes |
| D over C | none | about 1,200 (e) | holds | as C | the same; a stranger holds the notice | yes |
| F | all 87 with `release` | 87 x 60 (e) | as C | as C | the same | yes |

None touches `KpfOrderMatch` or any stack measured tight, but F.

## 4. The recommendation: `KpfLibRecover`

### 4.1 The script

`KpfLibRecover(int init_version, byte[32] init_key, int init_wait, int init_floor, int init_given)`: five fields of
state, the version first as every script's. One copy, written by the genesis; no `release`, so it is never copied
(as `KpfFeeSweep`). Constants: `FLOOR_LEAST` 100,000,000 (1 KAS), `WAIT_LEAST` 864,000, `WAIT_MOST` 2^32 - 1.

| Entry | Who | Asks |
|---|---|---|
| `take(who, n, s)` | `key` signs (s) | the three places of `who` name one input c, not this one; c and this input are all that is under the id, in and out (two and two); c is a script: the last n bytes of its signature script hash to what it pays to and begin with the version's ten bytes; **unspent**: `tx.daa >= OpTxInputDaaScore(c) + wait`, the sum below the lock time's threshold; **whole**: c holds at least `given`; c goes on with its script and the id, holding at least what it held less `given - floor`; this copy goes on with its script and the id, holding no less |
| `own(s)` | `key` signs | this input alone under the id, one out; unspent `wait` (`OpTxInputDaaScore` of itself); whole; it goes on holding at least what it held less `given - floor` |
| both | | `version == 1`; `floor >= FLOOR_LEAST`; `wait >= WAIT_LEAST`, `wait <= WAIT_MOST`; `given > floor` |

Where the taken coins go is the key's to sign: the script asks nothing of the other outputs. One copy a transaction,
as a sweep (three would fit the three places: one choice for the review).

### 4.2 Why it takes no object, and no other script's coins

- It names one input at the three places, and that input begins as a script begins. An object (a position, an anchor,
  a note, the fee pool) begins with a hash of 32 bytes: it is never named, so its `go` never passes beside this script.
- Two inputs under the id, so no operation that spends a note or the fee pool runs beside it. Beside an operation of
  the very copy it names (c running its own entry, its objects under the registry's id), it takes nothing that
  operation's least does not already forbid: the operation keeps the copy at its input and the fee.
- **Whole** means `given` or more. A copy taken once holds `floor` and what it gathered, below `given`: it is not taken
  again. A copy written by `KpfLibCopy` from a taken copy holds less than `given`: the key never takes it.
- It takes at most `given - floor` a copy: the oracle fees and the bonds' parts stay in the copy.

### 4.3 New ways to cheat with numbers

| Way | Bound |
|---|---|
| a creator sets `floor` 1 sompi or `wait` 1 DAA | refused by the script's least; `library check` refuses such a genesis |
| `OpTxInputDaaScore(c) + wait` above the threshold, read as a time | `wait <= WAIT_MOST` and the sum checked below 500,000,000,000 |
| a copy gathers `given - floor` in fees (4,000 uses at F = 1 KAS) and stands whole again | the key takes fees once, in a library with no fee pool, where they were nobody's |
| a user tops a drained copy up to `given` | the key may take `given - floor` of it after `wait`: the tool tops up only below `given` (5) |
| a copier copies a whole copy (9 KAS) | the key may take 8 KAS of it after `wait`: the tool copies the copy that holds least (15.20), and warns |
| the key drains an answer script's copy before its own lie | the answer pays at most 35,476 grams more (1.5), lands as before |

### 4.4 Sizes and coins

| | Value | How |
|---|---|---|
| `KpfLibRecover` | about 700 bytes (e) | between `KpfFeeSweep` (386) and `KpfLibCopy` (1,035), with a signature and the script check of `KpfLibCopy` |
| the next library, 90 scripts | 91 copies at 9 KAS, 819 KAS | (c): (90 + 2) x 4 x 10^12 / 450,000 = 8.18, rounded up; genesis storage 404,444 (c: 91 x 4,444) |
| taken back at F = 1 KAS | **712 KAS**; 107 stay | (c): 89 copies x 8 (all but `KpfFeeSweep`'s and `KpfFeePay`'s); 89 x 1 + 2 x 9 |
| at F = 0.5 / F = 5 | 756.5 / 356 KAS back | (c): 89 x 8.5; 89 x 4 |
| the library of 94 with it (95 scripts) | 864 KAS; 752 back at F = 1 | (c): 96 x 9; 94 x 8 |
| `library recover --all` | 89 transactions, about 315,000 bytes, 0.32 KAS at the relay floor (e) | the copies' 221,409 bytes (c), 89 x (700 + 350) (e) |
| one `take` | storage about 45,700 grams (e) | the copy at 1 KAS 39,920, this copy 4,444, the key's 8 KAS 1,250 (a plain output: 10^12 / value), change |
| time | 89 rounds of the tool, 3 to 4 s each: about 5 minutes (e) | one output turns once a block; the tool's round (15.20) |

## 5. The tool

| Command | What it does |
|---|---|
| `library create [--recover-after DAA \| --recover-days N \| --recover never] [--recover-floor KAS] [--recover-key KEY]` | writes `KpfLibRecover` with the terms; the key is the funder's where none is said; `never` writes no such script; terms below the script's least refused |
| `library check` | accepts the 89 with or without one `KpfLibRecover`, reads its terms from its state at the offsets the manifest gives, as a price note's writer |
| `library status` | the terms; each copy's value, its last use (the UTXO's DAA score) and unspent time, from which DAA it is takeable and how much; the copies below `given`; the total takeable now and at each later DAA |
| `library recover --lib G [--copy NAME \| --all] [--dry]` | one `take` a transaction by the key, the fee from its own coins, the coins to it; refuses a copy unspent less than `wait`, below `given`, or a collector's; `own` last |
| `library copy` | in a recoverable library: "copies you write from a copy of 9 KAS can be taken down to F by key K after W unspent"; copies the copy that holds least (as today) |
| every command that enters through a library (`order place`, `offer place`, `bid place`, `position open`, `reserve open`, `offer take`, `buy`, `sell`) | one line from the genesis: "This library's copies can be taken down to 1 KAS each by key 3f2a... after 864,000 DAA (24 h) unspent. Nothing you hold is locked by it. A use of such a copy weighs up to 35,476 grams more: up to 0.035 KAS where it is priced at 100 sompi a gram" |
| `executor run`, every builder | a drained copy is priced as any output (the fee of the mass a block counts already does); topped up only where the transaction would not fit a block, and then to the least that fits and below `given` |

Under a rule that takes copies whole (A whole, B), the line would have to be a refusal: "an order of no expiry, or a
position you may leave untouched for W, may be locked for ever", unless `--force`. Under C it is information.

## 6. Anchors, the fee pool, and the collectors' two copies

- **Anchors**: under the registry's id, paid by whoever made the registry, often not the library's key. `KpfLibRecover`
  never takes one (they are objects). To recover them, the anchor's state would carry terms, its hash would change, and
  the five scripts that check it change (`KpfOrderPlace`, `KpfOfferPlaceBilateral`, `KpfBidPlace`, `KpfResOpen`,
  `KpfBackedOpen`). For 4 KAS a bilateral registry: not now.
- **The fee pool** (a library made with `--committee`): its `floor` stays; `KpfLibRecover` never names it. A drained
  copy holds less than the pool's `floor`, so it is not swept again until it holds `floor` and 0.2 KAS: the committee
  waits for those fees. In an idle library they are none.
- **`KpfFeeSweep` and `KpfFeePay`**: no `release`, so no candidate that keeps their bytes takes their carriers (18 KAS
  a library, c). In a library with no fee pool they can never run. Either give them `release` (two scripts change, some
  60 bytes each, e; `KpfLibCopy` could then copy them, harmless) or leave them out of a library made with no committee
  (the tool's `bilateral_lib_check` and the count's pins; no script). Recommended: leave them out, with the next library.

## 7. Where it fits in the order of building

`KpfLibRecover` is independent of every other script (1.1): it rides in whichever genesis comes first, and needs no
library of its own. That is the library of 94 of SWITCHES E.2 if part B is built before step 4, or step 4's (WHOLE Part 5
and "Decided": the reserve-backed form hardened, the 75 changed). One piece before that genesis:

| | Piece | Green by |
|---|---|---|
| 1 | the source, its pin, the manifest's offsets of the four terms; `library check` | the artifact pinned; a genesis with terms below the least refused |
| 2 | at the engine: `take` after `wait` and not one DAA before; an object, the fee pool, a note, a copy below `given`, a second copy beside, a wrong key, an output below `floor` or below the input less `given - floor`, each refused; `own`; a taken copy still used by its operation, written back with the fee alone and at 9 KAS | its tests |
| 3 | the tool of section 5 | stories at the command line |
| 4 | a review at the engine of 1 to 3 (one reviewer; danger (2) and 4.2 first) | its tests |
| 5 | on testnet-10, in the next library: a `take` the day after a live run, and one use of the drained copy | the storage mass of that use against 1.5 |

**To be decided before that genesis** (section 8): items 1 to 5. A constant of the script changed later is a library.

## 8. For the founder to decide

1. **Does the next library carry `KpfLibRecover`?** Recommended: **yes**. Yes costs one script of about 700 bytes (e),
   a review at the engine and 9 KAS a library (8 of it back). No: every library made from now on locks 810 KAS or more
   for good, as today.
2. **Taken down to a floor, or taken whole ("close")?** Recommended: **a floor, never whole**. The floor leaves F a copy
   for good (89 KAS at 1 KAS, c) and makes every use of a drained copy heavier. Whole gives everything back and gives
   up (1) and (2): any statement blockable by a stranger, any order of no expiry locked (1.4); and one transaction
   cannot do it (B).
3. **N.** Testnet: **864,000 DAA (24 hours)**, as asked. A real library: **six months (180 days: 155,520,000 DAA, c)**
   or never. A short N drains copies between two live runs: the second run's storage masses are 35,476 grams higher a
   use at F = 1 (c), and the live runs' tables must say so. A long N keeps a real library's busy copies full; it does
   not protect against (2), which the floor does.
4. **F, and its least in the script.** Recommended: **least 1 KAS in the script; testnet F = 1 KAS; a real library 5 KAS**
   (15.21's least for an output under an id). Lower (0.5) gives 44.5 KAS more a library (c) and doubles the weight a use;
   5 KAS gives back 356 KAS, not 712.
5. **Who recovers.** Recommended: **a key named at the genesis, the funder's where none is said**. Named: a funder may
   use a cold key; a key lost locks the carrier as today. The funder's alone: simpler, nothing to show.
6. **May a recoverable library hold anything of worth?** Recommended: **yes, as far as recovery goes**: under a floor it
   locks nothing and weakens a lie's answer by a fee. What bars worth now is elsewhere (WHOLE "Decided": nothing of worth
   in a reserve before the payout limit; no bilateral position with a stranger before the offered side and the loop).
7. **Copies others write** (3). Recommended: **accept, with the tool's warning and its choice of the least copy**. The
   other way changes `KpfLibCopy` to write new copies at the floor, and loses the rule that keeps a fee pool's sweep
   whole on every copy.
8. **The collectors in a library with no fee pool** (6). Recommended: **left out**, by the tool alone: 18 KAS a library.

## Not known

- `KpfLibRecover` is not written. Its bytes, its stack and its script units are estimates; whether the compiler lays
  five state fields as contiguous pushes from byte 2 (as `KpfPriceNote`'s two) is to be seen in its artifact.
- That `tx.daa >= OpTxInputDaaScore(c) + wait` compiles to one lock-time check of a computed value, as `KpfFeePay`'s
  `tx.daa >= until` does, and that the tool sets the lock time and a non-final sequence for it, as it does for that one.
- The storage masses of 1.5 count the copy's output alone; KIP-9's term of the inputs and the other outputs were not
  recomputed for each operation. Whether every operation at the least (`--small`, the payers of 11.9 and 12.6 kB with
  options) still fits a block with a copy at 1 KAS was not checked one by one.
- B's bytes per input, the naming script's size and the per-lane gas limit were not read; B's verdict rests on estimates
  that are 1.5 % over the transient limit.
- Whether the 87 identical `release` sources compile to identical bytes: compared as source, not as artifacts.
- Which libraries stand on testnet-10, whether any has a fee pool, and how many copies `KpfLibCopy` added to them: no
  node was asked. 1.6 holds for every library made by this repo's scripts at any commit read, whatever their count.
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
