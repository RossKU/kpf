//! Bilateral positions, step 2, at the command line (docs/DESIGN-BILATERAL-STEP2.md 6.3; its section 10 holds): the
//! whole story offline, on files (`--funding FILE` in place of the node, the files' `node daa` set as a node would
//! say it). A library of 89 and a bilateral registry; two pairs of orders, each matched into a position. On
//! the first: A takes a gain by a statement, applied by `executor run --jobs apply`; A states nothing again before its
//! time; B's side is handed to N, partly signed by N and landed by B (`key sign`); N closes alone, applied. On the
//! second: A cannot step itself; B steps A (a step since build STEP, docs/DESIGN-LAYOUT-W3.md 2: the least cut of the
//! leg that restores A), A disputes the end, it is answered right, and it is applied, the position going on. Every
//! command refuses a network but testnet-10. Review T29-4 and T29-5 (docs/DESIGN-BILATERAL-STEP2.md 13): a typed
//! `--price` is held to the feed's last tick (`--feed-log`) or, for a watch and a dispute, to the statement's own,
//! unless `--force`; `executor run --do dispute` disputes at the tick alone; the leaver's `key sign` says the price
//! agreed and signs nothing that pays it less.

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

#[test]
fn the_story_of_two_bilateral_positions() {
    let mut h = H::new("story2");
    let (funder, a, b, c, n) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"), h.key("n"));
    let market = h.market();
    let help = h.ok(&["help"]);
    for cmd in ["position withdraw", "position close", "position liquidate", "statement dispute", "statement answer", "statement apply", "position hand-over", "executor run"] {
        assert!(help.contains(cmd), "the help has no {cmd}");
    }
    let lib = h.lib(&funder, 4);
    let script = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    // Two pairs of orders: A long 10 units at 10 KAS and B short, 20 KAS of margin each, a dispute period of 600 DAA
    // (50 before several legs: a match asks 600 at the least now, docs/DESIGN-STEP2-LEGS.md 3.1).
    let mut place = script(&h, "KpfOrderPlace");
    let mut orders = vec![];
    for (i, (who, way)) in [(&a, "long"), (&b, "short"), (&a, "long"), (&b, "short")].into_iter().enumerate() {
        let args = ["order", "place", "--lib-unchecked", "--direction", way, "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[i], "--registry", &lib.registry, "--script", &place];
        let (d, _) = h.build(who, &args);
        orders.push(h.obj(&d, "bilateral-order", 30_100 + 100 * i as u64));
        place = h.obj(&d, "script-KpfOrderPlace", 30_100 + 100 * i as u64);
    }
    let mut m = script(&h, "KpfOrderMatch");
    let mut positions = vec![];
    for k in 0..2 {
        let (d, out) = h.build(&funder, &["order", "match", "--long", &orders[2 * k], "--short", &orders[2 * k + 1], "--script", &m, "--daa", "30500"]);
        assert!(out.contains("a bilateral position"), "{out}");
        positions.push(h.obj(&d, "bilateral-position", 30_600));
        m = h.obj(&d, "script-KpfOrderMatch", 30_600);
    }
    let change2 = script(&h, "KpfBiState");
    let settle = script(&h, "KpfStmtApply");

    // Testnet-10 alone.
    for net in ["mainnet", "testnet-11"] {
        let err = h.refused(&a, &["position", "withdraw", "--position", &positions[0], "--side", "a", "--t0", "31000", "--price", "11", "--script", &change2, "--network", net, "--submit"]);
        assert!(err.contains("REFUSED: bilateral positions are sent to testnet-10 alone"), "{err}");
    }

    // Review T29-4: a price typed by hand is held to the feed's last tick, within the position's tolerance (50 basis
    // points), unless --force; with no tick to hold it to, it is refused unless --force.
    let t11 = h.tick(31_000, "11");
    let err = h.refused(&a, &["position", "withdraw", "--position", &positions[0], "--side", "a", "--amount", "10", "--t0", "31000", "--price", "11.5", "--feed-log", &t11, "--script", &change2]);
    assert!(err.contains("REFUSED: --price 11.5 KAS is 454 basis points from the feed's last reading (11 KAS)"), "{err}");
    // (11.4 where it was 11.5: at 11.5 B would be left below its maintenance less the tolerance, and since several legs
    // such a withdrawal is answered wrong and refused by the tool: docs/DESIGN-STEP2-LEGS.md 3.4.)
    let t11 = h.tick(31_000, "11");
    let (_, out) = h.build(&a, &["position", "withdraw", "--position", &positions[0], "--side", "a", "--amount", "10", "--t0", "31000", "--price", "11.4", "--feed-log", &t11, "--script", &change2, "--force"]);
    assert!(out.contains("WARNING: --price 11.4 KAS is 363 basis points from the feed's last reading"), "{out}");
    let err = h.refused(&a, &["position", "withdraw", "--position", &positions[0], "--side", "a", "--amount", "10", "--t0", "31000", "--price", "11", "--script", &change2]);
    assert!(err.contains("REFUSED: --price 11 KAS is held to nothing"), "{err}");
    let (_, out) = h.build(&a, &["position", "withdraw", "--position", &positions[0], "--side", "a", "--amount", "10", "--t0", "31000", "--price", "11", "--script", &change2, "--force"]);
    assert!(out.contains("WARNING: --price 11 KAS is held to nothing"), "{out}");
    // (Review T31-9: a bilateral statement is of a time of the members' grid, as the covered family's: a --t0 off it is
    // refused (`KpfBiState` refuses it too); and of the feed's log the last tick of the grid is taken, not a later
    // tick off it.)
    let t11 = h.tick(31_000, "11");
    let err = h.refused(&a, &["position", "withdraw", "--position", &positions[0], "--side", "a", "--amount", "10", "--t0", "31050", "--price", "11", "--feed-log", &t11, "--script", &change2]);
    assert!(err.contains("REFUSED: the time 31050 is off the members' grid of 100 DAA") && err.contains("State at 31000 or 31100"), "{err}");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    let mixed = h.p("ticks-mixed.jsonl");
    std::fs::write(&mixed, format!("{{\"tick\": 31000, \"t\": {}, \"p\": 11}}\n{{\"tick\": 31020, \"t\": {}, \"p\": 11.5}}\n", now - 1_000, now - 100)).unwrap();
    let (_, out) = h.build(&a, &["position", "withdraw", "--position", &positions[0], "--side", "a", "--amount", "10", "--feed-log", &mixed, "--script", &change2]);
    assert!(out.contains("the feed's reading at 31000: the statement is of that time, at 11 KAS") && out.contains("at the price 11 KAS of DAA 31000"), "{out}");

    // A takes 10 KAS at 11 KAS (t0 31,000), the feed's tick saying 11: A's time is written into the position the
    // statement binds: 31,000 and twice 100 and two periods of 600, and one DAA more (odd since several legs).
    let t11 = h.tick(31_000, "11");
    let (d, out) = h.build(&a, &["position", "withdraw", "--position", &positions[0], "--side", "a", "--amount", "10", "--t0", "31000", "--price", "11", "--feed-log", &t11, "--script", &change2]);
    assert!(out.contains("side A withdraws 10 KAS (the most it withdraws at 11 KAS: 23.95 KAS)") && out.contains("it states nothing of a time before DAA 33601"), "{out}");
    let stated = h.obj(&d, "bilateral-statement", 31_010);
    // B steps nothing, and nobody disputes: applied by a watch once it stood its dispute period.
    let (_, out) = h.run_ok(&a, &["executor", "run", "--statement", &stated, "--price", "11", "--daa", "31030"]);
    assert!(out.contains("the rule's at this price; applied by anyone from DAA 31610"), "{out}");
    // A watch's typed price is held to the statement's own (T29-4): 13 KAS is refused unless --force.
    let err = h.refused(&c, &["executor", "run", "--statement", &stated, "--price", "13", "--daa", "31030"]);
    assert!(err.contains("REFUSED: --price 13 KAS is 1818 basis points from the statement's own price (11 KAS)"), "{err}");
    let (_, out) = h.run_ok(&c, &["executor", "run", "--statement", &stated, "--price", "13", "--daa", "31030", "--force"]);
    assert!(out.contains("WRONG at 13 KAS: its point 2") && out.contains("dispute it: kpf statement dispute"), "{out}");
    // A dispute is sent by a watch at the feed's tick alone; a typed price to statement dispute is held as a watch's.
    let point = script(&h, "KpfStmtDisputePoint");
    let err = h.refused(&c, &["executor", "run", "--statement", &stated, "--price", "11", "--daa", "31030", "--lib-unchecked", "--registry-unchecked", "--jobs", "dispute", "--script", &point]);
    assert!(err.contains("REFUSED: --jobs dispute disputes at the feed's last reading alone"), "{err}");
    let t13 = h.tick(31_000, "13");
    let (_, out) = h.build(&c, &["executor", "run", "--statement", &stated, "--feed-log", &t13, "--daa", "31030", "--lib-unchecked", "--registry-unchecked", "--jobs", "dispute", "--script", &point]);
    assert!(out.contains("WRONG at 13 KAS: its point 2") && out.contains("the point 2 is disputed"), "a watch disputes at the tick: {out}");
    let err = h.refused(&c, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stated, "--price", "13", "--script", &point]);
    assert!(err.contains("REFUSED: --price 13 KAS is 1818 basis points from the statement's own price"), "{err}");
    let (_, out) = h.build(&c, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stated, "--price", "13", "--script", &point, "--force"]);
    assert!(out.contains("the point 2 is disputed"), "{out}");
    let (d, out) = h.build(&c, &["executor", "run", "--statement", &stated, "--price", "11", "--daa", "31700", "--jobs", "apply", "--script", &settle]);
    assert!(out.contains("applied as stated: the position goes on (A 20 KAS, B 10 KAS), 10 KAS to the stater; its bond of 4 KAS back"), "{out}");
    assert_eq!(paid(&d, &a), 14 * KAS, "the amount and the bond");
    let after = h.obj(&d, "bilateral-position", 31_200);
    // A again, before its time: refused when stated. (Review T31-9: of 31,300, the last time of the members' grid
    // before A's time, where it was of 31,399, a DAA before it.)
    let t11 = h.tick(31_300, "11");
    let err = h.refused(&a, &["position", "withdraw", "--position", &after, "--side", "a", "--amount", "1", "--t0", "31300", "--price", "11", "--feed-log", &t11, "--script", &change2]);
    assert!(err.contains("REFUSED: side A states nothing of a time before DAA 33601"), "{err}");

    // B's side to N for 2 KAS: N signs first (partly), B last and lands it; A is not asked.
    let pass = script(&h, "KpfBiHandOver");
    let partial = h.p("pass.json");
    // (Decision 434: N, who has not the leaver's key, reads the committee and says the market's price.)
    let made = std::fs::read_dir(&h.dir).unwrap().flatten().filter_map(|d| std::fs::read_dir(d.path().join("dry-run")).ok()).flat_map(|r| r.flatten()).map(|f| f.path()).find(|p| p.display().to_string().ends_with("-committee.json")).expect("the committee's object");
    let made = h.obj(&made.parent().unwrap().display().to_string(), "committee", 30_000);
    let member = h.key("member0");
    let (dm, _) = h.build(&funder, &["member", "join", "--committee", &made, "--genesis", &h.p("committee.json"), "--member", "0", "--amount", "5000", "--owner", &member]);
    let staked = h.obj(&dm, "committee", 30_010);
    let fund = h.funding_at(1_000, 31_200);
    let out_dir = h.p("pass-out");
    let out = h.ok(&["position", "hand-over", "--lib", &lib.genesis, "--registry", &lib.registry, "--position", &after, "--side", "b", "--to", &n, "--price", "2", "--script", &pass, "--funder", &n, "--key", &n, "--funding", &fund, "--partial", &partial, "--out-dir", &out_dir, "--committee", &staked, "--mark", "11"]);
    assert!(out.contains("waits for the signature of") && out.contains("key sign"), "{out}");
    let err = h.fail(&["key", "sign", "--tx", &partial, "--lib", &lib.genesis, "--key", &a, "--inputs-unchecked", "--out-dir", &out_dir]);
    assert!(err.contains("nothing in this transaction waits for a key given"), "A is not asked: {err}");
    // Review T29-5: the leaver says the price agreed, and signs nothing that pays it less.
    let err = h.fail(&["key", "sign", "--tx", &partial, "--lib", &lib.genesis, "--key", &b, "--inputs-unchecked", "--out-dir", &out_dir]);
    assert!(err.contains("REFUSED: you leave a side here") && err.contains("say the price agreed"), "{err}");
    let err = h.fail(&["key", "sign", "--tx", &partial, "--lib", &lib.genesis, "--key", &b, "--price", "2.5", "--inputs-unchecked", "--out-dir", &out_dir]);
    assert!(err.contains("and are paid 2 KAS net, less than the price agreed (--price 2.5 KAS)"), "{err}");
    let err = h.fail(&["key", "sign", "--tx", &partial, "--lib", &lib.genesis, "--key", &a, "--price", "2", "--inputs-unchecked", "--out-dir", &out_dir]);
    assert!(err.contains("nothing in this transaction waits for a key given"), "{err}");
    let out = h.ok(&["key", "sign", "--tx", &partial, "--lib", &lib.genesis, "--key", &b, "--price", "2", "--inputs-unchecked", "--out-dir", &out_dir]);
    assert!(out.contains("YOU SIGN THIS") && out.contains("not submitted") && out.contains("are paid 2 KAS net: the price agreed is 2 KAS"), "{out}");
    let landed = format!("{out_dir}/dry-run");
    assert_eq!(paid(&landed, &b), 2 * KAS, "the leaver paid in the same transaction");
    let handed = h.obj(&landed, "bilateral-position", 31_300);
    // N closes alone at 11: A is paid its 20 KAS, N its 10 KAS and its bond, 2 KAS (twice the lesser margin, N's 10
    // KAS, at 1,000 basis points: review T29-1; the pot's rule asked 3).
    let t11 = h.tick(31_500, "11");
    let (d, out) = h.build(&n, &["position", "close", "--position", &handed, "--side", "b", "--t0", "31500", "--price", "11", "--feed-log", &t11, "--script", &change2]);
    assert!(out.contains("the position ends: A is paid 20 KAS, B 10 KAS, the fee 0 KAS"), "{out}");
    let closed = h.obj(&d, "bilateral-statement", 31_510);
    let (d, out) = h.build(&c, &["statement", "apply", "--statement", &closed, "--script", &settle]);
    assert!(out.contains("applied as stated: the position ends"), "{out}");
    assert_eq!((paid(&d, &a), paid(&d, &n)), (20 * KAS, 12 * KAS));

    // The second position: A cannot step itself; B steps A at 8.2, A disputes the end, it is answered right; applied.
    let t82 = h.tick(31_000, "8.2");
    let err = h.refused(&a, &["position", "liquidate", "--position", &positions[1], "--side", "a", "--t0", "31000", "--price", "8.2", "--feed-log", &t82, "--script", &change2]);
    assert!(err.contains("is stated by side B's key"), "{err}");
    let t82 = h.tick(31_000, "8.2");
    let (d, out) = h.build(&b, &["position", "liquidate", "--position", &positions[1], "--side", "a", "--t0", "31000", "--feed-log", &t82, "--script", &change2]);
    assert!(out.contains("a step (docs/DESIGN-LAYOUT-W3.md, 2): leg 1 cut by") && out.contains("steps again from DAA 31701 (t0 + 701)"), "{out}");
    let step = h.obj(&d, "bilateral-statement", 31_010);
    let to_b = {
        let o = kpf_protocol::bilateral::BilateralObj::decode(&kpf_protocol::error::from_hex(read(&step)["bilateral"].as_str().unwrap()).unwrap()).unwrap();
        let kpf_protocol::bilateral::BilateralObj::Statement { st, .. } = o else { panic!("a statement") };
        st.outs.list()[1].value as u64
    };
    let (d, _) = h.build(&a, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &step, "--point", "0", "--script", &script(&h, "KpfStmtDisputePoint")]);
    let disputed = h.obj(&d, "disputed-bilateral-statement", 31_020);
    let (_, out) = h.run_ok(&c, &["executor", "run", "--statement", &disputed, "--price", "8.2", "--daa", "31030"]);
    assert!(out.contains("its point 0 is answered RIGHT"), "{out}");
    let (d, out) = h.build(&c, &["statement", "answer", "--statement", &disputed, "--script", &script(&h, "KpfBiAnswerWithdraw")]);
    assert!(out.contains("the point 0 is RIGHT"), "{out}");
    // (Decision 206 of docs/DESIGN-STAKE-CAP.md: 0.1 KAS to who answered, here the funder's change; the rest of the
    // disputer's bond kept in the statement until its apply.)
    assert!(!outs_to(&d, &c).contains(&KAS), "no quarter of A's bond to who answered");
    let again = h.obj(&d, "bilateral-statement", 31_030);
    let (d, _) = h.build(&c, &["statement", "apply", "--statement", &again, "--script", &settle]);
    assert_eq!((paid(&d, &a), paid(&d, &b)), (0, to_b + 4 * KAS + KAS), "the position goes on; B is paid the fee and its margin on the cut, its bond, and a quarter of A's kept bond (decision 206 of docs/DESIGN-STAKE-CAP.md)");
}

struct H {
    dir: PathBuf,
    n: usize,
}
impl Drop for H {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
/// A library and its registry as `library create --form bilateral` writes them: the folder of its files, the two genesis transactions, the
/// anchors.
struct Lib {
    dir: String,
    genesis: String,
    registry: String,
    anchors: Vec<String>,
}
impl H {
    fn new(tag: &str) -> H {
        let dir = std::env::temp_dir().join(format!("kpf-two2-cli-{tag}-{}", std::process::id()));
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
    fn fail(&self, args: &[&str]) -> String {
        let (ok, out, err) = self.run(args);
        assert!(!ok, "kpf {args:?} should have failed:\n{out}");
        err
    }
    fn key(&self, name: &str) -> String {
        let path = self.p(&format!("{name}.key.json"));
        self.ok(&["key", "create", "--out", &path]);
        path
    }
    fn market(&mut self) -> String {
        let funder = self.p("funder.key.json");
        let committee = self.p("committee.json");
        self.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee]);
        let feed = self.p("feed.txt");
        std::fs::write(&feed, FEED).unwrap();
        let market = self.p("market.json");
        self.ok(&["market", "create", "--committee", &committee, "--feed", &feed, "--out", &market]);
        market
    }
    fn lib(&mut self, funder: &str, anchors: usize) -> Lib {
        let n = anchors.to_string();
        let (dir, out) = self.build(funder, &["library", "create", "--form", "bilateral", "--anchors", &n]);
        assert!(out.contains("132 scripts") && out.contains("bilateral anchors (tag 28)"), "{out}");
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        // (Then the three `library copy` transactions of the exit's scripts, which `library create` runs itself:
        // docs/DESIGN-EXIT-ONE.md, "As built, the exit's leftovers"; and the fourth, of the sort's out:
        // docs/DESIGN-SORT-LIVE.md, "As built, S1"; and three more, of the 183 form's apply and the two applies of a
        // mark: review IR22-6.)
        assert_eq!(txs.len(), 27, "the genesis, the registry and the twenty-five copies: {out}");
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        assert_eq!(anchors_files.len(), anchors);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    /// A feed's log as `tools/feed --tick` writes it: its last tick `tick` at `price` KAS, read now.
    fn tick(&mut self, tick: u64, price: &str) -> String {
        self.n += 1;
        let path = self.p(&format!("ticks-{}.log", self.n));
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("a clock").as_millis();
        std::fs::write(&path, format!("{{\"tick\": {tick}, \"t\": {now}, \"p\": {price}}}\n")).unwrap();
        path
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0x8e0_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS, "daa": daa }])).unwrap()).unwrap();
        path
    }
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        let fund = self.funding_at(100_000, 0);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        let stdout = self.ok(&a);
        assert!(stdout.contains("not submitted"), "{stdout}");
        (format!("{out}/dry-run"), stdout)
    }
    /// A command that may send nothing (`executor run`): run with a funder and its coins.
    fn run_ok(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        let fund = self.funding_at(100_000, 0);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        (format!("{out}/dry-run"), self.ok(&a))
    }
    fn refused(&mut self, funder: &str, args: &[&str]) -> String {
        let fund = self.funding_at(100_000, 0);
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund]);
        self.fail(&a)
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

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}
/// The values of the plain outputs of a dry run's transaction to a key.
fn outs_to(dir: &str, key_file: &str) -> Vec<u64> {
    let tx = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("a transaction").display().to_string();
    let v = read(&tx);
    let k = read(key_file)["publicKey"].as_str().expect("a key file's publicKey").to_string();
    v["transaction"]["outputs"].as_array().expect("outputs").iter().filter(|o| o["scriptPublicKey"].as_str().is_some_and(|s| s.contains(&k))).map(|o| o["value"].as_u64().unwrap()).collect()
}
/// What the transaction of a dry run pays to a key (sompi), in plain outputs.
fn paid(dir: &str, key_file: &str) -> u64 {
    let tx = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("a transaction").display().to_string();
    let v = read(&tx);
    let k = read(key_file)["publicKey"].as_str().expect("a key file's publicKey").to_string();
    v["transaction"]["outputs"].as_array().expect("outputs").iter().filter(|o| o["scriptPublicKey"].as_str().is_some_and(|s| s.contains(&k))).map(|o| o["value"].as_u64().unwrap()).sum()
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
