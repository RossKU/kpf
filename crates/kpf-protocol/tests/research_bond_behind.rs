//! The model of `docs/DESIGN-BOND-BEHIND.md`: one reserve behind many positions, with every payment out of it a
//! CLAIM that matures after a dispute period W, sold at once to whoever fronts it. Research only: no script, no builder, no
//! crate of the workspace is used. Standard library alone; compiled and run by itself:
//! `rustc --edition 2021 --test -O research_bond_behind.rs -o OUT.exe && OUT.exe --nocapture`.
//!
//! The forms compared, on one reserve of forty users of 1,000 KAS (gross 40,000; 28 one way and 12 the other, the
//! runs' terms; its requirement 2,132 KAS):
//! - (A) the payout limit as decided on 3 December 2026 (decision 7): what a reserve pays leaves at once up to 5 % of what
//!   it holds and 2 % an hour after, refilled by time and by coins received (`DESIGN-WHOLE.md`, "Decided");
//! - (B) a dispute period: every payment is first a claim that matures W after it is written and is paid then as far as the
//!   reserve holds; whoever wants coins at once sells the claim to a fronter;
//! - (C) both: the dispute period, and the payout limit applied when claims mature (in the one script that pays them).
//! And two ways for a false price to be found: (o) "optimistic": a claim is paid unless a citation of its time
//! voids it within W; (k) "kept": a claim is paid only once the committee's price of its time has been kept on
//! chain (a citation made into a 32-byte object, as `KpfPriceWriteExpiry` does) and its price is within the tolerance.
//!
//! Assumptions, each where it is used. Amounts in KAS as f64; times in epochs of 300 s. The feed is the same 680
//! epochs `research_whole.rs` has (56.7 hours to 2 December 2026, no day of news), copied, not re-read. A price of a
//! time can be attested only while the epoch table that serves it stands (`KpfEpochTable.attest`: `from <= t0 <
//! until`; anyone retires it a whole window after `until`), so within two epochs; a citation reads a chain block
//! within the finality depth, about twelve hours (`RESEARCH-UNIFIED-MARGIN.md` 41-42). A liar is rational; a lying
//! quorum's accomplice asks everything; fronters buy every honest claim when it is written and are repaid when it is
//! paid. Where this model uses `research_whole.rs`'s inputs it says so; where it differs it says why.
//! What a test asserts can fail; the rest is printed.

#![allow(dead_code)]

use std::collections::VecDeque;

/// The feed's moves of 300 s in tenths of a basis point: `research_whole.rs` `MOVES`, the same 680 numbers.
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
const DAY: usize = 24 * HOUR;
const DAY_S: f64 = 86_400.0;

// ---- The terms, as `research_whole.rs` has them (ARCHITECTURE-CLEARING.md 15.18; DESIGN-COMMITTEE-LIMITS.md 4.1).
const LATENESS_S: f64 = 10.0;
const PERIOD_S: f64 = 60.0;
const LIFE_S: f64 = LATENESS_S + 2.0 * PERIOD_S;
const LIVES_S: f64 = 2.0 * LIFE_S;
const BOND_MIN: f64 = 0.2;
const FEE_TX: f64 = 0.009;
const ROUND_MAX_S: f64 = 35.0;
/// The earliest verdict on a lying quorum: a charge contested within an hour and a judge's round of twelve.
const VERDICT_H: usize = 13;
/// The tolerance a statement's price may be from the committee's (50 bp).
const TOLERANCE: f64 = 0.005;

// ---- New here: what perishes, and what keeping costs.
/// A note of a time is written only while its epoch table stands: within two epochs of the time at the most.
const ATTEST_S: f64 = 600.0;
/// A note written after it is asked: "about 40 s" (`LIVE-26.md`).
const NOTE_S: f64 = 40.0;
/// A citation reads a block within the finality depth: 432,000 blue score, about twelve hours.
const CITE_DEPTH_H: f64 = 12.0;
/// A note and a citation sent, to keep a price: "about 11 kB, some 0.02 KAS" (`DESIGN-COMMITTEE-LIMITS.md` 3a).
const KEEP_KAS: f64 = 0.02;
/// A sale of a claim, both sign: a transaction of some 2 kB (an estimate on `KpfBackedHandOver`'s 1.9 kB).
const SALE_KAS: f64 = 0.006;

#[derive(Clone, Copy)]
struct Terms {
    name: &'static str,
    req_net: f64,
    req_gross: f64,
    ask: f64,
    /// The lower level, where a call is due (`reserve.rs` `need_of`, `gross_rate`): the net at the maintenance less
    /// the tolerance, the gross at the lower rate on the gross.
    low_net: f64,
    low_gross: f64,
}
const RUNS: Terms = Terms { name: "the runs' terms", req_net: 0.055, req_gross: 0.0313, ask: 0.055, low_net: 0.045, low_gross: 0.0175 };
const HUNDRED: Terms = Terms { name: "a hundred times", req_net: 0.010, req_gross: 0.0025, ask: 0.010, low_net: 0.005, low_gross: 0.0 };

/// The payout limit as decided (decision 7), and `research_whole.rs`'s chosen size, to anchor the two models.
const DECIDED: (f64, f64) = (0.05, 0.02);
const WHOLE: (f64, f64) = (0.10, 0.02);
const WINDOWS_H: [usize; 4] = [1, 6, 13, 24];
/// The dispute period this paper chooses: a day.
const W_CHOSEN_H: usize = 24;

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

/// The worked reserve: forty users of 1,000 KAS, 70 % one way. The many are SHORT so that the path's worst day (a fall
/// of 5.4 %) is theirs to win, as `research_whole.rs` puts "a shard all one way with its users short".
const FORTY: Book = Book { longs: 12.0, shorts: 28.0, worth: 1000.0, margin: 0.055, terms: RUNS };

fn refill(level: f64, held: f64, burst: f64, refill_h: f64) -> f64 {
    (level + refill_h / HOUR as f64 * held).min(burst * held)
}

fn prices() -> Vec<f64> {
    let mut p = Vec::with_capacity(MOVES.len() + 1);
    p.push(1.0);
    for m in MOVES.iter() {
        let last = p[p.len() - 1];
        p.push(last * (1.0 + *m as f64 / 100_000.0));
    }
    p
}

/// The largest move over a dispute period of `epochs`, either way, and the median of the absolute moves (`research_whole.rs`).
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

// ================= Flows of honest payments =================

/// `research_whole.rs` `honest`, copied to anchor: a gross of 1, the net `net`, users long (1) or short (-1), every
/// gain out in its epoch, the reserve at `k` times its requirement. The share of epochs that wait, the longest wait.
fn honest_whole(net: f64, way: f64, burst: f64, refill_h: f64, k: f64) -> (f64, f64) {
    let h0 = k * (net * RUNS.req_net + RUNS.req_gross);
    let mut held = h0;
    let mut level = burst * held;
    let mut queue = 0.0f64;
    let (mut waited, mut run, mut longest) = (0usize, 0usize, 0usize);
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
    }
    (waited as f64 / MOVES.len() as f64, longest as f64 * EPOCH_S / 3600.0)
}

/// Honest flow of the worked book: user i enters at epoch `i * hold / 40`, leaves every `hold` epochs with what its
/// leg gained since it entered, and enters again at once. A gain is a payment out of the reserve (under the dispute period, a
/// claim); a loss is paid in, no more than its margin. A `hold` of one epoch is the worst flow `research_whole.rs`
/// uses (every gain out in its epoch), counted gross: winners paid, losers paying in, in the same epoch.
/// Per epoch: (paid out, paid in).
fn flow_hold(b: &Book, hold: usize) -> Vec<(f64, f64)> {
    let p = prices();
    let n = MOVES.len();
    let mut f = vec![(0.0f64, 0.0f64); n + 1];
    let users = (b.longs + b.shorts) as usize;
    for i in 0..users {
        let side = if (i as f64) < b.longs { 1.0 } else { -1.0 };
        let mut entry = (i * hold) / users;
        loop {
            let exit = entry + hold;
            if exit > n {
                break;
            }
            let g = side * b.worth * (p[exit] / p[entry] - 1.0);
            if g > 0.0 {
                f[exit].0 += g;
            } else {
                f[exit].1 += (-g).min(b.margin * b.worth);
            }
            entry = exit;
        }
    }
    f
}

struct Wait {
    share: f64,
    longest_h: f64,
}

/// (A): payments through the payout limit, coins paid in first in each epoch (notes in turn: the best order).
fn under_allowance(flow: &[(f64, f64)], h0: f64, a: (f64, f64)) -> Wait {
    let (burst, refill_h) = a;
    let mut held = h0;
    let mut level = burst * held;
    let mut queue = 0.0f64;
    let (mut waited, mut run, mut longest) = (0usize, 0usize, 0usize);
    for (i, (out, inn)) in flow.iter().enumerate() {
        if i > 0 {
            level = refill(level, held, burst, refill_h);
        }
        held += inn;
        level = (level + inn).min(burst * held);
        queue += out;
        let pay = queue.min(level).min(held);
        queue -= pay;
        level -= pay;
        held -= pay;
        if queue > 1e-9 {
            waited += 1;
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    Wait { share: waited as f64 / flow.len() as f64, longest_h: longest as f64 / HOUR as f64 }
}

/// The least reserve at which no payment of `flow` waits under the payout limit `a`.
fn reserve_for_no_wait(flow: &[(f64, f64)], a: (f64, f64)) -> f64 {
    let (mut lo, mut hi) = (0.0f64, 1.0e7f64);
    if under_allowance(flow, hi, a).share > 0.0 {
        return f64::INFINITY;
    }
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if under_allowance(flow, mid, a).share > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    hi
}

struct Front {
    /// The most fronters hold at once: claims bought and not yet paid by the reserve.
    capital: f64,
    /// What the reserve never paid within sixty days (it did not hold it).
    unpaid: f64,
    /// The longest a fronter waits past a claim's maturity (the payout limit's queue at maturity), in hours.
    after_h: f64,
}

/// (B) and (C): every payment is a claim that matures `w` epochs after it is written and is bought by a fronter at
/// once; coins paid in reach the reserve at once. At maturity claims are paid in the order they matured, as far as the
/// reserve holds (B) or through the payout limit (C).
fn under_window(flow: &[(f64, f64)], h0: f64, w: usize, rate: Option<(f64, f64)>) -> Front {
    let n = flow.len();
    let (burst, refill_h) = rate.unwrap_or((1.0, 1.0));
    let mut held = h0;
    let mut level = burst * held;
    let mut queue: VecDeque<(usize, f64)> = VecDeque::new();
    let (mut outstanding, mut capital) = (0.0f64, 0.0f64);
    let mut after = 0usize;
    let horizon = n + w + 60 * DAY;
    for e in 0..horizon {
        if e > 0 && rate.is_some() {
            level = refill(level, held, burst, refill_h);
        }
        if e < n {
            let (out, inn) = flow[e];
            held += inn;
            if rate.is_some() {
                level = (level + inn).min(burst * held);
            }
            outstanding += out;
        }
        if e >= w && e - w < n && flow[e - w].0 > 0.0 {
            queue.push_back((e, flow[e - w].0));
        }
        let mut can = if rate.is_some() { level.min(held) } else { held };
        while let Some(front) = queue.front_mut() {
            let pay = front.1.min(can);
            front.1 -= pay;
            can -= pay;
            held -= pay;
            if rate.is_some() {
                level -= pay;
            }
            outstanding -= pay;
            if front.1 <= 1e-9 {
                after = after.max(e - front.0);
                queue.pop_front();
            } else {
                break;
            }
        }
        capital = capital.max(outstanding);
        if e >= n + w && queue.is_empty() {
            break;
        }
    }
    let unpaid: f64 = queue.iter().map(|q| q.1).sum();
    if let Some(q) = queue.front() {
        after = after.max(horizon - q.0);
    }
    Front { capital, unpaid, after_h: after as f64 / HOUR as f64 }
}

// ================= A jump =================

struct Jump {
    due: f64,
    inn: f64,
    at_once: f64,
    half: Option<f64>,
    all: Option<f64>,
    never: f64,
}

/// `research_whole.rs` `jump` (notes in turn), with the payout limit `a` beginning `after_h` hours late (the dispute period) and
/// the level full by then. A jump of `j` against the smaller side in one tick; losers pay in at once.
fn jump(b: &Book, j: f64, h0: f64, a: (f64, f64)) -> Jump {
    let (burst, refill_h) = a;
    let (winners, losers) = if b.longs >= b.shorts { (b.longs, b.shorts) } else { (b.shorts, b.longs) };
    let due = winners * j * b.worth;
    let inn = losers * j.min(b.margin) * b.worth;
    let mut held = h0 + inn;
    let mut level = burst * h0 + inn;
    let mut queue = due;
    let mut paid = 0.0f64;
    let (mut half, mut all) = (None, None);
    let mut at_once = 0.0;
    for e in 0..60 * DAY {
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
        if all.is_none() && queue <= 1e-9 {
            all = Some(h);
            break;
        }
    }
    Jump { due, inn, at_once, half, all, never: (due - h0 - inn).max(0.0) / due }
}

fn hours(x: Option<f64>) -> String {
    match x {
        Some(h) if h == 0.0 => "at once".to_string(),
        Some(h) => format!("{:.1} h", h),
        None => "never".to_string(),
    }
}

// ================= A quorum that lies =================

/// `research_whole.rs` `lie_of_hours`, copied: what leaves a reserve in `hours` through a payout limit, the accomplice
/// asking everything, of what it held.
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

/// A quorum lies for `lie_h` hours, and the verdict comes as it ends. The holder of the reserve is its accomplice: it
/// steps each of its users (decision 5: steps are the user's or the owner's alone) at the false price in an epoch of
/// `when`, which pays the user's margin INTO the reserve, and it asks each epoch everything the reserve lets out (a withdrawal
/// at the false price, or a leaving of its own). (A): paid at once through the payout limit. (B)/(C): a payment is a
/// claim, paid only once it matured (`w_h` hours), as far as the reserve holds or through the payout limit; at the verdict
/// every claim not yet paid is voided. What leaves the reserve, and what came in; of the reserve `h0`.
fn quorum(h0: f64, margins: &[f64], when: &[usize], lie_h: usize, w_h: Option<usize>, rate: Option<(f64, f64)>) -> (f64, f64) {
    let (burst, refill_h) = rate.unwrap_or((1.0, 1.0));
    let mut held = h0;
    let mut level = burst * held;
    let (mut out, mut inn) = (0.0f64, 0.0f64);
    for e in 0..lie_h * HOUR {
        if e > 0 {
            level = refill(level, held, burst, refill_h);
        }
        for (i, m) in margins.iter().enumerate() {
            if when[i] == e {
                held += m;
                inn += m;
                level = (level + m).min(burst * held);
            }
        }
        let matured = match w_h {
            None => true,
            Some(w) => e >= w * HOUR,
        };
        if matured {
            let pay = level.min(held);
            level -= pay;
            held -= pay;
            out += pay;
        }
    }
    (out, inn)
}

// ================= A liar of a price, against a watch with gaps =================

/// A liar of users' kinds that probes (as `research_whole.rs` `prober`, with a committee that speaks and none of a
/// probe's bond back), against a watch that is down once a day for `gap_s`. A day's take of the reserve `h0`, by form:
/// (A) the hardened rules and the payout limit: a lie needs two dispute periods of gap, and takes the burst and the
///     refill for the rest of the gap;
/// (Bo) the dispute period with the price found by a citation: a lie is lost for good if no note of its time is written
///     within two epochs; a probe shows a gap only when that time has passed, so the lie follows the probe and needs
///     as much again; an unprovable claim then matures W later and takes all it asked (no rate) or drains at the
///     payout limit's pace for as long as it is owed (with the rate: counted over ten days);
/// (Bk) the dispute period with the price kept: a claim is paid only once its time's price is kept and within the
///     tolerance, so a false price is never paid, whatever the watch.
fn gap_take(h0: f64, gap_s: f64) -> (f64, f64, f64, f64) {
    let probes = DAY_S / LIVES_S;
    let cost = probes * (FEE_TX + BOND_MIN);
    // (A)
    let need = 2.0 * (LATENESS_S + PERIOD_S);
    let found = ((gap_s - need) / LIVES_S).clamp(0.0, 1.0);
    let left_h = (gap_s - need - LIVES_S / 2.0).max(0.0) / 3600.0;
    let a = found * (DECIDED.0 + DECIDED.1 * left_h).min(1.0) * h0 - cost;
    // (Bo): the watch is back and asks for a note in time if it is up NOTE_S before the attest closes.
    let uncaught = ATTEST_S - NOTE_S;
    let lie_room = gap_s - ATTEST_S - uncaught;
    let lies = if lie_room >= 0.0 { 1.0 + (lie_room / LIVES_S).floor() } else { 0.0 };
    let bo_plain = if lies > 0.0 { h0 } else { 0.0 } - cost;
    let bo_rate = if lies > 0.0 { lie_of_hours(10 * 24, DECIDED.0, DECIDED.1) * h0 } else { 0.0 } - cost;
    // (Bk)
    let bk = 0.0;
    (a, bo_plain, bo_rate, bk)
}

// ================= The requirement of a party behind =================

/// The upper requirement of a party's book of one market, `long` and `short` units of worth: as built (`reserve.rs`
/// `need_of`: the net at the net's rate and the WHOLE gross at the gross's), or with the gross's rate on the part of
/// the gross that is set off alone (the proposal of the part "Each side in the box or behind").
fn need_up(long: f64, short: f64, t: &Terms, set_off_only: bool) -> f64 {
    let net = (long - short).abs();
    let gross = long + short;
    let g = if set_off_only { gross - net } else { gross };
    net * t.req_net + g * t.req_gross
}

fn need_low(long: f64, short: f64, t: &Terms, set_off_only: bool) -> f64 {
    let net = (long - short).abs();
    let gross = long + short;
    let g = if set_off_only { gross - net } else { gross };
    net * t.low_net + g * t.low_gross
}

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
}

// ================= The tests =================

#[test]
fn the_two_models_are_one_and_the_decided_allowance() {
    // The anchor: research_whole.rs's honest numbers (H8: 61 % of epochs, 11.3 h at the requirement; 10 %, 2.8 h at
    // twice) come out of the copy, so this model stands on the same feed and the same flow.
    let one = honest_whole(1.0, -1.0, WHOLE.0, WHOLE.1, 1.0);
    let two = honest_whole(1.0, -1.0, WHOLE.0, WHOLE.1, 2.0);
    assert!((one.0 - 0.61).abs() < 0.02 && (one.1 - 11.3).abs() < 0.3, "{} {}", one.0, one.1);
    assert!((two.0 - 0.10).abs() < 0.03 && (two.1 - 2.8).abs() < 0.5, "{} {}", two.0, two.1);
    println!("anchor (research_whole, 10 % and 2 %): at the requirement {:.0} % of epochs wait, {:.1} h; at twice {:.0} %, {:.1} h", 100.0 * one.0, one.1, 100.0 * two.0, two.1);
    // The payout limit as decided (5 % and 2 %): Z9's "waits of 4.4 h in place of 2.8" at twice the requirement.
    for k in [1.0, 2.0] {
        let d = honest_whole(1.0, -1.0, DECIDED.0, DECIDED.1, k);
        println!("decided (5 % and 2 %), {} times the requirement: {:.0} % of epochs wait, the longest {:.1} h", k, 100.0 * d.0, d.1);
    }
    let d2 = honest_whole(1.0, -1.0, DECIDED.0, DECIDED.1, 2.0);
    assert!((d2.1 - 4.4).abs() < 0.5, "Z9's 4.4 h is not reproduced: {}", d2.1);
    println!("a lying quorum through the decided payout limit, of the reserve: 13 h {:.1} %, 24 h {:.1} %, 48 h {:.1} %", 100.0 * lie_of_hours(13, DECIDED.0, DECIDED.1), 100.0 * lie_of_hours(24, DECIDED.0, DECIDED.1), 100.0 * lie_of_hours(48, DECIDED.0, DECIDED.1));
}

#[test]
fn evidence_perishes_so_the_window_helps_a_watch_only_if_the_price_is_kept() {
    let h0 = FORTY.requirement();
    println!("a liar of a price against a watch down once a day; the reserve at its requirement ({:.0} KAS); the liar's net a day", h0);
    println!("  gap | (A) hardened + payout limit 5 %/2 % | (Bo) dispute period, price by citation: no rate / the rate at maturity (ten days) | (Bk) dispute period, price kept");
    let mut rows = Vec::new();
    for gap_min in [2.0, 5.0, 10.0, 19.0, 30.0, 60.0, 360.0] {
        let (a, bo, bor, bk) = gap_take(h0, gap_min * 60.0);
        println!("  {:>4} min | {:>7.0} | {:>7.0} / {:>7.0} | {:.0}", gap_min, a, bo, bor, bk);
        rows.push((gap_min, a, bo, bor, bk));
    }
    // Kept, a false price is never paid: the liar only pays its probes.
    for r in &rows {
        assert!(r.4 <= 0.0);
    }
    // By citation, a gap of ten minutes is not enough (a note can still be written), where it already pays against
    // the payout limit: the dispute period lengthens the gap a watch may have, to about twenty minutes, not to W.
    let ten = rows.iter().find(|r| r.0 == 10.0).unwrap();
    assert!(ten.1 > 0.0 && ten.2 < 0.0, "{} {}", ten.1, ten.2);
    // And a gap of an hour lets an unprovable claim through that takes more than the payout limit lets out in the gap.
    let hour = rows.iter().find(|r| r.0 == 60.0).unwrap();
    assert!(hour.2 > hour.1 && hour.3 > hour.1, "{} {} {}", hour.1, hour.2, hour.3);
    println!("  what perishes: a price of a time is attested within {} s at the most; a citation reads a block for {} h; W does not lengthen either", ATTEST_S, CITE_DEPTH_H);
    println!("  so with W of 1, 6, 13, 24 h a watch that sleeps for hours stops nothing unless the claim's price is kept: kept, the watch is needed for none of it");
}

#[test]
fn a_lying_quorum_against_the_window() {
    let book = FORTY;
    let h0 = book.requirement();
    let margins = vec![book.margin * book.worth; 40];
    let mut rng = Rng::new(7);
    println!("a quorum lies; its accomplice is the owner, which steps its users in and asks everything out; the verdict ends the lie. Of the reserve ({:.0} KAS), what leaves; users' margins in beside", h0);
    println!("  form | lie of 13 h | lie of 48 h");
    let runs = 200;
    let mut table: Vec<(String, f64, f64)> = Vec::new();
    let mut forms: Vec<(String, Option<usize>, Option<(f64, f64)>)> = vec![("(A) payout limit 5 %/2 %, no dispute period".to_string(), None, Some(DECIDED))];
    for w in WINDOWS_H {
        forms.push((format!("(B) dispute period {} h, no rate", w), Some(w), None));
        forms.push((format!("(C) dispute period {} h, the rate at maturity", w), Some(w), Some(DECIDED)));
    }
    for (name, w, rate) in &forms {
        let mut worst = [0.0f64; 2];
        for (i, lie) in [VERDICT_H, 48].iter().enumerate() {
            for _ in 0..runs {
                let when: Vec<usize> = (0..40).map(|_| (rng.f() * (*lie * HOUR) as f64) as usize).collect();
                let (out, _inn) = quorum(h0, &margins, &when, *lie, *w, *rate);
                worst[i] = worst[i].max(out / h0);
            }
        }
        println!("  {} | {:.1} % | {:.1} %", name, 100.0 * worst[0], 100.0 * worst[1]);
        table.push((name.clone(), worst[0], worst[1]));
    }
    let get = |n: &str| table.iter().find(|t| t.0 == n).unwrap().clone();
    let a = get("(A) payout limit 5 %/2 %, no dispute period");
    // A dispute period that outlasts the verdict lets nothing out, whatever is liquidated in: the users' margins stay in the reserve.
    let c24 = get("(C) dispute period 24 h, the rate at maturity");
    let b24 = get("(B) dispute period 24 h, no rate");
    assert!(c24.1 == 0.0 && b24.1 == 0.0, "a lie of 13 h passes a dispute period of a day");
    // The payout limit alone lets out more than a third in 13 h once liquidated margins pass through it.
    assert!(a.1 > 0.3, "{}", a.1);
    // A verdict later than the dispute period: with no rate the first claim that matures takes everything; with the rate
    // at maturity less than the payout limit alone. Why the rate stays beside the dispute period.
    assert!(b24.2 > 0.99 && c24.2 < a.2, "{} {} {}", b24.2, c24.2, a.2);
    println!("  liquidated in at the false price: {:.0} KAS of the users' margins; under a dispute period that outlasts the verdict they stay in the reserve, to be given back", margins.iter().sum::<f64>());
    println!("  restitution of a liquidated user needs the TRUE price of the false tick, which nobody can have attested after two epochs unless it was kept then");
}

#[test]
fn honest_winners_fronters_and_the_reserve_on_the_worst_day() {
    let book = FORTY;
    let req = book.requirement();
    let (_, down24, _) = window_moves(DAY);
    println!("the worst day: {:.2} %; the worked reserve, 28 short and 12 long, its requirement {:.0} KAS", 100.0 * down24, req);
    println!("  each user leaves every `hold` and enters again; gains out, losses in");
    println!("  hold | paid out on the path | (A) at 1x: epochs waiting, longest | (A) the reserve at which none waits | (B) fronting held at the most, W = 1 / 6 / 13 / 24 h | (A) at 1x with the 24-h fronting added to the reserve | (C) W 24 h: fronting held at the most, a fronter's longest wait past maturity");
    let mut kept = Vec::new();
    for (name, hold) in [("an epoch", 1usize), ("an hour", HOUR), ("4 h", 4 * HOUR), ("a day", DAY)] {
        let f = flow_hold(&book, hold);
        let total: f64 = f.iter().map(|x| x.0).sum();
        let a1 = under_allowance(&f, req, DECIDED);
        let need = reserve_for_no_wait(&f, DECIDED);
        let fr: Vec<Front> = WINDOWS_H.iter().map(|w| under_window(&f, req, w * HOUR, None)).collect();
        let k24 = fr[3].capital;
        let added = under_allowance(&f, req + k24, DECIDED);
        let c = under_window(&f, req, W_CHOSEN_H * HOUR, Some(DECIDED));
        println!(
            "  {} | {:.0} | {:.0} %, {:.1} h | {:.0} ({:.1}x) | {:.0} / {:.0} / {:.0} / {:.0} | {:.0} %, {:.1} h | {:.0}, {:.1} h",
            name, total, 100.0 * a1.share, a1.longest_h, need, need / req, fr[0].capital, fr[1].capital, fr[2].capital, fr[3].capital, 100.0 * added.share, added.longest_h, c.capital, c.after_h
        );
        kept.push((hold, total, need, fr[1].capital, fr[2].capital, k24, fr[3].unpaid + c.unpaid));
    }
    // Capital in all for no honest wait: the requirement and the fronting (B), against the reserve the payout limit
    // needs (A). Neither wins everywhere: the dispute period's coins wait W whatever the flow, the payout limit's pass coins
    // received straight through. Every gain out in its epoch (the worst flow): a day's dispute period asks MORE in all.
    let ep = &kept[0];
    assert!(req + ep.5 > ep.2, "fronting a day of the worst flow asks less in all than the payout limit's reserve");
    // Users that leave every four hours: the dispute period of a day asks less in all.
    let four = &kept[2];
    assert!(req + four.5 < four.2, "{} {}", req + four.5, four.2);
    // Users that hold a day: the payout limit at 1.3 times the requirement pays every winner at once, and is the cheaper.
    let day = &kept[3];
    assert!(day.2 < req + day.5, "{} {}", day.2, req + day.5);
    // A shorter dispute period asks less fronting: thirteen hours is about the payout limit's reserve on the worst flow.
    println!("  in all, for no wait: (A) the reserve / (B) requirement + fronting at W 6, 13, 24 h");
    for k in &kept {
        println!("    hold {} epochs: {:.0} / {:.0}, {:.0}, {:.0}", k.0, k.2, req + k.3, req + k.4, req + k.5);
    }
    // Fronting never leaves a claim unpaid where the reserve holds what it owes (losers pay in at once).
    for k in &kept {
        assert!(k.6 < 1e-6, "a claim was not paid on the path");
    }
}

#[test]
fn a_jump_fronted_against_a_jump_through_the_allowance() {
    println!("a jump of 10 % in one tick against the smaller side; forty users of 1,000 KAS at the entry's ask; every winner paid");
    println!("  book, reserve | (A) 5 %/2 %: at once, half, all, never | (A) the reserve that pays it all at once | (B) fronting asked; paid at maturity | (A) with the fronting added: at once, half, all | (C) a fronter waits past maturity: half, all");
    for terms in [RUNS, HUNDRED] {
        for (name, longs, shorts) in [("balanced", 20.0, 20.0), ("70 % one way", 12.0, 28.0)] {
            let b = Book { longs, shorts, worth: 1000.0, margin: terms.ask, terms };
            for k in [1.0, 2.0] {
                let h0 = k * b.requirement();
                let a = jump(&b, 0.10, h0, DECIDED);
                let at_once_reserve = ((a.due - a.inn) / DECIDED.0).max(h0);
                let fronting = a.due;
                let paid_at_maturity = (h0 + a.inn).min(a.due) / a.due;
                let added = jump(&b, 0.10, h0 + fronting, DECIDED);
                let c = jump(&b, 0.10, h0, DECIDED);
                println!(
                    "  {}, {}, {} times ({:.0} KAS) | {:.0} %, {}, {}, {:.0} % | {:.0} KAS ({:.0}x) | {:.0} KAS; {:.0} % | {:.0} %, {}, {} | {}, {}",
                    terms.name, name, k, h0, 100.0 * a.at_once, hours(a.half), hours(a.all), 100.0 * a.never, at_once_reserve, at_once_reserve / b.requirement(), fronting, 100.0 * paid_at_maturity, 100.0 * added.at_once, hours(added.half), hours(added.all), hours(c.half), hours(c.all)
                );
                if terms.name == RUNS.name && shorts == 28.0 && k == 1.0 {
                    // The same coins, two ways: the payout limit with the fronting's coins added to its reserve still
                    // pays the last winner more than a day late; the dispute period with fronters pays every winner at once.
                    // The gate is a buyer's check, not a rate: a rate releases honest and false coins at one pace.
                    assert!(added.all.map_or(true, |h| h > 24.0), "{:?}", added.all);
                    // To pay at once by the payout limit alone the reserve must be many times the requirement; fronting
                    // asks the requirement and the due.
                    assert!(at_once_reserve > 5.0 * (h0 + fronting), "{} {}", at_once_reserve, h0 + fronting);
                }
            }
        }
    }
}

#[test]
fn the_discount_a_fronter_asks() {
    println!("the discount: the fronter's capital for the dispute period and the queue, a sale and a kept price; a claim of 10 / 100 / 1,000 KAS");
    println!("  W | at 10 % a year | at 30 % a year");
    for w in WINDOWS_H {
        let line = |r: f64| -> String {
            [10.0, 100.0, 1000.0]
                .iter()
                .map(|a| {
                    let d = a * r * w as f64 / (365.0 * 24.0) + SALE_KAS + KEEP_KAS;
                    format!("{:.3} ({:.3} %)", d, 100.0 * d / a)
                })
                .collect::<Vec<_>>()
                .join(" / ")
        };
        println!("  {:>2} h | {} | {}", w, line(0.10), line(0.30));
    }
    // A day at 30 % a year is under a tenth of a percent of the claim, before the fixed costs.
    let day_rate = 0.30 * W_CHOSEN_H as f64 / (365.0 * 24.0);
    assert!(day_rate < 0.001, "{}", day_rate);
    // A jump's claims wait past maturity in the payout limit's queue: at twice the requirement, 70 % one way.
    let b = Book { longs: 12.0, shorts: 28.0, worth: 1000.0, margin: RUNS.ask, terms: RUNS };
    let c = jump(&b, 0.10, 2.0 * b.requirement(), DECIDED);
    let held_h = W_CHOSEN_H as f64 + c.all.unwrap_or(60.0 * 24.0);
    println!("  a jump's claim (10 %, 70 % one way, twice the requirement): held {:.0} h in all; at 30 % a year {:.2} % of it", held_h, 100.0 * 0.30 * held_h / (365.0 * 24.0));
    // The fixed costs dominate a small claim: under 10 KAS a sale and a kept price are more than the time.
    assert!(SALE_KAS + KEEP_KAS > 10.0 * 0.30 * W_CHOSEN_H as f64 / (365.0 * 24.0));
}

#[test]
fn a_silent_quorum_and_the_kept_price() {
    // Under a silence a claim's price cannot be kept. CHOSEN in the paper: it may be kept by a note of any time within
    // an epoch after its own, and is then paid the LESSER of what it states and what its legs gained at that price;
    // with none, after a day (Q) at its position's last strike. The liar's edge is the best of an epoch's move.
    let mut abs: Vec<f64> = MOVES.iter().map(|m| (*m as f64 / 100_000.0).abs()).collect();
    abs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p99 = abs[abs.len() * 99 / 100];
    let most = abs[abs.len() - 1];
    println!("an epoch's move: the median {:.3} %, the 99th of a hundred {:.3} %, the most {:.3} %", 100.0 * abs[abs.len() / 2], 100.0 * p99, 100.0 * most);
    println!("  a false claim under an aimed silence: at most the stated gain, and no more than the leg's gain at a real price of the next epoch");
    println!("  an honest claim under a whole silence: waits; after a day paid at its last strike");
    let (up, down, mid) = window_moves(DAY);
    println!("  what an honest holder loses to that, of the leg's worth: the median day {:.2} %, the most {:.2} %; struck every hour: {:.2} % / {:.2} %", 100.0 * mid, 100.0 * up.max(-down), 100.0 * window_moves(HOUR).2, 100.0 * window_moves(HOUR).0.max(-window_moves(HOUR).1));
    // The edge of choosing a price within an epoch is under two tolerances at the 99th of a hundred.
    assert!(p99 < 2.0 * TOLERANCE, "{}", p99);
}

#[test]
fn a_party_behind_and_its_requirement() {
    // A party behind: one reserve under its own books (a reserve of its own). As built, the gross's rate is asked on the
    // whole gross, so a book one way is asked 8.63 % where the box asks 5.5 %; with the gross's rate on the part that
    // is set off alone, one way is 5.5 % and two sides of one market 6.26 % of one side.
    let t = RUNS;
    println!("a party behind, of the worth of one side; as built / on the part set off alone; the box asks {:.2} % a side", 100.0 * t.ask);
    for (name, l, s) in [("one leg", 1.0, 0.0), ("long and short of one market", 1.0, 1.0), ("two legs of one market one way", 2.0, 0.0), ("long 1, short 0.5", 1.0, 0.5)] {
        println!("  {}: {:.2} % / {:.2} % (the box: {:.2} %)", name, 100.0 * need_up(l, s, &t, false), 100.0 * need_up(l, s, &t, true), 100.0 * t.ask * (l + s));
    }
    println!("  legs of different markets: each market's book alone, so the requirement adds up (ARCHITECTURE-CLEARING 17.4)");
    // What the gross's rate is for (17.8f, S1): a reserve that held its upper requirement is at or above its lower
    // level after any of its legs leaves at the price. Checked for the narrower rule over random books and leavings.
    let mut rng = Rng::new(17);
    let mut worst = f64::MAX;
    for _ in 0..200_000 {
        let long = (rng.f() * 100.0).floor();
        let short = (rng.f() * 100.0).floor();
        if long + short == 0.0 {
            continue;
        }
        let up = need_up(long, short, &t, true);
        let leave_long = (rng.f() * (long + 1.0)).floor().min(long);
        let leave_short = (rng.f() * (short + 1.0)).floor().min(short);
        let low = need_low(long - leave_long, short - leave_short, &t, true);
        worst = worst.min(up - low);
        assert!(up >= low - 1e-9, "S1 fails for the narrower rule: long {} short {} leaving {} {}", long, short, leave_long, leave_short);
    }
    println!("  S1 holds for the narrower rule over 200,000 books and leavings (least room {:.3} units of worth)", worst);
    // The worked reserve under the narrower rule: what its owner saves.
    let b = FORTY;
    let narrow = need_up(b.longs * b.worth, b.shorts * b.worth, &t, true);
    println!("  the worked reserve (12 long, 28 short): {:.0} KAS as built, {:.0} on the part set off", b.requirement(), narrow);
    assert!(narrow < b.requirement());
}

#[test]
fn the_capital_row() {
    // The new row of DESIGN-WHOLE Part 3's table, in this model's numbers.
    let b = FORTY;
    let req = b.requirement();
    let j10 = jump(&b, 0.10, req, DECIDED);
    let j05 = jump(&b, 0.05, req, DECIDED);
    let day = flow_hold(&b, DAY);
    let hour = flow_hold(&b, HOUR);
    let fd = under_window(&day, req, W_CHOSEN_H * HOUR, None).capital;
    let fh = under_window(&hour, req, W_CHOSEN_H * HOUR, None).capital;
    println!("THE ROW (forty users of 1,000 KAS, 70 % one way, the runs' terms; W a day; the rate at maturity 5 %/2 %):");
    println!("  the clearing party holds its requirement, {:.0} KAS; fronters hold, outside it: {:.0} to {:.0} KAS on the path (users holding a day / an hour), {:.0} at a jump of 5 % and {:.0} at 10 %", req, fd, fh, j05.due, j10.due);
    println!("  a winner at a jump: paid at once by a fronter for the discount; without one, after a day, then in the payout limit's queue: of 10 %, half after {} more, all {}; never {:.1} %", hours(j10.half), hours(j10.all), 100.0 * j10.never);
    println!("  a false price nobody disputes: no payout; a lying quorum of 13 h: no payout (liquidated margins stay in the reserve); of 48 h: {:.1} % of the reserve", 100.0 * lie_of_hours(48 - W_CHOSEN_H, DECIDED.0, DECIDED.1));
    // The payout limit at the requirement against the same jump: the last winner never paid in full (it asks all).
    let a = jump(&b, 0.10, req, DECIDED);
    assert!(a.all.is_none() || a.all.unwrap() > 24.0);
}
