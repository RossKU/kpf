# Live run 61: the library of 132, one script a call, and the record on the verdict (testnet-10, 24 December 2026)

The release build of `1566af1e` (`run/w3/kpf-s61.exe`), then of `8ad9adc7`, `87380640` and `032328d6` with the fixes
below (`kpf-s61b.exe`, `-s61c`, `-s61d`), on the operator's own node (rusty-kaspa v2.3.0). Nothing of `docs/DESIGN-SPLIT.md`, of the compiler of
`docs/REVIEW-COMPILER-6.md` or of the struck committee of decisions 330 to 351 had run on a node before. Run script
`run/w3/s61.sh`, its functions and the two lies `run/w3/s61/fn.sh`, `lie.sh`, `lie2.sh`; folder `run/w3/s61`; every
transaction's sizes by `run/w3/s61/table.py`.

- **New**: the library of 132 (`library create --form bilateral`: 23 transactions, one after another in the mempool, all
  landed) with its registry; a struck committee (`--from` an epoch before the present epoch's start, so that its first
  roll came 40 s after its creation: decision 263) of four members of 10 KAS (`live3-seat0`, `-1`, `-2`, `live19-watch`)
  with the trial judge of live runs 56 to 60; judge stakes of 12 and 16 KAS; three markets of it: **m1** (BTCUSDT, its hour
  20, the options' too), **m2** (ETHUSDT), **m3** (nobody signs it: the silence). The committees and the libraries of
  earlier runs were not touched.
- **Who**: A (`live30-b1`) the victim, B (`live30-b2`) the liar, `live30-p1` the funder of A's loop and the owner of its
  judge stakes, `live30-p2` a stranger (disputes, tickets, a false charge, the liars' judge stakes).

## The library and its committee

Bytes and compute mass are with one coin of funding (each coin more is 120 bytes and 1,120 grams); the fees are what was
paid. "Before" is the number the papers give, measured offline or at the engine.

| What ran | Bytes | Compute mass | Storage mass | Before |
|---|---|---|---|---|
| the genesis; the registry; 21 `library copy` | 12,914; 614; 2,056 to 9,244 | 68,554; 3,454; 5,266 to 12,854 | 442,940; 160,000; 15,322 | 12,794, 443,017 |
| `member join`, seven times | 18,978 | 22,708 | 3,612 the first | |
| the first roll (four epoch tables, the day tables) | 22,668 | 29,818 | 240,945 | 22,494 and 28,204 |
| `member leave` | 19,093 | 24,893 | 0 | 19,112 and 24,912 |

## Positions through the main path

| What ran | Bytes | Compute mass | Before |
|---|---|---|---|
| **183**: order placed; matched; cancelled | 1,672; 3,837; 1,478 | 5,142; 6,137; 4,568 | 1,671, 5,141; 3,836, 6,136; 1,473, 4,563 |
| a withdrawal; its apply; a part (`--cut 1`) | 2,928; 1,807; 3,425 | 6,228; 4,627; 6,725 | 2,926, 6,226; 1,805, 4,625 |
| a close; its apply | 2,686; 1,771 | 5,886; 4,581 | 2,684, 5,884; 1,770, 4,580 |
| a ticket placed; cancelled; executed by a stranger's loop | 1,456; 1,286; 3,702 | 4,926; 4,376; 7,372 | 1,460, 4,930; 1,285, 4,375; 3,700, 7,370 |
| two markets merged; a leg out; its end answered RIGHT (249, below); its apply | 3,490; 3,691; ; 2,004 | 5,790; 7,091; ; 5,904 | |
| a step of a liquidation (0.2211 of one unit); a net of two legs; a close by both | 3,425; 3,629; 1,409 | 6,725; 8,539; 5,859 | |
| a side handed over; offered; taken | 1,683; 1,464; 2,278 | 6,143; 4,934; 6,198 | |
| **249**: a reserve opened; its deposit; its withdrawal | 1,800; 1,492; 2,779 | 5,370; 4,592; 7,519 | deposit 1,493, 4,593 |
| an order behind; its match beside the take; both sides behind | 1,842; 8,603; 12,781 | 5,312; 12,403; 17,521 | 1,837, 5,307; 8,601, 12,401 |
| **the firm end of an order** (`KpfOrderEndFirmBehind` beside the match's `stand` and the take) | 7,940 | 12,140 | |
| a mark; its apply with the reserve | 3,751; 5,975 | 7,051; 9,205 | 3,753, 7,053; 5,973, 9,203 |
| **a mark given back** (`KpfBiGiveBackBehind`), by a stranger, a grid step after it could be applied | 2,113 | 5,033 | |
| a mark with both sides behind; its apply beside the settle | 3,755; 9,740 | 7,055; 14,010 | |
| a close; its apply; its note applied | 3,468; 1,810; 4,408 | 6,768; 4,630; 7,528 | |
| two markets merged; a leg out; its end answered RIGHT; its apply | 4,796; 4,100; 4,266; 7,900 | 8,276; 7,500; 7,026; 11,950 | |
| **Options**: an order; behind; both margins matched | 1,910; 2,107; 4,154 | 5,380; 5,577; 6,554 | behind 2,106, 5,576 |
| a match, the holder behind; the writer behind | 4,207; 8,284 | 6,967; 11,824 | 4,155, 6,555; 8,284, 11,824 |
| **an option's firm end** | 7,688 | 11,888 | |
| the holder's mark; its apply with the reserve; the writer's withdrawal; its apply | 3,666; 5,072; 4,189; 1,806 | 7,336; 8,302; 7,489; 4,626 | 3,664, 7,334; 5,070, 8,300; 4,187, 7,487; 1,805, 4,625 |
| **a whole liquidation of an option position; its end RIGHT beside `KpfBiRiskOptionSearch`, the proof shown** | 2,661; **9,172** | 5,861; 13,482 | (17,110 of script alone before) |
| futures and an option merged; a withdrawal; **its end RIGHT beside `KpfBiRiskOptionLegsPlain`** | 4,314; 3,651; **16,331** | 6,614; 6,951; 21,041 | 17,234, 21,364 of five legs |
| **a whole liquidation of a future and an option; its end RIGHT beside `KpfBiRiskOptionLegsSearch`** | 2,886; **25,089** | 6,086; 30,199 | 26,096, 31,086 of five legs |
| a third leg of another market merged; the m1 future taken out through its ticket by the stranger's loop, applied | 4,425; 5,110 | 6,725; 8,980 | 5,100 |
| **Disputes**: a price; an end | 1,658; 1,422 | 3,758; 3,522 | 1,421, 3,521 |
| the price note; its answer RIGHT; WRONG | 6,093; 6,373; 6,425 | 11,863 to 12,863; 9,403; 9,815 | |
| nobody answers: the lapse | 1,854 | 5,394 | |
| an end of a close of 249 bytes, RIGHT | 3,925 | 6,585 | |

Two to five bytes are the length of a number or of an index of the genesis; nothing is off but the match with a holder
behind (52 bytes), whose order held more than it needs, so that a coin goes back to its owner.

## The committee: the record on the verdict

| What ran | Bytes | Compute mass | Storage mass | Before |
|---|---|---|---|---|
| **An honest member charged with its true price** (member 3, by the stranger), contested on NO with 12 KAS | 17,502; 12,297 | 23,572; 18,967 | 79,612; 122,668 | the same bytes |
| its `member run --answer` answers YES with 16 KAS within the round; the verdict; its receipt paid; the pool closed; the charge cleared | 20,014; 12,117; 29,623; 9,935; 17,887 | 27,214; 16,517; 36,923; 10,765; 22,277 | 77,471 the answer | cleared 17,876, 22,266 |
| the same again, a second charge: the same end | | | | |
| **A contest whose dispute holds 0.49 KAS**, by a build of the tool changed to write one | 12,297 | | | the node: "failed to verify the signature script: script ran, but verification failed" |
| the same charge, stake and tool's own least, 0.5 KAS | 12,297 | 18,967 | 122,698 | landed |

**Lie A, one grid time on two markets** (DAA 657,295,800; m1 at 42.43 where the feed said 47.146, m2 at 41.21 where it
said 45.789; signed by members 0, 1 and 2, a quorum of 30 KAS of 40; member 1 left at once). The victim's loop, one
command (`keep,watch,freeze,void,thaw,charge,decide`, two feeds, judge stakes of 12 KAS):

| DAA | What the loop did | Bytes, compute mass |
|---|---|---|
| 657,295,845 on | both closes disputed; B's answers RIGHT at 657,296,086 and 657,296,126 | 6,536 and 6,432 |
| 657,296,090; 132 | each frozen in the round that read its answer | 2,764; 4,864 |
| 657,296,094 to 134 | **four charges**: members 0 and 2 and **the exit member 1 left** on m1, member 0 on m2 (the fifth and the sixth said: no free stake) | 17,502, 23,572; the exit's 5,877, 10,047 |
| 657,296,718 on | each contested a minute after it landed | 12,297; 18,967 |
| 657,296,899 | **the liar's friend answers YES with 16 KAS on m2**; an ALARM: YES leads, how much is missing, the command | 20,014; 27,214 |
| 657,297,930 | m1's three verdicts; and, three more stakes aged since, member 2 and the exit charged on m2 too | 12,117, 16,517 |
| 657,298,100 | m2's first charge upheld for want of stake; **the lie goes on** (decision 346) | |
| 657,298,555; 576 | m1's records: from the exit; from the members, each slashed | 6,394, 9,924; 21,466, 27,666 |
| 657,298,581 | m1's statement voided beside the record of the exit, 657,295,800 to 657,323,999 | 3,898; 7,548 |
| 657,299,195 | **m2 again answered on YES with 16 KAS; the loop raises NO with 12 KAS more**, 24 against 16 | 20,014; 27,214 |
| 657,300,393; 409 | m2's record from the exit; its statement voided beside it | |
| 657,300,420 | the raised contest's verdict, NO: its two stakes of 12 KAS came back as 19.2 each | |

No hand step after the statements of B's but the liars' and B's own. The loop was killed once between the contest and
the verdict and started again with other stakes: it found the answered charge on chain and went on.

**Lie B** (DAA 657,324,600, the three liars joined again): the statement was never read and never disputed: finding 4. A
lost what the lie took, some 4.7 KAS of its 6.

**Lie C** (DAA 657,353,400, the loop of `87380640`, one judge stake, then two): disputed, frozen, member 0 charged, the
verdict, the slash, the record 657,353,400 to 657,359,999. Its void was sent at DAA 657,356,690 at the relay floor and **waited
87 minutes**, until it was sent again by hand as its own replacement (finding 10), landed at 657,409,143. And **the charge of member 1 dropped**: a top-up of member 3's
stake at 50 times the rate took the committee's output from it in the mempool; 6 DAA after the top-up's landing the loop
said "dropped 1 time(s), sent again (decision 343)", sent it, and it went to its verdict and slash.

## An option's day

The market's day, DAA 657,360,000, was the first DAA of an epoch. Member 0's loop rolled the committee at 657,360,004; the
roll waited 762 DAA (finding 5); the members' loops then posted the day, and member 2's wrote the day note, landed at
657,360,925. In the next rounds the loops, by themselves:

- **the ticket of an option's leg**, whose time was its day, executed by the stranger's loop at the day note's price;
- A's loop closed the option held behind A's reserve and the one written behind B's, settled the two merged positions by
  a withdrawal of no amount, dropped the ended option of each (2,827 bytes, 5,397 grams) and applied the note to A's
  reserve (3,004; 5,204); B's note was applied by hand (4,117; 6,517);
- the node was busy: the applies of these at the relay floor waited, and were sent again by hand as their own
  replacements at 900 sompi a gram (finding 10);
- before the day it had put a ticket at the market's levels on the future's leg of a merged position (decision 282).

## What the run found

1. **The file of a match with the holder behind its reserve named the wrong output** (the tool). Where the holder's order
   held more than its premium and its least, output 0 pays the rest back and the position is output 1; `order match
   --series` wrote the file with index 0 and that output's value. The position was "not at the node" for every command,
   and a loop given the file would have taken it for spent. The scripts, and the readers of the chain, were right.
   Fixed: the index is found by the output's script. Test: `an_option_with_the_holder_behind_its_reserve`.
2. **A ticket past its time was executed by no round** (the loop, `--listen`). A slow round comes 200 DAA after the last,
   so at the same place in its grid time: the stranger's loop began 91 DAA after one, found 9 DAA left of the max delay,
   refused, and did so for seven rounds, 1,200 DAA, until a coin of its funder's landed by chance. A round past a reading's
   max delay said nothing at all. **A stop could stay unexecuted for good.** Fixed: while a ticket stands in the folder and
   the newest reading is too old to state, a round comes 20 DAA later. Test:
   `a_ticket_refused_late_in_a_grid_time_is_executed_at_the_next_reading`.
3. **`statement apply` refused a withdrawal of a position whose holder is behind** ("the note to the holder's reserve is not
   written"): it took the position that goes on for a note. The loop applied it. Fixed; the statement was then applied on
   the node. Test: the same as finding 1's.
4. **A lie on a watched position was never disputed** (the loop; high). The round B's close woke found the position spent,
   the close's copy of `KpfBiStateClose` listed, and the close itself still in the mempool, which a busy node gives for a
   moment after the virtual block accepted it. It said "seen waiting at the node" and **moved its place past that copy**. No
   later walk read the close: an ALARM every round that its spender was not found, and no dispute. In lie A and lie C the
   mempool was quicker. Whoever states a lie on a busy node had this by luck, and the margin with it. Fixed: the place
   stays where a spender is known from the mempool alone, and one read in the chain and still given by the mempool counts
   as landed. Test: `a_lie_that_landed_while_the_mempool_still_gives_it_is_disputed`. It fails on the code before it.
5. **A member's roll waited 76 s at the relay floor on a busy node**, and until it landed no price could be posted. Posts and
   day notes paid the floor too, though a disputed price has 180 s. Fixed: a member's loop asks the node's estimate for
   landing within 15 s, 500 sompi a gram at the most; on the node the four members then posted at 141 (0.00256 KAS each) and the
   note's answer was RIGHT. Test: `a_roll_and_a_post_on_a_busy_node_pay_what_lands_soon`.
6. **An order at the relay floor holds the library's one copy of `KpfOrderPlace`** while it waits: ten minutes in the run,
   and nobody's order was placed. It was ended by an order at 700 sompi a gram sent as its replacement by a helper; the
   command only waits, three minutes, and gives up. Not changed. `library copy --copy KpfOrderPlace` writes more copies.
7. **The same command given twice within a block writes the same transaction**, and the node and the tool say "SUBMITTED"
   both times: of eight `charge stake` four stakes were made. Not changed.
8. `position exit --dir` keeps levels only from a position of futures; of an option position the flag is refused, though
   the runbook says "the same command". A lone option position's futures leg gets its levels by another position's
   ticket, or by hand in `exits.json`. Not changed.
9. `position withdraw` of an option position with legs of two markets is refused at the command line (it says so); the
   loop settles it.
10. **The loop's applies waited for minutes on a busy node, and a statement behind them died** (the loop). A send bound to
    no time pays the relay floor of its compute mass, a tenth of what a block ranks an apply by (4,626 grams against
    46,267 of storage). At the option's day A's applies still waited after 3,700 DAA, where the node's low bucket was
    115 sompi a gram; the stranger's apply of the ticket's close waited 75 minutes, lie C's void 87; each kept a position
    frozen. A withdrawal the loop then stated at the node's estimate was
    funded by their change, waited behind them past its max delay, and could not be killed while the node held it: an
    ALARM a round. **A dispute funded so would be late too.** Fixed: where the estimate for landing within half a minute
    is above the floor, a loop's send bound to no time pays that estimate, of the mass a block counts, within `--fee-max`;
    on a quiet node nothing changes. Before the fix `--fee-rate N` on the loop does it. On the node: the same loops started
    again on `032328d6` paid 116 sompi a gram, and a drop landed within a minute. Test:
    `an_unhurried_send_pays_a_busy_nodes_cheapest_bucket_within_half_a_minute`.

11. **`node status --object FILE --update` took the words out of a file of the live forms** (the tool): it wrote the file
    again as an object of a kind unknown, and `statement apply` then refused it. The chain held all; the two files were
    built again by the same command offline and compared byte for byte in their scripts. Fixed: only what the node says
    is written into the file. Test: `an_updated_file_keeps_its_words`.

No script did what its design does not say. Nothing was changed in `contracts/`.

## The silence

On m3, whose prices no member signs, a side of each form stated "no price came since" (`position no-price --force`), the
first of `docs/DESIGN-SILENCE.md` on a node:

| Position | Stated by | Bytes, compute mass | Landed | The fallback close from |
|---|---|---|---|---|
| S1: both margins, A long 1, B short 1, 6 KAS each | B | 3,077; 6,277 | DAA 657,281,452 | **658,145,452** |
| S3: A long 1 in the position (6 KAS), B behind its reserve `x-m-s3` (40 KAS) | A | 3,276; 6,576 | DAA 657,284,047 | **658,148,047** |

Q is a day at the least and no script takes less. Both were applied on 25 December, a day later, with no price signed on m3
in between:

| Transaction | Bytes, compute mass | What it paid |
|---|---|---|
| S1's apply | 1,772; 4,582 | 6 KAS to A, 6 KAS to B, B's bond of 1.2 KAS back |
| S3's apply | 1,807; 4,627 | 6 KAS to A, A's bond of 0.47 KAS back, the note to B's reserve |
| S3's note on the reserve | 4,301; 6,701 | nothing to A; the rows empty, the reserve at 41.8 KAS |

Each side has its margin as it stood, as the design says. Finding 11 was met on the way.

## Not run

- The thaw (thirty days), a day table's retire (thirty days), a charge of a member with two places.
- A late statement's void, token collateral, the sort's out, `KpfBiRiskOption...All` and `...Cut` (no position of the run
  could show neither proof), five option legs, a mark of several legs behind a reserve.

## KAS

The ten keys held 1,658.74 KAS and hold 3,317.87, with 5,000 asked of the bank by its payload (`REQUEST 5000 KAS`, paid within
a few minutes): 3,340.9 KAS went. Of it stand on chain: the library's copies (2,691, for good), three reserves (171), seven
positions (108), a withdrawal nobody applied (26.4), the two statements of no price (20.7), the committee (43), judge
stakes (168.5), and some 40 in tables, anchors, records, notes and exits. The rest, some 70 KAS, was burned by the
slashes and paid in fees; the largest fees were the run's own (two top-ups at 1.6 KAS, replacements).

Every loop, member and feed of the run was stopped by its own process id; the node runs. The committee stays with four
members (42 KAS), its last roll to the epoch of DAA 657,396,000.

**Tests**: the command line's whole suite on `032328d6`: 78 suites, 486 passed, 0 failed.
