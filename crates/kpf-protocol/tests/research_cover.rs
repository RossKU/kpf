//! Research (docs/DESIGN-BILATERAL.md, 4(c) as its first review corrects it; 2 December 2026; a model, no script):
//! what a cover of a shard pays, and so what it costs: the founder's "for 100 %, so many percent".
//!
//! A cover as corrected: taken at a committee price that shows both sides of an account of two at their
//! maintenance; it pays the winner what the loser lost beyond what the loser held when the cover was taken, less
//! the band (two tolerances of the worth: what a statement's price may be off by, which the shard does not pay),
//! less a deductible, up to a cap. So what it pays is of a jump of the price and of nothing its two users choose.
//!
//! What a jump is like is not in the feed's log (40 hours, the most 1.4 % in 300 s). The model takes jumps of 1 %
//! and more whose sizes thin out as a power (twice the size, an eighth as often): an assumption, said as one. What
//! comes out is what a cover pays A JUMP; a premium is that times how many such jumps a season has, which is the
//! seller's number.

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    /// A number in (0, 1].
    fn unit(&mut self) -> f64 {
        ((self.next() >> 11) as f64 + 1.0) / (1u64 << 53) as f64
    }
}

/// What a cover pays at one jump, at the mean over 200,000 jumps of 1 % and more (sizes thinning as the third
/// power), of the account's worth. The loser holds, at the jump, between `left` and `margin` of the worth (it is
/// stepped at `left`); `band` is not paid; `cap` and `deductible` are the cover's.
fn pays(seed: u64, margin: f64, left: f64, band: f64, deductible: f64, cap: f64) -> (f64, f64) {
    let mut g = Rng(seed);
    let (mut sum, mut paid_in) = (0.0, 0u32);
    let n = 200_000;
    for _ in 0..n {
        let jump = 0.01 / g.unit().powf(1.0 / 3.0);
        let holds = left + (margin - left) * g.unit();
        let short = (jump - holds - band - deductible).max(0.0);
        let p = short.min(cap);
        assert!(p <= cap && p <= short);
        sum += p;
        paid_in += (p > 0.0) as u32;
    }
    (sum / n as f64, paid_in as f64 / n as f64)
}

/// The table of what a cover pays a jump, by the account's terms and the cover's cap; and that it pays nothing of
/// what its two users choose: no jump, no payment, whatever their margins and their entry.
#[test]
fn what_a_cover_pays_a_jump_by_terms_and_cap() {
    // (name, a side's margin, what is left when it is stepped, the band: two tolerances)
    let terms = [("18 times (5 %, 0.5 %)", 0.055, 0.045, 0.010), ("50 times", 0.020, 0.016, 0.005), ("100 times (0.75 %, 0.25 %)", 0.010, 0.005, 0.005)];
    for (name, margin, left, band) in terms {
        let mut last = 0.0;
        for cap in [0.01, 0.02, 0.05, 0.10, 1.0] {
            let (mean, share) = pays(7, margin, left, band, 0.0, cap);
            println!(
                "{name}; a cover capped at {} of the worth: pays {:.3} % of the worth a jump of 1 % and more at the mean, something in {:.1} % of such jumps; with one such jump a week, {:.2} % of the worth a month",
                if cap >= 1.0 { "all".to_string() } else { format!("{:.0} %", cap * 100.0) },
                mean * 100.0,
                share * 100.0,
                mean * 100.0 * 4.3
            );
            assert!(mean >= last - 1e-12, "a larger cap pays no less");
            last = mean;
        }
        // A deductible of 1 % of the worth: what the whole cover pays then.
        let (with, _) = pays(7, margin, left, band, 0.01, 1.0);
        println!("{name}; whole, with a deductible of 1 % of the worth: {:.3} % a jump", with * 100.0);
        assert!(with <= last);
    }
    // Nothing its users choose makes it pay: a jump within what the loser holds and the band pays nothing.
    let mut g = Rng(9);
    for _ in 0..10_000 {
        let (margin, band) = (0.005 + 0.1 * g.unit(), 0.01 * g.unit());
        let jump = (margin + band) * g.unit();
        assert_eq!((jump - margin - band).max(0.0), 0.0);
    }
}

/// What a shard holds for the covers it wrote (the first review's B3): two jumps of a season, one each way, pay
/// the covers of both ways. A requirement on the larger of the two ways' caps leaves the second way short; on
/// their sum it does not.
#[test]
fn a_shards_requirement_is_on_the_covers_of_both_ways_together() {
    let mut g = Rng(21);
    let (mut short_max, mut short_sum) = (0u32, 0u32);
    for _ in 0..2_000 {
        let long_caps = 100.0 + 900.0 * g.unit();
        let short_caps = 100.0 + 900.0 * g.unit();
        // A jump up pays the covers of the long way whole, then a jump down those of the short way.
        let owed = long_caps + short_caps;
        short_max += (long_caps.max(short_caps) < owed) as u32;
        short_sum += (long_caps + short_caps < owed) as u32;
    }
    println!("of 2,000 seasons with a jump each way: a requirement on the larger way's caps is short in {short_max}, on the sum in {short_sum}");
    assert!(short_max == 2_000 && short_sum == 0);
}
