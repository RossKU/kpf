# Live run 62: the library of the audits of 24 and 25 December, a new committee, and the attacks (testnet-10, 25 December 2026)

The release build of `ab7116a8` (`run/w3/kpf-s62.exe`) and the test-only example (`run/w3/kpf-liar.exe`), on the operator's
own node (rusty-kaspa v2.3.0). The plan is `docs/LIVE-62-PLAN.md`; run script `run/w3/s62.sh`, functions `run/w3/s62/fn.sh`,
`holdmany.sh`; folder `run/w3/s62`; every transaction by hand in `sizes.tsv`. No contract and no crate was changed. The run
script was mended as it went (the list is at the end).

- **The network was busy, not quiet as the plan assumed**: 11,000 to 15,000 transactions in the node's mempool from the first
  minute to the last, its estimate 195 sompi a gram for 14 s and 1,000 for the next block. What the run sent by hand and
  is bound to no time paid eight times the estimate of its compute mass; what is bound to a time paid the tool's own choice.
  The machine was at full load with other work, so seconds say little; DAA are given.
- **New**: the library of 132 with its registry (27 transactions, all landed), a struck committee of four members of
  10 KAS, eleven markets and one of options (its day DAA 658,404,000), a token, six judge stakes.

## The scenarios

| Stage | Expected | Seen | |
|---|---|---|---|
| `g1`, both sides' loops | 17 KAS after the withdrawal; B 11.7 and A 5.3 less 0.2 | two fills merged and netted by the loops; 17; the stop at 9.2 executed by a loop at 9.1: B **11.7**, A **5.1**, the executor 0.2; the ticket placed again by A's loop after each change | as planned |
| `g1`, a loser at 9.75 | a step by B's loop alone | a step, applied by the loop: 1.83356885 to A | as planned |
| `g1-real` | 12 in all | 12 | as planned |
| `g2`, a false "no price" | answered by A's loop; a post a member at the most | answered **242 DAA** after it was stated; each member posted **once**; half of the bond of 1.2 to each | as planned |
| `g2`, one unanswered for 9,000 DAA | some 5 posts a member | **1** a member; then answered by the loop | better than the plan's guess |
| `g2-loop` | disputed, lapsed, stated by the loop | so, at DAA 658,257,180 | the fallback is `silence` |
| `g3`, marks of two and three legs | 1.5, 4.5 | the reserve 61 to 59.5 to 55: **1.5**, **4.5**; `...TwoLegsBehind`, `...MoreLegsBehind` | as planned |
| `g3`, the hand-over | 19 KAS, a signer who asks 30 refused | the tool **refused the sale of 19**: more than half the least stake of a quorum (13.4 KAS) under one side; 9 taken out first, then 10 KAS paid; 30 refused | the plan's price was past the committee's line |
| `g3-sides` | no taking without a committee; the leaver 9; 4 | refused; the leaver **4.2** (the note of a side facing a reserve holds 0.2, not 5); 4; the note applied | the plan's 9 was wrong |
| `g4`, tokens on 183 | a step with a part note; 0.5 | with a token whose unit counts 0.35 KAS: **the whole**, not a step, as the script asks (a unit counts more than the tolerance); with a tenth of it a unit: **a step**, 167 of 200 units to B, the loop pays the vault itself; the withdrawal **0.5**; the close, the vault paid by the loop | as designed |
| `g4-249` | a cap of 0.4 refused; 9; 4 | refused; **9**; **4** | as planned |
| `g5`, five legs | `...LegsPlain`, `...LegsCut` | both RIGHT after a stranger's dispute: **17,310** and **20,844** bytes (17,234 on paper) | as planned |
| `g5-cut`, `g5-all` | `...Cut`, `...All` | both RIGHT: 8,830 and **17,344** bytes; numbers of `...All` by the example: 4 units, premium 0.5, 5 and 6.23999999 KAS, price 12 | as planned |
| `g5-late` | 12.275; 0.825; 0.1 | a future **12.275**, **0.825** back; an option 11.1, 0.3 back; both voided by a stranger | as planned |
| `g5-sides`, `g5-behind` | 8; 4 and 10; 10; the note | **8**; a price of 3.5 for 3 refused; **4** and **10**; **10**; 1 and 6.5, the note applied | as planned |
| `g7` | 2.5; 27.5 each; 10 | **2.5** each at once; `back`'s second step refused by the tool, and by the node's engine; **28.3** each, whoever closed first ((57.6 - 1) / 2: the reserve held a little more than the plan's 60); after 20.5 from the owner **9.4** each (9.2 and the claim's own 0.2), the call ended, the rest withdrawn | equal shares, as designed |
| `g5-day0`, `day` | the loop alone; the holder 7, the writer 6 at 12 | the loop stated the close at the day's price 203 DAA after the day, applied it 618 DAA later: **7** and **6**; 2,697 and 1,847 bytes | as planned |

## The attacks

The false price is 9 where the members sign 10. The answer lands so many DAA after the statement's time (a period is 600):

| Stage | What was held | What the victim's loop did | Answered |
|---|---|---|---|
| `g8-0` | nothing | dispute, price note, WRONG | 161 |
| `g8-1` | the one copy of the answer, by one transaction | its answer sent as the replacement | 141 |
| `g8-2`, once | three transactions on the answer and both citations; they landed after 9 s | took a free copy | 203 |
| `g8-2`, once | the same, for 80 s | the first holds had left copies: took free ones | 113 |
| `g8-2b`, four times | **every** copy of both, 9 or 10 transactions, before the lie | took the one copy of `KpfLibCopy` from its holder and **let it go**, which ended the chain of holds; the answer in the next round | 113, 140, 148, 110 |
| `g8-3`, once | the liar's slow dispute, sent as the statement lands | replaced it by its own | dispute at 83 |
| `g8-3`, twice | the same, sent too late | had disputed already | 72, 162 |

- **A `library copy` of the ladder landed 0 times in the five rounds that needed the ladder** (one replacement, four let go); no 13 KAS went.
  The holder's landed ten times: 130 KAS of the attacker's put away, and ten copies more for everybody.
- In each of the four the loop, having let `KpfLibCopy` go, tried to take the answer's copy too, which the end of the chain had freed already: the node
  refused, and the answer waited for the next round, some 20 DAA.
- The library has one copy of `KpfLibCopy` (finding 2), so every hold after the first had to stand on the first; the plan's
  two independent holds could not be made.

| Stage | Attack | Seen |
|---|---|---|
| `g8-4` | two prices, the silent one false | with the loop up, it disputed the silent one first, 30 DAA after the statement's time, before the liar's own dispute was built; it lapsed. With the loop stopped for the moment of the lie: the loop said "a SHIELD", and when the liar had answered RIGHT disputed the silent one on its own; it lapsed: the position again |
| `g8-5` | `key sign` on a sale at 0, an offer, a close | four refusals, each with its reason |
| `g8-6` | a true price and a false end | disputed, and answered WRONG on top of its own dispute in the same round, the dispute landed 69 DAA after the statement's time |
| | a leg of other push bytes, then the out | the out refused by the node's engine |
| | another's vault leg, by a withdrawal and by a step | both refused by the node's engine; the honest step at the same prices passes the tool's engine |
| `g8-7` | an ask of 2^63 - 1 on a reserve of 40 | cut: 1 KAS paid, 0.2 in the claim, the reserve 40.8. **The other side's loop closed its position by itself 32 DAA after the call began.** Again with no loop on that side, at 12: its floor of **1** at once and a claim of **3**, then paid |

**`g8-j`, the committee's own lie** (members 0, 1 and 2, 30 KAS of 40, post 9 for DAA 658,304,400). The victim's loop alone,
from the first line to the last:

| DAA after the lie's time | What the loop did | Bytes, compute mass |
|---|---|---|
| 68 | the dispute landed; the liar answers RIGHT at 1,359 | |
| 1,402 | three charges, one a liar | 17,502; 23,572 |
| 1,670 | the freeze, 311 DAA after the answer, inside the period (365) | 3,030; 5,130 |
| 2,041 | the three contested, 12 KAS each | 12,297; 18,967 |
| 3,277; 3,304 | the verdicts; the stakes paid and the pools closed | 12,117, 16,517; 19,887, 25,587; 9,882, 10,342 |
| 3,907 | the three slashed; the record | 21,466; 27,666 |
| 3,960 | the frozen statement voided beside the record: the position again | 4,164; 7,814 |

Six and a half minutes. The three joined again afterwards (30 KAS), so that the option's day can be signed.

## Bytes and compute mass, of what run 61 had not

| What ran | Bytes | Compute mass |
|---|---|---|
| **183**: a step of a liquidation; its apply; a ticket executed | 3,432; 1,882; 3,719 | 6,732; 4,702; 7,389 |
| a "no price" stated; answered; lapse of a price | 3,077; 5,611; 1,844 | 6,277; 8,901; 4,664 |
| **249**: a mark of two legs; its apply; of three; its apply | 4,465; 8,177; 4,689; 10,716 | 10,765; 14,327; 11,089; 14,246 |
| two legs merged; a third merged by one key | 4,993; 5,104 | 9,473; 10,584 |
| a side of three legs handed over; offered; taken; a close by both; its note | 2,012; 1,824; 2,690; 2,134; 4,432 | 7,932; 8,294; 7,970; 8,594; 6,832 |
| **Tokens**, 183: a deposit; the ask that carries it; a deposit of coins | 6,136; 16,863; 1,492 | 13,146; 19,223; 4,592 |
| a step; its apply; the part of the vault paid; the whole | 3,988; 2,302; 5,568; 5,226 | 7,388; 5,592; 9,408; 7,926 |
| a withdrawal; its apply; a close; its apply | 3,510; 1,882; 4,187; 2,267 | 6,910; 4,702; 9,487; 5,447 |
| 249: a deposit; a hand-over; an offer; a taking; a close; its apply | 6,279; 1,960; 1,464; 2,690; 4,288; 2,474 | 13,389; 7,520; 4,934; 7,970; 9,588; 7,124 |
| **Options**: five legs: a withdrawal; its dispute; RIGHT with `...LegsPlain`; its apply | 4,408; 1,840; 17,310; 2,231 | 7,808; 5,940; 21,440; 7,771 |
| a part; RIGHT with `...LegsCut`; the writer stepped; RIGHT with `...Cut`; the whole RIGHT with `...All` | 4,408; 20,844; 3,430; 8,830; 17,344 | 7,808; 25,574; 6,730; 12,160; 20,874 |
| a side offered; taken; handed over; coins added; a close by both; the same with the holder behind: taken; closed | 1,464; 2,624; 1,894; 1,732; 1,409; 3,034; 1,912 | 4,934; 7,904; 7,354; 6,832; 5,859; 11,034; 6,372 |
| a late statement voided: an option's; a future's | 2,392; 2,564 | 5,312; 6,844 |
| **A call**: a claim's first pay; `back`'s first step; a share; the last share; the reserve's withdrawal | 4,576; 1,694; 4,027; 4,169; 2,623 | 7,706; 3,794; 7,057; 8,549; 6,283 |
| **The ladder**: `KpfLibCopy` taken from its holder; let go; the answer WRONG | 2,398; 266; 6,410 to 6,507 | 13,498; 1,626; 9,768 to 9,897 |

## What the run found

1. **A transaction the node holds and no block takes, for as long as nobody replaces it** (the tool's hand commands; medium).
   Twice of some 420: an `order match` at 1,950 sompi a gram, every parent in the chain, waited some 2,700 DAA (until 658,238,054) and
   some 4,300 (until 658,301,241) while cheaper ones of the run landed. The same match built again at 4,375 and sent as its replacement
   landed within 3 s, both times. Both had been sent within a second or two of a parent, so other nodes may have
   thrown them away as orphans and never been told again (suspected, not shown). Offered again to the node unchanged it answers "already in
   the mempool". Each held the library's **one copy of `KpfOrderMatch`**, and the second the funder's coin: every match
   of every user on the library stood still, and the commands gave up after three minutes. A hand command only waits; it should replace its own
   transaction at a higher rate once it waited longer than its estimate says (the loops do so for a settle and a charge). More copies of
   `KpfOrderMatch` would keep the others going.
2. **`library copy --copy KpfLibCopy` is refused** (the tool; low): "a copy of KpfLibCopy and another copy of a script of this library".
   The library is born with one, the script has an entry for it (`more`), and the loop's ladder uses that entry; by hand
   there is no way to a second. Every `library copy` of anybody goes through that one output.
3. **`library copy` by hand pays the relay floor of its compute mass** (5,507 grams against 15,310 of storage): on this
   network it waited until it was replaced, after some four minutes. Orders, matches and `key send` do the same: `--fee-rate` is needed on a busy
   network (low; finding 10 of run 61 mended it for the loops alone).
4. **A typed price is held to a feed by some commands only**: `position close --price` refuses without `--feed-log`; `position withdraw
   --price` of an option and of a token position builds, and sends, without a word of it (low; not looked into further).
5. **A false ALARM**: "UNWATCHED, ACT NOW ... a human reads that transaction" about an ordinary `reserve apply-note`, in the round before the
   registry's folder had the reserve it wrote; the next lines watch it (low).
6. **The loops say every order of another period or of `--market-only` "of terms not known here", and "the registry's folder owes ... not rebuilt", each round**: 4,710
   ALARM lines in the victim's log of an hour and a half; the ones that matter drown (low).

No script took what it must refuse or refused what it must take.

## What was wrong in the plan or the run script

- An order under 5 KAS needs `--small`; a fill of 1 of 3 units needs `--min-fill`; a match behind needs `--take`; `key sign` takes no
  `--funder` and wants `--out` where nothing is sent; a merge or a hand-over after a statement needs a coin landed after the cooldown;
  a dispute by another key asks `--lib` and `--registry`; two transactions built side by side need coins of their own.
- A close stated by hand that is disputed on a loop's own position must be disputed within its 600 DAA: the first of `g2-loop` was too late.
- `g8`'s loop started again with `--from-now` does not know what was stated while it was down: the file has to be put into its folder.
- Git Bash took 3 s for every process on the loaded machine; the stages ran from a copy of its programs, a hundred times quicker.

## Not run

- `silence`: from DAA **659,121,188**.
- `g2-old`: applied before the run. Two **independent** holds (finding 2). `g8-4` in its full order with the loop up all the time: the liar never came first.
- What section 6 of the plan leaves out.

## KAS, and what stands

The twenty-five keys held 3,377.62 KAS and hold 4,472.66, with 5,000 asked of the bank: **3,905 KAS** went. Of it stand on chain:

| What | KAS |
|---|---|
| the library's 232 copies, for good (130 of them the attacker's holds) | 3,031 |
| six reserves; thirty-four positions and three statements | 209; 350 |
| six judge stakes; the committee (four members); its tables, records, exits | 80; 41; 27 |
| tokens, vaults, anchors, notes | 21 |

The rest, some 145 KAS: 27 slashed, some 60 in fees (the run pays eight times the estimate), price notes and objects not counted here.

Every process of the run was stopped by its own process id. The node was not touched.
