# Design: what happens when a Schnorr signature can be forged (23 December 2026)

Status: a design on paper, by one protocol designer, from `main` at `ed365965` (the library of 91 names, decisions up to
265 of `docs/DESIGN-STAKE-CAP.md`). Nothing here is built, compiled or run but decision 309 as 330 to 340 amend it (3.7:
the record's holes, in the struck committee family). `docs/PRINCIPLES.md` holds over this page.
Decisions are numbered from 300, to stay clear of work that runs beside this page (the last number used in `docs/` is
265).

Marks on numbers: **(m)** measured, with its source; **(c)** computed here from measured parts; **(e)** estimated, no
script written. "Forger" means whoever can make a valid Schnorr signature of a public key without its secret, by
whatever means. "ECC" means Schnorr and ECDSA over secp256k1.

Reviewed on 23 December 2026 by one reviewer, on paper and in the sources, given this page and the paths and not the
author's conclusions (P1 to P15, the last section). The body carries the amendments, marked with their finding's id.

## 0. The answer first

1. **Nothing in the live design survives a forger.** 48 scripts check a Schnorr signature: 40 of the library, 7 of the
   committee's three families, and the judge. 51 scripts of the library and the same 7 pay to a bare public key (P2PK),
   in 115 places. Every key is public from its first order, stake or roll: an object's script shows only a hash at rest,
   but the transaction that made it showed the key.
2. **What breaks first.** Where forging is cheap: every owner's coins at once, with no dispute and no wait
   (`KpfBiCloseBoth` pays a position's whole pot as two signatures say). Where each key costs much work: **a large
   reserve's owner is paid out first** (one key, no capital, minutes), and **a committee's quorum reaches the most** (3
   keys on testnet, 5 of 7, 11 of 15), with capital and after the hold **[P15]**.
3. **Forged committee signatures defeat the hold and the record in both directions**: a lie stays (the forger moves the
   honest judge stake to its own side), and an honest statement is
   voided (the forger charges an honest member with a price it never signed, and an honest judge must refute it).
4. **Found on the way, and true with no forging of every committee written before decision 330: a lying member can leave
   no record, in four ways, and a stranger can buy one for the least stake** (2.3) **[P1, P2]**. The plainest: it
   forfeits itself, or two charges stand on it at once. Then no `KpfStruck` is written and the frozen lie is paid after
   30 days. Run at the engine: all hold, and three more (3.7). Decisions 309 and 330 to 340 close them, built in a new
   committee family; the one the review left at 90 KAS an hour is closed too.
5. **The design, one rule for owners: the library checks no signature.** An owner is the hash of a script. It approves a
   transaction by spending a coin at that script's address in it, and it is paid at that address (KCC-2's `p2sh/v1`).
   What the script asks is the owner's choice: a Schnorr key behind a hash today, a hash-based key from the fork, a KAA
   account, SPHINCS+. **This needs no fork.** With the committee's price written as a note of fixed bytes (decision
   320), the library does not change at the fork either **[P3]**.
6. **For members: one WOTS+C key a grid time under a Merkle root in the member's table entry.** The price signature
   stays a signature over data, checked by the table's `attest` with the drafted `OpWotsC`. This needs the fork. A
   disputed price then costs one transaction of about 13 kB at three signers and 33 kB at eleven (e), against 6.7 kB
   (m), and 0.03 to 0.07 KAS of fees. It is far above the founder's measure, and it is paid only where a statement is
   disputed.
7. **Equivocation does not replace the charge.** Two messages under one one-time key are a proof that needs no judge,
   and they simplify `forfeit`. But a lie takes one signature a liar, so the charge and the judge stay.
8. **At a freeze of every ECC signature, no open position can end, as built**, unless a statement already stands on it.
   Every new statement, close, withdrawal and price asks a signature. After this design a side ends its position by its
   own script; and from a date in the market's terms **anyone** ends it with no signature: at the committee's price
   while it speaks, at the entries a day later once it does not.
9. **Order**: first the record's holes (309), then the library's form with the next library; after `OpWotsC` is in a
   release, the committee's hash keys. **For the founder: whether markets have an end date** (section 5) **[P11]**.

## 1. Inventory

### 1.1 Sources read, with dates

| Source | State when read (23 December 2026) |
|---|---|
| `contracts/*.sil`, `contracts/committee/*.sil`, `contracts/legacy/KpfStake.sil`, the manifests | `ed365965` |
| The [pqhf README](https://github.com/RossKU/pqhf) (background, read in a local copy) | `bad4361`, 22 December 2026 |
| rusty-kaspa pull request [1199](https://github.com/kaspanet/rusty-kaspa/pull/1199), `OpSphincs` (0xdb) and `OpSigHash` (0xdc) | **merged into the branch `pq`** 17 December 2026; the README still has it as open |
| rusty-kaspa pull request [1201](https://github.com/kaspanet/rusty-kaspa/pull/1201), `OpWotsC` (0xdd) | open, head `9fed92b`, 17 December 2026 |
| rusty-kaspa pull request [1202](https://github.com/kaspanet/rusty-kaspa/pull/1202), prices by SLH-DSA parameter set | open, head `0e94972`, 18 December 2026 |
| rusty-kaspa pull requests [1195](https://github.com/kaspanet/rusty-kaspa/pull/1195) (to `master`) and [1205](https://github.com/kaspanet/rusty-kaspa/pull/1205) (to `pq`), field opcodes, `OpBlake2s`, `OpHashChain` | open; 1205 opened 23 December 2026. Both number their opcodes from 0xdb, over those of 1199 and 1201 |
| rusty-kaspa commit `bf27e4f`, "post-quantum fork activation parameters" | 17 December 2026: `pq_activation` is `never` for mainnet and testnet-10, and set for testnet-14 |
| [KAA](https://github.com/hmoog/kaa) (accounts whose controller may change) | `ae389b3`, 18 December 2026; "experimental research code" |
| [KCC-2](https://github.com/kaspanet/kccs/blob/main/kcc-0002.md), authority schemes | `main`, read 23 December 2026 |
| The roadmap of 13 December 2026 (a fork "targeted for the end of January 2027") | **not read at the source** (it refuses an automated reader); taken from the pqhf README |

### 1.2 Where a signature is checked

"44 live scripts" counts the files that name `checkSig`; it includes `KpfStmtState`, which only the legacy families
reach, and misses the four that check only signatures over data. Counted here: 40 of the library, 7 of the committee's
families (the plain, the day and the struck one), and the judge's `KpfStake`, which the committee uses from
`contracts/legacy/`. A `checkSig` asks a 65-byte signature with `SIGHASH_ALL`, so it covers every input and output, but
for `KpfStake.commit`, which also takes `SINGLE|ANYONECANPAY`, and the two token deposits, which hold the signature to
no length and no type **[P12]**.

**A. Owners' keys** (a side of a position, an order's owner, a reserve's owner):

| Script (line of the check) | Entry | Whose key | How often | What a forger of that key gains, and how fast |
|---|---|---|---|---|
| `KpfBiCloseBoth` 77-78, `KpfBiCloseBothBehind`, `KpfBiCloseBothLegsBehind` 105-106 | `close` | A's and B's | at will | **the position's whole pot**, paid where the forger says; one transaction, no wait. A counterparty forges one key only |
| `KpfBiHandOver` 126-127, `KpfBiHandOverBehind` 219-221, `KpfBiHandOverTokenBehind` 142-143 | `handOver` | the leaver's, the newcomer's (and the stayer's, where the leaver is behind a reserve) | at will | **the side with its margin**, by one forged key where the leaver is in the position; as soon as the side's cooldown is past |
| `KpfResWithdrawBilateral` 96 | `withdraw` | the reserve's owner's | at will | the reserve less what it keeps for its legs, paid to the owner's P2PK, then taken from there; two transactions. The rest once the legs are closed by both forged keys |
| `KpfOrderPlace` 126, `KpfOrderCancel` 130, `KpfOrderMatchBehind.end` 267, `KpfOrderMatchBehindOption.end` 255 | `place`, `cancel`, `end` | the order's owner's | every order | the order's coins, by its P2PK; or an order in the owner's name at a ruinous limit, which a reserve must honour |
| `KpfOfferPlaceBilateral` 165, 210, 258, 312; `KpfOfferTakeBilateral` 165, `KpfOfferTakeBehind` 238-239 | `place`, `cancel`, `replace`, `placeMany`, `take` | the leaver's; the newcomer's (and the stayer's, where the leaver is behind a reserve) | seldom | the side, offered for nothing to the forger |
| the eleven `KpfBiState*` (`KpfBiState` 181 and its twins) | `state` | the stater's: a side's, or any key's through an exit note or of a called reserve's side | every close, liquidation, mark, statement of no price | a statement in the side's name. Slower than the rows above, and disputable |
| `KpfBiMerge*` (5), `KpfBiNet*` (4), `KpfBiOut` 177-178, 314 | `merge`, `net`, `out` | none, one or both | by the loop | nothing by itself; shapes the position for the rows above |
| `KpfBiDepositToken` 226-227, `KpfBiDepositTokenBehind` 242-243, `KpfBackedDeposit` 133, `KpfResOpenBilateral` 125 | `deposit`, `open` | both sides'; the owner's | seldom | nothing: they bring coins in |
| `KpfResCallPayBilateral` 227 | `pay` with a signature | a claim's key | seldom | writes the claim off: the payee's loss |

**B. Members' keys** (`KpfCommitteeStruck`; the plain and the day committee are the same but for the record):

| Script (line) | Entry | Message | How often | What a forger gains, and how fast |
|---|---|---|---|---|
| `KpfEpochTable` 102 | `attest` | `blake2b("kpf-tick-1", committee, market, t0, price)`, over data | a disputed price, a fee payment | with a quorum's keys, **any price at any grid time of the window**; the note in about 20 s |
| `KpfDayTable` 92 | `attest` | the same, at a day | once a day a market | the day note, kept for good: every option of that day |
| `KpfCommitteeStruck` 374 | `leave` | the transaction | seldom | the stake, by the exit and then the member's P2PK, after 2 h or 30 days |
| 390-391, `KpfExitStruck` 247-248 | `forfeit` | two prices, over data | never yet | **the member emptied at once**: a tenth to the forger, nine tenths burned |
| 411, `KpfExitStruck` 270 | `charge` | one price, over data | on a lie | a charge with evidence that the member never made |

A roll, a retire, a `join`, a `topUp` and an exit's `withdraw` ask no signature. **A post** (`kpf-post-1`) is no
script's: it carries the same signature over data in a payload, 144 bytes a record.

**C. The judge** (`contracts/legacy/KpfStake.sil`), whose stake decides every charge:

| Line | Entry | Signature | What a forger gains |
|---|---|---|---|
| 257 | `open` | the staker's, `SIGHASH_ALL` | contests in the staker's name |
| 310 | `commit` | the staker's, `SIGHASH_ALL` or `SINGLE\|ANYONECANPAY` | **the honest stake counted for the lie** |
| 327, 338 | `unbond`, `withdraw` | the staker's, `SIGHASH_ALL` | the stake out of every contest at once; the coins after the unbonding time |

**D. Executors' keys.** An Executor signs for its own coins (fees, bonds), as the stater of a ticket, and is paid at
keys it names (`rkey`, `back`, `payKey`, `pay`). A forger takes its float, at once. No other party's coins hang on it.
But a side's loop is also armed by such coins: **with its fee coins taken, a loop disputes nothing**.

### 1.3 Where a public key is shown

| Where | At rest in the UTXO set | On chain at all |
|---|---|---|
| Every payout: 101 places in 51 library scripts, 14 in the committee's 7 (`new ScriptPubKeyP2PK`; one place more, `KpfFeePay` 108, asks a P2PK *input*) | **yes, in clear** | yes |
| Members' coins for posts, every loop's fee and bond coins, bonds that come back | **yes, in clear** | yes |
| Tokens paid out of a vault (`KpfBiPayVaultNote`, owner scheme 0, a Schnorr key) | inside a P2SH; the owner is the token's state | yes |
| Positions, orders, offers, reserves, statements (`KpfObject`) | no: one hash | **yes**: `KpfOrderPlace` shows the owner, every later act the moving part with both keys |
| The committee (600 bytes of keys and weights), its tables, exits, charges; judge stake | no: P2SH | **yes**, at every roll, attest and contest |

So a key hidden at rest is no protection here: whoever kept the chain's transactions has every key.

**What does not rest on ECC**: the library's and the committee's authenticity (covenant ids, template hashes, state
hashes: BLAKE2b and BLAKE3), `KpfPriceCite` (BLAKE3 paths to `OpChainblockSeqCommit`), day notes and records read by
their own scripts, every lock time. No script of KPF uses the Groth16 precompile.

## 2. What breaks first

### 2.1 By loss

**Where forging is cheap** (a break of the scheme): everything of A falls in the first minute, and B adds what A does
not hold. **Where each key costs work** (a machine that takes one key at a time), the order is what a key brings and how
soon **[P15]**:

| Rank | Keys forged | Reaches | How fast, and with what | What stands in the way as built |
|---|---|---|---|---|
| 1 | a large reserve's owner: one key | that reserve | minutes, no capital | what its legs keep, until they are closed at the forger's prices |
| 2 | one key, by the position's counterparty; or both keys, by anyone | the pot | seconds, no capital | nothing |
| 3 | a committee's quorum: 3 of 4 (testnet), 5 of 7, 11 of 15 | **the most**: the other side's margin, or the reserve behind it, in every position the forger faces on the committee's markets; every exit under silence refused at no cost (below) | capital to face them; paid after 30 days, or at once where nobody freezes | the hold, which 2.2 passes |
| 4 | an owner's key | its orders, its P2PK coins, its side by a hand-over | seconds | a side's cooldown |
| 5 | a judge block's stakers | their stakes; every verdict | at once; the coins after the unbonding | nothing |
| 6 | one member | its stake: a tenth at once, all after its exit; with aged judge stake of the member's size, a record at will (2.2) | at once; 2 h to 30 days; 13 h | the exit time gives no defence: the key is the only owner |
| 7 | an Executor | its float | at once | nothing |

Two more effects of rank 3. **Silence stops being a way out**: any price at or after S answers a statement of no price
(`KpfBiAnswerNoPrice`), so a forger answers each with a forged note, takes half its bond, and keeps every position of a
committee that has stopped. **The committee can be taken for good**: `forfeit` empties every member in one transaction
each, paid a tenth; then whoever joins with the least total stake holds the whole table and signs with its own key.

### 2.2 The hold, the record and the charge under forged keys

The hold (decisions 200 to 216) pays nothing until the judge can speak, and reads one fact: a member was emptied by a
refuted charge. A forger makes that fact absent or present as it likes.

| What the forger wants | How | What it costs |
|---|---|---|
| **A lie paid**: no record | forfeits the members whose signatures it forged, before or after a charge (2.3). On a committee built with 333 this no longer helps it: the exits are still charged | nothing; it is paid a tenth of each unheld stake |
| the same | `commit` in the stakers' names: the honest judge stake joins YES ("the price was true"), the charge is upheld | nothing |
| the same | `unbond` in the stakers' names before the contest, which must come within an hour; a charge nobody contests lapses | nothing; the charger's bond burns |
| **An honest statement undone**: a record | signs a false price in an honest member's name for a time in the last 30 days, charges it, contests; an honest judge refutes it, since the price is false; the slash empties the member and writes the record | the charge's bond, returned; the judge stake, returned |
| **The committee emptied** | two forged prices a member, `forfeit` | nothing |

And where the honest side wins, it wins by burning an honest member: the only void of a forged lie is the record of a
member that did not lie. The forger's own bond comes back at the void. So **after forging is possible the hold is worth
nothing, and each lie it does hold costs the committee a member.** No rule on the judge's side repairs this: the judge
is asked whether the price is true, and a forged signature under a false price has only one honest answer.

### 2.3 Today, with no forging: how a liar leaves no record, and what one costs **[P1, P2]**

The first way is this page's; the reviewer checked its arithmetic and found the other three and the price. **All five
were then run at the engine on the scripts as built, and all five hold** (`auditSC_struck.rs`, commit `e0e3eea8`); the
lines cited are that commit's. A record is written only where a slash takes the whole stake and burns 1 KAS of it
(`KpfCommitteeStruck` 458). It is not written where:

1. **The liar forfeits itself.** It signs a second price for any one grid time and sends the proof. With no charge on
   it, its entry becomes nothing (392-394), and `charge` asks `weightOf(i) > 0` (410): nobody can charge it afterwards.
   An unbonding stake is the same (`KpfExitStruck` 249-251). With a charge on it, a tenth stays (395-399); at the slash
   the reward is a tenth of the stake *as it was charged*, so all that is left where the judge's NO brought the member's
   whole stake (decision 208): the burn is nothing. Where NO was smaller, it forfeits again, down to 1 KAS.
2. **Two refuted charges stand on it.** The first slash leaves 1 KAS for the other hold (`takeOf`, 269-286), so it is no
   whole take; the second takes that 1 KAS and pays it as the reward, for any member of 10 KAS or more. **No liar is
   needed: two victims that each charge the same member lose both records.**
3. **It keeps a charge of its own pending**: any price it signed, filed again each hour for the bond of 10 KAS. Every
   other slash is then a part.
4. **It contests the charge first**, with the judge's least stake on NO. NO then leads, only YES may join
   (`KpfStake.deposit`), and the verdict takes that least stake: a part, where the member holds more. The tool waits a
   minute before it contests its own charge (decision 237).

The liar has the 13 hours of the verdict. In the first way it loses the stake the slash would have taken, and the lie it
signed thaws at 30 days and is paid. So 0.5 of STAKE-CAP ("what a lie then takes from a side that watches: nothing")
does not hold: a quorum that lies pays its stake at the most, and takes the positions, which is the ratio of STAKE-CAP
3.1 again, 30 days later.

**And a record is cheaper than R4 has it.** `join` takes an empty place for the least stake (320-344; testnet has
eleven), `charge` takes a signed price of any time (402-422), and the record begins at that time, up to 30 days back. So
a stranger joins, signs a false price for a time before it was a member, charges and contests itself, and buys, for nine
tenths of the least stake, a record that voids every frozen statement of that market over 30 days, honest ones too.

## 3. The designs

### 3.1 What is there to build with

| Piece | Status | Bytes and price |
|---|---|---|
| `OpBlake2b`, `OpBlake3`, `OpCat`, covenant ids, reading an input's script public key and an output's | live | 2 and 1 script units a byte |
| A Schnorr check | live | 64 bytes; 100,000 script units, 1,000 g |
| `OpWotsC(signature, message hash, key)` | open pull request 1201 | **1,728 bytes** (seed 32, 52 chains of 32, counter 32), key 32; **112,000 units, 1,120 g**. The message hash "can come from `OpSigHash` or be supplied directly by the script", so it serves transactions and data |
| `OpSphincs(signature, message hash, key, set)` | merged in `pq` (1199); price by set in 1202 | SLH-DSA-SHA2-128s: 7,856 bytes, 200,000 units, 2,000 g; the twelve sets of FIPS 205 |
| `OpSigHash(type)` | merged in `pq` (1199) | the transaction's digest for this input |
| `OpHashChain` (a Merkle path in one operation) | open pull requests 1195, 1205 | about 800 units a step over BLAKE3 |
| A one-time signature checked in script with live opcodes | runs in a local engine (kaspa-ots-chain) | 2,080 bytes of signature, a script of about 7 kB, 9,530 bytes a payment (its own figures) |
| SPHINCS+ in script with live opcodes | ran on testnet-10 (kaspa-pqv, by the pqhf README) | 25,926 bytes (128-24) to 97,473 (128s) a spend |

None of the `pq` opcodes is active on testnet-10 or mainnet, and the open pull requests give one number to two opcodes.
**So no script of KPF should name one yet.**

### 3.2 Owners: the script hash (decisions 300 to 304)

**The form.** The 32 bytes that hold a key today (a side, an order's owner, a reserve's owner, a payee) hold the hash
`h` of a script. Three replacements, the layouts unchanged to the byte:

| As built | New |
|---|---|
| `checkSig(s, pubkey(key))`, `s` 65 bytes | `tx.inputs[a].scriptPubKey == P2SH(h)`, `a` the place of an input (a check that is always asked: the token deposits' too) |
| `new ScriptPubKeyP2PK(pubkey(key))` | `new ScriptPubKeyP2SH(h)` |
| a token's owner: the key, scheme 0 | `h`, scheme 3 (`p2sh/v1`) |

This is KCC-2's `p2sh/v1`: "approval under this scheme MUST include a transaction input whose script public key is" the
script's address. Where the owner pays the fee or the bond itself, that coin lies at its address and is the approval;
where a funder pays, as the loops' `--funder` does, the approval is an input more and its change, about 175 bytes
**[P12]**. One such input approves every operation of the transaction (nine orders, two merges).

**What it buys.** The library names no signature scheme, so a new scheme, a fork, or a break of one scheme changes no
script of it. The payouts stop writing P2PK outputs, which a freeze would freeze at birth. A KAA address is a P2SH
address whose coin is spent only beside its account, so a covenant-id owner whose keys rotate is the same form, with
nothing more.

**The danger: presence is approval.** KAA's own page says of its controllers "presence is not approval": a script that
checks less than the whole transaction lets a stranger add an operation. So an owner's script must be one that (1)
nobody spends without the owner, and (2) authenticates every input and every output. Two known scripts fail: the inbox
of kaspa-ots-chain, swept by anyone beside the vault's `receive`, which is anyone's; and its KOC2 vault, whose signed
intent leaves other inputs open. In a position with both margins in it the harm is the owner's own. **A reserve's is
not** **[P13]**: whoever spends a weak owner script signs orders at ruinous prices that the reserve must honour, and its
other counterparties are then paid a part. That is so today of a stolen key; but a script can be weak from the start,
and a hash does not show it. So the tool writes its pinned templates alone, an order behind a reserve carries its
owner's template and numbers in its payload, and a taker's tool that cannot rebuild `h` from them says so and does not
take it. No script holds this.

**What an owner may stand behind.** A close of a position of 183 bytes is 4,440 bytes and 7,740 g today, an order placed
1,859 and 5,329 (m: `docs/LIVE-60.md`, `docs/SIZE-V23.md`); each holds two Schnorr checks, the side's and the payer's.
Below, the two are one input, the owner paying:

| Owner's script | Witness of its input | A close | An order placed | Fee floor of a close | Needs |
|---|---|---|---|---|---|
| P2PK, as built | 66 | 4,440 B, 7,740 g (m) | 1,859 B | 0.0089 KAS | |
| **A Schnorr key behind its hash** (the script is the key and `OpCheckSig`) | 101 (c) | 4,409 B, 6,710 g (c) | 1,828 B | 0.0088 | live |
| **A slot tree of WOTS+C, an SLH-DSA key behind it** (3.3) | 2,817 (e) | 7,125 B, 9,630 g (e) | 4,544 B | 0.0143 | `OpWotsC`, `OpSigHash`, `OpSphincs` |
| the same, by its SLH-DSA key | about 8,130 (e) | 12,440 B (e) | 9,860 B | 0.0249 | the same |
| A KAA account, WOTS+C controller | 2,072 in three inputs (m by KAA) | about 6,670 B (c) | 4,085 B | 0.0133 | `OpWotsC`, `OpSigHash` |
| A KAA account, SLH-DSA | 8,201 in three inputs (m by KAA) | about 12,800 B (c) | 10,210 B | 0.0256 | `OpSphincs`, `OpSigHash` |
| SLH-DSA-128s behind its hash | 7,937 (c) | 12,245 B, 15,550 g (c) | 9,664 B | 0.0245 | the same |
| A one-time signature in script | about 9,500 a payment (its authors') | about 13,600 B (c) | 11,000 B | 0.027 | live |

The fee floor is the node's (`check_transaction_standard.rs` of v2.3.0): 100 sompi for each gram of the greater of the
compute mass and twice the bytes. A close whose approval is not its payer adds about 175 bytes.

The founder's measure is 1 kB fine and more than 3 kB huge. The signature alone is 1.7 kB, so no hash-based act of an
owner is fine; the slot tree or the account is the least there is. What keeps the number of owner acts low is as built:
exit notes let anyone state a close, applies and answers ask nobody, and one input approves a round's operations.

**A key behind its hash is not a defence for long.** An owner signs its order and later its close with one `h`, so the
key is public from the order on. It is a defence of coins never moved, and the step that makes the later ones free.

**An owner must be able to change its script** (decision 319) **[P5]**. `h` stands in a position, a reserve and a claim
for their life. A side in the position changes it by a hand-over to itself, as built, under the hand-over's cooldown
(without one, a side could respend its position each block and dodge every statement). A side behind a reserve, and the
reserve, have no such way: two scripts more, about 800 bytes each (e), one for a reserve and one for a side behind it,
under the same cooldown. Which scripts compare the two keys is to be read first. A claim's key stays; claims are
short-lived and paid by anyone. **An owner that has not changed its Schnorr script before a wide freeze is dead after
it**, its payouts too: the tool says so and offers the change from the day a hash-based script is live.

### 3.3 The slot tree: one key a slot of the chain's clock (decisions 303, 304)

A one-time key that signs two messages is broken: with the drafted parameters, two signatures leave a forgery about 2^66
hash trials away (2^53 to 2^76 over 40 random pairs), three about 2^41 (c, this page's own count; a quantum search needs
about the square root). A chain of rotating one-time keys (KAA's controller, a vault) burns its key at every transaction
that does not land. **KPF's transactions often do not land as first signed**: a copy of a script is spent by another
statement first (`docs/LIVE-35.md`, decision 259), a statement passes its max delay. Such an owner would be forced to
choose between a second signature under one key and a stopped chain.

So: a Merkle tree of WOTS+C keys, its leaf chosen by the time. **Leaf = 4 x (slot - first) + try**, where a slot is a
grid time of 100 DAA (10 s) and `try` is 0 to 3. The script is stateless: `OpSigHash`, `OpWotsC`, a path of 24 steps to
the root. **Behind the tree, in the same script, an SLH-DSA key** (its hash, 48 bytes more), stateless and without an
end: the way out once the tree is over or its record is lost **[P5]**. Both come from one seed.

| | |
|---|---|
| Life of the tree | 2^24 leaves: 4 a slot for 485 days (c). After it, `h` still pays and approves by the SLH-DSA key, at 12 kB an act, until the owner changes `h` |
| Making it | about 1,640 hashes a leaf; about 23 minutes on one core at the 50 ns a hash that pull request 1201's block of 219 checks implies (c) |
| Witness | 1,731 the signature, 33 the key, 816 the path with its turns, about 237 the script: 2,817 bytes (e) |
| A transaction that does not land, a higher fee | the next try, or the next slot, 10 s later: each is another digest and takes another leaf |
| Restored from a seed | no old leaf is reached, because the clock has moved on |
| Several machines of one owner | each has its own `try`: four at the most, each one approval a slot **[P6]** |
| How much it signs | four approvals in 10 s, each of every operation of its transaction. A loop's round of more goes a slot later: an owner of many positions splits them over several scripts |

**The signer trusts its clock.** A node that shows an old DAA score would lead a restored signer back to a used leaf;
one that shows a future score would make it burn the tree's life. The signer keeps the last leaf it used, refuses any at
or before it, and refuses a node whose score is off the machine's own clock by more than a minute, **behind or ahead**
**[P6]**. A reorganisation changes nothing: a leaf once used is used, whatever became of its transaction.

The idea is not new: XMSS is a tree of one-time keys, and schemes with one key a time step are used for validators
elsewhere. The leaf rule with four tries and its script are this page's own, unreviewed by a cryptographer.

**Stateless SPHINCS+** alone stays for a key that signs seldom and must never keep a record: a cold owner, a KAA
recovery controller. It is no scheme for a loop, at 12 kB an act.

### 3.4 Members: a signature over data, one key a grid time (decisions 305 to 308)

**The entry of the table** stays 40 bytes, a 32-byte field and the weight. The field becomes

`m = blake2b(h + root + first)`: `h` the member's owner script (its `leave`, its payouts), `root` the Merkle root of
2^22 WOTS+C keys, `first` the grid time of the first. 2^22 grid times are 485 days; the tree takes about 6 minutes (c).
**`join` is shown the three, computes `m`, and refuses a `first` more than an epoch before the present epoch**;
`charge` refuses a time before `first`. So nobody is charged, or charges itself, for a time before it was a member
**[P2]**.

**The signature.** For the grid time `t0` the member signs once, with leaf `t0 / 100 - first`:

`blake2b("kpf-tick-2" + committee + t0 + V)`, `V` the Merkle root of its prices at `t0`, a leaf `blake2b(market +
price)`.

One key a time then serves every market of the committee. A price is shown by `V`'s path, 32 bytes for each doubling of
the markets, nothing for one market. **`V` is fixed at `t0 + 20` DAA, of the markets the member is set to price then,
and kept**, as its signatures are kept today; it signs when a dispute asks. A market not among them has no price of that
member for that time, ever, as a member that was down has none today: a member asked for one refuses, and never signs a
second `V` **[P9]**. The counter is searched from nothing, so the same `V` gives the same bytes and a second sending is
no second signature.

**The attest** checks, for each signer: the opening of `m` (h, first), the key's path at the leaf that `t0` names,
`OpWotsC` over the digest, `V`'s path; then the spread and the quorum as built. The day table is the same.

| A disputed price | Signers | The posts, each | The note's transaction | Compute | Fee floor |
|---|---|---|---|---|---|
| Schnorr, as built | 3 | 420 B (c) | 6,667 B (m: LIVE-56) | 15,437 g (m) | 0.015 KAS |
| | 11 | 420 B | 6,667 B (c: its pushes are of one width) | 23,400 g | 0.023 |
| **WOTS+C leaves, `OpHashChain` too** | 3 | 2,900 B (e) | 12,950 B (e) | 22,700 g | 0.026 |
| | 11 | 2,900 B | 33,100 B (e) | 53,400 g | 0.066 |
| the same without `OpHashChain` (22 steps written out for 15 members) | 3; 11 | 2,900 B | 16,600; 36,800 B (e) | 25,800; 55,300 g | 0.033; 0.074 |
| SLH-DSA-128s | 3; 11 | 8,400 B | 29,100; 92,700 B (e) | 41,100; 121,400 g | 0.058; 0.19 |
| A note a member, each checked in its own transaction (below) | 3; 11 | 3,400 B (e) | 7,000; 12,200 B (e) | 16,000; 25,000 g | 0.016; 0.025 |

How they are made: the measured 6,667, less the fixed pushes of signatures and prices (1,085) and less `KpfPriceWrite`
with its input and output (about 1,400, decision 320), plus 1,200 of new script in the table (e), plus the signers. The
path written out costs more bytes and less compute than `OpHashChain`'s own price. The note's output of 1 KAS weighs
about 75,000 g of storage (m), as today.

A signer adds about 2,520 bytes (1,731 the signature, 707 the path, 84 the openings and the price) and 1,320 g beyond
its bytes. The largest of leaves is a seventh of a block's 250 kB. It is huge by the founder's measure and is accepted
for what it is: one transaction a disputed price, against a bond of 0.2 KAS at the least and a wait of 180 s
(`P_PRICE`), paid by whoever answers. A statement nobody disputes carries nothing of it.

**The other form, not chosen: a note a member.** Each member's price is an output under the committee's id, written by
its own transaction and approved by its owner script, and the attest reads the notes. The committee's scripts would then
check no signature either, the largest transaction would be 12 kB in place of 33, and it could run on live opcodes. It
is not chosen because evidence would have to be kept: a signature is a proof forever, wherever it is seen, while a note
must stand on chain for the 30 days of a charge, 1 KAS a signer a disputed time; because a member's price would wait for
a landing before the note can be written; and because it is a new object a member and a rewrite of the attest, the
charge and the exit. It is the way back if the fork brings no opcode that checks a signature over data.

**Its post.** The record carries the signature, the path and the openings, about 2,550 bytes; with a fee coin behind a
hashed Schnorr key, a post is about 2,900 bytes. The coin is small, at a fresh key each time. **While forging is cheap
that is no safety**: the key shows in the mempool, and a forger spends the coin in a transaction of its own at a higher
fee, so the post never lands. The same holds of the coins that pay a dispute, an answer or a freeze **[P10]**. So the
coins of members and loops move to slot trees as soon as one is live, not at a freeze (decision 315); a post is then
about 5,600 bytes.

**The note, and what the library knows of a committee** (decision 320) **[P3]**. As built `KpfPriceWrite` pins the epoch
table's template and the bytes of its attest, and `KpfFeePay` pins the table and pays the 32 bytes of each entry as a
key. A committee of leaves changes both, so the library would change at the fork after all, and every position with it.
Instead the attest itself writes the price note, as the day table writes the day note: an output of pinned bytes under
**the committee's** id. `KpfPriceCite` asks a note under the id of the committee it is shown, in place of the library's.
`KpfPriceWrite` and `KpfFeePay` leave the library (the live command line serves no `fees pay`); a committee's family
pays its members by a script of its own. The library then trusts a committee's id for its prices, as it does for its day
notes, and whoever takes a market's terms checks that committee's genesis, as today.

**A member that changes its tree leaves and joins.** An entry that replaced `m` in place would take the old signatures
out of reach of a charge, and a liar would use it at once. `leave` writes the exit with the old `m`, chargeable for the
exit's time. It costs the member a second stake for that time, once in 485 days.

### 3.5 Two messages under one key: what it replaces (decision 308)

Two signatures under one leaf over different message hashes prove that the member signed twice for one grid time. With
one-time keys this is also self-inflicted harm: anyone can then forge that leaf (2^66 trials), and that leaf alone.

| | As built | With leaves |
|---|---|---|
| `forfeit` | two prices, a market and a time shown, two checks | two message hashes under one key and one path; no market, time or price is read. And a second form: one signature and two openings of one market in one `V` at different prices |
| A key used for two committees | refused by nothing | the same proof: two hashes under one leaf. A tree serves one committee |
| `charge` | one signed price, the judge | **the same** |

**It cannot replace the charge.** A lying quorum signs one false price each for `t0`, once; nothing about it is double.
Whether 42.16 was the price is a fact about a feed, which no two signatures show. Asking members to publish every price
beforehand does not help: a liar publishes the false one. What equivocation closes is the member that shows the public
one price and an accomplice another. What the leaves do give the charge is evidence nobody else can make: a charge's
signature is the member's own again, so an honest member is never emptied for a price it did not sign.

Wider evidence is no simplification of the judge either: the judge's stakers move to owner scripts (3.6), and the rounds
stay.

### 3.6 The judge, charges, Executors (decisions 311, 313, 315)

**The judge's stake.** `KpfStake` takes `h` for its owner in `open`, `unbond` and `withdraw` as the library does.
`commit` lets an aggregator join stakes by `SINGLE|ANYONECANPAY`, which an approval of the whole transaction does not
give. **It goes: a staker joins its own stake**, its approval beside it in the transaction that spends the dispute, and
builds again where another came first; a round is 12 hours. As first written, a stake was pledged in one transaction and
joined in another with its age kept in its state; but a free stake has no covenant id, so anyone writes one with any age
**[P4]**. The age stays the output's own. What is lost is joining many small stakers in one transaction.

**A charge** pays its bond to `h` of whom it names. Its evidence is the leaf's signature, its path and openings: about
2,450 bytes more in a transaction of 19,838 (m).

**Executors and strangers.** Where a script lets anyone state (an exit note, a called reserve's side), it asks today
the signature of the stater it pays. It need not: a stranger's statement harms nobody by naming a payee. The
approval is asked only where the stater is one of the position's two owners, whose cooldown the statement writes. An
Executor's coins lie behind whatever script it likes: a hashed Schnorr key now, the slot tree once live.

### 3.7 The record's holes closed (decisions 309 and 330 to 340) **[P1, P2, P7]**

As first amended by the review this section was not reviewed itself. Its author's successor attacked it before building
it (23 December 2026), ran what it found, and changed it; the section below is what was built. "As built" with sizes:
`docs/DESIGN-STAKE-CAP.md`, "As built, the record on the verdict".

**What the section said**: the record hangs on a verdict whose NO reached the stake as charged; a contest opens with
that much; a forfeit, and a whole slash *under other holds*, leave 1 KAS in an exit; no charge of a time before the
member's own; and one way stays open, nine charges an hour on oneself at 90 KAS.

**What was wrong with it.** Each of the first three was run on the scripts as built (`auditSC_struck.rs`, `e0e3eea8`),
and the text did not close it.

| | Who gains | What | Amended |
|---|---|---|---|
| **A1** | a liar | **It empties itself before the lie.** It charges itself for a false price of a market nobody asks about and contests that itself; the verdict comes 13 h later, the slash takes it whole, and with no other hold nothing is left. It still stands in its epoch's tables, up to an hour, signs the lie there, and nobody can charge it: the record names the other market | 333: nothing ends a stake before its exit time |
| **A2** | a liar | **It raises the bar after the lie.** `atStake` is the stake at the charge, and `topUp` takes any amount at once. Topped up beyond every aged judge stake, no contest may open at all (as built: only a partial one), the lie is paid after 30 days, and the coins come back with the exit | 334: the bar is what the member joined with; a stake at most doubles |
| **A3** | a liar | **A lie of an old day falls out of its own record.** The window is cut to 30 days before its end. A day table serves 30 days, so a quorum that lies about a day's price near the end of that time is refuted when the window already begins after that day, and the frozen statement, which is priced by that day, is not in it | 337: no cut. The member's own first time bounds the window |
| **A4** | a liar | An exit's window ended at the verdict's landing, too long by a verdict or, with a judge faster than an epoch, too short (decision 261 left it open) | 336: the exit holds the last time a table lists it |
| **A5** | a liar | 90 KAS an hour is little beside a quorum's lie; and as long as the witness is built from every later charge, each honest loop must know them all | 330: a seal. **The residual is gone, not priced** |
| **A6** | nobody | "Whoever sends the slash brings" the record's KAS: a slash that may or may not need a coin of the sender's, with an output that is there or not | 332: the author brings it with the charge, and has it back first out of what the slash takes |

**The design.**

1. **A charge carries the committee's seal** (330). Beside the charge, `charge` writes a second output under the
   committee's id, `KpfChargeSeal`, which names the charge's id and the stake. No other entry writes one, so the seal is
   the proof that the committee wrote the charge, and the stake keeps a count of its open charges in the place of the
   chain of hashes. The seal leaves only with its charge, and the charge only beside a slash or a clear of its stake. So
   any decided charge is settled in any order, whatever was filed after it, by anyone, with nothing to show of the other
   charges.
2. **A refuted charge always writes its record and always ends the membership** (332). The seal's coin becomes the
   record. What the slash does not take (NO's total at the most, and never the last KAS) goes to the stake's exit with
   its other charges. There is no partial slash that leaves a member signing, and no slash without a record.
3. **No stake ends before its exit time** (333). A leave, an outbid, a forfeit and a slash each leave an exit, with 1
   KAS at the least, which signs in no later table and is chargeable for every time its signature counted at until 30
   days and two epochs after. A lie found after its liar was emptied still finds a stake, and its charge writes its
   record.
4. **The bar is what the member joined with** (334): a contest brings at least that, against a member or against its
   exit, whatever is left there (342 of `docs/DESIGN-STAKE-CAP.md`), and at least 0.5 KAS in the dispute (341). `topUp` takes a stake to twice that at the most, so a lie costs at least half of the weight that signed
   it whoever contests first.
5. **A charge names a time the signature counted at** (335): from the first epoch that lists the stake (`first`: the
   committee's `from` and an epoch at the join; its `from` where it was never rolled) to the last (`until`: the end of
   the tables of the last roll). The record's window is from the charged time to that same end (336), uncut (337).
6. **A stake is told from every other by its join** (331): the DAA score of the committee's output that the join spent,
   which no two joins share (a join asks an output 20 DAA old). Without it a liar that left once and joined again under
   the same key would settle the charge against the old exit, whose window ended long before the lie.

**What each can do now.**

| Who | Can | Cannot |
|---|---|---|
| **A liar** | contest its own charge first: with at least what it joined with, which it loses; forfeit itself: nine tenths burned, and 1 KAS stays to be charged; file charges on itself: 11 KAS an hour each, which change nothing for the others; answer with aged judge stake (5.8 of STAKE-CAP: the judge's limit, as in every design) | leave no record by any order of forfeits, charges, contests, top-ups, leaves and joins, unless the judge is outweighed or no judge stake as large as what it joined with stands |
| **A buyer of records** | be a member first, at the statement's time, and then burn it: eight to nine tenths of the least stake (at 10 KAS: 7 burned and 1 in the record; 1 back after 30 days; the tenth its own as author). Each further market or time of that membership then costs 1 KAS and the fees | buy one of a time before the epoch that begins next at its join, as the committee was last rolled. Between an epoch's begin and its roll that epoch has begun already, so a stranger that joins then can buy one of a statement made in that gap: a roll at the boundary leaves none (351) |
| **An honest member with several charges** | answer each as before; have each settled as it is decided, in any order; have its exit held by none but its own open charges | be charged for a time it was no member at, or its key was another's stake |
| **A griefer** | hold an exit past its release at 1.3 KAS an hour (m, the testnet's judge: 31 KAS a day, contesting its own charge and answering it, with 450 KAS of aged judge stake that comes back but for a tenth of 200; at 11 KAS an hour with none, a charge an hour lapsed; review SC2-6); remove a member by a contest nobody answers for a round, at the risk of an aged judge stake as large as what the member joined with (before, with that same stake, it took the stake and left the member the rest) | hold off anyone else's charge |

**What stays open, and what it costs.**

- **A judge the liars outweigh**, and **a member that joined with more than any aged judge stake there is**: no verdict.
  Both can be seen beforehand; `market risk` says both. This is the judge's limit, as before.
- **A record can be bought by a standing member** for the least stake, and voids what is frozen on every market over its
  membership (CJ17). So the committee's least stake is the price of undoing its markets' honest frozen statements once.
  A record that asked for a refuted *note* in the place of one member's price would ask a quorum of liars; it needs the
  quorum's signatures in the charge (an attest's size, 6.7 kB) and its own rule of who is slashed. Not taken here.
- **An exit is released two epochs after the last day table that lists it may be retired**: a lie signed at the last
  moment must be charged within that (testnet: ten minutes; an hour's epochs: two hours). No script retires a table by
  itself and its attest has no upper time, so a table that nobody retires still gives its members' word after their
  stakes are withdrawn. Every loop that follows the committee retires each day table it knows from its thirty days on,
  whoever rolled it (345).

**Considered and not taken** (340). *A tree of the open charges* (a slot each, any order): 65,536 slots cost a liar
655,360 KAS an hour to fill (c), but add about 5 kB to the committee's script (e) and ask every loop the tree's leaves;
the seal does it for good at less. *A bar of the least member stake*, whatever the member holds: an honest side needs
far less judge stake, but whoever contests first then sets a liar's whole loss at the least stake. *No top-ups at all*:
closes A2 with less script, and takes from a member the only way to raise its stake in place; that is a change of what
members are offered. *A record only within a day of its price*: bounds a bought record, and loses a lie found late.

## 4. A freeze of ECC: what ends with no signature by anyone

### 4.1 Which freeze

No freeze is decided. The roadmap leaves it open and the views differ (pqhf README, "The freeze is a choice"). Two
shapes matter here:

- **narrow**: from a date, an output whose own script public key checks an ECC signature cannot be spent with it: P2PK
  outputs. Scripts behind a hash go on, and so do signatures over data;
- **wide**: from a date, every valid ECC signature is an error, in every script, over data too.

### 4.2 As built

| | Narrow | Wide |
|---|---|---|
| A statement, a close by both, a hand-over, an order, a withdrawal from a reserve | run, and can be forged | **refused** |
| A price note, a day note, a charge, a forfeit, a `leave` | run, and can be forged | **refused** |
| The judge | runs, and can be forged | **refused**: stakes stay locked |
| Every payout (115 places) | **written to a P2PK output, frozen at birth**; nodes may refuse to relay it | the same |

The keys of KPF's tool are random (`crates/kpf-cli/src/keys.rs` 57) and come from no seed, so a later recovery by proof
of a seed would not reach them.

**Paths that ask nobody's signature, as built**: a match; a refund of an order from its expiry, or of an offer; the
apply, dispute, lapse, dismissal and void of a statement; every answer; the freeze, void and thaw of the hold; the apply
of a note to a reserve and the pay of a claim; a merge and a net where neither side has stated; an addition; a drop of
an option entered again at its day; a roll, a retire, an exit's withdrawal. Of these only **the apply of a statement
that already stands**, and a net whose two legs cancel whole, end a position. So under the wide freeze:

- a position with a standing statement ends as it says, or, disputed on its price, comes back at the lapse, since no
  note can be written;
- **every other open position never ends.** No kind of statement can be made, by either side or by anyone, not even the
  statement of no price: it asks the side's own signature (`KpfBiStateNoPrice` 170). Reserves cannot be withdrawn.

### 4.3 With this design

| Who is still able | How a position ends | Price |
|---|---|---|
| one side whose script still runs, and the committee | that side states its close, approved by its own script | the committee's, disputed as built |
| one side whose script still runs, no committee | that side states no price; the fallback close after Q, a day at the least | each leg's entry |
| neither side, or nobody that cares until later | **from the market's end date anyone closes it** (decision 312): at the committee's price while the committee speaks, by a statement of no price once it does not | the committee's; else each leg's entry |

A side still behind a Schnorr script after a wide freeze is not able, and what it is due goes to an address it cannot
spend (3.2) **[P5]**.

**The end date.** The position's terms are ten numbers, and no live script reads the eighth, `grace` (bytes 64..72). It
becomes `sunset`, a DAA score every order of the market carries; 0 is none. The match refuses one that is less than a
day ahead. The markets written so far hold 100 there and the Rust codecs refuse more than a day's DAA (`cmarket.rs` 119,
`cross.rs` 207): they belong to the old library, and the codecs change with the new one **[P8]**. From `sunset`:

- **anyone states a close of either side**, as through an exit note whose time has come, of the whole position: at the
  committee's price, disputed and answered as any other. An option past its day is so priced by its day note, which a
  statement of no price could never pass **[P8]**;
- **anyone states no price** on it. While the committee speaks this is answered and costs its stater half its bond;
  after the committee's last time nothing can answer it, and the position ends a day later.

Such a statement asks no approval, writes no side's cooldown and pays its bond back to its stater. The tool sets
`sunset` 30 days before the committee's last time, so that strangers' closes come at real prices and the fallback is
what is left over. The payouts go to each side's `h`, whether or not its owner can still spend there; its counterparty
is paid.

Nothing in the fallback is a price: what moved since the last strike is lost to whoever gained it (K6 of
`docs/DESIGN-SILENCE.md`, the same limit).

**A committee ends at a time it names** (decision 310). `roll` writes no table for a time at or after `lastDaa`, a
number of the committee's genesis. Without it a Schnorr committee can never be shut: its members leave, and whoever
joins next with the least total rolls on and signs, and a forger needs no member at all while a table stands. After
`lastDaa` no price of a later time can exist, forged or not, and the silence's exit works again.

**Every other object**, as the design leaves it: an order and an offer are refunded by anyone, to `h`; a statement
applied, a note applied, a claim paid by anyone, to `h`; a reserve is withdrawn by its owner's script (a dead owner's
coins stay, and owe nothing once its positions ended); a member's stake leaves by its `h`; judge stake the same; a
vault's tokens go to `h` by scheme 3.

### 4.4 The present libraries and committees

They are not migrated. A position moves to another library only by both parties' signatures (`KpfObject`), which is a
close and an entry. Their committees have no last time and their positions no end date. So **they are to be ended while
signatures still mean something**: from the day the new library stands, the tool places no order under an old one, and
on a word from the operator the loops close what is open. On testnet-10 nothing of value depends on it.

### 4.5 What is published (pqhf 0.4)

For whoever holds a position today: *A position of this library is held by Schnorr keys that the chain has shown.
Whoever can forge a Schnorr signature takes its margin at once. If the network stops accepting Schnorr signatures, it
cannot be ended. Close it before either.*

For the new library: *Your side is held by the script you chose. If that is a Schnorr key, the chain has shown it since
your first order, and whoever can forge its signature takes your side; change to a hash-based script as soon as the tool
offers it, because after a freeze of Schnorr signatures you can neither act nor spend what you are paid. The committee's
prices are trusted until its last time. From the market's end date anyone may close your position.*

## 5. Decisions

| | The question | Decided |
|---|---|---|
| 300 | What is an owner? | **The hash of a script.** It approves by an input at that script's address in the transaction. No script of the library checks a signature (40 scripts) |
| 301 | Where is an owner paid? | **At that address**, P2SH, in every payout (51 scripts, 101 places; the committee's 14); tokens under scheme 3 |
| 302 | Which scripts may an owner stand behind? | One nobody spends without the owner and that authenticates every input and output. **The tool writes its pinned templates alone**; an order behind a reserve carries its owner's template and numbers, and a taker that cannot rebuild `h` does not take it. No script holds this (as reviewed: P13) |
| 303 | Which does the tool offer? | Until the fork, a Schnorr key behind its hash. From it, **the slot tree with an SLH-DSA key behind it, and no Schnorr branch**: a branch whose key is public after one order adds only the forger's way in. A KAA account and SLH-DSA alone by choice (as reviewed: P5) |
| 304 | How is a one-time key never used twice? | **The leaf is the time's**: four tries a grid time, 2^24 leaves, 485 days; the last leaf used kept and none at or before it taken; a `try` a machine; a node off the machine's clock by a minute, either way, refused (as reviewed: P6) |
| 305 | What does a member's entry hold? | `blake2b(h + root + first)`: its owner script, the root of 2^22 keys, the first grid time. **One leaf a grid time, over the root of all its prices of that time, fixed at `t0 + 20`**; never a second (as reviewed: P9) |
| 306 | Where is a member's signature checked? | **In the attest, over data, by `OpWotsC`**; one transaction a disputed price, about 13 kB at three signers and 33 kB at eleven, accepted because only a dispute asks for it. The note a member is the way back if no opcode checks data |
| 307 | How does a member change its tree? | **It leaves and joins**, so that its old signatures stay chargeable. No entry replaces a root |
| 308 | Does equivocation replace the charge? | **No.** `forfeit` takes two message hashes under one leaf, or two prices of one market under one signature; the charge, the judge and the record stay |
| 309 | A liar that leaves no record; a record bought | **The record follows a verdict whose NO reached the stake as charged, whatever is left of it; a contest opens with that much; `forfeit` empties the entry and leaves an exit to charge; no charge of a time before `first`** (3.7). In the next committee family, before the fork (as reviewed: P1, P2, P7). **Built, as 330 to 340 amend it** |
| 310 | When does a committee end? | **At `lastDaa`, of its genesis**; no table of a later time. The tool's default for a Schnorr committee: 180 days (155,520,000 DAA); for one of leaves, 485 days, the life of a tree |
| 311 | The judge | Its owners by script; **`commit` goes, a staker joins its own stake**; the age stays the output's own (as reviewed: P4) |
| 312 | How does a position end with no signature by anyone? | **From `sunset`, in the place of the terms' `grace` (0 for none), anyone closes it**: at the committee's price as through a due exit note, or by a statement of no price. The tool sets it 30 days before `lastDaa`. Needs 310 (as reviewed: P8) |
| 313 | Does a stranger's statement ask an approval? | **No**: only a stater that is one of the position's two owners |
| 314 | The present libraries and committees | **Ended, not migrated.** No new order once the new library stands |
| 315 | What pays for a post, a dispute, an answer? | A small coin behind a fresh hashed Schnorr key each time, until a hash-based script is live; **from that day a slot tree**, not from a freeze (as reviewed: P10) |
| 316 | When does a script name a `pq` opcode? | **Not before a release holds it.** The opcodes' numbers collide between open pull requests |
| 317 | What is said to participants? | 4.5, in the README and by the tool before an order is signed |
| 319 | Can an owner change its script? | **Yes**: a side in the position by a hand-over to itself; a reserve and a side behind it by two new scripts, under a hand-over's cooldown (as reviewed: P5) |
| 320 | What does the library know of a committee? | **Its id and the pinned bytes of its price note and day note.** The attest writes the note; `KpfPriceWrite` and `KpfFeePay` leave the library (as reviewed: P3) |

(318 is not used. 341 to 351, after review SC2 of what 330 to 340 built, are in `docs/DESIGN-STAKE-CAP.md`, "As built,
after review SC2".)

**330 to 340: the record on the verdict** (3.7, after its attack; built in the struck committee family):

| | The question | Decided |
|---|---|---|
| 330 | How is a charge known to be the committee's, in any order? | **By its seal** (`KpfChargeSeal`), an output under the committee's id beside the charge, naming its id and its stake. A stake keeps the count of its open charges; the chain of hashes, its witness and its depth of eight go |
| 331 | What tells one stake from another of the same key? | **The DAA score of the committee's output its join spent** (`born`); the seal names it |
| 332 | When does a refuted charge write no record? | **Never.** It ends the membership and writes the record, whatever it takes and whatever else is open. The record's coin is the seal's, brought by the author, who has it back first out of what is taken |
| 333 | What is left of a stake that was forfeited or slashed? | **1 KAS at the least, in its exit, until the exit's release**, chargeable like any other; a slash of an exit leaves it too |
| 334 | What must a contest bring? | **What the member joined with** (`base`), of an exit too, whatever is left there (342 of `docs/DESIGN-STAKE-CAP.md`; before review SC2-5, what was left where that was less); no verdict on less. `topUp` takes a stake to twice its `base` at the most |
| 335 | Which times can a stake be charged for? | **Those its signature counted at**: from `first` to the end of the tables of the last roll that listed it |
| 336 | Where does a record's window end? | **At that same end**, a member's and an exit's (`until`, in the exit's state). Closes what decision 261 left |
| 337 | Is the window cut to thirty days? | **No**: it begins at the charged time. The cut lost a lie of an old day; `first` bounds what the cut was for |
| 338 | What does a forfeit pay and leave? | **The place is emptied.** Nine tenths burned; of the tenth 1 KAS stays in the exit and the rest is the sender's; where charges are open the whole tenth stays under them and nobody is paid |
| 339 | What do the loops do? | **Charge the stake the lie's time belongs to**, a member's or an exit's; follow a charge that somebody else contested or decided; settle against the member or its exit whatever else is open on it; read the committee's exits and records from the chain, whoever wrote them |
| 340 | What was not taken? | A tree of charges, a bar of the least stake, no top-ups, a record only within a day, a record of a refuted note alone (3.7) |

**For the founder** **[P11]**. A market with an end date is a change of what a participant is offered:
`docs/PRINCIPLES.md` says of a holding fee that it has "no end", and a perpetual position has none today. 310 and 312
end every position of a market with its committee, by default within 180 days while the committee's keys are Schnorr; a
participant that wants to go on closes and enters the next market. The scripts take 0 for none, so the choice is a
market's. **This page recommends the date for as long as committees sign with Schnorr keys**, because without it a
committee can neither be shut nor outlived. Whether markets of a committee of leaves have one is the founder's to say.

## 6. The order of work

**Now, with no fork:**

1. **309**, alone, first: these are holes of today. **Done** (decisions 330 to 340, `docs/DESIGN-STAKE-CAP.md`, "As
   built, the record on the verdict"): tests at the engine of each of 2.3's on the scripts as they were, then the fix in
   the struck committee family. Its epoch and day tables stay as they are, so today's library reads its prices. Without
   310, which waits for the founder. Not run on testnet-10: it needs a new committee, its judge stakes and its markets.
2. **300 to 302, 312, 313, 319, 320** with the next genesis of a library, not one of its own, and with it a committee
   family whose tables write the note of 320 (1's, with other tables): every script with a signature or a payout
   changes, 40 and 51 of them, each by a few bytes; the builders, the codecs of keys, the registry's readers and the
   Indexer read a script's hash where they read a key. The layouts keep their bytes. The hashed Schnorr key is the
   tool's owner.
3. The paper texts of 4.5; the tool's word at an order.

**After `OpWotsC` is merged, on the branch's engine** (no network): the slot tree's signer and script; the attest, the
charge and the `forfeit` with leaves; every size of 3.2 and 3.4 measured; the fork of SilverScript taught `OpWotsC` and
`OpSigHash`. Its findings on the drafted opcode go upstream while it is still a draft (a signature over data is what KPF
needs).

**After a release activates them on testnet-10:** the committee of leaves and its judge (305 to 308, 311) by a new
genesis; the tool's owner becomes the slot tree, and it offers every owner the change of 319. The library is untouched.
A run on testnet-14 before that is possible and is the founder's to decide, since KPF runs on testnet-10 alone.

**Once a freeze is announced:** 314, and every market's end date before it.

## 7. Not known

- **Whether, when and how ECC is frozen.** The fork's date is a target, read second-hand here; its activation on
  testnet-10 is `never` in the code read.
- **Whether `OpWotsC` ships as drafted**: its size, its price, its acceptance of a message a script supplies, its
  number. Whether `OpHashChain` ships.
- Every size marked (e). The attest with leaves for fifteen members: its script's bytes, its stack against 244.
- The strength of the drafted WOTS+C: this page read its code and did not judge it. The forging cost after two
  signatures is this page's own count, on random pairs, with the last digit treated as the others.
- Whether a signature hash covers enough where a script approves by presence: Kaspa's digest covers no signature script,
  so a relayer can change an operation's arguments. As built that is so too, and the outputs, which hold every state's
  hash, are signed. With the check moved to another input, an entry that asked a signature and one that asked none are
  told apart only by the outputs they write. The builder must go through every script of several entries
  (`KpfOfferPlaceBilateral`, `KpfOrderCancel`, `KpfOrderMatchBehind`, the merges and nets, `KpfResCallPayBilateral`)
  before this is built.
- Which scripts compare a reserve's owner with the key of a side it backs (319).
- Whether `KpfPriceCite` with the committee's id, and the attest writing the note, keep today's sizes (320).
- (Whether the holes of 2.3 run at the engine as they read: they do, 3.7.)
- Whether reference KCC-20 programs take scheme 3 at their owner field in the version the vault pins.
- Collisions: states and addresses are 256-bit hashes. Kaspa's own commitment moves to 384 bits against quantum
  collision search; whether any KPF object lets one party profit from a collision of a state's hash was not examined.
- How a chain split is signed: one grid time on two chains asks two prices of one leaf.

## 8. For the reviewer: places to attack first

1. An act a stranger can add to, or change in, a transaction that an owner's script approved.
2. Any payout or approval missed by the inventory; any path that ends a position with no signature and is not listed.
3. The slot tree: ways to lead a signer to one leaf twice.
4. The member's leaf: two honest signatures for one time; a price in `V` nobody sees; a charge that cannot be made.
5. 2.3 and its fix (3.7): a liar's other ways to leave no record; a record cheaper than a member.
6. The end date: who gains by it, and what a stranger holds up with it.

## The review of this paper, and what it changes (23 December 2026; one reviewer, on paper and in the sources; P1 to P15)

**Where this section and the sections above differ, this section holds.** The reviewer was given this page and the paths
of the scripts, the papers and the downloaded sources, not the author's conclusions. It ran nothing.

**Verdict.** The rule for owners (a script's hash, presence as approval) and the leaf a grid time stand. As first
written the page had closed one of four ways past the record, had a library that would have changed at the fork after
all, an age anyone could write into a judge stake, and an owner whose script could die under a living position.

| | | What was wrong | Amended |
|---|---|---|---|
| **P1** | critical | `forfeit` is not the only way to leave no record: two refuted charges, a charge of one's own kept pending, a contest of one's own with the least stake. The first fix closed the forfeit alone | 2.3 lists the four; 3.7 and 309 hang the record on the verdict and ask `atStake` of a contest. One way stays, at 90 KAS an hour (3.7) |
| **P2** | high | A record is bought by a newcomer for the least stake, over a window before it was a member | `join` fixes `first`, `charge` refuses an earlier time (3.4, 3.7) |
| **P3** | high | "The library does not change at the fork" was false: `KpfPriceWrite` and `KpfFeePay` pin the table | the note under the committee's id (320) |
| **P4** | high | A pledged stake's age, kept in its state, can be written by anyone | no pledge: a staker joins its own (311) |
| **P5** | high | A tree ends in 485 days and a Schnorr script at a wide freeze, while `h` stays | an SLH-DSA key behind the tree (303); a change of `h` (319); 4.3 and 4.5 say who is dead |
| P6 | medium | A node ahead of time burns the tree; one machine a tree | the clock held both ways; a `try` a machine (304) |
| P7 | medium | The first fix left an equivocator in the table, signing, and paid it two tenths | the rest goes to an exit (3.7) |
| P8 | medium | `sunset` in `grace`'s place: old markets hold 100, no "none", codecs refuse it; an option past its day never ends by it | 0 for none, held at the match, new codecs; anyone's priced close (312) |
| P9 | medium | A market asked for after `V` was signed asks a second signature | `V` fixed at `t0 + 20`; no second, ever (305) |
| P10 | medium | A forger replaces a post or a dispute in the mempool, not only takes its coin | said; those coins move as soon as a hash-based script is live (315) |
| P11 | medium | End dates change the product, and were not put to the founder | put to the founder (section 5) |
| P12 | low | Two token deposits hold no signature type; one of the 102 places is an input; the stayer's signature of a taking; the funder pays, not the owner | corrected (1.2, 1.3, 3.2) |
| P13 | low | A reserve owner's weak script harms its other counterparties; a hash shows no template | the order carries it (302) |
| P14 | low | Sizes: the new script's bytes unsaid; 101 bytes for a hashed key, not 137 | recomputed and explained (3.2, 3.4) |
| P15 | low | Rank 1 needed capital and 30 days; one reserve's key needs neither | re-ranked (2.1) |

**Not taken**, each checked in the source: that `KpfBackedDeposit` is reached by the legacy form alone (`reserve
deposit` of the live form is that script: `crates/kpf-cli/src/either_cmds.rs` 703-721), so the library's count stays 40;
that a transaction above 100,000 g is not relayed (v2.3.0 refuses only what passes a block's masses:
`mining/src/mempool/check_transaction_limits.rs`); that the path written out must cost more compute than `OpHashChain`
(the drafted opcode asks 800 units a step, the hash alone 64).

**What stands** (checked by the reviewer): the counts of scripts and payouts but for P12's; the arithmetic of the
forfeit; the paths of 4.2 that ask no signature; that no live script reads the terms' eighth number; the state of the
five pull requests; the lives and making times of the trees; the rows of 3.2 and 3.4 but for P14's.

**Not read again after the amendments**: 319, 320, the closes of 312 and the tree's second key are new since the review.
(3.7 was attacked, amended and built: 330 to 340.)