//! `market risk` rebuilt for the live forms (docs/DESIGN-STAKE-CAP.md 7, decision 209): what a lie of a market's
//! committee reaches and what holds it, read from the market's file, the committee's object and a folder. No script
//! reads any of it.

use std::path::Path;

use kpf_protocol::committee::Committee;
use kpf_protocol::error::to_hex;
use kpf_protocol::network::p2pk_address;
use serde_json::Value;

use crate::args::{fmt_kas, Args};
use crate::bilateral_cmds::{load, opts};
use crate::cmds::{connect, R};
use crate::files::read_json;

/// The weights of the members, the heaviest first.
fn weights(c: &Committee) -> Vec<i64> {
    let mut w: Vec<i64> = c.members.iter().filter(|m| m.taken()).map(|m| m.weight).collect();
    w.sort_by_key(|v| std::cmp::Reverse(*v));
    w
}

/// The fewest members that make a quorum (the heaviest first), and their stake.
pub(crate) fn fewest(c: &Committee) -> (usize, i64) {
    let need = c.p.quorum_of(c.total());
    let mut sum = 0;
    for (k, w) in weights(c).iter().enumerate() {
        sum += w;
        if sum >= need {
            return (k + 1, sum);
        }
    }
    (usize::MAX, sum)
}

/// For `liars` members lying (the heaviest), the members a judge must empty so that the rest no longer hold the
/// quorum of what remains, `(L - k) x 10,000 < quorumBps x (N - k)` in weight (docs/DESIGN-STAKE-CAP.md 5.8), emptying
/// the heaviest liars first: their count and their stake (the NO each charge must bring at the least).
pub(crate) fn to_empty(c: &Committee, liars: usize) -> (usize, i64) {
    let lying: Vec<i64> = weights(c).into_iter().take(liars).collect();
    to_empty_of(c, &lying)
}

/// The same for liars of the weights `lying` (the loop's job charge, decision 252: the members whose signed price of a
/// lie it read beyond its feed), the heaviest emptied first.
pub(crate) fn to_empty_of(c: &Committee, lying: &[i64]) -> (usize, i64) {
    let total: i64 = weights(c).iter().sum();
    let mut lying = lying.to_vec();
    lying.sort_by_key(|v| std::cmp::Reverse(*v));
    let (mut lie, mut left, mut stake) = (lying.iter().sum::<i64>() as i128, total as i128, 0i64);
    for (k, x) in lying.iter().enumerate() {
        if lie * 10_000 < c.p.quorum_bps as i128 * left {
            return (k, stake);
        }
        lie -= *x as i128;
        left -= *x as i128;
        stake += x;
    }
    (lying.len(), stake)
}

/// What a contest of a charge of each member brings at the least (docs/DESIGN-PQ.md 3.7, decision 334): what it joined
/// with, of a committee of the struck family; of the others the member's stake, for a slash that empties it. The least
/// first.
fn bars(c: &Committee) -> Vec<i64> {
    let mut v: Vec<i64> = (0..c.members.len()).filter(|i| c.members[*i].taken()).map(|i| if c.p.struck() { c.terms(i).base } else { c.members[i].weight }).collect();
    v.sort_unstable();
    v
}

/// `market risk --market M.json --committee R.json [--dir DIR] [--judge-stake FILE...] [--feed-log FILE] [--daa N |
/// --node URL]`.
pub fn risk_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["market", "committee", "dir", "judge-stake", "feed-log"])?;
    let mut node = connect(a)?;
    let (m, _) = crate::ccmds::cmarket_from(a.need("market")?)?;
    let r = crate::ccmds::committee_of(a, "committee", &mut node, net)?;
    let id = r.id.map(|h| h.as_bytes()).ok_or("the committee's file says no covenant id")?;
    if id != m.committee_id {
        return Err(format!("REFUSED: the committee given ({}) is not the market's ({})", &to_hex(&id)[..16], &to_hex(&m.committee_id)[..16]));
    }
    let c = r.s;
    let now = if a.has("daa") || node.is_some() { Some(crate::ocmds::now(a, &mut node)? as i64) } else { None };
    println!("== the risk of the market {} under the committee {} (docs/DESIGN-STAKE-CAP.md 7)", &to_hex(&m.id())[..16], &to_hex(&id)[..16]);
    // The quorum.
    let (k, least) = fewest(&c);
    println!("the quorum: {} member(s), {} KAS at stake, a price needs {} % of it", c.members.iter().filter(|x| x.taken()).count(), fmt_kas(c.total() as i128), c.p.quorum_bps as f64 / 100.0);
    for (i, x) in c.members.iter().enumerate().filter(|(_, x)| x.taken()) {
        println!("  member {i:>2}  {} KAS  {:.1} %  {}", fmt_kas(x.weight as i128), x.weight as f64 * 100.0 / c.total().max(1) as f64, p2pk_address(&x.key, net));
    }
    println!("  the fewest that make a quorum: {k}, holding {} KAS: a lie costs them that, and only where the judge refutes their charges", fmt_kas(least as i128));
    // The judge.
    let judge = &c.p.charge.judge;
    let mut aged = 0i64;
    let mut receipts = 0i64;
    let mut largest = (0i64, None);
    for p in a.all("judge-stake") {
        // (Decision 247 of docs/DESIGN-STAKE-CAP.md, live run 57: a stake the loop's contest spent stopped the command
        // here, "UTXO ... is not at the node", and nothing after the quorum was read.)
        let s = match crate::ocmds::stake_at(p, &mut node, net) {
            Ok(s) => s,
            Err(x) if x.contains("is not at the node") => {
                println!("  the judge stake {p} is not at the node: spent (a contest made it a receipt in the charge's dispute, which the pool pays back as a free stake after the verdict: `charge settle-pool`; or its owner withdrew it), or not landed yet: counted as none");
                continue;
            }
            Err(x) => return Err(x),
        };
        // (Decision 250, live run 58: a contest's receipt, status 6, was counted as free aged stake; the loop contests
        // with a free stake alone, status 4, and said "no --judge-stake FILE is free" each round. What the loop can open
        // a contest with is counted; a receipt is said, and summed apart.)
        if let Some(why) = crate::ccmds::not_free_said(&s.s) {
            println!("  the judge stake {p} is {why}: counted as none");
            if s.s.status == kpf_protocol::judge::STATUS_RECEIPT && s.s.m.id == judge.id {
                receipts += s.value as i64;
            }
            continue;
        }
        let old = now.is_some_and(|t| s.daa as i64 + judge.p.age <= t);
        if s.s.m.id != judge.id {
            println!("  the judge stake {p} is of another judge block ({}): counted as none", &to_hex(&s.s.m.id)[..16]);
        } else if c.members.iter().any(|x| x.taken() && x.key == s.s.owner) {
            println!("  the judge stake {p} is held by a member's key: counted as none");
        } else if !old {
            println!("  the judge stake {p} ({} KAS, free) landed at DAA {}: aged from DAA {}, counted as none before it", fmt_kas(s.value as i128), s.daa, s.daa as i64 + judge.p.age);
        } else {
            aged += s.value as i64;
            if s.value as i64 > largest.0 {
                largest = (s.value as i64, Some(s.s.owner));
            }
        }
    }
    println!("the judge: block {}, a charge contested by stakes aged {} DAA ({:.1} days), rounds of {} DAA, the least stake {} KAS", &to_hex(&judge.id)[..16], judge.p.age, judge.p.age as f64 / 864_000.0, judge.p.round, fmt_kas(judge.p.min_stake as i128));
    if a.has("judge-stake") {
        println!("  aged judge stake now (of the files given, free, held by keys that are not members{}): {} KAS{}", if now.is_none() { "; no present: give --daa or --node, none is counted aged" } else { "" }, fmt_kas(aged as i128), largest.1.map(|o| format!(", the largest {} KAS of {}", fmt_kas(largest.0 as i128), p2pk_address(&o, net))).unwrap_or_default());
        if receipts > 0 {
            println!("  receipts of contests (not free, counted as none above): {} KAS; each a free stake again once its pool pays it after the verdict, aged again from then", fmt_kas(receipts as i128));
        }
    } else {
        println!("  aged judge stake: not read (give --judge-stake FILE, each a stake of that block: no list of them is kept)");
    }
    let n = c.members.iter().filter(|x| x.taken()).count();
    // (Decision 243 of docs/DESIGN-STAKE-CAP.md, live run 56: "aged a week" was said beside a judge of 1,200 DAA.)
    let aged_as = age_said(judge.p.age);
    for liars in k.min(n)..=n {
        let (e, stake) = to_empty(&c, liars);
        println!("  {liars} liar(s): {e} to empty, {} KAS of their stake; a lie is held only where the honest side brings at least that, aged {aged_as} before the charge, and more than 0.8 of what the liars bring", fmt_kas(stake as i128));
    }
    if c.p.struck() {
        // (Decisions 332 to 334 of docs/DESIGN-PQ.md: every refuted charge writes its record, whatever the liar did with
        // its stake, and a contest of it brings what the member joined with in one judge stake.)
        let b = bars(&c);
        let all = &b[..k.min(b.len())];
        if let (Some(low), Some(high)) = (all.first(), b.last()) {
            println!("  one refuted charge of any liar voids the lie's frozen statements: a contest of it is one judge stake of at least what that member joined with, {} to {} KAS here", fmt_kas(*low as i128), fmt_kas(*high as i128));
            if a.has("judge-stake") && largest.0 < *high {
                let n = b.iter().filter(|x| **x > largest.0).count();
                println!("  WARNING: {n} of the {} member(s) joined with more than the largest aged judge stake given ({} KAS): no charge of them can be contested with it, and a lie signed by such members alone is paid thirty days later", b.len(), fmt_kas(largest.0 as i128));
            }
        }
        let least = c.p.min_member_stake;
        println!("  a record can be bought: a member that joined with the least stake, {} KAS, signs a false price of a time of its membership and charges itself, for about {} KAS burned; it voids every honest statement of the times since then that somebody froze (CJ17)", fmt_kas(least as i128), fmt_kas((least - least / 10 - kpf_protocol::committee::KAS).max(0) as i128));
    }
    // The gross.
    let mut pots: i128 = 0;
    let mut notional: i128 = 0;
    let mut positions = 0;
    if let Some(dir) = a.get("dir") {
        for p in std::fs::read_dir(dir).map_err(|x| format!("--dir {dir}: {x}"))?.flatten().map(|x| x.path().display().to_string()).filter(|p| p.ends_with(".json")) {
            let Ok(l) = load(&p, &mut None, net) else { continue };
            let x = match &l.obj {
                kpf_protocol::bilateral::BilateralObj::Position(x) => x.clone(),
                kpf_protocol::bilateral::BilateralObj::Either(kpf_protocol::either::EitherObj::Position(e)) => e.x.clone(),
                _ => continue,
            };
            if !x.legs.iter().any(|g| g.committee == id) {
                continue;
            }
            positions += 1;
            pots += x.pot() as i128;
            notional += x.legs.iter().filter(|g| g.committee == id).map(|g| g.size as i128 * g.entry as i128 / g.scale.max(1) as i128).sum::<i128>();
        }
        let markets = [(m.id(), m.p.price_max)];
        let gross = crate::bilateral_cmds::reserves_gross_in(dir, &markets, &mut node, net)?;
        println!("the gross under the committee in {dir}: {positions} position(s), {} KAS of notional at entry, {} KAS of their pots, and {} KAS of legs the reserves back in this market (at its limit); against the quorum's least stake {} KAS", fmt_kas(notional), fmt_kas(pots), fmt_kas(gross), fmt_kas(least as i128));
    } else {
        println!("the gross under the committee: not read (give --dir, the registry's folder)");
    }
    // The band.
    band(a, &m, &id, now);
    // The hold.
    println!("the hold: a statement disputed and answered RIGHT waits a dispute period; a frozen one waits a verdict or thirty days; a record of a refuted price gives every frozen statement of its market and span back (`statement freeze`, `statement void-struck`; the loop's jobs freeze, charge, decide and void)");
    if let Some(dir) = a.get("dir") {
        // (Decision 243, live run 56: a record's file is written at its send; one that never stood (its slash taken by
        // the node and by no block) and one a void spent were listed. A record is listed where the node lists it, or
        // without a node where its file says its landing.)
        let mut passed = 0;
        let mut records = vec![];
        for (p, r) in crate::hold_cmds::records_in(Path::new(dir)).into_iter().filter(|(_, r)| r.s.committee == id) {
            let stands = match node.as_mut() {
                Some(n) => crate::files::ObjFile::load(&p).and_then(|mut f| crate::cmds::at_node(n, &mut f, net)).unwrap_or(false),
                None => crate::files::ObjFile::load(&p).is_ok_and(|f| f.daa.is_some()),
            };
            if stands {
                records.push((p, r));
            } else {
                passed += 1;
            }
        }
        if records.is_empty() {
            println!("  no record of a refuted price of this committee stands in {dir}");
        }
        for (p, r) in records {
            println!("  a record: the market {}, DAA {} to {} ({p})", &to_hex(&r.s.market)[..16], r.s.first, r.s.end);
        }
        if passed > 0 {
            println!("  {passed} record file(s) of {dir} passed over: {}", if node.is_some() { "not at the node (never landed, or spent by a void: each void writes the record again)" } else { "no landing in the file (give --node: a record is listed where the node lists it)" });
        }
    }
    if !c.p.struck() {
        println!("  NOTE: this committee's slash writes no record (it is not `committee create --struck`): a frozen statement of its markets can only thaw, and its lie is applied thirty days later");
    }
    // The exit time.
    println!("the exit time: a member's stake{} stays chargeable {} DAA ({:.1} days) after its last epoch{}", if c.p.struck() { ", or the 1 KAS a slash or a forfeit leaves of it," } else { "" }, c.p.exit, c.p.exit as f64 / 864_000.0, if c.p.days() { " (a committee that writes day tables: thirty days and two epochs)" } else { "" });
    Ok(())
}

/// A judge's age in DAA as words: its DAA and its days.
fn age_said(age: i64) -> String {
    format!("{age} DAA ({:.1} days)", age as f64 / 864_000.0)
}

/// The folder's price notes of the market of the last day (of `--dir`), against the feed log's reading of each time.
fn band(a: &Args, m: &kpf_protocol::cmarket::CMarket, id: &[u8; 32], now: Option<i64>) {
    let (Some(dir), Some(log)) = (a.get("dir"), a.get("feed-log")) else {
        println!("the band: not read (give --dir and --feed-log: the committee's notes of the last day against the market's feed, CJ2)");
        return;
    };
    // (Decision 242: the log read back to the day's first time, not its newest 200 lines.)
    let ticks = std::fs::read_to_string(log).map(|t| crate::reserve_cmds::tick_readings_to(&t, now.map_or(i64::MIN, |n| n - 864_000))).unwrap_or_default();
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut gaps: Vec<i64> = vec![];
    for p in rd.flatten().map(|x| x.path().display().to_string()).filter(|p| p.ends_with("-note.json")) {
        let Ok(v) = read_json(&p) else { continue };
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(String::from);
        if s("kind").as_deref() != Some("price note") || s("market") != Some(to_hex(&m.id())) || s("committee").is_some_and(|c| c != to_hex(id)) {
            continue;
        }
        let (Some(t0), Some(price)) = (v.get("t0").and_then(Value::as_i64), v.get("price").and_then(Value::as_i64)) else { continue };
        if now.is_some_and(|n| t0 < n - 864_000) {
            continue;
        }
        if let Some((_, _, feed)) = ticks.iter().find(|(t, _, _)| *t == t0) {
            if *feed > 0 {
                gaps.push(((price - feed).abs() as i128 * 10_000 / *feed as i128) as i64);
            }
        }
    }
    if gaps.is_empty() {
        println!("the band: no note of the market of the last day in {dir} has a reading of its time in {log}");
        return;
    }
    gaps.sort();
    println!("the band: {} note(s) of the last day against the feed: the most {} bp, the median {} bp, against the tolerance g {} bp (a note within g is never charged, CJ2)", gaps.len(), gaps[gaps.len() - 1], gaps[gaps.len() / 2], m.p.g_bps);
}
