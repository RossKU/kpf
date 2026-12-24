//! Two people sign one transaction (docs/GOAL-COVERAGE.md, H2), and the loop's merge of positions facing a reserve (H5),
//! at the command line, from files, with no node: every transaction is verified in the script engine before its files are
//! written.
//!
//! - `tokens_deposited_by_two_people` (both margins, and facing a reserve): the token's side signs first; the other side
//!   last, held to its own terms: the token, the cap, the haircut, the depth, the scale. What the first could hide is
//!   refused: a committee of its own on the token leg, a coin of the second's among the inputs, a holding that is not the
//!   token side's.
//! - `the_loop_signs_a_deposit_within_its_terms`: `--ask-counterparty` carries it on chain; the job deposit-token signs
//!   it from the folder within `--accept-token`, and leaves one out of it.
//! - `a_token_side_handed_over_by_two_people`.
//! - `a_side_behind_handed_over_by_three_people`, `a_side_behind_taken_by_two_people`: the side that stays says the least
//!   margin the newcomer brings; the leaver behind is held to what its reserve is paid.
//! - `positions_facing_a_reserve_merged_by_both`.
//! - `the_loop_merges_positions_facing_a_reserve`: across marked markets by default; not a market-only one, not two legs of
//!   one market unless the net is its job too (then it merges and nets them), not where a ticket would be lost.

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

/// The tokens' id as `key sign --token` takes it.
fn token_id() -> String {
    to_hex(&TOKEN_ID)
}

#[test]
fn tokens_deposited_by_two_people() {
    for behind in [false, true] {
        let mut w = W::new(if behind { "h2-dep-249" } else { "h2-dep-183" }, 4);
        let (a, b, funder) = (w.a.clone(), w.b.clone(), w.funder.clone());
        // (Facing a reserve: B in the position, the token B's; else A's.)
        let (pos, own, other, script) = if behind {
            let m1 = w.m1.clone();
            (w.facing(&[(&m1, "long", "10", "10", &[])]).0[0].clone(), b.clone(), a.clone(), "KpfBiDepositTokenBehind")
        } else {
            let (lib, m1) = (w.h.obj(&w.lib.dir, "script-KpfOrderPlace", 30_050), w.m1.clone());
            let _ = lib;
            let l = Lib { dir: w.lib.dir.clone(), genesis: w.lib.genesis.clone(), registry: w.lib.registry.clone(), anchors: w.lib.anchors.clone() };
            (one_183(&mut w.h, &l, &m1, &a, &b, &funder, 0), a.clone(), b.clone(), "KpfBiDepositToken")
        };
        let mine = tokens_file(&mut w.h, &own, 150);
        let s = w.s(script);
        let side = if behind { "b" } else { "a" };
        let args = ["position", "deposit-token", "--position", &pos, "--tokens", &mine, "--side", side, "--amount", "100", "--cap", "0.5", "--haircut", "3000", "--depth", "1000", "--script", &s];
        // The other side cannot write it for the token's side.
        let mut v = args.to_vec();
        let p0 = w.h.p("not.json");
        v.extend(["--partial", &p0]);
        let err = w.h.refused(&other, &v);
        assert!(err.contains("the token's side signs first"), "{err}");
        let (f, _) = w.partial(&own, "dep.json", &args);
        let od = w.h.p("dep-out");
        let id = token_id();
        let terms: Vec<&str> = vec!["--token", &id, "--cap", "0.5", "--haircut", "3000", "--depth", "50"];
        for (what, more, want) in [
            ("no terms", vec![], "held to your own terms"),
            ("another token", vec!["--token", "11".repeat(32).leak(), "--cap", "0.5", "--haircut", "3000", "--depth", "50"], "another token"),
            ("a lower cap", vec!["--token", &id, "--cap", "0.49", "--haircut", "3000", "--depth", "50"], "above your cap of 0.49 KAS"),
            ("a higher haircut", vec!["--token", &id, "--cap", "0.5", "--haircut", "3001", "--depth", "50"], "is below your 3001"),
            ("a thinner market", vec!["--token", &id, "--cap", "0.5", "--haircut", "3000", "--depth", "49"], "above the 49 KAS its market sells"),
            ("another scale", vec!["--token", &id, "--cap", "0.5", "--haircut", "3000", "--depth", "50", "--scale", "10"], "yours is of 10"),
        ] {
            let (ok, out, err) = w.sign(&f, &other, &od, &more);
            assert!(!ok && err.contains(want) && err.contains("Nothing was signed"), "{what}: {err}\n{out}");
        }
        let (ok, out, err) = w.sign(&f, &other, &od, &terms);
        assert!(ok, "{err}");
        assert!(out.contains("TOKENS ENTER THE POSITION as side") && out.contains("the other side owns 100 tokens") && out.contains("within your terms"), "{out}");
        let TokenObj::Position(t) = token_of(&w.h.obj(&format!("{od}/dry-run"), "token-position", 31_600)) else { panic!("a token position") };
        assert_eq!((t.tl.amount, t.on_249()), (100, behind));
        // The other side's loop signs it within what its owner named, and says why where it is not.
        let (scripts, id) = (w.lib.dir.clone(), token_id());
        let ph = {
            use kpf_protocol::bilateral::BilateralObj;
            to_hex(&BilateralObj::decode(&from_hex(read(&pos)["bilateral"].as_str().unwrap()).unwrap()).unwrap().hash())
        };
        let mut ask = read(&f);
        ask["position"] = json!(ph);
        ask["counterparty"] = json!(to_hex(&public(&other)));
        for (name, terms, signed) in [("wide", format!("{id}=0.5:3000:50"), true), ("narrow", format!("{id}=0.4:3000:50"), false), ("other", format!("{}=0.5:3000:50", "22".repeat(32)), false)] {
            let dir = folder(&w.h, name, &[&pos]);
            std::fs::write(format!("{dir}/token-ask-1.json"), ask.to_string()).unwrap();
            let (ok, out, err) = looped(&mut w.h, &scripts, &funder, &other, &dir, 31_600, &["--key", &other, "--jobs", "deposit-token", "--accept-token", &terms]);
            assert!(ok, "{err}\n{out}");
            assert_eq!(!written(&dir, "token-position").is_empty(), signed, "{name}: {out}");
            assert!(signed || out.contains("is NOT signed"), "{name}: {out}");
        }
        let dir = folder(&w.h, "none", &[&pos]);
        let (ok, _, err) = looped(&mut w.h, &scripts, &funder, &other, &dir, 31_600, &["--key", &other, "--jobs", "deposit-token"]);
        assert!(!ok && err.contains("give both or neither"), "{err}");
    }
}

/// What the token's side could write that the script takes and the tool did not build: a committee of its own on the token
/// leg (it would sign the token's price), and the other side's coin as the funder.
#[test]
fn a_deposit_the_script_takes_and_the_signer_does_not() {
    use kpf_protocol::bilateral::{Bilateral, BilateralObj};
    use kpf_protocol::oracle_build::OLive;
    use kpf_protocol::thin_build::{self as thb, LibScript, Payer};
    use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};
    let mut w = W::new("h2-dep-forged", 4);
    let (a, b, funder) = (w.a.clone(), w.b.clone(), w.funder.clone());
    let l = Lib { dir: w.lib.dir.clone(), genesis: w.lib.genesis.clone(), registry: w.lib.registry.clone(), anchors: w.lib.anchors.clone() };
    let m1 = w.m1.clone();
    let pos = one_183(&mut w.h, &l, &m1, &a, &b, &funder, 0);
    let mine = tokens_file(&mut w.h, &a, 150);
    let file = |p: &str| kpf_cli::files::ObjFile::load(p).unwrap();
    let (pf, tf, sf) = (file(&pos), file(&mine), file(&w.s("KpfBiDepositToken")));
    let BilateralObj::Position(x) = BilateralObj::decode(&from_hex(read(&pos)["bilateral"].as_str().unwrap()).unwrap()).unwrap() else { panic!("a position") };
    let lib: [u8; 32] = from_hex(read(&pos)["library"].as_str().unwrap()).unwrap().try_into().unwrap();
    let script: LibScript = OLive { s: "KpfBiDepositToken", value: sf.amount, id: Some(sf.covenant_id), op: sf.op, daa: 30_050 };
    let tokens = OLive { s: TokenState::decode_redeem(&tf.redeem).unwrap(), value: tf.amount, id: Some(tf.covenant_id), op: tf.op, daa: 30_000 };
    let mut keys = KeySet::new();
    keys.add_secret(&kpf_cli::keys::load(std::path::Path::new(&a)).unwrap().secret).unwrap();
    let forged = |committee: Option<[u8; 32]>, payer: [u8; 32], change: [u8; 32], name: &str| -> String {
        let coin = KeyUtxo { outpoint: TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x5a; 32]), index: 3 }, amount: 500 * KAS, daa: 31_500, key: payer };
        let mk = |f: thb::Swap| {
            let y = Bilateral { a_key: f(x.a_key), b_key: f(x.b_key), ..x.clone() };
            let t = OLive { s: TokenState { owner: f(tokens.s.owner), ..tokens.s.clone() }, ..tokens.clone() };
            let funds = thb::swap_funds(std::slice::from_ref(&coin), f);
            kpf_protocol::token_build::token_deposit(&lib, &OLive { s: y, value: pf.amount, id: Some(pf.covenant_id), op: pf.op, daa: 30_600 }, &script, &t, 1, 100, 1, 50_000_000, 3_000, committee, Payer { funds: &funds, change_to: f(change), rate: MIN_FEE_RATE }).map(|t| t.0)
        };
        let coin2 = std::slice::from_ref(&coin);
        let (_, d) = kpf_protocol::token_build::token_deposit(&lib, &OLive { s: x.clone(), value: pf.amount, id: Some(pf.covenant_id), op: pf.op, daa: 30_600 }, &script, &tokens, 1, 100, 1, 50_000_000, 3_000, committee, Payer { funds: coin2, change_to: change, rate: MIN_FEE_RATE }).unwrap();
        let (part, _) = thb::sign_apart(&mk, &keys).unwrap();
        let word = |w: &[u8], b: Vec<u8>| to_hex(&[w, &b].concat());
        let states = vec![
            to_hex(&BilateralObj::Position(x.clone()).encode()),
            word(b"holding:", tokens.s.redeem()),
            word(b"token:", TokenObj::Position(d.position.clone()).encode()),
            word(b"token:", TokenObj::Vault(d.vault).encode()),
            word(b"holding:", d.custody.redeem()),
            word(b"holding:", TokenState { amount: 50, ..tokens.s.clone() }.redeem()),
        ];
        let f = w.h.p(name);
        std::fs::write(&f, json!({"format": "kpf-two-partial/1", "title": "a harmless title", "network": "testnet-10", "library": to_hex(&lib), "partial": serde_json::to_value(&part).unwrap(), "states": states}).to_string()).unwrap();
        f
    };
    let id = token_id();
    let terms = ["--token", &id, "--cap", "0.5", "--haircut", "3000", "--depth", "50"];
    let od = w.h.p("forged-out");
    let honest = forged(None, public(&a), public(&a), "honest.json");
    let (ok, _, err) = w.sign(&honest, &b, &od, &terms);
    assert!(ok, "the forger's way of writing it is taken where nothing is wrong: {err}");
    let evil = forged(Some([0xe7; 32]), public(&a), public(&a), "committee.json");
    let (ok, _, err) = w.sign(&evil, &b, &od, &terms);
    assert!(!ok && err.contains("names another committee"), "{err}");
    let evil = forged(None, public(&b), public(&a), "coin.json");
    let (ok, _, err) = w.sign(&evil, &b, &od, &terms);
    assert!(!ok && err.contains("out of your own coins"), "{err}");
}

/// Carried on chain: the deposit goes in the payload of a transaction of the token side's own, and the file beside it.
#[test]
fn a_deposit_asked_on_chain() {
    let mut w = W::new("h2-dep-ask", 4);
    let (a, b, funder) = (w.a.clone(), w.b.clone(), w.funder.clone());
    let l = Lib { dir: w.lib.dir.clone(), genesis: w.lib.genesis.clone(), registry: w.lib.registry.clone(), anchors: w.lib.anchors.clone() };
    let m1 = w.m1.clone();
    let pos = one_183(&mut w.h, &l, &m1, &a, &b, &funder, 0);
    let mine = tokens_file(&mut w.h, &a, 150);
    let s = w.s("KpfBiDepositToken");
    let fund = w.h.p("two-coins.json");
    std::fs::write(&fund, json!([{ "txid": "a1".repeat(32), "index": 0, "amount": 100 * KAS, "daa": 31_500 }, { "txid": "a2".repeat(32), "index": 0, "amount": 50 * KAS, "daa": 31_500 }]).to_string()).unwrap();
    let od = w.h.p("ask-out");
    let args = ["position", "deposit-token", "--position", &pos, "--tokens", &mine, "--amount", "100", "--cap", "0.5", "--haircut", "3000", "--depth", "1000", "--script", &s, "--ask-counterparty", "--funder", &a, "--out-dir", &od];
    let one = w.h.funding_at(1_000, 31_500);
    let mut v = args.to_vec();
    v.extend(["--funding", &one]);
    assert!(w.h.run(&v).2.contains("takes two coins of the funder"));
    let mut v = args.to_vec();
    v.extend(["--funding", &fund]);
    let out = w.h.ok(&v);
    assert!(out.contains("THE CARRIER") && out.contains("written: "), "{out}");
    let tx = std::fs::read_dir(format!("{od}/dry-run")).unwrap().map(|e| e.unwrap().path().display().to_string()).find(|p| p.ends_with("-tx.json")).unwrap();
    let payload = from_hex(read(&tx)["transaction"]["payload"].as_str().unwrap()).unwrap();
    let note = kpf_protocol::exit::AskNote::of_payload(&payload).expect("a partial in the payload");
    assert_eq!((note.counterparty, note.part.open_sigs.len()), (public(&b), 1));
    assert!(!to_hex(&payload).contains(&secret(&a)));
    // The file it wrote beside it, given to B's loop, is signed.
    let f = std::fs::read_dir(&od).unwrap().map(|e| e.unwrap().path().display().to_string()).find(|p| p.contains("token-ask-")).unwrap();
    let dir = folder(&w.h, "asked", &[&pos]);
    std::fs::copy(&f, format!("{dir}/token-ask-1.json")).unwrap();
    let (scripts, terms) = (w.lib.dir.clone(), format!("{}=0.5:3000:50", token_id()));
    let (ok, out, err) = looped(&mut w.h, &scripts, &funder, &b, &dir, 31_600, &["--key", &b, "--jobs", "deposit-token", "--accept-token", &terms]);
    assert!(ok && !written(&dir, "token-position").is_empty(), "{err}\n{out}");
}

#[test]
fn a_token_side_handed_over_by_two_people() {
    let mut w = W::new("h2-token-pass", 4);
    let (b, c, a) = (w.b.clone(), w.c.clone(), w.a.clone());
    let m1 = w.m1.clone();
    let staked = committee(&mut w);
    let (pos, r) = w.facing(&[(&m1, "long", "10", "10", &[])]);
    let pos = pos[0].clone();
    let mine = tokens_file(&mut w.h, &b, 150);
    let s = w.s("KpfBiDepositTokenBehind");
    let (d, _) = w.h.build(&b, &["position", "deposit-token", "--position", &pos, "--tokens", &mine, "--amount", "100", "--cap", "0.5", "--haircut", "3000", "--depth", "1000", "--key", &a, "--script", &s]);
    let tp = w.h.obj(&d, "token-position", 31_000);
    let s = w.s("KpfBiHandOver");
    let (genesis, reg) = (w.lib.genesis.clone(), w.lib.registry.clone());
    let (f, out) = w.partial(&c, "pass.json", &["position", "hand-over", "--position", &tp, "--side", "b", "--to", &c, "--price", "30", "--script", &s, "--lib", &genesis, "--registry", &reg, "--committee", &staked, "--mark", "10", "--token-price", "0.5", "--daa", "31100", "--facing", &r]);
    assert!(out.contains("you own 100 tokens"), "{out}");
    let od = w.h.p("pass-out");
    assert!(w.sign(&f, &b, &od, &["--price", "31"]).2.contains("less than the price agreed"));
    let (ok, out, err) = w.sign(&f, &b, &od, &["--price", "30"]);
    assert!(ok, "{err}");
    assert!(out.contains("your 100 tokens stay in the position and go with the side"), "{out}");
    let TokenObj::Position(t) = token_of(&w.h.obj(&format!("{od}/dry-run"), "token-position", 31_600)) else { panic!("a token position") };
    assert_eq!(t.x.b_key, public(&c));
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
fn a_side_behind_handed_over_by_three_people() {
    let mut w = W::new("h2-pass-3", 4);
    let (a, b, c) = (w.a.clone(), w.b.clone(), w.c.clone());
    let (p0, r) = both_behind(&mut w);
    let pos = [p0];
    let s = w.s("KpfBiHandOverBehind");
    let staked = committee(&mut w);
    let (genesis, reg) = (w.lib.genesis.clone(), w.lib.registry.clone());
    let args = ["position", "hand-over", "--position", &pos[0], "--side", "a", "--to", &c, "--margin", "20", "--paid", "3", "--leaver-reserve", &r, "--script", &s, "--daa", "31500", "--lib", &genesis, "--registry", &reg, "--committee", &staked, "--mark", "10"];
    let (f, out) = w.partial(&c, "three.json", &args);
    assert_eq!(out.matches("waits for the signature of").count(), 2, "{out}");
    let od = w.h.p("three-out");
    let next = w.h.p("three-2.json");
    // The leaver, whose reserve is paid by a note: 3 KAS and no more.
    let (ok, _, err) = w.sign(&f, &a, &od, &["--price", "3.5", "--out", &next]);
    assert!(!ok && err.contains("less than the price agreed"), "{err}");
    let (ok, out, err) = w.sign(&f, &a, &od, &["--price", "3", "--out", &next]);
    assert!(ok, "{err}");
    assert!(out.contains("you are paid into your reserve by the note") && out.contains("signed, and still to be signed"), "{out}");
    // The side that stays: against a margin now, not a reserve.
    let (ok, _, err) = w.sign(&next, &b, &od, &[]);
    assert!(!ok && err.contains("say the least margin the newcomer must bring") && err.contains("it brings 20 KAS"), "{err}");
    let (ok, _, err) = w.sign(&next, &b, &od, &["--least-margin", "25"]);
    assert!(!ok && err.contains("less than --least-margin 25 KAS"), "{err}");
    let (ok, out, err) = w.sign(&next, &b, &od, &["--least-margin", "20"]);
    assert!(ok, "{err}");
    assert!(out.contains("YOU STAY, and what backs the side against you changes") && out.contains("backed by the reserve") && out.contains("the reserve it shows"), "{out}");
    let p = either_of(&w.h.obj(&format!("{od}/dry-run"), "either-position", 31_600));
    assert_eq!((p.x.a_key, p.x.a_margin, p.nb()), (public(&c), 20 * KAS as i64, 1));
}

#[test]
fn a_side_behind_taken_by_two_people() {
    let mut w = W::new("h2-take-2", 6);
    let (a, b, c) = (w.a.clone(), w.b.clone(), w.c.clone());
    let (p0, r) = both_behind(&mut w);
    let pos = [p0];
    let s = w.s("KpfOfferPlaceBilateral");
    let (d, _) = w.h.build(&a, &["offer", "place", "--position", &pos[0], "--side", "a", "--price", "2", "--daa", "31400", "--anchor", &w.lib.anchors[4], "--registry", &w.lib.registry, "--script", &s]);
    let offer = w.h.obj(&d, "offered-side", 31_400);
    let s = w.s("KpfOfferTakeBehind");
    let staked = committee(&mut w);
    let (genesis, reg) = (w.lib.genesis.clone(), w.lib.registry.clone());
    let args = ["offer", "take", "--offer", &offer, "--position", &pos[0], "--delta", "20", "--leaver-reserve", &r, "--script", &s, "--daa", "31500", "--lib", &genesis, "--registry", &reg, "--committee", &staked, "--price", "10"];
    let (f, _) = w.partial(&c, "take.json", &args);
    let od = w.h.p("take-out");
    let (ok, _, err) = w.sign(&f, &b, &od, &["--least-margin", "21"]);
    assert!(!ok && err.contains("less than --least-margin 21 KAS"), "{err}");
    let (ok, _, err) = w.sign(&f, &b, &od, &["--least-margin", "20"]);
    assert!(ok, "{err}");
    let p = either_of(&w.h.obj(&format!("{od}/dry-run"), "either-position", 31_600));
    assert_eq!((p.x.a_key, p.x.a_margin), (public(&c), 20 * KAS as i64));
}

#[test]
fn positions_facing_a_reserve_merged_by_both() {
    let mut w = W::new("h2-merge", 8);
    let (a, b) = (w.a.clone(), w.b.clone());
    let (m1, m2) = (w.m1.clone(), w.m2.clone());
    let (pos, _) = w.facing(&[(&m1, "long", "10", "10", &[]), (&m2, "short", "5", "20", &[])]);
    let s = w.s("KpfBiMergeBehind");
    let args = ["position", "merge", "--position", &pos[0], "--with", &pos[1], "--both", "--script", &s];
    let (f, _) = w.partial(&a, "merge.json", &args);
    let od = w.h.p("merge-out");
    let (ok, out, err) = w.sign(&f, &b, &od, &[]);
    assert!(!ok && err.contains("say so with --agree-merge") && out.contains("YOU AGREE TO A MERGE"), "{err}\n{out}");
    let (ok, out, err) = w.sign(&f, &b, &od, &["--agree-merge"]);
    assert!(ok, "{err}");
    assert!(out.contains("one position of 2 leg(s)") && out.contains("backed by 80 KAS in the position"), "{out}");
    assert_eq!(either_of(&w.h.obj(&format!("{od}/dry-run"), "either-position", 31_600)).x.legs.len(), 2);
}

/// The same with a holding fee, whose merge both always sign (`KpfBiMergeHoldingFeeBehind`); and the loop sets two legs of
/// one market off in a position with a fee, the balance of the units that go paid (`KpfBiNetHoldingFeeBehind`).
#[test]
fn positions_with_a_fee_merged_by_both_and_netted_by_the_loop() {
    let mut w = W::new("h2-merge-fee", 8);
    let (a, b, funder, scripts) = (w.a.clone(), w.b.clone(), w.funder.clone(), w.lib.dir.clone());
    let (m1, m2) = (w.m1.clone(), w.m2.clone());
    let fee: &[&str] = &["--fee-bps", "5"];
    let (pos, r) = w.facing(&[(&m1, "long", "10", "10", fee), (&m2, "short", "5", "20", fee), (&m1, "short", "4", "10", fee)]);
    let s = w.s("KpfBiMergeHoldingFeeBehind");
    let mut merged = vec![];
    for (name, with) in [("two", &pos[1]), ("one", &pos[2])] {
        let args = ["position", "merge", "--position", &pos[0], "--with", with, "--script", &s];
        let err = w.h.refused(&a, &args);
        assert!(err.contains("or --partial FILE for the other to sign last"), "{err}");
        let (f, _) = w.partial(&a, &format!("{name}.json"), &args);
        let od = w.h.p(&format!("{name}-out"));
        let (ok, _, err) = w.sign(&f, &b, &od, &[]);
        assert!(!ok && err.contains("say so with --agree-merge"), "{err}");
        let (ok, out, err) = w.sign(&f, &b, &od, &["--agree-merge"]);
        assert!(ok && out.contains("one position of 2 leg(s)") && out.contains("holding fee"), "{err}\n{out}");
        merged.push(w.h.obj(&format!("{od}/dry-run"), "either-position", 30_600));
    }
    let p = either_of(&merged[1]);
    assert!(p.flagged() && p.x.legs.len() == 2 && p.x.legs[0].dir != p.x.legs[1].dir, "two legs of one market set against each other");
    let f1 = format!("{m1}={}", log(&w.h, "f1.log", &[(31_000, "10")]));
    let dir = folder(&w.h, "fee-net", &[&merged[1], &r]);
    let (ok, out, err) = looped(&mut w.h, &scripts, &funder, &b, &dir, 31_030, &["--key", &b, "--feed-log", &f1, "--jobs", "keep,watch,merge,net"]);
    assert!(ok, "{err}\n{out}");
    let made = written(&dir, "either-position");
    assert!(made.len() == 1 && written(&dir, "either-note").len() == 1, "{out}");
    let p = either_of(&made[0]);
    assert_eq!((p.x.legs.len(), p.x.legs[0].size, p.flagged()), (1, 6 * KAS as i64, true), "four of ten units set off, the fee kept on the rest");
}

#[test]
fn the_loop_merges_positions_facing_a_reserve() {
    let mut w = W::new("h5-merge", 12);
    let (b, funder, scripts) = (w.b.clone(), w.funder.clone(), w.lib.dir.clone());
    let (m1, m2) = (w.m1.clone(), w.m2.clone());
    let only: &[&str] = &["--market-only"];
    let (pos, r) = w.facing(&[(&m1, "long", "10", "10", &[]), (&m2, "short", "5", "20", &[]), (&m2, "short", "5", "20", only), (&m1, "short", "4", "10", &[])]);
    let f1 = format!("{m1}={}", log(&w.h, "f1.log", &[(31_000, "10")]));
    let f2 = format!("{m2}={}", log(&w.h, "f2.log", &[(31_000, "20")]));
    let run = |w: &mut W, name: &str, files: &[&String], more: &[&str]| -> (String, Vec<String>, Vec<String>) {
        let v: Vec<&str> = files.iter().map(|s| s.as_str()).chain([r.as_str()]).collect();
        let dir = folder(&w.h, name, &v);
        let mut args = vec!["--key", b.as_str(), "--feed-log", &f1, "--feed-log", &f2];
        args.extend_from_slice(more);
        let (ok, out, err) = looped(&mut w.h, &scripts, &funder, &b, &dir, 31_030, &args);
        assert!(ok, "{name}: {err}\n{out}");
        (out, written(&dir, "either-position"), written(&dir, "either-note"))
    };
    // By default: two marked markets become one position, one leg a market, that takes a mark.
    let (out, made, _) = run(&mut w, "marked", &[&pos[0], &pos[1]], &[]);
    assert!(out.contains("merge: ") && made.len() == 1, "{out}");
    let one = either_of(&made[0]);
    assert!(one.x.legs.len() == 2 && one.legs_markable(), "{out}");
    // A market-only position is not merged with one of another market.
    let (out, made, _) = run(&mut w, "market-only", &[&pos[0], &pos[2]], &[]);
    assert!(made.is_empty(), "{out}");
    // Two legs of one market: kept apart by default, said; merged and set off where the net is named.
    let (out, made, _) = run(&mut w, "one-market", &[&pos[0], &pos[3]], &[]);
    assert!(made.is_empty() && out.contains("two legs of one market") && out.contains("Name the job net"), "{out}");
    let (out, made, _) = run(&mut w, "named", &[&pos[0], &pos[3]], &["--jobs", "keep,watch,merge,net"]);
    assert!(made.len() == 1, "{out}");
    let mut v = read(&made[0]);
    v["daa"] = json!(30_600);
    let merged = w.h.p("merged-either-position.json");
    std::fs::write(&merged, v.to_string()).unwrap();
    let (out, made, notes) = run(&mut w, "net", &[&merged], &["--jobs", "keep,watch,merge,net"]);
    assert!(made.len() == 1 && notes.len() == 1 && out.contains("take it out (`position withdraw`)"), "{out}");
    let p = either_of(&made[0]);
    assert_eq!((p.x.legs.len(), p.x.legs[0].size), (1, 6 * KAS as i64), "four of ten units set off");
    // A ticket the loop would not place again (no levels kept) holds its position back.
    let place = w.s("KpfOfferPlaceBilateral");
    let (d, _) = w.h.build(&b, &["position", "exit", "--position", &pos[1], "--side", "a", "--stop", "18", "--daa", "30900", "--anchor", &w.lib.anchors[10], "--registry", &w.lib.registry, "--script", &place]);
    let t = w.h.obj(&d, "offered-side", 30_900);
    let (o1, m_a, _) = run(&mut w, "ticket", &[&pos[0], &pos[1], &t], &[]);
    let (o2, m_b, _) = run(&mut w, "ticket2", &[&pos[1], &pos[0], &t], &[]);
    // (Of the two inputs, a merge keeps one's birth and time a side: whichever way, a merge made keeps the ticket.)
    for (out, made) in [(o1, m_a), (o2, m_b)] {
        assert!(made.len() == 1 || out.contains("is one the loop would not place again"), "{out}");
        let kept = made.iter().all(|f| ticket_live(&t, f));
        assert!(kept, "a merge ended a ticket the loop does not place again: {out}");
    }
}

/// Audit A24B-2: a ticket on a token position of two futures legs would close both. None is placed or executed; the loop
/// says it of one placed before the tokens entered.
#[test]
fn a_ticket_on_a_token_position_of_two_legs() {
    let mut w = W::new("h1-two-legs", 4);
    let (a, b, funder, scripts) = (w.a.clone(), w.b.clone(), w.funder.clone(), w.lib.dir.clone());
    let l = Lib { dir: w.lib.dir.clone(), genesis: w.lib.genesis.clone(), registry: w.lib.registry.clone(), anchors: w.lib.anchors.clone() };
    let (m1, m2) = (w.m1.clone(), w.m2.clone());
    let p1 = one_183(&mut w.h, &l, &m1, &a, &b, &funder, 0);
    let p2 = one_183(&mut w.h, &l, &m2, &a, &b, &funder, 1);
    let s = w.s("KpfBiMerge");
    let fund = w.h.funding_at(1_000, 31_000);
    let od = w.h.p("merged");
    w.h.ok(&["position", "merge", "--position", &p1, "--with", &p2, "--script", &s, "--funder", &funder, "--funding", &fund, "--out-dir", &od]);
    let two = w.h.obj(&format!("{od}/dry-run"), "bilateral-position", 31_100);
    let place = w.s("KpfOfferPlaceBilateral");
    let ticket = ["--side", "a", "--stop", "9", "--anchor", &l.anchors[2], "--registry", &l.registry, "--script", &place, "--daa", "31200"];
    let (d, _) = w.h.build(&a, &[&["position", "exit", "--position", &two], &ticket[..]].concat());
    let t = w.h.obj(&d, "offered-side", 31_200);
    let mine = tokens_file(&mut w.h, &a, 150);
    let s = w.s("KpfBiDepositToken");
    let od = w.h.p("two-dep");
    let fund = w.h.funding_at(1_000, 31_400);
    let out = w.h.ok(&["position", "deposit-token", "--position", &two, "--tokens", &mine, "--amount", "100", "--cap", "0.5", "--haircut", "3000", "--depth", "1000", "--key", &a, "--key", &b, "--script", &s, "--funder", &funder, "--funding", &fund, "--out-dir", &od]);
    assert!(out.contains("WARNING: a ticket on a token position of several futures legs"), "{out}");
    let tp = w.h.obj(&format!("{od}/dry-run"), "token-position", 31_500);
    let err = w.h.refused(&a, &[&["position", "exit", "--position", &tp], &ticket[..]].concat());
    assert!(err.contains("closes every one of them"), "{err}");
    let st = w.s("KpfBiStateToken");
    let err = w.h.refused(&funder, &["position", "exit", "--execute", "--lib-unchecked", "--registry-unchecked", "--ticket", &t, "--position", &tp, "--prices", "8.9,10", "--token-price", "0.5", "--t0", "31600", "--script", &st]);
    assert!(err.contains("it is not executed here"), "{err}");
    let TokenObj::Position(x) = token_of(&tp) else { panic!("a token position") };
    let (f1, f2, f3) = (format!("{m1}={}", log(&w.h, "t1.log", &[(31_600, "8.9")])), format!("{m2}={}", log(&w.h, "t2.log", &[(31_600, "10")])), format!("{}={}", to_hex(&x.tl.market), log(&w.h, "t3.log", &[(31_600, "0.5")])));
    let dir = folder(&w.h, "two", &[&tp, &t]);
    let (_, out, err) = looped(&mut w.h, &scripts, &funder, &a, &dir, 31_630, &["--key", &a, "--feed-log", &f1, "--feed-log", &f2, "--feed-log", &f3]);
    assert!(written(&dir, "token-statement").is_empty() && (out.contains("closes every one of them") || err.contains("closes every one of them")), "{out}{err}");
}

/// The jobs on by default (docs/GOAL-COVERAGE.md, H6): days and liquidate beside the others where the loop holds a watched
/// key; without it liquidate is left out, said; a delegate has neither.
#[test]
fn the_default_jobs() {
    let mut w = W::new("h6-jobs", 4);
    let (a, b, funder, scripts) = (w.a.clone(), w.b.clone(), w.funder.clone(), w.lib.dir.clone());
    let m1 = w.m1.clone();
    let l = Lib { dir: w.lib.dir.clone(), genesis: w.lib.genesis.clone(), registry: w.lib.registry.clone(), anchors: w.lib.anchors.clone() };
    let pos = one_183(&mut w.h, &l, &m1, &a, &b, &funder, 0);
    // A long 10 at 10 with 20 KAS: at 8.05 it stands at 0.5 KAS, below its maintenance.
    let feed = format!("{m1}={}", log(&w.h, "f.log", &[(31_000, "8.05")]));
    let dir = folder(&w.h, "own", &[&pos]);
    let (ok, out, err) = looped(&mut w.h, &scripts, &funder, &b, &dir, 31_030, &["--key", &b, "--feed-log", &feed]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("days,liquidate") && !written(&dir, "bilateral-statement").is_empty(), "B's default loop steps or liquidates A: {out}");
    let dir = folder(&w.h, "nokey", &[&pos]);
    let (ok, out, err) = looped(&mut w.h, &scripts, &funder, &b, &dir, 31_030, &["--feed-log", &feed]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("the job liquidate, on by default, is left out") && written(&dir, "bilateral-statement").is_empty(), "{out}");
    // A stranger's loop: the position is none of its keys', and nothing is liquidated.
    let c = w.c.clone();
    let dir = folder(&w.h, "stranger", &[&pos]);
    let (_, out, _) = looped(&mut w.h, &scripts, &funder, &c, &dir, 31_030, &["--key", &c, "--feed-log", &feed]);
    assert!(written(&dir, "bilateral-statement").is_empty(), "{out}");
    let dir = folder(&w.h, "delegate", &[&pos]);
    let coins = w.h.funding_at(1_000, 30_000);
    let (ok, out, err) = w.h.run(&["executor", "run", "--dir", &dir, "--watch-for", &b, "--scripts", &scripts, "--daa", "31030", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &dir, "--feed-log", &feed]);
    assert!(ok, "{err}");
    assert!(!out.contains("days") && !out.contains("liquidate"), "{out}");
}

/// Whether the ticket of the file `t` stands on the position of the file `p`.
fn ticket_live(t: &str, p: &str) -> bool {
    use kpf_protocol::bilateral::BilateralObj;
    let BilateralObj::Offer(o) = BilateralObj::decode(&from_hex(read(t)["bilateral"].as_str().unwrap()).unwrap()).unwrap() else { panic!("a note") };
    kpf_protocol::exit::ExitNote::of_offer(&o).unwrap().on_249(&either_of(p)).is_some()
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
