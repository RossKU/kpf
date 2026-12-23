//! Regenerates and checks the pinned compiled artifacts of `KpfPair` and `KpfOpen` (`contracts/legacy/artifacts/`).
//!
//! This is the only crate that links the SilverScript compiler (KOB's vendored v1.0.0, by path into `vendor/kob`).
//!
//! What is pinned (all under `contracts/legacy/artifacts/`):
//! - `KpfPair.json`, `KpfOpen.json`: the compiler's `SilAbiArtifact` of each contract, compiled with a fixed sample
//!   state (the template prefix and suffix, the ABI, the template hash);
//! - `manifest.json`: source and artifact digests, template hashes and cuts, and the `KobAsk` / `KobBid` evidence
//!   templates (hash, prefix and suffix length) that `KpfPair` is built with;
//! - `SHA256SUMS`: digests of the sources and of all of the above.
//!
//! Regenerate after any change to a contract (or the compiler pin) with
//! `CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --jobs 2 -- write`; `check` (and `cargo test -p kpf-artifacts`) fails
//! on any difference between a fresh compile and the committed files.

use std::path::{Path, PathBuf};

use kpf_protocol::artifacts::{template_hash_of, KobConsts};
use kpf_protocol::state::{Lock, Market, Open, Pair, Pending, KIND_LIQ, LONG};
use kpf_protocol::thin_artifacts::source_path;
use kpf_protocol::tx::pubkey_of;
use serde_json::json;
use sha2::{Digest, Sha256};
use silverscript_abi::{ArtifactValue, SilAbiArtifact};
use silverscript_lang::compiler::{compile_to_sil_abi_artifact_with_options, CompileOptions};

/// The commit of the KOB checkout the compiler and the evidence templates come from (`docs/README.md`).
pub const KOB_COMMIT: &str = "ed16148";

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("KPF root")
}

fn read_norm(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display())).replace("\r\n", "\n")
}

pub fn sha256_hex(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

fn b32(b: [u8; 32]) -> ArtifactValue {
    ArtifactValue::Bytes(b.to_vec())
}
fn int(v: i64) -> ArtifactValue {
    ArtifactValue::Int(v)
}

fn compile(name: &str, src: &str, ctor: &[ArtifactValue]) -> SilAbiArtifact {
    compile_to_sil_abi_artifact_with_options(src, ctor, CompileOptions::default()).unwrap_or_else(|e| panic!("compile {name}: {e:?}"))
}

/// The options the scripts of the library of the live forms are compiled with: the compiler's shorter bytecode of the
/// same effect (docs/SIZE-V23.md). The committee's scripts and the legacy families keep `CompileOptions::default()`.
pub const LIBRARY_OPTIONS: CompileOptions = CompileOptions { allow_entrypoint_return: false, record_debug_infos: false, optimize_size: true };
/// How a manifest names `LIBRARY_OPTIONS`.
const LIBRARY_OPTIONS_TEXT: &str = "CompileOptions { optimize_size: true }";

/// A script of the library of the live forms, compiled with `LIBRARY_OPTIONS`.
fn compile_lib(name: &str, src: &str, ctor: &[ArtifactValue]) -> SilAbiArtifact {
    compile_to_sil_abi_artifact_with_options(src, ctor, LIBRARY_OPTIONS).unwrap_or_else(|e| panic!("compile {name}: {e:?}"))
}

/// The bytes of the script a source compiles to, each value of its constructor a sample of its type (the version, the
/// last, 1): the last phase's measure of what a change to a source gives, before anything is pinned.
pub fn size_of(path: &Path) -> usize {
    sample_of(path).len()
}

/// The bytes `size_of` counts, in hex (to look at what a source compiles to).
pub fn hex_of(path: &Path) -> String {
    sample_of(path).iter().map(|x| format!("{x:02x}")).collect()
}

fn sample_of(path: &Path) -> Vec<u8> {
    let src = read_norm(path);
    let head = src[src.find("\ncontract ").expect("a contract")..].split_once('(').expect("a constructor").1;
    let ctor: Vec<ArtifactValue> = head
        .split_once(')')
        .expect("a constructor")
        .0
        .split(',')
        .map(|p| match p.trim().strip_prefix("byte[").and_then(|r| r.split_once(']')) {
            Some((n, _)) => ArtifactValue::Bytes(vec![7; n.parse().expect("a length")]),
            None => ArtifactValue::Int(1),
        })
        .collect();
    let a = compile_lib(&path.display().to_string(), &src, &ctor);
    a.contracts.values().next().expect("one contract").compiled.bytecode.clone()
}

fn sample_market() -> Market {
    Market {
        token_cov_id: kaspa_hash([0xc1; 32]),
        token_tpl_hash: kaspa_hash([0xc2; 32]),
        ext: kaspa_hash([0xc3; 32]),
        tpl_prefix_len: 1,
        tpl_suffix_len: 1,
        scale: 1_000_000,
        mmr_bps: 500,
        k_bps: 10_000,
        min_rest_daa: 600,
        liq_fee_bps: 50,
        keeper_fee_min: 1_000_000,
        min_size: 1_000_000,
        carrier: 20_000_000,
        idle_daa: 77_760_000,
        price_max: 100_000_000_000_000,
        bond_bps: 300,
        bond_min: 500_000_000,
        kc_bps: 10_000,
        g_bps: 200,
        challenge_daa: 6_000,
        min_evidence_life: 864_000,
        lock_bps: 11_000,
        dispute_daa: 6_600,
        grace_daa: 1_200,
    }
}

fn kaspa_hash(b: [u8; 32]) -> kaspa_consensus_core::Hash {
    kaspa_consensus_core::Hash::from_bytes(b)
}

/// The template facts of a compiled artifact: (hash, prefix length, suffix length).
fn facts(a: &SilAbiArtifact) -> ([u8; 32], i64, i64) {
    let c = &a.contracts.values().next().expect("one contract").compiled;
    let (pre, _, suf) = c.script_parts(&c.bytecode).expect("state span");
    assert_eq!(template_hash_of(pre, suf), c.template_hash, "template hash formula");
    (c.template_hash, pre.len() as i64, suf.len() as i64)
}

/// Everything `write` puts on disk, as (path relative to `contracts/`, content).
pub fn generate() -> Vec<(String, String)> {
    let r = root();
    let kob = r.join("vendor/kob/contracts/orders");
    let ask_src = read_norm(&kob.join("KobAsk.sil"));
    let bid_src = read_norm(&kob.join("KobBid.sil"));
    let pair_src = read_norm(&r.join("contracts/legacy/KpfPair.sil"));
    let open_src = read_norm(&r.join("contracts/legacy/KpfOpen.sil"));
    let pending_src = read_norm(&r.join("contracts/legacy/KpfPending.sil"));
    let lock_src = read_norm(&r.join("contracts/legacy/KpfLock.sil"));
    let m = sample_market();

    // KobAsk / KobBid: any valid constructor; the template does not depend on the state.
    let ask = compile(
        "KobAsk",
        &ask_src,
        &[
            vec![b32([3; 32]), b32(m.token_cov_id.as_bytes()), b32(m.token_tpl_hash.as_bytes())],
            [1, 1, m.scale, 1, 250_000_000, 0, 0, 0, 1_000_000_000_000, 0, 0, 0, 0, 0, 1, 10].map(int).to_vec(),
            vec![b32(m.ext.as_bytes())],
        ]
        .concat(),
    );
    let bid = compile(
        "KobBid",
        &bid_src,
        &[
            vec![b32([3; 32]), b32(m.token_cov_id.as_bytes()), b32(m.token_tpl_hash.as_bytes()), int(1), int(1), b32(m.ext.as_bytes())],
            [m.scale, 1_000_000, 250_000_000, 0, 0, 0, 1_000_000_000_000, 0, 0, 20_000_000, 0, 0, 0, 0, 1].map(int).to_vec(),
        ]
        .concat(),
    );
    let (at, ap, asf) = facts(&ask);
    let (bt, bp, bsf) = facts(&bid);
    let kc = KobConsts { ask_tpl: at, ask_pre: ap, ask_suf: asf, bid_tpl: bt, bid_pre: bp, bid_suf: bsf };

    let (k1, k2, k3) = (pubkey_of(&[1; 32]).unwrap(), pubkey_of(&[2; 32]).unwrap(), pubkey_of(&[3; 32]).unwrap());
    // KpfLock first: its template hash is a build constant of KpfPending (DESIGN 4.5f; it needs no pending template).
    let sample_lock = Lock {
        owner: k3,
        status: 1,
        m: m.clone(),
        claim_id: kaspa_hash([0x2d; 32]),
        kind: KIND_LIQ,
        side: LONG,
        n: 1_000_000_000,
        bl: 900_000_000,
        bs: 1_200_000_000,
        quote: 940_000_000,
        clock: 1,
        cover: 300_000_000_000,
        victim: k1,
    };
    let lock = compile("KpfLock", &lock_src, &sample_lock.ctor_with(&kc));
    let (lt, _, _) = facts(&lock);
    // KpfPending next: its template hash is a build constant of KpfPair (DESIGN 4.5d; no cycle, it needs no pair
    // template).
    let sample_pending = Pending {
        m: m.clone(),
        kind: KIND_LIQ,
        side: LONG,
        n: 1_000_000_000,
        bl: 900_000_000,
        bs: 1_200_000_000,
        quote: 940_000_000,
        cure_bound: 893_000_000,
        fee: 4_700_000_000,
        bond: 9_000_000_000,
        refund: 9_000_000_000,
        visible_until: 87_000_000,
        offer: 0,
        entry: 1_000_000_000,
        long_key: k1,
        short_key: k2,
        long_ask: 0,
        long_min: 0,
        long_tip: 0,
        short_bid: 0,
        short_min: 0,
        short_tip: 0,
        since: 1,
        proposer_key: k3,
        restore_hash: [0x2a; 32],
        cure_hash: [0x2b; 32],
        forfeit_hash: [0x2c; 32],
    };
    let pending = compile("KpfPending", &pending_src, &sample_pending.ctor_with(&kc, lt));
    let (wt, _, _) = facts(&pending);
    let sample_pair = Pair {
        m: m.clone(),
        size: 1_000_000_000,
        bl: 900_000_000,
        bs: 1_200_000_000,
        entry: 1_000_000_000,
        long_key: k1,
        short_key: k2,
        long_ask: 0,
        long_min: 0,
        long_tip: 0,
        short_bid: 0,
        short_min: 0,
        short_tip: 0,
        tag_l: kaspa_hash([0x1a; 32]),
        tag_s: kaspa_hash([0x1b; 32]),
        since: 0,
    };
    let pair = compile("KpfPair", &pair_src, &sample_pair.ctor_with(&kc, wt));
    let (pt, _, _) = facts(&pair);
    let sample_open = Open {
        m: m.clone(),
        side: LONG,
        owner: k1,
        size_left: 2_000_000_000,
        limit: 1_050_000_000,
        my_rate: 100_000_000,
        min_counter_rate: 150_000_000,
        min_fill: 100_000_000,
        tip: 1_000_000,
        active_from: 0,
        expiry_daa: 1_000_000_000,
    };
    let open = compile("KpfOpen", &open_src, &sample_open.ctor_with(pt));

    let json = |a: &SilAbiArtifact| format!("{}\n", serde_json::to_string(a).expect("artifact json"));
    let (pair_json, open_json, pending_json, lock_json) = (json(&pair), json(&open), json(&pending), json(&lock));
    let contract = |src: &str, file: &str, a: &SilAbiArtifact, art_json: &str| {
        let c = &a.contracts.values().next().expect("one contract").compiled;
        let (hash, pre, suf) = facts(a);
        let text = match file {
            "KpfPair.json" => &pair_src,
            "KpfOpen.json" => &open_src,
            "KpfLock.json" => &lock_src,
            _ => &pending_src,
        };
        json!({
            "source": src, "source_sha256": sha256_hex(text.as_bytes()),
            "artifact": file, "artifact_sha256": sha256_hex(art_json.as_bytes()),
            "template_hash": hex(&hash), "prefix_len": pre, "suffix_len": suf, "state_len": c.state_span.len,
        })
    };
    let kobc = |src: &str, text: &str, f: ([u8; 32], i64, i64)| {
        json!({ "source": src, "source_sha256": sha256_hex(text.as_bytes()), "template_hash": hex(&f.0), "prefix_len": f.1, "suffix_len": f.2 })
    };
    let manifest = json!({
        "format": "kpf-artifacts/1",
        "compiler": format!("silverscript-lang (vendor/kob @ {KOB_COMMIT}, SilverScript v1.0.0), CompileOptions::default(); {}", pair.compiler_version),
        "regenerate": "CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --jobs 2 -- write",
        "kob_commit": KOB_COMMIT,
        "kob_ask": kobc("contracts/orders/KobAsk.sil", &ask_src, (at, ap, asf)),
        "kob_bid": kobc("contracts/orders/KobBid.sil", &bid_src, (bt, bp, bsf)),
        "kpf_pair": contract("contracts/legacy/KpfPair.sil", "KpfPair.json", &pair, &pair_json),
        "kpf_open": contract("contracts/legacy/KpfOpen.sil", "KpfOpen.json", &open, &open_json),
        "kpf_pending": contract("contracts/legacy/KpfPending.sil", "KpfPending.json", &pending, &pending_json),
        "kpf_lock": contract("contracts/legacy/KpfLock.sil", "KpfLock.json", &lock, &lock_json),
    });
    let manifest_text = format!("{}\n", serde_json::to_string_pretty(&manifest).expect("manifest"));
    let sums = [
        ("legacy/KpfPair.sil", pair_src.clone()),
        ("legacy/KpfOpen.sil", open_src.clone()),
        ("legacy/KpfPending.sil", pending_src.clone()),
        ("legacy/KpfLock.sil", lock_src.clone()),
        ("legacy/artifacts/KpfPair.json", pair_json.clone()),
        ("legacy/artifacts/KpfOpen.json", open_json.clone()),
        ("legacy/artifacts/KpfPending.json", pending_json.clone()),
        ("legacy/artifacts/KpfLock.json", lock_json.clone()),
        ("legacy/artifacts/manifest.json", manifest_text.clone()),
    ]
    .iter()
    .map(|(p, t)| format!("{}  {p}\n", sha256_hex(t.as_bytes())))
    .collect::<String>();
    let mut files = vec![
        ("legacy/artifacts/KpfPair.json".into(), pair_json),
        ("legacy/artifacts/KpfOpen.json".into(), open_json),
        ("legacy/artifacts/KpfPending.json".into(), pending_json),
        ("legacy/artifacts/KpfLock.json".into(), lock_json),
        ("legacy/artifacts/manifest.json".into(), manifest_text),
        ("legacy/artifacts/SHA256SUMS".into(), sums),
    ];
    files.extend(generate_oracle(&r));
    files.extend(generate_committee(&r));
    let day = generate_committee_day(&r);
    let note = day_note_parts(&day);
    // (The committee whose slash writes the record of a refuted price pins the day table and the record as this compile
    // writes them.)
    let hold = generate_hold(&r);
    files.extend(generate_committee_struck(&r, &day, &hold));
    files.extend(day);
    // (The families compiled after the default library's scripts hold the address of its `KpfPriceCite`, and the
    // 171-byte family's `KpfResWriteExpiry` the fee pool's script, as this compile writes them, not as they are pinned:
    // one `write` after a change of either leaves nothing stale. Review IR10-9.)
    let thin = generate_thin(&r);
    let cite = fresh_code(&thin, "KpfPriceCite");
    let pool = fresh_code(&thin, "KpfFeePool");
    files.extend(thin);
    files.extend(generate_bilateral(&r, &cite));
    files.extend(generate_either(&r, &cite));
    files.extend(generate_token(&r, &cite));
    // (The ends of an option position hold the addresses of the companion's parts, compiled before them: `risk_spks`.)
    let risk = risk_spks(&r, "KpfBiRiskOption");
    files.extend(generate_option(&r, &cite, &note, &risk));
    files.extend(generate_option2(&r, &risk_spks(&r, "KpfBiRiskOptionLegs")));
    files.extend(generate_option3(&r, &risk));
    files.extend(generate_silence(&r, &cite, &note));
    files.extend(hold);
    let code_in = |path: String| -> Vec<u8> {
        let (_, text) = files.iter().find(|(p, _)| *p == path).unwrap_or_else(|| panic!("{path} is written before the parts"));
        let a: SilAbiArtifact = serde_json::from_str(text).unwrap_or_else(|e| panic!("{path}: {e}"));
        a.contracts.values().next().expect("one contract").compiled.bytecode.clone()
    };
    let (book, take, written) = (code_in("artifacts/either/KpfOrderMatchBehind.json".into()), code_in("artifacts/either/KpfResTakeLeg.json".into()), code_in("artifacts/option3/KpfResTakeOption.json".into()));
    files.extend(generate_split(&r, &note, &book, &take, &written));
    files.extend(generate_backed(&r, &cite, &pool));
    files
}

/// The eleven scripts of token collateral: the five of the form of both margins in the position, step T1
/// (docs/DESIGN-TOKEN-LIVE.md, 3 and "As built, T1": the deposit, the end's statement and its two answers, and the
/// vault note's payment), then the three of the 249 form, step T2 (4 and "As built, T2": its deposit, its end's
/// statement and the end's answer; T1's price answer and payment serve both forms), then the two of a withdrawal of a
/// token position of both margins, step T3.1 ("T3 design": its statement and its end's answer), and the hand-over of a
/// token position of the 249 form, step T3.3, pinned under
/// `contracts/artifacts/token/` with a manifest and `SHA256SUMS` of their own, so that no built script's pinned bytes
/// move. Each is compiled as a library holds it (version 1); `KpfBiAnswerPriceToken` with the address of the default
/// library's `KpfPriceCite`, as `KpfBiAnswerPrice` is.
pub const TOKEN: [&str; 11] = ["KpfBiDepositToken", "KpfBiStateToken", "KpfBiAnswerCloseToken", "KpfBiAnswerPriceToken", "KpfBiPayVaultNote", "KpfBiDepositTokenBehind", "KpfBiStateTokenBehind", "KpfBiAnswerCloseTokenBehind", "KpfBiStateTokenWithdraw", "KpfBiAnswerWithdrawToken", "KpfBiHandOverTokenBehind"];

fn generate_token(r: &Path, cite: &[u8]) -> Vec<(String, String)> {
    let srcs: Vec<String> = TOKEN.iter().map(|n| read_norm(&r.join("contracts").join(source_path(n)))).collect();
    let cite = kpf_protocol::tx::p2sh_spk(cite);
    let cite_spk = [ArtifactValue::Bytes([&cite.version().to_le_bytes()[..], cite.script()].concat()), ArtifactValue::Int(1)];
    let arts: Vec<SilAbiArtifact> = TOKEN.iter().zip(&srcs).map(|(n, s)| compile_lib(n, s, if *n == "KpfBiAnswerPriceToken" { &cite_spk } else { &[ArtifactValue::Int(1)] })).collect();
    let jsons: Vec<String> = arts.iter().map(|a| format!("{}\n", serde_json::to_string(a).expect("artifact json"))).collect();
    let code_len = |a: &SilAbiArtifact| a.contracts.values().next().expect("one contract").compiled.bytecode.len();
    let mut contracts = serde_json::Map::new();
    for (i, n) in TOKEN.iter().enumerate() {
        contracts.insert(
            n.to_string(),
            json!({
                "source": format!("contracts/{}", source_path(n)), "source_sha256": sha256_hex(srcs[i].as_bytes()),
                "artifact": format!("{n}.json"), "artifact_sha256": sha256_hex(jsons[i].as_bytes()),
                "script_len": code_len(&arts[i]),
            }),
        );
    }
    let manifest = json!({
        "format": "kpf-artifacts/token-1",
        "compiler": format!("silverscript-lang (vendor/kob @ {KOB_COMMIT}, SilverScript v1.0.0), {LIBRARY_OPTIONS_TEXT}; {}", arts[0].compiler_version),
        "regenerate": "CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --jobs 2 -- write",
        "contracts": contracts,
    });
    let manifest_text = format!("{}\n", serde_json::to_string_pretty(&manifest).expect("manifest"));
    let mut sums = String::new();
    for (i, n) in TOKEN.iter().enumerate() {
        sums.push_str(&format!("{}  {}\n", sha256_hex(srcs[i].as_bytes()), source_path(n)));
    }
    for (i, n) in TOKEN.iter().enumerate() {
        sums.push_str(&format!("{}  artifacts/token/{n}.json\n", sha256_hex(jsons[i].as_bytes())));
    }
    sums.push_str(&format!("{}  artifacts/token/manifest.json\n", sha256_hex(manifest_text.as_bytes())));
    let mut files: Vec<(String, String)> = TOKEN.iter().zip(jsons).map(|(n, j)| (format!("artifacts/token/{n}.json"), j)).collect();
    files.push(("artifacts/token/manifest.json".into(), manifest_text));
    files.push(("artifacts/token/SHA256SUMS".into(), sums));
    files
}

/// The day note's script before and after its state's hash (`NOTE_PRE`, `NOTE_SUF` of the option price answer), read
/// from the committee-day manifest this compile writes.
fn day_note_parts(files: &[(String, String)]) -> (Vec<u8>, Vec<u8>) {
    let (_, text) = files.iter().find(|(p, _)| p == "artifacts/committee-day/manifest.json").expect("the committee-day manifest");
    let m: serde_json::Value = serde_json::from_str(text).expect("manifest");
    let unhex = |s: &str| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex")).collect::<Vec<u8>>();
    (unhex(m["note"]["pre"].as_str().expect("note pre")), unhex(m["note"]["suf"].as_str().expect("note suf")))
}

/// The seven scripts of options on the live forms, step O1 (docs/DESIGN-OPTIONS.md 3.1: `option_artifacts::OPTION`),
/// pinned under `contracts/artifacts/option/` with a manifest and `SHA256SUMS` of their own, so that no built script's
/// pinned bytes move. Each is compiled as a library holds it (version 1): `KpfBiAnswerPriceOption` with the address of
/// the default library's `KpfPriceCite` and the day note's script around its state (`note`), the two ends with the
/// address of `KpfBiRiskOption`, compiled before them.
fn generate_option(r: &Path, cite: &[u8], note: &(Vec<u8>, Vec<u8>), risk: &[ArtifactValue; 4]) -> Vec<(String, String)> {
    let names = kpf_protocol::option_artifacts::OPTION;
    let srcs: Vec<String> = names.iter().map(|n| read_norm(&r.join("contracts").join(source_path(n)))).collect();
    let spk_of = |code: &[u8]| {
        let spk = kpf_protocol::tx::p2sh_spk(code);
        ArtifactValue::Bytes([&spk.version().to_le_bytes()[..], spk.script()].concat())
    };
    let mut arts: Vec<SilAbiArtifact> = vec![];
    for (n, s) in names.iter().zip(&srcs) {
        let ctor: Vec<ArtifactValue> = match *n {
            "KpfBiAnswerPriceOption" => vec![spk_of(cite), ArtifactValue::Bytes(note.0.clone()), ArtifactValue::Bytes(note.1.clone()), ArtifactValue::Int(1)],
            "KpfBiAnswerCloseOption" => close_ctor(risk),
            "KpfBiAnswerWithdrawOption" => withdraw_ctor(risk),
            _ => vec![ArtifactValue::Int(1)],
        };
        arts.push(compile_lib(n, s, &ctor));
    }
    let jsons: Vec<String> = arts.iter().map(|a| format!("{}\n", serde_json::to_string(a).expect("artifact json"))).collect();
    let code_len = |a: &SilAbiArtifact| a.contracts.values().next().expect("one contract").compiled.bytecode.len();
    let mut contracts = serde_json::Map::new();
    for (i, n) in names.iter().enumerate() {
        contracts.insert(
            n.to_string(),
            json!({
                "source": format!("contracts/{}", source_path(n)), "source_sha256": sha256_hex(srcs[i].as_bytes()),
                "artifact": format!("{n}.json"), "artifact_sha256": sha256_hex(jsons[i].as_bytes()),
                "script_len": code_len(&arts[i]),
            }),
        );
    }
    let manifest = json!({
        "format": "kpf-artifacts/option-1",
        "compiler": format!("silverscript-lang (vendor/kob @ {KOB_COMMIT}, SilverScript v1.0.0), {LIBRARY_OPTIONS_TEXT}; {}", arts[0].compiler_version),
        "regenerate": "CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --jobs 2 -- write",
        "contracts": contracts,
    });
    let manifest_text = format!("{}\n", serde_json::to_string_pretty(&manifest).expect("manifest"));
    let mut sums = String::new();
    for (i, n) in names.iter().enumerate() {
        sums.push_str(&format!("{}  {}\n", sha256_hex(srcs[i].as_bytes()), source_path(n)));
    }
    for (i, n) in names.iter().enumerate() {
        sums.push_str(&format!("{}  artifacts/option/{n}.json\n", sha256_hex(jsons[i].as_bytes())));
    }
    sums.push_str(&format!("{}  artifacts/option/manifest.json\n", sha256_hex(manifest_text.as_bytes())));
    let mut files: Vec<(String, String)> = names.iter().zip(jsons).map(|(n, j)| (format!("artifacts/option/{n}.json"), j)).collect();
    files.push(("artifacts/option/manifest.json".into(), manifest_text));
    files.push(("artifacts/option/SHA256SUMS".into(), sums));
    files
}

/// The four scripts of options of step O2 (docs/DESIGN-OPTIONS.md 3.4, "As built, O2": `option_artifacts::OPTION_LEGS`),
/// pinned under `contracts/artifacts/option2/` with a manifest and `SHA256SUMS` of their own, so that none of the seven's
/// pinned bytes move. Each is compiled as a library holds it (version 1): the companion of several legs first, then the
/// two ends with its address; the withdrawal's end from `KpfBiAnswerWithdrawOption`'s source; the merge with the day
/// note's script around its state (`note`), whose `drop` reads a day note.
fn generate_option2(r: &Path, risk: &[ArtifactValue; 4]) -> Vec<(String, String)> {
    let names = kpf_protocol::option_artifacts::OPTION_LEGS;
    let src_of = |n: &str| format!("{}.sil", kpf_protocol::option_artifacts::source_of(n));
    let srcs: Vec<String> = names.iter().map(|n| read_norm(&r.join("contracts").join(src_of(n)))).collect();
    let arts: Vec<SilAbiArtifact> = names
        .iter()
        .zip(&srcs)
        .map(|(n, s)| match *n {
            "KpfBiAnswerCloseOptionLegs" => compile_lib(n, s, &close_ctor(risk)),
            "KpfBiAnswerWithdrawOptionLegs" => compile_lib(n, s, &withdraw_ctor(risk)),
            _ => compile_lib(n, s, &[ArtifactValue::Int(1)]),
        })
        .collect();
    let jsons: Vec<String> = arts.iter().map(|a| format!("{}\n", serde_json::to_string(a).expect("artifact json"))).collect();
    let code_len = |a: &SilAbiArtifact| a.contracts.values().next().expect("one contract").compiled.bytecode.len();
    let mut contracts = serde_json::Map::new();
    for (i, n) in names.iter().enumerate() {
        contracts.insert(
            n.to_string(),
            json!({
                "source": format!("contracts/{}", src_of(n)), "source_sha256": sha256_hex(srcs[i].as_bytes()),
                "artifact": format!("{n}.json"), "artifact_sha256": sha256_hex(jsons[i].as_bytes()),
                "script_len": code_len(&arts[i]),
            }),
        );
    }
    let manifest = json!({
        "format": "kpf-artifacts/option2-1",
        "compiler": format!("silverscript-lang (vendor/kob @ {KOB_COMMIT}, SilverScript v1.0.0), {LIBRARY_OPTIONS_TEXT}; {}", arts[0].compiler_version),
        "regenerate": "CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --jobs 2 -- write",
        "contracts": contracts,
    });
    let manifest_text = format!("{}\n", serde_json::to_string_pretty(&manifest).expect("manifest"));
    let mut sums = String::new();
    for (i, n) in names.iter().enumerate() {
        sums.push_str(&format!("{}  {}\n", sha256_hex(srcs[i].as_bytes()), src_of(n)));
    }
    for (i, n) in names.iter().enumerate() {
        sums.push_str(&format!("{}  artifacts/option2/{n}.json\n", sha256_hex(jsons[i].as_bytes())));
    }
    sums.push_str(&format!("{}  artifacts/option2/manifest.json\n", sha256_hex(manifest_text.as_bytes())));
    let mut files: Vec<(String, String)> = names.iter().zip(jsons).map(|(n, j)| (format!("artifacts/option2/{n}.json"), j)).collect();
    files.push(("artifacts/option2/manifest.json".into(), manifest_text));
    files.push(("artifacts/option2/SHA256SUMS".into(), sums));
    files
}

/// The entries of a source by name and where each stands: a source of `contracts/` writes each `    entry NAME(` at the
/// contract's own indentation, and ends it with a line of `    }`.
fn entries_in(src: &str) -> Vec<(&str, usize, usize)> {
    let mut out = vec![];
    let mut at = 0;
    while let Some(i) = src[at..].find("\n    entry ").map(|i| at + i) {
        let name = &src[i + 11..i + 11 + src[i + 11..].find('(').expect("an entry's arguments")];
        let end = i + src[i..].find("\n    }\n").expect("the entry ends") + 7;
        out.push((name, i, end));
        at = end - 1;
    }
    out
}

/// A source with the entries `keep` and `release` alone (every entry where `keep` is empty): the others are cut out whole,
/// and nothing else of the text moves.
fn with_entries(src: &str, keep: &[&str]) -> String {
    let mut out = src.to_string();
    if keep.is_empty() {
        return out;
    }
    let all = entries_in(src);
    assert!(keep.iter().all(|k| all.iter().any(|(n, _, _)| n == k)), "the source has the entries {keep:?}");
    for (name, a, z) in all.into_iter().rev() {
        if !keep.contains(&name) && name != "release" {
            out.replace_range(a..z, "\n");
        }
    }
    out
}

/// A part of a source (docs/DESIGN-SPLIT.md), compiled as a library holds it: its entries, `lead` the source's own
/// constants, its case where it has one, and the version 1.
fn compile_part(r: &Path, part: &kpf_protocol::split::Part, lead: &[ArtifactValue]) -> (String, SilAbiArtifact) {
    let src = read_norm(&r.join(format!("contracts/{}.sil", part.source)));
    let ctor: Vec<ArtifactValue> = lead.iter().cloned().chain(part.case.map(ArtifactValue::Int)).chain([ArtifactValue::Int(1)]).collect();
    let a = compile_lib(part.name, &with_entries(&src, part.entries), &ctor);
    (src, a)
}

fn spk_arg(code: &[u8]) -> ArtifactValue {
    let spk = kpf_protocol::tx::p2sh_spk(code);
    ArtifactValue::Bytes([&spk.version().to_le_bytes()[..], spk.script()].concat())
}

fn code_of(a: &SilAbiArtifact) -> &[u8] {
    &a.contracts.values().next().expect("one contract").compiled.bytecode
}

/// The addresses of the four parts of a companion, by case: plain, cut, search and all.
fn risk_spks(r: &Path, source: &str) -> [ArtifactValue; 4] {
    let v: Vec<ArtifactValue> = kpf_protocol::split::PARTS.iter().filter(|p| p.source == source).map(|p| spk_arg(code_of(&compile_part(r, p, &[]).1))).collect();
    v.try_into().expect("a companion has four parts")
}

/// The constants of the end of a close or a whole liquidation, which reads the head of the companion's plain part, of
/// its proof or of its whole search; and of the end of a withdrawal or a step, which reads the plain part's or the cut's.
fn close_ctor(risk: &[ArtifactValue; 4]) -> Vec<ArtifactValue> {
    vec![risk[0].clone(), risk[2].clone(), risk[3].clone(), ArtifactValue::Int(1)]
}
fn withdraw_ctor(risk: &[ArtifactValue; 4]) -> Vec<ArtifactValue> {
    vec![risk[0].clone(), risk[1].clone(), ArtifactValue::Int(1)]
}

/// The parts of the sources that are compiled into several scripts, and the two scripts of their own the split made
/// (docs/DESIGN-SPLIT.md: `kpf_protocol::split`), pinned under `contracts/artifacts/split/` with a manifest and
/// `SHA256SUMS` of their own. A manifest's entry says the source, its entries and its case. `book` and `take` are the
/// match and the take of a market's one book, `written` the take of a written option: the firm end of each book holds the
/// addresses of its two.
fn generate_split(r: &Path, note: &(Vec<u8>, Vec<u8>), book: &[u8], take: &[u8], written: &[u8]) -> Vec<(String, String)> {
    let int = ArtifactValue::Int;
    let mut contracts = serde_json::Map::new();
    let mut sums = vec![];
    let mut files: Vec<(String, String)> = vec![];
    let mut match_written: Vec<u8> = vec![];
    let mut compiler = String::new();
    let mut seen: Vec<String> = vec![];
    let mut put = |name: &str, source: &str, src: &str, a: &SilAbiArtifact, entries: &[&str], case: Option<i64>| {
        let text = format!("{}\n", serde_json::to_string(a).expect("artifact json"));
        let mut entry = json!({
            "source": format!("contracts/{source}.sil"), "source_sha256": sha256_hex(src.as_bytes()),
            "artifact": format!("{name}.json"), "artifact_sha256": sha256_hex(text.as_bytes()),
            "script_len": code_of(a).len(),
        });
        if !entries.is_empty() {
            entry["entries"] = json!(entries);
        }
        if let Some(c) = case {
            entry["case"] = json!(c);
        }
        contracts.insert(name.to_string(), entry);
        if !seen.contains(&source.to_string()) {
            seen.push(source.to_string());
            sums.push(format!("{}  {source}.sil\n", sha256_hex(src.as_bytes())));
        }
        files.push((format!("artifacts/split/{name}.json"), text));
    };
    for p in kpf_protocol::split::PARTS.iter() {
        let lead: Vec<ArtifactValue> = match (p.name, p.source) {
            ("KpfOrderEndFirmBehind", _) => vec![spk_arg(book), spk_arg(take), int(201)],
            ("KpfOrderEndFirmOption", _) => vec![spk_arg(&match_written), spk_arg(written), int(228)],
            (_, "KpfOrderMatchBehindOption") => vec![spk_arg(written)],
            (_, "KpfBiMergeOption") => vec![ArtifactValue::Bytes(note.0.clone()), ArtifactValue::Bytes(note.1.clone())],
            _ => vec![],
        };
        let (src, a) = compile_part(r, p, &lead);
        if p.name == "KpfOrderMatchWrittenOption" {
            match_written = code_of(&a).to_vec();
        }
        compiler.clone_from(&a.compiler_version);
        put(p.name, p.source, &src, &a, p.entries, p.case);
    }
    for n in kpf_protocol::split::OWN {
        let src = read_norm(&r.join(format!("contracts/{n}.sil")));
        let a = compile_lib(n, &src, &[int(1)]);
        put(n, n, &src, &a, &[], None);
    }
    let manifest = json!({
        "format": "kpf-artifacts/split-1",
        "compiler": format!("silverscript-lang (vendor/kob @ {KOB_COMMIT}, SilverScript v1.0.0), {LIBRARY_OPTIONS_TEXT}; {compiler}"),
        "regenerate": "CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --jobs 2 -- write",
        "contracts": contracts,
    });
    let manifest_text = format!("{}\n", serde_json::to_string_pretty(&manifest).expect("manifest"));
    let mut sums: String = sums.concat();
    for (p, t) in &files {
        sums.push_str(&format!("{}  {p}\n", sha256_hex(t.as_bytes())));
    }
    sums.push_str(&format!("{}  artifacts/split/manifest.json\n", sha256_hex(manifest_text.as_bytes())));
    files.push(("artifacts/split/manifest.json".into(), manifest_text));
    files.push(("artifacts/split/SHA256SUMS".into(), sums));
    files
}

/// The seven scripts of options of step O3, the holder behind its reserve (O3a, docs/DESIGN-OPTIONS.md 4.2, "As built,
/// O3a": `option_artifacts::OPTION_BEHIND`) and the writer behind (O3b, 4.3, "As built, O3b": `OPTION_WRITER`), pinned
/// under `contracts/artifacts/option3/` with a manifest and `SHA256SUMS` of their own. Each is compiled as a library holds
/// it (version 1): the two ends with the address of O1's `KpfBiRiskOption` (`risk`, as this compile writes it), which
/// serves both forms, and the match with the address of the take, `KpfResTakeOption`.
fn generate_option3(r: &Path, risk: &[ArtifactValue; 4]) -> Vec<(String, String)> {
    let names: Vec<&str> = kpf_protocol::option_artifacts::OPTION_BEHIND.iter().chain(kpf_protocol::option_artifacts::OPTION_WRITER.iter()).copied().collect();
    let srcs: Vec<String> = names.iter().map(|n| read_norm(&r.join("contracts").join(source_path(n)))).collect();
    let arts: Vec<SilAbiArtifact> = names
        .iter()
        .zip(&srcs)
        .map(|(n, s)| match *n {
            "KpfBiAnswerCloseOptionBehind" => compile_lib(n, s, &close_ctor(risk)),
            "KpfBiAnswerWithdrawOptionBehind" => compile_lib(n, s, &withdraw_ctor(risk)),
            _ => compile_lib(n, s, &[ArtifactValue::Int(1)]),
        })
        .collect();
    let jsons: Vec<String> = arts.iter().map(|a| format!("{}\n", serde_json::to_string(a).expect("artifact json"))).collect();
    let code_len = |a: &SilAbiArtifact| a.contracts.values().next().expect("one contract").compiled.bytecode.len();
    let mut contracts = serde_json::Map::new();
    for (i, n) in names.iter().enumerate() {
        contracts.insert(
            n.to_string(),
            json!({
                "source": format!("contracts/{}", source_path(n)), "source_sha256": sha256_hex(srcs[i].as_bytes()),
                "artifact": format!("{n}.json"), "artifact_sha256": sha256_hex(jsons[i].as_bytes()),
                "script_len": code_len(&arts[i]),
            }),
        );
    }
    let manifest = json!({
        "format": "kpf-artifacts/option3-1",
        "compiler": format!("silverscript-lang (vendor/kob @ {KOB_COMMIT}, SilverScript v1.0.0), {LIBRARY_OPTIONS_TEXT}; {}", arts[0].compiler_version),
        "regenerate": "CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --jobs 2 -- write",
        "contracts": contracts,
    });
    let manifest_text = format!("{}\n", serde_json::to_string_pretty(&manifest).expect("manifest"));
    let mut sums = String::new();
    for (i, n) in names.iter().enumerate() {
        sums.push_str(&format!("{}  {}\n", sha256_hex(srcs[i].as_bytes()), source_path(n)));
    }
    for (i, n) in names.iter().enumerate() {
        sums.push_str(&format!("{}  artifacts/option3/{n}.json\n", sha256_hex(jsons[i].as_bytes())));
    }
    sums.push_str(&format!("{}  artifacts/option3/manifest.json\n", sha256_hex(manifest_text.as_bytes())));
    let mut files: Vec<(String, String)> = names.iter().zip(jsons).map(|(n, j)| (format!("artifacts/option3/{n}.json"), j)).collect();
    files.push(("artifacts/option3/manifest.json".into(), manifest_text));
    files.push(("artifacts/option3/SHA256SUMS".into(), sums));
    files
}

/// The four scripts of the committee's silence (docs/DESIGN-SILENCE.md, 7.1 and "As built":
/// `silence_artifacts::SILENCE`): the three statements of no price, one of the form of both margins and two of the 249
/// form (futures and tokens; an option), and their answer by a price, pinned under `contracts/artifacts/silence/` with a
/// manifest and `SHA256SUMS` of their own. Each is compiled as a library holds it (version 1): the answer with the
/// address of the default library's `KpfPriceCite` (`cite`) and the day note's script around its state (`note`), as
/// `KpfBiAnswerPriceOption` is.
fn generate_silence(r: &Path, cite: &[u8], note: &(Vec<u8>, Vec<u8>)) -> Vec<(String, String)> {
    let names = kpf_protocol::silence_artifacts::SILENCE;
    let srcs: Vec<String> = names.iter().map(|n| read_norm(&r.join("contracts").join(source_path(n)))).collect();
    let spk = kpf_protocol::tx::p2sh_spk(cite);
    let cite_spk = ArtifactValue::Bytes([&spk.version().to_le_bytes()[..], spk.script()].concat());
    let arts: Vec<SilAbiArtifact> = names
        .iter()
        .zip(&srcs)
        .map(|(n, s)| match *n {
            "KpfBiAnswerNoPrice" => compile_lib(n, s, &[cite_spk.clone(), ArtifactValue::Bytes(note.0.clone()), ArtifactValue::Bytes(note.1.clone()), ArtifactValue::Int(1)]),
            _ => compile_lib(n, s, &[ArtifactValue::Int(1)]),
        })
        .collect();
    let jsons: Vec<String> = arts.iter().map(|a| format!("{}\n", serde_json::to_string(a).expect("artifact json"))).collect();
    let code_len = |a: &SilAbiArtifact| a.contracts.values().next().expect("one contract").compiled.bytecode.len();
    let mut contracts = serde_json::Map::new();
    for (i, n) in names.iter().enumerate() {
        contracts.insert(
            n.to_string(),
            json!({
                "source": format!("contracts/{}", source_path(n)), "source_sha256": sha256_hex(srcs[i].as_bytes()),
                "artifact": format!("{n}.json"), "artifact_sha256": sha256_hex(jsons[i].as_bytes()),
                "script_len": code_len(&arts[i]),
            }),
        );
    }
    let manifest = json!({
        "format": "kpf-artifacts/silence-1",
        "compiler": format!("silverscript-lang (vendor/kob @ {KOB_COMMIT}, SilverScript v1.0.0), {LIBRARY_OPTIONS_TEXT}; {}", arts[0].compiler_version),
        "regenerate": "CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --jobs 2 -- write",
        "contracts": contracts,
    });
    let manifest_text = format!("{}\n", serde_json::to_string_pretty(&manifest).expect("manifest"));
    let mut sums = String::new();
    for (i, n) in names.iter().enumerate() {
        sums.push_str(&format!("{}  {}\n", sha256_hex(srcs[i].as_bytes()), source_path(n)));
    }
    for (i, n) in names.iter().enumerate() {
        sums.push_str(&format!("{}  artifacts/silence/{n}.json\n", sha256_hex(jsons[i].as_bytes())));
    }
    sums.push_str(&format!("{}  artifacts/silence/manifest.json\n", sha256_hex(manifest_text.as_bytes())));
    let mut files: Vec<(String, String)> = names.iter().zip(jsons).map(|(n, j)| (format!("artifacts/silence/{n}.json"), j)).collect();
    files.push(("artifacts/silence/manifest.json".into(), manifest_text));
    files.push(("artifacts/silence/SHA256SUMS".into(), sums));
    files
}

/// The hold of a statement that stands again (docs/DESIGN-STAKE-CAP.md, 5 and "As built": `hold_artifacts`): the
/// committee's record of an emptied member (`KpfStruck`, compiled as the committee family is, its state the market and
/// the window), then the library's `KpfStmtHold` with the record's script before and after its state, pinned under
/// `contracts/artifacts/hold/` with a manifest and `SHA256SUMS` of their own.
fn generate_hold(r: &Path) -> Vec<(String, String)> {
    let names = ["KpfStruck", "KpfStmtHold"];
    let paths = ["committee/KpfStruck.sil".to_string(), source_path("KpfStmtHold")];
    let srcs: Vec<String> = paths.iter().map(|p| read_norm(&r.join("contracts").join(p))).collect();
    let code = |a: &SilAbiArtifact| a.contracts.values().next().expect("one contract").compiled.bytecode.clone();
    // The record: its state is push(market), push8(first), push8(end), 51 bytes, between its parts.
    let struck = compile("KpfStruck", &srcs[0], &[ArtifactValue::Bytes(vec![0x5a; 32]), ArtifactValue::Int(1), ArtifactValue::Int(2)]);
    let sc = code(&struck);
    let (_, spre, ssuf) = facts(&struck);
    let (spre, ssuf) = (spre as usize, ssuf as usize);
    assert_eq!(spre + 51 + ssuf, sc.len(), "the record's state is its market and its window, 51 bytes");
    let (pre, suf) = (sc[..spre].to_vec(), sc[sc.len() - ssuf..].to_vec());
    assert_eq!(sc[spre..spre + 33], [&[0x20][..], &[0x5a; 32][..]].concat()[..], "the record's state starts with the push of its market");
    assert_eq!((pre.len(), suf.len()), (1, 173), "KpfStmtHold is written for the record's script of these lengths (STRUCK_PRE, STRUCK_SUF)");
    let hold = compile_lib("KpfStmtHold", &srcs[1], &[ArtifactValue::Bytes(pre.clone()), ArtifactValue::Bytes(suf.clone()), ArtifactValue::Int(1)]);
    let arts = [&struck, &hold];
    let jsons: Vec<String> = arts.iter().map(|a| format!("{}
", serde_json::to_string(a).expect("artifact json"))).collect();
    let mut contracts = serde_json::Map::new();
    for (i, n) in names.iter().enumerate() {
        let (hash, p, s) = facts(arts[i]);
        contracts.insert(
            n.to_string(),
            json!({
                "source": format!("contracts/{}", paths[i]), "source_sha256": sha256_hex(srcs[i].as_bytes()),
                "artifact": format!("{n}.json"), "artifact_sha256": sha256_hex(jsons[i].as_bytes()),
                "template_hash": hex(&hash), "prefix_len": p, "suffix_len": s, "script_len": code(arts[i]).len(),
            }),
        );
    }
    let manifest = json!({
        "format": "kpf-artifacts/hold-1",
        "compiler": format!("silverscript-lang (vendor/kob @ {KOB_COMMIT}, SilverScript v1.0.0), KpfStruck CompileOptions::default(), KpfStmtHold {LIBRARY_OPTIONS_TEXT}; {}", hold.compiler_version),
        "regenerate": "CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --jobs 2 -- write",
        "contracts": contracts,
        "struck": { "pre": hex(&pre), "suf": hex(&suf) },
    });
    let manifest_text = format!("{}
", serde_json::to_string_pretty(&manifest).expect("manifest"));
    let mut sums = String::new();
    for (i, p) in paths.iter().enumerate() {
        sums.push_str(&format!("{}  {p}
", sha256_hex(srcs[i].as_bytes())));
    }
    for (i, n) in names.iter().enumerate() {
        sums.push_str(&format!("{}  artifacts/hold/{n}.json
", sha256_hex(jsons[i].as_bytes())));
    }
    sums.push_str(&format!("{}  artifacts/hold/manifest.json
", sha256_hex(manifest_text.as_bytes())));
    let mut files: Vec<(String, String)> = names.iter().zip(jsons).map(|(n, j)| (format!("artifacts/hold/{n}.json"), j)).collect();
    files.push(("artifacts/hold/manifest.json".into(), manifest_text));
    files.push(("artifacts/hold/SHA256SUMS".into(), sums));
    files
}

/// The compiled bytes of `name` among the files a generator wrote (its artifact's JSON at `artifacts/{name}.json`).
fn fresh_code(files: &[(String, String)], name: &str) -> Vec<u8> {
    let want = format!("artifacts/{name}.json");
    let (_, text) = files.iter().find(|(p, _)| *p == want).unwrap_or_else(|| panic!("{name} is compiled by generate_thin"));
    let a: SilAbiArtifact = serde_json::from_str(text).unwrap_or_else(|e| panic!("{name}: {e}"));
    a.contracts.values().next().expect("one contract").compiled.bytecode.clone()
}

/// The fifty-seven scripts of the 171-byte family (a position with one side behind a reserve, side A fixed as the side
/// in the position and side B as the side behind; its reserve, notes, bids, offers, calls, options, token legs, marks
/// and parts), moved to `contracts/legacy/backed/` by the founder's decision of 7 December 2026, ahead of porting their
/// features to the form of 249 bytes (docs/DESIGN-RESERVE-SOUND.md, "As built, the 171 family to legacy"): pinned under
/// `contracts/legacy/artifacts/backed/` with a manifest and `SHA256SUMS` of their own. Each is compiled as
/// `generate_thin` compiled it before the move, as a library holds it (version 1): `KpfResAnswerPrice` with the address
/// of `KpfPriceCite` as this compile writes it (`cite`), `KpfResWriteExpiry` with what stands before and after the
/// state's hash in the fee pool's script as this compile writes it (`pool`, of a sample state; an expiry's price note
/// is an object of that form). Not a byte of them changed: the library of the
/// live forms writes them still (`kpf_protocol::thin_artifacts::SCRIPTS`).
fn generate_backed(r: &Path, cite: &[u8], pool: &[u8]) -> Vec<(String, String)> {
    let names = kpf_protocol::backed_artifacts::BACKED;
    let srcs: Vec<String> = names.iter().map(|n| read_norm(&r.join("contracts").join(source_path(n)))).collect();
    let cite = kpf_protocol::tx::p2sh_spk(cite);
    let cite_spk = [ArtifactValue::Bytes([&cite.version().to_le_bytes()[..], cite.script()].concat()), ArtifactValue::Int(1)];
    let state_at = kpf_protocol::thin_artifacts::manifest().slot.state_at;
    let day_reader = [ArtifactValue::Bytes(pool[..state_at].to_vec()), ArtifactValue::Bytes(pool[state_at + 32..].to_vec()), ArtifactValue::Int(1)];
    let arts: Vec<SilAbiArtifact> = names
        .iter()
        .zip(&srcs)
        .map(|(n, s)| {
            let ctor: &[ArtifactValue] = match *n {
                "KpfResAnswerPrice" => &cite_spk,
                "KpfResWriteExpiry" => &day_reader,
                _ => &[ArtifactValue::Int(1)],
            };
            compile(n, s, ctor)
        })
        .collect();
    let jsons: Vec<String> = arts.iter().map(|a| format!("{}\n", serde_json::to_string(a).expect("artifact json"))).collect();
    let code_len = |a: &SilAbiArtifact| a.contracts.values().next().expect("one contract").compiled.bytecode.len();
    let mut contracts = serde_json::Map::new();
    for (i, n) in names.iter().enumerate() {
        contracts.insert(
            n.to_string(),
            json!({
                "source": format!("contracts/{}", source_path(n)), "source_sha256": sha256_hex(srcs[i].as_bytes()),
                "artifact": format!("{n}.json"), "artifact_sha256": sha256_hex(jsons[i].as_bytes()),
                "script_len": code_len(&arts[i]),
            }),
        );
    }
    let manifest = json!({
        "format": "kpf-artifacts/backed-1",
        "compiler": format!("silverscript-lang (vendor/kob @ {KOB_COMMIT}, SilverScript v1.0.0), CompileOptions::default(); {}", arts[0].compiler_version),
        "regenerate": "CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --jobs 2 -- write",
        "contracts": contracts,
    });
    let manifest_text = format!("{}\n", serde_json::to_string_pretty(&manifest).expect("manifest"));
    let mut sums = String::new();
    for (i, n) in names.iter().enumerate() {
        sums.push_str(&format!("{}  {}\n", sha256_hex(srcs[i].as_bytes()), source_path(n)));
    }
    for (i, n) in names.iter().enumerate() {
        sums.push_str(&format!("{}  legacy/artifacts/backed/{n}.json\n", sha256_hex(jsons[i].as_bytes())));
    }
    sums.push_str(&format!("{}  legacy/artifacts/backed/manifest.json\n", sha256_hex(manifest_text.as_bytes())));
    let mut files: Vec<(String, String)> = names.iter().zip(jsons).map(|(n, j)| (format!("legacy/artifacts/backed/{n}.json"), j)).collect();
    files.push(("legacy/artifacts/backed/manifest.json".into(), manifest_text));
    files.push(("legacy/artifacts/backed/SHA256SUMS".into(), sums));
    files
}

/// The twenty-eight scripts of a reserve on either side (the match of a side behind and its take, of a market's one book: docs/DESIGN-ONE-BOOK.md), the first piece, its addition, its close by both, several legs (the twins of a position of several legs, their payer, the merge and the net), the holding fee's four, the two of a hand-over and an offered side, the pay of a called reserve and the two of a mark, the companion of a mark with both sides behind and the apply of a mark of several legs (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9, "Several legs", "The holding fee", "A hand-over and an offered side" and "The call, written again"; docs/DESIGN-MARK-LIVE.md, "As built, step 1"; docs/DESIGN-LAYOUT-W3.md, "As built, build LEGS"; `KpfResTakeHandOver`, which took a side into a newcomer's reserve, retired by rebuild D: docs/DESIGN-RESERVE-SOUND.md, 4.6),
/// pinned under `contracts/artifacts/either/` with a manifest and `SHA256SUMS` of their own. Each is compiled as a
/// library holds it (version 1); `KpfOrderMatchBehind` with the address of `KpfResTakeLeg` before it (the take is
/// compiled first), `KpfBiAnswerPriceBehind` with that of the default library's `KpfPriceCite`, `KpfBiApplyWithdrawBehind`
/// with that of `KpfResSettleBilateral` before it.
pub const EITHER: [&str; 21] = ["KpfResOpenBilateral", "KpfResTakeLeg", "KpfOrderMatchBehind", "KpfBiAnswerCloseBehind", "KpfBiAnswerPriceBehind", "KpfBiDepositBehind", "KpfBiCloseBothBehind", "KpfBiAnswerCloseLegsBehind", "KpfBiAnswerPriceLegsBehind", "KpfBiCloseBothLegsBehind", "KpfBiMergeBehind", "KpfBiNetBehind", "KpfBiAnswerPriceHoldingFeeBehind", "KpfBiMergeHoldingFeeBehind", "KpfBiNetHoldingFeeBehind", "KpfBiHandOverBehind", "KpfOfferTakeBehind", "KpfResCallPayBilateral", "KpfBiAnswerWithdrawBehind", "KpfResSettleBilateral", "KpfBiApplyWithdrawBehind"];

fn generate_either(r: &Path, cite: &[u8]) -> Vec<(String, String)> {
    let srcs: Vec<String> = EITHER.iter().map(|n| read_norm(&r.join("contracts").join(source_path(n)))).collect();
    let spk_arg = |code: &[u8]| {
        let spk = kpf_protocol::tx::p2sh_spk(code);
        [ArtifactValue::Bytes([&spk.version().to_le_bytes()[..], spk.script()].concat()), ArtifactValue::Int(1)]
    };
    let cite_spk = spk_arg(cite);
    let code_len = |a: &SilAbiArtifact| a.contracts.values().next().expect("one contract").compiled.bytecode.len();
    let mut arts: Vec<SilAbiArtifact> = vec![];
    for (n, s) in EITHER.iter().zip(&srcs) {
        let spk_of = |name: &str| arts.iter().zip(EITHER.iter()).find(|(_, m)| **m == name).map(|(a, _)| spk_arg(&a.contracts.values().next().expect("one contract").compiled.bytecode));
        let ctor: Vec<ArtifactValue> = match *n {
            "KpfOrderMatchBehind" => spk_of("KpfResTakeLeg").expect("KpfResTakeLeg is compiled before the match").to_vec(),
            "KpfBiApplyWithdrawBehind" => spk_of("KpfResSettleBilateral").expect("KpfResSettleBilateral is compiled before the apply").to_vec(),
            "KpfBiAnswerPriceBehind" | "KpfBiAnswerPriceLegsBehind" | "KpfBiAnswerPriceHoldingFeeBehind" => cite_spk.to_vec(),
            _ => vec![ArtifactValue::Int(1)],
        };
        arts.push(compile_lib(n, s, &ctor));
    }
    let jsons: Vec<String> = arts.iter().map(|a| format!("{}\n", serde_json::to_string(a).expect("artifact json"))).collect();
    let mut contracts = serde_json::Map::new();
    for (i, n) in EITHER.iter().enumerate() {
        contracts.insert(
            n.to_string(),
            json!({
                "source": format!("contracts/{}", source_path(n)), "source_sha256": sha256_hex(srcs[i].as_bytes()),
                "artifact": format!("{n}.json"), "artifact_sha256": sha256_hex(jsons[i].as_bytes()),
                "script_len": code_len(&arts[i]),
            }),
        );
    }
    let manifest = json!({
        "format": "kpf-artifacts/either-1",
        "compiler": format!("silverscript-lang (vendor/kob @ {KOB_COMMIT}, SilverScript v1.0.0), {LIBRARY_OPTIONS_TEXT}; {}", arts[0].compiler_version),
        "regenerate": "CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --jobs 2 -- write",
        "contracts": contracts,
    });
    let manifest_text = format!("{}\n", serde_json::to_string_pretty(&manifest).expect("manifest"));
    let mut sums = String::new();
    for (i, n) in EITHER.iter().enumerate() {
        sums.push_str(&format!("{}  {}\n", sha256_hex(srcs[i].as_bytes()), source_path(n)));
    }
    for (i, n) in EITHER.iter().enumerate() {
        sums.push_str(&format!("{}  artifacts/either/{n}.json\n", sha256_hex(jsons[i].as_bytes())));
    }
    sums.push_str(&format!("{}  artifacts/either/manifest.json\n", sha256_hex(manifest_text.as_bytes())));
    let mut files: Vec<(String, String)> = EITHER.iter().zip(jsons).map(|(n, j)| (format!("artifacts/either/{n}.json"), j)).collect();
    files.push(("artifacts/either/manifest.json".into(), manifest_text));
    files.push(("artifacts/either/SHA256SUMS".into(), sums));
    files
}

/// The nineteen scripts of bilateral positions (the placement, the cancel and the match of every order of a market's one book, docs/DESIGN-ONE-BOOK.md), steps 1 and 2, several legs, the offered side, the four twins of a
/// holding fee and the sort's out (docs/DESIGN-BILATERAL-STEP1.md, -STEP2.md, DESIGN-STEP2-LEGS.md, DESIGN-STEP3-OFFERED.md,
/// DESIGN-SWITCHES.md B.4 and B.9, and DESIGN-SORT-LIVE.md 12.2; pinned in every build):
/// pinned under `contracts/artifacts/bilateral/` with a manifest and `SHA256SUMS` of their own, in no library of the default
/// build (review S1). Each is compiled as a library holds it (version 1); `KpfBiAnswerPrice` and its twin with the
/// address of the default library's `KpfPriceCite` before it, as `KpfStmtAnswerPrice` is.
pub const BILATERAL: [&str; 16] = ["KpfOrderPlace", "KpfOrderMatch", "KpfBiDeposit", "KpfBiCloseBoth", "KpfBiAnswerWithdraw", "KpfBiAnswerClose", "KpfBiAnswerPrice", "KpfBiHandOver", "KpfBiMerge", "KpfBiNet", "KpfOfferTakeBilateral", "KpfBiAnswerRowHoldingFee", "KpfBiAnswerPriceHoldingFee", "KpfBiMergeHoldingFee", "KpfBiNetHoldingFee", "KpfBiOut"];

fn generate_bilateral(r: &Path, cite: &[u8]) -> Vec<(String, String)> {
    let srcs: Vec<String> = BILATERAL.iter().map(|n| read_norm(&r.join("contracts").join(source_path(n)))).collect();
    // (What reads a citation holds the citing input to KpfPriceCite's script as `generate_thin` compiles it, as it does.)
    let cite = kpf_protocol::tx::p2sh_spk(cite);
    let cite_spk = [ArtifactValue::Bytes([&cite.version().to_le_bytes()[..], cite.script()].concat()), ArtifactValue::Int(1)];
    let arts: Vec<SilAbiArtifact> = BILATERAL.iter().zip(&srcs).map(|(n, s)| compile_lib(n, s, if *n == "KpfBiAnswerPrice" || *n == "KpfBiAnswerPriceHoldingFee" { &cite_spk } else { &[ArtifactValue::Int(1)] })).collect();
    let jsons: Vec<String> = arts.iter().map(|a| format!("{}\n", serde_json::to_string(a).expect("artifact json"))).collect();
    let code_len = |a: &SilAbiArtifact| a.contracts.values().next().expect("one contract").compiled.bytecode.len();
    let mut contracts = serde_json::Map::new();
    for (i, n) in BILATERAL.iter().enumerate() {
        contracts.insert(
            n.to_string(),
            json!({
                "source": format!("contracts/{}", source_path(n)), "source_sha256": sha256_hex(srcs[i].as_bytes()),
                "artifact": format!("{n}.json"), "artifact_sha256": sha256_hex(jsons[i].as_bytes()),
                "script_len": code_len(&arts[i]),
            }),
        );
    }
    let manifest = json!({
        "format": "kpf-artifacts/bilateral-1",
        "compiler": format!("silverscript-lang (vendor/kob @ {KOB_COMMIT}, SilverScript v1.0.0), {LIBRARY_OPTIONS_TEXT}; {}", arts[0].compiler_version),
        "regenerate": "CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --features bilateral --jobs 2 -- write",
        "contracts": contracts,
    });
    let manifest_text = format!("{}\n", serde_json::to_string_pretty(&manifest).expect("manifest"));
    let mut sums = String::new();
    for (i, n) in BILATERAL.iter().enumerate() {
        sums.push_str(&format!("{}  {}\n", sha256_hex(srcs[i].as_bytes()), source_path(n)));
    }
    for (i, n) in BILATERAL.iter().enumerate() {
        sums.push_str(&format!("{}  artifacts/bilateral/{n}.json\n", sha256_hex(jsons[i].as_bytes())));
    }
    sums.push_str(&format!("{}  artifacts/bilateral/manifest.json\n", sha256_hex(manifest_text.as_bytes())));
    let mut files: Vec<(String, String)> = BILATERAL.iter().zip(jsons).map(|(n, j)| (format!("artifacts/bilateral/{n}.json"), j)).collect();
    files.push(("artifacts/bilateral/manifest.json".into(), manifest_text));
    files.push(("artifacts/bilateral/SHA256SUMS".into(), sums));
    files
}

fn tag_of(a: &SilAbiArtifact, entry: &str) -> [u8; 4] {
    *a.contracts.values().next().expect("one contract").entries[entry].dispatch_tag.as_bytes()
}

/// The legacy oracle-market family (docs/DESIGN-ORACLE-IMPL.md, third slice), pinned under `contracts/legacy/artifacts/oracle/` with
/// its own manifest and `SHA256SUMS`: the slot `KpfBond`, the judge `KpfStake`, and `KpfPendingO`, `KpfPairO`,
/// `KpfOpenO`, each compiled with the build constants of the ones it pins (KpfOpenO -> KpfPairO -> KpfPendingO ->
/// KpfStake; KpfPairO, KpfOpenO -> KpfBond).
fn generate_oracle(r: &Path) -> Vec<(String, String)> {
    use kpf_protocol::bond::Bond;
    use kpf_protocol::judge::Js;
    use kpf_protocol::oracle::{samples, OConsts};
    let names = ["KpfBond", "KpfStake", "KpfPendingO", "KpfPairO", "KpfOpenO"];
    let srcs: Vec<String> = names.iter().map(|n| read_norm(&r.join(format!("contracts/legacy/{n}.sil")))).collect();
    let om = samples::market();
    let k3 = pubkey_of(&[3; 32]).unwrap();
    let k1 = pubkey_of(&[1; 32]).unwrap();
    let bond = compile("KpfBond", &srcs[0], &Bond::new(k3, om.bond_market(), 0).ctor());
    let stake = compile("KpfStake", &srcs[1], &Js::free(k3, om.judge_market()).ctor());
    let (bt, bp, bsf) = facts(&bond);
    let (st, sp, ssf) = facts(&stake);
    let mut consts = OConsts {
        bond_tpl: bt,
        bond_pre: bp,
        bond_suf: bsf,
        bind_tag: tag_of(&bond, "bind"),
        judge_tpl: st,
        judge_pre: sp,
        judge_suf: ssf,
        open_tag: tag_of(&stake, "open"),
        resolve_tag: tag_of(&stake, "resolve"),
        pending_tpl: [0; 32],
        pair_tpl: [0; 32],
    };
    let sp_pair = samples::pair(&om);
    let pending = compile("KpfPendingO", &srcs[2], &samples::pending(&sp_pair).ctor_with(&consts));
    consts.pending_tpl = facts(&pending).0;
    let pair = compile("KpfPairO", &srcs[3], &sp_pair.ctor_with(&consts));
    consts.pair_tpl = facts(&pair).0;
    let open = compile("KpfOpenO", &srcs[4], &samples::order(&om, LONG, k1).ctor_with(&consts));
    let arts = [&bond, &stake, &pending, &pair, &open];
    let json = |a: &SilAbiArtifact| format!("{}\n", serde_json::to_string(a).expect("artifact json"));
    let jsons: Vec<String> = arts.iter().map(|a| json(a)).collect();
    let mut contracts = serde_json::Map::new();
    for (i, n) in names.iter().enumerate() {
        let c = &arts[i].contracts.values().next().expect("one contract").compiled;
        let (hash, pre, suf) = facts(arts[i]);
        contracts.insert(
            n.to_string(),
            json!({
                "source": format!("contracts/legacy/{n}.sil"), "source_sha256": sha256_hex(srcs[i].as_bytes()),
                "artifact": format!("{n}.json"), "artifact_sha256": sha256_hex(jsons[i].as_bytes()),
                "template_hash": hex(&hash), "prefix_len": pre, "suffix_len": suf, "state_len": c.state_span.len,
            }),
        );
    }
    let manifest = json!({
        "format": "kpf-artifacts/oracle-1",
        "compiler": format!("silverscript-lang (vendor/kob @ {KOB_COMMIT}, SilverScript v1.0.0), CompileOptions::default(); {}", pair.compiler_version),
        "regenerate": "CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --jobs 2 -- write",
        "contracts": contracts,
        "tags": { "bind": hex(&consts.bind_tag), "open": hex(&consts.open_tag), "resolve": hex(&consts.resolve_tag) },
    });
    let manifest_text = format!("{}\n", serde_json::to_string_pretty(&manifest).expect("manifest"));
    let mut sums = String::new();
    for (i, n) in names.iter().enumerate() {
        sums.push_str(&format!("{}  legacy/{n}.sil\n", sha256_hex(srcs[i].as_bytes())));
    }
    for (i, n) in names.iter().enumerate() {
        sums.push_str(&format!("{}  legacy/artifacts/oracle/{n}.json\n", sha256_hex(jsons[i].as_bytes())));
    }
    sums.push_str(&format!("{}  legacy/artifacts/oracle/manifest.json\n", sha256_hex(manifest_text.as_bytes())));
    let mut files: Vec<(String, String)> = names.iter().zip(jsons).map(|(n, j)| (format!("legacy/artifacts/oracle/{n}.json"), j)).collect();
    files.push(("legacy/artifacts/oracle/manifest.json".into(), manifest_text));
    files.push(("legacy/artifacts/oracle/SHA256SUMS".into(), sums));
    files
}

/// Where the source of a script of the committee family is, under `contracts/`: the committee's four are in `committee/`
/// (`thin_artifacts::source_path`), the committee markets' five in `legacy/`.
fn committee_source(name: &str) -> String {
    if kpf_protocol::committee_artifacts::COMMITTEE.contains(&name) {
        source_path(name)
    } else {
        format!("legacy/{name}.sil")
    }
}

/// The committee family (docs/DESIGN-COMMITTEE.md), each compiled with the build constants of the ones it pins (KpfOpenC ->
/// KpfPairC -> KpfPendingC, KpfEpochTable; KpfCommittee -> KpfEpochTable, KpfExit, KpfCharge). Two directories, each with its
/// own manifest and `SHA256SUMS`: the committee itself (`KpfCommittee`, its `KpfEpochTable`, `KpfExit` and `KpfCharge`),
/// pinned under `contracts/artifacts/committee/` and read from `contracts/committee/`; and the committee markets
/// (`KpfPendingC`, `KpfPairC`, `KpfOpenC`, `KpfPendingX`, `KpfCrossC`), pinned under `contracts/legacy/artifacts/committee/`
/// and read from `contracts/legacy/`.
fn generate_committee(r: &Path) -> Vec<(String, String)> {
    use kpf_protocol::cmarket::{samples, CConsts};
    let names = ["KpfEpochTable", "KpfExit", "KpfCommittee", "KpfPendingC", "KpfPairC", "KpfOpenC", "KpfCharge", "KpfPendingX", "KpfCrossC"];
    let srcs: Vec<String> = names.iter().map(|n| read_norm(&r.join("contracts").join(committee_source(n)))).collect();
    let k1 = pubkey_of(&[1; 32]).unwrap();
    let epoch_table = compile("KpfEpochTable", &srcs[0], &samples::epoch_table().ctor());
    let (tt, tp, ts) = facts(&epoch_table);
    // The committee and the exit pin the charge's template; the charge names their scripts by their lengths and by the
    // tags of their `slash` and `clear` (a length and a tag do not depend on a hash, so nothing is circular): the three
    // are compiled until the charge's constants no longer change. The judge is the oracle family's pinned KpfStake.
    let ok = &kpf_protocol::oracle_artifacts::kit().consts;
    let len_of = |a: &SilAbiArtifact| a.contracts.values().next().expect("one contract").compiled.bytecode.len() as i64;
    let mut cc = kpf_protocol::committee::ChargeConsts {
        judge_tpl: ok.judge_tpl,
        judge_pre: ok.judge_pre,
        judge_suf: ok.judge_suf,
        open_tag: ok.open_tag,
        resolve_tag: ok.resolve_tag,
        committee_len: 9_000,
        exit_len: 2_000,
        committee_slash: [0; 4],
        committee_clear: [0; 4],
        exit_slash: [0; 4],
        exit_clear: [0; 4],
    };
    let mut rc = kpf_protocol::committee::RConsts { epoch_table_tpl: tt, exit_tpl: [0; 32], charge_tpl: [0; 32], charge_pre: 1, charge_suf: 1 };
    let mut built = None;
    let mut settled = false;
    for _ in 0..4 {
        let charge = compile("KpfCharge", &srcs[6], &samples::charge().ctor(&cc));
        let (ct, cp, cs) = facts(&charge);
        rc = kpf_protocol::committee::RConsts { charge_tpl: ct, charge_pre: cp, charge_suf: cs, ..rc };
        let exit = compile("KpfExit", &srcs[1], &samples::exit().ctor(&rc));
        rc.exit_tpl = facts(&exit).0;
        let committee = compile("KpfCommittee", &srcs[2], &samples::committee().ctor(&rc));
        let next = kpf_protocol::committee::ChargeConsts {
            committee_len: len_of(&committee),
            exit_len: len_of(&exit),
            committee_slash: tag_of(&committee, "slash"),
            committee_clear: tag_of(&committee, "clear"),
            exit_slash: tag_of(&exit, "slash"),
            exit_clear: tag_of(&exit, "clear"),
            ..cc
        };
        let done = next == cc;
        cc = next;
        built = Some((charge, exit, committee));
        if done {
            settled = true;
            break;
        }
    }
    let (charge, exit, committee) = built.expect("compiled");
    // Review C5 (C5-N2): the loop ended because a round changed nothing, not because it ran out of rounds; and the
    // charge compiled once more from the final constants is the one the committee and the exit pin.
    assert!(settled, "the charge's constants did not settle in four rounds");
    assert_eq!(facts(&compile("KpfCharge", &srcs[6], &samples::charge().ctor(&cc))).0, rc.charge_tpl, "the pinned charge is not the one compiled from the final constants");
    assert_eq!((cc.committee_len, cc.exit_len), (len_of(&committee), len_of(&exit)));
    let _ = &charge;
    let et = rc.exit_tpl;
    let mut consts = CConsts { epoch_table_tpl: tt, epoch_table_pre: tp, epoch_table_suf: ts, attest_tag: tag_of(&epoch_table, "attest"), exit_tpl: et, pending_tpl: [0; 32], pair_tpl: [0; 32] };
    let m = samples::market();
    let sp = samples::pair(&m);
    let pending = compile("KpfPendingC", &srcs[3], &samples::pending(&sp).ctor());
    consts.pending_tpl = facts(&pending).0;
    let pair = compile("KpfPairC", &srcs[4], &sp.ctor_with(&consts));
    consts.pair_tpl = facts(&pair).0;
    let open = compile("KpfOpenC", &srcs[5], &samples::order(&m, LONG, k1).ctor_with(&consts));
    // The cross-margin position pins its pending claim and the epoch table, as the pair does.
    let xs = kpf_protocol::cross::samples::cross();
    let pendx = compile("KpfPendingX", &srcs[7], &kpf_protocol::cross::samples::pending(&xs).ctor());
    let xc = kpf_protocol::cross::XConsts { pendx_tpl: facts(&pendx).0, epoch_table_tpl: tt, epoch_table_pre: tp, epoch_table_suf: ts, attest_tag: consts.attest_tag };
    let cross = compile("KpfCrossC", &srcs[8], &xs.ctor_with(&xc));
    let arts = [&epoch_table, &exit, &committee, &pending, &pair, &open, &charge, &pendx, &cross];
    let json = |a: &SilAbiArtifact| format!("{}\n", serde_json::to_string(a).expect("artifact json"));
    let jsons: Vec<String> = arts.iter().map(|a| json(a)).collect();
    let compiler = format!("silverscript-lang (vendor/kob @ {KOB_COMMIT}, SilverScript v1.0.0), CompileOptions::default(); {}", pair.compiler_version);
    let mut files = Vec::new();
    for committee_itself in [true, false] {
        let own: Vec<usize> = (0..names.len()).filter(|&i| kpf_protocol::committee_artifacts::COMMITTEE.contains(&names[i]) == committee_itself).collect();
        let dir = if committee_itself { "artifacts/committee" } else { "legacy/artifacts/committee" };
        let mut contracts = serde_json::Map::new();
        for &i in &own {
            let c = &arts[i].contracts.values().next().expect("one contract").compiled;
            let (hash, pre, suf) = facts(arts[i]);
            contracts.insert(
                names[i].to_string(),
                json!({
                    "source": format!("contracts/{}", committee_source(names[i])), "source_sha256": sha256_hex(srcs[i].as_bytes()),
                    "artifact": format!("{}.json", names[i]), "artifact_sha256": sha256_hex(jsons[i].as_bytes()),
                    "template_hash": hex(&hash), "prefix_len": pre, "suffix_len": suf, "state_len": c.state_span.len,
                }),
            );
        }
        let mut manifest = json!({
            "format": if committee_itself { "kpf-artifacts/committee-1" } else { "kpf-artifacts/committee-markets-1" },
            "compiler": compiler,
            "regenerate": "CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --jobs 2 -- write",
            "contracts": contracts,
        });
        if committee_itself {
            manifest["tags"] = json!({
                "attest": hex(&consts.attest_tag),
                "committee_slash": hex(&cc.committee_slash), "committee_clear": hex(&cc.committee_clear),
                "exit_slash": hex(&cc.exit_slash), "exit_clear": hex(&cc.exit_clear),
            });
            manifest["lengths"] = json!({ "committee": cc.committee_len, "exit": cc.exit_len });
        }
        let manifest_text = format!("{}\n", serde_json::to_string_pretty(&manifest).expect("manifest"));
        let mut sums = String::new();
        for &i in &own {
            sums.push_str(&format!("{}  {}\n", sha256_hex(srcs[i].as_bytes()), committee_source(names[i])));
        }
        for &i in &own {
            sums.push_str(&format!("{}  {dir}/{}.json\n", sha256_hex(jsons[i].as_bytes()), names[i]));
        }
        sums.push_str(&format!("{}  {dir}/manifest.json\n", sha256_hex(manifest_text.as_bytes())));
        files.extend(own.iter().map(|&i| (format!("{dir}/{}.json", names[i]), jsons[i].clone())));
        files.push((format!("{dir}/manifest.json"), manifest_text));
        files.push((format!("{dir}/SHA256SUMS"), sums));
    }
    files
}

/// The committee that writes day tables (docs/DESIGN-OPTIONS.md 2.8; `committee_artifacts::COMMITTEE_DAY`): its
/// `KpfDayNote` first (its script before and after its state's hash are build constants of the day table), then
/// `KpfDayTable` (its template a build constant of the committee), then `KpfCommitteeDay`, `KpfExit` and `KpfCharge` to a
/// fixed point of each other's constants as `generate_committee` compiles the committee's (the same sources of the exit
/// and the charge, other constants: other scripts). Its epoch tables are `KpfEpochTable`'s, pinned with the committee.
/// Pinned under `contracts/artifacts/committee-day/` with a manifest and `SHA256SUMS` of their own, so that no built
/// script's pinned bytes move.
fn generate_committee_day(r: &Path) -> Vec<(String, String)> {
    use kpf_protocol::cmarket::samples;
    let src = |n: &str| read_norm(&r.join("contracts").join(source_path(n)));
    let names = ["KpfCommitteeDay", "KpfDayTable", "KpfDayNote", "KpfExit", "KpfCharge"];
    let srcs: Vec<String> = names.iter().map(|n| src(n)).collect();
    let code = |a: &SilAbiArtifact| a.contracts.values().next().expect("one contract").compiled.bytecode.clone();
    let len_of = |a: &SilAbiArtifact| code(a).len() as i64;
    // The note: one value of 32 bytes, its push at the state's start.
    let note_with = |h: [u8; 32]| compile("KpfDayNote", &srcs[2], &[ArtifactValue::Bytes(h.to_vec())]);
    let note = note_with([0x5a; 32]);
    let nc = code(&note);
    let other = code(&note_with([0x5b; 32]));
    assert_eq!(nc.len(), other.len(), "KpfDayNote's length does not depend on its value");
    let d: Vec<usize> = (0..nc.len()).filter(|i| nc[*i] != other[*i]).collect();
    assert!(d.len() == 32 && d[31] - d[0] == 31 && nc[d[0] - 1] == 0x20, "the day note's value is one push of 32 bytes");
    let (_, npre, nsuf) = facts(&note);
    assert_eq!((npre as usize, nc.len() - d[0] - 32), (d[0] - 1, nsuf as usize), "the day note's state is the push of its hash");
    let (note_pre, note_suf) = (nc[..d[0]].to_vec(), nc[d[0] + 32..].to_vec());
    assert_eq!((note_pre.len(), note_suf.len()), (2, 168), "KpfDayTable is written for the day note's script of these lengths (NOTE_PRE, NOTE_SUF)");
    // The day table: the note's parts, then its state.
    let et = samples::epoch_table();
    let sample_day = kpf_protocol::committee::DayTable { members: et.members, total: et.total, day: 0, pay: [0; 32], quorum_bps: et.quorum_bps, spread_bps: et.spread_bps };
    let day_table = compile("KpfDayTable", &srcs[1], &sample_day.ctor(&note_pre, &note_suf));
    let (dt, _, _) = facts(&day_table);
    // The committee, its exit and its charge, to a fixed point (as generate_committee).
    let tt = kpf_protocol::committee_artifacts::kit().consts.epoch_table_tpl;
    let ok = &kpf_protocol::oracle_artifacts::kit().consts;
    let mut cc = kpf_protocol::committee::ChargeConsts {
        judge_tpl: ok.judge_tpl,
        judge_pre: ok.judge_pre,
        judge_suf: ok.judge_suf,
        open_tag: ok.open_tag,
        resolve_tag: ok.resolve_tag,
        committee_len: 9_000,
        exit_len: 2_000,
        committee_slash: [0; 4],
        committee_clear: [0; 4],
        exit_slash: [0; 4],
        exit_clear: [0; 4],
    };
    let mut rc = kpf_protocol::committee::RConsts { epoch_table_tpl: tt, exit_tpl: [0; 32], charge_tpl: [0; 32], charge_pre: 1, charge_suf: 1 };
    let mut built = None;
    let mut settled = false;
    for _ in 0..4 {
        let charge = compile("KpfCharge", &srcs[4], &samples::charge().ctor(&cc));
        let (ct, cp, cs) = facts(&charge);
        rc = kpf_protocol::committee::RConsts { charge_tpl: ct, charge_pre: cp, charge_suf: cs, ..rc };
        let exit = compile("KpfExit", &srcs[3], &samples::exit().ctor(&rc));
        rc.exit_tpl = facts(&exit).0;
        let committee = compile("KpfCommitteeDay", &srcs[0], &samples::committee().ctor_day(&rc, dt));
        let next = kpf_protocol::committee::ChargeConsts {
            committee_len: len_of(&committee),
            exit_len: len_of(&exit),
            committee_slash: tag_of(&committee, "slash"),
            committee_clear: tag_of(&committee, "clear"),
            exit_slash: tag_of(&exit, "slash"),
            exit_clear: tag_of(&exit, "clear"),
            ..cc
        };
        let done = next == cc;
        cc = next;
        built = Some((charge, exit, committee));
        if done {
            settled = true;
            break;
        }
    }
    let (charge, exit, committee) = built.expect("compiled");
    assert!(settled, "the day committee's charge constants did not settle in four rounds");
    assert_eq!(facts(&compile("KpfCharge", &srcs[4], &samples::charge().ctor(&cc))).0, rc.charge_tpl, "the pinned charge is not the one compiled from the final constants");
    let arts = [&committee, &day_table, &note, &exit, &charge];
    let jsons: Vec<String> = arts.iter().map(|a| format!("{}\n", serde_json::to_string(a).expect("artifact json"))).collect();
    let dir = "artifacts/committee-day";
    let mut contracts = serde_json::Map::new();
    for (i, n) in names.iter().enumerate() {
        let c = &arts[i].contracts.values().next().expect("one contract").compiled;
        let (hash, pre, suf) = facts(arts[i]);
        contracts.insert(
            n.to_string(),
            json!({
                "source": format!("contracts/{}", source_path(n)), "source_sha256": sha256_hex(srcs[i].as_bytes()),
                "artifact": format!("{n}.json"), "artifact_sha256": sha256_hex(jsons[i].as_bytes()),
                "template_hash": hex(&hash), "prefix_len": pre, "suffix_len": suf, "state_len": c.state_span.len, "script_len": c.bytecode.len(),
            }),
        );
    }
    let manifest = json!({
        "format": "kpf-artifacts/committee-day-1",
        "compiler": format!("silverscript-lang (vendor/kob @ {KOB_COMMIT}, SilverScript v1.0.0), CompileOptions::default(); {}", committee.compiler_version),
        "regenerate": "CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --jobs 2 -- write",
        "contracts": contracts,
        "epoch_table": hex(&tt),
        "note": { "pre": hex(&note_pre), "suf": hex(&note_suf) },
        "tags": { "committee_slash": hex(&cc.committee_slash), "committee_clear": hex(&cc.committee_clear), "exit_slash": hex(&cc.exit_slash), "exit_clear": hex(&cc.exit_clear) },
        "lengths": { "committee": cc.committee_len, "exit": cc.exit_len },
    });
    let manifest_text = format!("{}\n", serde_json::to_string_pretty(&manifest).expect("manifest"));
    let mut sums = String::new();
    for (i, n) in names.iter().enumerate().take(3) {
        sums.push_str(&format!("{}  {}\n", sha256_hex(srcs[i].as_bytes()), source_path(n)));
    }
    for (i, n) in names.iter().enumerate() {
        sums.push_str(&format!("{}  {dir}/{n}.json\n", sha256_hex(jsons[i].as_bytes())));
    }
    sums.push_str(&format!("{}  {dir}/manifest.json\n", sha256_hex(manifest_text.as_bytes())));
    let mut files: Vec<(String, String)> = names.iter().zip(jsons).map(|(n, j)| (format!("{dir}/{n}.json"), j)).collect();
    files.push((format!("{dir}/manifest.json"), manifest_text));
    files.push((format!("{dir}/SHA256SUMS"), sums));
    files
}

/// The committee whose every slash writes the committee's record of the refuted price (docs/DESIGN-PQ.md 3.7, decisions
/// 330 to 340; `committee_artifacts::COMMITTEE_STRUCK`): `KpfCommitteeStruck` (a day committee; the day table's template,
/// the record's script and the seal's before and after their states its build constants), `KpfExitStruck`,
/// `KpfChargeStruck` with the lengths and tags of their `slash` and `clear`, and `KpfChargeSeal` with the charge's
/// template, compiled to a fixed point as `generate_committee` compiles the committee's. Its epoch tables are
/// `KpfEpochTable`'s, its day tables and notes the day family's, its record `KpfStruck` as `generate_hold` compiles it.
/// Pinned under `contracts/artifacts/committee-struck/` with a manifest and `SHA256SUMS` of their own.
fn generate_committee_struck(r: &Path, day: &[(String, String)], hold: &[(String, String)]) -> Vec<(String, String)> {
    use kpf_protocol::cmarket::samples;
    use kpf_protocol::committee::{RConsts, StruckChargeConsts};
    let names = ["KpfCommitteeStruck", "KpfExitStruck", "KpfChargeStruck", "KpfChargeSeal"];
    let srcs: Vec<String> = names.iter().map(|n| read_norm(&r.join("contracts").join(source_path(n)))).collect();
    let len_of = |a: &SilAbiArtifact| a.contracts.values().next().expect("one contract").compiled.bytecode.len() as i64;
    let unhex = |s: &str| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex")).collect::<Vec<u8>>();
    let manifest_of = |files: &[(String, String)], path: &str| -> serde_json::Value {
        let (_, text) = files.iter().find(|(p, _)| p == path).unwrap_or_else(|| panic!("{path}"));
        serde_json::from_str(text).expect("manifest")
    };
    // (A script before and after its state.)
    let parts = |a: &SilAbiArtifact| {
        let c = &a.contracts.values().next().expect("one contract").compiled;
        let (pre, _, suf) = c.script_parts(&c.bytecode).expect("state span");
        (pre.to_vec(), suf.to_vec())
    };
    // (The length of a whole signature script: its arguments and tag, the redeem script's push of three bytes and it.)
    let sig_len = |a: &SilAbiArtifact, name: &str, entry: &str, args: &[ArtifactValue]| -> i64 { silverscript_abi::encode_contract_entry_sig_script(a, name, entry, args).expect("a signature script").len() as i64 + 3 + len_of(a) };
    let dm = manifest_of(day, "artifacts/committee-day/manifest.json");
    let dt: [u8; 32] = unhex(dm["contracts"]["KpfDayTable"]["template_hash"].as_str().expect("the day table's template")).try_into().expect("32 bytes");
    let hm = manifest_of(hold, "artifacts/hold/manifest.json");
    let (spre, ssuf) = (unhex(hm["struck"]["pre"].as_str().expect("the record's pre")), unhex(hm["struck"]["suf"].as_str().expect("the record's suf")));
    assert_eq!((spre.len(), ssuf.len()), (1, 173), "KpfCommitteeStruck and KpfExitStruck are written for the record's script of these lengths (STRUCK_PRE, STRUCK_SUF)");
    let struck = (&spre[..], &ssuf[..]);
    let tt = kpf_protocol::committee_artifacts::kit().consts.epoch_table_tpl;
    let ok = &kpf_protocol::oracle_artifacts::kit().consts;
    let mut cc = StruckChargeConsts {
        judge_tpl: ok.judge_tpl,
        judge_pre: ok.judge_pre,
        judge_suf: ok.judge_suf,
        open_tag: ok.open_tag,
        resolve_tag: ok.resolve_tag,
        committee_len: 18_000,
        committee_slash_sig: 23_000,
        committee_clear_sig: 18_100,
        exit_len: 5_000,
        exit_sig: 5_100,
        committee_slash: [0; 4],
        committee_clear: [0; 4],
        exit_slash: [0; 4],
        exit_clear: [0; 4],
    };
    let mut rc = RConsts { epoch_table_tpl: tt, exit_tpl: [0; 32], charge_tpl: [0; 32], charge_pre: 1, charge_suf: 1 };
    let mut built = None;
    let mut settled = false;
    let eight = || ArtifactValue::Bytes(vec![0; 8]);
    for _ in 0..4 {
        let charge = compile(names[2], &srcs[2], &samples::charge_struck().ctor_struck(&cc));
        let (ct, cp, cs) = facts(&charge);
        let seal = compile(names[3], &srcs[3], &samples::seal().ctor(ct, cp, cs));
        let sp = parts(&seal);
        assert_eq!((sp.0.len(), sp.1.len()), (1, 167), "KpfCommitteeStruck and KpfExitStruck are written for the seal's script of these lengths (SEAL_PRE, SEAL_SUF)");
        rc = RConsts { charge_tpl: ct, charge_pre: cp, charge_suf: cs, ..rc };
        let exit = compile(names[1], &srcs[1], &samples::exit_struck().ctor_struck(&rc, struck, (&sp.0, &sp.1)));
        rc.exit_tpl = facts(&exit).0;
        let committee = compile(names[0], &srcs[0], &samples::committee_struck().ctor_struck(&rc, dt, struck, (&sp.0, &sp.1)));
        let xp = parts(&exit);
        let exit_args = [ArtifactValue::Bytes(xp.0), ArtifactValue::Bytes(xp.1)];
        let next = StruckChargeConsts {
            committee_len: len_of(&committee),
            committee_slash_sig: sig_len(&committee, names[0], "slash", &[&[eight(), eight(), eight()][..], &exit_args].concat()),
            committee_clear_sig: sig_len(&committee, names[0], "clear", &[eight(), eight(), eight()]),
            exit_len: len_of(&exit),
            exit_sig: sig_len(&exit, names[1], "slash", &[eight(), eight()]),
            committee_slash: tag_of(&committee, "slash"),
            committee_clear: tag_of(&committee, "clear"),
            exit_slash: tag_of(&exit, "slash"),
            exit_clear: tag_of(&exit, "clear"),
            ..cc
        };
        assert_eq!(sig_len(&exit, names[1], "clear", &[eight(), eight()]), next.exit_sig, "the exit's slash and clear take the same arguments");
        let done = next == cc;
        cc = next;
        built = Some((charge, exit, committee, seal));
        if done {
            settled = true;
            break;
        }
    }
    let (charge, exit, committee, seal) = built.expect("compiled");
    assert!(settled, "the struck committee's charge constants did not settle in four rounds");
    let arts = [&committee, &exit, &charge, &seal];
    let jsons: Vec<String> = arts.iter().map(|a| format!("{}\n", serde_json::to_string(a).expect("artifact json"))).collect();
    let dir = "artifacts/committee-struck";
    let mut contracts = serde_json::Map::new();
    for (i, n) in names.iter().enumerate() {
        let c = &arts[i].contracts.values().next().expect("one contract").compiled;
        let (hash, pre, suf) = facts(arts[i]);
        contracts.insert(
            n.to_string(),
            json!({
                "source": format!("contracts/{}", source_path(n)), "source_sha256": sha256_hex(srcs[i].as_bytes()),
                "artifact": format!("{n}.json"), "artifact_sha256": sha256_hex(jsons[i].as_bytes()),
                "template_hash": hex(&hash), "prefix_len": pre, "suffix_len": suf, "state_len": c.state_span.len, "script_len": c.bytecode.len(),
            }),
        );
    }
    let sp = parts(&seal);
    let manifest = json!({
        "format": "kpf-artifacts/committee-struck-2",
        "compiler": format!("silverscript-lang (vendor/kob @ {KOB_COMMIT}, SilverScript v1.0.0), CompileOptions::default(); {}", committee.compiler_version),
        "regenerate": "CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --jobs 2 -- write",
        "contracts": contracts,
        "epoch_table": hex(&tt),
        "day_table": hex(&dt),
        "struck": { "pre": hex(&spre), "suf": hex(&ssuf) },
        "seal": { "pre": hex(&sp.0), "suf": hex(&sp.1) },
        "tags": { "committee_slash": hex(&cc.committee_slash), "committee_clear": hex(&cc.committee_clear), "exit_slash": hex(&cc.exit_slash), "exit_clear": hex(&cc.exit_clear) },
        "lengths": { "committee": cc.committee_len, "committee_slash_sig": cc.committee_slash_sig, "committee_clear_sig": cc.committee_clear_sig, "exit": cc.exit_len, "exit_sig": cc.exit_sig },
    });
    let manifest_text = format!("{}\n", serde_json::to_string_pretty(&manifest).expect("manifest"));
    let mut sums = String::new();
    for (i, n) in names.iter().enumerate() {
        sums.push_str(&format!("{}  {}\n", sha256_hex(srcs[i].as_bytes()), source_path(n)));
    }
    for (i, n) in names.iter().enumerate() {
        sums.push_str(&format!("{}  {dir}/{n}.json\n", sha256_hex(jsons[i].as_bytes())));
    }
    sums.push_str(&format!("{}  {dir}/manifest.json\n", sha256_hex(manifest_text.as_bytes())));
    let mut files: Vec<(String, String)> = names.iter().zip(jsons).map(|(n, j)| (format!("{dir}/{n}.json"), j)).collect();
    files.push((format!("{dir}/manifest.json"), manifest_text));
    files.push((format!("{dir}/SHA256SUMS"), sums));
    files
}

/// The thin family, the main one (docs/DESIGN-COMMITTEE.md 8a), pinned under `contracts/artifacts/` with its manifest
/// and `SHA256SUMS`: `KpfObject`, the one script of every object, and the scripts of the operations, each compiled as the
/// library holds it (version 1). An object's script is `KpfObject`'s with two values of 32 bytes in it, the library's id
/// and the hash of the object's state: the manifest says where they are, found here by compiling with other values.
/// What stands after the state's hash in a price note's script (`byte[N] NOTE_SUF` of KpfPriceWrite and KpfPriceCite).
const NOTE_SUF_LEN: usize = 55;
/// What stands between the state's hash and the writer's key there.
const NOTE_MID_LEN: usize = 1;
/// What stands after the state's hash in an expiry's price note's script, which is the fee pool's (`byte[N] DAY_SUF` of KpfPriceWriteExpiry).
const DAY_SUF_LEN: usize = 103;

fn generate_thin(r: &Path) -> Vec<(String, String)> {
    let names = ["KpfObject", "KpfTAdd", "KpfTBoth", "KpfTClose", "KpfTSettle", "KpfTLate", "KpfTDispute", "KpfTProve", "KpfTLiq", "KpfTLiqSettle", "KpfTCure", "KpfTLiqDispute", "KpfTLiqProve", "KpfTExit", "KpfTExitEnd", "KpfTExitRefute", "KpfTMatch", "KpfTCancel", "KpfTMerge", "KpfTNovate", "KpfTPlace", "KpfTOpen", "KpfTJoin", "KpfTTurn", "KpfTFold", "KpfTLeave", "KpfTReplace", "KpfPriceWrite", "KpfPriceWriteExpiry", "KpfPriceCite", "KpfStmtState", "KpfStmtDispute", "KpfStmtVoid", "KpfStmtAnswerWithdrawTwoLegs", "KpfStmtVoidWrongKind", "KpfStmtAnswerRow", "KpfStmtAnswerPrice", "KpfStmtAnswerWithdraw", "KpfStmtAnswerClose", "KpfBackedDeposit", "KpfLibCopy", "KpfFeeSweep", "KpfFeePay", "KpfPriceNote", "KpfFeePool"];
    let srcs: Vec<String> = names.iter().map(|n| read_norm(&r.join("contracts").join(source_path(n)))).collect();
    let code = |a: &SilAbiArtifact| a.contracts.values().next().expect("one contract").compiled.bytecode.clone();
    let (lib, state) = ([0x4c_u8; 32], [0x5a_u8; 32]);
    let slot_with = |l: [u8; 32], h: [u8; 32]| compile_lib("KpfObject", &srcs[0], &[ArtifactValue::Bytes(l.to_vec()), ArtifactValue::Bytes(h.to_vec())]);
    let slot = slot_with(lib, state);
    let s = code(&slot);
    let at = |other: Vec<u8>| -> usize {
        assert_eq!(other.len(), s.len(), "KpfObject's length does not depend on its values");
        let d: Vec<usize> = (0..s.len()).filter(|i| s[*i] != other[*i]).collect();
        assert!(d.len() == 32 && d[31] - d[0] == 31, "a value of KpfObject is one run of 32 bytes");
        d[0]
    };
    let lib_at = at(code(&slot_with([0x4d; 32], state)));
    let state_at = at(code(&slot_with(lib, [0x5b; 32])));
    assert_eq!(state_at, 2, "the scripts of the library read the state's hash at byte 2 of an object");
    let mut arts = vec![slot];
    // The proofs read the committee's epoch table by its pinned template (the committee family's artifacts on disk).
    let tk = &kpf_protocol::committee_artifacts::xkit().consts;
    let epoch_table = [ArtifactValue::Bytes(tk.epoch_table_tpl.to_vec()), ArtifactValue::Int(tk.epoch_table_pre), ArtifactValue::Int(tk.epoch_table_suf), ArtifactValue::Bytes(tk.attest_tag.to_vec()), ArtifactValue::Int(1)];
    // A price note is an object with two values, the hash of its state (where an object's is) and its writer's key:
    // its writer and its citation hold an output to its script by what stands before, between and after them.
    let note_src = &srcs[names.iter().position(|n| *n == "KpfPriceNote").expect("KpfPriceNote")];
    let owner = [0x6f_u8; 32];
    let note_with = |h: [u8; 32], o: [u8; 32]| code(&compile("KpfPriceNote", note_src, &[ArtifactValue::Bytes(h.to_vec()), ArtifactValue::Bytes(o.to_vec())]));
    let note_code = note_with(state, owner);
    let note_at = |other: Vec<u8>| -> usize {
        assert_eq!(other.len(), note_code.len(), "KpfPriceNote's length does not depend on its values");
        let d: Vec<usize> = (0..note_code.len()).filter(|i| note_code[*i] != other[*i]).collect();
        assert!(d.len() == 32 && d[31] - d[0] == 31, "a value of KpfPriceNote is one run of 32 bytes");
        d[0]
    };
    let owner_at = note_at(note_with(state, [0x70; 32]));
    assert_eq!(note_at(note_with([0x5b; 32], owner)), state_at, "the note's state is where an object's is");
    assert_eq!((owner_at - state_at - 32, note_code.len() - owner_at - 32), (NOTE_MID_LEN, NOTE_SUF_LEN), "the note's script: KpfPriceWrite and KpfPriceCite are written for these lengths");
    let note_parts = [ArtifactValue::Bytes(note_code[..state_at].to_vec()), ArtifactValue::Bytes(note_code[state_at + 32..owner_at].to_vec()), ArtifactValue::Bytes(note_code[owner_at + 32..].to_vec())];
    let note_writer = [epoch_table[0].clone(), epoch_table[1].clone(), epoch_table[2].clone(), epoch_table[3].clone(), note_parts[0].clone(), note_parts[1].clone(), note_parts[2].clone(), ArtifactValue::Int(1)];
    let cite = [note_parts[0].clone(), note_parts[1].clone(), note_parts[2].clone(), ArtifactValue::Int(1)];
    let note_ctor = [ArtifactValue::Bytes(state.to_vec()), ArtifactValue::Bytes(owner.to_vec())];
    // An expiry's price note is an object in the fee pool's form (the fee pool's script with an expiry's state): its writer holds
    // an output to that script by what stands before and after the state's hash.
    assert_eq!(names.last(), Some(&"KpfFeePool"));
    let pool_code = code(&compile("KpfFeePool", srcs.last().expect("the fee pool"), &[ArtifactValue::Bytes(state.to_vec())]));
    assert_eq!(pool_code.len() - state_at - 32, DAY_SUF_LEN, "the fee pool's script: KpfPriceWriteExpiry is written for this length");
    let day_writer = [epoch_table[0].clone(), epoch_table[1].clone(), epoch_table[2].clone(), epoch_table[3].clone(), ArtifactValue::Bytes(pool_code[..state_at].to_vec()), ArtifactValue::Bytes(pool_code[state_at + 32..].to_vec()), ArtifactValue::Int(1)];
    // What reads a citation holds the citing input to KpfPriceCite's script (compiled before it in the list).
    let mut cite_spk: Vec<ArtifactValue> = vec![];
    for i in 1..names.len() {
        // The merge is compiled with what its sender keeps (the library's, the same for every position in it).
        let merge = [ArtifactValue::Int(kpf_protocol::thin::MERGE_TIP), ArtifactValue::Int(1)];
        let novate = [ArtifactValue::Int(kpf_protocol::thin::NOVATE_TIP), ArtifactValue::Int(1)];
        let fee_pool = [ArtifactValue::Bytes(state.to_vec())];
        let ctor: &[ArtifactValue] = if names[i] == "KpfFeePool" { &fee_pool } else if names[i] == "KpfPriceNote" { &note_ctor } else if names[i] == "KpfPriceWrite" { &note_writer } else if names[i] == "KpfPriceWriteExpiry" { &day_writer } else if names[i] == "KpfPriceCite" { &cite } else if names[i] == "KpfStmtAnswerWithdrawTwoLegs" || names[i] == "KpfStmtAnswerPrice" { &cite_spk } else if names[i].ends_with("Prove") || names[i].ends_with("Refute") || names[i] == "KpfFeePay" { &epoch_table } else if names[i] == "KpfTMerge" || names[i] == "KpfTJoin" || names[i] == "KpfTFold" { &merge } else if names[i] == "KpfTLeave" { &novate } else if names[i] == "KpfTNovate" { &novate } else { &[ArtifactValue::Int(1)] };
        // The library's scripts are compiled with LIBRARY_OPTIONS; the thin position family's (legacy) and the two
        // objects whose scripts the price notes' writers are written for (`NOTE_MID_LEN`, `DAY_SUF_LEN`) as before.
        let legacy = names[i].starts_with("KpfT") || names[i] == "KpfPriceNote" || names[i] == "KpfFeePool";
        arts.push(if legacy { compile(names[i], &srcs[i], ctor) } else { compile_lib(names[i], &srcs[i], ctor) });
        if names[i] == "KpfPriceCite" {
            let spk = kpf_protocol::tx::p2sh_spk(&code(arts.last().expect("KpfPriceCite")));
            cite_spk = vec![ArtifactValue::Bytes([&spk.version().to_le_bytes()[..], spk.script()].concat()), ArtifactValue::Int(1)];
        }
    }
    // The fee pool is an object as KpfObject is, with one value: the scripts read its state's hash where they read an
    // object's.
    let fee_pool_code = code(arts.last().expect("the fee pool"));
    let other = code(&compile("KpfFeePool", srcs.last().expect("the fee pool"), &[ArtifactValue::Bytes([0x5b; 32].to_vec())]));
    assert_eq!(fee_pool_code.len(), other.len(), "KpfFeePool's length does not depend on its value");
    let d: Vec<usize> = (0..fee_pool_code.len()).filter(|i| fee_pool_code[*i] != other[*i]).collect();
    assert!(d.len() == 32 && d[0] == state_at && d[31] == state_at + 31, "the fee pool's state is where an object's is");
    let jsons: Vec<String> = arts.iter().map(|a| format!("{}\n", serde_json::to_string(a).expect("artifact json"))).collect();
    let mut contracts = serde_json::Map::new();
    for (i, n) in names.iter().enumerate() {
        contracts.insert(
            n.to_string(),
            json!({
                "source": format!("contracts/{}", source_path(n)), "source_sha256": sha256_hex(srcs[i].as_bytes()),
                "artifact": format!("{n}.json"), "artifact_sha256": sha256_hex(jsons[i].as_bytes()),
                "script_len": code(&arts[i]).len(),
            }),
        );
    }
    let manifest = json!({
        "format": "kpf-artifacts/thin-2",
        "compiler": format!("silverscript-lang (vendor/kob @ {KOB_COMMIT}, SilverScript v1.0.0), {LIBRARY_OPTIONS_TEXT} but the thin position family, KpfPriceNote and KpfFeePool: CompileOptions::default(); {}", arts[0].compiler_version),
        "regenerate": "CARGO_BUILD_JOBS=2 cargo run -p kpf-artifacts --jobs 2 -- write",
        "slot": { "lib_at": lib_at, "state_at": state_at, "sample_lib": hex(&lib), "sample_state": hex(&state) },
        "note": { "owner_at": owner_at, "sample_owner": hex(&owner) },
        "contracts": contracts,
    });
    let manifest_text = format!("{}\n", serde_json::to_string_pretty(&manifest).expect("manifest"));
    let mut sums = String::new();
    for (i, n) in names.iter().enumerate() {
        sums.push_str(&format!("{}  {}\n", sha256_hex(srcs[i].as_bytes()), source_path(n)));
    }
    for (i, n) in names.iter().enumerate() {
        sums.push_str(&format!("{}  artifacts/{n}.json\n", sha256_hex(jsons[i].as_bytes())));
    }
    sums.push_str(&format!("{}  artifacts/manifest.json\n", sha256_hex(manifest_text.as_bytes())));
    let mut files: Vec<(String, String)> = names.iter().zip(jsons).map(|(n, j)| (format!("artifacts/{n}.json"), j)).collect();
    files.push(("artifacts/manifest.json".into(), manifest_text));
    files.push(("artifacts/SHA256SUMS".into(), sums));
    files
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Writes the generated files under `contracts/`.
pub fn write() -> Vec<String> {
    let r = root().join("contracts");
    generate()
        .into_iter()
        .map(|(rel, text)| {
            let p = r.join(&rel);
            if let Some(d) = p.parent() {
                std::fs::create_dir_all(d).unwrap_or_else(|e| panic!("{}: {e}", d.display()));
            }
            std::fs::write(p, text).unwrap_or_else(|e| panic!("{rel}: {e}"));
            rel
        })
        .collect()
}

/// The differences between a fresh compile and the committed files (empty when they agree).
pub fn check() -> Vec<String> {
    let r = root().join("contracts");
    generate()
        .into_iter()
        .filter_map(|(rel, text)| match std::fs::read_to_string(r.join(&rel)) {
            Ok(have) if have.replace("\r\n", "\n") == text => None,
            Ok(_) => Some(format!("contracts/{rel} differs from a fresh compile")),
            Err(e) => Some(format!("contracts/{rel}: {e}")),
        })
        .collect()
}
