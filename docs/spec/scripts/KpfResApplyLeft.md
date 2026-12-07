# KpfResApplyLeft

> Of the 171-byte family, in which side A is always the side in the position and side B always the side behind a reserve: moved to `contracts/legacy/backed/` on 7 December 2026 by the founder's decision, ahead of porting its features to the form of 249 bytes; no command makes or works its objects.
> Kept as the record of the script as it was. Where this page and `docs/PRINCIPLES.md` differ, the principles hold.

The family of the scripts that apply, spend or pay a ledger note that legs left a reserve-backed
position. The scripts of one family share this page. The layouts are
`docs/spec/forms.md`. The design is `docs/ARCHITECTURE.md` (4b, 6a, 13, 14.2).

| Script | What it does | The reserve |
|---|---|---|
| `KpfResApplyLeft` | applies the ledger note of one futures leg | not called |
| `KpfResApplyLeftCalled` | applies the ledger note of one futures leg | called |
| `KpfResApplyLeftMany` | applies the ledger note of two to six futures legs | not called |
| `KpfResApplyLeftManyCalled` | applies the ledger note of two to six futures legs | called |
| `KpfResApplyLeftOption` | applies the ledger note of one option leg (a leg with a day) | not called |
| `KpfResApplyLeftOptionCalled` | applies the ledger note of one option leg | called |
| `KpfResApplyLeftManyOption` | applies the ledger note of two to six legs, some of them option legs | not called |
| `KpfResApplyLeftManyOptionCalled` | applies the ledger note of two to six legs, some of them option legs | called |
| `KpfResVoidLeft` | spends a ledger note one of whose legs is no leg of the reserve's ledger | either |
| `KpfResVoidLeftOption` | spends a ledger note one of whose option legs is no leg of the reserve's tree | either |
| `KpfResPayIou` | pays an IOU | not called (an IOU of more than the reserve owes is spent either way) |

## The ledger note that legs left

The ledger note that legs left a reserve-backed position is applied to its reserve
(`docs/ARCHITECTURE.md` 13, 14.2).

A reserve-backed position holds side A's coins and its legs, six at most, and nothing of the
reserve side. The other side is the reserve's ledger: its rows of net and gross units, and
what its legs were entered at, one number where a position has an ask. Where legs close
(one, or all a position has), the statement's settlement writes this note:

    blake2b(push8(12) + push(sid) + push8(6) + push(the chain of the legs that left)
            + push(side A's key) + push8(what the reserve is asked for them))

The chain is as a position's is (`g_0` = 32 zero bytes, `g_i` = `blake2b(g_(i-1) + leg_i)`).
For all a position's legs it is the position's own. What is asked is below zero where the
position paid the reserve (the legs lost). The note holds those coins.

It is applied whole, by anyone, in one transaction. Each leg is taken out of its row (the
row named for it, which must be its market's) and out of what the legs were entered at
(by its units and its entry: a leg's entry does not move in a reserve-backed position). What is
asked is paid to side A's key as far as the reserve holds. What the reserve does not hold
goes on as an IOU:

    blake2b(push8(12) + push(sid) + push8(7) + push(side A's key) + push8(the rest))

Or, below zero, what the note holds is added to what the reserve holds. (Applied a leg at a
time, the ledger between two legs was neither that before nor that after: review 48, F76.)

What the reserve does not pay it owes. The rest is counted in what the reserve owes (one
number, where a position has side B's margin) when the IOU is written, and
uncounted as the IOU is paid. While the reserve is called nothing is paid by this script.
All that is asked is the IOU, counted, and the call's own script pays every
such IOU at one share once no row has a unit (`docs/ARCHITECTURE.md` 14.6). It is
counted when written, so that an IOU written before a call has its share whenever it is
shown (review 54, F94).

Of the tag of a ledger note: 6 is a position's own ledger note that legs left, 8 is the ledger note that a leg
did not enter (its entry ended, it asks nothing, `KpfBackedCancelLeg` writes it), and 9 is a
call close's ledger note, of a called reserve, which says two amounts (`asked` and `young`,
`docs/ARCHITECTURE.md` 17.8c).

An IOU is paid by `KpfResPayIou`, a script of its own: an operation a script
(`docs/ARCHITECTURE.md` 17.8e).

### The coins

What is asked is paid as far as the reserve holds, and not while it is called. Below zero,
it is what the position paid for the legs, and the note holds it: it is added to what the
reserve holds. What the note's output holds above a note's least, and no more than the note
says, is what counts: a note is not taken at its word (review 53, F86).

What the note's output holds above its least and above what goes to the reserve is paid to the
note's key, in the output that pays it what the reserve pays, where it is a note's least or more
(docs/ARCHITECTURE.md, 15.21). The settlement of a close or of a mark puts 5 KAS of the
statement's bond there, so that the note is an output a block takes many of, and here they go back
to side A. Less than a note's least is whoever applies the note's, as the least itself is. The
same in the eight scripts that apply a ledger note of legs and in `KpfResApplyMark` and `KpfResApplyMarkCalled`.

### The ledger

`gbook` is 69 bytes, as the scripts read it. The first 9 are the sum of the rows' gross
units (`docs/ARCHITECTURE.md` 17.8a). Then come three numbers of 9 bytes, the
classes of what is asked while the reserve is called. Then comes `push(root)`, the root of
the tree of dated rows. The state of a reserve holds
`blake2b(sum + push(blake2b(rows)) + push(root) + push(blake2b(the three numbers)))`.
The rows are four rows of 105 bytes as the scripts read them.

## Called and not called (the C scripts)

`KpfResApplyLeftCalled`, `KpfResApplyLeftManyCalled`, `KpfResApplyLeftOptionCalled` and `KpfResApplyLeftManyOptionCalled` are the scripts of the ledger notes
of a called reserve. They are `KpfResApplyLeft`, `KpfResApplyLeftMany`, `KpfResApplyLeftOption` and `KpfResApplyLeftManyOption` as
they were, for a called reserve (`docs/ARCHITECTURE.md` 17.8e: what only a called
reserve needs is in scripts of its own). A reserve that is not called has its ledger notes applied by
the script this one is the twin of, which carries nothing of the classes.

The call's time is the number at bytes 130 to 138 of a reserve's moving part (nothing: not
called). A leg is young at the call if it entered after the call's time less T, T twice a
max delay and a dispute period (`docs/ARCHITECTURE.md` 17.9). That is the call close's
comparison.

While the reserve is called, what is asked is counted in its class
(`docs/ARCHITECTURE.md` 17.8c). It is counted in the second class, whole, where a
leg of a position's own note is young, or once anything was paid to a claim. A claim
counted late is behind the others (review T4, T29). A call close's ledger note is counted as it says.

A call close's ledger note (tag 9) is of a called reserve. It is held to its legs, since a note is not
taken at its word: nothing of the young's where no leg is young, and nothing asked above
nothing where every leg is.

## Dated rows (the D scripts)

`KpfResApplyLeftOption` and `KpfResApplyLeftOptionCalled` are the twins of `KpfResApplyLeft` and `KpfResApplyLeftCalled` for a leg with a
day, an option leg (`docs/ARCHITECTURE.md` 17.8j: 5, 9, and C2 for the called
reserve). `KpfResApplyLeftManyOption` and `KpfResApplyLeftManyOptionCalled` are the twins of `KpfResApplyLeftMany` and
`KpfResApplyLeftManyCalled` for a ledger note of which some legs have a day.

The leg's row is no row of the four. It is the leaf of its key (its market, its day,
calls or puts, its strike) in the reserve's tree of dated rows
(`docs/ARCHITECTURE.md` 17.6), shown by its path. The row loses side B's
units of the leg (the size where side A wrote the option, the size below nothing
where it holds it), the size, and what the leg was worth exercised at its entry signed the
same way. So does the reserve's one number of what its legs were entered at. A premium paid
is coins in the note, and is no row's number. The entry `r` is read by nothing.

In a ledger note of several legs, a futures leg leaves its row among the four, as in the twin. An
option leg leaves the leaf of its key, shown by its path against the root as the legs
before it left it. So two legs of one row are each shown the row as the one before left
it. For each leg the entry takes 138 bytes of its leaf, 8 of its place and 192 of its path,
read for a leg with a day only.

A leaf is the hash of a row under one tag, and a node of its halves under another.

## The void scripts

A ledger note of legs one of which is no leg of the reserve's ledger (no futures leg, no row of its
market, or its market's row has fewer units than the note's legs of it) is applied by
nothing. The scripts of legs write no such note, but a statement nobody disputed could, and
it would end every withdrawal for good (review 51, F81). Anyone spends it in `KpfResVoidLeft`. The
reserve goes on as it is, but that it holds what the note held for it (what a position paid).
The note's least is whoever spends it's (review 52, F84), and so is whatever else such a note
holds that is not the reserve's: `KpfResVoidLeft` pays no key.

`KpfResVoidLeft` once judged the legs of an option too. Then every ledger note with an option leg
was spent by anyone, its legs staying in the ledger. It judges none now: an option leg is a
leg of the reserve's tree of dated rows, and a ledger note of one is applied by `KpfResApplyLeftOption` or
`KpfResApplyLeftManyOption` (review T18, U1).

`KpfResVoidLeftOption` is its twin for an option leg (`docs/ARCHITECTURE.md` 17.8j, C3;
review T18, W2). A ledger note one of whose option legs is no leg of the reserve's tree of dated
rows is applied by nothing, and would end every withdrawal: it is spent, the reserve as it is
(holding what the note held for it). The named leg is an option leg. It is no leg of the
tree where:

- it is no leg (no scale, size, entry, day or strike), or
- no leaf is of its key (shown the leaf before: its key below the leg's, the key it names
  above it or none), or
- the leaf of its key (shown) is of another scale or limit, or has fewer units than the
  note's legs of that series together.

## The IOU

`KpfResPayIou` was an entry of `KpfResApplyLeft`. An operation is a script
(`docs/ARCHITECTURE.md` 17.8e). An IOU is paid as far as the reserve
holds. An IOU of more than the reserve owes was never counted: a statement that was not the
rule's, and that nobody disputed, wrote it. It is spent and nothing is paid, called or
not, so that it ends no withdrawal for good. Not while the reserve is called otherwise: the call's
own script pays every IOU the same share.
