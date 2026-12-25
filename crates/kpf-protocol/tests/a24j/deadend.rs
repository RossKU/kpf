// ---------------------------------------------------------------- an ended option beside a leg of a silent market

use kpf_protocol::committee::blake2b;
use kpf_protocol::no_price::{self as np, Silent};
use kpf_protocol::thin_build as thb;

fn note_of(w: &W, l: &Leg, price: i64) -> OLive<DayNote> {
    OLive { s: DayNote { committee: l.committee, market: l.market, day: l.day, price, spread: 10, lo: price, hi: price }, value: KAS as u64, id: Some(Hash::from_bytes(l.committee)), op: op(w.k()), daa: l.day as u64 + 100 }
}

/// Q holds 10 calls at 10 of P's and is owed 40 KAS at its day (a day note of 14 stands). P and Q hold a small futures
/// position in another market, whose committee signs nothing since before the day. P alone joins the two an hour before the
/// day. From the day on no statement ends the one position: every one says a price of the silent market, which nobody
/// answers, so what P disputes lapses; the option is not dropped, as no statement entered it again; a statement of no price
/// that names the silent leg is refused, as the option ended; and one that names the option is answered by its day note.
#[test]
fn auditA24J_2_an_ended_option_beside_a_silent_market_is_closed_by_nobody() {
    let w = world();
    let (n, d) = (10 * SC, w.day());
    let mut o = optioned(&w, CALL, 10 * KAS, KAS / 2, n, &w.q, 520_000_000, &w.p, 50 * KAS, 0);
    let (mut f, _) = futures(&w, &w.other, &w.p, 2 * KAS, &w.q, 2 * KAS, SC, 10 * KAS, (0, 0));
    // (Both orders of both matches carried the mark, the tool's default.)
    o.s.x.count += 1_000;
    f.s.x.count += 1_000;
    let note = note_of(&w, &o.s.legs[0], 14 * KAS);

    // Control: apart, the option is closed at its day by Q at the note's price, and P's dispute of it is answered RIGHT.
    let s = o.s.close(1, &[14 * KAS], d, o.value as i64).expect("Q's close of the option alone");
    assert_eq!(s.st.outs.list()[0].value, 20_000_000 + 40 * KAS, "Q is owed 40 and its margin");
    let bound = o.s.bound_by(KIND_CLOSE, 1, d, &xk(&w.q));
    let q = stated_and_disputed(&w, &o, &s.st, &s.tk.said(), &w.p, 2, "the option alone");
    let fd = w.coin(d as u64);
    let (b, v) = ob::option_answer_price(&w.lib, &q, &bound, &s.tk, &w.script("KpfBiAnswerPriceOption"), OptionPriceSource::Day(&note), xk(&w.c), w.payer(&fd), None).expect("the price");
    assert!(v);
    w.ok("the option alone: its price RIGHT", &b);
    // Control: a silent market alone is ended by a statement of no price.
    let fs = Silent::of_option(&o.s);
    assert!(fs.statement(1, 1, d - 100, o.value as i64).is_ok());

    // P joins them, alone.
    let one = merged(&w, &f, false, &o, true, By::A, "joined by P");
    assert_eq!((one.s.x.a_key, one.s.legs.len(), one.s.legs[1].is_option()), (xk(&w.p), 2, true));
    let held = one.value as i64;

    // Q's close, and Q's withdrawal of nothing that would enter the option again: P disputes the silent market's price
    // (row 1, point 2) and it lapses, the position back as it was but for Q's time.
    for close in [true, false] {
        let s = if close { one.s.close(2, &[10 * KAS, 14 * KAS], d, held).expect("Q's close") } else { one.s.take(2, 0, &[10 * KAS, 14 * KAS], d, held, (0, 0), None).expect("Q's settlement") };
        let q = stated_and_disputed(&w, &one, &s.st, &s.tk.said(), &w.p, 2, "the silent price");
        let fd = w.coin(d as u64);
        let sg = w.ok("and lapsed", &thb::point_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&fd)).expect("the lapse"));
        assert_eq!((sg.tx.outputs[0].script_public_key.clone(), sg.tx.outputs[0].value as i64), (thb::hash_spk(&w.lib, &s.st.position), held), "the position again");
    }

    // The drop beside the true day note: refused, the option's line is not `ENTERED`.
    let mut gone = one.s.clone();
    gone.legs.remove(1);
    gone.x.count -= 1;
    let c = w.coin(d as u64 + 1_000);
    w.refused("the drop", &ob::option_drop_as(&w.lib, &one, &w.script("KpfBiMergeOption"), 2, &note, &gone, w.payer(&c)).expect("built"));

    // No price of the silent leg: refused by the model, and by the script where it is forged, whatever day is asked.
    let si = Silent::of_option(&one.s);
    assert!(si.statement(2, 1, d, held).is_err());
    let live = OLive { s: si.clone(), value: one.value, id: one.id, op: op(w.k()), daa: one.daa };
    let state = |k: i64, t0: i64, asked: i64| {
        let said = [&2i64.to_le_bytes()[..], &k.to_le_bytes(), &asked.to_le_bytes(), &si.legs[k as usize - 1][..66], &xk(&w.p)].concat();
        let (outs, _, _) = si.fallback(t0, held).expect("a fallback");
        let st = Statement { position: si.bound(2, t0).hash(), dispute_period: si.quiet(), max_delay: 100, kind: np::KIND_NO_PRICE, t0, arg: blake2b(&said), outs, bond: si.bond(2, t0, held).unwrap(), stater_key: xk(&w.q), held };
        let c = w.coin(t0 as u64);
        (np::no_price_state_as(&w.lib, &live, &w.script(si.script()), &st, &said, w.payer(&c)).expect("built"), st, said)
    };
    for asked in [0, d] {
        w.refused("no price of the silent leg", &state(1, d, asked).0);
    }
    w.ok("a day before, it is taken", &state(1, d - 100, 0).0);
    // No price of the option: taken, and ended by anyone with the day note that stands; it landed 600 DAA before, so Q
    // loses its bond, half of it to P.
    let t1 = d + 1_000;
    let (b, st, said) = state(2, t1, d);
    let obj = nth(&w.ok("no day note of D", &b), 0, st, t1 as u64 + 10);
    let c = w.coin(t1 as u64);
    let (b, how) = np::no_price_answer(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), np::NoPriceSource::Day(&note), xk(&w.p), w.payer(&c)).expect("the answer");
    assert_eq!(how, np::Ending::False);
    w.ok("answered by the note", &b);
    println!("held for as long as the market is silent: {} KAS, 40 of them Q's payoff; Q's bond {} a try", held as f64 / 1e8, st.bond as f64 / 1e8);
}
