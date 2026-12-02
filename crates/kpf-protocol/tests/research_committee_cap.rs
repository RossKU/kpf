//! Research (docs 15.29; 1 December 2026; a model, no script): what bounds a committee's quorum that signs a false
//! price, against what its members have at stake, with no object every user touches.
//!
//! What a lie takes leaves through the reserves: a gain paid at the false price, a withdrawal counted at it. What an honest
//! position loses to a false liquidation goes INTO its reserve. So the bound is on what a reserve lets OUT, not on what
//! stands in it: each reserve has a bucket, at most `burst` at once and `refill` more an epoch; the committee's cap
//! object allots buckets to reserves (a reserve once, when it asks: no user's transaction touches it), and what all the
//! buckets let out in the epochs a lie lasts is no more than what a quorum has at stake. What an honest reserve owes
//! beyond its bucket waits.
//!
//! A charge does not stop a member (`DESIGN-COMMITTEE.md` 5a: anyone could otherwise silence a committee for the bonds),
//! so a lie lasts until its signers are slashed and out of the tables: 24 epochs of 300 s here (a charge contested
//! within an hour, judged, and an epoch more).
//!
//! The numbers: a price that moves an epoch as the XAG/KAS feed did over 300 s (the quantiles of
//! `research_solvency_positions.rs`); the worst honest flow, every gain taken out in its epoch. The feed's own path
//! (its moves in their order, which these withdraws are not) is in docs 15.29.

const KAS: i64 = 100_000_000;
const LASTS: i64 = 24;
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
    /// A move of an epoch, in millionths of the price.
    fn moved(&mut self) -> i64 {
        let u = self.range(0, 9_999);
        let k = QS.iter().rposition(|x| *x <= u).unwrap().min(QS.len() - 2);
        MOVED_300S[k] + (MOVED_300S[k + 1] - MOVED_300S[k]) * (u - QS[k]) / (QS[k + 1] - QS[k])
    }
}

/// The committee's cap object: what a quorum has at stake, and what the buckets it allotted let out while a lie lasts.
struct Cap {
    quorum: i64,
    allotted: i64,
}
impl Cap {
    /// A reserve asks a bucket: all of it or nothing. What it lets out in `LASTS` epochs is its burst and that many
    /// refills.
    fn allot(&mut self, burst: i64, refill: i64) -> bool {
        let most = burst + LASTS * refill;
        if burst <= 0 || refill < 0 || self.allotted + most > self.quorum {
            return false;
        }
        self.allotted += most;
        true
    }
    /// A reserve gives its bucket back (it is ended, or asks a smaller one).
    fn free(&mut self, burst: i64, refill: i64) {
        self.allotted -= burst + LASTS * refill;
    }
}

#[derive(Clone)]
struct Reserve {
    /// What its legs are worth, the two ways together; whether its users are all one way (it pays what moves their
    /// way, whole) or set off (half of every move).
    gross: i64,
    one_way: i64,
    /// What it and its users' positions hold: all a false price can move.
    holds: i64,
    burst: i64,
    refill: i64,
    level: i64,
    /// What it owes and has not paid for its bucket.
    waits: i64,
}
impl Reserve {
    fn epoch(&mut self) {
        self.level = (self.level + self.refill).min(self.burst);
        let w = std::mem::take(&mut self.waits);
        self.pay(w);
    }
    /// It pays `x` as far as the bucket goes; the rest waits.
    fn pay(&mut self, x: i64) -> i64 {
        let now = x.min(self.level).max(0);
        self.level -= now;
        self.waits += x - now;
        now
    }
}

fn world(g: &mut Rng, reserves: i64) -> Vec<Reserve> {
    (0..reserves)
        .map(|_| {
            let gross = g.range(200, 20_000) * KAS;
            // (A reserve at its upper requirement and its users at their entry's coins, to five times that.)
            let holds = gross / 10_000 * g.range(1_350, 6_000);
            Reserve { gross, one_way: g.range(-1, 1), holds, burst: 0, refill: 0, level: 0, waits: 0 }
        })
        .collect()
}

/// `epochs` epochs with buckets of `burst_bps` and `refill_bps` (hundredths of a percent of a reserve's gross) and a
/// quorum's stake of exactly what those let out while a lie lasts. Returns: shard-epochs, those in which a payment
/// waited, the longest wait, what a lie takes with the buckets and without, the stake.
fn run(seed: u64, burst_bps: i64, refill_bps_100: i64, epochs: i64) -> (i64, i64, i64, i64, i64, i64) {
    let mut g = Rng(seed);
    let mut reserves = world(&mut g, 12);
    let per = |x: i64, bps_100: i64| x / 1_000_000 * bps_100;
    let quorum: i64 = reserves.iter().map(|s| per(s.gross, burst_bps * 100) + LASTS * per(s.gross, refill_bps_100)).sum();
    let mut cap = Cap { quorum, allotted: 0 };
    for s in reserves.iter_mut() {
        let (b, r) = (per(s.gross, burst_bps * 100), per(s.gross, refill_bps_100));
        assert!(cap.allot(b, r), "a stake of what the buckets let out allots every reserve its bucket");
        (s.burst, s.refill, s.level) = (b, r, b);
    }
    // (One more would be refused, and a bucket given back is allotted again.)
    assert!(!cap.allot(KAS, 0));
    cap.free(reserves[0].burst, reserves[0].refill);
    assert!(cap.allot(reserves[0].burst, reserves[0].refill) && cap.allotted == cap.quorum);
    let (mut n, mut waited, mut longest) = (0, 0, 0i64);
    let mut streak = vec![0i64; reserves.len()];
    for _ in 0..epochs {
        let m = g.moved();
        for (i, s) in reserves.iter_mut().enumerate() {
            s.epoch();
            let pays = match s.one_way {
                1 => s.gross / 1_000_000 * m.max(0),
                -1 => s.gross / 1_000_000 * (-m).max(0),
                _ => s.gross / 2 / 1_000_000 * m.abs(),
            };
            s.pay(pays);
            assert!(s.level >= 0 && s.level <= s.burst);
            n += 1;
            if s.waits > 0 {
                waited += 1;
                streak[i] += 1;
                longest = longest.max(streak[i]);
            } else {
                streak[i] = 0;
            }
        }
    }
    // A lie of the quorum: for `LASTS` epochs every reserve pays its positions all its bucket lets (a full bucket and
    // every refill), or all it and its users hold (with no bucket).
    let with: i64 = reserves.iter().map(|s| (s.burst + LASTS * s.refill).min(s.holds)).sum();
    let without: i64 = reserves.iter().map(|s| s.holds).sum();
    assert!(with <= cap.quorum, "with the buckets a lie takes no more than its signers lose: {with} against {}", cap.quorum);
    (n, waited, longest, with, without, cap.quorum)
}

/// What a bucket has to be for honest payments not to wait, and what a quorum then has at stake: the burst and 24
/// refills, of all the gross under the committee.
#[test]
fn buckets_on_what_reserves_let_out_bound_a_lie_by_the_stake() {
    // (burst in hundredths of a percent; refill in ten-thousandths of a percent: 15 is 0.15 %.)
    for (burst, refill) in [(100, 10), (150, 10), (200, 15), (300, 15), (200, 30)] {
        let (mut n, mut waited, mut longest, mut with, mut without, mut quorum) = (0, 0, 0, 0i128, 0i128, 0i128);
        for seed in 1..=200u64 {
            let r = run(seed * 7_919, burst, refill * 100, 288);
            n += r.0;
            waited += r.1;
            longest = longest.max(r.2);
            with += r.3 as i128;
            without += r.4 as i128;
            quorum += r.5 as i128;
        }
        let stake = burst as f64 / 100.0 + LASTS as f64 * refill as f64 / 100.0;
        println!(
            "a bucket of {:.2} % of a reserve's gross at once and {:.2} % an epoch more, a quorum's stake of {stake:.1} % of all the gross: a payment waited in {:.3} % of {n} shard-epochs, {longest} epochs at the most; a lie takes {:.0} % of the stake with the buckets, {:.0} % without",
            burst as f64 / 100.0,
            refill as f64 / 100.0,
            100.0 * waited as f64 / n as f64,
            100.0 * with as f64 / quorum as f64,
            100.0 * without as f64 / quorum as f64
        );
        assert!(with <= quorum && without > quorum, "without a bucket a lie takes more than its signers lose");
    }
    // The bucket that let the feed's own path of 40 hours through without a wait (2 % and 0.15 %) does not let 200
    // days of these withdraws through (a payment waits in 3 shard-epochs of 10,000, an hour at the most); 3 % and
    // 0.15 % does.
    let waited = |burst: i64| (1..=200u64).map(|s| run(s * 7_919, burst, 1_500, 288).1).sum::<i64>();
    assert!(waited(200) > 0 && waited(300) == 0);
}

/// The object's rule alone, under buckets asked and given back in any order: never more allotted than a quorum has
/// at stake, and a stake that is too small leaves the last to ask with nothing (a reserve with no bucket pays nothing
/// out: it is safe, and stopped).
#[test]
fn the_cap_object_allots_all_or_nothing_and_never_more_than_the_stake() {
    let mut g = Rng(42);
    for _ in 0..2_000 {
        let mut cap = Cap { quorum: g.range(1, 5_000) * KAS, allotted: 0 };
        let mut held: Vec<(i64, i64)> = vec![];
        for _ in 0..g.range(1, 40) {
            if !held.is_empty() && g.range(0, 3) == 0 {
                let (b, r) = held.swap_remove(g.range(0, held.len() as i64 - 1) as usize);
                cap.free(b, r);
            } else {
                let (b, r) = (g.range(-5, 300) * KAS, g.range(-1, 20) * KAS);
                let before = cap.allotted;
                if cap.allot(b, r) {
                    held.push((b, r));
                    assert!(b > 0 && r >= 0);
                } else {
                    assert_eq!(cap.allotted, before);
                }
            }
            let sum: i64 = held.iter().map(|(b, r)| b + LASTS * r).sum();
            assert!(cap.allotted == sum && sum <= cap.quorum);
        }
    }
}

// ================================================================================================================
// Restitution (docs 15.29, the third part): after a false price is judged and its signers slashed, is everybody who
// did not lie made whole out of the slashed stake, and is the stake enough?
//
// The rule on paper. The slashed stake is a pot. A transaction that used the false tick is shown (cited), and the
// quorum that sits after the slash signs the price of that time on demand, as it signs any price: the difference
// to it is what the transaction moved wrongly.
//   - a position liquidated at the false price claims of its reserve what it paid in beyond the true price, and of the
//     pot the fee its liquidator took;
//   - a reserve claims of the pot what it let out beyond the true price (its bucket bounds it);
//   - a note written at the false price and not yet paid is spent with nothing paid.
// The model: one market at the price P, every leg entered at P (so at the true price nobody gains or loses, and
// "whole" is "holds what it held"); the quorum signs P' above it; the liars are long and leave at P', the honest
// shorts that P' puts below their maintenance are liquidated by the liars.

#[derive(Clone)]
struct Pos {
    liar: bool,
    /// Units: above zero long.
    units: i64,
    coins: i64,
    had: i64,
    /// What it paid into its reserve, and to its liquidator, at the false price.
    paid_in: i64,
    fee: i64,
}

struct Lie {
    honest_whole: bool,
    reserve_whole: bool,
    pot_left: i64,
    liars_net: i64,
    pot_short: i64,
}

/// A lie and its restitution in one reserve. `bucket`: what the reserve lets out while the lie lasts (none: all it
/// holds). `stake`: what the quorum loses.
fn lie(seed: u64, bucket: Option<i64>, stake_of: impl Fn(i64, i64) -> i64) -> Lie {
    let mut g = Rng(seed);
    let p = 10 * KAS;
    let false_p = p + p / 100 * g.range(2, 60);
    let (mmr, liq) = (500, 50);
    let mut pos_list: Vec<Pos> = (0..g.range(4, 14))
        .map(|i| {
            let liar = i < 2;
            let units = if liar { g.range(5, 60) } else { g.range(1, 40) * if g.range(0, 2) == 0 { 1 } else { -1 } };
            let worth = units.abs() * p;
            let coins = worth / 10_000 * g.range(550, 3_000);
            Pos { liar, units, coins, had: coins, paid_in: 0, fee: 0 }
        })
        .collect();
    let gross: i64 = pos_list.iter().map(|a| a.units.abs() * p).sum();
    let held = gross / 10_000 * g.range(800, 2_500);
    let mut reserve = held;
    let let_out = bucket.map(|b| gross / 10_000 * b);
    let stake = stake_of(gross, let_out.unwrap_or(0));
    let d = false_p - p;
    // The honest shorts that the false price puts below their maintenance are liquidated: what they lost at it goes
    // into the reserve, and the fee to whoever steps (a liar).
    let mut fees = 0;
    for a in pos_list.iter_mut().filter(|a| !a.liar && a.units < 0) {
        let worth = a.units.abs() * false_p;
        if a.coins - a.units.abs() * d < worth / 10_000 * mmr {
            a.fee = (worth / 10_000 * liq).min(a.coins);
            a.paid_in = (a.units.abs() * d).min(a.coins - a.fee);
            a.coins -= a.fee + a.paid_in;
            reserve += a.paid_in;
            fees += a.fee;
        }
    }
    // The liars leave at the false price: the reserve pays as far as its bucket lets and it holds. What it does not
    // pay is a note, which is void.
    let mut out = 0;
    for a in pos_list.iter_mut().filter(|a| a.liar) {
        let pay = (a.units * d).min(let_out.map_or(i64::MAX, |k| k - out)).min(reserve).max(0);
        out += pay;
        reserve -= pay;
        a.coins += pay;
    }
    let liars_took = out + fees;
    // The slash, and the claims: a reserve's of the pot, a position's of its reserve and (the fee) of the pot.
    let mut pot = stake;
    let asked = out + fees;
    let from_pot = asked.min(pot);
    pot -= from_pot;
    // (Where the pot is short, the reserve's claim and the fees are paid at one share.)
    let share = |x: i64| if asked == 0 { 0 } else { (x as i128 * from_pot as i128 / asked as i128) as i64 };
    reserve += share(out);
    let mut honest_whole = true;
    for a in pos_list.iter_mut().filter(|a| !a.liar) {
        let back = a.paid_in.min(reserve);
        reserve -= back;
        a.coins += back + share(a.fee);
        honest_whole &= a.coins >= a.had - 1;
    }
    Lie { honest_whole, reserve_whole: reserve >= held - pos_list.len() as i64, pot_left: pot, liars_net: liars_took - stake, pot_short: asked - from_pot }
}

/// With a bucket and a stake of what the buckets let out and the steps' fees, a lie that is judged leaves every
/// honest position and the reserve holding what they held, the pot is enough, and the liars lost more than they took.
/// With no bucket the same stake is not enough in some worlds, and there those who did not lie are short.
#[test]
fn after_a_lie_is_judged_the_slashed_stake_makes_the_honest_whole_where_reserves_have_buckets() {
    // (A bucket of the burst and 24 refills of 3 % and 0.15 %: 6.6 % of the gross; the steps' fees at most the
    // liquidation rate of the gross at the false price: 0.5 % of 1.6 times the gross.)
    let stake = |gross: i64, let_out: i64| let_out.max(gross / 10_000 * 660) + gross / 10_000 * 80;
    let (mut short_worlds, mut took_most) = (0, i64::MIN);
    for seed in 1..=5_000u64 {
        let with = lie(seed * 104_729, Some(660), stake);
        assert!(with.honest_whole && with.reserve_whole, "world {seed}: with a bucket everybody who did not lie is whole");
        assert!(with.pot_short == 0 && with.pot_left >= 0, "world {seed}: the pot is enough");
        assert!(with.liars_net <= 0, "world {seed}: the liars took no more than they lost");
        took_most = took_most.max(with.liars_net);
        let without = lie(seed * 104_729, None, stake);
        short_worlds += (without.pot_short > 0) as i64;
        assert_eq!(without.pot_short > 0, !(without.honest_whole && without.reserve_whole) || without.liars_net > 0, "world {seed}: with no bucket, a pot that is short leaves somebody short or the liars ahead");
    }
    println!("5,000 lies of 2 % to 60 % above the price: with buckets nobody who did not lie is short and the liars' best is {} KAS behind; with no bucket the same stake is short in {short_worlds} worlds", took_most / KAS);
    assert!(short_worlds > 1_000);
}

// ================================================================================================================
// Seasons and a rent (docs 15.29, the fourth part): who gets a bucket where more is asked than there is, and what a
// stake that leaves does.
//
// The rule on paper. A bucket is of a season, as long as a member's exit takes (24 epochs: a member that leaves says
// so a season before, so what a quorum has at stake in the next season is known in this one). A reserve asks its
// bucket of the next season in this one and pays a rent by what the bucket lets out, to the committee's fee pool;
// a bucket not asked again is free. Nothing is allotted beyond the next season's stake.

struct Seasons {
    /// What a quorum has at stake this season and the next (known a season before).
    stake: [i64; 2],
    allotted: [i64; 2],
    rent_bps: i64,
    rent: i64,
}
impl Seasons {
    /// A bucket of the next season: all or nothing, and its rent.
    fn ask(&mut self, burst: i64, refill: i64) -> bool {
        let most = burst + LASTS * refill;
        if burst <= 0 || refill < 0 || self.allotted[1] + most > self.stake[1] {
            return false;
        }
        self.allotted[1] += most;
        self.rent += most / 10_000 * self.rent_bps;
        true
    }
    /// The season turns: the next is this one, and the one after is said.
    fn turn(&mut self, stake_after: i64) {
        self.stake = [self.stake[1], stake_after];
        self.allotted = [self.allotted[1], 0];
    }
}

/// Under stakes that rise and fall a season ahead and reserves that ask in any order, what is allotted in a season
/// is never above what a quorum has at stake in it; whoever asks all of it pays the rent of all of it, and has
/// none of the season after unless it asks and pays again.
#[test]
fn a_bucket_is_of_a_season_and_paid_for_and_never_above_the_seasons_stake() {
    let mut g = Rng(7);
    for _ in 0..500 {
        let mut s = Seasons { stake: [g.range(100, 5_000) * KAS, g.range(100, 5_000) * KAS], allotted: [0, 0], rent_bps: 10, rent: 0 };
        let mut paid = 0;
        for season in 0..30 {
            // (The first to ask in a season asks all there is, every third season: a reserve that would keep others out.)
            if season % 3 == 0 {
                let all = s.stake[1];
                assert!(s.ask(all, 0) && !s.ask(KAS, 0), "all of a season is one bucket, and then there is none");
                paid += all / 10_000 * s.rent_bps;
            } else {
                for _ in 0..g.range(0, 12) {
                    let (b, r) = (g.range(1, 400) * KAS, g.range(0, 10) * KAS);
                    let before = s.allotted[1];
                    if s.ask(b, r) {
                        paid += (b + LASTS * r) / 10_000 * s.rent_bps;
                    } else {
                        assert_eq!(s.allotted[1], before);
                    }
                }
            }
            assert!(s.allotted[0] <= s.stake[0] && s.allotted[1] <= s.stake[1]);
            assert_eq!(s.rent, paid);
            s.turn(g.range(100, 5_000) * KAS);
            assert!(s.allotted[0] <= s.stake[0] && s.allotted[1] == 0, "a season's buckets are within its stake, and the next is free until asked");
        }
    }
}

/// What a jump costs in time (docs 15.29): a reserve all one way owes its users the jump of its gross at once; its
/// bucket pays the burst, and the rest at the refill. With 3 % and 0.15 %: a jump of 5 % is paid in 14 epochs (70
/// minutes), of 10 % in 47 (four hours); a reserve set off pays half the jump, and a jump of 5 % at once.
#[test]
fn after_a_jump_a_reserve_pays_over_the_epochs_its_bucket_takes() {
    let gross = 10_000 * KAS;
    let waits = |jump_bps: i64, one_way: bool| {
        let (burst, refill) = (gross / 10_000 * 300, gross / 10_000 * 15);
        let mut s = Reserve { gross, one_way: one_way as i64, holds: gross, burst, refill, level: burst, waits: 0 };
        s.pay(gross / 10_000 * jump_bps / if one_way { 1 } else { 2 });
        let mut n = 0;
        while s.waits > 0 {
            s.epoch();
            n += 1;
        }
        n
    };
    let table: Vec<(i64, i64, i64)> = [200, 300, 500, 1_000, 2_000].iter().map(|j| (*j, waits(*j, true), waits(*j, false))).collect();
    println!("epochs of 300 s until a jump is paid whole (a reserve all one way, a reserve set off): {table:?}");
    assert_eq!(table, vec![(200, 0, 0), (300, 0, 0), (500, 14, 0), (1_000, 47, 14), (2_000, 114, 47)]);
}
