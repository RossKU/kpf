# Review A24B: positions of 183 bytes, both margins in them (24 December 2026)

**Fixed the same day**: decisions A24C-F3, F5 and F6 of `docs/audit/REVIEW-A24C-reserves.md`, "The fixes, as built". This
page is the review as it was written; its tests keep their attacks and show them refused.

**Scope.** The library at `1566af1e`: the orders and their two matches (`KpfOrderPlace`, `KpfOrderMatch`,
`KpfOrderMatchOption`, `KpfOrderCancel`), the offered side (`KpfOfferPlaceBilateral`, `KpfOfferTakeBilateral`),
`KpfBiHandOver`, `KpfBiDeposit`, `KpfBiDepositToken`, `KpfBiPayVaultNote`, `KpfBiCloseBoth`, the merges and the nets with
their fee and option twins, `KpfBiOut`, the tickets of `KpfBiState`, `KpfBiStateOption` and `KpfBiStateToken`, and
`KpfObject`. No script and no tool code is changed. Tests, all at the script engine:
`crates/kpf-protocol/tests/auditA24B_positions.rs`. The findings of A24A are not reported again.

## Verdict

**Coins and terms held inside the library. One output that answers two payments did not.** The futures and option
scripts moved nothing from a side that did not sign, in reading and in three random walks. But the script that gives
tokens back lets its sender name the output, so one output pays two debts (A24B-1, critical). And KPF counts its
payments from the end of the outputs, where KOB's bid counts its refund (A24B-3, high).

| # | Severity | Who, with what keys | It costs them | The loss | Shown |
|---|---|---|---|---|---|
| **A24B-1** | **critical**, where the owner is owed twice | anyone, no key of the position | the fees (0.02 KAS) | every token a vault note gives back, or their price in KAS | engine, 2 tests |
| **A24B-3** | **high**, where the party has a KOB bid | anyone, no key of the position | a fill of the bid at its own price | the lesser of a KPF payment and the bid's refund | engine, 1 test |
| **A24B-2** | low | anyone, once the ticket's trigger holds | nothing: they are paid the ticket's fee | legs closed that the ticket does not name, at a fair price | engine, 1 test |

## A24B-1 (critical): one output of tokens answers two debts

`KpfBiPayVaultNote.pay` takes the places of its two token outputs, `po` and `qo`, from its sender. It holds what they are,
not where, and does not ask what else in the transaction names them. Every script that pays coins ties its payment to
the place of its object, and `KpfFeePay` says why: "an output that another script of the transaction asked for the same
key would answer both". Review T20 (Y1) closed the same hole in coins. It is open in tokens.

**Two vault notes** (`a24b_1_two_vault_notes_paid_by_one_output`). A is owed 100 tokens by each of two vault notes, of
positions under two registries. C runs two copies of the script in one transaction (anyone writes a second copy with
`KpfLibCopy`), and both name output 0. A gets 100 of its 200 tokens and C the other 100. It needs the same key owed the
same units of the same token under two registries. Under one registry it fails: the note must be the one input of its
registry's id. By reading, two libraries serve as well as two registries, and so does a note of the 249 form, which the
same script pays.

**One vault note and a KOB bid** (`a24b_1_a_vault_note_fills_its_owners_bid`). A is owed 100 tokens, and has a bid
resting on KOB for that token at 0.4 KAS. `KobBid.fill` wants the tokens bought at the output of its own index. C pays the
vault note there. A has its own 100 tokens back and has paid C 40 KAS for them. The filler chooses the units, so any bid
that can buy as many is enough. The side that is owed units (`to`) is open to the same.

**Who can time it.** The counterparty can: it applies the end itself and sends the payment behind it, before A's loop
pays the note.

**The smallest fix.** Tie each output to the place of an object, as the builder already writes them: the first payment
at the vault's index, the second at the note's.

    if (u > 0) { require(po == j); ... }
    if (u < amount) { require(qo == j || (u > 0 && qo == n)); ... }

No two scripts then name one place: a KOB order pays at its own index, a second copy at its own vault's. About 15 bytes
(by estimate); no builder changes. To ask that the token has one input alone is not enough: it leaves the bid open.

## A24B-3 (high): KPF's payments and a KOB bid's refund share a place

KPF pays at `outputs - 1 - 4j - i`, for its object at input j and its payment i. A KOB bid that ends pays what it did not
spend at `outputs - 1 - self` (`KobBid.refundTo`). A bid at input `4j + i` names KPF's own place.

**The path** (`a24b_3_a_close_and_a_bids_refund_share_an_output`). A's close owes B 10 KAS, and has stood its time. B has a
KOB bid of 40 KAS whose least fill is 60 of its 100 tokens. C applies the close with the statement at input 1, and sells
the bid 60 tokens at input 4: the bid ends and owes B 16 KAS back. One output of 16 KAS to B answers both, and C keeps
the 10 KAS. A bid that ends with nothing left loses nothing; one of a large least fill, or good for one fill, does.

**The same place in the others** (by reading): `KpfStmtApply`'s bond to the stater, the answers' and the voids'
payments, the two nets that end a position, and the leaver's price in `KpfOfferTakeBilateral`. The first entry of an
apply and what an order gives back are at the object's own index, and do not collide.

**The fix.** No order of the outputs closes it from one side: both count from the end and the sender chooses their
number. Each script that pays from the end asks of input `4j + i`, where there is one and it is not the object, that it
is a plain coin or of the library's id: some 30 bytes a payment in a loop (by estimate). `KpfStmtApply` and
`KpfOfferTakeBilateral` first, as they pay the most. Or KOB's refund moves off the end in its next version, which leaves
the bids that rest today.

## A24B-2 (low): a ticket of one leg closes every leg of a token position

TW26 (review SP-2) is closed for futures and options: a ticket on a position of several legs takes its own leg out, and
closes only a position of one. `KpfBiStateToken` has no such line. A has 10 long in one market and 5 in another, with a
stop on the first. C fires it at 9.5: while the position is of futures the first leg leaves alone. After A and B add
A's tokens, the same ticket closes both legs and the end is answered RIGHT.

`DESIGN-TOKEN-LIVE.md` section 5 says that "a deposit ends both sides' tickets" because the ticket binds the fixed part. It
binds the side's time and birth since build L, and a deposit moves neither. So a ticket placed before the tokens lives
on, though the command line places none on a token position.

**The loss** is the fee and an exit A did not ask for, at the committee's price. **The fix**: beside the ticket's trigger,
`require(iAt(mv, COUNT) % 1000 == 2);`, the one futures leg and the token leg: about 12 bytes (by estimate). A ticket on a
token position of more legs then fires nothing. Correct the sentence of the paper with it.

Test: `a24b_2_a_ticket_closes_every_leg_of_a_token_position`.

## The random walks (new)

No walk covered the present scripts, so three were written. The counts are of 24 books (`A24B_WALKS=24`; 8 and 4 by
default).

| Walk | Acts taken by the engine | The end |
|---|---|---|
| `a24b_walk_of_futures`, three participants, one book in four with fees | 440 orders, 337 matches, 142 merges, 60 nets, 249 additions, 144 hand-overs, 112 offers taken, 12 outs, 109 withdrawals, 82 parts, 17 legs out | 336 closes, 54 liquidations or steps; 1,909 forged outputs refused |
| `a24b_walk_of_options`, calls and puts merged with futures | 310 matches, 106 merges, 145 additions, 116 withdrawals | at the day: 236 closes, 6 liquidations or steps, 50 ended options dropped |
| `a24b_walk_of_tokens`, 24 positions of one futures leg | 21 additions, 15 hand-overs, 27 withdrawals | 46 ends, each vault note paid, every unit and coin counted |

After each act of the futures walk nobody who did not sign it is worth less at seven prices from 6 to 15, nor, but for
a merge, due less once held to the pot (acts on books with a holding fee are held to their conservation alone). An output
a script holds, made a sompi less, is refused. At the end each side of each position leaves: by its close, by the other
side's liquidation or step, or by adding coins and closing. Each such statement is answered RIGHT at point 0 and the
other verdict refused.

## What was attacked and held (by reading, but where a walk covers it)

- **An order at other terms.** A match rebuilds both orders from their hash, holds the price to the resting limit within
  both, and rests what is left with the first landing carried. An order cannot be filled twice or after its cancel: its
  output is spent. An order past its expiry can still be matched until somebody refunds it, as the papers say.
- **An option's day.** Both first landings are before the day, the premium is held by the buyer's share and is in the
  writer's margin at once, and a put's is at most the strike. A buyer that lands just before the day gains no more than
  by taking the order then.
- **An offer with the position changed.** The note binds the fixed part, both keys, the counter margins, the births, the
  count and the leaver's own time. Any act on the legs voids it. The leaver's margin can only have grown, and what grew
  is paid back. A side sold and bought back has a later time, so an old note does not fit.
- **What a signature binds.** Every script but one asks for a signature of the whole. `KpfBiDepositToken` takes one of
  another kind; a signer of such a one opens only its own transaction, and the tool signs the whole. The outpoints are
  signed, so nothing is replayed on an equal state, another position or another library.
- **Merges and nets.** Turned keys, counter margins, births and times are read at the right places. A net changes no
  side's worth at any price, and its rounding is in the entry and the margin together. What a forced merge costs a side
  bust in one of the two, and a ticket ended by a merge, are known (`KpfBiMerge.md`, TW26).
- **The out.** Neither stayer is due less at any price; K cannot take from Y more than its locked gain. A split leaves Y's
  birth in both pieces, so Y's ticket stands on both, each with its own leg.
- **Fixed parts of the four families** (plain, token 35, options 38, the 249 form) are of different lengths or push bytes,
  so no script opens another's.
- **Holding fees.** Both signs, clocks a thousand days apart and the cap. The side a cancelled fee is paid to signs its time.
- **Foreign tokens.** The leg's market is the hash of the token, its program's template and its extension, the vault's id is
  recomputed as the consensus derives it, and the program is held to the template on both ways.

## Not covered

- The answers and the companion of options were run by the walks, not read line by line. A24A has them.
- The walks take no ticket but in A24B-2's test, no token position of several legs, and no token leg leaving.
- `KpfFeeSweep`, `KpfLibCopy` and `KpfFeePay` as doors to an object: the area of the library.
- KOB's ask, its router and its other programs beside a KPF script: only `KobBid` was read and run.
- No transaction on a node: the races are by reading.
