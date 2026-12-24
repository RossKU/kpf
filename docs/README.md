# The repository: where things are, and how to build

What the project is, in one page: [`../README.md`](../README.md). Where it is meant to end:
[`GOAL.md`](GOAL.md).

## Where to start

- [`GOAL.md`](GOAL.md): the direction. A clearing network of bilateral positions.
- [`ARCHITECTURE.md`](ARCHITECTURE.md): the design of the 171-byte family as it was built, section by section, with
  what each review found and what was done; the family moved to `contracts/legacy/` on 7 December 2026 (its own first
  lines say so), and its statements, price notes and fees stay live. The three kinds of position that stand are in
  [`../contracts/README.md`](../contracts/README.md), `DESIGN-BILATERAL*.md`, `DESIGN-RESERVE-EITHER-SIDE.md`
  (section 9), `DESIGN-RESERVE-SOUND.md` and `RESEARCH-RESERVE-EXPOSURE.md`.
- [`DESIGN-ONE-BOOK.md`](DESIGN-ONE-BOOK.md): one book a market (8 December 2026): every order of a market, a side in
  the position or behind a reserve, with a holding fee or without, of one form and crossing every other; the resting
  order's fee is written. It replaces the fee books of `DESIGN-SWITCHES.md` B.2 (b).
- [`../contracts/README.md`](../contracts/README.md): the scripts, what to audit, a map of every one.
- [`DESIGN-COMMITTEE.md`](DESIGN-COMMITTEE.md): the committee that signs prices, and its known limits (7).
- [`THREAT_MODEL.md`](THREAT_MODEL.md), [`TESTNET.md`](TESTNET.md) (a runbook), `LIVE-1.md` to `LIVE-60.md`
  (what ran on testnet-10, run by run), `audit/` (the reviews).
- `DESIGN.md`, `DESIGN-ORACLE*.md`, `DESIGN-TWO-STEP.md`, `DESIGN-STAKE-BUNDLE.md`: the three families before,
  kept as they were written.

## Building

KPF reuses KOB's covenant toolchain by path, from a pinned clone that is not committed:

```sh
git clone https://github.com/RossKU/kob vendor/kob
git -C vendor/kob checkout ed16148   # detached; treat vendor/kob as read-only
```

- Compiler: KOB's vendored SilverScript v1.0.0 (`vendor/kob/vendor/silverscript/`, see `vendor/kob/contracts/silverc.lock`).
- Engine: rusty-kaspa `v2.1.0` (`kaspa-consensus-core`, `kaspa-txscript`), the release KOB pins. `Cargo.lock` starts from
  KOB's lock file at that commit, so cargo fetches the same versions.
- Toolchain: Rust 1.94.0 (`rust-toolchain.toml`).

Always keep the build small: two jobs, debug profile, one cargo command at a time.

```sh
CARGO_BUILD_JOBS=2 cargo build -p kpf-cli --jobs 2        # the command line: target/debug/kpf
CARGO_BUILD_JOBS=2 cargo test --workspace --jobs 2        # every test: engine tests, library, artifacts, CLI
CARGO_BUILD_JOBS=2 cargo test -p kpf-tests --jobs 2       # only the engine tests (contracts under contracts/)
```

Compiled contracts are pinned. `contracts/legacy/artifacts/` holds the compiler output of `KpfPair`, `KpfOpen`, `KpfPending` and `KpfLock`, a manifest
(source and artifact SHA-256, template hashes and cuts, the KOB evidence templates the pair is built with) and
`SHA256SUMS`. `cargo test -p kpf-artifacts` recompiles the sources with the vendored compiler and fails if one byte
differs. After any change to a contract regenerate and commit the result:

```sh
CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --jobs 2 -- write     # rewrites contracts/legacy/artifacts/*
CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --jobs 2 -- check     # compares a fresh compile with the committed files
```

The command line works offline (keys, addresses, inspection, quotes, every transaction builder with local verification).
It contacts a node only with `--node <ws-url>` and submits only with `--submit`; it refuses mainnet. The first live
exercise on testnet-10 is described in `docs/TESTNET.md`.

## Layout

| Path | What |
|---|---|
| `contracts/*.sil` | **the live forms**: positions of 183 bytes (both margins in the position) and of 249 (a side behind its own reserve), their orders, statements, reserves, options and token legs, script by script in `contracts/README.md`. They stand on what the thin form began (`docs/DESIGN-COMMITTEE.md` 8a): `KpfObject`, the one script of every object (the hash of its state and the id of a library of scripts), and one script an operation under that library's id. The next three sentences name the position family's scripts, whose sources are in `contracts/legacy/positions/` (the next row) and not here. A position between two users: `KpfTOpen`, `KpfTAdd`, a close stated by one side at a price of its own (`KpfTClose`, `KpfTSettle`, `KpfTLate`), by both (`KpfTBoth`), its dispute and the committee's answer (`KpfTDispute`, `KpfTProve`); the liquidation (`KpfTLiq`, `KpfTLiqSettle`, `KpfTCure`, `KpfTLiqDispute`, `KpfTLiqProve`); the exit from a committee that stopped signing (`KpfTExit`, `KpfTExitEnd`, `KpfTExitRefute`). Orders between users under a registry, one covenant id for every order and position of it (`KpfTPlace`, `KpfTMatch`, `KpfTCancel`). Positions rearranged without a price: two of the same two users into one (`KpfTMerge`), a user out of two that cancel each other (`KpfTNovate`), two markets into one position (`KpfTJoin`), one side written the other way round, added to, or sold (`KpfTTurn`, `KpfTFold`, `KpfTLeave`). The committee's income: 0.002 KAS an operation left in the copy of the script it used, gathered in the library's fee pool and paid to the members by weight (`KpfFeeSweep`, `KpfFeePool`, `KpfFeePay`). Pinned under `contracts/artifacts/`; the model is `crates/kpf-protocol/src/thin.rs` (scripts in `thin_artifacts.rs`), builders in `thin_build.rs`, commands in `crates/kpf-cli/src/tcmds.rs` (`lib-create`, `lib-check`, `lib-status`, `registry-create`, `registry-sync`, `order-place`, `order-match`, `order-cancel`, `order-expire`, `pos-open`, `pos-show`, `pos-add-margin`, `pos-close` (`--mutual` for both), `pos-settle`, `pos-late`, `pos-dispute`, `pos-prove`, `pos-refute`, `pos-lapse`, `pos-liquidate`, `pos-cure`, `pos-exit`, `pos-merge`, `pos-novate`, `pos-join`, `pos-turn`, `pos-fold`, `pos-leave`, `fee-sweep`, `fee-pay`). Each user's key stays on its own machine: scripts and anchors are found at the node, and what two users sign goes between them as a file (`--partial`, `cosign`). An executor is a loop (`exec-run`: orders that cross matched, positions merged, a user taken out of two that cancel, late claims ended, claims disputed, disputes answered with the committee's signatures, fees swept; `--do watch` is a user's own watchtower) and a user learns what became of its order from the chain (`registry-sync`); what either asks of a node is measured in `docs/LIVE-4.md`, eleventh part. **Prices:** nobody is sent a price. A claim states its claimer's own, and the committee (`KpfCommittee` and `KpfEpochTable`, in `contracts/committee/`, until the family has its own) signs only where a claim is disputed: proved, refuted, or void if nobody answers (`docs/DESIGN-COMMITTEE.md`, "The committee answers when asked"; on testnet in `docs/LIVE-4.md`, thirteenth part). Reviewed by property tests (`docs/audit/REVIEW-T1b.md`); the review of the last rule is under way. Names were changed all at once on 22 November 2026 (account to position, roster to committee, seat to member, ticket to epoch table, tick to signed price, book to registry, dues and purse to oracle fees and fee pool, quiet to exit, declare to close): records written before that day keep the old names. |
| `contracts/legacy/positions/` | the sources of the thin position family's 26 scripts (`thin_artifacts::POSITIONS`), the form the position family replaced: they are in no library and are built only with the `legacy` feature, and their compiled artifacts stay in `contracts/artifacts/` |
| `contracts/legacy/backed/` | the 57 scripts of the 171-byte family (side A always in the position, side B always behind a reserve: `KpfBacked*` but `KpfBackedDeposit`, `KpfRes*` but those of a switch a side (`KpfRes*Bilateral`, `KpfResTakeLeg`, `KpfResTakeLegFee`), `KpfBid*`, `KpfOfferPlace`, `KpfOfferTake`, `KpfOfferTakePart`, `KpfOfferCancel`), moved there on 7 December 2026 by the founder's decision, ahead of porting its features to the form of 249 bytes; their artifacts are pinned in `contracts/legacy/artifacts/backed/` (`crates/kpf-protocol/src/backed_artifacts.rs`). The library of the live forms still writes them at its genesis, as they were, and no command reaches them (`docs/DESIGN-RESERVE-SOUND.md`, "As built, the 171 family to legacy") |
| `contracts/committee/` | the committee's four scripts, in use and not legacy (they are to be audited with the library, whose scripts take a price from the committee): `KpfCommittee` (the staked members who sign prices), `KpfEpochTable` (one epoch's copy of its table, the verifier of a price), `KpfExit` (a stake on its way out) and `KpfCharge` (the charge that a member signed a false price, ruled on by `KpfStake` of `contracts/legacy/`); `docs/DESIGN-COMMITTEE.md` 1, 2, 5a; model in `crates/kpf-protocol/src/committee.rs`, commands `committee-*`, `price-*`, `charge-*`; pinned under `contracts/artifacts/committee/` with a manifest and `SHA256SUMS` of their own. Beside them the committee that writes day tables (`KpfCommitteeDay`: `docs/DESIGN-OPTIONS.md` 2.8), and the one whose refuted charges write the record that voids a frozen lie (`KpfCommitteeStruck`, `KpfExitStruck`, `KpfChargeStruck`, `KpfChargeSeal`: `docs/DESIGN-PQ.md` 3.7) |
| `contracts/legacy/` | the three earlier families, which work and are tested and which every command of `kpf` still drives; the rows below. Their Rust is at the crate roots (`crates/kpf-protocol/src/`, `crates/kpf-cli/src/`), beside the position family's: most of it is used by the position family and the committee (`state`, `cross`, `cmarket`, `committee`, `kob`, ...) or by the commands; the folder `legacy/` of the protocol crate holds `sim` alone, built only with the cargo feature `legacy` |
| `contracts/legacy/KpfPair.sil`, `KpfOpen.sil`, `KpfPending.sil`, `KpfLock.sil` | the four covenants: the pair, the open order, the pending part of a claim on price evidence (a second template under the pair's covenant id, `docs/DESIGN.md` 4.5d), and the guarantor's lock of a guaranteed fast settlement (4.5f); `probes/` are experiments |
| `contracts/legacy/KpfBond.sil`, `contracts/legacy/stubs/` | oracle-only markets, first slice: the underwriting slot and stand-ins of the pair and order that bind it (`docs/DESIGN-ORACLE-IMPL.md`; compiled from source by the tests, not pinned yet); model in `crates/kpf-protocol/src/bond.rs` |
| `contracts/legacy/KpfStake.sil`, `contracts/legacy/stubs/KpfClaimStub.sil` | oracle-only markets, second slice: the stake judge (free and unbonding stake, receipts, dispute, resolved pool) and a stand-in claim it judges (`docs/DESIGN-ORACLE-IMPL.md` 8-14; compiled from source by the tests, not pinned yet); model in `crates/kpf-protocol/src/judge.rs` |
| `contracts/legacy/KpfOpenC.sil`, `KpfPairC.sil`, `KpfPendingC.sil` | committee markets: the order, the pair and the pending part of a claim at a price an epoch table attests (`docs/DESIGN-COMMITTEE.md` 3); model in `cmarket.rs`, builders in `committee_build.rs`, commands `c-*` |
| `contracts/legacy/artifacts/` | pinned compiled artifacts, manifest, `SHA256SUMS` (`oracle/` and `committee/`, the committee markets' five, have their own) |
| `crates/kpf-protocol/` | library: pinned artifacts, state codecs (pair, order, pending part), payoff math, transaction builders (including the two-step price-evidence paths with KOB orders and the token program: propose a close or a liquidation, challenge with counter-evidence, cure, finalize), KOB order codecs and the evidence and counter-evidence checks, signing, fee/mass, engine verification, in-memory chain (`sim`), test fixtures |
| `crates/kpf-artifacts/` | regenerates and checks the pinned artifacts (the only crate that links the compiler) |
| `crates/kpf-cli/` | the `kpf` binary and its integration tests (scripted lifecycle against an in-memory UTXO set) |
| `crates/kpf-tests/` | engine tests: the three contracts and the KOB evidence paths in the rusty-kaspa script engine |
| `docs/DESIGN.md`, `THREAT_MODEL.md`, `audit/` | design, threat model, reviews |
| `docs/DESIGN-TWO-STEP.md` | the design note of the two-step evidence mechanism (implemented as `DESIGN.md` 4.5d) |
| `docs/DESIGN-ORACLE.md`, `DESIGN-ORACLE-2.md` | design notes on fast settlement backed by locked KAS (its book-backed part implemented as `DESIGN.md` 4.5f, guaranteed fast settlement) and on markets without an order book (not implemented) |
| `docs/DESIGN-COMMITTEE.md` | committee markets: design, what is built, the stage-2 design (slashing, pools, fees) |
| `docs/TESTNET.md` | runbook of the first live exercise on testnet-10 |
| `vendor/kob/` | read-only pinned clone of KOB (compiler, KOB contracts); not committed |
