//! The one model of `docs/DESIGN-WHOLE.md` (Part 2): the rules of `DESIGN-STATEMENT-HARDENING.md` (A) and of
//! `DESIGN-COMMITTEE-LIMITS.md` (C) TOGETHER, as their reviews (H1 to H12, K1 to K10) and the synthesis resolve
//! them, so that one set of numbers replaces the three the papers had. Research only: no script, no builder, no
//! crate of the workspace is used. Standard library alone; compiled and run by itself:
//! `rustc --edition 2021 --test -O research_whole.rs -o OUT.exe && OUT.exe --nocapture`.
//!
//! The rules modelled (each a named constant below):
//! - a least dispute period of 600 DAA in both forms (H1; `DESIGN-BILATERAL-REST.md` 3.4);
//! - a covered statement's bond no less than a FIFTH of what it takes (H2); a bilateral position's bond as built,
//!   twice the greater of the lesser margin and the counter margin at the template's rate, the rate 10 % at the least;
//! - a bond that is lost: half to the DISPUTER (H2, N4), half to the other party or burned, never to the fee
//!   pool (K1). At the worst for the victim the liar is itself the disputer and has that half back;
//! - a price point nobody answers: both bonds back on a user's own kinds (7, 8, 12, 13, 14; 2 to 4), the
//!   stater's time written (b4 as K3 narrowed it); at the stater's cost on kinds 5, 9, 11, 15;
//! - a payout limit on what a reserve PAYS: a share of what it holds at once and a share an hour, filled again by
//!   time and by coins received, withdraws inside (H4, H6). Three sizes are run; the middle one is the chosen.
//!
//! Assumptions, each where it is used: amounts in KAS as f64; times in seconds or epochs of 300 s; the feed's
//! path is the 680 epochs the hardening paper's model has (56.7 hours, no day of news); the honest flow is the
//! worst one (every gain taken out in its epoch); a liar is rational (it lies only where a lie is worth more
//! than nothing) and lies of a PRICE alone, which only a citation answers; a watcher's round, a dispute's
//! landing and a citation's time are the testnet's measures; a lying quorum's accomplice lands whatever it
//! sends. What a test asserts can fail; everything else is printed.
//!
//! The nine tests, and the question each answers: the watch and the committee against the least period; a liar
//! that lies blind, a day of it (as built, resolved, and under a silence); a liar that probes for a gap in the
//! watch; a quorum that lies for hours (the reserve's own coins, the users' margins, what leaves by no payer, the
//! stake that would make it whole); honest winners on the path's worst day and at a jump, by the payout limit's size
//! and the reserve; a silence and the claim of no price; a bilateral position under the same rules; one pot at a
//! jump; and the one set of numbers, with the reason the middle payout limit is the chosen.

#![allow(dead_code)]

/// The feed's price (`run/feedlog/oracle.jsonl`: 19,861 readings ten seconds apart, 56.7 hours to 2 December 2026,
/// a range of 8.2 %) on a grid of 300 s, each number the move of one epoch in tenths of a basis point.
const MOVES: [i32; 680] = [
    -38, -96, 130, -116, 17, 21, -21, 44, -69, -95, 186, 37, 12, 682, -13, -4, 23, -72, 253, -169,
    31, -12, -503, 297, 157, -303, 241, -117, -32, -247, 202, -254, 77, -64, 78, -113, 215, -108, 244, -209,
    24, -109, -20, -112, 143, -123, -312, -101, 106, -28, -1274, 229, -12, -21, 147, 197, -283, 75, 47, -124,
    114, 157, -87, 53, -490, -96, -66, 59, 124, -32, 84, 55, -22, -164, -94, -54, 59, 76, -77, 227,
    -13, -20, -168, -86, -3, -154, -239, -61, 12, -132, 204, -26, -120, 101, -51, -18, 65, 431, 158, 79,
    -45, -31, 3, 96, -116, -148, 72, -36, -128, -88, 145, -532, 70, 126, -71, -46, 38, 4, 134, -118,
    95, 75, 183, -37, -32, 134, 51, 70, -46, -13, -118, 150, 216, 19, 24, -66, -103, 201, 27, -78,
    -25, 12, 326, 189, -21, 88, 370, -243, 113, -26, 68, -178, 252, -107, 161, -52, 219, -67, -94, 130,
    -38, 47, 102, 77, 58, 0, 16, 954, 423, -178, 325, -444, -1018, -284, -233, -227, -48, 473, -132, 227,
    9, 33, 37, -214, -235, -20, -266, 54, 454, 410, 726, -986, -558, 139, 57, -91, 177, -75, -319, 4,
    -236, 329, -65, -107, 250, -138, -79, -123, -613, -139, -146, 126, 323, 26, -75, 100, -72, 233, -59, 236,
    -107, 112, -79, -67, -180, 24, -32, 259, 113, -214, -38, -139, 156, 55, 99, -151, 45, -18, -42, -428,
    144, 53, 83, -115, -57, -66, -53, 255, 247, 317, 368, 527, -327, 52, -394, -167, -182, -86, 88, 22,
    -31, -120, -128, 14, 256, 187, 231, -140, 23, -9, -109, 32, -133, -11, -152, -50, -56, 68, 60, -239,
    87, -57, 0, 108, -178, -33, 118, 54, 139, 7, 44, -13, 1, -160, -113, 76, 126, -3, 159, -374,
    194, -360, -1, 135, 120, 69, -179, 262, -91, -82, 18, -144, 55, 19, -16, 180, 134, 49, -89, -13,
    127, -190, -143, 100, 76, -277, 361, 110, -225, 161, 3, -98, -401, 245, -49, -160, 133, 137, -347, -255,
    -176, -17, 52, 188, -316, 291, -457, -95, 49, -371, -96, -9, -28, 106, -207, 156, 620, 163, -456, 399,
    -121, 24, 124, 251, 71, -104, -377, 96, 260, 194, -243, -113, -235, -16, -54, 58, -1, 83, 198, 18,
    -87, 19, 15, 214, -125, -318, 224, 13, -75, -102, 261, 143, 163, -2, -187, -280, 100, 16, 124, -77,
    13, -58, 54, 1, -13, 31, 201, -154, 20, 108, -169, -19, 89, 71, 1, -39, -86, 43, -53, 40,
    142, 17, -118, 117, -203, -260, -128, -62, 151, -147, -442, -167, 3, 110, -228, 114, -244, -109, 82, -112,
    75, -196, -109, -42, -286, -78, 243, 205, 96, -109, -130, 91, -281, -179, -107, 166, -216, 101, 163, -113,
    -305, -93, -306, -25, -146, 227, 228, -151, 114, 273, 304, 18, -94, 8, 44, -55, -41, 49, 710, -61,
    384, -691, -215, -696, 808, -45, -98, -221, -150, -350, -123, -13, -401, -449, 123, -312, 373, 118, 195, 25,
    -81, -38, -409, 26, 218, -121, -401, 98, -430, 162, 422, 194, 38, 246, -222, -36, -101, 151, -116, -142,
    101, 220, 178, 89, 83, 122, -36, -50, -352, -10, 462, 114, -13, -187, -5, 189, 49, 147, -290, 539,
    -9, -80, -69, 76, -137, 288, -22, 101, 16, 389, 153, -111, -219, -272, -39, 62, 4, -110, 74, 137,
    111, 225, -239, -107, 175, 102, 248, -71, -219, 199, 27, -53, 347, -201, 145, -41, 102, -22, -53, 49,
    -394, 195, 25, -62, -39, 28, -249, -103, -337, -82, 174, 210, -6, -144, 54, -156, 403, -38, -162, 224,
    284, 205, -160, 131, 87, 229, -124, -358, 87, 36, -195, 164, 151, 113, -93, 56, 8, -31, -211, -74,
    -6, 15, 77, 79, 5, 362, -194, -92, -192, -165, -189, -94, 177, -64, -35, 78, -186, 252, -97, -73,
    -204, 539, -351, -376, -91, 541, -671, -441, 184, -279, 55, 211, -320, 252, -287, -5, -307, 61, -261, -36,
    403, -232, 326, -137, 174, 17, 75, -177, 257, 121, 37, -262, 204, -67, 28, 206, -161, -112, -139, 120,
];

const EPOCH_S: f64 = 300.0;
const HOUR: usize = 12;
const DAY_S: f64 = 86_400.0;

// ---- The terms (ARCHITECTURE-CLEARING.md 15.18; DESIGN-COMMITTEE-LIMITS.md 4.1).
const LATENESS_S: f64 = 10.0;
/// The least dispute period: 600 DAA.
const PERIOD_S: f64 = 60.0;
const LIFE_S: f64 = LATENESS_S + 2.0 * PERIOD_S;
const LIVES_S: f64 = 2.0 * LIFE_S;
const BOND_RATE: f64 = 0.10;
const BOND_MIN: f64 = 0.2;
/// A statement or a dispute sent: about 0.007 KAS for 3.5 kB and the copy's 0.002 (`LIVE-34.md`; `ORACLE_FEE`).
const FEE_TX: f64 = 0.009;
/// A watcher's round, the time into it a statement is seen, a dispute's landing (15.18; live runs 26, 27), and the
/// worst round measured (H12: 51 s).
const ROUND_MIN_S: f64 = 17.0;
const ROUND_MAX_S: f64 = 35.0;
const ROUND_WORST_S: f64 = 51.0;
const SEE_S: f64 = 6.0;
const LAND_MIN_S: f64 = 4.0;
const LAND_MAX_S: f64 = 10.0;
/// A citation answered after its dispute: "about 40 s" (`LIVE-26.md`: 4.7 s, 20 s, 11.5 s), taken as 30 to 50.
const CITE_MIN_S: f64 = 30.0;
const CITE_MAX_S: f64 = 50.0;
/// The earliest verdict on a lying quorum (`DESIGN-COMMITTEE-LIMITS.md` 2.3).
const VERDICT_H: usize = 13;

// ---- A reserve's requirement and what an entry asks of a user (`reserve.rs` `need_of`; DESIGN-SHARD-SERVICES 3.1).
#[derive(Clone, Copy)]
struct Terms {
    name: &'static str,
    req_net: f64,
    req_gross: f64,
    ask: f64,
}
const RUNS: Terms = Terms { name: "the runs' terms", req_net: 0.055, req_gross: 0.0313, ask: 0.055 };
const HUNDRED: Terms = Terms { name: "a hundred times", req_net: 0.010, req_gross: 0.0025, ask: 0.010 };

// ---- The rules as resolved.
/// A covered statement's bond is no less than this share of what it takes (H2).
const SHARE: f64 = 0.20;
/// Of a bond that is lost, the disputer's part (H2, N4); the rest to the other party or burned (K1).
const TO_DISPUTER: f64 = 0.5;
/// The payout limit: at once and an hour, of what the reserve holds. The middle one is the chosen (H's last section).
const ALLOWANCES: [(f64, f64); 3] = [(0.05, 0.01), (0.10, 0.02), (0.15, 0.03)];
const CHOSEN: usize = 1;

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407) | 1)
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(2_685_821_657_736_338_717)
    }
    fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.f()
    }
}

// ================= 1. The watch against the least period =================

/// One watcher that runs: its dispute lands within `period` of the statement.
fn dispute_in_time(period: f64, round_max: f64, rng: &mut Rng, n: usize) -> f64 {
    let mut k = 0usize;
    for _ in 0..n {
        let round = rng.range(ROUND_MIN_S, round_max);
        if rng.range(0.0, round) + SEE_S + rng.range(LAND_MIN_S, LAND_MAX_S) <= period {
            k += 1;
        }
    }
    k as f64 / n as f64
}

/// A committee that speaks: its citation answers a price point within `period` of the dispute.
fn cited_in_time(period: f64, rng: &mut Rng, n: usize) -> f64 {
    let mut k = 0usize;
    for _ in 0..n {
        if rng.range(CITE_MIN_S, CITE_MAX_S) <= period {
            k += 1;
        }
    }
    k as f64 / n as f64
}

// ================= 2. A liar, a watcher and a committee, against a reserve =================

#[derive(Clone, Copy)]
struct Rules {
    /// The bond's share of what a statement takes.
    share: f64,
    /// Of a bond lost by an answer, what comes back to the liar (today: the answerer's half, H2; resolved: the
    /// disputer's half where the liar is the disputer, else nothing).
    back: f64,
    /// A price point nobody answers costs the stater its bond (today), or nothing (b4).
    lapse_costs: bool,
    allowance: Option<(f64, f64)>,
}

const BUILT: Rules = Rules { share: 0.0, back: 0.5, lapse_costs: true, allowance: None };

fn resolved(size: usize, liar_is_disputer: bool) -> Rules {
    Rules { share: SHARE, back: if liar_is_disputer { TO_DISPUTER } else { 0.0 }, lapse_costs: false, allowance: Some(ALLOWANCES[size]) }
}

fn bond(r: &Rules, pot: f64, take: f64) -> f64 {
    (pot * BOND_RATE).max(BOND_MIN).max(r.share * take)
}

/// What one lie of a price is worth: `pd` a dispute lands in time, `q` a citation answers it in time.
fn ev(r: &Rules, pd: f64, q: f64, take: f64, b: f64) -> f64 {
    let lapse = if r.lapse_costs { b } else { 0.0 };
    (1.0 - pd) * take - pd * (q * b * (1.0 - r.back) + (1.0 - q) * lapse) - FEE_TX
}

/// The least `pd` at which a lie that takes `take` and loses `lost` when caught is worth nothing.
fn break_even(take: f64, lost: f64) -> f64 {
    take / (take + lost)
}

fn refill(level: f64, held: f64, burst: f64, refill_h: f64) -> f64 {
    (level + refill_h / HOUR as f64 * held).min(burst * held)
}

/// A day of an attacker with `accounts` reserve-backed positions of `pot` against a reserve of `h0`: one lie a position
/// every two lives; each lie asks all the reserve lets out. What it says: the attacker's net and the reserve's loss.
fn day(r: &Rules, pd: f64, q: f64, h0: f64, pot: f64, positions: usize, rng: &mut Rng) -> (f64, f64) {
    let (burst, refill_h) = r.allowance.unwrap_or((1.0, 1.0));
    let mut held = h0;
    let mut level = burst * held;
    let (mut net, mut lost) = (0.0, 0.0);
    let per_epoch = positions as f64 * EPOCH_S / LIVES_S;
    let mut t = 0.0f64;
    for e in 0..(DAY_S / EPOCH_S) as usize {
        if e > 0 {
            level = refill(level, held, burst, refill_h);
        }
        t += per_epoch;
        while t >= 1.0 {
            t -= 1.0;
            let take = level.min(held);
            if take <= 1e-9 {
                break;
            }
            let b = bond(r, pot, take);
            if ev(r, pd, q, take, b) <= 0.0 {
                break;
            }
            net -= FEE_TX;
            if rng.f() < pd {
                if rng.f() < q {
                    net -= b * (1.0 - r.back);
                } else if r.lapse_costs {
                    net -= b;
                }
            } else {
                level -= take;
                held -= take;
                net += take;
                lost += take;
            }
        }
    }
    (net, lost)
}

/// A liar that does not lie blind: it PROBES for a gap in the watch. One position states a wrong statement of the
/// least bond every two lives; a probe that stands its max delay and period shows that nobody watches; a second
/// position then states the lie, which needs a max delay and a period more. The watch is down `gaps` times a day
/// for `gap_s` each and else disputes everything in time. A day's net, in expectation.
fn prober(r: &Rules, q: f64, h0: f64, gaps: f64, gap_s: f64, bond_min: f64) -> f64 {
    let probes = DAY_S / LIVES_S;
    let caught = probes * (1.0 - gaps * gap_s / DAY_S);
    let lapse = if r.lapse_costs { bond_min } else { 0.0 };
    let cost = probes * FEE_TX + caught * (q * bond_min * (1.0 - r.back) + (1.0 - q) * lapse);
    let need = 2.0 * (LATENESS_S + PERIOD_S);
    let found = ((gap_s - need) / LIVES_S).clamp(0.0, 1.0);
    let (burst, refill_h) = r.allowance.unwrap_or((1.0, 0.0));
    let left = (gap_s - need - LIVES_S / 2.0).max(0.0) / 3600.0;
    gaps * found * (burst + refill_h * left).min(1.0) * h0 - cost
}

// ================= 3. A quorum that lies for hours =================

/// What leaves a reserve of `h0` through its payers in `hours`, the accomplice asking every epoch all the payout limit
/// lets out and nothing being paid in. Of `h0`.
fn lie_of_hours(hours: usize, burst: f64, refill_h: f64) -> f64 {
    let mut held = 1.0f64;
    let mut level = burst;
    for e in 0..hours * HOUR {
        if e > 0 {
            level = refill(level, held, burst, refill_h);
        }
        let pay = level.min(held);
        level -= pay;
        held -= pay;
    }
    1.0 - held
}

/// The committee paper's payout limit: `a` of what the reserve holds a period of `period_h`; a lie touches
/// `ceil(T / P) + 1` periods (`DESIGN-COMMITTEE-LIMITS.md` 4.3).
fn lie_by_period(hours: f64, a: f64, period_h: f64) -> f64 {
    (a * ((hours / period_h).ceil() + 1.0)).min(1.0)
}

/// The same lie where the accomplice also steps honest users at the false price: user `i` is liquidated in the epoch
/// `when[i]` and its `margin[i]` is paid into the reserve (a step is anyone's, kind 9), which fills the payout limit
/// again as any coin received does (H6). Out, and in.
fn lie_with_steps(h0: f64, margins: &[f64], when: &[usize], hours: usize, burst: f64, refill_h: f64) -> (f64, f64) {
    let mut held = h0;
    let mut level = burst * held;
    let (mut out, mut inn) = (0.0, 0.0);
    for e in 0..hours * HOUR {
        if e > 0 {
            level = refill(level, held, burst, refill_h);
        }
        for (i, m) in margins.iter().enumerate() {
            if when[i] == e {
                // One step, then one payout: the coins received pass through as far as the burst lets them.
                held += m;
                inn += m;
                level = (level + m).min(burst * held);
                let pay = level.min(held);
                level -= pay;
                held -= pay;
                out += pay;
            }
        }
        let pay = level.min(held);
        level -= pay;
        held -= pay;
        out += pay;
    }
    (out, inn)
}

/// The largest move of the path over a dispute period of `epochs`, either way, and the median of the absolute moves.
fn window_moves(epochs: usize) -> (f64, f64, f64) {
    let mut v = Vec::new();
    let (mut most_up, mut most_down) = (0.0f64, 0.0f64);
    for s in 0..=MOVES.len() - epochs {
        let x: f64 = MOVES[s..s + epochs].iter().map(|m| *m as f64 / 100_000.0).sum();
        most_up = most_up.max(x);
        most_down = most_down.min(x);
        v.push(x.abs());
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (most_up, most_down, v[v.len() / 2])
}

// ================= 4. Honest winners against the payout limit =================

/// Honest payouts on the feed's path, the worst way (the hardening paper's `honest`, with the reserve at `k` times
/// its requirement): a gross worth of 1, the net `net`, the users long (1) or short (-1). The share of epochs in
/// which a payment waits, the longest wait in hours, the most that waits (of the reserve).
fn honest(net: f64, way: f64, burst: f64, refill_h: f64, k: f64) -> (f64, f64, f64) {
    let h0 = k * (net * RUNS.req_net + RUNS.req_gross);
    let mut held = h0;
    let mut level = burst * held;
    let mut queue = 0.0f64;
    let (mut waited, mut run, mut longest) = (0usize, 0usize, 0usize);
    let mut most = 0.0f64;
    for (i, m) in MOVES.iter().enumerate() {
        if i > 0 {
            level = refill(level, held, burst, refill_h);
        }
        let owed = net * way * (*m as f64) / 100_000.0;
        if owed < 0.0 {
            held += -owed;
            level = (level - owed).min(burst * held);
        } else {
            queue += owed;
        }
        let pay = queue.min(level).min(held);
        queue -= pay;
        level -= pay;
        held -= pay;
        if queue > 1e-12 {
            waited += 1;
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
        most = most.max(queue / h0);
    }
    (waited as f64 / MOVES.len() as f64, longest as f64 * EPOCH_S / 3600.0, most)
}

/// A reserve of users of one market: `longs` and `shorts` of `worth` each, each holding `margin` of its worth; the
/// reserve at `k` times its upper level.
#[derive(Clone, Copy)]
struct Book {
    longs: f64,
    shorts: f64,
    worth: f64,
    margin: f64,
    terms: Terms,
}

impl Book {
    fn gross(&self) -> f64 {
        (self.longs + self.shorts) * self.worth
    }
    fn requirement(&self) -> f64 {
        (self.longs - self.shorts).abs() * self.worth * self.terms.req_net + self.gross() * self.terms.req_gross
    }
}

struct Waits {
    due: f64,
    /// Of what winners are due: paid in the first epoch; hours until half, nine tenths and all of it is paid
    /// (none: not within sixty days); what is never paid (the reserve and the losers do not hold it).
    at_once: f64,
    half: Option<f64>,
    most: Option<f64>,
    all: Option<f64>,
    never: f64,
    /// What the jump asks of the reserve's own coins, of what it held.
    asks: f64,
}

/// A jump of `j` against the smaller side in one tick. Losers pay in what they hold; winners are paid through the
/// payout limit. `mixed`: the losers' notes and the winners' are applied in turn, so that what losers pay in passes
/// through (the best order); else all the losers' first, and the payout limit holds a burst (the worst).
fn jump(b: &Book, j: f64, k: f64, burst: f64, refill_h: f64, mixed: bool) -> Waits {
    let (winners, losers) = if b.longs >= b.shorts { (b.longs, b.shorts) } else { (b.shorts, b.longs) };
    let due = winners * j * b.worth;
    let inn = losers * (j.min(b.margin)) * b.worth;
    let h0 = k * b.requirement();
    let mut held = h0 + inn;
    let mut level = if mixed { burst * h0 + inn } else { burst * held };
    let mut queue = due;
    let mut paid = 0.0f64;
    let (mut half, mut most, mut all) = (None, None, None);
    let mut at_once = 0.0;
    let never = (due - h0 - inn).max(0.0);
    for e in 0..60 * 24 * HOUR {
        if e > 0 {
            level = refill(level, held, burst, refill_h);
        }
        let pay = queue.min(level).min(held);
        queue -= pay;
        level -= pay;
        held -= pay;
        paid += pay;
        let h = e as f64 / HOUR as f64;
        if e == 0 {
            at_once = paid / due;
        }
        if half.is_none() && paid >= 0.5 * due - 1e-9 {
            half = Some(h);
        }
        if most.is_none() && paid >= 0.9 * due - 1e-9 {
            most = Some(h);
        }
        if all.is_none() && queue <= 1e-9 {
            all = Some(h);
            break;
        }
    }
    Waits { due, at_once, half, most, all, never: never / due, asks: ((due - inn) / h0).max(0.0) }
}

fn hours(x: Option<f64>) -> String {
    match x {
        Some(h) if h == 0.0 => "at once".to_string(),
        Some(h) => format!("{:.1} h", h),
        None => "never".to_string(),
    }
}

// ================= 5. A bilateral position =================

/// The bond of a statement on a bilateral position (`KpfTChange2`; T29-7, T29-12): twice the greater of the lesser
/// margin and the counter margin asked of the stater, at the template's rate.
fn two_bond(mine: f64, theirs: f64, counter_margin: f64, rate: f64) -> f64 {
    (2.0 * mine.min(theirs).max(counter_margin) * rate).max(BOND_MIN)
}

// ================= The tests =================

#[test]
fn the_watch_and_the_committee_against_the_least_period() {
    let mut rng = Rng::new(3);
    println!("period | one watcher that runs disputes in time (round 17-35 s; round up to 51 s) | a citation answers in time");
    let mut at = Vec::new();
    for p in [5.0, 20.0, 40.0, 60.0, 90.0] {
        let a = dispute_in_time(p, ROUND_MAX_S, &mut rng, 100_000);
        let w = dispute_in_time(p, ROUND_WORST_S, &mut rng, 100_000);
        let c = cited_in_time(p, &mut rng, 100_000);
        println!("  {:>4} s ({:>3} DAA) | {:.3} | {:.3} | {:.3}", p, p * 10.0, a, w, c);
        at.push((a, w, c));
    }
    // 50 DAA (the period `DESIGN-RESERVE-BEHIND-PAIRS.md` ran at, live run 34) is no period: nothing is disputed
    // and nothing is cited within it.
    assert!(at[0].0 == 0.0 && at[0].2 == 0.0);
    // 600 DAA holds a watcher that runs and a committee that speaks, at the rounds measured.
    assert!(at[3].0 > 0.999 && at[3].2 > 0.999);
    // And it does not hold the worst round measured with certainty (H12): the reason the tool keeps a margin.
    assert!(at[3].1 < 1.0, "600 DAA holds every round up to 51 s: H12's caution is not needed");
    println!("two watchers apart, each up 90 % of the time, at 600 DAA: {:.3}; three: {:.4}", 1.0 - (1.0 - 0.9 * at[3].0).powi(2), 1.0 - (1.0 - 0.9 * at[3].0).powi(3));
}

#[test]
fn a_liar_against_a_reserve_under_the_resolved_rules() {
    // What a lie stakes, and the least watch at which it is worth nothing.
    let today = break_even(60.0, bond(&BUILT, 5.0, 60.0) * (1.0 - BUILT.back));
    let fifth = break_even(100.0, bond(&resolved(CHOSEN, false), 5.0, 100.0));
    let fifth_back = break_even(100.0, bond(&resolved(CHOSEN, true), 5.0, 100.0) * (1.0 - TO_DISPUTER));
    println!("a lie is worth nothing where a dispute lands in time with a probability above");
    println!("  as built, a reserve of 60 and a position of 5 (the liar answers its own lie, H2): {:.4}", today);
    println!("  resolved, the liar never the disputer (a fifth at stake): {:.4}", fifth);
    println!("  resolved, the liar always the disputer of its own lie (a tenth at stake): {:.4}", fifth_back);
    assert!((fifth - 5.0 / 6.0).abs() < 1e-9 && (fifth_back - 10.0 / 11.0).abs() < 1e-9);
    assert!(today > 0.995);

    let mut rng = Rng::new(11);
    const DAYS: usize = 400;
    println!("a day: ten positions of 5 KAS, one lie a position every {} s, the mean of {} days. The attacker's net / the reserve's loss.", LIVES_S, DAYS);
    println!("  reserve | watch | as built | resolved, a tenth at stake | resolved, a fifth | resolved, the committee silent (no citation)");
    for h0 in [60.0, 600.0, 2132.0] {
        for pd in [0.0, 0.5, 0.8, 0.9, 0.95, 0.99] {
            let mut s = [[0.0f64; 2]; 4];
            for _ in 0..DAYS {
                let cases = [(BUILT, 1.0), (resolved(CHOSEN, true), 1.0), (resolved(CHOSEN, false), 1.0), (resolved(CHOSEN, true), 0.0)];
                for (i, (r, q)) in cases.iter().enumerate() {
                    let (n, l) = day(r, pd, *q, h0, 5.0, 10, &mut rng);
                    s[i][0] += n / DAYS as f64;
                    s[i][1] += l / DAYS as f64;
                    if i > 0 {
                        // Whatever the watch and the committee, a day's payouts are within the payout limit.
                        let (b, rf) = ALLOWANCES[CHOSEN];
                        assert!(l <= (b + 24.0 * rf) * h0 + 1e-9);
                    }
                    if (i == 1 || i == 2) && pd >= 0.95 {
                        // With a committee that speaks, no lie is stated where nineteen in twenty are disputed.
                        assert!(n == 0.0 && l == 0.0, "a lie pays at {pd}");
                    }
                    if i == 2 && pd >= 0.9 {
                        assert!(n == 0.0 && l == 0.0);
                    }
                }
            }
            println!("  {:>6} | {:.2} | {:>7.1} / {:>7.1} | {:>6.1} / {:>6.1} | {:>6.1} / {:>6.1} | {:>6.1} / {:>6.1}", h0, pd, s[0][0], s[0][1], s[1][0], s[1][1], s[2][0], s[2][1], s[3][0], s[3][1]);
            if pd == 0.99 {
                // The limit the two papers leave together: under a silence a lie of a price costs its maker fees
                // alone (b4), so it is stated at any watch below certainty, and only the payout limit bounds it.
                assert!(s[3][0] > 0.0, "under a silence no lie pays at a watch of 0.99");
                // As built it pays far more at the same watch.
                assert!(s[0][1] > s[3][1]);
            }
            if pd == 0.9 && h0 == 600.0 {
                // The review's own numbers at a tenth at stake (H's last table: 29 KAS a day at 0.9) are of this order.
                assert!(s[1][0] > 5.0 && s[1][0] < 60.0, "{}", s[1][0]);
            }
        }
    }
}

#[test]
fn a_liar_that_probes_for_a_gap_in_the_watch() {
    // The papers' "p" is of lies made blind. A liar that probes pays the least bond a probe and strikes when a
    // probe stands. A gap of ten minutes in the watch, once a day, a week, a month.
    let gap = 600.0;
    println!("a prober's net a day (one probing position; a gap of {} s in the watch): a reserve of 60 / 600 / 2,132 KAS", gap);
    println!("  how often the gap | as built | resolved, a committee that speaks (half a probe's bond back / none) | resolved, a silence");
    for (name, gaps) in [("once a day", 1.0), ("once a week", 1.0 / 7.0), ("once a month", 1.0 / 30.0)] {
        let line = |r: &Rules, q: f64| -> String { [60.0, 600.0, 2132.0].iter().map(|h| format!("{:.0}", prober(r, q, *h, gaps, gap, BOND_MIN))).collect::<Vec<_>>().join(" / ") };
        println!("  {} | {} | {} ; {} | {}", name, line(&BUILT, 1.0), line(&resolved(CHOSEN, true), 1.0), line(&resolved(CHOSEN, false), 1.0), line(&resolved(CHOSEN, true), 0.0));
    }
    let r = resolved(CHOSEN, false);
    // Under the resolved rules, with a committee that speaks, probing a small reserve for a daily gap loses.
    assert!(prober(&r, 1.0, 60.0, 1.0, gap, BOND_MIN) < 0.0 && prober(&resolved(CHOSEN, true), 1.0, 60.0, 1.0, gap, BOND_MIN) < 0.0);
    // The limit, asserted as it is: against the worked reserve of forty users it pays, whoever has the bond's half.
    assert!(prober(&r, 1.0, 2132.0, 1.0, gap, BOND_MIN) > 0.0, "a daily gap of ten minutes does not pay a prober against 2,132 KAS");
    // And under a silence a probe costs its fee alone (b4), so it pays against any reserve.
    assert!(prober(&resolved(CHOSEN, true), 0.0, 60.0, 1.0, gap, BOND_MIN) > 0.0);
    // The reserve above which probing pays, by the gap's frequency and the least bond a wrong statement loses.
    println!("  the reserve above which a prober gains (a committee that speaks, none of the bond back), by the least bond:");
    for bond_min in [0.2, 1.0, 5.0] {
        let per_day = (DAY_S / LIVES_S) * (FEE_TX + bond_min);
        let take = ALLOWANCES[CHOSEN].0 + ALLOWANCES[CHOSEN].1 * (gap - 2.0 * (LATENESS_S + PERIOD_S) - LIVES_S / 2.0) / 3600.0;
        println!("    least bond {:>3} KAS: a gap a day {:.0} KAS, a week {:.0}, a month {:.0}", bond_min, per_day / take, 7.0 * per_day / take, 30.0 * per_day / take);
    }
}

#[test]
fn a_quorum_that_lies_for_hours_against_a_reserve() {
    println!("what leaves a reserve through its payers while a quorum lies, of what it held (the accomplice asks everything, nothing is paid in)");
    println!("  payout limit | 1 h | 8 h | 13 h (the earliest verdict) | 24 h | 72 h | 252 h (ten and a half days)");
    let mut at13 = Vec::new();
    for (b, r) in ALLOWANCES {
        let v: Vec<f64> = [1, 8, VERDICT_H, 24, 72, 252].iter().map(|h| lie_of_hours(*h, b, r)).collect();
        println!("  {:.0} % and {:.0} % an hour | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} %", b * 100.0, r * 100.0, 100.0 * v[0], 100.0 * v[1], 100.0 * v[2], 100.0 * v[3], 100.0 * v[4], 100.0 * v[5]);
        // Never above the straight bound the papers quote (the burst and the hours' refills).
        for (i, h) in [1usize, 8, VERDICT_H, 24, 72, 252].iter().enumerate() {
            assert!(v[i] <= (b + r * *h as f64).min(1.0) + 1e-9);
        }
        at13.push(v[2]);
    }
    let c = lie_by_period(VERDICT_H as f64, 0.05, 13.0 / 3.0);
    println!("  the committee paper's 5 % a period of 4 h 20 min: {:.0} % in 13 h; with no payout limit: 100 %", 100.0 * c);
    // K4, resolved: the chosen payout limit lets more out in thirteen hours than the committee paper's fifth, and
    // less than the 36 % the two papers quoted against each other (the refill is of what is left).
    assert!(at13[CHOSEN] > c && at13[CHOSEN] < 0.36, "{}", at13[CHOSEN]);

    // The accomplice also steps honest users at the false price. Forty users of 1,000 KAS at the entry's ask.
    let book = Book { longs: 28.0, shorts: 12.0, worth: 1000.0, margin: RUNS.ask, terms: RUNS };
    let h0 = book.requirement();
    let margins = vec![book.margin * book.worth; 40];
    let (b, r) = ALLOWANCES[CHOSEN];
    let plain = lie_of_hours(VERDICT_H, b, r) * h0;
    let mut rng = Rng::new(5);
    let (mut worst_out, mut worst_res) = (0.0f64, f64::MIN);
    for _ in 0..500 {
        let when: Vec<usize> = (0..40).map(|_| (rng.f() * (VERDICT_H * HOUR) as f64) as usize).collect();
        let (out, inn) = lie_with_steps(h0, &margins, &when, VERDICT_H, b, r);
        worst_out = worst_out.max(out);
        worst_res = worst_res.max(out - inn);
        // The payout limit bounds what the reserve's OWN coins lose, whatever is liquidated in and when.
        assert!(out - inn <= plain + 1e-6, "the reserve lost {} where the payout limit alone lets out {}", out - inn, plain);
    }
    let all_in: f64 = margins.iter().sum();
    println!("forty users of 1,000 KAS (28 long, 12 short, the runs' terms), the reserve at its requirement of {:.0} KAS, a lie of 13 h:", h0);
    println!("  the reserve's own coins lose at the most {:.0} KAS ({:.1} %); the users' margins liquidated in: {:.0} KAS; the accomplice takes out at the most {:.0} KAS", plain, 100.0 * plain / h0, all_in, worst_out);
    // The payout limit does NOT bound what users lose: what false steps pay in passes through.
    assert!(worst_out > plain + 0.5 * all_in, "the users' margins do not pass through");

    // What a quorum's stake must be to make whole all a lie of thirteen hours takes, of the gross under it.
    for (t, bk) in [(RUNS, book), (HUNDRED, Book { margin: HUNDRED.ask, terms: HUNDRED, ..book })] {
        for k in [1.0, 2.0] {
            let res = k * bk.requirement();
            let m = bk.margin * bk.gross();
            println!("  {}: reserve at {} times its requirement: its payouts {:.2} % of the gross, the users' margins {:.2} %; a stake of a fifth of the gross is {:.0} times the two", t.name, k, 100.0 * at13[CHOSEN] * res / bk.gross(), 100.0 * m / bk.gross(), 0.2 * bk.gross() / (at13[CHOSEN] * res + m));
        }
    }
    // What leaves by no payer (K8): the accomplice's own losing positions take their margin out at the false price.
    let (up, down, mid) = window_moves(VERDICT_H * HOUR);
    println!("the path over 13 h: {:.2} % up at the most, {:.2} % down, {:.2} % at the middle; over 24 h: {:?}", 100.0 * up, 100.0 * down, 100.0 * mid, window_moves(24 * HOUR));
    for share in [0.25, 0.5] {
        let avoided = share * book.gross() * mid.min(book.margin);
        let worst = share * book.gross() * up.max(-down).min(book.margin);
        println!("  an accomplice holding {:.0} % of the gross on the losing side avoids {:.0} KAS at the middle move and {:.0} at the most: {:.0} to {:.0} % of the requirement, through no payer", share * 100.0, avoided, worst, 100.0 * avoided / h0, 100.0 * worst / h0);
    }
}

#[test]
fn honest_winners_on_the_worst_day_and_at_a_jump() {
    let (_, down24, _) = window_moves(24 * HOUR);
    println!("the path's worst day: {:.2} %", 100.0 * down24);
    println!("honest payouts on the feed's 56.7 h, every gain out in its epoch: epochs that wait, the longest wait, the most queued (of the reserve)");
    println!("  payout limit | reserve | all one way, users short | users long | set off by half, users short");
    let mut grid = Vec::new();
    for (b, r) in ALLOWANCES {
        for k in [1.0, 1.5, 2.0] {
            let s = honest(1.0, -1.0, b, r, k);
            let l = honest(1.0, 1.0, b, r, k);
            let h = honest(0.5, -1.0, b, r, k);
            println!("  {:.0} %, {:.0} % | {:.1} times | {:.0} %, {:.1} h, {:.2} | {:.0} %, {:.1} h, {:.2} | {:.0} %, {:.1} h, {:.2}", b * 100.0, r * 100.0, k, 100.0 * s.0, s.1, s.2, 100.0 * l.0, l.1, l.2, 100.0 * h.0, h.1, h.2);
            grid.push(((b, r), k, s));
        }
    }
    // The reviewed numbers are reproduced (H8: at the requirement 61 % of epochs and 11.3 h; at twice it 10 % and
    // 2.8 h), so this model and the hardening paper's are one.
    let at = |size: usize, k: f64| grid.iter().find(|g| g.0 == ALLOWANCES[size] && g.1 == k).unwrap().2;
    let one = at(CHOSEN, 1.0);
    let two = at(CHOSEN, 2.0);
    assert!((one.0 - 0.61).abs() < 0.02 && (one.1 - 11.3).abs() < 0.3, "{:?}", one);
    assert!((two.0 - 0.10).abs() < 0.03 && (two.1 - 2.8).abs() < 0.5, "{:?}", two);
    // More reserve and a larger payout limit never make an honest winner wait longer on this path.
    for size in 0..3 {
        assert!(at(size, 2.0).1 <= at(size, 1.5).1 && at(size, 1.5).1 <= at(size, 1.0).1);
    }
    for k in [1.0, 1.5, 2.0] {
        assert!(at(2, k).1 <= at(1, k).1 && at(1, k).1 <= at(0, k).1);
    }

    println!("a jump in one tick against the smaller side; forty users of 1,000 KAS at the entry's ask; winners paid through the payout limit");
    println!("  (what the jump asks of the reserve's own coins | paid at once | half paid after | nine tenths | all | never paid). Losers' and winners' notes in turn / the losers' first.");
    for terms in [RUNS, HUNDRED] {
        for (name, longs, shorts) in [("balanced", 20.0, 20.0), ("70 % one way", 28.0, 12.0)] {
            let b = Book { longs, shorts, worth: 1000.0, margin: terms.ask, terms };
            for j in [0.05, 0.10] {
                for k in [1.0, 2.0] {
                    for (i, (bu, rf)) in ALLOWANCES.iter().enumerate() {
                        let m = jump(&b, j, k, *bu, *rf, true);
                        let w = jump(&b, j, k, *bu, *rf, false);
                        if i == CHOSEN || (terms.name == RUNS.name && shorts == 12.0) {
                            println!(
                                "  {}, {}, a jump of {:.0} %, {:.0} times the requirement ({:.0} KAS), {:.0} %/{:.0} %: asks {:.0} % | {:.0} / {:.0} % | {} / {} | {} / {} | {} / {} | {:.0} %",
                                terms.name, name, j * 100.0, k, k * b.requirement(), bu * 100.0, rf * 100.0, 100.0 * m.asks, 100.0 * m.at_once, 100.0 * w.at_once, hours(m.half), hours(w.half), hours(m.most), hours(w.most), hours(m.all), hours(w.all), 100.0 * m.never
                            );
                        }
                        // The order of notes changes when, never how much: what is never paid is the same.
                        assert!((m.never - w.never).abs() < 1e-12);
                        // Notes in turn never pay a winner later than the losers' first.
                        assert!(m.at_once >= w.at_once - 1e-12);
                        if let (Some(x), Some(y)) = (m.half, w.half) {
                            assert!(x <= y);
                        }
                    }
                    // Twice the reserve never pays the middle winner later.
                    let (bu, rf) = ALLOWANCES[CHOSEN];
                    let (a1, a2) = (jump(&b, j, 1.0, bu, rf, true), jump(&b, j, 2.0, bu, rf, true));
                    assert!(a2.at_once >= a1.at_once);
                    let _ = k;
                }
            }
        }
    }
    // The pace in one line: a jump that asks a share x of the reserve, beyond the burst, is paid after
    // ln((1 - burst) / (1 - x)) / refill hours, and never where x is all of it.
    let (bu, rf) = ALLOWANCES[CHOSEN];
    for x in [0.2, 0.3, 0.5, 0.7, 0.9] {
        println!("  a jump that asks {:.0} % of the reserve: the last winner waits {:.0} h", x * 100.0, ((1.0 - bu) / (1.0 - x)).ln() / rf);
    }
}

#[test]
fn a_silence_and_the_claim_of_no_price() {
    // One round of a priced exit that somebody disputes while no citation comes (DESIGN-COMMITTEE-LIMITS 4.2).
    println!("a round under a silence: an honest covered user that takes a gain of 1, 10, 100 KAS on a position of 5");
    for gain in [1.0, 10.0, 100.0] {
        let built = bond(&BUILT, 5.0, gain);
        let fifth = bond(&resolved(CHOSEN, false), 5.0, gain);
        println!("  gain {:>5}: as built it loses {:.2} KAS a round of 75 s and the disputer earns {:.2}; the larger bond with the built lapse would lose {:.2}; resolved it loses {:.3} KAS and {} s, and the disputer pays {:.3}", gain, built + FEE_TX, built / 2.0 - 2.0 * FEE_TX, fifth + FEE_TX, FEE_TX, LIVES_S, 2.0 * FEE_TX);
        // The larger bond of the hardening paper must not be built without the committee paper's lapse rule.
        assert!(fifth >= built);
    }
    // Disputing right statements under a silence is an income as built and a cost as resolved.
    assert!(bond(&BUILT, 5.0, 1.0) / 2.0 - 2.0 * FEE_TX > 0.0);
    println!("  a day of it against one position: as built the user loses {:.0} KAS at the least bond; resolved {:.1} KAS of fees", DAY_S / 75.0 * (BOND_MIN + FEE_TX), DAY_S / LIVES_S * FEE_TX);
    // "No price since S": after Q the position is paid at its last strike. What moves to whoever lost since.
    for (name, e) in [("13 h", VERDICT_H * HOUR), ("a day", 24 * HOUR), ("two days", 48 * HOUR)] {
        let (up, down, mid) = window_moves(e);
        let most = up.max(-down);
        println!("  the price over {}: {:.2} % at the middle of the path's dispute periods, {:.2} % at the most; of a margin of a tenth of the worth that is {:.0} % and {:.0} %, of a margin of a fiftieth {:.0} % and {:.0} %", name, 100.0 * mid, 100.0 * most, 1000.0 * mid, (1000.0 * most).min(100.0), (5000.0 * mid).min(100.0), (5000.0 * most).min(100.0));
    }
    let (up, down, _) = window_moves(24 * HOUR);
    // On this path a day's silence moves less than a tenth: a position at ten times is not emptied by a claim.
    assert!(up.max(-down) < 0.10);
}

#[test]
fn a_bilateral_position_under_the_same_rules() {
    println!("a bilateral position: what a false close stakes of what it takes (the other side's margin), and the least watch");
    println!("  margins (stater, other) | counter margin asked of the stater | bond at 10 % | of the withdrawal | a lie is worth nothing above (a fifth lost / half of it back) | at a rate of 1 %");
    let mut rows = Vec::new();
    for (mine, theirs, counter_margin) in [(20.0, 20.0, 5.5), (6.0, 6.0, 1.635), (5.5, 20.0, 5.5), (0.3, 20.0, 5.0), (0.3, 20.0, 20.0)] {
        let b = two_bond(mine, theirs, counter_margin, BOND_RATE);
        let low = two_bond(mine, theirs, counter_margin, 0.01);
        println!("  {:>4}, {:>4} | {:>5} | {:.2} | {:.1} % | {:.3} / {:.3} | {:.3}", mine, theirs, counter_margin, b, 100.0 * b / theirs, break_even(theirs, b), break_even(theirs, b * (1.0 - TO_DISPUTER)), break_even(theirs, low));
        rows.push((b, theirs));
    }
    // One number for both forms: a balanced bilateral position at the tool's rate stakes the reserve-backed form's fifth.
    assert!((rows[0].0 / rows[0].1 - SHARE).abs() < 1e-12, "a balanced pair stakes {} of what it takes, a covered statement {}", rows[0].0 / rows[0].1, SHARE);
    // Live run 34's bond (1.2 KAS on margins of 6).
    assert!((rows[1].0 - 1.2).abs() < 1e-12);
    // A side at its floor stakes less than a fifth (T29-1's residue): said, not closed.
    assert!(rows[2].0 / rows[2].1 < SHARE);
    println!("under a lying quorum a position of 20 KAS a side loses its 20 KAS and {} KAS for each statement of its own answered wrong, whatever the hours; under a silence each try costs {:.3} KAS and {} s", two_bond(20.0, 20.0, 5.5, BOND_RATE) * 1.0, FEE_TX, LIVES_S);
    // A gain of another position reaches a losing one after a statement stood (DESIGN-RESERVE-BEHIND-PAIRS 2.2).
    for period_daa in [50.0, 600.0] {
        println!("  at a dispute period of {} DAA a gain is in the losing position {} to {} DAA after it was seen; the next take of that position {} DAA after the first", period_daa, 90.0 + period_daa, 170.0 + period_daa, 4.0 * (100.0 + 2.0 * period_daa) / 2.0);
    }
}

#[test]
fn one_pot_at_a_jump() {
    // Arithmetic of the synthesis, of no paper's model: one position holding two legs of a worth W each, the
    // user's margin `pot` of the worth of both; a jump against one leg, the other where it was.
    println!("one pot of two legs (the merge, or a reserve-backed position): the share of a winner's due paid at a jump in one market / in both");
    let mut v = Vec::new();
    for (name, pot) in [("the testnet's terms, 6.0 %", 0.060), ("a hundred times, 1.9 %", 0.019)] {
        let m: f64 = 2.0 * pot;
        let line: Vec<String> = [0.02f64, 0.05, 0.10].iter().map(|j| format!("{:.0} % : {:.0} / {:.0} %", j * 100.0, 100.0 * (m / j).min(1.0), 100.0 * (m / (2.0 * j)).min(1.0))).collect();
        println!("  {}: {}", name, line.join("; "));
        v.push(m);
    }
    assert!(v[0] >= 0.10 && v[1] < 0.05);
}

#[test]
fn the_one_set_of_numbers() {
    let book = Book { longs: 28.0, shorts: 12.0, worth: 1000.0, margin: RUNS.ask, terms: RUNS };
    println!("ONE SET (forty users of 1,000 KAS, 70 % one way, the runs' terms; the requirement {:.0} KAS):", book.requirement());
    println!("  payout limit | nobody disputes: 1 h / 8 h / 24 h | a lying quorum, 13 h | the worst day, users short: waits at 1 and 2 times the requirement | a jump of 5 %: the middle winner, the last (1 / 2 times) | a jump of 10 %");
    for (i, (b, r)) in ALLOWANCES.iter().enumerate() {
        let h1 = honest(1.0, -1.0, *b, *r, 1.0);
        let h2 = honest(1.0, -1.0, *b, *r, 2.0);
        let j = |jj: f64, k: f64| jump(&book, jj, k, *b, *r, true);
        println!(
            "  {}{:.0} %, {:.0} % an hour | {:.1} / {:.1} / {:.1} % | {:.1} % | {:.0} % of epochs, {:.1} h; {:.0} %, {:.1} h | {}, {}; {}, {} | {}, {}; {}, {}",
            if i == CHOSEN { "CHOSEN " } else { "" },
            b * 100.0,
            r * 100.0,
            100.0 * lie_of_hours(1, *b, *r),
            100.0 * lie_of_hours(8, *b, *r),
            100.0 * lie_of_hours(24, *b, *r),
            100.0 * lie_of_hours(VERDICT_H, *b, *r),
            100.0 * h1.0,
            h1.1,
            100.0 * h2.0,
            h2.1,
            hours(j(0.05, 1.0).half),
            hours(j(0.05, 1.0).all),
            hours(j(0.05, 2.0).half),
            hours(j(0.05, 2.0).all),
            hours(j(0.10, 1.0).half),
            hours(j(0.10, 1.0).all),
            hours(j(0.10, 2.0).half),
            hours(j(0.10, 2.0).all)
        );
    }
    // The choice can fail: the chosen size is the smallest of the three at which, at twice the requirement, an
    // honest winner of the path's worst day waits less than three hours, and a lie of 13 h takes under a third.
    let ok = |i: usize| honest(1.0, -1.0, ALLOWANCES[i].0, ALLOWANCES[i].1, 2.0).1 < 3.0 && lie_of_hours(VERDICT_H, ALLOWANCES[i].0, ALLOWANCES[i].1) < 1.0 / 3.0;
    assert!(!ok(0) && ok(CHOSEN) && !ok(2), "{} {} {}", ok(0), ok(1), ok(2));
}
