//! The commands of committee markets (docs/DESIGN-COMMITTEE.md): the committee (`committee *`, `committee retire-table`,
//! `member withdraw`), signed prices (`price sign`, `price check`), and markets priced by a committee's epoch tables (`c-*`). Offline
//! unless `--node` is given, nothing submitted without `--submit`, every transaction verified locally first, as every
//! other command. A command with `--node` makes one query per object file it is given, one for the funder's UTXOs and
//! at most three for the DAA score and the submission; none of them polls.

use std::path::PathBuf;

use kaspa_consensus_core::tx::TransactionOutpoint;
use kaspa_consensus_core::Hash;
use kpf_protocol::cmarket::*;
use kpf_protocol::committee::*;
use kpf_protocol::committee_build::*;
use kpf_protocol::cross::{Cross, XLeg, XPending, XSettlement, XTerms, SIDE_A, SIDE_B};
use kpf_protocol::error::{from_hex, to_hex};
use kpf_protocol::network::{p2pk_address, p2sh_address, Network};
use kpf_protocol::oracle::feed_hash_of;
use kpf_protocol::oracle_build::{OLive, OObj};
use kpf_protocol::payoff::q;
use kpf_protocol::state::{BPS, KIND_CLOSE, KIND_LIQ, KIND_TRIM, LONG, SHORT};
use serde_json::{json, Value};

use crate::args::*;
use crate::cmds::{connect, e, int, int_or, network, price, price_or, side, R};
use crate::files::*;
use crate::keys;
use crate::node::{Node, WsTransport};
use crate::ocmds::{finish, funding, hex32, live_of, load, now, only, rate};

const DAA_PER_SECOND: f64 = 10.0;

/// What `legacy c-watch`'s error starts with when something needs an action now (exit code 3).
pub const ACT_NOW: &str = "ACT NOW";

/// A span of DAA as time, for other modules.
pub(crate) fn secs_of(daa: i64) -> String {
    secs(daa)
}

fn secs(daa: i64) -> String {
    let s = daa as f64 / DAA_PER_SECOND;
    if s.abs() >= 7200.0 {
        format!("{:.1} h", s / 3600.0)
    } else if s.abs() >= 120.0 {
        format!("{:.1} min", s / 60.0)
    } else {
        format!("{s:.1} s")
    }
}

type N = Option<Node<WsTransport>>;

fn cload(a: &Args, flag: &str, node: &mut N, net: Network) -> R<(ObjFile, CObj)> {
    match load(a, flag, node, net)? {
        (f, OObj::C(c)) => Ok((f, c)),
        (_, o) => Err(format!("--{flag} is a {}, not an object of the committee family", o.kind())),
    }
}

macro_rules! loader {
    ($name:ident, $variant:ident, $ty:ty, $what:literal) => {
        pub(crate) fn $name(a: &Args, flag: &str, node: &mut N, net: Network) -> R<OLive<$ty>> {
            match cload(a, flag, node, net)? {
                (f, CObj::$variant(x)) => live_of(&f, x),
                (_, o) => Err(format!("--{flag} is a {}, not a {}", o.kind(), $what)),
            }
        }
    };
}
loader!(committee_of, Committee, Committee, "committee");
loader!(epoch_table_of, EpochTable, EpochTable, "epoch-table");
loader!(exit_of, Exit, Exit, "exit");
loader!(order_of, Order, COpen, "committee order");
loader!(pair_of, Pair, CPair, "committee pair");
loader!(pending_of, Pending, CPending, "committee pending part");
loader!(charge_of, Charge, Charge, "charge");
loader!(cross_of, Cross, Cross, "cross account");
loader!(xpending_of, PendingX, XPending, "cross pending claim");
loader!(day_table_of, DayTable, DayTable, "day table");
loader!(seal_of, Seal, Seal, "charge's seal");

/// The seal `s` of a charge as it stands at the node under the committee's id `committee`, where it does.
pub(crate) fn seal_standing<T: crate::node::Transport>(n: &mut Node<T>, committee: &[u8; 32], s: Seal, net: Network) -> R<Option<OLive<Seal>>> {
    let at = p2sh_address(&CObj::Seal(s).redeem(), net);
    Ok(n.utxos(&[at])?.into_iter().find(|u| u.covenant_id.map(|h| h.as_bytes()) == Some(*committee)).map(|u| OLive { s, value: u.amount, id: u.covenant_id, op: u.op, daa: u.daa }))
}

/// The seal of the charge `cid` of `stake` (docs/DESIGN-PQ.md 3.7): `--seal FILE`, or found at the node, at the address
/// the charge and the stake give. A charge with no seal under the committee's id is none of the committee's.
fn seal_for(a: &Args, stake: &Staked, cid: [u8; 32], committee: &[u8; 32], node: &mut N, net: Network) -> R<OLive<Seal>> {
    let s = stake.seal(cid).ok_or("a committee whose charges have no seal")?;
    if a.has("seal") {
        let x = seal_of(a, "seal", node, net)?;
        if x.s != s || x.id.map(|h| h.as_bytes()) != Some(*committee) {
            return Err("REFUSED: --seal is not the seal of this charge of this stake under the committee's id: the committee wrote no such charge against it".into());
        }
        return Ok(x);
    }
    let n = node.as_mut().ok_or("the charge's seal is found at the node (--node URL), or give its file (--seal FILE, `...-charge-seal.json`, written beside the charge)")?;
    seal_standing(n, committee, s, net)?.ok_or_else(|| "REFUSED: no seal of this charge and this stake stands under the committee's id: the committee wrote no such charge against it (another stake of the key: give --member I, or its exit, --exit E.json), or it is settled".into())
}

/// What a settled charge of the struck family did, in words.
pub(crate) fn ended_said(out: &Ended, ch: &OLive<Charge>) -> String {
    match out {
        Ended::Struck { stake, taken, exit, record } => format!(
            "the price was refuted. Of the stake of {} KAS {} KAS are taken (a verdict takes no more than its NO side had at risk, {} KAS, and never the last KAS): {} KAS of the record's coin and {} KAS of the slash to the charge's author with its bond, {} KAS burned. The membership is over; {} KAS stay in its exit, which can still be charged until DAA {}. The committee's record is written: the market {}, from DAA {} to DAA {}; every frozen statement of a position with a leg of that market whose time lies there is voided by it (`statement void-struck --record FILE`, or the loop's job void)",
            fmt_kas(*stake as i128),
            fmt_kas(taken.taken as i128),
            fmt_kas(ch.s.clock as i128),
            fmt_kas(taken.back as i128),
            fmt_kas(taken.reward as i128),
            fmt_kas(taken.burned as i128),
            fmt_kas(exit.amount as i128),
            exit.release,
            &to_hex(&record.market)[..16],
            record.first,
            record.end
        ),
        Ended::Cleared { bond_to_key: true } => format!("the signed price was upheld: the charge leaves the stake as it was, and its bond {} KAS and the seal's coin go to the charged key", fmt_kas(ch.value as i128)),
        Ended::Cleared { bond_to_key: false } => format!("the charge lapsed: it leaves the stake as it was, and its bond {} KAS and the seal's coin are burned", fmt_kas(ch.value as i128)),
    }
}

// ---------------------------------------------------------------- the committee

fn params_json(p: &CommitteeParams) -> Value {
    let j = &p.charge.judge;
    json!({
        "epochDaa": p.epoch, "exitDaa": p.exit, "minMemberStake": p.min_member_stake, "quorumBps": p.quorum_bps, "spreadBps": p.spread_bps, "minTotal": p.min_total, "epochTables": p.epoch_tables, "epochTableValue": p.epoch_table_value,
        "chargeBond": p.charge.bond, "chargeDaa": p.charge.daa, "days": p.charge.days, "struck": p.charge.struck,
        "judge": { "id": to_hex(&j.id), "muBps": j.p.mu_bps, "ageDaa": j.p.age, "unbondDaa": j.p.unbond, "roundDaa": j.p.round, "burnBps": j.p.burn_bps, "minStake": j.p.min_stake },
    })
}

fn params_from(v: &Value) -> R<CommitteeParams> {
    let g = |k: &str| v.get(k).and_then(Value::as_i64).ok_or(format!("committee parameters: no `{k}`"));
    let jv = v.get("judge").ok_or("committee parameters: no `judge`")?;
    let j = |k: &str| jv.get(k).and_then(Value::as_i64).ok_or(format!("committee parameters: no `judge.{k}`"));
    let judge = kpf_protocol::judge::JudgeMarket {
        id: hex32(jv.get("id").and_then(Value::as_str).ok_or("committee parameters: no `judge.id`")?)?,
        p: kpf_protocol::judge::JudgeParams { mu_bps: j("muBps")?, age: j("ageDaa")?, unbond: j("unbondDaa")?, round: j("roundDaa")?, burn_bps: j("burnBps")?, min_stake: j("minStake")? },
    };
    Ok(CommitteeParams {
        epoch: g("epochDaa")?,
        exit: g("exitDaa")?,
        min_member_stake: g("minMemberStake")?,
        quorum_bps: g("quorumBps")?,
        spread_bps: g("spreadBps")?,
        min_total: g("minTotal")?,
        epoch_tables: g("epochTables")?,
        epoch_table_value: g("epochTableValue")?,
        charge: ChargeParams { judge, bond: g("chargeBond")?, daa: g("chargeDaa")?, days: v.get("days").and_then(Value::as_bool).unwrap_or(false), struck: v.get("struck").and_then(Value::as_bool).unwrap_or(false) },
    })
}

/// The facts a wallet recomputes a committee id from: the genesis outpoint that authorized it, the output index and value
/// of the empty committee, its parameters and first epoch.
#[derive(Clone, Debug)]
pub(crate) struct Genesis {
    auth: TransactionOutpoint,
    index: u32,
    value: u64,
    p: CommitteeParams,
    from: i64,
}

impl Genesis {
    fn id(&self) -> Hash {
        committee_id_of(&self.auth, self.index, self.value, &Committee::empty(self.p, self.from))
    }
    fn to_json(&self) -> Value {
        json!({ "format": "kpf-committee/1", "committeeId": to_hex(&self.id().as_bytes()), "genesis": { "authorizedBy": outpoint_json(&self.auth), "index": self.index, "value": self.value, "from": self.from }, "params": params_json(&self.p) })
    }
    fn from_json(v: &Value) -> R<Genesis> {
        let v = v.get("committee").unwrap_or(v);
        let g = v.get("genesis").ok_or("no `genesis` (the facts the committee id is recomputed from)")?;
        let n = |k: &str| g.get(k).and_then(Value::as_i64).ok_or(format!("committee genesis: no `{k}`"));
        let gen = Genesis { auth: outpoint_from(g.get("authorizedBy").ok_or("committee genesis: no `authorizedBy`")?)?, index: n("index")? as u32, value: n("value")? as u64, p: params_from(v.get("params").ok_or("no committee `params`")?)?, from: n("from")? };
        if let Some(id) = v.get("committeeId").and_then(Value::as_str) {
            if hex32(id)? != gen.id().as_bytes() {
                return Err("the committee id is not the id of an empty committee with this genesis and these parameters: REFUSED (a committee that did not begin empty can hold forged epoch tables)".into());
            }
        }
        Ok(gen)
    }
}

fn committee_words(p: &CommitteeParams) -> String {
    let mut words = committee_words_plain(p);
    let c = &p.charge;
    words.push_str(&format!("\ncharges: a bond of {} KAS, {} DAA ({}) to contest; judged by stakes of at least {} KAS aged {} DAA under the judge block {}, in rounds of {} DAA", fmt_kas(c.bond as i128), c.daa, secs(c.daa), fmt_kas(c.judge.p.min_stake as i128), c.judge.p.age, &to_hex(&c.judge.id)[..16], c.judge.p.round));
    for w in charge_warnings(p) {
        words.push_str(&format!("\nWARNING: {w}"));
    }
    words
}

fn committee_words_plain(p: &CommitteeParams) -> String {
    format!(
        "epochs of {} DAA ({}), a member's stake is released {} DAA ({}) after its last epoch, a member needs at least {} KAS, a price needs {} % of the weight to have signed within {} % of it, no epoch table below {} KAS of total stake, {} epoch tables an epoch of {} KAS each",
        p.epoch,
        secs(p.epoch),
        p.exit,
        secs(p.exit),
        fmt_kas(p.min_member_stake as i128),
        p.quorum_bps as f64 / 100.0,
        p.spread_bps as f64 / 100.0,
        fmt_kas(p.min_total as i128),
        p.epoch_tables,
        fmt_kas(p.epoch_table_value as i128)
    )
}

/// `committee create`: a new, empty committee. Writes the committee's object file and `committee.json` (its id and the genesis
/// facts a wallet recomputes the id from).
pub fn committee_create_cmd(a: &Args) -> R<()> {
    only(a, &["epoch-daa", "unbonding-daa", "min-member-stake", "quorum-bps", "spread-bps", "min-total", "epoch-tables", "epoch-table-value", "from", "out", "charge-bond", "charge-daa", "judge-id", "judge-mu-bps", "judge-age-daa", "judge-unbond-daa", "judge-round-daa", "judge-burn-bps", "judge-min-stake", "days", "struck"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let d = CommitteeParams::testnet();
    let amt = |name: &str, dv: i64| -> R<i64> { if a.has(name) { kas(a.need(name)?) } else { Ok(dv) } };
    // (`--days`: the committee that writes day tables, docs/DESIGN-OPTIONS.md 2.8; its exit is thirty days and two
    // epochs by default, the least at which its rolls write them.)
    // (`--struck`: the committee whose every refuted charge writes the committee's record of the price, which voids a
    // frozen statement of its markets: docs/DESIGN-PQ.md 3.7. It writes day tables too.)
    let struck = a.has("struck");
    let days = a.has("days") || struck;
    let epoch = int_or(a, "epoch-daa", d.epoch)?;
    let p = CommitteeParams {
        epoch,
        exit: int_or(a, "unbonding-daa", if days { kpf_protocol::options::exit_daa(epoch) } else { d.exit })?,
        min_member_stake: amt("min-member-stake", d.min_member_stake)?,
        quorum_bps: int_or(a, "quorum-bps", d.quorum_bps)?,
        spread_bps: int_or(a, "spread-bps", d.spread_bps)?,
        min_total: amt("min-total", d.min_total)?,
        epoch_tables: int_or(a, "epoch-tables", d.epoch_tables)?,
        epoch_table_value: amt("epoch-table-value", d.epoch_table_value)?,
        charge: ChargeParams {
            judge: kpf_protocol::judge::JudgeMarket {
                id: if a.has("judge-id") { hex32(a.need("judge-id")?)? } else { d.charge.judge.id },
                p: kpf_protocol::judge::JudgeParams {
                    mu_bps: int_or(a, "judge-mu-bps", d.charge.judge.p.mu_bps)?,
                    age: int_or(a, "judge-age-daa", d.charge.judge.p.age)?,
                    unbond: int_or(a, "judge-unbond-daa", d.charge.judge.p.unbond)?,
                    round: int_or(a, "judge-round-daa", d.charge.judge.p.round)?,
                    burn_bps: int_or(a, "judge-burn-bps", d.charge.judge.p.burn_bps)?,
                    min_stake: amt("judge-min-stake", d.charge.judge.p.min_stake)?,
                },
            },
            bond: amt("charge-bond", d.charge.bond)?,
            daa: int_or(a, "charge-daa", d.charge.daa)?,
            days,
            struck,
        },
    };
    p.check().map_err(|x| format!("the parameters fail the contract's bounds: {x}"))?;
    if days && !p.writes_days() {
        return Err(format!("REFUSED: --days with --unbonding-daa {}: a committee writes day tables only where a stake stays chargeable as long as a day table lives, thirty days and two epochs after its last epoch ({} DAA at epochs of {}); its rolls would write none (docs/DESIGN-OPTIONS.md 2.8, 5)", p.exit, kpf_protocol::options::exit_daa(p.epoch), p.epoch));
    }
    // (The founder's bound on the epoch, docs/RESEARCH-COMMITTEE-ONCHAIN.md 10.5: a time's last answer, max delay + P +
    // max(P, P_PRICE) after it, 2,500 DAA at the tool's terms, comes within one epoch, so that a roll one epoch back still
    // serves it.)
    if p.epoch < crate::entrance::EPOCH_LEAST {
        return Err(format!("REFUSED: an epoch of {} DAA is below {} DAA: a time's last answer comes {} DAA after it at the tool's terms (a max delay of 100, a dispute period of 600 and a disputed point's lapse at P_PRICE, {}), and a roll that reaches one epoch back serves it only where that is within one epoch", p.epoch, crate::entrance::EPOCH_LEAST, crate::entrance::EPOCH_LEAST, kpf_protocol::thin::P_PRICE));
    }
    p.charge.judge.p.check().map_err(|x| format!("the judge block fails the judge's bounds ({x}): no stake could judge this committee's charges"))?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    // The first epoch starts at the present, rounded down to a whole epoch: epochs are fixed by arithmetic.
    let present = if !a.has("from") || a.has("daa") || node.is_some() { Some(now(a, &mut node)? as i64) } else { None };
    let from = if a.has("from") { int(a, "from")? } else { (present.unwrap_or(0) / p.epoch) * p.epoch };
    let (b, _) = create_committee(p, from, &fu, &fk, rate(a)?).map_err(e)?;
    let index = b.created.first().map(|c| c.0 as u32).ok_or("no committee output")?;
    let gen = Genesis { auth: b.tx.inputs[0].previous_outpoint, index, value: b.tx.outputs[index as usize].value, p, from };
    let out = PathBuf::from(a.get("out").unwrap_or("kpf-out/committee.json"));
    write_json(&out, &gen.to_json())?;
    println!("committee id   {}", to_hex(&gen.id().as_bytes()));
    println!("written     {} (the genesis facts: give this file to `market create` and to anyone who must check the committee)", out.display());
    println!("{}", committee_words(&p));
    println!("first epoch from DAA {from}; {}", first_roll_said(from, p.epoch, p.min_total, present, true));
    finish(a, "committee create: a new, empty committee", &b, &keys, net, &mut node)
}

/// Decision 263 of docs/DESIGN-STAKE-CAP.md (live run 60, finding 9): when a committee whose epoch began at `from`
/// (`--from`, or its last roll's) can be rolled, in words: a roll takes the epoch to a later one (`roll_steps`, and the
/// script's roll by m of 1 or more), so the first epoch table is had once the epoch that holds `from` has ended, from
/// DAA `from + epoch`, and members hold `min_total`. At `present` (where known) a committee whose first roll waits is
/// told, `creating` it, how to have it at once: `--from` an epoch earlier (no script changed).
pub(crate) fn first_roll_said(from: i64, epoch: i64, min_total: i64, present: Option<i64>, creating: bool) -> String {
    let at = from + epoch;
    let when = match present {
        Some(t) if t >= at => "possible now".to_string(),
        Some(t) => format!("possible from DAA {at}, in {} DAA ({})", at - t, secs(at - t)),
        None => format!("possible from DAA {at}"),
    };
    let hint = match present {
        Some(t) if t < at && creating => format!(". For a first roll as soon as members join, `--from {}` (an epoch earlier: its first roll takes the epoch to {}, the present one's start; no script changed, decision 263 of docs/DESIGN-STAKE-CAP.md)", from - epoch, from),
        _ => String::new(),
    };
    format!("the first roll, and with it the first epoch table, is {when} (a roll takes the epoch to a later one), once members hold {} KAS and someone runs `committee roll`: nobody can sign a price before it{hint}", fmt_kas(min_total as i128))
}

/// `committee check`: the wallet's check of a committee file (and, with `--committee-utxo`, of the committee's live object).
pub fn committee_check_cmd(a: &Args) -> R<()> {
    a.only(&["committee", "object", "node", "json"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let gen = Genesis::from_json(&read_json(a.need("committee")?)?)?;
    gen.p.check().map_err(|x| format!("REFUSED: the committee's parameters fail the contract's bounds: {x}"))?;
    println!("committee id   {}", to_hex(&gen.id().as_bytes()));
    println!("OK: the id is that of one empty committee with these parameters, authorized by {}:{} (so every epoch table of the id descends from an empty committee)", gen.auth.transaction_id, gen.auth.index);
    println!("{}", committee_words(&gen.p));
    if a.has("object") {
        let r = committee_of(a, "object", &mut node, net)?;
        if r.id != Some(gen.id()) {
            return Err("REFUSED: the committee object does not carry this committee id".into());
        }
        if r.s.p != gen.p {
            return Err("REFUSED: the committee object's parameters differ from the genesis'".into());
        }
        show_committee(&r, None);
    }
    Ok(())
}

fn show_committee(r: &OLive<Committee>, t: Option<i64>) {
    let total = r.s.total();
    println!("epoch from DAA {} to {}; total stake {} KAS (a price needs {} KAS of it); committee value {} KAS", r.s.from, r.s.from + r.s.p.epoch, fmt_kas(total as i128), fmt_kas(r.s.p.quorum_of(total) as i128), fmt_kas(r.value as i128));
    for (i, s) in r.s.members.iter().enumerate() {
        let bid = match r.s.least_bid(i) {
            Some(b) => format!("least bid {} KAS", fmt_kas(b as i128)),
            None => "cannot be outbid now (a member is empty, or another is lighter)".into(),
        };
        if s.taken() {
            println!("  member {i:>2}  {} KAS ({:.2} %)  key {}  {bid}", fmt_kas(s.weight as i128), 100.0 * s.weight as f64 / total.max(1) as f64, to_hex(&s.key));
            if r.s.p.struck() {
                let t = r.s.terms(i);
                println!("             joined with {} KAS (what a contest of a charge of it brings at the least; topped up to twice that at the most); its signature counts from DAA {}; {} charge(s) open", fmt_kas(t.base as i128), t.first, t.open);
            }
        } else {
            println!("  member {i:>2}  empty  {bid}");
        }
    }
    // (Decision 263 of docs/DESIGN-STAKE-CAP.md, live run 60, finding 9: a committee never rolled has no epoch table
    // until the epoch that holds its `from` ends; said, with the DAA of its first roll.)
    if r.s.last == [0; 32] {
        println!("never rolled: {}", first_roll_said(r.s.from, r.s.p.epoch, r.s.p.min_total, t, false));
    }
    if let Some(t) = t {
        match r.s.roll_steps(t) {
            Some(m) => println!("the epoch has ended: `committee roll` moves it by {m} to DAA {} (no epoch table covers the present until then)", r.s.from + m * r.s.p.epoch),
            None => println!("the epoch ends in {} DAA ({}): the next roll is possible from DAA {}", r.s.from + r.s.p.epoch - t, secs(r.s.from + r.s.p.epoch - t), r.s.from + r.s.p.epoch),
        }
    } else {
        println!("a roll is possible from DAA {} (the end of the epoch that began at {})", r.s.from + r.s.p.epoch, r.s.from);
    }
}

/// `committee show`: the member table, each member's share and what it takes to outbid it.
pub fn committee_show_cmd(a: &Args) -> R<()> {
    a.only(&["committee", "node", "daa", "seen"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let r = committee_of(a, "committee", &mut node, net)?;
    let t = if a.has("daa") || node.is_some() { Some(now(a, &mut node)? as i64) } else { None };
    println!("committee {}", r.id.map(|h| h.to_string()).unwrap_or_default());
    println!("{}", committee_words(&r.s.p));
    show_committee(&r, t);
    // (Item 7 of docs/RESEARCH-COMMITTEE-ONCHAIN.md 7.2: who posted for the disputed prices of the last day, as the loops'
    // folders `--seen DIR` read them from the chain.)
    let seen = a.all("seen");
    if !seen.is_empty() {
        let t = t.ok_or("--seen: give --daa N or --node URL (the last day is counted back from the present)")?;
        let members: Vec<(usize, [u8; 32])> = r.s.members.iter().enumerate().filter(|(_, m)| m.taken()).map(|(i, m)| (i, m.key)).collect();
        crate::posts::silence_said(&members, &r.id.map(|h| h.as_bytes()).unwrap_or([0; 32]), &seen, t.max(0) as u64);
        println!("a member silent at a disputed price is not charged (a charge for silence drains a member that was offline); it is paid from the fee pool by weight as the others are");
    }
    Ok(())
}

/// Review C2 (C2-F5): who puts KAS into a committee checks first that it began empty (`--genesis COMMITTEE.json`, the facts
/// its id is recomputed from) and that its value covers its table. `--unchecked` skips the genesis facts, never the
/// backing.
fn checked_committee(a: &Args, r: &OLive<Committee>) -> R<()> {
    if !r.s.backed(r.value as i64) {
        return Err(format!("REFUSED: the committee holds {} KAS and its members claim {} KAS: it did not begin empty, and stake put into it would pay a forged member's unbonding stake", fmt_kas(r.value as i128), fmt_kas(r.s.total() as i128)));
    }
    match a.get("genesis") {
        Some(g) => {
            let gen = Genesis::from_json(&read_json(g)?)?;
            if r.id != Some(gen.id()) || r.s.p != gen.p {
                return Err("REFUSED: the committee object is not the committee of these genesis facts (another id, or other parameters)".into());
            }
            for w in charge_warnings(&gen.p) {
                println!("WARNING: {w}");
            }
            Ok(())
        }
        None if a.has("unchecked") => {
            println!("WARNING: --unchecked: nothing shows that this committee began empty");
            Ok(())
        }
        None => Err("give --genesis COMMITTEE.json (the genesis facts `committee create` wrote: they show the committee began empty), or --unchecked".into()),
    }
}

/// `member join`: take member `--member` for `--owner` (default the funder) with `--amount` KAS of stake.
pub fn committee_join_cmd(a: &Args) -> R<()> {
    only(a, &["committee", "member", "amount", "owner", "genesis", "unchecked"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let r = committee_of(a, "committee", &mut node, net)?;
    checked_committee(a, &r)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let i = int(a, "member")? as usize;
    let key = match a.get("owner") {
        Some(o) => keys::party(o, net)?,
        None => fk,
    };
    let amount = kas(a.need("amount")?)?;
    if i < MEMBERS {
        match r.s.least_bid(i) {
            Some(b) if amount < b => return Err(format!("REFUSED: member {i} needs at least {} KAS", fmt_kas(b as i128))),
            None => return Err(format!("REFUSED: member {i} cannot be taken now: a member is outbid only when no member is empty and none is lighter (see `committee show`)")),
            _ => {}
        }
    }
    let (b, _, exit) = join(&r, i, key, amount, &fu, &fk, rate(a)?).map_err(e)?;
    if let Some(x) = exit {
        println!("member {i} is outbid: its holder's {} KAS become an unbonding stake released at DAA {}", fmt_kas(x.amount as i128), x.release);
    }
    println!("the member signs from the next `committee roll` (the epoch tables of the current epoch keep the old table); its key is {}", to_hex(&key));
    if r.s.p.struck() {
        println!("it can be charged for signed prices from DAA {} on; a contest of a charge of it brings at least these {} KAS, and a refuted one ends the membership and burns all but 1 KAS of what it takes (docs/DESIGN-PQ.md 3.7). The join binds the landing of the committee's output, DAA {}: where a reorganization of the chain moved it, send it again", r.s.first_of_join(), fmt_kas(amount as i128), r.daa);
    }
    finish(a, "member join", &b, &keys, net, &mut node)
}

/// `member top-up`: add `--amount` KAS to a taken member.
pub fn committee_topup_cmd(a: &Args) -> R<()> {
    only(a, &["committee", "member", "amount", "genesis", "unchecked"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let r = committee_of(a, "committee", &mut node, net)?;
    checked_committee(a, &r)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, _) = top_up(&r, int(a, "member")? as usize, kas(a.need("amount")?)?, &fu, &fk, rate(a)?).map_err(e)?;
    finish(a, "member top-up", &b, &keys, net, &mut node)
}

/// `member leave`: the member's key (`--key`) leaves; its stake becomes an unbonding stake.
pub fn committee_leave_cmd(a: &Args) -> R<()> {
    only(a, &["committee", "member"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let r = committee_of(a, "committee", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, _, x) = leave(&r, int(a, "member")? as usize, &fu, &fk, rate(a)?).map_err(e)?;
    if r.s.p.struck() {
        println!("until then it can be charged for every price it signed of a time before DAA {}", x.until + 1);
    }
    println!("the member can still sign until its epoch ends at DAA {}; its {} KAS are released at DAA {} (`member withdraw`)", r.s.from + r.s.p.epoch, fmt_kas(x.amount as i128), x.release);
    finish(a, "member leave", &b, &keys, net, &mut node)
}

/// `committee roll`: start the epoch that holds the present (or `--steps M` epochs on) and write its epoch tables.
pub fn committee_roll_cmd(a: &Args) -> R<()> {
    only(a, &["committee", "steps", "wait"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let r = committee_of(a, "committee", &mut node, net)?;
    // `--wait`: an unattended roller. The epoch's end is arithmetic, so the node is asked once now and once after
    // each sleep (two or three times an epoch); `while :; do kpf committee roll --committee "$(ls -t out/*-committee.json | head -1)" --wait --submit ... || sleep 30; done`
    // keeps a committee in epoch tables.
    if a.has("wait") && !a.has("steps") {
        if node.is_none() {
            return Err("--wait needs --node".into());
        }
        // Live run 6: the DAA score does not advance by exactly ten a second (the first sleep ended 16 DAA early and
        // the roll was refused), so the score is read again after every sleep, never sooner than five seconds later.
        let end = r.s.from + r.s.p.epoch;
        loop {
            let t = now(a, &mut node)? as i64;
            if t >= end {
                break;
            }
            let secs = ((end - t) as u64 / 10 + 1).max(5);
            println!("waiting {secs} s for the epoch to end at DAA {end}");
            std::thread::sleep(std::time::Duration::from_secs(secs));
        }
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let m = if a.has("steps") {
        let m = int(a, "steps")?;
        if a.has("daa") || node.is_some() {
            let t = now(a, &mut node)? as i64;
            let nf = r.s.from + m * r.s.p.epoch;
            if nf > t {
                return Err(format!("REFUSED: --steps {m} is the epoch from DAA {nf}, which has not begun (now {t})"));
            }
            if nf + r.s.p.epoch <= t {
                println!("WARNING: --steps {m} is the epoch [{nf}, {}), which is over (now {t}): its epoch tables serve no signed price of the present", nf + r.s.p.epoch);
            }
        }
        m
    } else {
        let t = now(a, &mut node)? as i64;
        r.s.roll_steps(t).ok_or(format!("the epoch has not ended: it runs to DAA {} (now {t}); nothing to roll", r.s.from + r.s.p.epoch))?
    };
    let (b, r2, tk, days) = roll_days(&r, m, &fu, &fk, rate(a)?).map_err(e)?;
    // (The tables serve the new epoch and the one before it: docs/RESEARCH-COMMITTEE-ONCHAIN.md, section 10.)
    println!("epoch [{}, {}) with {} epoch tables, which serve signed prices [{}, {}); total stake {} KAS, a price needs {} KAS of it", r2.from, r2.from + r2.p.epoch, r2.p.epoch_tables, tk.from, tk.until, fmt_kas(tk.total as i128), fmt_kas(tk.quorum() as i128));
    // (The committee that writes day tables: docs/DESIGN-OPTIONS.md 2.8, 2.)
    for d in &days {
        println!("a day table of DAA {}: it serves that time alone until DAA {} (its retire pays the roller), and every attest of it writes a day note (`day write`)", d.day, d.retire_from());
    }
    if r.s.p.days() && days.is_empty() {
        println!("no hour of the day falls in this roll's days' window: no day table");
    }
    finish(a, "committee roll", &b, &keys, net, &mut node)
}

/// The day tables at the node that could serve `d` for `committee`: one of each table known (`tables`, of any epoch of
/// the same members), at its roller's key, found by its address under the committee's id. A roll writes its day tables
/// with its epoch tables' members and payee. The payee is any of the rollers the tables known name, or any member's key
/// (a member's loop rolls with its own: live run 46, where the members took turns and the loop had read none of their
/// rolls); the addresses are listed together, one listing where none stands.
pub(crate) fn day_table_found<T: crate::node::Transport>(n: &mut Node<T>, tables: &[OLive<EpochTable>], committee: &[u8; 32], d: i64, net: Network) -> R<Option<OLive<DayTable>>> {
    let ours: Vec<&OLive<EpochTable>> = tables.iter().filter(|t| t.id.map(|h| h.as_bytes()) == Some(*committee)).collect();
    let more: Vec<[u8; 32]> = ours.iter().map(|t| t.s.pay).collect();
    let mut tried: Vec<DayTable> = vec![];
    for t in &ours {
        for pay in crate::posts::pays_for(&t.s.members, t.s.pay, &more) {
            let x = DayTable { members: t.s.members, total: t.s.total, day: d, pay, quorum_bps: t.s.quorum_bps, spread_bps: t.s.spread_bps };
            if !tried.contains(&x) {
                tried.push(x);
            }
        }
    }
    let addrs: Vec<String> = tried.iter().map(|x| p2sh_address(&CObj::DayTable(*x).redeem(), net)).collect();
    let hits: Vec<_> = n.utxos(&addrs)?.into_iter().filter(|u| u.covenant_id.map(|c| c.as_bytes()) == Some(*committee)).collect();
    if hits.is_empty() {
        return Ok(None);
    }
    for (x, at) in tried.iter().zip(&addrs) {
        let spk = CObj::DayTable(*x).spk();
        if !hits.iter().any(|u| u.spk.as_ref().is_none_or(|s| *s == spk)) {
            continue;
        }
        let busy = n.waiting_spends(std::slice::from_ref(at)).unwrap_or_default();
        let mut list: Vec<_> = n.utxos(std::slice::from_ref(at))?.into_iter().filter(|u| u.covenant_id.map(|c| c.as_bytes()) == Some(*committee)).collect();
        list.sort_by_key(|u| busy.contains(&format!("{}:{}", u.op.transaction_id, u.op.index)));
        if let Some(u) = list.first() {
            return Ok(Some(OLive { s: *x, value: u.amount, id: u.covenant_id, op: u.op, daa: u.daa }));
        }
    }
    Ok(None)
}

/// The most writings of one day table `day_notes_found` reads back: one a market of its hour, and more.
const DAY_NOTES_BACK: usize = 24;

/// What the chain holds of the day notes of a market at a day (`day_notes_found`).
pub(crate) struct DayNotesFound {
    /// The notes of the market, each at the output it stands at under the committee's id.
    pub notes: Vec<OLive<DayNote>>,
    /// Why none is found, or why the reading stopped before the day table's first writing: said where it did.
    pub said: Option<String>,
    /// The writings of the day table read back, of any market's note.
    pub writings: usize,
    /// Every writing of the day table was read back, to the table its roll wrote: no note of the market is missed.
    pub whole: bool,
}

/// The day notes of `market` at `d` of `committee` on chain (docs/DESIGN-OPTIONS.md 2.8, 3; the loop's, live run 44):
/// the day table of `d` found at the node by the epoch tables known (`day_table_found`). A roll writes its day tables
/// after the committee and its epoch tables, so a day table standing at the first output of a transaction was written
/// again there by an attest, which wrote a note beside it; each attest spent the table as the one before it wrote it.
/// The writings are read back along those spends, the newest by the DAA score the node lists it with, each earlier one
/// by the landing the input that spent it shows (`posts::tx_at`; what the node no longer keeps is not read),
/// `DAY_NOTES_BACK` at the most; each note's fields rebuilt from its attest and held to its script
/// (`committee_build::day_notes_written`: of every attest the transaction runs, the one that wrote the table where it stands), those of `market` kept, and each found where it stands now at its address
/// under the committee's id (`day_note_standing`: every answer that reads a note writes it again). A note's writing
/// that waits at the node writes none yet. Nothing is written or spent here.
#[allow(clippy::too_many_arguments)]
pub(crate) fn day_notes_found<T: crate::node::Transport>(n: &mut Node<T>, tables: &[OLive<EpochTable>], committee: &[u8; 32], market: &[u8; 32], d: i64, net: Network) -> R<DayNotesFound> {
    let none = |said: String| Ok(DayNotesFound { notes: vec![], said: Some(said), writings: 0, whole: false });
    if !tables.iter().any(|t| t.id.map(|h| h.as_bytes()) == Some(*committee)) {
        return none(format!("the loop holds no epoch table of the committee {} (--epoch-table FILE, or --committee FILE followed on chain): a day table is found by the members and the roller of a table", &to_hex(committee)[..16]));
    }
    let Some(table) = day_table_found(n, tables, committee, d, net)? else {
        return none(format!("no day table of DAA {d} stands at the node for the members and the roller of the epoch tables known: no roll wrote it (the committee was not rolled in that time's epoch, or by other members or another roller than the tables known), or it was retired"));
    };
    let mut at = table.op;
    let mut landing = Some(table.daa);
    let mut notes: Vec<DayNote> = vec![];
    let mut said = None;
    let mut whole = false;
    let mut writings = 0;
    // (The table is written again at the place of its input, whatever that is: a writing behind another operation of its
    // transaction leaves it at another output than the first, where a roll might have written it. So each transaction is
    // read, and the walk ends at one that is no writing of the table: its roll. The pattern of review A24D-2.)
    for k in 0..DAY_NOTES_BACK {
        let id = at.transaction_id.to_string();
        let got = match landing {
            Some(at) => crate::posts::tx_at(n, &id, at)?,
            None => None,
        };
        let Some((tx, _, landed)) = got else {
            // (Not at the first output, and not given: a roll's, older than the node keeps.)
            if at.index != 0 {
                whole = k > 0;
                break;
            }
            said = Some(if k == 0 {
                format!("the newest writing {} of a note of DAA {d} is not read at the chain block of its DAA score {}", &id[..16], table.daa)
            } else {
                format!("the writing {} of a note of DAA {d}, an earlier one on the same day table, is not given by the node at its landing (older than it keeps): a note it wrote is not found here", &id[..16])
            });
            break;
        };
        let Some(wr) = day_notes_written(&tx).into_iter().find(|wr| wr.table == table.s && wr.note.committee == *committee && wr.at == at.index as usize) else {
            if at.index != 0 {
                whole = true;
                break;
            }
            said = Some(format!("the transaction {} that wrote the day table of DAA {d} at its first output is not read as a note's writing", &id[..16]));
            break;
        };
        if wr.note.market == *market && !notes.contains(&wr.note) {
            notes.push(wr.note);
        }
        writings += 1;
        at = wr.spent;
        landing = tx.inputs.iter().position(|i| i.previous_outpoint == wr.spent).and_then(|j| landed.get(j).copied().flatten());
        if k + 1 == DAY_NOTES_BACK {
            said = Some(format!("the day table of DAA {d} was written again by more than {DAY_NOTES_BACK} notes: the earlier ones are not read"));
        }
    }
    let mut out = vec![];
    for note in notes {
        match day_note_standing(n, &note, net)? {
            Some(l) => out.push(l),
            None => said = Some(format!("a note of DAA {d} was written (its price {} KAS) and stands at no output under the committee's id at the node", fmt_kas(note.price as i128))),
        }
    }
    if writings == 0 && said.is_none() {
        said = Some(format!("the day table of DAA {d} stands where its roll wrote it: no note of its day is written yet (the members' posts of the day reach no quorum yet, or nobody wrote it)"));
    }
    if out.is_empty() && said.is_none() {
        said = Some(format!("the notes of DAA {d} read back are of other markets of its hour"));
    }
    Ok(DayNotesFound { notes: out, said, writings, whole })
}

/// The output the day note `note` stands at under its committee's id at the node, one no waiting transaction spends
/// first where there is one: every answer that reads a note spends it and writes it again, so its output moves. `None`:
/// none stands.
pub(crate) fn day_note_standing<T: crate::node::Transport>(n: &mut Node<T>, note: &DayNote, net: Network) -> R<Option<OLive<DayNote>>> {
    let at = p2sh_address(&CObj::DayNote(*note).redeem(), net);
    let busy = n.waiting_spends(std::slice::from_ref(&at)).unwrap_or_default();
    let mut list: Vec<_> = n.utxos(std::slice::from_ref(&at))?.into_iter().filter(|u| u.covenant_id.map(|c| c.as_bytes()) == Some(note.committee)).collect();
    list.sort_by_key(|u| busy.contains(&format!("{}:{}", u.op.transaction_id, u.op.index)));
    Ok(list.first().map(|u| OLive { s: *note, value: u.amount, id: u.covenant_id, op: u.op, daa: u.daa }))
}

/// Where a day note of these fields stands at the node for a transaction that spends it (docs/DESIGN-OPTIONS.md
/// decision 69): every reading of it writes it again, at the same address under the same id.
pub(crate) enum NoteAt {
    /// An output of it that no waiting transaction spends: its newest writing.
    Free(OLive<DayNote>),
    /// Every output of it listed is spent by a transaction waiting at the node (another drop or answer): its writing
    /// again stands once that lands.
    Busy(OLive<DayNote>),
    /// None stands.
    None,
}

/// `NoteAt` of the day note `note`: the outputs at its address under its committee's id, listed with what waiting
/// transactions spend (decision 69: two drops of different positions on one note are sent one after the other, each on
/// the other's writing, never both on one output).
pub(crate) fn day_note_free<T: crate::node::Transport>(n: &mut Node<T>, note: &DayNote, net: Network) -> R<NoteAt> {
    let at = p2sh_address(&CObj::DayNote(*note).redeem(), net);
    let list: Vec<_> = n.utxos(std::slice::from_ref(&at))?.into_iter().filter(|u| u.covenant_id.map(|c| c.as_bytes()) == Some(note.committee)).collect();
    if list.is_empty() {
        return Ok(NoteAt::None);
    }
    let busy = n.waiting_spends(std::slice::from_ref(&at))?;
    let live = |u: &ListedUtxo| OLive { s: *note, value: u.amount, id: u.covenant_id, op: u.op, daa: u.daa };
    Ok(match list.iter().find(|u| !busy.contains(&format!("{}:{}", u.op.transaction_id, u.op.index))) {
        Some(u) => NoteAt::Free(live(u)),
        None => NoteAt::Busy(live(&list[0])),
    })
}

/// A day note's file as `day write` writes it (its object at the output it stands at, its fields under `dayNote`), and
/// its name in `dir` as `day write` names it.
pub(crate) fn day_note_file(n: &OLive<DayNote>, dir: &std::path::Path, net: Network) -> (PathBuf, Value) {
    let f = ObjFile { op: n.op, amount: n.value, daa: Some(n.daa), covenant_id: n.id.unwrap_or_default(), redeem: CObj::DayNote(n.s).redeem() };
    day_note_file_of(&f, &n.s, dir, net)
}

/// `day_note_file` of the note `note` at the output `f` names (its DAA unknown where its transaction has not landed).
pub(crate) fn day_note_file_of(f: &ObjFile, note: &DayNote, dir: &std::path::Path, net: Network) -> (PathBuf, Value) {
    let obj = OObj::C(CObj::DayNote(*note));
    let tag: String = f.op.transaction_id.to_string().chars().take(8).collect();
    (dir.join(format!("{tag}-out{}-{}.json", f.op.index, obj.kind().replace(' ', "-"))), crate::ocmds::obj_file_json(f, &obj, net))
}

/// The day note of `market` at `d` (docs/DESIGN-OPTIONS.md 2.8, 3): the attestation of the members' signed prices
/// `signed` by the day table, and the transaction that writes it. Refused where they make no quorum at the day.
pub(crate) fn day_note_built(table: &OLive<DayTable>, market: &[u8; 32], signed: &[SignedPrice], funder: &[kpf_protocol::tx::KeyUtxo], change_to: &[u8; 32], rate: u64) -> R<(kpf_protocol::oracle_build::OBuilt, DayNote)> {
    let committee = table.id.map(|h| h.as_bytes()).ok_or("the day table has no covenant id")?;
    let att = Attestation::collect(&table.s.as_epoch_table(), &committee, market, table.s.day, signed).map_err(|x| format!("no price of the day from these signatures: {x}"))?;
    day_write(table, &att, funder, change_to, rate).map_err(e)
}

/// `day write --market M.json --day DAA (--day-table T.json | --epoch-table T.json) (--signed-price F... | --from-chain
/// [--dir DIR])`: the day note of a market at its day (docs/DESIGN-OPTIONS.md 2.8, 3), written by spending the day table
/// of that time, from the members' signed prices given or posted on chain. The note holds 1 KAS for good, under the
/// committee's id; anyone may write it, and two honest notes of a day may stand.
pub fn day_write_cmd(a: &Args) -> R<()> {
    only(a, &["market", "day", "day-table", "epoch-table", "signed-price", "from-chain", "dir"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (m, gen) = cmarket_from(a.need("market")?)?;
    if gen.as_ref().is_some_and(|g| !g.p.days()) {
        return Err("REFUSED: the market's committee writes no day tables (its genesis facts say so): no day note of it can be written".into());
    }
    let (market, committee) = (m.id(), m.committee_id);
    let d = int(a, "day")?;
    if !kpf_protocol::options::is_day(&market, d) {
        return Err(format!("REFUSED: DAA {d} is not a day of the market's hour {} (D mod 864,000 = {})", kpf_protocol::options::market_hour(&market), kpf_protocol::options::day_offset(&market, kpf_protocol::options::DAY_DAA)));
    }
    let given = crate::posts::tables_given(a, "epoch-table", net)?;
    let (signed, tables) = if a.has("from-chain") {
        if a.has("signed-price") {
            return Err("--from-chain takes the signatures from the members' posts: no --signed-price".into());
        }
        let dir = PathBuf::from(a.get("dir").unwrap_or("kpf-out"));
        let n = node.as_mut().ok_or("--from-chain: --node URL (the posts are read at the node)")?;
        let (t, s) = crate::posts::read_market(n, net, &dir, &given, &committee, &market, d, true)?;
        let mut v = given.clone();
        v.push(t);
        (s, v)
    } else {
        let files = a.all("signed-price");
        if files.is_empty() {
            return Err("give the members' signed prices of the day: --signed-price FILE..., or --from-chain".into());
        }
        (files.iter().map(|f| price_from(f, &committee, &market)).collect::<R<Vec<_>>>()?, given)
    };
    let table = if a.has("day-table") {
        let t = day_table_of(a, "day-table", &mut node, net)?;
        if t.s.day != d || t.id.map(|h| h.as_bytes()) != Some(committee) {
            return Err(format!("REFUSED: the day table serves DAA {} of the committee {}, not DAA {d} of the market's committee", t.s.day, t.id.map(|h| h.to_string()).unwrap_or_default()));
        }
        t
    } else {
        let n = node.as_mut().ok_or("give --day-table T.json, or --epoch-table T.json and --node URL (a day table is found at the node by the members of a table)")?;
        day_table_found(n, &tables, &committee, d, net)?.ok_or(format!("no day table of DAA {d} at the node for the members of the tables given: no roll wrote it (the committee was not rolled in that time's epoch, or its exit is shorter than a day table's life), or it was retired"))?
    };
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, note) = day_note_built(&table, &market, &signed, &fu, &fk, rate(a)?)?;
    println!("day note: the committee's price of the market {} at the day DAA {d} is {} KAS, its band {} to {} KAS (spread {} bp); it holds {} KAS under the committee's id for good", to_hex(&market), fmt_kas(note.price as i128), fmt_kas(note.lo as i128), fmt_kas(note.hi as i128), note.spread, fmt_kas(DAY_NOTE_VALUE as i128));
    finish(a, "day write", &b, &keys, net, &mut node)
}

/// Whether the committee of the market file `path` writes day tables, as its genesis facts say (`None`: the file names
/// no genesis facts).
pub(crate) fn market_writes_days(path: &str) -> R<Option<bool>> {
    Ok(cmarket_from(path)?.1.map(|g| g.p.days()))
}

/// `day retire --day-table T.json`: thirty days after its day, the day table's value to the key its roll named.
pub fn day_retire_cmd(a: &Args) -> R<()> {
    only(a, &["day-table"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let t = day_table_of(a, "day-table", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    println!("the day table of DAA {}: its {} KAS to {} from DAA {}", t.s.day, fmt_kas(t.value as i128), p2pk_address(&t.s.pay, net), t.s.retire_from());
    finish(a, "day retire", &day_retire(&t, &fu, &fk, rate(a)?).map_err(e)?, &keys, net, &mut node)
}

/// The day note of a note's file: its fields (`dayNote`), held to the hash its script carries.
pub(crate) fn day_note_of(path: &str, node: &mut N, net: Network) -> R<OLive<DayNote>> {
    let (f, note) = day_note_fields(path)?;
    live_of(&crate::cmds::with_node_facts(f, node, net)?, note)
}

/// A note's file as it is, with no node: its object and its fields (`dayNote`), held to the hash its script carries. Its
/// DAA may be unknown (a file written before its transaction landed, as `day write` and a member's loop write it).
pub(crate) fn day_note_fields(path: &str) -> R<(ObjFile, DayNote)> {
    let f = ObjFile::load(path)?;
    let h = CObj::day_note_hash(&f.redeem).ok_or(format!("{path}: not a day note's object"))?;
    let v = read_json(path)?;
    let d = v.get("dayNote").ok_or(format!("{path}: no `dayNote` (the fields its hash is of)"))?;
    let s = |k: &str| d.get(k).and_then(Value::as_str).ok_or(format!("{path}: dayNote: no `{k}`"));
    let n = |k: &str| d.get(k).and_then(Value::as_i64).ok_or(format!("{path}: dayNote: no `{k}`"));
    let note = DayNote { committee: hex32(s("committee")?)?, market: hex32(s("market")?)?, day: n("day")?, price: n("price")?, spread: n("spread")?, lo: n("lo")?, hi: n("hi")? };
    if note.state_hash() != h {
        return Err(format!("{path}: its fields are not those whose hash the note's script carries"));
    }
    Ok((f, note))
}

/// `day show --day-note FILE`: a day note's fields, held to the hash its script carries (and, with --node, to the node).
pub fn day_show_cmd(a: &Args) -> R<()> {
    a.only(&["day-note", "node"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let n = day_note_of(a.need("day-note")?, &mut node, net)?;
    println!("the committee {}'s price of the market {} at the day DAA {}: {} KAS, its band {} to {} KAS, spread {} bp", to_hex(&n.s.committee), to_hex(&n.s.market), n.s.day, fmt_kas(n.s.price as i128), fmt_kas(n.s.lo as i128), fmt_kas(n.s.hi as i128), n.s.spread);
    println!("OK: the fields are those whose hash the note's script carries; it stands at {}:{} under the id {}", n.op.transaction_id, n.op.index, n.id.map(|h| h.to_string()).unwrap_or_default());
    if n.id.map(|h| h.as_bytes()) != Some(n.s.committee) {
        return Err("REFUSED: the note is not under the id of the committee it names: no answer reads it".into());
    }
    Ok(())
}

/// What a day note's file holds beside its object: its fields.
pub(crate) fn day_note_json(n: &DayNote) -> Value {
    json!({ "committee": to_hex(&n.committee), "market": to_hex(&n.market), "day": n.day, "price": n.price, "spread": n.spread, "lo": n.lo, "hi": n.hi })
}

/// `committee retire-table`: remove an epoch table a whole epoch after its end; its value goes to the funder.
pub fn epoch_table_retire_cmd(a: &Args) -> R<()> {
    only(a, &["epoch-table"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let t = epoch_table_of(a, "epoch-table", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    finish(a, "committee retire-table", &retire(&t, &fu, &fk, rate(a)?).map_err(e)?, &keys, net, &mut node)
}

/// `member withdraw`: pay a released unbonding stake to its key (anyone may).
pub fn exit_withdraw_cmd(a: &Args) -> R<()> {
    only(a, &["exit"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let x = exit_of(a, "exit", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    println!("{} KAS to {} from DAA {}", fmt_kas(x.s.amount as i128), p2pk_address(&x.s.key, net), x.s.release);
    finish(a, "member withdraw", &withdraw(&x, &fu, &fk, rate(a)?).map_err(e)?, &keys, net, &mut node)
}

// ---------------------------------------------------------------- signed prices

pub(crate) fn price_json(t: &SignedPrice, committee: &[u8; 32], market: &[u8; 32]) -> Value {
    json!({ "format": "kpf-signed-price/1", "committeeId": to_hex(committee), "market": to_hex(market), "t0": t.t0, "price": t.price, "key": to_hex(&t.key), "sig": to_hex(&t.sig) })
}

pub(crate) fn price_from(path: &str, committee: &[u8; 32], market: &[u8; 32]) -> R<SignedPrice> {
    let v = read_json(path)?;
    let h = |k: &str| v.get(k).and_then(Value::as_str).ok_or(format!("{path}: no `{k}`"));
    if hex32(h("committeeId")?)? != *committee {
        return Err(format!("{path}: a signed price of another committee"));
    }
    if hex32(h("market")?)? != *market {
        return Err(format!("{path}: a signed price of another market"));
    }
    let n = |k: &str| v.get(k).and_then(Value::as_i64).ok_or(format!("{path}: no `{k}`"));
    let sig: [u8; 64] = from_hex(h("sig")?).map_err(e)?.try_into().map_err(|_| format!("{path}: the signature is not 64 bytes"))?;
    let t = SignedPrice { key: hex32(h("key")?)?, t0: n("t0")?, price: n("price")?, sig };
    if !price_verifies(&t, committee, market) {
        return Err(format!("{path}: the signature does not verify"));
    }
    Ok(t)
}

/// A signed price file as it is, with the committee and market it names (for a proof against a member, which needs no market file).
pub(crate) fn price_raw(path: &str) -> R<(SignedPrice, [u8; 32], [u8; 32])> {
    let v = read_json(path)?;
    let h = |k: &str| v.get(k).and_then(Value::as_str).ok_or(format!("{path}: no `{k}`"));
    let (committee, market) = (hex32(h("committeeId")?)?, hex32(h("market")?)?);
    Ok((price_from(path, &committee, &market)?, committee, market))
}

fn proof(a: &Args) -> R<(SignedPrice, SignedPrice, [u8; 32], [u8; 32])> {
    let f = a.all("signed-price");
    if f.len() != 2 {
        return Err("give the two signed prices: --signed-price A.json --signed-price B.json (one member, one time, two prices)".into());
    }
    let (ta, ra, ma) = price_raw(f[0])?;
    let (tb, rb, mb) = price_raw(f[1])?;
    if ra != rb || ma != mb || !equivocation(&ta, &tb, &ra, &ma) {
        return Err("REFUSED: not a proof: the two signed prices must be of one committee, one market, one key and one DAA, with two different prices".into());
    }
    Ok((ta, tb, ra, ma))
}

/// `member forfeit`: a member signed two prices for one time: anyone slashes it with the two signed prices. A tenth of the
/// stake is the sender's, the rest is burned.
pub fn member_forfeit_cmd(a: &Args) -> R<()> {
    only(a, &["committee", "member", "signed-price"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let r = committee_of(a, "committee", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (ta, tb, rid, market) = proof(a)?;
    if r.id.map(|h| h.as_bytes()) != Some(rid) {
        return Err("REFUSED: the signed prices are of another committee".into());
    }
    let i = match a.get("member") {
        Some(_) => int(a, "member")? as usize,
        None => r.s.members.iter().position(|s| s.taken() && s.key == ta.key).ok_or("no member of the committee holds the key that signed (if it left, slash its unbonding stake: `member forfeit`)")?,
    };
    let (b, _) = forfeit_member(&r, i, &market, &ta, &tb, &fu, &fk, rate(a)?).map_err(e)?;
    if r.s.p.struck() {
        let (_, w, burn) = r.s.forfeit(i).map_err(|x| x.to_string())?;
        let left = r.s.forfeit_exit(i).map_err(|x| x.to_string())?;
        println!("member {i} signed {} and {} KAS for the time {}: its place is empty, {} KAS of its {} KAS are burned, {} KAS go to the sender of this proof, and {} KAS stay in its exit, where it can be charged until DAA {}{}", fmt_kas(ta.price as i128), fmt_kas(tb.price as i128), ta.t0, fmt_kas(burn as i128), fmt_kas(w as i128), fmt_kas((w - burn - left.amount) as i128), fmt_kas(left.amount as i128), left.release, if r.s.held(i) { " (under its open charges: nobody is paid)" } else { "" });
    } else if r.s.holds[i] == NO_HOLD {
        println!("member {i} signed {} and {} KAS for the time {}: its {} KAS are forfeited", fmt_kas(ta.price as i128), fmt_kas(tb.price as i128), ta.t0, fmt_kas(r.s.members[i].weight as i128));
    } else {
        let (_, left, _) = r.s.forfeit(i).map_err(|x| x.to_string())?;
        println!("member {i} signed {} and {} KAS for the time {}. It is HELD for a charge: {} KAS of its {} KAS are burned, {} KAS stay under its holds for its charges, and the sender of this proof is paid nothing", fmt_kas(ta.price as i128), fmt_kas(tb.price as i128), ta.t0, fmt_kas(left as i128), fmt_kas(r.s.members[i].weight as i128), fmt_kas((r.s.members[i].weight - left) as i128));
    }
    finish(a, "member forfeit: a member that signed two prices for one time", &b, &keys, net, &mut node)
}

/// `member forfeit`: the same proof against a stake on its way out.
pub fn exit_forfeit_cmd(a: &Args) -> R<()> {
    only(a, &["exit", "signed-price"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let x = exit_of(a, "exit", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (ta, tb, rid, market) = proof(a)?;
    if x.id.map(|h| h.as_bytes()) != Some(rid) {
        return Err("REFUSED: the signed prices are of another committee".into());
    }
    let b = forfeit_exit(&x, &market, &ta, &tb, &fu, &fk, rate(a)?).map_err(e)?;
    if x.s.charge.struck {
        let (burn, left) = (x.s.forfeit().map_err(|y| y.to_string())?, x.s.forfeit_rest().map_err(|y| y.to_string())?.map(|y| y.amount).unwrap_or(0));
        println!("the unbonding stake's key signed {} and {} KAS for the time {}: {} KAS of its {} KAS are burned, {} KAS go to the sender of this proof, and {} KAS stay, where it can be charged until DAA {}", fmt_kas(ta.price as i128), fmt_kas(tb.price as i128), ta.t0, fmt_kas(burn as i128), fmt_kas(x.s.amount as i128), fmt_kas((x.s.amount - burn - left) as i128), fmt_kas(left as i128), x.s.release);
        return finish(a, "member forfeit: a stake whose key signed two prices for one time", &b, &keys, net, &mut node);
    }
    match x.s.forfeit_rest().map_err(|y| y.to_string())? {
        None => println!("the unbonding stake's key signed {} and {} KAS for the time {}: its {} KAS are forfeited", fmt_kas(ta.price as i128), fmt_kas(tb.price as i128), ta.t0, fmt_kas(x.s.amount as i128)),
        Some(k) => println!("the unbonding stake's key signed {} and {} KAS for the time {}. It is HELD for a charge: {} KAS of its {} KAS are burned, {} KAS stay under its holds for its charges, and the sender of this proof is paid nothing", fmt_kas(ta.price as i128), fmt_kas(tb.price as i128), ta.t0, fmt_kas((x.s.amount - k.amount) as i128), fmt_kas(x.s.amount as i128), fmt_kas(k.amount as i128)),
    }
    finish(a, "member forfeit: a stake whose key signed two prices for one time", &b, &keys, net, &mut node)
}

/// What the judge rules on (review C5, C5-F4: one statement everywhere).
const PRICE_RULE: &str = "The judge's question: is the signed price TRUE? YES if the price it names lies within the market's g of the feed at its DAA score, by the market's feed definition (a closed session has no true price); NO otherwise. g is the market's tolerance, at least four times the committee's spread: honest members that differ by their sources are not false.";

/// What is wrong with a committee's charge parameters, for whoever joins it or trades on it (review C5, C5-F5).
fn charge_warnings(p: &CommitteeParams) -> Vec<String> {
    let mut w = vec![];
    let c = &p.charge;
    if let Err(x) = c.judge.p.check() {
        w.push(format!("the judge block fails the judge's bounds ({x}): no stake can judge this committee's charges, so no member is ever slashed for a false price"));
    }
    if c.daa < 600 {
        w.push(format!("chargeDaa is {} ({}): a contest must land within that of a charge, so none will, and no member is ever slashed for a false price", c.daa, secs(c.daa)));
    }
    if c.bond < KAS {
        w.push("chargeBond is below 1 KAS: holding a member's stake costs next to nothing".into());
    }
    w
}

/// The member of the committee that holds `key`, or `--member`.
fn member_of(a: &Args, r: &Committee, key: &[u8; 32]) -> R<usize> {
    match a.get("member") {
        Some(_) => Ok(int(a, "member")? as usize),
        None => r.members.iter().position(|s| s.taken() && s.key == *key).ok_or("no member of the committee holds that key (if it left, give its unbonding stake: --exit)".into()),
    }
}

/// `charge create`: a member (or a stake on its way out) signed a false price for a signed price: anyone charges it with the signed
/// signed price and the bond. The judge's stake decides; the stake is held until then.
pub fn charge_cmd(a: &Args) -> R<()> {
    only(a, &["committee", "exit", "member", "signed-price", "pay-to"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (t, _, market) = price_raw(a.need("signed-price")?)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let pay = match a.get("pay-to") {
        Some(p) => keys::party(p, net)?,
        None => fk,
    };
    let (b, c, cid, held_before) = if a.has("exit") {
        let x = exit_of(a, "exit", &mut node, net)?;
        let (b, c, cid) = charge(&Staked::Exit(&x), &market, &t, pay, &fu, &fk, rate(a)?).map_err(e)?;
        (b, c, cid, x.s.held())
    } else {
        let r = committee_of(a, "committee", &mut node, net)?;
        let i = member_of(a, &r.s, &t.key)?;
        let (b, c, cid) = charge(&Staked::Member(&r, i), &market, &t, pay, &fu, &fk, rate(a)?).map_err(e)?;
        (b, c, cid, r.s.held(i))
    };
    println!("charged: {} signed {} KAS for the time {} of market {}", to_hex(&c.stake_key), fmt_kas(c.price as i128), c.t0, &to_hex(&c.market)[..16]);
    if held_before && !c.p.struck {
        println!("note: this stake already had a hold: it is settled with the ids of its unsettled charges in the order they were made (`charge hold-witness`): keep them");
    }
    println!("charge id   {}", to_hex(&cid.as_bytes()));
    println!("the bond {} KAS: back with a tenth of the stake if the judge refutes the signed price; the charged key's if it upholds it; burned if nobody contests the charge within {} DAA ({})", fmt_kas(c.p.bond as i128), c.p.daa, secs(c.p.daa));
    if c.p.struck {
        println!("the charge's seal, 1 KAS of yours under the committee's id, becomes the committee's record if the price is refuted, and that KAS comes back to you first out of what is taken; it goes where the bond goes otherwise");
        println!("the stake goes on signing and is not withdrawn until the charge is settled. Contest it with one judge stake of at least {} KAS (what the member joined with, or what is left of it), accepted {} DAA before the charge lands (`charge contest`): a smaller one is refused. A refuted price ends the membership, writes the record, and pays you a tenth of those {} KAS as far as what is taken holds it.", fmt_kas(c.at_stake as i128), c.p.judge.p.age, fmt_kas(c.at_stake as i128));
    } else {
        println!("the stake goes on signing and is not withdrawn until the charge is settled. Contest it with judge stake accepted {} DAA before it lands (`charge contest`): a verdict takes no more of the stake than the NO side had at risk, and pays you a tenth of that.", c.p.judge.p.age);
    }
    println!("{PRICE_RULE}");
    finish(a, "charge: a stake's key signed a false price", &b, &keys, net, &mut node)
}

/// `charge stake`: a free stake of the committee's judge. It counts on charges accepted `ageDaa` after it.
pub fn judge_stake_cmd(a: &Args) -> R<()> {
    only(a, &["committee", "value", "owner"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let gen = Genesis::from_json(&read_json(a.need("committee")?)?)?;
    let jm = gen.p.charge.judge;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let owner = match a.get("owner") {
        Some(p) => keys::party(p, net)?,
        None => fk,
    };
    let b = judge_stake(&jm, owner, kas(a.need("value")?)? as u64, &fu, &fk, rate(a)?).map_err(e)?;
    println!("a stake of the judge {} (at least {} KAS a stake): it judges charges accepted {} DAA ({}) after it; a round is {} DAA; leaving takes {} DAA", &to_hex(&jm.id)[..16], fmt_kas(jm.p.min_stake as i128), jm.p.age, secs(jm.p.age), jm.p.round, jm.p.unbond);
    finish(a, "charge stake", &b, &keys, net, &mut node)
}

/// `charge contest`: aged judge stake opens the dispute on a pending charge, on NO ("the signed price is false").
pub fn charge_contest_cmd(a: &Args) -> R<()> {
    only(a, &["charge", "stake", "base"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let ch = charge_of(a, "charge", &mut node, net)?;
    let st = crate::ocmds::stake_at(a.need("stake")?, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if a.has("daa") || node.is_some() {
        let t = now(a, &mut node)? as i64;
        if t >= ch.daa as i64 + ch.s.p.daa {
            println!("WARNING: the charge has waited {} DAA, its chargeDaa is {}: a contest landing now lapses whatever the judge says (the bond is burned, the stake is not slashed)", t - ch.daa as i64, ch.s.p.daa);
        }
    }
    let base = if a.has("base") { kas(a.need("base")?)? as u64 } else { 50_000_000 };
    let (b, _, _) = charge_contest(&ch, &st, base, &fu, &fk, rate(a)?).map_err(e)?;
    println!("contested: {} KAS on NO (\"{} did not sign a true price: {} KAS is not within the committee's spread of the feed at DAA {}\")", fmt_kas(st.value as i128), &to_hex(&ch.s.stake_key)[..16], fmt_kas(ch.s.price as i128), ch.s.t0);
    println!("{PRICE_RULE}");
    println!("Contest only a false signed price: a true signed price answered costs the whole contest stake. Other stakes answer with `charge answer`; `charge decide` delivers the verdict after the round. The verdict takes at most the NO total ({} KAS now) of the stake.", fmt_kas(st.value as i128));
    finish(a, "charge contest", &b, &keys, net, &mut node)
}

/// `charge answer`: judge stake joins the trailing side of a charge's dispute. The charge is shown to be one of the
/// committee's (among the holds of the stake given), which is what a trace is for a claim of the oracle family.
pub fn charge_answer_cmd(a: &Args) -> R<()> {
    only(a, &["dispute", "charge", "side", "stake", "committee", "exit", "member", "before", "later", "seal"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let ch = charge_of(a, "charge", &mut node, net)?;
    let d = match crate::ocmds::load(a, "dispute", &mut node, net)? {
        (f, kpf_protocol::oracle_build::OObj::Stake(s)) => live_of(&f, s)?,
        (_, o) => return Err(format!("--dispute is a {}, not a judge's dispute", o.kind())),
    };
    let cid = ch.id.ok_or("the charge has no covenant id")?;
    if d.id != Some(cid) || ch.s.status != CHARGE_CONTESTED {
        return Err("REFUSED: the dispute is not of this contested charge".into());
    }
    let before = if a.has("before") { hex32(a.need("before")?)? } else { NO_HOLD };
    let later = later_of(a)?;
    let hold = if a.has("exit") {
        let x = exit_of(a, "exit", &mut node, net)?;
        if ch.s.p.struck {
            seal_for(a, &Staked::Exit(&x), cid.as_bytes(), &ch.s.committee_id, &mut node, net)?;
        }
        x.s.hold
    } else if a.has("committee") {
        let r = committee_of(a, "committee", &mut node, net)?;
        let i = member_of(a, &r.s, &ch.s.stake_key)?;
        if ch.s.p.struck {
            seal_for(a, &Staked::Member(&r, i), cid.as_bytes(), &ch.s.committee_id, &mut node, net)?;
        }
        r.s.holds[i]
    } else {
        return Err("give the stake the charge is held by (--committee R.json [--member I], or --exit E.json): it shows the charge to be the committee's own, and no stake should judge another".into());
    };
    if !ch.s.p.struck {
        hold_without(&hold, &cid.as_bytes(), &before, &later).map_err(|x| format!("REFUSED: {x}: this is not a charge the committee wrote against that stake (or give --before and --later: `charge hold-witness`)"))?;
    }
    let sd = match a.need("side")? {
        "yes" => kpf_protocol::judge::YES,
        "no" => kpf_protocol::judge::NO,
        s => return Err(format!("--side yes|no, not `{s}`")),
    };
    let stakes = a.all("stake").into_iter().map(|p| crate::ocmds::stake_at(p, &mut node, net)).collect::<R<Vec<_>>>()?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, n) = kpf_protocol::oracle_build::deposit(&d, sd, &stakes, &fu, &fk, rate(a)?, &kpf_protocol::oracle_build::Trust::Untraced).map_err(e)?;
    println!("the charge: {} signed {} KAS for the time {} of market {} (a charge of the committee's own: {})", to_hex(&ch.s.stake_key), fmt_kas(ch.s.price as i128), ch.s.t0, &to_hex(&ch.s.market)[..16], if ch.s.p.struck { "its seal stands under the committee's id" } else { "it is among that stake's holds" });
    println!("after the answer: {} leads, YES {} KAS, NO {} KAS", if n.side == kpf_protocol::judge::YES { "YES" } else { "NO" }, fmt_kas(n.yes as i128), fmt_kas(n.no as i128));
    if n.side != sd {
        let (mine, theirs) = if sd == kpf_protocol::judge::YES { (n.yes, n.no) } else { (n.no, n.yes) };
        let bar = ch.s.p.judge.p.need(theirs).map_err(|x| x.to_string())?;
        println!("WARNING: this answer does NOT take the lead: your side has {} KAS and needs {} KAS ({} % of the other side). A stake on the side that loses is lost: add {} KAS of aged stake in this answer, or do not send it", fmt_kas(mine as i128), fmt_kas(bar as i128), ch.s.p.judge.p.mu_bps as f64 / 100.0, fmt_kas((bar - mine) as i128));
    }
    println!("{PRICE_RULE}");
    finish(a, "charge answer", &b, &keys, net, &mut node)
}

/// `charge decide`: once the round has closed, the dispute resolves and its verdict reaches the charge.
pub fn charge_decide_cmd(a: &Args) -> R<()> {
    only(a, &["charge", "dispute"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let ch = charge_of(a, "charge", &mut node, net)?;
    let d = match crate::ocmds::load(a, "dispute", &mut node, net)? {
        (f, kpf_protocol::oracle_build::OObj::Stake(s)) => live_of(&f, s)?,
        (_, o) => return Err(format!("--dispute is a {}, not a judge's dispute", o.kind())),
    };
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, c, _) = charge_decide(&d, &ch, &fu, &fk, rate(a)?).map_err(e)?;
    println!(
        "{}",
        match c.status {
            CHARGE_REFUTED => "the verdict: NO leads, the signed price is refuted: `charge settle` slashes the stake",
            CHARGE_UPHELD => "the verdict: YES leads, the signed price is upheld: `charge settle` ends the hold and pays the bond to the charged key",
            _ => "the contest came after chargeDaa: the charge lapsed whatever the judge says: `charge settle` ends the hold and burns the bond",
        }
    );
    finish(a, "charge decide", &b, &keys, net, &mut node)
}

/// What a file given as a judge stake holds, in words, where it is no free stake (decision 250 of
/// docs/DESIGN-STAKE-CAP.md, live run 58: a contest's receipt was counted as free stake): a receipt of a contest, a
/// stake that is leaving, a dispute or a pool. `None`: a free stake.
pub(crate) fn not_free_said(s: &kpf_protocol::judge::Js) -> Option<String> {
    use kpf_protocol::judge::*;
    match s.status {
        STATUS_FREE => None,
        STATUS_RECEIPT => Some(format!("a receipt of a contest ({} KAS on {}): not free until the verdict, and then only once its pool pays it back as a free stake (`charge settle-pool`, or the loop's job decide), aged again from that landing", fmt_kas(s.amt as i128), if s.side == YES { "YES" } else { "NO" })),
        STATUS_UNBONDING => Some("a stake that is leaving (unbonding): it counts nowhere".into()),
        STATUS_DISPUTE => Some("a charge's dispute, not a stake".into()),
        STATUS_RESOLVED => Some("a decided charge's pool, not a stake (`charge settle-pool` pays its receipts)".into()),
        x => Some(format!("of status {x}, not a stake")),
    }
}

/// `charge settle-pool --pool P.json [--receipt R.json]...`: after a charge's verdict its pool (the dispute resolved,
/// output 0 of `charge decide`) pays its receipts, up to seven a transaction: a winner's comes back as a free stake of its
/// owner (its value and its share of the losers', its age begun again), a loser's is forfeited. With no receipt, a pool
/// whose receipts are all paid is closed: its base back to the funder, the rest burned. Anyone sends it (decision 251 of
/// docs/DESIGN-STAKE-CAP.md, live run 58: a contest's stake left its receipt only by `legacy settle-pool`).
pub fn settle_pool_cmd(a: &Args) -> R<()> {
    use kpf_protocol::judge::{STATUS_RECEIPT, STATUS_RESOLVED};
    only(a, &["pool", "receipt"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let pool = crate::ocmds::stake_at(a.need("pool")?, &mut node, net)?;
    if pool.s.status != STATUS_RESOLVED {
        return Err(format!("--pool is {}: the pool is the decided charge's resolved dispute (output 0 of `charge decide`)", not_free_said(&pool.s).unwrap_or_else(|| "a free stake".into())));
    }
    let mut rs = vec![];
    for p in a.all("receipt") {
        let r = crate::ocmds::stake_at(p, &mut node, net)?;
        if r.s.status != STATUS_RECEIPT || r.id != pool.id || r.s.anchor != pool.s.anchor {
            return Err(format!("REFUSED: {p} is not a receipt of this pool's dispute (a receipt of its charge's covenant id and anchor)"));
        }
        rs.push(r);
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if rs.is_empty() {
        if pool.s.w_left != 0 || pool.s.l_left != 0 {
            return Err(format!("REFUSED: the pool still owes its winners {} unit(s) and holds {} KAS of losers' stake not forfeited: pay its receipts first (--receipt R.json)", pool.s.w_left, fmt_kas(pool.s.l_left as i128)));
        }
        let mut b = kpf_protocol::oracle_build::pool_close_funded(&pool, &fu, &fk, rate(a)?).map_err(e)?;
        crate::fees::on_block_mass(&mut b);
        let rest = pool.value as i64 - pool.s.base;
        println!("closed: every receipt of the pool is paid; its base {} KAS back to the funder (less the fee){}", fmt_kas(pool.s.base as i128), if rest > 0 { format!(", the rest {} KAS burned (the losers' burn and the rounding)", fmt_kas(rest as i128)) } else { String::new() });
        return finish(a, "charge settle-pool: the pool closed", &b, &keys, net, &mut node);
    }
    let (mut b, after) = kpf_protocol::oracle_build::pool_settle(&pool, &rs, &fu, &fk, rate(a)?).map_err(e)?;
    // (Decision 239: the judge's pool pays its rate on the mass a block counts, its storage mass the larger.)
    crate::fees::on_block_mass(&mut b);
    for r in &rs {
        if r.s.side == pool.s.side {
            println!("paid: the receipt of {} KAS of {} won: a free stake of the judge again, its age begun again at this landing (a contest takes it {} DAA after)", fmt_kas(r.value as i128), p2pk_address(&r.s.owner, net), pool.s.m.p.age);
        } else {
            println!("forfeited: the receipt of {} KAS of {} lost", fmt_kas(r.value as i128), p2pk_address(&r.s.owner, net));
        }
    }
    println!("the pool owes {} unit(s) to winners and holds {} KAS of losers' stake after it{}", after.w_left, fmt_kas(after.l_left as i128), if after.w_left == 0 && after.l_left == 0 { ": every receipt paid, `charge settle-pool --pool` with no receipt closes it (its base back)" } else { "" });
    finish(a, "charge settle-pool", &b, &keys, net, &mut node)
}

fn later_of(a: &Args) -> R<Later> {
    let mut l = NO_LATER;
    if let Some(s) = a.get("later") {
        let ids: Vec<&str> = s.split(',').filter(|x| !x.is_empty()).collect();
        if ids.len() > HOLD_DEPTH {
            return Err(format!("at most {HOLD_DEPTH} charges after it: settle the later ones first"));
        }
        for (i, x) in ids.iter().enumerate() {
            l[i] = hex32(x)?;
        }
    }
    Ok(l)
}

/// `charge settle`: a charge leaves its stake: slashed if the judge refuted the signed price, the hold ended otherwise.
/// `--replace` (decision 238 of docs/DESIGN-STAKE-CAP.md, live run 56): sent as the replacement of the transaction
/// waiting at the node that spends what it spends (the node's `submitTransactionReplacement`; a higher `--fee-rate`
/// than that one's).
pub fn charge_settle_cmd(a: &Args) -> R<()> {
    only(a, &["charge", "committee", "exit", "member", "before", "later", "seal", "replace"])?;
    if a.has("replace") && !a.has("fee-rate") {
        return Err("--replace: give --fee-rate N, above the rate of the waiting transaction it replaces (the node takes a replacement only where it pays more a gram)".into());
    }
    let net = network(a)?;
    let mut node = connect(a)?;
    let ch = charge_of(a, "charge", &mut node, net)?;
    let before = if a.has("before") { hex32(a.need("before")?)? } else { NO_HOLD };
    let later = later_of(a)?;
    let lock = if a.has("daa") || node.is_some() {
        now(a, &mut node)?
    } else if ch.s.status == CHARGE_PENDING {
        return Err("a pending charge lapses by the clock: give --daa or --node".into());
    } else {
        0
    };
    if ch.s.p.struck {
        return struck_settle(a, &ch, lock, net, &mut node);
    }
    if a.has("seal") {
        return Err("--seal is of a charge of a committee whose charges have one (`committee create --struck`): this charge is shown by --before and --later".into());
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    const WITNESS: &str = " (a stake held for several charges is settled with --before and --later: `charge hold-witness`)";
    let (b, out) = if a.has("exit") {
        let x = exit_of(a, "exit", &mut node, net)?;
        charge_settle(&Staked::Exit(&x), &ch, &before, &later, lock, &fu, &fk, rate(a)?).map_err(|x| format!("{x}{WITNESS}"))?
    } else {
        let r = committee_of(a, "committee", &mut node, net)?;
        let i = member_of(a, &r.s, &ch.s.stake_key)?;
        charge_settle(&Staked::Member(&r, i), &ch, &before, &later, lock, &fu, &fk, rate(a)?).map_err(|x| format!("{x}{WITNESS}"))?
    };
    match out {
        Settled::Slashed { stake, taken, reward, burned } if taken == stake => println!("slashed: the stake of {} KAS is gone: {} KAS and the bond to the charge's author, {} KAS burned", fmt_kas(stake as i128), fmt_kas(reward as i128), fmt_kas(burned as i128)),
        Settled::Slashed { stake, taken, reward, burned } => println!("slashed: {} KAS of the stake of {} KAS (a verdict takes no more than its NO side had at risk: {} KAS): {} KAS and the bond to the charge's author, {} KAS burned; the stake keeps {} KAS (and its other holds, if it has any)", fmt_kas(taken as i128), fmt_kas(stake as i128), fmt_kas(ch.s.clock as i128), fmt_kas(reward as i128), fmt_kas(burned as i128), fmt_kas((stake - taken) as i128)),
        Settled::Cleared { bond_to_key: true } => println!("cleared: the signed price was upheld: the hold ends and the bond {} KAS goes to the charged key", fmt_kas(ch.value as i128)),
        Settled::Cleared { bond_to_key: false } => println!("cleared: the charge lapsed: the hold ends and the bond {} KAS is burned", fmt_kas(ch.value as i128)),
    }
    finish(a, "charge settle", &b, &keys, net, &mut node)
}

/// `charge settle` of a charge of the struck family (docs/DESIGN-PQ.md 3.7): beside its seal, whatever else is open on the
/// stake. The record a refuted one writes has its file with the others.
fn struck_settle(a: &Args, ch: &OLive<Charge>, lock: u64, net: Network, node: &mut N) -> R<()> {
    if a.has("before") || a.has("later") {
        return Err("--before and --later are of the committees whose charges are a chain of holds: a charge of this committee is shown by its seal, found at the node or given (--seal FILE)".into());
    }
    let cid = ch.id.ok_or("the charge has no covenant id")?.as_bytes();
    let (fk, keys, fu) = funding(a, net, node)?;
    let (b, out) = if a.has("exit") {
        let x = exit_of(a, "exit", node, net)?;
        let seal = seal_for(a, &Staked::Exit(&x), cid, &ch.s.committee_id, node, net)?;
        charge_end(&Staked::Exit(&x), ch, &seal, lock, &fu, &fk, rate(a)?).map_err(e)?
    } else {
        let r = committee_of(a, "committee", node, net)?;
        let i = member_of(a, &r.s, &ch.s.stake_key)?;
        let seal = seal_for(a, &Staked::Member(&r, i), cid, &ch.s.committee_id, node, net)?;
        charge_end(&Staked::Member(&r, i), ch, &seal, lock, &fu, &fk, rate(a)?).map_err(e)?
    };
    println!("{}", ended_said(&out, ch));
    finish(a, "charge settle", &b, &keys, net, node)
}

/// `charge hold-witness`: what shows one charge to be among a stake's holds, from the ids of its unsettled charges in the
/// order they were made (of a committee whose charges have no seal: `committee create` without --struck).
pub fn hold_witness_cmd(a: &Args) -> R<()> {
    a.only(&["ids", "of"])?;
    let ids: Vec<[u8; 32]> = a.need("ids")?.split(',').filter(|x| !x.is_empty()).map(hex32).collect::<R<_>>()?;
    let of = hex32(a.need("of")?)?;
    let (b, l) = hold_witness(&ids, &of).ok_or(format!("the charge is not among --ids, or more than {HOLD_DEPTH} charges were made after it (settle those first)"))?;
    let later: Vec<String> = l.iter().filter(|x| **x != NO_HOLD).map(|x| to_hex(x)).collect();
    println!("holds       {}", to_hex(&ids.iter().fold(NO_HOLD, |h, x| hold_add(&h, x))));
    println!("--before {}{}", to_hex(&b), if later.is_empty() { String::new() } else { format!(" --later {}", later.join(",")) });
    Ok(())
}

/// Signs `p` for the time `t0` with the key of `key_path` and writes the signed price file (`out`, or
/// `kpf-out/price-<t0>-<key>.json`). What the key signed is kept in a journal beside the key file, and a second price
/// for a signed price it holds is refused (`second` overrides).
pub(crate) fn sign_and_write(key_path: &str, kp: &secp256k1::Keypair, m: &CMarket, t0: i64, p: i64, out: Option<PathBuf>, second: bool) -> R<(SignedPrice, PathBuf)> {
    sign_and_write_of(key_path, kp, &m.committee_id, &m.id(), t0, p, out, second)
}

/// `sign_and_write` of the market `market` of the committee `committee` (a token's market is named by its token, not
/// by a market's file: `member run --token-market`, docs/DESIGN-TOKEN-LIVE.md 2.3).
#[allow(clippy::too_many_arguments)]
pub(crate) fn sign_and_write_of(key_path: &str, kp: &secp256k1::Keypair, committee: &[u8; 32], market: &[u8; 32], t0: i64, p: i64, out: Option<PathBuf>, second: bool) -> R<(SignedPrice, PathBuf)> {
    // Review C4 (C4-N2): what this key signed is kept in a journal beside the key file (no secret in it), and a second
    // price for a signed price it holds is refused wherever the first was written: with the forfeit, one sompi of difference
    // costs the member its stake.
    let journal = PathBuf::from(format!("{}.signed.jsonl", key_path));
    let (jr, jm) = (to_hex(committee), to_hex(market));
    let before = std::fs::read_to_string(&journal).unwrap_or_default();
    let mut known = false;
    for v in before.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        if v["committee"].as_str() == Some(jr.as_str()) && v["market"].as_str() == Some(jm.as_str()) && v["t0"].as_i64() == Some(t0) {
            match v["price"].as_i64() {
                Some(q) if q == p => known = true,
                Some(q) if !second => {
                    return Err(format!("REFUSED: this key already signed {} KAS for the time {t0} of this market ({}); a second price for one time is proof against the member and costs it its stake", fmt_kas(q as i128), journal.display()));
                }
                _ => {}
            }
        }
    }
    let t = sign_price(kp, committee, market, t0, p);
    if !known {
        use std::io::Write as _;
        // The journal is written before the signature leaves the tool: a signature nobody recorded is the risk.
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&journal).map_err(|x| format!("{}: {x} (the signer's journal must be writable: nothing is signed without it)", journal.display()))?;
        writeln!(f, "{}", json!({ "committee": jr, "market": jm, "t0": t0, "price": p })).map_err(e)?;
    }
    let out = PathBuf::from(out.map(|o| o.display().to_string()).unwrap_or(format!("kpf-out/price-{t0}-{}.json", &to_hex(&t.key)[..8])));
    // A member signs one price a signed price: a second price for the same time is proof against it, so the tool does not write
    // one over the first (review C2, C2-N2).
    if let Ok(old) = price_from(&out.display().to_string(), committee, market) {
        if old.key == t.key && old.t0 == t0 && old.price != p && !second {
            return Err(format!("REFUSED: {} already holds this member's price {} KAS for the time {t0}; a second price for one time is proof against the member", out.display(), fmt_kas(old.price as i128)));
        }
    }
    write_json(&out, &price_json(&t, committee, market))?;
    Ok((t, out))
}

/// The feed's price now, for an unattended member: a file (`--price-file`, rewritten by whatever follows the sources), a
/// command whose first word of output is the price (`--price-cmd`), or a constant (`--price`, for trials).
pub(crate) fn feed_price(a: &Args) -> R<i64> {
    feed_prices(a).map(|(p, _, _)| p)
}

/// The feed's price now and, where the source says them, the least and the most since it was last asked: a file holds
/// one number or three (`price low high`); a command's output begins with one or with three. A source that says one
/// is read as `(p, p, p)`.
pub(crate) fn feed_prices(a: &Args) -> R<(i64, i64, i64)> {
    let limit = |p: i64| if (0..=PRICE_LIMIT).contains(&p) { Ok(p) } else { Err(format!("the price is outside [0, {}] KAS, the most an epoch table attests", fmt_kas(PRICE_LIMIT as i128))) };
    let three = |w: &[&str], what: &str| -> R<(i64, i64, i64)> {
        let n = |x: &str| kas(x).map_err(|e| format!("{what}: {e}")).and_then(limit);
        let (p, lo, hi) = (n(w[0])?, n(w[1])?, n(w[2])?);
        if lo <= p && p <= hi {
            Ok((p, lo, hi))
        } else {
            Err(format!("{what}: `price low high` with the price outside its low and high"))
        }
    };
    if let Some(f) = a.get("price-file") {
        let text = std::fs::read_to_string(f).map_err(|x| format!("{f}: {x}"))?;
        let w: Vec<&str> = text.split_whitespace().collect();
        return match w.len() {
            3 => three(&w, f),
            _ => kas(text.trim()).map_err(|x| format!("{f}: {x}")).and_then(limit).map(|p| (p, p, p)),
        };
    }
    if let Some(c) = a.get("price-cmd") {
        let (sh, flag) = if cfg!(windows) { ("cmd", "/C") } else { ("sh", "-c") };
        let o = std::process::Command::new(sh).args([flag, c]).output().map_err(|x| format!("--price-cmd: {x}"))?;
        if !o.status.success() {
            return Err(format!("--price-cmd failed ({})", o.status));
        }
        let text = String::from_utf8_lossy(&o.stdout).into_owned();
        let w: Vec<&str> = text.split_whitespace().collect();
        // (Three numbers at the start are a price with its low and high; anything else after the first word is the
        // command's own talk, as before.)
        if w.len() >= 3 && kas(w[1]).is_ok() && kas(w[2]).is_ok() {
            return three(&w, "--price-cmd");
        }
        let p = kas(w.first().ok_or("--price-cmd printed nothing")?).map_err(|x| format!("--price-cmd: {x}")).and_then(limit)?;
        return Ok((p, p, p));
    }
    let p = limit(price(a, "price")?)?;
    Ok((p, p, p))
}

/// `member run`: a member signs unattended. Every `--grid` DAA (default 100: ten seconds) it signs the feed's price for
/// the signed price at the last whole multiple of the grid, so members that never talk sign the same signed prices, and writes the signed price
/// file into `--dir` (a directory claimants read, or that is synced to them). The node is asked for the DAA score
/// once every `--sync-secs` (default 10) and the clock counts between. When the price source fails nothing is
/// signed: a market without signed prices is closed, not wrong.
pub fn member_run_cmd(a: &Args) -> R<()> {
    a.only(&["market", "token-market", "key", "dir", "price", "price-file", "price-cmd", "grid", "count", "once", "sync-secs", "keep", "lag", "node", "daa", "answer", "lib", "lib-unchecked", "post-max", "epoch-table", "committee", "submit", "out-dir", "no-save", "fee-rate", "post-days", "day-daa", "day-notes", "feed-log", "judge-stake", "judge-key", "answer-max"])?;
    if a.has("day-notes") && (!a.has("post-days") || a.has("day-daa")) {
        return Err("--day-notes writes the day notes of the days --post-days posts, which are days of 864,000 DAA (a day table stands at an hour of a day: no --day-daa)".into());
    }
    if !a.has("answer") && ["lib", "post-max", "epoch-table", "committee", "submit", "post-days", "day-daa", "feed-log", "judge-stake", "judge-key", "answer-max"].iter().any(|f| a.has(f)) {
        return Err("--lib, --post-max, --epoch-table, --committee, --submit, --post-days, --day-daa, --feed-log, --judge-stake, --judge-key and --answer-max are of --answer (the member posts its kept signature of a disputed price, with --post-days of its market's days, and answers a contested charge on its key)".into());
    }
    if a.has("day-daa") && !a.has("post-days") {
        return Err("--day-daa N is the day of --post-days".into());
    }
    let mut node = connect(a)?;
    let m = cmarket_from(a.need("market")?)?.0;
    // (A token's market, docs/DESIGN-TOKEN-LIVE.md 2.3: named by its token, of the position's committee, the market file's;
    // its price the token's log, `tools/feed/kob_token.py`'s `price.txt`. The member signs and answers that market.)
    let mid = match a.get("token-market") {
        Some(h) => {
            let t = hex32(h).map_err(|_| "--token-market HEX: the token's market, 64 hex digits (`position deposit-token` says it)".to_string())?;
            println!("--token-market: the member signs the token's market {} under the committee {} of {} (its feed: the token's log)", &to_hex(&t)[..16], &to_hex(&m.committee_id)[..16], a.need("market")?);
            t
        }
        None => m.id(),
    };
    let key_path = a.need("key")?;
    let k = keys::load(std::path::Path::new(key_path))?;
    let kp = secp256k1::Keypair::from_seckey_slice(&secp256k1::Secp256k1::new(), &k.secret).map_err(e)?;
    let dir = PathBuf::from(a.get("dir").unwrap_or("kpf-out/signed-prices"));
    let (grid, lag, keep) = (int_or(a, "grid", crate::reserve_cmds::GRID_DAA)?, int_or(a, "lag", 20)?, int_or(a, "keep", 200)?);
    if grid < 10 || lag < 0 || keep < 1 {
        return Err("--grid is at least 10 DAA, --lag at least 0, --keep at least 1".into());
    }
    // (The length of its market's days, where it posts them: their signatures are kept until posted and seen.)
    let day_len = if a.has("post-days") { Some(int_or(a, "day-daa", kpf_protocol::options::DAY_DAA)?) } else { None };
    // (Step 1: the tool states at the times of a grid of `GRID_DAA` alone, and a disputed price is answered only by a
    // citation of the statement's own time: a member's grid divides it, or the member signs times nobody states at
    // and not those that are stated at. Z2.)
    if crate::reserve_cmds::GRID_DAA % grid != 0 {
        return Err(format!("REFUSED: --grid {grid} does not divide {}, the grid every statement of the tool is of: the member would not sign the times a disputed price is answered at", crate::reserve_cmds::GRID_DAA));
    }
    if !(a.has("price") || a.has("price-file") || a.has("price-cmd")) {
        return Err("give the feed: --price-file FILE, --price-cmd COMMAND or --price P".into());
    }
    let count = if a.has("once") { 1 } else { int_or(a, "count", 0)? };
    let sync = int_or(a, "sync-secs", 10)?.max(10) as u64;
    let live = node.is_some();
    if !live && !a.has("daa") {
        return Err("give --node URL (the DAA score is read once a --sync-secs), or --daa N for a trial without a clock".into());
    }
    let mut base = now(a, &mut node)? as i64;
    let mut at = std::time::Instant::now();
    let key8 = to_hex(&kp.x_only_public_key().0.serialize())[..8].to_string();
    println!("member {key8}…: signing market {} every {grid} DAA into {}; the node is asked once every {sync} s", &to_hex(&mid)[..16], dir.display());
    // (Form P, docs/RESEARCH-COMMITTEE-ONCHAIN.md 7.2 item 1: `--answer`, the member posts its kept signature of a price
    // the dispute of a library it serves asks; it listens to the two dispute scripts' addresses between grid times.)
    let answer = if a.has("answer") { Some(answer_of(a, &m, mid, key_path, &kp, &dir, live)?) } else { None };
    // (Live run 37: the answers run in a thread of their own, on a connection of their own, so that a long answer round
    // never passes a grid time over; the signer keeps its clock alone.)
    let answer_net = network(a)?;
    let stop = std::sync::atomic::AtomicBool::new(false);
    let (mut signed, mut failed, mut late, mut rounds, mut last) = (0i64, 0i64, 0i64, 0i64, -1i64);
    // (A test's node is of its own thread: there the answers run in the signer's thread, after each signature.)
    let (answer, inline) = if crate::node::has_test_wire() { (None, answer) } else { (answer, None) };
    std::thread::scope(|sc| -> R<()> {
    if let Some(mb) = answer {
        let stop = &stop;
        sc.spawn(move || {
            // (Connections of the thread's own: a node's transport stays in the thread that made it. Decision 137: the
            // requests on one that listens to nothing, the dispute scripts' addresses listened to on another; either
            // that fails is let go and opened anew, and a round is never lost to the other's frames.)
            let (mut req, mut ears): (N, N) = (None, None);
            let mut listened: Option<Vec<String>> = None;
            loop {
                answer_turn(a, &mb, &mut req);
                if stop.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                // (No later than the epoch's end: it is rolled at the boundary, decision 351 of docs/DESIGN-STAKE-CAP.md.)
                let wait = mb.epoch_ends.get().map(|t| t.saturating_duration_since(std::time::Instant::now()).max(std::time::Duration::from_millis(200))).unwrap_or(std::time::Duration::from_secs(5)).min(std::time::Duration::from_secs(5));
                // (Behind in what it reads: on at once.)
                let wait = if mb.behind.get() { std::time::Duration::from_millis(200) } else { wait };
                if ears.is_none() {
                    ears = own_connection(a).unwrap_or(None);
                    listened = dispute_listen(true, &mut ears, answer_net);
                }
                match (&listened, ears.as_mut()) {
                    (Some(addrs), Some(n)) => {
                        if !wait_disputes(n, addrs, wait) {
                            (ears, listened) = (None, None);
                        }
                    }
                    _ => std::thread::sleep(wait),
                }
            }
        });
    }
    // (DAA a thousand seconds the clock counts between two readings of the node.)
    let mut rate: i64 = 9_500;
    // (Live run 37: where the connection listens to the DAA score, the clock is the score notified, never ahead of the
    // chain; the estimate below is for a node that does not notify it. A test's node keeps the estimate.)
    let listening = live && !crate::node::has_test_wire() && node.as_mut().is_some_and(|n| n.t.subscribe(&[crate::node::Scope::Daa]).is_ok());
    loop {
        if live && !listening && at.elapsed().as_secs() >= sync {
            let fresh = match now(a, &mut node) {
                Ok(d) => d as i64,
                Err(x) => {
                    signer_again(a, &mut node, false, x)?;
                    now(a, &mut node)? as i64
                }
            };
            // (Live run 37: the score ran at twelve a second for minutes, and every member, counting 9.5, passed the
            // same grid times over at each reading. The rate is measured between two readings and counted 5 % below it,
            // never below 9.5 nor above 20 a second.)
            let ms = at.elapsed().as_millis() as i64;
            if ms > 0 && fresh > base {
                rate = ((fresh - base) * 1_000_000 / ms * 95 / 100).clamp(9_500, 20_000);
            }
            base = fresh;
            at = std::time::Instant::now();
        }
        // Between two readings of the node the score is counted at `rate`, 5 % below the rate measured and at least 9.5 DAA a
        // second (review C8, C8-F4; live run 6 measured 9.95): a signed price is signed `lag` DAA after its time and never
        // before it, and a signed price of the future is one a charge can call false.
        let heard = node.as_mut().filter(|_| listening).map(|n| n.check_network());
        let est = match heard {
            Some(Ok(d)) => d as i64,
            Some(Err(x)) => {
                signer_again(a, &mut node, true, x)?;
                node.as_mut().ok_or("no node")?.check_network()? as i64
            }
            None if live => base + (at.elapsed().as_millis() as i64) * rate / 1_000_000,
            None => base,
        };
        let t0 = ((est - lag) / grid) * grid;
        // (Review IR13, IR13-9: a loop begun late in a grid time signed the feed of then as the price of its time. A time is
        // signed only within SIGN_LATE of its lag; later, it is passed over and the next one waited for.)
        if t0 > last && t0 >= 0 && live && est - t0 > lag + SIGN_LATE {
            last = t0;
            rounds += 1;
            late += 1;
            println!("NOT SIGNED for DAA {t0}: the present is {} DAA after it, beyond the lag of {lag} and {SIGN_LATE} more: a price is signed at its time, never later (the next grid time is signed)", est - t0);
        } else if t0 > last && t0 >= 0 {
            last = t0;
            rounds += 1;
            // (The kept file names the market: one key's two markets in one folder overwrote each other's, IR13-9.)
            let out = dir.join(crate::posts::kept_name(t0, &kp.x_only_public_key().0.serialize(), &mid));
            match feed_price(a).and_then(|p| sign_and_write_of(key_path, &kp, &m.committee_id, &mid, t0, p, Some(out), false)) {
                Ok((t, out)) => {
                    signed += 1;
                    println!("signed: {} KAS at DAA {t0}   {}", fmt_kas(t.price as i128), out.display());
                }
                Err(x) => {
                    failed += 1;
                    println!("NOT SIGNED for DAA {t0}: {x}");
                }
            }
            // Old signed prices of this key leave the directory (a statement uses a signed price within the market's lateDaa).
            // (Decision 138: a day of its market, with --post-days, stays until the member's post of it is seen in the
            // chain (its mark), within the day table's life; the marks leave after that life.)
            let life = kpf_protocol::options::DAY_TABLE_LIFE;
            if let Ok(rd) = std::fs::read_dir(&dir) {
                for f in rd.flatten() {
                    let name = f.file_name().to_string_lossy().into_owned();
                    let old = name.strip_prefix("price-").and_then(|r| r.strip_suffix(&format!("-{key8}-{}.json", &to_hex(&mid)[..8])).or_else(|| r.strip_suffix(&format!("-{key8}.json")))).and_then(|n| n.parse::<i64>().ok()).filter(|n| *n < t0 - keep * grid);
                    let day_owed = |n: i64| day_len.is_some_and(|len| kpf_protocol::options::is_day_of(&mid, n, len)) && n + life > t0 && !crate::posts::day_seen_mark(&dir, n, &mid).exists();
                    let mark_old = name.strip_prefix("day-post-").and_then(|r| r.strip_suffix(&format!("-{}.seen", &to_hex(&mid)[..8]))).and_then(|n| n.parse::<i64>().ok()).is_some_and(|n| n + life <= t0);
                    if old.is_some_and(|n| !day_owed(n)) || mark_old {
                        let _ = std::fs::remove_file(f.path());
                    }
                }
            }
        }
        if let Some(mb) = &inline {
            match crate::posts::answer_round(mb, &mut node, est.max(0) as u64) {
                Ok(r) if r.posts > 0 => println!("posted: {} post(s), {} record(s)", r.posts, r.records),
                Ok(_) => {}
                Err(x) => println!("NOT ANSWERED this round: {x}"),
            }
        }
        if count > 0 && rounds >= count {
            break;
        }
        if live {
            let next = t0 + grid + lag;
            match node.as_mut() {
                // (The score notified reaches the next grid time and its lag; a minute at the most, then the loop again.)
                Some(n) if listening => {
                    if let Err(x) = n.wait_daa(std::time::Duration::from_secs(60), &mut |d| d as i64 >= next) {
                        signer_again(a, &mut node, true, x)?;
                    }
                }
                _ => std::thread::sleep(std::time::Duration::from_millis((((next - est).max(1)) as u64 * 100).min(sync * 1000))),
            }
        } else {
            base += grid;
        }
    }
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    Ok(())
    })?;
    println!("{signed} signed price(s) signed, {failed} not signed{}", if late > 0 { format!(", {late} passed over (begun too late in its grid time)") } else { String::new() });
    if signed == 0 && late == 0 {
        return Err("no signed price was signed".into());
    }
    Ok(())
}

/// How late after its lag `member run` still signs a grid time (review IR13, IR13-9): three seconds.
const SIGN_LATE: i64 = 30;

/// What `member run --answer` answers with: its libraries (`--lib GENESIS-tx.json`, each checked), its budget (`--post-max`
/// KAS a day, 30 by default), the epoch tables given and the committee's file it rolls (`--committee`).
fn answer_of<'a>(a: &'a Args, m: &'a CMarket, market: [u8; 32], key_path: &'a str, kp: &secp256k1::Keypair, dir: &std::path::Path, live: bool) -> R<crate::posts::Member<'a>> {
    if !live {
        return Err("--answer reads the disputes and posts at the node: give --node URL".into());
    }
    let mut libs = vec![];
    for l in a.all("lib") {
        let mut b = a.with_only(&["lib-unchecked"]);
        b.set("lib", l);
        libs.push(crate::bilateral_cmds::lib_of(&b)?);
    }
    if libs.is_empty() {
        return Err("--answer: give --lib GENESIS-tx.json, once for each library whose disputes the member answers".into());
    }
    let net = network(a)?;
    let mut tables = vec![];
    for f in a.all("epoch-table") {
        let mut b = a.with_only(&[]);
        b.set("epoch-table", f);
        tables.push(epoch_table_of(&b, "epoch-table", &mut None, net)?);
    }
    let post_max = if a.has("post-max") { kas(a.need("post-max")?)? } else { crate::posts::POST_MAX };
    let mut keys = kpf_protocol::tx::KeySet::new();
    let key = keys.add_keypair(*kp);
    println!("--answer: the disputes of {} librar{} read at the node; a disputed price of this market at a time this member kept a signature of is posted once, at most {} KAS of posts a day{}", libs.len(), if libs.len() == 1 { "y" } else { "ies" }, fmt_kas(post_max as i128), if a.has("submit") { "" } else { " (a dry run: add --submit)" });
    // (Decision 349 of docs/DESIGN-STAKE-CAP.md: a charge on this key that is contested is answered.)
    let mut signs = kpf_protocol::tx::KeySet::new();
    signs.add_keypair(*kp);
    for f in a.all("judge-key") {
        let s = keys::load(std::path::Path::new(f))?;
        signs.add_keypair(secp256k1::Keypair::from_seckey_slice(&secp256k1::Secp256k1::new(), &s.secret).map_err(e)?);
    }
    let defender = crate::bwatch::Defender::of(a, net, dir, key_path, key, signs, market, a.get("feed-log").map(|f| f.split_once('=').map_or(f, |(_, x)| x)))?;
    if !a.has("judge-stake") || !a.has("feed-log") {
        println!("--answer: a charge on this member's key that somebody contests is alarmed and NOT answered: give --judge-stake FILE (aged judge stake of this key's or of a --judge-key's) and --feed-log FILE (the feed's own log, by which the loop judges what the key signed)");
    }
    // (Options, step O0: docs/DESIGN-OPTIONS.md 2.8, 1 and 8.2, 2.)
    let days = if a.has("post-days") {
        let len = int_or(a, "day-daa", kpf_protocol::options::DAY_DAA)?;
        if !kpf_protocol::options::day_len_ok(len) {
            return Err(format!("--day-daa is a multiple of {} DAA (24 grid times of 100): {len} is not", kpf_protocol::options::DAY_LEN_STEP));
        }
        println!("--post-days: at each grid time that is a day of this market (its hour {}: D mod {len} = {}{}), its kept signature of that time is posted unasked, once, within --post-max (docs/DESIGN-OPTIONS.md 2.8, 1)", kpf_protocol::options::market_hour(&market), kpf_protocol::options::day_offset(&market, len), if len == kpf_protocol::options::DAY_DAA { "" } else { "; a SHORTER DAY of a measurement on testnet-10, of no series" });
        Some(len)
    } else {
        None
    };
    Ok(crate::posts::Member { a, net, key_path, keys, key, m, market, dir: dir.to_path_buf(), libs, post_max: post_max as u64, tables: std::cell::RefCell::new(tables), committee: std::cell::RefCell::new(a.get("committee").map(str::to_owned)), change: std::cell::RefCell::new(vec![]), days, told: std::cell::RefCell::new(std::collections::HashSet::new()), notes: a.has("day-notes"), defender, epoch_ends: std::cell::Cell::new(None), behind: Default::default() })
}

const KAS_ONE: i64 = 100_000_000;

/// The dispute scripts' addresses listened to (`UtxosChanged`), where the member answers and the node notifies them.
fn dispute_listen(answer: bool, node: &mut N, net: Network) -> Option<Vec<String>> {
    let n = node.as_mut().filter(|_| answer)?;
    let addrs = crate::posts::dispute_addresses(net);
    let scopes: Vec<crate::node::Scope> = addrs.iter().map(|x| crate::node::Scope::Utxos(x.clone())).collect();
    match n.t.subscribe(&scopes) {
        Ok(()) => Some(addrs),
        Err(x) => {
            println!("the node does not notify outputs ({x}): disputes are read at each grid time");
            None
        }
    }
}

/// Waits `wait` at the most, or until the outputs of a dispute script's address change (a dispute, or its end). `false`
/// where the connection failed meanwhile (the rest of the wait slept: the caller opens another).
fn wait_disputes(n: &mut crate::node::Node<WsTransport>, addrs: &[String], wait: std::time::Duration) -> bool {
    let began = std::time::Instant::now();
    let failed = |began: std::time::Instant| {
        std::thread::sleep(wait.saturating_sub(began.elapsed()));
        false
    };
    let Ok(h) = n.t.heard() else { return failed(began) };
    let mut mark = h.utxo_seq;
    loop {
        let left = wait.saturating_sub(began.elapsed());
        if left.is_zero() {
            return true;
        }
        if n.t.next_note(left.min(std::time::Duration::from_secs(1))).is_err() {
            return failed(began);
        }
        let Ok(h) = n.t.heard() else { return failed(began) };
        let (touched, blind) = h.since(mark);
        mark = h.utxo_seq;
        if blind || touched.iter().any(|x| addrs.contains(x)) {
            return true;
        }
    }
}

/// The signer's connection failed (decision 137): a fresh one, its DAA score listened to again where it was (`listening`);
/// the error where none opens.
fn signer_again(a: &Args, node: &mut N, listening: bool, x: String) -> R<()> {
    println!("the signer's connection to the node failed ({x}): a fresh one");
    let mut n = own_connection(a)?.ok_or(x)?;
    if listening {
        n.t.subscribe(&[crate::node::Scope::Daa])?;
    }
    *node = Some(n);
    Ok(())
}

/// A connection of its own to the node of `--node` (never the one this thread keeps for its commands), its network
/// checked; none without `--node`.
fn own_connection(a: &Args) -> R<N> {
    let Some(url) = a.get("node") else { return Ok(None) };
    let mut n = crate::node::Node::new(WsTransport::connect(url)?);
    n.check_network()?;
    Ok(Some(n))
}

/// Whether a round's failure is its connection's (a frame over the connection's limit, no answer, the node gone): the
/// connection is let go.
fn connection_failed(x: &str) -> bool {
    ["Space limit", "Message too long", "did not answer", "closed the connection", "cannot connect", "Connection", "IO error"].iter().any(|w| x.contains(w))
}

/// One round of a member's answers (decision 137) on the connection `req` of the answers alone, opened where it is none:
/// the present, then `posts::answer_round`. Where the round failed on its connection (`connection_failed`), or the
/// connection does not answer after it, the connection is let go and the round run once more at once on a fresh one: a
/// reply or a notification over the connection's limit costs a connection, never the round (live, 17 December 2026:
/// three members' answer rounds failed every round on "Message too long", and their day posts were never sent).
fn answer_turn(a: &Args, mb: &crate::posts::Member, req: &mut N) {
    for attempt in 0..2 {
        if req.is_none() {
            match own_connection(a) {
                Ok(n) => *req = n,
                Err(x) => return println!("NOT ANSWERED this round: the node ({x})"),
            }
        }
        let r = now(a, req).map_err(|x| format!("the node's present ({x})")).and_then(|present| crate::posts::answer_round(mb, req, present));
        let broke = match &r {
            Ok(r) => {
                if r.posts > 0 {
                    println!("posted: {} post(s), {} record(s)", r.posts, r.records);
                }
                false
            }
            Err(x) => {
                println!("NOT ANSWERED this round: {x}");
                connection_failed(x)
            }
        };
        if !broke && req.as_mut().is_some_and(|n| n.check_network().is_ok()) {
            return;
        }
        *req = None;
        if attempt == 0 {
            println!("the answers' connection to the node failed: let go, and the round run again on a fresh one");
        }
    }
}

/// `price sign`: a member signs its price for a signed price of a market. Offline with `--t0`; with `--node` the signed price is the
/// node's present DAA (one query).
pub fn price_sign_cmd(a: &Args) -> R<()> {
    a.only(&["market", "price", "t0", "key", "out", "node", "daa", "second-price"])?;
    let mut node = connect(a)?;
    let m = cmarket_from(a.need("market")?)?.0;
    let k = keys::load(std::path::Path::new(a.need("key")?))?;
    let kp = secp256k1::Keypair::from_seckey_slice(&secp256k1::Secp256k1::new(), &k.secret).map_err(e)?;
    let present = if a.has("daa") || node.is_some() { Some(now(a, &mut node)? as i64) } else { None };
    let t0 = if a.has("t0") { int(a, "t0")? } else { present.ok_or("give --t0 DAA, or --node / --daa for the present")? };
    // A member signs no signed price of the future: the epoch table refuses one, and a signed future price is a statement waiting to be made.
    if present.is_some_and(|n| t0 > n) {
        return Err(format!("REFUSED: the time {t0} lies after the present DAA {}: a member signs what the feed was, not what it will be", present.unwrap_or(0)));
    }
    let p = price(a, "price")?;
    // Review C2 (C2-F4): a price above the market's priceMax is signed as it is (a pair counts it as priceMax); only
    // the epoch table's own limit bounds it.
    if p < 0 || p > PRICE_LIMIT {
        return Err(format!("the price is outside [0, {}] KAS, the most an epoch table attests", fmt_kas(PRICE_LIMIT as i128)));
    }
    if p > m.p.price_max {
        println!("note: {} KAS is above this market's priceMax ({} KAS): a pair counts it as priceMax", fmt_kas(p as i128), fmt_kas(m.p.price_max as i128));
    }
    let out = a.get("out").map(PathBuf::from);
    let (t, out) = sign_and_write(a.need("key")?, &kp, &m, t0, p, out, a.has("second-price"))?;
    println!("signed: {} KAS at DAA {t0} for market {} by {}", fmt_kas(p as i128), &to_hex(&m.id())[..16], to_hex(&t.key));
    println!("written     {}", out.display());
    println!("A member signs one price a signed price. Two prices for one time are proof against the member: anyone slashes its stake with them (`member forfeit`).");
    Ok(())
}

/// The attestation a command presents: the signed prices given with `--signed-price` (one file a member), for the time `--t0` (default:
/// the signed price of the first file).
fn attestation(a: &Args, m: &CMarket, epoch_table: &OLive<EpochTable>) -> R<Attestation> {
    let files = a.all("signed-price");
    if files.is_empty() {
        return Err("give the members' signed prices: --signed-price FILE (once a member; `price sign` writes them)".into());
    }
    let signed_prices: Vec<SignedPrice> = files.iter().map(|f| price_from(f, &m.committee_id, &m.id())).collect::<R<_>>()?;
    let t0 = int_or(a, "t0", signed_prices[0].t0)?;
    let rid = epoch_table.id.map(|h| h.as_bytes()).unwrap_or([0; 32]);
    if rid != m.committee_id {
        return Err("REFUSED: the epoch table is not of this market's committee".into());
    }
    let att = Attestation::collect(&epoch_table.s, &rid, &m.id(), t0, &signed_prices).map_err(|x| {
        let signed: i64 = epoch_table.s.members.iter().filter(|s| signed_prices.iter().any(|t| t.key == s.key && t.t0 == t0)).map(|s| s.weight).sum();
        format!("no price: {x} (the epoch table serves signed prices [{}, {}); members holding {} KAS signed the time {t0}, and a price needs {} KAS within {} % of it)", epoch_table.s.from, epoch_table.s.until, fmt_kas(signed as i128), fmt_kas(epoch_table.s.quorum() as i128), epoch_table.s.spread_bps as f64 / 100.0)
    })?;
    println!("attested: {} KAS at DAA {t0}: {} members signed within {} % of it; a statement with it must land by DAA {} ({} after the signed price)", fmt_kas(att.p as i128), att.bits.count_ones(), epoch_table.s.spread_bps as f64 / 100.0, t0 + m.p.late_daa, secs(m.p.late_daa));
    Ok(att)
}

/// `price check`: what price a set of signed prices attests on an epoch table, without building anything.
pub fn price_check_cmd(a: &Args) -> R<()> {
    a.only(&["market", "epoch-table", "signed-price", "t0", "node"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let m = cmarket_from(a.need("market")?)?.0;
    let t = epoch_table_of(a, "epoch-table", &mut node, net)?;
    attestation(a, &m, &t).map(|_| ())
}

// ---------------------------------------------------------------- markets

/// A market file: the block (216 bytes, hex), its id, the parameters in plain form, and the committee's genesis facts.
fn cmarket_json(m: &CMarket, gen: Option<&Genesis>) -> Value {
    let p = &m.p;
    let mut v = json!({
        "format": "kpf-committee-market/1",
        "id": to_hex(&m.id()),
        "block": to_hex(&m.bytes()),
        "committeeId": to_hex(&m.committee_id),
        "feedHash": to_hex(&m.feed_hash),
        "pair": {
            "termDaa": p.term, "scale": p.scale, "priceMax": p.price_max, "mmrBps": p.mmr_bps, "gBps": p.g_bps, "liqFeeBps": p.liq_fee_bps,
            "keeperFeeMin": p.keeper_fee_min, "minSize": p.min_size, "carrier": p.carrier, "idleDaa": p.idle_daa, "graceDaa": p.grace_daa,
            "lateDaa": p.late_daa, "quietDaa": p.quiet_daa,
        },
    });
    if let Some(g) = gen {
        v["committee"] = g.to_json();
    }
    v
}

/// The market of a market file (decoded from its block, the id checked) and its committee's genesis facts when it has them.
/// A market file as a co-signer's reference (review C15, C15-F2): the market of a file that carries its committee's
/// genesis facts, as `market check` reads them. A file without them says nothing of how the committee began.
pub(crate) fn checked_market(path: &str) -> R<CMarket> {
    match cmarket_from(path)? {
        (m, Some(_)) => Ok(m),
        (_, None) => Err(format!("REFUSED: {path} carries no genesis facts of its committee: it is not a market file one has checked (`market check`), and a committee that did not begin empty can hold forged epoch tables")),
    }
}

/// Whether a position is what `legacy x-open` and `legacy x-swap` write for the markets given (review C15, C15-F1): each leg in one
/// of them with that market's scale and price limit, and the terms the more careful of its markets' (`terms_of`). An
/// position may carry any terms its script accepts; a co-signer holding the market files accepts these alone.
pub(crate) fn position_of_markets(x: &Cross, known: &[CMarket]) -> Result<(), String> {
    let mut ms = vec![];
    for (i, l) in x.legs.iter().enumerate().filter(|(_, l)| l.size > 0) {
        let m = known.iter().find(|m| m.id() == l.market && m.committee_id == l.committee).ok_or(format!("leg {} is priced in a market that is none of those given", i + 1))?;
        if l.scale != m.p.scale || l.price_max != m.p.price_max {
            return Err(format!("leg {} does not carry its market's scale and price limit", i + 1));
        }
        ms.push(m);
    }
    let want = terms_of(ms.first().ok_or("the position has no leg")?, ms.get(1).copied());
    if x.t != want {
        return Err(format!("its terms are not those of its markets: it carries {:?} and its markets give {:?}", x.t, want));
    }
    Ok(())
}

/// The epoch of the committee of the market file `path`, where the file carries the committee's genesis facts.
pub(crate) fn committee_epoch_of(path: &str) -> Option<i64> {
    cmarket_from(path).ok().and_then(|(_, g)| g).map(|g| g.p.epoch)
}

pub(crate) fn cmarket_from(path: &str) -> R<(CMarket, Option<Genesis>)> {
    let v = read_json(path)?;
    let block = from_hex(v.get("block").and_then(Value::as_str).ok_or(format!("{path}: no `block`"))?).map_err(e)?;
    let m = CMarket::decode(&block).map_err(|x| format!("{path}: {x}"))?;
    if let Some(id) = v.get("id").and_then(Value::as_str) {
        if hex32(id)? != m.id() {
            return Err(format!("{path}: the `id` is not the block's id (blake3 of its body)"));
        }
    }
    if v.get("pair").is_some() && cmarket_json(&m, None)["pair"] != v["pair"] {
        return Err(format!("{path}: the plain parameters differ from the block's: the block is what the contracts read"));
    }
    let gen = match v.get("committee") {
        Some(r) => {
            let g = Genesis::from_json(r).map_err(|x| format!("{path}: {x}"))?;
            if g.id().as_bytes() != m.committee_id {
                return Err(format!("{path}: REFUSED: the market names another committee than the genesis facts give"));
            }
            Some(g)
        }
        None => None,
    };
    Ok((m, gen))
}

/// What a market's terms mean, in the words of docs/GLOSSARY.md (docs/LIVE-35.md, its seventh note: `market check` spoke
/// of claims and pairs, the words of the earlier families).
fn market_words(m: &CMarket) -> String {
    let p = &m.p;
    format!(
        "Prices come only from epoch tables of the committee {}: its members sign a price where a statement is disputed, and a disputed price is answered by the signatures of its quorum and nothing else.\n\
         A statement lands within the max delay, {} DAA ({}), of its time; the tolerance is {} % (how far a stated price may sit from the committee's).\n\
         The maintenance margin is {} %; the liquidation fee is {} % of the notional (at least {} KAS), the liquidator's.\n\
         Of the earlier families alone (`kpf legacy`): a position's term of {} DAA ({}), closed at its entry {} DAA ({}) after a term nobody renewed, a liquidation cured within {} DAA ({}), and a fallback close after {} DAA ({}) of the committee's silence.\n\
         What a quorum that lies can take is every position of the market whose other side is its accomplice: check the committee (`committee show`).\n",
        to_hex(&m.committee_id),
        p.late_daa,
        secs(p.late_daa),
        p.g_bps as f64 / 100.0,
        p.mmr_bps as f64 / 100.0,
        p.liq_fee_bps as f64 / 100.0,
        fmt_kas(p.keeper_fee_min as i128),
        p.term,
        secs(p.term),
        p.idle_daa,
        secs(p.idle_daa),
        p.grace_daa,
        secs(p.grace_daa),
        p.quiet_daa,
        secs(p.quiet_daa)
    )
}

/// Review C2 (C2-F1): whoever builds a claim chooses the price within the committee's spread of what a quorum signed, and
/// the market's g is what absorbs that. The pair refuses an epoch table whose spread leaves g no margin; so does the tool.
fn spread_or_refuse(m: &CMarket, r: &CommitteeParams) -> R<()> {
    if m.spread_ok(r.spread_bps) {
        // Review C6 (C6-N2): a committee whose members cannot be slashed for a false price is said to be one here too.
        for w in charge_warnings(r) {
            println!("WARNING: {w}");
        }
        return Ok(());
    }
    Err(format!(
        "REFUSED: the committee's spread is {} % and the market's tolerance {} %: the tolerance must be at least {} times the spread (a stater chooses the price within the spread, and the tolerance is what that may cost a side); no epoch table of this committee prices this market",
        r.spread_bps as f64 / 100.0,
        m.p.g_bps as f64 / 100.0,
        SPREAD_MARGIN
    ))
}

/// Parameters inside the contracts' bounds that still make a poor market (review C1, C1-N1; review C2, C2-N1).
fn market_warnings(m: &CMarket, r: &CommitteeParams) -> Vec<String> {
    let p = &m.p;
    let mut w = vec![];
    if p.quiet_daa * 4 >= p.term {
        w.push(format!("the fallback period (--fallback-daa, {}) is a quarter of the term or more: in the earlier families renewals alone keep every entry out", p.quiet_daa));
    }
    if p.mmr_bps <= p.g_bps {
        w.push(format!("the maintenance margin ({} %) is not above the tolerance ({} %): a side can be bankrupt before it can be liquidated", p.mmr_bps as f64 / 100.0, p.g_bps as f64 / 100.0));
    }
    if p.late_daa > r.exit {
        w.push(format!("the max delay ({}) is longer than the committee's unbonding time ({}): a member's stake is released while its signed prices can still answer statements", p.late_daa, r.exit));
    }
    if p.keeper_fee_min > p.carrier {
        w.push("the liquidation fee's least is above the carrier: liquidating in the smallest parts pays more than the fee's rate".into());
    }
    if p.idle_daa == 0 {
        w.push("--idle-daa is 0: in the earlier families a position closes at its entry the moment its term ends".into());
    }
    if p.late_daa < 30 {
        w.push(format!("the max delay is {} ({}): a statement must be signed, built and accepted within that of its time", p.late_daa, secs(p.late_daa)));
    }
    // (Review T31-14: statements are of the members' grid, a multiple of 100 DAA, and an acceptance takes thirty to
    // fifty.)
    if (30..100).contains(&p.late_daa) {
        w.push(format!("the max delay is {} ({}): a statement is of a time of the members' grid (a multiple of 100 DAA) and is accepted thirty to fifty DAA after it is sent: below 100 it seldom lands in time", p.late_daa, secs(p.late_daa)));
    }
    if p.late_daa > 600 {
        w.push(format!("the max delay is {} ({}): a stater chooses among every signed price of that long", p.late_daa, secs(p.late_daa)));
    }
    if p.grace_daa == 0 {
        w.push("--grace-daa is 0: in the earlier families a liquidation is final in the block after it lands; the liquidated side cannot cure".into());
    }
    if r.spread_bps == 0 {
        w.push("the committee's spread is 0: a price needs a quorum to have signed the very same number".into());
    }
    if r.quorum_bps < 6_667 {
        w.push(format!("the committee's quorum is {} %: less than two thirds of the weight dictates every price", r.quorum_bps as f64 / 100.0));
    }
    if r.epoch < 600 {
        w.push(format!("the committee's epochs are {} DAA ({}): somebody must roll that often", r.epoch, secs(r.epoch)));
    }
    w
}

/// `market create`: a market block from a committee file and a feed definition (testnet defaults, each overridable).
pub fn market_cmd(a: &Args) -> R<()> {
    a.only(&["committee", "feed", "out", "term-daa", "scale", "price-max", "index", "mmr-bps", "tolerance-bps", "liquidation-fee-bps", "keeper-fee-min", "min-size", "carrier", "idle-daa", "grace-daa", "max-delay", "fallback-daa", "from", "force"])?;
    if a.has("from") {
        return market_moved_cmd(a);
    }
    let gen = Genesis::from_json(&read_json(a.need("committee")?)?)?;
    let feed = std::fs::read(a.need("feed")?).map_err(|x| format!("--feed: {x}"))?;
    let d = CMarket::testnet(gen.id().as_bytes(), feed_hash_of(&feed));
    let amt = |name: &str, dv: i64| -> R<i64> { if a.has(name) { kas(a.need(name)?) } else { Ok(dv) } };
    let m = CMarket {
        committee_id: d.committee_id,
        feed_hash: d.feed_hash,
        p: CParams {
            term: int_or(a, "term-daa", d.p.term)?,
            scale: int_or(a, "scale", d.p.scale)?,
            price_max: price_max_of(a, d.p.price_max)?,
            mmr_bps: int_or(a, "mmr-bps", d.p.mmr_bps)?,
            g_bps: int_or(a, "tolerance-bps", d.p.g_bps)?,
            liq_fee_bps: int_or(a, "liquidation-fee-bps", d.p.liq_fee_bps)?,
            keeper_fee_min: amt("keeper-fee-min", d.p.keeper_fee_min)?,
            min_size: int_or(a, "min-size", d.p.min_size)?,
            carrier: amt("carrier", d.p.carrier)?,
            idle_daa: int_or(a, "idle-daa", d.p.idle_daa)?,
            grace_daa: int_or(a, "grace-daa", d.p.grace_daa)?,
            late_daa: int_or(a, "max-delay", d.p.late_daa)?,
            quiet_daa: int_or(a, "fallback-daa", kpf_protocol::no_price::QUIET_LEAST)?,
        },
    };
    // (Q, docs/DESIGN-SILENCE.md decision 150: a day by default, a day at the least in the scripts; above thirty days
    // refused unless --force.)
    if m.p.quiet_daa > 30 * kpf_protocol::no_price::QUIET_LEAST && !a.has("force") {
        return Err(format!("REFUSED: --fallback-daa {}: Q above thirty days holds every exit of a position under a silent committee that long (docs/DESIGN-SILENCE.md, decision 150). --force writes it", m.p.quiet_daa));
    }
    m.check().map_err(|x| format!("the parameters fail the contracts' bounds: {x}"))?;
    spread_or_refuse(&m, &gen.p)?;
    let out = PathBuf::from(a.get("out").unwrap_or("kpf-out/committee-market.json"));
    let mut v = cmarket_json(&m, Some(&gen));
    if a.has("index") {
        v["index"] = Value::from(price(a, "index")?);
    }
    write_json(&out, &v)?;
    println!("market id   {}", to_hex(&m.id()));
    println!("feed hash   {}", to_hex(&m.feed_hash));
    println!("written     {}", out.display());
    print!("{}", market_words(&m));
    for w in market_warnings(&m, &gen.p) {
        println!("WARNING: {w}");
    }
    if let Some(w) = limit_warning(out.to_str().unwrap_or("")) {
        println!("WARNING: {w}");
    }
    Ok(())
}

/// Where a market's book moved (docs/DESIGN-OPTIONS.md 10, "Before O2, the migration"; review R2, N4): the market file
/// `market create --from` wrote for the same terms on another committee, as the old market's file names it (`movedTo`).
pub(crate) struct Moved {
    pub(crate) file: String,
    pub(crate) id: [u8; 32],
    pub(crate) committee: [u8; 32],
}

/// The new book of the market file `path`, where `market create --from` moved its book (`None`: it did not).
pub(crate) fn book_moved(path: &str) -> R<Option<Moved>> {
    let v = read_json(path)?;
    let Some(m) = v.get("movedTo") else { return Ok(None) };
    let s = |k: &str| m.get(k).and_then(Value::as_str).ok_or_else(|| format!("{path}: `movedTo` has no `{k}`"));
    Ok(Some(Moved { file: s("file")?.to_string(), id: hex32(s("id")?)?, committee: hex32(s("committeeId")?)? }))
}

/// Refuses a new order on the book of the market file `path` where its book moved (decision 56 of
/// docs/DESIGN-OPTIONS.md): the order goes to the new book; the old book's positions are not moved.
pub(crate) fn book_open(path: &str) -> R<()> {
    match book_moved(path)? {
        Some(m) => Err(format!(
            "REFUSED: the book of {path} moved to {} (market {}, its committee {}: the same terms on the committee that writes day tables, `market create --from`). It takes no new order: place it on the new book. Its positions are not moved; they end as they are, or their sides close them and enter again on the new book where they want them netted with options (docs/DESIGN-OPTIONS.md 10, \"Before O2, the migration\")",
            m.file,
            to_hex(&m.id),
            to_hex(&m.committee)
        )),
        None => Ok(()),
    }
}

/// `market create --from OLD.json --committee NEW.json`: the same market's terms (its feed, its parameters and its
/// index) on another committee, a new book (docs/DESIGN-OPTIONS.md 10, "Before O2, the migration"; decision 56). The new
/// committee writes day tables, so options stand on it and its futures net with them; the old file is marked
/// (`movedTo`), and the tool takes no new order on the old book from then. The members serve both committees until the
/// old book's positions have ended; no position is moved.
fn market_moved_cmd(a: &Args) -> R<()> {
    let from = a.need("from")?;
    for f in ["term-daa", "scale", "price-max", "index", "mmr-bps", "tolerance-bps", "liquidation-fee-bps", "keeper-fee-min", "min-size", "carrier", "idle-daa", "grace-daa", "max-delay", "fallback-daa"] {
        if a.has(f) {
            return Err(format!("REFUSED: --from keeps the old market's terms whole: --{f} is not taken with it (a market of other terms is `market create` without --from)"));
        }
    }
    let (old, _) = cmarket_from(from)?;
    if let Some(m) = book_moved(from)? {
        return Err(format!("REFUSED: the book of {from} moved already, to {} (market {})", m.file, to_hex(&m.id)));
    }
    let gen = Genesis::from_json(&read_json(a.need("committee")?)?)?;
    if gen.id().as_bytes() == old.committee_id {
        return Err("REFUSED: --committee is the old market's own committee: the same terms on the same committee are the same book".into());
    }
    if !gen.p.days() {
        return Err("REFUSED: the new committee writes no day tables (`committee create --days`): a book is moved to the committee options stand on, so that its futures net with them (docs/DESIGN-OPTIONS.md 2.2, S16, 10)".into());
    }
    if let Some(f) = a.get("feed") {
        let feed = std::fs::read(f).map_err(|x| format!("--feed: {x}"))?;
        if feed_hash_of(&feed) != old.feed_hash {
            return Err("REFUSED: --feed is not the feed definition the old market hashes: the same market's terms read the same feed".into());
        }
    }
    let m = CMarket { committee_id: gen.id().as_bytes(), feed_hash: old.feed_hash, p: old.p };
    m.check().map_err(|x| format!("the parameters fail the contracts' bounds: {x}"))?;
    spread_or_refuse(&m, &gen.p)?;
    let out = PathBuf::from(a.get("out").unwrap_or("kpf-out/committee-market.json"));
    if out == PathBuf::from(from) {
        return Err("REFUSED: --out is the old market's file".into());
    }
    let mut v = cmarket_json(&m, Some(&gen));
    let mut ov = read_json(from)?;
    if let Some(i) = ov.get("index") {
        v["index"] = i.clone();
    }
    v["movedFrom"] = json!({ "file": from, "id": to_hex(&old.id()), "committeeId": to_hex(&old.committee_id) });
    write_json(&out, &v)?;
    ov["movedTo"] = json!({ "file": out.display().to_string(), "id": to_hex(&m.id()), "committeeId": to_hex(&m.committee_id) });
    write_json(std::path::Path::new(from), &ov)?;
    println!("market id   {}", to_hex(&m.id()));
    println!("moved from  {} (market {}, committee {})", from, to_hex(&old.id()), to_hex(&old.committee_id));
    println!("written     {}", out.display());
    println!("marked      {from}: its book takes no new order from now (`order place`, `buy` and `sell` on it refused, `book` lists the new one)");
    println!("The same terms on the committee {} (it writes day tables): a new book. No position is moved: those of the old book end as they are, or their sides close them and enter again here where they want them netted with options (docs/DESIGN-OPTIONS.md 10). The members serve both committees until the old book's positions have ended.", to_hex(&m.committee_id));
    print!("{}", market_words(&m));
    for w in market_warnings(&m, &gen.p) {
        println!("WARNING: {w}");
    }
    Ok(())
}

/// How many times its index a market's price limit is when it is listed (the founder's decision 8, 7 December 2026,
/// docs/DESIGN-IR-CORRECTIONS.md: a short leg's keep and a dust leg's ask are counted at the limit, and the testnet's
/// 10^6 KAS a unit made the one the whole reserve and the other 1,000 KAS).
pub(crate) const LIMIT_TIMES_INDEX: i64 = 10;

/// `market create`'s price limit: `--index KAS` (the market's index when it is listed) sets it at ten times the index,
/// and a `--price-max` above that is refused; without `--index`, `--price-max` or the default as before.
fn price_max_of(a: &Args, default: i64) -> R<i64> {
    if !a.has("index") {
        return price_or(a, "price-max", default);
    }
    let index = price(a, "index")?;
    if index <= 0 {
        return Err("--index is the market's index when it is listed: above nothing".into());
    }
    let most = index.checked_mul(LIMIT_TIMES_INDEX).ok_or("--index is beyond what is counted")?;
    let said = price_or(a, "price-max", most)?;
    if said > most {
        return Err(format!("REFUSED: --price-max {} KAS is above ten times the index ({} KAS): a market's price limit is at ten times its index when it is listed (docs/DESIGN-IR-CORRECTIONS.md, decision 8)", fmt_kas(said as i128), fmt_kas(most as i128)));
    }
    Ok(said)
}

/// The founder's decision 8 held to a market file: a warning where its price limit is above ten times the index it
/// says, or where it says no index (a file written before the decision: it may stay, and is said).
pub(crate) fn limit_warning(path: &str) -> Option<String> {
    let v = read_json(path).ok()?;
    let pm = v.get("pair").and_then(|p| p.get("priceMax")).and_then(Value::as_i64)?;
    match v.get("index").and_then(Value::as_i64) {
        Some(i) if i > 0 && pm / LIMIT_TIMES_INDEX > i => Some(format!("the market's price limit, {} KAS a unit, is above ten times its index when listed ({} KAS): a short leg's keep and what a lie on a small leg asks are counted at the limit (decision 8: ten times the index)", fmt_kas(pm as i128), fmt_kas(i as i128))),
        Some(_) => None,
        None => Some(format!("the market file says no index: its price limit, {} KAS a unit, is held to none (decision 8: a market's limit is ten times its index when it is listed; `market create --index KAS`). A short leg behind a reserve keeps its worth at that limit, and a lie on a small leg may ask that much", fmt_kas(pm as i128))),
    }
}

/// `market check`: the wallet's check of a market file: the id is the block's, the feed text is the one hashed, the
/// parameters are within the contracts' bounds, and the committee began empty.
pub fn check_cmd(a: &Args) -> R<()> {
    a.only(&["market", "feed"])?;
    let (m, gen) = cmarket_from(a.need("market")?)?;
    m.check().map_err(|x| format!("REFUSED: the market fails the contracts' bounds: {x}"))?;
    if let Some(f) = a.get("feed") {
        let feed = std::fs::read(f).map_err(|x| format!("--feed: {x}"))?;
        if feed_hash_of(&feed) != m.feed_hash {
            return Err("REFUSED: the feed definition is not the one this market hashes".into());
        }
        println!("OK: the feed definition is the market's");
    }
    match gen {
        Some(g) => {
            g.p.check().map_err(|x| format!("REFUSED: the committee's parameters fail the contract's bounds: {x}"))?;
            spread_or_refuse(&m, &g.p)?;
            println!("OK: the committee id is that of one empty committee ({})", committee_words(&g.p));
            for w in market_warnings(&m, &g.p) {
                println!("WARNING: {w}");
            }
            if let Some(w) = limit_warning(a.need("market")?) {
                println!("WARNING: {w}");
            }
        }
        None => return Err("REFUSED: the market file has no committee genesis facts: its committee cannot be checked (a committee that did not begin empty can hold forged epoch tables)".into()),
    }
    println!("market id   {}", to_hex(&m.id()));
    print!("{}", market_words(&m));
    Ok(())
}

// ---------------------------------------------------------------- orders and the open

/// `legacy c-order`: an order of one side, escrowing its margin, its tip and a carrier.
pub fn order_cmd(a: &Args) -> R<()> {
    only(a, &["market", "side", "size", "limit", "rate", "expiry", "owner", "min-counter-rate", "min-fill", "tip", "active-from", "escrow", "unchecked"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (m, gen) = cmarket_from(a.need("market")?)?;
    // Review C3 (C3-F2): an order escrows into the market its file names; a file `market check` would refuse is refused here.
    match &gen {
        Some(g) => spread_or_refuse(&m, &g.p)?,
        None if a.has("unchecked") => println!("WARNING: --unchecked: the market file has no committee genesis facts; nothing shows its committee began empty"),
        None => return Err("REFUSED: the market file has no committee genesis facts (`market check` refuses it): its committee cannot be checked. --unchecked escrows anyway".into()),
    }
    m.check().map_err(|x| format!("REFUSED: the market fails the contracts' bounds: {x}"))?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let sc = m.p.scale;
    let size = parse_amount(a.need("size")?, sc)?;
    let o = COpen {
        m,
        side: side(a.need("side")?)?,
        owner: match a.get("owner") {
            Some(o) => keys::party(o, net)?,
            None => fk,
        },
        size_left: size,
        limit: price(a, "limit")?,
        my_rate: price(a, "rate")?,
        min_counter_rate: price_or(a, "min-counter-rate", 0)?,
        min_fill: if a.has("min-fill") { parse_amount(a.need("min-fill")?, sc)? } else { size },
        tip: price_or(a, "tip", 0)?,
        active_from: int_or(a, "active-from", 0)?,
        expiry_daa: int(a, "expiry")?,
    };
    if !o.part_ok(size) {
        return Err(format!("REFUSED: no fill can take this order: its size is below the market's minimum or its margin q(size, rate) = {} KAS is below the contracts' part floor of 0.2 KAS", fmt_kas(o.margin_of(size) as i128)));
    }
    if a.has("daa") || node.is_some() {
        let t = now(a, &mut node)? as i64;
        if o.expiry_daa <= t {
            return Err(format!("REFUSED: --expiry {} is not after the present DAA {t}: the order could be refunded at once, and filled until someone does", o.expiry_daa));
        }
    }
    let need = o.spend(size) as u64 + 100_000_000;
    let esc = if a.has("escrow") { kas(a.need("escrow")?)? as u64 } else { need };
    println!("escrow {} KAS (a full fill takes {} KAS of it: the margin, the tip and one carrier)", fmt_kas(esc as i128), fmt_kas(o.spend(size) as i128));
    finish(a, "legacy c-order", &create_order(&o, esc, &fu, &fk, rate(a)?).map_err(e)?, &keys, net, &mut node)
}

/// Review C2 (C2-F5): whoever enters a position enters the market its object names. `--market M.json` is the market
/// file the entrant checked (`market check`: its committee began empty, its feed text is the one hashed); an object of another
/// market is refused, and without the flag the tool says that nothing was compared.
fn known_market(a: &Args, m: &CMarket) -> R<()> {
    match a.get("market") {
        Some(f) => {
            let (mine, gen) = cmarket_from(f)?;
            if mine != *m {
                return Err(format!("REFUSED: the object is of market {}, not of the market file's {}", to_hex(&m.id()), to_hex(&mine.id())));
            }
            if gen.is_none() {
                println!("WARNING: the market file has no committee genesis facts: run `market check` on a file that has them");
            }
            Ok(())
        }
        None => {
            println!("WARNING: no --market file: the object's market {} and its committee were not compared with one you checked", &to_hex(&m.id())[..16]);
            Ok(())
        }
    }
}

fn lease_of(a: &Args, borns: &[u64], term: i64, t: u64) -> R<i64> {
    let least = borns.iter().max().copied().unwrap_or(0) as i64 + term;
    let xe = if a.has("lease") { int(a, "lease")? } else { (t as i64 + term).max(least) };
    if xe < least {
        return Err(format!("REFUSED: --lease {xe} is less than a term after the youngest order was accepted (DAA {least})"));
    }
    Ok(xe)
}

fn pair_line(p: &CPair) -> String {
    let sc = p.m.p.scale as i128;
    format!(
        "pair [{} .. {}] KAS of {} units at {} KAS; the long is liquidated below {} KAS, the short above {} KAS; lease until DAA {}",
        fmt_kas(p.bl as i128),
        fmt_kas(p.bs as i128),
        fmt_units(p.size as i128, sc),
        fmt_kas(p.entry as i128),
        fmt_kas(p.trigger_of(LONG) as i128),
        fmt_kas(p.trigger_of(SHORT) as i128),
        p.expiry
    )
}

/// `legacy c-open`: two orders open a pair.
pub fn open_cmd(a: &Args) -> R<()> {
    only(a, &["long", "short", "n", "x", "lease", "market"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (lo, so) = (order_of(a, "long", &mut node, net)?, order_of(a, "short", &mut node, net)?);
    known_market(a, &lo.s.m)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let t = now(a, &mut node)?;
    let xe = lease_of(a, &[lo.daa, so.daa], lo.s.m.p.term, t)?;
    let (b, p) = open(&lo, &so, parse_amount(a.need("n")?, lo.s.m.p.scale)?, price(a, "x")?, xe, t, &fu, &fk, rate(a)?).map_err(e)?;
    println!("{}", pair_line(&p));
    finish(a, "legacy c-open", &b, &keys, net, &mut node)
}

/// `legacy c-open-taker`: the funder takes the other side of an order with the margin rate `--rate`.
pub fn open_taker_cmd(a: &Args) -> R<()> {
    only(a, &["order", "n", "x", "rate", "lease", "market"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let o = order_of(a, "order", &mut node, net)?;
    known_market(a, &o.s.m)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let t = now(a, &mut node)?;
    let xe = lease_of(a, &[o.daa], o.s.m.p.term, t)?;
    let (b, p) = open_taker(&o, parse_amount(a.need("n")?, o.s.m.p.scale)?, price(a, "x")?, price(a, "rate")?, fk, xe, t, &fu, &fk, rate(a)?).map_err(e)?;
    println!("{}", pair_line(&p));
    finish(a, "legacy c-open-taker", &b, &keys, net, &mut node)
}

/// `legacy c-cancel`: the order's owner takes its escrow back.
pub fn cancel_cmd(a: &Args) -> R<()> {
    only(a, &["order"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let o = order_of(a, "order", &mut node, net)?;
    let keys = crate::cmds::funder_and_keys(a, false)?.expect("keys").keys;
    finish(a, "legacy c-cancel", &cancel(&o, rate(a)?).map_err(e)?, &keys, net, &mut node)
}

/// `legacy c-refund`: anyone returns an expired order's escrow to its owner.
pub fn refund_cmd(a: &Args) -> R<()> {
    only(a, &["order"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let o = order_of(a, "order", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    finish(a, "legacy c-refund", &refund(&o, &fu, &fk, rate(a)?).map_err(e)?, &keys, net, &mut node)
}

// ---------------------------------------------------------------- claims

/// Review C4 (C4-N4): a claim whose signed price is older than lateDaa would land void, with `--daa` as with a node, and with
/// a margin for the landing.
fn price_in_time(a: &Args, node: &mut N, t0: i64, late: i64) -> R<()> {
    if a.has("daa") || node.is_some() {
        let age = now(a, node)? as i64 - t0;
        if age > late {
            return Err(format!("REFUSED: the signed price is {age} DAA old, more than the market's lateDaa {late}: a claim with it would land void (the part restored, a split's carrier lost). Use a fresh signed price"));
        }
        if late - age < 30.min(late / 2) {
            println!("WARNING: the signed price is {age} DAA old and the claim must land within {} DAA ({}): if it lands later it is void", late - age, secs(late - age));
        }
    }
    Ok(())
}

/// The price beyond which `side` of a pair can be liquidated (the tolerance g inside the trigger), for display: a
/// long below `bl / ((1 - m)(1 + g))`, a short above `bs / ((1 + m)(1 - g))`. Within two sompi of the last price the
/// contract's rounded rule liquidates at (review C8, C8-N2); `long_liquidatable` and `short_liquidatable` decide.
fn liq_line(p: &CPair, sd: i64) -> i64 {
    let (b, g, m) = (BPS as i128, p.m.p.g_bps as i128, p.m.p.mmr_bps as i128);
    if sd == LONG {
        (p.bl as i128 * b * b / ((b - m) * (b + g))) as i64
    } else {
        (p.bs as i128 * b * b / ((b + m) * (b - g))) as i64
    }
}

fn side_word(sd: i64) -> &'static str {
    if sd == LONG {
        "long"
    } else {
        "short"
    }
}

/// `legacy c-trim`: the owner of a side takes out the margin it has above maintenance at the attested price (its key signs):
/// the side's bound moves inward to `--bound`, or by what frees `--take` KAS, or as far as the price allows (`--max`).
/// A claim like a close: `legacy c-finalize` pays it at once if it landed within lateDaa of its time, and restores the pair
/// otherwise. Cross margin is this and `legacy c-add-margin` on another pair.
pub fn trim_cmd(a: &Args) -> R<()> {
    only(a, &["pair", "side", "epoch-table", "signed-price", "t0", "bound", "take", "max"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let lp = pair_of(a, "pair", &mut node, net)?;
    let lt = epoch_table_of(a, "epoch-table", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let sd = side(a.need("side")?)?;
    let att = attestation(a, &lp.s.m, &lt)?;
    price_in_time(a, &mut node, att.t0, lp.s.m.p.late_daa)?;
    let p = &lp.s;
    let px = att.p.min(p.m.p.price_max);
    let most = p.trim_bound_of(sd, px);
    let most_words = match most {
        Some(nb) => format!("the nearest bound the attested {} KAS allows is {} KAS, which frees {} KAS", fmt_kas(px as i128), fmt_kas(nb as i128), fmt_kas(p.trim_take(sd, nb) as i128)),
        None => format!("at the attested {} KAS the {} has nothing above its maintenance to take out", fmt_kas(px as i128), side_word(sd)),
    };
    let nb = match (a.get("bound"), a.get("take"), a.has("max")) {
        (Some(_), None, false) => price(a, "bound")?,
        (None, Some(_), false) => p.trim_bound_for(sd, price(a, "take")?).ok_or_else(|| format!("REFUSED: the pair's range does not hold that much; {most_words}"))?,
        (None, None, true) => most.ok_or_else(|| format!("REFUSED: {most_words}"))?,
        _ => return Err("give one of --bound P (the side's new bound), --take KAS (the amount to free) or --max (all the attested price allows)".into()),
    };
    let (b, w) = trim(&lp, &lt, &att, sd, nb, &fu, &fk, rate(a)?).map_err(|x| format!("{x}; {most_words}"))?;
    let (old, t) = (if sd == LONG { p.bl } else { p.bs }, p.trim_state(sd, nb));
    println!(
        "trim: the {}'s bound moves from {} to {} KAS and {} KAS are paid to {} when the claim is finalized (`legacy c-finalize`, at once; void if it lands more than {} DAA after its time)",
        side_word(sd),
        fmt_kas(old as i128),
        fmt_kas(nb as i128),
        fmt_kas(p.trim_take(sd, nb) as i128),
        p2pk_address(&w.proposer, net),
        p.m.p.late_daa
    );
    println!("after it the {} can be liquidated {} {} KAS (now {} {} KAS); the size and the other side's bound do not change", side_word(sd), if sd == LONG { "below" } else { "above" }, fmt_kas(liq_line(&t, sd) as i128), if sd == LONG { "below" } else { "above" }, fmt_kas(liq_line(p, sd) as i128));
    if most == Some(nb) {
        println!("WARNING: this is the nearest bound the price allows: the side keeps no margin above its maintenance but the tolerance g, and a small move against it makes it liquidatable");
    }
    finish(a, "legacy c-trim: margin above maintenance taken out at the attested price", &b, &keys, net, &mut node)
}

fn claim(a: &Args, kind: i64, title: &str) -> R<()> {
    only(a, &["pair", "side", "n", "epoch-table", "signed-price", "t0", "proposer"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let lp = pair_of(a, "pair", &mut node, net)?;
    let lt = epoch_table_of(a, "epoch-table", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let sd = side(a.need("side")?)?;
    let n = if a.has("n") { parse_amount(a.need("n")?, lp.s.m.p.scale)? } else { lp.s.size };
    let att = attestation(a, &lp.s.m, &lt)?;
    price_in_time(a, &mut node, att.t0, lp.s.m.p.late_daa)?;
    let proposer = match a.get("proposer") {
        Some(p) => keys::party(p, net)?,
        None => fk,
    };
    let (b, w) = propose(&lp, &lt, &att, kind, sd, n, proposer, &fu, &fk, rate(a)?).map_err(e)?;
    if kind == KIND_CLOSE {
        println!("close: paid at {} KAS (the attested price moved by g against the closer); settles at once with `legacy c-finalize`", fmt_kas(w.close_price() as i128));
    } else {
        println!("liquidation: the fee {} KAS goes to {}; the loser can cure for {} DAA ({}), then `legacy c-finalize`", fmt_kas(w.fee as i128), p2pk_address(&w.proposer, net), w.m.p.grace_daa, secs(w.m.p.grace_daa));
    }
    finish(a, title, &b, &keys, net, &mut node)
}

/// `legacy c-close`: a party closes its side at the attested price (its key signs).
pub fn close_cmd(a: &Args) -> R<()> {
    claim(a, KIND_CLOSE, "legacy c-close: a close at the attested price")
}

/// `legacy c-liquidate`: anyone liquidates a side the attested price puts below its maintenance.
pub fn liquidate_cmd(a: &Args) -> R<()> {
    claim(a, KIND_LIQ, "legacy c-liquidate: a liquidation at the attested price")
}

/// `legacy c-finalize`: settle a pending claim, or restore a void one.
pub fn finalize_cmd(a: &Args) -> R<()> {
    only(a, &["pending"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let w = pending_of(a, "pending", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, s) = finalize(&w, &fu, &fk, rate(a)?).map_err(e)?;
    match &s {
        CSettlement::Close { long, short } => println!("valid (landed {} DAA after its time): the long {} KAS, the short {} KAS", w.daa as i64 - w.s.t0, fmt_kas(*long as i128), fmt_kas(*short as i128)),
        CSettlement::Forfeit { value, fee, .. } => println!("valid: the winner keeps the part ({} KAS), the proposer's fee {} KAS", fmt_kas(*value as i128), fmt_kas(*fee as i128)),
        CSettlement::Restore { .. } => println!("VOID: the claim landed {} DAA after its time (more than lateDaa {}): the part is restored", w.daa as i64 - w.s.t0, w.s.m.p.late_daa),
        CSettlement::Trim { part, take, .. } => println!("valid (landed {} DAA after its time): {} KAS to the {}, whose bound is now {} KAS", w.daa as i64 - w.s.t0, fmt_kas(*take as i128), side_word(w.s.side), fmt_kas(if w.s.side == LONG { part.bl } else { part.bs } as i128)),
    }
    finish(a, "legacy c-finalize", &b, &keys, net, &mut node)
}

/// `legacy c-cure`: the loser of a pending liquidation adds the margin it needs.
pub fn cure_cmd(a: &Args) -> R<()> {
    only(a, &["pending"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let w = pending_of(a, "pending", &mut node, net)?;
    // Review C3 (C3-F3): a void claim needs no cure: `legacy c-finalize` restores the pair as it was, for nothing.
    if !w.s.valid_at(w.daa as i64) {
        return Err(format!("REFUSED: this claim is void (it landed {} DAA after its time, more than lateDaa {}): do not add margin; `legacy c-finalize` restores the pair as it was", w.daa as i64 - w.s.t0, w.s.m.p.late_daa));
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, c) = cure(&w, &fu, &fk, rate(a)?).map_err(e)?;
    println!("cured: the bound moves to {} KAS", fmt_kas(if w.s.side == LONG { c.bl } else { c.bs } as i128));
    finish(a, "legacy c-cure", &b, &keys, net, &mut node)
}

// ---------------------------------------------------------------- the lease and the price-free entries

/// `legacy c-keep-alive`: renew a pair's lease with any attested signed price of its market.
pub fn keep_alive_cmd(a: &Args) -> R<()> {
    only(a, &["pair", "epoch-table", "signed-price", "t0"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let lp = pair_of(a, "pair", &mut node, net)?;
    let lt = epoch_table_of(a, "epoch-table", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let att = attestation(a, &lp.s.m, &lt)?;
    let (b, p) = keep_alive(&lp, &lt, &att, &fu, &fk, rate(a)?).map_err(e)?;
    println!("lease until DAA {} (was {})", p.expiry, lp.s.expiry);
    finish(a, "legacy c-keep-alive", &b, &keys, net, &mut node)
}

/// `legacy c-lapse-settle`: settle a pair nobody kept alive at its entry price.
pub fn lapse_cmd(a: &Args) -> R<()> {
    only(a, &["pair"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let lp = pair_of(a, "pair", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    finish(a, "legacy c-lapse-settle", &lapse_settle(&lp, &fu, &fk, rate(a)?).map_err(e)?, &keys, net, &mut node)
}

/// `legacy c-amend`: list (or unlist) a side for a hand-over.
pub fn amend_cmd(a: &Args) -> R<()> {
    only(a, &["pair", "side", "price", "min-part", "tip", "unlist"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let lp = pair_of(a, "pair", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let sc = lp.s.m.p.scale;
    let (ask, min, tip) = if a.has("unlist") { (0, 0, 0) } else { (price(a, "price")?, if a.has("min-part") { parse_amount(a.need("min-part")?, sc)? } else { lp.s.size }, price_or(a, "tip", 0)?) };
    let (b, _) = amend(&lp, side(a.need("side")?)?, ask, min, tip, &fu, &fk, rate(a)?).map_err(e)?;
    finish(a, "legacy c-amend", &b, &keys, net, &mut node)
}

/// `legacy c-add-margin`: move a side's bound outward by `--delta` KAS per unit.
pub fn add_margin_cmd(a: &Args) -> R<()> {
    only(a, &["pair", "side", "delta"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let lp = pair_of(a, "pair", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, p) = add_margin(&lp, side(a.need("side")?)?, price(a, "delta")?, &fu, &fk, rate(a)?).map_err(e)?;
    println!("{}", pair_line(&p));
    finish(a, "legacy c-add-margin", &b, &keys, net, &mut node)
}

fn hand(a: &Args, assigned: bool) -> R<()> {
    only(a, &["pair", "side", "n", "x", "nb", "entrant", "market"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let lp = pair_of(a, "pair", &mut node, net)?;
    known_market(a, &lp.s.m)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let sd = side(a.need("side")?)?;
    let n = if a.has("n") { parse_amount(a.need("n")?, lp.s.m.p.scale)? } else { lp.s.size };
    let px = price(a, "x")?;
    // The entrant's bound defaults to the leaver's own: the same margin.
    let nb = price_or(a, "nb", if sd == LONG { lp.s.bl } else { lp.s.bs })?;
    let entrant = match a.get("entrant") {
        Some(o) => keys::party(o, net)?,
        None => fk,
    };
    let (b, p) = if assigned { assign(&lp, sd, n, px, nb, entrant, &fu, &fk, rate(a)?) } else { transfer(&lp, sd, n, px, nb, entrant, &fu, &fk, rate(a)?) }.map_err(e)?;
    println!("{}", pair_line(&p));
    finish(a, if assigned { "legacy c-assign: a side signed over in one transaction" } else { "legacy c-transfer: a listed side changes hands" }, &b, &keys, net, &mut node)
}

/// `legacy c-assign`: the owner of a side signs it over to `--entrant` (default the funder) at `--x`: the leaver's key
/// (`--key`) and the entrant's funding sign one transaction; the leaver is paid in it.
pub fn assign_cmd(a: &Args) -> R<()> {
    hand(a, true)
}

/// `legacy c-transfer`: a listed side goes to `--entrant` (default the funder) at `--x` within its listing.
pub fn transfer_cmd(a: &Args) -> R<()> {
    hand(a, false)
}

/// `legacy c-take`: a resting order takes a listed side.
pub fn take_cmd(a: &Args) -> R<()> {
    only(a, &["pair", "order", "n", "x", "market"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let lp = pair_of(a, "pair", &mut node, net)?;
    known_market(a, &lp.s.m)?;
    let lo = order_of(a, "order", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let n = if a.has("n") { parse_amount(a.need("n")?, lp.s.m.p.scale)? } else { lp.s.size.min(lo.s.size_left) };
    let (b, p) = take(&lp, &lo, n, price(a, "x")?, &fu, &fk, rate(a)?).map_err(e)?;
    println!("{}", pair_line(&p));
    finish(a, "legacy c-take: an order takes a listed side", &b, &keys, net, &mut node)
}

/// `legacy c-mutual-close`: both sides listed and crossing: anyone closes the pair at `--x`.
pub fn mutual_close_cmd(a: &Args) -> R<()> {
    only(a, &["pair", "x"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let lp = pair_of(a, "pair", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    finish(a, "legacy c-mutual-close", &mutual_close(&lp, price(a, "x")?, &fu, &fk, rate(a)?).map_err(e)?, &keys, net, &mut node)
}

/// `legacy c-coop-close`: both owners sign any split.
pub fn coop_close_cmd(a: &Args) -> R<()> {
    only(a, &["pair", "long-pay"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let lp = pair_of(a, "pair", &mut node, net)?;
    let keys = crate::cmds::funder_and_keys(a, false)?.expect("keys").keys;
    finish(a, "legacy c-coop-close", &coop_close(&lp, kas(a.need("long-pay")?)? as u64, rate(a)?).map_err(e)?, &keys, net, &mut node)
}

// ---------------------------------------------------------------- inspect, quote, watch

fn pair_state(p: &CPair, price_now: Option<i64>, t: Option<i64>) {
    println!("{}", pair_line(p));
    println!("long   {}   listing ask {} (min part {}, tip {})", to_hex(&p.long_key), fmt_kas(p.long_ask as i128), p.long_min, fmt_kas(p.long_tip as i128));
    println!("short  {}   listing bid {} (min part {}, tip {})", to_hex(&p.short_key), fmt_kas(p.short_bid as i128), p.short_min, fmt_kas(p.short_tip as i128));
    if let Some(f) = price_now {
        let state = if p.long_liquidatable(f) {
            "the LONG can be LIQUIDATED at this price"
        } else if p.short_liquidatable(f) {
            "the SHORT can be LIQUIDATED at this price"
        } else {
            "neither side can be liquidated at this price"
        };
        println!("at {} KAS: the long's side is worth {} KAS, the short's {} KAS; {state}", fmt_kas(f as i128), fmt_kas(p.long_at(f) as i128), fmt_kas(p.short_at(f) as i128));
    }
    match t {
        Some(t) if t >= p.lapse_from() as i64 => println!("LAPSED: anyone can settle this pair at its entry price now (`legacy c-lapse-settle`)"),
        Some(t) if t >= p.expiry => println!("the lease ENDED {} DAA ago: in {} DAA ({}) anyone settles this pair at its entry price; a signed price renews it (`legacy c-keep-alive`)", t - p.expiry, p.lapse_from() as i64 - t, secs(p.lapse_from() as i64 - t)),
        Some(t) => println!(
            "lease ends in {} DAA ({}); settled at the entry {} DAA ({}) later unless renewed; a signed price from DAA {} on renews it (`legacy c-keep-alive`)",
            p.expiry - t,
            secs(p.expiry - t),
            p.m.p.idle_daa,
            secs(p.m.p.idle_daa),
            p.keep_alive_from()
        ),
        None => println!("lease until DAA {}; lapse settle from DAA {}; a signed price from DAA {} on renews it", p.expiry, p.lapse_from(), p.keep_alive_from()),
    }
}

fn pending_state(w: &CPending, landed: Option<u64>) {
    let kind = match w.kind {
        KIND_CLOSE => "close",
        KIND_TRIM => "trim",
        _ => "liquidation",
    };
    let sd = if w.side == LONG { "long" } else { "short" };
    println!("a {kind} of the {sd} at {} KAS for the time {} ({} units); proposer {}", fmt_kas(w.quote as i128), w.t0, fmt_units(w.n as i128, w.m.p.scale as i128), to_hex(&w.proposer));
    if w.kind == KIND_TRIM {
        println!("the {sd} takes out {} KAS: its bound moves from {} to {} KAS if the claim is valid", fmt_kas(w.pair_part().trim_take(w.side, w.cure_bound) as i128), fmt_kas(if w.side == LONG { w.bl } else { w.bs } as i128), fmt_kas(w.cure_bound as i128));
    }
    match landed {
        Some(p) if w.valid_at(p as i64) => println!("VALID: landed at DAA {p}, {} after its time; finalize from DAA {} (`legacy c-finalize`){}", p as i64 - w.t0, p + w.finalize_age(p as i64), if w.kind == KIND_LIQ && w.cure_bound != 0 { format!("; the loser may cure to {} KAS until then (`legacy c-cure`)", fmt_kas(w.cure_bound as i128)) } else { String::new() }),
        Some(p) => println!("VOID: landed at DAA {p}, {} after its time (more than lateDaa {}): `legacy c-finalize` restores the part", p as i64 - w.t0, w.m.p.late_daa),
        None => println!("valid only if it landed by DAA {} (its DAA is unknown: give --node)", w.last_valid_landing()),
    }
}

/// The markets an object is priced in, each with the committee that prices it (review C14, C14-F1: an object in a
/// market of somebody's own committee is priced as that somebody likes), and the DAA after which it is no longer what it
/// says (an order's expiry, the end of a lease).
pub(crate) fn markets_of(c: &CObj) -> (Vec<([u8; 32], [u8; 32])>, Option<i64>) {
    let legs = |x: &Cross| x.legs.iter().filter(|l| l.size > 0).map(|l| (l.market, l.committee)).collect::<Vec<_>>();
    match c {
        CObj::Pair(p) => (vec![(p.m.id(), p.m.committee_id)], Some(p.expiry)),
        CObj::Pending(w) => (vec![(w.m.id(), w.m.committee_id)], None),
        CObj::Order(o) => (vec![(o.m.id(), o.m.committee_id)], Some(o.expiry_daa)),
        CObj::Cross(x) => (legs(x), Some(x.expiry)),
        CObj::PendingX(w) => (legs(&w.account), None),
        _ => (vec![], None),
    }
}

/// The keys an object of the committee family names as its parties (whose it is).
pub(crate) fn party_keys(c: &CObj) -> Vec<[u8; 32]> {
    match c {
        CObj::Pair(p) => vec![p.long_key, p.short_key],
        CObj::Pending(w) => vec![w.long_key, w.short_key, w.proposer],
        CObj::Order(o) => vec![o.owner],
        CObj::Exit(x) => vec![x.key],
        CObj::Committee(r) => r.members.iter().filter(|s| s.taken()).map(|s| s.key).collect(),
        CObj::EpochTable(_) => vec![],
        CObj::Charge(w) => vec![w.stake_key, w.pay_key],
        CObj::Cross(x) => vec![x.a_key, x.b_key],
        CObj::PendingX(w) => vec![w.a_key, w.b_key, w.proposer],
        CObj::DayTable(_) | CObj::DayNote(_) | CObj::Struck(_) | CObj::Seal(_) => vec![],
    }
}

/// What a charge says and, with the present, whether it needs an action now.
fn charge_state(w: &Charge, born: Option<u64>, t: Option<i64>, me: Option<[u8; 32]>, net: Network) -> bool {
    let charged = me == Some(w.stake_key);
    let what = match w.status {
        CHARGE_PENDING => "pending",
        CHARGE_CONTESTED => "with the judge",
        CHARGE_UPHELD => "upheld (the judge found the signed price true)",
        CHARGE_REFUTED => "refuted (the judge found the signed price false)",
        CHARGE_LAPSED => "lapsed (contested too late)",
        _ => "of an unknown status",
    };
    println!("a charge that {} signed {} KAS for the time {} of market {}: {what}", to_hex(&w.stake_key), fmt_kas(w.price as i128), w.t0, &to_hex(&w.market)[..16]);
    println!("  if the signed price is refuted the bond and a tenth of the stake go to {}", p2pk_address(&w.pay_key, net));
    match w.status {
        CHARGE_PENDING => {
            let Some(b) = born else { return false };
            let end = b as i64 + w.p.daa;
            println!("  it waits for a contest until DAA {end} (`charge contest`, with judge stake accepted at least {} DAA before DAA {b}{})", w.p.judge.p.age, if w.p.struck { format!(", one of at least {} KAS", fmt_kas(w.at_stake as i128)) } else { String::new() });
            if t.is_some_and(|t| t >= end) {
                println!("ACT: nobody contested it: the hold can be ended (`charge settle`); its bond is burned");
                return true;
            }
            if charged {
                println!("ACT: this charge is against your key. If it is contested and the signed price was true, answer on YES with aged judge stake (`charge answer`): a contest nobody answers within a round is a verdict against you");
            }
            charged
        }
        CHARGE_CONTESTED => {
            println!("  the judge's dispute decides it (`charge decide`, once its round has closed); a contest nobody answers is a verdict for NO");
            if charged {
                println!("ACT: this charge is against your key and is contested. If the signed price was true, answer on YES with aged judge stake now (`charge answer`): the answer takes the contest stake");
            }
            charged
        }
        CHARGE_UPHELD => {
            println!("ACT: end the hold (`charge settle`): the bond goes to the charged key");
            true
        }
        CHARGE_REFUTED => {
            println!("ACT: slash the stake (`charge settle`): the verdict takes up to {} KAS, what its NO side had at risk. {}", fmt_kas(w.clock as i128), if w.p.struck { "The membership ends and the committee's record of the price is written." } else { "(If the stake is gone, slashed whole by another charge, nothing is left to settle and the bond stays in the charge.)" });
            true
        }
        CHARGE_LAPSED => {
            println!("ACT: end the hold (`charge settle`): the bond is burned");
            true
        }
        _ => false,
    }
}

/// What an exit of the struck family says besides: which times it can be charged for, and with what a contest.
fn exit_said(x: &Exit) -> String {
    if !x.charge.struck {
        return String::new();
    }
    let t = x.terms();
    format!("; it can be charged for prices of DAA {} to {}, a contest of at least {} KAS; {} charge(s) open; 1 KAS of it stays until its release whatever is taken", t.first, x.until, fmt_kas(t.base.min(x.amount) as i128), t.open)
}

/// `inspect` of a committee object.
pub fn inspect_committee(a: &Args, c: &CObj, rs: &[u8], file: Option<&ObjFile>, net: Network) -> R<()> {
    if a.has("json") {
        let mut doc = json!({ "kind": c.kind(), "family": "committee", "network": net.name(), "address": p2sh_address(rs, net), "redeemBytes": rs.len(), "state": format!("{c:?}") });
        if let Some(f) = file {
            doc["utxo"] = json!({"outpoint": outpoint_json(&f.op), "amount": f.amount, "daa": f.daa, "covenantId": f.covenant_id.to_string()});
        }
        println!("{}", serde_json::to_string_pretty(&doc).map_err(e)?);
        return Ok(());
    }
    println!("{}   {}", c.kind(), p2sh_address(rs, net));
    match c {
        CObj::Committee(r) => {
            println!("{}", committee_words(&r.p));
            if let Some(f) = file {
                show_committee(&live_of(f, *r).unwrap_or(OLive { s: *r, value: f.amount, id: None, op: f.op, daa: 0 }), None);
            }
        }
        CObj::EpochTable(t) => {
            println!("serves signed prices [{}, {}); total {} KAS, a price needs {} KAS; retire from DAA {}", t.from, t.until, fmt_kas(t.total as i128), fmt_kas(t.quorum() as i128), t.retire_from());
            for (i, s) in t.members.iter().enumerate().filter(|(_, s)| s.taken()) {
                println!("  member {i:>2}  {} KAS  key {}", fmt_kas(s.weight as i128), to_hex(&s.key));
            }
        }
        CObj::Exit(x) => println!("{} KAS to {} from DAA {} (`member withdraw`){}{}", fmt_kas(x.amount as i128), p2pk_address(&x.key, net), x.release, if x.held() { "; HELD for a charge: not withdrawn until its charges are settled" } else { "" }, exit_said(x)),
        CObj::Charge(w) => {
            charge_state(w, file.and_then(|f| f.daa), None, None, net);
        }
        CObj::Order(o) => {
            let sc = o.m.p.scale as i128;
            println!("{} {} units, limit {} KAS, margin rate {} KAS, min counter rate {}, min fill {}, tip {}, expires at DAA {}; owner {}", if o.side == LONG { "long" } else { "short" }, fmt_units(o.size_left as i128, sc), fmt_kas(o.limit as i128), fmt_kas(o.my_rate as i128), fmt_kas(o.min_counter_rate as i128), fmt_units(o.min_fill as i128, sc), fmt_kas(o.tip as i128), o.expiry_daa, to_hex(&o.owner));
            println!("market {}   priced by the committee {}", to_hex(&o.m.id()), to_hex(&o.m.committee_id));
        }
        CObj::Pair(p) => {
            pair_state(p, None, None);
            println!("market {}   priced by the committee {}", to_hex(&p.m.id()), to_hex(&p.m.committee_id));
        }
        CObj::Pending(w) => pending_state(w, file.and_then(|f| f.daa)),
        CObj::Cross(x) => cross_state(x, None, None, net),
        CObj::PendingX(w) => xpending_state(w, file.and_then(|f| f.daa), file.map(|f| f.amount)),
        CObj::DayTable(t) => {
            println!("serves the day DAA {} alone (docs/DESIGN-OPTIONS.md 2.8); total {} KAS, a price needs {} KAS; each attest writes a day note; retired from DAA {} to {}", t.day, fmt_kas(t.total as i128), fmt_kas(t.as_epoch_table().quorum() as i128), t.retire_from(), p2pk_address(&t.pay, net));
            for (i, s) in t.members.iter().enumerate().filter(|(_, s)| s.taken()) {
                println!("  member {i:>2}  {} KAS  key {}", fmt_kas(s.weight as i128), to_hex(&s.key));
            }
        }
        CObj::DayNote(n) => println!("the committee {}'s price of the market {} at the day DAA {}: {} KAS (band {} to {}, spread {} bp); kept for good", &to_hex(&n.committee)[..16], &to_hex(&n.market)[..16], n.day, fmt_kas(n.price as i128), fmt_kas(n.lo as i128), fmt_kas(n.hi as i128), n.spread),
        CObj::Seal(x) => println!("the committee's seal of the charge {}, of the stake whose join spent the committee's output of DAA {}: under the committee's id it shows that the committee wrote that charge; it leaves with it (`charge settle`), and becomes the committee's record where the price was refuted (docs/DESIGN-PQ.md 3.7)", to_hex(&x.charge), x.born),
        CObj::Struck(r) => println!("the committee's record of a refuted price: its notes of the market {} are not to be trusted from DAA {} to DAA {}; a frozen statement of a position with a leg of that market whose time lies there is voided by it (`statement void-struck`); kept for good", &to_hex(&r.market)[..16], r.first, r.end),
    }
    if let Some(f) = file {
        println!("utxo {}:{}  {} KAS  DAA {}  covenant id {}", f.op.transaction_id, f.op.index, fmt_kas(f.amount as i128), crate::cmds::daa_str(f.daa), crate::cmds::short_hash(&f.covenant_id));
    }
    Ok(())
}

/// `legacy c-watch`: the state of the given objects for the key `--me` (or everything, without it): pairs with their lease
/// and, with `--price` (the feed now), each side's value and whether it can be liquidated; pending claims with their
/// validity and when they can be finalized; exits and epoch tables with their times. One query per object with `--node`;
/// it does not poll. Exit code 3 when something needs an action now.
pub fn watch_cmd(a: &Args) -> R<()> {
    a.only(&["me", "object", "scan", "daa", "node", "price"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let me = match a.get("me") {
        Some(k) => Some(keys::party(k, net)?),
        None => None,
    };
    let t = if a.has("daa") || node.is_some() { Some(now(a, &mut node)? as i64) } else { None };
    let feed = if a.has("price") { Some(price(a, "price")?) } else { None };
    let mut files: Vec<String> = a.all("object").iter().map(|s| s.to_string()).collect();
    for d in a.all("scan") {
        for ent in std::fs::read_dir(d).map_err(|x| format!("--scan {d}: {x}"))?.flatten() {
            let p = ent.path();
            if p.extension().is_some_and(|x| x == "json") {
                files.push(p.to_string_lossy().into_owned());
            }
        }
    }
    files.sort();
    let mut act = 0;
    for path in &files {
        let Ok(mut f) = ObjFile::load(path) else { continue };
        let Ok(c) = CObj::decode(&f.redeem) else { continue };
        let mine = |keys: &[[u8; 32]]| me.is_none_or(|m| keys.contains(&m));
        let relevant = match &c {
            CObj::Pair(p) => mine(&[p.long_key, p.short_key]),
            CObj::Pending(w) => mine(&[w.long_key, w.short_key, w.proposer]),
            CObj::Order(o) => mine(&[o.owner]),
            CObj::Exit(x) => mine(&[x.key]),
            CObj::Committee(r) => me.is_none_or(|m| r.members.iter().any(|s| s.key == m)),
            CObj::EpochTable(_) => me.is_none(),
            CObj::Charge(w) => mine(&[w.stake_key, w.pay_key]),
            CObj::Cross(x) => mine(&[x.a_key, x.b_key]),
            CObj::PendingX(w) => mine(&[w.a_key, w.b_key, w.proposer]),
            CObj::DayTable(_) | CObj::DayNote(_) | CObj::Struck(_) | CObj::Seal(_) => me.is_none(),
        };
        if !relevant {
            continue;
        }
        println!("-- {path}");
        if let Some(n) = node.as_mut() {
            if let Err(x) = crate::cmds::refresh(n, &mut f, net) {
                // Review C2 (C2-F3): a pair or a part that is gone was spent by somebody: a claim, a renewal, a hand-over.
                // The tool cannot follow it (a node lists UTXOs by address, and the next object's address depends on
                // its whole state), so it does not say "nothing to do": it says that something happened.
                println!("NOT AT THE NODE: {x}");
                if matches!(c, CObj::Pair(_) | CObj::Pending(_)) {
                    println!("ACT: this object was spent (a claim, a renewal, a hand-over or a settlement): find the transaction that spent it; nothing in this file is current");
                    act += 1;
                }
                continue;
            }
        }
        match &c {
            CObj::Pair(p) => {
                pair_state(p, feed, t);
                if let Some(px) = feed {
                    if p.long_liquidatable(px) || p.short_liquidatable(px) {
                        act += 1;
                    }
                }
                if t.is_some_and(|t| t >= p.lapse_from() as i64) {
                    act += 1;
                } else if t.is_some_and(|t| p.expiry - t <= p.m.p.term / 4) {
                    // The last quarter of the lease: a claim, a cure or a restore that lands after the lapse date is
                    // settled at the entry (C1-F7), which a party that wants its position avoids by renewing now.
                    println!("ACT: the lease is in its last quarter: renew it (`legacy c-keep-alive`) or close");
                    act += 1;
                }
            }
            CObj::Pending(w) => {
                pending_state(w, f.daa);
                if let (Some(t), Some(p)) = (t, f.daa) {
                    if t as u64 >= p + w.finalize_age(p as i64) {
                        println!("ACT: it can be finalized now");
                        act += 1;
                    } else if w.kind == KIND_LIQ && w.cure_bound != 0 && me.is_some_and(|m| m == if w.side == LONG { w.long_key } else { w.short_key }) {
                        println!("ACT: your side is being liquidated: cure it before DAA {} (`legacy c-cure`) or it is forfeited", p + w.finalize_age(p as i64));
                        act += 1;
                    }
                }
            }
            CObj::Charge(w) => {
                if charge_state(w, f.daa, t, me, net) {
                    act += 1;
                }
            }
            CObj::Exit(x) if x.held() => {
                println!("an exit of {} KAS released at DAA {}, HELD for a charge: it is not withdrawn until its charges are settled (`charge settle`)", fmt_kas(x.amount as i128), x.release);
                if me == Some(x.key) {
                    println!("ACT: your stake on its way out is charged. If the signed price was true, answer its contest on YES with aged judge stake (`charge answer --exit`): a contest nobody answers within a round is a verdict against you");
                    act += 1;
                }
            }
            CObj::Exit(x) => {
                println!("an exit of {} KAS released at DAA {}", fmt_kas(x.amount as i128), x.release);
                if t.is_some_and(|t| t >= x.release) {
                    println!("ACT: it can be withdrawn now (`member withdraw`)");
                    act += 1;
                }
            }
            CObj::Committee(r) => {
                if let Ok(l) = live_of(&f, *r) {
                    show_committee(&l, t);
                }
                // Review C5 (C5-F1): a contest nobody answers is a verdict, so a member must learn that it is charged.
                for (i, s) in r.members.iter().enumerate().filter(|(i, _)| r.held(*i)) {
                    println!("member {i:>2} is HELD for a charge: its stake is not withdrawn until its charges are settled");
                    if me == Some(s.key) {
                        println!("ACT: your member is charged. Find the charge (the transaction that last spent the committee wrote it); if the signed price was true, answer its contest on YES with aged judge stake (`charge answer`): a contest nobody answers within a round is a verdict against you");
                        act += 1;
                    }
                }
                if t.is_some_and(|t| r.roll_steps(t).is_some()) {
                    act += 1;
                }
            }
            CObj::EpochTable(tk) => println!("an epoch table of [{}, {}){}", tk.from, tk.until, if t.is_some_and(|t| t >= tk.retire_from()) { ": it can be retired (`committee retire-table`)" } else { "" }),
            CObj::Cross(x) => {
                cross_state(x, None, t, net);
                if t.is_some_and(|t| t >= x.lapse_from() as i64) {
                    act += 1;
                } else if t.is_some_and(|t| x.expiry - t <= x.t.term / 4) {
                    println!("ACT: the lease is in its last quarter: renew it (`legacy x-keep-alive`) or close");
                    act += 1;
                }
            }
            CObj::PendingX(w) => {
                xpending_state(w, f.daa, Some(f.amount));
                if let (Some(t), Some(p)) = (t, f.daa) {
                    if t as u64 >= p + w.finalize_age(p as i64) {
                        println!("ACT: it can be finalized now (`legacy x-finalize`)");
                        act += 1;
                    } else if w.kind == KIND_LIQ && me.is_some_and(|m| m == if w.side == SIDE_A { w.a_key } else { w.b_key }) {
                        println!("ACT: your side of the position is being liquidated: cure it before DAA {} (`legacy x-cure`) or the whole position is forfeited", p + w.finalize_age(p as i64));
                        act += 1;
                    }
                }
            }
            CObj::Order(o) => {
                println!("an order of {} units resting (expires at DAA {})", fmt_units(o.size_left as i128, o.m.p.scale as i128), o.expiry_daa);
                // Review C2 (C2-F2): no contract can refuse a fill after the expiry; it binds only when a refund lands.
                if t.is_some_and(|t| t >= o.expiry_daa) {
                    println!("ACT: the order has expired and can still be filled: `legacy c-cancel` (its owner) or `legacy c-refund` (anyone, paid {} KAS of the escrow)", fmt_kas(o.m.p.keeper_fee_min as i128));
                    act += 1;
                }
            }
            CObj::DayTable(d) => println!("a day table of DAA {}{}", d.day, if t.is_some_and(|t| t >= d.retire_from()) { ": it can be retired (`day retire`)" } else { "" }),
            CObj::DayNote(n) => println!("a day note of DAA {}: {} KAS", n.day, fmt_kas(n.price as i128)),
            CObj::Struck(r) => println!("a record of a refuted price: the market {} from DAA {} to DAA {}", &to_hex(&r.market)[..16], r.first, r.end),
            CObj::Seal(x) => println!("the seal of the charge {}", to_hex(&x.charge)),
        }
    }
    if act > 0 {
        return Err(format!("{ACT_NOW}: {act} object(s) need an action now"));
    }
    Ok(())
}

/// One side of a pair as a position of a position.
struct ThinPosition {
    path: String,
    sd: i64,
    p: CPair,
    px: i64,
    value: i64,
    line: i64,
    dist_bps: i64,
    free: i64,
    /// What moves its liquidation line `--target-bps` from the price, when it is within `--alert-bps` of it: the
    /// distance its bound moves outward and the KAS that costs.
    need: Option<(i64, i64)>,
}

/// The side of `me` in a pair as a position at the price `px`: its worth, its liquidation line and how far that is,
/// its margin above maintenance, and what it needs when the line is within `alert` of the price.
fn position_of(path: &str, p: CPair, me: &[u8; 32], px: i64, alert: i64, target: i64) -> ThinPosition {
    let b = BPS as i128;
    let sd = if p.long_key == *me { LONG } else { SHORT };
    let (g, m) = (p.m.p.g_bps as i128, p.m.p.mmr_bps as i128);
    let line = liq_line(&p, sd);
    let dist_bps = if px > 0 { ((if sd == LONG { px - line } else { line - px }) as i128 * b / px as i128) as i64 } else { 0 };
    let free = p.trim_bound_of(sd, px).map_or(0, |nb| p.trim_take(sd, nb));
    let need = (dist_bps < alert).then(|| {
        // The bound whose liquidation line is `target` from the price.
        let delta = if sd == LONG {
            let want = px as i128 * (b - target as i128) / b;
            p.bl - (want * (b - m) * (b + g) / (b * b)).max(0) as i64
        } else {
            let want = px as i128 * (b + target as i128) / b;
            ((want * (b + m) * (b - g) + b * b - 1) / (b * b)).min(p.m.p.price_max as i128) as i64 - p.bs
        }
        .max(0);
        (delta, q(p.size, delta, p.m.p.scale, p.m.p.scale - 1))
    });
    let value = if sd == LONG { p.long_at(px) } else { p.short_at(px) };
    ThinPosition { path: path.to_string(), sd, p, px, value, line, dist_bps, free, need }
}

/// The JSON files of a directory (not of its subdirectories), sorted.
fn json_files(dir: &str) -> R<Vec<String>> {
    let mut v: Vec<String> = std::fs::read_dir(dir).map_err(|x| format!("{dir}: {x}"))?.flatten().map(|e| e.path()).filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "json")).map(|p| p.to_string_lossy().into_owned()).collect();
    v.sort();
    Ok(v)
}

/// The newest signed price of `m` in the directory `signed prices` that an epoch table of the directory `epoch tables` attests and that is no
/// older than half of lateDaa at the present `t` (a claim must land within lateDaa of its time): the epoch table's file,
/// the signed price files and the attested price.
fn newest_attested(m: &CMarket, signed_prices: &str, epoch_tables: &[&str], t: i64, node: &mut N, net: Network) -> R<(String, Vec<String>, Attestation)> {
    let mut by_t0: std::collections::BTreeMap<i64, Vec<String>> = Default::default();
    for f in json_files(signed_prices)? {
        let name = std::path::Path::new(&f).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if let Some(t0) = name.strip_prefix("price-").and_then(|r| r.split('-').next()).and_then(|n| n.parse::<i64>().ok()) {
            by_t0.entry(t0).or_default().push(f);
        }
    }
    // The committee's epoch table files, the newest first: every attestation spends an epoch table and writes its file again, so
    // the older files of an epoch table are of spent UTXOs. With a node the first that is still there is used.
    let mut all: Vec<String> = vec![];
    for d in epoch_tables {
        all.extend(json_files(d)?);
    }
    let mut epoch_tables: Vec<(std::time::SystemTime, String, ObjFile, EpochTable)> = all
        .into_iter()
        .filter_map(|f| {
            let o = ObjFile::load(&f).ok()?;
            let at = std::fs::metadata(&f).and_then(|x| x.modified()).ok()?;
            match CObj::decode(&o.redeem).ok()? {
                CObj::EpochTable(tk) if o.covenant_id.as_bytes() == m.committee_id => Some((at, f, o, tk)),
                _ => None,
            }
        })
        .collect();
    epoch_tables.sort_by_key(|x| std::cmp::Reverse(x.0));
    let mut why = format!("no signed price of the market {} within {} DAA of the present in {signed_prices}", &to_hex(&m.id())[..16], m.p.late_daa / 2);
    for (t0, files) in by_t0.range(t - m.p.late_daa / 2..=t).rev() {
        let signed: Vec<(String, SignedPrice)> = files.iter().filter_map(|f| price_raw(f).ok().filter(|(_, r, mk)| *r == m.committee_id && *mk == m.id()).map(|(s, _, _)| (f.clone(), s))).collect();
        if signed.is_empty() {
            continue;
        }
        let mut live = None;
        for (_, tf, o, tk) in epoch_tables.iter_mut().filter(|(_, _, _, tk)| tk.from <= *t0 && *t0 < tk.until).take(8) {
            if node.as_mut().is_none_or(|n| crate::cmds::refresh(n, o, net).is_ok()) {
                live = Some((tf.clone(), *tk));
                break;
            }
        }
        let Some((tf, tk)) = live else {
            why = format!("no epoch table of the market's committee serves the time {t0} (or none of its files is of a UTXO at the node): roll the committee (`committee roll`) and keep its epoch table files in the epoch tables directory");
            continue;
        };
        let list: Vec<SignedPrice> = signed.iter().map(|(_, s)| *s).collect();
        match Attestation::collect(&tk, &m.committee_id, &m.id(), *t0, &list) {
            Ok(att) => return Ok((tf, signed.into_iter().map(|(f, _)| f).collect(), att)),
            Err(x) => why = format!("the time {t0} has no price: {x}"),
        }
    }
    Err(why)
}

/// What `legacy c-margin-run` trims beyond a position's need: the fees of the trim, its finalize and the margin added.
const FEE_FLOAT: i64 = 20_000_000;

/// What a round of `legacy c-margin-run` remembers of a file between rounds: whether the node has shown its UTXO, and how
/// many rounds in a row it has not.
#[derive(Default)]
struct Seen {
    at_node: bool,
    misses: u32,
}

/// One round of `legacy c-margin-run` at the present `t`: the number of transactions it built.
#[allow(clippy::too_many_arguments)]
fn cross_round(a: &Args, net: Network, node: &mut N, me: [u8; 32], t: i64, alert: i64, target: i64, seen: &mut std::collections::HashMap<String, Seen>, known: &mut std::collections::HashSet<String>) -> R<usize> {
    let (key, dir) = (a.need("key")?, a.need("dir")?);
    let (signed_prices, epoch_tables) = (a.get("signed-prices").unwrap_or(dir), a.get("epoch-tables").unwrap_or(dir));
    // A command of this tool, run in this process with the position's key as signer and funder, writing into `dir`.
    let sub = |args: &[&str]| -> R<()> {
        let mut v: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        v.extend(["--key", key, "--funder", key, "--out-dir", dir].map(String::from));
        for k in ["node", "funding", "fee-rate", "daa"] {
            if let Some(x) = a.get(k) {
                v.extend([format!("--{k}"), x.to_string()]);
            }
        }
        if a.has("submit") {
            v.push("--submit".into());
        }
        println!("-- kpf {}", args.join(" "));
        crate::run(&v)
    };
    let mut done = 0;
    let (mut pairs, mut trim_pending) = (Vec::<(String, CPair)>::new(), false);
    // Review C8 (C8-F1): the positions of the key are the files the runner was started with and the files its own
    // transactions wrote. A pair is a script and a state, and anyone writes one that names this key: a file that
    // appears from elsewhere is not a position the key's owner opened, and margin put into it is its maker's.
    let before: Vec<String> = json_files(dir)?;
    let adopt = |known: &mut std::collections::HashSet<String>| {
        for f in json_files(dir).unwrap_or_default() {
            if !before.contains(&f) {
                known.insert(f);
            }
        }
    };
    for path in before.clone() {
        let Ok(mut f) = ObjFile::load(&path) else { continue };
        let Ok(c) = CObj::decode(&f.redeem) else { continue };
        let mine = match &c {
            CObj::Pair(p) => (p.long_key == me) != (p.short_key == me),
            CObj::Pending(w) => w.long_key == me || w.short_key == me,
            _ => false,
        };
        if !mine {
            continue;
        }
        if !known.contains(&path) {
            println!("{path}: NOT MANAGED: it appeared while the runner was running and the runner did not write it. If it is a position you opened, restart the runner");
            continue;
        }
        if let Some(n) = node.as_mut() {
            let s = seen.entry(path.clone()).or_default();
            if crate::cmds::refresh(n, &mut f, net).is_err() {
                // Spent (a claim, a hand-over, this runner's own transaction), or just written and not accepted
                // yet: out of the way once the node has shown it before, or has not shown it for three rounds.
                s.misses += 1;
                if s.at_node || s.misses >= 3 {
                    let gone = std::path::Path::new(dir).join("spent");
                    let _ = std::fs::create_dir_all(&gone);
                    if let Some(name) = std::path::Path::new(&path).file_name() {
                        let _ = std::fs::rename(&path, gone.join(name));
                    }
                    seen.remove(&path);
                }
                continue;
            }
            (s.at_node, s.misses) = (true, 0);
        }
        match c {
            CObj::Pending(w) => {
                let own = (if w.side == LONG { w.long_key } else { w.short_key }) == me;
                let Some(landed) = f.daa else { continue };
                if w.kind == KIND_TRIM {
                    trim_pending |= own;
                    // A trim settles (or, void, is restored) at once.
                    match sub(&["legacy c-finalize", "--pending", &path]) {
                        Ok(()) => {
                            done += 1;
                            adopt(known);
                        }
                        Err(x) => println!("not finalized: {x}"),
                    }
                } else if w.kind == KIND_LIQ && own && w.valid_at(landed as i64) && w.cure_bound != 0 {
                    println!("a position of yours is being liquidated: curing it");
                    match sub(&["legacy c-cure", "--pending", &path]) {
                        Ok(()) => {
                            done += 1;
                            adopt(known);
                        }
                        Err(x) => println!("NOT CURED: {x}"),
                    }
                }
            }
            CObj::Pair(p) => pairs.push((path, p)),
            _ => {}
        }
    }
    // The price of each market: the newest signed price an epoch table attests.
    let mut prices: Vec<([u8; 32], R<(String, Vec<String>, Attestation)>)> = vec![];
    for (_, p) in &pairs {
        if !prices.iter().any(|(id, _)| *id == p.m.id()) {
            prices.push((p.m.id(), newest_attested(&p.m, signed_prices, &[dir, epoch_tables], t, node, net)));
        }
    }
    let mut pos = Vec::<ThinPosition>::new();
    let mut proofs = Vec::<(String, Vec<String>)>::new();
    for (path, p) in pairs {
        match &prices.iter().find(|(id, _)| *id == p.m.id()).expect("a price or its absence for every market").1 {
            Ok((epoch_table, files, att)) => {
                // Review C8 (C8-F2): a pair nobody keeps alive settles at its entry, where a side trimmed past its
                // entry is owed nothing: the runner renews a lease in its second half, with the signed price it prices by.
                if t >= p.expiry - p.m.p.term / 2 && att.t0 >= p.keep_alive_from() {
                    let mut args = vec!["legacy c-keep-alive", "--pair", path.as_str(), "--epoch-table", epoch_table.as_str()];
                    for tf in files {
                        args.extend(["--signed-price", tf.as_str()]);
                    }
                    match sub(&args) {
                        Ok(()) => {
                            done += 1;
                            adopt(known);
                            continue;
                        }
                        Err(e) => println!("lease not renewed: {e}"),
                    }
                }
                pos.push(position_of(&path, p, &me, att.p, alert, target));
                proofs.push((epoch_table.clone(), files.clone()));
            }
            Err(x) => println!("{path}: not watched this round: {x}"),
        }
    }
    let mut left: Vec<(usize, i64)> = pos.iter().enumerate().filter(|(_, x)| x.need.is_none() && x.free > 0).map(|(i, x)| (i, x.free)).collect();
    left.sort_by_key(|(_, f)| std::cmp::Reverse(*f));
    for x in pos.iter().filter(|x| x.need.is_some_and(|(d, _)| d > 0)) {
        let (delta, cost) = x.need.unwrap();
        println!("the {} of {} is {:.2} % from its liquidation at {} KAS: it needs {} KAS", side_word(x.sd), x.path, x.dist_bps as f64 / 100.0, fmt_kas(x.px as i128), fmt_kas(cost as i128));
        if t >= x.p.expiry - x.p.m.p.term / 4 {
            println!("REFUSED: no margin is put into {}: its lease is in its last quarter and was not renewed (a pair that lapses settles at its entry, whatever was added)", x.path);
            continue;
        }
        // From the wallet when it holds enough (what an earlier trim freed is there); otherwise from the positions
        // that have margin above maintenance, one trim at a time.
        match sub(&["legacy c-add-margin", "--pair", &x.path, "--side", side_word(x.sd), "--delta", &fmt_kas(delta as i128)]) {
            Ok(()) => {
                done += 1;
                adopt(known);
                continue;
            }
            Err(e) => println!("not added from the wallet: {e}"),
        }
        if trim_pending {
            println!("a trim of yours is pending: its margin is added once it is paid");
            continue;
        }
        // With what the three transactions cost, so that the wallet's float for fees is not what pays the margin.
        let mut rest = cost + FEE_FLOAT;
        for (i, f) in left.iter_mut().filter(|(_, f)| *f > 0) {
            if rest <= 0 {
                break;
            }
            let take = rest.min(*f).max(kpf_protocol::state::PLAIN_DUST).min(*f);
            let s = &pos[*i];
            let (epoch_table, files) = &proofs[*i];
            let mut args = vec!["legacy c-trim", "--pair", s.path.as_str(), "--side", side_word(s.sd), "--epoch-table", epoch_table.as_str()];
            let amount = fmt_kas(take as i128);
            args.extend(["--take", amount.as_str()]);
            for tf in files {
                args.extend(["--signed-price", tf.as_str()]);
            }
            match sub(&args) {
                Ok(()) => {
                    done += 1;
                    adopt(known);
                    *f -= take;
                    rest -= take;
                }
                Err(e) => println!("not trimmed: {e}"),
            }
        }
        if rest > 0 {
            println!("WARNING: {} KAS of what {} needs is not covered by the wallet or by the free margin of your other positions", fmt_kas(rest as i128), x.path);
        }
    }
    Ok(done)
}

/// `legacy c-margin-run`: the positions of one key kept linked, unattended. Every `--every-secs` (default 30, at least 10) it
/// reads the object files of `--dir` that are positions of `--key` (one query each), prices each market by the newest
/// signed price of `--signed-prices` that an epoch table of `--epoch-tables` attests (both default to `--dir`), and acts: a position within
/// `--alert-bps` (default 300) of its liquidation gets the margin that moves the line `--target-bps` (default 1,000)
/// away, from the wallet if it holds it and otherwise by trimming the positions that have margin above maintenance
/// (`legacy c-trim`, then `legacy c-finalize`, then `legacy c-add-margin` on the next rounds); a pending liquidation of a position is
/// cured; a pending trim is finalized. The key signs and funds everything, new object files are written into
/// `--dir` and spent ones moved to `--dir/spent`. Without `--submit` it builds and verifies only. While it runs the
/// positions are cross-margined; when it stops each is liquidated on its own.
pub fn cross_run_cmd(a: &Args) -> R<()> {
    a.only(&["key", "dir", "signed-prices", "epoch-tables", "alert-bps", "target-bps", "every-secs", "count", "once", "node", "daa", "submit", "funding", "fee-rate"])?;
    let net = network(a)?;
    let me = keys::party(a.need("key")?, net)?;
    a.need("dir")?;
    let (alert, target) = (int_or(a, "alert-bps", 300)?, int_or(a, "target-bps", 1_000)?);
    if alert < 0 || target <= alert || target >= BPS {
        return Err("--alert-bps is at least 0 and below --target-bps, which is below 10000".into());
    }
    let every = int_or(a, "every-secs", 30)?.max(10) as u64;
    let count = if a.has("once") { 1 } else { int_or(a, "count", 0)? };
    let mut node = connect(a)?;
    let live = node.is_some();
    if !live && !a.has("daa") {
        return Err("give --node URL, or --daa N for one round without a node".into());
    }
    println!("cross margin for {}: positions in {}, a round every {every} s", p2pk_address(&me, net), a.need("dir")?);
    let (mut rounds, mut seen) = (0i64, Default::default());
    let mut known: std::collections::HashSet<String> = json_files(a.need("dir")?)?.into_iter().collect();
    loop {
        rounds += 1;
        match now(a, &mut node) {
            Ok(t) => match cross_round(a, net, &mut node, me, t as i64, alert, target, &mut seen, &mut known) {
                Ok(n) => println!("round {rounds} at DAA {t}: {n} transaction(s)"),
                Err(x) => println!("round {rounds} at DAA {t}: {x}"),
            },
            Err(x) => println!("round {rounds}: the node did not answer: {x}"),
        }
        // Without a node: one round, or `--count` rounds of the same present (a trial).
        if (count > 0 && rounds >= count) || (!live && count == 0) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(every));
    }
    Ok(())
}

/// `legacy c-position`: the positions of `--me` as one position, at the feed's price (`--price P` for every market, or
/// `--price-of MARKET=P` by the first hex digits of a market id): what each side is worth, where it is liquidated and
/// how far that is, and the margin it has above maintenance (what `legacy c-trim` frees at that price). A position within
/// `--alert-bps` (default 300: 3 %) of its liquidation is named with what moves the line `--target-bps` (default
/// 1,000) away, and the positions whose free margin covers it: cross margin is moved, not shared, and a position is
/// liquidated on its own. Exit code 3 when a position needs margin. One query per object file with `--node`.
pub fn account_cmd(a: &Args) -> R<()> {
    a.only(&["me", "object", "scan", "price", "price-of", "alert-bps", "target-bps", "node"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let me = keys::party(a.need("me")?, net)?;
    let all = if a.has("price") { Some(price(a, "price")?) } else { None };
    let mut by_market: Vec<(String, i64)> = vec![];
    for s in a.all("price-of") {
        let (m, p) = s.split_once('=').ok_or("--price-of takes MARKET=P (the first hex digits of a market id, and its price)")?;
        by_market.push((m.to_lowercase(), kas(p)?));
    }
    let (alert, target) = (int_or(a, "alert-bps", 300)?, int_or(a, "target-bps", 1_000)?);
    if alert < 0 || target <= alert || target >= BPS {
        return Err("--alert-bps is at least 0 and below --target-bps, which is below 10000".into());
    }
    let mut files: Vec<String> = a.all("object").iter().map(|s| s.to_string()).collect();
    for d in a.all("scan") {
        for ent in std::fs::read_dir(d).map_err(|x| format!("--scan {d}: {x}"))?.flatten() {
            let p = ent.path();
            if p.extension().is_some_and(|x| x == "json") {
                files.push(p.to_string_lossy().into_owned());
            }
        }
    }
    files.sort();
    let (mut pos, mut claims) = (Vec::<ThinPosition>::new(), 0);
    for path in &files {
        let Ok(mut f) = ObjFile::load(path) else { continue };
        let Ok(c) = CObj::decode(&f.redeem) else { continue };
        let p = match c {
            CObj::Pair(p) if p.long_key == me || p.short_key == me => p,
            CObj::Pending(w) if w.long_key == me || w.short_key == me => {
                claims += 1;
                continue;
            }
            _ => continue,
        };
        if let Some(n) = node.as_mut() {
            if let Err(x) = crate::cmds::refresh(n, &mut f, net) {
                println!("-- {path}: NOT AT THE NODE ({x}): spent by a claim, a renewal, a hand-over or a settlement; not counted");
                continue;
            }
        }
        if p.long_key == p.short_key {
            println!("-- {path}: both sides are yours ({} KAS): no position, `legacy c-coop-close` takes it out", fmt_kas(f.amount as i128));
            continue;
        }
        let id = to_hex(&p.m.id());
        let px = match by_market.iter().find(|(m, _)| id.starts_with(m.as_str())).map(|(_, v)| *v).or(all) {
            Some(v) => v,
            None => return Err(format!("no price for the market {}: give --price P or --price-of {}=P", &id[..16], &id[..8])),
        };
        pos.push(position_of(path, p, &me, px, alert, target));
    }
    if pos.is_empty() {
        println!("no position of this key in the files given");
        return Ok(());
    }
    println!("{:<5} {:>12} {:>14} {:>14} {:>14} {:>14} {:>9} {:>14}  file", "side", "units", "price", "bound", "worth", "liquidated at", "away", "free margin");
    for x in &pos {
        println!(
            "{:<5} {:>12} {:>14} {:>14} {:>14} {:>14} {:>8.2}% {:>14}  {}",
            side_word(x.sd),
            fmt_units(x.p.size as i128, x.p.m.p.scale as i128),
            fmt_kas(x.px as i128),
            fmt_kas(if x.sd == LONG { x.p.bl } else { x.p.bs } as i128),
            fmt_kas(x.value as i128),
            fmt_kas(x.line as i128),
            x.dist_bps as f64 / 100.0,
            fmt_kas(x.free as i128),
            x.path
        );
    }
    let (equity, free): (i64, i64) = (pos.iter().map(|x| x.value).sum(), pos.iter().map(|x| x.free).sum());
    println!("position: {} position(s) worth {} KAS; {} KAS of it is margin above maintenance (`legacy c-trim` frees it at these prices)", pos.len(), fmt_kas(equity as i128), fmt_kas(free as i128));
    if claims > 0 {
        println!("{claims} pending claim(s) on your positions are not counted: `legacy c-watch --me` says what they need");
    }
    let needy: Vec<&ThinPosition> = pos.iter().filter(|x| x.need.is_some_and(|(d, _)| d > 0)).collect();
    if needy.is_empty() {
        println!("no position is within {:.2} % of its liquidation", alert as f64 / 100.0);
        return Ok(());
    }
    let mut left: Vec<(usize, i64)> = pos.iter().enumerate().filter(|(_, x)| x.need.is_none() && x.free > 0).map(|(i, x)| (i, x.free)).collect();
    left.sort_by_key(|(_, f)| std::cmp::Reverse(*f));
    for x in &needy {
        let (delta, cost) = x.need.unwrap();
        println!(
            "ACT: the {} of {} is {:.2} % from its liquidation ({} KAS). {} KAS move its bound by {} and the line {:.0} % away:",
            side_word(x.sd),
            x.path,
            x.dist_bps as f64 / 100.0,
            fmt_kas(x.line as i128),
            fmt_kas(cost as i128),
            fmt_kas(delta as i128),
            target as f64 / 100.0
        );
        let mut rest = cost;
        for (i, f) in left.iter_mut().filter(|(_, f)| *f > 0) {
            if rest <= 0 {
                break;
            }
            let take = rest.min(*f);
            *f -= take;
            rest -= take;
            let s = &pos[*i];
            println!("  kpf legacy c-trim --pair {} --side {} --take {} --epoch-table EPOCH_TABLE --signed-price TICKS... --key YOU    (then `legacy c-finalize` on the pending part it writes)", s.path, side_word(s.sd), fmt_kas(take as i128));
        }
        if rest > 0 {
            println!("  the free margin of your other positions does not cover {} KAS of it: that comes from your wallet", fmt_kas(rest as i128));
        }
        println!("  kpf legacy c-add-margin --pair {} --side {} --delta {} --key YOU", x.path, side_word(x.sd), fmt_kas(delta as i128));
    }
    Err(format!("{ACT_NOW}: {} position(s) need margin", needy.len()))
}

/// `legacy c-quote`: what each side of a pair is worth at given prices, and where each side is liquidated.
pub fn quote_cmd(a: &Args) -> R<()> {
    a.only(&["pair", "prices", "node"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let lp = pair_of(a, "pair", &mut node, net)?;
    let p = &lp.s;
    println!("{}", pair_line(p));
    println!("{:>16} {:>16} {:>16}  state", "price", "long", "short");
    let prices: Vec<i64> = match a.get("prices") {
        Some(s) => s.split(',').map(kas).collect::<R<_>>()?,
        None => (0..=8).map(|i| p.bl + (p.bs - p.bl) * i / 8).collect(),
    };
    for f in prices {
        let st = if p.long_liquidatable(f) {
            "long liquidatable"
        } else if p.short_liquidatable(f) {
            "short liquidatable"
        } else {
            ""
        };
        println!("{:>16} {:>16} {:>16}  {st}", fmt_kas(f as i128), fmt_kas(p.long_at(f) as i128), fmt_kas(p.short_at(f) as i128));
    }
    Ok(())
}

// ---------------------------------------------------------------- the cross-margin position (docs/DESIGN-COMMITTEE.md 3b)

fn xside(s: &str) -> R<i64> {
    match s.to_ascii_lowercase().as_str() {
        "a" | "owner" | "1" => Ok(SIDE_A),
        "b" | "counterparty" | "2" => Ok(SIDE_B),
        _ => Err(format!("side must be a (the position's owner) or b (its counterparty), not `{s}`")),
    }
}

fn xside_word(sd: i64) -> &'static str {
    if sd == SIDE_A {
        "the owner (a)"
    } else {
        "the counterparty (b)"
    }
}

fn leg_line(i: usize, l: &XLeg) -> String {
    format!("leg {}: {} {} units of market {} from {} KAS", i + 1, if l.dir == LONG { "long" } else { "short" }, fmt_units(l.size as i128, l.scale as i128), &to_hex(&l.market)[..16], fmt_kas(l.entry as i128))
}

/// What a position says: its legs, its margins, and with prices what each party is owed and who can be liquidated.
pub(crate) fn cross_state(x: &Cross, prices: Option<[i64; 2]>, t: Option<i64>, net: Network) {
    println!("owner (a) {}   counterparty (b) {}", p2pk_address(&x.a_key, net), p2pk_address(&x.b_key, net));
    for (i, l) in x.legs.iter().enumerate().filter(|(_, l)| l.size > 0) {
        println!("{}", leg_line(i, l));
        // Review C9 (C9-F3): nothing on chain ties a leg's market to its committee; whoever is handed a position reads
        // both whole and compares them with the market file it checked (`market check`).
        println!("       market {}   priced by the committee {}", to_hex(&l.market), to_hex(&l.committee));
    }
    println!("margin: a {} KAS, b {} KAS (the pot {} KAS); maintenance {} % of the notional, tolerance {} %", fmt_kas(x.a_margin as i128), fmt_kas(x.b_margin as i128), fmt_kas(x.pot() as i128), x.t.mmr_bps as f64 / 100.0, x.t.g_bps as f64 / 100.0);
    // Review C15 (C15-F1): every term, for a position carries its own.
    println!(
        "terms: a claim lands within {} DAA of its time ({}); a liquidation is cured within {} DAA ({}); its fee {} % of the notional, at least {} KAS; a lease of {} DAA, settled at the entries {} DAA after it; {} DAA of quiet before a party's entry; carrier {} KAS",
        x.t.late_daa,
        secs(x.t.late_daa),
        x.t.grace_daa,
        secs(x.t.grace_daa),
        x.t.liq_fee_bps as f64 / 100.0,
        fmt_kas(x.t.keeper_fee_min as i128),
        x.t.term,
        x.t.idle_daa,
        x.t.quiet_daa,
        fmt_kas(x.t.carrier as i128)
    );
    if let Some(p) = prices {
        let state = if x.liquidatable(SIDE_A, p) {
            "the OWNER (a) can be LIQUIDATED at these prices"
        } else if x.liquidatable(SIDE_B, p) {
            "the COUNTERPARTY (b) can be LIQUIDATED at these prices"
        } else {
            "neither party can be liquidated at these prices"
        };
        let v = x.view(p, None);
        let legs: Vec<String> = x.legs.iter().enumerate().filter(|(_, l)| l.size > 0).map(|(i, l)| format!("leg {} {} KAS", i + 1, fmt_kas(l.gain(x.counted(p)[i]) as i128))).collect();
        println!("at {} / {} KAS: a is owed {} KAS ({}), b {} KAS; the notional is {} KAS and its maintenance {} KAS; {state}", fmt_kas(p[0] as i128), fmt_kas(p[1] as i128), fmt_kas(x.a_at(p) as i128), legs.join(", "), fmt_kas(x.owed_at(SIDE_B, p) as i128), fmt_kas(v.notional as i128), fmt_kas(x.maint(v.notional) as i128));
        for sd in [SIDE_A, SIDE_B] {
            match x.close_pay(sd, p) {
                Some(v) => println!("  a close by {} pays it {} KAS (each price moved by the tolerance against it)", xside_word(sd), fmt_kas(v as i128)),
                None => println!("  {} cannot close at these prices: it would be below the maintenance", xside_word(sd)),
            }
        }
    }
    match t {
        Some(t) if t >= x.lapse_from() as i64 => println!("LAPSED: anyone can settle this position at its entries now (`legacy x-lapse-settle`): a its margin, b the rest"),
        Some(t) if t >= x.expiry => println!("the lease ENDED {} DAA ago: in {} DAA ({}) anyone settles this position at its entries; a signed price renews it (`legacy x-keep-alive`)", t - x.expiry, x.lapse_from() as i64 - t, secs(x.lapse_from() as i64 - t)),
        Some(t) => println!("lease ends in {} DAA ({}); a signed price of either leg's market from DAA {} on renews it (`legacy x-keep-alive`)", x.expiry - t, secs(x.expiry - t), x.keep_alive_from()),
        None => println!("lease until DAA {}; lapse settle from DAA {}; a signed price from DAA {} on renews it", x.expiry, x.lapse_from(), x.keep_alive_from()),
    }
}

fn xpending_state(w: &XPending, landed: Option<u64>, value: Option<u64>) {
    let (kind, who) = (if w.kind == KIND_CLOSE { "close by" } else { "liquidation of" }, xside_word(w.side));
    println!("a {kind} {who} for the time {}; proposer {}", w.t0, to_hex(&w.proposer));
    if w.kind == KIND_CLOSE {
        println!("the closer is paid {} KAS, the other party the rest", fmt_kas(w.amount as i128));
    } else {
        println!("the proposer's fee is {} KAS and the other party takes the rest; the loser cures by adding {} KAS (`legacy x-cure`)", fmt_kas(w.amount as i128), fmt_kas(w.cure_add as i128));
    }
    if !w.consistent(kpf_protocol::committee_artifacts::xkit()) {
        println!("WARNING: the position this claim carries is not the one its hashes bind: no position wrote it");
    }
    match (landed, value) {
        (Some(p), _) if w.valid_at(p as i64) => println!("VALID: landed at DAA {p}, {} after its time; finalize from DAA {} (`legacy x-finalize`)", p as i64 - w.t0, p + w.finalize_age(p as i64)),
        (Some(p), _) => println!("VOID: landed at DAA {p}, {} after its time (more than lateDaa {}): `legacy x-finalize` restores the position", p as i64 - w.t0, w.late_daa),
        (None, _) => println!("valid only if it landed by DAA {} (its DAA is unknown: give --node)", w.last_valid_landing()),
    }
}

/// The epoch table and the attestation of leg `n` (1 or 2) of a position: `--epoch-tableN T.json --tickN FILE...`.
pub(crate) fn x_att(a: &Args, n: usize, x: &Cross, node: &mut N, net: Network) -> R<(OLive<EpochTable>, Attestation)> {
    market_att(a, n, &x.legs[n - 1], node, net)
}

/// As `x_att`, of a leg given (its committee and its market are read).
pub(crate) fn market_att(a: &Args, n: usize, l: &XLeg, node: &mut N, net: Network) -> R<(OLive<EpochTable>, Attestation)> {
    let epoch_table = epoch_table_of(a, &format!("epoch-table{n}"), node, net)?;
    let files = a.all(&format!("signed-price{n}"));
    if files.is_empty() {
        return Err(format!("give the members' signed prices of leg {n}: --signed-price{n} FILE (once a member)"));
    }
    let signed_prices: Vec<SignedPrice> = files.iter().map(|f| price_from(f, &l.committee, &l.market)).collect::<R<_>>()?;
    let t0 = int_or(a, "t0", signed_prices[0].t0)?;
    let rid = epoch_table.id.map(|h| h.as_bytes()).unwrap_or([0; 32]);
    if rid != l.committee {
        return Err(format!("REFUSED: --epoch-table{n} is not of leg {n}'s committee"));
    }
    let att = Attestation::collect(&epoch_table.s, &rid, &l.market, t0, &signed_prices).map_err(|e| format!("leg {n}: no price: {e} (the epoch table serves signed prices [{}, {}))", epoch_table.s.from, epoch_table.s.until))?;
    println!("attested (leg {n}): {} KAS at DAA {t0}: {} members signed within {} % of it", fmt_kas(att.p as i128), att.bits.count_ones(), epoch_table.s.spread_bps as f64 / 100.0);
    Ok((epoch_table, att))
}

/// The epoch tables and attestations of every leg of a position, for one time.
fn x_atts(a: &Args, x: &Cross, node: &mut N, net: Network) -> R<Vec<(OLive<EpochTable>, Attestation)>> {
    let mut v = vec![x_att(a, 1, x, node, net)?];
    if x.legs[1].size > 0 {
        v.push(x_att(a, 2, x, node, net)?);
        if v[1].1.t0 != v[0].1.t0 {
            return Err(format!("REFUSED: leg 1 is attested for the time {} and leg 2 for {}: a position is priced for one time (the members of both markets sign the same DAA: `member run` puts them on one grid)", v[0].1.t0, v[1].1.t0));
        }
    }
    price_in_time(a, node, v[0].1.t0, x.t.late_daa)?;
    Ok(v)
}

/// The terms of a position from the markets of its legs: of each parameter the more careful of the two. The
/// tolerance is the larger g (review C9, C9-F3: each market's g is at least four times its committee's spread, and an
/// position whose g is below that for a leg accepts no claim), the maintenance the larger, the times a claim has the
/// shorter.
pub(crate) fn terms_of(m: &CMarket, m2: Option<&CMarket>) -> XTerms {
    let (p, q) = (&m.p, &m2.unwrap_or(m).p);
    XTerms {
        term: p.term.min(q.term),
        mmr_bps: p.mmr_bps.max(q.mmr_bps),
        g_bps: p.g_bps.max(q.g_bps),
        liq_fee_bps: p.liq_fee_bps.max(q.liq_fee_bps),
        keeper_fee_min: p.keeper_fee_min.max(q.keeper_fee_min),
        carrier: p.carrier.max(q.carrier),
        idle_daa: p.idle_daa.max(q.idle_daa),
        grace_daa: p.grace_daa.max(q.grace_daa),
        late_daa: p.late_daa.min(q.late_daa),
        quiet_daa: p.quiet_daa.max(q.quiet_daa),
    }
}

pub(crate) fn leg_of(m: &CMarket, size: i64, dir: i64, entry: i64) -> XLeg {
    XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size, dir, entry }
}

/// `legacy x-open`: a new cross-margin position between `--a` (its owner) and `--b` (its counterparty), with one or two legs
/// in committee markets, funded by the funder. The terms are market 1's (maintenance, tolerance, fee, times).
pub fn x_open_cmd(a: &Args) -> R<()> {
    only(a, &["market1", "size1", "dir1", "x1", "market2", "size2", "dir2", "x2", "a", "b", "a-margin", "b-margin"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let t = now(a, &mut node)? as i64;
    let x = cross_from_args(a, net, t)?;
    let b = x_open(&x, &fu, &fk, rate(a)?).map_err(e)?;
    cross_state(&x, Some([x.legs[0].entry, x.legs[1].entry]), Some(t), net);
    finish(a, "legacy x-open: a cross-margin position", &b, &keys, net, &mut node)
}

/// (the terms, the market's id, its committee's id, its scale and its price limit) of a committee market's file: what an
/// order of the thin family takes its template from.
pub(crate) fn market_parts(path: &str) -> R<(XTerms, [u8; 32], [u8; 32], i64, i64)> {
    let m = cmarket_from(path)?.0;
    let l = leg_of(&m, 0, LONG, 0);
    Ok((terms_of(&m, None), l.market, l.committee, l.scale, l.price_max))
}

/// The position the flags of `legacy x-open` describe (legs of one or two committee markets, the two parties, their margins),
/// its lease running from `t`. The thin family's `position open` takes the same flags.
pub(crate) fn cross_from_args(a: &Args, net: Network, t: i64) -> R<Cross> {
    let m1 = cmarket_from(a.need("market1")?)?.0;
    let mut legs = [leg_of(&m1, parse_amount(a.need("size1")?, m1.p.scale)?, side(a.need("dir1")?)?, price(a, "x1")?), XLeg::none()];
    let mut m2 = None;
    if a.has("market2") {
        let m = cmarket_from(a.need("market2")?)?.0;
        legs[1] = leg_of(&m, parse_amount(a.need("size2")?, m.p.scale)?, side(a.need("dir2")?)?, price(a, "x2")?);
        m2 = Some(m);
    }
    let x = Cross { t: terms_of(&m1, m2.as_ref()), legs, a_key: keys::party(a.need("a")?, net)?, b_key: keys::party(a.need("b")?, net)?, a_margin: price(a, "a-margin")?, b_margin: price(a, "b-margin")?, expiry: t + m1.p.term };
    Ok(x)
}

/// `legacy x-swap`: the owner's side of one or two pairs becomes one cross-margin position against the funder (the executor),
/// in one transaction: the executor takes each pair over as it is (the other party of each pair keeps what it had),
/// and funds the position in which the owner holds both positions and one margin. `--x1`/`--x2` are the prices the two
/// agree (the position's entries); `--a-margin` what the owner is owed there (default: what its sides are worth at
/// those prices), `--b-margin` what the executor posts. The owner's key (`--key`) signs the pairs, the funder's the
/// funding: both key files on this machine.
pub fn x_swap_cmd(a: &Args) -> R<()> {
    only(a, &["pair1", "side1", "x1", "nb1", "pair2", "side2", "x2", "nb2", "a-margin", "b-margin"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let p1 = pair_of(a, "pair1", &mut node, net)?;
    let s1 = side(a.need("side1")?)?;
    let x1 = price(a, "x1")?;
    let mut pairs = vec![(p1.clone(), s1, price_or(a, "nb1", swap_bound(&p1.s, s1))?)];
    let mut legs = [leg_of(&p1.s.m, p1.s.size, s1, x1), XLeg::none()];
    let mut worth = side_worth(&p1.s, s1, x1);
    let mut m2 = None;
    if a.has("pair2") {
        let p2 = pair_of(a, "pair2", &mut node, net)?;
        m2 = Some(p2.s.m);
        let (s2, x2) = (side(a.need("side2")?)?, price(a, "x2")?);
        legs[1] = leg_of(&p2.s.m, p2.s.size, s2, x2);
        worth += side_worth(&p2.s, s2, x2);
        pairs.push((p2.clone(), s2, price_or(a, "nb2", swap_bound(&p2.s, s2))?));
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let t = now(a, &mut node)? as i64;
    let a_key = if s1 == LONG { p1.s.long_key } else { p1.s.short_key };
    let a_margin = price_or(a, "a-margin", worth)?;
    let x = Cross { t: terms_of(&p1.s.m, m2.as_ref()), legs, a_key, b_key: fk, a_margin, b_margin: price(a, "b-margin")?, expiry: t + p1.s.m.p.term };
    let refs: Vec<(&OLive<CPair>, i64, i64)> = pairs.iter().map(|(p, s, nb)| (p, *s, *nb)).collect();
    let (b, parts) = x_swap(&refs, &x, &fu, &fk, rate(a)?).map_err(e)?;
    println!("the owner gives up position(s) worth {} KAS at the agreed prices and is owed {} KAS in the position ({} KAS is the counterparty's price for the swap)", fmt_kas(worth as i128), fmt_kas(a_margin as i128), fmt_kas((worth - a_margin) as i128));
    for p in &parts {
        println!("the counterparty holds: {}", pair_line(p));
    }
    cross_state(&x, Some([x.legs[0].entry, x.legs[1].entry]), Some(t), net);
    finish(a, "legacy x-swap: positions become one cross-margin position", &b, &keys, net, &mut node)
}

/// `legacy x-show`: a position at given prices: what each party is owed, the maintenance, who can be liquidated, what a
/// close pays.
pub fn x_show_cmd(a: &Args) -> R<()> {
    a.only(&["account", "price1", "price2", "node", "daa"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let x = cross_of(a, "account", &mut node, net)?;
    let t = if a.has("daa") || node.is_some() { Some(now(a, &mut node)? as i64) } else { None };
    let p = if a.has("price1") { Some([price(a, "price1")?, price_or(a, "price2", 0)?]) } else { None };
    if p.is_some() && x.s.legs[1].size > 0 && !a.has("price2") {
        return Err("the position has two legs: give --price1 and --price2".into());
    }
    cross_state(&x.s, p, t, net);
    println!("the position holds {} KAS", fmt_kas(x.value as i128));
    Ok(())
}

fn x_claim(a: &Args, kind: i64, title: &str) -> R<()> {
    only(a, &["account", "side", "epoch-table1", "signed-price1", "epoch-table2", "signed-price2", "t0", "proposer"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let x = cross_of(a, "account", &mut node, net)?;
    let sd = xside(a.need("side")?)?;
    let atts = x_atts(a, &x.s, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let proposer = match a.get("proposer") {
        Some(p) => keys::party(p, net)?,
        None => fk,
    };
    let refs: Vec<(&OLive<EpochTable>, &Attestation)> = atts.iter().map(|(t, at)| (t, at)).collect();
    let (b, w) = x_propose(&x, &refs, kind, sd, proposer, &fu, &fk, rate(a)?).map_err(e)?;
    if kind == KIND_CLOSE {
        println!("close: {} is paid {} KAS, the other party the rest of the position ({} KAS); settles at once with `legacy x-finalize`", xside_word(sd), fmt_kas(w.amount as i128), fmt_kas((x.value as i64 - w.amount) as i128));
    } else {
        println!("liquidation of {}: the fee {} KAS goes to {}; the loser can cure for {} DAA ({}) by adding {} KAS (`legacy x-cure`), then `legacy x-finalize`", xside_word(sd), fmt_kas(w.amount as i128), p2pk_address(&w.proposer, net), w.grace_daa, secs(w.grace_daa), fmt_kas(w.cure_add as i128));
    }
    finish(a, title, &b, &keys, net, &mut node)
}

/// `legacy x-close`: a party closes the position at the attested prices of its legs (its key signs).
pub fn x_close_cmd(a: &Args) -> R<()> {
    x_claim(a, KIND_CLOSE, "legacy x-close: a position closed at the attested prices")
}

/// `legacy x-liquidate`: anyone liquidates the side of a position the attested prices put below the maintenance.
pub fn x_liquidate_cmd(a: &Args) -> R<()> {
    x_claim(a, KIND_LIQ, "legacy x-liquidate: a position liquidated at the attested prices")
}

/// `legacy x-finalize`: settle a pending claim on a position, or restore a void one.
pub fn x_finalize_cmd(a: &Args) -> R<()> {
    only(a, &["pending"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let w = xpending_of(a, "pending", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, s) = x_finalize(&w, &fu, &fk, rate(a)?).map_err(e)?;
    let after = w.daa as i64 - w.s.t0;
    match &s {
        XSettlement::Close { a: pa, b: pb } => println!("valid (landed {after} DAA after its time): the owner {} KAS, the counterparty {} KAS", fmt_kas(*pa as i128), fmt_kas(*pb as i128)),
        XSettlement::Forfeit { fee, winner, rest } => println!("valid: {} KAS to the winner {}, the proposer's fee {} KAS", fmt_kas(*rest as i128), p2pk_address(winner, net), fmt_kas(*fee as i128)),
        XSettlement::Restore { .. } => println!("VOID: the claim landed {after} DAA after its time (more than lateDaa {}): the position is restored", w.s.late_daa),
    }
    finish(a, "legacy x-finalize", &b, &keys, net, &mut node)
}

/// `legacy x-cure`: the loser of a pending liquidation of a position adds the margin it needs.
pub fn x_cure_cmd(a: &Args) -> R<()> {
    only(a, &["pending"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let w = xpending_of(a, "pending", &mut node, net)?;
    if !w.s.valid_at(w.daa as i64) {
        return Err(format!("REFUSED: this claim is void (it landed {} DAA after its time, more than lateDaa {}): do not add margin; `legacy x-finalize` restores the position as it was", w.daa as i64 - w.s.t0, w.s.late_daa));
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, c) = x_cure(&w, &fu, &fk, rate(a)?).map_err(e)?;
    println!("cured: {} KAS added; the margins are now a {} KAS, b {} KAS", fmt_kas(w.s.cure_add as i128), fmt_kas(c.a_margin as i128), fmt_kas(c.b_margin as i128));
    finish(a, "legacy x-cure", &b, &keys, net, &mut node)
}

/// `legacy x-add-margin`: a party adds `--amount` KAS to its margin of a position.
pub fn x_add_margin_cmd(a: &Args) -> R<()> {
    only(a, &["account", "side", "amount"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let x = cross_of(a, "account", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, c) = x_add_margin(&x, xside(a.need("side")?)?, price(a, "amount")?, &fu, &fk, rate(a)?).map_err(e)?;
    println!("margin: a {} KAS, b {} KAS", fmt_kas(c.a_margin as i128), fmt_kas(c.b_margin as i128));
    finish(a, "legacy x-add-margin", &b, &keys, net, &mut node)
}

/// `legacy x-keep-alive`: renew a position's lease with an attested signed price of one of its legs' markets.
pub fn x_keep_alive_cmd(a: &Args) -> R<()> {
    only(a, &["account", "leg", "epoch-table1", "signed-price1", "epoch-table2", "signed-price2", "t0"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let x = cross_of(a, "account", &mut node, net)?;
    let leg = int_or(a, "leg", 1)? as usize;
    if !(1..=2).contains(&leg) || x.s.legs[leg - 1].size == 0 {
        return Err("--leg is 1 or 2, a leg the position has".into());
    }
    let (epoch_table, att) = x_att(a, leg, &x.s, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, c) = x_keep_alive(&x, leg, &epoch_table, &att, &fu, &fk, rate(a)?).map_err(e)?;
    println!("lease until DAA {} (was {})", c.expiry, x.s.expiry);
    finish(a, "legacy x-keep-alive", &b, &keys, net, &mut node)
}

/// `legacy x-lapse-settle`: settle a position nobody kept alive at its entries.
pub fn x_lapse_cmd(a: &Args) -> R<()> {
    only(a, &["account"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let x = cross_of(a, "account", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    finish(a, "legacy x-lapse-settle", &x_lapse_settle(&x, &fu, &fk, rate(a)?).map_err(e)?, &keys, net, &mut node)
}

/// `legacy x-coop-close`: both parties end a position: the owner is paid `--a-pay`, the counterparty the rest less the fee.
pub fn x_coop_close_cmd(a: &Args) -> R<()> {
    a.only(&["account", "a-pay", "key", "node", "out-dir", "no-save", "submit", "fee-rate", "daa"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let x = cross_of(a, "account", &mut node, net)?;
    let keys = crate::cmds::funder_and_keys(a, false)?.map(|f| f.keys).ok_or("give both parties' keys: --key A --key B")?;
    let b = x_coop_close(&x, price(a, "a-pay")? as u64, rate(a)?).map_err(e)?;
    finish(a, "legacy x-coop-close", &b, &keys, net, &mut node)
}
