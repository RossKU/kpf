//! Who made the object a person pays into (docs/GOAL-COVERAGE.md, "A stranger's object"): the genesis of its library and
//! of its registry, read before a person signs or pays on another's object. From files, with no node; every transaction
//! runs in the script engine.
//!
//! - `a_position_of_a_forged_registry_sold`: the sale the check stops. A seller writes a registry of its own: a sound
//!   position, the note that offers a side of it to C, and a second position that already names C's key at an entry of
//!   100 where the market is 10. C takes the side (with the check waived); anyone merges the two; C's whole margin is
//!   B's. With --lib and --registry the taking is refused, and without them too.
//! - `every_command_on_a_strangers_object`: each command by which a key that is no side of an object buys it, posts a bond
//!   on it or adds coins to it asks for both, takes the true ones, and refuses an object of another registry.
//! - `an_order_and_the_library_of_its_anchor`, `an_order_of_another_registry_does_not_match`,
//!   `the_loop_leaves_a_ticket_of_an_unknown_registry`, `a_taker_signing_last_reads_the_registry`.

#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::error::{from_hex, to_hex};
use kpf_protocol::kob::TokenState;
use kpf_protocol::token::TokenObj;
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;
const TOKEN_ID: [u8; 32] = [0x7c; 32];

/// The committee of the genesis file `genesis` with a member of 5,000 KAS: what an offer's taker checks the line of.
fn staked(h: &mut H, funder: &str, genesis: &str, committee: &str) -> String {
    let m = h.key("member0");
    let (d, _) = h.build(funder, &["member", "join", "--committee", committee, "--genesis", genesis, "--member", "0", "--amount", "5000", "--owner", &m]);
    h.obj(&d, "committee", 30_010)
}

fn one_183(h: &mut H, lib: &Lib, market: &str, a: &str, b: &str, funder: &str, k: usize) -> String {
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let (d, _) = h.build(a, &["order", "place", "--lib-unchecked", "--direction", "long", "--market", market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[2 * k], "--registry", &lib.registry, "--script", &place]);
    let long = h.obj(&d, "bilateral-order", 30_100);
    let place = h.obj(&d, "script-KpfOrderPlace", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--lib-unchecked", "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[2 * k + 1], "--registry", &lib.registry, "--script", &place]);
    let short = h.obj(&d, "bilateral-order", 30_200);
    let m = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let (d, _) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--script", &m, "--daa", "30500"]);
    h.obj(&d, "bilateral-position", 30_600)
}

fn tokens_file(h: &mut H, key_file: &str, amount: i64) -> String {
    let k = kpf_cli::keys::load(std::path::Path::new(key_file)).unwrap();
    h.n += 1;
    let s = TokenState::p2pk(amount, k.public, Hash::from_bytes([0; 32]));
    let mut b = [0u8; 32];
    b[..8].copy_from_slice(&(0x70c0_0000u64 + h.n as u64).to_le_bytes());
    let f = kpf_cli::files::ObjFile { op: TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }, amount: KAS, daa: Some(30_000), covenant_id: Hash::from_bytes(TOKEN_ID), redeem: s.redeem() };
    let p = h.p(&format!("tokens-{}.json", h.n));
    std::fs::write(&p, serde_json::to_string_pretty(&f.to_json(kpf_protocol::network::Network::Testnet10)).unwrap()).unwrap();
    p
}

fn token_of(f: &str) -> TokenObj {
    TokenObj::decode(&from_hex(read(f)["token"].as_str().unwrap()).unwrap()).unwrap()
}

fn either_of(f: &str) -> kpf_protocol::either::Either {
    use kpf_protocol::bilateral::BilateralObj;
    use kpf_protocol::either::EitherObj;
    let BilateralObj::Either(EitherObj::Position(p)) = BilateralObj::decode(&from_hex(read(f)["bilateral"].as_str().unwrap()).unwrap()).unwrap() else { panic!("a position of a side behind") };
    p
}

struct W {
    h: H,
    funder: String,
    a: String,
    b: String,
    c: String,
    lib: Lib,
    m1: String,
    m2: String,
}

impl W {
    fn new(tag: &str, anchors: usize) -> W {
        let mut h = H::new(tag);
        let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
        let m1 = h.market("market.json", "feed.txt", FEED);
        let m2 = h.market("market2.json", "feed2.txt", &FEED.replace("example underlying", "a second underlying"));
        let lib = h.lib(&funder, anchors, &[]);
        W { h, funder, a, b, c, lib, m1, m2 }
    }
    fn s(&self, name: &str) -> String {
        self.h.obj(&self.lib.dir, &format!("script-{name}"), 30_050)
    }
    /// `key sign` of the file `tx` by `key`: whether it signed, what it said and why not.
    fn sign(&self, tx: &str, key: &str, od: &str, more: &[&str]) -> (bool, String, String) {
        let mut v = vec!["key", "sign", "--tx", tx, "--lib", &self.lib.genesis, "--key", key, "--inputs-unchecked", "--out-dir", od];
        v.extend_from_slice(more);
        self.h.run(&v)
    }
    /// A command of `who`'s written partly signed in the file `name`.
    fn partial(&mut self, who: &str, name: &str, args: &[&str]) -> (String, String) {
        let f = self.h.p(name);
        let fund = self.h.funding_at(1_000, 31_500);
        let od = self.h.p(&format!("{name}-out"));
        let mut v = args.to_vec();
        v.extend(["--funder", who, "--key", who, "--funding", &fund, "--partial", &f, "--out-dir", &od]);
        let out = self.h.ok(&v);
        let text = std::fs::read_to_string(&f).unwrap();
        for k in [&self.a, &self.b, &self.c, &self.funder] {
            assert!(!text.contains(&secret(k)), "a file passed on holds no key");
        }
        (f, out)
    }
    /// A behind its reserve of 300 KAS, B in the position with 40 KAS a position: one position a line of `legs` (the
    /// market, A's way, the units, the price, more flags of both orders), and A's reserve after them.
    fn facing(&mut self, legs: &[(&str, &str, &str, &str, &[&str])]) -> (Vec<String>, String) {
        let (a, b, funder) = (self.a.clone(), self.b.clone(), self.funder.clone());
        let open = self.s("KpfResOpenBilateral");
        let (d, _) = self.h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &self.m1, "--held", "300", "--lib", &self.lib.genesis, "--anchor", &self.lib.anchors[0], "--registry", &self.lib.registry, "--script", &open]);
        let mut r = self.h.obj(&d, "either-reserve", 30_100);
        let takes = self.h.objs(&self.lib.dir, "script-KpfResTakeLeg", 30_050);
        let (place, mat) = (self.s("KpfOrderPlace"), self.s("KpfOrderMatchBehind"));
        let mut pos = vec![];
        for (k, (market, way_a, units, price, more)) in legs.iter().enumerate() {
            let way_b = if *way_a == "long" { "short" } else { "long" };
            let mut v = vec!["order", "place", "--lib-unchecked", "--reserve", &r, "--direction", way_a, "--market", market, "--units", units, "--price", price, "--anchor", &self.lib.anchors[1 + 2 * k], "--registry", &self.lib.registry, "--script", &place];
            v.extend_from_slice(more);
            let (d, _) = self.h.build(&a, &v);
            let oa = self.h.obj(&d, "either-order", 30_200);
            let mut v = vec!["order", "place", "--takes-behind", "--margin", "40", "--direction", way_b, "--market", market, "--units", units, "--price", price, "--anchor", &self.lib.anchors[2 + 2 * k], "--registry", &self.lib.registry, "--lib", &self.lib.genesis, "--script", &place];
            v.extend_from_slice(more);
            let (d, _) = self.h.build(&b, &v);
            let ob = self.h.obj(&d, "either-order", 30_200);
            let (l, sh) = if *way_a == "long" { (oa, ob) } else { (ob, oa) };
            let (d, _) = self.h.build(&funder, &["order", "match", "--long", &l, "--short", &sh, "--reserve", &r, "--take", &takes[0], "--script", &mat, "--daa", "30900"]);
            r = self.h.obj(&d, "either-reserve", 30_300 + k as u64);
            pos.push(self.h.obj(&d, "either-position", 30_300 + k as u64));
        }
        (pos, r)
    }
}

#[allow(dead_code)]
/// A behind its reserve long 10 at 10 against B behind its own: the position and A's reserve after the match.
fn both_behind(w: &mut W) -> (String, String) {
    let (a, b, funder, m1) = (w.a.clone(), w.b.clone(), w.funder.clone(), w.m1.clone());
    let (open, place, mat) = (w.s("KpfResOpenBilateral"), w.s("KpfOrderPlace"), w.s("KpfOrderMatchBehind"));
    let (l, h) = (Lib { dir: w.lib.dir.clone(), genesis: w.lib.genesis.clone(), registry: w.lib.registry.clone(), anchors: w.lib.anchors.clone() }, &mut w.h);
    let (mut rs, mut orders) = (vec![], vec![]);
    for (k, (who, way)) in [(&a, "long"), (&b, "short")].into_iter().enumerate() {
        let (d, _) = h.build(who, &["reserve", "open", "--form", "bilateral", "--market", &m1, "--held", "300", "--lib", &l.genesis, "--anchor", &l.anchors[2 * k], "--registry", &l.registry, "--script", &open]);
        rs.push(h.obj(&d, "either-reserve", 30_100));
        let (d, _) = h.build(who, &["order", "place", "--lib-unchecked", "--reserve", &rs[k], "--direction", way, "--market", &m1, "--units", "10", "--price", "10", "--anchor", &l.anchors[2 * k + 1], "--registry", &l.registry, "--script", &place]);
        orders.push(h.obj(&d, "either-order", 30_200));
    }
    let takes = h.objs(&l.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &orders[0], "--short", &orders[1], "--reserve", &rs[0], "--reserve", &rs[1], "--take", &takes[0], "--take", &takes[1], "--script", &mat]);
    let after = h.objs(&d, "either-reserve", 30_300);
    let ra = after.iter().find(|r| read(r)["sid"] == read(&rs[0])["sid"]).expect("A's reserve").clone();
    (h.obj(&d, "either-position", 30_300), ra)
}


use kpf_protocol::bilateral::{Bilateral, BilateralObj};

fn obj(f: &str) -> BilateralObj {
    BilateralObj::decode(&from_hex(read(f)["bilateral"].as_str().unwrap()).unwrap()).unwrap()
}

/// A registry a seller writes itself: one transaction whose outputs are the objects given, each with its coins, under one
/// covenant id born there. The files of its outputs, as the tool writes one (`like`, a file of the same library).
fn forged(w: &W, like: &str, name: &str, objs: &[(BilateralObj, u64)]) -> Vec<String> {
    use kaspa_consensus_core::tx::{CovenantBinding, Transaction, TransactionInput, TransactionOutput};
    let lib: [u8; 32] = from_hex(read(like)["library"].as_str().unwrap()).unwrap().try_into().unwrap();
    let mut outs: Vec<TransactionOutput> = objs.iter().map(|(o, v)| TransactionOutput { value: *v, script_public_key: kpf_protocol::thin_build::hash_spk(&lib, &o.hash()), covenant: None }).collect();
    let coin = TransactionOutpoint { transaction_id: TransactionId::from_bytes([0xf0; 32]), index: 0 };
    let id = kaspa_consensus_core::hashing::covenant_id::covenant_id(coin, outs.iter().enumerate().map(|(i, o)| (i as u32, o)));
    for o in &mut outs {
        o.covenant = Some(CovenantBinding { authorizing_input: 0, covenant_id: id });
    }
    let tx = Transaction::new(kpf_protocol::tx::TX_VERSION, vec![TransactionInput::new_with_compute_budget(coin, vec![], 0, 0)], outs, 0, kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE, 0, vec![]);
    objs.iter()
        .enumerate()
        .map(|(i, (o, v))| {
            let mut f = read(like);
            f["bilateral"] = json!(to_hex(&o.encode()));
            f["redeem"] = json!(to_hex(&kpf_protocol::thin_artifacts::kit().object(&lib, &o.hash())));
            f["kind"] = json!(o.kind());
            f["amount"] = json!(v);
            f["covenantId"] = json!(id.to_string());
            f["outpoint"] = json!({ "txid": tx.id().to_string(), "index": i });
            f["daa"] = json!(30_600);
            for k in ["state", "address", "template"] {
                f.as_object_mut().unwrap().remove(k);
            }
            let p = w.h.p(&format!("{name}-{i}.json"));
            std::fs::write(&p, f.to_string()).unwrap();
            p
        })
        .collect()
}

/// The object of the file `f` as it would stand under a registry of another's making.
fn moved(w: &W, f: &str, name: &str) -> String {
    let mut v = read(f);
    v["covenantId"] = json!("9d".repeat(32));
    let p = w.h.p(&format!("moved-{name}.json"));
    std::fs::write(&p, v.to_string()).unwrap();
    p
}

fn l(w: &W) -> Lib {
    Lib { dir: w.lib.dir.clone(), genesis: w.lib.genesis.clone(), registry: w.lib.registry.clone(), anchors: w.lib.anchors.clone() }
}

fn committee(w: &mut W) -> String {
    let (funder, genesis) = (w.funder.clone(), w.h.p("committee.json"));
    // (The market's committee was made by `H::market`; its object is the first of its transaction.)
    let c = std::fs::read_dir(&w.h.dir).unwrap().flatten().filter_map(|d| std::fs::read_dir(d.path().join("dry-run")).ok()).flat_map(|r| r.flatten()).map(|f| f.path().display().to_string()).find(|p| p.ends_with("-committee.json")).expect("the committee's object");
    let dir = std::path::Path::new(&c).parent().unwrap().display().to_string();
    let c = w.h.obj(&dir, "committee", 30_000);
    staked(&mut w.h, &funder, &genesis, &c)
}

#[test]
fn a_position_of_a_forged_registry_sold() {
    let mut w = W::new("origin-sale", 4);
    let (a, b, c, funder, m1) = (w.a.clone(), w.b.clone(), w.c.clone(), w.funder.clone(), w.m1.clone());
    let lib = l(&w);
    let pos = one_183(&mut w.h, &lib, &m1, &a, &b, &funder, 0);
    let staked = committee(&mut w);
    let BilateralObj::Position(sound) = obj(&pos) else { panic!("a position") };
    let mut trap: Bilateral = Bilateral { a_key: public(&c), ..sound.clone() };
    trap.legs[0].entry = 100 * KAS as i64;
    (trap.a_margin, trap.b_margin) = (KAS as i64 / 5, KAS as i64 / 5);
    let note = sound.offered(1, 3 * KAS as i64, 0, public(&c), 90_000).unwrap();
    let f = forged(&w, &pos, "seller", &[(BilateralObj::Position(sound.clone()), sound.pot() as u64), (BilateralObj::Position(trap.clone()), trap.pot() as u64), (BilateralObj::Offer(note), KAS)]);
    let s = w.s("KpfOfferTakeBilateral");
    let take = ["offer", "take", "--offer", &f[2], "--position", &f[0], "--committee", &staked, "--price", "10", "--script", &s];
    let more = |x: &[&str]| -> Vec<String> { take.iter().chain(x).map(|s| s.to_string()).collect() };
    let args = |v: &Vec<String>| -> Vec<String> { v.clone() };
    // The check: neither is taken for granted, and the seller's registry is not the one the buyer read.
    for (x, want) in [(vec![], "give --lib GENESIS-tx.json"), (vec!["--lib", &w.lib.genesis], "give --registry REGISTRY-tx.json"), (vec!["--lib", &w.lib.genesis, "--registry", &w.lib.registry], "not of the registry --registry begins")] {
        let v = args(&more(&x));
        let err = w.h.refused(&c, &v.iter().map(String::as_str).collect::<Vec<_>>());
        assert!(err.contains(want), "{want}: {err}");
    }
    // What it stops, the check waived: C pays, and the trap closes on it with nobody's signature.
    let v = more(&["--lib-unchecked", "--registry-unchecked"]);
    let (d, out) = w.h.build(&c, &v.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(out.contains("a second object that names your key beside it"), "{out}");
    trapped(&mut w, &d, &f[1]);
    // The same by a hand-over C signs first.
    let s = w.s("KpfBiHandOver");
    let hand = ["position", "hand-over", "--position", &f[0], "--side", "a", "--to", &c, "--price", "3", "--script", &s];
    let p = w.h.p("not-written.json");
    let mut v = hand.to_vec();
    let (genesis, reg) = (w.lib.genesis.clone(), w.lib.registry.clone());
    v.extend(["--partial", &p, "--key", &c, "--lib", &genesis, "--registry", &reg]);
    let err = w.h.refused(&c, &v);
    assert!(err.contains("not of the registry --registry begins") && !std::path::Path::new(&p).exists(), "{err}");
    // (Decision 434: the committee and the market's price are asked of the newcomer, --price being the leaver's pay.)
    let mut v = hand.to_vec();
    v.extend(["--lib-unchecked", "--registry-unchecked", "--partial", &p, "--key", &c]);
    let err = w.h.refused(&c, &v);
    assert!(err.contains("committee") && !std::path::Path::new(&p).exists(), "{err}");
    v.extend(["--committee", &staked]);
    let err = w.h.refused(&c, &v);
    assert!(err.contains("give --mark KAS"), "{err}");
    v.extend(["--mark", "4"]);
    let err = w.h.refused(&c, &v);
    assert!(err.contains("the side stands below its maintenance"), "{err}");
    let mut v = hand.to_vec();
    v.extend(["--lib-unchecked", "--registry-unchecked", "--committee", &staked, "--mark", "10"]);
    let (file, _) = w.partial(&c, "hand.json", &v);
    let od = w.h.p("hand-out");
    let (ok, _, err) = w.sign(&file, &a, &od, &["--price", "3"]);
    assert!(ok, "{err}");
    trapped(&mut w, &format!("{od}/dry-run"), &f[1]);
}

/// The position C bought (in the dry run `d`) merged by a stranger with the seller's second one: at the market's 10 C is
/// due nothing of the 20 KAS it paid margin for.
fn trapped(w: &mut W, d: &str, trap: &str) {
    let bought = w.h.obj(d, "bilateral-position", 31_000);
    let BilateralObj::Position(x) = obj(&bought) else { panic!("a position") };
    assert_eq!((x.a_key, kpf_protocol::bilateral::due_at_t(&x, 1, &[10 * KAS as i64], 31_200)), (public(&w.c), 20 * KAS as i64), "sound as it was bought");
    let s = w.s("KpfBiMerge");
    let (stranger, od) = (w.h.key(&format!("stranger{}", w.h.n)), w.h.p(&format!("merged{}", w.h.n)));
    let fund = w.h.funding_at(1_000, 31_100);
    w.h.ok(&["position", "merge", "--position", &bought, "--with", trap, "--script", &s, "--funder", &stranger, "--funding", &fund, "--out-dir", &od]);
    let BilateralObj::Position(y) = obj(&w.h.obj(&format!("{od}/dry-run"), "bilateral-position", 31_200)) else { panic!("a position") };
    let at = vec![10 * KAS as i64; y.legs.len()];
    assert_eq!((y.a_key, y.legs.len(), kpf_protocol::bilateral::due_at_t(&y, 1, &at, 31_300)), (public(&w.c), 2, 0), "C's margin is B's");
}

/// Runs `args` by the stranger `who`: refused with no word of the library, then of the registry; refused of `other`, the
/// same command on an object of another registry; taken with both.
fn asks_both(w: &mut W, who: &str, what: &str, args: &[&str], other: &[&str]) -> String {
    let (g, r) = (w.lib.genesis.clone(), w.lib.registry.clone());
    let err = w.h.refused(who, args);
    assert!(err.contains("give --lib GENESIS-tx.json"), "{what}: {err}");
    let err = w.h.refused(who, &[args, &["--lib", &g]].concat());
    assert!(err.contains("give --registry REGISTRY-tx.json"), "{what}: {err}");
    let err = w.h.refused(who, &[other, &["--lib", &g, "--registry", &r]].concat());
    assert!(err.contains("not of the registry --registry begins"), "{what}: {err}");
    w.h.build(who, &[args, &["--lib", &g, "--registry", &r]].concat()).0
}

#[test]
fn every_command_on_a_strangers_object() {
    let mut w = W::new("origin-all", 8);
    let (a, b, c, funder, m1) = (w.a.clone(), w.b.clone(), w.c.clone(), w.funder.clone(), w.m1.clone());
    let lib = l(&w);
    let pos = one_183(&mut w.h, &lib, &m1, &a, &b, &funder, 3);
    let staked = committee(&mut w);
    let (epos, facing) = {
        let v = w.facing(&[(&m1, "long", "10", "10", &[])]);
        (v.0[0].clone(), v.1)
    };
    let (mpos, mepos) = (moved(&w, &pos, "pos"), moved(&w, &epos, "epos"));
    let place = w.s("KpfOfferPlaceBilateral");
    // Coins added: 183 and 249.
    let s = w.s("KpfBiDeposit");
    let dep = |p: &str, s: &str| -> Vec<String> { ["position", "deposit", "--position", p, "--side", "b", "--amount", "1", "--script", s].iter().map(|x| x.to_string()).collect() };
    fn v(x: &[String]) -> Vec<&str> {
        x.iter().map(String::as_str).collect()
    }
    asks_both(&mut w, &c, "deposit 183", &v(&dep(&pos, &s)), &v(&dep(&mpos, &s)));
    // (Its own side too: a key at a side's place proves nothing of the file, review A24F-7.)
    asks_both(&mut w, &a, "deposit 183 by its own side", &v(&dep(&pos, &s)), &v(&dep(&mpos, &s)));
    let s = w.s("KpfBiDepositBehind");
    asks_both(&mut w, &c, "deposit 249", &v(&dep(&epos, &s)), &v(&dep(&mepos, &s)));
    // A side of a 249 position bought.
    let (d, _) = w.h.build(&b, &["offer", "place", "--position", &epos, "--side", "b", "--price", "2", "--daa", "31400", "--anchor", &lib.anchors[4], "--registry", &lib.registry, "--script", &place]);
    let note = w.h.obj(&d, "offered-side", 31_400);
    let mnote = moved(&w, &note, "enote");
    let s = w.s("KpfOfferTakeBilateral");
    let take = |n: &str, p: &str| -> Vec<String> { ["offer", "take", "--offer", n, "--position", p, "--daa", "31500", "--script", &s, "--committee", &staked, "--price", "10", "--facing", &facing].iter().map(|x| x.to_string()).collect() };
    asks_both(&mut w, &c, "offer take 249", &v(&take(&note, &epos)), &v(&take(&mnote, &mepos)));
    // A ticket executed, 183 and 249: the stranger posts the bond.
    for (p, mp, script, side, stop, at) in [(&pos, &mpos, "KpfBiState", "a", "9", "8.9"), (&epos, &mepos, "KpfBiStateBehind", "b", "11", "11.1")] {
        let (d, _) = w.h.build(if side == "a" { &a } else { &b }, &["position", "exit", "--position", p, "--side", side, "--stop", stop, "--anchor", &lib.anchors[5], "--registry", &lib.registry, "--script", &place, "--daa", "30900"]);
        let t = w.h.obj(&d, "offered-side", 30_900);
        let mt = moved(&w, &t, side);
        let s = w.s(script);
        let run = |t: &str, p: &str| -> Vec<String> { ["position", "exit", "--execute", "--ticket", t, "--position", p, "--price", at, "--t0", "31000", "--script", &s].iter().map(|x| x.to_string()).collect() };
        asks_both(&mut w, &c, script, &v(&run(&t, p)), &v(&run(&mt, mp)));
    }
    // A statement disputed, and one that stands again frozen: the stranger posts a bond.
    let s = w.s("KpfBiState");
    let (d, _) = w.h.build(&a, &["position", "close", "--position", &pos, "--side", "a", "--price", "10", "--t0", "31000", "--force", "--script", &s]);
    let st = w.h.obj(&d, "bilateral-statement", 31_010);
    let mst = moved(&w, &st, "st");
    let s = w.s("KpfStmtDisputePoint");
    let dis = |f: &str| -> Vec<String> { ["statement", "dispute", "--statement", f, "--point", "0", "--script", &s].iter().map(|x| x.to_string()).collect() };
    asks_both(&mut w, &c, "dispute 183", &v(&dis(&st)), &v(&dis(&mst)));
    // (One that stands again with a price answered: any other is disputed, not frozen.)
    let BilateralObj::Statement { on, st: x, said } = obj(&st) else { panic!("a statement") };
    let o = BilateralObj::Statement { on, st: x.marked(2), said };
    let mut f = read(&st);
    let lid: [u8; 32] = from_hex(f["library"].as_str().unwrap()).unwrap().try_into().unwrap();
    f["bilateral"] = json!(to_hex(&o.encode()));
    f["redeem"] = json!(to_hex(&kpf_protocol::thin_artifacts::kit().object(&lid, &o.hash())));
    let again = w.h.p("again.json");
    std::fs::write(&again, f.to_string()).unwrap();
    let magain = moved(&w, &again, "again");
    let s = w.s("KpfStmtHold");
    let fr = |f: &str| -> Vec<String> { ["statement", "freeze", "--statement", f, "--script", &s].iter().map(|x| x.to_string()).collect() };
    asks_both(&mut w, &c, "freeze", &v(&fr(&again)), &v(&fr(&magain)));
    let s = w.s("KpfBiStateBehind");
    let (d, _) = w.h.build(&b, &["position", "close", "--position", &epos, "--side", "b", "--price", "10", "--t0", "31000", "--script", &s]);
    let st = w.h.obj(&d, "either-statement", 31_010);
    let mst = moved(&w, &st, "est");
    let s = w.s("KpfStmtDisputePoint");
    let dis = |f: &str| -> Vec<String> { ["statement", "dispute", "--statement", f, "--point", "0", "--script", &s].iter().map(|x| x.to_string()).collect() };
    asks_both(&mut w, &c, "dispute 249", &v(&dis(&st)), &v(&dis(&mst)));
    // Tokens: coins added, a dispute and a ticket.
    let mine = tokens_file(&mut w.h, &a, 150);
    let s = w.s("KpfBiDepositToken");
    let (d, _) = w.h.build(&funder, &["position", "deposit-token", "--position", &pos, "--tokens", &mine, "--amount", "100", "--cap", "0.5", "--haircut", "3000", "--depth", "1000", "--key", &a, "--key", &b, "--script", &s]);
    let tp = w.h.obj(&d, "token-position", 30_700);
    let mtp = moved(&w, &tp, "tp");
    let s = w.s("KpfBiDeposit");
    asks_both(&mut w, &c, "deposit token", &v(&dep(&tp, &s)), &v(&dep(&mtp, &s)));
    let s = w.s("KpfBiStateToken");
    let (d, _) = w.h.build(&a, &["position", "close", "--position", &tp, "--side", "a", "--price", "10", "--token-price", "0.5", "--t0", "31000", "--script", &s]);
    let st = w.h.obj(&d, "token-statement", 31_010);
    let mst = moved(&w, &st, "tst");
    asks_both(&mut w, &c, "dispute token", &v(&dis(&st)), &v(&dis(&mst)));
    let (d, _) = w.h.build(&a, &["position", "exit", "--position", &tp, "--side", "a", "--stop", "9", "--anchor", &lib.anchors[5], "--registry", &lib.registry, "--script", &place, "--daa", "30900"]);
    let t = w.h.obj(&d, "offered-side", 30_900);
    let mt = moved(&w, &t, "tt");
    let run = |t: &str, p: &str| -> Vec<String> { ["position", "exit", "--execute", "--ticket", t, "--position", p, "--price", "8.9", "--token-price", "0.5", "--t0", "31000", "--script", &s].iter().map(|x| x.to_string()).collect() };
    asks_both(&mut w, &c, "ticket token", &v(&run(&t, &tp)), &v(&run(&mt, &mtp)));
}

/// An order's margin goes into a library: the one its anchor's file names is taken only where the user says it knows it.
#[test]
fn an_order_and_the_library_of_its_anchor() {
    let mut w = W::new("origin-order", 2);
    let (a, m1, lib) = (w.a.clone(), w.m1.clone(), l(&w));
    let s = w.s("KpfOrderPlace");
    let args = ["order", "place", "--direction", "long", "--market", &m1, "--units", "10", "--price", "10", "--margin", "20", "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s];
    let err = w.h.refused(&a, &args);
    assert!(err.contains("nobody read its genesis"), "{err}");
    let (_, out) = w.h.build(&a, &[&args[..], &["--lib-unchecked"]].concat());
    assert!(out.contains("was NOT checked (--lib-unchecked)"), "{out}");
    w.h.build(&a, &[&args[..], &["--lib", &lib.genesis]].concat());
    let dir = folder(&w.h, "empty", &[]);
    let err = w.h.refused(&a, &["buy", "--dir", &dir, "--market", &m1, "--units", "10", "--price", "10", "--margin", "20", "--daa", "30500", "--anchor", &lib.anchors[0], "--registry", &lib.registry]);
    assert!(err.contains("nobody read its genesis"), "{err}");
}

/// Two orders of two registries: no script matches them, so one's own order meets only those of the registry it checked.
#[test]
fn an_order_of_another_registry_does_not_match() {
    let mut w = W::new("origin-match", 2);
    let (a, b, funder, m1, lib) = (w.a.clone(), w.b.clone(), w.funder.clone(), w.m1.clone(), l(&w));
    let s = w.s("KpfOrderPlace");
    let mut o = vec![];
    for (k, (who, way)) in [(&a, "long"), (&b, "short")].into_iter().enumerate() {
        let (d, _) = w.h.build(who, &["order", "place", "--lib", &lib.genesis, "--direction", way, "--market", &m1, "--units", "10", "--price", "10", "--margin", "20", "--anchor", &lib.anchors[k], "--registry", &lib.registry, "--script", &s]);
        o.push(w.h.obj(&d, "bilateral-order", 30_100));
    }
    let m = w.s("KpfOrderMatch");
    let theirs = moved(&w, &o[1], "order");
    w.h.build(&funder, &["order", "match", "--long", &o[0], "--short", &o[1], "--script", &m, "--daa", "30500"]);
    let fund = w.h.funding_at(1_000, 30_400);
    let (ok, _, err) = w.h.run(&["order", "match", "--long", &o[0], "--short", &theirs, "--script", &m, "--daa", "30500", "--funder", &funder, "--funding", &fund, "--out-dir", &w.h.p("no-match")]);
    assert!(!ok, "matched across two registries: {err}");
}

/// An Executor's loop stakes a bond on another's ticket only under a registry it was given or holds a position of its own in.
#[test]
fn the_loop_leaves_a_ticket_of_an_unknown_registry() {
    let mut w = W::new("origin-loop", 4);
    let (a, b, c, funder, m1, lib) = (w.a.clone(), w.b.clone(), w.c.clone(), w.funder.clone(), w.m1.clone(), l(&w));
    let pos = one_183(&mut w.h, &lib, &m1, &a, &b, &funder, 0);
    let place = w.s("KpfOfferPlaceBilateral");
    let (d, _) = w.h.build(&a, &["position", "exit", "--position", &pos, "--side", "a", "--stop", "9", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--script", &place, "--daa", "30900"]);
    let t = w.h.obj(&d, "offered-side", 30_900);
    let feed = format!("{m1}={}", log(&w.h, "f.log", &[(31_000, "8.8")]));
    let (mp, mt) = (moved(&w, &pos, "p"), moved(&w, &t, "t"));
    for (name, p, t, more, sent) in [("unknown", &pos, &t, vec![], false), ("known", &pos, &t, vec!["--registry", lib.registry.as_str()], true), ("forged", &mp, &mt, vec!["--registry", lib.registry.as_str()], false)] {
        let dir = folder(&w.h, name, &[p, t]);
        let mut v = vec!["--key", c.as_str(), "--feed-log", &feed];
        v.extend(more);
        let (ok, out, err) = looped(&mut w.h, &lib.dir, &funder, &c, &dir, 31_030, &v);
        assert!(ok, "{name}: {err}\n{out}");
        assert_eq!(!written(&dir, "bilateral-statement").is_empty(), sent, "{name}: {out}");
        assert!(sent || out.contains("is left: its registry is neither"), "{name}: {out}");
    }
}

/// The leaver writes the file and the newcomer signs last: it pays, so it reads the registry, and says the most it pays.
#[test]
fn a_taker_signing_last_reads_the_registry() {
    let mut w = W::new("origin-last", 4);
    let (a, b, c, funder, m1, lib) = (w.a.clone(), w.b.clone(), w.c.clone(), w.funder.clone(), w.m1.clone(), l(&w));
    let pos = one_183(&mut w.h, &lib, &m1, &a, &b, &funder, 0);
    let staked = committee(&mut w);
    let s = w.s("KpfBiHandOver");
    let f = w.h.p("last.json");
    let fund = w.h.funding_at(1_000, 31_000);
    let od = w.h.p("last-out");
    w.h.ok(&["position", "hand-over", "--position", &pos, "--side", "a", "--to", &c, "--price", "3", "--script", &s, "--funder", &c, "--key", &a, "--funding", &fund, "--partial", &f, "--out-dir", &od]);
    let (ok, _, err) = w.sign(&f, &c, &od, &["--spend", "2"]);
    assert!(!ok && err.contains("above --spend 2 KAS"), "{err}");
    let (ok, _, err) = w.sign(&f, &c, &od, &["--spend", "4"]);
    assert!(!ok && err.contains("give --registry REGISTRY-tx.json"), "{err}");
    // (And what a buyer by its own command is asked: decision 452 of docs/DESIGN-STAKE-CAP.md, review A24I-2.)
    let (ok, _, err) = w.sign(&f, &c, &od, &["--spend", "4", "--registry", &lib.registry]);
    assert!(!ok && err.contains("that a leg names is not given (--committee FILE"), "{err}");
    let (ok, _, err) = w.sign(&f, &c, &od, &["--spend", "4", "--registry", &lib.registry, "--committee", &staked]);
    assert!(!ok && err.contains("give --mark KAS"), "{err}");
    let (ok, _, err) = w.sign(&f, &c, &od, &["--spend", "4", "--registry", &lib.registry, "--committee", &staked, "--mark", "1"]);
    assert!(!ok && err.contains("stands below its maintenance"), "{err}");
    let (ok, out, err) = w.sign(&f, &c, &od, &["--spend", "4", "--registry", &lib.registry, "--committee", &staked, "--mark", "10"]);
    assert!(ok && out.contains("YOU TAKE THE SIDE"), "{err}\n{out}");
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64
}

/// A feed's log: one line a (tick, price), read now.
fn log(h: &H, name: &str, lines: &[(i64, &str)]) -> String {
    let p = h.p(name);
    let t = now_ms();
    std::fs::write(&p, lines.iter().map(|(k, x)| format!("{}\n", json!({"tick": k, "t": t, "p": x.parse::<f64>().unwrap()}))).collect::<String>()).unwrap();
    p
}

/// A folder of the loop holding copies of `files`.
fn folder(h: &H, name: &str, files: &[&str]) -> String {
    let d = h.p(name);
    std::fs::create_dir_all(&d).unwrap();
    for (i, f) in files.iter().enumerate() {
        std::fs::copy(f, format!("{d}/{i:02}-{}", std::path::Path::new(f).file_name().unwrap().to_string_lossy())).unwrap();
    }
    d
}

/// One round of the loop of the key `key` over `dir` at `daa`: no transaction of it is refused by the engine.
fn looped(h: &mut H, scripts: &str, funder: &str, key: &str, dir: &str, daa: i64, more: &[&str]) -> (bool, String, String) {
    let coins = h.funding_at(1_000, daa as u64 - 10);
    let d = daa.to_string();
    let mut args: Vec<&str> = vec!["executor", "run", "--dir", dir, "--keys", key, "--scripts", scripts, "--daa", &d, "--rounds", "1", "--funder", funder, "--funding", &coins, "--out-dir", dir];
    args.extend_from_slice(more);
    let (ok, out, err) = h.run(&args);
    assert!(!out.contains("FAILED:") && !out.contains("verification failed"), "a transaction of the loop was refused by the engine:\n{out}");
    (ok, out, err)
}

/// The files the loop wrote in its dry run whose names end with `kind`.
fn written(dir: &str, kind: &str) -> Vec<String> {
    let want = format!("-{}.json", kind.replace(' ', "-"));
    let mut v: Vec<String> = std::fs::read_dir(format!("{dir}/dry-run")).into_iter().flatten().flatten().map(|e| e.path().display().to_string()).filter(|p| p.ends_with(&want)).collect();
    v.sort();
    v
}

fn public(key_file: &str) -> [u8; 32] {
    kpf_cli::keys::load(std::path::Path::new(key_file)).unwrap().public
}

/// The secret of a key file, as hex: what no file passed on may hold.
fn secret(key_file: &str) -> String {
    read(key_file)["secretKey"].as_str().expect("a key file's secretKey").to_string()
}

/// What the transaction of the dry run `dir` pays the key of `key_file` in plain outputs.
fn paid(dir: &str, key_file: &str) -> u64 {
    let tx = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("a transaction").display().to_string();
    let v = read(&tx);
    let k = to_hex(&public(key_file));
    v["transaction"]["outputs"].as_array().expect("outputs").iter().filter(|o| o["scriptPublicKey"].as_str().is_some_and(|s| s.contains(&k))).map(|o| o["value"].as_u64().unwrap()).sum()
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

/// The file `like` with the token object `o` in place of its own (its script, its state).
fn write_token(like: &Value, o: &TokenObj, path: &str) {
    let mut v = like.clone();
    let lib: [u8; 32] = from_hex(v["library"].as_str().unwrap()).unwrap().try_into().unwrap();
    v["token"] = json!(to_hex(&o.encode()));
    v["redeem"] = json!(to_hex(&kpf_protocol::thin_artifacts::kit().object(&lib, &o.hash())));
    v["state"] = json!(format!("{o:?}"));
    std::fs::write(path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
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
        let dir = std::env::temp_dir().join(format!("kpf-{tag}-{}", std::process::id()));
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
    fn refused(&mut self, funder: &str, args: &[&str]) -> String {
        let fund = self.funding_at(100_000, 0);
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund]);
        let (ok, out, err) = self.run(&a);
        assert!(!ok, "kpf {a:?} should have failed:\n{out}");
        err
    }
    fn key(&self, name: &str) -> String {
        let path = self.p(&format!("{name}.key.json"));
        self.ok(&["key", "create", "--out", &path]);
        path
    }
    fn market(&mut self, out: &str, feed_name: &str, def: &str) -> String {
        let funder = self.p("funder.key.json");
        let committee = self.p("committee.json");
        if !std::path::Path::new(&committee).exists() {
            self.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee]);
        }
        let feed = self.p(feed_name);
        std::fs::write(&feed, def).unwrap();
        let market = self.p(out);
        self.ok(&["market", "create", "--committee", &committee, "--feed", &feed, "--out", &market]);
        market
    }
    fn lib(&mut self, funder: &str, anchors: usize, more: &[&str]) -> Lib {
        let n = anchors.to_string();
        let mut args = vec!["library", "create", "--form", "bilateral", "--anchors", &n];
        args.extend_from_slice(more);
        let (dir, out) = self.build(funder, &args);
        assert!(out.contains("132 scripts"), "{out}");
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0xe71_0000u64 + self.n as u64);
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

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";

/// Review A24F, on this file's world.
mod a24f;

/// The test tool of live run 62 (`examples/liar.rs`), on this file's world.
#[path = "../examples/liar.rs"]
mod liar_tool;
mod liar;
