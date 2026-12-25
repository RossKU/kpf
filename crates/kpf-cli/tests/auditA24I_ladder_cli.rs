//! Review A24I (docs/audit/REVIEW-A24I-fixes.md): the fixes of the loops' sends and of the purchase checks, attacked;
//! the review's tests, turned by its fixes (decisions 450 to 453 of docs/DESIGN-STAKE-CAP.md).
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

/// Review A24I-1, TURNED (decision 450). The loop sends a displaced dispute again at twice what it lost. Before, once twice
/// that passed `--fee-max` the dispute was refused, each round to the end of its window. Now the wish is held to
/// `--fee-max`, whatever the bound: a dispute goes out every round to the last, at the most it may pay and no more.
#[test]
fn auditA24I_1_a_dispute_outbid_is_sent_to_the_end_of_its_window() {
    for (tag, est) in [("quiet", None), ("busy", Some((2_500.0, 2_500.0, 2_000.0, 60.0)))] {
        let (rates, out, daa) = outbid(tag, est, &[]);
        println!("{tag}: rates {rates:?} until DAA {daa}");
        assert!(daa >= 34_090 && !out.contains("above --fee-max"), "{tag}: {out}");
        assert_eq!(rates.len(), 28, "one a round");
        let top = *rates.iter().max().unwrap();
        assert!(rates[0] >= 100 && top > 15_000 && rates[20..].iter().all(|r| *r == top || *r + 2 >= top), "{tag}: at the most it may pay: {rates:?}");
    }
}

/// The factor falls back (decision 450): a dispute displaced twice and then left in its place for a round, or not
/// displaced for `LOST_DAA`, is priced by the estimate alone when it is next sent.
#[test]
fn auditA24I_1_what_was_lost_is_forgotten_once_the_place_is_kept() {
    let w = world("falls", "10", 33_500);
    let q = w.shielded(&w.false_end());
    let wa = w.folder("a-loop", &q, 33_530);
    let send = |daa: u64| {
        w.round(&w.a, &wa, daa, &["--submit"]);
        let v = w.submitted();
        (v.len(), rate(&w, v.last().unwrap()))
    };
    assert_eq!(send(33_540), (1, 100));
    w.node.lock().unwrap().waiting.clear();
    assert_eq!(send(33_560), (2, 200), "lost once");
    assert_eq!(send(33_580).0, 2, "it waits in its place");
    w.node.lock().unwrap().waiting.clear();
    assert_eq!(send(33_600), (3, 400), "lost again, at what it paid");
    // (A hold gone and long past: the loop started again well after its last send.)
    w.node.lock().unwrap().waiting.clear();
    let state = format!("{wa}/watch-state.json");
    let mut v = read(&state);
    v["raised"] = json!([]);
    std::fs::write(&state, v.to_string()).unwrap();
    assert_eq!(send(34_600), (4, 100), "nothing kept of it: the estimate alone");
}

/// Review A24I-3, TURNED (decision 451). Two holders who send their holds again the moment a copy is let go. Before, each
/// round let go eight times, paid for each, and the answer never got in. Now, after two retakings, the `library copy`
/// that takes the copy is left standing and the answer goes on the copy it wrote: in, in the first round, a copy more in
/// the library, once. What letting go pays is said, and held to one `--fee-max` a round and four a send.
#[test]
fn auditA24I_3_a_copy_taken_again_twice_is_left_standing() {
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
    // (The control, and the cap: a --fee-max that pays for two lettings go and not for the copy that would stand.)
    let small = w.folder("a-small", &q, 33_530);
    let out = w.round(&w.a, &small, 33_540, &["--funding", &coins, "--submit", "--fee-max", "0.09"]);
    assert_eq!(out.matches("let go: the copy").count(), 2, "{out}");
    assert!(out.contains("passes what it may (--fee-max, 0.09 KAS, a round, and 4 times it a send)"), "{out}");
    let state = read(&format!("{small}/watch-state.json"));
    assert!(state["letGo"][0]["spent"].as_u64().unwrap() > 3_000_000, "kept for the rounds after: {}", state["letGo"]);
    {
        let mut n = w.node.lock().unwrap();
        n.waiting = holds.clone();
    }
    let before = w.submitted().len();
    let wa = w.folder("a-loop", &q, 33_530);
    let coins2 = w.h.p("more.json");
    std::fs::write(&coins2, json!((0..30).map(|k| json!({ "txid": format!("{:064x}", 0xf000 + k), "index": 0, "amount": 1_000 * KAS, "daa": 30_000 })).collect::<Vec<_>>()).to_string()).unwrap();
    let out = w.round(&w.a, &wa, 33_540, &["--submit", "--funding", &coins2]);
    for l in out.lines().filter(|l| l.contains("letting held copies go") || l.contains("left standing")) {
        println!("  {}", l.chars().take(330).collect::<String>());
    }
    assert_eq!(out.matches("let go: the copy").count(), 2, "{out}");
    assert!(out.contains("is left standing, and the send goes on the copy it wrote") && !out.contains("was not countered"), "{out}");
    let n = w.node.lock().unwrap();
    let answer = n.waiting.iter().find(|t| t.inputs.len() > 3 || t.inputs.len() > 2 && t.outputs[0].covenant.is_some() && t.inputs.iter().any(|i| holds[1].inputs[0].previous_outpoint == i.previous_outpoint)).expect("the answer waits");
    let stood: Vec<_> = n.waiting.iter().filter(|t| answer.inputs.iter().any(|i| i.previous_outpoint.transaction_id == t.id())).collect();
    assert_eq!(stood.len(), 1, "chained on the copy left standing");
    assert!(w_sent(&n, before) >= 4, "the two let go, the one that stands, the answer");
}

fn w_sent(n: &Fake, before: usize) -> usize {
    n.submitted.len() - before
}

/// Review A24I-4, TURNED (decision 453). The dispute at the command line by the position's own side, its file beside a
/// `place.json` anybody wrote: empty, of another registry, or naming the object's own library and registry, as whoever
/// sends the folder can write too. Each is refused without the two genesis files. Once they were read with this key, the
/// folder that names them is its own, and asks no more.
#[test]
fn auditA24I_4_a_folder_made_for_it_is_not_ones_own() {
    let w = world("place", "10", 33_500);
    let copy = w.script("KpfStmtDisputePoint");
    let run = |dir: &str, more: &[&str]| {
        let f = format!("{dir}/{}", PathBuf::from(&w.stmt).file_name().unwrap().to_string_lossy());
        let out = w.h.p("disputes");
        let mut v = vec!["statement", "dispute", "--statement", &f, "--point", "2", "--script", &copy, "--funder", &w.a, "--funding", &w.coins, "--out-dir", &out];
        v.extend(more);
        w.h.run(&v)
    };
    let v = read(&w.stmt);
    let own = json!({ "library": v["library"], "registry": v["covenantId"] }).to_string();
    let other = json!({ "library": v["library"], "registry": "ab".repeat(32) }).to_string();
    let made = w.folder("made", &w.stmt, 33_510);
    for (what, body) in [("empty", ""), ("another registry's", &other), ("naming it", &own)] {
        std::fs::write(format!("{made}/place.json"), body).unwrap();
        std::fs::write(format!("{made}/watch-state.json"), "{}").unwrap();
        let (ok, _, err) = run(&made, &[]);
        assert!(!ok && err.contains("give --lib GENESIS-tx.json"), "{what}: {err}");
    }
    let (ok, out, err) = run(&made, &["--lib", &w.lib.genesis, "--registry", &w.lib.registry]);
    assert!(ok && out.contains("the object is of the registry"), "{err}");
    let (ok, _, err) = run(&made, &[]);
    assert!(ok, "read before with this key, and the folder names them: {err}");
    std::fs::write(format!("{made}/place.json"), &other).unwrap();
    assert!(!run(&made, &[]).0, "not the folder of another registry");
}

impl W {
    /// The file of a position of 183 bytes of the form `tag` between A and B, every leg under a committee nobody knows, and
    /// the side for sale (of a token position, the one against the tokens).
    fn sold(&self, tag: &str) -> (String, i64) {
        let kas = KAS as i64;
        let mut x = self.position();
        (x.a_margin, x.b_margin, x.a_cooldown, x.b_cooldown, x.count) = (20 * kas, 20 * kas, 0, 0, 1);
        x.legs[0].committee = [0x66; 32];
        match tag {
            "futures" => {
                let o = BilateralObj::Position(x.clone());
                (self.stands(&self.stmt, "futpos", "bilateral", o.kind(), o.hash(), o.encode(), x.pot() as u64, 31_000), 1)
            }
            "token" => {
                use kpf_protocol::token::{deposited, TokenLeg, TokenObj, VAULT_VALUE};
                let tl = TokenLeg { market: [0xd3; 32], committee: [0x66; 32], scale: kas, cap: 2 * kas, amount: 100 * kas, side: 1, h: 2_000, vault: [0x77; 32] };
                let p = deposited(&x, tl, 30_000, i64::MAX).expect("a token position");
                let o = TokenObj::Position(p.clone());
                (self.stands(&self.stmt, "tokpos", "token", o.kind(), o.hash(), o.encode(), (p.pot() + VAULT_VALUE) as u64, 31_000), 2)
            }
            _ => {
                use kpf_protocol::option_stmt::OptionObj;
                use kpf_protocol::options::{next_day_of, option_match, Series, CALL, DAY_DAA};
                let party = |k: &str| kpf_cli::keys::party(k, Network::Testnet10).unwrap();
                let terms = kpf_protocol::bilateral::BilateralTerms { t: x.t, market: x.legs[0].market, committee: [0x66; 32], scale: kas, price_max: x.legs[0].price_max, dispute_period: x.dispute_period, bond_bps: x.bond_bps };
                let s = Series { terms, code: CALL, strike: 10 * kas, day: next_day_of(&terms.market, 40_000, DAY_DAA) };
                let n = 10 * kas;
                let order = |owner: [u8; 32], way: i64, margin: i64, cap: i64, seed: u8| kpf_protocol::bilateral::BilateralOrder { tpl: s.hash(), owner, direction: way, left: n, price: kas / 2, margin, tip: 0, counter_margin: 0, margin_cap: cap, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [seed; 8] };
                let (l, r) = (order(party(&self.a), 1, 520_000_000, 1_500, 1), order(party(&self.b), 2, 10 * kas, 0, 2));
                let p = option_match(&s, &l, l.value(), &r, r.value(), n, kas / 2, [30_000; 2]).expect("the match").position;
                let o = OptionObj::Position(p.clone());
                (self.stands(&self.stmt, "optpos", "option", o.kind(), o.hash(), o.encode(), p.pot() as u64, 31_000), 1)
            }
        }
    }
}

/// Review A24I-2, TURNED (decision 452). A side of a position of 183 bytes, of futures, of an option, with tokens, under a
/// committee nobody knows, handed over. The newcomer's own tool, first (`position hand-over --partial`) or last (`key
/// sign` of what the leaver wrote), asks for the committee, whatever the form. The leaver's tool asks nothing of it.
#[test]
fn auditA24I_2_a_newcomer_is_asked_the_committee_whatever_the_form_and_the_command() {
    let w = world("sides", "10", 33_500);
    let me = kpf_cli::keys::party(&w.stranger, Network::Testnet10).map(|k| kpf_protocol::error::to_hex(&k)).unwrap();
    let script = w.script("KpfBiHandOver");
    for tag in ["futures", "option", "token"] {
        let (f, side) = w.sold(tag);
        let side = if side == 1 { "a" } else { "b" };
        let leaver = if side == "a" { &w.a } else { &w.b };
        let part = w.h.p(&format!("{tag}.json"));
        let base = ["position", "hand-over", "--position", &f, "--side", side, "--to", &me, "--daa", "34000", "--script", &script, "--funding", &w.coins, "--partial", &part];
        let buyer: Vec<&str> = base.iter().copied().chain(["--price", "50", "--mark", "10", "--lib-unchecked", "--registry-unchecked", "--funder", &w.stranger, "--force"]).collect();
        let (ok, _, err) = w.h.run(&buyer);
        assert!(!ok && err.contains("that a leg names is not given (--committee FILE"), "{tag}, the newcomer first: {err}");
        assert!(!std::path::Path::new(&part).is_file(), "{tag}: nothing signed");
        // The leaver writes and signs first; the newcomer signs last.
        let seller: Vec<&str> = base.iter().copied().chain(["--price", "0", "--funder", leaver, "--key", leaver]).collect();
        w.h.ok(&seller);
        let sign = ["key", "sign", "--tx", &part, "--lib", &w.lib.genesis, "--registry-unchecked", "--key", &w.stranger, "--inputs-unchecked", "--daa", "34000", "--mark", "10", "--out-dir", &w.h.p("signed")];
        let (ok, _, err) = w.h.run(&sign);
        assert!(!ok && err.contains("that a leg names is not given (--committee FILE"), "{tag}, the newcomer last: {err}");
    }
}
