# The judge from the members' own deposit: one deposit, two parts (on paper; a model; 2 December 2026)

> The review sections of this document are records: their names are of their day. See `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

Status: the founder's word of the day, designed and tested in a model. Nothing of scripts is built by it and nothing
is run. Read by no reviewer. Its model is `crates/kpf-protocol/tests/research_judge_from_members.rs` (standard library
alone; seven tests, all pass: `rustc --edition 2021 --test -O FILE -o OUT.exe`, then `OUT.exe --nocapture
--test-threads 1`). Its base is `DESIGN-COMMITTEE-STAKE.md` and its review (S1 to S11) and "Decided": fifteen members a
committee, every weight capped at 2,000 KAS, so a lie needs eleven members; the judge of `JudgeParams::testnet`. Numbers
marked "assumed" are the model header's and were measured by nobody.

**The founder's word.** Told that "the judge fed by the committee's deposit is sound only as separate coins", the
founder answered: "I want them to be THE SAME. Put conditions on it, optimise it, and think it through deeply."

**The answer.**
- **Yes, as one deposit with two parts, each coin in one risk at a time.** The part of a member's deposit up to the
  cap is its weight and its skin, as decided. The part above the cap, once the member pledges it, is judge stake and
  nothing else: stamped with its member, never acquitting its own committee, its age kept, paid from the committee's oracle fees.
- **In that form it is as safe as separate coins**, number for number (a planned lie, two lies at once, a custodian),
  **and safer where separate coins fail in practice**: nobody pays them to stand (S2, S4), they serve once a week
  because a winning stake's age begins again (`judge.rs` 635-636), and the outright bar on a committee's own members
  shuts out its honest minority, the natural witnesses.
- **The caller's first form, the same coin as skin and judge at once, is wrong in three places.** Against a liar that
  plans it adds nothing (the liar moves its excess off the members it will lie with); it shows one coin twice (132,000
  shown where 88,000 can be lost); and its rule that the excess follows the member's fate is escaped by losing a bet to
  oneself for the burn, or, read as S9 reads it, lets anyone freeze the honest judge for 10 KAS a member an hour.
- **What it costs**: a judge lineage and a stake variant (about 13,800 new bytes, estimated), a committee entry, and a
  rent: paying 5 % a year on one cap of pledge asks about 6.4 times the testnet's assumed flow of operations.
- **What no condition fixes**: a verdict weighed in money among a few custodians. A party with more than 4/9 of the
  eligible aged stake (5/9 with C9) upholds its lie wherever it sits, in every form.

## 0. What this rests on

| Fact | Where |
|---|---|
| Fifteen members of (key, weight) in one object; a price needs 6,700 bps of the total weight within the spread | `KpfCommittee.sil` 7-10, 57-91; `KpfEpochTable.sil` 89-106 |
| Every weight capped at a number the committee names (decided, not built); members ranked by deposit | `DESIGN-COMMITTEE-STAKE.md` 1.1-1.3, "Decided" 1 |
| A charge is of one member's one signed price; the committee's holds take its id; at most eight later ids shown | `KpfCommittee.sil` 186-209, 445-465 |
| A verdict takes min(stake, NO); the author (`payKey`) gets a tenth of min(atStake, NO); the rest burned | `KpfCommittee.sil` 300-333, 470-491 |
| A refuted charge does not empty the member; a slashed stake is burned | "Decided" 3, 6 |
| A contest is opened by one free stake aged `ageDaa` before the charge; the first contester sets what is taken | `KpfCharge.sil` 173-202; `judge.rs` 475-499; `DESIGN-COMMITTEE.md` 5a (427-434, C6-F3) |
| Only the trailing side adds stake; the lead changes at 1.25 times; a round is 12 h from each change | `judge.rs` 526-578 (531, 566-569), 124-126 |
| Winners are paid back as new free stakes: their age begins again | `judge.rs` 606-650 (635-636); `DESIGN-COMMITTEE.md` 5a (403-405) |
| A free stake carries no covenant id: anyone writes one | `judge.rs` 410-417, 824 |
| A commitment may be signed SINGLE|ANYONECANPAY, an opening needs ALL | `judge.rs` 500-510, 475-478 |
| A verdict lives in the charge's own object and ends with its settlement: no script reads it | `KpfCharge.sil` 208-263; `DESIGN-BOND-BEHIND.md` review B2 |
| The fee pool pays members by weight, every member or none | `KpfFeePay.sil` 150-167 |
| Testnet: a charge's bond 10 KAS, contested within 36,000 DAA; the judge's least stake 100 KAS, aged 7 days | `committee.rs` 228-231; `judge.rs` 124-126 |
| "A quorum of seats cannot rule on itself" is why the judge is a stake apart | `DESIGN-COMMITTEE.md` 5a (359-361) |
| The judge stands where honest aged stake of about 0.95 of every lie in a week stands ready; nobody pays it | `DESIGN-COMMITTEE-STAKE.md` S2, S4, "Decided" 5 |
| "What secures the vote must exceed what the vote decides"; voters with positions | `RESEARCH-ORACLE-FAILURES.md` 2 (155), 3 rows 8 and 12 |

## 1. Is one coin in two roles as safe as two coins?

### 1.1 What a lie must put at risk today

A lie needs eleven members at the cap: 22,000 KAS at home. A verdict takes no more than the NO its dispute had at risk,
so what the liars lose is what the honest side brings, member by member, within the hour of each charge, in stakes aged
seven days. The model's game (`the_game_of_one_dispute`; asserted): **an honest side that opens with all it has wins
from 4/9 of the stake brought; one that opens with one small stake, the liar answering with all it has, needs 5/9.**
The second is the built game: a dispute is opened by ONE stake (`judge.rs` 475-499) and nothing joins a leading side
(531). So the honest side must stand ready with: an opener of a cap on each of eleven charges (22,000; printed), or
1.25 times the defence on each charge where the liars defend above that (55,000 against two caps a charge). What it
commits is held 13 h undefended and 37 h defended (two changes of lead), and comes back aged anew: it serves once a
week. The liars' cost: the slash, the YES they lose, less the author's tenth where they charge themselves (S2).

### 1.2 Where the first form counts one coin twice

The caller's form: the excess above the cap is judge stake (C1), it is also the member's to lose (C4), and its own
committee is barred both ways (C3).

| | The case | What happens | Removed by |
|---|---|---|---|
| (i) | A liar's excess on committee B defends its lie on A | B's excess is barred from nothing on A; it is at risk for the lie only through the bet: as a plain stake | nothing to remove: it is separate coins |
| (ii) | A member forfeited while its excess wins a bet elsewhere | C4 says the excess pays when it returns. That needs a debt in the committee's state and a way home through the committee. The liar escapes it by losing the bet to its own straw man: **200 KAS a cap** (the burn) | the excess is not skin (D4) |
| (ii') | The same, read as review S9 ("committed with the seat's own charges first": a held member commits nothing) | A charge nobody contests holds a member for an hour at its 10-KAS bond: **4,420 KAS** freeze the 34 honest members of three committees for a lie's 13 h; 18,070 the 139 of ten | the excess is not skin; only NEW pledges wait for a hold (D1) |
| (iii) | The same excess as A's skin and as B's judge depth, two lies at once | shown behind A and B **132,000**; what the coalition can lose **88,000** | nothing is shown twice in D |
| (iv) | An exit queued behind a verdict that does not end | the lead changes only at 1.25 times, so a dispute ends within log base 1.25 of what is brought: 157 h at the least answers against 30,000 (12 changes); under C5 as written the member's own exit waits too | a member's exit does not wait for its pledges (D5) |
| (v) | What the double use buys against a liar that plans | nothing: it moves its excess off the members it will lie with, seven days ahead. On three uneven committees the first form shows a least skin of a quorum of 27,405 to 38,044; what a planning quorum stakes is 18,465 to 19,542 (`uneven_committees_and_what_is_shown`) | |

**So the first form is not wrong because one coin cannot be in two places; it is wrong because the second role it
gives the coin (skin above the cap) binds only honest members and careless liars**, and every way of enforcing it
either opens an escape or a freeze.

### 1.3 The improved form

One deposit a member, under one key, paid by one flow, shown as one thing. Its home part (in the committee's table, as
built) is the member's weight up to the cap and its skin. The member's key may **pledge** what lies above the cap: the
committee moves it out of home into a stake of the judge's lineage, stamped with (committee, member, key). A pledge is judge
stake only: lost in bets, never slashed for its member's lie, never YES on its own committee, its age kept, paid from the
committee's oracle fees by a roll-call. Each coin is in one risk at a time; the deposit is one.

### 1.4 The comparison

From `one_coin_two_risks`: three committees, every member pledging one cap, 5,000 KAS of dedicated honest stake (assumed),
eleven insiders of committee A defending with their own pledge moved to plain stake (planned), a gross of 1,000,000
under A with honest owners (a 13-h lie takes 1.42 % of it: 14,201).

| | Separate coins (B) | The first form (C) | The improved form (D) |
|---|---|---|---|
| Capital that stands idle | a cap at home and P beside, **unpaid**: whether it stands is a hope | the same, paid | the same, paid |
| Honest stake eligible against a lie on A | 73,000 | 65,000 (A's honest minority barred) | 73,000 |
| Cost of a lie on one committee (the liars' net) | -5,599 | -5,599 (a planner's skin is the cap) | **-7,689** (the author's share capped: D6) |
| Honest stake needed; who pays it | 22,000 an undefended lie, 55,000 against two caps a charge; **nobody** | the same; the pool | the same; the pool |
| A second lie in the week (pool of 30,000) | meets 8,000: **+21,398** (age begins again; asserted) | kept age claimed, but a free stake's state is anyone's to write (`judge.rs` 824): forgeable unless a lineage carries it | meets 30,000 again: -7,689 (asserted) |
| Two lies at once (pool of 30,000 split) | **+27,695 each** | the same, and shown twice (132,000 for 88,000) | +27,695 each: one coin answers one verdict |
| A custodian on k = 3 committees: its least share of pledged excess to uphold its lie (planned; one opener / seven, C9) | 0.445 / 0.556 | **0.348** / 0.455 | 0.445 / **0.556** |

**CHOSEN HERE: the improved form (D): one deposit, two parts, each coin in one risk at a time; the part above the
cap pledged as stamped judge stake under a judge lineage** because it is the only form in which no number is worse
than separate coins (asserted against a planning custodian), it is the only form whose judge stake is paid and
serves more than once a week, and the first form's second role binds only those who do not plan.

## 2. The conditions, optimised

| | Rule, as left here | Without it (with `JudgeParams::testnet`) | What it costs an honest member | The caller's |
|---|---|---|---|---|
| **D1** | Weight is min(home, cap). The member's key pledges from home only what lies above the cap, and only while its holds are empty; the pledge lives under the judge lineage J, stamped (committee, member, key). Judging never moves a weight; the epoch tables do not change when a member judges | in the committee's object every commit and settlement spends the committee, which a roll respends every five minutes; a liar with a hold would pledge its home away before its slash | one transaction to pledge; a new pledge waits seven days to serve | **C1 changed** (where it lives; the hold) |
| **D2** | A pledge's age is kept in its state when it returns from a verdict; winnings are paid out as coins to its key, never into the stake | a second lie in the week meets only the stake that did not serve: +21,398 on the base; with winnings kept in the stake, a straw-man cycle mints aged stake (10,000 aged would become 11,800) | none | **C2 stands**, with a lineage that makes it safe |
| **D3** | A stamped stake never commits YES on a charge of its own committee (the charged member's own included); NO on its own committee is open to any stamped stake | with non-signers free on both sides, two clean members of a coalition with 20,000 pledged turn all eleven verdicts (the liars net +22,298); barred both ways, one committee has no member judge at all | an honest member falsely charged is defended by others or by plain stake, not by its own pledge | **C3 changed** |
| **D4** | A pledge is NOT the member's skin: a member's lie is slashed from its home alone (min(home, NO), as built) | the escape for 200 a cap and the freeze for 10 a member an hour (1.2) | none: it removes a risk from honest members | **C4 reversed** |
| **D5** | A committed pledge is a receipt until its verdict: one output, never committed twice, not unbonded. A member's exit does not wait for its pledges | a stall would hold the member's exit | none | **C5 kept for the stake, dropped for the member** |
| **D6** | The author's share of a slash is min(a tenth, the charge's bond) | the liars charge themselves and take the tenth: the honest NO must be 95.1 % of their stake; at all of it they net -969 (S2) | an honest author of an undefended charge earns 10 KAS, not 200 | added |
| **C8** | For 6,000 DAA after a charge is accepted only a stake of its author (`payKey`) may open its contest | a liar opens every honest charge first with 100 KAS: nine charges in flight a member take 900 a round, not 2,000 (`DESIGN-COMMITTEE-STAKE.md` 1.5) | the author must open within ten minutes | added |
| **C9** | An opening may hold up to seven stakes, each signed SINGLE\|ANYONECANPAY as a commitment is | one stake opens: the honest side needs 5/9, not 4/9; a custodian upholds its lie from 0.445 of the pledged excess, not 0.556 | none | added |
| **C10** | A share of the oracle fees is paid to aged pledges, up to one cap a member, claimed by showing the stakes (part 3) | nobody stands (S2, S4) | one claim transaction a week | added |

**(a) A cap on what one member commits to one side of one charge: rejected.** Members are scarce, but stake is not: a
whale judges with plain stake, or with the stamped stakes of a committee of its own (any lineage of the template is a
committee to a script). Against plain stake the cap binds the honest side alone: four witnesses with three caps each and
J0 hold every verdict until the liars bring 27,500 uncapped and only 16,300 under a cap of one cap a member
(asserted). **Stake that is not a member's keeps judging**: a ban would be a costume (a committee of one's own), it is the
judge that bootstraps a new committee, and on one committee it is the only YES there is.

**(b) Its own committee.** Forbidden outright, a committee's honest minority cannot oppose its quorum, and on one committee
there is no member judge. Allowed to non-signers on both sides, a coalition keeps two clean members and acquits itself.
**The asymmetry decides it**: NO on one's own committee can only raise one's own slash, and with C8 and D6 it can
neither cap an honest verdict nor earn a tenth; YES cannot be made safe by any proof, because a co-liar's signed
price agrees with the charged one exactly as an honest colleague's does when an honest member is charged falsely. (A
witness proof for NO, a member's own signature of the same time two spreads away, which a liar could give only by
signing two prices and being forfeited, was considered and is not needed once C8 and D6 hold.) Against today's judge
it is never worse: it adds the minority's NO and removes no stake that judged before. **What the YES bar buys is not
capital** (liars hold plain stake for their defence) **but the pay**: paid stake never acquits its own committee.

**(c) Kept age, abused.** A stake recycled through wins against its own straw man keeps the age it had and gains
none: winnings leave as coins. Holding the pool busy is the stall of (e). Kept age also helps an attacker
whose false NO nobody answers (K5): it may strike every 13 h, not once a week. The answer is the market: an
unanswered false NO is 0.9 of itself to whoever answers YES at 1.25 times, and every honest member's tool answers.

**(d) The self-charge.** The smallest change is D6. On S2's allotted base (the liars took 18,831; reproduced) the honest
NO needed falls from 95.1 % to 86.1 % of the liars' stake, and at all of it the liars net -3,059, not -969 (asserted).
A self-charge then loses: the member loses the 100 its own opener brings and its author gets 10 back. "No tenth where
author and seat share a roster" cannot be held: keys are cheap.

**(e) Stalls.** The model's `stall` (the liar answering at the least; 40,000 honest):

| Honest answers with | against 10,000 | against 30,000 | the most honest stake held |
|---|---|---|---|
| 1.25 times (the least) | 8 changes, 109 h | 12 changes, 157 h | about 29,000 |
| 2 times | 4 changes, 61 h | 6 changes, 85 h | about 31,000 |
| all it has | 2 changes, 37 h | 2 changes, 37 h | 40,000 |

All at once ends a stall the liar cannot win in two changes (asserted) but holds the whole pool for 37 h, which a
decoy buys for one answer, 2,500 KAS. **No bound in the scripts** (mu bounds rounds already); the tool answers with
enough that the next retake would need more than all aged eligible stake not known to be honest, and the pool is
sized for one more lie than it expects.

**(f) A member that judges wrongly loses its bet, not its weight.** Under a bought judge every honest witness that
opposed the lie loses its NO; with its weight lost too, a coalition would fill four members of A for 8,000 KAS and hold
it fifteen of fifteen: the reason decision 3 refused emptying a member.

**(g) No duty.** An honest NO on an undefended charge earns its stake back and, under D6, 10 KAS; on a defended one,
0.9 of the YES it beats. The standing pay of C10 does not depend on judging (lies are rare; a rule "paid only if
committed in the last N charges" pays whoever stages charges). The tool opens and answers by default.

## 3. Income: what makes a deposit above the cap paid

Oracle fees of 2,000 operations a day at 0.002 KAS are 0.241 KAS a member a day (assumed flow; S4): by weight alone a deposit
of 2,000 earns 4.39 % a year, of 4,000 2.20 %, of 20,000 0.44 % (`income_for_excess`).

| Pledge a member (m caps) | r | Share of today's pool it would need | The flow that pays a member its cap and its pledge at r and 1 KAS a day of running | The pledge's share of that pool | Or oracle fees an operation at 2,000 a day |
|---|---|---|---|---|---|
| 0.5 | 5 % | 57 % | 11,725 operations a day | 9.7 % | 0.0117 |
| 1 | 5 % | **114 %** (asserted above 100) | **12,864** | **17.7 %** | 0.0129 |
| 1 | 10 % | 228 % | 17,417 | 26.1 % | 0.0174 |
| 2 | 5 % | 228 % | 15,141 | 30.1 % | 0.0151 |

**On the testnet's flow no share pays one cap of pledge at 5 %.** At the flow of the second row, a deposit of 2,000
and one of 4,000 pledging 2,000 both earn 5 % net of the running cost; a deposit of 6,000 earns no more (m = 1).
**Idle whales**: one member pledging 100 caps would take 88 % of an uncapped judge share; at one cap a member, 6.7 %. A
liar's pledges are paid too: the rent covers every member's standing stake, as UMA's emissions cover every voter.

**CHOSEN HERE: C10: a share of the oracle fees to aged pledges up to one cap a member, claimed by showing the stakes; the share
set with the committee at its genesis (17.7 % at the flow that pays 5 %); until the flow exists, the share is said to
pay less than the cost of capital** because it is the first thing that gives the founder's reason to deposit above
the cap (S4) without paying for idle coins, the cap a member stops whales farming it, and a roll-call is the one test
of standing stake a script can hold.

## 4. The custodian case

The same few parties sit on every committee. A custodian holds eleven of fifteen members of every committee (so it can lie
anywhere) and the share e of all pledged excess (P = one cap a member). The least e at which its lie on one committee is
upheld on every charge (`custodians_on_k_committees`; "planned": its stake moved and aged seven days ahead):

| | k | (A) built | (B) separate, planned: one opener / seven (C9) | (C) first, one opener: unplanned / planned | (D) improved, one opener: unplanned / planned |
|---|---|---|---|---|---|
| J0 = 0 | 1 | 0 (no honest stake) | 0.556 | 0 / 0 | 0.964 / 0.556 |
| | 3 | 0 | 0.445 / 0.556 | 0.459 / **0.348** | 0.546 / 0.445; 0.653 / 0.556 with C9 |
| | 10 | 0 | 0.445 / 0.556 | 0.445 / 0.419 | 0.471 / 0.445; 0.582 / 0.556 with C9 |
| J0 = 20,000 | 1 | 0.834 | 0.917 | never / 0.834 | never / 0.917 |
| | 3 | 0.278 | 0.544 / 0.679 | 0.593 / 0.464 | 0.667 / 0.544 |
| | 10 | 0.084 | 0.475 / 0.593 | 0.478 / 0.450 | 0.502 / 0.475 |

**Read so.** A custodian that plans meets the same judge under D as under separate coins (asserted); the bar binds
only one that does not plan. The first form is worse than separate coins against a planner (0.348 against 0.445),
because its bar shuts out A's honest minority while the planner's stake is elsewhere. C9 raises the threshold by a
ninth in every form. On one committee the first form has no member judge (0), and D's 0.964 unplanned only says that a
custodian whose stake is all barred wins where the honest pledges are too thin to open a charge. A custodian with eleven fifteenths of members AND pledges wins every verdict at every k and nets
+25,893 (k = 1) to +34,001 (k = 3, 10) on a gross of 1,000,000, taking 19,800 of honest NO; just below its
threshold (k = 10, e = 0.435) it loses its 22,000 of skin and 130,493 of YES.

**What no condition fixes: a verdict weighed in money among a few custodians.** Above 4/9 of the eligible aged stake
(5/9 with C9) a party upholds its lie wherever it sits, under every form. **What the user is shown**, per committee and
before it signs (`market risk`): the least skin of a quorum and the fewest members that make one; the aged stake eligible
for NO and for YES on that committee's charges, each by key, with the largest holder's share against 4/9 and 5/9; the
dedicated stake; all against the gross the tool sees under the committee; and "keys are cheap: nothing shows that two
keys are not one party".

## 5. One committee only (the testnet today)

| | The judge | An undefended lie (the liars' net on 1,000,000) | Defended with a cap a charge |
|---|---|---|---|
| (A) built, J0 = 5,000 | the dedicated stake | +9,707 | lost |
| (C) first form | the dedicated stake (the committee barred) | +9,707 | lost |
| (D) | the dedicated stake and every member's pledge on NO | **+1,320**; pays above 907,042 of gross | lost; held with **10,000** of dedicated stake beside the four witnesses |

**CHOSEN HERE: both: until the committee's scripts are next opened, the built judge `kpf committee judge 1` with members
holding plain judge stakes beside their members (no script, as STAKE part 4 chose); at the next opening (with the cap),
the judge lineage with the committee's own pledges on NO and plain stakes on both sides** because on one committee only the
committee's own minority knows the price at once, and nothing but plain stake can defend there.

## 6. Where it lives and what changes

### 6.1 Where the part above the cap lives

| | In the committee's one object | Stamped stakes under the committee's id | **Stamped stakes under the judge lineage J** |
|---|---|---|---|
| Contention | every commit and settlement spends the committee; a roll respends it every 5 min; join, top-up and leave wait 20 DAA | none at commit | none at commit; a gate (several copies) at entry |
| Age | the object is never seven days old: age would sit in its state | a UTXO's age; kept age forgeable by any committee's genesis, which may write any outputs of its new id | a UTXO's age, then kept in state, trusted: J's genesis is checked once off chain, as a committee's is (`committee check`) |
| What the contest reads | a committee input, which `KpfStake` refuses as stake | the stake's own state | the stake's own state, and the dispute's copy of the charge's committee id |
| Ids in one transaction | R and the charge's X at every commit and settlement | R and X; every reader of R's id widened (S8) | J and X; R and J only at a pledge (as `slash` holds R and X today) |

**CHOSEN HERE: under the judge lineage J**, the only place where kept age and stamps cannot be forged.

### 6.2 The objects and entries

- **The committee** (`KpfCommittee`, with the cap): `pledge(i, amount)`, the member's key, ALL: no hold on member i, home
  minus amount at least the cap; the gate in the same transaction writes the stake. `rewardOf` takes the bond as a
  bound (D6). Charges, slashes and clears as built (the home alone).
- **The gate** (`KpfJGate`, new, J, four to six copies like epoch tables): writes a free J stake with its age unset;
  stamped (R, i, key, amount) only where the committee's `pledge` is an input, read by its tag and arguments.
- **The stake** (`KpfJStake`, a variant of `KpfStake`): free, unbonding and receipt under J, the dispute and pool
  under the charge's id as built. State adds the stamp (72 bytes) and `since` (8). Open takes up to seven stakes
  (C9) and copies the charge's committee id from the charge input's signature script, at fixed offsets, as a claimant
  reads an epoch table (`DESIGN-COMMITTEE.md` 2, 112-116). A deposit refuses a stamped stake on YES whose committee is the
  charge's (D3). A receipt records `since` (the stake's acceptance DAA where unset); a winner returns as a J stake of
  its principal with that `since`, its winnings to its key (D2); `show` re-creates a stake unchanged for a claim.
- **The charge** (`KpfCharge`, new generation): the author's window (C8): the opener's owner is `payKey` before
  `born + 6,000`; its judge template the variant.
- **The pot** (`KpfJudgePot`, new, under R): `KpfFeePay` sends it the share; `claim(i)`: member i's key, the stamped
  stakes shown, member i's key read from an epoch table as `KpfFeePay` reads one; pays rate times min(shown, one cap)
  times the days since its last claim (15 times 8 bytes of state).
- **Forfeit and exit**: as built, on the home alone. A pledge leaves by unbonding (seven days); a member's exit does not
  wait for its pledges.

### 6.3 Ordering without reading a verdict

Nothing has to read a verdict (B2's limit stands): a pledge is not skin, so no returning stake asks its member's fate.
The one order kept, "the slash comes first", is the committee's own: a held member cannot pledge, and its home cannot leave
while held (as built). The first form's C4 would need what B2 forbids: a debt in the committee's state, the stake home
through the committee (contention), or a debt copied into every epoch table (every reader's offsets moved: S8).

### 6.4 An honest member's tool

Watches the charges of every committee under the judge and replays each charged price against the feed definition
(M7); opens, as author, a charge against each false signed price within ten minutes (C8), seven pledges to an opening
(C9); answers any unanswered false NO with 1.25 times; answers with enough that the next retake needs more than all
aged eligible stake not known to be honest (2(e)); never commits YES on its own committee (refused anyway); holds a
little plain stake for its own defence; claims the pot weekly; withdraws by unbonding.

## 7. The break-even rows

The row "two thirds of the committee's weight" of `ACCEPTANCE-BREAK-EVEN.md` (`the_two_thirds_row`; pledges of one cap
a member, J0 = 5,000; the gross under the lying committee above which a 13-h lie pays, honest owners / owners accomplices):

| | Before (as decided; nobody paid) | After (D, with D6, C8, C10) |
|---|---|---|
| One committee, no custodian | any gross with no honest stake standing; with 22,000 aged standing unpaid 1,394,258 / 286,123, once a week | undefended 907,042 / 186,139; defended with a cap a charge, **any gross** unless 10,000 of dedicated stake stands beside |
| Three committees, no custodian | as above | **1,541,429 / 316,324**, every lie (kept age; asserted) |
| Ten committees, no custodian | as above | 1,541,429 / 316,324 (the skin bounds it, not the judge) |
| One, three or ten, a custodian with 11/15 of members and pledges | any gross | **any gross**: it upholds every verdict and takes the honest NO |

**What the design does not move**: a third that is silent (refusing is uncharged; `DESIGN-COMMITTEE-STAKE.md` 6.1);
bilateral positions (a lie takes the pot at any size); the margins of users whose reserve's holder is the accomplice (the
second column's 6.92 %); a custodian above 4/9.

## 8. What else could stand as judge stake

The founder: "Suppose people who are NOT on a committee may judge too: what is it that they lock?" Six tests: (a)
NEUTRAL: does its natural holder gain from a false price more than it stakes (a position p gains p times the false
move: UMA's voters with positions, `RESEARCH-ORACLE-FAILURES.md` 1.5, row 8); (b) promised to nobody else while
locked; (c) THERE at a jump, when lies and jumps come together; (d) can be AGED seven days, and can be split over
keys; (e) who PAYS for it standing; (f) its holder KNOWS the true price.

| Source | a | b | c | d | e | f | Usable if | Rank |
|---|---|---|---|---|---|---|---|---|
| 1. A stake of its own (`KpfStake`) | unknown: anyone | pass | pass | pass; splits freely | **fail**: nobody | if it runs a feed | paid, or as the bootstrap | 2 |
| 2. A member's pledge (D) | pass on others' committees; barred YES on its own | pass (not skin) | pass: members are online | pass; kept age; one stamp a member | pass: C10 | **pass**: members sign every grid time | as designed here | **1** |
| 3. A user's margin | **fail**: it holds the position | **fail**: the counter margin is the counterparty's; the surplus pays winners at a jump (`DESIGN-RESERVE-BEHIND-PAIRS.md` P1) | **fail**: stressed at a jump | fail: respent at every step | the user | no | never | never |
| 4. A reserve's reserve above requirement | **fail**: the owner is its users' counterparty (STAKE S6) | **fail**: it pays winners under the payout limit | **fail** | fail: respent by every payer | the users' rent | maybe | never | never |
| 5. An Executor's standing coins | mixed: whoever takes a side by hand-over holds a position (the earlier family's executor: `DESIGN-COMMITTEE.md` 161-163); a matcher holds none (778) | **fail** if the same coins post its dispute bonds (`--bond-max`, `THREAT_MODEL-WHOLE.md` TK4) | **fail**: a jump is when it posts most bonds | pass as a stake apart; many keys | its fees | **pass**: it watches prices | a J stake APART from its working coins, held by a key with no position under that committee | 3 |
| 6. A fronter's capital (not built) | **fail**: it holds claims priced by the committee it would judge (`DESIGN-BOND-BEHIND.md` 2) | **fail**: lent for a day | **fail**: in demand at a jump | fail: turns daily | the discount | partly | never as working capital | never |
| 7. Miners (the end state) | pass as far as known | not coins | pass | **fail**: hash power is rented, not aged | block rewards | no, unless asked to write prices | not a judge stake: it replaces the question (`DESIGN-COMMITTEE.md` 1027-1040) | apart |

**There is no standing bond of an Executor today**: it posts a bond with each statement and dispute (`--bond-max`),
and gets it back. An "Executor's bond that is also judge stake" would be source 5's double pledge: the coins it
needs for bonds at a jump are the coins a lie at that jump would lock. As a separate J stake of its own key it is
source 1 held by a party that is online and watches prices: welcome, and paid only if it holds a member.

**CHOSEN HERE: beside members' pledges, plain stakes of the judge's lineage, whoever holds them (sources 1 and 5 as
stakes apart); never margins, reserves or fronting capital** because those three fail the double pledge and the jump
together: the coin a lie would lock is the coin the same moment needs, and their holders are the parties.

## 9. What the founder is told

1. Yes: one deposit per member can be both the member's stake and judge stake.
2. In this form: up to the cap it is the member's weight and what a lie of that member loses, as decided.
3. Above the cap the member pledges it as judge stake: stamped with its member, paid from the oracle fees, its age kept.
4. Each coin is in one risk at a time: a pledge is lost only in bets, never for its own member's lie.
5. A pledge never acquits its own committee; it may always oppose it, so a committee's honest minority can judge it.
6. Two small fixes go with it: a self-charge earns at most the bond, and a charge's author opens its contest first.
7. It buys: a judge that is paid to stand, serves every lie and not once a week, and shows one number per coin.
8. It is exactly as safe as separate coins against a careful liar: the same coins, better used.
9. It costs: a judge lineage and new scripts (about 13,800 bytes), and a rent: about 6 times today's flow to pay 5 %.
10. It cannot buy: a fair verdict when a few custodians hold more than 4/9 to 5/9 of the aged stake; that waits for the
    miners' price, and until then is shown to every user before it signs.

## Open for the reviewer

1. Is the stamp's trust in J right: can any transaction write an output of J's id other than through the gate, the
   stake variant and a genesis checked once off chain?
2. Does reading the charge's committee id from the charge input's signature script at opening (6.2) hold against a
   charge of another template with the same layout?
3. Is the model's game (the liar answering with all it has; the honest with all, once) the judge's real game, and does
   C9's batch opening change who moves first in a way the model misses?
4. Does D6 leave an honest author enough reason to charge an undefended lie at 10 KAS, given C10's pay?
5. Can C8's window be used by a liar that charges itself first, to hold a member's slash behind eight later charges?
6. D3 lets an honest member's own pledge never defend it: how often does K5 then cost an honest member on one committee?
7. Kept age lets an unanswered false NO strike every 13 h: is "the market answers" enough on one committee?
8. Is a roll-call claim (showing stakes) a sufficient test of standing stake, or does it pay stake that would not judge?
9. Do the custodian thresholds survive uneven pledges and a custodian that concentrates YES on a few charges?
10. Is anything here cheaper as the tool alone (plain stakes, shown by key) until there are three committees?

## What changes in which script

| Script | Change | Size (estimates; nothing compiled) | When |
|---|---|---|---|
| `KpfCommittee` | `pledge` (no hold; home stays at the cap); `rewardOf` bounded by the bond | 17,417 (with the cap about 18,100) to about 18,500 | the next opening of the committee |
| `KpfExit` | `rewardOf` bounded by the bond | 4,639, about 20 more | the same |
| `KpfCharge` | the author's window (C8); the variant as its judge template | about 60 more | the same |
| `KpfJStake` (new; a variant of `KpfStake`, 9,665) | J lineage, stamp and `since`, opening of seven, YES bar, winnings out, `show` | about 11,000 | the same |
| `KpfJGate` (new) | entry to J; stamps from a committee's `pledge` | about 1,200 | the same |
| `KpfJudgePot` (new, under the committee's id) | the share's claims by roll-call | about 1,600 | the same |
| `KpfFeePay` | the share to the pot | 2,075, about 100 more | the same |
| `KpfEpochTable`, `KpfPriceWrite`, `KpfPriceWriteExpiry`, `KpfPriceCite` | none: weights are capped and do not move when a member judges | | |
| `judge.rs`, the tool | the variant's model; `pledge`, `pot-claim`, the watch of every committee's charges, the showing of part 4 | | with the scripts; the showing now |

## Not established

Whether Kaspa limits covenant ids per transaction (every transaction here holds two); the compiled sizes; whether
SilverScript reads the charge's fields from its input at the offsets assumed; the flow of operations and the cost of
capital; the judge's real game and the behaviour of members; whether gate copies suffice under load; the miners' price.

## The review of this paper, and what it changes (3 December 2026; one reviewer, with the model run and changed; J1 to J11)

**Where this section and the sections above differ, this section holds.** Every number of the model was
reproduced; the reviewer's own variants are kept in no file of the repository.

**Verdicts.**
- *"The same coin"*: **not delivered, and it cannot be.** One coin in two risks at once needs either an escape
  (a liar loses a bet to itself: about a tenth) or a freeze (anyone holds the judge for 10 KAS a seat an
  hour); both were checked. What the paper offers is one deposit split in two: the cap stays in the seat, the
  rest is a stake of its own marked with the seat. They share a key, an income and a line on a screen; no coin
  carries both risks, and none of the paper's numbers comes from the sharing.
- *Its claim of safety*: "as safe as separate coins" stands, because it IS separate coins. "Safer in practice"
  is wrong (J1, J2, J3).
- *Build now*: **no.** The tool and what it shows now; the simple form when there are three rosters.

| | | What is wrong | Corrected |
|---|---|---|---|
| **J1** | critical | The model gives two rules to the improved form alone: the author's reward capped at the bond, and stakes that keep their age. Given to separate coins too, one lie nets -7,689 there as well, and so does a second lie in the week. "The only form whose judge stake is paid and serves more than once a week" is false | The improved form against separate stakes marked by the seat's key: equal on every number. What the sharing buys is a display |
| **J2** | high | A verdict of NO slashes whichever seat is charged, honest seats too. Under "never YES on your own roster" an honest seat's colleagues cannot defend it with their pledges: on one roster of four honest seats and no dedicated stake, an attacker with 8,000 KAS of aged stake empties all four and nets +40; under separate coins the same 8,000 empties none and loses 8,000. Kept age lets it be done again every 13 hours | The bar on YES dropped, or replaced by the loss of the pledge's pay where it acquits its own roster; else every honest seat needs a third coin of 1.25 caps |
| **J3** | high | Every dispute in the model splits stake evenly; a liar concentrates. On the paper's own base (73,000 honest) with all-in or seven-pledge openings the liars uphold two charges and net +8,236: the lie pays above a gross of 420,052, not 1,541,429. One roster with 10,000 dedicated: ten of eleven charges upheld, +27,299. A custodian upholds charges at a profit from a share of 0.10 to 0.24, not 0.556 | The tool opens each charge with ONE cap and keeps a pooled reserve; what must stand ready is ten caps and 1.25 of the defence: 47,500 KAS against a defence of 22,000. One roster needs 39,500 dedicated beside its four witnesses. The seven-pledge opening only for making a cap of smaller pledges |
| J4 | medium | "6.4 times the flow" pays every seat's cap, its pledge and a running cost (65 % of it). The pledge's 5 % alone is 1.14 of today's whole pool: the fee an operation from 0.002 to 0.0043 KAS, paid by users. At today's flow a pledge earns 0.78 % a year and every seat's pay falls by 17.7 %. It pays coins for standing, not for judging, and liars' pledges alike | The founder told these three numbers |
| J5 to J8 | medium | The pot pays "days since its last claim" (a pledge made seven days before a yearly claim is paid the year); a receipt under the lineage names its dispute by a DAA score that charges of one block share (a commitment moved to another charge); the pot is a new object under the roster's id, one object respent by every payout; an outside watcher's reward for an undefended charge falls from 200 to 10 KAS a seat, and the dedicated stake one roster depends on is paid nothing | Each to be designed before any of it is built |
| J9 to J11 | low | Two covenant ids in one transaction already pass the engine here (`auditC4_tests.rs`; `auditT29_two.rs`). "132,000 shown for 88,000" is a rule of display. Four of the model's checks cannot fail | |

**What stands**: one coin in two risks needs an escape or a freeze; the author's reward capped at the bond
closes the self-charge's tenth (-969 to -3,059); the author opening first; kept age stops the second lie in a
week; the thresholds of 4/9 and 5/9 for ONE dispute; a custodian holding most seats wins under every form;
section 8's order (a seat's stake, a stake of its own; an Executor's stake held apart is simply the second;
never margins, reserves or a fronter's capital: they are respent at every step and cannot be aged where they
sit; there is no standing bond of an Executor).

**Ten lines for the founder** (the reviewer's):
1. One coin cannot be a seat's deposit and judge stake at the same moment: a liar escapes by losing a bet to
   itself (about 10 %), or anyone freezes the judge for 10 KAS a seat an hour.
2. What can be had is one deposit split in two: the seat keeps the cap, the rest is a judge stake marked with
   your seat. The same key, the same income, one number on a screen; separate risks.
3. Its gains over separate coins come from two rules any form can use: the charge's author paid no more than
   the bond, and judge stakes that keep their age.
4. Separate judge stakes marked by your seat's key can be paid the same way, with less script.
5. "Never defend your own roster" lets anyone with 8,000 to 12,000 KAS of week-old stake empty a lone
   roster's honest seats at almost no cost.
6. Opening each charge with everything loses to a liar that concentrates: the honest side needs about 47,500
   KAS ready against a defence of 22,000.
7. Pay: at today's flow a pledge earns about 0.8 % a year and seats lose 18 % of their pay; paying 5 % means
   about doubling the fee an operation.
8. Against a few custodians that sit on every roster, nothing here helps.
9. Now, with one roster: build none of it. Keep members' plain judge stakes, show by key who holds the stake
   that can judge, stand about 40,000 of the testnet's KAS of your own, and correct the tool's opening.
10. At three rosters: the simple form: separate judge stakes that keep their age, marked and paid by seat, the
    author's reward capped at the bond and the author opening first.

