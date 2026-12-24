//! Review A24F (docs/audit/REVIEW-A24F-payment-fixes.md): the fixes of the payment and reserve path attacked, on the
//! world of review A24C. `a24f_N_...` shows finding N as it is today; `walk_with_options_and_tokens` is the random walk
//! of the 249 form with an option leg on either side of a reserve and with tokens as a margin.
use super::*;

use kpf_protocol::bilateral_build as bb;
use kpf_protocol::exit::ExitNote;

fn note_coins(sg: &OSigned, w: &W, h: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().find(|o| o.script_public_key == hash_spk(&w.lib, h)).map(|o| o.value as i64).expect("the object")
}

/// A24F-1. Both sides behind: what a failed execution of A's ticket leaves in the position, B's ticket pays its own
/// executor with. So failing A's ticket late and then executing one of B's takes one fee of A's a round, and after as many
/// rounds as A's ticket holds fees nobody can execute A's stop.
#[test]
fn a24f_1_the_other_sides_ticket_takes_what_a_failed_execution_left() {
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
    let mut nt = ticket(&w, &pos, SIDE_A, P10 * 99 / 100, 0, fee, KAS, 103);
    let p = P10 * 98 / 100;
    let start = nt.value as i64;
    let me = xk(&w.w);
    // What the attacker's key pays in bonds and has back, its fees apart; every coin is its own.
    let mut net = 0i64;
    let mut t0 = 10_000i64;
    let mut rounds = 0;
    while nt.value as i64 - fee >= 10_000_000 {
        rounds += 1;
        // The stop stated for a time already past the max delay, when the level had been passed or not: it is void.
        let f = vec![fund_at(me, 200 + rounds * 10, t0 as u64)];
        let (b, st, _, _) = eb::exit_behind(&w.lib, &pos, &nt, &w.script("KpfBiStateBehind"), SIDE_A, &[p], t0, me, None, w.payer(&w.w, &f)).or_else(|_| eb::exit_behind(&w.lib, &pos, &nt, &w.script("KpfBiStateBehind"), SIDE_A, &[p], t0, me, Some(&ra), w.payer(&w.w, &f))).expect("A's ticket executed");
        let sg = ok("A's ticket executed", &b, &w.keys);
        if let Some(i) = sg.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&w.lib, &ra.s.hash())) {
            ra = nth(&sg, i, ra.s, t0 as u64 + 200);
        }
        let took = nt.value as i64 - note_coins(&sg, &w, &nt.s.hash());
        assert_eq!(took, fee, "a fee leaves A's ticket every round");
        nt = find(&w, &sg, &nt.s.hash(), nt.s, t0 as u64 + 200);
        net -= st.bond;
        let landed = t0 as u64 + 200;
        let live = nth(&sg, 0, st, landed);
        let on = pos.s.bound_by(KIND_POSITION_CLOSE, SIDE_A, t0, &me);
        let f = vec![fund_at(me, 201 + rounds * 10, landed)];
        let shown = [[&[0x20u8][..], &on.fixed()[..]].concat(), on.moving()].concat();
        let b = thb::stated_void_shown(&w.lib, &live, &shown, &w.script("KpfStmtVoid"), me, w.payer(&w.w, &f)).expect("a void");
        let sv = ok("void: it landed late", &b, &w.keys);
        // (All but the change, which is hundreds of KAS.)
        let mine: Vec<i64> = sv.tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&me)).map(|o| o.value as i64).collect();
        let back = mine.iter().filter(|v| **v < 100 * KAS).sum::<i64>();
        println!("the bond {} KAS, of which back {}", st.bond as f64 / 1e8, back as f64 / 1e8);
        net += back;
        let after = on.voided(&st, landed);
        assert_eq!(after, pos.s, "the position as it was");
        pos = find(&w, &sv, &after.hash(), after, landed + 10);
        assert_eq!(pos.value as i64 - pos.s.pot(), fee, "A's fee is in the position");
        // B's own ticket, at a level always passed, keeping all but a hundredth: its fee is A's.
        let size = pos.s.x.legs[0].size;
        let bt = ticket(&w, &pos, SIDE_B, 100 * P10, size - size / 100, fee, KAS, 300 + rounds * 10);
        let t1 = t0 + 1_000;
        let f = vec![fund_at(me, 202 + rounds * 10, t1 as u64)];
        let (b, st, tk, _) = eb::ticket_part_behind(&w.lib, &pos, &bt, &w.script("KpfBiStateBehind"), SIDE_B, P10, t1, me, None, w.payer(&w.w, &f)).expect("B's ticket");
        let sg = ok("B's ticket executed", &b, &w.keys);
        assert_eq!(note_coins(&sg, &w, &bt.s.hash()), bt.value as i64, "B's ticket pays nothing");
        net -= st.bond;
        let live = nth(&sg, 0, st, t1 as u64 + 10);
        let on = pos.s.bound_by(KIND_POSITION_WITHDRAW, SIDE_B, t1, &me);
        let f = vec![fund_at(me, 203 + rounds * 10, t1 as u64 + 800)];
        let (b, mb) = eb::apply_mark_both(&w.lib, &live, &on, &tk, &ra, &rb, &w.script("KpfBiApplyWithdrawBehind"), &w.script("KpfResSettleBilateral"), w.payer(&w.w, &f)).expect("applied");
        let sg = ok("B's part applied", &b, &w.keys);
        net += st.bond + fee;
        assert!(sg.tx.outputs.iter().any(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&me) && o.value as i64 >= st.bond + fee), "its executor has A's fee");
        let (x, y) = (mb.ma.reserve, mb.settled);
        let (xa, xb) = if x.sid == ra.s.sid { (x, y) } else { (y, x) };
        ra = find(&w, &sg, &xa.hash(), xa, t1 as u64 + 900);
        rb = find(&w, &sg, &xb.hash(), xb, t1 as u64 + 900);
        pos = find(&w, &sg, &mb.ma.position.hash(), mb.ma.position.clone(), t1 as u64 + 900);
        assert_eq!(pos.value as i64, pos.s.pot(), "nothing is left for A's next execution");
        t0 = t1 + 3_000;
    }
    println!("{rounds} rounds: A's ticket of {} KAS holds {}; the attacker is out {} KAS of bonds, its transactions' fees apart", start as f64 / 1e8, nt.value as f64 / 1e8, -net as f64 / 1e8);
    assert_eq!((rounds, nt.value as i64), (4, fee), "what is left does not pay the fee and stay an output");
    // The stop is due now, honestly, and nobody can execute it.
    let f = vec![fund_at(me, 999, t0 as u64)];
    let r = eb::exit_behind(&w.lib, &pos, &nt, &w.script("KpfBiStateBehind"), SIDE_A, &[p], t0, me, Some(&ra), w.payer(&w.w, &f));
    println!("the stop now: {:?}", r.as_ref().err().map(|e| e.to_string()));
    assert!(r.is_err() || run(&r.unwrap().0, &w.keys).is_err());
}

/// A24F-2. Two claimants of the same gain on one reserve. Applied close after close they have the same; where the first
/// is counted whole by `back` before the other's note lands, it has all. The bond a dispute of the other's close costs.
#[test]
fn a24f_2_back_pays_the_first_close_and_leaves_the_second_its_floor() {
    let run_with = |a_first: bool| {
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
        // A's close, the reserve shown: what whoever disputes it stakes and loses where it is right.
        let f = coin(&w.a, 140);
        let (_, st, _, _) = eb::end_behind_shown(&w.lib, &ps[1], &r, &w.script("KpfBiStateBehind"), KIND_POSITION_CLOSE, SIDE_A, &[p1], T0, w.payer(&w.a, &f)).expect("A's close");
        let bond = st.bond;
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
        for i in [0, 1] {
            if i == 1 && !a_first {
                // C (or anyone) in the block of C's own note: every claim counted whole; C's paid.
                let f = coin(&w.f, k);
                let (b, next) = eb::back_behind(&w.lib, &r, &w.script("KpfResWithdrawBilateral"), w.payer(&w.f, &f)).expect("brought back");
                let sg = ok("back", &b, &w.keys);
                r = find(&w, &sg, &next.hash(), next, 7_000);
                let (sg, a) = apply(&w, &r, &claims[0].1, None, k + 1);
                got[0] += a.to_key;
                claims.clear();
                r = find(&w, &sg, &a.reserve.hash(), a.reserve, 7_000);
            }
            let (sg, a) = apply(&w, &r, &notes[i], Some(&leg), k + 2);
            got[i] += a.to_key;
            r = find(&w, &sg, &a.reserve.hash(), a.reserve, 7_000);
            if let Some((cn, _)) = a.claim {
                claims.push((i, find(&w, &sg, &cn.hash(), cn, 7_000)));
            }
            k += 5;
        }
        for z in 0..12u32 {
            let Some(i) = (0..claims.len()).find(|i| share_paid(&r.s, &claims[*i].1.s, claims[*i].1.value as i64).is_ok()) else { break };
            let f = coin(&w.f, 180 + z);
            let (b, sp) = eb::call_pay_behind(&w.lib, &r, &claims[i].1, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &f)).expect("a share");
            let sg = ok("a share", &b, &w.keys);
            got[claims[i].0] += sp.paid;
            r = find(&w, &sg, &sp.reserve.hash(), sp.reserve, 7_200);
            match sp.again {
                Some(g) => claims[i].1 = find(&w, &sg, &g.hash(), g, 7_200),
                None => { claims.remove(i); }
            }
        }
        (got, bond)
    };
    let (even, bond) = run_with(true);
    let (first, _) = run_with(false);
    println!("no back between: C {} A {}; back in the block of C's note: C {} A {}; the bond of A's close {}", even[0] as f64 / 1e8, even[1] as f64 / 1e8, first[0] as f64 / 1e8, first[1] as f64 / 1e8, bond as f64 / 1e8);
    assert!((even[0] - even[1]).abs() < KAS, "the level is the same for both");
    assert_eq!(first[0], 800 * KAS);
    assert!(even[1] - first[1] > 340 * KAS && first[0] - even[0] > bond + 100 * KAS, "worth more than the bond a dispute of A's close loses");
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
    opts: Vec<OLive<OptionBilateral>>,
    onotes: Vec<(OLive<EitherNote>, Leg)>,
    pub toks: Vec<Tok>,
}

impl Extra {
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
    fn opt_enter(&mut self, written: bool) {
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
    fn opt_close(&mut self, i: usize) {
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

    fn opt_note(&mut self, i: usize) {
        let (n, l) = self.ex.onotes[i].clone();
        let ri = self.ri(&n.s.sid).unwrap();
        let f = self.coin(&self.w.f.clone());
        let s = self.w.script("KpfResApplyLeftOptionBilateral");
        let (b, a) = match ob::apply_written_tx(&self.w.lib, &self.rs[ri].r, &n, &l, &s, self.w.payer(&self.w.f, &f)) {
            Err(e) if e.to_string().contains("too small to be mined") => {
                self.did("an option's note too small for the tool");
                let a = obh::apply_written(&self.rs[ri].r.s, &n.s, &l, n.value as i64).expect("applied");
                let more = Applied { to_key: a.to_key.max(TOP), ..a.clone() };
                (ob::apply_written_as(&self.w.lib, &self.rs[ri].r, &n, &l, &more, &s, self.w.payer(&self.w.f, &f)).expect("topped up"), a)
            }
            x => x.unwrap_or_else(|e| panic!("an option's note that no reserve takes: {e}")),
        };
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

    fn step2(&mut self) {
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

/// What a payment is filled up to so that a block takes its output.
const TOP: i64 = 10_000_000;

/// The note `n` applied to `r`, its key paid `TOP` where the reserve pays less, the rest the funder's: the transaction,
/// and what the reserve paid.
pub fn topped_up(w: &W, r: &OLive<Reserve>, n: &ANote, p: Payer) -> (OBuilt, Applied) {
    let a = apply_fees(&r.s, &n.n.s, &n.legs, &n.fees, n.n.value as i64).expect("applied");
    let more = Applied { to_key: a.to_key.max(TOP), ..a.clone() };
    (eb::apply_behind_fees_as(&w.lib, r, &n.n, &n.legs, &n.fees, &more, &w.script(eb::payer_of_fees(n.legs.len(), &n.fees)), p).expect("topped up"), a)
}

/// A24F-9. A leg of half a KAS closes against a called reserve: its floor, 0.025 KAS, is due at once and the rest is a claim.
/// The builder fills a small payment up to what a block takes alone, and not to what it takes beside a claim: the tool
/// makes no transaction of the note, and the row stays. The script takes the same act filled up further.
#[test]
fn a24f_9_a_small_floor_beside_a_claim_is_not_applied_by_the_tool() {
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
    let f = coin(&w.f, 105);
    let no = eb::apply_behind(&w.lib, &r, &note, &[leg], &w.script("KpfResApplyLeftBilateral"), w.payer(&w.f, &f)).err().map(|e| e.to_string());
    println!("the tool: {no:?}");
    assert!(no.is_some_and(|e| e.contains("too small to be mined")));
    let an = ANote { n: note, legs: vec![leg], fees: vec![] };
    let f = coin(&w.f, 106);
    let (b, a) = topped_up(&w, &r, &an, w.payer(&w.f, &f));
    let sg = ok("filled up by its sender", &b, &w.keys);
    assert_eq!((a.paid, paid(&sg, &xk(&w.a))), (2_500_000, TOP));
}
