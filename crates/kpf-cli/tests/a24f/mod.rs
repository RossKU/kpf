//! Review A24F (docs/audit/REVIEW-A24F-payment-fixes.md) at the command line, on the world of `origin_cli.rs`: what a file
//! or an object of a stranger's got a person's key or loop to sign, and is refused now, each with its control.
use super::*;
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::oracle_build::OLive;
use kpf_protocol::thin::{Statement, KIND_POSITION_CLOSE};
use kpf_protocol::thin_build::{self as thb, LibScript, Payer};
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};

fn file(p: &str) -> kpf_cli::files::ObjFile {
    kpf_cli::files::ObjFile::load(p).unwrap()
}
fn script(w: &W, name: &'static str, of: &str) -> LibScript {
    let f = file(&w.s(of));
    OLive { s: name, value: f.amount, id: Some(f.covenant_id), op: f.op, daa: 30_050 }
}
fn keys_of(k: &str) -> KeySet {
    let mut s = KeySet::new();
    s.add_secret(&kpf_cli::keys::load(std::path::Path::new(k)).unwrap().secret).unwrap();
    s
}
fn lib_bytes(f: &str) -> [u8; 32] {
    from_hex(read(f)["library"].as_str().unwrap()).unwrap().try_into().unwrap()
}
fn partial_file(w: &W, name: &str, title: &str, lib: &[u8; 32], part: &kpf_protocol::oracle_build::OPartial, states: &[BilateralObj]) -> String {
    let f = w.h.p(name);
    let states: Vec<String> = states.iter().map(|o| to_hex(&o.encode())).collect();
    std::fs::write(&f, json!({"format": "kpf-two-partial/1", "title": title, "network": "testnet-10", "library": to_hex(lib), "partial": serde_json::to_value(part).unwrap(), "states": states}).to_string()).unwrap();
    f
}
fn sound(w: &mut W, k: usize) -> (String, Bilateral) {
    let (a, b, funder, m1) = (w.a.clone(), w.b.clone(), w.funder.clone(), w.m1.clone());
    let lib = l(w);
    let pos = one_183(&mut w.h, &lib, &m1, &a, &b, &funder, k);
    let BilateralObj::Position(x) = obj(&pos) else { panic!("a position") };
    (pos, x)
}

/// A24F-3, closed (decision 383). B writes the placement of a note that offers A's side for nothing, and asks A to sign it.
/// It spends no position, so no act of `key sign` names it: refused, whatever is said beside it.
#[test]
fn a24f_3_key_sign_signs_no_act_that_spends_no_position() {
    let mut w = W::new("a24f-offer", 4);
    let (a, b, c) = (w.a.clone(), w.b.clone(), w.c.clone());
    let (pos, x) = sound(&mut w, 0);
    let lib = lib_bytes(&pos);
    let af = file(&w.lib.anchors[2].clone());
    let anchor = OLive { s: (), value: af.amount, id: Some(af.covenant_id), op: af.op, daa: 30_050 };
    let note = x.offered(1, 0, 0, public(&c), 90_000).unwrap();
    let place = script(&w, "KpfOfferPlaceOne", "KpfOfferPlaceOne");
    let coin = KeyUtxo { outpoint: TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x5b; 32]), index: 3 }, amount: 100 * KAS, daa: 31_000, key: public(&b) };
    let mk = |f: thb::Swap| {
        let o = kpf_protocol::bilateral::BilateralOffer { key: f(note.key), ..note };
        tb::bilateral_offer_place(&lib, &anchor, &place, &o, 5 * KAS, Payer { funds: &thb::swap_funds(std::slice::from_ref(&coin), f), change_to: f(public(&b)), rate: MIN_FEE_RATE })
    };
    let (part, _) = thb::sign_apart(&mk, &keys_of(&b)).unwrap();
    let f = partial_file(&w, "offer.json", "position merge", &lib, &part, &[BilateralObj::Anchor, BilateralObj::Offer(note)]);
    let od = w.h.p("offer-out");
    for more in [&[][..], &["--price", "0"], &["--spend", "1000", "--agree-merge"]] {
        let (ok, _, err) = w.sign(&f, &a, &od, more);
        assert!(!ok && err.contains("it spends no position") && err.contains("Nothing was signed"), "{more:?}: {err}");
    }
    assert!(!std::path::Path::new(&od).exists(), "nothing is written");
    // The control: the same file, the note's writer A itself with its own tool.
    let (r, anchor) = (w.lib.registry.clone(), w.lib.anchors[3].clone());
    let s = w.s("KpfOfferPlaceBilateral");
    let (_, out) = w.h.build(&a, &["offer", "place", "--position", &pos, "--price", "20", "--anchor", &anchor, "--registry", &r, "--script", &s, "--daa", "31000"]);
    assert!(out.contains("offered"), "{out}");
}

/// A24F-4, closed (decision 383). B writes a statement of A's own close at a price of its choosing and asks A to sign it.
/// It is no close by both: A's key would sign inside the state script, which is refused with a price said or none. The
/// control, a close by both, asks the price of futures too and is held to it.
#[test]
fn a24f_4_key_sign_signs_no_close_at_the_writers_price() {
    let mut w = W::new("a24f-close", 4);
    let (a, b) = (w.a.clone(), w.b.clone());
    let (pos, x) = sound(&mut w, 0);
    let (lib, pf) = (lib_bytes(&pos), file(&pos));
    // (The market is at 10. At 8.6 A stands above its line, and loses 14 of its 20 KAS.)
    let (st, tk, _): (Statement, _, _) = x.leave(1, &[860_000_000], 31_000, pf.amount as i64).unwrap();
    assert_eq!(st.kind, KIND_POSITION_CLOSE);
    let s = script(&w, "KpfBiStateClose", "KpfBiStateClose");
    let coin = KeyUtxo { outpoint: TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x5c; 32]), index: 3 }, amount: 100 * KAS, daa: 31_000, key: public(&b) };
    let mk = |f: thb::Swap| {
        let y = Bilateral { a_key: f(x.a_key), b_key: f(x.b_key), ..x.clone() };
        let (st, tk, _) = y.leave(1, &[860_000_000], 31_000, pf.amount as i64)?;
        tb::bilateral_state(&lib, &OLive { s: y, value: pf.amount, id: Some(pf.covenant_id), op: pf.op, daa: 30_600 }, &s, &st, &tk.said(), Payer { funds: &thb::swap_funds(std::slice::from_ref(&coin), f), change_to: f(public(&b)), rate: MIN_FEE_RATE })
    };
    let (part, _) = thb::sign_apart(&mk, &keys_of(&b)).unwrap();
    let on = x.bound_by(KIND_POSITION_CLOSE, 1, 31_000, &x.a_key);
    let f = partial_file(&w, "close.json", "position close --both", &lib, &part, &[BilateralObj::Position(x.clone()), BilateralObj::Statement { on, st: st.clone(), said: tk.said() }]);
    let od = w.h.p("close-out");
    for more in [&[][..], &["--price", "0"]] {
        let (ok, _, err) = w.sign(&f, &a, &od, more);
        assert!(!ok && err.contains("your key would sign inside KpfBiStateClose"), "{more:?}: {err}");
    }
    let to_b: i64 = st.outs.list().iter().filter(|o| o.to == public(&b)).map(|o| o.value).sum();
    assert_eq!(to_b, 34 * KAS as i64, "what it would have paid B");
    // The control: a close by both, 20 KAS to each.
    let s = script(&w, "KpfBiCloseBoth", "KpfBiCloseBoth");
    let mk = |f: thb::Swap| {
        let y = Bilateral { a_key: f(x.a_key), b_key: f(x.b_key), ..x.clone() };
        tb::bilateral_close_both(&lib, &OLive { s: y, value: pf.amount, id: Some(pf.covenant_id), op: pf.op, daa: 30_600 }, &s, 20 * KAS as i64, pf.amount as i64 - 20 * KAS as i64, Payer { funds: &thb::swap_funds(std::slice::from_ref(&coin), f), change_to: f(public(&b)), rate: MIN_FEE_RATE })
    };
    let (part, _) = thb::sign_apart(&mk, &keys_of(&b)).unwrap();
    let f = partial_file(&w, "both.json", "position close --both", &lib, &part, &[BilateralObj::Position(x)]);
    let (ok, _, err) = w.sign(&f, &a, &od, &[]);
    assert!(!ok && err.contains("say the price agreed"), "{err}");
    let (ok, _, err) = w.sign(&f, &a, &od, &["--price", "20.1"]);
    assert!(!ok && err.contains("less than the price agreed"), "{err}");
    let (ok, out, err) = w.sign(&f, &a, &od, &["--price", "20"]);
    assert!(ok && out.contains("YOU AGREE TO END THE POSITION"), "{err}");
}

/// A24F-5, closed (decision 384). The loop's `--accept-token` depth is the token's: of two positions of one counterparty
/// that ask the depth each, one is signed. The next round's folder holds that one, and still the other is left. The
/// control: at twice the depth both are signed.
#[test]
fn a24f_5_the_depth_accepted_is_one_for_all_positions() {
    let mut w = W::new("a24f-depth", 4);
    let (a, b, funder) = (w.a.clone(), w.b.clone(), w.funder.clone());
    let (p1, _) = sound(&mut w, 0);
    let (p2, _) = sound(&mut w, 1);
    // (The second is another output in the dry run.)
    let s = w.s("KpfBiDepositToken");
    let (dir, twice, later) = (folder(&w.h, "two", &[&p1, &p2]), folder(&w.h, "twice", &[&p1, &p2]), folder(&w.h, "later", &[&p2]));
    for (i, p) in [&p1, &p2].into_iter().enumerate() {
        let mine = tokens_file(&mut w.h, &a, 100);
        let (f, _) = w.partial(&a, &format!("dep{i}.json"), &["position", "deposit-token", "--position", p, "--tokens", &mine, "--side", "a", "--amount", "100", "--cap", "0.5", "--haircut", "3000", "--depth", "50", "--script", &s]);
        let mut ask = read(&f);
        ask["position"] = json!(to_hex(&obj(p).hash()));
        ask["counterparty"] = json!(to_hex(&public(&b)));
        for d in [&dir, &twice, &later].into_iter().filter(|d| i == 1 || **d != later) {
            std::fs::write(format!("{d}/token-ask-{i}.json"), ask.to_string()).unwrap();
        }
    }
    let scripts = w.lib.dir.clone();
    let mut run = |dir: &str, depth: &str| {
        let terms = format!("{}=0.5:3000:{depth}", to_hex(&TOKEN_ID));
        let (ok, out, err) = looped(&mut w.h, &scripts, &funder, &b, dir, 31_600, &["--key", &b, "--jobs", "deposit-token", "--accept-token", &terms]);
        assert!(ok, "{err}\n{out}");
        (written(dir, "token-position"), out)
    };
    let (got, out) = run(&dir, "50");
    assert!(got.len() == 1 && out.contains("50 KAS of that token stand against you already"), "{} signed: {out}", got.len());
    // What was signed stands in the folder of the next round.
    std::fs::copy(&got[0], format!("{later}/00-token-position.json")).unwrap();
    let (none, out) = run(&later, "50");
    assert!(none.is_empty() && out.contains("50 KAS of that token stand against you already"), "{out}");
    assert_eq!(run(&twice, "100").0.len(), 2, "the control");
}

/// A24F-6, closed (decision 385). Two accomplices deposit tokens under a committee of their own and sell a side. C is
/// refused it, by an offer and by a hand-over, --force too. The control: the same side with its token under the legs'
/// committee is taken.
#[test]
fn a24f_6_no_token_side_is_bought_whose_token_another_committee_prices() {
    let mut w = W::new("a24f-tokcom", 4);
    let (a, b, c, funder) = (w.a.clone(), w.b.clone(), w.c.clone(), w.funder.clone());
    let (pos, _) = sound(&mut w, 0);
    let staked = committee(&mut w);
    let mine = tokens_file(&mut w.h, &a, 150);
    let s = w.s("KpfBiDepositToken");
    let (d, _) = w.h.build(&funder, &["position", "deposit-token", "--position", &pos, "--tokens", &mine, "--amount", "100", "--cap", "0.5", "--haircut", "3000", "--depth", "1000", "--key", &a, "--key", &b, "--script", &s]);
    let honest = w.h.obj(&d, "token-position", 30_700);
    // (What the script takes from two who sign: `h2_signers_cli::a_deposit_the_script_takes_and_the_signer_does_not`
    // writes such a leg at the engine; here its file.)
    let TokenObj::Position(mut t) = token_of(&honest) else { panic!("a token position") };
    t.tl.committee = [0xe7; 32];
    let evil = w.h.p("evil-token-position.json");
    write_token(&read(&honest), &TokenObj::Position(t), &evil);
    let (reg, g) = (w.lib.registry.clone(), w.lib.genesis.clone());
    for (k, (p, sound)) in [(&honest, true), (&evil, false)].into_iter().enumerate() {
        let (s, anchor) = (w.s("KpfOfferPlaceBilateral"), w.lib.anchors[2 + k].clone());
        let (d, _) = w.h.build(&a, &["offer", "place", "--position", p, "--price", "30", "--anchor", &anchor, "--registry", &reg, "--script", &s, "--daa", "31000"]);
        let note = w.h.obj(&d, "offered side", 31_010);
        let (s, ho) = (w.s("KpfOfferTakeBilateral"), w.s("KpfBiHandOver"));
        let take = ["offer", "take", "--offer", &note, "--position", p, "--script", &s, "--daa", "31100", "--committee", &staked, "--lib", &g, "--registry", &reg, "--price", "10", "--token-price", "0.5"];
        let part = w.h.p(&format!("hand-{k}.json"));
        let hand = ["position", "hand-over", "--position", p, "--side", "a", "--to", &c, "--price", "30", "--script", &ho, "--lib", &g, "--registry", &reg, "--partial", &part, "--key", &c];
        if sound {
            assert!(w.h.build(&c, &take).1.contains("taken: side A is yours"));
            continue;
        }
        for args in [&take[..], &[&take[..], &["--force"]].concat(), &hand[..]] {
            let err = w.h.refused(&c, args);
            assert!(err.contains("the token leg names another committee"), "{err}");
        }
        assert!(!std::path::Path::new(&part).exists());
    }
}

/// A24F-7, closed (decision 387). A position of a forged registry that names C's own key: C adds coins to it only where its
/// library and its registry are read, and this one's is not the one C trusts. The control: A adds to its own sound one.
#[test]
fn a24f_7_coins_added_to_ones_own_position_ask_who_made_it() {
    let mut w = W::new("a24f-own", 4);
    let c = w.c.clone();
    let (pos, x) = sound(&mut w, 0);
    let mut trap = Bilateral { a_key: public(&c), ..x };
    trap.legs[0].entry = 100 * KAS as i64;
    let f = forged(&w, &pos, "own", &[(BilateralObj::Position(trap.clone()), trap.pot() as u64)]);
    let s = w.s("KpfBiDeposit");
    let (g, r) = (w.lib.genesis.clone(), w.lib.registry.clone());
    let add = |p: &str| -> Vec<String> { ["position", "deposit", "--position", p, "--side", "a", "--amount", "50", "--script", &s].iter().map(|x| x.to_string()).collect() };
    for (more, want) in [(&[][..], "give --lib GENESIS-tx.json"), (&["--lib", &g], "give --registry REGISTRY-tx.json"), (&["--lib", &g, "--registry", &r], "not of the registry --registry begins")] {
        let v = add(&f[0]);
        let err = w.h.refused(&c, &v.iter().map(String::as_str).chain(more.iter().copied()).collect::<Vec<_>>());
        assert!(err.contains(want), "{want}: {err}");
    }
    let (a, v) = (w.a.clone(), add(&pos));
    let (d, _) = w.h.build(&a, &v.iter().map(String::as_str).chain(["--lib", &g, "--registry", &r]).collect::<Vec<_>>());
    let BilateralObj::Position(y) = obj(&w.h.obj(&d, "bilateral-position", 31_000)) else { panic!("a position") };
    assert_eq!(y.a_margin, 70 * KAS as i64);
}

/// The reserve of the file `like` as `f` makes it, in the file `name`: of the same registry and library.
pub(super) fn reserve_as(w: &W, like: &str, name: &str, f: impl Fn(&mut kpf_protocol::reserve::Reserve)) -> String {
    use kpf_protocol::either::EitherObj;
    let mut v = read(like);
    let BilateralObj::Either(EitherObj::Reserve { mut r, seed }) = obj(like) else { panic!("a reserve") };
    f(&mut r);
    let o = BilateralObj::Either(EitherObj::Reserve { r, seed });
    v["bilateral"] = json!(to_hex(&o.encode()));
    v["redeem"] = json!(to_hex(&kpf_protocol::thin_artifacts::kit().object(&lib_bytes(like), &o.hash())));
    for k in ["state", "address"] {
        v.as_object_mut().unwrap().remove(k);
    }
    let p = w.h.p(&format!("{name}.json"));
    std::fs::write(&p, v.to_string()).unwrap();
    p
}

/// A24F-8, closed (decision 386). The side of 249 bytes that faces a reserve is bought, by an offer and by a hand-over the
/// newcomer writes, only with its committee given, the market's price, and the reserve that answers for the other side
/// read: refused where that is called or holds less free than the side has gained, or where the side stands below its
/// line. --force takes all but the committee. The control is taken with no --force.
#[test]
fn a24f_8_a_side_facing_a_reserve_is_judged_before_it_is_bought() {
    let mut w = W::new("a24f-take249", 8);
    let (b, c, m1) = (w.b.clone(), w.c.clone(), w.m1.clone());
    let lib = l(&w);
    let staked = committee(&mut w);
    let (ps, r) = w.facing(&[(&m1, "long", "10", "10", &[])]);
    // (In a folder of its own: a reserve's file beside it is read without --facing.)
    let alone = folder(&w.h, "alone", &[&ps[0]]);
    let epos = std::fs::read_dir(&alone).unwrap().next().unwrap().unwrap().path().display().to_string();
    let (g, reg) = (lib.genesis.clone(), lib.registry.clone());
    let place = w.s("KpfOfferPlaceBilateral");
    let (d, _) = w.h.build(&b, &["offer", "place", "--side", "b", "--position", &epos, "--price", "2", "--daa", "31400", "--anchor", &lib.anchors[5], "--registry", &reg, "--script", &place]);
    let note = w.h.obj(&d, "offered-side", 31_400);
    let called = reserve_as(&w, &r, "called", |r| r.called = 1);
    let short = reserve_as(&w, &r, "short", |r| r.held = 6 * KAS as i64);
    let other = moved(&w, &r, "other-reserve");
    let (ts, hs) = (w.s("KpfOfferTakeBilateral"), w.s("KpfBiHandOver"));
    let part = w.h.p("hand249.json");
    let take = ["offer", "take", "--offer", &note, "--position", &epos, "--daa", "31500", "--script", &ts, "--lib", &g, "--registry", &reg];
    let hand = ["position", "hand-over", "--position", &epos, "--side", "b", "--to", &c, "--margin", "1", "--daa", "31500", "--script", &hs, "--lib", &g, "--registry", &reg, "--partial", &part, "--key", &c];
    for (args, at) in [(&take[..], "--price"), (&hand[..], "--mark")] {
        // B is short 10 at 10 with 40 KAS: at 9 it has gained 10 KAS, at 14 it is below its line.
        let cases: [(&[&str], &str, bool); 7] = [
            (&[at, "10", "--facing", &r], "is not given (--committee FILE", false),
            (&["--committee", &staked, "--facing", &r], "how the side stands is judged at the market", true),
            (&["--committee", &staked, at, "10"], "it was not read: give --facing FILE", true),
            (&["--committee", &staked, at, "10", "--facing", &other], "is not the reserve behind the other side", false),
            (&["--committee", &staked, at, "10", "--facing", &called], "the reserve you would face is called", true),
            (&["--committee", &staked, at, "9", "--facing", &short], "the side has gained 10 KAS", true),
            (&["--committee", &staked, at, "14", "--facing", &r], "the side you buy stands below its line", true),
        ];
        for (more, want, forced) in cases {
            let err = w.h.refused(&c, &[args, more].concat());
            assert!(err.contains(want), "{at} {want}: {err}");
            if !forced {
                let err = w.h.refused(&c, &[args, more, &["--force"]].concat());
                assert!(err.contains(want), "--force, {at} {want}: {err}");
            }
        }
        assert!(!std::path::Path::new(&part).exists(), "nothing is signed");
        // The control, and the reserve short of the gain at its market of 9 by --force.
        if at == "--price" {
            let (_, out) = w.h.build(&c, &[args, &["--committee", &staked, at, "9", "--facing", &r]].concat());
            assert!(out.contains("taken: side B is yours") && out.contains("it is not called"), "{out}");
            let (_, out) = w.h.build(&c, &[args, &["--committee", &staked, at, "9", "--facing", &short, "--force"]].concat());
            assert!(out.contains("WARNING: at the price given the side has gained 10 KAS"), "{out}");
        } else {
            let (fund, od) = (w.h.funding_at(1_000, 31_500), w.h.p("hand249-out"));
            w.h.ok(&[args, &["--committee", &staked, at, "9", "--facing", &r, "--funder", &c, "--funding", &fund, "--out-dir", &od]].concat());
            let (ok, _, err) = w.sign(&part, &b, &od, &["--price", "0"]);
            assert!(ok, "{err}");
        }
    }
}

/// A24F-6 and A24F-8 where the side of 249 bytes stands on tokens (step H3): the same checks, one code
/// (`side_cmds::newcomer_judged`; the option's side takes it too). The token of another committee is refused first.
#[test]
fn a24f_8_a_token_side_facing_a_reserve_is_judged_too() {
    let mut w = W::new("a24f-tok249", 8);
    let (a, b, c, funder, m1) = (w.a.clone(), w.b.clone(), w.c.clone(), w.funder.clone(), w.m1.clone());
    let lib = l(&w);
    let staked = committee(&mut w);
    let (ps, r) = w.facing(&[(&m1, "long", "10", "10", &[])]);
    let mine = tokens_file(&mut w.h, &b, 150);
    let s = w.s("KpfBiDepositTokenBehind");
    let (d, _) = w.h.build(&funder, &["position", "deposit-token", "--position", &ps[0], "--tokens", &mine, "--amount", "100", "--cap", "0.5", "--haircut", "3000", "--depth", "1000", "--key", &a, "--key", &b, "--script", &s]);
    let tp = w.h.obj(&d, "token-position", 30_700);
    let (g, reg) = (lib.genesis.clone(), lib.registry.clone());
    let s = w.s("KpfOfferPlaceBilateral");
    let (d, _) = w.h.build(&b, &["offer", "place", "--position", &tp, "--price", "30", "--anchor", &lib.anchors[5], "--registry", &reg, "--script", &s, "--daa", "31000"]);
    let note = w.h.obj(&d, "offered side", 31_010);
    let called = reserve_as(&w, &r, "called", |r| r.called = 1);
    let short = reserve_as(&w, &r, "short", |r| r.held = 6 * KAS as i64);
    let (ts, hs, part) = (w.s("KpfOfferTakeBilateral"), w.s("KpfBiHandOver"), w.h.p("hand-tok.json"));
    let take = ["offer", "take", "--offer", &note, "--position", &tp, "--script", &ts, "--daa", "31100", "--lib", &g, "--registry", &reg, "--token-price", "0.5"];
    let hand = ["position", "hand-over", "--position", &tp, "--side", "b", "--to", &c, "--price", "30", "--script", &hs, "--daa", "31100", "--lib", &g, "--registry", &reg, "--partial", &part, "--key", &c, "--token-price", "0.5"];
    for (args, at) in [(&take[..], "--price"), (&hand[..], "--mark")] {
        let cases: [(&[&str], &str); 5] = [
            (&[at, "10", "--facing", &r], "is not given (--committee FILE"),
            (&["--committee", &staked, "--facing", &r], "how the side stands is judged at a price"),
            (&["--committee", &staked, at, "10"], "it was not read: give --facing FILE"),
            (&["--committee", &staked, at, "10", "--facing", &called], "the reserve you would face is called"),
            (&["--committee", &staked, at, "9", "--facing", &short], "the side has gained 10 KAS"),
        ];
        for (more, want) in cases {
            let err = w.h.refused(&c, &[args, more].concat());
            assert!(err.contains(want), "{at} {want}: {err}");
        }
        assert!(!std::path::Path::new(&part).exists(), "nothing is signed");
        let (fund, od) = (w.h.funding_at(1_000, 31_100), w.h.p(&format!("tok-out{at}")));
        w.h.ok(&[args, &["--committee", &staked, at, "9", "--facing", &r, "--funder", &c, "--funding", &fund, "--out-dir", &od]].concat());
    }
    assert!(std::path::Path::new(&part).exists(), "the control is signed");
    let TokenObj::Position(mut t) = token_of(&tp) else { panic!("a token position") };
    t.tl.committee = [0xe7; 32];
    let evil = w.h.p("evil249.json");
    write_token(&read(&tp), &TokenObj::Position(t), &evil);
    let hand = hand.map(|x| if x == tp { evil.as_str() } else { x });
    let err = w.h.refused(&c, &[&hand[..], &["--committee", &staked, "--mark", "10", "--facing", &r, "--force"]].concat());
    assert!(err.contains("the token leg names another committee"), "{err}");
}
