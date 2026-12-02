//! Research, the fourth round (docs/DESIGN-BILATERAL.md 11; 2 December 2026; a model, no script): how much goes out
//! of the middle, counted as the third review asked: among the lines that are alive (a line with a side below its
//! maintenance at the price is liquidated, not made few), by the rule that is used (the pot a stayer faces no smaller;
//! or `thin::novated`'s: a stayer faces at least what it ASKED of the other side), by what a side asks (its own
//! margin, as the tool's orders do; the maintenance; nothing), and by how many lines a user has.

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

/// A line of one unit. A price is in thousandths, so a margin of 5.5 % of it is whole. `ask_long`: what the long
/// asked of the short's margin when it entered; `ask_short` the other way.
#[derive(Clone, Copy)]
struct Line {
    long: usize,
    short: usize,
    entry: i64,
    m_long: i64,
    m_short: i64,
    ask_long: i64,
    ask_short: i64,
}

#[derive(Clone, Copy, PartialEq)]
enum Rule {
    /// 9.2: whoever stays faces a pot no smaller than it did.
    Pot,
    /// `novated`: whoever stays faces at least what it asked. (As written: the long that stays is asked the short's
    /// ask and what the entries' difference takes from it, and is given nothing where the difference is its way.)
    Asks,
    /// The same, with the difference counted either way (the fourth review's E1: 9.2's own algebra): the long that
    /// stays holds, after the difference, at least what the short asked.
    Credit,
    /// As `Credit`, and the ask of the one whose entry moved is carried at the same price: what a side asked says
    /// a price at which its counterparty is not yet bust (its entry and the ask, for a long; its entry less the
    /// ask, for a short), and that price is what it keeps when its entry is struck again.
    Rebased,
}
#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Own,
    Maintenance,
    Nothing,
}

const RATE: i64 = 55;
const MAINT: i64 = 50;

/// `mid` is the short of `l1` and the long of `l2`. The line of the two that stay, where the rule lets it go.
fn out(l1: &Line, l2: &Line, rule: Rule) -> Option<Line> {
    let diff = l1.entry - l2.entry;
    let m_b = l2.m_short - diff;
    let takes = l1.m_short + l2.m_long + diff;
    if m_b <= 0 || takes < 0 {
        return None;
    }
    let ok = match rule {
        Rule::Pot => m_b >= l1.m_short && l1.m_long >= l2.m_long + diff,
        Rule::Asks => l1.m_long >= l2.ask_short + diff.max(0) && m_b >= l1.ask_long,
        Rule::Credit | Rule::Rebased => l1.m_long >= l2.ask_short + diff && m_b >= l1.ask_long,
    };
    // (An ask below nothing asks nothing: the review of the rule, defect 5.)
    let ask_short = if rule == Rule::Rebased { (l2.ask_short + diff).max(0) } else { l2.ask_short };
    ok.then_some(Line { long: l1.long, short: l2.short, entry: l1.entry, m_long: l1.m_long, m_short: m_b, ask_long: l1.ask_long, ask_short })
}

/// The share (hundredths) of the units a user holds both ways that go out of the middle. `alive`: the lines with a
/// side below its maintenance at the last price are liquidated first and are not counted.
fn share(users: usize, lines_n: usize, rule: Rule, ask: Ask, alive: bool) -> i64 {
    share_at(users, lines_n, rule, ask, alive, MAINT)
}

/// As `share`, a line alive where neither side holds less than `floor` thousandths of the price (the maintenance,
/// or the maintenance less the tolerance: where a step is due).
fn share_at(users: usize, lines_n: usize, rule: Rule, ask: Ask, alive: bool, floor: i64) -> i64 {
    let (mut could, mut went) = (0i64, 0i64);
    for seed in 1..=60u64 {
        let mut g = Rng(seed * 31);
        let mut p = 100_000_000i64;
        let mut lines: Vec<Line> = vec![];
        for _ in 0..lines_n {
            p += p / 1_000 * g.range(-10, 10);
            let long = g.range(0, users as i64 - 1) as usize;
            let short = (long + g.range(1, users as i64 - 1) as usize) % users;
            let m = p / 1_000 * RATE;
            let a = match ask {
                Ask::Own => m,
                Ask::Maintenance => p / 1_000 * MAINT,
                Ask::Nothing => 0,
            };
            lines.push(Line { long, short, entry: p, m_long: m, m_short: m, ask_long: a, ask_short: a });
        }
        if alive {
            let maint = p / 1_000 * floor;
            lines.retain(|l| l.m_long + (p - l.entry) >= maint && l.m_short - (p - l.entry) >= maint);
        }
        could += (0..users).map(|u| (lines.iter().filter(|l| l.long == u).count() as i64).min(lines.iter().filter(|l| l.short == u).count() as i64)).sum::<i64>();
        loop {
            let mut found = None;
            'find: for i in 0..lines.len() {
                for j in 0..lines.len() {
                    if i != j && lines[i].short == lines[j].long && lines[i].long != lines[j].short {
                        if let Some(x) = out(&lines[i], &lines[j], rule) {
                            found = Some((i, j, x));
                            break 'find;
                        }
                    }
                }
            }
            let Some((i, j, new)) = found else { break };
            let (l1, l2) = (lines[i], lines[j]);
            // Whoever stays faces what the rule promises it, and no coin is made or lost.
            match rule {
                Rule::Pot => assert!(new.m_short >= l1.m_short && new.m_long + new.m_short >= l2.m_long + l2.m_short),
                Rule::Asks => assert!(new.m_short >= l1.ask_long && new.m_long >= l2.ask_short),
                Rule::Credit => assert!(new.m_short >= l1.ask_long),
                Rule::Rebased => {
                    // What each that stays was promised, as a price: the long, that its counterparty is not bust
                    // below its entry and its ask; the short, not above its entry less its ask. Those prices are
                    // the same before and after, and the new counterparty keeps them.
                    assert_eq!(new.entry + new.ask_long, l1.entry + l1.ask_long);
                    assert!(new.entry - new.ask_short <= l2.entry - l2.ask_short.max(0), "the short's price is kept, or nearer nothing was asked");
                    // The most each is paid is no less than what its ask promised: its own margin and the ask
                    // (the review of the rule, defect 6: not only the straight worth).
                    assert!(new.m_long + new.m_short >= l1.m_long + l1.ask_long);
                    assert!(new.m_long + new.m_short >= new.m_short + new.ask_short);
                    assert!(new.entry + new.m_short >= new.entry + new.ask_long, "the short that came is not bust before the price the long was promised");
                    assert!(new.entry - new.m_long <= new.entry - new.ask_short, "the long that came is not bust before the price the short was promised");
                    // And the one whose entry moved is worth at every price what it was.
                    for q in (l2.entry - 20_000_000..=l2.entry + 20_000_000).step_by(1_000_000) {
                        assert_eq!(new.m_short - (q - new.entry), l2.m_short - (q - l2.entry));
                    }
                }
            }
            assert_eq!(new.m_long + new.m_short + (l1.m_short + l2.m_long + l1.entry - l2.entry), l1.m_long + l1.m_short + l2.m_long + l2.m_short);
            lines[i] = new;
            lines.remove(j);
            went += 1;
        }
    }
    100 * went / could.max(1)
}

/// The share by the rule, by what a side asks, among all lines and among those alive, for users of many lines and
/// of few. What it shows: under `novated`'s rule the share is what the sides ask (their own margin: hardly anything
/// goes; the maintenance: nearly all); under the pot rule about two thirds to nine tenths.
#[test]
fn how_much_goes_out_of_the_middle_by_the_rule_and_by_what_a_side_asks() {
    let mut got = vec![];
    for (users, lines) in [(10usize, 150usize), (40, 120)] {
        for alive in [false, true] {
            let pot = share(users, lines, Rule::Pot, Ask::Own, alive);
            let own = share(users, lines, Rule::Asks, Ask::Own, alive);
            let maint = share(users, lines, Rule::Asks, Ask::Maintenance, alive);
            let nothing = share(users, lines, Rule::Asks, Ask::Nothing, alive);
            println!(
                "{users} users, {lines} lines, {}: the pot rule {pot} %; by what was asked: its own margin {own} %, the maintenance {maint} %, nothing {nothing} %",
                if alive { "the lines alive" } else { "every line" }
            );
            assert!(own <= maint && maint <= nothing, "the less a side asks, the more goes");
            got.push((pot, own, maint, nothing));
            // The difference counted either way, a side asking its own margin; and the lines alive counted from
            // where a step is due (the maintenance less the tolerance, 4.5 %).
            let credit = share(users, lines, Rule::Credit, Ask::Own, alive);
            let rebased = share(users, lines, Rule::Rebased, Ask::Own, alive);
            println!("    the difference counted either way, a side asking its own margin: {credit} %; and its ask carried at the same price: {rebased} %");
            assert!(credit > own && rebased >= own);
            if alive {
                println!(
                    "    alive counted from where a step is due (4.5 %): the pot rule {} %, asking the maintenance {} %, its own margin with the difference either way {} %",
                    share_at(users, lines, Rule::Pot, Ask::Own, true, 45),
                    share_at(users, lines, Rule::Asks, Ask::Maintenance, true, 45),
                    share_at(users, lines, Rule::Credit, Ask::Own, true, 45)
                );
            }
        }
    }
    // A side that asks its own margin of the other lets hardly anything go; one that asks the maintenance, most.
    assert!(got.iter().all(|x| x.1 < 30 && x.2 > 60));
}
