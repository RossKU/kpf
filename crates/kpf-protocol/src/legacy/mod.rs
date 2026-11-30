//! The three earlier families: the KOB-evidence market (`KpfPair`, `KpfOpen`, `KpfPending`, `KpfLock`), the oracle
//! market (`KpfOpenO`, `KpfPairO`, `KpfPendingO`, `KpfBond`, `KpfStake`) and the committee family (`KpfCommittee`,
//! `KpfEpochTable`, `KpfExit`, `KpfCharge`, `KpfOpenC`, `KpfPairC`, `KpfPendingC`, `KpfCrossC`, `KpfPendingX`), with their
//! contracts under `contracts/legacy/`, but for the committee's own four (`committee_artifacts::COMMITTEE`), which are in
//! `contracts/committee/`. They work and are tested; the family being built is the thin one
//! (`contracts/*.sil`, `docs/DESIGN-COMMITTEE.md` 8a), which uses the committee's committee and epoch table until it has its
//! own. Every module of those families that the default build uses (the committee's, `cross`, `state`, the builders the
//! command line drives) is at the crate root; what is here is built only with the feature `legacy`, and the crate root
//! re-exports it under its old path.

pub mod sim;
