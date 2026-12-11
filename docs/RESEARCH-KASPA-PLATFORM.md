# Research: what the Kaspa platform offers for a shared collateral pool (7 December 2026)

Status: research. No script, no command, no test. Facts are from the sources linked in each row. Where a line is my own
reading of a source, it says "my reading". Nothing here changes a decision of another document.

The question: what can hold one collateral pool (a "reserve") that many counterparties have claims on, and keep it safe?
This paper lists what Kaspa offers now and soon. It ends with what that allows for a pool.

## 0. How to read the status words

| Word | Means |
|---|---|
| **Live (mainnet)** | active on mainnet since the Toccata hard fork, 30 June 2026, at DAA score 474,165,565 |
| **Live (testnet)** | runs on a testnet only |
| **Merged, not active** | in the code, not switched on |
| **Proposed** | a draft KIP, an open pull request, or a forum post |
| **Research** | a paper or a direction with no code that a pool could use |

The Toccata fork is live. The release notes set the activation at DAA score 474,165,565 on about 30 June 2026
([v2.0.0 notes][rk-rel-200]). The Kaspa documentation says the features are active on mainnet at that score
([programmability][doc-prog]). KIPs 16, 17, 20 and 21 were marked Active on 15 July 2026 ([KIPs pull request 45][kip-pr45]).
I found nothing that is merged and waiting for activation and that matters to a pool. The one planned fork item for
scripts that I found is flexible native STARK verification, "planned for a future hard fork" ([inline ZK][doc-zk]).
Other future forks in the news (DAGKnight, more blocks per second) are covered in 1.5 and 3.3.

The code facts below are read from rusty-kaspa v2.1.0 (commit 01b532e, 22 September 2026, the tag of the
[v2.1.0 release][rk-rel-210]). The master branch of 29 November 2026 has the same ZK prices ([tags.rs on master][rk-zk-tags-master]).

## 1. Covenants, introspection, limits and prices

### 1.1 What exists

| Item | What it is | Status | Source |
|---|---|---|---|
| Covenant id | An optional 32-byte id on a UTXO. Consensus tracks it, so lineage needs no parent transaction as witness. Needs transaction version 1. | Live (mainnet) | [KIP-20][kip-20], [constants][rk-consts] |
| Output binding | An output may carry `authorizing_input` (u16) and `covenant_id`. A *continuation* output has an authorizing input that already holds the same id. A *genesis* output must carry the hash of its outpoint and authorized outputs (BLAKE2b-256, tag "CovenantID"). | Live (mainnet) | [KIP-20][kip-20] |
| Covenant opcodes | `OpInputCovenantId` 0xcf, `OpOutputCovenantId` 0xd5, `OpOutputAuthorizingInput` 0xd6, `OpAuthOutputCount` 0xcb, `OpAuthOutputIdx` 0xcc, `OpCovInputCount` 0xd0, `OpCovInputIdx` 0xd1, `OpCovOutputCount` 0xd2, `OpCovOutputIdx` 0xd3. | Live (mainnet) | [KIP-20][kip-20], [opcodes][rk-ops] |
| Introspection opcodes | Transaction: version, lock time, subnetwork id, gas, payload (substring and length), input and output count, this input's index. Per input: outpoint tx id and index, signature script (length, substring), sequence, DAA score of the creating block, coinbase flag, amount, script public key (whole, length, substring). Per output: amount, script public key (whole, length, substring). | Live (mainnet) | [KIP-17][kip-17], [opcodes][rk-ops] |
| Byte and number opcodes | `OpCat`, `OpSubstr`, `OpInvert`, `OpAnd`, `OpOr`, `OpXor`, `OpMul`, `OpDiv`, `OpMod`, `OpNum2Bin`, `OpBin2Num`. Numbers stay in 8 bytes. There is no big integer. `OpLeft`, `OpRight`, `OpLShift`, `OpRShift` stay disabled. | Live (mainnet) | [KIP-17][kip-17] |
| Hash opcodes | `OpBlake2b`, `OpBlake2bWithKey`, `OpBlake3`, `OpBlake3WithKey`, `OpSHA256`. | Live (mainnet) | [KIP-17][kip-17], [opcodes][rk-ops] |
| Sequencing commitment | `OpChainblockSeqCommit` 0xd4 pushes the sequencing commitment of a chain block given by hash. | Live (mainnet) | [KIP-21][kip-21], [opcodes][rk-ops] |
| Transaction version 1 | Each input has a `compute_budget` (u16) in place of the sig-op count. Outputs may carry the covenant binding. User lanes and gas are allowed. | Live (mainnet); the KIP text is still a draft | [docs, transaction v1][doc-tx1], [KIP-24 draft][kip-pr41] |
| State carrier | State lives in the redeem script of a P2SH output. The output holds only `OP_BLAKE2B <32-byte hash> OP_EQUAL`, 35 bytes. A spend reveals the whole script and its state. | Convention (KCC-1, Final); works on mainnet | [KCC-1][kcc-1], [docs, covenant state][doc-state] |

The pre-Toccata limits were 520 bytes per element, 10,000 bytes per script and 201 operations ([KIP-17][kip-17]).

### 1.2 Limits in force

| Limit | Value | Source |
|---|---|---|
| Stack (data stack plus alt stack together) | 244 items | [lib.rs][rk-lib] |
| Script size, element size, operations per script | 1,000,000 bytes, 1,000,000 bytes, 1,000,000 | [lib.rs][rk-lib], [KIP-17][kip-17] |
| Signature script per input | 250,000 bytes | [params.rs][rk-params] |
| Script public key per output | 10,000 bytes | [params.rs][rk-params] |
| Inputs and outputs per transaction | 1,000 and 1,000 | [params.rs][rk-params] |
| Block mass limits (all networks in the code) | compute 500,000; storage 500,000; transient 1,000,000 | [params.rs][rk-params] |
| Transaction mass limits | Each dimension may not exceed the block limit. This is the mempool rule. A larger transaction fits no block. | [mempool limits][rk-mp-limits] |
| Transient mass | 4 per serialized byte. So a transaction is at most 250,000 bytes. | [constants][rk-consts], [docs, payload][doc-payload] |
| Lanes (KIP-21) | at most 50 distinct non-coinbase lanes per block; at most 1,000,000,000 gas per lane | [KIP-21][kip-21], [constants][rk-cconsts] |
| Finality window for `OpChainblockSeqCommit` | about 12 hours; mainnet finality is 43,200 s | [accessor spec][kip-21-acc], [constants][rk-cconsts] |

The 1,000,000-byte script ceilings are never reached. The transient limit stops a transaction at 250,000 bytes
first ([KIP-17][kip-17]). A covenant with its state and code in one redeem script must fit in that 250,000 bytes
together with the rest of the transaction (my reading).

### 1.3 Mass and prices

| Price | Value | Source |
|---|---|---|
| Compute mass per transaction byte | 1 gram | [params.rs][rk-params], [mass][rk-mass] |
| Compute mass per output script byte | 10 grams (plus 2 bytes of script version) | [params.rs][rk-params], [mass][rk-mass] |
| Compute mass of script, version 1 | 100 grams per unit of `compute_budget` (= 10,000 script units) | [units][rk-units], [mass][rk-mass] |
| Compute mass of script, version 0 | 1,000 grams per signature operation | [params.rs][rk-params], [units][rk-units] |
| Script unit | 100 script units = 1 gram. Each input gets 9,999 free script units. | [units][rk-units], [docs, pricing][doc-price] |
| Pushed stack byte | 1 script unit | [meter][rk-meter], [docs, pricing][doc-price] |
| Hash | SHA-256 1, Blake3 1, Blake2b 2 script units per byte | [opcodes][rk-ops] |
| Signature check (Schnorr or ECDSA, also `OpCheckSigFromStack`) | 100,000 script units = 1,000 grams per attempt | [docs, pricing][doc-price], [KIP-25 draft][kip-pr42] |
| Spent script public key above 35 bytes | 100 script units per extra byte | [docs, pricing][doc-price] |
| Transient mass | 4 per byte | [constants][rk-consts] |
| Storage mass (KIP-9) | about C / v per output of v sompi, minus a term for the inputs, with C = 10^12. A 1 KAS output adds about 10,000. A 0.2 KAS output adds about 50,000. | [params.rs][rk-params], [mass][rk-mass], [KIP-9][kip-9] |
| Covenant output, storage mass | counts 32 more bytes than a plain output | [KIP-20][kip-20], [mass][rk-mass] |
| Minimum relay fee (node policy, not consensus) | 100 sompi times the larger of compute grams and 2 times the transaction bytes | [Toccata guide][rk-guide] |

KIP-25 (compute budget and script pricing) is still a draft. The same numbers are in the code and in the
documentation, so they are live ([KIP-25 draft][kip-pr42], [docs, pricing][doc-price]).

### 1.4 What a script can read, and what it cannot

A script can read:

- Everything about the transaction that spends it, for every input and every output (the table in 1.1).
- The covenant id of every input, and the binding of every output. Genesis outputs are read with `OpOutputCovenantId`
  and `OpOutputAuthorizingInput` ([KIP-20][kip-20]).
- An output that is being *created* by the same transaction. It does not need to be spent to be read. It does not exist
  yet outside the transaction ([KIP-17][kip-17]).
- The state of a co-spent covenant, by decoding its redeem script from the signature script, with the template hash
  pinned ([docs, composability][doc-icc]).
- The sequencing commitment of one chain block in the last 12 hours ([accessor spec][kip-21-acc]).

A script cannot:

- Read a UTXO that is not an input of its own transaction. Every introspection opcode takes an index into the inputs
  or outputs of the spending transaction (my reading of [the opcode source][rk-ops]). I found no reference-input or
  read-only-input opcode, and no KIP or open rusty-kaspa pull request for one (section 5). One forum issue asks about
  the gap ([KIPs issue 46][kip-issue46]).
- Read a parent or grandparent transaction. It can only check a witness-supplied transaction against an outpoint
  ([KIP-20][kip-20], [KIP-17][kip-17]).
- Know the present time. See section 4.
- Loop. There are no general loops, so every check must be unrolled and bounded ([KIP-20][kip-20], [forum, dynamic dispatch][forum-icc]).
- Rely on the covenant id alone. The id gates entry to a family. The script must still check the transition, the output
  script, the value and the binding ([KIP-20][kip-20], [KCC-1][kcc-1]).

### 1.5 Contention and parallel tracks

One covenant UTXO is spent once per block. At 10 blocks per second that is about 10 spends per second for one live UTXO
([docs, composability][doc-icc]). Designs that push all state through one UTXO are called a bottleneck. The documents
advise splitting state across parallel UTXOs, with merge transitions where a leader input validates the whole
transition and delegate inputs check the leader and the shared id ([docs, covenant state][doc-state], [docs, covenants][doc-cov]).
Parallel replicas need a rule to retire every replica on a governance change ([docs, composability][doc-icc]).
Higher block rates would raise the spend rate of one UTXO. Two secondary sources list 25 blocks per second as planned
and 100 as a 2027 target, each only after testing, with no committed date ([roadmap article][roadmap],
[news article][news-next]).

## 2. Zero-knowledge verification in script

### 2.1 The opcode and its tags

| Tag | Proof system | Status | Source |
|---|---|---|---|
| 0x20 | Generic Groth16 on BN254. The verifying key, proof and public inputs come from the script. | Live (mainnet), recommended | [KIP-16][kip-16], [docs, inline ZK][doc-zk] |
| 0x21 | RISC Zero succinct STARK (Poseidon2 only) | Live (mainnet), **deprecated for new deployments on 23 November 2026** | [PR 1176][rk-pr1176], [tags.rs on master][rk-zk-tags-master] |

`OpZkPrecompile` is opcode 0xa6. The tag is the top stack item ([KIP-16][kip-16], [opcodes][rk-ops]).

### 2.2 The RISC Zero advisory and the deprecation

- RISC Zero published advisory GHSA-g6qg-9j8p-7j87 on 11 November 2026. Severity: critical. Impact: an attacker with one
  valid Groth16 receipt can get a different, chosen claim accepted. There is no workaround. Fixed in zkVM 3.1.0 and
  risc0-groth16 3.0.6. The new Groth16 setup is 2026-10-20.1 ([advisory][ghsa]).
- Kaspa merged pull request 1176 on 23 November 2026. It keeps tag 0x21 for consensus compatibility with the old
  circuit, because existing outputs must stay spendable. It states: "The circuit is unsound, and native STARK is
  deprecated for new deployments." It states that the generic BN254 verifier (0x20) is independent of RISC Zero and not
  affected ([PR 1176][rk-pr1176]). On master the `R0Succinct` tag carries the note "Vulnerable to RISC Zero
  GHSA-g6qg-9j8p-7j87. Do not use for new deployments" ([tags.rs on master][rk-zk-tags-master]).
- No hard fork and no node upgrade were needed. New deployments need `kaspa-txscript-zk-sdk` 2.2.0 or later, RISC Zero
  3.1.0 or later, and Silverscript 1.0.2 or later. Silverscript now refuses `r0.succinct.verify`
  ([docs, inline ZK][doc-zk], [Argent pull request 76][argent-pr76]).
- My reading: a covenant that pinned the *old* RISC Zero Groth16 key accepts forged claims. A covenant that uses its own
  circuit and key is not touched. The documentation says Circom, Noir, SP1 and custom circuits are unaffected
  ([docs, inline ZK][doc-zk]).

### 2.3 What a Groth16 check costs

| Item | Value | Source |
|---|---|---|
| Script units | 14,000,000 + 250,000 × (public inputs + 1) | [docs, pricing][doc-price], [groth16 code][rk-zk-g16], [tags.rs][rk-zk-tags] |
| In grams of compute mass | 140,000 + 2,500 × (public inputs + 1) | same (100 script units = 1 gram) |
| Equal to | 140 signature checks, plus 2.5 per public input | [KIP-25 draft][kip-pr42] |
| Fit in a block | 3 at the base price (500,000 / 140,000) | [tags.rs][rk-zk-tags] |
| Proof size | 128 bytes: two 32-byte points and one 64-byte point (my reading of the compressed sizes in the code) | [groth16 code][rk-zk-g16] |
| Verifying key size | 232 + 32 × (public inputs + 1) bytes (my reading of the code) | [groth16 code][rk-zk-g16] |
| Public input size | 32 bytes each. A 32-byte digest takes two inputs (the SDK splits it into two halves). | [groth16 code][rk-zk-g16], [SDK][rk-zk-sdk] |
| Measured by the authors of KIP-16 | Groth16 about 134 times an ECDSA check; STARK about 738 times | [KIP-16][kip-16] |

Worked example, four public inputs (my arithmetic from the table):

- Script units: 14,000,000 + 5 × 250,000 = 15,250,000.
- Compute budget: 1,525 units. That is 152,500 grams, about 30 percent of the block's compute limit.
- Data in the script: proof 128 + key 392 + inputs 128 = 648 bytes.
- Fee floor at 100 sompi per gram, with about 1.5 kB of other bytes: about 0.15 KAS.

For the RISC Zero succinct tag the cost is 25,000,000 script units (250,000 grams), two per block. Its seal is about
222,668 bytes. One forum report ran it on testnet-10 and on mainnet at transaction mass 474,095 of the 500,000 limit
([forum, proof-gated ownership][forum-proof]). So a succinct proof leaves no room for other work.

I found no measured Groth16 transaction size or mass on mainnet. The forum report prices a Groth16 receipt at 140,000
units without having run it ([forum, proof-gated ownership][forum-proof]).

### 2.4 Custom circuits and keys

- The verifying key is a stack argument. The precompile reads any BN254 key, checks that the number of public inputs
  plus one equals the key's `gamma_abc` length, and charges 250,000 script units per element
  ([groth16 code][rk-zk-g16]). So custom circuits are allowed.
- The script must pin the key (for example by comparing a hash of it to a constant). A proof counts only under the key,
  image id, public inputs and state commitments that the script expects ([docs, inline ZK][doc-zk]).
- The documentation shows the spend logic: require the old commitment equals the state, require the proof over
  (old commitment, new commitment), and require the successor output to carry the same covenant id and the script built
  from the new commitment. The proof and the output check are both required ([docs, inline ZK][doc-zk]).
- A Groth16 key comes from a setup ceremony. Kaspa documents only the RISC Zero ceremony
  ([Kaspalytics, ZK][kasp-zk]). For a custom circuit the pool would need its own setup (my reading).
- Groth16 is not quantum safe ([KIP-16][kip-16]).
- Nodes inherit the soundness of the arkworks and RISC Zero libraries ([KIP-16][kip-16]).
- Reference code: a zero-knowledge rollup covenant example is an open pull request ([rusty-kaspa 858][rk-pr858]). The
  vprogs settlement covenant uses tag 0x20 (section 3).

## 3. vProgs, based applications and composability

### 3.1 Three different things

| Name | What it is | Status | Source |
|---|---|---|---|
| Based application (lane app) | Users send ordinary version-1 transactions in a user lane, with gas and a payload. An off-chain executor runs the rules. A settlement covenant on L1 checks a proof that the new state root follows from the lane activity. | Parts live (mainnet): lanes, `OpChainblockSeqCommit`, Groth16. The runtime is pre-release. | [docs, based apps][doc-based], [KIP-21][kip-21] |
| vprogs framework | The Rust framework for based computation: scheduler, runtime, storage, a settlement aggregator. | Prototype. "Early development / prototype phase. APIs and architecture may change significantly." | [vprogs README][vprogs] |
| Full vProgs | Accounts owned by independent programs, with synchronous and atomic composability between them. | Research. A draft Yellow Paper v0.0.1. "Not a live mainnet feature." Needs L1 consensus extensions beyond Toccata. No dates. | [docs, full vProgs][doc-full], [research repository][kas-research], [forum proposal][forum-vprogs] |

### 3.2 What is specified, what is built

- Specified (Full vProgs): a computation DAG kept by L1, a vProg state index on L1, a per-vProg cost meter (`ScopeGas`),
  conditional proof batches that are stitched, an optimistic and a sovereign path, and per-program trust in other
  programs. Each program has sole write access to its own accounts. Transactions declare reads and writes up front
  ([docs, full vProgs][doc-full], [forum proposal][forum-vprogs]).
- Built for based apps: the vprogs pipeline of lane notifications, execution, transaction and batch receipts,
  aggregation and a settlement spend. Every L1 chain block becomes a batch, even an empty one. The settlement journal is
  320 bytes with ten fields (previous and new state, lane tips, new sequencing commitment, covenant id, image ids,
  permission script hash, lane key). The settlement script hashes the fields and checks the proof
  ([docs, based apps][doc-based]).
- Settlement proof: Groth16 (tag 0x20) is the active mode. The native STARK is deprecated ([docs, based apps][doc-based]).
- The repository is active. The newest commit I read is dated 16 November 2026. Its message describes a live run on
  25 October 2026 in which settlement stalled for half a day, and the fix for it. The network is not named
  ([vprogs commits][vprogs-commits]).
- Still in flux, per the documentation: stable external APIs, reorg handling of in-flight aggregate proofs, settlement
  submission and fee bumping, lane-proof ergonomics, operator workflows ([docs, based apps][doc-based]).
- No release dates are published ([docs, based apps][doc-based], [docs, full vProgs][doc-full]). A roadmap article of
  April 2026 says vProgs are "not an imminent mainnet feature" and the timeline is "TBD" ([roadmap article][roadmap]).
  That article is a secondary source.

### 3.3 Could a vProg hold a pool with many claims?

- State: a based app keeps its state off-chain. L1 holds one state root in the settlement covenant. A pool with many
  claims fits that shape: the claims are leaves of the root ([docs, based apps][doc-based]).
- Money: a forum post of 15 November 2026 says "a vprog today holds and pays out KAS only". It asks whether tokens held
  by a vprog and a forced exit are planned. It quotes the project's book as saying forced exit is not shipped today.
  It asks whether real value in a vprog is advised before a release. No answer is in the thread
  ([forum, vprogs and covenant tokens][forum-vprogs-tokens]).
- Exits: settlement can "produce exits or permission outputs" ([docs, based apps][doc-based]). If the executor stops,
  funds are safe from theft but not live: "safety and liveness are different guarantees"
  ([vprogs workshop][vprogs-workshop]).
- Called from a covenant transaction: Full vProgs would let one program read another. The documentation does not say
  that a covenant transaction can call a vProg. It tells builders to use "L1 covenants or based apps" today
  ([docs, full vProgs][doc-full]). Cross-app interaction in based apps goes through L1 settlement, exits or explicit
  bridging ([docs, full vProgs][doc-full]).
- What does work now (my reading of the covenant rules): a pool covenant and the app's settlement covenant are both
  covenant UTXOs. They can be spent in one transaction. Each checks the other's input and output through the `OpCov*`
  opcodes. Presence of the other input alone is not authority. Each side must check the transition
  ([docs, composability][doc-icc]). That is atomic settlement against a pool, not a synchronous call.
- Time scale: a news article of 24 September 2026 says DAGKnight is expected to be bundled with a ZK bridge between
  Layer 1 and Layer 2 in one hard fork, that its date has slipped to "2026-2027", and that vProgs are "expected rather
  in 2027" and are "still at the research stage" ([news article][news-next]). It gives no committed date. It is a
  secondary source.

## 4. Oracles, prices and time

### 4.1 Signature over data

- `OpCheckSigFromStack` (0xd7, Schnorr) and `OpCheckSigFromStackECDSA` (0xd8) pop a public key, a 32-byte message hash
  and a signature, and push whether the signature is valid ([KIP-17][kip-17], [opcodes][rk-ops]). Live (mainnet).
- Each check costs 100,000 script units, 1,000 grams ([docs, pricing][doc-price]). A three-of-five committee check costs
  3,000 grams, plus the hash of the message.
- A script can hash a message with `OpBlake2b` and so bind the signature to the exact bytes that it parsed
  ([KIP-17][kip-17]).

### 4.2 Price feeds

- There is no native price feed. The base layer has no price, and a covenant only introspects the transaction that
  spends it ([KIP-17][kip-17], [kaspulse][kaspulse]).
- Dynamic dispatch (a convention, not consensus): one oracle input verifies a signed price once and serves it to several
  caller inputs in the same transaction. The rule is "propose the result, then verify it". The record is read from the
  service input's signature script ([docs, composability][doc-icc], [forum, dynamic dispatch][forum-icc]). Proposed.
- A third-party signed feed exists. Its message is `kaspulse/v2|PAIR|mant|expo|ts|round`. It is hashed with Blake2b and
  signed with Schnorr by a 3-of-5 committee. It re-signs on change and at least every 5 seconds. Its own documents say:
  "3-of-5 describes the cryptography, not five independent machines", there is no on-chain freshness check, bonds have
  "only ever been posted on testnet-10", and no consumer transaction has run on mainnet
  ([message format][kaspulse-fmt]). Live (testnet) as a consumer; the signing service is hosted.
- Another pattern: publish the price as the amount of a sibling covenant UTXO, and read it with `OpTxInputAmount`, after
  `OpInputCovenantId` has authenticated the sibling. A forum issue reports a maximum of 640 such entries, bound by
  transient mass, with no maintainer reply. These are the author's own figures
  ([KIPs issue 46][kip-issue46]). Proposed.
- A forum design chose no oracle: a fixed liquidation price per module, on testnet-10, unaudited
  ([forum, KUSD][forum-kusd]).

### 4.3 Time

| Source | What a script gets | Source |
|---|---|---|
| `OpTxLockTime`, `OpCheckLockTimeVerify` | The transaction's lock time. Consensus accepts a transaction only if `lock_time` is below the block's DAA score (values under 500,000,000,000) or below the past median time in milliseconds (values above). So it is a floor on "now". The floor holds only if the spending input is not final: `OpCheckLockTimeVerify` fails when the input's sequence is the maximum, but a plain `OpTxLockTime` read does not check that. | [lock rule][rk-lock], [opcodes][rk-ops] |
| `OpCheckSequenceVerify`, `OpTxInputSeq` | A relative lock on the age of the spent input | [opcodes][rk-ops] |
| `OpTxInputDaaScore` | The DAA score of the block that created the spent UTXO | [KIP-17][kip-17] |
| `OpChainblockSeqCommit` | The commitment of a chain block in the last 12 hours. It folds in the selected parent's timestamp, DAA score and blue score through `MergesetContextHash`. My reading: a proof can open a block time from it. | [KIP-21][kip-21], [accessor spec][kip-21-acc] |

My reading: a script has a floor on "now" (the lock time) and the age of every input. It has no ceiling on "now". So it
cannot reject a signed price for being too old. The third-party spec says the same about its gate
([message format][kaspulse-fmt]). A pool that needs freshness must get it another way. Two ways: the price lives in a
covenant UTXO that is spent and replaced each round, so only the current one can be used; or a proof opens the block
context from `OpChainblockSeqCommit` and the proof checks the age.

KUSD's savings interest uses DAA time at refresh ([forum, KUSD][forum-kusd]).

## 5. Other platform facts

### 5.1 Chaining and replace-by-fee (node policy, v2.1.0 source)

| Fact | Source |
|---|---|
| The mempool allows chained transactions: a transaction may have parents and chained dependants in the pool. I found no cap on chain depth or ancestor count in the mempool code. | [mempool][rk-mp-mod] |
| The block-template frontier holds the transactions with no ancestor in the mempool. I did not verify whether a child can be mined in the same template as its parent. | [frontier][rk-frontier] |
| Orphans (missing inputs): at most 500 transactions and 500,000 normalized mass, expiring after 60 seconds | [mempool config][rk-mp-config] |
| Pool size: at most 1,000,000 transactions and 1 GB | [mempool config][rk-mp-config] |
| Transactions submitted by RPC are high priority, never expire and are rebroadcast. Transactions from peers expire after 24 hours. | [mempool][rk-mp-mod], [mempool config][rk-mp-config] |
| Replace-by-fee exists. The replacement needs a higher fee per normalized mass than the transaction it double-spends. Peer relay allows it. The RPC call `SubmitTransactionReplacement` requires exactly one double-spent transaction. Plain RPC submit forbids it. | [RBF code][rk-rbf], [flow context][rk-flow] |
| Removing a replaced transaction removes its chained dependants (tested) | [mining tests][rk-mining-tests] |
| One router UTXO "serializes spends to one per block (~10/s)" | [docs, composability][doc-icc] |

### 5.2 KIPs and pull requests after Toccata

No KIP I found adds read-only inputs, a native oracle, or synchronous vProg calls. Open items on the KIPs repository
(state read on 7 December 2026, [pull request list][kip-prs]):

| Item | What | Status |
|---|---|---|
| KIP-24 (pull request 41) | Transaction version 1 fields and hashing. Describes what is live. | Draft ([PR][kip-pr41]) |
| KIP-25 (pull request 42) | Compute budget and script pricing. Describes what is live. | Draft ([PR][kip-pr42]) |
| KIP-18 (pull request 33) | `OP_SIMPLICITY`, a new opcode to run Simplicity programs | Proposed, opened January 2026 ([PR][kip-pr33]) |
| KIP-22 (pull requests 37 and 48) | Two competing drafts: a quantum-resistant script public key (P2MR) and pay-to-public-key-hash via P2SH | Proposed ([37][kip-pr37], [48][kip-pr48]) |
| Pull request 49 | KIP-20: specify covenant id hash keying and add a test vector | Proposed ([PR][kip-pr49]) |
| Pull request 50 | Epoch-bound domain separation and count-bound LtHash (consensus) | Proposed ([PR][kip-pr50]) |
| Pull request 47 | A concept paper for private, verifiable covenant balances | Proposed, no review ([PR][kip-pr47]) |
| rusty-kaspa 858 | A zero-knowledge rollup covenant example | Open ([PR][rk-pr858]) |

KIP-21 was corrected on 1 November 2026 ("Fix KIP-21 lane inactivity boundary", [pull request 52][kip-pr52]).

### 5.3 KCCs (conventions, Final)

- KCC-1 fixes the byte layout: the output script is `OP_BLAKE2B <hash of the redeem script> OP_EQUAL`. The signature
  script is arguments, a 4-byte dispatch tag (first 4 bytes of a BLAKE3 hash of the function signature), then the redeem
  script. The leader is the lowest-indexed input with a given covenant id. Later inputs are delegates. A virtual element
  is a 32-byte commitment whose opening is witness data. Warnings: arguments are malleable, and matching a script does
  not prove a value or binding ([KCC-1][kcc-1]).
- KCC-2 defines five authority schemes: `p2pk-schnorr/v1` 0x00, `p2pkh-schnorr/v1` 0x01, `p2pkh-ecdsa/v1` 0x02,
  `p2sh/v1` 0x03, `covenant-id/v1` 0x04. The last needs an input from that covenant lineage. It checks participation
  only, so the lineage's program and state may change. Multisig and threshold schemes are not defined. Authority values
  must come from authenticated state ([KCC-2][kcc-2]).
- KCC-20 (fungible tokens): state is `amount`, `owner`, `owner_scheme`, `borrow_scheme`, `borrow_guard`,
  `extension_commitment`. Default limit: 3 token inputs and 3 token outputs. *Borrowed receive* lets a sender add tokens
  to an existing compatible UTXO without the recipient's authorization. It is leader-only, at most one per family, always
  at output 0. Owner, scheme and extension must not change, and the KAS value must not fall. There are four borrow schemes:
  disabled, amount-threshold, schnorr-signature, hash-chain. A token can be owned by a script (`p2sh/v1`) or by a covenant
  (`covenant-id/v1`) ([KCC-20][kcc-20]).
- KCC-23 (metadata JSON) is a Draft ([KCC list][kccs]).

### 5.4 Tooling

Silverscript is released for production use. Argent is "under active development and needs further audit and hardening".
vprogs and based-app tooling "has no production release" ([docs, programmability][doc-prog]).

### 5.5 Where the repository stands today

The scripts of this repository are small P2SH scripts that rely on one another. The largest stack seen is 216 of 244.
The largest tested transaction (8 proposals on one ask) has 11 inputs, 5,041,853 script units, compute mass 183,244,
storage mass 200,408 and 125,934 bytes (`docs/DESIGN.md`, the tables in section 4.5d). So one Groth16 check at about 152,500
grams costs about as much compute mass as the largest check that exists today. It would pay only where a check
would not fit the stack or the size, or where it must hide the inputs.

## 6. What I could not verify

- A cap on unconfirmed chain length in the mempool, and whether a child shares a block template with its parent.
- Any measured Groth16 transaction on mainnet (size, mass, fee).
- The numeric value of the finality window in blue score (the documents say "about 12 hours").
- A date for vProgs, for synchronous composability, or for flexible native STARK verification.
- The two Medium posts by the core developers (outlook and advisory) returned an access error. I used the documentation
  pages, the advisory and the pull requests that cite them.
- The forum figures (mass of the succinct proof, 640 sibling UTXOs) are one author's measurements, with no independent
  check.

## 7. What this allows for a shared collateral pool

- **Groth16 check in one input (`OpZkPrecompile` 0x20, live on mainnet).** A custom circuit with a pinned key can
  prove "the portfolio's requirement at the committed prices is at most the pool's balance" in one input. With four public inputs it
  is about 152,500 grams and 648 bytes of proof data. It replaces per-row checks and goes around the 244-item stack. It costs
  about as much as the largest checks run today, at most 3 per block, and needs its own setup and key.
- **Pool state as a root in a P2SH covenant (covenant ids, live on mainnet).** One covenant lineage holds the pool. The
  redeem script carries a root over all claims. A claim brings a Merkle path (hashes cost 1 to 2 script units per byte).
  A spend is limited to a 250,000-byte transaction. One live UTXO gives about 10 spends per second.
- **Fan-out and merge (`OpCov*`, `OpAuth*`, leader and delegate co-spend, live on mainnet).** The pool can run as many
  parallel UTXOs with the same id, and merge them in one transaction. Position UTXOs can be co-spent with the pool for an
  atomic payout. At most 1,000 inputs and outputs, bounded by mass. A retire rule is needed for every replica.
- **Signed prices (`OpCheckSigFromStack`, live on mainnet).** A committee signature of 1,000 grams each lets the pool
  accept a price it can verify. The platform has no native feed, no read-only input and no ceiling on "now". Freshness
  must come from a price UTXO that is replaced each round, or from a proof over `OpChainblockSeqCommit`.
- **Verify once, serve many (dynamic dispatch, a proposed convention).** One service input (a price check, a valuation)
  can be read by many caller inputs in one transaction. It needs no new consensus rule. It is not yet a standard KCC and
  needs tooling.
- **Based-app settlement (lanes, `OpChainblockSeqCommit` and Groth16 live; the runtime is a prototype).** Millions of claims could sit
  off-chain in a lane, with a settlement covenant on L1 that holds KAS and a state root. A vprog holds and pays out KAS
  only, forced exit is not shipped, and liveness rests on the prover. Not for real value until a release and an audit.
- **Synchronous composability across apps (Full vProgs, research).** It would let a covenant transaction read a vProg's
  account atomically. It needs L1 changes beyond Toccata, and has no date. Do not plan on it.
- **Deprecated and missing pieces.** The succinct STARK tag (0x21) is deprecated and unsound for new use. There are no
  reference inputs, so every reader of a price or a state is spent and recreated. Copies of that UTXO are needed to avoid
  one spend per block.

[rk-rel-200]: https://github.com/kaspanet/rusty-kaspa/releases/tag/v2.0.0
[rk-rel-210]: https://github.com/kaspanet/rusty-kaspa/releases/tag/v2.1.0
[rk-guide]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/docs/toccata-guide.md
[rk-lib]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/crypto/txscript/src/lib.rs
[rk-ops]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/crypto/txscript/src/opcodes/mod.rs
[rk-meter]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/crypto/txscript/src/runtime_resource_meter.rs
[rk-zk-tags]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/crypto/txscript/src/zk_precompiles/tags.rs
[rk-zk-tags-master]: https://github.com/kaspanet/rusty-kaspa/blob/master/crypto/txscript/src/zk_precompiles/tags.rs
[rk-zk-g16]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/crypto/txscript/src/zk_precompiles/groth16/mod.rs
[rk-zk-sdk]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/crypto/txscript/zk-sdk/src/zk_to_script/fragments/groth16.rs
[rk-params]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/consensus/core/src/config/params.rs
[rk-mass]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/consensus/core/src/mass/mod.rs
[rk-units]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/consensus/core/src/mass/units.rs
[rk-consts]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/consensus/core/src/constants.rs
[rk-cconsts]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/consensus/core/src/config/constants.rs
[rk-lock]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/consensus/src/processes/transaction_validator/tx_validation_in_header_context.rs
[rk-mp-limits]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/mining/src/mempool/check_transaction_limits.rs
[rk-mp-config]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/mining/src/mempool/config.rs
[rk-mp-mod]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/mining/src/mempool/mod.rs
[rk-frontier]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/mining/src/mempool/model/frontier.rs
[rk-rbf]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/mining/src/mempool/replace_by_fee.rs
[rk-flow]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/protocol/flows/src/flow_context.rs
[rk-mining-tests]: https://github.com/kaspanet/rusty-kaspa/blob/v2.1.0/mining/src/manager_tests.rs
[rk-pr1176]: https://github.com/kaspanet/rusty-kaspa/pull/1176
[rk-pr858]: https://github.com/kaspanet/rusty-kaspa/pull/858
[kip-9]: https://github.com/kaspanet/kips/blob/master/kip-0009.md
[kip-16]: https://github.com/kaspanet/kips/blob/master/kip-0016.md
[kip-17]: https://github.com/kaspanet/kips/blob/master/kip-0017.md
[kip-20]: https://github.com/kaspanet/kips/blob/master/kip-0020.md
[kip-21]: https://github.com/kaspanet/kips/blob/master/kip-0021.md
[kip-21-acc]: https://github.com/kaspanet/kips/blob/master/kip-0021/seqcommit-accessor.md
[kip-prs]: https://github.com/kaspanet/kips/pulls
[kip-pr33]: https://github.com/kaspanet/kips/pull/33
[kip-pr37]: https://github.com/kaspanet/kips/pull/37
[kip-pr41]: https://github.com/kaspanet/kips/pull/41
[kip-pr42]: https://github.com/kaspanet/kips/pull/42
[kip-pr45]: https://github.com/kaspanet/kips/pull/45
[kip-pr47]: https://github.com/kaspanet/kips/pull/47
[kip-pr48]: https://github.com/kaspanet/kips/pull/48
[kip-pr49]: https://github.com/kaspanet/kips/pull/49
[kip-pr50]: https://github.com/kaspanet/kips/pull/50
[kip-pr52]: https://github.com/kaspanet/kips/pull/52
[kip-issue46]: https://github.com/kaspanet/kips/issues/46
[kcc-1]: https://github.com/kaspanet/kccs/blob/main/kcc-0001.md
[kcc-2]: https://github.com/kaspanet/kccs/blob/main/kcc-0002.md
[kcc-20]: https://github.com/kaspanet/kccs/blob/main/kcc-0020.md
[kccs]: https://github.com/kaspanet/kccs
[doc-prog]: https://docs.kaspa.org/programmability
[doc-state]: https://docs.kaspa.org/programmability/covenant-state
[doc-cov]: https://docs.kaspa.org/programmability/covenants
[doc-icc]: https://docs.kaspa.org/programmability/composability
[doc-tx1]: https://docs.kaspa.org/programmability/transaction-v1
[doc-price]: https://docs.kaspa.org/programmability/script-pricing
[doc-zk]: https://docs.kaspa.org/programmability/inline-zk
[doc-based]: https://docs.kaspa.org/programmability/based-apps
[doc-full]: https://docs.kaspa.org/programmability/full-vprogs
[doc-payload]: https://docs.kaspa.org/integrate/transaction-payload
[ghsa]: https://github.com/risc0/risc0/security/advisories/GHSA-g6qg-9j8p-7j87
[argent-pr76]: https://github.com/argent-lang/argent/pull/76
[kasp-zk]: https://www.kaspalytics.com/learn/programmability/zero-knowledge
[vprogs]: https://github.com/kaspanet/vprogs
[vprogs-commits]: https://github.com/kaspanet/vprogs/commits
[vprogs-workshop]: https://biryukovmaxim.github.io/vprogs-workshop/
[kas-research]: https://github.com/kaspanet/research
[forum-vprogs]: https://research.kas.pa/t/concrete-proposal-for-a-synchronously-composable-verifiable-programs-architecture/387
[forum-vprogs-tokens]: https://kas-smiths.org/t/vprogs-and-covenant-tokens/168
[forum-icc]: https://kas-smiths.org/t/inter-covenant-communication-with-dynamic-dispatch/171
[forum-proof]: https://kas-smiths.org/t/proof-gated-covenant-ownership-of-kcc20-state-worked-profile-tn10-receipts/140
[forum-kusd]: https://kas-smiths.org/t/kusd-a-decentralized-oracle-free-kas-backed-stablecoin-on-l1/143
[kaspulse]: https://pulse.kascov.io/
[kaspulse-fmt]: https://pulse.kascov.io/docs/MESSAGE-FORMAT.md
[roadmap]: https://ourcryptotalk.com/blog/kaspa-roadmap-2026-2027
[news-next]: https://www.cointribune.com/en/kaspa-targets-100-blocks-per-second-dagknight-zk-and-vprogs
