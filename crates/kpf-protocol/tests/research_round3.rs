//! Research, the third round (docs/DESIGN-BILATERAL.md 10; 2 December 2026; models, no script): the three
//! questions the second review left.
//!
//! 1. Out of the middle with the refusals the thin position family's `novated` has (the one between is left with a
//!    tip's worth at the least; the one that stays short keeps a margin above nothing), and with the mark that
//!    exists (`thin::marked`: nothing is brought in; a side below its maintenance is not marked): how much goes.
//! 2. A step that hands the loser's side to whoever steps, in place of ending the winner's line.
//! 3. A statement, a dispute and a committee that is honest, lies, or is silent, with what a signed price moves
//!    held for the time a price is judged in (a contest's hour and a judge's round of twelve): every case, and what
//!    is still taken or held off.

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

/// A line of one unit: what a side is due at a price is held within the pot.
#[derive(Clone, Copy, Debug)]
struct Line {
    long: usize,
    short: usize,
    entry: i64,
    m_long: i64,
    m_short: i64,
}
impl Line {
    fn pot(&self) -> i64 {
        self.m_long + self.m_short
    }
    fn due_long(&self, p: i64) -> i64 {
        (self.m_long + p - self.entry).clamp(0, self.pot())
    }
    fn due_short(&self, p: i64) -> i64 {
        self.pot() - self.due_long(p)
    }
}

const RATE: i64 = 55; // a side's margin at its entry, thousandths of the price
const MAINT: i64 = 50; // its maintenance
const TIP: i64 = 15; // what whoever sends is paid; the one between is left with that at the least

/// `mid` out of the middle of `l1` (its short) and `l2` (its long), with `novated`'s refusals: neither that stays
/// is worse (the pot it faces no smaller), the one that stays short keeps a margin above nothing, the one between
/// takes a tip's worth at the least out of its own two lines.
fn out(l1: &Line, l2: &Line) -> Option<(Line, i64)> {
    let diff = l1.entry - l2.entry;
    let m_b = l2.m_short - diff;
    let takes = l1.m_short + l2.m_long + diff - TIP;
    if m_b <= 0 || m_b < l1.m_short || l1.m_long < l2.m_long + diff || takes < 0 {
        return None;
    }
    Some((Line { long: l1.long, short: l2.short, entry: l1.entry, m_long: l1.m_long, m_short: m_b }, takes))
}

#[derive(Clone, Copy, PartialEq)]
enum Mark {
    None,
    /// `thin::marked`: the entry is the price, the gain is the winner's margin and the loser's is less by it;
    /// the winner withdraws what it has above the rate; nothing is brought in; a side that would stand below its
    /// maintenance is not marked.
    AsItIs,
    /// The loser brings its loss in again (what the second round's model assumed; nothing forces it).
    Topped,
}

/// Lines entered along a walk of the price; the units a user holds both ways, and those that went out of the
/// middle.
fn goes(seed: u64, mark: Mark) -> (i64, i64) {
    let mut g = Rng(seed);
    let n = 10usize;
    let mut p = 100_000i64;
    let mut lines: Vec<Line> = vec![];
    for _ in 0..150 {
        p += p / 1_000 * g.range(-10, 10);
        let long = g.range(0, n as i64 - 1) as usize;
        let short = (long + g.range(1, n as i64 - 1) as usize) % n;
        lines.push(Line { long, short, entry: p, m_long: p / 1_000 * RATE, m_short: p / 1_000 * RATE });
    }
    if mark != Mark::None {
        let (rate, maint) = (p / 1_000 * RATE, p / 1_000 * MAINT);
        for l in lines.iter_mut() {
            let moved = p - l.entry;
            let (a1, b1) = (l.m_long + moved, l.m_short - moved);
            if a1 < maint || b1 < maint {
                continue;
            }
            *l = match mark {
                Mark::AsItIs => Line { entry: p, m_long: a1.min(rate.max(l.m_long.min(a1))), m_short: b1.min(rate.max(l.m_short.min(b1))), ..*l },
                _ => Line { entry: p, m_long: rate, m_short: rate, ..*l },
            };
        }
    }
    let could: i64 = (0..n).map(|u| (lines.iter().filter(|l| l.long == u).count() as i64).min(lines.iter().filter(|l| l.short == u).count() as i64)).sum();
    let mut went = 0;
    loop {
        let mut found = None;
        'find: for i in 0..lines.len() {
            for j in 0..lines.len() {
                if i != j && lines[i].short == lines[j].long && lines[i].long != lines[j].short {
                    if let Some(x) = out(&lines[i], &lines[j]) {
                        found = Some((i, j, x));
                        break 'find;
                    }
                }
            }
        }
        let Some((i, j, (new, takes))) = found else { break };
        let (l1, l2) = (lines[i], lines[j]);
        for q in (l1.entry.min(l2.entry) - 30_000..=l1.entry.max(l2.entry) + 30_000).step_by(500) {
            assert!(new.due_long(q) >= l1.due_long(q) && new.due_short(q) >= l2.due_short(q), "whoever stays is no worse at {q}");
        }
        assert!(takes >= 0 && new.pot() + takes + TIP == l1.pot() + l2.pot());
        lines[i] = new;
        lines.remove(j);
        went += 1;
    }
    (could, went)
}

/// How much goes out of the middle with the refusals, as entered, after the mark that exists, and after a mark the
/// loser tops up.
#[test]
fn out_of_the_middle_with_the_refusals_and_the_mark_that_exists() {
    let mut sum = [(0i64, 0i64); 3];
    for seed in 1..=100u64 {
        for (k, m) in [Mark::None, Mark::AsItIs, Mark::Topped].into_iter().enumerate() {
            let r = goes(seed * 31, m);
            sum[k].0 += r.0;
            sum[k].1 += r.1;
        }
    }
    let pc = |k: usize| 100 * sum[k].1 / sum[k].0;
    println!("of the units a user held both ways, out of the middle: as entered {} %, after the mark that exists {} %, after a mark topped up {} %", pc(0), pc(1), pc(2));
    assert!(pc(0) >= 80 && pc(1) >= 70 && pc(2) >= pc(0));
}

/// A step that hands the loser's side to whoever steps. The loser stands below its maintenance and above nothing
/// at the price; whoever steps takes its side at the entry it had, with a margin that leaves the side at the rate
/// at the price; the loser is paid what it had left less the fee; whoever steps is the fee better off; the winner's
/// line goes on, and it is due no less at any price.
#[test]
fn a_liquidation_hands_the_losers_side_on_and_the_winners_line_goes_on() {
    let mut g = Rng(77);
    let (mut handed, mut none_comes) = (0, 0);
    for _ in 0..20_000 {
        let e = 100_000 + g.range(-5_000, 5_000);
        let l = Line { long: 0, short: 1, entry: e, m_long: e / 1_000 * RATE, m_short: e / 1_000 * RATE };
        // The price where the short is below its maintenance: from just under it to past its margin.
        let p = e + l.m_short - (e / 1_000 * MAINT) + g.range(1, e / 1_000 * 80);
        let (rate, maint, fee) = (p / 1_000 * RATE, p / 1_000 * MAINT, p / 1_000 * 5);
        let left = l.m_short - (p - e);
        assert!(left < maint);
        if left < 0 {
            // Past its margin nobody takes the side for nothing: the line ends as it does today, or a cover pays
            // whoever steps what is missing.
            none_comes += 1;
            continue;
        }
        let paid = fee.min(left);
        let back = left - paid;
        let m_new = rate + (p - e);
        let brings = m_new - (l.m_short - back - paid);
        let new = Line { short: 2, m_short: m_new, ..l };
        // The winner: its line goes on, the pot it faces is larger, it is due no less at any price.
        assert!(new.pot() > l.pot());
        for q in (e - 30_000..=e + 30_000).step_by(250) {
            assert!(new.due_long(q) >= l.due_long(q));
        }
        // Whoever steps: what it brought, against what its side is worth at the price and the fee.
        assert_eq!(new.m_short - (p - e) + paid - brings, paid);
        // No coin made or lost: the pot before and what was brought, the pot after and what was paid out.
        assert_eq!(l.pot() + brings, new.pot() + back + paid);
        handed += 1;
    }
    println!("of 20,000 steps on a short below its maintenance: {handed} handed on (the winner's line goes on), {none_comes} past the margin (nobody takes it for nothing)");
    assert!(handed > 0 && none_comes > 0);
}

// ================================================================================================================
// A statement, a dispute, and a committee that is honest, lies or is silent.

#[derive(Clone, Copy, Debug, PartialEq)]
enum Liar {
    Nobody,
    /// Whoever states says a false price (a false step on another's side, a false gain of its own).
    States,
    /// Whoever disputes a true statement.
    Disputes,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Quorum {
    Honest,
    Lies,
    Silent,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct End {
    /// Coins of another's that the liar ends with (a gain, a bond).
    taken: i64,
    /// The epochs an honest side waits for coins that are its own.
    waits: i64,
    /// An honest side's true act is not done while the lie or the silence lasts.
    held_off: bool,
}

/// The time a signed price is judged in: a contest within an hour and a judge's round of twelve, in epochs of 300 s.
const JUDGED: i64 = 156;

/// The rule on paper: what a SIGNED price moves (a gain to a statement it upheld, a bond to whoever it found for)
/// is held `JUDGED` epochs and is void where that price is judged false, shown by the slash that names it. A point
/// nobody answers lapses: the statement is neither applied nor ended, and both bonds return.
fn ends(gain: i64, bond: i64, liar: Liar, disputed: bool, quorum: Quorum, charged: bool) -> End {
    match (liar, disputed, quorum) {
        // Nobody disputes: no price is signed, and the statement is applied at once. A false one takes its gain:
        // somebody has to watch.
        (Liar::Nobody, false, _) | (Liar::Disputes, false, _) => End::default(),
        (Liar::States, false, _) => End { taken: gain, ..End::default() },
        // A false statement disputed.
        (Liar::States, true, Quorum::Honest) => End { waits: JUDGED, ..End::default() },
        (Liar::States, true, Quorum::Lies) => End { taken: if charged { 0 } else { gain + bond }, waits: if charged { JUDGED } else { 0 }, held_off: false },
        (Liar::States, true, Quorum::Silent) => End::default(),
        // A true statement disputed by a liar.
        (Liar::Disputes, true, Quorum::Honest) => End { waits: JUDGED, ..End::default() },
        (Liar::Disputes, true, Quorum::Lies) => End { taken: if charged { 0 } else { bond }, waits: if charged { JUDGED } else { 0 }, held_off: true },
        (Liar::Disputes, true, Quorum::Silent) => End { held_off: true, ..End::default() },
        // Two honest sides that differ within what a price may be off by: the committee's price decides, and what
        // it moves waits.
        (Liar::Nobody, true, Quorum::Honest) => End { waits: JUDGED, ..End::default() },
        (Liar::Nobody, true, Quorum::Lies) => End { waits: JUDGED, held_off: true, ..End::default() },
        (Liar::Nobody, true, Quorum::Silent) => End { held_off: true, ..End::default() },
    }
}

/// Every case. With the rule a liar ends with another's coins only by a false statement nobody disputed, or by a
/// lying quorum's price nobody charged. What the rule does not reach: an honest side's true act held off for as
/// long as a quorum lies or is silent, which takes no coin and leaves a position open that should have been
/// liquidated or closed.
#[test]
fn every_case_of_a_statement_a_dispute_and_a_committee() {
    let (gain, bond) = (1_000, 100);
    let (mut held, mut takes) = (vec![], vec![]);
    for liar in [Liar::Nobody, Liar::States, Liar::Disputes] {
        for disputed in [false, true] {
            for quorum in [Quorum::Honest, Quorum::Lies, Quorum::Silent] {
                for charged in [false, true] {
                    let r = ends(gain, bond, liar, disputed, quorum, charged);
                    let unwatched = liar == Liar::States && !disputed;
                    let uncharged = liar != Liar::Nobody && disputed && quorum == Quorum::Lies && !charged;
                    assert_eq!(r.taken > 0, unwatched || uncharged, "{liar:?} {disputed} {quorum:?} {charged}");
                    assert!(r.taken <= gain + bond);
                    if r.held_off {
                        held.push((liar, quorum));
                    }
                    if r.taken > 0 {
                        takes.push((liar, disputed, quorum, charged));
                    }
                }
            }
        }
    }
    held.dedup();
    println!("a liar ends with another's coins in: {takes:?}");
    println!("an honest side's true act is held off in: {held:?}");
    // The silence and the lie that hold an act off are reached by no rule on payments: what they cost is how far
    // the price goes while they last (the feed's log, 43 hours: over thirteen hours 0.94 % at the middle, 3.62 % at
    // the 99th of a hundred, 4.35 % at the most), within what the loser holds.
    assert!(held.contains(&(Liar::Disputes, Quorum::Silent)) && held.contains(&(Liar::Disputes, Quorum::Lies)));
}
