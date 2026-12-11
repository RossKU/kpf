//! Review 12 (docs/audit/REVIEW-12.md) and its fix (docs/DESIGN-ORACLE-IMPL.md 30): the oracle-market family after the
//! fix of review 12. Every transaction here runs every input in the real script engine with the covenant context
//! (`common::run`), except the honest life (`r12_holds_the_honest_life_with_own_closes_...`), which builds every
//! transaction with the tool's own builders on the pinned artifacts and checks it with `verify::verify`.
//!
//! Review 12 wrote one `r12_exploit_` and seven `r12_bounded_` tests here; after the fix each is a `r12_holds_` test of
//! the rule that answers it (30.3): a claim's bond is sized to its take (kappa = 10^4 / sigma, 1 on testnet), a contest
//! must outweigh the claim's bond by mu, a party's close needs no quiet time, a late contest is finalized at once (a husk
//! stays for its dispute), a void liquidation pays the party it froze. Where a residual remains, the bound is asserted at
//! the feed price with the liar's expected value shown negative at the stated contest probability (50 %). Worked numbers
//! use the gold-like pair of review 11 on the testnet defaults (`OMarket::testnet`): 0.1 oz at 80,000 KAS an ounce (8,000
//! KAS notional), 10x on each side (bounds 72,000 and 88,000, 800 KAS of margin each), cover rate 20,000 KAS an ounce, W
//! 1,200 DAA (2 minutes), quiet 600 DAA (60 s), judge rounds 432,000 DAA (12 hours), stake age 6,048,000 DAA (7 days),
//! mu 1.25, at 10 DAA/s.

mod common;
mod oraclekit;

use common::*;
use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bond::{BindArgs, Bond, Claim, Ctx};
use kpf_protocol::judge::{Js, YES};
use kpf_protocol::oracle::*;
use oraclekit::*;
use secp256k1::Keypair;

const KAS: i64 = 100_000_000;
const DUST: i64 = 2_000_000;
/// 80,000 KAS an ounce.
const E: i64 = 8_000_000_000_000;
const SLOT_TAG: u8 = 0x5d;
/// The stated contest probability of the testnet kappa (1): a lie loses on average above kappa / (1 + kappa).
const PI: f64 = 0.5;

fn uop(tag: u8, n: u32) -> TransactionOutpoint {
    let mut b = [tag; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: n }
}

fn kas(v: i64) -> String {
    format!("{:.4}", v as f64 / KAS as f64)
}

/// The testnet defaults as shipped after review 12 (W 1,200, lateDaa 100, quiet 600, sigma 100 %: kappa 1).
fn gold_market() -> OMarket {
    let m = OMarket::testnet(feed_hash_of(b"review 12: a gold-like underlying priced in KAS"));
    assert!(m.check().is_ok());
    assert_eq!((m.p.challenge_daa, m.p.late_daa, m.p.quiet_daa, m.p.sigma_bps), (1_200, 100, 600, 10_000));
    assert_eq!(m.kappa(), 1.0);
    m
}

fn gold_pair(m: &OMarket, x_: i64, premium: i64) -> OPair {
    OPair {
        m: *m,
        size: 10_000_000,
        bl: 7_200_000_000_000,
        bs: 8_800_000_000_000,
        entry: E,
        long_key: x(&long_kp()),
        short_key: x(&short_kp()),
        b: OBinding { uw_id: [SLOT_TAG; 32], uw_key: x(&uw_kp()), cover_rate: 2_000_000_000_000, expiry: x_, premium },
        long_ask: 0,
        long_min: 0,
        long_tip: 0,
        short_bid: 0,
        short_min: 0,
        short_tip: 0,
        mk: Makers::default(),
    }
}

/// An expiry that leaves every claim landing at or after `from` valid for at least `room` DAA.
fn expiry_after(m: &OMarket, from: i64, room: i64) -> i64 {
    let (step, w_) = (m.bond.step, m.p.challenge_daa);
    ((from + room + w_ + step) / step + 1) * step
}

/// A free judge stake of this market owned by `keypair(seed)` (the signer `contest_tx` and `deposit_tx` use).
fn gstake(m: &OMarket, seed: u8, v: u64, daa: u64, tag: u8) -> LStake {
    Live { op: uop(tag, seed as u32), value: v, daa, id: None, s: Js::free(x(&keypair(seed)), m.judge_market()) }
}

fn true_at(p: i64, f: i64, g: i64) -> bool {
    let (p, f, g) = (p as i128, f as i128, g as i128);
    f * 10_000 >= p * (10_000 - g) && f * 10_000 <= p * (10_000 + g)
}

/// The lowest price at which the long may close its own side of `p` (the contract's maintenance rule at the close price).
fn lowest_close(p: &OPair) -> i64 {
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

/// The highest price at which the short may close its own side of `p`.
fn highest_short_close(p: &OPair) -> i64 {
    let (mut lo, mut hi) = (0i64, p.bs);
    while lo < hi {
        let mid = lo + (hi - lo + 1) / 2;
        if p.close_ok(S, mid) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

/// A party's own close with the pair input's sequence given (the node accepts at most the UTXO's age).
#[allow(clippy::too_many_arguments)]
fn close_seq(lp: &LPair, side: i64, n: i64, p: i64, t0: i64, lock: u64, closer: &Keypair, seq: u64) -> (T, OPending) {
    let k = kit();
    let (w, fb) = lp.s.pending_of(k, n, CLOSE, side, p, t0).expect("a close the model accepts");
    let w = w.made_by(&lp.op);
    let args = vec![iv(n), iv(CLOSE), iv(side), iv(p), iv(t0), iv(1), Arg::Sig(*closer), iv(fb), iv(0), bv(&k.pending.prefix), bv(&k.pending.suffix)];
    let fv: i64 = 1_000_000_000_000;
    let fop = TransactionOutpoint { transaction_id: lp.op.transaction_id, index: 9_100 + lp.op.index };
    let ins = vec![pair_in(lp, "propose", args), key_in(fop, fv as u64, 0, closer)];
    let id = lp.id.unwrap();
    let pv = lp.s.pending_value(lp.value, &w);
    let mut outs = vec![out(pv as u64, pend_spk(&w), None)];
    let mut adds = pv - lp.value as i64;
    if n < lp.s.size {
        let rest = lp.s.rest_of(lp.s.size - n);
        let rv = lp.s.rest_value(lp.value, n);
        adds += rv;
        outs.push(out(rv as u64, pair_spk(&rest), bind(0, id)));
    }
    outs.push(out((fv - adds - 10_000) as u64, p2pk_spk(closer), None));
    place(&mut outs, 0, 0, lp.op, id, Lineage::Fresh);
    (build_ext(&ins, outs, lock, &[seq, 0]), w)
}

/// A contest by `st` (owner `keypair(seed)`) at `at`, resolved one round later with no deposit, and the finalize.
/// Returns the settlement, the finalize, the DAA the decided part was finalized at, the pool and the opener's receipt.
fn contest_and_resolve(lw: &LPend, st: &LStake, seed: u8, at: u64) -> (Settlement, T, u64, LStake, LStake) {
    let (ct, w2, rc, dj) = contest_tx(lw, st, seed, at);
    must("contest", &ct);
    let (cw, r0, ld) = (live(&ct, 0, at, &w2), live(&ct, 1, at, &rc), live(&ct, 2, at, &dj));
    let r_daa = at + lw.s.m.judge.round as u64;
    let (dt, pool, dw) = decide_tx(&ld, &cw, r_daa);
    must("resolve and decide", &dt);
    let (lpool, ldw) = (live(&dt, 0, r_daa, &pool), live(&dt, 1, r_daa, &dw));
    let (ft, s) = finalize_tx(&ldw, ldw.s.clock, 0);
    must("finalize the decided part", &ft);
    (s, ft, r_daa, lpool, r0)
}

fn gold_slot(m: &OMarket, value: u64) -> LSlot {
    Live { op: uop(SLOT_TAG, 0), value, daa: 0, id: Some(Hash::from_bytes([SLOT_TAG; 32])), s: Bond::new(x(&uw_kp()), m.bond_market(), 0) }
}

fn advance_to(sl: &Bond, x2: i64) -> i64 {
    (x2 / sl.m.p.step - 12 - sl.j0).max(0)
}

/// A renewal in the gold market (the slot's rate limit as its sequence): in 0 the pair, 1 the slot, 2 the executor.
fn renew_at(lp: &LPair, sl: &LSlot, lock: u64) -> (T, OPair, Bond) {
    let (r, pay) = lp.s.renewed().unwrap_or((lp.s.clone(), 0));
    let cover = lp.s.cover_of(lp.s.size);
    let advance = advance_to(&sl.s, lp.s.b.expiry + lp.s.m.bond.term);
    let a = BindArgs::new(lock as i64, lp.s.b.expiry + lp.s.m.bond.term, advance, &[Claim::input(0, cover)]);
    let ctx = Ctx { lock: lock as i64, seq: sl.s.m.p.rate, v_in: sl.value as i64, cov_in: 1, cov_out: 1, signed: true, has_id: true };
    let b2 = sl.s.bind(&ctx, &a, sl.value as i64).unwrap_or_else(|_| sl.s.clone());
    let ins = vec![pair_in(lp, "renew", vec![iv(1), iv(0)]), slot_in(sl, "bind", bind_args(&a, &uw_kp())), exec_in(219)];
    let outs = vec![
        out(lp.value - pay as u64, pair_spk(&r), bind(0, lp.id.unwrap())),
        out(sl.value, bond_spk(&b2), bind(1, sl.id.unwrap())),
        out((pay as u64).max(DUST as u64), key_spk(&sl.s.owner), None),
        change(90_000_000_000),
    ];
    (build_ext(&ins, outs, lock, &[0, sl.s.m.p.rate as u64, 0]), r, b2)
}

/// E[n (f_T - bl) 1{f_T >= k}] for f_T lognormal around f0 with volatility `sigma` a year over `secs` seconds (no drift):
/// what a loser below its trigger keeps when the judge's round delays its liquidation and the feed recovers to `k`,
/// where it can close its own side at the feed. KAS for 0.1 oz.
fn kept_after_delay(f0: f64, bl: f64, k: f64, sigma: f64, secs: f64, units: f64) -> f64 {
    let s = sigma * (secs / 31_557_600.0).sqrt();
    let n = 40_000;
    let (a, b) = (-10.0f64, 10.0f64);
    let h = (b - a) / n as f64;
    let mut sum = 0.0;
    for i in 0..=n {
        let z = a + i as f64 * h;
        let f = f0 * (s * z - s * s / 2.0).exp();
        let v = if f >= k { units * (f - bl) } else { 0.0 };
        let wgt = if i == 0 || i == n { 1.0 } else if i % 2 == 1 { 4.0 } else { 2.0 };
        sum += wgt * v * (-z * z / 2.0).exp();
    }
    sum * h / 3.0 / (2.0 * std::f64::consts::PI).sqrt()
}

/// The liar's expected gain at contest probability `pi`: the take if it stands, the stake at risk if refuted.
fn liar_ev(take: i64, risk: i64, pi: f64) -> f64 {
    (1.0 - pi) * take as f64 - pi * risk as f64
}

fn olive<S: Clone>(l: &Live<S>) -> kpf_protocol::oracle_build::OLive<S> {
    kpf_protocol::oracle_build::OLive { s: l.s.clone(), value: l.value, id: l.id, op: l.op, daa: l.daa }
}

// ---------------------------------------------------------------- R12-F1: the take and the bond

/// R12-F1 (High, was `r12_exploit_a_party_takes_its_counterpartys_side_by_a_false_close_the_tools_cannot_see`). The long
/// of the gold pair closes falsely at 88,442.21 (the price that pays it the whole range; the feed is 80,000 at t0 and at
/// P). Its bond is now its take: the closer's payout at its close price, 1,600 KAS, and the payout floor: 1,600.02 KAS,
/// against the short's 800 KAS of value at the feed. Contested and refuted it costs the long 1,600.02 KAS (1,280.02 to the
/// short, 320.00 to the disputer); its expected gain at the stated contest probability (50 %) is -400 KAS, and the
/// break-even probability is 800 / 2,400.02 = 33.3 % (50 % for a pair whose victim's value is the whole range). An honest
/// close at the feed posts 760.02 KAS for 2 minutes. And the victim's tools find the claim: `claim_of_spend` reads it from
/// the transaction that spent the pair and traces its birth (the address alone commits to a price and t0 it cannot
/// guess).
#[test]
fn r12_holds_a_false_close_risks_more_than_it_can_take_and_is_found_from_the_transaction() {
    let m = gold_market();
    let w_ = m.p.challenge_daa;
    let g = m.p.g_bps;
    let pland: i64 = 30_000_000;
    let p = gold_pair(&m, expiry_after(&m, pland, 0), 0);
    let lp = genesis_pair(p.clone(), p.floor() as u64, 0x70, (pland - 1_000_000) as u64);
    let pf = ((p.bs as i128 * 10_000 + (10_000 - g as i128) - 1) / (10_000 - g as i128)) as i64;
    assert!(p.close_ok(L, pf) && !true_at(pf, E, g), "the price passes the closer's maintenance rule and is false at the feed");
    let (t, w) = self_close_tx(&lp, L, p.size, pf, pland, pland as u64, &long_kp());
    must("the long's false close, its own signature and bond", &t);
    assert_eq!(w.bond, 1_600 * KAS + DUST, "the bond is the take: the closer's payout at its close price and the payout floor");
    assert_eq!(p.take_of(p.size, CLOSE, L, pf), w.bond);
    let lw = live(&t, 0, pland as u64, &w);
    let (ft, s) = finalize_tx(&lw, pland, w_ as u64);
    must("finalize W later, uncontested", &ft);
    let Settlement::Close { long, short } = s else { panic!("{s:?}") };
    let short_fair = lp.value as i64 - p.long_at(E);
    let taken = short_fair - short;
    assert_eq!(long - w.refund, p.range_of(p.size), "uncontested, the long is paid the whole range");
    assert_eq!(taken, 800 * KAS);
    // E-liar: the take over every feed price (the short's value at bl is the whole pair) is at most kappa x the bond.
    let take_max = lp.value as i64 - short;
    assert!(take_max as f64 <= m.kappa() * w.bond as f64, "{take_max} > {}", w.bond);
    let refuted = lw.s.contested(pland, x(&keypair(70))).decided(false, pland + 1);
    let Settlement::Restore { defender, disputer, .. } = refuted.settlement(lw.value, pland) else { panic!() };
    assert_eq!((defender, disputer), (w.bond - w.bond / 5, w.bond / 5));
    let ev = liar_ev(taken, w.bond, PI);
    assert!(ev < 0.0);
    println!("a false close at the extreme: take {} KAS at the feed ({} over the range), bond {} KAS; break-even contest probability {:.1} %; at {:.0} % the liar's expected gain is {:.2} KAS", kas(taken), kas(take_max), kas(w.bond), 100.0 * taken as f64 / (taken + w.bond) as f64, PI * 100.0, ev / 1e8);
    // The contest must outweigh the bond by mu: 2,000.03 KAS; one sompi less is refused by the claim.
    let bar = lw.s.contest_bar();
    assert_eq!(bar, m.judge.need(w.bond).unwrap());
    refused("a contest whose stake does not outweigh the bond", &contest_tx(&lw, &gstake(&m, 70, bar as u64 - 1, 0, 0xa0), 70, pland as u64 + 1).0, 0);
    must("a contest by a stake of mu x the bond", &contest_tx(&lw, &gstake(&m, 70, bar as u64, 0, 0xa0), 70, pland as u64 + 1).0);
    // The short's mirror (a close at 1 sompi) posts the long's whole range too.
    let (t2, w2) = self_close_tx(&lp, S, p.size, 1, pland, pland as u64, &short_kp());
    must("the short's false close at 1 sompi", &t2);
    assert_eq!(w2.bond, 1_600 * KAS + DUST);
    // An honest close at the feed posts its own payout: 760.02 KAS.
    let (_, wh) = self_close_tx(&lp, L, p.size, E, pland, pland as u64, &long_kp());
    assert_eq!(wh.bond, 760 * KAS + DUST);
    // Discovery: the victim's watcher reads the claim from the transaction that spent its pair, and the trace holds.
    let found = kpf_protocol::oracle_build::claim_of_spend(&olive(&lp), &t.0).expect("the claim, from the spending transaction");
    assert_eq!(found.pending, w);
    assert_eq!((found.out, found.id), (0, lw.id.unwrap()));
    assert_eq!(found.trace.pair_in, lp.op);
    // A spend that is not a claim (an amend) is reported as no claim.
    let (at, _) = amend_tx(&lp, S, &short_kp(), 1_000, 600);
    assert!(kpf_protocol::oracle_build::claim_of_spend(&olive(&lp), &at.0).is_err());
    // Leverage and cover: the break-even never exceeds kappa / (1 + kappa) = 50 %.
    for lev in [2i64, 5, 10, 20] {
        let margin = q(p.size, E / lev, m.p.scale);
        let b = m.bond_for(q(p.size, 2 * E / lev, m.p.scale) + DUST);
        println!("  {lev}x: a false close at the extreme takes {} KAS for a bond of {} KAS: break-even {:.1} %", kas(margin), kas(b), 100.0 * margin as f64 / (margin + b) as f64);
        assert!(margin as f64 / (margin + b) as f64 <= 0.5);
    }
}

/// R12-F1 for the underwriter's liquidation (review 12's table: the same ratio). A false liquidation of the gold pair's
/// long at 75,000 while the feed is 80,000: it takes the long's 800 KAS of value at the feed (the whole part at most:
/// 1,600.20 KAS), and its bond is the part: 1,600.20 KAS. Refuted, 1,280.16 to the long and 320.04 to the disputer.
#[test]
fn r12_holds_a_false_liquidation_risks_its_whole_take() {
    let m = gold_market();
    let pland: i64 = 30_000_000;
    let p = gold_pair(&m, expiry_after(&m, pland, 2_000_000), 0);
    let lp = genesis_pair(p.clone(), p.floor() as u64, 0x6f, (pland - 1_000_000) as u64);
    let spec = ClaimSpec { kind: LIQ, side: L, n: p.size, p: 7_500_000_000_000, t0: pland, lock: pland as u64 };
    let (t, w) = propose_tx(&lp, &spec, &uw_kp(), None);
    must("the underwriter's false liquidation", &t);
    assert_eq!(w.bond, p.range_of(p.size) + m.p.carrier);
    assert_eq!(w.bond, 1_600 * KAS + 20_000_000);
    let take = p.long_at(E);
    assert!(lp.value as i64 <= w.bond, "the take over every feed price (the long's whole side) is at most the bond");
    let watcher = gstake(&m, 70, lp.s.pending_of(kit(), p.size, LIQ, L, spec.p, pland).unwrap().0.contest_bar() as u64, 0, 0xa9);
    let (s, _, _, _, _) = contest_and_resolve(&live(&t, 0, pland as u64, &w), &watcher, 70, pland as u64 + 1);
    let Settlement::Restore { defender, disputer, .. } = s else { panic!("{s:?}") };
    assert_eq!(defender + disputer, w.bond);
    assert!(liar_ev(take, w.bond, PI) < 0.0);
    println!("a false liquidation: take {} KAS at the feed, bond {} KAS: break-even {:.1} %; the honest underwriter posts {} KAS per liquidation for W", kas(take), kas(w.bond), 100.0 * take as f64 / (take + w.bond) as f64, kas(w.bond));
}

// ---------------------------------------------------------------- R12-F2: a false contest

/// R12-F2 (was `r12_bounded_a_false_contest_of_a_true_close_that_nobody_defends_takes_the_closers_bond`). A true close
/// (the long at the feed, its bond 760.02 KAS) contested by the counterparty: a stake of 100 KAS is refused, the opening
/// must outweigh the bond by mu (950.03 KAS). Undefended, NO wins and the short receives the bond (760.02 KAS) for a
/// stake that a defence would have taken (950.03 KAS): a false contest loses on average whenever the claim is defended
/// with probability above 760.02 / 1,710.05 = 44.4 %. Defended (YES with 1,187.54 KAS, need(950.03)), the close is upheld
/// and settled and the short's stake is forfeited to the defender's pool. The claimant's watcher finds the dispute from
/// the contest transaction (`dispute_of_contest`).
#[test]
fn r12_holds_a_false_contest_must_outweigh_the_bond_it_can_win() {
    let m = gold_market();
    let pland: i64 = 30_000_000;
    let p = gold_pair(&m, expiry_after(&m, pland, 2_000_000), 0);
    let lp = genesis_pair(p.clone(), p.floor() as u64, 0x71, (pland - 1_000_000) as u64);
    let (t, w) = self_close_tx(&lp, L, p.size, E, pland, pland as u64, &long_kp());
    must("the long's true close at the feed", &t);
    let lw = live(&t, 0, pland as u64, &w);
    refused("a contest with a 100 KAS stake (less than mu x the bond)", &contest_tx(&lw, &gstake(&m, 42, 100 * KAS as u64, 0, 0xa1), 42, pland as u64 + 1).0, 0);
    let bar = lw.s.contest_bar();
    assert_eq!(bar, m.judge.need(760 * KAS + DUST).unwrap());
    let short_stake = gstake(&m, 42, bar as u64, 0, 0xa1);
    let (s, _, r_daa, pool, receipt) = contest_and_resolve(&lw, &short_stake, 42, pland as u64 + 1);
    let Settlement::Restore { defender, disputer, part, .. } = s else { panic!("{s:?}") };
    assert_eq!(defender + disputer, w.bond);
    assert_eq!(part, p.restore_state(p.size), "the long is back in the pair");
    let (stx, _, pays) = settle_tx(&pool, &[receipt.clone()], r_daa + 10);
    must("the short's receipt wins the pool (NO led)", &stx);
    assert!(pays[0] >= short_stake.value);
    // E-false-contest: the gain if nobody defends is at most kappa x the loss if the claim is defended.
    let (gain, loss) = (defender + disputer, short_stake.value as i64);
    assert!(gain as f64 <= m.kappa() * loss as f64);
    assert!(liar_ev(gain, loss, PI) < 0.0);
    println!("a false contest of a true close: {} KAS if undefended against {} KAS lost if defended: break-even defence probability {:.1} %", kas(gain), kas(loss), 100.0 * gain as f64 / (gain + loss) as f64);
    // Defended: the long's YES deposit of need(950.03) aged 7 days before the claim; upheld, the short's stake lost.
    let (ct, w2, rc, dj) = contest_tx(&lw, &short_stake, 42, pland as u64 + 1);
    must("contest", &ct);
    // The closer's watcher reads the dispute from the contest transaction.
    let found = kpf_protocol::oracle_build::dispute_of_contest(&olive(&lw), &ct.0).expect("the dispute, from the contest transaction");
    assert_eq!((found.contested.clone(), found.dispute.clone(), found.receipt.clone()), (w2.clone(), dj.clone(), rc.clone()));
    assert_eq!((found.contested_out, found.receipt_out, found.dispute_out), (0, 1, 2));
    let need = m.judge.need(found.opener_value).unwrap();
    let (cw, r_short, ld) = (live(&ct, 0, pland as u64 + 1, &w2), live(&ct, 1, pland as u64 + 1, &rc), live(&ct, 2, pland as u64 + 1, &dj));
    let long_stake = gstake(&m, 41, need as u64, 0, 0xa2);
    let (dt, d2, rs) = deposit_tx(&ld, YES, &[(long_stake, 41)], pland as u64 + 10);
    must("the long's YES deposit", &dt);
    assert_eq!(d2.side, YES);
    let ld2 = live(&dt, 0, pland as u64 + 10, &d2);
    let r_long = live(&dt, 1, pland as u64 + 10, &rs[0]);
    let r2 = pland as u64 + 10 + m.judge.round as u64;
    let (xt, pool2, dw) = decide_tx(&ld2, &cw, r2);
    must("resolve and decide: upheld", &xt);
    let (ft, s) = finalize_tx(&live(&xt, 1, r2, &dw), pland, 0);
    must("finalize the upheld close", &ft);
    assert!(matches!(s, Settlement::Close { .. }));
    let (stx, _, pays) = settle_tx(&live(&xt, 0, r2, &pool2), &[r_short, r_long], r2 + 10);
    must("settle the pool", &stx);
    assert_eq!(pays[0], 0, "the short's stake is forfeited");
    println!("the defence needs {} KAS of aged stake (mu x the opening), and wins {} KAS of it less the burn", kas(need), kas(found.opener_value));
}

// ---------------------------------------------------------------- R12-F3: the quiet time

/// R12-F3 (was `r12_bounded_the_counterparty_restarts_the_quiet_time_of_a_close_every_minute`). A party's close needs no
/// quiet time: when the counterparty's amend lands first at the boundary, the closer re-signs its close on the amended
/// pair at once (sequence 0) and it is accepted; the counterparty's next amend must wait 60 s, so it cannot hold the
/// closer. Five rounds.
#[test]
fn r12_holds_the_counterpartys_amends_do_not_delay_a_close() {
    let m = gold_market();
    let quiet = m.p.quiet_daa as u64;
    let pland: i64 = 30_000_000;
    let p = gold_pair(&m, expiry_after(&m, pland, 1_000_000), 0);
    let mut cur = genesis_pair(p.clone(), p.floor() as u64, 0x72, (pland - 1_000_000) as u64);
    let mut now = cur.daa + quiet;
    for i in 0..5 {
        let (at, a) = amend_tx(&cur, S, &short_kp(), 1_000 + i, quiet);
        must("the short's amend at the boundary", &at);
        cur = live(&at, 0, now, &a);
        must("the long's close on the amended pair at once (no quiet time)", &close_seq(&cur, L, p.size, E, now as i64, now, &long_kp(), 0).0);
        refused("the short's next amend before the amended pair is quiet", &amend_tx(&cur, S, &short_kp(), 2_000 + i, quiet - 1).0, 0);
        now += quiet;
    }
    println!("the close is valid on every pair UTXO: the counterparty's amends delay it by nothing");
}

// ---------------------------------------------------------------- R12-F4, R12-F5: delay bought by a false close

/// R12-F4 (was `r12_bounded_a_false_close_racing_a_due_liquidation_buys_a_judge_round_for_its_bond`). The long of the gold
/// pair is below maintenance at the feed (75,000); its false close at the lowest price its maintenance rule accepts
/// (76,170.33) races the underwriter's due liquidation. Its bond is its payout at its close price: 378.97 KAS, at least
/// its value at its trigger (378.95 KAS) and so more than anything the delay can keep (its 300 KAS at the feed). Refuted
/// a round later (the bond to the short and the disputer) and liquidated: what the round is worth to it (E[n (f - bl)
/// 1{f >= trigger}] after 12 h, both volatilities) is below the bond, so the race is a loss even contested for sure, and
/// uncontested its break-even is at most 50 %.
#[test]
fn r12_holds_a_false_close_racing_a_due_liquidation_costs_more_than_the_delay_is_worth() {
    let m = gold_market();
    let f0 = 7_500_000_000_000i64;
    let pland: i64 = 30_000_000;
    let p = gold_pair(&m, expiry_after(&m, pland, 1_000_000), 0);
    let lp = genesis_pair(p.clone(), p.floor() as u64, 0x73, (pland - 1_000_000) as u64);
    assert!(p.long_liquidatable(f0) && !p.close_ok(L, f0));
    let liq = ClaimSpec { kind: LIQ, side: L, n: p.size, p: f0, t0: pland, lock: pland as u64 };
    must("the underwriter's true liquidation", &propose_tx(&lp, &liq, &uw_kp(), None).0);
    let pmin = lowest_close(&p);
    let (t, w) = self_close_tx(&lp, L, p.size, pmin, pland, pland as u64, &long_kp());
    must("the loser's false close from the same UTXO", &t);
    assert!(!true_at(pmin, f0, m.p.g_bps));
    let trig_value = q(p.size, p.trigger_of(L) - p.bl, m.p.scale);
    assert!(w.bond >= p.long_at(f0) && w.bond >= trig_value, "the bond {} covers the loser's value at the feed {} and at its trigger {trig_value}", w.bond, p.long_at(f0));
    let lw = live(&t, 0, pland as u64, &w);
    let watcher = gstake(&m, 70, lw.s.contest_bar() as u64, 0, 0xa3);
    let (s, ft, r_daa, _, _) = contest_and_resolve(&lw, &watcher, 70, pland as u64 + 1);
    let Settlement::Restore { part, defender, disputer, .. } = s else { panic!("{s:?}") };
    assert_eq!(defender + disputer, w.bond);
    let restored = live(&ft, 1, r_daa, &part);
    must("the liquidation from the restored part, at once", &propose_tx(&restored, &ClaimSpec { t0: r_daa as i64, lock: r_daa, ..liq }, &uw_kp(), None).0);
    let delay = r_daa as i64 - pland;
    let trig = p.trigger_of(L) as f64 / 1e8;
    for sigma in [0.15, 0.80] {
        for (name, start) in [("at 75,000", 75_000.0), ("at the trigger", trig)] {
            let kept = kept_after_delay(start, 72_000.0, trig, sigma, delay as f64 / 10.0, 0.1);
            let net = kept - w.bond as f64 / 1e8;
            println!("  {:.0} % a year, the feed {name}: the round keeps the loser {kept:.2} KAS in expectation; net of its bond {net:.2} KAS (contested for sure)", sigma * 100.0);
            assert!(net < 0.0);
        }
    }
    let gain = p.range_of(p.size) - p.long_at(f0);
    println!("the race: bond {} KAS (its value at the trigger {} KAS, at the feed {}); uncontested it would gain {} KAS: break-even {:.1} %", kas(w.bond), kas(trig_value), kas(p.long_at(f0)), kas(gain), 100.0 * (w.bond.min(gain)) as f64 / (gain + w.bond) as f64);
}

/// R12-F5 (was `r12_bounded_a_false_close_pending_across_the_expiry_leaves_the_part_unliquidatable`). The pair is not yet
/// renewed, the long below maintenance in the last step; its false close lands at X - 12 h + 100, is contested at once and
/// refuted after X. The restored part can be neither renewed nor liquidated (as before), but the false close cost the
/// long its bond (378.97 KAS): it keeps 337.70 KAS that the liquidation would have forfeited, a net of -41.27 KAS even
/// contested for sure. The underwriter that renews at the opening of the window is not exposed (asserted).
#[test]
fn r12_holds_a_false_close_across_the_expiry_costs_more_than_the_liquidation_it_escapes() {
    let m = gold_market();
    let (step, term, quiet, w_) = (m.bond.step, m.bond.term, m.p.quiet_daa as u64, m.p.challenge_daa as u64);
    let round = m.judge.round;
    let f0 = 7_500_000_000_000i64;
    let x0 = 10 * step;
    let p = gold_pair(&m, x0, 0);
    let lp = genesis_pair(p.clone(), p.floor() as u64, 0x74, (x0 - term) as u64);
    let sl = gold_slot(&m, 10_000 * KAS as u64);
    let at = (x0 - round + 100) as u64;
    let liq = |l: &LPair, d: u64| propose_tx(l, &ClaimSpec { kind: LIQ, side: L, n: p.size, p: f0, t0: d as i64, lock: d }, &uw_kp(), None).0;
    let (t, w) = self_close_tx(&lp, L, p.size, lowest_close(&p), at as i64, at, &long_kp());
    must("the loser's false close in the last round before X", &t);
    let lw = live(&t, 0, at, &w);
    let watcher = gstake(&m, 70, lw.s.contest_bar() as u64, 0, 0xa4);
    let (s, ft, r_daa, _, _) = contest_and_resolve(&lw, &watcher, 70, at + 1);
    assert!(r_daa as i64 > x0);
    let Settlement::Restore { part, .. } = s else { panic!("{s:?}") };
    let restored = live(&ft, 1, r_daa, &part);
    refused("the renewal of the part restored after X", &renew_at(&restored, &sl, r_daa).0, 0);
    refused("a liquidation of the part restored after X", &liq(&restored, r_daa), 0);
    let (st, sw) = self_close_tx(&Live { daa: r_daa, ..restored.clone() }, S, p.size, f0, (r_daa + quiet) as i64, r_daa + quiet, &short_kp());
    must("the short's own close at the feed", &st);
    let (sf, ss) = finalize_tx(&live(&st, 0, r_daa + quiet, &sw), (r_daa + quiet) as i64, w_);
    must("its finalize", &sf);
    let Settlement::Close { long, .. } = ss else { panic!() };
    let net = long - w.bond;
    println!("restored after X: the long keeps {} KAS (its value at the feed {}), for a bond of {} KAS it lost: net {} KAS contested for sure", kas(long), kas(p.long_at(f0)), kas(w.bond), kas(net));
    assert!(net < 0, "the escape costs more than it keeps");
    // Renewed at the opening of the window: the liquidation from the renewed pair is valid.
    let (rt, r2, _) = renew_at(&lp, &sl, (x0 - step) as u64);
    must("an on-time renewal at X - step", &rt);
    must("the liquidation from the renewed pair", &liq(&live(&rt, 0, (x0 - step) as u64, &r2), at));
}

// ---------------------------------------------------------------- R12-F6: stakes used up

/// R12-F6 (was `r12_bounded_a_contest_uses_up_an_aged_stake_for_the_stake_age`). A contest still uses up its stake for
/// the stake age (the stake comes back from the pool as a fresh UTXO; carrying its age in the state would let a genesis
/// forge it, 30.3), but each false close the attacker loses pays the victim the whole bond, at least the next close's
/// take: on the gold pair a false close at the extreme takes 800 KAS and each refuted one pays the short 1,600.02 KAS, so
/// the attacker's net after k refuted closes and one that stands is 800 - 1,600.02 k KAS, negative for every k >= 1.
#[test]
fn r12_holds_an_attacker_pays_more_than_it_takes_while_stakes_regain_their_age() {
    let m = gold_market();
    let pland: i64 = 30_000_000;
    let p = gold_pair(&m, expiry_after(&m, pland, 2_000_000), 0);
    let lp = genesis_pair(p.clone(), p.floor() as u64, 0x75, (pland - 1_000_000) as u64);
    let g = m.p.g_bps;
    let pf = ((p.bs as i128 * 10_000 + (10_000 - g as i128) - 1) / (10_000 - g as i128)) as i64;
    let (t, w) = self_close_tx(&lp, L, p.size, pf, pland, pland as u64, &long_kp());
    must("false close 1", &t);
    let bar = w.contest_bar() as u64;
    let s1 = gstake(&m, 70, bar, 0, 0xa5);
    let (s, ft, r_daa, pool, receipt) = contest_and_resolve(&live(&t, 0, pland as u64, &w), &s1, 70, pland as u64 + 1);
    let Settlement::Restore { part, defender, disputer, .. } = s else { panic!() };
    let (stx, _, _) = settle_tx(&pool, &[receipt], r_daa + 10);
    must("the pool pays the watcher", &stx);
    let back = live(&stx, 1, r_daa + 10, &Js::free(x(&keypair(70)), m.judge_market()));
    let restored = live(&ft, 1, r_daa, &part);
    let at = r_daa + 10;
    let (t2, w2) = self_close_tx(&Live { daa: r_daa + 10, ..restored }, L, p.size, pf, at as i64, at, &long_kp());
    must("false close 2, at once after the restore (no quiet time)", &t2);
    let lw2 = live(&t2, 0, at, &w2);
    refused("a contest with the stake that came back from the pool (its age restarted)", &contest_tx(&lw2, &back, 70, at + 1).0, 1);
    must("a contest with a second stake bonded 7 days before", &contest_tx(&lw2, &gstake(&m, 70, bar, 0, 0xa6), 70, at + 1).0);
    // The take at the feed of a false close that stands: the short's value at the feed less the carrier it keeps.
    let take = lp.value as i64 - p.long_at(E) - m.p.carrier;
    assert_eq!(take, 800 * KAS);
    let paid = defender + disputer;
    for k in 1..=3 {
        let net = take - k * paid;
        println!("  after {k} refuted false close(s) and one that stands: the attacker's net {} KAS", kas(net));
        assert!(net < 0);
    }
    let period = m.judge.age + m.judge.round;
    println!("a stake is out for {} DAA ({:.1} days) per contest; the attacker can repeat every {} DAA ({:.2} h), each time for a bond of {} KAS", period, period as f64 / 864_000.0, at - pland as u64, (at - pland as u64) as f64 / 36_000.0, kas(w.bond));
}

// ---------------------------------------------------------------- R12-F7, R12-F8 (Low)

/// R12-F7 (was `r12_bounded_a_late_contest_delays_a_true_close_for_its_fees`). At P + W the finalize and a contest are
/// both valid on the pending part; the late contest lands. The contested part is finalized at once, as if uncontested
/// (the close settles at P + W), leaving a husk of the contested state for the dispute; the dispute resolves against the
/// husk a round later, the decided husk pays nothing, and the late contester's stake comes back from its pool.
#[test]
fn r12_holds_a_late_contest_delays_nothing() {
    let m = gold_market();
    let w_ = m.p.challenge_daa as u64;
    let pland: i64 = 30_000_000;
    let p = gold_pair(&m, expiry_after(&m, pland, 2_000_000), 0);
    let lp = genesis_pair(p.clone(), p.floor() as u64, 0x76, (pland - 1_000_000) as u64);
    let (t, w) = self_close_tx(&lp, L, p.size, E, pland, pland as u64, &long_kp());
    must("the long's true close", &t);
    let lw = live(&t, 0, pland as u64, &w);
    let st = gstake(&m, 42, lw.s.contest_bar() as u64, 0, 0xa7);
    let c = pland as u64 + w_;
    let (ct, w2, rc, dj) = contest_tx(&lw, &st, 42, c);
    must("a late contest at P + W (racing the finalize)", &ct);
    let (cw, r0, ld) = (live(&ct, 0, c, &w2), live(&ct, 1, c, &rc), live(&ct, 2, c, &dj));
    refused("a finalize of a contest in time is not a late finalize", &late_finalize_tx(&live(&contest_tx(&lw, &st, 42, c - 1).0, 0, c - 1, &w2)).0, 0);
    let (lt, s, hi) = late_finalize_tx(&cw);
    must("the late-contested close finalized at once", &lt);
    assert!(matches!(s, Settlement::Close { .. }), "settled as if uncontested: {s:?}");
    let husk = live(&lt, hi, c, &cw.s);
    let r = c + m.judge.round as u64;
    let (dt, pool, dw) = decide_tx(&ld, &husk, r);
    must("the dispute resolves against the husk", &dt);
    refused("the decided husk pays nothing", &finalize_tx(&live(&dt, 1, r, &dw), dw.clock, 0).0, 0);
    refused("the undecided husk pays nothing either", &late_finalize_tx(&husk).0, 0);
    let (stx, _, pays) = settle_tx(&live(&dt, 0, r, &pool), &[r0], r + 10);
    must("the late contester's pool", &stx);
    assert!(pays[0] >= st.value);
    println!("a late contest: the close settles at P + W ({} DAA), the contester's stake returns a round later", w_);
}

/// R12-F8 (was `r12_bounded_a_void_liquidation_freezes_and_unlists_the_pair_for_free_once_a_term`). A liquidation landing
/// one DAA after its last valid landing is void: frozen W, both listings cleared, once per term; the defender is now paid
/// the void fee (the keeper fee floor, 0.1 KAS, which covers its relistings) and the underwriter gets the rest of its
/// bond back.
#[test]
fn r12_holds_a_void_liquidation_pays_the_party_it_froze() {
    let m = gold_market();
    let w_ = m.p.challenge_daa as u64;
    let x0 = 10 * m.bond.step;
    let mut p = gold_pair(&m, x0, 0);
    p.long_ask = 8_100_000_000_000;
    p.short_bid = 7_900_000_000_000;
    let last = OPending::last_valid_landing(&m, x0);
    let lp = genesis_pair(p.clone(), p.floor() as u64, 0x77, (last - 10) as u64);
    let spec = ClaimSpec { kind: LIQ, side: L, n: p.size, p: 7_500_000_000_000, t0: last - 10, lock: (last - 10) as u64 };
    let lw = proposed(&lp, &spec, (last + 1) as u64);
    let (ft, s) = finalize_tx(&lw, last + 1, w_);
    must("finalize the void liquidation", &ft);
    let Settlement::Restore { part, proposer, defender, .. } = s else { panic!("{s:?}") };
    assert_eq!((defender, proposer), (m.void_fee(lw.s.bond), lw.s.bond - m.void_fee(lw.s.bond)));
    assert_eq!(defender, m.p.keeper_fee_min);
    assert!(defender >= 2 * 3_300_000, "the void fee covers two relistings at the documented amend fee");
    assert_eq!((part.long_ask, part.short_bid), (0, 0), "both listings cleared");
    // The fee goes to the defender, not to the underwriter: one sompi more to the underwriter is refused.
    let mut h = ft.clone();
    h.0.outputs[0].value += 1;
    let last_out = h.0.outputs.len() - 1;
    h.0.outputs[last_out].value -= 1;
    h.0.finalize();
    refused("the void fee short by one sompi", &h, 0);
    let restored = live(&ft, 1, (last + 1) as u64 + w_, &part);
    refused("a second liquidation from the restored part", &propose_tx(&restored, &ClaimSpec { t0: last + 2_000, lock: (last + 2_000) as u64, ..spec }, &uw_kp(), None).0, 0);
}

// ---------------------------------------------------------------- rules that hold (lead 1, lead 5)

/// Lead 1: the maintenance rule of a party's own close at its edges, on a whole pair, a split part and a cured part: the
/// lowest accepted long price and the highest accepted short price are accepted, one sompi beyond is refused by the
/// script; at the lowest accepted price the long is paid at a close price at which it is not below maintenance, so no
/// true liquidation of that side coexists with a true close (the lowest price true at the feed f = c triggers nothing).
/// A close signed by the other party is refused.
#[test]
fn r12_holds_the_close_maintenance_rule_at_its_edges() {
    let m = gold_market();
    let pland: i64 = 30_000_000;
    let p = gold_pair(&m, expiry_after(&m, pland, 1_000_000), 0);
    let lp = genesis_pair(p.clone(), p.floor() as u64, 0x78, (pland - 1_000_000) as u64);
    let g = m.p.g_bps;
    for n in [p.size, p.size / 2] {
        let lo = lowest_close(&p);
        must(&format!("the long's close of {n} at the lowest accepted price"), &close_seq(&lp, L, n, lo, pland, pland as u64, &long_kp(), 0).0);
        refused("one sompi lower", &self_close_tx(&lp, L, n, lo - 1, pland, pland as u64, &long_kp()).0, 0);
        let hi = highest_short_close(&p);
        must("the short's close at the highest accepted price", &close_seq(&lp, S, n, hi, pland, pland as u64, &short_kp(), 0).0);
        refused("one sompi higher", &self_close_tx(&lp, S, n, hi + 1, pland, pland as u64, &short_kp()).0, 0);
        // A true close at lo needs the feed f >= lo (1 - g) >= c; the lowest price true there does not liquidate.
        let c = (lo as i128 * (10_000 - g as i128) / 10_000) as i64;
        let lowest_true = ((c as i128 * 10_000 + 10_000 + g as i128 - 1) / (10_000 + g as i128)) as i64;
        assert!(!p.long_liquidatable(lowest_true) && !p.long_liquidatable(c));
        refused("a close of the long signed by the short", &self_close_tx(&lp, L, n, E, pland, pland as u64, &short_kp()).0, 0);
    }
    // After a cure: the long's bound is lower, so is its lowest close.
    let lw = proposed(&lp, &ClaimSpec { kind: LIQ, side: L, n: p.size, p: 7_500_000_000_000, t0: pland, lock: pland as u64 }, pland as u64);
    let (ct, cured) = cure_tx(&lw, &long_kp());
    must("cure", &ct);
    let lc = live(&ct, 1, pland as u64 + 1, &cured);
    let lo = lowest_close(&cured);
    assert!(lo < lowest_close(&p));
    must("the cured long's close at its lowest price, at once after the cure", &close_seq(&lc, L, cured.size, lo, pland, pland as u64, &long_kp(), 0).0);
    refused("one sompi lower", &self_close_tx(&lc, L, cured.size, lo - 1, pland, pland as u64, &long_kp()).0, 0);
}

/// Lead 5 (R7 in spirit, with the new close): two pairs of one state, both closed by their (common) long into ONE pending
/// output. The pending part names the outpoint of the pair input that proposed it (its maker): the second pair's input
/// computes another script and is refused, so no builder keeps a second pair's value.
#[test]
fn r12_holds_two_pairs_never_close_into_one_pending_part() {
    let m = gold_market();
    let pland: i64 = 30_000_000;
    let p = gold_pair(&m, expiry_after(&m, pland, 1_000_000), 0);
    let (a, b) = (genesis_pair(p.clone(), p.floor() as u64, 0x79, 1_000), genesis_pair(p.clone(), p.floor() as u64, 0x7a, 1_000));
    let k = kit();
    let (w, fb) = p.pending_of(k, p.size, CLOSE, L, E, pland).unwrap();
    let wa = w.made_by(&a.op);
    let args = || vec![iv(p.size), iv(CLOSE), iv(L), iv(E), iv(pland), iv(1), Arg::Sig(long_kp()), iv(fb), iv(0), bv(&k.pending.prefix), bv(&k.pending.suffix)];
    let ins = vec![pair_in(&a, "propose", args()), pair_in(&b, "propose", args()), key_in(uop(0x7b, 0), 10_000 * KAS as u64, 0, &long_kp())];
    let mut outs = vec![out(p.pending_value(a.value, &wa) as u64, pend_spk(&wa), None), out(9_000 * KAS as u64, p2pk_spk(&long_kp()), None)];
    place(&mut outs, 0, 0, a.op, a.id.unwrap(), Lineage::Fresh);
    let t = build_ext(&ins, outs, pland as u64, &[0, 0, 0]);
    let v = verdicts(&t);
    assert!(v[0] && !v[1], "the first pair accepts its own pending part, the second refuses it: {v:?}");
}

/// Lead 5 (R10, R11-F7 in spirit): a partial close is a split, and keeps the part floor: on the 1-unit pair at 1 KAS a
/// unit, 10x (each side's 0.1 KAS), a close of 0.19 unit or of half is refused; on the gold pair a close of 0.01 oz is
/// accepted (80 KAS of each side in the smaller piece), and its bond is the take of that piece alone (no split shrinks a
/// claim's bond below its pieces' takes).
#[test]
fn r12_holds_a_partial_close_keeps_the_part_floor() {
    let m = gold_market();
    let sc = m.p.scale;
    let pland: i64 = 30_000_000;
    let small = OPair { size: sc, bl: 90_000_000, bs: 110_000_000, entry: 100_000_000, b: OBinding { cover_rate: 20_000_000, ..gold_pair(&m, 0, 0).b }, ..gold_pair(&m, expiry_after(&m, pland, 1_000_000), 0) };
    let lp = genesis_pair(small.clone(), small.floor() as u64, 0x7c, 1_000);
    for n in [19_000_000i64, 50_000_000] {
        assert!(!small.split_ok(n));
        refused(&format!("a close of {n} base units"), &self_close_tx(&lp, L, n, 100_000_000, pland, pland as u64, &long_kp()).0, 0);
    }
    let g = gold_pair(&m, expiry_after(&m, pland, 1_000_000), 0);
    let lg = genesis_pair(g.clone(), g.floor() as u64, 0x7d, 1_000);
    let (t, w) = self_close_tx(&lg, L, 1_000_000, E, pland, pland as u64, &long_kp());
    must("a close of 0.01 oz of the gold pair", &t);
    assert_eq!(w.bond, 76 * KAS + DUST, "the piece's own take");
    let whole = g.take_of(g.size, CLOSE, L, E);
    let pieces: i64 = (0..10).map(|_| g.take_of(g.size / 10, CLOSE, L, E)).sum();
    assert!(pieces >= whole, "ten pieces post at least the whole's bond: {pieces} against {whole}");
}

/// Lead 5 (R6 in spirit): the verdict of a dispute of another covenant id cannot decide a contested close.
#[test]
fn r12_holds_a_verdict_of_another_dispute_cannot_decide_a_close() {
    let m = gold_market();
    let pland: i64 = 30_000_000;
    let p = gold_pair(&m, expiry_after(&m, pland, 2_000_000), 0);
    let lp = genesis_pair(p.clone(), p.floor() as u64, 0x7e, 1_000);
    let (t, w) = self_close_tx(&lp, L, p.size, E + 1_000_000_000_000, pland, pland as u64, &long_kp());
    must("a false close", &t);
    let lw = live(&t, 0, pland as u64, &w);
    let st = gstake(&m, 70, lw.s.contest_bar() as u64, 0, 0xa8);
    let (ct, w2, _, dj) = contest_tx(&lw, &st, 70, pland as u64 + 1);
    must("contest", &ct);
    let (cw, ld) = (live(&ct, 0, pland as u64 + 1, &w2), live(&ct, 2, pland as u64 + 1, &dj));
    let mut fake = ld.clone();
    fake.id = Some(Hash::from_bytes([0xdd; 32]));
    fake.op = outpoint(0xdd);
    let r = pland as u64 + 1 + m.judge.round as u64;
    not_accepted("a verdict from a dispute of another id", &decide_tx(&fake, &cw, r).0);
    must("its own dispute's verdict", &decide_tx(&ld, &cw, r).0);
}

// ---------------------------------------------------------------- lead 6: the honest life, with the tool's builders

mod life {
    use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
    use kpf_protocol::bond::Bond;
    use kpf_protocol::judge::{Js, NO, YES};
    use kpf_protocol::oracle::*;
    use kpf_protocol::oracle_build::*;
    use kpf_protocol::state::{LONG, SHORT};
    use kpf_protocol::tx::{pubkey_of, KeySet, KeyUtxo, MIN_FEE_RATE};

    const KAS: u64 = 100_000_000;

    pub struct Chain {
        n: u32,
        pub keys: KeySet,
        pub fees: Vec<(String, u64)>,
    }

    impl Chain {
        pub fn new(seeds: &[u8]) -> Chain {
            let mut keys = KeySet::new();
            for s in seeds {
                keys.add_secret(&[*s; 32]).unwrap();
            }
            Chain { n: 0, keys, fees: vec![] }
        }
        pub fn mint(&mut self, key: [u8; 32], sompi: u64) -> KeyUtxo {
            self.n += 1;
            let mut b = [0x7du8; 32];
            b[..4].copy_from_slice(&self.n.to_le_bytes());
            KeyUtxo { outpoint: TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }, amount: sompi, daa: 0, key }
        }
        pub fn sign(&mut self, name: &str, b: kpf_protocol::error::Result<OBuilt>) -> OSigned {
            let b = b.unwrap_or_else(|e| panic!("{name}: the builder refuses: {e}"));
            let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{name}: {e}"));
            let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
            assert!(v.is_ok(), "{name}: {:?}", v.errors());
            self.fees.push((name.into(), sg.fee));
            sg
        }
    }

    pub fn k(s: u8) -> [u8; 32] {
        pubkey_of(&[s; 32]).unwrap()
    }

    fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
        let o = &sg.tx.outputs[i];
        OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
    }

    fn made(sg: &OSigned, i: usize) -> OObj {
        sg.created.iter().find(|(j, _, _)| *j == i).unwrap_or_else(|| panic!("no object at output {i}")).1.clone()
    }

    /// Two pairs of 0.1 oz of the gold pair: A, whose underwriter disappears right after the open (it never renews,
    /// vouches or answers): its long closes half of its side at the feed before the expiry, its short the rest after
    /// the expiry; B, whose long closes at the feed and whose short contests that true close with its own aged stake
    /// (outweighing the close's bond by mu); the long's watcher finds the dispute from the contest transaction and the
    /// long defends with a YES deposit of its own aged stake; upheld, settled; the pool pays the long the short's stake
    /// less the burn. The victim's side: the short's watcher finds the long's close from the transaction that spent the
    /// pair. Returns the fees.
    pub fn run() -> Vec<(String, u64)> {
        let (lk, sk, uk, ek) = (k(41), k(42), k(31), k(60));
        let mut c = Chain::new(&[41, 42, 31, 60]);
        let r = MIN_FEE_RATE;
        let m = super::gold_market();
        let jm = m.judge_market();
        let round = m.judge.round as u64;
        let sc = m.p.scale;
        let e = super::E;
        // The stakes: the short's must outweigh a close's bond (760.02 KAS) by mu, the long's the short's by mu.
        let f = c.mint(lk, 1_301 * KAS);
        let sg = c.sign("the long bonds a 1,300 KAS judge stake", create_stake(&m, lk, 1_300 * KAS, &[f], &lk, r));
        let lstake = nth(&sg, 1, Js::free(lk, jm), 0);
        let f = c.mint(sk, 1_001 * KAS);
        let sg = c.sign("the short bonds a 1,000 KAS judge stake", create_stake(&m, sk, 1_000 * KAS, &[f], &sk, r));
        let sstake = nth(&sg, 1, Js::free(sk, jm), 0);
        let f = c.mint(uk, 10_001 * KAS);
        let sg = c.sign("the underwriter bonds a 10,000 KAS slot", create_slot(&m, uk, 10_000 * KAS, 0, &[f], &uk, r));
        let mut slot = nth(&sg, 1, Bond::new(uk, m.bond_market(), 0), 0);
        let base = |side: i64, owner: [u8; 32]| OOpen {
            m,
            side,
            owner,
            size_left: 2 * sc / 10,
            limit: e,
            my_rate: 800_000_000_000,
            min_counter_rate: 0,
            min_fill: sc / 10,
            tip: 0,
            active_from: 0,
            expiry_daa: 1_000_000_000,
            uw_accept: slot.idb(),
            prem_max: 0,
        };
        let (lo, so) = (base(LONG, lk), base(SHORT, sk));
        let esc = |o: &OOpen| o.fill_spend(o.size_left, o.prem_max) as u64 + KAS;
        let f = c.mint(lk, esc(&lo) + KAS);
        let sg = c.sign("long order, 0.2 oz at 80,000, 10x", create_order(&lo, esc(&lo), &[f], &lk, r));
        let mut lorder = nth(&sg, 1, lo.clone(), 1_000);
        let f = c.mint(sk, esc(&so) + KAS);
        let sg = c.sign("short order, 0.2 oz at 80,000, 10x", create_order(&so, esc(&so), &[f], &sk, r));
        let mut sorder = nth(&sg, 1, so.clone(), 1_000);
        let x_ = 9 * m.bond.step;
        let mut pairs = vec![];
        for i in 0..2u64 {
            let lock = 2_000_000 + 700 * i;
            let terms = OpenTerms { n: sc / 10, x: e, cover_rate: 2_000_000_000_000, premium: 0, expiry: x_, lock };
            let f = c.mint(ek, 10 * KAS);
            let (b, _) = open(&lorder, &sorder, &slot, &terms, &[f], &ek, r).unwrap_or_else(|er| panic!("fill {i}: {er}"));
            let sg = c.sign(&format!("open, fill {} of 2 (0.1 oz)", i + 1), Ok(b));
            let OObj::Pair(p) = made(&sg, 2) else { panic!() };
            pairs.push(nth(&sg, 2, p, lock));
            let OObj::Slot(b) = made(&sg, 3) else { panic!() };
            slot = nth(&sg, 3, b, lock);
            if i == 0 {
                let OObj::Order(o) = made(&sg, 0) else { panic!() };
                lorder = nth(&sg, 0, o, lock);
                let OObj::Order(o) = made(&sg, 1) else { panic!() };
                sorder = nth(&sg, 1, o, lock);
            }
        }
        let (a, b) = (pairs[0].clone(), pairs[1].clone());
        // A: the underwriter is gone. The long closes half of its side at the feed before the expiry.
        let t1 = 10_000_000u64;
        let half = a.s.size / 2;
        let f = c.mint(lk, 1_000 * KAS);
        let (bb, w) = propose_close(&a, LONG, half, e, t1 as i64, &[f], &lk, r).unwrap();
        let sg = c.sign("A: the long closes half its side at the feed (underwriter gone)", Ok(bb));
        // The short's watcher finds the close from the transaction that spent the pair.
        let found = claim_of_spend(&a, &sg.tx).expect("the close, from the spending transaction");
        assert_eq!(found.pending, w);
        let pend = nth(&sg, 0, w, t1);
        let rest = nth(&sg, 1, a.s.rest_of(a.s.size - half), t1);
        let f = c.mint(ek, 10 * KAS);
        let (bb, s) = finalize(&OLive { daa: t1, ..pend.clone() }, &[f], &ek, r).unwrap();
        let Settlement::Close { long, short } = s else { panic!() };
        assert_eq!(long - pend.s.refund, kpf_protocol::payoff::q(half, pend.s.close_price() - a.s.bl, sc, 0));
        assert_eq!(short, kpf_protocol::payoff::q(half, a.s.bs - pend.s.close_price(), sc, 0));
        c.sign("A: finalize the long's close, W later", Ok(bb));
        // The short closes the rest after the expiry (the cover has lapsed; the close is valid at any time).
        let t2 = x_ as u64 + 1_000;
        let f = c.mint(sk, 1_000 * KAS);
        let (bb, w) = propose_close(&OLive { daa: t1, ..rest }, SHORT, a.s.size - half, e, t2 as i64, &[f], &sk, r).unwrap();
        let sg = c.sign("A: the short closes the rest at the feed after the expiry", Ok(bb));
        let pend = nth(&sg, 0, w, t2);
        let f = c.mint(ek, 10 * KAS);
        let (bb, s) = finalize(&pend, &[f], &ek, r).unwrap();
        assert!(matches!(s, Settlement::Close { .. }));
        c.sign("A: finalize the short's close", Ok(bb));
        // B: the long closes at the feed; the short contests the true close; the long finds the dispute and defends.
        let t3 = 12_000_000u64;
        let f = c.mint(lk, 1_000 * KAS);
        let (bb, w) = propose_close(&b, LONG, b.s.size, e, t3 as i64, &[f], &lk, r).unwrap();
        let sg = c.sign("B: the long closes at the feed", Ok(bb));
        let pend = nth(&sg, 0, w, t3);
        let small = OLive { value: 100 * KAS, ..sstake.clone() };
        let f = c.mint(ek, 10 * KAS);
        assert!(contest(&pend, &small, 50_000_000, &[f], &ek, r, &Trust::Untraced).is_err(), "a 100 KAS stake does not outweigh the close's bond");
        let f = c.mint(ek, 10 * KAS);
        let (bb, cw, d) = contest(&pend, &sstake, 50_000_000, &[f], &ek, r, &Trust::Untraced).unwrap();
        let sg = c.sign("B: the short contests the true close (false)", Ok(bb));
        let found = dispute_of_contest(&pend, &sg.tx).expect("the dispute, from the contest transaction");
        assert_eq!((found.contested.clone(), found.dispute.clone()), (cw.clone(), d.clone()));
        let (cpart, dispute) = (nth(&sg, 0, cw, t3 + 1), nth(&sg, 2, d, t3 + 1));
        let r_short = nth(&sg, 1, Js::receipt(sk, jm, NO, sstake.value as i64, 0, t3 as i64), t3 + 1);
        let f = c.mint(ek, 10 * KAS);
        let (bb, d2) = deposit(&dispute, YES, &[lstake.clone()], &[f], &ek, r, &Trust::Untraced).unwrap();
        let sg = c.sign("B: the long defends its close (YES, 1,300 KAS)", Ok(bb));
        assert_eq!(d2.side, YES);
        let dispute = nth(&sg, 0, d2, t3 + 2);
        let r_long = nth(&sg, 1, Js::receipt(lk, jm, YES, lstake.value as i64, 0, t3 as i64), t3 + 2);
        let f = c.mint(ek, 10 * KAS);
        let (bb, dw, pool) = decide(&dispute, &cpart, &[f], &ek, r).unwrap();
        assert_eq!(dw.status, UPHELD);
        let at = t3 + 2 + round;
        let sg = c.sign("B: resolve, upheld", Ok(bb));
        let (decided, pool) = (nth(&sg, 1, dw, at), nth(&sg, 0, pool, at));
        let f = c.mint(ek, 10 * KAS);
        let (bb, s) = finalize(&decided, &[f], &ek, r).unwrap();
        let Settlement::Close { long, .. } = s else { panic!("{s:?}") };
        assert_eq!(long - decided.s.refund, kpf_protocol::payoff::q(b.s.size, decided.s.close_price() - b.s.bl, sc, 0));
        c.sign("B: finalize the upheld close", Ok(bb));
        let f = c.mint(ek, 10 * KAS);
        let (bb, p2) = pool_settle(&pool, &[r_short, r_long], &[f], &ek, r).unwrap();
        let sg = c.sign("B: settle the pool (the short's stake forfeited)", Ok(bb));
        let won = sg.tx.outputs[2].value;
        assert!(won > lstake.value + 800 * KAS, "the long wins the short's stake less the burn: {won}");
        let _ = c.sign("B: close the pool", pool_close(&nth(&sg, 0, p2, at + 10), &ek, r));
        c.fees
    }
}

/// Lead 6: the honest life with the defaults and exits of review 12, every transaction built by the tool's builders on
/// the pinned artifacts, signed and passed through `verify::verify`: both parties of one pair exit by their own closes
/// while its underwriter has disappeared after the open (half before the expiry, the rest after it), the short's watcher
/// reading the long's close from the transaction that spent the pair; on the other pair the long's true close is
/// contested falsely by the short with a stake outweighing the bond, the long's watcher reads the dispute from the
/// contest transaction, the long defends it, the claim is upheld and settled, and the pool pays the long. Every fee is
/// printed against the documented one (30.5).
#[test]
fn r12_holds_the_honest_life_with_own_closes_a_defended_close_and_a_vanished_underwriter() {
    let fees = life::run();
    let doc = [("closes", 4_100_000u64), ("open", 9_940_000), ("finalize", 1_100_000), ("contest", 3_100_000), ("defends", 4_000_000), ("resolve", 3_100_000), ("settle the pool", 5_940_000), ("close the pool", 2_020_000)];
    for (name, fee) in &fees {
        let d = doc.iter().find(|(k, _)| name.contains(k)).map(|(_, v)| *v);
        println!("{name}: {} KAS{}", kas(*fee as i64), d.map(|v| format!(" (documented {})", kas(v as i64))).unwrap_or_default());
        if let Some(v) = d {
            assert!(*fee <= 2 * v, "{name}: {fee} sompi, more than twice the documented {v}");
        }
    }
}
