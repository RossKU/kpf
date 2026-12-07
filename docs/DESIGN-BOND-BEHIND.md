# One bond behind many positions: a claim that matures, sold to whoever fronts it (on paper; a model)

> The 171-byte family this page describes as live (side A always in the position, side B always behind a reserve) moved
> to `contracts/legacy/` on 7 December 2026 by the founder's decision; nothing of it is live (`docs/PRINCIPLES.md`).

> The review sections of this document are records: their names are of their day. See `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Status: written after the decisions of 3 December 2026 (`DESIGN-WHOLE.md`, "Decided"), to answer the founder's
question of that day: "'One bond behind many positions': what of it? Isn't the form where a lie takes everything,
together with a logic of RESTITUTION, the more efficient one?", in the frame the founder then stated whole:
"Keep one-to-one. A shard may be used. THE MARGIN IS BEHIND, and a party can hold separate legs with SEVERAL
people. The trade-offs are judged one by one." Nothing of scripts is built by it. Read by no reviewer. Its model is
`crates/kpf-protocol/tests/research_bond_behind.rs` (standard library alone; nine tests, all pass: `rustc
--edition 2021 --test -O FILE -o OUT.exe`, then `OUT.exe --nocapture`); it copies `research_whole.rs`'s feed and
flow and reproduces its numbers to the digit (its first test), and uses the payout limit as decided (5 % at once, 2 %
an hour), not that model's 10 %.

**The answer first.**
- **Restitution as such is not the efficient form.** A lie that takes everything leaves nothing to take back (a
  stranger's bond of 0.2 KAS, X13, X15), and the evidence that a price was false PERISHES: a price of a time can be
  attested only while its epoch table stands, two epochs at the most (`contracts/committee/KpfEpochTable.sil` 18,
  74, 112-117), and a citation reads a block for about twelve hours (`KpfPriceCite.sil` 3-8; `RESEARCH-UNIFIED-MARGIN.md`
  40-42). So "a long window in which a watch that sleeps for hours disputes at leisure" does not hold as the idea was
  put (1.3): a dispute period helps only if the claim's own price is KEPT on chain.
- **In this shape it is**: every coin a reserve pays is first a CLAIM (an IOU with two fields more) that
  is paid only after a day AND once the committee's price of its own time is kept on chain and agrees with it; a
  winner that wants coins at once sells the claim, in one transaction, to a fronter that checked it. Then the capital
  stays behind (one reserve at its requirement); a false price is never paid, with no watch at all; a lying quorum's
  payouts are voided where its verdict comes within the day; a winner is paid at once for about 0.05 to 0.1 % and
  some 0.03 KAS (3).
- **It is cheaper where the payout limit is worst, and only there.** At a jump of 10 % on a book 70 % one way, fronting
  of 2,800 KAS beside the reserve's 2,132 pays every winner at once; the payout limit would need 42,800 for that, and with
  the same 4,932 in its reserve still pays the last winner after 26 hours. On an ordinary bad day the two cost about
  the same; where users hold a day the payout limit is cheaper (3.2).
- **The founder's frame is sound and is mostly the reserve-backed form read by side** (4b): each side of a one-to-one
  position is in the box or behind; "behind" is a reserve under the party's own ledger, which is what a reserve's holder
  has. As built a one-way party pays 8.63 % behind where the box asks 5.5 %; with the gross's rate on the part set
  off alone (S1 still holds, asserted) it is 5.5 %, and a hedged pair in one market 6.26 % against 11.
- **The goal's first item comes back to a degree** (5), not as `GOAL.md` 47 wrote it ("touched only at its
  default"): one reserve behind many positions, bounded and prompt, at the price of a fronter's coins for a day and a
  committee signature for each payment.

## 0. What this rests on

Three things were not had together (`DESIGN-WHOLE.md` Part 3, 326-362): (i) behind, (ii) bounded, (iii) prompt.
The payout limit chose (i) and (ii) and gave (iii) up on bad days: at the requirement, a reserve all one way on the
path's worst day makes 87 % of epochs wait, up to 21.2 h, at twice 39 %, 4.4 h (the model; Z9's 4.4 h reproduced). The
trilemma is of the RESERVE's clock: whatever can leave the reserve at once for an honest winner can leave at once for a
lie (3.3, 415-422). Nothing says the WINNER's clock must be the reserve's. The founder's own first direction was this:
"A user leaves at once by `assign`: it signs its side over to an executor, which pays the user in the same
transaction ... a missing quorum is the executor's problem, not the user's" (`DESIGN-COMMITTEE.md` 161-163), with
Executors ten or more, competing, their terms public.

## 1. The dispute period

### 1.1 What matures late

| Option | Cost | What it leaves |
|---|---|---|
| every payment out of a reserve to a key: a close's and a mark's gain, an ended option's gain, an IOU, a call's share, a withdrawal | every winner waits W or sells | the position's own coins (a withdrawal; the coins of a close of every leg) leave at once |
| that, and the position's own coins too | every exit waits W or sells, for coins the reserve never fronted | nothing more by no payer (K8) for closes |
| only payments above a share of the reserve | a lie split into small claims passes | |

CHOSEN HERE: **every coin a reserve pays, the owner's withdrawal among them, and not the position's own coins**, because the
reserve's coins are what is behind and what a lie reaches through a payer (15.29: every payout spends the reserve), while
a user's own margin is its own and holding it a day would make every exit wait for nothing the reserve fronted.

**How, in the scripts' terms.** Today a payer applies the ledger note to the ledger and pays at once, writing an IOU for the
rest only where the reserve is short (`KpfResApplyLeft.sil` 198-235; `KpfResPayIou.sil` 109-135). Under the dispute period every payer
applies the ledger note at once (the leg leaves its row, so the requirement never counts a leg that left) and writes the
WHOLE ask as an IOU; only `KpfResPayIou` (and `KpfResCallPay` under a call) pays, once the IOU matured. The
IOU (`i9(7) + key + amount + three numbers`, `KpfResPayIou.sil` 101) takes two fields more: **`matures`**
(a DAA) and **`priced`** (the hash of the committee, market, time t0, price and legs it was paid on). The payer
checks maturity as scripts already check age: an input that landed at or after it (`OpTxInputDaaScore(f) >= ...`,
`KpfBiDeposit.sil` 102), some 25 bytes. So the maturity is one field checked by ONE script; the eleven payers of 1.2 to
12.6 kB lose their payment output and gain the two fields: about nothing.

### 1.2 From when, and how long

From the claim's writing (the ledger note applied), not the statement's t0: the ledger and the claim are written in one
transaction. What each length bounds:

| W | A price lie, found by a citation (1.3) | A lying quorum (verdict at 13 h at the earliest, no latest: LIMITS 2.3) | A fronter's time cost at 30 % a year |
|---|---|---|---|
| 1 h | nothing more than a watch of two periods: evidence perishes in two epochs | its claims of the first 12 h are paid | 0.003 % |
| 6 h | the same | the first 7 h | 0.02 % |
| 13 h | the same; beyond the citation's twelve hours unless kept | none where the charge came in the lie's first minutes | 0.045 % |
| 24 h | the same | none where the verdict comes within a day of each claim (a charge up to 11 h late) | 0.08 % |
| none bounds | | a verdict delayed by contests (each change of lead a round of 12 h: LIMITS 2.3) | |

CHOSEN HERE: **W of a day (864,000 DAA), a library least that a reserve may lengthen**, because it is the only one of
the four that outlasts an uncontested verdict with room to charge it, costs a fronter under a tenth of a percent, and
is the same day as Q of "no price since S" (decision 6), one number for the founder.

### 1.3 What perishes: why a sleeping watch is not enough

A price lie is found only by the committee's price note of the statement's own t0 (K2): the price note is written while the
epoch table that serves t0 stands (`attest`: `from <= t0 < until`; `retire`, anyone's, a dispute period after `until`), so
within two epochs; a citation of it reads its block within the finality depth, about twelve hours; past that only an
object written from it stays (`KpfPriceWriteExpiry.sil` 3-19; `ARCHITECTURE.md` 5959-5960). W lengthens neither.

| A liar that probes a watch down once a day (reserve 2,132 KAS; net a day, KAS) | 5 min | 10 min | 19 min | 30 min | 1 h | 6 h |
|---|---|---|---|---|---|---|
| (A) the hardened rules and the payout limit as decided | -4 | +41 | +47 | +55 | +77 | +290 |
| (Bo) the dispute period, a price found by citation (no rate / the rate at maturity, ten days) | -69 | -69 | -69 | +2,063 / +2,046 | the same | the same |
| (Bk) the dispute period, the price kept before payment | the reserve loses nothing at any gap | | | | | |

(`evidence_perishes_...`.) With the citation the dispute period lengthens the gap a watch may have from about two minutes to
about nineteen (two epochs, the probe's and the lie's), and a gap beyond it lets an unprovable claim through that
takes everything, or drains at the rate's pace for days: **worse than the payout limit**. Only a kept price makes the
watch unnecessary.

### 1.4 What disputes a claim, and what "undo" means

| | Option | For | Against |
|---|---|---|---|
| (o) | optimistic: paid at maturity unless voided by a citation of its t0 | no signature where nobody doubts | a watch must have a price note written within two epochs (1.3) |
| (k) | **kept**: paid only once the committee's price of its t0 is kept (a 32-byte object written from a citation, as `KpfPriceWriteExpiry`) and within the tolerance of its price | no watch for any price lie; the holder does it, who wants to be paid | the committee signs at every payment (it signs when asked, not as a feed: `ARCHITECTURE.md` 5961; and a citation answers a dispute, never rides in a statement: the founder's word of 25 November); a price note and a citation, some 11 kB and 0.02 KAS a claim time, shared by claims of one time |
| (o)+(k) | optimistic, with a flagged claim paid only once kept | signatures only where flagged | the holder must then answer a flag within twelve hours: a watch of its own |

CHOSEN HERE: **(k)**, because it is the only form in which a lie of a price takes nothing with nobody watching,
which is what "safe to fund by somebody who does not watch every second" asked (HARDENING 2), and because its cost
falls on the payment that needs it. The holder's tool asks for the price note when it states (it is online then) and keeps
the price at any time within twelve hours; a fronter that buys does it in its stead. **The payer also caps** a claim
at what its futures legs gained at the kept price (`KpfResApplyMark`'s arithmetic, some 150 bytes), so a sum stated
wrong pays no more than the price allows.

**Undo.** A claim whose kept price shows its price beyond the tolerance is VOIDED by anyone (`KpfTClaimVoid`):
nothing is paid, `owed` falls by its amount, the least bond it holds goes half to whoever voids and half to the
reserve. **The position is not undone**: it stays as the false statement left it (the leg left the ledger at its entry,
`KpfResApplyLeft.sil` 145-157). The liar loses its whole claim, the true part with the false, and its bond; the reserve keeps
coins it owed the liar honestly, which is the restitution. An honest user never meets this: its tool states within
the tolerance of the feed.

### 1.5 The hardening's rules beside it

| Rule (HARDENING, as reviewed) | Under the claim |
|---|---|
| (c) who states; decision 5 | stays |
| (b) outputs held when stated, the twin `KpfTChangeC` | stays: a leg nobody entered (H3) is a lie of the position, not of a price; the twin also writes t0 and the price into the ledger note |
| (a) a bond of a fifth of T | **not needed on a payment**: a false price is never paid; the least bond (0.2 KAS) against noise |
| (e) 600 DAA; Z2 the grid | stay; the grid matters more: a claim's t0 must be a time members sign |
| b4, the lapse by kind | stays for the position's own statements |
| (d) the payout limit at payment | **moves to maturity**, in the one script that pays (6) |

### 1.6 What a dispute period does not help

What leaves by no payer (H4, K8, CS12): a withdrawal of the user's own coins at a false price, a token out, a loser's loss
understated; each bounded by the liar's own coins and caught, as now, by a watch within 600 DAA. Users liquidated at a
false price (by the owner alone, decision 5): their margins stay in the reserve (4), and no script can price them back.

## 2. The claim as an object that is sold

**The sale.** `KpfTClaimPass`: one transaction both sign (the holder and the buyer), spending the claim and writing
it again with the buyer's key, the price paid to the holder in the same transaction (`KpfBackedHandOver`'s pattern, 614
bytes; atomic: neither signs a transaction that does not pay it). A part may be sold: the sale writes two claims of
one `priced` and `matures`, the parts summing to the whole. The offered side's pattern (an offer the holder signs
once, taken by one signature: `DESIGN-BILATERAL-REST.md` 2) is for a standing offer to any fronter: later.

**What the buyer checks, from the chain alone, in seconds**: the claim (amount, maturity, holder); `priced`'s
preimage (legs, price, t0) and that the price note of t0 was written or is kept; the cap (the legs' gain at that price);
the reserve's coins against what it owes (`owed` counts every claim); whether it is called; whether a charge stands on
that committee's signed price. **And off chain**: whether the committee's price agrees with the feed (Binance, Hyperliquid),
which is what no script can read and what makes a quorum's lie a fronter's to refuse.

**What it risks**: a verdict that voids the kept price (only where the committee lied beyond what its own check
showed); the reserve short at maturity (paid as far as it holds; at a hundred times the reserve holds 14 to 23 % of a
10 % jump, `a_jump_...`); the reserve called (one share, 14.6); the rate's queue at maturity. **Sold twice**: a claim is
one output; the second sale is a double spend. **Voided by a proof the seller knew**: the proof is a kept price or a
verdict, both on chain before the buyer signs. **The seller robbed**: it signs the whole transaction with its payment.

**A claim as collateral** (a user re-entering with it): a position would hold another object as margin, and coins
from a claim turned into a position's coins would leave by a withdrawal at once, past the dispute period. CHOSEN HERE: **not now**,
because the sale does the same for a discount of a tenth of a percent: a user that stays sells and re-enters.

## 3. The fronters

**Who**: anyone with coins; Executors (the founder's "ten or more, competing"); **the reserve's holder first**, whose
coins outside the reserve then pay its winners at once and are reached by nobody: it buys only claims it checked. How
many: enough to hold the capital of 3.2; one is enough for safety, since a fronter is never relied on to stop a lie.
CHOSEN HERE: **fronting relied on for promptness, never for safety**; quotes off chain, a standing bid object later.

### 3.1 The discount

`d = amount x r x (W + the queue) / a year + a sale (some 0.006 KAS) + a kept price (0.02 KAS)` plus the risks of 2
(`the_discount_a_fronter_asks`). At a day: a claim of 10 / 100 / 1,000 KAS costs 0.029 / 0.053 / 0.300 KAS at 10 % a
year (0.29 / 0.053 / 0.030 %), 0.034 / 0.108 / 0.848 at 30 % (0.34 / 0.108 / 0.085 %). A jump's claim (10 %, 70 % one
way, twice the requirement) is held 56 h with the queue: 0.19 % at 30 %. Under 10 KAS the fixed costs dominate.

### 3.2 The capital: fronting against reserve

Forty users of 1,000 KAS, 28 short and 12 long, requirement 2,132 KAS; each closes every `hold` with its leg's gain
and enters again; the path's worst day (-5.4 %) is theirs (`honest_winners_...`). In all, for no honest wait:

| Users close every | (A) the reserve the payout limit needs | (B) requirement + fronting, W 6 h / 13 h / 24 h | (A) at the requirement with the day's fronting added |
|---|---|---|---|
| epoch (the worst flow) | 7,783 (3.7x) | 5,285 / 7,632 / 11,678 | no wait |
| hour | 6,134 (2.9x) | 3,323 / 3,824 / 4,785 | 5 % of epochs, 0.9 h |
| 4 h | 6,265 (2.9x) | 3,006 / 3,268 / 3,660 | 23 %, 7.7 h |
| day | 2,724 (1.3x) | 2,519 / 2,825 / 2,915 | no wait |

And a jump of 10 % in one tick (`a_jump_...`):

| Book, reserve | (A) at once / half / all | (A) reserve that pays it at once | (B) fronting; paid at maturity | (A) with that fronting added to its reserve |
|---|---|---|---|---|
| balanced, 1,252 | 58 % / at once / 60.8 h | 18,000 (14x) | 2,000; all | 63 % / at once / 13.7 h |
| 70 % one way, 2,132 | 27 % / 18.8 h / never | 42,800 (20x) | 2,800; 99.7 % | 32 % / 5.6 h / 25.9 h |
| 70 % one way, 4,264 | 31 % / 7.0 h / 32.3 h | 42,800 | 2,800; all | 36 % / 3.0 h / 15.5 h |
| a hundred times, 70 %, 260 | 5 % / never / never (86 % never) | 53,600 (206x) | 2,800; 14 % | fronting makes the wait known, not the sum larger |

**Said honestly**: on ordinary days fronting is about the same coins moved; it is cheaper by a shorter W or by users
that close often, dearer where every gain leaves every epoch (the payout limit passes coins received straight through;
a claim waits whatever comes in). **At a jump it is not the same coins**: the same 4,932 KAS in the reserve still
pay the last winner after 26 h, because a rate releases honest and false coins at one pace and a buyer's check does
not. Fronting capital is also shared: a fronter's coins turn over every W across every reserve it serves (though a
jump strikes every reserve of a market at once).

**No fronter**: the winner waits W, a time it knows when it enters, then the rate's queue where a jump matured with
it. Under the payout limit alone it waits in a queue it cannot foresee, 21.2 h on the path's worst day all one way at the
requirement. CHOSEN HERE: **the book shows W and the best standing quote before an entry**.

## 4. Restitution

**(a) A user's or a stranger's false price nobody disputes**: never paid (1.4); the liar loses its claim and the
least bond. What it takes by no payer (1.6) is its own coins. **(b) A fronter fooled**: falls on the fronter; it
bought what it checked; nobody else is made whole from it, nor needs to be. **(c) A lying quorum** (`a_lying_quorum_
...`; the owner the accomplice, liquidating its forty users at the false price, 2,200 KAS of margins in, and asking
everything out; of the reserve 2,132 KAS, the margins beyond 100 %):

| Form | Lie of 13 h | Lie of 48 h |
|---|---|---|
| (A) the payout limit as decided | 129.8 % | 164.9 % |
| (B) a dispute period of 1 / 6 / 13 / 24 h, no rate | 203 / 203 / 0 / 0 % | 203 % |
| (C) the dispute period and the rate at maturity, 1 / 6 / 13 / 24 h | 126.6 / 95.4 / 0 / 0 % | 163.6 / 160.0 / 151.1 / 129.1 % |

With W of a day a lie whose verdict comes within it pays nothing: every claim it wrote is voided by the verdict
(`KpfTClaimVoid`, reading the verdict the judge delivers to the object its charge names: `judge.rs` 579-580, to be
read), and the liquidated margins stay in the reserve, so the slashed stake is owed for no payout at all; 15.29's stake of
a fifth of the gross was sized for 13 h of payouts the dispute period no longer lets out. Beyond the dispute period, with no rate the
first matured claim takes everything (B), the reason the rate stays (C). **What W does to fronters**: they must price
a quorum's lie, and do it by refusing claims whose kept price their feed contradicts. **Who is not made whole**: a
user liquidated at a false price is closed at it; its coins are in the reserve, but its due at the TRUE price needs the
true price of a past time, which nobody can have attested after two epochs unless a watcher kept it then (15.29's
third part assumed otherwise, 3836-3842).

**(d) A silent quorum** (K1, K2, Z2). Under (k) a claim is paid only once kept, so a silence DELAYS a payment and
forfeits nothing; a lapse of a dispute costs no bond, since no dispute is needed. Both ways:
- *an honest claim under silence* waits; CHOSEN HERE: **it may be kept by a price note of any time within an epoch after
  its own, and is then paid the lesser of what it states and what its legs gained at that price; with none, after Q
  (a day) at its position's last strike**. It loses the move since its last mark: a day's median 2.16 %, the most
  5.42 % of the leg's worth; struck hourly, 0.40 % and 2.20 % (`a_silent_quorum_...`).
- *a false claim under an aimed silence* gains at most the best price of the next epoch, capped at what it stated:
  an epoch moved 0.71 % at the 99th of a hundred (asserted under two tolerances), 1.27 % at the most.

### 4c. If the parties behind, the fronters and a quorum are the same few

The founder's feeling: "a large share of the BEHIND positions will be run by custodian-like parties that also sit
on the committee". Read at its worst (keys are cheap; no rule tells them apart). **What stops being true**: a
fronter's check stops nothing, since it is the liar; a kept price is the quorum's own (1.4 holds against users and
strangers only); a silence or a refused citation (K1, K2) favours the side behind that keeps its claims and delays
its counterparties' to their last strike; a lying quorum takes every box it faces, and here it faces most of them
as the owner that liquidates them (decision 5), the liquidated margins landing in ITS OWN reserve, which the dispute period holds
but which it withdraws out later at true prices unless a verdict ties them. **What is better**: the liar has something
to take back, its member's stake and its reserve. A reserve is answerable for a member's lie only if it names the member
itself (a pledge the book shows); unnamed, only the stake answers, so 15.29's stake restated on this basis is no
longer a fifth of the gross for payouts the dispute period voids, but **the box margins the quorum's markets face: 5.5 % of
that gross at the runs' terms, 1.0 % at a hundred times**, paid back at the true price only where someone kept it.

| Bound | Holds when the committee is the parties behind |
|---|---|
| a side in the box loses its box and no more; a bilateral position whose other side is not one of them | yes |
| "no price since S" ends a silence after Q at the last strike | yes (the move since goes to whoever lost, K6) |
| the rate at maturity | yes, as a pace |
| the dispute period W against a verdict; the stake's restitution | only if the judge's stake is not theirs too |
| the price kept at payment; a fronter's check; a committee named per position by both sides | no: only as good as the committee's independence, which nothing on chain shows |

**Shown to a user in the box** before it signs: the committee of the terms, each member's weight and stake, the
judge's stake, and the sentence "the party behind you may hold seats of it; nothing can show it does not". **What
removes it**: a price carried in blocks by miners (`DESIGN-COMMITTEE.md` 1027-1065, the founder's end state; what
it needs is not established) is attested by work that a custodian cannot hold as cheaply as keys, so the party
behind is no longer the price; until then every protection of this paper against a quorum is a limit.

## 4b. Each side in the box or behind (the founder's frame)

**Read so**: a side's margin is (a) IN THE BOX: coins in the position, bounded to it; or (b) BEHIND: one reserve of
that party's, held to a requirement on its own net and gross ledger, behind all its legs with all its counterparties:
what a reserve is for its owner today. Each position stays one-to-one. (box, box) is the bilateral position; (box, behind)
is the reserve-backed position (the user in the box, the owner behind; the user is paid as far as that reserve holds); (behind, box) is the same position read the other way:
a trader that wants to be behind opens a reserve of its own and its counterparties enter reserve-backed positions under it
(its entries it signs as owner: they are its own trades). (behind, behind) is new.

**Sound, and what it needs.** The family is sound where "behind" is a rule a counterparty can read (the requirement,
the call, one share at default) and where what a reserve pays cannot be taken by a lie: the claim of 1 to 4. What a
reserve's holder carries today, and what of it an ordinary party behind must:

| Duty of a party behind | Today (the owner) | Behind, light |
|---|---|---|
| signs every entry (`KpfBackedOpenLeg`, 14.3) | yes | stays, and is no burden: each entry is its own trade, carried by its order |
| keeps a ledger (rows, `owed`) | scripts, by ledger notes anyone applies | the loop applies its ledger notes (a keeper's fee) |
| held to the requirement | a withdrawal no higher, a call below the lower level, by anyone | the script; the loop warns and adds coins |
| watches its positions' statements; answers disputes (K1) | its loop | its loop, as any side of a bilateral position (600 DAA); **no watch for payments** (1.4) |
| one entry a max delay; four markets a reserve | yes (W3; `DESIGN-SHARD-SERVICES.md` 3.1) | stays: a party of more markets holds two reserves |
| the least reserve | the requirement and 1 KAS of carrier | the same, at the rule below |

**The requirement of a party behind** (`a_party_behind_...`; `reserve.rs` 1339-1366): as built the gross's rate is
asked on the whole gross, so one leg one way is asked 8.63 % where the box asks 5.5 %; behind is then DEARER for a
one-way trader. With the gross's rate on the part of the gross that is set off alone, one way is 5.5 %, long and
short of one market 6.26 % of a side (11.0 in two boxes), long 1 and short 0.5 5.88 % (8.25); S1, what the gross's
rate is for (17.8f), holds over 200,000 random books and closes (asserted); the worked reserve falls from 2,132 to
1,631 KAS. Legs of different markets save nothing: the requirement adds up by market (17.4; N7).

**What a counterparty of a side behind is promised, and sees before it enters**: the reserve's coins over its upper
and lower levels on its net and gross; what it owes in claims; whether it is called; W and the best fronting quote;
the rate at maturity; its committee and stake (3e). It is promised a rule and no coins: its gain is a claim on that
reserve, paid after W as far as the reserve holds, and at a call at one share with every other counterparty of that
party. **It shares that party's default with them: an unpaid gain is not coins** (`DESIGN-WHOLE.md` 3.3). So it is
accepted leg by leg, knowingly: an order says "a side in the box only" or "behind accepted, at this multiple of the
requirement" (a field of the order's terms, both orders hash).

**Both sides behind.** Nothing is in the box; every payment either way is a claim, kept and capped, against the
loser's reserve: a lie of a price takes nothing, and K8 closes (no coins of a side's leave a box). Each reserve counts
the leg by a ledger note of its own (an entry writes a ledger note to each; each applies its own; no script reads two reserves),
with 14.4's lag between, during which neither may withdraw. A default of one reserve is a call on it: every leg of it
liquidated, one a block (forty in 4 s, 3.1), each counterparty's gain a claim at one share; a counterparty behind
counts that claim at nothing until paid, so one default can call the next: **the cascade is the price of being behind
on both sides**, and the book must show each reserve's other counterparties' size.

**Active and passive** (the founder: "users are active, a shard is passive"): a second axis, separate from where.

| | Active: it chooses each leg and its time | Passive: it takes what comes, by a rule set once |
|---|---|---|
| **In the box** | a trader in a bilateral position. Runs its loop; signs orders, withdraws, closes. Risks its pot to an undisputed lie (T29-9); its counterparty pays 65 % of a 10 % jump on the counter margin alone (P1). Promised: the margin in the box. Dispute period: not needed (a withdrawal in a statement's life). **Built** (steps 1, 2 of the bilateral form); with strangers after step 3 | a resting order (`KpfOrderPlace`), filled by anyone's match or a taker's fill (step 3). Passive only until filled: after that a box asks a watch, or a delegate (step 7). Earns its limit's spread |
| **Behind** | **the founder's wish**: a trader with one reserve, legs with several. Runs its loop and tops up; signs its own entries. Earns its trades and the netting within a market (6.26 % for a hedged pair). Risks a call closing all its legs; its counterparties share its default. **Served most by this paper**: its counterparties' gains paid at once by fronters while its coins stay behind. Built as the reserve-backed form; safe after step 1 and the claim; the narrower requirement and (behind, behind) wait | a liquidity provider: a reserve by rule. **Not yet a form** (W's verdict): a chooser closes at the tolerance's best price (W1, +23.8 bp a leg; step 4's one-sided check closes it, at 7 to 15.5 bp to honest users, W6); fills of its own requests (W2); one entry a max delay locks withdrawals (W3, quiet dispute periods); a lean paid only at entry (W4); next-grid-time fills checked on one side (N5); at a hundred times no spread above 9 bp (N6). Earns +0.06 to +0.30 % a day where requests are filled; an owner that does nothing against a crowd 80 % one way and jumps of 10 % loses 0.59 % a day, 37.5 % at the worst (W7; a lean of 25 bp: 15.2 %). The claim serves it (no watch for payments); it waits `KpfTEnterR` and a decision |

**The trade-offs, one by one** (each the founder's):

| Question | Options and costs | Recommended |
|---|---|---|
| 1. The requirement of a side behind | as built (8.63 % one way: dearer than the box) / the gross's rate on the set-off part (5.5 %; 2,132 to 1,631 for the worked reserve; S1 holds) / a multiple shown | **the set-off part**, read by a reviewer against 17.8f first |
| 2. W, and fronting relied on | a day (voids a 13-h lie; fronters 0.08 %) / 13 h (no room to charge) / none (the payout limit alone, waits) | **a day; fronting for promptness, never safety** |
| 3. The price kept at payment | kept (no watch; a signature and 0.02 KAS a payment) / by citation (a watch within two epochs) | **kept** |
| 4. One-sidedness priced | a lean in script (W4's hole) / a holding fee (15.19) / the requirement on the net alone | **the requirement and the owner's fee; a lean only with a rule reserve** |
| 5. Who may be behind | anyone / a least reserve / reserves only | **anyone, at its requirement and the carrier**; the order chooses |
| 6. A side behind's counterparties at its default | one share (14.6) / older claims first / a cover | **one share, shown** |
| 7. The payout limit beside the dispute period | at maturity (bounds a late verdict: 48 h, 129 % not 203 %) / dropped / at payment as decided | **at maturity** |
| 8. What the book shows | the reserve over its levels, claims owed, W, the best quote, the rate's level, its other counterparties' size, called; an order's "box only" | **all of it** |
| 9. Both behind | now / after the claim is built and read | **after**: a new length (the 216 bytes: 2.1 row 11) in seventeen scripts |

**Decision 9 said again?** Yes. "Hardened as it is, not made again along the dial" was taken when "behind" meant
waits (P4); in this frame the reserve-backed form IS (box, behind), and an ordinary trader behind is its owner. The
smallest path: the 75 with step 1 (as decided); the claim (6) in place of step 5; the narrower requirement (one
function and the scripts that count it, to be listed); orders that say "box only" or "behind accepted"; then
(behind, behind) by the 216-byte length. The ten scripts of the bilateral form are (box, box) and do not change.

## 5. The capital, in the whole design's table

`DESIGN-WHOLE.md` Part 3's columns, with the last reading's corrections (Z4: twice the requirement is not "about
pairs"); forty users of 1,000 KAS, balanced / 70 % one way, the runs' terms:

| Form | Coins a user holds | Coins a clearing party holds | An undisputed lie takes | A lying quorum takes in 13 h | A winner at a jump of 5 % / 10 % | Who runs what |
|---|---|---|---|---|---|---|
| **10. A side behind, paid by claims that mature (W a day, the price kept, fronted; the rate at maturity)** | in the box: 5.5 % / 1.0 % at entry, the least bond, no fifth; behind: 5.5 % one way, 6.26 % a hedged pair in one market (the narrower rule) | **the requirement alone, 1,252 / 2,132** (1,631 at 70 % by the narrower rule), no multiple; beside it, fronters' coins for a day, outside: 783 to 2,653 on the path, 1,400 / 2,800 at the jump | of payments nothing, with no watch; by no payer its own coins (K8) | of payments nothing where the verdict comes within the day; liquidated margins (2,200) stay in the reserve, not priced back; 48 h: 1.3 times the reserve | at once with a fronter, less 0.05 to 0.2 %; without, after a day, then the rate's queue (10 %, 70 %: half 18.8 h more, 0.3 % never). At a hundred times the reserve holds 14 to 23 % of a 10 % jump | the holder's tool asks the note and keeps the price; fronters check and buy; the party behind tops up and answers its positions' disputes; no watch for payments |

**Does it give "one bond behind many accounts" back as `GOAL.md` wrote it?** To a degree. A clearing party, or any
party behind, holds one reserve at its requirement behind its positions with many counterparties, a lie of a price
takes nothing from it, and its winners are paid at once by fronters, so (i), (ii) and (iii) are had together for
prices. It is not a bond "touched only at its default" (`GOAL.md` 47): every gain is paid out of it after a day,
fronters' coins stand beside it for that day, and between two parties both in the box nothing changes.

## 6. Against what was decided on 3 December

**Decision 7** (the payout limit, 5 % and 2 % an hour). Not replaced, moved: **a dispute period and a rate**, the rate applied
at maturity in the one script that pays. Its role shrinks from every lie to a verdict later than W (48 h: 129 % of
the reserve where the payout limit alone lets 165 %, the dispute period alone 203 %). Its cost moves from users to fronters (a
day's claims at a jump wait in its queue after maturity) and from thirteen payers to two. **Decision 10** (the goal's
item deferred): to be said again, as "one reserve behind many accounts, by claims that mature": the founder decides
whether that is the item it meant.

**The order of building.** Step 1 is needed either way, confirmed, and its grid line (Z2) matters more: a claim's t0
must be a time members sign. Steps 2 and 3 (bilateral positions) do not change. Step 4 (the twin) is still needed (H3), lighter:
no bond of a fifth; it writes t0 and the price into the ledger note. **Step 5 becomes the claim**: `KpfTKeep`, `KpfResPayIou`
changed, the payers writing claims, `KpfTClaimPass`, `KpfTClaimVoid`. "Nothing of worth in a shard before step 5"
reads "before the claim". The narrower requirement and both sides behind come after, each by a decision.

## 7. What the founder is told

1. Your frame holds: every position is between two; each side's margin is in the box or behind; behind is one reserve
   under your own ledger, which is what a reserve's holder has today. Anyone may be behind; each counterparty accepts it.
2. What makes behind safe without making winners wait: everything a reserve pays is a claim paid after a day, and
   only once its price is on chain; a winner sells it at once to a fronter for about 0.05 to 0.1 % and 0.03 KAS.
3. A false price is then never paid, and nobody must watch for it. A lying committee's payments are cancelled if
   its verdict comes within the day.
4. Restitution alone would not do it: the proof of a price is gone in ten minutes and a liar's coins at once; the
   day is what keeps something to give back.
5. At a jump of 10 %, 2,800 KAS of fronting beside the reserve pays every winner at once; the payout limit would need
   42,800. On an ordinary day the two cost about the same.
6. Behind costs a one-way trader 8.63 % as built against 5.5 % in the box; with one rule changed, 5.5 %, and a
   hedged pair in one market 6.26 % against 11. Different markets save nothing.
7. A counterparty of a side behind shares that party's default with its other counterparties: an unpaid gain is not
   coins. The book shows the reserve, and an order may say "box only".
8. What stays: a withdrawal of your own coins at a false price; a verdict later than a day (the rate you decided, kept at
   maturity, bounds it); users liquidated at a false price are not priced back.
9. Active or passive is a second choice: a trader behind is had from what is built and this paper; a passive
   provider waits the rule reserve (W1 to W7).
10. Yours to decide: the day's dispute period, a committee signature for every payment, the requirement's rule, and whether
    "one bond behind many accounts" comes back as the first item.

## Open for the reviewer

1. Does every coin a reserve pays pass a payer that can be made to write a claim (withdrawals through `KpfStmtApply`'s
   payment entries; `KpfResVoidWithdrawByNote`; `KpfBackedPayVaultNote`; a call close paying a fee)? Which pays a key directly?
2. Can a verdict be read by a script and tied to a kept price's (committee, market, t0)? `judge.rs` 579-580 delivers
   it to the object the charge names: is that object a kept price, or a price note?
3. The narrower requirement: does anything beyond S1 (a call close, the band, `KpfBackedOpenLeg`'s gate) rest on the
   gross's rate being asked of a one-way book?
4. The kept price's `t0` within one epoch after a claim's own: is the edge (0.71 % at the 99th) worth it against
   "after Q at the last strike" alone?
5. Does the cap (the legs' gain at the kept price) fit `KpfResPayIou` for six legs with options, or only futures?
6. The rate at maturity lets coins received fill its level (H6): does a false liquidation's coin then leave at once after
   W, as 2.10 (3) feared at payment?
7. Is `KpfPriceWriteExpiry` itself the kept price (its `t0` any time, `KpfPriceWriteExpiry.sil` 21-24), so that no new script is needed?
8. A fronter that checks the feed refuses a quorum's lie; does a lie within the fronter's band but beyond the
   charge's (D11) leave fronters holding voided claims?
9. Both behind: is the cascade of 4b bounded by anything a script holds, or only by what the book shows?
10. The worst flow (every gain out in its epoch) makes a day's dispute period dearer than the payout limit: is it the flow to
    size fronting by?

## What changes in which script

| Script | Change | Size (estimates; nothing compiled) |
|---|---|---|
| `KpfResPayIou` | pays a claim only after `matures`, with a kept price of `priced` within the tolerance, capped at the legs' gain, through the rate | 1,070 to about 1,800 bytes |
| `KpfResCallPay` | the same under a call | 2,461, about 400 more |
| `KpfResApplyLeft`, `C`, `D`, `DC`; `KpfResApplyLeftMany`, `C`, `D`, `DC`; `KpfResApplyMark`, `C`; `KpfBackedExpireLeg` | no payment: the whole ask a claim with `matures` and `priced` | the payment output out, two fields in: about nothing |
| `KpfStmtState` (2,014 in the working tree) | a withdrawal's payment entry a claim | some 40 more |
| `KpfTChangeC` (step 4, new) | t0 and the price in the ledger note of a close or mark; no bond of a fifth | as step 4 said, less the fifth |
| `KpfResOpen` | W at its least, with 600 DAA | some 40 more |
| the ledger, 21 scripts | the rate's two numbers (27 to 45 bytes), as step 5 planned; or an object of its own (H9) | a constant each |
| **`KpfTKeep`** (new; or `KpfPriceWriteExpiry` as it is) | a price kept: written from a citation while it holds, copied | about 800 (`KpfPriceWriteExpiry` 761) |
| **`KpfTClaimPass`** (new) | a claim, whole or in part, to a buyer that pays in the transaction | about 700 (`KpfBackedHandOver` 614) |
| **`KpfTClaimVoid`** (new) | a claim voided by a kept price beyond its tolerance, or by a verdict | about 1,200, the verdict's reading not designed |
| later: an order's "box only"; the narrower requirement; the 216-byte length for both behind | 4b | to be listed by a reviewer |

The library: 78 as decided, three new: 81 (80 if `KpfPriceWriteExpiry` serves). Step 5 as decided changed thirteen payers by
some 80 bytes each and ten more by a constant; this changes two payers by some 500 bytes, eleven by about nothing.

## Not established

The verdict's reading by a script; `KpfPriceWriteExpiry` as the kept price; the cap for option legs; any size here (nothing is
compiled); the narrower requirement against everything that reads the gross's rate; a day of news (the feed's 56.7
hours have none); how many fronters come, and at what rate; whether members will sign a note for every payment.

## The review of this paper, and what it changes (3 December 2026; one reviewer, with the model run and changed; B1 to B14)

**Where this section and the sections above differ, this section holds.**

**Verdicts.**
- *The frame* (each side in the box or behind): **sound as a vocabulary; it unifies nothing.** It is the two
  built forms read by side, and one layout that is not built. No script of the 75 or of the ten becomes one,
  and to be "behind" is a shard owner's whole job (B12).
- *The mechanism* (claims of a day, kept, fronted): not to be decided on as one thing. It is three separable
  parts: "kept before payment" is a real gain and reverses the goal's third row (B6); "a day's window" rests
  on reading a verdict no script reads (B2); "fronting" carries the whole saving of capital and works on the
  decided allowance too, more cheaply (B1).
- *Decisions 7, 9, 10 of 3 December*: **none is said again now.** Step 1 is neither wrong nor wasted; the
  members' grid matters more under this paper.

| | | What is wrong | Corrected |
|---|---|---|---|
| **B1** | critical | **The saving is fronting's, not the window's.** A note of the rest already carries a key and can be sold. The allowance at the requirement with its queue fronted asks 2,270 to 2,802 KAS in all (by how long users hold), and fronters hold for ten hours at the most; a day's window asks 2,915 to 11,678. At a jump of 10 % the allowance asks 2,033 of fronting, repaid from the jump; the window 2,800, repaid a day later. "42,800" compared fronting with no fronting | The allowance WITH fronting against the window with fronting; a window is to be argued by safety alone |
| **B2** | critical | Voiding a lying quorum's payouts "if its verdict comes within the day" is against the code: a verdict lives in the charge's own object (`judge.rs` 579-597), which only its own contest, decision and settlement spend; a charge is of ONE member's ONE signed price, where a lie's claims are kept at many times and a kept price records no members; voiding by committee and period would void honest claims that fronters hold. The day was chosen on this alone | The reading of a verdict designed and reviewed first |
| **B3** | high | In the model the shard's owner is the accomplice: "0 % against 129.8 %" counts its own reserve; the stepped users' 2,200 KAS are lost in every form. With an honest owner and a user as accomplice: the allowance lets out 26.6 % and 63.6 % at 13 and 48 hours, the window nothing and 41.1 % | Said by accomplice; users gain nothing of the window |
| **B4** | high | Anyone voids a claim whose kept price is off: during a lie an HONEST claim stated at the feed's price is off the false kept price and is voided (its true gain and its bond lost, its leg gone, and no verdict restores it). "An honest user never meets this" is false | The claim cut to the kept price's gain, or the excess alone voided; restored on a verdict |
| **B5** | high | A watch is still needed: a loser that leaves at a false price takes its margin at once (at a jump of 10 % with the watch down winners get 76 %, and 58 % under the narrower rule, not 99.7); "kept by a note of any time within an epoch after" lets a liar wait and keep the best later price (0.13 % of the leg at the mean, 1.4 % at the most, each time); a user in the box still faces the owner's false steps | Kept at the statement's time alone; said plainly that the watch stays |
| **B6** | high | **Keeping reverses `GOAL.md`'s third row** as amended ("read only where disputed") and the decision of 25 November: one attestation a claim's time is a feed on chain wherever claims are frequent; members cannot be made to sign (K2), which gives custodians a lever (K6) | Put to the founder as a reversal, not as a detail |
| B7 | medium | `KpfTDay` is written from an epoch table's attestation, within two epochs alone, not from a citation within twelve hours; each such object locks 0.2 KAS for good; "perishes in ten minutes" is the testnet committee's parameter | |
| **B8** | high | The narrower requirement's cost was not said: at 1,631 KAS a jump of 10 % is paid 81.8 % (18.2 % never), against 99.7 %: P1's transfer of jump risk again | In the first trade-off |
| B9, B10 | medium | A draw that is a claim is paid before a later jump's winners. With both sides behind, "neither may draw" is a watch's dispute and not a script; a call stated on lagging books stands; **nothing on chain bounds a cascade of defaults**; "accepted knowingly" is the counterparty's own signature over a snapshot the party behind can draw down later | Draws paid last and voided at a call; a rule of exposure to one counterparty, or said that there is none |
| B11 | medium | The discount of 0.05 to 0.2 % is the cost of time alone: it leaves out a void, the shortfall, the queue, and that a jump asks 7 % of the market's gross of fronters at once. An owner that fronts first holds 4,932 KAS, 2.3 times the requirement: the multiple moves, it is not saved | |
| B12 to B14 | medium, low | To be behind "lightly" is the owner's whole list of duties (watch, answer, keep, apply, top up, sign each entry, one entry a lateness, four markets a reserve); the passive cell rests on research that is "not yet a form". Four of the model's tests cannot fail; its rewritten assertion says a day's window costs MORE than the allowance for the very flow that sized it. Trade-offs missing from the founder's list: the account's own coins held too (K8); kept at the time alone; draws last; a limit of exposure where both are behind; seats held by a party behind | |

**What stands**: a proof of a false price perishes at the testnet's parameters, so an optimistic window asks a
watch within two epochs; 15.29's restitution cannot be had; every number of the model was reproduced; legs of
different markets save a reserve nothing; **the sale of an unpaid gain to whoever fronts is the useful idea,
and it works with the allowance as decided.**

**The founder's ten lines, as the reviewer writes them** (these replace part 7):
1. Your frame is a good vocabulary. Being behind is what a shard's owner has today; both sides behind is not
   built. It merges no scripts.
2. Being behind is a shard owner's full job: a watch within a minute, answering disputes, signing each entry.
   Different markets save nothing.
3. The useful idea is selling an unpaid gain to a fronter. It also works with your allowance, where it is
   cheaper: about 2,300 to 2,800 KAS against 2,900 to 11,700.
4. Paying only once the committee's price is on chain stops false payouts, but the committee then signs every
   payment. That reverses the goal's third row. Yours to decide.
5. A watch is still needed: losers who lie, and liars who pick a later price.
6. No script can read a verdict today, so the day's window does nothing yet against a lying committee.
7. If custodians sit on the committee, users lose up to their margins whatever is built. Only an independent
   price (the miners') changes that.
8. 5.5 % instead of 8.63 % is real, but a jump of 10 % then pays winners 82 %.
9. Counterparties of a party behind share its default, and with both sides behind defaults can cascade with
   no limit on chain.
10. Keep decisions 7, 9 and 10. Build step 1. Next on paper: "the allowance, a payment once kept, and the
    sale of a note"; and the reading of a verdict.

