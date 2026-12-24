# Contracts

The covenant scripts of KPF, in SilverScript, and what they compile to.

## What this is

Every position here is between two participants, side A and side B. Each side keeps its margin either in the
position or behind it, in a reserve of its own. Three parties take part and no others: participants, Executors
and the committee. No party clears for others or stands in the middle of the trades. A reserve is where one side
keeps its margin: it is nobody's counterparty by kind, anyone may hold one, and its size is not a role. Nobody is
paid for a role: a holding fee is one signed number the two sides agree when they enter. The principles are in
[`docs/PRINCIPLES.md`](../docs/PRINCIPLES.md), and they hold over every older document, comment and name, here
and elsewhere.

Three kinds of position stand, and no more (the founder's decision of 7 December 2026): both margins in the position;
one side in the position and one behind its own reserve; both sides behind their own reserves. Their scripts stand in
two forms, and a third family is legacy, each script once under "Map":

- **One book a market** (`docs/DESIGN-ONE-BOOK.md`, 8 December 2026): every order of a market is of one form, placed by
  `KpfOrderPlace` and cancelled by `KpfOrderCancel`, its fee its own number; two sides in the position are matched by
  `KpfOrderMatch`, a side behind by `KpfOrderMatchBehind` and `KpfResTakeLeg`; the resting order's fee is written.
- **Both margins in the position** (a position of 183 bytes): the position's operations (`KpfBi*` but those with
  `Behind`), a side offered and taken (`KpfOfferPlaceBilateral`, `KpfOfferTakeBilateral`), and the twins with a
  holding fee (`*HoldingFee`).
- **A switch a side** (249 bytes): each side in the position or behind its own reserve, in each of three cells
  (A behind, B behind, both): `Kpf*Behind`, `KpfRes*Bilateral` and `KpfResTakeLeg`. It holds the shape's entry and end, an addition, a close by both (which asks a
  reserve nothing), several legs merged and netted, the holding fee, a side handed over or offered and taken by a
  newcomer in the position, each leg's floor kept in its reserve, a side behind entering only through its own order
  that stood a minute in the clear (the exposure rule: its terms whole at its placement, its take 600 DAA after it
  landed and 20 after its reserve did, asking the maintenance of counter margin and no more, and firm: cancelled no
  sooner than 1,200 DAA after it landed, its reserve shown, in a copy of the match beside a copy of the take,
  and refunded by anyone at its expiry on the same terms; the match spends a copy of each script it runs only where
  that copy stood 20 DAA unspent, as the reserve), and a reserve that cannot pay in full: called, each note
  paid its floor, its positions closed by anyone, its claims paid the same multiple of their floors
  (`docs/DESIGN-RESERVE-EITHER-SIDE.md`, section 9 and its "As built" sections; `docs/DESIGN-RESERVE-SOUND.md`, "As
  built, rebuild D"; `docs/RESEARCH-RESERVE-EXPOSURE.md`, "As built, the exposure rule" and "As built, the corrections
  of review IR9" and "... of review IR10"; `KpfResTakeHandOver` is in `legacy/`).
- **The 171-byte family, in `legacy/backed/`** (moved there on 7 December 2026 by the founder's decision, ahead of
  porting its features to the form of 249 bytes), in which side A is always the side in the position and side B
  always the side behind a reserve: its positions (`KpfBacked*` but `KpfBackedDeposit`), its reserves (`KpfRes*`
  but those of a switch a side), its bids (`KpfBid*`) and its offers (`KpfOfferPlace`, `KpfOfferTake`,
  `KpfOfferTakePart`, `KpfOfferCancel`). Of what it had, options, token legs, marks and parts are built on the live
  forms since (the map below lists their scripts; what each combination still lacks: `docs/GOAL-COVERAGE.md`); bids are
  not, the one book's orders having taken their place, nor an offer taken in part. No command makes or works an object of it.

Some scripts are of no one family: the statement and its dispute (`KpfStmt*`: the 171-byte family stated with
`KpfStmtState`, and the live forms' statements share some of its answers, its application and its void, as
`docs/spec/forms.md` says), the committee's prices (`KpfPrice*`), the fees (`KpfFee*`), the copies of a script
(`KpfLibCopy`), the one script of every object (`KpfObject`) and a reserve's addition by its owner
(`KpfBackedDeposit`, of the 171-byte family's name, which a reserve of the 249 form takes too).

The goal is `docs/GOAL.md`'s sentence: the services of a clearing house with no clearing house.

## What is here, and what to audit

- **One library, run on testnet-10 only.** A library's genesis writes one output or more for each
  operation's script under one covenant id.
  - The library of a bilateral registry (`library create --form bilateral`) is the 75 operations every library
    wrote first (the 18 of no one family and the 171-byte family's 57), the 19 of both margins in the position and
    the 30 of a switch a side: 124 (since 8 December 2026 the 10 shared scripts a live object reaches, the 18 and the
    26 of one book a market: 54; 55 with the companion of a mark with both sides behind, and 56 since build LEGS with
    the apply of a mark of several legs, `KpfBiApplyWithdrawLegsBehind`; 61 since step T1 with the five of token
    collateral, `docs/DESIGN-TOKEN-LIVE.md`, "As built, T1"; 64 since step T2 with the three of the 249 form, "As built,
    T2"; 66 since step T3.1 with the two of a withdrawal of a token position, 67 since step T3.3 with the hand-over of
    a token position of the 249 form, "As built, T3"; 74 since step O1 with the seven of options, docs/DESIGN-OPTIONS.md,
    "As built, O1"; 78 since O2 with its four; 79 since the review line was joined, with S1 of the sort's out,
    `KpfBiOut`, the last of the 19 of both margins in the position, `docs/DESIGN-SORT-LIVE.md`, "As built, S1"; 83 since
    O3a with the four of the holder behind its reserve; 86 since O3b with the three of the writer behind its reserve; 90
    since the committee's silence with its four, `docs/DESIGN-SILENCE.md`, "As built"; 91 since the hold of a statement
    that stands again, `KpfStmtHold`, `docs/DESIGN-STAKE-CAP.md`, "As built"; the review line's own library was
    of 62). **Since 23 December 2026 it is of 132 names** (`docs/DESIGN-SPLIT.md`): a source with several entries, or
    with branches no one transaction runs together, is compiled into a script of each, so that a transaction carries only
    what it runs. Its genesis writes one copy of each, with a second of `KpfPriceCite` and of the scripts a match of a side
    behind runs, `KpfOrderMatchBehind` and `KpfResTakeLeg`, and three more of each of `KpfStmtDisputeOpen`,
    `KpfBiStateClose` and `KpfBiStateCut` (144 outputs under the id, 13 KAS a copy; review IR10-1); `library copy` writes
    more, and `library create` writes three more of each script a ticket or a statement behind a reserve runs, and of
    `KpfBiOut`, after the genesis (`docs/DESIGN-SORT-LIVE.md` 12.7). The 171-byte family's move changed none of it:
    a library is its genesis, and one without the 57 would be another library. No command spends them.
  - The default library (the 75 alone, with `KpfObject`, `KpfFeePool` and `KpfPriceNote` the objects' own scripts)
    was the 171-byte family's: `library create` with no form is refused.
- **`artifacts/`**: what each script compiles to, with `manifest.json` (a script's source, its hash,
  its length) and `SHA256SUMS`. The engine and the tool read these, never a source. They are generated:
  `cargo run -p kpf-artifacts -- write` after any change, `-- check` to see that they match. The 19
  of both margins in the position have theirs in `artifacts/bilateral/`, the 28 of a switch a side in
  `artifacts/either/`, the eleven of token collateral in `artifacts/token/`, the 61 scripts of a call in `artifacts/split/` (each names its
  source; a source compiled into several has no artifact under its own name), the committee's four in `artifacts/committee/` and the 171-byte family's 57 in
  `legacy/artifacts/backed/`, each with a manifest and `SHA256SUMS` of its own.
- **The committee: the 4 scripts of `committee/`.** They are in use, and they are to be audited with
  the library: the library's scripts take a price from the committee (`KpfPriceWrite`, `KpfPriceWriteExpiry` and the
  scripts that pay the fees are held to the epoch table's template, its compiled script).
  - `committee/KpfCommittee.sil` holds the stake of the members who sign prices, and writes the epoch
    tables. A roll writes tables that serve the new epoch and the one before it (`[nf - E, nf + E)`).
  - `committee/KpfEpochTable.sil` is one epoch's copy of the member table, which verifies a signed
    price.
  - `committee/KpfExit.sil` is the stake of a member that left or was outbid, on its way out.
  - `committee/KpfCharge.sil` is the charge that a member signed a false price. The stake judge that
    rules on it, `legacy/KpfStake.sil`, stays in `legacy/` with the oracle family's scripts and is
    to be audited with the charge.
- **`legacy/backed/`: the 57 scripts of the 171-byte family**, kept as they were, their artifacts in
  `legacy/artifacts/backed/`. They are in the library's genesis and nothing of the tool reaches them. Audit them only
  as what could spend an object of a live library: a door one of them opens on an object of the live forms is a door
  of the live forms.
- **Not in the library, kept as the forms this one replaced. Do not audit them as current.**
  - `legacy/positions/`: the 26 scripts of the thin position family (one position of two legs at most
    between two parties, an order book of its own). Compiled into a library only with cargo's `legacy`
    feature. They keep their names (`KpfTAdd`, `KpfTSettle`, ...).
  - `legacy/`: the three families before that, each a pair, an order and a pending claim: on price
    evidence (`KpfPair`, `KpfOpen`, `KpfPending`, `KpfLock`), with an oracle's bond and stake
    (`KpfBond`, `KpfStake`, the `*O` scripts), and with a committee (`KpfOpenC`, `KpfPairC`,
    `KpfPendingC`, `KpfCrossC`, `KpfPendingX`). Their artifacts are in `legacy/artifacts/`. The one
    script of them that is in use is `KpfStake`, the judge of the committee's charge.
  - `legacy/KpfResStateShortBilateral.sil` and `legacy/KpfResCallCloseBehind.sil`: the call of a reserve of a
    bilateral registry stated by one party with prices for the whole reserve, and the close of its positions at
    those prices. Replaced by the call by a fact (a reserve is called by the note it cannot pay, its positions
    ended one by one: docs/DESIGN-RESERVE-EITHER-SIDE.md, "The call, written again").
  - `legacy/KpfResTakeHandOver.sil`: the take of a side into a newcomer's reserve at a hand-over or a taking. Retired by
    rebuild D (`docs/DESIGN-RESERVE-SOUND.md`, 4.6): it took a leg into a new reserve at the leg's old entry; a newcomer
    behind a reserve enters by a match.
  - `legacy/KpfResStateBilateral.sil` and `legacy/KpfResVoidWithdrawBilateral.sil`: the statement of a withdrawal
    from a reserve of a bilateral registry, and its void. Out of the library since review T39: a reserve of that
    registry takes no statement, and its owner withdraws at once (`KpfResWithdrawBilateral`).
  - `legacy/stubs/` (`KpfPairStub`, `KpfOpenStub`, `KpfClaimStub`): stand-ins that the tests of the oracle
    family's bond and stake judge use. `legacy/Trivial.sil`: a smoke test of the toolchain. Neither is a script
    of a library.
  - `probes/`: scripts that only measure what the engine does.

## How the scripts fit together

- **An object's script is `KpfObject`**: a position, a reserve, an order, an offered side, a ledger note, a statement. Its script is the
  same few lines for all of them: the library's id and the hash of the object's state. It opens for
  one thing only: an input under the library's id that names it.
- **An operation is a script of the library, spent beside the object and written again.** It reads
  the object's state from what the transaction shows, holds the transaction to the operation's rule,
  and leaves a fee of 0.002 KAS in its own output. `KpfFeeSweep` gathers those fees into `KpfFeePool`
  and `KpfFeePay` pays them to the committee's members.
- **A script holds one call** (`docs/DESIGN-SPLIT.md`): where a file below has several entries or cases, the library
  holds a script of each, named in `crates/kpf-protocol/src/split.rs` and in `docs/spec/forms.md`, "One script a call".
  Its size in "Map" is then of each script, in that order. The file is still what is read and audited: a check is
  written once, and a part does all of its source's.
- **Each side of a position has a birth** (`docs/DESIGN-LAYOUT-W3.md`, "As built, build BIRTH"): 8 bytes a side at
  138..156 of its moving part, where the prices promised were. A match writes each of that side's order's seed (its
  twelfth number, the owner's) and the order's landing, and what rests of the order carries it as its seed; a merge
  takes each side's from the position where that side's time is later; every other script copies both. A ticket's `h`
  binds its side's, and an offered side's note both (`docs/spec/forms.md`). A ticket follows its position through
  everything others do; only the side's own operations end it.
- **A price is read only where one is disputed.** A hand-over and an offer read none. A
  change that needs one is stated with a bond (`KpfBiState`, `KpfBiStateBehind`), stands for a dispute period, and is
  applied (`KpfStmtApply`); a point of it that is disputed is answered with the committee's signed price
  (`KpfPriceCite` shows that a chain block took its price note). A price note carries its band, the least and the
  most price its attest includes; the answers of the live forms judge a price RIGHT within the bounds of every price
  of the band and WRONG beyond them of every one, so no note's writer moves a verdict and no two notes of one time
  disagree; a price between is proved neither way and lapses (`docs/DESIGN-PRICE-BAND.md`).
- The design of the 171-byte family (legacy), section by section: `docs/ARCHITECTURE.md`, written before
  `docs/PRINCIPLES.md`, which holds where they differ. Of both margins in the position:
  `docs/DESIGN-BILATERAL.md` and its steps. Of a switch a side: `docs/DESIGN-RESERVE-EITHER-SIDE.md`.
  The layouts of the states: `docs/spec/forms.md`. A script's rationale: `docs/spec/scripts/<Script>.md`.

## Map

A script's name says what it acts on and what it does: `Kpf<Scope><Verb>[Qualifier]`, the scope one of `Bi` (a
position of two participants: both margins in it, or with `Behind` a side behind its reserve), `Backed` (a position
of the 171-byte family), `Res` (a reserve), `Order`, `Offer`, `Bid`, `Stmt` (a statement of any form), `Price`, `Lib`
and `Fee` (`docs/NAMING-AUDIT.md` 10, with the earlier names).

Every operation has `release` too, which lets `KpfFeeSweep` take the fees a copy gathered. The first sentence of
each row is the first sentence of the script's own header; the bytes are the manifests'.

### Both margins in the position (19)

| Script | Bytes | What it is |
|---|---|---|
| `KpfOrderPlace.sil` | 626 | KpfOrderPlace places an order of a market's one book: a side in the position, or a side behind a reserve of its owner, with a holding fee or without. |
| `KpfOrderMatch.sil` | 2,362 | KpfOrderMatch matches two crossing orders of a market's one book, both of a side in the position, into a bilateral position of one futures leg, with a holding fee or without. |
| `KpfOrderCancel.sil` | 549, 620 | KpfOrderCancel cancels an order of a market's one book (tag 32) of a side in the position. |
| `KpfBiDeposit.sil` | 390 | KpfBiDeposit adds coins to either side's margin of a bilateral position. |
| `KpfBiCloseBoth.sil` | 285 | KpfBiCloseBoth ends a bilateral position as its two users sign. |
| `KpfBiState.sil` | 1,247, 1,012, 1,751, 1,474, 2,183 | KpfBiState states a change of a bilateral position, with a bond: a withdrawal (kind 2), a liquidation (kind 3) or a close (kind 4). A liquidation that names no leg and cuts one is a step (docs/DESIGN-LAYOUT-W3.md, 2): its outputs are held as a part's, the fee and the stater's margin on the cut one entry, the stater's time after t0 + 701. A withdrawal that names leg k at said's 16..24, of a position of two legs or more, is a leg out (docs/DESIGN-LEG-OUT.md): a part whose piece is the whole leg, no piece least, the count one less; through the side's ticket a level that keeps nothing, and the time, take the ticket's leg out, and a close through a ticket is taken of one leg alone. |
| `KpfBiAnswerWithdraw.sil` | 2,456 | KpfBiAnswerWithdraw answers the point 0 of a withdrawal (kind 2) on a bilateral position, the end of the trace; and of a step (kind 3 with a cut): the side below its line, u the least that restores its floor after the fee, the fee the liquidation rate of the cut, 0.0196 KAS at the least and the whole's at the most. Of a leg out (16..24 names leg k of two rows or more: docs/DESIGN-LEG-OUT.md) as a part whose piece is the whole leg, both lines held, the count of the position after one less. |
| `KpfBiAnswerClose.sil` | 2,680 | KpfBiAnswerClose answers the point 0 of a statement that ends a bilateral position: a liquidation (kind 3), stated by the other side's key on a side below its maintenance, for the liquidation fee, or a close (kind 4), stated by the side's own key. It answers no step; a whole liquidation is wrong where a step of any leg would restore, the legs shown and the deepest step worth the most tested (docs/DESIGN-LAYOUT-W3.md, 2.1 and "STEP-LEGS", SL.2). |
| `KpfBiAnswerPrice.sil` | 1,312 | KpfBiAnswerPrice answers a point 2i of a statement on a bilateral position: the price of row i is right when it lies within the position's tolerance g of every price the committee's note for the leg's market at the statement's time includes, and wrong when it lies beyond it of every one. |
| `KpfBiHandOver.sil` | 489 | KpfBiHandOver hands a side of a bilateral position to a newcomer. |
| `KpfBiMerge.sil` | 1,661 | KpfBiMerge makes one bilateral position of two bilateral positions of the same two keys and the same terms. |
| `KpfBiNet.sil` | 2,166 | KpfBiNet nets two legs of one market in a bilateral position. |
| `KpfOfferPlaceBilateral.sil` | 438, 2,453, 1,450, 385, 423 | KpfOfferPlaceBilateral offers a side of a bilateral position for a price. |
| `KpfOfferTakeBilateral.sil` | 830 | KpfOfferTakeBilateral takes a side of a bilateral position that stands offered. |
| `KpfBiAnswerRowHoldingFee.sil` | 1,643 | KpfBiAnswerRowHoldingFee answers a point 2i - 1 of a statement on a bilateral position: row i of the trace follows from row i - 1 and a leg of 129 bytes, a futures leg with a holding fee. |
| `KpfBiAnswerPriceHoldingFee.sil` | 1,313 | KpfBiAnswerPriceHoldingFee answers a point 2i of a statement on a bilateral position whose row i is of a leg of 129 bytes, a futures leg with a holding fee. |
| `KpfBiMergeHoldingFee.sil` | 1,710 | KpfBiMergeHoldingFee makes one bilateral position of two of the same two keys and the same terms where either carries the flag of a holding fee. |
| `KpfBiNetHoldingFee.sil` | 3,718 | KpfBiNetHoldingFee nets two legs of one market in a bilateral position that carries the flag of a holding fee. |
| `KpfBiOut.sil` | 2,171 | KpfBiOut takes a participant out of the middle of two bilateral positions of one market. It is long in one and short in the other, against two other participants, who face each other after it; no price is read, each stayer's new counterparty holds at least what the middle held against it (the pot rule), and the middle signs the whole (`docs/DESIGN-SORT-LIVE.md`, 12.2 and "As built, S1"). |

### A switch a side (28)

| Script | Bytes | What it is |
|---|---|---|
| `KpfResOpenBilateral.sil` | 592 | KpfResOpenBilateral opens a reserve through an anchor of a bilateral registry. |
| `KpfResTakeLeg.sil` | 2,408 | KpfResTakeLeg puts the leg of a new position, with a holding fee or without, into the ledger of the reserve behind one of its sides. |
| `KpfOrderMatchBehind.sil` | 2,811 | KpfOrderMatchBehind matches two crossing orders of a market's one book (tag 32) into a position of one futures leg in which a side, or both, is behind a reserve, with a holding fee or without. |
| `KpfOrderEndBehind.sil` | 723, 731 | KpfOrderEndBehind ends an order that names a reserve, firm: its reserve and copies of its match and its take shown, no sooner than its open minute; of a market's book, and of a series'. |
| `KpfBiStateBehind.sil` | 1,845, 1,517, 2,257, 1,950 | KpfBiStateBehind states a change of a position of 249 bytes, a side or both behind a reserve, with a bond: a mark (kind 2, a withdrawal of the whole), a liquidation (kind 3) or a close (kind 4). A mark is of one leg, its one output flag 3; a part is a mark that cuts the leg, written in row 1's second chain, no leg shown (docs/DESIGN-LAYOUT-W3.md, 3.1); anyone states a part or a close through the side's exit note, a side behind taking the ticket's fee only so (4.1); anyone's close where the side said is behind a called reserve, shown and written again. A step is a liquidation that cuts the leg, of the side in the position by the key of the side behind, written as a part (docs/DESIGN-LAYOUT-W3.md, 2). |
| `KpfBiAnswerCloseBehind.sil` | 2,270 | KpfBiAnswerCloseBehind answers the point 0 of a statement that ends a position of 249 bytes, a side or both behind a reserve; a close of a side behind whoever states it. It answers no step; a whole liquidation is wrong where a step of the leg would restore (docs/DESIGN-LAYOUT-W3.md, 2.1). |
| `KpfBiAnswerPriceBehind.sil` | 1,312 | KpfBiAnswerPriceBehind answers a point 2i of a statement on a position of 249 bytes, a side or both behind a reserve. |
| `KpfResApplyLeftBilateral.sil` | 2,386, 1,169 | KpfResApplyLeftBilateral applies a note of a position of 249 bytes to the reserve behind one of its sides; its leg's floor is paid at once, and a note it cannot pay from what it holds free of its floors and its claims calls it. |
| `KpfResWithdrawBilateral.sil` | 985, 471 | KpfResWithdrawBilateral pays coins of a reserve of a bilateral registry to its owner, at once and by no statement, while it owes nothing; `back` uncalls a called reserve that holds what its claims ask and its floors. |
| `KpfBiDepositBehind.sil` | 422 | KpfBiDepositBehind adds coins to the margin of a side in the position of a position of 249 bytes. |
| `KpfBiCloseBothBehind.sil` | 542 | KpfBiCloseBothBehind ends a position of 249 bytes as its two sides sign. |
| `KpfBiStateLegsBehind.sil` | 1,969, 1,521, 2,821 | KpfBiStateLegsBehind states a change of a position of 249 bytes of several legs, a side or both behind a reserve, with a bond: a mark (kind 2), a liquidation (kind 3) or a close (kind 4). A mark is of one side behind and the other in the position, of two to four legs, a row a leg, its one output flag 3; a part cuts leg k, written in row k's second chain (docs/DESIGN-LAYOUT-W3.md, 3.1 and 3.3); a leg out (16..24 names leg k: docs/DESIGN-LEG-OUT.md) takes it out whole, no piece least, the count one less and, of one leg left, the fixed part without the mark of several legs; a liquidation that names no leg and cuts leg k is a step of the side in the position by the key of the side behind, written as its part, any fee, no piece least, the stater's time t0 + 701 ("STEP-LEGS", SL.1); anyone states a part of leg k, or its leg out where a level that keeps nothing or the time fires, through the side's exit note, a side behind taking the ticket's fee only so (4.1); a close through it only where no leg out is built (both sides behind, five or six legs); with both sides behind it states no mark (not built: the founder's decision 5). |
| `KpfBiAnswerCloseLegsBehind.sil` | 3,004 | KpfBiAnswerCloseLegsBehind answers the point 0 of a statement that ends a position of 249 bytes of several legs, a side or both behind a reserve; a close of a side behind whoever states it. It answers no step; a whole liquidation of two to four legs, no two of one market, is wrong where a step of any leg would restore, the legs shown (docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.2). |
| `KpfBiAnswerPriceLegsBehind.sil` | 1,320 | KpfBiAnswerPriceLegsBehind answers a point 2i of a statement on a position of 249 bytes of several legs, a side or both behind a reserve. |
| `KpfBiCloseBothLegsBehind.sil` | 550 | KpfBiCloseBothLegsBehind ends a position of 249 bytes of several legs as its two sides sign. |
| `KpfResApplyLeftManyBilateral.sil` | 2,775, 4,227 | KpfResApplyLeftManyBilateral applies a note of several legs of a position of 249 bytes to the reserve behind one of its sides. |
| `KpfBiMergeBehind.sil` | 2,712 | KpfBiMergeBehind makes one position of two positions of 249 bytes of the same two keys, the same two reserves and the same terms, each shown by all its legs. It joins no two legs of one market and one direction; with both sides behind, both sign (docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.3 and SL.4). |
| `KpfBiNetBehind.sil` | 1,722 | KpfBiNetBehind sets off two legs of opposite directions of one market in a position of 249 bytes of several legs, a side or both behind a reserve. |
| `KpfBiAnswerPriceHoldingFeeBehind.sil` | 1,338 | KpfBiAnswerPriceHoldingFeeBehind answers a point 2i of a statement on a position of 249 bytes, a side or both behind a reserve, whose row i is of a leg of 129 bytes, a futures leg with a holding fee. |
| `KpfResApplyLeftFeeBilateral.sil` | 2,526, 4,904 | KpfResApplyLeftFeeBilateral applies a note of a position of 249 bytes with a holding fee to the reserve behind one of its sides. |
| `KpfBiMergeHoldingFeeBehind.sil` | 2,834 | KpfBiMergeHoldingFeeBehind is KpfBiMergeBehind of positions of 249 bytes where either carries the flag of a holding fee: two positions of the same two keys, the same two reserves and the same terms made one, their legs side by side, each leg keeping its fee and its clock. It joins no two legs of one market and one direction (docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.4). |
| `KpfBiNetHoldingFeeBehind.sil` | 2,672 | KpfBiNetHoldingFeeBehind is KpfBiNetBehind of a position of 249 bytes under the flag of a holding fee: two legs of opposite directions are set off by the smaller's size, each piece at its entry with its fee and clock, and the fees of the units that cancel are paid at the net as KpfBiNetHoldingFee pays them. |
| `KpfBiHandOverBehind.sil` | 1,648 | KpfBiHandOverBehind hands a side of a position of 249 bytes to a newcomer in the position, the leaver in the position or behind a reserve of its own. |
| `KpfOfferTakeBehind.sil` | 1,900 | KpfOfferTakeBehind takes a side of a position of 249 bytes that stands offered, the leaver in the position or behind a reserve of its own, the newcomer in the position; the side that stays signs where the side's backing changes. |
| `KpfResCallPayBilateral.sil` | 1,840 | KpfResCallPayBilateral pays a claim of a called reserve of a bilateral registry its part as due: what it asks where it is counted whole, else the same multiple of its floor as every other claim not counted whole, never more than it asks, never first come; the last claim paid or ended ends the call. |
| `KpfBiAnswerWithdrawBehind.sil` | 2,582 | KpfBiAnswerWithdrawBehind answers the point 0 of a mark (kind 2, a withdrawal of the whole) or of a step (kind 3 with a cut: docs/DESIGN-LAYOUT-W3.md, 2) on a position of 249 bytes, one side in the position and the other behind its reserve, or both behind their own reserves (then the side said is behind, takes nothing out, and nothing moves in the position: the apply moves the gain between the reserves). Of a part, the cut is read from `said` and the rows (one a leg), the floor on the notional that stays (docs/DESIGN-LAYOUT-W3.md, 3.1); of a leg out (16..24 names leg k of two rows or more: docs/DESIGN-LEG-OUT.md), the piece the whole leg, the count one less, and of one leg left the fixed part without the mark of several legs. |
| `KpfResSettleBilateral.sil` | 1,736 | KpfResSettleBilateral writes the receiving reserve of a mark (kind 2) on a position of 249 bytes whose both sides are behind their own reserves. It acts beside KpfBiApplyWithdrawBehind, deciding by the state that script writes, never by an output's value (docs/DESIGN-MARK-LIVE.md, "As built, step 3: both sides behind"); of a part, the piece out of it as out of the paying one; of a ticket's part of its side, the fee out of it (docs/DESIGN-LAYOUT-W3.md, 4.1). |
| `KpfBiApplyWithdrawBehind.sil` | 3,322 | KpfBiApplyWithdrawBehind applies a mark (kind 2) that stood on a position of 249 bytes, one side behind its reserve, with that reserve in one transaction, or gives the position back. The leg's new entry goes in the position and in the reserve's row together, the reserve paying only from free coins; given back, the stater's time is written where the statement wrote it (none for a stranger's: docs/DESIGN-LAYOUT-W3.md, 2.3); one grid step after it could first be applied, anyone gives it back, paid from the stater's bond. A statement whose first entry is not flag 3 is neither applied nor given back. Where both sides are behind, KpfResSettleBilateral, whose address it holds, writes the receiving reserve beside it. Of a part, the piece leaves the reserve as a payer takes a leg out at the new entry; of a ticket's part of the reserve's side, the fee is paid out of it. |
| `KpfBiGiveBackBehind.sil` | 809 | KpfBiGiveBackBehind gives back the position of a mark that stood a grid step past its first time, of one leg, of several or of an option, for 0.1 KAS of its bond. |
| `KpfBiApplyWithdrawLegsBehind.sil` | 4,915, 7,573 | KpfBiApplyWithdrawLegsBehind applies a mark (kind 2), or a step (kind 3 with a cut, as a part of the side in the position, the fee to the stater with its bond: docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS"), that stood on a position of 249 bytes of two to four legs, one side behind its reserve and the other in the position, with that reserve in one transaction, or gives the position back. Each leg is held to its own row of the reserve, its market's (one leg a market), and entered again at its row's price there and in the position together; the reserve pays only from free coins, the same relative move kept free for every other row it keeps (docs/DESIGN-LAYOUT-W3.md, 3.3); of a part, the piece of leg k leaves its row as a payer takes a leg out; of a leg out (docs/DESIGN-LEG-OUT.md), all of leg k leaves its row so, and the second chain passes the leg by; of a ticket's part or leg out of the reserve's side, the fee is paid out of it; given back as `KpfBiApplyWithdrawBehind` gives back, and by `back` one grid step after it could first be applied. |

### Token collateral on the form of both margins (5)

Step T1 of `docs/DESIGN-TOKEN-LIVE.md` ("As built, T1"): a token leg as one side's margin, counted for standing and
never for a coin out, paid in kind at the end; pinned in `artifacts/token/` so that no built script's pinned bytes move.

| Script | Bytes | What it is |
|---|---|---|
| `KpfBiDepositToken.sil` | 1,160 | KpfBiDepositToken lets tokens enter a position of both margins as one side's margin: both sides sign, the token leg goes last with the fixed part marked, and a vault is born that owns the tokens. |
| `KpfBiStateToken.sil` | 1,813 | KpfBiStateToken states the end of a position with a token leg (a liquidation, a close, an exit's close), its outputs ending with the vault note in its form, its bond counting a fifth of what the token counts at its cap. |
| `KpfBiAnswerCloseToken.sil` | 2,418 | KpfBiAnswerCloseToken answers the point 0 of such an end: the token counted in its side's standing, its side's coins first, then the least units that pay what it owes beyond them to the other side's key, the rest back. |
| `KpfBiAnswerPriceToken.sil` | 1,484 | KpfBiAnswerPriceToken answers each price of a token position (a futures leg's or the token's, held to its cap, a price of 0 in a close by a side's key right with no citation) and the token row. |
| `KpfBiPayVaultNote.sil` | 819 | KpfBiPayVaultNote pays a vault note of the live forms: its units to the other side's key, the rest to the token side's key; the vault ends. |

### Token collateral on the 249 form (3)

Step T2 of `docs/DESIGN-TOKEN-LIVE.md` ("As built, T2"): the token the margin of the side in the position, the other
side behind its reserve, which holds no token; T1's price answer and payment serve it. Pinned beside T1's five.

| Script | Bytes | What it is |
|---|---|---|
| `KpfBiDepositTokenBehind.sil` | 1,237 | KpfBiDepositTokenBehind lets tokens enter a position of 249 bytes as the margin of its side in the position: both keys sign (the side behind's its reserve owner's), no reserve is spent, the token leg goes last with the fixed part marked, and a vault is born that owns the tokens. |
| `KpfBiStateTokenBehind.sil` | 1,656 | KpfBiStateTokenBehind states the end of such a position (a liquidation of the side in the position, a close by a side's key, anyone's close of the side behind a called reserve shown): the note of the side behind first, its root the other legs', a payment to the side in the position, the vault note last; its bond `KpfBiStateLegsBehind`'s and a fifth of what the token counts at its cap. |
| `KpfBiAnswerCloseTokenBehind.sil` | 2,167 | KpfBiAnswerCloseTokenBehind answers the point 0 of such an end: the token counted in the standing and the fee of the side in the position, its coins into the note of the side behind, the least units that pay what it owes beyond them to the key of the side behind, the rest back. |

### A withdrawal of a token position of both margins (2)

Step T3.1 of `docs/DESIGN-TOKEN-LIVE.md` ("T3 design" and "As built, T3"): kind 2 of a token position of 183 bytes, a
withdrawal that is the mark of this form, a part of a futures leg, or the token leg leaving; T1's price answer, the row
answer and `KpfStmtApply` serve it. Pinned beside the eight.

| Script | Bytes | What it is |
|---|---|---|
| `KpfBiStateTokenWithdraw.sil` | 1,623 | KpfBiStateTokenWithdraw states a withdrawal of a position of both margins with a token leg, by the side's own key: every leg entered again at its row's price, the gain moved to A's margin, the amount out; or a part of a futures leg; or the token leg leaving (the token side's, its tokens paid back by a vault note, the plain position after). Its outputs are held to what the end computes; its bond counts a fifth of what the token counts at its cap. |
| `KpfBiAnswerWithdrawToken.sil` | 1,813 | KpfBiAnswerWithdrawToken answers the point 0 of such a withdrawal: the side keeps its floor in coins, no token counted (whole where the token leaves), and neither side is left below its line, a token side's tokens counted in its standing where they stay. |

### A hand-over of a token position of the 249 form (1)

Step T3.3 of `docs/DESIGN-TOKEN-LIVE.md` ("As built, T3"). On the form of both margins `KpfBiHandOver` takes a token
position as built.

| Script | Bytes | What it is |
|---|---|---|
| `KpfBiHandOverTokenBehind.sil` | 601 | KpfBiHandOverTokenBehind hands the side in the position of a token position of 249 bytes, the token's side, to a newcomer in the position, the leaver's key and the newcomer's signing: the key and the side's time written, the rest as it was; the side goes with its tokens. |

### Options on the form of both margins (7)

Step O1 of `docs/DESIGN-OPTIONS.md` ("As built, O1"): a series' book, an option position of 183 bytes (its fixed part
marked with the tag 38 and the bond's base), its statement, answers and the companion that computes the risk number R,
of one option leg. Pinned in `artifacts/option/`; the library of the live forms holds them after the token scripts (74).

| Script | Bytes | What it is |
|---|---|---|
| `KpfOrderMatchOption.sil` | 2,653 | KpfOrderMatchOption matches two crossing orders of a series' book into a position of both margins with one option leg. |
| `KpfBiStateOption.sil` | 1,748, 1,030, 2,291 | KpfBiStateOption states a change of a position of both margins with an option leg, with a bond: a withdrawal (kind 2), a liquidation (kind 3) or a close (kind 4). |
| `KpfBiAnswerRowOption.sil` | 1,865 | KpfBiAnswerRowOption answers a point 2i - 1 of a statement on a position of both margins with an option leg, where row i is of an option leg of 138 bytes (and of the 249 form's, step O3a). |
| `KpfBiAnswerPriceOption.sil` | 1,761 | KpfBiAnswerPriceOption answers a point 2i of a statement on a position of both margins with an option leg: the price of row i, of a futures leg of 111 bytes or an option leg of 138. |
| `KpfBiRiskOption.sil` | 2,377, 3,719, 4,549, 12,821 | KpfBiRiskOption computes the risk number R of each side of a position of both margins with an option leg, at the price of a statement's row, for the ends that answer it; it takes the 249 form too (step O3a). |
| `KpfBiAnswerCloseOption.sil` | 1,921 | KpfBiAnswerCloseOption answers the point 0 of a statement that ends a position of both margins with an option leg: a liquidation (kind 3) or a close (kind 4), as KpfBiAnswerClose answers it. |
| `KpfBiAnswerWithdrawOption.sil` | 2,463 | KpfBiAnswerWithdrawOption answers the point 0 of a withdrawal (kind 2) or a step (kind 3 with a cut) on a position of both margins with an option leg, as KpfBiAnswerWithdraw answers it. |

### Merges of options and their several legs (4)

Step O2 of `docs/DESIGN-OPTIONS.md` ("As built, O2"): a position of options merged with a futures position or another
of options, of two to five legs, its end answered beside the companion of several legs, and an option ended and settled
at its day note's price dropped. Pinned in `artifacts/option2/`; the library of the live forms holds them after the seven
(78). `KpfBiAnswerWithdrawOptionLegs` is `KpfBiAnswerWithdrawOption.sil` compiled with the address of
`KpfBiRiskOptionLegs`.

| Script | Bytes | What it is |
|---|---|---|
| `KpfBiMergeOption.sil` | 2,482, 1,166 | KpfBiMergeOption makes one position of options of two positions of both margins of the same two keys and the same terms, one of them at least a position of options; its `drop` takes an ended option entered again at its day note's price out of a position. |
| `KpfBiRiskOptionLegs.sil` | 10,741, 14,275, 20,080, 48,857 | KpfBiRiskOptionLegs computes the risk number R of each side of a position of both margins with option legs, of two legs or more, at the prices of a statement's rows, for the ends that answer it. |
| `KpfBiAnswerCloseOptionLegs.sil` | 1,907 | KpfBiAnswerCloseOptionLegs answers the point 0 of a statement that ends a position of both margins with option legs, of two legs or more: a liquidation (kind 3) or a close (kind 4). |
| `KpfBiAnswerWithdrawOptionLegs` (of `KpfBiAnswerWithdrawOption.sil`) | 2,463 | The withdrawal's end of several legs: KpfBiAnswerWithdrawOption beside a copy of KpfBiRiskOptionLegs. |

### Options with one side behind its reserve (7)

Steps O3a and O3b of `docs/DESIGN-OPTIONS.md` ("As built, O3a", "As built, O3b"): a position of 249 bytes with one
option leg. O3a: its holder behind its own reserve (not spent: it owes nothing and risks nothing) and its writer in the
position; the payoff into the reserve by a note of no legs. O3b: its writer behind its own reserve, which takes the
series' row (a written call short at K, a put long at K, the premium in, its floor at K and the premium of a call), the
holder in the position marking its gain out of the reserve, an end's note asking the reserve the payoff. O1's row, price
and companion scripts take its 249 bytes. Pinned in `artifacts/option3/`; the library of the live forms holds the four
after the four of O2 and the three after them (86, 9 KAS a copy).

| Script | Bytes | What it is |
|---|---|---|
| `KpfOrderMatchBehindOption.sil` | 2,621, 2,767 | KpfOrderMatchBehindOption matches two orders of a series' book into a position of 249 bytes with one option leg, one side behind its reserve: the holder's (`match`) or the writer's, beside KpfResTakeOption (`write`). |
| `KpfOrderEndHeldOption.sil` | 438 | KpfOrderEndHeldOption ends a holder's order of a series' book that names its reserve, by its owner at any time, by anyone from its expiry. |
| `KpfBiStateOptionBehind.sil` | 2,105, 1,500, 1,319, 1,514 | KpfBiStateOptionBehind states a change of that position: of the holder behind, the writer's withdrawal, its liquidation or step, a close; of the writer behind, the holder's mark and a close, a called reserve's by anyone. |
| `KpfBiAnswerCloseOptionBehind.sil` | 1,831 | KpfBiAnswerCloseOptionBehind answers the point 0 of its end beside KpfBiRiskOption: the note to the reserve behind and the due of the side in the position. |
| `KpfBiAnswerWithdrawOptionBehind.sil` | 2,484 | KpfBiAnswerWithdrawOptionBehind answers the point 0 of the writer's withdrawal or step, or of the holder's mark, beside KpfBiRiskOption. |
| `KpfResTakeOption.sil` | 2,165 | KpfResTakeOption puts an option that side B writes into the ledger of the reserve behind B: the series' row, the gate and the floor, the premium in. |
| `KpfBiApplyWithdrawOptionBehind.sil` | 2,481 | KpfBiApplyWithdrawOptionBehind applies the holder's mark that stood, with the writer's reserve, or gives the position back. |
| `KpfResApplyLeftOptionBilateral.sil` | 2,209 | KpfResApplyLeftOptionBilateral applies the note of a written option to the writer's reserve: the option out of its row, its floor at once, the rest whole or a claim. |

### The committee's silence (4)

`docs/DESIGN-SILENCE.md` ("As built"): a side's statement of no price (kind 6) on a position of any family of the live
forms, its fallback close computed when stated and applied by `KpfStmtApply` once it is Q old (a day at the least), and
its answer by a price. Pinned in `artifacts/silence/`; the library of the live forms holds the four after the three of
O3b (90, 9 KAS a copy). `KpfStmtVoid` voids a late one as a side's own late statement.

| Script | Bytes | What it is |
|---|---|---|
| `KpfBiStateNoPrice.sil` | 1,699, 4,085 | KpfBiStateNoPrice states that no price of one leg's market came since its time, on a position of both margins of futures, a token leg or options; its outputs the fallback close. |
| `KpfBiStateNoPriceBehind.sil` | 1,833, 3,244 | KpfBiStateNoPriceBehind is the same on 249 bytes of futures or a token leg, a side or both behind: the note of a side behind first. |
| `KpfBiStateNoPriceOptionBehind.sil` | 1,264 | KpfBiStateNoPriceOptionBehind is the same of one option leg, the holder or the writer behind: the option unwound. |
| `KpfBiAnswerNoPrice.sil` | 949 | KpfBiAnswerNoPrice ends a statement of no price by a citation or a day note of a time at or after its t0: half the bond to whoever answers within 1,800 DAA of t0, else 0.1 KAS and the rest back. |

### The hold of a statement that stands again (1, and the committee's record)

`docs/DESIGN-STAKE-CAP.md` ("As built"): a statement that stands again (a point of it answered RIGHT, or a late dispute
dismissed) is applied a dispute period after it stood again and is not disputed again; anyone freezes it in that period
with a bond F, a record of an emptied member of the committee voids it, and with none it thaws after thirty days. An
answer RIGHT pays whoever answered 0.1 KAS and keeps the rest of the disputer's bond, shared at the apply or given at a
void. Pinned in `artifacts/hold/` with the record's script; the library of the live forms holds `KpfStmtHold` after the
four of the silence (91, 9 KAS a copy). The record is the committee's (`committee/KpfStruck.sil`), written by every slash
of the committee of `committee create --struck` (`docs/DESIGN-PQ.md` 3.7): `KpfCommitteeStruck`, its `KpfExitStruck`, its
`KpfChargeStruck` and the seal of a charge, `KpfChargeSeal`, pinned in `artifacts/committee-struck/`; its day tables and
notes are the day family's.

| Script | Bytes | What it is |
|---|---|---|
| `KpfStmtHold.sil` | 1,812 | KpfStmtHold holds a statement that stands again until the committee's judge can speak: freeze with F, void beside a record of an emptied member, thaw after thirty days. |
| `committee/KpfStruck.sil` | 225 | KpfStruck is the committee's record that a member's price of a market was false from a time until a later one; read and copied as a day note. |
| `committee/KpfCommitteeStruck.sil` | 15,172 | KpfCommitteeStruck is a committee that writes day tables, and a record of every refuted price; a refuted charge ends the membership, whatever other charges are open. |
| `committee/KpfExitStruck.sil` | 3,548 | KpfExitStruck is what is left of a stake of it once the membership ended, 1 KAS at the least, chargeable until its release. |
| `committee/KpfChargeStruck.sil` | 1,870 | KpfChargeStruck is a charge of it: KpfCharge whose contest brings at least the stake charged, and 0.5 KAS in its dispute. |
| `committee/KpfChargeSeal.sil` | 210 | KpfChargeSeal is the committee's seal of a charge: the proof that the committee wrote it, and the record's coin. |

### The 171-byte family, side B always behind a reserve: in `legacy/backed/` (57)

| Script | Bytes | What it is |
|---|---|---|
| `KpfBackedAnswerMark.sil` | 2,573 | KpfBackedAnswerMark answers the point 0 of a mark, a gain withdrawn from a leg that stays. |
| `KpfBackedAnswerOpenLeg.sil` | 2,069 | KpfBackedAnswerOpenLeg answers point 0 of the opening of a leg, the end of the statement that KpfBackedOpenLeg writes. |
| `KpfBackedAnswerRow.sil` | 8,139 | KpfBackedAnswerRow answers a point 2i - 1 of a dispute on a statement of a reserve-backed position. |
| `KpfBackedAnswerSplit.sil` | 2,716 | KpfBackedAnswerSplit answers the point 0 of a split, one reserve-backed position made two. |
| `KpfBackedAnswerTokenOut.sil` | 3,847 | KpfBackedAnswerTokenOut answers the point 0 of a statement that a token leg leaves a reserve-backed position, and ends a sale that nobody applied. |
| `KpfBackedAnswerWithdrawClose.sil` | 5,871 | KpfBackedAnswerWithdrawClose answers the point 0 of a dispute on a statement of a reserve-backed position. |
| `KpfBackedCancelLeg.sil` | 964 | KpfBackedCancelLeg undoes the opening of a leg that ended. |
| `KpfBackedCloseEmpty.sil` | 505 | KpfBackedCloseEmpty ends a reserve-backed position that has no leg. |
| `KpfBackedDepositToken.sil` | 1,466 | KpfBackedDepositToken lets tokens enter a reserve-backed position as margin. |
| `KpfBackedExpireLeg.sil` | 5,177 | KpfBackedExpireLeg ends an option leg of a reserve-backed position at its expiry's price. |
| `KpfBackedHandOver.sil` | 614 | KpfBackedHandOver hands a reserve-backed position to another key. |
| `KpfBackedMerge.sil` | 1,625 | KpfBackedMerge makes one reserve-backed position of two reserve-backed positions of one side A under one reserve. |
| `KpfBackedNet.sil` | 2,400 | KpfBackedNet makes two futures legs of a reserve-backed position one. |
| `KpfBackedOpen.sil` | 697 | KpfBackedOpen opens a reserve-backed position through an anchor of the registry. |
| `KpfBackedOpenLeg.sil` | 3,355 | KpfBackedOpenLeg states the opening of a leg into a reserve-backed position, a statement of kind 10. |
| `KpfBackedOpenLegOption.sil` | 4,434 | KpfBackedOpenLegOption states the opening of a leg with an expiry, an option leg, in a reserve-backed position. |
| `KpfBackedPayOwed.sil` | 1,154 | KpfBackedPayOwed pays what a reserve-backed position owes its reserve, and applies that payment to the reserve. |
| `KpfBackedPayVaultNote.sil` | 955 | KpfBackedPayVaultNote pays a vault note. |
| `KpfBidCancel.sil` | 571 | KpfBidCancel withdraws a bid. |
| `KpfBidHit.sil` | 1,839 | KpfBidHit fills a bid with a whole position of one futures leg. |
| `KpfBidHitOffered.sil` | 2,181 | KpfBidHitOffered fills a bid with a position that stands offered, as side A signs. |
| `KpfBidHitPart.sil` | 2,065 | KpfBidHitPart fills a bid with part of a position of one futures leg: whole units, and fewer than all. |
| `KpfBidMatch.sil` | 2,115 | KpfBidMatch fills a bid with a position that stands offered. |
| `KpfBidMatchPart.sil` | 2,440 | KpfBidMatchPart fills what a bid still takes with a part of a position that stands offered, where the position has more units than that. |
| `KpfBidPlace.sil` | 767 | KpfBidPlace opens a bid as an object: coins that wait for a position. |
| `KpfOfferCancel.sil` | 433 | KpfOfferCancel ends an offer. |
| `KpfOfferPlace.sil` | 745 | KpfOfferPlace offers a reserve-backed position for a price. |
| `KpfOfferTake.sil` | 816 | KpfOfferTake takes a position that stands offered. |
| `KpfOfferTakePart.sil` | 1,451 | KpfOfferTakePart takes part of a position that stands offered: whole units of a position of one futures leg. |
| `KpfResAnswerCall.sil` | 1,963 | KpfResAnswerCall answers point 0 of a call. |
| `KpfResAnswerPrice.sil` | 2,367 | KpfResAnswerPrice answers a point 5 to 100 of a withdrawal's or a call's trace. |
| `KpfResAnswerRow.sil` | 2,169 | KpfResAnswerRow answers a point 1 to 4 of a withdrawal's or a call's trace. |
| `KpfResAnswerRowOption.sil` | 6,974 | KpfResAnswerRowOption answers the point of an option row of a withdrawal's or a call's trace, a point 100 and k (docs/ARCHITECTURE.md, 17.8j, 6). |
| `KpfResAnswerWithdraw.sil` | 1,891 | KpfResAnswerWithdraw answers point 0 of a withdrawal. |
| `KpfResApplyLeft.sil` | 1,892 | KpfResApplyLeft applies the ledger note that one leg left a reserve-backed position to the reserve that backs it. |
| `KpfResApplyLeftCalled.sil` | 2,185 | KpfResApplyLeftCalled applies the ledger note that one leg left a reserve-backed position to a called reserve. |
| `KpfResApplyLeftMany.sil` | 5,369 | KpfResApplyLeftMany applies the ledger note that two to six legs left a reserve-backed position to the reserve that backs it. |
| `KpfResApplyLeftManyCalled.sil` | 6,076 | KpfResApplyLeftManyCalled applies the ledger note that two to six legs left a reserve-backed position to a called reserve. |
| `KpfResApplyLeftManyOption.sil` | 12,780 | KpfResApplyLeftManyOption applies the ledger note that two to six legs left a reserve-backed position, some of them option legs, to the reserve that backs it. |
| `KpfResApplyLeftManyOptionCalled.sil` | 13,487 | KpfResApplyLeftManyOptionCalled applies the ledger note that two to six legs left a reserve-backed position, some of them option legs, to a called reserve. |
| `KpfResApplyLeftOption.sil` | 2,761 | KpfResApplyLeftOption applies the ledger note that one option leg left a reserve-backed position to the reserve that backs it. |
| `KpfResApplyLeftOptionCalled.sil` | 3,055 | KpfResApplyLeftOptionCalled applies the ledger note that one option leg left a reserve-backed position to a called reserve. |
| `KpfResApplyMark.sil` | 1,216 | KpfResApplyMark applies the ledger note that a leg of a reserve-backed position was marked, to its reserve. |
| `KpfResApplyMarkCalled.sil` | 1,467 | KpfResApplyMarkCalled applies the ledger note that a leg of a reserve-backed position was marked, to a called reserve. |
| `KpfResCallClose.sil` | 7,665 | KpfResCallClose closes one reserve-backed position of a called reserve. |
| `KpfResCallCloseOneLeg.sil` | 3,045 | KpfResCallCloseOneLeg closes one reserve-backed position of one leg of a called reserve. |
| `KpfResCallPay.sil` | 2,461 | KpfResCallPay pays what a called reserve owes, and ends its call. |
| `KpfResCallVoidOpenLeg.sil` | 1,051 | KpfResCallVoidOpenLeg ends an opening that landed at or after a call's time. |
| `KpfResOpen.sil` | 801 | KpfResOpen opens a reserve through an anchor of the registry. |
| `KpfResPayIou.sil` | 1,070 | KpfResPayIou pays an IOU, as far as the reserve holds. |
| `KpfResPutRowOption.sil` | 6,577 | KpfResPutRowOption puts an option row into a reserve's ledger. |
| `KpfResRemoveRowOption.sil` | 3,131 | KpfResRemoveRowOption takes an option row, or an expiry's leaf, out of a reserve's ledger. |
| `KpfResVoidLeft.sil` | 2,244 | KpfResVoidLeft spends a ledger note of legs that no script applies, because one of its legs is no leg of the reserve's ledger. |
| `KpfResVoidLeftOption.sil` | 4,169 | KpfResVoidLeftOption spends a ledger note of legs that no script applies, because one of its option legs is no leg of the reserve's tree of option rows. |
| `KpfResVoidWithdrawByNote.sil` | 1,742 | KpfResVoidWithdrawByNote ends a stated withdrawal by a ledger note to its reserve that landed before the statement and is not applied. |
| `KpfResVoidWithdrawByOpenLeg.sil` | 1,181 | KpfResVoidWithdrawByOpenLeg ends a stated withdrawal by an opening of a leg of its reserve that ended and is not undone (docs/ARCHITECTURE.md, 14.4). |
| `KpfResWriteExpiry.sil` | 3,838 | KpfResWriteExpiry writes a reserve's price of an expiry into its ledger, once. |

### Of no one family (21)

| Script | Bytes | What it is |
|---|---|---|
| `KpfBackedDeposit.sil` | 456 | KpfBackedDeposit adds coins to an object: to a reserve-backed position's margin, or to what a reserve holds (of the 249 form, its owner's addition to a reserve of a bilateral registry). |
| `KpfFeePay.sil` | 1,415 | KpfFeePay pays the library's fee pool to the members of its committee, each by its weight. |
| `KpfFeePool.sil` | 137 | KpfFeePool is where a library's oracle fees gather. |
| `KpfFeeSweep.sil` | 272 | KpfFeeSweep moves what gathered in a copy of a script of the library to the library's fee pool. |
| `KpfLibCopy.sil` | 802 | KpfLibCopy writes more copies of a script of the library. |
| `KpfObject.sil` | 155 | KpfObject is the one script of every object of the thin family. |
| `KpfPriceCite.sil` | 2,033 | KpfPriceCite holds that a chain block accepted a price note, within the finality depth. |
| `KpfPriceNote.sil` | 122 | KpfPriceNote is a price the committee signed, written once and cited by anyone; its state holds the band of the prices its attest included. |
| `KpfPriceWrite.sil` | 930 | KpfPriceWrite writes the committee's price once, for everyone to cite, with the band that holds every price its attest includes. |
| `KpfPriceWriteExpiry.sil` | 560 | KpfPriceWriteExpiry writes the committee's price of an expiry as a price note that stays, under the library's id. |
| `KpfStmtAnswerClose.sil` | 1,746 | KpfStmtAnswerClose answers the point 0 of a partial liquidation (kind 3) and of a leg's close by its party's own statement (kind 4). |
| `KpfStmtAnswerPrice.sil` | 1,430 | KpfStmtAnswerPrice answers a point 2i: the price of row i is right when it is within the position's tolerance g of the committee's price for the leg's market at the statement's time. |
| `KpfStmtAnswerRow.sil` | 1,654 | KpfStmtAnswerRow answers a point 2i - 1: row i of the trace follows from row i - 1 and the leg. |
| `KpfStmtAnswerWithdraw.sil` | 1,316 | KpfStmtAnswerWithdraw answers the point 0 of a withdrawal (kind 2), the end of the trace. |
| `KpfStmtAnswerWithdrawTwoLegs.sil` | 2,059 | KpfStmtAnswerWithdrawTwoLegs answers a withdrawal (kind 1 of KpfStmtState) by the committee's prices. |
| `KpfStmtApply.sil` | 735, 1,025 | KpfStmtApply applies a statement that nobody disputed within the position's dispute period (see KpfStmtState). |
| `KpfStmtDispute.sil` | 813 | KpfStmtDispute lets anyone dispute a statement (KpfStmtState), and lets a dispute that nobody answers lapse. |
| `KpfStmtDisputePoint.sil` | 478, 702, 723 | KpfStmtDisputePoint disputes one point of a statement that is answered a point at a time, and ends a point that nobody answers or that came too late. |
| `KpfStmtState.sil` | 1,293 | KpfStmtState states a change of an object, with a bond. |
| `KpfStmtVoid.sil` | 1,051 | KpfStmtVoid ends a statement (KpfStmtState, KpfBiState) that landed before the time it prices at, or more than its max delay after it. |
| `KpfStmtVoidWrongKind.sil` | 548 | KpfStmtVoidWrongKind ends a withdrawal (kind 1) that is stated on a position. |

## Comments in `.sil`

How a script's comments are written is in [`COMMENTS.md`](COMMENTS.md), and
`python tools/check-sil-comments.py` holds a script to it.
