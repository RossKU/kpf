# KpfBiOut

Design: `docs/DESIGN-SORT-LIVE.md`, 12.2 and "As built, S1", which holds over the sections above it. Layouts:
`docs/spec/forms.md` (a bilateral position, "The sort's out"). In the live library since S1 (10 December 2026); a library
written before it has none, and its positions are not re-paired.

A participant K is long in one position and short in another of one market, both of both margins in the position
(183 bytes), one leg each and no holding fee, against two other participants X and Y. The out takes K out of the
middle: X and Y face each other in R, and where Q, the larger, has more units, what stays of it (Q') stays K's with Y.
No price is read. K pays the transaction and is paid what it is left: it signs the whole transaction, so where its
coins go is its own (the tool adds them to its change).

**What is shown.** P (the position re-paired whole) at `who[0]` and Q at `who[1]`, each by its moving part and its one
leg (`mp`, `lp`, `mq`, `lq`); one `terms` for both, so both are of the same ten terms; the signatures of K, X and Y of
the whole, or 65 bytes of nothing (`sk`, `sx`, `sy`). Eleven arguments: the merge's twelve less `f` (the lock time,
which the rest reads anyway, holds what `f` held) and with each position's one leg in place of a chain.

**What is held.**

- Two inputs of one id and no third; each state its slot's. Bytes 93..120 (the max delay, the dispute period, the bond
  rate) are equal, and so are the legs' 84 bytes of market, committee, scale and limit. Each count is 1 or 1,001: one
  leg, the mark or not, no flag of a holding fee (and a leg of 129 bytes hashes to no state the script is shown).
- **The letters.** K is the key P and Q share: P's A where Q holds it, else P's B; its letter in Q where it is. X is
  P's other key and Y Q's; the three differ. Each leg's direction, 1 or 2, is A's: K is long in one and short in the
  other.
- **The rest.** The lock time (`tx.daa`) is at least 600 DAA after each position landed and at or after both position
  cooldowns. A position fresh from a match, a merge, a net, a withdrawal or an addition waits a minute. It is also at
  or after K's side time in P and in Q (review IR21-2): K's key leaves its letter in each, and a key changes at a letter
  only after that side's time, as a hand-over waits it; else K hands its letter to a key of its own, which states at
  once. X's and Y's times are carried, not waited.
- **The numbers.** `u`, P's units, all leave, at most `nq`, Q's. Each piece of Q is counted after `u` and `nq` are
  divided by `nq / 2^31 + 1`: margins rounded down, asks rounded up; the rest of each is the whole less the piece.
  `diff` is K's locked gain on the `u` units, `quoteAt(u, e_Q) - quoteAt(u, e_P)` for K long in P, the two turned
  where it is short. R's leg (P's) is within its bound, `u / sc <= MARGIN_MAX / lim - 1`, its entry above nothing and
  at most the limit (IR18-7: two undisputed lies of K's could have written it past the bound with both stayers' times
  even). Every margin read is nothing or more, and each input holds its two.
- **The pot rule** (2.2). Y's margin in R is what R holds beyond X's margin: at least Y's piece less `diff` (Y is worth
  what it was at every price), at least K's margin in P (i), at most `MARGIN_MAX`. X's margin less `diff` is at least
  K's piece of Q, rounded up (ii). K may add coins to Y's margin; the tool proposes none.
- **The leg's bytes** (review A24H-2, decision 430). R keeps P's leg byte for byte, and P's root is what a statement nobody
  disputed may have written. Bytes 0..84 are Q's; the pushes at 84, 93 and 102 are `0x08`; the size, the direction and the
  entry are held as numbers. So no leg enters R that a reader does not open. Neither ask that R carries is below nothing.
- **The asks** (12.3, review IR21-1). Each stayer is held to no more counter margin than before, or than the floor a
  withdrawal asks of it at its own entry on the piece. X's ask, which binds Y in R, is at most K's ask of Y on the
  piece, or Y's floor at Q's entry where that is more (the maintenance and the tolerance of `quoteAt(u, e_Q)`, rounded
  up); Y's ask on the piece, which binds X, is at most K's ask of X, or X's floor at P's entry (`quoteAt(u, e_P)`).
  As first built both read P's entry, R's; that is not Y's, and K chooses it (a match of two keys of its own, or a lie
  of its own on P nobody disputed): X's ask carried into R then held Y's withdrawals and bond without bound.
- **Who signs.** K always. X where P lacks the mark. Y where Q lacks it, and to leave less than 1 KAS of its margin in
  R or in Q' where Q is split (IR18-1: without it K could peel Y's position into pieces whose dues fall below the least
  payment).
- **What is written.** R at the first output of the id: P's fixed part; at K's letter Y's key, margin, ask (its piece
  of its ask of K), birth (9 bytes) and time, all from Q; at X's letter X's as in P; the position cooldown the later of
  both and of each landing and two max delays, as a merge writes it; P's periods; the count `1 + 1000 m`, `m` 1 where
  both were marked. Q', where `u < nq`, at the second output: Q's fixed part with `nq - u` units; K's and Y's margins
  and asks less their pieces; the same cooldown; Q's births, count, mark and both times; holding at least its two
  margins. The copy goes on.

**What it does not hold, and who does.** No price is read, so no script tells whether K's lines stand above their
lines: K's tool and loop sign only where both do at their reading (IR18-8), and only to send at once (IR18-3: a signed
out left standing is an option on K's limit for whoever holds it). K's loop keeps each out it sent, and one that has
not landed by its reading's time and max delay is killed, its coin spent to K's own key (review IR21-3). The stayers' loops liquidate K first where they can.

**Tickets** (`docs/DESIGN-LAYOUT-W3.md`, "As built, build BIRTH", rule 5). X's ticket on P fits R (its birth, time,
letter and leg's identity are P's). Y's ticket on Q fits R where Y's letter in R, K's in P, is its letter in Q, and Q'
always; K's tickets on Q fit Q'. Twins by descent: Y's one ticket fits both, and covers one of them; Y's loop's job
`exits` places one on the other in its first round after the split, and executes each ticket on the twin it covers
(review IR21-4, built after the review: `docs/DESIGN-SORT-LIVE.md`, "IR21-3 and IR21-4, built").

**The guarantee, measured** (`sort_engine.rs`, `out_random_at_41_prices`: 7,902 outs of 10,000 random pairs at 41
prices each, the least payment in): X short by at most 0.0995 KAS of its due, Y by 0.183 over its two positions (each
piece's due under 0.1 KAS where its whole was above), K above its two lines' worth by 0.0995. Never more than the least
payment a position.

**Sizes and stack.** 2,227 bytes compiled (2,171 before review A24H, 3,165 before the library compiled for size), 11 arguments. An out of equal sizes is 5,124 bytes (compute mass 8,524,
transient 20,496, storage 5,195; 0.0102 KAS at the relay floor), a split 5,211 (9,081, 20,844, 6,918; 0.0104 KAS). The
most stack a run asked: 183 of 244 (the budget 230).

## What the script is, and its entries

`KpfBiOut` takes a participant out of the middle of two bilateral positions of one market: K, long in one and short in
the other, against X and Y, who face each other after it. No price is read.

P is the position re-paired whole and Q the other, of P's units or more. R, the position of X and Y, is P with Y's key
at K's letter: P's leg, terms and letters, X's margin, ask, birth and time as in P, and Y's birth and time as in Q. Y's
margin in R is what R holds beyond X's margin: at least Y's margin on the piece of Q that leaves less K's locked gain on
it, so that Y is worth what it was at every price. Where Q has more units than P, the rest of Q stays a position of K
and Y (Q'), each margin less its piece (rounded down) and each ask less its piece's (the piece's rounded up). K is paid
the rest: it signs the whole transaction, so where its coins go is its own.

The pot rule: each stayer's new counterparty holds at least what K held against it, so each stayer is due no less at
every price than before, but for what the least payment moves.

**Entries.**

- `out(who, ageb, slotLen, terms, mp, lp, mq, lq, sk, sx, sy)`. K sends it. P is at `who[0]` and Q at `who[1]`. Each
  is shown by its moving part and its one leg. The transaction's lock time is at least `REST` (600 DAA) after both
  positions landed and at or after both position cooldowns and K's side times in both. `sk` is K's signature of the
  whole, `sx` X's and `sy` Y's, or 65 bytes of nothing. K signs always. X signs where P lacks the mark, Y where Q lacks
  it, and Y to leave less than `LEAST` (1 KAS) of its margin in R or in Q' where Q is split.
- `release(l, k)`. The copy lets go of what gathered in it, beside `KpfFeeSweep`.

**Reads.** Two bilateral positions, their moving parts of 183 bytes. Layouts: `docs/spec/forms.md`.
