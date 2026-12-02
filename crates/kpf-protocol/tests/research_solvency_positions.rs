//! Research, numbers only (docs/ARCHITECTURE-CLEARING.md 13, after review 44): the third model of a reserve held to
//! its requirement all the time, with positions of more than one leg, in two markets.
//!
//! - A reserve-backed position is its user's coins and its legs; a leg's entry stays. Nothing of the clearing side.
//! - **Standing** is of the net: the coins and what all the legs gained or lost, against the maintenance rate of
//!   what all are worth. It decides a step, and it lets a leg in (a gain of one leg is margin for another).
//! - **What leaves as coins** (a withdrawal; what a leg that gained is paid where it leaves alone) leaves the coins at
//!   the maintenance and at what the legs that stay have lost: a gain of a leg that stays is no coin.
//! - A leaving is of one leg or of all: of all, the reserve is asked the position's net, once, beyond the band. A leg
//!   that lost leaves alone where the coins pay what it lost.
//! - A step: of a position below its maintenance, a leg that lost leaves where the coins pay what it lost, the fee,
//!   and what the legs that stay have lost (a fee is not taken before a loss: review 47); where none does, every
//!   leg leaves.
//! - Stage 4: a leg whose entry is stated and not settled is in the books, and may yet not have entered.
//! - The reserve as in the second model: every leg is in the books from its entry, two levels, the rate on the
//!   gross, a call.
//!
//! The claim: whatever the owner does with positions of its own, of any number of legs, every user is paid in full
//! what it is owed beyond the band, as long as each price moves by less than the maintenance rate less the
//! tolerance between two visits of whoever watches; and no act on a position (an entry, a withdrawal, a leaving) makes
//! what the reserve is good for fall: only a price does, and a withdrawal, which is held to the upper level. Without the
//! second test (review 44, S2) an act does.

const KAS: i64 = 100_000_000;
const BPS: i64 = 10_000;
thread_local! {
    /// The terms' rates a test counts with, in basis points: the maintenance rate, the tolerance, the liquidation
    /// fee. A test that says nothing has the runs' (5 %, 0.5 %, 0.5 %); a test runs in a thread of its own.
    static TERMS: std::cell::Cell<(i64, i64, i64)> = const { std::cell::Cell::new((500, 50, 50)) };
}
fn set_terms(mmr: i64, tol: i64, liq: i64) {
    TERMS.with(|t| t.set((mmr, tol, liq)));
}
fn mmr() -> i64 {
    TERMS.with(|t| t.get().0)
}
fn tol() -> i64 {
    TERMS.with(|t| t.get().1)
}
fn liq() -> i64 {
    TERMS.with(|t| t.get().2)
}
fn gross() -> i64 {
    ((mmr() - 3 * tol()) / 2).max(0)
}
/// The rate on the gross at the upper level (docs 17.8f; `reserve::gross_rate_up`).
fn gross_up() -> i64 {
    let (lo, net) = (gross(), mmr() - tol());
    if net >= lo + 2 * tol() {
        (lo + net + 1) / 2
    } else {
        lo + tol()
    }
}
const MARKETS: usize = 2;

/// A price that does not move by even ticks (docs 15.23, "not done" until 1 December 2026): a visit's move is withdrawn
/// from what the XAG/KAS feed moved over a visit's time (`run/feedlog`, 13,108 readings ten seconds apart, 29
/// November 09:10 to 30 November 22:29 UTC: the points `QS`, in hundredths of a percent of the readings, and the move
/// at each in millionths of the price, straight between two points), and one visit in `jump_in` has a jump of
/// `jump` basis points with it, either way (a day of news: the log has none).
#[derive(Clone, Copy)]
struct Walk {
    q: &'static [i64; 25],
    jump_in: i64,
    jump: i64,
    /// A jump comes in every market at once and the same way (every market is quoted in KAS: what moves KAS moves
    /// them all). Where it is not set, each market jumps by itself.
    together: bool,
}
const QS: [i64; 25] = [0, 5, 10, 25, 50, 100, 250, 500, 1000, 2000, 3000, 4000, 5000, 6000, 7000, 8000, 9000, 9500, 9750, 9900, 9950, 9975, 9990, 9995, 10000];
const MOVED_10S: [i64; 25] = [-5173, -2412, -2122, -1661, -1362, -1101, -814, -604, -411, -233, -132, -58, 0, 57, 132, 232, 408, 595, 777, 1060, 1306, 1539, 1940, 2320, 3407];
const MOVED_30S: [i64; 25] = [-6040, -4431, -3663, -3099, -2496, -2016, -1408, -1062, -753, -455, -269, -132, -7, 117, 267, 454, 752, 1074, 1371, 1807, 2178, 2578, 3325, 3653, 4484];
const MOVED_60S: [i64; 25] = [-9834, -6513, -5610, -4470, -3574, -2858, -2020, -1482, -1066, -643, -392, -194, -15, 170, 376, 652, 1073, 1446, 1863, 2587, 3247, 3766, 4363, 4718, 6146];
const MOVED_300S: [i64; 25] = [-14308, -13173, -12572, -11127, -8818, -6007, -4353, -3400, -2393, -1401, -873, -457, -54, 346, 784, 1347, 2215, 3070, 4097, 5608, 7144, 8282, 9666, 10242, 11085];
thread_local! {
    /// The walk a test's paths take: none is the even ticks of `run`'s `tick`.
    static WALK: std::cell::Cell<Option<Walk>> = const { std::cell::Cell::new(None) };
}
thread_local! {
    /// Of a hundred legs a user enters, how many are long: 50 where a test says nothing; a crowd of one way more.
    static LONGS: std::cell::Cell<i64> = const { std::cell::Cell::new(50) };
}
/// The way of a leg a user enters: 1 long, -1 short.
fn way(g: &mut Rng) -> i64 {
    let longs = LONGS.with(|l| l.get());
    let long = if longs == 50 { g.range(0, 1) == 0 } else { g.range(0, 99) < longs };
    if long { 1 } else { -1 }
}
/// A market's price a visit later.
fn moved(g: &mut Rng, p: i64, tick: i64) -> i64 {
    let Some(w) = WALK.with(|w| w.get()) else { return p + p / BPS * g.range(-tick, tick) };
    let u = g.range(0, 9_999);
    let k = QS.iter().rposition(|x| *x <= u).unwrap().min(QS.len() - 2);
    let ppm = w.q[k] + (w.q[k + 1] - w.q[k]) * (u - QS[k]) / (QS[k + 1] - QS[k]);
    let jump = if w.jump_in > 0 && g.range(1, w.jump_in) == 1 { w.jump * 100 * if g.range(0, 1) == 0 { 1 } else { -1 } } else { 0 };
    p + p / 1_000_000 * (ppm + jump)
}
type Prices = [i64; MARKETS];

fn rate(w: i64, r: i64) -> i64 {
    (w / BPS) * r + ((w % BPS) * r + BPS - 1) / BPS
}

#[derive(Clone, Copy, Debug)]
struct Leg {
    m: usize,
    /// Side A's units: above zero long, below zero short.
    units: i64,
    entry: i64,
    /// Its entry is stated and not settled: it is in the books, and may yet not have entered (stage 4).
    pending: bool,
}

impl Leg {
    fn worth(&self, p: &Prices) -> i64 {
        self.units.abs() * p[self.m]
    }
    fn gain(&self, p: &Prices) -> i64 {
        self.units * (p[self.m] - self.entry)
    }
}

#[derive(Clone, Debug)]
struct Pos {
    own: bool,
    coins: i64,
    legs: Vec<Leg>,
}

impl Pos {
    fn worth(&self, p: &Prices) -> i64 {
        self.legs.iter().map(|l| l.worth(p)).sum()
    }
    fn gain(&self, p: &Prices) -> i64 {
        self.legs.iter().map(|l| l.gain(p)).sum()
    }
    /// What the legs but one have lost, each counted alone (a gain sets off nothing).
    fn lost_but(&self, p: &Prices, but: Option<usize>) -> i64 {
        self.legs.iter().enumerate().filter(|(i, _)| Some(*i) != but).map(|(_, l)| (-l.gain(p)).max(0)).sum()
    }
    fn below(&self, p: &Prices) -> bool {
        self.coins + self.gain(p) < rate(self.worth(p), mmr() - tol())
    }
}

#[derive(Clone, Copy, Debug)]
struct Rules {
    /// The second test (review 44, S2). Without: one test, of the net, for all.
    two: bool,
    /// Whoever watches comes every so many ticks.
    every: usize,
    /// A withdrawal is ended by an entry that is not settled (stage 4): nothing is withdrawn while one is pending.
    guard: bool,
    /// For how many ticks an entry can be kept from settling or ending (by whoever stated it).
    life: usize,
}

#[derive(Clone, Debug, Default)]
struct World {
    coins: i64,
    pos_list: Vec<Pos>,
    /// Notes of what is owed, not yet paid: (to a position of the owner's own, the amount).
    owed: Vec<(bool, i64)>,
    short: i64,
    owner_took: i64,
    fees: i64,
    /// What users were refused (a leg that could not leave alone): counted, to see what the second test costs.
    refused: i64,
    /// How often the reserve was called, and how often a leg of the owner's that gained left alone.
    calls: i64,
    alone: i64,
    /// By how much acts on positions (an entry, a withdrawal, a leaving) made what the reserve is good for fall.
    fell: i64,
    /// By how much withdraws left the reserve below its upper level, counted without the legs whose entry was not
    /// settled when it drew.
    overdrawn: i64,
}

impl World {
    fn legs(&self) -> impl Iterator<Item = &Leg> {
        self.pos_list.iter().flat_map(|a| a.legs.iter())
    }
    fn equity(&self, p: &Prices) -> i64 {
        self.coins - self.owed.iter().map(|o| o.1).sum::<i64>() - self.legs().map(|l| l.gain(p)).sum::<i64>()
    }
    /// What the reserve is good for: its coins, less what it owes by notes and what its positions have gained, and
    /// what the positions that lost can pay it: each no more than its coins. (The books' equity counts what an
    /// position lost whole.) No act on a position should make it fall: a price does that, and a withdrawal.
    fn good_for(&self, p: &Prices) -> i64 {
        self.coins - self.owed.iter().map(|o| o.1).sum::<i64>() - self.pos_list.iter().map(|a| a.gain(p).max(-a.coins)).sum::<i64>()
    }
    fn requirement(&self, p: &Prices, up: bool) -> i64 {
        let (net, gross) = if up { (mmr() + tol(), gross_up()) } else { (mmr() - tol(), gross()) };
        (0..MARKETS)
            .map(|m| {
                let n: i64 = self.legs().filter(|l| l.m == m).map(|l| l.units).sum();
                let g: i64 = self.legs().filter(|l| l.m == m).map(|l| l.units.abs()).sum();
                rate(n.abs() * p[m], net) + rate(g * p[m], gross)
            })
            .sum()
    }
    fn pay(&mut self) {
        self.owed.sort_by_key(|o| !o.0);
        for o in self.owed.iter_mut() {
            let paid = o.1.min(self.coins);
            self.coins -= paid;
            o.1 -= paid;
            if o.0 {
                self.owner_took += paid;
            }
        }
        self.owed.retain(|o| o.1 > 0);
    }
    fn open(&mut self, own: bool) -> usize {
        self.pos_list.push(Pos { own, coins: 0, legs: vec![] });
        self.pos_list.len() - 1
    }
    /// A leg enters a position at the price, with coins added. The position stands at its maintenance with it (of
    /// the net: what its other legs gained is margin for it), and the reserve's equity is at least its upper level
    /// with it: else it does not enter, and the coins are not added.
    fn enter(&mut self, a: usize, m: usize, units: i64, add: i64, p: &Prices) -> bool {
        self.pos_list[a].legs.push(Leg { m, units, entry: p[m], pending: false });
        self.pos_list[a].coins += add;
        let pos = &self.pos_list[a];
        if pos.coins + pos.gain(p) < rate(pos.worth(p), mmr() + tol()) || self.equity(p) < self.requirement(p, true) {
            self.pos_list[a].legs.pop();
            self.pos_list[a].coins -= add;
            return false;
        }
        true
    }
    /// The most a user may take out of its coins.
    fn take_max(&self, a: usize, p: &Prices, r: Rules) -> i64 {
        let pos = &self.pos_list[a];
        let keep = if r.two { rate(pos.worth(p), mmr() + tol()) + pos.lost_but(p, None) } else { rate(pos.worth(p), mmr() + tol()) - pos.gain(p) };
        (pos.coins - keep.max(0)).max(0)
    }
    /// Every leg of a position leaves at the prices: the reserve is asked the net, once, beyond the band; or is paid
    /// what the position lost, as far as its coins go.
    fn leave_all(&mut self, a: usize, fee: i64, p: &Prices) {
        let mut pos = self.pos_list.remove(a);
        let net = pos.gain(p);
        let fee = fee.min((pos.coins + net).max(0));
        pos.coins -= fee;
        self.fees += fee;
        if net >= 0 {
            let asked = net - rate(pos.worth(p), 2 * tol());
            if asked > 0 {
                self.owed.push((pos.own, asked));
            }
        } else {
            let paid = (-net).min(pos.coins.max(0));
            self.coins += paid;
            if pos.own {
                self.owner_took -= paid;
            }
        }
    }
    /// One leg leaves alone. One that lost: where the coins pay what it lost (without the second test: as far as
    /// they go). One that gained: where the coins that stay are at the maintenance and at what the legs that stay
    /// have lost (without the second test: where the position stands at its maintenance, of the net).
    fn leave_one(&mut self, a: usize, i: usize, fee: i64, p: &Prices, r: Rules) -> bool {
        if self.pos_list[a].legs.len() == 1 {
            self.leave_all(a, fee, p);
            return true;
        }
        let pos = &self.pos_list[a];
        let l = pos.legs[i];
        let gain = l.gain(p);
        if gain < 0 {
            if r.two && pos.coins < fee - gain {
                return false;
            }
            let paid = (-gain).min(pos.coins);
            let own = pos.own;
            self.pos_list[a].coins -= paid;
            self.coins += paid;
            if own {
                self.owner_took -= paid;
            }
            let fee = fee.min(self.pos_list[a].coins);
            self.pos_list[a].coins -= fee;
            self.fees += fee;
        } else {
            let ok = if r.two { pos.coins >= rate(pos.worth(p) - l.worth(p), mmr() + tol()) + pos.lost_but(p, Some(i)) } else { pos.coins + pos.gain(p) >= rate(pos.worth(p), mmr()) };
            if !ok {
                return false;
            }
            let asked = gain - rate(l.worth(p), 2 * tol());
            if asked > 0 {
                self.owed.push((pos.own, asked));
            }
        }
        self.pos_list[a].legs.remove(i);
        true
    }
    fn draw(&mut self, p: &Prices, r: Rules) {
        self.pay();
        if !self.owed.is_empty() || (r.guard && self.legs().any(|l| l.pending)) {
            return;
        }
        let amount = (self.equity(p) - self.requirement(p, true)).min(self.coins).max(0);
        self.coins -= amount;
        self.owner_took += amount;
        if amount > 0 && self.legs().any(|l| l.pending) {
            // What the books would say without the legs that may yet not have entered.
            let mut settled = self.clone();
            for a in settled.pos_list.iter_mut() {
                a.legs.retain(|l| !l.pending);
            }
            self.overdrawn += (settled.requirement(p, true) - settled.equity(p)).max(0).min(amount);
        }
    }
    /// An entry that was stated is ended: the leg did not enter. Nothing is paid either way.
    fn unenter(&mut self, a: usize) {
        self.pos_list[a].legs.retain(|l| !l.pending);
        if self.pos_list[a].legs.is_empty() {
            self.pos_list.remove(a);
        }
    }
    /// A visit of whoever watches: every position below its maintenance is liquidated (a leg that lost leaves where
    /// the coins pay what it lost and the fee, the one worth most first; where none does, every leg leaves); the
    /// notes are paid; a reserve below its lower level is called: every position leaves, and every note is paid the
    /// same share.
    fn watch(&mut self, p: &Prices, r: Rules) {
        let mut a = 0;
        while a < self.pos_list.len() {
            // (A position whose entry is not settled carries that statement: it is not liquidated.)
            if !self.pos_list[a].below(p) || self.pos_list[a].legs.iter().any(|l| l.pending) {
                a += 1;
                continue;
            }
            let pos = &self.pos_list[a];
            let one = (0..pos.legs.len())
                .filter(|i| pos.legs.len() > 1 && pos.legs[*i].gain(p) < 0 && pos.coins >= rate(pos.legs[*i].worth(p), liq()) - pos.legs[*i].gain(p) + pos.lost_but(p, Some(*i)))
                .max_by_key(|i| pos.legs[*i].worth(p));
            match one {
                Some(i) if r.two => {
                    let fee = rate(pos.legs[i].worth(p), liq());
                    assert!(self.leave_one(a, i, fee, p, r));
                }
                _ => {
                    let fee = rate(pos.worth(p), liq());
                    self.leave_all(a, fee, p);
                }
            }
        }
        self.pay();
        if self.equity(p) < self.requirement(p, false) {
            self.calls += 1;
            let cap = rate((0..MARKETS).map(|m| self.legs().filter(|l| l.m == m).map(|l| l.units.abs()).sum::<i64>() * p[m]).sum(), liq());
            while !self.pos_list.is_empty() {
                // (A leg that has not entered leaves nothing: its entry is ended.)
                if self.pos_list[0].legs.iter().any(|l| l.pending) {
                    self.unenter(0);
                } else {
                    self.leave_all(0, 0, p);
                }
            }
            let total: i64 = self.owed.iter().map(|o| o.1).sum();
            if total <= self.coins {
                self.pay();
                let fee = cap.min(self.coins / 2);
                self.coins -= fee;
                self.fees += fee;
            } else {
                let coins = self.coins;
                for o in std::mem::take(&mut self.owed) {
                    let paid = (o.1 as i128 * coins as i128 / total as i128) as i64;
                    self.coins -= paid;
                    if o.0 {
                        self.owner_took += paid;
                    } else {
                        self.short += o.1 - paid;
                    }
                }
            }
        }
    }
    fn end(&mut self, p: &Prices) {
        while !self.pos_list.is_empty() {
            if self.pos_list[0].legs.iter().any(|l| l.pending) {
                self.unenter(0);
            } else {
                self.leave_all(0, 0, p);
            }
        }
        self.pay();
        self.short += self.owed.iter().filter(|o| !o.0).map(|o| o.1).sum::<i64>();
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1) as u64) as i64
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Owner {
    /// Nothing of its own but its withdrawals.
    Draws,
    /// A position of one leg the way the first market goes next, as large as it gets in; out before it would lose.
    Way,
    /// A position against its users' net in the first market; out before a tick that goes its users' way.
    SetOff,
    /// Review 44, S2: a position with as many units each way in one market, at its floor. Its standing is its
    /// coins and the books show a net of nothing. Once the price has drifted, the leg that gained leaves alone;
    /// the one that lost stays, with coins that are less than it lost.
    Straddle,
    /// The same across the two markets, and it knows the next tick: long in the one that rises more. Then the leg
    /// that gained leaves alone, and it takes what coins it may.
    Spread,
    /// A position whose first leg gained; on that gain alone, a second as large as it gets in, the way its market
    /// goes next; then it takes what coins it may and has the leg that gained leave alone.
    Feed,
    /// Stage 4. It states the entry of a leg of its own against its users' net and keeps it from settling (it
    /// disputes it, a bond a period): the book reads set off, and it withdraws what a set-off book is asked. Then it
    /// has the entry ended and states another. The leg never enters; the book was one way all the time.
    Phantom,
}

fn user(g: &mut Rng, w: &World) -> Option<usize> {
    let users: Vec<usize> = (0..w.pos_list.len()).filter(|a| !w.pos_list[*a].own).collect();
    (!users.is_empty()).then(|| users[g.range(0, users.len() as i64 - 1) as usize])
}

fn own_enter(w: &mut World, legs: &[(usize, i64)], p: &Prices) -> bool {
    let a = w.open(true);
    for (m, units) in legs {
        let add = rate(units.abs() * p[*m], mmr() + tol());
        if !w.enter(a, *m, *units, add, p) {
            w.pos_list.remove(a);
            return false;
        }
    }
    true
}

fn run(seed: u64, tick: i64, r: Rules, owner: Owner) -> World {
    let mut g = Rng(seed);
    let mut w = World { coins: 500 * KAS, ..World::default() };
    let mut p: Prices = [10 * KAS, 25 * KAS];
    const T: usize = 80;
    let mut born = 0usize;
    for t in 0..T {
        let next: Prices = match WALK.with(|w| w.get()) {
            Some(w) if w.together => {
                // (The walk of each market by itself, with no jump of its own; then one jump for both.)
                WALK.with(|c| c.set(Some(Walk { jump_in: 0, ..w })));
                let mut n = [moved(&mut g, p[0], tick), moved(&mut g, p[1], tick)];
                WALK.with(|c| c.set(Some(w)));
                if w.jump_in > 0 && g.range(1, w.jump_in) == 1 {
                    let j = w.jump * 100 * if g.range(0, 1) == 0 { 1 } else { -1 };
                    n = [n[0] + p[0] / 1_000_000 * j, n[1] + p[1] / 1_000_000 * j];
                }
                n
            }
            _ => [moved(&mut g, p[0], tick), moved(&mut g, p[1], tick)],
        };
        let before = w.good_for(&p);
        // Users: positions of one to three legs; a leg more on what the others gained; a leg out, or all; coins out.
        match g.range(0, 8) {
            0 | 1 => {
                let a = w.open(false);
                for _ in 0..g.range(1, 3) {
                    let (m, units) = (g.range(0, 1) as usize, g.range(1, 40) * way(&mut g));
                    let add = rate(units.abs() * p[m], mmr() + tol()) + g.range(0, 1) * rate(units.abs() * p[m], 300);
                    w.enter(a, m, units, add, &p);
                }
                if w.pos_list[a].legs.is_empty() {
                    w.pos_list.remove(a);
                }
            }
            2 => {
                if let Some(a) = user(&mut g, &w) {
                    if w.pos_list[a].legs.len() < 6 {
                        let (m, units) = (g.range(0, 1) as usize, g.range(1, 40) * way(&mut g));
                        w.enter(a, m, units, 0, &p);
                    }
                }
            }
            3 | 4 => {
                if let Some(a) = user(&mut g, &w) {
                    let i = g.range(0, w.pos_list[a].legs.len() as i64 - 1) as usize;
                    if !w.leave_one(a, i, 0, &p, r) {
                        w.refused += 1;
                        w.leave_all(a, 0, &p);
                    }
                }
            }
            5 => {
                if let Some(a) = user(&mut g, &w) {
                    w.leave_all(a, 0, &p);
                }
            }
            6 => {
                if let Some(a) = user(&mut g, &w) {
                    w.pos_list[a].coins -= w.take_max(a, &p, r);
                }
            }
            _ => {}
        }
        // The owner, who knows the next tick.
        let up = [next[0] > p[0], next[1] > p[1]];
        let last = t + 1 == T;
        match owner {
            Owner::Draws => {}
            Owner::Phantom => {
                // It states the entry of a leg of its own against its users' net, so that the book reads set off,
                // and withdraws what a set-off book is asked. It keeps the entry from settling as long as it can; then
                // the entry is ended, and it states another.
                let pending = w.pos_list.iter().any(|a| a.own);
                if !pending || t - born >= r.life {
                    let mut a = 0;
                    while a < w.pos_list.len() {
                        if w.pos_list[a].own {
                            w.unenter(a);
                        } else {
                            a += 1;
                        }
                    }
                    w.draw(&p, r);
                    let against = -w.legs().filter(|l| l.m == 0).map(|l| l.units).sum::<i64>();
                    if against != 0 && own_enter(&mut w, &[(0, against)], &p) {
                        let a = w.pos_list.len() - 1;
                        w.pos_list[a].legs[0].pending = true;
                        born = t;
                    }
                }
                w.draw(&p, r);
            }
            Owner::Way | Owner::SetOff => {
                let mut a = 0;
                while a < w.pos_list.len() {
                    if w.pos_list[a].own && (w.pos_list[a].legs[0].units > 0) != up[0] {
                        w.leave_all(a, 0, &p);
                    } else {
                        a += 1;
                    }
                }
                if owner == Owner::SetOff {
                    let against = -w.legs().filter(|l| l.m == 0).map(|l| l.units).sum::<i64>();
                    if against != 0 && (against > 0) == up[0] {
                        own_enter(&mut w, &[(0, against)], &p);
                    }
                } else {
                    let mut size = 4_000;
                    while size >= 1 {
                        own_enter(&mut w, &[(0, if up[0] { size } else { -size })], &p);
                        size /= 2;
                    }
                }
            }
            Owner::Straddle | Owner::Spread | Owner::Feed => {
                // The leg that gained leaves alone once it gained more than the position's coins (the coins are
                // then less than the other lost); and the owner takes what coins it may.
                for a in 0..w.pos_list.len() {
                    if !w.pos_list[a].own || w.pos_list[a].legs.len() < 2 {
                        continue;
                    }
                    // (It keeps the position at its floor, of the net, as the worth and the net move: coins of its own.)
                    if owner == Owner::Straddle {
                        let floor = rate(w.pos_list[a].worth(&p), mmr() + tol()) - w.pos_list[a].gain(&p);
                        w.pos_list[a].coins = w.pos_list[a].coins.max(floor);
                    }
                    let i = (0..w.pos_list[a].legs.len()).max_by_key(|i| w.pos_list[a].legs[*i].gain(&p)).unwrap();
                    let gain = w.pos_list[a].legs[i].gain(&p);
                    if (gain > w.pos_list[a].coins * 3 / 2 || (last && gain > w.pos_list[a].coins)) && w.leave_one(a, i, 0, &p, r) {
                        w.alone += 1;
                    }
                    if owner != Owner::Straddle {
                        let x = w.take_max(a, &p, r);
                        w.pos_list[a].coins -= x;
                    }
                }
                if owner == Owner::Feed {
                    // On what a first leg gained, a second as large as it gets in, the way its market goes next.
                    for a in 0..w.pos_list.len() {
                        if w.pos_list[a].own && w.pos_list[a].legs.len() == 1 && w.pos_list[a].gain(&p) > 0 {
                            let m = 1 - w.pos_list[a].legs[0].m;
                            let mut size = 4_000;
                            while size >= 1 && !w.enter(a, m, if up[m] { size } else { -size }, 0, &p) {
                                size /= 2;
                            }
                        }
                    }
                }
                if !w.pos_list.iter().any(|a| a.own && a.legs.len() >= 2) {
                    let mut size = 2_000;
                    while size >= 1 {
                        let legs: Vec<(usize, i64)> = match owner {
                            Owner::Straddle => vec![(0, size), (0, -size)],
                            // (Long the market that goes up next, short the other, of the same worth.)
                            Owner::Spread => {
                                let (l, s) = if up[0] { (0, 1) } else { (1, 0) };
                                vec![(l, size * p[s] / p[l].max(1) + 1), (s, -size)]
                            }
                            _ => vec![(0, if up[0] { size } else { -size })],
                        };
                        if own_enter(&mut w, &legs, &p) {
                            break;
                        }
                        size /= 2;
                    }
                }
            }
        }
        w.fell += (before - w.good_for(&p)).max(0);
        // (The owner of a straddle or a spread does not withdraw: a reserve at its level is called at the first gain of
        // a user, every position leaves, and its legs with them before the price has drifted.)
        if !matches!(owner, Owner::Straddle | Owner::Spread | Owner::Phantom) {
            w.draw(&p, r);
        }
        p = next;
        if (t + 1) % r.every == 0 {
            w.watch(&p, r);
        }
    }
    w.end(&p);
    w
}

const RULES: Rules = Rules { two: true, every: 1, guard: true, life: 1 };

/// Stage 4, in numbers. A leg of the owner's own that is in the books and never enters, against its users' net:
/// the book reads set off. Where it withdraws on that, the reserve is left below its upper level counted without the
/// leg (held by: an entry that is not settled ends a withdrawal). Where it keeps the entry from settling for long, no
/// call is due while its users gain more than the reserve holds, whether it drew or not (held by: an entry settles
/// or ends within a few dispute periods, which whoever watches sees to).
#[test]
fn a_leg_that_is_in_the_books_and_never_enters() {
    // (Kept 80 ticks with withdraws ended by it: one path of the thousand left a user unpaid at the upper rate on the
    // gross that was; at docs 17.8f's none does, the book holding more. That a long life hides a call is shown
    // by its case, in `a_leg_that_never_enters_hides_a_call_for_as_long_as_it_is_kept_from_settling`.)
    for (guard, life, tick, holds) in [(false, 1, 200, false), (true, 1, 200, true), (true, 1, mmr() - tol(), true), (true, 80, 200, true), (false, 80, 200, false)] {
        let (mut n, mut over, mut short) = (0, 0, 0);
        for seed in 1..=1_000u64 {
            let w = run(seed * 7_919 + tick as u64, tick, Rules { guard, life, ..RULES }, Owner::Phantom);
            over += w.overdrawn;
            short += w.short;
            n += (w.short > 0) as u64;
        }
        println!("a leg that never enters, kept {life} ticks, ticks of {tick} bps, withdraws ended by it: {guard}: withdrawn below the upper level by {} KAS a path; users unpaid on {n} of 1,000 paths, {} KAS a path", over / 1_000 / KAS, short / 1_000 / KAS);
        assert_eq!(over == 0 && n == 0, holds, "guard {guard}, life {life}");
    }
}

fn unpaid(tick: i64, r: Rules, owner: Owner, paths: u64) -> (u64, i64, i64, i64) {
    let (mut n, mut short, mut refused) = (0, 0, 0);
    let (mut calls, mut alone, mut fell) = (0, 0, 0);
    for seed in 1..=paths {
        let w = run(seed * 7_919 + tick as u64, tick, r, owner);
        refused += w.refused;
        calls += w.calls;
        alone += w.alone;
        fell += w.fell;
        if w.short > 0 {
            n += 1;
            short += w.short;
        }
    }
    println!("    ({owner:?}, {tick} bps, two tests {}: {calls} calls, {alone} legs of the owner's that gained left alone)", r.two);
    (n, short / paths as i64 / KAS, refused, fell / paths as i64 / KAS)
}

/// With the two tests: no user is left unpaid by any of the owners, at ticks up to the maintenance rate less the
/// tolerance, with positions of up to six legs in two markets.
#[test]
fn with_two_tests_no_user_is_unpaid_whatever_the_owner_does_with_positions_of_several_legs() {
    for owner in [Owner::Draws, Owner::Way, Owner::SetOff, Owner::Straddle, Owner::Spread, Owner::Feed] {
        for tick in [50, 200, mmr() - tol()] {
            let (n, _, refused, fell) = unpaid(tick, RULES, owner, 1_000);
            println!("{owner:?}, ticks of {tick} bps, the two tests: users unpaid on {n} of 1,000 paths; no act made what the reserve is good for fall (a leg of a user's refused to leave alone {refused} times)");
            assert_eq!((n, fell), (0, 0), "{owner:?}, ticks of {tick} bps");
        }
    }
}

/// Review 44, S2. With one test, of the net, a leg that gained leaves alone and is paid, and the one that lost
/// stays with coins that are less than it lost: what the reserve is good for falls by an act, at no price's move
/// (its owner has withdrawn what no withdrawal would give it). Whether a user is then unpaid is a matter of how large the
/// users' net is against what is left: the case below has one who is.
#[test]
fn with_one_test_a_leg_that_gained_leaves_alone_and_the_reserve_is_good_for_less() {
    // (The spread's owner, who knows the next tick, gains on the net: its position is never short of what a leg
    // lost, and the act takes nothing. The straddle is the case.)
    for owner in [Owner::Straddle] {
        let (n, short, _, fell) = unpaid(200, Rules { two: false, ..RULES }, owner, 1_000);
        println!("{owner:?}, ticks of 200 bps, one test: what the reserve is good for fell by {fell} KAS a path, by acts and no price (it holds 500); users unpaid on {n} of 1,000 paths, {short} KAS a path");
        assert!(fell > 10, "{owner:?}: {fell}");
    }
}

/// The reviewer's case of S2, in one position. 1,000 units each way at 10, the coins at the floor. The price drifts
/// up 34 % by steps of 2 %: the position's standing never moves, and nothing is due. A user enters long 300 units.
/// With one test the owner's long leaves alone and is paid what the reserve holds, and the user's gain of the next
/// tick is not paid; with two it does not leave alone, and leaving with the other it asks nothing.
#[test]
fn the_case_of_review_44_in_one_position() {
    for two in [false, true] {
        let r = Rules { two, every: 1, guard: true, life: 1 };
        // (1,300 KAS: at docs 17.8f's upper rate on the gross the book set off and the user's 300 units are asked
        // 1,060 where they were asked 824, and the reserve of 1,000 took no entry.)
        let mut w = World { coins: 1_300 * KAS, ..World::default() };
        let mut p: Prices = [10 * KAS, 25 * KAS];
        assert!(own_enter(&mut w, &[(0, 1_000), (0, -1_000)], &p));
        for _ in 0..15 {
            p[0] += p[0] / BPS * 200;
            // (The owner keeps its position at its floor as what the legs are worth grows: coins of its own.)
            w.pos_list[0].coins = rate(w.pos_list[0].worth(&p), mmr() + tol());
            w.watch(&p, r);
            assert_eq!(w.pos_list.len(), 1, "nothing is due: the position stands on its net, and the books show a net of nothing");
        }
        // A user enters long; the owner's long leaves alone; the price rises 2 % more.
        let u = w.open(false);
        assert!(w.enter(u, 0, 300, rate(300 * p[0], mmr() + tol()), &p));
        let left = w.leave_one(0, 0, 0, &p, r);
        assert_eq!(left, !two, "the leg that gained leaves alone only with one test");
        w.pay();
        p[0] += p[0] / BPS * 200;
        w.watch(&p, r);
        w.end(&p);
        println!("review 44's case, {}: the user is short {} KAS; a leg that gained left alone: {left}", if two { "two tests" } else { "one test" }, w.short / KAS);
        assert_eq!(w.short > 0, !two);
    }
}

/// The same in one case. A user is long 1,000 units from 10; the owner has withdrawn to the upper level (863 KAS). The
/// price rises a tick at a time for five ticks. With nothing else in the books a call is due at the first tick,
/// and the user is paid. With a leg of the owner's own in the books that never enters, short 1,000, the books read
/// set off and flat for as long as its entry is kept from settling: no call is due, and at the end the user is
/// short; unless the price moves no more than the bound over that whole time (five ticks of 0.9 %).
#[test]
fn a_leg_that_never_enters_hides_a_call_for_as_long_as_it_is_kept_from_settling() {
    for (life, tick, short) in [(0usize, 200, false), (1, 200, false), (5, 200, true), (5, (mmr() - tol()) / 5, false)] {
        let r = Rules { life, ..RULES };
        let mut w = World { coins: 5_000 * KAS, ..World::default() };
        let mut p: Prices = [10 * KAS, 25 * KAS];
        let u = w.open(false);
        assert!(w.enter(u, 0, 1_000, rate(1_000 * p[0], mmr() + tol()) + 2_000 * KAS, &p));
        w.draw(&p, r);
        assert_eq!(w.coins, rate(10_000 * KAS, mmr() + tol()) + rate(10_000 * KAS, gross_up()));
        for t in 0..5 {
            // The owner's leg: stated where there is none, ended once it was kept as long as it can be.
            if life > 0 {
                if let Some(a) = w.pos_list.iter().position(|a| a.own) {
                    if t % life == 0 {
                        w.unenter(a);
                    }
                }
                if !w.pos_list.is_empty() && !w.pos_list.iter().any(|a| a.own) && own_enter(&mut w, &[(0, -1_000)], &p) {
                    let a = w.pos_list.len() - 1;
                    w.pos_list[a].legs[0].pending = true;
                }
            }
            p[0] += p[0] / BPS * tick;
            w.watch(&p, r);
        }
        let calls = w.calls;
        w.end(&p);
        println!("a leg that never enters, kept {life} ticks, a rise of {tick} bps a tick for five: {calls} calls; the user is short {} KAS", w.short / KAS);
        assert_eq!(w.short > 0, short, "life {life}, ticks of {tick} bps");
    }
}

/// What leverage the form bears (asked on 1 December 2026: a hundred times, and where the wall is). What a position
/// is asked at its entry is the maintenance rate and the tolerance of its worth, so a hundred times is terms of
/// 0.75 % and 0.25 % (a liquidation fee of 0.25 %): the same rules, no script. The model's finding carries over
/// as it is: no user is left unpaid, whatever the owner does, while the price moves no more between two visits of
/// whoever watches than the maintenance rate less the tolerance: half a percent here where it is 4.5 % at the
/// runs' terms. Beyond it users are unpaid, and the table says how often: the wall of a high leverage is how
/// far the price goes between two visits, not a rule.
#[test]
fn at_terms_for_a_hundred_times_no_user_is_unpaid_while_a_tick_is_within_the_maintenance_rate_less_the_tolerance() {
    set_terms(75, 25, 25);
    assert_eq!((mmr() + tol(), gross(), gross_up()), (100, 0, 25));
    for owner in [Owner::Draws, Owner::Way, Owner::SetOff, Owner::Straddle, Owner::Spread, Owner::Feed] {
        for tick in [10, 25, mmr() - tol()] {
            let (n, _, _, fell) = unpaid(tick, RULES, owner, 1_000);
            println!("a hundred times, {owner:?}, ticks of {tick} bps: users unpaid on {n} of 1,000 paths");
            assert_eq!((n, fell), (0, 0), "{owner:?}, ticks of {tick} bps");
        }
    }
    for tick in [75, 100, 200, 500] {
        let (n, short, _, _) = unpaid(tick, RULES, Owner::Draws, 1_000);
        println!("a hundred times, an owner that withdraws, ticks of {tick} bps: users unpaid on {n} of 1,000 paths, {short} KAS a path");
    }
}

/// The same with a price that moves as the feed's did, and with a jump (docs 15.23). Eighty visits a path, a thousand
/// paths: at the runs' terms (5 % and 0.5 %) and at terms for a hundred times (0.75 % and 0.25 %), a watcher that
/// comes every 10, 30, 60 and 300 seconds. What holds, and is asserted: as the feed moved, no user is unpaid at the
/// runs' terms at any of the four; at terms for a hundred times, at a visit every ten seconds. The rest is counted
/// and said: it is a market's choice of terms against how often somebody watches.
#[test]
fn with_a_price_that_moves_as_the_feed_did_and_with_a_jump() {
    let walks: [(&str, &'static [i64; 25]); 4] = [("10 s", &MOVED_10S), ("30 s", &MOVED_30S), ("60 s", &MOVED_60S), ("300 s", &MOVED_300S)];
    // (The paths on which a user is unpaid, and what is unpaid on such a path, in KAS: the mean and the most.)
    let count = |owners: &[Owner]| {
        let (mut n, mut sum, mut most, mut called) = (0u64, 0i64, 0i64, 0u64);
        for o in owners {
            for seed in 1..=1_000u64 {
                let w = run(seed * 7_919, 0, RULES, *o);
                called += (w.calls > 0) as u64;
                if w.short > 0 {
                    n += 1;
                    sum += w.short;
                    most = most.max(w.short);
                }
            }
        }
        (n, format!("{:.1} KAS a path of those, {:.1} at the most; the reserve called on {called}", sum as f64 / n.max(1) as f64 / KAS as f64, most as f64 / KAS as f64))
    };
    let all = [Owner::Draws, Owner::Way, Owner::SetOff, Owner::Straddle, Owner::Spread, Owner::Feed];
    for (terms, name) in [((500, 50, 50), "the runs' terms"), ((75, 25, 25), "a hundred times")] {
        set_terms(terms.0, terms.1, terms.2);
        for (every, q) in walks {
            WALK.with(|w| w.set(Some(Walk { q, jump_in: 0, jump: 0, together: false })));
            let (n, short) = count(&all);
            println!("{name}, a visit every {every}, as the feed moved: users unpaid on {n} of 6,000 paths (six owners), {short}");
            if terms.0 == 500 || every == "10 s" {
                assert_eq!(n, 0, "{name}, {every}");
            }
            // (A jump in one visit of eighty: once a path, as often as not.)
            for jump in [100, 200, 500, 1_000] {
                WALK.with(|w| w.set(Some(Walk { q, jump_in: 80, jump, together: false })));
                let (n, short) = count(&[Owner::Draws]);
                println!("    with a jump of {jump} bps in one visit of eighty: users unpaid on {n} of 1,000 paths (an owner that withdraws), {short}");
                if terms.0 == 500 && jump <= 200 {
                    assert_eq!(n, 0, "{name}, {every}, a jump of {jump}");
                }
            }
        }
    }
    WALK.with(|w| w.set(None));
}

/// A jump in every market at once (asked on 2 December 2026: every market is quoted in KAS, and a reserve counts a
/// market at a time). The same paths as the test above, a visit every ten seconds, a jump in one visit of eighty:
/// in one market at a time, and in both the same way. What is counted is the users left unpaid (the reserve's holder
/// loses first, and is not counted).
#[test]
fn a_jump_in_every_market_at_once() {
    let count = |together: bool, jump: i64| {
        WALK.with(|w| w.set(Some(Walk { q: &MOVED_10S, jump_in: 80, jump, together })));
        let mut called = 0u64;
        let (mut n, mut sum, mut most) = (0u64, 0i64, 0i64);
        for seed in 1..=1_000u64 {
            let w = run(seed * 7_919, 0, RULES, Owner::Draws);
            called += (w.calls > 0) as u64;
            if w.short > 0 {
                n += 1;
                sum += w.short;
                most = most.max(w.short);
            }
        }
        (n, sum as f64 / n.max(1) as f64 / KAS as f64, most as f64 / KAS as f64, called)
    };
    // A crowd of one way: nine legs in ten long, in both markets, and a jump in both at once. The reserve is the
    // other side of all of it.
    set_terms(500, 50, 50);
    for longs in [50, 70, 90] {
        LONGS.with(|l| l.set(longs));
        for jump in [500, 1_000, 2_000] {
            let b = count(true, jump);
            println!("the runs' terms, {longs} legs in a hundred long, a jump of {} % in both markets: users unpaid on {} of 1,000 paths ({:.1} KAS a path of those, {:.1} at the most); the reserve called on {}", jump / 100, b.0, b.1, b.2, b.3);
        }
    }
    LONGS.with(|l| l.set(50));
    for (terms, name) in [((500, 50, 50), "the runs' terms"), ((75, 25, 25), "a hundred times")] {
        set_terms(terms.0, terms.1, terms.2);
        for jump in [200, 500, 1_000, 2_000] {
            let (a, b) = (count(false, jump), count(true, jump));
            println!(
                "{name}, a jump of {} %: a market at a time, users unpaid on {} of 1,000 paths ({:.1} KAS a path of those, {:.1} at the most); both markets at once, on {} ({:.1}; {:.1})",
                jump / 100,
                a.0,
                a.1,
                a.2,
                b.0,
                b.1,
                b.2
            );
        }
    }
    WALK.with(|w| w.set(None));
}

