//! Research (docs 15.29; 1 December 2026; a model, no script): what bounds a committee's quorum that signs a false
//! price, against what its members have at stake, with no object every user touches.
//!
//! What a lie takes leaves through the shards: a gain paid at the false price, a draw counted at it. What an honest
//! account loses to a false liquidation goes INTO its shard. So the bound is on what a shard lets OUT, not on what
//! stands in it: each shard has a bucket, at most `burst` at once and `refill` more an epoch; the committee's cap
//! object allots buckets to shards (a shard once, when it asks: no user's transaction touches it), and what all the
//! buckets let out in the epochs a lie lasts is no more than what a quorum has at stake. What an honest shard owes
//! beyond its bucket waits.
//!
//! A charge does not stop a seat (`DESIGN-COMMITTEE.md` 5a: anyone could otherwise silence a roster for the bonds),
//! so a lie lasts until its signers are slashed and out of the tables: 24 epochs of 300 s here (a charge contested
//! within an hour, judged, and an epoch more).
//!
//! The numbers: a price that moves an epoch as the XAG/KAS feed did over 300 s (the quantiles of
//! `research_solvency_accounts.rs`); the worst honest flow, every gain taken out in its epoch. The feed's own path
//! (its moves in their order, which these draws are not) is in docs 15.29.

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
    /// A shard asks a bucket: all of it or nothing. What it lets out in `LASTS` epochs is its burst and that many
    /// refills.
    fn allot(&mut self, burst: i64, refill: i64) -> bool {
        let most = burst + LASTS * refill;
        if burst <= 0 || refill < 0 || self.allotted + most > self.quorum {
            return false;
        }
        self.allotted += most;
        true
    }
    /// A shard gives its bucket back (it is ended, or asks a smaller one).
    fn free(&mut self, burst: i64, refill: i64) {
        self.allotted -= burst + LASTS * refill;
    }
}

#[derive(Clone)]
struct Shard {
    /// What its legs are worth, the two ways together; whether its users are all one way (it pays what moves their
    /// way, whole) or set off (half of every move).
    gross: i64,
    one_way: i64,
    /// What it and its users' accounts hold: all a false price can move.
    holds: i64,
    burst: i64,
    refill: i64,
    level: i64,
    /// What it owes and has not paid for its bucket.
    waits: i64,
}
impl Shard {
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

fn world(g: &mut Rng, shards: i64) -> Vec<Shard> {
    (0..shards)
        .map(|_| {
            let gross = g.range(200, 20_000) * KAS;
            // (A shard at its upper requirement and its users at their entry's coins, to five times that.)
            let holds = gross / 10_000 * g.range(1_350, 6_000);
            Shard { gross, one_way: g.range(-1, 1), holds, burst: 0, refill: 0, level: 0, waits: 0 }
        })
        .collect()
}

/// `epochs` epochs with buckets of `burst_bps` and `refill_bps` (hundredths of a percent of a shard's gross) and a
/// quorum's stake of exactly what those let out while a lie lasts. Returns: shard-epochs, those in which a payment
/// waited, the longest wait, what a lie takes with the buckets and without, the stake.
fn run(seed: u64, burst_bps: i64, refill_bps_100: i64, epochs: i64) -> (i64, i64, i64, i64, i64, i64) {
    let mut g = Rng(seed);
    let mut shards = world(&mut g, 12);
    let per = |x: i64, bps_100: i64| x / 1_000_000 * bps_100;
    let quorum: i64 = shards.iter().map(|s| per(s.gross, burst_bps * 100) + LASTS * per(s.gross, refill_bps_100)).sum();
    let mut cap = Cap { quorum, allotted: 0 };
    for s in shards.iter_mut() {
        let (b, r) = (per(s.gross, burst_bps * 100), per(s.gross, refill_bps_100));
        assert!(cap.allot(b, r), "a stake of what the buckets let out allots every shard its bucket");
        (s.burst, s.refill, s.level) = (b, r, b);
    }
    // (One more would be refused, and a bucket given back is allotted again.)
    assert!(!cap.allot(KAS, 0));
    cap.free(shards[0].burst, shards[0].refill);
    assert!(cap.allot(shards[0].burst, shards[0].refill) && cap.allotted == cap.quorum);
    let (mut n, mut waited, mut longest) = (0, 0, 0i64);
    let mut streak = vec![0i64; shards.len()];
    for _ in 0..epochs {
        let m = g.moved();
        for (i, s) in shards.iter_mut().enumerate() {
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
    // A lie of the quorum: for `LASTS` epochs every shard pays its accounts all its bucket lets (a full bucket and
    // every refill), or all it and its users hold (with no bucket).
    let with: i64 = shards.iter().map(|s| (s.burst + LASTS * s.refill).min(s.holds)).sum();
    let without: i64 = shards.iter().map(|s| s.holds).sum();
    assert!(with <= cap.quorum, "with the buckets a lie takes no more than its signers lose: {with} against {}", cap.quorum);
    (n, waited, longest, with, without, cap.quorum)
}

/// What a bucket has to be for honest payments not to wait, and what a quorum then has at stake: the burst and 24
/// refills, of all the gross under the committee.
#[test]
fn buckets_on_what_shards_let_out_bound_a_lie_by_the_stake() {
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
            "a bucket of {:.2} % of a shard's gross at once and {:.2} % an epoch more, a quorum's stake of {stake:.1} % of all the gross: a payment waited in {:.3} % of {n} shard-epochs, {longest} epochs at the most; a lie takes {:.0} % of the stake with the buckets, {:.0} % without",
            burst as f64 / 100.0,
            refill as f64 / 100.0,
            100.0 * waited as f64 / n as f64,
            100.0 * with as f64 / quorum as f64,
            100.0 * without as f64 / quorum as f64
        );
        assert!(with <= quorum && without > quorum, "without a bucket a lie takes more than its signers lose");
    }
    // The bucket that let the feed's own path of 40 hours through without a wait (2 % and 0.15 %) does not let 200
    // days of these draws through (a payment waits in 3 shard-epochs of 10,000, an hour at the most); 3 % and
    // 0.15 % does.
    let waited = |burst: i64| (1..=200u64).map(|s| run(s * 7_919, burst, 1_500, 288).1).sum::<i64>();
    assert!(waited(200) > 0 && waited(300) == 0);
}

/// The object's rule alone, under buckets asked and given back in any order: never more allotted than a quorum has
/// at stake, and a stake that is too small leaves the last to ask with nothing (a shard with no bucket pays nothing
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
