//! Review A24F (docs/audit/REVIEW-A24F-payment-fixes.md) at the command line, on the world of `origin_cli.rs`: what a file
//! or an object of a stranger's gets a person's key or loop to sign. Each test shows the tool as it is today.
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

/// A24F-3. B writes the placement of a note that offers A's side for nothing, and asks A to sign it. `key sign` signs it
/// with no term asked and no word of what it is; C takes the side, its margin of 20 KAS and its gains, and pays A nothing.
#[test]
fn a24f_3_key_sign_signs_the_offer_of_ones_own_side_for_nothing() {
    let mut w = W::new("a24f-offer", 4);
    let (a, b, c) = (w.a.clone(), w.b.clone(), w.c.clone());
    let (pos, x) = sound(&mut w, 0);
    let staked = committee(&mut w);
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
    let (ok, out, err) = w.sign(&f, &a, &od, &[]);
    assert!(ok, "{err}");
    println!("what A reads:\n{out}");
    assert!(!out.contains("REFUSED") && !out.contains("WARNING: you offer"), "{out}");
    // Taken by C for the note's own coins.
    let nf = w.h.obj(&format!("{od}/dry-run"), "offered side", 31_010);
    let s = w.s("KpfOfferTakeBilateral");
    let (g, r) = (w.lib.genesis.clone(), w.lib.registry.clone());
    let (d, _) = w.h.build(&c, &["offer", "take", "--offer", &nf, "--position", &pos, "--committee", &staked, "--price", "10", "--script", &s, "--daa", "31100", "--lib", &g, "--registry", &r]);
    let BilateralObj::Position(y) = obj(&w.h.obj(&d, "bilateral-position", 31_200)) else { panic!("a position") };
    assert_eq!((y.a_key, y.a_margin), (public(&c), 20 * KAS as i64), "A's side is C's");
    assert_eq!(paid(&d, &a), 5 * KAS, "A is paid the note's coins, B's own, and nothing for 20 KAS of margin");
}

/// A24F-4. B writes a statement of A's own close at a price of its choosing and asks A to sign it. `key sign` says "YOU
/// AGREE TO END THE POSITION" and signs; undisputed, B is paid what the price says.
#[test]
fn a24f_4_key_sign_signs_a_close_at_the_writers_price() {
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
    let (ok, out, err) = w.sign(&f, &a, &od, &[]);
    println!("what A reads:\n{out}\n{err}");
    assert!(ok && out.contains("YOU AGREE TO END THE POSITION"), "{err}");
    let to_b: i64 = st.outs.list().iter().filter(|o| o.to == public(&b)).map(|o| o.value).sum();
    assert_eq!(to_b, 34 * KAS as i64, "14 KAS of A's are B's");
}

/// A24F-5. The loop's `--accept-token` depth is a deposit's, not the token's: two positions of one counterparty with the
/// depth each stand at once, twice what its market sells.
#[test]
fn a24f_5_the_depth_accepted_is_counted_a_position() {
    let mut w = W::new("a24f-depth", 4);
    let (a, b, funder) = (w.a.clone(), w.b.clone(), w.funder.clone());
    let (p1, _) = sound(&mut w, 0);
    let (p2, _) = sound(&mut w, 1);
    // (The second is another output in the dry run.)
    let s = w.s("KpfBiDepositToken");
    let dir = folder(&w.h, "two", &[&p1, &p2]);
    for (i, p) in [&p1, &p2].into_iter().enumerate() {
        let mine = tokens_file(&mut w.h, &a, 100);
        let (f, _) = w.partial(&a, &format!("dep{i}.json"), &["position", "deposit-token", "--position", p, "--tokens", &mine, "--side", "a", "--amount", "100", "--cap", "0.5", "--haircut", "3000", "--depth", "50", "--script", &s]);
        let mut ask = read(&f);
        ask["position"] = json!(to_hex(&obj(p).hash()));
        ask["counterparty"] = json!(to_hex(&public(&b)));
        std::fs::write(format!("{dir}/token-ask-{i}.json"), ask.to_string()).unwrap();
    }
    let (scripts, terms) = (w.lib.dir.clone(), format!("{}=0.5:3000:50", to_hex(&TOKEN_ID)));
    let (ok, out, err) = looped(&mut w.h, &scripts, &funder, &b, &dir, 31_600, &["--key", &b, "--jobs", "deposit-token", "--accept-token", &terms]);
    assert!(ok, "{err}\n{out}");
    let got = written(&dir, "token-position");
    println!("{} deposits signed of 50 KAS each at a depth of 50 KAS", got.len());
    assert_eq!(got.len(), 2, "{out}");
}

/// A24F-6. Two accomplices deposit tokens under a committee of their own and sell a side. The taking checks the committee
/// of the legs, says nothing of the token's, and C buys a side whose token its seller's friend prices.
#[test]
fn a24f_6_a_token_side_sold_whose_token_another_committee_prices() {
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
    let s = w.s("KpfOfferPlaceBilateral");
    let (anchor, reg, g) = (w.lib.anchors[2].clone(), w.lib.registry.clone(), w.lib.genesis.clone());
    let (d, _) = w.h.build(&a, &["offer", "place", "--position", &evil, "--price", "30", "--anchor", &anchor, "--registry", &reg, "--script", &s, "--daa", "31000"]);
    let note = w.h.obj(&d, "offered side", 31_010);
    let s = w.s("KpfOfferTakeBilateral");
    let (_, out) = w.h.build(&c, &["offer", "take", "--offer", &note, "--position", &evil, "--script", &s, "--daa", "31100", "--committee", &staked, "--lib", &g, "--registry", &reg, "--price", "10", "--token-price", "0.5"]);
    println!("what C reads:\n{out}");
    assert!(out.contains("taken: side A is yours") && !out.contains("e7e7e7e7"), "{out}");
}

/// A24F-7. The case the authors left open: a position of a forged registry that names C's own key is C's own to the tool.
/// C adds coins to it with neither its library nor its registry read; at the market C is due none of them.
#[test]
fn a24f_7_coins_added_to_a_forged_position_that_names_ones_key() {
    let mut w = W::new("a24f-own", 4);
    let c = w.c.clone();
    let (pos, x) = sound(&mut w, 0);
    let mut trap = Bilateral { a_key: public(&c), ..x };
    trap.legs[0].entry = 100 * KAS as i64;
    let f = forged(&w, &pos, "own", &[(BilateralObj::Position(trap.clone()), trap.pot() as u64)]);
    let s = w.s("KpfBiDeposit");
    let (d, out) = w.h.build(&c, &["position", "deposit", "--position", &f[0], "--side", "a", "--amount", "50", "--script", &s]);
    println!("what C reads:\n{out}");
    let BilateralObj::Position(y) = obj(&w.h.obj(&d, "bilateral-position", 31_000)) else { panic!("a position") };
    assert_eq!((y.a_margin, kpf_protocol::bilateral::due_at_t(&y, 1, &[10 * KAS as i64], 31_200)), (70 * KAS as i64, 0));
}

/// A24F-8. A side of 249 bytes is sold with nothing asked of who prices it, how it stands, or whether the reserve that
/// owes its gains is called. The same side of 183 bytes is refused until its buyer gives the committee and a price.
#[test]
fn a24f_8_a_side_facing_a_reserve_bought_unjudged() {
    let mut w = W::new("a24f-take249", 8);
    let (a, b, c, m1) = (w.a.clone(), w.b.clone(), w.c.clone(), w.m1.clone());
    let lib = l(&w);
    let (pos, _) = sound(&mut w, 3);
    let epos = w.facing(&[(&m1, "long", "10", "10", &[])]).0[0].clone();
    let place = w.s("KpfOfferPlaceBilateral");
    let (g, r) = (lib.genesis.clone(), lib.registry.clone());
    let mut note = |who: &str, p: &str, side: &str, k: usize| {
        let more: &[&str] = if side == "a" { &[] } else { &["--side", "b"] };
        let (d, _) = w.h.build(who, &[&["offer", "place"][..], more, &["--position", p, "--price", "2", "--daa", "31400", "--anchor", &lib.anchors[k], "--registry", &r, "--script", &place]].concat().as_slice());
        w.h.obj(&d, "offered-side", 31_400)
    };
    let (n183, n249) = (note(&a, &pos, "a", 4), note(&b, &epos, "b", 5));
    let s = w.s("KpfOfferTakeBilateral");
    let err = w.h.refused(&c, &["offer", "take", "--offer", &n183, "--position", &pos, "--daa", "31500", "--script", &s, "--lib", &g, "--registry", &r]);
    println!("183: {err}");
    let s = w.s("KpfOfferTakeBilateral");
    let (_, out) = w.h.build(&c, &["offer", "take", "--offer", &n249, "--position", &epos, "--daa", "31500", "--script", &s, "--lib", &g, "--registry", &r]);
    println!("249:\n{out}");
    assert!(out.contains("taken: side B is yours") && !out.contains("--committee"));
}
