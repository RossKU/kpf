//! Review T35, the tool of step 3's part B (docs/DESIGN-STEP3-OFFERED.md, "As built, part B"): the fee of a transaction
//! bound to a time (`fees.rs`) against fabricated node answers, in process; and the watch's loop (`bwatch.rs`) offline on
//! files as `bilateral5_cli.rs` runs it (its harness, copied). No node is used.
//!
//! Tests whose name says `defect` assert what the tool does today and say what would be right.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_cli::args::Args;
use kpf_cli::fees::{held_to_cap, pick, priced, Bound, Estimate, FEE_MAX_DEFAULT};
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

/// T35-5 (a defect: low to medium). `Node::check_network` reads the present from `virtualDaaScore` and takes 0 where the
/// answer has none (or one of another type); `priced` then counts the time a statement has from DAA 0: years. A
/// statement of live run 35's close (it must land by 638,989,500) is priced at the low bucket, 115 sompi a gram
/// (estimated 900 s), where the node's present gives it 5.4 s and the priority bucket of 701. The refusal of a time past
/// is never reached. Right: an answer without the present is an error (as one without the network is).
#[test]
fn t35_5_defect_a_node_without_its_present_prices_a_statement_for_years() {
    let mut n = node(json!({"network": "testnet-10"}), Some(busy()));
    let p = priced(&args(&["x"]), &mut n, Bound::Land(638_989_500)).expect("priced, not refused");
    assert_eq!(p.rate, 115, "the cheapest bucket: {}", p.why);
    assert!(p.why.contains("now 0"), "{}", p.why);
    // A string present of another spelling, the same.
    let mut n = node(json!({"network": "testnet-10", "virtualDaaScore": "638989446x"}), Some(busy()));
    assert_eq!(priced(&args(&["x"]), &mut n, Bound::Land(638_989_500)).unwrap().rate, 115);
    // With its present, the priority bucket.
    let mut n = node(json!({"network": "testnet-10", "virtualDaaScore": 638_989_446u64}), Some(busy()));
    assert_eq!(priced(&args(&["x"]), &mut n, Bound::Land(638_989_500)).unwrap().rate, 701);
}

/// T35-6 (low). A node that gives no estimate is paid the relay floor for a statement, said and not refused; a node that
/// says a feerate of 10^9 sompi a gram is held by `--fee-max` (1 KAS) unless `--force`, and `--force` is the one switch
/// of both refusals of `fees.rs` (a time past, a fee above the cap): a statement forced past its time pays whatever the
/// node asks, up to the funder's four largest coins. Stale and lying estimates cannot be told: the answer has no time.
#[test]
fn t35_6_the_floor_the_cap_and_force() {
    let now = json!({"network": "testnet-10", "virtualDaaScore": 1_000u64});
    let mut n = node(now.clone(), None);
    let p = priced(&args(&["x"]), &mut n, Bound::Land(1_050)).expect("no estimate: priced at the floor, not refused");
    assert_eq!(p.rate, MIN_FEE_RATE);
    let absurd = json!({"priorityBucket": {"feerate": 1.0e9, "estimatedSeconds": 0.5}});
    let mut n = node(now.clone(), Some(absurd));
    let p = priced(&args(&["x"]), &mut n, Bound::Land(1_100)).unwrap();
    assert_eq!(p.rate, 1_000_000_000);
    let fee = 3_500u64 * p.rate;
    assert!(held_to_cap(&args(&["x"]), &p, fee).is_err(), "35 KAS refused by the cap");
    assert!(held_to_cap(&forced(&["x"]), &p, fee).is_ok(), "--force: paid");
    let mut n = node(now, Some(busy()));
    assert!(priced(&forced(&["x"]), &mut n, Bound::Land(900)).is_ok(), "--force: a time past, sent");
    // The seconds: (d - now) / 10, where the chain makes about 9.95 DAA a second: 100 DAA counted as 10.0 s where they
    // last about 10.05 s; the error leaves the transaction a little more time than counted.
    let e = Estimate::parse(&busy()).unwrap();
    assert_eq!(pick(&e, 10.0).rate, 400);
}

/// T35-1 at the tool (a defect: high). The watch's loop voids a late statement on a position it watches with
/// `send(... Some(Bound::Before(st.last_dispute())))` (bwatch.rs 615), which `sign_bound` pays at the node's estimate
/// of the mass a block counts. On live run 35's busy node, the loop seeing a late statement of the least bond (0.2 KAS)
/// 9 DAA after it landed (t0 + 110, 59 s before the last time to dispute) pays the bucket within 29.5 s, 250 sompi a gram,
/// of 347,038 grams: 0.87 KAS, under `--fee-max` and sent, to end a statement that pays the watched side, if it ends it,
/// both twentieths: 0.02 KAS. After the last time to dispute it pays the fastest, 701: 2.43 KAS, refused by the cap, and
/// the statement holds the position until the user ends it by hand. A stater late on purpose loses 0.02 KAS and its
/// statement's fees (0.029 in all) a round, at most 15 rounds an hour on one side of one position: its counterparty's
/// loop spends about 13 KAS an hour to end them. Right: the void is paid the relay floor of its compute mass, or its
/// outputs are not small (the other side's twentieth into its margin; the ender's a fixed least).
#[test]
fn t35_1_defect_the_loop_pays_more_to_void_than_the_void_pays() {
    let kp = |s: u8| secp256k1::Keypair::from_secret_key(&secp256k1::Secp256k1::new(), &secp256k1::SecretKey::from_slice(&[s; 32]).unwrap());
    let xk = |k: &secp256k1::Keypair| k.x_only_public_key().0.serialize();
    let (a, b, f) = (kp(1), kp(2), kp(9));
    let mut keys = KeySet::new();
    for k in [&a, &b, &f] {
        keys.add_keypair(*k);
    }
    let coin = |key: [u8; 32], n: u8| KeyUtxo { outpoint: TransactionOutpoint { transaction_id: TransactionId::from_bytes([n; 32]), index: 0 }, amount: 1_000 * KAS, daa: 6_000, key };
    let funds = [coin(xk(&f), 1)];
    let (g, lib) = bilateral_lib_genesis(1, 10 * KAS, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).unwrap();
    let gs = g.sign(&keys).unwrap();
    let void = bilateral_lib_scripts(&gs.tx, 6_000).into_iter().find(|s| s.s == "KpfStmtVoid").unwrap();
    // A's late withdrawal of the least bond on a bilateral position (shown in 216 bytes: A's key, then B's).
    let shown = [vec![0x20], vec![7u8; 32], vec![0x20], xk(&a).to_vec(), vec![0x20], xk(&b).to_vec(), vec![7u8; 117]].concat();
    let t0 = 638_989_400i64;
    let st = Statement { position: blake2b(&shown), dispute_period: 600, max_delay: 100, kind: 2, t0, arg: [0x42; 32], outs: Outs::of(&[Out { key: true, to: xk(&a), value: 20 * KAS as i64 }]).unwrap(), bond: NOTE_MIN, stater_key: xk(&a), held: 20 * KAS as i64 };
    let lv = OLive { s: st, value: 20 * KAS + NOTE_MIN as u64, id: Some(Hash::from_bytes([0x52; 32])), op: TransactionOutpoint { transaction_id: TransactionId::from_bytes([3; 32]), index: 0 }, daa: (t0 + 101) as u64 };
    // B's loop (its funder B) ends it: what `sign_bound` does, its four lines.
    let mut built = stated_void_shown(&lib, &lv, &shown, &void, xk(&b), Payer { funds: &[coin(xk(&b), 4)], change_to: xk(&b), rate: MIN_FEE_RATE }).unwrap();
    let mut n = node(json!({"network": "testnet-10", "virtualDaaScore": (t0 + 110) as u64}), Some(busy()));
    let p = priced(&args(&["x"]), &mut n, Bound::Before(st.last_dispute())).unwrap();
    assert_eq!(p.rate, 250, "{}", p.why);
    built.rate = p.rate;
    built.mode = FeeMode::Priority;
    let sg = built.sign(&keys).unwrap();
    assert!(held_to_cap(&args(&["x"]), &p, sg.fee).is_ok(), "under --fee-max: sent");
    let b_gets = sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&xk(&b))).map(|o| o.value as i64).sum::<i64>() - 1_000 * KAS as i64;
    println!("T35-1 at the tool: the loop pays {} sompi of fee ({} grams at {}), B nets {} sompi", sg.fee, sg.mass.priority_mass, p.rate, b_gets);
    assert!(sg.fee > 80_000_000 && b_gets < -80_000_000, "fee {}, B nets {}", sg.fee, b_gets);
    // After the last time to dispute: the fastest bucket, above the cap, refused.
    let mut n = node(json!({"network": "testnet-10", "virtualDaaScore": (t0 + 800) as u64}), Some(busy()));
    let p = priced(&args(&["x"]), &mut n, Bound::Before(st.last_dispute())).unwrap();
    let mut late = built.clone();
    late.rate = p.rate;
    let sg = late.sign(&keys).unwrap();
    assert!(p.rate == 701 && sg.fee > FEE_MAX_DEFAULT && held_to_cap(&args(&["x"]), &p, sg.fee).is_err(), "rate {}, fee {}", p.rate, sg.fee);
}

/// T35-4 (a defect: medium). The loop judges a price by `lines` (bwatch.rs 381-389): the log of the leg's market, else a
/// log given without `MARKET=`, which serves every market. A position of two legs of two markets (merged across
/// markets, as live run 35 did), B's right close of the grid time 31,000 at 10 KAS in the first market and 20 in the
/// second. The loop given one log without `MARKET=` (the first market's readings) judges the second leg's price against
/// the first market's feed, says WRONG and disputes a right statement (a bond lost when the committee answers; then the
/// position is stopped, and every lie on it after goes undisputed). Given each market's log, it disputes nothing. Given
/// the first market's alone, labelled, it cannot judge the second and alarms (a lie there would go undisputed). Right:
/// a log names its market (or is refused for a position of several markets), and a leg of a market with no log alarms
/// before any position of it is taken on.
#[test]
fn t35_4_defect_one_log_judges_every_market() {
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
            let (dd, _) = h.build(who, &["order", "place", "--direction", way, "--market", market, "--units", units, "--price", "10", "--margin", "40", "--anchor", &lib.anchors[anchor % 4], "--registry", &lib.registry, "--script", &place]);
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
    let looped = |h: &H, tag: &str, feeds: &[String]| -> String {
        let w = h.p(tag);
        std::fs::create_dir_all(&w).unwrap();
        std::fs::copy(&close, format!("{w}/close.json")).unwrap();
        let mut args: Vec<String> = ["executor", "run", "--dir", &w, "--watch-for", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", "31020", "--rounds", "1", "--funder", &c, "--funding", &coins, "--out-dir", &w].iter().map(|s| s.to_string()).collect();
        for f in feeds {
            args.extend(["--feed-log".to_string(), f.clone()]);
        }
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let (ok, out, err) = h.run(&refs);
        assert!(ok, "{err}\n{out}");
        out
    };
    // One log without MARKET=: the second leg judged against the first market's feed.
    let out = looped(&h, "w-one", &[f1.clone()]);
    println!("T35-4, one unlabelled log:\n{out}");
    assert!(out.contains("WRONG: a close alone (kind 4) by side B of DAA 31000: its price 20 KAS is beyond the tolerance") && out.contains("== statement dispute"), "a right statement disputed: {out}");
    // Each market's log: nothing disputed.
    let out = looped(&h, "w-two", &[format!("{m1}={f1}"), format!("{m2}={f2}")]);
    assert!(!out.contains("WRONG") && !out.contains("== statement dispute"), "{out}");
    // The first market's alone, labelled: the second leg is not judged, an alarm.
    let out = looped(&h, "w-first", &[format!("{m1}={f1}")]);
    assert!(out.contains("has no reading at the grid time 31000") && !out.contains("== statement dispute"), "{out}");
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
        self.objs(dir, kind, daa).first().unwrap_or_else(|| panic!("no {kind} in {dir}")).clone()
    }
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
const FEED2: &str = "kpf feed definition v1\nquantity: another example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
