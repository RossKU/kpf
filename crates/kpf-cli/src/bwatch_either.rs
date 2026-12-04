//! A reserve on either side (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9) in the watch's loop and the Indexer.
//!
//! What a transaction made of this form is rebuilt from the arguments it showed and the folder's objects
//! (`candidates`, `from_args`), and each is held to an output's script by whoever takes it (`made_of`,
//! `bsync::apply`): a reserve opened, an order placed, a match's position and rests, a reserve that took a leg, a
//! statement on a position with a side behind, its dispute, its answer, lapse or dismiss, the note it wrote when
//! applied, a note applied to its reserve (the reserve after, the payee's note, the claim), a withdrawal.
//!
//! The loop's duties on such a position (`duties`), after a bilateral position's: a wrong end, row or price of the
//! other side's disputed as on any position (a lie nobody disputes takes from a reserve), the end's dispute answered at
//! once on its change; a disputed point answered, lapsed or dismissed; a statement that stood applied (never one judged
//! wrong); a note of the watched keys, or of a reserve of theirs, applied to its reserve.

use kpf_protocol::bilateral::BilateralTerms;
use kpf_protocol::either::{self as ei, Either, EitherNote, EitherObj, EitherOrder, EitherRest};
use kpf_protocol::either_build as eb;
use kpf_protocol::reserve::Reserve;
use kpf_protocol::thin::Statement;

use super::*;

fn b32(b: &[u8]) -> Option<[u8; 32]> {
    b.try_into().ok()
}

fn either(o: EitherObj) -> BilateralObj {
    BilateralObj::Either(o)
}

/// The seed of the reserve `sid` that the folder's objects `items` keep (32 zero bytes where none does: its file then
/// serves no take, and says so).
fn seed_of(sid: &[u8; 32], items: &[&Loaded]) -> [u8; 32] {
    items.iter().find_map(|l| match &l.obj {
        BilateralObj::Either(EitherObj::Reserve { r, seed }) if r.sid == *sid => Some(*seed),
        _ => None,
    }).unwrap_or([0; 32])
}

/// What `KpfOrderMatchBehind` made, from its arguments alone (the terms' 201 bytes, each order's key, reserve and nine
/// numbers, the units, the price): the position and what rests of each order. Each order is taken as holding plenty:
/// what it held decides only what a rest holds, an output's value.
pub(crate) fn match_made(p: &[Vec<u8>]) -> Option<(crate::bilateral_cmds::Book, Vec<BilateralObj>)> {
    if p.len() < 14 {
        return None;
    }
    let tpl = BilateralTerms::from_bytes(&p[3]).ok()?;
    let th = tpl.hash();
    let long = EitherOrder::from_parts(th, b32(&p[4])?, b32(&p[5])?, &p[6]).ok()?;
    let short = EitherOrder::from_parts(th, b32(&p[7])?, b32(&p[8])?, &p[9]).ok()?;
    let plenty = i64::MAX / 4;
    let m = ei::either_match(&tpl, &long, plenty, &short, plenty, num(&p[10])?, num(&p[11])?).ok()?;
    let mut v = vec![either(EitherObj::Position(m.position))];
    for r in [m.long_rest, m.short_rest] {
        if let EitherRest::Order(o, _) = r {
            v.push(either(EitherObj::Order(o)));
        }
    }
    Some((crate::bilateral_cmds::Book::of(tpl), v))
}

/// What `KpfBiStateBehind` stated on `x` (its arguments `p`, the position holding `held`): the statement, the position
/// as it binds it, what it says and the note its first entry writes (of the side `ns` its arguments name, asking `asked`).
fn stated(x: &Either, p: &[Vec<u8>], held: i64) -> Option<EitherObj> {
    if p.len() < 13 {
        return None;
    }
    let (kind, t0, ns, asked) = (num(&p[5])?, num(&p[6])?, num(&p[11])?, num(&p[12])?);
    let said = p[7].clone();
    let tk = PosWithdraw::read(&said)?;
    let outs = Outs::read(&p[8])?;
    let stater = stater_of(kind, tk.side);
    let stater_key = x.x.key_of(stater)?;
    let on = x.bound(kind, tk.side, t0);
    let st = Statement { position: on.hash(), dispute_period: x.x.dispute_period, max_delay: x.x.t.late_daa, kind, t0, arg: blake2b(&said), outs, bond: x.x.bond_of(stater), stater_key, held };
    let note = EitherNote { sid: x.sid_of(ns), root: x.x.legs_root(), side: ns, payee: x.sid_of(3 - ns), key: x.x.key_of(3 - ns)?, asked };
    Some(EitherObj::Statement { on, st, said, note })
}

/// What `KpfResApplyLeftBilateral` wrote (its arguments `p`: the reserve as it stood, the leg, the note's fields): the
/// reserve after, the payee's note and the claim. The note's value is its output's: the spent object `l` where it is
/// the note, else the folder's.
fn applied(p: &[Vec<u8>], l: &Loaded, items: &[&Loaded]) -> Vec<BilateralObj> {
    let mut v = vec![];
    if p.len() < 13 {
        return v;
    }
    let Some(rs) = ei::reserve_of_parts(&p[3], &p[4], &p[5], &p[6]) else { return v };
    let leg = if p[7].is_empty() { None } else { kpf_protocol::thin::leg_read(&p[7]) };
    let (Some(side), Some(payee), Some(key), Some(asked)) = (num(&p[9]), b32(&p[10]), b32(&p[11]), num(&p[12])) else { return v };
    let n = EitherNote { sid: rs.sid, root: leg.map(|g| ei::root_of(&g)).unwrap_or(ei::NONE), side, payee, key, asked };
    let h = n.hash();
    let value = std::iter::once(l).chain(items.iter().copied()).find(|x| matches!(&x.obj, BilateralObj::Either(EitherObj::Note { n: m, .. }) if m.hash() == h)).map(|x| x.f.amount as i64);
    let Some(value) = value else { return v };
    let mut all: Vec<&Loaded> = vec![l];
    all.extend(items.iter().copied());
    let Ok(ap) = ei::apply(&rs, &n, leg.as_ref(), value) else { return v };
    v.push(either(EitherObj::Reserve { r: ap.reserve, seed: seed_of(&rs.sid, &all) }));
    if let Some((pn, _)) = ap.payee_note {
        v.push(either(EitherObj::Note { n: pn, leg }));
    }
    if let Some((c, _)) = ap.claim {
        v.push(either(EitherObj::Note { n: c, leg: None }));
    }
    v
}

/// What the copies of this form's scripts show whole by their arguments `p` (the copy of `name`, naming the input that
/// spent `op`): a reserve opened (its seed of the anchor it spent), an order placed, a match's position and rests, a
/// reserve that took a leg (its seed shown), a reserve withdrawn from (its seed the folder's, `items`).
pub(crate) fn from_args(name: &str, p: &[Vec<u8>], op: &TransactionOutpoint, items: &[&Loaded]) -> Vec<BilateralObj> {
    let mut v = vec![];
    match name {
        "KpfResOpenBilateral" if p.len() >= 7 => {
            if let Some(r) = ei::reserve_opened_of(&p[3], &p[4]) {
                let seed = kpf_protocol::thin_build::reserve_seed(&OLive { s: (), value: 0, id: None, op: *op, daa: 0 });
                v.push(either(EitherObj::Reserve { r, seed }));
            }
        }
        "KpfOrderPlaceBehind" if p.len() >= 15 => {
            let n: Vec<Option<i64>> = (6..15).map(|i| num(&p[i])).collect();
            if let (Some(tpl), Some(owner), Some(sid), Some(n)) = (b32(&p[3]), b32(&p[4]), b32(&p[5]), n.into_iter().collect::<Option<Vec<i64>>>()) {
                let o = EitherOrder { tpl, owner, sid, direction: n[0], left: n[1], price: n[2], margin: n[3], tip: n[4], counter_margin: n[5], margin_cap: n[6], min_fill: n[7], expiry: n[8] };
                if o.check().is_ok() {
                    v.push(either(EitherObj::Order(o)));
                }
            }
        }
        "KpfOrderMatchBehind" => v.extend(match_made(p).map(|(_, x)| x).unwrap_or_default()),
        "KpfResTakeLeg" if p.len() >= 15 => {
            if let (Ok(tpl), Some(seed), Some(side), Some(r), Some(n), Some(x), Some(terms)) = (BilateralTerms::from_bytes(&p[3]), b32(&p[7]), num(&p[9]), num(&p[10]), num(&p[13]), num(&p[14]), p[3].get(..90)) {
                if let Some(after) = ei::reserve_of_parts(terms, &p[4], &p[5], &p[6]).and_then(|rs| ei::take(&rs, side, &tpl.leg(n, x), r.max(0) as usize).ok()) {
                    v.push(either(EitherObj::Reserve { r: after, seed }));
                }
            }
        }
        "KpfResWithdrawBilateral" if p.len() >= 8 => {
            if let (Some(rs), Some(amount)) = (ei::reserve_of_parts(&p[3], &p[4], &p[5], &p[6]), num(&p[7])) {
                if let Ok(after) = ei::withdrawn(&rs, amount) {
                    v.push(either(EitherObj::Reserve { r: after, seed: seed_of(&rs.sid, items) }));
                }
            }
        }
        _ => {}
    }
    v
}

/// What the transaction `tx` that spent the object of this form `o` (the folder's `l`) may have made: by the copy that
/// names its input (`name`, its arguments `args`) and the folder's objects `others`. A match spends the two orders and
/// each reserve behind by its take: what every such copy of `tx` shows is a candidate of each.
pub(super) fn candidates(tx: &Transaction, l: &Loaded, o: &EitherObj, name: &str, args: Option<&Vec<Vec<u8>>>, others: &[&Loaded]) -> Vec<BilateralObj> {
    let args_of = |want: &str| args.filter(|_| name == want);
    let mut v = vec![];
    // (A withdrawal voided by what waits for its reserve: the reserve again, and the note or the order as it is.)
    if name == "KpfResVoidWithdrawBilateral" {
        for x in std::iter::once(l).chain(others.iter().copied()) {
            match &x.obj {
                BilateralObj::Either(EitherObj::Stated { r, seed, .. }) => v.push(either(EitherObj::Reserve { r: *r, seed: *seed })),
                BilateralObj::Either(o @ (EitherObj::Note { .. } | EitherObj::Order(_))) => v.push(either(o.clone())),
                _ => {}
            }
        }
        return v;
    }
    if name == "KpfOrderMatchBehind" || name == "KpfResTakeLeg" {
        let mut items = vec![l];
        items.extend(others.iter().copied());
        for i in &tx.inputs {
            if let Some((n, p)) = spender_of(tx, &i.previous_outpoint).filter(|(n, _)| *n == "KpfOrderMatchBehind" || *n == "KpfResTakeLeg") {
                v.extend(from_args(n, &p, &i.previous_outpoint, &items));
            }
        }
        return v;
    }
    match o {
        EitherObj::Position(x) => {
            if let Some(p) = args_of("KpfBiStateBehind") {
                v.extend(stated(x, p, l.f.amount as i64).map(either));
            }
            // (An addition to a side in the position; a close by both, its note.)
            if let Some((side, delta)) = args_of("KpfBiDepositBehind").and_then(|p| Some((num(p.get(5)?)?, num(p.get(6)?)?))) {
                v.extend(x.deposited(side, delta, l.f.daa.unwrap_or(0) as i64, i64::MAX).ok().map(|y| either(EitherObj::Position(y))));
            }
            if let Some((ns, asked)) = args_of("KpfBiCloseBothBehind").and_then(|p| Some((num(p.get(6)?)?, num(p.get(7)?)?))) {
                v.extend(x.closed_both(ns, asked).ok().map(|n| either(EitherObj::Note { n, leg: x.x.legs.first().copied() })));
            }
        }
        EitherObj::Statement { on, st, said, note } => {
            // (Applied: its note, with the leg; a late void writes the position again as `Bilateral::voided` does.)
            v.push(either(EitherObj::Note { n: *note, leg: on.x.legs.first().copied() }));
            if let Some(d) = l.f.daa {
                v.push(either(EitherObj::Position(Either { x: on.x.voided(st, d), ..on.clone() })));
            }
            if let Some(p) = args_of("KpfStmtDisputePoint").filter(|p| p.len() >= 2) {
                if let (Some(disputer), Some(point)) = (b32(&p[p.len() - 2]), num(&p[p.len() - 1])) {
                    v.push(either(EitherObj::Pointed { on: on.clone(), q: Pointed { st: *st, disputer, point }, said: said.clone(), note: *note }));
                }
            }
        }
        EitherObj::Pointed { on, q, said, note } => {
            v.push(either(EitherObj::Position(on.clone())));
            v.push(either(EitherObj::Statement { on: on.clone(), st: q.st.again(), said: said.clone(), note: *note }));
        }
        EitherObj::Note { .. } => {
            if let Some(p) = args_of("KpfResApplyLeftBilateral") {
                v.extend(applied(p, l, others));
            }
        }
        EitherObj::Reserve { r, seed } => {
            if let Some(p) = args_of("KpfResApplyLeftBilateral") {
                v.extend(applied(p, l, others));
            }
            if let Some(p) = args_of("KpfResStateBilateral") {
                v.extend(stated_withdrawal(r, *seed, p, l.f.amount as i64).map(either));
            }
            for n in ["KpfResTakeLeg", "KpfResWithdrawBilateral"] {
                if let Some(p) = args_of(n) {
                    let mut items = vec![l];
                    items.extend(others.iter().copied());
                    v.extend(from_args(n, p, &l.f.op, &items));
                }
            }
        }
        // (A withdrawal stated: applied, the reserve with the amount less; answered wrong or lapsed, the reserve again;
        // disputed; answered right or dismissed, the statement again.)
        EitherObj::Stated { r, seed, st, said, point: None } => {
            v.push(either(EitherObj::Reserve { r: *r, seed: *seed }));
            if let Some(d) = kpf_protocol::reserve::Draw::read(said) {
                v.push(either(EitherObj::Reserve { r: r.drawn(d.amount, st.t0), seed: *seed }));
            }
            if let Some(p) = args_of("KpfStmtDisputePoint").filter(|p| p.len() >= 2) {
                if let (Some(disputer), Some(point)) = (b32(&p[p.len() - 2]), num(&p[p.len() - 1])) {
                    v.push(either(EitherObj::Stated { r: *r, seed: *seed, st: *st, said: said.clone(), point: Some((disputer, point)) }));
                }
            }
        }
        EitherObj::Stated { r, seed, st, said, point: Some(_) } => {
            v.push(either(EitherObj::Reserve { r: *r, seed: *seed }));
            v.push(either(EitherObj::Stated { r: *r, seed: *seed, st: st.again(), said: said.clone(), point: None }));
        }
        EitherObj::Order(_) => {
            if let Some(p) = args_of("KpfOrderMatchBehind") {
                v.extend(match_made(p).map(|(_, x)| x).unwrap_or_default());
            }
        }
    }
    v
}

/// Whether an object of this form is the watched keys': a position of theirs or a statement on one, a reserve they own,
/// a note that pays one of them; a note into a reserve of theirs is learnt with that reserve's.
pub(super) fn watched(w: &Watch, o: &EitherObj) -> bool {
    match o {
        EitherObj::Reserve { r, .. } | EitherObj::Stated { r, .. } => w.me.contains(&r.owner) || NAMED.with(|n| n.borrow().contains(&r.sid)),
        EitherObj::Note { n, .. } => w.me.contains(&n.key),
        EitherObj::Order(o) => w.me.contains(&o.owner),
        o => o.position().is_some_and(|p| ours(w, &p.x)),
    }
}

/// The reserves an object of this form names: a note's payer and payee, a position's two sides behind.
pub(super) fn named(o: &BilateralObj) -> Vec<[u8; 32]> {
    let v = match o {
        BilateralObj::Either(EitherObj::Note { n, .. }) => vec![n.sid, n.payee],
        BilateralObj::Either(e) => e.position().map(|p| vec![p.sid_a, p.sid_b]).unwrap_or_default(),
        _ => vec![],
    };
    v.into_iter().filter(|s| *s != ei::NONE).collect()
}

/// Whether `o` is a reserve of this form among `sids`.
pub(super) fn named_reserve(o: &BilateralObj, sids: &HashSet<[u8; 32]>) -> bool {
    matches!(o, BilateralObj::Either(EitherObj::Reserve { r, .. }) if sids.contains(&r.sid))
}

/// The first point of `st` on `on` that the loop judges wrong (3.3): an end or a row judged exactly; a price only where
/// it is beyond the tolerance and the margin from every line of the loop's feed of its market at its time.
fn judged(w: &Watch, on: &Either, st: &Statement, tk: &PosWithdraw) -> Result<Option<(i64, String)>, String> {
    let own: Vec<i64> = tk.rows.iter().map(|r| r.a).collect();
    if let Some(pt) = on.wrong_point(st.kind, tk, &st.stater_key, &st.outs, st.held, &own).filter(|p| *p == 0 || p % 2 == 1) {
        return Ok(Some((pt, if pt == 0 { "its end is not the rule's at its own price: undisputed, it takes from a reserve behind a side".into() } else { format!("its row {} is not the rule's", (pt + 1) / 2) })));
    }
    let g = on.x.t.g_bps + w.margin_bps;
    for (i, r) in tk.rows.iter().enumerate() {
        let Some(leg) = on.x.legs.get(i) else { break };
        if log_of(w, &leg.market).is_none() {
            return Err(format!("the market {} has no log of its own (--feed-log MARKET=FILE): its leg is not judged (no blind dispute)", &to_hex(&leg.market)[..16]));
        }
        let Some(ls) = lines(w, &leg.market, leg.price_max, st.t0) else {
            return Err(format!("the feed of the market {} has no reading at the grid time {}: its price is judged again {RETRY_DAA} DAA later (no blind dispute)", &to_hex(&leg.market)[..16], st.t0));
        };
        if ls.iter().all(|l| (r.a as i128 - *l as i128).abs() * 10_000 > *l as i128 * g as i128) {
            let shown: Vec<String> = ls.iter().map(|l| format!("{} KAS", fmt_kas(*l as i128))).collect();
            return Ok(Some((2 * (i as i64 + 1), format!("its price {} KAS is beyond the tolerance and the margin ({g} basis points) from the feed's {} at its time {}", fmt_kas(r.a as i128), shown.join(" and "), st.t0))));
        }
    }
    Ok(None)
}

/// Duties 1 and 3 on a statement of this form: the dispute of the point `pt` on its own coin, then, at the end (point 0),
/// its answer chained on the dispute's output and change.
#[allow(clippy::too_many_arguments)]
fn dispute(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, l: &Loaded, on: &Either, st: &Statement, said: &[u8], note: &EitherNote, tk: &PosWithdraw, landed: u64, pt: i64, now: i64) -> R<Option<String>> {
    let coin = one_coin(pool)?;
    let lib = l.lib;
    let s = script(w, &lib, "KpfStmtDisputePoint", node)?;
    let (b, q) = tb::bilateral_point(&lib, &OLive { daa: landed, ..live(l, *st) }, &s, w.funder, pt, payer(w, &coin)).map_err(e)?;
    println!("dispute: the point {pt}, a bond of {} KAS, by DAA {}", fmt_kas(st.bond as i128), st.last_dispute());
    let made = EitherObj::Pointed { on: on.clone(), q, said: said.to_vec(), note: *note };
    let sg = send(w, node, "statement dispute", b, Some(Bound::Land(st.last_dispute())), &lib, &[Made2::Obj(0, either(made), None), Made2::Script(1, "KpfStmtDisputePoint")])?;
    kept_dispute(w, node, state, &sg, &lib, &q, (l.f.redeem.as_slice(), l.f.op), &coin, st.last_dispute());
    state.disputed.push((to_hex(&st.again().hash()), position_id(&on.x), pt));
    state.pending.push((to_hex(&q.hash()), now));
    if pt != 0 {
        println!("its {} is answered by its stater: a row by KpfStmtAnswerRow, a price by the committee's citation (KpfBiAnswerPriceBehind); unanswered within the period it lapses", if pt % 2 == 0 { "price" } else { "row" });
        return Ok(None);
    }
    let o = &sg.tx.outputs[0];
    let obj = OLive { s: q, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: now.max(0) as u64 };
    let mut change = change_of(w, &sg);
    Ok(answer(w, node, &mut change, &lib, obj, on, note, tk, true).err())
}

/// The answer of the end (point 0) of a disputed statement of this form, on a coin of the pool (`chained`: on the
/// dispute just sent).
#[allow(clippy::too_many_arguments)]
fn answer(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, lib: &[u8; 32], obj: OLive<Pointed>, on: &Either, note: &EitherNote, tk: &PosWithdraw, chained: bool) -> R<()> {
    let coin = one_coin(pool)?;
    let s = script(w, lib, "KpfBiAnswerCloseBehind", node)?;
    let (b, right) = eb::answer_close_behind(lib, &obj, on, tk, &s, w.funder, payer(w, &coin), None).map_err(e)?;
    let st = obj.s.st;
    println!("answer{}: the end of a statement on a position with a side behind is {}", if chained { ", chained on the dispute" } else { "" }, if right { "RIGHT: the statement stands again" } else { "WRONG: the position again; half the stater's bond to the funder" });
    let made = if right { EitherObj::Statement { on: on.clone(), st: st.again(), said: tk.said(), note: *note } } else { EitherObj::Position(on.clone()) };
    send(w, node, "statement answer", b, Some(Bound::Before(obj.daa as i64 + st.dispute_period)), lib, &[Made2::Obj(0, either(made), None), Made2::Script(1, "KpfBiAnswerCloseBehind")]).map(|_| ())
}

/// The reserve of the folder whose id is `sid`, with its seed.
fn reserve_in<'a>(all: &'a [Entry], sid: &[u8; 32]) -> Option<(&'a Entry, Reserve, [u8; 32])> {
    all.iter().find_map(|en| match &en.l.obj {
        BilateralObj::Either(EitherObj::Reserve { r, seed }) if r.sid == *sid => Some((en, *r, *seed)),
        _ => None,
    })
}

/// The loop's duties on the objects of this form in the folder (`all`), after a bilateral position's (3.2).
#[allow(clippy::too_many_arguments)]
pub(super) fn duties(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, all: &[Entry], now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>, wrong: &mut HashMap<String, (String, String)>) {
    let (watch, keep) = (w.jobs.contains(&"watch"), w.jobs.contains(&"keep"));
    let disputing: HashSet<TransactionOutpoint> = state.unwaited.iter().filter_map(crate::ocmds::Unwaited::from_json).filter_map(|u| u.on.map(|(_, o)| o)).collect();
    let mine_reserve = |sid: &[u8; 32]| reserve_in(all, sid).is_some_and(|(_, r, _)| w.me.contains(&r.owner));
    // (The reserves the watched positions and notes of this form name: their withdrawals are judged by the watched keys.)
    let sids: HashSet<[u8; 32]> = all.iter().filter(|en| match &en.l.obj {
        BilateralObj::Either(o) => o.position().is_some_and(|p| ours(w, &p.x)) || matches!(o, EitherObj::Note { n, .. } if w.me.contains(&n.key)),
        _ => false,
    }).flat_map(|en| named(&en.l.obj)).collect();
    NAMED.with(|n| *n.borrow_mut() = sids);
    for en in all {
        let BilateralObj::Either(o) = &en.l.obj else { continue };
        match o {
            EitherObj::Statement { on, st, said, note } if ours(w, &on.x) => {
                let Some(tk) = PosWithdraw::read(said) else { continue };
                let Some(landed) = en.l.f.daa else {
                    alarms.push(format!("a statement on your position with a side behind has no landing in its file ({}): give --node, or its DAA", en.path));
                    continue;
                };
                let key = to_hex(&st.hash());
                // ---- 1, 3: the other side's wrong statement disputed.
                if watch && !w.me.contains(&st.stater_key) && st.in_time(landed) && !disputing.contains(&en.l.f.op) {
                    match judged(w, on, st, &tk) {
                        Ok(Some((pt, why))) => {
                            println!("WRONG: {} by side {} of DAA {} on a position with a side behind: {why} (point {pt})", kind_word(st.kind), side_word(stater_of(st.kind, tk.side)), st.t0);
                            let judged = format!("{why} (point {pt})");
                            let done = if st.bond > w.bond_max {
                                alarms.push(format!("not disputed: its bond is {} KAS, above --bond-max {} KAS: the lie takes from the reserve behind a side unless somebody disputes it by DAA {}", fmt_kas(st.bond as i128), fmt_kas(w.bond_max as i128), st.last_dispute()));
                                format!("not disputed: its bond is {} KAS, above --bond-max", fmt_kas(st.bond as i128))
                            } else if now >= st.last_dispute() || landed as i64 >= st.last_dispute() {
                                alarms.push(format!("not disputed: the last time to dispute it, DAA {}, is past", st.last_dispute()));
                                "not disputed: its last time is past".to_string()
                            } else {
                                match dispute(w, node, state, pool, &en.l, on, st, said, note, &tk, landed, pt, now) {
                                    Ok(None) => "disputed this round".to_string(),
                                    Ok(Some(x)) => {
                                        alarms.push(format!("the dispute of {} was sent; its answer chained on it was not: {x}", en.path));
                                        unfinished.push(format!("the answer of {}", en.path));
                                        "disputed this round (its answer not sent)".to_string()
                                    }
                                    Err(x) => {
                                        alarms.push(format!("the dispute of {} was not sent: {x}", en.path));
                                        unfinished.push(format!("the dispute of {}", en.path));
                                        format!("its dispute was not sent ({x})")
                                    }
                                }
                            };
                            // (Kept across rounds, in the loop's state: review T36-6 b.)
                            if !state.wrong.iter().any(|(s, _)| *s == key) {
                                state.wrong.push((key.clone(), judged.clone()));
                            }
                            wrong.insert(key.clone(), (judged, done));
                        }
                        Ok(None) => {}
                        Err(x) => {
                            alarms.push(format!("{} on your position with a side behind ({}): {x}", kind_word(st.kind), en.path));
                            if now + RETRY_DAA < st.last_dispute() {
                                retry.push((now + RETRY_DAA) as u64);
                            }
                        }
                    }
                }
                // ---- 5: a statement that stood applied, never one judged wrong.
                if keep && (now >= landed as i64 + st.dispute_period || landed as i64 >= st.last_dispute()) {
                    let kept = state.wrong.iter().find(|(s, _)| *s == key).map(|(_, j)| (j.clone(), "judged so in an earlier round, and kept".to_string()));
                    if let Some((judged, done)) = wrong.get(&key).cloned().or(kept) {
                        alarms.push(format!("not applied: {} was judged WRONG: {judged}; {done}", en.path));
                        continue;
                    }
                    let r = one_coin(pool).and_then(|c| {
                        let s = script(w, &en.l.lib, "KpfStmtApply", node)?;
                        let b = tb::bilateral_apply(&en.l.lib, &OLive { daa: landed, ..live(&en.l, *st) }, &s, payer(w, &c)).map_err(e)?;
                        println!("apply: {} stood its dispute period: its note of reserve {} written, to be applied to that reserve", en.path, &to_hex(&note.sid)[..16]);
                        send(w, node, "statement apply", b, None, &en.l.lib, &[Made2::Obj(0, either(EitherObj::Note { n: *note, leg: on.x.legs.first().copied() }), None), Made2::Script(1, "KpfStmtApply")]).map(|_| ())
                    });
                    if let Err(x) = r {
                        alarms.push(format!("{} was not applied: {x}", en.path));
                        unfinished.push(format!("the application of {}", en.path));
                    }
                }
            }
            EitherObj::Pointed { on, q, said, note } if ours(w, &on.x) => {
                let Some(tk) = PosWithdraw::read(said) else { continue };
                let Some(landed) = en.l.f.daa else { continue };
                let st = &q.st;
                // ---- 5: a late dispute dismissed; a point nobody answered lapsed.
                let late = landed as i64 > st.last_dispute();
                if late || landed as i64 + st.dispute_period <= now {
                    if keep {
                        let r = one_coin(pool).and_then(|c| {
                            let s = script(w, &en.l.lib, "KpfStmtDisputePoint", node)?;
                            let obj = OLive { daa: landed, ..live(&en.l, *q) };
                            if late {
                                let b = tb::bilateral_dismiss(&en.l.lib, &obj, &s, w.funder, payer(w, &c)).map_err(e)?;
                                println!("dismiss: the dispute of {} landed after the last time to dispute", en.path);
                                send(w, node, "statement dismiss", b, None, &en.l.lib, &[Made2::Obj(0, either(EitherObj::Statement { on: on.clone(), st: st.again(), said: said.clone(), note: *note }), None), Made2::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
                            } else {
                                let b = tb::bilateral_lapse(&en.l.lib, &obj, &s, payer(w, &c)).map_err(e)?;
                                println!("lapse: nobody answered the point {} of {} within the period: the position again, both bonds back", q.point, en.path);
                                send(w, node, "statement lapse", b, Some(Bound::Race), &en.l.lib, &[Made2::Obj(0, either(EitherObj::Position(on.clone())), None), Made2::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
                            }
                        });
                        if let Err(x) = r {
                            alarms.push(format!("the {} of {} was not sent: {x}", if late { "dismiss" } else { "lapse" }, en.path));
                            unfinished.push(format!("the lapse or dismiss of {}", en.path));
                        }
                    }
                    continue;
                }
                if q.point != 0 {
                    if w.me.contains(&st.stater_key) {
                        alarms.push(format!("a {} of your statement on a position with a side behind is disputed ({}): answer it by DAA {} (a price by the committee's price note of DAA {}: `price write`, then `statement answer --price-note`), or it lapses", if q.point % 2 == 0 { "price" } else { "row" }, en.path, landed as i64 + st.dispute_period, st.t0));
                    }
                    continue;
                }
                // ---- 2, 3, 4: the end answered: the other side's wrong end (half its bond), the watched keys' right one.
                let right = on.end_right(st.kind, &tk, &st.stater_key, &st.outs, st.held);
                let ours_stated = w.me.contains(&st.stater_key);
                if watch && ((!right && !ours_stated) || (right && ours_stated && q.disputer != st.stater_key)) {
                    if let Err(x) = answer(w, node, pool, &en.l.lib, live(&en.l, *q), on, note, &tk, false) {
                        alarms.push(format!("the answer of {} was not sent: {x}", en.path));
                        unfinished.push(format!("the answer of {}", en.path));
                    }
                }
            }
            // ---- 5: a note that pays a watched key, or one into a reserve of theirs, applied to its reserve.
            EitherObj::Note { n, leg } if keep && (w.me.contains(&n.key) || mine_reserve(&n.sid)) => {
                let Some((ren, rs, seed)) = reserve_in(all, &n.sid) else {
                    alarms.push(format!("the note {} is of the reserve {}, whose file the folder does not hold: it is applied once the reserve is learnt (`--sync-dir`) or its file given", en.path, &to_hex(&n.sid)[..16]));
                    continue;
                };
                let value = en.l.f.amount as i64;
                let ap = match ei::apply(&rs, n, leg.as_ref(), value) {
                    Ok(ap) => ap,
                    Err(x) => {
                        if n.is_claim() {
                            println!("a claim of {} KAS on the reserve {} waits: {x}", fmt_kas(n.asked as i128), &to_hex(&n.sid)[..16]);
                        } else {
                            alarms.push(format!("the note {} is not applied to its reserve: {x}", en.path));
                        }
                        continue;
                    }
                };
                let r = one_coin(pool).and_then(|c| {
                    let s = script(w, &ren.l.lib, "KpfResApplyLeftBilateral", node)?;
                    let b = eb::apply_behind_as(&ren.l.lib, &live(&ren.l, rs), &live(&en.l, *n), leg.as_ref(), &ap, &s, payer(w, &c)).map_err(e)?;
                    println!("apply-note: {} to the reserve {}: it pays {} KAS{}", en.path, &to_hex(&n.sid)[..16], fmt_kas(ap.paid as i128), ap.claim.map(|(c, _)| format!("; the rest, {} KAS, a claim to the key", fmt_kas(c.asked as i128))).unwrap_or_default());
                    let sg_tx_at = |b: &kpf_protocol::oracle_build::OBuilt, h: &[u8; 32]| b.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&ren.l.lib, h));
                    let mut made = vec![Made2::Obj(sg_tx_at(&b, &ap.reserve.hash()).unwrap_or(0), either(EitherObj::Reserve { r: ap.reserve, seed }), None)];
                    if let Some((pn, _)) = ap.payee_note {
                        if let Some(i) = sg_tx_at(&b, &pn.hash()) {
                            made.push(Made2::Obj(i, either(EitherObj::Note { n: pn, leg: *leg }), None));
                        }
                    }
                    if let Some((cl, _)) = ap.claim {
                        if let Some(i) = sg_tx_at(&b, &cl.hash()) {
                            made.push(Made2::Obj(i, either(EitherObj::Note { n: cl, leg: None }), None));
                        }
                    }
                    made.push(Made2::Script(1, "KpfResApplyLeftBilateral"));
                    send(w, node, "reserve apply-note", b, None, &ren.l.lib, &made).map(|_| ())
                });
                if let Err(x) = r {
                    alarms.push(format!("the note {} was not applied: {x}", en.path));
                    unfinished.push(format!("the note {}", en.path));
                }
            }
            EitherObj::Stated { .. } => {
                if !void_by_note(w, node, pool, all, en, alarms, unfinished) {
                    stated_duties(w, node, state, pool, en, now, alarms, unfinished, wrong);
                }
            }
            EitherObj::Position(p) if w.jobs.contains(&"liquidate") && ours(w, &p.x) => {
                if let Err(x) = liquidate(w, en, p, now) {
                    alarms.push(format!("the liquidation of {} was not sent: {x}", en.path));
                }
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------- a part withdrawn while legs are open

thread_local! {
    /// The reserves this round's watched positions and notes of this form name: a withdrawal stated on one of them is
    /// judged by the watched keys, who are its counterparties (`duties` sets it, `watched` reads it).
    static NAMED: std::cell::RefCell<HashSet<[u8; 32]>> = std::cell::RefCell::new(HashSet::new());
}

/// What `KpfResStateBilateral` stated on the reserve `r` (its arguments `p`, the reserve holding `held`): the
/// withdrawal, its dispute period `WITHDRAW_PERIOD`.
fn stated_withdrawal(r: &Reserve, seed: [u8; 32], p: &[Vec<u8>], held: i64) -> Option<EitherObj> {
    if p.len() < 8 {
        return None;
    }
    let said = p[6].clone();
    kpf_protocol::reserve::Draw::read(&said)?;
    let st = Statement { position: r.hash(), dispute_period: ei::WITHDRAW_PERIOD, max_delay: r.t.late_daa, kind: kpf_protocol::thin::KIND_RESERVE_WITHDRAW, t0: num(&p[5])?, arg: blake2b(&said), outs: Outs::read(&p[7])?, bond: r.bond(), stater_key: r.owner, held };
    Some(EitherObj::Stated { r: *r, seed, st, said, point: None })
}

/// The first point of a withdrawal stated on a reserve of this form that the loop judges wrong: its end at its own
/// prices (point 0, `Reserve::draw_end_right`), or a row's price (point 1 to 4) beyond the tolerance and the margin from
/// every line of the loop's feed of its market at its time.
fn judged_withdrawal(w: &Watch, r: &Reserve, st: &Statement, said: &[u8]) -> Result<Option<(i64, String)>, String> {
    let d = kpf_protocol::reserve::Draw::read(said).ok_or("what it says is not a withdrawal's")?;
    if !r.draw_end_right(&d, &st.stater_key, &st.outs, st.held, st.t0) {
        return Ok(Some((0, "its end is not the rule's at its own prices: the reserve would hold less than it backs".into())));
    }
    let g = r.t.g_bps + w.margin_bps;
    for (i, (row, a)) in r.rows.iter().zip(d.prices.iter()).enumerate() {
        if row.key.market == [0; 32] || row.gross == 0 {
            continue;
        }
        if log_of(w, &row.key.market).is_none() {
            return Err(format!("the market {} has no log of its own: its row is not judged (no blind dispute)", &to_hex(&row.key.market)[..16]));
        }
        let Some(ls) = lines(w, &row.key.market, row.price_max, st.t0) else {
            return Err(format!("the feed of the market {} has no reading at the grid time {}: judged again later (no blind dispute)", &to_hex(&row.key.market)[..16], st.t0));
        };
        if ls.iter().all(|l| (*a as i128 - *l as i128).abs() * 10_000 > *l as i128 * g as i128) {
            return Ok(Some((i as i64 + 1, format!("its price {} KAS of row {} is beyond the tolerance and the margin ({g} basis points) from the feed at its time {}", fmt_kas(*a as i128), i + 1, st.t0))));
        }
    }
    Ok(None)
}

/// The loop's duties on a withdrawal stated on a reserve of this form (`en`), after a position's: the counterparties'
/// watch disputes one it judges wrong (its end answered at once on the dispute's change); a dispute past its time is
/// dismissed, a point nobody answered lapses (the reserve again); a disputed end is answered (the owner's right one,
/// another's wrong one); one that stood is applied, never one judged wrong.
#[allow(clippy::too_many_arguments)]
fn stated_duties(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, en: &Entry, now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, wrong: &mut HashMap<String, (String, String)>) {
    let BilateralObj::Either(EitherObj::Stated { r, seed, st, said, point }) = &en.l.obj else { return };
    let (watch, keep) = (w.jobs.contains(&"watch"), w.jobs.contains(&"keep"));
    let named = NAMED.with(|n| n.borrow().contains(&r.sid));
    let owner = w.me.contains(&r.owner);
    if !named && !owner {
        return;
    }
    let Some(landed) = en.l.f.daa else { return };
    let lib = en.l.lib;
    let d = kpf_protocol::reserve::Draw::read(said);
    let key = to_hex(&st.hash());
    let r_ = |x: R<()>, what: &str, alarms: &mut Vec<String>, unfinished: &mut Vec<String>| {
        if let Err(x) = x {
            alarms.push(format!("the {what} of {} was not sent: {x}", en.path));
            unfinished.push(format!("the {what} of {}", en.path));
        }
    };
    match point {
        None => {
            // ---- 1, 3: the owner's withdrawal judged by its counterparties.
            if watch && named && !owner && st.in_time(landed) && now < st.last_dispute() {
                match judged_withdrawal(w, r, st, said) {
                    Ok(Some((pt, why))) => {
                        println!("WRONG: a withdrawal of {} KAS stated on the reserve {} of DAA {}: {why} (point {pt})", fmt_kas(d.as_ref().map_or(0, |d| d.amount) as i128), &to_hex(&r.sid)[..16], st.t0);
                        if !state.wrong.iter().any(|(s, _)| *s == key) {
                            state.wrong.push((key.clone(), format!("{why} (point {pt})")));
                        }
                        let res = (|| -> R<()> {
                            if st.bond > w.bond_max {
                                return Err(format!("its bond is {} KAS, above --bond-max", fmt_kas(st.bond as i128)));
                            }
                            let coin = one_coin(pool)?;
                            let s = script(w, &lib, "KpfStmtDisputePoint", node)?;
                            let (b, q) = tb::bilateral_point(&lib, &OLive { daa: landed, ..live(&en.l, *st) }, &s, w.funder, pt, payer(w, &coin)).map_err(e)?;
                            println!("dispute: the point {pt}, a bond of {} KAS, by DAA {}", fmt_kas(st.bond as i128), st.last_dispute());
                            let made = EitherObj::Stated { r: *r, seed: *seed, st: *st, said: said.clone(), point: Some((q.disputer, q.point)) };
                            let sg = send(w, node, "statement dispute", b, Some(Bound::Land(st.last_dispute())), &lib, &[Made2::Obj(0, either(made), None), Made2::Script(1, "KpfStmtDisputePoint")])?;
                            kept_dispute(w, node, state, &sg, &lib, &q, (en.l.f.redeem.as_slice(), en.l.f.op), &coin, st.last_dispute());
                            if pt != 0 {
                                println!("its price is answered by the owner with the committee's citation (KpfResAnswerPrice), or it lapses");
                                return Ok(());
                            }
                            let o = &sg.tx.outputs[0];
                            let obj = OLive { s: q, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: now.max(0) as u64 };
                            answer_withdrawal(w, node, &mut change_of(w, &sg), &lib, obj, r, *seed, said)
                        })();
                        let done = match &res {
                            Ok(()) => "disputed this round".to_string(),
                            Err(x) => format!("not disputed ({x})"),
                        };
                        r_(res, "dispute", alarms, unfinished);
                        wrong.insert(key.clone(), (format!("{why} (point {pt})"), done));
                    }
                    Ok(None) => {}
                    Err(x) => alarms.push(format!("a withdrawal stated on the reserve {} ({}): {x}", &to_hex(&r.sid)[..16], en.path)),
                }
            }
            // ---- 5: applied once it stood, never one judged wrong.
            if keep && (now >= landed as i64 + st.dispute_period || landed as i64 >= st.last_dispute()) {
                if let Some((j, _)) = wrong.get(&key).cloned().or_else(|| state.wrong.iter().find(|(s, _)| *s == key).map(|(_, j)| (j.clone(), String::new()))) {
                    alarms.push(format!("not applied: {} was judged WRONG: {j}", en.path));
                    return;
                }
                let Some(d) = d else { return };
                let res = one_coin(pool).and_then(|c| {
                    let s = script(w, &lib, "KpfStmtApply", node)?;
                    let b = tb::bilateral_apply(&lib, &OLive { daa: landed, ..live(&en.l, *st) }, &s, payer(w, &c)).map_err(e)?;
                    println!("apply: the withdrawal of {} KAS from the reserve {} stood its dispute period", fmt_kas(d.amount as i128), &to_hex(&r.sid)[..16]);
                    send(w, node, "statement apply", b, None, &lib, &[Made2::Obj(0, either(EitherObj::Reserve { r: r.drawn(d.amount, st.t0), seed: *seed }), None), Made2::Script(1, "KpfStmtApply")]).map(|_| ())
                });
                r_(res, "application", alarms, unfinished);
            }
        }
        Some((disputer, pt)) => {
            let q = Pointed { st: *st, disputer: *disputer, point: *pt };
            let late = landed as i64 > st.last_dispute();
            if late || landed as i64 + st.dispute_period <= now {
                if keep {
                    let res = one_coin(pool).and_then(|c| {
                        let s = script(w, &lib, "KpfStmtDisputePoint", node)?;
                        let obj = OLive { daa: landed, ..live(&en.l, q) };
                        if late {
                            let b = tb::bilateral_dismiss(&lib, &obj, &s, w.funder, payer(w, &c)).map_err(e)?;
                            send(w, node, "statement dismiss", b, None, &lib, &[Made2::Obj(0, either(EitherObj::Stated { r: *r, seed: *seed, st: st.again(), said: said.clone(), point: None }), None), Made2::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
                        } else {
                            let b = tb::bilateral_lapse(&lib, &obj, &s, payer(w, &c)).map_err(e)?;
                            println!("lapse: nobody answered the point {pt} of the withdrawal from the reserve {}: the reserve again, both bonds back", &to_hex(&r.sid)[..16]);
                            send(w, node, "statement lapse", b, Some(Bound::Race), &lib, &[Made2::Obj(0, either(EitherObj::Reserve { r: *r, seed: *seed }), None), Made2::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
                        }
                    });
                    r_(res, if late { "dismiss" } else { "lapse" }, alarms, unfinished);
                }
                return;
            }
            if *pt != 0 {
                if owner {
                    alarms.push(format!("a price of your withdrawal from the reserve {} is disputed ({}): answer it with the committee's price note of DAA {} by DAA {}, or it lapses", &to_hex(&r.sid)[..16], en.path, st.t0, landed as i64 + st.dispute_period));
                }
                return;
            }
            let right = d.as_ref().is_some_and(|d| r.draw_end_right(d, &st.stater_key, &st.outs, st.held, st.t0));
            if watch && ((!right && !owner) || (right && owner && *disputer != st.stater_key)) {
                let res = answer_withdrawal(w, node, pool, &lib, live(&en.l, q), r, *seed, said);
                r_(res, "answer", alarms, unfinished);
            }
        }
    }
}

/// The answer of the end (point 0) of a disputed withdrawal on a reserve of this form, by the built
/// `KpfResAnswerWithdraw`, on a coin of the pool.
#[allow(clippy::too_many_arguments)]
fn answer_withdrawal(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, lib: &[u8; 32], obj: OLive<Pointed>, r: &Reserve, seed: [u8; 32], said: &[u8]) -> R<()> {
    let coin = one_coin(pool)?;
    let d = kpf_protocol::reserve::Draw::read(said).ok_or("what it says is not a withdrawal's")?;
    let s = script(w, lib, "KpfResAnswerWithdraw", node)?;
    let (b, right) = kpf_protocol::thin_build::reserve_answer_withdraw(lib, &obj, r, &d, &s, w.funder, payer(w, &coin), None).map_err(e)?;
    let st = obj.s.st;
    println!("answer: the withdrawal from the reserve {} is {}", &to_hex(&r.sid)[..16], if right { "RIGHT: it stands again" } else { "WRONG: the reserve again; half the owner's bond to the funder" });
    let made = if right { EitherObj::Stated { r: *r, seed, st: st.again(), said: said.to_vec(), point: None } } else { EitherObj::Reserve { r: *r, seed } };
    send(w, node, "statement answer", b, Some(Bound::Before(obj.daa as i64 + st.dispute_period)), lib, &[Made2::Obj(0, either(made), None), Made2::Script(1, "KpfResAnswerWithdraw")]).map(|_| ())
}

// ---------------------------------------------------------------- a withdrawal voided, and a liquidation

/// A withdrawal stated on a reserve (`en`) that a note of the watched keys waits for is voided by that note
/// (`KpfResVoidWithdrawBilateral`): the reserve again, the note as it is, applied at the next round. Whether it was
/// tried.
#[allow(clippy::too_many_arguments)]
fn void_by_note(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, all: &[Entry], en: &Entry, alarms: &mut Vec<String>, unfinished: &mut Vec<String>) -> bool {
    let BilateralObj::Either(EitherObj::Stated { r, seed, st, point, .. }) = &en.l.obj else { return false };
    if !w.jobs.contains(&"keep") {
        return false;
    }
    let Some((nen, n, leg)) = all.iter().find_map(|x| match &x.l.obj {
        BilateralObj::Either(EitherObj::Note { n, leg }) if n.sid == r.sid && w.me.contains(&n.key) => Some((x, *n, *leg)),
        _ => None,
    }) else {
        return false;
    };
    let lib = en.l.lib;
    let res = one_coin(pool).and_then(|c| {
        let s = script(w, &lib, "KpfResVoidWithdrawBilateral", node)?;
        let stated = live(&en.l, *st);
        let b = eb::void_withdraw_behind(&lib, &stated, *point, r, eb::VoidShown::Note(&live(&nen.l, n)), &s, w.funder, payer(w, &c)).map_err(e)?;
        println!("void: the withdrawal stated on the reserve {} holds it while your note {} waits: voided by the note, applied next", &to_hex(&r.sid)[..16], nen.path);
        send(w, node, "reserve void-withdrawal", b, None, &lib, &[Made2::Obj(0, either(EitherObj::Reserve { r: *r, seed: *seed }), None), Made2::Script(1, "KpfResVoidWithdrawBilateral"), Made2::Obj(2, either(EitherObj::Note { n, leg }), None)]).map(|_| ())
    });
    if let Err(x) = res {
        alarms.push(format!("the withdrawal on the reserve {} was not voided by your note: {x}", &to_hex(&r.sid)[..16]));
        unfinished.push(format!("the void of {}", en.path));
    }
    true
}

/// Duty 6 on a position of this form: the other side, in the position, liquidated where it stands below its
/// maintenance less the tolerance at the newest grid reading of its market (its whole gain counted), and the watched
/// side's own time passed (`position liquidate`, the watched side's key).
fn liquidate(w: &Watch, en: &Entry, p: &Either, now: i64) -> R<()> {
    let Some(mine) = [SIDE_A, SIDE_B].into_iter().find(|s| p.x.key_of(*s).is_some_and(|k| w.me.contains(&k) && w.keys.has(&k))) else { return Ok(()) };
    let other = 3 - mine;
    if p.behind(other) {
        return Ok(());
    }
    let Some((t0, price, _)) = newest(w, &p.x.legs[0].market) else { return Ok(()) };
    if now - t0 > p.x.t.late_daa || t0 < p.x.time_of(mine).unwrap_or(0) {
        return Ok(());
    }
    if p.ends_by(kpf_protocol::bilateral::KIND_POSITION_LIQUIDATE, other, &[price], t0, en.l.f.amount as i64).is_err() {
        return Ok(());
    }
    if p.x.bond_of(mine) > w.bond_max {
        return Err(format!("its bond is {} KAS, above --bond-max", fmt_kas(p.x.bond_of(mine) as i128)));
    }
    println!("liquidate: side {} of {} stands below its maintenance less the tolerance at {} KAS, its whole gain counted (grid time {t0}; now {now})", side_word(other), en.path, fmt_kas(price as i128));
    let mut b = w.a.with_only(&["funder", "funding", "node", "network", "submit", "out-dir", "no-save", "key", "fee-rate", "fee-max"]);
    b.command = "position liquidate".into();
    b.set("position", &en.path);
    b.set("side", if other == SIDE_A { "a" } else { "b" });
    b.set("price", &fmt_kas(price as i128));
    b.set("t0", &t0.to_string());
    if let Some(d) = w.a.get("scripts") {
        if let Ok(Some(f)) = std::fs::read_dir(d).map(|rd| rd.flatten().map(|f| f.path().display().to_string()).filter(|f| f.ends_with("script-KpfBiStateBehind.json")).max()) {
            b.set("script", &f);
        }
    }
    crate::either_cmds::route("position liquidate", &b).unwrap_or_else(|| Err("not a position of this form".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_consensus_core::tx::TransactionId;
    use kaspa_consensus_core::Hash;
    use kpf_protocol::bilateral::{Out, KIND_POSITION_CLOSE};
    use kpf_protocol::cmarket::CMarket;
    use kpf_protocol::cross::XTerms;
    use kpf_protocol::tx::MIN_FEE_RATE;
    use secp256k1::{Keypair, Secp256k1, SecretKey};

    const KAS: i64 = 100_000_000;
    const P10: i64 = 1_000_000_000;
    const T0: i64 = 6_500;

    fn kp(seed: u8) -> Keypair {
        Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
    }
    fn xk(k: &Keypair) -> [u8; 32] {
        k.x_only_public_key().0.serialize()
    }
    fn op(n: u32) -> TransactionOutpoint {
        let mut b = [0u8; 32];
        b[..4].copy_from_slice(&n.to_le_bytes());
        b[31] = 0x3c;
        TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
    }
    fn coin(key: [u8; 32], n: u32) -> KeyUtxo {
        KeyUtxo { outpoint: op(70_000 + n), amount: 2_000 * KAS as u64, daa: 6_000, key }
    }
    fn payer(key: [u8; 32], c: &[KeyUtxo]) -> Payer<'_> {
        Payer { funds: c, change_to: key, rate: MIN_FEE_RATE }
    }

    /// A lie on the end (point 0) of a position with a side behind. A long 10 at 10 behind its reserve, B short in the
    /// position with 20 KAS; B closes at the market's price, and its note asks 30 KAS of A's reserve where the rule asks
    /// nothing. `KpfBiStateBehind` takes it (it rebuilds the note from what the stater says it asks, and judges nothing):
    /// undisputed, A's reserve would pay it. The watch reads the statement from the transaction (the note as its first
    /// entry writes it), judges its point 0 WRONG, and its dispute and the answer chained on it are taken by the engine:
    /// the answer writes the position again.
    #[test]
    fn a_lie_on_the_end_is_read_and_answered_wrong() {
        let (a, b, f) = (kp(1), kp(2), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &f] {
            keys.add_keypair(*k);
        }
        let market = CMarket::testnet(Hash::from_bytes([0x53; 32]).as_bytes(), [0xc0; 32]);
        let (g, lib) = tb::bilateral_lib_genesis(1, 10 * KAS as u64, None, payer(xk(&f), &[coin(xk(&f), 1)])).expect("a library");
        let gs = g.sign(&keys).expect("signed");
        let scripts = tb::bilateral_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| scripts.iter().find(|s| s.s == n).cloned().expect("a script");
        let terms = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t: terms, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let r = ei::reserve_opened(terms, xk(&a), 300 * KAS, 1_000).seeded(&[0x31; 32], &tpl.committee);
        let long = EitherOrder { tpl: tpl.hash(), owner: xk(&a), sid: r.sid, direction: 21, left: 10 * 100_000_000, price: P10, margin: ei::BEHIND_LEAST, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0 };
        let short = EitherOrder { owner: xk(&b), sid: ei::NONE, direction: 22, margin: 20 * KAS, ..long };
        let x = ei::either_match(&tpl, &long, ei::BEHIND_LEAST, &short, 20 * KAS, 10 * 100_000_000, P10).expect("a match").position;
        let id = Hash::from_bytes([0x84; 32]);
        let p_on = OLive { value: x.pot() as u64, s: x.clone(), id: Some(id), op: op(600), daa: 6_000 };
        let (right, tk, e) = x.ends_by(KIND_POSITION_CLOSE, SIDE_B, &[P10], T0, p_on.value as i64).expect("a close");
        assert_eq!(e.note.asked, 0, "at the entry's price B gains nothing");
        let lie_note = EitherNote { asked: 30 * KAS, ..e.note };
        let mut entries = vec![Out { key: false, to: lie_note.hash(), value: e.note_value }];
        entries.extend(right.outs.list().into_iter().skip(1));
        let st = Statement { outs: Outs::of(&entries).expect("entries"), ..right };
        let bt = eb::state_behind(&lib, &p_on, &script("KpfBiStateBehind"), &st, &tk.said(), lie_note.side, lie_note.asked, payer(xk(&b), &[coin(xk(&b), 2)])).expect("built");
        let sg = bt.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "KpfBiStateBehind takes the lie");
        // The reader: the statement and its note, from the arguments the copy showed.
        let l = Loaded { f: crate::files::ObjFile { op: p_on.op, amount: p_on.value, daa: Some(6_000), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &x.hash()) }, lib, obj: BilateralObj::Either(EitherObj::Position(x.clone())), v: serde_json::json!({}) };
        let made = made_of(&sg.tx, &l, &[], &[]).expect("its spender is read");
        let (on, read, note) = match &made[..] {
            [(0, BilateralObj::Either(EitherObj::Statement { on, st, note, .. }))] => (on.clone(), *st, *note),
            o => panic!("the statement at output 0, not {o:?}"),
        };
        assert_eq!((read, note), (st, lie_note), "the lie, read with its note");
        // Judged as the loop judges it: its end is not the rule's (point 0).
        let w = Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, Path::new("."), true);
        let (pt, why) = judged(&w, &on, &st, &tk).expect("judged").expect("WRONG");
        assert_eq!(pt, 0, "{why}");
        // Its dispute and the answer chained on it, at the engine.
        let o = &sg.tx.outputs[0];
        let stmt = OLive { s: st, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: (T0 + 10) as u64 };
        let (db, q) = tb::bilateral_point(&lib, &stmt, &script("KpfStmtDisputePoint"), xk(&f), 0, payer(xk(&f), &[coin(xk(&f), 3)])).expect("a dispute");
        let ds = db.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&ds.tx, &ds.entries).is_ok(), "the dispute is taken");
        let o = &ds.tx.outputs[0];
        let obj = OLive { s: q, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: ds.tx.id(), index: 0 }, daa: (T0 + 20) as u64 };
        let (ab, verdict) = eb::answer_close_behind(&lib, &obj, &on, &tk, &script("KpfBiAnswerCloseBehind"), xk(&f), payer(xk(&f), &[coin(xk(&f), 4)]), None).expect("an answer");
        assert!(!verdict, "the end is answered WRONG");
        let asg = ab.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&asg.tx, &asg.entries).is_ok(), "the answer is taken");
        assert!(asg.tx.outputs.iter().any(|o| o.script_public_key == hash_spk(&lib, &on.hash())), "the position again");
    }

    /// A withdrawal beyond the rule at its own prices, stated on A's reserve while it backs a leg, its outputs the rule's
    /// (`KpfResStateBilateral` takes it: it holds the outputs, not the rule): read from its transaction as a withdrawal
    /// stated, judged WRONG at point 0 by B's watch (its counterparty).
    #[test]
    fn a_withdrawal_beyond_the_rule_is_read_and_judged_wrong() {
        let (a, b, f) = (kp(1), kp(2), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &f] {
            keys.add_keypair(*k);
        }
        let market = CMarket::testnet(Hash::from_bytes([0x53; 32]).as_bytes(), [0xc0; 32]);
        let (g, lib) = tb::bilateral_lib_genesis(1, 10 * KAS as u64, None, payer(xk(&f), &[coin(xk(&f), 11)])).expect("a library");
        let gs = g.sign(&keys).expect("signed");
        let scripts = tb::bilateral_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| scripts.iter().find(|s| s.s == n).cloned().expect("a script");
        let terms = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t: terms, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let r0 = ei::reserve_opened(terms, xk(&a), 300 * KAS, 1_000).seeded(&[0x32; 32], &tpl.committee);
        let r = ei::take(&r0, SIDE_A, &tpl.leg(10 * 100_000_000, P10), 0).expect("a leg taken");
        let id = Hash::from_bytes([0x85; 32]);
        let r_on = OLive { value: r.held as u64, s: r, id: Some(id), op: op(700), daa: 6_000 };
        let much = r.held - KAS;
        let d = kpf_protocol::reserve::Draw { amount: much, prices: [P10, 0, 0, 0].into() };
        let outs = Outs::of(&[Out { key: false, to: r.drawn(much, T0).hash(), value: r_on.value as i64 - much }, Out { key: true, to: r.owner, value: much }]).expect("entries");
        assert!(!r.draw_end_right(&d, &r.owner, &outs, r_on.value as i64, T0), "beyond the rule");
        let said = r.traced(&d, false).expect("a trace").said();
        let st = Statement { position: r.hash(), dispute_period: ei::WITHDRAW_PERIOD, max_delay: r.t.late_daa, kind: kpf_protocol::thin::KIND_RESERVE_WITHDRAW, t0: T0, arg: blake2b(&said), outs, bond: r.bond(), stater_key: r.owner, held: r_on.value as i64 };
        let bt = eb::withdraw_stated_as(&lib, &r_on, &script("KpfResStateBilateral"), &st, &said, payer(xk(&a), &[coin(xk(&a), 12)])).expect("built");
        let sg = bt.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "KpfResStateBilateral takes it: its outputs are the rule's");
        let l = Loaded { f: crate::files::ObjFile { op: r_on.op, amount: r_on.value, daa: Some(6_000), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &r.hash()) }, lib, obj: BilateralObj::Either(EitherObj::Reserve { r, seed: [0x32; 32] }), v: serde_json::json!({}) };
        let made = made_of(&sg.tx, &l, &[], &[]).expect("its spender is read");
        let (read, said_read) = match &made[..] {
            [(0, BilateralObj::Either(EitherObj::Stated { st, said, point: None, .. }))] => (*st, said.clone()),
            o => panic!("the withdrawal stated at output 0, not {o:?}"),
        };
        assert_eq!(read, st, "the withdrawal, read");
        let w = Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, Path::new("."), true);
        let (pt, why) = judged_withdrawal(&w, &r, &read, &said_read).expect("judged").expect("WRONG");
        assert_eq!(pt, 0, "{why}");
    }
}
