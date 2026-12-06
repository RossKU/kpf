# Review IR4: rebuild B of the corrections of IR1 and IR2 (7 December 2026)

**Scope.** Commit `84c6cf4` on `review/2026-12-07` ("Rebuild B of the corrections of reviews IR1 and IR2"), read at
that commit (`git show 84c6cf4:<path>`), not in the working tree. The nine scripts it changed
(`KpfResWithdrawBilateral`, `KpfResCallPayBilateral`, `KpfBiStateBehind`, `KpfBiStateLegsBehind`,
`KpfBiAnswerPriceBehind`, `KpfBiAnswerPriceLegsBehind`, `KpfBiAnswerPriceHoldingFeeBehind`, `KpfBiAnswerPrice`,
`KpfBiAnswerPriceHoldingFee`); the scripts they lean on (`KpfObject`, `KpfStmtDisputePoint`, `KpfPriceWrite`, the
payers, the match and the hand-overs); the model (`either.rs`, `thin.rs`, `bilateral.rs`), the builders
(`either_build.rs`, `bilateral_build.rs`), the tool's changed parts (`bwatch_either.rs`, `either_cmds.rs`); the
artifacts and pins; `docs/DESIGN-IR-CORRECTIONS.md` (sections 2, 3, 7 "Decided", "As built"), reviews IR1 and IR2.
Nothing compiled or run, no test or source changed; arithmetic by `node -e`. Line numbers are those at `84c6cf4`. Ten
DAA a second: thirty days are 25,920,000 DAA.

## Summary

| | Severity | One line |
|---|---|---|
| IR4-1 | medium | The sweep by age ends any claim to a reserve whose part now is below a note's least, nothing included. Where the payer waits on a third reserve held open thirty days, the payee's whole later share is written off and goes to the payer's owner. The payee's own loop sends that sweep |
| IR4-2 | medium | Anyone's close of a side behind a called reserve is judged for the side said, whoever states it. The other side, or any key it uses, gets g against the called reserve's claimants, where its own close gets the spread |
| IR4-3 | medium | The tool states its own closes and its loop's closes at the reading, not shaded, with no bond shown or bounded. With E5 a reading 10 to 15.5 bp in the stater's favour is WRONG; with E2 the bond it loses is a fifth of the ask |
| IR4-4 | low | On the stater's own side `hi` is rounded up and `lo` down: up to one sompi of price beyond the spread, twice the spread at a price near 1,000 sompi |
| IR4-5 | low | E2's bond follows the nominal ask, not what the paying reserve can pay: a true close on a thin or called reserve stakes up to twice an ask it cannot collect; rows nobody can afford to close stay full (and feed IR4-1) |
| IR4-6 | low | The model judges the stater's favour at g / 4, not at the citation's spread: `statement dispute --price` refuses a dispute the script would answer WRONG (a 2 bp band at the testnet's terms) |
| IR4-7 | low | Words: a design page still keeps the write-off as chosen; the age sweep is described as of "one below a note's least" with its late share going "to the payer's other claims"; anyone's close "is counted" whoever states it |

---

## IR4-1 (medium): the sweep by age writes off a claim that would still be paid

**Where.** `KpfResCallPayBilateral.sil` 148-163 (the share and `p`), 183-189 (the sweep), 192 (`off`), 203-208 (the
call ends), 231 (the note into the payee asks `p + off`); `KpfResWithdrawBilateral.sil` 96-97; `either.rs` 946-953;
`bwatch_either.rs` 770-800 (`call_duties`).

**The defect.** The sweep asks `whole == 0 && p < NOTE_MIN` (183). `p` is the claim's share of what the reserve has held
for its claims, less what the claim was paid (158). A claim that was paid its share has `p = 0`. So the sweep by age
(184-187) is not only of "a part below a note's least": it ends every claim to a reserve that has been paid what is due
so far, and writes off all the rest of it (192), whatever the payer is still owed (184 asks only the age). The paper's
case is two reserves that owe each other. The script does not see who owes the payer. Where a third called reserve owes
it, the sweep ends the payee's claim; the note into the payee asks the whole rest (231), so the payee's count falls by
it; the call ends with its last claim (203-208). What the third pays later comes into a reserve that is not called and
owes nothing, and its owner withdraws it (`KpfResWithdrawBilateral.sil` 96-97; the count at 85 is not read). The other
claims do not get the swept part either: each share is `amount x W / owed` with `owed` still counting the swept claim
(148-157), so its part stays in the reserve until the call ends, and is then the owner's.

**Numbers (c).** R1 is called with 10 KAS for its claims and one claim, R2's, of 50 KAS; R2 was paid its share, 10 KAS
(50 x 10 / 50). R1 is owed 40 KAS (its count) by a claim on R3. R3 is called, holds 30 KAS for 60 KAS of claims, and
one of its rows still has a unit. Thirty days on, anyone sweeps R2's claim: `p = 0`, 40 KAS written off, R1 not called.
When R3's rows empty, R1 receives 40 x 30 / 60 = 20 KAS and W1, R1's owner, withdraws them. R2 is paid 10 KAS in all.
Without the sweep by age R2 is paid 30 KAS (W = 10 + 20, 50 x 30 / 50). This is IR1-1's outcome (the owner keeps what
comes in later), reached with no signature.

**What holds R3's rows full thirty days.** IR1-3: one late anyone's close freezes the position while no void is built
at the command line. IR1-2: each price dispute nobody answers holds the side 2,601 DAA; thirty days are 9,965 such
holds, about 95 KAS of fees at 0.0095 KAS a lapse if closers retry at every chance, far less if they retry less. A
market nobody prices (T42-2). Or nobody closes: R2's loop follows R1 but not R3 (IR1-4 is one step deep).

**The payee's own loop does it.** `call_duties` pays or sweeps every claim to a watched reserve (770). At thirty days
`share_paid_at` returns the sweep (`either.rs` 946-953) and the loop sends it (789-801). Where R2's loop holds R1's
file, R2's own loop writes off R2's 40 KAS.

**The papers.** `DESIGN-IR-CORRECTIONS.md` 340, `KpfResCallPayBilateral.md` 42-45 and `PRINCIPLES.md` 82 speak of "one
below a note's least" and a share that goes "to the payer's other claims ... bounded by that one claim's share". The
bound is that claim's whole share of every later payment, and it goes to the payer's owner.

**Correction.**
- Script (`KpfResCallPayBilateral`, the branch at 184-187): ask, at place 2, a claim of the payee reserve that names
  the payer as its payee (under the payee's id, its payee field `mv.slice(138, 171)`), written again as it was, and
  require its rest (`amount - paid`) to be at least the payer's count at 85. `KpfObject` then holds it to the same
  thirty days. The payer is then owed by its payee alone: the pair the rule was made for. A third reserve's debt
  refuses it. About +120 bytes (e); one more input and output of the id (`OpCovInputCount(id) == 3` in that branch).
  Rings of three reserves or more stay called: told to users.
- Tool: the loop sweeps a claim to its own reserve by age only in that case; otherwise it alarms with the third
  reserve's id and the DAA from which its rows have been full.
- Papers: the bound and who gets the late share, said as above.

**Tests.**
- `auditIR4_rebuild_b::ir4_1_a_third_reserve_held_thirty_days_gives_the_payees_share_to_the_payers_owner`: the book
  above at the engine. As built: the sweep at `STALE` is taken with `p = 0` and 40 KAS written off; R3's 20 KAS land in
  R1, not called; W1 withdraws them; R2 has 10 KAS where the order without the sweep pays 30. After the correction: the
  same sweep refused with no claim of R2 to R1, and refused with one whose rest is below R1's count; the book of
  `ir1_5_two_called_reserves_end_after_thirty_days` still ends.
- `auditIR4_cli::ir4_1_the_payees_loop_does_not_write_off_its_own_claim`: R2's loop at thirty days sends no sweep and
  alarms.

**As corrected (7 December 2026, rebuild C).** The review's rule (`KpfResCallPayBilateral`, 1,863 to 2,181 bytes): the
sweep by age shows at place 2 the payee's own claim to the paying reserve (its fields `dpaid`, `dkey`, `damount`),
held by `KpfObject` to the same thirty days, its rest at least the payer's count at 85, and written again as it was;
place 2 repeats the claim's elsewhere. A third reserve's debt refuses it; rings of three or more stay called (told before
signing). Model `either::share_paid_at(.., counter)`, `SharePaid::counter`; builders `call_pay_behind_at(.., counter)`
and `call_pay_behind_shown`. Tool: the loop sweeps by age only with the payee's claim from its folder and otherwise
alarms (a third reserve owes it, or from which DAA the three are thirty days old); `reserve apply-note --counter FILE`.
`auditIR4_rebuildB::ir4_1_a_third_reserves_debt_keeps_the_claim_refused` (R2 paid 30 KAS in all),
`ir4_1_swept_where_nothing_is_owed_or_by_the_payee_alone`; `auditIR1_call::ir1_5_...` shows R2's claim to R1.

## IR4-2 (medium): anyone's close is judged for the side said, whoever states it

**Where.** `KpfBiStateBehind.sil` 183-200 (`KpfBiStateLegsBehind.sil` 188-205); `either.rs` 1123; the price answers
`KpfBiAnswerPriceBehind.sil` 253-264, `KpfBiAnswerPriceLegsBehind.sil` 259-270, `KpfBiAnswerPriceHoldingFeeBehind.sil`
260-271; `thin.rs` 1544-1547 (`favours_up`).

**The defect.** The stranger's branch takes any key but the side said's (183): the other side's key passes, and so does
any key it makes. E5 reads whose favour from the side said and the kind (254-256), not from who states. So a close of
side A (behind its called reserve RA) stated by B, or by a key of B's, is judged as A's own close: within the spread in
A's favour, within g against A. Against A is B's favour. B's own close (side said B) gets only the spread. The model
agrees with the scripts (`either.rs` 1123 refuses only the side said's key; `favours_up` reads the side said), so the
tests did not see it. The paper assumed anyone's close is the claimants' ("As built", item 2).

**Numbers (c).** A long 10 units at 10 behind RA, called; B in the position or behind RB. The committee's price 10,
spread 10 bp, g 50 bp. B's own close is right down to 9.99; B's close "for A" is right down to 9.95. B takes 0.4 KAS more
of RA on a 100 KAS notional (0.5 against 0.1), that is of RA's claimants. Where B is behind and loses, its note is its
own reserve's: E2 counts no ask (242) and the bond is the base, though `KpfBiStateBehind.md` 24 says anyone's close is
counted.

**Correction (script, the three answers of the 249 form).** Read whose favour from the stater: where `stater` is the key
of side A or B in `moving`, that side's favour (kind 3 then needs no flip); where it is neither key, judge the price
within the citation's spread on both sides. About +40 bytes each (e); the model's `favours_up` takes the stater. Refusing
B's own key in the stranger's branch alone does not serve: any other key does the same. The two answers of both
margins are unchanged (`KpfBiState.sil` 183 holds the stater to the side's key). The cost: an honest anyone's close is
then right only within the spread either way, so the loop states it at the committee's own signed price where it has
one (E1's folder) and otherwise tells the risk.

**Test.** `auditIR4_rebuild_b::ir4_2_a_stranger_closes_a_called_side_at_g_against_it`: as built, B's key and a fresh key
each state anyone's close of A at 9.95 and `KpfBiAnswerPriceBehind` answers RIGHT, while B's own close at 9.95 is WRONG.
After the correction: anyone's close at 9.95 and at 10.05 answered WRONG, at 9.99 and 10.01 RIGHT; a side's own close
judged as before.

**As corrected (7 December 2026, rebuild C).** The three price answers of the 249 form read whose favour from the stater:
a key of side A for A, of side B for B, whatever side the statement names; a stater that is neither side's key is held to
the citation's spread on both sides (1,686 to 1,703, 1,699 to 1,716, 1,723 to 1,740 bytes, with IR4-4). Model
`thin::stater_favours_up`, `price_right_stated`, `Position::rows_wrong_point_stated`; `Either::wrong_point_at` and
`either_build::answer_price_behind` by the stater. Tool: the loop judges by the stater (`bwatch::beyond_stated`); its
anyone's close is stated at the committee's price of its price note where the folder holds one, else at the reading,
said; `position close --shade` moves a price only for a side's key. B's key at 9.95 is WRONG now.
`auditIR4_rebuildB::ir4_2_anyones_close_is_judged_for_its_stater_refused`,
`ir4_2_an_honest_close_stated_at_the_citation_is_right`.

## IR4-3 (medium): the tool states its closes unshaded, and posts E2's bond unshown and unbounded

**Where.** `either_cmds.rs` 640-679 (`state`: the price as given, 646; the end printed without its bond, 671);
`bwatch_either.rs` 814-837 (`close_called`: the reading as it is, 826; no `--bond-max`), 878-901 (`liquidate`: the
reading as it is).

**The defect.** E5 makes a price beyond the citation's spread in the stater's favour WRONG. Two readers of one grid time
differ by up to 15.5 bp, and the testnet's committee signs at a spread of 10. E2 makes the bond of a close that asks
another's reserve a fifth of the ask at 1,000 bp. The tool states at the price given or read and never shades it; it
prints no bond for a side's own close; the loop's anyone's close is not held to `--bond-max`. The paper's model lines
("the tool states a close at its reading shaded by the spread against itself", E5; "the tool's texts say the bond before
it is posted", E2) are not built. "As built" tells users to shade by hand, but the loop states without them.

**Numbers (c).** A long 10 units entered at 5, B behind RB, committee price 10.00, spread 10 bp: right up to 10.01. A's
feed reads 10.012; its close asks RB 50.12 KAS; the bond is 10.024 KAS. Disputed and answered with the citation: WRONG.
A loses 10.024 KAS (5.012 to the answerer, the rest to the copy); the disputer has its bond back. The price difference
was 0.12 KAS. Anyone with the committee's notes is paid 5 KAS to catch it. A claimant's loop closing a called side that
wins 30 KAS posts 6 KAS whatever its `--bond-max`.

**Correction (tool, no bytes).** Every price the tool states (`position close`, `position liquidate`, `close_called`,
`liquidate`) moved against the stater by the most spread a citation may hold (`thin::spread_most`, 12 bp at g 50), or
stated at the committee's signed price where the loop holds it (E1); the bond printed before signing; `close_called`
held to `--bond-max`, with an alarm above it.

**Tests.** `auditIR4_rebuild_b::ir4_3_an_honest_close_12_bp_in_its_favour_loses_a_fifth_of_its_gain` (engine: A's close
at 10.012 with its 10.024 KAS bond answered WRONG; A's loss and the answerer's 5.012 KAS);
`auditIR4_cli::ir4_3_the_loop_shades_its_close_and_holds_it_to_bond_max` (the loop's anyone's close of a long side is
stated at the reading less 12 bp, rounded down; a close whose bond is above `--bond-max` is not sent and alarms;
`position close` prints the bond).

**As corrected (7 December 2026, the tool).** The loop's own ends (`close_called`, the liquidations of both forms) state
each reading moved against their stater by the most spread a citation may carry (`bwatch::shade`, `thin::spread_most`:
12 basis points at a tolerance of 50), rounded away from the stater; `close_called` prints its bond and, where
`--bond-max` is said, is not stated above it (an alarm). `position close` and `position liquidate` of the 249 form print
the bond before signing and the E5 line, and `--shade` moves the price as the loop does. `bwatch::tests::e5_judged_one_
sided_and_ends_shaded`, `either_cli::the_tools_corrections_at_the_command_line`.

## IR4-4 (low): rounding on the stater's own side lets a sompi through

**Where.** `KpfBiAnswerPriceBehind.sil` 260, 262; the same two lines in the four other answers
(`KpfBiAnswerPriceLegsBehind.sil` 266, 268; `KpfBiAnswerPriceHoldingFeeBehind.sil` 267, 269;
`KpfBiAnswerPrice.sil` 258, 260; `KpfBiAnswerPriceHoldingFee.sil` 259, 261); `thin.rs` 1556, 1558.

**The defect.** On the stater's side `hi` is rounded up and `lo` down, as g's were. That is outward, in the stater's
favour: up to one sompi of price beyond the spread, and each priced unit (`n / sc`) is paid that sompi more.

**Numbers (c).** c = 1,001 sompi, spread 10: the exact bound is 1,002.001, `hi` is 1,003: 9.98 bp beyond the spread,
twice it. Down: exact 999.999, `lo` 999. At c of 10^5 sompi or more the excess is below 0.1 bp.

**Correction.** On the stater's side round inward: `hi = c * (BPS + spread) / BPS` and
`lo = (c * (BPS - spread) + BPS - 1) / BPS`; g's side as built. A few bytes a script; the model the same.

**Test.** `auditIR4_rebuild_b::ir4_4_a_sompi_beyond_the_spread_is_wrong`: c 1,001, spread 10, g 50. A long's close at
1,003 RIGHT as built and WRONG after, at 1,002 RIGHT; B's at 999 RIGHT as built and WRONG after, at 1,000 RIGHT;
`price_right_sided` agrees each time.

**As corrected (7 December 2026, rebuild C).** On the stater's side `hi` is rounded down and `lo` up in the five answers
(the two of both margins keep their sizes, 1,686 and 1,687 bytes, with new bytes; the three of the 249 form are in
IR4-2's numbers); `thin::price_right_sided` the same. `auditIR4_rebuildB::ir4_4_a_sompi_beyond_the_spread_is_wrong`
(both forms).

## IR4-5 (low): E2's bond follows the nominal ask, not what the reserve can pay

**Where.** `KpfBiStateBehind.sil` 242-246; `KpfBiStateLegsBehind.sil` 247-251; the rate's range,
`KpfOrderMatchBehind.sil` 265-266 (1 to 10,000 bp).

**The defect.** The ask counted is the note's nominal ask. A note that asks a reserve more than it holds free calls it,
and the stater gets a claim paid by share. The stater still stakes twice the rate of the nominal ask. Every position of
a called reserve must be closed before any share is paid; whoever closes them (the other sides, the claimants) posts
that bond. Whoever cannot leaves the rows full, which IR4-1 turns into a write-off after thirty days.

**Numbers (c).** A reserve holds 10 KAS free; a true close asks it 100 KAS. The bond is 20 KAS at 1,000 bp and 200 KAS
at 10,000 bp, for a claim whose first share is at most 10 KAS. It comes back at the application (about 70 s), if the
stater had it to post.

**Correction (the founder's choice).** (a) Tell it: the tool shows the bond and the paying reserve's free coins before
signing. No bytes. (b) Where the paying reserve is shown (anyone's close shows it; a side's own close could show it as
an option), count the ask at no more than what that reserve holds (`rm` 67..75). About +30 bytes each (e). A lie's gain
is then bounded by what that reserve holds and its share of later coins, so the stake still follows the gain.

**Test.** `auditIR4_rebuild_b::ir4_5_a_true_close_on_a_thin_reserve_stakes_twice_the_rate_of_its_ask`: a reserve with
10 KAS free, a true close asking 100 KAS: bond 20 KAS (200 at 10,000 bp); the note calls the reserve; the claim's first
share is at most 10 KAS. With (b) and the reserve shown: bond 2 KAS.

**As corrected (7 December 2026, rebuild C).** (b): where the reserve the note asks is shown, its ask counts no more
than that reserve holds (67..75) in `KpfBiStateBehind` (2,025 to 2,139 bytes) and `KpfBiStateLegsBehind` (2,040 to
2,151). Anyone's close shows the side's called reserve as before (capped where it is the note's); a side's own
statement may show the note's reserve, called or not, written again as it was. Model `Either::ends_by_shown`,
`bond_of_end_shown`; builder `end_behind_shown`; the chain reader rebuilds the bond from the reserve shown. Tool:
`position close --reserve R` by the side's key; the loop's own close shows the note's reserve where its folder holds it.
`auditIR4_rebuildB::ir4_5_the_bond_follows_what_the_reserve_holds_refused` (20 KAS as built, 2 KAS shown; the capped bond
with nothing or another reserve shown refused); `auditIR1_call::ir1_3_...` (anyone's close showing R stakes 5.16 KAS).

## IR4-6 (low): the model judges at g / 4, not at the citation's spread

**Where.** `either.rs` 1103; `bilateral.rs` 1464, 1493; `thin.rs` 1536; `bilateral_cmds.rs` 1605-1613.

**The defect.** Chosen on purpose ("As built", item 1): what the model calls wrong, every citation calls wrong. The
reverse does not hold. At g 50 the model allows 12 bp in the stater's favour where the testnet's citation allows 10. So
`statement dispute --price` on the form of both margins refuses a dispute in that band ("a dispute would be answered
right and lose its bond") that the script answers WRONG. `--point` builds it. The loop judges prices two-sided and is
not affected. The builders of the two answers use the citation's own spread and match the scripts.

**Correction (tool).** Judge at the committee's spread where it is known (its epoch table, or a price note of that
committee and market); `spread_most` only where none is.

**Test.** `bilateral_cli::ir4_6_a_dispute_eleven_bp_in_the_staters_favour_is_built`: g 50, spread 10, a close 11 bp in
its stater's favour: `statement dispute --price` builds the dispute, and the answer by citation is WRONG.

**As corrected (7 December 2026, the tool).** `Bilateral::wrong_point_spread` judges at a spread given;
`statement dispute --price` judges at the committee's spread where it is at hand: `--price-note FILE` (its price and
spread), or `--epoch-table FILE` (its spread); `thin::spread_most` only where neither is. `auditIR3_watch_cli::ir4_6_a_
dispute_eleven_bp_in_the_staters_favour_is_built`.

## IR4-7 (low): words

- `docs/DESIGN-RESERVE-EITHER-SIDE.md` 2136 and 2200-2208 keep "a claim owed to a reserve keeps its owner from
  withdrawing" and "CHOSEN HERE: the owner may write it off (`KpfResWithdrawBilateral.forgo`)"; 2221-2224 list
  `forgone` and `forgo_behind`. A replaced rule is deleted, not kept beside the new one (`PRINCIPLES.md`, top).
- `docs/spec/scripts/KpfResApplyLeftBilateral.md` 26: the count "keeps its owner from withdrawing while above nothing".
- `docs/PRINCIPLES.md` 82, `docs/spec/scripts/KpfResCallPayBilateral.md` 41-45, `docs/DESIGN-IR-CORRECTIONS.md` 340 and
  654: the sweep by age is said to be of "one below a note's least" and its late share to go "to the payer's other
  claims"; it ends any claim to a reserve whose part now is below a least, nothing included, and the late share goes to
  the payer's owner (IR4-1).
- `docs/spec/scripts/KpfBiStateBehind.md` 24: "Anyone's close (the stater is no side's key) is counted": the stranger may
  be the other side's key, and a note of its own reserve stakes the base (IR4-2).

**Test.** `auditIR4_cli::ir4_7_no_living_page_keeps_the_write_off`: no page outside `docs/audit` and `docs/legacy` holds
"may write it off" or "keeps its owner from withdrawing".

---

## Checked, no finding

**IR1-1: no other path to a called reserve's incoming shares.**
- The withdrawal refuses a reserve that owes claims (`KpfResWithdrawBilateral.sil` 96) and one that is called (97). Its
  keep counts no gain (99-122), so the old block never held a coin that a claimant or the other side of a leg was owed.
  The one thing that moves: a reserve not called and owed may now be drawn to its keep, so if it is called later its
  claimants share a smaller W. The keep was the promise; the count never was.
- `back` asks no share paid and nothing written off (174-175) and at least what the claims ask (176). It leaves 76..84
  as it was (183), so the withdrawal stays shut until the claims are paid whole by the payer
  (`KpfResApplyLeftBilateral.sil` 218-229).
- The payers move the count only by notes tied to claims, up by a note with legs, down by a note of coins (206-216); no
  payer reads it to decide a payment. The takes copy 84..93; `KpfBackedDeposit` keeps it and needs the owner's key. No
  other script of this form reads it.
- The old `forgo` dispatch, built by hand on the pinned script, is refused at the engine
  (`auditIR1_call.rs` 373-381). `either::withdrawn` mirrors the script (`either.rs` 649-656).
- A withdrawal after a call ends takes what came in after it. That is right where the claims were paid whole, ended by
  their own keys, or swept with nothing owed to the reserve. It is wrong only after a sweep by age (IR4-1).

**IR1-5: the age cannot be reached early.**
- `KpfObject.sil` 39-47 holds each object named at places 0, 1 and 2 to the age in the copy's signature script at
  25..34, the very `ageb` the pay reads (186). The reserve is at place 0, the claim at 1 and 2; they are the only inputs
  of the id (125).
- A second copy naming them at age nothing would have to accept the same two inputs and outputs: a second pay fails
  186 (unsigned) or 180 (signed: a claim to a reserve); the withdrawal and `back` ask one input of the id (133, 180).
  None found.
- An object's age is its output's, kept by consensus. The script's copy is not an object and has no age to forge. A
  reserve cannot be made again under its id with an older output.
- 30 x 86,400 x 10 = 25,920,000 = `STALE`; `either::STALE_DAA` and the builders write exactly that (`either_build.rs`,
  `call_pay_behind_as`, both inputs' sequence).
- Only the owner's deposit (its key), coins coming in and payments of its claims make the reserve young again. No other
  party can hold the sweep off. Each sweep by age makes the reserve young, so a reserve with several claims to reserves
  sweeps one a month; with IR4-1 as built this slows the harm.

**E2: what it closes, and what it cannot be shaped around.**
- The test "the stater's own" reads the right bytes: side 1's key at 1..33, side 2's at 34..66 (242). The two keys of a
  position always differ: the match (`KpfOrderMatchBehind.sil` 179), a hand-over (`KpfBiHandOverBehind.sil` 157-158)
  and a taken offer (`KpfOfferTakeBehind.sil` 167-168) refuse a newcomer equal to either. A participant cannot hold both
  sides and ask the other side's reserve at the base.
- The dust-leg lie of IR2-2 is a close (kind 4) whose note asks the other side's reserve: scaled in both scripts (242-244;
  `KpfBiStateLegsBehind.sil` 247-249), by a side or by a stranger. A liquidation's note is the liquidator's own reserve
  and stakes the base, but what it can take is the liquidated side's margin, held by the position (223-230).
- One end, one statement, one note (211); the end closes the position, so an ask is not split over statements. A net
  reads no price.
- `Either::bond_of_end` (`either.rs` 1202-1207) equals the script for every kind and for the stranger, and refuses an
  overflow where the script's arithmetic does. The chain reader rebuilds the bond from `ns` and `asked` at places 11 and
  12 of the arguments (`bwatch_either.rs` 105).
- `--bond-max`: a dispute posts the statement's bond, so a watch's limit must be a fifth of the largest ask it guards.
  Told in "As built".

**E5: the direction and the spread.**
- `said` and `kind` are bound by the change the point holds (`KpfBiAnswerPriceBehind.sil` 163-173): no answer can flip
  them. `KpfBiState.sil` 183 binds the side said to the stater's key. `KpfBiStateBehind` does too, but for the stranger's
  branch (IR4-2).
- `up` is right for side A and B, for kind 3 (flipped to the liquidator), and for kind 2 of the form of both margins (a
  higher price lets a long withdraw more). The direction is the leg's byte 94..102 in a leg of 111 bytes and of 129
  (the fee's 18 bytes follow the leg, `bilateral.rs` `fee_leg_bytes`). Each row is judged with its own leg and a
  citation of that leg's market, so legs of several markets are right.
- The spread is the citation's (233-241): not below nothing, and four times it at most g, so no citation opens more
  than g / 4 in the stater's favour. A price note's spread is the committee's epoch value (`KpfPriceWrite.sil`
  107-111), not its writer's choice.
- `thin::price_right_sided` and `favours_up` equal the scripts (rounding included: IR4-4). The builders of the two
  answers use the citation's own spread (`bilateral_build.rs` 740, `either_build.rs` 336).

**Pins and artifacts.** At `84c6cf4` the sha256 of every source and artifact named in the three manifests (29 of
`artifacts/either`, 19 of `artifacts/bilateral`, 104 of the default library) and of every line of the three
`SHA256SUMS` (59, 39, 209) equals the file's. Each artifact's bytecode length equals its `script_len`. The seven sizes
of the 249 form and the two of both margins equal the table in "As built". The bilateral manifest's sha256 is
`d14082120277653da89afcf51160b38219dc7cebade336e381ac5cba29e2aa45`, as `either_engine.rs` 875 pins it; the default
manifest's is unchanged (`31565097...eceeb`, 874).

**Not done.** No suite was run and no transaction was built; every "as built" outcome above is read from the scripts and
the model, with the numbers by `node -e`.
