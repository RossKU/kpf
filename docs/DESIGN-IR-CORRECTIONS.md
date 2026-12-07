# Corrections of review IR1 and of the economics as built (on paper, 7 December 2026)

Status: a paper of corrections by one protocol designer, for the builder to take or leave. Read at branch
`review/2026-12-07` (the code at `b47a42d` and three review commits: `docs/audit/REVIEW-IR0-consistency.md`,
`docs/ECONOMICS-AS-BUILT.md`, `docs/audit/REVIEW-IR1-reserve-call.md` with `crates/kpf-protocol/tests/auditIR1_call.rs`).
Nothing compiled or run; no script or source changed; arithmetic by `node -e`. Sizes not printed by a run are estimates.

`docs/PRINCIPLES.md` holds over this page. No correction here asks for a funding rate from the total open interest, a
fund shared by everyone, a pool every trade touches, an operator or admin key, or a party in the middle by role
(`docs/GOAL.md`, "Not goals"). The five economic items are being checked at the engine by another reviewer while this
is written: each is marked **pending engine check**, and each correction says what becomes of it if that check finds
otherwise.

Marks: **(c)** computed here from constants in code or the reviews' books; **(e)** estimated (a script's bytes from the
size of a comparable entry; a transaction's fee at the relay floor, 100 sompi a gram, at 2.5 grams a byte, the high end
of the measured ratios, `docs/ECONOMICS-AS-BUILT.md`, "Reference terms"); **(m)** measured in a review or a run, with its
source. Ten DAA a second (the price grid of 100 DAA is 10 s): a day is 864,000 DAA, thirty days 25,920,000.

Words: side A, side B; a side in the position; a side behind a reserve; the reserve's owner; a claimant (a key or a
reserve that a claim of a called reserve pays); the other side of a position the reserve backs.

## 0. The answer first

| # | Finding | Correction | Where | Bytes |
|---|---|---|---|---|
| IR1-1 | high: `forgo` opens the sweep of a called reserve | delete `forgo` and the withdrawal's read of what claims owe the reserve: nothing an owner signs moves that count | `KpfResWithdrawBilateral` | about -400 (e) |
| IR1-4 | high: a claimant's loop holds none of the called reserve's other positions | the loop learns, follows, judges and closes every position naming a called reserve its keys are owed by or face | tool: `bwatch_either.rs` `watched`, `duties`; `bwatch.rs` `learn` | 0 |
| IR1-6 | low: a note into a called reserve waits on its owner's loop | the same loop applies notes into that reserve | tool: `bwatch_either.rs` 681 | 0 |
| IR1-2 | medium: anyone's close disputed for free | the loop answers the end and the rows of its funder's statements, and (with E1) the price | tool: `bwatch_either.rs` 664-673; `either_cmds.rs` 713 | 0 |
| IR1-3 | medium: a late close freezes a position | `statement void` of this form, at the command line and in the loop | tool: `either_cmds.rs` 134; `bwatch_either.rs` duties | 0 |
| IR1-5 | low: two called reserves that owe each other stay called | the sweep of a claim to a reserve also after thirty days with nothing moving | `KpfResCallPayBilateral` | about +20 (e) |
| E1 | a price lie costs fees alone when unanswered | the loop's price writer; members sign every grid time on testnet-10 | tool and the committee's operation | 0 |
| E2 | the bond is sized by the position, not by the ask | the bond's base takes what the note asks of a reserve not the stater's own | `KpfBiStateBehind`, `KpfBiStateLegsBehind` | about +25 each (e) |
| E3 | the owner's drain through a colluder, with no lie | **no correction inside the principles at a cost found**: the line told before signing; a band on entries left to the founder | tool texts | 0 |
| E4 | first come until a note finds a reserve short; the gate reads one row | the gate over every row; the call by the note's own move on its row | the three takes, the payers | about +250 a take, +30 to +180 a payer (e) |
| E5 | the 50 bp tolerance is a free option to whoever closes first | a one-sided price check: within g against the stater, within the committee's spread in its favour | the price answers | about +45 each (e) |

Order (section 4): one rebuild of the library of this form for IR1-1, with IR1-5 and E2 in it (and E5 if decided in
time), beside the tool's work on the loop (IR1-4, IR1-6, IR1-2, IR1-3, then E1) and the limits told at once; a second
rebuild for E4 (and E3's band if chosen). Limits to tell users where no correction exists: section 6. The founder's
questions: section 7.

---

## 1. What the corrections rest on

- **The count of what claims owe a reserve** is at 84..93 of a reserve's 171 bytes (forms.md: "what claims owe this
  reserve"). The payers count it up by a note of legs with no key and down by a note of coins
  (`KpfResApplyLeftBilateral.sil` 206-216 and twins; below nothing where the coins come first, T41-5); `forgo` writes it
  nothing (`KpfResWithdrawBilateral.sil` 183); the withdrawal refuses while it is above nothing (99); the sweep refuses
  while it is above nothing (`KpfResCallPayBilateral.sil` 178). The paper that chose the block says it holds no coin of
  anyone: "What a reserve is owed is counted as nothing by the withdrawal either way (no gain is counted, review T39), so
  neither the block nor its write-off holds or frees a coin of anyone else" (DESIGN-RESERVE-EITHER-SIDE.md, "A reserve
  that cannot pay in full", CHOSEN HERE). The sweep is the one reader to which the count matters.
- **The ledger's 69 bytes** (sum of gross, three numbers, the root's push): 9..18 what the call has paid its claims, 27..36
  what claims wrote off; 18..27 is written by no script of this form (the payers pass `gb.slice(9, 69)`, the pay passes
  `gb.slice(18, 27)`). Free if a later correction needs a number; none here does.
- **An object's age** (`ageb`) binds every object an operation names: `KpfObject.go` requires `this.ageDaa >= age` of
  each object at places 0, 1 and 2 (`KpfObject.sil` 42-47). In `KpfResCallPayBilateral` that is the reserve and the claim.
- **A statement's bond** on a position of 249 bytes is twice the greater of the lesser margin and the counter margin
  asked of the stater's side, at the position's bond rate, 0.2 KAS at the least (`KpfBiStateBehind.sil` 232-241). A
  dispute posts the bond the change names (`KpfStmtDisputePoint.sil` 148); every answer splits two equal bonds. The
  bond rate is a term of the reserve's id (`KpfResTakeLeg.sil`, the id check): the reserve's owner chooses it.
- **A point of a close (kind 4) nobody answers lapses with both bonds back** and the position returns as the close bound
  it, the stating side's time written `t0 + 2(maxDelay + 2 disputePeriod) + 1` (`KpfStmtDisputePoint.sil` 175-220;
  `KpfBiStateBehind.sil` 249). A script cannot hold a transaction to "no later than" (`KpfStmtDisputePoint.sil` 238-241):
  lateness is ended by a void.
- **The break-even** of a lie of gain G, stake S, fees f a try, caught with probability p and answered with q:
  `p* = G / (G + qS + f)`, f = 0.011 KAS (ECONOMICS, "Reference terms").

---

## 2. The findings of review IR1

### IR1-1 (high): the owner's write-off opens the sweep

**Defect.** `forgo` (`KpfResWithdrawBilateral.sil` 153-186) writes the count of what claims owe the reserve nothing on
the owner's signature, called or not, and the sweep's gate is that count (`KpfResCallPayBilateral.sil` 176-181); the
owner of a called reserve owed by another called reserve opens the sweep, its claimants are swept at what they were
paid, the call ends (194-199), and what the debtor pays in later is the owner's to withdraw (review IR1-1: C paid
16.6 KAS of 50 where the honest order pays 27.4; W takes the 10.8 KAS).

**Correction (script, `KpfResWithdrawBilateral`).**
- Delete the entry `forgo` (153-186) and its header line (19-20).
- In `withdraw`, delete `require(int(byte[8](mv.slice(85, 93))) <= 0);` (99) and the comment's last sentence (95-97).
  The withdrawal keeps: owes nothing (76..84 nothing, 98), not called (130..138 nothing, 100), and the keep (102-131).
- Nothing else reads or writes 84..93 but the three payers (count up and down) and the pay (the sweep's gate). After
  this, **no signature moves the count**: "nothing is owed to the reserve" means every claim to it was paid, swept or
  ended by age (IR1-5).
- Model: `either::withdrawn` drops its `rs.cooldown > 0` refusal (`either.rs` 652-654); `either::forgone` (840-845) goes;
  `owed_to`'s comment says the sweep alone reads it. Builders: `either_build::forgo_behind` goes (its `_as` forgery kept
  in the audit test, to show the old dispatch refused). Tool: `either_cmds.rs` 138 (`reserve withdraw --forgo`) answers
  one line, "REFUSED: what claims owe a reserve of this form no longer holds its withdrawal; nothing is written off";
  `forgo` (1379) goes. `docs/PRINCIPLES.md`'s gap line "keeps its owner from withdrawing until it is paid or written
  off" is for the founder's page to change (question 1).

**Cost.** About -400 bytes (e: the block and `forgo` added 401 bytes, 1,454 to 1,855, "A reserve that cannot pay in
full", sizes; `back` came after, so the script goes from 2,326 to about 1,925). No transaction added; a withdrawal is the
same transaction. Compiled bytes change: the library of this form is rebuilt (section 5).

**Why it fits.** It removes a signature by which one participant decided what other participants are paid; what is
left is a rule anyone applies, and no party settles for others (principle 1). The owner keeps every coin it had a right
to: a gain owed to its reserve was never counted by the withdrawal (T39), so it may now withdraw while owed without
writing anything off, and what comes in later is its own as before where the reserve is not called.

**Numbers.** IR1-1's book: the sweep of C's claim is refused while Y is owed 50 KAS by X; X's share of 10.8 KAS comes
into Y; C is paid 27.4 KAS of 50 whatever W signs (the review's model, the honest order); W's take falls from 10.8 KAS
to the rounding, at most about two of the share's units and a sompi a claim (`KpfResCallPayBilateral.sil`'s header).
The variant "forgo signed before the call" (review IR1-1, last paragraph) is closed too: there is no write-off to sign.

**Alternatives.** (a) The review's: `forgo` refuses a called reserve and records the write-off apart (ledger 18..27), the
withdrawal reads the count less it, the sweep the count alone. It closes the finding but adds a number to keep right
(a write-off recorded once stays while new claims to the reserve come later, so it would also have to fall as shares
come in: the three payers touched), about +60 to +100 bytes in two scripts, and keeps a signature whose only purpose was
to lift a block that protects nobody. (b) `forgo` refuses a called reserve only: leaves the variant signed before the call.

**Leaves open.** A reserve owed by a debtor whose rows never empty keeps its own claims unswept (that is the share
waiting for coins that may come); IR1-5's age ends the reserve-to-reserve case. Nothing an owner does now speeds it.

**Tests.**
- `auditIR1_call::ir1_1_no_signature_opens_the_sweep` (IR1-1's book turned): the old `forgo` dispatch, built by the kept
  forgery, is refused at the engine; the unsigned sweep of C's claim is refused while Y's count is 50 KAS
  (`KpfResCallPayBilateral.sil` 178); after X's share into Y, C is paid 27.4 KAS in all, in both orders of the payments;
  W's withdrawal after the call takes at most the rounding.
- `either_engine::the_owner_withdraws_while_owed`: a reserve not called, owed 29.2 KAS by another reserve's claim,
  withdraws its free coins above the keep by its signature alone; the count is unchanged; the share that comes in later
  brings it to nothing.
- `either_model::the_count_moves_by_payers_alone`: over random books with every transaction an owner can sign tried at
  every step, the count equals what claims to the reserve still ask less coins that came first, and no claimant of a
  called reserve is paid less than in the order with no owner action.

### IR1-4 (high): a claimant's loop holds none of the called reserve's other positions

**Defect.** A loop learns and follows only objects `is_watched` (`bwatch.rs` 1304-1312, 1940-1945, 2007;
`bwatch_either.rs` 443-450): a claimant is a side of none of the called reserve's other positions, so it neither closes
them (`call_duties`, 762-768, acts on the folder) nor sees a counterparty's own close of one while it can be disputed
(`theirs`, 560-563, acts on the folder); the loop's test runs every delegate from the whole chain's folder
(`either_watch_cli.rs` 439). Review IR1-4: C's own close at 100 a unit while the market is at 13 stands, and B is paid
0.86 KAS of a share of 13.3.

**Correction (tool).**
- `bwatch_either.rs`, `duties`: keep the set the loop already computes (563, `called_named`: the reserves its keys own,
  face or are owed by, that are called) in a thread-local `CALLED` beside `NAMED` (564).
- `bwatch_either.rs`, `watched` (443-450): a position, a statement or a disputed statement is watched where `ours(w,
  &p.x)` **or** `p.sid_a` or `p.sid_b` is in `CALLED`; a note where `w.me.contains(&n.key)` **or** `CALLED.contains(&n.sid)`.
- `bwatch.rs`, `learn` (1304-1312) is unchanged code: with `is_watched` wider it copies those positions, their
  statements and their notes from the registry's folder (`--sync-dir`), and `read_chain` (2007) lists their outputs, so a
  counterparty's own close (which spends only its position) is rebuilt in the round it lands, judged by `theirs` and
  disputed; `call_duties` closes them one a round a reserve, as for a position its keys hold.
- An alarm where a called reserve is in `CALLED` and no `--sync-dir` was given: "the called reserve R: its other
  positions are guarded only by a loop that reads the registry's folder (`--sync-dir`)".
- `either_watch_cli.rs` 439: each delegate begun from its own folder, the registry's folder given as `--sync-dir`.

**Cost.** No bytes. The loop follows one P2SH address more for each position of each called reserve its keys are owed
by or face, read in the one `utxos` request it already makes each round; nothing streamed, nothing new asked of a node
(e). A loop pays the fees of its closes (anyone's close about 4,100 to 4,300 bytes, about 0.01 KAS with the copy's fee,
m: "The call, written again", sizes) and gets back the bond.

**Why it fits.** Each claimant acts for its own share; nobody is given a role or paid for one (principles 1 and 5); the
paper's own departure 3 ("claimants judge the statements on a called reserve's positions") becomes true outside a test.

**Numbers.** IR1-2's book, C's own close at 100 a unit: with the loop, B disputes it (B's share stays 13.3 KAS if the
position then ends at 13); without, B is paid 0.86 (c: 30 x 26.6 / 930; the review's 85,806,451 sompi). The lie's
transfer from B is 12.4 KAS (c). Whether the dispute also costs C its bond rests on E1 (q).

**Alternatives.** The Indexer telling claimants (a service every loop trusts: not taken); a claimant's loop that reads
the whole registry (correct but heavier, and what the test did by accident).

**Leaves open.** A called reserve whose claimants run no loop, or one without the registry's folder: nobody guards it
(section 6). A price lie is stopped by the dispute, and costs its stater only where answered (E1).

**Tests.**
- `bwatch_either::tests::watched_reaches_a_called_reserves_positions`: `watched` is true of a position, its statement and
  its note naming a reserve in `CALLED`, false of the same once the call ended.
- `either_watch_cli::a_claimants_loop_from_its_own_folder_disputes_a_close`: B's loop begun from its own folder with
  `--sync-dir`; C states its own close at 100 while the reading is 13; B's loop learns C's position, disputes the price
  point before `t0 + maxDelay + disputePeriod`, and never applies the close.
- `either_watch_cli::a_claimants_loop_closes_and_applies`: C idle; B's loop states anyone's close of C's position at a
  reading of `t0`, applies it after the period, applies the note into R (IR1-6), pays B's share: 13.3 KAS.
- `either_watch_cli::the_loop_on_a_call_from_the_chain` turned: every delegate from its own folder.

### IR1-6 (low): a note into a called reserve waits on its owner's loop

**Defect.** The winner's note of legs into a called reserve (no key, the called reserve's id) is applied by a loop only
where `w.me.contains(&n.key) || mine_reserve(&n.sid)` (`bwatch_either.rs` 681): its owner alone; while the owner is
away the leg stays in its row and no claim of it is paid.

**Correction (tool).** `bwatch_either.rs` 681: `... || CALLED.contains(&n.sid)` (IR1-4's set; its notes learnt by
IR1-4's `watched`).

**Cost; numbers.** No bytes. A note with no key pays its applier the note's least: +0.19 KAS a note (c: 0.2 KAS less
about 0.0095 KAS of fee, m: 7,459 g, `either_engine::sizes_and_masses`).

**Why it fits.** Anyone may apply a note (as built); the claimant does so in its own interest.

**Alternatives.** None simpler. **Leaves open.** Nothing beyond IR1-4's.

**Tests.** `either_watch_cli::a_claimants_loop_closes_and_applies` (above) asserts the note of legs into R is applied by
B's loop and R's row is empty after it.

### IR1-2 (medium): anyone's close disputed for free

**Defect.** A point of anyone's close nobody answers lapses with both bonds back (`KpfStmtDisputePoint.sil` 187-221) and
writes the side behind's time 2,601 DAA on (`KpfBiStateBehind.sil` 167, 174, 247-249); the loop answers no point of a
close its funder stated (`bwatch_either.rs` 672: `ours_stated` reads `w.me` only, and the stater of anyone's close is
the funder, `either_cmds.rs` 657), no row of its own statement (664-668: an alarm only; `either_cmds.rs` 713-714: "not
built") and no price. A counterparty holds its position open and closes when it likes: B's share falls from 13.3 KAS to
6.14 (review IR1-2).

**Correction (tool), in three parts.**
- (a) `bwatch_either.rs` 672 and the alarm at 665: `let ours_stated = w.me.contains(&st.stater_key) || st.stater_key ==
  w.funder;` A disputed end (point 0) of the funder's close that `end_right` finds right is answered RIGHT within the
  period by `either_build::answer_close_behind`, as for the watched keys' own.
- (b) A disputed row (an odd point) of a statement `ours_stated`, the row right, is answered RIGHT by
  `thin_build::answer_row_at` (a leg with no fee) or `either_build::answer_row_fee_behind` (with a fee), in place of the
  alarm at 664-668; `either_cmds::answer` (713) builds the same for `--at N`.
- (c) A disputed price (an even point above 0) of a statement `ours_stated` is answered RIGHT with the committee's price
  note: E1's price writer.

**Cost.** No bytes. An answer is about 3,600 bytes (m: LIVE-34), about 0.01 KAS (e). The answerer is paid a quarter of
the disputer's bond where a quarter is 0.1 KAS or more (`KpfBiAnswerCloseBehind.sil` 98-151).

**Why it fits.** The stater defends its own statement; the committee answers only where a statement is disputed
(GOAL.md, amended row 3); nobody is paid for a role.

**Numbers.** With (a) and (b): a dispute of the end or a row of a right close costs the disputer its bond, 1 KAS in the
review's book (a quarter to the stater, a quarter to the answerer, half to the pool), and the close stands: B is paid
13.3 KAS (c: 30 x 26.6 / 60). With E2 the bond of that close is 6 KAS (c: twice 30 KAS at 1,000 bp), so each hold costs
the disputer 6. With (c) and members signing, a dispute of the price costs the same. **Without members' signatures (q =
0), a price dispute still lapses free**, and B may be paid 6.14 KAS (c: 30 x 26.6 / 130).

**Alternatives.**
- A lapse of a close costs the disputer half its bond (the review's second line): at q = 0 it fines the honest disputer
  of a false close as much as the dishonest disputer of a true one, and makes a false anyone's close (ECONOMICS N12)
  cheap to keep: rejected.
- Anyone's close writes no time of the side (each statement its own bond): the hold is then renewed and broken at the
  same fee each round; it does not remove the counterparty's choice of its own closing time: rejected as no gain.
- No script prices a called reserve's positions at one time inside the principles (that was the call stated with
  prices for a whole reserve, retired for T41-2, T42-1, T42-3): none.

**Leaves open.** At q = 0 the other side of a called reserve's position chooses when its claim is fixed (section 6).

**Tests.**
- `auditIR1_call::ir1_2_a_disputed_close_by_anyone_is_answered` (the review's book turned): C disputes point 0 of F's
  close at 13; the answer RIGHT is taken in the period; C's bond is split a quarter, a quarter, a half; the close is
  applied; B is paid 13.3 KAS.
- `either_watch_cli::the_funders_close_is_answered`: a delegate loop with `--watch-for` B; C disputes point 0, then
  (another run) a row; both answered RIGHT by the loop before the period ends.
- `either_cli::a_row_answered_at_the_command_line`: `statement answer --at 1` of this form.
- `auditIR1_call::ir1_2_a_price_unanswered_lapses_free`: with no price note, the lapse returns both bonds (it fixes the
  limit told in section 6, so that a change of it is seen).

### IR1-3 (medium): a late close by anyone freezes a position

**Defect.** `KpfBiStateBehind` reads no landing (133-137, 174); a statement that lands late is disputed and applied by
nobody (`KpfStmtDisputePoint.sil` 131-135; `KpfStmtApply.sil` 100-104) and ended only by `KpfStmtVoid`, which neither
the loop nor the command line of this form sends (`either_cmds.rs` 134; `bwatch_either.rs` 617-633): while it stands
the called reserve's row keeps the leg and no claim is paid (`KpfResCallPayBilateral.sil` 115).

**Correction (tool).**
- `either_cmds.rs` 134: `statement void` of this form built by `thin_build::stated_void_shown` with the position's 282
  bytes shown and the funder as ender (the script and the builder serve it: the review's test sends it).
- `bwatch_either.rs` `duties`, the `Statement` branch: a statement on a position the folder holds (IR1-4's set included)
  that landed beyond its max delay is voided, never applied; sent again each round and told after `VOID_ROUNDS` as the
  form of both margins does (`bwatch.rs` 1110-1139).
- The loop states its own closes at the node's fee estimate, not the floor (LIVE-35: 802 DAA late at the floor fee on
  a busy node), so that an honest close of its own does not land late.

**Why no script correction.** A script cannot bound its own landing from above (`KpfStmtDisputePoint.sil` 238-241); the
void is the mechanism the library already has.

**Cost.** No bytes. A void is 1,953 to 2,631 bytes (m: T35-1, LIVE-36), about 0.005 to 0.007 KAS.

**Why it fits.** Anyone may end a late statement; the ender is paid half the stake for the act (an Executor's pay for an
act, as built), not for a role.

**Numbers.** A late statement on a position of 249 bytes loses its whole bond, half to the ender and half burned (the
refund of `KpfStmtVoid` reads 216 bytes shown only, ECONOMICS N10): G's freeze costs G 1 KAS; the ender nets about
+0.49 KAS (c: 0.5 less 0.007); the freeze lasts a loop's round (17 to 35 s polling, 4.9 s listening, m: LIVE-27,
LIVE-36) where it lasted for good.

**Alternatives.** The refund of `KpfStmtVoid` widened to 282 bytes shown (so that an honest late close loses a quarter,
not all): a change of a script of the default library, shared by every form; left for N10, not needed by IR1-3.

**Leaves open.** An honest close that lands late still loses its whole bond (N10; section 6).

**Tests.**
- `either_cli::a_late_statement_voided`: the command voids a statement landed 300 DAA late; the ender is paid half the
  bond, the burn script half; the position is written again as it was.
- `either_watch_cli::the_loop_voids_a_late_close_by_anyone`: a claimant's loop from its own folder voids G's late close
  in the round it is read, then states its own close of that position in time; G has lost 1 KAS, the voider gained 0.5.

### IR1-5 (low): two called reserves that owe each other stay called

**Defect.** A part below a note's least is paid by no path where the paying reserve is owed: unsigned, the sweep asks
that nothing be owed to the payer (`KpfResCallPayBilateral.sil` 176-181); signed, a claim to a reserve is not ended by a
key (172-175). Two called reserves that owe each other stay called for good; only `forgo` (IR1-1's door, deleted above)
ended it.

**Correction (script, `KpfResCallPayBilateral.pay`, the unsigned branch at 177-180).**

```
int constant STALE = 25920000;          // thirty days of DAA
...
if (whole == 0 && p < NOTE_MIN) {
    // Where the reserve is still owed, a claim to a reserve whose part is below
    // a note's least ends once the reserve and the claim stood thirty days
    // unchanged: nothing came in, and nothing it waits for moved.
    if (iAt(mv, 85) > 0) {
        require(byte[](payee) != z32);
        require(int(ageb) >= STALE);
    }
    ends = 1;
}
```

`ageb` binds the reserve and the claim (section 1). A claim to a key is left as built: its key ends it (T41-6).
Model: `either::share_of_claim` takes the age (`share_paid(rs, c, value, age)`); the loop's `call_duties` computes it as
the DAA now less the later landing of the reserve's and the claim's files, sweeps where it is thirty days, and its alarm
(778) says when.

**Cost.** About +20 bytes (e: a constant, a comparison, two requires). One transaction a claim, as a sweep is.

**Why it fits.** A rule that anyone applies, signing nothing; no party decides who is paid.

**Numbers.** The review's state: R1 holds 0.1 KAS, owes R2 a claim of 50 paid 10, and is owed 40 by R2. After thirty
days the sweep pays 0.1 KAS into R2 by a note of coins asking 40 (the part and the 39.9 written off), so R2's count falls
from 40 to nothing; R1's claim on R2 is then paid or swept by the gate as built; both calls end. Coins moved: 0.1 KAS and the
claims' own 0.2 KAS each (c).

**Alternatives.**
- The payee reserve's owner ends a claim to its reserve by its signature (the review's): it writes off its own
  claimants' share of later payments to the payer's owner, possibly itself (RE-5, 5.4): IR1-1's door again; rejected.
- Net the two claims in one transaction (both reserves and both claims spent): four objects, a new script, and a share
  that depends on when the netting is sent; rejected.
- Leave it and tell users: acceptable (dust), but every loop would retry these claims every round for good.

**Leaves open.** Where the payer is owed by a third reserve whose rows stay full thirty days (IR1-2 or IR1-3 holds, or
T42-2's unpriced market) a claim to a reserve below a least is swept, and its share of what comes in later goes to the
payer's other claims and, after them, to the payer's owner. Bounded by that one claim's share of the late payment.

**Tests.**
- `auditIR1_call::ir1_5_two_called_reserves_end` (the review's book turned): the sweep of R2's claim is refused at
  thirty days less one DAA and taken at thirty days; R1's claim on R2 is then swept by the gate as built; both reserves
  are written not called.
- `either_engine::a_claim_to_a_key_is_not_swept_by_age`: refused while the reserve is owed, whatever the age.
- `either_model::the_sweep_by_age`: random pairs and triples of called reserves owing each other end within one sweep a
  claim after thirty days; no claim to a key is ended by age.

### IR1-7 (low): the words

Tool texts and papers only, no bytes, with the corrections above: `either_cmds.rs` 336 ("nobody calls it": a note it
cannot pay calls it); `either_cmds.rs` 449 and PRINCIPLES' gap line on a fee beyond thirty days (a note asking more
than the reserve holds free calls it; it is not "paid as far as that reserve holds"); the paper's "Unsafe as built" (a
lapse of a close gives both bonds back and writes the side's time 2,601 DAA on); "claimants' loops judge the closes" true
once IR1-4 is built, said "on a loop with the registry's folder"; `docs/spec/scripts/KpfResWithdrawBilateral.md` without
`forgo`; `back` as "a way to uncall a reserve made whole before any share", not "the owner's way to keep its positions".

---

## 3. The economics as built: five items (each pending engine check)

### E1. A price lie costs fees alone when it is caught but not answered

**Defect.** A point of kinds 2 to 4 nobody answers lapses with both bonds back (`KpfStmtDisputePoint.sil` 209-220); the
loop answers no price (`bwatch_either.rs` 664-668: an alarm); no member signs on testnet-10 (LIVE-36). Break-even 0.9989
(F183, 10 KAS) and 0.99989 (F249, a reserve of 100 KAS), retried 332 times a day a position (ECONOMICS 0.1).

**Correction (tool, and the committee's operation).**
- **The loop's price writer** (`bwatch_either.rs`, the `Pointed` branch, an even point above 0): where the loop disputed
  that price (its judgment kept in `state.wrong`) it answers WRONG; where the statement is `ours_stated` (IR1-2 a) it
  answers RIGHT. Both by: the members' signed prices of the leg's market at `t0` from a folder `--signed-prices DIR`
  (what `price sign` writes and `price write --signed-price1` reads, `ncmds.rs` 141-197), the note written once a market
  and a `t0` (`thin_build::price_write`, reused by every answer of that time), then `either_build::answer_price_behind`
  with `ncmds::cited_of`. Told where no quorum's signatures are found two rounds before the period ends.
- `either_cmds::answer` (713): a price with `--price-note` (the form of both margins has it, `bilateral_cmds.rs` 1641).
- The committee: members sign every grid time on testnet-10 (or on a request answered within 20 s; LIVE-26 measured
  4.7 s for the signatures and about 40 s from dispute to answer against a period of 60 s).

**Cost.** No bytes. A price note about 6,131 bytes (m: LIVE-26), about 0.015 KAS and the note's coins, returned by
`price reclaim`; an answer with its citation about 8,900 bytes, about 0.022 KAS; about 0.04 KAS an answered price (e).
The answerer of a wrong price is paid half the liar's bond (0.5 KAS of 1; with E2 a tenth of the ask).

**Why it fits.** The committee is one of the three parties and signs where a statement is disputed (GOAL.md, row 3);
the answerer is anyone, paid for the act.

**Numbers.** With q = 1: p* 0.833 (F183, G 10, S 2); 0.990 (F249, G 100, S 1); with E2, 0.833 for F249 too (c).

**Pending engine check.** If the engine shows a lapse already costs the stater, the writer still makes the answerer's
pay half the bond and is kept; if it shows the loop already answers prices, only the committee's signing is left.

**Alternatives.**
- An unanswered price point costs the stater (as kinds 5 and up): at q = 0 nobody can show the price, so every true
  close becomes a dispute that pays its disputer half the stater's bond; rejected.
- Every close cites the committee when it is stated: no price dispute at all, but about 4,800 bytes more a close and a
  price note a close, against GOAL.md's row 3 (the committee signs where disputed); not taken.

**Leaves open; no correction exists inside the principles** where the members do not sign: a price is then checked by
nobody, and a lie loses only fees (section 6).

**Tests.** `either_watch_cli::the_loop_answers_a_price_it_disputed` (a committee fixture signs `t0`; the loop disputes a
lie at its price and answers WRONG within the period; the liar's bond is lost, half to the loop's funder);
`either_watch_cli::the_loop_answers_its_own_price` (RIGHT; the disputer's bond split);
`either_watch_cli::a_price_with_no_signature_is_told` (no quorum: one alarm, then the lapse).

### E2. A lie that asks a reserve stakes a bond sized by the position

**Defect.** The bond of a statement on a position of 249 bytes is twice the greater of the lesser margin and the counter
margin asked of the stater (`KpfBiStateBehind.sil` 232-241), whatever the note asks of the other side's reserve: 1 KAS
stakes a reserve of 100 KAS (p* 0.990 at q = 1), and 0.2 KAS on a leg of 0.001 unit asks 1,000 KAS at the testnet's
price limit (p* 0.9998) (ECONOMICS 0.2, row 8).

**Correction (script, `KpfBiStateBehind` and `KpfBiStateLegsBehind`, at the bond).**

```
int keep = iAt(mv, BKEEP_AT - 9 * (who2 - 1));
if (keep > lesser) { lesser = keep; }
// What the note asks of a reserve that is not the stater's own: a lie that
// asks a reserve stakes as much as it asks, at the bond rate.
if (mv.slice(33 * ns - 32, 33 * ns) != byte[](stater)) {
    if (asked > lesser) { lesser = asked; }
}
lesser = lesser + lesser;
```

The bond is twice the greatest of the lesser margin, the counter margin asked of the stater, and what the note asks of
a reserve not the stater's, at the bond rate (at the default 1,000 bp: a fifth of the ask). A note of the stater's own
reserve (a loser closing) is not scaled. Anyone's close (the stater is no side's key) is scaled. `KpfStmtDisputePoint`
is unchanged: a dispute posts the bond the change names. Model: `Either::ended_by` (`either.rs` 1175) states the bond by
the same rule; `state_refusal` the same; the tool's texts say the bond before it is posted.

**Cost.** About +25 bytes each (e). No transaction added. An honest winner posts twice the bond rate of its gain for
one dispute period and the max delay (about 70 s), returned at its application: a fifth at the default rate (a gain of
50 KAS: 10 KAS for 70 s). A watch disputing a lie that asks A posts A/5 for up to 60 s (the loop's `--bond-max` alarms
above its limit). The holding of a called reserve's position by a free dispute costs more (IR1-2: 6 KAS a hold in the
review's book).

**Why it fits.** The rate is a term the reserve's owner chose when it opened the reserve; the rule is the same for every
side and every cell; no fund, no role. Anyone may dispute, and the pay for catching a lie (half its bond) grows with the
lie, which draws disputers with capital to exactly the lies that need them.

**Numbers (c).** q = 1: a lie asking 100 KAS of a reserve of 100: S 20, p* 0.833 (was 0.990). A leg of 0.001 unit
asking 1,000 KAS of a reserve of 100: S 200, p* 0.333 (was 0.9998). At once the bond rate (a tenth of the ask): 0.909;
at a twentieth: 0.952. At q = 0 nothing changes (0.99989): **E2 does its work only with E1.**

**Pending engine check.** If the engine shows the bond already grows with the ask, E2 is moot; the rule is stated so that
the model and the script agree either way.

**Alternatives.**
- The disputer posts the base while the stater posts by the ask: `KpfStmtDisputePoint` and every answer that splits
  two equal bonds would change, scripts of the default library among them; rejected for its cost.
- A dispute period that grows with the ask (written into the change hash, which every later script reads): raises the
  chance a lie is caught, not what it stakes; kept as an option if the capital of the bond is refused (question 3).
- A market's price limit set at a multiple of its index when it is listed (a market-file number, no script): it cuts
  the dust leg's ask (0.001 unit at a limit of 100 KAS asks at most 0.1 KAS) and the keep of a short leg (every short
  unit kept at the limit), but not the ratio of a normal position's ask to its bond. Recommended beside E2, not in place
  of it.

**Leaves open.** A lie by the side behind that asks its own reserve less (the other side's gain withheld) stakes the
base: P249-1 at a 10 % move, gain 20 KAS (the other side's margin and its gain) against 1 KAS, p* 0.952 at q = 1 (c).
Its victim is the other side of that one position, which watches it.

**Tests.** `either_engine::the_bond_follows_what_the_note_asks` (a close asking the other side's reserve 100 KAS stakes
20 KAS at 1,000 bp; one asking its own reserve stakes the base; a dispute posts the same; a statement with the base bond
where the ask is above it is refused at the script); `auditIR1_call::e2_a_dust_leg_stakes_a_fifth_of_its_ask` (0.001
unit asking 1,000 KAS: 200 KAS); `either_model::the_bond_of_an_end` (random positions: the model's bond is the script's).

### E3. The owner drains its reserve through a colluder, with no lie

**Defect.** The take's gate counts a leg at its own price (`KpfResTakeLeg.sil` 202-218) and an order's price is its
owner's alone; the colluder takes an order far from the market and closes at the true price; its note is paid while
within the free coins (`KpfResApplyLeftBilateral.sil` 231): all the reserve holds free (ECONOMICS N9).

**No correction inside the principles at a cost found.** What was tried:
- (a) **A band on entries a reserve takes.** The match includes a citation of the committee's price of the leg's market
  at a grid time no earlier than the order's landing (`OpTxInputDaaScore(jo)`), and the three takes require the entry
  within the maintenance of it. About +250 bytes a take (e: a citation read as `KpfBiAnswerPriceBehind.sil` 209-240
  reads one, and a `CITE_SPK` of 37 bytes), about +4,400 bytes a match (e: 8,900 against 4,500, LIVE-26), and a price
  note for each grid time a match uses. It does not close the drain: an entry 5 % off the index with the gate at 8.63 %
  takes 57.9 % of what is free each round (c: 5 / 8.63), and rounds repeat (three rounds: 92.6 %, c). Joined with the
  call at the requirement (E4 (ii)), it bounds the drain to what the reserve holds above the requirement of the other
  legs at their entries, at E4 (ii)'s cost to set-off books. And a resting order placed when the price was far off is
  matched at its old price against a citation of that time: a script cannot bound its own landing.
- (b) Call at the requirement alone: the colluder's ask, unbanded, makes the largest claim of the share; no gain.

**Correction.** The line told before every signature that faces a reserve (section 6), in `either_cmds.rs` `place`
(an order matching an order of tag 32 naming a reserve) and `show` of a reserve; and, once E4's rows keep their entries,
the loop of a participant whose position has its other side behind a reserve reads that reserve after each take and
tells where a row's average entry is off its market's reading by more than the maintenance (a warning and the side's
own close at will; a race, not a guarantee).

**Numbers.** As built: 100 KAS of 100 free (ECONOMICS N9). Told, unchanged.

**Pending engine check.** If the engine shows the drain blocked, the line is dropped.

**Tests.** `either_cli::a_side_facing_a_reserve_is_told` (the texts at `buy`, `sell` and `show`); with (a), if chosen,
`either_engine::an_entry_off_the_band_is_refused`.

### E4. First come until a note finds a reserve short; the gate reads one row

**Defect.** A reserve pays every note whole until one asks more than it holds free (`KpfResApplyLeftBilateral.sil` 231):
at its gate, after a 15 % move, six of ten are paid whole and four 7.2 %, where one share pays 62.9 % (c, ECONOMICS N2);
and the take's gate reads the leg's row alone (`KpfResTakeLeg.sil` 202-218; T42-4: 2.98 times the requirement over three
markets, m).

**Correction, in two parts.**
- **(4a) The gate over every row** (the paper's own next step for T42-4). A futures row's last number (96..105, nothing
  in this form today) holds what its legs were entered at, gross: the three takes (`KpfResTakeLeg`, `KpfResTakeLegFee`,
  `KpfResTakeHandOver`) add `wof(n, x, sc)`; the three payers take each leaving leg's `wof(size, entry, scale)` off
  (nothing where the row's gross is nothing). The gate asks `held - owed >= sum over rows of up(|net| x E / gross, gn) +
  up(E, gg)` (E the row's entries, the leg's row with the leg at its price as today), or that no row's requirement
  grows. About +250 bytes a take, a loop of four rows (e; `KpfResTakeLeg`'s stack of 147 of 244 the first to measure);
  about +30 bytes a leg's path in a payer, so +30 in `KpfResApplyLeftBilateral` and about +180 in the two that unroll six
  legs (e; `KpfResApplyLeftFeeBilateral`'s stack 128).
- **(4b) The call by the note's own move on its row** (the founder's choice, question 5). The payer of one leg
  (`KpfResApplyLeftBilateral`): a note that asks `asked` for `n` units moved `asked / n` a unit; the row's units still on
  the leaving leg's side, `u`, would ask as much a unit; where `held - owed - asked < u x asked / n` (scaled as the
  share's arithmetic, `KpfResCallPayBilateral.sil` 144-153) it pays nothing and calls the reserve. About +60 bytes (e). A
  note of several legs is called as built (said). The price it uses is that of an end that stood its dispute period
  under its two sides' watch, applied to its own market's row only: no price is said for a whole reserve.

**Why it fits.** The gate and the call read the reserve's own numbers; no fund, no pool; one rule for every reserve.

**Numbers (c).** Ten one-sided legs of 100 KAS, the reserve at its gate (86.3 KAS), 0.8 KAS in a note:

| Move | As built | (ii) call at the requirement over every row | (iii) the note's own move (4b) |
|---|---|---|---|
| 5 % | all paid whole | all whole | all whole |
| 9 % (solvent by 4.3 KAS) | all whole | all whole | called at the first note; every claim paid whole (W >= owed) |
| 9.5 % | nine whole, the last 92.6 % | called at the first: each 99.3 % | the same |
| 10 % | nine whole, the last 43.0 % | called at the first: each 94.3 % | the same |
| 15 % | six whole, four 7.2 % | called at the first: each 62.9 % | the same |

A set-off reserve (long 10 and short 10 at 10 KAS against two sides in positions) holding its first leg's gate (8.63
KAS), the winner's note first: as built called above a move of 9.43 %; (ii) above 0.8 %, and holding the set-off gate
(6.26 KAS) at any move; (iii) above 9.43 %, as built (the row left is on the other side). (iii) is conservative by the
note's least (0.8 KAS) a note still to come: at 9 % it calls a reserve that can pay, whose claims are then paid whole and
whose owner loses its book (or brings it back by `back` before any share).

**Pending engine check.** The first-come numbers are the model's (c); the one-row gate is measured (T42-4). If the
engine finds the gate already over every row, (4a) is moot and (4b) stands.

**Alternatives.** (ii), call at the requirement over every row: exact for a one-sided book, a call of almost every
set-off book whose winner closes first: rejected in favour of (iii). Calling at a part of the requirement: arbitrary.

**Leaves open.** First come stays for notes of several legs, and for every reserve until (4b); the 0.8 KAS a position is
not counted (iii); a reserve hedged across markets is judged a row at a time (no gain counted, T39).

**Tests.** `either_engine::the_gate_reads_every_row` (T42-4's three markets: the entry that leaves the rows' requirement
above the free coins refused); `either_engine::a_rows_entry_leaves_with_its_leg` (the row's entries back to nothing
with its gross, over takes and notes in any order); `either_model::one_share_from_the_first_short_note` (the table
above, and set-off books: no call below 9.43 %); the stacks of the six scripts printed by `sizes_and_masses`.

### E5. The 50 bp tolerance is a free option to whoever closes first

**Defect.** A close may state a price up to g = 50 bp from the committee's in its own favour (`thin.rs` 1529-1532;
`cmarket.rs` 135; `KpfBiAnswerPriceBehind.sil` 247-258): up to 0.5 % of the notional at each close; a side at the counter
margin asked is liquidatable after an index move of 0.024 % (ECONOMICS row 3).

**Correction (script, the price answers: `KpfBiAnswerPriceBehind`, `KpfBiAnswerPriceLegsBehind`,
`KpfBiAnswerPriceHoldingFeeBehind`; and, for one rule in every form, `KpfBiAnswerPrice` and
`KpfBiAnswerPriceHoldingFee` of both margins in the position).** A stated price is right within g of the committee's
against the stater, and within the citation's spread in its favour:

```
// Whose favour. The stater states for the side said, or for the other side
// where it liquidates. A higher price favours it where that side is long in
// the leg (side A is long where the leg's direction is 1).
int sv = int(byte[8](said.slice(0, 8)));
if (kind == 3) { sv = 3 - sv; }
int lo = c * (BPS - g) / BPS;
if ((sv == 1) == (int(byte[8](lg.slice(94, 102))) == 1)) {
    hi = (c * (BPS + spread) + BPS - 1) / BPS;
    if (hi > pm) { hi = pm; }
} else {
    lo = c * (BPS - spread) / BPS;
}
if (a < lo) { ok = 0; }
if (a > hi) { ok = 0; }
```

Model: `Either::wrong_point_at` and the loop's `judged` by the same bounds; the tool states a close at its reading
shaded by the spread against itself.

**Cost.** About +45 bytes each (e), five scripts. An honest closer gives up its feed's distance from the committee's
(the 3 December table: 7 to 15.5 bp a losing close).

**Why it fits.** One rule for every side and every form; no rate, no pool; the committee's price stays the anchor.

**Numbers (c).** The first closer's take falls from g (0.5 KAS on 100 KAS) to the spread, at most g / 4 (0.125 KAS); the
liquidation of a long of 10 at 10 with 5 KAS, its line at a stated 9.9476, needs an index move of 0.399 % at a spread of
12.5 bp, 0.474 % at 5 bp (was 0.024 %).

**Pending engine check.** If the engine shows the band smaller than read, the one-sided rule still removes the closer's
edge; if larger, it removes more.

**Alternatives.** A lower g in a market's file (no script; 20 bp cuts the take by 60 % and needs a committee spread of
5 bp or less): kept as a market's choice beside the rule. Leaving g and telling users: the take stays.

**Leaves open.** The liquidation line itself (the maintenance less g) is not changed here.

**Tests.** `either_engine::a_price_in_the_staters_favour_beyond_the_spread_is_wrong`,
`either_engine::a_price_against_the_stater_within_g_is_right` (each form, a liquidation and a close, a long and a short
leg); `bwatch_either::tests::judged_one_sided`.

---

## 4. The order of work

1. **Rebuild B, for IR1-1** (`KpfResWithdrawBilateral`, about -400 bytes: high, a deletion), carrying **IR1-5**
   (`KpfResCallPayBilateral`, about +20) and **E2** (`KpfBiStateBehind`, `KpfBiStateLegsBehind`, about +25 each). E2
   rides here because it is small and its two scripts would otherwise need a rebuild of their own; it takes effect with
   E1. **E5** (three price answers of this form and two of both margins, about +45 each) joins B only if the founder
   decides before B is cut; otherwise it waits for C.
2. **IR1-4 and IR1-6** (tool, beside 1): high; without them the claimants' loops guard nothing.
3. **IR1-2 (a) and (b)** (tool): the funder's statements, ends and rows answered.
4. **IR1-3** (tool): the void of this form.
5. **The limits told** (section 6) and **IR1-7** (tool texts and papers): at once; they hold until the rest is built.
6. **E1** (tool, and the committee's signing on testnet-10): makes E2 and IR1-2 (c) count.
7. **Rebuild C**: **E4 (4a)** (three takes about +250 each, three payers +30 to +180) and **(4b)**
   (`KpfResApplyLeftBilateral` about +60), after the stacks are measured; **E3 (a)** only if the founder chooses the band.

What can wait: E5 (a market's g can be lowered at once in its file), E4, E3 (a). What cannot: IR1-1, IR1-4, the limits
told. Rebuilds B and C can be one if C is ready when B is (each redoes the same pins), but IR1-1 should not wait for E4's
measurements.

## 5. Compiled bytes and tool-only

| Change | Compiled bytes | What a rebuild redoes |
|---|---|---|
| IR1-1, IR1-5, E2 (rebuild B): `KpfResWithdrawBilateral`, `KpfResCallPayBilateral`, `KpfBiStateBehind`, `KpfBiStateLegsBehind` | yes | `contracts/artifacts/either/` (the four JSON, `manifest.json`, `SHA256SUMS`); the library of a bilateral registry's genesis (a new library id: 123 names and 126 outputs as before, 12 KAS a copy, so the genesis's storage mass stays about 419,961 (e: it counts outputs and their values, not the scripts' bytes; the copy's value rule counts outputs, `bilateral_build.rs` 86-92)); every pin of a script's bytes or stack (`either_engine::sizes_and_masses`), the genesis pins (`auditT39_either::library_genesis_masses`), the steps' and the command line's library fixtures; the pages of `docs/spec/scripts/` of the four |
| E5 (rebuild B, if chosen) | yes | the three of `artifacts/either/` and the two of `artifacts/bilateral/` (its manifest and `SHA256SUMS` too) |
| E4, E3 (a) (rebuild C): the three takes and the three payers | yes | as rebuild B for six scripts; and the four scripts that hold a take's address (`TAKE_SPK`: `KpfOrderMatchBehind`, `KpfOrderMatchBehindFee`, `KpfOfferTakeBehind`, `KpfBiHandOverBehind`): their artifacts are unchanged, their scripts in the library (the address filled at the genesis) change |
| IR1-2, IR1-3, IR1-4, IR1-6, E1, E3's texts, IR1-7 | no | tool and papers only |

The default library (`contracts/artifacts/manifest.json`: `KpfStmtDisputePoint`, `KpfStmtVoid`, `KpfStmtApply`,
`KpfPriceCite`, `KpfObject`) is touched by no correction here. No library of this form was sent to a node, so a rebuild
moves no position on chain.

## 6. Limits to tell users before they sign (where no correction exists inside the principles, or until one is built)

- **Prices are checked only where the committee signs.** Until members sign every grid time: a price your other side
  states loses its bond only where it is disputed and answered; disputed and not answered it lapses, both bonds back,
  and the other side may try again every 2,601 DAA (E1). No rule of the principles closes this without the committee.
- **A gain on a position whose other side is behind a reserve is as safe as that reserve's owner and the order of
  arrival.** The owner can pay all the reserve holds free to anyone by an entry far from the market and a true close
  (E3); until (4b), notes are paid whole first come until one finds it short (E4). Show the reserve's free coins and
  its requirement over every row before the side signs.
- **A claim on a called reserve is guarded only by loops that run with the registry's folder** (IR1-4): run one.
- **Where the committee does not sign, the other side of a called reserve's position chooses when its claim is fixed**
  (IR1-2): a share can fall, in the review's book from 13.3 KAS to 6.14.
- **A statement on a position of 249 bytes that lands beyond its max delay loses its whole bond** (N10), an honest one
  too: state at the node's fee estimate.
- **Two called reserves that owe each other end only thirty days after nothing moves** (IR1-5).

## 7. For the founder to decide

1. **A claim owed to a reserve no longer holds its owner's withdrawal, and `forgo` goes** (IR1-1; PRINCIPLES' gap line
   changes). Recommended: yes; the block held no coin of anyone and its write-off was the door.
2. **Members sign every grid time on testnet-10** (or on request within the period). Recommended: yes, before any run
   of this form on testnet; without it E1, E2 and IR1-2 (c) have no effect.
3. **E2: the bond takes the ask at twice the bond rate** (an honest winner posts a fifth of its gain for about 70 s at
   the default rate). Recommended: yes. Otherwise once the rate (a tenth, p* 0.909), or a longer dispute period for
   large asks (no capital; a later payment).
4. **What a reserve promises the other sides of its positions** (E3): the plain line (recommended now), or the band on
   entries joined with the call at the requirement (+4,400 bytes a match, a price note a grid time used, set-off books
   called early; it promises each leg's requirement at entry, not more).
5. **When a reserve is called** (E4): as built; (ii) at the requirement over every row; (iii) by the note's own move on
   its row. Recommended: (iii), after the gate over every row.
6. **E5: a one-sided price check in every form.** Recommended: yes; a lower g per market where its committee's spread
   allows, beside it.
7. **IR1-5's age: thirty days** (the fee's held days, and well beyond any hold the loop leaves). Recommended: thirty.
8. **A market's price limit at a multiple of its index when listed** (a market file's number; the testnet's 10^6 KAS a
   unit makes a short leg's keep the whole reserve and a dust leg's ask 1,000 KAS). Recommended: yes, ten times.

### Decided (the founder's word, 7 December 2026)

"おすすめで" (the recommendation, each of the eight): (1) `forgo` goes, and a claim owed to a reserve no longer holds
its owner's withdrawal; (2) members sign every grid time on testnet-10; (3) E2, the bond takes the ask at twice the
bond rate; (4) the plain line about what a reserve promises, now; the band on entries is not built; (5) a reserve is
called by the note's own move on its row (iii), after the gate reads every row; (6) E5, a one-sided price check in
every form, with a lower g per market where its committee's spread allows; (7) thirty days before a claim to a
reserve can be swept; (8) a market's price limit at ten times its index when it is listed. With (6) decided before
rebuild B is cut, E5 rides in B (section 4, item 1). The founder's word with it: go on without stopping for questions.

---

## As built (7 December 2026)

**The answer in one line.** Rebuild B is built as sections 2 to 5 say, E5 in it (section 7, Decided): `forgo` is gone
and no signature moves what claims owe a reserve (IR1-1); a claim to a reserve whose part is below a note's least is
swept once the called reserve and the claim are thirty days old (IR1-5); a statement's bond on a position of 249 bytes
takes what its note asks of a reserve not the stater's own, at twice the bond rate (E2); a stated price is checked
one-sided, within g against the side the stater states for and within the citation's spread in its favour, in the
three price answers of the 249 form and the two of both margins (E5). The tool steps (IR1-2, IR1-3, IR1-4, IR1-6, E1)
and rebuild C (E4) are not part of it. No library of either form was sent to a node, so nothing on chain moves.

**What changed, and where.**

- **IR1-1** (`KpfResWithdrawBilateral`): the entry `forgo` and its header lines deleted; `withdraw` no longer reads
  84..93 (its `require(... <= 0)` and the comment's last sentence gone). The entries are `withdraw`, `back` and
  `release`. Model: `either::withdrawn` drops its refusal of a count above nothing; `either::forgone` is gone;
  `owed_to` says the sweep alone reads it. Builders: `either_build::forgo_behind` is gone. Tool: `reserve withdraw
  --forgo` and `reserve forgo` of this form answer one line, "REFUSED: what claims owe a reserve of this form no longer
  holds its withdrawal; nothing is written off (`reserve withdraw` takes the free coins as they are)"; the help lists
  them among what is refused; the chain reader no longer rebuilds a write-off (`bwatch_either`); the line a side
  behind is told ("what you are paid") says its withdrawal does not wait on a claim owed to its reserve.
- **IR1-5** (`KpfResCallPayBilateral`): `int constant STALE = 25920000`; in the unsigned branch a part below a note's
  least that does not make the claim whole ends it where 84..93 is nothing or below, as before, or, where it is above
  nothing, where the payee is a reserve and `ageb` is `STALE` or more (`KpfObject` holds the reserve, at place 0, and
  the claim, at places 1 and 2, to that age). Model: `either::share_paid_at(rs, c, value, age)` and `STALE_DAA`
  (`share_paid` is it at age nothing); `SharePaid::age`, the age the pay asks: `STALE_DAA` where the sweep by age is
  used, else nothing. Builders: `either_build::call_pay_behind_at`; `call_pay_behind_as` writes `ageb` and the two
  objects' sequence from `SharePaid::age`. Tool: the loop's `call_duties` counts the age as its present less the later
  landing of the reserve's and the claim's files and sweeps at thirty days, its alarm saying from which DAA;
  `reserve apply-note` asks the node's present for a claim to a reserve where that reserve is still owed and the
  sweep as built waits; the chain reader reads `ageb` back (`share_of`).
- **E2** (`KpfBiStateBehind`, `KpfBiStateLegsBehind`): where side `ns`'s key (the note's reserve's side) is not the
  stater, `asked` joins the greatest before doubling: the bond is twice the greatest of the lesser margin, the counter
  margin asked of the stating side and what the note asks of another's reserve, at the bond rate, 0.2 KAS at the least.
  Model: `Either::bond_of_end(kind, side, ns, asked, stater_key)`, used by `ended_by` (so by `ends_by` and
  `closed_by_anyone`); a bond beyond 64 bits is refused there as the script refuses it. Tool: the chain reader
  rebuilds a statement's bond by the same rule (`bwatch_either::stated`), so a statement of the new rule is read and
  judged.
- **E5** (`KpfBiAnswerPriceBehind`, `KpfBiAnswerPriceLegsBehind`, `KpfBiAnswerPriceHoldingFeeBehind`;
  `KpfBiAnswerPrice`, `KpfBiAnswerPriceHoldingFee`): the bounds `lo` and `hi` are `c` less g and `c` plus g rounded up,
  and on the stater's own side `c` less or plus the citation's spread instead (`up`: the side said is A, flipped for a
  liquidation and for a leg whose direction is not 1); `hi` held to the market's limit after either. Model:
  `thin::price_right_sided`, `favours_up`, `spread_most`, `thin::Position::rows_wrong_point_sided` and
  `rows_wrong_point_priced` (`rows_wrong_point_by` is it with the two-sided check, for the thin form, unchanged);
  `Bilateral::wrong_point_at` and `rows_wrong_point_fee`, `Either::wrong_point_at` judge one-sided. Builders:
  `bilateral_build::bilateral_answer_price` and `either_build::answer_price_behind` take the verdict by the citation's
  own spread. The thin form, the 171 family and their scripts keep the two-sided check (`thin::price_right_at`).

**Sizes and stacks (m)** (`contracts/artifacts/either/manifest.json`, `contracts/artifacts/bilateral/manifest.json`;
the deepest stack each script asked in `either_engine.rs`, `bilateral_fee.rs`, `bilateral_step2.rs` and the two audit
files, printed; before in brackets).

| Script | Bytes before | Bytes after | Paper's estimate | Deepest stack of 244 |
|---|---|---|---|---|
| `KpfResWithdrawBilateral` | 2,326 | 1,926 | about -400 | 50 (50) |
| `KpfResCallPayBilateral` | 1,843 | 1,863 | about +20 | 128 (128; the sweep by age 128) |
| `KpfBiStateBehind` | 1,964 | 2,025 | about +25 | 123 (123) |
| `KpfBiStateLegsBehind` | 1,979 | 2,040 | about +25 | 125 (125) |
| `KpfBiAnswerPriceBehind` | 1,599 | 1,686 | about +45 | 113 (111) |
| `KpfBiAnswerPriceLegsBehind` | 1,612 | 1,699 | about +45 | 115 (113) |
| `KpfBiAnswerPriceHoldingFeeBehind` | 1,636 | 1,723 | about +45 | 114 (112) |
| `KpfBiAnswerPrice` | 1,599 | 1,686 | about +45 | 113 (111) |
| `KpfBiAnswerPriceHoldingFee` | 1,600 | 1,687 | about +45 | 113 |

E2 cost +61 a script and E5 +87, above the paper's estimates (a slice compared and two branches of bounds); no stack
comes near the limit; `kpf-artifacts check` says the pinned artifacts match a fresh compile. Regenerated:
`contracts/artifacts/either/` (the seven JSON, `manifest.json`, `SHA256SUMS`) and `contracts/artifacts/bilateral/` (the
two JSON, `manifest.json`, `SHA256SUMS`); the default library's manifest and the committee's are unchanged. **The
library** of a bilateral registry: 123 names and 126 outputs as before; its genesis of one copy each is 11,228 bytes,
storage mass 419,961 at 12 KAS a copy (423,294 with a committee's fee pool) and 458,139 at 11 KAS, of a block's 500,000,
as before (`auditT39_either::library_genesis_masses`: the genesis holds the scripts' addresses, not their bytes). A
library written before rebuild B holds the scripts as they were; none was sent to a node.

**What the paper left open, and what was chosen.**

1. **E5's spread where no citation is in hand.** The script reads the citation's spread; the model judges "at the
   committee's prices" with none. Chosen: the model allows in the stater's favour the most spread a citation may carry,
   g / 4 rounded down (the scripts' `SPREAD_MARGIN`), so that what the model calls wrong every citation the script
   takes calls wrong (12 bp at g = 50 where the testnet's committee signs at 10). The builders of the two answers use
   the citation's own spread, so their verdict is the script's exactly.
2. **E5's kinds.** The rule is the paper's for every kind the answers take: a close and a withdrawal of the form of both
   margins are judged for the side said, a liquidation for the other side (its stater), anyone's close for the side
   said (the side behind the called reserve, whose claimants state it).
3. **E5's direction.** "Long" is the leg's direction 1 for side A; any other direction is read as short (the two
   bilateral forms have futures legs alone). `lo` is rounded down and `hi` up, as before.
4. **E2's "the stater's own".** Read as the paper's code reads it: the key of the note's side `ns` is the stater. A
   liquidation's note is of the liquidator's own reserve, so a liquidation stakes the base; anyone's close is counted.
   A bond beyond 64 bits (an ask near 4.6 x 10^18 sompi) is refused by the script's arithmetic and by the model.
5. **IR1-5's age as written.** The pay asks exactly `STALE` (the least that serves) of both objects, not their whole
   age, so the transaction is valid from the moment both are thirty days old; the sweep by age only where the count is
   above nothing (where it is not, the sweep as built asks no age).
6. **IR1-1's attack transaction.** The entry is gone, so no builder makes it. The turned test builds W's `forgo` by
   hand on the pinned script, with the old dispatch tag and arguments, and the engine refuses it; and a withdrawal that
   writes the count to nothing is refused.
7. **Not built here** (tool steps, section 4): the loop's own price judgement is still two-sided (it disputes only
   beyond g and its margin of every line of its feed): it never disputes a price the one-sided rule takes, but leaves
   the new band (beyond the spread in the stater's favour, within g) to a dispute by hand. The tool states its own
   closes and liquidations at its reading, not shaded against itself: see the limit below.

**A limit to tell, new with E2.** A watch disputes only bonds up to its `--bond-max`, and a dispute posts the
statement's bond: a lie that asks a reserve 900 KAS now stakes 180 KAS, so a watch run with `--bond-max 100` alarms and
does not dispute it (`auditT42_cli` was raised to 200). Run a watch with a `--bond-max` of a fifth of the most a lie
could ask of the reserves it guards, or dispute by hand.

**A limit to tell, new with E5.** A close or a liquidation stated at a reading that is off the committee's price in the
stater's favour by more than the committee's spread is now answered wrong and loses its bond, where before it had g. Two
readers of one grid time differ by up to 15.5 bp (`docs/DESIGN-BILATERAL-STEP2.md` 2.8) and the testnet's committee
signs at a spread of 10: until the tool shades its own statements, state a close at the reading moved some 15 bp against
the stater (g holds on that side).

**Tests** (each turned or new).

- `auditIR1_call::ir1_1_no_signature_opens_the_sweep_refused` (was `ir1_1_the_owners_write_off_opens_the_sweep_and_
  takes_what_comes_later`): the sweep of C's claim refused while Y is owed, at the script and at thirty days (a claim to
  a key is not swept by age); W's `forgo` by hand refused at the engine; X's share and X's sweep come into Y and bring
  its count to nothing; C is paid 27.4 KAS in all (the honest order's), Y left nothing for W.
- `auditIR1_call::ir1_1_the_owner_withdraws_while_owed` (new, the honest path): W withdraws 100 KAS of a reserve owed
  50 KAS, the count unchanged; the same withdrawal writing the count to nothing refused; X's share comes in later.
- `auditIR1_call::ir1_5_two_called_reserves_end_after_thirty_days` (was `ir1_5_two_called_reserves_that_owe_each_
  other_stay_called`): the sweep refused at no age and at thirty days less one DAA, taken at thirty days (both inputs
  held to it); R2's count falls to nothing and its claim is swept by the gate as built; both reserves written not
  called; a claim to a key swept at thirty days refused at the script.
- `auditIR1_call::ir1_3_...`: G's bond is 6 KAS now (twice its note's 30 KAS ask at 1,000 bp); the attack still
  succeeds (IR1-3 is the tool's void).
- `auditIR2_econ::ir2_2_a_dust_leg_stakes_a_fifth_of_its_ask_refused_at_the_least` (was `ir2_2_a_lie_on_a_thousandth_
  of_a_unit_asks_a_reserve_999_kas_for_a_bond_of_0_2_kas`): the review's close at the limit with a bond of 0.2 KAS
  refused at the script; the bond as built 199.998 KAS, posted by the disputer too, lost when answered.
- `auditIR2_econ::e2_an_honest_winner_posts_the_larger_bond_and_has_it_back` (new): A's true close at 13 stakes 6 KAS,
  a dispute of its price is answered RIGHT, the statement is applied and A has its bond back and 30 KAS; B's own close
  (its own reserve's note) stakes the base, 1 KAS.
- `auditIR2_econ::ir2_5_a_price_in_the_closers_favour_beyond_the_spread_refused` (was `ir2_5_the_first_closer_takes_
  half_a_percent_and_a_dispute_cannot_stop_it`): at the committee's 10, A's close at 10.05 answered WRONG (the review's
  attack), at 10.01 RIGHT, a sompi more WRONG; at 9.95 (against A) RIGHT; B's close at 9.95 WRONG, at 9.99 RIGHT, at
  10.05 RIGHT; B's liquidation of A at the committee's 9 RIGHT, 0.5 % lower WRONG; the form of both margins
  (`KpfBiAnswerPrice`): 10.05 WRONG, 10.01 RIGHT; the model's WRONG is the script's.
- `auditIR2_econ::ir2_1_...`: the stater's bond is 6 KAS (was 1); the claim still holds (a lapse costs fees alone).
- `either_engine::payee_rule` turned in place: the owner of a reserve owed a claim withdraws (was refused), the count
  unchanged (the paper's `the_owner_withdraws_while_owed`); `a_called_reserve_pays_by_share` (its random books) ends
  with the owner's withdrawal while owed, no write-off; `winner_in_the_position` counts A's bond by E2;
  `several_legs_merged_netted_and_ended` and `bwatch_either::tests::a_lie_on_the_end_is_read_and_answered_wrong` state
  their forged lie with E2's bond (a fifth of its 30 KAS ask);
  `either_model::a_stranger_closes_a_called_reserves_position` holds anyone's close to `bond_of_end`.
- `auditT41_either::t41_5_...`: a count above nothing no longer holds the withdrawal.
- `auditT29_bilateral::t29_random_price` (72 cases, was 60) and `bilateral_step2::two2_random_price` (13 prices, 5
  right and 8 wrong, was 5 and 5): `KpfBiAnswerPrice` against `price_right_sided`, with prices about the spread.
- `auditT42_cli::t42_1_...`: the watch's `--bond-max` is 200 KAS (B's lie asking 900 KAS stakes 180 KAS by E2).

**Pins moved.** `either_engine::sizes_and_masses` (the seven sizes), `either_engine::built_scripts_unchanged` (the
bilateral manifest's digest, `d1408212...`), `bilateral_fee.rs`, `bilateral_legs.rs` and `bilateral_step2.rs`
(`KpfBiAnswerPrice` 1,686, `KpfBiAnswerPriceHoldingFee` 1,687); the size comment of `either_artifacts.rs` now matches
the manifest in every script.

**Papers.** `docs/spec/scripts/KpfResWithdrawBilateral.md`, `KpfResCallPayBilateral.md`, `KpfBiStateBehind.md`,
`KpfBiAnswerCloseBehind.md` (the price answers of this form), `KpfBiAnswerPrice.md`; `docs/spec/forms.md` (84..93
of a reserve, the asks of a position of 249 bytes); `docs/PRINCIPLES.md`'s gap line ("holds back no withdrawal of its
owner, and is written off by no signature").

**Suites** (`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p ...`, default features, the project's run). `kpf-protocol`: 1,061
passed, 0 failed; `kpf-cli`: 190 passed, 0 failed; `kpf-tests` and `kpf-artifacts`: 161 passed, 0 failed. The workspace:
1,412 passed, 0 failed: the 1,392 of `b47a42d`, the reviews' tests since (IR1 5, IR2 5, IR3 3 and 5) and the two new
here. With `--features legacy` (not the default run, `docs/ARCHITECTURE.md`): `kpf-protocol`'s thirteen legacy-only
files and its lib, 101 passed and 3 failed; `kpf-cli`'s legacy-only files, one (`auditC16_cli.rs`) does not compile and
the other thirteen with its lib give 123 passed and 17 failed. Every one is in code this rebuild does not touch, and
fails for its own reason: the thin family's settle (`thin_builders`, `thin_proof`: its sequence is the sample's dispute
period, 600, where the tests ask 50); a library of the default names and the legacy positions' 26, whose genesis is
552,697 of a block's 500,000 storage mass (every test that writes one under the feature); the older families' market ids
and the oracle form (`auditC9` to `auditC15`, `auditT1_cli`, `oracle_cli`); `auditC16_cli.rs`'s type error dates from
`932d288`.

---

## As built, the tool (7 December 2026)

**The answer in one line.** The tool's corrections of sections 2 to 4, of review IR3 and of review IR4's tool items are
built, with no script changed and no compiled byte moved: a loop reads the 249 form's lies with no `--sync-dir`; a
claimant's loop with the registry's folder watches, closes and judges a called reserve's other positions and applies
their notes; the disputes of a round go each on the change of the one before; the loop answers its funder's
statements (an end, a row, a price by the committee's price note it writes from the members' signed prices); a late
statement of the 249 form is voided, at the command line and by the loop; the loop judges a price one-sided and states
its own ends shaded; a market's limit is held to ten times its index; the limits of section 6 are told before every
entry of the 249 form is signed. What needs a script is left for rebuild C (below).

**Each step, and where.**

1. **IR3-1** (`bwatch.rs`): `WALKED` is forty-seven scripts, the nineteen of 183 bytes and the twenty-eight of the 249
   form that spend an object the loop watches (one request of fifty addresses at the most); `shortest_period` and the
   listening plan (`plan_of`) count the 249 form's objects, its reserves and notes included, and its statements'
   times. A lie on a position of 249 bytes is read, rebuilt and disputed in the round it lands.
2. **IR1-4, IR1-6** (`bwatch_either.rs`): `duties` keeps the called reserves the watched keys own, face or are owed by
   in `CALLED`; `watched` takes every position, statement and dispute naming one as a side's reserve, and every note of
   legs into one, so `learn` copies them from the registry's folder and the chain's reading follows them; `theirs`,
   `call_duties` and the note's duty act on them. An alarm where a called reserve is in `CALLED` and no `--sync-dir` was
   given.
3. **IR3-2** (`bwatch.rs`): `coin_of` takes the largest coin of the funder and of the change of the loop's own sends,
   never one a send of the loop spent while the node lists it; `send_with` keeps what each send spent, its change and
   the copies it wrote, and `script` gives the next send of the round the copy the last wrote. **K per round**: every
   lie judged wrong in a round is disputed, each on the change and the copy of the one before, the largest bond first,
   as far as the funder's coins hold the bonds and about 0.03 KAS of fees each (`DISPUTE_FEES`): K is the funder's
   coins over a bond and its fees. Why: a node takes an output of a waiting transaction (the answer has been chained on
   its dispute since review T37-14), so nothing but the coins bounds a round. A round alarms where the funder holds less
   than a lie on every watched position at once would ask. Not measured: how long a chain testnet-10's node takes.
4. **IR1-2** (`bwatch_either.rs`, `either_cmds.rs`): a statement its funder stated is the loop's own (`ours_stated`), so
   a delegate answers the end of its anyone's close; a disputed row is answered (`answer_row`, by `KpfStmtAnswerRow` or
   `KpfBiAnswerRowHoldingFee`), WRONG where it is another's and wrong, RIGHT where it is its own and right; `statement
   answer --at N` of this form at the command line, and a price with `--price-note`.
5. **IR1-3** (`either_cmds.rs`, `bwatch_either.rs`): `statement void` of this form (`thin_build::stated_void_shown`, the
   position's 282 bytes shown), refused for one in time; the loop voids a statement on a position it holds that
   landed beyond its max delay (`void_late`), sent again each round and said after `VOID_ROUNDS`; `position close` and
   `liquidate` of this form, and so the loop's ends, are signed at the node's estimate where a node is given
   (`fees::sign_bound`).
6. **IR3-3 to IR3-7** (`bwatch.rs`): what wrote a statement that stands again is read from its file (`by`, the copies
   its transaction spent, written by `bilateral_cmds::write_bilateral` for every object) and from the dispute's landing
   the loop saw: a dismissal is an alarm, never a stop; a dispute the node no longer holds is sent again only where
   the estimate lands it in time, and killed otherwise. A copy held by a waiting transaction is met at once
   (`point_sent`): the copy the loop's own transaction wrote, another copy, or the dispute as that transaction's
   replacement (`node::submit_replacement`, `submitTransactionReplacement`, at the estimate); a dispute of the loop's
   that waits at a fee the estimate no longer lands is replaced at the estimate (`replace_stuck`). The walk takes the
   copies of a statement's or a dispute's script first (`WALKED_FIRST`), reads 32 outpoints a round at the most while a
   spender is unread (`WALK_UNREAD_MAX`, the rest owed to a round soon), and no other traffic once every spender is
   read. `--bond-max` bounds a price point alone (`over_bond_max`), and a watched position whose statement could carry
   more is said. The other side's statement is applied at a time of the loop's own drawing below one dispute period
   after its period (`apply_delay`, from a number kept in the loop's state), its own at once.
7. **E1, the tool's part** (`bwatch_either.rs` `price_answer`): a disputed price of the loop's own statement (answered
   RIGHT) or of another's it judges wrong (WRONG) is answered by the committee's price note of the leg's market at the
   statement's time: a note of the folder, cited once its transaction is in a block (with `--node`); where none is, the
   loop writes it from the members' signed prices of `--signed-prices DIR` (what `member run` writes) on `--epoch-table
   FILE`, where they reach a quorum. Where none is found it is said each round; the point then lapses. No member was run
   on a network.
8. **E5, E2, and review IR4-3 and IR4-6**: the loop's price judgement is one-sided (`bwatch::beyond`: in the stater's
   favour beyond the most spread a citation carries and `--margin-bps`, 28 basis points at a tolerance of 50; against
   it beyond the tolerance and the margin, 66). The loop's own ends (`close_called`, both forms' liquidations) state
   each reading moved 12 basis points against their stater (`bwatch::shade`, `thin::spread_most`), rounded away from
   it; `close_called` says its bond and is held to a said `--bond-max`; `position close|liquidate` of the 249 form says
   the bond before signing and the E5 line, and `--shade` moves its price so. `statement dispute --price` judges at the
   committee's spread where it is at hand (`--price-note`, `--epoch-table`; `Bilateral::wrong_point_spread`).
   **`--bond-max`'s default**: none fixed; where it is not said, the largest bond a statement on what the loop watches
   can carry, counted each round (`bonds_of`): a position's own bond of either side; on a position of 249 bytes, an end
   whose note asks all a reserve behind it holds, of a reserve not the stater's, at twice the bond rate; every standing
   statement's or dispute's bond. Why: with E2 a lie that asks a reserve stakes a fifth of its ask, up to a fifth of all
   that reserve holds where it shows that reserve (review IR5-5: a statement that did not show it staked a fifth of its
   nominal ask; since review IR5's corrections the default counts positions only), so a number fixed at the start passes
   up exactly the largest lies; and since review IR3-6 the
   bound only stops price points.
9. **Decision 8** (`ccmds.rs`): `market create --index KAS` writes the index into the market file and the price limit at
   ten times it, refusing a `--price-max` above that; `market create`, `market check` and every entry of the 249 form
   (`order place`, `buy`, `sell`) warn where a file's limit is above ten times its index or where it says no index (a
   file written before the decision stays).
10. **The limits told, and IR1-7's words** (`either_cmds.rs`): `limits_told` (section 6, and decision 4's plain line on
   what a reserve promises) is printed by `order place` of tag 32 (both sides), `buy`/`sell --reserve`, `position
   hand-over` and `offer take` of this form before they sign, and stands in the help; `show` of a reserve says what it
   promises, with its free coins. `reserve open` no longer says "nobody calls it"; the fee told beyond thirty days says
   a note asking more than the reserve holds free calls it; `docs/spec/scripts/KpfResCallPayBilateral.md` says the
   claimants' loops learn the positions from the registry's folder.

**Left, and why.**

- For rebuild C (scripts): IR4-1 (the sweep by age ends a claim whose part is nothing while a third reserve stays
  open), IR4-2 (anyone's close judged for the side said whoever states it), IR4-4 (a sompi beyond the spread on the
  stater's side), IR4-5 (E2's bond follows the nominal ask); and E4, E3 (a) as section 4 says.
- In the tool: four copies of `KpfStmtDisputePoint` and `KpfBiState` at `library create` (it moves the genesis and its
  pins; `library copy` writes more); reading accepted transactions' inputs from the chain's answers (the node shows
  ids); an apply held until the watched side needs the position (IR3-7 keeps a drawn delay); the price writer on the
  form of both margins (its loop still alarms a disputed price of its own); IR3-8 (a lapse sent only when needed).
- To confirm on testnet-10: the node's replacement of a waiting transaction, and how long a chain of waiting
  transactions it takes.

**Tests** (each turned or new).

- Turned, the attack kept and shown failing: `auditIR3_watch_cli::ir3_1_..._refused` (the 249 lie disputed in the round
  it lands, no `--sync-dir`), `ir3_2_..._refused` (one coin, both lies, the second chained), `ir3_3_..._refused` (a
  dismissal said, no stop), `ir3_4_..._refused` (a replacement and another copy at once, no wait), `ir3_5_..._refused`
  (2 answers before the dispute, where there were 122); `auditIR1_call::ir1_2_..._refused` (the funder's loop's answer
  taken, C's bond lost, B paid 13.3 KAS), `ir1_3_..._refused` (the tool's void taken, the position closed in time
  after it, B paid its share). The engine tests of review IR3 stay: they are facts of the scripts.
- New: `auditIR3_watch_cli::ir3_6_a_bond_above_bond_max_is_said_before_any_statement`,
  `ir4_6_a_dispute_eleven_bp_in_the_staters_favour_is_built`; `bwatch::tests::ir3_6_bond_max_bounds_a_price_point_alone`,
  `ir3_7_an_apply_is_at_a_drawn_time`, `e5_judged_one_sided_and_ends_shaded`;
  `bwatch_either::tests::watched_reaches_a_called_reserves_positions`;
  `either_watch_cli::a_claimants_loop_from_its_own_folder_disputes_a_close`, `a_claimants_loop_closes_answers_and_applies`,
  `the_loop_writes_the_committees_price_note_for_a_disputed_price`, `the_loop_voids_a_late_close`;
  `either_cli::the_tools_corrections_at_the_command_line`, `a_markets_limit_at_ten_times_its_index`.
- Moved with what changed: `bwatch::tests::t36_1_...` (a missing spender read across bounded rounds), `listen_cli::
  t37_2_...` (a replacement at once in place of the wait), `either_watch_cli` (an apply of another's statement a drawn
  delay later; ends shaded: the call's shares 13.2655 and 13.3345 KAS, a liquidation at 12.9844 and 19.976 KAS),
  `bilateral5_cli` (an answer's file says what wrote it; the counterparty's withdrawal applied by 32,210),
  `auditT35_cli` and `listen_cli::t36_6_b` (the words of `--bond-max`), `committee_cli` (its market listed with an
  index).

**Suites** (`CARGO_BUILD_JOBS=2 cargo test --jobs 2 --workspace --no-fail-fast`, default features). The workspace: 1,424
passed, 0 failed: rebuild B's 1,412 (the turned tests among them) and the twelve new here (four of the loop's own
modules, two of `auditIR3_watch_cli`, four of `either_watch_cli`, two of `either_cli`). `kpf-cli` alone, run again on
the final text: 202 passed, 0 failed (190 before). `--features legacy` was not run here (it is being checked apart).
No script, artifact, manifest or pin changed; no node was used.

---

## As built, rebuild C (7 December 2026)

**The answer in one line.** Rebuild C is built: a reserve's take reads every row (E4 (4a)); a note of one leg calls its
reserve by its own move on its row, so that payment stops being first come once a note finds the reserve short of what
its row needs, and every claim then takes one share (E4 (4b), decision 5 (iii); review IR5-2: notes of several legs and of
another market's row stayed first come until review IR5's corrections); the thirty-day sweep ends a claim to a
reserve only where that payee alone owes the paying reserve (IR4-1); a stated price of the 249 form is judged for
whoever states it (IR4-2); no sompi passes on the stater's side (IR4-4); a statement that shows the reserve its note asks
stakes no more of the ask than that reserve holds (IR4-5); `library create` writes four copies of the dispute and of
`KpfBiState` (IR3-4). Twelve scripts of the 249 form and two of both margins changed; nothing was sent to a node.

**What changed, and where.**

- **E4 (4a), the gate over every row** (`KpfResTakeLeg`, `KpfResTakeLegFee`, `KpfResTakeHandOver`). A futures row's last
  number (its bytes 96..105, nothing in this form before) holds what its legs were entered at, gross: a take adds the
  leg's `floor(n x / scale)`. The gate asks `held - owed >= need(leg's row, with the leg, at its entry) + bound + up(W,
  5.5 %) + up(E, 3.13 %)`, `W` the sum over the other rows of `|net| x E_row / gross` rounded up and `E` the sum of
  their `E_row` (each sum rounded up once), or that the leg asks its row no more than before. Above 3,000,000,000 units a
  row's net and gross are counted in a larger unit (`k = gross / 3e9 + 1`, the gross rounded down and the net up), so
  that no product leaves 64 bits and the net's part is never low. The payers (`KpfResApplyLeftBilateral`,
  `KpfResApplyLeftManyBilateral`, `KpfResApplyLeftFeeBilateral`) take each leaving leg's `floor(size x entry / scale)`
  off its row's number, not below nothing and nothing where the row's gross is; a row empties on net and gross alone.
  Model: `either::net_part`, `others_need`, `rows_need`; `take_fee` and `leave_fee` keep `ReserveRow::entered`. Tool:
  `show` of a reserve prints each row's entries and what the rows require at them.
- **E4 (4b), the call by the note's own move** (`KpfResApplyLeftBilateral`, and `KpfResApplyLeftFeeBilateral` where its
  note has one leg). After the leg leaves and the note's coins come in, `us` is the units its row keeps on the leg's
  side. The note pays nothing and calls the reserve where `held - owed - asked < us x asked / size`, rounded down
  (above 3,000,000,000 units both counted in a larger unit, the units down and the size up; where `asked / size'`
  already exceeds `free / us'` it calls without the product). A note of several legs is paid as built, as far as the
  reserve holds it free (first come, said). Model: `either::own_move_calls`, in `apply_fees` for a note of one leg.
- **IR4-1** (`KpfResCallPayBilateral`): the review's rule. Place 2 of `who` repeats the claim's, or names a third input:
  the payee's own claim to this reserve (`dpaid`, `dkey`, `damount`), shown only where a claim to a reserve is swept by
  age, under the id, held by `KpfObject` to the same thirty days, its rest (`damount - dpaid`) at least the payer's count
  at 85, and written again as it was (the id's output after the payee's coins). Model: `share_paid_at(.., counter)`,
  `SharePaid::counter`. Builders: `call_pay_behind_at(.., counter)`, `call_pay_behind_shown`. Tool: the loop's sweep by
  age takes the payee's claim from its folder (its age counts that claim's landing too) and otherwise alarms (a third
  reserve owes the reserve, or from which DAA the three are thirty days old); `reserve apply-note --counter FILE`; the
  chain reader reads the three new arguments back.
- **IR4-2** (`KpfBiAnswerPriceBehind`, `KpfBiAnswerPriceLegsBehind`, `KpfBiAnswerPriceHoldingFeeBehind`): whose favour
  is the stater's: a key of side A for A, of side B for B, whatever side the statement names; a stater that is neither
  side's key is held to the citation's spread on both sides. Model: `thin::stater_favours_up`, `price_right_stated`,
  `Position::rows_wrong_point_stated`, `Bilateral::rows_wrong_point_fee_by`; `Either::wrong_point_at` and
  `either_build::answer_price_behind` by the stater. Tool: the loop judges by the stater (`bwatch::beyond_stated`); its
  anyone's close is stated at the committee's price of a price note of that time where its folder holds one, else at
  the reading, and says the risk; `position close --shade` moves a price only for a side's key (`bwatch::shade_up`).
- **IR4-4** (the three above and `KpfBiAnswerPrice`, `KpfBiAnswerPriceHoldingFee` of both margins): on the stater's
  side `hi = c (BPS + spread) / BPS` rounded down and `lo` rounded up; g's side as built. Model: `price_right_sided`.
- **IR4-5** (`KpfBiStateBehind`, `KpfBiStateLegsBehind`): the review's choice (b). Where the reserve the note asks is
  shown, the ask counts no more than that reserve holds (its 67..75). Anyone's close shows the side's called reserve
  as before (capped where it is the note's); a side's own statement may show the note's reserve, called or not, written
  again as it was. Model: `Either::ends_by_shown`, `bond_of_end_shown`; `state_refusal` takes the shown reserve of a
  side's own statement. Builder: `end_behind_shown`. Tool: `position close --reserve R` by the side's key; the loop's
  own close of a called reserve's position shows the note's reserve where its folder holds it; the chain reader caps the
  bond it rebuilds by the reserve shown.
- **IR3-4** (`bilateral_build::bilateral_lib_genesis_of`, `FOUR_COPIES`): a genesis of one copy each writes three more
  copies of `KpfStmtDisputePoint` and of `KpfBiState`; `bilateral_lib_copy_least` counts them.

**Sizes and stacks (m)** (`contracts/artifacts/either/manifest.json`, `contracts/artifacts/bilateral/manifest.json`; the
deepest stack each script asked in the runs named, printed; of 244).

| Script | Bytes before | Bytes after | Paper's estimate | Deepest stack |
|---|---|---|---|---|
| `KpfResTakeLeg` | 2,425 | 3,365 | about +250 | 157 (147), two rows |
| `KpfResTakeLegFee` | 2,573 | 3,517 | about +250 | 164 (154) |
| `KpfResTakeHandOver` | 2,465 | 3,368 | about +250 | 175 (165) |
| `KpfResApplyLeftBilateral` | 2,692 | 2,940 | about +90 (+30, +60) | 124 (116), the call by its own move |
| `KpfResApplyLeftManyBilateral` | 4,926 | 5,070 | about +180 | 125 (125) |
| `KpfResApplyLeftFeeBilateral` | 6,416 | 6,793 | about +180 | 128 (128) |
| `KpfResCallPayBilateral` | 1,863 | 2,181 | about +120 (IR4-1) | 134 (128), the sweep by age |
| `KpfBiStateBehind` | 2,025 | 2,139 | about +30 (IR4-5) | 126 (123), a reserve shown |
| `KpfBiStateLegsBehind` | 2,040 | 2,151 | about +30 | 128 (125) |
| `KpfBiAnswerPriceBehind` | 1,686 | 1,703 | about +40 (IR4-2), a few (IR4-4) | 113 (113) |
| `KpfBiAnswerPriceLegsBehind` | 1,699 | 1,716 | the same | 115 (115) |
| `KpfBiAnswerPriceHoldingFeeBehind` | 1,723 | 1,740 | the same | 114 (114) |
| `KpfBiAnswerPrice` | 1,686 | 1,686 | a few (IR4-4) | 113 (113) |
| `KpfBiAnswerPriceHoldingFee` | 1,687 | 1,687 | a few | 113, as before (not run again apart) |

Stacks: `auditIR4_rebuildB` (the takes with two rows, the call by a note's own move, the sweep with the payee's claim
shown, a side's own close showing its note's reserve), `auditIR2_econ`, `auditIR1_call` and `either_engine` (every
script of this form as its tests run it, printed for this count); before in brackets, from the pages of
`docs/spec/scripts/`. Each take's loop over the four rows, unrolled, is about 940 bytes.

The scripts that hold a take's address (`KpfOrderMatchBehind`, `KpfOrderMatchBehindFee`, `KpfOfferTakeBehind`,
`KpfBiHandOverBehind`) keep their sizes; their pinned artifacts and their scripts in a library change with the take's.
`kpf-artifacts check` says the pinned artifacts match a fresh compile. The bilateral manifest's digest is
`261e59ce8cd3e2cedbc925a999c121303bd1995c51e05d5a3e678f4637bc3857` (`either_engine::built_scripts_unchanged`); the
default library's is unchanged. **The library** of a bilateral registry: 123 names and 132 outputs at one copy each
(126 before): its genesis of one copy each writes 132 copies (133 outputs with the change), 11,750 bytes (11,228 before), storage
mass 439,960 at 12 KAS a copy (419,961 before; 443,293 with a committee's fee pool) and 479,955 at 11 KAS (483,591 with
the pool), of a block's 500,000 (`auditT39_either::library_genesis_masses`; the tool's least stays 12 KAS a copy,
`bilateral_lib_copy_least`). A library written before rebuild C holds the scripts as they were; none was sent to a
node.

**What the paper left open, and what was chosen.**

1. **The gate's cost.** The paper estimated about +250 bytes a take; the exact rule costs +940 (the loop of four rows is
   unrolled, about 200 bytes a row, 43 of them the larger unit). The smallest rule measured, each other row counted as
   if one-sided (`up(E_row, 8.63 %)`, no division), costs +480 but asks a set-off row in another market 17.26 KAS where
   it needs 6.26 (`auditIR4_rebuildB::e4_a_reserve_set_off_within_one_market_still_takes_legs`): it would refuse the
   set-off books in other markets. Chosen: the exact rule. No limit is near: the deepest stack is 175 of 244 (the take of a
   hand-over), a script's bytes are far below the engine's bound, and the heaviest transaction that runs two takes, a
   match of two sides behind, is 15,246 bytes (about 1,880 more), compute mass 20,866 and transient mass 60,984, of a
   standard transaction's 100,000 (`either_engine::sizes_and_masses`).
2. **Rounding of the gate.** Each sum over the other rows is rounded up once at its rate (`up(W, 5.5 %) + up(E, 3.13
   %)`), not each row: at most a sompi a row below the sum of the rows' own requirements, and the model counts the same.
3. **What a row's number loses.** The leaving leg's entry rounded down, so a leg that leaves in pieces leaves the row's
   number at most a sompi a piece high, never low, and nothing once the row's gross is nothing. A merge keeps each leg
   with its own entry, so nothing else moves it.
4. **The note's own move, rounded down**: the call needs the rest of the row to ask more than the reserve holds free by
   at least a sompi; it calls without the product where the note's ask a unit already passes. A note of several legs is
   called as built: its legs may be of several markets and of both sides, and no one move a unit is theirs (section 3,
   E4, as the paper says). A note of one leg with a holding fee is the fee payer's: it is called the same way, its ask
   (the gain and the fee) counted a unit as the note asks it.
5. **What IR4-5's "holds" is**: what the reserve holds (67..75), not what it holds free: a claim's share is of what the
   reserve holds and later receives (review IR5-5: what it receives after the statement is not counted, so a lie's gain is
   bounded by what the reserve holds at its apply, which the bond does not see; said since review IR5's corrections). The cap counts only where the shown reserve is
   the note's; a stranger closing a called reserve's winning side shows that reserve, not the one its note asks, and
   stakes the ask as before.
6. **IR3-4's copies**: four of `KpfStmtDisputePoint` (every dispute of both bilateral forms spends it, and no other
   copy) and of `KpfBiState` (the review's pair). Six outputs more keep the tool's least at 12 KAS a copy; three more
   copies of a third script would raise it to 13. `KpfBiStateBehind` keeps one copy (said).
7. **A healthy reserve under (iii).** A reserve that holds what all its notes ask at one market price is never called by
   its notes' own moves; one whose positions close at different prices can be called by a note whose move is larger than
   the rest (the random books of `either_engine::a_healthy_reserve_is_never_called_at_random` and
   `either_model::a_healthy_reserve_is_never_called` now close each book at one price). Such a reserve that can pay is
   brought back by anyone before any share (`back`), as the paper says.

**Limits to tell, new with rebuild C.**

- Anyone's close of a called reserve's side by a key of neither side is answered WRONG beyond the committee's spread on
  either side: state it at the committee's own price of that time (the loop does where its folder holds the price note).
- Three or more called reserves that owe each other in a ring stay called until each is paid (IR4-1's rule takes pairs).
- A reserve that can pay is called by a note whose own move asks more of the rest of its row than it holds free (at 9 %
  in the paper's book): its claims are then paid whole, or it is brought back.

**Tests** (each turned or new).

- New file `crates/kpf-protocol/tests/auditIR4_rebuildB.rs` (ten tests): `ir4_1_a_third_reserves_debt_keeps_the_claim_refused`
  (the review's sweep with nothing shown, with the payee's claim of 10 KAS below R1's 40, and with R3's claim: each
  refused at the script and by the model; R3's share of 20 KAS then reaches R2, the claim is swept once nothing is owed:
  R2 paid 30 KAS in all, 10 as built), `ir4_1_swept_where_nothing_is_owed_or_by_the_payee_alone` (honest),
  `ir4_2_anyones_close_is_judged_for_its_stater_refused` (B's key at 9.95 WRONG, RIGHT as built; a stranger 9.95 and
  10.05 WRONG, 9.99, 10 and 10.01 RIGHT; A's own close as before), `ir4_2_an_honest_close_stated_at_the_citation_is_right`,
  `ir4_4_a_sompi_beyond_the_spread_is_wrong` (both forms), `ir4_5_the_bond_follows_what_the_reserve_holds_refused`
  (20 KAS as built, 2 KAS showing R; the capped bond with nothing or another reserve shown refused; the claim paid all R
  holds, 10.8 KAS), `e4_the_gate_reads_every_row` (T42-4's door at the engine: ten units of a second market refused at
  the take, one unit taken), `e4_a_reserve_set_off_within_one_market_still_takes_legs` (honest),
  `e4_one_share_from_the_first_short_note` (9 %: called at the first note, every claim paid whole, one share alike),
  `e4_a_set_off_reserve_pays_the_winner_first_below_its_move` (honest: no call below 9.43 %).
- Turned: `auditIR2_econ::ir2_4_first_come_refused_one_share_from_the_first_note` (was `ir2_4_first_come_pays_six_of_ten_
  whole_and_four_7_percent`: now every one of the ten is paid 9.43 KAS, 62.87 %); `auditT42_either::t42_4_the_gate_reads_
  every_row_refused` (was `t42_4_the_gate_reads_one_row_across_markets`: the second market's leg refused, half a unit
  taken, no call due at the entries).
- Moved with what changed: `auditIR1_call::ir1_5_two_called_reserves_end_after_thirty_days` (R2's claim to R1 shown at
  place 2, the sweep with nothing shown refused, three objects held to thirty days), `ir1_3_...` (anyone's close showing
  R stakes 5.16 KAS, twice R's 25.8 at the bond rate); `auditT42_either::t42_b_...` (a row's entries leave with its legs);
  `either_model::called_by_its_note` (the 1 KAS note paid, the 10 KAS note's own move calls R; 15 KAS of claims),
  `a_healthy_reserve_is_never_called` (one price a book; a short book called by the rule or by its own move),
  `a_stranger_closes_a_called_reserves_position` (the side's own close may show its note's reserve, at the base bond);
  `either_engine::a_called_reserve_pays_by_share` (the call by the note's own move predicted),
  `a_healthy_reserve_is_never_called_at_random` (one price a book), `sizes_and_masses`, `built_scripts_unchanged`;
  `indexer_cli` (132 copies at one copy each); `either_watch_cli` (the loop's anyone's close stated at the reading, 13:
  the call's shares 13.3 KAS each); `listen_cli::t37_2_...` (a copy held by a waiting transaction is met by another of
  the four in the same round; with one copy, by the replacement as before).

**Suites** (`CARGO_BUILD_JOBS=2 cargo test --jobs 2 --workspace --no-fail-fast`, default features). The workspace: 1,434
passed, 0 failed: the tool's 1,424 and the ten new of `auditIR4_rebuildB` (`kpf-protocol` 1,071, `kpf-cli` 202,
`kpf-tests` 159, `kpf-artifacts` 2). `kpf-artifacts check`: the pinned artifacts match a fresh compile. `--features
legacy` was not run (it did not compile at `b47a42d` either). No node was used.

---

## As built, the corrections of review IR5 (7 December 2026)

**The answer in one line.** Review IR5's findings are corrected as far as the engine's limits and the principles allow:
a send of the loop that left the node unlanded gives back what it took, with every send chained on it, and its dispute
is built anew in the same round on a coin and a copy that stand (IR5-1); a note of several legs, and a note whose move
the reserve's rows of other markets on its side would also ask, call a reserve that cannot meet them, so that every
claim takes one share whatever its legs and its market (IR5-2); a side's own statement whose note asks the other side's
reserve more than the position holds shows that reserve, so that no stater chooses its bond, and the loop's default
bound counts positions alone and is said (IR5-3); a statement still spends the reserve it shows, since no script reads
an output it does not spend (IR5-4, kept and said); the words follow (IR5-5). Five scripts of the 249 form changed;
nothing was sent to a node.

**What changed, and where.**

1. **IR5-1, the loop's chain** (tool, no bytes; `bwatch.rs`, `bwatch_either.rs`). `Runtime::sent` keeps each send of the
   loop as it was sent. At each round's start, with a node, `reconcile` asks the node about each: one it holds waiting
   is kept; one it holds no more, whose funder's coins it no longer lists and that spends nothing of a send not landed,
   landed and is done with; the others left the node unlanded. A statement or a dispute of those, kept in the loop's
   state, is step 0's (below); any other is sent again as it is, and where the node refuses it as spending what another
   transaction took or what never stood, `forget` gives back what it took (its coins out of `spent`, its change, the
   copies it wrote and their record), with every send chained on it. A coin is spent only while a send not given back
   spends it, and a change is offered only while the send that writes it has not landed or been given back. (The count
   before dropped a coin from `spent` as soon as the node did not list it, which a change never is: a change that a
   waiting send had spent was offered again at the next round. Found here; closed by the same count.) Step 0: a kept
   dispute whose statement another took (`Gone`) gives back what it took, with every send chained on it, and those are
   never sent again unchanged; one the node refuses when sent again, as spending what another took or what never stood,
   gives back too; one that can still land is sent again or killed past its time, as before (review T36-7). A dispute
   given back leaves the loop's state, so its statement is no longer held off as "disputing", and its duty builds the
   dispute anew in the round while its time lasts. Chained only where needed: a dispute goes on the smallest coin the
   node lists that no send of the loop spends and that holds its bond and fees (`coin_for`), and on a copy at the node
   that none of the loop's waiting sends spends (`fresh_copy`: one of the four `library create` writes), before the
   change and the copy the round's last send wrote. A node that does not say whether it holds a send leaves the sends as
   they are for the round. The chain reader takes a statement that shows a reserve the folder does not hold, its output
   being that reserve written again at the script of the input it spent (`made_of`), so that a loop without the
   reserve's file still reads and disputes it. No restart is needed.
2. **IR5-2, one share whatever the legs and the market** (script: `KpfResApplyLeftBilateral`,
   `KpfResApplyLeftManyBilateral`, `KpfResApplyLeftFeeBilateral`; model `either::own_move_calls_legs`, `rows_on_sides`,
   `worth_up`, in `apply_fees` for every note with legs and a key). After the note's legs leave and its coins come in,
   every row the reserve keeps on the side of one of the note's legs (long or short as the reserve is in it; a note with
   legs of both sides counts both) counts its net's part of what its legs were entered at, as the take's gate counts it
   (`x`, each row rounded up, above 3,000,000,000 units in a larger unit); the note's notional is its legs' `floor(size
   x entry / scale)`, a sompi more each (`n`). The note pays nothing and calls the reserve where what the reserve then
   holds free after it is below `x x asked / n`, rounded down (both in a larger unit above 3,000,000,000, `x` down and
   `n` up), as the one-leg payer counted its row before. `KpfBiMergeBehind` is unchanged: a merge by nobody makes a note
   of several legs, and such a note now calls like any other.
3. **IR5-3, no stater chooses its bond** (script: `KpfBiStateBehind`, `KpfBiStateLegsBehind`; model `state_refusal`,
   `Either::end_note`, `end_shows`; builder unchanged, `end_behind_shown`). Where a side's own statement's note asks the
   other side's reserve more than the position holds, and that ask would raise the bond above the position's own bound,
   the statement shows that reserve (`require(rh >= 0 || st == 1 || ak <= held)`): its bond is then never more than
   twice the rate of the greatest of the lesser margin, the counter margin asked, what the position holds and what that
   reserve holds. Tool: `position close` shows that reserve from `--reserve FILE`, or from its file beside the
   position's (said), and refuses such a close where it finds none; the loop's own close of a called reserve's position
   shows the note's reserve where its folder holds it (`end_note` finds whose it is); `bonds_of` counts positions alone,
   a statement or a dispute counted as the position it stands on, never its own bond, and the loop says its default each
   time it changes ("--bond-max not given: the loop posts a price point's dispute up to X KAS ..."). As review IR3-6 set
   it, an end or a row is disputed whatever its bond (judged exactly, the dispute is answered WRONG whatever the
   committee says); a price point is held to `--bond-max` or that default.
4. **IR5-4, the reserve shown is spent** (kept, said). No script reads an output it does not spend
   (`docs/RESEARCH-UNIFIED-MARGIN.md`, section 2, item 1; `docs/ARCHITECTURE.md`, 15.22): showing a reserve is spending
   its output and writing it again as it was, and IR5-3 needs what the reserve holds. The narrower rule of item 3 (a
   show only where the note asks more than the position holds) keeps small closes off the reserve. Said on `reserve
   open`, in the limits told and in `PRINCIPLES.md`'s gap line; a transaction of the reserve refused for it is built
   again by the loop in a round soon, as any send refused for a spent input.
5. **IR5-5, the words.** The scripts' comments (the two statements' bond and their header lines; the three payers); this
   page's lines that said a lie's gain is bounded by what the reserve holds, `--bond-max`'s default and "every claim
   then takes one share" (each with a bracket of review IR5-5); `limits_told`, the help, `show` of a reserve and
   `reserve open`; the gap line of `docs/PRINCIPLES.md` (its eight lines unchanged); the spec pages of the payers and
   the statements; `either_artifacts.rs`'s sizes.

**Sizes and stacks (m)** (`contracts/artifacts/either/manifest.json`; the deepest stack each script asked in the runs
named, of 244; before in brackets).

| Script | Bytes before | Bytes after | Deepest stack |
|---|---|---|---|
| `KpfResApplyLeftBilateral` | 2,940 | 3,867 | 125 (124), a note whose move another market's row takes calls its reserve |
| `KpfResApplyLeftManyBilateral` | 5,070 | 6,229 | 127 (125), a note of two legs calls its reserve |
| `KpfResApplyLeftFeeBilateral` | 6,793 | 7,739 | 130 (128), `either_engine::fee_cells_entered_and_ended` |
| `KpfBiStateBehind` | 2,139 | 2,157 | 126 (126), a side's own close showing its note's reserve |
| `KpfBiStateLegsBehind` | 2,151 | 2,169 | 128 (128), `either_engine::several_legs_merged_netted_and_ended` |

The loop over the four rows, unrolled, is about 800 bytes of each payer; the several-leg payers add a sompi-rounded
notional and a signed count a leg (first built with two flags a leg: 6,763 and 8,327 bytes, cut to the above). The
transactions that run them stay far below a standard transaction's mass (a note of one leg applied: 5,988 bytes,
compute mass 9,208, `either_engine::sizes_and_masses`; of two legs: 8,445 bytes, `auditIR5_rebuildC`).
The scripts that hold a payer's or a statement's address keep their sizes; the default and the bilateral manifests are
unchanged (`either_engine::built_scripts_unchanged`); `kpf-artifacts check`: the pinned artifacts match a fresh compile.

**What was chosen, and the numbers.**

1. **A relative move, every market** (IR5-2). A note's ask is a move of its legs' entries; the other rows on its side
   are asked the same move of theirs. No price is said for a whole reserve, but one market's move is taken for the
   others on that side: a reserve hedged across markets (long one, short the other) is not counted against itself
   (`checked_a_reserve_hedged_across_markets_pays_whole`: R of 17.26 KAS pays a note of 15 KAS whole), and one short in
   two markets is called by one market's move of 15 % while it could pay (the same test: called, brought back by anyone
   before any share, the claim of 15 KAS paid whole). Told before signing. The review's other way, rows of other markets
   told and left first come, keeps the first-come advantage the decision removed.
2. **The one-leg payer's own row** is now counted as a part of what its legs were entered at, not in units at the note's
   own entry: the same where a row's legs were entered at one price (every book of the suites), and a sompi of rounding
   else. One rule for the three payers.
3. **Notes with legs of both sides** (a net's note, or a merge of opposite legs) count the rows on both sides at their
   move: a merge of a tiny opposite leg makes no note of first come. A net's note asks what two entries locked; in
   `checked_entries_follow_merge_net_and_close` R pays its 18 KAS with 5.2 counted against 12.8 free.
4. **Dust.** `n` counts a sompi more a leg, so that a leg of dust is never counted as a move larger than its own.
5. **Where the show is asked** (IR5-3). Whenever the ask counts (the review's rule) would make every winning close of a
   side in the position spend the reserve it faces (each a block's turn of that reserve's output: IR5-4); "more than the
   position holds" keeps the bond bound by the greater of the position and the reserve, which is what a defender's loop
   counts, and leaves closes the position could cover to themselves.

**Left, and why.**

- **IR5-3's timing** (told, not built): the cap reads what the reserve holds when the statement lands; coins that come
  in before its note is applied may pay the note more than the bond counted
  (`ir5_3_coins_that_come_in_before_the_apply_pay_the_note_more_told`: 2 KAS staked, 100 KAS paid). A payer that held
  the payment to what the bond counted would need that number in the note, and no note's layout carries it (every script
  that writes or reads a note would change); a note capped at what the reserve held would take an honest winner's share
  of what comes in later. Said in the script, the limits and `PRINCIPLES.md`.
- **A stranger's close of a called reserve's winning side** stakes the whole ask of the other side's reserve: its `who`
  names one reserve, the called one; showing the note's too would take a third input and 203 bytes of arguments. It
  needs both sides behind, one called, and its gain goes into the called reserve for its claimants. Said.
- **IR5-4's rebuild at once** (the review's tool line): not built; a send refused because a statement took the reserve's
  output is built again in a round soon from the reserve the chain's reading wrote.

**Tests** (each turned or new).

- Turned, the attack kept and shown refused:
  `auditIR5_rebuildC::ir5_2_a_merged_note_of_two_legs_takes_one_share_refused` (the merged note of two legs calls R; of
  the 36.92 KAS R holds, shares 18.46 KAS to cp0 and 9.23 to cp1 and to cp2, where cp0 was paid 30 whole and the others
  3.46), `ir5_2_notes_of_another_markets_row_take_one_share_refused` (the first note calls R; each of the four claims
  paid 9.43 KAS, where two were paid 15 whole and two 3.86), `ir5_3_a_liar_leaves_the_reserve_unshown_refused` (the
  model refuses the close unshown; the engine refuses it at 180 KAS and at 4 KAS unshown; shown it stakes 4 KAS and a
  disputer of 100 KAS disputes it); `auditIR5_tool_cli::ir5_1_one_dispute_taken_first_drops_the_chain_refused` (the
  second lie disputed anew on the funder's coin, in a block at DAA 31,012; the third at 31,301; to 31,720 seven
  transactions sent where there were 46; nothing sent again unchanged, nothing refused as an orphan, nothing built on an
  output that never stood), `ir5_3_the_loop_posts_the_bond_a_liar_chose_refused` (the close unshown refused at the
  command line where no file of RA is beside the position's; beside it, or with `--reserve`, shown at 4 KAS; the
  delegate with 100 KAS says its default, 4.2 KAS, and disputes at 4).
- Told: `ir5_3_coins_that_come_in_before_the_apply_pay_the_note_more_told` (was `..._before_coins_come_in`).
- New, honest: `checked_a_note_of_two_legs_of_a_reserve_that_can_pay_is_paid_whole`,
  `checked_a_reserve_hedged_across_markets_pays_whole`,
  `auditIR5_tool_cli::ir5_1_each_dispute_of_a_round_on_a_coin_of_its_own`.
- Moved with what changed: the statements of the engine suites show the note's reserve where they must (`auditIR1_call`,
  `auditIR2_econ`, `auditIR4_rebuildB`, `auditT39_either` to `auditT42_either`, `either_engine`: their helpers show the
  reserve as they last wrote it, the engine reading the state shown; `either_model` shows its reserves);
  `auditIR4_rebuildB::ir4_5_...` reads the as-built bond from the model, the close unshown now refused;
  `auditIR2_econ::ir2_2_...` counts a whole unit's bond of the nominal ask, such a close now showing R;
  `either_engine::a_called_reserve_pays_by_share` (its `call_book`) predicts the call by the own move of every note;
  `either_engine::sizes_and_masses` (the five sizes). In `kpf-cli`:
  `bwatch::either::tests::a_lie_on_the_end_is_read_and_answered_wrong` (the lie unshown refused; showing A's reserve,
  read and judged), `a_call_its_close_and_a_share_are_read` (B's close computed showing the reserve);
  `either_watch_cli::a_lie_on_a_position_with_a_side_behind_is_read_from_the_chain_and_disputed` (B's close shows A's
  reserve, found beside the position's file: the Indexer reads the reserve spent twice),
  `a_claimants_loop_from_its_own_folder_disputes_a_close` (C's lie at 100 shows R: its bond 5.16 KAS where it was 180,
  and B's delegate disputes it).

**Suites** (`CARGO_BUILD_JOBS=2 cargo test --jobs 2 --workspace --no-fail-fast`, default features). The workspace: 1,444
passed, 0 failed: rebuild C's 1,434, the seven tests of review IR5 (turned or told) and three new honest paths
(`kpf-protocol` 1,078, `kpf-cli` 205, `kpf-tests` 159, `kpf-artifacts` 2). `kpf-artifacts check`: the pinned artifacts
match a fresh compile. `--features legacy` was not run. No node was used.

---

## As built, the tool's open items (7 December 2026, branch par/tool)

**The answer in one line.** The items of docs/ECONOMICS-AS-BUILT.md, "After the corrections", D, that the tool alone
closes are built, with no script, artifact or pin changed: the loop of the form of both margins (183 bytes) answers a
disputed price with the committee's price note, as the 249 form's does (item 4); a loop judges a price at the
committee's price where it holds it, exactly as the citation answers, and says each wrong price of its band where it
holds none (item 5); a point nobody answered is lapsed at a time of the loop's own drawing within one dispute period
after its period, at once where the watched side needs the position (items 6 and 14); a right point of the other
side's that a key not the loop's disputes, its own key holding the position off among them, is answered RIGHT (item
9); the bond rate's break-even, the band, the lapse, the funder a watch needs and the price line are told before an
entry of either form is signed, and stand in the help (item 17 and the "Not told" list). At q = 0 (no member has
signed on a network) the price items change nothing on testnet-10; they take effect as members sign (decision 2).

**Each item, and where.**

1. **Item 4, a price answered on the 183 form** (`bwatch.rs`: `cited_for`, `price_answer_183`, the round's duties 2 to
   4). The 249 form's price writer is now `cited_for`, shared by both forms: a price note of the folder of the leg's
   market at the statement's time, under the statement's library, is cited (its transaction in a block, read at the
   node); where none is, the note is written from the members' signed prices of `--signed-prices DIR` attested on
   `--epoch-table FILE` (`attested`), into the loop's folder, to be cited in a round once it is in a block.
   `price_answer_183` answers by `KpfBiAnswerPrice` or `KpfBiAnswerPriceHoldingFee` with that citation. A disputed price
   is answered by the citation's own verdict: WRONG where the statement is another's (the loop's own dispute of a lie
   among them); RIGHT where the dispute is none of the loop's own keys' or funder's and the statement is the loop's own
   (row 5) or another's that the loop judges right whole (item 9). Where the loop holds no committee's price, the price
   it would answer is said every round until its period ends, as on the 249 form.
2. **Item 5, a price judged at the committee's price** (`bwatch.rs`: `committee_price`, `note_of`, `held_said`,
   `in_band`, `band_kept`, `band_said`, `spread_known`; `judged` of both forms). For each leg, where the loop holds the
   committee's price of the statement's time (a price note of its folder of that market and time, of any library; else
   the members' signed prices it is given, attested on the committee's epoch table, the price and spread the note
   written from them carries), the price is judged exactly as the citation answers it (`thin::price_right_sided` of the
   183 form, `price_right_stated` of the 249 form, by who states it): no feed, no margin. Where it holds none, it is
   judged at its feed as before (in the stater's favour beyond the most spread a citation carries and `--margin-bps`, 28
   basis points at a tolerance of 50; against it beyond the tolerance and the margin, 66), and a price that every
   reading of its time puts beyond what a citation takes (the committee's spread of `--epoch-table` where given, else
   the most a citation carries; the tolerance against the stater) and inside that band is said, once a round, with
   the band, the price's distance in basis points and the last time to dispute it by hand, unless the statement is
   disputed already. The loop says at its start how it judges and where its band is (`watch_said`).
3. **Items 6 and 14, the lapse** (`bwatch.rs`: `lapse_at`, `lapse_now`, `funder_short`, `liquidation_due`;
   `bwatch_either.rs`: `liquidation_due`; the lapse of both forms' duties). A point nobody answered within its period is
   lapsed at a time drawn from the loop's own number (`State::salt`, as review IR3-7's apply) and the dispute, below one
   dispute period after the period's end: never at the end itself, on an event the other side chose, and a liar that
   wants its bond back lapses its own point first, for its own fee. At once where the watched side needs the position:
   the participant's own loop's liquidation of the other side is due at the newest reading (the test of duty 6, now one
   function of each form that `liquidate` calls too); the funder holds less than a lie on every watched position would
   ask and the dispute is the loop's own (its bond is wanted back); on the 249 form, a position of a called reserve the
   watched keys face. Each lapse at once says why. A late dispute is dismissed at once, as before.
4. **Item 9, a side's hold of its own liquidation** (the duties 2 to 4 of both forms). A right point of the other side's
   statement that a key not the loop's disputes is answered RIGHT, where the loop judges the statement right whole: an
   end or a row at once (the script judges them exactly), a price with the committee's price note (item 4). The stater
   that disputes its own right statement loses three quarters of its dispute bond (a quarter back as the stater, a
   quarter to the funder that answered, half kept in the copy), where it lost about 0.02 KAS of fees: 6 KAS a hold at
   the reference bond of 8 KAS. Said in the round ("holds the position off").
5. **Item 17 and the "Not told" list** (`entrance.rs`: `watch_told`, `break_even`; `bilateral_cmds.rs`: `order place`,
   `buy`, `sell`, `offer take`, `position hand-over`, and the help; `either_cmds.rs`: `order place` of tag 32,
   `buy`/`sell --reserve`, `position hand-over`, `offer take`, and the help). Before an entry of either form is signed:
   the bond rate and its break-even 1/(1 + 2r) at the order's or position's rate (0.833 at 1,000 basis points, 0.980 at
   100, 0.9998 at 1), and that at q = 0 a price lie costs fees alone at any rate; the loop's band where it holds no
   committee's price (28 and 66 basis points at a tolerance of 50); the lapse at a drawn time and when at once; the
   funder a watch needs (every bond of a lie on every watched position at once, 200 KAS for a reserve of 100 KAS facing
   ten positions); and on the 183 form the price line the 249 form's limits already said, with the time the other side
   may state again (2,601 DAA after its time at the default periods). The help of both forms holds them (a `LIMITS`
   paragraph of the bilateral form, a `WATCH` paragraph of the 249 form, and the loop's paragraph).

**What the paper left open, and what was chosen.**

1. **The window.** "Lapse at a drawn time" is held inside one dispute period after the period's end, as the apply's
   delay is: the loop keeps a position frozen no longer than that by its own choice, and anyone may lapse sooner.
   Lapsing only when needed, with no bound, was not chosen: the loop's own bonds would stay locked in unanswered points,
   and a burst (C1) asks the funder for every bond at once.
2. **A shield is not answered right.** A right point of another's statement that is wrong elsewhere is not answered
   RIGHT by the loop (on the 183 form's ends and rows the shield answer and its chained dispute stay as built): answered
   right after the last time to dispute, the lie would stand undisputable; unanswered, the point lapses and the
   position comes back. Likewise a statement the loop cannot judge whole (a leg with no reading and no committee's
   price) is answered right by nobody.
3. **What the loop holds of the committee's price.** For judging, a note of any library, or the members' signed prices
   with no note written (no transaction); for citing, a note of the statement's library alone (the citation is of its
   transaction). A note's file of the folder is trusted as the loop's own: the loop writes it, or its user puts it
   there.
4. **The band's lower end** is the committee's spread where the loop is given its epoch table, else the most spread a
   citation may carry (a quarter of the tolerance): without the table a price 10 to 12 basis points in the stater's
   favour is not said.
5. **Answers stay at once.** An answer has a deadline (its period), so it is not drawn: a self-dispute answered within a
   round still shows the loop is up, but it now costs the prober three quarters of its bond, where a lapse cost it
   nothing.

**Left, and why.**

- q = 0: no member has signed on a network, so on testnet-10 a disputed price is still answered by nobody and lapses;
  items 4, 5 and 9 (of a price) take effect as members sign every grid time (decision 2), and are measured by run W3.
- The lapse at a drawn time still tells a prober, after the window, whether the loop was up at some time inside it (a
  lapse that never came); the window is one period.
- The dispute's own words of the 183 form (`dispute_and_answer`) and the chaining of a round's disputes are not touched
  here (review IR5-1's correction is built apart).

**Tests.**

- New file `crates/kpf-cli/tests/par_tool_cli.rs` (`[[test]] par_tool_cli`, six tests):
  `item4_the_183_loop_writes_and_cites_the_committees_price_note` (B's right close disputed by A: no signature said;
  the members sign, the note written from 3 signed prices; with the note and no node, the citation said),
  `item5_a_price_is_judged_at_the_committees_price_and_the_band_is_said` (B's closes 20 and 11 basis points in its
  favour: at the feed neither disputed, the first said in the band beyond 12; with the epoch table both said beyond 10;
  with the signed prices both judged at the committee's 10 KAS and disputed; the loop's own dispute then answered WRONG
  by the note it writes), `items6_14_the_lapse_is_at_a_drawn_time_or_at_once_where_needed` (nothing at the period's
  end nor before the drawn time, the lapse at it; a funder of 5 KAS against a bond of 8: at once),
  `item9_the_other_sides_own_dispute_of_its_right_close_is_answered_right` (183: B's own dispute of its end answered
  RIGHT, of its price the note written; B's own loop answers neither), `item9_on_the_249_form` (the same end on a
  position of 249 bytes, and the lines told before its entry),
  `item17_the_limits_are_told_before_signing_and_in_the_help`.
- New in `bwatch::tests`: `items_6_14_a_lapse_is_at_a_drawn_time_inside_the_window`,
  `item_5_the_loops_band_is_wrong_at_the_script_and_not_disputed`.
- Moved with what changed:
  `either_watch_cli::a_lie_on_a_position_with_a_side_behind_is_read_from_the_chain_and_disputed` (the unanswered
  point lapsed by 32,230, the end of the window, where it was 31,700).

**Suites** (`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --no-fail-fast` and the same of `kpf-protocol`, default
features, in the shared target directory with `__CARGO_DEFAULT_LIB_METADATA` set to the branch's name: a worktree of
the same layout otherwise takes another worktree's build of `kpf-protocol` as fresh). `kpf-cli`: 212 passed, 0 failed
(204 at `7f2fcd8`, the six of `par_tool_cli` and the two of `bwatch::tests` new). `kpf-protocol`: 1,076 passed, 0
failed (unchanged). `cargo clippy -p kpf-cli --tests`: no warning of `kpf-cli`. No script, artifact, manifest or pin
changed; no node was used.

---

## As built, the script's open items (7 December 2026, branch par/script)

**The answer in one line.** Of the script-level items of `docs/ECONOMICS-AS-BUILT.md` ("After the corrections", D,
"What is still open"), item 13 is built for the 249-byte form and left, with its numbers, for the 183-byte form at a
market of 1 % maintenance; item 10 is closed; item 15 is bounded and told, not closed. Three scripts changed
(`KpfStmtVoid` of the default library, `KpfBiHandOverBehind` and `KpfOfferTakeBehind` of the 249-byte form); no other
script, and none of the scripts this branch was asked to leave (`KpfResApplyLeft*Bilateral`, `KpfBiStateBehind`,
`KpfBiStateLegsBehind`, the loop's dispute code). Nothing was sent to a node.

**What changed, and where.**

- **Item 13 (N10), late statements** (`KpfStmtVoid`). A statement that lands late on a position of 249 bytes, before
  its stater may state again, is shown in 282 bytes (`EI_SHOWN`) and has the refund the 183-byte form had alone:
  whoever ends it 0.1 KAS (`ENDER_PAY`), a quarter of the rest of the stake to the other side's margin where that side
  is in the position, the stater the rest. Two rules are new. (a) A side's own stake on 249 bytes is no more than the
  bond the position asks of that side: twice the greater of the lesser margin and the counter margin asked of it, at
  the bond rate, a note's least at the least (`KpfBiStateBehind`'s rule without E2's ask). What the bond holds above
  it, staked on what its note asks of another's reserve, comes back: a late statement is applied and answered by
  nobody, so nothing it says was at stake. Anyone's close counts its whole stake: its void writes the side's time, so
  it holds that side for everybody, the claimants' closes too, for 2,601 DAA. (b) Where no side in the position takes
  the quarter (the other side behind a reserve, or a stater of neither side), it is burned, 0.1 KAS at the least and
  no more than what is left of the stake; nothing goes to a key a side behind keeps its gains out of (RE-5). On 183
  bytes nothing changes. Model: `thin::EITHER_SHOWN`, `void_stater_side`, `void_base`, `void_credit_at`,
  `Statement::void_burns`, `void_split_shown`, `void_shown_after`, `void_position` (both forms); `Either::shown`,
  `Either::voided`. Builder: `thin_build::stated_void_shown` writes the burn's layout (the stater two before the last,
  the burn before it, the ender last or the funder's change). Tool, the lines that follow the void: the chain reader's
  candidate after a void is `Either::voided`; `statement void` of this form and the loop's `void_late` say the rule
  (`void_told`) and record the position the void writes.
- **Item 10 (N8 b), a hand-over paid beside the transaction** (`KpfBiHandOverBehind`, `KpfOfferTakeBehind`). A leaver
  behind shows its reserve (`res`: its terms, rows, ledger and moving part, 750 bytes; the second place of the
  hand-over, the third of the taking), the id's third output written again as it was. The reserve must be the side's
  own (its id at 138..171), owe nothing (76..84), not be called (130..138), and hold (67..75) what its owner's
  withdrawal keeps: its basis and each row's short units worth at the market's limit, the side's own legs still in its
  rows (`KpfResWithdrawBilateral`'s rule, the same loop). Then whatever the newcomer pays the leaver beside the
  transaction is the reserve's free coins, as a withdrawal would be, and no other side the reserve backs is short for
  it. The counts are `1 + nb + lb` inputs and `1 + 2 lb + nb` outputs of the id. `KpfResTakeHandOver` is unchanged.
  Model: `either::leaver_lets_go`. Builders: `hand_over_behind`, `hand_over_behind_as` and `offer_take_behind` take
  the leaver's reserve (`leaver`), the last input of the id; `either_build::leaver_shown`. Tool: `position hand-over`
  and `offer take` of this form take `--leaver-reserve R` where the leaving side is behind (refused without it, with
  the plain form said), record the reserve written again, and the chain reader rebuilds it as it was where its folder
  holds it; the help and the limits told say the rule.
- **Item 15 (IR4-1's rest), rings of three or more called reserves**: bounded and told, no script changed. A ring
  stands only while no claim's part reaches a note's least (anyone pays a part of 0.2 KAS or more), and what a called
  reserve with empty rows holds is the sum of its open claims' parts and the later shares of claims already ended. So
  a stuck ring keeps under 0.2 KAS of part a claim of the ring and each claim's own 0.2 KAS, beside those later
  shares, which are its owner's at a call's end as built; a claim to a key is ended by its key with its part. Closing
  a ring by the script asks each of its reserves and claims shown (six objects for three: two copies at once, since
  `who` names three) and each owner's count held to the claim before it: left.
  `docs/spec/scripts/KpfResCallPayBilateral.md` and `forms.md` say the bound; the limits told say it.

**Sizes and stacks (m)** (`contracts/artifacts/manifest.json`, `contracts/artifacts/either/manifest.json`; the deepest
stack of the script's own input, printed by `par_script.rs`).

| Script | Bytes before | Bytes after | Deepest stack of 244 |
|---|---|---|---|
| `KpfStmtVoid` | 1,145 | 1,643 | 92, a late void, 282 bytes shown, the cut burned |
| `KpfBiHandOverBehind` | 1,710 | 3,003 | 123 (93), a leaver behind, its reserve shown, a newcomer behind |
| `KpfOfferTakeBehind` | 2,033 | 3,334 | 148 (119), the same of a taking |

The keep's loop over four rows, unrolled, is most of the 1,293 and 1,301 bytes the two hand-overs grew. A transaction
that hands a side behind, its reserve shown, to a newcomer behind is 11,034 bytes, compute mass 19,614; a taking of
the same, 11,602 bytes and 19,282 (before: a hand-over of a side in the position to a newcomer behind, 7,553 bytes; a
taking of a side behind by a newcomer behind, 8,152). Each is a fifth of a standard transaction's 100,000 of compute
mass. The late void of 282 bytes shown that burns its cut is 3,075 bytes. `kpf-artifacts check`: the pinned artifacts
match a fresh compile. The default manifest's digest is `707bed68...ef3472beb` (`31565097...` before,
`either_engine::built_scripts_unchanged`); the either manifest's `331e3bbf...4df6a2`; the bilateral manifest's is
unchanged (`261e59ce...`). **The libraries**: the default library and a library of a bilateral registry hold new
addresses for the changed scripts; their genesis counts outputs, not bytes, so its sizes and masses are as before
(`auditT39_either::library_genesis_masses`: 132 copies, 11,750 bytes, storage mass 439,960 at 12 KAS a copy). A
library written before holds the scripts as they were; none was sent to a node.

**What was chosen, and why.**

1. **The stake that prices lateness, not the bond.** T35-10 priced a deliberate late statement against its own
   liquidation by a quarter of the stake. E2 made a 249-byte close stake twice its ask at the bond rate, a fifth of
   its gain, which has nothing to do with the hold a late statement buys. So a side's own stake counts at the
   position's bond of that side, which is at least twice the maintenance at the bond rate (the counter margin asked of
   a side is never below the maintenance). An honest close of P249-1 that lands late now loses 0.325 KAS of its 6 KAS
   bond (0.1 to the ender, 0.225 burned), where it lost all 6 (3 to the ender, 3 burned):
   `n10_a_late_close_of_249_bytes_keeps_what_it_staked_on_its_ask`.
2. **A liar's lateness on 249 bytes.** Ended by its own key it keeps the ender's 0.1 and loses the cut: at the
   testnet's terms 0.225 KAS on 100 KAS of notional, 1.41 to 1.74 times what 10 to 20 s of a held liquidation are
   worth (T35-10: 0.129 to 0.160 KAS at 0.5 %):
   `n10_a_late_statement_against_ones_own_liquidation_costs_more_than_it_holds_off`. The cut scales with the base, so
   with the notional: unprofitable wherever `maintenance x bond rate / 2` is at least about a third of the liquidation
   fee.
3. **Anyone's close counts its whole stake.** Its void writes the side's time, so a late close by a key of neither
   side holds that side's closes, the claimants' too, for 2,601 DAA; with the base alone such a hold would cost 0.325
   KAS where it cost the whole bond. Its stater loses 0.1 KAS and a quarter of the rest of its bond (1.575 KAS of 6 in
   the test, 1.365 of 5.16 in IR1-3's book): a claimant's honest late close is not ruined, a hold is priced by its
   ask.
4. **Burned, not paid to a key.** Where the other side is behind a reserve it has no margin in the position; an output
   to its key would take a gain past its reserve (RE-5), and a note into its reserve would need the reserve shown in
   every void. The burn is the void's existing output; its least, 0.1 KAS, keeps it an output a block takes.
5. **Left of item 13: the 183-byte form at a market of 1 % maintenance (100x).** The match holds each margin to at
   least the counter margin asked, never below the maintenance, so at the testnet's 5 % no position is above 20x and
   the quarter deters (1.4 to 1.9 times). At 1 % maintenance and a bond rate of 10 % the quarter of a 4 KAS bond on
   2,000 KAS of notional is 0.975 KAS against 2.58 to 3.19 KAS of worth: the void is shown neither the notional nor
   the liquidation fee (they are in the fixed part, a hash), and the whole stake, 4 KAS, is the most any refund rule
   can take. Closing it asks the terms shown in every void of kinds 2 to 4 (`shown` 122 bytes longer, every builder
   and reader of the void), or a floor on the bond rate at the match (`bond rate x maintenance >= 0.64 x liquidation
   fee`, four match scripts outside this branch's list). Told; the market's check (the tool) is where to warn.
6. **Item 10's rule is the withdrawal's.** A hand-over paid beside the transaction is, for the leaver's reserve, a
   withdrawal of the side's worth to its owner's key. The script cannot see that worth (no price is said), and cannot
   see a payment outside the transaction, so it asks what a withdrawal asks: every leg the reserve backs covered at
   the most its other side can gain. The side's own legs stay in the count (the hand-over is not shown them), which
   asks a reserve that backs this position alone for its worst case too. Smaller rules were weighed: a gate at entry
   after the leg leaves (closes nothing at the market: the set-off book of the test passes it and still leaves S2
   short); "the reserve backs nothing else" (needs the legs shown, and refuses books anyway); the leaver behind
   refused outright (two cells of the hand-over gone). On markets whose limit is the price cap a short side behind is
   never handed over; at ten times the index it needs nine times its notional: the plain form serves (the leaver
   closes, its note pays its reserve, the newcomer enters).
7. **Item 15 bounded, not closed.** IR4-1's rule takes the pair because the payee's own claim shows the payer is owed
   by it alone. In a ring the payer's debtor is a third reserve, and only every reserve and claim of the ring shown
   proves nothing outside it is owed: six objects and two copies for three, more for each further one. What a stuck
   ring keeps is dust and leasts (`ir4_1_a_ring_of_three_stays_called_with_dust_alone`: 0.3 KAS of parts and 0.6 of
   leasts in a ring of three), and every claimant that is a key is paid its part and ends its claim.

**Limits to tell, changed.**

- A statement on a position of 249 bytes that lands beyond its max delay, before its stater may state again, loses 0.1
  KAS and a quarter of the rest of its side's bond (anyone's close, of its whole bond), to the other side's margin
  where it is in the position, burned otherwise; later, the whole bond (`either_cmds::limits_told`, the help).
- A side behind is handed over, or its offer taken, only where its reserve holds what its owner's withdrawal keeps.
- Three or more called reserves in a ring stay called while no claim's part reaches a note's least: under 0.2 KAS a
  claim.
- Kept: on the 183-byte form at a market of low maintenance, a late statement can still be worth more than its cut.

**Tests.** New file `crates/kpf-protocol/tests/par_script.rs` (seven tests, `[[test]]` entry in
`crates/kpf-protocol/Cargo.toml`): `n10_a_late_close_of_249_bytes_keeps_what_it_staked_on_its_ask` (honest; the
outputs of the old rule, a burn and the stater each a sompi short, refused at the void's script),
`n10_a_late_statement_credits_the_side_in_the_position` (A's margin raised 0.225 KAS; written without it, refused),
`n10_anyones_late_close_burns_its_cut` (W's lie: 4.425 KAS back of 6, 1.475 burned),
`n10_a_late_statement_against_ones_own_liquidation_costs_more_than_it_holds_off` (the cut against T35-10's worth; the
183-byte form at 100x, 0.975 KAS, left), `n8b_a_hand_over_paid_beside_the_transaction_refused` (the set-off book: the
winning long handed to N behind its reserve with RL holding 10 KAS refused by the model and at the engine, RL shown or
not; the offered side refused; as built RL kept 10 KAS for S2's 30; the plain form pays S2 30 KAS whole),
`n8b_a_reserve_that_keeps_what_a_withdrawal_keeps_hands_over` (honest: a hand-over and a taking, RL shown and written
again, its note empties it), `ir4_1_a_ring_of_three_stays_called_with_dust_alone` (each sweep refused with nothing and
with the debtor's claim shown, at the model and at the engine; the bound; the pair still ends). Turned or moved with
what changed: `either_engine::hand_overs_in_four_cells` and `offered_sides_in_four_cells` (the cell behind to behind
hands A's long side, its reserve shown; C's short side refused by the model), `sizes_and_masses`,
`built_scripts_unchanged` (the default manifest's digest);
`auditT40_either::t40_1_a_losing_side_behind_handed_to_its_own_key_in_the_position` (A's reserve shown) and
`t40_1b_...` (the stayer's signature one argument later in both); `auditIR1_call::ir1_3_...` (G has 3.795 KAS of its
5.16 back, 0.1 to the ender); `bwatch_either::tests::hand_overs_and_a_taking_are_read` (A's reserve shown);
`either_cli::a_hand_over_and_an_offer_from_files` (A's long side offered and taken with `--leaver-reserve`; C's short
side refused; without the flag refused), the limits told and the void's line; `either_watch_cli` (the hand-over with
`--leaver-reserve`). Fee pins of the void, whose script is 498 bytes longer (its relay fee about 0.0005 KAS more):
`bilateral_step2::two2_void_deliberate_rounds`, `two2_void_the_other_side`, `two2_void_the_quarter_in_the_margin`,
`stmt_void_refund::v4_a_reserve_backed_position_pays_as_it_did`; `auditT35_cli::t35_1_the_loop_voids_at_the_relay_floor`
(the void pays the relay floor of its fee mass, now its transient mass); `auditT1_builders::t1b_r59_...` (`KpfStmtVoid`
1,643); `auditT3_legtime::t3r2_...` (the two hand-overs open a reserve's rows, the 36 bytes with them).

**Suites** (`CARGO_BUILD_JOBS=2 cargo test --jobs 2 --workspace --no-fail-fast`, default features, this worktree's own
build). The workspace: 1,448 passed, 0 failed: the 1,434 of rebuild C, review IR5's seven and the seven of
`par_script.rs` (`kpf-protocol` 1,083, `kpf-cli` 204, `kpf-tests` 159, `kpf-artifacts` 2). `kpf-artifacts check`: the
pinned artifacts match a fresh compile. `--features legacy` was not run. No node was used.
