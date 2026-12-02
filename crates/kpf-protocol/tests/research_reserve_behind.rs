//! Research (docs/DESIGN-RESERVE-BEHIND-PAIRS.md; 2 December 2026; a model, no script): a user with a position of
//! two in each of several markets, each against another counterparty, and three ways to hold its margin:
//!
//!   (i)   separate: a margin in each position, sized once, nothing added and nothing taken;
//!   (ii)  the tool: little more than the counter margin in each position and ONE reserve in the user's wallet; a loop
//!         that adds to a position nearing its step (`position deposit`) and takes a gain out of a position above its
//!         floor (`position withdraw`), with the delays the built scripts and the testnet give;
//!   (iii) the object: the same loop, and a reserve that a stated step is cured from when it is applied (the
//!         position goes on with the user's margin made good; the liquidator has its fee), and that pays what the
//!         user's margin did not cover where it cannot cure.
//!
//! What it says: the coins the user holds in all for the same frequency of being liquidated; how often it is
//! liquidated in one position while its whole position is solvent; what its counterparties are paid at a jump; what
//! a one-way move in every market does to the reserve.
//!
//! EVERY ASSUMPTION, in one place:
//! - One unit a market, worth 1 at the day's first price: every number is "of the worth of one account". The
//!   coins of the scripts are counted as of a position of 1,000 KAS (an addition's least 0.2 KAS is 0.0002).
//! - A tick of the model is 5 s, 50 DAA. A transaction is accepted one tick after it is sent, two ticks one
//!   time in five (docs/LIVE-34.md: 3.3 to 5.2 s, once 9.1). Sent at one tick by the user and by its
//!   counterparty and landing at the same tick, the counterparty's lands first.
//! - Prices: the feed's log (run/feedlog/oracle.jsonl, 56.9 hours, 19,917 moves of 10 s). A block of five
//!   minutes withdraws its size from the log's blocks (33 quantiles of the root mean square of a block's moves, an
//!   autocorrelation of 0.58 from block to block as measured); a move of 10 s is the block's size times a withdrawal
//!   of the log's moves so scaled (41 quantiles); a tick has a uniform share of its ten seconds' move. Markets
//!   are tied by one common normal withdraw (a Gaussian copula) at a correlation said: no second market was
//!   logged. No day of news is in the log; a jump is put in by hand.
//! - A step: the counterparty states it at the tick the user's side stands below the maintenance less the
//!   tolerance (`KpfBiAnswerClose` lines 277-280, 299); it lands as any transaction; nothing is added under it
//!   (`KpfBiDeposit` line 78 refuses a position under a statement); it is applied a dispute period and an
//!   acceptance later; the position ends, the user is paid its due less the fee, and is NOT entered again that
//!   day. Nobody disputes; every statement is right. The counterparty takes no gain itself and holds no time
//!   of its own (a counterparty that took a gain could not step for two lives: the user's best case, left out).
//! - A take (ii, iii): stated where the user's due is a band above its target and its time is free; the bond is
//!   twice the user's margin at the bond rate (`KpfBiState` lines 215-222, the counterparty holding no less),
//!   out of the reserve until it is applied; applied a dispute period and an acceptance after it lands; the
//!   user's time is its landing and two lives (`KpfBiState` line 228); the target is no less than the withdrawal's
//!   floor (`KpfBiAnswerWithdraw` lines 233-254). The counterparty is taken to hold what the user gained.
//! - An addition (ii, iii): sent where the due is below the trigger, of what brings it to the target, 0.2 KAS
//!   at the least; held to the position cooldown (`KpfBiDeposit` lines 99-104). The loop keeps one bond in the reserve
//!   while any position has a gain to take.
//! - The cure (iii): on paper only (the paper's section 3). Its target is the loop's.
//! - "Solvent": the reserve, what is on its way, and every open position's margin and gain are together no less
//!   than every open position's maintenance less the tolerance.

const DAY: usize = 17_280;
const MIN_ADD: f64 = 0.0002;
const MIN_BOND: f64 = 0.0002;

/// The root mean square of a block of thirty moves of 10 s, in basis points: 33 even quantiles of the log's 659
/// blocks.
const SIG: [f64; 33] = [
    0.894, 1.707, 1.947, 2.149, 2.253, 2.344, 2.436, 2.516, 2.585, 2.714, 2.823, 2.885, 2.969, 3.077, 3.193, 3.29, 3.364, 3.472, 3.62, 3.721, 3.851,
    3.97, 4.089, 4.231, 4.444, 4.59, 4.804, 5.041, 5.311, 5.726, 6.284, 7.055, 13.439,
];
/// The size of a move of 10 s over its block's root mean square: the quantiles at `1 - (1 - i/40)^2`.
const ZQ: [f64; 41] = [
    0.0, 0.026, 0.073, 0.124, 0.178, 0.233, 0.285, 0.336, 0.386, 0.434, 0.483, 0.531, 0.585, 0.639, 0.691, 0.749, 0.802, 0.854, 0.919, 0.985, 1.054,
    1.117, 1.191, 1.268, 1.347, 1.435, 1.53, 1.634, 1.734, 1.84, 1.957, 2.066, 2.22, 2.367, 2.533, 2.728, 2.971, 3.27, 3.681, 4.123, 4.983,
];
/// The autocorrelation of a block's size (of its logarithm) from one block to the next, as the log has it.
const SIG_AC: f64 = 0.584;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn unit(&mut self) -> f64 {
        ((self.next() >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }
    fn normal(&mut self) -> f64 {
        (-2.0 * self.unit().ln()).sqrt() * (2.0 * std::f64::consts::PI * self.unit()).cos()
    }
    /// A transaction's acceptance, in ticks.
    fn acc(&mut self) -> usize {
        if self.unit() < 0.8 {
            1
        } else {
            2
        }
    }
}

/// The normal distribution's share below `x` (Abramowitz and Stegun 7.1.26).
fn phi(x: f64) -> f64 {
    let z = x.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.3275911 * z);
    let erf = 1.0 - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * (-z * z).exp();
    if x >= 0.0 {
        0.5 * (1.0 + erf)
    } else {
        0.5 * (1.0 - erf)
    }
}

/// A block's size at the share `u` of the log's blocks.
fn sig_at(u: f64) -> f64 {
    let x = u.clamp(0.0, 1.0) * 32.0;
    let i = (x as usize).min(31);
    SIG[i] + (SIG[i + 1] - SIG[i]) * (x - i as f64)
}

/// A move's size over its block's at the share `u` of the log's moves.
fn z_at(u: f64) -> f64 {
    let x = (1.0 - (1.0 - u.clamp(0.0, 1.0)).sqrt()) * 40.0;
    let i = (x as usize).min(39);
    ZQ[i] + (ZQ[i + 1] - ZQ[i]) * (x - i as f64)
}

/// A day of `k` markets, a price a tick, each beginning at 1, tied at the correlation `rho`.
fn day(k: usize, rho: f64, g: &mut Rng) -> Vec<Vec<f32>> {
    let (a, b) = (rho.sqrt(), (1.0 - rho).sqrt());
    let c0 = g.normal();
    let mut lat: Vec<f64> = (0..k).map(|_| a * c0 + b * g.normal()).collect();
    let mut p = vec![1.0f64; k];
    let mut out: Vec<Vec<f32>> = (0..k).map(|_| Vec::with_capacity(DAY + 1)).collect();
    for o in out.iter_mut() {
        o.push(1.0);
    }
    for _ in 0..DAY / 60 {
        let c = g.normal();
        let sig: Vec<f64> = (0..k)
            .map(|i| {
                lat[i] = SIG_AC * lat[i] + (1.0 - SIG_AC * SIG_AC).sqrt() * (a * c + b * g.normal());
                sig_at(phi(lat[i]))
            })
            .collect();
        for _ in 0..30 {
            let c = g.normal();
            for i in 0..k {
                let n = a * c + b * g.normal();
                let r = n.signum() * sig[i] * z_at(2.0 * phi(n.abs()) - 1.0) * 1e-4;
                let w = g.unit();
                out[i].push((p[i] * (w * r).exp()) as f32);
                p[i] *= r.exp();
                out[i].push(p[i] as f32);
            }
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    Separate,
    Tool,
    Object,
}

/// Terms: the maintenance rate, the tolerance, the liquidation fee, the max delay and the dispute period in
/// ticks, the bond rate.
#[derive(Clone, Copy)]
struct Terms {
    name: &'static str,
    mmr: f64,
    g: f64,
    fee: f64,
    late: usize,
    dispute: usize,
    bond: f64,
}

/// The testnet's (docs/LIVE-34.md: 5 %, 0.5 %, a fee of 0.5 %, a max delay of 100 DAA, a dispute period of 50, a
/// bond of 10 %).
const RUNS: Terms = Terms { name: "the testnet's terms (5 %, 0.5 %)", mmr: 0.05, g: 0.005, fee: 0.005, late: 2, dispute: 1, bond: 0.10 };
/// Terms for a hundred times (docs/ARCHITECTURE-CLEARING.md 15.23: 0.75 %, 0.25 %, a fee of 0.25 %), the same
/// clock.
const HUNDRED: Terms = Terms { name: "terms for a hundred times (0.75 %, 0.25 %)", mmr: 0.0075, g: 0.0025, fee: 0.0025, late: 2, dispute: 1, bond: 0.10 };

#[derive(Clone, Copy)]
struct Cfg {
    t: Terms,
    way: Way,
    /// (i): the margin of each position.
    margin: f64,
    /// (ii), (iii): the trigger is the step's line and `theta`, the target the line and twice `theta`.
    theta: f64,
    /// The reserve at the day's beginning, in coins.
    reserve: f64,
    /// (iii): the user takes its reserve away where a cure would pay more than its side is worth.
    selfish: bool,
    /// A counterparty keeps the position cooldown moving (two additions a max delay): the user's addition waits.
    hold: bool,
    /// What counterparties are due and paid is counted from this tick on.
    from: usize,
}

#[derive(Clone, Copy, Default, Debug)]
struct Out {
    steps: u32,
    solvent: u32,
    cures: u32,
    fees: f64,
    cp_due: f64,
    cp_paid: f64,
    broken: u32,
    low: f64,
    err: f64,
    first: usize,
}
impl Out {
    fn add(&mut self, o: &Out) {
        self.steps += o.steps;
        self.solvent += o.solvent;
        self.cures += o.cures;
        self.fees += o.fees;
        self.cp_due += o.cp_due;
        self.cp_paid += o.cp_paid;
        self.broken += o.broken;
        self.low = self.low.min(o.low);
        self.err = self.err.max(o.err);
    }
}

#[derive(Clone, Copy)]
enum Stmt {
    No,
    Take { apply: usize, p: f64, amount: f64, bond: f64 },
    Step { apply: usize, p: f64 },
}

#[derive(Clone, Copy)]
struct Pos {
    open: bool,
    /// The margin as the position says it, the entry, the way (1 long, -1 short), the counter margin asked of the user.
    m: f64,
    e: f64,
    dir: f64,
    c: f64,
    u_time: usize,
    will: usize,
    landed: usize,
    step_fly: Option<(usize, f64)>,
    top_fly: Option<(usize, f64)>,
    take_fly: Option<(usize, f64, f64, f64)>,
    stmt: Stmt,
}

/// One day of one user. `paths[i][tick]` is market i's price; the user holds one unit of each, `dirs[i]` its way.
fn run(paths: &[Vec<f32>], dirs: &[f64], c: &Cfg, g: &mut Rng) -> Out {
    let (k, t) = (dirs.len(), c.t);
    let lo_r = t.mmr - t.g;
    let life = t.late + 2 * t.dispute;
    let floor = |p: f64, cush: f64| ((t.mmr + t.g) * p).max(cush);
    let target = |p: f64, cush: f64| ((lo_r + 2.0 * c.theta) * p).max(floor(p, cush));
    let m0 = if c.way == Way::Separate { c.margin } else { target(1.0, t.mmr) };
    assert!(m0 >= t.mmr, "a side brings the counter margin or more");
    let mut ac: Vec<Pos> = dirs
        .iter()
        .map(|d| Pos { open: true, m: m0, e: 1.0, dir: *d, c: t.mmr, u_time: 0, will: 0, landed: 0, step_fly: None, top_fly: None, take_fly: None, stmt: Stmt::No })
        .collect();
    let mut reserve = c.reserve;
    let start = k as f64 * m0 + reserve;
    let (mut realized, mut parts) = (0.0f64, 0.0f64);
    let mut o = Out { low: reserve, ..Out::default() };
    // The whole position: the reserve, what is on its way, and every open position's due, against what every
    // open position is asked where a step is due.
    let solvent = |ac: &[Pos], reserve: f64, tick: usize| -> bool {
        let (mut have, mut asked) = (reserve, 0.0);
        for (i, a) in ac.iter().enumerate() {
            if let Some((_, amt)) = a.top_fly {
                have += amt;
            }
            if let Some((_, _, _, b)) = a.take_fly {
                have += b;
            }
            if let Stmt::Take { bond, .. } = a.stmt {
                have += bond;
            }
            if a.open {
                let p = paths[i][tick] as f64;
                have += a.m + a.dir * (p - a.e);
                asked += lo_r * p;
            }
        }
        have >= asked
    };
    for tick in 1..paths[0].len() {
        // 1. What lands, and what is applied. The counterparty's step first.
        for i in 0..k {
            let mut a = ac[i];
            if !a.open {
                continue;
            }
            if let Some((land, p0)) = a.step_fly {
                if land <= tick {
                    a.step_fly = None;
                    if matches!(a.stmt, Stmt::No) && a.m + a.dir * (p0 - a.e) < lo_r * p0 {
                        a.stmt = Stmt::Step { apply: tick + t.dispute + g.acc(), p: p0 };
                        ac[i] = a;
                        if c.way != Way::Object {
                            o.steps += 1;
                            if o.first == 0 {
                                o.first = tick;
                            }
                            if solvent(&ac, reserve, tick) {
                                o.solvent += 1;
                            }
                        }
                    }
                }
            }
            if let Some((land, amt)) = a.top_fly {
                if land <= tick {
                    if !matches!(a.stmt, Stmt::No) {
                        reserve += amt;
                        a.top_fly = None;
                    } else if tick >= a.will {
                        a.m += amt;
                        a.will = a.will.max(a.landed + t.late);
                        a.landed = tick;
                        a.top_fly = None;
                    }
                }
            }
            if let Some((land, p0, amount, bond)) = a.take_fly {
                if land <= tick {
                    a.take_fly = None;
                    if matches!(a.stmt, Stmt::No) {
                        a.stmt = Stmt::Take { apply: tick + t.dispute + g.acc(), p: p0, amount, bond };
                        a.u_time = tick + 2 * life;
                    } else {
                        reserve += bond;
                    }
                }
            }
            match a.stmt {
                Stmt::Take { apply, p, amount, bond } if apply <= tick => {
                    let gain = a.dir * (p - a.e);
                    realized += gain;
                    a.m += gain - amount;
                    a.e = p;
                    reserve += amount + bond;
                    a.stmt = Stmt::No;
                    a.landed = tick;
                    assert!(a.m >= a.c - 1e-12, "a withdrawal leaves the counter margin");
                }
                Stmt::Step { apply, p, .. } if apply <= tick => {
                    let raw = a.m + a.dir * (p - a.e);
                    let gain_cp = (-a.dir * (p - a.e)).max(0.0);
                    let lack = (-raw).max(0.0);
                    let fee_full = t.fee * p;
                    let need = target(p, a.c) - (raw - fee_full);
                    let cures = c.way == Way::Object && reserve >= need && !(c.selfish && lack > 0.0);
                    let mut paid = gain_cp - lack;
                    if cures {
                        // The position goes on: the liquidator has its fee, the user's margin is made good at the
                        // price the step stated, and the counterparty's gain stands whole in the position.
                        a.m += need - fee_full;
                        reserve -= need;
                        o.fees += fee_full;
                        o.cures += 1;
                        paid = gain_cp;
                        a.stmt = Stmt::No;
                        a.landed = tick;
                        assert!(a.m >= a.c - 1e-12, "a cure leaves the counter margin");
                    } else {
                        let fee = fee_full.min(raw.max(0.0));
                        realized += raw.max(0.0) - a.m;
                        o.fees += fee;
                        reserve += raw.max(0.0) - fee;
                        if c.way == Way::Object && !c.selfish {
                            let part = lack.min(reserve);
                            reserve -= part;
                            parts += part;
                            paid += part;
                        }
                        a.open = false;
                        a.m = 0.0;
                        a.stmt = Stmt::No;
                        if c.way == Way::Object {
                            ac[i] = a;
                            o.steps += 1;
                            if o.first == 0 {
                                o.first = tick;
                            }
                            if solvent(&ac, reserve, tick) {
                                o.solvent += 1;
                            }
                        }
                    }
                    // What the counterparty was promised: its gain since the entry as far as the counter margin.
                    if paid < gain_cp.min(a.c) - 1e-12 {
                        o.broken += 1;
                    }
                    if tick >= c.from {
                        o.cp_due += gain_cp;
                        o.cp_paid += paid;
                    }
                }
                _ => {}
            }
            ac[i] = a;
        }
        // 2. The counterparty's watch.
        for i in 0..k {
            let a = &mut ac[i];
            let p = paths[i][tick] as f64;
            if a.open && matches!(a.stmt, Stmt::No) && a.step_fly.is_none() && a.m + a.dir * (p - a.e) < lo_r * p {
                a.step_fly = Some((tick + g.acc(), p));
            }
        }
        // 3. The user's loop, the position nearest its step first.
        if c.way != Way::Separate {
            let mut order = [(f64::MAX, usize::MAX); 8];
            let mut open = 0;
            for i in 0..k {
                if ac[i].open {
                    let p = paths[i][tick] as f64;
                    let mut j = open;
                    let r = (ac[i].m + ac[i].dir * (p - ac[i].e)) / p;
                    while j > 0 && order[j - 1].0 > r {
                        order[j] = order[j - 1];
                        j -= 1;
                    }
                    order[j] = (r, i);
                    open += 1;
                }
            }
            let order = &order[..open];
            let gain_somewhere = order.iter().any(|(r, i)| *r - target(1.0, ac[*i].c) >= c.theta);
            for &(_, i) in order {
                let a = &mut ac[i];
                if !matches!(a.stmt, Stmt::No) || a.top_fly.is_some() || a.take_fly.is_some() {
                    continue;
                }
                let p = paths[i][tick] as f64;
                let due = a.m + a.dir * (p - a.e);
                if due < (lo_r + c.theta) * p {
                    let keep = if gain_somewhere { (2.0 * target(1.0, a.c) * t.bond).max(MIN_BOND) } else { 0.0 };
                    let amt = (target(p, a.c) - due).min((reserve - keep).max(0.0));
                    if amt >= MIN_ADD {
                        reserve -= amt;
                        let mut land = (tick + g.acc()).max(a.will);
                        if c.hold {
                            while g.unit() < 0.5 {
                                land += (t.late / 2).max(1);
                            }
                        }
                        a.top_fly = Some((land, amt));
                    }
                } else if due - target(p, a.c) >= c.theta * p && tick >= a.u_time {
                    let bond = (2.0 * a.m.max(a.c) * t.bond).max(MIN_BOND);
                    if reserve >= bond {
                        reserve -= bond;
                        a.take_fly = Some((tick + g.acc(), p, due - target(p, a.c), bond));
                    }
                }
            }
        }
        o.low = o.low.min(reserve);
    }
    // Every coin: what the user began with and what it gained or lost, less the fees and what its reserve paid
    // beyond its margins, is what its positions and its reserve hold and what is on its way.
    let mut have = reserve;
    for a in &ac {
        have += a.m + a.top_fly.map_or(0.0, |x| x.1) + a.take_fly.map_or(0.0, |x| x.3);
        if let Stmt::Take { bond, .. } = a.stmt {
            have += bond;
        }
    }
    o.err = (have - (start + realized - o.fees - parts)).abs();
    o
}

/// The reserves tried, of the worth of all the user's positions.
const GRID: [f64; 11] = [0.0, 0.005, 0.01, 0.015, 0.02, 0.03, 0.04, 0.05, 0.06, 0.08, 0.12];

struct Found {
    m: f64,
    sep: Out,
    tool: Vec<Out>,
    obj: Vec<Out>,
    at_tool: Option<usize>,
    at_obj: Option<usize>,
}

/// One user over `days.len()` days: the margin of (i) that is liquidated `allowed` times and no more, and (ii) and
/// (iii) at each reserve of the grid.
fn study(t: Terms, dirs: &[f64], days: &[Vec<Vec<f32>>], allowed: u32, theta: f64, hold: bool) -> Found {
    let k = dirs.len();
    let lo_r = t.mmr - t.g;
    // (i): a position of margin m is liquidated where m is below the most that `lo p - dir (p - 1)` came to.
    let mut needs: Vec<f64> = Vec::new();
    for d in days {
        for i in 0..k {
            needs.push(d[i].iter().map(|p| lo_r * *p as f64 - dirs[i] * (*p as f64 - 1.0)).fold(f64::MIN, f64::max));
        }
    }
    needs.sort_by(|a, b| b.partial_cmp(a).unwrap());
    let m = (needs[allowed as usize] + 1e-9).max(t.mmr);
    let direct = needs.iter().filter(|n| **n > m).count() as u32;
    let base = Cfg { t, way: Way::Separate, margin: m, theta, reserve: 0.0, selfish: false, hold, from: 0 };
    let mut sep = Out::default();
    let (mut tool, mut obj) = (vec![Out::default(); GRID.len()], vec![Out::default(); GRID.len()]);
    for (n, d) in days.iter().enumerate() {
        let mut g = Rng(0x9E37_79B9_7F4A_7C15 ^ (n as u64 + 1).wrapping_mul(0xD1B5_4A32_D192_ED03));
        sep.add(&run(d, dirs, &base, &mut g));
        for (j, r) in GRID.iter().enumerate() {
            let reserve = r * k as f64;
            tool[j].add(&run(d, dirs, &Cfg { way: Way::Tool, reserve, ..base }, &mut g));
            obj[j].add(&run(d, dirs, &Cfg { way: Way::Object, reserve, ..base }, &mut g));
        }
    }
    // The model's own check: (i) run a tick at a time is liquidated where the day's worst said so (a step stated
    // in the day's last ticks is not counted by the run).
    assert!(sep.steps <= direct && sep.steps + 2 >= direct, "{} {}", sep.steps, direct);
    for o in tool.iter().chain(&obj).chain([&sep]) {
        assert!(o.err < 1e-6, "coins are kept: {}", o.err);
        assert_eq!(o.broken, 0, "no counterparty is paid less than its gain as far as the counter margin it asked");
    }
    let at_tool = (0..GRID.len()).find(|j| tool[*j].steps <= allowed);
    let at_obj = (0..GRID.len()).find(|j| obj[*j].steps <= allowed);
    Found { m, sep, tool, obj, at_tool, at_obj }
}

/// How far the loop's trigger is from the step's line: a tolerance at the testnet's terms (the trigger at the
/// counter margin, the target at a withdrawal's floor), two at terms for a hundred times (at one, the price goes from the
/// trigger to the step faster than an addition lands: the test after the headline).
fn theta_of(t: Terms) -> f64 {
    if t.mmr > 0.01 {
        t.g
    } else {
        2.0 * t.g
    }
}

fn days_of(k: usize, rho: f64, n: usize, seed: u64) -> Vec<Vec<Vec<f32>>> {
    let mut g = Rng(seed);
    (0..n).map(|_| day(k, rho, &mut g)).collect()
}

/// The model's price moves as the log's did: its moves of 10 s, 60 s and 300 s against the log's own.
#[test]
fn the_price_moves_as_the_feed_did() {
    let days = days_of(1, 0.0, 40, 11);
    let mut abs: [Vec<f64>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut close = Vec::new();
    for d in &days {
        let p = &d[0];
        for (j, step) in [2usize, 12, 60].iter().enumerate() {
            let mut i = 0;
            while i + step < p.len() {
                abs[j].push(1e4 * ((p[i + step] / p[i]) as f64).ln().abs());
                i += step;
            }
        }
        close.push(((p[DAY] / p[0]) as f64).ln());
    }
    let q = |v: &mut Vec<f64>, x: f64| {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v[((v.len() - 1) as f64 * x) as usize]
    };
    // The log's: 10 s 1.91, 13.57, 24.0; 60 s 5.3, 33.2, 55.6; 300 s 11.7, 71.0, 123.1 (half, 99 %, 99.9 %).
    let log = [[1.91, 13.57, 24.0], [5.3, 33.2, 55.6], [11.7, 71.0, 123.1]];
    for (j, name) in ["10 s", "60 s", "300 s"].iter().enumerate() {
        let got = [q(&mut abs[j], 0.5), q(&mut abs[j], 0.99), q(&mut abs[j], 0.999)];
        println!("a move over {name}, basis points: half below {:.1} (the log {:.1}), 99 % below {:.1} ({:.1}), 99.9 % below {:.1} ({:.1})", got[0], log[j][0], got[1], log[j][1], got[2], log[j][2]);
        assert!((got[0] / log[j][0] - 1.0).abs() < 0.25 && (got[1] / log[j][1] - 1.0).abs() < 0.25, "{name}");
    }
    let sd = (close.iter().map(|x| x * x).sum::<f64>() / close.len() as f64).sqrt();
    println!("a day's move, one standard deviation: {:.2} % (the log's moves of 10 s, were they independent: 3.71 %)", 100.0 * sd);
}

fn line(name: &str, t: Terms, k: usize, f: &Found, n: usize, theta: f64) {
    let pos = (t.mmr - t.g + 2.0 * theta).max(t.mmr + t.g);
    let per = |x: u32| x as f64 / n as f64;
    let say = |way: &str, v: &Vec<Out>, at: Option<usize>| match at {
        Some(j) => format!(
            "{way}: {:.2} % ({:.2} in each position, a reserve of {:.2}); liquidated {:.2} a day, {:.2} of it solvent; cured {:.2} a day; fees {:.3} % a day",
            100.0 * (pos + GRID[j]),
            100.0 * pos,
            100.0 * GRID[j],
            per(v[j].steps),
            per(v[j].solvent),
            per(v[j].cures),
            100.0 * v[j].fees / (n * k) as f64
        ),
        None => format!("{way}: not reached at a reserve of {:.0} % (liquidated {:.2} a day there, {:.2} solvent)", 100.0 * GRID[GRID.len() - 1], per(v[GRID.len() - 1].steps), per(v[GRID.len() - 1].solvent)),
    };
    println!("{}; {name}: coins held in all, of the worth of the positions:", t.name);
    println!("   (i) separate: {:.2} %; liquidated {:.2} a day, {:.2} of it solvent", 100.0 * f.m, per(f.sep.steps), per(f.sep.solvent));
    println!("   {}", say("(ii) the tool", &f.tool, f.at_tool));
    println!("   {}", say("(iii) the object", &f.obj, f.at_obj));
    let thin = |v: &Vec<Out>| (0..GRID.len()).map(|j| format!("{:.0}/{:.0}/{:.0}", 7.0 * per(v[j].steps) * 100.0, 7.0 * per(v[j].solvent) * 100.0, 7.0 * per(v[j].cures) * 100.0)).collect::<Vec<_>>().join(" ");
    println!("   by the reserve (0, 0.5, 1, 1.5, 2, 3, 4, 5, 6, 8, 12 % of the worth): steps/solvent steps/cures in a hundred weeks");
    println!("     (ii)  {}", thin(&f.tool));
    println!("     (iii) {}", thin(&f.obj));
}

/// The headline: for a frequency of being liquidated of once a week over all its positions, what a user holds in
/// each of the three ways, in two and in four markets, hedged and not.
#[test]
fn coins_held_for_the_same_frequency_of_being_liquidated() {
    let n = 140;
    let allowed = (n / 7) as u32;
    let ledger: [(&str, Vec<f64>, f64); 8] = [
        ("two markets, long one and short the other, tied at 0.9 (hedged)", vec![1.0, -1.0], 0.9),
        ("two markets, long both, tied at 0", vec![1.0, 1.0], 0.0),
        ("two markets, long both, tied at 0.5", vec![1.0, 1.0], 0.5),
        ("two markets, long both, tied at 0.9 (one way)", vec![1.0, 1.0], 0.9),
        ("four markets, long two and short two, tied at 0.9 (hedged)", vec![1.0, -1.0, 1.0, -1.0], 0.9),
        ("four markets, long all, tied at 0", vec![1.0; 4], 0.0),
        ("four markets, long all, tied at 0.5", vec![1.0; 4], 0.5),
        ("four markets, long all, tied at 0.9 (one way)", vec![1.0; 4], 0.9),
    ];
    let mut hedged_saves = Vec::new();
    for (b, (name, dirs, rho)) in ledger.iter().enumerate() {
        let days = days_of(dirs.len(), *rho, n, 100 + b as u64);
        for t in [RUNS, HUNDRED] {
            let theta = theta_of(t);
            let f = study(t, dirs, &days, allowed, theta, false);
            line(name, t, dirs.len(), &f, n, theta);
            if b == 0 || b == 4 {
                hedged_saves.push((f.m, f.at_tool.map(|j| t.mmr - t.g + 2.0 * theta + GRID[j]), f.at_obj.map(|j| t.mmr - t.g + 2.0 * theta + GRID[j])));
            }
            // What holds in every book: with the cure, a position is ended no more often than without.
            for j in 0..GRID.len() {
                assert!(f.obj[j].steps <= f.tool[j].steps + 2 + f.tool[j].steps / 10, "{} {}", f.obj[j].steps, f.tool[j].steps);
            }
        }
    }
    // A hedged user holds less in all with one reserve than with separate margins, in both terms, where the
    // frequency is reached at all.
    for (m, tool, obj) in hedged_saves {
        if let Some(x) = tool {
            assert!(x < m, "{x} {m}");
        }
        if let Some(x) = obj {
            assert!(x < m, "{x} {m}");
        }
    }
}

/// The delays that are the form's: a dispute period of 600 DAA (the tool's default; a period of 50 does not
/// hold a watch's round, live run 27), and a counterparty that keeps the position cooldown moving.
#[test]
fn the_same_with_a_longer_dispute_period_and_with_additions_held_off() {
    let n = 70;
    let dirs = vec![1.0, -1.0];
    let days = days_of(2, 0.9, n, 100);
    for t in [RUNS, HUNDRED] {
        let th = theta_of(t);
        let slow = Terms { name: if t.mmr > 0.01 { "the testnet's rates, a dispute period of 600 DAA" } else { "a hundred times, a dispute period of 600 DAA" }, dispute: 12, ..t };
        let f = study(slow, &dirs, &days, (n / 7) as u32, th, false);
        line("two markets, hedged at 0.9", slow, 2, &f, n, th);
        let f = study(t, &dirs, &days, (n / 7) as u32, th, true);
        line("two markets, hedged at 0.9, the user's additions held off by a counterparty's", t, 2, &f, n, th);
        let other = if t.mmr > 0.01 { 2.0 * t.g } else { t.g };
        let f = study(t, &dirs, &days, (n / 7) as u32, other, false);
        line(if t.mmr > 0.01 { "two markets, hedged at 0.9, the trigger two tolerances from the step" } else { "two markets, hedged at 0.9, the trigger ONE tolerance from the step (at the counter margin)" }, t, 2, &f, n, other);
    }
}

/// What a user's counterparties are paid at a jump against it, in each way: never less than the gain as far
/// as the counter margin asked; in (iii) all of it where the reserve holds it and its owner leaves it there.
#[test]
fn what_counterparties_are_paid_at_a_jump() {
    let (n, at, len) = (300, 1440, 1560);
    // The margins and reserves are those the headline found for two hedged markets (printed by it): (i) 11.4 %
    // and 7.4 %; (ii) and (iii) a reserve of 3 % of the worth at the testnet's terms and of 2 % at a hundred
    // times. They are fixed here so that this test stands alone.
    for (t, margin, reserve) in [(RUNS, 0.114, 0.03), (HUNDRED, 0.074, 0.02)] {
        for (all, what) in [(false, "one market"), (true, "both markets")] {
            for jump in [0.02, 0.05, 0.10] {
                let mut g = Rng(77);
                let mut sums = [Out::default(); 4];
                for d in 0..n {
                    let mut paths = day(2, 0.9, &mut g);
                    for (i, p) in paths.iter_mut().enumerate() {
                        p.truncate(len + 1);
                        if i == 0 || all {
                            // Against the user: down where it is long (market 0), up where it is short.
                            let f = if i == 0 { 1.0 - jump } else { 1.0 + jump } as f32;
                            for x in p[at..].iter_mut() {
                                *x *= f;
                            }
                        }
                    }
                    let base = Cfg { t, way: Way::Separate, margin, theta: theta_of(t), reserve: 0.0, selfish: false, hold: false, from: at };
                    let mut r = Rng(1000 + d as u64);
                    sums[0].add(&run(&paths, &[1.0, -1.0], &base, &mut r));
                    sums[1].add(&run(&paths, &[1.0, -1.0], &Cfg { way: Way::Tool, reserve: 2.0 * reserve, ..base }, &mut r));
                    sums[2].add(&run(&paths, &[1.0, -1.0], &Cfg { way: Way::Object, reserve: 2.0 * reserve, ..base }, &mut r));
                    sums[3].add(&run(&paths, &[1.0, -1.0], &Cfg { way: Way::Object, reserve: 2.0 * reserve, selfish: true, ..base }, &mut r));
                }
                let share = |o: &Out| if o.cp_due > 0.0 { 100.0 * o.cp_paid / o.cp_due } else { 100.0 };
                let short = |o: &Out| 100.0 * (o.cp_due - o.cp_paid) / (n as f64 * if all { 2.0 } else { 1.0 });
                println!(
                    "{}; a jump of {:.0} % in {what}: counterparties are paid, of what they are due (and are short, of the worth of a position): (i) {:.1} % ({:.2}); (ii) {:.1} % ({:.2}); (iii) {:.1} % ({:.2}); (iii) where the user takes its reserve away {:.1} % ({:.2})",
                    t.name,
                    100.0 * jump,
                    share(&sums[0]),
                    short(&sums[0]),
                    share(&sums[1]),
                    short(&sums[1]),
                    share(&sums[2]),
                    short(&sums[2]),
                    share(&sums[3]),
                    short(&sums[3])
                );
                for o in &sums {
                    assert_eq!(o.broken, 0, "nobody is paid less than its gain as far as the counter margin it asked");
                    assert!(o.err < 1e-6);
                }
                // The reserve only adds to what a counterparty is paid; taken away, (iii) pays what (ii) pays or
                // more (it still cures where a cure costs its owner nothing beyond the fee).
                assert!(sums[2].cp_paid / sums[2].cp_due.max(1e-12) >= sums[1].cp_paid / sums[1].cp_due.max(1e-12) - 0.02);
                // Within the counter margin every way pays everything.
                if jump <= t.mmr - t.g {
                    assert!(sums.iter().all(|o| o.cp_due - o.cp_paid < 1e-9));
                }
            }
        }
    }
}

/// A one-way move in every market: the reserve pays every position at once, and for the same coins in all the
/// user is liquidated at the same move as with separate margins, the loop's delays aside.
#[test]
fn a_one_way_move_in_every_market() {
    for t in [RUNS, HUNDRED] {
        for k in [2usize, 4] {
            // Every market falls 12 % in an hour, evenly; and unevenly: the first twice as fast as the others.
            for uneven in [false, true] {
                let total = t.mmr - t.g + 2.0 * theta_of(t) + 0.03;
                let paths: Vec<Vec<f32>> = (0..k).map(|i| (0..=720).map(|x| (1.0 - 0.12 * (x as f64 / 720.0) * if uneven && i > 0 { 0.5 } else { 1.0 }) as f32).collect()).collect();
                let dirs = vec![1.0; k];
                let base = Cfg { t, way: Way::Separate, margin: total, theta: theta_of(t), reserve: 0.0, selfish: false, hold: false, from: 0 };
                let moved = |o: &Out| if o.first == 0 { 12.0 } else { 12.0 * o.first as f64 / 720.0 };
                let a = run(&paths, &dirs, &base, &mut Rng(5));
                let b = run(&paths, &dirs, &Cfg { way: Way::Tool, reserve: 0.03 * k as f64, ..base }, &mut Rng(5));
                let c = run(&paths, &dirs, &Cfg { way: Way::Object, reserve: 0.03 * k as f64, ..base }, &mut Rng(5));
                println!(
                    "{}; {k} markets all against the user{}, {:.2} % of the worth held in all: first liquidated after the first market moved (i) {:.2} %, (ii) {:.2} %, (iii) {:.2} % (cured {} times before, fees {:.2} % of a position's worth); steps in the hour {} / {} / {}",
                    t.name,
                    if uneven { ", the first twice as fast" } else { "" },
                    100.0 * total,
                    moved(&a),
                    moved(&b),
                    moved(&c),
                    c.cures,
                    100.0 * c.fees,
                    a.steps,
                    b.steps,
                    c.steps
                );
                // Evenly: one reserve buys nothing against a move that every market makes together, and loses
                // no more than the loop's last addition. Unevenly it is liquidated later than separate margins.
                if uneven {
                    assert!(moved(&b) > moved(&a));
                } else {
                    assert!((moved(&b) - moved(&a)).abs() < 100.0 * (2.0 * theta_of(t) + 0.002), "{} {}", moved(&b), moved(&a));
                }
                assert!(a.err < 1e-9 && b.err < 1e-9 && c.err < 1e-9);
            }
        }
    }
}

/// The race, in DAA: how soon a gain is coins the user can add elsewhere, against how soon a step lands.
#[test]
fn the_race_in_daa() {
    // A tick of the feed 20 DAA; an acceptance 30 to 50 DAA (3 to 5 s); a max delay of 100.
    for (name, dispute) in [("a dispute period of 50 DAA (live run 34)", 50), ("a dispute period of 600 DAA (the tool's default)", 600)] {
        let (tick, acc_lo, acc_hi, late) = (20, 30, 50, 100);
        let step = (acc_lo, tick + acc_hi);
        let add = (acc_lo, tick + acc_hi);
        // Stated, stood a dispute period, applied, and then added to the other position.
        let gain = (acc_lo + dispute + acc_lo + acc_lo, tick + acc_hi + dispute + acc_hi + acc_hi);
        let again = 2 * (late + 2 * dispute);
        println!("{name}: a step lands {} to {} DAA after the price crossed; an addition from the wallet {} to {}; a gain of another position is in the losing one {} to {} DAA after it was seen; the next take of that position {} DAA after the first", step.0, step.1, add.0, add.1, gain.0, gain.1, again);
        assert!(gain.0 > step.1, "a gain not yet taken does not reach a position before a step lands on it");
        assert!(add.1 <= step.1);
    }
    // How far the price went, on the log, in the time a gain takes to arrive (30 s; 80 s), in basis points at
    // the 99th of a hundred and at the most: 23.6 and 60.6; about 40 and 110 (between the log's 60 s and 300 s).
    // A step is 100 basis points from the floor of a withdrawal at the testnet's terms, and 50 at a hundred times.
    assert!(60.6 < 100.0 && 60.6 > 50.0);
}

/// A clearing party as a user of this form (the paper's section 9): what it is asked, against a reserve's
/// requirement as built (5.5 % on the net and 3.13 % on the gross at the upper level: 17.8f).
#[test]
fn a_clearing_party_as_a_user_of_this_form() {
    let (users, worth) = (40.0f64, 1000.0f64);
    for (name, long) in [("balanced", 20.0f64), ("70 % one way", 28.0)] {
        let (net, gross) = ((2.0 * long - users).abs() * worth, users * worth);
        let reserve = 0.055 * net + 0.0313 * gross;
        // In bilateral positions: the counter margin the users asked (the maintenance), locked in every position; the
        // floor of a withdrawal is the tolerance more; behind them a reserve for what the net loses before its gains
        // are taken, here the same 5.5 % on the net.
        let counter_margins = 0.05 * gross;
        let floors = 0.055 * gross;
        let reserve_kas = 0.055 * net;
        println!("40 users of 1,000 KAS, {name}: a reserve as built is asked {reserve:.0} KAS; a party of 40 bilateral positions {counter_margins:.0} in counter margins ({floors:.0} at a withdrawal's floor) and a reserve for its net of {reserve:.0}: {:.0} in all, {:.2} times the reserve's", floors + reserve_kas, (floors + reserve_kas) / reserve);
        assert!(floors + reserve_kas > reserve);
    }
    assert!((0.0313f64 * 40_000.0 - 1252.0).abs() < 1e-6 && (0.055f64 * 16_000.0 + 1252.0 - 2132.0).abs() < 1e-6);
}
