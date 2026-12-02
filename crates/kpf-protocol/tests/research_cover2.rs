//! Research (docs/RESEARCH-COVER.md; 2 December 2026; a model, no script): a cover of a bilateral position under
//! the rule of that paper, sold by a reserve of covers held to the requirement it proposes. Standard library only.
//!
//! Assumptions, each said again where it is used:
//! - A price is one number a market. A jump law: jumps of `j0` and more come `per_day` times a day in a market,
//!   half each way; their sizes thin as a power (P(J > x) = (j0 / x)^alpha). A share `common` of them comes in
//!   every market at once, the same way and size (every market is quoted in KAS). No law is taken from the feed's
//!   log: it has no jump of these sizes (its largest move over 70 s is 1.04 %; docs/RESEARCH-COVER.md 3.5).
//! - A bilateral position: a long A and a short B, `units` at `entry`, a margin each in KAS. A side holds its margin
//!   and what the price moved its way; it is bust below nothing. Its terms (one for both sides, as the template of
//!   `DESIGN-BILATERAL-STEP1.md` 1.4 has them) name a committee, a market, a maintenance rate, a tolerance, a
//!   max delay and a dispute period.
//! - A price a statement says is within the position's tolerance of the committee's price of its time, or it is
//!   disputed and answered wrong: the model refuses it. A quorum that lies is a committee function that lies.
//! - Where a law is priced, the loser holds, at a jump, between its step level and its margin, uniformly (the first
//!   model's assumption, `research_cover.rs`); each jump is met afresh (a jump that busts nobody moves nothing).
//! - A cover's payment is cut by the band (two of the tolerances the cover names, of the worth at its taking) and
//!   a deductible, and capped (DESIGN-BILATERAL.md 9.5).
//! - Amounts are KAS as f64 (a model of the rule, not of the scripts' integers).

const PI: f64 = std::f64::consts::PI;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    /// A number in (0, 1].
    fn unit(&mut self) -> f64 {
        ((self.next() >> 11) as f64 + 1.0) / (1u64 << 53) as f64
    }
    fn normal(&mut self) -> f64 {
        let (u1, u2) = (self.unit(), self.unit());
        (-2.0 * u1.ln()).sqrt() * (2.0 * PI * u2).cos()
    }
    fn poisson(&mut self, mean: f64) -> usize {
        let l = (-mean).exp();
        let (mut k, mut p) = (0usize, 1.0f64);
        loop {
            p *= self.unit();
            if p < l {
                return k;
            }
            k += 1;
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The jump law and the price of a cover.

#[derive(Clone, Copy)]
struct Law {
    name: &'static str,
    per_day: f64,
    j0: f64,
    alpha: f64,
    common: f64,
}

const L1: Law = Law { name: "L1: one jump of 1 % or more a week, as the cube", per_day: 1.0 / 7.0, j0: 0.01, alpha: 3.0, common: 0.5 };
const L2: Law = Law { name: "L2: one a week, as the square", per_day: 1.0 / 7.0, j0: 0.01, alpha: 2.0, common: 0.5 };
const L3: Law = Law { name: "L3: one a day, as the cube", per_day: 1.0, j0: 0.01, alpha: 3.0, common: 0.5 };

impl Law {
    fn size(&self, g: &mut Rng) -> f64 {
        self.j0 / g.unit().powf(1.0 / self.alpha)
    }
    /// The integral of P(J > x) from 0 to x.
    fn f(&self, x: f64) -> f64 {
        if x <= self.j0 {
            x
        } else {
            self.j0 + self.j0.powf(self.alpha) * (x.powf(1.0 - self.alpha) - self.j0.powf(1.0 - self.alpha)) / (1.0 - self.alpha)
        }
    }
    /// What a cover whose payment begins at `k` (of the worth) pays a jump, capped at `cap`: E[min(cap, (J - k)+)],
    /// the integral of P(J > x) from k to k + cap. A cap of infinity is "whole" (alpha above 1).
    fn layer(&self, k: f64, cap: f64) -> f64 {
        let k = k.max(0.0);
        let hi = if cap.is_infinite() { self.j0 * self.alpha / (self.alpha - 1.0) } else { self.f(k + cap) };
        hi - self.f(k)
    }
}

/// A position's terms as a cover is priced on them, of the worth: a side's margin, what it holds when it is liquidated
/// (the maintenance rate less the tolerance), and the band (two tolerances).
#[derive(Clone, Copy)]
struct Lev {
    name: &'static str,
    margin: f64,
    left: f64,
    band: f64,
}
const HUNDRED: Lev = Lev { name: "100 times (0.75 %, 0.25 %)", margin: 0.010, left: 0.005, band: 0.005 };
const EIGHTEEN: Lev = Lev { name: "18 times (5 %, 0.5 %)", margin: 0.055, left: 0.045, band: 0.010 };

/// What a cover pays at the mean a jump that goes its way, of the worth: the loser holds between `left` and `margin`
/// (uniform: an assumption), the cover pays what is lost beyond that, the band and the deductible, up to its cap.
fn per_jump(law: &Law, lev: &Lev, ded: f64, cap: f64, band: bool) -> f64 {
    let n = 400;
    let b = if band { lev.band } else { 0.0 };
    (0..n)
        .map(|i| {
            let h = lev.left + (lev.margin - lev.left) * (i as f64 + 0.5) / n as f64;
            law.layer(h + b + ded, cap)
        })
        .sum::<f64>()
        / n as f64
}

/// The fair premium a week of a cover of one side, of the worth: jumps its way come `per_day / 2` a day. A cover of
/// the position (either side) is twice this. Nothing for the seller's capital, watching or load.
fn week_side(law: &Law, lev: &Lev, ded: f64, cap: f64) -> f64 {
    per_jump(law, lev, ded, cap, true) * law.per_day / 2.0 * 7.0
}

// ---------------------------------------------------------------------------------------------------------------
// The rule: a cover, a bilateral position, a taking and a payment.

#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    Up,
    Down,
}
/// A cover of a side pays one way (Up: the long, when the short is bust); a cover of the position pays whichever side
/// wins, once.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Side(Way),
    Position,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Terms {
    committee: u32,
    market: u32,
    mmr: f64,
    tol: f64,
    late: f64,
    dispute: f64,
}

/// What the reserve's holder wrote in the cover, before any position.
#[derive(Clone, Copy, Debug)]
struct Names {
    committee: u32,
    market: u32,
    mmr_least: f64,
    tol_most: f64,
    late_most: f64,
    dispute_most: f64,
    units_most: f64,
}

/// What a taking wrote in the cover: the position (its keys stand for its fixed part and keys on chain), the price it
/// was taken at, its units, what each side held there, and when it is live (the taking's statement settled).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Taken {
    position: u32,
    keys: (u32, u32),
    p0: f64,
    units: f64,
    held0: (f64, f64),
    live_from: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Free,
    Attached(Taken),
    Paid,
    Lapsed,
}

#[derive(Clone, Copy, Debug)]
struct Cover {
    serial: u32,
    kind: Kind,
    names: Names,
    cap: f64,
    ded: f64,
    end: f64,
    state: State,
}

/// A bilateral position as a cover sees it. `cover`: the one place where the serial of its cover is written.
#[derive(Clone, Copy, Debug)]
struct Position {
    id: u32,
    keys: (u32, u32),
    units: f64,
    entry: f64,
    margins: (f64, f64),
    terms: Terms,
    cover: Option<u32>,
}
impl Position {
    fn held(&self, p: f64) -> (f64, f64) {
        let g = self.units * (p - self.entry);
        (self.margins.0 + g, self.margins.1 - g)
    }
}

/// A statement's price and its time.
#[derive(Clone, Copy, Debug)]
struct Said {
    price: f64,
    time: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum No {
    NotFree,
    Backed,
    Terms,
    Units,
    OffCommittee,
    BelowMaintenance,
    SeasonOver,
    NotThisPosition,
    Keys,
    NotLive,
    NotBust,
    NotItsWay,
    Spent,
    Requirement,
}

fn within(s: Said, committee: &dyn Fn(f64) -> f64, tol: f64) -> bool {
    let c = committee(s.time);
    (s.price - c).abs() <= tol * c
}

/// A cover taken onto a position (a statement on the position, settled; the reserve is not touched). Refused: a cover
/// not free, a position that has one, terms or a committee or a market the cover does not name, more units than it
/// names, its season over, a price off the committee's, a side below its maintenance at that price.
fn take(c: &mut Cover, a: &mut Position, s: Said, committee: &dyn Fn(f64) -> f64) -> Result<(), No> {
    if c.state != State::Free {
        return Err(No::NotFree);
    }
    if a.cover.is_some() {
        return Err(No::Backed);
    }
    let (n, t) = (c.names, a.terms);
    if t.committee != n.committee || t.market != n.market || t.mmr < n.mmr_least || t.tol > n.tol_most || t.late > n.late_most || t.dispute > n.dispute_most {
        return Err(No::Terms);
    }
    if a.units > n.units_most {
        return Err(No::Units);
    }
    if s.time > c.end {
        return Err(No::SeasonOver);
    }
    if !within(s, committee, t.tol) {
        return Err(No::OffCommittee);
    }
    let (ha, hb) = a.held(s.price);
    let need = t.mmr * a.units * s.price;
    if ha < need || hb < need {
        return Err(No::BelowMaintenance);
    }
    c.state = State::Attached(Taken { position: a.id, keys: a.keys, p0: s.price, units: a.units, held0: (ha, hb), live_from: s.time + t.late + t.dispute });
    a.cover = Some(c.serial);
    Ok(())
}

/// The band and the deductible, in KAS, of a taking.
fn cut(c: &Cover, tk: &Taken) -> f64 {
    (2.0 * c.names.tol_most + c.ded) * tk.units * tk.p0
}

/// The most an attached cover pays at `price`, of its own fields alone (what its seller wrote and what the taking
/// wrote): the move from the price it was taken at, beyond what the loser held there, the band and the deductible.
fn bound(c: &Cover, price: f64) -> f64 {
    let tk = match c.state {
        State::Attached(tk) => tk,
        _ => return 0.0,
    };
    let up = tk.units * (price - tk.p0) - tk.held0.1 - cut(c, &tk);
    let down = tk.units * (tk.p0 - price) - tk.held0.0 - cut(c, &tk);
    let x = match c.kind {
        Kind::Side(Way::Up) => up,
        Kind::Side(Way::Down) => down,
        Kind::Position => up.max(down),
    };
    x.max(0.0).min(c.cap)
}

/// The most a cover can pay at `price` once taken at `p0`, whatever the position and its users chose: the most units
/// it names, a loser at the least maintenance it names. This is what its seller prices.
fn seller_bound(c: &Cover, p0: f64, price: f64) -> f64 {
    let n = c.names;
    let k = (n.mmr_least + 2.0 * n.tol_most + c.ded) * n.units_most * p0;
    let up = n.units_most * (price - p0) - k;
    let down = n.units_most * (p0 - price) - k;
    let x = match c.kind {
        Kind::Side(Way::Up) => up,
        Kind::Side(Way::Down) => down,
        Kind::Position => up.max(down),
    };
    x.max(0.0).min(c.cap)
}

/// The position ended at a stated price where its loser is below nothing: the cover pays the winner the smaller of
/// what it is short and the move bound, less the band and the deductible, up to the cap, and is spent. Nobody signs
/// (the seller's only act is a dispute). Refused: a cover not attached to this position, keys not the cover's, before
/// it is live, after its season, a price off the committee's, nobody bust, a side cover's other way. An end where
/// the cover pays nothing frees it (it is carried beside the end and may be taken again).
fn pay(c: &mut Cover, a: &Position, s: Said, committee: &dyn Fn(f64) -> f64) -> Result<(u32, f64), No> {
    let tk = match c.state {
        State::Attached(tk) => tk,
        State::Paid => return Err(No::Spent),
        _ => return Err(No::NotThisPosition),
    };
    if a.cover != Some(c.serial) || tk.position != a.id {
        return Err(No::NotThisPosition);
    }
    if a.keys != tk.keys {
        return Err(No::Keys);
    }
    if s.time < tk.live_from {
        return Err(No::NotLive);
    }
    if s.time > c.end {
        return Err(No::SeasonOver);
    }
    if !within(s, committee, a.terms.tol) {
        return Err(No::OffCommittee);
    }
    let (ha, hb) = a.held(s.price);
    let (way, short, payee) = if hb < 0.0 {
        (Way::Up, -hb, a.keys.0)
    } else if ha < 0.0 {
        (Way::Down, -ha, a.keys.1)
    } else {
        return Err(No::NotBust);
    };
    if let Kind::Side(w) = c.kind {
        if w != way {
            return Err(No::NotItsWay);
        }
    }
    let moved = match way {
        Way::Up => tk.units * (s.price - tk.p0) - tk.held0.1,
        Way::Down => tk.units * (tk.p0 - s.price) - tk.held0.0,
    };
    let amount = (short.min(moved) - cut(c, &tk)).max(0.0).min(c.cap);
    c.state = if amount > 0.0 { State::Paid } else { State::Free };
    Ok((payee, amount))
}

/// A side handed over, the key alone changing (DESIGN-BILATERAL.md 9.2 and B5). Where the cover is carried beside
/// (`carry`), its keys are written again; where not, it pays nobody (its keys are no position's).
fn hand_over(a: &mut Position, c: &mut Cover, side: usize, key: u32, carry: bool) {
    if side == 0 {
        a.keys.0 = key
    } else {
        a.keys.1 = key
    }
    if carry {
        if let State::Attached(mut tk) = c.state {
            if a.cover == Some(c.serial) {
                tk.keys = a.keys;
                c.state = State::Attached(tk);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// A reserve of covers: coins, what its covers alive may cost, what it owes by claims, a bucket.

struct Reserve {
    coins: f64,
    alive: f64,
    owed: f64,
    level: f64,
    burst: f64,
    refill: f64,
}
impl Reserve {
    fn new(coins: f64, burst: f64, refill: f64) -> Reserve {
        Reserve { coins, alive: 0.0, owed: 0.0, level: burst, burst, refill }
    }
    /// The requirement: every cap of a cover alive, and every claim, held in coins. No price is read.
    fn holds(&self) -> bool {
        self.coins + 1e-9 >= self.alive + self.owed
    }
    /// The owner writes covers (its own transaction): refused where its coins do not hold their caps too.
    fn write(&mut self, caps: &[f64]) -> Result<(), No> {
        let s: f64 = caps.iter().sum();
        if self.coins + 1e-9 < self.alive + self.owed + s {
            return Err(No::Requirement);
        }
        self.alive += s;
        Ok(())
    }
    /// The owner withdraws: refused below the requirement.
    fn draw(&mut self, x: f64) -> Result<(), No> {
        if self.coins - x + 1e-9 < self.alive + self.owed {
            return Err(No::Requirement);
        }
        self.coins -= x;
        Ok(())
    }
    /// A cover paid: its cap leaves what is alive, its payment becomes a claim, the bucket lets out what it may now.
    fn claim(&mut self, cap: f64, amount: f64) -> f64 {
        assert!(amount <= cap + 1e-9);
        self.alive -= cap;
        self.owed += amount;
        self.release()
    }
    /// A cover lapsed (its season over) or written back: its cap leaves what is alive.
    fn lapse(&mut self, cap: f64) {
        self.alive -= cap;
    }
    fn release(&mut self) -> f64 {
        let out = self.owed.min(self.level);
        self.coins -= out;
        self.owed -= out;
        self.level -= out;
        out
    }
    /// An epoch passes: the bucket refills and lets out what is owed.
    fn epoch(&mut self) -> f64 {
        self.level = (self.level + self.refill).min(self.burst);
        self.release()
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Fixtures.

const MARKET: u32 = 7;
const COMMITTEE: u32 = 3;
const T100: Terms = Terms { committee: COMMITTEE, market: MARKET, mmr: 0.0075, tol: 0.0025, late: 10.0, dispute: 60.0 };

fn names() -> Names {
    Names { committee: COMMITTEE, market: MARKET, mmr_least: 0.0075, tol_most: 0.0025, late_most: 10.0, dispute_most: 60.0, units_most: 100.0 }
}
fn cover(serial: u32, kind: Kind, cap: f64) -> Cover {
    Cover { serial, kind, names: names(), cap, ded: 0.0, end: 1e9, state: State::Free }
}
/// A position of 100 units at 10 KAS (worth 1,000 KAS), each side 1 % of the worth.
fn position(id: u32, keys: (u32, u32)) -> Position {
    Position { id, keys, units: 100.0, entry: 10.0, margins: (10.0, 10.0), terms: T100, cover: None }
}
fn flat(p: f64) -> impl Fn(f64) -> f64 {
    move |_t| p
}

// ---------------------------------------------------------------------------------------------------------------
// Topic 5: the price.

/// The premium of a cover of one side a week, by law, terms and cap, of the worth; and the formula against withdraws.
#[test]
fn the_premium_by_law_terms_and_cap() {
    for law in [L1, L2, L3] {
        println!("{}", law.name);
        for lev in [HUNDRED, EIGHTEEN] {
            let whole_short = per_jump(&law, &lev, 0.0, f64::INFINITY, false);
            let whole_paid = per_jump(&law, &lev, 0.0, f64::INFINITY, true);
            let mut row = format!("  {}: a side a week", lev.name);
            let mut last = 0.0;
            for cap in [0.01, 0.02, 0.05, f64::INFINITY] {
                let w = week_side(&law, &lev, 0.0, cap);
                assert!(w >= last, "a larger cap costs no less");
                last = w;
                row += &format!("; cap {}: {:.4} %", if cap.is_infinite() { "whole".to_string() } else { format!("{:.0} %", cap * 100.0) }, w * 100.0);
            }
            println!("{row}");
            println!(
                "    a jump its way: the winner is short {:.4} % of the worth at the mean; a whole cover pays {:.4} %; the band leaves {:.4} %",
                whole_short * 100.0,
                whole_paid * 100.0,
                (whole_short - whole_paid) * 100.0
            );
            println!(
                "    whole and the band paid too (the seller bears what statements may be off): {:.4} % a week",
                whole_short * law.per_day / 2.0 * 7.0 * 100.0
            );
            let d = week_side(&law, &lev, 0.01, f64::INFINITY);
            println!("    whole with a deductible of 1 % of the worth: {:.4} % a week", d * 100.0);
            assert!(d <= last);
        }
    }
    // The formula against withdraws, where the payment is bounded (a cap): within 1.5 %.
    let mut g = Rng(0x5eed_c0e2);
    for law in [L1, L2] {
        for cap in [0.02, 0.05] {
            let n = 2_000_000;
            let mut s = 0.0;
            for _ in 0..n {
                let j = law.size(&mut g);
                let h = HUNDRED.left + (HUNDRED.margin - HUNDRED.left) * g.unit();
                s += (j - h - HUNDRED.band).max(0.0).min(cap);
            }
            let drawn = s / n as f64;
            let formula = per_jump(&law, &HUNDRED, 0.0, cap, true);
            println!("{}, cap {:.0} %: a jump pays {:.5} of the worth by the formula, {:.5} by {} withdraws", law.name, cap * 100.0, formula, drawn, n);
            assert!((drawn - formula).abs() <= 0.015 * formula);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Topic 1 (B13): what a reserve must hold, and what it saves.

#[derive(Clone, Copy)]
struct SimCover {
    market: usize,
    kind: Kind,
    cap: f64,
    worth: f64,
}

#[derive(Clone, Copy)]
enum Rule {
    /// Every cap alive held (a cover of the position counted once).
    Full,
    /// The larger of the two ways' caps (4(c)'s first writing; a cover of the position in both).
    LargerWay,
    /// What every cover would pay at a jump of `j` from a loser at its step level.
    UpTo(f64),
}

fn reserve(rule: Rule, book: &[SimCover], lev: &Lev) -> f64 {
    match rule {
        Rule::Full => book.iter().map(|c| c.cap).sum(),
        Rule::LargerWay => {
            let up: f64 = book.iter().filter(|c| c.kind != Kind::Side(Way::Down)).map(|c| c.cap).sum();
            let down: f64 = book.iter().filter(|c| c.kind != Kind::Side(Way::Up)).map(|c| c.cap).sum();
            up.max(down)
        }
        Rule::UpTo(j) => book.iter().map(|c| c.cap.min((j - lev.left - lev.band).max(0.0) * c.worth)).sum(),
    }
}

#[derive(Default)]
struct Season {
    short: f64,
    owed: f64,
    unpaid: f64,
}

/// A season of jumps against a book of covers and a reserve holding `key coins`. Assumptions: every cover stands on an
/// position that is open all season (a position that ends unpaid frees its cover, which is taken again at once); a
/// cover is spent at its first payment and not bought again in the season; at each jump the loser holds between
/// its step level and its margin, afresh; the reserve pays as it is asked, while it has coins (no bucket: it delays,
/// it does not change what is paid).
fn season(law: &Law, lev: &Lev, book: &[SimCover], coins0: f64, days: f64, markets: usize, g: &mut Rng) -> Season {
    let mut ev: Vec<(f64, Option<usize>, f64)> = Vec::new();
    for _ in 0..g.poisson(law.per_day * law.common * days) {
        let s = if g.unit() < 0.5 { 1.0 } else { -1.0 };
        let t = g.unit() * days;
        ev.push((t, None, s * law.size(g)));
    }
    for m in 0..markets {
        for _ in 0..g.poisson(law.per_day * (1.0 - law.common) * days) {
            let s = if g.unit() < 0.5 { 1.0 } else { -1.0 };
            let t = g.unit() * days;
            ev.push((t, Some(m), s * law.size(g)));
        }
    }
    ev.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let mut spent = vec![false; book.len()];
    let mut coins = coins0;
    let mut out = Season::default();
    for (_, mk, j) in ev {
        let way = if j > 0.0 { Way::Up } else { Way::Down };
        for (i, c) in book.iter().enumerate() {
            if spent[i] || mk.map_or(false, |m| c.market != m) {
                continue;
            }
            if let Kind::Side(w) = c.kind {
                if w != way {
                    continue;
                }
            }
            let h = lev.left + (lev.margin - lev.left) * g.unit();
            let short = (j.abs() - h).max(0.0) * c.worth;
            out.short += short;
            let owe = ((j.abs() - h - lev.band).max(0.0) * c.worth).min(c.cap);
            if owe <= 0.0 {
                continue;
            }
            spent[i] = true;
            let now = owe.min(coins);
            coins -= now;
            out.owed += owe;
            out.unpaid += owe - now;
        }
    }
    out
}

/// What a reserve of covers must hold so that it can always pay: the caps of every cover alive. The larger way alone,
/// or what a jump of 3 % would take, leaves winners unpaid in seasons with jumps each way, or larger ones.
#[test]
fn what_the_reserve_must_hold() {
    // Deterministic: one market, a cover of the long on one position and of the short on another, 4 KAS each; a
    // season with a jump of 10 % up and then one of 10 % down, each loser at its step level.
    let lev = HUNDRED;
    let owe = |j: f64, cap: f64| ((j - lev.left - lev.band) * 100.0).min(cap);
    let two_sides = [SimCover { market: 0, kind: Kind::Side(Way::Up), cap: 4.0, worth: 100.0 }, SimCover { market: 0, kind: Kind::Side(Way::Down), cap: 4.0, worth: 100.0 }];
    let held = reserve(Rule::LargerWay, &two_sides, &lev);
    let asked = owe(0.10, 4.0) + owe(0.10, 4.0);
    assert_eq!(held, 4.0);
    assert!(asked > held, "the larger way holds 4 and the season asks 8");
    assert_eq!(reserve(Rule::Full, &two_sides, &lev), 8.0);
    // The same protection of both sides by one cover of the position: it pays once (a position ends once).
    let one = [SimCover { market: 0, kind: Kind::Position, cap: 4.0, worth: 100.0 }];
    assert_eq!(reserve(Rule::Full, &one, &lev), 4.0);
    let mut c = cover(1, Kind::Position, 4.0);
    let mut a = position(1, (11, 12));
    take(&mut c, &mut a, Said { price: 10.0, time: 0.0 }, &flat(10.0)).unwrap();
    let (_, first) = pay(&mut c, &a, Said { price: 11.0, time: 100.0 }, &flat(11.0)).unwrap();
    assert_eq!(first, 4.0);
    assert_eq!(pay(&mut c, &a, Said { price: 9.0, time: 200.0 }, &flat(9.0)), Err(No::Spent));
    // A jump beyond 3 %: what a jump of 3 % takes is short.
    assert!((reserve(Rule::UpTo(0.03), &one, &lev) - 2.0).abs() < 1e-9);
    assert!(owe(0.10, 4.0) > 2.0);

    // Seasons of 30 days, three markets, per market 20 covers of longs, 20 of shorts and 20 of positions, 100 KAS
    // each, capped at 4 % of the worth; terms for a hundred times.
    let mut book = Vec::new();
    for m in 0..3 {
        for k in [Kind::Side(Way::Up), Kind::Side(Way::Down), Kind::Position] {
            for _ in 0..20 {
                book.push(SimCover { market: m, kind: k, cap: 4.0, worth: 100.0 });
            }
        }
    }
    let mut g = Rng(0xc0e2_5ea5);
    for law in [L1, L2, L3] {
        for (rn, rule) in [("every cap", Rule::Full), ("the larger way", Rule::LargerWay), ("a jump of 3 %", Rule::UpTo(0.03))] {
            let coins = reserve(rule, &book, &lev);
            let (mut bad, mut unpaid, mut owed, mut short) = (0, 0.0, 0.0, 0.0);
            let n = 2000;
            for _ in 0..n {
                let s = season(&law, &lev, &book, coins, 30.0, 3, &mut g);
                if s.unpaid > 1e-9 {
                    bad += 1;
                }
                unpaid += s.unpaid;
                owed += s.owed;
                short += s.short;
                if let Rule::Full = rule {
                    assert!(s.unpaid <= 1e-9, "holding every cap, the reserve always pays");
                }
            }
            println!(
                "{}; the reserve holds {}: {:.0} KAS of 720 of caps; seasons with a winner unpaid by the reserve: {} of {}; covers owed {:.1} KAS a season, {:.1} unpaid; the winners were short {:.1} KAS a season before any cover",
                law.name,
                rn,
                coins,
                bad,
                n,
                owed / n as f64,
                unpaid / n as f64,
                short / n as f64
            );
        }
    }
}

/// B13: the coins and the condition. A cover of cap c reserves c in the reserve: what the same protection held by
/// the other side at its stop locks. One cover of the position serves both sides.
#[test]
fn b13_the_coins_and_the_condition() {
    for (lev, mmr_less_tol) in [(HUNDRED, 0.005), (EIGHTEEN, 0.045)] {
        let m = lev.margin;
        println!("{} (each side {:.1} % of the worth, liquidated holding {:.1} %):", lev.name, m * 100.0, mmr_less_tol * 100.0);
        for j in [0.02, 0.05, 0.10] {
            // The cap that pays a jump of j from a loser at its stop, less the band.
            let c = (j - lev.left - lev.band).max(0.0);
            if c == 0.0 {
                println!("  a jump of {:.0} %: the stop and the band already hold it", j * 100.0);
                continue;
            }
            // Both sides protected to j: a shallower stop (one maintenance for the position: terms are one) asks both
            // to hold c more; a position cover reserves c once; two side covers 2c.
            let stop_both = 2.0 * (m + c);
            let pos_cover = 2.0 * m + c;
            let side_covers = 2.0 * m + 2.0 * c;
            assert!((pos_cover - 2.0 * m - (stop_both - 2.0 * m) / 2.0).abs() < 1e-12, "one cover of the position reserves half");
            assert!((side_covers - stop_both).abs() < 1e-12, "a side cover reserves what the other side would hold");
            let week = week_side(&L1, &lev, 0.0, c);
            println!(
                "  to a jump of {:.0} % (a cap of {:.1} %): coins of the worth, both sides protected: a shallower stop {:.1} % (leverage {:.0}), two side covers {:.1} %, one position cover {:.1} % (leverage {:.0} kept); the fair premium of a side a week under L1 {:.4} %, the carry of c a week at 10 % a year {:.4} %",
                j * 100.0,
                c * 100.0,
                stop_both * 100.0,
                1.0 / (m + c),
                side_covers * 100.0,
                pos_cover * 100.0,
                1.0 / m,
                week * 100.0,
                c * 0.10 / 52.0 * 100.0
            );
        }
    }
    // The condition: a cover is cheaper for the two together where what the seller keeps beyond what it pays (its
    // carry of R for T_R, its load) is less than the carry the same protection asks of them: r_s R T_R + k < r_u E T_a.
    // At equal costs of capital and no load, the break-even of r_u / r_s:
    for (what, r, e, tr, ta) in [
        ("a position cover against a shallower stop, the cover freed at the position's end", 1.0, 2.0, 1.0, 1.0),
        ("a side cover against the other side at a shallower stop of its own", 1.0, 1.0, 1.0, 1.0),
        ("a position cover held a season of 30 days, a position of a day", 1.0, 2.0, 30.0, 1.0),
        ("a position cover held a season of 30 days, a position of an hour", 1.0, 2.0, 720.0, 1.0),
    ] {
        println!("{what}: the cover is cheaper where the users' cost of capital is above {:.1} times the seller's", r * tr / (e * ta));
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Topic 2: collusion. Each test shows what refuses it, in the model's terms.

/// B1, their entry: an entry far from the price leaves a side below its maintenance at the taking, refused; where the
/// margins absorb it, the cover counts from the price it was taken at and pays as a position entered there.
#[test]
fn b1_the_entry() {
    let p = 10.0;
    let mut a = position(1, (11, 12));
    a.entry = 8.0; // the long is 200 KAS up at once; the short holds 10 - 200
    let mut c = cover(1, Kind::Position, 40.0);
    assert_eq!(take(&mut c, &mut a, Said { price: p, time: 0.0 }, &flat(p)), Err(No::BelowMaintenance));
    // The short posts what the entry took and the maintenance: taken; it pays as a position entered at 10 with the
    // same holdings, at every end price.
    a.margins.1 = 210.0;
    take(&mut c, &mut a, Said { price: p, time: 0.0 }, &flat(p)).unwrap();
    let mut c2 = cover(2, Kind::Position, 40.0);
    let mut b = position(2, (21, 22));
    b.margins = (a.held(p).0, a.held(p).1);
    take(&mut c2, &mut b, Said { price: p, time: 0.0 }, &flat(p)).unwrap();
    for k in 0..200 {
        let pe = 8.0 + 4.0 * k as f64 / 199.0;
        let (mut x, mut y) = (c, c2);
        let r1 = pay(&mut x, &a, Said { price: pe, time: 100.0 }, &flat(pe)).map(|v| v.1);
        let r2 = pay(&mut y, &b, Said { price: pe, time: 100.0 }, &flat(pe)).map(|v| v.1);
        match (r1, r2) {
            (Ok(u), Ok(v)) => assert!((u - v).abs() < 1e-9, "the entry moves nothing once the holdings at the taking are the same"),
            (u, v) => assert_eq!(u, v),
        }
        if let Ok(v) = r1 {
            assert!(v <= seller_bound(&c, p, pe) + 1e-9);
        }
    }
}

/// B1, their margins: below the maintenance at the taking, refused; any margins above it, and a loser's margin taken
/// down after the taking, pay no more than the bound of the cover's own fields and the price.
#[test]
fn b1_the_margins() {
    let mut g = Rng(0xb1_0002);
    let (mut refused, mut taken, mut paid) = (0, 0, 0);
    for _ in 0..20_000 {
        let p0 = 10.0;
        let mut a = position(1, (11, 12));
        a.margins = (30.0 * g.unit(), 30.0 * g.unit());
        let mut c = cover(1, Kind::Position, 5.0 + 40.0 * g.unit());
        match take(&mut c, &mut a, Said { price: p0, time: 0.0 }, &flat(p0)) {
            Err(No::BelowMaintenance) => {
                assert!(a.margins.0 < 7.5 || a.margins.1 < 7.5);
                refused += 1;
                continue;
            }
            Err(e) => panic!("{e:?}"),
            Ok(()) => taken += 1,
        }
        // After the taking, the loser may take its margin down (a withdrawal to its counter margin): it raises what it is short,
        // not what the cover pays.
        if g.unit() < 0.5 {
            a.margins.1 = a.margins.1.min(7.5);
        }
        let pe = p0 * (0.85 + 0.30 * g.unit());
        let mut x = c;
        if let Ok((_, v)) = pay(&mut x, &a, Said { price: pe, time: 100.0 }, &flat(pe)) {
            assert!(v <= bound(&c, pe) + 1e-9);
            assert!(v <= seller_bound(&c, p0, pe) + 1e-9);
            paid += 1;
        }
    }
    println!("margins withdrawn at random: {refused} takings refused below the maintenance, {taken} taken, {paid} paid; none above the bound");
}

/// B1, their committee and terms: a cover names its committee, market and terms; a position of others is refused.
#[test]
fn b1_the_committee_and_terms() {
    let p = flat(10.0);
    let s = Said { price: 10.0, time: 0.0 };
    let mut tries: Vec<Position> = Vec::new();
    for f in 0..7 {
        let mut a = position(1, (11, 12));
        match f {
            0 => a.terms.committee = 99,
            1 => a.terms.market = 99,
            2 => a.terms.mmr = 0.005,
            3 => a.terms.tol = 0.005,
            4 => a.terms.late = 100.0,
            5 => a.terms.dispute = 3600.0,
            _ => a.units = 101.0,
        }
        tries.push(a);
    }
    for (i, mut a) in tries.into_iter().enumerate() {
        let mut c = cover(1, Kind::Position, 40.0);
        let r = take(&mut c, &mut a, s, &p);
        assert_eq!(r, Err(if i == 6 { No::Units } else { No::Terms }));
        assert_eq!(c.state, State::Free);
    }
}

/// B1, the moment it is taken: from the price it is taken at, so a move before it pays nothing; a price off the
/// committee's is refused; nothing is paid before the taking is settled (a max delay and a dispute period).
#[test]
fn b1_the_moment() {
    // Entered at 10; the price went to 10.3 before the taking; the short posts enough to stand at its maintenance.
    let mut a = position(1, (11, 12));
    a.margins.1 = 45.0;
    let mut c = cover(1, Kind::Position, 40.0);
    let committee = |t: f64| if t < 50.0 { 10.3 } else { 10.6 };
    // A taking at the price before the move, off the committee's by more than its tolerance: refused.
    assert_eq!(take(&mut c, &mut a, Said { price: 10.0, time: 0.0 }, &committee), Err(No::OffCommittee));
    take(&mut c, &mut a, Said { price: 10.3, time: 0.0 }, &committee).unwrap();
    // At the price of the taking nobody is bust: nothing.
    let mut x = c;
    assert_eq!(pay(&mut x, &a, Said { price: 10.3, time: 100.0 }, &flat(10.3)), Err(No::NotBust));
    // Before it is live: refused, whatever the price.
    let mut x = c;
    assert_eq!(pay(&mut x, &a, Said { price: 10.6, time: 60.0 }, &committee), Err(No::NotLive));
    // After: the move from 10.3 is paid, not the one from 10.
    let mut x = c;
    let (payee, v) = pay(&mut x, &a, Said { price: 10.6, time: 100.0 }, &committee).unwrap();
    assert_eq!(payee, 11);
    let from_taking: f64 = 100.0 * (10.6 - 10.3) - (45.0 - 100.0 * 0.3) - 2.0 * 0.0025 * 1030.0;
    assert!((v - from_taking.max(0.0).min(40.0)).abs() < 1e-9);
    assert!(v <= seller_bound(&c, 10.3, 10.6) + 1e-9);
}

/// What a statement may be off by is the band's: at stated prices at the edge of the tolerance, the cover pays no
/// more than the winner is short at the committee's price.
#[test]
fn the_band_is_what_statements_may_be_off() {
    let mut g = Rng(0xba4d);
    for _ in 0..20_000 {
        let p0c = 10.0;
        let tol = T100.tol;
        let p0 = p0c * (1.0 + tol * (2.0 * g.unit() - 1.0));
        let mut a = position(1, (11, 12));
        a.margins = (7.5 + 20.0 * g.unit(), 7.5 + 20.0 * g.unit());
        a.entry = p0;
        let mut c = cover(1, Kind::Position, 1e9);
        let pc = p0c * (0.8 + 0.4 * g.unit());
        if take(&mut c, &mut a, Said { price: p0, time: 0.0 }, &flat(p0c)).is_err() {
            continue;
        }
        let pe = pc * (1.0 + tol * (2.0 * g.unit() - 1.0));
        let (ha, hb) = a.held(pc);
        let true_short = (-ha).max(-hb).max(0.0);
        let mut x = c;
        if let Ok((_, v)) = pay(&mut x, &a, Said { price: pe, time: 100.0 }, &flat(pc)) {
            assert!(v <= true_short + 1e-9, "paid {v} where the winner is short {true_short} at the committee's price");
        }
    }
}

/// B2, a loser nobody steps: a walk with no jump. Where anyone steps at the step level (the seller watches its
/// covers), the cover pays nothing; where nobody steps, the walk is paid, up to the cap; where the seller only
/// states the end at the first visit at which the loser is below nothing, almost nothing.
#[test]
fn b2_a_loser_nobody_liquidates() {
    let mut g = Rng(0xb2_0001);
    let paths = 300;
    let visits = 8_640; // a day of visits ten seconds apart
    let sigma = 0.0003; // a visit's move: 3 basis points (the log's ten seconds: half below 1.8)
    let (mut liquidated_paid, mut free_paid, mut free_n, mut ended_paid) = (0.0, 0.0, 0, 0.0);
    for _ in 0..paths {
        let mut prices = Vec::with_capacity(visits);
        let mut p = 10.0;
        let mut most = 0.0f64;
        for _ in 0..visits {
            let r = sigma * g.normal();
            most = most.max(r.abs());
            p *= 1.0 + r;
            prices.push(p);
        }
        let mut c = cover(1, Kind::Position, 40.0);
        let mut a = position(1, (11, 12));
        take(&mut c, &mut a, Said { price: 10.0, time: 0.0 }, &flat(10.0)).unwrap();
        // (i) Anyone steps at the step level (the maintenance less the tolerance), at a visit, at that visit's price.
        let left = (T100.mmr - T100.tol) * a.units;
        for (k, &q) in prices.iter().enumerate() {
            let (ha, hb) = a.held(q);
            if ha <= left * q || hb <= left * q {
                let mut x = c;
                if let Ok((_, v)) = pay(&mut x, &a, Said { price: q, time: 100.0 + k as f64 }, &flat(q)) {
                    liquidated_paid += v;
                }
                if most < 0.005 {
                    assert!(ha >= 0.0 && hb >= 0.0, "no visit moved half a percent: the step finds the loser above nothing");
                }
                break;
            }
        }
        // (iii) Nobody steps; the seller states the end at the first visit at which the loser is below nothing.
        for (k, &q) in prices.iter().enumerate() {
            let (ha, hb) = a.held(q);
            if ha < 0.0 || hb < 0.0 {
                let mut x = c;
                if let Ok((_, v)) = pay(&mut x, &a, Said { price: q, time: 100.0 + k as f64 }, &flat(q)) {
                    ended_paid += v;
                }
                break;
            }
        }
        // (ii) Nobody steps and nobody ends it; its winner states the end at the day's end.
        let q = *prices.last().unwrap();
        let mut x = c;
        if let Ok((_, v)) = pay(&mut x, &a, Said { price: q, time: 100.0 + visits as f64 }, &flat(q)) {
            assert!(v <= 40.0);
            free_paid += v;
            if v > 0.0 {
                free_n += 1;
            }
        }
    }
    assert_eq!(liquidated_paid, 0.0, "liquidated at its level, a walk pays nothing");
    println!(
        "a day's walk, {paths} paths, a position of 1,000 KAS at a hundred times, a cover of the position capped at 40 KAS: liquidated, the covers paid {liquidated_paid:.2} KAS; ended by the seller at the first visit below nothing, {ended_paid:.2} KAS; left alone a day, {free_paid:.0} KAS ({:.2} KAS a path; paid on {free_n} paths)",
        free_paid / paths as f64
    );
    assert!(ended_paid <= free_paid);
}

/// S2, a position nobody matched: a state written under the registry by a statement nobody disputed, naming the
/// cover's serial with any keys and numbers. Refused unless its keys are the cover's; where they are, it pays one of
/// the two who took the cover, once, and no more than the cover's bound.
#[test]
fn s2_a_forged_position() {
    let mut g = Rng(0x52_f0e9);
    let (mut refused, mut paid) = (0, 0);
    for _ in 0..20_000 {
        let mut c = cover(1, Kind::Position, 40.0);
        let mut real = position(1, (11, 12));
        take(&mut c, &mut real, Said { price: 10.0, time: 0.0 }, &flat(10.0)).unwrap();
        let keys = if g.unit() < 0.5 { (11, 12) } else { (11 + (g.next() % 3) as u32, 12 + (g.next() % 3) as u32) };
        let forged = Position { id: 1, keys, units: 1000.0 * g.unit(), entry: 20.0 * g.unit(), margins: (5.0 * g.unit(), 5.0 * g.unit()), terms: T100, cover: Some(1) };
        let pe = 10.0 * (0.8 + 0.4 * g.unit());
        let mut x = c;
        match pay(&mut x, &forged, Said { price: pe, time: 100.0 }, &flat(pe)) {
            Err(No::Keys) => {
                assert_ne!(keys, (11, 12));
                refused += 1;
            }
            Ok((payee, v)) => {
                assert!(payee == 11 || payee == 12);
                assert!(v <= bound(&c, pe) + 1e-9 && v <= seller_bound(&c, 10.0, pe) + 1e-9);
                if v > 0.0 {
                    paid += 1;
                    // The real position then finds the cover spent: once.
                    assert_eq!(pay(&mut x, &real, Said { price: pe, time: 101.0 }, &flat(pe)), Err(No::Spent));
                }
            }
            Err(_) => {}
        }
    }
    println!("forged positions naming a cover: {refused} refused by their keys, {paid} paid one of the cover's two keys, within its bound, once");
}

/// B12: a cover is attached to one position and paid once; a position carries one cover.
#[test]
fn b12_once_and_one_position() {
    let mut c = cover(1, Kind::Position, 40.0);
    let mut d = cover(2, Kind::Position, 40.0);
    let mut a = position(1, (11, 12));
    let mut b = position(2, (21, 22));
    take(&mut c, &mut a, Said { price: 10.0, time: 0.0 }, &flat(10.0)).unwrap();
    assert_eq!(take(&mut c, &mut b, Said { price: 10.0, time: 0.0 }, &flat(10.0)), Err(No::NotFree));
    assert_eq!(take(&mut d, &mut a, Said { price: 10.0, time: 0.0 }, &flat(10.0)), Err(No::Backed));
    // The other position cannot have it paid.
    b.cover = Some(1);
    assert_eq!(pay(&mut c, &b, Said { price: 12.0, time: 100.0 }, &flat(12.0)), Err(No::NotThisPosition));
    let (_, v) = pay(&mut c, &a, Said { price: 12.0, time: 100.0 }, &flat(12.0)).unwrap();
    assert!(v > 0.0);
    assert_eq!(pay(&mut c, &a, Said { price: 8.0, time: 200.0 }, &flat(8.0)), Err(No::Spent));
    // A cover of the position, over any number of jumps either way, pays at most once.
    let mut g = Rng(0xb12);
    for _ in 0..2_000 {
        let mut c = cover(1, Kind::Position, 40.0);
        let mut a = position(1, (11, 12));
        take(&mut c, &mut a, Said { price: 10.0, time: 0.0 }, &flat(10.0)).unwrap();
        let mut payments = 0;
        for k in 0..20 {
            let pe = 10.0 * (0.8 + 0.4 * g.unit());
            if let Ok((_, v)) = pay(&mut c, &a, Said { price: pe, time: 100.0 + k as f64 }, &flat(pe)) {
                if v > 0.0 {
                    payments += 1;
                }
            }
        }
        assert!(payments <= 1);
    }
}

/// Two positions of the same two users, one each way: at a jump either way both covers pay. Each pays within its own
/// bound; the pair has bought two capped options on the price's move, which is what each is priced as.
#[test]
fn two_bilateral_positions_one_each_way() {
    let (x, y) = (11u32, 12u32);
    let mut g = Rng(0x2e_a7);
    let (mut both, mut total, mut bounds) = (0, 0.0, 0.0);
    for _ in 0..10_000 {
        let mut c1 = cover(1, Kind::Position, 40.0);
        let mut c2 = cover(2, Kind::Position, 40.0);
        let mut a1 = position(1, (x, y));
        let mut a2 = position(2, (y, x));
        take(&mut c1, &mut a1, Said { price: 10.0, time: 0.0 }, &flat(10.0)).unwrap();
        take(&mut c2, &mut a2, Said { price: 10.0, time: 0.0 }, &flat(10.0)).unwrap();
        let pe = 10.0 * (0.85 + 0.30 * g.unit());
        let b = bound(&c1, pe) + bound(&c2, pe);
        let r1 = pay(&mut c1, &a1, Said { price: pe, time: 100.0 }, &flat(pe)).map(|v| v.1).unwrap_or(0.0);
        let r2 = pay(&mut c2, &a2, Said { price: pe, time: 100.0 }, &flat(pe)).map(|v| v.1).unwrap_or(0.0);
        assert!(r1 + r2 <= b + 1e-9);
        if r1 > 0.0 && r2 > 0.0 {
            both += 1;
        }
        total += r1 + r2;
        bounds += b;
    }
    assert!(both > 0);
    println!("a flat pair with two reserve-backed positions, one each way: both covers paid at {both} of 10,000 end prices; paid {total:.0} KAS, the bounds {bounds:.0}");
}

/// A cover on a position handed on: carried beside the hand-over it pays the newcomer; not carried, it pays nobody.
#[test]
fn a_cover_on_a_position_handed_on() {
    for carry in [true, false] {
        let mut c = cover(1, Kind::Position, 40.0);
        let mut a = position(1, (11, 12));
        take(&mut c, &mut a, Said { price: 10.0, time: 0.0 }, &flat(10.0)).unwrap();
        hand_over(&mut a, &mut c, 0, 31, carry);
        let r = pay(&mut c, &a, Said { price: 11.0, time: 100.0 }, &flat(11.0));
        if carry {
            assert_eq!(r.map(|v| v.0), Ok(31));
        } else {
            assert_eq!(r, Err(No::Keys));
            // Nor the one that left: it is no side of the position any more.
            let mut old = a;
            old.keys = (11, 12);
            old.cover = Some(99);
            assert_eq!(pay(&mut c, &old, Said { price: 11.0, time: 100.0 }, &flat(11.0)), Err(No::NotThisPosition));
        }
    }
}

/// A quorum that lies (its price makes every loser bust) and the bucket: what leaves the reserve in so many epochs is
/// no more than the burst and a refill an epoch, and never more than the caps it reached. The same bucket makes
/// honest winners wait at a true jump, since every cover of a way pays at once.
#[test]
fn a_lying_quorum_and_the_bucket() {
    let caps = vec![4.0; 100];
    let mut s = Reserve::new(400.0, 12.0, 0.6); // 3 % and 0.15 % an epoch of the caps (15.29's numbers)
    s.write(&caps).unwrap();
    assert!(s.write(&[0.1]).is_err(), "no cap more than the coins hold");
    let lie = |_t: f64| 12.0;
    let mut out = 0.0;
    let mut covers: Vec<(Cover, Position)> = (0..100)
        .map(|i| {
            let mut c = cover(i, Kind::Position, 4.0);
            let mut a = position(i, (1000 + i, 2000 + i));
            take(&mut c, &mut a, Said { price: 10.0, time: 0.0 }, &flat(10.0)).unwrap();
            (c, a)
        })
        .collect();
    for (c, a) in covers.iter_mut() {
        let (_, v) = pay(c, a, Said { price: 12.0, time: 100.0 }, &lie).unwrap();
        assert_eq!(v, 4.0);
        out += s.claim(4.0, v);
        assert!(s.holds());
    }
    let mut epochs = 0;
    while s.owed > 1e-9 {
        epochs += 1;
        out += s.epoch();
        assert!(out <= 12.0 + 0.6 * epochs as f64 + 1e-9);
        assert!(s.holds());
        if epochs == 156 {
            println!("a lie of thirteen hours (156 epochs) took {out:.1} KAS of 400 of caps ({:.0} %)", out / 4.0);
        }
    }
    println!("the lie took all 400 only after {epochs} epochs ({:.0} hours); never more than the caps it reached", epochs as f64 / 12.0);
    assert!((out - 400.0).abs() < 1e-6);
    // An honest jump that pays half the caps at once: the last winner waits.
    let wait = ((200.0 - 12.0) / 0.6f64).ceil();
    println!("an honest jump paying half the caps: the last winner is paid after {wait} epochs ({:.0} hours) with that bucket", wait / 12.0);
}

/// The requirement under the objects: over random writings, withdraws, takings, payments and lapses, the reserve holds
/// every cap alive and every claim, so every cover taken is paid what it is owed.
#[test]
fn the_requirement_holds_whatever_the_owner_does() {
    let mut g = Rng(0x2e9_0e);
    for _ in 0..200 {
        let mut s = Reserve::new(100.0 + 900.0 * g.unit(), 1e12, 1e12);
        let mut book: Vec<(Cover, Position)> = Vec::new();
        let mut paid_owed = 0.0;
        for step in 0..400 {
            match g.next() % 5 {
                0 => {
                    let cap = 1.0 + 30.0 * g.unit();
                    if s.write(&[cap]).is_ok() {
                        let n = book.len() as u32;
                        book.push((cover(n, Kind::Position, cap), position(n, (10_000 + n, 20_000 + n))));
                    }
                }
                1 => {
                    let x = 200.0 * g.unit();
                    let before = s.coins;
                    if s.draw(x).is_err() {
                        assert_eq!(s.coins, before);
                    }
                }
                2 => {
                    if let Some((c, a)) = book.iter_mut().find(|(c, _)| c.state == State::Free) {
                        let _ = take(c, a, Said { price: 10.0, time: step as f64 }, &flat(10.0));
                    }
                }
                3 => {
                    let pe = 10.0 * (0.8 + 0.4 * g.unit());
                    if let Some((c, a)) = book.iter_mut().find(|(c, _)| matches!(c.state, State::Attached(_))) {
                        let cap = c.cap;
                        if let Ok((_, v)) = pay(c, a, Said { price: pe, time: 1e6 }, &flat(pe)) {
                            if v > 0.0 {
                                s.claim(cap, v);
                                paid_owed += v;
                            }
                        }
                    }
                }
                _ => {
                    if let Some((c, _)) = book.iter_mut().find(|(c, _)| c.state == State::Free) {
                        c.state = State::Lapsed;
                        s.lapse(c.cap);
                    }
                }
            }
            assert!(s.holds(), "the reserve holds every cap alive and every claim");
            assert!(s.owed <= 1e-9, "with no bucket to wait on, every claim is paid at once");
        }
        let _ = paid_owed;
    }
}
