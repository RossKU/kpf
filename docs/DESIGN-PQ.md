# Design: what happens when a Schnorr signature can be forged (23 December 2026)

Status: a design on paper, by one protocol designer, from `main` at `ed365965` (the library of 91 names, decisions up to
265 of `docs/DESIGN-STAKE-CAP.md`). Nothing here is built, compiled or run. `docs/PRINCIPLES.md` holds over this page.
Decisions are numbered from 300, to stay clear of work that runs beside this page (the last number used in `docs/` is
265).

Marks on numbers: **(m)** measured, with its source; **(c)** computed here from measured parts; **(e)** estimated, no
script written. "Forger" means whoever can make a valid Schnorr signature of a public key without its secret, by
whatever means. "ECC" means Schnorr and ECDSA over secp256k1.

## 0. The answer first

1. **Nothing in the live design survives a forger.** 48 scripts check a Schnorr signature: 40 of the library, 7 of the
   committee's three families, and the judge. 51 scripts of the library and the same 7 pay to a bare public key (P2PK),
   in 116 places. Every key is public from its first order, stake or roll: an object's script shows only a hash at rest,
   but the transaction that made it showed the key.
2. **What breaks first.** Where forging is cheap: every owner's coins at once, with no dispute and no wait
   (`KpfBiCloseBoth` pays a position's whole pot as two signatures say). Where each key costs much work: **the committee
   first**, since its quorum (3 keys on testnet, 5 of 7, 11 of 15) reaches every position of its markets.
3. **Forged committee signatures defeat the hold and the record in both directions**: a lie stays (the forger moves the
   honest judge stake to its own side, or forfeits the members before anyone charges them), and an honest statement is
   voided (the forger charges an honest member with a price it never signed; an honest judge must refute it).
4. **Found on the way, and true today with no forging: a liar that forfeits itself leaves no record.** `forfeit` empties
   the member, or leaves a tenth that the later slash pays out as the reward, so the slash writes no `KpfStruck` and the
   frozen lie thaws after 30 days and is paid (section 2.3). By reading; not run. Decision 309 closes it.
5. **The design, one rule for owners: the library checks no signature.** An owner is the hash of a script. It approves a
   transaction by spending a coin at that script's address in it, and it is paid at that address (KCC-2's `p2sh/v1`).
   What the script asks is the owner's choice: a Schnorr key behind a hash today, a hash-based key from the fork, a KAA
   account, SPHINCS+. **This needs no fork, and after the fork the library does not change.**
6. **For members: one WOTS+C key a grid time under a Merkle root in the member's table entry.** The price signature
   stays a signature over data, checked by the table's `attest` with the drafted `OpWotsC`. This needs the fork. A
   disputed price then costs one transaction of about 14 kB at three signers and 34 kB at eleven (e), against 6.7 kB
   (m), and 0.03 to 0.07 KAS of fees. It is far above the founder's measure, and it is paid only where a statement is
   disputed.
7. **Equivocation does not replace the charge.** Two messages under one one-time key are a proof that needs no judge,
   and they simplify `forfeit`. But a lie takes one signature a liar, so the charge and the judge stay.
8. **At a freeze of every ECC signature, no open position can end, as built.** Every statement, close, withdrawal and
   price asks a signature. After this design a side ends its position by its own script; and where both sides or the
   committee are gone, **anyone** ends it at its entries from a date in the market's terms, a day later, with no
   signature.
9. **Order**: now, the library's form (owner a script hash, payouts to it, the date) with the next library, and the
   forfeit's fix with the next committee; after `OpWotsC` is in a release, the committee's hash keys.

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
`contracts/legacy/`. Every `checkSig` but one asks a 65-byte signature with `SIGHASH_ALL`, so it covers every input
and output; `KpfStake.commit` also takes `SINGLE|ANYONECANPAY`.

**A. Owners' keys** (a side of a position, an order's owner, a reserve's owner):

| Script (line of the check) | Entry | Whose key | How often | What a forger of that key gains, and how fast |
|---|---|---|---|---|
| `KpfBiCloseBoth` 77-78, `KpfBiCloseBothBehind`, `KpfBiCloseBothLegsBehind` 105-106 | `close` | A's and B's | at will | **the position's whole pot**, paid where the forger says; one transaction, no wait. A counterparty forges one key only |
| `KpfBiHandOver` 126-127, `KpfBiHandOverBehind` 219-221, `KpfBiHandOverTokenBehind` 142-143 | `handOver` | the leaver's, the newcomer's (and the stayer's, where the leaver is behind a reserve) | at will | **the side with its margin**, by one forged key where the leaver is in the position; as soon as the side's cooldown is past |
| `KpfResWithdrawBilateral` 96 | `withdraw` | the reserve's owner's | at will | the reserve less what it keeps for its legs, paid to the owner's P2PK, then taken from there; two transactions. The rest once the legs are closed by both forged keys |
| `KpfOrderPlace` 126, `KpfOrderCancel` 130, `KpfOrderMatchBehind.end` 267, `KpfOrderMatchBehindOption.end` 255 | `place`, `cancel`, `end` | the order's owner's | every order | the order's coins, by its P2PK; or an order in the owner's name at a ruinous limit, which a reserve must honour |
| `KpfOfferPlaceBilateral` 165, 210, 258, 312; `KpfOfferTakeBilateral` 165, `KpfOfferTakeBehind` 238-239 | `place`, `cancel`, `replace`, `placeMany`, `take` | the leaver's; the newcomer's | seldom | the side, offered for nothing to the forger |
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
| Every payout: 102 places in 51 library scripts, 14 in the committee's 7 (`new ScriptPubKeyP2PK`) | **yes, in clear** | yes |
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
not hold. **Where each key costs work** (a machine that takes one key at a time), the order is loss a key:

| Rank | Keys forged | Reaches | How fast | What stands in the way as built |
|---|---|---|---|---|
| 1 | a committee's quorum: 3 of 4 (testnet), 5 of 7, 11 of 15 | the other side's margin, or the reserve behind it, in every position the forger faces on the committee's markets (it faces whoever has an order on the book); an honest exit under silence refused at no cost (below) | minutes to be answered RIGHT; paid after the hold, 30 days, or at once where nobody freezes | the hold, which 2.2 passes |
| 2 | a large reserve's owner | that reserve | seconds to minutes | what its legs keep, until they are closed |
| 3 | the two keys of a position, or one by its counterparty | the pot | seconds | nothing |
| 4 | an owner's key | its orders, its P2PK coins, its side by a hand-over | seconds | a side's cooldown |
| 5 | a judge block's stakers | their stakes; every verdict | at once; coins after the unbonding | nothing |
| 6 | a member | its stake: a tenth at once, or all after its exit | at once; 2 h to 30 days | the exit time gives no defence: the key is the only owner |
| 7 | an Executor | its float | at once | nothing |

Two more effects of rank 1. **Silence stops being a way out**: any price at or after S answers a statement of no price
(`KpfBiAnswerNoPrice`), so a forger answers each with a forged note, takes half its bond, and keeps every position of a
committee that has stopped. **The committee can be taken for good**: `forfeit` empties every member in one transaction
each, paid a tenth; then whoever joins with the least total stake holds the whole table and signs with its own key.

### 2.2 The hold, the record and the charge under forged keys

The hold (decisions 200 to 216) pays nothing until the judge can speak, and reads one fact: a member was emptied by a
refuted charge. A forger makes that fact absent or present as it likes.

| What the forger wants | How | What it costs |
|---|---|---|
| **A lie paid**: no record | forfeits the members whose signatures it forged, before or after a charge (2.3) | nothing; it is paid a tenth of each unheld stake |
| the same | `commit` in the stakers' names: the honest judge stake joins YES ("the price was true"), the charge is upheld | nothing |
| the same | `unbond` in the stakers' names before the contest, which must come within an hour; a charge nobody contests lapses | nothing; the charger's bond burns |
| **An honest statement undone**: a record | signs a false price in an honest member's name for a time in the last 30 days, charges it, contests; an honest judge refutes it, since the price is false; the slash empties the member and writes the record | the charge's bond, returned; the judge stake, returned |
| **The committee emptied** | two forged prices a member, `forfeit` | nothing |

And where the honest side wins, it wins by burning an honest member: the only void of a forged lie is the record of a
member that did not lie. The forger's own bond comes back at the void. So **after forging is possible the hold is worth
nothing, and each lie it does hold costs the committee a member.** No rule on the judge's side repairs this: the judge
is asked whether the price is true, and a forged signature under a false price has only one honest answer.

### 2.3 Today, with no forging: a liar forfeits itself and no record is written

Read in `KpfCommitteeStruck.sil`; `docs/DESIGN-STAKE-CAP.md` never names `forfeit`, and no test of `auditSC_struck.rs`
does. A lying member signs a second price for any one grid time and has itself forfeited:

- **with no charge yet** (392-394): its entry becomes nothing. `charge` asks `weightOf(i) > 0` (410), so nobody can
  charge it afterwards, and only a refuted charge's slash writes a record. An unbonding stake is the same
  (`KpfExitStruck` 249-251: the exit ends with no output);
- **with a charge already on it** (395-399): a tenth stays under the hold. At the slash, `s` is that tenth, the reward
  is a tenth of the stake *as it was charged*, no more than `s`, so all of `s` where the judge's NO side brought the
  member's whole stake, as decision 208 has it. Then `burned` is nothing and the record, which asks 1 KAS of burn (458),
  is not written. Where NO was smaller, the liar forfeits again, down to 1 KAS, and no burn of 1 KAS is left.

The liar has the 13 hours of the verdict to do it in. It loses what the slash would have taken, nine tenths of its
stake, and the lie it signed thaws at 30 days and is paid. So 0.5 of STAKE-CAP ("what a lie then takes from a side that
watches: nothing") does not hold: a quorum that lies pays its stake and takes the positions, which is the ratio of
STAKE-CAP 3.1 again, 30 days later. Every signer of the first false note must forfeit; one that does not can be charged
and emptied.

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
| `checkSig(s, pubkey(key))`, `s` 65 bytes | `tx.inputs[a].scriptPubKey == P2SH(h)`, `a` the place of an input |
| `new ScriptPubKeyP2PK(pubkey(key))` | `new ScriptPubKeyP2SH(h)` |
| a token's owner: the key, scheme 0 | `h`, scheme 3 (`p2sh/v1`) |

This is KCC-2's `p2sh/v1`: "approval under this scheme MUST include a transaction input whose script public key is" the
script's address. Every owner's act already spends a coin of the owner's, for the fee or the bond; that coin now lies at
the owner's address and is the approval. One such input approves every operation of the transaction (nine orders, two
merges).

**What it buys.** The library names no signature scheme, so a new scheme, a fork, or a break of one scheme changes no
script of it. The payouts stop writing P2PK outputs, which a freeze would freeze at birth. A KAA address is a P2SH
address whose coin is spent only beside its account, so a covenant-id owner whose keys rotate is the same form, with
nothing more.

**The danger: presence is approval.** KAA's own page says of its controllers "presence is not approval": a script that
checks less than the whole transaction lets a stranger add an operation. So an owner's script must be one that (1)
nobody spends without the owner, and (2) authenticates every input and every output. Two known scripts fail: the inbox
of kaspa-ots-chain, swept by anyone beside the vault's `receive`, which is anyone's; and its KOC2 vault, whose signed
intent leaves other inputs open. The harm is the owner's own, never its counterparty's, except in acts of both, where
the counterparty's own approval still stands. The tool writes and accepts its pinned templates alone.

**What an owner may stand behind.** A close of a position of 183 bytes is 4,440 bytes and 7,740 g today, an order placed
1,859 and 5,329 (m: `docs/LIVE-60.md`, `docs/SIZE-V23.md`); each holds two Schnorr checks, the side's and the coin's:

| Owner's script | Witness of its input | A close | An order placed | Fee floor of a close | Needs |
|---|---|---|---|---|---|
| P2PK, as built | 66 | 4,440 B, 7,740 g (m) | 1,859 B | 0.0089 KAS | |
| **A Schnorr key behind its hash** | 137 (c) | 4,445 B, 6,745 g (c) | 1,864 B | 0.0089 | live |
| **A slot tree of WOTS+C** (3.3) | 2,769 (e) | 7,077 B, 9,580 g (e) | 4,496 B | 0.0142 | `OpWotsC`, `OpSigHash` |
| A KAA account, WOTS+C controller | 2,072 in three inputs (m by KAA) | about 6,670 B (c) | 4,085 B | 0.0133 | the same |
| A KAA account, SLH-DSA | 8,201 in three inputs (m by KAA) | about 12,800 B (c) | 10,210 B | 0.0256 | `OpSphincs` |
| SLH-DSA-128s behind its hash | 7,937 (c) | 12,245 B, 15,550 g (c) | 9,664 B | 0.0245 | `OpSphincs` |
| A one-time signature in script | about 9,500 a payment (its authors') | about 13,600 B (c) | 11,000 B | 0.027 | live |

The founder's measure is 1 kB fine and more than 3 kB huge. The signature alone is 1.7 kB, so no hash-based act of an
owner is fine; the slot tree or the account is the least there is. What keeps the number of owner acts low is as built:
exit notes let anyone state a close, applies and answers ask nobody, and one input approves a round's operations.

**A key behind its hash is not a defence for long.** An owner signs its order and later its close with one `h`, so the
key is public from the order on. It is a defence of coins never moved, and the step that makes the later ones free.

### 3.3 The slot tree: one key a slot of the chain's clock (decisions 303, 304)

A one-time key that signs two messages is broken: with the drafted parameters, two signatures leave a forgery about 2^66
hash trials away (2^53 to 2^76 over 40 random pairs), three about 2^41 (c, this page's own count; a quantum search needs
about the square root). A chain of rotating one-time keys (KAA's controller, a vault) burns its key at every transaction
that does not land. **KPF's transactions often do not land as first signed**: a copy of a script is spent by another
statement first (`docs/LIVE-35.md`, decision 259), a statement passes its max delay. Such an owner would be forced to
choose between a second signature under one key and a stopped chain.

So: a Merkle tree of WOTS+C keys, its leaf chosen by the time. **Leaf = 4 x (slot - first) + try**, where a slot is a
grid time of 100 DAA (10 s) and `try` is 0 to 3. The script is stateless: `OpSigHash`, `OpWotsC`, a path of 24 steps to
the root.

| | |
|---|---|
| Life | 2^24 leaves: 4 a slot for 485 days (c) |
| Making it | about 1,640 hashes a leaf; about 23 minutes on one core at the 50 ns a hash that pull request 1201's block of 219 checks implies (c) |
| Witness | 1,731 the signature, 33 the key, 816 the path with its turns, about 189 the script: 2,769 bytes (e) |
| A transaction that does not land | the next try, or the next slot, 10 s later |
| Restored from a seed, or a second machine | no old leaf is reached, because the clock has moved on. Two machines at one slot still can: the tool keeps a lock beside the key, and one machine signs for one tree |
| Approvals in parallel | yes: no object is spent but the owner's coin |

**The signer trusts its clock.** A node that shows an old DAA score would lead a restored signer back to a used leaf.
The signer keeps the last leaf it used, refuses any at or before it, and refuses a node whose score is behind the
machine's own clock by more than a minute.

The idea is not new: XMSS is a tree of one-time keys, and schemes with one key a time step are used for validators
elsewhere. The leaf rule with four tries and its script are this page's own, unreviewed by a cryptographer.

**Stateless SPHINCS+** stays for a key that signs seldom and must never keep a record: a cold owner, a KAA recovery
controller. It is no scheme for a loop, at 12 kB an act.

### 3.4 Members: a signature over data, one key a grid time (decisions 305 to 308)

**The entry of the table** stays 40 bytes, a 32-byte field and the weight. The field becomes

`m = blake2b(h + root + first)`: `h` the member's owner script (its `leave`, its payouts), `root` the Merkle root of
2^22 WOTS+C keys, `first` the grid time of the first. 2^22 grid times are 485 days; the tree takes about 6 minutes (c).

**The signature.** For the grid time `t0` the member signs once, with leaf `t0 / 100 - first`:

`blake2b("kpf-tick-2" + committee + t0 + V)`, `V` the Merkle root of its prices at `t0`, a leaf `blake2b(market +
price)`.

One key a time then serves every market of the committee. A price is shown by `V`'s path, 32 bytes for each doubling of
the markets, nothing for one market. The member keeps `V`'s prices as it keeps its signatures today and signs when a
dispute asks; the counter is searched from nothing, so the same prices give the same bytes and a second sending is no
second signature.

**The attest** checks, for each signer: the opening of `m` (h, first), the key's path at the leaf that `t0` names,
`OpWotsC` over the digest, `V`'s path; then the spread and the quorum as built. The day table is the same.

| A disputed price | Signers | The posts, each | The note's transaction | Compute | Fee floor |
|---|---|---|---|---|---|
| Schnorr, as built | 3 | 420 B (c) | 6,667 B (m: LIVE-56) | 15,437 g (m) | 0.015 KAS |
| | 11 | 420 B | 6,667 B (c: its pushes are of one width) | 23,400 g | 0.023 |
| **WOTS+C leaves, `OpHashChain` too** | 3 | 2,900 B (e) | 14,050 B (e) | 23,800 g | 0.028 |
| | 11 | 2,900 B | 34,220 B (e) | 54,500 g | 0.068 |
| the same without `OpHashChain` (22 steps written out for 15 members) | 3; 11 | 2,900 B | 17,700; 37,900 B (e) | 26,900; 56,400 g | 0.035; 0.076 |
| SLH-DSA-128s | 3; 11 | 8,400 B | 30,200; 93,800 B (e) | 42,200; 122,500 g | 0.060; 0.19 |
| A note a member, each checked in its own transaction (below) | 3; 11 | 3,400 B (e) | 8,100; 13,300 B (e) | 17,000; 26,000 g | 0.017; 0.027 |

A signer adds about 2,520 bytes (1,731 the signature, 707 the path, 84 the openings and the price) and 1,320 g beyond
its bytes. The largest is a seventh of a block's 250 kB. It is huge by the founder's measure and is accepted for what it
is: one transaction a disputed price, against a bond of 0.2 KAS at the least and a wait of 180 s (`P_PRICE`), paid by
whoever answers. A statement nobody disputes carries nothing of it.

**The other form, not chosen: a note a member.** Each member's price is an output under the committee's id, written by
its own transaction and approved by its owner script, and the attest reads the notes. The committee's scripts would then
check no signature either, the largest transaction would be 13 kB in place of 34, and it could run on live opcodes. It
is not chosen because evidence would have to be kept: a signature is a proof forever, wherever it is seen, while a note
must stand on chain for the 30 days of a charge, 1 KAS a signer a disputed time; because a member's price would wait for
a landing before the note can be written; and because it is a new object a member and a rewrite of the attest, the
charge and the exit. It is the way back if the fork brings no opcode that checks a signature over data.

**Its post.** The record carries the signature, the path and the openings, about 2,550 bytes; with a fee coin behind a
hashed Schnorr key, a post is about 2,900 bytes. The coin is small, at a fresh key each time, so a forger has seconds
and gains a fee (decision 315). At a freeze of every ECC signature the coin moves to a slot tree, and a post is about
5,500.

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
give. It becomes two steps: `pledge(dispute, side, round, anchor)`, the staker's own transaction, which writes the stake
pledged with its landing's DAA score kept (its age counts from there, where today it is read from the output), and
`deposit`, anyone's, of pledged stakes. A pledge the round has passed is taken back by its owner.

**A charge** pays its bond to `h` of whom it names. Its evidence is the leaf's signature, its path and openings: about
2,450 bytes more in a transaction of 19,838 (m).

**Executors and strangers.** Where a script lets anyone state (an exit note, a called reserve's side), it asks today the
signature of the stater it pays. It need not: a stranger's statement harms nobody by naming a payee. The approval is
asked only where the stater is one of the position's two owners, whose cooldown the statement writes. An Executor's
coins lie behind whatever script it likes; it holds small coins and signs often, so a hashed Schnorr key while ECC
stands, and the slot tree after.

### 3.7 The forfeit that hides a lie (decision 309)

In the next committee family, with Schnorr keys as with leaves:

1. `forfeit` never empties: it leaves the greater of a tenth and 1 KAS under the member's own entry, held or not, and
   burns the rest but the sender's tenth where nothing holds the stake (as built, nobody is paid where something does).
   The entry can be charged as before. The exit's `forfeit` the same.
2. `slash` that empties takes the record first: 1 KAS for `KpfStruck`, then the reward out of what is left, then the
   burn.

A member forfeited to its last KAS is then charged, contested with the judge's least stake, emptied, and its record
written. A record still costs a whole member: nine tenths went at the forfeit. The first member's weight left behind is
a tenth of what it was, or 1 KAS, and `join` takes such an entry over as it takes the lightest.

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
| Every payout (116 places) | **written to a P2PK output, frozen at birth**; nodes may refuse to relay it | the same |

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
| one side, and the committee | that side states its close, approved by its own script | the committee's, disputed as built |
| one side, no committee | that side states no price; the fallback close after Q, a day at the least | each leg's entry |
| neither side, or nobody that cares until later | **from the market's end date anyone states no price** (decision 312); the fallback close after Q; the bond back to whoever stated | each leg's entry |

**The end date.** The position's terms are ten numbers, and no live script reads the eighth, `grace` (bytes 64..72), by
a search of the sources. It becomes `sunset`, a DAA score every order of the market carries. From it a statement of no
price may name a side with no approval of that side, writes no cooldown and pays its bond back to its stater. An end
date at or after the committee's last time (below) makes the statement impossible to answer, so the position ends a day
later for certain. The payouts go to each side's `h`, whether or not its owner can still spend there; what a dead owner
is due harms nobody else, and its counterparty is paid.

Nothing here is a price: what moved since the last strike is lost to whoever gained it (K6 of `docs/DESIGN-SILENCE.md`,
the same limit). So the loops strike each position in the last days before the end date, as they mark today, and a side
that wants its price closes before it.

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
cannot be ended. Close it before either.* For the new library: *Your side is held by the script you chose. The
committee's prices are trusted until its last time. From the market's end date anyone closes the position at its
entries, a day later, with no signature.*

## 5. Decisions

| | The question | Decided |
|---|---|---|
| 300 | What is an owner? | **The hash of a script.** It approves by an input at that script's address in the transaction. No script of the library checks a signature (40 scripts) |
| 301 | Where is an owner paid? | **At that address**, P2SH, in every payout (51 scripts, 102 places; the committee's 14); tokens under scheme 3 |
| 302 | Which scripts may an owner stand behind? | One nobody spends without the owner and that authenticates every input and output. **The tool writes and accepts its pinned templates alone**, and says the rule for any other |
| 303 | Which does the tool offer? | Until the fork, a Schnorr key behind its hash. From it, **the slot tree, with no Schnorr branch**: a branch whose key is public after one order adds only the forger's way in. A KAA account and SLH-DSA by choice, for keys that sign seldom |
| 304 | How is a one-time key never used twice? | **The leaf is the time's**: four tries a grid time, 2^24 leaves, 485 days; the last leaf used kept and none at or before it taken; one machine a tree |
| 305 | What does a member's entry hold? | `blake2b(h + root + first)`: its owner script, the root of 2^22 keys, the first grid time. **One leaf a grid time, over the root of all its prices of that time** |
| 306 | Where is a member's signature checked? | **In the attest, over data, by `OpWotsC`**; one transaction a disputed price, about 14 kB at three signers and 34 kB at eleven, accepted because only a dispute asks for it. The note a member is the way back if no opcode checks data |
| 307 | How does a member change its tree? | **It leaves and joins**, so that its old signatures stay chargeable. No entry replaces a root |
| 308 | Does equivocation replace the charge? | **No.** `forfeit` takes two message hashes under one leaf, or two prices of one market under one signature; the charge, the judge and the record stay |
| 309 | A liar that forfeits itself | **`forfeit` never empties** (a tenth, 1 KAS at the least, stays chargeable), **and a slash that empties writes the record before it pays a reward**. In the next committee family, before the fork |
| 310 | When does a committee end? | **At `lastDaa`, of its genesis**; no table of a later time. The tool's default for a Schnorr committee: 180 days (155,520,000 DAA); for one of leaves, the life of a tree, 485 days, renewed by a new committee |
| 311 | The judge | Its owners by script; **`commit` becomes `pledge`, the staker's own, and `deposit`, anyone's**; the landing's score kept in the state for the age |
| 312 | How does a position end with no signature by anyone? | **From `sunset`, in the place of the terms' `grace`, anyone states no price**; the fallback close at the entries after Q. The tool writes the committee's last time there |
| 313 | Does a stranger's statement ask an approval? | **No**: only a stater that is one of the position's two owners |
| 314 | The present libraries and committees | **Ended, not migrated.** No new order once the new library stands |
| 315 | What pays for a post? | A small coin behind a fresh hashed Schnorr key each time, while ECC stands; a slot tree after |
| 316 | When does a script name a `pq` opcode? | **Not before a release holds it.** The opcodes' numbers collide between open pull requests |
| 317 | What is said to participants? | 4.5, in the README and by the tool before an order is signed |

## 6. The order of work

**Now, with no fork:**

1. **309**, alone, first: it is a hole of today. A test at the engine that shows it on `KpfCommitteeStruck` and
   `KpfExitStruck` as built, then the fix in the next committee family, with 310 in the same family.
2. **300 to 302, 312, 313** with the next genesis of a library, not one of its own: every script with a signature or a
   payout changes, 40 and 51 of them, each by a few bytes; the builders, the codecs of keys, the registry's readers and
   the Indexer read a script's hash where they read a key. The layouts keep their bytes. The hashed Schnorr key is the
   tool's owner.
3. The paper texts of 4.5; the tool's word at an order.

**After `OpWotsC` is merged, on the branch's engine** (no network): the slot tree's signer and script; the attest, the
charge and the `forfeit` with leaves; every size of 3.2 and 3.4 measured; the fork of SilverScript taught `OpWotsC` and
`OpSigHash`. Its findings on the drafted opcode go upstream while it is still a draft (a signature over data is what KPF
needs).

**After a release activates them on testnet-10:** the committee of leaves and its judge (305 to 308, 311) by a new
genesis; the tool's owner becomes the slot tree. The library is untouched. A run on testnet-14 before that is possible
and is the founder's to decide, since KPF runs on testnet-10 alone.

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
- Whether some reader outside the scripts uses the terms' eighth number.
- Whether reference KCC-20 programs take scheme 3 at their owner field in the version the vault pins.
- Collisions: states and addresses are 256-bit hashes. Kaspa's own commitment moves to 384 bits against quantum
  collision search; whether any KPF object lets one party profit from a collision of a state's hash was not examined.
- How a chain split is signed: one grid time on two chains asks two prices of one leaf.

## 8. For the reviewer: places to attack first

1. An act a stranger can add to, or change in, a transaction that an owner's script approved.
2. Any payout or approval missed by the inventory; any path that ends a position with no signature and is not listed.
3. The slot tree: ways to lead a signer to one leaf twice.
4. The member's leaf: two honest signatures for one time; a price in `V` nobody sees; a charge that cannot be made.
5. 2.3 and its fix: a liar's other ways to leave no record; a record cheaper than a member.
6. The end date: who gains by it, and what a stranger holds up with it.
