# Contracts

The covenant scripts of KPF, in SilverScript, and what they compile to.

## What is here, and what to audit

- **The library: 78 of the scripts of `contracts/*.sil`.** This is the family that is built and run (on
  testnet-10 only). 3 of them are the objects' own scripts; the other 75 are the operations, one script
  an operation or a few. A library's genesis writes one output or more for each operation's script under
  one covenant id.
- **`artifacts/`**: what each script compiles to, with `manifest.json` (a script's source, its hash,
  its length) and `SHA256SUMS`. The engine and the tool read these, never a source. They are generated:
  `cargo run -p kpf-artifacts -- write` after any change, `-- check` to see that they match. The
  committee's four have theirs in `artifacts/committee/`, with a manifest and `SHA256SUMS` of their own.
- **The committee: the 4 scripts of `committee/`.** They are in use, and they are to be audited with
  the library: the library's scripts take a price from the committee (`KpfPriceWrite`, `KpfPriceWriteExpiry` and the
  scripts that pay the fees are held to the epoch table's template, its compiled script).
  - `committee/KpfCommittee.sil` holds the stake of the members who sign prices, and writes the epoch
    tables.
  - `committee/KpfEpochTable.sil` is one epoch's copy of the member table, which verifies a signed
    price.
  - `committee/KpfExit.sil` is the stake of a member that left or was outbid, on its way out.
  - `committee/KpfCharge.sil` is the charge that a member signed a false price. The stake judge that
    rules on it, `legacy/KpfStake.sil`, stays in `legacy/` with the oracle family's scripts and is
    to be audited with the charge.
- **Not in the library, kept as the forms this one replaced. Do not audit them as current.**
  - `legacy/positions/`: the 26 scripts of the thin position family (one position of two legs at most
    between two parties, an order book of its own). Compiled into a library only with cargo's `legacy`
    feature. They keep their names (`KpfTAdd`, `KpfTSettle`, ...).
  - `legacy/`: the three families before that, each a pair, an order and a pending claim: on price
    evidence (`KpfPair`, `KpfOpen`, `KpfPending`, `KpfLock`), with an oracle's bond and stake
    (`KpfBond`, `KpfStake`, the `*O` scripts), and with a committee (`KpfOpenC`, `KpfPairC`,
    `KpfPendingC`, `KpfCrossC`, `KpfPendingX`). Their artifacts are in `legacy/artifacts/`. The one
    script of them that is in use is `KpfStake`, the judge of the committee's charge.
  - `probes/`: scripts that only measure what the engine does.

## How the scripts fit together

- **An object's script is `KpfObject`**: a position, a reserve, a bid, an offer, a ledger note, a statement. Its script is the
  same few lines for all of them: the library's id and the hash of the object's state. It opens for
  one thing only: an input under the library's id that names it.
- **An operation is a script of the library, spent beside the object and written again.** It reads
  the object's state from what the transaction shows, holds the transaction to the operation's rule,
  and leaves a fee of 0.002 KAS in its own output. `KpfFeeSweep` gathers those fees into `KpfFeePool`
  and `KpfFeePay` pays them to the committee's members.
- **A price is read only where one is disputed.** A hand-over, an offer and a bid read none. A
  change that needs one is stated with a bond (`KpfStmtState`), stands for a dispute period, and is
  applied (`KpfStmtApply`); a point of it that is disputed is answered with the committee's signed price
  (`KpfPriceCite` shows that a chain block took its price note).
- The design, section by section: `docs/ARCHITECTURE-CLEARING.md`. The layouts of the states:
  `docs/spec/forms.md`. A script's rationale: `docs/spec/scripts/<Script>.md`.

## Map

A script's name says what it acts on and what it does: `Kpf<Scope><Verb>[Qualifier]`, the scope one of `Bi` (a bilateral position), `Backed` (a reserve-backed position), `Res` (a reserve), `Order`, `Offer`, `Bid`, `Stmt` (a statement of any form), `Price`, `Lib` and `Fee` (`docs/NAMING-AUDIT.md` 10, with the earlier names).

The objects' scripts:

| Script | Bytes | What it is |
|---|---|---|
| `KpfFeePool.sil` | 137 | KpfFeePool is where a library's oracle fees gather. |
| `KpfObject.sil` | 204 | KpfObject is the one script of every object of the thin family. |
| `KpfPriceNote.sil` | 122 | KpfPriceNote is a price the committee signed, written once and cited by anyone. |

The operations (`release`, which every one of them has, lets `KpfFeeSweep` take the fees a copy
gathered):

| Script | Bytes | What it is |
|---|---|---|
| `KpfBackedAnswerMark.sil` | 2,573 | KpfBackedAnswerMark answers the point 0 of a mark, a gain withdrawn from a leg that stays. |
| `KpfBackedAnswerOpenLeg.sil` | 2,069 | KpfBackedAnswerOpenLeg answers point 0 of the opening of a leg, the end of the statement that KpfBackedOpenLeg writes. |
| `KpfBackedAnswerRow.sil` | 8,061 | KpfBackedAnswerRow answers a point 2i - 1 of a dispute on a statement of a reserve-backed position. |
| `KpfBackedAnswerSplit.sil` | 2,716 | KpfBackedAnswerSplit answers the point 0 of a split, one reserve-backed position made two. |
| `KpfBackedAnswerTokenOut.sil` | 3,847 | KpfBackedAnswerTokenOut answers the point 0 of a statement that a token leg leaves a reserve-backed position, and ends a sale that nobody applied. |
| `KpfBackedAnswerWithdrawClose.sil` | 5,871 | KpfBackedAnswerWithdrawClose answers the point 0 of a dispute on a statement of a reserve-backed position. |
| `KpfBackedCancelLeg.sil` | 964 | KpfBackedCancelLeg undoes the opening of a leg that ended. |
| `KpfBackedCloseEmpty.sil` | 505 | KpfBackedCloseEmpty ends a reserve-backed position that has no leg. |
| `KpfBackedDeposit.sil` | 630 | KpfBackedDeposit adds coins to an object: to a reserve-backed position's margin, or to what a reserve holds. |
| `KpfBackedDepositToken.sil` | 1,466 | KpfBackedDepositToken lets tokens enter a reserve-backed position as margin. |
| `KpfBackedExpireLeg.sil` | 5,177 | KpfBackedExpireLeg ends an option leg of a reserve-backed position at its expiry's price. |
| `KpfBackedHandOver.sil` | 614 | KpfBackedHandOver hands a reserve-backed position to another key. |
| `KpfBackedMerge.sil` | 1,625 | KpfBackedMerge makes one reserve-backed position of two reserve-backed positions of one user under one reserve. |
| `KpfBackedNet.sil` | 2,190 | KpfBackedNet makes two futures legs of a reserve-backed position one. |
| `KpfBackedOpen.sil` | 684 | KpfBackedOpen opens a reserve-backed position through an anchor of the registry. |
| `KpfBackedOpenLeg.sil` | 3,152 | KpfBackedOpenLeg states the opening of a leg into a reserve-backed position, a statement of kind 10. |
| `KpfBackedOpenLegOption.sil` | 4,421 | KpfBackedOpenLegOption states the opening of a leg with an expiry, an option leg, in a reserve-backed position. |
| `KpfBackedPayOwed.sil` | 1,154 | KpfBackedPayOwed pays what a reserve-backed position owes its reserve, and applies that payment to the reserve. |
| `KpfBackedPayVaultNote.sil` | 955 | KpfBackedPayVaultNote pays a vault note. |
| `KpfBidCancel.sil` | 571 | KpfBidCancel withdraws a bid. |
| `KpfBidHit.sil` | 1,752 | KpfBidHit fills a bid with a whole position of one futures leg. |
| `KpfBidHitOffered.sil` | 2,093 | KpfBidHitOffered fills a bid with a position that stands offered, as its user signs. |
| `KpfBidHitPart.sil` | 1,992 | KpfBidHitPart fills a bid with part of a position of one futures leg: whole units, and fewer than all. |
| `KpfBidMatch.sil` | 2,027 | KpfBidMatch fills a bid with a position that stands offered. |
| `KpfBidMatchPart.sil` | 2,363 | KpfBidMatchPart fills what a bid still takes with a part of a position that stands offered, where the position has more units than that. |
| `KpfBidPlace.sil` | 757 | KpfBidPlace opens a bid as an object: coins that wait for a position. |
| `KpfFeePay.sil` | 2,075 | KpfFeePay pays the library's fee pool to the members of its committee, each by its weight. |
| `KpfFeeSweep.sil` | 386 | KpfFeeSweep moves what gathered in a copy of a script of the library to the library's fee pool. |
| `KpfLibCopy.sil` | 1,035 | KpfLibCopy writes more copies of a script of the library. |
| `KpfOfferCancel.sil` | 433 | KpfOfferCancel ends an offer. |
| `KpfOfferPlace.sil` | 745 | KpfOfferPlace offers a reserve-backed position for a price. |
| `KpfOfferTake.sil` | 816 | KpfOfferTake takes a position that stands offered. |
| `KpfOfferTakePart.sil` | 1,451 | KpfOfferTakePart takes part of a position that stands offered: whole units of a position of one futures leg. |
| `KpfPriceCite.sil` | 3,391 | KpfPriceCite holds that a chain block accepted a price note, within the finality depth. |
| `KpfPriceWrite.sil` | 726 | KpfPriceWrite writes the committee's price once, for everyone to cite. |
| `KpfPriceWriteExpiry.sil` | 761 | KpfPriceWriteExpiry writes the committee's price of an expiry as a price note that stays, under the library's id. |
| `KpfResAnswerCall.sil` | 1,963 | KpfResAnswerCall answers point 0 of a call. |
| `KpfResAnswerPrice.sil` | 2,367 | KpfResAnswerPrice answers a point 5 to 100 of a withdrawal's or a call's trace. |
| `KpfResAnswerRow.sil` | 2,169 | KpfResAnswerRow answers a point 1 to 4 of a withdrawal's or a call's trace. |
| `KpfResAnswerRowOption.sil` | 6,974 | KpfResAnswerRowOption answers the point of an option row of a withdrawal's or a call's trace, a point 100 and k (docs/ARCHITECTURE-CLEARING.md, 17.8j, 6). |
| `KpfResAnswerWithdraw.sil` | 1,891 | KpfResAnswerWithdraw answers point 0 of a withdrawal. |
| `KpfResApplyLeft.sil` | 1,740 | KpfResApplyLeft applies the ledger note that one leg left a reserve-backed position to the reserve that backs it. |
| `KpfResApplyLeftCalled.sil` | 2,033 | KpfResApplyLeftCalled applies the ledger note that one leg left a reserve-backed position to a called reserve. |
| `KpfResApplyLeftMany.sil` | 4,511 | KpfResApplyLeftMany applies the ledger note that two to six legs left a reserve-backed position to the reserve that backs it. |
| `KpfResApplyLeftManyCalled.sil` | 5,218 | KpfResApplyLeftManyCalled applies the ledger note that two to six legs left a reserve-backed position to a called reserve. |
| `KpfResApplyLeftManyOption.sil` | 11,922 | KpfResApplyLeftManyOption applies the ledger note that two to six legs left a reserve-backed position, some of them option legs, to the reserve that backs it. |
| `KpfResApplyLeftManyOptionCalled.sil` | 12,629 | KpfResApplyLeftManyOptionCalled applies the ledger note that two to six legs left a reserve-backed position, some of them option legs, to a called reserve. |
| `KpfResApplyLeftOption.sil` | 2,761 | KpfResApplyLeftOption applies the ledger note that one option leg left a reserve-backed position to the reserve that backs it. |
| `KpfResApplyLeftOptionCalled.sil` | 3,055 | KpfResApplyLeftOptionCalled applies the ledger note that one option leg left a reserve-backed position to a called reserve. |
| `KpfResApplyMark.sil` | 1,216 | KpfResApplyMark applies the ledger note that a leg of a reserve-backed position was marked, to its reserve. |
| `KpfResApplyMarkCalled.sil` | 1,467 | KpfResApplyMarkCalled applies the ledger note that a leg of a reserve-backed position was marked, to a called reserve. |
| `KpfResCallClose.sil` | 7,413 | KpfResCallClose closes one reserve-backed position of a called reserve. |
| `KpfResCallCloseOneLeg.sil` | 3,003 | KpfResCallCloseOneLeg closes one reserve-backed position of one leg of a called reserve. |
| `KpfResCallPay.sil` | 2,461 | KpfResCallPay pays what a called reserve owes, and ends its call. |
| `KpfResCallVoidOpenLeg.sil` | 1,051 | KpfResCallVoidOpenLeg ends an opening that landed at or after a call's time. |
| `KpfResOpen.sil` | 801 | KpfResOpen opens a reserve through an anchor of the registry. |
| `KpfResPayIou.sil` | 1,070 | KpfResPayIou pays an IOU, as far as the reserve holds. |
| `KpfResPutRowOption.sil` | 6,577 | KpfResPutRowOption puts an option row into a reserve's ledger. |
| `KpfResRemoveRowOption.sil` | 3,131 | KpfResRemoveRowOption takes an option row, or an expiry's leaf, out of a reserve's ledger. |
| `KpfResVoidLeft.sil` | 2,244 | KpfResVoidLeft spends a ledger note of legs that no script applies, because one of its legs is no leg of the reserve's ledger. |
| `KpfResVoidLeftOption.sil` | 4,169 | KpfResVoidLeftOption spends a ledger note of legs that no script applies, because one of its option legs is no leg of the reserve's tree of option rows. |
| `KpfResVoidWithdrawByNote.sil` | 1,742 | KpfResVoidWithdrawByNote ends a stated withdrawal by a ledger note to its reserve that landed before the statement and is not applied. |
| `KpfResVoidWithdrawByOpenLeg.sil` | 1,181 | KpfResVoidWithdrawByOpenLeg ends a stated withdrawal by an opening of a leg of its reserve that ended and is not undone (docs/ARCHITECTURE-CLEARING.md, 14.4). |
| `KpfResWriteExpiry.sil` | 3,838 | KpfResWriteExpiry writes a reserve's price of an expiry into its ledger, once. |
| `KpfStmtAnswerClose.sil` | 2,488 | KpfStmtAnswerClose answers the point 0 of a partial liquidation (kind 3) and of a leg's close by its party's own statement (kind 4). |
| `KpfStmtAnswerPrice.sil` | 1,838 | KpfStmtAnswerPrice answers a point 2i: the price of row i is right when it is within the position's tolerance g of the committee's price for the leg's market at the statement's time. |
| `KpfStmtAnswerRow.sil` | 2,694 | KpfStmtAnswerRow answers a point 2i - 1: row i of the trace follows from row i - 1 and the leg. |
| `KpfStmtAnswerWithdraw.sil` | 1,955 | KpfStmtAnswerWithdraw answers the point 0 of a withdrawal (kind 2), the end of the trace. |
| `KpfStmtAnswerWithdrawTwoLegs.sil` | 3,933 | KpfStmtAnswerWithdrawTwoLegs answers a withdrawal (kind 1 of KpfStmtState) by the committee's prices. |
| `KpfStmtApply.sil` | 1,579 | KpfStmtApply applies a statement that nobody disputed within the position's dispute period (see KpfStmtState). |
| `KpfStmtDispute.sil` | 1,339 | KpfStmtDispute lets anyone dispute a statement (KpfStmtState), and lets a dispute that nobody answers lapse. |
| `KpfStmtDisputePoint.sil` | 2,763 | KpfStmtDisputePoint disputes one point of a statement that is answered a point at a time, and ends a point that nobody answers or that came too late. |
| `KpfStmtState.sil` | 2,023 | KpfStmtState states a change of an object, with a bond. |
| `KpfStmtVoid.sil` | 1000 | KpfStmtVoid ends a statement (KpfStmtState, KpfBiState) that landed before the time it prices at, or more than its max delay after it. |
| `KpfStmtVoidWrongKind.sil` | 844 | KpfStmtVoidWrongKind ends a withdrawal (kind 1) that is stated on a position. |

The bilateral position's fourteen, in no library of the default build (cargo's feature `bilateral`; their
artifacts are in `artifacts/bilateral/`):

| Script | Bytes | What it is |
|---|---|---|
| `KpfOrderPlace.sil` | 854 | KpfOrderPlace places an order for a bilateral position. |
| `KpfOrderMatch.sil` | 3,061 | KpfOrderMatch matches two crossing orders into a bilateral position of one futures leg. |
| `KpfOrderCancel.sil` | 1,370 | KpfOrderCancel cancels an order for a bilateral position. |
| `KpfBiDeposit.sil` | 549 | KpfBiDeposit adds coins to either side's margin of a bilateral position. |
| `KpfBiCloseBoth.sil` | 420 | KpfBiCloseBoth ends a bilateral position as its two users sign. |
| `KpfBiState.sil` | 1,919 | KpfBiState states a change of a bilateral position, with a bond: a withdrawal (kind 2), a liquidation (kind 3) or a close (kind 4). |
| `KpfBiAnswerWithdraw.sil` | 2,189 | KpfBiAnswerWithdraw answers the point 0 of a withdrawal (kind 2) on a bilateral position, the end of the trace. |
| `KpfBiAnswerClose.sil` | 3,298 | KpfBiAnswerClose answers the point 0 of a statement that ends a bilateral position: a liquidation (kind 3), stated by the other side's key on a side below its maintenance, for the liquidation fee, or a close (kind 4), stated by the side's own key. |
| `KpfBiAnswerPrice.sil` | 1,599 | KpfBiAnswerPrice answers a point 2i of a statement on a bilateral position: the price of row i is right when it is within the position's tolerance g of the committee's price for the leg's market at the statement's time. |
| `KpfBiHandOver.sil` | 701 | KpfBiHandOver hands a side of a bilateral position to a newcomer. |
| `KpfBiMerge.sil` | 2,445 | KpfBiMerge makes one bilateral position of two bilateral positions of the same two keys and the same terms. |
| `KpfBiNet.sil` | 3,843 | KpfBiNet nets two legs of one market in a bilateral position. |
| `KpfOfferPlaceBilateral.sil` | 1,789 | KpfOfferPlaceBilateral offers a side of a bilateral position for a price. |
| `KpfOfferTakeBilateral.sil` | 1,196 | KpfOfferTakeBilateral takes a side of a bilateral position that stands offered. |

The first sentence of each row is the first sentence of the script's own header; the bytes are
the manifests'.

## Comments in `.sil`

How a script's comments are written is in [`COMMENTS.md`](COMMENTS.md), and
`python tools/check-sil-comments.py` holds a script to it.
