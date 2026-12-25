//! Review A24I (docs/audit/REVIEW-A24I-fixes.md): the fixes of the loops' sends and of the purchase checks, attacked.
//! Each test shows the tool as it is.
#![allow(dead_code, unused_imports, non_snake_case)]

include!("a24i/world.rs");

/// The file of the copy of the dispute's script that `t` spends.
fn spends_a_copy(w: &W, t: &Transaction) -> Option<String> {
    files(&w.lib.dir, "-script-KpfStmtDisputeOpen.json").into_iter().find(|f| {
        let o = kpf_cli::files::ObjFile::load(f).unwrap();
        t.inputs.iter().any(|i| i.previous_outpoint == o.op)
    })
}

/// Rounds of A's loop against the false end, a stranger taking the copy from each dispute at a tenth over it, until the
/// loop sends none. The rates sent, and the last round's words.
fn outbid(tag: &str, est: Option<(f64, f64, f64, f64)>, more: &[&str]) -> (Vec<u64>, String, u64) {
    let w = world(tag, "10", 33_500);
    if let Some(x) = est {
        w.est(x);
    }
    let wa = w.folder("a-loop", &w.false_end(), 33_510);
    let (mut rates, mut out, mut n) = (vec![], String::new(), 0);
    let mut daa = 33_540;
    while daa < 34_090 {
        let args: Vec<&str> = ["--submit"].iter().chain(more).copied().collect();
        out = w.round(&w.a, &wa, daa, &args);
        let sent = w.submitted()[n..].to_vec();
        n += sent.len();
        // (The dispute; an answer chained on it dies with it.)
        let Some(d) = sent.iter().find(|t| spends_a_copy(&w, t).is_some()).cloned() else { break };
        rates.push(rate(&w, &d));
        w.node.lock().unwrap().waiting.clear();
        w.hold_file(&spends_a_copy(&w, &d).unwrap(), rates[rates.len() - 1] * 11 / 10);
        daa += 20;
    }
    (rates, out, daa)
}

/// The loop sends again at twice what it lost. A dispute is not held to the cap as an answer is, but refused above it: once
/// twice the lost rate passes `--fee-max`, no dispute of that statement is sent, though the estimate asks far less.
#[test]
fn auditA24I_1_a_dispute_outbid_is_refused_by_fee_max_for_good() {
    for (tag, est) in [("quiet", None), ("busy", Some((2_500.0, 2_500.0, 2_000.0, 60.0)))] {
        let (rates, out, daa) = outbid(tag, est, &[]);
        let why: Vec<&str> = out.lines().filter(|l| l.contains("--fee-max")).collect();
        println!("{tag}: rates {rates:?}; none sent at DAA {daa}, the last time to dispute 34,110: {why:?}");
        // (Refused for what it lost before, not for what landing asks: the estimate alone would pay a tenth of the cap or less.)
        assert!(daa < 34_000 && out.contains("over what holds or held its place") && out.contains("above --fee-max 1 KAS"), "{tag}: {out}");
    }
    let (rates, _, daa) = outbid("rich", None, &["--fee-max", "1000"]);
    println!("a fee-max of 1,000 KAS: rates {rates:?} until DAA {daa}");
}

/// Two holders who send their holds again the moment a copy is let go (here with no delay at all, the worst case): each
/// round lets go eight times and pays for each; the answer is never in, and no round asks more than the one before.
#[test]
fn auditA24I_2_holders_that_come_back_at_once() {
    let w = world("again", "10", 33_500);
    w.est((1_000.0, 1_000.0, 900.0, 8.0));
    let q = option_shield(&w);
    let dry = w.folder("a-dry", &q, 33_530);
    w.round(&w.a, &dry, 33_540, &[]);
    let names = answered_by(&w, &dry);
    let holds = w.hold(&names.iter().map(String::as_str).collect::<Vec<_>>(), 900);
    w.node.lock().unwrap().holders = holds.clone();
    let coins = w.h.p("many.json");
    std::fs::write(&coins, json!((0..30).map(|k| json!({ "txid": format!("{:064x}", 0xe000 + k), "index": 0, "amount": 1_000 * KAS, "daa": 30_000 })).collect::<Vec<_>>()).to_string()).unwrap();
    let wa = w.folder("a-loop", &q, 33_530);
    for daa in [33_540, 33_560] {
        let before = w.submitted().len();
        let out = w.round(&w.a, &wa, daa, &["--submit", "--funding", &coins]);
        let sent = w.submitted()[before..].to_vec();
        for l in out.lines().filter(|l| l.contains("not countered") || l.contains("tried again") || l.contains("not let go")).take(3) {
            println!("  {}", l.chars().take(420).collect::<String>());
        }
        // (The coins of the round are spent by what waits: the next has its own.)
        let next: Vec<_> = (0..30).map(|k| json!({ "txid": format!("{:064x}", 0xf000 + daa * 100 + k), "index": 0, "amount": 1_000 * KAS, "daa": 30_000 })).collect();
        std::fs::write(&coins, json!(next).to_string()).unwrap();
        let n = w.node.lock().unwrap();
        let own: Vec<_> = n.waiting.iter().filter(|t| holds.iter().all(|h| h.id() != t.id())).collect();
        println!("DAA {daa}: sent {}, waiting of the loop's {}, their fees {} sompi; let go {} times; answer in: {}", sent.len(), own.len(), own.iter().map(|t| n.fee_of(t)).sum::<u64>(), out.matches("let go: the copy").count(), own.iter().any(|t| t.inputs.len() > 2));
        assert_eq!(out.matches("let go: the copy").count(), 8);
        assert!(!own.iter().any(|t| t.inputs.len() > 2), "the answer is not in");
    }
}

/// The dispute at the command line by the position's own side, its file beside a `place.json` anybody wrote.
#[test]
fn auditA24I_3_a_folder_made_for_it_skips_who_wrote_the_registry() {
    let w = world("place", "10", 33_500);
    let copy = w.script("KpfStmtDisputePoint");
    let run = |dir: &str| {
        let f = format!("{dir}/{}", PathBuf::from(&w.stmt).file_name().unwrap().to_string_lossy());
        w.h.run(&["statement", "dispute", "--statement", &f, "--point", "2", "--script", &copy, "--funder", &w.a, "--funding", &w.coins, "--out-dir", &w.h.p("disputes")])
    };
    let bare = w.folder("bare", &w.stmt, 33_510);
    let (ok, _, err) = run(&bare);
    assert!(!ok && err.contains("give --lib GENESIS-tx.json"), "{err}");
    let made = w.folder("made", &w.stmt, 33_510);
    std::fs::write(format!("{made}/place.json"), "").unwrap();
    let (ok, out, err) = run(&made);
    println!("an empty place.json beside it: signed {ok}; the registry read: {}", out.contains("is of the registry"));
    assert!(ok, "{err}");
}

/// A side of an option position of 183 bytes handed over: the newcomer's own tool signs with no committee read and no price,
/// where that of a futures side and of a side facing a reserve refuses (decisions 386, 388, 434).
#[test]
fn auditA24I_4_a_newcomer_of_an_option_side_of_183_bytes_is_told_nothing() {
    use kpf_protocol::option_stmt::OptionObj;
    use kpf_protocol::options::{next_day_of, option_match, Series, CALL, DAY_DAA};
    let w = world("optside", "10", 33_500);
    let party = |k: &str| kpf_cli::keys::party(k, Network::Testnet10).unwrap();
    let kas = KAS as i64;
    let x = w.position();
    // (A committee nobody knows prices it.)
    let terms = kpf_protocol::bilateral::BilateralTerms { t: x.t, market: x.legs[0].market, committee: [0x66; 32], scale: kas, price_max: x.legs[0].price_max, dispute_period: x.dispute_period, bond_bps: x.bond_bps };
    let s = Series { terms, code: CALL, strike: 10 * kas, day: next_day_of(&terms.market, 40_000, DAY_DAA) };
    let n = 10 * kas;
    let order = |owner: [u8; 32], way: i64, margin: i64, cap: i64, seed: u8| kpf_protocol::bilateral::BilateralOrder { tpl: s.hash(), owner, direction: way, left: n, price: kas / 2, margin, tip: 0, counter_margin: 0, margin_cap: cap, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [seed; 8] };
    let (l, r) = (order(party(&w.a), 1, 520_000_000, 1_500, 1), order(party(&w.b), 2, 10 * kas, 0, 2));
    let p = option_match(&s, &l, l.value(), &r, r.value(), n, kas / 2, [30_000; 2]).expect("the match").position;
    let o = OptionObj::Position(p.clone());
    let f = w.stands(&w.stmt, "optpos", "option", o.kind(), o.hash(), o.encode(), p.pot() as u64, 31_000);
    let me = kpf_cli::keys::party(&w.stranger, Network::Testnet10).map(|k| kpf_protocol::error::to_hex(&k)).unwrap();
    let script = w.script("KpfBiHandOver");
    let part = w.h.p("part.json");
    let (ok, out, err) = w.h.run(&["position", "hand-over", "--position", &f, "--side", "a", "--to", &me, "--price", "50", "--daa", "34000", "--script", &script, "--lib-unchecked", "--registry-unchecked", "--funder", &w.stranger, "--funding", &w.coins, "--partial", &part]);
    assert!(ok, "{err}");
    assert!(!out.contains("WARNING: neither side was judged"), "not even said: {out}");
    assert!(std::path::Path::new(&part).is_file());
}
