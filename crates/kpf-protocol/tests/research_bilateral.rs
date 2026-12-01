//! Research (docs/DESIGN-BILATERAL.md; 2 December 2026; models, no script): two users in one account, each with its
//! margin, as the main path; a shard where nobody is on the other side, and as the seller of a cover.
//!
//! 1. What a winner is not paid (its counterparty's margin is the most it gets), by how early a loser is stepped,
//!    and what a cover bought of a shard pays of it: the founder's "100 % なら 〇〇 % 払う".
//! 2. Positions among many users made few by sorting and three rules (the same two users: one position; the two
//!    ways between two users: the difference; a user long with one and short with another: out of the middle), with
//!    every user's exposure and worth as they were.

const QS: [i64; 25] = [0, 5, 10, 25, 50, 100, 250, 500, 1000, 2000, 3000, 4000, 5000, 6000, 7000, 8000, 9000, 9500, 9750, 9900, 9950, 9975, 9990, 9995, 10000];
const MOVED_300S: [i64; 25] = [-14308, -13173, -12572, -11127, -8818, -6007, -4353, -3400, -2393, -1401, -873, -457, -54, 346, 784, 1347, 2215, 3070, 4097, 5608, 7144, 8282, 9666, 10242, 11085];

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
    fn moved(&mut self) -> i64 {
        let u = self.range(0, 9_999);
        let k = QS.iter().rposition(|x| *x <= u).unwrap().min(QS.len() - 2);
        MOVED_300S[k] + (MOVED_300S[k + 1] - MOVED_300S[k]) * (u - QS[k]) / (QS[k + 1] - QS[k])
    }
}

/// A jump of `jump` (millionths of the price) at a time of the day nobody chose, on an account of margins `m` a
/// side that steps a side once it lost `m - left`: of 20,000 accounts, how many were still open at the jump, on how
/// many of those the winner was short, and the mean of what it was short of (millionths of the account's worth,
/// over the accounts open at the jump), whole and beyond each cover's cap.
fn shortfall(seed: u64, m: i64, left: i64, jump: i64, caps: &[i64]) -> (i64, i64, i64, Vec<i64>) {
    let mut g = Rng(seed);
    let (mut open, mut short, mut sum) = (0, 0, 0i64);
    let mut beyond = vec![0i64; caps.len()];
    for _ in 0..20_000 {
        // The price walks as the feed did, an epoch of 300 s a step, until the jump; a side that lost its margin
        // less what is left is stepped at that visit, and the account is over before the jump.
        let (mut x, mut over) = (0i64, false);
        for _ in 0..g.range(0, 288) {
            x += g.moved();
            if x.abs() >= m - left {
                over = true;
                break;
            }
        }
        if over {
            continue;
        }
        open += 1;
        let lost = (x + jump * if g.range(0, 1) == 0 { 1 } else { -1 }).abs();
        let s = (lost - m).max(0);
        if s > 0 {
            short += 1;
            sum += s;
            for (i, c) in caps.iter().enumerate() {
                beyond[i] += (s - c).max(0);
            }
        }
    }
    (open, short, sum / open.max(1), beyond.iter().map(|b| b / open.max(1)).collect())
}

/// What a winner is short of at a jump, by the terms; and what a cover of a cap pays of it. Margins and jumps in
/// millionths of the worth: 55,000 is 5.5 %.
#[test]
fn what_a_winner_is_short_of_at_a_jump_and_what_a_cover_pays() {
    // (terms: a side's margin, what is left of it when it is stepped)
    let terms = [("18 times, stepped at 18 % lost", 55_000, 45_000), ("100 times, stepped at 50 % lost", 10_000, 5_000), ("100 times, stepped at 20 % lost", 10_000, 8_000), ("50 times, stepped at 20 % lost", 20_000, 16_000)];
    let caps = [10_000, 20_000, 50_000];
    for (name, m, left) in terms {
        for jump in [20_000, 50_000, 100_000] {
            let (open, short, mean, beyond) = shortfall(11, m, left, jump, &caps);
            println!(
                "{name}; a jump of {} %: of {open} accounts open, the winner short on {} %; short {:.2} % of the worth at the mean; a cover of 1 % of the worth pays {:.2}, of 2 % {:.2}, of 5 % {:.2}, whole {:.2}",
                jump / 10_000,
                100 * short / open.max(1),
                mean as f64 / 10_000.0,
                (mean - beyond[0]) as f64 / 10_000.0,
                (mean - beyond[1]) as f64 / 10_000.0,
                (mean - beyond[2]) as f64 / 10_000.0,
                mean as f64 / 10_000.0
            );
            // What holds, and is asserted: a jump within a side's margin leaves nobody short where the loser had
            // not lost before it more than is left; a cover pays no more than its cap and no more than is short.
            assert!(beyond.iter().zip(caps).all(|(b, c)| *b <= mean && mean - b <= c));
            if jump + (m - left) <= m {
                assert_eq!(short, 0, "{name}: a jump of {jump} is within what is left");
            }
        }
    }
    // The stop's depth alone: at 100 times a jump of 2 % leaves the winner short whatever the stop; what the depth
    // changes is how often an account is still open (a shallow stop ends more accounts before the jump).
    let (deep, shallow) = (shortfall(11, 10_000, 5_000, 20_000, &caps), shortfall(11, 10_000, 8_000, 20_000, &caps));
    assert!(shallow.0 < deep.0 && shallow.2 < deep.2 + 2_000);
}

// ================================================================================================================
// Positions made few by sorting.

#[derive(Clone, Debug, PartialEq)]
struct Pos {
    long: usize,
    short: usize,
    units: i64,
    /// The sum of its units' entries (an entry is `cost / units`: kept whole, so nothing is rounded here).
    cost: i64,
}

/// What a book is to each user: its units (above zero long) and what its positions are worth at the price `p`,
/// with the coins it was paid on the way.
fn standing(n: usize, book: &[Pos], cash: &[i64], p: i64) -> Vec<(i64, i64)> {
    let mut v = vec![(0i64, 0i64); n];
    for x in book {
        let gain = p * x.units - x.cost;
        v[x.long].0 += x.units;
        v[x.long].1 += gain;
        v[x.short].0 -= x.units;
        v[x.short].1 -= gain;
    }
    for (i, c) in cash.iter().enumerate() {
        v[i].1 += c;
    }
    v
}

/// A round: (1) sorted by its two users, the positions of the same two the same way are one; (2) the two ways
/// between two users leave the difference; (3) a user that is long with one and short with another goes out of
/// the middle for the units both have, the two that stay facing each other at the long's entry, and the one
/// between settles the difference of the two entries with the one whose entry moved. Returns whether anything
/// changed.
fn round(book: &mut Vec<Pos>, cash: &mut [i64]) -> bool {
    let before = book.clone();
    // (1) and (2): sorted by the pair, the lower user first; a position the other way counts below zero.
    let mut by: std::collections::BTreeMap<(usize, usize), (i64, i64)> = Default::default();
    for x in book.iter() {
        let (k, s) = if x.long < x.short { ((x.long, x.short), 1) } else { ((x.short, x.long), -1) };
        let e = by.entry(k).or_default();
        e.0 += s * x.units;
        e.1 += s * x.cost;
    }
    book.clear();
    for ((a, b), (units, cost)) in by {
        // What is left of the two ways is one position; where nothing is left the two entries' difference is paid.
        if units == 0 {
            // a was long `u` at cost c1 and short `u` at cost c2: cost = c1 - c2; it paid c1 and got c2.
            cash[a] -= cost;
            cash[b] += cost;
        } else if units > 0 {
            book.push(Pos { long: a, short: b, units, cost });
        } else {
            book.push(Pos { long: b, short: a, units: -units, cost: -cost });
        }
    }
    // (3): sorted by size, a user's largest long against its largest short.
    let users = cash.len();
    for mid in 0..users {
        loop {
            let l = (0..book.len()).filter(|i| book[*i].long == mid).max_by_key(|i| book[*i].units);
            let s = (0..book.len()).filter(|i| book[*i].short == mid).max_by_key(|i| book[*i].units);
            let (Some(l), Some(s)) = (l, s) else { break };
            // `mid` is long with `book[l].short` and short with `book[s].long`: those two face each other.
            let u = book[l].units.min(book[s].units);
            let (from, to) = (book[s].long, book[l].short);
            let cl = book[l].cost / book[l].units * u + if u == book[l].units { book[l].cost % book[l].units } else { 0 };
            let cs = book[s].cost / book[s].units * u + if u == book[s].units { book[s].cost % book[s].units } else { 0 };
            book[l].units -= u;
            book[l].cost -= cl;
            book[s].units -= u;
            book[s].cost -= cs;
            // The new position keeps the long's entry (`cs`: what `from` entered at); `to` was short at `cl` and
            // is now short at `cs`: the one between, whose two entries those were, settles the difference with it.
            cash[mid] += cs - cl;
            cash[to] += cl - cs;
            if from != to {
                book.push(Pos { long: from, short: to, units: u, cost: cs });
            } else {
                // (The same user at both ends: nothing stands, and it is paid what the two entries differ by.)
                cash[from] += 0;
            }
            book.retain(|x| x.units > 0);
        }
    }
    book.sort_by_key(|x| (x.long, x.short));
    let mut b = before;
    b.sort_by_key(|x| (x.long, x.short));
    *book != b
}

/// 200 positions among eight users are made a position a pair of a long user and a short one in a few rounds, and
/// every user has the units it had and is worth what it was at any price.
#[test]
fn positions_among_many_users_are_made_few_by_sorting_and_nobody_stands_otherwise() {
    let mut g = Rng(5);
    let (mut most_rounds, mut most_left) = (0, 0);
    for _ in 0..300 {
        let n = g.range(3, 8) as usize;
        let mut book: Vec<Pos> = (0..g.range(20, 200))
            .map(|_| {
                let long = g.range(0, n as i64 - 1) as usize;
                let short = (long + g.range(1, n as i64 - 1) as usize) % n;
                let units = g.range(1, 10);
                Pos { long, short, units, cost: units * g.range(900, 1_100) }
            })
            .collect();
        let mut cash = vec![0i64; n];
        let was: Vec<_> = [800, 1_000, 1_300].iter().map(|p| standing(n, &book, &cash, *p)).collect();
        let had = book.len();
        let mut rounds = 0;
        while round(&mut book, &mut cash) {
            rounds += 1;
            assert!(rounds < 50, "it ends");
            let now: Vec<_> = [800, 1_000, 1_300].iter().map(|p| standing(n, &book, &cash, *p)).collect();
            assert_eq!(now, was, "after round {rounds} every user has its units and its worth at every price");
        }
        // Nobody is long with one and short with another: every user is on one side, and a position is between a
        // user that is long and one that is short, one a pair. (A square of four, two long and two short all facing
        // each other, stays: taking it out would have two users face who did not.)
        for u in 0..n {
            assert!(!(book.iter().any(|x| x.long == u) && book.iter().any(|x| x.short == u)), "user {u} is on one side only");
        }
        let longs = (0..n).filter(|u| book.iter().any(|x| x.long == *u)).count();
        let shorts = (0..n).filter(|u| book.iter().any(|x| x.short == *u)).count();
        assert!(book.len() <= longs * shorts && book.len() <= had.max(1));
        assert_eq!(cash.iter().sum::<i64>(), 0, "what is paid on the way is paid between the users");
        most_rounds = most_rounds.max(rounds);
        most_left = most_left.max(book.len());
    }
    println!("300 books of 20 to 200 positions among 3 to 8 users: at most {most_left} positions left, in {most_rounds} rounds at the most");
}
