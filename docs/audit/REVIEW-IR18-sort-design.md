# Review IR18: the sort on the live forms, the design (8 December 2026)

**Scope.** `docs/DESIGN-SORT-LIVE.md` at `2f25aec` (written at `d76727a`, branch `par/sort`), a design on paper. Read
against it: the 183 form's merge, net, hand-over and state scripts (`KpfBiMerge`, `KpfBiNet`, `KpfBiHandOver`,
`KpfBiState`), its ends (`KpfBiAnswerClose`, `KpfBiAnswerWithdraw`, `KpfStmtAnswerRow`), the match (`KpfOrderMatch`);
the 249 form's layout, reserve rows, ledger and notes of kind 33 (`docs/spec/forms.md`), its payers
(`KpfResApplyLeftBilateral`, `KpfResApplyLeftManyBilateral`), `KpfResTakeLeg` (the rest), `KpfBiAnswerRowHoldingFee`
(how a fee accrues); the manifests' sizes and the scripts' spec pages for stacks; the ticket's binding and the
partial carried on chain (`docs/DESIGN-EXIT-ONE.md` 2.2, "As built", "the exit's leftovers"); parts
(`docs/DESIGN-PORTS-LIVE.md`, "As built, parts on the 183 form (P1)") and review IR16; `docs/DESIGN-BILATERAL.md` 6 and
`docs/DESIGN-BILATERAL-REST.md` 4.3 with its review (R5); reviews T32 and IR11 where the page leans on them.
Nothing compiled, run or sent to a node; no script, source or test changed. `docs/PRINCIPLES.md` holds over this page.

Marks: **(c)** computed here with `node` (BigInt where sompi matter) from the page's reference terms (maintenance 5 %,
tolerance 0.5 %, liquidation fee 0.5 %, max delay 100 DAA, dispute period 600 DAA, the least payment `PAY_MIN` 0.1 KAS);
**(m)** read from the file named; **(e)** estimated. Words as the page's: **K** the middle, **X** the stayer kept whole
(position P), **Y** the stayer struck again or split (position Q, the larger), **R** what X and Y hold after, **Q'** the
rest of Q; `u`, `diff`, (i), (ii) as its 2.1 and 2.2.

## What to change in the design

1. **A least for every piece** (IR18-1). Refuse an out where a side's margin in R or Q' is below a least (1 KAS, the 249
   form's `BEHIND_LEAST`, is the natural one), unless that side signs; and write the guarantee as it is: each stayer due
   no less at every price **less what the least-payment rule moves**, under 0.1 KAS a position (0.2 for the split
   stayer). Without it K splits a stayer into pieces whose dues are paid to the other side at every end.
2. **No out takes a reserve's two lines while that reserve is called** (IR18-2). Where K is behind one reserve in both
   positions, show that reserve (as `KpfBiHandOverBehind` shows its own) and refuse a called one; or let a K behind leave
   by marks and closes only. Strike "as a net's" in 5.4: a net sets off two sides' own claims, an out sets one stayer's
   claim on the reserve against another stayer's debt to it.
3. **S2 as written gives K's limit to whoever holds the note** (IR18-3). Build it only with a bound a script can read (a
   cited committee price at a grid time within the max delay, at which both of K's lines stand above their lines), or
   let the Executor propose and K's loop sign at the time of sending. K's loop kills every signed out that has not
   landed within a round (IR12-7's carrier), in S1 too.
4. **Four copies of `KpfBiOut`** (IR18-4), as the exits have, the loop re-signing an out that lost its copy; and count
   4.3's time by copies, merges and nets included.
5. **The model in the repository, and margins back split** (IR18-5): what withdrawals free (built today, no out) and
   what outs free, each said; the fill generator, the asks and when withdrawals happen said.
6. **Count what the stayers pay** (IR18-6): after withdrawals first a middle's own time is odd, so the merges that
   follow are its counterparties' to sign; withdrawals first end both stayers' tickets; a split asks a new ticket; the
   kept stayer's ticket ends at the next merge of R.
7. **The out checks R's leg against its bound** (IR18-7), one line as `KpfBiNet` has it, since R carries the smaller
   position's leg with no odd time to mark a lie in it.
8. **Say that an out takes K out of a liquidation of either of its lines** (IR18-8), not only X's: IR16-1's hole in a
   price-free form, bounded by the liquidation fee.
9. **The small items of IR18-9**: R's and Q''s position cooldown written as a merge writes it; K's pay below the least
   payment; Q''s mark its own; a dead offered side spent by the stayer's loop; one sompi of asks.

**What holds.** The rule is right, and it is the exact one. Re-derived: a stayer's due is `clamp(own margin + gain, 0,
pot)`; striking Y again moves its margin by exactly the change in its gain, so its own line is the same at every price
to the sompi; then X and Y are due no less at every price exactly where the pot each faces is no smaller, which is
(i) and (ii). K is never paid above its lines' worth: where K's line is above its pot in one position (its
counterparty bust), (i) or (ii) makes it below nothing in the other by at least as much. In a model of the page's own
draws (positions of 1 to 100 units at 10, entries within 1 %, margins 5 to 20 %, prices within 40 %), 26,069 outs of
100,000 pass, and at 41 prices each (1,068,829 checks) no stayer is due less and K is never paid more, the split
stayer within two sompi, **as long as the least-payment rule is left out** (c). The 249 cells are drawn where a script
can and cannot hold the guarantee, a side behind is never struck again, and K's pieces leave its reserve by a note that
asks nothing. The findings are what the rule does not cover: the least payment, the reserve under a call, the
standing note, the one copy, and the model's numbers.

## Summary

| | Severity | One line |
|---|---|---|
| IR18-1 | medium | The split's size is K's choice and has no least. A piece whose stayer is due below 0.1 KAS is paid to the other side at every end (`KpfBiAnswerClose.sil` 349-358). K peels 0.0999 units off a stayer's 100 once a minute into a position facing a fresh key of its own, which takes the stayer's 0.0999 KAS at its close: about what the three operations cost, so the attacker pays nothing net; the stayer loses 6 KAS an hour of a 100-KAS margin, and a ticket and a new position a minute. Even unforced, the "to the sompi" guarantee fails by up to 0.0985 KAS for X and 0.149 for the split stayer (c) |
| IR18-2 | medium | With K behind one reserve in both lines, an out under a call pays the stayer the reserve owes in full, out of the other stayer's margin, ahead of the call's claimants. 10 units at 10, price 11, a call paying claims half: Y paid 20 instead of 15, the claimants 5 KAS poorer; K and X lose nothing (c). The page sends the note "by the payer's call path, as a net's" |
| IR18-3 | medium | S2's standing note is K's limit in each line, given to whoever sends the out at the moment K's line is past its margin: 3.2's book, K paid 20 for lines worth 25. The stayer facing that line earns more by waiting for the bust and sending the out (5 KAS) than by liquidating K at the line (0.53 KAS). A signed out carried on chain is the same option in S1 until something it spends moves |
| IR18-4 | low | One copy: every out of a library spends it, and K's signature covers its outpoint, so any out that lands first kills every other signed out and every carried proposal. 4.3's sort (16,600 outs over 50 markets, each K signing after the out before it) takes 14 to 23 hours, not 15 to 30 minutes |
| IR18-5 | low | The model is not reproducible from the page, and its 43 % is mostly withdrawals. One reading: 501 → 333 positions a market, 4 to 6 of 40 still both ways (the page: none), 47 to 49 % of margins back of which outs give 13 to 21 points; withdrawals alone, no out, give 49 to 56 % (c) |
| IR18-6 | low | After withdrawals first, K's time is odd in both positions for good (IR11-9): K's key alone merges or nets none of what it withdrew from. Withdrawals end both stayers' tickets ((D)) and a split needs a new one: where stops are kept, about 756 renewals and 318 new tickets a market (59 KAS, 318 KAS of ticket coins) against the 37.6 KAS the 202 fewer positions save. X's "kept" ticket ends at R's next merge |
| IR18-7 | low | The odd time no longer marks a lied leg: R carries the smaller position's leg with Y's time at K's letter. After two undisputed lies of K's (one against X, one against Y), R's leg can be out of its bound with both times even, and a merge by nobody takes it into X's and Y's honest positions (T32's "Sizes" rests on the odd time) |
| IR18-8 | low | K below its line in one position may not close that position alone, and its counterparty would liquidate it for the fee; the out lets K leave that line at its straight worth. IR16-1's hole, price-free: at most the fee, 0.5 % of the notional |
| IR18-9 | low | R's cooldown "the later of P's and Q's" gives a stranger an unheld merge of R at once; K's pay below 0.1 KAS is not said (no end pays an output below it); Q''s mark should be Q's; X's dead offered side comes back if K returns at its letter (IR12-9); the split stayer's asks sum one sompi above its ask |

---

## IR18-1 (medium): the split has no least, and the least payment is not in the guarantee

**Path.**

1. **The least payment.** Every end of a 183 position adds a side's due below `PAY_MIN` (0.1 KAS) to the other side's
   (`KpfBiAnswerClose.sil` 349-358; `KpfBiNet.sil` 274-281). A plain output below it weighs over 10^5 grams.
2. **The split.** `u = min(n_P, n_Q)`, and the larger is divided by `u / n_Q` (2.1, 2.3). Nothing bounds `u` or the
   pieces' margins from below: the refusals of 2.6 hold margins and K's pay to "not below nothing". The match holds a
   new position's pot to `NOTE_MIN` (0.2 KAS) and each order to its own least fill (`KpfOrderMatch.sil` 181-182, 226);
   an out holds the stayer's piece to neither. The 249 form asks 1 KAS for each side behind; the 183 form, nothing.
3. **Who chooses `u`.** K, by the size of the position P it opens against a key of its own. Q' is a new output and
   rests a minute (2.6), so one split a minute a position of Y's.

**The attack** (c; scale 10^8, the reference terms). Q: Y long 100 units at 10 against K, Y 100 KAS, K 60. Each minute
K opens P_i, long 0.0999 units at 10 against a fresh key X_i: K's margin 0.04995 KAS (X_i asks the maintenance, rounded
up), X_i's 10 KAS (so that R's output weighs little). (i): Y's piece 0.0999 ≥ 0.04995; (ii): 10 ≥ K's piece 0.05994;
the out passes. R_i: Y long 0.0999 units against X_i, Y's margin 0.0999 KAS.

| Price at R_i's end | Y's equity in R_i | Y paid | X_i paid |
|---|---|---|---|
| 9.90 | 0.08991 | 0 | 10.0999 |
| 10.00 | 0.09990 | 0 | 10.0999 |
| 10.001 | 0.09999990 | 0 | 10.0999 |
| 10.01 | 0.10089900 | 0.1009 | 9.9990 |

X_i closes R_i at any grid time the price stands at or below 10.001 (it stands far above its own line), and Y's own
close there pays Y nothing either. Each piece faces another key, so Y merges none of them. Per piece the attacker pays,
by the page's own figures, a match of its two keys (0.06), the out (0.02) and X_i's close (0.0196): 0.0996 KAS, and
takes 0.0999. Y loses 0.0999 KAS a minute (5.99 KAS and 59.94 KAS of notional an hour; 1,001 outs split all of Q), its
ticket on Q each minute (0.0434 to replace) and, if it keeps a stop on each piece, 0.0834 and 1 KAS of ticket coins a
piece. Its only defences are an addition to Q each minute (an addition re-lands Q, so the rest starts again) or closing
Q.

**Unforced.** The same rule moves value in ordinary outs near a stayer's bust. In the model of "What holds" with the
least payment put in: X due less in 1,254 of the 1,068,829 checks (up to 0.0985 KAS), the split stayer in 2,156 (up to
0.149: both pieces below 0.1 where the whole was above), K paid above its lines' worth in 1,798 (up to 0.0989) (c).
Bounded, but the page says "to the sompi, at every price" (0.1, 2.1) and "never" (7.4).

**Correction.** A least for every piece: each side's margin in R and in Q' at least 1 KAS (the 249 form's least; a
due below 0.1 KAS then needs a move past nine tenths of that margin), unless that side signs. It also bounds an honest
sort's splits (318 of 332 outs a market split in 4.3). Say the guarantee as it is: no less at every price, less what
the least-payment rule moves, under 0.1 KAS a position and 0.2 for the split stayer. Tests (`sort_engine.rs`): a
piece a sompi below the least refused unsigned and passed signed; the 10,000 random outs at 41 prices with the least
payment in, each stayer's shortfall below 0.1 KAS a position. Run with
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test sort_engine`.

## IR18-2 (medium): under a call, an out pays one stayer ahead of the reserve's claimants

**Path.** 2.5: K behind one reserve in both positions, X and Y in the position, R of 183 bytes; K, X and Y sign; K's
pieces leave by a note of kind 33 that asks nothing and holds K's pay. 5.4: "K's note to a called reserve is taken by
the payer's call path, as a net's." The payers apply a note that asks nothing whether the reserve is called or not
(`KpfResApplyLeftManyBilateral.sil` 1-17, 250-315): nothing paid, nothing claimed, the legs and floors off, the coins in.
While called, every note that asks the reserve is a claim paid its share (`docs/spec/forms.md`, "A call of such a
reserve"), and anyone closes its positions one by one.

At any price, one of K's two lines is owed by its stayer (an asset of the reserve, paid whole from that stayer's margin)
and the other owes its stayer (a claim on the reserve, paid its share). The out replaces both by their difference,
`diff`. The stayer the reserve owes is then paid in full by the other stayer's margin: a three-party set-off. A net is
a set-off of the same two sides' own claims in one position; this is not.

**Numbers** (c; a call that pays its claims half, for the example: the rule pays by floors). P: K long 10 at 10 behind
the reserve, X short in the position with 10 KAS; Q: K short 10 at 10 behind it, Y long with 10 KAS; price 11.

| | X | Y | The reserve's other claimants |
|---|---|---|---|
| closed by the call | 0 (its 10 KAS into the reserve) | 10 + 5 (its claim of 10 paid half) = 15 | +10 in, 5 out |
| after the out (K, X, Y sign) | 0 | 20 (from X's margin) | nothing in, nothing out: **5 KAS less** |

X is indifferent and signs for a tip; K's reserve is called and K has nothing left in it to lose. Each pair of K's
lines so moved takes `(1 - share) x` the reserve's debt on it from the claimants. The rest (600 DAA) is no obstacle: the
positions of a called reserve stand until someone closes them.

**Correction.** In S3, where K is behind one reserve in both positions, the out shows that reserve (its 750 bytes, as
`KpfBiHandOverBehind` does, written again as it was) and refuses a called one; the cost is a spend of the reserve, which
the page's "no reserve is spent" gives up for this cell, and the takes' quiet (20 DAA) starts again, as at any spend
by its owner. Or K behind in both leaves by marks and closes only. The founder decides whether an uncalled reserve near
a call may still shed pairs: no script can tell without a price. Strike "as a net's". Where K is behind in one line
only, the out moves K's margin from the other position into the reserve and K pays the stayer's preference itself: no
finding there.

## IR18-3 (medium): the standing note (S2) gives K's limit to whoever sends the out

**Path.** 3.2: an out by nobody pays K its straight worth, `m_KP + m_KQ + diff`, where one of its lines may be past its
margin; K then pays that line's loss beyond its margin out of the other line's gain, the limit principle 8 lets it keep.
The page answers with K's signature. S2 (section 6, 8, question 8) replaces the signature by "a note of tag 31 by K (`to`
a sort mark, the group and a fee), shown and spent in place of K's signature", so that "an Executor sorts a K that is
away". Nothing in the note bounds when the out is sent, and no script can bound the present from above (review IR11-1).

**Numbers** (c; 3.2's book). K long 10 at 10 against X (X 30, K 10) and short 10 at 10 against Y (Y 10, K 10). Y
liquidates K's short line from about 10.53 (K's due below 4.5 % of the notional), for a fee of about 0.53 KAS. Holding
K's note, Y does better to wait: at 11.5 K's lines are worth 25 together and the out pays K 20; Y, due 20 in Q (5 short
of its gain), is due 25 in R. Y gains 5 KAS by the bust where the liquidation gave it 0.53; K loses 5. Anyone Y pays
sends it. X is untouched. A K that withdrew to its floor (5.5 %) is past its margin after a move of 5.5 %.

**The same in S1.** A proposal K signs (4.4: "it signs a proposal that names a tip to the proposer ... the partial
carried on chain") needs no other signature on the 183 form: it is a complete transaction, public in its carrier's
payload, valid until P, Q, the copy or K's coin is spent. Whoever holds it sends it when it pays the stayer most.

**Correction.** S2 only with a bound a script reads: the out under the note cites the committee's price at a grid
time within the max delay (`KpfPriceCite`: the committee's signed price, as a dispute cites it), and both of K's lines
stand above their lines there, the tolerance counted against K; that is a price read, which section 9 drops, and its
bytes are S2's to count. Otherwise "the Executor sorts" means that the Executor proposes and K's loop signs at the
time of sending, with K online. In S1 and after: K's loop signs an out only to send it, spends the coin an unsent out
spends within a round (IR12-7's carrier), and the tool says that a signed out is an option on K's limit until then.

## IR18-4 (low): one copy, and K's signature covers it

**Path.** Section 6: "one copy each (an out has no deadline, so no four copies)", the reasoning of the applies, voids and
answers (`docs/DESIGN-EXIT-ONE.md` 2.9: "a queue there delays coins and nothing else"). Those are signed by nobody. An
out is signed by K (and on the 249 form by stayers) over the whole transaction (`SIGHASH_ALL`, as `KpfBiMerge.sil` 91-96),
which covers the copy's outpoint. Every out of the library spends the one copy.

**What follows.** Any out that lands first kills every other signed out of the library, and every proposal carried on
chain (whose carrier the founder's no-relay rule makes the only path) dies within a block of another out. K's loop
must be online to sign again at each lost race; a stayer's loop on the 249 form too. 4.3's market sorts 332 outs, 705
merges and 404 nets a market: over 50 markets 16,600 outs, 35,250 merges and 20,200 nets, each script on one copy. The
merges and nets, signed by nobody, chain one a block at best (about an hour for the merges at ten blocks a second); the
outs cannot chain, since each K signs only after the out before it is known: at the 3 to 5 s an operation of LIVE-34 to
-36 (m), 14 to 23 hours, not "15 to 30 minutes" (11).

**Correction.** Four copies of `KpfBiOut` by `library copy`, as `KpfBiStateBehind`, `KpfBiStateLegsBehind` and
`KpfOfferPlaceBilateral` have (21 KAS at 7 a copy); the loop builds on a copy no other out of its own is using and signs
again on a loss; 4.3's time counted by copies, the merges' and nets' included (they keep one each).

## IR18-5 (low): the model's numbers cannot be rebuilt, and its 43 % is mostly withdrawals

**What the page gives** (4.3): 50 markets of 40, four quoting both ways at 5.5 to 6 %, the rest 6 to 20 % leaning nine
fills to one, 1,000 fills each; merges and nets as one step a pair; outs as 2.1; withdrawals first where K fails, to
5.5 %, the entries one. Its arithmetic is consistent (24,167 / 50 = 483; 14,046 / 50 = 281; 1 - 64,122 / 112,555 =
43 %; the costs 6.6 + 2.1 + 1.9 + 8.6 = 19.2 KAS, 19.2 / 202 = 0.095). What it does not give: how a fill chooses its two
sides and how often a quoter is one of them; the units; the asks (the burdens of 2.2 refuse an out wherever a stayer
asked more than K asked of the other); when a middle withdraws (once, or each round) and at what price; whether the
margins a net leaves in a position count as back.

**One reading** (c). Each fill: a long side drawn by weight (0.9 for a participant leaning long, 0.1 leaning short,
0.5 w for a quoter) and a short side the same way among the others; units 1 to 100; entry within 1 % of 10; each side's
margin its own rate, drawn once a participant; asks the maintenance (the tool's default). A middle withdraws once,
where more than half its pairs fail, to 5.5 % at 10, each stayer's margin moved by its gain to 10. One out a position a
round, equal units first, then the largest; merges and nets after each round; stop when a round does nothing.

| w | After merges and nets | After the sort | Both ways after (of 40) | Margins back | of which outs | Withdrawals alone |
|---|---|---|---|---|---|---|
| 1 | 501 | 333 | 5.9 | 49.1 % | 12.8 points | 56.1 % |
| 3 | 465 | 315 | 5.1 | 47.2 % | 17.6 | 53.4 % |
| 10 | 314 | 238 | 4.0 | 46.5 % | 21.2 | 49.0 % |

Without withdrawals first: 392, 361, 262 positions, 30, 27, 21 of 40 both ways, 10 to 19 % back. The page's 483 and
281 are within this range; its "nobody both ways" is not (here 200 to 300 of the 2,000 stay both ways, where (i) or
(ii) still fails after K's withdrawal). And "withdrawals alone" (each participant both ways withdraws its positions to
its floor; built today) frees as much as the sort or more: the sort's own share of the margins is its outs', 13 to 21
points.

**Correction.** Put the model in the repository (a test of `kpf-protocol`, or a script with its seed), say the choices
above, and split "margins back" into withdrawals and outs. Keep the case for the sort where it stands: fewer positions
watched and closed, K's floors on the re-paired units back, and K no longer exposed to a liquidation fee on two lean
lines.

## IR18-6 (low): what the sort leaves to the stayers

- **Merges after withdrawals first.** A withdrawal writes its stater's time odd (`docs/spec/forms.md`, "A bilateral
  position"; review IR11-9: for good). `KpfBiMerge` and `KpfBiNet` by one key alone take only positions where that key's
  own time is even (`KpfBiMerge.sil` 214-225; `KpfBiNet.sil` 240-249). After K's withdrawals, K's remaining positions
  (Q' and its others with the same stayer) are merged and netted by the stayer's key or both, never by K's job `sort`
  alone. 4.2 step 1 says "else by the side whose time is even"; 4.3 counts its 705 merges and 404 nets a market as done.
- **Tickets.** K's withdrawals first end both stayers' tickets ((D), `docs/DESIGN-EXIT-ONE.md` 2.2; 5.1's last row), and
  the out after them ends Y's again where it splits; the split's piece is a new position, a new ticket (0.0834 and 1 KAS
  of ticket coins). Where stops are kept, 4.3's market asks of its stayers about 438 + 318 = 756 renewals (32.8 KAS at
  0.0434) and 318 new tickets (26.5 KAS and 318 KAS of coins) a market, against the 37.6 KAS the 202 fewer positions save
  at 0.186 (4.4). And X's ticket "stands" (5.1, 7.3) only until the sort's next round merges R with X's and Y's other
  position (4.2 step 4), which ends it; two outs through keys of an attacker's own make such a pair, so "X's ticket it
  cannot end at all" (7.3) does not hold either.

**Correction.** Count both in 4.3 and 4.4: the merges that need the stayers, and the stayers' ticket fees and coins.

## IR18-7 (low): R's leg carries no mark of a lie

**Path.** `KpfBiMerge` and `KpfBiNet` check no leg's bound: "every leg was written by a match or a net within its
bound; a position a lie wrote has its stater's cooldown odd and is merged by both keys alone" (`docs/spec/scripts/
KpfBiMerge.md`, review T32's "Sizes"). The out writes R with the smaller position's leg, X's time and Y's time at K's
letter; K's odd time leaves with K (7.1). An undisputed statement may write any legs (review T29-9).

**Case.** K lies against X in P and against Y in Q, both undisputed, writing a leg size past its bound in each (the
size bound is `n / sc <= MARGIN_MAX / limit - 1`, `KpfOrderMatch.sil` 197). The out reads `quoteAt` at the two entries
only, which fit; R carries the oversized leg with two even times. A merge by nobody then takes R into X's and Y's other
position, for which the bound every answer's arithmetic leans on (`KpfStmtAnswerRow` takes `quoteAt` of each leg at
any price up to the limit) no longer holds. With Q honest, `u <= n_Q` keeps R's size within the bound and the margins
keep its entry near Q's, so two lapses are needed.

**Correction.** One line, as `KpfBiNet.sil` 167: `require(u / sc <= MARGIN_MAX / lim - 1)`, and the entry above
nothing and within the limit; or Y's time written odd in R where K's was odd in P.

## IR18-8 (low): an out takes K out of a liquidation of its own line

A side below its maintenance and the tolerance may not close alone (`KpfBiAnswerClose.sil` 330-337), so that the other
side liquidates it and takes the fee (313-329). K below its line in Q is such a side; the out pays it its straight worth
and Y's fee is gone. Review IR16-1 found the same through a part (medium there: a part also held the position from
liquidation for its life; an out ends K's lines). The page says X's case (5.2: "X loses a fee it might have earned ...
not a due") and not K's own, which is the common one: a K at its floor of 5.5 % is liquidatable on either line after a
move of 1 %, and its loop runs the sort. No script can refuse it without a price. At most the fee: 0.5 % of the
notional, 0.5 KAS on 100. **Correction:** say it for both stayers, and that each stayer's loop liquidates at once (it
races the out).

## IR18-9 (low): small items

- **R's and Q''s position cooldown.** "The later of P's and Q's" (2.6) leaves a fresh pair's R at 0, and a merge or net
  by nobody takes a position with no cooldown at once (`KpfBiMerge.sil` 246-249; T32-9: one unheld respend of a position
  nothing touched). An out touches it. Write the later of both and of each landing and two max delays, as a merge does
  (`KpfBiMerge.sil` 243-251), so a statement restated on R after an out is not killed again within the same seconds.
- **K's pay below the least payment.** A plain output under 0.1 KAS weighs over 10^5 grams; K's pay "not below
  nothing" (2.6) may be 1 sompi. Say where it goes (to the stayer struck again, as an end adds a small due to the other
  side), or refuse it.
- **Q''s mark.** "R and Q' carry `1 + 1000 m`, m 1 where both P and Q carried the mark" (2.6): Q' is Q's rest between
  K and Y and keeps Q's own mark.
- **A dead offered side comes back.** An offered side's note binds both keys and the offering side's own time
  (`docs/spec/forms.md`, "The note of an offered side"); the out keeps X's time. Through two outs by keys of K's own
  (X facing a key Y' of K's, then Y' going out against K), K returns at its letter with the same asks, prices and count,
  and X's offered side from P is live again at its old price (review IR12-9's pattern). X's loop spends a dead offered
  side at once; 5.1 should say so.
- **The asks of the split stayer.** The piece's and the rest's asks are each rounded up: together one sompi above Y's
  ask at the most.

## Checked, no finding

1. **(i) and (ii) are necessary and sufficient.** A stayer's line in the price is its margin plus its gain, the pot
   bounds it above and nothing below; X's line is untouched, Y's moved by `diff` is the same line (`KpfStmtAnswerRow.sil`
   295-297: every gain is the difference of two `quoteAt`). Where (i) fails by δ, X is due up to δ less on the band where
   K's worth in P lies in `[0, δ)`. 2.1's example (31.2 KAS before and after; the piece of 25 units) is right.
2. **K is never paid above its lines' worth** (2.2): an upper clamp in one line forces a lower clamp in the other at
   least as deep, by (i) or (ii); 0 of 1,068,829 checks without the least payment (c).
3. **The split** keeps Y's worth over R and Q' within two sompi of Q's at every price (c), and both pieces cross Y's
   line at one price: a leg's notional does not depend on its entry, so maintenance and liquidation lines are as they
   were, and a larger pot never brings a side nearer its line (`mine` is clamped by the pot, `KpfBiAnswerClose.sil`
   263-279).
4. **Bonds after an out** (review IR16-2's hazard): R's bonds are no lower than P's were (Y's margin is at least K's),
   and the split divides both sides' margins and asks alike; no false close gets cheaper against a whole margin.
5. **Asks and burdens.** Carried as 2.2 says; neither stayer held to more counter margin, but IR18-9's sompi. Asks are
   the maintenance by default (`order place --counter-margin-bps`, 0 unless said), so the burdens pass in the common
   case.
6. **Statements, marks, parts, hand-overs, takings.** Each spends the position or makes it another object; races, the
   first to land stands; a pending mark or part is a statement. The rest is readable as the page says (`tx.daa` against
   `OpTxInputDaaScore`, `KpfResTakeLeg.sil` 188-189).
7. **Tickets** (`hu` = fixed part, the user's time, the reserve): nothing of the counterparty is bound, so X's ticket
   matches R; Y's ends with its fixed part and its raised time; K's die by its key (but IR18-6).
8. **The 249 cells.** A reserve's rows are by market, its floors and ledger are no counterparty's (`docs/spec/forms.md`);
   a side behind kept at its entry leaves them as they were; the many-leg payer takes legs of either direction
   (`KpfResApplyLeftManyBilateral.sil` 169-178) and adds the note's coins; a note asking nothing pays nothing and calls
   nothing; K's equity is unchanged at every price within one reserve, and two reserves are rightly refused (which owns
   `diff` is a price's question); a stayer behind is never struck (that is a mark's apply). A split of a stayer behind
   leaves its floors and gross entered-at a few sompi high until no row keeps a unit (the payers take each piece's off
   rounded down): conservative. The signatures by cell follow the rule of 2.5 without a gap, but IR18-2.
9. **The exposure rule.** No unit enters a reserve; a side behind given a new counterparty keeps its units, entry and
   floor. The rule governs entries (an order's rest in the clear), which an out is not.
10. **Holding fees.** A fee is a number per unit a day, counted in ticks from the leg's clock
    (`KpfBiAnswerRowHoldingFee.sil` 228, 262-272): "one number" is well defined and the clock's settle reads no price.
    S1 refuses legs of 129 bytes by length.
11. **A lie in a position's past** moves entries that the margins check (7.1), but for the leg's bound (IR18-7).
12. **Costs and the genesis.** An output of 11 KAS weighs 3,636 grams; 72 outputs need 6.4 KAS a copy and 78 need 6.93
    (7 KAS stays to 78); a merge's 4,330 bytes at 0.011 KAS is 2.5 grams a byte; R below 2 KAS outweighs the compute
    mass. 2.2's table rebuilt (n = 10 at 10, a fixed spread, 100,000 draws): 20.2, 7.9, 100.0, 99.9 and 0.0 % against the
    page's 20.7, 8.2, 100.0, 99.7 and 0.0; the top-ups 0.779, 1.287 and 8.686 against 0.780, 1.283 and 8.706 (c): within
    half a point; the page does not say on which notional its margins are drawn. 3.2's book: 25 against 20.
13. **Bytes and stacks** (m: manifests and the scripts' spec pages). The plan figures are plausible, the readings low:
    `KpfBiNet` (3,843 bytes, 148 of 244) does less than an out (one position, no split, no second output) and is above
    the 3,100 read for `KpfBiOut`; P1 landed at 1.37 and 1.56 times its reading. Stacks: `KpfBiMerge` 172,
    `KpfBiMergeBehind` 188, `KpfBiMergeHoldingFeeBehind` 197, `KpfOrderMatchBehind` first ran at 242; an out holds two
    moving parts, two legs and about twenty more numbers live, so 200 for `KpfBiOut` has little room and 215 for
    `KpfBiOutBehind` is more likely above 230 than below. S4's "+600 / +2,400" is below what the fee twin of the net
    added (`KpfBiNetHoldingFee` 6,902 bytes, +3,059). Build the split as `KpfBiOutPart` from the start if `KpfBiOut`'s
    first compile passes 200.
14. **Chains and cycles** (2.4) need no other operation, as the page says.

## The founder's ten questions

1. **Every stayer due at least as much at every price; a middle over its stayers withdraws first.** Yes. The pot rule
   is the exact condition (Checked 1, 2), and a top-up is a gift. Say the least payment (IR18-1).
2. **The middle alone signs on the 183 form.** Yes for K: principle 8 has a participant's margin move between its
   positions by its own hand, and a price-free out by nobody takes K's limit (3.2). The stayers unsigned where marked:
   yes for a re-pairing whole; a split only above a least, else the split stayer signs (IR18-1).
3. **The mark as the stayer's leave.** Workable: only libraries written with `KpfBiOut` hold positions it can reach (an
   object answers to its own library's id alone, `KpfObject.sil`), so no position made before is re-read, and the
   order's text must say what the mark now means. Two things to decide: one bit then carries two leaves
   (`--market-only` refuses both, and no order can give one alone); and a split divides the stayer's margin between two
   of its positions by K's hand, which principle 8 reserves to the participant's own: the founder says whether the mark
   is that hand. Recommended: the mark for re-pairing whole, a least for a split.
4. **On the 249 form, every stayer whose counterparty is or becomes a side behind signs.** Yes. Add: where K is behind
   one reserve in both lines, that reserve shown and not called (IR18-2). The marks' alternative removes `diff`, not the
   comparison of a reserve's backing with coins.
5. **Only the struck or split stayer's ticket ends, nothing paid.** Yes, as merges and nets, consistent with principle
   5; but count what the stayers pay (IR18-6), and the least bounds how often (IR18-1).
6. **A minute's rest.** Yes. It bounds outs, not the merge or net of R after one (IR18-9), nor the number of pieces
   (IR18-1).
7. **Fee legs only where both fees are one number.** Yes: the fee is a number per unit a day, so one number is well
   defined and the clocks settle without a price. Budget S4's bytes on the fee net's (Checked 13).
8. **A standing note for an absent K.** Not as written (IR18-3): it hands K's limit to whoever sends the out. Only with a
   cited price bound, or the Executor proposing and K's loop signing at sending.
9. **A split without the stayer's signature.** Only above a least piece (IR18-1).
10. **S1 after this review, run on testnet-10 with parts P1, before W3.** Yes, with IR18-1, IR18-4, IR18-7 and IR18-9 in
    S1. The run should count splits below a least, outs lost to the copy, and the stayers' ticket fees.
