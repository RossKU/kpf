//! Token collateral at the command line (docs/DESIGN-TOKEN-LIVE.md, step T1, "As built, T1"), from files, with no node:
//! every transaction is verified in the script engine before its files are written.
//!
//! - `a_token_leg_from_deposit_to_vault`: A's 100 tokens enter A's margin of a position of both margins (both keys
//!   sign); A closes at 8.5 with the token at 0.5, owing 5 KAS beyond its coins: 15 units to B; applied, the vault note
//!   is paid by anyone, 15 to B and 85 back to A.
//! - `a_liquidation_answered_right`: B liquidates A at 4.6, A paying 34.23 KAS in 98 units; its end disputed and
//!   answered RIGHT by `KpfBiAnswerCloseToken`.
//! - `the_refusals`: a program that is not the reference's, a leg worth more than the depth at its cap, a haircut
//!   below the floor, a deposit without B's key, a second token leg; a close by both, a withdrawal, a merge and a
//!   hand-over of a token position.

#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::kob::TokenState;
use kpf_protocol::token::TokenObj;
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;
const TOKEN_ID: [u8; 32] = [0x7c; 32];

/// A pair of orders, A long 10 at 10 and B short, 20 KAS each, matched into a position of 183 bytes landed at 30,600.
fn one_183(h: &mut H, lib: &Lib, market: &str, a: &str, b: &str, funder: &str, k: usize) -> String {
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let (d, _) = h.build(a, &["order", "place", "--direction", "long", "--market", market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[2 * k], "--registry", &lib.registry, "--script", &place]);
    let long = h.obj(&d, "bilateral-order", 30_100);
    let place = h.obj(&d, "script-KpfOrderPlace", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[2 * k + 1], "--registry", &lib.registry, "--script", &place]);
    let short = h.obj(&d, "bilateral-order", 30_200);
    let m = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let (d, _) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--script", &m, "--daa", "30500"]);
    h.obj(&d, "bilateral-position", 30_600)
}

/// A holding of `amount` of the token owned by the key of `key_file`, landed at 30,000: a token UTXO's file.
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
    TokenObj::decode(&kpf_protocol::error::from_hex(read(f)["token"].as_str().unwrap()).unwrap()).unwrap()
}

/// The world of one test: a library, a market, a position of A long 10 at 10 against B, and A's 150 tokens.
struct World {
    h: H,
    funder: String,
    a: String,
    b: String,
    lib: Lib,
    pos: String,
    tokens: String,
}

fn world(tag: &str) -> World {
    let mut h = H::new(tag);
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 4, &[]);
    let pos = one_183(&mut h, &lib, &market, &a, &b, &funder, 0);
    let tokens = tokens_file(&mut h, &a, 150);
    World { h, funder, a, b, lib, pos, tokens }
}

/// A's 100 tokens deposited into the world's position at a cap of 0.5 KAS and a haircut of 30 %: the token position's
/// file, the vault's and the vault's tokens'.
fn deposited(w: &mut World) -> (String, String, String, String) {
    let s = w.h.obj(&w.lib.dir, "script-KpfBiDepositToken", 30_050);
    let (d, out) = w.h.build(&w.funder, &["position", "deposit-token", "--position", &w.pos, "--tokens", &w.tokens, "--amount", "100", "--cap", "0.5", "--haircut", "3000", "--depth", "1000", "--key", &w.a, "--key", &w.b, "--script", &s]);
    assert!(out.contains("100 of the token enter side A's margin") && out.contains("35 KAS at the cap"), "{out}");
    let tp = w.h.obj(&d, "token-position", 30_700);
    let vault = w.h.obj(&d, "vault", 30_700);
    let toks = w.h.objs(&d, "tokens", 30_700);
    assert_eq!(toks.len(), 2, "the vault's tokens and A's change");
    let TokenObj::Position(t) = token_of(&tp) else { panic!("a token position") };
    assert_eq!((t.tl.amount, t.tl.cap, t.tl.h, t.tl.side, t.count() % 1_000), (100, 50_000_000, 3_000, 1, 2), "a leg more counted (the tool's orders carry the mark)");
    assert_eq!(read(&tp)["amount"].as_u64().unwrap(), 41 * KAS, "the pot and 1 KAS for the vault note");
    (tp, vault, toks[0].clone(), d)
}

/// The deposit, A's close at 8.5 with the token at 0.5 (15 units owed to B), its apply and the vault note paid.
#[test]
fn a_token_leg_from_deposit_to_vault() {
    let mut w = world("token-vault");
    let (tp, vault, custody, _) = deposited(&mut w);
    let st = w.h.obj(&w.lib.dir, "script-KpfBiStateToken", 30_050);
    // A at 8.5 is 15 KAS down on 20: it stands, and owes nothing beyond its coins.
    let (d, out) = w.h.build(&w.funder, &["position", "close", "--position", &tp, "--side", "a", "--price", "8.5", "--token-price", "0.5", "--t0", "31000", "--key", &w.a, "--script", &st]);
    assert!(out.contains("A is paid 5 KAS, B 35 KAS in coins") && out.contains("pays side B 0 units"), "{out}");
    // At 7.5 A is 25 KAS down on 20: 5 KAS beyond its coins, 15 units of 0.35 KAS each.
    let (d2, out) = w.h.build(&w.funder, &["position", "close", "--position", &tp, "--side", "a", "--price", "7.5", "--token-price", "0.5", "--t0", "31000", "--key", &w.a, "--script", &st]);
    assert!(out.contains("side A owes 5 KAS beyond its coins") && out.contains("pays side B 15 units and side A the 85 left of 100"), "{out}");
    let _ = d;
    let stmt = w.h.obj(&d2, "token-statement", 31_050);
    let apply = w.h.obj(&w.lib.dir, "script-KpfStmtApply", 30_050);
    let (d3, out) = w.h.build(&w.funder, &["statement", "apply", "--statement", &stmt, "--script", &apply]);
    assert!(out.contains("its vault note pays 15 units"), "{out}");
    let note = w.h.obj(&d3, "vault-note", 31_700);
    let pay = w.h.obj(&w.lib.dir, "script-KpfBiPayVaultNote", 30_050);
    let (d4, out) = w.h.build(&w.funder, &["vault", "pay", "--vault", &vault, "--note", &note, "--tokens", &custody, "--script", &pay]);
    assert!(out.contains("15 units to") && out.contains("85 back to"), "{out}");
    let paid: Vec<TokenState> = w.h.objs(&d4, "tokens", 31_800).iter().map(|f| TokenState::decode_redeem(&kpf_protocol::error::from_hex(read(f)["redeem"].as_str().unwrap()).unwrap()).unwrap()).collect();
    let (ka, kb) = (kpf_cli::keys::load(std::path::Path::new(&w.a)).unwrap().public, kpf_cli::keys::load(std::path::Path::new(&w.b)).unwrap().public);
    assert_eq!(paid, vec![TokenState::p2pk(15, kb, Hash::from_bytes([0; 32])), TokenState::p2pk(85, ka, Hash::from_bytes([0; 32]))]);
}

/// B liquidates A at 5.7 (the token at 0.5): the fee 0.285 KAS, A owing 33.285 KAS beyond its coins in 96 units; the
/// end disputed at point 0 and answered RIGHT.
#[test]
fn a_liquidation_answered_right() {
    let mut w = world("token-liq");
    let (tp, _, _, _) = deposited(&mut w);
    let st = w.h.obj(&w.lib.dir, "script-KpfBiStateToken", 30_050);
    // (Margins of 20 KAS: at 4.6 A's coins are 34 KAS short, its standing 1 KAS with its token, below 2.07.)
    let (d, out) = w.h.build(&w.funder, &["position", "liquidate", "--position", &tp, "--side", "a", "--price", "4.6", "--token-price", "0.5", "--t0", "31000", "--key", &w.b, "--script", &st]);
    assert!(out.contains("side A owes 34.23 KAS beyond its coins (the fee of 0.23 KAS among it, 0 paid in coins)") && out.contains("pays side B 98 units"), "{out}");
    let stmt = w.h.obj(&d, "token-statement", 31_050);
    let dsp = w.h.obj(&w.lib.dir, "script-KpfStmtDisputePoint", 30_050);
    let (d2, _) = w.h.build(&w.funder, &["statement", "dispute", "--statement", &stmt, "--point", "0", "--key", &w.a, "--script", &dsp]);
    let q = w.h.obj(&d2, "disputed-token-statement", 31_100);
    let ans = w.h.obj(&w.lib.dir, "script-KpfBiAnswerCloseToken", 30_050);
    let (_, out) = w.h.build(&w.funder, &["statement", "answer", "--statement", &q, "--script", &ans]);
    assert!(out.contains("the point 0 is RIGHT"), "{out}");
}

/// What the tool refuses of token collateral.
#[test]
fn the_refusals() {
    let mut w = world("token-refused");
    let s = w.h.obj(&w.lib.dir, "script-KpfBiDepositToken", 30_050);
    let (pos0, tokens0) = (w.pos.clone(), w.tokens.clone());
    let base = |extra: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = ["position", "deposit-token", "--position", &pos0, "--tokens", &tokens0, "--amount", "100", "--cap", "0.5", "--haircut", "3000", "--depth", "1000", "--script", &s].iter().map(|x| x.to_string()).collect();
        v.extend(extra.iter().map(|x| x.to_string()));
        v
    };
    let (a, b, funder) = (w.a.clone(), w.b.clone(), w.funder.clone());
    let args = |v: &[String]| -> Vec<String> { v.to_vec() };
    let run = |h: &mut H, v: Vec<String>| -> String {
        let r: Vec<&str> = v.iter().map(String::as_str).collect();
        h.refused(&funder, &r)
    };
    let err = run(&mut w.h, args(&base(&["--key", &a])));
    assert!(err.contains("both sides sign a token deposit"), "{err}");
    let mut v = base(&["--key", &a, "--key", &b]);
    let i = v.iter().position(|x| x == "1000").unwrap();
    v[i] = "10".into();
    let err = run(&mut w.h, v);
    assert!(err.contains("above the depth its market sells"), "{err}");
    let mut v = base(&["--key", &a, "--key", &b]);
    let i = v.iter().position(|x| x == "3000").unwrap();
    v[i] = "100".into();
    let err = run(&mut w.h, v);
    assert!(err.contains("the haircut is at least the liquidation rate and twice the tolerance"), "{err}");
    // A holding of another program: a bilateral order's file given as --tokens.
    let mut v = base(&["--key", &a, "--key", &b]);
    let i = v.iter().position(|x| *x == w.tokens).unwrap();
    v[i] = w.pos.clone();
    let err = run(&mut w.h, v);
    assert!(err.contains("not a holding of KOB's reference KCC-20 program"), "{err}");
    // A second token leg, and what no command does of a token position.
    let (tp, _, _, _) = deposited(&mut w);
    let mut v = base(&["--key", &a, "--key", &b]);
    let i = v.iter().position(|x| *x == w.pos).unwrap();
    v[i] = tp.clone();
    let err = run(&mut w.h, v);
    assert!(err.contains("holds a token leg already"), "{err}");
    let err = w.h.refused(&funder, &["position", "close", "--both", "--position", &tp, "--to-a", "20", "--to-b", "21", "--key", &a, "--key", &b]);
    assert!(err.contains("a close by both of a token position"), "{err}");
    for cmd in [vec!["position", "withdraw", "--position", &tp, "--side", "a"], vec!["position", "hand-over", "--position", &tp, "--side", "a"], vec!["position", "merge", "--position", &tp], vec!["leg", "net", "--position", &tp]] {
        let err = w.h.refused(&funder, &cmd);
        assert!(err.contains("of a token position is not built"), "{cmd:?}: {err}");
    }
}

// ------------------------------------------------------------------------------------------- the harness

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
        assert!(out.contains("61 scripts"), "{out}");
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
        self.objs(dir, kind, daa).first().unwrap_or_else(|| panic!("no {kind} in {dir}")).clone()
    }
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
