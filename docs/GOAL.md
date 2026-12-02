# Goal: a clearing network of bilateral positions

A statement of direction, written 24 November 2026. It says where the design is meant to end, not what the scripts
do today; what exists is in `DESIGN-COMMITTEE.md` (sections 3b and 8a).

## What a user should get

1. **One position, one risk number.** Everything the user holds (spot, futures, options) is netted, and margin is asked
   for the net risk only.
2. **Any counterparty.** Entering and leaving a position does not depend on who is on the other side.
3. **One price.** Every market and every application reads the same signed price.
4. **Gains are usable.** A gain of one position is margin for another, or can be withdrawn, without closing.
5. **Default is handled in steps.** A position in trouble is reduced part by part; it is not forfeited whole.

These are the services of a clearing house. The goal is to give them with no clearing house: no operator, no object
that every user touches.

**Amended, 2 December 2026** (the founder's decision of that day; `DESIGN-BILATERAL.md` 11 and 13). The main path
is a bilateral position of two users who each post margin; a clearing party's reserve is where nobody is on the other side,
and where a user wants all it holds counted together. In that main path:

- row 1 holds within a position (the legs two users have with each other), and a market at a time across a user's
  positions by making its positions few. A user's legs of different markets with different users are not counted
  together: for that it uses a reserve.
- row 3: every statement says a price of its own, within a tolerance of the committee's; the committee signs
  where a statement is disputed.
- row 4: a gain becomes usable by a mark, which the other side signs or which waits a dispute period.

The rows as first written above are what a reserve gives, except the third: in both forms a statement says its
price, and the committee's signed price is read only where it is disputed (corrected the same day:
`DESIGN-SHARD-SERVICES.md`, its review).

## The form on Kaspa

A network of positions, each between two parties. A few clearing parties (participants that hold a reserve and take
the other side of what comes) stand in the middle; anyone can be one. [Corrected with the vocabulary of 3 December
2026: the line said "clearing parties (executors)"; an Executor carries trades and watches statements, and holds no
position.]

| Service | Form |
|---|---|
| One position, one risk number | one UTXO between two parties: several legs, one margin, closed and liquidated on the whole |
| Any counterparty | a side is handed over without the party that stays; a clearing party takes the user's side at once |
| A leg moves between positions | one transaction takes it out of one position and puts it into another, or does nothing |
| One price | the committee's signed price, read by spot, futures and options alike |
| Gains are usable | the entry is moved to a signed price, so that the gain becomes margin |
| Spot as margin | a token held in the position counts at a discount; a spot purchase and a futures sale in one transaction |
| Default in steps | legs are handed to a liquidator one at a time, at a discount |
| One bond behind many positions | a clearing party's bond that many positions refer to, and touch only at its default |

## The hard part

A clearing house posts no margin; between two parties both sides do. A clearing party's capital is therefore split
over its positions, and this is the whole difference in capital efficiency. **One bond behind many positions** is the
piece that closes it: with it a clearing party faces many users on little capital. It is the first thing to research.

## Order of work

**Said 3 December 2026** (the founder's decision; `DESIGN-WHOLE.md`, "Decided", 10): the first item below is
**deferred**. The design as it stands does not deliver one bond behind many positions: a clearing party's
capital is either behind and then reached by a false statement or a lying committee (a reserve as built), or
bounded and then paid out at a pace (a payout limit), and at twice its requirement a reserve saves no capital over
bilateral positions. What a user has in its place: one margin between the same two parties across their legs; an
auto top-up of its own behind its bilateral positions, by the tool; a reserve where it wants everything netted. The
item stays here as the thing still wanted.

1. One bond behind many positions. *(deferred)*
2. Gains made usable; liquidation in steps.
3. More legs in a position.
4. Spot tokens as margin.
5. Options.

Each is an extension of the position as it is; none replaces it.

## Not goals

- A funding rate computed from the total open interest.
- An insurance fund shared by everyone.
- One pool that every trade touches.
- An operator, an admin key, or a party that must be trusted to stay.
