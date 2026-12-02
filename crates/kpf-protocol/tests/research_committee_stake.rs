//! Research (`docs/DESIGN-COMMITTEE-STAKE.md`; 3 December 2026; a model, no script): the founder's three proposals
//! of the day on a committee's deposit. (1) The judge fed by committees' deposits, never on its own committee's
//! charges. (2) No cap on what a member deposits, a cap on its weight in the quorum. (3) A committee's deposit as the
//! size of what it may decide, by allotments to reserves. And the two rows of `docs/ACCEPTANCE-BREAK-EVEN.md` they move:
//! a third of the weight that refuses, two thirds that lie.
//!
//! Standard library alone: `rustc --edition 2021 --test -O FILE -o OUT.exe`, then `OUT.exe --nocapture
//! --test-threads 1`. What a test asserts can fail; everything else is printed.
//!
//! Assumptions, each named where it is used:
//! - Fifteen members; a price needs 6,700 bps of the total weight (`KpfEpochTable.attest`, 105-106); a full committee's
//!   member changes hands only to a bid of the lightest member's stake and a twentieth more, and no member may be lighter
//!   than the one outbid (`KpfCommittee.join`, 367-375). Stakes in whole KAS. Members are ranked by STAKE (a deposit),
//!   and only the weight a price needs is capped.
//! - The judge of `JudgeParams::testnet` (`judge.rs` 124-126): the trailing side takes the lead at 1.25 times the
//!   leader's total, a round of 12 h from each change of lead, stake aged 7 days before the charge, a tenth of the
//!   losers' stake burned, 100 KAS the least stake; a charge contested within an hour (`committee.rs` 230-231).
//! - The reserve of `research_whole.rs` (DESIGN-WHOLE 2.7 c): forty users of 1,000 KAS, 28 long and 12 short, margins
//!   of 5.5 %, the reserve at its requirement of 2,132 KAS, a gross of 40,000. The payout limit as decided
//!   (DESIGN-WHOLE, "Decided" 7): 5 % at once and 2 % an hour of what the reserve holds; epochs of 300 s.
//! - ASSUMED, measured by nobody: a member's cost of capital 10 % a year; a member's running cost 1 KAS a day; 2,000
//!   operations a day under one committee; 50 disputed price points a day a market; a member's outages last ten
//!   minutes on the mean, exponentially, at an uptime of 99 % or 99.9 %.

#![allow(dead_code)]

const N: usize = 15;
const QUORUM_BPS: i64 = 6_700;
const BPS: i64 = 10_000;
/// `JudgeParams::testnet`: the lead factor (bps), the round (h), the burn (bps), the least stake (KAS).
const MU_BPS: i64 = 12_500;
const ROUND_H: f64 = 12.0;
const CONTEST_H: f64 = 1.0;
const JUDGE_BURN: f64 = 0.10;
const MIN_STAKE: i64 = 100;
/// What a slash pays the charge's author: a tenth (`KpfCommittee.rewardOf`, `REWARD_DIV`).
const REWARD: f64 = 0.10;
/// The decided payout limit; epochs of an hour; the earliest verdict (DESIGN-COMMITTEE-LIMITS 2.3).
const BURST: f64 = 0.05;
const REFILL_H: f64 = 0.02;
const EPOCHS_H: usize = 12;
const VERDICT_H: usize = 13;
/// The book of `research_whole.rs`.
const RESERVE: f64 = 2_132.0;
const USERS: usize = 40;
const MARGIN: f64 = 55.0;
const GROSS: f64 = 40_000.0;
/// Assumed (header).
const CAPITAL_COST: f64 = 0.10;
const MEMBER_RUN_KAS_DAY: f64 = 1.0;
const OPS_DAY: f64 = 2_000.0;
const ORACLE_FEE: f64 = 0.002;
const DISPUTES_DAY: f64 = 50.0;
const OUTAGE_S: f64 = 600.0;

fn quorum_of(total: i64) -> i64 {
    ((total as i128 * QUORUM_BPS as i128 + BPS as i128 - 1) / BPS as i128) as i64
}

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407) | 1)
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn exp(&mut self, mean: f64) -> f64 {
        -mean * (1.0 - self.f()).ln()
    }
}

// ================= 1. Weight capped, deposit not =================

/// How a member's weight in the quorum is capped. Every rule leaves the stake (the deposit) whole.
#[derive(Clone, Copy, Debug)]
enum Rule {
    /// As built: the weight is the stake.
    NoCap,
    /// A number the committee names.
    Fixed(i64),
    /// A multiple of the least taken member's stake.
    Least(i64),
    /// The median taken member's stake.
    Median,
    /// A share of all the stake, in bps.
    Share(i64),
}

impl Rule {
    fn name(&self) -> String {
        match *self {
            Rule::NoCap => "no cap (as built)".into(),
            Rule::Fixed(c) => format!("a number, {c} KAS"),
            Rule::Least(k) => format!("{k} x the least member"),
            Rule::Median => "the median member".into(),
            Rule::Share(b) => format!("{} % of all stake", b / 100),
        }
    }
    fn cap(&self, st: &[i64]) -> Option<i64> {
        let mut taken: Vec<i64> = st.iter().copied().filter(|x| *x > 0).collect();
        taken.sort();
        match *self {
            Rule::NoCap => None,
            Rule::Fixed(c) => Some(c),
            Rule::Least(k) => Some(taken[0] * k),
            Rule::Median => Some(taken[taken.len() / 2]),
            Rule::Share(b) => Some(st.iter().sum::<i64>() * b / BPS),
        }
    }
}

fn weights(st: &[i64], r: Rule) -> Vec<i64> {
    match r.cap(st) {
        None => st.to_vec(),
        Some(c) => st.iter().map(|s| (*s).min(c)).collect(),
    }
}

/// The ratchet of the fixed cap: raised to the least member when every one of the fifteen holds more; never lowered.
fn ratchet(cap: i64, st: &[i64]) -> i64 {
    if st.len() == N && st.iter().all(|s| *s > cap) {
        *st.iter().min().unwrap()
    } else {
        cap
    }
}

/// The least stake of any set of members whose weight reaches the quorum (what a quorum that lies has at stake at the
/// least, its members already held), and its number of members. Every one of the 2^15 sets.
fn cheapest_quorum(st: &[i64], r: Rule) -> (i64, usize) {
    let w = weights(st, r);
    let q = quorum_of(w.iter().sum());
    let mut best = (i64::MAX, 0usize);
    for m in 1u32..(1u32 << N) {
        let (mut ws, mut ss) = (0i64, 0i64);
        for i in 0..N {
            if (m >> i) & 1 == 1 {
                ws += w[i];
                ss += st[i];
            }
        }
        if ws >= q && ss < best.0 {
            best = (ss, m.count_ones() as usize);
        }
    }
    best
}

/// The fewest members whose weight reaches the quorum.
fn fewest_members(st: &[i64], r: Rule) -> usize {
    let mut w = weights(st, r);
    let q = quorum_of(w.iter().sum());
    w.sort_by(|a, b| b.cmp(a));
    let mut acc = 0;
    for (i, x) in w.iter().enumerate() {
        acc += x;
        if acc >= q {
            return i + 1;
        }
    }
    N + 1
}

/// What an outsider deposits to hold a quorum of a full committee of honest members `h`: it outbids the lightest member k
/// times (each bid at least that member's stake and a twentieth, and none of its members lighter than the next it
/// outbids), then tops all its members up alike until their weight reaches the quorum under the rule. The least over k;
/// with the number of members.
fn outsider(h: &[i64], r: Rule) -> Option<(i64, usize)> {
    let mut hs = h.to_vec();
    hs.sort();
    let mut best: Option<(i64, usize)> = None;
    for k in 1..=N {
        let last = hs[k - 1];
        let floors: Vec<i64> = (0..k)
            .map(|j| if j + 1 == k { last + last / 20 } else { (hs[j] + hs[j] / 20).max(last) })
            .collect();
        let rest = hs[k..].to_vec();
        let ok = |d: i64| -> bool {
            let mut t: Vec<i64> = floors.iter().map(|f| f + d).collect();
            t.extend(rest.iter());
            let w = weights(&t, r);
            w[..k].iter().sum::<i64>() >= quorum_of(w.iter().sum())
        };
        let top = 1_000_000_000i64;
        if !ok(top) {
            continue;
        }
        let d = if ok(0) {
            0
        } else {
            let (mut lo, mut hi) = (0i64, top);
            while hi - lo > 1 {
                let mid = (lo + hi) / 2;
                if ok(mid) {
                    hi = mid
                } else {
                    lo = mid
                }
            }
            hi
        };
        let cost = floors.iter().sum::<i64>() + k as i64 * d;
        if best.map_or(true, |(c, _)| cost < c) {
            best = Some((cost, k));
        }
    }
    best
}

/// The least stake a single key needs in `seats` members (each alike) to hold the quorum alone against honest members of
/// `honest` each (the rest of fifteen), or none up to a billion KAS.
fn alone(members: usize, honest: i64, r: Rule) -> Option<i64> {
    let ok = |x: i64| -> bool {
        let mut t = vec![x; members];
        t.extend(vec![honest; N - members]);
        let w = weights(&t, r);
        w[..members].iter().sum::<i64>() >= quorum_of(w.iter().sum())
    };
    let top = 1_000_000_000i64;
    if !ok(top) {
        return None;
    }
    let (mut lo, mut hi) = (0i64, top);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if ok(mid) {
            hi = mid
        } else {
            lo = mid
        }
    }
    Some(hi)
}

fn scenarios() -> Vec<(&'static str, Vec<i64>)> {
    let mut g = Rng::new(7);
    // Uneven: log-uniform from 500 to 8,000, then one member of 30,000 and one of 10,000.
    let mut uneven: Vec<i64> = (0..13).map(|_| (500.0 * 16f64.powf(g.f())) as i64).collect();
    uneven.extend([10_000, 30_000]);
    let mut one = vec![2_000; 14];
    one.push(30_000);
    let mut two = vec![2_000; 13];
    two.extend([10_000, 30_000]);
    vec![("fifteen of 2,000", vec![2_000; 15]), ("one of 30,000", one), ("two large", two), ("uneven, withdrawn", uneven)]
}

fn rules() -> Vec<Rule> {
    vec![Rule::NoCap, Rule::Fixed(2_000), Rule::Least(1), Rule::Least(2), Rule::Median, Rule::Share(1_000)]
}

#[test]
fn a_cap_and_who_holds_the_quorum() {
    println!("the least stake that holds a quorum, its members already held (KAS, members), and the fewest members:");
    for (name, st) in scenarios() {
        let line: Vec<String> = rules()
            .iter()
            .map(|r| {
                let (s, k) = cheapest_quorum(&st, *r);
                format!("{}: {} in {} (fewest {})", r.name(), s, k, fewest_members(&st, *r))
            })
            .collect();
        println!("  {name} (all {}): {}", st.iter().sum::<i64>(), line.join("; "));
    }

    println!("one key alone, against fourteen honest members of 2,000 (or seven, with eight members): the least it deposits a member");
    for r in rules() {
        println!("  {}: one member {:?}; eight members {:?}; eleven members {:?}", r.name(), alone(1, 2_000, r), alone(8, 2_000, r), alone(11, 2_000, r));
    }
    // As built, one member holds the quorum alone once its stake is 2.03 times all the others'.
    let a = alone(1, 2_000, Rule::NoCap).expect("one member never holds the quorum as built");
    assert!(a > 56_000 && a < 57_500, "{a}");
    // Under a number, a multiple of the least member or the median, one member never does.
    for r in [Rule::Fixed(2_000), Rule::Least(1), Rule::Least(2), Rule::Median] {
        assert!(alone(1, 2_000, r).is_none(), "{} lets one member hold the quorum", r.name());
    }
    // A share of all the stake does not bound a whale: its own deposit raises the cap.
    let s = alone(1, 2_000, Rule::Share(1_000)).expect("a share of the total bounds one member");
    println!("  a cap of a tenth of all stake: one member holds the quorum alone from {s} KAS");
    // The median: whoever holds eight members sets it, and needs no more than with no cap; the least member or a number
    // asks eleven members.
    assert_eq!(alone(8, 2_000, Rule::Median), alone(8, 2_000, Rule::NoCap));
    assert!(alone(8, 2_000, Rule::Least(1)).is_none() && alone(8, 2_000, Rule::Fixed(2_000)).is_none());
    assert!(alone(11, 2_000, Rule::Least(1)).is_some() && alone(10, 2_000, Rule::Least(1)).is_none());
    // Fifteen members at or above a cap: eleven of them (ten are 66.7 %, under 67 %).
    assert_eq!(fewest_members(&[2_000; 15], Rule::Fixed(2_000)), 11);
    assert_eq!(fewest_members(&[5_000; 15], Rule::Fixed(2_000)), 11);

    // Members come and go. A member empty; somebody joins it with the least a member takes (10 KAS on the testnet).
    let mut st = vec![2_000; 14];
    st.push(10);
    let q = |st: &[i64], r: Rule| quorum_of(weights(st, r).iter().sum());
    let before = quorum_of(28_000);
    println!("a member filled with 10 KAS: the quorum's weight {} before; after: a number {}, the least member {}, twice it {}, the median {}",
        before, q(&st, Rule::Fixed(2_000)), q(&st, Rule::Least(1)), q(&st, Rule::Least(2)), q(&st, Rule::Median));
    assert!(q(&st, Rule::Least(1)) * 10 < before, "the least member as the cap is not pulled down by one member of 10 KAS");
    assert!(q(&st, Rule::Fixed(2_000)) >= before);
    // The ratchet: raised to the least member when all fifteen hold more, never lowered by a small member.
    assert_eq!(ratchet(1_000, &[2_000; 15]), 2_000);
    assert_eq!(ratchet(2_000, &st), 2_000);
}

#[test]
fn what_an_outsider_pays_for_a_quorum() {
    println!("what an outsider deposits to hold a quorum of a full honest committee (KAS, and in how many members):");
    for (name, h) in scenarios() {
        let line: Vec<String> = rules().iter().map(|r| format!("{}: {:?}", r.name(), outsider(&h, *r))).collect();
        println!("  {name}: {}", line.join("; "));
    }
    let equal = vec![2_000; 15];
    let mut whale = vec![2_000; 14];
    whale.push(30_000);
    let cap = Rule::Fixed(2_000);
    let (c_eq, k_eq) = outsider(&equal, cap).unwrap();
    let (c_wh, _) = outsider(&whale, cap).unwrap();
    // Under a cap an outsider needs eleven members, each a bid of the member it takes and a twentieth: 11 x 2,100. With
    // no cap ten members were enough (ten of 2,100 against five of 2,000 are 67.7 %).
    assert_eq!(k_eq, 11);
    assert_eq!(c_eq, 11 * 2_100);
    assert_eq!(outsider(&equal, Rule::NoCap), Some((10 * 2_100, 10)));
    // An honest member's deposit above the cap does not raise it: the outsider outbids the lightest members.
    assert_eq!(c_wh, c_eq, "an honest whale's deposit raised what an outsider pays under a cap");
    // With no cap it does (the outsider must out-stake it two to one).
    let (n_wh, _) = outsider(&whale, Rule::NoCap).unwrap();
    assert!(n_wh > c_wh, "{n_wh} {c_wh}");
    // What raises it under a cap is the LIGHTEST eleven members' stake.
    let mut heavier = vec![3_000; 11];
    heavier.extend([2_000; 4]);
    let (c_h, _) = outsider(&heavier, cap).unwrap();
    println!("  eleven members of 3,000 and four of 2,000, under a cap of 2,000: {c_h} (fifteen of 2,000: {c_eq})");
    assert!(c_h > c_eq);
}

// ================= 2, 3. Allotments, the lie and restitution =================

/// What leaves a reserve (of what it held) through its payers in `hours` while the accomplice asks everything, nothing
/// paid in (`research_whole.rs` `lie_of_hours`, the same arithmetic).
fn lie_of_hours(hours: usize, burst: f64, refill_h: f64) -> f64 {
    lie_of_epochs(hours * EPOCHS_H, burst, refill_h)
}

fn lie_of_epochs(epochs: usize, burst: f64, refill_h: f64) -> f64 {
    let (mut held, mut level) = (1.0f64, burst);
    for e in 0..epochs {
        if e > 0 {
            level = (level + refill_h / EPOCHS_H as f64 * held).min(burst * held);
        }
        let pay = level.min(held);
        level -= pay;
        held -= pay;
    }
    1.0 - held
}

/// The same where the owner is the accomplice and steps its users at the false price at the epochs `when` (their
/// margins pass through as coins received). What leaves.
fn lie_with_steps(h0: f64, when: &[usize], hours: usize) -> f64 {
    let (mut held, mut level, mut out) = (h0, BURST * h0, 0.0);
    for e in 0..hours * EPOCHS_H {
        if e > 0 {
            level = (level + REFILL_H / EPOCHS_H as f64 * held).min(BURST * held);
        }
        for w in when {
            if *w == e {
                held += MARGIN;
                level = (level + MARGIN).min(BURST * held);
            }
        }
        let pay = level.min(held);
        level -= pay;
        held -= pay;
        out += pay;
    }
    out
}

/// The custodian owner's worst take in `hours` over 500 withdraws of when its forty users are liquidated.
fn custodian_take(hours: usize) -> f64 {
    let mut g = Rng::new(5);
    let mut worst = 0.0f64;
    for _ in 0..500 {
        let when: Vec<usize> = (0..USERS).map(|_| (g.f() * (VERDICT_H * EPOCHS_H) as f64) as usize).collect();
        worst = worst.max(lie_with_steps(RESERVE, &when, hours));
    }
    worst
}

#[test]
fn a_lie_against_what_the_quorum_stakes() {
    let f13 = lie_of_hours(VERDICT_H, BURST, REFILL_H);
    let f48 = lie_of_hours(48, BURST, REFILL_H);
    println!("the payout limit as decided (5 % and 2 % an hour): a reserve's own coins out in 13 h {:.1} %, in 24 h {:.1} %, in 48 h {:.1} %, in 96 h {:.1} %",
        100.0 * f13, 100.0 * lie_of_hours(24, BURST, REFILL_H), 100.0 * f48, 100.0 * lie_of_hours(96, BURST, REFILL_H));
    // The bond-behind review's B3 (26.6 % and 63.6 %): one arithmetic.
    assert!(f13 > 0.26 && f13 < 0.27 && f48 > 0.63 && f48 < 0.64, "{f13} {f48}");
    let own13 = f13 * RESERVE;
    let cust13 = custodian_take(VERDICT_H);
    let margins = USERS as f64 * MARGIN;
    println!("the reserve of {RESERVE} KAS under a gross of {GROSS}: a 13-h lie takes {own13:.0} KAS of its own coins ({:.2} % of the gross) with an honest owner; with the owner the accomplice, stepping its forty users ({margins:.0} KAS of margins), {cust13:.0} ({:.2} %)",
        100.0 * own13 / GROSS, 100.0 * cust13 / GROSS);
    assert!(cust13 > own13 + 0.9 * margins, "the liquidated margins do not pass through");

    // A committee of fifteen members at a cap of 2,000: the quorum's weight, and the least stake a quorum holds.
    let st = vec![2_000i64; 15];
    let qw = quorum_of(30_000) as f64;
    let (liars, k) = cheapest_quorum(&st, Rule::Fixed(2_000));
    println!("fifteen members at a cap of 2,000: the quorum's weight {qw}; the least stake of a quorum {liars} in {k} members");
    // Without allotments: the gross under the committee at which a 13-h lie takes more than the liars stake.
    println!("  as built (no allotment): a 13-h lie out-takes the liars' {liars} KAS above a gross of {:.0} (honest owners) or {:.0} (owners the accomplice); at 48 h above {:.0}",
        liars as f64 / (own13 / GROSS), liars as f64 / (cust13 / GROSS), liars as f64 / (f48 * RESERVE / GROSS));
    // Allotments: the sum of the reserves' 13-h takes no more than the quorum's weight.
    let a = own13;
    let reserves = (qw / a).floor();
    println!("  allotments of the quorum's weight at {a:.0} KAS a reserve (its 13-h take): {reserves} reserves, a gross of {:.0} ({:.0} times the quorum's weight); owners the accomplice: {} reserves",
        reserves * GROSS, reserves * GROSS / qw, (qw / cust13).floor());
    println!("  a lie of T hours against the reserves so allotted, the liars charged within the hour and slashed whole (KAS):");
    println!("    T | taken | liars lose | liars' net | a reserve's loss | repaid it (nine tenths of the slash, by allotment) | a reserve's net");
    for t in [13usize, 24, 48, 96] {
        let taken = reserves * RESERVE * lie_of_hours(t, BURST, REFILL_H);
        let lost = liars as f64;
        let pot = (1.0 - REWARD) * lost;
        let loss = RESERVE * lie_of_hours(t, BURST, REFILL_H);
        let repaid = pot * a / qw;
        println!("    {t} h | {taken:.0} | {lost:.0} | {:.0} | {loss:.0} | {repaid:.0} | {:.0}", taken - lost, repaid - loss);
        if t == VERDICT_H {
            // Allotted to the quorum's weight, a lie of the earliest verdict takes no more than the liars stake.
            assert!(taken <= qw && taken <= lost, "{taken}");
            // And restitution repays each reserve nine tenths of the slash by its share: more than nine tenths of its loss.
            assert!(repaid >= 0.9 * loss && reserves * repaid <= pot + 1e-6);
        }
        if t == 48 {
            // A lie that lasts four rounds of the judge out-takes the stake: the row needs the time bounded.
            assert!(taken > lost, "{taken} {lost}");
        }
    }
    // A verdict that empties the member ends the lie at the earliest verdict and the epoch the member still signs in:
    // allotments sized for 14 h hold it.
    let a14 = RESERVE * lie_of_hours(14, BURST, REFILL_H);
    let reserves14 = (qw / a14).floor();
    let taken_e = reserves14 * RESERVE * lie_of_epochs(VERDICT_H * EPOCHS_H + 1, BURST, REFILL_H);
    println!("  allotments sized for 14 h ({a14:.0} a reserve): {reserves14} reserves; a lie of 13 h and the slashed members' last epoch takes {taken_e:.0}, the liars lose {liars}");
    assert!(taken_e <= qw && taken_e < liars as f64);
    // What the liars lose is bounded by the honest NO aged seven days and brought within the hour (a verdict takes no
    // more than the NO total: `KpfCommittee.takeOf`).
    println!("  the honest NO brought against the eleven liars, of their stake | slashed | the liars' net at 13 h | the pot repays a reserve of its {:.0}", RESERVE * lie_of_epochs(VERDICT_H * EPOCHS_H + 1, BURST, REFILL_H));
    for j in [0.1, 0.25, 0.5, 1.0] {
        let slashed = j * liars as f64;
        let pot = (1.0 - REWARD) * slashed;
        println!("    {:.0} % | {slashed:.0} | {:.0} | {:.0}", 100.0 * j, taken_e - slashed, pot * a14 / qw);
    }
    // The liar that races its own contests with the least stake: each verdict takes at most what NO had at risk.
    let per_round = 9.0 * MIN_STAKE as f64;
    println!("  a liar that opens every contest against itself with {MIN_STAKE} KAS: at most nine charges a member in flight (the holds' eight later ids), so {per_round} KAS a member a round of 13 h; eleven members {:.0} KAS a round, against the {liars} they hold", 11.0 * per_round);
}

// ================= 4. The judge fed by committees' deposits =================

/// `JudgeParams::need`: the total that takes the lead from a leader of `l`.
fn need(l: i64) -> i64 {
    (l * MU_BPS + BPS - 1) / BPS
}

/// A dispute on a charge: the honest NO opens with `open` and holds `h` in all; the liar's YES holds `l`. A trailing
/// side brings the least that takes the lead, while it can. Whether NO won, and the changes of lead.
fn dispute(h: i64, l: i64, open: i64) -> (bool, u32) {
    let (mut no, mut yes, mut lead_no, mut changes) = (open.min(h), 0i64, true, 0u32);
    loop {
        if lead_no {
            let n = need(no);
            if l >= n {
                yes = n;
                lead_no = false;
                changes += 1;
            } else {
                return (true, changes);
            }
        } else {
            let n = need(yes);
            if h >= n {
                no = n;
                lead_no = true;
                changes += 1;
            } else {
                return (false, changes);
            }
        }
    }
}

#[test]
fn the_judge_fed_by_committees() {
    // The least honest share of the stake brought to a dispute that keeps its verdict true, the honest side opening
    // with all it has.
    let l = 10_000;
    let mut h = 1;
    while !dispute(h, l, h).0 {
        h += 1;
    }
    let share = h as f64 / (h + l) as f64;
    println!("the honest side, opening with all it has, wins from {h} against {l}: {:.2} % of the stake brought", 100.0 * share);
    assert!((share - 4.0 / 9.0).abs() < 0.001, "{share}");
    // Opened with the least stake and answered at the least each time, both sides holding 10,000.
    let (won, changes) = dispute(10_000, 10_000, MIN_STAKE);
    let hours = CONTEST_H + ROUND_H * (changes as f64 + 1.0);
    println!("opened with {MIN_STAKE} KAS, both sides at most 10,000 and each answering at the least: {} changes of lead, {} rounds, {:.0} h; NO won: {won}", changes, changes + 1, hours);
    assert_eq!(changes + 1, 21, "DESIGN-COMMITTEE-LIMITS 2.3: twenty-one rounds from 100 to 10,000");

    // Committees' stake as the judge: R committees, each with P KAS pledged above its cap; a custodian holds the share
    // phi of every committee's members and pledged stake and lies on the first. Its own committee's pledges are barred
    // from its charges; the judge's own stakers J0 are honest.
    let p = 10_000i64;
    let liars_stake = 22_000i64;
    let turns = |r: i64, j0: i64| -> Option<f64> {
        (0..=100).map(|pc| pc as f64 / 100.0).find(|phi| {
            let others = (r - 1) * p;
            let honest = ((1.0 - phi) * others as f64) as i64 + j0;
            let liar = (phi * others as f64) as i64;
            !dispute(honest, liar, honest).0
        })
    };
    println!("committees' pledges as the judge (each {p} KAS above its cap); a custodian with the share phi of every committee's pledge lies on one; the liars' stake {liars_stake}:");
    for r in [2i64, 4, 8] {
        let honest_all = (r - 1) * p;
        println!("  {r} committees: the verdict turns false from phi = {:?} (with 5,000 KAS of the judge's own honest stakers beside: {:?}); with no custodian the honest NO is {honest_all} KAS, {} the liars' stake (a stake is usable once in seven days)",
            turns(r, 0), turns(r, 5_000), if honest_all >= liars_stake { "at least" } else { "below" });
    }
    // With no stakers of the judge's own, the custodian's share at which verdicts turn is 5/9 whatever the number.
    let t = turns(8, 0).unwrap();
    assert!(t >= 0.55 && t <= 0.57, "{t}");
    let j0 = 5_000i64;
    // Without the bar on its own committee, the custodian's pledge on the lying committee joins YES.
    let with_own = |phi: f64, j: i64| -> bool {
        let honest = ((1.0 - phi) * 3.0 * p as f64) as i64 + j;
        let liar = (phi * 4.0 * p as f64) as i64;
        dispute(honest, liar, honest).0
    };
    let first_false = |j: i64| (0..=100).map(|pc| pc as f64 / 100.0).find(|phi| !with_own(*phi, j)).unwrap();
    println!("  four committees, the liars' own pledge NOT barred: false from phi = {:.2} (with 5,000 of the judge's own: {:.2})", first_false(0), first_false(j0));
    assert!(first_false(0) < turns(4, 0).unwrap(), "barring its own committee's pledge changes nothing");

    // A cartel of the judge charging an honest member of a rival committee: what it gains.
    let member = 2_000.0;
    let defender = 2_000.0;
    let gain = (1.0 - JUDGE_BURN) * defender + REWARD * member;
    println!("a cartel that out-stakes an honest member's defender ({defender} KAS of YES) by 1.25: it wins {:.0} KAS of the defender's stake and the author's tenth of the {member} slashed ({gain:.0} in all); the rest of the slash is burned as built, or goes to the committee's allotment holders with restitution",
        (1.0 - JUDGE_BURN) * defender);
}

// ================= 1, 2. What a member earns =================

#[test]
fn income_by_deposit() {
    let st: Vec<i64> = {
        let mut v = vec![2_000i64; 13];
        v.extend([10_000, 30_000]);
        v
    };
    let cap = Rule::Fixed(2_000);
    let w = weights(&st, cap);
    let (ws, ss) = (w.iter().sum::<i64>() as f64, st.iter().sum::<i64>() as f64);
    let qw = quorum_of(ws as i64) as f64;
    // The oracle fees after the two senders' twentieths (the sweep's and the payment's).
    let oracle_fee = OPS_DAY * ORACLE_FEE * 365.0 * 0.95 * 0.95;
    let running = N as f64 * MEMBER_RUN_KAS_DAY * 365.0;
    println!("thirteen members of 2,000, one of 10,000, one of 30,000; a cap of 2,000: weight {ws}, stake {ss}, the quorum's weight {qw}");
    println!("  the oracle fees of {OPS_DAY} operations a day: {oracle_fee:.0} KAS a year; the members' running cost {running:.0}");
    // The rent on allotments that pays every member its cost of capital and its running, paid by weight or by stake.
    for (by, base) in [("by weight", ws), ("by stake", ss)] {
        let pool = CAPITAL_COST * base + running;
        let rent = (pool - oracle_fee).max(0.0) / qw;
        println!("  paid {by}: the pool that pays {:.0} % on what is paid for is {pool:.0} KAS a year; the rent {:.1} % a year of what is allotted, {:.2} % of a reserve's reserve (its allotment, sized for 14 h, is {:.1} % of it)",
            100.0 * CAPITAL_COST, 100.0 * rent, 100.0 * rent * lie_of_hours(14, BURST, REFILL_H), 100.0 * lie_of_hours(14, BURST, REFILL_H));
        let line: Vec<String> = st
            .iter()
            .zip(&w)
            .skip(12)
            .map(|(s, wi)| {
                let inc = if by == "by weight" { pool * *wi as f64 / ws } else { pool * *s as f64 / ss };
                format!("{s} KAS earns {:.1} % a year", 100.0 * inc / *s as f64)
            })
            .collect();
        println!("    {}", line.join("; "));
    }
    // By weight a KAS above the cap earns nothing; by stake every KAS earns alike.
    let pool = 1_000.0;
    let inc_w = |i: usize| pool * w[i] as f64 / ws;
    let inc_s = |i: usize| pool * st[i] as f64 / ss;
    assert_eq!(inc_w(14), inc_w(0));
    assert!((inc_s(14) / st[14] as f64 - inc_s(0) / st[0] as f64).abs() < 1e-12);
    // A large committee against a small one: the same capital rate, the running cost spread.
    println!("  the rent by weight, every member at the cap, by the cap (the running cost is what changes):");
    for c in [500.0f64, 2_000.0, 20_000.0, 200_000.0] {
        let wsum: f64 = 15.0 * c;
        let q = (wsum * 0.67).ceil();
        let rent = (CAPITAL_COST * wsum + running - oracle_fee).max(0.0) / q;
        println!("    a cap of {c:.0}: {:.1} % a year of what is allotted, the largest reserve it allots {:.0} KAS", 100.0 * rent, q / lie_of_hours(14, BURST, REFILL_H));
    }
}

// ================= 6. A third that refuses: the missed grid =================

/// A member's outages over `days`: intervals lasting `OUTAGE_S` on the mean, exponentially, the member up `u` of the
/// time.
fn outages(u: f64, days: usize, g: &mut Rng) -> Vec<(f64, f64)> {
    let up_mean = OUTAGE_S * u / (1.0 - u);
    let horizon = days as f64 * 86_400.0;
    let mut downs = Vec::new();
    let mut t = g.exp(up_mean);
    while t < horizon {
        let d = g.exp(OUTAGE_S);
        downs.push((t, t + d));
        t += d + g.exp(up_mean);
    }
    downs
}

/// Asks made where a stater lacks a quorum's signatures for its time (an attack's refused times, at random moments):
/// the member is asked if it was down at the time (it published otherwise), and fined if it is still down when the
/// dispute period of `w` seconds ends. The share of refused times at which it is fined: simulated, and (1 - u) e^(-w / m).
fn fined_at_refused(u: f64, w: f64, days: usize, seed: u64) -> (f64, f64) {
    let mut g = Rng::new(seed);
    let downs = outages(u, days, &mut g);
    let horizon = days as f64 * 86_400.0;
    let points = (DISPUTES_DAY * days as f64) as usize;
    let mut times: Vec<f64> = (0..points).map(|_| g.f() * horizon).collect();
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let (mut fined, mut i) = (0usize, 0usize);
    for x in times {
        while i < downs.len() && downs[i].1 < x {
            i += 1;
        }
        if i < downs.len() && downs[i].0 <= x && downs[i].1 > x + w {
            fined += 1;
        }
    }
    (fined as f64 / points as f64, (1.0 - u) * (-w / OUTAGE_S).exp())
}

/// An asker that asks a member once an epoch (the most a member's grid bond allows), at whichever grid time of the epoch
/// (every 10 s) the member is down over the whole dispute period: the share of epochs in which the member is fined.
fn fined_per_epoch(u: f64, w: f64, days: usize, seed: u64) -> f64 {
    let mut g = Rng::new(seed);
    let downs = outages(u, days, &mut g);
    let epochs = days * 288;
    let mut hit = vec![false; epochs + 1];
    for (a, b) in downs {
        let t1 = (a / 10.0).ceil() * 10.0;
        let t2 = b - w;
        if t1 <= t2 {
            for e in (t1 / 300.0) as usize..=((t2 / 300.0) as usize).min(epochs) {
                hit[e] = true;
            }
        }
    }
    hit[..epochs].iter().filter(|x| **x).count() as f64 / epochs as f64
}

fn binom_at_least(n: u64, k: u64, p: f64) -> f64 {
    let choose = |n: u64, k: u64| -> f64 { (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64) };
    (k..=n).map(|j| choose(n, j) * p.powi(j as i32) * (1.0 - p).powi((n - j) as i32)).sum()
}

#[test]
fn a_missed_grid_ask() {
    // What a member at the cap earns a day, every member at 2,000 and paid by weight (the income test's pool).
    let earns = (CAPITAL_COST * 15.0 * 2_000.0 + N as f64 * MEMBER_RUN_KAS_DAY * 365.0) / 15.0 / 365.0;
    println!("an ask: a member must show on chain its signed price of a grid time within a dispute period, or forfeit f; outages of {OUTAGE_S} s on the mean; a member at the cap earns {earns:.2} KAS a day");
    println!("  uptime | dispute period | fined per refused time (simulated / analytic) | per epoch, an asker every epoch | a day at f = 1 KAS / 20 KAS (asker every epoch)");
    for u in [0.99, 0.999] {
        for w in [25.0, 270.0] {
            let (sim, an) = fined_at_refused(u, w, 4_000, 11);
            let ep = fined_per_epoch(u, w, 2_000, 13);
            println!("  {:.1} % | {w} s | {:.3} % / {:.3} % | {:.3} % | {:.2} / {:.1}", 100.0 * u, 100.0 * sim, 100.0 * an, 100.0 * ep, 288.0 * ep, 288.0 * ep * 20.0);
            if an * DISPUTES_DAY * 4_000.0 > 400.0 {
                assert!((sim - an).abs() < 0.2 * an, "simulated {sim} against {an}");
            }
            // An asker that chooses its moment does worse to the member than an outage does by chance, but not by
            // more than the epoch's length over an outage's, and twice that.
            assert!(ep >= 0.8 * an && ep <= 3.0 * (1.0 - u), "{ep} {an}");
            if u == 0.99 && w == 25.0 {
                // The forfeit at a size that would answer a right call's 100 KAS costs an honest member at 99 % more
                // than its member earns.
                assert!(288.0 * ep * 20.0 > earns);
            }
        }
    }
    for u in [0.99, 0.999] {
        println!("  ordinary times, nobody refusing: five or more of fifteen honest members down at once at {:.1} % uptime: {:.2e} of grid times", 100.0 * u, binom_at_least(15, 5, 1.0 - u));
    }
    // Recording every grid price on chain instead (a price answered is about 8 kB, 0.016 KAS): absence from a record
    // proves nothing (its builder chooses whose signatures go in), and it costs:
    println!("  every grid time recorded on chain: 8,640 a day a market at 0.016 KAS: {:.0} KAS a day a market", 8_640.0 * 0.016);
    // A third refusing a chosen time, asked: five members sign or forfeit 5 f.
    let gains = [0.08, 4.98, 100.0];
    println!("  what one refused time gains through an accomplice after step 1 (T31): {:?} KAS; five members forfeit 5 KAS at f = 1, 100 at f = 20; with a lapse that pays nobody: 0", gains);
    assert!(5.0 * 1.0 >= gains[1] && 5.0 * 1.0 < gains[2]);
}
