//! Review T34, the tool (docs/DESIGN-STEP3-OFFERED.md 4.1 and "As built, part A", 4): `offer take`'s committee line,
//! offline on files as `bilateral4_cli.rs` runs it (its harness, copied). A committee with one member of 5,000 KAS.
//!
//! T34-4 (low), a defect: the line is drawn on the position's pot before the taking, so `--delta` takes a side past it.
//! A side of a position whose pot is 40 KAS is taken with `--delta 3000` (the pot after the taking 3,040 KAS), where a
//! position whose pot is already 3,040 KAS is refused with no way to force it. The right behaviour: the line counts the
//! pot with `--delta` (what stands under the committee once the taking lands). Closed in part B (docs/DESIGN-STEP3-
//! OFFERED.md, "As built, part B"): the test is turned round, the taking with `--delta 3000` refused as the pot of 3,040.

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

#[test]
fn t34_4_closed_the_committee_line_counts_delta() {
    let mut h = H::new("t34");
    let (funder, a, b, c, m0) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"), h.key("member0"));
    let genesis = h.p("committee.json");
    let (cd, _) = h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let empty = h.obj(&cd, "committee", 30_000);
    let (cd, _) = h.build(&funder, &["member", "join", "--committee", &empty, "--genesis", &genesis, "--member", "0", "--amount", "5000", "--owner", &m0]);
    let staked = h.obj(&cd, "committee", 30_010);
    let m1 = h.market("1", FEED, &genesis, &[]);
    let lib = h.lib(&funder, 4);
    let script = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (place, mat, offer_place, offer_take) = (script(&h, "KpfOrderPlace"), script(&h, "KpfOrderMatch"), script(&h, "KpfOfferPlaceBilateral"), script(&h, "KpfOfferTakeBilateral"));
    let mut anchor = 0usize;
    // A long 10 at 10 against B, `margin` KAS a side.
    let mut position = |h: &mut H, margin: &str| -> String {
        let mut order = |h: &mut H, who: &str, way: &str| -> String {
            let (dd, _) = h.build(who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", &m1, "--units", "10", "--price", "10", "--margin", margin, "--anchor", &lib.anchors[anchor % 4], "--registry", &lib.registry, "--script", &place]);
            anchor += 1;
            h.obj(&dd, "bilateral-order", 30_100 + 10 * anchor as u64)
        };
        let lo = order(h, &a, "long");
        let so = order(h, &b, "short");
        let (dd, _) = h.build(&funder, &["order", "match", "--long", &lo, "--short", &so, "--script", &mat, "--daa", "30500"]);
        h.obj(&dd, "bilateral-position", 30_600)
    };
    let offer = |h: &mut H, pos: &str| -> String {
        let (dd, _) = h.build(&a, &["offer", "place", "--position", pos, "--price", "3", "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &offer_place, "--daa", "30700"]);
        h.obj(&dd, "offered-side", 30_710)
    };
    let take = |h: &mut H, pos: &str, note: &str, more: &[&str]| -> Result<(String, String), String> {
        let mut args = vec!["offer", "take", "--lib-unchecked", "--registry-unchecked", "--offer", note, "--position", pos, "--committee", &staked, "--script", &offer_take, "--price", "10"];
        args.extend_from_slice(more);
        h.try_build(&c, &args)
    };
    // A pot of 3,040 KAS under the committee: refused, with no way to force it.
    let big = position(&mut h, "1520");
    let note = offer(&mut h, &big);
    let err = take(&mut h, &big, &note, &["--force"]).expect_err("a pot of 3,040 KAS");
    assert!(err.contains("passes half the least stake of a quorum") && err.contains("--force does not take it"), "{err}");
    // T34-4, closed: a pot of 40 KAS taken with 3,000 KAS more is the same 3,040 under the committee once it lands:
    // refused as it is, with no way to force it; with 20 KAS more it is taken.
    let small = position(&mut h, "20");
    let note = offer(&mut h, &small);
    let err = take(&mut h, &small, &note, &["--delta", "3000", "--force"]).expect_err("T34-4 closed: --delta counts");
    assert!(err.contains("passes half the least stake of a quorum") && err.contains("--force does not take it"), "{err}");
    let (dd, out) = take(&mut h, &small, &note, &["--delta", "20"]).expect("a delta within the line");
    assert!(out.contains("you add 20 KAS"), "{out}");
    let taken = h.obj(&dd, "bilateral-position", 31_000);
    let v = read(&taken);
    assert!(v["amount"].as_u64().unwrap_or(0) >= 60 * KAS, "the position holds 60 KAS after the taking");
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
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
struct Lib {
    dir: String,
    registry: String,
    anchors: Vec<String>,
}
impl H {
    fn new(tag: &str) -> H {
        let dir = std::env::temp_dir().join(format!("kpf-t34-cli-{tag}-{}", std::process::id()));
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
        let txid = format!("{:064x}", 0x9f3_4000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS, "daa": daa }])).unwrap()).unwrap();
        path
    }
    fn try_build(&mut self, funder: &str, args: &[&str]) -> Result<(String, String), String> {
        let fund = self.funding_at(100_000, 0);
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
        self.try_build(funder, args).unwrap_or_else(|e| panic!("kpf {args:?} failed:\n{e}"))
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
