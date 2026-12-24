//! Token collateral at the command line (docs/DESIGN-TOKEN-LIVE.md, step T1, "As built, T1"), from files, with no node:
//! every transaction is verified in the script engine before its files are written.
//!
//! - `a_token_leg_from_deposit_to_vault`: A's 100 tokens enter A's margin of a position of both margins (both keys
//!   sign); A closes at 8.5 with the token at 0.5, owing 5 KAS beyond its coins: 15 units to B; applied, the vault note
//!   is paid by anyone, 15 to B and 85 back to A.
//! - `a_liquidation_answered_right`: B liquidates A at 4.6, A paying 34.23 KAS in 98 units; its end disputed and
//!   answered RIGHT by `KpfBiAnswerCloseToken`.
//! - `the_refusals`: a program that is not the reference's, a leg worth more than the depth at its cap, a haircut
//!   below the floor, a deposit without B's key, a second token leg; a close by both, a merge and a net of a token
//!   position.
//! - `a_side_handed_over_with_its_tokens` (step T3.3): A's side handed to C (A's key and C's), its tokens with it; C's
//!   close then states A's side; refused without the newcomer's key.
//! - `a_token_position_withdrawn_from` (step T3.1): B takes out its 35 KAS at 8, A standing on its tokens; disputed at
//!   point 0 and answered RIGHT by `KpfBiAnswerWithdrawToken`, applied, the token position going on; A's tokens leave at
//!   10.5 with 19.225 KAS, applied (the plain position and the vault note), the vault paying all 100 back to A; the
//!   refusals (B's leave of A's tokens, a mark, a withdrawal against a side below its line on its tokens).
//! - `a_token_position_and_the_sort_the_merge_and_prices` (the merge of T1 with the sort, the merge by default and review
//!   IR22's `--prices`): its default merge and its job `sort` leave a token position where they take its plain twin;
//!   `position out` with a token position at either place, `position merge --with` one, and `--prices` of one are
//!   refused.
//! - `a_token_made_split_and_deposited`: `token create` makes 150 units of the reference program whole to A (KOB's
//!   payload of the birth, the id born of the funder's coin); `token send` gives B 40 of them, A keeping 110 (A signs),
//!   both under the token's id; A's 110 enter side A's margin and B's 40 side B's, each by `position deposit-token`;
//!   B's 40 sent whole back to A; the vault's tokens are not sent by a key.
//! - `the_refusals_of_making_and_sending`: no units, more than KOB's bound, more than the holding has, a send without
//!   the owner's key, a file of another program.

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
    let (d, _) = h.build(a, &["order", "place", "--lib-unchecked", "--direction", "long", "--market", market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[2 * k], "--registry", &lib.registry, "--script", &place]);
    let long = h.obj(&d, "bilateral-order", 30_100);
    let place = h.obj(&d, "script-KpfOrderPlace", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--lib-unchecked", "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[2 * k + 1], "--registry", &lib.registry, "--script", &place]);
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
    let (d2, _) = w.h.build(&w.funder, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--point", "0", "--key", &w.a, "--script", &dsp]);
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
    for cmd in [vec!["position", "merge", "--position", &tp], vec!["leg", "net", "--position", &tp]] {
        let err = w.h.refused(&funder, &cmd);
        assert!(err.contains("of a token position is not built"), "{cmd:?}: {err}");
    }
}

/// Step T3.1 at the command line: a withdrawal of each side, one with the token leg leaving, and what is refused.
#[test]
fn a_token_position_withdrawn_from() {
    let mut w = world("token-withdraw");
    let (tp, vault, custody, _) = deposited(&mut w);
    let st = w.h.obj(&w.lib.dir, "script-KpfBiStateTokenWithdraw", 30_050);
    let funder = w.funder.clone();
    // At 8 A's 20 KAS are gone and it stands on its tokens (35 KAS at 0.5): B takes out all above its floor of 5 KAS.
    let (d, out) = w.h.build(&funder, &["position", "withdraw", "--position", &tp, "--side", "b", "--price", "8", "--token-price", "0.5", "--t0", "31000", "--key", &w.b, "--script", &st]);
    assert!(out.contains("side B withdraws 35 KAS (the most at 8 KAS: 35 KAS)") && out.contains("never for a coin out"), "{out}");
    let stmt = w.h.obj(&d, "token-statement", 31_050);
    let dsp = w.h.obj(&w.lib.dir, "script-KpfStmtDisputePoint", 30_050);
    let (d2, _) = w.h.build(&funder, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--point", "0", "--key", &w.a, "--script", &dsp]);
    let q = w.h.obj(&d2, "disputed-token-statement", 31_100);
    let ans = w.h.obj(&w.lib.dir, "script-KpfBiAnswerWithdrawToken", 30_050);
    let (_, out) = w.h.build(&funder, &["statement", "answer", "--statement", &q, "--script", &ans]);
    assert!(out.contains("the point 0 is RIGHT"), "{out}");
    let apply = w.h.obj(&w.lib.dir, "script-KpfStmtApply", 30_050);
    let (d3, out) = w.h.build(&funder, &["statement", "apply", "--statement", &stmt, "--script", &apply]);
    assert!(out.contains("the token position goes on") && out.contains("A's margin 0 KAS, B's 5 KAS"), "{out}");
    let TokenObj::Position(after) = token_of(&w.h.obj(&d3, "token-position", 31_700)) else { panic!("a token position") };
    assert_eq!((after.x.a_margin, after.x.b_margin, after.x.legs[0].entry, after.tl.amount), (0, 5 * KAS as i64, 800_000_000, 100), "the token leg kept, the leg entered again at 8");

    // At 10.5 A's tokens leave with what is above its whole floor of 5.775 KAS: 19.225 KAS.
    let (d4, out) = w.h.build(&funder, &["position", "withdraw", "--position", &tp, "--side", "a", "--token-out", "--price", "10.5", "--token-price", "0.5", "--t0", "31000", "--key", &w.a, "--script", &st]);
    assert!(out.contains("side A withdraws 19.225 KAS") && out.contains("the token leg leaves"), "{out}");
    let stmt = w.h.obj(&d4, "token-statement", 31_050);
    let (d5, out) = w.h.build(&funder, &["statement", "apply", "--statement", &stmt, "--script", &apply]);
    assert!(out.contains("the token leg left") && out.contains("A's margin 5.775 KAS, B's 15 KAS"), "{out}");
    let note = w.h.obj(&d5, "vault-note", 31_700);
    let plain = w.h.objs(&d5, "bilateral-position", 31_700);
    assert_eq!(plain.len(), 1, "the plain position after, a file of the 183 form");
    let pay = w.h.obj(&w.lib.dir, "script-KpfBiPayVaultNote", 30_050);
    let (d6, out) = w.h.build(&funder, &["vault", "pay", "--vault", &vault, "--note", &note, "--tokens", &custody, "--script", &pay]);
    assert!(out.contains("0 units to") && out.contains("100 back to"), "{out}");
    let paid: Vec<TokenState> = w.h.objs(&d6, "tokens", 31_800).iter().map(|f| tokens_state(f)).collect();
    assert_eq!(paid, vec![TokenState::p2pk(100, public(&w.a), Hash::from_bytes([0; 32]))], "every unit back to A");

    // The refusals.
    let err = w.h.refused(&funder, &["position", "withdraw", "--position", &tp, "--side", "b", "--token-out", "--price", "9", "--token-price", "0.5", "--t0", "31000", "--key", &w.b, "--script", &st]);
    assert!(err.contains("the token leg leaves by its own side's withdrawal"), "{err}");
    let err = w.h.refused(&funder, &["position", "mark", "--position", &tp, "--side", "a"]);
    assert!(err.contains("a mark is `position withdraw`"), "{err}");
    // At 8.2 A keeps 2 KAS and its tokens at 0.01 count 0.7 KAS, below its line of 3.69 KAS: B liquidates it instead.
    let err = w.h.refused(&funder, &["position", "withdraw", "--position", &tp, "--side", "b", "--price", "8.2", "--token-price", "0.01", "--t0", "31000", "--key", &w.b, "--script", &st]);
    assert!(err.contains("neither side is left below its line"), "{err}");
}

/// Step T3.3 at the command line, the form of both margins: A's side to C with its tokens.
#[test]
fn a_side_handed_over_with_its_tokens() {
    let mut w = world("token-hand");
    let (tp, _, _, _) = deposited(&mut w);
    let c = w.h.key("c");
    let funder = w.funder.clone();
    let ho = w.h.obj(&w.lib.dir, "script-KpfBiHandOver", 30_050);
    let err = w.h.refused(&funder, &["position", "hand-over", "--position", &tp, "--side", "a", "--to", &c, "--key", &w.a, "--script", &ho]);
    assert!(err.contains("the newcomer's key signs a hand-over"), "{err}");
    let (d, out) = w.h.build(&funder, &["position", "hand-over", "--position", &tp, "--side", "a", "--to", &c, "--price", "2", "--key", &w.a, "--key", &c, "--script", &ho]);
    assert!(out.contains("the side goes with its 100 tokens") && out.contains("the newcomer pays the leaver 2 KAS"), "{out}");
    let after = w.h.obj(&d, "token-position", 30_900);
    let TokenObj::Position(t) = token_of(&after) else { panic!("a token position") };
    assert_eq!((t.x.a_key, t.tl.amount), (public(&c), 100), "C at A's place, the token leg kept");
    // C states A's side's close at 8.5 (nothing owed beyond its coins).
    let st = w.h.obj(&w.lib.dir, "script-KpfBiStateToken", 30_050);
    let (_, out) = w.h.build(&funder, &["position", "close", "--position", &after, "--side", "a", "--price", "8.5", "--token-price", "0.5", "--t0", "31000", "--key", &c, "--script", &st]);
    assert!(out.contains("A is paid 5 KAS, B 35 KAS in coins"), "{out}");
}

/// The merge of T1 with the review line: a token position meets the sort's out, the loop's merge and net on by default,
/// and `--prices`. A's position against B (`pos`) becomes a token position (`tp`); A has another position against B
/// (`p2`) and is short against C (`q`). The loop's default round merges `pos` with `p2` and leaves `tp` with `p2` (since
/// the two lines were joined the loop watches a token position by its token duties, and its merge takes none); its job
/// `sort` takes A out of the middle of `pos` and `q` and sends nothing of `tp` and `q`. By hand, `position out` with `tp` at either place, `position merge --with tp`, and `position
/// liquidate` or `position close` of `tp` with `--prices` are refused, said.
#[test]
fn a_token_position_and_the_sort_the_merge_and_prices() {
    let mut h = H::new("token-jobs");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12, &[]);
    let pos = one_183(&mut h, &lib, &market, &a, &b, &funder, 0);
    let p2 = one_183(&mut h, &lib, &market, &a, &b, &funder, 1);
    let q = one_183(&mut h, &lib, &market, &c, &a, &funder, 2);
    let tokens = tokens_file(&mut h, &a, 150);
    let mut w = World { h, funder: funder.clone(), a: a.clone(), b: b.clone(), lib, pos: pos.clone(), tokens };
    let (tp, _, _, _) = deposited(&mut w);
    let World { mut h, lib, .. } = w;
    let feed_line = |tick: u64| -> String {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |x| x.as_millis() as u64);
        format!("{}\n", json!({"tick": tick, "t": now, "p": 10.0}))
    };
    // One round of A's own loop over a folder of `files` at `daa`, its coin landed at `coin`, the feed read at `ticks`.
    let round = |h: &mut H, name: &str, files: &[&str], daa: &str, coin: u64, ticks: [u64; 2], more: &[&str]| -> String {
        let dir = h.p(name);
        std::fs::create_dir_all(&dir).unwrap();
        for f in files {
            std::fs::copy(f, format!("{dir}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy())).unwrap();
        }
        let feed = h.p(&format!("{name}-feed.log"));
        std::fs::write(&feed, ticks.map(feed_line).concat()).unwrap();
        let feed_arg = format!("{market}={feed}");
        let coins = h.funding_at(1_000, coin);
        let mut v = vec!["executor", "run", "--dir", &dir, "--keys", &a, "--key", &a, "--scripts", &lib.dir, "--daa", daa, "--rounds", "1", "--funder", &a, "--funding", &coins, "--out-dir", &dir, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry];
        v.extend_from_slice(more);
        h.ok(&v)
    };
    let watched = "token object(s) of the watched keys";
    // The merge on by default: the plain twin and p2 are merged by nobody; the token position and p2 are not.
    let out = round(&mut h, "merge-plain", &[&pos, &p2], "30700", 30_650, [30_600, 30_700], &[]);
    assert!(out.contains("jobs keep,watch,take,exits,settle,merge,net") && out.contains("(one counterparty, signed by nobody)"), "{out}");
    assert!(!out.contains(watched), "{out}");
    let out = round(&mut h, "merge-token", &[&tp, &p2], "30700", 30_650, [30_600, 30_700], &[]);
    assert!(!out.contains("merge: ") && !out.contains("(one counterparty"), "the token position is no position the loop merges: {out}");
    assert!(out.contains(watched), "the loop watches the token position by its token duties: {out}");
    // The job sort: A out of the middle of the plain twin and q; nothing of the token position and q.
    let out = round(&mut h, "sort-plain", &[&pos, &q], "31350", 30_000, [31_200, 31_300], &["--jobs", "keep,sort"]);
    assert!(out.contains("sort: the out of") && out.contains("== position out"), "{out}");
    let out = round(&mut h, "sort-token", &[&tp, &q], "31350", 30_000, [31_200, 31_300], &["--jobs", "keep,sort"]);
    assert!(!out.contains("sort: the out of") && !out.contains("== position out") && out.contains(watched), "the token position is no position the out takes: {out}");
    // By hand.
    let out_script = h.obj(&lib.dir, "script-KpfBiOut", 30_050);
    for (long, short) in [(&tp, &q), (&q, &tp)] {
        let err = h.refused(&a, &["position", "out", "--long", long, "--short", short, "--price", "10", "--script", &out_script]);
        assert!(err.contains("`position out` with a token position is not built"), "{err}");
    }
    let merge = h.obj(&lib.dir, "script-KpfBiMerge", 30_050);
    let err = h.refused(&a, &["position", "merge", "--position", &p2, "--with", &tp, "--script", &merge]);
    assert!(err.contains("`position merge` with a token position is not built"), "{err}");
    let st = h.obj(&lib.dir, "script-KpfBiStateToken", 30_050);
    for (verb, key) in [("liquidate", &b), ("close", &a)] {
        let err = h.refused(&funder, &["position", verb, "--position", &tp, "--side", "a", "--prices", "4.6", "--token-price", "0.5", "--t0", "31000", "--key", key, "--script", &st]);
        assert!(err.contains("--prices (a price a market) of a token position is not built in T1"), "{verb}: {err}");
    }
}

fn tokens_state(f: &str) -> TokenState {
    TokenState::decode_redeem(&kpf_protocol::error::from_hex(read(f)["redeem"].as_str().unwrap()).unwrap()).unwrap()
}

fn public(key_file: &str) -> [u8; 32] {
    kpf_cli::keys::load(std::path::Path::new(key_file)).unwrap().public
}

/// The transaction's file a build wrote beside its objects.
fn tx_of(dir: &str) -> Value {
    let f = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("the transaction's file");
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

/// A token made whole to A, split with B, and each side's holding deposited as its own margin.
#[test]
fn a_token_made_split_and_deposited() {
    let mut w = world("token-made");
    let (ka, kb) = (public(&w.a), public(&w.b));
    let zero = Hash::from_bytes([0; 32]);
    let (d, out) = w.h.build(&w.funder, &["token", "create", "--amount", "150", "--to", &w.a]);
    assert!(out.contains("its whole supply, 150 units, one holding owned by") && out.contains("nobody can make more"), "{out}");
    let made = w.h.objs(&d, "tokens", 30_000);
    assert_eq!(made.len(), 1, "one holding");
    assert_eq!(tokens_state(&made[0]), TokenState::p2pk(150, ka, zero));
    let v = read(&made[0]);
    assert_eq!(v["amount"].as_u64().unwrap(), KAS, "a holding holds 1 KAS");
    let id = v["covenantId"].as_str().unwrap().to_string();
    assert_ne!(id, "0".repeat(64), "born under an id of its own");
    // The birth: its one token output under the id, input 0 the funder's coin, KOB's payload (`KOBG`, version 1, one
    // state of 112 bytes).
    let tx = tx_of(&d);
    let o = &tx["transaction"]["outputs"][0];
    assert_eq!((o["covenant"]["covenantId"].as_str().unwrap(), o["covenant"]["authorizingInput"].as_u64().unwrap()), (id.as_str(), 0));
    assert_eq!(tx["transaction"]["outputs"].as_array().unwrap().iter().filter(|o| !o["covenant"].is_null()).count(), 1);
    let payload = tx["transaction"]["payload"].as_str().unwrap();
    assert!(payload.starts_with("4b4f4247010170"), "KOB's payload of a birth: {}", &payload[..payload.len().min(16)]);
    assert_eq!(payload.len(), 2 * (7 + 112));

    // A sends B 40 of its 150 (A signs: it is not the funder).
    let (d2, out) = w.h.build(&w.funder, &["token", "send", "--tokens", &made[0], "--amount", "40", "--to", &w.b, "--key", &w.a]);
    assert!(out.contains("40 units of the holding go to") && out.contains("the 110 left back to its owner"), "{out}");
    let two = w.h.objs(&d2, "tokens", 30_100);
    assert_eq!(two.iter().map(|f| tokens_state(f)).collect::<Vec<_>>(), vec![TokenState::p2pk(40, kb, zero), TokenState::p2pk(110, ka, zero)], "output 0 the units sent, output 1 the rest");
    for f in &two {
        assert_eq!(read(f)["covenantId"].as_str().unwrap(), id, "the token's id");
    }

    // Each side's own tokens enter its margin: A's 100 of its 110 (the 10 back to it), and B's 40 on side B.
    w.tokens = two[1].clone();
    let (_, _, custody, _) = deposited(&mut w);
    let s = w.h.obj(&w.lib.dir, "script-KpfBiDepositToken", 30_050);
    let (d3, out) = w.h.build(&w.funder, &["position", "deposit-token", "--position", &w.pos, "--side", "b", "--tokens", &two[0], "--amount", "40", "--cap", "0.5", "--haircut", "3000", "--depth", "1000", "--key", &w.a, "--key", &w.b, "--script", &s]);
    assert!(out.contains("40 of the token enter side B's margin"), "{out}");
    assert_eq!(w.h.objs(&d3, "tokens", 30_700).len(), 1, "the vault's tokens alone: B's 40 entered whole");

    // B's 40 sent whole back to A: one holding, of A.
    let (d4, out) = w.h.build(&w.funder, &["token", "send", "--tokens", &two[0], "--amount", "40", "--to", &w.a, "--key", &w.b]);
    assert!(out.contains("40 units of the holding go to") && !out.contains("left back"), "{out}");
    let one = w.h.objs(&d4, "tokens", 30_200);
    assert_eq!(one.iter().map(|f| tokens_state(f)).collect::<Vec<_>>(), vec![TokenState::p2pk(40, ka, zero)]);

    // The vault's tokens are owned by its id: no key sends them.
    let err = w.h.refused(&w.funder.clone(), &["token", "send", "--tokens", &custody, "--amount", "1", "--to", &w.b.clone()]);
    assert!(err.contains("owned by a covenant id"), "{err}");
}

/// What `token create` and `token send` refuse.
#[test]
fn the_refusals_of_making_and_sending() {
    let mut w = world("token-made-refused");
    let (funder, a, b) = (w.funder.clone(), w.a.clone(), w.b.clone());
    for (amount, said) in [("0", "a token is born with 1 to"), ("3000000000000000000", "a token is born with 1 to")] {
        let err = w.h.refused(&funder, &["token", "create", "--amount", amount, "--to", &a]);
        assert!(err.contains(said), "{amount}: {err}");
    }
    let err = w.h.refused(&funder, &["token", "create", "--to", &a]);
    assert!(err.contains("--amount is required"), "{err}");
    let (d, _) = w.h.build(&funder, &["token", "create", "--amount", "150", "--to", &a]);
    let made = w.h.obj(&d, "tokens", 30_000);
    let err = w.h.refused(&funder, &["token", "send", "--tokens", &made, "--amount", "151", "--to", &b, "--key", &a]);
    assert!(err.contains("a send is of 1 to the 150 units the holding has"), "{err}");
    let err = w.h.refused(&funder, &["token", "send", "--tokens", &made, "--amount", "10", "--to", &b]);
    assert!(err.contains("the holding's owner signs its send"), "{err}");
    let err = w.h.refused(&funder, &["token", "send", "--tokens", &w.pos.clone(), "--amount", "10", "--to", &b, "--key", &a]);
    assert!(err.contains("not a holding of KOB's reference KCC-20 program"), "{err}");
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
        assert!(out.contains("132 scripts"), "{out}");
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        // (The genesis, the registry and the seven copies `library create` writes after them: the exit's three, the three
        // applies of a mark and of the 183 form, the sort's out. None of the five of token collateral is copied.)
        assert_eq!(txs.len(), 23, "the genesis, the registry and the twenty-one copies: {out}");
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
