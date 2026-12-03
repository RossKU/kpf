# KpfStmtDisputePoint

The text that the headers and comments of `contracts/KpfStmtDisputePoint.sil`, `contracts/KpfStmtAnswerRow.sil`,
`contracts/KpfStmtAnswerPrice.sil`, `contracts/KpfStmtAnswerWithdraw.sil` and `contracts/KpfStmtAnswerClose.sil` shared
before the comments were rewritten to `contracts/README.md`. The five scripts are one family: a
statement on a position is disputed one point of its trace at a time, and a point is answered by
one of the answering scripts (`KpfStmtAnswerRow`, `KpfStmtAnswerPrice`,
`KpfStmtAnswerWithdraw`, `KpfStmtAnswerClose`).

## A position

A position is a position of any number of legs (docs/ARCHITECTURE-CLEARING.md, 4b). Its state is a
position's, with another fixed part: the hash of the ten terms (90 bytes) and the root of its legs,
a chain

    g_0 = 32 zero bytes, g_i = blake2b(g_(i-1) + leg_i)      (a leg: 111 bytes, as a position's)

so that every script that is shown a position's fixed part as its hash serves a position as it is
(KpfTOpen, KpfTAdd, KpfTBoth, KpfStmtState and what applies, disputes or ends a statement).

## The trace

A withdrawal on a position (kind 2 of KpfStmtState) is stated with a trace, a row of 112 bytes a leg:

    a_i    the price stated for leg i
    G_i    A's gain over the legs 1..i at the prices stated
    WA_i   the worth side A is asked the maintenance of: the futures legs', and the underlyings' of
           the options A wrote
    WB_i   the same of side B
    EA_i   what side A keeps whole beside its maintenance: what the options it holds were counted
           at (it cannot lose more than that by them, and does not withdraw it before it
           exercises)
    EB_i   the same of side B
    g_i    the chain of the legs up to i                          h_i    the same chain with each
                                                                  entry at its a

What it states is the side, the amount and the leg left out (0: none), 8 bytes each, then the rows:
shown whole when it is stated, as every statement is, so that whoever watches has the trace. A
liquidation (kind 3) is stated the same way: skip is the leg that closes in the position (the
second chain passes it by), amount the liquidator's fee. Nobody computes the whole: a dispute names
one point of the trace (KpfStmtDisputePoint), and the answer is of that point alone:

    point 2i - 1   row i follows from row i - 1 and the leg (KpfStmtAnswerRow)
    point 2i       the price of row i is within the tolerance of the committee's (KpfStmtAnswerPrice,
                   one citation)
    point 0        the last row is the position's, and the statement keeps its kind's rule
                   (KpfStmtAnswerWithdraw for a withdrawal, KpfStmtAnswerClose for a liquidation)

## A leg and an option

A leg is a futures leg or an option on its market, said in its direction's place: 1, A is long; 3 to
6 in the last three bits of a number from 3 on, an option whose strike stands above those bits (3 a
call A holds, 4 a call A wrote, 5 a put A holds, 6 a put A wrote); anything else, A is short. An
option's entry is the price it was last counted at: its row adds to A's gain what the option is
worth if exercised at the price stated less what it was worth at its entry (the other way where A
wrote it); its underlying's worth is added to the worth of whoever wrote it alone, and what it is
worth exercised at the price stated to what its holder keeps whole. So a withdrawal moves an option's gain
as it moves a futures leg's, once; the maintenance of the underlying covers whoever wrote it (an
option moves by no more than its underlying); and its holder is asked no maintenance for it.

## The answer of a point

The text above `ends`, in each of KpfStmtAnswerRow, KpfStmtAnswerPrice, KpfStmtAnswerWithdraw and KpfStmtAnswerClose.

The answer of a point. The point is right (1), by anyone's answer: the statement stands again (its
dispute period begins again; another point of it may be disputed until the last time to dispute; it
is not held to its time again), and the disputer's bond is lost: a quarter to the stater (the last
output), a quarter to whoever answered (the one before), half to this script's copy (a stater that
answers its own other key's dispute loses half a bond a round: docs 14.1). The point is wrong (0):
the position again, the disputer's bond back (the output before the last) and half of the stater's
to whoever answered (the last). The other half of the bond lost stays in this script's copy.

Above the quarter's test (`bond / 4 >= 10000000`): "(Two outputs of less than this fit in no
transaction: where a quarter is no payable amount the stater has half, in one output, and nobody is
paid for the answer. Review 50, F77; 0.1 KAS: docs 17.8h, X1.)"

## Standing again

The text above `LATE_AGAIN`: the max delay of a statement that stands again after a point of it was
answered right: it was held to its time when it was disputed, and is not held to it again.

The text above the `again` of the answers: "(A statement that stands again keeps its max delay,
beside the mark that it does: the last time to dispute it is counted from its time by it.)"

## KpfStmtDisputePoint

The header said: KpfStmtDisputePoint: anyone disputes one point of a stated withdrawal on a position, with a bond as
large as the stater's. A point nobody answers within the dispute period lapses: the position again,
and both bonds back; but of an entry (kind 6) and of a withdrawal (kind 5) the stater's bond is lost to
the disputer: their prices are the stater's to show.

The text above the stater's loss in `lapse`: "A point of an entry, or of a withdrawal, that nobody
answered: the prices of a leg that enters, and of a reserve's rows where it withdraws, are the stater's
to show (a market nobody prices would else let a leg in at any price, or count a row as equity at
any price, for a bond that comes back: reviews 38 and 45). The statement is ended; the disputer has
its bond and half of the stater's, and the other half stays in this script's copy."

Step 1 (`docs/DESIGN-STEP1-HARDENING.md`; `DESIGN-COMMITTEE-LIMITS.md` K1, K2; the last reading, Z8):
the other half is BURNED, not kept in the copy. The copy's half was swept to the fee pool and paid to
the committee's members by weight, so a silence of the members paid them; and a half left to no output
is the fee of whoever sends the lapse. `lapse` now asks, of kinds 5 and up but 10: the disputer's bond
and half of the stater's at the last output (`m`), the other half at the output before it (`m - 1`) to
the burn script (P2SH of `OP_RETURN`, the `BURN` of `KpfCommittee`, `KpfExit` and `KpfStake`), and what a
ledger note would have held back to the stater at `m - 2`. The copy gains the operation's fee alone. The half
burned is 0.1 KAS at the least (a bond of these kinds is 0.2 KAS at the least), so no dust rule is needed.

Of a statement that legs close (kind 8) or that a leg is marked (kind 13) the bond has in it 5 KAS
(`NOTE_BACK`) that the statement's ledger note would have held for its user
(docs/ARCHITECTURE-CLEARING.md, 15.21). They are no part of what an unanswered point costs: `lapse`
pays them back to the stater, at the output two before the disputer's (before the burn), and the
halves are of the rest.
A statement that was right loses, where nobody answers, what it lost before.

The text above `kind >= 5 && kind != 10` in `lapse`: "(An entry of the new form, kind 10, is two
parties' trade: a price of it that nobody answers ends it at nobody's cost, both bonds back. With a
committee that answers, whoever wants it to stand answers.)"

The text above `dismiss`: "A dispute that landed after the last time to dispute (the statement's
time, its max delay and a dispute period; a script cannot hold a transaction to "no later than", so
the landing is read here): anyone dismisses it at once. The statement stands again; the disputer's
bond is lost, a quarter to the stater (the last output), a quarter to whoever dismissed it (the one
before), half to this script's copy."

Review T31-5: the half the copy kept is BURNED, as a lapse's is since step 1. `dismiss` asks the
stater's part at the last output (`m`), the burn script (`BURN`) at the one before (`m - 1`) of the
rest of the bond, and whoever dismissed it at `m - 2` where a quarter is 0.1 KAS or more. The copy
gains its fee alone (2,716 to 2,763 bytes, with `KpfStmtVoid`'s change below).

## KpfStmtVoid

A statement that landed before its time or more than its max delay after it is ended by anyone: the
object again, holding the bond less. The stake (the bond less what its ledger note would have held,
`NOTE_BACK` in kinds 8 and 13, which is no price of being late) is lost:

- whoever ends it is paid half of what is lost, rounded down, at the last output (`m`);
- the burn script is paid the rest (its odd sompi) at the output before (`m - 1`), where half is above
  nothing;
- the stater is paid the bond less what is lost at `m - 2`, where that is above nothing.

**A late statement on a bilateral position gives most of its bond back**, where it landed at
its time or after (late, not ahead) and no more than twice its max delay and two dispute periods after it:
before the time its stater may state again, which `KpfBiState` wrote into the position the statement
binds. The script tells the form by what it is shown. A statement of kinds 2 to 4 is ended with the
position it binds shown, bytes whose hash is the statement's `position`, and whoever ends it must show
them, so it cannot hide the form to take half. Shown in 216 bytes (`BI_SHOWN`: the push of the fixed part's
hash and a moving part of 183 bytes) it is a bilateral position. `KpfStmtState` states kinds 2 to 4 on 138
bytes alone (171 shown), and no other script writes those kinds. A stater cannot show 216 bytes for
another form's position: the hash of a string of another length. Of any other kind nothing shown is
read. In this case nothing is burned and the stake is shared:

- whoever ends it is paid `ENDER_PAY`, 0.1 KAS, or the whole stake where it is less, at `m`;
- the side that did not state has a quarter (`SIDE_CUT`) of what is left of the stake, rounded down, in
  its margin: the position is written again with that margin raised and holding that much more (the
  object's output is what it held less the bond and plus the quarter), everything else of it as shown.
  No output of its own is written. Its margin is read from what is shown, A's at 100..108 and B's at
  109..117 (`A_MARGIN_AT`, `B_MARGIN_AT`: the moving part's 67 and 76 after the 33 bytes of the fixed
  part's push), and where the quarter would take it past `MARGIN_MAX` it is raised to `MARGIN_MAX` and
  what it cannot take is the stater's;
- the stater is paid the rest of the bond (the odd sompi of the quarter with it) at `m - 1`, where that is
  above nothing.

The other side is told from the stater by the keys shown: A's at 34..66 and B's at 67..99 (`A_KEY_AT`,
`B_KEY_AT`: after the fixed part's push and each key's push byte). The stater is side A's key or side B's,
and the other's margin is raised; a stater that is neither is refused, which no statement of `KpfBiState`
is (it holds the stater to the side's key). The margin raised breaks nothing that reads the position after:
the note of an offered side hashes the position with both margins zeroed, so a note stands; the prices
promised, the counter margins, the cooldowns and the position cooldown are as shown; the pot is what the
position holds, as before; a later statement's bond is of the lesser margin and may rise with it; and every
later end, withdrawal and liquidation reads the margin as it now is (tested at the engine).

What is forfeited goes to the party the fault inconvenienced, never to one that can cause it. The other
side's position was held while the late statement stood, and it cannot make the stater late: it delays no
block, and a statement of its own on the position spends the same output, so that the stater's statement
fails to land at all, which costs the stater nothing. Burning it would take coins out of circulation for a
fault that is often a node's queue. Paying it as a miner's fee is unsound: a stater that mines takes it
back, and no opcode reads a fee. A quarter and not a tenth: a side late on purpose against its own
liquidation loses the quarter, which passes what 10 to 20 seconds of delay are worth to it at a bond rate of
10 % (`docs/DESIGN-STEP3-OFFERED.md`, the section of the rule). In its margin and not in an output: an
output of 0.01 to 0.2 KAS weighs 50,000 to 1,000,000 grams of storage mass and made the void dearer than
what it pays. The ender's pay is fixed, so that a stranger ends any late statement at the relay floor; the
tool folds it into the ender's change where the ender funds the void. The other cases still burn half the
stake; they are for step 4's paper.

Why the bilateral form alone, and only late. A statement of the tool is never ahead: its transaction
carries a lock time of its `t0`. One ahead is the stater's own doing, voidable at once, and its price is
the header's second reason: a stater could else state a time ahead, end it by a key of its own, and keep
the object out of everybody's hands for two fees; so it keeps the whole stake. A statement that a node's
queue made late is honest (live run 35, its first note: a right close lost 2.17 KAS). On a bilateral
position its stater's time is written at `t0` and twice the statement's life, and the void keeps it, so a
side is late on purpose and paid back at most once in that time (2,700 DAA at the testnet's terms, beside
one more where the first landed at the edge of its window). The window keeps a side whose time is far
behind the chain from being late again and again at once. A reserve-backed position and a reserve write
no such time, and a reserve is called by anyone: they keep the whole stake.

No output of a late bilateral void is below 0.075 KAS (the stater's, at the least bond of 0.2 KAS), so
the builders top up nothing a script's least bond writes; below `VIABLE_OUTPUT_MIN` (a bond of a few sompi
made by hand) they top up to it. The copy gains its fee alone, by `goesOn`.

History: review T31-5 burned the half the copy kept for the pool (795 to 855 bytes). On 3 December 2026 a
late statement on a bilateral position is given nine tenths back, and the position shown (855 to 940
bytes); the same day its twentieth that is not the ender's is paid to the other side and not burned (940
to 1,000 bytes). After review T35 the same day: 0.1 KAS to whoever ends it, a quarter of the rest to the
other side's margin in the position written again, the rest to the stater, no small output (1,000 to 1,145
bytes; `docs/DESIGN-STEP3-OFFERED.md`, "A statement that lands late on a bilateral position gives most of
its bond back").

## KpfStmtAnswerRow

The header said: the answer of a point 2i - 1. Row i is right when, for the leg the trace has there,
its price is above zero and within the market's limit, its sums are the sums before with the leg's
gain and worth at that price, and its second chain is the one before with the leg at that entry (or
the one before as it is, where the statement leaves that leg out). A point beyond the trace, odd or
even, is of nothing: it is answered right here, without a leg, and its disputer loses its bond.

## KpfStmtAnswerPrice

The header said: the answer of a point 2i. The price of row i is right when it is within the
position's tolerance g of the committee's price for the leg's market at the statement's time, which
is read in a citation: at place 1 of `who` stands a copy of KpfPriceCite spent by `cite` (held to its
script and to that entry by the head of its signature script).

The text above the citation's checks: "The committee's price: input u is a copy of KpfPriceCite spent by
`cite` for the leg's committee and market and the statement's time (the head of its signature
script: the chain block, the committee, the market, the time, the price, the spread, the note's
writer)."

## KpfStmtAnswerWithdraw

The header said: the answer of the point 0. The end is right when the last row's chain is the
position's legs', the stater is the side's key, the amount is not below zero, no margin falls below
zero once A's gain at the prices stated has moved to it, the side keeps its withdrawal floor there (the
maintenance of the worth it is asked it of and the tolerance g of it, since the prices are only near
the committee's, and what the options it holds were counted at; or what the other party asked of it,
where that is more; or all it is owed, where that is less), and `outs` is exactly that: the position
with the entries at the prices stated and those margins, holding the amount less, and the amount to
the stater.

## KpfStmtAnswerClose

The header said: the answer of the point 0 of a liquidation (kind 3) and of a leg that
closes by its party's own statement (kind 4: no fee; the stater is the side's key; the side stands
at its maintenance at any price within the tolerance, or the other party below its own). On a
reserve-backed position the outputs carry the ledger note that the leg left, and the ledger note of what A is owed where
the entries at the prices stated leave it more than the pot: less twice the tolerance of the legs'
worth, which prices that are only near the committee's could have made.

For kind 3: Anyone states that `side` stands below its maintenance at the prices stated and that
the leg `skip` is closed, for a fee. The end is right when the last row's chain is the
position's legs', `skip` is one of them, and, the entries standing at the prices stated (A's gain
there moved to A's margin, neither margin below zero nor above the pot):

- the side's margin is below the maintenance of the worth it is asked it of, counted at the
  maintenance rate less the tolerance g (the prices are only near the committee's: the side is
  below at any price within it), and what the options it holds were counted at;
- the fee is the liquidation rate of the worth of the leg that closes, or all the side's margin
  where that is less;
- `outs` is exactly that: the position without that leg, the other entries at the prices stated, the
  side's margin the fee less, holding the fee less; and the fee to the stater (where there is one).

A liquidation takes one leg: whoever liquidates states the next once this one is applied, while the side
is still below.

The text above the reserve's share (`band`): "What the reserve is asked to pay is what is owed at any
price within the tolerance. The prices of a statement are only near the committee's, where a leg
entered and here: of the legs' worth, twice the tolerance can be owed to the prices alone, to
whoever enters at the one end and leaves at the other (review 40, F65). It is not asked of the
reserve. (A futures leg is in both sides' worth: counted twice.)"
