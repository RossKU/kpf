# Two users in one account as the main path (on paper; 2 December 2026)

Status: a design on paper and models (`crates/kpf-protocol/tests/research_bilateral.rs`,
`research_netting.rs`). No script, no command. Read once on paper: **not fit to build** (section 8). It follows the founder's words of 2 December 2026:

- "The base is two who each post margin; a shard is brought in where there is nobody on the other side. About
  nine to one."
- "A side is replaced, shard or no shard: that is a must."
- "What a winner is not paid: a guarantee bought of a shard looked clean. For 100 %, so many percent."
- "Positions are tidied in stages where there is a sort."

## 0. What stands today, and why this is written

Since 25 and 26 November every account is a **covered** account: its user's coins and legs on one side, a
shard's books on the other (`ARCHITECTURE-CLEARING.md` 11 to 15). The form of two users (a **two-party**
account: two keys, two margins, a moving part of 138 bytes) is in the model and in the statements of kinds 1 to
4, and nothing opens one: "an account that no shard covers has no opening" (6b). The board (`KpfTOffer*`,
`KpfTBid*`, `KpfTMeet`, `KpfTHit`, `KpfTMeetPart`) takes a covered account of one leg only. What the founder
describes is the position family's shape (orders matched between two users; an Executor takes a side where
nobody does), which left the library on 29 November and is frozen.

So the ratio built is ten shards to nothing, and the one meant is one to nine. What follows makes the
two-party account the form an order becomes, and gives a shard two smaller roles: the taker where nobody is
there, and the seller of a cover.

## 1. Why two forms, and what each is for

| | Two-party account | Covered account (a shard on the other side) |
|---|---|---|
| Who must exist | two users of opposite views | somebody with capital that takes every user |
| Coins held for a matched pair | the two margins | the two margins and the shard's requirement (6.26 % of a side where set off) |
| A loss beyond a margin | the winner is not paid it (section 4) | the shard pays first |
| A third signature | none | the owner's, at every entry |
| One user's legs with many others, counted together | no: an account is of two | yes: that is what a shard's books are |
| Whoever has a privilege | nobody | the owner (reviews 37 to 41: an owner with accounts of its own) |

A market that asks nobody's capital but its users' begins with two users. A shard is then what it is good at:
one party that carries what does not match, netted in its books, and that sells what a two-party account
lacks. Which share each takes is the market's to find; nothing here fixes it.

## 2. The life of a two-party account

Road taken (after an inventory of both bodies of code, 2 December): the two-party account is completed inside
the account family, and the position family's logic is carried over as new scripts that take 138 bytes and pay
at the account family's places (`-4*j`). Not: un-freezing the position family (two legs, whole liquidation, no
option, answers of 9 to 13 kB, F41 open, the other family's places).

| Step | What exists | What is to be written | Who signs |
|---|---|---|---|
| An order | the position family's `KpfTPlace` (a pattern) | an order object: a way, units, a price, the margin it brings, the least margin it asks of the other side, an end (GTD, KOB's soft end), a least fill | its user |
| Two orders that cross become an account | `KpfTMatch` (a pattern: nobody signs, one transaction) | the match into a two-party account; a part of an order stays | nobody; whoever sends is paid a tip |
| An order met by nobody | `exec-run --do take` (a pattern) | a shard's owner takes it into a covered account (section 5), or a maker's order does | the taker |
| Margin added | `KpfTAddC` (covered) | the same for 138 bytes; it also cures a step that is stated | whoever adds |
| A gain taken out | kind 2 and its answers (in the library; engine only) | a run on a node | the side |
| Closed by both | `KpfTBoth` (a pattern) | the same for an account of several legs | both |
| Closed alone | kind 4, a leg at a time | the end of an account whose last leg left | the side |
| **A side replaced** | `KpfTNovate`, `KpfTReplace`, `KpfTLeave` (patterns); `KpfTPass` (covered) | section 3 | the one that leaves, or nobody |
| Stepped | kind 3 (in the library; engine only) | the cure above | anyone |
| Tidied | `merged`, `folded`, `novated` (patterns) | section 6 | nobody |

Known holes of the two-party form that this must close before a node: a statement that stands keeps every
other change off the account (M1: the account's time, which solved it for a covered account, is to be given to
138 bytes); an account of no leg has no end; F58; F102; an option leg has no last day.

## 3. A side is replaced: a must, in both forms

An account is of two, and a user leaves without asking the other. Three cases, one rule:

- **A user's side of a two-party account** goes to whoever takes it (an order that closes is met by an order
  that opens: one transaction closes one and puts the newcomer in its place, as `KpfTReplace` did). The one
  that stays is asked nothing and is no worse: the newcomer brings at least the margin the stayer's order asked
  ("the least margin of the other side"), and the leaver is paid or pays the difference to the price.
- **A user's side of a covered account**: as today (a hand-over, an offer taken).
- **A shard's side** goes to a user: the owner that took an order because nobody was there offers its side on
  the board, and whoever takes it makes the account a two-party one (the shard's row is reduced in the same
  transaction; the newcomer posts its margin). This is what keeps a shard at one part in ten: it holds a side
  until somebody comes. The other way (a user's counterparty leaves and nobody takes its side) a shard's owner
  may take it.

So the board has one kind of thing on it, "a side of an account, for a price", whoever holds the other side;
an order says what other sides it accepts (section 5).

## 4. What a winner is not paid

In a two-party account what a side is due is held within the pot: `due = clamp(margin + gain, 0, pot)`. A
price that passes the loser's margin between two visits leaves the winner short of the rest. Three means, each
doing something else.

**(a) The stop's depth.** A side is stepped when its margin is down to what the terms leave. The runs' terms
(5 % and 0.5 %) step a side once it lost about 18 % of its margin, with 4.5 % of the worth left; terms for a
hundred times step at 50 % lost with 0.5 % left. A shallower stop is the founder's "only as shallow as 20 %".
The model (20,000 accounts a row; the price walks as the feed did until a jump at a time nobody chose):

| terms | a jump of 2 % | of 5 % | of 10 % | accounts still open at the jump |
|---|---|---|---|---|
| 18 times, stepped at 18 % lost | nobody short | short on 14 % of the accounts, 0.03 % of the worth at the mean | all short, 4.5 % | 10 % |
| 50 times, stepped at 20 % lost | short on 41 %, 0.07 % | all short, 3 % | all short, 8 % | 2.5 % |
| 100 times, stepped at 50 % lost | all short, 1 % | 4 % | 9 % | 3.3 % |
| 100 times, stepped at 20 % lost | all short, 1 % | 4 % | 9 % | 1.1 % |

What the depth buys is against a walk, not against a jump: a jump leaves the winner short by the jump less the
loser's margin, whatever the stop. What a shallow stop changes is how many accounts are still open (at a
hundred times one in a hundred lasts a day): a market of small lots at a high leverage is a market of short
lives, which is what its users come for.

**(b) The bound said.** A two-party account is a contract that pays no more than the other side's margin.
That is read before entering (an order says the least margin it asks of the other side; the board shows what a
side's counterparty holds), and it is what a user of small lots at a high leverage buys: the most it loses is
what it put in, and nothing is asked after. No rule changes; the tool says it.

**(c) A cover bought of a shard** (the founder's choice of the day). A side that wants what (b) cuts buys a
cover: where its account ends with the other side's margin short, the cover pays the rest, up to its cap.

- **A cover is a ticket.** A shard's owner writes tickets in one transaction of its own (so many, each of a
  cap, of a market and a season), and the shard's books count the caps written: its requirement is asked on
  them. Tickets are offered on the board for a premium. A user's account takes a ticket when it is opened or
  later (the ticket names the account's side); no transaction of a user touches the shard. A ticket is shown
  to the shard only where it pays: **the bond is touched at a default and at nothing else**, which is the row
  of the goal that was never had ("one bond behind many accounts, touched only at its default"), and the count
  that research B1 could not have without an object every account touches is had by writing the tickets
  beforehand.
- **What it pays**, in the model, of the worth of the account, at one jump:

| terms | a jump of | the winner is short | a cover capped at 1 % pays | at 2 % | at 5 % |
|---|---|---|---|---|---|
| 100 times | 2 % | 1 % | 0.91 to 0.97 % | all | all |
| 100 times | 5 % | 4 % | 1 % | 2 % | all |
| 100 times | 10 % | 9 % | 1 % | 2 % | 5 % |
| 18 times | 10 % | 4.5 % | 1 % | 2 % | 4.47 % |

  So "100 %" is a cap as large as the jump one wants to be whole through, less the other side's margin; and
  its fair premium a season is how often such a jump comes in a season times what the ticket pays. The feed's
  log (40 hours) has no jump: the premium is a seller's number, and the board is where it is found.
- **What a shard holds for tickets.** The tickets of one way pay together at a jump that way, and those of
  the other way do not: the requirement is on the larger of the two ways' caps. Against carrying the legs
  themselves it has no inventory to hedge and signs no entry: less capital and less work, which is what would
  have more parties open one.
- **A lie of the committee** makes a false shortfall and has tickets paid: that is coins out of a shard, and
  15.29's bucket bounds it as it bounds every other. In the two-party account itself a false price moves coins
  only between the two: whoever signs it must be one of them, and takes the other's margin at the most.

Not known: what a shard is asked a ticket (the rate on the caps; a model with jumps that come together across
markets, which every market quoted in KAS has); a ticket whose account was handed on (it follows the side, or
ends); who writes the true price a ticket's payment is held to (a statement, disputed as any).

## 5. One board

An order says a way, units, a price, the margin it brings, and what it accepts on the other side:

- a user's order (a two-party account is made), with the least margin asked of it;
- a shard's side (a covered account), of shards whose terms pass what the order says (the maintenance rate and
  the tolerance at the least; a holding fee at the most; the committee);
- with a ticket or without.

A market order takes the rows it accepts best first, one transaction a row, as 15.28. Where nothing it accepts
stands, it rests, or it is refused: the user's choice.

## 6. Positions made few by a sort

A user that trades often has many accounts with many others. Three rules, each a transaction nobody signs
(whoever sends is paid a tip), applied in rounds after sorting by the two users:

1. the accounts of the same two users, the same market and way, are one (the entry the mean of the entries,
   rounded against whoever asked nothing);
2. the two ways between two users leave the difference, and the entries' difference is paid;
3. a user that is long with one and short with another goes out of the middle for the units both have: the two
   that stay face each other, and the one between settles the difference of the two entries.

In the model (300 books of 20 to 200 positions among three to eight users) two rounds at the most leave every
user on one side only and a position a pair of a long user and a short one (15 at the most, of 200), and after
every round every user has the units it had and is worth what it was at every price. A square of four (two
long, two short, all facing) stays: taking it out would have two users face who did not.

What the model does not have: margins. Rule 3 gives a stayer another counterparty: it is the replacement of
section 3, and holds what that holds (the newcomer's margin at least what the stayer asked). This is where
the position family's high findings were (F15, F16, F18: a pot of several legs divided with nobody signing) and
where F41 is still open: rules 1 to 3 are for accounts of one leg first.

## 7. What is cut, and the order

Cut from the first writing: an account of several legs matched or replaced by nobody's signature (one leg
first; several legs by both signatures); a ticket that pays into an account still open; tickets across
markets.

Order, each read by a reviewer before the next: (1) this paper; (2) the order object and the match into a
two-party account of one leg, margin added, closed by both, at the engine; (3) a side replaced, both forms,
and the board over both; (4) M1, the cure, the end of an account of no leg; (5) the three rules of section 6
for one leg; (6) the ticket; (7) a node.

The bytes of 138 and 171 mean different things at the same places (121 and 130: two asks, or a count and a
time). Every script that is to take both says which it reads by the length it is shown, and the reviewer of
each step is asked that first.

## 8. After the first review: not fit to build, and a third shape (2 December 2026)

**The review** (one reviewer, on paper; findings B1 to B17): not fit to build. In short: a cover is paid on
numbers the two holders of an account choose (their entry, their margins, their committee and periods, the
moment a cover is taken, a loser nobody steps: B1, B2, critical); the requirement on covers is the sum of the
two ways and not the larger (B3); a shard's side handed to a user is a draw by another name (B4); a side
replaced is to be a hand-over, the key alone changing, and not a strike again (B5); a lie of the committee
takes the margins of every user that faces the liar, which 15.29's bucket does not bound (B6); the form goes
against the goal's first and fourth rows (B7); the models leave out margins (B8), the overshoot at a visit and
the band (B9); a cover is what the research of 25 November called a reserve an account, which saves nothing
against asking the other side for that margin (B13). Sections 3 to 6 stand as first written, with these
against them; none is answered here yet.

**B7, said plainly.** A user long with one and short with another has no risk, and two margins: each account
is a box of its own, the other user of one cannot reach what the first is owed in the other, and a script
reads only what it spends. Counting a user's boxes together asks an object all of them touch: a pool (not a
goal), or a party in the middle (a shard).

**A third shape: a box a user** (asked by the founder: can it be solved at the root). A user's coins are in
one box of its own, with books as a shard has them (its units each way, a market a row); a position is a line
between two users' boxes; what a box is asked is counted on its lines together. Every user is then what a
shard is, and a shard is a box with many lines: one form, and the ratio of nine to one is of sizes.

The same positions in the three shapes (`research_netting.rs`: 40 users, 120 lines, 200 books; a margin of
5.5 % on what a user's units come to together; a shard holding 6.26 % of a side; every line settled at a
jump, a box that cannot pay all paying each line one share, and so on until the payments stand):

| users that trade both ways | coins asked, of the lines' worth | a jump of 10 %: not paid | to how many of 40 | short for another's failing | a jump of 20 %: not paid |
|---|---|---|---|---|---|
| A. an account a pair | 11.0 % | 4.50 % | 38 | none | 14.50 % |
| B. a hub (a shard) | 13.7 % | nothing | none | none | nothing |
| C. a box a user, nothing asked on the gross | 4.0 % | 2.55 % | 35 | 3.4 | 9.02 % |
| C. a box a user, 1.75 % on the gross | 7.5 % | 0.49 % | 25 | 0.8 | 5.19 % |

| users of one way each | coins asked | a jump of 10 %: not paid | a jump of 20 %: not paid |
|---|---|---|---|
| A. an account a pair | 11.0 % | 4.50 % | 14.50 % |
| B. a hub (a shard) | 20.8 % | nothing | 6.49 % |
| C. a box a user, nothing on the gross | 11.0 % | 4.50 % | 14.50 % |
| C. a box a user, 1.75 % on the gross | 14.5 % | 2.75 % | 12.75 % |

What it says:
- **Counting together is itself what protects.** Where users trade both ways, an account a pair has every
  line's loser pay out of that line's margin and every line's winner wait on it: what is not paid is of the
  gross. A box pays and is paid on what its lines come to: a third of the coins, and less left unpaid.
- **It has a price: a failing is passed on.** A box that is owed by one that fails cannot pay its own lines:
  three users of forty are short for another's failing at a jump of 10 %, where in an account a pair nobody
  is (a loss stops at the two). A rate on the gross buys most of it back.
- **Where every user is of one way there is nothing to count**, and a box is an account a pair to the unit.
  Then only somebody's capital in the middle pays what a jump takes, and a hub asks twice the coins.
- A hub is the shape that leaves least unpaid and asks most. It is a box a user where one box has every line.

**What is not known of a box a user**, each a question for the next round and none answered:
- a line is opened and settled by a transaction that spends two boxes: whether two orders can be matched by
  nobody's signature into both, and what a box busy with its own lines costs its other lines;
- a gain counted before it is paid is a promise of another box: whether a box may open lines on it, or only on
  coins, and how often lines are marked so that the difference is small;
- who watches a box and calls it, and what its lines are closed at;
- a side replaced puts a line on another box: what the one that stays is promised of the box it is given;
- the committee's lie (B6) is as in the other shapes.

Nothing of this section is decided. The founder's word of the day: it is research still; several things are
to be thought through.

## 9. The second round: the root answer is not a third shape (2 December 2026; models; read once: **much of it does not stand as written, 9.8**)

The five questions of section 8 were gone into by models. What came out is that a box a user is not needed for
what it was asked for.

**9.1 An account a pair, its positions made few, is a box a user without the failing passed on.** The fifth
row of `research_netting.rs`: section 6's rules applied until no user is long with one and short with another.

| users that trade both ways | coins asked | a jump of 10 %: not paid | short for another's failing | a jump of 20 %: not paid |
|---|---|---|---|---|
| an account a pair, as entered | 11.0 % | 4.50 % | none | 14.50 % |
| **an account a pair, the positions made few** | **4.0 %** | **1.64 %** | **none** | **5.25 %** |
| a box a user, nothing on the gross | 4.0 % | 2.55 % | 3.4 users of 40 | 9.02 % |
| a box a user, 1.75 % on the gross | 7.5 % | 0.49 % | 0.8 | 5.19 % |
| a hub (a shard) | 13.7 % | nothing | none | nothing |

A user that is long with one and short with another is what makes a box worth having, and it is what going out
of the middle removes. Made few, the coins are a box's to the unit (asserted in every world), less is left
unpaid than in a box (nobody stands between two that fail), and nothing is passed on. What a box would still
have: legs of different markets with different users counted together. Its price is a failing passed on and a
price at every change of a line (a box's requirement is of all its lines, so nothing is handed over at once).
**Not pursued.**

**9.2 Whoever stays is no worse: the rule.** What a side is due is held within the pot, so a side is no worse
at any price where the pot it faces is no smaller. For one that goes out of the middle (short to A at e1, long
from B at e2; B settles the entries' difference with it out of its margin): B's margin after is at least what
the one between held against A, and A's margin at least what it held against B and the difference. Nothing of
it reads a price. In the model (`out_of_the_middle`: 100 books of 150 lines of one unit among ten users,
entered along a walk of the price, margins at one rate) every line that went was checked at every price, the
two that stay due no less and no coin made or lost. This is also a replacement's rule (the review's B5): a
hand-over, the key alone changing, is the case where the margin and the entry are those that were.

**9.3 A mark.** As entered, 91 % of the units a user held both ways went out of the middle (a pair of lines
goes only where the one between bought no lower than it sold; a user with many lines finds such pairs for
most). After a mark (a line settled to the price of the moment, the gain paid out of the pot to its side, the
margins at the rate again) 97 % went. A mark is also what makes a gain usable against another user (the goal's
fourth row): it is the winner's own from then. It asks a price: the two sign, or it is stated and waits its
period. How often, and who is paid to do it, is not chosen.

**9.4 A lie of the committee (the review's B6).** The committee signs only where a statement is disputed. What
a statement pays its winner beyond the winner's own coins, **where a signed price answered a dispute of it,
matures after the time a price can be charged in (24 epochs) and is void where that price is judged false
before**; what no price was signed for is paid at once. Every case (`settle`, sixteen of them):

| the statement | disputed | the quorum | charged in time | taken by a lie | an honest winner waits |
|---|---|---|---|---|---|
| true | no | | | nothing | no |
| true | yes | | | nothing | two hours |
| false | no | | | the gain | |
| false | yes | honest | | nothing | |
| false | yes | lies | yes | **nothing** | |
| false | yes | lies | no | the gain | |

A quorum that lies then takes nothing of an account of two where somebody disputes and somebody charges; what
is left is the game of statements itself (somebody has to watch) and a charge nobody files. The cost is two
hours for an honest winner whose true statement somebody disputed, and the disputer lost its bond for it. This
is no cap and needs no count. Whether it replaces 15.29's bucket for a shard, or stands beside it, is to be
compared: a shard pays on statements nobody disputes too (its owner's own).

**9.5 What a shard is for, after this.** Users of one way each have nothing to make few: the two bottom tables
of section 8 are an account a pair's to the unit, and only capital in the middle pays what a jump takes. That
is the shard's place: whoever carries what does not match, and whoever sells a cover. The cover of 4(c) as
the review leaves it: taken only by a statement at a committee price that shows both sides at their
maintenance; of a committee and terms it names; paying what is lost beyond a deductible counted from the price
it was taken at, less the band; the requirement on the sum of the two ways; the shard may state the end of an
account whose loser stands below nothing. Not modelled again here.

**9.6 The goal's rows in this form.**

| Row | How |
|---|---|
| One account, one risk number | the legs two users have with each other are one account; a user's lines of one market with many users become what they come to together by going out of the middle. Not: legs of different markets with different users |
| Any counterparty | a side is handed over, the key alone changing (9.2) |
| Gains are usable | a mark (9.3) |
| Default in steps | kind 3, as it is |
| One bond behind many accounts | a shard's cover, written beforehand and shown at a default only (4c, as 9.5 corrects it) |

**9.7 Still not known.**
- Going out of the middle and a hand-over on an account that carries a statement (M1), and by nobody's
  signature where the account has several legs (the first review's B8: one leg first).
- A mark's cadence and its fee; a mark both must sign is refused by whoever lost.
- Where most users are of one way, which is what a market of small lots at a high leverage may be, an account
  a pair leaves a jump unpaid as in section 8 and nothing here changes it but a shard.
- The payment that waits: whether two hours hold a judge's verdict, and what a winner does meanwhile with a
  position it believes closed.
- The cover's premium, the rate a shard is asked on covers, a jump in every market at once.
- No script, no node. The models are of one market, one unit a line, margins at one rate.

**9.8 The second review: what does not stand** (one reviewer, on paper, with a copy of the models of its own
that gives the same 91 % and 97 %; findings C1 to C11). Its verdict: no; "pairs made few in place of a box"
holds on the coins only. Said as it is:

- **C1 (high): 9.1's "less left unpaid" was the measure's doing.** An account a pair and a box were counted a
  line at a time (a user long with one and short with another counted short on the one line while whole on
  the two); made few and the hub were counted a user at a time. By one measure, a user at a time
  (`short_of_users`; now the model's, and asserted): an account a pair as entered, made few, and a box a user
  with nothing asked on the gross leave **the same** unpaid, to the unit: what the users that lost did not hold
  (1.64 % at a jump of 10 %, 5.25 % at 20 %, for users that trade both ways; 4.50 % and 14.50 % for users of
  one way). So section 8's "counting together is itself what protects" is withdrawn. What making few gives is
  coins: 11.0 % asked becomes 4.0 %. What a box changes is who is short.
- **C2 (high): going out of the middle as modelled drops refusals the position family's `novated` has**: the
  one between may be left owing coins in a transaction nobody signs (in the model 29 of the moves, 49 after a
  mark); the tip of whoever sends; one market and the same terms; the asks the new account carries.
- **C3 (medium): "the pot no smaller" is of a side's due at a price only.** Not of: an end with no price (a
  side's margin back: the one whose entry moved gets less by the difference); a cover counted from a price;
  who one is put to face (a signature it needs, a dispute at every statement); the one between, which loses
  that it could lose no more than it put in.
- **C4 (high): 9.3's 97 % is the model's assumption.** Its mark has the loser bring its loss in again. The
  mark that exists (`marked`) asks nothing brought in; with that, about 90 % goes, less than as entered.
  Nothing forces a side to add coins; one that does not is stepped, which ends the other's line as well.
- **C5 (critical): two hours do not hold a verdict.** A judge's round is twelve hours (`JudgeParams`: 432,000
  DAA) after a contest that may take one. A payment that matures at 24 epochs is paid before any price can be
  judged false: 9.4's row "lies, charged in time: nothing" cannot happen as written. **15.29 has the same
  error** (its lie of 24 epochs): corrected there.
- **C6, C7, C8 (high, high, medium): 9.4 as it would be built, and what its table leaves out.** Nothing records
  which signed price answered a statement, and what settles a charge spends it (no lasting word that a price
  was false). Left out: the liar disputes a TRUE statement and a lying quorum upholds the dispute (the honest
  one loses its bond and its act is undone; nothing waited); the quorum stays silent (the point lapses, both
  bonds return, every step of a colluding loser is held off for nothing); what follows a lie before it is void
  (a false take cuts a margin now, a true step follows and is paid). And every honest gain is held thirteen
  hours for one bond.
- **C9 (medium): 9.6 says more than is had.** Unmet: the first row but for one market and accounts of one
  leg; a hand-over of a two-party account (no script); "one price" where every statement says its own within
  the tolerance; a gain usable only by the loser's signature or a period; a step ends the winner's line.

**What stands of this section**: the coins (9.1's first two rows); the algebra of 9.2 for a side's due; that a
failing is passed on in a box and not in an account a pair; 9.5.

**The three questions for the next round** (the reviewer's): (1) with the refusals of `novated` and no coins
brought in, how much goes out of the middle, and who is to force a side to add; (2) how long a payment waits
and what lasting object says "judged false", or whether 15.29's bucket stays (at the judge's round as it is:
see there); (3) what protects an honest side where the liar disputes, where the quorum is silent, where a step
follows a lie; and whether a step hands the leg to whoever steps instead of ending the winner's line.

## 10. The third round: the three questions (2 December 2026; models in `research_round3.rs`; read once: **only 10.2 stands, and for an account of one futures leg: 10.5**)

**10.1 How much goes out of the middle, with the refusals and the mark that exists.** `novated`'s refusals
are in the rule now: neither that stays is worse (9.2), the one that stays short keeps a margin above nothing,
and the one between takes a tip's worth at the least out of its own two lines (so it brings no coin). One
market and one terms are the model's. Of the units a user held both ways (100 books of 150 lines among ten
users, entered along a walk of 1 % a step, margins 5.5 %, maintenance 5 %):

| as entered | after the mark that exists (`marked`: nothing brought in) | after a mark the loser tops up |
|---|---|---|
| 91 % | 91 % | 91 % |

A mark changes nothing here: a side that the price moved half a percent against is below its maintenance, and
a line with such a side is not marked, it is stepped. So the answer to "who forces a side to add": nobody, and
nothing needs to: nine units in ten go as they are, and what does not go is a line whose one between sold
lower than it bought back, which waits for the price or for a step. 9.3's 97 % is withdrawn. The coins: 11.0 %
asked as entered, 4.0 % were all to go, about 4.7 % at nine in ten.

**10.2 A step hands the loser's side on.** Today a step ends a leg, and in an account of two that ends the
winner's line (the review's C9, the goal's fifth row: "legs are handed to a liquidator one at a time, at a
discount"). On paper: the loser stands below its maintenance and above nothing at the stated price; whoever
steps takes its side at the entry it had and brings the margin that leaves the side at the rate at that price;
the loser is paid what it had left less the fee; the fee is the stepper's. In the model (20,000 steps): the
winner's line goes on, the pot it faces is larger, it is due no less at any price (9.2's rule again); whoever
steps is the fee better off, to the unit; no coin is made or lost. **Past the loser's margin nobody takes the
side for nothing**: the line ends as today and the winner is paid the pot, or a cover pays whoever steps what
is missing, which is where a cover fits best: it buys the line's going on, not a payment after its end.

**10.3 A lie, a silence, and how long a payment waits.** The rule, corrected for the judge's round: what a
SIGNED price moves (a gain to a statement it upheld, a bond to whoever it found for) is held 156 epochs
(thirteen hours: a contest's hour and a round of twelve) and is void where that price is judged false, shown by
the slash that names it. A point nobody answers lapses as today. Every case (`ends`: who lies, whether the
statement is disputed, the quorum honest, lying or silent, charged or not):

| | the quorum honest | lies, charged | lies, not charged | silent |
|---|---|---|---|---|
| a false statement nobody disputes | the gain is taken (somebody has to watch) | the same | the same | the same |
| a false statement, disputed | nothing taken | **nothing taken** | the gain and the bond | nothing taken |
| a true statement a liar disputes | nothing taken; the honest side waits 13 h for the bond it won | nothing taken; **its act held off** | the bond; its act held off | nothing; **its act held off** |

So with the rule a liar ends with another's coins in two ways only: a false statement nobody disputed, and a
lying quorum's price nobody charged. What no rule on payments reaches is **an honest side's true act held
off** (a step on a loser, a gain taken) for as long as a quorum lies or a third of it is silent: no coin is
taken, and a position stays open that should have been stepped or closed. What that costs is how far the price
goes meanwhile, within what the loser holds: on the feed's log (43 hours) over thirteen hours 0.94 % of the
worth at the middle, 3.62 % at the 99th of a hundred, 4.35 % at the most; a silence lasts as long as it is
kept. This is `DESIGN-COMMITTEE.md` 7's "a third of the weight can stop every market", unchanged.

To be had for it, none of which exists: the signed price that answered kept in the statement's state; a
script that holds what it moved; a slash that leaves a word of what it judged (or is cited as a transaction
the chain accepted, as `KpfTCite` cites). And the cost: a winner whose true statement was disputed waits
thirteen hours for what the price moved, with the disputer's bond for the wait. A judge's round of an hour
would make it two.

**10.4 Against 15.29's bucket.** The bucket bounds what leaves a shard whether or not anything was disputed
(a shard's owner states for itself and nobody may be there to dispute); the wait bounds what a disputed
statement moves, anywhere. A shard needs the first; an account of two is served by the second. With the
judge's round at twelve hours the bucket asks a stake of a fifth of the gross; the wait asks no stake and
thirteen hours of a disputed winner.

**Still not known after this round**: a silence (10.3); the cover as 9.5 leaves it and as 10.2 would use it;
several legs; an account that carries a statement (M1); who pays for a hand-over's sending; no script, no node.

**10.5 The third review** (one reviewer, with copies of the models of its own; D1 to D14). Only 10.2 can
stand, for an account of one futures leg. Said as it is:

- **10.1 does not stand** (D1 to D4). The model did not use `novated`'s rule but 9.2's (the pot no smaller);
  `novated` holds a stayer to what it ASKED of the other side, and how much goes is decided by that ask. Nine
  lines in ten of the model had a side below its maintenance at the last price and would have been stepped, not
  made few. The text had the direction wrong (a pair goes where the one between sold LOWER than it bought back;
  one that gained cannot leave under the pot rule). "About 4.7 %" was computed by no model. Counted again in
  section 11.
- **10.2 stands for one leg** (D5 to D7). In an account of several legs on one margin a leg handed on splits
  the winner's margin in two accounts, each counted alone. Whoever steps gains the fee and the band of the
  stated price besides (it will state at the band's edge), must bring the rate of the worth and carry the side
  (in a jump, steps are held by what steppers have free), and a cover that pays less a band and a deductible
  leaves it short. Whether today's step, which ends the line, stays beside it is not decided.
- **10.3 does not stand** (D8 to D11, the first critical). Thirteen hours is the EARLIEST verdict: every change
  of the lead in a judge's dispute begins its round again, a stake that is charged "waits for its verdict
  however long the dispute runs", and whoever lied answers a contest with a larger stake: a payment held a
  time, any time, is paid before the verdict. Nine late charges hold a slash off. Only coins paid out can be
  held: a take moves margins, a step hands a side on, and what follows a lie in those thirteen hours is not
  undone by a void. Cases the table left out: a loser that restates for nothing where the quorum is silent and
  is never stepped (M1 again); any watcher holding any true gain thirteen hours for one bond; lies within the
  committee's own tolerance and a statement's, which are never charged; a lying quorum between two honest
  sides. The test asserts its own table and models no mechanism.
- **10.4 and 15.29's correction** (D12): "a fifth of the gross" is of one judge's round and of the worst
  thirteen hours of one path of forty; a lie that lasts longer takes a refill an epoch more; "the wait asks no
  stake" left out the judge's stake a contest asks.
- **`research_cover.rs`** (D13): its numbers are the jump law's (thinning as the square and not the cube: ten
  times the premium at 18 times); "one jump a week" is a guess; a step waits its lateness and its dispute
  period, which at a hundred times is what a cover pays; its second test asserted nothing. Corrected in the
  model: the law is a parameter and both are printed; the empty test is gone.

## 11. Where the research stands (2 December 2026, after five reviews; the fourth and the fifth read this section and their edits are in it)

Nothing below is built. "A model" is a test of `crates/kpf-protocol/tests/research_*.rs`: one market, lines of
one unit, margins at one rate, no account under a statement.

**11.1 How much goes out of the middle** (`research_round4.rs`; the share of the units a user holds both ways):

| | the pot rule (9.2) | the frozen `novated`'s rule as written, a side asking its own margin | the same ask, the entries' difference counted either way (a rule not reviewed) | `novated` as written, asking the maintenance | `novated` as written, asking nothing |
|---|---|---|---|---|---|
| 10 users, 150 lines, every line | 91 % | 1 % | 95 % | 96 % | 99 % |
| the same, the lines alive | 67 % | 1 % | 79 % | 95 % | 98 % |
| 40 users, 120 lines, every line | 77 % | under 1 % | 86 % | 88 % | 98 % |
| the same, the lines alive | 57 % | under 1 % | 61 % | 94 % | 100 % |

- The 1 % is of `novated` as written and of margins all at one rate: the long that stays is asked what the
  short asked and what the entries' difference takes from it, and is given nothing where the difference goes
  its way; with an ask equal to the margin posted, only equal entries pass. Counted either way (9.2's own
  algebra) a side that asks its own margin lets 61 % to 95 % go. That rule is in the model only: it is to be
  read by a reviewer before anything rests on it.
- **What an ask promises, said as a price** (`Rule::Rebased`, added after the fifth review): a long that asked
  `a` of the other side was promised that its counterparty is not bust below its entry and `a`; a short, not
  above its entry less `a`. Going out of the middle keeps both prices: the one whose entry is struck again
  carries its ask at the same price (its ask moves by the entries' difference), and is worth at every price
  what it was. Asserted at every move of the model. With it a side asking its own margin lets 97 %, 85 %, 91 %
  and 68 % go (the four rows; an ask below nothing counted as none).
- **Read by a reviewer** (the sixth review, of this rule alone; a search of its own over 9,600 moves): for
  moves alone it holds: each that stays keeps the price it was promised and its straight worth, and the most
  it is paid is no less than its ask promised (below what it HAD where the one between posted more than was
  asked). Under the frozen `novated`, `replaced` and `left`, which carry an ask unchanged while an entry
  moves, the promised prices drift and were broken in its search (a defect of the frozen family, recorded
  here). **Its conditions**, without which it is not a property of the account:
  - an ask below nothing asks nothing (in the model now);
  - **every operation that moves an entry carries the asks the same way**: a take and a mark move entries and
    leave asks as they were, and their floors read the ask as a cushion at the take's own price. The two
    readings agree at the entry only. Either a take's floor reads the price (a winner's gain below its
    counterparty's promise is then not usable: against the goal's fourth row), or an account carries two
    numbers a side, the cushion for takes and the price for moves. **The founder's, with decision 1.**
  - every end has a price (F41: where an account ends with none, a side gets its margin as struck again, and
    one that leaves with a key of its own on the other side keeps the difference);
  - the one between takes the straight worth of its two lines: where one of them is past its pot it takes
    less than they were worth to it, and anyone may send the move (it loses that it could lose no more than it
    put in);
  - not covered: the sender's tip, one terms and committee, sizes that differ, an account under a statement,
    covers counted from an entry, the two that stay being one user, several legs.
- "Alive" is cut at the maintenance (5 %). Cut where a step is due (4.5 %): the pot rule 79 % and 63 %, asking
  the maintenance 94 % and 86 %, its own margin with the difference either way 86 % and 70 %. The rows of the
  lines alive rest on a few hundred units of sixty books. The tip of whoever sends is not in this model, and
  none of the models has the overshoot of a price at a visit or the band (B9).
- What a stayer gives where it asks the maintenance and no more: the pot it faces may fall to its own margin
  and the maintenance of the worth at entry, so the most it is paid falls by 0.5 % of the worth at the runs'
  terms (0.25 % at a hundred times); it gets another counterparty to sign with and be disputed by; on an end
  with no price its margin back moves by the entries' difference (C3).
- **No order asks "the maintenance" today.** Only the frozen position family says an ask (`order-place
  --min-counter-margin`, its own margin where nothing is said; `open --a-/--b-min-counter-margin`, the
  other's): an amount of coins. The account family has no order for an account of two. An ask in coins is the maintenance at the limit's price and not at
  later ones, and in the account form an ask is also the other side's floor in a take.
- The coins: 11.0 % asked as entered, 4.0 % were all to go (section 9.1). What is asked where nine in ten go was
  computed by no model.

**11.2 What the models and the reviews support** (each with what it is of):
- Among shapes with nothing asked on the gross and no capital in the middle (an account a pair, made few, a
  box a user), where a user's coins are kept decides who is short at a jump and the coins asked, not the sum
  unpaid. A hub leaves less unpaid and asks more; a box with a rate on the gross leaves less. One market, one
  jump, one rate (9.8, C1).
- A box a user passes a failing on and reads a price at every change of a line: not pursued (9.1).
- Positions can be made few, in a model, with the frozen `novated`'s conditions and by what a side asks
  (11.1). There is no script that takes an account of 138 bytes; the asks a made-few account carries are the
  two stayers' own, not re-based where an entry moves, which no model tests where margins change.
- A side replaced IS TO BE a hand-over, the key alone changing (the first review's requirement, B5), not a
  result: no script for 138 bytes; it cannot run over a statement (M1); who pays for its sending is not said;
  section 3 still describes the strike again.
- A step may hand the loser's side on in an account of one futures leg (10.2), with what the third review
  adds: whoever steps gains the fee and the band of the stated price; it brings the rate of the worth, so in a
  jump steps wait on what steppers have free; past the loser's margin nobody takes the side; a cover that pays
  less a band and a deductible leaves a stepper short.
- The requirement on covers is on both ways together (B3).
- The measures of the day (ARCHITECTURE-CLEARING 15.23), each with its caveat there: two readers of one tick
  (three hours, ticks of 100 DAA, which the same section finds too long); an order that rests (per start; a
  maker that is taken loses 2.9 to 4.1 basis points of a spread of 5 to 10; one calm log); steps a second (a
  call's step is heavy by the small outputs it writes; it ran on no node); a jump in every market (two markets
  of covered accounts, not this form; a few paths in a thousand are noise).

**11.3 What is not closed.**
- **A quorum that lies or is silent.** No hold of a payment outlasts a judge's dispute (every change of the
  lead begins the round again, and nine late charges hold a slash off: D8); state that moved is not undone
  (D9); a silence is charged with nothing, and under it a loser that states again for nothing is never
  stepped (D10); a lie within the committee's tolerance and a statement's is never charged (D11). For an account of two this is
  `DESIGN-COMMITTEE.md` 7 as written: "a quorum that lies takes every pair of its markets". 15.29's bucket
  bounds what leaves a shard for one round of the judge at a fifth of the gross at stake; a longer lie takes
  more, and a shorter round only brings the earliest verdict sooner. A miners' price is named in the
  documents as the eventual source ("what a miners' source needs is not established"); no document shows that
  it closes a lie or a silence. **This limit has no answer on paper.**
- **The cover** (4c, 9.5): proposed. 9.5 answers its two critical findings (B1, B2: paid on numbers its two
  users choose) on paper and stood in the second review, unmodelled; its model's numbers are the jump law's
  (D13); a lying quorum has covers paid (D8). It is what the research of 25 November called a reserve an
  account, which saves nothing against asking the other side for that margin (B13, unanswered). At a hundred
  times what it pays is the wait of a step's lateness and dispute period.
- **A shard's side handed to a user** (section 3, the third case; B4): a draw by another name where the
  owner hands winning sides to a key of its own; the one that stays loses the shard behind it without
  signing. Unanswered, and it is what "one part in ten" rests on.
- **The goal's rows.** The first (one risk number): within an account, and a market at a time by making few;
  not across counterparties and markets (B7). The third (one price): every statement says its own within the
  tolerance. The fourth (gains usable): a mark asks the loser's signature or a period (C4, C9). The fifth
  (default in steps): a step ends the winner's line but in 10.2's case.
- **An account that carries a statement** (M1) for accounts of two: a step over a statement of the side
  stepped, or the account's time as a covered account has it. Research can answer it, and it comes before a
  hand-over, a step handed on and going out of the middle.
- **Several legs; users of one way** (nothing is made few; a jump is paid by capital in the middle or by
  nobody); an account of no leg has no end; F58, F102; an option leg's last day.
- Findings recorded here for the first time: B10 (a replacement waits on M1), B11 (one board hides two fills:
  an order's coins become a margin, or pay for an account that stands; "a shard takes it" is not at once), B12
  (a cover is spent into its account or covers two), B14 ("ticket" is the vault's and the committee's word:
  "cover"), B15 (which side a merged entry is rounded against), B16 (a premium was asked and a cap given), B17
  (asks, a count, a time and a cover's place: a third layout), C10 (4c still says the larger way), C11 (the
  netting model's assumptions), D14 (wording of 10.1 and 10.3).

**11.4 For the founder to decide.** Each changes what is built first; what each choice costs is from the
sections above. **Their order**: 4 comes first (not accepted, there is no account of two, and 1, 3, 5 and 6
fall). Then 2 (kept with a hub, an account a pair is not the main path, and 1, 3, 5 and 6 lose their point);
6 sits under 2. Then 1, which decides whether the first row as 2 would amend it says anything (asking one's
own margin under `novated` as written makes one unit in a hundred few). Then 3 and 5 together (a cover fits
best where it pays whoever steps: 10.2). **Before decision 1, not only before building**: the rule that counts
the difference either way is read by a reviewer; it moves the side of "its own margin" from 1 % to 61 % to
86 % of the lines alive.

| | The choice | One way costs | The other costs |
|---|---|---|---|
| 1 | How much less than the margin it brings an order asks of the other side; and what an ask is: a price kept through every move (a take's floor reads it), or a cushion at each take's price beside it (two numbers a side) | asking the maintenance: the most a stayer is paid is 0.5 % of the worth lower, another counterparty without signing; nine in ten made few, about 4 % of the lines' worth in coins where all go | asking its own margin: 11 % in coins and 1 % made few under `novated` as written (61 % to 86 % of the lines alive under a rule not yet reviewed, its coins computed by no model); a cover saves nothing against asking more margin (B13) |
| 2 | Whether the goal's first row is amended to "within an account, and a market at a time by making few" (and its third and fourth rows as 11.3 says them) | amended: no netting across counterparties and markets; a jump past a loser's margin unpaid (1.64 % of the worth at a jump of 10 %, made few, where a hub leaves nothing: C1) | kept: a pool (a not-goal), a hub (13.7 % in coins), or a box (a failing passed on) |
| 3 | Whether a step that ends the line stays beside one that hands the side on | kept: the winner's line ends, no stepper's capital is asked | handed on only (an account of one futures leg: 10.5): steppers with capital in a jump, the band theirs; past the loser's margin the line ends as today anyway |
| 4 | Whether accounts of two are built with a lying quorum unbounded in them (shards have 15.29's bucket) | built: a lying quorum takes every pair it faces; a silence holds acts off for as long as it is kept (the price over thirteen hours: 0.94 % at the middle of the log's windows and 4.35 % at the most; three windows that do not overlap); for shards, a quorum's stake of about a fifth of the gross under them, for one judge's round | not built: nothing on paper replaces the committee, and there is no account of two |
| 5 | Whether a cover is to be had at all | had: 9.5 modelled and reviewed, and B13 answered, first | not: what a winner is not paid is the form's (4b); at a hundred times every jump over 1 % leaves the winner short (4a) |
| 6 | Whether a shard's side may go to a user | yes: B4 to be answered; it is what keeps a shard at one part in ten | no: a shard that took a side keeps it until it is closed |

Before any of it is built, and research's to answer, not the founder's: M1 for accounts of two; the asks a
made-few account carries; the rule that counts the difference either way; the tick's length against the
lateness (15.23).

## 12. Research's own to answer, as far as it went (2 December 2026; on paper; read by no reviewer)

**12.1 An account of two that carries a statement (M1).** A covered account has it by its time (14.2): a
statement of its user's writes a time before which the user states nothing again, twice the longest a
statement lives, and a step is held to no such time: between two statements of its user's the account is free
for a step for as long as it was held. For an account of two, on paper:
- a time a side, in the place a covered account has its one (the two asks, a count of legs, two times and a
  cover's place are the third layout the first review asked for, B17);
- a step on a side is held to neither time, and is stated over a statement of the side it steps;
- so one side cannot keep the other from stepping it for more than one statement's life. Two sides that are
  one owner's keep an account under statements for good: nobody is harmed but whoever sold a cover of it,
  which is why a cover's seller states the end of an account whose loser stands below nothing (9.5).
Not modelled: it is 14.2's rule a side, and what is to be read is every script that takes 138 bytes.

**12.2 The tick.** Twenty DAA, listened to, not counted (ARCHITECTURE-CLEARING 15.23: two readers of one tick
are 7 basis points apart at the 99th of a hundred and 16 at the most; a statement of the last tick was
accepted on a node in 4.1 s). A tolerance of 25 holds two readers of a tick on what was measured; of 10 does
not (seven ticks in a thousand).

**12.3 The asks a made-few account carries, and the rule.** 11.1: the price each that stays was promised, with
the conditions the sixth review gave.

## 13. Decided (2 December 2026; the founder's word: "go on; it is yours")

The six of 11.4, as the author recommended them, the first after the founder's objection ("an order that asks
of the other side what it brings itself goes round and does not hold": two such orders meet only where their
margins are the same to the coin, and a side that lost can be replaced by nobody).

| | Decided |
|---|---|
| 4 (first) | Accounts of two are built with the committee's limit said as it is: a quorum that lies takes every pair it faces, and a silence holds acts off. Nothing here bounds it |
| 2 | The goal's first, third and fourth rows are amended to what this form has (`GOAL.md`, the amendment of this day): netting within an account, and a market at a time by making few; a user that wants all it holds counted together uses a shard |
| 6 | A shard's side goes to a user where both sign, to begin with |
| 1 | **An order asks the maintenance of the other side unless it says more.** What a side brings above it is its own choice of leverage. A side carries two numbers: the cushion a take's floor reads, and the price it was promised, carried through every move (11.1) |
| 3 | A step that ends the line stays beside one that hands the side on |
| 5 | No cover for now. An account of two pays no more than the other side's margin, and says so before it is entered (4b) |

**What is not touched.** The covered account, the shard, the board over them and their 859 tests stay as they
are: an account of two is written beside them, a step at a time, each on paper first and read by a reviewer
before it is built, and each built step read at the engine before the next. The testnet only.

**The order of building** (section 7's, as the reviews and these decisions leave it):
1. The layout of an account of two (the two cushions, the two prices promised, a count of legs, a time a side:
   12.1) and what every script that takes 138 bytes reads of it; an order (a way, units, a price, the margin it
   brings, the cushion and no more than the maintenance by default, a least fill, an end as KOB's); two orders
   matched into an account of one futures leg by nobody's signature; margin added; closed by both. On paper,
   reviewed; then at the engine.
2. A hand-over of a side, the key alone changing, and a step over a statement of the side stepped (M1).
3. The board over both forms, and a shard's owner taking an order nobody met.
4. Going out of the middle for one leg, by the rule of 11.1 with its conditions.
5. A step that hands the loser's side on, beside the one that ends the line.
6. A node.
Not in it: a cover; several legs by nobody's signature; a shard's side to a user without both signatures.

