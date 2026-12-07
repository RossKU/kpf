# KpfBackedDepositToken

> Of the 171-byte family, in which side A is always the side in the position and side B always the side behind a reserve: moved to `contracts/legacy/backed/` on 7 December 2026 by the founder's decision, ahead of porting its features to the form of 249 bytes; no command makes or works its objects.
> Kept as the record of the script as it was. Where this page and `docs/PRINCIPLES.md` differ, the principles hold.

The reasons behind `contracts/KpfBackedDepositToken.sil` and `contracts/KpfBackedPayVaultNote.sil`. The old headers of
both scripts opened with the same text. Section numbers are of `docs/ARCHITECTURE.md`.

## Spot tokens as margin

Design 16.12. A token (KCC-20) moves where its owner allows. An owner that is a covenant id
(scheme 4) allows it wherever an input under that id is spent, and says nothing of where the tokens
go.

So tokens held for a reserve-backed position are owned by the id of a VAULT. A vault is an object under a
covenant id of its own, born by a genesis output, whose script is the slot every object has. It is
spent only where a script of the library names it. In every transaction that spends a vault, a
script of the library pins where the tokens go.

The token's program is no constant in these scripts. A token input of the transaction shows it (its
redeem script ends its signature script), it is held to the template's hash, and an output's script
is rebuilt from it.

## The layouts

The vault's state:

```
blake2b(push8(12) + push8(16) + push(the id its position's objects are under)
        + push(the token's id) + push(the hash of its program's template)
        + push8(prefix length) + push8(suffix length) + push(its extension commitment)
        + push8(the amount))
```

A token leg:

```
push(market) push(the vault's id) scale, price limit, the amount, 7, the discount
market = blake2b(push8(18) + push(the token's id) + push(the template's hash)
                 + push(the extension commitment)): no token is priced as another.
```

A token's state, 112 bytes, between the program's prefix and suffix:

```
push8(amount) push(owner) push1(owner scheme) push1(borrow scheme) push(borrow guard)
push(extension commitment)
```

## KpfBackedDepositToken

Tokens enter a reserve-backed position. There is no statement, because more margin is safe at once. Side
A and side B, the reserve's owner, sign. The owner signs for the amount and the discount, and by it that
its reserve takes this token.

One transaction: the position with the token leg appended (a leg more counted; six at the most; it
owes nothing), the vault born here, and the tokens owned by that id with the vault's amount and
borrowing off. The vault's id is read of its output and recomputed as the id of a genesis of that
one output: it is new, and nothing else is under it.

The discount is at least the liquidation fee's rate and the tolerance twice. It is done at will, by
the position cooldown, which it writes.

## KpfBackedPayVaultNote

A vault note is paid. A vault note (KpfBackedAnswerTokenOut writes it where a token leg leaves its position or is sold) is
a note under the position's id:

```
blake2b(push8(12) + push8(14) + push(the chain of the leg alone) + push(a key))
```

Anyone pays it, with the vault the leg names, the vault note (an input under the id the vault says: an
object of another id that says the same is no vault note), and the vault's tokens (owned by the vault's
id, of its amount). The tokens go to the vault note's key, whole, owned by that key. Nothing goes on
under the vault's id: the vault ends, and the vault note is spent.
