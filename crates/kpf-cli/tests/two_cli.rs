//! Accounts of two, step 1, at the command line (docs/DESIGN-BILATERAL-STEP1.md 7.3; the feature `two`): offline
//! dry runs on files. A library of 80 and a registry; A places a long with an end, B a short; the match is refused
//! past the long's end without `--past-end` (2.3, F7) and made with it; C adds to B's side; A and B close it. The
//! commands take no `--node` and no `--submit` (review S1), and refuse an end in the past (S9).

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

#[test]
fn an_account_of_two_at_the_command_line() {
    let mut h = H::new("story");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let committee = h.p("committee.json");
    h.build(&funder, &["committee-create", "--daa", "30000", "--out", &committee]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["c-market", "--committee", &committee, "--feed", &feed, "--out", &market]);
    let help = h.ok(&["help"]);
    assert!(help.contains("two-order") && help.contains("ONLY two-off protects"), "{help}");
    let (lib, out) = h.build(&funder, &["two-lib", "--anchors", "3"]);
    assert!(out.contains("80 scripts"), "{out}");
    let anchors = h.objs(&lib, "anchor", 30_050);
    assert_eq!(anchors.len(), 3);
    let script = |h: &H, dir: &str, name: &str| h.obj(dir, &format!("script-{name}"), 30_050);
    let order = |end: &str| -> Vec<String> { ["--market", &market, "--units", "10", "--limit", "10", "--margin", "20", "--tip", "0.1", "--daa", "30000", "--end", end].iter().map(|s| s.to_string()).collect() };
    // S9: no end in the past; S1: no node, no submission.
    let place0 = script(&h, &lib, "KpfTPlace2");
    let mut args = vec!["two-order", "--way", "long", "--anchor", &anchors[0], "--script", &place0];
    let past = order("100");
    args.extend(past.iter().map(|s| s.as_str()));
    let err = h.refused(&a, &args);
    assert!(err.contains("not after the present"), "{err}");
    let mut sub = args.clone();
    sub.retain(|x| *x != "100");
    sub.extend(["40000", "--submit"]);
    let err = h.refused(&a, &sub);
    assert!(err.contains("no --node, no --submit"), "{err}");
    // A's long, with an end at 40,000; B's short.
    let mut args = vec!["two-order", "--way", "long", "--anchor", &anchors[0]];
    let place = script(&h, &lib, "KpfTPlace2");
    args.extend(["--script", &place]);
    let long_args = order("40000");
    args.extend(long_args.iter().map(|s| s.as_str()));
    let (d, out) = h.build(&a, &args);
    assert!(out.contains("no cover"), "{out}");
    let long = h.obj(&d, "order-of-two", 30_100);
    let place = h.obj(&d, "script-KpfTPlace2", 30_100);
    let mut args = vec!["two-order", "--way", "short", "--anchor", &anchors[1], "--script", &place];
    let short_args = order("90000");
    args.extend(short_args.iter().map(|s| s.as_str()));
    let (d, _) = h.build(&b, &args);
    let short = h.obj(&d, "order-of-two", 30_200);
    // Past the long's end: refused without --past-end, made with it.
    let m = script(&h, &lib, "KpfTMatch2");
    let err = h.refused(&funder, &["two-match", "--long", &long, "--short", &short, "--script", &m, "--daa", "45000"]);
    assert!(err.contains("REFUSED: the long order ended at DAA 40000"), "{err}");
    let (d, out) = h.build(&funder, &["two-match", "--long", &long, "--short", &short, "--script", &m, "--past-end"]);
    assert!(out.contains("the prices promised 10.5 and 9.5"), "{out}");
    let account = h.obj(&d, "account-of-two", 45_100);
    // C adds 1 KAS to B's side; A and B close it.
    let (d, out) = h.build(&c, &["two-add", "--account", &account, "--side", "b", "--amount", "1", "--script", &script(&h, &lib, "KpfTAdd2")]);
    assert!(out.contains("nothing is done on the account at will before DAA 45"), "{out}");
    let account = h.obj(&d, "account-of-two", 45_300);
    let (d, _) = h.build(&funder, &["two-close", "--account", &account, "--to-a", "20", "--to-b", "21", "--key", &a, "--key", &b, "--script", &script(&h, &lib, "KpfTBoth2")]);
    assert_eq!(paid(&d, &a), 20 * 100_000_000);
    assert_eq!(paid(&d, &b), 21 * 100_000_000);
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
        self.ok(&["keygen", "--out", &path]);
        path
    }
    fn funding(&mut self, kas: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0x7e0_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * 100_000_000, "daa": 0 }])).unwrap()).unwrap();
        path
    }
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        let fund = self.funding(100_000);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        let stdout = self.ok(&a);
        assert!(stdout.contains("not submitted"), "{stdout}");
        (format!("{out}/dry-run"), stdout)
    }
    fn refused(&mut self, funder: &str, args: &[&str]) -> String {
        let fund = self.funding(100_000);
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
