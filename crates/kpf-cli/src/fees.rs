//! The network fee of a transaction bound to a time (docs/DESIGN-STEP3-OFFERED.md, "As built, part B"; docs/LIVE-35.md,
//! its first note: a right statement paid 100 sompi a gram on a busy node, landed 802 DAA after its time against a max
//! delay of 100, and lost its whole bond to a void).
//!
//! The node's estimate (rusty-kaspa v2.1.0 `getFeeEstimate`) is a list of buckets, each a feerate and the seconds a
//! transaction that pays it is estimated to wait for a block: the priority bucket first, then the normal buckets (the
//! first of them within a minute), then the low ones (the first within an hour), from the dearest to the cheapest. A
//! feerate is sompi a gram of the mass a block counts: the largest of the compute mass, the storage mass and the
//! transient mass, each normalized to the block's compute limit (`MutableTransaction::calculated_feerate`,
//! `Mass::normalized_max`; at the limits of 500,000, 500,000 and 1,000,000 the storage mass counts whole and the
//! transient mass half). That is the mass `FeeMode::Priority` pays on (`MassReport::priority_mass`). The relay floor,
//! `FeeMode::Relay`, is charged on the compute mass alone, which a block does not rank by where the storage mass is
//! the larger: live run 35's registry paid 1.65 sompi a gram of what a block counts and waited five minutes.
//!
//! What is paid (`pick`): the cheapest bucket whose estimate is within half the time the transaction has, so that it
//! lands well inside it; where none is, the fastest; and where even the fastest is estimated past the whole time, a
//! transaction that loses where it lands late (a statement, a dispute) is refused unless `--force`. `--fee-rate N` pays
//! N in place of the estimate; `--fee-max KAS` (1 KAS where it is not said) refuses a fee above it, and only a larger
//! `--fee-max` lifts it (review T35-6: `--force` does not). A transaction whose time is already past is refused, and
//! `--force` sends it only where it is no statement (a statement past its max delay lands void). A node that gives no
//! estimate leaves a transaction that loses where it lands late unpriced: it is refused unless `--fee-rate`.
//! Without a node nothing is asked and the fee is as before: the relay floor (or `--fee-rate`) of the compute mass.
//!
//! A transaction whose late landing loses nothing is signed at the relay floor of its compute mass (or `--fee-rate`)
//! whatever the node says (`sign_floor`, review T35-1): a void (no dispute takes a late statement, so it races only
//! another void, and a void that does not land costs nothing) and a dismiss (a late dispute is never lapsed; an answer
//! may come first, and then the dismiss does not land and costs nothing).
//!
//! Taken from KOB (`vendor/kob`: `kob-protocol/src/fee_estimate.rs`, `kobd/src/fee.rs`): the reading of the answer
//! (the priority bucket required, an empty list of normal or low buckets left out), the rate as the ceiling of the
//! bucket's feerate and never below the relay floor of 100, the storage-inclusive fee mode of a transaction a block
//! must take soon, and a cap on what one transaction pays (KOB's `--fee-max-tx-kas`, 1 KAS). KOB picks a bucket by a
//! job's urgency (priority, normal or low); here the bucket is picked by the time the transaction has.

use kpf_protocol::oracle_build::{OBuilt, OSigned};
use kpf_protocol::tx::{FeeMode, KeySet, MIN_FEE_RATE};
use serde_json::{json, Value};

use crate::args::{fmt_kas, Args};
use crate::cmds::{e, R};
use crate::node::{Node, Transport, WsTransport};

/// The seconds within which a loop's send bound to no time is to land (`sign_due`).
const DUE_SECONDS: f64 = 30.0;
/// DAA a second on testnet-10.
const DAA_PER_SECOND: f64 = 10.0;
/// The least a statement is priced before its time and max delay: about three seconds, for its signing, its sending and
/// the block that lands it (live run 39 on testnet-10: priced 15 DAA before, landed 7 DAA after).
pub const STATEMENT_MARGIN_DAA: i64 = 30;

/// What one transaction pays at the most where `--fee-max` is not said (KOB's `--fee-max-tx-kas`), sompi.
pub const FEE_MAX_DEFAULT: u64 = 100_000_000;

/// One bucket of the node's estimate: sompi a gram of the mass a block counts, and the seconds it is estimated to
/// wait for a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bucket {
    pub feerate: f64,
    pub seconds: f64,
}

/// The node's estimate: its buckets as it gives them (the priority bucket, the normal ones, the low ones).
#[derive(Clone, Debug, PartialEq)]
pub struct Estimate {
    pub buckets: Vec<Bucket>,
}

impl Estimate {
    /// A `getFeeEstimate` answer, or its inner `estimate`: `{"priorityBucket": {"feerate", "estimatedSeconds"},
    /// "normalBuckets": [...], "lowBuckets": [...]}`. The priority bucket is required; every feerate is a positive
    /// number and every estimate a number of seconds not below nothing.
    pub fn parse(v: &Value) -> Result<Estimate, String> {
        let e = v.get("estimate").unwrap_or(v);
        let bucket = |b: &Value, what: &str| -> Result<Bucket, String> {
            let feerate = b.get("feerate").and_then(Value::as_f64).ok_or_else(|| format!("getFeeEstimate: {what} has no feerate"))?;
            let seconds = b.get("estimatedSeconds").and_then(Value::as_f64).ok_or_else(|| format!("getFeeEstimate: {what} has no estimatedSeconds"))?;
            if !feerate.is_finite() || feerate <= 0.0 {
                return Err(format!("getFeeEstimate: {what}'s feerate {feerate} is not a positive number"));
            }
            if !seconds.is_finite() || seconds < 0.0 {
                return Err(format!("getFeeEstimate: {what}'s estimate of {seconds} s is not a time"));
            }
            Ok(Bucket { feerate, seconds })
        };
        let mut buckets = vec![bucket(e.get("priorityBucket").ok_or("getFeeEstimate: no priorityBucket")?, "the priority bucket")?];
        for key in ["normalBuckets", "lowBuckets"] {
            for b in e.get(key).and_then(Value::as_array).into_iter().flatten() {
                buckets.push(bucket(b, key)?);
            }
        }
        Ok(Estimate { buckets })
    }
}

/// What a transaction bound to a time must land by (DAA scores of the chain).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    /// It loses where it lands after this: a statement after its time and max delay (void: on a bilateral position 0.1
    /// KAS and a quarter of the rest of its bond lost, and its stater not stating again before its cooldown; on any other
    /// form its bond lost, half burned), a dispute after the last time to dispute (dismissed, its bond lost).
    Land(i64),
    /// After this another may come first: an answer, which a lapse (`KpfStmtDisputePoint.lapse`) may take once a
    /// dispute period passed since the dispute landed.
    Before(i64),
    /// It loses where it lands after `land`, and after `before` another may come first: a second dispute, which the
    /// stater's freeze shuts out before the last time to dispute (decision 374 of docs/DESIGN-STAKE-CAP.md). Priced to
    /// land before `before` while that is ahead, and never refused for it; then as `Land(land)`.
    LandFirst { before: i64, land: i64 },
    /// Another may come first from now: a lapse, which the stater's answer may come before (the answers' scripts read
    /// no time).
    Race,
}

impl Bound {
    /// The last time it may land, where one after it loses.
    fn last(&self) -> Option<i64> {
        match self {
            Bound::Land(d) | Bound::LandFirst { land: d, .. } => Some(*d),
            _ => None,
        }
    }
}

/// The bound of an answer of the point `at` of the disputed statement `q`, its dispute landed at `landed`: a lapse may
/// come first from its lapse age on; an answer WRONG of another point than the one disputed (a shield) races the answer
/// RIGHT of that one, which may land from `RIGHT_AGE` on (decision 372 of docs/DESIGN-STAKE-CAP.md).
pub fn answer_bound(q: &kpf_protocol::thin::Pointed, landed: i64, right: bool, at: i64) -> Bound {
    Bound::Before(landed + if !right && at != q.point { kpf_protocol::thin::RIGHT_AGE } else { q.lapse_age() })
}

/// The bound of a dispute of `st`, its object landed at `landed`: its last time to dispute, and, of a statement that
/// stands again and may be frozen, the freeze (decision 374).
pub fn dispute_bound(st: &kpf_protocol::thin::Statement, landed: i64) -> Bound {
    let land = st.dispute_by(landed);
    if st.may_freeze() {
        Bound::LandFirst { before: landed + st.freeze_age(), land }
    } else {
        Bound::Land(land)
    }
}

/// The bucket a transaction pays and why.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    /// Sompi a gram of the mass a block counts: the bucket's feerate rounded up, the relay floor at the least.
    pub rate: u64,
    pub bucket: Bucket,
    /// The seconds it was to land within: half the time it has.
    pub within: f64,
    /// Whether the bucket's estimate is within the whole time it has.
    pub fits: bool,
}

/// The rate of a feerate: its ceiling, the relay floor at the least.
pub fn rate_of(feerate: f64) -> u64 {
    // (`as u64` saturates, and maps NaN to 0, which the floor lifts.)
    (feerate.ceil() as u64).max(MIN_FEE_RATE)
}

/// The bucket of `e` for a transaction that has `left` seconds: the cheapest whose estimate is within half of it; else
/// the fastest (the dearest of the fastest), which fits where its estimate is within the whole of `left`.
pub fn pick(e: &Estimate, left: f64) -> Pick {
    let within = (left / 2.0).max(0.0);
    let mut fit: Vec<&Bucket> = e.buckets.iter().filter(|b| b.seconds <= within).collect();
    fit.sort_by(|x, y| x.feerate.total_cmp(&y.feerate));
    if let Some(b) = fit.first() {
        return Pick { rate: rate_of(b.feerate), bucket: **b, within, fits: true };
    }
    let fastest = e.buckets.iter().min_by(|x, y| x.seconds.total_cmp(&y.seconds).then(y.feerate.total_cmp(&x.feerate))).copied().unwrap_or(Bucket { feerate: MIN_FEE_RATE as f64, seconds: f64::INFINITY });
    Pick { rate: rate_of(fastest.feerate), bucket: fastest, within, fits: fastest.seconds <= left.max(0.0) }
}

/// What a transaction bound to a time pays, decided before it is signed: the rate, of the mass a block counts, and
/// the words that say why (the estimate's, for the cap's refusal).
#[derive(Clone, Debug, PartialEq)]
pub struct Priced {
    pub rate: u64,
    pub why: String,
}

/// The rate a transaction bound to `bound` pays, asked of the node `n` (see the module). Refused, unless `--force`, a
/// transaction that loses where it lands late, where its time is past or no bucket is estimated within it.
pub fn priced<T: Transport>(a: &Args, n: &mut Node<T>, bound: Bound) -> R<Priced> {
    priced_as(a, n, bound, false)
}

/// `priced`, `statement` where the transaction is a statement: one whose time is past is refused whatever `--force`
/// says (review T35-6: it would land void, its bond lost).
pub fn priced_as<T: Transport>(a: &Args, n: &mut Node<T>, bound: Bound, statement: bool) -> R<Priced> {
    let now = n.check_network()? as i64;
    let force = a.has("force");
    let (left, what) = match bound {
        Bound::Land(d) => ((d - now) as f64 / DAA_PER_SECOND, format!("it must land by DAA {d}, now {now}")),
        Bound::Before(d) => ((d - now) as f64 / DAA_PER_SECOND, format!("after DAA {d} another may come first, now {now}")),
        Bound::LandFirst { before, land } if before > now => ((before - now) as f64 / DAA_PER_SECOND, format!("it must land by DAA {land}, and after DAA {before} a freeze may come first, now {now}")),
        Bound::LandFirst { land: d, .. } => ((d - now) as f64 / DAA_PER_SECOND, format!("it must land by DAA {d}, now {now}")),
        Bound::Race => (0.0, "another may come first from now".to_string()),
    };
    if let Some(d) = bound.last() {
        if d <= now && (!force || statement) {
            let how = if statement { "a statement past its max delay is not sent, --force or not" } else { "--force sends it all the same" };
            return Err(format!("REFUSED: this transaction must land by DAA {d} and the chain is at {now}: it would land late (a statement after its time and max delay is void: 0.1 KAS and a quarter of the rest of its bond lost on a bilateral position, its bond on any other; a dispute after the last time to dispute is dismissed, its bond lost). Nothing is sent; {how}"));
        }
        if statement && d - now < STATEMENT_MARGIN_DAA {
            return Err(format!("REFUSED: this statement must land by DAA {d} and the chain is at {now}: {} DAA is left, under the {STATEMENT_MARGIN_DAA} DAA a statement is given to be signed, sent and landed (live run 39: one priced 15 DAA before its time landed 7 DAA after it, void). Nothing is sent; state it at the next time of the grid", d - now));
        }
    }
    if let Some(r) = a.get("fee-rate") {
        let rate = r.parse::<u64>().map_err(|_| format!("--fee-rate `{r}` is not an integer (sompi a gram)"))?;
        if rate < MIN_FEE_RATE {
            return Err(format!("--fee-rate {rate} is below the relay floor of {MIN_FEE_RATE} sompi a gram"));
        }
        let p = Priced { rate, why: format!("--fee-rate {rate} sompi a gram ({what}; the node's estimate is not asked)") };
        println!("network fee: {}, of the mass a block counts", p.why);
        return Ok(p);
    }
    let est = n.t.call("getFeeEstimate", json!({})).and_then(|v| Estimate::parse(&v));
    let p = match est {
        // (Review T35-6: a statement is not sent unpriced; it is stated again. Review T36-5: a dispute is, at the floor
        // and said: one that lands late loses its bond, one not sent leaves the lie the pot.)
        Err(x) if bound.last().is_some() && statement => return Err(format!("REFUSED: the node gave no fee estimate ({x}), and this transaction loses where it lands late ({what}): the relay floor may leave it waiting past its time. Nothing is sent; --fee-rate N (sompi a gram) pays a rate you choose")),
        Err(x) if bound.last().is_some() => {
            println!("WARNING: the node gave no fee estimate ({x}): this transaction is sent at the relay floor, {MIN_FEE_RATE} sompi a gram, and may wait past its time ({what}): a dispute that lands after the last time to dispute is dismissed and loses its bond, where one not sent leaves the lie the whole pot. --fee-rate N (sompi a gram) pays more");
            Priced { rate: MIN_FEE_RATE, why: format!("the relay floor, {MIN_FEE_RATE} sompi a gram: the node gave no fee estimate ({x})") }
        }
        Err(x) => Priced { rate: MIN_FEE_RATE, why: format!("the relay floor, {MIN_FEE_RATE} sompi a gram: the node gave no fee estimate ({x}); --fee-rate N pays more") },
        Ok(e) => {
            let p = pick(&e, left);
            let said = format!("the node's estimate for landing within {:.1} s is {} sompi a gram (its bucket: {:.1} s; {what})", p.within, p.rate, p.bucket.seconds);
            // (Refused only where it would land past its last time, whatever may come first before that.)
            let left = bound.last().map(|d| (d - now) as f64 / DAA_PER_SECOND);
            if let Some(left) = left.filter(|l| !p.fits && p.bucket.seconds > *l) {
                let refusal = format!("REFUSED: the node's fastest bucket, {} sompi a gram, is estimated at {:.1} s, and this transaction has {:.1} s ({what}): it would land late (a statement void: 0.1 KAS and a quarter of the rest of its bond lost on a bilateral position, its bond on any other; a dispute dismissed, its bond lost). Nothing is sent; --force sends it all the same", p.rate, p.bucket.seconds, left.max(0.0));
                if !force {
                    return Err(refusal);
                }
                println!("WARNING: {} (--force)", refusal.trim_start_matches("REFUSED: "));
            }
            Priced { rate: p.rate, why: said }
        }
    };
    println!("network fee: {}, of the mass a block counts", p.why);
    Ok(p)
}

/// The rate that keeps to `--fee-max` a transaction of `mass` grams whose fee at `p` is `fee`, where that is above it and the
/// relay floor is not: for one that loses nothing where it lands late and wins where it lands first (an answer, a lapse, a
/// price note), which is sent at the most it may pay and not left out. `None`: `p` keeps to it, or the floor does not.
pub fn within_cap(a: &Args, p: &Priced, fee: u64, mass: u64) -> R<Option<Priced>> {
    let cap = fee_max(a)?;
    let rate = most_rate(a, mass)?;
    Ok((fee > cap && rate >= MIN_FEE_RATE).then(|| Priced { rate, why: format!("{}, which is above --fee-max {} KAS: {rate} sompi a gram, the most it lets it pay", p.why, fmt_kas(cap as i128)) }))
}

/// The most sompi a gram `--fee-max` lets a transaction of `mass` grams pay, a hundredth less: the mass moves by a few
/// grams with the change.
pub fn most_rate(a: &Args, mass: u64) -> R<u64> {
    let cap = fee_max(a)?;
    Ok((cap - cap / 100) / mass.max(1))
}

/// `--fee-max`, in sompi.
pub fn fee_max(a: &Args) -> R<u64> {
    Ok(match a.get("fee-max") {
        Some(_) => crate::cmds::price(a, "fee-max")?.max(0) as u64,
        None => FEE_MAX_DEFAULT,
    })
}

/// `--fee-max KAS` (1 KAS where it is not said): a fee above it is refused, with why; a larger `--fee-max` lifts it,
/// `--force` does not (review T35-6).
pub fn capped(a: &Args, p: &Priced, sg: &OSigned) -> R<()> {
    println!("network fee paid: {} KAS ({} sompi a gram of {} grams, the mass a block counts: the largest of compute {}, storage {} and transient {} normalized)", fmt_kas(sg.fee as i128), p.rate, sg.mass.priority_mass, sg.mass.compute, sg.mass.storage, sg.mass.transient_normalized);
    held_to_cap(a, p, sg.fee)
}

/// A fee of `fee` sompi held to `--fee-max` (see `capped`).
pub fn held_to_cap(a: &Args, p: &Priced, fee: u64) -> R<()> {
    let cap = fee_max(a)?;
    if fee > cap {
        return Err(format!("REFUSED: {}: {} KAS, above --fee-max {} KAS. Nothing is sent; --fee-max KAS more if you mean it (--force does not lift it)", p.why, fmt_kas(fee as i128), fmt_kas(cap as i128)));
    }
    Ok(())
}

/// Signs `b`, a transaction bound to `bound`: with a node it pays the rate `priced` gives, of the mass a block counts,
/// and is held to `--fee-max`; without one as every other transaction does (the relay floor, or `--fee-rate`, of the
/// compute mass).
pub fn sign_bound(a: &Args, node: &mut Option<Node<WsTransport>>, b: OBuilt, keys: &KeySet, bound: Bound) -> R<OSigned> {
    sign_over(a, node, b, keys, bound, 0, 0)
}

/// `sign_bound` at `least` sompi a gram or more, a replacement, which pays a higher rate than what it replaces; and at
/// `want`, or as much of it as `--fee-max` lets it, whatever the bound: what a send wishes to pay for what it lost before
/// never refuses it (decision 450 of docs/DESIGN-STAKE-CAP.md, review A24I-1). The estimate and `least` do.
pub fn sign_over(a: &Args, node: &mut Option<Node<WsTransport>>, mut b: OBuilt, keys: &KeySet, bound: Bound, least: u64, want: u64) -> R<OSigned> {
    let Some(n) = node.as_mut() else { return b.sign(keys).map_err(e) };
    // (A statement is a transaction with a lock time: the tool writes its time as its lock time.)
    let mut p = priced_as(a, n, bound, b.tx.lock_time > 0)?;
    if p.rate < least {
        p = Priced { rate: least, why: format!("{}; {least} sompi a gram, over what holds its place", p.why) };
    }
    b.rate = p.rate;
    b.mode = FeeMode::Priority;
    let mut sg = b.sign(keys).map_err(e)?;
    let wished = want.min(most_rate(a, sg.mass.priority_mass)?);
    if wished > p.rate {
        p = Priced { rate: wished, why: format!("{}; {wished} sompi a gram, for what took its place before", p.why) };
        println!("network fee: {}", p.why);
        b.rate = p.rate;
        sg = b.sign(keys).map_err(e)?;
    }
    if matches!(bound, Bound::Before(_) | Bound::Race) {
        if let Some(q) = within_cap(a, &p, sg.fee, sg.mass.priority_mass)?.filter(|q| q.rate >= least) {
            println!("network fee: {}", q.why);
            (b.rate, p) = (q.rate, q);
            sg = b.sign(keys).map_err(e)?;
        }
    }
    capped(a, &p, &sg)?;
    Ok(sg)
}

/// Signs `b`, a transaction whose late landing loses nothing (see the module: a void, a dismiss), at the rate it was
/// built with, the relay floor or `--fee-rate`, of its compute mass; the node's estimate is not asked (review T35-1).
pub fn sign_floor(a: &Args, b: OBuilt, keys: &KeySet, what: &str) -> R<OSigned> {
    let rate = b.rate;
    let sg = b.sign(keys).map_err(e)?;
    println!("network fee: {} KAS, {rate} sompi a gram of the compute mass ({}): {what} loses nothing where it lands late, so the node's estimate is not asked", fmt_kas(sg.fee as i128), if a.has("fee-rate") { "--fee-rate" } else { "the relay floor" });
    Ok(sg)
}

/// Signs `b`, a send of a loop bound to no time of its own (an apply, a merge, a charge, a verdict). On a quiet node, and
/// with `--fee-rate` or without a node, as it was built: the relay floor of its compute mass. Where the node's estimate
/// for landing within half a minute is above that floor, it pays that rate of the mass a block counts, `--fee-max` at the
/// most. The floor of the compute mass is a tenth of what a block ranks an apply by: on a busy node a loop's applies
/// waited for minutes, a frozen position each, and the statements funded by their change waited behind them past their
/// max delay (docs/LIVE-61.md, finding 10).
pub fn sign_due(a: &Args, node: &mut Option<Node<WsTransport>>, b: &OBuilt, keys: &KeySet) -> R<OSigned> {
    if a.has("submit") && !a.has("fee-rate") {
        if let Some(n) = node.as_mut() {
            if let Some(p) = due_rate(n.t.call("getFeeEstimate", json!({})).and_then(|v| Estimate::parse(&v)).ok()) {
                let sg = OBuilt { rate: p.rate, mode: FeeMode::Priority, ..b.clone() }.sign(keys).map_err(e)?;
                if held_to_cap(a, &p, sg.fee).is_ok() {
                    println!("network fee: {}, of the mass a block counts", p.why);
                    return Ok(sg);
                }
            }
        }
    }
    b.sign(keys).map_err(e)
}

/// The rate of `sign_due` at an estimate: none where the relay floor lands within half a minute.
fn due_rate(est: Option<Estimate>) -> Option<Priced> {
    let p = pick(&est?, DUE_SECONDS * 2.0);
    (p.rate > MIN_FEE_RATE).then(|| Priced { rate: p.rate, why: format!("a busy node: its estimate for landing within {DUE_SECONDS} s is {} sompi a gram (its bucket: {:.1} s)", p.rate, p.bucket.seconds) })
}

/// Pays the mass a block counts at the rate the transaction already has (the library's and a registry's genesis: live
/// run 35, its third note).
pub fn on_block_mass(b: &mut OBuilt) {
    b.mode = FeeMode::Priority;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// docs/LIVE-61.md, finding 10: a quiet node leaves a loop's unhurried send at the relay floor; the busy one of the run
    /// (its floor estimated at no time, its low bucket at 11 to 15 s) has it pay that bucket; no estimate, the floor.
    #[test]
    fn an_unhurried_send_pays_a_busy_nodes_cheapest_bucket_within_half_a_minute() {
        let est = |v: Value| Estimate::parse(&v).ok();
        let quiet = json!({"priorityBucket": {"feerate": 100.0, "estimatedSeconds": 0.1}, "normalBuckets": [{"feerate": 100.0, "estimatedSeconds": 1.0}], "lowBuckets": [{"feerate": 100.0, "estimatedSeconds": 2.0}]});
        assert!(due_rate(est(quiet)).is_none());
        let busy = json!({"priorityBucket": {"feerate": 559.69, "estimatedSeconds": 0.1}, "normalBuckets": [{"feerate": 189.39, "estimatedSeconds": 2.54}, {"feerate": 139.21, "estimatedSeconds": 6.4}], "lowBuckets": [{"feerate": 114.86, "estimatedSeconds": 11.4}]});
        assert_eq!(due_rate(est(busy)).map(|p| p.rate), Some(115));
        assert!(due_rate(None).is_none());
    }

    /// A node that answers from a table.
    #[derive(Default)]
    struct Mock {
        answers: BTreeMap<String, Value>,
        asked: Vec<String>,
    }
    impl Transport for Mock {
        fn call(&mut self, method: &str, _: Value) -> Result<Value, String> {
            self.asked.push(method.to_string());
            self.answers.get(method).cloned().ok_or_else(|| format!("no answer for {method}"))
        }
    }

    /// LIVE-35's busy node: 115 to 700 sompi a gram.
    fn busy() -> Value {
        json!({"estimate": {
            "priorityBucket": {"feerate": 700.4, "estimatedSeconds": 0.9},
            "normalBuckets": [{"feerate": 400.0, "estimatedSeconds": 4.0}, {"feerate": 250.0, "estimatedSeconds": 12.0}, {"feerate": 160.0, "estimatedSeconds": 40.0}],
            "lowBuckets": [{"feerate": 115.0, "estimatedSeconds": 900.0}]
        }})
    }

    fn node_at(daa: u64, est: Option<Value>) -> Node<Mock> {
        let mut m = Mock::default();
        m.answers.insert("getBlockDagInfo".into(), json!({"network": "testnet-10", "virtualDaaScore": daa}));
        if let Some(v) = est {
            m.answers.insert("getFeeEstimate".into(), v);
        }
        Node::new(m)
    }

    fn args(v: &[&str]) -> Args {
        Args::parse(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap()
    }

    /// `--force` (a switch of the bilateral build alone, so set here as the parser sets a switch).
    fn forced(v: &[&str]) -> Args {
        let mut a = args(v);
        a.set("force", "");
        a
    }

    #[test]
    fn the_answer_is_read_as_the_node_gives_it() {
        let e = Estimate::parse(&busy()).unwrap();
        assert_eq!(e.buckets.len(), 5);
        assert_eq!(e.buckets[0], Bucket { feerate: 700.4, seconds: 0.9 });
        // The inner object alone, and empty lists of normal and low buckets.
        let idle = Estimate::parse(&json!({"priorityBucket": {"feerate": 100.0, "estimatedSeconds": 0.5}, "normalBuckets": [], "lowBuckets": []})).unwrap();
        assert_eq!(idle.buckets, vec![Bucket { feerate: 100.0, seconds: 0.5 }]);
        for bad in [json!({}), json!({"priorityBucket": {"feerate": 0.0, "estimatedSeconds": 1.0}}), json!({"priorityBucket": {"feerate": 100.0}}), json!({"priorityBucket": {"feerate": 100.0, "estimatedSeconds": -1.0}}), json!({"priorityBucket": {"feerate": 100.0, "estimatedSeconds": 1.0}, "normalBuckets": [{"feerate": "x", "estimatedSeconds": 1.0}]})] {
            assert!(Estimate::parse(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_cheapest_bucket_within_half_the_time_is_paid() {
        let e = Estimate::parse(&busy()).unwrap();
        // A statement with 10 s left: within 5 s, the bucket of 4 s at 400.
        let p = pick(&e, 10.0);
        assert_eq!((p.rate, p.bucket.seconds, p.fits, p.within), (400, 4.0, true, 5.0));
        // With 60 s left (a dispute's period): within 30 s, the bucket of 12 s at 250.
        assert_eq!(pick(&e, 60.0).rate, 250);
        // With 2,000 s: the low bucket of 900 s at 115.
        assert_eq!(pick(&e, 2_000.0).rate, 115);
        // With 1.9 s: none within 0.95 s but the priority bucket's 0.9 s, rounded up.
        assert_eq!(pick(&e, 1.9).rate, 701);
        // With 1.5 s: none within 0.75 s; the fastest, which fits the whole of 1.5 s.
        let p = pick(&e, 1.5);
        assert_eq!((p.rate, p.fits), (701, true));
        // With 0.5 s, or none: the fastest, which does not fit.
        assert!(!pick(&e, 0.5).fits);
        assert!(!pick(&e, -3.0).fits);
        // An idle node's buckets are the floor; a feerate below it is paid at the floor.
        let low = Estimate { buckets: vec![Bucket { feerate: 1.0, seconds: 0.2 }] };
        assert_eq!(pick(&low, 10.0).rate, MIN_FEE_RATE);
        assert_eq!(rate_of(100.01), 101);
        assert_eq!(rate_of(f64::NAN), MIN_FEE_RATE);
    }

    #[test]
    fn live_run_35s_close_would_have_paid_for_its_time() {
        // The close of grid time 638,989,400 (max delay 100) built 46 DAA after its time: 5.4 s left, within 2.7 s.
        let mut n = node_at(638_989_446, Some(busy()));
        let p = priced(&args(&["x"]), &mut n, Bound::Land(638_989_500)).unwrap();
        assert_eq!(p.rate, 701, "the priority bucket, not the 100 it paid");
        assert!(p.why.contains("within 2.7 s is 701 sompi a gram"), "{}", p.why);
        assert_eq!(n.t.asked, ["getBlockDagInfo", "getFeeEstimate"]);
    }

    #[test]
    fn a_time_past_or_out_of_reach_is_refused_unless_forced() {
        let mut n = node_at(1_000, Some(busy()));
        let err = priced(&args(&["x"]), &mut n, Bound::Land(1_000)).unwrap_err();
        assert!(err.contains("must land by DAA 1000 and the chain is at 1000"), "{err}");
        // 0.5 s left: the fastest bucket's 0.9 s is past it.
        let err = priced(&args(&["x"]), &mut n, Bound::Land(1_005)).unwrap_err();
        assert!(err.contains("the node's fastest bucket, 701 sompi a gram, is estimated at 0.9 s, and this transaction has 0.5 s"), "{err}");
        assert_eq!(priced(&forced(&["x"]), &mut n, Bound::Land(1_005)).unwrap().rate, 701);
        // (Review T35-6: a statement past its time is refused, --force or not; a dispute is sent with --force.)
        assert!(priced_as(&forced(&["x"]), &mut n, Bound::Land(1_000), true).unwrap_err().contains("a statement past its max delay is not sent, --force or not"));
        assert!(priced_as(&forced(&["x"]), &mut n, Bound::Land(1_000), false).is_ok());
        // An answer past its period is a race, not a loss: priced, not refused.
        assert_eq!(priced(&args(&["x"]), &mut n, Bound::Before(900)).unwrap().rate, 701);
        assert_eq!(priced(&args(&["x"]), &mut n, Bound::Race).unwrap().rate, 701);
    }

    #[test]
    fn the_rate_said_overrides_and_no_estimate_pays_the_floor() {
        let mut n = node_at(1_000, Some(busy()));
        let p = priced(&args(&["x", "--fee-rate", "400"]), &mut n, Bound::Land(1_100)).unwrap();
        assert_eq!(p.rate, 400);
        assert!(!n.t.asked.contains(&"getFeeEstimate".to_string()), "not asked");
        assert!(priced(&args(&["x", "--fee-rate", "99"]), &mut n, Bound::Land(1_100)).is_err());
        // (Review T35-6: no estimate, a statement is refused unless --fee-rate; review T36-5: a dispute is paid the
        // floor, said; a race is paid the floor.)
        let mut none = node_at(1_000, None);
        assert!(priced_as(&args(&["x"]), &mut none, Bound::Land(1_100), true).unwrap_err().contains("REFUSED: the node gave no fee estimate"));
        assert_eq!(priced(&args(&["x"]), &mut none, Bound::Land(1_100)).unwrap().rate, MIN_FEE_RATE);
        assert_eq!(priced(&args(&["x", "--fee-rate", "300"]), &mut none, Bound::Land(1_100)).unwrap().rate, 300);
        let p = priced(&args(&["x"]), &mut none, Bound::Race).unwrap();
        assert_eq!(p.rate, MIN_FEE_RATE);
        assert!(p.why.contains("the node gave no fee estimate"), "{}", p.why);
    }

    #[test]
    fn a_fee_above_the_cap_is_refused_with_the_estimate_unless_forced() {
        let p = Priced { rate: 701, why: "the node's estimate for landing within 2.7 s is 701 sompi a gram (its bucket: 0.9 s; it must land by DAA 1100, now 1046)".into() };
        held_to_cap(&args(&["x"]), &p, FEE_MAX_DEFAULT).unwrap();
        let err = held_to_cap(&args(&["x"]), &p, FEE_MAX_DEFAULT + 1).unwrap_err();
        assert!(err.contains("the node's estimate for landing within 2.7 s is 701 sompi a gram") && err.contains(": 1.00000001 KAS, above --fee-max 1 KAS"), "{err}");
        let err = held_to_cap(&args(&["x", "--fee-max", "0.02"]), &p, 2_450_000).unwrap_err();
        assert!(err.contains("0.0245 KAS, above --fee-max 0.02 KAS"), "{err}");
        held_to_cap(&args(&["x", "--fee-max", "0.03"]), &p, 2_450_000).unwrap();
        // (Review T35-6: --force does not lift the cap.)
        assert!(held_to_cap(&forced(&["x", "--fee-max", "0.02"]), &p, 2_450_000).is_err());
    }
}
