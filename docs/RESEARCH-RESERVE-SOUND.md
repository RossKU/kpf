# Making the reserve sound: candidates, judged with numbers (research, 7 December 2026)

Status: research by one protocol designer, on paper, at branch `review/2026-12-07` (`7f05cb5`). Nothing compiled, run
or sent to a node; no script or source changed. Arithmetic by `node -e`. `docs/PRINCIPLES.md` holds over this page, and
nothing here asks for what `docs/GOAL.md` lists under "Not goals". It answers the founder's word that the reserve is a
must for usability and must be made to work, and the added constraint of the same day: the committee publishes no
price; a signed price reaches the chain only when someone disputes and a citation is posted in the period, and members
may be slow, away or silent. So every candidate is judged twice, with the committee answering in the window and with it
silent, and mechanisms that need no price rank higher.

Marks: **(c)** computed here from constants in code or the books of the tests named; **(m)** measured in a test or a run
named; **(e)** estimated, with how. Ten DAA a second; a day is 864,000 DAA.

Words: side A, side B; a side behind its reserve R; **a facing side**: the other side of a position whose side is behind
R (a participant like any other; R is no party). **An earmark**: a part of R's coins kept, by rule, for one leg of one
position until that leg leaves. **The surplus**: what R holds beyond what it owes and beyond all earmarks.

## 0. The answer first

**Recommended: earmarks and a queue** (candidates c, d and a light form of b, with f in the tool). No price is needed
by any of them.

1. **Each leg's earmark is in its reserve, always.** At entry the take adds the leg's earmark to the reserve's sum of
   earmarks: the maintenance of the leg's entry notional (5 % at the testnet market), the counter margin a side in the
   position would be asked at the least. The gate asks that what R holds, less what it owes, covers that sum as well
   as every row's requirement. Nothing an owner signs, and no payment to another leg, can take an earmark: what R
   holds never falls below the sum (an invariant of the payers, the withdrawal and the call). At a leg's end its note
   is paid its gain up to the earmark at once.
2. **What a leg is owed beyond its earmark is a claim, paid after a notice** of 2,601 DAA (about 4 min 20 s, the span a
   side already waits between statements), out of the surplus, where the surplus covers every claim then pending;
   otherwise the reserve is called and claims take one share, as built.
3. **A young leg's excess is junior.** Where a close is stated within one day of its entry (the match's landing, which
   the position then keeps and nothing moves), its excess beyond the earmark is a junior claim: paid only where the
   surplus covers every senior claim too, and under a call only after every senior claim is whole.
4. **The facing side's loop follows the reserve it faces** (one output), says when a take's price is off its feed by
   more than the maintenance, and closes at will where its gain beyond its earmark passes the limit its participant
   chose (candidate f, in the tool).
5. **The committee is read only on dispute, as now.** Not built: a band on entries (a, which is open whenever the
   committee is silent) and a proof of the portfolio (e, 155,000 grams of compute a take).

**Against the four problems** (c):

| | As built | Recommended |
|---|---|---|
| P1, `ir2_3`'s book: the honest side A (owed 30 KAS at 13) | 1.6 KAS; the colluder C 100 | **30** where A closes before the call's shares (C's leg was young: its 90 is junior); 23.8 where C waits a day and A sleeps through it; **5.8 at the worst** (A's earmark and its own 0.8 KAS): never below what a margin of 5 % in the position would have paid |
| P2, a lie or a lying committee on one of ten positions of 100 KAS (R at its gate, 86.3 KAS, and the liar's 0.8) | all R holds, 87.1 KAS | the liar's own earmark at once (5) and the surplus after the notice (87.1 - 50 = 37.1), shared with every claim pending: 42.1 at most. The other nine earmarks (45 KAS) are out of its reach in both worlds |
| P2, capital, ten legs of 100 KAS, a 10 % move | one-sided 103; set off 57 (margins in positions: 100) | one-sided 103; set off 61 where losers end within the notice, 82 where every winner comes first; entry of a set-off book 61 (42.3 as built, 50 in positions) |
| P3, bytes | takes 3,365 to 3,517; payers 3,867 to 7,739; heaviest transaction 15,246 bytes, transient 60,984 of 100,000 | takes about +90, payers about +170, the call's pay about +180, nine scripts that write a position again about +30 each (e); heaviest about 15,430 bytes, transient about 61,700. One more transaction (about 0.01 KAS) for a winner owed beyond its earmark. A lever if the budget binds: the gate-lite of 3h, about -940 a take |
| P4, a silent committee | a price lie costs fees and reaches all R holds | the same rules hold with no price: a lie reaches its own earmark and the surplus, never another's earmark |

What is left (said plainly): a gain beyond the earmark is as safe as the surplus and the facing side's own watch; the
set-off saving falls (61 against 42.3 at entry); under a silent committee a lie still reaches the surplus, and a hold-up
of a close by a lapsing dispute stays (`ECONOMICS-AS-BUILT.md`, row 5). **Who loses under silence, recommended:** the
reserve's owner (its surplus) and facing sides owed beyond their earmarks at the same time as a liar (they share the
surplus with it); no earmark.

---

## 1. What this rests on

| Fact | Where |
|---|---|
| The drain: B's order behind R, long 10 at 20 while the market is 10, taken by C (short, 10 KAS in the position); R's row is set off, and the take passes because the leg lowers its row's requirement at its own price; C's true close at 10 asks 100 KAS; R pays it whole; A's close at 13 asks 30 and is paid 1.6 | (m) `auditIR2_econ.rs` `ir2_3` 589-639 |
| The gate: what R holds less what it owes covers the leg's row with the leg at its price and each other row at its entries, **or** the leg asks its row no more (`gneed <= gneed0`) | `KpfResTakeLeg.sil` 207-242 |
| The gate counts no gain or loss of a row: its terms are `|net|` and gross at a price, never what two opposite legs locked between their entries | the same |
| A note of one leg calls its reserve by its own move on the rows of that side (rebuild C, E4 (4b); IR5-2 every note) | `DESIGN-IR-CORRECTIONS.md`, "As built, rebuild C" and "the corrections of review IR5" |
| A reserve's 171 bytes, four rows of 105, a ledger of 69; the ledger's 18..27 is written by no script of this form | `docs/spec/forms.md`; `DESIGN-IR-CORRECTIONS.md` section 1 |
| A row's 96..105: what its legs were entered at, gross; the takes add `floor(n x / scale)`, the payers take it off | `forms.md`, rebuild C |
| A claim: a note with no leg, to a key or into a reserve; a call pays one share once no row has a unit | `forms.md`; `KpfResCallPayBilateral.sil` |
| `OpTxInputDaaScore` is in the compiler and used by 45 scripts of `contracts/`; `KpfObject` holds an object to an age (`ageb`) | `silverscript-lang` builtins; `KpfObject.sil` 42-47 |
| A citation is a spent copy of `KpfPriceCite` whose signature script gives the committee, market, time, price and spread; a price note is about 6,131 bytes, an answer with its citation about 8,900 | `KpfBiAnswerPriceBehind.sil` 209-262; LIVE-26 |
| Groth16 in script: tag 0x20, 140,000 grams of compute and 2,500 grams for each public input and one more; three a block; RISC Zero receipts wrapped in Groth16 are checked by `r0.g16.verify(journal_hash, proof, image_id)` (five public inputs) | rusty-kaspa v2.1.0 `crypto/txscript/src/zk_precompiles/tags.rs`, `groth16/mod.rs` (`GROTH16_GAMMA_ABC_G1_ELEMENT_SCRIPT_UNITS` 250,000, 100 units a gram); `zk-sdk` `fragments/groth16.rs`; silverscript `builtin_types.rs` |
| A block: 500,000 compute, 500,000 storage, 1,000,000 transient; the wallet's standard transaction 100,000; the node's mempool asks only the block's | rusty-kaspa `params.rs`, `wallet/core/src/tx/mass.rs`; `DESIGN-SWITCHES.md` 2970 |
| The committee signs every grid time and keeps it; a signed price reaches the chain only by a citation posted in a dispute; on testnet-10 no member signs | the coordinator's note; `RUNBOOK.md`; `ECONOMICS-AS-BUILT.md`, "After the corrections" C |

The reference terms are `ECONOMICS-AS-BUILT.md`'s: maintenance 5 %, tolerance g 0.5 %, the gate's 5.5 % of a row's net
and 3.13 % of its gross (8.63 % one-sided), a side behind brings 1 KAS a position (0.8 into its reserve, 0.2 to the
note's applier), the relay floor 100 sompi a gram.

## 2. What "sound" asks, here

Four tests, each a sentence a facing side can check before it signs:

- **S1, the floor.** A facing side is paid, at its leg's end, at least what it would be paid if the side behind had put
  the counter margin it was asked (the maintenance at the least) in the position: `min(gain, earmark)`. Nothing the
  owner does after the entry lowers it.
- **S2, the order.** No later act of the owner moves a coin owed at the time of that act to another leg ahead of it.
- **S3, the budget.** No rule asks a script to read more than the four rows it reads today, or a transaction to pass a
  standard transaction's mass.
- **S4, silence.** S1 and S2 hold with no signed price on the chain.

What no rule without a price can give: **a gain beyond the earmark that accrues after the owner spends its surplus.** In
`ir2_3`, when C closes the market is at 10 and A is owed nothing; R owes A 30 only later. A margin in the position does
not promise it either (B's 5 KAS pays A 5 of 30). A promise beyond S1 needs the reserve marked to a price over time,
which here means the committee on every move (the "Not goals" forbid a pool, and the founder's added constraint rules
out a continuous price). So S1 and S2 are the target; beyond them the facing side's own watch decides (it closes,
and its gain is fixed, when it chooses).

---

## 3. The candidates

Each: how it works on these UTXOs; P1 in `ir2_3`'s book; capital for ten legs of 100 KAS at a 10 % move; bytes and
mass; the cost to honest participants; the principles; the two worlds; what is left. The capital columns follow
`ECONOMICS-AS-BUILT.md` 2b: (A) the least to enter, (B) to pay every facing side after a 10 % move. As built: (A)
97.3 KAS one-sided and 42.3 set off; (B) 103 and 57; margins in positions (A) 50 and (B) 100 (c).

### 3a. Optimistic entry band (committee)

**How.** The match writes a time `t0` on the position (a grid time, in a field of the position) and both
side times at `t0 + maxDelay + De`, so that neither side states a close before the window `De` ends. The side that faces
the reserve posts an entry bond, 0.2 KAS, in the position (back at its end). Within the window anyone may spend the
position and the reserve with a citation of the committee's price `c` of the leg's market at `t0`, by a new script
`KpfResVoidEntry`: where the leg's price lies beyond `c (1 + b)` on the reserve's losing side, the entry is undone (the
row, its entries and the basis taken back as a payer takes a leg out; the facing side's margin back; the order not
restored) or its price is moved to the band's edge, and the bond goes to the voider. A citation proves itself, so a
wrong void is an invalid transaction: no answer step and no disputer's bond. A stated `t0` could be chosen when the
price stood near the entry's, so an entry whose position landed after `t0 + maxDelay` (its output's score shows it) is
undone by anyone with no citation, as a late statement is voided.

**P1.** Committee answering, `b` 5 %: C's leg undone (or moved to 10.5: C takes 5 KAS); A paid 30. But a band bounds one
entry, not the rounds: an entry at the band's edge into a fresh row moves 5 / 8.63 = 57.9 % of what is free each round,
82.3 % in two and 92.6 % in three (c). With earmarks beside it the rounds reach only the surplus.

**Capital.** Unchanged, and the bond: 0.2 KAS a leg for its life, +2 KAS for ten (c).

**Bytes, mass.** Match +about 40 bytes (the two side times and `t0`). `KpfResVoidEntry` about 3,000 to 3,500 bytes (e:
the position's 249 bytes and the reserve's 660 shown, a citation read as `KpfBiAnswerPriceBehind` reads one, a leg taken
out as `KpfResApplyLeftBilateral` takes one); its transaction about 13,000 to 14,000 bytes with the citation's input
(e: the answer with its citation, 8,900, LIVE-26), about 0.03 KAS, and a price note for each market and time voided
(6,131 bytes, about 0.015 KAS). Paid only on a void.

**Honest cost.** A facing side cannot close for about 70 s after its entry; an entry bond held for the position's life.

**Principles.** A rule anyone checks; the voider is paid for an act, not a role; the committee is read only on
dispute (GOAL, amended row 3).

**Two worlds.** Answering: off-band entries are undone. **Silent: no citation exists.** If an entry stands unless
voided, the drain is open whenever the committee is silent (P1 as built: A 1.6). If an entry were undone unless
defended, anyone could void any honest entry for about 0.01 KAS, since nobody can defend it with no price: no reserve
could trade. So only "stands by default" is usable, and under silence it protects nothing. **Who loses under silence:**
the facing sides, as built.

**Left.** The rounds within the band; a resting order placed when the price was far away is matched at its old price
against a citation of the match's time, so it is voided too (honest orders must be re-placed after a move beyond `b`).

### 3a'. Anchors with no committee: a band around prices already accepted

Asked with the founder's added constraint; judged here because it would be price-free.

- **The last price a reserve's row took.** A take within `b` of it; each take moves it. **Walked in steps**: dust legs at
  the band's edge move it `(1 + b)` a step at almost no drain each; to double it takes 15 steps at `b` 5 %, 8 at 10 %,
  4 at 25 %, about 0.0555 KAS a step (an F249 round trip, `ECONOMICS-AS-BUILT.md` E), so 0.83 KAS to double; then one
  full leg drains all that is free. Per step: about nothing; in total: as built (c).
- **The row's average entry** (`E / gross`, already kept). Walked only with weight: to move it 10 % at `b` 5 % takes four
  steps that each double the row's gross, sixteen times the gross in all (c), which the gate refuses on any sane
  reserve. But **an empty row has no average**: the colluder uses a market where R holds nothing (four rows, any
  market of the committee), and P1 stands as built. And after an honest move beyond `b` the reserve cannot trade at
  the market in that row (a short row cannot buy back above `avg (1 + b)` after a 10 % rise), exactly when it needs to.
- **The implied prices of notes already applied** (`entry ± asked / size`): a statement's price is checked only by a
  citation, so under silence the colluding pair writes them as it likes; and a market-wide price would mean reading
  other reserves' outputs, which is spending them (no script reads an output it does not spend), a pool every trade
  touches.

**Verdict.** No committee-free anchor bounds the total: one is walked for under 1 KAS, the other is absent where the
drain goes and freezes honest trading after a move. Not recommended. **Who loses, in both worlds:** the facing sides, as
built; and honest takers, frozen out after a move.

### 3b. Seniority by entry time

**How.** Each leg, at entry, is stamped with the sum of the earmarks of the legs then open (the position's 84..93, which
the match writes 0 today); its note is paid only from what R holds beyond that stamp's legs still open. The note must
carry the stamp (every note's writer and reader change: the statements, the answers, the three payers, the call's
pay), since the payer is not shown the position.

**P1.** C's leg is later: it is paid at most 100.8 - 5 = 95.8 (A's earmark at 5 %) or 92.2 (A's one-sided requirement
8.63); A paid 5.8 or 9.4 of 30 (c). It holds S1 for the older leg only.

**Capital.** None added; it orders payment.

**Honest cost, liquidity.** Every newcomer is junior to every older leg: a newcomer to a large reserve bears its losses
first; a side that closes and enters again (to fix a gain) loses its rank; facing sides crowd to young reserves. **And it
is gamed the other way:** a colluder that enters first is senior to every honest side that comes after it (S2 fails
for new sides).

**Two worlds.** The same in both: no price. **Who loses under silence:** sides that came after a colluder, and every
later side's excess.

**Left.** S1 for later sides; the note's layout. **Its light form is kept** (3d, the junior young leg): only the excess
beyond the earmark, only for a young leg, and with no stamp.

### 3c. Earmarks

**How (the recommended form).**

- **State**: one number, the sum of earmarks `F`, in the ledger's 18..27 (free today). No row and no note changes:
  each leg's earmark is derived from the leg, `floor(m x w / 10,000)`, `w = floor(n x / scale)` the leg's entry
  notional as the takes and payers already count it, `m` the maintenance in the reserve's terms (`terms` 10..18).
- **The takes** (`KpfResTakeLeg`, `KpfResTakeLegFee`, `KpfResTakeHandOver`) add the earmark to `F` and ask, beside the
  gate as built, `held - owed >= F` after it. The hedge exception (`gneed <= gneed0`) stays for the rows but not for
  `F`: a hedge still brings its own earmark.
- **The payers** take each leaving leg's earmark off `F` and pay the note `min(asked, earmarks of its legs)` at once,
  always (called or not). The rest of the ask is the excess (3d).
- **The withdrawal** keeps `F` and what R owes besides its keep as built.
- **The call's pay** shares only the surplus: `W` counts what R holds less `F`.
- **The invariant**: `held >= F` at every output of R. Coins leave R only as an earmark paid with its own leg leaving
  (`held` and `F` fall together), from the surplus, or by a withdrawal above the keep.

**P1** (c). C's earmark (5 % of 200 KAS) 10, paid at once; its excess 90 from the surplus, 85.8: R called, C paid 95.8;
A's earmark 5 kept; A at 13 is paid 5.8 of 30 (1.6 as built). At 8.63 % (the one-sided requirement as the earmark) A is
paid 9.4. S1 holds; S2 does not yet (3d adds it).

**Capital** (c; ten legs of 100 KAS, a 10 % move):

| Earmark | (A) one-sided | (A) set off | (B) one-sided | (B) set off, losers end first | (B) set off, winners first |
|---|---|---|---|---|---|
| none (as built) | 97.3 | 42.3 | 103 | 42.3 | 57 |
| 3.13 % (a side asks less, 3f) | 97.3 | 42.3 | 103 | 42.3 | 72.7 |
| **5 %, the maintenance (recommended)** | 97.3 | **61** | 103 | **61** | **82** |
| 8.63 %, the one-sided requirement | 97.3 | 97.3 | 103 | 97.3 | 100.2 |
| margins in positions | 50 | 50 | 100 | 100 | 100 |

A one-sided book pays nothing more: its gate (8.63 %) is above its earmarks. A set-off book pays more because a loser's
earmark stays funded until the loser's leg leaves, and no rule without a price can release it earlier. With the
notice of 3d the owner's loop liquidates the losers (sides in the position below maintenance after a 10 % move) and
their coins come in before the winners' excess is due: about 70 to 80 s against a notice of about 260 s (m: a close's
life, `ECONOMICS-AS-BUILT.md` "Times"; c), so 61 is the case to plan on and 82 the worst.

**Bytes** (e: a product and two numbers a leg path, from the sizes of rebuild C's own additions): takes +about 90 each;
payers +about 40 a leg path; the call's pay +about 30; the withdrawal +about 20. No added transaction.

**Honest cost.** A set-off book enters with 61 KAS where it entered with 42.3 (+18.7, ten legs of 100). Nothing for a
one-sided book.

**Principles.** The earmark is the counter margin a side in the position is asked at the least, kept behind in the
side's own reserve: principle 8's two ways give the facing side the same floor. One rule for every cell; no fund, no
role; the reserve is still one balance its owner moves between legs with no wait.

**Two worlds.** The same in both: no price. **Who loses under silence:** no earmark; a facing side's excess beyond it
(first come within the surplus until 3d).

**Left.** S2 (the colluder's excess is paid ahead of A's later excess): 3d. The set-off saving at entry.

### 3d. Exit and transfer notice, with the young leg's excess junior

**How.**

- **The excess is a claim with a notice.** A payer pays the earmark part and writes the rest as a claim (the note with no
  leg that exists today), whatever R holds. A claim is paid by the payer that applies claims (`KpfResApplyLeftBilateral`
  on a note with no leg) only once it is `Tn` old (`KpfObject`'s `ageb`, as the sweep's thirty days, `Tn` = 2,601 DAA),
  and only where the surplus covers every claim then pending; otherwise that payer calls R and every claim takes one
  share of the surplus, as built.
- **The entry's time, kept in the position.** The 249 form keeps A's price promised (138..147) at the sentinel 0
  always; it becomes the entry's time. The match and a hand-over write 0 there. Every script that spends a position of
  249 bytes and writes it again (the statements, the addition, the merges, the nets, the hand-over's other cells, the
  offer's take) writes, where it reads 0, the position's own output score (`OpTxInputDaaScore` of that input, as
  `KpfBiDeposit` and `KpfBiHandOver` already read it), and otherwise copies the number; a merge keeps the later of two.
  So the time is the match's landing, and nothing moves it later or earlier. **Why not the position's last writing**:
  anyone may add to a side in the position (`KpfBiDeposit`), so a stranger's dust addition once a day would keep an
  honest position young for good; and why not a time the match states: the owner can keep R idle a day and state the
  entry a day old.
- **A young leg's excess is junior.** `KpfBiStateBehind` and `KpfBiStateLegsBehind` read the entry's time. Where `t0` is
  less than it plus `Ty` (one day, 864,000 DAA), the note is of a new kind, 34, and its excess a junior claim. A second
  number in R counts what junior claims ask: the ledger widened from 69 to 78 bytes (every script that hashes the
  ledger reads it: the takes, the payers, the withdrawal, the call's pay). A junior claim is paid only where the surplus
  covers every senior and junior claim pending; under a call the share pays senior claims whole first, then juniors
  from the rest. A `t0` set a day ahead to look old puts the close's application a day ahead too, which is the wait the
  rule asks.
- **(4b) kept**, its test counting what the rows on the note's side would ask beyond their own earmarks: notes of the
  same move are still called at the first, so a facing side that sleeps through the notice is not left behind (ten
  sides at 15 %: each 9.43 KAS, as built). Retiring it, a lever for P3, would leave sleeping sides their earmark
  and what is left: with four of ten awake, four paid 15 whole and six 5.72 each (c).

**P1** (c). C closes at once: its earmark 10 paid, its 90 junior. At its notice the surplus (85.8) does not cover it: R is
called. A states its close at 13 before the call's shares (the shares wait for every row to be empty): its earmark 5
and its senior 25 come first. **A paid 30; C 71.6**, which is the owner's surplus at the market (100 + 1.6 - 30). If
instead C waits a day (its excess senior), A has had that day to see an entry 100 % off its feed and close; if A sleeps
through it and the market is at 13 when the call shares: A 23.8, C 77.8. If the market stays at 10, A is owed nothing,
is closed at 10 and loses no coin.

**Capital.** None added. It is what lets the set-off case plan on 61 (3c).

**Bytes, transactions** (e). Payers +about 60 (the claim's age and the two counts) and +about 40 ((4b) beyond
earmarks); the two statements +about 40 (the time, the kind), their answers +about 10 (the kind is said and hashed);
the call's pay +about 150 (two tiers); the entry's time kept by about nine scripts that write a position of 249 bytes
again, +about 30 each, and the sentinel's check where a script asks it. **One more transaction** where a winner is
owed beyond its earmark: the claim paid after the notice, about 6,000 bytes (a note of one leg applied: 5,988, m),
about 0.01 KAS with the copy's fee (e).
The claim's 0.2 KAS comes from the note's own least: no new coins.

**Honest cost.** A winner's gain beyond its earmark comes about 4 min 20 s later and costs one transaction. The note
that writes the claim pays its applier nothing (as a note that writes a claim does today), so the winner applies its own
note. A side that enters and closes within a day, owed beyond its earmark, is junior: it matters only where the surplus
falls short.

**Principles.** Anyone applies a claim; nobody is paid for a role; the call is a fact, as built.

**Two worlds.** The same in both. **Under silence** a price lie by one facing side reaches its own earmark at once and,
after the notice, the surplus, shared with every claim pending; the others' earmarks are out of its reach (P2's row).

**Left.** A gain beyond the earmark that accrues after the surplus is spent (section 2). A lie under silence still
reaches the surplus. A hold-up of an honest close by a dispute that lapses (row 5 of the acceptance table) is untouched.

### 3e. A proof of the portfolio (Groth16)

**How.** The reserve keeps a root of its rows (32 bytes) in place of four rows shown. A take shows the leg's row and its
path, and holds a proof that the rows under the old root, with the leg, are under the new root and ask no more than
`held - owed`. The script builds the journal's hash from the old root, the new root, `held - owed` and the leg, and
checks `r0.g16.verify(journal_hash, proof, image_id)`: a RISC Zero receipt wrapped in Groth16 (tag 0x20). The STARK tag
(0x21) is not used (deprecated upstream, per the brief).

**Numbers.** Compute 140,000 + 6 x 2,500 = **155,000 grams a verify** (c), 0.155 KAS at the relay floor; three a block
(tags.rs's own test); a match of two sides behind with two proofs about 331,000 grams, one such transaction a block, and
above the wallet's standard 100,000. Bytes: a proof of 128 (two points of G1 and one of G2, compressed), a verifier of
about 650 bytes of script (e: the key's 424 bytes compressed and the fragment's constants), against the rows' 420 bytes
and the loop's 940 of each take: about -700 bytes a take (e).

**Who proves.** Whoever builds the take, from every row of R: the owner's loop. A proof is of R's current root, which
every take changes, so proofs are made one after another, each of a leg a matcher chose: a stranger cannot match a
resting order of R without the owner's prover. Proving takes tens of seconds to minutes (e; the Groth16 wrap runs on
x86 with large memory); a reserve would take about one entry a minute where it takes one an acceptance (3 to 5 s, m).

**P1, P2, P4.** Nothing: the proof checks the same rule; with no price in it, the drain stands.

**Fit.** It lifts the four rows' bound (a reserve of many markets) and is a rule anyone checks; but it makes the owner the
one who can build an entry into its reserve.

**Two worlds.** The same in both; who loses under silence is as built (the proof checks no price).

**Left.** Not now; revisit if a reserve must hold far more than four markets.

### 3f. Credit limits chosen by the facing side

**How.** Two parts.

- **In the tool, no bytes**: the facing side's participant says, at entry, the most it lets R owe it beyond its earmark
  (`--credit KAS`). Its loop follows R's output (one address), judges each take's price against its feed and R's
  surplus at its feed, and closes at will where its gain beyond the earmark passes the limit, or where a take moves R's
  surplus below it. Closing fixes the gain; the earmark part is paid at once, the rest after the notice, senior.
- **In script, optional: a larger earmark the facing side asks.** The counter margin a side asks of a side behind is
  kept in the position today and read by the bond alone. To make it the earmark where it is above the maintenance,
  either every note holds the leg's earmark (a field in the note: every writer and reader of a note changes), or the
  take moves the part above the maintenance as coins into the position (a side behind holding a margin of its own in
  the position, which the end pays first). The second costs no note change but writes coins of a side behind into the
  position, against section 9.2's "a side behind keeps nothing in the position": the founder's call.

**P1.** With the tool's limit, A closes at 10 when it sees the take at 20 (owed nothing, loses nothing); with an earmark
of 30 KAS asked, A is paid 30 whatever happens, C 70.8 (c).

**Capital.** Each leg's earmark becomes `max(maintenance, what was asked)`: priced between the two sides at entry, as the
holding fee is (one number the two agree).

**Two worlds.** The same in both. Who loses under silence: a side that asked no more than the maintenance and does not
watch, beyond its earmark.

### 3g (own). Hedge honesty: what two opposite legs locked

**How.** A row keeps its long and short entries apart (one number more a row: rows of 114 bytes). Two opposite legs of
one row lock `min(long, short) x (short's average - long's average)` whatever the price. The gate counts a locked loss
as owed; the hedge exception passes only where R holds it.

**P1.** In `ir2_3`'s book exactly (same row) the take is refused: it locks 100 KAS that R would owe; A paid 30. A
colluder moves to an empty row and the rule sees nothing.

**Bytes.** Takes +about 300 (a product and a division a row, four rows unrolled), payers +about 60, rows shown +36.

**Fit, worlds.** Price-free; the same in both worlds (under silence the empty-row drain stays, as built).

**Verdict.** Of little worth beside 3c and 3d (the empty row is the same drain); needed only if earmarks are ever cut
for hedging legs (section 6, row 1).

### 3h (own). The gate-lite, a lever for P3

With every leg's earmark funded, the takes' loop over the other rows (about 940 bytes, rebuild C) protects only the
cushion above the maintenance. A gate of `held - owed >= F` after the leg, and the leg's own row's requirement as built,
drops the loop: takes about 2,500 bytes, the heaviest transaction about 13,550 bytes and transient about 54,200 (e).
The cost: rows of other markets keep their earmarks but may share one cushion, so a reserve of several markets is
called sooner. Not recommended now (the budget is 38 % free); kept as the first lever if a feature needs bytes.

---

## 4. Compared

**P1 in `ir2_3`'s book** (A owed 30 at 13; R held 100; c):

| Candidate | C takes | A paid | Committee answering | Silent |
|---|---|---|---|---|
| as built | 100 | 1.6 | | same |
| 3a band 5 %, undone | 0 (moved to the edge: 5) | 30 | yes | as built |
| 3a' last price as anchor | 100, after 15 dust steps, 0.83 KAS | 1.6 | | same |
| 3a' row's average as anchor | 5 in the same row; 100 in an empty row | 30; 1.6 | | same |
| 3b seniority (stamp: earmarks 5 %) | 95.8 | 5.8 | | same |
| 3c earmarks 5 % | 95.8 | 5.8 | | same |
| 3c earmarks 8.63 % | 92.2 | 9.4 | | same |
| **3c + 3d (recommended)** | **71.6** | **30** (23.8 if C waits a day and A sleeps) | | **same** |
| 3f A asks an earmark of 30 | 70.8 | 30 | | same |
| 3g hedge honesty, same row | 0 (refused) | 30 | | same |
| 3e proof | 100 | 1.6 | | same |

**Against P1 to P4, and fit:**

| | P1 | P2 (lie, capital) | P3 bytes | P4 silent | Principles | Honest cost |
|---|---|---|---|---|---|---|
| 3a | closed if answered | lie unchanged; capital +2 | +about 40 a match, a void script | **fails open** | yes | 70 s before a close; bond |
| 3a' | no | no | +9 a row | n/a | yes | frozen after a move |
| 3b | the older side's floor | a later lie junior to older floors | note layout: wide | holds | yes | newcomers junior; gamed by entering first |
| 3c | the floor (S1) | a lie reaches one earmark and the surplus; set off 61/82 | about +90 a take, +40 a leg path | holds | yes | +18.7 KAS a set-off book of ten |
| 3d | S2: A whole where it acts before the shares | the surplus queued and shared | about +100 a payer, +150 the call's pay, one transaction | holds | yes | 4 min 20 s, 0.01 KAS a winner's excess |
| 3e | no | no | -700 bytes, +155,000 grams | n/a | rule yes; owner-built entries | an entry a minute |
| 3f | the side's own choice | its earmark | tool none | holds | yes (one agreed number) | the price of a larger earmark |
| 3g | same row only | no | +300 a take | holds | yes | an honest hedge must hold what it locks |

## 5. Recommendation, order of building, and what to measure

**Ranked.**

1. **3c earmarks at the maintenance**: the floor every facing side is told it has, held by an invariant, with no price.
2. **3d the notice and the junior young leg**: the order; the colluder's excess waits behind the sides it would drain.
3. **3f in the tool**: each facing side's loop follows its reserve and closes at its own limit; the larger earmark as a
   script option, after the founder's call on where it lives.
4. Kept as built: the gate over every row, (4b) counting beyond earmarks, E2's bond, E5's one-sided price.
5. Not built: 3a (open under silence; worth it only once members are measured to sign: then a void on top protects the
   surplus); 3g (only with a hedge discount on earmarks); 3e (only for reserves of many markets); 3b in full (3d's light
   form serves).

This is sound enough to be the default way to trade where the default is told as it is: "your earmark, the maintenance
of your leg, is in the reserve whatever its owner does; what you are owed beyond it is paid after about four minutes
from what the reserve holds free, ahead of any leg younger than a day; your loop sees every entry the reserve takes."

**Build order** (each green before the next):

| | Piece | Where | Green by |
|---|---|---|---|
| 0 | This paper read by one reviewer, then a design paper with the exact bytes | papers | findings answered |
| 1 | The model: `F`, each leg's earmark, the junior kind and count, a claim's notice, the call's tiers | `either.rs` | random books: `held >= F` at every step; each facing side paid at least `min(gain, earmark)`; `ir2_3` turned (A 30); the ten sides at 15 % (9.43 each) unchanged |
| 2 | Rebuild D: the three takes, the three payers, the claim's notice, the call's pay, the two statements and their answers, the withdrawal, the scripts that write a position again (the entry's time); the ledger at 78 bytes | `contracts/`, artifacts | the engine: `ir2_3` turned at the script; the junior kind refused where a position is old and asked where young; a dust addition leaves the entry's time as it was; a claim paid one DAA before its notice refused; stacks and sizes printed |
| 3 | The tool: the loop follows each faced reserve's output; `--credit`; `show` prints earmarks, `F`, the surplus and the claims pending; the limits told rewritten as the line above | `kpf-cli` | the loop's tests: an off-market take seen and its side closed in the round |
| 4 | One review at the engine | `docs/audit/` | its findings |
| 5 | Testnet-10 runs | node | the measurements below |

**What to measure.**

- At the engine: `ir2_3` turned (A 30, C 71.6; and A 5.8 where A never closes before the shares); the set-off book of ten
  legs at 10 % in both orders (61 and 82); the bytes and stacks of every changed script; the heaviest transaction's
  transient mass (estimate 61,700 of 100,000).
- On testnet-10: seconds from an off-market take to a facing loop's close; the share of losing sides in the position
  liquidated within 2,601 DAA after a 10 % move (it decides 61 or 82); claims paid at their notice; the fee of the
  added claim transaction.
- Under silence (no member signs): a price lie's take on one of ten positions against the 42.1 KAS of P2's row.

## 6. For the founder to decide

| | Question | Recommended | Its cost | The other way |
|---|---|---|---|---|
| 1 | The earmark's size | the maintenance of the leg's entry notional | a set-off book +18.7 KAS of ten at entry | 8.63 %: every set-off saving gone (97.3), the gate-lite then free; 3.13 %: as built at entry, 72.7 in the worst order |
| 2 | The notice | 2,601 DAA | a winner's excess 4 min 20 s later, one transaction | shorter: losers may not end in time (82 in place of 61) |
| 3 | The young leg | one day | an honest short trade's excess is junior in a shortfall | an hour: a facing side must watch within the hour |
| 4 | A larger earmark asked by the facing side | in the tool first; in script only by a note field | every note's layout | coins of a side behind in the position |
| 5 | The band on entries | not built | | built: it protects the surplus only where members sign |

## 7. Not known

1. Every size of section 3: nothing was compiled. The payers stand at 125 to 130 of 244 stack places (m); two counts and
   a product a leg are not expected near the limit.
2. Which scripts check the sentinel at 138..147 today, and so change with the entry's time (3d): read for the
   statements' and the merges' writing, not traced through all 28 scripts of the form. `OpTxInputDaaScore` of a
   position is already read by the addition and the hand-over (`KpfBiDeposit.sil`, `KpfBiHandOver.sil`).
3. The Groth16 numbers are the node's prices, not a run; no RISC Zero guest for a reserve was written or proved.
4. The losers' liquidation time after a large move on a node (it decides 61 or 82).
5. How a hand-over moves an earmark (the leaver's reserve releases it, the newcomer's adds it, `KpfResTakeHandOver`
   computing it as the takes do) was reasoned, not traced through `KpfBiHandOverBehind`.
