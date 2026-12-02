# The bilateral position, the rest: several legs on one margin, a side offered, the book, a step handed on, going out of the middle, the watch (on paper)

> The review sections of this document are records: their names are of their day. See `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Status: matter D of `DESIGN-OPEN.md`, everything of the bilateral position that steps 1 and 2 left. On paper;
read by no reviewer; nothing built, nothing run. It follows `DESIGN-BILATERAL.md` 13 as decided (an order asks
the maintenance unless it says more; a side carries a counter margin and a price; a liquidation that ends the line stays
beside one that hands the side on; no cover; the committee's limit said as it is). A choice the documents
leave open is marked **CHOSEN HERE** with its reason. "Step 1" and "step 2" are `DESIGN-BILATERAL-STEP1.md`
and `-STEP2.md`; in each, the later sections hold over the earlier.

## 0. What this rests on, and the answer first

**The founder's question** ("one to one, each with several legs: can the margin behind be one?"). Yes: every
position between the same two keys, of one terms, is made one position by anybody, with nobody's signature and
no price: the legs side by side, each at its own entry, the margins and the counter margins summed, legs of one
market set off or merged (sections 1.3, 1.4). Every statement then counts the whole: one maintenance, one
floor, one bond, one liquidation. What it is not: legs with DIFFERENT counterparties stay different margins, and a
leg closes in a position of several legs only at a stated price or by both signatures (1.6, 4.3).

**Rules of the reviews this paper relies on and does not weaken.**

| Rule | Where | Used here in |
|---|---|---|
| The form is the length; no script trusts that a match wrote what it reads (S2); a registry of anchors of tag 28 (S3) | step 1, 1.2 and 10; step 2, 1.1 | every new script: 183 by type, every range asked again |
| `keep`: no side is held to more counter margin than its order accepts (S4) | step 1, 10 | 3.3 (`KpfTFill2`) |
| An addition is 0.2 KAS or more and moves the position cooldown alone (S5; T29-2) | step 1, 10; step 2, 13 | 1.3, 2 |
| No liquidation over a statement; a withdrawal below the least payment refused (U1) | step 2, 10 | 4.1: nothing here states over a statement |
| A side cooldown is written when it states and kept whatever becomes of the statement (U2, i) | step 2, 10 | 1.3 (the later of two cooldowns), 4.1, 4.2 |
| A liquidation is stated by the OTHER side's key alone (U2, iii) | step 2, 10 | 4.1, 4.2: no third key states; a delegate states in its side's name and on its side's cooldown |
| Kinds 3 and 4 that END a position take a first flag of 1; entries sum to no more than is held (U3) | step 2, 10 | 1.6: a leg that closes while others stay is held when stated, as T29-6 holds a withdrawal |
| A due below 0.1 KAS is added to the other side's (U4) | step 2, 10, 11 | 1.4, 1.5 |
| The bond is twice the greater of the lesser margin and the lesser counter margin (T29-1, T29-7) | step 2, 13, 14 | 1.3: on the sums |
| A hand-over waits the side's own cooldown and writes it (T29-2) | step 2, 13 | 2, 4.1: every change of a key |
| A withdrawal's outputs are held when stated (T29-6) | step 2, 13 | 1.6, 4.2 |
| A position that holds less than its pot is ended by nothing and handed to nobody | step 2, 2.7 | every script that reads two positions |
| What only ADDS to a pot needs no signature; what SPLITS one needs a price or its users' signatures (F15, F16) | `DESIGN-COMMITTEE.md` 8a, lines 954-957 | 1.3, 1.6, 4.3 |

**What is assumed of the papers written beside this one** (none existed when this was written).
- `DESIGN-STATEMENT-HARDENING.md` (matter A) is of statements on RESERVE-BACKED positions. Nothing here needs it.
  If it holds a statement's outputs when stated, 4.2's rule for a delegate's liquidation is the same idea.
- `DESIGN-COMMITTEE-LIMITS.md` (C): every statement below is under the committee's limit as step 2, 8 says
  it (a quorum that lies takes; a silence ends disputed statements). Nothing here bounds it or needs more.
- `DESIGN-SHARD-SERVICES.md` (E): assumed to say whether a reserve watches and disputes for a bilateral position and at what
  price (section 5 says what the form gives it), and whether a reserve turns a bilateral order into a reserve-backed
  position (3.2 leaves that to it).

## 1. Several legs between the same two, one margin a side

### 1.1 What is there already

The layout has a count of legs (at 157: `docs/spec/forms.md`), the fixed part is the terms and the root of a
chain of legs, and the model takes one to sixty-four (`bilateral.rs` `Bilateral::check`, line 430). A statement's trace
is n rows, each row the sums over the legs up to it (`thin.rs` `row_after`, line 1256); `KpfStmtAnswerRow` answers
row i of any trace of kinds 2 to 4 (lines 195-196) and `KpfBiAnswerPrice` the price of row i against the
committee and market of leg i (lines 186-200, 225). Two lines hold the count to 1: `KpfBiAnswerWithdraw` 215 and
`KpfBiAnswerClose` 215-216. `KpfOrderMatch` writes one leg, A long (line 265). So a position of several legs is
already a state every statement script can hash; what is missing is how one comes to be, and three branches.

The frozen thin position family did all of this once and was reviewed for it (`DESIGN-COMMITTEE.md` 8a): two
positions of the same two made one by anybody (`KpfTMerge`, lines 851-869), a position turned round and folded
into another (`KpfTTurn`, `KpfTFold`, lines 930-931), two markets joined (`KpfTJoin`, 899-906). Its findings
are the list to design against: F11 (a false position merged is paid from the other's real margin), F13 (a
loss carried into another position's margin), F15 (a position nothing could leave), F16 (a leg that closes
takes its own out of the netting), F18 (what moved between margins escaped through a replacement).

### 1.2 (a) A leg added, or anything else, by both signatures

| | Option | Costs | Gives |
|---|---|---|---|
| 1 | `KpfTLegAdd2` (step 2, 4): both sign, one futures leg appended | 1,100 bytes; one more script for every other thing two agree (a leg taken off, counter margins agreed again) | a leg added |
| 2 | **the position written again as both sign** (`KpfTAgree2`): any legs, margins, counter margins, of the same two keys | 1,500 bytes; the script holds the FORM of what is written, nothing of its worth | a leg added or taken off at a price the two agree, counter margins lowered after a set-off, coins taken out by agreement |
| 3 | nothing: two orders, a match, a merge (1.3) | none | only where the two orders match each other and no third |

**CHOSEN HERE: 2, because** both signatures protect both sides at any price, so the script only has to keep
the registry free of states no other script could have written; one script then serves every agreement that
would else be a script each, and it is the way out of every "the two must agree" below (1.4, 1.6, 4.3).

**`KpfTAgree2.agree(who, ageb, slotLen, terms, legs, moving, next, legs2, sa, sb)`**: A and B sign the whole.
One input and one output under the id; the output is a bilateral position whose moving part is `next`.
Refuses, and why:
- either signature missing, of another key or not of the whole (`KpfBiCloseBoth`); a state not the slot's; a
  position under a statement (by its state: step 2, 1.2: its bonds may be a third key's).
- `next` with another key in either place (a key changes by section 2's rule and time: T29-2; N11), another
  max delay, dispute period or bond rate (93..120), or any of the three cooldowns lower than it was (U2, i: a
  cooldown is no shorter for an agreement; T29-2).
- `legs2` not one to six legs of 111 bytes, a count that is not their number, a leg beyond its bound
  (`leg_size_ok`: F56), a way not 1 or 2 (no option: 1.6), an entry not above zero or above its limit.
- margins below zero or above `MARGIN_MAX`; the output holding less than the two margins (step 2, 2.7).
- a counter margin below the maintenance of the legs' worth at their entries, or a margin below the counter margin asked
  of it (`KpfOrderMatch` 226-229: what a match holds a position to at its birth; T29-7's bond rests on it).
- the prices not written as 1.5 says them (the match's formula where one leg is left, none where several).
Tests: `agree_adds_a_leg` (a second market's leg, coins added by either, the count 2); `agree_refused` (one
signature, a third key in a place, a time lowered, seven legs, a counter margin a sompi under the maintenance, a
margin a sompi under its counter margin, the output a sompi short); `agree_under_statement` (refused);
`agree_random` (500 random agreements: model and script take the same).

### 1.3 (b) Two positions of the same two keys made one by nobody's signature

**What the one position is.** Of X1 and X2, both between keys K and L, with the same terms (90 bytes) and the
same max delay, dispute period and bond rate. Where the keys stand the other way round in X2, X2 is read
turned (its sides swapped, each leg's way turned: `KpfTTurn`).

| Of the one position | Is | Why |
|---|---|---|
| keys | X1's | |
| legs | X1's, then X2's, each with its own size, way and entry | no price is needed while every entry stays (`KpfTJoin`: "each party is owed, before the caps, what the two accounts owed it, to the sompi") |
| each margin | the sum | only adds to a pot |
| each counter margin | the sum | the floor of a withdrawal (below) |
| the position cooldown | the later of the two, and of each position's landing and a max delay | it is done at will: N1, F104; `KpfBiDeposit` 99-104 |
| each side's cooldown | the later of the two | the earlier would let a side state twice in two lives (U2, i) |
| max delay, dispute period, bond rate | equal, or refused | N8 |
| the prices promised | none while it has several legs (1.5) | a price is one leg's notion (step 2, 4) |
| the count | the sum, six at the most | 1.5 |

**It asks no price.** Nothing is struck again and no coin moves between the two margins.

**What a side gains by it, and by refusing it.** Write a side's raw worth in a position as its margin and
its gain, and the pot as `p`. Apart it is due `clamp(x1, 0, p1) + clamp(x2, 0, p2)`, together `clamp(x1 +
x2, 0, p1 + p2)`.

| The case | Apart | Together | Who wants the merge |
|---|---|---|---|
| nobody past its margin in either | the same | the same | nobody loses |
| K past its margin in X1 (L unpaid there), K winning in X2 | K keeps its gain of X2 and leaves X1 unpaid | K's gain of X2 pays what it owes of X1 | L. K loses the choice of leaving one position unpaid (F13) |
| K below its maintenance in X1, well above in X2 | L liquidates K in X1 for the fee | K stands above on the whole: no liquidation | K. L loses a fee and faces a larger pot |
| a statement stands on X2 | X2 is another object: not merged until it ends | | whoever states first on a fresh position holds it apart for one statement's life (U2's bound), no longer |
| K withdrew its gain in X1 down to the counter margin L asked | K's floors: the larger of maintenance and counter margin, each position | the larger of the maintenance of the whole and the summed counter margins: the same or a little less | K may take a little more; L is still left the summed counter margins it asked |
| K has just stated on X1 (its side cooldown two lives on) | K states on X2 at once | K states on the whole from the later cooldown | L, to hold K's statement on X2's legs: once, two lives at the most |

Two facts carry it. **What a side is left unpaid never grows**: unpaid together is `max(0, x1 + x2 - p1 -
p2)`, at most the sum of `max(0, xi - pi)`. **What a side loses is its own choice to default in one position
and be paid in the other**; nobody signed for that choice, and the frozen family pooled a market's positions
by default for the same reason (`DESIGN-COMMITTEE.md` 8a, lines 846-849: "`legacy order-place` says so").

| | Who may merge | Costs |
|---|---|---|
| 1 | **nobody's signature: anyone** | F13 by default; F11 rests on the registry (below) |
| 2 | either side alone | the side that would pay refuses: the case of row 2 stays as today |
| 3 | both (`KpfTAgree2` does it already) | no order ends as one position "without either doing anything" |
| 4 | a market only by anyone, markets by both (the frozen family after F15) | one margin a market a counterparty, not one margin a counterparty |

**CHOSEN HERE: 1, for every market of one terms, because** it is what the founder asked (one margin behind
several legs, with nobody's hand), a merge only adds to pots (the line of 22 November), and F15's reasons
are answered here: a position of several legs has every exit (1.5, 1.6: the whole closed alone, a leg closed
alone at a stated price, a liquidation, the side handed on or offered), and F13 is said by the tool before an order
is placed. **Who wants a position kept apart places its order from another key**: positions merge between
the same two KEYS, so a key is the unit of margin, and `order place --apart` uses a key of its own (4.3 says
when a maker wants that).

**F11, said as it is.** A merge pays a leg's gain from the other position's margin, so a false position
between K and L would take L's true margin. Under a bilateral registry a position between K and L is written
only by a match or a fill of K's and L's own orders, by a hand-over a newcomer signed, by the scripts of
this paper from such positions, or by a statement on such a position (step 2, 1.3; T29-6). The last is the
residue: a false withdrawal nobody disputed strikes a leg at a false entry (T29-9), and a merge then carries that
loss into L's other positions with K. A side that did not dispute has lost that position already; with the
merge it has lost what it holds with that key. That is the same sentence as "an account of two is watched",
over one position more.

**`KpfBiMerge.merge(who, ageb, slotLen, terms, legs1, moving1, legs2, moving2, f)`**: nobody signs.
Refuses, and why:
- the two not two different inputs of one id, a third input under it, or any output under it but the one
  position (the book; T29-3: two positions of one id are read only here and in `KpfTOut2`).
- either moving part not 183 bytes (by type), either state not its slot's with the chain of the legs shown
  (`KpfBackedMerge` `merge`: the chains).
- keys that are not the same two (`KpfTMerge`: F9); terms or bytes 93..120 that differ (N8).
- either input holding less than its two margins (step 2, 2.7).
- more than six legs together (`KpfBackedMerge` 142); a sum above `MARGIN_MAX` (172).
- an input `f` that landed before either position's position cooldown; a time written other than the rule's
  (N1; F104; `KpfBiDeposit`).
- an output that is not exactly the table above, or that holds less than both inputs held.
- a position under a statement, by its state (`KpfTMerge`: "a declared claim ... is not an account").
No tip: the sides' own tools send it (it is in each side's interest once in a while), and a position has no
field to pay one from. Estimate 2,500 bytes (`KpfBackedMerge` without the reserve, with the turn); a merge of two
positions of one leg about 4.4 kB.
Tests: `merge_two` (the table, to the sompi, both orientations); `gather_due` (2,000 random pairs of
positions and prices: before the caps each side is due the sum, and after them nobody is left unpaid more
than apart); `gather_floor` (a withdrawal's floor after is no more than the two before, and no less than the
summed counter margins); `gather_times` (the later of each; a statement a DAA before it refused);
`merge_refused` (a third key, another terms, a dispute period that differs, seven legs, a statement on
one, an input short of its pot, `f` a block early, a third input, an output more); `gather_bond` (the bond
after is that of the sums); `gather_false_leg` (F11 run: a leg at a false entry written by an undisputed
withdrawal is merged and takes the other margin: asserted as the limit it is).

### 1.4 (c) Legs of one market set off, or merged

`KpfBiNet.net(who, ageb, slotLen, terms, legs, moving, ia, ib, ep, f)`: nobody signs; one position; two of
its legs of the same market, committee, scale and limit (bytes 0..84 of a leg).

| The two legs | Become | Coins |
|---|---|---|
| the same way | one leg of the summed size at `ep`, the greatest price at which the sum is worth no more than the two at their entries (`KpfBackedNet` 162-177) | the few sompi that rounding takes from the leg's cost move from the margin it favours to the other (`KpfTMerge`, lines 853-855): nobody's worth changes |
| opposite ways, sizes that differ | the larger leg less the smaller's size, at its own entry (`KpfTFold`: "what is left keeping its own entry") | A's gain on what cancels (the worth at its sale's entry less at its purchase's) moves from B's margin to A's, or the other way where it is a loss |
| opposite ways, the same size, other legs stay | no leg; the count two less | the same |
| opposite ways, the same size, the position's only two legs | **the position ends**: each side is paid its margin after the move, a due below 0.1 KAS added to the other's (U4) | no price: with no leg a margin is a sum of coins |

- **No price**: the entries' difference times the units is owed at every price. **Refused where the move
  would take a margin below zero** (the legs stay as they are, and net in every trace as before): a clamp
  there would forgive a debt that the other legs' gains might still pay.
- **The counter margins stay as they are** (F18: "asks are also no longer shrunk"). They then ask more than the
  smaller position needs; the two lower them by `KpfTAgree2`. They are not RAISED by what moved (F18's own
  remedy): there an ask was all a novation read; here a move reads the margins themselves (4.3), and a
  raised counter margin would keep a realised gain from being withdrawn (the goal's fourth row).
- **The prices promised** are written again where one leg is left, by the match's formula from that leg's
  entry and the two counter margins (step 1, 3.3), each on the side of the entry where its side gains.
- At will, as a merge: the position cooldown read and written. One leg a market is what the tool keeps, so the
  legs of a position are at most the markets its two keys trade.
Refuses: what `KpfBackedNet` refuses of the two legs and of `ep` (lines 126-177, without its fee and its
user's signature); legs not all the position's; a margin below zero after the move; an ending that pays
other keys or amounts than the two margins; `f` before the position cooldown. Estimate 2,400 bytes; about 3.8 kB.
Tests: `net_merge` (4,000 random pairs: `ep` and the sompi moved, each side's worth the same at 40 prices);
`net_setoff` (the same for opposite legs, sizes whole lots and not: within a sompi where the floors differ,
asserted with its sign); `net_refused_below_zero`; `net_ends` (the last two legs cancel: two payments, the
fold of U4, nothing under the id); `net_prices` (one leg left: the match's formula); `net_f18` (the frozen
round 13 again: unsigned merges, nets and the worst `KpfTOut2` after them never leave a stayer owed less
than its price and its counter margin promise).

### 1.5 (d) What each of the ten reads of n legs, and the most legs

| Script | Of n legs | Per leg or of the whole | Change |
|---|---|---|---|
| `KpfOrderPlace`, `KpfOrderCancel` | nothing | | none |
| `KpfOrderMatch` | writes one leg | | two constants (3.4) |
| `KpfBiDeposit`, `KpfBiCloseBoth`, `KpfBiHandOver` | nothing: the fixed part is a hash (step 1, 5) | the whole side, the whole position | none |
| `KpfBiState` | the trace's length (159-160); a withdrawal's outputs from the LAST row (236-249): the gain over all legs, the chain of all legs struck again | the whole. The bond is of the summed margins and counter margins (215-222) | a leg that closes while others stay (1.6): its first entry held when stated |
| `KpfBiAnswerWithdraw` (a withdrawal's end) | the last row: the gain, the worth each side is asked the maintenance of, what it keeps whole (196-204) | the floor is of the whole: the maintenance and the tolerance of the summed worth, or the summed counter margin where that is more (233-254) | line 215: the count is the number of rows, not 1 |
| `KpfBiAnswerClose` (a liquidation's and a close's end) | the last row for both sides; the worth of the leg that closes (229-238) | a liquidation's threshold is of the whole (`mine < lo`, 299); the fee is of the leg that closes, or of all | 215-216: any leg, or all; the branch where legs stay (1.6) |
| `KpfBiAnswerPrice` | row i and leg i, the leg's committee and market | per leg | none |
| `KpfStmtAnswerRow`, `KpfStmtDisputePoint`, `KpfStmtApply`, `KpfStmtVoid` (generic) | row i from row i - 1 and leg i; nothing | per leg | none |

- **A liquidation or a close of the whole** is `said` with no leg named (0): every leg closes, the position ends,
  the payments and U4's fold as built; a liquidation's fee is the liquidation rate of the summed worth, the side's
  margin at the most. At one leg the built rule stays (the leg named is 1). **U4's fold** is of a position
  that ends, and of nothing else.
- **Two legs of one market that were not netted** can be stated at two prices, each within the tolerance:
  the tolerance on both worths goes to the stater (F15's words of a cross position). The tool nets before it
  states and before it lets a statement of the other side pass undisputed where netting was possible.
- **One terms a position.** Markets whose terms differ (another maintenance rate) are not merged: a
  maintenance a leg is not in this form. The rates are matter H.

**The most legs.** Not the stack: a trace is one string of bytes whatever n (the twins asked 106 to 118 of
244 places: step 2, 11), and the loops over legs in `KpfBiMerge`, `KpfBiNet` and `KpfTAgree2` are
`KpfBackedMerge`'s and `KpfBackedNet`'s, which compile at six. Size: 112 bytes a leg in a statement and in each
answer (about 4.0 kB stated at six legs where one is 3.4; a price answered about 8.5 kB). The rows: 2n + 1
points, one transaction an answer. What binds is F58 (seventeen of the largest legs sum beyond 64 bits, and
no script counts a sum: `ARCHITECTURE-CLEARING.md`, line 239) and the loops. **CHOSEN HERE: six, the reserve-backed form's** (`backed.rs` line
132), **because** the carried loops are of six and F58 then needs no check of a sum in any script.

### 1.6 (e) A leg leaves alone; options as legs

**A leg closes at a stated price while the position goes on**: kinds 3 and 4 as the 138 form has them
(`KpfStmtAnswerClose` lines 226-242; `thin.rs` `stepped`): the statement names leg k of n > 1; every leg is struck
at its stated price, A's gain moves to A's margin, leg k is gone, the count is one less, a liquidation's fee (the
liquidation rate of leg k's worth) is paid out of the liquidated side. A close of one leg (kind 4) is the
side's own, by the built rule (it stands at its maintenance and the tolerance on the whole, or the other
below its own). It is what answers F15: a user closes one market of a merged position without the other's
signature, at the wait of one statement. A partial liquidation (one leg) is the goal's fifth row; a side cooldown is
written at each (U2, i), so one leg is liquidated in two lives, and where that is too slow the whole is.

**CHOSEN HERE: its first entry (the position as it goes on) is held when stated, as T29-6 holds a withdrawal's,
because** U3 gave kinds 3 and 4 a first flag of 1 so that an undisputed false one writes no state; held to
exactly what its end computes from its own rows, it writes this position and nothing else, and lies of its
prices alone. U3 stays as written for a statement that ends the position.
- `KpfBiState` (1,952 bytes, about 2,450 after): for kinds 3 and 4 naming a leg of several, `outs` is the
  position with the chain of the last row, the margins after the gain and the fee, the count one less, the
  stater's side cooldown, holding the fee less; then the fee to the stater where it is 0.1 KAS or more.
- `KpfBiAnswerClose` (2,412, about 3,000): answers wrong a leg named beyond the count; `outs` other than those;
  for an end of the whole, as built.
- `KpfBiAnswerWithdraw` (1,979, unchanged in size): the count against the rows.
Tests: `legs_take` (a withdrawal over three legs of two markets: the floor of the whole, model and engine);
`legs_leave_one` (side A closes leg 2 of 3: applied, the position goes on with two); `legs_step_one` and
`legs_step_all`; `legs_held_when_stated` (a first entry a byte off, a flag 1 where legs stay, each
refused); `legs_points` (each of the 2n + 1 points answered, right and wrong, at six legs);
`legs_unwatched` (an undisputed false close of a leg writes this position alone); `legs_random` (1,000 positions of
one to six legs: each statement with one number off has a wrong point its script finds).

**Options as legs: later, in a paper of their own.** What is there: a row carries what each side keeps
whole beside its maintenance, and the twins read it (`KpfBiAnswerWithdraw` 200-204; `KpfBiAnswerClose` 261-273).
What is not: an option's order and its premium at a match (`KpfOrderMatch` has no place of the stack left:
step 1, 11); what a writer's counter margin is; the day's end, where `KpfBackedExpireLeg` settles against a reserve's ledger
that `KpfResWriteExpiry` wrote, and a bilateral position has no ledger: its twin would read the committee's price note of the
day (`KpfPriceWriteExpiry`) and move the leg's worth between two margins, and where a margin does not cover it the
other legs must be priced too, which only a statement does. Until then `KpfTAgree2` refuses an option leg.

### 1.7 (f) What a user sees, and what this is of the goal's first row

`executor run --loop` (5.1) merges and nets for its own key. A user that fills three orders against one key
sees, a few seconds after each fill (a max delay where two things were just done at will), **one row a
counterparty**: its margin and the other's, a leg a market, what it may withdraw, where it is liquidated.
`two-positions` prints that; the tool says before an order that it will stand behind everything the key
holds with whoever fills it, and `--apart` if that is not wanted.

- **Given** (`GOAL.md`, the amendment's first clause): row 1 within a position, "the legs two users have
  with each other", with no act of either: one margin, one risk number, closed and liquidated on the whole or
  a leg at a time.
- **Not given: legs with different counterparties.** A margin posted against X is what X was promised, and
  counting it against a loss to Y takes it from X without X's signature; a third object that stood behind
  both would be the pool the goal refuses. So those stay apart, 4.3 makes them fewer a market at a time,
  and a reserve is where all is counted together (E, F, G).

## 2. The hand-over made robust (T29-8)

Additions respend a position every half max delay, and a hand-over of two signatures must be signed again
over each (step 2, 14).

| | Option | What it costs |
|---|---|---|
| 1 | a state of the position ("this side is leaving") that only the newcomer's completion or a lapse spends | every statement of the one that stays is refused while it stands: a new way to hold it, to be bounded as a statement is; every script of the family meets a new state |
| 2 | additions capped or barred for a dispute period | does not help: the holder's own hand-overs fall between them (T29-8) |
| 3 | **the side offered: a note the one that leaves signs once; whoever pays its price takes the side by its own signature alone** (`KpfOfferPlace`'s pattern, 15.13) | two scripts; the note must outlive an addition |

**CHOSEN HERE: 3, because** it holds the one that stays to nothing (15.13: "the account stays the account"),
a taking of one signature is signed again in a moment (T29-8: "statements, of one signature, still land"),
the price is held by a script and not by the leaver's tool (T29-5), and the same note is how a side is sold
to a stranger on the book (3). `KpfBiHandOver` stays for a hand-over two parties sign together.

**The note** stands under the bilateral registry, placed through an anchor of tag 28 by the leaver's signature,
as an order is (`KpfOrderPlace`); **it does not spend the position**. Its state: `blake2b(i9(31) + push(h) +
push(key) + i9(side) + i9(mine) + i9(theirs) + i9(price) + i9(gift) + push(to) + i9(end))`. Tag 31 begins no
state of `contracts/` today.

| Field | What | Why |
|---|---|---|
| `h` | the hash of the position's fixed part and its moving part with the two margins and the position cooldown written as zeros | **an addition changes exactly those three numbers** (`KpfBiDeposit` 113), so the note outlives every addition; a withdrawal, a merge, a net, a hand-over change something else and the note is of no position (15.13) |
| `key`, `side` | the leaver's key and its place | the taking pays this key; `off` asks its signature |
| `mine`, `theirs` | the least the side's margin and the other's are when it is taken | an addition only raises them; the taker is handed no less than it read |
| `price`, `gift` | what the taker pays the leaver; what the taker keeps of the note's coins (a side that lost, given away with coins) | "a price below nothing" of step 2, 3, without a leaver's signature at the taking |
| `to` | a key, or zeros for anyone | a hand-over agreed with one newcomer |
| `end` | the DAA from which anyone ends it for 0.1 KAS of its coins; 0: none | `KpfOrderCancel.refund`; soft, as an order's |

**`KpfOfferPlaceBilateral`**: `offer(...)` (the leaver signs; the anchor again and the note, holding `gift` and a note's
least or more), `off(...)` (the key signs; all back at its index), `end(...)` (anyone after `end`). Refuses:
what `KpfOrderPlace` and `KpfOrderCancel` refuse of an anchor, a signature and an end; a side not 1 or 2; numbers
below zero; a note holding less than `gift` and 0.2 KAS (the script's floor; the tool puts 5 KAS in a note, the founder's word of 30 November: `DESIGN-STEP3-OFFERED.md`). It reads no position. Estimate 1,300 bytes; an offer
about 2.3 kB.

**`KpfOfferTakeBilateral.take(who, ageb, slotLen, fixed, moving, mine, theirs, price, gift, to, end, n, f, t)`**:
the newcomer `n` signs the whole; the position at `who[0]`, the note at `who[1]`. Refuses, and why:
- a note not of this position by `h`, of this side's key, or whose `to` is a key other than `n` (15.13).
- the side's margin below `mine` or the other's below `theirs`.
- `n` either key of the position; a position holding less than its pot (`KpfBiHandOver` 105-109).
- an input `f` that landed before the SIDE's own cooldown; a time written other than the later of it and the
  position's landing and the max delay (T29-2: a side is handed on twice in a row at the most).
- any byte of the position changed but the key and that time; the output holding less than the input.
- the leaver paid less than `price` and what the note held less `gift`, or elsewhere than the position's
  place from the end (15.13, Y1); two inputs and one output under the id, no other.
- no signature of `n`, or not of the whole (N11).
It reads no price: what the side is worth is the taker's to judge (15.13). Estimate 1,400 bytes; a taking
about 3.1 kB.

**What stands while a side is offered**: everything. The one that stays states, liquidates, adds; the leaver
states (its own statement changes its side cooldown, and the note is then of no position: it offers again). **How
long**: until it is taken, taken off, ended, or the position changes in anything but its margins upward. **It
holds nobody**: the taking is the only act, and it is held to the side's own cooldown.
Tests: `offer_survives_additions` (eight additions 50 DAA apart, to either side, then the taking: T29-8's
run turned round); `offer_dies` (after a withdrawal, a merge, a net, a hand-over, a margin below `mine`: each
taking refused); `offer_take` (the key alone changes, the leaver paid to the sompi, the gift the taker's);
`offer_take_refused` (another newcomer than `to`, the other side's key, `f` a block before the side's cooldown,
a sompi less paid, a third input under the id, unsigned); `offer_twice_then_late` (a third taking within a
max delay refused); `offer_stayer` (at 2,000 prices the stayer's due, counter margin and price are as they were).

## 3. The book over both forms (step 3)

### 3.1 What rests, and what a taker gets

| Rests | Form | Taken by | The taker has | When |
|---|---|---|---|---|
| a bilateral order (tag 26) | bilateral | a crossing order (`KpfOrderMatch`, anyone); **a taker's signature (`KpfTFill2`, new)** | a NEW bilateral position, its margin its own | at once |
| a side offered (tag 31, section 2) | bilateral | whoever pays its price (`KpfOfferTakeBilateral`) | a STANDING side: its entry, margin, counter margins, price and side cooldown as they are | at once, from the side cooldown |
| an offered reserve-backed position, a bid (15.13, 15.14) | a reserve | as today (`KpfOfferTake`, `KpfBidHit`, `KpfBidMatch`, `KpfBidHitOffered`) | a reserve-backed position | at once |

`book --form any` prints the three as one book, a price a unit each: an order's limit; an offered side's
entry moved by what is paid above its margin, a unit (15.14's table); a reserve-backed row as today. Each row says
which of the two fills it is (B11: "an order's coins become a margin, or pay for an account that stands")
and what the taker stands behind (a counterparty's margin and its counter margin, or a reserve).

### 3.2 What a user chooses, and one object

`buy` and `sell` take `--form bilateral | reserve | any`.

| The choice | At once | What is left rests as |
|---|---|---|
| bilateral | the best rows of bilateral orders and offered sides | a bilateral order |
| a reserve | the best reserve-backed rows | a bid, or an own position offered (15.16) |
| any (the founder's wish) | the best rows of all three | **a bilateral order** |

**CHOSEN HERE: one resting object, the bilateral order, because** anyone matches it, a reserve's holder among them
(below), so "either way" needs no second object and no second deposit. What it does not do: an order that
rests is never turned into a RESERVE-BACKED position. That needs the user's leave for a named reserve in the order's
state (a field `KpfOrderMatch` cannot be shown: its 24 arguments are at the stack's 244 places) and a
transaction of two ids; it is E's to decide, and an order would then say the reserve it accepts.

**A reserve's holder taking an order nobody matched.** **CHOSEN HERE: the result is a bilateral position whose one
side is the owner's key as a user** (allowed today: a key is a key), **not a reserve-backed position, because** the
user's order asked a counter margin of whoever comes and gets exactly that; nothing of matters A, E or F is needed;
the owner's cost is the maintenance of the worth and no more (decision 1), and it is temporary: an owner
that holds a long with one user and a short with another goes out of the middle (4.3) and has its coins
back. "A rule" (a reserve that takes orders by a script and stands behind them with one bond) is the passive
reserve of F. The owner's loop is `executor run --jobs fill --take-max KAS`, with the limit `executor run` asks.

### 3.3 `KpfTFill2`: a resting order taken by a taker's signature

Today a taker places an order (1.9 kB, an anchor) and somebody matches the two (4.4 kB) at a price the
sender picks. `fill(who, ageb, slotLen, tpl, owner, way, left, limit, margin, tip, ask, keep, least, endAt,
n, taker, tm, ta, t)`: the taker signs; `n` units of the order at **the order's own limit**; the taker
brings `tm` of margin in its own coins and asks `ta` basis points of the owner.
Refuses, and why: every row of step 1, 3.2 for one order (the ranges again: S2; the min fill or all; the
leg's bound; the template's periods with 3.4's leasts; the rest a note's least or more; a used-up order's
surplus to its owner at its index); the taker's key the owner's (row 3); `tm` below the counter margin the order
asks at its limit, the order's share below the counter margin `ta` asks; `max(ta, maintenance)` above the order's
`keep` (S4); the position not exactly the one a match would write at that price, or holding less than the
two margins; one input and one or two outputs under the id, no other; no signature of the taker.
The order's tip share is the taker's. Estimate 2,300 bytes, about 3.6 kB, one transaction where there were
two. Tests: `fill_whole`, `fill_part` (down to the last unit: margins and tips to the sompi); `fill_is_a_
match` (500 random fills: the position is the one `KpfOrderMatch` writes of the same order and an order of the
taker's at the limit); `fill_refused` (each row a sompi or a unit off, the owner's own key, unsigned, a
`keep` exceeded); `fill_beside` (a match or an `off` of the same order in one transaction: refused).

### 3.4 What a match by nobody's signature chooses; the template's leasts; the tool's refusals

**The price.** A sender picks any price within both limits (step 1, 3.4); the review kept it and recorded
that a third party can sell the band. Live run 34 matched at the long's limit, 3 % above the feed
(`LIVE-34.md`, line 21). What that is to each owner: it pays no more than its limit, which it signed; and
it may stand close to a liquidation at once (that long was 3.1 % under its entry, and the other side's key liquidates
it for the fee). So a sender's choice costs an owner the band it left open and, where its margin is thin, a
liquidation fee on top. Other rules were weighed in step 1 and fall the same way (the limit of the order
that landed first is forged by a small fill; the middle moves the maker's surplus to the taker).
**CHOSEN HERE: the price stays the sender's, and the band is the owners' to bound by their limits,
because** no script can tell which order rested, and three things of the tool close what a user meets:
(i) a taker fills by `KpfTFill2`, at the resting order's limit, and is itself the sender; (ii) `order place`
refuses a limit beyond the last feed reading by more than the tolerance on the side that would fill at once
(`--marketable` forces it, and says "anyone may fill this at your limit"); (iii) the loop matches two
resting orders at the limit of the one that landed first, as `order match` does today.

**A template's leasts.** `KpfOrderMatch` takes a dispute period of 1 DAA and a bond rate of 1 basis point
(lines 201-204). Both owners hashed the template, so only a user whose tool built such a template is hurt;
a tool can be handed a market's file.

| | The script (`KpfOrderMatch`, `KpfTFill2`, `KpfTAgree2`) | The tool refuses unless forced |
|---|---|---|
| dispute period | **600 DAA** or more (a watch's round was 17 to 35 s on a node: live run 27; a period of 20 s does not hold) | below 600, and below six max delays |
| bond rate | **100 basis points** or more | below 500 (its default is 1,000) |
| max delay | as built | below two feed readings (40 DAA: step 2, 2.8) |
| tolerance | (the terms': the tool's) | below 25 basis points (12.2) |

**CHOSEN HERE: two constants in the scripts and the rest in the tool, because** the match has no place for
a check more but a constant in a check that is there costs none, and a period nobody can watch within is
not a choice any user means. Partial fills, the min fill and the end are as built (step 1, 2.3, 2.4, S7);
an offered side is taken whole (a part of a side divides the stayer's position by nobody's signature: a
script of its own, after this).

## 4. A third party at a step, and going out of the middle (steps 5 and 4)

### 4.1 A step that hands the loser's side on: `KpfTStepOn2`

Step 2 left the liquidation to the other side's key (U2, iii), because any statement a fresh key may make is a
slot of the position's time for a liar. **CHOSEN HERE: the liquidation stays the other side's statement, as built,
and what is new is how it is APPLIED: whoever completes it takes the loser's side, because** then nothing
new is stated by anybody, and the three holds U2 found cannot arise from it.

Once a liquidation (kind 3, of the whole position) has stood its dispute period, two transactions can spend it:
`KpfStmtApply`, as today (the line ends; the liquidator's fee is the stater's), or
`KpfTStepOn2.on(who, ageb, slotLen, terms, root, moving, t0, said, outs, bond, claimer, window, late, held,
n, d, t)`: the newcomer `n` signs.

| | Rule | From |
|---|---|---|
| the statement | of kind 3, of the whole, in its time and undisputed for its period or standing again, as `KpfStmtApply` asks (lines 105, 116) | 14.1 |
| it is right by its own rows | the end's arithmetic of `KpfBiAnswerClose` gives exactly its `outs` | so a statement that says other payments than its rows give is ended by an application, not handed on |
| the loser is paid | its entry of `outs` (its due at the price stated, less the fee), by the newcomer, at the position's place from the end; **0.1 KAS or more, or no hand-over** | 10.2: "past the loser's margin nobody takes the side for nothing" |
| the newcomer brings `d` | so that the side's due at the price stated, with `d`, is its withdrawal's floor: the maintenance and the tolerance of the worth, or the counter margin the winner asked, where more (`KpfBiAnswerWithdraw` 233-254) | 10.2: "the margin that leaves the side at the rate at that price" |
| what changes | the key at the loser's place, its margin by `d`, its side cooldown (the later of it and the landing and the max delay: T29-2). **Nothing else**: every entry, the winner's margin, both counter margins, both prices | 10.2: "at the entry it had"; 9.2: the winner faces a larger pot and is due no less at any price |
| the fee | the newcomer's: it pays the loser's due less the fee for a side worth the due | 10.2 |
| the bond | back to the stater, as an application pays it | |
| `n` | not the winner's key; **the loser's own key is taken**: it cures its liquidation by the same coins | step 1, 4: "a cure ... not in step 1" |

- **What the newcomer takes over**: the loser's entry, the counter margin the winner asked of the side (it is
  brought to it), the counter margin the loser asked of the winner, the price the loser was promised, the side's
  cooldown. Its signature is its leave (N11).
- **Held to whose cooldown**: the statement to the WINNER's (it is the winner's, U2 i and iii); the newcomer
  inherits the loser's, written again.
- **U2's three attacks, again.** (a) A wrong statement answered by its maker's second key: only the
  winner's key (or its delegate, 4.2) states a liquidation, on the winner's cooldown; `on` states nothing. (b) A price
  point nobody answers: the same. (c) A fresh key at a false price: a fresh key cannot state; all it can do
  is complete a liquidation that already stood its whole period, once, by paying the loser and adding margin. A
  liar's fresh key that completes its own side's liquidation has cured it with real coins; the winner's that
  completes has bought the loser out at the stated due. Neither holds the position a block.
- **What the third review said of it** (10.5, D5 to D7), kept: the newcomer gains the fee, and the band of
  the price where the winner stated at its edge; it must have `d` free, so in a jump steps are handed on
  only as far as takers have coins, and the others end the line as today; D5 (a leg handed on splits the
  winner's margin) does not arise, because the WHOLE side goes, whatever its legs.
- **The race**: an application and an `on` spend the same statement. An application that lands first ends the line as
  today and nobody is paid less. The winner's own tool waits `--hand-on-for DAA` before it applies it.
- **Not new**: a false liquidation nobody disputes pays the loser its false due through `on` as through an application.
Refuses: the table's rows not met; a statement of another kind, of one leg of several, disputed, late, or
not yet a period old; `d` below the rule's; the loser paid a sompi less or elsewhere; any other byte of the
position changed; the position holding less than `held` and `d`; the bond not paid to the stater; one input
and one output under the id, no other; no signature of `n`. Estimate 2,900 bytes (the end's arithmetic and
the application's); about 4.5 kB.
Tests: `on_takes_the_side` (the key, the margin, the side cooldown; the loser paid, the bond back; the winner's due
no less at 2,000 prices); `on_fee` (the newcomer is the fee better off at the price stated, to the sompi);
`on_cure` (the loser's own key); `on_refused` (a sompi short of `d`, before the period, a disputed
statement, the winner's key, a liquidation of one leg, past the loser's margin, a false `outs`); `on_or_settle`
(either lands, never both); `on_holds_nothing` (U2's three, each with fresh keys: no statement is taken).

### 4.2 A side's delegate: `KpfTDelegate2`, `KpfTChangeBy2`

A winner that is away is liquidated for by nobody (U2, iii). To dispute needs no leave (`KpfStmtDisputePoint` takes any
key's bond), so what a watchtower lacks is the one statement that needs the side's key: the liquidation.

| | A key left with a service | **A delegate that may liquidate, and nothing else** |
|---|---|---|
| can take | everything the key holds: a close by both, a hand-over to itself | nothing to itself: the statement's `outs` are held, when stated, to the end's own payments (the two sides and the fee to the SIDE's key) |
| can lose for its side | everything | the bond of a wrong liquidation (half to whoever answers), out of the coins the side set aside; the side cooldown, two lives a statement |
| can hold the other side | as the side | as the side, on the side's one cooldown: no more than the side itself (U2, i) |
| is ended by | moving every coin to a new key | the side's signature, once |

**CHOSEN HERE: a delegation, an object of the side's key, because** it gives the watchtower exactly the
statement step 2 took from third parties, on the side's own cooldown (so U2's bounds are untouched), with a
loss the side sets beforehand. Its state: `blake2b(i9(32) + push(side's key) + push(delegate's key) +
i9(pay))`, under the bilateral registry, placed through an anchor by the side's signature; it holds the coins
its statements post as bonds (tag 32, as 31, is the first tag of no script in `contracts/` today; to be
held against every state when built). It is of a KEY, not of a position: it serves every position that key is a
side of, through merges.
- `KpfTDelegate2`: `open` (the side signs), `off` (the side signs; the coins back). Estimate 1,000 bytes.
- `KpfTChangeBy2.state(...)`: what `KpfBiState` asks of a kind 3, with the delegate's signature where the
  stater's was; the stater written is the SIDE's key (so every end twin answers as built, and the bond and
  the quarters go to the side's key); the bond is taken from the delegation, which goes on holding the bond
  and `pay` less, a note's least or more; `pay` is left to whoever sends (no key is an argument: 15.24).
  Refuses besides: a delegation not of the stater's side's key; a signature not the delegate's; a kind not
  3; `outs` other than the end's payments computed from the last row; two inputs and two outputs under the
  id, no other. Estimate 3,100 bytes (the stack is the first thing to measure); about 4.6 kB.
- U2 again: (a), (b) a delegate's wrong or lapsed statement wrote its side cooldown, as the side's own would;
  (c) a key the side did not name states nothing. A loser that names a fresh key its own delegate has given
  that key its own one slot.
Tests: `by_delegate_steps` (applied; the bond back to the side's key; the delegation less by bond and pay);
`by_refused` (a withdrawal or a close, another side's delegation, the delegation's own side liquidated, `outs` a
sompi off the end's, unsigned); `by_time` (the side cooldown written; the side's own statement a DAA before
it refused); `by_off` (after `off` the delegate states nothing); `by_wrong` (answered wrong: half the bond
gone from the side's coins, the position back).

### 4.3 Going out of the middle for one leg: `KpfTOut2`

K is on one way against X in position P and on the other against Y in position Q, the same market. After: X
and Y face each other in one position R, and K is paid. The rule is 11.1's `Rule::Rebased`
(`research_round4.rs` `out`, lines 59-74), with the sixth review's conditions.

**Who signs. CHOSEN HERE: K alone, because** X's and Y's margins move whole and each is held to what it
asked (below), while K gives up two caps and is paid out: the sixth review found that where one of K's lines
is past its pot K takes less than its lines were worth, so "anyone may send it" costs K and nobody else.

With `n` the units, `eP` and `eQ` the entries, `diff` K's locked gain (the worth of `n` at the entry where
K sold less at the entry where K bought), `mX`, `mY`, `mKP`, `mKQ` the margins:

| | Rule | From |
|---|---|---|
| X | keeps its entry `eP`, its margin, its counter margin, its price | `out`: `entry: l1.entry` |
| Y | is struck again at `eP`; its margin is `mY - diff`, above zero: **at every price it is worth what it was**; its price is unchanged, its counter margin (coins a withdrawal reads) unchanged | lines 138-141; decision 1: two numbers a side |
| K | is paid `mKP + mKQ + diff`, not below zero, at the place from the end | line 62; line 144: no coin made or lost |
| X is no worse than it asked | Y's margin after is at least the counter margin X asked, and at least what the side facing X loses from `eP` to X's price | lines 130, 136 |
| Y is no worse than it asked | X's margin is at least the counter margin Y asked, and at least what X's side loses from `eP` to Y's price | lines 131, 137 |
| the prices are not trusted as covered | each is CHECKED against the margin that is there (step 2, 2.6: after a withdrawal a price is no longer what a margin covers); a price that is "none" asks nothing, the counter margin still does | step 2, 9, question 3 |
| R | the long in A's place; the two margins, counter margins and prices; a count of 1; each stayer's own side cooldown; the later position cooldown | |

The sixth review's conditions, each: an ask below nothing asks nothing (a price not beyond the entry adds
no demand); every operation that moves an entry carries the asks the same way (a withdrawal leaves both numbers,
and this move checks margins, not asks: above); every end has a price (a close alone, a liquidation, both's);
the one between takes its straight worth (K signs); and of "not covered": the sender's tip (K pays the
fee), one terms and committee (asked), a position under a statement (refused by its state), a cover (none),
the two that stay being one user (refused: that is a merge and a net, 1.3), **sizes that differ and
several legs (below)**.

- **Sizes that differ.** `n` is the smaller position's units; the larger is divided in that proportion, its
  margins and counter margins with it, rounded down for the part, and what is left stays a position of K and its
  counterparty. A side's due is the same in two such parts as in one, to a sompi a floor (15.16: "no price
  is read"). **The sixth review did not read this**; where the stack or the review refuses it, the first
  build takes equal sizes and a part is a script of its own.
- **Several legs change it thus: P and Q are each of ONE leg.** A leg of a position of several legs cannot
  leave with a share of its stayer's margin by nobody's signature: that is F16 ("what is lost is the
  netting, and only a price says how much"). So a leg goes out of the middle (i) from a position that never
  held another: **a key that wants its legs made few trades a market a key** (`order place --apart`: a
  maker's choice, and then its counterparties have one margin a market with it); or (ii) after the stayer
  agreed to part it (`KpfTAgree2` cannot write two positions: the two close the leg and K enters anew); or
  (iii) K closes the leg alone at a stated price (1.6) and both lines of that market end. A split by a
  statement (the reserve-backed form's kind 12, `KpfBackedAnswerSplit`) would be (ii) without a signature: later. **One
  position has one of the two at a time: netted across markets with one counterparty, or made few across
  counterparties in one market.** R itself is merged into whatever X and Y hold together (1.3).
Refuses: the rows above not met; P and Q not two inputs of one id with K's key in one place of each, on
opposite ways of legs the same in market, committee, scale and limit; terms or periods that differ; a
count not 1; X's key Y's; either input short of its pot; an input before either position cooldown; outputs under
the id other than R and at most one part left; K paid a sompi more; no signature of K. Estimate 3,000 bytes
(the match's weight: its stack is the first thing to measure); about 4.6 kB.
Tests: `out_rebased` (the model's every assertion at the engine: both prices kept, Y worth the same at 41
prices, the coins' sum); `out_refused_promise` (Y a sompi short of X's counter margin; of X's price; the mirror);
`out_after_takes` (either stayer withdrew its gain first: the checks read the margins that are there);
`out_parts` (sizes that differ: the part and the rest, each side's due within a sompi); `out_random`
(9,600 moves, the sixth review's count: the script takes what the model takes); `out_refused_shape`
(several legs, one user both sides, a statement on one, another market, unsigned, K paid more);
`out_then_gather` (R joins X's and Y's other position).

**What a user then sees** ("a market at a time across counterparties", the amendment). Its loop sends
`KpfTOut2` for its own key wherever it holds a market both ways against two keys and the rule lets it: long
5 with X and short 3 with Y becomes long 2 with X, the margins of the 3 and the entries' difference in its
wallet, nothing stated and no wait. Closing a position is then an opposite order filled by anyone and one
move, both at once. Where the rule refuses (a stayer that asked more than the other brought), it stays
hedged in two positions, or closes one alone at the wait of a statement.

## 5. The watch for a bilateral position (T29-9, T29-10)

### 5.1 What `executor run` judges at

**The statement's own feed reading.** A statement of `t0` is judged at the feed's log line whose DAA is `t0`
(`--feed-log`), never at the last feed reading (T29-10). Where the log has no line at `t0`, the two lines either
side of it; where the stated price is within the tolerance of either, no dispute. A dispute is sent only
where the price is beyond the tolerance by more than two readers of one feed reading differ (16 basis points at the
most: 12.2); between, it says "not judged" and sends nothing. Where the log does not reach `t0` it refuses.
`executor run --loop` is that over every position of the user's keys in a registry, with the merge and the net
of 1.7, the application of its own statements, the answer of disputes of them, and 4.1's wait.

### 5.2 What a side asleep loses, and who is paid to watch

- **Asleep for a day, nobody watching**: every coin it has in every position with a counterparty that
  lies, by one false statement a position that stood one dispute period (step 2, 14). A template's period
  is a day at the most (`DISPUTE_PERIOD_MAX`), and at a day every honest exit waits a day.
- **With a delegate (4.2)**: its counterparty is liquidated in time, so what it won is not lost to a loser
  left standing. A delegate disputes nothing by its leave; anyone disputes.
- **With a watcher that disputes**: a false statement is answered wrong and it loses nothing, as long as
  the committee answers a price point (C). The watcher posts the statement's bond for one life.
- **Is the pay a business?** A right dispute its disputer also answers is paid half the liar's bond: 0.081
  KAS net at the least bond (step 2, 14), 1.98 KAS on margins of 20 and 20 at the tool's rate. It is paid
  only when somebody lies, and a side that knows it is watched does not: **the bounty is a deterrent, not
  an income.** A watcher is paid by whom it watches: the user's own process (5.1), or a service paid
  outside the scripts, or a reserve for a fee (E's first service, V11). No script is asked for it: a
  dispute needs no leave, and a delegation's `pay` pays liquidations.

### 5.3 A longer dispute period for larger statements

| | Option | Gives | Costs |
|---|---|---|---|
| 1 | one period, the template's (today), with 3.4's least | a rule a user holds in its head | a large statement waits no longer than a small one |
| 2 | four periods where a statement moves more than a quarter of the other side's margin (the gain of its last row and its amount; for an end, what the other side is not paid of its margin) | a sleeper loses a quarter a short period | the stated size is the liar's: it states small false takes, one in two lives, and has all but 2 % in fourteen rounds (an hour at a period of 600 DAA); an honest close after a move of 2.5 % at ten times waits four periods; `KpfBiState` grows, and a side cooldown must follow the longer life |
| 3 | by kind (an end waits longer than a withdrawal) | nothing: a false withdrawal that moves the margins is as final as a false end once applied | |

**CHOSEN HERE: 1, because** no size a liar states itself bounds what it takes, and what protects a sleeper
is who watches (5.2) and the period it chose, which the book prints beside every row.

## 6. The whole in one table

### 6.1 Every script of the bilateral position after this paper

Sizes of existing scripts are as pinned (step 1, 11; step 2, 11, 13, 14); the others are estimates, and
every transaction is an estimate from the built ones (a script's bytes and about 1.2 to 1.6 kB).

| Script | | Its one operation | Who signs | Script, bytes | Transaction |
|---|---|---|---|---|---|
| `KpfOrderPlace` | as built | an order enters the registry | its owner | 842 | 1.9 kB |
| `KpfOrderMatch` | two constants (3.4) | two crossing orders become a position | nobody | 2,996 | 4.4 kB |
| `KpfOrderCancel` | as built | an order taken off, or ended after its time | its owner; nobody | 1,370 | about 2.4 kB (no paper has its measure) |
| `KpfBiDeposit` | as built | coins added to a side | nobody | 549 | 1.6 kB |
| `KpfBiCloseBoth` | as built | the position ended as both sign | both | 420 | 1.6 kB |
| `KpfBiHandOver` | as built | a side handed on, both parties at once | the leaver, the newcomer | 678 | 1.9 kB |
| `KpfBiState` | changed (1.6) | a withdrawal, a liquidation, a close stated; of the whole or of a leg | the side (a liquidation: the other side) | 1,952 to about 2,450 | 3.4 kB and 112 bytes a leg |
| `KpfBiAnswerWithdraw` | one line (1.5) | a withdrawal's end answered | nobody | 1,979 | 3.6 kB |
| `KpfBiAnswerClose` | changed (1.5, 1.6) | a liquidation's or a close's end answered | nobody | 2,412 to about 3,000 | 4.0 to 4.6 kB |
| `KpfBiAnswerPrice` | as built | a price answered by a citation | nobody | 1,599 | 8.0 kB |
| `KpfTAgree2` | new (1.2) | the position written again as both sign | both | 1,500 | 3.0 kB |
| `KpfBiMerge` | new (1.3) | two positions of the same two keys made one | nobody | 2,500 | 4.4 kB |
| `KpfBiNet` | new (1.4) | two legs of one market set off or merged | nobody | 2,400 | 3.8 kB |
| `KpfOfferPlaceBilateral` | new (2) | a side offered; the offer taken off or ended | the leaver; nobody (an end) | 1,300 | 2.3 kB |
| `KpfOfferTakeBilateral` | new (2) | an offered side taken | the newcomer | 1,400 | 3.1 kB |
| `KpfTFill2` | new (3.3) | a resting order taken at its limit | the taker | 2,300 | 3.6 kB |
| `KpfTOut2` | new (4.3) | the one between leaves; the two that stay face each other | the one between | 3,000 | 4.6 kB |
| `KpfTStepOn2` | new (4.1) | a liquidation that stood its period applied by handing the side on | the newcomer | 2,900 | 4.5 kB |
| `KpfTDelegate2` | new (4.2) | a delegation opened or ended | the side | 1,000 | 2.0 kB |
| `KpfTChangeBy2` | new (4.2) | a liquidation stated by a side's delegate | the delegate | 3,100 | 4.6 kB |

Ten as built or changed, ten new: twenty. Served as they are: `KpfStmtDisputePoint`, `KpfStmtAnswerRow`,
`KpfStmtApply`, `KpfStmtVoid`, `KpfStmtDispute`, `KpfPriceCite` (step 2, 2.2). **No operation here is
near the measure of 1 kB, and most are above 3 kB**: that is matter H, and this paper adds to it.

### 6.2 The library's genesis

A genesis is one transaction and an output under an id weighs 4 x 10^12 over its value against a block's
500,000: N copies fit where each holds **0.08 KAS times N** or more. 85 at 7 KAS is 98 % (`LIVE-34.md`, lines
11 and 33); 87 is the most at 7.

| | A library of | A copy holds | Locked |
|---|---|---|---|
| 1 | the 75 and the twenty (95) | 8 KAS | 760 KAS |
| 2 | **the twenty and the generic scripts they use alone** (step 2, 1.4's option 2: the generic five, `KpfPriceCite`, `KpfFeeSweep`, `KpfFeePay`, `KpfLibCopy`, and whatever writes the price note a citation reads: about thirty) | 3 KAS | about 90 KAS |

**CHOSEN HERE: 2, a library of its own for the family, because** step 2 kept one library only for a
transaction of two ids that 3.2 no longer asks, the cost falls with the square of the count, and no reserve-backed
script then stands beside a bilateral position at all. "A genesis in two transactions" (`LIVE-34.md`, line 34)
is not a way this paper found: an id is the hash of its genesis, and `KpfLibCopy` copies only a script that
is under the id already (15.20).

### 6.3 The order of building, and what each step makes usable

Each step on paper as here, read by a reviewer; then at the engine, read; then on testnet-10 (13).

| | Built | Usable after it |
|---|---|---|
| 0 | the tool alone: `executor run` at the statement's feed reading and as a loop (5.1); T29-11's test; a reviewer's reading of T29-7 | step 2 by a user against a counterparty it does not control, while its process runs |
| 1 | `KpfOfferPlaceBilateral`, `KpfOfferTakeBilateral` | a side leaves at once whatever the other does (T29-8 closed); a side sold to a stranger |
| 2 | `KpfTFill2`; `KpfOrderMatch`'s two constants; the library of its own; `book`, `buy`, `sell` over both forms; `executor run` (the loop over a registry; a reserve's holder filling what nobody matched) | the book: an order taken in one transaction at the maker's limit, both forms on one book |
| 3 | the changes of 1.5 and 1.6; `KpfBiMerge`, `KpfBiNet`, `KpfTAgree2` | **one margin a counterparty**; a leg added or closed; a close by an opposite order with the same key |
| 4 | `KpfTOut2` | positions made few a market at a time; closing by any opposite order |
| 5 | `KpfTStepOn2`; `KpfTDelegate2`, `KpfTChangeBy2` | a winner's line that goes on past a loser's liquidation; a winner that is away is liquidated for |
| 6 | a node, each step | |

Step 3 comes after the book because a merge has nothing to merge until orders fill; steps 4 and 5 after
step 3 because both read what 1.4 writes (the prices of a position of one leg).

### 6.4 What is not answered here, and where it is

| | Where |
|---|---|
| What a quorum that lies or is silent does to each statement and exit above | C (`DESIGN-COMMITTEE-LIMITS.md`) |
| Statements nobody disputes: here only as T29-9 says it, with 1.3's F11 and 1.6's and 4.2's held outputs. Whether every end's `outs` are held when stated in `KpfBiState` too | A's idea, for a reviewer here (question 7) |
| A reserve that watches, liquidates, takes a side, or turns an order into a reserve-backed position; a reserve as a side by a rule | E, F |
| Options as legs; a part of an offered side; a split by a statement; a market's own maintenance rate in a position of several | later papers; H |
| A reserve's side to a user without both signatures (decision 6; B4) | unanswered since 11.3 |
| Sizes and rates; the threat model and a runbook over all of this | H; I |

## 7. Open for the reviewer

1. Is a merge by nobody's signature across MARKETS right against F15 and F13, given 1.6's leg that closes
   alone and a key as the unit of margin, or should markets be joined by both signatures as the frozen
   family ended?
2. F11: is "written only from accounts both keys' orders made, or by a statement either could dispute"
   enough for a merge, or must a merge be barred for a time after a statement was applied to either
   position?
3. 1.4 leaves the counter margins as they are at a set-off and does not add what moved (F18's remedy), because
   `KpfTOut2` reads margins. Does the frozen round 13 hold of it?
4. The prices promised are "none" in a position of several legs and written again where one leg is left.
   Is a stayer made worse by that path (merged, a leg closed by a statement, then a move)?
5. `KpfTOut2` checks each stayer's counter margin AND its price against the margins that are there. Is that the
   sixth review's second condition met, and does it refuse moves the model lets go?
6. Sizes that differ in `KpfTOut2`: is a part by the units' proportion, by nobody's signature of the
   stayer, sound for a position of one leg, with its rounding?
7. Kinds 3 and 4 with legs staying take a first flag of 0, held when stated. Does that keep U3's purpose
   in full? Should an end's payments be held when stated for every stater, as 4.2 holds a delegate's?
8. `KpfTStepOn2` applies a statement by another path than `KpfStmtApply`. Is "right by its own rows" the
   right bar, and is the race with an application harmless to the loser and the winner in every order?
9. The loser's own key may complete its liquidation (a cure). Is a cure by this path a hold of any kind?
10. A delegation is of a key and pays bonds from the side's coins. Can a delegate and the other side
    together take more than half a bond a statement and the side cooldown?
11. The note of an offer leaves the margins and the position cooldown out of its hash. Is there a change of a
    position, other than an addition, that leaves that hash and hurts a taker or the leaver?
12. A library of its own for the family: does any transaction of this paper need a script of the 75 beside
    it that 6.2 does not count?

## The review of this paper, and what it changes (2 December 2026; one reviewer, on paper, with a model of its own; R1 to R12)

**Where this section and the sections above differ, this section holds.** Verdict: not yet as written; with R1
to R8 corrected it goes into the whole design. **Part 1 alone** (several legs between the same two keys) is
sound to build first in a narrower form: a gather by anyone only of accounts never stated on, with every
side's time passed and every leg checked against its bound (R2, R3); across markets only by the founder's
word (R4); with R6 and R7.

| | | What goes wrong | Corrected |
|---|---|---|---|
| **R1** | high | `KpfTStepOn2` keeps the account the step binds, with the winner's time at its statement's and two lives: after any `on` the winner neither steps, takes, closes nor hands over for about 200 s at the least period and about three days at a day's. The loser cures with its own key, keeps the fee, and does it again at each step: a hold that U2 had removed. A stranger's `on` that lands before the settle takes the winner's fee and forces its line on | `on` writes the winner's time as its landing and the lateness; the stater says in its statement whether its step may be handed on |
| **R2** | high | An undisputed false take writes any legs (T29-9). K writes an account K always wins and L cannot close alone; anyone then gathers every LATER account of L's key with K into it (K makes them at will by filling L's public orders), and K steps the whole: **one lapse poisons the key for good**, not "one account more". `KpfTGather2` also lacks the checks of a leg's size and way that `KpfTAgree2` has: one bad leg locks every gathered margin | Anyone gathers only accounts whose four times of the sides are nothing (never stated on); otherwise both sign. The leg's checks added. The tool moves to a new key after a false statement nobody disputed |
| R3 | medium | "Each side's time: the later" spreads a time: L took 0.1 KAS in one account; K gathers it with another where K stands below its maintenance; on the whole L neither steps K nor closes for up to two lives (the rule came from `KpfTJoinC`, where the user signs and holds itself alone) | A gather only where the coin that funds it landed after all four times |
| **R4** | medium; **the founder's to say** | The paper contradicts `DESIGN-BILATERAL.md` 13 ("not in it: several legs by nobody's signature") and F15's remedy (a join across markets asks both signatures) while saying it follows 13. A stranger's gather also ends a user's exits of one leg (going out of the middle takes one leg alone; a sale is of the whole side) | Asked of the founder. Without its word: anyone gathers within ONE market (F13's line); across markets both sign, or the orders say beforehand that they may be gathered |
| R5 | medium | Going out of the middle signed by the one between alone: where Y's line is past Y's pot, K is paid its straight worth in full and X now faces a Y with nothing. In the reviewer's model, of 79,272 moves the rule lets through, X gets less at a random price in 8,468 and K is paid above its capped worth in 12,323. X's promise is kept; the loss is beyond it | Said in 4.3 and by the tool, or the pot's clause added (Y's margin after no less than K's before) |
| R6 | medium | The stepper chooses the whole or one leg, and the whole's fee is larger: a loser of six legs loses all and up to six times the fee where one leg would have restored it | The whole is stepped only where stepping the largest leg would leave the side below its maintenance |
| R7 | medium | A set-off keeps the cushions where 4.3 scales them: a side that closes nine of ten units against the same counterparty stays held to ten units' cushion as its take's floor and its bond until the other signs: its gain is a hostage | Both cushions scaled by the share of worth at entries that cancels |
| R8 | medium | Against `DESIGN-SHARD-SERVICES.md`: its shard steps a sleeping counterparty's loser with "nobody calls", and this paper gives no third party's step; it expects this paper to fill an order into a covered account, and this paper leaves that to it; its 216-byte account meets none of the ten new scripts | One table of the two papers |
| R9 | low to medium | `DESIGN-BILATERAL-STEP2.md` 16 gave this matter T29-12 and a take that leaves the other side to be stepped (answered wrong by `KpfTStepEnd2`): neither is carried | Both added |
| R10 to R12 | low | Two fills of one pair of orders at one price share a note's hash before a gather (an offer on one taken on the other): the tool gathers before it offers. An undisputed false statement lies of its legs too, not of its prices alone. A take that states two prices for two legs of one market not yet set off is right | |

**What stands** (each checked): the offer of a side by a note (nothing but an addition leaves its hash as it
was; the taking is one signature held to the side's own time: T29-8 is answered); **"what a side is left
unpaid never grows" by a gather** (the reviewer's model over 200,000 random pairs and prices: a side receives
less only where it is itself bust in one of the accounts); a leg split in proportion; a leg that leaves needs
no loop in the twins (`KpfTStepRow` carries it); a second library reads the same notes; 600 DAA agrees with
the other papers, with little to spare.

**For the other wish (a pair with Alice in market A, one with Bob in market B, one margin behind)**: the cure
through `on` by the loser's own key and the delegation of a key that holds coins are the shapes a reserve
behind pairs needs; 1.7's "any object behind two counterparties is the pool the goal refuses" prejudges that
paper and is struck.

