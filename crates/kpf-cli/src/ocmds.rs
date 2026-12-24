//! The commands of oracle-only markets (docs/DESIGN-ORACLE-IMPL.md, third slice; runbook: docs/TESTNET.md). Offline
//! unless `--node` is given, nothing submitted without `--submit`, every transaction verified locally first, as the
//! book-market commands.

use std::path::{Path, PathBuf};

use kaspa_consensus_core::tx::TransactionOutpoint;
use kaspa_consensus_core::Hash;
use kpf_protocol::bond::{Bond, BondParams};
use kpf_protocol::error::{from_hex, to_hex};
use kpf_protocol::judge::{Js, JudgeParams, NO, STATUS_FREE, STATUS_UNBONDING, YES};
use kpf_protocol::network::{p2pk_address, p2sh_address, Network};
use kpf_protocol::oracle::*;
use kpf_protocol::oracle_build::*;
use kpf_protocol::state::{KIND_LIQ, LONG, SHORT};
use kpf_protocol::tx::{rpc_json, KeySet, KeyUtxo, MIN_FEE_RATE};
use kpf_protocol::verify::verify;
use serde_json::{json, Value};

use crate::args::*;
use crate::cmds::{connect, e, int, int_or, network, price, price_or, side, R};
use crate::files::*;
use crate::keys;
use crate::node::{Node, Transport, WsTransport};

const DAA_PER_SECOND: i64 = 10;

pub(crate) fn hex32(s: &str) -> R<[u8; 32]> {
    kpf_protocol::error::hex32(s).map_err(e)
}

// ---------------------------------------------------------------- market files

/// A market file: the block (309 bytes, hex), its id, and the parameters in plain form.
pub fn market_json(m: &OMarket) -> Value {
    let (b, j, p) = (&m.bond, &m.judge, &m.p);
    json!({
        "format": "kpf-oracle-market/1",
        "id": to_hex(&m.id()),
        "block": to_hex(&m.bytes()),
        "feedHash": to_hex(&m.feed_hash),
        "bond": { "rhoBps": b.rho_bps, "stepDaa": b.step, "termDaa": b.term, "tailDaa": b.tail, "rateDaa": b.rate, "unbondDaa": b.unbond },
        "judge": { "muBps": j.mu_bps, "ageDaa": j.age, "unbondDaa": j.unbond, "roundDaa": j.round, "burnBps": j.burn_bps, "minStake": j.min_stake },
        "pair": {
            "scale": p.scale, "priceMax": p.price_max, "mmrBps": p.mmr_bps, "gBps": p.g_bps, "liqFeeBps": p.liq_fee_bps,
            "keeperFeeMin": p.keeper_fee_min, "minSize": p.min_size, "carrier": p.carrier, "idleDaa": p.idle_daa,
            "challengeDaa": p.challenge_daa, "lateDaa": p.late_daa, "quietDaa": p.quiet_daa, "sigmaBps": p.sigma_bps,
            "betaBps": p.beta_bps, "bondMin": p.bond_min,
        },
    })
}

/// The market of a market file: decoded from its block (the id must be the hash of the body), and the plain
/// parameters, if given, must say the same.
pub fn market_from(path: &str) -> R<OMarket> {
    let v = read_json(path)?;
    let v = v.get("market").unwrap_or(&v);
    let block = from_hex(v.get("block").and_then(Value::as_str).ok_or(format!("{path}: no `block`"))?).map_err(e)?;
    let m = OMarket::decode(&block).map_err(|x| format!("{path}: {x}"))?;
    if let Some(id) = v.get("id").and_then(Value::as_str) {
        if hex32(id)? != m.id() {
            return Err(format!("{path}: the `id` is not the block's id (blake3 of its body)"));
        }
    }
    if v.get("pair").is_some() && market_json(&m)["pair"] != v["pair"] {
        return Err(format!("{path}: the plain parameters differ from the block's: the block is what the contracts read"));
    }
    Ok(m)
}

fn opt(a: &Args, name: &str, d: i64) -> R<i64> {
    int_or(a, name, d)
}

/// `legacy oracle-market`: a market block from a feed definition (testnet defaults, each overridable), with its id and the
/// worst-case figures of an example pair.
pub fn market_cmd(a: &Args) -> R<()> {
    a.only(&["feed", "out", "rho-bps", "step-daa", "term-daa", "tail-daa", "rate-daa", "slot-unbond-daa", "mu-bps", "stake-age-daa", "stake-unbond-daa", "round-daa", "burn-bps", "min-stake", "scale", "price-max", "mmr-bps", "g-bps", "liq-fee-bps", "keeper-fee-min", "min-size", "carrier", "idle-daa", "window-daa", "late-daa", "quiet-daa", "sigma-bps", "beta-bps", "bond-min", "json", "feed-template"])?;
    // Review 11: the template of a feed definition, with the judge's two-moment rule in its `time:` and `disagreement:`
    // lines (edit the quantity, the sources and the sessions; the rule is part of every market).
    if let Some(t) = a.get("feed-template") {
        std::fs::write(t, FEED_TEMPLATE).map_err(|x| format!("--feed-template {t}: {x}"))?;
        println!("written     {t} (a feed definition template: edit quantity, unit, sources and sessions; keep the time and disagreement lines, the judge's rule)");
        print!("{FEED_TEMPLATE}");
        return Ok(());
    }
    let feed = std::fs::read(a.need("feed")?).map_err(|x| format!("--feed: {x}"))?;
    let d = OMarket::testnet(feed_hash_of(&feed));
    let m = OMarket {
        bond: BondParams {
            rho_bps: opt(a, "rho-bps", d.bond.rho_bps)?,
            step: opt(a, "step-daa", d.bond.step)?,
            term: opt(a, "term-daa", d.bond.term)?,
            tail: opt(a, "tail-daa", d.bond.tail)?,
            rate: opt(a, "rate-daa", d.bond.rate)?,
            unbond: opt(a, "slot-unbond-daa", d.bond.unbond)?,
        },
        judge: JudgeParams {
            mu_bps: opt(a, "mu-bps", d.judge.mu_bps)?,
            age: opt(a, "stake-age-daa", d.judge.age)?,
            unbond: opt(a, "stake-unbond-daa", d.judge.unbond)?,
            round: opt(a, "round-daa", d.judge.round)?,
            burn_bps: opt(a, "burn-bps", d.judge.burn_bps)?,
            min_stake: if a.has("min-stake") { kas(a.need("min-stake")?)? } else { d.judge.min_stake },
        },
        feed_hash: d.feed_hash,
        p: OParams {
            scale: opt(a, "scale", d.p.scale)?,
            price_max: price_or(a, "price-max", d.p.price_max)?,
            mmr_bps: opt(a, "mmr-bps", d.p.mmr_bps)?,
            g_bps: opt(a, "g-bps", d.p.g_bps)?,
            liq_fee_bps: opt(a, "liq-fee-bps", d.p.liq_fee_bps)?,
            keeper_fee_min: if a.has("keeper-fee-min") { kas(a.need("keeper-fee-min")?)? } else { d.p.keeper_fee_min },
            min_size: opt(a, "min-size", d.p.min_size)?,
            carrier: if a.has("carrier") { kas(a.need("carrier")?)? } else { d.p.carrier },
            idle_daa: opt(a, "idle-daa", d.p.idle_daa)?,
            challenge_daa: opt(a, "window-daa", d.p.challenge_daa)?,
            late_daa: opt(a, "late-daa", d.p.late_daa)?,
            quiet_daa: opt(a, "quiet-daa", d.p.quiet_daa)?,
            sigma_bps: opt(a, "sigma-bps", d.p.sigma_bps)?,
            beta_bps: opt(a, "beta-bps", d.p.beta_bps)?,
            bond_min: if a.has("bond-min") { kas(a.need("bond-min")?)? } else { d.p.bond_min },
        },
    };
    m.check().map_err(|x| format!("the parameters fail the contracts' bounds: {x}"))?;
    let out = PathBuf::from(a.get("out").unwrap_or("kpf-out/legacy oracle-market.json"));
    write_json(&out, &market_json(&m))?;
    println!("market id   {}", to_hex(&m.id()));
    println!("feed hash   {}", to_hex(&m.feed_hash));
    println!("written     {}", out.display());
    print!("{}", words(&m, None));
    Ok(())
}

/// The parameters and the worst cases in plain words.
fn words(m: &OMarket, pair: Option<(i64, i64, i64, i64, i64, i64)>) -> String {
    let h = |d: i64| format!("{:.2} h", d as f64 / DAA_PER_SECOND as f64 / 3600.0);
    let k = |s: i64| fmt_kas(s as i128);
    let p = &m.p;
    let mut s = String::new();
    s += &format!("This market prices an underlying in KAS (sompi per whole unit of {} base units). It is not approved, listed or verified by anyone: anyone can create a market.\n", p.scale);
    let dur = |d: i64| if d < 3_600 * DAA_PER_SECOND { format!("{:.1} min", d as f64 / DAA_PER_SECOND as f64 / 60.0) } else { h(d) };
    s += &format!("Liquidation prices come only from each pair's underwriter: whoever vouches a price can move margin from one party to the other. A false price stands unless someone contests it within {} ({} DAA) of the claim landing; with a window that short only an automated watcher can contest, so run one (kpf legacy oracle-watch --feed-price, your own or a service).\n", dur(p.challenge_daa), p.challenge_daa);
    s += &format!("{}\n", two_moment_rule(m));
    let j = &m.judge;
    s += &format!(
        "A contest is judged by aged bonded KAS (the judge): each stake is at least {} KAS; the side committing at least {} times the other's takes the lead, and the leader wins once a round of {} passes without a change; stake counts only if it was bonded {} before the claim; a stake takes {} to leave; {} % of the losers' stake is burned and the rest goes to the winners. If colluders control that stake, false prices stand.\n",
        k(j.min_stake),
        j.mu_bps as f64 / 1e4,
        h(j.round),
        h(j.age),
        h(j.unbond),
        j.burn_bps as f64 / 100.0
    );
    s += &format!("A new market has no judge for its first {}: no stake can count before it is that old, so a claim made earlier cannot be contested.\n", h(j.age));
    s += &format!("A contest that lands after the window is ignored for the verdict, but the part still waits for the dispute (at least {}): a late contest delays a claim for the price of its fees.\n", h(j.round));
    s += &format!("An underwriter may underwrite up to {} times its bond. Its bond is never paid to you in this version: a refuted claim costs its proposer the claim's bond ({} % of the cover, at least {} KAS), {} % of it to the disputer and the rest to the wronged party.\n", m.bond.rho_bps as f64 / 1e4, p.sigma_bps as f64 / 100.0, k(p.bond_min), p.beta_bps as f64 / 100.0);
    s += &format!("A side is liquidated (it forfeits its whole margin to the other side) when a vouched price, moved {} % in its favour, is past its trigger at {} % maintenance. Each party may close its own side (or part of it) at any time at the price it states for the present, posting its own bond, with no underwriter and no counterparty (kpf legacy oracle-close): it settles {} after it lands at that price moved {} % against the closer, unless contested and refuted; a party below its maintenance at its own price cannot close (it adds margin first, or is liquidated).\n", p.g_bps as f64 / 100.0, p.mmr_bps as f64 / 100.0, dur(p.challenge_daa), p.g_bps as f64 / 100.0);
    s += &format!("The cover runs for a term of {} and is renewed by the underwriter at the agreed premium, taken half from each side's margin. If the underwriter stops, each party still closes its own side at the feed; once {} has passed after its cover's expiry (the lapse after {}, then {} more by the calendar; amending the pair does not postpone it), anyone settles it at its entry price, which pays the side the feed favours less than its own close would.\n", h(m.bond.term), h(m.bond.tail + p.idle_daa), h(m.bond.tail), h(p.idle_daa));
    s += &format!("Until a party acts on the pair after its cover's expiry, the underwriter can still renew it late, even once the settle is due: each late renewal charges a full premium for a term that has partly or wholly passed and moves the settle date one term ({}) later; a renewal landing more than a term after the expiry it renews is the last. Any party entry after the expiry (an amend is enough) makes the pair unrenewable and fixes the settle date. A pair handed over, restored or cured after its expiry is never renewed.\n", h(m.bond.term));
    s += "Each side may add margin, and be cured, up to its own half of the cover rate from the entry price (the short up to half above it, rounded down, the long the rest below it), whatever the other side or a newcomer does; a side opened beyond its half keeps its bound but cannot widen it.\n";
    s += &format!("A liquidation must land at least the contest window and one step before the cover expires, or it is void (the part is restored and the bond goes back to the underwriter); a close is valid at any time. The tools price the present: a claim's t0 is at most {} old when it is sent. Each party entry, a close included, waits {} after the last change of the pair.\n", dur(p.late_daa), dur(p.quiet_daa));
    s += "The winner of a pair bears every move beyond the loser's margin (gaps, a silent underwriter). The underwriter is never a party to its own pairs by key; a second key of the same owner cannot be detected.\n";
    if let Some((size, x, rl, rs, cr, prem)) = pair {
        let w = m.worst_case(size, rl, rs, cr, prem);
        s += &format!(
            "For a pair of {} units at {} KAS: the long's margin {} KAS and the short's {} KAS are each what an undisputed false claim can take; a claim's bond is {} KAS ({} to a disputer, {} to the wronged party if refuted); the premium is {} KAS a term.\n",
            fmt_units(size as i128, p.scale as i128),
            k(x),
            k(w.long_margin),
            k(w.short_margin),
            k(w.bond),
            k(w.disputer_share),
            k(w.defender_share),
            k(w.term_premium)
        );
        for x in payout_warnings(m, size, rl, rs, cr, prem) {
            s += &format!("WARNING: {x}\n");
        }
    } else if m.p.bond_min.max(kpf_protocol::state::PLAIN_DUST) < VIABLE_OUTPUT_MIN as i64 {
        s += &format!("WARNING: a claim's bond may be as small as {} KAS on a small pair: a contract pays it (at a cure or a settlement) in an output of its own, and an output below about {} KAS cannot be mined (KIP-9 storage mass); the tools top it up from the funder\n", k(m.p.bond_min.max(kpf_protocol::state::PLAIN_DUST)), k(VIABLE_OUTPUT_MIN as i64));
    }
    for w in market_warnings(m, DAA_PER_SECOND) {
        s += &format!("WARNING: {w}\n");
    }
    s
}

/// `legacy oracle-check`: what a wallet checks before showing a market: the feed definition's hash is the block's, the id is
/// the block's, the bounds hold, the text renders plainly; then the parameters and the worst case in words. Refuses a
/// market that fails the bounds or whose feed text does not match.
pub fn check_cmd(a: &Args) -> R<()> {
    a.only(&["market", "feed", "size", "x", "long-rate", "short-rate", "cover-rate", "premium"])?;
    let m = market_from(a.need("market")?)?;
    let feed = std::fs::read(a.need("feed")?).map_err(|x| format!("--feed: {x}"))?;
    let fc = check_feed(&feed);
    if fc.hash != m.feed_hash {
        return Err(format!("REFUSED: the feed definition's hash {} is not the market's feed hash {}: this market is not about this text", to_hex(&fc.hash), to_hex(&m.feed_hash)));
    }
    m.check().map_err(|x| format!("REFUSED: the market fails the contracts' bounds ({x}); no order should be placed in it"))?;
    println!("market id {} (blake3 of the block's body: checked)", to_hex(&m.id()));
    println!("feed definition: hash matches");
    for (i, ch, why) in &fc.suspicious {
        println!("WARNING: byte {i} of the feed definition is {ch:?}: {why}; the text may not read as it renders");
    }
    for k in &fc.missing {
        println!("WARNING: the feed definition has no `{k}:` line");
    }
    let pair = if a.has("size") {
        let sc = m.p.scale;
        Some((parse_amount(a.need("size")?, sc)?, price(a, "x")?, price(a, "long-rate")?, price(a, "short-rate")?, price(a, "cover-rate")?, price_or(a, "premium", 0)?))
    } else {
        None
    };
    print!("{}", words(&m, pair));
    Ok(())
}

// ---------------------------------------------------------------- objects and funding

fn obj_json(sg: &OSigned, i: usize, obj: &OObj, net: Network) -> Value {
    let o = &sg.tx.outputs[i];
    let f = ObjFile { op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, amount: o.value, daa: None, covenant_id: o.covenant.map(|c| c.covenant_id).unwrap_or_default(), redeem: obj.redeem() };
    obj_file_json(&f, obj, net)
}

/// The file of the object `obj` standing at the output `f` names, as the commands write it.
pub(crate) fn obj_file_json(f: &ObjFile, obj: &OObj, net: Network) -> Value {
    let mut v = f.to_json(net);
    v["kind"] = json!(obj.kind());
    v["state"] = json!(format!("{obj:?}"));
    v["address"] = json!(p2sh_address(&f.redeem, net));
    // (A day note's script holds the hash of its fields alone: its file holds them, `day_note_of` reads them back.)
    if let OObj::C(kpf_protocol::committee_build::CObj::DayNote(n)) = obj {
        v["dayNote"] = crate::ccmds::day_note_json(n);
    }
    v
}

pub(crate) fn live_of<T>(f: &ObjFile, s: T) -> R<OLive<T>> {
    Ok(OLive { s, value: f.amount, id: (f.covenant_id != Hash::default()).then_some(f.covenant_id), op: f.op, daa: f.known_daa()? })
}

pub(crate) fn load(a: &Args, flag: &str, node: &mut Option<Node<WsTransport>>, net: Network) -> R<(ObjFile, OObj)> {
    let o = crate::cmds::load_obj(a, flag, node, net)?;
    let obj = OObj::decode(&o.redeem).map_err(|x| format!("--{flag}: {x}"))?;
    Ok((o, obj))
}

fn pair_of(a: &Args, flag: &str, node: &mut Option<Node<WsTransport>>, net: Network) -> R<OLive<OPair>> {
    match load(a, flag, node, net)? {
        (f, OObj::Pair(p)) => live_of(&f, p),
        (_, o) => Err(format!("--{flag} is a {}, not an oracle pair", o.kind())),
    }
}
fn pending_of(a: &Args, flag: &str, node: &mut Option<Node<WsTransport>>, net: Network) -> R<OLive<OPending>> {
    match load(a, flag, node, net)? {
        (f, OObj::Pending(w)) => live_of(&f, w),
        (_, o) => Err(format!("--{flag} is a {}, not an oracle pending part", o.kind())),
    }
}
fn slot_of(a: &Args, flag: &str, node: &mut Option<Node<WsTransport>>, net: Network) -> R<OLive<Bond>> {
    match load(a, flag, node, net)? {
        (f, OObj::Slot(b)) => live_of(&f, b),
        (_, o) => Err(format!("--{flag} is a {}, not an underwriting slot", o.kind())),
    }
}
/// A stake file (a free or unbonding stake, a receipt, a dispute, a pool): with `--node` its UTXO, value and DAA score
/// are read from the node (review 7; defect 3 of the first live run), without it the file is used as it is.
pub(crate) fn stake_at(path: &str, node: &mut Option<Node<WsTransport>>, net: Network) -> R<OLive<Js>> {
    stake_from(path, node, net)
}

fn stake_from<T: Transport>(path: &str, node: &mut Option<Node<T>>, net: Network) -> R<OLive<Js>> {
    let f = crate::cmds::with_node_facts(ObjFile::load(path)?, node, net)?;
    match OObj::decode(&f.redeem).map_err(e)? {
        OObj::Stake(s) => live_of(&f, s),
        o => Err(format!("{path} is a {}, not a judge stake", o.kind())),
    }
}
fn order_of(a: &Args, flag: &str, node: &mut Option<Node<WsTransport>>, net: Network) -> R<OLive<OOpen>> {
    match load(a, flag, node, net)? {
        (f, OObj::Order(o)) => live_of(&f, o),
        (_, o) => Err(format!("--{flag} is a {}, not an oracle order", o.kind())),
    }
}

// ---------------------------------------------------------------- the loop's round of coins (review IR22-2)

/// What the participant's loop holds of its round while its jobs run as commands (review IR22-2): the funder's coins that
/// no send of the loop's own spends (as listed this round, and the change of its sends not yet listed), every outpoint a
/// send of the loop's spends while it waits (coins, copies of scripts, positions), and what the commands sent under it
/// since the loop last took it. A command the loop runs funds itself from one of these coins, chained on the change of
/// the send before where that is the largest (review IR3-2's way), and takes no copy or object a send of the loop
/// spends (`tcmds::found`); what it sends is recorded here, and the loop takes it into its own record (`bwatch::took`).
/// So every job of a round goes on a coin of its own or chained, and no two sends of the loop collide.
#[derive(Default)]
pub(crate) struct Ledger {
    pub(crate) funder: [u8; 32],
    pub(crate) coins: Vec<KeyUtxo>,
    pub(crate) spent: std::collections::HashSet<TransactionOutpoint>,
    pub(crate) sent: Vec<kaspa_consensus_core::tx::Transaction>,
    /// The coin the next command takes, where the loop chose it (a merge's or a net's: one that landed late enough).
    pub(crate) next: Option<KeyUtxo>,
}

thread_local! {
    static LEDGER: std::cell::RefCell<Option<Ledger>> = const { std::cell::RefCell::new(None) };
}

/// The loop's round begins its record (`Ledger`): `coins` the funder's that no send of the loop spends, `spent` what its
/// sends that wait spend.
pub(crate) fn ledger_open(funder: [u8; 32], coins: Vec<KeyUtxo>, spent: std::collections::HashSet<TransactionOutpoint>) {
    LEDGER.with(|l| *l.borrow_mut() = Some(Ledger { funder, coins, spent, sent: vec![], next: None }));
}

/// The round's record ends: the commands run after it fund themselves as they do outside the loop.
pub(crate) fn ledger_close() {
    LEDGER.with(|l| *l.borrow_mut() = None);
}

/// Whether a round of a participant's loop is open.
pub(crate) fn in_round() -> bool {
    LEDGER.with(|l| l.borrow().is_some())
}

/// Whether a send of the loop's spends `op` while it waits (none where no round is open).
pub(crate) fn ledger_spends(op: &TransactionOutpoint) -> bool {
    LEDGER.with(|l| l.borrow().as_ref().is_some_and(|g| g.spent.contains(op)))
}

/// A transaction the loop sent (`own`: by its own send, which the loop records itself) or a command of it sent: its
/// inputs spent, its change to the funder offered as a coin; a command's kept for the loop to take (`ledger_take`).
pub(crate) fn ledger_record(tx: &kaspa_consensus_core::tx::Transaction, own: bool) {
    LEDGER.with(|l| {
        let mut l = l.borrow_mut();
        let Some(g) = l.as_mut() else { return };
        g.spent.extend(tx.inputs.iter().map(|i| i.previous_outpoint));
        let spk = kpf_protocol::tx::p2pk_spk(&g.funder);
        let id = tx.id();
        let change: Vec<KeyUtxo> = tx.outputs.iter().enumerate().filter(|(_, o)| o.script_public_key == spk && o.covenant.is_none()).map(|(i, o)| KeyUtxo { outpoint: TransactionOutpoint { transaction_id: id, index: i as u32 }, amount: o.value, daa: 0, key: g.funder }).collect();
        g.coins.extend(change);
        if !own {
            g.sent.push(tx.clone());
        }
    });
}

/// What the commands sent under the round's record since the loop last asked.
pub(crate) fn ledger_take() -> Vec<kaspa_consensus_core::tx::Transaction> {
    LEDGER.with(|l| l.borrow_mut().as_mut().map(|g| std::mem::take(&mut g.sent)).unwrap_or_default())
}

/// The loop's own send `id`, which it records itself: not among what the commands sent (its spends and change stay in
/// the round's record).
pub(crate) fn ledger_own(id: &kaspa_consensus_core::tx::TransactionId) {
    LEDGER.with(|l| {
        if let Some(g) = l.borrow_mut().as_mut() {
            g.sent.retain(|t| t.id() != *id);
        }
    });
}

/// The coin the next command of the round takes (the loop's choice, where it has one).
pub(crate) fn ledger_next(c: KeyUtxo) {
    LEDGER.with(|l| {
        if let Some(g) = l.borrow_mut().as_mut() {
            g.next = Some(c);
        }
    });
}

/// The funder `key`'s coin of the round's record a command takes: the loop's choice, else the largest no send of the loop
/// spends. None where no round is open or it is another key's; `Err` where every coin is spent.
fn ledger_coin(key: &[u8; 32]) -> Option<R<KeyUtxo>> {
    LEDGER.with(|l| {
        let mut l = l.borrow_mut();
        let g = l.as_mut().filter(|g| g.funder == *key)?;
        if let Some(c) = g.next.take().filter(|c| !g.spent.contains(&c.outpoint)) {
            return Some(Ok(c));
        }
        let c = g.coins.iter().filter(|c| !g.spent.contains(&c.outpoint)).max_by_key(|c| c.amount).cloned();
        Some(c.ok_or_else(|| "no coin of the funder is left this round: every coin it holds is spent by the loop's sends not in a block yet (the job is tried again in a round soon; give the funder more, or `kpf key coins --count N --each KAS`)".to_string()))
    })
}

/// The funder's key, every key file, and the funding UTXOs (a `--funding` file or the node). Inside the participant's
/// loop, one coin of its round's record (`Ledger`, review IR22-2).
pub(crate) fn funding(a: &Args, net: Network, node: &mut Option<Node<WsTransport>>) -> R<([u8; 32], KeySet, Vec<KeyUtxo>)> {
    // `--partial FILE`: the funder is another party, on another machine. `--funder` is then its public key or address,
    // its plain UTXOs are read from the node or from the funding file it gave (`kpf node utxos --out`), and the inputs they
    // become are left unsigned for it (`key sign`).
    let f = if a.has("partial") {
        let who = a.need("funder").map_err(|_| "--partial needs --funder <the co-signer's address, public key or key file>".to_string())?;
        crate::cmds::Funder { key: keys::party(who, net)?, keys: keys::keyset(&a.all("key"))? }
    } else {
        crate::cmds::funder_and_keys(a, true)?.expect("funder")
    };
    if !a.has("partial") {
        if let Some(c) = ledger_coin(&f.key) {
            return Ok((f.key, f.keys, vec![c?]));
        }
    }
    let utxos = if let Some(p) = a.get("funding") {
        funding_utxos(&parse_utxos(&read_json(p)?)?, &f.key)
    } else if let Some(n) = node {
        let mut u = funding_utxos(&n.utxos(&[p2pk_address(&f.key, net)])?, &f.key);
        u.sort_by_key(|x| std::cmp::Reverse(x.amount));
        u.truncate(4);
        u
    } else {
        return Err("no funding: give --funding <utxos.json> or --node <ws-url>".into());
    };
    if utxos.is_empty() {
        return Err(format!("no plain UTXO of the funder {}", p2pk_address(&f.key, net)));
    }
    Ok((f.key, f.keys, utxos))
}

pub(crate) fn rate(a: &Args) -> R<u64> {
    match a.get("fee-rate") {
        None => Ok(MIN_FEE_RATE),
        Some(s) => s.parse::<u64>().map_err(|_| format!("--fee-rate `{s}` is not an integer")),
    }
}

/// The present as the transaction may prove it: `--daa N`, else the node's virtual DAA score.
pub(crate) fn now(a: &Args, node: &mut Option<Node<WsTransport>>) -> R<u64> {
    if a.has("daa") {
        return Ok(int(a, "daa")? as u64);
    }
    match node {
        Some(n) => n.check_network(),
        None => Err("give --daa N (the DAA the lock time proves) or --node <ws-url>".into()),
    }
}

/// The first DAA score at which consensus accepts `tx` (rusty-kaspa `check_sequence_lock`: an input with a relative
/// lock r is spendable once the DAA score exceeds `its UTXO's DAA + r - 1`; `check_tx_is_finalized`: a DAA lock time t
/// once it exceeds t), with what sets it; None when nothing locks it. Inputs with sequence 0 lock nothing beyond the
/// UTXO's existence and are skipped.
pub fn usable_from(tx: &kaspa_consensus_core::tx::Transaction, entries: &[kaspa_consensus_core::tx::UtxoEntry]) -> Option<(u64, String)> {
    const DISABLED: u64 = 1 << 63;
    const MASK: u64 = 0x0000_0000_ffff_ffff;
    let mut best: Option<(u64, String)> = None;
    let mut take = |from: u64, why: String| {
        if best.as_ref().is_none_or(|(b, _)| from > *b) {
            best = Some((from, why));
        }
    };
    for (i, (inp, e)) in tx.inputs.iter().zip(entries).enumerate() {
        if inp.sequence & DISABLED != 0 {
            continue;
        }
        let r = inp.sequence & MASK;
        if r > 0 {
            take(e.block_daa_score + r, format!("input {i} must be {r} DAA old: its UTXO is at DAA {}", e.block_daa_score));
        }
    }
    let all_max = tx.inputs.iter().all(|i| i.sequence == u64::MAX);
    if tx.lock_time > 0 && (tx.lock_time as i64) < kpf_protocol::state::LOCK_TIME_THRESHOLD && !all_max {
        take(tx.lock_time + 1, format!("lock time DAA {}", tx.lock_time));
    }
    best
}

/// What `finish` does with a transaction usable from DAA `from`: with the node's DAA `now`, a submission before `from`
/// is refused ("usable from DAA X (now Y, about Z s)"), a dry run says it is not yet usable; without a node the line is
/// information only.
pub fn lock_verdict(from: u64, why: &str, now: Option<u64>, submit: bool) -> R<String> {
    match now {
        Some(now) => {
            let line = format!("usable from DAA {from} (now {now}, about {:.1} s; {why})", from.saturating_sub(now) as f64 / DAA_PER_SECOND as f64);
            if now >= from {
                Ok(line)
            } else if submit {
                Err(format!("not submitted, the node would refuse it: {line}; nothing written"))
            } else {
                Ok(format!("NOT YET USABLE: {line}"))
            }
        }
        None => Ok(format!("usable from DAA {from} ({why}; no --node, so not compared with the present)")),
    }
}

/// Signs, verifies, prints, writes the transaction and the objects it creates, submits if asked.
pub(crate) fn finish(a: &Args, title: &str, b: &OBuilt, keys: &KeySet, net: Network, node: &mut Option<Node<WsTransport>>) -> R<()> {
    finish_with(a, title, b, keys, net, node, a.has("submit"))
}

/// `finish` with the submission decided by the caller (`vouch` and `legacy oracle-close` sign and submit in one step).
fn finish_with(a: &Args, title: &str, b: &OBuilt, keys: &KeySet, net: Network, node: &mut Option<Node<WsTransport>>, submit: bool) -> R<()> {
    if let Some(path) = a.get("partial") {
        if submit {
            return Err("--partial writes a transaction for its co-signer: it is not submitted here (drop --submit)".into());
        }
        let part = b.sign_partial(keys).map_err(e)?;
        println!("== {title} (partly signed)");
        for (i, l) in part.input_labels.iter().enumerate() {
            let left = part.open.iter().find(|(j, _)| *j == i).map(|(_, k)| format!("   LEFT TO SIGN: {}", p2pk_address(k, net))).unwrap_or_default();
            println!("  in  {i}: {l} {} KAS{left}", fmt_kas(part.entries[i].amount as i128));
        }
        for (i, l) in part.output_labels.iter().enumerate() {
            println!("  out {i}: {l} {} KAS", fmt_kas(part.tx.outputs[i].value as i128));
        }
        write_json(Path::new(path), &json!({ "format": "kpf-partial/1", "title": title, "network": net.name(), "partial": serde_json::to_value(&part).map_err(e)? }))?;
        println!("written: {path}");
        println!("every signature of yours is in it and holds only for this transaction. Give the file to the owner of the unsigned input(s), who reads what it does and sends it: `kpf key sign --tx {path} --key KEY --node URL --submit`. Until it is sent, respending one of your own inputs takes your offer back");
        return Ok(());
    }
    let sg = b.sign(keys).map_err(e)?;
    finish_signed(a, title, &sg, net, node, submit)
}

/// The tail of `finish`: prints, verifies, writes and submits a signed transaction.
pub(crate) fn finish_signed(a: &Args, title: &str, sg: &OSigned, net: Network, node: &mut Option<Node<WsTransport>>, submit: bool) -> R<()> {
    // (Decision 120: the files planned for this send, taken whatever comes of it.)
    let plan = crate::sending::take_plan(&sg.tx);
    let v = verify(&sg.tx, &sg.entries);
    println!("== {title}");
    println!("txid {}  fee {} KAS  compute mass {}  storage mass {}  bytes {}", sg.tx.id(), fmt_kas(sg.fee as i128), sg.mass.compute, sg.mass.storage, sg.mass.size);
    for (i, l) in sg.input_labels.iter().enumerate() {
        println!("  in  {i}: {l} ({} units)", sg.units[i]);
    }
    for (i, l) in sg.output_labels.iter().enumerate() {
        println!("  out {i}: {l} {} KAS", fmt_kas(sg.tx.outputs[i].value as i128));
    }
    if !v.is_ok() {
        for x in v.errors() {
            println!("  FAILED: {x}");
        }
        return Err("verification failed: nothing written, nothing submitted".into());
    }
    // Relative locks (CSV, an input's sequence) and the lock time (CLTV): the node refuses the transaction before the
    // DAA they name ("sequence locks conditions was not met", live run 1). With --node it is compared with the node's
    // DAA score and a submission is refused here; offline the same line is printed for information.
    if let Some((from, why)) = usable_from(&sg.tx, &sg.entries) {
        let now = match node.as_mut() {
            Some(n) => Some(n.check_network()?),
            None => None,
        };
        println!("{}", lock_verdict(from, &why, now, submit)?);
    }
    let save = |dry: bool| -> R<()> {
        let dir = out_dir(a, dry);
        let tag: String = sg.tx.id().to_string().chars().take(8).collect();
        for (i, obj, _) in &sg.created {
            let p = dir.join(format!("{tag}-out{i}-{}.json", obj.kind().replace(' ', "-")));
            let mut v = obj_json(&sg, *i, obj, net);
            if dry {
                v["dryRun"] = json!(true);
            }
            write_json(&p, &v)?;
            println!("written: {}", p.display());
        }
        let p = dir.join(format!("{tag}-tx.json"));
        write_json(&p, &json!({ "format": "kpf-tx/1", "title": title, "network": net.name(), "txid": sg.tx.id().to_string(), "dryRun": dry, "fee": sg.fee, "priorityMass": sg.mass.priority_mass, "transaction": rpc_json(&sg.tx) }))?;
        println!("written: {}", p.display());
        Ok(())
    };
    if submit {
        let n = node.as_mut().ok_or("--submit needs --node <ws-url>")?;
        // Files at the top level of the out-dir are those of submitted transactions only: a refused submission leaves its
        // files under `dry-run/`.
        // (Decision 120: the send's record, written before the node is asked, in each folder its files go to; deleted
        // once they are written, or once the node refused it. A process stopped in between leaves it, and the next
        // reader of that folder resolves it: `sending::resolve`.)
        let mut dirs: Vec<PathBuf> = plan.iter().map(|(d, _, _)| d.clone()).collect();
        if !a.has("no-save") {
            dirs.push(out_dir(a, false));
        }
        dirs.sort();
        dirs.dedup();
        // (Docs/LIVE-61.md, finding 7: sent before and waiting: said so, and what its first sending wrote is left as it
        // is; a file it did not write, its process stopped, is written.)
        // (Inside a loop it is not asked: a loop keeps what it sent, and a dispute waits for no request more; nor of a
        // statement of the next grid time, whose seconds count and which is another transaction each time.)
        if !in_round() && !crate::next_grid::given() && crate::sending::waits(n, &sg.tx) {
            println!("{}", crate::sending::again_said(&sg.tx));
            crate::next_grid::accepted();
            if !a.has("no-save") && !out_dir(a, false).join(format!("{}-tx.json", &sg.tx.id().to_string()[..8])).exists() {
                save(false)?;
            }
            return crate::sending::write_planned(&plan.into_iter().filter(|(d, name, _)| !d.join(name).exists()).collect::<Vec<_>>());
        }
        let records = crate::sending::written(&dirs, title, sg, net, &plan)?;
        let r = if a.has("replace") { n.submit_replacement(&rpc_json(&sg.tx)) } else { n.submit(&rpc_json(&sg.tx)) };
        match r {
            Ok(id) => {
                crate::sending::test_stop_point();
                println!("SUBMITTED: node accepted {id}{}", if a.has("replace") { " as a replacement of the waiting transaction it conflicts with" } else { "" });
                // (Inside the participant's loop, recorded in its round: review IR22-2.)
                ledger_record(&sg.tx, false);
                crate::next_grid::accepted();
                if !a.has("no-save") {
                    save(false)?;
                }
                crate::sending::write_planned(&plan)?;
                crate::sending::done(&records);
            }
            Err(x) => {
                crate::sending::done(&records);
                if let Some(d) = crate::sending::landed(n, &sg.tx, net) {
                    return Err(format!("ALREADY SENT: the transaction {} landed at DAA {d}, sent by an earlier command; nothing new was sent ({x})", sg.tx.id()));
                }
                if !a.has("no-save") {
                    save(true)?;
                }
                return Err(format!("the node refused the transaction (its files, if any, are under {}): {x}", out_dir(a, true).display()));
            }
        }
    } else {
        if !a.has("no-save") {
            save(true)?;
        }
        // (A dry run inside the loop is recorded too, as the loop's own dry sends are: the next job builds on another coin.)
        ledger_record(&sg.tx, false);
        println!("not submitted: a dry run (its files are under {}, apart from the live ones; add --submit --node <ws-url> to send it, which writes the files again at {})", out_dir(a, true).display(), out_dir(a, false).display());
    }
    Ok(())
}

/// Review T35-7: the coin of the statement's transaction `stmt` a kill spends: the first of its inputs that is a coin of
/// the funder's (`coins`, unspent).
pub(crate) fn kill_coin(stmt: &kaspa_consensus_core::tx::Transaction, coins: &[KeyUtxo]) -> Option<KeyUtxo> {
    stmt.inputs.iter().find_map(|i| coins.iter().find(|c| c.outpoint == i.previous_outpoint).cloned())
}

/// What a kill is and what race it leaves, said before it is sent.
pub(crate) fn kill_said(coin: &KeyUtxo) -> String {
    format!(
        "the statement's coin {}:{} ({} KAS) is spent back to its funder, so that the statement, which spends it too, never lands: nobody who holds it (its node, a peer, a file of a dry run) can land it late, when it is void against its stater. It costs the network's fee of one input and one output alone. The race that remains: where a block takes the statement first, it stands as it landed (late: void, as the rule says) and the kill is refused; a node that holds the statement waiting refuses the kill until it drops it",
        coin.outpoint.transaction_id,
        coin.outpoint.index,
        fmt_kas(coin.amount as i128)
    )
}

/// Review T35-7: after a statement is sent (`--submit` with a node), it is waited for until its time and max delay
/// (`deadline`); where it has not landed by then (its funding coin still unspent), it is killed: that coin is spent
/// back to the funder (`thin_build::kill`). `--no-wait`, or no submission: not waited for; the line says how to kill it
/// later (`statement kill`). The wait listens on the command's connection: the statement's address and the DAA score
/// are subscribed while it waits; its outputs are asked once at the start and again each time they change, and the
/// present is the score notified. Where the node notifies nothing, that is said, the present is asked every five
/// seconds and its outputs once more at its last time.
///
/// `on`: the position's address and the output of it the statement spends, where that output landed. Once it stands no
/// more and the statement's output does not stand either, the statement cannot land (another transaction took the
/// position first, or it landed and was spent on at once): nothing waits more and nothing is killed (review T36-3).
/// With `--no-wait` and a submission, the statement is kept for whoever sent it to look at later (`unwaited_take`:
/// the loop looks at its own at the start of its later rounds and kills them there).
#[allow(clippy::too_many_arguments)]
pub(crate) fn landed_or_killed(a: &Args, node: &mut Option<Node<WsTransport>>, sg: &OSigned, landed_at: &str, on: Option<(String, TransactionOutpoint)>, deadline: i64, keys: &KeySet, coins: &[KeyUtxo], net: Network) -> R<()> {
    let later = format!("where it has not landed by DAA {deadline}, kill it before anyone lands it late: `kpf statement kill --statement FILE --funder KEY --node URL --submit` (FILE: the statement's file)");
    let stmt = &sg.tx;
    let Some(coin) = kill_coin(stmt, coins) else { return Ok(()) };
    let u = Unwaited { tx: stmt.clone(), landed_at: landed_at.to_string(), on, deadline, before: None, coin, rate: rate_paid(sg.fee, sg.mass.priority_mass) };
    if !a.has("submit") || a.has("no-wait") {
        if a.has("submit") && node.is_some() {
            UNWAITED.with(|x| x.borrow_mut().push(u.clone()));
        }
        println!("{later}");
        return Ok(());
    }
    let Some(n) = node.as_mut() else {
        println!("{later}");
        return Ok(());
    };
    let mut scopes = vec![crate::node::Scope::Daa, crate::node::Scope::Utxos(landed_at.to_string())];
    if let Some((at, _)) = &u.on {
        scopes.push(crate::node::Scope::Utxos(at.clone()));
    }
    let listening = match n.t.subscribe(&scopes) {
        Ok(()) => true,
        Err(x) => {
            println!("the node does not notify ({x}): the present is asked every {} s, and the statement's output once more at its last time", crate::node::SLOW_ASK.as_secs());
            false
        }
    };
    let waited = (|| -> R<Stands> {
        let mut mark = if listening { n.t.heard()?.utxo_seq } else { 0 };
        let mut ask = true;
        loop {
            let now = n.check_network()? as i64;
            if ask || (!listening && now > deadline) {
                match look_unwaited(n, &u)? {
                    Stands::Waiting => {}
                    s => {
                        if s == Stands::Landed {
                            println!("landed: the statement stands (DAA {now}, its last time {deadline})");
                        }
                        return Ok(s);
                    }
                }
                ask = false;
            }
            if now > deadline {
                return Ok(Stands::Waiting);
            }
            if listening {
                n.t.next_note(std::time::Duration::from_secs(1))?;
                let h = n.t.heard()?;
                let (touched, blind) = h.since(mark);
                mark = h.utxo_seq;
                ask = blind || touched.contains(landed_at) || u.on.as_ref().is_some_and(|(at, _)| touched.contains(at));
            } else {
                std::thread::sleep(crate::node::SLOW_ASK);
            }
        }
    })();
    if listening {
        let _ = n.t.unsubscribe(&scopes);
    }
    match waited? {
        Stands::Waiting => kill_late(a, node, &u, keys, net).map(|_| ()),
        Stands::Gone => {
            println!("{}", gone_said(&u));
            Ok(())
        }
        Stands::Landed => Ok(()),
    }
}

/// A statement sent and not waited for (`--no-wait`; review T36-3): what is needed to see it land, or to kill it.
#[derive(Clone, Debug)]
pub(crate) struct Unwaited {
    pub(crate) tx: kaspa_consensus_core::tx::Transaction,
    /// The address of its output (the statement), and of the position output it spends where that landed.
    pub(crate) landed_at: String,
    pub(crate) on: Option<(String, TransactionOutpoint)>,
    /// Its time and max delay.
    pub(crate) deadline: i64,
    /// The time before its last at which another may come first: a second dispute, which the stater's freeze shuts out.
    pub(crate) before: Option<i64>,
    /// The coin of its funding a kill spends.
    pub(crate) coin: KeyUtxo,
    /// The rate it paid, sompi a gram of the mass a block counts: its kill pays no less (review T36-4 c).
    pub(crate) rate: u64,
}

/// The rate a fee paid of a mass, rounded up; the relay floor at the least.
pub(crate) fn rate_paid(fee: u64, mass: u64) -> u64 {
    fee.div_ceil(mass.max(1)).max(MIN_FEE_RATE)
}

thread_local! {
    static UNWAITED: std::cell::RefCell<Vec<Unwaited>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The statements this thread sent with `--no-wait` since it last asked.
pub(crate) fn unwaited_take() -> Vec<Unwaited> {
    UNWAITED.with(|x| std::mem::take(&mut *x.borrow_mut()))
}

impl Unwaited {
    pub(crate) fn to_json(&self) -> Value {
        let op = |o: &TransactionOutpoint| json!({ "txid": o.transaction_id.to_string(), "index": o.index });
        json!({
            "tx": kpf_protocol::tx::rpc_json(&self.tx),
            "at": self.landed_at,
            "on": self.on.as_ref().map(|(a, o)| json!({ "address": a, "outpoint": op(o) })),
            "deadline": self.deadline,
            "before": self.before,
            "coin": { "outpoint": op(&self.coin.outpoint), "amount": self.coin.amount, "daa": self.coin.daa, "key": to_hex(&self.coin.key) },
            "rate": self.rate,
        })
    }

    pub(crate) fn from_json(v: &Value) -> Option<Unwaited> {
        let tx = kpf_protocol::tx::tx_from_rpc_json(v.get("tx")?).ok()?;
        let on = match v.get("on").filter(|o| !o.is_null()) {
            Some(o) => Some((o.get("address")?.as_str()?.to_string(), crate::files::outpoint_from(o.get("outpoint")?).ok()?)),
            None => None,
        };
        let c = v.get("coin")?;
        let coin = KeyUtxo { outpoint: crate::files::outpoint_from(c.get("outpoint")?).ok()?, amount: c.get("amount")?.as_u64()?, daa: c.get("daa")?.as_u64()?, key: kpf_protocol::error::hex32(c.get("key")?.as_str()?).ok()? };
        Some(Unwaited { tx, landed_at: v.get("at")?.as_str()?.to_string(), on, deadline: v.get("deadline")?.as_i64()?, before: v.get("before").and_then(Value::as_i64), coin, rate: v.get("rate").and_then(Value::as_u64).unwrap_or(MIN_FEE_RATE) })
    }
}

/// Where a statement sent stands at the node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stands {
    /// Its output stands.
    Landed,
    /// It cannot land: the position output it spends stands no more, and its own output does not stand.
    Gone,
    /// Neither yet.
    Waiting,
}

/// One call: the outputs of the statement's address and of the position's.
pub(crate) fn look_unwaited<T: crate::node::Transport>(n: &mut Node<T>, u: &Unwaited) -> R<Stands> {
    let mut addrs = vec![u.landed_at.clone()];
    if let Some((at, _)) = &u.on {
        if *at != u.landed_at {
            addrs.push(at.clone());
        }
    }
    let list = n.utxos(&addrs)?;
    let id = u.tx.id();
    if list.iter().any(|x| x.op.transaction_id == id && x.op.index == 0) {
        return Ok(Stands::Landed);
    }
    if u.on.as_ref().is_some_and(|(_, op)| !list.iter().any(|x| x.op == *op)) {
        return Ok(Stands::Gone);
    }
    Ok(Stands::Waiting)
}

pub(crate) fn gone_said(u: &Unwaited) -> String {
    format!("the statement {} cannot land: the position's output it spends stands no more and its own output does not stand (another transaction took the position first, or it landed and was spent on at once); nothing waits more and nothing is killed", u.tx.id())
}

/// The kill of a statement past its time and max delay that has not landed (review T35-7): its funding coin spent
/// back to its funder, where that coin is still unspent. A coin of a transaction that is not in a block yet (a
/// statement chained on another's change) is never said to have landed (review T36-4 b). Returns whether it is done
/// with (killed, or nothing to kill); `false`: not killed now, to be looked at again (review T37-13).
pub(crate) fn kill_late(a: &Args, node: &mut Option<Node<WsTransport>>, u: &Unwaited, keys: &KeySet, net: Network) -> R<bool> {
    let n = node.as_mut().ok_or("the kill is sent with --node")?;
    let coin = &u.coin;
    let funder = coin.key;
    if !n.utxos(&[p2pk_address(&funder, net)])?.iter().any(|x| x.op == coin.outpoint) {
        if coin.daa == 0 {
            println!("NOT LANDED by DAA {}: its coin {}:{} is of a transaction that is not in a block yet (the statement is chained on it), so the statement has not landed and is not killed now; kill it once that transaction lands: `kpf statement kill --statement FILE --funder KEY --node URL --submit`", u.deadline, coin.outpoint.transaction_id, coin.outpoint.index);
            return Ok(false);
        }
        // (Its output may be spent already, by a dispute or an apply: where its coin is spent, it landed, or the coin
        // was spent otherwise, and nothing is killed.)
        println!("its coin {}:{} is spent: the statement landed (its output already spent on), or the coin was spent otherwise; nothing is killed", coin.outpoint.transaction_id, coin.outpoint.index);
        return Ok(true);
    }
    println!("NOT LANDED by DAA {}: it is killed. {}", u.deadline, kill_said(coin));
    let sg = killed(a, coin, funder, keys, u.rate)?;
    finish_signed(a, "statement kill", &sg, net, node, true).map(|_| true)
}

/// The kill of `coin`, signed at no less than `paid` (the statement's rate; an out's and one more, review IR21-3) of the
/// mass a block counts, nor than the floor or `--fee-rate` (review T36-4 c: a holder's copy of the statement, which paid
/// more, would outbid a kill at the floor).
pub(crate) fn killed(a: &Args, coin: &KeyUtxo, funder: [u8; 32], keys: &KeySet, paid: u64) -> R<OSigned> {
    let mut b = kpf_protocol::thin_build::kill(coin, kpf_protocol::thin_build::Payer { funds: std::slice::from_ref(coin), change_to: funder, rate: rate(a)? }).map_err(e)?;
    b.rate = b.rate.max(paid);
    b.mode = kpf_protocol::tx::FeeMode::Priority;
    let sg = b.sign(keys).map_err(e)?;
    println!("the kill pays {} sompi a gram of the mass a block counts (no less than {paid}, of the rate of what it kills)", b_rate(&sg));
    Ok(sg)
}

fn b_rate(sg: &OSigned) -> u64 {
    rate_paid(sg.fee, sg.mass.priority_mass)
}

/// `statement kill --statement FILE [--tx FILE] [--force]` (review T35-7): a statement sent that has not landed by its
/// time and max delay (`deadline`) is killed: a coin of its funding, the funder's, is spent back to the funder. Its
/// transaction is `--tx`, else the file `<txid8>-tx.json` beside the statement's. Before its deadline it is refused
/// unless `--force` (it may still land in time); the present is the node's, or `--daa`.
pub fn kill_cmd(a: &Args, deadline: i64) -> R<()> {
    only(a, &["statement", "tx", "force", "daa"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let path = a.need("statement")?;
    let f = ObjFile::load(path)?;
    let tx_path = match a.get("tx") {
        Some(t) => t.to_string(),
        None => {
            let tag: String = f.op.transaction_id.to_string().chars().take(8).collect();
            Path::new(path).parent().unwrap_or(Path::new(".")).join(format!("{tag}-tx.json")).display().to_string()
        }
    };
    let v = read_json(&tx_path).map_err(|x| format!("the statement's transaction ({tx_path}; --tx FILE): {x}"))?;
    let stmt = kpf_protocol::tx::tx_from_rpc_json(v.get("transaction").ok_or_else(|| format!("{tx_path}: no `transaction`"))?).map_err(e)?;
    if stmt.id() != f.op.transaction_id {
        return Err(format!("{tx_path} is not the statement's transaction ({})", f.op.transaction_id));
    }
    let now = match node.as_mut() {
        Some(n) => Some(n.check_network()? as i64),
        None => a.get("daa").map(|d| d.parse::<i64>().map_err(|_| format!("--daa `{d}` is not a DAA score"))).transpose()?,
    };
    match now {
        Some(t) if t <= deadline && !a.has("force") => return Err(format!("REFUSED: the statement may still land in time (DAA {t}, its last time {deadline}): a kill gives it up. Nothing is sent; --force if you mean it")),
        Some(t) => println!("the statement's last time to land is DAA {deadline}; now {t}"),
        None => println!("the statement's last time to land is DAA {deadline}; the present is not known here (no --node, no --daa)"),
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    // (Review T36-4 a: the statement's own inputs looked up among every coin of the funder's, not its four largest.)
    let all = match node.as_mut() {
        Some(n) if !a.has("funding") => funding_utxos(&n.utxos(&[p2pk_address(&fk, net)])?, &fk),
        _ => fu,
    };
    let coin = kill_coin(&stmt, &all).ok_or("none of the statement's coins is an unspent coin of the funder: it landed (its coin is spent), or another key funded it (--funder that key)")?;
    println!("kill: {}", kill_said(&coin));
    let paid = match (v.get("fee").and_then(Value::as_u64), v.get("priorityMass").and_then(Value::as_u64)) {
        (Some(f), Some(m)) => rate_paid(f, m),
        _ => {
            println!("the statement's file says no fee: the kill pays the floor or --fee-rate (give at least the rate the statement paid)");
            MIN_FEE_RATE
        }
    };
    let sg = killed(a, &coin, fk, &keys, paid)?;
    finish_signed(a, "statement kill", &sg, net, &mut node, a.has("submit"))
}

/// The subfolder of `--out-dir` that holds the files of a dry run (a transaction not submitted), so that the top level
/// holds only the files of transactions the node accepted.
pub const DRY_RUN_DIR: &str = "dry-run";

pub(crate) fn out_dir(a: &Args, dry: bool) -> PathBuf {
    let base = PathBuf::from(a.get("out-dir").unwrap_or("kpf-out"));
    if dry {
        base.join(DRY_RUN_DIR)
    } else {
        base
    }
}

const BUILD: &[&str] = &["funder", "funding", "key", "node", "fee-rate", "fee-max", "out-dir", "no-save", "submit", "daa", "partial", "no-publish", "feed-log"];

pub(crate) fn only(a: &Args, extra: &[&str]) -> R<()> {
    let mut v: Vec<&str> = BUILD.to_vec();
    v.extend_from_slice(extra);
    a.only(&v)
}

// ---------------------------------------------------------------- the slot and the stakes

/// `bond`: a new underwriting slot of `--owner` (default the funder) worth `--value` KAS in the market.
pub fn bond_cmd(a: &Args) -> R<()> {
    only(a, &["market", "value", "owner"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let m = market_from(a.need("market")?)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let owner = match a.get("owner") {
        Some(o) => keys::party(o, net)?,
        None => fk,
    };
    let daa = now(a, &mut node)?;
    let b = create_slot(&m, owner, kas(a.need("value")?)? as u64, daa, &fu, &fk, rate(a)?).map_err(e)?;
    println!("A slot of {} KAS can count up to {} KAS of cover (rho {}).", a.need("value")?, fmt_kas(capacity(kas(a.need("value")?)?, m.bond.rho_bps) as i128), m.bond.rho_bps as f64 / 1e4);
    finish(a, "bond: a new underwriting slot", &b, &keys, net, &mut node)
}

/// `unbond`: the slot's owner unbonds once every bucket's liability has ended (the ring advanced to empty).
pub fn unbond_cmd(a: &Args) -> R<()> {
    only(a, &["slot"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let sl = slot_of(a, "slot", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let b = &sl.s;
    let last = (0..kpf_protocol::bond::RING).rev().find(|&i| b.ring[i] != 0).map(|i| i as i64 + 1).unwrap_or(0);
    let free_at = ((b.j0 + last) * b.m.p.step + b.m.p.tail).max(0) as u64;
    let t = now(a, &mut node)?;
    if t < free_at && last > 0 {
        return Err(format!("the slot still counts cover until DAA {free_at} (the last expiry plus the tail): unbond from then"));
    }
    let (built, _) = slot_unbond(&sl, last, t.max(free_at), &fu, &fk, rate(a)?).map_err(e)?;
    finish(a, "unbond the slot", &built, &keys, net, &mut node)
}

/// `legacy withdraw-bond`: an unbonding slot `U` old, its whole value to `--to` (default the owner).
pub fn withdraw_bond_cmd(a: &Args) -> R<()> {
    only(a, &["slot", "to"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let sl = slot_of(a, "slot", &mut node, net)?;
    let keys = crate::cmds::funder_and_keys(a, false)?.expect("keys").keys;
    let to = match a.get("to") {
        Some(t) => keys::party(t, net)?,
        None => sl.s.owner,
    };
    finish(a, "withdraw the slot", &slot_withdraw(&sl, &to, rate(a)?).map_err(e)?, &keys, net, &mut node)
}

/// `stake`: a free judge stake of `--owner` (default the funder) worth `--value` KAS.
pub fn stake_cmd(a: &Args) -> R<()> {
    only(a, &["market", "value", "owner"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let m = market_from(a.need("market")?)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let owner = match a.get("owner") {
        Some(o) => keys::party(o, net)?,
        None => fk,
    };
    println!("This stake counts in a dispute only on claims accepted {} DAA or more after it is.", m.judge.age);
    finish(a, "stake: a judge stake", &create_stake(&m, owner, kas(a.need("value")?)? as u64, &fu, &fk, rate(a)?).map_err(e)?, &keys, net, &mut node)
}

// ---------------------------------------------------------------- orders and the open

/// What an order risks beyond its margin (review 9, R9-F1): the consequence of `--any-slot`, and what a fill of an order
/// that rested longer than one term can cost (the cover's expiry may then lie in the past).
pub fn order_risk_lines(o: &OOpen) -> Vec<String> {
    let sc = o.m.p.scale;
    let half = o.premium_half(o.prem_max);
    let prem = kpf_protocol::payoff::q(o.size_left, half, sc, 0);
    // Review 10 (R10-F1): the whole order's worst case, whatever the number of parts: the tip and the first premium half
    // on its size, and one carrier (the contract takes it only with the part that empties the order).
    let worst = kpf_protocol::payoff::q(o.size_left, o.tip + half, sc, 0) + o.m.p.carrier;
    let mut v = vec![];
    if o.uw_accept == [0; 32] {
        v.push(format!(
            "--any-slot: any underwriting slot of this market can fill or take this order, choose the cover rate (at least the range), the cover's expiry and the premium up to --prem-max {} KAS per unit and term, and vouch the prices of the pairs it writes (contest a false claim within the market's window); your half of the first premium (up to {} KAS on a full fill) goes to that underwriter.",
            fmt_kas(o.prem_max as i128),
            fmt_kas(prem as i128)
        ));
    }
    match o.least_part() {
        Some(n) if n < o.size_left => v.push(format!(
            "This order can be filled or taken in parts of at least {} units (its --min-fill, the market's minimum size, and {} KAS of your margin per part, the contracts' floor), at most {} parts. Each part pays your tip on its size; only the part that empties the order pays a carrier ({} KAS), whoever fills it.",
            fmt_units(n as i128, sc as i128),
            fmt_kas(PART_FLOOR as i128),
            o.size_left / n,
            fmt_kas(o.m.p.carrier as i128)
        )),
        Some(_) => v.push(format!("This order is filled or taken whole (one part), which pays your tip and one carrier ({} KAS).", fmt_kas(o.m.p.carrier as i128))),
        None => v.push(format!("This order's whole margin is below the contracts' part floor of {} KAS: no fill or take can ever accept it.", fmt_kas(PART_FLOOR as i128))),
    }
    v.push(format!(
        "An order resting longer than one term ({} DAA) can be filled or taken with a cover expiry already in the past (a contract proves only that the expiry is a term after the order was accepted, and nothing for a take). Such a pair is never renewed and settles at its entry price once its lapse time has passed: you get your margin back and lose your tip, the carrier and your half of the first premium (at most {} KAS for the whole order, in however many parts). Cancel or replace an order that is not filled within a term.",
        o.m.bond.term,
        fmt_kas(worst as i128)
    ));
    v
}

/// `legacy oracle-order`: an order of one side, escrowing its margin, its tip, its half of the first premium and a carrier.
pub fn order_cmd(a: &Args) -> R<()> {
    only(a, &["market", "side", "size", "limit", "rate", "expiry", "owner", "min-counter-rate", "min-fill", "tip", "active-from", "slot", "underwriter", "any-slot", "prem-max", "escrow"])?;
    // Review 9 (R9-F1): accepting any slot is a choice the user makes explicitly, with its consequence printed.
    let slot_arg = a.get("slot").or_else(|| a.get("underwriter"));
    let uw_accept = match (slot_arg, a.has("any-slot")) {
        (Some(_), true) => return Err("give either --slot SLOT_ID or --any-slot, not both".into()),
        (Some(h), false) => hex32(h)?,
        (None, true) => [0; 32],
        (None, false) => {
            return Err("legacy oracle-order needs --slot SLOT_ID (the one underwriting slot this order accepts) or --any-slot (any slot of the market may fill it and set its cover's terms within your --prem-max)".into())
        }
    };
    let net = network(a)?;
    let mut node = connect(a)?;
    let m = market_from(a.need("market")?)?;
    m.check().map_err(|x| format!("REFUSED: the market fails the contracts' bounds: {x}"))?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let sd = side(a.need("side")?)?;
    let sc = m.p.scale;
    let size = parse_amount(a.need("size")?, sc)?;
    let o = OOpen {
        m,
        side: sd,
        owner: match a.get("owner") {
            Some(o) => keys::party(o, net)?,
            None => fk,
        },
        size_left: size,
        limit: price(a, "limit")?,
        my_rate: price(a, "rate")?,
        min_counter_rate: price_or(a, "min-counter-rate", 0)?,
        // Review 10 (R10-F1, R10-N2): the default is the whole size (one part, one carrier); smaller parts are asked for.
        min_fill: if a.has("min-fill") { parse_amount(a.need("min-fill")?, sc)? } else { size },
        tip: price_or(a, "tip", 0)?,
        active_from: int_or(a, "active-from", 0)?,
        expiry_daa: int(a, "expiry")?,
        uw_accept,
        prem_max: price_or(a, "prem-max", 0)?,
    };
    // Review 10 (R10-F1): the contracts refuse a part whose margin (or what it leaves) is below PART_FLOOR, so an order
    // whose minimum fill is below it, or whose whole margin is, would accept nothing smaller (or nothing at all).
    if o.margin_of(size) < PART_FLOOR {
        return Err(format!("REFUSED: the order's margin q(size, rate) = {} KAS is below the contracts' part floor of {} KAS: no fill or take can accept it", fmt_kas(o.margin_of(size) as i128), fmt_kas(PART_FLOOR as i128)).into());
    }
    if o.min_fill < size && o.margin_of(o.min_fill) < PART_FLOOR {
        let least = o.least_part().unwrap_or(size);
        return Err(format!(
            "REFUSED: --min-fill {} gives a part a margin of {} KAS, below the contracts' part floor of {} KAS (review 10: a part below it is refused); the least part at --rate is {} units (or omit --min-fill: the whole size)",
            fmt_units(o.min_fill as i128, sc as i128),
            fmt_kas(o.margin_of(o.min_fill) as i128),
            fmt_kas(PART_FLOOR as i128),
            fmt_units(least as i128, sc as i128)
        )
        .into());
    }
    let need = o.fill_spend(size, o.prem_max) as u64 + 100_000_000;
    let esc = if a.has("escrow") { kas(a.need("escrow")?)? as u64 } else { need };
    let b = create_order(&o, esc, &fu, &fk, rate(a)?).map_err(e)?;
    println!("escrow {} KAS (a full fill takes at most {} KAS of it)", fmt_kas(esc as i128), fmt_kas(o.fill_spend(size, o.prem_max) as i128));
    for l in order_risk_lines(&o) {
        println!("{l}");
    }
    finish(a, "legacy oracle-order", &b, &keys, net, &mut node)
}

/// `--uw-utxo FILE`: one plain UTXO of the slot owner (a funding file; the first entry of that key) that joins the
/// premium in one output, for a premium too small for an output of its own when the funder is not the underwriter.
fn uw_utxo(a: &Args, owner: &[u8; 32]) -> R<Option<KeyUtxo>> {
    let Some(p) = a.get("uw-utxo") else { return Ok(None) };
    let v = parse_utxos(&read_json(p)?)?;
    let u = funding_utxos(&v, owner).into_iter().next().ok_or("--uw-utxo lists no plain UTXO of the slot owner's key")?;
    Ok(Some(u))
}

/// `legacy oracle-open`: two orders and the underwriter's slot open a pair (the underwriter's key signs the bind).
pub fn open_cmd(a: &Args) -> R<()> {
    only(a, &["long", "short", "slot", "n", "x", "cover-rate", "premium", "expiry", "uw-utxo"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (lo, so, sl) = (order_of(a, "long", &mut node, net)?, order_of(a, "short", &mut node, net)?, slot_of(a, "slot", &mut node, net)?);
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let t = now(a, &mut node)?;
    let sc = lo.s.m.p.scale;
    let step = lo.s.m.bond.step;
    let earliest = lo.daa.max(so.daa) as i64 + lo.s.m.bond.term;
    let xe = if a.has("expiry") { int(a, "expiry")? } else { (earliest + step - 1) / step * step };
    let terms = OpenTerms { n: parse_amount(a.need("n")?, sc)?, x: price(a, "x")?, cover_rate: price(a, "cover-rate")?, premium: price_or(a, "premium", 0)?, expiry: xe, lock: t };
    let extra = uw_utxo(a, &sl.s.owner)?;
    let fu: Vec<KeyUtxo> = fu.into_iter().filter(|u| extra.as_ref().is_none_or(|x| x.outpoint != u.outpoint)).collect();
    let (b, p) = open_with(&lo, &so, &sl, &terms, &fu, &fk, rate(a)?, extra.as_ref()).map_err(e)?;
    println!("pair [{} .. {}] KAS of {} units, cover {} KAS until DAA {xe}", fmt_kas(p.bl as i128), fmt_kas(p.bs as i128), fmt_units(p.size as i128, sc as i128), fmt_kas(p.cover_of(p.size) as i128));
    finish(a, "legacy oracle-open", &b, &keys, net, &mut node)
}

// ---------------------------------------------------------------- claims

/// The judge's rule every claim of the family is held to (review 11; the feed definition's `time:` and `disagreement:`
/// lines say it for each market): a claim is true only if its price lies within g of the feed both at t0 and at P, the
/// DAA it landed at. Printed by `vouch`, `legacy oracle-close`, `contest`, `deposit` and `legacy oracle-market`.
pub fn two_moment_rule(m: &OMarket) -> String {
    format!(
        "A claim is true only if its price lies within {} % of the feed both at its t0 (the DAA it names) and at P (the DAA of the block that accepted it), each mapped to that block's timestamp, and neither moment falls in a closed session; the judge (and every staker voting) decides by this rule. A delay between t0 and P costs nothing unless the feed moved by more than g meanwhile.",
        m.p.g_bps as f64 / 100.0
    )
}

/// The staleness rule of `vouch` and `legacy oracle-close` (review 11, R11-N2): `t0` is the node's DAA when the claim is built
/// (or `--t0`, which must not lie in the future nor more than lateDaa back), and the claim is signed and submitted in the
/// same step when a node is given.
fn fresh_t0(a: &Args, m: &OMarket, now: u64) -> R<i64> {
    let t0 = int_or(a, "t0", now as i64)?;
    if t0 > now as i64 {
        return Err(format!("REFUSED: --t0 {t0} lies after the present DAA {now}: a claim cannot price the future"));
    }
    if now as i64 - t0 > m.p.late_daa {
        return Err(format!(
            "REFUSED: t0 {t0} is {} DAA old, more than the market's lateDaa {} ({:.1} s): price the present (omit --t0) so that the claim is still within g of the feed when it lands",
            now as i64 - t0,
            m.p.late_daa,
            m.p.late_daa as f64 / DAA_PER_SECOND as f64
        ));
    }
    Ok(t0)
}

/// `vouch`: the underwriter vouches a liquidation and proposes it. `--vouch` is the underwriter's own UTXO (a funding file
/// of one P2PK UTXO of its key): it funds what the claim adds to the contract outputs (the bond, and the carrier of the
/// new part when `--n` is below the pair's size) and what is left of it goes back to the underwriter; the funder pays the
/// network fee. A close is no longer vouched (review 11): it is the party's own (`legacy oracle-close`). `t0` is the node's DAA
/// (a `--t0` older than lateDaa is refused), and with `--node` the claim is signed and submitted in one step (`--dry-run`
/// writes it without sending).
pub fn vouch_cmd(a: &Args) -> R<()> {
    only(a, &["pair", "kind", "side", "price", "t0", "n", "vouch", "void-ok", "dry-run"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let lp = pair_of(a, "pair", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let kind = match a.need("kind")? {
        "liquidate" | "liquidation" => KIND_LIQ,
        "close" => return Err("a close is the party's own since review 11 and carries no underwriter input: kpf legacy oracle-close --pair P.json --side long|short --price P --key PARTY".into()),
        k => return Err(format!("--kind liquidate, not `{k}`")),
    };
    let sd = side(a.need("side")?)?;
    let v = parse_utxos(&read_json(a.need("vouch")?)?)?;
    let vu = funding_utxos(&v, &lp.s.b.uw_key);
    let vouch = vu.first().ok_or("--vouch lists no plain UTXO of the pair's underwriter key")?;
    // The vouch input is the underwriter's (see `propose`: it funds a liquidation's bond, the rest goes back to it): it never funds the fee, so a funder that
    // is also the underwriter must not list it twice.
    let fu: Vec<KeyUtxo> = fu.into_iter().filter(|u| u.outpoint != vouch.outpoint).collect();
    if fu.is_empty() {
        return Err("no funding left once the vouch UTXO is set aside: the funder pays the network fee, so give another plain UTXO of the funder".into());
    }
    let t = now(a, &mut node)?;
    let t0 = fresh_t0(a, &lp.s.m, t)?;
    let n = if a.has("n") { parse_amount(a.need("n")?, lp.s.m.p.scale)? } else { lp.s.size };
    let c = ClaimTerms { kind, side: sd, n, price: price(a, "price")?, t0 };
    let (b, w) = propose(&lp, &c, vouch, &fu, &fk, rate(a)?).map_err(e)?;
    // Review 10 (R10-F2), review 11: a liquidation is valid only if it lands the window and a step before the expiry; one
    // that lands later is void (the part is restored and the bond comes back to the underwriter, review 11). It is
    // refused here unless --void-ok says it is meant.
    let last = OPending::last_valid_landing(&w.m, w.b.expiry);
    if (t as i64) > last && !a.has("void-ok") {
        return Err(format!(
            "REFUSED: a claim landing now (DAA {t}) or later is void: a liquidation must land at least the window and one step ({} DAA) before the cover's expiry {}, i.e. by DAA {last} (review 10). Renew first (the renewal opens at DAA {}), then claim against the next expiry; a void claim restores the part and returns the bond to the underwriter, and freezes the pair for the window. Pass --void-ok to send it anyway",
            w.m.p.challenge_daa + w.m.bond.step,
            w.b.expiry,
            w.b.expiry - w.m.bond.step
        ));
    }
    println!(
        "claim: liquidation of the {} at {} KAS (t0 {t0}); bond {} KAS. It may be contested until P + {} (P: the DAA it lands at) and is void if it lands after DAA {last}. Finalize it from P + {} and before the cover's expiry DAA {}: a cure landing after the expiry undoes a liquidation (the cured pair settles at its entry).",
        if sd == LONG { "long" } else { "short" },
        fmt_kas(c.price as i128),
        fmt_kas(w.bond as i128),
        w.m.p.challenge_daa - 1,
        w.m.p.challenge_daa,
        w.b.expiry
    );
    println!("{}", two_moment_rule(&w.m));
    let adds = funded_by_proposer(&lp, &w);
    let what = if n < lp.s.size { format!("the claim's bond {} KAS and the carrier of the new part {} KAS", fmt_kas(w.bond as i128), fmt_kas((adds - w.bond) as i128)) } else { format!("the claim's bond {} KAS", fmt_kas(w.bond as i128)) };
    let back = if n < lp.s.size {
        format!("a cure refunds the {} KAS to the underwriter; a valid settlement pays it the bond and the keeper fee and leaves the carrier in the forfeited part (the winner's); a void claim returns the bond to it and leaves the carrier in the restored part; a refuted one leaves the carrier there and pays the bond to the defender and the disputer", fmt_kas(adds as i128))
    } else {
        "a cure refunds the bond to the underwriter, a valid settlement pays it the bond and the keeper fee, a void claim returns the bond to it, a refuted one pays the bond to the defender (and the disputer)".to_string()
    };
    println!("The vouch input ({} KAS) funds {what} and the rest goes back to the underwriter ({back}); the funder pays only the network fee. Keep the vouching funds on a key of their own: any transaction that spends a UTXO of this key vouches every claim beside it (R11-F6).", fmt_kas(vouch.amount as i128));
    let submit = node.is_some() && !a.has("dry-run");
    finish_with(a, "vouch: a liquidation claim", &b, &keys, net, &mut node, submit)
}

/// `legacy oracle-close` (review 11, R11-F1): a party closes its own side (or `--n` of it) at the price it states for the
/// present, posting its own bond; no underwriter and no counterparty sign. It settles W after it lands at that price
/// moved by g against the closer, unless it is contested and refuted (the bond then goes to the other party and the
/// disputer). Refused when the closer is below its maintenance at that price (it must add margin first). `t0` is the
/// node's DAA (a `--t0` older than lateDaa is refused); with `--node` it is signed and submitted in one step.
pub fn oracle_close_cmd(a: &Args) -> R<()> {
    only(a, &["pair", "side", "price", "t0", "n", "dry-run"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let lp = pair_of(a, "pair", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let sd = side(a.need("side")?)?;
    let t = now(a, &mut node)?;
    let t0 = fresh_t0(a, &lp.s.m, t)?;
    let n = if a.has("n") { parse_amount(a.need("n")?, lp.s.m.p.scale)? } else { lp.s.size };
    let px = price(a, "price")?;
    let quiet_from = lp.daa + lp.s.m.p.quiet_daa as u64;
    let (b, w) = propose_close(&lp, sd, n, px, t0, &fu, &fk, rate(a)?).map_err(e)?;
    let m = &w.m;
    println!(
        "your own close of the {} ({} units) at {} KAS (t0 {t0}): you post the bond {} KAS{}; it lands from DAA {quiet_from} (the pair must be quiet {} DAA), may be contested for {} DAA after it lands, and settles at {} KAS (the price moved {} % against you) from P + {}: {} KAS to you besides your bond back. No underwriter signs; its cover does not matter.",
        if sd == LONG { "long" } else { "short" },
        fmt_units(n as i128, m.p.scale as i128),
        fmt_kas(px as i128),
        fmt_kas(w.bond as i128),
        if n < lp.s.size { format!(" and the new part's carrier {} KAS", fmt_kas(m.p.carrier as i128)) } else { String::new() },
        m.p.quiet_daa,
        m.p.challenge_daa,
        fmt_kas(w.close_price() as i128),
        m.p.g_bps as f64 / 100.0,
        m.p.challenge_daa,
        fmt_kas(if sd == LONG { kpf_protocol::payoff::q(n, w.close_price() - w.bl, m.p.scale, 0) } else { kpf_protocol::payoff::q(n, w.bs - w.close_price(), m.p.scale, 0) } as i128)
    );
    println!("{} A close at a price that is not true at both moments is refuted when contested and costs you the bond.", two_moment_rule(m));
    let submit = node.is_some() && !a.has("dry-run");
    finish_with(a, "legacy oracle-close: a party's own close", &b, &keys, net, &mut node, submit)
}

/// A transaction body file: a `kpf-tx/1` file this tool wrote (`transaction`), a node's `rpc` object, or the bare
/// `RpcTransaction` JSON. Its id binds what the trace reads of it but the signature scripts.
fn tx_body(path: &str) -> R<kaspa_consensus_core::tx::Transaction> {
    let v = read_json(path)?;
    let t = v.get("transaction").or_else(|| v.get("rpc")).unwrap_or(&v);
    kpf_protocol::tx::tx_from_rpc_json(t).map_err(|x| format!("{path}: {x}"))
}

/// Review 7 (R7-F2): the wallet's trace before a stake is committed to a claim (`contest`) or a dispute (`deposit`).
/// With `--node` the trace is required (`--claim-tx`, and `--opening` for a dispute) and a failing trace refuses; without
/// it the command refuses unless `--accept-untraced` acknowledges what was not checked, which it prints.
/// DESIGN: the trace reads the transaction bodies from files (the node API this tool uses looks UTXOs up by address,
/// not transactions by id); a body is bound to the UTXO by its id (outpoints, outputs, covenant bindings), so any
/// source will do, and the node confirms that the UTXO itself is live.
fn untraced_or_refuse(a: &Args, node: bool, what: &str, traced: bool) -> R<()> {
    if traced && node {
        return Ok(());
    }
    if node {
        return Err(format!("{what}: with --node the claim must be traced: give --claim-tx (the claim's birth transaction){}", if what == "deposit" { " and --opening (the dispute's opening transaction)" } else { "" }));
    }
    if !a.has("accept-untraced") {
        return Err(format!(
            "{what}: refused without --node: the {} cannot be checked. A dispute or claim written by a genesis keeps every stake committed to it. Use --node with the trace files, or --accept-untraced to commit anyway",
            if what == "deposit" { "dispute's UTXO" } else { "claim's UTXO" }
        ));
    }
    println!("WARNING: {what} without a node: NOT CHECKED that the {} is live at a node with this script, covenant id and value", if what == "deposit" { "dispute" } else { "claim" });
    if !traced {
        println!("WARNING: {what} untraced: NOT CHECKED that the claim's id was born alone in a KpfPairO.propose{}; a forged one keeps every stake committed to it", if what == "deposit" { " and that the dispute was opened on it by KpfStake.open" } else { "" });
    }
    Ok(())
}

/// `contest`: open a dispute on a pending claim with an aged judge stake on NO.
pub fn contest_cmd(a: &Args) -> R<()> {
    only(a, &["pending", "stake", "base", "claim-tx", "accept-untraced"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let w = pending_of(a, "pending", &mut node, net)?;
    let st = stake_at(a.need("stake")?, &mut node, net)?;
    let trace = match a.get("claim-tx") {
        Some(p) => {
            let id = w.id.ok_or("the pending part has no covenant id")?;
            let raw = ObjFile::load(a.need("pending")?)?.redeem;
            let t = trace_claim(id, &tx_body(p)?, &raw).map_err(|x| format!("the claim's trace failed: {x}"))?;
            println!("traced: the claim was born alone in {} as the pending part of the pair {}:{} (KpfPairO.propose); {}", t.birth, t.pair_in.transaction_id, t.pair_in.index, TRACE_LIMITS);
            Some(t)
        }
        None => None,
    };
    untraced_or_refuse(a, node.is_some(), "contest", trace.is_some())?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let t = now(a, &mut node)?;
    let until = w.s.contest_until(w.daa);
    if t > until {
        println!("WARNING: the contest window ended at DAA {until}: a contest landing now is ignored and the claim settles as if uncontested");
    }
    let base = if a.has("base") { kas(a.need("base")?)? as u64 } else { 50_000_000 };
    let trust = match &trace {
        Some(t) => Trust::Traced(t),
        None => Trust::Untraced,
    };
    let (b, _, _) = contest(&w, &st, base, &fu, &fk, rate(a)?, &trust).map_err(e)?;
    println!("{} Contest only a claim that fails it: a true claim upheld costs the contest stake.", two_moment_rule(&w.s.m));
    finish(a, "contest", &b, &keys, net, &mut node)
}

/// `deposit`: stakes join the trailing side of a dispute (`--side yes|no`, up to 7 `--stake` files).
pub fn deposit_cmd(a: &Args) -> R<()> {
    only(a, &["dispute", "side", "stake", "opening", "claim-tx", "accept-untraced"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    // Review 7 (R7-F2): the dispute is read through the node when one is given (its UTXO, value and id confirmed).
    let d = match load(a, "dispute", &mut node, net)? {
        (f, OObj::Stake(s)) => live_of(&f, s)?,
        (_, o) => return Err(format!("--dispute is a {}, not a judge stake", o.kind())),
    };
    let sd = match a.need("side")? {
        "yes" => YES,
        "no" => NO,
        s => return Err(format!("--side yes|no, not `{s}`")),
    };
    let trace = match (a.get("opening"), a.get("claim-tx")) {
        (Some(o), Some(c)) => {
            let t = trace_dispute(&d, &tx_body(o)?, &tx_body(c)?).map_err(|x| format!("the dispute's trace failed: {x}"))?;
            println!("traced: the dispute was opened on the claim born alone in {} as the pending part of the pair {}:{} (KpfPairO.propose); {}", t.birth, t.pair_in.transaction_id, t.pair_in.index, TRACE_LIMITS);
            Some(t)
        }
        (None, None) => None,
        _ => return Err("the trace needs both --opening and --claim-tx".into()),
    };
    untraced_or_refuse(a, node.is_some(), "deposit", trace.is_some())?;
    let stakes = a.all("stake").into_iter().map(|p| stake_at(p, &mut node, net)).collect::<R<Vec<_>>>()?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let trust = match &trace {
        Some(t) => Trust::Traced(t),
        None => Trust::Untraced,
    };
    let (b, n) = deposit(&d, sd, &stakes, &fu, &fk, rate(a)?, &trust).map_err(e)?;
    println!("after the deposit: {} leads, YES {} KAS, NO {} KAS", if n.side == YES { "YES" } else { "NO" }, fmt_kas(n.yes as i128), fmt_kas(n.no as i128));
    println!("Vote YES only for a claim whose price lies within the market's g of the feed both at its t0 and at P (the DAA it landed at), neither in a closed session; NO otherwise (the feed definition's rule, review 11).");
    finish(a, "deposit", &b, &keys, net, &mut node)
}

/// `resolve`: once the round's window has closed, the dispute resolves and its verdict reaches the contested part.
pub fn resolve_cmd(a: &Args) -> R<()> {
    only(a, &["dispute", "pending"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let d = stake_at(a.need("dispute")?, &mut node, net)?;
    let w = pending_of(a, "pending", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, w2, _) = decide(&d, &w, &fu, &fk, rate(a)?).map_err(e)?;
    println!("verdict delivered: the claim is {}", if w2.status == UPHELD { "upheld (or the contest was late)" } else { "refuted" });
    finish(a, "resolve", &b, &keys, net, &mut node)
}

/// `legacy oracle-cure`: the loser of a pending liquidation adds the margin that clears it and repays the underwriter.
pub fn cure_cmd(a: &Args) -> R<()> {
    only(a, &["pending"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let w = pending_of(a, "pending", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    finish(a, "legacy oracle-cure", &cure(&w, &fu, &fk, rate(a)?).map_err(e)?.0, &keys, net, &mut node)
}

/// `legacy oracle-finalize`: a pending part W old, or a decided one at once: settle, or restore a refuted or void claim.
pub fn finalize_cmd(a: &Args) -> R<()> {
    only(a, &["pending"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let w = pending_of(a, "pending", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, s) = finalize(&w, &fu, &fk, rate(a)?).map_err(e)?;
    println!("settlement: {s:?}");
    finish(a, "legacy oracle-finalize", &b, &keys, net, &mut node)
}

/// `renew`: the underwriter renews up to 7 pairs of its slot in one bind (its key signs).
pub fn renew_cmd(a: &Args) -> R<()> {
    only(a, &["pair", "slot", "uw-utxo"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let mut pairs = vec![];
    for p in a.all("pair") {
        let f = crate::cmds::with_node_facts(ObjFile::load(p)?, &mut node, net)?;
        match OObj::decode(&f.redeem).map_err(e)? {
            OObj::Pair(x) => pairs.push(live_of(&f, x)?),
            o => return Err(format!("{p} is a {}", o.kind())),
        }
    }
    let sl = slot_of(a, "slot", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let t = now(a, &mut node)?;
    let extra = uw_utxo(a, &sl.s.owner)?;
    let fu: Vec<KeyUtxo> = fu.into_iter().filter(|u| extra.as_ref().is_none_or(|x| x.outpoint != u.outpoint)).collect();
    finish(a, "renew", &renew_with(&pairs, &sl, t, &fu, &fk, rate(a)?, extra.as_ref()).map_err(e)?.0, &keys, net, &mut node)
}

/// `legacy lapse-settle`: a pair whose cover lapsed and that is idle settles at its entry price (anyone).
pub fn lapse_cmd(a: &Args) -> R<()> {
    only(a, &["pair"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let lp = pair_of(a, "pair", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    finish(a, "legacy lapse-settle", &lapse_settle(&lp, &fu, &fk, rate(a)?).map_err(e)?, &keys, net, &mut node)
}

/// `legacy settle-pool`: a resolved dispute's pool pays its winners and forfeits its losers (up to 7 receipts), then (with
/// `--close`) closes.
pub fn settle_pool_cmd(a: &Args) -> R<()> {
    only(a, &["pool", "receipt"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let pool = stake_at(a.need("pool")?, &mut node, net)?;
    let rs = a.all("receipt").into_iter().map(|p| stake_at(p, &mut node, net)).collect::<R<Vec<_>>>()?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let b = if rs.is_empty() { pool_close(&pool, &fk, rate(a)?).map_err(e)? } else { pool_settle(&pool, &rs, &fu, &fk, rate(a)?).map_err(e)?.0 };
    finish(a, if rs.is_empty() { "close the pool" } else { "settle receipts" }, &b, &keys, net, &mut node)
}

// ---------------------------------------------------------------- the judge stake's exit

/// `legacy stake-unbond`: the owner's free stake (a stake returned by `legacy settle-pool` is one) starts leaving; it counts nowhere
/// from then on. `--key` is the owner's.
pub fn stake_unbond_cmd(a: &Args) -> R<()> {
    only(a, &["stake"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let st = stake_at(a.need("stake")?, &mut node, net)?;
    if st.s.status != STATUS_FREE {
        return Err(format!("--stake is {}: only a free stake unbonds", stake_state_words(&st.s)));
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, _) = stake_unbond(&st, &fu, &fk, rate(a)?).map_err(e)?;
    println!("The stake of {} KAS stops counting now and can be withdrawn {} DAA after the unbonding transaction is accepted (kpf legacy stake-withdraw).", fmt_kas(st.value as i128), st.s.m.p.unbond);
    finish(a, "legacy stake-unbond: the stake starts leaving", &b, &keys, net, &mut node)
}

/// `legacy stake-withdraw`: an unbonding stake that is `unbond` DAA old pays its whole value, less the fee, to `--to` (default
/// the owner). `--key` is the owner's; no funder is needed.
pub fn stake_withdraw_cmd(a: &Args) -> R<()> {
    only(a, &["stake", "to"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let st = stake_at(a.need("stake")?, &mut node, net)?;
    if st.s.status != STATUS_UNBONDING {
        return Err(format!("--stake is {}: only an unbonding stake withdraws (run kpf legacy stake-unbond first)", stake_state_words(&st.s)));
    }
    let keys = crate::cmds::funder_and_keys(a, false)?.expect("keys").keys;
    let to = match a.get("to") {
        Some(t) => keys::party(t, net)?,
        None => st.s.owner,
    };
    println!("withdrawable from DAA {} (the stake's UTXO DAA {} + the unbonding delay {})", st.daa + st.s.m.p.unbond as u64, st.daa, st.s.m.p.unbond);
    finish(a, "legacy stake-withdraw: the stake leaves", &stake_withdraw(&st, &to, rate(a)?).map_err(e)?, &keys, net, &mut node)
}

fn stake_state_words(s: &Js) -> &'static str {
    use kpf_protocol::judge::*;
    match s.status {
        STATUS_FREE => "a free stake",
        STATUS_UNBONDING => "an unbonding stake",
        STATUS_RECEIPT => "a receipt (committed stake leaves only through its pool's settlement)",
        STATUS_DISPUTE => "a dispute",
        STATUS_RESOLVED => "a resolved pool",
        _ => "a stake in an unknown state",
    }
}

// ---------------------------------------------------------------- the pair's price-free exits

/// `legacy oracle-amend`: a party lists its side for a hand-over (`--price P`, the ask of a long or the bid of a short) or
/// unlists it. `--key` is that side's owner; the pair's UTXO must be quietDaa old.
pub fn oracle_amend_cmd(a: &Args) -> R<()> {
    only(a, &["pair", "side", "price", "min-part", "tip", "unlist"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let lp = pair_of(a, "pair", &mut node, net)?;
    let sd = side(a.need("side")?)?;
    let (ask, min_part, tip) = if a.has("unlist") {
        (0, 0, 0)
    } else {
        (price(a, "price")?, if a.has("min-part") { parse_amount(a.need("min-part")?, lp.s.m.p.scale)? } else { 0 }, price_or(a, "tip", 0)?)
    };
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, _) = amend(&lp, sd, ask, min_part, tip, &fu, &fk, rate(a)?).map_err(e)?;
    println!("The pair's UTXO must be {} DAA old (quietDaa); it is DAA {}, so from DAA {}.", lp.s.m.p.quiet_daa, lp.daa, lp.daa as i64 + lp.s.m.p.quiet_daa);
    finish(a, if a.has("unlist") { "legacy oracle-amend: unlist" } else { "legacy oracle-amend: list" }, &b, &keys, net, &mut node)
}

/// `legacy oracle-transfer`: the whole of a listed side changes hands at `--x` to `--entrant` (default the funder), who posts
/// the bound `--nb` and funds the new pair. The leaver is paid out of the pair at `x`. `--key` is not needed: no party
/// signs a transfer (the listing is the leaver's consent).
pub fn oracle_transfer_cmd(a: &Args) -> R<()> {
    only(a, &["pair", "side", "x", "nb", "entrant"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let lp = pair_of(a, "pair", &mut node, net)?;
    let sd = side(a.need("side")?)?;
    let x = price(a, "x")?;
    let nb = price(a, "nb")?;
    let p = &lp.s;
    if sd == LONG && !(p.long_ask > 0 && x >= p.long_ask) {
        return Err(format!("the long is not listed at or below {} KAS (ask {}): the contract takes a long only at or above its ask", fmt_kas(x as i128), fmt_kas(p.long_ask as i128)));
    }
    if sd != LONG && !(p.short_bid > 0 && x <= p.short_bid) {
        return Err(format!("the short is not listed at or above {} KAS (bid {}): the contract takes a short only at or below its bid", fmt_kas(x as i128), fmt_kas(p.short_bid as i128)));
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let entrant = match a.get("entrant") {
        Some(k) => keys::party(k, net)?,
        None => fk,
    };
    let (b, part) = transfer(&lp, sd, x, nb, entrant, &fu, &fk, rate(a)?).map_err(e)?;
    println!("new pair [{} .. {}] KAS of {} units; the entrant is {}", fmt_kas(part.bl as i128), fmt_kas(part.bs as i128), fmt_units(part.size as i128, part.m.p.scale as i128), to_hex(&entrant));
    finish(a, "legacy oracle-transfer: a side changes hands", &b, &keys, net, &mut node)
}

/// `legacy oracle-mutual-close`: both sides are listed and the listings cross (long ask <= `--x` <= short bid): anyone closes
/// the whole pair at `--x`.
pub fn oracle_mutual_close_cmd(a: &Args) -> R<()> {
    only(a, &["pair", "x"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let lp = pair_of(a, "pair", &mut node, net)?;
    let x = price(a, "x")?;
    let p = &lp.s;
    if !(p.long_ask > 0 && p.short_bid > 0 && x >= p.long_ask && x <= p.short_bid) {
        return Err(format!("the listings do not cross at {} KAS (long ask {}, short bid {}; 0 is unlisted)", fmt_kas(x as i128), fmt_kas(p.long_ask as i128), fmt_kas(p.short_bid as i128)));
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    finish(a, "legacy oracle-mutual-close", &mutual_close(&lp, x, &fu, &fk, rate(a)?).map_err(e)?, &keys, net, &mut node)
}

/// `legacy oracle-coop-close`: both owners sign; the long gets `--long-pay` KAS, the short the rest less the fee.
/// `--key` twice: the long's and the short's.
pub fn oracle_coop_close_cmd(a: &Args) -> R<()> {
    only(a, &["pair", "long-pay"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let lp = pair_of(a, "pair", &mut node, net)?;
    let long_pay = kas(a.need("long-pay")?).map_err(|m| format!("--long-pay: {m}"))?;
    if long_pay < 0 {
        return Err("--long-pay must not be negative".into());
    }
    let keys = crate::cmds::funder_and_keys(a, false)?.expect("keys").keys;
    println!("both owners' keys are needed: long {} and short {}", to_hex(&lp.s.long_key), to_hex(&lp.s.short_key));
    finish(a, "legacy oracle-coop-close", &coop_close(&lp, long_pay as u64, rate(a)?).map_err(e)?, &keys, net, &mut node)
}

// ---------------------------------------------------------------- inspect

/// `inspect` of an legacy oracle-market object: what it is, its state in words, and (for a file) its UTXO.
pub fn inspect_oracle(a: &Args, o: &OObj, rs: &[u8], file: Option<&ObjFile>, net: Network) -> R<()> {
    if let OObj::C(c) = o {
        return crate::ccmds::inspect_committee(a, c, rs, file, net);
    }
    let k = kpf_protocol::oracle_artifacts::kit();
    let tpl = match o {
        OObj::C(_) => unreachable!("handled above"),
        OObj::Order(_) => k.open.hash,
        OObj::Pair(_) => k.pair.hash,
        OObj::Pending(_) => k.pending.hash,
        OObj::Slot(_) => k.bond.hash,
        OObj::Stake(_) => k.stake.hash,
    };
    let market = match o {
        OObj::C(_) => unreachable!("handled above"),
        OObj::Order(x) => x.m.id(),
        OObj::Pair(x) => x.m.id(),
        OObj::Pending(x) => x.m.id(),
        OObj::Slot(x) => x.m.id,
        OObj::Stake(x) => x.m.id,
    };
    let mut doc = json!({
        "kind": o.kind(), "family": "oracle", "network": net.name(), "address": p2sh_address(rs, net), "redeemBytes": rs.len(),
        "templateHash": to_hex(&tpl), "marketId": to_hex(&market), "state": format!("{o:?}"),
    });
    if let Some(f) = file {
        doc["utxo"] = json!({"outpoint": outpoint_json(&f.op), "amount": f.amount, "daa": f.daa, "covenantId": f.covenant_id.to_string()});
    }
    if a.has("json") {
        println!("{}", serde_json::to_string_pretty(&doc).expect("json"));
        return Ok(());
    }
    let side_word = |s: i64| if s == LONG { "long" } else { "short" };
    println!("{}   {}   template {}   market {}", o.kind(), p2sh_address(rs, net), &to_hex(&tpl)[..16], &to_hex(&market)[..16]);
    match o {
        OObj::C(_) => unreachable!("handled above"),
        OObj::Pair(p) => {
            let sc = p.m.p.scale as i128;
            println!("size {} units ({} base units)   range bl {} .. bs {} KAS   entry {}   floor value {} KAS", fmt_units(p.size as i128, sc), p.size, fmt_kas(p.bl as i128), fmt_kas(p.bs as i128), fmt_kas(p.entry as i128), fmt_kas(p.floor() as i128));
            println!("long   {}   listing ask {} (min part {}, tip {})", to_hex(&p.long_key), fmt_kas(p.long_ask as i128), p.long_min, fmt_kas(p.long_tip as i128));
            println!("short  {}   listing bid {} (min part {}, tip {})", to_hex(&p.short_key), fmt_kas(p.short_bid as i128), p.short_min, fmt_kas(p.short_tip as i128));
            println!("underwriter {}   slot {}   cover rate {} KAS   premium {} KAS a term", to_hex(&p.b.uw_key), to_hex(&p.b.uw_id), fmt_kas(p.b.cover_rate as i128), fmt_kas(p.b.premium as i128));
            println!("cover expires at DAA {}; lapse settle from DAA {}; claims must land {} DAA before the expiry (the window and one step, review 10)", p.b.expiry, p.lapse_from(), p.m.p.challenge_daa + p.m.bond.step);
        }
        OObj::Pending(w) => {
            let status = match w.status {
                PENDING => "pending: contestable until the window ends",
                CONTESTED => "contested: its dispute decides",
                UPHELD => "upheld: finalize at once",
                REFUTED => "refuted: finalize at once (restores the part)",
                _ => "in an unknown state",
            };
            println!(
                "{} claim ({status}): the {} of {} units of the range {} .. {} KAS at the vouched price {} KAS (t0 {})",
                if w.kind == KIND_LIQ { "liquidation" } else { "close" },
                side_word(w.side),
                fmt_units(w.n as i128, w.m.p.scale as i128),
                fmt_kas(w.bl as i128),
                fmt_kas(w.bs as i128),
                fmt_kas(w.quote as i128),
                w.t0
            );
            println!("bond {} KAS, refund {} KAS, keeper fee {} KAS; underwriter {}; long {} short {}", fmt_kas(w.bond as i128), fmt_kas(w.refund as i128), fmt_kas(w.fee as i128), to_hex(&w.b.uw_key), to_hex(&w.long_key), to_hex(&w.short_key));
            if w.status != PENDING {
                println!("contested at P = {}; disputer {}", w.clock, to_hex(&w.disputer));
            }
            println!("contest window {} DAA from the UTXO's DAA", w.m.p.challenge_daa);
        }
        OObj::Order(x) => {
            let sc = x.m.p.scale as i128;
            println!(
                "{} order of {} units left, limit {} KAS, own margin rate {} KAS, accepts counter rate >= {} KAS, min fill {} units, tip {} KAS, premium at most {} KAS",
                side_word(x.side),
                fmt_units(x.size_left as i128, sc),
                fmt_kas(x.limit as i128),
                fmt_kas(x.my_rate as i128),
                fmt_kas(x.min_counter_rate as i128),
                fmt_units(x.min_fill as i128, sc),
                fmt_kas(x.tip as i128),
                fmt_kas(x.prem_max as i128)
            );
            println!("owner {}   active from DAA {}   expires DAA {}   slot accepted {}", to_hex(&x.owner), x.active_from, x.expiry_daa, if x.uw_accept == [0; 32] { "any".to_string() } else { to_hex(&x.uw_accept) });
        }
        OObj::Slot(b) => {
            let sum: i64 = b.ring.iter().sum();
            println!("{} slot of {}   cover counted {} KAS", if b.status == kpf_protocol::bond::STATUS_UNBONDING { "unbonding" } else { "active" }, to_hex(&b.owner), fmt_kas(sum as i128));
            if let Some(f) = file {
                println!("capacity {} KAS (rho {})   unbonding delay {} DAA", fmt_kas(capacity(f.amount as i64, b.m.p.rho_bps) as i128), b.m.p.rho_bps as f64 / 1e4, b.m.p.unbond);
            }
        }
        OObj::Stake(s) => {
            println!("{}   owner {}", stake_state_words(s), to_hex(&s.owner));
            match s.status {
                kpf_protocol::judge::STATUS_RECEIPT => println!("receipt: {} KAS on {} (round {}, anchor {})", fmt_kas(s.amt as i128), if s.side == YES { "YES" } else { "NO" }, s.round, s.anchor),
                kpf_protocol::judge::STATUS_DISPUTE | kpf_protocol::judge::STATUS_RESOLVED => println!("{} leads (YES {} KAS, NO {} KAS), anchor {}, lead changes {}", if s.side == YES { "YES" } else { "NO" }, fmt_kas(s.yes as i128), fmt_kas(s.no as i128), s.anchor, s.round),
                _ => println!("unbonding delay {} DAA, minimum stake {} KAS, stake counts if {} DAA older than the claim", s.m.p.unbond, fmt_kas(s.m.p.min_stake as i128), s.m.p.age),
            }
        }
    }
    if let Some(f) = file {
        println!("utxo {}:{}  {} KAS  DAA {}  covenant id {}", f.op.transaction_id, f.op.index, fmt_kas(f.amount as i128), crate::cmds::daa_str(f.daa), crate::cmds::short_hash(&f.covenant_id));
    }
    Ok(())
}

// ---------------------------------------------------------------- watch

/// `legacy oracle-watch`: for the key `--me`, every claim against it and the time left to contest, its pairs' underwriter
/// cover expiry and what follows it, and the disputes it has stake in, from object files (`--object`, `--scan DIR`).
/// With `--node` every object's DAA score and value are read from the node; without it a DAA read from a file is shown
/// as unchecked (review 6).
pub fn watch_cmd(a: &Args) -> R<()> {
    a.only(&["me", "object", "scan", "daa", "node", "json", "feed-price", "feed-at-t0"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let me = keys::party(a.need("me")?, net)?;
    let t = now(a, &mut node)? as i64;
    let mut files: Vec<String> = a.all("object").into_iter().map(String::from).collect();
    if let Some(d) = a.get("scan") {
        for x in std::fs::read_dir(d).map_err(|x| format!("{d}: {x}"))? {
            let p = x.map_err(e)?.path();
            if p.extension().is_some_and(|x| x == "json") {
                files.push(p.display().to_string());
            }
        }
    }
    let mut rows = vec![];
    // Review 11: with W of minutes a claim is contestable only by an automated watcher; given the feed (`--feed-price`, the
    // feed now, which is the feed at P for a claim that has just landed, and optionally `--feed-at-t0`), every pending
    // claim within its window that is not within g of the feed at both moments is marked CONTEST NOW with its deadline.
    let feed_now = if a.has("feed-price") { Some(price(a, "feed-price")?) } else { None };
    let feed_t0 = if a.has("feed-at-t0") { Some(price(a, "feed-at-t0")?) } else { feed_now };
    let mut urgent: Vec<(String, i64)> = vec![];
    let within = |q: i64, f: i64, g: i64| (f as i128) * 10_000 >= q as i128 * (10_000 - g) as i128 && (f as i128) * 10_000 <= q as i128 * (10_000 + g) as i128;
    for f in files {
        let Ok(mut of) = ObjFile::load(&f) else { continue };
        let Ok(obj) = OObj::decode(&of.redeem) else { continue };
        // Review 6 (note 3): the DAA score decides whether a claim is valid and when its window ends, so it is read from
        // the node whenever one is given; a file's own `node daa` is marked as unchecked.
        let unchecked = match node.as_mut() {
            Some(n) => {
                if let Err(x) = crate::cmds::refresh(n, &mut of, net) {
                    rows.push((f.clone(), format!("NOT AT THE NODE: {x}; nothing in this file is current")));
                    continue;
                }
                ""
            }
            None if of.daa.is_some() => " [DAA from the object file, not checked against a node: pass --node]",
            None => "",
        };
        let daa = of.daa.map(|d| d as i64);
        let before = rows.len();
        match obj {
            OObj::Pending(w) => {
                let mine = w.long_key == me || w.short_key == me;
                if !mine && w.b.uw_key != me && w.disputer != me {
                    continue;
                }
                let against = w.defender() == me;
                let what = if w.kind == KIND_LIQ { "liquidation" } else { "close" };
                let msg = match (w.status, daa) {
                    (PENDING, Some(p)) => {
                        let until = p + w.m.p.challenge_daa - 1;
                        let valid = w.valid_at(p);
                        // Review 10 (R10-F2, R10-N2): a valid liquidation must be finalized before the expiry, or a cure
                        // landing after it leaves a pair no renewal accepts (it settles at its entry).
                        let hurry = if w.kind == KIND_LIQ && valid && !against {
                            format!("; FINALIZE IT BEFORE THE COVER'S EXPIRY (DAA {}): a cure by the loser landing after the expiry leaves a pair no renewal accepts, which then settles at its entry price", w.b.expiry)
                        } else {
                            String::new()
                        };
                        // Review 11: the watcher's verdict at the feed it was given (the two-moment rule).
                        let verdict = match (feed_now, feed_t0) {
                            (Some(fp), Some(f0)) if t <= until => {
                                let g = w.m.p.g_bps;
                                if within(w.quote, f0, g) && within(w.quote, fp, g) {
                                    format!("; within {} % of the feed at both moments: true, do not contest", g as f64 / 100.0)
                                } else {
                                    urgent.push((f.clone(), until));
                                    format!("; CONTEST NOW (by DAA {until}): the price is not within {} % of the feed ({} KAS at t0, {} KAS now)", g as f64 / 100.0, fmt_kas(f0 as i128), fmt_kas(fp as i128))
                                }
                            }
                            _ => String::new(),
                        };
                        format!(
                            "{} {what} of the {} at {} KAS{}; {}; finalizable from DAA {}{hurry}{verdict}",
                            if against { "A CLAIM AGAINST YOU:" } else { "a claim on your pair:" },
                            if w.side == LONG { "long" } else { "short" },
                            fmt_kas(w.quote as i128),
                            if valid { "" } else { " (void: it will restore the part; the bond goes back to the underwriter)" },
                            if t <= until { format!("contest until DAA {until} ({} DAA left): kpf legacy contest --pending {f} --stake <your aged stake>", until - t) } else { "the contest window has ended".into() },
                            p + w.m.p.challenge_daa
                        )
                    }
                    (PENDING, None) => format!("a pending {what}: its DAA is unknown (run kpf node status --update)"),
                    (CONTESTED, Some(c)) if c >= w.clock + w.m.p.challenge_daa => format!(
                        "a contested {what}, but the contest landed at DAA {c}, after the window (it ended at DAA {}): the verdict will be ignored and the claim settles as if uncontested once its dispute resolves (kpf legacy resolve)",
                        w.clock + w.m.p.challenge_daa - 1
                    ),
                    (CONTESTED, _) => format!("a contested {what}: resolves when its dispute's round closes (kpf legacy resolve)"),
                    (UPHELD, _) => format!("an upheld {what}: finalize at once (kpf legacy oracle-finalize --pending {f})"),
                    _ => format!("a refuted {what}: finalize at once to restore the part and pay the bond (kpf legacy oracle-finalize --pending {f})"),
                };
                rows.push((f.clone(), msg));
            }
            OObj::Pair(p) => {
                if p.long_key != me && p.short_key != me && p.b.uw_key != me {
                    continue;
                }
                let x = p.b.expiry;
                let step = p.m.bond.step;
                let lapse = x + p.m.bond.tail;
                let settle_from = p.lapse_from();
                // Review 10 (R10-F2): a claim is valid only if it lands challengeDaa + stepDaa before the expiry.
                let last_claim = OPending::last_valid_landing(&p.m, x);
                let msg = if t < x - step {
                    format!("your underwriter's cover runs until DAA {x} ({} DAA left); renewal from DAA {}; until a renewal, claims landing after DAA {last_claim} are void", x - t, x - step)
                } else if t < x {
                    format!("COVER EXPIRES at DAA {x} ({} DAA left): the underwriter may renew now (and should before it proposes a claim: claims landing after DAA {last_claim} are void until a renewal)", x - t)
                } else if t < lapse {
                    // Review 10 (R10-N2): whether the underwriter can still renew depends on when this UTXO was accepted.
                    let renew = match daa.and_then(|d| p.unrenewable_why(d.max(0) as u64)) {
                        Some(why) => format!("the underwriter can no longer renew it: {why}"),
                        None if daa.is_some() => "the underwriter may still renew (this pair UTXO was accepted no later than the expiry); an entry of yours accepted after the expiry fixes the lapse date".into(),
                        None => "the underwriter may still renew only if this pair UTXO was accepted no later than the expiry (its DAA is unknown: pass --node)".into(),
                    };
                    format!("THE COVER HAS EXPIRED (DAA {x}): no claim is valid; {renew}; the cover lapses at DAA {lapse}; lapse settle at the entry price from DAA {settle_from}")
                } else if (t as u64) < settle_from {
                    format!("THE COVER HAS LAPSED (DAA {lapse}): anyone may settle the pair at its entry price from DAA {settle_from} (kpf legacy lapse-settle --pair {f}), whatever its parties do meanwhile; a price-free exit (transfer, mutual or cooperative close) is open meanwhile")
                } else {
                    format!("THE COVER HAS LAPSED: anyone may settle the pair at its entry price now (kpf legacy lapse-settle --pair {f}); a price-free exit (transfer, mutual or cooperative close) is open meanwhile")
                };
                // Review 11 (R11-F1): a party always has its own exit at the feed, whatever the underwriter does.
                let own = if p.long_key == me || p.short_key == me { format!("; you can close your own side at the feed at any time, with your own bond and no other signature (kpf legacy oracle-close --pair {f} --side long|short --price <the feed>), settled {} DAA after it lands; a lapse at the entry pays the side the feed favours less than the feed", p.m.p.challenge_daa) } else { String::new() };
                rows.push((f.clone(), msg + &own));
            }
            OObj::Stake(s) if s.owner == me || s.status == kpf_protocol::judge::STATUS_DISPUTE => {
                let msg = match s.status {
                    6 => format!("your stake of {} KAS is committed to a dispute on {} (anchor {}): it is paid or forfeited when the dispute's pool settles", fmt_kas(s.amt as i128), if s.side == YES { "YES" } else { "NO" }, s.anchor),
                    7 => {
                        let st = if s.start == -1 { daa.unwrap_or(0) } else { s.start };
                        format!("a dispute: {} leads (YES {} KAS, NO {} KAS); it resolves from DAA {}", if s.side == YES { "YES" } else { "NO" }, fmt_kas(s.yes as i128), fmt_kas(s.no as i128), st + s.m.p.round)
                    }
                    8 => "a resolved pool: settle the receipts (kpf legacy settle-pool)".into(),
                    4 => format!("your free stake of {} KAS", fmt_kas(of.amount as i128)),
                    _ => format!("your unbonding stake of {} KAS", fmt_kas(of.amount as i128)),
                };
                rows.push((f.clone(), msg));
            }
            OObj::Slot(b) if b.owner == me => {
                let sum: i64 = b.ring.iter().sum();
                rows.push((f.clone(), format!("your slot: {} KAS of cover counted of a capacity of {} KAS", fmt_kas(sum as i128), fmt_kas(capacity(of.amount as i64, b.m.p.rho_bps) as i128))));
            }
            _ => {}
        }
        if rows.len() > before {
            if let Some(r) = rows.last_mut() {
                r.1 += unchecked;
            }
        }
    }
    if a.has("json") {
        let v: Vec<Value> = rows
            .iter()
            .map(|(f, m)| {
                let u = urgent.iter().find(|(uf, _)| uf == f);
                json!({"file": f, "status": m, "contestNow": u.is_some(), "contestUntil": u.map(|(_, d)| *d)})
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&json!(v)).expect("json"));
    } else if rows.is_empty() {
        println!("nothing of {} among the objects given", to_hex(&me));
    } else {
        for (f, m) in rows {
            println!("{f}\n  {m}");
        }
    }
    let _ = (Path::new("."), SHORT);
    // Review 11: a watcher's check ends with an error (exit code 3, `main`) when a claim must be contested now.
    if let Some((f, d)) = urgent.iter().min_by_key(|(_, d)| *d) {
        return Err(format!("{CONTEST_NOW}: {} claim(s) to contest; the first deadline is DAA {d} ({f})", urgent.len()));
    }
    Ok(())
}

/// The prefix of the error `legacy oracle-watch` ends with when a claim must be contested now (`main` exits with code 3).
pub const CONTEST_NOW: &str = "CONTEST NOW";

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Args {
        Args::parse(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap()
    }

    /// A node whose position output stands until it notifies a change of it once; then it stands no more.
    struct Taken {
        replies: std::collections::VecDeque<String>,
        told: std::rc::Rc<std::cell::Cell<bool>>,
        sent: std::rc::Rc<std::cell::RefCell<Vec<Value>>>,
        pos: (String, TransactionOutpoint),
    }
    impl crate::node::Wire for Taken {
        fn send(&mut self, text: &str) -> Result<(), String> {
            let v: Value = serde_json::from_str(text).unwrap();
            self.sent.borrow_mut().push(v.clone());
            let p = match v["method"].as_str().unwrap() {
                "getBlockDagInfo" => json!({"network": "testnet-10", "virtualDaaScore": 100, "sink": "ab"}),
                "getUtxosByAddresses" if !self.told.get() => json!({"entries": [{"address": self.pos.0, "outpoint": {"transactionId": self.pos.1.transaction_id.to_string(), "index": 0}, "utxoEntry": {"amount": 1, "blockDaaScore": 50}}]}),
                "getUtxosByAddresses" => json!({"entries": []}),
                _ => json!({"id": 1}),
            };
            self.replies.push_back(json!({"id": v["id"], "method": v["method"], "params": p}).to_string());
            Ok(())
        }
        fn recv(&mut self, wait: std::time::Duration) -> Result<Option<String>, String> {
            if let Some(r) = self.replies.pop_front() {
                return Ok(Some(r));
            }
            if wait < std::time::Duration::from_millis(10) || self.told.replace(true) {
                return Ok(None);
            }
            Ok(Some(json!({"method": "utxosChangedNotification", "params": {"UtxosChanged": {"added": [], "removed": [{"address": self.pos.0, "outpoint": {"transactionId": "00", "index": 0}, "utxoEntry": {}}]}}}).to_string()))
        }
    }

    /// Review T36-3. A statement sent and waited for stops being waited for once the position output it spends stands
    /// no more (another transaction took it) and its own output does not stand: nothing waits to its time, and nothing
    /// is killed. With `--no-wait` it is kept for the loop (`unwaited_take`), whose state keeps it as JSON and reads it
    /// back; where it stands is one call: landed, gone, or waiting.
    #[test]
    fn t36_3_a_statement_that_cannot_land_is_not_waited_for_and_the_loop_keeps_what_it_did_not_wait_for() {
        let op = |b: u8| TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes([b; 32]), index: 0 };
        let key = [7u8; 32];
        let coin = KeyUtxo { outpoint: op(2), amount: 5 * 100_000_000, daa: 40, key };
        let stmt = kaspa_consensus_core::tx::Transaction::new(kpf_protocol::tx::TX_VERSION, vec![kaspa_consensus_core::tx::TransactionInput::new_with_compute_budget(op(1), vec![], 0, 0), kaspa_consensus_core::tx::TransactionInput::new_with_compute_budget(op(2), vec![], 0, 0)], vec![], 0, kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE, 0, vec![]);
        let mass = kpf_protocol::tx::MassReport { size: 0, compute: 1_000, transient: 0, transient_normalized: 0, storage: 0, fee_mass: 1_000, priority_mass: 1_000 };
        let sg = OSigned { tx: stmt.clone(), entries: vec![], fee: 300_000, mass, units: vec![], input_labels: vec![], output_labels: vec![], created: vec![] };
        let pos = ("kaspatest:position".to_string(), op(1));
        let told = std::rc::Rc::new(std::cell::Cell::new(false));
        let sent = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
        let w = Taken { replies: Default::default(), told: told.clone(), sent: sent.clone(), pos: pos.clone() };
        let mut node = Some(Node::new(WsTransport::with_wire(Box::new(w), "ws://fake")));
        let a = args(&["position", "liquidate", "--submit", "--node", "ws://fake"]);
        let began = std::time::Instant::now();
        landed_or_killed(&a, &mut node, &sg, "kaspatest:statement", Some(pos.clone()), 200, &KeySet::new(), std::slice::from_ref(&coin), Network::Testnet10).unwrap();
        assert!(began.elapsed() < std::time::Duration::from_secs(5), "not waited to its time");
        assert!(told.get());
        assert!(!sent.borrow().iter().any(|v| v["method"] == "submitTransaction"), "nothing killed");
        // --no-wait: kept for the loop, and its JSON read back.
        // (`--no-wait` is a switch of the bilateral build alone: set here as either build reads it.)
        let mut a = args(&["position", "liquidate", "--submit", "--node", "ws://fake"]);
        a.set("no-wait", "");
        landed_or_killed(&a, &mut node, &sg, "kaspatest:statement", Some(pos.clone()), 200, &KeySet::new(), std::slice::from_ref(&coin), Network::Testnet10).unwrap();
        let kept = unwaited_take();
        assert_eq!(kept.len(), 1);
        let back = Unwaited::from_json(&kept[0].to_json()).expect("read back");
        assert_eq!((back.tx.id(), back.landed_at.as_str(), back.on.clone(), back.deadline, back.coin.outpoint, back.coin.key, back.rate), (stmt.id(), "kaspatest:statement", Some(pos.clone()), 200, coin.outpoint, key, 300), "its kill pays no less than 300 sompi a gram (review T36-4 c)");
        assert!(unwaited_take().is_empty(), "taken once");
        // Where it stands, one call each.
        #[derive(Default)]
        struct Table(Vec<Value>);
        impl Transport for Table {
            fn call(&mut self, _: &str, _: Value) -> Result<Value, String> {
                Ok(json!({ "entries": self.0 }))
            }
        }
        let entry = |o: &TransactionOutpoint| json!({"outpoint": {"transactionId": o.transaction_id.to_string(), "index": o.index}, "utxoEntry": {"amount": 1, "blockDaaScore": 9}});
        let stood = |v: Vec<Value>| look_unwaited(&mut Node::new(Table(v)), &back).unwrap();
        assert_eq!(stood(vec![entry(&op(1))]), Stands::Waiting);
        assert_eq!(stood(vec![]), Stands::Gone);
        assert_eq!(stood(vec![entry(&TransactionOutpoint { transaction_id: stmt.id(), index: 0 })]), Stands::Landed);
    }

    /// Review 7 (R7-F2): with a node the trace is required (no flag excuses it); without one an explicit flag is.
    #[test]
    fn the_trace_gate_of_contest_and_deposit() {
        let none = args(&["deposit"]);
        let ack = args(&["deposit", "--accept-untraced"]);
        let e1 = untraced_or_refuse(&none, true, "deposit", false).unwrap_err();
        assert!(e1.contains("--claim-tx") && e1.contains("--opening"), "{e1}");
        assert!(untraced_or_refuse(&ack, true, "deposit", false).is_err(), "with a node the flag does not excuse a missing trace");
        assert!(untraced_or_refuse(&none, true, "deposit", true).is_ok());
        assert!(untraced_or_refuse(&none, false, "deposit", true).is_err(), "without a node the UTXO is unchecked: the flag is needed");
        assert!(untraced_or_refuse(&none, false, "contest", false).unwrap_err().contains("--accept-untraced"));
        assert!(untraced_or_refuse(&ack, false, "contest", false).is_ok());
    }

    /// Live run 1 (three node refusals "sequence locks conditions was not met"): a relative lock r on an input of DAA d
    /// is usable from d + r (consensus: spendable once the DAA exceeds d + r - 1), a DAA lock time t from t + 1; the
    /// latest one wins; with a node a submission before it is refused locally, a dry run says it is not yet usable,
    /// offline the line is information.
    #[test]
    fn relative_locks_are_compared_with_the_node_before_submitting() {
        use kaspa_consensus_core::tx::{ScriptPublicKey, Transaction, TransactionInput, TransactionOutpoint, UtxoEntry};
        let op = |i: u32| TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes([1; 32]), index: i };
        let inp = |i: u32, seq: u64| TransactionInput::new(op(i), vec![], seq, 1);
        let ent = |daa: u64| UtxoEntry::new(1, ScriptPublicKey::from_vec(0, vec![]), daa, false, None);
        let tx = |ins: Vec<TransactionInput>, lock: u64| Transaction::new(0, ins, vec![], lock, kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE, 0, vec![]);
        // Nothing locked: a funder (sequence 0) and no lock time.
        assert_eq!(usable_from(&tx(vec![inp(0, 0)], 0), &[ent(100)]), None);
        // The slot of an open, rateDaa = 50, its UTXO at DAA 1,000: usable from 1,050.
        let t = tx(vec![inp(0, 0), inp(1, 50)], 0);
        let (from, why) = usable_from(&t, &[ent(7), ent(1_000)]).unwrap();
        assert_eq!(from, 1_050);
        assert!(why.contains("input 1 must be 50 DAA old"), "{why}");
        // A lock time later than the relative lock wins; one disabled sequence is ignored.
        let t = tx(vec![inp(0, 50), inp(1, (1 << 63) | 9_999)], 2_000);
        assert_eq!(usable_from(&t, &[ent(1_000), ent(0)]).unwrap().0, 2_001);
        // The verdicts.
        let e = lock_verdict(1_050, "x", Some(1_000), true).unwrap_err();
        assert!(e.contains("usable from DAA 1050 (now 1000, about 5.0 s"), "{e}");
        assert!(lock_verdict(1_050, "x", Some(1_000), false).unwrap().starts_with("NOT YET USABLE: usable from DAA 1050"));
        assert!(lock_verdict(1_050, "x", Some(1_050), true).unwrap().starts_with("usable from DAA 1050 (now 1050"));
        assert!(lock_verdict(1_050, "x", None, true).unwrap().contains("no --node"));
    }

    /// A node that knows one UTXO and counts the queries it is asked.
    struct Mock {
        txid: String,
        daa: u64,
        asked: usize,
    }
    impl Transport for Mock {
        fn call(&mut self, method: &str, _params: Value) -> Result<Value, String> {
            assert_eq!(method, "getUtxosByAddresses", "one small query per object, nothing else");
            self.asked += 1;
            Ok(json!({"entries": [{"outpoint": {"transactionId": self.txid, "index": 1},
                "utxoEntry": {"amount": 1_000_000_000u64, "blockDaaScore": self.daa, "covenantId": null}}]}))
        }
    }

    /// Defect 3 of the first live run: a command given a node refreshes an object file that has no DAA score (or a
    /// stale one) from the node, one query per object; without a node the refusal names the fix.
    #[test]
    fn a_node_fills_in_a_missing_or_stale_daa_and_offline_refuses_with_the_fix() {
        let net = Network::Testnet10;
        let m = OMarket::testnet([7; 32]);
        let st = Js::free([9; 32], m.judge_market());
        let txid = "ab".repeat(32);
        let dir = std::env::temp_dir().join(format!("kpf-daa-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, daa: Option<u64>| {
            let f = ObjFile { op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes(hex32(&txid).unwrap()), index: 1 }, amount: 1_000_000_000, daa, covenant_id: Hash::default(), redeem: OObj::Stake(st.clone()).redeem() };
            let p = dir.join(name);
            write_json(&p, &f.to_json(net)).unwrap();
            p.display().to_string()
        };
        let fresh = write("no-daa.json", None);
        let stale = write("stale.json", Some(5));
        // Offline: refused, and the message says what fixes it.
        let none: &mut Option<Node<Mock>> = &mut None;
        let err = stake_from(&fresh, none, net).unwrap_err();
        assert!(err.contains("has no `node daa`") && err.contains("--node"), "{err}");
        // Offline with a DAA in the file: used as it is.
        assert_eq!(stake_from(&stale, none, net).unwrap().daa, 5);
        // With a node: filled in, and a stale score replaced; one query per object.
        let mut node = Some(Node::new(Mock { txid: txid.clone(), daa: 777, asked: 0 }));
        assert_eq!(stake_from(&fresh, &mut node, net).unwrap().daa, 777);
        assert_eq!(stake_from(&stale, &mut node, net).unwrap().daa, 777);
        assert_eq!(node.as_ref().unwrap().t.asked, 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Review 10 (R10-F1, R10-N2): `--any-slot` and `--void-ok` are switches (before, `--any-slot` took the next argument
    /// as its value, so `--any-slot --escrow 3000` dropped the escrow); the order text states the least part and the whole
    /// order's worst case, one carrier however many parts.
    #[test]
    fn order_texts_state_the_part_floor_and_the_whole_order_bound() {
        let a = args(&["legacy oracle-order", "--any-slot", "--escrow", "3000"]);
        assert!(a.has("any-slot"));
        assert_eq!(a.get("escrow"), Some("3000"));
        assert!(args(&["vouch", "--void-ok"]).has("void-ok"));
        let m = OMarket::testnet([7; 32]);
        let sc = m.p.scale;
        let o = OOpen {
            m,
            side: LONG,
            owner: [1; 32],
            size_left: 2 * sc,
            limit: 1_050_000_000,
            my_rate: 100_000_000,
            min_counter_rate: 0,
            min_fill: m.p.min_size,
            tip: 0,
            active_from: 0,
            expiry_daa: 1_000_000_000,
            uw_accept: [0; 32],
            prem_max: 0,
        };
        assert_eq!(o.least_part(), Some(20 * m.p.min_size), "0.2 unit at 1 KAS: the 0.2 KAS floor");
        let t = order_risk_lines(&o).join("\n");
        assert!(t.contains("at least 0.2 units") && t.contains("at most 10 parts") && t.contains("only the part that empties the order pays a carrier"), "{t}");
        assert!(t.contains("at most 0.2 KAS for the whole order"), "{t}");
        let whole = OOpen { min_fill: o.size_left, ..o.clone() };
        assert!(order_risk_lines(&whole).join("\n").contains("filled or taken whole"));
        let tiny = OOpen { size_left: 10 * m.p.min_size, ..o };
        assert_eq!(tiny.least_part(), None);
        assert!(order_risk_lines(&tiny).join("\n").contains("no fill or take can ever accept it"));
    }

    /// Defect 7: a dry run writes under `dry-run/`; only a submitted transaction writes at the top of the out-dir.
    #[test]
    fn dry_runs_have_their_own_folder() {
        let a = args(&["x", "--out-dir", "somewhere"]);
        assert_eq!(out_dir(&a, true), PathBuf::from("somewhere").join("dry-run"));
        assert_eq!(out_dir(&a, false), PathBuf::from("somewhere"));
        assert_eq!(out_dir(&args(&["x"]), true), PathBuf::from("kpf-out").join("dry-run"));
    }
}

// ---------------------------------------------------------------- signing on two machines

/// The keys an object names as its parties, and whether its template lives under a covenant id (a free or
/// unbonding judge stake carries none by design: its owner's key spends it).
fn object_parties(o: &OObj) -> (Vec<[u8; 32]>, bool) {
    match o {
        OObj::Order(x) => (vec![x.owner], true),
        OObj::Pair(p) => (vec![p.long_key, p.short_key], true),
        OObj::Pending(_) => (vec![], true),
        OObj::Slot(b) => (vec![b.owner], true),
        OObj::Stake(js) => (vec![js.owner], !(js.status == STATUS_FREE || js.status == STATUS_UNBONDING)),
        OObj::C(c) => (crate::ccmds::party_keys(c), true),
    }
}

/// Review C13 (C13-F1): whether an object's own script accepts its parameters (what every builder checks before it
/// writes one: an account, a stake or an order whose terms its script refuses is spent by no entry, or only with the
/// other party's signature), and whether a plain funding input may write the kind as a genesis. A charge, a pending
/// part, a claim, an exit, an epoch table, a pair are written by a contract that is an input of the transaction, or by
/// nobody.
fn object_sound(o: &OObj) -> R<bool> {
    use kpf_protocol::committee_build::CObj;
    let refused = |x: String| format!("its own script refuses its parameters ({x})");
    match o {
        OObj::C(CObj::Cross(x)) => x.check().map(|_| true).map_err(|x| refused(x.to_string())),
        OObj::C(CObj::Order(x)) => x.m.check().map(|_| true).map_err(|x| refused(x.to_string())),
        OObj::C(CObj::Committee(r)) => r.p.check().map(|_| true).map_err(|x| refused(x.to_string())),
        OObj::C(CObj::Pair(p)) => p.m.check().map(|_| false).map_err(|x| refused(x.to_string())),
        OObj::Stake(js) => js.m.p.check().map(|_| js.status == STATUS_FREE).map_err(|x| refused(x.to_string())),
        _ => Ok(false),
    }
}

/// What the keys at hand are owed by an object at its entries, where the tool can say (an account's margins, a
/// pair's sides): a part that holds nothing is no part (review C13, C13-F2).
fn part_of(o: &OObj, keys: &KeySet) -> Option<i64> {
    use kpf_protocol::committee_build::CObj;
    match o {
        OObj::C(CObj::Cross(x)) => Some(if keys.has(&x.a_key) { x.a_margin } else { 0 } + if keys.has(&x.b_key) { x.b_margin } else { 0 }),
        OObj::C(CObj::Pair(p)) => Some(if keys.has(&p.long_key) { p.long_at(p.entry) } else { 0 } + if keys.has(&p.short_key) { p.short_at(p.entry) } else { 0 }),
        _ => None,
    }
}

/// `key sign`: the owner of the plain inputs a `--partial` transaction left unsigned reads what the transaction does,
/// signs them and (with `--submit`) sends it. What is printed is read from the transaction itself, before and after
/// the signing: every output is named by its script and its covenant binding (yours, an object of a pinned template
/// with its state, another address, or a script the tool does not know), never by the labels or the title the file
/// carries, which are the other party's words.
pub fn cosign_cmd(a: &Args) -> R<()> {
    a.only(&["tx", "key", "market", "daa", "node", "submit", "out-dir", "no-save"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let path = a.need("tx")?;
    // Review C14 (C14-F1, C14-N1): the markets the co-signer checked (`market check`), and the present.
    let refs = a.all("market").iter().map(|f| crate::ccmds::checked_market(f)).collect::<R<Vec<_>>>()?;
    let known: Vec<([u8; 32], [u8; 32])> = refs.iter().map(|m| (m.id(), m.committee_id)).collect();
    let t = if a.has("daa") || node.is_some() { Some(now(a, &mut node)? as i64) } else { None };
    let v = read_json(path)?;
    if v["format"].as_str() != Some("kpf-partial/1") {
        return Err(format!("{path} is not a partly signed transaction (`--partial` writes one)"));
    }
    if v["network"].as_str() != Some(net.name()) {
        return Err(format!("{path} is for the network {}, not {}", v["network"], net.name()));
    }
    let part: OPartial = serde_json::from_value(v["partial"].clone()).map_err(|x| format!("{path}: {x}"))?;
    let keys = keys::keyset(&a.all("key"))?;
    // Review C11 (C11-N3): what the other party signed is checked before anything is signed here.
    part.check_signed().map_err(|x| format!("REFUSED: {x}"))?;
    let mine: Vec<[u8; 32]> = part.open.iter().map(|(_, k)| *k).filter(|k| keys.has(k)).collect();
    println!("== cosign (the writer calls it {:?}; what follows is read from the transaction)", v["title"].as_str().unwrap_or(""));
    let (mut put_in, mut back, mut objects, mut foreign, mut elsewhere) = (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut in_labels = vec![];
    for (i, e) in part.entries.iter().enumerate() {
        match part.open.iter().find(|(j, _)| *j == i) {
            Some((_, k)) => {
                put_in += e.amount;
                println!("  in  {i}: {} KAS of {}   YOU SIGN THIS", fmt_kas(e.amount as i128), p2pk_address(k, net));
                in_labels.push("yours".to_string());
            }
            None => {
                println!("  in  {i}: {} KAS by the file, signed by the other party", fmt_kas(e.amount as i128));
                in_labels.push("the other party's".to_string());
            }
        }
    }
    let mut out_labels = vec![];
    for (i, o) in part.tx.outputs.iter().enumerate() {
        if let Some(k) = mine.iter().find(|k| o.script_public_key == kpf_protocol::tx::p2pk_spk(k)) {
            back += o.value;
            println!("  out {i}: {} KAS to you ({})", fmt_kas(o.value as i128), p2pk_address(k, net));
            out_labels.push("to you".to_string());
            continue;
        }
        // An object: the file names a redeem script for this output, it is the output's script, it is of a pinned
        // template, and the output carries a covenant id this transaction gives it (an input's, or the genesis id of
        // what its authorizing input writes). Review C11 (C11-F1): a script alone is not an object. An output with an
        // object's script and no covenant id is spent by no entry of that script: whatever is put into it stays there.
        if let Some((_, rs, _)) = part.created.iter().find(|(j, _, _)| *j == i) {
            if let Ok(obj) = OObj::decode(rs) {
                if obj.spk() == o.script_public_key {
                    let (parties, needs_id) = object_parties(&obj);
                    let id = part.bound(i);
                    if needs_id && id.is_none() {
                        return Err(format!("REFUSED: output {i} has the script of a {} and carries no covenant id that this transaction gives it: no entry of that script spends such an output, and the {} KAS in it would be locked. Nothing was signed", obj.kind(), fmt_kas(o.value as i128)));
                    }
                    if !needs_id && o.covenant.is_some() {
                        return Err(format!("REFUSED: output {i} is a {} that should carry no covenant id and carries one. Nothing was signed", obj.kind()));
                    }
                    let by_funder = object_sound(&obj).map_err(|x| format!("REFUSED: output {i} is a {} and {x}: what is put into it may never come out. Nothing was signed", obj.kind()))?;
                    // Written by a plain input (a genesis a funder authors, or no id at all), not by a contract among
                    // the inputs: only some kinds begin so.
                    let plain_author = match o.covenant {
                        None => true,
                        Some(b) => {
                            let auth = b.authorizing_input as usize;
                            part.entries.get(auth).is_some_and(|e| e.covenant_id != Some(b.covenant_id) && e.script_public_key.script().len() == 34 && e.script_public_key.script()[33] == 0xac)
                        }
                    };
                    if plain_author && !by_funder {
                        return Err(format!("REFUSED: output {i} is a {} written by a plain input: only a contract among the inputs writes one, and one written otherwise has nothing behind it. Nothing was signed", obj.kind()));
                    }
                    match id {
                        Some(id) => println!("  out {i}: {} KAS in an object (covenant id {}):", fmt_kas(o.value as i128), crate::cmds::short_hash(&id)),
                        None => println!("  out {i}: {} KAS in an object (no covenant id: its owner's key spends it):", fmt_kas(o.value as i128)),
                    }
                    match &obj {
                        OObj::C(c) => {
                            crate::ccmds::inspect_committee(&Args::default(), c, rs, None, net)?;
                            let (markets, until) = crate::ccmds::markets_of(c);
                            for (m, r) in &markets {
                                if known.is_empty() {
                                    println!("       CHECK: priced in the market {} by the committee {}: compare both with the market file you checked, or give it as --market", to_hex(m), to_hex(r));
                                } else if !known.contains(&(*m, *r)) {
                                    return Err(format!("REFUSED: output {i} is a {} priced in the market {} by the committee {}, which is none of the markets given with --market: whoever holds that committee prices it as it likes. Nothing was signed", obj.kind(), to_hex(m), to_hex(r)));
                                }
                            }
                            // An account carries terms of its own: with the market files, only those its markets
                            // give (review C15, C15-F1).
                            if let (false, kpf_protocol::committee_build::CObj::Cross(x)) = (known.is_empty(), c) {
                                crate::ccmds::position_of_markets(x, &refs).map_err(|x| format!("REFUSED: output {i} is an account and {x}. Nothing was signed"))?;
                            }
                            if let (Some(t), Some(u)) = (t, until) {
                                if u <= t {
                                    return Err(format!("REFUSED: output {i} is a {} whose date (DAA {u}) is already past (now {t}): an order past its expiry is refunded by anyone, an object past its lease settles at its entries. Nothing was signed", obj.kind()));
                                }
                            }
                        }
                        // Review C16 (C16-F1): the judge block a stake is bonded under decides whose charges it judges
                        // and how long it takes to leave.
                        OObj::Stake(js) => println!(
                            "judge stake of {}
       CHECK: under the judge block {}: a stake counts from {} DAA of age and leaves {} DAA after unbonding ({}); rounds of {} DAA, mu {} %, burn {} %, least stake {} KAS. Compare the block's id with the one your committee names (`committee show`)",
                            p2pk_address(&js.owner, net),
                            to_hex(&js.m.id),
                            js.m.p.age,
                            js.m.p.unbond,
                            crate::ccmds::secs_of(js.m.p.unbond),
                            js.m.p.round,
                            js.m.p.mu_bps as f64 / 100.0,
                            js.m.p.burn_bps as f64 / 100.0,
                            fmt_kas(js.m.p.min_stake as i128)
                        ),
                        other => println!("{}", other.kind()),
                    }
                    // Review C12 (C12-F1): whose the object is. An object that names none of the co-signer's keys is
                    // money given away, whatever its script.
                    let yours: Vec<String> = parties.iter().filter(|k| keys.has(k)).map(|k| p2pk_address(k, net)).collect();
                    let holds = part_of(&obj, &keys);
                    if yours.is_empty() {
                        foreign += o.value;
                        println!("       NONE OF THIS OBJECT'S KEYS IS YOURS");
                        out_labels.push(format!("object of other keys: {}", obj.kind()));
                    } else if holds == Some(0) {
                        foreign += o.value;
                        println!("       yours in it: {}, AND YOUR PART OF IT HOLDS NOTHING at its entries", yours.join(", "));
                        out_labels.push(format!("object in which your part holds nothing: {}", obj.kind()));
                    } else {
                        if let Some(v) = holds {
                            println!("       your part of it at its entries: {} KAS of the {} KAS it holds", fmt_kas(v as i128), fmt_kas(o.value as i128));
                        }
                        objects += o.value;
                        println!("       yours in it: {}", yours.join(", "));
                        out_labels.push(format!("object: {}", obj.kind()));
                    }
                    continue;
                }
            }
        }
        elsewhere += o.value;
        let sp = o.script_public_key.script();
        if sp.len() == 34 && sp[0] == 0x20 && sp[33] == 0xac {
            let k: [u8; 32] = sp[1..33].try_into().expect("32 bytes");
            println!("  out {i}: {} KAS to ANOTHER ADDRESS: {}", fmt_kas(o.value as i128), p2pk_address(&k, net));
            out_labels.push("to another address".to_string());
        } else {
            println!("  out {i}: {} KAS to a SCRIPT THIS TOOL DOES NOT KNOW", fmt_kas(o.value as i128));
            out_labels.push("to a script this tool does not know".to_string());
        }
    }
    let mut sg = part.cosign(&keys).map_err(e)?;
    // Review C11 (C11-F2): the second listing carries the tool's own words too, and the sums are apart.
    sg.input_labels = in_labels;
    sg.output_labels = out_labels;
    println!(
        "you put in {} KAS: {} KAS come back to you, {} KAS go into objects in which you have a part, {} KAS into objects in which you have none, {} KAS to other addresses or unknown scripts",
        fmt_kas(put_in as i128),
        fmt_kas(back as i128),
        fmt_kas(objects as i128),
        fmt_kas(foreign as i128),
        fmt_kas(elsewhere as i128)
    );
    println!("the fee is {} KAS if the other party's inputs hold what the file states (a transaction whose inputs do not cover its outputs is refused by every node)", fmt_kas(sg.fee as i128));
    if elsewhere > 0 {
        println!("WARNING: {} KAS go to addresses or scripts that are neither yours nor an object printed above: sign only if you mean to pay them", fmt_kas(elsewhere as i128));
    }
    if foreign > 0 {
        println!("WARNING: {} KAS go into objects none of whose keys is yours, or in which your part holds nothing: sign only if you mean to give them", fmt_kas(foreign as i128));
    }
    if a.has("submit") {
        println!("(sent in this run: to read first and send later, run `key sign` without --submit)");
    }
    finish_signed(a, "cosign", &sg, net, &mut node, a.has("submit"))
}
