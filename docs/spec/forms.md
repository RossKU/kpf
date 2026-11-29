# The forms the scripts open

What the scripts of `contracts/` read out of an object. The design is
`docs/ARCHITECTURE-CLEARING.md` (4b, 6a); this page is the layouts alone.

## An object

An object is a slot (`KpfSlot`). Its redeem script carries the library's id and the hash of
its state. A script of the library opens the state it is shown and holds it to that hash.

`state = blake2b(push(fixed) + moving)`, where `push(x)` is `0x20` and the 32 bytes of `x`.

## The moving part

171 bytes for a covered account and for a shard: the 138 of a position, then `push(sid)`.
A number is 8 bytes after `0x08`.

| Bytes | A covered account | A shard |
|---|---|---|
| 0..33 | `push(A key)`: the user | `push(A key)`: the owner |
| 33..66 | `push(B key)`: the clearing party | 32 zero bytes |
| 66..75 | A's margin: the coins | what the shard holds |
| 75..84 | B's margin: what the account owes (negative: is owed) | |
| 84..93 | the time an action at will is next allowed | |
| 93..102 | the lateness | the lateness |
| 102..111 | the dispute period | the dispute period |
| 111..120 | the bond rate | |
| 120..129 | A's ask: the count | |
| 129..138 | B's ask: the user's time | |
| 138..171 | `push(sid)`: the shard that covers it | `push(sid)`: its own id |

## The fixed part

| Object | `fixed` |
|---|---|
| A covered account | `blake2b(terms(90) + push(root))`. `root` is the chain of its legs, 32 zero bytes with no leg |
| A shard | `blake2b(terms(90) + push(blake2b(rows)))`. `rows` is four rows of 105 bytes |

A leg is 111 bytes. The chain folds `blake2b(prev + leg)` from 32 zero bytes.

| Bytes of a leg | |
|---|---|
| 0..33 | `push(market)` |
| 33..66 | a 32-byte field; its first 8 bytes are the leg's time. A futures leg of a covered account then says, 8 bytes each: how long before that time its fee for being held is counted from; its fee a unit a day, written as a price; nothing. An option leg: its day, its strike, its premium a unit |
| 66..75 | the scale |
| 75..84 | the price limit |
| 84..93 | the size |
| 93..102 | the way: 1 long, 2 short, 3 to 6 an option, 7 a token |
| 102..111 | the entry price |

A row of a shard is 105 bytes: `push(market)`, `push(committee)`, the scale, the price limit,
the clearing party's net units, the sum of the legs' sizes, and what the legs were entered at
(kept in a row with a day; nothing in a futures row).

## A note

A note is an object whose state is

`blake2b(push8(12) + push(sid) + push8(kind) + head(84) + push8(net) + push8(gross) + push(key) + push8(amount))`.

`head` is a leg's market, committee, scale and price limit as they stand in the leg. For kind 4
it is `push(side B's key)` and nothing more.

| Kind | The note says |
|---|---|
| 1 | a leg entered |
| 2 | a leg left |
| 3 | a deposit |
| 4 | what a user is owed |

Other kinds are named in the script that writes them.

## What a script of positions does not open

The scripts of a position are typed for a moving part of 138 bytes. A covered account is
opened, changed and ended by scripts that write the note of what they did.
