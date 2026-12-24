//! T0 and the loop's token duties at the command line (docs/DESIGN-TOKEN-LIVE.md, "As built, T0" and "As built, the
//! loop's token duties"), from files, with no node: every transaction is verified in the script engine before its
//! files are written.
//!
//! The world is `token_cli.rs`'s: A long 10 at 10 against B, margins 20 KAS each, and 100 of A's tokens in A's margin at
//! a cap of 0.5 KAS and a haircut of 30 %.
//!
//! - `the_token_is_stated_from_its_log`: `position close --token-feed LOG` states the token at its log's reading of the
//!   statement's grid time (the same end as `--token-price` of that reading), at the cap where the log is above it;
//!   refused where the log has no reading of that time, or with both flags; `--feed-log` gives the market's time and
//!   price, and the token is read at that time.
//! - `the_loop_disputes_a_token_price`: B liquidates A stating the token at 0.1 KAS while its log says 0.5: A's loop
//!   judges the token row's price WRONG against the token's log and disputes the point 4, the hint and the legs in the
//!   dispute's payload; with the token's log missing, it disputes nothing and says why.
//! - `the_loop_disputes_and_answers_a_wrong_end`: an end that pays A a KAS less than the rule's: disputed at point 0 and
//!   answered WRONG at once, chained on the dispute.
//! - `the_loop_applies_and_pays_the_vault_note`: A's own close stood its period: A's loop applies it (its vault note of
//!   15 units written); the vault note, its vault and the vault's tokens in the folder: the loop pays it, 15 units to B
//!   and 85 back to A.
//! - `the_loop_answers_and_lapses_disputes_of_a_token_statement`: B disputes A's own close at its end: A's loop answers
//!   RIGHT; B disputes its token price: A's loop holds no committee's price and says so; past the period, the loop
//!   lapses the end's dispute.
//! - `a_member_signs_a_tokens_market`: `member run --token-market HEX` signs the token's market under the market file's
//!   committee.
//! - `the_loop_counters_a_shield_of_a_wrong_token_statement` (Z7): B states A's tokens at 0.1 KAS where their log reads
//!   0.5 and disputes its own end (a right point): A's loop answers the end RIGHT at once and disputes the token's price
//!   after it, chained on the statement that stands again.
//! - `a_late_token_statement_is_voided`: B's close landed 150 DAA after its time (the max delay 100): A's loop voids it,
//!   and so does `statement void` (KpfStmtVoid shown the token position): the token position again, its token leg kept,
//!   A's margin raised by a quarter of the rest of B's stake. One that landed in time is not voided.
//! - `the_loop_liquidates_a_token_position`: B's loop (job liquidate) at the market's reading of 5 KAS: A stands with its
//!   tokens at 0.5 KAS (their log), is liquidated whole with them at 0.1; with no log of the token's market, or none of
//!   that grid time, nothing is sent and why is said; at 9 KAS, where A stands with its tokens counting nothing, no log
//!   of the token's is asked.
//! - `the_loop_judges_answers_and_applies_a_token_withdrawal` (step T3.1): B's withdrawal at 8.2 stating A's tokens at
//!   0.5 where their log says 0.01 (A then below its line: B liquidates it instead): A's loop disputes the token's price
//!   (point 4); the same withdrawal stating 0.01 (forged: the tool refuses it): its end disputed and answered WRONG at once
//!   by `KpfBiAnswerWithdrawToken`; B's right withdrawal at 8 applied by B's loop after its period (the token position as
//!   it goes on), and A's tokens leaving at 10.5 applied (the plain position and the vault note of every unit back).

#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::error::{from_hex, to_hex};
use kpf_protocol::kob::TokenState;
use kpf_protocol::thin::{Out, Outs};
use kpf_protocol::token::TokenObj;
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;
const TOKEN_ID: [u8; 32] = [0x7c; 32];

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

struct World {
    h: H,
    funder: String,
    a: String,
    b: String,
    lib: Lib,
    market: String,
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
    World { h, funder, a, b, lib, market, pos, tokens }
}

/// A's 100 tokens in A's margin, cap 0.5, haircut 30 %: the token position's file, the vault's, the vault's tokens', and
/// the token's market (its name, as the deposit says it).
fn deposited(w: &mut World) -> (String, String, String, String) {
    deposited_of(w, "100", "0.5")
}

/// The same of `amount` tokens at the cap `cap`.
fn deposited_of(w: &mut World, amount: &str, cap: &str) -> (String, String, String, String) {
    let s = w.h.obj(&w.lib.dir, "script-KpfBiDepositToken", 30_050);
    let (d, out) = w.h.build(&w.funder, &["position", "deposit-token", "--position", &w.pos, "--tokens", &w.tokens, "--amount", amount, "--cap", cap, "--haircut", "3000", "--depth", "1000", "--key", &w.a, "--key", &w.b, "--script", &s]);
    let tp = w.h.obj(&d, "token-position", 30_700);
    let vault = w.h.obj(&d, "vault", 30_700);
    let toks = w.h.objs(&d, "tokens", 30_700);
    let TokenObj::Position(t) = token_of(&tp) else { panic!("a token position") };
    let m = to_hex(&t.tl.market);
    assert!(out.contains(&format!("the token's market (its name, of the token): {m}")) && out.contains(&format!("--feed-log {m}=FILE")), "{out}");
    (tp, vault, toks[0].clone(), m)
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

/// One round of the loop of A's key over `dir` at `daa`.
fn looped(w: &mut World, dir: &str, daa: &str, more: &[&str]) -> (bool, String, String) {
    let a = w.a.clone();
    looped_as(w, &a, dir, daa, more)
}

/// One round of the loop of the key `key` over `dir` at `daa`.
fn looped_as(w: &mut World, key: &str, dir: &str, daa: &str, more: &[&str]) -> (bool, String, String) {
    let coins = w.h.funding_at(1_000, 30_000);
    let mut args: Vec<&str> = vec!["executor", "run", "--dir", dir, "--keys", key, "--scripts", &w.lib.dir, "--daa", daa, "--rounds", "1", "--funder", &w.funder, "--funding", &coins, "--out-dir", dir];
    args.extend_from_slice(more);
    w.h.run(&args)
}

#[test]
fn the_token_is_stated_from_its_log() {
    let mut w = world("t0-feed");
    let (tp, _, _, _) = deposited(&mut w);
    let st = w.h.obj(&w.lib.dir, "script-KpfBiStateToken", 30_050);
    let tlog = log(&w.h, "token.jsonl", &[(30_900, "0.6"), (31_000, "0.45"), (31_100, "0.7"), (31_000, "0.4")]);
    // The reading of 31,000 (the last line of it): 0.4 KAS. The same end as --token-price 0.4.
    let (_, by_log) = w.h.build(&w.funder, &["position", "close", "--position", &tp, "--side", "a", "--price", "7.5", "--token-feed", &tlog, "--t0", "31000", "--key", &w.a, "--script", &st]);
    assert!(by_log.contains(&format!("the token's price at DAA 31000, read from {tlog}: 0.4 KAS")) && !by_log.contains("stated at its cap"), "{by_log}");
    let (_, by_hand) = w.h.build(&w.funder, &["position", "close", "--position", &tp, "--side", "a", "--price", "7.5", "--token-price", "0.4", "--t0", "31000", "--key", &w.a, "--script", &st]);
    let end = |o: &str| o.lines().find(|l| l.starts_with("the position ends")).unwrap_or("").to_string();
    assert!(!end(&by_log).is_empty() && end(&by_log) == end(&by_hand), "{by_log}\n{by_hand}");
    // 5 KAS owed beyond A's coins at 0.4 less 30 %: 0.28 a unit, 18 units.
    assert!(by_log.contains("pays side B 18 units"), "{by_log}");
    // Above the cap: stated at the cap (a price above it is wrong at its row).
    let (_, out) = w.h.build(&w.funder, &["position", "close", "--position", &tp, "--side", "a", "--price", "7.5", "--token-feed", &tlog, "--t0", "31100", "--key", &w.a, "--script", &st]);
    assert!(out.contains("0.7 KAS; stated at its cap of 0.5 KAS") && out.contains("pays side B 15 units"), "{out}");
    // No reading of the time: refused; both flags: refused.
    let err = w.h.refused(&w.funder.clone(), &["position", "close", "--position", &tp, "--side", "a", "--price", "7.5", "--token-feed", &tlog, "--t0", "31200", "--key", &w.a.clone(), "--script", &st]);
    assert!(err.contains("has no reading of the grid time 31200") && err.contains("its newest of DAA 31100"), "{err}");
    let err = w.h.refused(&w.funder.clone(), &["position", "close", "--position", &tp, "--side", "a", "--price", "7.5", "--token-feed", &tlog, "--token-price", "0.4", "--t0", "31000", "--key", &w.a.clone(), "--script", &st]);
    assert!(err.contains("not both"), "{err}");
    let err = w.h.refused(&w.funder.clone(), &["position", "close", "--position", &tp, "--side", "a", "--price", "7.5", "--t0", "31000", "--key", &w.a.clone(), "--script", &st]);
    assert!(err.contains("give the token's price: --token-feed FILE"), "{err}");
    // The market's time and price from its log (--feed-log), the token's read at that time.
    let mlog = log(&w.h, "market.jsonl", &[(30_900, "7.4"), (31_000, "7.5")]);
    let (_, out) = w.h.build(&w.funder, &["position", "close", "--position", &tp, "--side", "a", "--feed-log", &mlog, "--token-feed", &tlog, "--key", &w.a, "--script", &st]);
    assert!(out.contains("the token's price at DAA 31000") && end(&out) == end(&by_hand), "{out}");
}

#[test]
fn the_loop_disputes_a_token_price() {
    let mut w = world("t1-loop-price");
    let (tp, _, _, tm) = deposited(&mut w);
    let st = w.h.obj(&w.lib.dir, "script-KpfBiStateToken", 30_050);
    // B states A below its line with the token at 0.1 KAS (TK 7 KAS): at 6 A's coins are 20 KAS short.
    let (d, out) = w.h.build(&w.funder, &["position", "liquidate", "--position", &tp, "--side", "a", "--price", "6", "--token-price", "0.1", "--t0", "31000", "--key", &w.b, "--script", &st]);
    assert!(out.contains("the token counts 7 KAS"), "{out}");
    let lie = w.h.obj(&d, "token-statement", 31_050);
    let mlog = log(&w.h, "market.jsonl", &[(31_000, "6")]);
    let tlog = log(&w.h, "token.jsonl", &[(31_000, "0.5")]);
    let dir = folder(&w.h, "wa", &[&lie]);
    let fm = format!("{}={mlog}", w.market);
    let ft = format!("{tm}={tlog}");
    let (ok, out, err) = looped(&mut w, &dir, "31060", &["--feed-log", &fm, "--feed-log", &ft]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("1 token object(s) of the watched keys"), "{out}");
    assert!(out.contains("WRONG: a liquidation") && out.contains("of a token position by side B of DAA 31000: the token's price: its price 0.1 KAS is beyond") && out.contains("(point 4)"), "{out}");
    assert!(out.contains("dispute: the point 4 of the token statement") && out.contains("== statement dispute") && out.contains("its price is answered with the committee's citation"), "{out}");
    // The dispute's file: the point 4, of B's statement; its payload the hint of the token's market and the legs.
    let q = std::fs::read_dir(format!("{dir}/dry-run")).unwrap().map(|e| e.unwrap().path().display().to_string()).find(|p| p.ends_with("-disputed-token-statement.json")).expect("the dispute's file");
    let TokenObj::Pointed { q: p, on, .. } = token_of(&q) else { panic!("a disputed token statement") };
    assert_eq!((p.point, on.tl.market), (4, from_hex(&tm).unwrap().try_into().unwrap()));
    let tx = std::fs::read_dir(format!("{dir}/dry-run")).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("the transaction's file");
    let tx: Value = serde_json::from_str(&std::fs::read_to_string(tx).unwrap()).unwrap();
    let payload = tx["transaction"]["payload"].as_str().unwrap();
    assert!(payload.starts_with(&to_hex(b"kpf-ask-1")) && payload.contains(&tm), "the hint names the token's market");
    // Without the token's log: nothing disputed, and why said.
    let dir2 = folder(&w.h, "wa2", &[&lie]);
    let (ok, out, _) = looped(&mut w, &dir2, "31060", &["--feed-log", &fm]);
    assert!(ok && !out.contains("== statement dispute") && out.contains(&format!("has no log of its own (--feed-log {tm}=FILE, the token's log")), "{out}");
    // A log of no market said never judges the token: refused where the folder holds a token position.
    let (ok, _, err) = looped(&mut w, &dir2, "31060", &["--feed-log", &mlog]);
    assert!(!ok && err.contains("names no market, and the folder holds positions of 2 markets"), "{err}");
    // A's own close counting its token at 0.5 where its log says 0 (nothing sells at its depth): B's loop disputes it.
    let (d, _) = w.h.build(&w.funder, &["position", "close", "--position", &tp, "--side", "a", "--price", "9.5", "--token-price", "0.5", "--t0", "31000", "--key", &w.a, "--script", &st]);
    let mine = w.h.obj(&d, "token-statement", 31_050);
    let mlog2 = log(&w.h, "market2.jsonl", &[(31_000, "9.5")]);
    let tzero = log(&w.h, "token0.jsonl", &[(31_000, "0")]);
    let dir3 = folder(&w.h, "wb", &[&mine]);
    let (fm2, ft0) = (format!("{}={mlog2}", w.market), format!("{tm}={tzero}"));
    let b = w.b.clone();
    let (ok, out, err) = looped_as(&mut w, &b, &dir3, "31060", &["--feed-log", &fm2, "--feed-log", &ft0]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("WRONG: a close alone (kind 4) of a token position by side A of DAA 31000: the token's price: its price 0.5 KAS is beyond") && out.contains("dispute: the point 4 of the token statement"), "{out}");
}

#[test]
fn the_loop_disputes_and_answers_a_wrong_end() {
    let mut w = world("t1-loop-end");
    let (tp, _, _, tm) = deposited(&mut w);
    let st = w.h.obj(&w.lib.dir, "script-KpfBiStateToken", 30_050);
    let (d, _) = w.h.build(&w.funder, &["position", "close", "--position", &tp, "--side", "b", "--price", "11", "--token-price", "0.5", "--t0", "31000", "--key", &w.b, "--script", &st]);
    let right = w.h.obj(&d, "token-statement", 31_050);
    // B's close with A paid a KAS less, B a KAS more: the end not the rule's.
    let v = read(&right);
    let TokenObj::Statement { on, st: s, said, u } = token_of(&right) else { panic!("a statement") };
    let mut list: Vec<Out> = s.outs.list().to_vec();
    let ia = list.iter().position(|o| o.key && o.to == on.x.a_key).unwrap();
    let ib = list.iter().position(|o| o.key && o.to == on.x.b_key).unwrap();
    list[ia].value -= KAS as i64;
    list[ib].value += KAS as i64;
    let notes: Vec<bool> = (0..list.len()).map(|i| s.outs.is_note(i)).collect();
    let outs = Outs::with_notes(&list.iter().copied().zip(notes).collect::<Vec<_>>()).unwrap();
    let lie = TokenObj::Statement { on: on.clone(), st: kpf_protocol::thin::Statement { outs, ..s }, said, u };
    let path = w.h.p("lie.json");
    write_token(&v, &lie, &path);
    let mlog = log(&w.h, "market.jsonl", &[(31_000, "11")]);
    let tlog = log(&w.h, "token.jsonl", &[(31_000, "0.5")]);
    let dir = folder(&w.h, "wa", &[&path]);
    let (fm, ft) = (format!("{}={mlog}", w.market), format!("{tm}={tlog}"));
    let (ok, out, err) = looped(&mut w, &dir, "31060", &["--feed-log", &fm, "--feed-log", &ft]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("its end is not the rule's at its own prices") && out.contains("(point 0)"), "{out}");
    assert!(out.contains("dispute: the point 0 of the token statement") && out.contains("answer, chained on the dispute: the point 0 of the token statement is WRONG"), "{out}");
    assert_eq!(out.matches("not submitted").count(), 2, "the dispute and its answer: {out}");
    // The right end of B's: judged right whole, nothing sent.
    let dir2 = folder(&w.h, "wa2", &[&right]);
    let (ok, out, _) = looped(&mut w, &dir2, "31060", &["--feed-log", &fm, "--feed-log", &ft]);
    assert!(ok && !out.contains("WRONG: a close") && !out.contains("== statement dispute"), "{out}");
}

#[test]
fn the_loop_applies_and_pays_the_vault_note() {
    let mut w = world("t1-loop-keep");
    let (tp, vault, custody, _) = deposited(&mut w);
    let st = w.h.obj(&w.lib.dir, "script-KpfBiStateToken", 30_050);
    let (d, _) = w.h.build(&w.funder, &["position", "close", "--position", &tp, "--side", "a", "--price", "7.5", "--token-price", "0.5", "--t0", "31000", "--key", &w.a, "--script", &st]);
    let stmt = w.h.obj(&d, "token-statement", 31_050);
    let dir = folder(&w.h, "wa", &[&stmt]);
    // Within its period: nothing; after it, applied.
    let (ok, out, _) = looped(&mut w, &dir, "31600", &["--jobs", "keep"]);
    assert!(ok && !out.contains("apply:"), "{out}");
    let (ok, out, err) = looped(&mut w, &dir, "31700", &["--jobs", "keep"]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("stood its dispute period (your own); its vault note pays 15 units to") && out.contains("== statement apply"), "{out}");
    let note = w.h.obj(&format!("{dir}/dry-run"), "vault-note", 31_720);
    // The vault note in a folder without its vault: not paid, and why.
    let d2 = folder(&w.h, "wp0", &[&note]);
    let (ok, out, _) = looped(&mut w, &d2, "31800", &["--jobs", "keep"]);
    assert!(ok && out.contains("is not paid: its vault") && !out.contains("== vault pay"), "{out}");
    // With the vault and its tokens (and A's change beside them, not taken for them): paid.
    let toks = w.h.objs(&std::path::Path::new(&custody).parent().unwrap().display().to_string(), "tokens", 30_700);
    let mut files = vec![note.as_str(), vault.as_str()];
    files.extend(toks.iter().map(String::as_str));
    let d3 = folder(&w.h, "wp", &files);
    let (ok, out, err) = looped(&mut w, &d3, "31800", &["--jobs", "keep"]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("vault pay:") && out.contains(": 15 units to") && out.contains("85 back to") && out.contains("== vault pay"), "{out}");
    let paid: Vec<TokenState> = w.h.objs(&format!("{d3}/dry-run"), "tokens", 31_900).iter().map(|f| TokenState::decode_redeem(&from_hex(read(f)["redeem"].as_str().unwrap()).unwrap()).unwrap()).collect();
    let (ka, kb) = (public(&w.a), public(&w.b));
    assert_eq!(paid, vec![TokenState::p2pk(15, kb, Hash::from_bytes([0; 32])), TokenState::p2pk(85, ka, Hash::from_bytes([0; 32]))]);
}

#[test]
fn the_loop_answers_and_lapses_disputes_of_a_token_statement() {
    let mut w = world("t1-loop-answer");
    let (tp, _, _, tm) = deposited(&mut w);
    let st = w.h.obj(&w.lib.dir, "script-KpfBiStateToken", 30_050);
    let (d, _) = w.h.build(&w.funder, &["position", "close", "--position", &tp, "--side", "a", "--price", "7.5", "--token-price", "0.5", "--t0", "31000", "--key", &w.a, "--script", &st]);
    let stmt = w.h.obj(&d, "token-statement", 31_050);
    let dsp = w.h.obj(&w.lib.dir, "script-KpfStmtDisputePoint", 30_050);
    // (B disputes, B funding: the disputer is the funder's key, and the loop's funder is another.)
    let (d0, _) = w.h.build(&w.b, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--point", "0", "--script", &dsp]);
    let q0 = w.h.obj(&d0, "disputed-token-statement", 31_100);
    let (d4, _) = w.h.build(&w.b, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--point", "4", "--script", &dsp]);
    let q4 = w.h.obj(&d4, "disputed-token-statement", 31_100);
    let mlog = log(&w.h, "market.jsonl", &[(31_000, "7.5")]);
    let tlog = log(&w.h, "token.jsonl", &[(31_000, "0.5")]);
    let (fm, ft) = (format!("{}={mlog}", w.market), format!("{tm}={tlog}"));
    // Its end disputed by B: answered RIGHT.
    let dir = folder(&w.h, "wa", &[&q0]);
    let (ok, out, err) = looped(&mut w, &dir, "32300", &["--feed-log", &fm, "--feed-log", &ft]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("answer: the point 0 of the token statement is RIGHT") && out.contains("== statement answer"), "{out}");
    // Its token price disputed by B: answered by a committee's citation the loop does not hold: said.
    let dir4 = folder(&w.h, "wa4", &[&q4]);
    let (ok, out, _) = looped(&mut w, &dir4, "31150", &["--feed-log", &fm, "--feed-log", &ft]);
    assert!(ok && out.contains("the token's price of") && out.contains("(point 4) is disputed and not answered") && !out.contains("== statement answer"), "{out}");
    // Past P_PRICE, nobody answered: lapsed.
    let dir2 = folder(&w.h, "wl", &[&q0]);
    let (ok, out, err) = looped(&mut w, &dir2, "32900", &["--jobs", "keep"]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("lapse: nobody answered the point 0 of the token statement") && out.contains("== statement lapse"), "{out}");
}

#[test]
fn a_member_signs_a_tokens_market() {
    let mut w = world("t1-member");
    let (_, _, _, tm) = deposited(&mut w);
    let member = w.h.key("member");
    let dir = w.h.p("signed");
    let out = w.h.ok(&["member", "run", "--market", &w.market, "--token-market", &tm, "--key", &member, "--price", "0.45", "--daa", "31020", "--once", "--dir", &dir]);
    assert!(out.contains("--token-market: the member signs the token's market") && out.contains(&format!("signing market {}", &tm[..16])), "{out}");
    let f = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with(".json")).expect("a signed price");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
    assert_eq!((v["market"].as_str().unwrap(), v["t0"].as_i64().unwrap(), v["price"].as_i64().unwrap()), (tm.as_str(), 31_000, 45_000_000));
    let (ok, _, err) = w.h.run(&["member", "run", "--market", &w.market, "--token-market", "xyz", "--key", &member, "--price", "0.45", "--daa", "31020", "--once", "--dir", &dir]);
    assert!(!ok && err.contains("--token-market HEX"), "{err}");
}

/// The files of a kind the loop wrote in `dir`'s `dry-run/` (`{tx}-out{i}-{kind}.json`, the kind whole).
fn written(dir: &str, kind: &str) -> Vec<String> {
    let want = format!("{kind}.json");
    let of = |p: &std::path::Path| p.file_name().and_then(|n| n.to_str()).and_then(|n| n.split_once("-out")).and_then(|(_, r)| r.split_once('-')).is_some_and(|(_, k)| k == want);
    let mut v: Vec<String> = std::fs::read_dir(format!("{dir}/dry-run")).map(|rd| rd.map(|e| e.unwrap().path()).filter(|p| of(p)).map(|p| p.display().to_string()).collect()).unwrap_or_default();
    v.sort();
    v
}

#[test]
fn the_loop_counters_a_shield_of_a_wrong_token_statement() {
    let mut w = world("t1-loop-shield");
    let (tp, _, _, tm) = deposited(&mut w);
    let st = w.h.obj(&w.lib.dir, "script-KpfBiStateToken", 30_050);
    // B liquidates A stating A's tokens at 0.1 KAS (TK 7 KAS): wrong at the token's price (point 4), its log reading 0.5.
    let (d, _) = w.h.build(&w.funder, &["position", "liquidate", "--position", &tp, "--side", "a", "--price", "6", "--token-price", "0.1", "--t0", "31000", "--key", &w.b, "--script", &st]);
    let lie = w.h.obj(&d, "token-statement", 31_050);
    let TokenObj::Statement { st: stated, .. } = token_of(&lie) else { panic!("a statement") };
    // B disputes its own end (right at its own prices: a shield), B's key funding the dispute.
    let dsp = w.h.obj(&w.lib.dir, "script-KpfStmtDisputePoint", 30_050);
    let (dq, _) = w.h.build(&w.b, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &lie, "--point", "0", "--script", &dsp]);
    let shield = w.h.obj(&dq, "disputed-token-statement", 31_060);
    let mlog = log(&w.h, "market.jsonl", &[(31_000, "6")]);
    let tlog = log(&w.h, "token.jsonl", &[(31_000, "0.5")]);
    let (fm, ft) = (format!("{}={mlog}", w.market), format!("{tm}={tlog}"));
    let dir = folder(&w.h, "wa", &[&shield]);
    let (ok, out, err) = looped(&mut w, &dir, "31100", &["--feed-log", &fm, "--feed-log", &ft]);
    assert!(ok, "{err}\n{out}");
    // (Decision 357 of docs/DESIGN-STAKE-CAP.md: its wrong point 4 is a price, answered WRONG within the shield's dispute by
    // the committee's note, cited or written from the members' prices; with none of them in reach here, said, and tried
    // again each round.)
    assert!(out.contains("a SHIELD: the point 0 of a wrong token statement is disputed (by its own stater)") && out.contains("its wrong point 4 is answered WRONG within that dispute") && out.contains("was not countered:"), "{out}");
    assert!(!out.contains("== statement dispute") && !out.contains("== statement answer"), "{out}");
    let _ = (stated, written(&dir, "token-statement"));
}

#[test]
fn a_late_token_statement_is_voided() {
    let mut w = world("t1-loop-void");
    let (tp, _, _, _) = deposited(&mut w);
    let st = w.h.obj(&w.lib.dir, "script-KpfBiStateToken", 30_050);
    let (d, _) = w.h.build(&w.funder, &["position", "close", "--position", &tp, "--side", "b", "--price", "11", "--token-price", "0.5", "--t0", "31000", "--key", &w.b, "--script", &st]);
    // Landed at 31,150: 150 DAA after its time, beyond the max delay of 100.
    let late = w.h.obj(&d, "token-statement", 31_150);
    let TokenObj::Statement { on, st: s, .. } = token_of(&late) else { panic!("a statement") };
    // (Kind 4: the stake is the bond; 0.1 KAS to whoever voids it, a quarter of the rest into A's margin.)
    let credit = (s.bond - 10_000_000) / 4;
    let dir = folder(&w.h, "wa", &[&late]);
    let (ok, out, err) = looped(&mut w, &dir, "31200", &["--jobs", "keep"]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("void: ") && out.contains("beyond its max delay (its time 31000 and 100 DAA)") && out.contains("the token position again") && out.contains("== statement void"), "{out}");
    assert!(!out.contains("is not built") && !out.contains("== statement apply") && out.contains("no alarm"), "{out}");
    let again = written(&dir, "token-position");
    assert_eq!(again.len(), 1, "{again:?}");
    let TokenObj::Position(p) = token_of(&again[0]) else { panic!("a token position") };
    assert_eq!(p.tl, on.tl);
    assert_eq!((p.x.a_margin, p.x.b_margin), (on.x.a_margin + credit, on.x.b_margin));
    assert!(credit > 0);
    // At the command line, by anyone: the same position.
    let vs = w.h.obj(&w.lib.dir, "script-KpfStmtVoid", 30_050);
    let (dv, out) = w.h.build(&w.funder, &["statement", "void", "--statement", &late, "--script", &vs]);
    assert!(out.contains("ended as void: the token position again") && out.contains("== statement void"), "{out}");
    let again2 = w.h.obj(&dv, "token-position", 31_250);
    assert_eq!(token_of(&again2), TokenObj::Position(p));
    // Landed in time: not voided, at the command line or by the loop.
    let in_time = w.h.obj(&d, "token-statement", 31_050);
    let err = w.h.refused(&w.funder.clone(), &["statement", "void", "--statement", &in_time, "--script", &vs]);
    assert!(err.contains("landed in time"), "{err}");
    let dir2 = folder(&w.h, "wb", &[&in_time]);
    let (ok, out, _) = looped(&mut w, &dir2, "31200", &["--jobs", "keep"]);
    assert!(ok && !out.contains("void: ") && !out.contains("== statement void"), "{out}");
}

#[test]
fn the_loop_liquidates_a_token_position() {
    let mut w = world("t1-loop-liq");
    let (tp, _, _, tm) = deposited(&mut w);
    let b = w.b.clone();
    let mlog = log(&w.h, "market.jsonl", &[(31_000, "5")]);
    let fm = format!("{}={mlog}", w.market);
    let t5 = log(&w.h, "token5.jsonl", &[(31_000, "0.5")]);
    let t1 = log(&w.h, "token1.jsonl", &[(31_000, "0.1")]);
    let t9 = log(&w.h, "token9.jsonl", &[(30_900, "0.1")]);
    let (ft5, ft1, ft9) = (format!("{tm}={t5}"), format!("{tm}={t1}"), format!("{tm}={t9}"));
    let base = |ft: &str| -> Vec<String> { ["--jobs", "liquidate", "--key", &b, "--bond-max", "100", "--feed-log", &fm, "--feed-log", ft].iter().map(|s| s.to_string()).collect() };
    // At 5 KAS with its tokens at 0.5 (TK 35 KAS) A stands: nothing sent.
    let d5 = folder(&w.h, "w5", &[&tp]);
    let args = base(&ft5);
    let (ok, out, err) = looped_as(&mut w, &b, &d5, "31030", &args.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(ok, "{err}\n{out}");
    assert!(!out.contains("liquidate: side A") && !out.contains("== position liquidate") && out.contains("no alarm"), "{out}");
    // With its tokens at 0.1 (TK 7 KAS): liquidated whole, at the readings moved against B by 12 basis points.
    let d1 = folder(&w.h, "w1", &[&tp]);
    let args = base(&ft1);
    let (ok, out, err) = looped_as(&mut w, &b, &d1, "31030", &args.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("liquidate: side A of the token position") && out.contains("at 5.006 KAS, its token counted at 0.10012 KAS (grid time 31000"), "{out}");
    assert!(out.contains("== position liquidate") && out.contains("pays side B 100 units") && out.contains("no alarm"), "{out}");
    let stmt = written(&d1, "token-statement");
    assert_eq!(stmt.len(), 1, "{stmt:?}");
    let TokenObj::Statement { st: s, said, u, .. } = token_of(&stmt[0]) else { panic!("a statement") };
    let tk = kpf_protocol::thin::PosWithdraw::read(&said).unwrap();
    assert_eq!((s.kind, s.t0, s.stater_key, u), (3, 31_000, public(&b), 100));
    assert_eq!(tk.rows.iter().map(|r| r.a).collect::<Vec<_>>(), vec![500_600_000, 10_012_000]);
    // No log of the token's market: nothing sent, said.
    let d0 = folder(&w.h, "w0", &[&tp]);
    let (ok, out, err) = looped_as(&mut w, &b, &d0, "31030", &["--jobs", "liquidate", "--key", &b, "--bond-max", "100", "--feed-log", &fm]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains(&format!("the token's market {}", &tm[..16])) && out.contains("has no log") && !out.contains("== position liquidate"), "{out}");
    // At 9 KAS A stands with its tokens counted at nothing: no log of the token's is asked, and nothing is said.
    let m9 = log(&w.h, "market9.jsonl", &[(31_000, "9")]);
    let fm9 = format!("{}={m9}", w.market);
    let (ok, out, err) = looped_as(&mut w, &b, &d0, "31030", &["--jobs", "liquidate", "--key", &b, "--bond-max", "100", "--feed-log", &fm9]);
    assert!(ok && out.contains("no alarm") && !out.contains("== position liquidate"), "{err}\n{out}");
    // A token log with no reading of the grid time 31000 yet: nothing sent, said.
    let d9 = folder(&w.h, "w9", &[&tp]);
    let args = base(&ft9);
    let (ok, out, err) = looped_as(&mut w, &b, &d9, "31030", &args.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("no reading of the grid time 31000") && !out.contains("== position liquidate"), "{out}");
}

/// H4 (docs/DESIGN-H3-H4.md, 3): A a little below its line on its tokens: B's loop states a step, not the whole; A's loop
/// judges it right; applied, the position goes on, and the part's note is paid out of the vault by A's loop before A's own
/// close's note, and by hand. A whole liquidation at the same prices is refused by the tool, and disputed at point 0 and
/// answered WRONG by A's loop.
#[test]
fn the_loop_steps_a_token_position() {
    let mut w = world("h4-loop-step");
    // 1,000 tokens that count 0.035 KAS each: at 100 of 0.35 a unit is more than the tolerance of the notional, and the whole
    // is right.
    w.tokens = tokens_file(&mut w.h, &w.a, 1_500);
    let (tp, vault, custody, tm) = deposited_of(&mut w, "1000", "0.05");
    let (a, b, funder) = (w.a.clone(), w.b.clone(), w.funder.clone());
    let mlog = log(&w.h, "market.jsonl", &[(31_000, "5")]);
    let tlog = log(&w.h, "token.jsonl", &[(31_000, "0.0455")]);
    let (fm, ft) = (format!("{}={mlog}", w.market), format!("{tm}={tlog}"));
    let d = folder(&w.h, "wb", &[&tp]);
    let (ok, out, err) = looped_as(&mut w, &b, &d, "31030", &["--jobs", "liquidate", "--key", &b, "--bond-max", "100", "--feed-log", &fm, "--feed-log", &ft]);
    assert!(ok, "{err}\n{out}");
    let stmt = written(&d, "token-statement");
    assert_eq!(stmt.len(), 1, "{out}");
    let stmt = [w.h.obj(&format!("{d}/dry-run"), "token-statement", 31_010)];
    let TokenObj::Statement { on, st: s, said, .. } = token_of(&stmt[0]) else { panic!("a statement") };
    let tk = kpf_protocol::thin::PosWithdraw::read(&said).unwrap();
    assert!(s.kind == 3 && tk.cut() > 0 && tk.cut_k() == 1 && s.stater_key == public(&b), "a step: {out}");
    let (after, note) = on.step_after(&tk, s.t0).unwrap();
    let note = note.expect("A's 20 KAS do not pay its loss of 50 on the whole: units go");
    // The whole at the same prices: refused by the tool.
    let TokenObj::Position(t) = token_of(&tp) else { panic!("a token position") };
    let held = read(&tp)["amount"].as_u64().unwrap() as i64;
    let prices: Vec<i64> = tk.rows.iter().map(|r| r.a).collect();
    assert_eq!(t.whole_refused(1, &t.trace_at(&prices[..1], prices[1], 31_000)), Some(true), "a step can be stated");
    // A's loop: the step is right at its own prices.
    let da = folder(&w.h, "wa", &[&stmt[0]]);
    let (ok, out, err) = looped(&mut w, &da, "31060", &["--feed-log", &fm, "--feed-log", &ft]);
    assert!(ok && !out.contains("WRONG") && !out.contains("== statement dispute"), "{err}\n{out}");
    // The whole B's own tool does not build, written by hand: disputed at point 0 and answered WRONG by A's loop.
    let kb = public(&b);
    let on3 = t.bound_by(3, 1, 31_000, &kb);
    let rows = t.trace_cut_at(&prices[..1], prices[1], 31_000, 0, 0);
    let whole = kpf_protocol::thin::PosWithdraw::of_cut(1, 0, rows, 0, 0, 0);
    {
        let (e, right) = on3.core(3, 1, 0, &whole.rows, &kb).expect("counted");
        assert!(!right, "the whole is wrong at its own prices");
        let outs = on3.end_outs(&e, &kb).expect("its outputs");
        let whole = kpf_protocol::thin::PosWithdraw { amount: e.fee, ..whole };
        let st = kpf_protocol::thin::Statement { position: on3.hash(), arg: whole.arg(), outs, bond: s.bond, held, ..s };
        let path = w.h.p("whole.json");
        write_token(&read(&stmt[0]), &TokenObj::Statement { on: on3, st, said: whole.said(), u: e.u }, &path);
        let dw = folder(&w.h, "ww", &[&path]);
        let (ok, out, err) = looped(&mut w, &dw, "31060", &["--feed-log", &fm, "--feed-log", &ft]);
        assert!(ok, "{err}\n{out}");
        assert!(out.contains("(point 0)") && out.contains("is WRONG") && out.contains("KpfBiAnswerCloseToken"), "{out}");
    }
    // Applied by A's loop after its period: the position goes on, and the part's note.
    let (ok, out, err) = looped_as(&mut w, &b, &da, "31700", &["--jobs", "keep"]);
    assert!(ok && out.contains("== statement apply"), "{err}\n{out}");
    let next = w.h.obj(&format!("{da}/dry-run"), "token-position", 31_720);
    let TokenObj::Position(n) = token_of(&next) else { panic!("a token position") };
    assert_eq!(n, after);
    assert_eq!(n.tl.amount, 1_000 - note.v);
    let part = w.h.obj(&format!("{da}/dry-run"), "vault-part-note", 31_720);
    assert_eq!(token_of(&part), TokenObj::Part(note));
    // A closes what goes on: its end's note waits for the part's, whose vault holds more tokens than it says.
    let st = w.h.obj(&w.lib.dir, "script-KpfBiStateToken", 30_050);
    let (d, _) = w.h.build(&funder, &["position", "close", "--position", &next, "--side", "a", "--price", "5", "--token-price", "0.05", "--t0", "32000", "--key", &a, "--script", &st]);
    let stmt = w.h.obj(&d, "token-statement", 32_050);
    let dk = folder(&w.h, "wk", &[&stmt]);
    let (ok, out, err) = looped(&mut w, &dk, "32700", &["--jobs", "keep"]);
    assert!(ok && out.contains("== statement apply"), "{err}\n{out}");
    let end = w.h.obj(&format!("{dk}/dry-run"), "vault-note", 32_720);
    let toks = w.h.objs(&std::path::Path::new(&custody).parent().unwrap().display().to_string(), "tokens", 30_700);
    let mut files = vec![end.as_str(), part.as_str(), vault.as_str()];
    files.extend(toks.iter().map(String::as_str));
    let dp = folder(&w.h, "wp", &files);
    let (ok, out, err) = looped(&mut w, &dp, "32800", &["--jobs", "keep"]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains(&format!("{} units to", note.v)) && out.contains("for a step; the vault goes on with") && out.contains("== vault pay"), "the part's first: {out}");
    // By hand: the part's, then the end's out of the vault that went on.
    let (sp, sw) = (w.h.obj(&w.lib.dir, "script-KpfBiPayVaultPart", 30_050), w.h.obj(&w.lib.dir, "script-KpfBiPayVaultWhole", 30_050));
    let err = w.h.refused(&funder, &["vault", "pay", "--vault", &vault, "--note", &end, "--tokens", &custody, "--script", &sw]);
    assert!(!err.is_empty());
    let (d, out) = w.h.build(&funder, &["vault", "pay", "--vault", &vault, "--note", &part, "--tokens", &custody, "--script", &sp]);
    assert!(out.contains("the vault pays the note of a part") && out.contains(&format!("goes on with {}", 1_000 - note.v)), "{out}");
    let next_vault = w.h.obj(&d, "vault", 32_900);
    let left: Vec<String> = w.h.objs(&d, "tokens", 32_900);
    let theirs = left.iter().find(|f| TokenState::decode_redeem(&from_hex(read(f)["redeem"].as_str().unwrap()).unwrap()).unwrap().amount == 1_000 - note.v).expect("the vault's").clone();
    w.h.build(&funder, &["vault", "pay", "--vault", &next_vault, "--note", &end, "--tokens", &theirs, "--script", &sw]);
}

/// Step T3.1: the loop's duties on a withdrawal of a token position (judged, disputed, answered, applied).
#[test]
fn the_loop_judges_answers_and_applies_a_token_withdrawal() {
    let mut w = world("t3-loop-withdraw");
    let (tp, _, _, tm) = deposited(&mut w);
    let st = w.h.obj(&w.lib.dir, "script-KpfBiStateTokenTake", 30_050);
    let funder = w.funder.clone();
    // B's withdrawal at 8.2, A's tokens at 0.5 (A's 2 KAS and TK 35 above its line of 3.69): right at its own prices.
    let (d, out) = w.h.build(&funder, &["position", "withdraw", "--position", &tp, "--side", "b", "--price", "8.2", "--token-price", "0.5", "--t0", "31000", "--key", &w.b, "--script", &st]);
    assert!(out.contains("side B withdraws 33 KAS"), "{out}");
    let at_half = w.h.obj(&d, "token-statement", 31_050);
    let mlog = log(&w.h, "market.jsonl", &[(31_000, "8.2")]);
    let tlog = log(&w.h, "token.jsonl", &[(31_000, "0.01")]);
    let (fm, ft) = (format!("{}={mlog}", w.market), format!("{tm}={tlog}"));
    // A's loop: the token's log says 0.01, so the price of point 4 is beyond what a citation would prove.
    let dir = folder(&w.h, "wa", &[&at_half]);
    let (ok, out, err) = looped(&mut w, &dir, "31060", &["--feed-log", &fm, "--feed-log", &ft]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("of a token position by side B of DAA 31000: the token's price") && out.contains("(point 4)") && out.contains("dispute: the point 4 of the token statement"), "{out}");
    // The same withdrawal stating the token at 0.01: its end is not the rule's (A below its line on its tokens).
    let TokenObj::Position(t) = token_of(&tp) else { panic!("a token position") };
    let held = read(&tp)["amount"].as_u64().unwrap() as i64;
    let rows = t.trace_cut_at(&[820_000_000], 1_000_000, 31_000, 0, 0);
    let tk = kpf_protocol::thin::PosWithdraw::of_cut(1 + 1, 33 * KAS as i64, rows, 0, 0, 0);
    assert!(t.take(2, 33 * KAS as i64, &[820_000_000], 1_000_000, 31_000, held, 0, 0, false).is_err(), "the tool refuses it");
    let kb = public(&w.b);
    let on = t.bound_by(2, 2, 31_000, &kb);
    let s = kpf_protocol::thin::Statement { position: on.hash(), dispute_period: t.x.dispute_period, max_delay: t.x.t.late_daa, kind: 2, t0: 31_000, arg: tk.arg(), outs: t.take_outs(&tk, 31_000, held).unwrap(), bond: t.bond_of(2), stater_key: kb, held };
    let path = w.h.p("lie.json");
    write_token(&read(&at_half), &TokenObj::Statement { on, st: s, said: tk.said(), u: 0 }, &path);
    let dir = folder(&w.h, "wa2", &[&path]);
    let (ok, out, err) = looped(&mut w, &dir, "31060", &["--feed-log", &fm, "--feed-log", &ft]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("its end is not the rule's at its own prices") && out.contains("(point 0)"), "{out}");
    assert!(out.contains("answer, chained on the dispute: the point 0 of the token statement is WRONG") && out.contains("KpfBiAnswerWithdrawToken"), "{out}");
    // B's right withdrawal at 8 (A's coins gone, its tokens at 0.5): applied after its period, the token position going on.
    let (d, _) = w.h.build(&funder, &["position", "withdraw", "--position", &tp, "--side", "b", "--price", "8", "--token-price", "0.5", "--t0", "31000", "--key", &w.b, "--script", &st]);
    let right = w.h.obj(&d, "token-statement", 31_050);
    let dir = folder(&w.h, "wk", &[&right]);
    // (B's own loop: a counterparty's statement is applied at a time of the loop's own drawing.)
    let b = w.b.clone();
    let (ok, out, err) = looped_as(&mut w, &b, &dir, "31700", &["--jobs", "keep"]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("stood its dispute period (your own)") && out.contains("the token position goes on") && out.contains("== statement apply"), "{out}");
    let TokenObj::Position(after) = token_of(&w.h.obj(&format!("{dir}/dry-run"), "token-position", 31_720)) else { panic!("a token position") };
    assert_eq!((after.x.a_margin, after.x.b_margin), (0, 5 * KAS as i64));
    // A's tokens leaving at 10.5: applied by A's loop, the plain position and the vault note written.
    let (d, _) = w.h.build(&funder, &["position", "withdraw", "--position", &tp, "--side", "a", "--token-out", "--price", "10.5", "--token-price", "0.5", "--t0", "31000", "--key", &w.a, "--script", &st]);
    let left = w.h.obj(&d, "token-statement", 31_050);
    let dir = folder(&w.h, "wo", &[&left]);
    let (ok, out, err) = looped(&mut w, &dir, "31700", &["--jobs", "keep"]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("the token leg left") && out.contains("== statement apply"), "{out}");
    assert_eq!(w.h.objs(&format!("{dir}/dry-run"), "bilateral-position", 31_720).len(), 1, "the plain position after");
    let TokenObj::Note(n) = token_of(&w.h.obj(&format!("{dir}/dry-run"), "vault-note", 31_720)) else { panic!("a vault note") };
    assert_eq!((n.u, n.owner), (0, public(&w.a)), "every unit back to A");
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
