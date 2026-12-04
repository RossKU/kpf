//! A reserve on either side, the first piece, at the command line (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9): the
//! three cells (A behind, B behind, both behind) entered and ended from files (`--funding FILE` in place of the node):
//! the reserves opened in a bilateral registry, the orders placed, matched with a take a side behind, the end stated
//! by a side and applied, its note applied to its reserve (and the payee's note to the winner's), the reserves' rows
//! empty. What each side is told before it signs; the book's lines; the refusals of what is not built.

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// One cell from files: `ba` A behind its reserve, `bb` B behind its; closed by `closer` ("a" or "b") at `price`.
fn cell(h: &mut H, lib: &Lib, market: &str, ba: bool, bb: bool, closer: &str, price: &str, k: usize) {
    let (a, b, funder) = (h.p("a.key.json"), h.p("b.key.json"), h.p("funder.key.json"));
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let open = |h: &mut H, who: &str, anchor: &str| -> String {
        let (d, out) = h.build(who, &["reserve", "open", "--form", "bilateral", "--market", market, "--held", "300", "--lib", &lib.genesis, "--anchor", anchor, "--registry", &lib.registry, "--script", &s(h, "KpfResOpenBilateral")]);
        assert!(out.contains("a reserve of a bilateral registry: it backs a side of positions of 249 bytes"), "{out}");
        h.obj(&d, "either-reserve", 30_100)
    };
    let ra = ba.then(|| open(h, &a, &lib.anchors[k]));
    let rb = bb.then(|| open(h, &b, &lib.anchors[k + 1]));
    let place = |h: &mut H, who: &str, way: &str, r: &Option<String>, anchor: &str| -> String {
        let mut v = vec!["order", "place", "--direction", way, "--market", market, "--units", "10", "--price", "10", "--anchor", anchor, "--registry", &lib.registry, "--lib", &lib.genesis];
        let sc = s(h, "KpfOrderPlaceBehind");
        v.extend(["--script", &sc]);
        match r {
            Some(r) => v.extend(["--reserve", r.as_str()]),
            None => v.extend(["--takes-behind", "--margin", "20"]),
        }
        let (d, out) = h.build(who, &v);
        assert!(out.contains("THE CELL: your side"), "{out}");
        if r.is_none() {
            assert!(out.contains("what backs your gain: the other side's reserve, as far as it holds"), "a side in the position is told what backs its gain: {out}");
        }
        h.obj(&d, "either-order", 30_200)
    };
    let long = place(h, &a, "long", &ra, &lib.anchors[k + 2]);
    let short = place(h, &b, "short", &rb, &lib.anchors[k + 3]);
    // The match, with a take a side behind and the reserves' files.
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    assert_eq!(takes.len(), 2, "the library holds two copies of the take");
    let mut v = vec!["order".to_string(), "match".into(), "--long".into(), long.clone(), "--short".into(), short.clone(), "--script".into(), s(h, "KpfOrderMatchBehind")];
    for r in ra.iter().chain(rb.iter()) {
        v.extend(["--reserve".to_string(), r.clone()]);
    }
    for t in takes.iter().take(ba as usize + bb as usize) {
        v.extend(["--take".to_string(), t.clone()]);
    }
    let (d, out) = h.build(&funder, &v.iter().map(|x| x.as_str()).collect::<Vec<_>>());
    assert!(out.contains("a position of 249 bytes"), "{out}");
    let pos = h.obj(&d, "either-position", 30_300);
    let reserves = h.objs(&d, "either-reserve", 30_300);
    assert_eq!(reserves.len(), ba as usize + bb as usize);
    // `show` says each side's switch.
    let shown = h.ok(&["show", "--object", &pos]);
    assert!(shown.contains("side A: ") && shown.contains(if ba { "behind reserve" } else { "in the position, margin 20 KAS" }), "{shown}");
    // The end: the closer's own close, applied; its note applied to its reserve.
    let closer_key = if closer == "a" { &a } else { &b };
    let (d, out) = h.build(closer_key, &["position", "close", "--position", &pos, "--side", closer, "--price", price, "--t0", "30400", "--script", &s(h, "KpfBiStateBehind")]);
    assert!(out.contains("the end at"), "{out}");
    let st = h.obj(&d, "either-statement", 30_410);
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &st, "--script", &s(h, "KpfStmtApply")]);
    assert!(out.contains("applied: the note of side"), "{out}");
    let note = h.obj(&d, "either-note", 31_100);
    let note_v = read(&note);
    let reserve_of = |sid: &str| -> String { reserves.iter().find(|r| read(r)["sid"].as_str() == Some(sid)).expect("the note's reserve").clone() };
    let r1 = reserve_of(note_v["sid"].as_str().unwrap());
    let (d, out) = h.build(&funder, &["reserve", "apply-note", "--note", &note, "--reserve", &r1, "--script", &s(h, "KpfResApplyLeftBilateral")]);
    assert!(out.contains("its rows are empty"), "{out}");
    if ba && bb {
        // The winner's note, with the leg, into its reserve.
        let pn = h.obj(&d, "either-note", 31_200);
        let r2 = reserve_of(read(&pn)["sid"].as_str().unwrap());
        let (_, out) = h.build(&funder, &["reserve", "apply-note", "--note", &pn, "--reserve", &r2, "--script", &s(h, "KpfResApplyLeftBilateral")]);
        assert!(out.contains("its rows are empty"), "{out}");
    }
}

#[test]
fn three_cells_from_files() {
    let mut h = H::new("cells");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let _ = (&a, &b, &funder);
    let market = h.market();
    let lib = h.lib(&funder, 12);
    let help = h.ok(&["help"]);
    assert!(help.contains("THE SHAPE'S ENTRY AND END") && help.contains("order place --reserve MY-RESERVE.json"), "{help}");
    cell(&mut h, &lib, &market, true, false, "a", "11", 0);
    cell(&mut h, &lib, &market, false, true, "b", "9", 4);
    cell(&mut h, &lib, &market, true, true, "b", "12", 8);
}

#[test]
fn refusals_and_the_book() {
    let mut h = H::new("refused");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market();
    let lib = h.lib(&funder, 6);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    // Another key's reserve: refused before anything is built.
    let err = h.refused(&b, &["order", "place", "--reserve", &ra, "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    assert!(err.contains("REFUSED: --reserve is a reserve of another key"), "{err}");
    // The one wording of what is not built.
    let err = h.refused(&a, &["reserve", "call", "--reserve", ra.as_str()]);
    assert!(err.contains("is not built (docs/DESIGN-RESERVE-EITHER-SIDE.md, 9.7)") && err.contains("it takes no statement"), "{err}");
    // Its owner withdraws while it backs no leg; another key is refused.
    let err = h.refused(&b, &["reserve", "withdraw", "--reserve", &ra, "--amount", "100", "--script", &s(&h, "KpfResWithdrawBilateral")]);
    assert!(err.contains("REFUSED: a reserve is withdrawn from by its owner alone"), "{err}");
    let (_, out) = h.build(&a, &["reserve", "withdraw", "--reserve", &ra, "--amount", "100", "--script", &s(&h, "KpfResWithdrawBilateral")]);
    assert!(out.contains("the owner takes 100 KAS; the reserve holds 200 KAS"), "{out}");
    let err = h.refused(&a, &["order", "place", "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--fee-bps", "1", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    assert!(err.contains("is not built (docs/DESIGN-RESERVE-EITHER-SIDE.md, 9.7)"), "{err}");
    // `buy` with my reserve places an order of my side behind it; the book says its switch.
    let (d, out) = h.build(&a, &["buy", "--reserve", &ra, "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    assert!(out.contains("your side behind reserve") && out.contains("matches nothing"), "{out}");
    let order = h.obj(&d, "either-order", 30_200);
    let book_dir = h.p("book");
    std::fs::create_dir_all(&book_dir).unwrap();
    std::fs::copy(&order, format!("{book_dir}/order.json")).unwrap();
    let out = h.ok(&["book", "--dir", &book_dir, "--market", &market, "--form", "bilateral", "--now", "30300"]);
    assert!(out.contains("an order of tag 32") && out.contains("its side behind a reserve"), "{out}");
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
    genesis: String,
    registry: String,
    anchors: Vec<String>,
}
impl H {
    fn new(tag: &str) -> H {
        let dir = std::env::temp_dir().join(format!("kpf-either-cli-{tag}-{}", std::process::id()));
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
        assert!(out.contains("103 scripts and a second copy of KpfResTakeLeg") && out.contains("bilateral anchors (tag 28)"), "{out}");
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        assert_eq!(txs.len(), 2, "the genesis and the registry: {out}");
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        assert_eq!(anchors_files.len(), anchors);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0xe17_0000u64 + self.n as u64);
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
    fn refused(&mut self, funder: &str, args: &[&str]) -> String {
        let fund = self.funding_at(100_000, 0);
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

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
