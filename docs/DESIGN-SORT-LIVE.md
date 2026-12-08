# Design: the sort on the live forms (8 December 2026)

Status: a design on paper by one protocol designer, at branch `par/sort` from `b564d75`. Nothing compiled, run or sent
to a node; no script or source changed. `docs/PRINCIPLES.md` holds over this page. It answers the founder's model: a
limit order is filled in parts by many participants, so a participant ends with many positions, each with its own
counterparty (principle 2); positions of the same two participants are merged and netted (built: `KpfBiMerge`,
`KpfBiMergeBehind`, `KpfBiNet`, `KpfBiNetBehind`); **the sort** re-pairs who faces whom where positions are tangled among
many participants, so that each participant ends with few positions and is worth what it was at every price. The
founder agreed that the Executor sorts. On paper it stood for an older family only: `docs/DESIGN-BILATERAL.md` 6 (three
rules in rounds), 9.2 (the pot rule) and 11.1, and `docs/DESIGN-BILATERAL-REST.md` 4.3 (`KpfTOut2`) with its review's R4
and R5. It is the goal's first row in the main path ("a market at a time across a participant's positions by making its
positions few": `docs/GOAL.md`, the amendment of 2 December 2026).

Marks on numbers: **(c)** computed here with `node` from the reference terms of `docs/ECONOMICS-AS-BUILT.md`
(maintenance 500 bp, tolerance 50 bp, grid and max delay 100 DAA, dispute period 600 DAA; ten DAA a second) or from a
model written for this page (described where used; nothing of it is in the repository); **(m)** measured or read, with
where; **(e)** estimated; **(a)** assumed. Bytes are given twice: my reading, and the copied part plus four times the new
part (`docs/DESIGN-MARK-LIVE.md` 3.9's rule; plan on the second: parts P1 landed at 1.4 to 1.6 times my reading). Stacks
are of the engine's 244 against the project's budget of 230. Fees are at the relay floor, 100 sompi a gram of a
transaction's largest mass; a covenant output of v sompi weighs 4 x 10^12 / v grams of storage, a plain one 10^12 / v.

Words: **K** the participant in the middle, long in one position and short in another of one market; **X** and **Y**
the participants that stay (the stayers); **P** the position of K and X, **Q** that of K and Y, **R** the position of
X and Y that a re-pairing writes, **Q'** what is left of Q where it was the larger; `n_P`, `n_Q` the units, `u` the units
re-paired; `e_P`, `e_Q` the entries; `m` a margin (`m_KP` K's in P, and so on); **diff** K's locked gain on the `u` units
(what it sold them at less what it bought them at, worth at entries, signed). Side A, side B as the forms have them.
`quoteAt(n, x)` is the scripts' worth of n units at x (`KpfStmtAnswerRow.sil` 74-80, rounded down).

## 0. The answer first

1. **One operation: going out of the middle.** K, long `n_P` against X in P and short `n_Q` against Y in Q (or the
   mirror), the same terms and market, X not Y, leaves; X and Y face each other in R for `u = min(n_P, n_Q)` units.
   **No price is read.** The smaller position goes whole and its stayer keeps everything it had: its leg byte for byte,
   its side's letter, its time. The other stayer is struck again at that entry, its margin moved by `diff`, so that it is
   worth what it was at every price to the sompi. Sizes that differ split the larger in proportion (P1's arithmetic),
   the rest staying a position of K and its stayer. **Chains and cycles need no operation of their own**: outs one after
   another, and a merge and a net where a cycle closes on one pair (2.4). Nothing takes three positions at once.
2. **The rule is the pot rule of `DESIGN-BILATERAL.md` 9.2, not REST 4.3's asks.** Each stayer's new counterparty holds,
   after, at least what K held against it: `m_Y(after) >= m_KP` and `m_X(after) >= m_KQ(piece) + diff`. Then each stayer
   is due no less at every price, and K is paid no more than its two lines were worth at any price (proved in 2.2; c: 0
   of 50,520 random moves at prices within 40 %). REST 4.3's rule (asks and promised prices) leaves a stayer facing a
   counterparty already bust (its review's R5): in the same model a stayer is due less at the price in 6.1 % of moves
   within 10 %, up to 5.21 KAS on 100 KAS of notional (c). **The cost of the rule**: K must hold no more margin than its
   stayers; a K that posts lean margins passes nearly always (c: 100.0 % at 5.5 to 6 % against stayers at 9 to 11 %),
   one at the stayers' rate seldom (20.7 %), and such a K first withdraws both positions to its floor at one grid time
   (two statements of its own, built), which also makes the entries one.
3. **Who signs: K always; a stayer only where no script can check its guarantee.** K signs because a re-pairing by
   nobody takes from K the limit of a position (it then pays one line's loss beyond its margin out of the other line's
   gain: 3.2). A stayer whose position carries the mark (every order's default) is held by the pot rule and does not
   sign; one whose position lacks the mark signs. **On the 249 form a stayer whose counterparty is, or becomes, a side
   behind a reserve signs**: no script compares a reserve's backing with coins, or two reserves, without a price and
   the reserves shown. Its loop signs within its own rules, as the counterparty's loop signs a close by both. Anyone
   sends; K pays the transaction and any tip it names (principle 1: no party clears for others).
4. **The 249 form needs no reserve's spend.** A reserve's rows are by market, not by position or counterparty: a side
   behind whose leg moves to another counterparty at its own entry leaves its reserve's rows, basis, floor `F` and ledger
   as they were. K's pieces, where K is behind, leave its reserve by one note of kind 33 asking nothing and holding what
   K is paid (into its reserve: review RE-5), applied later by the built payers. **A side behind is never struck again**
   (that would move its reserve's basis, gross and `F` and coins in or out: the mark's apply, a reserve spent); so the
   stayer struck again is in the position, or the entries are one.
5. **Tickets.** The stayer kept whole keeps its exit ticket: R holds its fixed part, letter and time unchanged, so `hu`
   still matches and an execution in flight is stated again on R. The stayer struck again or split loses its ticket, as
   at a merge or a net, and its loop renews it (0.0434 KAS a `replace` at 1 KAS of ticket coins, m). **A position rests
   600 DAA (a minute) after it landed before a re-pairing takes it**, so one participant's stop is ended this way at most
   once a minute a position, each time costing whoever does it a fresh opposite position (7.3).
6. **The sort itself** (off chain, anyone's loop): per group of one terms and one market, rounds of a minute: merge and
   net each pair's positions (built), then each middle's outs, equal sizes first, then the largest; withdrawals first
   where K holds more than its stayers. In a model of 50 markets of 40 participants and 1,000 fills each (four quoting
   both ways at lean margins, the rest leaning one way nine to one), merges and nets alone leave 483 positions a market
   with 1,998 of the 2,000 participants still both ways and up to 36 positions one; the sort leaves 281, nobody both
   ways, at most 24 one, and 43 % of the margins in positions back with their owners, in 13 rounds at most (c).
7. **Costs** (e): an out about 0.02 KAS at the relay floor (one transaction of about 5 to 8.5 kB); on the 249 form with
   K behind about 0.025 to 0.05 KAS and the note's apply later. A merge is 0.011 KAS (m). **The genesis**: the first step
   adds one name, 60 names and 72 outputs, about 258,159 grams at 11 KAS a copy; the least copy stays 7 KAS (it does to
   78 outputs) (c).
8. **First step (S1)**: `KpfBiOut`, the 183 form alone, one leg, no holding fee, K's signature, the pot rule, sizes equal
   or the larger split, the stayers' leave by the mark; the tool's `position out` and the loop's job `sort` for K's own
   positions; about 3,100 bytes by my reading, 6,300 to plan, stack about 200 (e). Then: a standing sort note so that
   anyone sorts an absent K (S2); the 249 cells with the stayers' signatures (S3); fee legs of one fee (S4); both
   stayers behind with entries made one (S5). Ten questions for the founder are in section 10.

## 1. What this rests on

| What | Where | What it gives here |
|---|---|---|
| Three rules in rounds; two rounds leave every user one-sided, 15 positions at most of 200 | `DESIGN-BILATERAL.md` 6 | the sort's shape: merge, net, go out of the middle |
| The pot rule ("a side is no worse at any price where the pot it faces is no smaller") and `Rule::Pot` | `DESIGN-BILATERAL.md` 9.2; `crates/kpf-protocol/tests/research_round4.rs` 59-74 | the rule of 2.2: 91 % of the units held both ways go at entry with margins at one rate, 97 % after a mark (9.3; 11.1) |
| `KpfTOut2`: K alone signs; asks and promised prices; sizes that differ as a part; one leg | `DESIGN-BILATERAL-REST.md` 4.3 | the operation; its signer; **R5**: X can face a Y with nothing (8,468 of 79,272 moves worse at a random price; K above its capped worth in 12,323) |
| Merge and net, by nobody, one key or both by the side times' parity | `KpfBiMerge.sil` 1-35; `docs/spec/scripts/KpfBiMerge.md`; `KpfBiNet.sil` 1-35; `KpfBiMergeBehind`, `KpfBiNetBehind` | rule 1 and 2 are built: 2,445, 3,843, 2,970 and 2,869 bytes (m: manifests); a merge 0.011 KAS (m: `ECONOMICS-AS-BUILT.md`) |
| A part: P1's scaling (`ceil(c (n - u) / n)`, the `k` above 2^31) | `DESIGN-PORTS-LIVE.md` 3 and "As built, parts on the 183 form (P1)" | the split of the larger |
| The ticket's binding `hu = blake2b(push(fixed) + i9(T) [+ push(sid)])`; (D) and (E) | `DESIGN-EXIT-ONE.md` 2.2 | which tickets a re-pairing ends |
| A reserve's rows by market; `F`; notes of kind 33; the payers | `docs/spec/forms.md`, "A position with a switch a side"; `DESIGN-RESERVE-EITHER-SIDE.md` 3.6, 3.8 | 2.5: no reserve spent |
| A partial carried on chain in a carrier's payload; the counterparty's job `close-both` | `DESIGN-EXIT-ONE.md`, "As built, the exit's leftovers" | how stayers sign on the 249 form, with no relay |

What the live forms lack: any operation that changes who faces whom. A participant long with X and short with Y in one
market keeps both margins locked (principle 8) until it closes both, and its closes end X's and Y's positions too.
REST's review R4 (a stranger's gather across markets) is answered by the mark, built; an out is of one market and one
leg, so it does not reopen R4.

## 2. The operations

### 2.1 Going out of the middle, on the 183 form

K long in P against X, short in Q against Y (the mirror is the same with the ways turned); P the position wholly
re-paired, so `n_P <= n_Q` and `u = n_P` (the sender orders the two).

| | Before | After |
|---|---|---|
| X | short `u` at `e_P` against K, margin `m_X`, its ask of K `a_X`, its time `T_X`, letter as in P | **the same leg, letter, margin, ask and time**, against Y: R's fixed part is P's |
| Y (on the `u` units) | long at `e_Q` against K, margin `floor(m_Y u / n_Q)`, ask `ceil(a_Y u / n_Q)` | long at `e_P` against X, margin `floor(m_Y u / n_Q) - diff`, ask carried; its time raised as (D) where its leg changed (2.6) |
| Y (the rest, where `n_Q > u`) | | Q': long `n_Q - u` at `e_Q` against K, the margins and asks less the piece, asks rounded up (P1) |
| K | long `u` at `e_P`, short `n_Q` at `e_Q` | paid `m_KP + floor(m_KQ u / n_Q) + diff` to its key; Q' where it stays |

`diff = quoteAt(u, e_Q) - quoteAt(u, e_P)` for K long in P (the mirror: the two turned). Every end counts a gain as the
difference of two `quoteAt` (`KpfStmtAnswerRow.sil` 290-296), so Y's gain from `e_P` less `diff` is its gain from
`e_Q` **to the sompi, at every price**. Where `diff` is below nothing, K's locked loss, K pays it into Y's margin (from
its pay first, else a coin of its own). Coins: what P and Q hold as margins is what R, Q' and K's pay hold; what an input
holds beyond its margins is the sender's, as at an end's application.

**Example** (c). P: K long 10 at 10.00 against X, K 5.6 KAS, X 10. Q: K short 10 at 10.02 against Y, K 5.6, Y 10.
`diff` 0.2. R: Y long 10 at 10.00 against X, Y 9.8, X 10. The rule (2.2): 9.8 >= 5.6, 10 - 0.2 >= 5.6. K is paid 11.4.
Before and after the coins are 31.2. Had Q been of 25 units (Y 25, K 14), the piece is Y 10 and K 5.6, and Q' is K short
15 at 10.02 against Y, Y 15, K 8.4.

### 2.2 The rule, and why it is the pot rule

A side's due is `clamp(own margin + gain, 0, pot)`. A stayer's own margin and gain are, after, the same line in the
price as before (X untouched; Y struck again with `diff`). So it is due no less at every price exactly where the pot it
faces is no smaller, that is where its new counterparty's worth is no less than its old one's at every price. Worths of
one leg are parallel lines, so this is one comparison of margins, with no price:

- **(i) for X**: Y's margin in R, `floor(m_Y u / n_Q) - diff`, at least `m_KP`;
- **(ii) for Y**: `m_X - diff` at least K's margin on the piece, `ceil(m_KQ u / n_Q)` (rounded up against the out).

Both are needed, and together sufficient: the worths are parallel lines, so where (i) fails by δ there is a band of
prices, those where K's worth in P lies in `[0, δ)`, at which X is due up to δ less; where both hold, no price makes a
stayer's pot smaller. **K under the rule**: where K's counterparty in one line is bust, K is bust in the other (from
(i) and (ii)), so K's straight pay never exceeds what its two lines were worth (c, the model: 0 of 50,520). K is paid
less than its lines' worth where one of its lines is past its own margin: its limit of a position, which it gives up by
signing.

**The model** (c; written for this page): positions of 1 to 100 units at 10 with entries within 1 %, four margins drawn
from 5 to 20 % of the notional, one price drawn within 40 %:

| Rule | Moves it lets | A stayer due less at the price | K paid above its lines' worth |
|---|---|---|---|
| the pot rule (i) and (ii) | 50,520 of 200,000 | 0 | 0 |
| REST 4.3's asks (each new counterparty's margin at least the stayer's ask, here 5 %) | 195,471 | 72,235 | 72,235 |
| the same, prices within 10 %, margins 5.5 to 20 % | 396,127 of 400,000 | 24,243 (6.1 %; 1.43 KAS mean, 5.21 most, on 100 KAS) | the same moves |

**Also held** (each a comparison of numbers in the positions): each stayer's ask carried as its own (X's of Y is X's of
K; Y's of X is its ask of K on the piece, rounded up), and **each stayer held to no more counter margin than before**
(`a_X <= ceil(b_Y u / n_Q)` and `ceil(a_Y u / n_Q) <= b_X`, `b` being K's asks of the stayers); no margin below nothing;
K's pay not below nothing. The prices promised (183, one leg: read by no script) are X's carried and Y's written as a
match writes them from its ask at `e_P`. The rule implies REST 4.3's promised-price check wherever that held for K.

**What the rule costs, and how K meets it** (c, 100,000 draws each, n = 10 at 10):

| Margins | Spread K took | Passes with nothing added | Mean top-up needed (KAS on 100 of notional) |
|---|---|---|---|
| all 9 to 11 % | 10 bp | 20.7 % | 0.780 |
| all 9 to 11 % | 50 bp | 8.2 % | 1.283 |
| K 5.5 to 6 %, stayers 9 to 11 % | 10 bp | 100.0 % | 0 |
| K 5.5 to 6 %, stayers 6 to 20 % | 10 bp | 99.7 % | 0 |
| K 9 to 11 %, stayers 5.5 to 6 % | 10 bp | 0.0 % | 8.706 |

A K that holds more margin than a stayer gives that stayer protection it did not ask for, and it cannot leave without
taking it back. **CHOSEN HERE: K withdraws first, not pays**, because a top-up is a gift to the stayer of the
difference, while K's own withdrawals of both positions to its floor at one grid time (kind 2, built on 183; one
statement each, 0.0196 KAS with its apply and copies, m: P1) bring its margins to the floor and the entries to one
(`diff` then nothing). The stayers' margins then face K's floors, which is near what they asked. The script still
accepts coins K adds to a stayer's margin (they only raise what the stayer is due), and the tool never proposes it.

### 2.3 Sizes that differ: a split of the larger, never a part sold

The larger position (Q) is divided by `u / n_Q`: Y's and K's margins rounded down for the piece (the rest keeps the
sompi), each ask rounded up both ways (P1's `ceil`, the `k` above 2^31). Y's worth over R and Q' is within two sompi of
its worth in Q at any price (`quoteAt` rounds each piece down; c), and both pieces cross Y's line at the same price
within a sompi of the notional.

This is not a part sold (dropped for good: `DESIGN-PORTS-LIVE.md` 3.7): there a leaver sold a piece of its side to a
newcomer and the stayer was split for nothing, at will. Here the split is the price of K leaving the piece in the same
transaction, which the pot rule holds Y harmless for, and the rest (2.6) bounds how often. Y gains a position (it now
faces X and K); 7.4 counts it.

**Fallback.** Where the stack refuses one script (6), the split is a script of its own (`KpfBiOutPart`, K's signature,
the same rest), and `KpfBiOut` takes equal sizes, as REST 4.3 foresaw.

### 2.4 Chains and cycles

- **A chain** (X short against K1, K1 short against K2, K2 short against Y): K1 goes out, then K2; X ends facing Y.
  Each step is one out; each waits the rest of the position the step before wrote.
- **A cycle of three** (X long against Y, Y long against Z, Z long against X, equal units): every one is in the middle.
  Y goes out; X then faces Z in two positions of opposite ways, which a merge and a net end (built). Three transactions
  and no new script. With unequal units a remainder stays, one-sided.
- **A square** (two longs each facing two shorts): nobody is in the middle; it stays, as in `DESIGN-BILATERAL.md` 6.
  A four-party exchange of sizes would leave one position fewer and move four margins by nobody's choice: not designed.

So the sort needs one operation. A script taking three or more positions would cost the stack most (`KpfBiMerge` with
two already asks 172 of 244, m) for what two or three transactions do.

### 2.5 Each kind of position

The three kinds (`docs/PRINCIPLES.md`, the founder's decision of 7 December 2026): both margins in the position (183
bytes); one side behind its own reserve; both behind (these two of 249 bytes). P and Q may be of different kinds; R's
kind follows the stayers' own backing: both in the position, 183; otherwise 249 with each stayer's reserve id.

**What a reserve keeps.** Four rows, one market each: net units, gross units, what the legs were entered at; the
basis; `F`, the floors of its open legs; the ledger (`docs/spec/forms.md`). **No row is of a position or a counterparty.**

| Who is behind | What the re-pairing does to that reserve | A spend of it? |
|---|---|---|
| a stayer, kept at its entry | nothing: same units, same entry, same market; its 1 KAS least (`BEHIND_LEAST`) moves with it into R | no |
| a stayer split | nothing in the reserve (units sum the same); the new position needs one more least of 1 KAS, which K brings and which goes into that reserve at that position's end | no |
| a stayer struck again | its basis, the row's entered-at and `F` would move, and `diff` in or out: the mark's apply (`KpfBiApplyWithdrawBehind`, 5,354 bytes, m) | **refused**: never designed |
| K, in one position or both (one reserve) | its pieces leave by one note of kind 33: root the chain of the pieces (the second turned where K's letter differs, as a merge turns), payee its own reserve, asking nothing, holding K's pay, its leasts and the applier's 0.2 KAS; the payer (`KpfResApplyLeftBilateral`, `KpfResApplyLeftManyBilateral`, built) takes the units, gross, entered-at and floors off and adds the coins; under a call, as `KpfBiNetBehind`'s notes are taken | no; the note is applied later |
| K, behind two reserves | which reserve owns `diff` depends on a price | **refused** |

K's equity in its reserve is unchanged at every price: its two pieces were worth `diff` together at any price, and
`diff` comes in as coins (or, where it is K's loss, K pays it to the stayer from its own coin and the reserve is relieved
of the same).

**The rule over every cell.** The stayer struck again is the larger position's (Q's); where that stayer is behind its
reserve, only equal entries pass. A stayer signs where its counterparty before or after is a side behind a reserve, or
where its position lacks the mark; K signs always.

| Cell (P; Q) | R | Who is struck again | Signatures (3.1) |
|---|---|---|---|
| 183; 183 | 183 | Y | K; a stayer without the mark |
| K in the position against X (183); K behind against Y (249) | 183 | Y | K; Y (it faced a reserve) |
| K in the position against X behind (249); K in the position against Y (183) | 249, X behind | Y | K; Y (its counterparty becomes a side behind; a 183 stayer never faces one unsigned: RE-3) |
| K behind in both; X and Y in the position | 183 | Y | K; X and Y (each faced a reserve) |
| K behind in one or both; one stayer behind | 249 | the stayer in the position (its position the larger) | K; both stayers |
| any; both stayers behind | 249, both behind | nobody: only where the entries are one | K; both stayers |

### 2.6 Times, rest, and what is refused

- **The rest.** The transaction's lock time is at least 600 DAA after P's landing and after Q's
  (`tx.daa >= OpTxInputDaaScore(j) + 600`, as the exposure rule's take reads its reserve's: `KpfResTakeLeg.sil`
  188-198), and at or after both position cooldowns. R and Q' are new outputs: they rest again. An addition re-lands a
  position: the stayer's own act delays an out.
- **Times.** X's side time is carried. Y's (in R and in Q') is carried where its leg is unchanged (equal sizes and
  equal entries), and otherwise raised as (D) raises one: the later of it and the lock time, one more where the parity
  would change, and 2 (`DESIGN-EXIT-ONE.md` 2.2). A past time: it holds Y's next statement at most one grid time. K's
  times leave with it: unlike a hand-over, nobody takes K's side, and the out states nothing, so the out does not wait
  for them. R's position cooldown is the later of P's and Q's (nothing new: the rest bounds respends).
- **The count.** R and Q' carry `1 + 1000 m`, `m` 1 where both P and Q carried the mark; a stayer that signed without
  it leaves R unmarked.
- **Refused**: not two positions of one leg (111 bytes: a fee leg of 129 is refused by its length); the terms (90 bytes,
  and 93..120) or the leg's head (market, committee, scale, limit) differ; K not one side of each, or not of opposite
  ways; X is Y (that is a merge and a net), or either is K; `n_P > n_Q`; a position under a statement (it is not a
  position then); the rest; (i), (ii), the asks' burdens; a margin or K's pay below nothing; an input holding less than
  its margins; outputs under the id other than R, Q' and the copy; no signature of K; no signature of a stayer whose
  position lacks the mark.

## 3. Who signs

### 3.1 The choice

| | Nobody (an Executor, a tip) | **K alone** (REST 4.3) | The stayers |
|---|---|---|---|
| Stayers protected by | the script (2.2) | the script (2.2) | their own judgment |
| K protected by | nothing: re-paired where one line is past its margin, it pays that line's loss out of the other's gain (3.2) | its signature | its signature |
| Who must be online | nobody | K, or its standing note (S2) | three keys |
| Fits | none (S2's note is K's leave given beforehand) | **183** | 249, where a reserve's backing changes hands |

**CHOSEN HERE: K always; a stayer only where the script cannot hold its guarantee**, because the pot rule holds a
stayer price-free only where its counterparty before and after both keep their margins in the position and the stayer
let its position be rearranged (the mark). Everywhere else a guarantee would need a price and the reserves shown.

### 3.2 What an Executor could do with no signature

- **To K** (c): K long 10 at 10 against X (X 30 KAS, K 10) and short 10 at 10 against Y (Y 10, K 10). (i) and (ii)
  hold. At 11.5, K's line against X is worth 25 and its line against Y nothing (it lost 15 of its 10): 25 together.
  Re-paired, K is paid 20. Y, who would have been short 5, is whole; the 5 is K's. A re-pairing sent at such a moment by
  anyone takes from K what principle 8 lets it keep: margins position by position, moved by its own hand.
- **To a stayer, under asks alone** (R5): K, whose line against a bust Y is past Y's margin, leaves; X now faces Y.
  X's ask is met in coins and X is short of its gain beyond Y's margin. The pot rule closes it (2.2, the table).
- **To a stayer's tickets**: see 5.1 and 7.3.

### 3.3 The guarantee each stayer keeps

| Its | Kept how |
|---|---|
| worth at every price | its margin moved by exactly `diff` where struck again (2.1) |
| counterparty's margin and line | (i), (ii): the new counterparty's worth no less at every price, so its line is no nearer |
| ask (counter margin) and burden | carried, and no larger burden (2.2) |
| price it was promised | implied by (i) and (ii) wherever K kept it; Y's written as a match writes it |
| holding fee terms | the first steps take no fee leg; S4 only one fee number on both sides (5.3) |
| exit ticket | kept whole for the stayer kept; ended for the other and renewed by its loop (5.1) |
| kind of counterparty | a side in the position stays one, unless the stayer signs (2.5) |

## 4. The sort itself (off chain)

### 4.1 What it reads and how it groups

From the Indexer (`registry sync`): every live position (form, keys, each side's backing, legs, margins, asks, counts
and marks, side times, position cooldowns, landing), statements pending, tickets and offered sides (told apart: EXIT-ONE,
"The Indexer: a ticket told from an offered side"), reserves called or not. **Eligible**: one leg, no fee (S1 to S3),
not under a statement, rested 600 DAA. **Groups**: one terms (201 bytes) and one leg head.

### 4.2 A round (one a minute at most)

1. **Pairs first.** Where two keys hold several positions in a group: merge (`KpfBiMerge` by nobody where both sides'
   times are even and the positions rested, else by the side whose time is even, else proposed to both) and net to one
   leg (`KpfBiNet`). On the 249 form legs of one direction stay apart (`KpfBiNetBehind` joins none), so pairs are merged
   there only after the outs, which take one leg.
2. **Middles.** For each K with long and short positions in a group, every pair (P, Q) with X not Y: compute (i), (ii),
   the burdens, K's pay, and which stayer would lose its ticket. Order: **equal units first** (two of K's positions go,
   no stayer gains one); then **the largest `u`**; where sizes are equal, **the stayer holding a ticket is kept**; pairs
   needing coins added are skipped. A position is in one transaction a round; K's outs on disjoint pairs go together.
3. **Withdrawals first** (`--withdraw-first`, 183): where most of K's pairs fail because K holds more than its stayers,
   K's loop states withdrawals of those positions at one grid time; the outs follow once they are applied.
4. **Again.** Positions written in the round (R, Q') rest a minute; new pairs of one key pair are merged in the next.
   The sort stops where no middle has a pair that passes, or at `--rounds`.

### 4.3 The model's results (c)

Two book shapes; merge and net as one step a pair; outs as 2.1 with the pot rule; withdrawals first where it fails
(K's margins to a floor of 5.5 %, the entries one).

| Books | Positions before | After merges and nets alone | After the sort | Both ways after | Most a participant | Rounds |
|---|---|---|---|---|---|---|
| 300 of 3 to 8 participants, 20 to 200 positions, margins 9 to 11 % (`DESIGN-BILATERAL.md` 6's shape) | 33,089 | 3,966; 1,463 of 1,656 both ways | 1,847; 15 at most a book | 0 of 1,656 | 6 | 6 |
| 50 markets of 40 (4 quote both ways at 5.5 to 6 %, the rest 6 to 20 %, one way nine fills in ten), 1,000 fills each | 50,000 | 24,167; 1,998 of 2,000 both ways | 14,046 | 0 of 2,000 | 24 | 13 |
| the same without withdrawals first | 50,000 | | 17,639 | 1,720 of 2,000 | 27 | 9 |

In the market a sort takes, per market, 705 merges, 404 nets, 332 outs (318 with a split) and 438 withdrawals, and 43 %
of the margins locked in positions come back (112,555 to 64,122 KAS a market). Outs alone barely lower the count (a
split keeps it); they make every participant one-sided and give merges their pairs. Without K's withdrawals the pot rule
refuses most outs: nets leave positions over-margined, and over-margined middles cannot leave.

### 4.4 What it costs, who pays, and why it pays

| Operation | Bytes | Fee at the floor | Source |
|---|---|---|---|
| out, 183 | 5,000 to 8,500 | 0.015 to 0.023 KAS (2.5 grams a byte, and the copy's 0.002) | e |
| out, 249, K behind | the same and a note | 0.025 to 0.05 KAS: the note holds 1.2 KAS and K's pay, 33,333 grams at 1.2 KAS alone | e, c |
| the note's apply | about 9,000 | about 0.024 KAS | e (`KpfResApplyLeftManyBilateral` 7,136 bytes, m) |
| merge | 4,330 | 0.011 KAS | m |
| K's withdrawal first (183) | 4,987 and 2,691 | 0.0196 KAS each with copies | m (P1) |
| a stayer's ticket renewed | | 0.0434 (`replace`); a new one 0.0834 | m (EXIT-ONE IR14-5) |
| a partial carried on chain (249 signatures, a proposal) | a close by both's: 2,368; 3,327 (an out's larger) | 0.0053; 0.0072 KAS (an out's about 0.01) | m (EXIT-ONE leftovers); e |

Storage: R, Q' and the copy written again weigh 40,000 / v grams at v KAS (R of 20 KAS: 2,000), under the compute
mass unless a position holds under 2 KAS (c).

- **Who pays.** K: its loop sends, or it signs a proposal that names a tip to the proposer (0.01 KAS proposed; any key
  may propose, the partial carried on chain, since the founder allows no relay). An Executor is paid by the act, at a
  sum K writes (principle 5).
- **Why it pays.** Per out K's two margins on `u` come back at once (2 x 5.5 to 6 % of the notional for a lean K) and
  K has nothing to close later. In the market model the sort costs about 19.2 KAS a market beyond merges and nets
  alone (outs 6.6, the extra merges 2.1 and nets 1.9, withdrawals 8.6) for 202 positions fewer: 0.095 KAS a position.
  Each position fewer saves its close later (0.0196, m), and where both sides keep stops two tickets (0.0834 each and
  1 KAS of coins each): 0.186 KAS. Where nobody keeps stops the sort costs more in fees than closing later, and pays in
  margins and in positions watched.
- **What a participant can refuse.** An order without the mark (`--market-only`) makes positions that are re-paired
  only with its signature (S1: the mark is the leave). On the 249 form a stayer whose backing changes always signs.
  K is never re-paired without its signature or its standing note.

## 5. Interactions

### 5.1 Exit tickets

A ticket binds `hu = blake2b(push(fixed) + i9(T) [+ push(sid)])` and the key at the side's letter
(`DESIGN-EXIT-ONE.md` 2.2). "Operations take priority and end the user's own ticket" (the founder's direction).

| Ticket | At an out | Why |
|---|---|---|
| K's, on P and Q | dead; K's loop cancels them | another key at its letter |
| X's (kept whole) | **stands** | R's fixed part, X's letter, `T_X` and (249) X's `sid` are P's; an execution in flight on P fails and is stated again on R |
| Y's (struck again or split) | ends | its fixed part moves; `T_Y` raised, so no dead ticket of Y's comes back by a later out at the old entry (IR12-9) |
| an offered side (a sale) of X or Y | ends | its note binds both keys (`docs/spec/forms.md`, "The note of an offered side") |
| after K's withdrawals first | X's and Y's end at the withdrawals ((D)); the out then ends neither where the two legs are the same bytes (equal sizes, one entry, Y at the same letter) | Y's leg, letter and time unchanged |

**Renewal.** Each stayer's loop places its ticket again at the levels it keeps once it reads R and Q'; the sort's loop
proposes nothing for a minute after, so a loop renews once a round, with `replace` and `placeMany`.

### 5.2 Marks, parts, statements, liquidations

- **Marks.** On 183 the entries may differ (`diff`). On 249 a side behind is never struck again, so where both stayers
  are behind the entries must be one; K's own marks of both positions at one grid time make them so (built for one side
  behind; for both behind, the marks' cell c is not built: S5).
- **Parts.** P1's scaling is the split's. A part stated on P or Q is a statement: the out waits for it.
- **Statements pending.** A position under a statement is not a position: no out takes it. An out and a statement
  built on P race; the first to land stands. A stayer's statement that loses is stated again on R at the next grid
  time (10 s).
- **Liquidations.** A liquidation stated first stands. An out can take K away from a liquidation X has not yet stated:
  X loses a fee it might have earned (50 bp of the notional, 0.5 KAS on 100), not a due; by (i) its new counterparty
  is no nearer its line than K was. Y's own line is unchanged (same worth, same notional); X, not K, may now liquidate it.

### 5.3 Holding fees

A fee is one signed number the two sides agree at entry (principle 5). X agreed `φ_P` with K, Y `φ_Q` with K; R has one
leg and one fee. **A re-pairing changes nobody's fee terms, so it takes fee legs only where `φ_P = φ_Q`** (anchored on
the direction, as the forms read it). Then X's leg is P's (fee and clock with it) and Y is struck again on both its
entry and its clock: its margin moves by `diff` and by what the fee comes to between the two clocks (`φ u Δt / day`, no
price). **Where the fees differ, no re-pairing**: neither stayer can be given the other's. On 249 a fee K's reserve pays
holds thirty days in `F`; its pieces' bounds leave with the note, as at a net. Step S4.

### 5.4 The exposure rule, the committee, calls

- **The exposure rule** (`docs/RESEARCH-RESERVE-EXPOSURE.md`): a re-pairing is no entry. No order, no rest of an order,
  no unit added to any reserve: K's reserve loses units, a stayer's is untouched.
- **The committee**: one terms, one committee. No price is read on any cell; on 249 the stayers' loops judge at their
  own readings, and the committee is asked only where a mark (S5) is disputed.
- **A called reserve.** K's note to a called reserve is taken by the payer's call path, as a net's. A stayer behind a
  called reserve: the other stayer signs, and its loop refuses (a rule of the job). Anyone's close of a called reserve's
  side races an out like any statement.

## 6. Scripts, and the genesis

No built script changes. `KpfStmtApply`, the payers, merges and nets serve as they are.

| Script | Step | What | Mine | To plan (copied + 4 x new) | Stack (e) |
|---|---|---|---|---|---|
| `KpfBiOut` | S1 | two 183 positions of one leg in; R and Q' out; K paid; (i), (ii), burdens, the split, times, the rest; K's and the unmarked stayers' signatures | 3,100 | 6,300 (about 2,000 of `KpfBiMerge` and 4 x 1,100) | about 200 |
| the same, with the sort note | S2 | a note of tag 31 by K (`to` a sort mark, the group and a fee), shown and spent in place of K's signature | +400 | +1,600 | +6 |
| `KpfBiOutBehind` | S3 | 183 or 249 in (one at least 249); R of either form; K's note of kind 33; leasts; stayers' signatures by cell (2.5) | 3,800 | 7,500 (about 2,700 of `KpfBiMergeBehind` and `KpfBiNetBehind`, 4 x 1,200) | about 215: **the doubt** |
| `KpfBiOutHoldingFee`, `KpfBiOutHoldingFeeBehind` | S4 | legs of 129 bytes, one fee; the clock struck with the entry | +600 each | +2,400 each | +8 |

`KpfBiMerge` asks 172 with twelve arguments, `KpfBiMergeBehind` 188 (m); `KpfBiOut` takes about the same twelve
(`who, ageb, slotLen, terms, mp, lp, mq, lq, f, sk, sx, sy`) and more arithmetic. If `KpfBiOutBehind` passes 230, it
divides by whether K is behind (two scripts), and the split goes to `KpfBiOutPart` (2.3).

**The genesis** (c; 59 names and 71 outputs now, 254,523 grams at 11 KAS a copy, least copy 7 KAS, m): one copy each
(an out has no deadline, so no four copies).

| After | Names | Outputs | Grams at 11 KAS | Least copy |
|---|---|---|---|---|
| S1 | 60 | 72 | about 258,159 | 7 KAS |
| S3 | 61 | 73 | about 261,796 | 7 KAS |
| S4 | 63 | 75 | about 269,068 | 7 KAS |
| S2, S5 | no name | | | |

The least copy stays 7 KAS to 78 outputs (c: N x 4 x 10^12 / 450,000 sompi, rounded up to a whole KAS, the tool's rule).

**The tool.** `position out --long P --short Q [--units N] [--withdraw-first]`, told before it is signed: the stayers,
who is kept and who struck again, the units, `diff`, K's pay, which tickets and offered sides end, the rest's wait.
The loop's job `sort` (K's own positions; `--rounds`, `--top-up-max 0`) and, for S3, a stayer's job `sort-sign` (signs
a carried partial where its new counterparty is above its line at the loop's reading and holds at least its ask, its fee
is kept and its pay is exact; refuses one that spends any other position of its key, as `close-both` does). The Indexer
reads an out by one reader beside `after_of`.

**Tests to write.** `sort_engine.rs`: the out at the engine, each of (i), (ii) and the burdens a sompi short refused and
exact passed; `diff` both signs; the split's margins and asks at random and past 2^31 units; the rest a DAA short; each
refusal of 2.6; 10,000 random outs with each stayer due no less at 41 prices and the coins summed; X's ticket executed on
R and Y's refused; sizes and stacks. `sort_cli.rs`: `position out` told and refused; the job `sort` merging, withdrawing
first and sending outs; the Indexer rebuilding R and Q'. Run with
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test sort_engine` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test sort_cli`.

## 7. Safety and economics

### 7.1 Lied prices

None on 183 and none on 249: the out reads no price. `diff` is computed from entries in the positions' bytes. A lie in
a position's past (a statement of K's nobody disputed, which may write any legs: review T29-9) is only a leg by the time
of the out: the leg's head must be Q's, the stayer struck again is moved by `diff` against its entry to the sompi (K
paying where that is K's loss), an entry far from Q's sends a margin or K's pay below nothing and is refused, and (i)
holds X to a counterparty no weaker than K (a K drained by its own lied withdrawal holds little, so Y passes easily).
Unlike a merge, an out writes no side time of K's into anyone's side (the merge's odd-time rule, review T32-2, guards a
stater's own time, which here leaves with it). The marks of S5 carry `DESIGN-MARK-LIVE.md` 4.1's bounds, unchanged.

### 7.2 Races

An out spends P and Q; so do a statement, an addition, a hand-over, a taking, a merge and anyone's close of a called
reserve's side. The first to land stands; the loser is built again (3 to 5 s an operation, m: LIVE-34 to -36). No out
can hold a stayer's statement more than once a minute a position (the rest), and only K can send one.

### 7.3 Griefing (review IR12-6's concern)

To end Y's stop again and again, an attacker must be the middle against Y each time: hold the larger position against Y
and a fresh opposite position against someone else (its own second key) for each out. Per ended ticket (e): a match of
its two keys (two orders and a match, about 0.06 KAS with the orders' storage) and the out (0.02), at most once a minute a
position of Y's; Y's loop renews for 0.0434 (m) and its stop is down 3 to 5 s. The attacker also locks margins facing Y
that (i) holds no smaller than its own in the position it leaves. Against IR12-6's case (a hand-over every 10 s for a
fee) it is six times rarer and costs about twice what it costs the victim. X's ticket (the side kept whole) it cannot
end at all.

### 7.4 Rounding, and worst cases (c)

- `diff` exact; Y's two pieces within two sompi of its one position at any price; asks scaled up; K's piece in (ii)
  rounded up against the out; the split's margins down for the piece. No coin made or lost.
- A stayer under REST 4.3's rule: due less at the price in 6.1 % of moves within 10 %, up to 5.21 KAS on 100 of
  notional. Under the pot rule: never.
- K under the pot rule: paid no more than its lines' worth at any price; less where one line is past its own margin
  (3.2's 5 KAS).
- A split adds one position to the larger's stayer: a close later (0.0196, m) and, if it keeps stops, a ticket (0.0834,
  m).
- A stayer loses a liquidation fee it had not stated: 50 bp of the notional at the most.
- A stayer struck again whose margin falls by `diff`: its worth unchanged; its margin is lower by K's spread (0.2 KAS on
  100 at 20 bp), which (i) holds no lower than what K held against X.

## 8. The first step, and the order

**First step, S1** (smallest useful piece): `KpfBiOut` on the 183 form, one leg, no fee, K's signature, the pot rule,
equal sizes or the larger split, the stayers' leave by the mark; `position out`, the job `sort` with
`--withdraw-first`, the Indexer's reader; the tests of 6. One new script (6,300 bytes to plan), one name, no built script
changed, about 0.02 KAS an out. It serves the main path (`GOAL.md`'s amendment: two participants who each keep margin
in the position; principle 6's nine tenths) and every participant that quotes both ways.

| | Built | Usable after it | Waits for |
|---|---|---|---|
| 1 | this page read by a reviewer | | |
| 2 | **S1** | a middle on the 183 form leaves both ways in one transaction; its stayers keep their positions | the review |
| 3 | S1 run on testnet-10 with P1 | the counts of 4.3 against real books: how many middles, how often (i) and (ii) pass | a node |
| 4 | S2, the sort note | an Executor sorts a K that is away, for the fee K wrote | S1's run |
| 5 | S3, `KpfBiOutBehind` with the stayers' signatures | a middle behind its reserve leaves both ways; its floors come back | run W3 (the 249 form on a node) |
| 6 | S4, fee legs of one fee | | P2 and the fee marks |
| 7 | S5, both stayers behind with entries made one by marks | | the marks' cell c |

**Why this order.** S1 needs nothing but what is built and serves most positions. S2 before S3, because the founder's
model is that the Executor sorts, and S2 is what lets it without K online. S3 after run W3 (principle 7: the skeleton
before features). S4 and S5 each wait for what they read.

## 9. What is dropped

- **REST 4.3's rule as written** (`Rule::Rebased`, asks and promised prices): replaced by the pot rule (R5 closed).
- **`DESIGN-BILATERAL.md` 6's "each a transaction nobody signs"** for going out of the middle: K signs, or its note.
- **Operations of three or more positions** (chains, cycles, the square's exchange): repeated outs, merges and nets.
- **Striking a side behind again**: no re-pairing spends a reserve.
- **A price read by a re-pairing**, on any form.
- **Re-pairing legs of several legs or markets, or of two fee numbers**: a position of several legs is netted first or
  stays; two fees never.
- **Parts sold** stay dropped (2.3: the split exists only inside an out).
- **Top-ups proposed by the tool**: the script accepts coins added to a stayer; the tool withdraws first instead.

## 10. Questions for the founder

1. **Must a re-pairing keep every stayer due at least as much at every price, so that a middle holding more margin than
   its stayers withdraws first?** Recommended: yes; asks alone leave a stayer facing a counterparty already bust (6.1 %
   of moves within 10 %).
2. **Does the middle alone sign on the 183 form, the stayers not at all where their positions carry the mark?**
   Recommended: yes; a re-pairing by nobody takes from the middle the limit of each position.
3. **Is the mark (every order's default) also a stayer's leave to be re-paired without its signature, with
   `--market-only` keeping a position out of both?** Recommended: yes; a new bit would change the four matches and
   every reader of the count.
4. **On the 249 form, does every stayer whose counterparty is or becomes a side behind a reserve sign, its loop doing it
   within its own rules?** Recommended: yes; no script can weigh a reserve against coins without a price. The
   alternative is the middle's marks first and a re-pairing within two minutes of them, with no stayer signing.
5. **Does a re-pairing end only the ticket of the stayer it strikes again or splits, with nothing paid to it for
   renewing?** Recommended: yes, as merges and nets do; paying it would make closing cheaper than leaving for the middle.
6. **Does a position rest a minute (600 DAA) before a re-pairing takes it?** Recommended: yes; one ended stop a minute a
   position at most.
7. **Are positions with a holding fee re-paired only where both fees are the same number, and never otherwise?**
   Recommended: yes, as step S4.
8. **Should a participant be able to leave a standing note that lets anyone re-pair its positions for a fee while it is
   away?** Recommended: yes, as step S2: it is what makes the Executor's sort real.
9. **May the middle's re-pairing split the larger position of a stayer (the piece facing the other stayer, the rest
   staying with the middle) without that stayer's signature?** Recommended: yes; it is held harmless by the rule and
   bounded by the rest, and without it few re-pairings exist.
10. **Is S1 built after this page's review and run on testnet-10 with parts P1, before run W3?** Recommended: yes; it
    changes no built script and no 249 byte; S3 waits for W3.

## 11. Not known

- Every byte and stack here: nothing was compiled. The first doubt is `KpfBiOutBehind` (about 215 of 230), then
  `KpfBiOut` (about 200).
- How many middles real books hold, and their margins against their stayers': the pass rates of 2.2 and 4.3 are of
  drawn margins.
- Whether stayers' loops on the 249 form are online enough to sign (S3); if not, the marks' alternative (question 4).
- Whether a node relays an out of 8.5 kB and a `KpfBiOutBehind` with a note at the floor, as it relays the heaviest
  match (15,514 bytes, m: `DESIGN-MARK-LIVE.md` 10).
- The sort note's form (S2): which group it names, how its fee is held, whether one note serves many outs.
- How the sort meets a default handled in steps (a liquidation with a cut, the goal's fifth row) and options and token
  legs, none built on the live forms.
- The model of 4.3 nets a pair in one step and splits at once; real rounds wait the rest and the withdrawals' minute,
  so 13 rounds are about 15 to 30 minutes (e).
