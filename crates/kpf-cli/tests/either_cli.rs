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
        let sc = s(h, "KpfOrderPlace");
        v.extend(["--script", &sc]);
        match r {
            Some(r) => v.extend(["--reserve", r.as_str()]),
            None => v.extend(["--takes-behind", "--margin", "20"]),
        }
        let (d, out) = h.build(who, &v);
        assert!(out.contains("THE CELL: your side"), "{out}");
        if r.is_none() {
            // (Rebuild D: no longer "paid whole"; its floor is kept for it and paid at once, the rest as the reserve holds free.)
            assert!(out.contains("what backs your gain: the other side's reserve. Your floor") && out.contains("is kept for you in it and paid at once when your close is applied"), "a side in the position is told what backs its gain: {out}");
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
    assert!(help.contains("A reserve is called by the note it cannot pay") && help.contains("order place --reserve MY-RESERVE.json"), "{help}");
    cell(&mut h, &lib, &market, true, false, "a", "11", 0);
    cell(&mut h, &lib, &market, false, true, "b", "9", 4);
    cell(&mut h, &lib, &market, true, true, "b", "12", 8);
}

/// The holding fee at the command line (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The holding fee"): A behind its reserve
/// pays 1 bp a day, B in the position is paid it, one book a market (docs/DESIGN-ONE-BOOK.md); the match writes the
/// resting order's fee (both landed at one DAA score: the long rests; its clock the later order's landing), `show` says the fee; B's close at 10 stated by the built statement and applied, its note
/// applied by the fee's payer, which takes the leg and its thirty days held out of A's reserve: its rows empty.
#[test]
fn a_holding_fee_from_files() {
    let mut h = H::new("fee");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market();
    let lib = h.lib(&funder, 4);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    let (d, out) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--fee-bps", "1", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    assert!(out.contains("you pay 1.00 bp"), "{out}");
    let oa = h.obj(&d, "either-order", 20_000);
    let (d, out) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--fee-bps", "-1", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
    assert!(out.contains("you are paid 1.00 bp") && out.contains("thirty days of it held there"), "{out}");
    let ob = h.obj(&d, "either-order", 20_000);
    // One match and one take for every order of the one book; two copies of the take.
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    assert_eq!(takes.len(), 2, "the library holds two copies of the take");
    let (d, out) = h.build(&funder, &["order", "match", "--long", &oa, "--short", &ob, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind"), "--daa", "30300"]);
    assert!(out.contains("a position of 249 bytes") && out.contains("its holding fee: 100000 sompi a unit a day, the long (A) pays, counted from DAA 20000"), "{out}");
    let pos = h.obj(&d, "either-position", 30_300);
    let r_after = h.obj(&d, "either-reserve", 30_300);
    let shown = h.ok(&["show", "--object", &pos]);
    assert!(shown.contains("a holding fee of 100000 sompi a unit a day, the side A pays"), "{shown}");
    let shown = h.ok(&["show", "--object", &r_after]);
    assert!(shown.contains("it keeps 100.3 KAS while its legs are open"), "the entry and thirty days of the fee: {shown}");
    // B's close at 10, at DAA 30,400: the fee of its whole ticks from the clock in its gain.
    let (d, out) = h.build(&b, &["position", "close", "--position", &pos, "--side", "b", "--price", "10", "--t0", "30400", "--script", &s(&h, "KpfBiStateBehind")]);
    assert!(out.contains("the end at"), "{out}");
    let st = h.obj(&d, "either-statement", 30_410);
    let (d, _) = h.build(&funder, &["statement", "apply", "--statement", &st, "--script", &s(&h, "KpfStmtApply")]);
    let note = h.obj(&d, "either-note", 31_100);
    let asked = read(&note)["asked"].as_i64().unwrap();
    assert!(asked > 0, "B is paid its fee: {asked}");
    let err = h.refused(&funder, &["reserve", "apply-note", "--note", &note, "--reserve", &r_after, "--script", &s(&h, "KpfResApplyLeftBilateral")]);
    assert!(err.contains("gives no copy of KpfResApplyLeftFeeOneLeg"), "{err}");
    let (_, out) = h.build(&funder, &["reserve", "apply-note", "--note", &note, "--reserve", &r_after, "--script", &s(&h, "KpfResApplyLeftFeeBilateral")]);
    assert!(out.contains("its rows are empty") && out.contains("the legs leave with the bound of every fee the reserve pays on them: its basis 0 sompi"), "{out}");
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
    let err = h.refused(&b, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    assert!(err.contains("REFUSED: --reserve is a reserve of another key"), "{err}");
    // No call is stated on this form: a reserve is called by the note it cannot pay.
    let err = h.refused(&a, &["reserve", "call", "--reserve", ra.as_str()]);
    assert!(err.contains("called by the note it cannot pay"), "{err}");
    // Its owner withdraws while it backs no leg; another key is refused.
    let err = h.refused(&b, &["reserve", "withdraw", "--reserve", &ra, "--amount", "100", "--script", &s(&h, "KpfResWithdrawBilateral")]);
    assert!(err.contains("REFUSED: a reserve is withdrawn from by its owner alone"), "{err}");
    let (_, out) = h.build(&a, &["reserve", "withdraw", "--reserve", &ra, "--amount", "100", "--script", &s(&h, "KpfResWithdrawBilateral")]);
    assert!(out.contains("the owner takes 100 KAS; the reserve holds 200 KAS"), "{out}");
    // A holding fee is built on this form: each order's own number, any within 50 bp (one book a market).
    let (_, out) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--fee-bps", "1", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    assert!(out.contains("A HOLDING FEE") && out.contains("your reserve keeps, while the leg is open, thirty days of the fee"), "{out}");
    let (_, out) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--fee-bps", "3", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    assert!(out.contains("your fee number is 3.00 bp a day"), "{out}");
    // `buy` with my reserve places an order of my side behind it; the book says its switch.
    let (d, out) = h.build(&a, &["buy", "--lib-unchecked", "--reserve", &ra, "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    assert!(out.contains("your side behind reserve") && out.contains("matches nothing"), "{out}");
    let order = h.obj(&d, "either-order", 30_200);
    let book_dir = h.p("book");
    std::fs::create_dir_all(&book_dir).unwrap();
    std::fs::copy(&order, format!("{book_dir}/order.json")).unwrap();
    let out = h.ok(&["book", "--dir", &book_dir, "--market", &market, "--form", "bilateral", "--now", "30300"]);
    assert!(out.contains("an order of tag 32") && out.contains("its side behind a reserve"), "{out}");
}

/// Several legs at the command line (docs/DESIGN-RESERVE-EITHER-SIDE.md, "Several legs"): A behind its reserve and B in
/// the position enter three positions (A long 10 at 10, A short 8 at 12, A long 5 at 11); `position merge` makes one of
/// two legs (the second turned), and refuses the third: two legs of one market and one direction are not merged behind
/// a reserve (docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.4); `leg net --legs 0,1` sets off 8 units, and `reserve
/// apply-note` applies the note of its two pieces by the payer of several legs; B's close of the leg left at 10 is
/// stated and applied, and its note applied: A's reserve backs the third position alone.
#[test]
fn several_legs_merged_netted_and_closed() {
    let mut h = H::new("legs");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market();
    let lib = h.lib(&funder, 8);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let mut ra = h.obj(&d, "either-reserve", 30_100);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let mut pos = vec![];
    for (k, (way_a, units, price, margin)) in [("long", "10", "10", "30"), ("short", "8", "12", "30"), ("long", "5", "11", "20")].into_iter().enumerate() {
        let way_b = if way_a == "long" { "short" } else { "long" };
        let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", way_a, "--market", &market, "--units", units, "--price", price, "--anchor", &lib.anchors[1 + 2 * k], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
        let oa = h.obj(&d, "either-order", 30_200);
        let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", margin, "--direction", way_b, "--market", &market, "--units", units, "--price", price, "--anchor", &lib.anchors[2 + 2 * k], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
        let ob = h.obj(&d, "either-order", 30_200);
        let (l, sh) = if way_a == "long" { (oa, ob) } else { (ob, oa) };
        let (d, _) = h.build(&funder, &["order", "match", "--long", &l, "--short", &sh, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
        ra = h.obj(&d, "either-reserve", 30_300);
        pos.push(h.obj(&d, "either-position", 30_300));
    }
    let (d, out) = h.build_at(&funder, &["position", "merge", "--position", &pos[0], "--with", &pos[1], "--script", &s(&h, "KpfBiMergeBehind")], 30_300);
    assert!(out.contains("one position of 2 legs"), "{out}");
    let p12 = h.obj(&d, "either-position", 30_400);
    let shown = h.ok(&["show", "--object", &p12]);
    assert!(shown.contains("leg 1: A short"), "{shown}");
    let err = h.refused(&funder, &["position", "merge", "--position", &p12, "--with", &pos[2], "--script", &s(&h, "KpfBiMergeBehind")]);
    assert!(err.contains("REFUSED") && err.contains("two legs of one market and one direction"), "{err}");
    let (d, out) = h.build_at(&funder, &["leg", "net", "--position", &p12, "--legs", "0,1", "--script", &s(&h, "KpfBiNetBehind")], 31_100);
    assert!(out.contains("asks 0 KAS and holds 16.2 KAS") && out.contains("1 leg(s) left"), "{out}");
    let pn = h.obj(&d, "either-position", 31_200);
    let note = h.obj(&d, "either-note", 31_200);
    let (d, _) = h.build(&funder, &["reserve", "apply-note", "--note", &note, "--reserve", &ra, "--script", &s(&h, "KpfResApplyLeftManyBilateral")]);
    ra = h.obj(&d, "either-reserve", 31_300);
    assert_eq!(read(&ra)["held"], json!(316 * KAS));
    let (d, _) = h.build(&b, &["position", "close", "--position", &pn, "--side", "b", "--price", "10", "--t0", "31400", "--script", &s(&h, "KpfBiStateBehind")]);
    let st = h.obj(&d, "either-statement", 31_410);
    let (d, _) = h.build(&funder, &["statement", "apply", "--statement", &st, "--script", &s(&h, "KpfStmtApply")]);
    let n2 = h.obj(&d, "either-note", 32_100);
    let (d, out) = h.build(&funder, &["reserve", "apply-note", "--note", &n2, "--reserve", &ra, "--script", &s(&h, "KpfResApplyLeftBilateral")]);
    // (The third position, A long 5 at 11, stays apart and open: the reserve backs it alone.)
    assert!(!out.contains("its rows are empty"), "{out}");
    let left = read(&h.obj(&d, "either-reserve", 32_200))["state"].as_str().unwrap().to_string();
    assert!(left.contains("net: 500000000, gross: 500000000, entered: 5500000000"), "{left}");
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
    /// A second market of the committee `market` made: another feed.
    fn market2(&mut self) -> String {
        let feed = self.p("feed2.txt");
        std::fs::write(&feed, FEED.replace("example underlying", "a second underlying")).unwrap();
        let market = self.p("market2.json");
        self.ok(&["market", "create", "--committee", &self.p("committee.json"), "--feed", &feed, "--out", &market]);
        market
    }
    fn lib(&mut self, funder: &str, anchors: usize) -> Lib {
        let n = anchors.to_string();
        let (dir, out) = self.build(funder, &["library", "create", "--form", "bilateral", "--anchors", &n]);
        assert!(out.contains("132 scripts, 13 KAS a copy, a second copy of KpfOrderMatchBehind and KpfResTakeLeg") && out.contains("bilateral anchors (tag 28)"), "{out}");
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

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";

/// An addition, a close by both and a `buy` with a reserve that matches at once (docs/DESIGN-RESERVE-EITHER-SIDE.md,
/// "As built, the next steps"). B, in the position, adds 5 KAS (an addition to A's side, behind, refused); a close by
/// both at 9 KAS, where A's reserve would owe B, is refused (rebuild D: a close by both asks a reserve nothing); A and B
/// close by both at 11 KAS: the note of A's reserve, B's due to its key; the note applied, A's rows empty. Then B's resting
/// order of tag 32 at 12 KAS is aimed at by A's `buy --reserve`: A's order at that limit, its least fill all of it, which
/// rests a minute (the exposure rule, docs/RESEARCH-RESERVE-EXPOSURE.md) and matches nothing at once; a minute after it
/// landed the match with A's take; with no crossing order the same buy matches nothing and says so.
#[test]
fn an_addition_a_close_by_both_and_a_buy_that_matches() {
    let mut h = H::new("both");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market();
    let lib = h.lib(&funder, 6);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let long = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
    let pos = h.obj(&d, "either-position", 30_300);
    let ra2 = h.obj(&d, "either-reserve", 30_300);
    // An addition by anyone to B's margin; none to A's side, behind.
    let (d, out) = h.build(&funder, &["position", "deposit", "--lib-unchecked", "--registry-unchecked", "--position", &pos, "--side", "b", "--amount", "5", "--script", &s(&h, "KpfBiDepositBehind")]);
    assert!(out.contains("side B's margin in the position: 25 KAS, 5 KAS more"), "{out}");
    let pos = h.obj(&d, "either-position", 30_400);
    let err = h.refused(&funder, &["position", "deposit", "--lib-unchecked", "--registry-unchecked", "--position", &pos, "--side", "a", "--amount", "5", "--script", &s(&h, "KpfBiDepositBehind")]);
    assert!(err.contains("keeps no margin in the position"), "{err}");
    // A close by both at 11 KAS: B pays A's gain of 10 KAS into A's reserve, and is paid the rest of its margin.
    let err = h.refused(&a, &["position", "close", "--both", "--position", &pos, "--price", "11", "--script", &s(&h, "KpfBiCloseBothBehind")]);
    assert!(err.contains("signed by both sides' keys"), "{err}");
    // (Rebuild D: a close by both asks a reserve nothing. At 9 KAS A's reserve would owe B 10 KAS: refused.)
    let err = h.refused(&a, &["position", "close", "--both", "--position", &pos, "--price", "9", "--key", &b, "--script", &s(&h, "KpfBiCloseBothBehind")]);
    assert!(err.contains("would owe 10 KAS: a close by both asks a reserve nothing"), "{err}");
    let (d, out) = h.build(&a, &["position", "close", "--both", "--position", &pos, "--price", "11", "--key", &b, "--script", &s(&h, "KpfBiCloseBothBehind")]);
    assert!(out.contains("closed by both at 11 KAS: the note of side A's reserve asks 0 KAS") && out.contains("the side in the position is paid 15 KAS"), "{out}");
    let note = h.obj(&d, "either-note", 30_500);
    let (d, out) = h.build(&funder, &["reserve", "apply-note", "--note", &note, "--reserve", &ra2, "--script", &s(&h, "KpfResApplyLeftBilateral")]);
    assert!(out.contains("its rows are empty"), "{out}");
    let ra3 = h.obj(&d, "either-reserve", 30_600);
    // B's resting order at 12 KAS, met by A's buy at once.
    let book = h.p("book");
    std::fs::create_dir_all(&book).unwrap();
    let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &market, "--units", "10", "--price", "12", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
    let resting = h.obj(&d, "either-order", 30_700);
    std::fs::copy(&resting, format!("{book}/{}", PathBuf::from(&resting).file_name().unwrap().to_string_lossy())).unwrap();
    let (d, out) = h.build(&a, &["buy", "--lib-unchecked", "--reserve", &ra3, "--dir", &book, "--market", &market, "--units", "10", "--price", "13", "--anchor", &lib.anchors[4], "--registry", &lib.registry, "--scripts", &lib.dir, "--take", &takes[0]]);
    assert!(out.contains("at 12 KAS: your order behind reserve") && out.contains("YOUR ORDER RESTS at 12 KAS") && !out.contains("bought 10 unit(s)"), "{out}");
    let mine = h.obj(&d, "either-order", 30_800);
    let (d, out) = h.build(&funder, &["order", "match", "--long", &mine, "--short", &resting, "--reserve", &ra3, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind"), "--daa", "31400"]);
    assert!(out.contains("takeable from DAA 31400"), "{out}");
    assert_eq!(h.objs(&d, "either-position", 31_500).len(), 1, "the position of the match: {out}");
    let fund = h.funding_at(100_000, 0);
    let out = h.ok(&["buy", "--lib-unchecked", "--reserve", &ra3, "--dir", &book, "--market", &market, "--units", "10", "--price", "11", "--anchor", &lib.anchors[5], "--registry", &lib.registry, "--scripts", &lib.dir, "--take", &takes[0], "--funder", &a, "--funding", &fund]);
    assert!(out.contains("no resting order of tag 32 that takes a side behind crosses 11 KAS") && out.contains("10 unit(s) are left"), "{out}");
}

/// A part withdrawn while a leg is open (review T39): A's `reserve withdraw` of a reserve that backs a long leg keeps the
/// most its other side can gain, the leg's entry (100 KAS): a sompi beyond the rest refused, the rest withdrawn.
/// The owner's `reserve deposit` adds to it by `KpfBackedDeposit` (its own key; B's refused).
#[test]
fn a_part_withdrawn_while_a_leg_is_open() {
    let mut h = H::new("draw");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market();
    let lib = h.lib(&funder, 4);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let long = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
    let ra2 = h.obj(&d, "either-reserve", 30_300);
    // A long leg's other side gains at most its entry, 100 KAS: the reserve keeps it, and gives 200 KAS of its 300.
    let err = h.refused(&a, &["reserve", "withdraw", "--reserve", &ra2, "--amount", "200.00000001", "--script", &s(&h, "KpfResWithdrawBilateral")]);
    assert!(err.contains("REFUSED") && err.contains("market's limit"), "{err}");
    let (_, out) = h.build(&a, &["reserve", "withdraw", "--reserve", &ra2, "--amount", "200", "--script", &s(&h, "KpfResWithdrawBilateral")]);
    assert!(out.contains("it keeps 100 KAS") && out.contains("the reserve holds 100 KAS"), "{out}");
    let err = h.refused(&b, &["reserve", "deposit", "--lib-unchecked", "--registry-unchecked", "--reserve", &ra2, "--amount", "5", "--script", &s(&h, "KpfBackedDeposit")]);
    assert!(err.contains("by its owner alone"), "{err}");
    // (Decision 434: whose library and registry one's own reserve is of, is read where coins go in.)
    let err = h.refused(&a, &["reserve", "deposit", "--reserve", &ra2, "--amount", "5", "--script", &s(&h, "KpfBackedDeposit")]);
    assert!(err.contains("give --lib GENESIS-tx.json"), "{err}");
    let (d, out) = h.build(&a, &["reserve", "deposit", "--lib-unchecked", "--registry-unchecked", "--reserve", &ra2, "--amount", "5", "--script", &s(&h, "KpfBackedDeposit")]);
    assert!(out.contains("the reserve holds 305 KAS"), "{out}");
    let after = h.obj(&d, "either-reserve", 30_400);
    assert_eq!(read(&after)["held"], json!(305 * KAS));
}

/// Live run 54, its second finding (docs/DESIGN-OPTIONS.md, "As built, after live run 54", decision 116): an addition
/// to a called reserve. R (A's reserve, 12 KAS) short 10 at 10 against B; B closes at 13 and the note calls R (5 KAS paid,
/// a claim of 25). `reserve back` is refused while R holds less than its claim asks; A adds 30 KAS (`reserve deposit`):
/// R stays called, its claim as it was; then anyone brings it back.
#[test]
fn an_addition_to_a_called_reserve() {
    let mut h = H::new("called-add");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market();
    let lib = h.lib(&funder, 4);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "12", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
    let long = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
    let pos = h.obj(&d, "either-position", 30_300);
    let ra2 = h.obj(&d, "either-reserve", 30_300);
    let (d, _) = h.build(&b, &["position", "close", "--position", &pos, "--side", "a", "--price", "13", "--t0", "30400", "--script", &s(&h, "KpfBiStateBehind")]);
    let st = h.obj(&d, "either-statement", 30_410);
    let (d, _) = h.build(&funder, &["statement", "apply", "--statement", &st, "--script", &s(&h, "KpfStmtApply")]);
    let note = h.obj(&d, "either-note", 31_100);
    let (d, out) = h.build(&c, &["reserve", "apply-note", "--note", &note, "--reserve", &ra2, "--script", &s(&h, "KpfResApplyLeftBilateral")]);
    assert!(out.contains("CALLED") && out.contains("the rest, 25 KAS, is a claim"), "{out}");
    let rc = h.obj(&d, "either-reserve", 31_200);
    let back = s(&h, "KpfResWithdrawBilateral");
    let err = h.refused(&c, &["reserve", "back", "--reserve", &rc, "--script", &back]);
    assert!(err.contains("holds less than its claims are still owed"), "{err}");
    let (d, out) = h.build(&a, &["reserve", "deposit", "--lib-unchecked", "--registry-unchecked", "--reserve", &rc, "--amount", "30", "--script", &s(&h, "KpfBackedDeposit")]);
    assert!(out.contains("the owner adds 30 KAS"), "{out}");
    let rc2 = h.obj(&d, "either-reserve", 31_300);
    let (was, now) = (read(&rc)["state"].as_str().unwrap().to_string(), read(&rc2)["state"].as_str().unwrap().to_string());
    let called = |x: &str| x.split("called: ").nth(1).and_then(|t| t.split(',').next()).map(String::from);
    let owed = |x: &str| x.split("owed: ").nth(1).and_then(|t| t.split(',').next()).map(String::from);
    assert!(called(&now).is_some_and(|t| t != "0") && called(&now) == called(&was) && owed(&now) == owed(&was), "still called, its claim as it was:\n{was}\n{now}");
    // (Two steps, review A24F-2: when it was called is written, and 3,600 DAA later its claims count whole.)
    let (d, out) = h.build(&c, &["reserve", "back", "--reserve", &rc2, "--script", &back]);
    assert!(out.contains("from DAA 34900 `reserve back` again counts its claims whole"), "{out}");
    let rc3 = h.obj(&d, "either-reserve", 31_310);
    assert_eq!(called(read(&rc3)["state"].as_str().unwrap()).as_deref(), Some("31300"), "the landing of the reserve called");
    let err = h.refused(&c, &["reserve", "back", "--reserve", &rc3, "--script", &back, "--daa", "34900"]);
    assert!(err.contains("a call stands 3600 DAA"), "{err}");
    let (_, out) = h.build(&c, &["reserve", "back", "--reserve", &rc3, "--script", &back, "--daa", "34901"]);
    assert!(out.contains("is brought back: not called") && out.contains("its claims (still owed 25 KAS)"), "{out}");
}

/// A hand-over and an offered side at the command line (docs/DESIGN-RESERVE-EITHER-SIDE.md, "A hand-over and an offered
/// side"): A behind its reserve and B in the position. Rebuild D: a newcomer behind a reserve takes no side by hand-over
/// or offer, so B's side to C behind C's reserve (`position hand-over --reserve --take`) is refused, as is `offer take
/// --reserve`; the plain form serves: B closes, its note applied, and C enters behind its reserve by a match against A's
/// new order. C's short side, whose reserve does not keep its worth at the market's limit, offered: not taken. A offers
/// its side (`offer place`) and B takes it in the position adding 20 KAS (`offer take --delta`), C, the side that stays,
/// signing (review T40-1), A's reserve shown (`--leaver-reserve`: it keeps what its owner's withdrawal keeps): A is paid
/// into its reserve by its note, which `reserve apply-note` applies, A's rows empty.
#[test]
fn a_hand_over_and_an_offer_from_files() {
    let mut h = H::new("hand");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market();
    let lib = h.lib(&funder, 8);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(&c, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let rc = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let long = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
    let pos = h.obj(&d, "either-position", 30_300);
    let ra1 = h.obj(&d, "either-reserve", 30_300);
    // B's side to C behind C's reserve, all three keys signing: refused before anything is built (rebuild D).
    let hs = s(&h, "KpfBiHandOverBehind");
    let err = h.refused(&b, &["position", "hand-over", "--position", &pos, "--side", "b", "--to", &c, "--reserve", &rc, "--take", &takes[1], "--key", &c, "--key", &a, "--script", &hs]);
    assert!(err.contains("REFUSED: a newcomer behind a reserve does not take a side by hand-over or offer") && err.contains("enters by a match"), "{err}");
    // The plain form: B closes at 10 and its note is applied to A's reserve; C enters behind its reserve by a match.
    let (d, _) = h.build(&b, &["position", "close", "--position", &pos, "--side", "b", "--price", "10", "--t0", "30400", "--script", &s(&h, "KpfBiStateBehind")]);
    let st = h.obj(&d, "either-statement", 30_410);
    let (d, _) = h.build(&funder, &["statement", "apply", "--statement", &st, "--script", &s(&h, "KpfStmtApply")]);
    let note = h.obj(&d, "either-note", 31_100);
    let (d, out) = h.build(&funder, &["reserve", "apply-note", "--note", &note, "--reserve", &ra1, "--script", &s(&h, "KpfResApplyLeftBilateral")]);
    assert!(out.contains("its rows are empty"), "{out}");
    let ra1 = h.obj(&d, "either-reserve", 31_200);
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra1, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[4], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let long = h.obj(&d, "either-order", 31_300);
    let (d, _) = h.build(&c, &["order", "place", "--lib-unchecked", "--reserve", &rc, "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[5], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", 31_300);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra1, "--reserve", &rc, "--take", &takes[0], "--take", &takes[1], "--script", &s(&h, "KpfOrderMatchBehind")]);
    let p1 = h.obj(&d, "either-position", 31_400);
    let reserves = h.objs(&d, "either-reserve", 31_400);
    let of = |r0: &str| reserves.iter().find(|r| read(r)["sid"] == read(r0)["sid"]).expect("the reserve after the match").clone();
    let (ra2, rc2) = (of(&ra1), of(&rc));
    assert!(h.ok(&["show", "--object", &p1]).contains("side B: behind reserve"));
    // C's short side, behind a reserve that does not keep its worth at the market's limit, offered: not taken.
    let (d, _) = h.build(&c, &["offer", "place", "--position", &p1, "--side", "b", "--price", "2", "--daa", "31500", "--anchor", &lib.anchors[7], "--registry", &lib.registry, "--script", &s(&h, "KpfOfferPlaceBilateral")]);
    let coffer = h.obj(&d, "offered-side", 31_500);
    let ts = s(&h, "KpfOfferTakeBehind");
    // (The market's committee, a member of it staked: whoever buys a side gives it, review A24F-8.)
    let com = std::fs::read_dir(&h.dir).unwrap().flatten().filter_map(|d| std::fs::read_dir(d.path().join("dry-run")).ok()).flat_map(|r| r.flatten()).map(|f| f.path().display().to_string()).find(|p| p.ends_with("-committee.json")).expect("the committee's object");
    let com = h.obj(&std::path::Path::new(&com).parent().unwrap().display().to_string(), "committee", 30_000);
    let (member, genesis) = (h.key("member0"), h.p("committee.json"));
    let (d, _) = h.build(&funder, &["member", "join", "--committee", &com, "--genesis", &genesis, "--member", "0", "--amount", "5000", "--owner", &member]);
    let staked = h.obj(&d, "committee", 30_010);
    let err = h.refused(&b, &["offer", "take", "--lib-unchecked", "--registry-unchecked", "--offer", coffer.as_str(), "--position", p1.as_str(), "--delta", "20", "--script", ts.as_str(), "--key", a.as_str(), "--leaver-reserve", rc2.as_str()]);
    assert!(err.contains("what its owner's withdrawal keeps"), "{err}");
    // A offers its side for 2 KAS; B takes it in the position with 20 KAS: A is paid into its reserve.
    let (d, out) = h.build(&a, &["offer", "place", "--position", &p1, "--side", "a", "--price", "2", "--daa", "31500", "--anchor", &lib.anchors[6], "--registry", &lib.registry, "--script", &s(&h, "KpfOfferPlaceBilateral")]);
    assert!(out.contains("into your reserve, by its note"), "{out}");
    let offer = h.obj(&d, "offered-side", 31_500);
    let ta = ["offer", "take", "--lib-unchecked", "--registry-unchecked", "--offer", offer.as_str(), "--position", p1.as_str(), "--delta", "20", "--script", ts.as_str(), "--committee", staked.as_str(), "--price", "10", "--facing", rc2.as_str()];
    // A taker behind its reserve is refused, as a hand-over's newcomer is.
    let err = h.refused(&b, &[&ta[..], &["--key", c.as_str(), "--reserve", rc2.as_str(), "--take", takes[1].as_str()]].concat());
    assert!(err.contains("REFUSED: a newcomer behind a reserve does not take a side by hand-over or offer"), "{err}");
    let err = h.refused(&b, &ta);
    assert!(err.contains("the side that stays has not signed") && err.contains("the plain form"), "{err}");
    let err = h.refused(&b, &[&ta[..], &["--key", c.as_str()]].concat());
    assert!(err.contains("--leaver-reserve"), "{err}");
    let (d, out) = h.build_at(&b, &[&ta[..], &["--key", c.as_str(), "--leaver-reserve", ra2.as_str(), "--mark", "10"]].concat(), 31_600);
    assert!(out.contains("THE SIDE THAT STAYS SIGNS") && out.contains("since the entry, which this change does not settle"), "{out}");
    assert!(out.contains("the side that stays: behind reserve") && out.contains("in the position with 20 KAS") && out.contains("into its reserve, by its note"), "{out}");
    let note = h.obj(&d, "either-note", 31_700);
    let ra3 = h.obj(&d, "either-reserve", 31_700);
    let (_, out) = h.build(&funder, &["reserve", "apply-note", "--note", &note, "--reserve", &ra3, "--script", &s(&h, "KpfResApplyLeftBilateral")]);
    assert!(out.contains("its rows are empty"), "{out}");
}

/// A reserve that cannot pay in full at the command line (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The call, written
/// again"): A's reserve of 25 KAS backs A short 10 at 10 against B and short 10 at 10 against C, both long in the
/// position. `reserve call` is refused in one line: no call is stated on this form. At 13 KAS B closes by its own key;
/// its note asks 30 KAS of what A's reserve holds free beyond its floors (25.8 KAS less the 5 KAS floor of C's leg) and,
/// applied, calls it. Anyone (the funder) closes C's position, A's reserve shown (`position close --reserve`); its note,
/// applied, is a claim too and empties A's rows. Each claim is then paid its share, the same, never first come.
/// Rebuild D: each note is paid its leg's floor at once and the rest is a claim, shared by floor (before: nothing paid,
/// claims of 30 KAS each paid 13.3 KAS, 26.6 KAS for 60 owed; now: 5 KAS paid at once, claims of 25 KAS each paid 8.3
/// KAS, 16.6 KAS for floors of 10 KAS; 13.3 KAS to each side in all, as before).
#[test]
fn a_call_from_files() {
    let mut h = H::new("call");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market();
    let lib = h.lib(&funder, 8);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "25", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let mut ra_now = ra.clone();
    let mut pos = vec![];
    for (i, who) in [&b, &c].into_iter().enumerate() {
        let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra_now, "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1 + 2 * i], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
        let short = h.obj(&d, "either-order", 30_200);
        let (d, _) = h.build(who, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2 + 2 * i], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
        let long = h.obj(&d, "either-order", 30_200);
        let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra_now, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
        pos.push(h.obj(&d, "either-position", 30_300));
        ra_now = h.obj(&d, "either-reserve", 30_300);
    }
    let err = h.refused(&c, &["reserve", "call", "--reserve", &ra_now, "--price", "13", "--t0", "30400"]);
    assert!(err.contains("called by the note it cannot pay"), "{err}");
    // B closes at 13 by its own key; applied, its note calls A's reserve.
    let (d, out) = h.build(&b, &["position", "close", "--position", &pos[0], "--side", "a", "--price", "13", "--t0", "30400", "--script", &s(&h, "KpfBiStateBehind")]);
    assert!(out.contains("asks 30 KAS"), "{out}");
    let st = h.obj(&d, "either-statement", 30_410);
    let (d, _) = h.build(&funder, &["statement", "apply", "--statement", &st, "--script", &s(&h, "KpfStmtApply")]);
    let note = h.obj(&d, "either-note", 31_100);
    let (d, out) = h.build(&funder, &["reserve", "apply-note", "--note", &note, "--reserve", &ra_now, "--script", &s(&h, "KpfResApplyLeftBilateral")]);
    assert!(out.contains("the reserve pays 5 KAS") && out.contains("the rest, 25 KAS, is a claim to the key") && out.contains("CALLED"), "{out}");
    let rc = h.obj(&d, "either-reserve", 31_200);
    let claim1 = h.obj(&d, "either-note", 31_200);
    let shown = h.ok(&["show", "--object", &rc]);
    assert!(shown.contains("CALLED: a note asked more than it held free") && shown.contains("its floors: 5 KAS"), "C's leg's floor kept: {shown}");
    // Anyone closes C's position, A's reserve shown.
    // (A stranger pays here: whose object it is is read first, `origin_cli.rs`.)
    let err = h.refused(&funder, &["position", "close", "--position", &pos[1], "--side", "b", "--price", "13", "--t0", "31300", "--reserve", &rc, "--script", &s(&h, "KpfBiStateBehind")]);
    assert!(err.contains("give --lib GENESIS-tx.json"), "{err}");
    let (d, out) = h.build(&funder, &["position", "close", "--lib-unchecked", "--registry-unchecked", "--position", &pos[1], "--side", "b", "--price", "13", "--t0", "31300", "--reserve", &rc, "--script", &s(&h, "KpfBiStateBehind")]);
    assert!(out.contains("anyone's close of side B behind the called reserve") && out.contains("the note asks 30 KAS"), "{out}");
    let st2 = h.obj(&d, "either-statement", 31_310);
    let rc = h.obj(&d, "either-reserve", 31_310);
    let (d, _) = h.build(&funder, &["statement", "apply", "--statement", &st2, "--script", &s(&h, "KpfStmtApply")]);
    let note2 = h.obj(&d, "either-note", 32_000);
    let (d, out) = h.build(&funder, &["reserve", "apply-note", "--note", &note2, "--reserve", &rc, "--script", &s(&h, "KpfResApplyLeftBilateral")]);
    assert!(out.contains("its rows are empty") && out.contains("to a called reserve") && out.contains("the reserve pays 5 KAS") && out.contains("the rest, 25 KAS, is a claim"), "{out}");
    let rc = h.obj(&d, "either-reserve", 32_100);
    let claim2 = h.obj(&d, "either-note", 32_100);
    // Each claim its share: 16.6 KAS for floors of 10 KAS, 8.3 KAS each.
    let (d, out) = h.build(&funder, &["reserve", "apply-note", "--note", &claim1, "--reserve", &rc, "--script", &s(&h, "KpfResCallPayBilateral")]);
    assert!(out.contains("the claim is paid 8.3 KAS") && out.contains("at its key"), "{out}");
    let rc = h.obj(&d, "either-reserve", 32_200);
    let (_, out) = h.build(&funder, &["reserve", "apply-note", "--note", &claim2, "--reserve", &rc, "--script", &s(&h, "KpfResCallPayBilateral")]);
    assert!(out.contains("the claim is paid 8.3 KAS"), "{out}");
}

/// Legs of several markets from files (docs/DESIGN-RESERVE-EITHER-SIDE.md, "Legs of several markets"): two markets of
/// one committee. An order carries the mark unless placed `--market-only`. A behind its reserve and B in the position
/// enter a position in each market, merged into one position of two markets; a position one of whose orders was placed
/// `--market-only` is not merged with it. B closes the two markets at a price each (`--prices`), and the note, applied,
/// leaves both of A's rows; the third position is closed alone, and A's rows are empty.
#[test]
fn legs_of_two_markets_from_files() {
    let mut h = H::new("markets");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let m1 = h.market();
    let m2 = h.market2();
    let lib = h.lib(&funder, 8);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &m1, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let mut ra = h.obj(&d, "either-reserve", 30_100);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let mut pos = vec![];
    for (k, (market, way_a, units, price, only)) in [(&m1, "long", "10", "10", false), (&m2, "short", "5", "20", false), (&m1, "short", "5", "20", true)].into_iter().enumerate() {
        let way_b = if way_a == "long" { "short" } else { "long" };
        let mut args = vec!["order", "place", "--lib-unchecked", "--reserve", ra.as_str(), "--direction", way_a, "--market", market.as_str(), "--units", units, "--price", price, "--anchor", lib.anchors[1 + 2 * k].as_str(), "--registry", lib.registry.as_str()];
        if only {
            args.push("--market-only");
        }
        let place = s(&h, "KpfOrderPlace");
        args.extend(["--script", place.as_str()]);
        let (d, out) = h.build(&a, &args);
        assert!(out.contains(if only { "in this market alone" } else { "MARKED" }), "{out}");
        let oa = h.obj(&d, "either-order", 30_200);
        let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "40", "--direction", way_b, "--market", market, "--units", units, "--price", price, "--anchor", &lib.anchors[2 + 2 * k], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
        let ob = h.obj(&d, "either-order", 30_200);
        let (l, sh) = if way_a == "long" { (oa, ob) } else { (ob, oa) };
        let (d, _) = h.build(&funder, &["order", "match", "--long", &l, "--short", &sh, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
        ra = h.obj(&d, "either-reserve", 30_300);
        pos.push(h.obj(&d, "either-position", 30_300));
    }
    let (d, out) = h.build_at(&funder, &["position", "merge", "--position", &pos[0], "--with", &pos[1], "--script", &s(&h, "KpfBiMergeBehind")], 30_300);
    assert!(out.contains("one position of 2 legs"), "{out}");
    let p12 = h.obj(&d, "either-position", 30_400);
    let shown = h.ok(&["show", "--object", &p12]);
    assert!(shown.contains("leg 1: A short"), "{shown}");
    let err = h.refused(&funder, &["position", "merge", "--position", &p12, "--with", &pos[2], "--script", &s(&h, "KpfBiMergeBehind")]);
    assert!(err.contains("REFUSED") && err.contains("marks"), "{err}");
    // B closes at 12 KAS in the first market and 18 in the second: one price a leg.
    let err = h.refused(&b, &["position", "close", "--position", &p12, "--side", "b", "--price", "12", "--t0", "31400", "--script", &s(&h, "KpfBiStateLegsBehind")]);
    assert!(err.contains("--prices"), "{err}");
    let (d, out) = h.build(&b, &["position", "close", "--position", &p12, "--side", "b", "--prices", "12,18", "--t0", "31400", "--script", &s(&h, "KpfBiStateLegsBehind")]);
    assert!(out.contains("12 KAS") && out.contains("18 KAS"), "{out}");
    let st = h.obj(&d, "either-statement", 31_410);
    let (d, _) = h.build(&funder, &["statement", "apply", "--statement", &st, "--script", &s(&h, "KpfStmtApply")]);
    let n2 = h.obj(&d, "either-note", 32_100);
    let (d, out) = h.build(&funder, &["reserve", "apply-note", "--note", &n2, "--reserve", &ra, "--script", &s(&h, "KpfResApplyLeftManyBilateral")]);
    assert!(out.contains("the reserve pays 0 KAS") && out.contains("takes in 30.8 KAS"), "A wins 20 and 10: {out}");
    ra = h.obj(&d, "either-reserve", 32_200);
    let (d, _) = h.build(&b, &["position", "close", "--position", &pos[2], "--side", "a", "--price", "20", "--t0", "32300", "--script", &s(&h, "KpfBiStateBehind")]);
    let st = h.obj(&d, "either-statement", 32_310);
    let (d, _) = h.build(&funder, &["statement", "apply", "--statement", &st, "--script", &s(&h, "KpfStmtApply")]);
    let n3 = h.obj(&d, "either-note", 33_000);
    let (_, out) = h.build(&funder, &["reserve", "apply-note", "--note", &n3, "--reserve", &ra, "--script", &s(&h, "KpfResApplyLeftBilateral")]);
    assert!(out.contains("its rows are empty"), "{out}");
}

/// The tool's corrections at the command line (docs/DESIGN-IR-CORRECTIONS.md, "As built, the tool"). The limits are told
/// before an entry of a position with a side behind a reserve is signed (section 6, and the plain line of the founder's
/// decision 4), with the market's limit held to ten times its index (decision 8). Review IR1-3: `statement void` of this
/// form ends a statement that landed beyond its max delay (refused for one in time). Review IR1-2 b: a disputed row is
/// answered at the command line (`statement answer --at 1`). Review IR4-3: a side's own close says its bond before it
/// is signed, and `--shade` moves its price against it.
#[test]
fn the_tools_corrections_at_the_command_line() {
    let mut h = H::new("tool");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market();
    let lib = h.lib(&funder, 4);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, out) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    assert!(out.contains("a note it cannot pay from what it holds free calls it") && !out.contains("nobody calls it"), "review IR1-7's words: {out}");
    let ra = h.obj(&d, "either-reserve", 30_100);
    let (d, out) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let told = out.find("LIMITS, before you sign").expect("the limits told");
    assert!(told < out.find("== order place").expect("the signed transaction"), "told before it is signed: {out}");
    for line in ["KEPT FOR YOU WHATEVER THE RESERVE'S OWNER DOES", "BEYOND YOUR FLOOR NOTHING IS SURE", "open to anyone for a minute before it counted", "prices are checked only where the committee signs", "guarded only by loops that run with the registry's folder", "chooses when its claim is fixed", "lands beyond its max delay loses 0.1 KAS and a quarter of the rest of its side's bond", "two called reserves that owe each other end only thirty days after", "is handed over, or its offer taken, only where its reserve holds what its owner's withdrawal keeps"] {
        assert!(out.contains(line), "{line}: {out}");
    }
    assert!(out.contains("WARNING: the market file says no index"), "decision 8: {out}");
    let long = h.obj(&d, "either-order", 30_200);
    let (d, out) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
    assert!(out.contains("LIMITS, before you sign"), "the side in the position told too: {out}");
    let short = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
    let pos = h.obj(&d, "either-position", 30_300);
    let ra2 = h.obj(&d, "either-reserve", 30_300);
    let shown = h.ok(&["show", "--object", &ra2]);
    // (Rebuild D: what it promises is the floor of each leg, 5 KAS on this one, kept whatever its owner does.)
    assert!(shown.contains("what it promises the other sides of its positions") && shown.contains("KEPT FOR YOU WHATEVER THE RESERVE'S OWNER DOES") && shown.contains("its floors: 5 KAS"), "{shown}");
    // B's own close: its bond said; --shade moves its price 12 basis points against B (short: up).
    let (d, out) = h.build(&b, &["position", "close", "--position", &pos, "--side", "b", "--price", "10", "--t0", "31000", "--script", &s(&h, "KpfBiStateBehind")]);
    assert!(out.contains("KAS; its bond ") && out.contains("(E2: twice the greatest of") && out.contains("E5: a price in the stater's favour"), "{out}");
    let (_, out) = h.build(&b, &["position", "close", "--position", &pos, "--side", "b", "--price", "10", "--t0", "31000", "--shade", "--script", &s(&h, "KpfBiStateBehind")]);
    assert!(out.contains("--shade: each price moved 12 basis points against the stater: 10.012 KAS") && out.contains("the end at 10.012 KAS"), "{out}");
    // IR1-3: the statement landed late (its time 31,000, its max delay 100: at 31,200) is voided; one in time is not.
    let late = h.obj(&d, "either-statement", 31_200);
    let (dv, out) = h.build(&funder, &["statement", "void", "--statement", &late, "--script", &s(&h, "KpfStmtVoid")]);
    // (Before its stater could state again: 0.1 KAS to the funder, a quarter of the rest of B's bond burned, for A is
    // behind its reserve; the rest back to B. Branch par/script, item 13.)
    assert!(out.contains("void: the statement landed at DAA 31200, beyond its max delay") && out.contains("0.1 KAS to whoever ended it") && out.contains("KAS burned"), "{out}");
    assert_eq!(h.objs(&dv, "either-position", 31_300).len(), 1, "the position again: {out}");
    let in_time = h.obj(&d, "either-statement", 31_010);
    let err = h.refused(&funder, &["statement", "void", "--statement", &in_time, "--script", &s(&h, "KpfStmtVoid")]);
    assert!(err.contains("within its max delay"), "{err}");
    // IR1-2 b: A disputes its row (point 1); answered at the command line: the row is the rule's.
    let (dd, _) = h.build(&a, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &in_time, "--point", "1", "--script", &s(&h, "KpfStmtDisputePoint")]);
    let pointed = h.obj(&dd, "either-pointed", 31_020);
    let (da, out) = h.build(&funder, &["statement", "answer", "--statement", &pointed, "--at", "1", "--script", &s(&h, "KpfStmtAnswerRow")]);
    assert!(out.contains("the point 1 is RIGHT"), "{out}");
    assert_eq!(h.objs(&da, "either-statement", 31_100).len(), 1, "the statement stands again: {out}");
    let _ = ra2;
}

/// The founder's decision 8: a market's price limit at ten times its index when it is listed. `market create --index`
/// sets it so, refuses a `--price-max` above it, and `market check` says where a file's limit is above ten times its
/// index or where it says no index (a file written before the decision may stay).
#[test]
fn a_markets_limit_at_ten_times_its_index() {
    let mut h = H::new("index");
    let _ = h.key("funder");
    let _ = h.market();
    let committee = h.p("committee.json");
    let feed = h.p("feed.txt");
    let m = h.p("m10.json");
    let out = h.ok(&["market", "create", "--committee", &committee, "--feed", &feed, "--out", &m, "--index", "10"]);
    assert!(!out.contains("says no index") && !out.contains("above ten times"), "{out}");
    assert_eq!(read(&m)["pair"]["priceMax"], json!(10_000_000_000u64), "100 KAS, ten times the index");
    assert_eq!(read(&m)["index"], json!(1_000_000_000u64));
    assert!(!h.ok(&["market", "check", "--market", &m]).contains("WARNING: the market"), "a limit at ten times");
    let (ok, _, err) = h.run(&["market", "create", "--committee", &committee, "--feed", &feed, "--out", &h.p("m11.json"), "--index", "10", "--price-max", "100.00000001"]);
    assert!(!ok && err.contains("above ten times the index"), "{err}");
    let old = h.p("market.json");
    assert!(h.ok(&["market", "check", "--market", &old]).contains("WARNING: the market file says no index"));
    let mut v = read(&m);
    v["index"] = json!(500_000_000u64);
    let half = h.p("m5.json");
    std::fs::write(&half, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    assert!(h.ok(&["market", "check", "--market", &half]).contains("is above ten times its index when listed (5 KAS)"));
}
