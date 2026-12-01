# Contracts

The covenant scripts of KPF, in SilverScript, and what they compile to.

## What is here, and what to audit

- **The library: the 78 scripts of `contracts/*.sil`.** This is the family that is built and run (on
  testnet-10 only). 3 of them are the objects' own scripts; the other 75 are the operations, one script
  an operation or a few. A library's genesis writes one output or more for each operation's script under
  one covenant id.
- **`artifacts/`**: what each script compiles to, with `manifest.json` (a script's source, its hash,
  its length) and `SHA256SUMS`. The engine and the tool read these, never a source. They are generated:
  `cargo run -p kpf-artifacts -- write` after any change, `-- check` to see that they match. The
  committee's four have theirs in `artifacts/committee/`, with a manifest and `SHA256SUMS` of their own.
- **The committee: the 4 scripts of `committee/`.** They are in use, and they are to be audited with
  the library: the library's scripts take a price from the committee (`KpfTNote`, `KpfTDay` and the
  scripts that pay the fees are held to the epoch table's template).
  - `committee/KpfCommittee.sil` holds the stake of the members who sign prices, and writes the epoch
    tables.
  - `committee/KpfEpochTable.sil` is one epoch's copy of the member table, which verifies a signed
    price.
  - `committee/KpfExit.sil` is the stake of a member that left or was outbid, on its way out.
  - `committee/KpfCharge.sil` is the charge that a member signed a false price. The stake judge that
    rules on it, `legacy/KpfStake.sil`, stays in `legacy/` with the oracle family's scripts and is
    to be audited with the charge.
- **Not in the library, kept as the forms this one replaced. Do not audit them as current.**
  - `legacy/positions/`: the 26 scripts of the position family (one position between two parties,
    an order book of its own). Compiled into a library only with cargo's `legacy` feature.
  - `legacy/`: the three families before that, each a pair, an order and a pending claim: on price
    evidence (`KpfPair`, `KpfOpen`, `KpfPending`, `KpfLock`), with an oracle's bond and stake
    (`KpfBond`, `KpfStake`, the `*O` scripts), and with a committee (`KpfOpenC`, `KpfPairC`,
    `KpfPendingC`, `KpfCrossC`, `KpfPendingX`). Their artifacts are in `legacy/artifacts/`. The one
    script of them that is in use is `KpfStake`, the judge of the committee's charge.
  - `probes/`: scripts that only measure what the engine does.

## How the scripts fit together

- **An object is a `KpfSlot`**: an account, a shard, a bid, a note, a statement. Its script is the
  same few lines for all of them: the library's id and the hash of the object's state. It opens for
  one thing only: an input under the library's id that names it.
- **An operation is a script of the library, spent beside the object and written again.** It reads
  the object's state from what the transaction shows, holds the transaction to the operation's rule,
  and leaves a fee of 0.002 KAS in its own output. `KpfTSweep` gathers those fees into `KpfFeePool`
  and `KpfTPay` pays them to the committee's members.
- **A price is read only where one is disputed.** A hand-over, an offer and a bid read none. A
  change that needs one is stated with a bond (`KpfTChange`), stands for a dispute period, and is
  applied; a point of it that is disputed is answered with the committee's signed price (`KpfTCite`
  shows that a chain block took the price's note).
- The design, section by section: `docs/ARCHITECTURE-CLEARING.md`. The layouts of the states:
  `docs/spec/forms.md`. A script's rationale: `docs/spec/scripts/<Script>.md`.

## Map

The objects' scripts:

| Script | Bytes | What it is |
|---|---|---|
| `KpfFeePool.sil` | 137 | KpfFeePool is where a library's oracle fees gather. |
| `KpfNote.sil` | 122 | KpfNote is a price the committee signed, written once and cited by anyone. |
| `KpfSlot.sil` | 204 | KpfSlot is the one script of every object of the thin family. |

The operations (`release`, which every one of them has, lets `KpfTSweep` take the fees a copy
gathered):

| Script | Bytes | What it is |
|---|---|---|
| `KpfTAcctEnd.sil` | 505 | KpfTAcctEnd ends a covered account that has no leg. |
| `KpfTAddC.sil` | 630 | KpfTAddC adds coins to an object: to a covered account's margin, or to what a shard holds. |
| `KpfTAddSpot.sil` | 1,466 | KpfTAddSpot lets tokens enter a covered account as margin. |
| `KpfTBidFill.sil` | 1,752 | KpfTBidFill fills a bid with a whole account of one futures leg. |
| `KpfTBidOff.sil` | 571 | KpfTBidOff withdraws a bid. |
| `KpfTBidOpen.sil` | 757 | KpfTBidOpen opens a bid as an object: coins that wait for an account. |
| `KpfTBidPart.sil` | 1,992 | KpfTBidPart fills a bid with part of an account of one futures leg: whole units, and fewer than all. |
| `KpfTCEnd.sil` | 5,871 | KpfTCEnd answers the point 0 of a dispute on a statement of a covered account. |
| `KpfTCEnter.sil` | 2,069 | KpfTCEnter answers point 0 of an entry, the end of the statement that KpfTEnterS writes. |
| `KpfTCMark.sil` | 2,573 | KpfTCMark answers the point 0 of a mark, a gain taken out of a leg that stays. |
| `KpfTCRow.sil` | 8,061 | KpfTCRow answers a point 2i - 1 of a dispute on a statement of a covered account. |
| `KpfTCSplit.sil` | 2,716 | KpfTCSplit answers the point 0 of a split, one covered account made two. |
| `KpfTCStep.sil` | 7,413 | KpfTCStep steps one covered account of a called shard. |
| `KpfTCStep1.sil` | 3,003 | KpfTCStep1 steps one covered account of one leg of a called shard. |
| `KpfTCTok.sil` | 3,847 | KpfTCTok answers the point 0 of a statement that a token leg leaves a covered account, and ends a sale that nobody applied. |
| `KpfTCallEnd.sil` | 1,963 | KpfTCallEnd answers point 0 of a call. |
| `KpfTCallEnter.sil` | 1,051 | KpfTCallEnter ends an entry that landed at or after a call's time. |
| `KpfTCallPay.sil` | 2,461 | KpfTCallPay pays what a called shard owes, and ends its call. |
| `KpfTChange.sil` | 1,907 | KpfTChange states a change of an object, with a bond. |
| `KpfTChangeDispute.sil` | 1,339 | KpfTChangeDispute lets anyone dispute a stated change (KpfTChange), and lets a dispute that nobody answers lapse. |
| `KpfTChangeLate.sil` | 795 | KpfTChangeLate ends a stated change (KpfTChange) that landed before the time it prices at, or more than the position's lateness after it. |
| `KpfTChangeSettle.sil` | 1,579 | KpfTChangeSettle applies a stated change that nobody disputed within the position's dispute period (see KpfTChange). |
| `KpfTCite.sil` | 3,391 | KpfTCite holds that a chain block accepted a price note, within the finality depth. |
| `KpfTCopy.sil` | 1,035 | KpfTCopy writes more copies of a script of the library. |
| `KpfTDay.sil` | 761 | KpfTDay writes the committee's price of a day as a note that stays, under the library's id. |
| `KpfTDayIn.sil` | 3,838 | KpfTDayIn writes a shard's price of a day into its books, once. |
| `KpfTDayLeg.sil` | 5,177 | KpfTDayLeg ends an option leg of a covered account at its day's price. |
| `KpfTDrawEntry.sil` | 1,181 | KpfTDrawEntry ends a stated draw by an entry of its shard that ended and is not undone (docs/ARCHITECTURE-CLEARING.md, 14.4). |
| `KpfTDrawNote.sil` | 1,742 | KpfTDrawNote ends a stated draw by a note to its shard that landed before the statement and is not applied. |
| `KpfTEnterOff.sil` | 964 | KpfTEnterOff undoes an entry that ended. |
| `KpfTEnterS.sil` | 3,152 | KpfTEnterS states the entry of a leg into a covered account, a statement of kind 10. |
| `KpfTEnterSD.sil` | 4,421 | KpfTEnterSD states the entry of a leg with a day, an option leg, into a covered account. |
| `KpfTHit.sil` | 2,093 | KpfTHit fills a bid with an account that stands offered, as its user signs. |
| `KpfTJoinC.sil` | 1,625 | KpfTJoinC makes one account of two covered accounts of one user under one shard. |
| `KpfTKind.sil` | 844 | KpfTKind ends a take (kind 1) that is stated on an account. |
| `KpfTLeft.sil` | 1,740 | KpfTLeft applies the note that one leg left a covered account to the shard that covers it. |
| `KpfTLeftAll.sil` | 4,511 | KpfTLeftAll applies the note that two to six legs left a covered account to the shard that covers it. |
| `KpfTLeftAllC.sil` | 5,218 | KpfTLeftAllC applies the note that two to six legs left a covered account to a called shard. |
| `KpfTLeftAllD.sil` | 11,922 | KpfTLeftAllD applies the note that two to six legs left a covered account, some of them option legs, to the shard that covers it. |
| `KpfTLeftAllDC.sil` | 12,629 | KpfTLeftAllDC applies the note that two to six legs left a covered account, some of them option legs, to a called shard. |
| `KpfTLeftC.sil` | 2,033 | KpfTLeftC applies the note that one leg left a covered account to a called shard. |
| `KpfTLeftD.sil` | 2,761 | KpfTLeftD applies the note that one option leg left a covered account to the shard that covers it. |
| `KpfTLeftDC.sil` | 3,055 | KpfTLeftDC applies the note that one option leg left a covered account to a called shard. |
| `KpfTLeftVoid.sil` | 2,244 | KpfTLeftVoid spends a note of legs that no script applies, because one of its legs is no leg of the shard's books. |
| `KpfTLeftVoidD.sil` | 4,169 | KpfTLeftVoidD spends a note of legs that no script applies, because one of its option legs is no leg of the shard's tree of dated rows. |
| `KpfTLegMerge.sil` | 2,190 | KpfTLegMerge makes two futures legs of a covered account one. |
| `KpfTMarkNote.sil` | 1,216 | KpfTMarkNote applies the note that a leg of a covered account was marked, to its shard. |
| `KpfTMarkNoteC.sil` | 1,467 | KpfTMarkNoteC applies the note that a leg of a covered account was marked, to a called shard. |
| `KpfTMeet.sil` | 2,027 | KpfTMeet fills a bid with an account that stands offered. |
| `KpfTMeetPart.sil` | 2,363 | KpfTMeetPart fills what a bid still takes with a part of an account that stands offered, where the account has more units than that. |
| `KpfTNote.sil` | 726 | KpfTNote writes the committee's price once, for everyone to cite. |
| `KpfTOffer.sil` | 745 | KpfTOffer offers a covered account for a price. |
| `KpfTOfferOff.sil` | 433 | KpfTOfferOff ends an offer. |
| `KpfTOfferPart.sil` | 1,451 | KpfTOfferPart takes part of an account that stands offered: whole units of an account of one futures leg. |
| `KpfTOfferTake.sil` | 816 | KpfTOfferTake takes an account that stands offered. |
| `KpfTOpenC.sil` | 684 | KpfTOpenC opens a covered account through an anchor of the registry. |
| `KpfTOwed.sil` | 1,154 | KpfTOwed pays what a covered account owes its shard, and applies that payment to the shard. |
| `KpfTPass.sil` | 614 | KpfTPass hands a covered account to another key. |
| `KpfTPay.sil` | 2,075 | KpfTPay pays the library's fee pool to the members of its committee, each by its weight. |
| `KpfTPoint.sil` | 2,667 | KpfTPoint disputes one point of a statement that is answered a point at a time, and ends a point that nobody answers or that came too late. |
| `KpfTRest.sil` | 1,070 | KpfTRest pays a note of the rest, as far as the shard holds. |
| `KpfTRowIn.sil` | 6,577 | KpfTRowIn puts a dated row into a shard's books. |
| `KpfTRowOut.sil` | 3,131 | KpfTRowOut takes a dated row, or a day's leaf, out of a shard's books. |
| `KpfTShardEnd.sil` | 1,891 | KpfTShardEnd answers point 0 of a draw. |
| `KpfTShardOpen.sil` | 789 | KpfTShardOpen opens a shard through an anchor of the registry. |
| `KpfTShardPrice.sil` | 2,367 | KpfTShardPrice answers a point 5 to 100 of a draw's or a call's trace. |
| `KpfTShardRow.sil` | 2,169 | KpfTShardRow answers a point 1 to 4 of a draw's or a call's trace. |
| `KpfTShardRowD.sil` | 6,974 | KpfTShardRowD answers the point of a dated row of a draw's or a call's trace, a point 100 and k (docs/ARCHITECTURE-CLEARING.md, 17.8j, 6). |
| `KpfTStepEnd.sil` | 1,955 | KpfTStepEnd answers the point 0 of a take (kind 2), the end of the trace. |
| `KpfTStepLiq.sil` | 2,488 | KpfTStepLiq answers the point 0 of a step of a liquidation (kind 3) and of a leg that leaves by its party's own statement (kind 4). |
| `KpfTStepPrice.sil` | 1,838 | KpfTStepPrice answers a point 2i: the price of row i is right when it is within the account's tolerance g of the committee's price for the leg's market at the statement's time. |
| `KpfTStepRow.sil` | 2,694 | KpfTStepRow answers a point 2i - 1: row i of the trace follows from row i - 1 and the leg. |
| `KpfTSweep.sil` | 386 | KpfTSweep moves what gathered in a copy of a script of the library to the library's fee pool. |
| `KpfTTake.sil` | 3,933 | KpfTTake answers a take (kind 1 of KpfTChange) by the committee's prices. |
| `KpfTVaultPay.sil` | 955 | KpfTVaultPay pays a ticket. |

The first sentence of each row is the first sentence of the script's own header; the bytes are
`manifest.json`'s.

## Comments in `.sil`

How a script's comments are written is in [`COMMENTS.md`](COMMENTS.md), and
`python tools/check-sil-comments.py` holds a script to it.
