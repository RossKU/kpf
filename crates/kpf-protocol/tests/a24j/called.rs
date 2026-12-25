//! Review A24J (docs/audit/REVIEW-A24J-options-tokens.md): a writer calls its own reserve by a lie between two keys of its
//! own, and closes before their day the options it wrote to others. On the world and the walk of review A24C.
#![allow(non_snake_case)]

use super::*;
use kpf_protocol::option_behind as obh;
use kpf_protocol::option_build as ob;
use kpf_protocol::option_stmt as os;
use kpf_protocol::options::{next_day_of, OptionBilateral, Series, CALL, DAY_DAA};

/// A (honest) buys a call of 10 units at the price of the market, 4 % of premium, from B behind its reserve.
fn bought(k: &mut Walk) -> OLive<OptionBilateral> {
    k.now += 2_000;
    let (a, b) = (k.w.a, k.w.b);
    let t = k.w.tpl();
    let s = Series { day: next_day_of(&t.market, k.now as i64 + 20 * DAY_DAA, DAY_DAA), code: CALL, strike: P10, terms: t };
    let (n, x) = (10 * SC, P10 * 4 / 100);
    let premium = s.premium(n, x) as i64;
    let o = EitherOrder { tpl: s.hash(), owner: xk(&a), sid: NONE, direction: 21, left: n, price: x, margin: premium + 20_000_000, tip: 0, counter_margin: 0, margin_cap: 1_500, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [1; 8] };
    let sh = EitherOrder { owner: xk(&b), sid: k.rs[1].r.s.sid, direction: 2, margin: BEHIND_LEAST, margin_cap: 0, seed: [2; 8], ..o };
    let live = |s: EitherOrder, n: u32| OLive { value: s.margin as u64, s, id: Some(k.w.oid), op: op(700_000 + n), daa: k.now - 1_500 };
    let (l, sh) = (live(o, 1), live(sh, 2));
    let take = k.w.script("KpfResTakeOption");
    let row = obh::written_row(&k.rs[1].r.s, &s.leg(n, x)).expect("a row");
    let f = k.coin(&a);
    let wr = ob::Writer { reserve: &k.rs[1].r, seed: k.rs[1].seed, row, take: &take };
    let (bt, m) = ob::option_match_written_tx(&k.w.lib, &s, &l, &sh, &k.w.script("KpfOrderMatchBehindOption"), &wr, n, x, k.w.payer(&a, &f)).expect("the match");
    let sg = k.took("the option bought", &bt);
    k.set_r(&sg, m.reserve);
    find(&k.w, &sg, &m.position.hash(), m.position.clone(), k.now)
}

/// B's own close of its written side at the price `x` before the day, showing its reserve; `None` where the model refuses.
fn early(k: &Walk, p: &OLive<OptionBilateral>, x: i64) -> Option<os::Stated> {
    obh::close_by(&p.s, SIDE_B, x, k.t0(), p.value as i64, xk(&k.w.b), Some(&k.rs[1].r.s)).ok()
}

#[test]
fn auditA24J_1_a_writer_calls_its_own_reserve_and_closes_what_it_wrote_before_the_day() {
    // B's reserve, 300 KAS. A holds a call of 20 days of it; C is B's second key, with one unit of a future against it.
    let mut k = Walk::new(1, [50 * KAS, 300 * KAS, 50 * KAS], false);
    let mut p = bought(&mut k);
    k.enter_as([2, 1], [false, true], 0, SC, P10, 0, KAS);
    k.now += 5_000;
    let day = p.s.legs[0].day;
    assert!(k.t0() + 19 * DAY_DAA < day, "nineteen days and more are left");
    let x = P10 * 99 / 100;

    // Control: the reserve not called, B's close before the day is refused by the model, and a forged called mark by the
    // statement's script.
    assert!(early(&k, &p, x).is_none());
    let was = k.rs[1].r.clone();
    let called = Reserve { called: CALLED, ..was.s };
    let s = obh::close_by(&p.s, SIDE_B, x, k.t0(), p.value as i64, xk(&k.w.b), Some(&called)).expect("as if it were called");
    let who = k.w.b;
    let f = k.coin(&who);
    let state = |k: &Walk, s: &os::Stated, r: &OLive<Reserve>, p: &OLive<OptionBilateral>, f: &[KeyUtxo]| ob::option_state_shown(&k.w.lib, p, &k.w.script("KpfBiStateOptionBehind"), &s.st, &s.tk.said(), Some(r), k.w.payer(&k.w.b, f)).expect("built");
    refused_at("the called mark beside a reserve that is not called", &state(&k, &s, &was, &p, &f), &k.w.keys, 1);

    // The lie: B states the close of its own side against C, its own key, asking 400 KAS. Its bond counts no ask of its own
    // reserve; nobody disputes. Its note takes the floor of C's leg out, and the rest is a claim of C's: the reserve is called.
    assert!(k.lie(0, if k.pos[0].s.x.key_of(SIDE_A) == Some(xk(&k.w.b)) { SIDE_A } else { SIDE_B }, 400 * KAS));
    while !k.notes.is_empty() {
        k.apply_note(0);
    }
    assert!(k.rs[1].r.s.called != 0, "called");
    println!("the reserve after the lie: holds {}, owes {}", k.rs[1].r.s.held as f64 / 1e8, k.rs[1].r.s.owed as f64 / 1e8);

    // B closes A's option at 9.9, nineteen days before its day.
    let s = early(&k, &p, x).expect("B's own close, the called mark said");
    let f = k.coin(&who);
    let r = k.rs[1].r.clone();
    let sg = k.took("B's close before the day", &state(&k, &s, &r, &p, &f));
    k.set_r(&sg, r.s);
    let obj = nth(&sg, 0, s.st, k.now);
    // A disputes it: its row and its end are RIGHT and by no other verdict.
    let bound = p.s.bound_by(KIND_POSITION_CLOSE, SIDE_B, s.st.t0, &xk(&k.w.b));
    for point in [1, 0] {
        let f = k.coin(&k.w.a.clone());
        let (bd, q) = tb::bilateral_point(&k.w.lib, &obj, &k.w.script("KpfStmtDisputePoint"), xk(&k.w.a), point, k.w.payer(&k.w.a, &f)).expect("the dispute");
        let sd = k.took("A's dispute", &bd);
        let q = nth(&sd, 0, q, k.now);
        let me = xk(&k.w.w);
        for force in [None, Some(false)] {
            let f = k.coin(&k.w.w.clone());
            let pay = k.w.payer(&k.w.w, &f);
            let (b, v) = if point == 1 {
                ob::option_answer_row(&k.w.lib, &q, &bound, &s.tk, &k.w.script("KpfBiAnswerRowOption"), me, pay, force)
            } else {
                ob::option_answer_end(&k.w.lib, &q, &bound, &s.tk, &k.w.script("KpfBiAnswerCloseOptionBehind"), &k.w.script("KpfBiRiskOption"), me, pay, force, None)
            }
            .expect("an answer");
            if force.is_none() {
                assert!(v, "point {point} is RIGHT");
                k.took("answered RIGHT", &b);
            } else {
                assert!(run(&b, &k.w.keys).is_err(), "point {point} is not WRONG");
            }
        }
    }
    // It stands and is applied: A has what is left of its margin, 0.2, and nothing for a call that cost it 4 KAS.
    k.now += 1_000;
    let f = k.coin(&who);
    let sa = k.took("B's close applied", &tb::bilateral_apply(&k.w.lib, &obj, &k.w.script("KpfStmtApply"), k.w.payer(&who, &f)).expect("applied"));
    assert_eq!(paid(&sa, &xk(&k.w.a)), 20_000_000);
    let n = obh::written_note(&p.s, 0);
    let note = find(&k.w, &sa, &n.hash(), n, k.now);
    let f = k.coin(&who);
    let (b, ap) = ob::apply_written_tx(&k.w.lib, &k.rs[1].r, &note, &p.s.legs[0], &k.w.script("KpfResApplyLeftOptionBilateral"), k.w.payer(&who, &f)).expect("the note");
    let sg = k.took("the option's note", &b);
    k.set_r(&sg, ap.reserve);
    assert_eq!((ap.paid, ap.reserve.gross_sum()), (0, 0), "nothing is asked, and the reserve is free of the option");
    // C is paid its claim, the liar's own coins again: the call ends. B takes every coin out, A's premium among them.
    k.claim(0, false);
    assert_eq!((k.rs[1].r.s.called, k.rs[1].r.s.owed), (0, 0), "the call is over at once");
    let held = k.rs[1].r.s.held;
    k.withdraw(1);
    println!("B's reserve held {} at the end, all of it withdrawn", held as f64 / 1e8);
    assert_eq!(k.rs[1].r.s.held, 0);
    p.value = 0;
}
