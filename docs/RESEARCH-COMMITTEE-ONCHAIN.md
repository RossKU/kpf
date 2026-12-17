# Research: the committee's prices on chain only, with no message off chain (7 December 2026)

Status: research on paper by one protocol researcher, at branch `push/clean`. Nothing compiled, run or sent to a node;
no script or source changed. Arithmetic by `node -e`. `docs/PRINCIPLES.md` holds over this page. Nothing here adds a
party: members post their own prices, and anyone writes the note, as anyone does today.

Since built on the tool's side, with no script change: section 9, "As built"; the script changes P_PRICE and the roll one
epoch back: section 10; the corrections of review IR13 (the reader of the chain, the committee followed, the legs in
the statement, the roll's table and the retire): section 11.

Marks: **(c)** computed here from constants in code; **(m)** measured in a run or test named; **(e)** estimated;
**(a)** assumed. Script sizes are given twice, my reading and four times its growth, because past estimates came in
three to four times low (`docs/DESIGN-RESERVE-SOUND.md`, IR6-11). **Plan on the second.** Fees are at the relay floor,
100 sompi a gram (0.001 KAS a thousand grams), unless a line says a busy node. Ten DAA a second.

## 0. The answer first

1. **It works, with today's scripts.** A member that sees a disputed price writes its signed price on chain as a small
   transaction of its own: a **post**, whose payload is the signed price. Anyone reads the posts and writes the price
   note with today's `KpfPriceWrite` and the epoch table's `attest`, which checks each signature as it does now. No
   script must change. The dispute itself is the request.
2. **Spending a member's output adds nothing the signature does not already prove.** A Kaspa output shows only a key
   or the hash of a script. So a price and a signature reach other readers only in a payload or a signature script,
   whatever output holds them. Once they are published, the attest's signature check is the whole proof. A "member
   price output" that the note's transaction spends costs up to about twice as much, locks a coin a member a time, needs a
   new script and a reclaim, and checks nothing new (section 2.2). Not recommended.
3. **Cost per answered dispute** (c, e): posts 0.0018 to 0.0036 KAS each, one a member of the quorum; with the note
   and the answer, **0.05 to 0.09 KAS where 3 members make the quorum, 0.06 to 0.12 KAS where 11 do**. Today's
   path (a human collects the signatures) costs 0.044 to 0.08 KAS of fees per answer. The posts add 0.005 to 0.04 KAS.
4. **Time.** The answer must land within the dispute period after the dispute, 600 DAA (60 s) at the tool's default.
   On the measured path a listening quorum answers in about 38 s (c, from LIVE-26 and LIVE-36). A member that polls
   (17 to 35 s a round) makes it about 69 s: late. Recommended: the answer period of a disputed price point as a library
   number, 1,800 DAA to start, sized by run W3.
5. **What it changes for q.** Today q = 0 on testnet-10 because nobody asks the members and nobody hands their files
   over (`docs/ECONOMICS-AS-BUILT.md`, "After the corrections"). Posts remove both steps. q becomes the chance that
   members holding the quorum are up, listening and funded, and that an epoch table covers the time. Three equal
   members (the testnet's) need all three: q = 0.73 where each is up 90 % of the time, and the break-even of a lie
   that asks a reserve falls from 0.9999 to 0.87. Fifteen members up 95 % of the time: q = 0.999, break-even 0.83.
6. **Two prices of one member for one time are now public on chain.** Any loop that reads them sends `member forfeit`,
   which is built. The chain becomes the member's journal.
7. **A gap made visible, not made by this design.** A time is answerable only while an epoch table of its epoch can be
   spent. Nobody rolls on a schedule, and a roll that jumps past a time's epoch leaves that time unanswerable for good.
   A liar can time a lie to the end of an unrolled epoch and roll past it. Closed by members rolling every epoch (11 to
   20 KAS a day a committee, c) or by a roll whose tables reach one epoch back (about 15 bytes, 60 at four times, in
   `KpfCommittee`).
8. **Compared with a relay.** A public file server answers faster (the signatures exist before the dispute) but adds a
   host every reader depends on and is the off-chain message the founder's model has none of. Posting every grid
   time as a rule costs 46 to 92 KAS a day for three members and 231 to 461 for fifteen (c). Posting on a dispute costs
   nothing while nobody disputes.

## 1. The founder's model, what is built, and what the chain can hold

**The founder's model.** The committee writes its price nowhere as a rule. When a price is needed, each member writes
its own price on chain. No message passes off chain.

**As built.** `kpf member run` signs the feed at every grid time (100 DAA) and keeps the file
(`crates/kpf-cli/src/ccmds.rs` 834-922). A disputed price point is answered by a citation of a price note of the
statement's own `t0`. The note is written by `KpfPriceWrite.write` beside an epoch table spent by `attest`, whose
signature script holds the prices and signatures of members holding at least the quorum (`contracts/committee/
KpfEpochTable.sil` 63-110: `quorumBps` above half, 6,700 on the testnet). So one transaction must hold a quorum's
signatures, and someone must gather them: "No command delivers the request: by hand, whoever needs the price note asks
the members off chain" (`docs/RUNBOOK.md` section 5, item 3; `docs/DESIGN-COMMITTEE.md` section 7: "tooling, not a
rule"). The loop of the 249 form writes the note only from a folder it is given (`--signed-prices DIR`); the loop of
the 183 form writes none. No member has signed on a network, and nobody asks: q = 0.

**What the chain can hold** (`docs/RESEARCH-KASPA-PLATFORM.md`, sections 1.1, 1.4, 4; the rest my reading):

| Fact | What follows here |
|---|---|
| A standard output is a key (P2PK) or the hash of a redeem script (P2SH, 35 bytes). The mempool refuses other output forms (my reading of the node's standard-script check). | An output cannot show a price and a signature. A P2SH output shows its script, and so its state, only when it is spent. |
| A version-1 transaction may have a payload; it is paid by the byte (1 gram compute, 4 transient). The tool's transaction has the field (`crates/kpf-protocol/src/tx.rs` 851). | A payload is where a member can publish its signed price. |
| No reference inputs: a script reads only the inputs and outputs of its own transaction. | A script that must read a member's state must spend it. |
| `KpfPriceCite` reads a note's **transaction** against a chain block's commitment (`OpChainblockSeqCommit`) without spending the note. | Reading on chain without spending already exists in this design, for the note. |
| The epoch table's `attest` checks each member's data signature over `blake2b("kpf-tick-1" ‖ committee ‖ market ‖ t0 ‖ price)`. | A signature is proof wherever it travels. No script needs to know where the tool found it. |

So "write on chain" can mean two things. **Form P**: the member posts its signed price in a payload, and the note's
attest takes the signature as an argument, as today. **Form O**: the member writes an output that the note's
transaction spends. Form O still needs the payload, because its output hides its state until spent.

## 2. The design

### 2.1 Form P: a post on a dispute (recommended)

**The post.** A version-1 transaction of the member: one input, a coin at the member key's own P2PK address; one output,
the change back to that address; the payload:

| Bytes | What |
|---|---|
| 10 | `kpf-post-1` |
| 32 | the committee id |
| 1 | the number of records r |
| 144 a record | the market (32), t0 (8), the price (8), the member's x-only key (32), its data signature (64) |

One record makes about 190 bytes of payload and a transaction of about 420 bytes (c). Several markets or several times
of one round go in one post (112 bytes a record more where the key is not repeated; 144 as above).

**Only a kept signature is posted.** `member run` signs at `t0 + 20` DAA and keeps 200 grid times (about 33 minutes).
A post publishes that file. A member that was down at `t0 + 20` has no signature of `t0` and posts nothing. A member
never signs a past time anew from today's feed: that is how two prices of one time would arise.

**The request is the dispute.** A price point is a point of kind 2, 3 or 4 at an even number above 0 (`KpfStmtAnswerPrice`,
`KpfBiAnswerPrice*`: point 2i is the price of row i). Every dispute spends a copy of `KpfStmtDisputePoint` (four copies in a
library of the bilateral registry, `crates/kpf-protocol/src/bilateral_build.rs` 87) or of `KpfStmtDispute`. Every copy
of a script keeps that script, so all copies of one script share one address. A member's loop listens to the two
dispute scripts' addresses of each library it serves, reads each new
dispute's `kind`, `t0` and `point` from its signature script, and learns the leg's market from the statement, as the
watch reads it (`bwatch.rs`, `thin_read.rs`). To spare that reading, the disputer's tool writes a hint in the dispute's
own payload: `kpf-ask-1`, the committee, the market, `t0` (82 bytes, about 0.0001 KAS more). A hint is not trusted: the
member posts only where the dispute it names exists and its point is a price.

**Before it posts, a member checks:** its key is in the epoch table whose window holds `t0`; an epoch table of that
epoch still stands (none retires before one epoch after its window); it has no post of that market and time already in the mempool or on chain
(the chain is its journal); its budget for the day (`--post-max`) holds.

**Who writes the note.** Anyone, as today. A writer asks the node's mempool for the members' addresses
(`getMempoolEntriesByAddresses`, which the tool calls already: `node.rs` `waiting_spends`), then the chain blocks as the
watch reads a spender. It keeps the posts whose signature checks against the table of `t0`'s epoch, and writes the note
with `thin_build::price_write` once their weight reaches the quorum. The note does not wait for the posts to land: it
copies their signatures. One note of a market and a time serves every answer of that time. The answer then cites it as
today. The stater's loop (for RIGHT), the disputer's loop (for WRONG) and a member's own loop may each write it; the
answer's pay goes to whoever lands it.

**Other requests a chain object makes.** The day's price of an option's expiry (`KpfPriceWriteExpiry`): its time is in
the market file, so members post at each listed expiry, once a day a market. A fee payment (`KpfFeePay`) needs any
attest: its sender uses posts of any recent time. The entry dispute of step 4 (`docs/DESIGN-RESERVE-SOUND.md` 5, not
built) is a request like a statement's dispute, at two grid times.

### 2.2 Form O: a member price output spent by the note (the founder's words, literally)

**The output.** `M`, a P2SH output of at least 1 KAS (a smaller one weighs 10^12 / value grams of storage: 0.1 KAS is
100,000 grams). Its redeem script holds the committee, the market, `t0`, the price and the member's key. Two entries:
`use(u)`, anyone, beside an epoch table at input u spent by `attest` for this market and time with this member's bit
set and this price at its place; `reclaim(s)`, the member's key. The member's transaction must still publish the price
and the signature in its payload: a writer cannot spend `M` without its redeem script, and the attest needs the
signature anyway.

**Under a covenant id?** Writing under the committee's id needs a spend of an epoch table, the committee or an exit:
the epoch tables are the notes' own inputs, so members' posts and notes would contend for them. Under the library's id
it needs a copy of a new script, which every post holds in its transaction and contends for. Neither lets the attest drop a check. No
gain.

**What `M` adds, and what it costs.**

| | Form O | Form P |
|---|---|---|
| What proves the price | the signature in the attest | the same |
| Found by | the address (computable from the committee, market, time and key) | the member's address, in the mempool or the chain |
| Bytes in the note's transaction | about 6 kB plus 520 to 1,570 bytes for each `M` (k up to 11: +5.8 to +17.3 kB) (e) | about 6 kB (m: 5,769 to 6,131) |
| Coins locked | 1 KAS a member a time, until used or reclaimed | none |
| Never used | a reclaim each, 0.002 KAS | nothing to do |
| New script | `KpfMemberPrice`, 350 bytes, 1,400 at four times | none |
| Spent by someone else | where `use` does not check the attest's market, time and bit, a griefer spends the members' outputs in a note of another time and the members must post again; the check is most of the 350 bytes | nothing to spend |

The literal form is a ceremony around the same signature. Section 4 prices it.

## 3. Time

**The windows** (c, `contracts/KpfStmtDisputePoint.sil`): a statement of `t0` lands within the max delay (100 DAA) and
may be disputed until `t0 + 700`. A disputed point lapses once the dispute is one period old (600 DAA, the tool's
default and least; the object holds its own age, `KpfObject.sil` 42-47). The loop lapses as soon as it may. So the
answer must land within **60 s of the dispute**.

| Step | Listening members | Polling members | Source |
|---|---|---|---|
| The dispute lands; a member's loop wakes | 3.6 to 4.9 s | 17 to 35 s | m: LIVE-36; LIVE-27 |
| The member posts; another node holds it | about 2 s | about 2 s | e |
| The note, with its wait for a chain block | 20 s | 20 s | m: LIVE-26 |
| The answer citing it | 11.5 s | 11.5 s | m: LIVE-26 |
| **Total, at the slowest member of the quorum** | **about 38 s** | **about 69 s** | c |

So **a listening quorum answers in time with about 20 s to spare; a polling member does not.** Not all members need
to answer, only members holding the quorum. But with three equal members at 6,700 bp the quorum is all three (c:
3 x 0.67 = 2.01, rounded up), so the slowest of three decides. LIVE-26 took about 40 s from dispute to answer, with a
human handing the signatures over in 4.7 s.

**The answer period as a library number.** The founder decided that windows are numbers of the library, not of a pair
(IR7-4; `docs/DESIGN-RESERVE-SOUND.md` 5.1, where the entry dispute's members have 10 minutes). The same fits here:
`P_PRICE`, the least age at which a disputed **price point** lapses, 1,800 DAA (3 minutes) to start, W3 to size it. The
time to dispute stays the pair's period, so an undisputed statement is applied as fast as now. Only a disputed price
point that nobody answers holds its position longer: 3 minutes in place of 1. A griefer's hold of a right liquidation
is then answered as soon as the posts come (about 38 s), not held 3 minutes, where members answer.

**The epoch table's life.** `attest` serves `t0` only from an epoch table whose window holds it, and an epoch table
retires one epoch after its window (`KpfEpochTable.sil` 112-120; E is 3,000 DAA, 5 minutes). So a note of `t0` can be
written for at least one epoch after `t0`'s: ample for 60 s, or 3 minutes. **But only where that epoch was rolled.**
`roll(m)` may jump (`KpfCommittee.sil` 524-548): a roll into a later epoch leaves every earlier time without a table, for
good. Today nobody rolls on a schedule: no loop rolls, only `committee roll` by hand
(`crates/kpf-cli/src/ccmds.rs` 358). A liar that lies in the last 700 DAA of an unrolled
epoch can roll into the next one at its first block (rolls need no rest, `REST_DAA` binds only join, topUp and leave),
and its lie is never answered. This holds today as well; posts make it the next thing that sets q. Two closings:

- members' loops roll every epoch at its start: 288 rolls a day, 0.023 to 0.055 KAS each, and the retires of four
  tables an epoch: about 11 to 20 KAS a day a committee (c, e); the tables' 4 KAS went to whoever retired them (since
  review IR13 to the key the roll named, whoever sends the retire: section 11.7);
- or a roll writes tables whose window begins one epoch earlier (`nf - E` to `nf + E`). A roll to a start `nf` needs
  `tx.daa >= nf`, so before a dispute's last answer (`t0` + 700 + the answer period: 2,500 DAA with `P_PRICE` of 1,800)
  no roll reaches past the epoch after `t0`'s, as long as those 2,500 DAA stay below one epoch (3,000). Then a roll at
  the first dispute of an epoch is enough, and a roll past a time's epoch still serves it. About 15 bytes, 60 at four
  times, in `KpfCommittee.roll`; a new committee. A member that joined between the two epochs could then sign the
  earlier one: its stake is under the committee and can be charged like any other.

## 4. Costs

### 4.1 Each piece

| Piece | Bytes | Mass | KAS | Paid by | Paid back from |
|---|---|---|---|---|---|
| A post, one record (P) | about 420 (c) | about 1,780 g compute (bytes, 10 g a byte of output script, 1,000 g the input's signature); storage about 0 (one coin in, one out) (c) | 0.0018; 0.0036 with a margin of two | the member | the fee pool, by weight, to every member of the table whether it posted or not (`KpfFeePay.sil`) |
| A post with `M` (O) | about 475 (e) | 2,200 g compute; 10,000 g storage for `M` of 1 KAS (40,000 at the rate live run 3 measured on a roll, `KpfCommittee.sil` 102-103) | 0.0022 at the floor; 0.01 to 0.04 where a block counts storage | the member | as above |
| The note | 5,769 to 6,131 (m) | about 15,000 g with three signatures, 1,000 g a signature more (c, e); the note's output of 1 KAS weighs 10,000 to 40,000 g of storage | 0.015 (k = 3) to 0.023 (k = 11); up to 0.04 on a busy node; 1 KAS held, back by `price reclaim` (0.001) | its writer | the answer's pay, where the same loop answers |
| The note, form O | +520 to +1,570 an `M` (e) | +1 to +2.5 g a byte | +0.006 to +0.043 (k = 11) | its writer | the same |
| The answer | 8,900 (m) | about 22,000 g (e) | 0.022 to 0.033 | its writer | half the stater's bond (WRONG), or a quarter of the disputer's (RIGHT, where a quarter is 0.1 KAS or more) |
| The copies' fees | | | 0.006 (`ORACLE_FEE`, 0.002 an operation: the write, the citation, the answer) | the note's writer and the answerer | they go to the copies, then the fee pool, then the members |
| The request hint in the dispute | 82 | 82 g | 0.0001 | the disputer | |

### 4.2 Per answered dispute

k is the number of members whose weight makes the quorum: 3 of 3 on the testnet's three equal members, 11 of 15 equal
members (c: 15 x 0.67 = 10.05, rounded up).

| Path | k = 3 | k = 11 | Coins held a while |
|---|---|---|---|
| Today, a human collects the files | 0.044 to 0.08 | 0.052 to 0.088 | the note's 1 KAS |
| **Form P, posts** | **0.049 to 0.091** | **0.064 to 0.119** | the note's 1 KAS |
| Form O, outputs spent | 0.05 to 0.13 (to 0.22 where storage counts at four times) | 0.07 to 0.26 (to 0.59) | the note's 1 KAS and k KAS |

Of each, 0.006 KAS goes to the fee pool, so to the members. The least bond of a statement is 0.2 KAS; the losing bond's
kept half goes the same way: at least 0.1 KAS to the members a dispute, against 0.02 to 0.04 of posts at k = 11.

### 4.3 Small outputs and what is never used

Form P makes no new small output: a post spends one coin of the member and writes one back, so its storage mass is
about nothing. A member keeps a few coins at its key's address so that it can post several times in a round (IR3-2's
lesson: one coin is one transaction a round). Nothing is left to reclaim. Form O writes k outputs of at least 1 KAS a
time asked; each unused one is reclaimed by its member (0.002 KAS) once the epoch table of its time has retired, after
which no attest can use it.

### 4.4 Standing costs, while nobody disputes

| Path | A day, a committee |
|---|---|
| Form P | nothing on chain; members' loops listen |
| Every grid time, as a rule (8,640 posts a member a day) | 46 to 92 KAS (3 members), 231 to 461 KAS (15 members) (c); 17,000 to 168,000 KAS a year |
| Rolling every epoch (any path, where the roll does not reach back) | 11 to 20 KAS |

## 5. Safety

**Two prices of one time.** Today a member's journal refuses a second price, and two prices handed over off chain are
proof only where someone keeps both. With posts, every price a member publishes is on chain, and every price a note
uses is in the note's attest. Two different prices of one key, market and time are proof anyone can check:
`KpfCommittee.forfeit` (built, anyone, no judge) empties the member, a tenth to the sender and the rest burned; a held
member keeps a tenth and the sender gets nothing; an exit before its release by `KpfExit`'s forfeit. **It can be charged
automatically**: any loop that reads posts checks pairs and sends the forfeit. A miner may take the sender's tenth; the
member is slashed either way. After a restart a member reads its own posts first, so a crash between two posts is no
proof against it. The proof lasts as long as block data is kept, and a stake leaves only `exitDaa` (2 hours) after its
last epoch.

**Spam disputes to make members pay.** A dispute needs a statement and a bond as large as the stater's (0.2 KAS at the
least). Where members answer, a dispute of a right price is answered RIGHT and the disputer loses its bond: a quarter
to the stater, a quarter to the answerer, half to the copy and so to the members (at least 0.1 KAS, against 0.02 to
0.04 of posts). A griefer that is also the stater and the answerer still loses half. Where members do not reach the quorum, the point
lapses, both bonds come back, and the members who posted lost 0.0018 to 0.0036 KAS each, about what the griefer's own
dispute cost it (about 0.0095 KAS). Bounded by the number of statements (one a position each 2,601 DAA) and by each
member's `--post-max`. Disputes of a row or an end ask no post.

**A minority front-running the note.** Fewer members than the quorum write no note. Whoever writes a note still chooses
the price p and which posts it includes, each within the spread of p, as today (`KpfEpochTable.sil` 27-34): it moves p
by at most the spread, which is at most a quarter of g. Two notes of one time may both exist (`docs/ARCHITECTURE.md`,
review T11's D1); the answer's band is the same for each. New with posts: a member that posts late sees the others'
prices. Copying them is laziness, not a lie the scripts can see. `member run` signs at `t0 + 20` before any dispute, and
a post publishes that file, so an honest member has nothing to copy. A writer front-run by another writer loses only its
fees; the tool looks for a note of the time first.

**Members' outputs spent by someone else.** Form P: a post's change pays the member's own key; nobody else spends it.
Anyone may copy a posted signature into a note: that is the purpose. Form O: see 2.2.

**A quorum from stale epochs.** One attest is one epoch table: every signature checks against that table's keys, and
its window must hold `t0`, so no quorum mixes epochs. A member that left during an epoch still signs within it, as the
exit time allows. A post of a time whose tables retired is useless and harmless. The real risk is the skipped epoch of
section 3.

**Silence.** A third of the weight that does not post stops every answer, as today (`docs/ECONOMICS-AS-BUILT.md`, row
6). It is not charged: a charge for silence would let a griefer drain a member that was offline. What changes is that
silence is now on chain: for each disputed price, who posted and who did not. With three equal members one silent
member is a third.

**Crowded blocks and busy epoch tables.** A post pays to land; under full blocks it pays more (IR3: 5 KAS a second keeps
blocks full at the floor). Anyone may keep the four epoch tables busy for about 224 KAS a 5-minute epoch (review C1):
then no note is written. Both hold today; posts change neither.

**Node load, stated.** A member's loop listens to two addresses a library and reads one dispute and its
statement a dispute. A writer asks the mempool for at most fifteen members' addresses a round. No new subscription per
position.

## 6. Compared with today and with a relay

| | Today (a human relays) | A public file server | Posts every grid time (a payload channel as a rule) | **Form P: posts on a dispute** | Form O: outputs spent |
|---|---|---|---|---|---|
| Message off chain | yes | yes | no | **no** | no |
| Founder's "nowhere as a rule" | yes | no: every grid time published | no | **yes** | yes |
| Fees per answered dispute (k = 11) | 0.052 to 0.088 | the same | the same | **0.064 to 0.119** | 0.07 to 0.26 |
| A day while nobody disputes | 0 | a host | 231 to 461 KAS (15 members) | **0** | 0 |
| Signatures ready at the dispute | when a human asks | at once | at once | after the members see it (about 7 s) | the same as P |
| What sets q | a human asks and hands over: q = 0 on testnet | the host up, members uploading | members up at `t0` | **members up and listening at the dispute** | the same as P |
| What it adds | nothing | a host every reader depends on | the largest standing cost | posts' fees; members' loops listen | a script, locked coins, reclaims |

**What posts remove from q = 0.** The two steps nobody did: asking the members and handing their files over. The 183
form's loop, which writes no note (`docs/ECONOMICS-AS-BUILT.md`, D item 4), gets the same writer; any loop, a member's
included, can answer. **What is left:** members running `member run` and listening, funded, in the table of `t0`'s
epoch; that epoch rolled; the window; an unbusy epoch table.

With n equal members each up with probability u, independently, q is the chance that the quorum is up (c; independence
is optimistic, as members share feeds and often a node):

| Members (quorum) | Silent ones that stop it | u = 0.8 | u = 0.9 | u = 0.95 | u = 0.99 |
|---|---|---|---|---|---|
| 3 (3) | 1 | 0.512 | 0.729 | 0.857 | 0.970 |
| 4 (3) | 2 | 0.819 | 0.948 | 0.986 | 0.999 |
| 5 (4) | 2 | 0.737 | 0.919 | 0.977 | 0.999 |
| 7 (5) | 3 | 0.852 | 0.974 | 0.996 | 1.000 |
| 15 (11) | 5 | 0.836 | 0.987 | 0.999 | 1.000 |

The break-even of a lie that asks another's reserve, 1 / (1 + 2rq) at the bond rate r of 1,000 bp, and of the 183
form's reference lie (G 10, S 2) (c, as `docs/ECONOMICS-AS-BUILT.md`):

| q | 0 | 0.5 | 0.73 | 0.9 | 0.97 | 1 |
|---|---|---|---|---|---|---|
| A lie that asks a reserve (F249) | 0.9999 | 0.909 | 0.873 | 0.847 | 0.838 | 0.833 |
| The 183 form's lie | 0.9991 | 0.908 | 0.872 | 0.847 | 0.837 | 0.833 |

q need not be 1: half of it already brings the break-even from 0.9999 to 0.91.

## 7. What changes

### 7.1 Scripts

Built, both recommended changes, and measured: section 9 (2,803 and 17,421 bytes).

| Script | Change | Bytes, my reading | Four times | Needed for form P? |
|---|---|---|---|---|
| none | form P needs no script | 0 | 0 | |
| `KpfStmtDisputePoint` (2,763 bytes) | `lapse` of a price point (kind 2 to 4, an even point above 0) waits `max(disputePeriod, P_PRICE)`; a new library | +25 | +100 | no; recommended |
| `KpfCommittee` (17,417 bytes) | `roll` writes tables from `nf - E`; a new committee | +15 | +60 | no; recommended before mainnet |
| `KpfMemberPrice` (new, form O) | `use(u)` and `reclaim(s)` | 350 | 1,400 | form O only; not recommended |

To be checked by a review with `P_PRICE`: the scripts that count a statement's life from the period (the stater's next
statement at `t0 + 2 (maxDelay + 2 disputePeriod) + 1`, `KpfBiStateBehind.sil` 249) still hold when a lapse comes later;
a later lapse only makes the next statement wait.

### 7.2 The tool

1. `member run --answer --lib GENESIS...`: besides signing every grid time and keeping, it listens to each library's
   dispute copies; for a price point of a market it signs, at a time it holds a kept signature of, with its key in that
   time's table, it posts once a market and a time (several records a round in one post); `--post-max KAS` a day; it
   reads its own posts in the mempool and the chain first and never posts a second price for a time. Where no table
   covers the present it rolls the committee (and retires the tables it funded).
2. `price post --signed-price FILE` by hand; `price posts --market M.json --t0 T0` lists the posts on chain, each
   checked against the table of `t0`'s epoch.
3. `price write --from-chain`: the signatures from posts in place of `--signed-price1...`. The loop's price writer
   (`bwatch_either.rs`, the `Pointed` branch) reads posts where no `--signed-prices DIR` is given; the 183 form's loop
   (`bwatch.rs` 1371-1376) gets the same writer.
4. Any loop that reads two prices of one key, market and time sends `member forfeit` (or the exit's).
5. The dispute's builder writes the `kpf-ask-1` hint in its payload.
6. A right price disputed by its own stater's key (`docs/ECONOMICS-AS-BUILT.md`, row 4) is answered RIGHT from posts by
   any loop.
7. `committee show` prints, for each member, the disputed prices of the last day it posted for and those it did not.

### 7.3 Tests

Engine (`crates/kpf-protocol/tests/`):

- a note whose attest takes signatures read from post payloads is accepted; one with a post's price changed is refused
  by the attest (the reader adds no trust);
- with `P_PRICE`: a price point lapses only at `max(period, P_PRICE)`; a row point and an end lapse at the period; kinds
  5 and up as now;
- with the roll reaching back: a roll past `t0`'s epoch writes tables that serve `t0`; a time two epochs back is refused;
  the tables retire at `nf + 3E`.

Tool (`crates/kpf-cli/tests/`, the node harness of `listen_cli.rs` and `either_watch_cli.rs`):

- a lie on a 249 position: the disputer's loop disputes, three `member run --answer` post, the disputer's loop writes
  the note from the posts and answers WRONG within the period; no `--signed-prices` folder anywhere;
- a right close disputed by a stranger: the stater's loop answers RIGHT from posts; the same disputed by its own stater:
  a member's loop answers RIGHT;
- two posts of one member with two prices: a loop sends the forfeit and the member is emptied;
- members below the quorum: the loop alarms, the point lapses, no note is written;
- K disputes at one time and at K times: one post a member a market and time a round; the budget holds;
- a member outside `t0`'s table does not post; a non-member's post and a post with a bad signature are passed over; a
  dispute of a row or an end asks no post;
- a member restarted after posting posts nothing new;
- an epoch nobody rolled: the member's loop rolls before it posts.

On testnet-10: run W3 (`docs/ECONOMICS-AS-BUILT.md`, C) with posts: seconds from dispute to the last post of the quorum,
to the note, to the answer; prices answered in time out of those disputed; members' post fees a day.

## 8. Recommendation and questions for the founder

**Recommendation.** Build form P, tool only: members keep signing every grid time and keep it, as built; a member's
loop that sees a disputed price posts its kept signature on chain; anyone writes the note from the posts with today's
scripts. Do not build form O. Have members' loops roll each epoch now; with the next library and committee, add the
answer period `P_PRICE` and the roll that reaches one epoch back. Then run W3.

Questions, each with the answer recommended:

1. **Do members publish their prices in a transaction's payload, with the note checking the signatures as today, rather
   than as outputs the note spends?** Recommended: the payload. The same proof, about half the fees, no coin locked, no
   new script. An output on Kaspa shows only a hash, so the payload is needed either way.
2. **Does a member post only the price it signed at the time, never a price signed later for a past time?**
   Recommended: yes. Two prices of one time cost the whole stake.
3. **Does a disputed price that nobody answers wait a library number, 3 minutes to start, before it lapses?**
   Recommended: yes, with the next library; W3 sets the number. Undisputed statements keep their speed.
4. **Who rolls the committee?** Recommended: members' loops each epoch now (11 to 20 KAS a day a committee at the floor);
   before mainnet a roll whose tables reach one epoch back, so a roll at the first dispute suffices and a jump never
   leaves a time unanswerable.
5. **Who pays the posts?** Recommended: each member, paid back from the fee pool by weight, as built. A silent member is
   paid the same: told, and shown in `committee show`. Paying only the members who posted needs a script that reads
   posts; not now.
6. **Is two prices of one time slashed by whichever loop reads them first?** Recommended: yes; `member forfeit` is
   built.
7. **May a member's loop also write the note and the answer?** Recommended: yes; anyone may, and the answer's pay goes
   to whoever lands it.
8. **How many members before W3?** Recommended: at least five independent members on testnet-10 (two silent to stop
   it, q 0.92 at 90 % up), seven where found (q 0.97). Three equal members make each one a veto.

## 9. As built: form P, the tool's side (branch `par/post`)

Built on the founder's answers to section 8 (all eight as recommended). No script changed; the library pins, the
committee and its epoch tables are as before; the answer period stays the pair's (600 DAA at the tool's default) and the
roll is today's. `docs/PRINCIPLES.md` holds: a post is a member's own transaction, anyone writes the note, nobody is paid
for a role, and no message passes off chain.

### 9.1 What was built, item by item (7.2)

1. **`member run --answer --lib GENESIS-tx.json...`** (`crates/kpf-cli/src/posts.rs`, `answer_round`). The member still
   signs every grid time and keeps the file. Each round (each grid time, and between them whenever the node notifies a
   change of the outputs of the two dispute scripts' addresses, which the loop subscribes to) it reads the disputes of its
   libraries: the copies of `KpfStmtDisputePoint` and `KpfStmtDispute` the node lists under each library's id, waiting
   (`getMempoolEntriesByAddresses`) and in the chain, walked back along each copy's spends. For a dispute whose own
   transaction disputes a price point (kind 2 to 4, an even point above 0) of its market at a time it holds a kept
   signature of, with its key in that time's epoch table, it posts once a market and a time; several times of one round
   go in one post (six records at the most a post, a payload of 907 bytes). `--post-max KAS` a day (1 KAS unless said),
   counted from its journal of posts (`KEY.posted.jsonl`, beside the key, written before the post leaves the tool, a
   refused one marked). Before it posts it reads its own posts, waiting and in the chain, and its journal: a time it
   posted is not posted again, and a second price is never posted (nor signed: a past time is never signed anew). Where no
   epoch table of the committee covers the present it rolls the committee (the committee followed on chain, else
   `--committee FILE`; paid by its own key, the tables naming it: the least steps to the present), and it retires the
   tables its rolls wrote once they may be retired (its journal `KEY.rolled.jsonl`), what they hold back to its key
   whoever sends the retire (since review IR13: section 11.7). Recommendation 4 so: members' loops roll each epoch.
2. **The post** (`crates/kpf-protocol/src/post.rs`): a version-1 transaction, one input from the member key's P2PK coin,
   one change output back to it, payload `kpf-post-1` ‖ committee id ‖ r ‖ r records of market, t0, price, x-only key,
   signature (`Post::payload`, `Post::read`, `post_tx`). `price post --signed-price FILE... --key MEMBER` posts by hand
   (a time it posted is refused); `price posts --market M.json --t0 T0 --epoch-table T.json --node URL` lists the posts of
   that market and time, each checked against the epoch table of t0's epoch (the signature, the key in the table), and
   the price they attest.
3. **`price write --from-chain`** (`--market M.json --lib GENESIS-tx.json`, or `--position FILE --leg N`; `--t0`; the
   epoch table of the time): the signatures from posts in place of `--signed-price1...`. The loop's price writer reads
   posts where no `--signed-prices DIR` is given (`bwatch.rs`, `posts_pass`: the posts of each price point disputed in its
   folder within its period and of no note there, read once a round; `attested` and `committee_price` take them). The
   183 form's loop has the same writer by the same change (see 9.2, a).
4. **Two prices of one key** read in posts, by any loop (the executor's `forfeit_pass`, a member's `member_forfeit`, and
   `price posts`): the two signed prices are written into the folder (`proof-KEY-T0-a.json`, `-b.json`, as `price sign`
   writes one, so `member forfeit` takes them by hand) and, where the loop holds the committee's file (`--committee
   FILE`; an unbonding stake's with `--exit FILE`), `member forfeit` (or the exit's) is sent, once (a mark in the folder).
   The signed prices in the attests of notes are read with the posts' (the notes written against the epoch tables of the
   time, the loop's own and other writers': `posts::note_records`), so a key's two prices are proof in a post and a note,
   or in two notes, too (docs/DESIGN-PRICE-BAND.md, "As built, small").
5. **The hint**: every dispute of a price point the tool builds (the loop's, its replacement and its second dispute after
   a shield; `statement dispute` of either form) writes `kpf-ask-1` ‖ committee ‖ market ‖ t0 in its payload, and the
   position's legs after it (`kpf-legs-1`, `post::dispute_payload`; `thin_build::point_dispute_with`,
   `bilateral_build::bilateral_point_asking`). No script reads it and no member trusts it: the market is read from the
   legs, held to the statement's own transaction (9.2, c), whose payload carries them too (section 11.4).
6. **A right price disputed by its own stater's key** is answered RIGHT from posts by any loop that holds the position:
   the path of item 9 of review IR1 (`bwatch_either.rs`, the `Pointed` branch) now holds the committee's price from posts,
   so the other side's loop writes the note and answers.
7. **`committee show --seen DIR...`** prints, for each member, the disputed prices of the last day it posted for and
   those it did not, as the folders given read them (each loop's and each member's folder keeps `disputed.jsonl` and
   `posts-seen.jsonl`). Silence is shown, not charged.

### 9.2 Where the page and the code differed (the code is fact)

- a. **The 183 form's loop writes notes already** (`price_answer_183`, by `cited_for`, the writer it shares with the 249
  form's loop); the page's "writes none" (`bwatch.rs` 1371-1376) was of an older tree. One change to `attested` and
  `committee_price` serves both.
- b. **No call of the node gives a transaction by its id.** A reader keeps a log of the chain's accepted ids
  (`posts-chain.json` in its folder, `KEEP_DAA` = 3,000 DAA, read on from its tip each time it reads; begun `KEEP_DAA`
  behind the present, found by the selected parents' DAA scores, since review IR13: section 11) and reads a transaction
  from the block that accepted it, found from an output the node lists at the addresses read (the table's members', at
  most fifteen; or the two dispute scripts') and walked back along that coin's spends (48 transactions a coin at the
  most); a transaction older than the log is read from the chain block of the DAA score its output is listed with. So a
  reader begun at any time reads a post whose coin still stands at its address, or that waits, or that the member's next
  post spent within the log; and a dispute still answerable, its statement and its posts all landed within `KEEP_DAA`. A
  loop reads posts only while a price is disputed in its folder, and its log begins as far back however late that is.
  (Since rusty-kaspa v2.3.0 a node gives a transaction by the DAA score of the chain block that accepted it,
  `getTransactionsByAcceptingBlock`: the log is removed, and each transaction is asked by the landing its output or
  its spender's input shows; docs/DESIGN-OPTIONS.md, decision 134.)
- c. **The market of a disputed leg is read from the position's legs, held to the statement's own transaction; the hint
  is a shortcut.** The statement's `state` transaction (`KpfBiState`, `KpfBiStateBehind`, `KpfBiStateLegsBehind`) does not
  show the legs in plain: it shows the fixed part as its hash (`fixed`), the moving part (`moving`, the sides' keys among
  it) and `form`, the terms and the root of the legs, a chain of hashes of each leg's bytes (`legs_root`). No transaction
  near a dispute shows a market in plain (a match does, long before). So the legs travel as `kpf-legs-1` ‖ fixed ‖ each
  leg's bytes: in the payload of the statement's own transaction, which every statement the tool writes carries (since
  review IR13, section 11.4; before, a loop that wanted a dispute answered wrote them at a side's address, which the
  side could bury), and after the hint in every dispute the tool writes. A member holds them to the statement before it
  believes them (`posts::market_read`): from the output the dispute spends it walks back (a statement that stands again
  was written by an answer or a dismissal, which spent a disputed point, which a dispute wrote from the statement; every
  step landed at the statement's `t0` or later, 128 steps at the most) to the statement's own `state` transaction in
  its log; blake2b(push(fixed) ‖ moving) must be the position that transaction spent; the legs must fold to the root
  `form` shows, and terms and root must give `fixed` (`post::Shown::holds`); the market of the disputed leg is then read
  from its bytes. Where a hint names another market or time, the statement's legs are taken, and it is said. Where
  neither the dispute nor the statement's own transaction carries them (another tool's), nothing is posted: a hint alone
  is never believed (section 11.5).
- d. **`KpfStmtDispute`** disputes only a withdrawal of the 171-byte family, whole: its disputes are read and passed over
  (no point, no post).
- e. **The hint is 81 bytes**, not 82: the tag `kpf-ask-1` is nine.
- f. **The epoch table of t0's epoch**: an `--epoch-table FILE` covering t0, or a table of the committee followed on
  chain (section 11.3: every reader follows the committee's id from the files it has, or from its log, through top-ups,
  joins, leaves, forfeits and rolls by anyone); held to the node by its address and the committee's id. A roll to `nf`
  writes tables of `[nf - E, nf + E)`, or of `[nf, nf + E)` where the member table changed since the last roll (section
  11.6): the rolls whose windows hold t0 are those to its epoch and to the next.
- g. **A member's roll** rolls the committee followed on chain (section 11.3), else its `--committee` file; no newer file
  is needed after anyone's change. One market a `member run` process, as before: several records of one round are of
  several times.

### 9.3 Node load, stated

A member's loop: one subscription of two addresses; each round, the chain's ids from its log's tip, the two lists of the
dispute scripts' addresses, and for each new dispute its accepting block and that block's merge set's bodies; for each
dispute of a price in its period, the statement's own transaction (back along its spends, from its log); where it posts,
the two lists of its own address; the committee's address (section 11.3). A loop that writes a note, only while a price
is disputed in its folder: the chain's ids from its log's tip, the two lists of the table's members' addresses, the
blocks of the posts read, the committee's address. No address a side writes to is read. No subscription per position;
no stream of the node's transactions. Bounds a round and a wake, since review IR13: section 11.8.

### 9.4 Tests

- Engine (`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test post_engine`): a note whose attest takes the
  signatures read from three posts' payloads is accepted; the same with one post's price changed by a sompi is passed over
  by the reader and, put into the attest's arguments anyway, refused by the epoch table's input. Unit tests of the
  payloads (the post, the hint, the legs after it), the post's shape and the pairs of prices in `post.rs`.
- Tool (`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test posts_cli`), the commands run as the binary against a
  node of the test on this machine that answers from the world's transactions: a lie on a 249 position disputed by A's
  loop with the hint, three `member run --answer` post, A's loop with no `--signed-prices` anywhere writes the note at
  10 KAS from two posts in a block and one waiting and, the note in a block, cites it and answers the lie WRONG within the
  period; a member restarted posts nothing new, its journal of posts gone or not; a right close disputed by a stranger
  (the stater's loop) and by its own stater (the other side's loop, item 9's line): the note from the posts, then the
  answer RIGHT; two posts of one member at 10 and 11 KAS: the proof written and `member forfeit` sent,
  the committee 30 KAS lighter, once; members below the quorum: the alarm, no note, the lapse, and `committee show --seen`
  saying who posted; three disputes at one time and at three times: one post of three records, a member whose budget is
  below a post's fee posts nothing, a round after nothing again; a member outside the table does not post, a post of a key
  outside the table (a payment to a member's address carrying it) and a post whose price was changed are passed over by
  `price posts` and by `price write --from-chain`, which writes the note from the three members' posts; a dispute of an
  end or a row asks no post; a right close disputed by a griefer with no hint: the members read the legs from the
  statement's own transaction (since review IR13, section 11.4; before, from B's address once B's loop wrote them there),
  hold them to it and post, and B's loop answers RIGHT; a hint naming another market than its leg's: the members take the
  statement's legs and post for its market; an epoch nobody rolled: the member's loop rolls it before it
  posts, and not again once its table covers the present.
- The citation in those answers reads the test node's sequencing commitment: each chain block's header carries the
  commitment of its native lane, folded as `kpf_protocol::cite` folds it, with a lane proof of no step (one lane in the
  tree). A real node's proofs have steps; that path is LIVE-26's, unchanged.
- The default run (`CARGO_BUILD_JOBS=2 cargo test --jobs 2 --workspace`) at form P's first head: 1,016 passed, 0 failed, in
  128 binaries (1,003 before). After the hint's gap was closed, `par/lib` merged and the tool made to follow it (9.7):
  1,032 passed, 0 failed, in 129 binaries (par/lib's 1,014 and form P's tests: four unit tests of `post.rs`, two of
  `post_engine`, ten of `posts_cli`, two more of `par_tool_cli`); the pinned artifacts match a fresh compile
  (`kpf-artifacts`'s `pinned`).

### 9.5 What is left

- **Run W3 on testnet-10** with posts: seconds from the dispute to the last post of the quorum, to the note, to the
  answer; prices answered in time out of those disputed; members' post fees a day. Nothing here was run on a node.
- **The script changes**, `P_PRICE` (a disputed price point lapses at `max(period, P_PRICE)`) and the roll whose tables
  reach one epoch back, are merged from branch `par/lib` (section 10); the tool follows them (9.7). `KEEP_DAA` (3,000)
  stays above a dispute's last answer with `P_PRICE` of 1,800 (2,500 DAA).

### 9.6 For the founder to decide

1. **A dispute of a price with no hint** is answered from the statement's own transaction, which carries the position's
   legs since review IR13 (section 11.4); no loop writes legs at a side's address. A statement whose own transaction
   carries none (another tool's) is priced by no member: its stater's loss.
2. **A member's budget of posts**, 1 KAS a day unless `--post-max` says otherwise. Recommended: keep it until run W3
   measures what members pay.
3. **A member's roll needs the committee's newest file** after a join, a leave or a forfeit: no longer; every reader
   follows the committee on chain (review IR13, section 11.3).

### 9.7 The tool after the merge of `par/lib` (section 10)

1. **The loops lapse a disputed point at `Pointed::lapse_age()`**, the period or `P_PRICE` where a price point waits
   longer, everywhere they lapse it or bound an answer: `bwatch.rs` `lapse_at` (the drawn time within a period after that
   age) and the 183 form's round, `bwatch_either.rs` (the lapse, the alarms' "unanswered by", the retry), the listening
   loop's deadlines (`plan_of`), every answer's send bound (`Bound::Before(landing + lapse_age)`: the loops' and
   `statement answer` of both forms), the posts pass and a member's answer window (a price is posted for until it may
   lapse). `statement lapse` refuses a point younger than its age where the present is known (`--daa` or the node),
   and says from when it may lapse; the builder sends that age (section 10.1).
2. **The epoch bound**, the founder's decision: `committee create` refuses an epoch below 2,500 DAA (`entrance::EPOCH_LEAST`:
   a max delay of 100, a period of 600 and `P_PRICE` of 1,800). Every command that makes or takes a pair's terms (`order
   place` and `buy`/`sell` of both forms, the hand-over and the taking of an offered side of both forms) warns where
   `maxDelay + P + max(P, P_PRICE)` passes the committee's epoch: the market file's committee where it says one, else
   against the least epoch a committee is made with.
3. **Tests**: `par_tool_cli` (`p_price_the_lapse_of_a_price_point_waits_and_a_row_does_not`: refused at the period and a
   DAA before `P_PRICE`, built at it, a row at the period; `the_epoch_bound_refused_at_creation_and_warned_at_the_terms`:
   2,400 refused, 2,500 taken, an order of a period of 1,200 on a committee of 3,000 warned, one of 600 not); the lapse
   of a price point by the loops waits `P_PRICE` in `par_tool_cli` (items 6 and 14), `either_watch_cli` (not at 32,829,
   by 33,430) and `posts_cli` (not at 35,329, by 35,931); the member's roll writes the two-epoch window
   (`posts_cli`).

## 10. As built, P_PRICE and the roll one epoch back

Status: built on branch `par/lib` from `944c2ef` (7 December 2026), the two script changes of section 7.1, which the
founder accepted (section 8, questions 3 and 4). Scripts, their Rust model and builders, the pinned artifacts and engine
tests only. The tool side (members posting their kept signed prices on a dispute, section 7.2) is another branch's.
Nothing was sent to a node. Marks as above; sizes measured (m) by `kpf-artifacts write`.

### 10.1 What changed

| Script | Change | Bytes before | After | My reading (section 7.1) | Four times |
|---|---|---|---|---|---|
| `KpfStmtDisputePoint` | `P_PRICE = 1800`, a constant of the script; `lapse` asks `int(ageb) >= max(disputePeriod, P_PRICE)` of a point of kind 2, 3 or 4 that is even and above 0, and `>= disputePeriod` of every other | 2,763 | **2,803** (+40) | +25 | +100 |
| `KpfCommittee` | `roll` writes each epoch table with `from = nf - E` (was `nf`), `until = nf + E` as before | 17,417 | **17,421** (+4) | +15 | +60 |
| `KpfExit`, `KpfCharge` | sources unchanged; recompiled by the generator, because `KpfCharge` holds the committee's length and `KpfExit` pins the charge's template | 4,639 (the exit) | the same lengths, new templates | | |
| `KpfEpochTable` | unchanged: `retire` at `until + (until - from)`, so at `nf + 3E` with the wider window | | | | |

Both came in below the four-times plan: the first 1.6 times my reading, the second a quarter of it (m). No op limit or
stack depth was near a bound in the engine runs.

The Rust side follows the scripts: `thin::P_PRICE` (1,800), `thin::is_price_point(kind, point)`, `Pointed::lapse_age()`
(the period, or `P_PRICE` where a price point waits longer); `thin_build::point_lapse` sends that age (its `ageb` and
the object's sequence); `Committee::roll` returns the table of the window `[nf - E, nf + E)`.
One line of the tool follows: `committee roll` prints the epoch it rolls to and, beside it, the window its tables serve
(`ccmds.rs`; it printed the table's window as the epoch, which `auditC3_cli` reads).

### 10.2 Choices, where the page or the brief left one open (the code is the fact)

1. **Which scripts lapse a disputed point.** `KpfStmtDisputePoint.lapse` alone for kinds 2 to 4: it serves the 183 form
   (`KpfBiState`, kinds 2 to 4) and the 249 form (`KpfBiStateBehind`, `KpfBiStateLegsBehind`, kinds 3 and 4); no
   `KpfBi*` answer, behind or legs script lapses anything, and each takes any age (`require(int(ageb) >= 0)`).
   `KpfStmtDispute.lapse` (a withdrawal of kind 1 disputed whole) is left as it is: only `KpfStmtState`'s kind 1 on the
   171 family's objects reaches it, it is not a point, and no live form states kind 1. `KpfObject` is unchanged: it holds
   its input to the age the operation says (`this.ageDaa >= age`), whatever the operation asks.
2. **An even point beyond the trace** waits `P_PRICE` too: `lapse` reads no trace. Anyone answers it RIGHT at once
   (`KpfStmtAnswerRow`), so no member is asked and nobody holds a position by it.
3. **The 171 family's kinds 2 to 4** (`KpfStmtState` on 138 bytes) wait `P_PRICE` too: one shared script. No command makes
   or works an object of that family, so its own timings (a reserve's `called + maxDelay + 3P`, `KpfRes*`) were not
   proved again.
4. **A pair whose period is above `P_PRICE`** keeps its period for every point (the `max`).
5. **The retire time** stays `KpfEpochTable`'s rule, `nf + 3E`, as the page said. Bringing it to `nf + 2E` would change
   the epoch table's template, which `KpfPriceWrite`, `KpfPriceWriteExpiry` and `KpfFeePay` pin: every library script that
   pins it. Not done; the cost is one more roll's four tables standing (4 KAS) until anyone retires them.
6. **No new check in `roll`** that `nf - E >= 0`: `attest` asks `t0 >= 0` anyway.

### 10.3 Why what counts a statement's life from the period still holds

- **The stater's next statement** (`KpfBiState.sil` 233, `KpfBiStateBehind.sil` 278, `KpfBiStateLegsBehind.sil` 283:
  the position the statement binds carries the stater's time `t0 + 2 (maxDelay + 2P) + 1`). A dispute that lapses landed
  no later than `t0 + maxDelay + P` (`lapse` reads it; a later one is dismissed), so a lapse can be sent at the latest from
  `t0 + maxDelay + P + max(P, P_PRICE)`. With `P >= P_PRICE` that is `maxDelay + 2P` after `t0`, as before. With `P <
  P_PRICE` it is `maxDelay + P + P_PRICE <= maxDelay + 4P`, because every period a match writes is 600 or more
  (`DISPUTE_MIN` of `KpfOrderMatch*`) and `3 x 600 = P_PRICE`; and `maxDelay + 4P < 2 maxDelay + 4P + 1`. So the position
  is back before its stater may state again, and the stater states again when it did: `t0 + 2,601` at the tool's terms
  (the first grid time `t0 + 2,700`), against a latest lapse of `t0 + 2,500`. Tight at a period of 600 and a max delay of
  0: `t0 + 2,400` against `t0 + 2,401` (c, and `pp4`). A position of a period below 600, which only a hand writes, would
  come back after its stater's time.
- **The late void's refund window** (`KpfStmtVoid`, `2 (maxDelay + 2P)` after `t0`) counts the statement's landing, not a
  lapse: unchanged.
- **An undisputed statement** applies at an age of the period (`KpfStmtApply`, unchanged): as fast as before (`pp3`).
- **A statement that stands again** after a right answer applies a period after the answer, or at once where the answer
  landed after the last time to dispute (`KpfStmtApply`): unchanged.
- **The other side** cannot state on a position a dispute holds: a price nobody answers holds it up to `t0 + 2,500` in
  place of `t0 + 1,300` at the tool's terms. That is the cost the page named (section 3), no more.

### 10.4 The griefer, and the answer on arrival

Where members answer, a griefer holds a right statement no longer than before: the answer lands when the note does,
and the statement, standing again, applies a period after it. Before, where the answer came later than the period (a
polling member: about 69 s against 60 s), the disputer could lapse its own dispute first, both bonds back, and the stater
stated again no sooner than its time (`t0 + 2,601`). Now that lapse is refused until `P_PRICE`, the late answer lands,
and the griefer loses half its bond. Measured in `pp5`: B's right liquidation of A, its price disputed by another key,
the lapse at the period refused; answered RIGHT 80 DAA after the dispute, applied at `t0 + 700`; a second dispute, of an
even point beyond the trace, answered RIGHT by anyone at once.

Where members do not answer, the cost is the one section 3 names, and no new kind of it. A price nobody answers holds
the position until `t0 + 2,500` in place of `t0 + 1,300` (c, at the tool's terms), so a side that disputes the price of
its own statement by another key holds the other side's statement (a liquidation of it) up to 2,500 DAA of each 2,601
(its next statement waits for its time) in place of 1,300; the other side's loop lapses it as soon as it may and states
in the gap. A right liquidation that a silent committee leaves unanswered was never applied before either: disputed
again at every statement, it lapses every time (`bilateral_step2.rs`, `two2_silence`; section 8 of
`docs/DESIGN-BILATERAL-STEP2.md`).

### 10.5 The roll one epoch back: the bound, the joiner, two prices across two tables

**The bound.** A roll to `nf` needs `tx.daa >= nf`. A time `t0` of the epoch `[e, e + E)` has its last answer at `t0 +
maxDelay + P + max(P, P_PRICE)`, 2,500 DAA after it at the tool's terms (100, 600). While that is at most an epoch (E is
3,000 on testnet-10: 500 DAA to spare), every roll before the last answer goes to `e` or `e + E`, never past them, and
the tables of either serve `t0` (`[e - E, e + E)`, `[e, e + 2E)`) and retire at `e + 3E` or later, after the last answer.
So a roll at the first dispute is enough, whoever sends it, and a jump never leaves a time unanswerable (`pp7`, and
`pp11` over every grid time of three epochs, every staleness of the committee from one to three epochs, every roll
before the last answer), where the member table did not change since the last roll; where it did, the roll serves its
new epoch alone (section 11.6), and a time of an epoch nobody rolled is left unanswerable by a roll past it. The scripts
do not hold the bound: the committee knows no pair's terms. It fails for a pair of a period above 1,100 at a max delay of
100 (`100 + P + 1,800 > 3,000`), or for a committee of an epoch below 2,500. What breaks past it, exactly (review IR13,
IR13-10): a time t0 of the epoch `[e, e + E)` is served by the roll to `e` (its tables retire at `e + 3E`, or `e + 2E`
where the table had changed before it) and, where the table did not change during t0's epoch, by the roll to `e + E`
(retiring at `e + 4E`). So a committee rolled every epoch serves a pair whose last answer comes within `4E` of t0's
epoch's start where no stake came or went (a period up to 4,450 at a max delay of 100 on the testnet's committee), within
`3E` where it changed during t0's epoch (2,950), and within `2E` at the least (1,450). The bound binds where nobody rolled
t0's epoch and someone rolls two epochs past it before the last answer; the tool's warning says both.

**A member that joined between the two epochs** (after the roll to `nf - E`, before the roll to `nf`) was in the roll to
`nf`'s tables, which served `[nf - E, nf)` too, so it signed times before it joined: a quorum bought after a dispute
priced the epoch before (review IR13, IR13-5). Corrected (section 11.6): a roll reaches back only where the table is the
last roll's, so a joiner (or a top-up) prices no time before the roll after it. Its stake answers for whatever it signs:
two prices of one time forfeit it, one price is charged (`pp9`). A member that left or was outbid can sign as before:
the window reaches back, not forward, so its last time is the end of the epoch it left in, and its exit's release (`from
+ E + U`) still comes `U` after it.

**Two prices of one time across two tables.** A time of `[nf - E, nf)` is served by the roll to `nf - E`'s tables and the
roll to `nf`'s. A member in both that signs it twice, at two prices, is forfeited by the two signatures, which name the
committee and the time, not a table (`pp10`: two notes of one time at 10 and 11 KAS taken, the member emptied). New, and
not a forfeit: where the two tables' members differ, a quorum of the later table could sign a time of the earlier epoch at
a price that no member of the earlier table signed, with no member signing twice. No longer: two tables of one time
have one member table (the later roll reaches back only where the table did not change, section 11.6), and a price two
of them attest is signed by the same members.

### 10.6 Pins moved

| Pinned | Before | After |
|---|---|---|
| `contracts/artifacts/manifest.json` (the 18 shared scripts', `DEFAULT_MANIFEST` of `either_engine.rs`) | `40f188d6…55eb` | `11a84c86…bf50` |
| `contracts/artifacts/SHA256SUMS` | `797124f9…4376` | `d875fdfd…d462` |
| `contracts/artifacts/KpfStmtDisputePoint.json` | `82e73c41…b05e` | `1e0c9ff0…ec53` |
| `contracts/artifacts/committee/manifest.json` | `ecf155f3…f6a4` | `f7a67f79…5746` |
| `contracts/artifacts/committee/SHA256SUMS` | `1a6b4099…b57f` | `e9eecd12…a588` |
| `KpfCommittee`'s template (its `template_hash`) | `4be7e798…8d98` | `bdc57bb6…ab46` |
| `KpfExit`'s template | `7bb285e5…2fe1` | `f839d3ca…4fae` |
| `KpfCharge`'s template | `1a74c305…747c` | `fac3e326…a648` |
| The library of the live forms: its first 94 scripts' code (`LIB_94`) | `f85c4f86…a7ea` | `91f939ef…1aa5` |
| all 122 (`LIB_122`) | `c067902c…05ba` | `f50d5215…580c` |
| its genesis of one copy each at 11 KAS (`LIB_GENESIS`) | `71293c39…8e13` | `b9b2c3f7…41c0` |
| its genesis's mass | 11,663 bytes, storage 476,328 | the same |
| a registry of four anchors of it (`REGISTRY_GENESIS`) | `481e2747…d966` | `26e367d2…ddf2` |
| the 183 manifest, the 249 manifest, the 171 family's manifest, `KpfEpochTable`'s template | `261e59ce…`, `dbd7d9d7…`, `c13cce4d…`, `a9f78799…` | the same |
| the committee's length in `auditC5_builders.rs` and `kpf-tests`' `auditC5_tests.rs` | 17,417 | 17,421 |
| `KpfStmtDisputePoint`'s size in `auditT1_builders.rs` (five tests of the feature `legacy`) | 2,763 | 2,803 |

So this is a new library (its genesis id) and a new committee (its script, and so its id from any genesis): a library
or a committee made before does not pass `bilateral_lib_check` or `committee check` with this build.

### 10.7 Tests

`crates/kpf-protocol/tests/auditPP_price_lapse.rs`, eleven tests in the engine (`CARGO_BUILD_JOBS=2 cargo test --jobs 2
-p kpf-protocol --test auditPP_price_lapse`):

| Test | What it holds |
|---|---|
| `pp1` | A price point of a withdrawal, a liquidation and a close (183 bytes) lapses at `P_PRICE`; told the period or `P_PRICE - 1`, the script refuses it; told `P_PRICE` and spent younger, `KpfObject` refuses it |
| `pp2` | Their row point and end lapse at the period; every kind 2 to 15 but 6 at points 0 to 5, at periods 600 and 2,000: the wait is `max(P, P_PRICE)` for even points above 0 of kinds 2 to 4 and the period for every other |
| `pp3` | An undisputed statement applies at the period, not a DAA sooner |
| `pp4` | The stater's next statement: lapsed from the last time to dispute, the position back by `t0 + 2,500` with the time `t0 + 2,601`; a statement of `t0 + 2,600` refused, of `t0 + 2,700` taken; the inequality over the periods a match writes and the max delays, tight at 600 and 0 |
| `pp5` | The griefer of a right liquidation: the lapse at the period refused, answered RIGHT on arrival, applied a period after; an even point beyond the trace answered RIGHT by anyone |
| `pp6` | The same on 249 bytes (`KpfBiStateBehind`): price at `P_PRICE`, row at the period, the stater again at its time |
| `pp7` | A roll of one epoch serves `[nf - E, nf + E)`; one that jumps an epoch nobody rolled serves it; two epochs back and after the window refused, by the model and by the epoch table's script; a roll writing the new epoch's window alone refused by the committee |
| `pp8` | The tables retire at `nf + 3E`, not a DAA sooner |
| `pp9` | A member that joined between the epochs (the table changed since the last roll) is in no table of the earlier epoch: the new roll's tables serve its own epoch alone (since review IR13, section 11.6; it signed a time of the earlier one before); its stake still forfeited by two prices, charged for one |
| `pp10` | Two prices of one time across the two tables (the table unchanged between the rolls): two notes taken, the member forfeited; one price twice no proof |
| `pp11` | The bound over three epochs of grid times, committees one to three epochs stale, every roll before the last answer |

Tests changed for the new numbers, not their meaning: `either_engine.rs` (the pins above), `auditC5_builders.rs` and
`kpf-tests`' `auditC5_tests.rs` (the committee's length, and a retire at the new time), `auditT1_builders.rs` (the size,
feature `legacy`); in `kpf-tests`, the kit's roll (`committeekit/mod.rs`) writes the window, `committee_members_tests.rs`
reads it (the times served, from the epoch before; the retire at `nf + 3E`; a table of the new epoch alone refused) and
`auditC2_tests.rs` retires at the new time.

Default run (`CARGO_BUILD_JOBS=2 cargo test --jobs 2 --workspace`): 1,014 passed, 0 failed, in 127 binaries (1,003 at
`944c2ef`); `kpf-artifacts check`: the pinned artifacts match a fresh compile.

### 10.8 Not done, and for the tool's branch

- **The loops' lapse time** (done on `par/post`, section 9.7). The tool's loops lapsed a disputed point a dispute
  period after its dispute (`bwatch.rs` `lapse_at` and the round's check; `bwatch_either.rs`; `statement lapse`; and an
  answer was signed to land before `obj.daa + dispute_period`, in `statement answer` and the loops). For a price point
  they must wait `Pointed::lapse_age()`: until they did, a loop sent a price point's lapse from the period on, the node
  refused it until `P_PRICE`, and the round alarmed. The builder already sends the right age. Not changed on this branch:
  the tool was the other branch's.
- **A new committee and library on testnet-10.** Neither is made here (no node).
- **The bound in the tool** (done on `par/post`, section 9.7, as the founder decided). Recommended: `committee create`
  refuses an epoch below `maxDelay + P + max(P, P_PRICE)` of the tool's terms (2,500), and a pair's terms above it are
  told.

## 11. As built, the corrections of review IR13

Status: built on branch `par/ir13` from `ca4695a` (8 December 2026), the corrections of
`docs/audit/REVIEW-IR13-posts-and-price-lapse.md`. Two script changes (`KpfCommittee`, `KpfEpochTable`, and the
length of the table's state in the eight scripts that read a table), their Rust model and builders, a reader of the
committee's lineage, and the tool. Nothing was sent to a node. `docs/PRINCIPLES.md` holds: a roller is anyone who rolls,
and what its tables hold comes back to it; no party is added. Marks as above.

### 11.1 Each finding, and how it is closed

| | Severity | Closed by |
|---|---|---|
| IR13-1 | high | A reader's log begins `KEEP_DAA` (3,000) behind the present, found by the selected parents' DAA scores, however late it starts; a transaction older than the log is read from the chain block of the DAA score its output is listed with. A loop begun after the posts, `price posts`, `price write --from-chain` and a member begun after the dispute all read them (11.3) |
| IR13-2 | high | Every reader follows the committee on chain by its id (`cfollow`, `committee_read::step`): from its own record, the files it has, or its log; a top-up by anyone, a join, a leave, a forfeit, a charge or a roll by another is read from the transaction that took it. No loop needs a newer file (11.3) |
| IR13-3 | high | Every statement the tool writes carries the position's legs in its own transaction's payload; the members read them there (and in the dispute's), found from the dispute by the object's own lineage, never at an address a side writes to. No loop writes legs at a side's address (11.4) |
| IR13-4 | medium | A hint alone is never believed and no post is paid on it; `--post-max` is a budget a market (11.5) |
| IR13-5 | medium | `KpfCommittee` keeps the hash of the table its last roll wrote (`last`); a roll reaches one epoch back only where the table is still that one, else its tables serve the new epoch alone (11.6) |
| IR13-6 | medium | A roll names a key in its tables (`payKey`, the roller's), and `KpfEpochTable.retire` pays it what the table holds, whoever sends it (11.7) |
| IR13-7 | low | The walk to the statement's own transaction is bounded by the statement's time (every step landed at its `t0` or later), with a guard of 128 steps (11.8) |
| IR13-8 | low | A transaction read is kept for the process; no side's address is walked; the bound is stated a round and a wake (11.8) |
| IR13-9 | low | `member run` signs a grid time only within 30 DAA of its lag; the kept file names the market, `price-T0-KEY8-MARKET8.json` (11.8) |
| IR13-10 | low | 10.5 and the terms' warning say both cases, with the times a committee rolled every epoch serves (11.8) |
| IR13-11 | low | Not changed: a script change, for the founder (11.11) |

### 11.2 Scripts and sizes (m, `kpf-artifacts write`)

| Script | Change | Bytes before | After |
|---|---|---|---|
| `KpfCommittee` | state `last` (a 32-byte push, the hash of the table the last roll wrote, zero before the first); `roll(m, tPre, tSuf, payKey)` writes `last`, reaches back only where the table is `last` (or `last` is zero), and writes `payKey` into its tables; `roll` builds its continuation itself instead of calling `cont`, so the sum of the fifteen weights is no longer run twice | 17,421 | **16,796** (-625; state 1,274 to 1,307) |
| `KpfEpochTable` | state `pay` (a key, after `until`, so that the spread stays the last value its readers read); `retire` pays it what the table holds at its own index | 3,143 | **3,249** (+106; state 648 to 681) |
| `KpfPriceWrite`, `KpfPriceWriteExpiry`, `KpfFeePay`; legacy `KpfPairC`, `KpfCrossC`, `KpfTProve`, `KpfTLiqProve`, `KpfTExitRefute` | the length of a table's state, 648 to 681 (one constant each; the spread read at its end, `until` and the members at their places, unchanged) | 726, 761, 2,075; legacy as before | the same lengths |
| `KpfExit`, `KpfCharge`, `KpfOpenC`, `KpfPendingC`, `KpfPendingX` | recompiled by the generator (they pin the changed templates or lengths) | | the same lengths |

The roll's `cont` was inlined: a flag written by every entry that changes the table (the first form tried) cost +580 bytes
at the ten call sites. The hash kept by the roll alone costs the other entries nothing.

### 11.3 The reader's log and the committee followed (IR13-1, IR13-2)

**The log.** `posts::ChainLog` begins at the chain block `KEEP_DAA` behind the present, walking back the selected parents'
headers (at most 20,000), where there is no log in the folder or it is older than `KEEP_DAA`; it is read on from its tip
each time (one `getVirtualChainFromBlock`). A dispute is answerable until `landed + max(P, P_PRICE)`; its statement landed
at most `maxDelay + P` before it; its posts after it: all within 2,500 DAA at the tool's terms, inside the log. A
transaction older than the log is read where its output is listed with a DAA score: the chain block of that score, found
by the same walk (`posts::body_at`). So 9.2 b holds: a reader begun at any time reads a post whose coin stands, waits,
or was spent by the member's next post within the log.

**The committee followed.** `kpf_protocol::committee_read::step` reads a transaction that spends the committee: the
committee it spent (its redeem script ends the input's signature script), the entry and its arguments (by the entry's
dispatch tag), and the committee it writes, replayed with the model and held to the script of the output that continues
it under the committee's id; for a roll, the epoch table it wrote, with the key it names. Nothing is trusted: an output of
the id was written by the committee's lineage, and the replay must reach that output's script. `crates/kpf-cli/src/
cfollow.rs` keeps, in the reader's folder (`committee-ID16.json`), the newest output known and the tables of the rolls
read. Each round: that output listed at its address; standing, nothing more. Spent: its rolls looked for at their
addresses (its rolls by every number of epochs up to the present's, the newest first, listings of 256 addresses, at most
2,048 epochs), and the roll found read from its own transaction for its tables where those may still serve; none
standing, the newest 100 of the log's chain blocks not read before are read for the committee's transactions, the newest
taken (those older are said, and left). Anchors: the
member's `--committee` file, the loops' `--committee` files, and every `--epoch-table` file (its outpoint names the roll
that wrote it, whose input shows the committee it spent). With none, the log alone: the market file's genesis facts give
the committee's id, which is all the log needs (they name the input that authorized the genesis, not its transaction, so
the genesis itself is no anchor; and a lineage read from its genesis would read every block since). The member's roll, a forfeit and the
tables a post or a note is held to are the followed committee's.

**Node load.** A round where nothing changed: one listing of the committee's address (and the log's newest blocks but
the last eight marked read for it). After a change: a listing of at most 256 addresses (eight where the output known is
2,048 epochs old) and the blocks of the transactions read (one roll an epoch: about three `getBlock`); where those find
nothing (a top-up, a join, a leave), the bodies of the newest 100 chain blocks of the log not read before (those after
the last round the output stood, where the log still holds it). A reader that knows nothing of the committee (no file,
no record, no transaction of it in its log yet) reads the bodies of its log's newest 100 new blocks each round until one
shows the committee: once an epoch at the latest, where members roll each epoch. A new log: at most 20,000 headers, once
a folder.

**As built, live run W3.** The members were given a committee file 182 epochs older than the committee's newest roll,
whose tables had long expired: its rolls were looked for in the first 64 epochs alone, and every chain block of the log
(1,766, two or three requests each) was read for it instead, 27 minutes a round over a remote link and a loaded machine.
That is longer than the log keeps (`KEEP_DAA`), so each round began a new log and read it all again; a token position's
price disputed meanwhile landed and passed out of the window before any round reached the disputes, and no member said a
word of it. The roll was not made either: a member's roll took four of its coins at the most, and the members' keys held
coins of 1 KAS (four tables of 1 KAS and the fee need 4.1). Now the rolls are looked for over every epoch up to the
present's (the roll found at once, by its address), at most 100 blocks are read a round, a roll takes up to sixteen coins
and says what it lacks (`auditIR13_posts_cli.rs`, `w3_a_member_given_a_file_many_rolls_old_rolls_the_newest_and_answers`
and `w3_a_lost_committee_costs_a_round_a_bounded_reading`). A dry member with the same files on testnet-10 found the
newest roll in its first round, and, over a log reaching back to the dispute, read the dispute's market from the token
statement's legs.

### 11.4 The legs (IR13-3)

The three options of the brief, with what each leaves to a hostile disputer:

| | What a side controls | What the members read | Cost |
|---|---|---|---|
| Legs at an address only the honest side's loop pays to | anyone pays to any address: the disputer fills it as A filled its own (96 coins, 0.16 KAS at its own address, more at another's since it gives each coin away) | a walk bounded by a count, or by what a griefer pays | the loop's transaction and an output a dispute |
| **Legs in the statement's own transaction** (built) | nothing: the stater signed it, and the members find it from the dispute along the object's own lineage (the dispute spends the statement, which a state transaction wrote) | one transaction a dispute, already read to hold the legs (`statement_of`) | 155 bytes of payload for one leg (`kpf-legs-1` 10, the fixed part's hash 32, the count 1, a leg's length 1 and its 111 bytes), 715 for six (c): 0.00031 KAS more a statement of one leg at the floor (m: the rounds `bilateral_step2` pins, 31,000 sompi each), about 0.0014 for six (c) |
| The dispute required to carry the legs | nothing, once `KpfStmtDisputePoint` refuses a dispute without them: but no script here reads a payload, and it would have to hold the legs to the fixed part of the statement it spends | the dispute | a change of a shared script (a new library) and a payload reader in it; another tool's honest dispute refused too |

So the stater carries its own legs: a right statement disputed by a griefer with no hint is priced from the statement
itself, and a lie's statement that omits them is priced from the honest disputer's dispute, whose tool writes them. A
statement of another tool, disputed by another tool's dispute, with neither carrying legs, is priced by no member (11.11).
`bilateral_build::bilateral_state` (183 bytes) and `either_build::state_behind_shown` (249 bytes, one leg or several)
write `post::legs_bilateral` or `post::legs_either` into the payload. `posts::market_read` reads the dispute's payload and
then the statement's own transaction; it walks no address. `bwatch.rs`'s `legs_pass` is gone.

### 11.5 The budget (IR13-4)

A hint alone is never believed: where neither the dispute nor the statement's own transaction carries the legs, the
member says so and posts nothing (the review's IR13-4 hint of market Y for a statement of X: Y's member posts nothing,
X's posts for X). `--post-max` counts the posts of one market (`posts::spent_since` by the journal's market), so the
disputes of one market spend nothing of another's.

What a griefer's own-position disputes can make a member spend, against what the griefer pays (c, the review's numbers):
a dispute that lapses costs its griefer a statement, a dispute and a lapse, about 0.029 KAS; it makes each member of the
statement's market post one record, 0.0018 KAS (181,300 sompi measured), or less where several disputes of one round go
in one post (six records about 0.0025 KAS). So each member spends at most a sixteenth of what the griefer pays (at most
a seventieth in a burst), the k members of the market together `k / 16` of it; and a member's day of one market costs
the griefer 16 KAS at the default budget of 1 KAS, about 1.7 self-positions of that market (one statement a position
each 2,601 DAA), every other market untouched. What silence costs (section 5): a member out of budget is silent at every
price of that market for the rest of the day.

### 11.6 The roll's table (IR13-5)

`KpfCommittee.roll` keeps `last = blake2b(the table it writes)`; the tables it writes serve `[nf - E, nf + E)` where the
table is `last` (or `last` is zero: no roll before), `[nf, nf + E)` where it is not. The table of the last roll is, by the
committee's rule (a change takes effect with the next roll), the table of the epoch before; a joiner, a top-up, a leave, a
forfeit or a slash after it changes the table, and the next roll then serves its own epoch alone, the epoch before served
by the last roll's tables. So stake that came after a time was stated prices that time only where nobody rolled the
time's epoch before it came (below). Measured: the review's D joins after the lie of 11,800 with 140 KAS; the roll to
12,000 serves `[12,000, 15,000)`; D's note of 11,800 is refused; the members' note of 11,800 beside the roll to 9,000's
table is taken (`auditIR13_roll_back`, `ir13_5`). Size (m): `KpfCommittee` 17,421 bytes before, 16,796 after, its state
1,274 and 1,307 (11.2); the brief's other form, the earlier member set carried whole (600 bytes an argument and a second
kind of table), was not needed.

What it costs: a roll that jumps past an epoch nobody rolled serves it only where the table did not change since the
last roll, and anyone's 1 KAS top-up is a change (measured: from the roll to 9,000 straight to 15,000 serves
`[12,000, 18,000)` unchanged, `[15,000, 18,000)` after a top-up). Members' loops roll every epoch at its start (9.1, item
1), and with IR13-6 a roll costs only its fees, so no epoch is left unrolled where a member is up.

What it does not close: a script reads no clock, so a roll proves it came after its epoch began, not how soon. Where
nobody rolled a time's epoch before the stake came (the liar lies at t0 of an epoch nobody rolled, joins, and rolls to
that epoch itself), its tables carry that stake for the times of their own epoch, t0 among them; the joiner's price is
chargeable (`KpfCommittee.charge`) as any member's. Rolling at the start of each epoch is what closes it; the window back
is a convenience for an epoch nobody rolled.

### 11.7 The retire (IR13-6)

Chosen: the retire pays the roller, recorded in the table. The other option, the members' loops no longer counting on the
4 KAS, leaves a roll each epoch at 4 KAS to whoever retires the tables first, 1,152 KAS a day a committee at the testnet's
parameters (c: 288 rolls, four tables of 1 KAS), or no roll each epoch, which IR13-5 rests on. With the payee: a roll costs
its fee (0.023 to 0.055 KAS, 4.1) and four retires' fees, about 11 to 20 KAS a day a committee (c, 4.4), and 12 KAS
stand at a time (three rolls' tables), each back to its roller at `nf + 3E`. Script cost: `KpfEpochTable` +106 bytes
(the key in its state, 33, and the payout's check), the roll's key in its spk (inside the committee's -625).
`committee_build::roll` names its `change_to` (the roller's key); `committee_build::retire` pays the table's value to its
`pay` at output 0, the sender's coins paying the fee. A member's loop retires the tables its rolls wrote, as before; the
KAS now come back to it whoever sends the retire (`ir13_6`: S's retire pays F; a retire that pays S is refused).

A reader needs the key to find a table (it is in the table's script): the follower reads it from the roll's own
transaction (11.3).

### 11.8 The lows

- **IR13-7.** `posts::statement_of` walks back while each step landed at the statement's `t0` or later (the statement's
  own transaction has `t0` as its lock time, and every dispute and answer of it came after), with a guard of 128 steps:
  sixty-four cycles of dispute and answer, each losing the griefer three quarters of a bond (9.6 KAS at the least bond).
- **IR13-8.** A transaction read is kept for the process (`posts::READ`, 8,192 at the most); `market_read` reads no
  side's address (it read 104 transactions a price dispute: now the statement's own transaction, kept). A round of a
  member, a wake: the chain's ids from the log's tip; the two dispute lists; for each new dispute its block; for each
  price dispute in its window the walk to its statement (read once); its own posts and the table's members' posts (each
  transaction read once); the committee's address. The node notifies a change at the dispute scripts' addresses, which
  every library shares: the wake on any library's dispute stays (a notification names an address, not a covenant id).
- **IR13-9.** `member run` signs a grid time only while the present is within its lag and 30 DAA more (live; a trial with
  `--daa` and no node signs as asked); begun later, it says so and signs the next grid time. The kept file is
  `price-T0-KEY8-MARKET8.json` (`posts::kept_name`); `kept` reads it, or the name of before where its market is the one.
- **IR13-10.** 10.5 says what breaks past the bound, exactly, and the warning of the terms says it too: a committee
  rolled every epoch keeps a table of a time `4E` after its epoch begins where no stake came or went, `2E` at the least,
  and a time of an epoch nobody rolled is lost to a roll two epochs past it.
- **IR13-11.** Not changed (11.11).

### 11.9 Pins moved

| Pinned | Before | After |
|---|---|---|
| `KpfCommittee`'s template (its `template_hash`) | `bdc57bb6…ab46` | `9a655547…82c2` |
| `KpfEpochTable`'s template | `a9f78799…db4c` | `1f2b52d5…a9ba` |
| `KpfExit`'s template | `f839d3ca…4fae` | `658f9c72…58f4` |
| `KpfCharge`'s template | `fac3e326…a648` | `4c9285a5…92ca` |
| `contracts/artifacts/committee/manifest.json` | `f7a67f79…5746` | `e0da600c…f019` |
| `contracts/artifacts/committee/SHA256SUMS` | `e9eecd12…a588` | `e4943dd3…bba1` |
| `contracts/legacy/artifacts/committee/manifest.json` (`KpfPairC` `754cf2ad` to `c74f8bba`, `KpfOpenC` `4c8da090` to `e0cea124`, `KpfCrossC` `241da7f8` to `a2423b84`; `KpfPendingC`, `KpfPendingX` the same) | `68d64e18…` | `73ff70c3…` |
| `contracts/legacy/artifacts/committee/SHA256SUMS` | `6da4255a…` | `02387ee0…` |
| `contracts/artifacts/manifest.json` (`DEFAULT_MANIFEST` of `either_engine.rs`; `KpfPriceWrite`, `KpfPriceWriteExpiry`, `KpfFeePay` and the legacy `KpfTProve`, `KpfTLiqProve`, `KpfTExitRefute`, each its length as before) | `11a84c86…bf50` | `378fff29…5be4` |
| `contracts/artifacts/SHA256SUMS` | `d875fdfd…d462` | `1243c8d4…85a2` |
| The library of the live forms: its first 94 scripts' code (`LIB_94`) | `91f939ef…1aa5` | `9f94af40…3f1b` |
| all 122 (`LIB_122`) | `f50d5215…580c` | `78a7f204…4525` |
| its genesis of one copy each at 11 KAS (`LIB_GENESIS`) | `b9b2c3f7…41c0` | `9923d51a…4b6d` |
| its genesis's mass | 11,663 bytes, storage 476,328 | the same |
| a registry of four anchors of it (`REGISTRY_GENESIS`) | `26e367d2…ddf2` | `92575279…66a6` |
| the 183, 249 and 171 manifests, `KpfStmtDisputePoint` | `261e59ce…`, `dbd7d9d7…`, `c13cce4d…`, `1e0c9ff0…` | the same |
| the committee's length in `auditC5_builders.rs` and `kpf-tests`' `auditC5_tests.rs` | 17,421 | 16,796 |
| a statement's rounds in `bilateral_step2.rs` (the legs in its payload: 31,000 sompi a statement) | 2.016882, 0.991880, 0.041878 KAS | 2.017192, 0.992190, 0.042188 |

So this is a new committee (its script) and a new library (its genesis id): a committee or a library made before does
not pass `committee check` or `bilateral_lib_check` with this build.

Merged with the live t0 fix, marks step 1 and the corrections of review IR10 (the library of 124, a second copy of each
script a match of a side behind runs): the default manifest `c0a8f498…4330` (the t0 fix's, `KpfStmtState`) to
`26004ef0…0da0`; the first 94 `b034e972…54be` to `2f8a2210…a137`; all 124 `c36641d4…a760` to `774e884f…c282`; the
genesis of one copy each at 11 KAS `4f125ac3…f9ad` to `b0477730…baaa`, its mass the same (12,011 bytes, storage
490,874 of 500,000; the tool's least copy still 13 KAS, by its rule for 136 outputs); the registry `b18c73d8…516d` to
`03a760c7…2a63`; the 183 manifest (`ab923f5b…`) and the 249 manifest (`aa9adc72…`) the same. A statement's rounds in
`bilateral_step2.rs` take both the t0 fix's 2,600 sompi and the legs' 31,000: 2.017218, 0.992216 and 0.042214 KAS. Every
statement builder, the mark's (kind 2 on `KpfBiStateBehind`) and a stranger's close among them, writes the position's
legs in its payload and locks to t0 (`auditIR12_t0_future.rs`, `every_builder_locks_a_statement_to_t0` and the legs
form's test).

### 11.10 Tests

The review's seven tests, turned to hold the corrected behaviour (their assertions marked "THE CORRECTION"):

| Test | What it holds |
|---|---|
| `auditIR13_posts_cli` `ir13_1_a_reader_begun_after_the_posts_landed_reads_them` | B's loop begun 31 blocks after the posts, with a fresh folder, reads the three and writes the note, writing no legs; `price posts` and `price write --from-chain` with fresh folders read the three and attest 10 KAS |
| `ir13_1_a_member_started_after_the_dispute_landed_answers_it` | member 0 begun 31 blocks after the dispute says it signs no past time and posts its kept signature; A's loop reads three posts and writes the note |
| `ir13_2_a_top_up_by_anyone_is_followed_and_the_posts_go_on` | after a stranger's top-up and the roll to 36,000 (its tables serving `[36,000, 39,000)`), each member's loop with the files of before follows the committee on chain (it says the step `roll` it read) and posts; B's loop, given the old table alone, reads the three posts against the new table and writes the note; its record holds the roll's table |
| `ir13_3_a_side_filling_its_own_address_hides_nothing` | A disputes with an empty payload; members 0 and 2 read the legs from the statement's own transaction and post at once; after A's 96 self-transfers, member 1 begun then reads them all the same; B's loop writes the note and answers RIGHT |
| `ir13_4_a_hint_alone_makes_no_member_post` | Y's member posts nothing for a dispute of X hinting Y; X's member posts for X; a statement whose own transaction carries no legs, disputed with a hint of its own market and time: nobody posts, on a hint alone |
| `auditIR13_roll_back` `ir13_5_a_quorum_bought_after_a_dispute_prices_no_time_of_the_epoch_before` | the review's D: the roll to 12,000 after its join serves `[12,000, 15,000)`; D's note of 11,800 refused; the members' note beside the last roll's table taken; the next roll reaches back again; a jump serves an epoch nobody rolled where the table did not change, not after anyone's top-up |
| `ir13_6_a_retire_pays_the_roller_whoever_sends_it` | the roll's tables name F; S's retire pays F the table's 1 KAS and S only its fee; a retire that pays S, or one a DAA early, refused |
| `auditIR13_posts_cli` `w3_a_member_given_a_file_many_rolls_old_rolls_the_newest_and_answers` | live run W3: the committee of the file given rolled at once by seventy epochs, long before the log; member 0, its key holding eight coins of 1 KAS, follows it to that roll by the roll's address, rolls it by two epochs (spending it, with five coins), reads the dispute; once its roll lands, takes its tables and posts |
| `w3_a_lost_committee_costs_a_round_a_bounded_reading` | live run W3: a committee followed nowhere (a top-up and a roll older than the log) costs a member's round at most the newest 100 chain blocks of 300 new in its log, said; the next round reads only the five after them |

New: `committee_read::tests::a_top_up_and_a_roll_are_read_back_from_their_transactions` (the lineage reader on a roll
and a top-up by anyone). Changed for the new behaviour, not their meaning: `posts_cli` (the griefed close is answered from
the statement's legs at once; the disputes at three times are of statements of those times, as a dispute's time is its
statement's; the budget's words say the market), `auditPP_price_lapse` (`pp9`: the joiner between the epochs prices no
time of the earlier one; `pp10`: two tables of one time where the table did not change), `bilateral_step2` (a
statement's rounds, the legs' 31,000 sompi), `either_engine` (the pins above), `auditC5_builders` and `kpf-tests`'
`auditC5_tests` (the committee's length; a retire's payout), `kpf-tests`' kit (`committeekit`: its roll names a key and
writes the window as the script does; `pay_out`), `auditC1_tests`, `auditC2_tests` (`c2_bounded_...`: the retire pays the
roller, review C1's N2 reversed), `committee_members_tests` and `committee_paths_tests` (a retire's payout).

`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR13_posts_cli`: 5 passed;
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR13_roll_back`: 2 passed.
Default run (`CARGO_BUILD_JOBS=2 cargo test --jobs 2 --workspace`): 1,040 passed, 0 failed, in 131 binaries (1,039 in 131 at `ca4695a`: the review's seven now hold the corrections, and the unit test of `committee_read`). `kpf-artifacts check`: the pinned
artifacts match a fresh compile.

### 11.11 For the founder to decide

1. **IR13-11, the note's writer shades the price within the spread.** Every member's signature of a disputed time is
   public with posts; a writer picks `p` within the spread of the posts it includes, and two notes of one time race to the
   answer, so a stater's price may pass up to about twice the spread in its favour. The correction is a script change
   (the answer reads the median of the note's prices, or the citation carries the posts' least and most); not done here.
   Recommended: decide with the next library change; the spread is 0.1 % on the testnet, a twentieth of the least
   tolerance.
2. **A statement whose own transaction carries no legs** (another tool's), disputed by a dispute that carries none:
   no member posts, and the point lapses. Recommended: accept; the tool always writes them, and a tool that does not has
   made its own price unanswerable.
3. **Late rolls** (11.6): the window back no longer admits later stake, but a roll proves no "before". Recommended:
   members' loops roll at the start of each epoch, as built; run W3 measures how late the rolls come.
4. **The cost of IR13-5:** a top-up by anyone (1 KAS, into a member's stake) stops the next roll reaching back. Recommended:
   accept; with every epoch rolled no time needs the window back.
5. **A new committee and a new library** on testnet-10 (the committee's and the table's scripts, and the library's
   scripts that pin the table, changed). Recommended: make them with W3.
