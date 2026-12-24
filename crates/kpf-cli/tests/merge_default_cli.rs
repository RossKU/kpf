//! The loop's merge and net on by default (docs/DESIGN-SORT-LIVE.md, "As built, the merge by default"), offline, on
//! files (`--funding FILE` in place of the node, the files' `node daa` set as a node would say it). A buys and sells with
//! B in one market, every order marked (the default), and runs `executor run --dir DIR --keys A` with no `--jobs`.
//!
//! - The participant's own loop merges two positions of one counterparty by nobody's signature, then combines the two legs
//!   of one direction; the banner says the jobs. Where the net is on by default and not named it sets off no legs that
//!   leave the position smaller (a surplus only the participant's withdrawal takes out: review T32-5) and sets off two legs
//!   that are all the position has (it ends, both paid); named in `--jobs` it sets off the first too and says the surplus.
//! - A delegate (`--watch-for`) does not merge by default, and does where `--jobs` names it; an explicit `--jobs` list
//!   that names neither job turns them off.
//! - A position whose side a note of the keys offers is left as it is; a merge that would lift a bond above a said
//!   `--bond-max` is not made.
//! - Since review IR22-2 the merge goes beside the round's other sends, on a coin of its own or chained.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use kaspa_consensus_core::tx::{Transaction, TransactionId, TransactionOutpoint};
use kpf_cli::files::ObjFile;
use kpf_cli::node::{load_reset, set_test_wire, Wire};
use kpf_protocol::bilateral::{Bilateral, BilateralObj};
use kpf_protocol::error::from_hex;
use kpf_protocol::network::{p2pk_address, p2sh_address, Network};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// The positions' landing.
const LANDED: u64 = 30_600;

fn position_of(f: &str) -> Bilateral {
    match BilateralObj::decode(&from_hex(read(f)["bilateral"].as_str().expect("a bilateral object")).unwrap()).unwrap() {
        BilateralObj::Position(x) => x,
        o => panic!("{f}: not a position: {o:?}"),
    }
}
fn into(dir: &str, f: &str, daa: u64) -> String {
    let mut v = read(f);
    v["daa"] = json!(daa);
    let p = format!("{dir}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy());
    std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    p
}
/// A line of the feed's log: a reading of the grid time `tick`, read now.
fn feed_line(tick: u64, p: f64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |x| x.as_millis() as u64);
    format!("{}\n", json!({"tick": tick, "t": now, "p": p}))
}

/// What a story needs: the keys, a market, a library, and a log of the feed.
struct Story {
    h: H,
    funder: String,
    a: String,
    b: String,
    c: String,
    market: String,
    market2: String,
    lib: Lib,
    feed_arg: String,
    anchor: usize,
}

impl Story {
    fn new(tag: &str) -> Story {
        let mut h = H::new(tag);
        let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
        let market = h.market("1", FEED);
        let market2 = h.market("2", FEED2);
        let lib = h.lib(&funder, 12);
        let feed = h.p("feed.log");
        std::fs::write(&feed, [feed_line(30_600, 10.0), feed_line(30_700, 10.0)].concat()).unwrap();
        let feed_arg = format!("{market}={feed}");
        Story { h, funder, a, b, c, market, market2, lib, feed_arg, anchor: 0 }
    }

    /// The position of `long` against `short` in market 1: `units` at 10, `margin` KAS a side, landed at `LANDED`.
    fn position(&mut self, long: &str, short: &str, units: &str, margin: &str) -> String {
        let market = self.market.clone();
        self.position_in(&market, long, short, units, margin)
    }

    /// The same in `market`.
    fn position_in(&mut self, market: &str, long: &str, short: &str, units: &str, margin: &str) -> String {
        let place = self.h.obj(&self.lib.dir, "script-KpfOrderPlace", 30_050);
        let mat = self.h.obj(&self.lib.dir, "script-KpfOrderMatch", 30_050);
        let order = |s: &mut Story, who: &str, way: &str| -> String {
            let (d, _) = s.h.build(who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", market, "--units", units, "--price", "10", "--margin", margin, "--anchor", &s.lib.anchors[s.anchor % 12].clone(), "--registry", &s.lib.registry.clone(), "--script", &place]);
            s.anchor += 1;
            s.h.obj(&d, "bilateral-order", 30_100 + s.anchor as u64)
        };
        let (lo, so) = (order(self, long, "long"), order(self, short, "short"));
        let funder = self.funder.clone();
        let (d, _) = self.h.build(&funder, &["order", "match", "--long", &lo, "--short", &so, "--script", &mat, "--daa", "30500"]);
        self.h.obj(&d, "bilateral-position", LANDED)
    }

    /// A folder `name` holding `files` as landed at the DAA each names.
    fn folder(&self, name: &str, files: &[(&str, u64)]) -> String {
        let w = self.h.p(name);
        std::fs::create_dir_all(&w).unwrap();
        for (f, daa) in files {
            into(&w, f, *daa);
        }
        w
    }

    /// One round of the loop of `who` over `w` at `daa`, the funder's coin landed at `coin_daa`, `more` flags after.
    fn round(&mut self, w: &str, who: &[&str], daa: &str, coin_daa: u64, more: &[&str]) -> String {
        let coins = self.h.funding_at(1_000, coin_daa);
        self.round_with(w, who, daa, &coins, more)
    }

    /// The same, the funder's coins the file `coins`.
    fn round_with(&mut self, w: &str, who: &[&str], daa: &str, coins: &str, more: &[&str]) -> String {
        let (lib_dir, anchor, registry, feed_arg, c) = (self.lib.dir.clone(), self.lib.anchors[11].clone(), self.lib.registry.clone(), self.feed_arg.clone(), self.c.clone());
        let mut v: Vec<&str> = vec!["executor", "run", "--dir", w];
        v.extend_from_slice(who);
        v.extend(["--scripts", &lib_dir, "--daa", daa, "--rounds", "1", "--funding", coins, "--out-dir", w, "--feed-log", &feed_arg, "--anchor", &anchor, "--registry", &registry]);
        // (A delegate's funder is another key; the participant's own loop's is its key.)
        v.extend(["--funder", if who[0] == "--watch-for" { &c } else { who[1] }]);
        v.extend_from_slice(more);
        self.h.ok(&v)
    }
}

/// The participant's own loop with no `--jobs`: two positions of A with B (A long 10 and A long 4, both fresh from their
/// matches) are one position of two legs after a round; the next round combines the two legs of one direction. Where
/// the legs are opposite and leave the position smaller (A long 10, A short 4) the net that is on by default leaves them
/// (their surplus is a margin only A's withdrawal takes out: review T32-5), and named in `--jobs` it sets them off and says
/// so; where they are all the position has (A long 4, A short 4) the default net sets them off: the position ends.
#[test]
fn a_default_loop_merges_two_positions_of_one_counterparty() {
    let mut s = Story::new("mdefault");
    let help = s.h.ok(&["help"]);
    for said in ["the merge and the net (jobs merge and net, on by default", "positions of any markets (the job exits keeps one", "review IR22-1", "funded from one coin", "would not place again"] {
        assert!(help.contains(said), "the help has no `{said}`");
    }
    let (a, b) = (s.a.clone(), s.b.clone());
    let (p10, p4) = (s.position(&a, &b, "10", "20"), s.position(&a, &b, "4", "8"));
    let me = ["--keys", &a, "--key", &a];
    let w = s.folder("w1", &[(&p10, LANDED), (&p4, LANDED)]);
    let out = s.round(&w, &me, "30700", 30_650, &[]);
    assert!(out.contains("jobs keep,watch,take,exits,settle,merge,net"), "the banner names the jobs: {out}");
    assert!(out.contains("merge: ") && out.contains("(one counterparty, signed by nobody)"), "the loop merges at once, as `KpfBiMerge` takes two positions fresh from their matches: {out}");
    assert!(out.contains("one bilateral position of 2 legs") && out.contains("A long 10 at 10 KAS") && out.contains("A long 4 at 10 KAS"), "{out}");
    assert!(!out.contains("nothing to merge or net now") && !out.contains("bilateral positions of your keys in"), "the loop's pass is quiet where it finds nothing and says no pass's count: {out}");
    let merged = s.h.obj(&format!("{w}/dry-run"), "bilateral-position", 31_000);
    assert_eq!(position_of(&merged).legs.len(), 2);
    // The next round, the merged position of two legs of one direction: combined, in one leg.
    let w2 = s.folder("w2", &[(&merged, 31_000)]);
    let out = s.round(&w2, &me, "32000", 31_900, &[]);
    assert!(out.contains("net: the legs 0 and 1") && out.contains("one direction: combined"), "{out}");
    assert!(!out.contains("merge: "), "{out}");
    let combined = s.h.obj(&format!("{w2}/dry-run"), "bilateral-position", 32_100);
    assert_eq!(position_of(&combined).legs.len(), 1);
    assert_eq!(position_of(&combined).legs[0].size, 14 * 100_000_000, "10 and 4 units");
    // Opposite legs that leave the position smaller: A long 10 against B, A short 4 against B.
    let sell4 = s.position(&b, &a, "4", "8");
    let w3 = s.folder("w3", &[(&p10, LANDED), (&sell4, LANDED)]);
    let out = s.round(&w3, &me, "30700", 30_650, &[]);
    assert!(out.contains("merge: ") && out.contains("long ") && out.contains("short ") && out.contains("10 at 10 KAS") && out.contains("4 at 10 KAS"), "{out}");
    let opposite = s.h.obj(&format!("{w3}/dry-run"), "bilateral-position", 31_000);
    let w4 = s.folder("w4", &[(&opposite, 31_000)]);
    let out = s.round(&w4, &me, "32000", 31_900, &[]);
    assert!(!out.contains("net: the legs") && !out.contains("ALARM: the net"), "a set-off that leaves the position smaller is not on by default: {out}");
    let out = s.round(&w4, &me, "32000", 31_900, &["--jobs", "keep,net"]);
    assert!(out.contains("net: the legs 0 and 1") && out.contains("opposite directions: netted"), "named, the net sets them off: {out}");
    assert!(out.contains("ALARM: the net of the legs 0 and 1") && out.contains("its surplus stays in the position until you withdraw it") && out.contains("review T32-5"), "and says what it left: {out}");
    // Opposite legs that are all the position has: A long 4, A short 4. The default net sets them off, the position ends.
    let (buy4, sell4) = (s.position(&a, &b, "4", "8"), s.position(&b, &a, "4", "8"));
    let w5 = s.folder("w5", &[(&buy4, LANDED), (&sell4, LANDED)]);
    s.round(&w5, &me, "30700", 30_650, &[]);
    let flat = s.h.obj(&format!("{w5}/dry-run"), "bilateral-position", 31_000);
    let w6 = s.folder("w6", &[(&flat, 31_000)]);
    let out = s.round(&w6, &me, "32000", 31_900, &[]);
    assert!(out.contains("net: the legs 0 and 1") && out.contains("the two legs were all the position had and cancel whole: the position ends"), "{out}");
    assert!(!out.contains("ALARM: the net"), "nothing is left in a position that ends: {out}");
}

/// A delegate holds no key of the participant's and its merge would end tickets only the participant's key places again:
/// no merge by default, and one where `--jobs` names it. An explicit list that names neither job turns them off.
#[test]
fn a_delegate_and_an_explicit_list_do_not_merge_by_default() {
    let mut s = Story::new("mdelegate");
    let (a, b) = (s.a.clone(), s.b.clone());
    let (p10, p4) = (s.position(&a, &b, "10", "20"), s.position(&a, &b, "4", "8"));
    let w = s.folder("w1", &[(&p10, LANDED), (&p4, LANDED)]);
    let out = s.round(&w, &["--watch-for", &a], "30700", 30_650, &[]);
    assert!(out.contains("jobs keep,watch,exits") && !out.contains("merge"), "a delegate's loop does not merge by default: {out}");
    let out = s.round(&w, &["--keys", &a, "--key", &a], "30700", 30_650, &["--jobs", "keep,watch,take,exits,settle"]);
    assert!(out.contains("jobs keep,watch,take,exits,settle") && !out.contains("merge: "), "a list that names neither merge nor net turns them off: {out}");
    let out = s.round(&w, &["--watch-for", &a], "30700", 30_650, &["--jobs", "keep,watch,exits,merge"]);
    assert!(out.contains("merge: ") && out.contains("signed by nobody"), "named, a delegate merges by nobody's signature: {out}");
}

/// A position whose side a note of A's offers is left as it is: a merge writes another position, and the note would be
/// of none. Without the note the same two merge.
#[test]
fn a_position_a_note_offers_is_not_merged() {
    let mut s = Story::new("moffer");
    let (a, b) = (s.a.clone(), s.b.clone());
    let (p10, p4) = (s.position(&a, &b, "10", "20"), s.position(&a, &b, "4", "8"));
    let place = s.h.obj(&s.lib.dir, "script-KpfOfferPlaceBilateral", 30_050);
    let (anchor, registry) = (s.lib.anchors[0].clone(), s.lib.registry.clone());
    let (d, _) = s.h.build(&a, &["offer", "place", "--position", &p10, "--price", "3", "--anchor", &anchor, "--registry", &registry, "--script", &place, "--daa", "30700"]);
    let note = s.h.obj(&d, "offered-side", 30_710);
    let me = ["--keys", &a, "--key", &a];
    let w = s.folder("w1", &[(&p10, LANDED), (&p4, LANDED), (&note, 30_710)]);
    let out = s.round(&w, &me, "30800", 30_750, &[]);
    assert!(!out.contains("merge: "), "the position a note offers stays: {out}");
    let w2 = s.folder("w2", &[(&p10, LANDED), (&p4, LANDED)]);
    let out = s.round(&w2, &me, "30800", 30_750, &[]);
    assert!(out.contains("merge: "), "without the note the two merge: {out}");
}

/// Where `--bond-max` is said, a merge that would lift a position's bond above it is not made: the loop disputes no price
/// point of a bond above it (review IR3-6), and a merged position's bond is the two positions' summed. A position of 40
/// KAS carries a bond of 4 KAS, the merged one of 56 KAS 5.6.
#[test]
fn a_merge_does_not_lift_a_bond_above_bond_max() {
    let mut s = Story::new("mbond");
    let (a, b) = (s.a.clone(), s.b.clone());
    let (p10, p4) = (s.position(&a, &b, "10", "20"), s.position(&a, &b, "4", "8"));
    let me = ["--keys", &a, "--key", &a];
    let w = s.folder("w1", &[(&p10, LANDED), (&p4, LANDED)]);
    let out = s.round(&w, &me, "30700", 30_650, &["--bond-max", "4.5"]);
    assert!(!out.contains("(one counterparty"), "a merged bond of 5.6 KAS is above --bond-max 4.5: {out}");
    let out = s.round(&w, &me, "30700", 30_650, &["--bond-max", "6"]);
    assert!(out.contains("(one counterparty, signed by nobody)"), "within --bond-max 6: {out}");
}

/// Review IR22-1 and its remainder (docs/DESIGN-LAYOUT-W3.md, "As built, a ticket a market"): the 183 loop liquidates a
/// position of several markets at a price a market, and its job exits keeps one ticket a market, so the loop merges two
/// marked positions of two markets by default (it merged one market alone: a merge across markets left the other
/// market's leg with no stop while the loop kept one ticket on leg 1), and where `merge` is named. By hand, as it was.
/// With A's stop of the first market kept in the folder keeping nothing: merged too, since this tool's library holds the
/// leg out (build OUT, docs/DESIGN-LEG-OUT.md, 4.5: such a stop takes its own market's leg out whoever merges; the
/// second guard of a ticket a market held this merge back). Two positions of the second market: merged, as before.
#[test]
fn the_loop_merges_across_markets() {
    let mut s = Story::new("mmarkets");
    let (a, b, m2) = (s.a.clone(), s.b.clone(), s.market2.clone());
    let (p10, q5) = (s.position(&a, &b, "10", "20"), s.position_in(&m2, &a, &b, "5", "10"));
    let me = ["--keys", &a, "--key", &a];
    let feed2 = s.h.p("feed2.log");
    std::fs::write(&feed2, [feed_line(30_600, 10.0), feed_line(30_700, 10.0)].concat()).unwrap();
    let feed2_arg = format!("{m2}={feed2}");
    let w = s.folder("w1", &[(&p10, LANDED), (&q5, LANDED)]);
    let out = s.round(&w, &me, "30700", 30_650, &["--feed-log", &feed2_arg]);
    assert!(out.contains("(one counterparty, signed by nobody)"), "two markets: merged by the default job: {out}");
    let merged = s.h.obj(&format!("{w}/dry-run"), "bilateral-position", 30_710);
    let x = position_of(&merged);
    assert!(x.legs.len() == 2 && x.legs[0].market != x.legs[1].market, "one position of two markets");
    let w3 = s.folder("w3", &[(&p10, LANDED), (&q5, LANDED)]);
    let out = s.round(&w3, &me, "30700", 30_650, &["--feed-log", &feed2_arg, "--jobs", "keep,watch,merge,net"]);
    assert!(out.contains("(one counterparty, signed by nobody)"), "and where `merge` is named: {out}");
    // By hand it is merged, marked, as it was.
    let merge = s.h.obj(&s.lib.dir, "script-KpfBiMerge", 30_050);
    let (_, out) = s.h.build(&a, &["position", "merge", "--position", &p10, "--with", &q5, "--script", &merge]);
    assert!(out.contains("one bilateral position of 2 legs (marked: of any markets)"), "{out}");
    // A stop of the first market that keeps nothing, kept in the folder: merged across markets all the same.
    let w4 = s.folder("w4", &[(&p10, LANDED), (&q5, LANDED)]);
    let m1 = kpf_protocol::error::to_hex(&position_of(&p10).legs[0].market);
    std::fs::write(format!("{w4}/exits.json"), json!({"format": "kpf-exits/1", "levels": [{"market": m1, "long": true, "stop": 960_000_000i64, "take": 0, "fee": 20_000_000, "coins": KAS, "stop_keep": 0, "take_keep": 0}]}).to_string()).unwrap();
    let out = s.round(&w4, &me, "30700", 30_650, &["--feed-log", &feed2_arg]);
    assert!(out.contains("(one counterparty, signed by nobody)") && !out.contains("are left as they are"), "a stop that keeps nothing, this tool's library: {out}");
    // Two positions of the second market: merged.
    let q3 = s.position_in(&m2, &a, &b, "3", "6");
    let w2 = s.folder("w2", &[(&q5, LANDED), (&q3, LANDED)]);
    let out = s.round(&w2, &me, "30700", 30_650, &["--feed-log", &feed2_arg]);
    assert!(out.contains("(one counterparty, signed by nobody)"), "{out}");
}

/// Review IR22-2: it funds itself from the one coin of the round's that landed late enough and is the smallest (the round's
/// record gives it to the command it runs), and waits, saying so once, where none
/// landed at or after the time its transaction shows: a position that carries a position cooldown asks a coin that
/// landed two max delays after it did.
#[test]
fn the_merge_funds_itself_from_one_late_coin() {
    let mut s = Story::new("mcoin");
    let (a, b) = (s.a.clone(), s.b.clone());
    let (p10, p4, p3) = (s.position(&a, &b, "10", "20"), s.position(&a, &b, "4", "8"), s.position(&a, &b, "3", "6"));
    let me = ["--keys", &a, "--key", &a];
    // Two positions fresh from their matches, a coin that landed before them: the builder shows the positions as the input.
    let w = s.folder("w1", &[(&p10, LANDED), (&p4, LANDED)]);
    let out = s.round(&w, &me, "30700", 30_000, &[]);
    assert!(out.contains("(one counterparty, signed by nobody)"), "{out}");
    let merged = s.h.obj(&format!("{w}/dry-run"), "bilateral-position", 31_000);
    let late = position_of(&merged).t.late_daa as u64;
    let need = 31_000 + 2 * late;
    // The merged position and a third, fresh from its match: a coin that landed a DAA short of the time is no funding.
    let w2 = s.folder("w2", &[(&merged, 31_000), (&p3, LANDED)]);
    let coin = |kas: u64, daa: u64, n: u64| -> Value { json!({ "txid": format!("{:064x}", 0x8f2_0000u64 + n), "index": 0, "amount": kas * KAS, "daa": daa }) };
    let early = {
        let p = s.h.p("coins-early.json");
        std::fs::write(&p, json!([coin(1_000, 30_000, 1), coin(5, need - 1, 2)]).to_string()).unwrap();
        p
    };
    let out = s.round_with(&w2, &me, &(need + 100).to_string(), &early, &[]);
    assert!(!out.contains("(one counterparty") && out.contains(&format!("merge: waits for a coin of the funder that landed at or after DAA {need}")), "{out}");
    // Said once for each time it waits for: the next round of the same loop process is another process here, so said again; the
    // coin that landed at the time funds it, alone, though a larger one is there.
    let late_coins = {
        let p = s.h.p("coins-late.json");
        std::fs::write(&p, json!([coin(1_000, 30_000, 3), coin(5, need, 4), coin(50, need + 50, 5)]).to_string()).unwrap();
        p
    };
    let out = s.round_with(&w2, &me, &(need + 100).to_string(), &late_coins, &[]);
    assert!(out.contains("(one counterparty, signed by nobody)"), "{out}");
    let ins = out.lines().filter(|l| l.starts_with("  in  ")).count();
    assert_eq!(ins, 4, "the two positions, the copy of the script and one coin: {out}");
    assert!(out.contains("merge: on the funder's coin") && out.contains("(5 KAS)"), "the 5 KAS coin, the smallest that landed in time: {out}");
}

/// The merge is the round's last duty and housekeeping, run against a node of a script (`node::set_test_wire`: no socket,
/// no node), the participant K in the middle of two positions (P against X, Q against Y; the job `sort`) and holding two
/// of one market against Z that merge. Since review IR22-2 the merge no longer waits for a quiet round: every send of
/// the round goes on a coin of its own or chained on the change of the one before. (1) The round where the sort sends
/// its out: the merge goes beside it, on the out's change (one coin of K's), spending none of what the out spends. (2)
/// The next round, a loop started again within the out's time: nothing is sent, the out kept and the merge's own last
/// merge, kept in the loop's state, not seen landed (`MERGE_WAIT`).
#[test]
fn the_merge_goes_beside_every_other_send_on_a_coin_of_its_own() {
    let mut s = Story::new("myield");
    let (k, x, y, z) = (s.a.clone(), s.b.clone(), s.h.key("y"), s.h.key("z"));
    let m2 = s.market2.clone();
    let p = s.position(&k, &x, "10", "20");
    let q = s.position(&y, &k, "20", "40");
    let (w1, w2) = (s.position_in(&m2, &k, &z, "3", "6"), s.position_in(&m2, &k, &z, "2", "5"));
    let late = position_of(&p).t.late_daa as u64;
    let (w, od) = (s.h.p("w"), s.h.p("od"));
    std::fs::create_dir_all(&w).unwrap();
    std::fs::create_dir_all(&od).unwrap();
    let (p, q, w1, w2) = (into(&w, &p, LANDED), into(&w, &q, LANDED), into(&w, &w1, LANDED), into(&w, &w2, LANDED));
    let (pf, qf, w1f, w2f) = (ObjFile::load(&p).unwrap(), ObjFile::load(&q).unwrap(), ObjFile::load(&w1).unwrap(), ObjFile::load(&w2).unwrap());
    let net = Network::Testnet10;
    let entry = |f: &str, daa: u64| -> (String, Value) {
        let o = ObjFile::load(f).unwrap();
        let a = p2sh_address(&o.redeem, net);
        (a.clone(), json!({"address": a, "outpoint": {"transactionId": o.op.transaction_id.to_string(), "index": o.op.index}, "utxoEntry": {"amount": o.amount, "blockDaaScore": daa, "covenantId": o.covenant_id.to_string()}}))
    };
    let mut table: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let put = |t: &mut BTreeMap<String, Vec<Value>>, f: &str, daa: u64| {
        let (a, v) = entry(f, daa);
        t.entry(a).or_default().push(v);
    };
    for f in [&p, &q, &w1, &w2] {
        put(&mut table, f, LANDED);
    }
    for f in std::fs::read_dir(&s.lib.dir).unwrap().map(|e| e.unwrap().path().display().to_string()) {
        if f.contains("-script-") {
            put(&mut table, &f, 30_050);
        }
    }
    let kk = kpf_cli::keys::party(&k, net).unwrap();
    let me = p2pk_address(&kk, net);
    let coin_op = |n: u64| TransactionOutpoint { transaction_id: TransactionId::from_bytes(from_hex(&format!("{:064x}", 0x0518_0000u64 + n)).unwrap().try_into().unwrap()), index: 0 };
    let coin = |n: u64, daa: u64| json!({"address": me, "outpoint": {"transactionId": coin_op(n).transaction_id.to_string(), "index": 0}, "utxoEntry": {"amount": 1_000 * KAS, "blockDaaScore": daa}});
    let mut first = table.clone();
    first.entry(me.clone()).or_default().push(coin(1, 30_000));
    let st = Rc::new(RefCell::new(Shared { daa: 31_350, outputs: first, ..Default::default() }));
    let feed = s.h.p("feed3.log");
    std::fs::write(&feed, feed_line(31_300, 10.0)).unwrap();
    let feed_arg = format!("{}={feed}", s.market);
    let args = |rounds: &str| -> Vec<String> { ["executor", "run", "--dir", &w, "--keys", &k, "--key", &k, "--scripts", &s.lib.dir, "--rounds", rounds, "--loop", "1", "--node", "ws://fake:1", "--submit", "--funder", &k, "--out-dir", &od, "--feed-log", &feed_arg, "--jobs", "keep,sort,merge,net"].iter().map(|v| v.to_string()).collect() };
    let spends = |t: &Transaction, op: &TransactionOutpoint| t.inputs.iter().any(|i| i.previous_outpoint == *op);
    let state_outs = || read(&format!("{w}/watch-state.json"))["outs"].as_array().cloned().unwrap_or_default();
    // (1) The round where the sort sends its out: the merge of the two positions of Z beside it, on the out's change.
    run_args(args("1"), st.clone()).unwrap();
    let sent = submitted(&st, "submitTransaction");
    assert_eq!(sent.len(), 2, "the out and the merge in one round");
    let (out1, merge) = (&sent[0], &sent[1]);
    assert!(spends(out1, &pf.op) && spends(out1, &qf.op) && spends(out1, &coin_op(1)), "the out of P and Q, on K's coin");
    assert!(spends(merge, &w1f.op) && spends(merge, &w2f.op) && !spends(merge, &pf.op) && !spends(merge, &coin_op(1)), "the merge of the two positions of Z, not on the out's coin");
    assert_eq!(merge.inputs.len(), 4, "the two positions, the copy of the script and one coin");
    assert!(merge.inputs.iter().any(|i| i.previous_outpoint.transaction_id == out1.id()), "chained on the out's change");
    assert!(!merge.inputs.iter().any(|i| out1.inputs.iter().any(|o| o.previous_outpoint == i.previous_outpoint)), "nothing the out spends");
    assert_eq!(state_outs().len(), 1, "the out kept until it lands");
    assert!(read(&format!("{w}/watch-state.json"))["merged"]["took"].as_array().is_some_and(|v| v.len() == 2), "the merge kept in the loop's state");
    // (2) The loop started again, within the out's time: the out kept, the merge's own not seen landed: nothing is sent.
    {
        let mut b = st.borrow_mut();
        b.daa = 31_300 + late;
        b.sent.clear();
    }
    run_args(args("1"), st.clone()).unwrap();
    assert!(submitted(&st, "submitTransaction").is_empty() && submitted(&st, "submitTransactionReplacement").is_empty(), "nothing sent while the out is kept and the merge waits to see its own land");
}

// ------------------------------------------------------------------------------------------- the node of a script

/// The node: a table of outputs by address, the transactions it says it holds waiting, and every request kept. It takes
/// every submission. Its DAA score is set by the test.
#[derive(Default)]
struct Shared {
    daa: u64,
    outputs: BTreeMap<String, Vec<Value>>,
    sent: Vec<Value>,
    busy: BTreeSet<String>,
}

struct FakeNode {
    st: Rc<RefCell<Shared>>,
    incoming: VecDeque<String>,
}

impl Wire for FakeNode {
    fn send(&mut self, text: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(text).unwrap();
        let mut st = self.st.borrow_mut();
        st.sent.push(v.clone());
        let p = match v["method"].as_str().unwrap() {
            "getBlockDagInfo" => json!({"network": "testnet-10", "virtualDaaScore": st.daa, "sink": format!("sink{}", st.daa)}),
            "getSinkBlueScore" => json!({"blueScore": st.daa}),
            "getUtxosByAddresses" => {
                let mut entries = vec![];
                for a in v["params"]["addresses"].as_array().unwrap() {
                    entries.extend(st.outputs.get(a.as_str().unwrap()).cloned().unwrap_or_default());
                }
                json!({ "entries": entries })
            }
            "getMempoolEntry" => {
                let id = v["params"]["transactionId"].as_str().unwrap_or("").to_string();
                let f = if st.busy.contains(&id) { json!({"id": v["id"], "method": v["method"], "params": {"mempoolEntry": {"fee": 1, "isOrphan": false}}}) } else { json!({"id": v["id"], "error": {"message": "transaction not found in the mempool"}}) };
                self.incoming.push_back(f.to_string());
                return Ok(());
            }
            "submitTransaction" | "submitTransactionReplacement" => {
                let t = kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap();
                json!({"transactionId": t.id().to_string()})
            }
            "subscribe" | "unsubscribe" => json!({"id": 1}),
            "getMempoolEntriesByAddresses" => json!({"entries": []}),
            "getFeeEstimate" => json!({"estimate": {"priorityBucket": {"feerate": 1.0, "estimatedSeconds": 0.9}, "normalBuckets": [{"feerate": 1.0, "estimatedSeconds": 1.0}], "lowBuckets": [{"feerate": 1.0, "estimatedSeconds": 1.0}]}}),
            "getUtxosByCovenantIds" => kpf_cli::node::fake::under(&st.outputs.values().flatten().cloned().collect::<Vec<_>>(), &v["params"]),
            "getVirtualChainFromBlock" => json!({"acceptedTransactionIds": [], "addedChainBlockHashes": []}),
            m => {
                self.incoming.push_back(json!({"id": v["id"], "error": {"message": format!("the test's node answers no {m}")}}).to_string());
                return Ok(());
            }
        };
        self.incoming.push_back(json!({"id": v["id"], "method": v["method"], "params": p}).to_string());
        Ok(())
    }

    fn recv(&mut self, _wait: Duration) -> Result<Option<String>, String> {
        Ok(self.incoming.pop_front())
    }
}

/// `kpf` run in this process against the node of `st`.
fn run_args(args: Vec<String>, st: Rc<RefCell<Shared>>) -> Result<(), String> {
    load_reset();
    let s = st.clone();
    set_test_wire(Some(Box::new(move |_| Ok(Box::new(FakeNode { st: s.clone(), incoming: VecDeque::new() }) as Box<dyn Wire>))));
    let r = kpf_cli::run(&args);
    set_test_wire(None);
    kpf_cli::node::WsTransport::forget();
    r
}

/// The transactions submitted to the node by `method`, in order.
fn submitted(st: &Rc<RefCell<Shared>>, method: &str) -> Vec<Transaction> {
    st.borrow().sent.iter().filter(|v| v["method"] == method).map(|v| kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap()).collect()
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
    genesis: String,
    registry: String,
    anchors: Vec<String>,
}
impl H {
    fn new(tag: &str) -> H {
        let dir = std::env::temp_dir().join(format!("kpf-mdefault-cli-{tag}-{}", std::process::id()));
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
    fn market(&mut self, tag: &str, feed_text: &str) -> String {
        let funder = self.p("funder.key.json");
        let committee = self.p("committee.json");
        if !std::path::Path::new(&committee).exists() {
            self.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee]);
        }
        let feed = self.p(&format!("feed{tag}.txt"));
        std::fs::write(&feed, feed_text).unwrap();
        let market = self.p(&format!("market{tag}.json"));
        self.ok(&["market", "create", "--committee", &committee, "--feed", &feed, "--out", &market]);
        market
    }
    fn lib(&mut self, funder: &str, anchors: usize) -> Lib {
        let n = anchors.to_string();
        let (dir, out) = self.build(funder, &["library", "create", "--form", "bilateral", "--anchors", &n]);
        assert!(out.contains("132 scripts") && out.contains("KpfBiOut"), "{out}");
        assert!(out.contains("3 more copies of KpfBiOut"), "library create writes three more copies of the out: {out}");
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        assert_eq!(anchors_files.len(), anchors);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0x8f1_0000u64 + self.n as u64);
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

const FEED2: &str = "kpf feed definition v1\nquantity: another example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
