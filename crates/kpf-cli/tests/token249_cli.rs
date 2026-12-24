//! Token collateral on the 249 form at the command line and in the loop (docs/DESIGN-TOKEN-LIVE.md, step T2, "As built,
//! T2"), from files, with no node: every transaction is verified in the script engine before its files are written.
//!
//! The world: B's reserve of 300 KAS, A long 10 at 10 in the position with a margin of 20 KAS against B behind it (a
//! match of A's order and B's), and 100 of A's tokens added to A's margin at a cap of 0.5 KAS and a haircut of 30 %.
//!
//! - `a_token_leg_on_the_249_form`: the deposit (both keys, B's its reserve owner's; B's reserve not spent); A closes at
//!   7.5 owing 5 KAS beyond its coins: its 20 KAS into B's note, 15 units to B's key; applied (the vault note and B's
//!   note written), B's note applied to B's reserve by `reserve apply-note`, the vault note paid 15 to B and 85 back.
//! - `a_liquidation_and_a_win_249`: B liquidates A at 4.6 (98 units); its end disputed and answered RIGHT by
//!   `KpfBiAnswerCloseTokenBehind`. A wins at 13: its note asks B's reserve 30 KAS, more than the position holds, so
//!   its close shows B's reserve (`--reserve`), refused without it.
//! - `the_refusals_249`: the token of the side behind; a close by both; a liquidation of the side behind; a stranger's
//!   close of the side behind an uncalled reserve.
//! - `the_loop_on_the_249_form`: A's loop disputes B's liquidation stating A's token at 0.1 where its log reads 0.5; A's
//!   loop applies A's own close, writing the vault note and B's note; B's loop liquidates A whole at 5 KAS with its
//!   tokens at 0.1.
//! - `a_late_statement_voided_249`: B's close landed beyond its max delay, voided by A's loop and by `statement void`.
//! - `a_hand_over_249` (step T3.3): A's side handed to C with its tokens (`KpfBiHandOverTokenBehind`, A's key and C's);
//!   B's side refused (behind), and a withdrawal of a token position of the 249 form refused, said.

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

struct World {
    h: H,
    funder: String,
    a: String,
    b: String,
    lib: Lib,
    market: String,
    /// The position of 249 bytes, and B's reserve after the match.
    pos: String,
    rb: String,
    tokens: String,
}

/// B's reserve opened; B's order behind it and A's in the position matched: A long 10 at 10, its margin 20 KAS.
fn world(tag: &str) -> World {
    let mut h = H::new(tag);
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 4, &[]);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&b, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let rb = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--reserve", &rb, "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(&a, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
    let long = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &rb, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
    let pos = h.obj(&d, "either-position", 30_300);
    let rb = h.obj(&d, "either-reserve", 30_300);
    let tokens = tokens_file(&mut h, &a, 150);
    World { h, funder, a, b, lib, market, pos, rb, tokens }
}

/// A's 100 tokens in A's margin, cap 0.5, haircut 30 %: the token position's file, the vault's, the vault's tokens', and
/// the token's market.
fn deposited(w: &mut World) -> (String, String, String, String) {
    let s = w.h.obj(&w.lib.dir, "script-KpfBiDepositTokenBehind", 30_050);
    let (d, out) = w.h.build(&w.funder, &["position", "deposit-token", "--position", &w.pos, "--tokens", &w.tokens, "--amount", "100", "--cap", "0.5", "--haircut", "3000", "--depth", "1000", "--key", &w.a, "--key", &w.b, "--script", &s]);
    assert!(out.contains("100 of the token enter side A's margin") && out.contains("35 KAS at the cap") && out.contains("the 249 form: side B keeps its margin behind its reserve, which is neither spent nor changed"), "{out}");
    let tp = w.h.obj(&d, "token-position", 30_700);
    let vault = w.h.obj(&d, "vault", 30_700);
    let toks = w.h.objs(&d, "tokens", 30_700);
    let TokenObj::Position(t) = token_of(&tp) else { panic!("a token position") };
    assert!(t.on_249() && t.behind(2) && !t.behind(1) && t.tl.side == 1, "A's token, B behind");
    assert_eq!(read(&tp)["amount"].as_u64().unwrap(), 22 * KAS, "A's margin, B's least and 1 KAS for the vault note");
    (tp, vault, toks[0].clone(), to_hex(&t.tl.market))
}

/// The deposit, A's close at 7.5 (5 KAS owed beyond its coins: 15 units to B's key), its apply, B's note applied to B's
/// reserve, the vault note paid.
#[test]
fn a_token_leg_on_the_249_form() {
    let mut w = world("t2-vault");
    let (tp, vault, custody, _) = deposited(&mut w);
    let st = w.h.obj(&w.lib.dir, "script-KpfBiStateTokenBehind", 30_050);
    let (d, out) = w.h.build(&w.funder, &["position", "close", "--position", &tp, "--side", "a", "--price", "7.5", "--token-price", "0.5", "--t0", "31000", "--key", &w.a, "--script", &st]);
    assert!(out.contains("side A owes 5 KAS beyond its coins") && out.contains("side B's reserve's note holds 21 KAS (its least and side A's coins) and asks it 0 KAS") && out.contains("the vault note pays side B 15 units") && out.contains("side A the 85 left of 100"), "{out}");
    let stmt = w.h.obj(&d, "token-statement", 31_050);
    let apply = w.h.obj(&w.lib.dir, "script-KpfStmtApply", 30_050);
    let (d3, out) = w.h.build(&w.funder, &["statement", "apply", "--statement", &stmt, "--script", &apply]);
    assert!(out.contains("its vault note pays 15 units") && out.contains("the note of side B's reserve, holding 21 KAS, asking 0 KAS"), "{out}");
    let note = w.h.obj(&d3, "vault-note", 31_700);
    let bnote = w.h.obj(&d3, "either-note", 31_700);
    let pay_b = w.h.obj(&w.lib.dir, "script-KpfResApplyLeftBilateral", 30_050);
    let (_, out) = w.h.build(&w.funder, &["reserve", "apply-note", "--note", &bnote, "--reserve", &w.rb.clone(), "--script", &pay_b]);
    assert!(out.contains("its rows are empty"), "{out}");
    let pay = w.h.obj(&w.lib.dir, "script-KpfBiPayVaultNote", 30_050);
    let (d4, out) = w.h.build(&w.funder, &["vault", "pay", "--vault", &vault, "--note", &note, "--tokens", &custody, "--script", &pay]);
    assert!(out.contains("15 units to") && out.contains("85 back to"), "{out}");
    let paid: Vec<TokenState> = w.h.objs(&d4, "tokens", 31_800).iter().map(|f| TokenState::decode_redeem(&from_hex(read(f)["redeem"].as_str().unwrap()).unwrap()).unwrap()).collect();
    assert_eq!(paid, vec![TokenState::p2pk(15, public(&w.b), Hash::from_bytes([0; 32])), TokenState::p2pk(85, public(&w.a), Hash::from_bytes([0; 32]))], "15 units to B's key, its reserve's owner's");
}

/// B liquidates A at 4.6 (34.23 KAS owed beyond A's coins, 98 units), answered RIGHT; A's win at 13 shows B's reserve.
#[test]
fn a_liquidation_and_a_win_249() {
    let mut w = world("t2-liq");
    let (tp, _, _, _) = deposited(&mut w);
    let st = w.h.obj(&w.lib.dir, "script-KpfBiStateTokenBehind", 30_050);
    let (d, out) = w.h.build(&w.funder, &["position", "liquidate", "--position", &tp, "--side", "a", "--price", "4.6", "--token-price", "0.5", "--t0", "31000", "--key", &w.b, "--script", &st]);
    assert!(out.contains("side A owes 34.23 KAS beyond its coins (the fee of 0.23 KAS among it, 0 paid in coins)") && out.contains("the vault note pays side B 98 units"), "{out}");
    let stmt = w.h.obj(&d, "token-statement", 31_050);
    let dsp = w.h.obj(&w.lib.dir, "script-KpfStmtDisputePoint", 30_050);
    let (d2, _) = w.h.build(&w.funder, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--point", "0", "--key", &w.a, "--script", &dsp]);
    let q = w.h.obj(&d2, "disputed-token-statement", 31_100);
    let ans = w.h.obj(&w.lib.dir, "script-KpfBiAnswerCloseTokenBehind", 30_050);
    let (_, out) = w.h.build(&w.funder, &["statement", "answer", "--statement", &q, "--script", &ans]);
    assert!(out.contains("the point 0 is RIGHT"), "{out}");
    // A wins at 13: its note asks B's reserve 30 KAS, more than the 22 the position holds: shown, else refused.
    let err = w.h.refused(&w.funder.clone(), &["position", "close", "--position", &tp, "--side", "a", "--price", "13", "--token-price", "0.5", "--t0", "31000", "--key", &w.a.clone(), "--script", &st]);
    assert!(err.contains("the end's note asks side B's reserve more than this position holds") && err.contains("--reserve FILE"), "{err}");
    let (d, out) = w.h.build(&w.funder, &["position", "close", "--lib-unchecked", "--registry-unchecked", "--position", &tp, "--side", "a", "--price", "13", "--token-price", "0.5", "--t0", "31000", "--key", &w.a, "--reserve", &w.rb.clone(), "--script", &st]);
    assert!(out.contains("showing side B's reserve") && out.contains("asks it 30 KAS for side A's key") && out.contains("side A is paid 20 KAS"), "{out}");
    let again = w.h.obj(&d, "either-reserve", 31_050);
    assert_eq!(read(&again)["redeem"], read(&w.rb)["redeem"], "the reserve shown, written again as it was");
}

/// What the tool refuses of a token position of the 249 form.
#[test]
fn the_refusals_249() {
    let mut w = world("t2-refused");
    let s = w.h.obj(&w.lib.dir, "script-KpfBiDepositTokenBehind", 30_050);
    let (pos, tokens, a, b, funder) = (w.pos.clone(), w.tokens.clone(), w.a.clone(), w.b.clone(), w.funder.clone());
    let err = w.h.refused(&funder, &["position", "deposit-token", "--position", &pos, "--tokens", &tokens, "--amount", "100", "--cap", "0.5", "--haircut", "3000", "--depth", "1000", "--side", "b", "--key", &a, "--key", &b, "--script", &s]);
    assert!(err.contains("on the 249 form the token is the margin of the side in the position, side A"), "{err}");
    let (tp, _, _, _) = deposited(&mut w);
    let st = w.h.obj(&w.lib.dir, "script-KpfBiStateTokenBehind", 30_050);
    let err = w.h.refused(&funder, &["position", "close", "--both", "--position", &tp, "--key", &a, "--key", &b]);
    assert!(err.contains("a close by both of a token position"), "{err}");
    let err = w.h.refused(&funder, &["position", "liquidate", "--position", &tp, "--side", "b", "--price", "15", "--token-price", "0.5", "--t0", "31000", "--key", &a, "--script", &st]);
    assert!(err.contains("a side behind is never liquidated"), "{err}");
    let rb = w.rb.clone();
    // (A stranger pays here: whose object it is is read first, `origin_cli.rs`.)
    let err = w.h.refused(&funder, &["position", "close", "--position", &tp, "--side", "b", "--price", "10", "--token-price", "0.5", "--t0", "31000", "--reserve", &rb, "--script", &st]);
    assert!(err.contains("give --lib GENESIS-tx.json"), "{err}");
    let err = w.h.refused(&funder, &["position", "close", "--lib-unchecked", "--registry-unchecked", "--position", &tp, "--side", "b", "--price", "10", "--token-price", "0.5", "--t0", "31000", "--reserve", &rb, "--script", &st]);
    assert!(err.contains("called where a stranger closes"), "{err}");
    let err = w.h.refused(&funder, &["position", "liquidate", "--position", &tp, "--side", "a", "--price", "4.6", "--token-price", "0.5", "--t0", "31000", "--reserve", &rb, "--script", &st]);
    assert!(err.contains("never a liquidation"), "{err}");
}

/// Step T3.3 on the 249 form: A's side to C with its tokens; the side behind is not handed over; no withdrawal.
#[test]
fn a_hand_over_249() {
    let mut w = world("t3-hand-249");
    let (tp, _, _, _) = deposited(&mut w);
    let c = w.h.key("c");
    let funder = w.funder.clone();
    let ho = w.h.obj(&w.lib.dir, "script-KpfBiHandOverTokenBehind", 30_050);
    let (d, out) = w.h.build(&funder, &["position", "hand-over", "--position", &tp, "--side", "a", "--to", &c, "--key", &w.a, "--key", &c, "--script", &ho]);
    assert!(out.contains("the side goes with its 100 tokens"), "{out}");
    let TokenObj::Position(t) = token_of(&w.h.obj(&d, "token-position", 30_900)) else { panic!("a token position") };
    assert_eq!((t.x.a_key, t.tl.amount, t.on_249()), (public(&c), 100, true), "C at A's place, the token leg and B's reserve kept");
    let err = w.h.refused(&funder, &["position", "hand-over", "--position", &tp, "--side", "b", "--to", &c, "--key", &w.b, "--key", &c, "--script", &ho]);
    assert!(err.contains("not the side behind"), "{err}");
    let err = w.h.refused(&funder, &["position", "withdraw", "--position", &tp, "--side", "a", "--price", "10", "--token-price", "0.5", "--t0", "31000", "--key", &w.a]);
    assert!(err.contains("a withdrawal of a token position of the 249 form is not built"), "{err}");
}

/// The loop's token duties on the 249 form: a lie on the token's price disputed, an end applied with its two notes, a
/// liquidation by the side behind's loop.
#[test]
fn the_loop_on_the_249_form() {
    let mut w = world("t2-loop");
    let (tp, _, _, tm) = deposited(&mut w);
    let st = w.h.obj(&w.lib.dir, "script-KpfBiStateTokenBehind", 30_050);
    // B liquidates A at 6 stating A's token at 0.1 (TK 7 KAS) where its log reads 0.5: A's loop disputes the point 4.
    let (d, out) = w.h.build(&w.funder, &["position", "liquidate", "--position", &tp, "--side", "a", "--price", "6", "--token-price", "0.1", "--t0", "31000", "--key", &w.b, "--script", &st]);
    assert!(out.contains("the token counts 7 KAS"), "{out}");
    let lie = w.h.obj(&d, "token-statement", 31_050);
    let mlog = log(&w.h, "market.jsonl", &[(31_000, "6")]);
    let tlog = log(&w.h, "token.jsonl", &[(31_000, "0.5")]);
    let dir = folder(&w.h, "wa", &[&lie]);
    let (fm, ft) = (format!("{}={mlog}", w.market), format!("{tm}={tlog}"));
    let a = w.a.clone();
    let (ok, out, err) = looped_as(&mut w, &a, &dir, "31060", &["--feed-log", &fm, "--feed-log", &ft]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("1 token object(s) of the watched keys") && out.contains("WRONG: a liquidation") && out.contains("the token's price: its price 0.1 KAS is beyond") && out.contains("(point 4)"), "{out}");
    assert!(out.contains("dispute: the point 4 of the token statement") && out.contains("== statement dispute"), "{out}");
    // A's own close at 7.5 stood its period: A's loop applies it, the vault note and B's note written.
    let (d, _) = w.h.build(&w.funder, &["position", "close", "--position", &tp, "--side", "a", "--price", "7.5", "--token-price", "0.5", "--t0", "31000", "--key", &w.a, "--script", &st]);
    let stmt = w.h.obj(&d, "token-statement", 31_050);
    let dir = folder(&w.h, "wk", &[&stmt]);
    let (ok, out, err) = looped_as(&mut w, &a, &dir, "31700", &["--jobs", "keep"]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("stood its dispute period (your own); its vault note pays 15 units") && out.contains("its note of side B's reserve asks 0 KAS and brings it 21 KAS") && out.contains("== statement apply"), "{out}");
    assert_eq!((written(&dir, "vault-note").len(), written(&dir, "either-note").len()), (1, 1), "the vault note and B's note written");
    // B's loop (job liquidate) at the market's 5 KAS, A's tokens at 0.1: liquidated whole, every unit to B's key.
    let b = w.b.clone();
    let m5 = log(&w.h, "market5.jsonl", &[(31_000, "5")]);
    let t1 = log(&w.h, "token1.jsonl", &[(31_000, "0.1")]);
    let (fm5, ft1) = (format!("{}={m5}", w.market), format!("{tm}={t1}"));
    let d1 = folder(&w.h, "wl", &[&tp]);
    let (ok, out, err) = looped_as(&mut w, &b, &d1, "31030", &["--jobs", "liquidate", "--key", &b, "--bond-max", "100", "--feed-log", &fm5, "--feed-log", &ft1]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("liquidate: side A of the token position") && out.contains("== position liquidate") && out.contains("the vault note pays side B 100 units"), "{out}");
    let s = written(&d1, "token-statement");
    assert_eq!(s.len(), 1, "{s:?}");
    let TokenObj::Statement { st: x, u, .. } = token_of(&s[0]) else { panic!("a statement") };
    assert_eq!((x.kind, x.stater_key, u), (3, public(&b), 100));
    // A's loop at the same readings does not liquidate B, behind.
    let d2 = folder(&w.h, "wl2", &[&tp]);
    let (ok, out, _) = looped_as(&mut w, &a, &d2, "31030", &["--jobs", "liquidate", "--key", &a, "--bond-max", "100", "--feed-log", &fm5, "--feed-log", &ft1]);
    assert!(ok && !out.contains("== position liquidate"), "{out}");
}

/// B's close at 11 landed 150 DAA after its time (the max delay 100): A's loop voids it, and so does `statement void`
/// (`KpfStmtVoid` shown the 282 bytes of the token position): the token position again, its token leg and B's reserve
/// kept, A's margin raised by a quarter of the rest of the stake the script reads of those bytes (the position's own
/// bond: the fifth of TK at the cap goes back to the stater).
#[test]
fn a_late_statement_voided_249() {
    let mut w = world("t2-void");
    let (tp, _, _, _) = deposited(&mut w);
    let st = w.h.obj(&w.lib.dir, "script-KpfBiStateTokenBehind", 30_050);
    let (d, _) = w.h.build(&w.funder, &["position", "close", "--position", &tp, "--side", "b", "--price", "11", "--token-price", "0.5", "--t0", "31000", "--key", &w.b, "--script", &st]);
    let late = w.h.obj(&d, "token-statement", 31_150);
    let TokenObj::Statement { on, st: s, .. } = token_of(&late) else { panic!("a statement") };
    let credit = (s.bond - 10_000_000) / 4;
    let dir = folder(&w.h, "wv", &[&late]);
    let a = w.a.clone();
    let (ok, out, err) = looped_as(&mut w, &a, &dir, "31200", &["--jobs", "keep"]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("void: ") && out.contains("the token position again") && out.contains("== statement void") && !out.contains("== statement apply"), "{out}");
    let again = written(&dir, "token-position");
    assert_eq!(again.len(), 1, "{again:?}");
    let TokenObj::Position(p) = token_of(&again[0]) else { panic!("a token position") };
    assert_eq!((p.tl, p.sids), (on.tl, on.sids));
    // (KpfStmtVoid reads the stake of a statement on the 249 form from the 282 bytes shown: the position's own bond, not the
    // fifth of what the token counts at its cap, which goes back to the stater with the rest of its bond.)
    assert_eq!(p, on.voided(&s, 31_150), "the model's void");
    assert!(p.x.a_margin > on.x.a_margin && p.x.a_margin - on.x.a_margin < credit && p.x.b_margin == 0, "A's margin raised by a quarter of the rest of the position's own stake");
    let vs = w.h.obj(&w.lib.dir, "script-KpfStmtVoid", 30_050);
    let (dv, out) = w.h.build(&w.funder, &["statement", "void", "--statement", &late, "--script", &vs]);
    assert!(out.contains("ended as void: the token position again"), "{out}");
    assert_eq!(token_of(&w.h.obj(&dv, "token-position", 31_250)), TokenObj::Position(p));
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64
}

/// A feed's log: one line a (tick, price), read now.
fn log(h: &H, name: &str, lines: &[(u64, &str)]) -> String {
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

/// One round of the loop of the key `key` over `dir` at `daa`.
fn looped_as(w: &mut World, key: &str, dir: &str, daa: &str, more: &[&str]) -> (bool, String, String) {
    let coins = w.h.funding_at(1_000, 30_000);
    let mut args: Vec<&str> = vec!["executor", "run", "--dir", dir, "--keys", key, "--scripts", &w.lib.dir, "--daa", daa, "--rounds", "1", "--funder", &w.funder, "--funding", &coins, "--out-dir", dir];
    args.extend_from_slice(more);
    w.h.run(&args)
}

/// The files of `kind` a loop wrote in its folder's `dry-run`.
fn written(dir: &str, kind: &str) -> Vec<String> {
    let want = format!("{kind}.json");
    let of = |p: &std::path::Path| p.file_name().and_then(|n| n.to_str()).and_then(|n| n.split_once("-out")).and_then(|(_, r)| r.split_once('-')).is_some_and(|(_, k)| k == want);
    let mut v: Vec<String> = std::fs::read_dir(format!("{dir}/dry-run")).map(|rd| rd.map(|e| e.unwrap().path()).filter(|p| of(p)).map(|p| p.display().to_string()).collect()).unwrap_or_default();
    v.sort();
    v
}

// ------------------------------------------------------------------------------------------- the harness

fn public(key_file: &str) -> [u8; 32] {
    kpf_cli::keys::load(std::path::Path::new(key_file)).unwrap().public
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
