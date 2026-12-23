//! The pinned compiled artifacts of the committee family (`docs/DESIGN-COMMITTEE.md`): the committee `KpfCommittee`, its
//! `KpfEpochTable`, `KpfExit` and `KpfCharge`, in `contracts/artifacts/committee/`, and `KpfOpenC`, `KpfPairC`,
//! `KpfPendingC`, `KpfPendingX` and `KpfCrossC` (the committee markets), in `contracts/legacy/artifacts/committee/`, each
//! directory with its own manifest and `SHA256SUMS`. `kpf-artifacts check` (and its test) recompiles them and fails on any
//! difference; regenerate with `CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --jobs 2 -- write`.

use std::sync::OnceLock;

use serde::Deserialize;
use silverscript_abi::SilAbiArtifact;

use crate::artifacts::Template;
use crate::cmarket::{CConsts, CKit};

const MANIFEST_JSON: &str = include_str!("../../../contracts/artifacts/committee/manifest.json");
const EPOCH_TABLE_JSON: &str = include_str!("../../../contracts/artifacts/committee/KpfEpochTable.json");
const EXIT_JSON: &str = include_str!("../../../contracts/artifacts/committee/KpfExit.json");
const COMMITTEE_JSON: &str = include_str!("../../../contracts/artifacts/committee/KpfCommittee.json");
const PENDING_JSON: &str = include_str!("../../../contracts/legacy/artifacts/committee/KpfPendingC.json");
const PAIR_JSON: &str = include_str!("../../../contracts/legacy/artifacts/committee/KpfPairC.json");
const OPEN_JSON: &str = include_str!("../../../contracts/legacy/artifacts/committee/KpfOpenC.json");
const CHARGE_JSON: &str = include_str!("../../../contracts/artifacts/committee/KpfCharge.json");
const PENDX_JSON: &str = include_str!("../../../contracts/legacy/artifacts/committee/KpfPendingX.json");
const CROSS_JSON: &str = include_str!("../../../contracts/legacy/artifacts/committee/KpfCrossC.json");

/// The four scripts of the committee itself: the committee, its epoch table, a stake on its way out, and the charge that a
/// member signed a false price. Their sources are in `contracts/committee/` (`thin_artifacts::source_path`) and their
/// artifacts in `contracts/artifacts/committee/`; the other five of the nine below are the committee markets', in
/// `contracts/legacy/`.
pub const COMMITTEE: [&str; 4] = ["KpfCommittee", "KpfEpochTable", "KpfExit", "KpfCharge"];

/// The nine artifacts by name, as embedded text (for digest checks).
pub fn artifact_texts() -> [(&'static str, &'static str); 9] {
    [
        ("KpfEpochTable", EPOCH_TABLE_JSON),
        ("KpfExit", EXIT_JSON),
        ("KpfCommittee", COMMITTEE_JSON),
        ("KpfPendingC", PENDING_JSON),
        ("KpfPairC", PAIR_JSON),
        ("KpfOpenC", OPEN_JSON),
        ("KpfCharge", CHARGE_JSON),
        ("KpfPendingX", PENDX_JSON),
        ("KpfCrossC", CROSS_JSON),
    ]
}

pub fn manifest_text() -> &'static str {
    MANIFEST_JSON
}

#[derive(Clone, Debug, Deserialize)]
pub struct CContract {
    pub source: String,
    pub source_sha256: String,
    pub artifact: String,
    pub artifact_sha256: String,
    pub template_hash: String,
    pub prefix_len: usize,
    pub suffix_len: usize,
    pub state_len: usize,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CTags {
    pub attest: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CManifest {
    pub format: String,
    pub compiler: String,
    pub contracts: std::collections::BTreeMap<String, CContract>,
    pub tags: CTags,
}

pub fn manifest() -> &'static CManifest {
    static M: OnceLock<CManifest> = OnceLock::new();
    M.get_or_init(|| serde_json::from_str(MANIFEST_JSON).expect("contracts/artifacts/committee/manifest.json"))
}

macro_rules! base {
    ($f:ident, $j:ident, $what:literal) => {
        pub fn $f() -> &'static SilAbiArtifact {
            static A: OnceLock<SilAbiArtifact> = OnceLock::new();
            A.get_or_init(|| serde_json::from_str($j).expect($what))
        }
    };
}
base!(epoch_table_base, EPOCH_TABLE_JSON, "KpfEpochTable.json");
base!(exit_base, EXIT_JSON, "KpfExit.json");
base!(committee_base, COMMITTEE_JSON, "KpfCommittee.json");
base!(pending_base, PENDING_JSON, "KpfPendingC.json");
base!(pair_base, PAIR_JSON, "KpfPairC.json");
base!(open_base, OPEN_JSON, "KpfOpenC.json");
base!(charge_base, CHARGE_JSON, "KpfCharge.json");
base!(pendx_base, PENDX_JSON, "KpfPendingX.json");
base!(cross_base, CROSS_JSON, "KpfCrossC.json");

/// The pinned templates of the cross-margin position and its pending claim, with the position's build constants.
pub fn xkit() -> &'static crate::cross::XKit {
    static K: OnceLock<crate::cross::XKit> = OnceLock::new();
    K.get_or_init(|| {
        let c = &kit().consts;
        let pending = Template::of("KpfPendingX", pendx_base());
        let consts = crate::cross::XConsts { pendx_tpl: pending.hash, epoch_table_tpl: c.epoch_table_tpl, epoch_table_pre: c.epoch_table_pre, epoch_table_suf: c.epoch_table_suf, attest_tag: c.attest_tag };
        crate::cross::XKit { cross: Template::of("KpfCrossC", cross_base()), pending, consts }
    })
}

/// The dispatch tag of `entry` in a pinned artifact (the 4 bytes a signature script pushes before the redeem script).
pub fn entry_tag(a: &SilAbiArtifact, entry: &str) -> [u8; 4] {
    *a.contracts.values().next().expect("one contract").entries[entry].dispatch_tag.as_bytes()
}

const DAY_MANIFEST_JSON: &str = include_str!("../../../contracts/artifacts/committee-day/manifest.json");
const DAY_COMMITTEE_JSON: &str = include_str!("../../../contracts/artifacts/committee-day/KpfCommitteeDay.json");
const DAY_TABLE_JSON: &str = include_str!("../../../contracts/artifacts/committee-day/KpfDayTable.json");
const DAY_NOTE_JSON: &str = include_str!("../../../contracts/artifacts/committee-day/KpfDayNote.json");
const DAY_EXIT_JSON: &str = include_str!("../../../contracts/artifacts/committee-day/KpfExit.json");
const DAY_CHARGE_JSON: &str = include_str!("../../../contracts/artifacts/committee-day/KpfCharge.json");

/// The committee that writes day tables (docs/DESIGN-OPTIONS.md 2.8): `KpfCommitteeDay`, its `KpfDayTable` and
/// `KpfDayNote`, and `KpfExit` and `KpfCharge` compiled again with its constants (a charge names its committee's script
/// by length, so the committee's charges and exits are its own). Its epoch tables are `KpfEpochTable`'s, unchanged.
/// Pinned in `contracts/artifacts/committee-day/`.
pub const COMMITTEE_DAY: [&str; 3] = ["KpfCommitteeDay", "KpfDayTable", "KpfDayNote"];

/// The day family's artifacts by name, as embedded text (for digest checks).
pub fn day_artifact_texts() -> [(&'static str, &'static str); 5] {
    [("KpfCommitteeDay", DAY_COMMITTEE_JSON), ("KpfDayTable", DAY_TABLE_JSON), ("KpfDayNote", DAY_NOTE_JSON), ("KpfExit", DAY_EXIT_JSON), ("KpfCharge", DAY_CHARGE_JSON)]
}

pub fn day_manifest_text() -> &'static str {
    DAY_MANIFEST_JSON
}

base!(day_committee_base, DAY_COMMITTEE_JSON, "committee-day/KpfCommitteeDay.json");
base!(day_table_base, DAY_TABLE_JSON, "committee-day/KpfDayTable.json");
base!(day_note_base, DAY_NOTE_JSON, "committee-day/KpfDayNote.json");
base!(day_exit_base, DAY_EXIT_JSON, "committee-day/KpfExit.json");
base!(day_charge_base, DAY_CHARGE_JSON, "committee-day/KpfCharge.json");

/// The committee whose every slash writes the committee's record of the refuted price (docs/DESIGN-STAKE-CAP.md 5.3,
/// docs/DESIGN-PQ.md 3.7): `KpfCommitteeStruck`, a day committee, its exit, its charge, and the seal it writes beside a
/// charge. Its epoch tables are `KpfEpochTable`'s, its day tables and notes the day family's, its record `KpfStruck`
/// (`hold_artifacts`). Pinned in `contracts/artifacts/committee-struck/`.
pub const COMMITTEE_STRUCK: [&str; 4] = ["KpfCommitteeStruck", "KpfExitStruck", "KpfChargeStruck", "KpfChargeSeal"];

/// The pinned templates of the committee that writes day tables.
pub struct DayKit {
    pub committee: Template,
    pub day_table: Template,
    pub day_note: Template,
    pub exit: Template,
    pub charge: Template,
    /// The day note's script before and after its state's hash (what `KpfDayTable` writes a note with, and what an
    /// option's price answer reads one by).
    pub note_pre: Vec<u8>,
    pub note_suf: Vec<u8>,
}

pub fn day_kit() -> &'static DayKit {
    static K: OnceLock<DayKit> = OnceLock::new();
    K.get_or_init(|| {
        let day_note = Template::of("KpfDayNote", day_note_base());
        // (The note's state is one push of 32 bytes: its script is what stands before the hash, the hash, and the rest.)
        let note_pre = [day_note.prefix.clone(), vec![0x20]].concat();
        let note_suf = day_note.suffix.clone();
        DayKit {
            committee: Template::of("KpfCommitteeDay", day_committee_base()),
            day_table: Template::of("KpfDayTable", day_table_base()),
            day_note,
            exit: Template::of("KpfExit", day_exit_base()),
            charge: Template::of("KpfCharge", day_charge_base()),
            note_pre,
            note_suf,
        }
    })
}

const STRUCK_MANIFEST_JSON: &str = include_str!("../../../contracts/artifacts/committee-struck/manifest.json");
const STRUCK_COMMITTEE_JSON: &str = include_str!("../../../contracts/artifacts/committee-struck/KpfCommitteeStruck.json");
const STRUCK_EXIT_JSON: &str = include_str!("../../../contracts/artifacts/committee-struck/KpfExitStruck.json");
const STRUCK_CHARGE_JSON: &str = include_str!("../../../contracts/artifacts/committee-struck/KpfChargeStruck.json");
const SEAL_JSON: &str = include_str!("../../../contracts/artifacts/committee-struck/KpfChargeSeal.json");

/// The struck family's artifacts by name, as embedded text (for digest checks).
pub fn struck_artifact_texts() -> [(&'static str, &'static str); 4] {
    [("KpfCommitteeStruck", STRUCK_COMMITTEE_JSON), ("KpfExitStruck", STRUCK_EXIT_JSON), ("KpfChargeStruck", STRUCK_CHARGE_JSON), ("KpfChargeSeal", SEAL_JSON)]
}

pub fn struck_manifest_text() -> &'static str {
    STRUCK_MANIFEST_JSON
}

base!(struck_committee_base, STRUCK_COMMITTEE_JSON, "committee-struck/KpfCommitteeStruck.json");
base!(struck_exit_base, STRUCK_EXIT_JSON, "committee-struck/KpfExitStruck.json");
base!(struck_charge_base, STRUCK_CHARGE_JSON, "committee-struck/KpfChargeStruck.json");
base!(seal_base, SEAL_JSON, "committee-struck/KpfChargeSeal.json");

/// The pinned templates of the committee whose slash writes the record of a refuted price. Its day tables and notes are
/// the day family's (`day_kit`), its record `hold_artifacts`'.
pub struct StruckKit {
    pub committee: Template,
    pub exit: Template,
    pub charge: Template,
    pub seal: Template,
}

pub fn struck_kit() -> &'static StruckKit {
    static K: OnceLock<StruckKit> = OnceLock::new();
    K.get_or_init(|| StruckKit {
        committee: Template::of("KpfCommitteeStruck", struck_committee_base()),
        exit: Template::of("KpfExitStruck", struck_exit_base()),
        charge: Template::of("KpfChargeStruck", struck_charge_base()),
        seal: Template::of("KpfChargeSeal", seal_base()),
    })
}

/// The pinned templates and the build constants they were compiled with.
pub fn kit() -> &'static CKit {
    static K: OnceLock<CKit> = OnceLock::new();
    K.get_or_init(|| {
        let (epoch_table, exit, committee, pending, pair, open) = (
            Template::of("KpfEpochTable", epoch_table_base()),
            Template::of("KpfExit", exit_base()),
            Template::of("KpfCommittee", committee_base()),
            Template::of("KpfPendingC", pending_base()),
            Template::of("KpfPairC", pair_base()),
            Template::of("KpfOpenC", open_base()),
        );
        let consts = CConsts {
            epoch_table_tpl: epoch_table.hash,
            epoch_table_pre: epoch_table.prefix.len() as i64,
            epoch_table_suf: epoch_table.suffix.len() as i64,
            attest_tag: entry_tag(epoch_table_base(), "attest"),
            exit_tpl: exit.hash,
            pending_tpl: pending.hash,
            pair_tpl: pair.hash,
        };
        let charge = Template::of("KpfCharge", charge_base());
        CKit { open, pair, pending, committee, epoch_table, exit, charge, consts }
    })
}
