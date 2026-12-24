//! Options on the live forms, step O0 of `docs/DESIGN-OPTIONS.md` (no script: its "As built, O0"). What is here:
//!
//! - a series (2.2): a market's 201 bytes of terms and `i9(code) + i9(K) + i9(D)`, 228 bytes whose hash is the template
//!   of its book, and the payload an order of it carries (`kpf-series-1`);
//! - a market's days (2.2): `D mod 864,000 = 36,000 h`, h the first eight bytes of the market's id read as a script reads
//!   a number, modulo 24;
//! - the model of what the option scripts of O1 are to compute, in their integer arithmetic (`quoteAt`'s floors): the
//!   risk number R of a side (2.6), its line and the withdrawal's floor, the greatest of R, W and the ask (2.6, 4; review
//!   R2, N1), the time T near the day (2.6, 5; review R1, L6), a step's fee and restore and the companion's search over
//!   every restoring cut (2.7; review R1, M1), the stater's margin on the cut (2.7; review R1, L5), the bond's base and
//!   the bond (2.4, 5; S1).
//!
//! Nothing here builds or checks a transaction: the scripts (`KpfOrderMatchOption`, `KpfBiRiskOption`, ...) are O1's.
//! Every sum is taken in 128 bits and said in 64 where it fits; where a script's sum would pass 64 bits the model refuses
//! (S11 keeps a market of options below that).

use crate::bilateral::{bilateral_bond_of, counter_margin, cut_scaled, rate_up, step_fee, BilateralTerms, NOTE_MIN, PAY_MIN, STEP_FEE_MIN};
use crate::committee::blake2b;
use crate::cross::{SIDE_A, SIDE_B};
use crate::error::{Error, Result};
use crate::state::{int8, sm8, BPS, LONG, SHORT};
use crate::thin::P_PRICE;

/// A day of DAA (ten a second): a market's days are this far apart.
pub const DAY_DAA: i64 = 864_000;
/// An hour of DAA: a market's day falls at `HOUR_DAA` times its hour.
pub const HOUR_DAA: i64 = 36_000;
/// The hours of a day: a market's hour is its id's first eight bytes modulo this.
pub const HOURS: i64 = 24;
/// What a shorter day of a measurement on testnet-10 is a multiple of (`member run --day-daa`, `series days --day-daa`):
/// 24 times the grid of 100 DAA, so that every market's hour of it is a grid time. A series' day is always of `DAY_DAA`.
pub const DAY_LEN_STEP: i64 = 2_400;
/// A series' code: a call (3) or a put (5), the codes of an option side A holds.
pub const CALL: i64 = 3;
pub const PUT: i64 = 5;
/// A series: the market's 201 bytes of terms and `i9(code) + i9(K) + i9(D)`.
pub const SERIES_LEN: usize = 228;
/// The payload an order of a series carries (2.2, "the tool"): this tag and the series' 228 bytes. No script reads it.
pub const SERIES_TAG: &[u8; 12] = b"kpf-series-1";
/// The most price limit of a market of options, sompi a unit (S11): a price times 10,000 stays below 2^63.
pub const PRICE_LIMIT_MAX: i64 = 100_000_000_000_000;
/// The mark of an option position's fixed part (2.5) and the tag of a day note's state (2.8, 3).
pub const OPTION_MARK: i64 = 38;
pub const DAY_NOTE_TAG: i64 = 39;
/// How long a day table lives: thirty days after its day (2.8, 2), a number of the new committee.
pub const DAY_TABLE_LIFE: i64 = 30 * DAY_DAA;
/// The tool's default `marginCap` of a holder's series order (2.4, 5): the most the holder is held to as the base of its
/// bonds, of the series' notional.
pub const HOLDER_CAP_BPS: i64 = 1_500;
/// A held option's line (2.3, 2.6): worthless (the match writes it) or exercised.
pub const WORTHLESS: i64 = 0;
pub const EXERCISED: i64 = 1;
/// The line of an option a statement entered again at or after its day, on a position of both margins (decision 216
/// of docs/DESIGN-STAKE-CAP.md): every row of such an option at or after D writes it in its second chain, and only such
/// a leg is dropped (`KpfBiMergeOption.drop`). No reader of a line reads it before D.
pub const ENTERED: i64 = 2;

fn i9(v: i64) -> Vec<u8> {
    [&[0x08][..], &sm8(v)].concat()
}

fn no<T>(why: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(why.into()))
}

fn small(v: i128) -> Result<i64> {
    i64::try_from(v).map_err(|_| Error::Invalid("a sum past 64 bits: a script's arithmetic fails there".into()))
}

/// `quoteAt(n, sc, p)`, `floor(n p / sc)` as the scripts compute it, in 128 bits.
pub fn quote(n: i64, sc: i64, p: i64) -> i128 {
    let (n, sc, p) = (n as i128, sc.max(1) as i128, p as i128);
    (n / sc) * p + (n % sc) * (p / sc) + ((n % sc) * (p % sc)) / sc
}

// ---------------------------------------------------------------- a market's days

/// A market's hour of the day (2.2): the first eight bytes of its id read as a script reads a number (`int(byte[8])`:
/// eight bytes, little-endian, the top bit the sign), modulo 24, not below nothing.
pub fn market_hour(market: &[u8; 32]) -> i64 {
    int8(&market[..8]).rem_euclid(HOURS)
}

/// Whether `len` is a day's length the tool takes: `DAY_DAA`, or a shorter one of a measurement (a multiple of
/// `DAY_LEN_STEP`).
pub fn day_len_ok(len: i64) -> bool {
    len >= DAY_LEN_STEP && len % DAY_LEN_STEP == 0
}

/// Where a market's day falls within a day of `len` DAA: `len / 24` times its hour (36,000 h for a day of 864,000).
pub fn day_offset(market: &[u8; 32], len: i64) -> i64 {
    len / HOURS * market_hour(market)
}

/// Whether `d` is a day of the market in days of `len` DAA: `d mod len = (len / 24) h`.
pub fn is_day_of(market: &[u8; 32], d: i64, len: i64) -> bool {
    d.rem_euclid(len) == day_offset(market, len)
}

/// Whether `d` is one of the market's days: `D mod 864,000 = 36,000 h`.
pub fn is_day(market: &[u8; 32], d: i64) -> bool {
    is_day_of(market, d, DAY_DAA)
}

/// The market's first day at or after `from`, in days of `len` DAA.
pub fn next_day_of(market: &[u8; 32], from: i64, len: i64) -> i64 {
    let d = from - from.rem_euclid(len) + day_offset(market, len);
    if d >= from {
        d
    } else {
        d + len
    }
}

/// The market's days from `from` to `to`, both counted, in days of `len` DAA.
pub fn days_between(market: &[u8; 32], from: i64, to: i64, len: i64) -> Vec<i64> {
    let mut v = vec![];
    let mut d = next_day_of(market, from, len);
    while d <= to {
        v.push(d);
        d += len;
    }
    v
}

/// The new committee's exit (2.8, 5; review R2, N2): the day table's life and two epochs of `epoch` DAA.
pub fn exit_daa(epoch: i64) -> i64 {
    DAY_TABLE_LIFE + 2 * epoch
}

// ---------------------------------------------------------------- a series

/// A series (2.2): a market's terms (the 201 bytes every order of that market hashes), a call or a put, a strike K and a
/// day D. Its hash is the template of its book.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Series {
    pub terms: BilateralTerms,
    /// `CALL` (3) or `PUT` (5).
    pub code: i64,
    /// K, sompi a unit.
    pub strike: i64,
    /// D, a day of its market (`is_day`).
    pub day: i64,
}

impl Series {
    /// The 228 bytes: the terms, then `i9(code) + i9(K) + i9(D)`.
    pub fn bytes(&self) -> Vec<u8> {
        [self.terms.bytes(), i9(self.code), i9(self.strike), i9(self.day)].concat()
    }

    /// The template of its book: `blake2b` of its 228 bytes.
    pub fn hash(&self) -> [u8; 32] {
        blake2b(&self.bytes())
    }

    /// Reads 228 bytes back, refusing anything that is not exactly a series' (its terms exactly a market's terms).
    pub fn from_bytes(b: &[u8]) -> Result<Series> {
        let bad = |why: &str| Error::Decode(format!("not a series: {why}"));
        if b.len() != SERIES_LEN {
            return Err(bad("it is 228 bytes"));
        }
        let terms = BilateralTerms::from_bytes(&b[..201]).map_err(|x| bad(&x.to_string()))?;
        if [201, 210, 219].iter().any(|i| b[*i] != 0x08) {
            return Err(bad("a push of its code, strike or day"));
        }
        let s = Series { terms, code: int8(&b[202..210]), strike: int8(&b[211..219]), day: int8(&b[220..228]) };
        if s.bytes() != b {
            return Err(bad("its bytes"));
        }
        Ok(s)
    }

    /// The payload an order of the series carries: `kpf-series-1` and its 228 bytes.
    pub fn payload(&self) -> Vec<u8> {
        [&SERIES_TAG[..], &self.bytes()].concat()
    }

    /// The series an order's payload names, where it is one.
    pub fn from_payload(p: &[u8]) -> Option<Series> {
        Series::from_bytes(p.strip_prefix(&SERIES_TAG[..])?).ok()
    }

    pub fn is_call(&self) -> bool {
        self.code == CALL
    }

    /// Its market's hour of the day.
    pub fn hour(&self) -> i64 {
        market_hour(&self.terms.market)
    }

    /// What the tool asks of a series, and the option match of O1 with it (2.2, 2.4 6, S11): the terms as an order's; a
    /// call or a put; a price limit of 10^14 or below; K above nothing and below the limit; D above nothing and a day of
    /// its market's hour. (The committee's: 2.2, S16, said by the tool, since no script tells a committee's version from
    /// its id.)
    pub fn check(&self) -> Result<()> {
        self.terms.tool_check()?;
        if self.code != CALL && self.code != PUT {
            return no("a series is a call (code 3) or a put (code 5)");
        }
        if self.terms.price_max > PRICE_LIMIT_MAX {
            return no("a market of options has a price limit of 10^14 sompi a unit or below (S11)");
        }
        if !(self.strike > 0 && self.strike < self.terms.price_max) {
            return no("the strike is above nothing and below the market's price limit");
        }
        if self.day <= 0 || !is_day(&self.terms.market, self.day) {
            return no(format!("the day is a grid time at its market's hour: D mod 864,000 = 36,000 h, here h = {} (DAA {} is not one)", self.hour(), self.day));
        }
        Ok(())
    }

    /// N_s (2.4): the series' notional of `n` units at the premium `x` a unit: `(K + x) n` for a call, `K n` for a put, at
    /// the scale, rounded down.
    pub fn notional(&self, n: i64, x: i64) -> i128 {
        quote(n, self.terms.scale, if self.is_call() { self.strike + x } else { self.strike })
    }

    /// P (2.4, 2): the premium of `n` units at `x` a unit, `x n` at the scale, rounded down.
    pub fn premium(&self, n: i64, x: i64) -> i128 {
        quote(n, self.terms.scale, x)
    }

    /// The most premium a unit a match takes (2.4, 6; review R1, L4): K for a put, the price limit for a call.
    pub fn premium_bound(&self) -> i64 {
        if self.is_call() {
            self.terms.price_max
        } else {
            self.strike
        }
    }

    /// The leg a match writes of `n` units at the premium `x` (2.3): side A the holder, the entry K, the line worthless.
    pub fn leg(&self, n: i64, x: i64) -> Leg {
        Leg::option(self.terms.market, self.terms.committee, self.terms.scale, n, self.is_call(), true, self.strike, self.day, x).with_limit(self.terms.price_max)
    }

    /// The value of a unit of the series, sompi rounded down (step O3c, decision 107): Black's (`black`) at the market's
    /// price `p` and the volatility a year `sigma`, the years to its day from the DAA `now` counted at ten DAA a second;
    /// its worth exercised at or after the day; never above the premium's bound (4.3; review R1, L4).
    pub fn value(&self, p: i64, sigma: f64, now: i64) -> i64 {
        let years = (self.day - now).max(0) as f64 / YEAR_DAA as f64;
        let v = black(self.is_call(), p as f64, self.strike as f64, sigma, years);
        if !v.is_finite() || v <= 0.0 {
            return 0;
        }
        (v.floor() as i64).clamp(0, self.premium_bound())
    }

    /// The value a taker reads of a unit (decision 108): `value` at the volatility less `VALUE_HAIRCUT_BPS` of it, three
    /// quarters of what the log says.
    pub fn value_taken(&self, p: i64, sigma: f64, now: i64) -> i64 {
        self.value(p, sigma * (BPS - VALUE_HAIRCUT_BPS) as f64 / BPS as f64, now)
    }

    /// What a taker of `n` units at the premium `x` a unit gains at the value it reads (`value_taken`), sompi at the scale
    /// rounded down: below nothing where the premium is not below that value.
    pub fn below_value(&self, n: i64, x: i64, p: i64, sigma: f64, now: i64) -> i128 {
        let d = self.value_taken(p, sigma, now) as i128 - x as i128;
        if d >= 0 {
            quote(n, self.terms.scale, d as i64)
        } else {
            -quote(n, self.terms.scale, (-d) as i64)
        }
    }
}

// ---------------------------------------------------------------- the value a taker reads (step O3c)

/// A year of 365 days in DAA (ten a second), the year of the volatility log (`tools/feed/volatility.py`).
pub const YEAR_DAA: i64 = 365 * DAY_DAA;
/// The sampling of the market's price log whose volatility a taker reads, seconds (decision 107): a reading each five
/// minutes, between the grid's ten seconds (63.7 % a year on W3's log of XAG/KAS) and a minute (70.5).
pub const VALUE_SAMPLE_S: i64 = 300;
/// The taker's margin (decision 108): a writer's order is taken only below its value at the volatility less this many
/// basis points of it, three quarters of what the log says.
pub const VALUE_HAIRCUT_BPS: i64 = 2_500;

/// The standard normal's distribution function, by the complementary error function's Chebyshev fit (fractional error
/// below 1.2e-7 everywhere).
pub fn norm_cdf(x: f64) -> f64 {
    let z = (-x / std::f64::consts::SQRT_2).abs();
    let t = 1.0 / (1.0 + 0.5 * z);
    let poly = -z * z - 1.265_512_23 + t * (1.000_023_68 + t * (0.374_091_96 + t * (0.096_784_18 + t * (-0.186_288_06 + t * (0.278_868_07 + t * (-1.135_203_98 + t * (1.488_515_87 + t * (-0.822_152_23 + t * 0.170_872_77))))))));
    let erfc = t * poly.exp();
    let c = if -x / std::f64::consts::SQRT_2 >= 0.0 { erfc } else { 2.0 - erfc };
    (0.5 * c).clamp(0.0, 1.0)
}

/// Black's value of a European option of one unit on a price with no drift and no rate (decision 107: settled in KAS at
/// the market's own price of KAS, nothing earns on either side): at the price `s`, the strike `k`, the volatility a year
/// `sigma` and `years` to the day. Never below its worth exercised, which it is where no time or volatility is left.
pub fn black(call: bool, s: f64, k: f64, sigma: f64, years: f64) -> f64 {
    let worth = if call { (s - k).max(0.0) } else { (k - s).max(0.0) };
    if !(s > 0.0 && k > 0.0 && sigma > 0.0 && years > 0.0) {
        return worth;
    }
    let v = sigma * years.sqrt();
    let d1 = ((s / k).ln() + v * v / 2.0) / v;
    let d2 = d1 - v;
    let c = if call { s * norm_cdf(d1) - k * norm_cdf(d2) } else { k * norm_cdf(-d2) - s * norm_cdf(-d1) };
    c.max(worth)
}

// ---------------------------------------------------------------- a leg

/// A leg as the option scripts read it (2.3): a futures leg (direction 1, side A long, or 2) or an option leg (direction
/// `code + 8 K`: 3 a call side A holds, 4 a call A wrote, 5 a put A holds, 6 a put A wrote; its day, its premium a unit
/// and its holder's line). Its market and committee together make the market R nets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leg {
    pub market: [u8; 32],
    pub committee: [u8; 32],
    pub scale: i64,
    /// n, the units.
    pub size: i64,
    pub dir: i64,
    /// Its entry: a futures leg's price; an option's K at the match, or the price it entered again at.
    pub entry: i64,
    /// D (an option's).
    pub day: i64,
    /// x, the premium a unit (an option's).
    pub premium: i64,
    /// The holder's line (an option's): `WORTHLESS` or `EXERCISED`.
    pub line: i64,
    /// The market's price limit, which the leg's bytes carry (84..93); 0 where a model's leg does not say it.
    pub price_max: i64,
}

impl Leg {
    /// A futures leg of `size` units at `entry`, side A long or short.
    pub fn futures(market: [u8; 32], committee: [u8; 32], scale: i64, size: i64, a_long: bool, entry: i64) -> Leg {
        Leg { market, committee, scale, size, dir: if a_long { LONG } else { SHORT }, entry, day: 0, premium: 0, line: WORTHLESS, price_max: 0 }
    }

    /// An option leg as a match writes it: the entry K, the line worthless.
    #[allow(clippy::too_many_arguments)]
    pub fn option(market: [u8; 32], committee: [u8; 32], scale: i64, size: i64, call: bool, a_holds: bool, strike: i64, day: i64, premium: i64) -> Leg {
        let code = match (call, a_holds) {
            (true, true) => 3,
            (true, false) => 4,
            (false, true) => 5,
            (false, false) => 6,
        };
        Leg { market, committee, scale, size, dir: code + 8 * strike, entry: strike, day, premium, line: WORTHLESS, price_max: 0 }
    }

    /// The same leg with its market's price limit (what its bytes carry).
    pub fn with_limit(self, price_max: i64) -> Leg {
        Leg { price_max, ..self }
    }

    /// The leg's bytes as the chain folds them (2.3): a futures leg's 111 (its market, committee, scale, price limit,
    /// units, direction and entry, each pushed), an option's 138 (then D, x and the line).
    pub fn bytes(&self) -> Vec<u8> {
        let p33 = |h: &[u8; 32]| [&[0x20][..], &h[..]].concat();
        let base = [p33(&self.market), p33(&self.committee), i9(self.scale), i9(self.price_max), i9(self.size), i9(self.dir), i9(self.entry)].concat();
        if self.is_option() {
            [base, i9(self.day), i9(self.premium), i9(self.line)].concat()
        } else {
            base
        }
    }

    /// The same leg on the line `line`.
    pub fn on_line(self, line: i64) -> Leg {
        Leg { line, ..self }
    }

    /// The option code, 3 to 6 (`KpfStmtAnswerRow`'s `oc`), or 0 for a futures leg.
    pub fn code(&self) -> i64 {
        let c = self.dir % 8;
        if self.dir >= 3 && (3..=6).contains(&c) {
            c
        } else {
            0
        }
    }

    pub fn is_option(&self) -> bool {
        self.code() != 0
    }

    /// K (an option's): its direction over 8.
    pub fn strike(&self) -> i64 {
        if self.is_option() {
            self.dir / 8
        } else {
            0
        }
    }

    pub fn is_call(&self) -> bool {
        matches!(self.code(), 3 | 4)
    }

    /// The side that holds the option (codes 3 and 5: A); the other wrote it.
    pub fn holder(&self) -> i64 {
        if self.code() % 2 == 1 {
            SIDE_A
        } else {
            SIDE_B
        }
    }

    /// Whether the option has ended at the statement's time `t0` (2.6, 1: t0 at or after D). A futures leg never does.
    pub fn ended(&self, t0: i64) -> bool {
        self.is_option() && t0 >= self.day
    }

    /// Its notional at `p`: `quoteAt(n, scale, p)`.
    pub fn worth(&self, p: i64) -> i128 {
        quote(self.size, self.scale, p)
    }

    /// What the option is worth exercised at `p` (`KpfStmtAnswerRow`'s `va`): its notional at p less at K for a call, the
    /// reverse for a put, nothing below nothing.
    pub fn exercised(&self, p: i64) -> i128 {
        let v = self.worth(p) - quote(self.size, self.scale, self.strike());
        if self.is_call() {
            v.max(0)
        } else {
            (-v).max(0)
        }
    }

    /// What the line `line` counts the held option at, at `p`: nothing (worthless), or a futures leg of its units entered
    /// at K, long for a call and short for a put (exercised).
    pub fn line_worth(&self, p: i64, line: i64) -> i128 {
        if line != EXERCISED {
            return 0;
        }
        let v = self.worth(p) - quote(self.size, self.scale, self.strike());
        if self.is_call() {
            v
        } else {
            -v
        }
    }

    /// N_s of the option (2.4): `(K + x) n` for a call, `K n` for a put, at the scale.
    pub fn series_notional(&self) -> i128 {
        quote(self.size, self.scale, if self.is_call() { self.strike() + self.premium } else { self.strike() })
    }

    /// What this leg gains `side` from `a` to `p` (2.6, 1): a futures leg its worth at p less at a, signed by its
    /// direction; an option `side` wrote minus its worth exercised at p less at a; an option `side` holds along `line`
    /// (nothing on the worthless line, a futures leg of its units on the exercised one).
    pub fn gain_to(&self, side: i64, a: i64, p: i64, line: i64) -> i128 {
        if !self.is_option() {
            let d = self.worth(p) - self.worth(a);
            if (self.dir == LONG) == (side == SIDE_A) {
                d
            } else {
                -d
            }
        } else if self.holder() == side {
            self.line_worth(p, line) - self.line_worth(a, line)
        } else {
            -(self.exercised(p) - self.exercised(a))
        }
    }

    /// What it truly moves for `side` from `a` to `p` by the ends' arithmetic: a held option at its worth exercised (what
    /// R must never fall short of, 2.6 "Why it is safe").
    pub fn true_gain_to(&self, side: i64, a: i64, p: i64) -> i128 {
        if self.is_option() && self.holder() == side {
            self.exercised(p) - self.exercised(a)
        } else {
            self.gain_to(side, a, p, WORTHLESS)
        }
    }

    fn group(&self) -> ([u8; 32], [u8; 32]) {
        (self.market, self.committee)
    }
}

// ---------------------------------------------------------------- the risk number

/// T (2.6, 5; review R1, L6): a position's own statement life, its max delay, its dispute period and the longer of that
/// period and `P_PRICE`. Within T of its day a held option counts on the worthless line.
pub fn statement_life(late: i64, dispute: i64) -> i64 {
    late + dispute + dispute.max(P_PRICE)
}

/// L and U (2.6) of the price `a` at the rate `rate`: `a (10,000 - r) / 10,000` rounded down and `a (10,000 + r) / 10,000`
/// rounded up.
pub fn bounds(a: i64, rate: i64) -> (i64, i64) {
    let (a, r, b) = (a as i128, rate as i128, BPS as i128);
    ((a * (b - r) / b) as i64, ((a * (b + r) + b - 1) / b) as i64)
}

/// The line a held option counts on at `t0` (2.6, 5): the worthless one within `life` of its day, else its leg's.
pub fn counted_line(l: &Leg, t0: i64, life: i64) -> i64 {
    if t0 + life >= l.day {
        WORTHLESS
    } else {
        l.line
    }
}

/// Why the rows' prices are refused (2.6, 6; review R1, M2), `None` where they stand: a price a leg, above nothing; one
/// price for every unended row of a market (its market and committee), and one for every ended row of a market and one
/// day; every pair compared. Else point 0 is WRONG.
pub fn price_refusal(legs: &[Leg], prices: &[i64], t0: i64) -> Option<&'static str> {
    if legs.len() != prices.len() {
        return Some("a price a leg");
    }
    if prices.iter().any(|p| *p <= 0) {
        return Some("a row's price is above nothing");
    }
    for i in 0..legs.len() {
        for j in i + 1..legs.len() {
            let (x, y) = (&legs[i], &legs[j]);
            if x.group() != y.group() || prices[i] == prices[j] {
                continue;
            }
            match (x.ended(t0), y.ended(t0)) {
                (false, false) => return Some("two prices of one market's unended rows: point 0 is WRONG (docs/DESIGN-OPTIONS.md 2.6, 6)"),
                (true, true) if x.day == y.day => return Some("two prices of one market's ended rows of one day: point 0 is WRONG (docs/DESIGN-OPTIONS.md 2.6, 6)"),
                _ => {}
            }
        }
    }
    None
}

/// A side's risk number (2.6): the sum over the markets of R_s(M), and the lines' part. R is their sum.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Risk {
    /// The sum over the markets of R_s(M), the greater of nothing and the losses at L and at U.
    pub markets: i64,
    /// The lines' part (2.6, 3), before what the pot cannot pay the side is taken off it.
    pub lines: i64,
}

impl Risk {
    pub fn total(&self) -> i64 {
        self.markets + self.lines
    }
}

/// The ranges of legs next to each other of one market: each is a group R counts (2.6, 6: legs of one market that are
/// not next to each other are counted apart).
pub fn groups(legs: &[Leg]) -> Vec<std::ops::Range<usize>> {
    let mut v = vec![];
    let mut i = 0;
    while i < legs.len() {
        let mut j = i + 1;
        while j < legs.len() && legs[j].group() == legs[i].group() {
            j += 1;
        }
        v.push(i..j);
        i = j;
    }
    v
}

/// Of one group of legs: the loss at L and the loss at U (minus each sum of 2.6, 1, each a sompi a leg against `side`),
/// the lines' part, and how many legs are unended (`None` where none is: the group asks nothing).
fn group_sums(side: i64, legs: &[Leg], prices: &[i64], t0: i64, life: i64, rate: i64, r: std::ops::Range<usize>) -> Option<(i128, i128, i128)> {
    let open: Vec<usize> = r.filter(|k| !legs[*k].ended(t0)).collect();
    let a = prices[*open.first()?];
    let (lo, hi) = bounds(a, rate);
    let (mut gl, mut gu, mut lines) = (0i128, 0i128, 0i128);
    for k in &open {
        let l = &legs[*k];
        let held = l.is_option() && l.holder() == side;
        let line = if held { counted_line(l, t0, life) } else { l.line };
        gl += l.gain_to(side, a, lo, line);
        gu += l.gain_to(side, a, hi, line);
        if held {
            lines += l.exercised(a) - l.line_worth(a, line);
        }
    }
    let n = open.len() as i128;
    Some((n - gl, n - gu, lines))
}

/// R of `side` (2.6) at the rows' prices `prices` (one a leg) of a statement of `t0`, at the rate `rate`, a held option
/// within `life` of its day on the worthless line. Refused where the prices break the one-price rules.
pub fn risk(side: i64, legs: &[Leg], prices: &[i64], t0: i64, life: i64, rate: i64) -> Result<Risk> {
    if let Some(why) = price_refusal(legs, prices, t0) {
        return no(why);
    }
    if !(0..=BPS).contains(&rate) || (side != SIDE_A && side != SIDE_B) {
        return no("a rate of 0 to 10,000 basis points, and side A or B");
    }
    let (mut markets, mut lines) = (0i128, 0i128);
    for r in groups(legs) {
        if let Some((ll, lu, part)) = group_sums(side, legs, prices, t0, life, rate, r) {
            markets += ll.max(lu).max(0);
            lines += part;
        }
    }
    Ok(Risk { markets: small(markets)?, lines: small(lines)? })
}

// ---------------------------------------------------------------- a position of the 183 form with an option leg

/// The terms R and the bond read: the maintenance, the tolerance, the liquidation fee, the max delay, the dispute
/// period and the bond rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Terms {
    pub mmr_bps: i64,
    pub g_bps: i64,
    pub liq_fee_bps: i64,
    pub late_daa: i64,
    pub dispute_period: i64,
    pub bond_bps: i64,
}

impl Terms {
    /// The reference terms of `docs/ECONOMICS-AS-BUILT.md`: maintenance 500 bp, tolerance 50, liquidation fee 50, max
    /// delay 100 DAA, dispute period 600, bond rate 1,000.
    pub const REFERENCE: Terms = Terms { mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, late_daa: 100, dispute_period: 600, bond_bps: 1_000 };

    pub fn of(t: &BilateralTerms) -> Terms {
        Terms { mmr_bps: t.t.mmr_bps, g_bps: t.t.g_bps, liq_fee_bps: t.t.liq_fee_bps, late_daa: t.t.late_daa, dispute_period: t.dispute_period, bond_bps: t.bond_bps }
    }

    /// A liquidation's rate: the maintenance less the tolerance.
    pub fn liq_rate(&self) -> i64 {
        (self.mmr_bps - self.g_bps).max(0)
    }

    /// A close's line, a withdrawal's floor and a step's restore: the maintenance and the tolerance, as built.
    pub fn line_rate(&self) -> i64 {
        self.mmr_bps + self.g_bps
    }

    /// T (`statement_life`).
    pub fn life(&self) -> i64 {
        statement_life(self.late_daa, self.dispute_period)
    }
}

/// A position of the 183 form with option legs (2.5): its legs, both margins, the counter margins (A's ask at 121, what B
/// keeps; B's at 130, what A keeps) and the bond's base in its fixed part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Position {
    pub t: Terms,
    pub legs: Vec<Leg>,
    pub a_margin: i64,
    pub b_margin: i64,
    pub a_ask: i64,
    pub b_ask: i64,
    pub base: i64,
}

impl Position {
    pub fn pot(&self) -> i64 {
        self.a_margin + self.b_margin
    }

    /// A's gain by the rows (`KpfStmtAnswerRow`'s first sum): a futures leg's worth at its row's price less at its entry,
    /// signed by its direction; an option's worth exercised at its row's price less at its entry, A's where A holds it,
    /// against A where A wrote it (an ended option at its day's price: its payoff).
    pub fn gain(&self, prices: &[i64]) -> i128 {
        self.legs
            .iter()
            .zip(prices)
            .map(|(l, p)| {
                if l.is_option() {
                    let d = l.exercised(*p) - l.exercised(l.entry);
                    if l.holder() == SIDE_A {
                        d
                    } else {
                        -d
                    }
                } else {
                    let d = l.worth(*p) - l.worth(l.entry);
                    if l.dir == LONG {
                        d
                    } else {
                        -d
                    }
                }
            })
            .sum()
    }

    /// What `side` is due by the rows: `clamp(A's margin + A's gain, 0, pot)` for A, the rest for B.
    pub fn due(&self, side: i64, prices: &[i64]) -> i64 {
        let pot = self.pot() as i128;
        let a = (self.a_margin as i128 + self.gain(prices)).clamp(0, pot);
        (if side == SIDE_A { a } else { pot - a }) as i64
    }

    /// What the pot (where `side` is A) or A's margin (where it is B) cannot pay `side` (`line_at`'s `unpaid`, as built).
    pub fn unpaid(&self, side: i64, prices: &[i64]) -> i128 {
        let raw = self.a_margin as i128 + self.gain(prices);
        if side == SIDE_A {
            raw - self.pot() as i128
        } else {
            -raw
        }
    }

    /// Each side's notional by the unended rows (`KpfStmtAnswerRow`'s second and third sums): a futures leg's worth to
    /// both, a written option's to its writer alone; an ended row adds nothing.
    pub fn notionals(&self, prices: &[i64], t0: i64) -> (i64, i64) {
        let (mut wa, mut wb) = (0i128, 0i128);
        for (l, p) in self.legs.iter().zip(prices) {
            if l.ended(t0) {
                continue;
            }
            let w = l.worth(*p);
            if !l.is_option() || l.holder() == SIDE_B {
                wa += w;
            }
            if !l.is_option() || l.holder() == SIDE_A {
                wb += w;
            }
        }
        (wa.min(i64::MAX as i128) as i64, wb.min(i64::MAX as i128) as i64)
    }

    /// What `side` keeps whole by the built rule: the worth exercised of every unended option it holds.
    pub fn kept_whole(&self, side: i64, prices: &[i64], t0: i64) -> i64 {
        self.legs.iter().zip(prices).filter(|(l, _)| l.is_option() && l.holder() == side && !l.ended(t0)).map(|(l, p)| l.exercised(*p)).sum::<i128>() as i64
    }

    /// The built gross rule at `rate` (what the 2.6 table calls gross): the rate of the side's notional, rounded up,
    /// and what it keeps whole.
    pub fn gross(&self, side: i64, prices: &[i64], t0: i64, rate: i64) -> i64 {
        let (wa, wb) = self.notionals(prices, t0);
        rate_up(if side == SIDE_A { wa } else { wb }, rate) + self.kept_whole(side, prices, t0)
    }

    /// R of `side` at `rate` (`risk`, T of the position's own periods).
    pub fn risk(&self, side: i64, prices: &[i64], t0: i64, rate: i64) -> Result<Risk> {
        risk(side, &self.legs, prices, t0, self.t.life(), rate)
    }

    /// The line of `side` at `rate` where the pot cannot pay it `unpaid`: R, its lines' part less that and not below
    /// nothing, as built.
    pub fn line_with(&self, side: i64, prices: &[i64], t0: i64, rate: i64, unpaid: i128) -> Result<i64> {
        let r = self.risk(side, prices, t0, rate)?;
        small(r.markets as i128 + (r.lines as i128 - unpaid.max(0)).max(0))
    }

    /// The line of `side` at `rate`.
    pub fn line(&self, side: i64, prices: &[i64], t0: i64, rate: i64) -> Result<i64> {
        self.line_with(side, prices, t0, rate, self.unpaid(side, prices))
    }

    /// Whether `side` is liquidated: its due below its line at the liquidation's rate (2.6, 4).
    pub fn liquidated(&self, side: i64, prices: &[i64], t0: i64) -> Result<bool> {
        Ok(self.due(side, prices) < self.line(side, prices, t0, self.t.liq_rate())?)
    }

    /// Whether `side` is below its line at the line's rate (a close's line).
    pub fn below_line(&self, side: i64, prices: &[i64], t0: i64) -> Result<bool> {
        Ok(self.due(side, prices) < self.line(side, prices, t0, self.t.line_rate())?)
    }

    /// W_s (2.6, 4; review R2, N1): the maintenance's rate of N_s, rounded up, summed over the unended options `side`
    /// wrote.
    pub fn written(&self, side: i64, t0: i64) -> i64 {
        self.legs.iter().filter(|l| l.is_option() && l.holder() != side && !l.ended(t0)).map(|l| rate_up(l.series_notional().min(i64::MAX as i128) as i64, self.t.mmr_bps)).sum()
    }

    /// The counter margin asked of `side`: B's ask (130) of A, A's (121) of B.
    pub fn ask_of(&self, side: i64) -> i64 {
        if side == SIDE_A {
            self.b_ask
        } else {
            self.a_ask
        }
    }

    /// A withdrawal's floor of `side` (2.6, 4): the greatest of its line at the line's rate, W_s and the counter margin
    /// asked of it, no more than its due.
    pub fn floor(&self, side: i64, prices: &[i64], t0: i64) -> Result<i64> {
        let r = self.line(side, prices, t0, self.t.line_rate())?;
        Ok(self.due(side, prices).min(r.max(self.written(side, t0)).max(self.ask_of(side))))
    }

    /// The most `side` withdraws: its due less its floor.
    pub fn take_max(&self, side: i64, prices: &[i64], t0: i64) -> Result<i64> {
        Ok(self.due(side, prices) - self.floor(side, prices, t0)?)
    }

    /// The position with `u` units cut off leg `k` (from 0).
    pub fn cut(&self, k: usize, u: i64) -> Position {
        let mut p = self.clone();
        p.legs[k].size -= u;
        p
    }

    /// Whether leg `k` may be cut by a step at `t0` (2.7): it has two units or more, and is a futures leg or an option
    /// before its day.
    pub fn steppable(&self, k: usize, t0: i64) -> bool {
        self.legs.get(k).is_some_and(|l| l.size >= 2 && !l.ended(t0))
    }

    /// The piece of a cut of `u` units of leg `k`: its notional at its row's price, rounded down.
    pub fn piece(&self, k: usize, u: i64, prices: &[i64]) -> i64 {
        quote(u, self.legs[k].scale, prices[k]).min(i64::MAX as i128) as i64
    }

    /// A step's fee (2.7, as built): its liquidation rate of the piece, rounded down, 0.0196 KAS at the least and the
    /// whole's fee (on the greater gross notional) at the most.
    pub fn fee(&self, k: usize, u: i64, prices: &[i64], t0: i64) -> i64 {
        let (wa, wb) = self.notionals(prices, t0);
        step_fee(self.piece(k, u, prices), wa.max(wb), self.t.liq_fee_bps, STEP_FEE_MIN)
    }

    /// Whether a step of `u` units of leg `k` restores `side` (2.7): its due less the fee at or above its line after the
    /// cut at the step's rate, what the pot cannot pay it counted as before the cut (as built).
    pub fn restores(&self, side: i64, k: usize, u: i64, prices: &[i64], t0: i64) -> Result<bool> {
        if !self.steppable(k, t0) || u < 1 || u >= self.legs[k].size {
            return Ok(false);
        }
        let due = self.due(side, prices) as i128;
        let fee = self.fee(k, u, prices, t0) as i128;
        let after = self.cut(k, u).line_with(side, prices, t0, self.t.line_rate(), self.unpaid(side, prices))?;
        Ok(due - fee >= after as i128)
    }

    /// The cuts of leg `k` the companion tries (2.7; review R1, M1): the least (1), the deepest (n - 1), and the cuts
    /// either side of each corner in u of what a step compares: where the group's losses at L and at U are equal, where
    /// either is nothing, where the lines' part meets what the pot cannot pay, where the fee meets its least or the
    /// whole's. Each corner is found on the line through the cut of none and the cut of all (the function is affine
    /// between corners, to the floors).
    pub fn candidates(&self, side: i64, k: usize, prices: &[i64], t0: i64) -> Result<Vec<i64>> {
        let n = self.legs[k].size;
        let mut v = vec![1, n - 1];
        let rate = self.t.line_rate();
        let life = self.t.life();
        let r = groups(&self.legs).into_iter().find(|r| r.contains(&k)).expect("a group holds every leg");
        let at = |p: &Position| group_sums(side, &p.legs, prices, t0, life, rate, r.clone()).unwrap_or((0, 0, 0));
        let (l0, u0, e0) = at(self);
        let (ln, un, en) = at(&self.cut(k, n));
        let unpaid = self.unpaid(side, prices).max(0);
        let (n128, a, sc) = (n as i128, prices[k] as i128, self.legs[k].scale.max(1) as i128);
        let (wa, wb) = self.notionals(prices, t0);
        let liq = self.t.liq_fee_bps as i128;
        let mut corner = |num: i128, den: i128| {
            if den == 0 {
                return;
            }
            let (num, den) = if den < 0 { (-num, -den) } else { (num, den) };
            for c in [num.div_euclid(den), num.div_euclid(den) + if num.rem_euclid(den) == 0 { 0 } else { 1 }] {
                if c >= 1 && c < n128 {
                    v.push(c as i64);
                }
            }
        };
        // (The losses equal, either nothing, along u from the cut of none to the cut of all.)
        corner(n128 * (l0 - u0), (l0 - u0) - (ln - un));
        corner(n128 * l0, l0 - ln);
        corner(n128 * u0, u0 - un);
        // (The lines' part at what the pot cannot pay.)
        corner(n128 * (e0 - unpaid), e0 - en);
        // (The fee at its least, and at the whole's: the piece u a / sc.)
        if liq > 0 && a > 0 {
            corner(STEP_FEE_MIN as i128 * BPS as i128 * sc, liq * a);
        }
        if a > 0 {
            corner(wa.max(wb) as i128 * sc, a);
        }
        v.retain(|u| *u >= 1 && *u < n);
        v.sort();
        v.dedup();
        Ok(v)
    }

    /// The companion's search (2.7; review R1, M1): every candidate cut of every leg that may be cut, each tested whole;
    /// those that restore `side`, as (leg from 0, units).
    pub fn restoring_cuts(&self, side: i64, prices: &[i64], t0: i64) -> Result<Vec<(usize, i64)>> {
        let mut found = vec![];
        for k in 0..self.legs.len() {
            if !self.steppable(k, t0) {
                continue;
            }
            for u in self.candidates(side, k, prices, t0)? {
                if self.restores(side, k, u, prices, t0)? {
                    found.push((k, u));
                }
            }
        }
        Ok(found)
    }

    /// Whether a whole liquidation of `side` is WRONG: some step of some leg restores it (2.7; review R1, M1).
    pub fn whole_refused(&self, side: i64, prices: &[i64], t0: i64) -> Result<bool> {
        Ok(!self.restoring_cuts(side, prices, t0)?.is_empty())
    }

    /// The least cut of leg `k` that restores `side` (2.7, "A step's least"): below the least candidate that restores,
    /// where the cuts that restore run up to it, the first that does. `None` where no candidate restores.
    pub fn least_step(&self, side: i64, k: usize, prices: &[i64], t0: i64) -> Result<Option<i64>> {
        if !self.steppable(k, t0) {
            return Ok(None);
        }
        let mut first = None;
        for u in self.candidates(side, k, prices, t0)? {
            if self.restores(side, k, u, prices, t0)? {
                first = Some(u);
                break;
            }
        }
        let Some(c) = first else { return Ok(None) };
        let (mut lo, mut hi) = (1, c);
        while lo < hi {
            let m = lo + (hi - lo) / 2;
            if self.restores(side, k, m, prices, t0)? {
                hi = m;
            } else {
                lo = m + 1;
            }
        }
        Ok(Some(lo))
    }

    /// What a step of `u` units of leg `k` of the side `stepped` pays its stater (2.7; review R1, L5): the stater's margin
    /// on the cut, `m - cut_scaled(m, N, w)` with N the greater of the two notionals, no more than the position keeps above
    /// a note's least after the fee, and no more than the stater's due less its own line after the cut (at the step's
    /// rate), not below nothing; where that and the fee are together below a payment, minus the fee (the fee goes into
    /// the stater's margin), as built.
    pub fn stater_paid(&self, stepped: i64, k: usize, u: i64, prices: &[i64], t0: i64) -> Result<i64> {
        let stater = 3 - stepped;
        let fee = self.fee(k, u, prices, t0);
        let gain = self.gain(prices);
        let m = small(if stater == SIDE_A { self.a_margin as i128 + gain } else { self.b_margin as i128 - gain })?.max(0);
        let (wa, wb) = self.notionals(prices, t0);
        let (n, w) = (wa.max(wb), self.piece(k, u, prices));
        let share = if n <= 0 || w <= 0 {
            0
        } else if w >= n {
            m
        } else {
            m - cut_scaled(m, n, w)
        };
        let after = self.cut(k, u).line_with(stater, prices, t0, self.t.line_rate(), self.unpaid(stater, prices))?;
        let surplus = (self.due(stater, prices) - after).max(0);
        let f = share.min(self.pot() - fee - NOTE_MIN).min(surplus);
        Ok(if f + fee < PAY_MIN { -fee } else { f })
    }

    /// The bond of a statement by `stater` on this position, and of its dispute (2.4, 5; S1): twice the greatest of the
    /// base, the lesser margin and the counter margin asked of the stater, at the bond rate, 0.2 KAS at the least.
    pub fn bond(&self, stater: i64) -> Option<i64> {
        bilateral_bond_of(self.a_margin, self.b_margin, self.ask_of(stater).max(self.base), self.t.bond_bps)
    }
}

/// The bond's base a match writes (2.4, 5; review R1, M3): the lesser of the writer's margin after the premium and the
/// holder's `marginCap` of N_s (no lower than the maintenance's rate), rounded up as a counter margin is.
pub fn bond_base(writer_margin: i64, n_s: i64, cap_bps: i64, mmr_bps: i64) -> i64 {
    writer_margin.min(rate_up(n_s, cap_bps.max(mmr_bps)))
}

/// The least share a writer brings before the premium (2.4, 3; review R1, L4): the counter margin the holder's order asks
/// of N_s, the maintenance's rate of it where it asks 0, rounded up.
pub fn writer_least(n_s: i64, ask_bps: i64, mmr_bps: i64) -> i64 {
    counter_margin(n_s, ask_bps, mmr_bps)
}

// ---------------------------------------------------------------- an option position on chain, and the match

/// A position of the 183 form with option legs as the chain holds it (2.3 to 2.5): the moving part of 183 bytes as any
/// position of both margins (`x`, its futures legs unused), its legs of 111 or 138 bytes, and the bond's base in its
/// fixed part, `blake2b(push8(38) + push8(base) + terms(90) + push(root))`.
///
/// On the 249 form, one side behind its reserve (no margin in the position, which holds one least for it): the holder,
/// side A, behind `sid_a` and the writer, side B, in the position (step O3a, 4.2), or the writer behind `sid_b` and the
/// holder in the position (step O3b, 4.3); the moving part the 183 bytes and `push(sid_a)` and `push(sid_b)`. Both are 32
/// zero bytes on the 183 form, and never both other than that.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionBilateral {
    pub x: crate::bilateral::Bilateral,
    pub legs: Vec<Leg>,
    pub base: i64,
    pub sid_a: [u8; 32],
    pub sid_b: [u8; 32],
}

impl OptionBilateral {
    /// Whether a side is behind its reserve: the 249 form (steps O3a and O3b).
    pub fn behind(&self) -> bool {
        self.sid_a != [0; 32] || self.sid_b != [0; 32]
    }

    /// Whether the holder, side A, is behind its reserve (step O3a: the cell a).
    pub fn holder_behind(&self) -> bool {
        self.sid_a != [0; 32]
    }

    /// Whether the writer, side B, is behind its reserve (step O3b: the cell b).
    pub fn writer_behind(&self) -> bool {
        self.sid_b != [0; 32]
    }

    /// What its output holds at the least: the margins, and one least for a side behind (`either::BEHIND_LEAST`).
    pub fn holds(&self) -> i64 {
        self.x.pot() + if self.behind() { crate::either::BEHIND_LEAST } else { 0 }
    }

    /// The root of the legs' chain: `g_0` 32 zero bytes, `g_i = blake2b(g_(i-1) + leg_i)`.
    pub fn legs_root(&self) -> [u8; 32] {
        self.legs.iter().fold([0u8; 32], |g, l| blake2b(&[&g[..], &l.bytes()].concat()))
    }

    /// The marked fixed part (2.5).
    pub fn fixed_hash(&self) -> [u8; 32] {
        blake2b(&self.fixed_shown())
    }

    /// What the fixed part is the hash of, 141 bytes: a close by both on the 249 form shows it.
    pub fn fixed_shown(&self) -> Vec<u8> {
        [i9(OPTION_MARK), i9(self.base), self.x.terms(), [&[0x20][..], &self.legs_root()[..]].concat()].concat()
    }

    /// The state's hash: the push of the fixed part and the moving part (183 bytes, or 249 with the holder behind).
    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[&[0x20][..], &self.fixed_hash()[..], &self.moving()].concat())
    }

    /// The position as the model of R reads it (2.6).
    pub fn position(&self) -> Position {
        let t = Terms { mmr_bps: self.x.t.mmr_bps, g_bps: self.x.t.g_bps, liq_fee_bps: self.x.t.liq_fee_bps, late_daa: self.x.t.late_daa, dispute_period: self.x.dispute_period, bond_bps: self.x.bond_bps };
        Position { t, legs: self.legs.clone(), a_margin: self.x.a_margin, b_margin: self.x.b_margin, a_ask: self.x.a_counter_margin, b_ask: self.x.b_counter_margin, base: self.base }
    }
}

/// A match of two orders of a series' book (`KpfOrderMatchOption`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionMatched {
    pub position: OptionBilateral,
    /// The premium moved from A's share into B's margin.
    pub premium: i64,
    /// The two tips' shares: whoever sends the match has them.
    pub tips: i64,
    pub long: crate::bilateral::BilateralRest,
    pub short: crate::bilateral::BilateralRest,
}

/// `KpfOrderMatchOption` (2.4): a long order holding `long_value` (the holder, A) and a short one holding `short_value`
/// (the writer, B) of the series `s`, whose outputs landed at `landed`, matched for `n` units at the premium `x` a unit,
/// the resting order's limit. Refuses what the script refuses: a fee on either order, D not a day of its market's hour or
/// not after both orders' first landings, K or x out of their bounds, a limit above 10^14, a share of A short of the
/// premium, B's share before it short of A's ask (the maintenance's rate where A asks nothing), an ask above what the
/// other side's cap accepts. The counter margins: each side's order's of N_s, nothing where it asks nothing; the base:
/// the lesser of B's margin after the premium and A's cap of N_s, the maintenance's rate at the least.
#[allow(clippy::too_many_arguments)]
pub fn option_match(s: &Series, long: &crate::bilateral::BilateralOrder, long_value: i64, short: &crate::bilateral::BilateralOrder, short_value: i64, n: i64, x: i64, landed: [i64; 2]) -> Result<OptionMatched> {
    use crate::bilateral::{first_landing, match_price, match_stamp, side_birth, Bilateral, BilateralOrder, BilateralRest, MARK, NOTE_MIN};
    s.check()?;
    let h = s.hash();
    if long.tpl != h || short.tpl != h {
        return no("the two orders are not of this series' book");
    }
    if long.check().is_err() || short.check().is_err() || long.side_way() != LONG || short.side_way() != SHORT {
        return no("a match takes a buying order (the holder's) and a selling one (the writer's)");
    }
    if long.owner == short.owner {
        return no("the two orders are one key's");
    }
    if long.fee != 0 || short.fee != 0 {
        return no("an order of a series has no fee (docs/DESIGN-OPTIONS.md 2.5): an option's price is its premium, paid once");
    }
    if n <= 0 || n > long.left || n > short.left {
        return no("the units matched are above zero and within what both orders have left");
    }
    for o in [long, short] {
        if n < o.min_fill && n != o.left {
            return no(format!("an order takes at least {} units a match, or all {} it has left", o.min_fill, o.left));
        }
    }
    let first = [first_landing(long.first, landed[0]), first_landing(short.first, landed[1])];
    if s.day <= first[0] || s.day <= first[1] {
        return no(format!("the day DAA {} is not after both orders' first landings ({} and {}): an order placed after its day is refused", s.day, first[0], first[1]));
    }
    let at = match_price(long.price, short.price, first);
    if x != at || x > long.price || x < short.price {
        return no(format!("the premium a unit is the resting order's limit, {at} sompi"));
    }
    if x > s.premium_bound() {
        return no(format!("a {}'s premium a unit is at most {} sompi (docs/DESIGN-OPTIONS.md 2.4, 6)", if s.is_call() { "call" } else { "put" }, s.premium_bound()));
    }
    s.terms.script_check()?;
    if !s.terms.leg_ok(n) {
        return no("the leg is beyond what is computed at its market's limit");
    }
    let mmr = s.terms.t.mmr_bps;
    let birth = [side_birth(&long.seed, landed[0]), side_birth(&short.seed, landed[1])];
    let (am, lf, lrest) = long.filled(long_value, n)?;
    let (bm, sf, srest) = short.filled(short_value, n)?;
    let rest = |r: BilateralRest, first: i64, seed: [u8; 8]| match r {
        BilateralRest::Order(o, v) => BilateralRest::Order(BilateralOrder { first, seed, ..o }, v),
        r => r,
    };
    let (lrest, srest) = (rest(lrest, first[0], birth[0]), rest(srest, first[1], birth[1]));
    if bm <= 0 || am + bm < NOTE_MIN {
        return no("the writer brings margin, and the two bring a note's least or more");
    }
    let premium = small(s.premium(n, x))?;
    if premium <= 0 || am < premium {
        return no(format!("the holder's share, {am} sompi, does not hold the premium of {premium} sompi: the match is refused, not clamped"));
    }
    let ns = small(s.notional(n, x))?;
    let up = |r: i64| crate::bilateral::rate_up(ns, r.max(mmr));
    if bm < up(long.counter_margin) {
        return no(format!("the writer's share before the premium, {bm} sompi, is below what the holder asks of N_s, {} sompi", up(long.counter_margin)));
    }
    if long.counter_margin > 0 && long.counter_margin.max(mmr) > short.margin_cap.max(mmr) {
        return no("the holder asks more counter margin than the writer's cap accepts");
    }
    if short.counter_margin > 0 && short.counter_margin.max(mmr) > long.margin_cap.max(mmr) {
        return no("the writer asks more counter margin than the holder's cap accepts");
    }
    let ca = if long.counter_margin > 0 { up(long.counter_margin) } else { 0 };
    let cb = if short.counter_margin > 0 { up(short.counter_margin) } else { 0 };
    let base = bond_base(bm + premium, ns, long.margin_cap, mmr);
    let x183 = Bilateral {
        t: s.terms.t,
        legs: vec![],
        a_key: long.owner,
        b_key: short.owner,
        a_margin: am - premium,
        b_margin: bm + premium,
        cooldown: 0,
        dispute_period: s.terms.dispute_period,
        bond_bps: s.terms.bond_bps,
        a_counter_margin: ca,
        b_counter_margin: cb,
        birth,
        count: 1 + if long.marked() && short.marked() { MARK } else { 0 },
        a_cooldown: 0,
        b_cooldown: 0,
        fees: vec![],
    }
    .stamped(match_stamp(landed[0].max(0) as u64, landed[1].max(0) as u64));
    Ok(OptionMatched { position: OptionBilateral { x: x183, legs: vec![s.leg(n, x)], base, sid_a: [0; 32], sid_b: [0; 32] }, premium, tips: lf + sf, long: lrest, short: srest })
}