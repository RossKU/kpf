# Review IR6: the research on a sound reserve (7 December 2026)

**Scope.** `docs/RESEARCH-RESERVE-SOUND.md` (at `daedd75`, branch `review/2026-12-07`), read whole, against
`docs/RESEARCH-RESERVE-ELSEWHERE.md`, `docs/RESEARCH-KASPA-PLATFORM.md`, `docs/ECONOMICS-AS-BUILT.md` ("After the
corrections"), `docs/DESIGN-IR-CORRECTIONS.md` (Decided, the three "As built" sections), `docs/DESIGN-RESERVE-EITHER-SIDE.md`
(section 9 and every "as built" section after it), `crates/kpf-protocol/tests/auditIR2_econ.rs` (`ir2_3`), and the scripts
named below (`KpfResTakeLeg`, `KpfBiCloseBothBehind`, `KpfBiNetBehind`, `KpfOfferTakeBehind`, `KpfBiMergeBehind`, the
payers, `KpfResCallPayBilateral`, `KpfResWithdrawBilateral`), and `cmarket.rs`. By reading and `node -e`; nothing
compiled, run or sent to a node. `docs/PRINCIPLES.md` holds over this page. Marks as the paper's: **(c)** computed here,
**(m)** measured in a test or run named, **(e)** estimated. Ten DAA a second.

Words as the paper's: side A, side B; R a reserve; a facing side (the other side of a position whose side is behind R);
an earmark; `F` the sum of earmarks; the surplus. C is a participant that acts with R's owner B.

## Summary

| | Severity | One line |
|---|---|---|
| IR6-1 | critical | An earmark is sized at the owner's own entry price and paid at once. A colluder's leg priced far from the market holds an earmark as large as the surplus and takes it in seconds: no claim, no notice, no junior rule sees it. In `ir2_3`'s book A is paid 6.6 KAS of 30, not 30 |
| IR6-2 | high | A close by both (and a net) writes a note whose ask is the owner's word, of any size, never junior. An at-market position aged a day, closed by both asking 10,000 KAS, leaves A 5.2 of 30, and dilutes claims already pending (S2 fails as worded) |
| IR6-3 | high | The day is waited out at no cost, or skipped: the offer's take copies the old entry time while a new reserve takes the leg. And a merge nobody signs makes an honest side's old leg young |
| IR6-4 | high | Claims share by the size each says. Under silence one liar at the limit takes 40.3 KAS beside nine honest claims of 5 (each paid 0.2 of it). And one claim the surplus cannot cover sends every honest claim into a call that a lapsing dispute can keep open without end |
| IR6-5 | medium | The earmark is the maintenance, so it shrinks with leverage: 0.5 KAS of a 10 KAS gain on a market of 0.5 %. The honest worst case is `min(gain, earmark)` and its own margin: tellable, but not what the paper's told line says |
| IR6-6 | medium | Capital recomputes, with corrections: as built "losers first" is 47.8, not 42.3; 61 needs thin losers and a running owner's loop; at entry a set-off reserve now costs more than margins in positions (61 against 50); the retired-(4b) example pays three whole, not four |
| IR6-7 | medium | The thirty days of a fee a reserve pays are not earmarked: they are surplus, open to IR6-1 and IR6-4 (15 KAS on 100 at the cap) |
| IR6-8 | medium | Honest costs not said: a reserve at its earmarks cannot hedge; a close within a day is junior; every gain above the earmark waits 260 s and a transaction; one short claim calls the reserve and every honest position of it is closed by anyone |
| IR6-9 | medium | The band (3a) is judged on two defaults only. A third (a disputed entry not answered right makes that leg's excess junior; nothing is undone) protects under silence wherever one watcher disputes, and a griefer takes only an honest side's rank |
| IR6-10 | low | Bookkeeping: `F` is never written back to nothing; `back` must count `F`; "every claim then pending" must say senior; the junior count needs no wider ledger; kind 34 is also `LEGS_TAG` |
| IR6-11 | low | The byte estimates: the last two rebuilds came in at 3 to 4 times the paper's. The budget holds even so |
| IR6-12 | low | 3f's "coins of a side behind in the position" is a third way beside principle 8's two. The rest fits the principles; no word of the table is used |

---

## IR6-1 (critical): the earmark is the owner's to size, and it leaves at once

**Path.** The take adds the leg's earmark `floor(m w / 10,000)`, `w = floor(n x / scale)`, at the leg's price `x`
(paper 3c). That price is the owner's order's: `KpfResTakeLeg.sil` 153-159 asks only that `x` is within the order's
limit and the market's (`iAt(t, 166)`). The new check asks `held - owed >= F` with the new earmark, so one leg's earmark
may be all of the surplus. The rows' gate passes by the hedge exception (238: `gneed <= gneed0`, both counted at the
leg's own price, 221-222): against R's short of 10 units, a long of up to 12.74 units passes at any price (c). At the
leg's end the payer pays `min(asked, earmark)` "at once, always (called or not)". So the owner's gift needs no excess:
nothing is a claim, nothing waits the notice, the junior rule has nothing to rank.

**Numbers** (c; `ir2_3`'s book: R holds 100 KAS, A long 10 at 10, its earmark 5).

- The testnet market (limit 10^6 KAS a unit): B's order behind R, long 1 unit at 1,900 KAS. C takes it. `F` = 5 + 95 =
  100 = held: passes. C closes: by a true statement at 10 (its note asks 1,890; 95 at once, 1,795 junior) or by both
  asking 95. C has 95 KAS within seconds of the take (by both), or about 75 s after it (by a statement). R holds 5.8. The market goes to 13: A's earmark 5 at once, its 25
  a claim; the surplus is 1.6; R is called. **A is paid 6.6 of 30; C 95.**
- A market listed at ten times its index (decision 8): two rounds, 12 units at 100 (earmark 60), then 12 at 59.6 (35.8).
  C 95.8, A 6.6.
- The same where A's gain had already accrued before the take (market at 13 first): A's 25 is not yet owed, the gate
  does not count it, and A's own close lands 70 to 80 s after its loop sees the take (m: a close's life). S2 as worded
  holds; its purpose does not.

The paper's P1 row "3c + 3d: A paid 30, C 71.6" holds only for a colluder that asks through an excess. 3f's loop sees
the take, but cannot win a race of seconds against a close by both and a payer chained on it.

**Why no rule without a price stops it.** An honest leg at 1,900 KAS on a market at 1,900 needs that earmark. Only a
price tells the two apart. Paying a young leg's earmark later does not help either: kept reserved, it still stands ahead
of A's excess (which is paid only from `held - F - owed`); not reserved, it breaks S1 for every honest leg closed
within a day.

**Change.**
1. Say the floor as it is. The told line becomes: "Held for you whatever the reserve's owner does: the maintenance of
   your entry (5 KAS on 100 here). What the reserve holds beyond its earmarks is its owner's to give, at once." Restate
   the P1 table (Recomputed numbers, table 3).
2. Where the committee answers: the entry dispute of "The hybrid" below. A leg judged off has its earmark counted at the
   cited price and the rest junior, and its facing side's entry bond goes to the answerer.

---

## IR6-2 (high): a close by both and a net ask what the owner signs, and are never junior

**Path.** `KpfBiCloseBothBehind.sil`: both keys sign (98-99); `asked >= 0` with no bound (109); the note is written at
once, with no statement and no dispute period (111-124). `KpfBiNetBehind.sil` (header 14-19): anyone sends it two max
delays after the position; its note asks what two entries locked, entries the owner's orders chose. The paper writes the
junior kind only in `KpfBiStateBehind` and `KpfBiStateLegsBehind` (3d). The two other note writers are never junior,
and the call shares by amount.

**Numbers** (c). R and C enter at the market (R long 10 at 10). Nothing is off: no loop can see a fault. A day later B
and C close by both asking X. C's earmark 5 at once; X - 5 a senior claim; at its notice the surplus (90.8) cannot cover
it; R is called; A, closed at 13 before the shares, shares with it by amount.

| X | A paid (of 30) | C paid |
|---|---|---|
| 100 | 24.1 | 77.5 |
| 1,000 | 7.25 | 94.35 |
| 10,000 | 5.23 | 96.37 |

Where A had closed first and its 25 was already a claim, the result is the same: a coin owed at the time of the act is
moved behind. S2 fails as the paper words it.

**Change.** A note that no statement wrote (a close by both, a net's note) has its excess junior always; the paper's
junior count takes it. A side that wants rank closes by a statement. With IR6-4's share by weight, the 10,000-KAS ask
above leaves A 30 (c: weights 5 and 5, A's part `min(25, 86.6 / 2)`).

---

## IR6-3 (high): the day is waited out, skipped, or put on an honest leg

**(a) Waited out.** The colluding pair is flat to the market (R's leg and C's leg cancel within the pair), so a day costs
only capital held. After it C's excess is senior: A 23.8 where A acts, C 77.8 (c, the paper's own). The off-market leg
is visible for that day, and the only answer a facing side has is to close, which fixes nothing beyond its earmark if
its gain then is small.

**(b) Skipped.** 3d lists "the offer's take" and "the hand-over's other cells" among the scripts that copy the time.
`KpfOfferTakeBehind` with a newcomer behind spends that newcomer's reserve through `KpfResTakeHandOver` at the leg's
entry (`KpfOfferTakeBehind.sil` 3-20): a new take into a reserve that keeps the old time. A pair that entered off the
market a day ago, one side behind a reserve of its own, offers that side; B's reserve takes it: old at once, senior at
once, with no day visible in R's rows. The same for a hand-over whose newcomer is behind, unless that cell writes fresh.

**(c) An honest leg made young.** `KpfBiMergeBehind` merges two positions of the same two keys and reserves with
nobody's signature where neither side stated (as built: `several_legs_merged_netted_and_ended`, "merged by nobody's
signature"), and 3d keeps the later time. A side that took two of B's orders has its old leg made young by anyone's
merge, and a colluder's senior drain is timed within that day.

**Change.** Every script by which a reserve takes a leg writes a fresh time: the match, and `KpfBiHandOverBehind` and
`KpfOfferTakeBehind` wherever the newcomer is behind. A merge of an old and a young position asks both keys. Tell that
the day protects only sides that act within it.

---

## IR6-4 (high): shares by size, and the excess frozen behind a call

**(a) A lie sets its size.** Under silence any facing side may state a close at the market's limit; disputed, it lapses
and is tried again every 2,601 DAA (ECONOMICS row 2); once undisputed, its note asks up to nine times its notional at a
limit of ten times the index. The paper's P2 row says "42.1 at most, shared with every claim pending". It is shared by
amount (c; R at its gate 86.3 and the liar's 0.8, ten legs of 100 KAS, the liar asking 900):

| Honest claims of 5 beyond their earmarks | By amount: liar | each honest | By earmark weight, then amount: liar | each honest |
|---|---|---|---|---|
| 1 | 41.89 | 5.21 | 37.1 | 10 (whole) |
| 5 | 41.09 | 5.20 | 17.1 | 10 (whole) |
| 9 | 40.32 | 5.20 | 8.71 | 8.71 |

**(b) The excess can wait without end.** "Paid only where the surplus covers every claim then pending; otherwise that
payer calls R." One claim the surplus cannot cover (a lie under silence, an IR6-2 ask) sends every honest excess into a
call. A call's shares wait until every row is empty, and a side that disputes each close at q = 0 keeps a row open
without end (ECONOMICS row 5, as built). As built a gain was paid at once while R held it free; under the paper it may
never be paid.

**Change.** Under a call, share the surplus in two passes. First each claim gets at most its amount and at most
`e_i x W / E`, where `e_i` is the earmark of the legs it came from and `E` the sum of the earmarks of every leg open or
claimed at the call. `E` is fixed from the call on (no take is made while called) and `W` only grows as losers' coins
come in, so each first-pass part can be paid as soon as it is due, with no wait for the rows. Then the rest by amount,
as built. The weight is the leg's entry notional, which a facing side cannot choose. A claim holds its weight (in the
root of a claim, 32 zero bytes today, or a number beside it); the payers that write and pay claims and the call's pay
change, about +150 bytes (e). It does not help against IR6-1, where the owner chose the weight too. And a senior claim
is tested against senior claims pending only (IR6-10).

---

## IR6-5 (medium): the floor is the maintenance, and the maintenance falls with leverage

**Path.** `m` is the reserve's terms' maintenance (`KpfResTakeLeg.sil` 212-213, `iAt(t, 10)`; one number for every
market of a reserve, since the terms are in its id, 131). A market file may set any maintenance below its cap
(`cmarket.rs`, `check`); the testnet's is 500 bp.

**Numbers** (c; a 100 KAS leg, a 10 % move in the facing side's favour):

| Maintenance | Earmark | Share of the gain held | Leverage at which a side's margin is the maintenance |
|---|---|---|---|
| 5 % (testnet) | 5 | 50 % | 20x |
| 1 % | 1 | 10 % | 100x |
| 0.5 % | 0.5 | 5 % | 200x |

On the testnet market a side in the position cannot be at 100x: its own line is 5 %. A reserve stops at about 11.6x
one-sided and 32x set off (1 / 8.63 %, 1 / 3.13 %).

**What the honest counterparty gets in the worst case.** Its own margin back whole, and `min(gain, m x entry
notional)`. Nothing more is promised (IR6-1, IR6-2). That is tellable in one line (IR6-1's change). The paper's line
("what you are owed beyond it is paid after about four minutes ... ahead of any leg younger than a day") is not.

**Change.** Give the earmark a rate of its own in the market's file, with a floor that does not fall with leverage (for
example 5 %), said at the order. Keep 3f's limit in the tool: the loop closes and enters again when the gain beyond the
earmark passes the participant's limit (about 0.055 KAS and the shade, 0.12 KAS on 100 KAS, each time, c from
ECONOMICS E). The exposure is then that limit.

---

## IR6-6 (medium): capital, recomputed

The paper's numbers recompute (Recomputed numbers, table 1). Four corrections.

1. **As built, losers first is 47.8, not 42.3.** ECONOMICS 2b counts the gate on the way in (B), one leg one-sided
   above 3.13 % of the gross: 36.8 + 11. The 3.13 % row the same. So 3c's cost at (B) losers first is +13.2. At (A)
   the 42.3 and the +18.7 stand (they assume small alternate pieces).
2. **At entry the reserve now costs more than margins in positions, in every book**: 61 against 50 at w = 100, 16
   against 5 at w = 10, 511 against 500 at w = 1,000 (N = 10). It saves only to survive a move (measure B), only on a
   book set off within one market, and only above about 22.5 KAS a leg (losers first) or 28.5 (winners first) at
   N = 10 (c). Say so beside the table.
3. **61 needs thin losers and a running loop.** A loser of 100 KAS with more than 14.5 KAS in the position stays above
   its line (4.5) after a 10 % move and is not liquidated; its coins do not come in; the book needs 82 whatever the
   order. And the owner's loop must liquidate within the notice. "61 is the case to plan on" holds for thin losers only.
4. **The retired-(4b) example.** Four awake at R = 86.3: the fourth finds 9.5 KAS free beside a claim of 10 and calls R.
   Three are paid 15 whole and the other seven 7.04 each (c), not four whole and six at 5.72.

---

## IR6-7 (medium): the fee's thirty days are surplus

**Path.** `KpfResTakeLegFee` keeps thirty days of a fee R pays in its basis (`either::kept`); the paper's earmark counts
the maintenance alone; a gain beyond the earmark is paid from `held - F - owed`, where those thirty days sit. IR6-1's
gift and IR6-4's lie reach them.

**Numbers** (c). At the cap of 50 bp a day, thirty days are 15 % of the notional: 15 KAS on a 100 KAS leg, three times
its earmark. At the books' 1 bp: 0.3 KAS.

**Change.** A leg's earmark is the maintenance plus the thirty days R holds for it where R pays the fee. The take already
computes the bound. Then "thirty days of the fee are held for you" is true.

---

## IR6-8 (medium): honest costs the paper does not list

1. **A reserve at its earmarks cannot hedge.** "The hedge exception stays for the rows but not for `F`." A set-off book
   entered at 61 has nothing free above `F` but its own least: one more leg of 100 KAS, a hedge included, is refused
   until its owner adds coins. In a move against it that is when it needs one. As built the hedge passed always.
2. **A close within a day of entry is junior**: most short trades.
3. **Every gain above the earmark waits 2,601 DAA (260 s) and one more transaction**, about 0.01 KAS (paper).
4. **One claim the surplus cannot cover calls R** (IR6-4 b): every position of R is then closed by anyone at the market,
   honest ones included. A single facing side with a lie at q = 0, or a true claim made while the surplus is short,
   ends every honest position of that reserve.

**Change.** Tell the four in the limits. In the tool, let the owner's addition and a hedge go in one transaction.

---

## IR6-9 (medium): the band was judged on two defaults; there is a third

The paper (3a) finds "stands unless voided" open under silence and "undone unless defended" a free void of any honest
entry. A third default: **a disputed entry not answered right within its window marks the leg; a marked leg's excess is
junior; nothing is undone, and its earmark stays its own.** Under silence it protects wherever one watcher disputes
within about 70 s. A griefer takes only an honest side's rank (never its floor, never its trade), for a dispute's fee. Where
the committee answers WRONG, the cited price fixes the leg's earmark and the facing side's entry bond pays the answerer.
This is the base of the hybrid below.

---

## IR6-10 (low): bookkeeping

- **`F` back to nothing.** A net splits a leg's earmark into pieces rounded down (`floor` sums are at most the whole),
  so `F` reads high by up to a sompi a piece. Write `F` nothing where every row's gross is nothing; otherwise the call's
  `W` and the withdrawal lose it for good.
- **`back`** (`KpfResWithdrawBilateral`) must ask `held >= owed + F`, or a reserve brought back breaks the invariant.
- **"Every claim then pending"** (3d) must say "every senior claim" for a senior claim; else a junior claim blocks it.
- **No wider ledger.** `F` fits 18..27 (`KpfResCallPayBilateral.sil` 227 keeps it). The ledger's 36..69 is a push this
  form copies and never reads (every reader hashes `gb.slice(36, 69)` as it is: `KpfResApplyLeftBilateral.sil` 106,
  295; `KpfResCallPayBilateral.sil` 120, 229; `KpfResWithdrawBilateral.sil` 83, 136, 163). Check `KpfResOpenBilateral`
  and the chain readers, then keep the junior count there rather than widen to 78 bytes (a new library and every
  reader).
- **Kind 34** is also `LEGS_TAG`, the mark of a fixed part of several legs. They hash apart, but another number reads
  better.
- **The paper's "not known" 2, answered by reading.** Of the scripts that write a 249-byte position again, only the two
  merges write 138..156 as numbers (`i9(0) + i9(MARGIN_MAX)`, `KpfBiMergeBehind.sil` 305, and its fee twin); the match
  writes the sentinels at entry; the others copy the moving part.

---

## IR6-11 (low): byte estimates

Rebuild C's paper estimated +250 bytes a take; the take grew +940 (m). Review IR5's payers grew +927 to +1,159 (m). The
paper's +90 a take and +170 a payer may land three to four times higher. At four times, the heaviest match is about
15,970 bytes and transient mass about 63,900 of a standard transaction's 100,000 (c). The budget holds. Measure the
take of a hand-over's stack first (175 of 244, m).

---

## IR6-12 (low): the principles

- 3f's second way (the take moves the part above the maintenance as coins into the position) makes a side neither in
  the position nor behind: a third way beside principle 8's two. The paper leaves it to the founder; say that it is
  this.
- A larger earmark agreed at entry is a term the two sides agree, as the counter margin asked already is. It is not a
  switch (principle 3) and not a fee (principle 5).
- The rest fits. Nobody is paid for a role: a claim's sender pays its own transaction; the hybrid's answerer is paid for
  an act from the bond of the side judged off, as a price answer is. No party in the middle. No fund shared by everyone:
  a call shares one participant's reserve among its own claimants, as built. No word of the table is used.

---

## Recomputed numbers

All (c), by `node -e`, from the reference terms (maintenance 5 %, gate 8.63 % one-sided and 3.13 % set off, 1 KAS a
position of which 0.8 comes into R, the reserve's own 1 KAS).

**Table 1. Capital, ten legs of 100 KAS, a 10 % move.**

| Earmark | (A) one-sided | (A) set off | (B) one-sided | (B) set off, losers first | (B) set off, winners first |
|---|---|---|---|---|---|
| none (as built) | 97.3 | 42.3 | 103 | **47.8** (paper 42.3) | 57 |
| 3.13 % | 97.3 | 42.3 | 103 | **47.8** (paper 42.3) | 72.65 |
| 5 % | 97.3 | 61 | 103 | 61 | 82 |
| 8.63 % | 97.3 | 97.3 | 103 | 97.3 | 100.15 |
| margins in positions | 50 | 50 | 100 | 100 | 100 |

**Table 2. Other sizes, earmark 5 % against as built and margins in positions** (A set off; B set off winners first).

| N, w | (A) 5 % | (A) as built | (A) margins | (B) 5 % | (B) as built | (B) margins |
|---|---|---|---|---|---|---|
| 10, 10 | 16 | 14.13 | 5 | 16 | 14.68 | 10 |
| 2, 100 | 13 | 9.26 | 10 | 17.2 | 14.76 | 20 |
| 10, 100 | 61 | 42.3 | 50 | 82 | 57 | 100 |
| 50, 100 | 301 | 207.5 | 250 | 406 | 281 | 500 |
| 10, 1,000 | 511 | 324 | 500 | 757 | 507 | 1,000 |

The reserve beats margins in positions at (B) from w = 22.5 KAS (losers first) or 28.5 (winners first) at N = 10; from
36.5 or 44.5 at N = 2; never at (A).

**Table 3. `ir2_3`'s book (A owed 30 at 13; R held 100), by the colluder's path.**

"A paid" and "C paid" are under the paper as written. The last two columns are A's pay with this review's changes and
the hybrid below.

| Path | A paid | C paid | Open under the paper | Changes and hybrid, committee answering | Changes and hybrid, silent |
|---|---|---|---|---|---|
| As built | 1.6 | 100 | | | |
| Young off-market leg (10 at 20), true close at once (the paper's case) | 30 | 71.6 | yes | 30 | 30 |
| The same leg held a day | 23.8 | 77.8 | yes | 30 (judged off, where disputed in its window) | 23.8 (30 where disputed) |
| The same leg entered elsewhere a day ago, taken by R through an offer | 23.8 | 77.8 | yes (IR6-3 b) | 30 | 23.8 (30 where disputed) |
| Inflated earmark (1 unit at 1,900), any close (IR6-1) | **6.6** | 95 | yes | 30 (earmark at the cited price) | 6.6 |
| At-market leg aged a day, close by both asking 10,000 (IR6-2) | **5.23** | 96.4 | yes | 30 (junior; by weight) | 30 (junior; by weight) |

So the paper's honest floor holds in every row (A's earmark 5, its own margin back). Its "30" holds in the rows the
colluder chooses not to use.

**Table 4. Other checks that hold** (c): the ten sides at 15 % are paid 9.43 each with (4b) counted beyond earmarks;
P2's 42.1 for a lone liar; 3a's 57.9 %, 82.3 %, 92.6 %; 3a''s 15 steps and 0.83 KAS; 3b's 95.8 and 5.8; Groth16 at
140,000 + 6 x 2,500 = 155,000 grams and about 331,000 for a match of two proofs; 2,601 DAA = 260 s; one day = 864,000 DAA.

**Table 5. A band with earmarks, each round** (c). Within a band `b` an entry is not judged off, and its off part is
paid at once from its own earmark (`b` is below `m`). With the hedge exception only `F` binds, so `w <= surplus / m`
and a round moves `b / m` of the surplus.

| b | m | Each round | Rounds to half |
|---|---|---|---|
| 12 bp (the spread) | 5 % | 2.4 % | 29 |
| 50 bp (g) | 5 % | 10 % | 7 |
| 12 bp | 0.5 % | 24 % | 3 |

---

## The hybrid with a mark when available

**What the venues do, and why it is not here.** They check margin at one mark price after every fill. The off-market
part of a fill is the giver's loss at once, and the giver's equity counts its losses to every third party, so it can
give away only its free equity at the mark, and third parties' accrued gains are safe without any act of theirs. Here
that needs a citation in every take: about +4,400 bytes and 0.005 KAS a match a market (ELSEWHERE, c), up to four
markets, and members answering every match. The founder's constraint rules it out (a price reaches the chain only when
a dispute asks), and under silence no take could be made at all.

**H: the same check, asked only when someone disputes.**

1. **The base**: earmarks and the notice (3c, 3d) with IR6-2 to IR6-4, IR6-7 and IR6-10. 3d's junior day stays, its
   time written fresh at every take (IR6-3).
2. **An entry window.** A leg a reserve takes (a match, or a hand-over or an offer's take with a newcomer behind) is
   open to dispute for one max delay and one dispute period after the position lands (700 DAA). The facing side posts
   an **entry bond** of half the leg's earmark (2.5 KAS on a 100 KAS leg), back with its margin at the end.
3. **The dispute** (`KpfBiDisputeEntryBehind`, new): anyone, with a bond as a price point's, spends the position and
   writes it again marked "disputed" in the nine bytes of B's price promised (147..156, `MARGIN_MAX` today: no size
   change). Every script that writes a position again copies the mark; a merge keeps the worse.
4. **The answer** (`KpfBiAnswerEntryBehind`, new): a citation of the committee's price `c` of the leg's market at the
   entry's grid time (the position's entry time, rounded to the grid). Within `b` of `c` (b = g, 50 bp): RIGHT, the
   mark cleared, the disputer's bond lost as at any point. Beyond: WRONG, the position written with `c`, the entry bond
   to the answerer, the disputer's bond back.
5. **What a mark does.** A note of a position marked disputed has its excess junior (kind 34); its earmark stays its
   own (S1 in every world). A note of a position marked with `c` pays at once only the earmark counted at `c`
   (`floor(m floor(n c / scale) / 10,000)`); the rest of the leg's earmark goes back to the surplus, its excess is
   junior. A note written while its position is inside the entry window (a close by both, a net or a statement within
   70 s of entry) pays nothing at once and is junior whole, so a race does not escape the dispute. So S1 holds for every
   leg closed after its window.
6. **The loops.** Each facing side's loop follows R's output (3f), judges every take's price against its feed's grid
   reading, and disputes beyond `b`. The owner's loop answers disputes of its own takes with members' signed prices
   where it holds them, to clear honest takes.

**Sizes and costs** (e, from the measured neighbours).

| Piece | Size | Cost a use |
|---|---|---|
| `KpfBiDisputeEntryBehind` | about 1,300 bytes (a position shown and written again, a bond) | its transaction about 4,000 bytes (disputes measured 3,659 to 4,515, LIVE-34): about 0.006 KAS and the copy's 0.002, a bond held up to 60 s |
| `KpfBiAnswerEntryBehind` | about 1,900 bytes (`KpfBiAnswerPriceBehind` 1,703, the entry's grid time and the mark) | about 8,900 bytes with the citation (LIVE-26), and a price note of 6,131 bytes once a market and grid time: about 0.04 KAS, paid from the entry bond where WRONG |
| The statements, the close by both, the net | about +40 bytes each (read the mark, write kind 34) | none |
| The payers | about +30 bytes beyond 3d (the earmark at `c`) | none |
| The match | about +40 bytes (the entry bond's place in the facing side's margin) | 2.5 KAS held for 70 s on a 100 KAS leg |
| The library | +2 names: about +6,700 storage mass at the genesis at 12 KAS a copy (c), within the block; the tool's least a copy may rise to 13 KAS | once |

Nothing is paid in quiet times. The committee is asked only where a take is disputed.

**What H adds.**

- Committee answering: an off-market take is caught at its entry, before any coin leaves. In `ir2_3`'s book A is paid 30
  on every path of table 3 where a watcher disputes in the window. The inflated earmark (IR6-1) loses where the catch probability is above 0.67 (c:
  `G / (G + S + f)` with G 95, S 47.5, f 0.06).
- Silent: a disputed take's excess is junior wherever one watcher disputes within 70 s; table 3's "where disputed".

**What H costs.** About 0.05 KAS a contested take and 2.5 KAS of a facing side's coins held 70 s a leg of 100 KAS. A
reserve's honest resting order matched after the market moved beyond `b` is judged off: its owner places orders again
after moves (tell). Any close within 70 s of entry is junior whole, its earmark too. Two scripts and about +40 bytes in
about thirteen.

**What H leaves open.**

1. **Silence and the inflated earmark.** Under silence a disputed take keeps its earmark (S1 is the one promise kept in
   both worlds), so IR6-1's gift stands: A 6.6. Making a disputed take's earmark junior too would close it, but a
   griefer could then strip an honest leg's floor in a shortfall for a dispute's fee. Founder's call; recommended: keep
   S1.
2. **Within the band.** 10 % of the surplus a round at `b` = 50 bp, 2.4 % at the spread (table 5), at least 70 s a
   round. Only counting the off part as paid at every take closes it, which needs a price at every take.
3. **Accrued gains beyond the earmark.** The venues protect them at every fill. Here only the facing side's own close at
   its limit does (IR6-5's change), or a mark of the 249 form (GOAL row 4; ELSEWHERE candidate 5: about 0.02 KAS a
   mark), which a lapsing dispute holds under silence.
4. **A watch with gaps.** A take nobody disputes within 700 DAA stands as the base. One running loop of any facing
   side protects all of them.

---

## Verdict

**3c, the earmark, can be the basis of the next build.** It gives a floor, `min(gain, m x entry notional)` and the
side's own margin back, held by an invariant with no price, in both worlds, at a modest size. That is the one promise
the reserve can make without trusting its owner.

**3d does not deliver what the paper says, as written.** The owner reaches the surplus at once through the earmark
itself (IR6-1), through a close by both or a net (IR6-2), and after a day or through an offer (IR6-3); and claims share
by the size a liar chooses (IR6-4). The paper's "A paid 30" is 6.6 or 5.2 on paths a colluder will use.

**Build, with these changes:**

1. 3c with the earmark's own rate and floor in the market file (IR6-5), the fee's thirty days in it (IR6-7), and the
   bookkeeping of IR6-10.
2. 3d cut down to: the notice with "all or call" for excesses, tested senior against senior; a close by both's and a
   net's excess junior always (IR6-2); a fresh time at every take and both keys for a mixed-age merge (IR6-3); under a
   call, shares by earmark weight first, paid as they fall due (IR6-4).
3. The told line rewritten to IR6-1's: the floor, and that the free coins are the owner's to give.
4. The capital table restated (IR6-6), with the plain line that a reserve now saves capital only to survive a move, on
   a set-off book, above about 25 KAS a leg.
5. Next, once members answer disputes (ECONOMICS run W3): the hybrid's entry dispute.

With these the design is sound in the sense it can be told: a fixed floor for every facing side, a fair queue among
claims the owner did not sign, and the owner's surplus plainly its own.
