//! The commands of the two-step price-evidence paths (DESIGN 4.5d): `legacy propose-close` (P5), `legacy propose-liquidate` (P6),
//! `challenge`, `cure`, `finalize`, `watch` (pending claims against the user's pairs), `evidence` (the check of an order
//! against a pair or a pending part) and `legacy kob-file` (an order file from a redeem script). Everything is offline unless
//! `--node` is given; nothing is submitted without `--submit`.
//!
//! An evidence transaction contains a real fill of a KOB order and moves tokens: the executor (the funder) BUYS the
//! evidence ask's tokens with its own KAS, or SELLS its own tokens into the evidence bid. See `docs/TESTNET.md`.

use std::path::Path;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kpf_protocol::error::{from_hex, hex32, to_hex};
use kpf_protocol::evidence::*;
use kpf_protocol::kob::*;
use kpf_protocol::network::Network;
use kpf_protocol::state::*;
use kpf_protocol::tx::*;
use serde_json::{json, Value};

use crate::args::*;
use crate::cmds::*;
use crate::files::*;
use crate::keys;
use crate::node::{Node, WsTransport};

const EV_FLAGS: &[&str] = &["evidence", "seller", "evidence-fill", "daa", "allow-dead-evidence"];

fn kas(v: i64) -> String {
    fmt_kas(v as i128)
}

/// The node's virtual DAA score.
fn node_daa(node: &mut Node<WsTransport>) -> R<u64> {
    let p = node.t_call("getBlockDagInfo")?;
    let v = p.get("virtualDaaScore").ok_or("the node did not report a virtualDaaScore")?;
    match v {
        Value::Number(n) => n.as_u64().ok_or_else(|| "virtualDaaScore is not an integer".to_string()),
        Value::String(s) => s.parse().map_err(|_| "virtualDaaScore is not an integer".to_string()),
        _ => Err("virtualDaaScore is not an integer".into()),
    }
}

/// The DAA score the checks run at: the node's, else `--daa`, else unknown.
pub(crate) fn now_daa(a: &Args, node: &mut Option<Node<WsTransport>>) -> R<Option<u64>> {
    if let Some(n) = node {
        return node_daa(n).map(Some);
    }
    if a.has("daa") {
        return Ok(Some(int(a, "daa")? as u64));
    }
    Ok(None)
}

/// The pair's evidence clock and hand-over limit in words (DESIGN 4.5c).
pub(crate) fn print_clock(name: &str, l: &LivePair, now: Option<u64>) {
    let s = l.clock();
    let from = if l.p.since != 0 { format!("since = {}", l.p.since) } else { format!("since = 0: the DAA of this UTXO, {}", l.daa) };
    let hand = l.handover_from();
    let wait = match now {
        Some(n) if n >= hand => format!("allowed now (DAA {n})"),
        Some(n) => format!("{} DAA from now (DAA {n})", hand - n),
        None => "give --daa or --node to see how long".into(),
    };
    println!(
        "{name}: evidence clock starts at DAA {s} ({from}); evidence counts only for its rest from then on ({} DAA). A hand-over (transfer, close-versus-close) is allowed from DAA {hand}: {wait}",
        l.p.m.min_rest_daa
    );
}

fn load_kob(a: &Args, flag: &str, node: &mut Option<Node<WsTransport>>, net: Network) -> R<KobFile> {
    let mut f = KobFile::load(a.need(flag)?)?;
    if let Some(n) = node {
        refresh(n, &mut f.obj, net)?;
        if let Some(c) = &mut f.custody {
            refresh(n, c, net)?;
        }
    }
    Ok(f)
}

fn evidence_use(a: &Args, node: &mut Option<Node<WsTransport>>, net: Network, scale: i64, now: Option<u64>) -> R<EvidenceUse> {
    let order = load_kob(a, "evidence", node, net)?.evidence()?;
    let seller = if a.has("seller") { Some(load_kob(a, "seller", node, net)?.live_token()?) } else { None };
    let fill = if a.has("evidence-fill") { Some(tokens(a, "evidence-fill", scale)?) } else { None };
    let allow_dead = a.has("allow-dead-evidence");
    if allow_dead {
        println!("WARNING: --allow-dead-evidence: a soft-expired order is accepted as evidence. Use it only to sweep a dead order in a test; a dead order is a past quote nobody can trade at (DESIGN 4.5c)");
    }
    Ok(EvidenceUse { order, fill, seller, now, allow_dead })
}

/// The evidence report in words.
fn print_report(r: &EvidenceReport, m: &Market, daa: Option<u64>) {
    print_report_k(r, m, daa, m.k_bps)
}

/// [`print_report`] with the multiple the report's `covers` was computed with (`kcBps` for counter-evidence).
fn print_report_k(r: &EvidenceReport, m: &Market, daa: Option<u64>, k_bps: i64) {
    let sc = m.scale as i128;
    println!(
        "evidence: {} at {} KAS per token; it can fill {} tokens; one fill of all of it covers parts totalling {} tokens (k = {} bps)",
        r.kind,
        kas(r.quote),
        fmt_units(r.capacity as i128, sc),
        fmt_units(r.covers as i128, sc),
        k_bps
    );
    println!(
        "          rested since DAA {}{}; counts as evidence from DAA {} (rest {} DAA); conforming matchers fill it until DAA {}{}",
        r.exposed,
        r.clock.map(|c| format!(" on the pair's clock (clock start DAA {c})")).unwrap_or_default(),
        r.rest_end,
        m.min_rest_daa,
        r.live_until,
        daa.map(|d| format!("; DAA now {d}")).unwrap_or_default()
    );
    for p in &r.problems {
        println!("  CANNOT SERVE: {p}");
    }
    for w in &r.waiting {
        println!("  NOT YET: {w}");
    }
    for d in &r.dead {
        println!("  DEAD: {d}");
    }
    for n in &r.notes {
        println!("  note: {n}");
    }
    if r.usable() {
        println!("  usable as evidence{}", if daa.is_some() { " now" } else { " (give --daa or --node to check the time)" });
    }
}

/// What the builders refuse before the engine does, for the time: the lock time proves a DAA the chain may not have
/// reached.
pub(crate) fn lock_guard(a: &Args, built: &Built, now: Option<u64>) -> R<()> {
    let lock = built.tx.lock_time;
    println!("lock time {lock}: the transaction proves DAA {lock} (the latest of the bounds it needs: the evidence's rest on each pair's clock, the hand-over limit S + 4R, an order's activeFrom); it is valid from that DAA on");
    if let Some(n) = now {
        if lock > n {
            let msg = format!("the lock time {lock} is ahead of the DAA now ({n}) by {} DAA: a node refuses the transaction until then", lock - n);
            if a.has("submit") {
                return Err(msg);
            }
            println!("WARNING: {msg}");
        }
    }
    Ok(())
}

fn short_part(p: &LivePair, n: i64) -> String {
    format!("{} of {} tokens", fmt_units(n as i128, p.p.m.scale as i128), fmt_units(p.p.size as i128, p.p.m.scale as i128))
}

fn load_pairs(a: &Args, node: &mut Option<Node<WsTransport>>, net: Network) -> R<Vec<LivePair>> {
    let files = a.all("pair");
    if files.is_empty() {
        return Err("--pair <file> is required".into());
    }
    files
        .iter()
        .map(|f| {
            let mut o = ObjFile::load(f)?;
            if let Some(n) = node {
                refresh(n, &mut o, net)?;
            }
            o.live_pair()
        })
        .collect()
}

/// `--n` repeated, one per pair; the whole pair when absent.
fn parts_of(a: &Args, pairs: &[LivePair]) -> R<Vec<(LivePair, i64)>> {
    let ns = a.all("n");
    if !ns.is_empty() && ns.len() != pairs.len() {
        return Err(format!("{} --pair but {} --n: give one --n per pair, or none for the whole pairs", pairs.len(), ns.len()));
    }
    pairs
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let n = if ns.is_empty() { p.p.size } else { parse_amount(ns[i], p.p.m.scale).map_err(|m| format!("--n: {m}"))? };
            Ok((p.clone(), n))
        })
        .collect()
}

fn describe_fill(f: &FillFacts, ev: &Evidence, m: &Market) {
    let sc = m.scale as i128;
    match ev {
        Evidence::Ask { .. } => println!(
            "evidence fill: the executor BUYS {} tokens at the ask {} KAS, paying {} KAS (it receives the tokens as a holder UTXO)",
            fmt_units(f.fill as i128, sc),
            kas(f.quote),
            kas(f.kas as i64)
        ),
        Evidence::Bid { .. } => println!(
            "evidence fill: the executor SELLS {} tokens into the bid {} KAS, receiving {} KAS",
            fmt_units(f.fill as i128, sc),
            kas(f.quote),
            kas(f.kas as i64)
        ),
    }
}

// ---------------------------------------------------------------- the two-step paths (DESIGN 4.5d)

fn load_pending(a: &Args, flag: &str, node: &mut Option<Node<WsTransport>>, net: Network) -> R<LivePending> {
    load_obj(a, flag, node, net)?.live_pending()
}

fn load_pendings(a: &Args, node: &mut Option<Node<WsTransport>>, net: Network) -> R<Vec<LivePending>> {
    let files = a.all("pending");
    if files.is_empty() {
        return Err("--pending <file> is required (a KpfPending object, written by the proposal)".into());
    }
    files
        .iter()
        .map(|f| {
            let mut o = ObjFile::load(f)?;
            if let Some(n) = node {
                refresh(n, &mut o, net)?;
            }
            o.live_pending()
        })
        .collect()
}

/// Review 4 F4 (DESIGN 4.5e): every pending part must be one a genuine proposal writes (its hashes match its state, it
/// holds its range and refund), and, when the user names its pairs with `--pair`, it must carry one of their covenant
/// ids and keys. A pair file is read as it is (a pair spent by the proposal is gone from the node, but its file still
/// names its id and keys).
fn check_lineage(a: &Args, ws: &[LivePending]) -> R<()> {
    let mut pairs = vec![];
    for f in a.all("pair") {
        let o = ObjFile::load(f)?;
        match o.decoded()? {
            Decoded::Pair(p) => pairs.push((f.to_string(), o.covenant_id, p)),
            _ => return Err(format!("{f} is not a pair")),
        }
    }
    for (i, w) in ws.iter().enumerate() {
        check_pending(w).map_err(|m| format!("pending part {i}: {m}"))?;
        if pairs.is_empty() {
            continue;
        }
        let errs: Vec<String> = pairs.iter().filter_map(|(f, id, p)| check_pending_of(w, *id, p).err().map(|m| format!("{f}: {m}"))).collect();
        if errs.len() == pairs.len() {
            return Err(format!("pending part {i} was not cut from any pair given with --pair: {}", errs.join("; ")));
        }
    }
    Ok(())
}

fn side_word(s: i64) -> &'static str {
    if s == LONG {
        "long"
    } else {
        "short"
    }
}

fn describe_claim(w: &LivePending) -> String {
    let m = &w.w.m;
    let part = format!("{} tokens", fmt_units(w.w.n as i128, m.scale as i128));
    if w.w.kind == KIND_CLOSE {
        format!("the {} closes {part} at {} KAS", side_word(w.w.side), kas(w.w.quote))
    } else {
        format!("the {} of {part} is liquidatable (evidence quote {} KAS)", side_word(w.w.side), kas(w.w.quote))
    }
}

/// DAA scores per second on testnet-10 and mainnet (10 blocks per second).
const DAA_PER_SEC: u64 = 10;

/// A DAA span with its time at 10 DAA per second: "50 DAA, 5 s", "55 DAA, 5.5 s".
fn daa_secs(d: u64) -> String {
    if d % DAA_PER_SEC == 0 {
        format!("{d} DAA, {} s", d / DAA_PER_SEC)
    } else {
        format!("{d} DAA, {}.{} s", d / DAA_PER_SEC, d % DAA_PER_SEC)
    }
}

/// The time left before a pending part can be finalized, in words.
fn finalize_words(w: &LivePending, now: Option<u64>) -> String {
    let from = w.finalize_from();
    match now {
        Some(n) if n >= from => format!("finalize is possible now (from DAA {from}); a challenge or a cure is still accepted until a finalize lands"),
        Some(n) => format!("finalize from DAA {from}: {} from now (DAA {n})", daa_secs(from - n)),
        None => format!("finalize from DAA {from} (give --daa or --node for the time left)"),
    }
}

/// When a guarantor can fast-settle a pending part (DESIGN 4.5f; review 5 F3), in words: from then on there is no cure
/// and no challenge, and a refutation is a dispute of the guarantor's lock that pays the wronged party the cover in cash.
fn guarantee_words(w: &LivePending, now: Option<u64>) -> String {
    let Some(from) = w.guarantee_from() else {
        return format!(
            "no guarantor can fast-settle it (accepted at DAA {} after its evidence stopped being fillable at DAA {}): only the slow path",
            w.daa, w.w.visible_until
        );
    };
    let after = "after that there is no cure and no challenge, and a refutation is a dispute of the guarantor's lock, paid in cash (the cover), not a restored part";
    let what = if w.w.kind == KIND_CLOSE { "a guarantor may settle this close at once" } else { "a guarantor may settle this liquidation once the cure grace has passed" };
    match now {
        Some(n) if n >= from => format!("FAST SETTLEMENT: {what}: possible NOW (from DAA {from}); {after}"),
        Some(n) => format!("FAST SETTLEMENT: {what}: from DAA {from}, {} from now (DAA {n}); {after}", daa_secs(from - n)),
        None => format!("FAST SETTLEMENT: {what}: from DAA {from} (give --daa or --node for the time left); {after}"),
    }
}

/// The proposal's bond and the outputs a proposal writes, before signing.
fn print_proposal(l: &LivePair, n: i64, kind: i64, side: i64, quote: i64, proposer: &[u8; 32]) {
    let po = kpf_protocol::pending::propose_out(&l.clocked(), l.value, n, kind, side, quote, *proposer, 0, 0);
    let w = &po.pending;
    println!(
        "propose (DESIGN 4.5d): nothing settles in this transaction. {} tokens move into a pending part with a bond of {} KAS (refund {} KAS, funded by the executor); after {} DAA anyone may finalize it, and until then anyone may challenge it",
        fmt_units(n as i128, l.p.m.scale as i128),
        kas(w.bond),
        kas(w.refund),
        l.p.m.challenge_daa
    );
    // Review 5 F3: the proposal can also be fast-settled (DESIGN 4.5f).
    println!(
        "  it can also be fast-settled: a guarantor may settle it {} by locking lambda x the cover (and the offer), as finalize would; from then on there is no challenge{}, and a refutation within the dispute window pays the wronged party the cover from the lock",
        if kind == KIND_CLOSE { "as soon as the pending part is accepted".to_string() } else { format!("once the pending part is {} DAA old (the cure grace)", l.p.m.grace_daa) },
        if kind == KIND_CLOSE { "" } else { " and no cure" }
    );
    if let Some(b) = w.contradiction_bound() {
        println!(
            "  it is refuted by a fresh {} {} {} KAS that rests {} DAA from the proposal (the bond then goes to the challenger and the part returns unlisted with its evidence clock S kept: evidence that rested on the pair still counts against it)",
            if w.counter_is_ask() { "ask" } else { "bid" },
            if w.counter_is_ask() { "<=" } else { ">=" },
            kas(b),
            l.p.m.min_rest_daa
        );
    }
    if kind == KIND_LIQ {
        println!(
            "  at finalize the winner keeps both sides of the part (forfeit and keep) and the proposer {} receives the bond and the fee {} KAS; the loser may cure before then by moving its bound to {} KAS (past the claim by the margin g)",
            to_hex(proposer),
            kas(w.fee),
            if w.can_cure() { kas(w.cure_bound) } else { "(no cure: the bound would pass priceMax)".into() }
        );
    }
}

pub fn propose_close_cmd(a: &Args) -> R<()> {
    let mut own = vec!["pair", "side", "n", "offer"];
    own.extend(EV_FLAGS);
    only_with(a, &own)?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let l = load_obj(a, "pair", &mut node, net)?.live_pair()?;
    let sd = side(a.need("side")?)?;
    let n = if a.has("n") { tokens(a, "n", l.p.m.scale)? } else { l.p.size };
    let now = now_daa(a, &mut node)?;
    let eu = evidence_use(a, &mut node, net, l.p.m.scale, now)?;
    print_clock("pair", &l, now);
    print_report(&check_evidence_on(&eu.order, &l.p.m, Some(l.clock()), now), &l.p.m, now);
    let fk = funder_and_keys(a, true)?.expect("funder");
    let owner = if sd == LONG { l.p.long_key } else { l.p.short_key };
    println!("unilateral close of {} by the {}: the owner's key {} must sign (--key)", short_part(&l, n), side_word(sd), to_hex(&owner));
    print_proposal(&l, n, KIND_CLOSE, sd, eu.order.quote(), &owner);
    let opts = fee_opts(a)?;
    let facts = std::cell::RefCell::new(None);
    let offer = price_or(a, "offer", 0)?;
    let m = Member::Propose(Leg { pair: l.clone(), n, offer, act: Act::Close { side: sd } });
    let b = build_funded(a, net, &mut node, &fk.key, &|f| {
        let (b, fa) = evidence_tx_facts(std::slice::from_ref(&m), &eu, f, &opts)?;
        *facts.borrow_mut() = Some(fa);
        Ok(b)
    })?;
    if let Some(f) = facts.borrow().as_ref() {
        describe_fill(f, &eu.order, &l.p.m);
    }
    lock_guard(a, &b, now)?;
    finish(a, "proposal of a unilateral close (price evidence, DESIGN 4.5d)", b, &fk.keys, net, &mut node)
}

pub fn propose_liquidate_cmd(a: &Args) -> R<()> {
    let mut own = vec!["pair", "n", "proposer", "offer"];
    own.extend(EV_FLAGS);
    only_with(a, &own)?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let pairs = load_pairs(a, &mut node, net)?;
    let parts = parts_of(a, &pairs)?;
    let m = pairs[0].p.m.clone();
    let now = now_daa(a, &mut node)?;
    let eu = evidence_use(a, &mut node, net, m.scale, now)?;
    for (i, (p, _)) in parts.iter().enumerate() {
        print_clock(&format!("pair {i}"), p, now);
        print_report(&check_evidence_on(&eu.order, &m, Some(p.clock()), now), &m, now);
    }
    let fk = funder_and_keys(a, true)?.expect("funder");
    let proposer = match a.get("proposer") {
        Some(p) => keys::party(p, net)?,
        None => fk.key,
    };
    let sd = if eu.order.is_ask() { LONG } else { SHORT };
    for (p, n) in &parts {
        println!("propose the liquidation of the {} of {}", side_word(sd), short_part(p, *n));
        print_proposal(p, *n, KIND_LIQ, sd, eu.order.quote(), &proposer);
    }
    let opts = fee_opts(a)?;
    let facts = std::cell::RefCell::new(None);
    let offer = price_or(a, "offer", 0)?;
    let members: Vec<Member> = parts.iter().map(|(p, n)| Member::Propose(Leg { pair: p.clone(), n: *n, offer, act: Act::Liq { side: sd, proposer } })).collect();
    let b = build_funded(a, net, &mut node, &fk.key, &|f| {
        let (b, fa) = evidence_tx_facts(&members, &eu, f, &opts)?;
        *facts.borrow_mut() = Some(fa);
        Ok(b)
    })?;
    if let Some(f) = facts.borrow().as_ref() {
        describe_fill(f, &eu.order, &m);
    }
    lock_guard(a, &b, now)?;
    finish(a, if parts.len() == 1 { "proposal of a liquidation (price evidence, DESIGN 4.5d)" } else { "proposal of a block of liquidations (price evidence, DESIGN 4.5d)" }, b, &fk.keys, net, &mut node)
}

pub fn challenge_cmd(a: &Args) -> R<()> {
    let mut own = vec!["pending", "pair"];
    own.extend(EV_FLAGS);
    only_with(a, &own)?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let ws = load_pendings(a, &mut node, net)?;
    check_lineage(a, &ws)?;
    let m = ws[0].w.m.clone();
    let now = now_daa(a, &mut node)?;
    let eu = evidence_use(a, &mut node, net, m.scale, now)?;
    for (i, w) in ws.iter().enumerate() {
        println!("pending part {i}: {}; its proposal's clock P is DAA {}: counter-evidence counts only for its rest from then on", describe_claim(w), w.daa);
        print_report_k(&check_counter_evidence_on(&eu.order, &m, Some(w.daa as i64), now), &m, now, m.kc_bps);
        println!("  {}", finalize_words(w, now));
        println!("  {}", guarantee_words(w, now));
    }
    let fk = funder_and_keys(a, true)?.expect("funder");
    let bonds: i64 = ws.iter().map(|w| w.w.bond).sum();
    println!(
        "challenge: each part returns to the pair it was cut from, unlisted, with that pair's evidence clock S kept (evidence that rested on it still counts); the bonds, {} KAS, go to the executor (the challenger)",
        kas(bonds)
    );
    let opts = fee_opts(a)?;
    let facts = std::cell::RefCell::new(None);
    let members: Vec<Member> = ws.iter().map(|w| Member::Challenge(w.clone())).collect();
    let b = build_funded(a, net, &mut node, &fk.key, &|f| {
        let (b, fa) = evidence_tx_facts(&members, &eu, f, &opts)?;
        *facts.borrow_mut() = Some(fa);
        Ok(b)
    })?;
    if let Some(f) = facts.borrow().as_ref() {
        describe_fill(f, &eu.order, &m);
    }
    lock_guard(a, &b, now)?;
    finish(a, "challenge of a pending claim (counter-evidence, DESIGN 4.5d)", b, &fk.keys, net, &mut node)
}

pub fn cure_cmd(a: &Args) -> R<()> {
    let own = vec!["pending", "daa", "pair"];
    only_with(a, &own)?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let w = load_pending(a, "pending", &mut node, net)?;
    if w.w.kind == KIND_LIQ {
        check_lineage(a, std::slice::from_ref(&w))?;
    }
    let now = now_daa(a, &mut node)?;
    let loser = if w.w.side == LONG { w.w.long_key } else { w.w.short_key };
    println!("pending part: {}; {}", describe_claim(&w), finalize_words(&w, now));
    println!("  {}", guarantee_words(&w, now));
    if w.w.kind == KIND_LIQ && w.w.can_cure() {
        println!(
            "cure: the {} (key {}, --key) moves its bound to {} KAS (no quote within the margin g of the claim reopens it); the funder pays {} KAS in all besides the network fee ({} KAS of margin, and any part of the cured pair's floor the pending part does not hold, such as its carrier when the part is smaller than the pair); the proposer is repaid its refund {} KAS",
            side_word(w.w.side),
            to_hex(&loser),
            kas(w.w.cure_bound),
            kas(w.w.cure_total(w.value)),
            kas(w.w.cure_add()),
            kas(w.w.refund)
        );
    }
    let fk = funder_and_keys(a, true)?.expect("funder");
    let opts = fee_opts(a)?;
    let b = build_funded(a, net, &mut node, &fk.key, &|f| kpf_protocol::evidence::cure(&w, f, &opts))?;
    finish(a, "cure of a pending liquidation (DESIGN 4.5d)", b, &fk.keys, net, &mut node)
}

pub fn finalize_cmd(a: &Args) -> R<()> {
    let own = vec!["pending", "daa", "pair"];
    only_with(a, &own)?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let w = load_pending(a, "pending", &mut node, net)?;
    check_lineage(a, std::slice::from_ref(&w))?;
    let now = now_daa(a, &mut node)?;
    println!("pending part: {}; {}", describe_claim(&w), finalize_words(&w, now));
    if let Some(n) = now {
        if n < w.finalize_from() {
            let msg = format!("this part can be finalized only from DAA {} (its UTXO is {} DAA old, the window is {})", w.finalize_from(), n.saturating_sub(w.daa), w.w.m.challenge_daa);
            if a.has("submit") {
                return Err(msg);
            }
            println!("WARNING: {msg}");
        }
    }
    if w.w.kind == KIND_CLOSE {
        let (lp, sp) = w.w.finalize_close(w.value);
        println!("finalize: the long receives {} KAS, the short {} KAS (the closer's payout includes its refund)", kas(lp), kas(sp));
    } else {
        let (fv, pay) = w.w.finalize_forfeit(w.value);
        println!(
            "finalize: forfeit and keep: the {} owns both sides of the part ({} KAS); the proposer {} receives {} KAS (bond and fee)",
            side_word(3 - w.w.side),
            kas(fv),
            to_hex(&w.w.proposer_key),
            kas(pay)
        );
        println!(
            "  a part whose two sides have one owner cannot be liquidated (DESIGN 4.5e); the winner closes it alone (legacy coop-close with its key twice) or lists a side and sells it from DAA S' + 4R (S' the forfeited part's DAA); a buyer enters healthy at its own price"
        );
    }
    let fk = funder_and_keys(a, true)?.expect("funder");
    let opts = fee_opts(a)?;
    let b = build_funded(a, net, &mut node, &fk.key, &|f| kpf_protocol::evidence::finalize(&w, f, &opts))?;
    finish(a, "finalize of a pending claim (DESIGN 4.5d)", b, &fk.keys, net, &mut node)
}

// ---------------------------------------------------------------- watch

/// Every object file of a directory (the out-dir of `kpf` builders, or files a watcher collects).
fn scan_dir(dir: &str) -> R<Vec<ObjFile>> {
    let mut v = vec![];
    let rd = std::fs::read_dir(dir).map_err(|e| format!("{dir}: {e}"))?;
    let mut paths: Vec<_> = rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
    paths.sort();
    for p in paths {
        if let Ok(o) = ObjFile::load(&p.display().to_string()) {
            v.push(o);
        }
    }
    Ok(v)
}

/// `watch`: for the user's pairs, every pending claim against them (a KpfPending of the pair's covenant id and keys),
/// how long before it can be finalized, whether one of the given resting orders refutes it now, and the command to do so.
pub fn watch_cmd(a: &Args) -> R<()> {
    a.only(&["pair", "pending", "lock", "scan", "order", "seller", "node", "daa", "funder", "json"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let now = now_daa(a, &mut node)?;
    let pair_files = a.all("pair");
    if pair_files.is_empty() {
        return Err("--pair <file> is required (one per pair to watch)".into());
    }
    // The pairs: their covenant id and keys (a pair spent by a proposal is gone from the node, but its file still names it).
    let mut pairs: Vec<(String, ObjFile, Pair, bool)> = vec![];
    for f in &pair_files {
        let mut o = ObjFile::load(f)?;
        let p = match o.decoded()? {
            Decoded::Pair(p) => p,
            _ => return Err(format!("{f} is not a pair")),
        };
        let live = match &mut node {
            Some(n) => refresh(n, &mut o, net).is_ok(),
            None => true,
        };
        pairs.push((f.to_string(), o, p, live));
    }
    // The candidate pending parts: given files and every pending object of the scanned directories.
    let mut cands: Vec<(String, ObjFile)> = vec![];
    // Locks of fast-settled claims (DESIGN 4.5f): given files and every lock object of the scanned directories.
    let mut lock_cands: Vec<(String, ObjFile)> = vec![];
    for f in a.all("lock") {
        lock_cands.push((f.to_string(), ObjFile::load(f)?));
    }
    for f in a.all("pending") {
        cands.push((f.to_string(), ObjFile::load(f)?));
    }
    for d in a.all("scan") {
        for o in scan_dir(d)? {
            if matches!(o.decoded(), Ok(Decoded::Lock(_))) {
                lock_cands.push((format!("{d}/{}:{}", o.op.transaction_id, o.op.index), o.clone()));
            }
            if matches!(o.decoded(), Ok(Decoded::Pending(_))) {
                cands.push((format!("{d}/{}:{}", o.op.transaction_id, o.op.index), o));
            }
        }
    }
    let orders: Vec<(String, kpf_protocol::kob::Evidence)> = a
        .all("order")
        .iter()
        .map(|f| {
            let mut k = KobFile::load(f)?;
            if let Some(n) = &mut node {
                refresh(n, &mut k.obj, net)?;
                if let Some(c) = &mut k.custody {
                    refresh(n, c, net)?;
                }
            }
            Ok((f.to_string(), k.evidence()?))
        })
        .collect::<R<_>>()?;
    let node_flag = a.get("node").map(|u| format!(" --node {u}")).unwrap_or_default();
    let funder = a.get("funder").unwrap_or("FUNDER.json");
    let mut report: Vec<Value> = vec![];
    let mut found = 0;
    for (pf, o, p, live) in &pairs {
        let mut entry = json!({"pair": pf, "covenantId": o.covenant_id.to_string(), "live": live, "pending": [], "locks": []});
        if !a.has("json") {
            println!(
                "pair {pf}: {} tokens, range {} .. {} KAS{}",
                fmt_units(p.size as i128, p.m.scale as i128),
                kas(p.bl),
                kas(p.bs),
                if *live { "" } else { "  (its UTXO is no longer at the node: spent, perhaps by a proposal)" }
            );
        }
        for (wf, wo) in &cands {
            let Ok(Decoded::Pending(w)) = wo.decoded() else { continue };
            if wo.covenant_id != o.covenant_id || w.long_key != p.long_key || w.short_key != p.short_key {
                continue;
            }
            let mut wo = wo.clone();
            let still = match &mut node {
                Some(n) => refresh(n, &mut wo, net).is_ok(),
                None => wo.daa.is_some(),
            };
            if !still {
                if !a.has("json") {
                    println!("  {wf}: a pending part of this pair that is no longer live (challenged, cured or finalized), or whose DAA is unknown");
                }
                continue;
            }
            let lw = wo.live_pending()?;
            if let Err(m) = check_pending(&lw) {
                if !a.has("json") {
                    println!("  {wf}: NOT a pending part of a real proposal, ignored: {m}");
                }
                continue;
            }
            found += 1;
            let threatened = if lw.w.kind == KIND_CLOSE { 3 - lw.w.side } else { lw.w.side };
            // What KpfPending.challenge needs of the fill: k_c times the part (review 4, F2).
            let need = needed_counter_fill(&lw.w.m, lw.w.n);
            let mut refuters = vec![];
            for (of, ev) in &orders {
                let kind_ok = ev.is_ask() == lw.w.counter_is_ask();
                let contra = lw.w.contradicts(ev.quote());
                let covers = ev.fill_cap() >= need;
                let rep = check_counter_evidence_on(ev, &lw.w.m, Some(lw.daa as i64), now);
                let ok = kind_ok && contra && covers && rep.problems.is_empty() && rep.dead.is_empty();
                refuters.push((of.clone(), ok, kind_ok, contra, covers, ev.fill_cap(), rep));
            }
            let bound = lw.w.contradiction_bound();
            if a.has("json") {
                entry["pending"].as_array_mut().expect("array").push(json!({
                    "file": wf, "claim": describe_claim(&lw), "threatenedSide": side_word(threatened), "proposalDaa": lw.daa,
                    "guaranteeFrom": lw.guarantee_from(),
                    "guaranteeInDaa": lw.guarantee_from().and_then(|g| now.map(|n| g.saturating_sub(n))),
                    "cureUntilGuaranteeable": lw.w.can_cure().then(|| lw.guarantee_from()).flatten(),
                    "finalizeFrom": lw.finalize_from(),
                    "finalizeInDaa": now.map(|n| lw.finalize_from().saturating_sub(n)),
                    "finalizeInSeconds": now.map(|n| lw.finalize_from().saturating_sub(n) as f64 / DAA_PER_SEC as f64),
                    "bond": lw.w.bond, "refutationBound": bound, "counterKind": if lw.w.counter_is_ask() { "ask" } else { "bid" },
                    "cureBound": lw.w.can_cure().then_some(lw.w.cure_bound),
                    "counterFillNeeded": need,
                    "refutingOrders": refuters.iter().filter(|r| r.1).map(|r| json!({"order": r.0, "restEnd": r.6.rest_end})).collect::<Vec<_>>(),
                }));
                continue;
            }
            println!("  PENDING {wf}: {}; it threatens the {}", describe_claim(&lw), side_word(threatened));
            // Review 5 F3 (DESIGN 4.5g): the fast-path deadline first, then the cure (the threatened side's own move,
            // which needs no counter order), then the slow path.
            println!("    {}", guarantee_words(&lw, now));
            if lw.w.can_cure() {
                let lk = if lw.w.side == LONG { "LONG-KEY.json" } else { "SHORT-KEY.json" };
                let by = match lw.guarantee_from() {
                    Some(g) => format!(" before DAA {g} (after it a guarantor can settle the claim and the cure is gone)"),
                    None => " before a finalize lands".to_string(),
                };
                println!(
                    "    CURE{by}: the {} cures it, its funder paying {} KAS in all ({} KAS of margin; bound to {} KAS): kpf legacy cure --pending {wf} --pair {pf} --key {lk} --funder {funder}{node_flag} --submit",
                    side_word(lw.w.side),
                    kas(lw.w.cure_total(lw.value)),
                    kas(lw.w.cure_add()),
                    kas(lw.w.cure_bound)
                );
            }
            println!("    slow path: {}", finalize_words(&lw, now));
            match bound {
                Some(b) => println!(
                    "    refuted by a {} {} {} KAS resting {} from DAA {} (the proposal's clock) and fillable {} after; the challenger receives the bond {} KAS",
                    if lw.w.counter_is_ask() { "ask" } else { "bid" },
                    if lw.w.counter_is_ask() { "<=" } else { ">=" },
                    kas(b),
                    daa_secs(lw.w.m.min_rest_daa.max(0) as u64),
                    lw.daa,
                    daa_secs(lw.w.m.min_evidence_life.max(0) as u64),
                    kas(lw.w.bond)
                ),
                None => println!("    no quote refutes it"),
            }
            if orders.is_empty() {
                println!("    no resting orders given (--order ORDER.json): none checked");
            }
            for (of, ok, kind_ok, contra, covers, cap, rep) in &refuters {
                if *ok {
                    let wait = match now {
                        Some(n) if n < rep.rest_end => format!(" once it has rested (from DAA {}, {} from now)", rep.rest_end, daa_secs(rep.rest_end - n)),
                        _ => String::new(),
                    };
                    let seller = if lw.w.counter_is_ask() { String::new() } else { format!(" --seller {}", a.get("seller").unwrap_or("YOUR-TOKENS.json")) };
                    println!("    REFUTES IT: {of}{wait}. Run:");
                    println!("      kpf legacy challenge --pending {wf} --evidence {of}{seller} --funder {funder}{node_flag} --submit");
                } else {
                    let why = if !kind_ok {
                        format!("it is {}; this claim needs {}", if lw.w.counter_is_ask() { "a bid" } else { "an ask" }, if lw.w.counter_is_ask() { "an ask" } else { "a bid" })
                    } else if !contra {
                        "its quote does not contradict the claim by the margin g".to_string()
                    } else if !covers {
                        format!(
                            "it can fill {} tokens in one fill, fewer than the {} tokens (k_c = {} bps times the part) a challenge must fill",
                            fmt_units(*cap as i128, lw.w.m.scale as i128),
                            fmt_units(need as i128, lw.w.m.scale as i128),
                            lw.w.m.kc_bps
                        )
                    } else {
                        rep.problems.iter().chain(rep.dead.iter()).cloned().collect::<Vec<_>>().join("; ")
                    };
                    println!("    {of}: does not refute it: {why}");
                }
            }
            println!("    after the window anyone may end it: kpf legacy finalize --pending {wf} --funder {funder}{node_flag} --submit");
        }
        found += watch_locks(a, pf, o, p, &lock_cands, &orders, &mut node, net, now, funder, &node_flag, &mut entry)?;
        report.push(entry);
    }
    if a.has("json") {
        println!("{}", serde_json::to_string_pretty(&json!({"daa": now, "pairs": report})).expect("json"));
    } else if found == 0 {
        println!(
            "no pending claim and no disputable fast-settled claim found against these pairs among {} pending and {} lock object(s) given. A node lists UTXOs by address only, not by covenant id, so a pending part or a lock is found from its object file: pass --pending FILE, --lock FILE or --scan DIR (where proposals and guarantees are written)",
            cands.len(),
            lock_cands.len()
        );
    }
    Ok(())
}

// ---------------------------------------------------------------- evidence (the check)

pub fn evidence_cmd(a: &Args) -> R<()> {
    a.only(&["order", "pair", "pending", "daa", "node", "json", "allow-dead-evidence"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let file = load_kob(a, "order", &mut node, net)?;
    if a.has("pending") {
        return counter_evidence(a, &file, &mut node, net);
    }
    let l = load_obj(a, "pair", &mut node, net)?.live_pair()?;
    let now = now_daa(a, &mut node)?;
    let m = &l.p.m;
    let ev = file.evidence()?;
    let rep = check_evidence_on(&ev, m, Some(l.clock()), now);
    let mut problems = rep.problems.clone();
    if let Err(w) = supports_token_program(m) {
        problems.push(w);
    }
    let verdicts = pair_verdicts(&rep, &l.p);
    if a.has("json") {
        let v: Vec<Value> = verdicts.iter().map(|v| json!({"path": v.path, "ok": v.ok, "why": v.why})).collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "kind": rep.kind, "quote": rep.quote, "capacity": rep.capacity, "covers": rep.covers, "exposed": rep.exposed, "restEnd": rep.rest_end,
                "clockStart": l.clock(), "since": l.p.since, "handoverFrom": l.handover_from(), "liveUntil": rep.live_until, "dead": rep.dead,
                "usable": problems.is_empty() && rep.waiting.is_empty() && rep.dead.is_empty(), "problems": problems, "waiting": rep.waiting, "notes": rep.notes, "pair": v,
            }))
            .expect("json")
        );
    } else {
        let mut r2 = rep.clone();
        r2.problems = problems.clone();
        print_clock("pair", &l, now);
        print_report(&r2, m, now);
        println!("what it lets this pair do ({} tokens, range {} .. {} KAS):", fmt_units(l.p.size as i128, m.scale as i128), kas(l.p.bl), kas(l.p.bs));
        for v in &verdicts {
            println!("  {:<36} {}  {}", v.path, if v.ok { "yes" } else { "no " }, v.why);
        }
        println!(
            "the executor funds the evidence fill itself: for an ask it pays the ask's price for every token it takes (and keeps the tokens); for a bid it sells tokens of its own (--seller). See docs/TESTNET.md."
        );
    }
    let dead_ok = rep.dead.is_empty() || a.has("allow-dead-evidence");
    if problems.is_empty() && rep.waiting.is_empty() && dead_ok {
        Ok(())
    } else if problems.is_empty() && rep.waiting.is_empty() {
        Err("this order is dead (soft-expired): it is refused as evidence (pass --allow-dead-evidence only to sweep it in a test)".into())
    } else {
        Err("this order cannot serve as evidence for this pair now".into())
    }
}

/// `evidence --pending`: can this order refute the pending claim (DESIGN 4.5d): the opposite kind, a quote beyond the
/// claim by the margin g, and rested on the proposal's clock P with the evidence life after it.
fn counter_evidence(a: &Args, file: &KobFile, node: &mut Option<Node<WsTransport>>, net: Network) -> R<()> {
    let w = load_pending(a, "pending", node, net)?;
    let now = now_daa(a, node)?;
    let m = &w.w.m;
    let ev = file.evidence()?;
    let rep = check_counter_evidence_on(&ev, m, Some(w.daa as i64), now);
    let kind_ok = ev.is_ask() == w.w.counter_is_ask();
    let contra = w.w.contradicts(ev.quote());
    let bound = w.w.contradiction_bound();
    // KpfPending.challenge needs a fill of k_c times the part (review 4, F2), and a genuine pending part (F4).
    let need = needed_counter_fill(m, w.w.n);
    let covers = ev.fill_cap() >= need;
    let genuine = check_pending(&w).err().map(|e| e.to_string());
    let refutes = kind_ok && contra && covers && genuine.is_none() && rep.usable();
    if a.has("json") {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "claim": describe_claim(&w), "counterKind": if w.w.counter_is_ask() { "ask" } else { "bid" }, "refutationBound": bound,
                "kind": rep.kind, "quote": rep.quote, "contradicts": kind_ok && contra, "restEnd": rep.rest_end, "finalizeFrom": w.finalize_from(),
                "capacity": ev.fill_cap(), "counterFillNeeded": need, "covers": covers, "genuine": genuine.is_none(),
                "problems": rep.problems, "waiting": rep.waiting, "dead": rep.dead, "refutes": refutes,
            }))
            .expect("json")
        );
    } else {
        println!("pending part: {}; proposal clock P = DAA {}; {}", describe_claim(&w), w.daa, finalize_words(&w, now));
        print_report_k(&rep, m, now, m.kc_bps);
        let sc = m.scale as i128;
        match (kind_ok, contra, bound) {
            _ if genuine.is_some() => println!("  does not refute it: {}", genuine.as_deref().unwrap_or_default()),
            (false, _, _) => println!("  does not refute it: the claim needs {}", if w.w.counter_is_ask() { "an ask" } else { "a bid" }),
            (true, false, Some(b)) => println!("  does not refute it: a quote {} {} KAS is needed (margin g {} bps)", if w.w.counter_is_ask() { "<=" } else { ">=" }, kas(b), m.g_bps),
            (true, false, None) => println!("  does not refute it: no quote does"),
            (true, true, _) if !covers => println!(
                "  does not refute it: it can fill {} tokens in one fill, fewer than the {} tokens a challenge must fill (k_c = {} bps times the part of {} tokens)",
                fmt_units(ev.fill_cap() as i128, sc),
                fmt_units(need as i128, sc),
                m.kc_bps,
                fmt_units(w.w.n as i128, sc)
            ),
            (true, true, _) if refutes => println!("  REFUTES the claim now: kpf legacy challenge --pending <file> --evidence <this order>"),
            (true, true, _) => println!("  its quote contradicts the claim; it refutes it once the problems above are gone"),
        }
    }
    if refutes {
        Ok(())
    } else {
        Err("this order does not refute the pending claim now".into())
    }
}

// ---------------------------------------------------------------- legacy kob-file

pub fn kob_file_cmd(a: &Args) -> R<()> {
    a.only(&["redeem", "outpoint", "amount", "daa", "covenant-id", "custody", "out", "node"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let redeem = from_hex(a.need("redeem")?).map_err(e)?;
    let op = a.need("outpoint")?;
    let (txid, idx) = op.split_once(':').ok_or("--outpoint is TXID:INDEX")?;
    let op = TransactionOutpoint { transaction_id: TransactionId::from_bytes(hex32(txid).map_err(e)?), index: idx.parse().map_err(|_| "the outpoint index is not an integer")? };
    let obj = KobObj::decode(&redeem).map_err(e)?;
    let mut o = ObjFile {
        op,
        amount: if a.has("amount") { int(a, "amount")? as u64 } else { 0 },
        daa: if a.has("daa") { Some(int(a, "daa")? as u64) } else { None },
        covenant_id: match a.get("covenant-id") {
            Some(h) => kaspa_consensus_core::Hash::from_bytes(hex32(h).map_err(e)?),
            None => Default::default(),
        },
        redeem,
    };
    if let Some(n) = &mut node {
        refresh(n, &mut o, net)?;
    } else if !a.has("amount") || !a.has("daa") {
        return Err("give --amount (sompi), --daa and --covenant-id of the UTXO, or --node to read them from the node (the DAA is not assumed: the evidence rest depends on it)".into());
    }
    let custody = match a.get("custody") {
        Some(c) => Some(ObjFile::load(c)?),
        None => None,
    };
    if matches!(obj, KobObj::Ask(_)) && custody.is_none() {
        println!("note: an ask needs its custody UTXO (the token UTXO owned by its covenant id): add it with --custody <file>");
    }
    let doc = KobFile { obj: o, custody }.to_json(net);
    match a.get("out") {
        Some(p) => {
            write_json(Path::new(p), &doc)?;
            println!("written: {p} ({})", obj.kind());
        }
        None => println!("{}", serde_json::to_string_pretty(&doc).expect("json")),
    }
    Ok(())
}

// ---------------------------------------------------------------- guaranteed fast settlement (DESIGN 4.5f)

fn load_locks(a: &Args, node: &mut Option<Node<WsTransport>>, net: Network) -> R<Vec<(String, LiveLock)>> {
    let files = a.all("lock");
    if files.is_empty() {
        return Err("--lock <file> is required (a KpfLock object, written by the guarantee)".into());
    }
    files
        .iter()
        .map(|f| {
            let mut o = ObjFile::load(f)?;
            if let Some(n) = node {
                refresh(n, &mut o, net)?;
            }
            Ok((f.to_string(), o.live_lock()?))
        })
        .collect()
}

/// The time left in a lock's window, in words.
fn lock_words(l: &LiveLock, now: Option<u64>) -> String {
    // Review 5, wording note 1: the deadline to act is the last DAA a new counter order can be placed (it must still rest
    // R), not the rest end itself; an order already resting counts if its own rest ends by the rest deadline.
    let deadline = l.rest_deadline();
    let place = l.order_deadline();
    let release = l.release_from();
    let r = l.l.m.min_rest_daa;
    match now {
        Some(n) if n >= release => format!(
            "the window is over: a release is valid now (from DAA {release}); a dispute with counter-evidence that had rested by DAA {deadline} is still valid until a release lands"
        ),
        Some(n) if (n as i64) > deadline => format!("counter-evidence must have rested by DAA {deadline} (passed); release from DAA {release}, {} from now", daa_secs(release - n)),
        Some(n) if (n as i64) > place => format!(
            "too late to place a new counter order (it must rest {r} DAA and be done by DAA {deadline}); only an order already resting that is done by DAA {deadline} disputes it; release from DAA {release}"
        ),
        Some(n) => format!(
            "disputable: a new counter order must be placed by DAA {place} ({} from now) to finish its {r} DAA rest by DAA {deadline}; an order already resting counts if its rest ends by then; release from DAA {release}",
            daa_secs((place - n as i64).max(0) as u64)
        ),
        None => format!(
            "disputable: a new counter order must be placed by DAA {place} (its {r} DAA rest done by DAA {deadline}); release from DAA {release} (give --daa or --node for the time left)"
        ),
    }
}

pub fn guarantee_cmd(a: &Args) -> R<()> {
    let own = vec!["pending", "pair", "owner", "daa"];
    only_with(a, &own)?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let w = load_pending(a, "pending", &mut node, net)?;
    check_lineage(a, std::slice::from_ref(&w))?;
    let now = now_daa(a, &mut node)?;
    let fk = funder_and_keys(a, true)?.expect("funder");
    let owner = match a.get("owner") {
        Some(o) => keys::party(o, net)?,
        None => fk.key,
    };
    let cover = w.w.guarantee_cover(w.value);
    let lock = w.w.lock_min(w.value);
    println!("pending part: {}; its proposal's clock P is DAA {}", describe_claim(&w), w.daa);
    println!(
        "guarantee (DESIGN 4.5f): the claim settles now, exactly as finalize would; the guarantor {} locks {} KAS (lambda {} bps x the cover {} KAS, the value this settlement moves away from the {}, plus the proposer's offer {} KAS) for {} DAA",
        to_hex(&owner),
        kas(lock),
        w.w.m.lock_bps,
        kas(cover),
        side_word(if w.w.kind == KIND_CLOSE { 3 - w.w.side } else { w.w.side }),
        kas(w.w.offer),
        w.w.m.dispute_daa
    );
    if w.w.kind == KIND_CLOSE {
        let (lp, sp) = w.w.guarantee_close(w.value);
        println!("  the long receives {} KAS, the short {} KAS now (the closer's payout less its offer)", kas(lp), kas(sp));
    } else {
        let (fv, pay) = w.w.guarantee_forfeit(w.value);
        println!("  forfeit and keep: the {} owns both sides ({} KAS); the proposer receives {} KAS now (bond and fee less its offer)", side_word(3 - w.w.side), kas(fv), kas(pay));
    }
    match w.w.contradiction_bound() {
        Some(b) => println!(
            "  RISK: if a {} {} {} KAS rests {} DAA from P and finishes resting within the window, anyone disputes the lock: the wronged party is paid the whole cover from it, the disputer keeps (lambda - 1) x cover, the rest is burned; you lose the whole lock. Do not guarantee on a book with nobody to arbitrage an order at that bound within the rest: there the party the claim settles against can place and fill that order itself and take the cover and the reward, the whole lock less the offer.",
            if w.w.counter_is_ask() { "ask" } else { "bid" },
            if w.w.counter_is_ask() { "<=" } else { ">=" },
            kas(b),
            w.w.m.min_rest_daa
        ),
        None => println!("  no quote in 0..=priceMax disputes this claim"),
    }
    if !w.w.guaranteeable_at(w.daa) {
        return Err(format!(
            "this pending part was accepted at DAA {} after its proposal's evidence stopped being fillable by conforming matchers (DAA {}): it cannot be guaranteed, only challenged, cured or finalized",
            w.daa, w.w.visible_until
        ));
    }
    let from = w.w.guarantee_from(w.daa);
    if let Some(n) = now {
        if n < from {
            let msg = format!("a liquidation can be guaranteed only once its pending part is {} DAA old (the loser's cure grace): from DAA {from}, {} from now", w.w.m.grace_daa, daa_secs(from - n));
            if a.has("submit") {
                return Err(msg);
            }
            println!("WARNING: {msg}");
        }
    }
    let opts = fee_opts(a)?;
    let b = build_funded(a, net, &mut node, &fk.key, &|f| kpf_protocol::evidence::guarantee(&w, &owner, f, &opts))?;
    finish(a, "guaranteed fast settlement of a pending claim (DESIGN 4.5f)", b, &fk.keys, net, &mut node)
}

pub fn dispute_cmd(a: &Args) -> R<()> {
    let mut own = vec!["lock"];
    own.extend(EV_FLAGS);
    only_with(a, &own)?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let locks = load_locks(a, &mut node, net)?;
    let m = locks[0].1.l.m.clone();
    let now = now_daa(a, &mut node)?;
    let eu = evidence_use(a, &mut node, net, m.scale, now)?;
    let quote = eu.order.quote();
    for (f, l) in &locks {
        check_lock(l).map_err(|e| format!("{f}: {e}"))?;
        println!("lock {f}: {} KAS of the guarantor {}; {}", kas(l.value as i64), to_hex(&l.l.owner), lock_words(l, now));
        print_report_k(&check_counter_evidence_on(&eu.order, &m, Some(l.l.clock), now), &m, now, m.kc_bps);
        println!(
            "  the wronged party {} is paid the whole cover {} KAS (whatever the counter quote; this one is {} KAS); the executor keeps the reward {} KAS; {} KAS are burned",
            to_hex(&l.l.victim),
            kas(l.l.victim_pay()),
            kas(quote),
            kas(l.l.reward()),
            kas(l.l.burn(l.value))
        );
    }
    let fk = funder_and_keys(a, true)?.expect("funder");
    let opts = fee_opts(a)?;
    let facts = std::cell::RefCell::new(None);
    let members: Vec<Member> = locks.iter().map(|(_, l)| Member::Dispute(l.clone())).collect();
    let b = build_funded(a, net, &mut node, &fk.key, &|f| {
        let (b, fa) = evidence_tx_facts(&members, &eu, f, &opts)?;
        *facts.borrow_mut() = Some(fa);
        Ok(b)
    })?;
    if let Some(f) = facts.borrow().as_ref() {
        describe_fill(f, &eu.order, &m);
    }
    lock_guard(a, &b, now)?;
    finish(a, "dispute of a fast-settled claim (counter-evidence, DESIGN 4.5f)", b, &fk.keys, net, &mut node)
}

pub fn release_cmd(a: &Args) -> R<()> {
    let own = vec!["lock", "daa"];
    only_with(a, &own)?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let locks = load_locks(a, &mut node, net)?;
    if locks.len() != 1 {
        return Err("release one lock at a time (--lock FILE)".into());
    }
    let (_, l) = &locks[0];
    let now = now_daa(a, &mut node)?;
    println!("lock: {} KAS to the guarantor {}; {}", kas(l.value as i64), to_hex(&l.l.owner), lock_words(l, now));
    if let Some(n) = now {
        if n < l.release_from() {
            let msg = format!("this lock can be released only from DAA {} (its UTXO is {} DAA old, the window is {})", l.release_from(), n.saturating_sub(l.daa), l.l.m.dispute_daa);
            if a.has("submit") {
                return Err(msg);
            }
            println!("WARNING: {msg}");
        }
    }
    let fk = funder_and_keys(a, true)?.expect("funder");
    let opts = fee_opts(a)?;
    let b = build_funded(a, net, &mut node, &fk.key, &|f| kpf_protocol::evidence::release(l, f, &opts))?;
    finish(a, "release of a guarantor's lock (DESIGN 4.5f)", b, &fk.keys, net, &mut node)
}

/// `watch` for fast-settled claims (DESIGN 4.5f): every lock among the candidates whose claim was cut from one of the
/// user's pairs (the lock's claim id is the pair's covenant id) and whose wronged party is one of its keys, with the time
/// left in its window, which of the given resting orders dispute it, and the exact command.
#[allow(clippy::too_many_arguments)]
fn watch_locks(
    a: &Args,
    pf: &str,
    o: &ObjFile,
    p: &Pair,
    locks: &[(String, ObjFile)],
    orders: &[(String, kpf_protocol::kob::Evidence)],
    node: &mut Option<Node<WsTransport>>,
    net: Network,
    now: Option<u64>,
    funder: &str,
    node_flag: &str,
    entry: &mut Value,
) -> R<usize> {
    let mut found = 0;
    for (lf, lo) in locks {
        let Ok(Decoded::Lock(l)) = lo.decoded() else { continue };
        if l.claim_id != o.covenant_id || (l.victim != p.long_key && l.victim != p.short_key) {
            continue;
        }
        let mut lo = lo.clone();
        let still = match node {
            Some(n) => refresh(n, &mut lo, net).is_ok(),
            None => lo.daa.is_some(),
        };
        if !still {
            if !a.has("json") {
                println!("  {lf}: a lock of a fast-settled claim on this pair that is no longer live (disputed or released), or whose DAA is unknown");
            }
            continue;
        }
        let ll = lo.live_lock()?;
        if let Err(m) = check_lock(&ll) {
            if !a.has("json") {
                println!("  {lf}: NOT a lock a guarantee writes, ignored: {m}");
            }
            continue;
        }
        found += 1;
        let need = needed_counter_fill(&ll.l.m, ll.l.n);
        let mut hits = vec![];
        for (of, ev) in orders {
            let rep = check_counter_evidence_on(ev, &ll.l.m, Some(ll.l.clock), now);
            let ok = ev.fill_cap() >= need && rep.problems.is_empty() && rep.dead.is_empty() && check_dispute(&ll, ev, rep.rest_end).is_ok();
            let why = if ok {
                String::new()
            } else if ev.fill_cap() < need {
                format!("it can fill fewer than the {} tokens a dispute must fill", fmt_units(need as i128, ll.l.m.scale as i128))
            } else {
                check_dispute(&ll, ev, rep.rest_end).err().map(|e| e.to_string()).unwrap_or_else(|| rep.problems.iter().chain(rep.dead.iter()).cloned().collect::<Vec<_>>().join("; "))
            };
            hits.push((of.clone(), ok, why, ev.quote(), rep.rest_end));
        }
        let victim_side = if ll.l.victim == p.long_key { "long" } else { "short" };
        if a.has("json") {
            entry["locks"].as_array_mut().expect("array").push(json!({
                "file": lf, "lockValue": ll.value, "guarantor": to_hex(&ll.l.owner), "victimSide": victim_side, "cover": ll.l.cover,
                "restDeadline": ll.rest_deadline(), "releaseFrom": ll.release_from(),
                "disputableForDaa": now.map(|n| (ll.rest_deadline() - n as i64).max(0)),
                "disputeBound": ll.l.contradiction_bound(), "counterKind": if ll.l.counter_is_ask() { "ask" } else { "bid" },
                "counterFillNeeded": need,
                "restitution": ll.l.victim_pay(),
                "orderDeadline": ll.order_deadline(),
                "disputingOrders": hits.iter().filter(|h| h.1).map(|h| json!({"order": h.0, "restitution": ll.l.victim_pay(), "restEnd": h.4})).collect::<Vec<_>>(),
            }));
            continue;
        }
        println!(
            "  FAST-SETTLED {lf}: the claim settled at once against the {victim_side} (cover {} KAS); the guarantor's lock holds {} KAS. {}",
            kas(ll.l.cover),
            kas(ll.value as i64),
            lock_words(&ll, now)
        );
        if let Some(b) = ll.l.contradiction_bound() {
            println!(
                "    disputed by a {} {} {} KAS resting {} from DAA {} (the claim's clock), fillable {} after, done resting by DAA {}; the {victim_side} is then paid the whole cover, whichever such order is used and whoever disputes",
                if ll.l.counter_is_ask() { "ask" } else { "bid" },
                if ll.l.counter_is_ask() { "<=" } else { ">=" },
                kas(b),
                daa_secs(ll.l.m.min_rest_daa.max(0) as u64),
                ll.l.clock,
                daa_secs(ll.l.m.min_evidence_life.max(0) as u64),
                ll.rest_deadline()
            );
        }
        if orders.is_empty() {
            println!("    no resting orders given (--order ORDER.json): none checked");
        }
        for (of, ok, why, q, _) in &hits {
            if *ok {
                let seller = if ll.l.counter_is_ask() { String::new() } else { format!(" --seller {}", a.get("seller").unwrap_or("YOUR-TOKENS.json")) };
                println!("    DISPUTES IT: {of} at {} KAS (the {victim_side} would receive the cover, {} KAS). Run:", kas(*q), kas(ll.l.victim_pay()));
                println!("      kpf legacy dispute --lock {lf} --evidence {of}{seller} --funder {funder}{node_flag} --submit");
            } else {
                println!("    {of}: does not dispute it: {why}");
            }
        }
    }
    let _ = pf;
    Ok(found)
}
