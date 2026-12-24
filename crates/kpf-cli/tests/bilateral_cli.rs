//! Bilateral positions, step 1, at the command line (docs/DESIGN-BILATERAL-STEP1.md 7.3 and 11): the
//! paths a node takes, run on files (`--funding FILE` in place of the node, the files' `node daa` set as a node would say
//! it). A library of 89 and a bilateral registry; A places a long with an end, B a short; the match is refused past the long's
//! end without `--past-expiry` (2.3, F7) and made with it; C adds to B's side; A and B close it, all of it to the two
//! (review T28-6). An order ended after its end, one taken off by its owner, two matched from a folder. A node or a
//! submission on any network but testnet-10 is refused, and an end in the past (S9).

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

#[test]
fn a_bilateral_position_at_the_command_line() {
    let mut h = H::new("story");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market();
    let help = h.ok(&["help"]);
    assert!(help.contains("order place") && help.contains("ONLY `order cancel` protects") && help.contains("TESTNET-10 ALONE"), "{help}");
    let lib = h.lib(&funder, 3);
    let script = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let order = |end: &str| -> Vec<String> { ["--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--tip", "0.1", "--daa", "30000", "--expiry", end].iter().map(|s| s.to_string()).collect() };
    // S9: no end in the past.
    let place0 = script(&h, "KpfOrderPlace");
    let mut args = vec!["order", "place", "--lib-unchecked", "--direction", "long", "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &place0];
    let past = order("100");
    args.extend(past.iter().map(|s| s.as_str()));
    let err = h.refused(&a, &args);
    assert!(err.contains("not after the present"), "{err}");
    // An anchor whose registry is not checked is refused (review T1b, F14).
    let unchecked = vec!["order", "place", "--lib-unchecked", "--direction", "long", "--anchor", &lib.anchors[0], "--script", &place0, "--market", &market, "--units", "10", "--price", "10", "--margin", "20"];
    let err = h.refused(&a, &unchecked);
    assert!(err.contains("registry is not checked"), "{err}");
    // A's long, with an end at 40,000; B's short.
    let mut args = vec!["order", "place", "--lib-unchecked", "--direction", "long", "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &place0];
    let long_args = order("40000");
    args.extend(long_args.iter().map(|s| s.as_str()));
    let (d, out) = h.build(&a, &args);
    assert!(out.contains("no cover"), "{out}");
    let long = h.obj(&d, "bilateral-order", 30_100);
    let place = h.obj(&d, "script-KpfOrderPlace", 30_100);
    let mut args = vec!["order", "place", "--lib-unchecked", "--direction", "short", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &place];
    let short_args = order("90000");
    args.extend(short_args.iter().map(|s| s.as_str()));
    let (d, _) = h.build(&b, &args);
    let short = h.obj(&d, "bilateral-order", 30_200);
    // Past the long's end: refused without --past-expiry, made with it, at the limit of the long (it landed first).
    let m = script(&h, "KpfOrderMatch");
    let err = h.refused(&funder, &["order", "match", "--long", &long, "--short", &short, "--script", &m, "--daa", "45000"]);
    assert!(err.contains("REFUSED: the long order ended at DAA 40000"), "{err}");
    let (d, out) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--script", &m, "--past-expiry"]);
    assert!(out.contains("the long order's limit, 10 KAS (the long rests: it landed first, at DAA 30100") && out.contains("its births A ") && out.contains("(each of its side's order"), "{out}");
    let position = h.obj(&d, "bilateral-position", 45_100);
    // C adds 1 KAS to B's side.
    let (d, out) = h.build(&c, &["position", "deposit", "--lib-unchecked", "--registry-unchecked", "--position", &position, "--side", "b", "--amount", "1", "--script", &script(&h, "KpfBiDeposit")]);
    assert!(out.contains("the position cooldown is DAA 45"), "{out}");
    let position = h.obj(&d, "bilateral-position", 45_300);
    // Review T28-6: the two parts are all the position holds (41 KAS); a part left over would be the funder's.
    let both = script(&h, "KpfBiCloseBoth");
    let close = |to_a: &'static str, to_b: &'static str| -> Vec<String> { ["position", "close", "--both", "--position", &position, "--to-a", to_a, "--to-b", to_b, "--key", &a, "--key", &b, "--script", &both].iter().map(|s| s.to_string()).collect() };
    for (to_a, to_b) in [("20", "20"), ("20", "22")] {
        let args = close(to_a, to_b);
        let err = h.refused(&funder, &args.iter().map(|s| s.as_str()).collect::<Vec<_>>());
        assert!(err.contains("are not all the position holds") && err.contains("The position holds 41 KAS"), "{err}");
    }
    let args = close("20", "21");
    let (d, out) = h.build(&funder, &args.iter().map(|s| s.as_str()).collect::<Vec<_>>());
    assert!(out.contains("all the position holds"), "{out}");
    assert_eq!(paid(&d, &a), 20 * 100_000_000);
    assert_eq!(paid(&d, &b), 21 * 100_000_000);
}

/// The other paths: an end, taken off, two orders from a folder, and what is refused before anything is built.
#[test]
fn ends_folders_and_networks() {
    let mut h = H::new("ends");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market();
    let lib = h.lib(&funder, 6);
    let script = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let place = script(&h, "KpfOrderPlace");
    // (An order of the funder's: 10 units at 10 KAS, 20 KAS of margin and a tip of 1 KAS, a min fill of 2.)
    let order = |way: &'static str, anchor: usize, end: &'static str| -> Vec<String> {
        let mut v: Vec<String> = ["order", "place", "--lib-unchecked", "--direction", way, "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--tip", "1", "--min-fill", "2", "--anchor", &lib.anchors[anchor], "--registry", &lib.registry, "--script", &place].iter().map(|s| s.to_string()).collect();
        if !end.is_empty() {
            v.extend(["--daa", "30000", "--expiry", end].map(String::from));
        }
        v
    };
    fn strs(v: &[String]) -> Vec<&str> {
        v.iter().map(|s| s.as_str()).collect()
    }
    // Testnet-10 alone: a submission or a node on any other network is refused before anything is read.
    for net in ["mainnet", "testnet-11"] {
        let mut args = order("long", 0, "");
        args.extend(["--network", net, "--submit"].map(String::from));
        let err = h.refused(&a, &strs(&args));
        assert!(err.contains("REFUSED: bilateral positions are sent to testnet-10 alone") && err.contains(net), "{err}");
        let mut args = order("long", 0, "");
        args.extend(["--network", net, "--node", "ws://127.0.0.1:9"].map(String::from));
        let err = h.refused(&a, &strs(&args));
        assert!(err.contains("REFUSED: bilateral positions are sent to testnet-10 alone"), "{err}");
    }
    // A submission with no node is not sent (and nothing is written of it at the top of the out-dir).
    let mut args = order("long", 0, "");
    args.push("--submit".into());
    let err = h.refused(&a, &strs(&args));
    assert!(err.contains("--submit needs --node"), "{err}");
    // An end with no present: with no node, --daa is asked.
    let mut args = order("long", 0, "");
    args.extend(["--expiry", "40000"].map(String::from));
    let err = h.refused(&a, &strs(&args));
    assert!(err.contains("give --daa NOW, or --node URL"), "{err}");
    // A's long with an end at 40,000, ended by C after it: the owner is paid all but one min fill's share of the
    // tip (2 of 10 units: 0.2 KAS), which C keeps.
    let (d, _) = h.build(&a, &strs(&order("long", 0, "40000")));
    let ended = h.obj(&d, "bilateral-order", 30_100);
    let end = script(&h, "KpfOrderCancel");
    let err = h.refused_at(&c, &["order", "refund", "--order", &ended, "--script", &end], 39_999);
    assert!(err.contains("fund with a coin that landed at or after it"), "{err}");
    let (d, out) = h.build_at(&c, &["order", "refund", "--order", &ended, "--script", &end], 40_000);
    assert!(out.contains("its owner is paid 20.8 KAS; the sender keeps 0.2 KAS of its tip"), "{out}");
    assert_eq!(paid(&d, &a), 2_080_000_000);
    // B's short, taken off by B (C pays the fee): all of it back. Without B's key, nothing is built.
    let (d, _) = h.build(&b, &strs(&order("short", 1, "")));
    let off = h.obj(&d, "bilateral-order", 30_200);
    let err = h.refused(&c, &["order", "cancel", "--order", &off, "--script", &end]);
    assert!(err.contains("no such key was given"), "taken off without its owner's key: {err}");
    let (d, out) = h.build(&c, &["order", "cancel", "--order", &off, "--script", &end, "--key", &b]);
    assert!(out.contains("all it holds, 21 KAS, back to its owner"), "{out}");
    assert_eq!(paid(&d, &b), 21 * 100_000_000);
    // Two orders in one folder: matched with nothing named but the folder (at the limit of the one that landed
    // first); a folder of two longs names no one of them.
    let folder = h.p("orders");
    std::fs::create_dir_all(&folder).unwrap();
    for (who, way, anchor, daa) in [(&a, "long", 2, 30_300), (&b, "short", 3, 30_400)] {
        let (d, _) = h.build(who, &strs(&order(way, anchor, "")));
        let f = h.obj(&d, "bilateral-order", daa);
        std::fs::copy(&f, format!("{folder}/{way}.json")).unwrap();
    }
    let m = script(&h, "KpfOrderMatch");
    let (_, out) = h.build(&funder, &["order", "match", "--dir", &folder, "--script", &m, "--daa", "31000"]);
    assert!(out.contains("the long order's limit, 10 KAS (the long rests: it landed first, at DAA 30300") && out.contains("a bilateral position: A long 10 units at 10 KAS"), "{out}");
    let (d, _) = h.build(&a, &strs(&order("long", 4, "")));
    std::fs::copy(h.obj(&d, "bilateral-order", 30_500), format!("{folder}/long2.json")).unwrap();
    let err = h.refused(&funder, &["order", "match", "--dir", &folder, "--script", &m, "--daa", "31000"]);
    assert!(err.contains("holds 2 long bilateral orders: the tool picks none of them"), "{err}");
    // Two that landed at one DAA: the long rests (one book a market, docs/DESIGN-ONE-BOOK.md, 3), at its limit.
    std::fs::remove_file(format!("{folder}/long2.json")).unwrap();
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(format!("{folder}/short.json")).unwrap()).unwrap();
    v["daa"] = json!(30_300);
    std::fs::write(format!("{folder}/short.json"), serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let (_, out) = h.build(&funder, &["order", "match", "--dir", &folder, "--script", &m, "--daa", "31000"]);
    assert!(out.contains("the price: the long order's limit, 10 KAS (the long rests: it landed first, at DAA 30300, the short at the same DAA: a tie goes to the long") && out.contains("THE FEE: none: the long rests"), "{out}");
    let (_, out) = h.build(&funder, &["order", "match", "--dir", &folder, "--script", &m, "--daa", "31000", "--price", "10"]);
    assert!(out.contains("a bilateral position"), "{out}");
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
/// A library and its registry as `library create --form bilateral` writes them: the folder of its files, the registry's genesis, the anchors.
struct Lib {
    dir: String,
    registry: String,
    anchors: Vec<String>,
}
impl H {
    fn new(tag: &str) -> H {
        let dir = std::env::temp_dir().join(format!("kpf-two-cli-{tag}-{}", std::process::id()));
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
    /// A market of a committee, as `market create` writes it.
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
    /// `library create --form bilateral` with `anchors` anchors: the library's genesis and the registry's, each a transaction of its own.
    fn lib(&mut self, funder: &str, anchors: usize) -> Lib {
        let n = anchors.to_string();
        let (dir, out) = self.build(funder, &["library", "create", "--form", "bilateral", "--anchors", &n]);
        assert!(out.contains("132 scripts"), "{out}");
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        // (Then the three `library copy` transactions of the exit's scripts, which `library create` runs itself:
        // docs/DESIGN-EXIT-ONE.md, "As built, the exit's leftovers"; and the fourth, of the sort's out:
        // docs/DESIGN-SORT-LIVE.md, "As built, S1"; and three more, of the 183 form's apply and the two applies of a
        // mark: review IR22-6.)
        assert_eq!(txs.len(), 27, "the genesis, the registry and the twenty-five copies: {out}");
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        assert_eq!(anchors_files.len(), anchors);
        Lib { dir, registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0x7e0_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        path
    }
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        self.build_at(funder, args, 0)
    }
    /// A dry run, funded by a coin that landed at `node daa`.
    fn build_at(&mut self, funder: &str, args: &[&str], daa: u64) -> (String, String) {
        let fund = self.funding_at(100_000, daa);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        let stdout = self.ok(&a);
        assert!(stdout.contains("not submitted"), "{stdout}");
        (format!("{out}/dry-run"), stdout)
    }
    fn refused(&mut self, funder: &str, args: &[&str]) -> String {
        self.refused_at(funder, args, 0)
    }
    fn refused_at(&mut self, funder: &str, args: &[&str], daa: u64) -> String {
        let fund = self.funding_at(100_000, daa);
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund]);
        self.fail(&a)
    }
    fn objs(&self, dir: &str, kind: &str, daa: u64) -> Vec<String> {
        let want = format!("-{}.json", kind.replace(' ', "-"));
        let mut all: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.to_string_lossy().ends_with(&want)).collect();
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
/// What the transaction of a dry run pays to a key (sompi).
fn paid(dir: &str, key_file: &str) -> u64 {
    let tx = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("a transaction").display().to_string();
    let v = read(&tx);
    let k = read(key_file)["publicKey"].as_str().expect("a key file's publicKey").to_string();
    v["transaction"]["outputs"].as_array().expect("outputs").iter().filter(|o| o["scriptPublicKey"].as_str().is_some_and(|s| s.contains(&k))).map(|o| o["value"].as_u64().unwrap()).sum()
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
