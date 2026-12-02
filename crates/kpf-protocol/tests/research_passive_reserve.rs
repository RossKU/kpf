//! Research, numbers only (docs/RESEARCH-PASSIVE-SHARD.md): a reserve that asks nothing of its owner after it is
//! opened. No entry is signed by its owner: a leg enters by a rule the reserve said when it was opened (a spread on
//! the price a statement says, a lean against the reserve's own net, caps), and whoever comes is taken or refused.
//!
//! Every assumption, in one place (nothing here is a script; the scripts count sompi, this model f64 KAS):
//!
//! - **The reserve** opens with `C0` = 100,000 KAS; its owner never adds, withdraws or hedges. One market. Its books are
//!   exact (net units, gross units, what the legs were entered at), as section 12 of ARCHITECTURE-CLEARING has
//!   them. The upper and lower requirement are 17.8f's (`gross_rate_up`): the maintenance rate and the tolerance of
//!   the net's worth, and the rate on the gross of the gross's.
//! - **The gate** (17.8c): a leg enters where what the reserve holds, less what it owes, is at least its upper
//!   requirement with the leg, or where the leg does not raise it. **The call** (14.6): where the books' equity at
//!   the price moved the tolerance in the reserve's favour is below the lower level, every leg leaves at the price,
//!   no band; what positions that lost owe comes in as far as their coins go; winners and IOUs are paid
//!   at one share. The owner adds nothing, so a called reserve goes on with what is left.
//! - **The price** moves every step of ten seconds by a withdrawal from what the XAG/KAS feed moved over ten seconds
//!   (`run/feedlog/oracle.jsonl`, 17,813 pairs, 29 November 09:10 to 1 December 11:58 UTC, a range of 8.2 %;
//!   `MOVED_10S`, millionths of the price at 25 points, straight between them). Steps are withdrawn apart: on that log
//!   the variance over 300 s is 1.02 times thirty of 10 s, so a withdrawn day moves as the log's did (3.6 % a day).
//!   No momentum and no drift: the withdrawals are centred (the log fell 3.2 % in its 51 hours: `drift`), so a price a
//!   step on is the price now, on average. A **jump**, where a test says one: once a day,
//!   at a step withdrawn at random, the price moves by it, up or down.
//! - **A tick is a step, and a max delay is one tick**: a statement says the price of the tick it lands in or of
//!   the one before (15.23 has ticks of 2 s and a max delay of 10 s: five ticks to choose from, not two; the
//!   replay's table of the best reading within a max delay says what that adds).
//! - **A stated price** may be off the committee's by the tolerance and stand. A user's tool leaves a safety of
//!   16 bp (two readers of one tick were 15.5 bp apart at the most: 15.23) and takes the rest in its favour, at its
//!   entry and its leaving, where the check is two-sided. Where it is one-sided (the rule holds the price on the
//!   reserve's side of the committee's, and nothing on the user's) it takes nothing.
//! - **The band** (14.9): a leg that leaves at a gain is paid the gain less twice the tolerance of its worth, and
//!   nothing below nothing; one that lost pays its loss whole. Taken where the leaving's check is two-sided, and
//!   not where it is one-sided (its reason, prices stated the tolerance off, is gone there).
//! - **An entry's price**, for a long `d = 1` or a short `d = -1`: the stated price times `1 + d spread + lean n`,
//!   where `n` is the users' net worth after the leg over what the reserve holds (above nothing: users long). The
//!   holding fee a day (15.19) is `fee + max(0, d fee_lean n)` of the leg's worth, fixed at the entry, never paid
//!   to a user. **Next tick**: the user sends a request; it is priced at the tick after it lands (one step on),
//!   which the user did not see; it is filled only within the most the user said it pays.
//! - **Caps of the rule**: an entry at most `one_cap` of what the reserve holds; the users' net at most `net_cap`
//!   times it, unless the leg lessens it; at most `tick_cap` of it entered at one tick. A hundred entries a step at
//!   most (one a block: every entry spends the reserve, 17.8e).
//! - **Ordinary users** arrive one at most a step (`rate`), long with the chance `longs`, worth 100 to 500 KAS
//!   evenly, hold a time withdrawn with the mean `hold` (24 h), and enter where what the entry costs them (against the
//!   price now, with the fee for the mean hold) is at most what they would pay, withdrawn evenly from nothing to
//!   `reserve` (40 bp). With a stale tick allowed they state whichever of the two ticks costs them less. They post
//!   twice what an entry asks (the maintenance rate and the tolerance), are liquidated at the maintenance at the
//!   price of the step (whoever watches comes every step; the fee of a step is the liquidator's, out of the user's
//!   coins), and leave at the end of their time, stating whichever of the two ticks pays them more.
//! - **Arbitrageurs** come with the chance `arb_rate` a step and take the way that lessens the users' net where
//!   the entry pays them at least `arb_need` (they hedge elsewhere; what that costs them is in `arb_need`), a
//!   quarter of the net or one entry's cap, whichever is less; they hold as ordinary users do.
//! - **Choosers** look at every step: they state the tick before, having seen the price now, and enter (each at
//!   the entry cap, up to a hundred a step) while the entry is worth more than `chooser_need` to them; they leave
//!   an hour on as an ordinary user leaves. With next-tick entries there is nothing for them to see, and they do
//!   not come.
//! - Not in it: what the user pays to send (fees of the chain, a keeper's fee), the committee (honest and
//!   answering), a dispute (every price is right within its check), more than one market, notes waiting for a
//!   block (paid at once as far as the reserve holds; the rest waits as an IOU and is paid first from
//!   what comes in), a position of more than one leg.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

const C0: f64 = 100_000.0;
const DAY: usize = 8_640;
const A_STEP: usize = 100;
const SAFETY: f64 = 0.0016;
const MARGIN_X: f64 = 2.0;
const ORD: usize = 0;
const ARB: usize = 1;
const CHOOSER: usize = 2;

const QS: [f64; 25] = [0., 5., 10., 25., 50., 100., 250., 500., 1000., 2000., 3000., 4000., 5000., 6000., 7000., 8000., 9000., 9500., 9750., 9900., 9950., 9975., 9990., 9995., 10000.];
const MOVED_10S: [f64; 25] = [-5173., -2395., -1980., -1661., -1362., -1095., -815., -611., -421., -242., -136., -62., 0., 61., 137., 241., 423., 600., 789., 1075., 1308., 1547., 1882., 2320., 3407.];

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn exp(&mut self, mean: f64) -> f64 {
        -mean * (1.0 - self.f()).ln()
    }
}

/// The mean of the 25 points' withdraw, in millionths: the log fell 3.2 % in its 51 hours, which the points carry
/// (1.6 % a day withdrawn); a drift is not what is asked, so every withdrawal is less by it.
fn drift() -> f64 {
    static D: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *D.get_or_init(|| (0..QS.len() - 1).map(|k| (MOVED_10S[k] + MOVED_10S[k + 1]) / 2.0 * (QS[k + 1] - QS[k]) / 10_000.0).sum())
}

/// A ten seconds' move, of the price.
fn moved(g: &mut Rng) -> f64 {
    let u = g.f() * 10_000.0;
    let k = QS.iter().rposition(|x| *x <= u).unwrap().min(QS.len() - 2);
    (MOVED_10S[k] + (MOVED_10S[k + 1] - MOVED_10S[k]) * (u - QS[k]) / (QS[k + 1] - QS[k]) - drift()) / 1e6
}

#[derive(Clone, Copy)]
struct Terms {
    mmr: f64,
    tol: f64,
    liq: f64,
}
impl Terms {
    fn gross_lo(&self) -> f64 {
        ((self.mmr - 3.0 * self.tol) / 2.0).max(0.0)
    }
    /// 17.8f, `reserve::gross_rate_up`.
    fn gross_up(&self) -> f64 {
        let (lo, net) = (self.gross_lo(), self.mmr - self.tol);
        if net >= lo + 2.0 * self.tol { (lo + net) / 2.0 } else { lo + self.tol }
    }
}
const RUNS: Terms = Terms { mmr: 0.05, tol: 0.005, liq: 0.005 };
const HUNDRED: Terms = Terms { mmr: 0.0075, tol: 0.0025, liq: 0.0025 };

#[derive(Clone, Copy)]
struct Rule {
    spread: f64,
    lean: f64,
    fee: f64,
    fee_lean: f64,
    one_cap: f64,
    net_cap: f64,
    tick_cap: f64,
    next_tick: bool,
    entry_one_sided: bool,
    exit_one_sided: bool,
}

#[derive(Clone, Copy)]
struct World {
    t: Terms,
    r: Rule,
    longs: f64,
    rate: f64,
    reserve: f64,
    hold: f64,
    arb_rate: f64,
    arb_need: f64,
    choosers: bool,
    chooser_need: f64,
    chooser_hold: usize,
    jump: f64,
    days: usize,
    paths: usize,
    seed: u64,
}

/// The form a test starts from: the runs' terms, a stale tick allowed, both checks two-sided with the band, a
/// spread of 5 bp, no lean, no fee; users of both ways alike; choosers.
fn base() -> World {
    World {
        t: RUNS,
        r: Rule { spread: 0.0005, lean: 0.0, fee: 0.0, fee_lean: 0.0, one_cap: 0.01, net_cap: 2.0, tick_cap: f64::INFINITY, next_tick: false, entry_one_sided: false, exit_one_sided: false },
        longs: 0.5,
        rate: 0.12,
        reserve: 0.004,
        hold: DAY as f64,
        arb_rate: 0.05,
        arb_need: 0.0015,
        choosers: true,
        chooser_need: 0.005,
        chooser_hold: 360,
        jump: 0.0,
        days: 5,
        paths: 64,
        seed: 1,
    }
}
/// The form this research recommends (the paper's "A first form"): a request priced at the next tick, checked on
/// the reserve's side only, at entry and at leaving, so no band.
fn first_form() -> World {
    let mut w = base();
    w.r.next_tick = true;
    w.r.entry_one_sided = true;
    w.r.exit_one_sided = true;
    w.chooser_need = 0.0001;
    w
}

#[derive(Clone, Copy)]
struct Leg {
    d: f64,
    u: f64,
    e: f64,
    m: f64,
    fee_day: f64,
    t_in: usize,
    serial: u64,
    who: usize,
}

#[derive(Clone, Copy)]
struct Request {
    d: f64,
    worth: f64,
    seen: f64,
    most: f64,
    who: usize,
    hold: usize,
}

#[derive(Default, Clone)]
struct Out {
    path_days: f64,
    paths: f64,
    daily: Vec<f64>,
    entries: [f64; 3],
    worth_in: [f64; 3],
    refused: f64,
    declined: f64,
    written: f64,
    stale: f64,
    band: f64,
    exit_edge: f64,
    fees: f64,
    short: f64,
    unpaid_call: f64,
    calls: f64,
    unpaid: f64,
    unpaid_paths: f64,
    dead_paths: f64,
    chooser_res: f64,
    chooser_worth: f64,
    net_sum: f64,
    net_max: f64,
    gross_sum: f64,
    req_sum: f64,
    req_max: f64,
    samples: f64,
    result: f64,
    coins_low: f64,
}
impl Out {
    fn merge(&mut self, o: Out) {
        self.path_days += o.path_days;
        self.paths += o.paths;
        self.daily.extend(o.daily);
        for (a, b) in self.entries.iter_mut().zip(o.entries) {
            *a += b;
        }
        for (a, b) in self.worth_in.iter_mut().zip(o.worth_in) {
            *a += b;
        }
        self.refused += o.refused;
        self.declined += o.declined;
        self.written += o.written;
        self.stale += o.stale;
        self.band += o.band;
        self.exit_edge += o.exit_edge;
        self.fees += o.fees;
        self.short += o.short;
        self.unpaid_call += o.unpaid_call;
        self.calls += o.calls;
        self.unpaid += o.unpaid;
        self.unpaid_paths += o.unpaid_paths;
        self.dead_paths += o.dead_paths;
        self.chooser_res += o.chooser_res;
        self.chooser_worth += o.chooser_worth;
        self.net_sum += o.net_sum;
        self.net_max = self.net_max.max(o.net_max);
        self.gross_sum += o.gross_sum;
        self.req_sum += o.req_sum;
        self.req_max = self.req_max.max(o.req_max);
        self.samples += o.samples;
        self.result += o.result;
        self.coins_low = self.coins_low.min(o.coins_low);
    }
    /// The reserve's result a day, of its capital (mean over path-days).
    fn a_day(&self) -> f64 {
        self.result / C0 / self.path_days
    }
    /// What the rule takes and gives a day, of the capital: the result less what the price did to the books' net,
    /// which is nothing on average (the price is withdrawn with no drift and nothing lets a user see the steps to come
    /// once its leg is in).
    fn edge(&self) -> f64 {
        (self.written + self.stale + self.band + self.exit_edge + self.fees - self.short + self.unpaid_call) / C0 / self.path_days
    }
    fn worst_day(&self) -> f64 {
        self.daily.iter().cloned().fold(f64::INFINITY, f64::min)
    }
    fn day_at(&self, q: f64) -> f64 {
        let mut d = self.daily.clone();
        d.sort_by(|a, b| a.partial_cmp(b).unwrap());
        d[((d.len() as f64 - 1.0) * q) as usize]
    }
    fn net_mean(&self) -> f64 {
        self.net_sum / self.samples.max(1.0)
    }
    fn req_mean(&self) -> f64 {
        self.req_sum / self.samples.max(1.0)
    }
    fn chooser_bp(&self) -> f64 {
        if self.chooser_worth > 0.0 { self.chooser_res / self.chooser_worth * 1e4 } else { 0.0 }
    }
}

struct Sim<'a> {
    w: &'a World,
    bias_in: f64,
    bias_out: f64,
    band: f64,
    p: f64,
    prev: f64,
    s: usize,
    coins: f64,
    owed: f64,
    slots: Vec<Option<Leg>>,
    free: Vec<usize>,
    serial: u64,
    exits: BinaryHeap<Reverse<(usize, u64, usize)>>,
    longs_at: BinaryHeap<(i64, u64, usize)>,
    shorts_at: BinaryHeap<Reverse<(i64, u64, usize)>>,
    net_u: f64,
    gross_u: f64,
    basis: f64,
    tick_in: [f64; 2],
    waiting: Vec<Request>,
    chooser_claims: f64,
    o: Out,
}

impl<'a> Sim<'a> {
    fn new(w: &'a World) -> Self {
        let b = (w.t.tol - SAFETY).max(0.0);
        Sim {
            w,
            bias_in: if w.r.entry_one_sided { 0.0 } else { b },
            bias_out: if w.r.exit_one_sided { 0.0 } else { b },
            band: if w.r.exit_one_sided { 0.0 } else { 2.0 * w.t.tol },
            p: 17.0,
            prev: 17.0,
            s: 0,
            coins: C0,
            owed: 0.0,
            slots: vec![],
            free: vec![],
            serial: 0,
            exits: BinaryHeap::new(),
            longs_at: BinaryHeap::new(),
            shorts_at: BinaryHeap::new(),
            net_u: 0.0,
            gross_u: 0.0,
            basis: 0.0,
            tick_in: [0.0; 2],
            waiting: vec![],
            chooser_claims: 0.0,
            o: Out { coins_low: C0, ..Out::default() },
        }
    }
    /// The books' equity: what it holds, less what it owes by notes and what its users' legs gained.
    fn eq(&self, p: f64) -> f64 {
        self.coins - self.owed - (self.net_u * p - self.basis)
    }
    fn req(&self, net_u: f64, gross_u: f64, p: f64, up: bool) -> f64 {
        let t = &self.w.t;
        if up {
            (t.mmr + t.tol) * net_u.abs() * p + t.gross_up() * gross_u * p
        } else {
            (t.mmr - t.tol) * net_u.abs() * p + t.gross_lo() * gross_u * p
        }
    }
    /// Coins in: IOUs are paid first.
    fn receive(&mut self, x: f64) {
        self.coins += x;
        let pay = self.owed.min(self.coins);
        self.coins -= pay;
        self.owed -= pay;
    }
    /// Coins out to a user: as far as the reserve holds; the rest is an IOU.
    fn pay(&mut self, x: f64) {
        if self.coins >= x {
            self.coins -= x;
        } else {
            self.owed += x - self.coins;
            self.coins = 0.0;
        }
    }
    fn fee_of(&self, l: &Leg) -> f64 {
        l.fee_day * (self.s - l.t_in) as f64 / DAY as f64
    }
    fn alive(&self, id: usize, serial: u64) -> bool {
        matches!(self.slots[id], Some(l) if l.serial == serial)
    }
    fn remove(&mut self, id: usize) -> Leg {
        let l = self.slots[id].take().unwrap();
        self.free.push(id);
        self.net_u -= l.d * l.u;
        self.gross_u -= l.u;
        self.basis -= l.d * l.u * l.e;
        l
    }
    /// The price of an entry stated at `tick`, the fee a day it says, and the price stated.
    fn quote(&self, d: f64, u: f64, tick: f64) -> (f64, f64, f64) {
        let r = &self.w.r;
        let stated = tick * (1.0 - d * self.bias_in);
        let n = if self.coins > 0.0 { (self.net_u + d * u) * self.p / self.coins } else { 0.0 };
        (stated * (1.0 + d * r.spread + r.lean * n), r.fee + (d * r.fee_lean * n).max(0.0), stated)
    }
    /// The rule's caps and the gate.
    fn admits(&self, d: f64, u: f64, tick: usize) -> bool {
        let (r, p) = (&self.w.r, self.p);
        if self.coins <= 0.0 {
            return false;
        }
        let worth = u * p;
        let (n0, n1) = (self.net_u * p, (self.net_u + d * u) * p);
        if worth > r.one_cap * self.coins || (n1.abs() > r.net_cap * self.coins && n1.abs() > n0.abs()) || self.tick_in[tick] + worth > r.tick_cap * self.coins {
            return false;
        }
        let up0 = self.req(self.net_u, self.gross_u, p, true);
        let up1 = self.req(self.net_u + d * u, self.gross_u + u, p, true);
        self.coins - self.owed >= up1 || up1 <= up0
    }
    #[allow(clippy::too_many_arguments)]
    fn enter(&mut self, d: f64, u: f64, e: f64, fee: f64, stated: f64, tick: usize, who: usize, hold: usize) {
        let t = self.w.t;
        let m = MARGIN_X * (t.mmr + t.tol) * u * e;
        self.serial += 1;
        let l = Leg { d, u, e, m, fee_day: fee * u * e, t_in: self.s, serial: self.serial, who };
        let id = match self.free.pop() {
            Some(i) => {
                self.slots[i] = Some(l);
                i
            }
            None => {
                self.slots.push(Some(l));
                self.slots.len() - 1
            }
        };
        self.net_u += d * u;
        self.gross_u += u;
        self.basis += d * u * e;
        self.exits.push(Reverse((self.s + hold.max(1), l.serial, id)));
        if d > 0.0 {
            let at = (u * e - m) / (u * (1.0 - t.mmr));
            self.longs_at.push(((at * 1e6) as i64, l.serial, id));
        } else {
            let at = (m + u * e) / (u * (1.0 + t.mmr));
            self.shorts_at.push(Reverse(((at * 1e6) as i64, l.serial, id)));
        }
        let worth = u * self.p;
        self.o.written += d * u * (e - stated);
        self.o.stale += d * u * (stated - self.p);
        self.o.entries[who] += 1.0;
        self.o.worth_in[who] += worth;
        self.tick_in[tick] += worth;
        if who == CHOOSER {
            self.o.chooser_worth += worth;
        }
    }
    /// A step of a user's liquidation at the price: what it lost and its fee come in as far as its coins go.
    fn step(&mut self, id: usize) {
        let l = self.remove(id);
        let fee = self.fee_of(&l);
        self.o.fees += fee;
        let owes = -l.d * l.u * (self.p - l.e) + fee;
        let got = owes.max(0.0).min(l.m);
        self.o.short += (owes - l.m).max(0.0);
        self.receive(got);
        if l.who == CHOOSER {
            self.o.chooser_res -= got + (l.m - got).min(self.w.t.liq * l.u * self.p);
        }
    }
    fn steps_due(&mut self) {
        let key = (self.p * 1e6) as i64;
        while let Some(&(k, ser, id)) = self.longs_at.peek() {
            if k < key {
                break;
            }
            self.longs_at.pop();
            if self.alive(id, ser) {
                self.step(id);
            }
        }
        while let Some(&Reverse((k, ser, id))) = self.shorts_at.peek() {
            if k > key {
                break;
            }
            self.shorts_at.pop();
            if self.alive(id, ser) {
                self.step(id);
            }
        }
    }
    /// A leaving at the end of a user's time: it states whichever of the two ticks pays it more.
    fn leave(&mut self, id: usize) {
        let l = self.remove(id);
        let best = if l.d > 0.0 { self.p.max(self.prev) } else { self.p.min(self.prev) };
        let stated = best * (1.0 + l.d * self.bias_out);
        let fee = self.fee_of(&l);
        self.o.fees += fee;
        let fair = l.d * l.u * (self.p - l.e) - fee;
        let g = l.d * l.u * (stated - l.e) - fee;
        self.o.exit_edge += fair - g;
        let mine = if g > 0.0 {
            let band = (self.band * l.u * stated).min(g);
            self.o.band += band;
            self.pay(g - band);
            g - band
        } else {
            let got = (-g).min(l.m);
            self.o.short += -g - got;
            self.receive(got);
            -got
        };
        if l.who == CHOOSER {
            self.o.chooser_res += mine;
        }
    }
    fn call(&mut self) {
        self.o.calls += 1.0;
        let mut claims = self.owed;
        self.owed = 0.0;
        self.chooser_claims = 0.0;
        let ids: Vec<usize> = self.slots.iter().enumerate().filter_map(|(i, l)| l.map(|_| i)).collect();
        for id in ids {
            let l = self.remove(id);
            let fee = self.fee_of(&l);
            self.o.fees += fee;
            let g = l.d * l.u * (self.p - l.e) - fee;
            if g > 0.0 {
                claims += g;
                if l.who == CHOOSER {
                    self.chooser_claims += g;
                }
            } else {
                let got = (-g).min(l.m);
                self.o.short += -g - got;
                self.coins += got;
                if l.who == CHOOSER {
                    self.o.chooser_res -= got;
                }
            }
        }
        let share = if claims > 0.0 { (self.coins / claims).min(1.0) } else { 1.0 };
        self.coins -= claims * share;
        self.o.unpaid_call += claims * (1.0 - share);
        self.o.chooser_res += self.chooser_claims * share;
        self.net_u = 0.0;
        self.gross_u = 0.0;
        self.basis = 0.0;
    }
    /// What an entry costs whoever enters, against the price now, the fee for `days` with it.
    fn cost(&self, d: f64, e: f64, fee: f64, days: f64) -> f64 {
        d * (e - self.p) / self.p + fee * days
    }
    /// An ordinary user or an arbitrageur who wants in: with a stale tick allowed it enters now at whichever of the
    /// two ticks costs it less; with the next tick it sends a request, priced a step on.
    fn wants(&mut self, d: f64, worth: f64, most: f64, who: usize, hold: usize) {
        let u = worth / self.p;
        if self.w.r.next_tick {
            self.waiting.push(Request { d, worth, seen: self.p, most, who, hold });
            return;
        }
        let days = self.w.hold / DAY as f64;
        let (e0, f0, s0) = self.quote(d, u, self.prev);
        let (e1, f1, s1) = self.quote(d, u, self.p);
        let (c0, c1) = (self.cost(d, e0, f0, days), self.cost(d, e1, f1, days));
        let (e, f, st, c, tick) = if c0 <= c1 { (e0, f0, s0, c0, 0) } else { (e1, f1, s1, c1, 1) };
        if c > most {
            self.o.declined += 1.0;
        } else if !self.admits(d, u, tick) {
            self.o.refused += 1.0;
        } else {
            self.enter(d, u, e, f, st, tick, who, hold);
        }
    }
    /// Requests sent a step ago, priced at this tick (which their senders did not see), within what each pays.
    fn fill_waiting(&mut self) {
        let days = self.w.hold / DAY as f64;
        for q in std::mem::take(&mut self.waiting) {
            let u = q.worth / self.p;
            let (e, f, st) = self.quote(q.d, u, self.p);
            if q.d * (e - q.seen) / q.seen + f * days > q.most {
                self.o.declined += 1.0;
            } else if !self.admits(q.d, u, 1) {
                self.o.refused += 1.0;
            } else {
                self.enter(q.d, u, e, f, st, 1, q.who, q.hold);
            }
        }
    }
    fn choosers(&mut self) {
        let w = self.w;
        for _ in 0..A_STEP {
            let worth = w.r.one_cap * self.coins;
            if worth < 1.0 {
                return;
            }
            let u = worth / self.p;
            let mut best: Option<(f64, f64, f64, f64, f64)> = None;
            for d in [1.0, -1.0] {
                let (e, f, st) = self.quote(d, u, self.prev);
                let edge = -self.cost(d, e, f, w.chooser_hold as f64 / DAY as f64);
                if edge > w.chooser_need && self.admits(d, u, 0) && best.is_none_or(|b| edge > b.0) {
                    best = Some((edge, d, e, f, st));
                }
            }
            let Some((_, d, e, f, st)) = best else { return };
            self.enter(d, u, e, f, st, 0, CHOOSER, w.chooser_hold);
        }
    }
    /// A path: the price from `gp` (moves and jumps the other way where `mirror`), the users from `g`.
    fn go(&mut self, gp: &mut Rng, mirror: bool, g: &mut Rng) {
        let w = self.w;
        let way = if mirror { -1.0 } else { 1.0 };
        let jumps: Vec<usize> = (0..w.days).map(|d| d * DAY + (gp.f() * DAY as f64) as usize).collect();
        let mut day_eq = C0;
        for s in 0..w.days * DAY {
            self.s = s;
            self.prev = self.p;
            self.tick_in = [self.tick_in[1], 0.0];
            self.p *= 1.0 + way * moved(gp);
            if w.jump > 0.0 && jumps.contains(&s) {
                self.p *= 1.0 + way * if gp.f() < 0.5 { w.jump } else { -w.jump };
            }
            self.steps_due();
            if self.gross_u > 0.0 {
                let pf = self.p * (1.0 - self.net_u.signum() * w.t.tol);
                if self.eq(pf) < self.req(self.net_u, self.gross_u, pf, false) {
                    self.call();
                }
            }
            while let Some(&Reverse((t, ser, id))) = self.exits.peek() {
                if t > s {
                    break;
                }
                self.exits.pop();
                if self.alive(id, ser) {
                    self.leave(id);
                }
            }
            self.fill_waiting();
            if w.choosers && !w.r.next_tick {
                self.choosers();
            }
            if w.arb_rate > 0.0 && self.net_u != 0.0 && g.f() < w.arb_rate {
                let worth = (w.r.one_cap * self.coins).min(0.25 * self.net_u.abs() * self.p);
                if worth > 1.0 {
                    let hold = g.exp(w.hold) as usize;
                    self.wants(-self.net_u.signum(), worth, -w.arb_need, ARB, hold);
                }
            }
            if g.f() < w.rate {
                let d = if g.f() < w.longs { 1.0 } else { -1.0 };
                let worth = 100.0 + 400.0 * g.f();
                let most = g.f() * w.reserve;
                let hold = g.exp(w.hold) as usize;
                self.wants(d, worth, most, ORD, hold);
            }
            if s % 6 == 0 && self.coins > 0.0 {
                let net = self.net_u.abs() * self.p / self.coins;
                let req = self.req(self.net_u, self.gross_u, self.p, true) / self.coins;
                self.o.net_sum += net;
                self.o.net_max = self.o.net_max.max(net);
                self.o.gross_sum += self.gross_u * self.p / self.coins;
                self.o.req_sum += req;
                self.o.req_max = self.o.req_max.max(req);
                self.o.samples += 1.0;
            }
            self.o.coins_low = self.o.coins_low.min(self.coins);
            if s % DAY == DAY - 1 {
                let e = self.eq(self.p);
                self.o.daily.push((e - day_eq) / C0);
                day_eq = e;
            }
        }
        self.o.result = self.eq(self.p) - C0;
        self.o.unpaid = self.owed + self.o.unpaid_call;
        self.o.unpaid_paths = if self.o.unpaid > 0.01 { 1.0 } else { 0.0 };
        self.o.dead_paths = if self.coins < 0.1 * C0 { 1.0 } else { 0.0 };
        self.o.path_days = w.days as f64;
        self.o.paths = 1.0;
    }
}

/// Paths in pairs: the second of a pair has the first's price moves the other way (so what the books' net makes
/// of the price is mostly set off across a pair, and every setting of a test sees the same prices).
fn run(w: &World) -> Out {
    let mut o = Out { coins_low: C0, ..Out::default() };
    for k in 0..w.paths {
        let mut gp = Rng::new(w.seed.wrapping_mul(1_000_003).wrapping_add(7_919 * (k / 2) as u64 + 1));
        let mut g = Rng::new(w.seed.wrapping_mul(2_000_029).wrapping_add(104_729 * k as u64 + 3));
        let mut sim = Sim::new(w);
        sim.go(&mut gp, k % 2 == 1, &mut g);
        o.merge(sim.o);
    }
    o
}

fn show(name: &str, o: &Out) {
    let worth: f64 = o.worth_in.iter().sum::<f64>().max(1.0);
    let bp = |x: f64| x / worth * 1e4;
    let parts = o.written + o.stale + o.band + o.exit_edge + o.fees - o.short + o.unpaid_call;
    let book = o.result - parts;
    let pd = o.path_days;
    println!("{name}");
    println!(
        "    a day, of the capital: {:+.3} % by the rule (the price on the books set aside: nothing on average), {:+.3} % with it (a day in twenty below {:+.2} %, the worst {:+.2} %); of the worth entered {:+.2} bp by the rule",
        o.edge() * 100.0,
        o.a_day() * 100.0,
        o.day_at(0.05) * 100.0,
        o.worst_day() * 100.0,
        bp(parts)
    );
    println!(
        "    of the worth entered, bp: the spread and lean as written {:+.2}; the tick and bias users chose at entry {:+.2}; the band {:+.2}; at leaving {:+.2}; fees {:+.2}; past users' coins {:+.2}; the price on the books {:+.2}",
        bp(o.written),
        bp(o.stale),
        bp(o.band),
        bp(o.exit_edge),
        bp(o.fees),
        -bp(o.short),
        bp(book)
    );
    println!(
        "    users' net over what the reserve holds: {:.2} on average, {:.2} at the most; gross {:.2}; its upper requirement {:.1} % of what it holds on average, {:.1} % at the most",
        o.net_mean(),
        o.net_max,
        o.gross_sum / o.samples.max(1.0),
        o.req_mean() * 100.0,
        o.req_max * 100.0
    );
    println!(
        "    entries a day: ordinary {:.0}, arbitrageurs {:.0}, choosers {:.0} (their own result {:+.1} bp of their worth); refused by the rule or the gate {:.0} a day; worth entered a day {:.2} times the capital",
        o.entries[ORD] / pd,
        o.entries[ARB] / pd,
        o.entries[CHOOSER] / pd,
        o.chooser_bp(),
        o.refused / pd,
        worth / pd / C0
    );
    println!(
        "    calls: {:.0} in {:.0} path-days; users unpaid on {:.0} of {:.0} paths, {:.3} % of the capital in all; reserves left with less than a tenth: {:.0}; the least it held: {:.0} KAS",
        o.calls,
        pd,
        o.unpaid_paths,
        o.paths,
        o.unpaid / C0 / o.paths * 100.0,
        o.dead_paths,
        o.coins_low
    );
}

/// E[(|X| - s)+] in bp, X the move over `steps` withdrawn steps of ten seconds, scaled by `scale`; and the share of
/// looks that enter.
fn option_by_draws(steps: usize, scale: f64, s_bp: f64, n: usize) -> (f64, f64) {
    let mut g = Rng::new(99);
    let (mut loss, mut enters) = (0.0, 0.0);
    for _ in 0..n {
        let x: f64 = (0..steps).map(|_| moved(&mut g)).sum::<f64>() * scale * 1e4;
        if x.abs() > s_bp {
            loss += x.abs() - s_bp;
            enters += 1.0;
        }
    }
    (loss / n as f64, enters / n as f64)
}

/// Topic 1: the stale-price option, by the model's own withdraws (a check of the table against the replay of the
/// log, docs 5), and the reserve's result where it takes legs by a rule against users who choose.
#[test]
fn the_stale_price_option_and_the_spread() {
    println!("The stale-price option by the model's withdraws (bp; the replay of the log in brackets):");
    let replay = [(1, 1.0, 5.0, 0.4396), (1, 1.0, 10.0, 0.0962), (2, 1.0, 5.0, 1.0960), (2, 1.0, 10.0, 0.3287), (1, 0.2f64.sqrt(), 5.0, 0.0316), (1, 0.5f64.sqrt(), 5.0, 0.1585)];
    for (steps, scale, s, log) in replay {
        let (loss, enters) = option_by_draws(steps, scale, s, 400_000);
        println!("    L = {:>2} s, spread {s}: loss a look {loss:.4} ({log:.4}), enters at {:.2} %", (steps as f64 * 10.0 * scale * scale).round(), enters * 100.0);
        // The 25 points carry the log's moves within a fifth where the spread is below the 99th of a hundred.
        assert!((loss - log).abs() < 0.2 * log, "the withdrawals are not the log's");
    }

    println!("\nA reserve that takes legs by a rule; users of both ways alike; choosers look at every tick:");
    let mut rows = vec![];
    for (form, ns) in [
        ("stale tick, two-sided, the band", 0),
        ("stale tick, one-sided, no band", 1),
        ("next tick, one-sided, no band", 2),
        ("next tick, one-sided entry, leaving as built (two-sided, the band)", 3),
    ] {
        for s in [0.0002, 0.0005, 0.001, 0.0025, 0.005] {
            let mut w = if ns >= 2 { first_form() } else { base() };
            if ns == 1 {
                w.r.entry_one_sided = true;
                w.r.exit_one_sided = true;
                w.chooser_need = 0.0001;
            }
            if ns == 3 {
                w.r.exit_one_sided = false;
            }
            w.r.spread = s;
            let o = run(&w);
            show(&format!("{form}; spread {} bp", s * 1e4), &o);
            rows.push((ns, s, o));
        }
    }
    let mut w = base();
    w.r.entry_one_sided = true;
    w.r.exit_one_sided = true;
    w.chooser_need = 0.0001;
    w.r.spread = 0.0005;
    w.choosers = false;
    let calm = run(&w);
    show("stale tick, one-sided, no band; spread 5 bp; NO choosers", &calm);
    for (cap, lean) in [(0.05, 0.0), (f64::INFINITY, 0.002), (0.05, 0.002)] {
        let mut w = base();
        w.r.entry_one_sided = true;
        w.r.exit_one_sided = true;
        w.chooser_need = 0.0001;
        w.r.spread = 0.0005;
        w.r.tick_cap = cap;
        w.r.lean = lean;
        show(&format!("stale tick, one-sided, no band; spread 5 bp; at most {cap} of the coins a tick, a lean of {} bp", lean * 1e4), &run(&w));
    }

    // What holds over the paths withdrawn: with the next tick no chooser has anything to see, and what the rule takes
    // is above nothing at every spread here; with a stale tick and no band, choosers gain and the reserve loses at
    // every spread below 50 bp; with a two-sided check, a spread below the tolerance less the safety (34 bp) pays
    // whoever enters (arbitrageurs come with no lean) and the reserve loses.
    for (ns, s, o) in &rows {
        assert!(o.unpaid < 1.0, "a user unpaid with no jump: form {ns}, spread {s}");
        if *ns == 2 {
            assert_eq!(o.entries[CHOOSER], 0.0);
            assert!(o.edge() > 0.0, "next tick, spread {s}: {}", o.edge());
        }
        if *ns == 1 && *s < 0.005 {
            assert!(o.chooser_res > 0.0 && o.edge() < 0.0, "a stale tick with no band, spread {s}");
        }
        if *ns == 0 && *s < 0.0034 {
            assert!(o.entries[ARB] > 0.0 && o.edge() < 0.0, "two-sided, spread {s}");
        }
    }
    assert!(calm.edge() > 0.0, "with no choosers a stale tick costs what the replay says and no more");
}

/// Topic 2: users of one way arrive more often; the skew with and without a lean (of the entry's price, or of the
/// holding fee), what it asks of the reserve's capital, and its result.
#[test]
fn a_lean_against_the_books_skew() {
    println!("Next tick, one-sided, spread 5 bp; ordinary users long with the chance said:");
    let mut seen = vec![];
    for longs in [0.5, 0.65, 0.8] {
        for (name, lean, fee_lean) in [("no lean", 0.0, 0.0), ("a lean of the price, 10 bp", 0.001, 0.0), ("a lean of the price, 25 bp", 0.0025, 0.0), ("a lean of the fee, 10 bp a day", 0.0, 0.001)] {
            let mut w = first_form();
            w.longs = longs;
            w.r.lean = lean;
            w.r.fee_lean = fee_lean;
            let o = run(&w);
            show(&format!("longs {longs}; {name} (for a net of the reserve's holding)"), &o);
            seen.push((longs, lean, fee_lean, o));
        }
    }
    let at = |l: f64, a: f64, f: f64| &seen.iter().find(|x| x.0 == l && x.1 == a && x.2 == f).unwrap().3;
    // What holds: a crowd of one way leaves the reserve a larger net with no lean than with users of both ways alike;
    // a lean of the price of 25 bp makes it smaller, and the worst day less bad.
    assert!(at(0.65, 0.0, 0.0).net_mean() > 2.0 * at(0.5, 0.0, 0.0).net_mean());
    for l in [0.65, 0.8] {
        assert!(at(l, 0.0025, 0.0).net_mean() < 0.6 * at(l, 0.0, 0.0).net_mean());
        assert!(at(l, 0.0025, 0.0).worst_day() > at(l, 0.0, 0.0).worst_day());
        assert!(at(l, 0.0025, 0.0).day_at(0.05) > at(l, 0.0, 0.0).day_at(0.05));
    }
    for x in &seen {
        assert!(x.3.unpaid < 1.0, "unpaid with no jump");
    }
}

/// Jumps: once a day, either way; what bounds what a stale tick takes there, and who is left unpaid.
#[test]
fn a_jump_and_what_bounds_it() {
    println!("A jump once a day; ordinary users long with the chance 0.65:");
    let mut seen = vec![];
    for jump in [0.05, 0.1, 0.2] {
        for (name, form, lean, cap) in [
            ("stale tick, two-sided, the band", 0, 0.0, f64::INFINITY),
            ("stale tick, one-sided, no band", 1, 0.0, f64::INFINITY),
            ("stale tick, one-sided, no band, 5 % a tick", 1, 0.0, 0.05),
            ("next tick, one-sided, no band", 2, 0.0, f64::INFINITY),
            ("next tick, one-sided, no band, a lean of 25 bp", 2, 0.0025, f64::INFINITY),
        ] {
            let mut w = if form == 2 { first_form() } else { base() };
            if form == 1 {
                w.r.entry_one_sided = true;
                w.r.exit_one_sided = true;
                w.chooser_need = 0.0001;
            }
            w.longs = 0.65;
            w.jump = jump;
            w.r.lean = lean;
            w.r.tick_cap = cap;
            let o = run(&w);
            show(&format!("a jump of {} %; {name}", jump * 100.0), &o);
            seen.push((jump, form, cap, lean, o));
        }
    }
    // What holds: at a jump a stale tick lets choosers in at the price before it, up to the caps; the next tick
    // does not. At every jump here the stale tick with no cap a tick does worse than the next tick.
    for jump in [0.05, 0.1, 0.2] {
        let stale = &seen.iter().find(|x| x.0 == jump && x.1 == 1 && x.2.is_infinite()).unwrap().4;
        let next = &seen.iter().find(|x| x.0 == jump && x.1 == 2 && x.3 == 0.0).unwrap().4;
        assert!(stale.edge() < next.edge(), "jump {jump}");
        assert!(stale.chooser_res > 0.0);
    }
}

/// The terms of a hundred times (0.75 %, 0.25 %), the form recommended, with and without jumps.
#[test]
fn at_a_hundred_times() {
    println!("Terms of a hundred times; next tick, one-sided, spread 5 bp; longs 0.65:");
    for jump in [0.0, 0.02, 0.05, 0.1] {
        for lean in [0.0, 0.0025] {
            let mut w = first_form();
            w.t = HUNDRED;
            w.longs = 0.65;
            w.jump = jump;
            w.r.lean = lean;
            let o = run(&w);
            show(&format!("a jump of {} %; a lean of {} bp", jump * 100.0, lean * 1e4), &o);
            if jump == 0.0 {
                assert!(o.unpaid < 1.0);
            }
        }
    }
    println!("\nTerms of a hundred times; a stale tick, two-sided, the band (the tolerance less the safety: 9 bp); longs 0.5:");
    for s in [0.0005, 0.001, 0.0025] {
        let mut w = base();
        w.t = HUNDRED;
        w.chooser_need = HUNDRED.tol;
        w.r.spread = s;
        show(&format!("spread {} bp", s * 1e4), &run(&w));
    }
}

/// The model's own books: what the legs say is what the sums say, and the coins are never below nothing.
#[test]
fn the_model_keeps_its_books() {
    let mut w = base();
    w.days = 2;
    w.longs = 0.65;
    w.jump = 0.1;
    w.r.lean = 0.001;
    let (mut gp, mut g) = (Rng::new(5), Rng::new(6));
    let mut sim = Sim::new(&w);
    sim.go(&mut gp, false, &mut g);
    let (mut n, mut gr, mut b) = (0.0, 0.0, 0.0);
    for l in sim.slots.iter().flatten() {
        n += l.d * l.u;
        gr += l.u;
        b += l.d * l.u * l.e;
    }
    assert!((n - sim.net_u).abs() < 1e-6 * gr.max(1.0));
    assert!((gr - sim.gross_u).abs() < 1e-6 * gr.max(1.0));
    assert!((b - sim.basis).abs() < 1e-6 * b.abs().max(1.0));
    assert!(sim.coins >= 0.0 && sim.owed >= 0.0);
    assert!(sim.o.coins_low >= 0.0);
}
