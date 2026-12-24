//! The offered side of a bilateral position at the command line (docs/DESIGN-STEP3-OFFERED.md 6.3 and 7; its last
//! section, review T33, holds): the story offline, on files (`--funding FILE` in place of the
//! node, the files' `node daa` set as a node would say it). A library of 89 and a bilateral registry; a committee with a
//! member of 5,000 KAS and the empty committee it began as. (a) A offers its side, B adds three times (once to A's
//! side), C takes and adds to the side, and A is paid the price, the margin added to its side since and the note's
//! coins less the gift; (b) a note to one key is refused to another; (c) a note cancelled by its leaver, and refunded
//! by anyone from its expiry, a DAA early refused; (d) `book --form bilateral` lists the offered side "soft", at its
//! effective entry `e + (price - gift - base) / units`, and does not rank one under a committee below the line; (e)
//! `offer take` refuses a position whose count of legs is not its chain's, a max delay of 40 DAA and a committee below
//! the line, each even with `--force`, and a side below its maintenance unless `--delta` covers it.

use std::path::PathBuf;
use std::process::Command;

use kpf_protocol::error::{from_hex, to_hex};
use kpf_protocol::bilateral::{Bilateral, BilateralObj};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

#[test]
fn the_offered_side_at_the_command_line() {
    let mut h = H::new("offer");
    let (funder, a, b, c, d, m0) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"), h.key("d"), h.key("member0"));
    let help = h.ok(&["help"]);
    for cmd in ["offer place", "offer take", "offer cancel", "offer refund", "book             --form bilateral", "the ten shared scripts they use"] {
        assert!(help.contains(cmd), "the help has no {cmd}");
    }
    // The committee: empty, then with a member of 5,000 KAS.
    let genesis = h.p("committee.json");
    let (cd, _) = h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let empty = h.obj(&cd, "committee", 30_000);
    let (cd, _) = h.build(&funder, &["member", "join", "--committee", &empty, "--genesis", &genesis, "--member", "0", "--amount", "5000", "--owner", &m0]);
    let staked = h.obj(&cd, "committee", 30_010);
    let m1 = h.market("1", FEED, &genesis, &[]);
    let m40 = h.market("40", FEED2, &genesis, &["--max-delay", "40"]);
    let lib = h.lib(&funder, 4);
    let script = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (place, mat, add, offer_place, offer_take) = (script(&h, "KpfOrderPlace"), script(&h, "KpfOrderMatch"), script(&h, "KpfBiDeposit"), script(&h, "KpfOfferPlaceBilateral"), script(&h, "KpfOfferTakeBilateral"));
    let mut anchor = 0;
    // A long 10 at 10 against B, 20 KAS a side, in `market`: the position's file.
    let mut position = |h: &mut H, market: &str| -> String {
        let mut order = |h: &mut H, who: &str, way: &str| -> String {
            let mut args = vec!["order", "place", "--lib-unchecked", "--direction", way, "--market", market, "--units", "10", "--price", "10", "--margin", "20", "--anchor", &lib.anchors[anchor % 4], "--registry", &lib.registry, "--script", &place];
            // (Part B: an order of a max delay below 50 DAA is refused unless --force: docs/DESIGN-STEP3-OFFERED.md 4.2.)
            if market.ends_with("market40.json") {
                let err = h.refused(who, &args);
                assert!(err.contains("max delay is 40 DAA, below 50"), "{err}");
                args.push("--force");
            }
            let (dd, _) = h.build(who, &args);
            anchor += 1;
            h.obj(&dd, "bilateral-order", 30_100 + 10 * anchor as u64)
        };
        let lo = order(h, &a, "long");
        let so = order(h, &b, "short");
        let (dd, _) = h.build(&funder, &["order", "match", "--long", &lo, "--short", &so, "--script", &mat, "--daa", "30500"]);
        h.obj(&dd, "bilateral-position", 30_600)
    };
    let x = position(&mut h, &m1);
    // An offer of A's side: its note's file.
    let offer = |h: &mut H, pos: &str, more: &[&str]| -> (String, String) {
        let mut args = vec!["offer", "place", "--position", pos, "--price", "3", "--gift", "1", "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &offer_place, "--daa", "30700"];
        args.extend_from_slice(more);
        let (dd, out) = h.build(&a, &args);
        (h.obj(&dd, "offered-side", 30_710), out)
    };

    // (a) A offers; B adds three times; C takes, adding 2 KAS; A is paid.
    let (note, out) = offer(&mut h, &x, &[]);
    assert!(out.contains("offered: side A of the position for 3 KAS, to anyone; the taker keeps 1 KAS of the note's 5 KAS") && out.contains("expiry: DAA 66700 (soft)") && out.contains("your counterparty can end this offer once every 2,700 DAA"), "{out}");
    let err = h.refused(&b, &["offer", "place", "--position", &x, "--price", "3", "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &offer_place]);
    assert!(err.contains("checked against the present"), "{err}");
    let err = h.refused(&c, &["offer", "place", "--position", &x, "--price", "3", "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &offer_place, "--daa", "30700"]);
    assert!(err.contains("neither key of the position is given"), "{err}");
    let mut pos = x.clone();
    for (k, (side, at, landed)) in [("b", 30_600u64, 30_650u64), ("a", 30_700, 30_760), ("b", 30_760, 30_870)].into_iter().enumerate() {
        let (dd, out) = h.build_at(&b, at, &["position", "deposit", "--lib-unchecked", "--registry-unchecked", "--position", &pos, "--side", side, "--amount", "0.2", "--script", &add]);
        assert!(out.contains("0.2 KAS added to side"), "addition {k}: {out}");
        pos = h.obj(&dd, "bilateral-position", landed);
    }
    let take = |h: &mut H, who: &str, pos: &str, note: &str, more: &[&str]| -> Result<(String, String), String> {
        let mut args = vec!["offer", "take", "--lib-unchecked", "--registry-unchecked", "--offer", note, "--position", pos, "--committee", &staked, "--script", &offer_take];
        args.extend_from_slice(more);
        h.try_build(who, &args)
    };
    let (dd, out) = take(&mut h, &c, &pos, &note, &["--price", "10", "--delta", "2"]).expect("taken");
    assert!(out.contains("an offered side: side A") && out.contains("your watch starts before you sign") && out.contains("the fewest that make a quorum: 1"), "{out}");
    assert!(out.contains("the leaver is paid 7.2 KAS: the price 3 KAS, the margin added since the offer 0.2 KAS, the note's 5 KAS less the gift 1 KAS"), "{out}");
    assert_eq!(paid(&dd, &a), 72 * KAS / 10, "A paid the price, the 0.2 KAS added to its side and the note's 5 KAS less the gift");
    let taken = h.obj(&dd, "bilateral-position", 31_000);
    let tx = state_of(&taken);
    assert_eq!((tx.a_key, tx.a_margin, tx.b_margin), (key_of(&c), 222 * KAS as i64 / 10, 204 * KAS as i64 / 10), "C at A's place, A's margin 20.2 and 2, B's 20.4");
    // The note is of no position once taken.
    let err = take(&mut h, &d, &taken, &note, &["--price", "10"]).expect_err("a second taking");
    assert!(err.contains("the note is not of this position"), "{err}");

    // (b) A note to C, refused to D.
    let (to_c, out) = offer(&mut h, &x, &["--to", &c]);
    assert!(out.contains("to kaspatest:"), "{out}");
    let err = take(&mut h, &d, &x, &to_c, &["--price", "10"]).expect_err("refused to D");
    assert!(err.contains("the note names another taker"), "{err}");
    take(&mut h, &c, &x, &to_c, &["--price", "10"]).expect("taken by C");

    // (c) Cancelled by its leaver; refunded by anyone from its expiry, a DAA early refused.
    let err = h.refused(&c, &["offer", "cancel", "--offer", &note, "--script", &offer_place]);
    assert!(err.contains("a note is cancelled by its leaver's key"), "{err}");
    let (dd, out) = h.build(&a, &["offer", "cancel", "--offer", &note, "--script", &offer_place]);
    assert!(out.contains("all it holds, 5 KAS, back to its leaver"), "{out}");
    assert!(paid(&dd, &a) >= 5 * KAS);
    let early = h.funding_at(1_000, 66_699);
    let err = h.fail(&["offer", "refund", "--offer", &note, "--script", &offer_place, "--funder", &c, "--funding", &early]);
    assert!(err.contains("no input landed at or after DAA 66700"), "{err}");
    let (_, out) = h.build_at(&c, 66_700, &["offer", "refund", "--offer", &note, "--script", &offer_place]);
    assert!(out.contains("its leaver is paid 4.9 KAS; the sender keeps 0.1 KAS"), "{out}");

    // (d) The book: the offered long at 10 + (3 - 1 - 20) / 10 = 8.2 KAS, soft; with the empty committee not ranked.
    let dir = h.p("book");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(&x, format!("{dir}/position.json")).unwrap();
    std::fs::copy(&note, format!("{dir}/note.json")).unwrap();
    let out = h.ok(&["book", "--form", "bilateral", "--dir", &dir, "--market", &m1, "--committee", &staked, "--price", "10"]);
    let asks = out.split("BIDS").next().unwrap_or_default().to_string();
    assert!(asks.contains("8.2 KAS") && asks.contains("an offered side (long at 10 KAS): take it for 3 KAS, the gift 1 KAS, its margin 20 KAS; expiry DAA 66700 (soft)"), "{out}");
    let out = h.ok(&["book", "--form", "bilateral", "--dir", &dir, "--market", &m1, "--committee", &empty]);
    assert!(out.contains("NOT RANKED") && !out.split("BIDS").next().unwrap_or_default().contains("an offered side"), "{out}");
    let err = h.fail(&["book", "--form", "reserve-backed", "--dir", &dir, "--market", &m1]);
    assert!(err.contains("REFUSED: `book --reserve` or `book --form reserve-backed`") && err.contains("is of the 171-byte family") && err.contains("contracts/legacy/"), "{err}");

    // (e) Refused even with --force: a broken position, a max delay of 40, a committee below the line or not given.
    let broken = h.p("broken.json");
    let mut v = read(&x);
    let BilateralObj::Position(px) = BilateralObj::decode(&from_hex(v["bilateral"].as_str().unwrap()).unwrap()).unwrap() else { panic!("a position") };
    let bx = Bilateral { count: 2, ..px.clone() };
    let enc = [vec![27u8], bx.terms(), vec![1], kpf_protocol::thin::leg_bytes(&bx.legs[0]), bx.moving()].concat();
    v["bilateral"] = json!(to_hex(&enc));
    std::fs::write(&broken, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let err = take(&mut h, &c, &broken, &note, &["--price", "10", "--force"]).expect_err("a broken position");
    assert!(err.contains("count of legs is not its chain's") && err.contains("--force does not take it"), "{err}");
    let err = h.refused(&a, &["offer", "place", "--position", &broken, "--price", "3", "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &offer_place, "--daa", "30700"]);
    assert!(err.contains("count of legs is not its chain's"), "{err}");
    let x40 = position(&mut h, &m40);
    let err = h.refused(&a, &["offer", "place", "--position", &x40, "--price", "3", "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &offer_place, "--daa", "30700"]);
    assert!(err.contains("max delay is 40 DAA, below 50"), "{err}");
    let (note40, _) = offer(&mut h, &x40, &["--force"]);
    let err = take(&mut h, &c, &x40, &note40, &["--price", "10", "--force"]).expect_err("a max delay of 40");
    assert!(err.contains("max delay is 40 DAA, below 50") && err.contains("--force does not take it"), "{err}");
    let (note2, _) = offer(&mut h, &x, &[]);
    let mut args = vec!["offer", "take", "--lib-unchecked", "--registry-unchecked", "--offer", note2.as_str(), "--position", x.as_str(), "--committee", empty.as_str(), "--script", offer_take.as_str(), "--price", "10", "--force"];
    let err = h.try_build(&c, &args).expect_err("an empty committee");
    assert!(err.contains("passes half the least stake of a quorum") && err.contains("--force does not take it"), "{err}");
    args.truncate(6);
    args.extend(["--position", x.as_str(), "--script", offer_take.as_str(), "--price", "10", "--force"]);
    let err = h.try_build(&c, &args).expect_err("no committee given");
    assert!(err.contains("is not given (--committee FILE"), "{err}");
    // A side below its maintenance at the price (A long at 8.3: 3 KAS of 4.565): refused, unless --delta covers it.
    let err = take(&mut h, &c, &x, &note2, &["--price", "8.3"]).expect_err("below its maintenance");
    assert!(err.contains("stands below its maintenance and the tolerance") && err.contains("--delta"), "{err}");
    take(&mut h, &c, &x, &note2, &["--price", "8.3", "--delta", "2"]).expect("taken with 2 KAS more");
    let err = take(&mut h, &c, &x, &note2, &[]).expect_err("no price");
    assert!(err.contains("give --feed-log FILE or --price KAS"), "{err}");
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}
/// The bilateral position a file holds.
fn state_of(f: &str) -> Bilateral {
    match BilateralObj::decode(&from_hex(read(f)["bilateral"].as_str().unwrap()).unwrap()).unwrap() {
        BilateralObj::Position(x) => x,
        o => panic!("{f} is an {}", o.kind()),
    }
}
/// The public key of a key file.
fn key_of(f: &str) -> [u8; 32] {
    kpf_protocol::error::hex32(read(f)["publicKey"].as_str().unwrap()).unwrap()
}
/// What the transaction of a dry run pays to a key (sompi), in plain outputs.
fn paid(dir: &str, key_file: &str) -> u64 {
    let tx = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("a transaction").display().to_string();
    let v = read(&tx);
    let k = read(key_file)["publicKey"].as_str().expect("a key file's publicKey").to_string();
    v["transaction"]["outputs"].as_array().expect("outputs").iter().filter(|o| o["scriptPublicKey"].as_str().is_some_and(|s| s.contains(&k))).map(|o| o["value"].as_u64().unwrap()).sum()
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
        let dir = std::env::temp_dir().join(format!("kpf-two4-cli-{tag}-{}", std::process::id()));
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
    /// A market of the committee whose genesis facts are `genesis`, with the flags `more`.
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
        assert!(out.contains("132 scripts") && ["KpfOfferPlaceBilateral (KpfOfferPlaceOne, KpfOfferPlaceMany, KpfOfferReplaceNotes, KpfOfferCancelNote, KpfOfferRefundNote)", "KpfOfferTakeBilateral", "KpfBiNetHoldingFee", "KpfBiPayVaultNote", "KpfBiAnswerCloseTokenBehind"].iter().all(|n| out.contains(n)), "{out}");
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        assert_eq!(anchors_files.len(), anchors);
        Lib { dir, registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0x9f0_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS, "daa": daa }])).unwrap()).unwrap();
        path
    }
    /// A command funded by `funder` with a coin that landed at `node daa`: its dry-run folder and what it printed, or
    /// what it said where it failed.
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
    fn try_build(&mut self, funder: &str, args: &[&str]) -> Result<(String, String), String> {
        self.try_build_at(funder, 0, args)
    }
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        self.try_build(funder, args).unwrap_or_else(|e| panic!("kpf {args:?} failed:\n{e}"))
    }
    fn build_at(&mut self, funder: &str, daa: u64, args: &[&str]) -> (String, String) {
        self.try_build_at(funder, daa, args).unwrap_or_else(|e| panic!("kpf {args:?} failed:\n{e}"))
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

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
const FEED2: &str = "kpf feed definition v1\nquantity: another example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
