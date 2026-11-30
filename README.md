# KPF: Kaspa Perpetual Futures

Derivatives on Kaspa with no operator: perpetual futures, and the margin a clearing house gives, written as
covenant scripts.

- **One account, one margin.** An account holds several legs (futures of several markets, tokens as margin)
  and is asked for what they can lose together.
- **Any counterparty.** A side changes hands on a board of offers and bids, in one transaction, without the
  party that stays. A clearing party's bond stands behind many accounts.
- **Prices from a staked committee, read only where one is disputed.** A change is stated with a bond and
  stands for a dispute period; no script reads a price for a trade.
- **Nobody in the middle.** No hosted service, no admin key, no shared pool. Anyone runs an executor.

**Research prototype. Testnet-10 only.** Not audited, not for mainnet: the tools refuse mainnet, and nothing
here should hold real funds. Contracts, parameters and transaction shapes change between commits. Open findings
are in the reviews (`docs/audit/`) and in the design documents' own tables. No warranty: see `LICENSE`.

- Where it is meant to end: [`docs/GOAL.md`](docs/GOAL.md)
- The design, the reviews, how to build, where things are: [`docs/README.md`](docs/README.md)
- The scripts: [`contracts/README.md`](contracts/README.md)
