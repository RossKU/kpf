//! The loops answer (decision 349 of docs/DESIGN-STAKE-CAP.md; docs/DESIGN-PQ.md 3.7 listed it as not built). A charge
//! that somebody contests is a dispute of judge stake, and whoever leads when a round closes is right: an honest member
//! whose charge nobody answers in a round is slashed, and a liar that answers its own charge last stands. So:
//!
//! - **a member's loop** (`member run --answer --judge-stake FILE --feed-log FILE`) finds every open charge on its
//!   member's key and its market by the seal that stands under the committee's id, whoever filed it, against its place or
//!   its exit; where the charge is contested and NO leads, and the loop's own feed agrees with the price the key signed,
//!   it answers on YES. It delivers the verdict where YES leads as the round closes, settles the charge then (the bond to
//!   the member), and pays its stake back out of the pool.
//! - **a loop that brought a charge** (`executor run`, job `charge`) raises it on NO where it was answered on YES and the
//!   loop's own feed still says that the price was a lie.
//!
//! Neither joins a side it does not take the lead with: a stake on the side that loses is lost. Neither puts more judge
//! stake into answers than `--answer-max` KAS (`ANSWER_MAX` where it is not said), counted over thirty days, but for what
//! came back (`Answers::log`); an alarm says where the cap, or the stake the loop holds, stops it. Each answer spends the
//! dispute's one output, so of two loops of one key one answer lands, and the other loop then finds its side leading; one
//! that waits at the node and takes the lead is left to land.

use std::io::Write as _;

use super::hold::*;
use super::*;
use kpf_protocol::committee::Charge;
use kpf_protocol::committee_build::CObj;
use kpf_protocol::judge::{Js, NO, STATUS_FREE, YES};
use kpf_protocol::oracle_build::{self as ob, OObj};

/// What a loop puts into answers at the most where `--answer-max` is not said: 500 KAS of judge stake (the testnet's
/// least judge stake is 100 KAS, so that is an answer to a contest of 100 and one more round).
pub(super) const ANSWER_MAX: i64 = 50_000_000_000;

/// How far back an answer that did not come back counts against `--answer-max`: thirty days.
const COUNTED_DAA: i64 = 25_920_000;

/// The most transactions of one round read to see what paid an answer back.
const BACK_MAX: usize = 16;

/// What the loop answers charges with.
#[derive(Default)]
pub(super) struct Answers {
    /// `--answer-max`, in sompi.
    max: i64,
    /// The journal of its answers: beside a member's key, so that every loop of that key's file counts one sum; in the
    /// folder of a participant's loop. A line an answer (its receipt, the stake it was, its value, when), and one where it
    /// came back.
    log: PathBuf,
    /// The member's key and market whose charges the loop defends (a member's loop).
    defend: Option<([u8; 32], [u8; 32])>,
    /// The committee's spread, the tolerance a member's own reading is held to beside the loop's margin.
    spread: std::cell::Cell<i64>,
}

impl Answers {
    pub(super) fn of(a: &Args, log: PathBuf) -> R<Answers> {
        let max = if a.has("answer-max") { crate::cmds::price(a, "answer-max")? } else { ANSWER_MAX };
        if max < 0 {
            return Err("--answer-max KAS is 0 or more (0: the loop answers no charge, and says so)".into());
        }
        Ok(Answers { max, log, ..Default::default() })
    }

    pub(super) fn defends(&self, ch: &Charge) -> bool {
        ch.p.struck && self.defend == Some((ch.stake_key, ch.market))
    }
}

fn op_said(o: &TransactionOutpoint) -> String {
    format!("{}:{}", o.transaction_id, o.index)
}

/// The answers of the journal that count at `now`: of the last thirty days, not come back.
fn standing(w: &Watch, now: i64) -> Vec<Value> {
    let v: Vec<Value> = std::fs::read_to_string(&w.ans.log).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let back: HashSet<&str> = v.iter().filter_map(|l| l["back"].as_str()).collect();
    v.iter().filter(|l| l["answer"].as_str().is_some_and(|r| !back.contains(r)) && l["daa"].as_i64().is_some_and(|d| d + COUNTED_DAA > now)).cloned().collect()
}

fn journal(w: &Watch, line: Value) -> R<()> {
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&w.ans.log).map_err(|x| format!("{}: {x} (the journal of the loop's answers must be writable: none is sent without it)", w.ans.log.display()))?;
    writeln!(f, "{line}").map_err(e)
}

/// The answer the judge stake at `stake` was put into was dropped by the node: it counts no more.
pub(super) fn dropped(w: &Watch, stake: &TransactionOutpoint) {
    let op = op_said(stake);
    // (Whatever its age: no line older than the count matters.)
    for l in standing(w, 0).iter().filter(|l| l["stake"].as_str() == Some(op.as_str())) {
        let _ = journal(w, json!({ "back": l["answer"], "how": "dropped" }));
    }
}

/// The answers that came back: each free judge stake at its owner's address that a transaction paid out of the answer's
/// receipt (the pool's settle, whoever sent it) ends that answer's count, and its file is written into the folder where
/// it has none, so that the loop holds it free again. Whether a file was written.
pub(super) fn came_back(w: &Watch, node: &mut N, now: i64) -> bool {
    let open = standing(w, now);
    if open.is_empty() {
        return false;
    }
    let Some(n) = node.as_mut() else { return false };
    let mut free: Vec<(Vec<u8>, i64)> = vec![];
    for l in &open {
        let (Some(r), Some(d)) = (l["free"].as_str().and_then(|h| kpf_protocol::error::from_hex(h).ok()), l["daa"].as_i64()) else { continue };
        match free.iter_mut().find(|(x, _)| *x == r) {
            Some((_, from)) => *from = d.min(*from),
            None => free.push((r, d)),
        }
    }
    let (mut wrote, mut read) = (false, 0);
    for (redeem, from) in free {
        let Ok(list) = n.utxos(&[p2sh_address(&redeem, w.net)]) else { continue };
        for u in list.into_iter().filter(|u| u.daa as i64 >= from) {
            let key = format!("back-{}", op_said(&u.op));
            if read >= BACK_MAX || w.rt.charges_told.borrow().contains(&key) {
                continue;
            }
            read += 1;
            let got = n.accepted_at(u.daa, &u.op.transaction_id);
            // (One the node gives no more, or never will, is not asked again: BACK_MAX of them would hide the rest.)
            if matches!(got, Ok(None)) && now > u.daa as i64 + LANDED_DEPTH {
                w.rt.charges_told.borrow_mut().insert(key);
                continue;
            }
            let Ok(Some(t)) = got else { continue };
            w.rt.charges_told.borrow_mut().insert(key);
            // (A winner's stake is written at the index of its receipt: `KpfStake.settle`.)
            let Some(receipt) = t.tx.inputs.get(u.op.index as usize).map(|i| op_said(&i.previous_outpoint)) else { continue };
            let Some(l) = open.iter().find(|l| l["answer"].as_str() == Some(receipt.as_str())) else { continue };
            if journal(w, json!({ "back": receipt, "how": "won", "daa": u.daa })).is_err() {
                continue;
            }
            println!("answer: the judge stake of {} KAS put into the charge {} came back with its share, {} KAS, free again: it counts against --answer-max no more", fmt_kas(l["value"].as_i64().unwrap_or(0) as i128), l["charge"].as_str().map(|c| &c[..c.len().min(16)]).unwrap_or("?"), fmt_kas(u.amount as i128));
            let Ok(o) = OObj::decode(&redeem) else { continue };
            let p = object_path(w, &u.op, &o);
            let f = crate::files::ObjFile { op: u.op, amount: u.amount, daa: Some(u.daa), covenant_id: Default::default(), redeem: redeem.clone() };
            if !p.exists() && write_json(&p, &crate::ocmds::obj_file_json(&f, &o, w.net)).is_ok() {
                wrote = true;
            }
        }
    }
    wrote
}

/// Of `free`, the stakes (seven at the most) that hold `need` together with the least beyond it: one that does alone, the
/// smallest such, else the largest first, those the sum does without left out. `None` where they hold less.
fn chosen(free: &[Opener], need: i64) -> Option<Vec<Opener>> {
    if let Some(o) = free.iter().filter(|o| o.s.value as i64 >= need).min_by_key(|o| (o.s.value, o.path.clone())) {
        return Some(vec![o.clone()]);
    }
    let mut v = free.to_vec();
    v.sort_by_key(|o| (std::cmp::Reverse(o.s.value), o.path.clone()));
    v.truncate(kpf_protocol::judge::BATCH as usize);
    let mut sum: i64 = v.iter().map(|o| o.s.value as i64).sum();
    if sum < need {
        return None;
    }
    for k in (0..v.len()).rev() {
        if sum - v[k].s.value as i64 >= need {
            sum -= v[k].s.value as i64;
            v.remove(k);
        }
    }
    Some(v)
}

/// Whether the waiting transaction `t` puts `side` into the lead of the dispute `d` (at `op`): the stakes it deposits,
/// held to the dispute it writes.
fn takes_lead(t: &Transaction, op: &TransactionOutpoint, d: &Js, side: i64) -> bool {
    let Some(j) = t.inputs.iter().position(|i| i.previous_outpoint == *op) else { return false };
    let mut sum = 0i64;
    let mut units = 0i64;
    for (k, i) in t.inputs.iter().enumerate() {
        let stake = kpf_protocol::thin_read::pushes(&i.signature_script).and_then(|p| OObj::decode(p.last()?).ok());
        if matches!(stake, Some(OObj::Stake(s)) if s.status == STATUS_FREE && s.m == d.m) {
            let v = t.outputs.get(k).map(|o| o.value as i64).unwrap_or(0);
            sum += v;
            units += v / kpf_protocol::judge::UNIT;
        }
    }
    d.deposited(side, sum, units, 0).is_ok_and(|n| n.side == side && n.round > d.round && t.outputs.get(j).is_some_and(|o| o.script_public_key == kpf_protocol::tx::p2sh_spk(&OObj::Stake(n).redeem())))
}

/// The tolerance the loop charged the lie of its charge `ch` with: its mark's, else that of a lie seen of the same
/// committee, market and time.
fn tolerance(w: &Watch, ch: &OLive<Charge>) -> Option<i64> {
    let cid = to_hex(&ch.idb());
    charge_marks(w).iter().find(|(_, v)| v["charge"].as_str() == Some(cid.as_str())).and_then(|(_, v)| v["gBps"].as_i64()).or_else(|| lies(w, i64::MIN).into_iter().find(|l| l.committee == ch.s.committee_id && l.market == ch.s.market && l.t0 == ch.s.t0).map(|l| l.g_bps))
}

/// Decision 349: the contested charge `ch` (its file `p`, its dispute `dispute` of the file `dp`) answered where the side
/// the loop's own price is on trails: on YES a charge the loop defends, on NO one it brought. Whether the round leaves
/// the charge there (an answer sent, or one waiting at the node).
#[allow(clippy::too_many_arguments)]
pub(super) fn answer_due(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, objs: &[(String, crate::files::ObjFile, OObj)], p: &str, ch: &OLive<Charge>, dp: &str, dispute: &OLive<Js>, now: i64, alarms: &mut Vec<String>, retry: &mut Vec<u64>) -> bool {
    let d = &dispute.s;
    let defends = w.ans.defends(&ch.s);
    let side = match d.side {
        NO if defends => YES,
        YES if !defends && ch.s.pay_key == w.funder && w.jobs.contains(&"charge") => NO,
        _ => return false,
    };
    // (A contest that landed after its window lapses whichever side leads: no stake is put into it.)
    if ch.daa as i64 >= ch.s.clock + ch.s.p.daa {
        return false;
    }
    let (word, mine, lead) = if side == YES { ("YES", d.yes, d.no) } else { ("NO", d.no, d.yes) };
    let Ok(need) = d.m.p.need(lead).map(|n| (n - mine).max(0)) else { return false };
    let at = ob::resolve_from(dispute) as i64 + 1;
    let what = if defends { format!("the charge {p} on your member's key was contested: NO leads with {} KAS against {} on YES, and your stake is slashed from DAA {at}", fmt_kas(d.no as i128), fmt_kas(d.yes as i128)) } else { format!("the charge {p} was answered: YES leads with {} KAS against {} on NO, and the price is upheld from DAA {at}", fmt_kas(d.yes as i128), fmt_kas(d.no as i128)) };
    let hand = format!("unless {} KAS more of aged judge stake join {word} before it (`charge answer --dispute {dp} --charge {p} --side {} --stake FILE`)", fmt_kas(need as i128), word.to_lowercase());
    // (Said once a round of the dispute as an alarm, a plain line after.)
    let mut say = |key: &str, line: String| {
        if w.rt.charges_told.borrow_mut().insert(format!("{key}-{}-{}", to_hex(&ch.idb()), d.round)) {
            alarms.push(line);
        } else {
            println!("answer: {line}");
        }
    };
    let g = if defends { Some(w.ans.spread.get()) } else { tolerance(w, ch) };
    let Some(g) = g else {
        say("unmarked", format!("{what} {hand}: the loop did not file this charge itself and holds no lie seen of it, so it raises nothing"));
        return false;
    };
    match own_says_false(w, &ch.s.market, ch.s.t0, ch.s.price, g) {
        Some(lie) if lie != defends => {}
        Some(_) => {
            say("disagrees", format!("{what} {hand}: the loop's own price of DAA {} {}, so it answers nothing", ch.s.t0, if defends { format!("does not agree with the {} KAS the key signed", fmt_kas(ch.s.price as i128)) } else { "no longer says that it was a lie".to_string() }));
            return false;
        }
        None => {
            say("unread", format!("{what} {hand}: the loop's feed log has no reading of DAA {} (--feed-log), so it judges nothing and answers nothing", ch.s.t0));
            return false;
        }
    }
    if let Some((id, sent)) = own_waiting(w, node, &dispute.op, now) {
        println!("answer: the dispute {dp} is spent by the loop's own transaction {} sent at DAA {sent}, waiting at the node: looked at again once it lands", &id[..id.len().min(16)]);
        retry.push((sent + REPLACE_DAA) as u64);
        return true;
    }
    // (Another loop's answer, of the same key or not, that waits and takes the lead is left to land, while the round has
    // time to replace it.)
    let there = node.as_mut().and_then(|n| n.waiting_spender(&p2sh_address(&OObj::Stake(d.clone()).redeem(), w.net), &dispute.op).ok().flatten());
    if there.as_ref().is_some_and(|t| takes_lead(t, &dispute.op, d, side)) && now + REPLACE_DAA < at {
        println!("answer: a transaction waiting at the node puts {word} into the lead of the dispute {dp}: left to land");
        retry.push(now as u64 + 100);
        return true;
    }
    let (mut free, said) = openers(w, node, objs, now);
    free.retain(|o| o.s.s.m == d.m && o.s.daa as i64 + d.m.p.age <= d.anchor && o.s.value as i64 >= d.m.p.min_stake && held_for(w, &o.s.op, now).is_none());
    let Some(stakes) = chosen(&free, need) else {
        let have: i64 = free.iter().map(|o| o.s.value as i64).sum();
        say("short", format!("{what} {hand}: the loop holds {} KAS of judge stake free for it, landed {} DAA before the charge, and joins no side it does not lead with (--judge-stake FILE){}", fmt_kas(have as i128), d.m.p.age, if said.is_empty() { String::new() } else { format!("; of the files given: {}", said.join("; ")) }));
        return false;
    };
    let sum: i64 = stakes.iter().map(|o| o.s.value as i64).sum();
    let out: i64 = standing(w, now).iter().filter_map(|l| l["value"].as_i64()).sum();
    if out + sum > w.ans.max {
        say("cap", format!("{what} {hand}: --answer-max {} KAS stops the loop: {} KAS of its judge stake went into answers in the last thirty days and did not come back, and this one takes {} KAS", fmt_kas(w.ans.max as i128), fmt_kas(out as i128), fmt_kas(sum as i128)));
        return false;
    }
    let r = (|| -> R<()> {
        let coin = coin_for(w, pool, KAS_MARGIN)?;
        let live: Vec<OLive<Js>> = stakes.iter().map(|o| o.s.clone()).collect();
        let (mut b, n) = ob::deposit(dispute, side, &live, &[coin], &w.funder, crate::ocmds::rate(&w.a)?, &ob::Trust::Untraced).map_err(e)?;
        crate::fees::on_block_mass(&mut b);
        println!("answer: {what}; the loop's own price of DAA {} {}: {} KAS of its judge stake ({}) on {word}, which then leads with {} KAS against {} (decision 349 of docs/DESIGN-STAKE-CAP.md)", ch.s.t0, if defends { "agrees with what the key signed" } else { "still says that it was a lie" }, fmt_kas(sum as i128), stakes.iter().map(|o| o.path.as_str()).collect::<Vec<_>>().join(", "), fmt_kas(if side == YES { n.yes } else { n.no } as i128), fmt_kas(lead as i128));
        // (The journal first: an answer sent and not counted would let the cap be passed.)
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(&w.ans.log).map_err(|x| format!("{}: {x} (the journal of the loop's answers must be writable: none is sent without it)", w.ans.log.display()))?;
        let sg = answer_sent(w, node, &format!("charge answer on {word} (the loop's)"), &b, now, retry)?;
        let Some(txid) = sent_id(w, node, &sg) else { return Ok(()) };
        for (k, o) in stakes.iter().enumerate() {
            let receipt = TransactionOutpoint { transaction_id: sg.tx.id(), index: k as u32 + 1 };
            journal(w, json!({ "answer": op_said(&receipt), "stake": op_said(&o.s.op), "value": o.s.value, "daa": now, "charge": to_hex(&ch.idb()), "side": word, "free": to_hex(&OObj::Stake(Js::free(o.s.s.owner, d.m)).redeem()) }))?;
            crate::posts::mark_sent(&used_mark(w, &o.path), Some(txid.clone()), now, json!({ "charge": to_hex(&ch.idb()) }));
        }
        Ok(())
    })();
    match r {
        Ok(()) => true,
        Err(x) if own_waits(&x) => {
            println!("answer: {p} waits for the loop's own transaction: {x}");
            true
        }
        Err(x) => {
            alarms.push(format!("{what} {hand}: the loop's answer was not sent: {x}"));
            false
        }
    }
}

/// The answer `b` sent (`sent_c`); where another's transaction waiting at the node spends the dispute (one that does not
/// take the lead for the loop's side: a small deposit at a low fee would else hold the loop's off until the round's
/// end), sent as its replacement, at four times the rate each try, held to `--fee-max`.
fn answer_sent(w: &Watch, node: &mut N, title: &str, b: &OBuilt, now: i64, retry: &mut Vec<u64>) -> R<OSigned> {
    let x = match sent_c(w, node, title, b, now, retry, true) {
        Err(x) if x.contains("is not one of this loop's sends") => x,
        r => return r,
    };
    let mut b2 = b.clone();
    b2.mode = kpf_protocol::tx::FeeMode::Priority;
    let mut sa = send_args(w);
    sa.set("replace", "");
    let mut last = x;
    for _ in 0..6 {
        let before = b2.rate;
        b2.rate = b2.rate.saturating_mul(4);
        let mut sg = b2.sign(&w.keys).map_err(e)?;
        // (Or as much as --fee-max lets it, where that is more than the try before: decision 450.)
        let most = crate::fees::most_rate(&sa, sg.mass.priority_mass)?;
        if b2.rate > most && most > before {
            b2.rate = most;
            sg = b2.sign(&w.keys).map_err(e)?;
        }
        let p = crate::fees::Priced { rate: b2.rate, why: format!("an answer in the place of another's transaction that waits on the same dispute, {} sompi a gram", b2.rate) };
        crate::fees::held_to_cap(&sa, &p, sg.fee).map_err(|y| format!("{last}; {y}"))?;
        match crate::ocmds::finish_signed(&sa, &format!("{title} (a replacement)"), &sg, w.net, node, w.a.has("submit")) {
            Ok(()) => {
                kept_c(w, node, &sg, now);
                w.rt.spent.borrow_mut().extend(sg.tx.inputs.iter().map(|i| i.previous_outpoint));
                w.rt.change.borrow_mut().extend(change_of(w, &sg));
                w.rt.sent.borrow_mut().push(sg.tx.clone());
                return Ok(sg);
            }
            Err(y) => last = y,
        }
    }
    Err(last)
}

// ---------------------------------------------------------------- a member's loop

/// What a member's loop defends its key with (`member run --answer`): the duties `decide` of the hold on the charges of
/// its key and market alone, in its own folder, paid by its key.
pub(crate) struct Defender(Watch);

impl Defender {
    /// Of the member's arguments `a`: `dir` its folder, `key` its key (of the file `key_path`) and `keys` what it signs
    /// with (the owners of its judge stakes among them), `market` its market, `feed` its feed's log.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn of(a: &Args, net: Network, dir: &Path, key_path: &str, key: [u8; 32], keys: KeySet, market: [u8; 32], feed: Option<&str>) -> R<Defender> {
        let mut b = a.clone();
        // (What its sends write is read from its folder: decision 241.)
        b.set("out-dir", &dir.display().to_string());
        let mut w = Watch { me: vec![key], funder: key, keys, jobs: vec!["decide"], margin_bps: MARGIN_BPS_LEAST, feeds: feed.map(|f| (Some(market), f.to_string())).into_iter().collect(), ..Watch::bare(&b, net, dir, false) };
        w.ans = Answers::of(a, PathBuf::from(format!("{key_path}.answers.jsonl")))?;
        w.ans.defend = Some((key, market));
        Ok(Defender(w))
    }

    /// One round, the committee followed as `f`: the open charges on the key and market written into the folder, those
    /// somebody moved followed, answered, decided and settled, the pool's receipts paid. `coins`: the member's, free. The
    /// change its sends left, and whether a send was refused as an orphan.
    pub(crate) fn round(&self, node: &mut N, mut coins: Vec<KeyUtxo>, f: &crate::cfollow::Followed, now: i64) -> (Vec<KeyUtxo>, bool) {
        let w = &self.0;
        w.rt.round.set(w.rt.round.get() + 1);
        w.rt.spent.borrow_mut().clear();
        w.rt.change.borrow_mut().clear();
        w.rt.sent.borrow_mut().clear();
        if let Some(c) = &f.c {
            w.ans.spread.set(c.s.p.spread_bps);
        }
        for x in f.charges.iter().filter(|x| w.ans.defends(&x.ch.s)) {
            let o = OObj::C(CObj::Charge(x.ch.s));
            let p = object_path(w, &x.ch.op, &o);
            if p.exists() {
                continue;
            }
            let file = crate::files::ObjFile { op: x.ch.op, amount: x.ch.value, daa: Some(x.ch.daa), covenant_id: x.ch.id.unwrap_or_default(), redeem: o.redeem() };
            if write_json(&p, &crate::ocmds::obj_file_json(&file, &o, w.net)).is_ok() {
                println!("CHARGED: a charge says that the {} KAS your key signed for DAA {} was false ({}): where it is contested on NO, the loop answers on YES while its own feed agrees with that price (decision 349 of docs/DESIGN-STAKE-CAP.md)", fmt_kas(x.ch.s.price as i128), x.ch.s.t0, p.display());
            }
        }
        let (mut alarms, mut retry) = (vec![], vec![]);
        let mut objs = cobjs(w, node);
        // (Each writes files the next reads.)
        if adopted(w, node, &objs, now) {
            objs = cobjs(w, node);
        }
        if came_back(w, node, now) {
            objs = cobjs(w, node);
        }
        if !objs.is_empty() {
            decides(w, node, &mut coins, &objs, now, &mut alarms, &mut retry);
            pools(w, node, &mut coins, &objs, now, &mut alarms, &mut retry);
        }
        let orphan = alarms.iter().any(|x: &String| x.contains("orphan"));
        for x in alarms {
            println!("ALARM: {x}");
        }
        let spent = w.rt.spent.borrow();
        (w.rt.change.borrow().iter().filter(|c| !spent.contains(&c.outpoint)).cloned().collect(), orphan)
    }
}
