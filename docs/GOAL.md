# Goal: a network of positions between participants

A statement of direction, written 24 November 2026 and written again on 3 December 2026 without the frame of a
clearing house (the founder's word that day: that frame is off the goal). It says where the design is meant to end,
not what the scripts do today. The principles it rests on are `PRINCIPLES.md`; what exists is in the design papers.

## What a user should get

1. **One position, one risk number.** Everything the user holds (spot, futures, options) is netted, and margin is asked
   for the net risk only.
2. **Any counterparty.** Entering and leaving a position does not depend on who is on the other side.
3. **One price.** Every market and every application reads the same signed price.
4. **Gains are usable.** A gain of one position is margin for another, or can be withdrawn, without closing.
5. **Default is handled in steps.** A position in trouble is reduced part by part; it is not forfeited whole.

The goal is to give these between participants alone: no operator, no party in the middle, no object that every user
touches.

**Amended, 2 December 2026** (the founder's decision of that day; `DESIGN-BILATERAL.md` 11 and 13). The main path
is a position of two participants who each keep margin in it. A side keeps its margin behind, in its own reserve,
where it wants all it holds counted together. An order nobody matched is taken by whoever chooses to take it. In the
main path:

- row 1 holds within a position (the legs two participants have with each other), and a market at a time across a
  participant's positions by making its positions few. Its legs of different markets with different participants are
  not counted together: for that it keeps its margin in a reserve.
- row 3: every statement says a price of its own, within a tolerance of the committee's; the committee signs
  where a statement is disputed.
- row 4: a gain becomes usable by a mark, which the other side signs or which waits a dispute period.

The rows as first written above are what a reserve gives, except the third: in every form a statement says its
price, and the committee's signed price is read only where it is disputed.

## The form on Kaspa

A network of positions, each between two participants. Nobody stands in the middle by role. A participant that
keeps its margin in a reserve may face many others, and anyone may hold a reserve. What a participant chooses is two
switches: with a reserve or without, with a holding fee or without.

| Service | Form |
|---|---|
| One position, one risk number | one UTXO between two participants: several legs, one margin, closed and liquidated on the whole |
| Any counterparty | a side is handed over without the participant that stays; whoever chooses takes the side at once |
| A leg moves between positions | one transaction takes it out of one position and puts it into another, or does nothing |
| One price | the committee's signed price, read by spot, futures and options alike |
| Gains are usable | the entry is moved to a signed price, so that the gain becomes margin |
| Spot as margin | a token held in the position counts at a discount; a spot purchase and a futures sale in one transaction |
| Default in steps | legs are handed to a liquidator one at a time, at a discount |
| One bond behind many positions | a participant's reserve that many of its positions refer to, and touch only at its default |

## The hard part

Between two participants both sides keep margin in the position. A participant that faces many others therefore
splits its capital over its positions, and this is the whole difference in capital efficiency. **One bond behind many
positions** is the piece that closes it: with it a participant faces many on little capital. It is the first thing to
research.

## Order of work

**Said 3 December 2026** (the founder's decision; `DESIGN-WHOLE.md`, "Decided", 10): the first item below is
**deferred**. The design as it stands does not deliver one bond behind many positions: a reserve's capital is
either behind and then reached by a false statement or a lying committee (a reserve as built), or bounded and then
paid out at a pace (a payout limit), and at twice its requirement a reserve saves no capital over positions with both
margins in them. What a participant has in its place: one margin between the same two participants across their
legs; an auto top-up of its own behind its positions, by the tool; a reserve where it wants everything netted. The
item stays here as the thing still wanted.

**Said 3 December 2026**: the skeleton comes before features. The four combinations of the two switches are chosen
from one entrance (`DESIGN-SWITCHES.md`).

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
- A party that stands in the middle by role (not: a house, a dealer, a clearing party).
