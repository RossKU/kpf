# The price band: the writer of a note shades no price (review IR13-11; on paper, 9 December 2026)

Status: built (build BAND, 9 December 2026): "As built, build BAND" at the end says what was built and where it departs
from this paper; the founder's decisions of section 8 were taken as recommended, and option A, the median, is dropped
(decision 6). The paper as it was approved: a design at branch `par/ir1311` from `push/clean` (`3272b24`), no script,
model, builder or tool changed. The sizes and stacks of section 4.6 were measured on a trial compiled in a scratch copy and thrown away; the
arithmetic of section 2 is by `node -e`. `docs/PRINCIPLES.md` holds over this page: nothing here adds a party. Anyone
writes a note, as now; the members sign every grid time, keep it, and post only on a dispute (form P); no price is
relayed or broadcast, and no message passes off chain.

Marks: **(m)** measured on the trial (the engine's own run of the transaction); **(c)** computed here from the
scripts' rules; **(e)** estimated. Ten DAA a second. Fees at the tool's relay floor (100 sompi a gram). The testnet's
terms: a spread `s` of 10 basis points (`CommitteeParams::testnet`), a tolerance `g` of 50 (`CMarket::testnet`), so
the most spread a citation may carry is 12 (`SPREAD_MARGIN` 4); a quorum of 6,700 bp of the weight.

## 0. The answer first

1. **Recommended: the band, judged at the verdict's end** (option B, section 2.3). `KpfPriceWrite` writes into the
   note the least and the most of the prices the attest includes (`lo`, `hi`); `KpfPriceCite` shows them; an answer
   judges a stated price RIGHT against the band's narrow end and WRONG against its wide end. A price is right where it
   is right against every price the note includes, and wrong where it is wrong against every one.
2. **The race of two notes then decides nothing.** Every valid note of one time includes a quorum of one member table,
   and a quorum is above half of the weight, so two notes share a member and its one price: no stated price is
   provably RIGHT under one note and provably WRONG under another (section 2.3, the proof in four lines). Two notes that
   did would carry two prices of every shared member, at least 34 % of the weight, each a forfeit anyone sends.
3. **What a liar passes** (c), a stater whose favour is a higher price, members signing one price `T`: today up to
   **+20.02 bp** over the posts (+24.03 at the most spread of 12), of which **10.02** (12.03) beyond what an honest
   note gives; with the band **+10.00** (12.00), the spread every stater has, and **nothing** beyond it. With the
   members apart (the measured most of two readers, 15.54 bp), the band never passes more than the spread above the
   posts' weighted median, and often less. On a position of 100 KAS of notional: today 0.20 KAS over the posts (0.10 beyond an
   honest note), with the band 0.10 (nothing beyond); on 1,000 KAS: 2.00 (1.00), then 1.00 (nothing).
4. **The mirror, which the review did not name.** The same freedom lets a griefer's own note answer WRONG any price
   more than a sompi above the posts: today an honest stater's spread exists only while its own note lands first.
   With the band a price is WRONG only beyond the spread of every included post, as an honest note says.
5. **Scripts:** `KpfPriceWrite` (the band: 726 to 1,824 bytes, m), `KpfPriceCite` (two pushes more in its head and its
   hash: 3,391 to 3,421), and the five answers that judge a stated price (1,703 to 1,764 and the like:
   `KpfBiAnswerPrice`, `KpfBiAnswerPriceBehind`, `KpfBiAnswerPriceHoldingFee`, `KpfBiAnswerPriceHoldingFeeBehind`,
   `KpfBiAnswerPriceLegsBehind`). **Not** `KpfEpochTable` or `KpfCommittee`: no new committee, no stake moves.
   **Not** `KpfStmtDisputePoint`. The three legacy readers of a citation are recompiled unchanged (the head's first
   159 bytes stay where they are). The deepest stacks (m): the answers 113 to 115 before, 114 to 116 after; the
   citation 49 to 51; the note's writer 40 to 48: far below the 185 of `KpfBiApplyWithdrawBehind` and the budget of
   230. Run at the engine, the trial refuses the liar's RIGHT and the griefer's WRONG that today's scripts take
   (section 4.6).
6. **Cost** (m): 0.0024 KAS more an answered dispute (a note 1,098 bytes and 0.0022 KAS more, an answer 109 bytes and
   0.0002 more), against 0.05 to 0.12 today; a second note of a time, where a stater needs one, 0.014 KAS and 1 KAS
   held until reclaimed. A new library; no new committee.
7. **What it costs in kind:** a stated price between the band's two ends is provable neither way. It lapses at
   `P_PRICE`, both bonds back, the stater's time written. That zone is empty where the members sign one price, and as
   wide as the members' disagreement between the quorum's ends where they do not (up to 7.8 bp of the measured worst).
8. **Several markets:** one note a market, one band a market; the rule is the same per market and the guarantee of
   item 2 holds per committee, market and time (section 6).
9. **Option A, the median, is dropped** (decision 6): two notes of one time still race over the members' disagreement
   (up to 7.8 bp of the measured worst), at as many bytes or more. Section 2.2.

## 1. The path of the finding, as built

### 1.1 The chain from a member's signature to an answer

| Step | Script and lines | What whoever writes it chooses |
|---|---|---|
| A member signs `blake2b("kpf-tick-1" ‖ committee ‖ market ‖ t0 ‖ price_i)` at every grid time and keeps it; on a dispute of a price it posts it (form P) | `member run`; `crates/kpf-protocol/src/post.rs` (the post); `docs/RESEARCH-COMMITTEE-ONCHAIN.md` 2.1, 9 | nothing: its own feed |
| `KpfEpochTable.attest(market, t0, p, bits, prices, sigs)`: each member of `bits` signed `prices[i]`, each within `spreadBps` of `p`; their weight at least the quorum | `contracts/committee/KpfEpochTable.sil` 71-118 (106: `dev * BPS <= p * spreadBps`; 114: the quorum) | **`p`, and which signed members to include** (30-33: "Whoever builds the claim chooses p and which signed members it includes") |
| `KpfPriceWrite.write` writes a `KpfPriceNote` whose state is `blake2b(9, committee, market, t0, p, spread)` | `contracts/KpfPriceWrite.sil` 94-134 (104: `p` read from the attest; 116: the hash) | nothing more |
| `KpfPriceCite.cite` holds that a chain block accepted the note's transaction and shows, at the head of its signature script, block, committee, market, `t0`, `p`, spread, owner | `contracts/KpfPriceCite.sil` 41-118 | which note to cite |
| An answer reads `c = p` and the spread at fixed offsets of the citation and judges row i's price `a`: in the stater's favour within the spread of `c`, against it within `g`; `require(ok == verdict)` | `contracts/KpfBiAnswerPrice.sil` 226-272, and the same lines in its four twins (section 4.4) | which citation, and the verdict it asks |

So the one number every answer judges by is `p`, and `p` is the writer's within a band of about twice the spread
around the posts. The epoch table's own comment says so and prices it: "the claim's tolerance g is what that may cost
a party". What changed is who may write a note.

### 1.2 Why form P makes it anyone's

Before form P a writer needed the members' signatures, handed over off chain: in practice only the side the members
answered. With form P every member's signature of a disputed time is a payload on chain within seconds of the
dispute (`docs/RESEARCH-COMMITTEE-ONCHAIN.md` 2.1, 9.1), and "one note of a market and a time serves every answer of
that time", but nothing stops a second note: any copy of the posts written with another `p` and another set of
members is as valid. A citation is of a transaction, not of the one note of a time (`KpfPriceCite.sil` 1-11). The
answer spends the disputed point, so the first answer to land decides; a statement that stands again after RIGHT may be
disputed again within its last time to dispute and the race runs again.

### 1.3 The liar's path, in sompi (c)

Three members sign 10 KAS (`T` = 1,000,000,000 sompi) for `t0`. B is long the leg and closes (a higher price favours
B, `thin::stater_favours_up`); the spread is 10.

1. B states its close at **10.02002002 KAS** (+20.02 bp). A disputes the price (point 2).
2. The members post 10 KAS each. B's loop is ready (it planned the lie) and writes a note with
   `p = 1,001,001,001`: each post is within the spread of it (`(p - T) x 10^4 = 10,010,010,000 <= p x 10 =
   10,010,010,010`).
3. B's answer: `hi = p x 10,010 / 10^4 = 1,002,002,002`: the price is not above it, **RIGHT**. A's bond is lost: a
   quarter to B, a quarter to B's answering key, half to the copy.
4. A's honest note at `p = T` would give `hi = 1,001,000,000`: **WRONG**. Both notes are valid. B's landed first.

At the most spread a citation may carry (12): the liar's note at `p = 1,001,201,441`, its price up to **+24.03 bp**.

### 1.4 The griefer's path, the same freedom the other way (c)

An honest stater's price `a` in its own favour by up to the spread is meant to be right. A griefer that disputes it
writes its own note at the other edge, `p = ceil(T x 10^4 / 10,010) = 999,001,000` (each post within the spread),
so `hi = 1,000,000,001`: **any price more than one sompi above the posts is WRONG** under the griefer's note, and the
stater's bond is lost where the griefer's answer lands first. A stater that is neither side's key (a close of a called
reserve's position by anyone) is held to the spread on both sides, and the griefer moves `p` to whichever edge the
price is not on: every price within the spread of the posts but the posts' own is provably RIGHT by one note and
provably WRONG by another.

The tool's own statements are stated 12 bp against their stater (`bwatch.rs` 1096-1117, `shade`), so the honest loops
lose this race only where their feed reads more than 12 bp above the posts (two readers of one grid time were above 10
bp apart at 0.69 % of the grid times, 15.54 at the most: `docs/ARCHITECTURE.md` 3184). A stranger's statement, stated
at its feed unshaded, loses it at every grid time where its feed is not the posts'.

### 1.5 What bounds it today

The answers ask `spread x 4 <= g` (`KpfBiAnswerPrice.sil` 239), so a writer's `p` moves at most a quarter of `g`
either way, and a price passes at most twice the spread beyond the posts. Nothing else binds it: no bond is at risk
for the writer of a note, a note costs about 0.012 KAS (m: 5,875 bytes, 1,175,000 sompi, the 1 KAS it holds back by
`price reclaim`), and the writer is the side the answer pays.

## 2. The options

### 2.1 What a correction must do

- **The liar:** no stater passes more than the spread `s` in its favour from the members' prices, whoever writes the
  note.
- **The griefer:** no honest price within the spread is made WRONG by a note somebody chose.
- **The race:** the verdict does not depend on which note lands first.
- **The standing decisions:** the committee signs only on a dispute, nothing is relayed, members post on a dispute only;
  no round among members, no leader, no message off chain.
- **Cheap:** no new committee where avoidable (a new committee moves every member's stake), stacks within the budget
  of 230 of the engine's 244.

The arithmetic below covers every quorum a writer may include: the testnet's world of the tests (three members of
30, 22 and 15 KAS, a quorum of 45: every quorum includes the member of 30) and fifteen equal members (a quorum of
eleven), each with the members signing one price, or apart by 7.27 bp (two readers' 99th of a hundred) and by 15.54 bp
(their most). "Liar" is the highest price provably RIGHT under some valid note, "griefer" the lowest provably WRONG
under some valid note, both in basis points above the middle post, for a stater whose favour is a higher price (c,
`node`, over every subset of quorum weight and every `p` the epoch table takes).

### 2.2 A: the note's price is the median of what it includes (dropped)

Option A asked `p` to be a weighted median of the included prices, in `KpfEpochTable.attest` (a new committee) or in
`KpfPriceWrite`. It removes the shading where the members sign one price, but the writer still chooses the quorum and
so the median: two notes of one time race over the members' disagreement between the quorum's medians (up to 7.78 bp
beyond the spread with the testnet's three members 15.54 bp apart), at 1,079 bytes more an attest or 2,011 more a
note. Dropped by the founder's decision 6 (section 8); its trial was not kept.

### 2.3 B: the band of the included prices, judged at the verdict's end (recommended)

**The rule.** The note carries `lo` and `hi`, the least and the most price the attest includes, which `KpfPriceWrite`
reads from the attest (the epoch table checked each signature). An answer judges with two ends of the band:

- **RIGHT** asks the price within the tolerance of every included price: in the stater's favour no further than the
  spread from `lo` (where a higher price favours it; from `hi` where a lower one does), against it no further than `g`
  from the other end.
- **WRONG** asks the price beyond the tolerance of every included price: beyond the spread from `hi` in its favour, or
  beyond `g` from `lo` against it.
- A stater that is neither side's key: RIGHT within `[hi - s, lo + s]`, WRONG outside `[lo - s, hi + s]`.

In the script this is one swap: the upper bound is built from `lo` and the lower from `hi` where the verdict asked is
RIGHT, the other way where it is WRONG; the rest of today's rule, its rounding and its cap at the price limit stay
(section 4.4).

**Why no race (c).** Write `U(x)` for the upper bound the rule builds from `x` and `L(y)` for the lower bound from
`y`: each is monotone (a product by a constant, rounded, capped at the limit). Two valid notes `N1`, `N2` of one time
share a member `m` and its one price `x_m` (below), so `lo1 <= x_m <= hi2` and `lo2 <= x_m <= hi1`. RIGHT under
`N1` means `L(hi1) <= a <= U(lo1)`; WRONG under `N2` means `a > U(hi2)` or `a < L(lo2)`. From `lo1 <= hi2`,
`U(lo1) <= U(hi2)`; from `lo2 <= hi1`, `L(lo2) <= L(hi1)`. So a price RIGHT under `N1` is WRONG under no `N2`. The other conditions of a
verdict (the row's chain, a price above nothing) do not read the note.

**Why they share a member.** An attest's included weight is at least `ceil(total x quorumBps / 10^4)`
(`KpfEpochTable.sil` 114), and `quorumBps` is above half (`KpfCommittee.sil` 276), so two quorums of one total share
weight above nothing, and every included member has weight above nothing (`KpfEpochTable.sil` 100). Two notes of one
time are attested by tables of one member table: the tables of a time are those of the roll to its epoch and, where the
member table did not change, of the next roll (`docs/RESEARCH-COMMITTEE-ONCHAIN.md` 11.6; a roll reaches back only
where its table is the last roll's). A member that signed two prices so that two notes conflict signed two prices of
one time: `member forfeit` empties it (anyone, no judge), and a conflict needs every shared member to have done so, at
least `2 x 6,700 - 10,000 = 3,400` bp of the weight.

**What a liar passes.** At most the spread above the least price of the quorum it includes, which is at most the
posts' weighted median (a quorum holds more than half the weight), so never more than an honest note at the median
gives; less where the members are apart. Where they
sign one price it is today's honest rule exactly: `lo = hi = p`.

**What it costs in kind.** A price above the narrow end and within the wide end is provable neither way: it lapses at
`P_PRICE` (1,800 DAA), both bonds back, the position as the statement bound it with the stater's time written
(`KpfStmtDisputePoint.sil` lapse; `docs/DESIGN-COMMITTEE-LIMITS.md` 1.1). That zone is empty where the members sign one
price. A liar that aims at it gains nothing (its statement is undone) and loses its turn; an honest loop's statement,
shaded 12 bp against its stater, falls in it only where its feed reads more than 22 bp above the least post of the
quorum it chooses (c: 12 + 10), beyond the 15.54 bp two readers were ever apart. Today the same prices are a race.

**Bytes.** The note's output is the same 122-byte script (its state is a hash: 120 bytes hashed in place of 102). The
citation's head is 177 bytes in place of 159 (two pushes of 8 after the owner). The note's transaction carries the
larger `KpfPriceWrite` (+1,098 bytes, m), the answer's the larger `KpfPriceCite` (+30) and answer (+61) and the head's
18: +109 bytes an answer (m, section 4.6).

### 2.4 B0: the band judged at one end for both verdicts

The review's second proposal, read literally: "the citation carries the posts' least and most and the answer judges
against the band of the posts". If both verdicts read one end (RIGHT and WRONG both against `lo + s` in the stater's
favour, say), the writer still chooses the quorum and so `lo`: the liar includes the quorum of the highest prices, the
griefer every post, and the race stays over the members' disagreement. If both read the wide ends (RIGHT up to
`hi + s`), the liar includes every post and passes up to the spread above the highest. Only the two ends by verdict
remove the race. B0 is not recommended; B is the review's proposal made exact.

### 2.5 Others, not recommended

| | What it is | Why not |
|---|---|---|
| C | `p` must be one of the included prices | The writer chooses which: the liar's `p` is the highest post of a quorum, the griefer's the lowest. A race over the members' disagreement, as A |
| D | One note a time: the first note written closes the time | A script reads no other output than it spends; a per-time object would be one more object a dispute spends and contends for, on four epoch tables in parallel. The first writer would still choose, and a griefer that writes first wins |
| E | The members sign one common price or band | Needs a round among members, a leader or a message off chain: against the standing decisions (no relay, posts only on a dispute, no round; `KpfEpochTable.sil` 30-31) |
| F | The note carries the hash of every included price, and the answer reads them all | The same verdicts as B at fifteen prices (120 bytes) more a citation, a loop of fifteen in each of five answers (their stacks and sizes, five times), where B computes the two numbers once in `KpfPriceWrite` |
| G | A tighter spread or a smaller `SPREAD_MARGIN` | Narrows today's shading, removes neither the race nor the griefer's lever; honest members apart by more than about twice the spread then attest nothing (fail closed) |

### 2.6 The numbers (c)

Basis points above the middle post. "Honest": one note at the middle post, right up to the spread (+10.00). "Liar":
the highest price provably RIGHT under some valid note; "griefer": the lowest provably WRONG under some valid note.
Where the liar's number is above the griefer's, the prices between are a race (each provable both ways, by two notes);
where it is below, the prices between are provable neither way. For the three members, each rule's worst over the six
ways of giving the three prices to the three weights: the liar's highest and the griefer's lowest, and the widest zone
between them.

**Spread 10 (the testnet's):**

| Members | Today: liar / griefer | **B, band: liar / griefer** |
|---|---|---|
| any number, one price | +20.02 / +0.00: a race 20.02 wide | **+10.00 / +10.00** |
| 30/22/15 KAS, 7.27 bp apart | +20.02 / +0.00: a race up to 20.02 wide | **+10.00 / +10.00: neither, up to 3.64 wide** |
| 30/22/15 KAS, 15.54 bp apart | +20.02 / +0.00: a race up to 20.02 wide | **+10.00 / +10.00: neither, up to 7.78 wide** |
| fifteen equal, evenly over 7.27 bp | +18.46 / +1.56: a race 16.90 wide | **+8.44 / +11.56: neither, 3.12 wide** |
| fifteen equal, evenly over 15.54 bp | +16.68 / +3.33: a race 13.35 wide | **+6.67 / +13.33: neither, 6.66 wide** |

**Spread 12 (the most a citation carries at `g` 50):** one price: today +24.03 / +0.00; B +12.00 / +12.00. Three
members 15.54 bp apart: today +24.03 / +0.00; B +12.00 / +12.00 (neither, up to 7.78 wide). Fifteen over 15.54 bp:
today +20.69 / +3.33; B +8.67 / +15.33.

With the band the liar's highest is at most the honest line (+10.00, +12.00 at the spread of 12) and the griefer's
lowest at least it, in every row: neither passes the honest note's line. A quorum of the testnet's three members
always holds the member of 30 KAS; where its price is the middle one, every rule gives the honest line exactly,
except today's (+20.02 / +0.00 in every assignment).

### 2.7 In KAS (c)

The stater's gain from a price is the leg's units times the price moved: its notional times the basis points. Where a
statement's price becomes the leg's entry (a withdrawal, a mark), the next statement at a true price takes its shade
back, so a position's shade is that of its last statement, not a sum (e).

| Notional | Today, over the posts (beyond an honest note) | B, over the posts (beyond an honest note) |
|---|---|---|
| 100 KAS (`P183`, `P249-1` of `docs/ECONOMICS-AS-BUILT.md`: 10 units at 10 KAS) | 0.20 KAS (0.10) | 0.10 (0) |
| 1,000 KAS | 2.00 (1.00) | 1.00 (0) |
| 10,000 KAS | 20.02 (10.02) | 10.00 (0) |

At the spread of 12: today 0.24, 2.40, 24.03 KAS; B 0.12, 1.20, 12.00.

Today's griefer, where its answer lands first, undoes an honest statement and costs its stater the bond: 2 KAS on
`P183`, 1 KAS on `P249-1`, half of it paid to whoever answered (the griefer's key), the rest kept by the copy
(`KpfBiAnswerPrice.sil`, `ends`). Against today's liar nothing is at risk: the answer lands or it does not. Against
B's, a price beyond the band is WRONG (its bond lost) or provable neither way (its statement undone, its turn lost).

## 3. Recommendation

Build B with the next library, as one change: `KpfPriceWrite`, `KpfPriceCite` and the five answers, and the tool to
write and judge bands. It closes the liar's shading, the griefer's lever and the race together; it leaves the
committee, its stake and every member's loop as they are; its cost is 1,098 bytes a note and 109 an answer, 0.0024
KAS an answered dispute.

## 4. The changes, script by script (B)

### 4.1 `KpfPriceWrite.write`

After the spread is read (line 111), and before the note's hash:

```
        // The band. lo and hi are the least and the most price the attest
        // includes. The epoch table checked each of them.
        int b = int(byte[8](OpTxInputScriptSigSubstr(u, ATTEST_BITS_AT + 1, ATTEST_PRICES_AT)));
        byte[] ps = OpTxInputScriptSigSubstr(u, ATTEST_PRICES_AT + 2, ATTEST_SIGS_AT);
        int lo = PRICE_LIMIT + 1;
        int hi = 0 - 1;
        for (i, 0, N, N) {
            if (b % 2 == 1) {
                int x = int(byte[8](ps.slice(8 * i, 8 * i + 8)));
                if (x < lo) { lo = x; }
                if (x > hi) { hi = x; }
            }
            b = b / 2;
        }
        require(lo <= hi);
```

with `N = 15` and `PRICE_LIMIT = 900000000000000` as `KpfEpochTable` has them, and the note's state

```
        byte[32] h = blake2b(i9(NOTE_TAG) + p33(rid) + p33(mkt) + i9(t0) + i9(price) + i9(spread) + i9(lo) + i9(hi));
```

with a new `NOTE_TAG` (a number no state of the library uses), so that no note of today's form reads as one of the
new. The bits are 15 at the most (the attest asks `b == 0` after its loop) and at least one is set (the quorum), so
`lo <= hi` holds of every attest the table takes; the line is a guard. `p` stays in the note: the legacy readers read
it, and the tool shows it.

**As built: the shorter loop** (the one 4.6 named). `lo` and `hi` are the writer's two arguments,
`write(u, n, rid, mkt, t0, owner, lo, hi)`, and the loop asks each included price within them:

```
        require(lo >= 0);
        int b = int(byte[8](OpTxInputScriptSigSubstr(u, ATTEST_BITS_AT + 1, ATTEST_PRICES_AT)));
        byte[] ps = OpTxInputScriptSigSubstr(u, ATTEST_PRICES_AT + 2, ATTEST_SIGS_AT);
        for (i, 0, N, N) {
            if (b % 2 == 1) {
                int x = int(byte[8](ps.slice(8 * i, 8 * i + 8)));
                require(x >= lo);
                require(x <= hi);
            }
            b = b / 2;
        }
```

It is sound: the proof of 2.3 needs only that a member two notes share has its price in both bands, which "contains"
gives, and a band wider than the included prices moves its narrow ends inward and its wide ends outward, so it proves
less of every price, both ways: nobody gains by writing one (the liar's RIGHT and the griefer's WRONG only get harder).
`lo >= 0` keeps every band within what an attest can include, so the answers' `require(c >= 0)` can still go. The tool
writes the least and the most. 1,402 bytes in place of the paper's 1,824 (726 before), its stack 48 as the trial's.
The note's tag is 29.

### 4.2 `KpfPriceNote`

Unchanged: it holds the state's hash and its owner. A note of the new form is the same 122-byte script with another
hash.

### 4.3 `KpfPriceCite.cite`

Two arguments after `owner`, so that the head's first 159 bytes stay where every reader reads them:

```
    entry cite(byte[32] block, byte[32] rid, byte[32] mkt, byte[8] t0b, byte[8] priceb, byte[8] spreadb,
               byte[32] owner, byte[8] lob, byte[8] hib, byte[] rest, ...)
```

and the note's hash in the same order as `KpfPriceWrite`'s (with the new tag), `... + push8(spreadb) + push8(lob) +
push8(hib)`. The head is then: block 0-33, committee 33-66, market 66-99, `t0` 99-108, `p` 108-117, spread
117-126, owner 126-159, **`lo` 159-168, `hi` 168-177** (each a push of 8: the byte 0x08 and the number).

### 4.4 The five answers

`KpfBiAnswerPrice.sil` 233-261 (`KpfBiAnswerPriceBehind` 235-263, `KpfBiAnswerPriceHoldingFee` 234-262,
`KpfBiAnswerPriceHoldingFeeBehind` 242-270, `KpfBiAnswerPriceLegsBehind` 241-269; the same lines in each). Today:

```
        int c = int(byte[8](OpTxInputScriptSigSubstr(u, 109, 117)));
        require(c >= 0);
        ...
        if (c > pm) { c = pm; }
        ...
        int lo = c * (BPS - g) / BPS;
        int hi = (c * (BPS + g) + BPS - 1) / BPS;
        if (up != 0) { hi = c * (BPS + spread) / BPS; }
        if (up != 1) { lo = (c * (BPS - spread) + BPS - 1) / BPS; }
```

Becomes (the push byte at 108 is still checked; `p` is not read):

```
        // The band. x is the end an upper bound is built from and c the end
        // a lower one is. A right price is within the tolerance of every
        // price the note includes, a wrong one beyond it of every one.
        require(OpTxInputScriptSigSubstr(u, 159, 160) == byte[](0x08));
        require(OpTxInputScriptSigSubstr(u, 168, 169) == byte[](0x08));
        int x = int(byte[8](OpTxInputScriptSigSubstr(u, 160, 168)));
        int c = int(byte[8](OpTxInputScriptSigSubstr(u, 169, 177)));
        if (verdict == 0) {
            int t = x;
            x = c;
            c = t;
        }
        ...
        if (c > pm) { c = pm; }
        if (x > pm) { x = pm; }
        ...
        int lo = c * (BPS - g) / BPS;
        int hi = (x * (BPS + g) + BPS - 1) / BPS;
        if (up != 0) { hi = x * (BPS + spread) / BPS; }
        if (up != 1) { lo = (c * (BPS - spread) + BPS - 1) / BPS; }
```

`require(ok == verdict)` stays: for RIGHT the band is the narrow one and `ok` must be 1; for WRONG the wide one and
`ok` must be 0. A verdict other than 0 or 1 is refused by `ends` as today. `lo` and `hi` of the note are at least 0
(the attest holds each included price within the spread of `p`, `p` at least 0), so `require(c >= 0)` goes. The
header and the one comment that describe the rule change with it ("within the tolerance of every price the citation
includes ...").

### 4.5 What does not change

| Script | Why |
|---|---|
| `KpfEpochTable`, `KpfCommittee`, `KpfExit`, `KpfCharge` | the attest and its arguments are as they are; no new committee, no member moves its stake |
| `KpfStmtDisputePoint` | it reads no price; its lapse at `P_PRICE` (kinds 2 to 4, both bonds back) is what a neither-price comes to |
| `KpfPriceWriteExpiry`, its day's note | read by the 171 family's option paths alone, which no command reaches; the same change when options are rebuilt on the 249 form (decision 4) |
| `KpfFeePay` | reads the attest's table, not its prices |
| `KpfStmtAnswerPrice`, `KpfStmtAnswerWithdrawTwoLegs`, `legacy/backed/KpfResAnswerPrice` | the legacy readers (the 171 and thin families' objects alone reach them; a library of the live forms written since 8 December 2026 holds none of them): their sources unchanged; recompiled because they pin `KpfPriceCite`'s address (`CITE_SPK`); they read the head's first 127 bytes, which do not move, and judge at `p` as before |

### 4.6 Sizes and stacks (m)

Measured on the trial: the changes of 4.1, 4.3 and 4.4 compiled by `kpf-artifacts write` in a scratch copy, the
builders given the band (`Note` with `lo` and `hi`, `Cited`'s two arguments, `price_write` reading the attest's
bits), and the engine's own runs of the tests that write a note and answer a price
(`auditIR2_econ`'s `ir2_5`, `either_engine`'s `price_answered`, `several_legs_merged_netted_and_ended` and
`fee_net_rows_and_prices`, `bilateral_fee`'s `fee_rows_and_prices_engine`), each input's deepest stack read from the
engine's log, the chain block's commitment given to the citation as the tests give it. Every run passed as before.

| Script | Bytes today | With the band | Deepest stack today (of 244) | With the band |
|---|---|---|---|---|
| `KpfPriceWrite` | 726 | **1,824** (+1,098: the loop of fifteen, unrolled) | 40 | **48** |
| `KpfPriceCite` | 3,391 | **3,421** (+30) | 49 | **51** |
| `KpfBiAnswerPrice` | 1,703 | **1,764** (+61) | 113 | **114** |
| `KpfBiAnswerPriceHoldingFee` | 1,704 | **1,765** | 113 | **114** |
| `KpfBiAnswerPriceBehind` | 1,703 | **1,764** | 113 | **114** |
| `KpfBiAnswerPriceHoldingFeeBehind` | 1,740 | **1,801** | 114 | **115** |
| `KpfBiAnswerPriceLegsBehind` | 1,716 | **1,777** | 115 | **116** |
| `KpfEpochTable` (its attest, unchanged) | 3,249 | the same | 29 | 29 |
| `KpfStmtAnswerPrice`, `KpfStmtAnswerWithdrawTwoLegs`, `KpfResAnswerPrice` (recompiled) | 1,838, 3,933, 2,367 | the same | not run | |

The deepest stack of the project is 185 (`KpfBiApplyWithdrawBehind`); the budget 230, the engine's wall 244. The
answers stay at 116 at the most, the citation at 51, the note's writer at 48: the change adds one to three items. The
`KpfPriceWrite` loop could be made shorter (the writer gives `lo` and `hi` as arguments and the loop only asks each
included price within them, which is all the proof of section 2.3 needs); not tried, as the script is carried once a
note.

**The rule at the engine** (m: a test of the trial, `KpfBiAnswerPriceBehind`, A long and closing, B disputing, notes
written from attestations of any `p` and any members the epoch table takes, each answer built both ways and run):

| Note | Stated | Today (the scripts as built) | With the band |
|---|---|---|---|
| members at 10; the liar's, `p = 1,001,001,001` | +20.02 bp | **RIGHT taken**, WRONG refused | RIGHT refused, WRONG taken |
| members at 10; the honest, `p = T` | +20.02 bp | RIGHT refused, WRONG taken | RIGHT refused, WRONG taken |
| members at 10; the honest | +10.00 bp | RIGHT taken, WRONG refused | RIGHT taken, WRONG refused |
| members at 10; the honest | +10.00 bp and a sompi | RIGHT refused, WRONG taken | RIGHT refused, WRONG taken |
| members at 10; the griefer's, `p = 999,001,000` | +5.00 bp | RIGHT refused, **WRONG taken** | RIGHT taken, WRONG refused |
| apart (30 KAS at +7.77, 22 at 0, 15 at -7.77); the window {30, 22}, `p = 1,001,001,001` | +10.00 bp | RIGHT taken, WRONG refused | RIGHT taken, WRONG refused |
| the same window | +20.02 bp | **RIGHT taken**, WRONG refused | RIGHT refused, WRONG taken |
| apart; the widest {all}, `p = T` | +10.00 bp | RIGHT taken, WRONG refused | neither taken |
| apart; a griefer's {30, 15} at its lowest `p`, 999,777,223 | +10.00 bp | RIGHT refused, **WRONG taken** | neither taken |
| apart; the widest | +17.79 bp | RIGHT refused, WRONG taken | RIGHT refused, WRONG taken |

Today the liar's own note passes +20.02 bp, the griefer's own note turns an honest +5 bp wrong, and with the members
apart the stater at +10.00 bp is RIGHT by the widest note and WRONG by the griefer's: the race, at the engine. With the
band no note proves a price both ways: the honest stater at +10.00 bp with the members apart proves RIGHT by its
window, and the griefer's note proves nothing against it. Every run of the trial's five measured tests passed as
before (their members sign one price: `lo = hi = p`).

### 4.7 The cost on chain

| Transaction (m) | Today: bytes, fee | With the band | More |
|---|---|---|---|
| The note's (`KpfPriceWrite` beside the attest), three members | 5,875, 0.011750 KAS | 6,973, 0.013946 | +1,098, +0.002196 |
| An answer of a price, 183 bytes (`KpfBiAnswerPrice`) | 8,093, 0.016186 | 8,202, 0.016404 | +109, +0.000218 |
| An answer, 249 bytes (`KpfBiAnswerPriceBehind`) | 8,159, 0.016318 | 8,268, 0.016536 | +109, +0.000218 |
| An answer of a fee leg (`...HoldingFeeBehind`), of several legs (`...LegsBehind`) | 8,215, 8,286 | 8,324, 8,395 | +109 |

So an answered dispute costs about **0.0024 KAS** more (one note, one answer), against 0.05 to 0.12 KAS a dispute
today (`docs/RESEARCH-COMMITTEE-ONCHAIN.md` 4.2). Where the stater needs its own window's note beside the widest one,
that second note is 0.014 KAS and holds 1 KAS until `price reclaim`. The posts, the members' loops and the epoch
tables cost what they cost. Nothing is paid while nobody disputes. The library's genesis keeps its mass (each copy is a
P2SH output of 35 bytes whatever its script).

### 4.8 Pins that move

A new library: the shared manifest (`KpfPriceWrite`, `KpfPriceCite`, `KpfStmtAnswerPrice`,
`KpfStmtAnswerWithdrawTwoLegs`), the 183 manifest (`KpfBiAnswerPrice`, `KpfBiAnswerPriceHoldingFee`), the 249 manifest
(the three twins), the 171 family's manifest (`KpfResAnswerPrice`, recompiled), the library of the live forms' code
hashes and genesis, the registry; the size pins of `bilateral_fee.rs`, `bilateral_legs.rs`, `bilateral_step2.rs`
(`KpfBiAnswerPrice`) and `either_engine.rs` (the three twins). Its genesis's mass is the same (every copy is a P2SH output). The committee's manifest and every template of
the committee family: unchanged. `docs/spec/scripts/KpfPriceCite.md` (the head), `docs/spec/scripts/KpfBiAnswerPrice.md`
(the rule) and `docs/spec/forms.md` follow.

## 5. The tool

| Where | Change |
|---|---|
| `crates/kpf-protocol/src/post.rs` | The post is unchanged: a member posts the price it signed, nothing more. A reader of the prices an attest carries (bits, prices, signatures of a note's transaction), so that two prices of one member are found in notes as in posts (`post::twice` over both) |
| `crates/kpf-protocol/src/committee.rs` | `Attestation::band()`: the least and most of the included prices. `Attestation::collect` (every post within the spread of the price most weight is near) stays: it gives the widest band, what WRONG asks. `Attestation::window(table, signed, a, up)`: among the quorum sets whose prices lie within the spread of one `p` (the contiguous windows of the posts sorted by price), the one whose band makes `a` RIGHT, if any (for a stater favoured by a higher price, the window of the highest least price) |
| `crates/kpf-protocol/src/thin.rs`, `thin_build.rs` | `Note` gains `lo` and `hi`, its hash the new tag and both; `Cited::args` the two pushes after the owner; `price_write` reads the band from the attestation. `price_right_stated` becomes `price_verdict(l, a, lo, hi, g, s, up) -> Option<bool>`: RIGHT at the narrow ends, WRONG at the wide ends, `None` between |
| `bilateral.rs`, `either.rs`, `bilateral_build.rs`, `either_build.rs` | The models that call a point wrong (`wrong_point_spread`, `rows_wrong_point_fee`, `wrong_point` of the 249 form) take a band a leg; the answer builders take the verdict from `price_verdict` and refuse to build an answer the note proves neither way ("this note proves neither verdict: write the note of a quorum window, or let the point lapse") |
| `crates/kpf-cli/src/posts.rs` | `price posts` prints, besides the price, the widest band and, given `--price A` and the favour (up, down or neither), the quorum window that proves `A` right if any; `price write --from-chain` writes the widest band by default, and with `--right-for A` and the favour the window's note. The posts read are as today (the reader's log, the committee followed) |
| `crates/kpf-cli/src/bwatch.rs`, posts pass and writer | `posts_pass` unchanged in what it reads. `committee_price` and `Held` hold `lo` and `hi`; the loop judges a price at the committee's band (`price_verdict`). `cited_for` is told the verdict it needs: for WRONG it writes (or finds in its folder) the widest note; for RIGHT a note whose band proves it, written from the window where a note of the folder does not prove it (two notes of one time are expected now). Where no window proves the price either way the loop says so and lets the point lapse at `P_PRICE`. The forfeit pass reads notes' attests too |
| `ncmds.rs`, the answer commands of both forms | a note's file carries `least` and `most`; `statement answer --price-note` judges by the band and refuses a note that proves neither verdict |
| `member run` | Unchanged |

The honest loops' own statements keep their shade of 12 bp against their stater (`bwatch.rs` `shade`): under the band
it is what keeps them clear of the neither-zone (section 2.3).

**Corrected in the build: which note proves WRONG.** The table says the widest band (`Attestation::collect`, every post
within the spread of the price most weight is near) is "what WRONG asks". It is not: WRONG by a note asks the price
beyond the spread of that note's *most* (for a stater favoured by a higher price; of its least the other way), so the
widest band proves WRONG only where every note does, and a quorum window of lower prices proves it where the widest
does not (the griefer's line of 2.6 is exactly that window's). A loop that wrote the widest note for WRONG would let a
lie it could prove WRONG lapse instead, its stater's bond back. As built, both verdicts are proved alike: the loop
cites a note of its folder whose band proves the verdict it sends, else writes the note of the quorum window that
proves it (`Attestation::windows`: every window of the posts sorted by price whose weight is a quorum and which one `p`
holds within the spread; `thin::window_proving`, `thin::windows_verdict`), a second note of the time where the folder
holds one. `price write --from-chain` takes `--right-for KAS` or `--wrong-for KAS` with `--favour up|down|neither`, and
`price posts --price KAS --favour ...` says which verdict a note of the posts proves and the window it is written from.
By the proof of 2.3 no two windows prove opposite verdicts, so the loop has one verdict to send or none.

## 6. Several markets

A statement of several legs on several markets (being designed beside this page) states one price a market. What
this design gives it, and what it needs from it:

1. **One note a market.** A note is of one committee, one market and one time; its band is of the members' posts of
   that market. The guarantee of section 2.3 is per committee, market and time: two notes of one market's time share a
   member; notes of two markets share nothing and need nothing.
2. **A dispute a market, answered against that market's note.** A price point names one market's price; its answer
   holds the citation to the market and the committee of the leg (or legs) it prices (`KpfBiAnswerPrice.sil` 226
   today) and judges by that citation's band. One answer transaction cites one note. Where one answer would judge
   several markets' prices at once, each needs its own citation at its own place of `who` and its own band: the
   citation's input is 4,499 bytes in the trial today and 4,547 with the band (m; more where a node's proof of the
   block has more steps), a market more, and the answer's stack grows by the locals of each (measure before choosing
   it; one market an answer is the cheaper form).
3. **The favour of a market's price.** Today a row's price is judged in the stater's favour by the direction of its one
   leg. A price that serves several legs of one market is in the stater's favour one way only where every such leg
   agrees (all long for the stater, or all short). Where they do not (a long and a short of one market not netted),
   the answer must hold it within the spread on both sides, as for a stater that is neither side's key: RIGHT within
   `[hi - s, lo + s]`, WRONG outside `[lo - s, hi + s]`. So the answer needs, a market: the committee and market
   ids, the market's price limit, and the favour (up, down or both) over its legs.
4. **The tool.** The posts pass already groups what it reads by committee, market and time (`wanted` in `posts_pass`):
   one band a market, one note a market, the verdict asked a market.
5. **The bond.** A lie in one market's price is answered in that market alone; the statement falls with that one
   answer (a wrong point ends it). Nothing here asks the several-market design to bond a market apart.

## 7. Tests that must show the fix

Each is a liar's or a griefer's path that works today and must fail after: the engine (`kpf-protocol`) unless said.
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR1311_price_band`.

| Test | The path | Today | After |
|---|---|---|---|
| `ir1311_1_a_liar_writes_its_own_note_at_the_edge` | three members post 10 KAS; B (long) closes at 10.02002002; A disputes; B writes a note at `p = 1,001,001,001` and answers RIGHT | RIGHT taken, A's bond lost | the note's band is `[10, 10]`: RIGHT refused; WRONG with the same note taken |
| `ir1311_2_a_liar_at_the_most_spread` | the same at a committee of spread 12 and `g` 50: B at +24.03 bp | RIGHT | refused; at +12.00 bp RIGHT, a sompi more refused |
| `ir1311_3_a_griefer_writes_its_own_note_at_the_other_edge` | B's honest close at 10.005 (within the spread); a stranger disputes and writes a note at `p = 999,001,000`, answers WRONG | WRONG taken, B's bond lost | refused; B's RIGHT with any note of the posts taken |
| `ir1311_4_a_strangers_close_held_on_both_sides` | a stater that is neither side's key closes at the posts + 5 bp and - 5 bp; a griefer's note at each edge | WRONG at both | RIGHT at both, WRONG refused |
| `ir1311_5_two_notes_of_one_time_never_disagree` | the members apart (three at 9.9922, 10.0000, 10.0078 KAS, every assignment to the weights); every note the table takes (every quorum, `p` at both edges); every stated price from `T(1 - g) - 2` to `T(1 + 2s) + 2` sompi in steps across each bound, both favours and neither | some price RIGHT under one note and WRONG under another | none; the model's `price_verdict` the script's, price by price |
| `ir1311_6_a_quorum_window_passes_no_more_than_the_spread_above_its_least` | fifteen members evenly over 15.54 bp; the liar includes the eleven highest | RIGHT up to +16.68 bp | RIGHT up to +6.67 bp, a sompi more refused |
| `ir1311_7_a_price_between_the_ends_lapses` | a price in the neither-zone (three members apart); neither answer is taken by any note; the lapse at `P_PRICE` | answered by whoever lands first | both answers refused; the lapse refused at `P_PRICE - 1`, taken at it, both bonds back, the stater's time written |
| `ir1311_8_a_band_not_the_attests_is_refused` | `KpfPriceWrite` with a note whose state names `lo` or `hi` a sompi off the attest's; a citation naming a band not the note's | (no band) | both refused |
| `ir1311_9_a_conflict_needs_shared_members_to_sign_twice` | member 0 (30 KAS) signs a second price 20 bp above its first; the liar's note includes it and member 1's honest price | the liar's RIGHT taken | the note's band holds member 1's price: RIGHT refused. Then members 0 and 1 (52 of 67 KAS) both sign twice: the liar's note and the honest one disagree (a quorum that signs twice attests what it signs), and both members are forfeited by anyone from the two notes' attests |
| `ir1311_10_each_market_against_its_own_note` | a position of two markets (`KpfBiAnswerPriceLegsBehind`); each row's price answered with its market's note | | the other market's note refused; each band judged alone |
| `ir1311_11_sizes_and_stacks` | the seven scripts' sizes and the deepest stack each asks over this file's paths, pinned | | the pins of section 4.6 |

And at the command line (`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR1311_band_cli`), on the test
node of `posts_cli.rs`: `ir1311_c1_the_loop_answers_wrong_with_the_widest_note` (A's loop, a lie at +20 bp and the
liar's own note in the folder of the chain: A writes the widest note and its WRONG lands; B's RIGHT is refused by the
node), `ir1311_c2_the_loop_answers_right_with_a_window` (the members apart; B's honest close above the widest band's
narrow end: B's loop writes the window's note, the second note of the time, and answers RIGHT), and
`ir1311_c3_price_write_from_chain_writes_the_band` (`price posts` and `price write --from-chain` print and write `least`
and `most`; `--right-for` writes the window).

The tests that change for the new numbers, not their meaning: the size pins above; `auditIR2_econ` `ir2_5` and every
test whose note is built by hand (`thin_notes.rs`, `thin_expiry.rs`: `Note` gains two fields); `post_engine.rs` (a
note from posts). Before a commit, every test binary of `kpf-protocol` and `kpf-cli` is run alone, each as
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p <crate> --test <name>`.

## 8. Decisions for the founder

Taken on 9 December 2026, each as recommended: 1, option B; 2, a price neither RIGHT nor WRONG by a note lapses through
`KpfStmtDisputePoint`'s `P_PRICE` lapse; 3, two notes of one time are acceptable; 4, the expiry's price
(`KpfPriceWriteExpiry`) is fixed when options are rebuilt, and 4.5's note stands; 5, shipped with the next library
change (this build is it; the build LEGS beside it moves the library too, and whichever merges second takes every pin
again from a fresh compile of the merged tree); 6, the median is dropped (2.2 and 2.6 keep only why).

1. **Should the answer judge a stated price against every price the members signed in the note, instead of against
   one price the note's writer picks?** Recommended: **yes** (option B). Today whoever writes the note may move the
   price by the spread, so a cheat passes twice the spread (0.20 KAS on a 100 KAS position, 2 KAS on 1,000) and a
   griefer can turn an honest close wrong. With the change a cheat passes no more than an honest trader may, the
   committee and its stake stay as they are, and it costs about 0.0024 KAS more an answered dispute.
2. **When the members' prices disagree a little, a stated price can fall between "right" and "wrong". Should such a
   statement simply be undone (both deposits back, the stater waits for its next turn), rather than go to whoever
   answers first?** Recommended: **yes**. It happens only when members differ, and then to a few basis points of
   prices; the tool states its own prices far enough inside to miss it.
3. **Two notes of the same time will now be normal (one written for "wrong", one for "right"). Is that acceptable?**
   Recommended: **yes**. Any two of them agree on every price, and two that disagreed would cost every shared member its
   whole stake.
4. **The day's price of an option expiry has the same weakness, but options are not built on the live forms. Fix it
   now or when options are rebuilt?** Recommended: **when options are rebuilt**, with the same band; nothing live
   reads it today.
5. **Ship it alone, or with the next library change (for example the statements of several markets)?** Recommended:
   **together with the next library change**: both touch the price answers, and a library is made once.
6. **Keep the second-best option (a median price) on the shelf?** Recommended: **no**. It still lets two notes race
   when members disagree, and it costs as many bytes as the band or more (in the committee's own script, a new
   committee and every member's stake moved; in the note's writer, twice the band's bytes).

## As built, build BAND (9 December 2026)

Branch `par/band` from the review head `79b5434` (builds BIRTH, L and STEP merged). Option B, with the founder's
decisions of section 8 taken as recommended. Marks as above: (m) measured by this build's tests at the engine.

### What was built

- **Scripts.** `KpfPriceWrite.write(u, n, rid, mkt, t0, owner, lo, hi)`: the note's state is
  `blake2b(push8(29) + push(rid) + push(mkt) + push8(t0) + push8(p) + push8(spread) + push8(lo) + push8(hi))`, and the
  shorter loop holds every included price within `[lo, hi]`, `lo >= 0` (4.1, "As built"). `KpfPriceCite.cite` takes
  `lob` and `hib` after the owner and hashes the note with them: the head is 177 bytes, the band at 159 and 168 (4.3).
  The five answers (`KpfBiAnswerPrice`, `KpfBiAnswerPriceHoldingFee`, `KpfBiAnswerPriceBehind`,
  `KpfBiAnswerPriceHoldingFeeBehind`, `KpfBiAnswerPriceLegsBehind`) read the band and swap its ends where the verdict
  asked is WRONG, exactly as 4.4; `p` is not read (its push byte still is), `require(c >= 0)` is gone, both ends are held
  to the market's limit before they are multiplied. `KpfPriceNote`'s script is unchanged (122 bytes; its header says the
  band). Recompiled unchanged, for the citation's new address: `KpfStmtAnswerPrice`, `KpfStmtAnswerWithdrawTwoLegs` and
  `legacy/backed/KpfResAnswerPrice`. Not touched: the committee's four (its manifest is the same), `KpfStmtDisputePoint`,
  `KpfPriceWriteExpiry` (decision 4: 4.5's note stands), `KpfFeePay`.
- **The model and the builders** (`kpf-protocol`). `thin::Note` gains `lo` and `hi` (tag `PRICE_NOTE_TAG`, 29;
  `served()` the head after the block, 144 bytes). `thin::price_verdict(l, a, lo, hi, g, s, up)`: `Some(true)` RIGHT
  at the narrow ends, `Some(false)` WRONG at the wide ends, `None` between; `Note::verdict`; `thin::NEITHER`, what a
  builder says of a note that proves neither. `committee::Attestation::band` (the least and the most included price) and
  `Attestation::windows` (every quorum window of the signed prices, sorted by price, its `p` the middle of what holds it
  within the spread); `thin::window_proving` and `thin::windows_verdict`. The models that call a point wrong take a band
  a leg (`Bilateral::wrong_point_band`, `Either::wrong_point_band`, `thin::Position::rows_wrong_point_band`), the old
  ones being the band of one price. `post::attest_records`: the signed prices an attest's signature script carries, so
  two notes' attests are proof against a member as posts are (`post::twice`). `thin_build::price_write` writes the
  attestation's band, `price_write_band` a band given; `Cited` shows the band; `bilateral_answer_price` and
  `answer_price_behind` take their verdict from the note's band and build no answer by a note that proves neither
  (`force` still forces one, for the tests); the 249 form's builder now answers WRONG a row whose chain is not the row
  before's, as the 183 form's did.
- **The tool** (`kpf-cli`). A note's file carries `least` and `most`; a file without them is refused as written before
  the band. `price write` and `price write --from-chain` print the band; `--from-chain` takes `--right-for KAS` or
  `--wrong-for KAS` with `--favour up|down|neither` and writes the quorum window whose band proves that verdict, or says
  which verdict the posts prove instead. `price posts --price KAS --favour ...` prints the band and the verdict a note of
  the posts proves, with its window. `statement dispute --price-note` (183 form) judges by the note's band;
  `statement answer --price-note` (both forms) answers by the band and refuses a note that proves neither. The loop
  (`executor run`, both forms) holds the bands of its folder's notes of a time and the quorum windows of the members'
  posts or signed prices (`Held::verdict`): it disputes a price nothing it holds proves right; it answers a disputed
  price by the one verdict a note or a window proves, citing a note of its folder that proves it or writing the
  window's note (a second note of the time where the folder holds one); a price proved neither way it says and lets
  lapse at `P_PRICE`; it reads the posts of a disputed price wherever no note of its folder proves it either way. A
  close by a key of neither side (a called reserve's position) is stated at the middle of the note's band.

### Sizes and stacks (m)

| Script | Bytes before | After | Deepest stack before (of 244) | After |
|---|---|---|---|---|
| `KpfPriceWrite` | 726 | **1,402** (+676; the paper's loop 1,824) | 40 | **48** |
| `KpfPriceCite` | 3,391 | **3,422** (+31) | 49 | **51** |
| `KpfBiAnswerPrice` | 1,703 | **1,764** (+61) | 113 | **114** |
| `KpfBiAnswerPriceHoldingFee` | 1,704 | **1,765** | 113 | **114** |
| `KpfBiAnswerPriceBehind` | 1,703 | **1,764** | 113 | **114** |
| `KpfBiAnswerPriceHoldingFeeBehind` | 1,740 | **1,801** | 114 | **115** |
| `KpfBiAnswerPriceLegsBehind` | 1,716 | **1,777** | 115 | **116** |
| `KpfStmtAnswerPrice`, `KpfStmtAnswerWithdrawTwoLegs`, `KpfResAnswerPrice` (recompiled) | 1,838, 3,933, 2,367 | the same | | |

The deepest stack of the project stays `KpfBiApplyWithdrawBehind`'s; the budget 230 of the engine's 244. The writer's
and the citation's stacks are `auditIR1311_price_band`'s `ir1311_11` (pinned there), the answers' each over the runs of
its own tests.

### Transactions (m, at the relay floor of 100 sompi a gram)

| Transaction | Before: bytes, fee | After | More |
|---|---|---|---|
| A note's, three members (`KpfPriceWrite` beside the attest) | 5,875, 0.011750 KAS | **6,561, 0.013122** | +686, +0.001372 |
| An answer of a price, 183 bytes (`KpfBiAnswerPrice`) | 8,093, 0.016186 | **8,204, 0.016408** | +111, +0.000222 |
| An answer of a price, 249 bytes (`KpfBiAnswerPriceBehind`) | 8,159, 0.016318 | **8,269, 0.016538** | +110, +0.000220 |

An answered dispute costs about 0.0016 KAS more (one note, one answer: the paper's 0.0024 with its longer loop). A second
note of a time, where the loop needs one, is 0.013 KAS and holds 1 KAS until `price reclaim`. The genesis of a library
keeps its size and storage mass (5,834 bytes and 232,706 grams at 11 KAS before the merge with LEGS, 5,921 and 236,342
after; 11,402 and 465,419 of the library written before).

### Pins, old to new

Every pin was taken again from a fresh compile (`kpf-artifacts write`; `kpf-artifacts check`: "pinned artifacts match a
fresh compile").

- The default manifest `6ce4a658` to `f1a155c3` (`KpfPriceWrite`, `KpfPriceCite`, `KpfPriceNote`'s header, the two
  readers recompiled); the 183 manifest `a8894726` to `0129d235`; the 249 manifest `c69ceab8` to `0cb74d4e`; the 171
  family's `c13cce4d` to `67ecd96a` (`KpfResAnswerPrice` recompiled). The committee's: unchanged.
- The live library (55): its first 28 `d9d52880` to `ff109272`, all 55 `d21e13c4` to `d218325a`, its genesis
  `a88a6d39` to `ebe1df7a`, its registry `b2160719` to `190371f9`; size and storage mass, at 11 KAS and at the least
  copy of 6 KAS, as before. The library written before (119): its first 93 `aa78c644` to `78651a13`, all 119 `58aaec0a`
  to `1d13fa38`, its genesis `e944f664` to `28523328`, its registry `7a7eef8b` to `e88000c7`; size and storage mass as
  before. All in `either_engine.rs`.
- Sizes: `bilateral_fee.rs` (`KpfBiAnswerPrice` 1,764 and `KpfBiAnswerPriceHoldingFee` 1,765), `bilateral_legs.rs` and
  `bilateral_step2.rs` (`KpfBiAnswerPrice`), `either_engine.rs` (the three twins); `auditIR1311_price_band.rs` pins the
  seven, the writer's and the citation's stacks and the transactions above.

The pins above are of BAND alone, on `79b5434`. **The merge.** BAND was merged with `push/clean` at `9575642`
(build LEGS: `KpfBiStateLegsBehind` stating a withdrawal of several legs, the new `KpfBiApplyWithdrawLegsBehind`, 56
library names and 66 genesis outputs; and main's live run 37, which touched the tool's `bsync`, `bwatch`, `ccmds`,
`either_cmds`, `posts` and `--feed-log`). LEGS touched no price script, so no script of either build changed in the
merge; the code merged without a conflict, and the conflicts were the two test lists (both kept), the 249 form's
`SHA256SUMS` and `either_engine.rs`'s pins (both builds' notes kept, every value taken again). Every pin was taken
again from a fresh compile of the merged tree (`kpf-artifacts write`, then `kpf-artifacts check`: "pinned artifacts
match a fresh compile"): the default, 183 and 171 manifests as BAND's (`f1a155c3`, `0129d235`, `67ecd96a`: LEGS
moved none of them); the 249 manifest `0050c969` (LEGS `e7759c1b`, BAND `0cb74d4e`); the live library's first 28
`ff109272` (LEGS `d9d52880`), all 56 `64adc083` (LEGS `dc8063d7`), its genesis `2a1b7c8e` (LEGS `a83c2fd5`; 5,921
bytes and 236,342 grams at 11 KAS, 433,291 at the least copy of 6 KAS, as LEGS's) and its registry `0451f8f7` (LEGS
`cf965f98`); the library written before, first 93 `78651a13` (LEGS `aa78c644`), all 119 `c5408b98` (LEGS `c55ca735`),
its genesis `3fe99125` (LEGS `867617df`) and its registry `d63f66ea` (LEGS `818240e9`), size and storage mass as
before; the three twins' sizes in `either_engine.rs` beside LEGS's.

### Departures from the paper, and what was chosen

1. **The shorter loop** (4.1, "As built"): the band is the writer's argument and the script holds that it contains every
   included price. Sound by 2.3's proof (a shared member's price is in both bands), and a wider band only proves less, both
   ways. 422 bytes less than the paper's loop, the same stack. The paper's test 8 ("a sompi off refused") is therefore
   a band a sompi *inside* the included prices refused, a wider band taken and shown to prove less.
2. **A hole in section 5, fixed: which note proves WRONG.** The paper had the loop write the widest band for WRONG. WRONG
   is proved by a note whose most (least, the other way) is low enough, so the widest note proves it only where every
   note does, and a lie the posts can prove WRONG would lapse instead, its stater's bond back. The loop now proves both
   verdicts the same way: a folder note whose band proves the verdict, else the quorum window's note that does
   (`Attestation::windows`, `thin::window_proving`); and `price write --from-chain` has `--wrong-for` beside
   `--right-for`. Precedent: the loop's posts pass and price writer of form P (`docs/RESEARCH-COMMITTEE-ONCHAIN.md` 7.2),
   which write the note the answer needs from the posts the round read; section 5's correction says it on paper.
3. **A test of the paper's 4.6 table** (`ir1311_0_the_rule_at_the_engine`): every row, on both forms
   (`KpfBiAnswerPrice` and `KpfBiAnswerPriceBehind`), today's verdict by the model at the note's `p` and the band's at the
   engine, both verdicts each, and the builder's own verdict (none built where the note proves neither).
4. **Test 10 on the 183 form.** No builder writes a position of the 249 form on two markets; the 183 form's mark lets
   a merge cross markets, so `ir1311_10` runs `KpfBiAnswerPrice` on a marked position of two legs on two markets
   (written by hand as a marked merge writes it). The market check is the same line in `KpfBiAnswerPriceLegsBehind`,
   whose band is run by `either_engine`'s `several_legs_merged_netted_and_ended` (one market).
5. **Test 4's stranger** is a close of A's side stated by a key of neither side, its dispute object written by hand (on
   the 183 form a key of neither side states only through a side's exit note).
6. **The command line tests.** `ir1311_c1_the_loop_answers_wrong_with_a_note_whose_band_proves_it`: the liar's own tool
   is refused a note that proves its price RIGHT (`--right-for`: the posts prove it WRONG), and A's loop writes the note
   of the members' one price and answers WRONG. `ir1311_c2_the_loop_answers_right_with_a_window` and
   `ir1311_c3_price_write_from_chain_writes_the_band` as the paper, with `--wrong-for` refused where the posts prove the
   price RIGHT.
7. **The forfeit from notes' attests** is built in the model (`post::attest_records`; `ir1311_9` forfeits both members
   from the two notes' transactions), but the loop's forfeit pass still reads posts only: it does not look for other
   writers' notes on chain. A conflict of two notes needs every shared member, at least 34 % of the weight, to sign two
   prices of one time; their signatures are a forfeit wherever anyone holds both. Left for the founder (below); built
   since, "As built, small".
8. **A test that leaned on the writer's freedom: IR12-3** (`auditIR14_exit`, `ir14_3`). It held that a stranger's stop at
   its line (9.576, half the tolerance below a stop of 9.60) stood where the members signed 9.59517116, through the
   lowest note a writer could choose. With the band that note proves it WRONG, as every note does: the line stands only
   where every included price is within the spread above it, the members at 9.58558558 or below (q - s past the
   level), and a sompi more is WRONG. The test now says so; what a stop that stands proves is stronger, and the loop
   states the line only once its reading is within the stater's spread less 5 bp of it, inside that bound
   (`docs/DESIGN-EXIT-ONE.md`, the paragraph on what a stop close proves, notes it).

### Tests

Every binary was run alone, each as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p <crate> --test <name>` (`--test-threads=2`), on
the merged tree; those of `kpf-cli` and `kpf-artifacts` one at a time under a lock of the shared binaries, since the
worktrees share one target folder and its `kpf` binary.

- **New**: `auditIR1311_price_band` (12 tests: `ir1311_0` to `ir1311_11`) and, at the command line,
  `auditIR1311_band_cli` (3).
- **Changed for the band, not their meaning**: `thin_notes`, `thin_expiry` (the note's two fields, the head of 177
  bytes, a citation of another band refused), the size pins (`bilateral_fee`, `bilateral_legs`, `bilateral_step2`,
  `either_engine`), `either_engine`'s manifests and libraries, `auditIR3_watch_cli` (a note's file by hand gains
  `least` and `most`) and `par_tool_cli` (the loop's words of the band). **Changed in meaning**: `auditIR14_exit`'s
  `ir14_3` (departure 8).
- **The default run**: `kpf-protocol` 94 binaries, 864 passed, none failed; `kpf-cli` 47 binaries, 195 passed, none
  failed.
- **With the feature `legacy`** (the three readers of a citation recompiled): `kpf-protocol` 40 binaries, 460 passed;
  `kpf-cli` 13 binaries, 29 passed. The first run of the merged tree failed `auditT3_legtime`: its list of the scripts that
  open a reserve's rows had not taken in LEGS's `KpfBiApplyWithdrawLegsBehind` (as it had missed `KpfResSettleBilateral`
  once); the list is corrected and the binary passes alone (17 tests). The libraries' own tests: `kpf-protocol` 10,
  `kpf-cli` 78.
- `kpf-artifacts check`: "pinned artifacts match a fresh compile".

### Decisions for the founder

1. **Should the loop look for other writers' notes on chain and forfeit a member whose two signatures of one time it
   finds in two attests?** The reader is built (`post::attest_records`) and the forfeit is `member forfeit`'s.
   Recommended: **yes, later**, with the loop's next pass over the chain: a conflict needs a third of the weight to
   sign twice, and the posts pass already forfeits what the members post. **Taken: yes** (the founder, 9 December 2026;
   built in "As built, small" below).

## As built, small (9 December 2026)

Two changes of the tool after build BAND (branch `par/small`); no script, model, builder or pin moved. Each test binary
is run alone, as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test <name>`, under the lock of the shared binaries.

1. **A follower's snapshot sees a file written again** (`follow::Shot`, `files::write_json`). Two tests of `listen_cli`
   (`a_reorganization_undoes_the_lie_and_the_loops_dispute_and_reads_them_again`, `a_reorganization_that_drops_the_lie_leaves_the_position_and_the_disputes_coin_standing`)
   failed now and then. A snapshot kept each file's modified time and length, and what a transaction did was the
   difference after. The object file the loop's own send writes for a dispute is stamped with the landing the node lists
   (`read_chain`) and then written again from the chain, when the dispute is read as the spender of the statement, with
   the very bytes it held: its time was the only difference, and a clock moves in steps (about 16 ms on Windows). Within
   a step the rewrite was not seen, the transaction's act did not name the file, and a reorganization left it in the
   folder instead of in `undone/`. A digest of the bytes would not have seen it either. The snapshot now also asks the
   process's own writes (`files::write_mark`, `files::written_since`: the files `write_json` wrote in the folder since
   the mark), beside the time and length, which still show what another tool wrote; the cost is one canonical path a
   write and none a file of the snapshot. Test: `follow::tests::a_file_written_again_within_a_clock_step_with_the_same_bytes_is_written_by_the_transaction`
   (the file's time put back by hand; it fails on the snapshot of before).
2. **The forfeit pass reads notes too** (decision 1 above, taken: yes; item 7 of the departures, built). `forfeit_pass`
   took the signed prices of the committee's posts alone. It now takes, beside them, those the attests of notes carry
   (`post::attest_records`): the notes written against the epoch tables that cover the disputed time, the loop's own and
   every other writer's, wherever they stand. A note's transaction spends one copy of the epoch table by its attest and
   writes it again, so the notes against a table are the spends along its copies: the loop lists the table's copies at
   its address and the transactions waiting there, and from each walks back along the copies each note spent, each
   by its landing (`posts::note_records`; in the chain of a log, `posts-chain.json`, before the covenant index:
   docs/DESIGN-OPTIONS.md, decision 134). Each signed price is held to verify for the committee
   and to be of the market and time disputed, and is kept once; `post::twice` pairs two different prices of one key, so
   a post and a note, two notes or two posts are proof alike, and two identical signatures never are. The forfeit is the
   same `member forfeit` (or the exit's): anyone, a tenth to the sender, the rest burned; its proof files are written,
   and it is sent once (the mark in the folder). Where a note of the folder already proves the price, the posts are
   still not read (as before), but the notes are, since a conflict of two notes is the case where one is the loop's own;
   that needs an `--epoch-table` of the committee. What the node is asked, stated and bounded: for each table covering
   the time, one listing at its address and one list of its waiting transactions, and the blocks of each transaction not
   read before (the process keeps what it read), at most `WALK_MAX` (48) transactions in all; nothing where no price is
   disputed. Not read: a note older than the loop's log (`KEEP_DAA`, as a post), and anything of a loop run with
   `--signed-prices DIR`, which reads no posts. No script moved: `KpfCommittee.forfeit` takes two signed prices of one
   key, whoever shows them. Tests, in `posts_cli` (13, three new):
   `a_post_and_another_writers_note_with_two_prices_of_one_member_are_forfeited`,
   `two_notes_with_two_prices_of_one_member_are_forfeited` (the second note written against the table output of the
   first, no post at all) and `the_loops_own_note_and_another_writers_are_read_where_the_folder_proves_the_price`.
