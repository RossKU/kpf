# Goal: a clearing network of two-party accounts

A statement of direction, written 24 November 2026. It says where the design is meant to end, not what the scripts
do today; what exists is in `DESIGN-COMMITTEE.md` (sections 3b and 8a).

## What a user should get

1. **One account, one risk number.** Everything the user holds (spot, futures, options) is netted, and margin is asked
   for the net risk only.
2. **Any counterparty.** Entering and leaving a position does not depend on who is on the other side.
3. **One price.** Every market and every application reads the same signed price.
4. **Gains are usable.** A gain of one position is margin for another, or can be taken out, without closing.
5. **Default is handled in steps.** An account in trouble is reduced part by part; it is not forfeited whole.

These are the services of a clearing house. The goal is to give them with no clearing house: no operator, no object
that every user touches.

**Amended, 2 December 2026** (the founder's decision of that day; `DESIGN-BILATERAL.md` 11 and 13). The main path
is an account of two users who each post margin; a clearing party's shard is where nobody is on the other side,
and where a user wants all it holds counted together. In that main path:

- row 1 holds within an account (the legs two users have with each other), and a market at a time across a user's
  accounts by making its positions few. A user's legs of different markets with different users are not counted
  together: for that it uses a shard.
- row 3: every statement says a price of its own, within a tolerance of the committee's; the committee signs
  where a statement is disputed.
- row 4: a gain becomes usable by a mark, which the other side signs or which waits a dispute period.

The rows as first written above are what a shard gives, except the third: in both forms a statement says its
price, and the committee's signed price is read only where it is disputed (corrected the same day:
`DESIGN-SHARD-SERVICES.md`, its review).

## The form on Kaspa

A network of accounts, each between two parties. A few clearing parties (executors) stand in the middle; anyone can
be one.

| Service | Form |
|---|---|
| One account, one risk number | one UTXO between two parties: several legs, one margin, closed and liquidated on the whole |
| Any counterparty | a side is handed over without the party that stays; a clearing party takes the user's side at once |
| A leg moves between accounts | one transaction takes it out of one account and puts it into another, or does nothing |
| One price | the committee's signed price, read by spot, futures and options alike |
| Gains are usable | the entry is moved to a signed price, so that the gain becomes margin |
| Spot as margin | a token held in the account counts at a discount; a spot purchase and a futures sale in one transaction |
| Default in steps | legs are handed to a liquidator one at a time, at a discount |
| One bond behind many accounts | a clearing party's bond that many accounts refer to, and touch only at its default |

## The hard part

A clearing house posts no margin; between two parties both sides do. A clearing party's capital is therefore split
over its accounts, and this is the whole difference in capital efficiency. **One bond behind many accounts** is the
piece that closes it: with it a clearing party faces many users on little capital. It is the first thing to research.

## Order of work

**Said 3 December 2026** (the founder's decision; `DESIGN-WHOLE.md`, "Decided", 10): the first item below is
**deferred**. The design as it stands does not deliver one bond behind many accounts: a clearing party's
capital is either behind and then reached by a false statement or a lying committee (a shard as built), or
bounded and then paid out at a pace (an allowance), and at twice its requirement a shard saves no capital over
pairs. What a user has in its place: one margin between the same two parties across their legs; a purse of its
own behind its pairs, by the tool; a shard where it wants everything netted. The item stays here as the thing
still wanted.

1. One bond behind many accounts. *(deferred)*
2. Gains made usable; liquidation in steps.
3. More legs in an account.
4. Spot tokens as margin.
5. Options.

Each is an extension of the position as it is; none replaces it.

## Not goals

- A funding rate computed from the total open interest.
- An insurance fund shared by everyone.
- One pool that every trade touches.
- An operator, an admin key, or a party that must be trusted to stay.
