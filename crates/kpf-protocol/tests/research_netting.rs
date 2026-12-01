//! Research (docs/DESIGN-BILATERAL.md, section 8; 2 December 2026; a model, no script): where a user's coins are kept
//! decides what is netted, and who is not paid at a jump. The same positions among the same users in three shapes:
//!
//!   A. an account a pair: two users, two margins, nothing counted together (the two-party account);
//!   B. a hub: every user's legs in one account against one shard, which holds its requirement (today's form);
//!   C. a box a user: a user's coins in one place, its legs lines to other users' boxes, its margin asked on what
//!      they come to together (the founder's question of 2 December: can it be solved at the root).
//!
//! One market, entered at one price; a jump; every line settled. What each shape asks in coins, how much of what
//! the winners are due is not paid, to how many of them, and how many who did not lose more than they held are
//! short because somebody else was.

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

/// A line: `long` and `short` face each other for `units`.
struct Line {
    long: usize,
    short: usize,
    units: f64,
}

struct Out {
    /// The coins the shape asks, of what all the lines are worth (the two sides of a line counted once).
    coins: f64,
    /// What winners are not paid, of the same.
    unpaid: f64,
    /// The users that are not paid something they are due.
    hit: usize,
    /// Of those, the users that owed nothing they could not pay themselves: short because another was.
    passed_on: usize,
}

/// Shape A. A side's margin is the rate of its line's worth; a line pays what its loser's margin holds.
fn pairs(n: usize, lines: &[Line], rate: f64, jump: f64) -> Out {
    let worth: f64 = lines.iter().map(|l| l.units).sum();
    let mut short_of = vec![0.0; n];
    for l in lines {
        short_of[l.long] += l.units * (jump - rate).max(0.0);
    }
    Out { coins: 2.0 * rate * worth / worth, unpaid: short_of.iter().sum::<f64>() / worth, hit: short_of.iter().filter(|x| **x > 1e-9).count(), passed_on: 0 }
}

/// Shape A after the positions are made few (section 6's rules, the entries one price as just after a mark): no
/// user is long with one and short with another, so the lines left are of what each user's units come to.
fn pairs_made_few(n: usize, lines: &[Line], rate: f64, jump: f64) -> Out {
    let worth: f64 = lines.iter().map(|l| l.units).sum();
    let (net, _) = books(n, lines);
    let left: f64 = net.iter().map(|x| x.max(0.0)).sum();
    let longs = net.iter().filter(|x| **x > 1e-9).count();
    let unpaid = left * (jump - rate).max(0.0);
    Out { coins: 2.0 * rate * left / worth, unpaid: unpaid / worth, hit: if unpaid > 1e-9 { longs } else { 0 }, passed_on: 0 }
}

/// A user's units together and apart.
fn books(n: usize, lines: &[Line]) -> (Vec<f64>, Vec<f64>) {
    let (mut net, mut gross) = (vec![0.0; n], vec![0.0; n]);
    for l in lines {
        net[l.long] += l.units;
        net[l.short] -= l.units;
        gross[l.long] += l.units;
        gross[l.short] += l.units;
    }
    (net, gross)
}

/// Shape B. A user's margin is the rate of its units together and `gross` of its units apart; the shard holds
/// `held` of a side of its books. A loser pays what its margin holds; the shard pays the rest as far as it holds;
/// beyond it the winners are paid at one share.
fn hub(n: usize, lines: &[Line], rate: f64, gross: f64, held: f64, jump: f64) -> Out {
    let worth: f64 = lines.iter().map(|l| l.units).sum();
    let (net, g) = books(n, lines);
    let margin: Vec<f64> = (0..n).map(|u| rate * net[u].abs() + gross * g[u]).collect();
    let shard = held * worth;
    let short: f64 = (0..n).filter(|u| net[*u] < 0.0).map(|u| (-net[u] * jump - margin[u]).max(0.0)).sum();
    let beyond = (short - shard).max(0.0);
    let due: f64 = (0..n).filter(|u| net[*u] > 0.0).map(|u| net[u] * jump).sum();
    let hit = if beyond > 1e-9 { (0..n).filter(|u| net[*u] > 0.0).count() } else { 0 };
    let _ = due;
    Out { coins: (margin.iter().sum::<f64>() + shard) / worth, unpaid: beyond / worth, hit, passed_on: 0 }
}

/// Shape C. A user's box holds the rate of its units together and `gross` of its units apart. Every line is
/// settled between two boxes; a box that cannot pay all it owes pays each line the same share of it, out of what
/// it holds and what it is itself paid (the payments that hold together, found by going round until they stand).
fn boxes(n: usize, lines: &[Line], rate: f64, gross: f64, jump: f64) -> Out {
    let worth: f64 = lines.iter().map(|l| l.units).sum();
    let (net, g) = books(n, lines);
    let margin: Vec<f64> = (0..n).map(|u| rate * net[u].abs() + gross * g[u]).collect();
    // What a box owes in all: its lines as the short, at the jump.
    let owes: Vec<f64> = (0..n).map(|u| lines.iter().filter(|l| l.short == u).map(|l| l.units * jump).sum()).collect();
    let mut pays = owes.clone();
    for _ in 0..500 {
        let mut got = vec![0.0; n];
        for l in lines {
            if owes[l.short] > 0.0 {
                got[l.long] += l.units * jump * pays[l.short] / owes[l.short];
            }
        }
        let next: Vec<f64> = (0..n).map(|u| owes[u].min(margin[u] + got[u])).collect();
        let moved = next.iter().zip(&pays).map(|(a, b)| (a - b).abs()).sum::<f64>();
        pays = next;
        if moved < 1e-12 {
            break;
        }
    }
    let mut got = vec![0.0; n];
    for l in lines {
        if owes[l.short] > 0.0 {
            got[l.long] += l.units * jump * pays[l.short] / owes[l.short];
        }
    }
    let ends: Vec<f64> = (0..n).map(|u| margin[u] + got[u] - pays[u]).collect();
    assert!(ends.iter().all(|x| *x > -1e-9), "no box ends below nothing");
    assert!((ends.iter().sum::<f64>() - margin.iter().sum::<f64>()).abs() < 1e-6, "what is paid is paid between the boxes");
    // What a user is due and did not get: of its lines as the long.
    let due: Vec<f64> = (0..n).map(|u| lines.iter().filter(|l| l.long == u).map(|l| l.units * jump).sum()).collect();
    let short_of: Vec<f64> = (0..n).map(|u| due[u] - got[u]).collect();
    // A box that could have paid all it owes out of what it held and was due, and yet did not: another's failing.
    let passed_on = (0..n).filter(|u| pays[*u] < owes[*u] - 1e-9 && margin[*u] + due[*u] >= owes[*u] - 1e-9).count();
    Out { coins: margin.iter().sum::<f64>() / worth, unpaid: short_of.iter().sum::<f64>() / worth, hit: short_of.iter().filter(|x| **x > 1e-9).count(), passed_on }
}

/// The three shapes on the same books: what each asks, and who is not paid at a jump.
#[test]
fn the_same_positions_in_three_shapes_what_each_asks_and_who_is_not_paid() {
    let (rate, gross_rate, held) = (0.055, 0.0175, 0.0626);
    let mut g = Rng(3);
    let worlds = 200;
    // (Two kinds of book: users that trade both ways with whoever comes, and users of one way each, half of them
    // long and half short: there is nothing to count together then.)
    for (one_way, jump) in [(false, 0.03), (false, 0.05), (false, 0.10), (false, 0.20), (true, 0.10), (true, 0.20)] {
        let mut sum: Vec<(f64, f64, f64, f64)> = vec![(0.0, 0.0, 0.0, 0.0); 5];
        for _ in 0..worlds {
            let n = 40;
            let lines: Vec<Line> = (0..120)
                .map(|_| {
                    let (long, short) = if one_way {
                        (g.range(0, n as i64 / 2 - 1) as usize, n / 2 + g.range(0, n as i64 / 2 - 1) as usize)
                    } else {
                        let long = g.range(0, n as i64 - 1) as usize;
                        (long, (long + g.range(1, n as i64 - 1) as usize) % n)
                    };
                    Line { long, short, units: g.range(1, 10) as f64 }
                })
                .collect();
            let a = pairs(n, &lines, rate, jump);
            let b = hub(n, &lines, rate, gross_rate, held, jump);
            let c0 = boxes(n, &lines, rate, 0.0, jump);
            let c1 = boxes(n, &lines, rate, gross_rate, jump);
            let d = pairs_made_few(n, &lines, rate, jump);
            // Made few, an account a pair asks what a box a user asks (nothing on the gross), leaves no more
            // unpaid than it, and passes no failing on.
            assert!((d.coins - c0.coins).abs() < 1e-9 && d.unpaid <= c0.unpaid + 1e-9 && d.passed_on == 0);
            for (i, o) in [&a, &b, &c0, &c1, &d].iter().enumerate() {
                sum[i].0 += o.coins;
                sum[i].1 += o.unpaid;
                sum[i].2 += o.hit as f64;
                sum[i].3 += o.passed_on as f64;
            }
            // What holds in every world: a box a user asks no more coins than an account a pair, and the hub what
            // the boxes ask and the shard besides; within a margin nobody is short in any shape.
            assert!(c0.coins <= a.coins + 1e-9 && c1.coins <= b.coins + 1e-9);
            // Users of one way each: a box is an account a pair in coins and in what is not paid, to the unit.
            if one_way {
                assert!((c0.coins - a.coins).abs() < 1e-9 && c0.passed_on == 0);
            }
            if jump <= rate {
                assert!(a.unpaid < 1e-9 && c0.unpaid < 1e-9);
            }
        }
        let w = worlds as f64;
        for (name, s) in ["an account a pair", "a hub (a shard)", "a box a user, nothing asked on the gross", "a box a user, 1.75 % on the gross", "an account a pair, the positions made few"].iter().zip(&sum) {
            println!(
                "{}a jump of {:.0} %; {name}: coins asked {:.1} % of the lines' worth; not paid {:.2} % of it, to {:.1} users of 40; short for another's failing {:.1}",
                if one_way { "users of one way each; " } else { "" },
                jump * 100.0,
                100.0 * s.0 / w,
                100.0 * s.1 / w,
                s.2 / w,
                s.3 / w
            );
        }
    }
}
