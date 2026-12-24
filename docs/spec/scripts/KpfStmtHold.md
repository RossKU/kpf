# KpfStmtHold

## What the script is, and its entries

`KpfStmtHold` holds a statement that stands again (its max delay carries the mark: a point of it was disputed and
answered RIGHT, or a late dispute of it was dismissed) until the committee's judge can speak
(`docs/DESIGN-STAKE-CAP.md`, 5; decisions 202 to 205). It is a script of the library of the live forms (the 91st name,
pinned in `contracts/artifacts/hold/`), and it reads one object of another covenant: the committee's record of an
emptied member, `contracts/committee/KpfStruck.sil`, whose script before and after its state are its build constants
`STRUCK_PRE` (1 byte) and `STRUCK_SUF` (173 bytes).

| Entry | Who | What |
|---|---|---|
| `freeze(who, ageb, slotLen, position, kind, t0, arg, outs, bond, stater, disputePeriod, maxDelay, held, back, f)` | anyone, signing nothing but its own coin | the change with a mark (it was disputed and stands again; never one that thawed), half a dispute period after it stood again (decision 365), written again under `blake2b(push8(41) + push(change) + push(back) + push8(F))`, holding F more; F at least the statement's bond |
| `void(the same, shown, said, i, prev, leg, first, end)` | anyone | beside a record at the second place of `who`, read by its own `read`: the position as the change binds it, holding `held`; the stater's bond at the last output; F to `back` at the one before; the kept bond to the side the statement was against at the one before that, where it is 0.1 KAS or more (else it stays in the copy) |
| `thaw(the same as freeze)` | anyone, at an age of `W_MAX` (25,920,000 DAA, thirty days) | the change with 128 marks more, holding F less; F to the burn script at the last output (decisions 355, 356) |
| `release(l, k)` | as every script of the library | |

## The record

`KpfStruck(market, first, end)`: an output under the committee's covenant id, its state `push(market) +
push8(first) + push8(end)` (51 bytes), kept for good. Its `read` writes it again at its own index (the id has as many
outputs as inputs); its `copy` writes it twice, alone of its id, so that two voids in one block each read one. Only a
slash that empties a member is to write one (decision 204; the committee that writes it is not built yet: see
`docs/DESIGN-STAKE-CAP.md`, "As built"). The void holds the record to:

- its covenant id: the committee of the leg shown (bytes 34..66 of the leg);
- its script: `STRUCK_PRE + push(market) + push8(first) + push8(end) + STRUCK_SUF`, the market the leg's (bytes
  0..33, a push), the window shown.

## The leg and the time

The void is shown row `i` of the trace said (`said[116 + 112 (i - 1) ..]`), whose chain (`48..80` of the row) opens to
`prev` and the leg, of 111 bytes or more (a futures leg, 129 with a holding fee, an option leg 138: decision 230 of
`docs/DESIGN-STAKE-CAP.md`; 120 as first built refused every futures leg without a fee). A leg of the stater's own making (not the position's) voids only its stater's statement, to the
other side's profit: no third party gains by it. The statement's time is `t0`; of an option leg of 138 bytes at or after
its day D (`t0 >= D`), D, since such a row is priced by D's day note. The time lies in `[first, end]`.

## The side the statement was against

The position is shown as `KpfStmtVoid` is shown it (the push of its fixed part's hash and its moving part of 183 or
249 bytes, hashing to the change's position); its keys are at 34..66 and 67..99 of what is shown. The kept bond goes to
the key that is not the stater's; where the stater holds neither key (anyone's close of a side behind a called reserve),
to the side `said` names (its first eight bytes). `back` takes F alone, so a liar that freezes its own statement first
gains nothing by it (review R1).

## What is not checked

No upper time: a freeze and an apply race, and the apply waits a dispute period after the statement stood again
(`KpfStmtApply`, decision 201). A frozen statement is spent by these three entries alone: no apply, no dispute, no answer
takes the hold's state.
