//! Review A24F (docs/audit/REVIEW-A24F-payment-fixes.md): the fixes of the payment and reserve path attacked, on the
//! world of review A24C. `a24f_N_...` shows finding N as it is today; `walk_with_options_and_tokens` is the random walk
//! of the 249 form with an option leg on either side of a reserve and with tokens as a margin.
use super::*;

use kpf_protocol::bilateral_build as bb;
use kpf_protocol::exit::ExitNote;

fn note_coins(sg: &OSigned, w: &W, h: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().find(|o| o.script_public_key == hash_spk(&w.lib, h)).map(|o| o.value as i64).expect("the object")
}

/// A24F-1, closed (decision 380). Both sides behind: what a failed execution of A's stop leaves in the position is there
/// for A's stop alone. B's tickets that cut pay their own fee whole, a ticket with two levels each time, and the engine
/// refuses one a sompi short. So A's stop fails as often as anyone pays for it and gives one fee in all.
#[test]
fn a24f_1_the_other_sides_cuts_pay_their_own_fee() {
    let w = world();
    let (ra, rb) = (open(&w, &w.a, 300 * KAS, 99), open(&w, &w.b, 300 * KAS, 100));
    let n = 20 * SC;
    let long = place(&w, &order(&w, &w.a, Some(&ra), 1, n, P10, 0, true), 101);
    let short = place(&w, &order(&w, &w.b, Some(&rb), 2, n, P10, 0, true), 102);
    let e = enter(&w, &long, &short, Some(&ra), Some(&rb), n, P10);
    let (mut ra, mut rb) = (e.ra.clone().unwrap(), e.rb.clone().unwrap());
    let mut pos = e.pos.clone();
    let fee = 20_000_000;
    // A's stop as the tool places it: 1 KAS, a fee of 0.2, the whole closed at 9.9 or below.
    let stop = |pos: &OLive<Either>, k: u32| ticket(&w, pos, SIDE_A, P10 * 99 / 100, 0, fee, KAS, k);
    let mut nt = stop(&pos, 103);
    let p = P10 * 98 / 100;
    let me = xk(&w.w);
    let exit = |pos: &OLive<Either>, nt: &OLive<ExitNote>, ra: &OLive<Reserve>, t0: i64, k: u32| {
        let f = vec![fund_at(me, k, t0 as u64)];
        eb::exit_behind(&w.lib, pos, nt, &w.script("KpfBiStateBehind"), SIDE_A, &[p], t0, me, None, w.payer(&w.w, &f)).or_else(|_| eb::exit_behind(&w.lib, pos, nt, &w.script("KpfBiStateBehind"), SIDE_A, &[p], t0, me, Some(ra), w.payer(&w.w, &f))).expect("A's ticket executed")
    };
    let mut t0 = 10_000i64;
    // Seven failures, more than the ticket holds fees: stated for a time past the max delay and void.
    for round in 0..7u32 {
        let (b, st, _, _) = exit(&pos, &nt, &ra, t0, 200 + round * 10);
        let sg = ok("A's ticket executed", &b, &w.keys);
        if let Some(i) = sg.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&w.lib, &ra.s.hash())) {
            ra = nth(&sg, i, ra.s, t0 as u64 + 200);
        }
        let took = nt.value as i64 - note_coins(&sg, &w, &nt.s.hash());
        assert_eq!(took, if round == 0 { fee } else { 0 }, "one fee leaves A's ticket, and no second");
        nt = find(&w, &sg, &nt.s.hash(), nt.s, t0 as u64 + 200);
        let landed = t0 as u64 + 200;
        let live = nth(&sg, 0, st, landed);
        let on = pos.s.bound_by(KIND_POSITION_CLOSE, SIDE_A, t0, &me);
        let f = vec![fund_at(me, 201 + round * 10, landed)];
        let shown = [[&[0x20u8][..], &on.fixed()[..]].concat(), on.moving()].concat();
        let b = thb::stated_void_shown(&w.lib, &live, &shown, &w.script("KpfStmtVoid"), me, w.payer(&w.w, &f)).expect("a void");
        let sv = ok("void: it landed late", &b, &w.keys);
        let after = on.voided(&st, landed);
        pos = find(&w, &sv, &after.hash(), after, landed + 10);
        assert_eq!(pos.value as i64 - pos.s.pot(), fee, "A's fee is in the position");
        t0 += 1_000;
    }
    // B's own ticket of two levels, the price past the one and then past the other: each cut pays its own fee.
    let size = pos.s.x.legs[0].size;
    let keep = [size - size / 100, size - size / 50];
    let hu = kpf_protocol::exit::ticket_h_249(&pos.s, SIDE_B, 1, keep[0], keep[1]).expect("the ticket's h");
    let bt = ExitNote { hu, key: xk(&w.b), side: SIDE_B, lo: P10 * 1_003 / 1_000, hi: P10 * 10_035 / 10_000, after: 0, expiry: 0, fee, k: 1, keep_lo: keep[0], keep_hi: keep[1] };
    bt.check(3 * fee).expect("a ticket the script places");
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(300), daa: 6_000 };
    let f = vec![KeyUtxo { amount: 2_500 * KAS as u64, ..fund_at(xk(&w.b), 300, 6_000) }];
    let b = tb::bilateral_offer_place_as(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &bt.offer(), 3 * fee as u64, w.payer(&w.b, &f)).expect("a placement");
    let sg = ok("B's ticket placed", &b, &w.keys);
    let mut bt = find(&w, &sg, &bt.hash(), bt, 6_000);
    for cut in 0..2u32 {
        let f = vec![fund_at(me, 310 + cut * 10, t0 as u64)];
        let at = [P10, P10 * 1_007 / 1_000][cut as usize];
        let (b, st, tk, _) = eb::ticket_part_behind(&w.lib, &pos, &bt, &w.script("KpfBiStateBehind"), SIDE_B, at, t0, me, None, w.payer(&w.w, &f)).expect("B's ticket");
        // The hole as it was: the fee out of the position, the ticket whole.
        let (at, all) = (b.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&w.lib, &bt.s.hash())).unwrap(), b.tx.outputs[0].value);
        let mut forged = b.clone();
        forged.tx.outputs[at].value += fee as u64;
        forged.tx.outputs[0].value -= fee as u64;
        refused_at("B's cut paid with A's fee", &forged, &w.keys, 1);
        refused_at("B's cut a sompi short", &moved(&b, at, -1), &w.keys, 1);
        assert_eq!(all as i64, pos.value as i64 + fee + st.bond);
        let sg = ok("B's ticket executed", &b, &w.keys);
        assert_eq!(bt.value as i64 - note_coins(&sg, &w, &bt.s.hash()), fee, "B's ticket pays its fee");
        bt = find(&w, &sg, &bt.s.hash(), bt.s, t0 as u64 + 10);
        let live = nth(&sg, 0, st, t0 as u64 + 10);
        let on = pos.s.bound_by(KIND_POSITION_WITHDRAW, SIDE_B, t0, &me);
        let f = vec![fund_at(me, 311 + cut * 10, t0 as u64 + 800)];
        let (b, mb) = eb::apply_mark_both(&w.lib, &live, &on, &tk, &ra, &rb, &w.script("KpfBiApplyWithdrawBehind"), &w.script("KpfResSettleBilateral"), w.payer(&w.w, &f)).expect("applied");
        let sg = ok("B's part applied", &b, &w.keys);
        let (x, y) = (mb.ma.reserve, mb.settled);
        let (xa, xb) = if x.sid == ra.s.sid { (x, y) } else { (y, x) };
        ra = find(&w, &sg, &xa.hash(), xa, t0 as u64 + 900);
        rb = find(&w, &sg, &xb.hash(), xb, t0 as u64 + 900);
        pos = find(&w, &sg, &mb.ma.position.hash(), mb.ma.position.clone(), t0 as u64 + 900);
        assert_eq!(pos.value as i64, pos.s.pot() + fee, "A's fee is where it was");
        t0 += 3_000;
    }
    // A's stop again (a cut ends the ticket of the leg as it was): due, and executed with the fee that waits for it.
    let nt = stop(&pos, 400);
    let (b, _, _, _) = exit(&pos, &nt, &ra, t0, 401);
    let sg = ok("A's stop", &b, &w.keys);
    assert_eq!(note_coins(&sg, &w, &nt.s.hash()), nt.value as i64, "its fee is the one left by its failures");
}

/// How the two claimants of `a24f_2_...` stand when somebody brings R back.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Back {
    /// Nobody does.
    Never,
    /// C tries it in the block of its own note: the call's time is written, and the rest is refused until its wait is over.
    AtOnce,
    /// A closes only after the wait: what stays.
    WaitOver,
}

/// C's and A's coins of one gain each of 800 KAS on R, which holds 900. C's note lands `held` DAA before it is applied.
fn two_claimants(how: Back, held: u64) -> [i64; 2] {
    let w = world();
    let rb0 = open(&w, &w.b, 900 * KAS, 100);
    let (p0, p1) = (10 * P10, 14 * P10);
    let n = 20 * SC;
    let mut now = Opened { r: rb0.r.clone(), seed: rb0.seed };
    let mut ps = vec![];
    for (i, who) in [&w.c, &w.a].into_iter().enumerate() {
        let k = 101 + 10 * i as u32;
        let long = place(&w, &order(&w, who, None, 1, n, p0, 200 * KAS, true), k);
        let short = place(&w, &order(&w, &w.b, Some(&now), 2, n, p0, 0, true), k + 1);
        let e = enter(&w, &long, &short, None, Some(&now), n, p0);
        now = Opened { r: e.rb.clone().unwrap(), seed: rb0.seed };
        ps.push(e.pos);
    }
    let mut r = now.r.clone();
    let shown_end = |pos: &OLive<Either>, r: &mut OLive<Reserve>, n: u32| {
        let who = w.who_of(&pos.s.x.a_key);
        let f = coin(who, n);
        let (b, st, _, e) = eb::end_behind_shown(&w.lib, pos, r, &w.script("KpfBiStateBehind"), KIND_POSITION_CLOSE, SIDE_A, &[p1], T0, w.payer(who, &f)).expect("a close");
        let sg = ok("a close", &b, &w.keys);
        *r = find(&w, &sg, &r.s.hash(), r.s, LANDED);
        let live = nth(&sg, 0, st, LANDED);
        let f = coin(&w.f, n + 1);
        let sa = ok("applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
        find(&w, &sa, &e.note.hash(), e.note, 6_600)
    };
    let notes = [shown_end(&ps[0], &mut r, 150), shown_end(&ps[1], &mut r, 153)];
    let mut got = [0i64; 2];
    let mut claims: Vec<(usize, OLive<EitherNote>)> = vec![];
    let leg = w.tpl().leg(n, p0);
    let mut k = 160;
    let t = 6_600 + held;
    for i in [0, 1] {
        if i == 1 && how != Back::Never {
            let s = w.script("KpfResWithdrawBilateral");
            // Not in one step, whatever the lock time: the reserve holds what C's claim asks.
            let one = Reserve { called: 0, ..r.s }.with_level(0, r.s.owed, r.s.calls() + 1);
            let f = coin(&w.f, k);
            refused_at("brought back at the call", &eb::back_behind_as(&w.lib, &r, &s, &one, w.payer(&w.f, &f)).expect("built"), &w.keys, 1);
            // The time written is when the call landed, not when C's note did.
            r = dated(&w, &r, k + 1);
            assert_eq!((r.s.called as u64, back_from(&r.s) as u64), (t, t + CALL_WAIT_DAA as u64));
            let (b, next) = eb::back_behind(&w.lib, &r, &s, w.payer(&w.f, &f)).expect("built");
            assert_eq!(b.tx.lock_time, t + CALL_WAIT_DAA as u64);
            let mut early = b.clone();
            early.tx.lock_time -= 1;
            refused_at("brought back a DAA before the wait is over", &early, &w.keys, 1);
            // Nor is the time written again, which would put the wait off.
            let again = Reserve { called: r.daa as i64, ..r.s };
            let late = with_arg(&eb::back_behind_as(&w.lib, &r, &s, &again, w.payer(&w.f, &f)).expect("built"), 1, 7, iv(r.daa as i64));
            refused_at("the call's time written twice", &late, &w.keys, 1);
            if how == Back::WaitOver {
                let sg = ok("back", &b, &w.keys);
                r = find(&w, &sg, &next.hash(), next, t + 3_700);
                let (sg, a) = apply(&w, &r, &claims[0].1, None, k + 3);
                got[0] += a.to_key;
                claims.clear();
                r = find(&w, &sg, &a.reserve.hash(), a.reserve, t + 3_700);
            }
        }
        let was = r.s.called;
        let (sg, a) = apply(&w, &r, &notes[i], Some(&leg), k + 4);
        if was > CALLED {
            assert_eq!(a.reserve.called, was, "a later claim keeps the call's time");
            let f = coin(&w.f, k + 5);
            let anew = Applied { reserve: Reserve { called: CALLED, ..a.reserve }, ..a.clone() };
            refused_at("a later claim begins the wait anew", &eb::apply_behind_as(&w.lib, &r, &notes[i], &[leg], &anew, &w.script("KpfResApplyLeftBilateral"), w.payer(&w.f, &f)).expect("built"), &w.keys, 1);
        }
        got[i] += a.to_key;
        r = find(&w, &sg, &a.reserve.hash(), a.reserve, t);
        if let Some((cn, _)) = a.claim {
            claims.push((i, find(&w, &sg, &cn.hash(), cn, t)));
        }
        k += 6;
    }
    assert!(brought_back(&Reserve { called: 5_000, ..r.s }).is_err(), "it holds less than both ask");
    for z in 0..12u32 {
        let Some(i) = (0..claims.len()).find(|i| share_paid(&r.s, &claims[*i].1.s, claims[*i].1.value as i64).is_ok()) else { break };
        let f = coin(&w.f, 180 + z);
        let (b, sp) = eb::call_pay_behind(&w.lib, &r, &claims[i].1, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &f)).expect("a share");
        let sg = ok("a share", &b, &w.keys);
        got[claims[i].0] += sp.paid;
        r = find(&w, &sg, &sp.reserve.hash(), sp.reserve, t + 200);
        match sp.again {
            Some(g) => claims[i].1 = find(&w, &sg, &g.hash(), g, t + 200),
            None => { claims.remove(i); }
        }
    }
    got
}

/// A24F-2, closed (decision 381). Two claimants of the same gain on one reserve have the same, also where the first tries
/// `back` in the block of its own note, and where it let that note lie for a day before it applied it. The control: a leg
/// nobody closes before the call's wait is over is left its floor.
#[test]
fn a24f_2_back_waits_for_whoever_closes_beside_the_first() {
    let even = two_claimants(Back::Never, 400);
    println!("nobody brings R back: C {} A {}", even[0] as f64 / 1e8, even[1] as f64 / 1e8);
    assert!((even[0] - even[1]).abs() < KAS, "the level is the same for both");
    for held in [400, 864_000] {
        assert_eq!(two_claimants(Back::AtOnce, held), even, "C's try changes nothing, its note applied {held} DAA after it landed");
    }
    let late = two_claimants(Back::WaitOver, 400);
    println!("A closes after the wait: C {} A {}", late[0] as f64 / 1e8, late[1] as f64 / 1e8);
    assert_eq!(late[0], 800 * KAS);
    assert!(even[1] - late[1] > 340 * KAS, "what stays");
}

/// Two equal claimants race, at the engine: from the call on, in any order and at any time, anyone writes the call's time,
/// tries to bring R back, applies the other's note, has a share paid, and R's owner adds coins too few or enough. Whoever
/// closed before the wait is over has what the other has, to a sompi of rounding.
#[test]
fn a24f_2_two_equal_claimants_racing() {
    let (mut backs, mut early, mut shares) = (0, 0, 0);
    for seed in 0..std::env::var("A24F_RACES").ok().and_then(|v| v.parse().ok()).unwrap_or(24u64) {
        let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let mut rnd = |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x % n
        };
        let w = world();
        let rb0 = open(&w, &w.b, 900 * KAS, 100);
        let (p0, p1) = (10 * P10, 14 * P10);
        let n = 20 * SC;
        let mut now = Opened { r: rb0.r.clone(), seed: rb0.seed };
        let mut notes = vec![];
        for (i, who) in [&w.c, &w.a].into_iter().enumerate() {
            let k = 101 + 10 * i as u32;
            let long = place(&w, &order(&w, who, None, 1, n, p0, 200 * KAS, true), k);
            let short = place(&w, &order(&w, &w.b, Some(&now), 2, n, p0, 0, true), k + 1);
            let e = enter(&w, &long, &short, None, Some(&now), n, p0);
            now = Opened { r: e.rb.clone().unwrap(), seed: rb0.seed };
            let note = e.pos.s.end_note(KIND_POSITION_CLOSE, SIDE_A, &[p1], T0, e.pos.value as i64).expect("a close's note");
            // (The note as its close writes it: `two_claimants` makes the same by the statement.)
            notes.push(Some(OLive { s: note, value: 5 * KAS as u64, id: Some(w.oid), op: op(150 + i as u32), daa: 6_600 }));
        }
        let mut r = now.r.clone();
        let leg = w.tpl().leg(n, p0);
        let mut daa = 7_000u64;
        let mut got = [0i64; 2];
        let mut claims: Vec<(usize, OLive<EitherNote>)> = vec![];
        let first = rnd(2) as usize;
        let mut k = 1_000;
        let mut added = false;
        while notes.iter().any(|n| n.is_some()) || !claims.is_empty() {
            k += 5;
            assert!(k < 2_000, "seed {seed}: stuck");
            let called_at = r.s.called;
            // The other's note lands and is applied before the wait is over, as its loop does.
            let due = called_at > CALLED && daa as i64 + 600 >= back_from(&r.s);
            let act = if r.s.called == 0 && claims.is_empty() && notes[first].is_some() { 0 } else if due && notes[1 - first].is_some() { 1 } else { rnd(5) };
            match act {
                0 | 1 => {
                    let i = if notes[first].is_some() { first } else { 1 - first };
                    let Some(nt) = notes[i].take() else { continue };
                    let (sg, a) = apply(&w, &r, &nt, Some(&leg), k);
                    got[i] += a.to_key;
                    r = find(&w, &sg, &a.reserve.hash(), a.reserve, daa);
                    if let Some((cn, _)) = a.claim {
                        claims.push((i, find(&w, &sg, &cn.hash(), cn, daa)));
                    }
                }
                2 => {
                    let f = coin(&w.f, k);
                    let s = w.script("KpfResWithdrawBilateral");
                    if r.s.called == CALLED {
                        r = OLive { daa, ..dated(&w, &r, k) };
                    } else if let Ok((mut b, next)) = eb::back_behind(&w.lib, &r, &s, w.payer(&w.f, &f)) {
                        if (daa as i64) < back_from(&r.s) {
                            early += 1;
                            b.tx.lock_time = daa;
                            refused_at("back before the wait is over", &b, &w.keys, 1);
                        } else {
                            backs += 1;
                            let sg = ok("brought back", &b, &w.keys);
                            r = find(&w, &sg, &next.hash(), next, daa);
                        }
                    }
                }
                3 if !claims.is_empty() => {
                    let i = rnd(claims.len() as u64) as usize;
                    let (who, c) = claims[i].clone();
                    if r.s.called == 0 {
                        let (sg, a) = apply(&w, &r, &c, None, k);
                        got[who] += a.to_key;
                        r = find(&w, &sg, &a.reserve.hash(), a.reserve, daa);
                        assert!(a.claim.is_none(), "a claim of a reserve brought back is paid whole");
                        claims.remove(i);
                    } else if share_paid(&r.s, &c.s, c.value as i64).is_ok() {
                        shares += 1;
                        let f = coin(&w.f, k);
                        let (b, sp) = eb::call_pay_behind(&w.lib, &r, &c, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &f)).expect("a share");
                        let sg = ok("a share", &b, &w.keys);
                        got[who] += sp.paid;
                        r = find(&w, &sg, &sp.reserve.hash(), sp.reserve, daa);
                        match sp.again {
                            Some(g) => claims[i].1 = find(&w, &sg, &g.hash(), g, daa),
                            None => { claims.remove(i); }
                        }
                    } else if added && notes.iter().all(|n| n.is_none()) && brought_back(&Reserve { called: 5_000, ..r.s }).is_err() {
                        // Its level paid, and nothing more to come: its key ends it.
                        let by = [&w.c, &w.a][who];
                        let f = coin(by, k);
                        let (b, sp) = eb::call_end_claim_behind(&w.lib, &r, &c, &w.script("KpfResCallPayBilateral"), w.payer(by, &f)).expect("a claim ended");
                        let sg = ok("a claim ended by its key", &b, &w.keys);
                        got[who] += sp.paid;
                        r = find(&w, &sg, &sp.reserve.hash(), sp.reserve, daa);
                        claims.remove(i);
                    }
                }
                _ if !added && notes.iter().all(|n| n.is_none()) => {
                    // Its owner makes R whole, or not.
                    added = true;
                    let more = if rnd(2) == 0 { 100 * KAS } else { 1_200 * KAS };
                    let f = vec![KeyUtxo { amount: 2_500 * KAS as u64, ..coin(&w.b, k)[0].clone() }];
                    let (b, next) = thb::reserve_deposit(&w.lib, &r, &w.script("KpfBackedDeposit"), more, w.payer(&w.b, &f)).expect("an addition");
                    let sg = ok("the owner adds", &b, &w.keys);
                    r = find(&w, &sg, &next.hash(), next, daa);
                }
                _ => {}
            }
            daa += rnd(500);
        }
        assert!((got[0] - got[1]).abs() <= 4, "seed {seed}: C {} A {}", got[0], got[1]);
        assert_eq!((r.s.called, r.s.owed), (0, 0), "the call ended");
    }
    println!("{backs} times brought back, {early} times refused before the wait was over, {shares} shares");
    assert!(backs > 0 && early > 0 && shares > 0);
}

// ---------------------------------------------------------------- the walk with options and tokens

use kpf_protocol::backed::TokenOf;
use kpf_protocol::kob::TokenState;
use kpf_protocol::option_behind as obh;
use kpf_protocol::option_build as ob;
use kpf_protocol::options::{next_day_of, Leg, OptionBilateral, Series, CALL, DAY_DAA, PUT};
use kpf_protocol::token::{TokenPosition, VaultLive};
use kpf_protocol::token_build as tkb;

const TOKEN_ID: [u8; 32] = [0x7c; 32];
const CAP: i64 = 50_000_000;

pub struct Tok {
    pub pos: OLive<TokenPosition>,
    vault: OLive<VaultLive>,
    custody: OLive<TokenState>,
}

/// What the walk of review A24F has beside the futures: option positions, their notes to a writer's reserve, and token
/// positions.
#[derive(Default)]
pub struct Extra {
    pub opts: Vec<OLive<OptionBilateral>>,
    onotes: Vec<(OLive<EitherNote>, Leg)>,
    pub toks: Vec<Tok>,
}

impl Extra {
    // (Read by review A24H's liars, `a24h/liars.rs`.)
    pub fn count(&self) -> usize {
        self.opts.len()
    }
    pub fn notes(&self) -> usize {
        self.onotes.len()
    }
    pub fn sid_b(&self, i: usize) -> [u8; 32] {
        self.opts[i].s.sid_b
    }
    pub fn last_day(&self) -> i64 {
        self.opts.iter().map(|p| p.s.legs[0].day).max().unwrap_or(0)
    }
    pub fn push_note(&mut self, n: OLive<EitherNote>, l: Leg) {
        self.onotes.push((n, l));
    }
    pub fn drop_opt(&mut self, i: usize) {
        self.opts.swap_remove(i);
    }

    /// The written options the reserve `sid` answers for: in positions, and in notes not yet applied.
    fn written(&self, sid: &[u8; 32]) -> Vec<Leg> {
        self.opts.iter().filter(|p| p.s.sid_b == *sid).map(|p| p.s.legs[0]).chain(self.onotes.iter().filter(|(n, _)| n.s.sid == *sid).map(|(_, l)| *l)).collect()
    }
    /// The option rows of `r` held to the legs; what they add to its gross, basis and floors.
    pub fn check(&self, r: &Reserve, what: &str) -> (i64, i64, i64) {
        let legs = self.written(&r.sid);
        let (mut g, mut b, mut f) = (0, 0, 0);
        for l in &legs {
            let u = obh::written_units(l);
            let e = worth(l.size, obh::held_entry(l, l.entry));
            g += l.size;
            b += if u > 0 { e } else { -e };
            f += (worth(l.size, obh::held_entry(l, l.entry) + if l.is_call() { l.premium } else { 0 }) as i128 * 500 / 10_000) as i64;
        }
        for z in r.rows.iter().filter(|z| z.key.day != 0) {
            let of: Vec<&Leg> = legs.iter().filter(|l| obh::written_key(l) == z.key).collect();
            assert!(!of.is_empty(), "{what}: an option's row with no option behind it");
            assert_eq!((z.net, z.gross), (of.iter().map(|l| obh::written_units(l)).sum(), of.iter().map(|l| l.size).sum()), "{what}: an option's row is its options");
            let e: i64 = of.iter().map(|l| worth(l.size, obh::held_entry(l, l.entry))).sum();
            assert!((z.entered - e).abs() <= 400, "{what}: an option's row's entries {} {e}", z.entered);
        }
        for l in &legs {
            assert!(r.rows.iter().any(|z| z.key == obh::written_key(l)), "{what}: a written option with no row");
        }
        (g, b, f)
    }
    /// What the written options of `sid` can ask of it beyond their entries at the prices `p` of the two markets.
    pub fn lost(&self, sid: &[u8; 32], w: &W, p: [i64; 2]) -> i64 {
        self.written(sid).iter().map(|l| owes(l, if l.market == w.tpl().market { p[0] } else { p[1] })).sum()
    }
}

/// What the writer of `l` owes at the price `x` beyond what a mark moved already.
fn owes(l: &Leg, x: i64) -> i64 {
    let (k, e) = (l.strike(), obh::held_entry(l, l.entry));
    if l.is_call() { (worth(l.size, x.max(k)) - worth(l.size, e)).max(0) } else { (worth(l.size, e) - worth(l.size, x.min(k))).max(0) }
}

fn spk_at<T>(w: &W, sg: &OSigned, h: &[u8; 32], s: T, daa: u64) -> OLive<T> {
    let i = sg.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&w.lib, h)).expect("the object's output");
    nth(sg, i, s, daa)
}

impl Walk {
    fn series(&mut self) -> (Series, usize) {
        let m = self.rnd(2) as usize;
        let t = tpl_m(&self.w, m);
        let from = self.now as i64 + 20_000 + self.rnd(3) * DAY_DAA / 2;
        let strike = (self.px[m] * (85 + self.rnd(31)) / 100 / 10_000_000).max(1) * 10_000_000;
        (Series { day: next_day_of(&t.market, from, DAY_DAA), code: if self.rnd(2) == 0 { CALL } else { PUT }, strike, terms: t }, m)
    }
    fn olive<T>(&mut self, s: T, value: i64) -> OLive<T> {
        self.k += 1;
        OLive { s, value: value as u64, id: Some(self.w.oid), op: op(500_000 + self.k), daa: self.now - 1_500 }
    }

    /// An option entered, its writer behind (`written`) or its holder.
    pub(super) fn opt_enter(&mut self, written: bool) {
        self.now += 2_000;
        let (s, m) = self.series();
        let owners = [self.w.a, self.w.b, self.w.c];
        let i = self.rnd(3) as usize;
        let j = (i + 1 + self.rnd(2) as usize) % 3;
        let n = (1 + self.rnd(8)) * SC + self.rnd(2) * self.rnd(SC);
        let x = (self.px[m] * (1 + self.rnd(12)) / 100).max(1_000_000);
        let premium = s.premium(n, x) as i64;
        let f = self.coin(&owners[0].clone());
        let script = self.w.script("KpfOrderMatchBehindOption");
        let o = EitherOrder { tpl: s.hash(), owner: xk(&owners[i]), sid: NONE, direction: 1, left: n, price: x, margin: 0, tip: 0, counter_margin: 0, margin_cap: 1_500, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [1; 8] };
        if written {
            let more = 20_000_000 + self.rnd(2) * self.rnd(10 * KAS);
            let long = EitherOrder { direction: 21, margin: premium + more, ..o };
            let short = EitherOrder { owner: xk(&owners[j]), sid: self.rs[j].r.s.sid, direction: 2, margin: BEHIND_LEAST, margin_cap: 0, seed: [2; 8], ..o };
            let (l, sh) = (self.olive(long, premium + more), self.olive(short, BEHIND_LEAST));
            let Some(row) = obh::written_row(&self.rs[j].r.s, &s.leg(n, x)) else { return self.did("an option with no row left") };
            let take = self.w.script("KpfResTakeOption");
            let wr = ob::Writer { reserve: &self.rs[j].r, seed: self.rs[j].seed, row, take: &take };
            let Ok((b, mt)) = ob::option_match_written_tx(&self.w.lib, &s, &l, &sh, &script, &wr, n, x, self.w.payer(&owners[0], &f)) else { return self.did("a written option refused") };
            let was = self.rs[j].r.s;
            let sg = self.took("a written option matched", &b);
            assert_eq!(mt.reserve.held, was.held + premium, "the premium enters the writer's reserve");
            let p = spk_at(&self.w, &sg, &mt.position.hash(), mt.position.clone(), self.now);
            self.set_r(&sg, mt.reserve);
            self.ex.opts.push(p);
            self.did("a written option");
        } else {
            let long = EitherOrder { sid: self.rs[i].r.s.sid, margin: premium + BEHIND_LEAST, ..o };
            let mg = worth(n, s.strike.max(self.px[m])) * (10 + self.rnd(60)) / 100;
            let short = BilateralOrder { tpl: s.hash(), owner: xk(&owners[j]), direction: 2, left: n, price: x, margin: mg, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [2; 8] };
            let (l, sh) = (self.olive(long, premium + BEHIND_LEAST), self.olive(short, mg));
            let Ok((b, mt)) = ob::option_match_behind_tx(&self.w.lib, &s, &l, &sh, &script, n, x, self.w.payer(&owners[0], &f)) else { return self.did("a held option refused") };
            let sg = self.took("a held option matched", &b);
            let p = spk_at(&self.w, &sg, &mt.position.hash(), mt.position.clone(), self.now);
            self.ex.opts.push(p);
            self.did("a held option");
        }
    }

    fn opt_px(&self, l: &Leg) -> i64 {
        if l.market == self.w.tpl().market { self.px[0] } else { self.px[1] }
    }

    /// An option position closed: at its day by either side, or before it by a stranger where the writer's reserve is
    /// called. The payoff is counted apart.
    pub(super) fn opt_close(&mut self, i: usize) {
        let p = self.ex.opts[i].clone();
        let l = p.s.legs[0];
        let x = self.opt_px(&l);
        let (t0, held) = (self.t0(), p.value as i64);
        let mut side = 1 + self.rnd(2);
        let script = self.w.script("KpfBiStateOptionBehind");
        let (st, tk, shown, asked) = if p.s.writer_behind() {
            let ri = self.ri(&p.s.sid_b).unwrap();
            let r = self.rs[ri].r.clone();
            let mut key = p.s.x.key_of(side).unwrap();
            if r.s.called != 0 && t0 < l.day {
                side = SIDE_B;
                key = xk(&self.w.w);
            }
            // (A side states no earlier than its time, which its mark wrote.)
            if key == p.s.x.key_of(side).unwrap() && t0 < p.s.x.time_of(side).unwrap() {
                return self.did("an option's close before its side's time");
            }
            let Ok(s) = obh::close_by(&p.s, side, x, t0, held, key, Some(&r.s)) else { return self.did("an option's close not stated") };
            (s.st, s.tk, Some(ri), Some(owes(&l, x)))
        } else {
            if t0 < p.s.x.time_of(side).unwrap() {
                return self.did("an option's close before its side's time");
            }
            let Ok(s) = p.s.close(side, &[x], t0, held) else { return self.did("an option's close not stated") };
            (s.st, s.tk, None, None)
        };
        let who = *self.w.who_of(&st.stater_key);
        let f = self.coin(&who);
        let sr = shown.map(|r| self.rs[r].r.clone());
        let b = ob::option_state_shown(&self.w.lib, &p, &script, &st, &tk.said(), sr.as_ref(), self.w.payer(&who, &f)).expect("an option's close built");
        let sg = self.took("an option's close stated", &b);
        if let Some(r) = sr {
            self.set_r(&sg, r.s);
        }
        let live = nth(&sg, 0, st, self.now);
        self.now += 1_000;
        let f = self.coin(&who);
        let sa = self.took("an option's close applied", &tb::bilateral_apply(&self.w.lib, &live, &self.w.script("KpfStmtApply"), self.w.payer(&who, &f)).expect("applied"));
        match asked {
            Some(a) => {
                let n = obh::written_note(&p.s, a);
                let o = spk_at(&self.w, &sa, &n.hash(), n, self.now);
                let was = p.s.x.a_margin;
                let end: i64 = st.outs.list().iter().filter(|o| o.key).map(|o| o.value).sum();
                let back = (worth(l.size, obh::held_entry(&l, l.entry)) - worth(l.size, if l.is_call() { x.max(l.strike()) } else { x.min(l.strike()) })) * if l.is_call() { 1 } else { -1 };
                let due = (was - back.max(0)).max(0);
                assert_eq!(end, if due < 10_000_000 { 0 } else { due }, "the holder keeps its margin less what a mark had moved too much");
                self.ex.onotes.push((o, l));
            }
            None => {
                let n = ob::holder_note_of(&p.s);
                let o = spk_at(&self.w, &sa, &n.hash(), n, self.now);
                let pay = if l.is_call() { worth(l.size, x.max(l.strike())) - worth(l.size, l.strike()) } else { worth(l.size, l.strike()) - worth(l.size, x.min(l.strike())) };
                let got = o.value as i64 - BEHIND_LEAST;
                assert!((got - pay.min(p.s.x.b_margin)).abs() <= 1 || p.s.x.b_margin - pay < 10_000_000, "the holder's reserve is brought the payoff {pay}, not {got}, of a margin of {}", p.s.x.b_margin);
                self.notes.push(ANote { n: o, legs: vec![], fees: vec![] });
            }
        }
        self.ex.opts.swap_remove(i);
        self.did(if t0 < l.day { "an option closed by a stranger behind a called reserve" } else { "an option closed at its day" });
    }

    /// The holder's mark out of the writer's reserve; or, the writer in the position, its withdrawal or a step of it.
    fn opt_mark(&mut self, i: usize) {
        let p = self.ex.opts[i].clone();
        let l = p.s.legs[0];
        let x = self.opt_px(&l);
        let (t0, held) = (self.t0(), p.value as i64);
        let script = self.w.script("KpfBiStateOptionBehind");
        if p.s.writer_behind() {
            let ri = self.ri(&p.s.sid_b).unwrap();
            let r = self.rs[ri].r.clone();
            let mx = obh::mark_max(&p.s, x, t0);
            let amount = if mx >= 10_000_000 && self.rnd(2) == 0 { mx } else { 0 };
            let Ok(s) = obh::mark_by(&p.s, amount, x, t0, held, Some(r.s.held)) else { return self.did("an option's mark not stated") };
            let who = *self.w.who_of(&s.st.stater_key);
            let f = self.coin(&who);
            let sg = self.took("an option's mark stated", &ob::option_state_shown(&self.w.lib, &p, &script, &s.st, &s.tk.said(), Some(&r), self.w.payer(&who, &f)).expect("a mark"));
            self.set_r(&sg, r.s);
            let live = nth(&sg, 0, s.st, self.now);
            self.now += 1_000;
            let on = p.s.bound_by(KIND_POSITION_WITHDRAW, SIDE_A, t0, &s.st.stater_key);
            let f = self.coin(&who);
            let (b, ma) = ob::option_mark_apply_tx(&self.w.lib, &live, &on, &s.tk, &self.rs[ri].r, &self.w.script("KpfBiApplyWithdrawOptionBehind"), self.w.payer(&who, &f)).expect("a mark's apply");
            let was = self.rs[ri].r.s;
            let sg = self.took("an option's mark applied", &b);
            let next = if ma.whole { s.after.clone().expect("after") } else { obh::given_back(&on, &s.st.stater_key, t0) };
            assert_eq!(next.hash(), ma.to);
            if !ma.whole {
                assert_eq!(ma.reserve, was);
            }
            self.set_r(&sg, ma.reserve);
            self.ex.opts[i] = spk_at(&self.w, &sg, &ma.to, next, self.now);
            self.did(if ma.whole { "an option's mark" } else { "an option's mark given back" });
        } else {
            let mx = p.s.take_max(2, &[x], t0);
            let (s, step) = if mx >= 10_000_000 {
                (p.s.take(2, mx, &[x], t0, held, (0, 0), None), false)
            } else {
                (p.s.step(2, 1, &[x], t0, held), true)
            };
            let Ok(s) = s else { return self.did("a writer's withdrawal or step not stated") };
            if t0 < p.s.x.time_of(if step { 1 } else { 2 }).unwrap() {
                return self.did("a writer's act before its stater's time");
            }
            let who = *self.w.who_of(&s.st.stater_key);
            let f = self.coin(&who);
            let sg = self.took("a writer's act stated", &ob::option_state(&self.w.lib, &p, &script, &s.st, &s.tk.said(), self.w.payer(&who, &f)).expect("built"));
            let live = nth(&sg, 0, s.st, self.now);
            self.now += 1_000;
            let f = self.coin(&who);
            let sa = self.took("a writer's act applied", &tb::bilateral_apply(&self.w.lib, &live, &self.w.script("KpfStmtApply"), self.w.payer(&who, &f)).expect("applied"));
            let after = s.after.expect("after");
            self.ex.opts[i] = spk_at(&self.w, &sa, &after.hash(), after, self.now);
            self.did(if step { "a writer stepped" } else { "a writer's withdrawal" });
        }
    }

    pub(super) fn opt_note(&mut self, i: usize) {
        let (n, l) = self.ex.onotes[i].clone();
        let ri = self.ri(&n.s.sid).unwrap();
        let f = self.coin(&self.w.f.clone());
        let s = self.w.script("KpfResApplyLeftOptionBilateral");
        let (b, a) = ob::apply_written_tx(&self.w.lib, &self.rs[ri].r, &n, &l, &s, self.w.payer(&self.w.f, &f)).unwrap_or_else(|e| panic!("an option's note that no reserve takes: {e}"));
        let was = self.rs[ri].r.s;
        let sg = self.took("an option's note applied", &b);
        self.ex.onotes.swap_remove(i);
        self.set_r(&sg, a.reserve);
        if let Some((cn, _)) = a.claim {
            let o = find(&self.w, &sg, &cn.hash(), cn, self.now);
            self.claims.push(o);
        }
        if a.reserve.called != 0 && was.called == 0 {
            self.did("a reserve called by an option");
        }
        self.did("an option's note applied");
    }

    /// Tokens of the side in the position enter a position of one side behind.
    fn tok_enter(&mut self, i: usize) {
        let p = self.pos[i].clone();
        if p.s.nb() != 1 {
            return;
        }
        let side = if p.s.behind(SIDE_A) { SIDE_B } else { SIDE_A };
        self.k += 1;
        let mine = OLive { s: TokenState::p2pk(1_000, p.s.x.key_of(side).unwrap(), Hash::from_bytes([0; 32])), value: KAS as u64, id: Some(Hash::from_bytes(TOKEN_ID)), op: op(700_000 + self.k), daa: self.now - 100 };
        let f = self.coin(&self.w.f.clone());
        let amount = 1 + self.rnd(400);
        let Ok((b, d)) = tkb::token_deposit_behind(&self.w.lib, &p, &self.w.script("KpfBiDepositTokenBehind"), &mine, amount, 1, CAP, 3_000, None, self.w.payer(&self.w.f, &f)) else { return self.did("a deposit of tokens refused") };
        let sg = self.took("a deposit of tokens", &b);
        self.pos.swap_remove(i);
        self.ex.toks.push(Tok { pos: nth(&sg, 0, d.position, self.now), vault: nth(&sg, 2, d.vault, self.now), custody: nth(&sg, 3, d.custody, self.now) });
        self.did("tokens deposited");
    }

    /// A token position ended by a side, its note to the reserve waiting, its vault paid at once: every unit and coin.
    fn tok_end(&mut self, i: usize, kind: i64) {
        let p = self.ex.toks[i].pos.clone();
        let a: Vec<i64> = p.s.x.legs.iter().map(|l| if l.market == self.w.tpl().market { self.px[0] } else { self.px[1] }).collect();
        let tp = self.rnd(2 * CAP);
        let t0 = self.t0();
        let side = 1 + self.rnd(2);
        let q = if p.s.behind(SIDE_A) { SIDE_A } else { SIDE_B };
        if kind == KIND_POSITION_LIQUIDATE && side == q {
            return;
        }
        let stater = p.s.x.key_of(stater_of(kind, side)).unwrap();
        let who = *self.w.who_of(&stater);
        let f = self.coin(&who);
        let ri = self.ri(&p.s.sids[(q - 1) as usize]).unwrap();
        let script = self.w.script("KpfBiStateTokenBehind");
        let r = tkb::token_end_shown(&self.w.lib, &p, &self.rs[ri].r, &script, kind, side, &a, tp, t0, self.w.payer(&who, &f));
        let Ok((b, st, _, e)) = r else { return self.did(if kind == KIND_POSITION_CLOSE { "a token position's close not stated" } else { "a token side's liquidation not due" }) };
        let sg = self.took("a token position's end stated", &b);
        let r = self.rs[ri].r.s;
        self.set_r(&sg, r);
        let live = nth(&sg, 0, st, self.now);
        self.now += 1_000;
        let f = self.coin(&who);
        let sa = self.took("a token position's end applied", &tb::bilateral_apply(&self.w.lib, &live, &self.w.script("KpfStmtApply"), self.w.payer(&who, &f)).expect("applied"));
        let (n, nv) = e.note.expect("a note");
        let o = find(&self.w, &sa, &n.hash(), n, self.now);
        assert_eq!(o.value as i64, nv);
        // The coins: the side's margin is what the note brings and what it is paid; tokens stand for the rest alone.
        let was = p.s.x.margin_of(3 - q);
        assert_eq!(nv - BEHIND_LEAST + e.pay_a + e.pay_b, was, "the side's coins, all of them");
        let fees = p.s.x.fees.clone();
        self.notes.push(ANote { n: o, legs: p.s.x.legs.clone(), fees });
        let t = self.ex.toks.swap_remove(i);
        let vn = p.s.vault_note(e.u);
        let live = find(&self.w, &sa, &vn.hash(), vn, self.now);
        let f = self.coin(&self.w.f.clone());
        let (b, states) = tkb::token_pay_vault(&self.w.lib, &t.vault, &live, &t.custody, &self.w.script("KpfBiPayVaultNote"), self.w.payer(&self.w.f, &f)).expect("a vault paid");
        self.took("a vault note paid", &b);
        let units = |k: [u8; 32]| states.iter().filter(|s| s.owner == k).map(|s| s.amount).sum::<i64>();
        assert_eq!((units(p.s.x.key_of(q).unwrap()), units(p.s.x.key_of(3 - q).unwrap())), (e.u, p.s.tl.amount - e.u), "every unit to its key");
        self.did(if kind == KIND_POSITION_CLOSE { "a token position closed" } else { "a token side liquidated" });
    }

    pub(super) fn step2(&mut self) {
        let (no, nt) = (self.ex.opts.len() as i64, self.ex.toks.len() as i64);
        // (An option whose day has come is closed soon.)
        if let Some(i) = self.ex.opts.iter().position(|p| p.s.legs[0].day <= self.now as i64 - 200) {
            if self.rnd(3) == 0 {
                self.now += 200;
                self.opt_close(i);
                return self.check("an option closed");
            }
        }
        let what = match self.rnd(100) {
            0..=6 if no < 10 => { self.now += 1_000; let w = self.rnd(3) > 0; self.opt_enter(w); "an option entered" }
            7..=11 if no > 0 => { self.now += 3_000; let i = self.rnd(no) as usize; self.opt_mark(i); "an option marked" }
            12 if no > 0 => { self.now += 3_000; let i = self.rnd(no) as usize; self.opt_close(i); "an option closed" }
            13..=17 if !self.ex.onotes.is_empty() => { let i = self.rnd(self.ex.onotes.len() as i64) as usize; self.opt_note(i); "an option's note" }
            18..=21 if nt < 5 && !self.pos.is_empty() => { self.now += 1_000; let i = self.rnd(self.pos.len() as i64) as usize; self.tok_enter(i); "tokens" }
            22..=25 if nt > 0 => { self.now += 3_000; let i = self.rnd(nt) as usize; let k = if self.rnd(3) == 0 { KIND_POSITION_LIQUIDATE } else { KIND_POSITION_CLOSE }; self.tok_end(i, k); "a token position's end" }
            _ => return self.step(),
        };
        self.check(what);
    }

    fn drain2(&mut self) {
        let last = self.ex.opts.iter().map(|p| p.s.legs[0].day).max().unwrap_or(0).max(self.now as i64);
        self.now = last as u64 + 2_000;
        while !self.ex.opts.is_empty() {
            self.now += 5_000;
            let n = self.ex.opts.len();
            for _ in 0..12 {
                if self.ex.opts.len() == n { self.opt_close(0); }
            }
            assert!(self.ex.opts.len() < n, "an option position that nothing ends at its day");
            self.check("drain, an option");
        }
        while !self.ex.onotes.is_empty() {
            self.opt_note(0);
            self.check("drain, an option's note");
        }
        while !self.ex.toks.is_empty() {
            self.now += 5_000;
            let n = self.ex.toks.len();
            for _ in 0..12 {
                if self.ex.toks.len() == n { self.tok_end(0, KIND_POSITION_CLOSE); }
                if self.ex.toks.len() == n { self.tok_end(0, KIND_POSITION_LIQUIDATE); }
            }
            assert!(self.ex.toks.len() < n, "a token position that nothing ends");
            self.check("drain, a token position");
        }
        self.drain();
    }
}

/// The walk of review A24C with options, held by a side behind or written by one, and with tokens as the margin of the side
/// facing a reserve, over the same three reserves: `A24F_ACTS` acts a seed, `A24F_SEEDS` seeds.
#[test]
fn walk_with_options_and_tokens() {
    let get = |n: &str, d: usize| std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (acts, seeds) = (get("A24F_ACTS", 200), get("A24F_SEEDS", 4));
    let mut all: BTreeMap<&str, usize> = BTreeMap::new();
    for i in 0..seeds {
        let held = [[60 * KAS, 40 * KAS, 25 * KAS], [400 * KAS, 300 * KAS, 200 * KAS]][i % 2];
        let mut k = Walk::new(0xA24F_0001 + i as u64, held, i % 4 == 3);
        for _ in 0..acts {
            k.step2();
        }
        k.drain2();
        println!("seed {i}: {acts} acts; {:?}", k.did);
        for (n, v) in &k.did {
            *all.entry(*n).or_insert(0usize) += v;
        }
    }
    println!("ALL {seeds} seeds of {acts}: {all:?}");
}

/// A24C-F5, its edges, on a close's apply and a note's: one to four coins of keys pass, a fifth is refused, and so is a coin
/// of a script, though it asks nothing of the outputs and is under no covenant.
#[test]
fn a24f_held_what_stands_alone_takes_four_coins_of_keys() {
    let w = world();
    let rb = open(&w, &w.b, 100 * KAS, 100);
    let n = 10 * SC;
    let long = place(&w, &order(&w, &w.a, None, 1, n, P10, 30 * KAS, true), 101);
    let short = place(&w, &order(&w, &w.b, Some(&rb), 2, n, P10, 0, true), 102);
    let e = enter(&w, &long, &short, None, Some(&rb), n, P10);
    let f = coin(&w.a, 103);
    let (b, st, _, en) = end_built1(&w.lib, &e.pos, &w.script("KpfBiStateBehind"), KIND_POSITION_CLOSE, SIDE_A, P10 * 11 / 10, T0, w.payer(&w.a, &f)).expect("a close");
    let sg = ok("a close", &b, &w.keys);
    let live = nth(&sg, 0, st, LANDED);
    let coins = |k: u32| -> Vec<KeyUtxo> { (0..k).map(|i| KeyUtxo { amount: 2 * KAS as u64, ..fund_at(xk(&w.f), 300 + i, 6_000) }).collect() };
    let apply_with = |k: u32| {
        let f = coins(k);
        tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("built")
    };
    for k in 1..=4 {
        assert_eq!(apply_with(k).tx.inputs.len(), 2 + k as usize);
        ok("an apply", &apply_with(k), &w.keys);
    }
    refused_at("an apply with five coins", &apply_with(5), &w.keys, 1);
    let sa = ok("an apply", &apply_with(1), &w.keys);
    let note = find(&w, &sa, &en.note.hash(), en.note, 6_600);
    let leg = w.tpl().leg(n, P10);
    let note_with = |k: u32| {
        let f = coins(k);
        eb::apply_behind(&w.lib, e.rb.as_ref().unwrap(), &note, &[leg], &w.script("KpfResApplyLeftBilateral"), w.payer(&w.f, &f)).expect("built").0
    };
    for k in 1..=4 {
        ok("a note applied", &note_with(k), &w.keys);
    }
    refused_at("a note applied with five coins", &note_with(5), &w.keys, 1);
}

/// A24F-9, closed (decision 389). A leg of half a KAS closes against a called reserve: its floor, 0.025 KAS, is due at once
/// and the rest is a claim. Beside the claim's output a block takes no payment as small, so the builder fills it up out of
/// the sender's coin, by no more than it needs. The reserve pays the floor alone. A payment a block takes is not touched.
#[test]
fn a24f_9_a_small_floor_beside_a_claim_is_filled_up_by_its_sender() {
    let w = world();
    let rb = open(&w, &w.b, 300 * KAS, 100);
    let n = SC / 20;
    let long = place(&w, &order(&w, &w.a, None, 1, n, P10, 30 * KAS, true), 101);
    let short = place(&w, &order(&w, &w.b, Some(&rb), 2, n, P10, 0, true), 102);
    let e = enter(&w, &long, &short, None, Some(&rb), n, P10);
    let mut r = e.rb.clone().unwrap();
    // (Called, as a note it could not pay leaves it: it owes 100 KAS and holds 50.)
    r.s = Reserve { held: 50 * KAS, owed: 100 * KAS, called: 1, basis: r.s.basis + 100 * KAS, ..r.s }.with_level(5 * KAS, 0, 0);
    r.value = (51 * KAS) as u64;
    let (note, _, _) = end(&w, &e.pos, KIND_POSITION_CLOSE, SIDE_A, P10 * 11 / 10, 103);
    assert_eq!(note.s.asked, 5_000_000);
    let leg = w.tpl().leg(n, P10);
    let (sg, a) = apply(&w, &r, &note, Some(&leg), 105);
    let got = paid(&sg, &xk(&w.a));
    println!("the floor of {} KAS is paid as {}", a.paid as f64 / 1e8, got as f64 / 1e8);
    assert_eq!((a.paid, a.reserve.held), (2_500_000, r.s.held + a.came - 2_500_000), "the reserve pays the floor");
    assert!((3_000_000..=4_500_000).contains(&got), "filled up by what the transaction needs: {got}");
    // The same payment with no claim beside it goes out as a block takes it alone.
    r.s = Reserve { called: 0, owed: 0, held: 300 * KAS, basis: e.rb.as_ref().unwrap().s.basis, ..r.s }.with_level(0, 0, 0);
    r.value = (301 * KAS) as u64;
    let (sg, a) = apply(&w, &r, &note, Some(&leg), 107);
    assert_eq!((a.paid, a.claim.is_none(), paid(&sg, &xk(&w.a))), (5_000_000, true, 5_000_000));
}
