//! Review T35, the tool of step 3's part B (docs/DESIGN-STEP3-OFFERED.md, "As built, part B"): the fee of a transaction
//! bound to a time (`fees.rs`) against fabricated node answers, in process; and the watch's loop (`bwatch.rs`) offline on
//! files as `bilateral5_cli.rs` runs it (its harness, copied). No node is used.
//!
//! Tests whose name says `defect` assert what the tool does today and say what would be right.
//!
//! Corrected after the review (3 December 2026, "T35's findings corrected" in the paper): `t35_4_one_log_judges_one_market`
//! (was `t35_4_defect_one_log_judges_every_market`), `t35_5_a_node_without_its_present_is_an_error` (was
//! `t35_5_defect_a_node_without_its_present_prices_a_statement_for_years`), `t35_6_the_floor_the_cap_and_force` turned to
//! the rule of the cap and of a statement with no estimate, and `t35_1_the_loop_voids_at_the_relay_floor` (was
//! `t35_1_defect_the_loop_pays_more_to_void_than_the_void_pays`); each test says what it asserted before.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_cli::args::Args;
use kpf_cli::fees::{held_to_cap, pick, priced, priced_as, sign_floor, Bound, Estimate};
use kpf_cli::node::{Node, Transport};
use kpf_protocol::bilateral::{Out, Outs, Statement, NOTE_MIN};
use kpf_protocol::bilateral_build::{bilateral_lib_genesis, bilateral_lib_scripts};
use kpf_protocol::committee::blake2b;
use kpf_protocol::oracle_build::OLive;
use kpf_protocol::thin_build::{stated_void_shown, Payer};
use kpf_protocol::tx::{p2pk_spk, FeeMode, KeySet, KeyUtxo, MIN_FEE_RATE};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// A node that answers from a table.
#[derive(Default)]
struct Mock {
    answers: BTreeMap<String, Value>,
}
impl Transport for Mock {
    fn call(&mut self, method: &str, _: Value) -> Result<Value, String> {
        self.answers.get(method).cloned().ok_or_else(|| format!("no answer for {method}"))
    }
}
/// Live run 35's busy node: 115 to 700 sompi a gram.
fn busy() -> Value {
    json!({"estimate": {
        "priorityBucket": {"feerate": 700.4, "estimatedSeconds": 0.9},
        "normalBuckets": [{"feerate": 400.0, "estimatedSeconds": 4.0}, {"feerate": 250.0, "estimatedSeconds": 12.0}, {"feerate": 160.0, "estimatedSeconds": 40.0}],
        "lowBuckets": [{"feerate": 115.0, "estimatedSeconds": 900.0}]
    }})
}
fn node(dag: Value, est: Option<Value>) -> Node<Mock> {
    let mut m = Mock::default();
    m.answers.insert("getBlockDagInfo".into(), dag);
    if let Some(v) = est {
        m.answers.insert("getFeeEstimate".into(), v);
    }
    Node::new(m)
}
fn args(v: &[&str]) -> Args {
    Args::parse(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap()
}
fn forced(v: &[&str]) -> Args {
    let mut a = args(v);
    a.set("force", "");
    a
}

/// T35-5, turned round (it was `t35_5_defect_a_node_without_its_present_prices_a_statement_for_years`: an answer with no
/// `virtualDaaScore`, or one that does not parse, read as DAA 0, and live run 35's close was priced at the low bucket,
/// 115 sompi a gram, for years of time). Now such an answer is an error: nothing is priced or sent by it. With its
/// present, the priority bucket of 701, as before.
#[test]
fn t35_5_a_node_without_its_present_is_an_error() {
    let mut n = node(json!({"network": "testnet-10"}), Some(busy()));
    let err = priced(&args(&["x"]), &mut n, Bound::Land(638_989_500)).expect_err("no present: an error");
    assert!(err.contains("getBlockDagInfo gives no virtualDaaScore"), "{err}");
    let mut n = node(json!({"network": "testnet-10", "virtualDaaScore": "638989446x"}), Some(busy()));
    let err = priced(&args(&["x"]), &mut n, Bound::Land(638_989_500)).expect_err("a present that does not parse: an error");
    assert!(err.contains("is not a DAA score"), "{err}");
    let mut n = node(json!({"network": "testnet-10", "virtualDaaScore": 638_989_446u64}), Some(busy()));
    assert_eq!(priced(&args(&["x"]), &mut n, Bound::Land(638_989_500)).unwrap().rate, 701);
}

/// T35-6, turned round (it was: no estimate paid a statement the relay floor, said and not refused; `--force` lifted
/// both the cap and the refusal of a time past). Now: a node that gives no estimate leaves a statement refused unless
/// `--fee-rate`, and a dispute sent at the floor with a warning (review T36-5; a race is still paid the floor); a feerate of 10^9 is held by `--fee-max`
/// (1 KAS), and `--force` does not lift it (a larger `--fee-max` does); a statement whose time is past is refused,
/// `--force` or not, and a dispute past its time is still sent with `--force`.
#[test]
fn t35_6_the_floor_the_cap_and_force() {
    let now = json!({"network": "testnet-10", "virtualDaaScore": 1_000u64});
    let mut n = node(now.clone(), None);
    let err = priced_as(&args(&["x"]), &mut n, Bound::Land(1_050), true).expect_err("no estimate: a statement refused");
    assert!(err.contains("REFUSED: the node gave no fee estimate") && err.contains("--fee-rate N"), "{err}");
    // (Review T36-5: a dispute with no estimate is sent at the floor, said; it was refused, and the lie stood.)
    assert_eq!(priced(&args(&["x"]), &mut n, Bound::Land(1_050)).unwrap().rate, MIN_FEE_RATE, "a dispute: the floor, said");
    assert_eq!(priced(&args(&["x", "--fee-rate", "250"]), &mut n, Bound::Land(1_050)).unwrap().rate, 250);
    assert_eq!(priced(&args(&["x"]), &mut n, Bound::Race).unwrap().rate, MIN_FEE_RATE, "a race: the floor, said");
    let absurd = json!({"priorityBucket": {"feerate": 1.0e9, "estimatedSeconds": 0.5}});
    let mut n = node(now.clone(), Some(absurd));
    let p = priced(&args(&["x"]), &mut n, Bound::Land(1_100)).unwrap();
    assert_eq!(p.rate, 1_000_000_000);
    let fee = 3_500u64 * p.rate;
    assert!(held_to_cap(&args(&["x"]), &p, fee).is_err(), "35,000 KAS refused by the cap");
    let err = held_to_cap(&forced(&["x"]), &p, fee).expect_err("--force does not lift the cap");
    assert!(err.contains("--force does not lift it"), "{err}");
    assert!(held_to_cap(&args(&["x", "--fee-max", "40000"]), &p, fee).is_ok(), "a larger --fee-max does (the fee is 35,000 KAS)");
    let mut n = node(now, Some(busy()));
    let err = priced_as(&forced(&["x"]), &mut n, Bound::Land(900), true).expect_err("a statement past its time");
    assert!(err.contains("a statement past its max delay is not sent, --force or not"), "{err}");
    assert!(priced_as(&forced(&["x"]), &mut n, Bound::Land(900), false).is_ok(), "a dispute past its time: --force sends it");
    // The seconds: (d - now) / 10, where the chain makes about 9.95 DAA a second: 100 DAA counted as 10.0 s where they
    // last about 10.05 s; the error leaves the transaction a little more time than counted.
    let e = Estimate::parse(&busy()).unwrap();
    assert_eq!(pick(&e, 10.0).rate, 400);
}

/// T35-1 at the tool, turned round (it was `t35_1_defect_the_loop_pays_more_to_void_than_the_void_pays`: the loop's
/// void was priced on the mass a block counts, `Bound::Before`, 0.87 KAS at live run 35's node for a late statement of
/// the least bond, and refused past the last time to dispute). Now a void is signed at the relay floor of its compute
/// mass whatever the node says (`fees::sign_floor`; the loop's `send` with no bound): no dispute takes a late statement,
/// so it races nothing a late landing loses. B's loop ends A's late statement of the least bond: it pays 0.005377 KAS
/// and nets +0.092623 KAS (its 0.1 KAS, in its change, less the copy's fee and the network's), and B's margin is
/// credited A's quarter, 0.025 KAS. `--fee-rate 300` pays 300 of the compute mass.
#[test]
fn t35_1_the_loop_voids_at_the_relay_floor() {
    let kp = |s: u8| secp256k1::Keypair::from_secret_key(&secp256k1::Secp256k1::new(), &secp256k1::SecretKey::from_slice(&[s; 32]).unwrap());
    let xk = |k: &secp256k1::Keypair| k.x_only_public_key().0.serialize();
    let (a, b, f) = (kp(1), kp(2), kp(9));
    let mut keys = KeySet::new();
    for k in [&a, &b, &f] {
        keys.add_keypair(*k);
    }
    let coin = |key: [u8; 32], n: u8| KeyUtxo { outpoint: TransactionOutpoint { transaction_id: TransactionId::from_bytes([n; 32]), index: 0 }, amount: 1_000 * KAS, daa: 6_000, key };
    let funds = [coin(xk(&f), 1)];
    // (A library of the twenty-eight of a reserve on either side too: 1,375 KAS at 11 KAS a copy.)
    let funds: Vec<kpf_protocol::tx::KeyUtxo> = funds.iter().map(|u| kpf_protocol::tx::KeyUtxo { amount: 2_000 * 100_000_000, ..u.clone() }).collect();
    let (g, lib) = bilateral_lib_genesis(1, 13 * KAS, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).unwrap();
    let gs = g.sign(&keys).unwrap();
    let void = bilateral_lib_scripts(&gs.tx, 6_000).into_iter().find(|s| s.s == "KpfStmtVoid").unwrap();
    // A's late withdrawal of the least bond on a bilateral position (shown in 216 bytes: A's key, B's, then A's margin
    // and B's, 20 KAS each).
    let m = (20 * KAS).to_le_bytes();
    let shown = [vec![0x20], vec![7u8; 32], vec![0x20], xk(&a).to_vec(), vec![0x20], xk(&b).to_vec(), vec![0x08], m.to_vec(), vec![0x08], m.to_vec(), vec![7u8; 99]].concat();
    let t0 = 638_989_400i64;
    let st = Statement { position: blake2b(&shown), dispute_period: 600, max_delay: 100, kind: 2, t0, arg: [0x42; 32], outs: Outs::of(&[Out { key: true, to: xk(&a), value: 20 * KAS as i64 }]).unwrap(), bond: NOTE_MIN, stater_key: xk(&a), held: 20 * KAS as i64 };
    let lv = OLive { s: st, value: 20 * KAS + NOTE_MIN as u64, id: Some(Hash::from_bytes([0x52; 32])), op: TransactionOutpoint { transaction_id: TransactionId::from_bytes([3; 32]), index: 0 }, daa: (t0 + 101) as u64 };
    let built = stated_void_shown(&lib, &lv, &shown, &void, xk(&b), Payer { funds: &[coin(xk(&b), 4)], change_to: xk(&b), rate: MIN_FEE_RATE }).unwrap();
    assert!(matches!(built.mode, FeeMode::Relay));
    let sg = sign_floor(&args(&["x"]), built, &keys, "a void").unwrap();
    let b_gets = sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&xk(&b))).map(|o| o.value as i64).sum::<i64>() - 1_000 * KAS as i64;
    println!("T35-1 at the tool: the loop pays {} sompi of fee ({} grams of compute, {} a block counts), B nets {} sompi", sg.fee, sg.mass.compute, sg.mass.priority_mass, b_gets);
    // (The relay floor of the fee mass, the greater of the compute mass and the transient mass normalized: since branch
    // par/script the void's script is 498 bytes longer, and its transient mass is the greater.)
    assert_eq!(sg.fee, sg.mass.fee_mass * MIN_FEE_RATE, "the relay floor of the fee mass");
    assert_eq!(b_gets, 10_000_000 - 200_000 - sg.fee as i64, "B nets its 0.1 KAS less the copy's fee and the network's");
    assert!(b_gets > 9_000_000);
    assert_eq!(sg.tx.outputs[0].value, 20 * KAS + 2_500_000, "A's quarter in the position (B's margin)");
    // --fee-rate 300: 300 of the compute mass.
    let built = stated_void_shown(&lib, &lv, &shown, &void, xk(&b), Payer { funds: &[coin(xk(&b), 4)], change_to: xk(&b), rate: 300 }).unwrap();
    let sg3 = sign_floor(&args(&["x", "--fee-rate", "300"]), built, &keys, "a void").unwrap();
    assert_eq!(sg3.fee, sg3.mass.fee_mass * 300);
}

/// T35-4, turned round (it was `t35_4_defect_one_log_judges_every_market`: one log without `MARKET=` judged the second
/// market's leg against the first market's feed, said WRONG and disputed a right close). A position of two legs of two
/// markets (merged across markets, as live run 35 did), B's right close of the grid time 31,000 at 10 KAS in the first
/// market and 20 in the second. The loop given one log without `MARKET=` is refused at its start (the folder holds
/// positions of two markets) and disputes nothing. Given each market's log, it disputes nothing. Given the first
/// market's alone, labelled, it does not judge the second leg, never by the first market's log, and alarms that the
/// second market has no log. `position close` with one `--feed-log` on this position is refused.
#[test]
fn t35_4_one_log_judges_one_market() {
    let mut h = H::new("t35");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let m1 = h.market("1", FEED, &genesis, &[]);
    let m2 = h.market("2", FEED2, &genesis, &[]);
    let lib = h.lib(&funder, 4);
    let script = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (place, mat, merge, state) = (script(&h, "KpfOrderPlace"), script(&h, "KpfOrderMatch"), script(&h, "KpfBiMerge"), script(&h, "KpfBiState"));
    for name in ["KpfStmtDisputePoint", "KpfBiAnswerClose", "KpfBiAnswerWithdraw", "KpfStmtAnswerRow", "KpfStmtApply", "KpfStmtVoid"] {
        script(&h, name);
    }
    let mut anchor = 0usize;
    let mut position = |h: &mut H, market: &str, units: &str| -> String {
        let mut order = |h: &mut H, who: &str, way: &str| -> String {
            let (dd, _) = h.build(who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", market, "--units", units, "--price", "10", "--margin", "40", "--anchor", &lib.anchors[anchor % 4], "--registry", &lib.registry, "--script", &place]);
            anchor += 1;
            h.obj(&dd, "bilateral-order", 30_100 + 10 * anchor as u64)
        };
        let lo = order(h, &a, "long");
        let so = order(h, &b, "short");
        let (dd, _) = h.build(&funder, &["order", "match", "--long", &lo, "--short", &so, "--script", &mat, "--daa", "30500"]);
        h.obj(&dd, "bilateral-position", 30_600)
    };
    let y1 = position(&mut h, &m1, "1");
    let y2 = position(&mut h, &m2, "1");
    let (dd, out) = h.build_at(&funder, 30_601, &["position", "merge", "--position", &y1, "--with", &y2, "--script", &merge]);
    assert!(out.contains("of 2 legs"), "{out}");
    let both = h.obj(&dd, "bilateral-position", 30_700);
    // B closes alone at the grid time 31,000: 10 KAS in the first market, 20 in the second (each the market's own).
    let (dd, out) = h.build_at(&b, 31_000, &["position", "close", "--position", &both, "--side", "b", "--t0", "31000", "--price", "10", "--price", "20", "--force", "--script", &state]);
    assert!(out.contains("a price a market"), "{out}");
    let close = h.obj(&dd, "bilateral-statement", 31_010);
    let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    let (f1, f2) = (h.p("feed-m1.log"), h.p("feed-m2.log"));
    std::fs::write(&f1, format!("{}\n", json!({"tick": 31000, "t": now_ms, "p": 10}))).unwrap();
    std::fs::write(&f2, format!("{}\n", json!({"tick": 31000, "t": now_ms, "p": 20}))).unwrap();
    let coins = h.funding_at(1_000, 31_000);
    let looped = |h: &H, tag: &str, feeds: &[String]| -> (bool, String) {
        let w = h.p(tag);
        std::fs::create_dir_all(&w).unwrap();
        std::fs::copy(&close, format!("{w}/close.json")).unwrap();
        let mut args: Vec<String> = ["executor", "run", "--dir", &w, "--watch-for", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", "31020", "--rounds", "1", "--funder", &c, "--funding", &coins, "--out-dir", &w].iter().map(|s| s.to_string()).collect();
        for f in feeds {
            args.extend(["--feed-log".to_string(), f.clone()]);
        }
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let (ok, out, err) = h.run(&refs);
        (ok, format!("{out}{err}"))
    };
    // One log without MARKET=: refused at the start, nothing judged, nothing disputed.
    let (ok, out) = looped(&h, "w-one", &[f1.clone()]);
    println!("T35-4, one unlabelled log:\n{out}");
    assert!(!ok && out.contains("REFUSED: --feed-log FILE names no market, and the folder holds positions of 2 markets") && !out.contains("== statement dispute"), "{out}");
    // Each market's log: nothing disputed.
    let (ok, out) = looped(&h, "w-two", &[format!("{m1}={f1}"), format!("{m2}={f2}")]);
    assert!(ok && !out.contains("WRONG") && !out.contains("== statement dispute"), "{out}");
    // The first market's alone, labelled: the second leg is not judged, never by the first market's log; alarms.
    let (ok, out) = looped(&h, "w-first", &[format!("{m1}={f1}")]);
    assert!(ok && out.contains("has no log of its own (--feed-log MARKET=FILE): its leg is not judged") && out.contains("has no log (--feed-log MARKET=FILE): the legs of it are not judged") && !out.contains("WRONG") && !out.contains("== statement dispute"), "{out}");
    // A statement command with one --feed-log on a position of two markets: refused.
    let err = h.try_build_at(&b, 31_000, &["position", "close", "--position", &both, "--side", "b", "--feed-log", &f1, "--script", &state]).expect_err("refused");
    assert!(err.contains("REFUSED: --feed-log FILE is the log of one feed and names no market, and this position's legs are of 2 markets"), "{err}");
}

/// Review T35-9 and T35-7, on the position of two markets of `t35_4`: B's close of the grid time 31,000 at 10 KAS in the
/// first market and 20 in the second.
///  - T35-9: the loop, given each market's log with the second market's at 10 KAS (so that B's 20 is a lie), judges it
///    WRONG; its bond (16 KAS) is above `--bond-max 1`, so it is not disputed; a dispute period after its landing (DAA
///    31,700, the last time to dispute it) the loop does not apply it, and says so with what it judged and why it did
///    not dispute it. Before: duty 5 applied it, closing the user's own last seconds to dispute it by hand.
///  - T35-7: `statement kill` on B's statement file (its transaction beside it): before its last time to land (DAA
///    31,100) refused unless `--force`; after it, the kill spends the statement's own funding coin back to its funder,
///    and nothing else; a funder whose coins are not the statement's is refused. `position close` offline says how to
///    kill it later.
#[test]
fn t35_9_and_t35_7_no_apply_of_a_lie_judged_and_the_kill() {
    let mut h = H::new("t35-9");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let m1 = h.market("1", FEED, &genesis, &[]);
    let m2 = h.market("2", FEED2, &genesis, &[]);
    let lib = h.lib(&funder, 4);
    let script = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (place, mat, merge, state) = (script(&h, "KpfOrderPlace"), script(&h, "KpfOrderMatch"), script(&h, "KpfBiMerge"), script(&h, "KpfBiState"));
    for name in ["KpfStmtDisputePoint", "KpfBiAnswerClose", "KpfBiAnswerWithdraw", "KpfStmtAnswerRow", "KpfStmtApply", "KpfStmtVoid"] {
        script(&h, name);
    }
    let mut anchor = 0usize;
    let mut position = |h: &mut H, market: &str, units: &str| -> String {
        let mut order = |h: &mut H, who: &str, way: &str| -> String {
            let (dd, _) = h.build(who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", market, "--units", units, "--price", "10", "--margin", "40", "--anchor", &lib.anchors[anchor % 4], "--registry", &lib.registry, "--script", &place]);
            anchor += 1;
            h.obj(&dd, "bilateral-order", 30_100 + 10 * anchor as u64)
        };
        let lo = order(h, &a, "long");
        let so = order(h, &b, "short");
        let (dd, _) = h.build(&funder, &["order", "match", "--long", &lo, "--short", &so, "--script", &mat, "--daa", "30500"]);
        h.obj(&dd, "bilateral-position", 30_600)
    };
    let y1 = position(&mut h, &m1, "1");
    let y2 = position(&mut h, &m2, "1");
    let (dd, _) = h.build_at(&funder, 30_601, &["position", "merge", "--position", &y1, "--with", &y2, "--script", &merge]);
    let both = h.obj(&dd, "bilateral-position", 30_700);
    let (dd, out) = h.build_at(&b, 31_000, &["position", "close", "--position", &both, "--side", "b", "--t0", "31000", "--price", "10", "--price", "20", "--force", "--script", &state]);
    assert!(out.contains("where it has not landed by DAA 31100, kill it before anyone lands it late: `kpf statement kill"), "{out}");
    let close = h.obj(&dd, "bilateral-statement", 31_010);
    let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    let (f1, f2) = (h.p("feed-m1.log"), h.p("feed-m2-at-10.log"));
    std::fs::write(&f1, format!("{}\n", json!({"tick": 31000, "t": now_ms, "p": 10}))).unwrap();
    std::fs::write(&f2, format!("{}\n", json!({"tick": 31000, "t": now_ms, "p": 10}))).unwrap();
    // T35-9: judged WRONG, not disputed (its bond above --bond-max), and not applied after its period.
    let coins = h.funding_at(1_000, 31_000);
    let w = h.p("w-judged");
    std::fs::create_dir_all(&w).unwrap();
    std::fs::copy(&close, format!("{w}/close.json")).unwrap();
    let (l1, l2) = (format!("{m1}={f1}"), format!("{m2}={f2}"));
    let out = h.ok(&["executor", "run", "--dir", &w, "--watch-for", &a, "--bond-max", "1", "--scripts", &lib.dir, "--daa", "31700", "--rounds", "1", "--funder", &c, "--funding", &coins, "--out-dir", &w, "--feed-log", &l1, "--feed-log", &l2]);
    println!("T35-9:\n{out}");
    assert!(out.contains("WRONG: a close alone (kind 4) by side B of DAA 31000: its price 20 KAS is beyond the tolerance"), "{out}");
    assert!(out.contains("not applied: ") && out.contains("was judged WRONG") && out.contains("not disputed: a price point's bond of 16 KAS is above --bond-max 1 KAS"), "{out}");
    assert!(!out.contains("== statement apply") && !out.contains("== statement dispute"), "{out}");
    // T35-7: the kill of B's statement. Its funding coin is the one `try_build_at` gave the close (100,000 KAS at 31,000).
    let tx_file = std::fs::read_dir(&dd).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json") && std::fs::read_to_string(p).unwrap().contains("position close")).expect("the close's transaction");
    let tx: Value = serde_json::from_str(&std::fs::read_to_string(&tx_file).unwrap()).unwrap();
    let ins = tx["transaction"]["inputs"].as_array().unwrap();
    let funded = ins.last().unwrap()["previousOutpoint"].clone();
    let coin = h.p("close-coin.json");
    std::fs::write(&coin, serde_json::to_string(&json!([{ "txid": funded["transactionId"], "index": funded["index"], "amount": 100_000 * KAS, "daa": 31_000 }])).unwrap()).unwrap();
    let kill_dir = h.p("kill");
    let (ok, kout, kerr) = h.run(&["statement", "kill", "--statement", &close, "--daa", "31050", "--funder", &b, "--funding", &coin, "--out-dir", &kill_dir]);
    assert!(!ok && format!("{kout}{kerr}").contains("REFUSED: the statement may still land in time (DAA 31050, its last time 31100)"), "{kout}{kerr}");
    let kout = h.ok(&["statement", "kill", "--statement", &close, "--daa", "31101", "--funder", &b, "--funding", &coin, "--out-dir", &kill_dir]);
    println!("T35-7:\n{kout}");
    assert!(kout.contains("== statement kill") && kout.contains("is spent back to its funder, so that the statement, which spends it too, never lands") && kout.contains("not submitted"), "{kout}");
    let killed = std::fs::read_dir(format!("{kill_dir}/dry-run")).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("the kill's transaction");
    let kv: Value = serde_json::from_str(&std::fs::read_to_string(&killed).unwrap()).unwrap();
    let kins = kv["transaction"]["inputs"].as_array().unwrap();
    assert_eq!((kins.len(), &kins[0]["previousOutpoint"]["transactionId"], &kins[0]["previousOutpoint"]["index"]), (1, &funded["transactionId"], &funded["index"]), "the kill spends the statement's own coin, alone");
    assert_eq!(kv["transaction"]["outputs"].as_array().unwrap().len(), 1, "back to the funder, one output");
    // Another funder's coins are not the statement's: refused.
    let other = h.funding_at(1_000, 31_000);
    let (ok, kout, kerr) = h.run(&["statement", "kill", "--statement", &close, "--daa", "31101", "--funder", &c, "--funding", &other, "--out-dir", &kill_dir]);
    assert!(!ok && format!("{kout}{kerr}").contains("none of the statement's coins is an unspent coin of the funder"), "{kout}{kerr}");
}

// ------------------------------------------------------------------------------------------- the harness (copied)

struct H {
    dir: PathBuf,
    n: usize,
}
impl Drop for H {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
struct Lib {
    dir: String,
    registry: String,
    anchors: Vec<String>,
}
impl H {
    fn new(tag: &str) -> H {
        let dir = std::env::temp_dir().join(format!("kpf-t35-cli-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        H { dir, n: 0 }
    }
    fn p(&self, name: &str) -> String {
        self.dir.join(name).display().to_string()
    }
    fn run(&self, args: &[&str]) -> (bool, String, String) {
        let o = Command::new(env!("CARGO_BIN_EXE_kpf")).args(args).output().expect("run kpf");
        (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
    }
    fn ok(&self, args: &[&str]) -> String {
        let (ok, out, err) = self.run(args);
        assert!(ok, "kpf {args:?} failed:\n{err}\n{out}");
        out
    }
    fn key(&self, name: &str) -> String {
        let path = self.p(&format!("{name}.key.json"));
        self.ok(&["key", "create", "--out", &path]);
        path
    }
    fn market(&mut self, tag: &str, feed_text: &str, genesis: &str, more: &[&str]) -> String {
        let feed = self.p(&format!("feed{tag}.txt"));
        std::fs::write(&feed, feed_text).unwrap();
        let market = self.p(&format!("market{tag}.json"));
        let mut args = vec!["market", "create", "--committee", genesis, "--feed", &feed, "--out", &market];
        args.extend_from_slice(more);
        self.ok(&args);
        market
    }
    fn lib(&mut self, funder: &str, anchors: usize) -> Lib {
        let n = anchors.to_string();
        let (dir, out) = self.build(funder, &["library", "create", "--form", "bilateral", "--anchors", &n]);
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        assert_eq!(anchors_files.len(), anchors);
        Lib { dir, registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0x735_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS, "daa": daa }])).unwrap()).unwrap();
        path
    }
    fn try_build_at(&mut self, funder: &str, daa: u64, args: &[&str]) -> Result<(String, String), String> {
        let fund = self.funding_at(100_000, daa);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        let (ok, stdout, stderr) = self.run(&a);
        if !ok {
            return Err(format!("{stderr}\n{stdout}"));
        }
        assert!(stdout.contains("not submitted"), "{stdout}");
        Ok((format!("{out}/dry-run"), stdout))
    }
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        self.try_build_at(funder, 0, args).unwrap_or_else(|e| panic!("kpf {args:?} failed:\n{e}"))
    }
    fn build_at(&mut self, funder: &str, daa: u64, args: &[&str]) -> (String, String) {
        self.try_build_at(funder, daa, args).unwrap_or_else(|e| panic!("kpf {args:?} failed:\n{e}"))
    }
    fn objs(&self, dir: &str, kind: &str, daa: u64) -> Vec<String> {
        let want = format!("-{}.json", kind.replace(' ', "-"));
        let mut all: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.to_string_lossy().ends_with(&want) && !p.file_name().unwrap().to_string_lossy().contains(&format!("-disputed{want}"))).collect();
        all.sort();
        for f in &all {
            let mut v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
            v["daa"] = json!(daa);
            std::fs::write(f, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        }
        all.iter().map(|f| f.display().to_string()).collect()
    }
    fn obj(&self, dir: &str, kind: &str, daa: u64) -> String {
        // (Of a source compiled into several scripts, a copy of each part there: `--script FILE,FILE`, docs/DESIGN-SPLIT.md.)
        if let Some(n) = kind.strip_prefix("script-").filter(|n| kpf_protocol::split::is_source(n)) {
            let there = |p: &str| std::fs::read_dir(dir).unwrap().any(|e| e.unwrap().path().to_string_lossy().ends_with(&format!("-script-{p}.json")));
            return kpf_protocol::split::PARTS.iter().filter(|p| p.source == n && there(p.name)).map(|p| self.obj(dir, &format!("script-{}", p.name), daa)).collect::<Vec<_>>().join(",");
        }
        self.objs(dir, kind, daa).first().unwrap_or_else(|| panic!("no {kind} in {dir}")).clone()
    }
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
const FEED2: &str = "kpf feed definition v1\nquantity: another example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
