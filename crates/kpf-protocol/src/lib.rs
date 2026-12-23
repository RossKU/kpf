//! KPF protocol core (testnet-10 research prototype).
//!
//! Everything that encodes, builds, signs or checks a transaction of the four KPF contracts, shared by the
//! command line (`kpf-cli`) and the engine tests (`kpf-tests`).
//!
//! The family being built is the thin one: [`thin`] (the model of its objects) and [`thin_artifacts`] (its pinned
//! scripts, `contracts/artifacts/`). The modules below that are not `thin*` are the committee (live: the prices every script
//! reads), the shared types of the earlier families' positions (`state`, `cross`, `cmarket`, `kob`, ...) and the builders of the three
//! earlier families, which the command line still drives. The one nobody uses is `sim`, in `legacy/` and built only with
//! the feature `legacy`.
//!
//! - [`backed_artifacts`]: the 171-byte family's pinned scripts (`contracts/legacy/artifacts/backed/`), moved to legacy on
//!   7 December 2026; read because the library of the live forms was written with them.
//! - [`artifacts`]: the pinned compiled contracts (`contracts/legacy/artifacts/`), templates, template hashes.
//! - [`state`]: state structs and codecs of `KpfPair`, `KpfOpen`, `KpfPending` and `KpfLock`, validation against the contracts' bounds.
//! - [`payoff`]: the pure payoff math (DESIGN 3.1, 4.5, 5): `q`, payouts, trigger prices, fees, floor values.
//! - [`network`]: testnet-10 addresses (mainnet is refused).
//! - [`tx`]: the transaction model, signing (Schnorr, SIGHASH_ALL), fee and mass, JSON forms.
//! - [`build`]: the builders of every evidence-free path.
//! - [`kob`]: KOB order and token codecs, the evidence check.
//! - [`evidence`]: the builders of the two-step evidence paths (DESIGN 4.5d): propose (P5, P6), challenge, cure, finalize; and of
//!   guaranteed fast settlement (DESIGN 4.5f): guarantee, dispute, release.
//! - [`pending`]: the pure math of the two-step paths: bond, cure and forfeit bounds, the pending state, what each branch pays.
//! - [`lock`]: guaranteed fast settlement (DESIGN 4.5f): the cover, the lock a guarantee needs, what a dispute and a release pay.
//! - [`node verify`]: every input through the rusty-kaspa v2.1.0 script engine, with consensus metering.
//! - [`bond`]: the underwriting slot of oracle-only markets (`docs/DESIGN-ORACLE-IMPL.md`) as a pure model of
//!   `KpfBond` and of its stand-in pair and order: the ring, the bounds, the acceptance rule of every entry.
//! - [`judge`]: the stake judge (`docs/DESIGN-ORACLE-IMPL.md`, second slice) as a pure model of `KpfStake` and of its
//!   stand-in claim: whole transactions, the acceptance rule of every input, the transaction shapes, a UTXO world.
//! - [`oracle`]: oracle-only markets, the integration slice (`docs/DESIGN-ORACLE-IMPL.md`, third slice): the oracle market
//!   block, the states and math of `KpfOpenO`, `KpfPairO` and `KpfPendingO`, the feed-definition check.
//!
//! # The evidence paths
//!
//! A claim on price evidence is two transactions (DESIGN 4.5d). `KpfPair.propose` (P5 unilateral close, P6 liquidation)
//! moves the part into a `KpfPending` with a bond; `KpfPending.challenge` refutes it with counter-evidence, `cure` lets the
//! threatened side add the margin it needs, `finalize` settles it after the dispute period (a close at its quote, a liquidation as
//! forfeit and keep). Proposals and challenges are built by [`evidence`]: the transaction embeds the fill of a live KOB
//! `KobAsk` / `KobBid`, its counterparty (the executor buys the ask's tokens, or sells its own tokens into the bid) and the
//! token program's inputs and outputs, so that every input passes its own script. KOB's builder
//! (`kob_protocol::build::build_batch`) cannot be used for this: it assembles the transaction in a crate-private draft that
//! holds only KOB's own order and key inputs, not a foreign pair input.
//! [`kob`] reads live orders and token holders from their redeem scripts, checks them against a market (DESIGN 3.3, 4.5b)
//! and says why an order cannot serve. Supported: KOB's reference KCC-20 program (3 / 3 slots) with P2PK owners, plain
//! GTC and TWAP/DCA-interval orders at a fixed quote (IOC/FOK only in a market whose evidence life L is below 600); see `docs/TESTNET.md` for what is not.
//!

#[cfg(feature = "legacy")]
pub mod legacy;
#[cfg(feature = "legacy")]
pub use legacy::sim;
pub mod posobj;
pub mod post;
pub mod artifacts;
pub mod bond;
pub mod ledger;
pub mod build;
pub mod cite;
pub mod cmarket;
pub mod committee;
pub mod committee_artifacts;
pub mod committee_build;
pub mod committee_read;
pub mod backed;
pub mod backed_artifacts;
pub mod cross;
pub mod backed_row;
pub mod holding;
pub mod error;
pub mod evidence;
pub mod fixtures;
pub mod judge;
pub mod kob;
pub mod lock;
pub mod network;
pub mod oracle;
pub mod oracle_artifacts;
pub mod oracle_build;
pub mod payoff;
pub mod pending;
pub mod reserve;
pub mod state;
pub mod thin;
pub mod thin_artifacts;
pub mod thin_build;
pub mod thin_read;
pub mod tx;
pub mod bilateral;
pub mod bilateral_artifacts;
pub mod bilateral_build;
pub mod verify;
pub mod either;
pub mod either_artifacts;
pub mod either_build;
pub mod either_legs;
pub mod sort;
pub mod exit;
pub mod token;
pub mod token_artifacts;
pub mod option_artifacts;
pub mod option_behind;
pub mod option_legs;
pub mod option_build;
pub mod side;
pub mod token_build;
pub mod options;
pub mod option_search;
pub mod option_stmt;
pub mod silence_artifacts;
pub mod split;
pub mod hold_artifacts;
pub mod hold;
pub mod no_price;

pub use error::{Error, Result};
