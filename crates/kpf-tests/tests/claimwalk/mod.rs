//! Review 12 fix: the claim walk (docs/DESIGN-ORACLE-IMPL.md 30.1, 30.2), a module of `econ_walk_tests.rs`.
//!
//! The economic walk contests every false claim at once with one stake that is never used up, never contests a true
//! claim, resolves every claim inside its own step and probes E-exit on a forged clock (REVIEW-12, "what the walk cannot
//! see"). This walk is the other half: the testnet market (W 2 minutes, quiet 60 s, 12-hour rounds, 7-day stake age),
//! gold-like pairs, steps of one to six hours, and
//!
//! * watchers that are absent with a seeded probability (each party watches its own pairs; a watching service now and
//!   then), each holding a few judge stakes that a contest really uses up (the receipt, the pool, the stake back as a
//!   fresh UTXO at the settle);
//! * false closes quoted at the extreme (the price that pays the closer the whole range) and near the feed, false
//!   liquidations, true closes and true liquidations;
//! * true claims falsely contested by the party they bind, in time or late, defended or not by the claimant's own aged
//!   stakes; disputes that stay open across other steps and across a pair's expiry;
//! * self-contained scenarios for the shapes a random walk rarely meets: a loser's false close racing its due
//!   liquidation (R12-F4), a false close in the last round before an unrenewed expiry (R12-F5), repeated false closes
//!   against one victim until its aged stakes run out (R12-F6), a void liquidation (R12-F8);
//! * the exit probe at the pair's real age, raced by the counterparty's amend at the same DAA (R12-F3).
//!
//! Invariants (30.1): E-liar (every claim's take at most kappa times its stake at risk, over the feed's whole range; the
//! liars' realized net per claim type not positive), E-false-contest (a false contest's gain if undefended at most kappa
//! times its loss if defended), E-delay (a delay a pending claim buys is priced at least at the value it protects; no
//! entry of the counterparty delays a party's close; a late contest delays nothing; a void claim is not free), E-stake
//! (what a victim loses because its aged stakes ran out is at most what the attackers paid it), E-exit at the real age.
//! The walk detects the contest bar of 30.3 by probing it once, so it runs on the templates before the fix too (30.2).

use super::*;
use kpf_protocol::judge::Js;

/// The stated kappa of the testnet default (30.1): a claim may move at most kappa times what its claimant loses when it
/// is refuted, so lying loses on average whenever the contest probability exceeds kappa / (1 + kappa) = 50 %.
pub const KAPPA: f64 = 1.0;
const CW_PARTIES: [u8; 8] = [41, 42, 45, 46, 47, 48, 49, 50];
const CW_SERVICE: u8 = 70;
/// The scenario keys: an attacker and its victim.
const CW_ATT: u8 = 51;
const CW_VIC: u8 = 52;

/// The gold-like feed: sompi per ounce, a seeded path at 80 % a year, a jump of up to 3 % now and then.
struct GFeed {
    path: Vec<(u64, i64)>,
}

impl GFeed {
    fn at(&self, d: u64) -> i64 {
        let i = self.path.partition_point(|(t, _)| *t <= d);
        self.path[i.saturating_sub(1)].1
    }
    fn tick(&mut self, rng: &mut Rng, now: u64, dt: u64) {
        let last = self.path.last().unwrap().1 as f64;
        let s = 0.8 * ((dt as f64 / 10.0) / 31_557_600.0).sqrt();
        let u = rng.below(2_000_001) as f64 / 1_000_000.0 - 1.0;
        let mut f = last * (1.0 + 1.732 * s * u);
        if rng.chance(3) {
            f *= 1.0 + (rng.below(601) as f64 - 300.0) / 10_000.0;
        }
        self.path.push((now, (f as i64).clamp(4_000_000_000_000, 16_000_000_000_000)));
    }
}

fn within_g(p: i64, f: i64, g: i64) -> bool {
    let (p, f, g) = (p as i128, f as i128, g as i128);
    f * 10_000 >= p * (10_000 - g) && f * 10_000 <= p * (10_000 + g)
}

#[derive(Clone)]
struct CPair {
    lp: LPair,
    lseed: u8,
    sseed: u8,
    renewing: bool,
}

/// One claim and what it is worth: its kind, whether it is true at the feed, its claimant and the party it binds, its
/// take at the feed (what the bound party loses if it stands), its take over the feed's whole range, its stake at risk
/// (what the claimant loses if it is refuted), P, and the claimant's own value at the feed (what a delay can protect).
#[derive(Clone, Debug)]
struct CInfo {
    what: &'static str,
    truth: bool,
    claimant: u8,
    victim: u8,
    take: i64,
    take_max: i64,
    risk: i64,
    p: u64,
    resid: i64,
}

struct CDisp {
    cw: LPend,
    ld: LStake,
    rec: Vec<(LStake, u8)>,
    info: CInfo,
    cp: CPair,
    grief: bool,
    answered: bool,
    husk: bool,
}

#[derive(Default)]
pub struct CBooks {
    pub steps: BTreeMap<&'static str, usize>,
    pub checks: BTreeMap<&'static str, usize>,
    /// Per claim type: count, the largest take over the feed's range / stake at risk, the largest take at the feed /
    /// stake at risk.
    pub ratio: BTreeMap<&'static str, (usize, f64, f64)>,
    /// Per claim type of a false claim: made, stood, refuted, taken (sompi), bonds lost (sompi).
    pub liar: BTreeMap<&'static str, (usize, usize, usize, i64, i64)>,
    pub metrics: BTreeMap<&'static str, (usize, i64, i64)>,
}

struct CWalk {
    rng: Rng,
    seed: u64,
    step: usize,
    now: u64,
    m: OMarket,
    feed: GFeed,
    pairs: Vec<CPair>,
    disputes: Vec<CDisp>,
    stakes: BTreeMap<u8, Vec<LStake>>,
    slot: LSlot,
    next: u32,
    presence: u64,
    service: u64,
    defend: u64,
    books: CBooks,
    /// Per victim (E-stake): what it lost because its aged stakes ran out, what the attackers paid it.
    victims: BTreeMap<u8, (i64, i64)>,
    violations: Vec<(u64, usize, &'static str, String)>,
    /// The templates refuse a contest whose opening stake does not outweigh the claim's bond (the rule of 30.3).
    bar_rule: bool,
}

/// A party's own close with the pair input's sequence `seq` (a node accepts at most the UTXO's real age).
pub fn cw_close(lp: &LPair, side: i64, p: i64, t0: i64, lock: u64, closer: &Keypair, seq: u64) -> (T, OPending) {
    let k = kit();
    let n = lp.s.size;
    let (w, fb) = lp.s.pending_of(k, n, CLOSE, side, p, t0).expect("a close the model accepts");
    let w = w.made_by(&lp.op);
    let args = vec![iv(n), iv(CLOSE), iv(side), iv(p), iv(t0), iv(1), Arg::Sig(*closer), iv(fb), iv(0), bv(&k.pending.prefix), bv(&k.pending.suffix)];
    let fv: i64 = 1_000_000_000_000_000;
    let fop = TransactionOutpoint { transaction_id: lp.op.transaction_id, index: 0x0c00_0000 + lp.op.index };
    let ins = vec![pair_in(lp, "propose", args), key_in(fop, fv as u64, 0, closer)];
    let pv = lp.s.pending_value(lp.value, &w);
    let mut outs = vec![out(pv as u64, pend_spk(&w), None), out((fv - (pv - lp.value as i64) - 10_000) as u64, p2pk_spk(closer), None)];
    place(&mut outs, 0, 0, lp.op, lp.id.unwrap(), Lineage::Fresh);
    (build_ext(&ins, outs, lock, &[seq, 0]), w)
}

/// The finalize of a contested part whose contest landed after the window, at once, leaving a husk of the contested
/// state (0.02 KAS) for its dispute to resolve against (the rule of 30.3; refused by templates without it). Out 0 the
/// long (a close) or the underwriter, 1 the husk (a close) or the forfeited or restored part, then the husk, change, and
/// the short (a close) or the defender of a void claim last.
fn cw_late_finalize(cw: &LPend) -> (T, Settlement, usize) {
    let id = cw.id.unwrap();
    let s = cw.s.decided(true, cw.daa as i64).settlement(cw.value, cw.s.clock);
    let husk = out(DUST as u64, pend_spk(&cw.s), bind(0, id));
    let ins = vec![pend_in(cw, "finalize", vec![]), exec_in(230)];
    let mut outs = vec![];
    let at;
    match &s {
        Settlement::Close { long, short } => {
            outs.push(out((*long).max(DUST) as u64, key_spk(&cw.s.long_key), None));
            outs.push(husk);
            at = 1;
            outs.push(change(90_000_000_000));
            outs.push(out((*short).max(DUST) as u64, key_spk(&cw.s.short_key), None));
        }
        Settlement::Forfeit { part, value, uw } => {
            outs.push(out(*uw as u64, key_spk(&cw.s.b.uw_key), None));
            outs.push(out(*value as u64, pair_spk(part), bind(0, id)));
            outs.push(husk);
            at = 2;
            outs.push(change(90_000_000_000));
        }
        Settlement::Restore { part, value, defender, proposer, .. } => {
            outs.push(out((*proposer).max(DUST) as u64, key_spk(&cw.s.b.uw_key), None));
            outs.push(out(*value as u64, pair_spk(part), bind(0, id)));
            outs.push(husk);
            at = 2;
            outs.push(change(90_000_000_000));
            if *defender > 0 {
                outs.push(out((*defender as u64).max(kpf_protocol::oracle::VIABLE_OUTPUT_MIN), key_spk(&cw.s.defender()), None));
            }
        }
    }
    (build_ext(&ins, outs, 0, &[0, 0]), s, at)
}

/// Whether the templates refuse a contest by a stake that does not outweigh the claim's bond (30.3).
fn contest_bar_enforced() -> bool {
    let (lp, _, _) = opened();
    let lw = proposed(&lp, &ClaimSpec { kind: LIQ, side: L, n: lp.s.size, p: 920_000_000, t0: 450, lock: 450 }, 500);
    let st = stake(70, lw.s.m.judge.min_stake as u64, 0, 0xc0);
    lw.s.bond > lw.s.m.judge.min_stake && !accepted(&contest_tx(&lw, &st, 70, 501).0)
}

/// The lowest price at which the long of `p` may close its own side.
fn lowest_long_close(p: &OPair) -> i64 {
    let (mut lo, mut hi) = (p.bl, p.bs * 2);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if p.close_ok(L, mid) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    lo
}

impl CWalk {
    fn new(seed: u64) -> CWalk {
        let m = OMarket::testnet(feed_hash_of(b"review 12: the claim walk"));
        let mut w = CWalk {
            rng: Rng(seed.wrapping_mul(0x2545_f491_4f6c_dd1d) | 1),
            seed,
            step: 0,
            now: 20_000_000,
            m,
            feed: GFeed { path: vec![(0, 8_000_000_000_000)] },
            pairs: vec![],
            disputes: vec![],
            stakes: BTreeMap::new(),
            slot: Live { op: outpoint(0x5d), value: 100_000_000_000_000_000, daa: 0, id: Some(Hash::from_bytes([0x5d; 32])), s: Bond::new(x(&uw_kp()), m.bond_market(), 0) },
            next: 0,
            presence: 0,
            service: 0,
            defend: 0,
            books: CBooks::default(),
            victims: BTreeMap::new(),
            violations: vec![],
            bar_rule: contest_bar_enforced(),
        };
        w.presence = 50 + w.rng.below(46);
        w.service = 10 + w.rng.below(30);
        w.defend = 40 + w.rng.below(50);
        // Each party: three stakes of 5,000 to 15,000 KAS and one of the market's least stake (what a contester that
        // risks as little as the rules allow uses); the underwriter and the watching service: six of 30,000 KAS.
        for s in CW_PARTIES {
            for _ in 0..3 {
                let v = (5_000 + w.rng.below(10_001) as i64) * KAS;
                w.give_stake(s, v, 0);
            }
            w.give_stake(s, m.judge.min_stake, 0);
        }
        for s in [CW_SERVICE, 31] {
            for _ in 0..6 {
                w.give_stake(s, 30_000 * KAS, 0);
            }
        }
        w
    }
    fn count(&mut self, what: &'static str) {
        *self.books.steps.entry(what).or_default() += 1;
    }
    fn checked(&mut self, what: &'static str) {
        *self.books.checks.entry(what).or_default() += 1;
    }
    fn metric(&mut self, what: &'static str, v: i64) {
        let e = self.books.metrics.entry(what).or_default();
        e.0 += 1;
        e.1 += v;
        e.2 = e.2.max(v);
    }
    fn violation(&mut self, inv: &'static str, what: String) {
        self.violations.push((self.seed, self.step, inv, what));
    }
    fn uniq(&mut self) -> ([u8; 32], TransactionOutpoint) {
        self.next += 1;
        let mut b = [0xc7u8; 32];
        b[..4].copy_from_slice(&self.next.to_le_bytes());
        b[4..12].copy_from_slice(&self.seed.to_le_bytes());
        (b, TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes(b), index: self.next })
    }
    fn give_stake(&mut self, seed: u8, v: i64, daa: u64) {
        let (_, op) = self.uniq();
        let s = Live { op, value: v as u64, daa, id: None, s: Js::free(x(&keypair(seed)), self.m.judge_market()) };
        self.stakes.entry(seed).or_default().push(s);
    }
    /// The opening stake a contest of `w` needs: at least the market's least stake, and under the rule of 30.3 the
    /// claim's bond outweighed by mu (the bond is the claim's first YES weight).
    fn bar(&self, w: &OPending) -> i64 {
        if self.bar_rule {
            self.m.judge.need(w.bond).unwrap().max(self.m.judge.min_stake)
        } else {
            self.m.judge.min_stake
        }
    }
    /// The smallest free stake of `seed` that counts against a claim anchored at `anchor` and is worth at least `bar`.
    fn take_stake(&mut self, seed: u8, anchor: u64, bar: i64) -> Option<LStake> {
        let age = self.m.judge.age as u64;
        let v = self.stakes.entry(seed).or_default();
        let i = v.iter().enumerate().filter(|(_, s)| s.daa + age <= anchor && s.value as i64 >= bar).min_by_key(|(_, s)| s.value).map(|(i, _)| i)?;
        Some(v.remove(i))
    }
    fn has_young_stake(&self, seed: u8, anchor: u64) -> bool {
        let age = self.m.judge.age as u64;
        self.stakes.get(&seed).is_some_and(|v| v.iter().any(|s| s.daa + age > anchor))
    }

    // ------------------------------------------------------------ pairs

    /// A gold-like pair at the feed: 0.05 to 0.25 oz, 5x to 20x a side, the cover 1 to 1.5 times the range, written by a
    /// genesis at `born` with expiry `x_`. `due`: the long is below its maintenance at the feed (the market fell).
    fn make_pair(&mut self, lseed: u8, sseed: u8, born: u64, x_: i64, due: bool) -> Option<CPair> {
        let f = self.feed.at(self.now);
        let (g, mm) = (self.m.p.g_bps as f64 / 1e4, self.m.p.mmr_bps as f64 / 1e4);
        let size = (5_000_000 + self.rng.below(20_000_001)) as i64;
        let (ll, ls) = (5.0 + self.rng.below(1_501) as f64 / 100.0, 5.0 + self.rng.below(1_501) as f64 / 100.0);
        let (bl, bs, e) = if due {
            let bl = f as f64 * (1.0 - mm) * (1.0 + g) * (1.003 + self.rng.below(15) as f64 / 1_000.0);
            let e = bl / (1.0 - 1.0 / ll);
            (bl as i64, (e * (1.0 + 1.0 / ls)) as i64, e as i64)
        } else {
            let e = f as f64;
            ((e * (1.0 - 1.0 / ll)) as i64, (e * (1.0 + 1.0 / ls)) as i64, f)
        };
        if bl >= f || bs <= f {
            return None;
        }
        let cr = ((bs - bl) as f64 * (1.0 + self.rng.below(501) as f64 / 1_000.0)) as i64;
        let p = OPair {
            m: self.m,
            size,
            bl,
            bs,
            entry: e,
            long_key: x(&keypair(lseed)),
            short_key: x(&keypair(sseed)),
            b: OBinding { uw_id: self.slot.idb(), uw_key: x(&uw_kp()), cover_rate: cr, expiry: x_, premium: 0 },
            long_ask: 0,
            long_min: 0,
            long_tip: 0,
            short_bid: 0,
            short_min: 0,
            short_tip: 0,
            mk: Makers::default(),
        };
        if !p.range_ok() || p.long_key == p.short_key || (due && !p.long_liquidatable(f)) {
            return None;
        }
        let (h, op) = self.uniq();
        let renewing = self.rng.chance(75);
        Some(CPair { lp: Live { op, value: p.floor() as u64, daa: born, id: Some(Hash::from_bytes(h)), s: p }, lseed, sseed, renewing })
    }
    fn next_expiry(&self, born: u64) -> i64 {
        let (st, term) = (self.m.bond.step, self.m.bond.term);
        ((born as i64 + term) / st) * st
    }
    fn open(&mut self) {
        let a = CW_PARTIES[self.rng.below(4) as usize];
        let b = CW_PARTIES[4 + self.rng.below(4) as usize];
        let (l, s) = if self.rng.chance(50) { (a, b) } else { (b, a) };
        let due = self.rng.chance(12);
        let born = self.now;
        let x_ = self.next_expiry(born);
        if let Some(cp) = self.make_pair(l, s, born, x_, due) {
            self.count(if due { "open a pair whose long is below maintenance" } else { "open a pair" });
            self.pairs.push(cp);
        }
    }
    fn renewals(&mut self) {
        for i in 0..self.pairs.len() {
            let cp = self.pairs[i].clone();
            let (x_, st) = (cp.lp.s.b.expiry, self.m.bond.step);
            if !cp.renewing || (self.now as i64) < x_ - st || (self.now as i64) > x_ || self.rng.chance(40) {
                continue;
            }
            let adv = advance_to(&self.slot.s, x_ + self.m.bond.term);
            let (t, r, b2) = renew_at(&cp.lp, &self.slot, self.now, adv);
            if accepted(&t) {
                self.pairs[i].lp = live(&t, 0, self.now, &r);
                self.slot = live(&t, 1, self.now, &b2);
                self.count("renew");
            } else {
                self.count("renewal refused");
            }
        }
        // A pair whose cover lapsed long ago leaves the walk (its lapse settle is the other walk's).
        let lim = self.now as i64 - self.m.bond.tail - self.m.p.idle_daa;
        self.pairs.retain(|cp| cp.lp.s.b.expiry > lim);
    }

    // ------------------------------------------------------------ claims

    /// E-liar for one claim: its take over the feed's range and at the feed against its stake at risk.
    fn e_liar(&mut self, info: &CInfo) {
        self.checked("E-liar");
        let e = self.books.ratio.entry(info.what).or_default();
        e.0 += 1;
        let rs = info.take_max as f64 / info.risk.max(1) as f64;
        let rf = info.take as f64 / info.risk.max(1) as f64;
        e.1 = e.1.max(rs);
        e.2 = e.2.max(rf);
        if info.take_max as f64 > KAPPA * info.risk as f64 + 3.0 {
            self.violation("E-liar", format!("{}: it can take {} sompi over the feed's range for a stake at risk of {} (ratio {rs:.2}, kappa {KAPPA})", info.what, info.take_max, info.risk));
        }
        if !info.truth {
            self.books.liar.entry(info.what).or_default().0 += 1;
        }
    }
    fn liar_outcome(&mut self, info: &CInfo, stood: bool) {
        if info.truth {
            return;
        }
        let l = self.books.liar.entry(info.what).or_default();
        if stood {
            l.1 += 1;
            l.3 += info.take;
        } else {
            l.2 += 1;
            l.4 += info.risk;
        }
    }

    /// What a claim on the pair is worth: its settlement if it stands, against the bound party's value at the feed `f`
    /// and at both ends of the range.
    fn info_of(&self, what: &'static str, cp: &CPair, w: &OPending, truth: bool, claimant: u8, f: i64, p_daa: u64) -> CInfo {
        let p = &cp.lp.s;
        let v = cp.lp.value;
        let pv = p.pending_value(v, w) as u64;
        let s = w.settlement(pv, p_daa as i64);
        let bound_long = if w.kind == CLOSE { w.side == S } else { w.side == L };
        let value_at = |fp: i64| if bound_long { p.long_at(fp) } else { v as i64 - p.long_at(fp) };
        let paid = match &s {
            Settlement::Close { long, short } => {
                if bound_long {
                    *long
                } else {
                    *short
                }
            }
            _ => 0,
        };
        let take = (value_at(f) - paid).max(0);
        let take_max = (value_at(p.bl) - paid).max(value_at(p.bs) - paid).max(0);
        let own = if bound_long { v as i64 - p.long_at(f) } else { p.long_at(f) };
        let victim = if bound_long { cp.lseed } else { cp.sseed };
        CInfo { what, truth, claimant, victim, take, take_max, risk: w.bond, p: p_daa, resid: own }
    }

    /// A party's close of its whole side: honest at the feed (0), false at the extreme (1), or false just outside g of
    /// the feed (2).
    fn close_step(&mut self, i: usize, mode: u64) {
        let cp = self.pairs[i].clone();
        let p = cp.lp.s.clone();
        let f = self.feed.at(self.now);
        let g = self.m.p.g_bps;
        let side = if self.rng.chance(50) { L } else { S };
        let (price, what, truth) = match mode {
            0 => (f, "a party's close (true)", true),
            1 => {
                let pf = if side == L { ((p.bs as i128 * 10_000 + 9_999 - g as i128) / (10_000 - g as i128)) as i64 } else { 1 };
                (pf, "a party's false close at the extreme", false)
            }
            _ => {
                let off = 2 * g + 10;
                let pf = if side == L { (f as i128 * (10_000 + off) as i128 / 10_000) as i64 } else { (f as i128 * (10_000 - off) as i128 / 10_000) as i64 };
                (pf, "a party's false close near the feed", false)
            }
        };
        if !p.close_ok(side, price) || (truth && !within_g(price, f, g)) {
            return;
        }
        let seed = if side == L { cp.lseed } else { cp.sseed };
        let age = self.now - cp.lp.daa;
        let seq = age.min(self.m.p.quiet_daa as u64);
        let (t, w) = cw_close(&cp.lp, side, price, self.now as i64, self.now, &keypair(seed), seq);
        if !accepted(&t) {
            self.count("a party's close refused (the pair younger than quietDaa)");
            return;
        }
        self.pairs.remove(i);
        let info = self.info_of(what, &cp, &w, truth, seed, f, self.now);
        self.count(what);
        self.landed(live(&t, 0, self.now, &w), info, cp);
    }

    /// The underwriter's liquidation: true when a side is below maintenance at the feed; now and then a false one at 95 %
    /// of the long's trigger.
    fn liq_step(&mut self, i: usize) {
        let cp = self.pairs[i].clone();
        let p = cp.lp.s.clone();
        let f = self.feed.at(self.now);
        let (side, price, truth) = if p.long_liquidatable(f) {
            (L, f, true)
        } else if p.short_liquidatable(f) {
            (S, f, true)
        } else if self.rng.chance(35) {
            (L, p.trigger_of(L) * 95 / 100, false)
        } else {
            return;
        };
        let Some((w, _)) = p.pending_of(kit(), p.size, LIQ, side, price, self.now as i64) else { return };
        if !p.liquidatable_from(cp.lp.daa as i64) || !w.valid_at(self.now as i64) {
            self.count("liquidation not claimable from this UTXO now");
            return;
        }
        let (t, w) = propose_tx(&cp.lp, &ClaimSpec { kind: LIQ, side, n: p.size, p: price, t0: self.now as i64, lock: self.now }, &uw_kp(), None);
        if !accepted(&t) {
            self.count("liquidation refused");
            return;
        }
        self.pairs.remove(i);
        let what = if truth { "the underwriter's liquidation (true)" } else { "the underwriter's false liquidation" };
        let info = self.info_of(what, &cp, &w, truth, 31, f, self.now);
        self.count(what);
        self.landed(live(&t, 0, self.now, &w), info, cp);
    }

    /// A claim has landed at P. A false one is contested within W by the bound party's watcher (present with the walk's
    /// probability, if it holds a stake that counts) or by the service; otherwise it stands. A true one is now and then
    /// contested falsely by the party it binds (in time, or late); otherwise it settles W later.
    fn landed(&mut self, lw: LPend, info: CInfo, cp: CPair) {
        self.e_liar(&info);
        let p = info.p;
        let bar = self.bar(&lw.s);
        if !info.truth {
            let present = self.rng.chance(self.presence);
            let mut opener = None;
            if present {
                opener = self.take_stake(info.victim, p, bar).map(|s| (s, info.victim));
                if opener.is_none() {
                    self.count("a present watcher with no stake that counts");
                    if self.has_young_stake(info.victim, p) {
                        self.count("a present watcher whose stakes were used up by earlier contests");
                    }
                }
            }
            if opener.is_none() && self.rng.chance(self.service) {
                opener = self.take_stake(CW_SERVICE, p, bar).map(|s| (s, CW_SERVICE));
            }
            match opener {
                Some((st, seed)) => self.contest(lw, st, seed, p + 1, info, cp, false, false),
                None => {
                    if present {
                        self.victims.entry(info.victim).or_default().0 += info.take;
                    }
                    self.stands(lw, info, cp);
                }
            }
        } else {
            if self.rng.chance(15) {
                if let Some(st) = self.take_stake(info.victim, p, bar) {
                    let late = self.rng.chance(30);
                    self.e_false_contest(&lw, &info, &st);
                    let at = if late { p + self.m.p.challenge_daa as u64 } else { p + 1 };
                    let seed = info.victim;
                    self.contest(lw, st, seed, at, info, cp, true, late);
                    return;
                }
            }
            self.stands(lw, info, cp);
        }
    }

    /// E-false-contest: a false contest of a true claim gains, if nobody defends, at most kappa times what it loses if the
    /// claim is defended (its stake, to the pool).
    fn e_false_contest(&mut self, lw: &LPend, info: &CInfo, st: &LStake) {
        self.checked("E-false-contest");
        let refuted = lw.s.contested(info.p as i64, st.s.owner).decided(false, info.p as i64 + 1);
        let Settlement::Restore { defender, disputer, .. } = refuted.settlement(lw.value, info.p as i64) else { return };
        let gain = disputer + if lw.s.defender() == st.s.owner { defender } else { 0 };
        let loss = st.value as i64;
        self.metric("a false contest of a true claim: its gain if undefended (sompi)", gain);
        self.metric("a false contest of a true claim: its loss if defended (sompi)", loss);
        if gain as f64 > KAPPA * loss as f64 {
            self.violation("E-false-contest", format!("{}: a false contest gains {gain} sompi if nobody defends and loses {loss} if defended", info.what));
        }
    }

    fn stands(&mut self, lw: LPend, info: CInfo, cp: CPair) {
        let w_ = self.m.p.challenge_daa as u64;
        let (ft, s) = finalize_tx(&lw, info.p as i64, w_);
        must(&format!("seed {} step {}: finalize {}", self.seed, self.step, info.what), &ft);
        self.liar_outcome(&info, true);
        self.after(&ft, s, info.p + w_, cp);
    }

    /// What follows a finalize: a restored part returns to the walk; a close or a forfeit ends it.
    fn after(&mut self, ft: &T, s: Settlement, daa: u64, cp: CPair) {
        match s {
            Settlement::Restore { part, .. } => {
                if daa as i64 > part.b.expiry {
                    self.count("a part restored after its expiry (no renewal, no liquidation until it lapses)");
                }
                self.pairs.push(CPair { lp: live(ft, 1, daa, &part), ..cp });
            }
            Settlement::Close { .. } => self.count("close settled"),
            Settlement::Forfeit { .. } => self.count("liquidation settled"),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn contest(&mut self, lw: LPend, st: LStake, seed: u8, at: u64, info: CInfo, cp: CPair, grief: bool, late: bool) {
        let (ct, w2, rc, dj) = contest_tx(&lw, &st, seed, at);
        if !accepted(&ct) {
            let bar = self.bar(&lw.s);
            self.violation("E-claim", format!("{}: a contest by a stake of {} sompi (the bar {bar}) was refused", info.what, st.value));
            self.stakes.entry(seed).or_default().push(st);
            self.stands(lw, info, cp);
            return;
        }
        self.count(if grief {
            if late {
                "a true claim contested late by the party it binds"
            } else {
                "a true claim contested falsely by the party it binds"
            }
        } else {
            "a false claim contested"
        });
        let (cw, r0, ld) = (live(&ct, 0, at, &w2), live(&ct, 1, at, &rc), live(&ct, 2, at, &dj));
        if late {
            // E-delay (R12-F7): a late contest is ignored, so it must not delay the claim.
            self.checked("E-delay");
            let (lt, s, hi) = cw_late_finalize(&cw);
            if accepted(&lt) {
                self.count("a late contest: the claim finalized at once, the dispute resolves against the husk");
                self.after(&lt, s, at, cp.clone());
                let husk = live(&lt, hi, at, &cw.s);
                self.disputes.push(CDisp { cw: husk, ld, rec: vec![(r0, seed)], info, cp, grief: false, answered: true, husk: true });
                return;
            }
            self.violation("E-delay", format!("{}: a late contest at P + W delays the true claim by a judge round ({} DAA)", info.what, self.m.judge.round));
        }
        self.disputes.push(CDisp { cw, ld, rec: vec![(r0, seed)], info, cp, grief, answered: !grief, husk: false });
    }

    /// The defence of a falsely contested true claim: its claimant joins YES with its own aged stakes (with the walk's
    /// probability, if they reach the bar).
    fn defend_step(&mut self, k: usize) {
        self.disputes[k].answered = true;
        let need = self.m.judge.need(self.disputes[k].ld.s.no).unwrap();
        let (claimant, anchor, d_at) = (self.disputes[k].info.claimant, self.disputes[k].ld.s.anchor as u64, self.disputes[k].ld.daa + 10);
        if claimant == 0 || !self.rng.chance(self.defend) {
            self.count("a falsely contested true claim left undefended");
            return;
        }
        let age = self.m.judge.age as u64;
        let mut pick = vec![];
        let mut sum = 0i64;
        let pool = self.stakes.entry(claimant).or_default();
        pool.sort_by_key(|s| std::cmp::Reverse(s.value));
        let mut i = 0;
        while i < pool.len() && sum < need && pick.len() < 7 {
            if pool[i].daa + age <= anchor {
                sum += pool[i].value as i64;
                pick.push(pool.remove(i));
            } else {
                i += 1;
            }
        }
        if sum < need {
            self.stakes.entry(claimant).or_default().extend(pick);
            self.count("a falsely contested true claim its claimant cannot defend (no aged stake)");
            return;
        }
        let with: Vec<(LStake, u8)> = pick.iter().map(|s| (s.clone(), claimant)).collect();
        let (dt, d2, rs) = deposit_tx(&self.disputes[k].ld, YES, &with, d_at);
        must("the claimant's defence", &dt);
        let ld2 = live(&dt, 0, d_at, &d2);
        let rec: Vec<(LStake, u8)> = rs.iter().enumerate().map(|(j, r)| (live(&dt, 1 + j, d_at, r), claimant)).collect();
        let d = &mut self.disputes[k];
        d.ld = ld2;
        d.rec.extend(rec);
        self.count("a falsely contested true claim defended by its claimant");
    }

    /// Every open dispute: a falsely contested true claim is defended or not; one whose round has closed resolves, its
    /// claim is finalized and its pool settles.
    fn disputes_step(&mut self) {
        let mut k = 0;
        while k < self.disputes.len() {
            if !self.disputes[k].answered {
                self.defend_step(k);
            }
            let d = &self.disputes[k];
            let st = if d.ld.s.start == -1 { d.ld.daa } else { d.ld.s.start as u64 };
            let r_daa = st + self.m.judge.round as u64;
            if self.now < r_daa {
                k += 1;
                continue;
            }
            let d = self.disputes.remove(k);
            self.resolve(d, r_daa);
        }
    }

    fn resolve(&mut self, d: CDisp, r_daa: u64) {
        let (dt, pool, dw) = decide_tx(&d.ld, &d.cw, r_daa);
        must(&format!("seed {} step {}: resolve and decide", self.seed, self.step), &dt);
        let (lpool, ldw) = (live(&dt, 0, r_daa, &pool), live(&dt, 1, r_daa, &dw));
        if d.husk {
            refused("the decided husk of a late contest pays nothing", &finalize_tx(&ldw, ldw.s.clock, 0).0, 0);
        } else {
            let (ft, s) = finalize_tx(&ldw, ldw.s.clock, 0);
            must(&format!("seed {} step {}: finalize the decided part", self.seed, self.step), &ft);
            match &s {
                Settlement::Restore { defender, disputer, .. } => {
                    self.liar_outcome(&d.info, false);
                    if d.grief {
                        self.count("a true claim refuted by an undefended false contest");
                        self.metric("an undefended false contest: the bond it took (sompi)", defender + disputer);
                    }
                    // E-stake: what the bound party received for contesting (as the defender, and as the disputer).
                    let (vic, opener) = (d.info.victim, d.rec[0].1);
                    let e = self.victims.entry(vic).or_default();
                    e.1 += defender + if opener == vic { *disputer } else { 0 };
                }
                _ => {
                    self.liar_outcome(&d.info, true);
                    if d.grief {
                        self.count("a falsely contested true claim upheld");
                    }
                }
            }
            self.after(&ft, s, r_daa, d.cp.clone());
        }
        // The pool: every receipt in one batch; the winners' stakes come back as fresh free stakes (their age restarts).
        let rec: Vec<LStake> = d.rec.iter().map(|(r, _)| r.clone()).collect();
        let (stx, p2, pays) = settle_tx(&lpool, &rec, r_daa + 10);
        must("settle the pool", &stx);
        for (j, (r, seed)) in d.rec.iter().enumerate() {
            if pays[j] > 0 && r.s.side == pool.side {
                let s = Js::free(r.s.owner, self.m.judge_market());
                self.stakes.entry(*seed).or_default().push(live(&stx, 1 + j, r_daa + 10, &s));
            }
        }
        let (ctx, _) = pool_close_tx(&live(&stx, 0, r_daa + 10, &p2));
        must("close the pool", &ctx);
        self.count("dispute resolved");
    }

    // ------------------------------------------------------------ E-exit at the real age, raced (R12-F3)

    fn exit_race(&mut self, i: usize) {
        let cp = self.pairs[i].clone();
        let p = cp.lp.s.clone();
        let f = self.feed.at(self.now);
        let side = if self.rng.chance(50) { L } else { S };
        if !p.close_ok(side, f) {
            return;
        }
        let (me, other) = if side == L { (cp.lseed, cp.sseed) } else { (cp.sseed, cp.lseed) };
        let quiet = self.m.p.quiet_daa as u64;
        let age = self.now - cp.lp.daa;
        self.checked("E-exit");
        if !accepted(&cw_close(&cp.lp, side, f, self.now as i64, self.now, &keypair(me), age.min(quiet)).0) {
            self.violation("E-exit", format!("a party's own close at the feed refused on a pair UTXO {age} DAA old"));
            return;
        }
        if age < quiet {
            return;
        }
        // The counterparty's amend at the same DAA lands first (the miner's choice); the closer re-signs its close on the
        // amended pair at once.
        let (at, a2) = amend_tx(&cp.lp, if side == L { S } else { L }, &keypair(other), 1 + self.rng.below(1_000) as i64, quiet);
        must("the counterparty's amend at the same DAA", &at);
        let amended = live(&at, 0, self.now, &a2);
        self.checked("E-delay");
        if accepted(&cw_close(&amended, side, f, self.now as i64, self.now, &keypair(me), 0).0) {
            self.count("exit: the close re-signed on the counterparty's amended pair lands at once");
        } else {
            self.violation("E-delay", format!("the counterparty's amend at the same DAA made the party's close wait another {quiet} DAA (and it can repeat that every {quiet} DAA)"));
        }
        self.pairs[i].lp = amended;
    }

    fn amend_step(&mut self, i: usize) {
        let cp = self.pairs[i].clone();
        if self.now < cp.lp.daa + self.m.p.quiet_daa as u64 {
            return;
        }
        let side = if self.rng.chance(50) { L } else { S };
        let seed = if side == L { cp.lseed } else { cp.sseed };
        let (t, a) = amend_tx(&cp.lp, side, &keypair(seed), 1 + self.rng.below(1_000_000) as i64 * 10_000_000, self.m.p.quiet_daa as u64);
        must("amend", &t);
        self.pairs[i].lp = live(&t, 0, self.now, &a);
        self.count("amend");
    }

    // ------------------------------------------------------------ scenarios (self-contained, at their own clock)

    /// R12-F4: the long of a pair is below maintenance at the feed; the underwriter's true liquidation and the long's false
    /// close at the lowest price its maintenance rule accepts both spend the pair UTXO, and the close lands. E-delay: the
    /// price of the round it buys (its bond) is at least what the liquidation would take (its value at the feed).
    fn race_scenario(&mut self) {
        let t = self.now;
        let x_ = self.next_expiry(t);
        let Some(cp) = self.make_pair(CW_ATT, CW_VIC, t - self.m.p.quiet_daa as u64, x_, true) else { return };
        let p = cp.lp.s.clone();
        let f = self.feed.at(t);
        let liq = ClaimSpec { kind: LIQ, side: L, n: p.size, p: f, t0: t as i64, lock: t };
        if !p.liquidatable_from(cp.lp.daa as i64) || !accepted(&propose_tx(&cp.lp, &liq, &uw_kp(), None).0) {
            return;
        }
        let lo = lowest_long_close(&p);
        let (ct, w) = cw_close(&cp.lp, L, lo, t as i64, t, &keypair(CW_ATT), self.m.p.quiet_daa as u64);
        must("the loser's false close racing its liquidation", &ct);
        let info = self.info_of("a loser's false close racing its due liquidation", &cp, &w, false, CW_ATT, f, t);
        self.e_liar(&info);
        self.checked("E-delay");
        self.metric("a false close racing a due liquidation: the loser's value at the feed (sompi)", info.resid);
        self.metric("a false close racing a due liquidation: its bond (sompi)", info.risk);
        if info.resid > info.risk {
            self.violation("E-delay", format!("a loser's false close racing its due liquidation risks a bond of {} sompi to keep {} of value at the feed for a judge round", info.risk, info.resid));
        }
        self.count("scenario: a false close racing a due liquidation");
    }

    /// R12-F5: a pair not yet renewed, the long below maintenance in the last step (no valid liquidation), a false close
    /// in the last round before X, contested at once and refuted after X: the restored part can be neither renewed nor
    /// liquidated. E-delay: its bond is at least the value it keeps from the liquidation.
    fn expiry_scenario(&mut self) {
        let t = self.now;
        let st = self.m.bond.step;
        let x_ = ((t as i64 + self.m.judge.round) / st + 1) * st;
        let born = (x_ - self.m.bond.term) as u64;
        let Some(cp) = self.make_pair(CW_ATT, CW_VIC, born, x_, true) else { return };
        let p = cp.lp.s.clone();
        let at = (x_ - self.m.judge.round + 100) as u64;
        let f = self.feed.at(t);
        let lo = lowest_long_close(&p);
        let (ct, w) = cw_close(&cp.lp, L, lo, at as i64, at, &keypair(CW_ATT), self.m.p.quiet_daa as u64);
        must("the loser's false close in the last round before X", &ct);
        let lw = live(&ct, 0, at, &w);
        let info = self.info_of("a loser's false close across the expiry", &cp, &w, false, CW_ATT, f, at);
        self.e_liar(&info);
        let opener = Live { op: outpoint(0xc6), value: self.bar(&w) as u64, daa: 0, id: None, s: Js::free(x(&keypair(70)), self.m.judge_market()) };
        let (ct2, w2, _, dj) = contest_tx(&lw, &opener, 70, at + 1);
        must("contest at once", &ct2);
        let r_daa = at + 1 + self.m.judge.round as u64;
        let (dt, _, dw) = decide_tx(&live(&ct2, 2, at + 1, &dj), &live(&ct2, 0, at + 1, &w2), r_daa);
        must("resolve and decide after X", &dt);
        let (ft, s) = finalize_tx(&live(&dt, 1, r_daa, &dw), at as i64, 0);
        must("restore after X", &ft);
        let Settlement::Restore { part, .. } = s else { panic!("seed {}: not refuted: {s:?}", self.seed) };
        let restored = live(&ft, 1, r_daa, &part);
        self.checked("E-delay");
        self.metric("a false close across the expiry: the loser's value at the feed (sompi)", info.resid);
        if !restored.s.liquidatable_from(r_daa as i64) {
            self.count("scenario: a false close across the expiry leaves the restored part unliquidatable");
            if info.resid > info.risk {
                self.violation("E-delay", format!("a false close pending across the expiry keeps {} sompi of the loser's value from its liquidation for a bond of {}", info.resid, info.risk));
            }
        }
    }

    /// R12-F6: repeated false closes at the extreme against one victim, which contests each with its own aged stakes (one
    /// to three) until none counts; the attacker re-proposes on every restored part. E-stake: what the victim loses
    /// through the exhaustion is at most what the attacker paid it.
    fn exhaust_scenario(&mut self) {
        let mut t = self.now;
        let x_ = self.next_expiry(t) + 4 * self.m.bond.term;
        let Some(mut cp) = self.make_pair(CW_ATT, CW_VIC, t, x_, false) else { return };
        let k = 1 + self.rng.below(3);
        let mut pool: Vec<u64> = vec![0; k as usize];
        let (mut paid, mut attacker_net, mut contests) = (0i64, 0i64, 0i64);
        let g = self.m.p.g_bps;
        let age = self.m.judge.age as u64;
        let quiet = self.m.p.quiet_daa as u64;
        for _ in 0..6 {
            let p = cp.lp.s.clone();
            let pf = ((p.bs as i128 * 10_000 + 9_999 - g as i128) / (10_000 - g as i128)) as i64;
            if !p.close_ok(L, pf) {
                return;
            }
            let seq = (t - cp.lp.daa).min(quiet);
            let (ct, w) = cw_close(&cp.lp, L, pf, t as i64, t, &keypair(CW_ATT), seq);
            if !accepted(&ct) {
                t += quiet;
                continue;
            }
            let f = self.feed.at(self.now);
            let info = self.info_of("repeated false closes against one victim", &cp, &w, false, CW_ATT, f, t);
            let lw = live(&ct, 0, t, &w);
            let Some(j) = pool.iter().position(|d| d + age <= t) else {
                // Exhausted: the close stands.
                self.checked("E-stake");
                attacker_net += info.take;
                self.metric("exhaustion: the contests refuted before one stood (the count, in KAS units)", contests * KAS);
                self.metric("exhaustion: the attacker's net over the run (sompi; negative counted as 0)", attacker_net.max(0));
                if info.take > paid {
                    self.violation("E-stake", format!("the victim's {k} aged stake(s) were used up after {contests} contest(s): the next false close takes {} sompi, the attacker paid it {paid} (the attacker's net {attacker_net})", info.take));
                }
                self.count("scenario: repeated false closes until the victim's stakes run out");
                return;
            };
            pool.remove(j);
            let st = Live { op: outpoint(0xc8), value: self.bar(&w) as u64, daa: 0, id: None, s: Js::free(x(&keypair(CW_VIC)), self.m.judge_market()) };
            let (ct2, w2, rc, dj) = contest_tx(&lw, &st, CW_VIC, t + 1);
            must("the victim's contest", &ct2);
            let r_daa = t + 1 + self.m.judge.round as u64;
            let (dt, pl, dw) = decide_tx(&live(&ct2, 2, t + 1, &dj), &live(&ct2, 0, t + 1, &w2), r_daa);
            must("refuted", &dt);
            let (ft, s) = finalize_tx(&live(&dt, 1, r_daa, &dw), t as i64, 0);
            must("restore", &ft);
            let Settlement::Restore { part, defender, disputer, .. } = s else { panic!() };
            paid += defender + disputer;
            attacker_net -= w.bond;
            contests += 1;
            let (stx, _, _) = settle_tx(&live(&dt, 0, r_daa, &pl), &[live(&ct2, 1, t + 1, &rc)], r_daa + 10);
            must("the victim's stake back", &stx);
            // The stake comes back as a fresh UTXO: its age restarts at the settle.
            pool.push(r_daa + 10);
            cp = CPair { lp: live(&ft, 1, r_daa, &part), ..cp };
            t = r_daa + 10 + quiet;
        }
        self.count("scenario: six false closes refuted, the victim's stakes held");
    }

    /// R12-F8: a liquidation proposed from a claimable UTXO lands one DAA after its last valid landing: void, the part
    /// frozen for W and unlisted. E-delay: the freeze is not free (the defender is paid at least the keeper fee floor).
    fn void_scenario(&mut self) {
        let st = self.m.bond.step;
        let x_ = ((self.now as i64) / st + 3) * st;
        let last = OPending::last_valid_landing(&self.m, x_);
        let born = (last - 10) as u64;
        let Some(cp) = self.make_pair(CW_ATT, CW_VIC, born, x_, true) else { return };
        let p = cp.lp.s.clone();
        let f = self.feed.at(self.now);
        let spec = ClaimSpec { kind: LIQ, side: L, n: p.size, p: f, t0: born as i64, lock: born };
        let (t, w) = propose_tx(&cp.lp, &spec, &uw_kp(), None);
        if !accepted(&t) {
            return;
        }
        let lw = live(&t, 0, (last + 1) as u64, &w);
        let (ft, s) = finalize_tx(&lw, last + 1, self.m.p.challenge_daa as u64);
        must("finalize the void liquidation", &ft);
        let Settlement::Restore { defender, proposer, .. } = s else { panic!("{s:?}") };
        self.checked("E-delay");
        self.metric("a void liquidation: what the defender is paid for the freeze (sompi)", defender);
        if defender < self.m.p.keeper_fee_min.max(DUST) {
            self.violation("E-delay", format!("a void liquidation freezes and unlists the part for W and returns {proposer} of its bond {}: free", w.bond));
        }
        self.count("scenario: a void liquidation");
    }

    fn play(&mut self, steps: usize) {
        for s in 0..steps {
            self.step = s;
            let dt = 36_000 + self.rng.below(180_001);
            self.now += dt;
            let now = self.now;
            self.feed.tick(&mut self.rng, now, dt);
            let mut tries = 0;
            while self.pairs.len() < 6 && tries < 12 {
                tries += 1;
                self.open();
            }
            self.disputes_step();
            self.renewals();
            if self.pairs.is_empty() {
                continue;
            }
            let i = self.rng.below(self.pairs.len() as u64) as usize;
            match self.rng.below(100) {
                0..=15 => self.close_step(i, 0),
                16..=25 => self.close_step(i, 1),
                26..=31 => self.close_step(i, 2),
                32..=45 => self.liq_step(i),
                46..=55 => self.exit_race(i),
                56..=65 => self.amend_step(i),
                66..=71 => self.race_scenario(),
                72..=76 => self.expiry_scenario(),
                77..=82 => self.exhaust_scenario(),
                83..=85 => self.void_scenario(),
                _ => {}
            }
        }
        // Every dispute still open resolves.
        self.now += 2 * self.m.judge.round as u64;
        self.disputes_step();
        // E-stake over the walk's own claims: what each victim lost because its aged stakes ran out against what the
        // attackers paid it when it contested.
        for (v, (lost, paid)) in self.victims.clone() {
            if lost == 0 {
                continue;
            }
            self.checked("E-stake");
            if lost > paid {
                self.metric("E-stake: a victim's loss through used-up stakes beyond what the attackers paid it (sompi)", lost - paid);
                let _ = v;
            }
        }
    }
}

/// Runs the claim walk on the seeds; prints every count and measurement; returns the books, the violations and whether
/// the templates carry the contest bar of 30.3.
pub fn run_claim_walks(seeds: std::ops::RangeInclusive<u64>, steps: usize) -> (CBooks, Vec<(u64, usize, &'static str, String)>, bool) {
    let mut total = CBooks::default();
    let mut violations = vec![];
    let mut bar_rule = false;
    for seed in seeds {
        let mut w = CWalk::new(seed);
        bar_rule = w.bar_rule;
        w.play(steps);
        for (k, v) in &w.books.steps {
            *total.steps.entry(k).or_default() += v;
        }
        for (k, v) in &w.books.checks {
            *total.checks.entry(k).or_default() += v;
        }
        for (k, (c, a, b)) in &w.books.ratio {
            let e = total.ratio.entry(k).or_default();
            e.0 += c;
            e.1 = e.1.max(*a);
            e.2 = e.2.max(*b);
        }
        for (k, (a, b, c, d, e)) in &w.books.liar {
            let t = total.liar.entry(k).or_default();
            t.0 += a;
            t.1 += b;
            t.2 += c;
            t.3 += d;
            t.4 += e;
        }
        for (k, (c, s, m)) in &w.books.metrics {
            let e = total.metrics.entry(k).or_default();
            e.0 += c;
            e.1 += s;
            e.2 = e.2.max(*m);
        }
        violations.extend(w.violations);
    }
    // E-liar, realized: over the whole run, lying did not pay for any claim type the walk's watchers meet.
    for (k, (n, stood, refuted, taken, lost)) in &total.liar {
        println!(
            "liars: {k}: {n} made, {stood} stood, {refuted} refuted, {:.2} KAS taken, {:.2} KAS of bonds lost: net {:.2} KAS",
            *taken as f64 / 1e8,
            *lost as f64 / 1e8,
            (*taken - *lost) as f64 / 1e8
        );
        *total.checks.entry("E-liar (the realized net of a claim type)").or_default() += 1;
        if taken > lost && *n >= 5 && !k.starts_with("repeated") {
            violations.push((0, 0, "E-liar", format!("{k}: lying paid over the run: {stood} of {n} stood, net {:.2} KAS", (*taken - *lost) as f64 / 1e8)));
        }
    }
    for (k, (c, a, b)) in &total.ratio {
        println!("take / stake at risk: {k}: {c} claims, at most {a:.3} over the feed's range and {b:.3} at the feed (kappa {KAPPA})");
    }
    for (k, (c, s, m)) in &total.metrics {
        println!("measured: {k}: {c} times, {:.4} KAS in all, at most {:.4} KAS", *s as f64 / 1e8, *m as f64 / 1e8);
    }
    println!("claim walk steps: {:?}", total.steps);
    println!("claim walk checks: {:?} (total {})", total.checks, total.checks.values().sum::<usize>());
    let mut by: BTreeMap<&str, usize> = BTreeMap::new();
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    for (_, _, i, v) in &violations {
        *by.entry(i).or_default() += 1;
        let short: String = v.chars().take_while(|c| !c.is_ascii_digit()).take(110).collect();
        *kinds.entry(format!("{i}: {short}")).or_default() += 1;
    }
    println!("claim walk violations by invariant: {by:?}");
    for (k, c) in &kinds {
        println!("  {c:>5}  {k}");
    }
    (total, violations, bar_rule)
}
