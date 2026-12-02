//! The model of `docs/DESIGN-STATEMENT-HARDENING.md`: what a false statement that nobody disputes takes from a
//! reserve, today and under the paper's rules; what a watcher is paid; what the rules cost an honest user. Research
//! only: no script, no builder, no crate of the workspace is used. Standard library alone; it is compiled and run by
//! itself: `rustc --edition 2021 --test -O research_statement_stakes.rs -o OUT && OUT --nocapture`.
//!
//! Every assumption is a named constant below, with where it is from. Amounts are in KAS (as f64: the model asks
//! no question of the scripts' integer arithmetic), times in seconds. A reserve's holding is its reserve. What a test
//! asserts holds for every case it runs; everything else is printed.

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
const DAY_S: f64 = 86_400.0;

// ---- The terms of the runs (docs/LIVE-27.md, LIVE-29.md; ARCHITECTURE-CLEARING.md 15.18).
/// The bond rate of a position (`KpfStmtState` 188-190: the pot at the rate): a bond of 3 on 30 KAS in live run 29.
const BOND_RATE: f64 = 0.10;
/// The least bond of a reserve-backed position's statement (`CALL_BOND_MIN`, `KpfStmtState` 109, 209-210).
const BOND_MIN: f64 = 0.2;
/// What a leaving's or a mark's bond holds for its note (`NOTE_BACK`, 15.21). Given back where a price point lapses
/// (`KpfStmtDisputePoint` 183-200), so it is never counted at stake here.
const NOTE_BACK: f64 = 5.0;
const LATENESS_S: f64 = 10.0;
/// The least dispute period the paper holds a reserve to (15.18: 60 s, 600 DAA).
const PERIOD_S: f64 = 60.0;
/// A user's next statement, with its time written when it states: its time and twice the longest a statement
/// lives (`KpfBackedAnswerWithdrawClose` 298; 14.2): 260 s at these periods.
const LIVES_S: f64 = 2.0 * (LATENESS_S + 2.0 * PERIOD_S);

// ---- A watcher (15.18, live run 27).
/// A loop's round with nothing to do and acting: 17 to 35 s (the task's measure; 15.18 has 17 to 37).
const ROUND_MIN_S: f64 = 17.0;
const ROUND_MAX_S: f64 = 35.0;
/// A statement is seen about 6 s into a round (15.18, after the folder was asked in one question).
const SEE_S: f64 = 6.0;
/// A dispute lands 4 to 10 s after it is sent (4 s in live run 26; 100 DAA kept for it).
const LAND_MIN_S: f64 = 4.0;
const LAND_MAX_S: f64 = 10.0;

// ---- The reserve's requirement at the runs' terms (`KpfBackedOpenLeg` 292-311): 5.5 % of the net worth (the maintenance
// rate and the tolerance) and 3.13 % of the gross (the upper level of the rate on the gross, S1).
const REQ_NET: f64 = 0.055;
const REQ_GROSS: f64 = 0.0313;

// ---- The paper's rules (CHOSEN HERE in the paper).
/// (a) A statement's bond is no less than this share of what it takes from the reserve.
const SHARE: f64 = 0.10;
/// (d) A reserve lets out at most this share of what it holds at once, and REFILL_H more an hour; what a note that
/// pays the reserve brings in fills it again, up to the burst.
const BURST: f64 = 0.10;
const REFILL_H: f64 = 0.02;

// ---- X12 (docs/RESEARCH-PASSIVE-SHARD.md, the review's W1 and W6; 15.23).
/// What a user that chooses when each leg leaves gains a leg beyond a fair leaving, in basis points (the reviewer's
/// replay: the runs' terms with a spread of 5; and a hundred times).
const X12_EDGE_RUNS_BP: f64 = 23.8;
const X12_EDGE_100X_BP: f64 = 8.0;
/// Two readers of one tick: the 99th of a hundred (one machine, 0.5 to 2 s apart), and the most of two processes.
const SAFETY_99_BP: f64 = 7.42;
const SAFETY_MOST_BP: f64 = 15.54;

/// A small generator, so that the model is the same at every run.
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

/// The bond of a reserve-backed position's statement today: the pot at the rate, `BOND_MIN` at the least (`KpfStmtState`
/// 190, 209-210), the note's part aside.
fn bond_rule(pot: f64) -> f64 {
    (pot * BOND_RATE).max(BOND_MIN)
}

/// (a): no less than `SHARE` of what the statement takes from the reserve.
fn bond_design(pot: f64, take: f64) -> f64 {
    bond_rule(pot).max(SHARE * take)
}

/// What a lie of `take` is worth to its maker where a dispute in time comes with probability `p`: it is paid
/// where nobody disputes it, and it loses its bond where somebody does (a price point that lapses: half to the
/// disputer, half to the copy, `KpfStmtDisputePoint` 182-200; an end answered wrong loses it all, `KpfBackedAnswerWithdrawClose` 123-133).
fn ev(p: f64, take: f64, bond: f64) -> f64 {
    (1.0 - p) * take - p * bond
}

/// The least `p` at which a lie of `take` with `bond` does not pay.
fn break_even(take: f64, bond: f64) -> f64 {
    take / (take + bond)
}

/// The share of what is taken that a bond must be for a lie to lose at `p`.
fn share_for(p: f64) -> f64 {
    (1.0 - p) / p
}

/// One watcher's chance to land a dispute within `window` seconds of a statement's landing (the time left is the
/// period at the least: the last time to dispute is `t0 + lateness + period`, `KpfStmtDisputePoint` 132-138).
fn catch_one(window: f64, rng: &mut Rng, n: usize) -> f64 {
    let mut k = 0usize;
    for _ in 0..n {
        let round = rng.range(ROUND_MIN_S, ROUND_MAX_S);
        let wait = rng.range(0.0, round);
        let land = rng.range(LAND_MIN_S, LAND_MAX_S);
        if wait + SEE_S + land <= window {
            k += 1;
        }
    }
    k as f64 / n as f64
}

/// `k` watchers alike and apart, each running a share `up` of the time.
fn catch_many(c1: f64, up: f64, k: i32) -> f64 {
    1.0 - (1.0 - up * c1).powi(k)
}

/// The payout limit after `epochs` of refilling, of a reserve that holds `held`.
fn refill(level: f64, held: f64, epochs: f64, burst: f64, refill_h: f64) -> f64 {
    (level + refill_h / 12.0 * held * epochs).min(burst * held)
}

/// What a liar that nobody disputes and that asks everything every epoch has taken after each hour of `hours`.
fn liar_alone(h0: f64, hours: usize, burst: f64, refill_h: f64) -> Vec<f64> {
    let mut held = h0;
    let mut level = burst * held;
    let mut paid = 0.0;
    let mut out = Vec::new();
    for e in 0..hours * 12 {
        if e > 0 {
            level = refill(level, held, 1.0, burst, refill_h);
        }
        let pay = level.min(held);
        level -= pay;
        held -= pay;
        paid += pay;
        if (e + 1) % 12 == 0 {
            out.push(paid);
        }
    }
    out
}

/// Honest payouts on the feed's path, the worst way (every gain taken out in its epoch; a loss paid in, and what it
/// brings fills the payout limit again). A reserve of a gross worth of 1 with the net `net` (1: all one way; 0.5: set
/// off by half), its users long (`way` 1) or short (-1), holding its requirement. What it says: the share of epochs
/// in which a payment waits, the longest wait in hours, the most that waits (of the reserve), and the least the
/// reserve held (of the reserve).
fn honest(net: f64, way: f64, burst: f64, refill_h: f64) -> (f64, f64, f64, f64) {
    let h0 = net * REQ_NET + REQ_GROSS;
    let mut held = h0;
    let mut level = burst * held;
    let mut queue = 0.0f64;
    let (mut waited, mut run, mut longest) = (0usize, 0usize, 0usize);
    let mut most = 0.0f64;
    let mut least = 1.0f64;
    for (i, m) in MOVES.iter().enumerate() {
        if i > 0 {
            level = refill(level, held, 1.0, burst, refill_h);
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
        least = least.min(held / h0);
    }
    (waited as f64 / MOVES.len() as f64, longest as f64 * EPOCH_S / 3600.0, most, least)
}

/// A day of an attacker against a reserve of `h0`, with `accounts` positions of `pot` each (one lie a position a
/// `LIVES_S`), each lie disputed in time with probability `p`. Today: a lie asks everything at once and is paid at
/// once (any key, any account of the registry: the bond of the position it is stated on). Under the paper: the bond
/// is `bond_design`, and the reserve pays through the payout limit; a lie asks what the payout limit holds, and only where
/// that pays its maker in expectation. What it says: the attacker's net and the reserve's loss.
fn day(p: f64, h0: f64, pot: f64, positions: usize, design: bool, rng: &mut Rng) -> (f64, f64) {
    let mut held = h0;
    let mut level = BURST * held;
    let (mut net, mut lost) = (0.0, 0.0);
    let lies = (positions as f64 * DAY_S / LIVES_S) as usize;
    let per_epoch = lies as f64 / (DAY_S / EPOCH_S);
    let mut owed = 0.0f64;
    let mut t = 0.0f64;
    for e in 0..(DAY_S / EPOCH_S) as usize {
        if design && e > 0 {
            level = refill(level, held, 1.0, BURST, REFILL_H);
        }
        t += per_epoch;
        while t >= 1.0 {
            t -= 1.0;
            let take = if design { level.min(held) } else { held };
            if take <= 0.0 {
                break;
            }
            let bond = if design { bond_design(pot, take) } else { bond_rule(pot) };
            if ev(p, take, bond) <= 0.0 {
                break;
            }
            if rng.f() < p {
                net -= bond;
            } else {
                owed += take;
            }
            let pay = if design { owed.min(level).min(held) } else { owed.min(held) };
            owed -= pay;
            if design {
                level -= pay;
            }
            held -= pay;
            net += pay;
            lost += pay;
        }
    }
    (net, lost)
}

#[test]
fn the_readers_sum_and_the_cheapest_lie_today() {
    // The reader: a position of 5 KAS (a bond of 0.5) against a reserve of 60.
    let p_reader = break_even(60.0, bond_rule(5.0));
    // The cheapest: a step (kind 9, anyone's) on any reserve-backed position of the registry at the least bond.
    let p_step = break_even(60.0, bond_rule(1.0));
    // A reserve of 600 against the same.
    let p_600 = break_even(600.0, bond_rule(1.0));
    println!("today: a lie of the whole reserve pays unless disputed in time with probability above");
    println!("  reserve 60, bond 0.5 (the reader's): {:.4}", p_reader);
    println!("  reserve 60, bond 0.2 (a step on any position): {:.4}", p_step);
    println!("  reserve 600, bond 0.2: {:.5}", p_600);
    assert!(p_reader > 0.99 && p_reader < 0.995);
    assert!(p_step > p_reader);
}

#[test]
fn the_share_a_bond_must_be() {
    println!("p (a dispute in time) | share of the withdrawal | an honest winner posts beyond the rule's bond and NOTE_BACK, for a gain of 1, 10, 100 KAS");
    for p in [0.5, 0.9, 0.99] {
        let s = share_for(p);
        println!("  {:.2} | {:.4} | {:.3} {:.2} {:.1}", p, s, s * 1.0, s * 10.0, s * 100.0);
        // At that share a lie is worth nothing, whatever it takes.
        for take in [1.0, 10.0, 100.0, 1000.0] {
            assert!(ev(p, take, s * take).abs() < 1e-9 * take);
        }
    }
    println!("the paper's share {} : a lie loses at p above {:.4}", SHARE, 1.0 / (1.0 + SHARE));
    println!("what a reserve-backed position of 5 KAS posts to take a gain (kind 8: the rule's bond or the share, and NOTE_BACK; all of it back at the settlement)");
    for take in [1.0, 10.0, 100.0] {
        println!("  gain {:>5}: today {:.2}  under (a) {:.2}", take, bond_rule(5.0) + NOTE_BACK, bond_design(5.0, take) + NOTE_BACK);
    }
    assert!((bond_design(5.0, 100.0) - 10.0).abs() < 1e-12);
}

#[test]
fn under_the_paper_no_lie_pays_where_nine_in_ten_or_more_are_disputed() {
    // EV <= (1 - p) T - p T SHARE < 0 for p > 1 / (1 + SHARE), and the rule's bond only adds to it.
    for pot in [0.5, 2.0, 5.0, 30.0, 500.0] {
        for p in [0.91, 0.95, 0.99] {
            let mut take = 0.01;
            while take < 100_000.0 {
                assert!(ev(p, take, bond_design(pot, take)) < 0.0, "pot {pot} p {p} take {take}");
                take *= 1.1;
            }
        }
    }
    // And today the same p leaves the large lie paying.
    assert!(ev(0.95, 60.0, bond_rule(5.0)) > 0.0);
    assert!(ev(0.99, 60.0, bond_rule(5.0)) > 0.0);
}

#[test]
fn a_watcher_against_the_dispute_period() {
    let mut rng = Rng::new(7);
    println!("one watcher that runs all the time: a dispute lands in time (live run 27: 1 of 3 at 20 s, 3 of 3 at 60 s)");
    let mut at = Vec::new();
    for w in [20.0, 30.0, 40.0, 50.0, 60.0, 120.0] {
        let c = catch_one(w, &mut rng, 200_000);
        at.push(c);
        println!("  period {:>4} s: {:.3}", w, c);
    }
    assert!(at[0] > 0.15 && at[0] < 0.5);
    assert!(at[4] > 0.999);
    let c60 = at[4];
    println!("at 60 s, watchers that run a share of the time (p):");
    for up in [0.5, 0.9, 0.95, 0.99] {
        println!("  up {:.2}: one {:.3}, two {:.4}, three {:.5}", up, catch_many(c60, up, 1), catch_many(c60, up, 2), catch_many(c60, up, 3));
    }
}

#[test]
fn a_liar_nobody_disputes_takes_no_more_than_the_allowance() {
    for h0 in [60.0, 600.0] {
        let paid = liar_alone(h0, 24, BURST, REFILL_H);
        for (i, x) in paid.iter().enumerate() {
            let hours = (i + 1) as f64;
            assert!(*x <= (BURST + REFILL_H * hours) * h0 + 1e-9);
        }
        println!(
            "reserve {}: with nobody disputing, today all of it at once; under (d) {:.1} % in an hour, {:.1} % in eight, {:.1} % in a day (the bound: {:.0}, {:.0}, {:.0} %)",
            h0,
            100.0 * paid[0] / h0,
            100.0 * paid[7] / h0,
            100.0 * paid[23] / h0,
            100.0 * (BURST + REFILL_H),
            100.0 * (BURST + 8.0 * REFILL_H),
            100.0 * (BURST + 24.0 * REFILL_H)
        );
    }
}

#[test]
fn the_allowance_against_honest_payouts_on_the_feed() {
    println!("burst, refill an hour | a lie nobody disputes takes at most (1 h, 8 h, 24 h) | honest payouts wait: share of epochs, longest h, most waiting (of the reserve)");
    println!("  (the worst way: every gain out in its epoch; all one way, long / short; set off by half, long / short)");
    let sizes: [(f64, f64); 5] = [(0.05, 0.01), (0.10, 0.01), (0.10, 0.02), (0.15, 0.03), (0.25, 0.05)];
    for (b, r) in sizes {
        let mut line = format!("  {:.0} %, {:.0} % | {:.0} / {:.0} / {:.0} % |", b * 100.0, r * 100.0, 100.0 * (b + r), 100.0 * (b + 8.0 * r), (100.0 * (b + 24.0 * r)).min(100.0));
        for (net, way) in [(1.0, 1.0), (1.0, -1.0), (0.5, 1.0), (0.5, -1.0)] {
            let (w, l, q, _) = honest(net, way, b, r);
            line += &format!(" {:.0} % {:.1} h {:.2};", 100.0 * w, l, q);
        }
        println!("{}", line);
    }
    for (net, way) in [(1.0, 1.0), (1.0, -1.0), (0.5, 1.0), (0.5, -1.0)] {
        let (_, _, _, least) = honest(net, way, 10.0, 10.0);
        println!("with no payout limit (net {}, way {}): the reserve held at the least {:.2} of its reserve on this path", net, way, least);
    }
}

#[test]
fn a_day_of_an_attacker() {
    let mut rng = Rng::new(11);
    const RUNS: usize = 200;
    println!("a day, ten positions of 5 KAS, one lie a position every {} s; p a dispute in time; the mean of {} days", LIVES_S, RUNS);
    println!("  p | reserve | today: attacker's net, reserve's loss | under (a) and (d): attacker's net, reserve's loss");
    for h0 in [60.0, 600.0] {
        for p in [0.0, 0.5, 0.8, 0.9, 0.95, 0.99] {
            let (mut n0, mut l0, mut n1, mut l1) = (0.0, 0.0, 0.0, 0.0);
            for _ in 0..RUNS {
                let (a, b) = day(p, h0, 5.0, 10, false, &mut rng);
                let (c, d) = day(p, h0, 5.0, 10, true, &mut rng);
                n0 += a / RUNS as f64;
                l0 += b / RUNS as f64;
                n1 += c / RUNS as f64;
                l1 += d / RUNS as f64;
                if p >= 0.91 {
                    // Under the paper a lie does not pay there, so a rational attacker states none.
                    assert!(c == 0.0 && d == 0.0);
                }
                // Whatever p, the reserve loses no more in a day than its payout limit lets out.
                assert!(d <= (BURST + 24.0 * REFILL_H) * h0 + 1e-9);
            }
            println!("  {:.2} | {:>4} | {:>8.1} {:>6.1} | {:>8.1} {:>6.1}", p, h0, n0, l0, n1, l1);
        }
    }
}

#[test]
fn a_user_that_holds_off_its_own_liquidation() {
    // X11. Today a statement answered wrong or lapsed writes no time: the user states again at once and pays half
    // the rule's bond a round (a round: the period and the answer). Under rule (i) its time is written when it
    // states: one statement in two lives, so the position is free for a step at least half the time.
    let round = PERIOD_S + 30.0;
    for pot in [5.0, 30.0] {
        let a_day = DAY_S / round * bond_rule(pot) / 2.0;
        println!("X11: a position of {} KAS held off all day today costs {:.0} KAS; under rule (i) it cannot be held more than {:.0} % of the time", pot, a_day, 100.0 * (LATENESS_S + 2.0 * PERIOD_S) / LIVES_S);
    }
    assert!((LATENESS_S + 2.0 * PERIOD_S) / LIVES_S <= 0.5);
}

#[test]
fn x12_a_price_checked_on_one_side() {
    println!("X12: the chooser's edge a leg today: {} bp at the runs' terms, {} at a hundred times", X12_EDGE_RUNS_BP, X12_EDGE_100X_BP);
    println!("  checked on one side, an honest leg that leaves at a loss states its price the safety worse: {} bp (99th) to {} (the most measured)", SAFETY_99_BP, SAFETY_MOST_BP);
    for worth in [10.0, 100.0, 1000.0] {
        println!("  a leg worth {:>6} KAS: {:.3} to {:.3} KAS a losing leaving", worth, worth * SAFETY_99_BP / 1e4, worth * SAFETY_MOST_BP / 1e4);
    }
    println!("  where half the leavings lose: {:.1} to {:.1} bp a leg on average", SAFETY_99_BP / 2.0, SAFETY_MOST_BP / 2.0);
    assert!(SAFETY_MOST_BP < X12_EDGE_RUNS_BP);
}
