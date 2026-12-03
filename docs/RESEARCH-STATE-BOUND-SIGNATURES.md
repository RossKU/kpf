# State-bound signatures: kaspa-ots-chain's KOC2 vault, judged against a bilateral statement

Source read: github.com/michaelsutton/kaspa-ots-chain, branch `master`, commit `1ceab42` (3 Dec 2026), cloned
read-only beside this repository. Every file under `contracts/`, `docs/` and the README was read in
full; of `src/`: `advanced.rs`, `advanced_genesis.rs`, `bin/receive-vault.rs` (180-439), `bin/receive_vault/tests.rs`,
`bin/chain-wallet.rs` (230-386). Pages the repo links, read through WebFetch (summarised, not verbatim): KCC-20
`borrowed-receive-authorization.md`, KIP-20 (`kip-0020.md`). Local: the files named in the brief, plus
`docs/spec/forms.md`, `docs/DESIGN-COMMITTEE.md` 40-71, the vendored compiler, and the rusty-kaspa checkout in the
local cargo cache (`~/.cargo/git/checkouts/rusty-kaspa-410e06d1fde91a92/01b532e`). Nothing was built or run.

"S:" = read in the source. "L:" = read in the local repository. "I:" = my inference.

## 1. What is signed (S)

KOC2 `pay` (`contracts/receive_vault.ag` 77-80; generated `contracts/generated/receive/Vault.sil` 139-140; the
wallet's twin `src/advanced.rs` 58-68; spec `docs/receive-vault.md` 67-77):

```
intent = "KOC2/pay" || id(32) || guard(32) || previous(32) || min_receive LE8 || amount LE8
         || allowance LE8 || mode U8 || destination
digest = BLAKE3("KOC2/msg" || salt32 || intent)
```

| Field | Where the script gets it | Role |
|---|---|---|
| `id` | `OpInputCovenantId(i)` of the vault's own input (77, 38) | the stable identity (KIP-20 covenant id) |
| `guard` | the vault's state | the current key commitment = the nonce |
| `previous` | entry argument; installed as next guard (85) | next key; `require(previous != guard)` (43) |
| `min_receive` | state | the receive policy |
| `amount` | introspected per mode: Direct = value of output `OpAuthOutputIdx(i,0)+1`, whose SPK must equal `destination` (55-59); Receipt = value of the 2nd authorized output (50); Credit = net increase of input `i+1`'s one continuation (61-72) | exact payment |
| `allowance` | argument; held by `self.value - next.value - amount == allowance` (76) | exact extra debit; "an assembler controls where that surplus goes" (`receive-vault.md` 61) |
| `mode`, `destination` | arguments | versioned payee SPK, or the receiver's covenant id |

Absent on purpose (`receive-vault.md` 79): the outpoint, the observed balance, the sponsor, the fee, other inputs
and outputs. KOC1 (`chain_vault.ag` 26-30, `docs/spend.md` 9-17) did sign the outpoint, the input value and both
output values, and pinned one input and two outputs (13-14); KOC2 dropped all of that.

Verification: `recover_key(digest, proof)` (`contracts/ots.ag` 34-61: digit sum 480, 480 chain hashes, one flat
endpoint hash) gives `pk`; then `BLAKE3("KOC1/link" || previous || pk) == guard`, or with a zero predecessor for the
terminal rollover key (82-84). No `OpCheckSig` anywhere: "P2SH signature-op count 0" (`docs/measurements.md` 17).
`native_spend` (14-22) pins what the witness does not cover: tx version 1, lock time 0, own sequence 0, native
subnet, gas 0, empty payload, nonzero own covenant id.

## 2. What is not signed, and why that is safe (S)

| Threat | What stops it in KOC2 |
|---|---|
| Vault at another outpoint / balance after a deposit | intended: the same witness is reassembled on the successor (`README.md` 29; test `pending_credit_follows_the_recipient_across_an_owner_key_rotation`, `tests.rs` 86-142, and rebase-after-receive vs reject-after-rotation, 354-365). Change is `live value - amount - allowance`, so any deposit stays in the vault |
| Sponsor adds inputs / raises the fee | intended: test `sponsor_can_double_the_actual_fee_with_the_identical_vault_witness` (`tests.rs` 40-84): fee 0.5 -> 1 KAS, vault witness byte-identical, the sponsor re-signs only its own input |
| (a) Replay after the state returns | each `pay` installs `previous` as the guard; the guard is a hash chain consumed in reverse, never repeating. `receive` keeps the guard (`become next <- self`). The only "return" is an operator reinstalling a used guard, which the docs name as the danger: it "makes its previously published payment authorization valid again" (`receive-vault.md` 89; `receive-wallet.md` 45). Enforced only by the wallet journal (`chain-wallet.rs` 239-256, 322-386) |
| (b) One signature, two transactions | all economic terms are in the intent; every assembly of it spends the one live vault UTXO; after one confirms the guard has moved. The lineage has one Vault per id: genesis verified (`advanced_genesis.rs` 26-77), `receive` and `pay` each emit exactly one Vault (`receive-vault.md` 83-87) |
| (c) Sponsor alters the payment's outputs | payee output fixed by position (continuation index + 1) and exact SPK and value; continuation script fixed by `validateOutputState` (`Vault.sil` 145-147); exact debit equation (138). The sponsor controls only its own outputs and the signed allowance |
| (d) Third party spends the vault first | only `receive` is open to anyone; it needs a net increase of at least `min_receive` that stays the owner's (`receive_vault.ag` 25-31). "puts a real KAS cost on outpoint churn" (`receive-vault.md` 91; the KCC-20 page names the same churn attack and the same threshold remedy). The intent survives, so churn costs the griefer and only forces reassembly |

## 3. The stable id and the inbox (S)

- KIP-20 (WebFetch summary): id = BLAKE2b("CovenantID", authorizing input's previous outpoint, the ordered bound
  genesis outputs). An output whose authorizing input already carries the id is a continuation and inherits it with
  no hash check. `advanced_genesis.rs` 56-72 recomputes it and requires exactly one bound output with the trusted
  script and state; a copy with the same public guard gets another id (test 140-144), so users must pin the id.
- Kept across rotations because every spend emits one continuation under the id: `receive` (one authorized
  output, identical SPK: `Vault.sil` 86-94), `pay` (one Vault with the new guard, plus optionally a typed Receipt
  that may never continue: `receive_vault.ag` 90-105).
- Indirect inbox (`contracts/deposit_inbox.ag` 3-21, 102 bytes): an ordinary P2SH whose only parameter is the
  vault id. `sweep()`: the inbox is unbound input 0 (one inbox per sweep), input 1 carries the id, authorizes one
  output with input 1's exact SPK, and gains at least the inbox's value. The vault's own `receive` runs on input 1.
  No owner signature; it cannot hurt the owner because guard and policy are unchanged and value only rises
  (`docs/deposit-inbox.md` 27-47). Its address survives key rotation because it hashes only the id.

## 4. Sizes and features (S)

| Measured offline in rusty-kaspa's VM | bytes | per empty block |
|---|---:|---:|
| KOC2 Vault redeem script | 7,073 | |
| Pay to ordinary SPK, self-paid | 9,530 (compute 12,060, transient 38,120, storage 1,011) | 26 |
| Same, separate sponsor | 9,698 | 25 |
| Vault credits vault, sponsored | 16,864 | 14 |
| Inbox sweep (inbox script 102 B, 631 units) | 7,651 | 32 |
| KOC1 input script / units | 8,711 / 178,511 | 27 |

(`receive-vault.md` 97-112; `deposit-inbox.md` 51-59; `measurements.md` 5-20.) Witness 2,080 B + 32 B link.
Features: v1 transactions, KIP-20 covenant ids, KIP-17 introspection, `blake3`, all from the Toccata activation,
"June 30, 2026" (`docs/cryptography.md` 149). Nothing proposed is required; hand assembly is only a bound
(`measurements.md` 31-35). No node submission was done (`measurements.md` 46).

## 5. What its own notes call unproven or dangerous (S)

- Experimental; scripts, compiled behaviour and wallet one-time enforcement need independent audit (`README.md` 5;
  `receive-vault.md` 121; `cryptography.md` 3 "a full human cryptographic review is still pending", 114).
- A second signature under one key leaks chain positions; the journal assumes one file, OS locks, durable writes,
  no snapshot or clone (`wallet.md` 50-56; `cryptography.md` 112, 124).
- Publication is irreversible: no cancel, no skip branch; an unusable signed payment can strand the vault
  (`wallet.md` 54-56; `docs/spend.md` 33; `receive-wallet.md` 53).
- A reinstalled guard revives old intents (above). Cross-network fork replay is out of scope (`receive-vault.md` 79).
- A credit below the receiver's minimum can never settle and cannot be re-signed (`receive-vault.md` 52).
- Contention on one recipient outpoint serialises (`receive-vault.md` 91).

## 6. The local problem, as the code stands (L)

- Every object is `KpfObject(LIB, stateHash)` (`contracts/KpfObject.sil` 22-51), spent by naming (`go(l,k)`), no
  signature. Positions, notes and anchors all sit under the **registry's** covenant id: `KpfBiMerge.sil` 124-129
  ("the two are under one id"), `KpfOfferTakeBilateral.sil` 126-127, `forms.md` 162-169. There is no per-position id.
- `KpfBiState.state` (`contracts/KpfBiState.sil` 119-265): the stater signs SIGHASH_ALL in the **copy's** input
  (148-152). Kinds 2 to 4; `t0` on the 100-DAA grid (142-146); stater key and `t0 >= side time` (183-184); `held =
  tx.inputs[j].value` (199); bond from the lesser margin and the counter margin (220-226); the stater's side time
  written `t0 + 2(maxDelay + 2 dispute) + 1` (228-233); kind 2 outputs **computed** from the live margins and the
  last row (242-256); kinds 3 and 4 outputs **stated**, checked only at the end (257-259, `forms.md` 222-224).
- Moves on the position without the side's signature: `KpfBiDeposit` (anyone, +delta >= 0.2 KAS to either margin,
  rate-limited by the position cooldown to one per max delay: `KpfBiDeposit.sil` 66-114, 95-104); `KpfBiMerge` and
  `KpfBiNet` by nobody where both side times are even (`KpfBiMerge.sil` 208-251; `KpfBiNet.sil` 11-12); the other
  side's hand-over or taking (`KpfBiHandOver.sil` 111-128; `KpfOfferTakeBilateral.sil` 153-177); the other side's
  statement.
- Precedent: the offer note is already bound to a hash of the position with both margins, the position cooldown and
  the other side's time zeroed (`KpfOfferTakeBilateral.sil` 129-130). T34-2 (`docs/DESIGN-STEP3-OFFERED.md` 786,
  794-807): two re-strikes return every bound byte and the dead note is taken again. Q5 (610): the stayer kills any
  note for about 0.02 KAS by a re-strike. Q7 (612): a bound floor on a margin that can fall made a note untakable.
- `docs/LIVE-35.md` 36-43: a right close paid 100 sompi/gram, landed 802 DAA late, lost its bond; 44-50: one copy of
  a script is held for as long as its last spender waits (another statement spending the copy first).
- Sighash (rusty-kaspa `consensus/core/src/hashing/sighash.rs` 245-280): every mode commits to the signing input's
  own outpoint, script and amount (264-266) and to the lock time (274); ALL also to every input's outpoint (140-153)
  and every output (212-220). Finality (`tx_validation_in_header_context.rs` 61-82): a future lock time is ignored
  when every input's sequence is `u64::MAX`.

## 7. Judgement

### A. What transfers

| Part of KOC2 | Verdict | Why (I) |
|---|---|---|
| Message binding: identity + nonce + exact economics, everything else rebuilt by introspection | **transfers, changed** | the core idea; see B for the fields |
| Exact-debit "allowance" + sponsor rule (anyone adds inputs/outputs, pays fee, signer re-signs nothing) | **transfers** | a carrier funds and bumps the fee; the signer's own coin limits what the carrier can take |
| Pinning the fields the signature no longer covers (`native_spend`) | **transfers, changed** | pin lock time >= `t0` and own sequence 0: with SIGHASH gone, a carrier sets them, and sequence `u64::MAX` would void the lock time |
| Constant-sum Winternitz OTS, BLAKE3 chains, 2,080 B witness | **does not apply** | post-quantum only; the rest of the protocol is Schnorr; a side states many times; 7 kB of script against a 64-byte `checkMsgSig` |
| Guard hash chain as the nonce | **does not apply as is** | one-time keys; a per-side nonce is needed, but cheaper ones exist (B) |
| Per-object covenant id kept across spends | **does not transfer** | a position's authenticity is "under the registry's id, written by the library" (`KpfObject.sil` 3-10). A per-position genesis id is creatable by anyone with any script, so it would lose that proof |
| Indirect inbox | **does not apply** | needs the stable per-object id; deposits already need no signature |

### B. The smallest sound "statement intent" (I)

What the local position lacks: (1) a per-position id (all share the registry's id; two positions of the same keys,
terms and fills have byte-equal fixed parts, since a match's leg carries no match time: `forms.md` 127-129, 158);
(2) a nonce for an intent that never landed (the side time stops a second use only after a first use);
(3) relative outputs for kinds 3 and 4.

The rule taken from KOC2: bind **exactly** what only the signer may change; bind nothing, or a **lower bound**,
for what unconsented moves only raise in the signer's favour; recompute the rest from the live state; and use a
value that never recurs as the nonce. T34-2 is what happens when the bound value can recur.

| Unconsented move | Effect on bytes | Kind 2 (withdrawal) | Kind 3 (liquidation) | Kind 4 (close) |
|---|---|---|---|---|
| deposit | one margin up, position cooldown | survive (outputs are computed, 242-256; floor only easier) | must die if on the liquidated side (its top-up), may survive on the liquidator's side only with relative outputs | survives only with relative outputs |
| merge / net by nobody | legs, sums, counter margins, count | die (rows cite the legs) | die | die |
| other side's hand-over / taking | its key and side time (+delta) | die (bind both keys) | die | die |
| other side's statement and its end | other side's time | die (bind both side times) | die | die |

Proposed message, verified with `checkMsgSig` (data signature, `OpCheckSigFromStack`) in the `KpfBiState` input:

```
D = blake2b( "kpf-bi-intent-1"
           + OpInputCovenantId(self)          library id (32): the version
           + OpInputCovenantId(j)             registry id (32): the family
           + hPos                             32: blake2b(push(fixed) + mv with A margin, B margin and
                                                  position cooldown zeroed); keys, periods, counter margins,
                                                  prices promised, count and BOTH side times stay bound
           + kind(8) + t0(8) + blake2b(said)(32)
           + outsSpec(32)                     0 for kind 2 (computed); blake2b(outs) for 3/4 until they are computed
           + mBound(8)                        kind 3: the liquidated side's margin exactly; else 0
           + bondCoin txid(32) + index(8) )   the stater's own coin: the nonce and the cancel handle
```

Script checks (replacing 148-152): `checkMsgSig(ds, D, pubkey(stater))`; `OpOutpointTxId(b)`/`OpOutpointIndex(b)`
equal the named coin; `OpTxLockTime() >= t0` and `OpTxInputSeq(self) == 0`; for kind 3 `mv[liquidated margin] ==
mBound`; for kinds 3/4 with bound outputs, `mv` margins equal those zeroed in `hPos` (so deposits kill them, as
today). The bond coin is a plain P2PK of the stater, spent `SINGLE|ANYONECANPAY` to its own change output at the same
index (the mode the legacy `KpfStake.sil` 294-300 already used, experiment Z13): coin minus change is the bond plus a
tip, the carrier adds the fee. Why this stops the four threats:

- (a) replay after a return: the coin is spent once, globally; besides, a landed intent writes the side time past
  `t0` (233) and every end that gives the position back keeps it (`forms.md` 96-101), and 184 refuses `t0` below it.
- (b) one intent, two transactions: only one can spend the coin; twin positions with byte-equal bound fields are
  economically identical, so the carrier's choice among them cannot change the verdict or the payouts (I, unproven).
- (c) a carrier changing what the signer gets: the statement output is fixed by `becomes` (99-106) and the copy by
  `goesOn`; the signer's surplus beyond the bond is the only thing the carrier controls, as KOC2's allowance.
- (d) the counterparty spending first: a deposit no longer kills a withdrawal; and, the larger gain, the stater's
  signature no longer binds the **copy's** outpoint (sighash.rs 264), so any free copy of `KpfBiState` serves (LIVE-35
  note 2). Merges, nets and the other side's acts still kill it, deliberately.

Without a nonce coin (the pure KOC2 shape), an unlanded intent stays live until its side time moves, so a carrier
could land it after `t0 + max delay` and void it: the stater loses a tenth or half of its bond and the ender and
the other side each gain a twentieth (`forms.md` 52-62). KOC2 has no time and no cancel, so it never meets this.

The 15 signature operations per input (`DESIGN-COMMITTEE.md` 68-70) are no constraint: one data signature in the
copy's input (as one `checkSig` today), one in the coin's, one in the carrier's.

### C. Costs and new attacks (I, estimates: nothing compiled)

| Item | Today | With the intent |
|---|---:|---:|
| `KpfBiState` script (`artifacts/bilateral/manifest.json` 63) | 1,919 B | ~2,070-2,170 B kind-2 path (+150-250: hPos zeroing like `KpfOfferTakeBilateral` 129, the message, two outpoint reads, three pins, minus the sighash checks); +200-400 more to compute kinds 3/4 outputs |
| Statement transaction (LIVE-35: 3,486-3,752 B) | ~3.5 kB | ~3.85-4.0 kB (+script growth, +1 carrier input and change ~150-200 B, +~40 B of arguments) |
| Signature check cost | `checkSig` | `checkMsgSig`, ~100,000 script units (Z1, `DESIGN-COMMITTEE.md` 67) |
| Extra transactions | 0 | 0 if the stater keeps a coin of about the bond; a cancel is one small self-send |

New attacks:

1. **Timing by the carrier.** Inside `[t0, t0 + max delay]` the price is fixed by `t0`, so timing changes nothing;
   after it, a carrier can land late on purpose and be paid for it (above). Defence: the tool spends the coin back
   to itself when the window closes, and hands the intent to several carriers or carries it itself. A race remains
   between that cancel and a late landing, the same exposure as a late own landing today (LIVE-35 note 1).
2. **Stale intent after a victim's top-up.** Prevented by `mBound` for kind 3; for kinds 3/4 with stated outputs,
   by binding both margins. If outputs were left unbound under deposits, a carried stale close would be wrong and
   lose its bond: the reason kinds 3/4 gain nothing until their outputs are computed in the script.
3. **Counterparty as carrier at the worst moment.** Bounded by the above: it cannot change the price, the outputs
   or the position; it can only withhold (defeated by self-carry) or land late (defended by the cancel).
4. **Griefing by bound fields (Q5's shape).** The counterparty still kills any intent with a merge or a hand-over
   of its own side; that is today's exposure, not a new one.

### D. Compiler and opcodes (L)

`vendor/kob/vendor/silverscript/silverscript-lang/src/compiler/compile/expression/builtin.rs`: `checkMsgSig` ->
`OpCheckSigFromStack` (38), `blake3` (33), and as opcode builtins `OpOutpointTxId`, `OpOutpointIndex`,
`OpTxLockTime`, `OpTxInputSeq`, `OpTxInputDaaScore`, `OpInputCovenantId`, `OpOutputCovenantId`,
`OpAuthOutputCount`, `OpAuthOutputIdx`, `OpCovInputCount/Idx`, `OpCovOutputCount/Idx`, `OpTxSubnetId`, `OpTxGas`,
`OpTxPayloadLen` (51-77). Already in local scripts: `checkMsgSig` (`committee/KpfCommittee.sil` 428-454,
`KpfEpochTable.sil` 94, `KpfExit.sil` 233-255), `OpInputCovenantId`, `OpCov*`, `OpTxInputScriptSigSubstr/Len`
(`KpfObject.sil` 39-45), `OpTxInputDaaScore` (`KpfBiMerge.sil` 235). Everything KOC2 uses is available; Argent's
`become`/`emits` are written by hand here (`becomes`, `KpfBiState.sil` 99-106). No SIGHASH mode can replace the
data signature: every mode binds the copy's outpoint and amount.

### E. Verdict

- Usable as is: **no.**
- Usable in part: the **message-binding rule** (exact for the signer's own fields, lower bounds for fields others
  only raise, nonce that never recurs, all else rebuilt) and the **sponsor/allowance rule**. In practice this
  protects only a **withdrawal** (kind 2) against deposits; for liquidation and close it protects only against copy
  contention and fee bumps, unless their outputs are computed in `KpfBiState`.
- Not usable: the **one-time signature** (post-quantum, irrelevant here), the **guard chain** (one-time keys) and the
  **stable per-object covenant id and inbox** (they conflict with authenticating positions by the registry's id).
  The local design also needs what KOC2 lacks, a **cancel** (the stater's own coin), because a statement has a
  deadline and a late landing costs a bond.

## 8. Not read or not verified

- The KCC-20 and KIP-20 pages were read through a summarising fetch, not verbatim; KIP-17 and Argent's
  `icc-semantics.md`, which the source also links, were not read.
- The source's numbers are its own offline VM runs; none was reproduced here.
- Every local byte, mass and unit figure in 7C is an estimate; no script was compiled or run, and the twin-position
  argument in 7B(b) is unproven.
- The rusty-kaspa checkout read (`01b532e`) is the one in the local cargo cache, not necessarily the testnet node's.
