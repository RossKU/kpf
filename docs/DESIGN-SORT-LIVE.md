# Design: the sort on the live forms (8 December 2026, second writing)

Status: a design on paper by one protocol designer, at branch `par/sort` from `b564d75` (first writing `d76727a`; this
second writing after review IR18, `docs/audit/REVIEW-IR18-sort-design.md`, at `717b6be`). **S1 is built** (10 December
2026, branch `par/sorts1`): "As built, S1", at the end, holds over every section above it where they differ, and the
body is corrected in place where the build found it wrong, each change marked "(As built, S1)". Run on no node. The loop's
merge and net are on by default in the participant's own loop: "As built, the merge by default", after it. **Section
12 says what the second writing changed**; where the body was wrong it
is corrected in place, each change marked with its finding (IR18-n) or "12.3" for the gap found while correcting.
`docs/PRINCIPLES.md` holds over this page. It answers the founder's model: a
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
model written for this page (described where used, the sort's in 12.6; nothing of it is in the repository); **(m)**
measured or read, with where; **(e)** estimated; **(a)** assumed. Bytes are given twice: my reading, and the copied part
plus four times the new part (`docs/DESIGN-MARK-LIVE.md` 3.9's rule; plan on the second: parts P1 landed at 1.4 to 1.6
times my reading). Stacks are of the engine's 244 against the project's budget of 230. Fees are at the relay floor, 100
sompi a gram of a transaction's largest mass; a covenant output of v sompi weighs 4 x 10^12 / v grams of storage, a
plain one 10^12 / v.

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
   the rest staying a position of K and its stayer, **each piece holding at least 1 KAS of the split stayer's margin
   unless that stayer signs** (IR18-1). **Chains and cycles need no operation of their own**: outs one after
   another, and a merge and a net where a cycle closes on one pair (2.4). Nothing takes three positions at once.
2. **The rule is the pot rule of `DESIGN-BILATERAL.md` 9.2, not REST 4.3's asks.** Each stayer's new counterparty holds,
   after, at least what K held against it: `m_Y(after) >= m_KP` and `m_X(after) >= m_KQ(piece) + diff`. Then each stayer
   is due no less at every price, and K is paid no more than its two lines were worth at any price (proved in 2.2; c: 0
   of 50,520 random moves at prices within 40 %), **less what the least-payment rule moves** (a due below 0.1 KAS is paid
   to the other side at every end): X up to 0.0985 KAS short, the split stayer up to 0.149, K up to 0.0989 above its
   lines' worth (IR18-1, the review's c). REST 4.3's rule (asks and promised prices) leaves a stayer facing a
   counterparty already bust (its review's R5): in the same model a stayer is due less at the price in 6.1 % of moves
   within 10 %, up to 5.21 KAS on 100 KAS of notional (c). **The cost of the rule**: K must hold no more margin than its
   stayers; a K that posts lean margins passes nearly always (c: 100.0 % at 5.5 to 6 % against stayers at 9 to 11 %),
   one at the stayers' rate seldom (20.7 %), and such a K first withdraws both positions to its floor at one grid time
   (two statements of its own, built), which also makes the entries one. **The asks** (each stayer held to no more
   counter margin than before) are compared with the floor a withdrawal asks at R's entry (12.3): as first written they
   refused every out whose two positions were entered at different prices, 2.1's example among them, and the model's
   every out.
3. **Who signs: K always; a stayer only where no script can check its guarantee.** K signs because a re-pairing by
   nobody takes from K the limit of a position (it then pays one line's loss beyond its margin out of the other line's
   gain: 3.2). A stayer whose position carries the mark (every order's default) is held by the pot rule and does not
   sign; one whose position lacks the mark signs. **On the 249 form a stayer whose counterparty becomes a side behind a
   reserve signs** (first written "is, or becomes": K behind is now refused, item 4): no script compares a reserve's
   backing with coins, or two reserves, without a price and the reserves shown. Its loop signs within its own rules, as
   the counterparty's loop signs a close by both. **K's loop signs an out only to send it at once** (IR18-3: a signed
   out left standing is an option on K's limit for whoever holds it); an Executor may propose one, carried unsigned on
   chain, for a tip K's loop signs (S2, 12.4). K pays the transaction and any tip it names (principle 1: no party clears
   for others). **Without K's loop no out takes K's positions** (12.4: the only bound that could stand in for K's
   signature is a committee price cited in the out).
4. **The 249 form needs no reserve's spend, and K behind a reserve is not re-paired** (IR18-2, chosen in 12.5). A
   reserve's rows are by market, not by position or counterparty: a stayer behind whose leg moves to another
   counterparty at its own entry leaves its reserve's rows, basis, floor `F` and ledger as they were. A K behind its
   reserve in either line leaves by its marks, closes and nets: an out would set a stayer's claim on that reserve
   against another stayer's debt to it, which under a call moves value from the reserve's claimants to a stayer, and
   no script can tell a called or failing reserve without showing it or a price. **A side behind is never struck again**
   (that would move its reserve's basis, gross and `F` and coins in or out: the mark's apply, a reserve spent); so the
   stayer struck again is in the position, or the entries are one.
5. **Tickets.** The stayer kept whole keeps its exit ticket through the out: R holds its fixed part, letter and time
   unchanged, so `hu` still matches and an execution in flight is stated again on R; **it ends at R's next merge**
   (IR18-6). The stayer struck again or split loses its ticket, as at a merge or a net, and its loop renews it (0.0434
   KAS a `replace` at 1 KAS of ticket coins, m), and places one more on the split's new position (0.0834 and 1 KAS).
   **A position rests 600 DAA (a minute) after it landed before a re-pairing takes it**, so one participant's stop is
   ended this way at most once a minute a position, each time costing whoever does it a fresh opposite position (7.3).
6. **The sort itself** (off chain, K's own loop, or an Executor's proposals that K's loop signs): per group of one terms
   and one market, rounds of a minute: each middle withdraws every position of the group to its floor at one grid time
   first (built; IR18-6), then its outs, equal sizes first, then the largest; merges and nets of each pair's positions
   by the loops of their keys (built; after a withdrawal the stayer's key, since K's time is odd for good). In the model
   of 12.6 (50 markets of 40 participants and 1,000 fills each, every step said there; IR18-5), merges and nets alone
   leave 326 to 505 positions a market with 31 to 39 of the 40 participants both ways; withdrawals alone bring back 48
   to 56 % of the margins in positions and leave the count; the sort leaves 244 to 333, 0.6 to 3.8 of 40 both ways, and
   64 to 66 % of the margins back, **of which the outs' own share is 9 to 16 points** (11,600 to 14,700 KAS a market),
   in 12 to 14 rounds at most (c).
7. **Costs** (e): an out about 0.027 KAS at the relay floor (one transaction of about 10.6 kB at the plan's bytes); a
   merge 0.011 KAS (m). Where every side keeps a stop, the outs cost a market 37 to 53 KAS more than withdrawals alone
   (fees 6 to 9, tickets 32 to 44, the stayers' part about 0.17 KAS an out) and free 11,600 to 14,700 KAS of margin:
   worth it by margins and by the 165 to 344 KAS of ticket coins fewer at the end, never by fees (12.6). **The
   genesis**: one name more, 61 names and 73 outputs, about 261,795 grams at 11 KAS a copy; the least copy stays 7 KAS
   (it does to 78 outputs) (c); `library create` writes three more copies of `KpfBiOut` (four, IR18-4; 21 KAS). *(As
   built, S1: the live library was 56 names since one book a market, so 57 and 67 outputs, 239,978 grams at 11 KAS; the
   least copy stays 6 KAS, and the three copies put 18 KAS away. An out is about 5 kB and 0.010 KAS, not 10.6 kB and
   0.027.)*
8. **First step (S1)**: `KpfBiOut`, the 183 form alone, one leg, no holding fee, K's signature (its loop's, at sending),
   the pot rule, the asks against R's floor, sizes equal or the larger split above a piece's least, R's leg held to its
   bound, the stayers' leave by the mark, four copies; the tool's `position out` and the loop's job `sort` for K's own
   positions. About 3,900 bytes by my reading, 8,500 to plan, stack 195 to 230 (e): it fits in bytes, and in the stack
   only on the line, with a fallback said (12.8). *(As built, S1: 3,027 bytes and a deepest stack of 182 of 244 (3,165 and
   183 after review IR21), one
   script; the fallback `KpfBiOutPart` is not needed.)* The full list of what it checks is 12.2. Then: an Executor's
   proposals that K's loop signs (S2, tool only); a middle in the position in both lines facing a stayer behind, with
   that stayer's signature (S3); fee legs of one fee (S4); both stayers behind with entries made one (S5). Twelve
   questions for the founder are in section 10.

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
| Y (the rest, where `n_Q > u`) | | Q': long `n_Q - u` at `e_Q` against K, the margins and asks less the piece's (the piece's asks rounded up, so the two sum to the whole: IR18-9); Y's margin in each at least 1 KAS unless Y signs (IR18-1) |
| K | long `u` at `e_P`, short `n_Q` at `e_Q` | paid `m_KP + floor(m_KQ u / n_Q) + diff` to its key, or into Y's margin in R where that is below 0.1 KAS (IR18-9); Q' where it stays |

`diff = quoteAt(u, e_Q) - quoteAt(u, e_P)` for K long in P (the mirror: the two turned). Every end counts a gain as the
difference of two `quoteAt` (`KpfStmtAnswerRow.sil` 290-296), so Y's gain from `e_P` less `diff` is its gain from
`e_Q` **to the sompi, at every price**. Where `diff` is below nothing, K's locked loss, K pays it into Y's margin (from
its pay first, else a coin of its own). Coins: what P and Q hold as margins is what R, Q' and K's pay hold; what an input
holds beyond its margins is the sender's, as at an end's application.

**Example** (c). P: K long 10 at 10.00 against X, K 5.6 KAS, X 10. Q: K short 10 at 10.02 against Y, K 5.6, Y 10.
`diff` 0.2. R: Y long 10 at 10.00 against X, Y 9.8, X 10. The rule (2.2): 9.8 >= 5.6, 10 - 0.2 >= 5.6. K is paid 11.4.
Before and after the coins are 31.2. Had Q been of 25 units (Y 25, K 14), the piece is Y 10 and K 5.6, and Q' is K short
15 at 10.02 against Y, Y 15, K 8.4. (12.3: with every ask at the maintenance, Y's ask of K, 5.01 KAS, is above K's ask
of X, 5.00, so the asks as first written refused this example; it passes the corrected comparison, the floor at R's
entry being 5.5.)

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

**The limit of the guarantee: the least payment** (IR18-1). Every end adds a side's due below `PAY_MIN` (0.1 KAS) to the
other side's (`KpfBiAnswerClose.sil` 349-358). So "no less at every price" holds less what that rule moves: X can lose
the crumbs of K's due it would have been paid in P (up to 0.0985 KAS), the split stayer two pieces each just below 0.1
where its whole was above (up to 0.149), and K can be paid up to 0.0989 above its lines' worth (the review's c, 1,068,829
checks). *(As built, S1: 0.149 was the most the review's draws found, not a bound: two pieces each below 0.1 KAS lose
under 0.2 KAS together, and `out_random_at_41_prices` found 0.183; X 0.0995 and K 0.0995, each under 0.1.)* The piece's least (2.3) puts the split stayer's band past nine tenths of each piece's margin: for any margin
under 45 % of the notional, at prices where that stayer is already below its own line (the maintenance less the
tolerance, 4.5 %) and its counterparty's to liquidate.

**The model** (c; written for this page): positions of 1 to 100 units at 10 with entries within 1 %, four margins drawn
from 5 to 20 % of the notional, one price drawn within 40 %:

| Rule | Moves it lets | A stayer due less at the price | K paid above its lines' worth |
|---|---|---|---|
| the pot rule (i) and (ii) | 50,520 of 200,000 | 0 | 0 |
| REST 4.3's asks (each new counterparty's margin at least the stayer's ask, here 5 %) | 195,471 | 72,235 | 72,235 |
| the same, prices within 10 %, margins 5.5 to 20 % | 396,127 of 400,000 | 24,243 (6.1 %; 1.43 KAS mean, 5.21 most, on 100 KAS) | the same moves |

**Also held** (each a comparison of numbers in the positions): each stayer's ask carried as its own (X's of Y is X's of
K; Y's of X is its ask of K on the piece, rounded up), and **each stayer held to no more counter margin than before or
than the floor a withdrawal asks at R's entry** (12.3: `a_X <= max(ceil(b_Y u / n_Q), M)` and `ceil(a_Y u / n_Q) <=
max(b_X, M)`, `b` being K's asks of the stayers and `M` the maintenance with the tolerance of R's notional at `e_P`,
rounded up; first written without `M`, which refused every out whose entries differ. *(Review IR21-1: each stayer's
`M` at its own entry, Y's at `e_Q` on the piece: `e_P` is K's to choose, and X's ask held Y without bound. As built,
"Review IR21".)*); no margin below nothing;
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
sompi), each ask of the piece rounded up (P1's `ceil`, the `k` above 2^31) and **the rest's ask the whole less the
piece's**, so the two sum to the whole (IR18-9; first written rounded up both ways, one sompi above). Y's worth over R
and Q' is within two sompi of its worth in Q at any price (`quoteAt` rounds each piece down; c), and both pieces cross
Y's line at the same price within a sompi of the notional.

**The piece's least** (IR18-1). Where Q is split, Y's margin in R and Y's margin in Q' are each at least 1 KAS (the
249 form's `BEHIND_LEAST`), unless Y signs. Without it the size of the split is K's choice with no floor: K peels a
stayer, a minute a piece, into pieces that face keys of its own and whose dues below 0.1 KAS are paid to those keys at
every end (the review: about free to K, 6 KAS an hour from a 100-KAS margin). With it a piece's due falls below 0.1 KAS
only past nine tenths of its margin (2.2), and a position of Y's is cut into at most as many pieces as it holds KAS of
Y's margin. In the model the least refuses about one out a market (12.6).

This is not a part sold (dropped for good: `DESIGN-PORTS-LIVE.md` 3.7): there a leaver sold a piece of its side to a
newcomer and the stayer was split for nothing, at will. Here the split is the price of K leaving the piece in the same
transaction, which the pot rule holds Y harmless for, and the rest (2.6) bounds how often. Y gains a position (it now
faces X and K); 7.4 counts it.

**Fallback.** Where the stack refuses one script (6, 12.8), the split is a script of its own (`KpfBiOutPart`, K's
signature, the same rest), and `KpfBiOut` takes equal sizes, as REST 4.3 foresaw. Both are then S1's: nine outs in ten
split in the model (12.6), and equal sizes alone make 7 to 18 outs a market.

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
| K, in one position or both (one reserve) | first written: its pieces leave by one note of kind 33 asking nothing and holding K's pay. **Refused** (IR18-2, 12.5): the out sets one stayer's claim on that reserve against another stayer's debt to it, and under a call pays that stayer ahead of the claimants (the review: 5 KAS on 10 units at 10 to 11 at a half share, K behind in both; 12.5: the same with K behind in one line where its line in the position is past its margin) | refused |
| K, behind two reserves | which reserve owns `diff` depends on a price | **refused** |

So no out touches K's reserve, and none spends a reserve.

**The rule over every cell.** K is in the position in both lines. The stayer struck again is the larger position's
(Q's); where that stayer is behind its reserve, only equal entries pass. A stayer signs where its counterparty after is
a side behind a reserve, or where its position lacks the mark; K signs always. *(Second writing, IR18-2: the cells with
K behind are struck.)*

| Cell (P; Q) | R | Who is struck again | Signatures (3.1) |
|---|---|---|---|
| 183; 183 | 183 | Y | K; a stayer without the mark (S1) |
| K in the position against X behind (249); K in the position against Y (183) | 249, X behind | Y | K; Y (its counterparty becomes a side behind; a 183 stayer never faces one unsigned: RE-3) |
| K in the position against X (183); K in the position against Y behind (249) | 249, Y behind | nobody: only where the entries are one | K; X (its counterparty becomes a side behind) |
| K in the position in both; both stayers behind | 249, both behind | nobody: only where the entries are one | K; both stayers |
| K behind in either line | | | **refused** (12.5) |

### 2.6 Times, rest, and what is refused

- **The rest.** The transaction's lock time is at least 600 DAA after P's landing and after Q's
  (`tx.daa >= OpTxInputDaaScore(j) + 600`, as the exposure rule's take reads its reserve's: `KpfResTakeLeg.sil`
  188-198), and at or after both position cooldowns. R and Q' are new outputs: they rest again. An addition re-lands a
  position: the stayer's own act delays an out. *(Review IR21-2: and at or after K's side time in P and in Q, as a
  hand-over waits the side's: K's key leaves its letter. As built, "Review IR21".)*
- **Times.** X's side time is carried. Y's (in R and in Q') is carried where its leg is unchanged (equal sizes and
  equal entries), and otherwise raised as (D) raises one: the later of it and the lock time, one more where the parity
  would change, and 2 (`DESIGN-EXIT-ONE.md` 2.2). A past time: it holds Y's next statement at most one grid time. K's
  times leave with it: unlike a hand-over, nobody takes K's side, and the out states nothing, so the out does not wait
  for them. **R's and Q''s position cooldown is the later of P's and Q's and of each landing and two max delays, as a
  merge writes it** (`KpfBiMerge.sil` 243-251; IR18-9: first written "the later of P's and Q's", which leaves a fresh
  pair's R at nothing, merged by a stranger in the same seconds).
- **The count.** R carries `1 + 1000 m`, `m` 1 where both P and Q carried the mark; a stayer that signed without it
  leaves R unmarked. **Q' keeps Q's count and mark** (IR18-9: it is Q's rest between K and Y).
- **Refused**: not two positions of one leg (111 bytes: a fee leg of 129 is refused by its length); the terms (90 bytes,
  and 93..120) or the leg's head (market, committee, scale, limit) differ; K not one side of each, or not of opposite
  ways; X is Y (that is a merge and a net), or either is K; `n_P > n_Q`; a position under a statement (it is not a
  position then); the rest; (i), (ii), the asks' burdens (12.3); **a split piece holding less than 1 KAS of Y's margin
  unsigned by Y** (IR18-1); **R's leg out of its bound, `u / sc <= MARGIN_MAX / lim - 1` as `KpfBiNet.sil` 167, or its
  entry not above nothing or above the limit** (IR18-7); a margin below nothing (K's pay below nothing is not refused:
  K's coin pays it into Y's margin in R, as 2.1 says; first written "a margin or K's pay below nothing", which
  contradicted 2.1); an input holding less than its margins; outputs under the id other than R, Q' and the copy; no
  signature of K; no signature of a stayer whose position lacks the mark; on the 249 form, K behind a reserve in either
  position (IR18-2).
- **K's pay below the least payment** (IR18-9). K's pay goes to K's key where it is `PAY_MIN` (0.1 KAS) or more; above
  nothing and below that, it is added to Y's margin in R, as an end adds a small due to the other side (no output under
  0.1 KAS, which would weigh over 10^5 grams).

## 3. Who signs

### 3.1 The choice

| | Nobody (an Executor, a tip) | **K alone** (REST 4.3) | The stayers |
|---|---|---|---|
| Stayers protected by | the script (2.2) | the script (2.2) | their own judgment |
| K protected by | nothing: re-paired where one line is past its margin, it pays that line's loss out of the other's gain (3.2) | its signature | its signature |
| Who must be online | nobody | K's loop, at sending (IR18-3: first written "K, or its standing note (S2)") | three keys |
| Fits | none (a standing note is K's leave given beforehand, and gives K's limit to whoever sends: IR18-3, 12.4) | **183** | 249, where a stayer faces a side behind after |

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
- **The same with K's signature given beforehand** (IR18-3): a standing note in place of K's signature (S2 as first
  written), or an out K signed and left standing (a proposal carried on chain), is a complete transaction valid until P,
  Q, the copy or K's coin moves. Whoever holds it sends it when K's line is past its margin: in this book Y gains 5 KAS
  by waiting for the bust where liquidating K at its line paid Y about 0.53. Hence K's loop signs an out only to send it
  (12.4).

### 3.3 The guarantee each stayer keeps

| Its | Kept how |
|---|---|
| worth at every price | its margin moved by exactly `diff` where struck again (2.1); less what the least payment moves, under 0.1 KAS a position and 0.15 for the split stayer (IR18-1, 2.2) |
| counterparty's margin and line | (i), (ii): the new counterparty's worth no less at every price, so its line is no nearer |
| ask (counter margin) and burden | carried; held to no more than before or than the floor at its own entry (12.3; review IR21-1: first written at R's entry for both) |
| price it was promised | implied by (i) and (ii) wherever K kept it; Y's written as a match writes it |
| holding fee terms | the first steps take no fee leg; S4 only one fee number on both sides (5.3) |
| exit ticket | kept through the out for the stayer kept, ended at R's next merge (IR18-6); ended for the other and renewed by its loop (5.1) |
| a liquidation fee | not kept: an out takes K out of a liquidation of either of its lines (5.2, IR18-8) |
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
   there only after the outs, which take one leg. **After K's withdrawals K's time is odd in those positions for good**
   (review IR11-9), so a merge or net of them is the stayer's key's alone or both: the stayer's own loop does it, by
   its built job (`executor run --dir DIR --jobs merge,net` merges by "the key's alone (the other side stated)"; on by
   default in the participant's own loop, "As built, the merge by default"), not K's job `sort` (IR18-6). In the model 66 to 150 merges a market are such (12.6); without the stayers' loops the
   sort's count of positions barely falls (309 to 483 left, against 244 to 333), its margins back are the same.
2. **Middles.** For each K with long and short positions in a group, every pair (P, Q) with X not Y: compute (i), (ii),
   the burdens, the least, the bound, K's pay, and which stayer would lose its ticket. Order: **equal units first** (two
   of K's positions go, no stayer gains one); then **the largest `u`**; where sizes are equal, **the stayer holding a
   ticket is kept**; among splits of one size, **the one whose split stayer holds no ticket** (the Indexer tells
   tickets; IR18-6); pairs needing coins added are skipped. A position is in one transaction a round; K's outs on
   disjoint pairs go together, each on a copy no other out of K's own is using (IR18-4).
3. **Withdrawals first** (`--withdraw-first`, 183): **every** middle's loop states withdrawals of all its positions of
   the group to the floor at one grid time, once, before its first out, where that frees at least 0.1 KAS a position
   (second writing, IR18-5 and IR18-6: first written "where most of K's pairs fail"; the model's sort with every middle
   withdrawing first leaves fewer positions, 244 to 333 against 250 to 353, fewer both ways and 64 to 66 % of the
   margins back against 49 to 53 %, at about 0.0196 KAS a withdrawal more). The outs follow once they are applied.
4. **K's loop signs at sending.** It signs an out only where both of K's lines stand above their lines (the maintenance
   less the tolerance) at its reading (IR18-8, as `position withdraw` refuses a stater below its line: review IR16-1),
   and only to send it at once; an out that has not landed within a round, its copy taken by another, is built again
   on a free copy and signed again, and the coin of K's it spent is spent by K's loop to its own key, so no signed out
   stays valid (IR18-3, IR12-7's way).
5. **Again.** Positions written in the round (R, Q') rest a minute; new pairs of one key pair are merged in the next.
   The sort stops where no middle has a pair that passes, or at `--rounds`.

### 4.3 The model's results (c)

*Second writing (IR18-5): the first writing's model could not be rebuilt from the page (how a fill chose its sides, the
asks, when a middle withdrew, what counted as margins back), and its "43 % of the margins back" was mostly withdrawals,
built today. Its table and counts are replaced by the model of 12.6, every step of which is said there.* Per market,
at the three weights of a participant that quotes both ways (12.6):

| | Merges and nets alone | Withdrawals alone (built) | The sort |
|---|---|---|---|
| positions (of 1,000 fills) | 326 to 505 | the same | 244 to 333 |
| participants both ways, of 40 | 30.7 to 39.3 | the same | 0.6 to 3.8 |
| margins in positions back | 0.1 % | 48 to 56 % | 64 to 66 %, of which the outs' own 9 to 16 points |
| operations | 495 to 674 merges and as many nets | and 502 to 955 withdrawals | and 144 to 191 outs (nine in ten split), 645 to 745 merges (66 to 150 the stayers' own) |
| rounds of a minute, at most | | | 12 to 14 |

Outs alone barely lower the count (a split keeps it); they make almost every participant one-sided and give merges their
pairs. Without K's withdrawals the pot rule refuses most outs: nets leave positions over-margined, and over-margined
middles cannot leave (without withdrawals first, 271 to 397 positions stay, 21 to 30 of 40 both ways). The first
writing's other shape (300 books of 3 to 8 participants, `DESIGN-BILATERAL.md` 6) is not rebuilt.

### 4.4 What it costs, who pays, and why it pays

| Operation | Bytes | Fee at the floor | Source |
|---|---|---|---|
| out, 183 | about 10,600 at the plan's 8,500 of script (12.8; first written 5,000 to 8,500) | about 0.027 KAS (2.54 grams a byte, and the copy's 0.002) | e |
| out, 249 (S3: K in the position in both; first written with K behind and a note of kind 33, now refused) | about 11,000 | about 0.03 KAS | e |
| merge | 4,330 | 0.011 KAS | m |
| net | 5,280 to 5,392 | about 0.0137 KAS | m (bytes, `KpfBiNet.md`); e (fee) |
| K's withdrawal first (183) | 4,987 and 2,691 | 0.0196 KAS each with copies | m (P1) |
| a ticket renewed; placed; cancelled | | 0.0434 (`replace`); 0.0834; 0.0184 | m (EXIT-ONE IR14-5) |
| an Executor's proposal carried on chain, unsigned (S2) | an out's: about 10,600 in a carrier's payload | about 0.024 KAS, the proposer's | e (scaled from EXIT-ONE's carriers: 2,368 bytes, 0.0053 KAS, m) |

Storage: R, Q' and the copy written again weigh 40,000 / v grams at v KAS (R of 20 KAS: 2,000), under the compute
mass unless a position holds under 2 KAS (c).

- **Who pays.** K: its loop sends and pays. An Executor that proposes an out (S2) carries it unsigned on chain, naming a
  tip to its own key; K's loop signs it only when it sends it, if the tip is within the loop's bound (12.4; first
  written: K signs a proposal and leaves it carried, which IR18-3 found an open option). An Executor is paid by the
  act, at a sum K writes (principle 5).
- **Why it pays** (second writing, IR18-5 and IR18-6; the first writing's 19.2 KAS for 202 positions fewer counted
  neither the stayers' tickets nor which part of the margins the outs bring back). Per out K's two margins on `u` come
  back at once and K has nothing to close later. Against withdrawals alone (built), the outs of the model's market bring
  back 11,600 to 14,700 KAS more margin, leave 82 to 172 positions fewer, and cost 5.7 to 8.9 KAS of fees; where every
  side keeps a stop, 31.5 to 44.3 KAS of tickets more, about 0.17 KAS an out of it the stayers', and 165 to 344 KAS of
  ticket coins fewer locked at the end. So the sort pays by margins and ticket coins, never by fees: a position fewer
  saves a close later (0.0196, m) and costs 0.31 to 0.45 KAS where stops are kept (12.6).
- **What a participant can refuse.** An order without the mark (`--market-only`) makes positions that are re-paired
  only with its signature (S1: the mark is the leave); a split piece below 1 KAS of its margin needs its signature too
  (IR18-1). On the 249 form a stayer whose counterparty becomes a side behind always signs. K is never re-paired
  without its loop's signature at sending (IR18-3; first written "or its standing note").

## 5. Interactions

### 5.1 Exit tickets

A ticket binds `hu = blake2b(push(fixed) + i9(T) [+ push(sid)])` and the key at the side's letter
(`DESIGN-EXIT-ONE.md` 2.2). "Operations take priority and end the user's own ticket" (the founder's direction).

| Ticket | At an out | Why |
|---|---|---|
| K's, on P and Q | dead; K's loop cancels them | another key at its letter |
| X's (kept whole) | **stands through the out; ends at R's next merge** (IR18-6) | R's fixed part, X's letter, `T_X` and (249) X's `sid` are P's; an execution in flight on P fails and is stated again on R. Where X and Y hold another position, the next round merges R with it, and the merge ends both their tickets |
| Y's (struck again or split) | ends | its fixed part moves; `T_Y` raised, so no dead ticket of Y's comes back by a later out at the old entry (IR12-9); a split asks one ticket more, on the piece (0.0834 and 1 KAS) |
| an offered side (a sale) of X or Y | ends | its note binds both keys (`docs/spec/forms.md`, "The note of an offered side"); **the stayer's loop spends a dead offered side at once** (IR18-9: the out keeps X's time, so through two outs by keys of K's own K can come back at its letter with the same asks, prices and count, and X's offered side from P would be live again at its old price) |
| after K's withdrawals first | X's and Y's end at the withdrawals ((D)); the out then ends neither where the two legs are the same bytes (equal sizes, one entry, Y at the same letter) | Y's leg, letter and time unchanged |

**Renewal.** Each stayer's loop places its ticket again at the levels it keeps once it reads R and Q'; the sort's loop
proposes nothing for a minute after, so a loop renews once a round, with `replace` and `placeMany`. **What it costs the
stayers** (IR18-6) is counted in 12.6: K's withdrawals first end both stayers' tickets (built, as any withdrawal of a
counterparty's does), and the outs after them cost the stayers about 0.17 KAS an out more where every side keeps a stop.

### 5.2 Marks, parts, statements, liquidations

- **Marks.** On 183 the entries may differ (`diff`). On 249 a side behind is never struck again, so where both stayers
  are behind the entries must be one; K's own marks of both positions at one grid time make them so (built for one side
  behind; for both behind, the marks' cell c is not built: S5).
- **Parts.** P1's scaling is the split's. A part stated on P or Q is a statement: the out waits for it.
- **Statements pending.** A position under a statement is not a position: no out takes it. An out and a statement
  built on P race; the first to land stands. A stayer's statement that loses is stated again on R at the next grid
  time (10 s).
- **Liquidations.** A liquidation stated first stands. An out can take K away from a liquidation either stayer has not
  yet stated (IR18-8; first written for X alone): **K below its own line in P or in Q** (the maintenance less the
  tolerance) may not close that position alone (`KpfBiAnswerClose.sil` 330-337) and is its counterparty's to liquidate
  for the fee; the out lets it leave that line at its straight worth. That stayer loses the fee it might have earned
  (50 bp of the notional, 0.5 KAS on 100), not a due; by (i) and (ii) its new counterparty is no nearer its line than K
  was. This is review IR16-1's hole in a form that reads no price, so **no script refuses it**: K's loop does not sign
  an out where either of K's lines stands below its line at its reading (4.2, as `position withdraw` refuses a stater
  below its line), and each stayer's loop liquidates K at once where it can (its job `liquidate`), racing the out; the
  first to land stands. A K at its floor of 5.5 % is liquidatable after a move of 1 %, so the race is the common case,
  and the loss is bounded by the fee. Y's own line is unchanged (same worth, same notional); X, not K, may now
  liquidate it.

### 5.3 Holding fees

A fee is one signed number the two sides agree at entry (principle 5). X agreed `φ_P` with K, Y `φ_Q` with K; R has one
leg and one fee. **A re-pairing changes nobody's fee terms, so it takes fee legs only where `φ_P = φ_Q`** (anchored on
the direction, as the forms read it). Then X's leg is P's (fee and clock with it) and Y is struck again on both its
entry and its clock: its margin moves by `diff` and by what the fee comes to between the two clocks (`φ u Δt / day`, no
price). **Where the fees differ, no re-pairing**: neither stayer can be given the other's. On 249 K is in the position
in both lines (2.5), so a fee it pays is held in the positions, not in a reserve. Step S4.

### 5.4 The exposure rule, the committee, calls

- **The exposure rule** (`docs/RESEARCH-RESERVE-EXPOSURE.md`): a re-pairing is no entry. No order, no rest of an order,
  no unit added to any reserve: a stayer's reserve is untouched, and K is never behind one (2.5).
- **The committee**: one terms, one committee. No price is read on any cell; on 249 the stayers' loops judge at their
  own readings, and the committee is asked only where a mark (S5) is disputed.
- **A called reserve.** *(Second writing, IR18-2: "K's note to a called reserve is taken by the payer's call path, as a
  net's" is struck. A net sets off two sides' own claims in one position; an out with K behind would set one stayer's
  claim on the reserve against another stayer's debt to it. K behind is refused: 12.5.)* A stayer behind a called
  reserve: the other stayer signs, and its loop refuses (a rule of the job). Anyone's close of a called reserve's side
  races an out like any statement.

## 6. Scripts, and the genesis

No built script changes. `KpfStmtApply`, the payers, merges and nets serve as they are.

*Second writing (IR18-4, and the estimates redone against today's scripts: 12.8). The first writing's table read
`KpfBiOut` at 3,100 bytes, below `KpfBiNet`'s 3,843 though an out does more; it had a standing note (S2, dropped: 12.4)
and K behind in `KpfBiOutBehind` (refused: 12.5); and one copy each.*

| Script | Step | What | Mine | To plan (copied + 4 x new) | Stack (e) |
|---|---|---|---|---|---|
| `KpfBiOut` | S1 | 12.2: two 183 positions of one leg in; R and Q' out; K paid; (i), (ii), the asks against R's floor, the split and its least, R's leg bound, times and cooldowns, the rest; K's and the unmarked stayers' signatures | about 3,900 | about 8,500 (about 2,300 of `KpfBiMerge` and of `KpfBiNet`'s worth and bound, 4 x about 1,550) | 195 to 230: **the doubt** |
| `KpfBiOutPart`, only if `KpfBiOut` asks above 230 | S1 | the split; `KpfBiOut` then equal sizes alone | about 3,900; `KpfBiOut` about 3,100 | about 8,500; about 5,900 | about 200 to 220; about 180 to 195 |
| `KpfBiOutBehind` | S3 | K in the position in both lines (2.5); 183 or 249 in; R of 249 with each stayer's reserve id; a split stayer behind's second least; stayers' signatures by cell | about 4,300 | about 9,300 (about 2,700 of `KpfBiMergeBehind`, 4 x about 1,650) | 210 to 240: likely above 230, then two scripts by which stayer is behind |
| `KpfBiOutHoldingFee` and the 249 twin | S4 | legs of 129 bytes, one fee; the clock struck with the entry | +750 each | +3,000 each (the fee twin of the net added 3,059 compiled bytes to `KpfBiNet`, m) | +10 |

`KpfBiMerge` asks 172 with twelve arguments, `KpfBiMergeBehind` 188, `KpfBiNet` 148 (m); `KpfBiOut` takes the same
twelve (`who, ageb, slotLen, terms, mp, lp, mq, lq, f, sk, sx, sy`), two positions as a merge does, two outputs and a
pay, and about twenty more numbers live (12.8).

**The genesis** (c; today 60 names and 72 outputs, 258,159 grams at 11 KAS a copy and 405,695 at the least copy of 7
KAS, m: `docs/DESIGN-MARK-LIVE.md`, "The live library, its genesis and its pins"): one copy each in the genesis; **four
of `KpfBiOut` (and of `KpfBiOutPart` where built) by `library copy` after it** (IR18-4: K's signature covers the copy's
outpoint, so one copy lets any out that lands first kill every other signed out of the library; first written "one
copy each (an out has no deadline)"). `library create` writes them as it writes the four of the three scripts it copies
today: three more a script, 21 KAS a script put away at 7 KAS a copy.

| After | Names | Outputs | Grams at 11 KAS | At the least copy | Least copy |
|---|---|---|---|---|---|
| S1 | 61 | 73 | about 261,795 | about 411,409 | 7 KAS |
| S1 with `KpfBiOutPart` | 62 | 74 | about 265,432 | about 417,124 | 7 KAS |
| S3 (two scripts) | 63 (64 with `KpfBiOutPart`) | 75 (76) | about 269,068 (272,704) | about 422,838 (428,552) | 7 KAS |
| S4 (two fee twins) | 65 (66) | 77 (78) | about 276,341 (279,977) | about 434,266 (439,981) | 7 KAS; 8 KAS from the 79th output |
| S2, S5 | no name | | | | |

The least copy stays 7 KAS to 78 outputs (c: N x 4 x 10^12 / 450,000 sompi, rounded up to a whole KAS, the tool's rule;
79 outputs ask 7.02).

**The tool.** `position out --long P --short Q [--units N] [--withdraw-first]`, told before it is signed: the stayers,
who is kept and who struck again, the units, `diff`, K's pay, which tickets and offered sides end, the rest's wait, and
(IR18-3) that a signed out is an option on K's limit until it lands or its coin is spent; it refuses where either of
K's lines stands below its line at the reading (IR18-8). It signs only to send. The loop's job `sort` (K's own
positions; `--rounds`, `--top-up-max 0`; with S2, `--proposers KEYS --tip-max KAS`: 12.4) and, for S3, a stayer's job
`sort-sign` (signs a carried partial where its new counterparty is above its line at the loop's reading and holds at
least its ask, its fee is kept and its pay is exact; refuses a counterparty behind a called reserve; refuses one that
spends any other position of its key, as `close-both` does). The Indexer reads an out by one reader beside `after_of`.

**Tests to write**: 12.9 (second writing: the least, the asks against R's floor, the bound, the cooldown, K's small pay,
Q''s mark, the asks' sum, the least payment counted at 41 prices, the four copies, and the model of 12.6 as a test).

## 7. Safety and economics

### 7.1 Lied prices

None on 183 and none on 249: the out reads no price. `diff` is computed from entries in the positions' bytes. A lie in a
position's past (a statement of K's nobody disputed, which may write any legs: review T29-9) is only a leg by the time
of the out: the leg's head must be Q's, the stayer struck again is moved by `diff` against its entry to the sompi (K
paying where that is K's loss), an entry far from Q's either sends Y's margin below nothing and is refused or asks K's
own coin, and (i) holds X to a counterparty no weaker than K (a K drained by its own lied withdrawal holds little, so Y
passes easily). Unlike a merge, an out writes no side time of K's into anyone's side (the merge's odd-time rule, review
T32-2, guards a stater's own time, which here leaves with it). The marks of S5 carry `DESIGN-MARK-LIVE.md` 4.1's bounds,
unchanged.

**But the odd time no longer marks a lied leg** (IR18-7). Merges and nets check no leg's bound: a position a lie wrote
has its stater's time odd and is merged by both keys alone (review T32's "Sizes"). R carries P's leg with X's and Y's
times, K's odd time gone; after two undisputed lies of K's (one against X, one against Y) R's leg could be past its
bound with both times even, and a merge by nobody would take it into X's and Y's honest position. So the out holds R's
leg to its bound, one line as `KpfBiNet.sil` 167 holds a net's (`u / sc <= MARGIN_MAX / lim - 1`), its entry above
nothing and at most the limit (12.2). Q' keeps Q's leg with K's odd time, so a lie in Q stays marked there.

### 7.2 Races

An out spends P and Q; so do a statement, an addition, a hand-over, a taking, a merge and anyone's close of a called
reserve's side. The first to land stands; the loser is built again (3 to 5 s an operation, m: LIVE-34 to -36). No out
can hold a stayer's statement more than once a minute a position (the rest), and only K can send one. A statement
restated on R after an out is not killed again within the same seconds by a stranger's merge of R: R's position
cooldown is two max delays past its landing, as a merge writes it (IR18-9). Outs of different middles race for the
four copies of `KpfBiOut`; a loser is built again on a free copy and signed again by K's loop (IR18-4).

### 7.3 Griefing (review IR12-6's concern)

To end Y's stop again and again, an attacker must be the middle against Y each time: hold the larger position against Y
and a fresh opposite position against someone else (its own second key) for each out. Per ended ticket (e): a match of
its two keys (two orders and a match, about 0.06 KAS with the orders' storage) and the out (0.02), at most once a minute a
position of Y's; Y's loop renews for 0.0434 (m) and its stop is down 3 to 5 s. The attacker also locks margins facing Y
that (i) holds no smaller than its own in the position it leaves. Against IR12-6's case (a hand-over every 10 s for a
fee) it is six times rarer and costs about twice what it costs the victim. A split asks each piece 1 KAS of Y's margin
unless Y signs (IR18-1), so a position of Y's is cut into at most as many pieces as it holds KAS of Y's margin, and no
piece's due is peeled below the least payment short of nine tenths of its margin. *(Second writing, IR18-6: "X's
ticket (the side kept whole) it cannot end at all" was wrong.)* X's ticket stands through the out and ends at R's next
merge: two outs through keys of the attacker's own make R and a second position of X's and Y's, which the sort's next
round merges. That costs the attacker two matches and two outs (about 0.17 KAS) a ticket of X's, once a minute.

### 7.4 Rounding, and worst cases (c)

- `diff` exact; Y's two pieces within two sompi of its one position at any price; the piece's asks scaled up and the
  rest's the whole less the piece's (IR18-9); K's piece in (ii) rounded up against the out; the split's margins down for
  the piece. No coin made or lost.
- A stayer under REST 4.3's rule: due less at the price in 6.1 % of moves within 10 %, up to 5.21 KAS on 100 of
  notional. Under the pot rule: never, **less what the least-payment rule moves** (IR18-1; first written "never"): X
  up to 0.0985 KAS, the split stayer up to 0.149, each only where a due is below 0.1 KAS (the review's c).
- K under the pot rule: paid no more than its lines' worth at any price, but for the least payment (up to 0.0989 KAS);
  less where one line is past its own margin (3.2's 5 KAS).
- A split adds one position to the larger's stayer: a close later (0.0196, m) and, if it keeps stops, a ticket (0.0834,
  m) and 1 KAS of ticket coins until R is merged.
- A stayer loses a liquidation fee it had not stated: 50 bp of the notional at the most.
- A stayer struck again whose margin falls by `diff`: its worth unchanged; its margin is lower by K's spread (0.2 KAS on
  100 at 20 bp), which (i) holds no lower than what K held against X.

## 8. The first step, and the order

**First step, S1** (smallest useful piece; second writing): `KpfBiOut` on the 183 form as 12.2 lists it, one leg, no
fee, K's signature given by its loop at sending, the pot rule, the asks against R's floor, equal sizes or the larger
split above a piece's least, R's leg bound, the stayers' leave by the mark, four copies; `position out`, the job `sort`
with `--withdraw-first` (every middle), the Indexer's reader; the tests of 12.9. One new script (about 8,500 bytes to
plan; with `KpfBiOutPart` where the stack asks, two), one name (or two), no built script changed, about 0.027 KAS an
out, 21 KAS of copies a script. It serves the main path (`GOAL.md`'s amendment: two participants who each keep margin
in the position; principle 6's nine tenths) and every participant that quotes both ways.

| | Built | Usable after it | Waits for |
|---|---|---|---|
| 1 | this page read by a reviewer (done: IR18), and this second writing | | |
| 2 | **S1** | a middle on the 183 form leaves both ways in one transaction; its stayers keep their positions | the founder's answers to 10 |
| 3 | S1 run on testnet-10 with P1 | the counts of 12.6 against real books: how many middles, how often (i), (ii), the asks and the least pass, outs lost to a copy, the stayers' ticket fees | a node |
| 4 | S2, an Executor's proposals (tool only) | an Executor finds outs across the registry and is paid the tip K's loop signs | S1's run |
| 5 | S3, `KpfBiOutBehind` (K in the position in both) with the stayers' signatures | a middle facing a stayer behind a reserve leaves both ways | run W3 (the 249 form on a node) |
| 6 | S4, fee legs of one fee | | P2 and the fee marks |
| 7 | S5, both stayers behind with entries made one by marks | | the marks' cell c |

**Why this order.** S1 needs nothing but what is built and serves most positions. S2 after S1's run: it adds no script,
and the founder's model that the Executor sorts is met by K's loop as its own Executor from S1 on (12.4); without K's
loop no out takes K's positions at any step (first written: S2's standing note let one sort an absent K, IR18-3). S3
after run W3 (principle 7: the skeleton before features). S4 and S5 each wait for what they read.

## 9. What is dropped

- **REST 4.3's rule as written** (`Rule::Rebased`, asks and promised prices): replaced by the pot rule (R5 closed).
- **`DESIGN-BILATERAL.md` 6's "each a transaction nobody signs"** for going out of the middle: K's loop signs, at
  sending.
- **A standing sort note (S2 as first written), and any out K signs and leaves standing** (IR18-3): each gives K's limit
  to whoever sends it at K's bust. The one bound that could stand in for K's signature, a committee price cited in the
  out, is not designed further (12.4).
- **Re-pairing a middle behind its reserve**, in one line or both (IR18-2, 12.5): it leaves by marks, closes and nets.
- **The asks compared as amounts alone** (12.3): they refused every out whose entries differ.
- **Operations of three or more positions** (chains, cycles, the square's exchange): repeated outs, merges and nets.
- **Striking a side behind again**: no re-pairing spends a reserve.
- **A price read by a re-pairing**, on any form.
- **Re-pairing legs of several legs or markets, or of two fee numbers**: a position of several legs is netted first or
  stays; two fees never.
- **Parts sold** stay dropped (2.3: the split exists only inside an out).
- **Top-ups proposed by the tool**: the script accepts coins added to a stayer; the tool withdraws first instead.

## 10. Questions for the founder

*Second writing: each question in one sentence, the recommendation after it, and review IR18's view folded in.*

1. **Must a re-pairing leave every stayer due at least as much at every price, but for the least payment's crumbs
   (under 0.1 KAS a position, 0.15 for a split stayer), so that a middle holding more margin than its stayers withdraws
   first?** Recommended: yes; the review re-derived the rule as the exact condition, and a top-up is a gift.
2. **Does the middle alone sign on the 183 form, its loop only at the moment it sends, and the stayers not where their
   positions carry the mark?** Recommended: yes; the review agrees, since a re-pairing by nobody takes the middle's
   limit (principle 8's "by its own hand").
3. **Is the mark (every order's default, which `--market-only` turns off) also a stayer's leave to be re-paired, and the
   "own hand" principle 8 asks for when a split divides that stayer's margin between two of its positions?**
   Recommended: yes, for a split only above the least of question 10; the review finds it workable but says this one
   bit then carries two leaves that no order can give apart, which is the founder's to accept.
4. **On the 249 form, does every stayer whose counterparty becomes a side behind a reserve sign, by its loop within its
   own rules?** Recommended: yes, as the review agrees; no script weighs a reserve against coins without a price.
5. **Is a middle behind its own reserve, in one line or in both, left out of re-pairing, so that it leaves by its marks,
   closes and nets?** Recommended: yes (12.5); the review also offered showing that reserve and refusing a called one,
   which costs a reserve's spend an out and still cannot tell a reserve near a call.
6. **Does an out end only the ticket of the stayer it strikes again or splits, with nothing paid for renewing it, though
   where stops are kept the stayers then pay about 0.17 KAS an out?** Recommended: yes, as merges and nets do; the
   review agrees and asked the cost counted (12.6: under 0.3 % of the margin each out frees).
7. **Does a position rest a minute (600 DAA) before an out takes it, and do R and Q' take the position cooldown a merge
   writes?** Recommended: yes; the rest bounds outs and the cooldown the merge after one (the review's IR18-9).
8. **Are positions with a holding fee re-paired only where both fees are the same number?** Recommended: yes, as step
   S4; the review confirms that one number per unit a day settles its clocks without a price.
9. **Is an absent participant's position left unsorted, rather than re-paired under a standing note or a cited
   committee price, so that the Executor's sort is an Executor proposing and the participant's loop signing at
   sending?** Recommended: yes (12.4); the review found the standing note hands the middle's limit to whoever sends the
   out, and the cited price asks the committee to post for times no dispute asks.
10. **May an out split a stayer's larger position without that stayer's signature only where each piece keeps at least
    1 KAS of its margin?** Recommended: yes; the review found the split without a least lets a middle peel a stayer's
    dues below the least payment, and in the model the least costs about one out a market.
11. **Is each stayer held to no more counter margin than before or than the floor a withdrawal asks at R's entry,
    whichever is more?** Recommended: yes (12.3); compared as amounts alone, the asks refuse every out whose two
    positions were entered at different prices.
12. **Is S1 built as 12.2 lists it, then run on testnet-10 with parts P1 before run W3?** Recommended: yes; it changes no
    built script and no 249 byte, and the review asked that the run count splits below a least, outs lost to a copy and
    the stayers' ticket fees.

*Added on 8 December 2026 with section 13 (S2, the founder's question whether an Executor can sort a participant who is
away). Each stands beside question 9, which it would reopen for a participant that left a leave.*

13. **May an Executor take an away participant out of the middle without its signature, by a statement on that
    participant's standing leave that at the committee's price of a grid time both its lines stood above their lines,
    the out (S1's) following once the statement stood its dispute period?** Recommended: yes on paper (13.0, 13.1), built
    only after S1's run, run W3 and S3, and only where S1's run shows away middles holding back a tenth or more of the
    outs that pass the pot rule.
14. **Is that participant's consent a leave of its own, one a terms, written and withdrawn at once by its key, with its
    own buffer, its most tip, the stater it allows and an expiry (a day unless it says more), rather than the mark?**
    Recommended: yes; the mark is set by both orders at the match and neither side can withdraw it alone.
15. **Is the buffer the middle's line itself (4.5 % of the notional at the reference terms), with the citation's spread
    added by the protocol and the participant's own number where its terms are thin, rather than the tolerance g at the
    stated price?** Recommended: yes; the answer judges the middle's lines at the committee's price, so g guards nothing
    the line does not, and spent it refuses 12 to 21 points more of a lean middle's pairs (13.2).
16. **Does the out's statement stake the slack, the most an out can move past the middle's limit (a tenth of the
    notional at the median), rather than twice the middle's lesser margin at the bond rate?** Recommended: yes, as E2
    staked what a note asks; a lie then pays only where it is disputed less than half the time, and catching one pays
    its answerer half the stake (13.3).
17. **Does a dispute of the out that the committee leaves unanswered void it at `P_PRICE` with both bonds back, as a
    close's price, so that an away middle is kept as it was whenever the committee is silent?** Recommended: yes.
18. **Do the stayers' positions stay live while the statement stands (read from their bytes and bound by hash), rather
    than frozen until it is applied?** Recommended: yes; frozen, the stayers lose their closes and their liquidation of
    the middle for up to 270 s, and S1's arithmetic is written twice (13.1).
19. **Is it accepted that an away middle rests on a watch running for it, and that what still leaks is its limit on a
    jump past its line before the out lands, or within the ten seconds an Executor sees past its grid time (0.003 to
    0.022 KAS a day on 100 KAS of notional at the reference terms, to a stayer)?** Recommended: yes, told when the leave
    is written; the leave's expiry bounds it, and a leave naming one stater, a delegate's key, closes lies by strangers.

## 11. Not known

- Every byte and stack here: nothing was compiled. The first doubt is `KpfBiOut` (195 to 230 of the 230), then
  `KpfBiOutBehind` (210 to 240: likely two scripts) (12.8; first written 200 and 215).
- How many middles real books hold, and their margins against their stayers': the pass rates of 2.2 and 12.6 are of
  drawn margins, and the model's quoters fill half their orders by weight.
- Whether stayers' loops run the built merge job (the sort's fewer positions rest on it: 12.6) and, on the 249 form,
  are online enough to sign (S3). **Answered for the 183 form** (10 December 2026): the participant's own loop runs it
  by default, one market at a time ("As built, the merge by default"); a delegate's does not, and the loop merges
  nothing on the 249 form.
- Whether a node relays an out of about 10.6 kB at the floor, as it relays the heaviest match (15,514 bytes, m:
  `DESIGN-MARK-LIVE.md` 10).
- Whether chained transactions on one copy go one a block (0.1 s) or wait each for the one before to be accepted (3 to
  5 s): the sort's time over a library is one or the other (12.7).
- How the sort meets a default handled in steps (a liquidation with a cut, the goal's fifth row) and options and token
  legs, none built on the live forms.

## 12. Second writing, after review IR18

Review IR18 (`docs/audit/REVIEW-IR18-sort-design.md`) re-derived the pot rule and found it right and exact, and found
three medium and six low gaps around it. This writing takes in each, corrects the body where it was wrong (each change
marked there), and adds one gap the review did not name (12.3). Nothing compiled, run or sent to a node; the model of
12.6 is a `node` script outside the repository, said step by step so that it can be rebuilt. 12.2 lists everything S1's
script checks, so that S1 can be built from this page.

### 12.1 Each finding, and how it is taken in

| Finding | Taken in | Where in the body |
|---|---|---|
| IR18-1 (medium): the split has no least; the guarantee is not exact under the least payment | A piece's least: where Q is split, Y's margin in R and in Q' each at least 1 KAS unless Y signs. The guarantee said with its limit: no less at every price, less what the least-payment rule moves (X up to 0.0985 KAS, the split stayer up to 0.149, K above its lines' worth up to 0.0989: the review's c); with the least, the split stayer's band lies past nine tenths of a piece's margin | 0.1, 0.2, 2.2, 2.3, 2.6, 3.3, 7.3, 7.4 |
| IR18-2 (medium): under a call, an out pays one stayer ahead of the claimants | **Chosen: no out where K is behind a reserve, in either line** (12.5: the hole is there with K behind in one line too). "As a net's" struck | 0.4, 2.5, 5.3, 5.4, 9 |
| IR18-3 (medium): S2's standing note, and a signed proposal, give K's limit to whoever sends | The standing note dropped; K's loop signs only at sending and spends the coin of an out not landed within a round; S2 becomes an Executor's unsigned proposals, signed by K's loop at sending (tool only). Without K's loop no out takes K's positions, said plainly with why (12.4) | 0.3, 0.6, 0.8, 3.1, 3.2, 4.2, 4.4, 8, 9 |
| IR18-4 (low): one copy, which K's signature covers | Four copies of `KpfBiOut` by `library copy` (21 KAS); the loop builds on a free copy and signs again on a loss; the time counted by copies (12.7) | 0.7, 6, 7.2 |
| IR18-5 (low): the model not reproducible; its 43 % mostly withdrawals | The model rebuilt and said in full; margins back split into withdrawals and outs (12.6) | 0.6, 4.3, 4.4 |
| IR18-6 (low): what the stayers pay | Counted (12.6): the sort is worth it where stops are kept by margins and ticket coins, not by fees. Every middle withdraws first; the merges after withdrawals are the stayers' own loops'; the job prefers splits of stayers without a ticket; X's ticket ends at R's next merge | 0.5, 0.6, 4.2, 4.4, 5.1, 7.3 |
| IR18-7 (low): R's leg carries no mark of a lie | R's leg held to its bound, as `KpfBiNet.sil` 167, its entry within the limit | 2.6, 7.1, 12.2 |
| IR18-8 (low): an out takes K out of its own liquidation | Said for K's lines; no script can refuse it without a price, so K's loop does not sign below K's line (as review IR16-1's `position withdraw` refuses), and the stayers' loops liquidate first; bounded by the fee, 0.5 % of the notional | 3.3, 4.2, 5.2, 6 |
| IR18-9 (low): small items | R's and Q''s cooldown as a merge writes it; K's pay below 0.1 KAS into Y's margin in R; Q' keeps Q's count and mark; a dead offered side spent by the stayer's loop at once; the rest's asks the whole less the piece's | 2.3, 2.6, 5.1, 7.2, 7.4 |
| Found here: the asks as amounts refuse every out whose entries differ | Compared with the floor a withdrawal asks at R's entry (12.3) | 0.2, 2.1, 2.2, 3.3, 9 |
| Bytes and stacks, against today's scripts | `KpfBiOut` about 3,900 by my reading, 8,500 to plan, stack 195 to 230; S1 fits in bytes and, in the stack, on the line, with the split as a second script if the first compile passes 230 (12.8) | 0.8, 6, 11 |

### 12.2 `KpfBiOut`, as S1 builds it

**Spends.** P and Q, two positions of the 183 form of one leg each (111 bytes: a fee leg of 129 is refused by its
length), not under a statement; a copy of `KpfBiOut` (one of four); a coin of K's paying the fee, and where `diff` is
K's loss beyond its pay, the rest. **Arguments**, as `KpfBiMerge`'s twelve: `who, ageb, slotLen, terms, mp, lp, mq, lq,
f, sk, sx, sy` (the moving parts of 183 bytes and the legs of P and Q, `f` the input whose landing is read, `sk`, `sx`,
`sy` the signatures of K, X and Y of the whole, or 65 bytes of nothing). *(As built, S1: eleven, no `f`: the lock time
the rest asks holds the cooldowns too.)* P is the position re-paired whole, `n_P <=
n_Q`, `u = n_P`; the sender orders the two.

**Requires** (each a `require`; a sompi short refused, exact passed):

1. one terms (90 bytes, and 93..120) and one leg head (market, committee, scale, limit) in P and Q;
2. K a side of each by one key, long in one and short in the other; X not Y; neither X nor Y is K;
3. `n_P <= n_Q`;
4. **the rest**: `tx.daa >= OpTxInputDaaScore(j) + 600` for P's and Q's inputs (as `KpfResTakeLeg.sil` 188-189), and
   input `f` landed at or after both position cooldowns;
5. **the pot rule**: (i) `floor(m_Y u / n_Q) - diff >= m_KP` and (ii) `m_X - diff >= ceil(m_KQ u / n_Q)`, `diff =
   quoteAt(u, e_Q) - quoteAt(u, e_P)` for K long in P, the two turned for K short in P;
6. **the asks** (12.3): `a_X <= max(ceil(b_Y u / n_Q), M)` and `ceil(a_Y u / n_Q) <= max(b_X, M)`, `M =
   ceil(quoteAt(u, e_P) (mmr + g) / BPS)`;
7. **the least** (IR18-1): where `u < n_Q`, Y's margin in R and Y's margin in Q' each at least 100,000,000 sompi, unless
   `sy` is Y's signature;
8. **the bound** (IR18-7): `u / sc <= MARGIN_MAX / lim - 1`, `e_P > 0` and `e_P <= lim`;
9. no margin below nothing; each input holding at least its margins;
10. `sk` K's signature; `sx` X's where P lacks the mark, `sy` Y's where Q lacks it (the count below 1,000);
11. outputs under the library's id: R, Q' where `u < n_Q`, and the copy, and no other.

**Writes.**

- **R**: P's fixed part (P's leg, terms and letters) with Y's key at K's letter; X's margin, ask, promised price and time
  as in P; Y's margin `floor(m_Y u / n_Q) - diff`, and K's pay where that is above nothing and below `PAY_MIN`; Y's ask
  of X `ceil(a_Y u / n_Q)`; Y's promised price written from its ask at `e_P` as a match writes it; Y's time Q's where Y's
  leg, entry and letter are unchanged, else the later of it and `tx.daa`, its parity kept, and 2 ((D)) *(As built, S1:
  Y's time is Q's, and its birth: build L retired (D), and the prices promised are retired for each side's birth, which
  R takes as `docs/DESIGN-LAYOUT-W3.md`, "As built, build BIRTH", rule 5 says; so Y's ticket on Q follows R where its
  letter is kept)*; the count `1 +
  1000 m`, `m` 1 where both P and Q carried the mark; the position cooldown the later of P's and Q's and of each
  landing and two max delays, as `KpfBiMerge.sil` 243-251 writes it.
- **Q'** (where `u < n_Q`): Q's fixed part with `n_Q - u` units at `e_Q`; K's and Y's margins less the pieces (the piece
  rounded down); each ask less the piece's ask (the piece's rounded up, so the two sum to the whole); both side times as
  in Q (K's odd time stays with Q'); Q's count and mark; the position cooldown as R's.
- **K's pay**, `m_KP + floor(m_KQ u / n_Q) + diff`, to K's key where it is `PAY_MIN` or more; above nothing and below
  it, into Y's margin in R; below nothing, paid into Y's margin in R from K's coin. *(As built, S1: the script writes
  no pay of K's. K signs the whole transaction, so where its coins go is its own; the tool adds the pay to K's change,
  which carries K's coin too, so no output under 0.1 KAS is written and the crumbs stay K's. Y's margin in R is what R
  holds beyond X's margin, at least its piece less `diff` and `m_KP`, so K's coins added to it are taken, as 2.2
  says.)*
- **The copy**, written again.

**Signs.** K always, `SIGHASH_ALL`, by its loop at the moment it sends (12.4). A stayer whose position lacks the mark.
Y, to pass a piece below the least.

**Not checked by the script, and who does.** No price is read. K's loop signs only where both of K's lines stand above
their lines at its reading (IR18-8) and the out passes every rule above; the stayers' loops liquidate K first where they
can; the stayers' loops merge R and Q' with their other positions afterwards (their built merge job).

### 12.3 The asks (a gap found while correcting)

**What was wrong.** 2.2 held each stayer to no more counter margin than before: `a_X <= ceil(b_Y u / n_Q)` and
`ceil(a_Y u / n_Q) <= b_X`. An ask is an amount: the match writes it as the ask's rate (the maintenance where that is
more) of the notional at the entry, rounded up (`KpfOrderMatch.sil` 228-239), and a withdrawal leaves it as it was (only
a part scales it: `KpfBiAnswerWithdraw.sil` 252-287). With every ask at the maintenance (the tool's default), the first
comparison holds only where P's entry is at most Q's and the second only where Q's is at most P's: both only where the
two positions were entered at one price, to the sompi. 2.1's own example is refused (Y's ask 5.01 KAS against K's of X,
5.00), and K's withdrawals first make the entries one but leave the asks at the old entries. In the model of 12.6 the
rule as first written lets no out through, at every weight (c). The review's "Checked 5" took the burdens to pass in the
common case; they do not.

*(Review IR21-1: for Y the floor is read at Q's entry, its own, not R's; P's entry is K's to choose, by a match of two
keys of its own or a lie of its own on P, and the ask X carries into R then held Y without bound. As built, "Review
IR21".)* **The correction.** An ask no higher than the floor a withdrawal asks at R's entry anyway is no burden there. With `M`
the maintenance with the tolerance of R's notional at `e_P`, rounded up: `a_X <= max(ceil(b_Y u / n_Q), M)` and
`ceil(a_Y u / n_Q) <= max(b_X, M)`. The asks are carried as before, each stayer's own. An ask is a floor on the other
side's withdrawals (`if (ask > floor) { floor = ask; }`, `KpfBiAnswerWithdraw.sil` 314) and the least of that side's
bond (`KpfBiState.sil` 302-314); it enters no due and no line. So what a stayer may now be held to beyond before binds
only where its own withdrawal's floor at the price is below the ask: for an ask at the maintenance, at prices more than
9 % below R's entry (where `mmr + g` of the notional at the price falls below `mmr` of it at the entry), and there by
the maintenance of the entries' gap, 0.05 KAS on 100 KAS of notional at a 1 % gap (c); for any ask up to `M`, by at
most `M` less what it was held to. Above `M` the comparison is as first written. Cost: one `quoteAt`, one product and
two `max`, about 60 bytes by my reading.

### 12.4 Who sorts: K's loop, signing at sending (IR18-3)

**The hole.** An out pays K its straight worth, `m_KP + m_KQ + diff`. Where one of K's lines is past its margin, K pays
that line's loss beyond its margin out of the other line's gain: 3.2's book, K paid 20 for lines worth 25. Whoever can
send an out K has authorised picks that moment: a stayer earns more by waiting for K's bust and sending it (5 KAS in
that book) than by liquidating K at its line (about 0.53 KAS; the review's c). A standing note (S2 as first written) is
that authority given beforehand; so is an out K signed and left standing, which is a complete transaction until P, Q,
the copy or K's coin moves.

**S1.** K's loop signs an out only to send it, at once, after checking it at its own reading (both of K's lines above
their lines, the rules of 12.2). An out that has not landed within a round (its copy taken by another out) is built
again on a free copy and signed again, and the coin of K's that the lost one spent is spent to K's own key, so no signed
out stays valid (IR12-7's way). The tool says, before it signs, that a signed out is an option on K's limit until then.

**S2, redesigned: an Executor's proposals** (the tool alone; no script, no name). An Executor's loop (any key's) reads
the registry, finds outs that pass (every rule of 12.2 is a number in the positions), and carries each one unsigned in
a carrier's payload, with an output of the tip to its own key, as `close-both`'s partials are carried
(`DESIGN-EXIT-ONE.md`, "How a partial reaches the counterparty"). K's job `sort --proposers KEYS --tip-max KAS` reads the
carriers of the keys it names (one `getUtxosByAddresses` a round for them, and for each new carrier its chain block and
the blocks that block merged, one to ten `getBlock`, at most two carriers a round: the load of `close-both`'s reading),
checks each proposal as its own, signs it and sends it at once, or leaves it. The Executor pays its carrier (about
0.024 KAS at an out's size) and is paid the tip by the act (principle 5).

**Without K's loop: it cannot, and why.** No script can bound the present price from above (review IR11-1), so nothing
but K at the time of sending can tell whether K's lines are within their margins. The one bound that could stand in for
K's signature is a committee price cited in the out (`KpfPriceCite`, 3,391 bytes, spent beside the out as a dispute's
answer spends it), at a grid time within the max delay, at which both of K's lines stand above their lines with the
tolerance counted against K; it would also close IR18-8 for those outs. **Not designed further**: it needs a price note
of the market and time (6,131 bytes and about 20 s, m: LIVE-26), which members' loops write only from posts they make
for times a dispute asks (`docs/RESEARCH-COMMITTEE-ONCHAIN.md` 9.1), so members would post on an out's request within a
budget of 1 KAS a day by default; it adds about 4,500 bytes to an out (an answer citing a note was 8,900 bytes, m:
LIVE-26), near the heaviest match relayed; and it is a price read by a re-pairing, which this page drops. A participant
whose loop is away is not left unsafe by this: its positions are watched by its own loop or a delegate's, and a delegate
disputes for it without its key but holds no key to sign an out. **So a participant away is not sorted until its loop
returns**, and the founder's "the Executor sorts" is met by K's loop as its own Executor (an Executor is anyone who
sends a transaction for a fee, the participant's own loop among them: `DESIGN-EXIT-ONE.md`'s words) and by any other
Executor's proposals that K's loop signs (question 9).

### 12.5 A middle behind its reserve is not re-paired (IR18-2)

**The review's case**: K behind one reserve in both lines; X and Y in the position. At any price one of K's lines is
owed by its stayer (an asset of the reserve) and the other owes its stayer (a claim on it, paid its share under a call).
The out replaces both by `diff`: the stayer the reserve owes is paid in full from the other stayer's margin, ahead of
the claimants (10 units at 10, price 11, claims paid half: the claimants 5 KAS poorer; the review's c).

**The same with K behind in one line** (c; the review found "no finding there"). P: K long 10 at 10 behind its reserve
against X, X 10 KAS in the position; Q: K short 10 at 10 in the position against Y, K 0.6 KAS, Y 10. Price 11, the
reserve called, its claims paid half. Closed by the call: X's 10 KAS go into the reserve, an asset for its claimants;
Y is paid its 10 and K's 0.6, 10.6. After an out (K and X sign, X for a tip; Y faced a side in the position and need
not): R pays Y 20 from X's margin, and K's pay, 0.6, goes into the reserve by the note. The claimants receive 0.6 in
place of 10, 9.4 KAS less; Y 9.4 more; K and X the same. It holds wherever K's line in the position is past its margin
and the reserve is called, or fails later. Uncalled, the reserve's gain on X is a gain of its own, which its withdrawal
gate never counts, so its owner may forgo it; but a reserve near a call cannot be told from one far from it without a
price.

**The choice: refuse K behind in either line.** Weighed against showing the reserve (spent and written again, as
`KpfBiHandOverBehind` shows its own, 750 bytes) and refusing a called one: that costs a spend of the reserve at every
out, restarts its takes' quiet (the reserve of a participant that quotes both ways is spent by every match it takes),
adds bytes and stack to the script likeliest above 230, and still lets a reserve near a call shed pairs. A K behind
keeps its marks (built), closes and nets with one counterparty; its units are already netted by market in its reserve's
rows, so what it does not get back by an out is the floors `F` of the re-paired legs and the fewer positions. This is a
rule of where a side keeps its margin, the same for every participant that chose a reserve (principles 3 and 4), not a
role. On the 249 form S3 keeps the cells where K is in the position in both lines and a stayer is behind (2.5); no out
spends or notes any reserve.

### 12.6 The model, rebuilt, and what the stayers pay (IR18-5, IR18-6)

**The model** (c; a `node` script outside the repository; to go into `sort_engine.rs` at S1 as a test with its seed,
12.9). Sompi throughout; a unit at 10 KAS; the reference terms (maintenance 500 bp, tolerance 50 bp, `PAY_MIN` 0.1 KAS).

- **Participants.** 40 a market: 4 that quote both ways, each with a margin rate drawn once from 5.5 to 6 % of the
  notional; 18 leaning long and 18 leaning short, each with a rate drawn once from 6 to 20 %.
- **Fills.** 1,000 a market, each one position: its long side drawn among the 40 by weight (one that quotes 0.5 w, one
  leaning long 0.9, one leaning short 0.1), its short side among the other 39 by the mirror weights (0.5 w, leaning
  short 0.9, leaning long 0.1), w = 1, 3 or 10. Units drawn whole from 1 to 100; the entry 10 KAS times one plus a draw
  from -1 % to +1 %, to the sompi; each side's margin its rate of the notional, rounded down; each side's ask the
  maintenance of the notional, rounded up (the tool's default).
- **Merges and nets.** All of a pair's positions become one leg in one step: legs of one direction at their weighted
  entry (rounded down for a long, up for a short); opposite legs cancel the smaller at those entries, the gain moved
  between the margins and both asks scaled down by the cancelled share of the notional; a pair at nothing ends and its
  margins come back. One merge and one net are counted for each position past the first.
- **A round**, until a round does nothing: (1) **withdrawals first**: every participant both ways that has not withdrawn
  withdraws each of its positions once, at 10 KAS (its gain moved into its margin and out of its counterparty's, the
  entry made 10, its margin brought to the floor, the maintenance with the tolerance of the notional at 10 or the ask
  where higher), skipped where under 0.1 KAS would come out; its time in each becomes odd, and those positions rest
  the round. (2) **Outs**: for each participant with long and short positions that did not withdraw that round, every
  pair of a long and a short of its that rested, under the rules of 12.2 (no stayer signs); taken equal units first,
  then the largest `u`, one out a position a round; R and Q' rest the round. (3) **Merges and nets** of every pair with
  two positions or more that rested; one whose positions hold an odd time is counted as the stayers' own.
- **Counted.** Positions and participants both ways at the end; the margins in positions at the end against those the
  fills wrote, split into the withdrawals' amounts, the outs' payments to the middles, and the pairs netted to nothing;
  operations, at 0.011 KAS a merge (m), 0.0137 a net (e), 0.0196 a withdrawal with its apply (m: P1) and 0.027 an out
  (e). **Tickets**, where every side keeps one on every position: at a merge one `replace` a side for every three dead
  notes; at a withdrawal both sides' tickets end (two `replace`); at an out the middle's two end (a `replace` on Q'
  where it stays, else a cancel; a cancel for P), the split stayer replaces its ticket on Q' and places one on R, and the
  stayer of an equal out replaces unless its leg, entry and letter are unchanged; 0.0434, 0.0834 and 0.0184 KAS (m:
  `DESIGN-EXIT-ONE.md` IR14-5); two tickets held a position at the end.
- **Markets.** 50 at each w, a 32-bit generator (mulberry32) seeded 7,919 m + w for market m = 1 to 50; the figures
  are averages a market, "most" the most over the 50.

**Results** (c, a market):

| | w = 1 | w = 3 | w = 10 |
|---|---|---|---|
| margins the fills wrote, KAS | 124,263 | 113,385 | 93,312 |
| merges and nets alone: positions; both ways of 40; most a participant | 505; 39.3; 37 | 472; 37.9; 39 | 326; 30.7; 39 |
| withdrawals alone (built): margins back; withdrawals | 56.4 %; 955 | 53.5 %; 865 | 48.2 %; 502 |
| **the sort**: positions; both ways; most | **333; 3.8; 22** | **319; 2.0; 22** | **244; 0.6; 21** |
| margins back: all; of it withdrawals; of it outs | 65.8 %; 56.4; **9.3 points (11,581 KAS)** | 66.0 %; 53.4; **12.5 (14,192)** | 64.0 %; 48.2; **15.8 (14,708)** |
| outs (splits); merges (the stayers' own); nets | 191 (169); 645 (150); 645 | 187 (168); 661 (133); 661 | 144 (133); 745 (66); 745 |
| rounds, most | 12 | 13 | 14 |
| fees of operations; of tickets where every side keeps a stop, KAS | 39.8; 156.2 | 38.4; 147.4 | 32.1; 104.0 |
| the same, withdrawals alone | 30.9; 111.9 | 30.0; 104.4 | 26.5; 72.5 |
| the asks as first written (12.3) | no out | no out | no out |
| without the piece's least | 192 outs; 332 positions | 188; 318 | 144; 244 |
| without the stayers' merges | 483 positions | 452 | 309 |
| equal sizes alone | 18 outs; 474 positions | 15; 446 | 7; 316 |
| no withdrawals first: positions; both ways; back | 397; 29.7; 10.3 % | 367; 27.9; 14.9 % | 271; 21.1; 19.3 % |

With withdrawals only where more than half a middle's pairs fail (the review's reading) the same model gives 353, 329
and 250 positions, 4.4 to 12.6 of 40 both ways, and 48.5 to 53.1 % back of which the outs 9.5 to 17.0 points; the
review's own reading gave 501 to 333, 4 to 6 both ways, 47 to 49 % back with the outs 13 to 21 points and withdrawals
alone 49 to 56 %. The same picture: **withdrawals, built today, free most of the margin; the outs bring back a further
tenth to a sixth of all of it, make almost every participant one-sided, and, through the stayers' merges after, cut
the positions by a quarter to a third.**

**What the stayers pay, and whether the sort is worth it where stops are kept** (c, the outs against withdrawals alone,
a market):

| | w = 1 | w = 3 | w = 10 |
|---|---|---|---|
| positions fewer | 172 | 153 | 82 |
| margins back, more | 11,581 KAS | 14,192 | 14,708 |
| fees more | 8.9 KAS | 8.4 | 5.7 |
| ticket fees more, every side keeping a stop | 44.3 KAS | 43.0 | 31.5 |
| of it the middles' own tickets; the rest (the stayers', and the merges after) | 11.3; 33.0 (0.17 an out) | 11.1; 31.9 (0.17) | 8.6; 22.9 (0.16) |
| ticket coins locked at the end, fewer | 344 KAS | 307 | 165 |
| a position fewer costs; its close later saves | 0.31 KAS; 0.0196 | 0.34; 0.0196 | 0.45; 0.0196 |

**Plainly: yes, the sort is still worth building where stops are kept, by margins and ticket coins, never by fees.** Its
outs cost the market 37 to 53 KAS more than withdrawals alone and bring back 11,600 to 14,700 KAS of margin (the costs
are a quarter to a half of one per cent of it) and 165 to 344 KAS of ticket coins at the end; the closes they save, 1.6
to 3.4 KAS, never pay for them. The review's "59 KAS and 318 KAS of ticket coins against 37.6 KAS saved" counted the
withdrawals' renewals (built, the middle's own right) as the sort's, and the new tickets' coins without the tickets the
merges after end. What remains is a transfer: the margins are the middles', and about 0.17 KAS an out of the ticket fees
is the stayers'. That is under 0.3 % of the margin each out frees (61 to 102 KAS); the founder decides whether it is
paid (question 6; recommended: no, as at merges and nets).

**The plan, changed where the numbers say so.**

- **Every middle withdraws first** (4.2): more margin back (64 to 66 % against 49 to 53 %) and fewer positions than
  withdrawing only where most pairs fail, for the same kind of statements.
- **The merges after withdrawals are the stayers' own loops'** (4.2): without them the outs leave the count near merges
  and nets alone (309 to 483 positions).
- **The job prefers splits whose split stayer holds no ticket**, and keeps the ticket holder in equal sizes (4.2).
- **Not taken**: outs only where neither stayer holds a ticket (where every side keeps a stop, that is no out at all);
  equal sizes alone (7 to 18 outs a market); tickets bound anew so that a split keeps Y's ticket on Q' (it would change
  the exit's binding, `DESIGN-EXIT-ONE.md` 2.2, and its sixteen scripts, for 0.13 KAS a split).

### 12.7 Copies, and the sort's time (IR18-4)

Every out is signed by K over the whole transaction, the copy's outpoint included (`SIGHASH_ALL`, as `KpfBiMerge.sil`
94 checks a side's). With one copy, any out that lands first kills every other signed out of the library and every
carried proposal within a block. With four (by `library copy`, written by `library create` as it writes the three
scripts it copies today), outs of different middles land side by side; K's loop builds on a copy no other out of its
own uses, chains its own outs on one copy (it knows each out's id before it lands), and signs again on a loss.

**The time** (e; the model's counts at w = 1 over 50 markets: 47,750 withdrawals and as many applies, 9,550 outs,
32,250 merges and as many nets; one library):

| | Copies | Chained, one a block (0.1 s) | Each waiting for the one before, 3 to 5 s (m: LIVE-34 to -36) |
|---|---|---|---|
| withdrawals (`KpfBiState`) | four | 20 minutes | 10 to 17 hours |
| their applies (`KpfStmtApply`) | one | 1.3 hours | 40 to 66 hours |
| outs (`KpfBiOut`) | four | 4 minutes | 2.0 to 3.3 hours (one copy: 8 to 13) |
| merges; nets | one each | about 54 minutes each | 27 to 45 hours each |

So the outs are no longer what bounds the time: a backlog's sort over a whole library is bound by the scripts of one
copy it leans on, the applies, merges and nets, unless their senders chain them (the built merge job sends one a pass
and waits for it to land). One market alone takes its 12 to 14 rounds of a minute and its operations: about a quarter
of an hour chained, a few hours not (first written "about 15 to 30 minutes" for 13 rounds). A book sorted as it fills
asks a few operations a minute. A library that runs the sort hard may take more copies of `KpfStmtApply`, `KpfBiMerge`
and `KpfBiNet` by `library copy`, with no script changed (21 KAS a script); not proposed for S1.

### 12.8 Bytes, stacks and the genesis: does S1 fit

**Today's scripts** (m: manifests and the scripts' pages): `KpfBiMerge` 2,445 bytes and 172 of the engine's 244 with
twelve arguments; `KpfBiNet` 3,843 and 148; `KpfBiMergeBehind` 2,970 and 188; `KpfBiNetBehind` 2,869 and 143;
`KpfBiNetHoldingFee` 6,902 (3,059 above the net); the part added 547 bytes to the withdrawal's answer (2,273 to 2,820);
`KpfOrderMatchBehind` first ran at 242 and was brought to 128; P1 landed at 1.37 and 1.56 times its reading. The
project's stack budget is 230.

**`KpfBiOut` by my reading**: from `KpfBiMerge` (two positions read, keys, letters, side times, signatures, the
cooldown, one output written) about 2,000 bytes; from `KpfBiNet` (`worth`, the bound) about 300; new: the split's
scaling with the `k` above 2^31 (about 300, as the part's), (i), (ii) and K's pay (200), the asks against `M` (150),
the least (60), Q' written (350), R's differences from P (Y's key, margin, ask, price and raised time: 250), the rest
(80), the small pay into Y's margin (60), the stayers' signatures (100): about 1,550 new. **About 3,900 bytes; 8,500 to
plan** (2,300 + 4 x 1,550); 5,300 to 6,000 at P1's ratios. The first writing's 3,100 was below `KpfBiNet`'s 3,843 for
more work. **The transaction**: a merge's is its script and about 1,900 bytes; an out adds a second position written
and K's pay: about 10,600 bytes at the plan's script, about 0.027 KAS with the copy's 0.002, under the heaviest match a
node relayed (15,514 bytes, m).

**Its stack**: a merge's 172 holds two positions' parts and the twelve arguments; an out keeps them and about twenty
more numbers live (`u`, `n_Q`, `diff`, three margins' pieces, two asks' pieces, `M`, K's pay, Y's time, Q''s parts,
the copy's place) and builds two output hashes: **195 to 230** (e). On the line. The builder scopes the arithmetic in
blocks, as `KpfOrderMatch` does, so that its figures leave the stack before the outputs are built; **where the first
compile asks above 230, the split moves to `KpfBiOutPart`** (the rules of 12.2 with `u < n_Q`; `KpfBiOut` then takes
`u = n_Q` alone: about 3,100 bytes and 5,900 to plan, stack 180 to 195; `KpfBiOutPart` about 3,900 and 8,500, 200 to
220). Both are then S1's, nine outs in ten being splits. The review would split at 200; this page takes the budget,
230, since S1 needs both either way.

**`KpfBiOutBehind`** (S3; K in the position in both lines, so no note and no reserve of K's): two layouts read, R of
the 249 form with each stayer's reserve id, a split stayer behind's second least; from `KpfBiMergeBehind` (188) and the
out's twenty more: **210 to 240**, about 4,300 bytes and 9,300 to plan: likely above 230, then two scripts by which
stayer is behind (X behind: Y struck again in the position; Y behind: entries one). Not built before run W3.

**Does S1 fit?** In bytes, yes: about 8,500 to plan against built scripts of 8,241 (`KpfOfferPlaceBilateral`) and
8,227 (`KpfResApplyLeftFeeBilateral`), and its transaction about 10.6 kB against 15.5 kB relayed. In the stack, on the
line: one script where its first compile asks 230 or less, else two with room. The genesis keeps the least copy of 7
KAS either way (73 or 74 outputs: 411,409 or 417,124 grams at 7 KAS against a block's 500,000), and the copies put 21
or 42 KAS away in the library.

### 12.9 Tests of S1

`sort_engine.rs` (the engine):

- (i), (ii), the asks against `M` and the least, each a sompi short refused and exact passed; 2.1's example passed (it
  was refused as first written); a piece below the least passed with Y's signature; equal sizes take no least;
- `diff` both signs, K paying into Y's margin from its coin where its pay falls below nothing; K's pay below 0.1 KAS
  added to Y's margin in R, and no output below it;
- R's leg past its bound refused (written by an undisputed lie, review T29-9's way), its entry nothing or above the
  limit refused;
- R's and Q''s cooldowns as a merge writes them, and a stranger's merge of R refused within two max delays of its
  landing; Q' keeps Q's count and mark; the split's asks sum to the whole; margins and asks at random and past 2^31
  units;
- the rest a DAA short; each refusal of 2.6;
- 10,000 random outs at 41 prices each with the least payment in: each stayer short by less than 0.1 KAS a position and
  the split stayer by less than 0.15, K above its lines' worth by less than 0.1, the coins summed;
- X's ticket executed on R and Y's refused; X's ended by R's next merge;
- four copies: two outs on two copies land in one block; two on one copy, the first to land stands;
- sizes and stacks printed and pinned; the genesis of 61 (or 62) names, its storage mass and least copy;
- `sort_model`: the model of 12.6 with its seed, its counts printed (positions, both ways, margins back split,
  operations, tickets).

`sort_cli.rs`: `position out` told (the option on K's limit said) and refused where K stands below its line at the
reading; the job `sort` withdrawing every middle's positions first, sending outs, building and signing again an out
that lost its copy, spending the coin of an out not landed within a round; with `--proposers`, a proposal read from a
carrier, signed and sent, and one past `--tip-max` left; a stayer's merge job merging R where K's time is odd; the
Indexer rebuilding R and Q'.

Run with `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test sort_engine` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test sort_cli`.

## 13. S2: an optimistic out with a buffer (the founder's question of 8 December 2026)

After 12.4 dropped every out without the middle's signature, the founder asked whether the out could not be designed
with a margin of safety, so that an Executor sorts a participant who is away. This section answers on paper, at
`0fb2650`. Nothing compiled, run or sent to a node; no script or source changed. Numbers marked (c) are from `node`
scripts outside the repository, each described where it is used. **It changes nothing above it until the founder
answers questions 13 to 19 of section 10**; where they are taken as recommended, 0.3, 3.1, 8, 9 and 12.4 are corrected
in place.

**The first idea**, given with the question: the out without K's signature becomes an optimistic statement, as closes
are; an Executor states it at a price of one grid time with a bond, the script holds K above its line in both positions
by a buffer (the tolerance g, or more) at that price, anyone disputes a lie within the dispute period and the
committee's posts answer it, and after the period the out applies. It is checked here and kept, changed in two places:
P and Q are read, not frozen (13.1), and the buffer is judged at the committee's price, not at the stated one (13.2).

Words, besides those of the page: **S2** here is the optimistic out; 12.4's proposals, which K's loop signs at sending,
are "the proposals" and stay as written. **E** the Executor that states; **t0** a grid time; **p** the price E states;
**c** the committee's price of t0; **K's line** in a position the maintenance less the tolerance of its notional (4.5 %
at the reference terms), **K's bust** its margin there gone; **K's cushion** the move from c that takes K's weaker line
to its bust; **the slack** the larger of what the pot rule's two comparisons leave over,
`max(floor(m_Y u / n_Q) - diff - m_KP, m_X - diff - ceil(m_KQ u / n_Q))`, which is the most an out can move past K's
limit (by 2.2's parallel lines: past K's bust in P, X's extra is at most the first; in Q, Y's at most the second).

### 13.0 The answer first

1. **Yes, with a statement, a leave and a watch.** K writes beforehand a **leave**, an object of its own (one a terms:
   its own buffer, its most tip, the stater it allows, an expiry), and withdraws it with its key at once. Any E then
   **states on K's leave**, with a bond, that at the committee's price of a grid time both of K's lines in P and Q stand
   above their lines; the statement reads P and Q from their bytes and moves nothing. Anyone disputes it within the
   dispute period; the members' posts answer it (`docs/RESEARCH-COMMITTEE-ONCHAIN.md` 9) by K's lines at c; unanswered,
   it lapses and K's leave comes back as it was. Undisputed, or answered right, the built `KpfStmtApply` arms K's leave
   for P and Q, and the out is S1's `KpfBiOut` with the armed leave in place of K's signature (13.1). P and Q stay live
   throughout: a stayer may close, add, or liquidate K, and any change of either kills the armed leave.
2. **IR18-3 is closed for a right price, but for jumps.** The sender can no longer choose K's bust, only a grid time at
   which K stood above its line at c. K's limit is then lost only to a move past its cushion, at the least the line's
   4.5 % of the notional at the reference terms, before the out lands: 66 to 80 s, 270 s at the latest where disputed
   (13.6). The 51-hour feed's largest moves are 1.04 % in 70 s and 1.43 % in ten minutes (`RESEARCH-COVER.md` 3.4);
   under the cover research's jump laws an out costs K, in expectation, 2.8 x 10^-6 to 1.9 x 10^-5 KAS on 100 KAS (c). In
   IR18-3's own book the out is now refused above 10.51, where it was sent at 11.5: a jump of 9.4 % within the minute.
   **A lie is closed only by a dispute**: with a watch for K (its own loop or a delegate's, holding no key) a lie never
   applies (answered wrong, or void on a lapse); with nobody watching K, IR18-3 is open again by a lie.
3. **The buffer is the line; the protocol adds the citation's spread, and K's leave its own number.** The spread (at most
   a quarter of g, 12.5 bp) makes "above its line" mean that no liquidation of K stated at t0 would be right; K's own
   number serves thin terms (the tool writes `max(0, 150 bp - (mmr - g))`: nothing at the reference terms, 75 bp at a
   maintenance of 100 and a tolerance of 25). **Not g at the stated price, as first put**: the answer judges K's lines at
   c, not the distance of p from c, so g is not spent; spent, it refuses 12 to 21 points more of a lean middle's pairs
   (c) and guards nothing the line does not. E5's one-sided band does not enter: nothing paid reads p (13.2).
4. **What still leaks, and to whom.** (a) The ten seconds E sees beyond t0 (the max delay): after a jump larger than
   K's cushion, E states the grid time before it. On a standing leave that is worth 0.003 to 0.022 KAS a day on 100 KAS
   of K's notional at the reference terms (c, jump laws L1 to L3), and it goes to the stayer facing K's broken line, to
   E only where they are one or agree. (b) An armed leave its E does not send: an option on the same jumps until anyone
   sends the out (K's watch does at once), disarms it (anyone, from `t0 + 1,300` DAA) or changes P or Q. (c) A
   liquidation fee a stayer did not claim, as in S1 (IR18-8). The stayers lose nothing more: the pot rule holds as in
   S1, and they keep every right while the statement stands.
5. **The bond is the slack**, the most the out can move past K's limit (as E2 staked what a note asks): in the model a
   median of 26 KAS, a tenth of R's notional, against a median of 3.41 for twice K's lesser margin at the bond rate. A
   lie then pays only where it is disputed less than 50 to 58 % of the time, against 80 to 91 % (c). A dispute nobody
   answers lapses at `P_PRICE` with both bonds back, as a close's price does.
6. **Races** (13.4): whatever changes P, Q or K's leave first wins over an armed leave by killing it; a statement that
   has landed on K's leave goes on to its end (270 s at the most); two Executors on one leave, the first to land.
7. **Scripts** (13.5): two names, `KpfBiOutState` (the leave, the statement, the disarm: about 2,300 bytes by my
   reading, 5,600 to plan, stack 150 to 185) and `KpfBiOutAnswer` (dispute, answer, lapse, dismiss of a kind 16 of its
   own: about 4,250, 5,600 to plan, stack 125 to 160); `KpfBiOut` takes the armed leave (+250 bytes, +1,000 to plan,
   +2 to +4 on its 195 to 230, or +1 with the check moved out). `KpfStmtApply`, `KpfStmtVoid` and `KpfPriceCite` serve
   as built. The genesis: 63 names and 75 outputs after S1 (64 and 76 with `KpfBiOutPart`), the least copy 7 KAS; with
   S3 and S4 after it, 79 outputs and 8 KAS, where without S2 it stays 7 (c).
8. **Cost and time** (e, 13.6): three transactions, about 0.061 KAS (the statement 0.020, the apply 0.009, the out
   0.033), 2.3 times S1's 0.027, and K's tip to E (at most 0.1 KAS by the tool's default); 66 to 80 s against S1's 3 to
   5. A dispute adds 0.07 to 0.11 KAS, paid out of the losing bond, and one to three minutes. The leave: 0.018 KAS to
   write or to withdraw, 1 KAS held while it stands.
9. **How much it sorts** (c, 13.7). An away middle cannot withdraw first, so the pot rule takes 96 % of its pairs where
   it posts lean margins (5.5 to 6 % of the notional) and a quarter where it holds 6 to 20 % as its stayers do. Of the
   lean middle's pairs, K above its line at c moved by the spread passes 91, 80 and 37 % where the price is within 0.5,
   1 and 3 % of its entries.
10. **Build it? Not now.** After S1's run on testnet-10, after run W3 (which measures whether members answer a disputed
    price in time, q, on which S2's every dispute rests) and after S3 (principle 7: the cells of the skeleton before a
    feature); and only if S1's run shows away middles holding back a share of the outs worth two scripts, or the founder
    wants a participant sorted while its key stays cold. Seven questions for the founder: section 10, 13 to 19.

### 13.1 The design, step by step

| Step | Who | Script | What it checks, and what it writes |
|---|---|---|---|
| The leave | K's key | `KpfBiOutState.leave`, beside a copy, as an order is placed | a new object of K's: its key, the terms' hash, K's own buffer `B_K`, the most tip, the stater (any key, or one key K names), its expiry; 1 KAS |
| 1. The statement (kind 16) | any key E allowed by the leave, with a bond | `KpfBiOutState.state` | below; K's leave goes on under the statement's hash, holding the bond more |
| A dispute | anyone, a bond as large as E's, until `t0` + the max delay + a dispute period | `KpfBiOutAnswer.dispute` | one point, the claim; the object holds the disputer's key and bond |
| The answer | anyone, with the committee's price note of t0 | `KpfBiOutAnswer.answer`, `KpfPriceCite` spent beside it | right: the statement stands again; wrong: K's leave again (bonds below) |
| The lapse | anyone, `P_PRICE` (1,800 DAA) after the dispute | `KpfBiOutAnswer.lapse` | K's leave again; both bonds back |
| 2. The apply | anyone, a dispute period after the statement landed, or at once where it stands again | `KpfStmtApply` (built) | entry 0: K's leave armed, at its own place; E's bond back |
| 3. The out | anyone; nobody signs | `KpfBiOut` (S1's, one change) | 12.2, with the armed leave in place of K's signature; the leave written again unarmed; the tip to E |
| The disarm | anyone, from `t0 + 1,300` DAA | `KpfBiOutState.disarm` | an armed leave written again unarmed |
| The withdrawal | K's key at once; anyone from the expiry | `KpfBiOutState.unleave` | the leave, unarmed or armed (not under a statement), ended; its coins to K's key |
| A late statement | anyone | `KpfStmtVoid` (built) | K's leave again; E's bond lost, half to whoever ends it and half burned |

**The statement.** It spends K's leave (unarmed; E the stater it names, or any key where it names none; its terms those
of P and Q) and E's coin. **P and Q are not spent**: E shows their bytes (the terms, the root of the legs, the moving
parts and the legs), and the script hashes them as an answer hashes a position (`KpfBiAnswerPrice.sil` 142) and reads
K's two lines from them. A statement shown other bytes than P's and Q's arms a leave that no position matches: E's
loss alone. It requires one terms (the leave's) and one leg head, one leg of 111 bytes each, K a side of each by one
key, long in one and short in the other; `t0` on the grid and `tx.daa >= t0`; the tip no more than the leave's; the
bond at least the slack and 0.2 KAS; E's signature; and **the claim at p**: each of K's lines, at p moved against it by
a quarter of g and `B_K`, holds K's equity at or above its line there. `said` (about 268 bytes, e): p, P's and Q's
hashes, the leg head (the members read the market there), K's two lines (direction, units, entry, margin), `B_K`, the
tip and E's key. The change binds the leave's state as its position, kind 16, and the terms' max delay and dispute
period.

**The answer judges the claim, not the price.** Right where, at c moved against K by the citation's spread and `B_K`,
both of K's lines, computed from `said`, stand at or above their lines; wrong otherwise. Right: the statement stands
again and the disputer's bond is lost (a quarter to E, a quarter to the answerer, half to the copy, as the built answers
share it). Wrong: K's leave again, unarmed; half of E's bond to the answerer and half to the copy; the disputer's bond
back. **One point only**, the claim, an even point as a price is: any other is refused at the dispute, so no point that
nobody can answer holds K's leave. **The lapse** gives K's leave back and both bonds, at `P_PRICE`, the rule of a
close's price (`KpfStmtDisputePoint.sil` 172-178, 222): an away K is kept as it was whenever the committee is silent,
and E pays for the silence its fees alone.

**Kind 16, with dispute entries of its own.** The built `KpfStmtDisputePoint` disputes kinds 2 to 15 alone
(`KpfStmtDisputePoint.sil` 132-134), so no built dispute takes the out's statement, and no built answer ever sees one;
`KpfStmtApply` and `KpfStmtVoid` read no kind but 2 to 4, 8 and 13 (`KpfStmtApply.sil` 158, `KpfStmtVoid.sil` 178), so
they apply and void it as built. Its disputes carry a tag of their own, which nothing built reads. *Rejected*: kind 4's
number on the built dispute script, whose lapse rule fits, because its safety would rest on every built answer of kinds
2 to 4 refusing a `said` it was not written for, and `KpfStmtAnswerRow` reads `said` alone and holds no position to
bytes (`KpfStmtAnswerRow.sil` 151-199). The leave's states carry tags no other object uses, so no answer of a position
can show bytes that hash to them.

**The apply and the out.** The built apply writes entry 0 at the object's own place (`KpfStmtApply.sil` 134-138): K's
leave **armed**, its state the leave's with P's and Q's hashes, t0, the tip and E's key. The out is 12.2 with one
change to rule 10: K's signature, **or** an armed leave of K's whose P's and Q's hashes are this out's, spent and
written again unarmed; then the tip to E's key out of K's pay (refused where K's pay is below the tip and `PAY_MIN`).
Every other rule of 12.2 holds as in S1; anyone sends it, and K's watch does at once. P and Q have rested by then: the
out lands at least a dispute period after the statement, which moved neither. **The disarm** from `t0 + 1,300` DAA (50 s
after an honest out lands) bounds how long an armed leave stands where nobody sends it; no script can hold a
transaction to no later than (`KpfStmtDisputePoint.sil` 250-253), so nothing shorter can be had on chain.

**Why P and Q are not frozen (the first idea's reading).** A statement that spends P and Q into itself until applied
(a) takes from both stayers, for 66 to 270 s, every close and the liquidation of a K that crosses its line, and on a
void hands the stayer facing K's weaker line back a K that may be past its bust; (b) must write R and Q' itself for the
built apply, so S1's arithmetic twice, about 12,000 bytes to plan and a stack past 230; (c) still has no deadline for its
apply. Reading P and Q from bytes that the armed leave binds by hash keeps every right of the stayers and S1's arithmetic
in one script.

**K's leave, not the mark.** The mark is a bit of the position that both orders set at the match, already the stayers'
leave to be re-paired and the leave to merge across markets (question 3); one side cannot withdraw it, and it is set
before K knows it will be away. The leave is K's alone: written by its key, withdrawn by its key at once (unarmed or
armed; a statement that has landed on it goes on to its end, at most 270 s), and ended by anyone from its expiry (a day
unless K says more, thirty days at the most: a tool rule), its 1 KAS back to K's key. It names the stater it allows:
any key, or one key, a delegate's, so that only that Executor can lie. One leave carries one out at a time (about 75 s);
a K with many pairs writes several.

### 13.2 The buffer

| Source | Size | What it asks of the buffer |
|---|---|---|
| The answer's band (the tolerance g) | 50 bp | nothing: the answer computes K's lines at c; how far p is from c is E's own risk (two readers of one grid time differ by up to 15.5 bp: `docs/DESIGN-BILATERAL-STEP2.md` 2.8), so E states only where K passes with that to spare |
| E5's one-sided check | the spread, at most g / 4 | the spread against K, as a liquidator stating at t0 may state it in its own favour: then "above its line" is "no liquidation at t0 would be right". Nothing else: no payout reads p |
| The max delay | 100 DAA, 10 s past t0 | a jump past K's cushion within it is E's to choose: 13.3 |
| The dispute period and the answer | the out lands 66 to 80 s after t0; 270 s at the latest | P and Q are live: K's lines move, the stayers keep their rights; only a move past K's cushion harms K |

**Moves** (c). At 5 % a day one standard deviation is 0.054 % in 10 s, 0.147 % in 75 s and 0.272 % in 255 s (0.045 %,
0.123 % and 0.227 % at 80 % a year). The feed's 1.04 % in 70 s is seven of those deviations, so the tail is jumps, not
the bell: the cover research's laws (`RESEARCH-COVER.md` 3.5: jumps of 1 % and more, L1 one a week thinning as the cube,
L2 one a week as the square, L3 one a day as the cube; here either way harms K, which is long in one line and short in
the other). The expected loss past K's limit is `lambda T E[min((J - k)+, slack)]` at a cushion k and the slack a tenth
of the notional:

| K's cushion at c | jumps past it (L1; L2; L3) | an out, 75 s | the latest, 255 s | the look-ahead alone, 10 s | a leave standing a day |
|---|---|---|---|---|---|
| 4.5 % (the line, the reference terms) | 1.1 %; 4.9 %; 1.1 % of jumps | 2.8 x 10^-6 to 1.9 x 10^-5 KAS | 9.4 x 10^-6 to 6.6 x 10^-5 | 3.7 x 10^-7 to 2.6 x 10^-6 | 0.0032 to 0.0223 |
| 5.0 % | 0.8 %; 4.0 %; 0.8 % | 2.2 x 10^-6 to 1.7 x 10^-5 | 7.5 x 10^-6 to 5.6 x 10^-5 | | 0.0025 to 0.0190 |
| 1.5 % (thin terms with the tool's `B_K`) | 30 %; 44 %; 30 % | 2.7 x 10^-5 to 1.9 x 10^-4 | 9.2 x 10^-5 to 6.4 x 10^-4 | | 0.031 to 0.22 |
| 0.75 % (a maintenance of 100 bp, a tolerance of 25, `B_K` nothing) | all | 9.2 x 10^-5 to 6.5 x 10^-4 | 3.1 x 10^-4 to 2.2 x 10^-3 | | 0.11 to 0.75 |

KAS on 100 KAS of K's notional; "a leave standing a day" counts every jump of the day, each of which E can meet with the
grid time before it. **K crossing its line between t0 and the out** harms nobody: K is paid exactly its lines' worth
(2.2), and the stayer facing that line may liquidate K first (the armed leave dies) or, not doing so, loses only a fee
it did not claim, as in S1. **K crossing its bust** moves the excess past it, up to the slack, from K to the stayer
facing the broken line, who, were it honest, would have liquidated K at its line first; with P and Q frozen (13.1) the
same move would also have taken that stayer's liquidation away and, on a void, handed it back a K past its bust.

**So the buffer needed.** At the reference terms the line, 4.5 % of the notional, is three times the log's largest
ten-minute move: the protocol asks the citation's spread and K's leave nothing more. Where the terms are thin, K's leave
brings the cushion to 1.5 %: `B_K = max(0, 150 bp - (mmr - g))`, which the tool writes by default. What each buffer
costs a lean away middle (c; 13.7's model, the share of its pairs the pot rule passes that also stand above their lines
at c moved by the buffer):

| The price within, of K's entries | nothing (S1's own rule at its reading) | 12.5 bp (the spread) | 25 bp | 50 bp (g, the first idea) | 100 bp | 150 bp |
|---|---|---|---|---|---|---|
| 0.5 % | 95.4 % | 91.4 % | 85.8 % | 70.5 % | 34.9 % | 10.4 % |
| 1 % | 84.8 % | 79.6 % | 73.5 % | 59.6 % | 28.5 % | 6.4 % |
| 3 % | 41.0 % | 36.8 % | 32.6 % | 24.3 % | 10.1 % | 2.2 % |

**IR18-3's book** (3.2: K long 10 at 10 against X with 30 KAS, K 10; short 10 at 10 against Y with 10, K 10). The claim
holds only up to 10.526 at nothing, 10.513 at the spread, 10.474 at g (c); the out sent at 11.5, where Y gains 5 KAS
against 0.53 for a liquidation, now needs a jump of 9.3 to 9.8 % between t0 and the out.

### 13.3 Who can still take value, and the bond

| Who | How | Bound |
|---|---|---|
| E | the grid time, chosen after seeing ten seconds past it | 13.2's last column but one; the gain is the stayer's facing the broken line, E's only where they are one or agree |
| E | which out: pairs, splits, order | none from the stayers (the pot rule, 2.2) nor from K (paid its lines' worth at c); tickets ended as in S1, at most once a minute a position (7.3) |
| E | a lie | the bond; disputed and answered, E loses it; disputed and unanswered, the lie is void |
| E | an armed leave it holds back | an option on 13.2's jumps until anyone sends the out, disarms it from `t0 + 1,300` or changes P or Q: about 1.3 x 10^-4 to 9.3 x 10^-4 KAS an hour on 100 KAS at the line (c) |
| E | K's leave kept busy by statements that lapse | its fees, about 0.02 KAS a statement, and, where the committee answers, its bond; K's sort waits: the state without S2 |
| A stayer | the one facing K's weaker line gains from a jump past K's cushion | as E's first row; waiting for K's bust in place of liquidating pays only while a leave is armed and nobody sends the out |
| A stayer | blocks an out by changing its position (an addition, a close) | the state without S2; not a harm |
| K, or its watch | disputes a right claim after an adverse jump, to void the out | only where the committee is silent; answered, it loses its bond, the slack |
| A committee member | posts a false price | as for every price answer: members holding the quorum are needed, and two prices of one time are forfeited (`docs/RESEARCH-COMMITTEE-ONCHAIN.md` 5); one member's silence lapses the dispute, which keeps K as it was |

**The bond.** A lie applied moves at most the slack from K to a stayer, and the statement can count the slack from the
bytes it is shown. The slack staked, as E2 staked what a note asks of a reserve, against the rule of a statement on a
position (twice the lesser margin, here K's, at the bond rate), in 13.7's pairs of a lean K against stayers at 6 to
20 % (c; the break-even `p* = G / (G + q S + f)` of `docs/ECONOMICS-AS-BUILT.md`, with fees of 0.06 KAS):

| | The bond, median | Of R's notional | A lie of the slack pays unless disputed with a chance above (q 0.73; q 0.999) |
|---|---|---|---|
| the slack | 26.04 KAS | 10.2 % (90th percentile 13.7 %) | 0.58; 0.50 |
| twice K's lesser margin at 10 % | 3.41 KAS | about 1.1 % | 0.91; 0.88 |
| P183's numbers with K at 5.5 KAS: the slack; the rule | 4.5; 1.1 KAS | | 0.57 and 0.50; 0.84 and 0.80 |

E locks the slack for about a minute an out. A wrong answer pays its writer half of it (5 % of R's notional at the
median), so a lie on any leave pays a stranger to dispute and answer it. **Who disputes a lie**: K's watch, which
holds no key (12.4), and anyone for half the bond. **With nobody watching K and nobody hunting, no bond deters**: a lie
stated at K's bust applies, and IR18-3's 5 KAS is taken. That is the exposure an away K without a watch already has to
its two counterparties' lies on each position (a lied close or liquidation applies undisputed); S2 widens it from them
to any key the leave allows, which is why the leave can name one.

### 13.4 Races

| Operation | Against the statement | Against the armed leave |
|---|---|---|
| K's own statements on P or Q (a withdrawal, a part, a close); K's S1 out | first to land; a later change of P or Q leaves the claim of old bytes | dies: P's or Q's hash differs |
| K's withdrawal of its leave | first to land; on a leave under a statement it waits for the statement's end | ends it |
| A stayer's close, a close by both, a hand-over, an exit ticket executed, an addition | as K's | dies |
| A liquidation of K | as K's; where K crossed its line, the right end | dies |
| A merge or a net by nobody of P or Q with another position of the same pair | as K's | dies; the next statement takes the merged position |
| A stayer's statement on P or Q | the position is under a statement and not a position: the out cannot take it | dies when the position comes back changed |
| Marks | none: S2 is of the 183 form alone, as S1 | |
| Parts (P1) | a part is a withdrawal: as K's | dies |
| Exit tickets | untouched by the statement (P and Q are not spent); at the out as in S1 (5.1) | |
| The one-minute rest | none asked: the statement moves nothing | P and Q have rested by the out, which lands a dispute period after the statement |
| Two Executors on one leave | the first to land; the other is built again on another leave | |
| Two leaves armed for one P | | the first out stands; the other dies and is disarmed from `t0 + 1,300` |
| Copies | four of `KpfBiOutState` (12.7's way); `KpfStmtApply` one, so 12.7's bound, the applies, grows by one an out | four of `KpfBiOut` |

### 13.5 Scripts, bytes, stacks and the genesis

| Script | What | Mine | To plan (copied + 4 x new) | Stack (e) |
|---|---|---|---|---|
| `KpfBiOutState` (new) | `state`: P and Q shown and hashed, K's lines read (about 900 bytes, from `KpfBiMerge`'s reading and `KpfBiAnswerPrice.sil` 142), the claim at p (300), the slack (200), the leave read and the statement written (400, from `KpfBiState`); `leave`, `unleave`, `disarm`, `release` (500) | about 2,300 | about 5,600 (1,200 + 4 x 1,100) | 150 to 185: `KpfBiState` asks 122 with one position and twelve arguments; two positions' parts and ten more |
| `KpfBiOutAnswer` (new) | `dispute`, `lapse`, `dismiss` (from `KpfStmtDisputePoint`, 2,803 compiled), `answer` (the citation and the ends, about 1,000 of `KpfBiAnswerPrice`'s 1,703); new: kind 16 and its tag, one point, the claim at c from `said`, the market from the leg head | about 4,250 | about 5,600 (3,800 + 4 x 450) | 125 to 160: `KpfBiAnswerWithdraw` asks 121 (m), and K's two lines add about ten |
| `KpfBiOut` (S1's, one change) | an armed leave in place of K's signature: its state from P's and Q's hashes, which it has, and three arguments (the leave's state, the tip, E's key); the leave written again; the tip | +250 | +1,000 (8,500 to 9,500; with `KpfBiOutPart`, each) | +2 to +4 on 195 to 230: **the doubt grows**. Fallback: the check moves to an entry `use` of `KpfBiOutState` spent beside the out, and `KpfBiOut` reads only its head, as `KpfBiAnswerPrice` reads `KpfPriceCite`'s: +80 bytes, +1 |
| `KpfStmtApply`, `KpfStmtVoid`, `KpfPriceCite`, `KpfObject` | as built | | | |

Both new scripts sit well under the budget of 230. Their transactions are about 6,950 bytes (the statement) and about
10,500 (an answer with its citation; LIVE-26's was 8,900), and the out about 12,060, under the heaviest match relayed
(15,514, m). A change to `KpfBiOut` costs nothing beyond S2's names, which make a new library in any case
(`KpfObject.sil` 8-10).

**The genesis** (c, as 6's table: about 3,636 grams an output at 11 KAS a copy and 5,714 at the least copy):

| After | Names | Outputs | Grams at 11 KAS | At the least copy | Least copy |
|---|---|---|---|---|---|
| S1 and S2 | 63 | 75 | about 269,068 | about 422,838 | 7 KAS (6.67) |
| S1 with `KpfBiOutPart`, and S2 | 64 | 76 | about 272,705 | about 428,553 | 7 KAS (6.76) |
| and S3 and S4 | 67 (68) | 79 (80) | about 283,614 (287,251) | about 445,696 (451,411) | **8 KAS** (7.02, 7.11); without S2, 7 |

`library copy` writes three more copies of `KpfBiOutState` (21 KAS put away at 7 KAS a copy); `KpfBiOutAnswer` keeps
one, disputes being rare. **Node load, stated**: a member's loop listens to one address more a library
(`KpfBiOutAnswer`'s, beside the two dispute scripts' of `docs/RESEARCH-COMMITTEE-ONCHAIN.md` 9.1) and reads the market
of a kind 16 dispute from `said`'s leg head, held to the statement as it holds a statement's legs (that page's 9.2, c);
a watch for K follows each of K's leaves as it follows a position; the Indexer reads leaves, statements on them and
armed leaves beside S1's out. No subscription per position.

### 13.6 Cost and time

| | Bytes (e) | Fee at the floor (e: 2.54 grams a byte, 0.002 a copy) | Who pays |
|---|---|---|---|
| 1. the statement | about 6,950 | 0.0197 KAS | E |
| 2. the apply | about 2,680 | 0.0088 | E (or anyone) |
| 3. the out | about 12,060 | 0.0326 | E, or K's watch where it sends first |
| **an out, undisputed** | | **about 0.061 KAS: 2.3 times S1's 0.027**, and K's tip to E | K pays the tip out of its pay; E the fees |
| a dispute, the posts, the note, the answer | | 0.072 to 0.077 KAS more where 3 members make the quorum, 0.094 to 0.114 where 11 do | out of the losing bond (the answerer's half) |
| the leave written; withdrawn or disarmed | about 6,100 each | 0.0175 each; 1 KAS held | K; anyone |

E's costs (0.061 KAS, the slack locked a minute, the lapses' fees) set K's tip near 0.1 KAS, the tool's default most:
about four times what K's own loop pays in S1, and under 0.2 % of the margin an out frees (61 to 102 KAS, 12.6).

| Time from t0 (e) | Undisputed | Disputed, answered right | Disputed, unanswered |
|---|---|---|---|
| the out lands | 66 to 80 s (the statement 3 to 10 s, the period 60, the apply 3 to 5, the out 0.1 to 5) | about 2 to 2.5 minutes where the members listen (38 s an answer, LIVE-26's 40 s); 270 s at the latest | no out: K's leave back at about 4.5 minutes |
| S1, for the same out | 3 to 5 s | | |

A leave carries one out at a time, so an away K's sort goes about 75 s an out a leave: a K of ten outs, about 13
minutes on one leave, or rounds of a minute or two on several.

### 13.7 How much it sorts (the pair model)

**The model** (c; a `node` script outside the repository). Sompi; a unit at 10 KAS; the reference terms. Each draw is
one pair of positions of K: units drawn whole from 1 to 100 for each, entries 10 KAS times one plus a draw within 1 %,
K long in one and short in the other by a coin; each margin a rate of its notional at entry, rounded down, the rate
drawn once a margin (K's and the stayers' ranges below); every ask the maintenance, rounded up. P is the smaller, `u`
its units. The rules of 12.2 with no signature: (i), (ii), the asks against `M`, the piece's least, no margin below
nothing. Then c drawn within 0.5, 1 or 3 % of 10, and K's two lines checked at c moved against each by the buffer, each
whole position's line at 450 bp of its notional there. 100,000 draws a row, mulberry32 seeded 21 to 23.

| K's margins; the stayers' | The pot rule passes | K above its line at c moved by 12.5 bp, of those, at 0.5; 1; 3 % | All draws, at 1 % | The slack, median of R's notional |
|---|---|---|---|---|
| 5.5 to 6 %; 6 to 20 % | 95.7 % | 91.4; 79.6; 36.8 % | 76.2 % | 10.2 % |
| 6 to 8 %; 6 to 20 % | 84.5 % | 100.0; 98.8; 73.9 % | 83.5 % | 9.2 % |
| 6 to 20 %; 6 to 20 % | 25.1 % | 100.0; 99.6; 92.7 % | 25.0 % | 6.6 % |

The two rules pull apart: the pot rule passes a K that holds no more margin than its stayers, and the line passes a K
that holds well above 4.5 %. A K at 6 to 8 % meets both best. An active K withdraws first (S1, 2.2), which an away K
cannot, so the market model of 12.6 bounds S2 from above by its row "no withdrawals first": were every middle away, 271
to 397 positions a market would stay against the sort's 244 to 333, and 21 to 30 of 40 participants both ways against
0.6 to 3.8, before any buffer.

### 13.8 Whether to build it, and when

**Recommended: keep this design, build it only after S1's run on testnet-10, run W3 and S3, and only where S1's run
shows it is worth two scripts.**

- **For it**: it answers the founder's model for a participant who is away, with no party clearing for others: E is
  any key, paid by the act at a sum K wrote (principle 5); the stayers lose nothing (the pot rule) and keep every right
  while it stands; K loses its limit only past a cushion of at least its line, about 10^-5 KAS an out on 100 KAS. It lets
  a participant keep its key cold while a keyless watch serves it.
- **Against it now**: (a) every dispute rests on the committee answering in time, and q is not known on a node (run W3:
  today nobody has posted, q = 0 on testnet-10), though a silent committee voids the out and harms nobody; (b) it rests
  on a watch for K, without which a lie applies; (c) it reads a price, which the sort's other steps never do (9); (d)
  it sorts less than S1 (no withdrawals first: lean middles, near their entries) at 2.3 times the fee, about 0.1 KAS of
  tip, and about twenty times the time; (e) it adds two names, moves the least copy to 8 KAS at S4, and adds to
  `KpfBiOut`'s stack, S1's one doubt.
- **When**: S1 first (S2 extends its script); then S1's run, counting the outs that wait on a middle whose loop is
  away (the measure of S2's worth); run W3 (q and the members' answer times, against `P_PRICE`); S3 (the 249 cells, the
  skeleton before a feature); then S2 where S1's run shows away middles holding back, say, a tenth or more of the outs
  that pass the pot rule. Until then an away participant is sorted on its return, or by its loop kept running anywhere
  (12.4), and the proposals stay its tool.
- **Not taken**: a cited committee price in the out (12.4): an out cannot hold its own landing to its price's time, so a
  note of an old time where K stood well would serve at any later time, K's bust among them; S2's statement holds its
  landing within the max delay of t0 (`KpfStmtApply.sil` 99-103), which is why it is a statement. A shorter max delay for
  the out's statement (half the look-ahead, at the cost of honest statements voided on a busy node: LIVE-35's 802 DAA
  late at the floor). Freezing P and Q (13.1).

### 13.9 Tests, if it is built; what is not known

`sort_away_engine` (the engine): the claim a sompi short refused and exact passed, at p when stated and at c when
answered, each of K's lines, with the spread and `B_K`; a statement shown bytes other than P's arming a leave no out
can use; the slack as the bond, a sompi short refused; kind 16 refused by the built `KpfStmtDisputePoint`, and every
built answer of kinds 2 to 4 refusing the out's statement; a dispute of any point but the claim refused; the lapse at
`P_PRICE` with both bonds back and K's leave unarmed; wrong and right as the built answers share the bonds; the built
`KpfStmtApply` arming the leave and the built `KpfStmtVoid` ending a late statement; `KpfBiOut` with an armed leave in
place of K's signature, every rule of 12.2 again, the tip below K's pay and `PAY_MIN` refused; any change of P or Q
between the apply and the out killing it; the disarm a DAA before `t0 + 1,300` refused; K's withdrawal at once, armed
or not, and refused under a statement; the leave's stater named and another key refused; sizes and stacks pinned; the
genesis of 63 (64) names. `sort_away_cli`: `position leave` told (the watch it rests on said, `B_K` written for thin
terms), `position unleave`; an Executor's job stating, applying and sending; a watch disputing a lie, sending an armed
out at once where K stands above its line at its reading, disarming otherwise; a member posting for a kind 16 dispute.

Run with `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test sort_away_engine` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test sort_away_cli`.

**Not known**: q on a node, and whether members answer a kind 16 dispute within `P_PRICE` (run W3); whether away
participants keep watches, and whether strangers hunt lies for half a bond; every byte and stack here, `KpfBiOut`'s
first; how many middles real books hold whose loops are away (S1's run); whether Executors lock a tenth of the notional
for a minute for a tip of about 0.1 KAS; the jump laws, which are the cover research's choices, not measurements (the
51-hour log has no move near 4.5 %).

## As built, S1 (10 December 2026)

Built on branch `par/sorts1` from `72f3047`: `KpfBiOut` on the 183 form, one leg each, no holding fee, as 12.2 lists it
with the departures below; the live library's 57th name; `position out`; the loop's job `sort`; the Indexer's reader.
This section holds over every section above it where they differ. Run on no node.

### What was built

- **`contracts/KpfBiOut.sil`** (3,027 bytes as built, 3,165 after review IR21; 11 arguments: `who, ageb, slotLen, terms, mp, lp, mq, lq, sk, sx, sy`).
  Two inputs of one id and no third, each its slot's state of one leg; one terms; bytes 93..120 and the legs' 84 bytes
  of head equal; each count 1 or 1,001. K is the key both share; X and Y apart; K long in one and short in the other.
  The rest (`tx.daa` 600 after each landing) and both position cooldowns (and, after review IR21-2, K's side time in
  each); `u <= n_Q`; the pieces of Q at
  `n_Q / 2^31 + 1`; R's leg within its bound, its entry in `(0, lim]`; every margin read nothing or more and each input
  holding its two; the pot rule ((i) and Y's margin at least its piece less `diff`, (ii) with K's piece rounded up); the
  asks against `max(…, M)` (after review IR21-1, each stayer's `M` at its own entry: X's at P's, Y's at Q's on the
  piece); K's signature always, X's where P lacks the mark, Y's where Q lacks it or a piece of a split
  is below 1 KAS; R at the first output of the id and Q' at the second where `u < n_Q`, no other; the copy goes on. Its
  page: `docs/spec/scripts/KpfBiOut.md`; its layout: `docs/spec/forms.md`, "The sort's out".
- **The model and the builder** (`crates/kpf-protocol/src/sort.rs`): `middle_of`, `piece`, `out_diff`, `out_floor`,
  `out_written` (what the script writes, its rules aside), `out` and `out_refusal` (its rules, in its order), `outs_of`
  (the pairs of a middle's key, equal units first, then the largest, disjoint, rested), `out_lock`, `k_below_line`
  (IR18-8), `bilateral_out` and `bilateral_out_as`: inputs P, Q, the copy, K's coins; outputs R, Q' (or the change), the
  copy, the change.
- **The library** (`bilateral_build.rs`, `bilateral_artifacts.rs`, `kpf-artifacts`): `KpfBiOut` the 19th of both margins
  in the position (`BILATERAL`, `OUT`), the 29th of the live library, 57 names. A library written before it (56) is read
  (`bilateral_lib_check`; `lib_has_out`); the list of a library written before 8 December 2026 holds none.
  `SORT_COPIES`: `library create` writes three more copies after the genesis, as it writes those of `EXIT_COPIES`;
  `library status` says where fewer than four stand.
- **The tool.** `position out --long FILE --short FILE --price KAS [--script FILE]`: P the smaller (of equal units
  `--long`'s); refused where K's line in either stands below its line at `--price` (IR18-8), where another key funds it
  (its change carries K's pay), where `--long` is K's short position, and with `--units` or `--withdraw-first`; Y's
  signature asked only where its key is given and a piece is below the least; told before it signs (R, Q', K's pay,
  the tickets and offers, the rest's wait, and that a signed out is an option on K's limit, IR18-3). The help names it.
- **The loop's job `sort`** (off unless named; a delegate is refused it): at the market's newest grid reading no older
  than the max delay, the pair `outs_of` takes first, where both of K's lines stand above their lines there, by
  `position out`, one out a round. With `--withdraw-first`, every position of a middle's that its key never stated on
  (its time even) is withdrawn to its floor first where that frees 0.1 KAS or more, all at one grid time, and no out is
  sent that round. After review IR21-3, each out sent is kept in the loop's state until it lands, and one that has not
  by its reading's time and max delay while P and Q stand is killed (its coin spent to K's own key): "IR21-3 and IR21-4,
  built", below.
- **The Indexer**: a spend by `KpfBiOut` rebuilds R and Q' from the two positions it spent (either the one re-paired
  whole), Y's margin read from what R holds.

### Departures from the paper, and why

1. **Y's time and birth are Q's** (12.2 said Y's time raised as (D) where its leg changed): build L retired (D), and
   BIRTH's rule 5 has R take Y's 9 bytes and time from Q. Y's ticket on Q then follows R where Y's letter in R (K's in P)
   is its letter in Q, the common case of fresh matches (the long is A), and Q' always.
2. **K's pay is not written by the script.** K signs the whole transaction (`SIGHASH_ALL`), so its coins go where it
   signs them to; the tool adds the pay to K's change, which also carries K's fee coin, so no output under 0.1 KAS is
   ever written and the crumbs stay K's (12.2 put a pay under 0.1 KAS into Y's margin, a gift). Y's margin in R is read
   from what R holds, held to at least its piece less `diff` and K's margin in P, so K's coins added to it are taken, as
   2.2 says; the tool adds none.
3. **No `f`.** The lock time the rest asks also holds both cooldowns: eleven arguments.
4. **Bytes, stack, fees.** 3,027 bytes (12.8: 3,900 by reading, 8,500 to plan; 3,165 after review IR21) and a deepest
   stack of 182 (195 to 230; 183 after IR21):
   one script, and the fallback `KpfBiOutPart` is not built. An out of equal sizes is 4,986 bytes, a split 5,073, about
   0.010 KAS at the relay floor (12.8: 10.6 kB and 0.027 KAS).
5. **The library.** 56 names before the out, not 60: one book a market retired five order scripts and the paper's count
   was older. So 57 names and 67 outputs; the least copy stays 6 KAS (5.96), not 7; the three copies put 18 KAS away.
6. **The split stayer's limit.** Under 0.2 KAS over its two positions (each piece's due below 0.1 where the whole's was
   above), 0.183 measured; 0.149 was the most the review's draws found (2.2, corrected in place).
7. **The tool.** No `--units` (the script re-pairs the smaller whole) and no `--withdraw-first` on the command (the
   loop's job has it; by hand, `position withdraw` of each position); the reading is `--price`, as `position withdraw`'s.
   The job's `--rounds` is the loop's; `--top-up-max` is not built (the tool proposes no top-up); S2's `--proposers` and
   `--tip-max` are not built (S2 is not S1).
8. **One out a round.** The job sends one out a round, on the copy `--scripts` names; 4.2's several outs of disjoint
   pairs in one round, each on its own copy, are not built (the four copies stand for outs of different middles).
9. **Tests moved.** The Indexer's test is in `indexer_cli.rs` (its node and chain harness); X's and Y's tickets are held
   by `exit::hu_183` on P, Q, R and Q' (the engine takes a ticket exactly where it says: `birth_w3.rs`), not by an
   execution; the model of 12.6 as a test (`sort_model`) is not built: its numbers are the paper's `node` model, and S1's
   run on testnet-10 is their measure (8, row 3).

### Bytes and stacks (m)

| | Bytes | Deepest stack (of 244; budget 230) | Compute mass | Transient | Storage | Fee at the floor |
|---|---|---|---|---|---|---|
| `KpfBiOut` | 3,027; 3,165 after review IR21 | 182; 183 after IR21 (`sort_engine.rs`, every letter of K, equal and split, marked and not) | | | | |
| an out of equal sizes (2.1's) | 4,986; 5,124 after IR21 | | 8,386; 8,524 | 19,944; 20,496 | 5,195 | 997,200 sompi; 1,024,800 |
| an out that splits Q (25 units) | 5,073; 5,211 after IR21 | | 8,943; 9,081 | 20,292; 20,844 | 6,918 | 1,014,600 sompi; 1,042,200 |
| the live library's genesis, one copy each | 6,008 | | | | 239,978 at 11 KAS; 439,957 at 6 KAS | |

Every mass of an out is under 100,000. The deepest stack of any script these tests ran is under 230.

### Pins, old to new (m)

| What | Before (`72f3047`) | After | Where |
|---|---|---|---|
| The 183 manifest | `b5038c4d` | `b491f3ab` | `either_engine` |
| The 249, default and 171 manifests | `86d10bdf` and as pinned | unchanged | `either_engine` |
| The live library: first 28; all | `5a99f5bd`; all 56 `9f829ed6` | first 28 unchanged; all 57 `a7f01376` | `either_engine` |
| Its genesis at 11 KAS a copy | `cd6179cd`: 66 outputs, 5,921 bytes, 236,342 grams | `9b50a311`: 67 outputs, 6,008 bytes, 239,978 grams | `either_engine` |
| Its registry of four anchors | `7864cd74` | `a249b446` | `either_engine` |
| The least copy, and the genesis at it | 6 KAS, 433,291 grams | 6 KAS, 439,957 grams | `either_engine`, `sort_engine` |
| A library written before (119) | as pinned | unchanged | `either_engine` |
| The library's count of names | 56 | 57 | `bilateral_fee`, `bilateral_legs`, `bilateral_offer`, `bilateral_step1`, `auditT39_either`, `sort_engine`; the tool's `library create` (`57 scripts`) in seven test files of `kpf-cli`; the Indexer's scripts folder, 65 to 66 |

`cargo run -p kpf-artifacts -- check` prints "pinned artifacts match a fresh compile": the bilateral manifest, its
`SHA256SUMS` and `KpfBiOut.json` are new; no other artifact moved.

### Tests

- `crates/kpf-protocol/tests/sort_engine.rs`, 10 tests: `out_example_of_2_1` (2.1 to the sompi, equal and with Q of 25:
  R, Q', K's pay 11.4, the coins 31.2 and 54.6 before and after; the asks as first written would refuse it),
  `out_each_rule_at_its_edge` ((i), (ii) of a split rounded up, the asks against the floor and against K's asks, the
  least on R and on Q', each a sompi short refused and exact passed; a piece below the least passed with Y's signature;
  equal sizes take no least; K's top-up taken, a sompi short refused), `out_refusals` (every refusal of 2.6 at the
  model and the engine: two legs, the fee flag, the periods, another market or limit, no key shared, X is Y, K long in
  both, `n_P > n_Q`, R's leg past its bound, its entry nothing or above the limit, a margin below nothing, an input
  short, the rest and a cooldown a DAA short, no signature of K or another key's, X's and Y's where the mark lacks, R not
  under the id, a third output under it), `out_writes_and_copies` (a byte off of each birth of R and Q' refused, BIRTH's
  rule 5; each time, the cooldown, the margins, the asks, the count, the key and Q''s units a unit off refused; R and Q'
  a sompi short; the asks' pieces sum to the whole), `out_diff_both_ways_and_k_pays` (every letter of K, both entries'
  orders; K's pay below nothing paid by its coin), `out_rest_and_cooldowns` (the lock time; R's cooldown; a stranger's
  merge of R refused a DAA before two max delays after it lands and taken at them; Q' keeps Q's count and mark),
  `out_tickets_follow` (X's, Y's and K's `h` on R and Q' as on P and Q; Y's ended where its letter changes),
  `out_four_copies` (`library copy` writes three more; two outs of two middles on two copies share no input; two on one
  copy spend one outpoint), `out_random_at_41_prices` (10,000 random pairs, 7,902 taken; at 41 prices X short by at most
  0.0995 KAS, Y by 0.183 over its two, K above its lines by 0.0995; 400 at the engine, 328 taken, exactly as the model)
  and `out_sizes_stacks_and_genesis` (the bytes and stack pinned; masses; the genesis of 57; a library of 56 read).
- `crates/kpf-protocol/tests/either_engine.rs`: the pins above; a library of 56 written before the out is read.
- `crates/kpf-cli/tests/sort_cli.rs`, 2 tests: `an_out_at_the_command_line` (told and written, the smaller long or short;
  refused five ways; the help) and `the_loop_sorts_its_own_keys` (the out at a round's reading; none before the rest; `--withdraw-first` states
  both withdrawals and no out; a delegate refused).
- `crates/kpf-cli/tests/indexer_cli.rs`, `the_indexer_rebuilds_an_out`: the chain of four placements, two matches and
  the out read by `registry sync`; R and Q' rebuilt to their scripts, P and Q spent.

Run as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test sort_engine` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test sort_cli`.

**Totals.** Every test binary of the default build run (`--no-fail-fast`, `--test-threads=2`): kpf-protocol 96 binaries,
882 tests, and its library's 10; kpf-cli 49 binaries, 205 tests, and its library's 79; all pass. The first full runs
failed 3 and 14 tests, each a count this build moves (the library's names, 56 to 57; the nineteenth size beside the
four twins'; a parameter of 183 bytes of a new script, `mp` and `mq`; `library create`'s transactions, 5 to 6): each was
moved and its binary run again. The binaries that ask the feature `legacy` (40 of kpf-protocol, 15 of kpf-cli) are not
built without it. Against `72f3047` the build adds `sort_engine`'s 10 tests, `sort_cli`'s 2 and `indexer_cli`'s one.

### Decisions for the founder (each with a recommendation, taken)

Section 10's questions have no recorded answer; the build takes each recommendation, as the founder said to.

1. **Q1, the pot rule exact but for the least payment, a middle withdrawing first** (taken): the script holds (i) and
   (ii); the tool proposes no top-up; the job's `--withdraw-first` withdraws first.
2. **Q2, the middle alone signs on 183, at sending; stayers not where marked** (taken): `sk` always, `sx`/`sy` only
   where the mark lacks; the tool and the loop sign only to send.
3. **Q3, the mark as the stayers' leave, a split only above the least** (taken).
4. **Q6, an out ends no ticket it can keep** (taken, and more than asked: with BIRTH, X's and Y's tickets follow R
   where their letters are kept; nothing is paid for a renewal where the out re-pairs whole. Not so for a split,
   review IR21-4: Y's one ticket fits both R and Q' and covers one, so Y's loop places one more on the other, 0.0834
   KAS and 1 KAS of ticket coins; built, "IR21-3 and IR21-4, built" below).
5. **Q7, a minute's rest and the merge's cooldown on R and Q'** (taken).
6. **Q10, the piece's least of 1 KAS unless the split stayer signs** (taken).
7. **Q11, the asks against the floor at R's entry** (taken; after review IR21-1, each stayer's floor at its own entry).
8. **Q12, S1 as 12.2 lists it, then run on testnet-10 with P1 before run W3** (taken: built; the run is the next row).
9. **Q4, Q5, Q8 and Q9** (taken by keeping S1 to them: the 183 form alone, the middle never behind a reserve, no fee
   leg, and no out without the middle's loop).
10. **Q13 to Q19, S2's optimistic out** (taken: not built; after S1's run, run W3 and S3).
11. **New, K's crumbs** (recommended and taken): K's pay goes into K's change, not into Y's margin (departure 2); the
    founder may ask for the paper's way back, which the script allows (Y's margin is what R holds).
12. **New, one out a round in the job** (recommended and taken): simplest safe reading of 4.2's "each on a copy no
    other out of K's own is using"; several a round is a tool change, no script's.

### Review IR21, taken in (10 December 2026)

Review IR21 (`docs/audit/REVIEW-IR21-sort-out.md`) attacked the out as built, as K, as a sender holding a signed out
and as X or Y, at the engine. It found one medium and three low gaps, and two notes; the rest holds (its "Checked, no
finding"). This section holds over the ones above it where they differ.

1. **IR21-1 (medium), made: each stayer's floor at its own entry.** The asks compared both stayers' new burdens with
   the floor at R's entry, P's. That is X's own entry, but not Y's, and K chooses it (a match of two keys of its own, or
   a lie of its own on P nobody disputed, up to the limit). X's ask is carried into R and there holds Y's withdrawals
   and is the least of Y's bond: K long 10 at 100 KAS a unit against X asking 55 KAS, short 10 at 10 against Y, was
   taken; Y, due 10 KAS before and after, could take out 4.5 KAS before and nothing after, and its bond to state rose
   from 1.12 to 11 KAS (m). Now X's ask is at most K's ask of Y on the piece or Y's floor at Q's entry on the piece,
   `ceil(quoteAt(u, e_Q) (mmr + g) / BPS)`, and Y's ask on the piece at most K's ask of X or X's floor at P's entry, as
   before (`KpfBiOut.sil` 277, 305-311; `sort::out_floor_y`). An out whose P entered more than about a tenth above Q's,
   with asks at the maintenance, is refused, as one with Q above P already was; within 1 % nothing changes (7,902 of
   10,000 in `out_random_at_41_prices`, as before).
2. **IR21-2 (low), made: the out waits the middle's side times.** The lock time is at or after K's side time in P and in
   Q (`KpfBiOut.sil` 212-213; `sort::out_k_time`, in `out_lock`), as a hand-over waits the side's (T29-2). As built,
   K handed its letter to a key of its own through an out at the rest, and that key stated at once. After
   `--withdraw-first` a middle's outs wait `t0 + 2,601` (its own statement's time), about two minutes more.
3. **IR21-3 (low), not made in the review: the job `sort` kept no record of an out it sent and killed none.** 12.4's
   spending of the coin of an out not landed within a round (IR12-7's way) was not built: an out a mempool holds and
   does not mine stays valid until P, Q, the copy or K's coin moves. Recommended before S1's run on testnet-10; built
   after the review ("IR21-3 and IR21-4, built", below).
4. **IR21-4 (low), not made in the review: after a split Y's one ticket fits R and Q'.** The job `exits` counted a
   position covered by any ticket that fits it and executed on the first, so the twin ran without a stop until Y's loop
   read the ticket spent. Recommended: a ticket covers one position, the twin gets its own (0.0834 KAS and 1 KAS of
   coins), and an execution tries the next position that holds the ticket. Built after the review (below).
5. **Notes.** At `k` above 1 a piece can be the whole (Q' of one unit and no margin): the least refuses it unless Y
   signs, and signed it is an output of no coin, which no block takes. Anyone holds a pair unsorted by an addition of
   0.2 KAS a minute to P or Q.

**Bytes, stacks, pins** (m). `KpfBiOut` 3,027 to 3,165 bytes, its deepest stack 182 to 183 of 244; an out of equal
sizes 5,124 bytes (compute mass 8,524, transient 20,496, storage 5,195; 1,024,800 sompi), a split 5,211 (9,081,
20,844, 6,918; 1,042,200 sompi). The 183 manifest `b491f3ab` to `e25ed848`; the live library's 57 `a7f01376` to
`cd4086c3`; its genesis `9b50a311` to `b72a49fe` (67 outputs, 6,008 bytes, 239,978 grams, unchanged); its registry
`a249b446` to `4841edc3`. `cargo run -p kpf-artifacts -- check` prints "pinned artifacts match a fresh compile".

**Tests** (`sort_engine.rs`, 14 now): `ir21_1_y_held_to_its_floor_at_its_own_entry` and
`ir21_2_the_out_waits_the_middles_side_times` (each failed before the fix, at the model and the engine, and passes
after); `ir21_what_holds` (P named twice, Q's third place another, the slot's length off by one, the copy a sompi short
of its fee, Q under another id, Q' before R, the pieces at `k` above 1); `ir21_random_far_and_extreme` (4,000 pairs far
wider than the paper's model, 598 taken, 24,518 checks at 41 prices: X short by at most 0.0944 KAS, Y by 0.0613, K above
its lines by 0.0944; the engine took what the model took, 19 of 64). `out_each_rule_at_its_edge` holds X's ask at Y's
floor at its own entry (5.511 KAS on 2.1's example). Run with
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test sort_engine`. Every test binary of the default build: kpf-protocol
896 tests (four added), kpf-cli 284, all pass.

**Decisions for the founder** (each with a recommendation, taken). (1) Each stayer's floor at its own entry: taken.
(2) The out waits the middle's side times: taken. (3) The job's kill of a stalled out: recommended before S1's run;
not built in the review, built after it (below). (4) One ticket a position after a split: recommended in the job
`exits`; not built in the review, built after it (below).

### IR21-3 and IR21-4, built (10 December 2026)

Built on `par/sorts1` after the review line (its comment-only commit over the scripts and live run 38) was merged in;
`KpfBiOut.sil`'s comments brought to `contracts/COMMENTS.md`'s rules in a commit of their own (no compiled byte moved).
Pins moved (`either_engine`): the 183 manifest `e25ed848` to `7783940a` at the merge (the review line's ten sources'
sums beside `KpfBiOut`'s; `00357751` on the review line alone), and to `ad1ef3af` with `KpfBiOut`'s comments; nothing
else, the library's pins reading compiled bytes alone. `cargo run -p kpf-artifacts -- check` prints "pinned artifacts
match a fresh compile". IR21-3 and IR21-4 are of the tool alone. This section holds over the ones above it where they
differ.

**IR21-3: the loop kills an out that did not land** (`bwatch.rs`, `fn sort` and `fn outs_kept`; `sort_cmds.rs`,
`OutSent`). `position out --no-wait` (the job's), once the node took it, hands the loop the out, P's and Q's addresses
and outputs, the coin of K's its kill spends and the rate it paid. The job keeps it in the loop's state (`outs`) to a
deadline, its reading's grid time and the max delay, and looks at it each later round with one call to the node:

- R stands: landed. P or Q stands no more: another transaction took it first, and it never lands. Either way, done
  with.
- K's coin spent while P and Q stand: dead (its kill landed, or another send of K's took the coin). Its files go from
  the out-dir to `dry-run/`, and the pair is sorted again in that round.
- Within its deadline: left to land.
- Past it, P, Q and the coin standing: killed, the coin spent to K's own key alone at a rate a sompi a gram above the
  out's, as the replacement of the out where the node holds it waiting; kept until the kill lands.

While one is kept the job sends no other out and no withdrawal. An out of 2.1's example split at 25 units is 5,211
bytes and 0.010422 KAS; its kill 266 bytes, compute mass 1,626, 0.00164 KAS (m). Departures from 12.4: the kill waits
the reading's time and max delay (ten seconds at the reference terms), not "a round", since a loop that listens rounds
again within a second and a kill then races an out about to land; and the out is built again only once the kill has
landed, not at once on another coin, which would be a second option on K's limit while the first may land. An out
signed by hand (`position out` without `--no-wait`, or a dry run's file) is not kept: its line says that any send
from K's key that spends its coin kills it, as before.

**IR21-4: one ticket a position** (`bwatch.rs`, `fn exits` and `fn covers`). Each ticket covers one position: in the
folder's order, the first that holds it, is not closing this round and is not covered for that side and key by a
ticket before it. A ticket is executed on the position it covers, or on the next that holds it where that one is
closing. After the round's executions and closes the cover is counted again, and a side of the loop's keys that no
ticket covers gets one at the folder's levels ("of its own: the side's ticket that fits it covers its twin"). So Y's
loop places a ticket on Q' in its first round after a split (0.0834 KAS and 1 KAS of ticket coins), and a reading past
the stop executes both twins in one round, each through its own ticket. `position out` says it where Y's ticket
follows both.

**Tests** (`crates/kpf-cli/tests/sort_cli.rs`, 4 now): `ir21_3_the_loop_kills_an_out_that_did_not_land` (five rounds
of the loop against a node of a script, in the process: kept, left within its time, killed past it as a replacement,
dead once the kill landed and its four files moved, the pair sorted again on another coin, nothing kept once that out
landed) and `ir21_4_one_ticket_a_position_after_a_split` (the ticket fits both twins; a quiet round places Q''s own; a
reading past the line executes both twins in one round; with the one ticket executed on R, Q' is given its own in that
round). The second failed before the change in `exits` (no ticket placed), and with the cover counted but the
execution as before (one twin executed). Run with `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test sort_cli`.
Every test binary of the default build (`--no-fail-fast`, `--test-threads=2`): kpf-protocol 96 binaries and its
library, 896 tests, as after the review; kpf-cli 49 binaries, its library and its binary, 286 tests (284 before, the two
above added); all pass. `cargo run -p kpf-artifacts -- check` prints "pinned artifacts match a fresh compile".

**Decisions for the founder** (each with a recommendation, taken).

1. **The kill's time: the reading's time and max delay** (taken), not the next round: see the departures above.
2. **Nothing else while an out is kept** (taken): no other out and no withdrawal by the job, and the pair built again
   only once the kill landed. Cost: a stalled out holds the middle's sort for its max delay and a kill's landing, about
   twelve seconds at the reference terms.
3. **A dead out's files to `dry-run/`** (taken): an R or Q' that never stood is never taken for a position.
4. **A ticket whose own close took one twin covers the other** (taken): the side's own close (not through the ticket)
   leaves the ticket standing; it covers the twin, and no second is placed.
5. **A second ticket of a side is left standing** (taken): one that covers nothing is not spent, since the loop cannot
   tell a stop the user meant from a spare; its coins come back when its position ends.

## As built, the merge by default (10 December 2026)

Built on `par/mergedef` from `1926360` (the tool alone: `crates/kpf-cli`; no script, no manifest and no protocol crate
changed). It answers section 11's "Whether stayers' loops run the built merge job": **the participant's own loop does,
by default.** This section holds over every section above it where they differ.

**What is on.** `executor run --dir DIR --keys ...` with no `--jobs` runs `keep`, `watch`, `take`, `exits`, `settle`,
`merge` and `net`; a delegate's (`--watch-for`) stays `keep`, `watch`, `exits`. An explicit `--jobs` list is the whole
list, so one that names neither `merge` nor `net` turns them off: nothing new was added for that. A delegate asks them
by name (`--jobs keep,watch,exits,merge`).

**Why not the delegate.** A merge or a net ends the exit ticket of every position it takes (`DESIGN-EXIT-ONE.md` 2.9,
review IR12-6), and only the participant's own key places a ticket again: the participant's loop does it in its next
round (`exits`: 0.0834 KAS and 1 KAS of ticket coins a position). A delegate that merged would end tickets nobody renews
where the participant's loop is off. By nobody's signature alone it also cannot take what the sort leaves, a position a
side stated on, which the stayer's key alone merges (4.2, 1).

### What a merge needs signed, form by form (as `merge_refusal` and `merges_of` have it)

| Form | Signature | In the loop |
|---|---|---|
| 183, no mark (legs of one market) | nobody's where every side's time is even and each position either carries no position cooldown or landed two max delays before the input the transaction shows; else the key's side alone where the other side stated (the key's own time even); else both | by nobody, else the key's alone; one market |
| 183, with the mark (an order's default) | the same; the script lets the legs be of any markets | **one market alone** (below); any markets since a ticket a market |
| 183, a leg with a holding fee (the count's flag) | `KpfBiMerge` refuses it; `KpfBiMergeHoldingFee` asks both keys | passed by; by hand with `--both` |
| 249 (a side behind a reserve) | `KpfBiMergeBehind`, who signs as the 183's | none: the loop's job reads positions of both margins in the position (`watch_dir`); by hand, `position merge` |
| a delegate | by nobody alone | only where named |

### Where it holds back (each a test)

- **One market (review IR22-1).** The 183 loop liquidates and steps a position at one price, so a position of several
  markets is one it never liquidates ("by hand"); marked orders let anyone merge two markets by nobody's signature. The
  loop's job merges two positions only where every leg of both is of one market, whether it is on by default or named.
  Across markets: `position merge` by hand, as it was. Until the 183 loop liquidates one price a market, which is
  IR22-1's correction and not this build. *Since the corrections of review IR22 (below) the loop liquidates a position
  of several markets; the restriction stays for the exit's ticket, which stands on leg 1 alone.* *Lifted since the loop
  keeps a ticket a market (`DESIGN-LAYOUT-W3.md`, "As built, a ticket a market"): the job merges positions of any
  markets, by default and where named, and makes none that would end a ticket of its keys it would not place again,
  nor one across markets where a stop or a take on either input keeps nothing (merged, it would close the other
  market's legs too).*
- **The round's last duty, and only in a quiet one (review IR22-2, as far as it goes; replaced by its full correction,
  below).** The jobs `liquidate`, `sort`,
  `offers`, `exits` and `close-both` run as commands, each funding from the funder's four largest coins as listed at a
  node that lists a coin until its spender is in a block, and the loop records none of their spends; two in one round
  collide. The merge or net does not add to it: it comes after every other duty, sends only in a round in which nothing
  else was sent (the node's `submitTransaction` and `submitTransactionReplacement` counted around the round), and not
  while a send of the loop's own waits at the node (`rt.sent`), while an out of the sort is kept (`state.outs`: its coin
  and its two positions are the node's until it lands or is killed, IR21-3), or while its own last merge or net has
  not been seen landed (`MERGE_WAIT`, 100 DAA; the library holds one copy of each of `KpfBiMerge` and `KpfBiNet`, so one
  at a time, 12.7). It funds itself from **one coin** (written to `DIR/merge-coin.json`, a file the loop reads as no object) that no send of the loop's own spends, the smallest that landed
  late enough and holds 1 KAS (`coin_for`), where the commands spend four: the loop's own disputes and answers take
  the largest coin, and a merge that took it would have them refused in the next round. Where no coin of the funder
  landed at or after the time the transaction shows (a position that carries a position cooldown asks one two max
  delays after it landed; a position fresh from its match shows itself), it waits and says so once, and the funder's
  next send of any kind writes one. What the node refuses because another send took a coin, a position or a copy is
  no alarm: the duty is tried again soon. **Not fixed here:** a command job's send of an earlier round still in the
  mempool is not known to the merge (it takes the node's refusal); the other command jobs still collide among
  themselves. IR22-2's full correction (every job on its own coin, chained on the change, recorded) is a later build.
- **A note that offers a side.** A merge or a net writes another position and the note is of none. A position whose side
  a note of the loop's keys offers (an exit's ticket is no offer) is left as it is, in the one pass `--jobs merge,net`
  too.
- **`--bond-max`.** A merged position's bond is the two positions' summed, and the loop disputes no price point above a
  said `--bond-max`: a merge that would lift a bond above it is not made. Where it is not said the loop's own bound
  follows the largest bond it counts, and the funder holds the bonds of every position at once (the loop alarms where it
  holds less).
- **No call to the node for the folder.** The pass works on the positions the loop has read; before this the pass read
  every file of the folder through the node each round. The pass is quiet where it finds nothing.

### The net

`net` is on, in a form that moves no fee and leaves no surplus. Where `net` is not named, the loop nets a position of
two or more legs by nobody's signature or the key's alone only where it **combines two legs of one direction** (a merge
leaves them: one leg a market, so that the 183 out, which takes one leg, is not stopped by a merge, and the six legs a
position holds are not reached) or **sets off two legs that are all the position has** (the position ends and both are
paid at once, which is the margin freed). It leaves two things to the participant's word, `--jobs ...,net`:

- a **set-off that leaves the position smaller**. Its surplus is a margin only the participant's own withdrawal takes
  out, and until it is out a false close stakes as little as the least bond against the whole pot (review T32-5);
  `DESIGN-STEP3-OFFERED.md` says the loop withdraws it "as built", and it does not: the loop accepts `--withdraw-surplus`
  and passes it on to nothing (the one pass `--jobs merge,net` takes it). A withdrawal is a statement that makes the
  participant's time odd, after which its key alone never merges or nets that position again (T32-8), so the loop does
  not send one for the job. Named, the net sets off and the loop says the surplus as an alarm;
- a **position with a holding fee**: its net settles what the earlier leg's units owe up to the later clock, at once,
  between the two margins, rounded against the payer unless the payee signs. Combining two legs of one direction moves
  rounding dust (at most about one sompi a whole unit combined, against the long side) and nothing else.

A delegate's net, named, is the same-way net by nobody's signature alone (unchanged).

### Checked, no change

- **Anyone may merge or net the participant's positions by nobody's signature** where the times are even; the loop doing
  it first adds no exposure the protocol did not allow. A merge pools the two positions' margins into one pot (a hedge
  is one position with what it hedges, T32-9), writes a position cooldown of two max delays, and ends both tickets; the
  loop's `exits` renews them in its next round (the three-in-a-row bound of IR14-1 counts a side that has no ticket in
  three rounds running, and a ticket that stands in a round resets it).
- **A liquidation due** is not held back by a merge beyond the cooldown it writes (two max delays, 20 s at the reference
  terms); `liquidate` is not on by default.

### Tests

`crates/kpf-cli/tests/merge_default_cli.rs`, 7 tests: `a_default_loop_merges_two_positions_of_one_counterparty` (the
banner, a merge by nobody, the next round's combine, a set-off that leaves the position smaller left alone, and named,
done with the alarm; two legs that are all the position has set off, the position ends),
`a_delegate_and_an_explicit_list_do_not_merge_by_default`, `a_position_a_note_offers_is_not_merged`,
`a_merge_does_not_lift_a_bond_above_bond_max`, `the_loop_merges_one_market_alone` (marked positions of two markets left
by the default and the named job, merged by hand, two of the second market merged),
`the_merge_funds_itself_from_one_late_coin` (a coin a DAA short waits and says so; the smallest coin that landed in time
funds it alone; a coin older than two fresh positions still funds them) and `the_merge_yields_to_every_other_send` (a
node of a script: the round where the sort sends its out sends nothing else; the round with the out kept sends nothing;
once it landed the merge goes on one coin and the next round of the same loop, the positions still listed, sends no
second; with the yield taken out the test fails). Run as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test
merge_default_cli`.

**Totals.** Every test binary of the default build (`--no-fail-fast`, `--test-threads=2`): kpf-cli 52 binaries (its library, its binary and 50 test files), 294 tests, all pass; the seven above are new. kpf-protocol is untouched and was not run again. No existing test assumed the old default.

### Decisions for the founder (each with a recommendation, taken)

*(Items 4 and 5 are revised by "As built, the corrections of review IR22", after this section.)*

1. **`merge` and `net` on by default in the participant's own loop** (taken; recommended). Fewer positions, one ticket
   and one statement a counterparty; the sort's stayers' loops run it.
2. **Not in a delegate's default** (taken; recommended): it would end tickets nobody renews.
3. **Where `net` is not named, only a net that moves no fee and leaves no surplus** (taken; recommended). A set-off that
   leaves the position smaller, and a net of a position with a holding fee, are named by `--jobs`. The other way, every
   net by default, leaves T32-5's surplus in the pot with no withdrawal from the loop.
4. **One market alone in the loop's merge until the 183 loop liquidates one price a market** (taken; IR22-1's word).
5. **The merge is the last duty, only in a quiet round, one at a time, on one coin** (taken; the part of IR22-2 this job
   needs). Cost: in a market where something is sent every round the merge waits for a quiet one.
6. **A position whose side a note offers is left as it is; no merge above a said `--bond-max`** (taken; recommended).
7. **The correction of `DESIGN-STEP3-OFFERED.md`'s "the loop withdraws the surplus (as built)"** (taken): it does not.
   Whether the loop should (a statement that ends its own key's merging of that position, T32-8) is the founder's.

## As built, the corrections of review IR22 (10 December 2026)

Review IR22 (`docs/audit/REVIEW-IR22-cross-feature.md`, each finding's "As built") took the loop's jobs together. What
it changed of this page's jobs:

- **Every job of a round on a coin of its own (IR22-2).** The jobs that run as commands (`liquidate`, `sort` and its
  `--withdraw-first`, `offers`, `exits`, `close-both`, the merge and the net) fund themselves from the round's record
  (`ocmds::Ledger`): one coin each, the largest no send of the loop's own spends, chained on the change of the send
  before where that is the largest, and none of the copies or objects those sends spend (`tcmds::found`). What each
  sends is recorded with the loop's own sends (`bwatch::took`), followed until it lands or leaves the node
  (`reconcile`), so that no two sends of the loop collide in a round or across rounds. `--withdraw-first` sends every
  withdrawal of its round, all at one grid time (it stopped at its second).
- **The merge beside the other sends.** The merge or net is still the round's last duty and one transaction, but no
  longer waits for a quiet round: it funds itself from the round's coins (the smallest that landed late enough, given
  to the command by the record: `DIR/merge-coin.json` is no more), takes no position a send of the loop's own spends
  while it waits nor one an out of the sort holds, and waits for its own last merge or net to be seen landed
  (`MERGE_WAIT`), now kept in `watch-state.json` (`merged`), so a loop started again sends no second.
- **One market still (IR22-1).** The 183 loop now liquidates and steps a position of several markets at a price a
  market of one grid time, each row moved against the stater by its own leg (IR22-5). The merge job keeps to one market
  all the same: the loop keeps a side's exit ticket on leg 1, at that leg's market's levels (`DESIGN-LAYOUT-W3.md` 4.1),
  and a merge across markets would leave the other market's leg with no stop. The merge job may go across markets once
  the loop keeps a ticket a market. *Lifted since* (`DESIGN-LAYOUT-W3.md`, "As built, a ticket a market"): the job
  `exits` keeps one ticket a market, and the merge job merges positions of any markets; it makes no merge, of any
  markets, that would end a ticket of the loop's keys the loop would not place again, nor one across markets where a
  stop or a take on either input keeps nothing.

Tests: `merge_default_cli`'s `the_merge_goes_beside_every_other_send_on_a_coin_of_its_own` (in place of
`the_merge_yields_to_every_other_send`: the out and the merge in one round, the merge on the out's change; the loop
started again within the out's time sends nothing) and `the_merge_funds_itself_from_one_late_coin` (the coin said, not
written to a file); `auditIR22_cli`'s `ir22_2_every_job_of_a_round_goes_on_its_own_coin` and
`ir22_2_withdraw_first_states_every_withdrawal_at_one_time`, against a node of a script that refuses a double spend.
Run as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR22_cli`.

## As built, the review line joined to main (13 December 2026)

This line (S1 and the corrections after it, to review IR26) was merged into main after main's T3, O1 and O2. The out
stays the nineteenth of both margins in the position, the 29th name; the library is of **79 names** (62 on this line,
78 on main before), 89 outputs at the genesis, 8 KAS a copy (7.91); `library create` writes seven `library copy`
transactions, three more copies of `KpfBiOut` among them. The loop's jobs are `keep,watch,liquidate,merge,net,offers,
take,exits,settle,close-both,days,sort` (main's `days` beside this line's `sort`), and `--withdraw-surplus` beside
`--withdraw-first`. A token position is watched by the loop's token duties since main's T1 loop: the alarm "a token
object, which the loop does not watch" is not said; the merge, the net and the out take no token position, as before.
The corrections of reviews IR24 to IR26 carried to main's newer code are in `docs/DESIGN-TOKEN-LIVE.md`, "As built, the
review line joined", and `docs/DESIGN-OPTIONS.md`, "As built, the review line joined".
