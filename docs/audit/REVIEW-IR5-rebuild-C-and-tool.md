# Review IR5: rebuild C and the tool's corrections (7 December 2026)

**Scope.** Two commits on `review/2026-12-07`, read at `cbdc0d4`: `5ab6beb` (the tool's corrections of reviews IR1, IR3
and IR4) and `cbdc0d4` (rebuild C of the scripts). The scripts it changed (the three takes, the three payers,
`KpfResCallPayBilateral`, `KpfBiStateBehind`, `KpfBiStateLegsBehind`, the five price answers) and those they lean on
(`KpfBiMergeBehind`, `KpfBiNetBehind`, `KpfBiHandOverBehind`, `KpfOfferTakeBehind`, `KpfStmtDisputePoint`); the model
(`either.rs`), the builders (`either_build.rs`, `bilateral_build.rs`); the tool's loop (`bwatch.rs`, `bwatch_either.rs`)
and commands (`either_cmds.rs`, `ccmds.rs`); the artifacts and pins; `docs/DESIGN-IR-CORRECTIONS.md` (all sections,
the three "As built" ones included) and reviews IR1 to IR4. `docs/PRINCIPLES.md` holds over this page. Arithmetic by
`node -e`; the attacks run at the engine and at the command line (no node, no testnet). Ten DAA a second.

## Summary

| | Severity | One line | Shown by |
|---|---|---|---|
| IR5-1 | high | A dispute of a round that loses its race to another watcher drops every dispute chained on it. The loop sends those again unchanged (orphans), never builds them anew, keeps the funder's coin as spent and builds every later send on a change that never stood (its largest coin): with one coin, nothing it sends can land until it is started again | tool test `auditIR5_tool_cli::ir5_1_one_dispute_taken_first_drops_the_chain_and_strands_the_coin` |
| IR5-2 | medium | One share for the claims of a short reserve is avoided two ways: a note of several legs is paid first come, and anyone makes one by merging two positions with nobody's signature; notes of another market's row are paid first come too. In both books the first notes are paid whole and the rest get about a quarter, where one share pays 62.87 % | engine tests `auditIR5_rebuildC::ir5_2_a_merge_makes_a_note_of_two_legs_paid_first_come`, `ir5_2_notes_of_another_markets_row_are_paid_first_come` |
| IR5-3 | medium | The cap of a statement's bond by what the note's reserve holds is the stater's option. A liar leaves the reserve unshown: its bond, and the bond a dispute must post, follow the nominal ask (180 KAS, or 1,800 at 10,000 bp, for a lie that can take 20.8 KAS). The loop with no `--bond-max` posts whatever bond a statement posts. Where the reserve is shown, the cap reads what it holds at the statement, not at the apply | engine tests `ir5_3_a_liar_leaves_the_reserve_unshown_and_raises_the_disputes_bond`, `ir5_3_the_cap_reads_what_the_reserve_holds_before_coins_come_in`; tool test `ir5_3_the_loop_posts_the_bond_a_liar_chose` |
| IR5-4 | low | A side's own statement may now spend the reserve it shows, called or not: any counterparty can move a reserve's output from under the transactions of that reserve in flight | reading |
| IR5-5 | low | Words: "no more than it holds, which is the most its note can be paid"; the default bond bound "up to a fifth of all that reserve holds"; the limits told and the gap line say nothing of other markets' rows or of a merge that makes a note of several legs | reading |

As corrected (7 December 2026): IR5-1 and IR5-2 closed; IR5-3 in part (its timing told, a stranger's close of a
called reserve's winning side left); IR5-4 kept and said; IR5-5 done. See the line "As corrected" under each finding and
`docs/DESIGN-IR-CORRECTIONS.md`, "As built, the corrections of review IR5".

---

## IR5-1 (high): one lost race drops the round's chain, and the loop stays stuck

**Where.** `crates/kpf-cli/src/bwatch.rs`: `send_with` 781-810 (each send's inputs into `Runtime::spent`, its change
into `Runtime::change`, its copies into `Runtime::copies`); the round's start 1134-1140 (`spent.retain` keeps a coin
while the node lists it; `change.retain` keeps a change that is neither listed nor spent by a later send); `coin_of`
1643-1655 (the largest of the listed coins and the kept changes, never a `spent` one); `script` 748-753 (the next send
of the round takes the copy the last wrote); round step 0, 1027-1100 (a kept dispute the node no longer holds is sent
again unchanged, 1077-1087); `disputing` 1248 and 1265, `bwatch_either.rs` 596 and 652 (a statement with a kept dispute
is skipped). The chain (`Runtime::spent`, `change`, `copies`, `coin_of`) came with `5ab6beb` (IR3-2); step 0's
sending again and `disputing` are older (reviews T36, T37), and were safe while each dispute had its own coin.

**The defect.** Since IR3-2 every dispute of a round is chained: on the change and on the copy of
`KpfStmtDisputePoint` the one before wrote. Many loops now watch the same positions (the counterparty's, delegates, and
since IR1-4 every claimant of a called reserve). Two of them that dispute the same lie through two nodes race; one
loses. When the loop's first dispute of a round loses:

- every dispute chained on it is an orphan and leaves the node with it;
- step 0 finds such a dispute "waiting" (its statement still stands) and not at the node, and sends the same
  transaction again; the node refuses it as an orphan, every round, until its time passes; the kill waits for its
  coin's transaction forever (`ocmds::kill_late`, a coin of DAA 0);
- the statement it disputed is skipped as "its dispute was sent" (`disputing`): no new dispute is ever built;
- the funder's coin, spent only by the dropped transaction, stays in `Runtime::spent` as long as the node lists it,
  which is for good; the changes that never stood stay in `Runtime::change` and, being the largest coins, are taken
  first: every later send of the loop (disputes, applies, lapses, closes) is built on an output that does not exist.

A single lost race is enough for the last point: the lost dispute's change is never listed and never spent. The liar
can also make the race. It lands two lies, the first a decoy of the larger bond (the loop disputes the largest first),
and disputes its own decoy through another node, or as a replacement of the loop's dispute at a higher rate
(`submitTransactionReplacement` takes out every transaction chained on what it replaces). The decoy costs it nothing
but fees: a point nobody answers lapses with both bonds back.

**Numbers (m, the test).** Three lies of B on three positions of A and B (183 bytes; 8 KAS bonds); A's delegate,
listening, with one coin of 1,000 KAS, copies found at the node. Two lies land at 31,010; the loop disputes both in one
round, the second on the first's change and copy. Another watcher's dispute of the first lie is taken in the block
before the loop's. Up to DAA 31,720 the loop sends 46 transactions: 44 are refused as orphans, 2 left the node. The
second lie passes its last time to dispute (31,700) undisputed; the third (landed 31,300) gets 15 disputes, each built
on a change that never stood; the funder's coin of 1,000 KAS stands unspent the whole time. The loop says each refusal,
but does nothing else.

**Correction (tool, no bytes).**
- A send that leaves the node unlanded (step 0 finds it `Gone`, or not at the node and not landed, or the node refuses
  it as an orphan) gives back what it took: its inputs out of `Runtime::spent`, its change out of `Runtime::change`, its
  copies out of `Runtime::copies` and `wrote`; the same for every send whose inputs are its outputs.
- A kept dispute whose inputs no longer stand is dropped from `unwaited`, so that the round's duty builds it anew on a
  standing coin and copy while its time lasts; never sent again unchanged.
- Chain only when needed: each dispute of a round on its own coin where the funder holds one that covers the bond, and
  on another of the four copies `library create` now writes (rebuild C, IR3-4), not on the copy the last one wrote.
- `coin_of` offers a change only while its transaction waits at the node or stands in a block (`Node::waiting`).

**Test.** `auditIR5_tool_cli::ir5_1_one_dispute_taken_first_drops_the_chain_and_strands_the_coin`. Its node of a chain
does what a node does and the test harness of review IR3 did not: it refuses an orphan and a spend of what a waiting
transaction spends, and a block takes a waiting transaction only where its inputs still stand. It passes while the
attack succeeds; turned, the second lie is disputed again on the funder's coin before 31,700, and the third on a
standing coin.

**As corrected** (docs/DESIGN-IR-CORRECTIONS.md, "As built, the corrections of review IR5", item 1; tool, no bytes). Each
send of the loop is kept until it is seen landed; at a round's start one that left the node and cannot land (its coin
still listed and its statement taken, or chained on one that left) gives back its coin, its change and its copies, with
every send chained on it, and its dispute is built anew in the round on a coin and a copy that stand; a coin is spent
and a change offered only while a send that has not left the node holds them; a dispute takes a coin of its own and a
copy no waiting send of the loop spends before it chains. Turned: `auditIR5_tool_cli::ir5_1_one_dispute_taken_first_drops_the_chain_refused`
(to 31,720 the loop sent 7 transactions, none refused as an orphan; the second lie disputed anew on the funder's
coin, in a block at 31,012, the third at 31,301); honest: `ir5_1_each_dispute_of_a_round_on_a_coin_of_its_own`.

## IR5-2 (medium): one share is avoided by a note of several legs and by another market's row

**Where.** `contracts/KpfResApplyLeftBilateral.sil` 148-182 (`us`: the units the leg's own row keeps on its side) and
242-263 (the own move); `KpfResApplyLeftFeeBilateral.sil` 242-258 (the same, only where `bit == 2`, one leg);
`KpfResApplyLeftManyBilateral.sil` 216 (several legs: paid as far as the reserve holds free); `KpfBiMergeBehind.sil`
16-20 (anyone sends a merge of two positions of the same two keys and reserves, two max delays after they landed, nobody
signing); `either.rs` 880-896 (`own_move_calls`, the leg's row alone).

**The defect.** Rebuild C's (4b) calls a reserve when a note of one leg finds that the rest of *its own row* on its
side would ask more, at the note's move, than the reserve then holds free. Two kinds of notes are never checked so:
- **A note of several legs.** It is paid whole while the reserve holds it free. A participant that holds two positions
  with the same side behind a reserve makes one position of them by `KpfBiMergeBehind` with nobody's signature
  (its own transaction, after the hold). Its close then writes a note of two legs: paid first, whole.
- **A note of another market's row.** A reserve's book in two to four markets is checked a row at a time. The notes of
  the first row to close find their own row empty or small, and are paid whole; the next market's notes find the
  reserve short and share what is left.

The paper chose the row because no price is said for a whole reserve (E4, "applied to its own market's row only").
That is a choice about prices; it leaves first come in place for books of several markets, and the merge lets one
participant choose first come for itself. Decision 5 (iii) was "every claim takes one share".

**Numbers (m, the tests).** R at its gate for four legs of 100 KAS (34.52 KAS), short; each long 10 at 10; 15 % the
wrong way for R (each leg asks 15 KAS); R holds 37.72 KAS with the four notes' 0.8 KAS each. One share pays each leg
9.43 KAS (62.87 %, as `auditIR2_econ::ir2_4` now shows for one row).

| Book | Paid whole first | The rest |
|---|---|---|
| cp0 two positions merged by nobody, cp1, cp2 (one market) | cp0: 30 KAS (its one share 18.86) | cp1, cp2: 3.46 KAS each (23 %) |
| cp0, cp1 in market 1; cp2, cp3 in market 2 | cp0, cp1: 15 KAS each | cp2, cp3: 3.86 KAS each (25.7 %) |

In the merged book, cp0 takes 11.14 KAS more than its share, and cp1 and cp2 lose 5.97 KAS each.

**Correction.**
- Several legs (script): `KpfResApplyLeftManyBilateral`, and `KpfResApplyLeftFeeBilateral` where `bit > 2`, apply the
  own move to a note whose legs are all on one side of the reserve: `us` the units the rows its legs leave keep on that
  side after they leave (each row once), `size` the sum of its legs' sizes; pay nothing and call where `held - owed -
  asked < us x asked / size`, with the arithmetic of the one-leg payer. A net's note (pieces of both sides) stays as
  built: it asks what two entries locked, and the reserve's exposure falls. About +150 bytes each (e). The merged book
  above is then called at the first note. Smaller, and narrower: `KpfBiMergeBehind` asks the key of each side behind a
  reserve (a few bytes); a counterparty then cannot make its note one of several legs alone, but the loop's merge job
  changes.
- Other rows (the founder's choice): tell it, in `limits_told` and the gap line of `PRINCIPLES.md` ("a note of one leg
  calls its reserve only by what its own market's row keeps; notes of other markets are paid in the order they come
  until one finds the reserve short"). Or count each other row's units on the leg's side at the note's move relative to
  its entry (`asked / floor(size x entry / scale)` times the row's `|net| x E / gross`, as the gate counts it): a
  relative move, not a price; about +250 bytes; it calls early a reserve hedged across markets.

**Tests.** `auditIR5_rebuildC::ir5_2_a_merge_makes_a_note_of_two_legs_paid_first_come`,
`ir5_2_notes_of_another_markets_row_are_paid_first_come` (both pass while the attack succeeds).

**As corrected** (item 2; script: `KpfResApplyLeftBilateral` 2,940 to 3,867 bytes, `KpfResApplyLeftManyBilateral` 5,070 to
6,229, `KpfResApplyLeftFeeBilateral` 6,793 to 7,739). Every note with legs and a key, of one leg or several, calls its
reserve where the rows the reserve keeps on the side of its legs, every market, would ask more at the note's move (a part
of what their legs were entered at) than it then holds free: the review's rule for several legs and its rule for other
rows, one count in the three payers. The merge is unchanged. Cost, told: one market's move is taken for the others on that
side, so a reserve short in two markets can be called while it could pay, and is brought back by anyone. Turned:
`ir5_2_a_merged_note_of_two_legs_takes_one_share_refused` (of the 36.92 KAS R holds: 18.46 KAS to cp0, 9.23 to cp1 and to cp2), `ir5_2_notes_of_another_markets_row_take_one_share_refused`
(each claim 9.43 KAS); honest: `checked_a_note_of_two_legs_of_a_reserve_that_can_pay_is_paid_whole`,
`checked_a_reserve_hedged_across_markets_pays_whole`.

## IR5-3 (medium): the bond's cap is the stater's option, and it reads the reserve too early

**Where.** `contracts/KpfBiStateBehind.sil` 195-209 (a side's own statement *may* show the note's reserve) and 241-259
(the bond: `ak` capped by `rh` only where shown); `KpfBiStateLegsBehind.sil` 200-214, 246-264; `KpfStmtDisputePoint`
(a dispute posts the bond the change names); `crates/kpf-cli/src/bwatch.rs` 1141-1144 (with no `--bond-max`, the bound
is the largest of `bonds_of`), 1659-1692 (`bonds_of` counts every standing statement's own bond, 1685), 1630-1633
(`over_bond_max`).

**The defect.**
- Rebuild C caps the ask counted in the bond at what the note's reserve holds, *where that reserve is shown*. Showing
  it is the stater's choice. An honest stater shows it to post less. A liar leaves it unshown: its bond is twice the
  nominal ask at the bond rate, and a dispute must post as much. The lie's gain is bounded by what the reserve can pay;
  the capital asked of a defender is bounded by the price limit. A liar with capital picks a bond no watcher holds. On a
  market listed at ten times its index, a lie at the limit asks nine times the notional; with the reserve at its gate
  (8.63 % of the notional) the bond is about 21 times what the reserve holds at the default rate of 1,000 bp, and 209
  times at 10,000 (c).
- The loop with no `--bond-max` sets its bound each round to the largest of `bonds_of`, and `bonds_of` counts every
  standing statement's own bond: a statement's bond is never above it. The loop posts the bond the liar chose, as far
  as its coins hold, and disputes nothing where they do not.
- Where the reserve is shown, the cap reads what it holds when the statement lands. The note is paid at its apply, from
  what the reserve holds then. Coins that come in between (another side's loss, a note of coins) pay the note more than
  the bond counted. The stater chooses the moment.

**Numbers (m, the tests).**
- A market's limit at 100 KAS (index 10). R (B's) holds 20 KAS and backs B short 10 at 10; A is long in the position. A's
  close at 100 asks R 900 KAS. Shown, the bond is 4 KAS; unshown, 180 KAS (1,800 at 10,000 bp), and the engine takes it.
  A disputer of 100 KAS cannot dispute; one of 1,000 KAS posts 180. Undisputed, the note calls R and its one claim takes
  all R holds: 20.8 KAS.
- At the command line, A's delegate with no `--bond-max` and 1,000 KAS posts the dispute of 180 KAS ("dispute: the point
  2, a bond of 180 KAS"); with 100 KAS it disputes nothing ("insufficient funds").
- R (B's) holds 10 KAS, its row set off (short 10 to A, long 10 to C, at 10). A's true close at 20 shows R and stakes 2
  KAS (twice the rate of 10). C's loss of 100 KAS then comes in; A's note is paid 100 KAS whole: ten times what the bond
  counted.

**Correction.**
- Script (`KpfBiStateBehind`, `KpfBiStateLegsBehind`): where the note asks a reserve that is not the stater's own, the
  note's reserve is shown (`jr != j` and `sr == ns` required), so that the cap always applies. A few bytes each (e). The
  bond is then never more than twice the rate of the greatest of the lesser margin, the keep and what the reserve
  holds. Cost: such a statement spends and writes again that reserve (IR5-4).
- Timing: say it where the cap is said (the script's comment, the paper's item 5, `position close`'s bond line): the
  bond counts what the reserve holds now; coins that come in before the apply may pay the note more.
- Tool: with the script correction, `bonds_of` counts positions only (each at its capped bound) and a standing
  statement's bond cannot pass it. Until then: a default `--bond-max` the operator states, and a statement whose bond
  is above what the reserve it asks holds is said, not followed.

**Tests.** `auditIR5_rebuildC::ir5_3_a_liar_leaves_the_reserve_unshown_and_raises_the_disputes_bond`,
`ir5_3_the_cap_reads_what_the_reserve_holds_before_coins_come_in`; `auditIR5_tool_cli::ir5_3_the_loop_posts_the_bond_a_liar_chose`.

**As corrected, in part** (item 3; script: `KpfBiStateBehind` 2,139 to 2,157 bytes, `KpfBiStateLegsBehind` 2,151 to 2,169).
A side's own statement whose note asks the other side's reserve more than the position holds, where that raises the bond,
shows that reserve: no stater chooses a bond beyond twice the rate of the greatest of the lesser margin, the counter
margin, what the position holds and what the reserve holds (the review's rule, narrowed to asks the position cannot
cover, so that small closes do not spend the reserve: IR5-4). `position close` shows the reserve found beside the
position's file, or refuses; the loop's default bound counts positions alone and is said. Left: the timing (told; no note
carries what its bond counted), and a stranger's close of a called reserve's winning side, which shows only the called
reserve and stakes the whole ask. Turned: `ir5_3_a_liar_leaves_the_reserve_unshown_refused` (unshown refused at 180 and at 4
KAS; shown 4 KAS, disputed by a holder of 100), `auditIR5_tool_cli::ir5_3_the_loop_posts_the_bond_a_liar_chose_refused`;
told: `ir5_3_coins_that_come_in_before_the_apply_pay_the_note_more_told`.

## IR5-4 (low): a side's own statement may spend the reserve it shows

**Where.** `KpfBiStateBehind.sil` 187-209 (`KpfBiStateLegsBehind.sil` 192-214): since rebuild C a side's own statement
may show the reserve of the side `ns`, called or not; the reserve is spent and written again as it was.

**The defect.** Before rebuild C only anyone's close of a *called* reserve spent it. Now any counterparty of a reserve's
positions can, with each statement it makes, move that reserve's output. A transaction of the reserve in flight (its
owner's match or withdrawal, anyone's `back` or note applied to it) is then refused and must be built again. No coin
moves; each time costs the counterparty a statement's fee, and binds one of its positions. With IR5-3's correction
every such statement shows the reserve.

**Correction.** Tool: a send that spends a reserve is built again at once where the node says that reserve's output is
spent by a statement (as `point_sent` does for a copy). Say it on `reserve open`.

**As corrected: kept, and said** (item 4). No script reads an output it does not spend, and IR5-3 needs what the reserve
holds: a statement that shows the reserve spends and writes it again. Narrowed by IR5-3's rule to closes that ask the
reserve more than the position holds; said on `reserve open`, in the limits told and in `PRINCIPLES.md`'s gap line. The
rebuild at once is not built: a send refused for it is built again in a round soon.

## IR5-5 (low): words

- `KpfBiStateBehind.sil` 247-248, `KpfBiStateLegsBehind.sil` 252-253: "where that reserve is shown, no more than it
  holds, which is the most its note can be paid". The note can be paid more (IR5-3).
- `docs/DESIGN-IR-CORRECTIONS.md` 1093-1094 ("a lie's gain is bounded by it") and 925-926 (`--bond-max`'s default: "up
  to a fifth of all that reserve holds"): a statement that does not show the reserve stakes a fifth of its nominal ask.
- `either_cmds.rs` 356 (`limits_told`), `docs/PRINCIPLES.md` 80-86 and `docs/DESIGN-IR-CORRECTIONS.md` 985 ("every
  claim then takes one share"): nothing says that notes of another market's row are paid first come, or that a
  counterparty can make its note one of several legs by a merge nobody signs (IR5-2).

**As corrected** (item 5). The two statements' comments, this review's lines of `docs/DESIGN-IR-CORRECTIONS.md` (each with a
bracket), `limits_told`, the help, `show` and `reserve open`, and `PRINCIPLES.md`'s gap line (its eight lines unchanged).

---

## Checked, no finding

**E4 (4a): a row's entries leave with its legs.**
- The three takes add `floor(n x / scale)` (`KpfResTakeLeg.sil` 245; `KpfResTakeHandOver.sil` 199, 262); the leg written
  is `size n, entry x` (`KpfResTakeLeg.sil` 168), so the payers' `floor(size x entry / scale)` (`KpfResApplyLeftBilateral.sil`
  171-174; the Many and Fee payers, per leg) takes off exactly what came in. Not below nothing; nothing once the gross
  is nothing; a row empties on net and gross alone.
- Every path a leg leaves by is a note of its legs: a close, a liquidation and a close by both write the position's
  legs; a net writes the two pieces at their own entries; a hand-over's leaver behind gets a note of its legs asking
  nothing (`KpfBiHandOverBehind.sil` 25-27, 229-237); the newcomer's take adds at the leg's own entry. A merge moves no
  row and keeps each leg's entry. A leg that leaves in pieces leaves the row at most a sompi a piece high.
  `auditIR5_rebuildC::checked_entries_follow_merge_net_and_close`: 178 KAS, 178 after a merge by nobody, 40 after a net
  (R paid cp0 the 18 KAS its pieces locked), nothing after the close.
- The gate's arithmetic: `g2 / k2` is at least 1.5e9 above 3e9 units, so no division by nothing; the net is rounded up
  and the gross down, so `W` is never low; `(e2 % g2) x a2 < 9e18`. Only a reserve of about 2.9e9 KAS could pass 64 bits
  in `esum`.
- Nobody but the owner makes a row's number grow (a take needs the owner's order or signature), and anyone may apply a
  note that takes it down: no take is refused for good by another. A take passes beyond the other rows' need only by
  "the leg asks its row no more" (a leg that sets off), as before.
- The gate reads other rows at their entries, not at the market: told before signing (`limits_told`).

**E4 (4b), within one row.** Model and scripts agree (`either::own_move_calls`; the one-leg payer and the Fee payer at
`bit == 2`). With one move, the order of notes does not matter: the first note calls. A note of a smaller move is paid
whole first where closes are at different prices, and a solvent reserve can be called by a note of a larger move and
brought back before any share: both said by the paper (rebuild C, item 7, and the limits).

**IR4-1, the sweep's new rule (`KpfResCallPayBilateral.sil` 186-208).** The third input must be a claim with no leg of
the payee reserve, whose payee is the paying reserve (`mv.slice(138, 171)`), its rest at least the paying reserve's
count at 85, under the same id, held to thirty days by `KpfObject`, and written again unchanged; `nd == aged`, so a
third input only in that branch. A third reserve's debt makes the count larger than that rest: refused. The shown
claim is moved only by its own reserve's pay (a part of 0.2 KAS or more, real coins) or by another sweep showing it; a
claim to a reserve cannot be ended by a key. Nothing else holds the sweep off. Rings of three stay called: told.

**IR4-2 and IR4-4 (the five price answers).** Whose favour is read from `stater`, bound in the change; a key of neither
side is held to the spread both ways; the stater's side is rounded inward (`hi` down, `lo` up), g's side as before; the
liquidator's favour comes out as before. The two answers of both margins keep their sizes.

**IR4-5's other questions.** The shown reserve must be the side `ns`'s (`rm.slice(138, 171)`), a live object of the id,
written again as it was; a stranger's shown reserve must be called. An owner that draws its own reserve down lowers the
bonds of lies whose notes ask that reserve only; it can already pay all it holds free to anyone (E3, told).

**IR3-4.** Four copies of `KpfStmtDisputePoint` and of `KpfBiState` at `library create`: 132 copies, storage mass
439,960 of 500,000 (`auditT39_either::library_genesis_masses`).

**The tool's other corrections.**
- The walk of 47 scripts: 50 addresses a request, 32 unread outpoints a round; the chain reader checks the number of
  arguments before it indexes them (`bwatch_either.rs` 196-230) and reads only accepted transactions, whose rows the
  scripts held to four. The claimants' watch (`CALLED`) grows with the called reserve's positions: one request a round,
  one close a round a reserve; each position cost its maker a match and a least.
- The random apply delay (`bwatch.rs` 1705-1713; `bwatch_either.rs` 705): drawn below one dispute period and added
  after the dispute period; no dispute is cut short, and the loop's own statements are applied at once.
- The committee's price note: `note_in` matches kind, market (whose id binds the committee), library and time; the
  citation is checked by `KpfPriceCite` on chain; the members' signed prices are attested against an epoch table of the
  leg's committee, which `KpfPriceWrite` checks on chain. The loop answers by the note's verdict, also against its own
  statement: it then takes the answerer's half, where another answerer would take it.
- `--bond-max` said: bounds price points alone, as since IR3-6.

**Pins.** `cargo run -p kpf-artifacts --jobs 2 -- check`: "pinned artifacts match a fresh compile". Every source and
artifact named in the either (29) and bilateral (19) manifests has the sha256 the manifest says and the script length
its artifact compiles to; every line of the three `SHA256SUMS` (59, 39, 209) matches its file. The bilateral manifest's
sha256 is `261e59ce...3bc3857` and the default's `31565097...eceeb`, as `either_engine.rs` 874-875 pins them.
`either_engine` (27), `auditT39_either` (7) and `auditIR4_rebuildB` (10) pass.

---

## Tests added

Each `ir5_` test passes while the attack it names succeeds; the `checked_` test shows an honest path. Commands (one
cargo at a time):

```
CARGO_BUILD_JOBS=2 cargo test -p kpf-protocol --jobs 2 --test auditIR5_rebuildC -- --nocapture
CARGO_BUILD_JOBS=2 cargo test -p kpf-cli --jobs 2 --test auditIR5_tool_cli -- --nocapture
```

- `crates/kpf-protocol/tests/auditIR5_rebuildC.rs` (5 passed): `ir5_2_a_merge_makes_a_note_of_two_legs_paid_first_come`,
  `ir5_2_notes_of_another_markets_row_are_paid_first_come`, `ir5_3_a_liar_leaves_the_reserve_unshown_and_raises_the_disputes_bond`,
  `ir5_3_the_cap_reads_what_the_reserve_holds_before_coins_come_in`, `checked_entries_follow_merge_net_and_close`.
- `crates/kpf-cli/tests/auditIR5_tool_cli.rs` (2 passed): `ir5_1_one_dispute_taken_first_drops_the_chain_and_strands_the_coin`,
  `ir5_3_the_loop_posts_the_bond_a_liar_chose`.
- `[[test]]` entries added to `crates/kpf-protocol/Cargo.toml` and `crates/kpf-cli/Cargo.toml`. No script, model,
  builder, tool code or existing test changed. The full workspace was not run.
