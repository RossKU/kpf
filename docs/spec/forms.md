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

## An account of two

Of the build with the feature `two` alone (`docs/DESIGN-BILATERAL-STEP1.md`): `KpfTMatch2` writes it,
`KpfTAdd2` and `KpfTBoth2` open it. No script of the default build's library takes it.

Its moving part is 183 bytes: the 138 of a position (84..93 the time at will, as a covered account
has it), then the two prices promised, the count of legs and a time a side. The form is the length:
138, 171, 180 (171 marked for an entry) and 183 are told apart by it and by nothing else.

| Bytes | At | What | The match writes |
|---|---|---|---|
| 0..33 | | `push(A key)`: the long order's owner | |
| 33..66 | | `push(B key)`: the short order's owner | |
| 66..75 | 67 | A's margin | A's share of its order's margin |
| 75..84 | 76 | B's margin | B's share |
| 84..93 | 85 | the time before which nothing is done on it at will | 0 |
| 93..102 | 94 | the lateness (the terms') | from the template |
| 102..111 | 103 | the dispute period | from the template |
| 111..120 | 112 | the bond rate | from the template |
| 120..129 | 121 | A's ask: the cushion B keeps in a take | A's cushion |
| 129..138 | 130 | B's ask: the cushion A keeps in a take | B's cushion |
| 138..147 | 139 | A's price: up to it A was promised that B is not bust | A's price |
| 147..156 | 148 | B's price: down to it B was promised that A is not bust | B's price |
| 156..165 | 157 | the count of legs | 1 |
| 165..174 | 166 | A's time | 0 |
| 174..183 | 175 | B's time | 0 |

"At" is where a number's 8 bytes begin. Its fixed part is a covered account's (below); the match
writes one futures leg, A long. In that leg bytes 33..66 are `push(committee)`, whose prices answer
the leg's.

## An order of two

Of the build with the feature `two` alone. `KpfTPlace2` writes it, `KpfTMatch2` and `KpfTOff2` open
it. Its state is

`blake2b(push8(26) + push(tpl) + push(owner) + push8(way) + push8(left) + push8(limit) + push8(margin) + push8(tip) + push8(ask) + push8(keep) + push8(least) + push8(end))`,

where `push8(x)` is `0x08` and the 8 bytes of `x`. No other object's state begins with `push8(26)`.

| Field | What |
|---|---|
| `tpl` | the hash of the template, below |
| `owner` | the key that placed it and signed |
| `way` | 1 long, 2 short |
| `left` | the units left, 1 to 2,000,000,000 |
| `limit` | a long fills at it or below, a short at it or above |
| `margin` | what it brings for the units left, in all |
| `tip` | for whoever moves it (a match, an end), for the units left |
| `ask` | the cushion asked of the other side, in basis points of the worth at the match's price; 0 asks the maintenance |
| `keep` | the most cushion its owner is held to, in basis points; below the maintenance, the maintenance |
| `least` | the least a match takes of it, unless all that is left |
| `end` | the DAA from which anyone ends it; 0: none, and it ends once it stood 90 days unchanged |

The template, 201 bytes: the terms (0..90); `push(market)` (90..123), `push(committee)` (123..156),
the scale (at 157) and the price limit (at 166); the lateness (at 175, the terms' at 73), the
dispute period (at 184) and the bond rate (at 193). Two orders meet only where both hashed the same
201 bytes. The leg a match writes is the template's 90..174, then the units, 1 (long) and the price.

## The fixed part

| Object | `fixed` |
|---|---|
| A covered account | `blake2b(terms(90) + push(root))`. `root` is the chain of its legs, 32 zero bytes with no leg |
| An account of two | the same |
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
