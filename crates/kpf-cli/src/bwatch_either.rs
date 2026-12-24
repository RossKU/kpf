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
//! wrong); a note of the watched keys, or of a reserve of theirs, applied to its reserve. A mark (kind 2,
//! docs/DESIGN-MARK-LIVE.md, step 1): judged and disputed as any statement, its end answered by
//! `KpfBiAnswerWithdrawBehind`; once it stood, applied with the reserve behind (`KpfBiApplyWithdrawBehind`) or given
//! back where that reserve does not pay it, and one grid step after it could first be applied given back by anyone,
//! the funder paid from the stater's bond (review IR11-1). The settle (job settle, step 2, docs/DESIGN-MARK-LIVE.md
//! 3.8, as corrected after review IR15): a watched side in the position whose leg's holding fee the reserve behind the
//! other side pays marks it, settling only, where something is at risk: its gain, the fee among it, nears the leg's floor
//! in that reserve (what a close is paid at once), or the fee's clock nears the 1,000 days a statement counts.

use kpf_protocol::bilateral::{BilateralTerms, HoldingFee};
use kpf_protocol::either::{self as ei, By, Either, EitherNote, EitherObj, EitherOrder, EitherRest};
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

/// What `KpfOrderMatchBehind` made, from its arguments (the terms' 201 bytes, each order's key, reserve and twelve
/// numbers, the units, the price), the fee and clock its takes show (`fee_clocks`; none where no take is read) and the
/// landings of the two orders' outputs where they are known (`bwatch::order_landings`): the position and what rests of
/// each order. The resting order is the one whose first landing is the earlier, where both landings are known
/// (docs/DESIGN-ONE-BOOK.md, 3, and the corrections of review IR20); else the one whose limit the price is, and where
/// both limits are the price, whose number the take's fee is: the long where both fit. What rests of an order carries
/// its first landing: of an order that carried none, its output's landing, guessed where it is not known (such a rest
/// then fits no output). Each order is taken as holding plenty: what it held decides only what a rest holds, an output's
/// value. Each side's birth is of its order's seed and its output's landing (docs/DESIGN-LAYOUT-W3.md, "As built, build
/// BIRTH"), guessed where it is not known (such a position then fits no output).
pub(crate) fn match_made(p: &[Vec<u8>], shown: Option<(i64, i64)>, known: [Option<i64>; 2]) -> Option<(crate::bilateral_cmds::Book, Vec<BilateralObj>)> {
    if p.len() < 14 {
        return None;
    }
    let tpl = BilateralTerms::from_bytes(&p[3]).ok()?;
    let th = tpl.hash();
    let long = EitherOrder::from_parts(th, b32(&p[4])?, b32(&p[5])?, &p[6]).ok()?;
    let short = EitherOrder::from_parts(th, b32(&p[7])?, b32(&p[8])?, &p[9]).ok()?;
    let plenty = i64::MAX / 4;
    let (n, x) = (num(&p[10])?, num(&p[11])?);
    let (fee, from) = shown.unwrap_or((0, 0));
    // (Which rests: by first landings where both are known; else the one whose limit the price is; where both are, the
    // one whose number the fee written is, and where that is none, the one that asks none.)
    let unit = |k: i64| if k == 0 { Some(0) } else { kpf_protocol::bilateral::unit_fee(x, k).ok() };
    let long_rests = if long.price != short.price { x == long.price } else { unit(long.fee) == Some(fee) || (shown.is_none() && long.fee == 0) || unit(-short.fee) != Some(fee) };
    // (The landings: those known, else at the clock (the later landing), the resting order's just before where it is the
    // short; and where a first landing the other carries would make it rest, the resting order's output at that.)
    let mut landed = if long_rests { [from, from] } else { [from, from - 1] };
    for i in 0..2 {
        if let Some(d) = known[i] {
            landed[i] = d;
        }
    }
    let firsts = |l: [i64; 2]| [kpf_protocol::bilateral::first_landing(long.first, l[0]), kpf_protocol::bilateral::first_landing(short.first, l[1])];
    if known.iter().any(|k| k.is_none()) && kpf_protocol::bilateral::long_rests(firsts(landed)) != long_rests {
        let f = firsts(landed);
        if long_rests && known[0].is_none() {
            landed[0] = f[1];
        } else if !long_rests && known[1].is_none() {
            landed[1] = f[0] - 1;
        }
    }
    let m = ei::either_match_at(&tpl, &long, plenty, &short, plenty, n, x, landed).ok()?;
    let mut v = vec![either(EitherObj::Position(m.position))];
    for r in [m.long_rest, m.short_rest] {
        if let EitherRest::Order(o, _) = r {
            v.push(either(EitherObj::Order(o)));
        }
    }
    Some((crate::bilateral_cmds::Book::of(tpl), v))
}

/// The fee a unit a day and its clock each take of `tx` shows (`KpfResTakeLeg`'s last two arguments; nothing and nothing
/// of a leg of no fee), each once. A transaction may hold several matches, each with takes of its own (review A24D-2's
/// pattern: read by the first take, a match behind another's was rebuilt at the other's fee, which fits no output).
fn fee_clocks(tx: &Transaction) -> Vec<(i64, i64)> {
    let mut v = vec![];
    for i in &tx.inputs {
        let shown = spender_of(tx, &i.previous_outpoint).filter(|(n, _)| *n == "KpfResTakeLeg").and_then(|(_, p)| Some((num(p.get(15)?)?, num(p.get(16)?)?)));
        v.extend(shown.filter(|x| !v.contains(x)));
    }
    v
}

/// `match_made` of the match of the arguments `p` in `tx`, at the fee and clock of the take whose match it is: the one
/// at which the position fits an output of `tx` under the library `lib`; where none fits, as the first take says.
pub(crate) fn match_in(tx: &Transaction, p: &[Vec<u8>], lib: &[u8; 32], known: [Option<i64>; 2]) -> Option<(crate::bilateral_cmds::Book, Vec<BilateralObj>)> {
    let fits = |v: &[BilateralObj]| v.first().is_some_and(|o| tx.outputs.iter().any(|x| x.script_public_key == hash_spk(lib, &o.hash())));
    let clocks = fee_clocks(tx);
    let mut first = None;
    for shown in clocks.iter().copied().map(Some).chain(clocks.is_empty().then_some(None)) {
        let Some(m) = match_made(p, shown, known) else { continue };
        if fits(&m.1) {
            return Some(m);
        }
        first = first.or(Some(m));
    }
    first
}

/// Who signed a merge or a net of this form: each of its last two arguments a signature of the whole (its last byte 1)
/// or 65 bytes of nothing.
fn signers(p: &[Vec<u8>]) -> Option<ei::By> {
    let n = p.len();
    let signed = |b: &Vec<u8>| b.len() == 65 && b[64] == 1;
    let (a, b) = (signed(p.get(n.checked_sub(2)?)?), signed(p.get(n - 1)?));
    Some(match (a, b) {
        (true, true) => ei::By::Both,
        (false, false) => ei::By::Nobody,
        (true, false) => ei::By::A,
        (false, true) => ei::By::B,
    })
}

/// What `KpfBiStateBehind` stated on `x` (its arguments `p`, the position holding `held`): the statement, the position
/// as it binds it, what it says and the note its first entry writes (of the side `ns` its arguments name, asking `asked`).
/// Its stater is the one it names: the side's key, or anyone's on a side behind a called reserve.
fn stated(x: &Either, p: &[Vec<u8>], held: i64) -> Option<EitherObj> {
    if p.len() < 13 {
        return None;
    }
    let (kind, t0, ns, asked) = (num(&p[5])?, num(&p[6])?, num(&p[11])?, num(&p[12])?);
    let said = p[7].clone();
    let tk = PosWithdraw::read(&said)?;
    let outs = Outs::read_249(&p[8])?;
    // (The stater the statement names: the side's own key, anyone's where that side is behind a called reserve, or any
    // key's through the side's exit note at the third place (docs/DESIGN-EXIT-ONE.md 2.3); a key that is not a side's
    // writes no time. The statement holds the position's coins and, through the ticket of a side behind, what the ticket
    // brings of its fee: decision A24C-F1.)
    let stater_key = b32(&p[9])?;
    let noted = p[0].len() == 24 && p[0][16..24] != p[0][8..16];
    let fee = p.get(15).filter(|xn| noted && xn.len() >= 64).map_or(0, |xn| kpf_protocol::state::int8(&xn[32..40]));
    let held = if noted { held + x.ticket_brings(tk.side, fee, held, kind == kpf_protocol::bilateral::KIND_POSITION_CLOSE) } else { held };
    let on = x.bound_stated(kind, tk.side, t0, &stater_key, noted);
    // (The bond takes what the note asks of a reserve not the stater's own: docs/DESIGN-IR-CORRECTIONS.md E2; no more
    // than that reserve holds where the statement shows it, review IR4-5.)
    let rh = p.get(14).filter(|rm| rm.len() == 171 && rm[138] == 0x20 && rm[139..171] == x.sid_of(ns)).map(|rm| kpf_protocol::state::int8(&rm[67..75]));
    let st = Statement { position: on.hash(), dispute_period: x.x.dispute_period, max_delay: x.x.t.late_daa, kind, t0, arg: blake2b(&said), outs, bond: x.bond_of_end_shown(kind, tk.side, ns, asked, &stater_key, rh), stater_key, held };
    // (A mark writes no note: its file keeps `NO_NOTE`; nor a step, docs/DESIGN-LAYOUT-W3.md 2.)
    let note = if kind == kpf_protocol::bilateral::KIND_POSITION_WITHDRAW || kpf_protocol::bilateral::is_step(kind, &tk) { ei::NO_NOTE } else { EitherNote { sid: x.sid_of(ns), root: x.x.legs_root(), side: ns, payee: x.sid_of(3 - ns), key: x.x.key_of(3 - ns)?, asked } };
    Some(EitherObj::Statement { on, st, said, note })
}

/// What `KpfResApplyLeftBilateral` or `KpfResApplyLeftManyBilateral` wrote (its arguments `p`: the reserve as it stood,
/// the legs, the note's fields): the
/// reserve after, the payee's note and the claim. The note's value is its output's: the spent object `l` where it is
/// the note, else the folder's.
fn applied(p: &[Vec<u8>], l: &Loaded, items: &[&Loaded]) -> Vec<BilateralObj> {
    let mut v = vec![];
    // (KpfResApplyLeftFeeBilateral shows its mask after the legs: one argument more.)
    let o = (p.len() == 14) as usize;
    if p.len() < 13 {
        return v;
    }
    let Some(rs) = ei::reserve_of_parts(&p[3], &p[4], &p[5], &p[6]) else { return v };
    // (A note with no leg shows its root in the place of its leg, 32 bytes: a claim's, or nothing for coins. Rebuild D.)
    let (legs, fees) = if p[7].len() == 32 {
        (vec![], vec![])
    } else {
        match (1..=ei::LEGS_MAX).find_map(|k| ei::legs_read(&p[7], k).filter(|(_, _, at)| *at == p[7].len())) {
            Some((l, f, _)) => (l, if f.iter().any(|x| x.is_some()) { f } else { vec![] }),
            None => return v,
        }
    };
    let (Some(side), Some(payee), Some(key), Some(asked)) = (num(&p[9 + o]), b32(&p[10 + o]), b32(&p[11 + o]), num(&p[12 + o])) else { return v };
    let root = if legs.is_empty() { b32(&p[7]).unwrap_or(ei::NONE) } else { ei::chain_fee(&legs, &fees) };
    let n = EitherNote { sid: rs.sid, root, side, payee, key, asked };
    let h = n.hash();
    let value = std::iter::once(l).chain(items.iter().copied()).find(|x| matches!(&x.obj, BilateralObj::Either(EitherObj::Note { n: m, .. }) if m.hash() == h)).map(|x| x.f.amount as i64);
    let Some(value) = value else { return v };
    let mut all: Vec<&Loaded> = vec![l];
    all.extend(items.iter().copied());
    let Ok(ap) = ei::apply_fees(&rs, &n, &legs, &fees, value) else { return v };
    v.push(either(EitherObj::Reserve { r: ap.reserve, seed: seed_of(&rs.sid, &all) }));
    if let Some((pn, _)) = ap.payee_note {
        v.push(either(EitherObj::Note { n: pn, legs, fees }));
    }
    if let Some((c, _)) = ap.claim {
        v.push(either(EitherObj::Note { n: c, legs: vec![], fees: vec![] }));
    }
    v
}

/// What `KpfBiHandOverBehind`, or `KpfBiHandOver` of a leaver in the position (`name`, its arguments `p`), made of the position `x` that held `held` and landed at `landed`: the
/// position after, and the leaver behind's note with the position's legs.
fn handed_of(name: &str, x: &Either, p: &[Vec<u8>], held: i64, landed: i64) -> Vec<BilateralObj> {
    let mut v = vec![];
    // (A newcomer is in the position: rebuild D refuses one behind a reserve, so the arguments name no reserve of it.)
    // (The hand-over of both forms says neither a margin nor what is paid: the side keeps its own.)
    let own = name == "KpfBiHandOver";
    let at = |i: usize| if own { Some(0) } else { p.get(i).and_then(|b| num(b)) };
    let (Some(side), Some(to), Some(margin), Some(paid)) = (p.get(5).and_then(|b| num(b)), p.get(6).and_then(|b| b32(b)), at(7), at(8)) else { return v };
    if let Ok(h) = x.handed(side, to, ei::NONE, margin, paid, landed, i64::MAX, held) {
        v.push(either(EitherObj::Position(h.position)));
        if let Some((n, _)) = h.note {
            v.push(either(EitherObj::Note { n, legs: x.x.legs.clone(), fees: x.x.fees.clone() }));
        }
    }
    v
}

/// What `KpfOfferTakeBehind`, or `KpfOfferTakeBilateral` of a leaver in the position (its arguments `p`: the note's fields and the newcomer, in the position) made of the position
/// `x`: the position after, and the leaver behind's note. The note's coins decide only what the leaver's note holds.
fn taken_of(x: &Either, p: &[Vec<u8>], held: i64, landed: i64) -> Vec<BilateralObj> {
    let mut v = vec![];
    let g = |i: usize| p.get(i).and_then(|b| num(b));
    let (Some(side), Some(base), Some(price), Some(gift), Some(to), Some(expiry), Some(delta), Some(n)) = (g(5), g(6), g(7), g(8), p.get(9).and_then(|b| b32(b)), g(10), g(11), p.get(12).and_then(|b| b32(b))) else { return v };
    let (Ok(h), Some(key)) = (x.offer_hash(side), x.x.key_of(side)) else { return v };
    let o = kpf_protocol::bilateral::BilateralOffer { h, key, side, base, price, gift, to, expiry };
    if let Ok(t) = x.offer_taken(&o, n, ei::NONE, delta, landed, i64::MAX, held, i64::MAX / 4) {
        v.push(either(EitherObj::Position(t.position)));
        if let Some((m, _)) = t.note {
            v.push(either(EitherObj::Note { n: m, legs: x.x.legs.clone(), fees: x.x.fees.clone() }));
        }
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
        "KpfOrderPlace" if p.len() >= 17 => {
            let n: Vec<Option<i64>> = (6..16).map(|i| num(&p[i])).collect();
            // (The exposure rule: an order behind a reserve shows its terms whole, which the state holds the hash of;
            // another shows the hash.)
            let tpl = if p[3].len() == 32 { b32(&p[3]) } else { Some(kpf_protocol::committee::blake2b(&p[3])) };
            if let (Some(tpl), Some(owner), Some(sid), Some(n), Ok(seed)) = (tpl, b32(&p[4]), b32(&p[5]), n.into_iter().collect::<Option<Vec<i64>>>(), <[u8; 8]>::try_from(&p[16][..])) {
                let o = EitherOrder { tpl, owner, sid, direction: n[0], left: n[1], price: n[2], margin: n[3], tip: n[4], counter_margin: n[5], margin_cap: n[6], min_fill: n[7], expiry: n[8], fee: n[9], first: 0, seed };
                // (An order of a side in the position is `order place`'s, a bilateral order's file: the bilateral reader
                // writes it. This form's are those that name a reserve.)
                if o.check().is_ok() && o.behind() {
                    v.push(either(EitherObj::Order(o)));
                }
            }
        }
        "KpfOrderMatchBehind" => v.extend(match_made(p, None, [None, None]).map(|(_, x)| x).unwrap_or_default()),
        "KpfResTakeLeg" if p.len() >= 17 => {
            if let (Ok(tpl), Some(seed), Some(side), Some(r), Some(n), Some(x), Some(fee), Some(from), Some(terms)) = (BilateralTerms::from_bytes(&p[3]), b32(&p[7]), num(&p[9]), num(&p[10]), num(&p[13]), num(&p[14]), num(&p[15]), num(&p[16]), p[3].get(..90)) {
                // (The leg's fee and clock the match wrote, shown to the take: none where the fee is nothing.)
                let f = (fee != 0).then_some(HoldingFee { fee, from });
                if let Some(after) = ei::reserve_of_parts(terms, &p[4], &p[5], &p[6]).and_then(|rs| ei::take_fee(&rs, side, &tpl.leg(n, x), f.as_ref(), r.max(0) as usize).ok()) {
                    v.push(either(EitherObj::Reserve { r: after, seed }));
                }
                // (The position the match wrote, its moving part shown whole to the take: each side's time the match's
                // stamp, the later of its orders' landings made even, docs/DESIGN-EXIT-ONE.md 2.2 (E), which the match's
                // own arguments do not show.)
                if let Some(pos) = taken_position(terms, &[tpl.leg(n, x)], &[f], &p[8]) {
                    v.push(pos);
                }
            }
        }
        "KpfResWithdrawBilateral" if p.len() >= 8 && p[4].len() != 32 => {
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

/// The position a take shows whole (its terms, its one leg, the moving part the match wrote): as a match wrote it.
fn taken_position(terms: &[u8], legs: &[kpf_protocol::cross::XLeg], fees: &[Option<HoldingFee>], moving: &[u8]) -> Option<BilateralObj> {
    if moving.len() != ei::EITHER_MOVING_LEN {
        return None;
    }
    Either::from_file_bytes(&[terms.to_vec(), ei::legs_bytes(legs, fees), moving.to_vec()].concat()).ok().map(|p| either(EitherObj::Position(p)))
}

/// What the transaction `tx` that spent the object of this form `o` (the folder's `l`) may have made: by the copy that
/// names its input (`name`, its arguments `args`) and the folder's objects `others`. A match spends the two orders and
/// each reserve behind by its take: what every such copy of `tx` shows is a candidate of each.
pub(super) fn candidates(tx: &Transaction, l: &Loaded, o: &EitherObj, name: &str, args: Option<&Vec<Vec<u8>>>, others: &[&Loaded]) -> Vec<BilateralObj> {
    let args_of = |want: &str| args.filter(|_| name == want || name == want.replace("Behind", "LegsBehind") || name == want.replace("ApplyLeftBilateral", "ApplyLeftManyBilateral") || name == want.replace("ApplyLeftBilateral", "ApplyLeftFeeBilateral"));
    let mut v = vec![];
    // (A merge of two positions of several legs: the one position of any two the folder holds, as KpfBiMergeBehind
    // writes it, by each who-signs (a signer's time is 2 more); the transaction's outputs say which.)
    if name == "KpfBiMergeBehind" || name == "KpfBiMergeHoldingFeeBehind" {
        let ps: Vec<(&Either, i64, i64)> = std::iter::once(l).chain(others.iter().copied()).filter_map(|x| match &x.obj {
            BilateralObj::Either(EitherObj::Position(p)) => Some((p, x.f.amount as i64, x.f.daa.unwrap_or(0) as i64)),
            _ => None,
        }).collect();
        for (i, a) in ps.iter().enumerate() {
            for (k, b) in ps.iter().enumerate() {
                if i != k {
                    let ones = if name == "KpfBiMergeBehind" { [ei::By::Nobody, ei::By::A, ei::By::B, ei::By::Both].map(|by| Either::merged(a.0, a.1, a.2, b.0, b.1, b.2, i64::MAX, by)).to_vec() } else { vec![Either::merged_fee(a.0, a.1, a.2, b.0, b.1, b.2, i64::MAX)] };
                    for (one, _) in ones.into_iter().flatten() {
                        v.push(either(EitherObj::Position(one)));
                    }
                }
            }
        }
        return v;
    }
    if ["KpfOrderMatchBehind", "KpfResTakeLeg"].contains(&name) {
        let mut items = vec![l];
        items.extend(others.iter().copied());
        for i in &tx.inputs {
            match spender_of(tx, &i.previous_outpoint) {
                Some((n, p)) if n == "KpfOrderMatchBehind" => v.extend(match_in(tx, &p, &l.lib, crate::bwatch::order_landings(tx, &p, &items, &[])).map(|(_, x)| x).unwrap_or_default()),
                Some((n, p)) if n == "KpfResTakeLeg" => v.extend(from_args(n, &p, &i.previous_outpoint, &items)),
                _ => {}
            }
        }
        return v;
    }
    // (A hand-over or a taking of an offered side: the position after and the leaver behind's note, from the copy that
    // spends the position (the folder's position, by its outpoint). Each object it spends has every one of them as a
    // candidate.)
    const SOLD: [&str; 4] = ["KpfBiHandOverBehind", "KpfBiHandOver", "KpfOfferTakeBehind", "KpfOfferTakeBilateral"];
    if SOLD.contains(&name) {
        let mut items = vec![l];
        items.extend(others.iter().copied());
        // (A leaver's reserve the hand-over or the taking shows is written again as it was: a reserve of the folder.)
        v.extend(items.iter().filter(|it| matches!(&it.obj, BilateralObj::Either(EitherObj::Reserve { .. }))).map(|it| it.obj.clone()));
        for i in &tx.inputs {
            let Some((n, p)) = spender_of(tx, &i.previous_outpoint) else { continue };
            if !SOLD.contains(&n) {
                continue;
            }
            let Some((x, f)) = items.iter().find_map(|it| match &it.obj {
                BilateralObj::Either(EitherObj::Position(x)) if it.f.op == i.previous_outpoint => Some((x, &it.f)),
                _ => None,
            }) else { continue };
            let (held, landed) = (f.amount as i64, f.daa.unwrap_or(0) as i64);
            v.extend(if n.starts_with("KpfBiHandOver") { handed_of(n, x, &p, held, landed) } else { taken_of(x, &p, held, landed) });
        }
        return v;
    }
    match o {
        EitherObj::Position(x) => {
            if let Some(p) = args_of("KpfBiStateBehind") {
                v.extend(stated(x, p, l.f.amount as i64).map(either));
                v.extend(closed_by_anyone_of(p, others));
                v.extend(ticket_again(x, p));
            }
            // (An addition to a side in the position; a close by both, its note.)
            if let Some((side, delta)) = args_of("KpfBiDepositBehind").and_then(|p| Some((num(p.get(5)?)?, num(p.get(6)?)?))) {
                v.extend(x.deposited(side, delta, l.f.daa.unwrap_or(0) as i64, i64::MAX).ok().map(|y| either(EitherObj::Position(y))));
            }
            if let Some((ns, asked)) = args_of("KpfBiCloseBothBehind").and_then(|p| Some((num(p.get(5)?)?, 0))) {
                v.extend(x.closed_both(ns, asked).ok().map(|n| either(EitherObj::Note { n, legs: x.x.legs.clone(), fees: x.x.fees.clone() })));
            }
            // (Two legs set off: the position after, and the note of the two pieces.)
            if let Some((ia, ib)) = args_of("KpfBiNetBehind").and_then(|p| Some((num(p.get(6)?)?, num(p.get(7)?)?))) {
                let (ia, ib) = (ia.max(0) as usize, ib.max(0) as usize);
                if let (Ok((after, n, _, _)), Some(pieces)) = (x.netted(l.f.amount as i64, ia, ib, l.f.daa.unwrap_or(0) as i64, i64::MAX, ei::By::Both), x.net_pieces(ia, ib)) {
                    v.push(either(EitherObj::Position(after)));
                    v.push(either(EitherObj::Note { n, legs: pieces.to_vec(), fees: vec![] }));
                }
            }
            // (The same of a position with a holding fee: who signed and `t` read from its arguments.)
            if let Some(p) = args.filter(|_| name == "KpfBiNetHoldingFeeBehind") {
                if let (Some(ia), Some(ib), Some(t), Some(by)) = (p.get(7).and_then(|b| num(b)), p.get(8).and_then(|b| num(b)), p.get(9).and_then(|b| num(b)), signers(p)) {
                    let (ia, ib) = (ia.max(0) as usize, ib.max(0) as usize);
                    if let (Ok((after, n, _, _)), Some(pieces)) = (x.netted_fee(l.f.amount as i64, ia, ib, t, l.f.daa.unwrap_or(0) as i64, i64::MAX, by), x.net_pieces(ia, ib)) {
                        v.push(either(EitherObj::Position(after)));
                        v.push(either(EitherObj::Note { n, legs: pieces.to_vec(), fees: x.net_piece_fees(ia, ib) }));
                    }
                }
            }
        }
        EitherObj::Statement { on, st, said, note } => {
            // (A mark applied: the position marked, or given back, its stater's time written again, and the reserve after
            // its apply; docs/DESIGN-MARK-LIVE.md.)
            if marks(st) {
                if let Some(tk) = PosWithdraw::read(said) {
                    // (Several legs, build LEGS: every leg at its row's price, leg k cut; given back with the stater's
                    // time where it wrote one. A step of several legs, build STEP-LEGS: the stater's time t0 + 701.)
                    if on.x.legs.len() >= 2 {
                        let m = if kpf_protocol::bilateral::is_step(st.kind, &tk) { on.legs_step_next(&tk, st.held, st.t0) } else { on.legs_mark_next_tk(&tk, st.held, st.t0) };
                        v.extend(m.map(|m| either(EitherObj::Position(m.next))));
                        v.push(either(EitherObj::Position(ei::mark_given_back_by(on, &st.stater_key, st.t0))));
                    } else if kpf_protocol::bilateral::is_step(st.kind, &tk) {
                        // (A step, docs/DESIGN-LAYOUT-W3.md 2: the stater's time t0 + 701 in the position after; given
                        // back, the stater's time written again.)
                        v.extend(on.step_next_at(tk.side, tk.amount, tk.cut(), &tk.rows, st.held, st.t0).map(|m| either(EitherObj::Position(m.next))));
                        v.push(either(EitherObj::Position(ei::mark_given_back_by(on, &st.stater_key, st.t0))));
                    } else {
                        v.extend(on.mark_next_cut(tk.side, tk.amount, tk.cut(), &tk.rows, st.held).map(|m| either(EitherObj::Position(m.next))));
                        // (Given back, the time of the stater's side written again, where the stater is a side's key: a
                        // part through a side's ticket may be the counterparty's or a stranger's (review IR22-4).)
                        v.push(either(EitherObj::Position(ei::mark_given_back_by(on, &st.stater_key, st.t0))));
                    }
                }
                if name == "KpfBiApplyWithdrawBehind" {
                    v.extend(mark_both_of(tx, &[&[l][..], others].concat()));
                }
                if let Some(p) = args_of("KpfBiApplyWithdrawLegsBehind") {
                    v.extend(mark_legs_applied_of(p, &[&[l][..], others].concat()));
                }
            }
            // (Applied: its note, with the leg; a late void writes the position again as `Bilateral::voided` does.)
            v.push(either(EitherObj::Note { n: *note, legs: on.x.legs.clone(), fees: on.x.fees.clone() }));
            if let Some(d) = l.f.daa {
                v.push(either(EitherObj::Position(on.voided(st, d))));
            }
            // (A void of a time ahead, of one later than its stater may state again, or whose cut is burned, writes the
            // position as the statement bound it. Review IR1-3.)
            v.push(either(EitherObj::Position(on.clone())));
            if let Some(p) = args_of("KpfStmtDisputePoint").filter(|p| p.len() >= 2) {
                if let (Some(disputer), Some(point)) = (b32(&p[p.len() - 2]), num(&p[p.len() - 1])) {
                    v.push(either(EitherObj::Pointed { on: on.clone(), q: Pointed { st: *st, disputer, point }, said: said.clone(), note: *note }));
                }
            }
        }
        EitherObj::Pointed { on, q, said, note } => {
            v.push(either(EitherObj::Position(on.clone())));
            v.extend([q.stood(), q.dismissed()].map(|st| either(EitherObj::Statement { on: on.clone(), st, said: said.clone(), note: *note })));
        }
        EitherObj::Note { n, .. } => {
            if let Some(p) = args_of("KpfResApplyLeftBilateral") {
                v.extend(applied(p, l, others));
            }
            if let Some(p) = args.filter(|_| name == "KpfResCallPayBilateral") {
                if let Some((rs, seed)) = others.iter().find_map(|it| match &it.obj {
                    BilateralObj::Either(EitherObj::Reserve { r, seed }) if r.sid == n.sid => Some((*r, *seed)),
                    _ => None,
                }) {
                    v.extend(share_of(p, &rs, seed, &[&[l][..], others].concat()));
                }
            }
        }
        EitherObj::Reserve { r, seed } => {
            if let Some(p) = args_of("KpfResApplyLeftBilateral") {
                v.extend(applied(p, l, others));
            }
            // (The owner's addition, by the 171 family's KpfBackedDeposit: review T39-5.)
            if let Some(delta) = args_of("KpfBackedDeposit").and_then(|p| num(p.get(6)?)) {
                v.push(either(EitherObj::Reserve { r: Reserve { held: r.held + delta, ..*r }, seed: *seed }));
            }
            // (A claim of it paid its share, swept or ended, the last ending its call; it brought back; a called reserve
            // shown by anyone's close of one of its positions, written again as it is.)
            if let Some(p) = args.filter(|_| name == "KpfResCallPayBilateral") {
                v.extend(share_of(p, r, *seed, &[&[l][..], others].concat()));
            }
            if let Some(p) = args_of("KpfBiStateBehind") {
                v.extend(closed_by_anyone_of(p, &[&[l][..], others].concat()));
            }
            // (A token statement of the 249 form showing it: anyone's close of the side behind it, called, or a side's
            // own end whose note asks it more than the position holds; written again as it was, its moving part the
            // arguments'. docs/DESIGN-TOKEN-LIVE.md, "As built, T2".)
            if args_of("KpfBiStateTokenBehind").is_some_and(|p| p.get(14).is_some_and(|m| *m == r.moving())) {
                v.push(either(EitherObj::Reserve { r: *r, seed: *seed }));
            }
            // (A mark's apply: the position marked or given back, the reserve after it or as it was; with both sides
            // behind, the receiving reserve written by the companion beside it.)
            if name == "KpfBiApplyWithdrawBehind" || name == "KpfResSettleBilateral" {
                v.extend(mark_both_of(tx, &[&[l][..], others].concat()));
            }
            // (A mark of several legs applied with this reserve, build LEGS.)
            if let Some(p) = args_of("KpfBiApplyWithdrawLegsBehind") {
                v.extend(mark_legs_applied_of(p, &[&[l][..], others].concat()));
            }
            // (A firm order's end shows the reserve it names and writes it again as it was: reviews IR9-1 and IR10-1; of a
            // series' book too, decision 121.)
            if name == "KpfOrderEndBehind" {
                v.push(either(EitherObj::Reserve { r: *r, seed: *seed }));
            }
            // (Decision 121: an option statement of the cell b showing it (`KpfBiStateOptionBehind`: the holder's mark, a
            // close whose note asks it more than the position holds, anyone's close of the writer's side behind it,
            // called), written again as it was, its moving part the arguments' fourteenth. Live run 54's lost mark.)
            if name == "KpfBiStateOptionBehind" && args.is_some_and(|p| p.len() == 15 && p[13] == r.moving()) {
                v.push(either(EitherObj::Reserve { r: *r, seed: *seed }));
            }
            // (Decision 121: the holder's mark applied with it, `KpfBiApplyWithdrawOptionBehind.apply`: the reserve after
            // it, or as it was where the mark is given back, from the position, the statement and the words its arguments
            // show.)
            if name == "KpfBiApplyWithdrawOptionBehind" {
                if let Some(after) = args.and_then(|p| mark_written_of(p, r)) {
                    v.push(either(EitherObj::Reserve { r: after, seed: *seed }));
                }
                v.push(either(EitherObj::Reserve { r: *r, seed: *seed }));
            }
            // (`back`, its rows shown by their hash: its call's time written, which its last argument says, or brought back.)
            if let Some(p) = args_of("KpfResWithdrawBilateral").filter(|p| p.get(4).is_some_and(|b| b.len() == 32)) {
                let after = if r.called == ei::CALLED { p.get(7).and_then(|b| num(b)).and_then(|at| ei::call_dated(r, at).ok()) } else { ei::brought_back(r).ok() };
                v.extend(after.map(|after| either(EitherObj::Reserve { r: after, seed: *seed })));
            }
            for n in ["KpfResTakeLeg", "KpfResWithdrawBilateral"] {
                if let Some(p) = args_of(n) {
                    let mut items = vec![l];
                    items.extend(others.iter().copied());
                    v.extend(from_args(n, p, &l.f.op, &items));
                }
            }
        }
        EitherObj::Order(_) => {
            if let Some(p) = args_of("KpfOrderMatchBehind") {
                let mut items = vec![l];
                items.extend(others.iter().copied());
                v.extend(match_in(tx, p, &l.lib, crate::bwatch::order_landings(tx, p, &items, &[])).map(|(_, x)| x).unwrap_or_default());
            }
            // (The position as the match wrote it, stamped: the takes beside it show its moving part whole.)
            if name == "KpfOrderMatchBehind" {
                let mut items = vec![l];
                items.extend(others.iter().copied());
                for i in &tx.inputs {
                    if let Some((n, p)) = spender_of(tx, &i.previous_outpoint).filter(|(n, _)| *n == "KpfResTakeLeg") {
                        v.extend(from_args(n, &p, &i.previous_outpoint, &items).into_iter().filter(|o| matches!(o, BilateralObj::Either(EitherObj::Position(_)))));
                    }
                }
            }
        }
    }
    v
}

/// Decision 121: the writer's reserve `r` after `KpfBiApplyWithdrawOptionBehind.apply` of the holder's mark, from its
/// arguments `p` (`option_build::option_mark_apply_as`: who, ageb, slotLen, the position's base, terms, leg and moving
/// part as the mark binds it, the statement's time, words, outputs, bond, stater, max delay and what it held, the
/// reserve's rows, books and moving part, the row): the position and the statement rebuilt and held to each other, then
/// `option_behind::mark_written_applied`. `None` where they are not read.
fn mark_written_of(p: &[Vec<u8>], r: &Reserve) -> Option<Reserve> {
    use kpf_protocol::option_stmt::{OptionObj, KIND_WITHDRAW};
    if p.len() < 18 || p[4].len() != 90 || p[6].len() != 249 || p[16] != r.moving() {
        return None;
    }
    let leg = &p[5];
    let bytes = [vec![11u8], p[4].clone(), kpf_protocol::state::sm8(num(&p[3])?).to_vec(), vec![1u8, u8::try_from(leg.len()).ok()?], leg.clone(), p[6].clone()].concat();
    let OptionObj::Position(on) = OptionObj::decode(&bytes).ok()? else { return None };
    let tk = PosWithdraw::read(&p[8])?;
    let st = Statement { position: on.hash(), dispute_period: on.x.dispute_period, max_delay: num(&p[12])?, kind: KIND_WITHDRAW, t0: num(&p[7])?, arg: kpf_protocol::committee::blake2b(&p[8]), outs: kpf_protocol::thin::Outs::read_249(&p[9])?, bond: num(&p[10])?, stater_key: b32(&p[11])?, held: num(&p[13])? };
    kpf_protocol::option_behind::mark_written_applied(&on, &tk, &st, r).ok().map(|m| m.reserve)
}

/// What `KpfBiApplyWithdrawBehind.apply` may have written, from its arguments `p` (the position as the mark binds it:
/// its terms, leg (with its holding fee and clock, where it has one) and moving part; the statement's kind (argument 6,
/// since the statement layout); what is said; what it held; the reserve's parts and the leg's row): the position
/// marked and given back, and the reserve after the mark (`either::mark_test`) and as it was, its seed the folder's.
fn mark_applied_of(p: &[Vec<u8>], items: &[&Loaded]) -> Vec<BilateralObj> {
    let mut v = vec![];
    if p.len() < 19 || p[5].len() != 249 || p[8].len() != 228 {
        return v;
    }
    let (Ok(on), Some(tk), Some(t0), Some(held)) = (Either::from_file_bytes(&[p[3].clone(), p[4].clone(), p[5].clone()].concat()), PosWithdraw::read(&p[8]), num(&p[7]), num(&p[13])) else { return v };
    // (A step, kind 3 at argument 6: the stater's time t0 + 701 after it; given back, the stater's time written again.)
    if num(&p[6]).is_some_and(|k| kpf_protocol::bilateral::is_step(k, &tk)) {
        if let Ok(stater) = <[u8; 32]>::try_from(&p[11][..]) {
            v.extend(on.step_next_at(tk.side, tk.amount, tk.cut(), &tk.rows, held, t0).map(|m| either(EitherObj::Position(m.next))));
            v.push(either(EitherObj::Position(ei::mark_given_back_by(&on, &stater, t0))));
        }
    } else {
        v.extend(on.mark_next_cut(tk.side, tk.amount, tk.cut(), &tk.rows, held).map(|m| either(EitherObj::Position(m.next))));
        // (Given back at the stater's side, argument 11 (review IR22-4).)
        if let Ok(stater) = <[u8; 32]>::try_from(&p[11][..]) {
            v.push(either(EitherObj::Position(ei::mark_given_back_by(&on, &stater, t0))));
        }
    }
    let (Some(rs), Some(row), Some(r)) = (ei::reserve_of_parts(&p[14], &p[15], &p[16], &p[17]), tk.rows.first(), num(&p[18])) else { return v };
    // (One side behind: that side's reserve; both behind: the side of the reserve shown, the one that pays.)
    let Some(q) = (match on.mark_sides() {
        Some((_, q)) => Some(q),
        None if on.mark_both() => [SIDE_A, SIDE_B].into_iter().find(|s| on.sid_of(*s) == rs.sid),
        None => None,
    }) else { return v };
    let seed = seed_of(&rs.sid, items);
    v.push(either(EitherObj::Reserve { r: rs, seed }));
    if let Some(l) = on.x.legs.first() {
        if let Ok((after, _)) = ei::mark_test_cut(&rs, q, l, on.x.fee_of(0).as_ref(), t0, r.max(0) as usize, row.a, row.gain, &row.h, tk.cut()) {
            v.push(either(EitherObj::Reserve { r: after, seed }));
        }
    }
    v
}

/// What `KpfBiApplyWithdrawLegsBehind.apply` may have written, from its arguments `p` (the position of several legs as
/// the mark binds it: its terms, its legs one after the other (a fee leg with its fee and clock) and its moving part; the
/// statement's kind, time, what is said and the outputs; the bond, the stater, the max delay, what it held; the
/// reserve's parts and the legs' rows packed): the position marked and given back, and the reserve after the mark
/// (`either_legs::mark_test_legs`) and as it was, its seed the folder's (docs/DESIGN-LAYOUT-W3.md, "As built, build
/// LEGS").
fn mark_legs_applied_of(p: &[Vec<u8>], items: &[&Loaded]) -> Vec<BilateralObj> {
    let mut v = vec![];
    if p.len() < 20 || p[6].len() != 249 {
        return v;
    }
    let (Ok(on), Some(tk), Some(t0), Some(held), Some(stater)) = (Either::from_file_bytes(&[p[3].clone(), p[4].clone(), p[6].clone()].concat()), PosWithdraw::read(&p[9]), num(&p[8]), num(&p[14]), b32(&p[12])) else { return v };
    // (A step, kind 3 at argument 7: the stater's time t0 + 701 after it; docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS".)
    let m = if num(&p[7]).is_some_and(|k| kpf_protocol::bilateral::is_step(k, &tk)) { on.legs_step_next(&tk, held, t0) } else { on.legs_mark_next_tk(&tk, held, t0) };
    v.extend(m.map(|m| either(EitherObj::Position(m.next))));
    v.push(either(EitherObj::Position(ei::mark_given_back_by(&on, &stater, t0))));
    let Some(rs) = ei::reserve_of_parts(&p[15], &p[16], &p[17], &p[18]) else { return v };
    let seed = seed_of(&rs.sid, items);
    v.push(either(EitherObj::Reserve { r: rs, seed }));
    let (Some((_, q)), Some(at), Some(last)) = (on.mark_sides(), kpf_protocol::either_legs::legs_rows_of(&rs, &on.x.legs), tk.rows.last()) else { return v };
    let fees: Vec<Option<HoldingFee>> = (0..on.x.legs.len()).map(|i| on.x.fee_of(i)).collect();
    let prices: Vec<i64> = tk.rows.iter().map(|r| r.a).collect();
    // (A leg out, docs/DESIGN-LEG-OUT.md 4.2: its leg's piece is all its units.)
    let (k, u, _) = tk.piece();
    if let Ok((after, _)) = kpf_protocol::either_legs::mark_test_legs_piece(&rs, q, &on.x.legs, &fees, t0, &at, &prices, last.gain, &last.h, k, u, tk.skip > 0) {
        v.push(either(EitherObj::Reserve { r: after, seed }));
    }
    v
}

/// The arguments each copy of the script `want` among the inputs of `tx` showed (its entry's, without the entry's tag
/// and its redeem script): of every one, since a transaction may hold several.
fn args_of_script(tx: &Transaction, want: &str) -> Vec<Vec<Vec<u8>>> {
    tx.inputs.iter().filter_map(|i| {
        let mut p = kpf_protocol::thin_read::pushes(&i.signature_script)?;
        if tb::code_of(want).ok()? != p.last()?.as_slice() {
            return None;
        }
        p.truncate(p.len().saturating_sub(2));
        Some(p)
    }).collect()
}

/// What the apply of a mark may have written under its id, from every copy of it the transaction spent: the apply's
/// (the position marked or given back, the paying reserve after or as it was) and, with both sides behind, its
/// companion's (the receiving reserve after or as it was), so that the reading of any one of the objects it spent
/// rebuilds every object it wrote.
fn mark_both_of(tx: &Transaction, items: &[&Loaded]) -> Vec<BilateralObj> {
    let mut v = vec![];
    for p in args_of_script(tx, "KpfBiApplyWithdrawBehind") {
        v.extend(mark_applied_of(&p, items));
    }
    for p in args_of_script(tx, "KpfResSettleBilateral") {
        v.extend(mark_settled_of(&p, items));
    }
    v
}

/// What `KpfResSettleBilateral.settle` may have written beside the apply of a mark of both sides behind, from its
/// arguments `p` (as the apply's, then the statement's input and the receiving reserve's parts and the leg's row): the
/// receiving reserve after the mark (`either::mark_settle_fee`) and as it was, its seed the folder's.
fn mark_settled_of(p: &[Vec<u8>], items: &[&Loaded]) -> Vec<BilateralObj> {
    let mut v = vec![];
    if p.len() < 19 || p[5].len() != 249 || p[7].len() != 228 {
        return v;
    }
    let (Ok(on), Some(tk), Some(t0), Some(rs), Some(r)) = (Either::from_file_bytes(&[p[3].clone(), p[4].clone(), p[5].clone()].concat()), PosWithdraw::read(&p[7]), num(&p[6]), ei::reserve_of_parts(&p[14], &p[15], &p[16], &p[17]), num(&p[18])) else { return v };
    let seed = seed_of(&rs.sid, items);
    v.push(either(EitherObj::Reserve { r: rs, seed }));
    let (Some(s), Some(l), Some(row)) = ([SIDE_A, SIDE_B].into_iter().find(|s| on.sid_of(*s) == rs.sid), on.x.legs.first(), tk.rows.first()) else { return v };
    if let Ok((after, _)) = ei::mark_settle_cut(&rs, s, l, on.x.fee_of(0).as_ref(), t0, r.max(0) as usize, row.a, tk.cut()) {
        v.push(either(EitherObj::Reserve { r: after, seed }));
    }
    v
}

/// The exit note an exit's statement on `x` wrote again (its arguments `p`: the note at the third place of `who`, `xn`
/// at 15; review IR14-1), as the ticket it was.
fn ticket_again(x: &Either, p: &[Vec<u8>]) -> Option<BilateralObj> {
    let noted = p.first().is_some_and(|w| w.len() == 24 && w[16..24] != w[8..16]);
    if !noted {
        return None;
    }
    let side = PosWithdraw::read(p.get(7)?)?.side;
    let n0 = kpf_protocol::exit::ExitNote::from_xn([0; 32], x.x.key_of(side)?, side, p.get(15)?)?;
    let n = kpf_protocol::exit::ExitNote { hu: kpf_protocol::exit::ticket_h_249(x, side, n0.k, n0.keep_lo, n0.keep_hi).ok()?, ..n0 };
    crate::exit_cmds::ticket_known(&n);
    Some(BilateralObj::Offer(n.offer()))
}

/// What anyone's close (`KpfBiStateBehind` or its twin of several legs, its arguments `p`) made beside the object read:
/// the statement on a position the folder holds, and the called reserve it showed (its moving part the arguments'),
/// written again as it was.
fn closed_by_anyone_of(p: &[Vec<u8>], items: &[&Loaded]) -> Vec<BilateralObj> {
    let mut v = vec![];
    for it in items {
        match &it.obj {
            BilateralObj::Either(EitherObj::Position(x)) => v.extend(stated(x, p, it.f.amount as i64).map(either)),
            BilateralObj::Either(EitherObj::Reserve { r, seed }) if p.get(14).is_some_and(|m| *m == r.moving()) => v.push(either(EitherObj::Reserve { r: *r, seed: *seed })),
            _ => {}
        }
    }
    v
}

/// A claim of a called reserve paid its share (`KpfResCallPayBilateral`, its arguments `p`): the reserve after, the
/// note of coins into a payee reserve, the claim again; the claim's value read from the folder's file of it.
fn share_of(p: &[Vec<u8>], r: &Reserve, seed: [u8; 32], items: &[&Loaded]) -> Vec<BilateralObj> {
    // (Rebuild D: the claim's root follows its amount, and the counter's root its amount: a floor, a mark and a call
    // count each.)
    let (Some(paid), Some(payee), Some(key), Some(amount), Some(root)) = (p.get(7).and_then(|b| num(b)), p.get(8).and_then(|b| b32(b)), p.get(9).and_then(|b| b32(b)), p.get(10).and_then(|b| num(b)), p.get(11).and_then(|b| b32(b))) else { return vec![] };
    let c = ei::claim_with(r.sid, paid, payee, key, amount, root);
    let value = items.iter().find(|it| matches!(&it.obj, BilateralObj::Either(EitherObj::Note { n, .. }) if n.hash() == c.hash())).map(|it| it.f.amount as i64).unwrap_or(kpf_protocol::reserve::NOTE_MIN);
    // (Ended by its key where its last argument is a signature of the whole: review T41-6.)
    let ended = p.get(16).is_some_and(|s| s.len() == 65 && s[64] == 1);
    // (The age it asked of the reserve and the claim: a claim to a reserve swept at thirty days while that reserve is
    // still owed, review IR1-5; the payee's claim to the reserve it showed, review IR4-1.)
    let age = p.get(1).and_then(|b| num(b)).unwrap_or(0);
    let counter = match (p.get(12).and_then(|b| num(b)), p.get(13).and_then(|b| b32(b)), p.get(14).and_then(|b| num(b)), p.get(15).and_then(|b| b32(b))) {
        (Some(dp), Some(dk), Some(da), Some(dr)) if da > 0 => Some(ei::claim_with(payee, dp, r.sid, dk, da, dr)),
        _ => None,
    };
    let Ok(sp) = (if ended { ei::share_ended(r, &c, value) } else { ei::share_paid_at(r, &c, value, age, counter.as_ref()) }) else { return vec![] };
    let mut v = vec![either(EitherObj::Reserve { r: sp.reserve, seed })];
    for n in [sp.coins.map(|(c, _)| c), sp.again].into_iter().flatten() {
        v.push(either(EitherObj::Note { n, legs: vec![], fees: vec![] }));
    }
    v
}

/// Whether an object of this form is the watched keys': a position of theirs or a statement on one, a reserve they own,
/// a note that pays one of them; a note into a reserve of theirs is learnt with that reserve's. And (review IR1-4,
/// IR1-6) every position, statement and dispute that names, as a side's reserve, a called reserve the watched keys own,
/// face or are owed by (`CALLED`), and every note of legs into such a reserve: a claimant judges and closes the called
/// reserve's other positions and applies their notes, for its own share.
pub(super) fn watched(w: &Watch, o: &EitherObj) -> bool {
    let called = |s: &[u8; 32]| CALLED.with(|c| c.borrow().contains(s));
    match o {
        EitherObj::Reserve { r, .. } => w.me.contains(&r.owner) || NAMED.with(|n| n.borrow().contains(&r.sid)),
        // (Live run 39: a note into a watched key's own reserve is applied by duty 5, so its spender is read too: else
        // the loop tries it again each round, refused as spent.)
        EitherObj::Note { n, .. } => w.me.contains(&n.key) || (!n.is_claim() && called(&n.sid)) || OWN.with(|o| o.borrow().contains(&n.sid)),
        EitherObj::Order(o) => w.me.contains(&o.owner),
        o => o.position().is_some_and(|p| ours(w, &p.x) || called(&p.sid_a) || called(&p.sid_b)),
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
pub(super) fn judged(w: &Watch, on: &Either, st: &Statement, tk: &PosWithdraw) -> Result<Option<(i64, String)>, super::Unjudged> {
    // (Decision 254: a statement that stands again at the feed alone.)
    super::unjudged(super::unpanicked(|| super::feed_alone(st, || judged_at(w, on, st, tk))))
}

fn judged_at(w: &Watch, on: &Either, st: &Statement, tk: &PosWithdraw) -> Result<Option<(i64, String)>, String> {
    let own: Vec<i64> = tk.rows.iter().map(|r| r.a).collect();
    if let Some(pt) = on.wrong_point_at(st.kind, tk, &st.stater_key, &st.outs, st.held, &own, st.t0).filter(|p| *p == 0 || p % 2 == 1) {
        // (Review IR24-1: an end answered by neither verdict, its numbers past 64 bits, is named at its wrong row.)
        let dead = on.end_judged(st.kind, tk, &st.stater_key, &st.outs, st.held).is_none();
        return Ok(Some((pt, super::wrong_said(pt, dead, ": undisputed, it takes from a reserve behind a side"))));
    }
    // (Every leg whose market has a reading is judged, whatever order the legs stand in; a market with none holds back
    // only its own leg's price, said where nothing judged is wrong: review T42-1's lesson for a position's legs.)
    // (One-sided, E5: in the stater's favour beyond the most spread a citation carries and the margin, against it beyond
    // the tolerance and the margin: `super::beyond`.)
    let mut unjudged = None;
    for (i, r) in tk.rows.iter().enumerate() {
        let Some(leg) = on.x.legs.get(i) else { break };
        // (Item 5: at the committee's price where the loop holds it, exactly as its citation answers, for whoever
        // states: `super::committee_price`.)
        let up = kpf_protocol::thin::stater_favours_up(&st.stater_key, &on.x.a_key, &on.x.b_key, leg);
        // (Review IR13-11: disputed where nothing the loop holds proves it right: wrong, or proved neither way.)
        if let Ok(h) = super::committee_price(w, leg, st.t0) {
            // (Review IR22-7: an execution of the participant's own ticket, only where proved WRONG.)
            let v = h.verdict(leg, r.a, on.x.t.g_bps, up);
            if v == Some(false) || (v.is_none() && !super::own_ticket(w, on.x.key_of(tk.side), on.x.key_of(3 - tk.side), st)) {
                return Ok(Some((2 * (i as i64 + 1), super::held_said(r.a, &h, on.x.t.g_bps, st.t0))));
            }
            continue;
        }
        if log_of(w, &leg.market).is_none() {
            unjudged.get_or_insert(format!("the market {} has no log of its own (--feed-log MARKET=FILE): its leg is not judged (no blind dispute)", &to_hex(&leg.market)[..16]));
            continue;
        }
        let Some(ls) = lines(w, &leg.market, leg.price_max, st.t0) else {
            unjudged.get_or_insert(format!("the feed of the market {} has no reading at the grid time {}: its price is judged again {RETRY_DAA} DAA later (no blind dispute)", &to_hex(&leg.market)[..16], st.t0));
            continue;
        };
        // (Review IR4-2: for whoever states it, a key that is neither side's held to the spread on both sides.)
        // (An exit stated by another key than the side's: the committee's spread in its favour, docs/DESIGN-EXIT-ONE.md 2.5.)
        let favour = if st.kind == kpf_protocol::bilateral::KIND_POSITION_CLOSE && on.x.key_of(tk.side) != Some(st.stater_key) { super::spread_of_exits(w, leg, on.x.t.g_bps) } else { kpf_protocol::thin::spread_most(on.x.t.g_bps) };
        if ls.iter().all(|l| super::beyond_favour(r.a, *l, on.x.t.g_bps, w.margin_bps, up, favour)) {
            return Ok(Some((2 * (i as i64 + 1), price_said(r.a, &ls, on.x.t.g_bps, w.margin_bps, up.unwrap_or(ls.first().is_some_and(|l| r.a > *l)), st.t0))));
        }
        super::band_kept(w, st, &position_id(&on.x), 2 * (i as i64 + 1), r.a, &ls, leg, on.x.t.g_bps, up);
    }
    match unjudged {
        Some(x) => Err(x),
        None => Ok(None),
    }
}

/// Duties 1 and 3 on a statement of this form: the dispute of the point `pt` on its own coin, then, at the end (point 0),
/// its answer chained on the dispute's output and change. Review IR25-1: as `super::dispute_and_answer`, the answer of
/// an end or a row is built first, and the point disputed only where it is built WRONG (`answer_first`).
#[allow(clippy::too_many_arguments)]
fn dispute(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, l: &Loaded, on: &Either, st: &Statement, said: &[u8], note: &EitherNote, tk: &PosWithdraw, landed: u64, pt: i64, now: i64) -> R<Option<String>> {
    let coin = coin_for(w, pool, st.bond.saturating_add(DISPUTE_FEES))?;
    let lib = l.lib;
    let dead = on.end_judged(st.kind, tk, &st.stater_key, &st.outs, st.held).is_none();
    let pt = answer_first(w, node, l, on, st, tk, landed, pt, now, dead, &coin)?;
    // (Review IR3-4: a copy held by a waiting transaction is met at once: `point_sent`.)
    let made = |q: Pointed| either(EitherObj::Pointed { on: on.clone(), q, said: said.to_vec(), note: *note });
    let named = st.named(pt, tk.rows.len() as i64).ok_or("the statement stands again, and is disputed no more for this point (decision 364 of docs/DESIGN-STAKE-CAP.md)")?;
    let (sg, q) = point_sent(w, node, &lib, &OLive { daa: landed, ..live(l, *st) }, said, named, super::hint_249(on, st, named), &coin, &made)?;
    kept_dispute(w, node, state, &sg, &lib, &q, (l.f.redeem.as_slice(), l.f.op), &coin, st, landed as i64);
    state.disputed.push((super::dispute_key(st), position_id(&on.x), named));
    state.pending.push((to_hex(&q.hash()), now));
    let o = &sg.tx.outputs[0];
    let obj = OLive { s: q, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: now.max(0) as u64 };
    let mut change = change_of(w, &sg);
    if pt % 2 == 1 {
        // (A row is judged exactly: its answer WRONG chained on the dispute, as an end's.)
        return Ok(answer_row(w, node, &mut change, &lib, obj, on, note, tk, pt, true).err());
    }
    // (Review IR24-1: an end answered by neither verdict, no row of it wrong at its own prices, is not answered: its
    // dispute lapses, both bonds back, the position again.)
    if pt == 0 && dead {
        println!("its end is answered by neither verdict (its numbers pass 64 bits): not answered; the dispute lapses a dispute period after it lands, both bonds back, and the position comes back");
        return Ok(None);
    }
    if pt != 0 {
        println!("its price is answered with the committee's price note of DAA {} (E1: the loop writes the note from the members' signed prices of `--signed-prices DIR`, once it is in a block cites it); unanswered by DAA {} (P_PRICE where that is longer than the period) it lapses, both bonds back", st.t0, obj.daa as i64 + obj.s.lapse_age());
        return Ok(None);
    }
    Ok(answer(w, node, &mut change, &lib, obj, on, note, tk, true).err())
}

/// Review IR25-1: the point the loop disputes of `st` on this form, its answer built first (as `super::answer_first`):
/// `pt` where it is a price, the end no verdict answers, or an end or a row whose answer is built WRONG against the
/// dispute as it will stand (built and not sent); point 0 where that answer is not built or is RIGHT and the end is
/// `dead` (it lapses); `Err` otherwise, the dispute not sent: the loop sends no dispute it cannot answer.
#[allow(clippy::too_many_arguments)]
fn answer_first(w: &Watch, node: &mut N, l: &Loaded, on: &Either, st: &Statement, tk: &PosWithdraw, landed: u64, pt: i64, now: i64, dead: bool, coin: &KeyUtxo) -> R<i64> {
    if !(pt == 0 || pt % 2 == 1) || (pt == 0 && dead) {
        return Ok(pt);
    }
    let lib = l.lib;
    let s = script(w, &lib, "KpfStmtDisputeOpen", node)?;
    let named = st.named(pt, tk.rows.len() as i64).unwrap_or(pt);
    let (b, q) = tb::bilateral_point_asking(&lib, &OLive { daa: landed, ..live(l, *st) }, &tk.said(), &s, w.funder, named, &super::hint_249(on, st, named), payer(w, coin)).map_err(e)?;
    let o = &b.tx.outputs[0];
    let obj = OLive { s: q, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: b.tx.id(), index: 0 }, daa: now.max(0) as u64 };
    let built = if pt == 0 { end_answer_built(w, node, &lib, &obj, on, tk, coin) } else { row_answer_built(w, node, &lib, &obj, on, tk, pt, coin) };
    // (Review IR26-5: and within a node's standard masses once signed, as `super::answer_first`: an end's answer that
    // passes them has the first wrong row disputed instead, where its answer is WRONG within them; else nothing.)
    let heavy = |b: &kpf_protocol::oracle_build::OBuilt| super::over_standard(w, b);
    let why = match built {
        Ok((b, false, _)) => match heavy(&b) {
            None => return Ok(pt),
            Some(x) if pt == 0 => {
                if let Some(r) = on.wrong_row(st.kind, tk, &st.stater_key, st.t0) {
                    if matches!(row_answer_built(w, node, &lib, &obj, on, tk, r, coin), Ok((b, false, _)) if heavy(&b).is_none()) {
                        println!("its end's answer {x}: its row {} is disputed instead, answered WRONG within them", (r + 1) / 2);
                        return Ok(r);
                    }
                }
                return Err(format!("its end is judged wrong and its answer {x}, and no row of it is answered WRONG within them: not disputed (the loop sends no dispute it cannot answer); a human reads the statement and disputes by hand by DAA {}", st.last_dispute()));
            }
            Some(x) => format!("its answer {x}"),
        },
        Ok(_) => "its answer is RIGHT".to_string(),
        Err(x) => format!("its answer is not built: {x}"),
    };
    if dead {
        println!("the point {pt} is not disputed ({why}): its end is answered by neither verdict, so its point 0 is, which nobody answers either way: it lapses a dispute period after it lands, both bonds back, and the position comes back");
        return Ok(0);
    }
    Err(format!("its point {pt} is judged wrong and not disputed ({why}): the loop sends no dispute it cannot answer WRONG; a human reads the statement and disputes by hand by DAA {}", st.last_dispute()))
}

/// The answer of the end (point 0) of the disputed statement `obj` of this form, built on `coin`: the transaction, its
/// verdict (true: RIGHT), its script.
#[allow(clippy::too_many_arguments)]
fn end_answer_built(w: &Watch, node: &mut N, lib: &[u8; 32], obj: &OLive<Pointed>, on: &Either, tk: &PosWithdraw, coin: &KeyUtxo) -> R<(kpf_protocol::oracle_build::OBuilt, bool, &'static str)> {
    // (A step, docs/DESIGN-LAYOUT-W3.md 2.2, is answered as a mark.)
    let mark = obj.s.st.kind == kpf_protocol::bilateral::KIND_POSITION_WITHDRAW || kpf_protocol::bilateral::is_step(obj.s.st.kind, tk);
    let name = if mark { "KpfBiAnswerWithdrawBehind" } else { on.named("KpfBiAnswerCloseBehind") };
    let s = script(w, lib, name, node)?;
    let (b, right) = if mark { eb::answer_withdraw_behind(lib, obj, on, tk, &s, w.funder, payer(w, coin), None) } else { eb::answer_close_behind(lib, obj, on, tk, &s, w.funder, payer(w, coin), None) }.map_err(e)?;
    Ok((b, right, name))
}

/// The answer of the end (point 0) of a disputed statement of this form, on a coin of the pool (`chained`: on the
/// dispute just sent).
#[allow(clippy::too_many_arguments)]
fn answer(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, lib: &[u8; 32], obj: OLive<Pointed>, on: &Either, note: &EitherNote, tk: &PosWithdraw, chained: bool) -> R<()> {
    let coin = coin_of(w, pool)?;
    let (b, right, name) = end_answer_built(w, node, lib, &obj, on, tk, &coin)?;
    println!("answer{}: the end of a statement on a position with a side behind is {}", if chained { ", chained on the dispute" } else { "" }, if right { "RIGHT: the statement stands again" } else { "WRONG: the position again; half the stater's bond to the funder" });
    let made = if right { EitherObj::Statement { on: on.clone(), st: obj.s.stood(), said: tk.said(), note: *note } } else { EitherObj::Position(on.clone()) };
    send(w, node, "statement answer", b, Some(crate::fees::answer_bound(&obj.s, obj.daa as i64, right, 0)), lib, &[Made2::Obj(0, either(made), None), Made2::Script(1, name)]).map(|_| ())
}

/// The answer of a row (the odd point `at`) of a disputed statement of this form (review IR1-2 b): by `KpfStmtAnswerRow`
/// where the row's leg has no holding fee, else by `KpfBiAnswerRowHoldingFee` (`either_build::answer_row_fee_behind`),
/// the verdict the model's. On a coin of the pool (`chained`: on the dispute just sent).
#[allow(clippy::too_many_arguments)]
fn answer_row(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, lib: &[u8; 32], obj: OLive<Pointed>, on: &Either, note: &EitherNote, tk: &PosWithdraw, at: i64, chained: bool) -> R<()> {
    let coin = coin_of(w, pool)?;
    let (b, right, name) = row_answer_built(w, node, lib, &obj, on, tk, at, &coin)?;
    println!("answer{}: the row {} of a statement on a position with a side behind is {}", if chained { ", chained on the dispute" } else { "" }, (at + 1) / 2, if right { "RIGHT: the statement stands again" } else { "WRONG: the position again; half the stater's bond to the funder" });
    let made = if right { EitherObj::Statement { on: on.clone(), st: obj.s.stood(), said: tk.said(), note: *note } } else { EitherObj::Position(on.clone()) };
    send(w, node, "statement answer", b, Some(crate::fees::answer_bound(&obj.s, obj.daa as i64, right, at)), lib, &[Made2::Obj(0, either(made), None), Made2::Script(1, name)]).map(|_| ())
}

/// The answer of the row `at` of the disputed statement `obj` on `on`, built: the transaction, its verdict, its script.
#[allow(clippy::too_many_arguments)]
pub(crate) fn row_answer_built(w: &Watch, node: &mut N, lib: &[u8; 32], obj: &OLive<Pointed>, on: &Either, tk: &PosWithdraw, at: i64, coin: &KeyUtxo) -> R<(kpf_protocol::oracle_build::OBuilt, bool, &'static str)> {
    let i = ((at + 1) / 2) as usize;
    if at < 1 || at % 2 != 1 || i > tk.rows.len() {
        return Err(format!("the point {at} is no row of the statement (a row is the point 2i - 1 of a row i of its trace)"));
    }
    // (Review IR26-4: a row is opened by the position's chain that hashes to it, whatever its place, as the 183 loop
    // opens one (`bilateral_cmds::opening_bilateral`): `wrong_row` names the row after a row of another chain, which in a
    // trace of more rows than legs stands at another place than its leg's.)
    let g = tk.rows[i - 1].g;
    let (prev, leg, fee) = crate::bilateral_cmds::opening_bilateral(&on.x, &g).ok_or("the row carries a chain none of the position's: answer the row after it, or the end")?;
    if fee.is_some() {
        let s = script(w, lib, "KpfBiAnswerRowHoldingFee", node)?;
        let (b, r) = eb::answer_row_fee_behind(lib, obj, on, tk, at, &s, w.funder, payer(w, coin), None).map_err(e)?;
        return Ok((b, r, "KpfBiAnswerRowHoldingFee"));
    }
    let s = script(w, lib, "KpfStmtAnswerRow", node)?;
    let (b, r) = kpf_protocol::thin_build::answer_row_at(lib, obj, tk, at, &prev, &leg, &s, w.funder, payer(w, coin), None).map_err(e)?;
    Ok((b, r, "KpfStmtAnswerRow"))
}

/// A mark that stood (docs/DESIGN-MARK-LIVE.md, "As built, step 1"): one grid step after it could first be applied, a
/// loop that is not its stater's gives it back, paid from the stater's bond (`KpfBiGiveBackBehind`, no reserve
/// shown; review IR11-1); before it, or by its stater's loop, it is applied with the reserve behind as the folder holds
/// it (`apply`: whole where that reserve pays it, the position given back otherwise).
#[allow(clippy::too_many_arguments)]
fn apply_mark(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, all: &[Entry], en: &Entry, on: &Either, st: &Statement, tk: &PosWithdraw, landed: u64, now: i64, mine: bool) -> R<()> {
    let lib = en.l.lib;
    let first = ei::mark_first(st, landed as i64);
    let obj = OLive { daa: landed, ..live(&en.l, *st) };
    if on.mark_both() {
        return apply_mark_both(w, node, pool, all, en, on, st, tk, &obj, first, now, mine);
    }
    let (_, q) = on.mark_sides().ok_or("a mark of step 1 has one side behind")?;
    let reserve = reserve_in(all, &on.sid_of(q));
    let late = now >= first + ei::MARK_STANDS_DAA;
    if (late && !mine) || reserve.is_none() {
        if !late {
            return Err(format!("the reserve behind ({}) is not in the folder: the mark is given back by anyone from DAA {}", &to_hex(&on.sid_of(q))[..16], first + ei::MARK_STANDS_DAA));
        }
        let c = coin_of(w, pool)?;
        let s = script(w, &lib, eb::GIVE_BACK, node)?;
        let b = eb::give_back_mark(&lib, &obj, on, tk, &s, w.funder, payer(w, &c)).map_err(e)?;
        println!("give back: {} stood at its price past its grid step (DAA {}): the position again, the funder paid {} KAS of the stater's bond (review IR11-1)", en.path, first + ei::MARK_STANDS_DAA, fmt_kas(ei::MARK_ENDER_PAY as i128));
        return send(w, node, "statement apply --give-back", b, None, &lib, &[Made2::Obj(0, either(EitherObj::Position(ei::mark_given_back_by(on, &st.stater_key, st.t0))), None), Made2::Script(1, eb::GIVE_BACK)]).map(|_| ());
    }
    let (ren, r, seed) = reserve.ok_or("the reserve")?;
    let c = coin_of(w, pool)?;
    // (Several legs, build LEGS: KpfBiApplyWithdrawLegsBehind, each leg in its own row of the reserve.)
    let part = crate::bilateral_cmds::part_run(&lib, eb::apply_of(on), |s| if on.x.legs.len() >= 2 { eb::apply_mark_legs_behind(&lib, &obj, on, tk, &live(&ren.l, r), s, payer(w, &c)) } else { eb::apply_mark_behind(&lib, &obj, on, tk, &live(&ren.l, r), s, payer(w, &c)) })?;
    let s = script(w, &lib, part, node)?;
    let built = if on.x.legs.len() >= 2 { eb::apply_mark_legs_behind(&lib, &obj, on, tk, &live(&ren.l, r), &s, payer(w, &c)) } else { eb::apply_mark_behind(&lib, &obj, on, tk, &live(&ren.l, r), &s, payer(w, &c)) };
    let (b, ma) = built.map_err(e)?;
    if ma.whole {
        println!("apply: the mark {} stood; applied with reserve {} (it {} {} KAS)", en.path, &to_hex(&r.sid)[..16], if ma.moved < 0 { "pays" } else { "is paid" }, fmt_kas(ma.moved.abs() as i128));
    } else {
        println!("apply: the mark {} stood; given back: {}", en.path, ma.why.unwrap_or("the reserve does not pay it"));
    }
    send(w, node, "statement apply (a mark)", b, None, &lib, &[Made2::Obj(0, either(EitherObj::Position(ma.position.clone())), None), Made2::Obj(2, either(EitherObj::Reserve { r: ma.reserve, seed }), None), Made2::Script(1, eb::apply_of(on))]).map(|_| ())
}

/// A mark of both sides behind that stood (docs/DESIGN-MARK-LIVE.md, "As built, step 3: both sides behind"): applied with
/// both reserves as the folder holds them (`KpfBiApplyWithdrawBehind` with the paying one beside `KpfResSettleBilateral`
/// with the receiving one: whole, or everything given back where the paying one does not pay). One grid step after it
/// could first be applied, a loop that is not its stater's gives it back for pay, and so does its stater's loop where
/// the apply is refused (the receiving reserve called or short of its floors) or a reserve is not in the folder, paying
/// its own funder.
#[allow(clippy::too_many_arguments)]
fn apply_mark_both(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, all: &[Entry], en: &Entry, on: &Either, st: &Statement, tk: &PosWithdraw, obj: &OLive<Statement>, first: i64, now: i64, mine: bool) -> R<()> {
    let lib = en.l.lib;
    let late = now >= first + ei::MARK_STANDS_DAA;
    let (ra, rb) = (reserve_in(all, &on.sid_of(SIDE_A)), reserve_in(all, &on.sid_of(SIDE_B)));
    let refused = match (&ra, &rb) {
        (Some((_, a, _)), Some((_, b, _))) => ei::mark_applied_both(on, tk, st, a, b).err().map(|y| y.to_string()),
        _ => Some(format!("both reserves behind ({} and {}) are not in the folder", &to_hex(&on.sid_of(SIDE_A))[..16], &to_hex(&on.sid_of(SIDE_B))[..16])),
    };
    if late && (!mine || refused.is_some()) {
        let c = coin_of(w, pool)?;
        let s = script(w, &lib, eb::GIVE_BACK, node)?;
        let b = eb::give_back_mark(&lib, obj, on, tk, &s, w.funder, payer(w, &c)).map_err(e)?;
        println!("give back: {} stood at its price past its grid step (DAA {}){}: the position again, the funder paid {} KAS of the stater's bond (review IR11-1)", en.path, first + ei::MARK_STANDS_DAA, refused.as_ref().map(|y| format!(", its apply refused ({y})")).unwrap_or_default(), fmt_kas(ei::MARK_ENDER_PAY as i128));
        return send(w, node, "statement apply --give-back", b, None, &lib, &[Made2::Obj(0, either(EitherObj::Position(ei::mark_given_back_by(on, &st.stater_key, st.t0))), None), Made2::Script(1, eb::GIVE_BACK)]).map(|_| ());
    }
    if let Some(y) = refused {
        return Err(format!("the mark {} of both sides behind is not applied ({y}): it is given back by anyone from DAA {}", en.path, first + ei::MARK_STANDS_DAA));
    }
    let ((ea, a, sa), (eb_, b, sb)) = (ra.ok_or("A's reserve")?, rb.ok_or("B's reserve")?);
    let (s, settle) = (script(w, &lib, eb::apply_of(on), node)?, script(w, &lib, "KpfResSettleBilateral", node)?);
    let c = coin_of(w, pool)?;
    let (bt, mb) = eb::apply_mark_both(&lib, obj, on, tk, &live(&ea.l, a), &live(&eb_.l, b), &s, &settle, payer(w, &c)).map_err(e)?;
    let ma = &mb.ma;
    if ma.whole {
        println!("apply: the mark {} of both sides behind stood; applied: reserve {} pays {} KAS into reserve {}", en.path, &to_hex(&ma.reserve.sid)[..16], fmt_kas(ma.moved.abs() as i128), &to_hex(&mb.settled.sid)[..16]);
    } else {
        println!("apply: the mark {} of both sides behind stood; given back: {}", en.path, ma.why.unwrap_or("the paying reserve does not pay it"));
    }
    let seed = |sid: &[u8; 32]| if a.sid == *sid { sa } else { sb };
    send(w, node, "statement apply (a mark of both sides behind)", bt, None, &lib, &[Made2::Obj(0, either(EitherObj::Position(ma.position.clone())), None), Made2::Obj(2, either(EitherObj::Reserve { r: ma.reserve, seed: seed(&ma.reserve.sid) }), None), Made2::Obj(4, either(EitherObj::Reserve { r: mb.settled, seed: seed(&mb.settled.sid) }), None), Made2::Script(1, "KpfBiApplyWithdrawBehind"), Made2::Script(3, "KpfResSettleBilateral")]).map(|_| ())
}

/// Whether a statement of this form is a mark (kind 2), or a step (kind 3, its first entry flag 3;
/// docs/DESIGN-LAYOUT-W3.md 2): applied by KpfBiApplyWithdrawBehind, or given back.
fn marks(st: &Statement) -> bool {
    st.kind == kpf_protocol::bilateral::KIND_POSITION_WITHDRAW || st.outs.is_mark()
}

/// When the loop applies the statement `st` that stood, its object landed at `landed`, from the first time it may: its
/// own at once, another's at a time of the loop's own drawing within a dispute period after (review IR3-7). That first
/// time is a dispute period after its landing; of a mark, the first time it could be applied (`either::mark_first`),
/// which is its landing where it stands again late: P_PRICE lets a price point be answered up to 1,800 DAA after its
/// dispute, and a mark that stood again so late is given back by anyone one grid step after its landing, so its
/// stater's loop applies it then, not a period later (docs/DESIGN-MARK-LIVE.md, "As built, merged with P_PRICE").
fn apply_from(salt: &[u8; 32], st: &Statement, landed: i64, ours: bool) -> i64 {
    let first = if marks(st) { ei::mark_first(st, landed) } else { landed + st.dispute_period };
    first + if ours { 0 } else { apply_delay(salt, st) }
}

/// The reserve of the folder whose id is `sid`, with its seed.
pub(super) fn reserve_in<'a>(all: &'a [Entry], sid: &[u8; 32]) -> Option<(&'a Entry, Reserve, [u8; 32])> {
    all.iter().find_map(|en| match &en.l.obj {
        BilateralObj::Either(EitherObj::Reserve { r, seed }) if r.sid == *sid => Some((en, *r, *seed)),
        _ => None,
    })
}

/// Whether a taker says that the order of the hash `aim` is not taken for what is left of its budget, `left`, or for its
/// reserve, whose output is at `at` (live run 54, its first finding: an ALARM every round of an order nothing failed
/// on): the first time in the loop's process, and again only where one of the three changed since it was said.
pub(super) fn told_once(w: &Watch, aim: &str, at: &TransactionOutpoint, left: i64) -> bool {
    let told = format!("{}:{}:{left}", at.transaction_id, at.index);
    let mut m = w.rt.takes_told.borrow_mut();
    if m.get(aim) == Some(&told) {
        return false;
    }
    m.insert(aim.to_string(), told);
    true
}

/// The loop's duties on the objects of this form in the folder (`all`), after a bilateral position's (3.2).
#[allow(clippy::too_many_arguments)]
pub(super) fn duties(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, all: &[Entry], now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>, wrong: &mut HashMap<String, (String, String)>) {
    let (watch, keep) = (w.jobs.contains(&"watch"), w.jobs.contains(&"keep"));
    let disputing: HashSet<TransactionOutpoint> = state.unwaited.iter().filter_map(crate::ocmds::Unwaited::from_json).filter_map(|u| u.on.map(|(_, o)| o)).collect();
    let mine_reserve = |sid: &[u8; 32]| reserve_in(all, sid).is_some_and(|(_, r, _)| w.me.contains(&r.owner));
    // (The reserves the watched positions and notes of this form name: their withdrawals are judged by the watched keys.)
    let mut sids: HashSet<[u8; 32]> = all.iter().filter(|en| match &en.l.obj {
        BilateralObj::Either(o) => o.position().is_some_and(|p| ours(w, &p.x)) || matches!(o, EitherObj::Note { n, .. } if w.me.contains(&n.key)),
        _ => false,
    }).flat_map(|en| named(&en.l.obj)).collect();
    // (The watched keys' own reserves too: a call of one is theirs to follow and to end.)
    sids.extend(all.iter().filter_map(|en| match &en.l.obj {
        BilateralObj::Either(EitherObj::Reserve { r, .. }) if w.me.contains(&r.owner) => Some(r.sid),
        _ => None,
    }));
    // (A position a side of which is behind a called reserve the watched keys are owed by or face: its statements are
    // theirs to judge too, a close at a price that favours one claimant being every other's loss. Review IR1-4: those
    // positions, their statements and their notes are watched and learnt (`CALLED`), not only judged where the folder
    // happens to hold them.)
    let called_named: HashSet<[u8; 32]> = sids.iter().filter(|s| reserve_in(all, s).is_some_and(|(_, r, _)| r.called != 0)).copied().collect();
    if !called_named.is_empty() && w.sync.borrow().is_none() {
        for s in &called_named {
            alarms.push(format!("the called reserve {}: its other positions are guarded only by a loop that reads the registry's folder (`--sync-dir`); this loop holds only those its folder holds (review IR1-4)", &to_hex(s)[..16]));
        }
    }
    let called_of = |p: &Either| [p.sid_a, p.sid_b].iter().any(|s| called_named.contains(s));
    // (Review IR1-2: a statement the loop's funder stated is the loop's own, a delegate's anyone's close among them.)
    let ours_stated = |st: &Statement| w.me.contains(&st.stater_key) || super::loop_key(w, &st.stater_key);
    let theirs = |on: &Either, st: &Statement| ours(w, &on.x) || ours_stated(st) || called_of(on);
    OWN.with(|o| {
        *o.borrow_mut() = all.iter().filter_map(|en| match &en.l.obj {
            BilateralObj::Either(EitherObj::Reserve { r, .. }) if w.me.contains(&r.owner) => Some(r.sid),
            _ => None,
        }).collect()
    });
    NAMED.with(|n| *n.borrow_mut() = sids);
    CALLED.with(|c| *c.borrow_mut() = called_named.clone());
    let salt = kpf_protocol::error::hex32(&state.salt).unwrap_or([0; 32]);
    // (Review IR3-2: the statements whose bonds are the largest first.)
    let mut order: Vec<&Entry> = all.iter().collect();
    order.sort_by_key(|en| std::cmp::Reverse(match &en.l.obj {
        BilateralObj::Either(EitherObj::Statement { st, .. }) => st.bond,
        _ => 0,
    }));
    for en in order {
        let BilateralObj::Either(o) = &en.l.obj else { continue };
        match o {
            EitherObj::Statement { on, st, said, note } if theirs(on, st) => {
                let Some(tk) = PosWithdraw::read(said) else { continue };
                let Some(landed) = en.l.f.daa else {
                    alarms.push(format!("a statement on your position with a side behind has no landing in its file ({}): give --node, or its DAA", en.path));
                    continue;
                };
                let key = to_hex(&st.hash());
                // ---- 5 (review IR1-3): a statement that landed beyond its max delay can never be disputed or applied:
                // it is voided (the stake lost, half to the funder, half burned; the position again), sent again each
                // round and said after `VOID_ROUNDS`.
                if keep && !st.in_time(landed) && st.max_delay < kpf_protocol::thin::LATE_AGAIN {
                    if let Err(x) = void_late(w, node, state, pool, en, on, st, landed, now, alarms) {
                        alarms.push(format!("the void of {} was not sent: {x}", en.path));
                        unfinished.push(format!("the void of {}", en.path));
                    }
                    continue;
                }
                // ---- 1, 3: the other side's wrong statement disputed.
                if watch && (!ours_stated(st) || crate::bwatch::guards_other(&w.me, w.funder, &on.x.a_key, &on.x.b_key, &st.stater_key)) && st.in_time(landed) && !disputing.contains(&en.l.f.op) {
                    match judged(w, on, st, &tk) {
                        Ok(Some((pt, why))) => {
                            println!("WRONG: {} by side {} of DAA {} on a position with a side behind: {why} (point {pt})", kind_word(st.kind), side_word(stater_of(st.kind, tk.side)), st.t0);
                            let judged = format!("{why} (point {pt})");
                            // (Decision 215: a statement that stands again is not disputed again, the job freeze holds
                            // it; decision 246: an answer right stops nothing else.)
                            let done = if let Some(why) = crate::bwatch::stands_again_said(st, pt, tk.rows.len()) {
                                println!("{}: {why}", en.path);
                                format!("not disputed: {why}")
                            } else if let Some(x) = over_bond_max(w, pt, st.bond) {
                                alarms.push(format!("not disputed: {x}: the lie takes from the reserve behind a side unless somebody disputes it by DAA {}", st.dispute_by(landed as i64)));
                                format!("not disputed: {x}")
                            } else if now >= st.dispute_by(landed as i64) || landed as i64 >= st.dispute_by(landed as i64) {
                                alarms.push(format!("not disputed: the last time to dispute it, DAA {}, is past", st.dispute_by(landed as i64)));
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
                        Ok(None) => {
                            // (Review IR15-4: the other side's mark, judged right, ends this side's ticket once applied.)
                            if st.kind == KIND_POSITION_WITHDRAW && ours(w, &on.x) && w.rt.marks_told.borrow_mut().insert(st.hash()) {
                                let mine: Vec<&str> = [SIDE_A, SIDE_B].into_iter().filter(|s| on.x.key_of(*s).is_some_and(|k| w.me.contains(&k))).map(side_word).collect();
                                println!("a mark by side {} of DAA {} on {}: once applied it moves the leg's entry{} and ends the exit ticket of side {} on this position and any offer or bid bound to its legs (docs/DESIGN-EXIT-ONE.md 2.2); a ticket is renewed by its side's own key (this loop's job exits renews it where it holds that key; a delegate never renews: review IR15-4)", side_word(stater_of(st.kind, tk.side)), st.t0, en.path, if on.x.fee_of(0).is_some() { " and its fee's clock" } else { "" }, mine.join(" and "));
                            }
                        }
                        // (Review IR26-1: a statement whose judging failed is never applied by the loop.)
                        Err(x) if x.failed => {
                            super::failed_kept(&x, &en.path, st, key.clone(), wrong, alarms);
                            if !state.wrong.iter().any(|(s, _)| *s == key) {
                                state.wrong.push((key.clone(), x.why.clone()));
                            }
                            if now + RETRY_DAA < st.last_dispute() {
                                retry.push((now + RETRY_DAA) as u64);
                            }
                        }
                        Err(x) => {
                            alarms.push(format!("{} on your position with a side behind ({}): {x}", kind_word(st.kind), en.path));
                            if now + RETRY_DAA < st.last_dispute() {
                                retry.push((now + RETRY_DAA) as u64);
                            }
                        }
                    }
                }
                // ---- 5: a statement that stood applied, never one judged wrong. The loop's own at once; another's at a
                // time of the loop's own drawing within a dispute period after (review IR3-7).
                if keep && now >= st.applies_from(landed as i64) {
                    let kept = state.wrong.iter().find(|(s, _)| *s == key).map(|(_, j)| (j.clone(), "judged so in an earlier round, and kept".to_string()));
                    if let Some((judged, done)) = wrong.get(&key).cloned().or(kept) {
                        alarms.push(format!("not applied: {} was judged WRONG: {judged}; {done}", en.path));
                        continue;
                    }
                    let at = apply_from(&salt, st, landed as i64, ours_stated(st));
                    if now < at {
                        retry.push(at as u64);
                        continue;
                    }
                    // (A mark, or a step: with the reserve behind, applied or given back; after its grid step given back by
                    // anyone.)
                    if marks(st) {
                        if let Err(x) = apply_mark(w, node, pool, all, en, on, st, &tk, landed, now, ours_stated(st)) {
                            alarms.push(format!("the mark {} was not applied or given back: {x}", en.path));
                            unfinished.push(format!("the application of {}", en.path));
                        }
                        continue;
                    }
                    let r = coin_of(w, pool).and_then(|c| {
                        let s = script(w, &en.l.lib, kpf_protocol::split::apply_part(&st.outs.bytes()), node)?;
                        let b = tb::bilateral_apply(&en.l.lib, &OLive { daa: landed, ..live(&en.l, *st) }, &s, payer(w, &c)).map_err(e)?;
                        println!("apply: {} stood its dispute period: its note of reserve {} written, to be applied to that reserve", en.path, &to_hex(&note.sid)[..16]);
                        send(w, node, "statement apply", b, None, &en.l.lib, &[Made2::Obj(0, either(EitherObj::Note { n: *note, legs: on.x.legs.clone(), fees: on.x.fees.clone() }), None), Made2::Script(1, "KpfStmtApply")]).map(|_| ())
                    });
                    if let Err(x) = r {
                        alarms.push(format!("{} was not applied: {x}", en.path));
                        unfinished.push(format!("the application of {}", en.path));
                    }
                }
            }
            EitherObj::Pointed { on, q, said, note } if theirs(on, &q.st) => {
                let Some(tk) = PosWithdraw::read(said) else { continue };
                let Some(landed) = en.l.f.daa else { continue };
                let st = &q.st;
                // ---- 5: a late dispute dismissed; a point nobody answered lapsed in the round it may be (decision 260
                // of docs/DESIGN-STAKE-CAP.md), neither while a transaction waiting at the node spends it (decision 256).
                let late = q.late(landed);
                if late || super::lapse_from(q, landed as i64) <= now {
                    if keep {
                        if let Some(who) = super::ladder::left_to(w, node, &en.l.f, Bound::Race) {
                            println!("{}: {} is spent by {who} waiting at the node: looked at again once it lands or leaves", if late { "dismiss" } else { "lapse" }, en.path);
                            continue;
                        }
                        let r = coin_of(w, pool).and_then(|c| {
                            let obj = OLive { daa: landed, ..live(&en.l, *q) };
                            if late {
                                let s = script(w, &en.l.lib, "KpfStmtDisputeDismiss", node)?;
                                let b = tb::bilateral_dismiss(&en.l.lib, &obj, &s, w.funder, payer(w, &c)).map_err(e)?;
                                println!("dismiss: the dispute of {} landed after the last time to dispute", en.path);
                                send(w, node, "statement dismiss", b, None, &en.l.lib, &[Made2::Obj(0, either(EitherObj::Statement { on: on.clone(), st: q.dismissed(), said: said.clone(), note: *note }), None), Made2::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
                            } else {
                                let s = script(w, &en.l.lib, "KpfStmtDisputeLapse", node)?;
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
                if !watch {
                    continue;
                }
                // (Live run 37: a statement on a side the loop also holds is answered as a counterparty's.)
                let mine = ours_stated(st) && !crate::bwatch::guards_other(&w.me, w.funder, &on.x.a_key, &on.x.b_key, &st.stater_key);
                // (Items 4 and 9: a dispute none of the loop's own keys or funder sent; another's statement the loop
                // judges right whole. A right point of a statement wrong elsewhere (a shield) is not answered right:
                // unanswered it lapses, and the position comes back.)
                let ours_disputed = w.me.contains(&q.disputer) || q.disputer == w.funder;
                let verdict = if mine { Ok(None) } else { judged(w, on, st, &tk) };
                let whole_right = matches!(verdict, Ok(None));
                let allow = |right: bool| if right { !ours_disputed && (mine || whole_right) } else { !mine };
                // (Decision 357: whoever disputed it and whichever point it named, a wrong statement is answered WRONG at
                // the point it is wrong at, but where the point disputed is itself answered WRONG below.)
                if let Ok(Some((pt, _))) = &verdict {
                    let named_wrong = match q.point {
                        0 => super::unpanicked(|| on.end_judged(st.kind, &tk, &st.stater_key, &st.outs, st.held)).ok() != Some(Some(true)),
                        p if p % 2 == 1 => coin_of(w, &mut pool.clone()).and_then(|c| row_answer_built(w, node, &en.l.lib, &live(&en.l, *q), on, &tk, p, &c)).is_ok_and(|(_, right, _)| !right),
                        p => {
                            let i = (p / 2) as usize;
                            on.x.legs.get(i.wrapping_sub(1)).zip(tk.rows.get(i.wrapping_sub(1))).is_some_and(|(leg, row)| super::committee_price(w, leg, st.t0).is_ok_and(|h| h.verdict(leg, row.a, on.x.t.g_bps, kpf_protocol::thin::stater_favours_up(&st.stater_key, &on.x.a_key, &on.x.b_key, leg)) == Some(false)))
                        }
                    };
                    if *pt != q.point && !named_wrong {
                        println!("a SHIELD: the point {} of a wrong statement is disputed ({}): its wrong point {pt} is answered WRONG within that dispute (Z7)", q.point, en.path);
                        if let Err(x) = shield(w, node, pool, en, on, q, note, &tk, *pt) {
                            alarms.push(format!("the shield of {} was not countered: {x}", en.path));
                            unfinished.push(format!("the shield of {}", en.path));
                            retry.extend(super::answer_retry(now, landed as i64 + kpf_protocol::thin::RIGHT_AGE));
                        }
                        continue;
                    }
                }
                let prices: Vec<_> = on.x.legs.iter().zip(&tk.rows).map(|(l, r)| (*l, r.a, kpf_protocol::thin::stater_favours_up(&st.stater_key, &on.x.a_key, &on.x.b_key, l))).collect();
                // ---- 2, 3, 4 on a price (E1, items 4, 5 and 9): answered with the committee's price note by the verdict
                // of its citation: WRONG where the statement is another's; RIGHT where the dispute is not the loop's
                // own and the statement is its funder's, or another's right whole (its own key holding it off).
                if q.point != 0 && q.point % 2 == 0 {
                    let i = (q.point / 2) as usize;
                    let (Some(leg), Some(row)) = (on.x.legs.get(i.wrapping_sub(1)), tk.rows.get(i.wrapping_sub(1))) else { continue };
                    let up = kpf_protocol::thin::stater_favours_up(&st.stater_key, &on.x.a_key, &on.x.b_key, leg);
                    // (Review IR13-11: the verdict the loop can prove, by a note of its folder or a window of the
                    // members' prices; none proves a price between the band's narrow and wide ends, which lapses.)
                    let held = super::committee_price(w, leg, st.t0).map(|h| h.verdict(leg, row.a, on.x.t.g_bps, up));
                    let answering = match &held {
                        Ok(Some(v)) => allow(*v),
                        Ok(None) => {
                            println!("the price of {} (point {}) is proved neither way by the committee's band (it lies between the narrow and the wide ends, review IR13-11): not answered; it lapses at DAA {}, both bonds back, its stater's time written", en.path, q.point, landed as i64 + q.lapse_age());
                            false
                        }
                        // (No committee's price held: said where the loop would answer it.)
                        Err(_) => (mine && !ours_disputed) || (!mine && matches!(&verdict, Ok(Some((p, _))) if *p == q.point)) || (!mine && !ours_disputed && whole_right && q.disputer == st.stater_key),
                    };
                    if answering {
                        if !mine && q.disputer == st.stater_key {
                            println!("the other side's own key disputes its price of {} (point {}): it holds the position off (item 9); answered by the committee's price note", en.path, q.point);
                        }
                        let want = |v: Option<bool>| super::Want { a: row.a, up, g_bps: on.x.t.g_bps, right: v.unwrap_or(false) };
                        match held.and_then(|v| price_answer(w, node, pool, en, on, q, note, &tk, q.point, &allow, want(v), &mut || super::right_due(&en.path, q, landed as i64, now, retry))) {
                            Ok(said) => println!("{said}"),
                            Err(x) => {
                                // (Told where no quorum's signatures are found, two rounds before the period ends at the
                                // least: every round from then.)
                                alarms.push(format!("the price of {} (point {}) is disputed and not answered: {x}. Unanswered by DAA {} it lapses, both bonds back", en.path, q.point, landed as i64 + q.lapse_age()));
                                // (Decision 248: paced to the answer's deadline; a member's post wakes a round at once.)
                                retry.extend(super::answer_retry(now, landed as i64 + q.lapse_age()));
                            }
                        }
                    }
                    continue;
                }
                // (Review IR26-1: a statement whose judging failed has no verdict: none of its ends or rows is answered.)
                if let Err(x) = &verdict {
                    if x.failed {
                        alarms.push(format!("a disputed statement on your position with a side behind ({}): {x}; its point {} is not answered by the loop, and lapses unanswered by DAA {}", en.path, q.point, landed as i64 + q.lapse_age()));
                        continue;
                    }
                }
                // ---- 2, 3, 4 on a row (review IR1-2 b): judged exactly, answered WRONG where wrong and not the loop's
                // own, RIGHT where the dispute is not the loop's own and the statement its funder's or right whole
                // (item 9).
                if q.point % 2 == 1 {
                    let built = coin_of(w, pool).and_then(|c| row_answer_built(w, node, &en.l.lib, &live(&en.l, *q), on, &tk, q.point, &c));
                    match built {
                        Ok((_, true, _)) if allow(true) && !super::right_due(&en.path, q, landed as i64, now, retry) => {
                            if mine {
                                super::notes_ready(w, node, pool, &en.l.lib, st.t0, &en.path, on.x.t.g_bps, &prices);
                            }
                        }
                        Ok((_, right, _)) if allow(right) => {
                            if let Err(x) = answer_row(w, node, pool, &en.l.lib, live(&en.l, *q), on, note, &tk, q.point, false) {
                                alarms.push(format!("the answer of {} was not sent: {x}", en.path));
                                unfinished.push(format!("the answer of {}", en.path));
                            }
                        }
                        Ok(_) => {}
                        Err(x) if mine => alarms.push(format!("a row of your statement on a position with a side behind is disputed ({}) and its answer is not built: {x}; answer it by DAA {} (`statement answer --at {}`), or it lapses", en.path, landed as i64 + q.lapse_age(), q.point)),
                        Err(_) => {}
                    }
                    continue;
                }
                // ---- 2, 3, 4: the end answered: the other side's wrong end (half its bond), the loop's own right one
                // (review IR1-2 a: its funder's statements too), and (item 9) the other side's right end, its statement
                // right whole, that a key not the loop's disputes (its own key holding the position off).
                // (Review IR24-1: a dispute of an end answered by neither verdict, its numbers past 64 bits, is answered
                // WRONG at the statement's wrong row, which the row answers take on a dispute of any point; where no row is
                // wrong it is not answered, and lapses.)
                if !mine && super::unpanicked(|| on.end_judged(st.kind, &tk, &st.stater_key, &st.outs, st.held).is_none()).unwrap_or(false) {
                    match &verdict {
                        Ok(Some((pt, _))) if pt % 2 == 1 => {
                            println!("the end of {} is disputed and is answered by neither verdict (its numbers pass 64 bits): answered WRONG at its row {} (point {pt})", en.path, (pt + 1) / 2);
                            if let Err(x) = answer_row(w, node, pool, &en.l.lib, live(&en.l, *q), on, note, &tk, *pt, false) {
                                alarms.push(format!("the answer of {} at its row {} was not sent: {x}", en.path, (pt + 1) / 2));
                                unfinished.push(format!("the answer of {}", en.path));
                            }
                        }
                        _ => println!("the end of {} is disputed and is answered by neither verdict, and no row of it is wrong at its own prices: not answered; it lapses at DAA {}, both bonds back, the position again", en.path, landed as i64 + q.lapse_age()),
                    }
                    continue;
                }
                let Ok(right) = super::unpanicked(|| on.end_right(st.kind, &tk, &st.stater_key, &st.outs, st.held)) else { continue };
                if right && allow(right) && !super::right_due(&en.path, q, landed as i64, now, retry) {
                    if mine {
                        super::notes_ready(w, node, pool, &en.l.lib, st.t0, &en.path, on.x.t.g_bps, &prices);
                    }
                    continue;
                }
                if allow(right) {
                    if right && !mine {
                        println!("a right end of the other side's is disputed by {} ({}): answered RIGHT (item 9)", if q.disputer == st.stater_key { "its own key, which holds the position off" } else { "another key" }, en.path);
                    }
                    if let Err(x) = answer(w, node, pool, &en.l.lib, live(&en.l, *q), on, note, &tk, false) {
                        alarms.push(format!("the answer of {} was not sent: {x}", en.path));
                        unfinished.push(format!("the answer of {}", en.path));
                    }
                }
            }
            // ---- 5: a note that pays a watched key, or one into a reserve of theirs, applied to its reserve; and
            // (review IR1-6) a note of legs into a called reserve the watched keys are owed by or face.
            EitherObj::Note { n, legs, fees } if keep && (w.me.contains(&n.key) || mine_reserve(&n.sid) || (!n.is_claim() && called_named.contains(&n.sid))) => {
                let Some((ren, rs, seed)) = reserve_in(all, &n.sid) else {
                    alarms.push(format!("the note {} is of the reserve {}, whose file the folder does not hold: it is applied once the reserve is learnt (`--sync-dir`) or its file given", en.path, &to_hex(&n.sid)[..16]));
                    continue;
                };
                let value = en.l.f.amount as i64;
                let ap = match ei::apply_fees(&rs, n, legs, fees, value) {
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
                let r = coin_of(w, pool).and_then(|c| {
                    let part = crate::bilateral_cmds::part_run(&ren.l.lib, eb::payer_of_fees(legs.len(), fees), |s| eb::apply_behind_fees_as(&ren.l.lib, &live(&ren.l, rs), &live(&en.l, *n), legs, fees, &ap, s, payer(w, &c)))?;
                    let s = script(w, &ren.l.lib, part, node)?;
                    let b = eb::apply_behind_fees_as(&ren.l.lib, &live(&ren.l, rs), &live(&en.l, *n), legs, fees, &ap, &s, payer(w, &c)).map_err(e)?;
                    println!("apply-note: {} to the reserve {}: it pays {} KAS{}", en.path, &to_hex(&n.sid)[..16], fmt_kas(ap.paid as i128), ap.claim.map(|(c, _)| format!("; the rest, {} KAS, a claim to the key", fmt_kas(c.asked as i128))).unwrap_or_default());
                    let sg_tx_at = |b: &kpf_protocol::oracle_build::OBuilt, h: &[u8; 32]| b.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&ren.l.lib, h));
                    let mut made = vec![Made2::Obj(sg_tx_at(&b, &ap.reserve.hash()).unwrap_or(0), either(EitherObj::Reserve { r: ap.reserve, seed }), None)];
                    if let Some((pn, _)) = ap.payee_note {
                        if let Some(i) = sg_tx_at(&b, &pn.hash()) {
                            made.push(Made2::Obj(i, either(EitherObj::Note { n: pn, legs: legs.clone(), fees: fees.clone() }), None));
                        }
                    }
                    if let Some((cl, _)) = ap.claim {
                        if let Some(i) = sg_tx_at(&b, &cl.hash()) {
                            made.push(Made2::Obj(i, either(EitherObj::Note { n: cl, legs: vec![], fees: vec![] }), None));
                        }
                    }
                    made.push(Made2::Script(1, eb::payer_of_fees(legs.len(), fees)));
                    send(w, node, "reserve apply-note", b, None, &ren.l.lib, &made).map(|_| ())
                });
                if let Err(x) = r {
                    // (Live run 39: a note applied before the loop's reading of the chain began is refused as spent
                    // each round. Where the node no longer lists it, it is put away, not tried again.)
                    let gone = (x.contains("orphan") || x.contains("is not at the node"))
                        && crate::files::read_json(&en.path).ok().and_then(|v| v.get("address")?.as_str().map(String::from)).and_then(|a| node.as_mut()?.utxos(&[a]).ok()).is_some_and(|us| !us.iter().any(|u| u.op == en.l.f.op));
                    if gone {
                        println!("the note {} is spent (the node lists it no more; its spender was not read): put away in spent/", en.path);
                        if let Some(name) = Path::new(&en.path).file_name() {
                            let _ = std::fs::rename(&en.path, w.dir.join("spent").join(name));
                        }
                        continue;
                    }
                    alarms.push(format!("the note {} was not applied: {x}", en.path));
                    unfinished.push(format!("the note {}", en.path));
                }
            }
            EitherObj::Position(p) if ours(w, &p.x) => {
                if w.jobs.contains(&"liquidate") {
                    if let Err(x) = liquidate(w, en, p, now) {
                        alarms.push(format!("the liquidation of {} was not sent: {x}", en.path));
                    }
                }
                if w.jobs.contains(&"settle") {
                    if let Err(x) = settle(w, en, p, all, now) {
                        alarms.push(format!("the holding fee of {} is not settled: {x}", en.path));
                    }
                }
            }
            _ => {}
        }
    }
    call_duties(w, node, pool, all, now, alarms, unfinished);
}

/// Review IR1-3: a statement of this form on a position the loop holds that landed beyond its max delay, voided
/// (`KpfStmtVoid`, the position's 282 bytes shown): nobody disputes or applies it, and while it stands the position is
/// frozen (a called reserve's row keeps its leg, and no claim of it is paid). Late before its stater may state again, the
/// funder has 0.1 KAS, a quarter of the rest of the position's bond goes to the other side's margin where it is in the
/// position (burned otherwise) and the stater has the rest; later, the stake is lost, half to the funder and half
/// burned; the position again. Sent again each round; said after `VOID_ROUNDS` rounds.
#[allow(clippy::too_many_arguments)]
fn void_late(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, en: &Entry, on: &Either, st: &Statement, landed: u64, now: i64, alarms: &mut Vec<String>) -> R<()> {
    let h = to_hex(&st.hash());
    match state.voided.iter_mut().find(|(x, _, _)| *x == h) {
        Some(v) => {
            v.2 += 1;
            if v.2 >= VOID_ROUNDS {
                alarms.push(format!("the void of {} was first sent at DAA {} and has not landed in {} rounds: the late statement holds the position; the loop sends it again each round", en.path, v.1, v.2));
            }
        }
        None => state.voided.push((h, now, 0)),
    }
    let coin = coin_of(w, pool)?;
    let s = script(w, &en.l.lib, "KpfStmtVoid", node)?;
    let b = kpf_protocol::thin_build::stated_void_shown(&en.l.lib, &OLive { daa: landed, ..live(&en.l, *st) }, &shown_of(on), &s, w.funder, payer(w, &coin)).map_err(e)?;
    println!("void: {} landed at DAA {landed}, beyond its max delay (its time {} and {} DAA): nobody disputes or applies it; {}; the position again", en.path, st.t0, st.max_delay, crate::reserve_cmds::void_told(st, landed, &shown_of(on)));
    // (Where the loop's own key stated it a void races nothing a late landing loses: at the relay floor (T35-1). Another's
    // holds the position: its void pays the node's estimate, to land soon (review T36-2).)
    let bound = (!w.me.contains(&st.stater_key) && !super::loop_key(w, &st.stater_key)).then_some(Bound::Before(now + VOID_SOON));
    send(w, node, "statement void", b, bound, &en.l.lib, &[Made2::Obj(0, either(EitherObj::Position(on.voided(st, landed))), None), Made2::Script(1, "KpfStmtVoid")]).map(|_| ())
}

/// What `KpfStmtVoid` is shown of a position of this form: the push of its fixed part's hash and its 249 bytes, 282 in
/// all, whose hash is its state.
pub(crate) fn shown_of(on: &Either) -> Vec<u8> {
    on.shown()
}

/// E1, the loop's price writer: a disputed price (the point 2i) of a statement of this form answered with the
/// committee's price note of the leg's market at the statement's time. The note is a file of the loop's folder (`price
/// note`, as `price write` writes it); where none is, the loop writes it from the members' signed prices of
/// `--signed-prices DIR` (what `member run` writes: `price-T0-KEY.json`), attested on `--epoch-table FILE` of the
/// leg's committee, where they reach a quorum (`super::cited_for`, shared with the form of both margins). The answer
/// cites the note once its transaction is in a block (the citation reads the chain block that accepted it: with
/// `--node`), RIGHT or WRONG by the citation's own spread, and is sent only where `allow` takes that verdict, and RIGHT
/// where `due` says it may land. `at`: the point disputed, or another price that is wrong. `Err`: why it is not answered
/// this round.
#[allow(clippy::too_many_arguments)]
fn price_answer(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, en: &Entry, on: &Either, q: &Pointed, note: &EitherNote, tk: &PosWithdraw, at: i64, allow: &dyn Fn(bool) -> bool, want: super::Want, due: &mut dyn FnMut() -> bool) -> R<String> {
    let st = q.st;
    let i = (at / 2) as usize;
    let leg = *on.x.legs.get(i.wrapping_sub(1)).ok_or("the point is no leg's price")?;
    let lib = en.l.lib;
    let (copy, cited) = match super::cited_for(w, node, pool, &lib, &leg, st.t0, &en.path, want)? {
        Ok(c) => c,
        Err(said) => return Ok(said),
    };
    let name = eb::price_twin_of(on, i - 1);
    let s = script(w, &lib, name, node)?;
    let coin = coin_of(w, pool)?;
    let (b, right) = eb::answer_price_behind_at(&lib, &live(&en.l, *q), on, tk, &s, (&copy, &cited), at, w.funder, payer(w, &coin), None).map_err(e)?;
    if !allow(right) {
        return Err(format!("the committee's price note answers it {}, which is not the loop's to send", if right { "RIGHT" } else { "WRONG" }));
    }
    if right && !due() {
        return Ok(format!("the committee's price note of DAA {} proves the price of {} RIGHT", st.t0, en.path));
    }
    let made = if right { EitherObj::Statement { on: on.clone(), st: q.stood(), said: tk.said(), note: *note } } else { EitherObj::Position(on.clone()) };
    send(w, node, "statement answer", b, Some(crate::fees::answer_bound(q, en.l.f.daa.unwrap_or(0) as i64, right, at)), &lib, &[Made2::Obj(0, either(made), None), Made2::Script(1, name), Made2::Script(2, "KpfPriceCite")])?;
    Ok(format!("answer: the price of {} (point {}) by the committee's price note of DAA {}: {}", en.path, at, st.t0, if right { "RIGHT: the statement stands again" } else { "WRONG: the position again; half the stater's bond to the funder" }))
}

/// Duty 2 (Z7, as `super::shield`): a point of a wrong statement of this form disputed that is not the one it is wrong
/// at: its wrong point `pt` (the end, a row, or a price by the committee's price note) answered WRONG within that dispute.
#[allow(clippy::too_many_arguments)]
fn shield(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, en: &Entry, on: &Either, q: &Pointed, note: &EitherNote, tk: &PosWithdraw, pt: i64) -> R<()> {
    let (lib, obj) = (en.l.lib, live(&en.l, *q));
    if pt > 0 && pt % 2 == 0 {
        let i = (pt / 2) as usize;
        let (Some(leg), Some(row)) = (on.x.legs.get(i - 1), tk.rows.get(i - 1)) else { return Err(format!("the wrong point {pt} is no leg's price")) };
        let up = kpf_protocol::thin::stater_favours_up(&q.st.stater_key, &on.x.a_key, &on.x.b_key, leg);
        let want = super::Want { a: row.a, up, g_bps: on.x.t.g_bps, right: false };
        let said = price_answer(w, node, pool, en, on, q, note, tk, pt, &|right| !right, want, &mut || false)?;
        println!("{said}");
        return Ok(());
    }
    let coin = coin_of(w, pool)?;
    let (b, right, name) = if pt == 0 { end_answer_built(w, node, &lib, &obj, on, tk, &coin)? } else { row_answer_built(w, node, &lib, &obj, on, tk, pt, &coin)? };
    if right {
        return Err(format!("the point {pt} is not wrong after all"));
    }
    println!("answer: the wrong point {pt} of the statement is WRONG: the position again; half the stater's bond to the funder");
    send(w, node, "statement answer", b, Some(crate::fees::answer_bound(q, obj.daa as i64, right, pt)), &lib, &[Made2::Obj(0, either(EitherObj::Position(on.clone())), None), Made2::Script(1, name)]).map(|_| ())
}

// ---------------------------------------------------------------- a called reserve: the loop

/// The loop's duties on a called reserve of this form (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The call, written again",
/// 5). No price is said for a whole reserve: a reserve is called by the note it cannot pay, which the loop applies as
/// any note. Then, for a called reserve the watched keys own, face or are owed by: each of its positions the folder
/// holds is closed, one a round a reserve (by the side's own close where a watched key is the side behind it, else by
/// anyone's close of that side, the funder stating it), at the grid time of the newest reading of its first leg's market
/// and a reading of that time for each other leg; once no row has a unit, each claim of a watched key or reserve is paid
/// its share, or swept where its part is below a note's least and nothing is owed to the reserve (a claim to a
/// reserve also once the reserve and it are thirty days old, review IR1-5); a reserve the watched keys own is brought
/// back where it holds what its claims ask and no share was paid.
#[allow(clippy::too_many_arguments)]
pub(super) fn call_duties(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, all: &[Entry], now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>) {
    if !w.jobs.contains(&"keep") {
        return;
    }
    let mine = |sid: &[u8; 32]| reserve_in(all, sid).is_some_and(|(_, r, _)| w.me.contains(&r.owner));
    let faced = |sid: &[u8; 32]| mine(sid) || NAMED.with(|n| n.borrow().contains(sid));
    let called = |sid: &[u8; 32]| reserve_in(all, sid).is_some_and(|(_, r, _)| r.called != 0);
    let mut paying: HashSet<[u8; 32]> = HashSet::new();
    let mut closing: HashSet<[u8; 32]> = HashSet::new();
    for en in all {
        let BilateralObj::Either(o) = &en.l.obj else { continue };
        let r = match o {
            EitherObj::Reserve { r, seed } if r.called != 0 && w.me.contains(&r.owner) && now > ei::back_from(r) && en.l.f.daa.is_some_and(|d| ei::back_next(r, d as i64).is_ok()) => coin_of(w, pool).and_then(|coin| {
                let s = script(w, &en.l.lib, "KpfResWithdrawUncall", node)?;
                let (b, next) = eb::back_behind(&en.l.lib, &live(&en.l, *r), &s, payer(w, &coin)).map_err(e)?;
                if r.called == ei::CALLED {
                    println!("back: reserve {} holds what its claims are owed and its floors: its call's time is written, and every claim counts whole from DAA {}", &to_hex(&r.sid)[..16], ei::back_from(&next));
                } else {
                    println!("back: reserve {} holds what its claims are owed and its floors: every claim counts whole{}", &to_hex(&r.sid)[..16], if next.called == 0 { ", not called again" } else { "; a share was paid, so the call ends with the last of them paid" });
                }
                send(w, node, "reserve back", b, None, &en.l.lib, &[Made2::Obj(0, either(EitherObj::Reserve { r: next, seed: *seed }), None), Made2::Script(1, "KpfResWithdrawBilateral")]).map(|_| ())
            }),
            EitherObj::Position(p) => {
                let Some(side) = [SIDE_A, SIDE_B].into_iter().find(|s| p.behind(*s) && faced(&p.sid_of(*s)) && called(&p.sid_of(*s))) else { continue };
                if !closing.insert(p.sid_of(side)) {
                    continue;
                }
                close_side(w, en, p, side, all, now, "call").map(|_| ())
            }
            EitherObj::Note { n, legs, .. } if legs.is_empty() && n.key != ei::NONE && (w.me.contains(&n.key) || mine(&n.payee)) && !paying.contains(&n.sid) => {
                let Some((ren, rs, seed)) = reserve_in(all, &n.sid) else { continue };
                if rs.called == 0 {
                    continue;
                }
                // (The age of the reserve and the claim: the present less the later landing of the two. A claim to a reserve
                // whose part is below a note's least is swept at thirty days even where the reserve is still owed: IR1-5.)
                let landed = ren.l.f.daa.unwrap_or(now.max(0) as u64).max(en.l.f.daa.unwrap_or(now.max(0) as u64)) as i64;
                let age = (now - landed).max(0);
                // (Review IR4-1: by age only where the payee alone owes the reserve. Its own claim to this reserve, from the
                // folder, is shown at place 2 and held to the same thirty days: the age counts its landing too.)
                let counter = all.iter().find(|x| matches!(&x.l.obj, BilateralObj::Either(EitherObj::Note { n: d, legs, .. }) if legs.is_empty() && d.is_claim() && d.sid == n.payee && d.payee == n.sid));
                let landed_d = counter.and_then(|x| x.l.f.daa).map_or(landed, |d| landed.max(d as i64));
                let age_d = (now - landed_d).max(0);
                let dn = counter.and_then(|x| match &x.l.obj {
                    BilateralObj::Either(EitherObj::Note { n: d, .. }) => Some(*d),
                    _ => None,
                });
                let sp = match ei::share_paid_at(&rs, n, en.l.f.amount as i64, age, None).or_else(|x| match dn {
                    Some(d) => ei::share_paid_at(&rs, n, en.l.f.amount as i64, age_d, Some(&d)),
                    None => Err(x),
                }) {
                    Ok(sp) => sp,
                    Err(x) => {
                        if x.to_string().contains("still owed") || x.to_string().contains("owed by another") {
                            let when = if n.payee == ei::NONE {
                                format!("its key ends it now (`reserve apply-note --note {} --reserve FILE --end`)", en.path)
                            } else if dn.is_some_and(|d| d.asked - d.side >= ei::owed_to(&rs)) {
                                format!("once the reserve, it and the payee's claim to the reserve are thirty days old (from DAA {})", landed_d + ei::STALE_DAA)
                            } else {
                                format!("never by age: a third reserve owes it (what claims owe it, {} KAS, is more than its payee's claim to it holds); it is paid as that reserve pays", fmt_kas(ei::owed_to(&rs) as i128))
                            };
                            alarms.push(format!("the claim {} on the called reserve {}: its part is below a note's least and the reserve is still owed; it is swept once that is paid, or {when}", en.path, &to_hex(&n.sid)[..16]));
                        }
                        continue;
                    }
                };
                let shown = if sp.counter.is_some() { counter } else { None };
                paying.insert(n.sid);
                coin_of(w, pool).and_then(|coin| {
                    let s = script(w, &ren.l.lib, "KpfResCallPayBilateral", node)?;
                    let d_live = shown.zip(sp.counter).map(|(x, d)| live(&x.l, d));
                    let b = eb::call_pay_behind_shown(&ren.l.lib, &live(&ren.l, rs), &live(&en.l, *n), &s, &sp, d_live.as_ref(), payer(w, &coin)).map_err(e)?;
                    println!("call-pay: the claim {} is paid {} KAS, its share{}{}", en.path, fmt_kas(sp.paid as i128), if sp.again.is_none() && n.side + sp.paid != n.asked { "; below a note's least, swept, the rest written off" } else { "" }, if sp.reserve.called == 0 { "; the last claim: the call ended" } else { "" });
                    let at = |h: &[u8; 32]| b.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&ren.l.lib, h)).unwrap_or(0);
                    let mut made = vec![Made2::Obj(0, either(EitherObj::Reserve { r: sp.reserve, seed }), None), Made2::Script(1, "KpfResCallPayBilateral")];
                    for x in [sp.coins.map(|(c, _)| c), sp.again].into_iter().flatten() {
                        made.push(Made2::Obj(at(&x.hash()), either(EitherObj::Note { n: x, legs: vec![], fees: vec![] }), None));
                    }
                    send(w, node, "reserve call-pay", b, None, &ren.l.lib, &made).map(|_| ())
                })
            }
            _ => continue,
        };
        if let Err(x) = r {
            alarms.push(format!("{} was not sent: {x}", en.path));
            unfinished.push(format!("the call's duty on {}", en.path));
        }
    }
}

/// A position's side `side` closed at the newest grid time of its first leg's market (a reading of that time for each
/// leg): the side's own close where a watched key is that side's (a side in the position the loop took, review IR9-6),
/// else, where `side` is behind a called reserve, anyone's close of that side stated by the funder, the reserve shown
/// (`position close --reserve`). `why` begins what is said. `Ok(false)`: no reading of a grid time recent enough, or
/// of one after the side's time, yet.
fn close_side(w: &Watch, en: &Entry, p: &Either, side: i64, all: &[Entry], now: i64, why: &str) -> R<bool> {
    let Some((t0, prices)) = prices_at(w, p)? else { return Ok(false) };
    let own = p.x.key_of(side).is_some_and(|k| w.me.contains(&k) && w.keys.has(&k));
    // (E5: each price moved against its stater, which it favours: `shade`. Review IR4-2: anyone's close is judged for
    // its stater, the funder; a funder that is neither side's key is held to the committee's spread on both sides, so
    // it states the committee's own price where the folder holds its price note of that time, else its reading as it
    // is. Review IR13-11: the middle of the note's band, which is right against every price the note includes where any
    // price is.)
    let stater = if own { p.x.key_of(side).unwrap_or(w.funder) } else { w.funder };
    let mut at_note = 0;
    let prices: Vec<i64> = p.x.legs.iter().zip(&prices).map(|(l, x)| {
        let up = kpf_protocol::thin::stater_favours_up(&stater, &p.x.a_key, &p.x.b_key, l);
        if up.is_none() {
            if let Some((lo, hi)) = note_in(w, &en.l.lib, &l.market, t0).and_then(|f| crate::files::read_json(&f).ok()).and_then(|v| crate::ncmds::band_of(&v)) {
                at_note += 1;
                return (lo + (hi - lo) / 2).clamp(0, l.price_max);
            }
        }
        super::shade_up(*x, up, l, p.x.t.g_bps)
    }).collect();
    if !own && at_note < p.x.legs.len() && p.x.legs.iter().any(|l| kpf_protocol::thin::stater_favours_up(&stater, &p.x.a_key, &p.x.b_key, l).is_none()) {
        println!("call: anyone's close of {} is judged within the committee's spread on both sides (review IR4-2): stated at the reading where no committee's price note of DAA {t0} is in the folder, it loses its bond where the reading is further than that spread from the committee's price", en.path);
    }
    if now - t0 > p.x.t.late_daa || t0 < p.x.time_of(side).unwrap_or(0) {
        return Ok(false);
    }
    // (Review IR4-3: the bond it posts, said before it is stated and held to --bond-max: with E2 a close that asks
    // another's reserve stakes a fifth of its ask.)
    let held = en.l.f.amount as i64;
    // (Review IR4-5: a side's own close shows the reserve its note asks, where the folder holds it and it is not the
    // side's own, so that its bond counts no more of the ask than that reserve holds.)
    let kc = kpf_protocol::bilateral::KIND_POSITION_CLOSE;
    let shown = if own { p.end_note(kc, side, &prices, t0, held).ok().map(|n| n.side).filter(|ns| *ns != side && p.behind(*ns)).and_then(|ns| reserve_in(all, &p.sid_of(ns))) } else { None };
    let called = if own { None } else { Some(reserve_in(all, &p.sid_of(side)).ok_or("the called reserve's file")?) };
    let end = match (&shown, &called) {
        (Some((_, rs, _)), None) => p.ends_by_shown(kc, side, &prices, t0, held, rs),
        (None, None) => p.ends_by(kc, side, &prices, t0, held),
        (_, Some((_, r, _))) => p.closed_by_anyone(side, &prices, t0, held, w.funder, r),
    };
    let bond = end.map(|(st, _, _)| st.bond).map_err(|x| format!("its close at the reading is refused by the model: {x}"))?;
    if w.bond_said && bond > w.bond_max.get() {
        return Err(format!("not stated: the close's bond is {} KAS, above --bond-max {} KAS (E2: a fifth of what its note asks of a reserve not the stater's); close it by hand, or raise --bond-max", fmt_kas(bond as i128), fmt_kas(w.bond_max.get() as i128)));
    }
    let whose = if own { format!("its side {}", side_word(side)) } else { format!("side {} behind the called reserve {}", side_word(side), &to_hex(&p.sid_of(side))[..16]) };
    println!("{why}: {} has {whose}: closed {} at its prices of DAA {t0}, {}, its bond {} KAS", en.path, if own { "by that side's own key" } else { "by anyone's close, the funder stating it" }, if at_note == p.x.legs.len() { "the committee's price of its price note (review IR4-2)".to_string() } else { format!("moved {} basis points against its stater where it is a side's key (E5)", kpf_protocol::thin::spread_most(p.x.t.g_bps)) }, fmt_kas(bond as i128));
    let mut b = w.a.with_only(&["funder", "funding", "node", "network", "submit", "out-dir", "no-save", "key", "fee-rate", "fee-max"]);
    b.command = "position close".into();
    b.set("position", &en.path);
    b.set("side", if side == SIDE_A { "a" } else { "b" });
    b.set("prices", &prices.iter().map(|x| fmt_kas(*x as i128)).collect::<Vec<_>>().join(","));
    b.set("t0", &t0.to_string());
    if let Some((ren, _, _)) = called {
        b.set("reserve", &ren.path);
    } else if let Some((sen, _, _)) = shown {
        b.set("reserve", &sen.path);
    }
    if let Some(f) = super::script_file(w, p.named("KpfBiStateBehind")) {
        b.set("script", &f);
    }
    crate::either_cmds::route("position close", &b).unwrap_or_else(|| Err("not a position of this form".into())).map(|_| true)
}

/// A price a leg of `p` (`super::readings_at`).
fn prices_at(w: &Watch, p: &Either) -> R<Option<(i64, Vec<i64>)>> {
    super::readings_at(w, &p.x.legs, 0)
}


// ---------------------------------------------------------------- the reserves named, and a liquidation

thread_local! {
    /// The reserves this round's watched positions and notes of this form name: they are watched and learnt with them
    /// (`duties` sets it, `watched` reads it).
    static NAMED: std::cell::RefCell<HashSet<[u8; 32]>> = std::cell::RefCell::new(HashSet::new());
    /// Those of them that are called (review IR1-4): their other positions, statements and notes are watched and learnt
    /// too (`duties` sets it, `watched` reads it).
    static CALLED: std::cell::RefCell<HashSet<[u8; 32]>> = std::cell::RefCell::new(HashSet::new());
    /// The watched keys' own reserves: a note into one is watched (`duties` sets it, `watched` reads it).
    static OWN: std::cell::RefCell<HashSet<[u8; 32]>> = std::cell::RefCell::new(HashSet::new());
}

/// Duty 6's test, and items 6 and 14's (a disputed point lapsed at once where it is due): where the participant's own
/// loop liquidates the other side of `p`, in the position and holding `held`, at the newest grid reading of its markets
/// moved against the liquidator (E5), its own time passed: its side, the other, the reading's time, the first leg's
/// reading and the prices stated. `Ok(None)`: not due, or not this loop's; `Err`: a market with no reading of the time.
type Due = (i64, i64, i64, i64, Vec<i64>);
fn liquidation_due(w: &Watch, p: &Either, held: i64, now: i64) -> R<Option<Due>> {
    let Some(mine) = [SIDE_A, SIDE_B].into_iter().find(|s| p.x.key_of(*s).is_some_and(|k| w.me.contains(&k) && w.keys.has(&k))) else { return Ok(None) };
    let other = 3 - mine;
    if p.behind(other) {
        return Ok(None);
    }
    // (A price a leg, each its market's reading of the one grid time, never of another: review T42-8.)
    let Some((t0, prices)) = prices_at(w, p)? else { return Ok(None) };
    let price = prices[0];
    // (E5: each price moved against the liquidator, its stater: `shade`.)
    let prices: Vec<i64> = p.x.legs.iter().zip(&prices).map(|(l, x)| shade(*x, kpf_protocol::bilateral::KIND_POSITION_LIQUIDATE, other, l, p.x.t.g_bps)).collect();
    if now - t0 > p.x.t.late_daa || t0 < p.x.time_of(mine).unwrap_or(0) {
        return Ok(None);
    }
    // (A step where one restores, else the whole: docs/DESIGN-LAYOUT-W3.md 2.1; of several legs "STEP-LEGS", SL.1.)
    let due = if p.x.legs.len() == 1 { matches!(p.liq_or_step(other, prices[0], t0, held, None), Ok(Some(_))) } else { matches!(p.legs_liq_or_step(other, &prices, t0, held, None), Ok(Some(_))) };
    if !due {
        return Ok(None);
    }
    Ok(Some((mine, other, t0, price, prices)))
}

/// Duty 6 on a position of this form: the other side, in the position, liquidated where it stands below its
/// maintenance less the tolerance at the newest grid reading of its market (its whole gain counted), and the watched
/// side's own time passed (`position liquidate`, the watched side's key).
fn liquidate(w: &Watch, en: &Entry, p: &Either, now: i64) -> R<()> {
    // (The hold's "lie seen", decision 234 of docs/DESIGN-STAKE-CAP.md: no priced statement of the loop's own there.)
    if let Some(why) = super::hold::lie_seen(w, &p.x.legs, now) {
        println!("liquidate: {} is not stated: {why}", en.path);
        return Ok(());
    }
    let Some((mine, other, t0, price, prices)) = liquidation_due(w, p, en.l.f.amount as i64, now)? else { return Ok(()) };
    if p.x.bond_of(mine) > w.bond_max.get() {
        return Err(format!("its bond is {} KAS, above --bond-max", fmt_kas(p.x.bond_of(mine) as i128)));
    }
    println!("liquidate: side {} of {} stands below its maintenance less the tolerance at {} KAS, its whole gain counted (grid time {t0}; now {now})", side_word(other), en.path, fmt_kas(price as i128));
    let mut b = w.a.with_only(&["funder", "funding", "node", "network", "submit", "out-dir", "no-save", "key", "fee-rate", "fee-max"]);
    b.command = "position liquidate".into();
    b.set("position", &en.path);
    b.set("side", if other == SIDE_A { "a" } else { "b" });
    b.set("prices", &prices.iter().map(|x| fmt_kas(*x as i128)).collect::<Vec<_>>().join(","));
    b.set("t0", &t0.to_string());
    if let Some(f) = super::script_file(w, p.named("KpfBiStateBehind")) {
        b.set("script", &f);
    }
    crate::either_cmds::route("position liquidate", &b).unwrap_or_else(|| Err("not a position of this form".into()))
}

// ---------------------------------------------------------------- the merge and the net (docs/GOAL-COVERAGE.md, H5)

/// What a pass of `merge_net` found to send.
enum Join<'a> {
    Merge(&'a Entry, &'a Entry, By),
    Net(&'a Entry, usize, usize, By),
}

/// Duty 7 on the positions of this form with one side behind its reserve, as `bwatch::merge_net` of both margins: one
/// merge or net a round, the round's last act, on a coin of the round's own that no other send of it spends. The two
/// oldest positions with one counterparty and the same reserves are made one (`KpfBiMergeBehind`) by nobody's signature,
/// else by the watched side's key alone. What a merge must keep, or it is not made:
///
/// - the market-only mark: positions of several markets only where both carry the orders' mark (the script's rule);
/// - a position that can still be marked, parted and stepped, one leg a market and four at the most
///   (`Either::legs_markable`): two legs of one market and opposite directions are joined only where the net after it is
///   the loop's to make too (`net` named in --jobs), and two of one direction never (the script refuses them);
/// - every ticket of the loop's keys that it would not place again (`keeps`), and, across markets, a library that takes
///   one leg out by a stop (`lib_takes_out`);
/// - a side a note of the keys offers, a fee's flag (its merge asks both keys), `--bond-max` where it is said.
///
/// Two legs of one market in one position are set off (`KpfBiNetBehind`) only where `net` is named: a net here always
/// leaves the margin that stood behind the units that go, a surplus the side takes out itself (`position withdraw`), as
/// a net of the 183 form that leaves one is the key's to ask. Its note is applied by the loops of the two sides
/// (`reserve apply-note`). None with both sides behind: a position of several legs there takes no mark.
#[allow(clippy::too_many_arguments)]
pub(super) fn merge_net(w: &Watch, state: &mut State, all: &[Entry], pool: &[KeyUtxo], now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>) {
    // (One merge or net at a time, of either form: `bwatch::merge_net` cleared `state.merged` where its last landed.)
    if state.merged.is_some() {
        return;
    }
    let (merges, nets) = (w.jobs.contains(&"merge"), w.jobs.contains(&"net") && w.a.has("jobs"));
    let coins: Vec<KeyUtxo> = {
        let spent = w.rt.spent.borrow();
        let mut v: Vec<KeyUtxo> = vec![];
        for c in pool.iter().chain(w.rt.change.borrow().iter()) {
            if !spent.contains(&c.outpoint) && !v.iter().any(|x| x.outpoint == c.outpoint) {
                v.push(c.clone());
            }
        }
        v
    };
    let offers: Vec<BilateralOffer> = all.iter().filter_map(|en| if let BilateralObj::Offer(o) = &en.l.obj { Some(*o) } else { None }).collect();
    let mut found: Vec<(&Entry, &Either)> = all
        .iter()
        .filter_map(|en| match &en.l.obj {
            BilateralObj::Either(EitherObj::Position(p)) if ours(w, &p.x) && p.nb() == 1 && !w.rt.spent.borrow().contains(&en.l.f.op) => Some((en, p)),
            _ => None,
        })
        .filter(|(_, p)| !offers.iter().any(|o| w.me.contains(&o.key) && crate::exit_cmds::note_of(o).is_none() && p.offer_of(o)))
        .collect();
    found.sort_by_key(|(en, _)| en.l.f.daa.unwrap_or(0));
    if found.is_empty() || coins.is_empty() {
        return;
    }
    let held = |en: &Entry| en.l.f.amount as i64;
    let landed = |en: &Entry| en.l.f.daa.unwrap_or(0) as i64;
    // (Who may sign: nobody, else a watched side's own key.)
    let bys = |p: &Either| -> Vec<By> {
        let mut v = vec![By::Nobody];
        if !w.delegate {
            if w.me.contains(&p.x.a_key) && w.keys.has(&p.x.a_key) {
                v.push(By::A);
            } else if w.me.contains(&p.x.b_key) && w.keys.has(&p.x.b_key) {
                v.push(By::B);
            }
        }
        v
    };
    // (The coin the act shows: the smallest of a KAS or more that landed late enough, as the 183 form's.)
    let coin = |ok: &dyn Fn(i64) -> bool| -> Option<KeyUtxo> {
        let mut late: Vec<&KeyUtxo> = coins.iter().filter(|c| ok(c.daa as i64)).collect();
        late.sort_by_key(|c| (c.amount < 100_000_000, c.amount));
        late.first().map(|c| (*c).clone())
    };
    let say_held = |line: String| {
        if w.rt.merge_held.borrow_mut().insert(line.clone()) {
            println!("{line}");
        }
    };
    let mut sent: Option<(Join, KeyUtxo)> = None;
    if nets {
        'net: for (en, p) in &found {
            for ia in 0..p.x.legs.len() {
                for ib in ia + 1..p.x.legs.len() {
                    if p.x.legs[ia].market != p.x.legs[ib].market || p.x.legs[ia].dir == p.x.legs[ib].dir || (w.delegate) {
                        continue;
                    }
                    for by in bys(p) {
                        let takes = |f: i64| if p.flagged() { p.netted_fee(held(en), ia, ib, p.x.net_fee_time(ia, ib, f), landed(en), f, by).is_ok() } else { p.netted(held(en), ia, ib, landed(en), f, by).is_ok() };
                        if let Some(c) = coin(&takes) {
                            sent = Some((Join::Net(en, ia, ib, by), c));
                            break 'net;
                        }
                    }
                }
            }
        }
    }
    if merges && sent.is_none() {
        'merge: for (i, (e1, p1)) in found.iter().enumerate() {
            for (e2, p2) in &found[i + 1..] {
                if e1.l.lib != e2.l.lib || e1.l.f.covenant_id != e2.l.f.covenant_id || p1.flagged() || p2.flagged() {
                    continue;
                }
                for by in bys(p1) {
                    let one = |f: i64| Either::merged(p1, held(e1), landed(e1), p2, held(e2), landed(e2), f, by).ok().map(|(one, _)| one);
                    let Some(m) = one(i64::MAX) else { continue };
                    // (What stays apart, and why: said once.)
                    let pair = format!("merge: {} and {} are left as they are", e1.path, e2.path);
                    let twice = (0..m.x.legs.len()).find_map(|a| (a + 1..m.x.legs.len()).find(|b| m.x.legs[a].market == m.x.legs[*b].market).map(|b| (a, b)));
                    match twice {
                        Some((a, b)) if nets => {
                            // (The net of them, once two max delays have passed: judged as if they had.)
                            let after = m.netted(held(e1) + held(e2), a, b, 0, i64::MAX, by).map(|t| t.0);
                            if !after.is_ok_and(|y| y.x.legs.len() == 1 || y.legs_markable()) {
                                say_held(format!("{pair}: their legs of one market do not set off into a position that is still marked"));
                                continue;
                            }
                        }
                        Some(_) => {
                            say_held(format!("{pair}: they hold two legs of one market, and a position facing a reserve is marked, parted and stepped with one leg a market. Name the job net (`--jobs ...,merge,net`), or merge and net by hand"));
                            continue;
                        }
                        None if !m.legs_markable() => {
                            say_held(format!("{pair}: one position of {} legs facing a reserve takes no mark, part or step (four markets at the most)", m.x.legs.len()));
                            continue;
                        }
                        None => {}
                    }
                    if p1.x.legs[0].market != p2.x.legs[0].market && !super::lib_takes_out(w, &e1.l.lib) {
                        say_held(format!("{pair}: the library holds no copy found that takes one market's leg out, so a stop would close the other market's legs too"));
                        continue;
                    }
                    if w.bond_said && m.x.bond_of(SIDE_A).max(m.x.bond_of(SIDE_B)) > w.bond_max.get() {
                        say_held(format!("{pair}: the bond of the one position would be above --bond-max"));
                        continue;
                    }
                    if let Some(why) = keeps(w, all, [p1, p2], &m) {
                        say_held(format!("{pair}: {why}"));
                        continue;
                    }
                    if let Some(c) = coin(&|f| one(f).is_some()) {
                        sent = Some((Join::Merge(e1, e2, by), c));
                        break 'merge;
                    }
                    say_held(format!("merge: {} and {} wait for a coin of the funder that landed after both (a position that carries a time asks one two max delays after it; the funder's next send writes one)", e1.path, e2.path));
                }
            }
        }
    }
    let Some((what, c)) = sent else { return };
    let mut b = w.a.with_only(&["funder", "funding", "node", "network", "submit", "out-dir", "no-save", "key", "fee-rate", "fee-max"]);
    let (cmd, by, took) = match &what {
        Join::Merge(e1, e2, by) => {
            println!("merge: {} and {} (one counterparty, the same reserve, {})", e1.path, e2.path, by.word());
            b.set("position", &e1.path);
            b.set("with", &e2.path);
            if let Some(f) = super::script_file(w, "KpfBiMergeBehind") {
                b.set("script", &f);
            }
            ("position merge", *by, vec![e1.l.f.op, e2.l.f.op])
        }
        Join::Net(en, ia, ib, by) => {
            println!("net: the legs {ia} and {ib} of {} ({})", en.path, by.word());
            b.set("position", &en.path);
            b.set("legs", &format!("{ia},{ib}"));
            let fee = matches!(&en.l.obj, BilateralObj::Either(EitherObj::Position(p)) if p.flagged());
            if let Some(f) = super::script_file(w, if fee { "KpfBiNetHoldingFeeBehind" } else { "KpfBiNetBehind" }) {
                b.set("script", &f);
            }
            ("leg net", *by, vec![en.l.f.op])
        }
    };
    if by != By::Nobody {
        b.set("alone", "");
    }
    b.command = cmd.into();
    println!("{}: on the funder's coin {}:{} ({} KAS)", if cmd == "leg net" { "net" } else { "merge" }, c.outpoint.transaction_id, c.outpoint.index, fmt_kas(c.amount as i128));
    crate::ocmds::ledger_next(c);
    match crate::either_cmds::route(cmd, &b).unwrap_or_else(|| Err("not a position of this form".into())) {
        Ok(()) => {
            state.merged = Some((took, now));
            if let Join::Net(en, ..) = &what {
                alarms.push(format!("the net on {} left the margin that stood behind the units set off in the position: take it out (`position withdraw`), and until then a false close of it stakes the least bond against the whole pot (review T32-5)", en.path));
            }
        }
        Err(x) if super::refused_input(&x) || x.contains("already") => unfinished.push(format!("the {cmd} waits for a coin, a position or a copy another send took ({x})")),
        Err(x) => alarms.push(format!("the {cmd} was not sent: {x}")),
    }
}

/// A ticket of the loop's keys live on either position of a merge and not on what it makes (`one`), which the job exits
/// would not place again: why the merge is not made (`bwatch::merge_keeps`, of this form).
fn keeps(w: &Watch, all: &[Entry], two: [&Either; 2], one: &Either) -> Option<String> {
    use crate::exit_cmds as xc;
    let levels = xc::levels_read(&w.dir);
    all.iter().find_map(|en| {
        let BilateralObj::Offer(o) = &en.l.obj else { return None };
        let n = xc::note_of(o).filter(|n| w.me.contains(&n.key))?;
        let (p, on) = two.iter().find_map(|p| n.on_249(p).map(|on| (*p, on)))?;
        if n.on_249(one).is_some() {
            return None;
        }
        let leg = p.x.legs.get((on.k as usize).wrapping_sub(1))?;
        let long = xc::side_long_in(&p.x, n.side, on.k);
        let why = if !w.jobs.contains(&"exits") {
            "the job exits is off"
        } else if on.after > 0 {
            "it carries a time, which the loop never writes"
        } else if !levels.iter().any(|l| l.market == leg.market && Some(l.long) == long) {
            "no levels of its market and direction are kept in the folder"
        } else {
            return None;
        };
        Some(format!("your ticket {} on leg {} ({why}) is one the loop would not place again, and the merge would end it, so its leg would have no stop", en.path, on.k))
    })
}

// ---------------------------------------------------------------- the settle of a fee a reserve pays (step 2)

/// By when to close where the settle that `s` reads at the price `x` cannot be made (review IR15-2, correction 3).
fn close_by(s: &ei::SettleAt, x: i64) -> String {
    let floor = format!("the leg's floor in the reserve ({} KAS: what a close is paid at once, called or not; beyond it a close is paid only where the reserve passes the test of its own move, the rest a claim)", fmt_kas(s.floor as i128));
    if s.gain > s.floor {
        format!("at {} KAS its gain, {} KAS with the fee, is past {floor}: close (`position close`) before it grows", fmt_kas(x as i128), fmt_kas(s.gain as i128))
    } else if s.passes_at >= s.capped_at {
        format!("the fee's clock reaches the 1,000 days a statement counts at DAA {}: a close after then is not paid the fee beyond them; close (`position close`) or mark it by hand before then", s.capped_at)
    } else {
        format!("at {} KAS its gain, {} KAS with the fee, passes {floor} at DAA {}: close (`position close`) before then", fmt_kas(x as i128), fmt_kas(s.gain as i128), s.passes_at)
    }
}

/// Job settle on a watched position of this form (step 2, docs/DESIGN-MARK-LIVE.md 3.8, as corrected after review IR15):
/// where a watched key holds the side in the position and the reserve behind the other side pays the leg's holding fee,
/// that side marks it, settling only (`position withdraw --amount 0`), at the newest grid reading of its market moved
/// against it by the spread a stater is held to (E5), from its own time on, where something is at risk
/// (`Either::settle_at`): its gain, the fee among it, within five days of the fee of the leg's floor or past it (a close
/// is paid up to that floor at once, called or not), or the fee's clock within five days of the 1,000 a statement
/// counts. Nothing at risk, nothing is stated or said. It never takes margin out to reach the least a settle-only mark
/// takes (IR15-2); its bond is held to `--bond-max` as the loop's close and liquidation are (IR15-3); its lines tell that
/// the mark, applied, ends both sides' exit tickets (IR15-4). Where it cannot be made, an alarm says by when to close.
fn settle(w: &Watch, en: &Entry, p: &Either, all: &[Entry], now: i64) -> R<()> {
    let Some(l) = p.x.legs.first().copied() else { return Ok(()) };
    // (Both sides behind, step 3: the side paid the fee marks it from the reserve of the side that pays it.)
    let both = p.mark_both();
    let Some((pin, back)) = (match p.mark_sides() {
        Some(pq) => Some(pq),
        None if both => p.x.fee_of(0).map(|f| if f.a_pays(&l) { (SIDE_B, SIDE_A) } else { (SIDE_A, SIDE_B) }),
        None => None,
    }) else { return Ok(()) };
    let Some(key) = p.x.key_of(pin).filter(|k| w.me.contains(k) && w.keys.has(k)) else { return Ok(()) };
    // (No reading of the time, or one older than the max delay: what is at risk is read at that reading's price, or at
    // the leg's entry where there is none, the fee counted to now; nothing is stated.)
    let reading = newest(w, &l.market).map(|(t0, x0, _)| (t0, x0));
    let fresh = reading.filter(|(t0, _)| now - t0 <= p.x.t.late_daa);
    let (t0, x) = match reading {
        Some((t0, x0)) => (if fresh.is_some() { t0 } else { now }, crate::bwatch::shade_up(x0, kpf_protocol::thin::stater_favours_up(&key, &p.x.a_key, &p.x.b_key, &l), &l, p.x.t.g_bps)),
        None => (now, l.entry),
    };
    let Some(s) = p.settle_at(x, t0) else { return Ok(()) };
    if s.due == ei::SettleDue::No {
        return Ok(());
    }
    let close_by = close_by(&s, x);
    match (fresh, reading) {
        (Some(_), _) => {}
        (None, Some((t, _))) => return Err(format!("the newest grid reading of its market is of DAA {t}, older than the max delay at DAA {now}; {close_by}")),
        (None, None) => return Err(format!("its market has no grid reading in the loop's feed (--feed-log MARKET=FILE); at the leg's entry {close_by}")),
    }
    if t0 < p.x.time_of(pin).unwrap_or(0) {
        return Ok(());
    }
    if s.due == ei::SettleDue::BelowLeast {
        return Err(format!("its gain is below the least a settle-only mark takes ({} KAS), and the loop takes no margin out to reach it (review IR15-2); {close_by}", fmt_kas(s.least as i128)));
    }
    let Some((ren, r, _)) = reserve_in(all, &p.sid_of(back)) else { return Err(format!("the reserve behind ({}) is not in the folder: the settle reads whether it pays; {close_by}", &to_hex(&p.sid_of(back))[..16])) };
    let f = p.x.fee_of(0).ok_or("a fee")?;
    let row = *p.x.trace_without_at(&[x], 0, t0).first().ok_or("a row")?;
    let ri = r.rows.iter().take(kpf_protocol::reserve::RESERVE_ROWS).position(|z| z.head() == kpf_protocol::reserve::RowHead::of(&l)).ok_or("the reserve has no row of the leg's market")?;
    if let Err(why) = ei::mark_test_fee(&r, back, &l, Some(&f), t0, ri, x, row.gain, &row.h) {
        return Err(format!("the reserve behind does not pay it now ({why}); {close_by}"));
    }
    // (Both behind: the side's own reserve takes it.)
    let own = if both {
        let Some((oen, o, _)) = reserve_in(all, &p.sid_of(pin)) else { return Err(format!("its own reserve ({}) is not in the folder: the settle reads whether it takes the mark; {close_by}", &to_hex(&p.sid_of(pin))[..16])) };
        let oi = o.rows.iter().take(kpf_protocol::reserve::RESERVE_ROWS).position(|z| z.head() == kpf_protocol::reserve::RowHead::of(&l)).ok_or("its own reserve has no row of the leg's market")?;
        if let Err(why) = ei::mark_settle_fee(&o, pin, &l, Some(&f), t0, oi, x) {
            return Err(format!("its own reserve does not take the mark now ({why}); {close_by}"));
        }
        Some(oen.path.clone())
    } else {
        None
    };
    // (Review IR15-3: the bond it posts, built first and held to --bond-max, as the loop's close and liquidation.)
    let held = en.l.f.amount as i64;
    let shown = p.mark_shows(pin, x, t0, held).is_some().then_some(&r);
    let (st, _, _) = p.marked_by(pin, 0, x, t0, held, shown).map_err(|y| format!("its mark at the reading is refused by the model: {y}; {close_by}"))?;
    if w.bond_said && st.bond > w.bond_max.get() {
        // (Both sides behind, a side marks by `position mark --side`; `position withdraw` is refused there: review IR17-3.)
        let by_hand = if both { format!("position mark --side {}", if pin == SIDE_A { "a" } else { "b" }) } else { "position withdraw --amount 0".to_string() };
        return Err(format!("not stated: the settle's bond is {} KAS, above --bond-max {} KAS (E2: a fifth of what its mark asks of the reserve behind); settle it by hand (`{by_hand}`), or raise --bond-max; {close_by}", fmt_kas(st.bond as i128), fmt_kas(w.bond_max.get() as i128)));
    }
    let why = if s.gain > s.floor {
        format!("past the leg's floor in the reserve ({} KAS)", fmt_kas(s.floor as i128))
    } else if s.gain + s.day * ei::SETTLE_SPARE_DAYS >= s.floor {
        format!("within {} days of the fee of the leg's floor in the reserve ({} KAS, what a close is paid at once)", ei::SETTLE_SPARE_DAYS, fmt_kas(s.floor as i128))
    } else {
        format!("of a fee whose clock reaches the 1,000 days a statement counts at DAA {}", s.capped_at)
    };
    println!("settle: the holding fee of {}'s leg, which the reserve {} behind side {} pays, counted from DAA {}: side {}'s gain at {} KAS (grid time {t0}), {} KAS with the fee, is {why}: side {} marks it there, settling only (the fee to then paid, the clock moved), its bond {} KAS", en.path, &to_hex(&r.sid)[..16], side_word(back), f.from, side_word(pin), fmt_kas(x as i128), fmt_kas(s.gain as i128), side_word(pin), fmt_kas(st.bond as i128));
    println!("settle: once applied, the mark moves the leg's entry and the fee's clock: it ends both sides' exit tickets on {} and any offer or bid bound to its legs (docs/DESIGN-EXIT-ONE.md 2.2); this loop's job exits renews your ticket with your key, and the other side renews its own with its key (a delegate never renews: review IR15-4). A statement of side {}'s own writes its time: until its renewed ticket stands and two lives of a statement have passed (t0 + 2,601 DAA, about 260 s), no stop of that side is executed (docs/DESIGN-LAYOUT-W3.md 4.1, review IR22-3)", en.path, side_word(pin));
    let mut b = w.a.with_only(&["funder", "funding", "node", "network", "submit", "out-dir", "no-save", "key", "fee-rate", "fee-max"]);
    b.command = if both { "position mark" } else { "position withdraw" }.into();
    b.set("position", &en.path);
    b.set("side", if pin == SIDE_A { "a" } else { "b" });
    if !both {
        b.set("amount", "0");
    }
    b.set("price", &fmt_kas(x as i128));
    b.set("t0", &t0.to_string());
    b.set("reserve", &ren.path);
    if let Some(o) = own {
        b.add("reserve", &o);
    }
    if let Some(s) = super::script_file(w, "KpfBiStateBehind") {
        b.set("script", &s);
    }
    if let Some(s) = super::script_file(w, "KpfResSettleBilateral").filter(|_| both) {
        b.set("settle-script", &s);
    }
    crate::either_cmds::route(if both { "position mark" } else { "position withdraw" }, &b).unwrap_or_else(|| Err("not a position of this form".into()))
}


// ---------------------------------------------------------------- the exposure rule's taker

/// The most the loop puts into its takes at once where `--take-budget` is not said: 100 KAS, counted over every crossing
/// order of the loop's that stands and every position the loop took and has not closed, each at what it asks (its
/// counter margin, the bond of the close that brings its gain in, what it brought into the reserve), and never from the
/// coins the watched positions' disputes may ask (review IR9-6; docs/RESEARCH-RESERVE-EXPOSURE.md, question 5: on by
/// default, within a budget the participant sets).
pub(super) const TAKE_BUDGET: i64 = 100 * 100_000_000;
/// How long the loop waits for its own match of a take to land before it sends it again: the reserve's quiet, 20 DAA
/// (review IR9-6: where another spend of the reserve landed first, every take may land 20 DAA after it).
pub(super) const TAKE_WAIT: i64 = ei::QUIET_DAA;
/// How long before the rest's end the loop places its crossing order: 100 DAA, ten seconds, so that it stands at the
/// reserve's limit seconds and not a minute (review IR9-4).
pub(super) const TAKE_LEAD: i64 = 100;
/// The oldest reading of its feed the loop takes as the market's present: 150 DAA, a grid interval and a half. A feed
/// that reads at each time of the grid always has one; an older one is of a feed that stopped (review IR9-5).
pub(super) const TAKE_STALE_DAA: i64 = 150;
/// The least gain the loop takes: its costs, about 0.06 KAS a round (docs/RESEARCH-RESERVE-EXPOSURE.md, section 7), with
/// room, beyond what it brings into the reserve.
pub(super) const TAKE_LEAST: i64 = 10_000_000;
/// How long a position the loop took is counted in its budget once its file has left the folder (its close stated and
/// applied, its bond back): 2,400 DAA.
const TOOK_KEPT: i64 = 2_400;
/// The days of a fee the loop counts in what a reserve's order is worth to its taker (review IR20-2): one. A fee the
/// taker pays is counted a day against the price's gain (the loop closes what it took at the next time of the grid, a
/// day at the most where that close waits); a fee the taker is paid is counted a day, and a position taken where it is
/// paid one is held that day before it is closed (`TAKE_HOLD_DAA`), so that the day counted is the day collected.
pub(super) const TAKE_FEE_DAYS: i64 = 1;
/// How long the loop holds a position it took of an order whose fee it is paid: a day, `TAKE_FEE_DAYS` (864,000 DAA at
/// ten a second). Closed at the next time of the grid after it.
pub(super) const TAKE_HOLD_DAA: i64 = 864_000 * TAKE_FEE_DAYS;
/// How many times one round builds a match again on other copies where the node refused it for a copy another
/// transaction spent (review IR10-1).
pub(super) const TAKE_TRIES: usize = 4;

/// What a unit of `o`, an order behind a reserve, is worth to whoever takes it, the market at `p` (review IR20-2): its
/// price and its fee together. Every match of it writes its own limit and its own number (it rests: a taker's order lands
/// after it; docs/DESIGN-ONE-BOOK.md, 3). `gain`: the price's, a unit (a reserve's buy above the market, its sell below
/// it; below nothing the other way); `fee`: what the reserve's side pays the taker a unit a day at that limit (below
/// nothing, what the taker pays it); `value`: the gain and `TAKE_FEE_DAYS` of the fee. `None` where no match writes the
/// order's fee at its limit (a unit's fee of no sompi, or above the market's limit over 200).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Worth {
    pub gain: i64,
    pub fee: i64,
    pub value: i64,
}

pub(super) fn worth_of(o: &EitherOrder, p: i64, price_max: i64) -> Option<Worth> {
    let gain = if o.side_way() == kpf_protocol::state::LONG { o.price - p } else { p - o.price };
    // (The order's number is what its side pays a day: above nothing the reserve pays the taker.)
    let fee = if o.fee == 0 { 0 } else { kpf_protocol::bilateral::unit_fee_held(o.price, o.fee, price_max).ok()? };
    Some(Worth { gain, fee, value: gain.checked_add(fee.checked_mul(TAKE_FEE_DAYS)?)? })
}

/// The band a reserve's order must be worth beyond, a unit, the market at `p`: the tolerance and the loop's margin.
pub(super) fn band_of(p: i64, g_bps: i64, margin_bps: i64) -> i64 {
    (p as i128 * (g_bps + margin_bps) as i128 / 10_000) as i64
}

/// What a unit of taking `o` is worth beyond the band, where it is (`worth_of`): the order is taken. None where it is
/// not: it is passed over, and said.
pub(super) fn off_market(o: &EitherOrder, p: i64, g_bps: i64, margin_bps: i64, price_max: i64) -> Option<Worth> {
    worth_of(o, p, price_max).filter(|v| v.value > 0 && v.value > band_of(p, g_bps, margin_bps))
}

/// A reserve's order's worth said: its price's gain and its fee a day, each as a share of the market's price.
fn worth_said(v: &Worth, p: i64) -> String {
    let pct = |x: i64| x as f64 * 100.0 / p.max(1) as f64;
    let fee = match v.fee {
        0 => "no fee".to_string(),
        f if f > 0 => format!("its side pays its taker {:.2} % a day", pct(f)),
        f => format!("its taker pays its side {:.2} % a day", pct(-f)),
    };
    format!("its price {:.1} % off the market's {}, {fee}: worth {:.2} % a unit over {TAKE_FEE_DAYS} day(s)", pct(v.gain.abs()), if v.gain >= 0 { "in its taker's favour" } else { "against its taker" }, pct(v.value))
}

/// A take the loop may make of an order behind a reserve: `n` units at the price `q`; what it puts in (`cost`: the
/// counter margin the order asks at `q`, the bond of the close that brings its gain in, a day of a fee it pays, and
/// `added`, what the match brings into the reserve for its take to pass: review IR9-3); and `gain`, what it brings in at
/// the market, no more than the reserve holds beyond its other legs' floors and what it owes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Plan {
    pub n: i64,
    pub q: i64,
    pub cost: i64,
    pub added: i64,
    pub gain: i64,
}

/// `Plan` of taking `n` units of `o` (of the terms `t`, its leg's fee `k`, the order's own: it rests) at `q`, its limit (the
/// price every match of it writes), the market at `p`, from the reserve `rs` in its row `row`, at `now`. None where the
/// reserve's take refuses it whatever is brought.
#[allow(clippy::too_many_arguments)]
pub(super) fn plan_at(t: &BilateralTerms, k: i64, o: &EitherOrder, rs: &Reserve, row: usize, p: i64, n: i64, q: i64, now: i64) -> Option<Plan> {
    let long = o.side_way() == kpf_protocol::state::LONG;
    let leg = t.leg(n, q);
    // (The leg's fee `k`, the reserve's order's: it rests, docs/DESIGN-ONE-BOOK.md, 3.)
    let fee = match k {
        0 => None,
        k => Some(HoldingFee { fee: kpf_protocol::bilateral::unit_fee(q, k).ok()?, from: now }),
    };
    let added = ei::take_shortfall(rs, if long { SIDE_A } else { SIDE_B }, &leg, fee.as_ref(), row)?;
    let won = if long { q - p } else { p - q };
    // (And the fee it is paid, `TAKE_FEE_DAYS` of it: review IR20-2. Both are paid out of what the reserve holds free.)
    let paid = fee.filter(|f| (f.fee > 0) == long).map(|f| f.day(&leg) * TAKE_FEE_DAYS).unwrap_or(0);
    let w = kpf_protocol::bilateral::worth(n, won.max(0), t.scale).saturating_add(paid);
    let gain = w.min((rs.held + added - rs.owed - rs.floors()).max(0));
    let margin = kpf_protocol::bilateral::rate_up(kpf_protocol::bilateral::worth(n, q, t.scale), o.counter_margin.max(t.t.mmr_bps));
    let bond = kpf_protocol::bilateral::rate_up(gain, 2 * t.bond_bps);
    // (A fee the taker pays, a day of it: the loop closes what it took at the next time of the grid.)
    let day = fee.filter(|f| (f.fee > 0) != long).map(|f| f.day(&leg)).unwrap_or(0);
    Some(Plan { n, q, cost: margin.checked_add(bond)?.checked_add(added)?.checked_add(day)?, added, gain })
}

/// The most units of `o` whose cost is within `budget` (`cost` of a number of units), where a match may take that many
/// (`fits`: its min fill, and a part's rest keeping a least and a note's least, as `EitherOrder::filled` asks).
fn sized(o: &EitherOrder, budget: i64, cost: &dyn Fn(i64) -> i64, fits: &dyn Fn(i64) -> bool) -> Option<i64> {
    if cost(o.left) <= budget {
        return fits(o.left).then_some(o.left);
    }
    let (mut lo, mut hi) = (0i64, o.left);
    while lo < hi {
        let mid = lo + (hi - lo + 1) / 2;
        if cost(mid) <= budget {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    (lo > 0 && lo >= o.min_fill && fits(lo)).then_some(lo)
}

/// The take the loop makes of `o` within `left` (reviews IR9-2 and IR20): at its own limit, the price every match of it
/// writes (review IR20-1 and IR20-3: no price nearer the market is written, nor a trade at the market), the most units
/// the order may be taken in within `left` (all of it where it is taken whole only), where what it brings in at the market
/// and `TAKE_FEE_DAYS` of the fee it is paid, beyond what it brings into the reserve, are above `TAKE_LEAST`. None where
/// no such take fits.
#[allow(clippy::too_many_arguments)]
pub(super) fn plan(t: &BilateralTerms, k: i64, o: &EitherOrder, rs: &Reserve, row: usize, p: i64, left: i64, fits: &dyn Fn(i64) -> bool, now: i64) -> Option<Plan> {
    let cost = |n: i64| plan_at(t, k, o, rs, row, p, n, o.price, now).map(|x| x.cost).unwrap_or(i64::MAX);
    let n = sized(o, left, &cost, fits)?;
    plan_at(t, k, o, rs, row, p, n, o.price, now).filter(|x| x.gain - x.added > TAKE_LEAST)
}

/// The terms of an order of this form's file: its `template`, else those the folder keeps of its hash (`terms/`).
fn either_terms(l: &Loaded, path: &str, o: &EitherOrder) -> Option<crate::bilateral_cmds::Book> {
    let t = l.v.get("template").and_then(Value::as_str).and_then(|h| kpf_protocol::error::from_hex(h).ok()).and_then(|b| crate::bilateral_cmds::Book::read(&b).ok());
    let dir = Path::new(path).parent().unwrap_or(Path::new("."));
    t.into_iter().chain(crate::bilateral_cmds::terms_kept(dir)).find(|t| t.hash() == o.tpl)
}

/// Whether `m`, an order of the other side, crosses `o`: a sell at or below a reserve's buy, a buy at or above its sell.
fn crosses(o: &EitherOrder, m: &EitherOrder) -> bool {
    m.side_way() != o.side_way() && if o.side_way() == kpf_protocol::state::LONG { m.price <= o.price } else { m.price >= o.price }
}

/// The market's present for the take job (review IR9-5): the newest reading of the loop's feed of `t`'s market, no older
/// than `TAKE_STALE_DAA` at `now`, held to the market's limit; the committee's price note of that time where it is one
/// of the grid and the folder holds its note. Err: why the loop cannot judge an order of that market.
pub(super) fn present_price(w: &Watch, t: &BilateralTerms, now: i64) -> Result<(i64, String), String> {
    let m = to_hex(&t.market);
    let Some(f) = log_of(w, &t.market) else { return Err(format!("your loop holds no feed of its market {} (--feed-log {m}=FILE): it places nothing at a price it cannot read", &m[..16])) };
    let text = std::fs::read_to_string(f).map_err(|x| format!("its market's feed log {f}: {x}"))?;
    let Some(&(tick, _, p)) = crate::reserve_cmds::tick_readings(&text).first() else { return Err(format!("the feed of its market has no reading ({f})")) };
    if now - tick > TAKE_STALE_DAA {
        return Err(format!("the newest reading of its market's feed is of DAA {tick}, {} DAA old: the loop takes no reading older than {TAKE_STALE_DAA} DAA as the market's present", now - tick));
    }
    if tick.rem_euclid(crate::reserve_cmds::GRID_DAA) == 0 {
        if let Some(x) = note_of(w, None, &t.market, Some(&t.committee), tick).and_then(|(path, v)| v.get("price").and_then(Value::as_i64).map(|x| (x, format!("the committee's price note {path}")))) {
            return Ok(x);
        }
    }
    Ok((p.clamp(0, t.price_max), format!("your feed at DAA {tick}")))
}

/// An order `o` (its file `en`) behind a reserve the loop faces, whose expiry passed, refunded on the firm cancel's
/// terms (review IR10-2): its reserve shown and written again as it was, in a copy of the match beside a copy of the
/// take, each 40 DAA unspent (review IR10-1), no sooner than `refundable_from`; the owner paid all but one min
/// fill's share of its tip, which is the loop's. Sent once a while (its record in `State::taking`,
/// `REFUND` in the place of a crossing order); nothing where the order has no expiry, or it is not yet past.
#[allow(clippy::too_many_arguments)]
fn refund_expired(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, en: &Entry, o: &EitherOrder, all: &[Entry], now: i64, why: &str, alarms: &mut Vec<String>) {
    let hex = to_hex(&o.hash());
    if o.expiry <= 0 || now < o.expiry || state.taking.iter().any(|r| r.0 == hex) {
        return;
    }
    let Some((ren, rs, _)) = reserve_in(all, &o.sid) else {
        alarms.push(format!("the order {} behind the reserve {} that you face expired at DAA {}, and is still takeable until refunded: the reserve's file is not in the folder (`--sync-dir`), so it is not refunded", en.path, &to_hex(&o.sid)[..16], o.expiry));
        return;
    };
    let (Some(landed), Some(rl)) = (en.l.f.daa, ren.l.f.daa) else { return };
    if now < ei::refundable_from(landed as i64, rl as i64, &[], o.expiry).unwrap_or(i64::MAX) {
        return;
    }
    let Some(book) = either_terms(&en.l, &en.path, o) else { return };
    let terms = book.bytes();
    let (mname, tname) = eb::MATCH_BEHIND;
    let r = coin_of(w, pool).and_then(|c| {
        let lib = en.l.lib;
        // (Copies that stood 40 DAA unspent: the refund asks them twice the quiet.)
        let (Some(ms), Some(ts)) = (quiet_copy(w, &lib, mname, node, now - ei::QUIET_DAA, &[]), quiet_copy(w, &lib, tname, node, now - ei::QUIET_DAA, &[])) else {
            return Err(format!("no copy of {mname} and of {tname} that stood {} DAA unspent is free this moment", 2 * ei::QUIET_DAA));
        };
        let rlive = live(&ren.l, rs);
        let end = script(w, &lib, "KpfOrderEndFirmBehind", node)?;
        let (b, k) = eb::refund_behind(&lib, &live(&en.l, *o), Some(&eb::Firm { reserve: &rlive, take: &ts, end: &end, terms: &terms }), &ms, payer(w, &c)).map_err(e)?;
        println!("refund: the order {} behind the reserve {} that you face expired at DAA {} and is {why}: refunded, so that nobody matches it later once the market moves (its owner paid all it holds but {} KAS, your share of its tip)", en.path, &to_hex(&o.sid)[..16], o.expiry, fmt_kas(k as i128));
        let seed = reserve_in(all, &o.sid).map(|x| x.2).unwrap_or([0; 32]);
        send(w, node, "order refund (an expired order behind a reserve you face)", b, None, &lib, &[Made2::Script(1, "KpfOrderEndFirmBehind"), Made2::Obj(2, either(EitherObj::Reserve { r: rs, seed }), None), Made2::Script(3, tname), Made2::Script(4, mname)]).map(|_| ())
    });
    match r {
        Ok(()) => state.taking.push((hex, REFUND.to_string(), now, 0, 0)),
        Err(x) => alarms.push(format!("the order {} behind the reserve {} that you face expired at DAA {} and is still takeable: its refund was not sent: {x}", en.path, &to_hex(&o.sid)[..16], o.expiry)),
    }
}

/// The record of a refund in `State::taking`, in the place of a crossing order's hash.
const REFUND: &str = "refund";

/// The loop's crossing order `m` (its file `men`) cancelled: all it holds back to its key. It names no reserve, so it is
/// firm for no time (review IR9-4): the loop takes it off the round it finds its aim gone or no longer off the market.
fn cancel_mine(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, men: &Entry, m: &EitherOrder, why: &str) -> R<()> {
    let c = coin_of(w, pool)?;
    let s = script(w, &men.l.lib, "KpfOrderCancelOwner", node)?;
    let b = eb::cancel_behind(&men.l.lib, &live(&men.l, *m), None, &s, payer(w, &c)).map_err(e)?;
    println!("take: your crossing order {} is cancelled, all it holds back to its key: {why}", men.path);
    send(w, node, "order cancel (the exposure rule's taker)", b, None, &men.l.lib, &[Made2::Script(1, "KpfOrderCancel")]).map(|_| ())
}

/// Duty 11, the exposure rule's taker (docs/RESEARCH-RESERVE-EXPOSURE.md, section 6, the founder's word of 7 December
/// 2026, and the corrections of review IR9). The participant's own loop (`--keys`, job `take`, on by default) reads
/// every order of tag 32 behind a reserve that backs the other side of a position of its keys, and not its own, with a
/// fee or not (its crossing order carries the reserve's order's fee turned, so that whoever rests the same fee is
/// written: docs/DESIGN-ONE-BOOK.md); it names, every round, each market of such a reserve it holds no feed of. Judged against its feed's
/// newest reading no older than `TAKE_STALE_DAA` (the committee's price note of that time where the folder holds one),
/// by its price and its fee together (review IR20-2, `off_market`: the price's gain and `TAKE_FEE_DAYS` of its fee, what
/// its side pays the taker or less what the taker pays it), an order worth more than the tolerance and `--margin-bps` is
/// taken by a crossing order of the key that faces the reserve, placed `TAKE_LEAD` before the rest's end: at the
/// reserve's limit, the price every match of it writes (review IR20-1), in the most units within what is left of
/// `--take-budget KAS` (one budget for all its takes; 100 KAS unless said, 0 for none) and beyond the coins the watched
/// positions' disputes may ask; an order not worth it is passed over and said. At the rest's end the match is sent at that
/// limit, with what the reserve's take lacks brought in where the gain covers it, and sent again `TAKE_WAIT` on while it
/// does not land. A crossing order whose aim is gone, or no longer worth taking, is cancelled. A position the loop took
/// is closed at the next time of the grid; one whose fee it is paid, a day on (`TAKE_HOLD_DAA`).
#[allow(clippy::too_many_arguments)]
pub(super) fn takes(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, all: &[Entry], now: i64, alarms: &mut Vec<String>, unfinished: &mut Vec<String>, retry: &mut Vec<u64>) {
    let held: Vec<[u8; 32]> = w.me.iter().copied().filter(|k| w.keys.has(k)).collect();
    let budget = if w.a.has("take-budget") { crate::cmds::price(&w.a, "take-budget").unwrap_or(TAKE_BUDGET) } else { TAKE_BUDGET };
    if held.is_empty() || budget <= 0 {
        return;
    }
    // (The reserves the keys face: each behind the other side of a position of this form of a key of theirs, not theirs.)
    let mut faced: HashMap<[u8; 32], [u8; 32]> = HashMap::new();
    for en in all {
        let BilateralObj::Either(EitherObj::Position(p)) = &en.l.obj else { continue };
        for s in [SIDE_A, SIDE_B] {
            let other = 3 - s;
            if let Some(k) = p.x.key_of(s).filter(|k| held.contains(k)) {
                if p.behind(other) && !reserve_in(all, &p.sid_of(other)).is_some_and(|(_, r, _)| w.me.contains(&r.owner)) {
                    faced.entry(p.sid_of(other)).or_insert(k);
                }
            }
        }
    }
    let orders: Vec<(&Entry, EitherOrder)> = all.iter().filter_map(|en| match &en.l.obj {
        BilateralObj::Either(EitherObj::Order(o)) => Some((en, *o)),
        _ => None,
    }).collect();
    let hex = |o: &EitherOrder| to_hex(&o.hash());
    // ---- The markets of each reserve faced, from its rows and its orders' terms: those the loop holds no feed of are
    // named (review IR9-2: an order there is judged by no loop of the participant's).
    let mut sids: Vec<&[u8; 32]> = faced.keys().collect();
    sids.sort();
    for sid in sids {
        let mut markets: Vec<[u8; 32]> = reserve_in(all, sid).map(|(_, r, _)| r.rows.iter().filter(|x| **x != kpf_protocol::reserve::ReserveRow::EMPTY).map(|x| x.key.market).collect()).unwrap_or_default();
        markets.extend(orders.iter().filter(|(en, o)| o.sid == *sid && en.l.v.get("series").is_none()).filter_map(|(en, o)| either_terms(&en.l, &en.path, o)).map(|b| b.terms.market));
        markets.sort();
        markets.dedup();
        for m in markets.iter().filter(|m| log_of(w, m).is_none()) {
            alarms.push(format!("you face the reserve {}, which backs legs or rests orders on the market {}, of which your loop holds no feed: an order of it there that is off the market is taken by no loop of yours (give --feed-log {}=FILE); the loops of the participants that hold a feed of that market take it, and your own leg's floor is kept whatever the reserve does", &to_hex(sid)[..16], &to_hex(m)[..16], to_hex(m)));
        }
    }
    // ---- The budget (review IR9-6): what is left of it once the loop's standing crossing orders and the positions it
    // took and has not closed are counted, and never the coins the watched positions' disputes may ask.
    let standing = |mine: &str| orders.iter().any(|(_, m)| hex(m) == mine);
    // (One budget with the option taker's: its takes and the positions they made until their day, step O3c.)
    let committed: i64 = state.taking.iter().filter(|r| standing(&r.1)).map(|r| r.4).chain(state.took.iter().map(|r| r.1)).chain(state.otaking.iter().map(|r| r.4)).chain(state.otook.iter().filter(|r| now < r.2).map(|r| r.1)).sum();
    let holds: i64 = pool.iter().chain(w.rt.change.borrow().iter()).filter(|c| !w.rt.spent.borrow().contains(&c.outpoint)).map(|c| c.amount as i64).sum();
    let kept: i64 = bonds_of(w, all).iter().map(|(_, b)| b.saturating_add(DISPUTE_FEES)).fold(0i64, |s, b| s.saturating_add(b)).max(w.bond_max.get().saturating_add(DISPUTE_FEES));
    let mut left = (budget - committed).min(holds - kept).max(0);
    // ---- A crossing order of the loop's whose aim is gone, spent, cancelled or written again by a part another took, is
    // cancelled; a record whose order is gone too is let go, and so is one sent long ago that never landed.
    let mut used: HashSet<String> = HashSet::new();
    let mut keep = vec![];
    for (aim, mine, sent, matched, cost) in std::mem::take(&mut state.taking) {
        let aimed = orders.iter().any(|(_, o)| hex(o) == aim);
        let ours = orders.iter().find(|(_, o)| hex(o) == mine);
        match (aimed, ours) {
            (true, _) if ours.is_some() || now < sent + 2 * ei::REST_DAA => keep.push((aim, mine, sent, matched, cost)),
            (false, Some((en, m))) => {
                let r = cancel_mine(w, node, pool, en, m, &format!("the reserve's order {}… it aimed at is gone", &aim[..16]));
                used.insert(mine.clone());
                if let Err(x) = r {
                    alarms.push(format!("the crossing order {} was not cancelled: {x}", en.path));
                    keep.push((aim, mine, sent, matched, cost));
                }
            }
            _ => {}
        }
    }
    state.taking = keep;
    for (en, o) in &orders {
        // (A writer's order of a series' book behind a reserve is valued by the option taker: step O3c,
        // `bwatch_option_take.rs`.)
        if !o.behind() || held.contains(&o.owner) || en.l.v.get("series").is_some() {
            continue;
        }
        let Some(me) = faced.get(&o.sid).copied() else { continue };
        let Some(landed) = en.l.f.daa else { continue };
        let Some(book) = either_terms(&en.l, &en.path, o) else {
            alarms.push(format!("the order {} behind the reserve {} that you face shows terms this folder does not keep: it is not judged", en.path, &to_hex(&o.sid)[..16]));
            continue;
        };
        let t = book.terms;
        // (The leg's fee where the reserve's order rests, as it does against the loop's crossing order, which lands after
        // it: its own number. docs/DESIGN-ONE-BOOK.md, 3 and 8.)
        let k = kpf_protocol::bilateral::fee_k_of(o.side_way() == kpf_protocol::state::LONG, o.fee);
        // (The loop's own crossing order for this order, as its record says: never a hand-placed order of the key's.)
        let recorded: Vec<&String> = state.taking.iter().filter(|r| r.0 == hex(o)).map(|r| &r.1).collect();
        let ours = orders.iter().find(|(_, m)| recorded.contains(&&hex(m)) && !used.contains(&hex(m)) && m.owner == me && crosses(o, m)).copied();
        // ---- Judged each round against a present reading (review IR9-5); where it is no longer off the market, the loop's
        // crossing order is taken off (review IR9-4).
        // (Review IR20-2: judged by its price and its fee together, `off_market`; one that is not worth taking is said.)
        let judged = present_price(w, &t, now).map(|(p, from)| (p, from, off_market(o, p, t.t.g_bps, w.margin_bps, t.price_max)));
        let way = |s: i64| if s == kpf_protocol::state::LONG { "long" } else { "short" };
        let (p, from, worth) = match judged {
            Ok((p, from, Some(v))) => (p, from, v),
            Ok((p, from, None)) => {
                let why = match worth_of(o, p, t.price_max) {
                    Some(v) => format!("{}, within the band of {:.2} % (the tolerance and --margin-bps)", worth_said(&v, p), band_of(p, t.t.g_bps, w.margin_bps) as f64 * 100.0 / p.max(1) as f64),
                    None => format!("its fee number {} bp a day is written by no match at its limit (a unit's fee of no sompi, or above the market's limit over 200)", crate::entrance::bp2(o.fee)),
                };
                if ours.is_none() && !state.taking.iter().any(|r| r.0 == hex(o)) {
                    println!("take: passed over: the reserve {}'s order {} {} at {} KAS ({from}, the market {} KAS): {why}", &to_hex(&o.sid)[..16], way(o.side_way()), crate::args::fmt_units(o.left as i128, t.scale as i128), fmt_kas(o.price as i128), fmt_kas(p as i128));
                }
                // (Review IR10-2: an order whose expiry passed is no gift this moment; it is refunded, so that nobody
                // matches it later once the market moves.)
                if ours.is_none() {
                    refund_expired(w, node, state, pool, en, o, all, now, &format!("no longer worth taking at the market's {} KAS ({from})", fmt_kas(p as i128)), alarms);
                }
                if let Some((men, m)) = ours {
                    match cancel_mine(w, node, pool, men, &m, &format!("the reserve's order it aimed at is no longer worth taking at the market's {} KAS ({from})", fmt_kas(p as i128))) {
                        Ok(()) => {
                            used.insert(hex(&m));
                            // (Its record goes once the cancel lands, so that the order is taken again if it is off again.)
                            if let Some(r) = state.taking.iter_mut().find(|r| r.1 == hex(&m)) {
                                r.2 = i64::MIN / 4;
                            }
                        }
                        Err(x) => alarms.push(format!("the crossing order {} was not cancelled: {x}", men.path)),
                    }
                }
                continue;
            }
            Err(why) => {
                alarms.push(format!("the order {} behind the reserve {} that you face is not judged: {why}", en.path, &to_hex(&o.sid)[..16]));
                if ours.is_none() {
                    refund_expired(w, node, state, pool, en, o, all, now, "not judged", alarms);
                }
                if let Some((men, m)) = ours {
                    match cancel_mine(w, node, pool, men, &m, "the market's present is not read, so the reserve's order is not judged off it") {
                        Ok(()) => {
                            used.insert(hex(&m));
                            // (Its record goes once the cancel lands, so that the order is taken again if it is off again.)
                            if let Some(r) = state.taking.iter_mut().find(|r| r.1 == hex(&m)) {
                                r.2 = i64::MIN / 4;
                            }
                        }
                        Err(x) => alarms.push(format!("the crossing order {} was not cancelled: {x}", men.path)),
                    }
                }
                continue;
            }
        };
        if kpf_protocol::bilateral::worth(o.left, worth.value, t.scale) <= TAKE_LEAST {
            if ours.is_none() && !state.taking.iter().any(|r| r.0 == hex(o)) {
                println!("take: passed over: the reserve {}'s order {} {} at {} KAS: {}, {} KAS for all of it, not above the least the loop takes ({} KAS)", &to_hex(&o.sid)[..16], way(o.side_way()), crate::args::fmt_units(o.left as i128, t.scale as i128), fmt_kas(o.price as i128), worth_said(&worth, p), fmt_kas(kpf_protocol::bilateral::worth(o.left, worth.value, t.scale) as i128), fmt_kas(TAKE_LEAST as i128));
            }
            continue;
        }
        let pct = (worth.gain as f64) * 100.0 / (p.max(1) as f64);
        let book_said = if o.fee != 0 { format!(" with its fee number {} bp a day (what its side pays; resting, it is written)", crate::entrance::bp2(o.fee)) } else { String::new() };
        let fee_part = match worth.fee {
            0 => String::new(),
            _ => format!(" ({})", worth_said(&worth, p)),
        };
        let said = format!("the reserve {}'s order {} {} at {} KAS{book_said} is {pct:.1} % off the market's {} KAS ({from}){fee_part}", &to_hex(&o.sid)[..16], way(o.side_way()), crate::args::fmt_units(o.left as i128, t.scale as i128), fmt_kas(o.price as i128), fmt_kas(p as i128));
        // (A take of an order whose fee its taker is paid is held a day, the day its worth counted: review IR20-2.)
        let held_for_fee = worth.fee > 0;
        let Some((ren, rs, seed)) = reserve_in(all, &o.sid) else {
            alarms.push(format!("{said}: the reserve's file is not in the folder (`--sync-dir`): it is not taken"));
            continue;
        };
        let lock = ei::takeable_from(landed as i64, ren.l.f.daa.unwrap_or(0) as i64);
        let (mname, tname) = eb::MATCH_BEHIND;
        let rside = if o.side_way() == kpf_protocol::state::LONG { SIDE_A } else { SIDE_B };
        if let Some((men, m)) = ours {
            // ---- The match, at the rest's end: at the reserve's order's limit, the price every match of it writes.
            if men.l.f.daa.is_none() {
                continue;
            }
            if now < lock {
                println!("take: {said}; your crossing order {} waits for its rest's end: takeable from DAA {lock}", men.path);
                retry.push((lock + 1) as u64);
                continue;
            }
            // (A match the loop sent is not sent again while it may still land: the reserve's quiet. Review IR9-6.)
            let (aim, ours_h) = (hex(o), hex(&m));
            if let Some(t) = state.taking.iter().find(|r| r.0 == aim && r.1 == ours_h && r.3 > 0 && now < r.3 + TAKE_WAIT).map(|r| r.3) {
                println!("take: {said}; the match sent at DAA {t} waits to land");
                retry.push((t + TAKE_WAIT) as u64);
                continue;
            }
            // (Its whole: its margin is the counter margin of all its units, no more.)
            let n = m.left;
            if n > o.left || o.filled(en.l.f.amount as i64, n).is_err() {
                alarms.push(format!("{said}: your crossing order {} is not taken whole by what is left of it", men.path));
                continue;
            }
            // (The price every match of it writes: its own limit, it rests. Review IR20-1.)
            let x = o.price;
            let leg = t.leg(n, x);
            let Some(row) = rs.row_for(&kpf_protocol::reserve::RowHead::of(&leg)) else {
                alarms.push(format!("{said}: the reserve has no row for its market"));
                continue;
            };
            // (Review IR9-3: what the reserve's take lacks is brought in where the gain covers it.)
            let fee = {
                let (lo, lv, so, sv) = if rside == SIDE_A { (*o, en.l.f.amount, m, men.l.f.amount) } else { (m, men.l.f.amount, *o, en.l.f.amount) };
                let ours = men.l.f.daa.unwrap_or(0) as i64;
                let landings = if rside == SIDE_A { [landed as i64, ours] } else { [ours, landed as i64] };
                ei::either_match_at(&t, &lo, lv as i64, &so, sv as i64, n, x, landings).ok().and_then(|mm| mm.position.x.fee_of(0))
            };
            let Some(added) = ei::take_shortfall(&rs, rside, &leg, fee.as_ref(), row) else {
                alarms.push(format!("{said}: the reserve's take refuses it whatever the match brings (it is called, or its row is another market's)"));
                continue;
            };
            let won = if rside == SIDE_A { x - p } else { p - x };
            let paid = fee.filter(|f| (f.fee > 0) == (rside == SIDE_A)).map(|f| f.day(&leg) * TAKE_FEE_DAYS).unwrap_or(0);
            let gained = kpf_protocol::bilateral::worth(n, won.max(0), t.scale).saturating_add(paid).min((rs.held + added - rs.owed - rs.floors()).max(0));
            if added > 0 && gained - added <= TAKE_LEAST {
                alarms.push(format!("{said}: not matched: the reserve's take asks {} KAS brought into it, and the gain at the market, {} KAS, does not cover it", fmt_kas(added as i128), fmt_kas(gained as i128)));
                continue;
            }
            if added > left {
                alarms.push(format!("{said}: not matched: the reserve's take asks {} KAS brought into it, more than is left of --take-budget ({} KAS)", fmt_kas(added as i128), fmt_kas(left as i128)));
                continue;
            }
            let r = coin_for(w, pool, added + 2 * kpf_protocol::reserve::NOTE_MIN).and_then(|c| {
                let lib = en.l.lib;
                // (Review IR10-1: a copy of each script the match runs that stood its quiet, at random among those free;
                // a match the node refuses for a copy another transaction spent is built again at once on others.)
                let mut tried: Vec<TransactionOutpoint> = vec![];
                let mut last = String::new();
                for _ in 0..TAKE_TRIES {
                    let (Some(ts), Some(ms)) = (quiet_copy(w, &lib, tname, node, now, &tried), quiet_copy(w, &lib, mname, node, now, &tried)) else {
                        return Err(format!("no copy of {mname} and of {tname} that stood {} DAA unspent is free this moment{}: the match waits for one (`library copy` writes more)", ei::QUIET_DAA, if last.is_empty() { String::new() } else { format!("; the node refused the last: {last}") }));
                    };
                    tried.extend([ts.op, ms.op]);
                    let rl = live(&ren.l, rs);
                    let behind = eb::Behind { reserve: &rl, seed, row, take: &ts };
                    let (lo, so, a, b) = if rside == SIDE_A { (live(&en.l, *o), live(&men.l, m), Some(&behind), None) } else { (live(&men.l, m), live(&en.l, *o), None, Some(&behind)) };
                    let (aa, ab) = if rside == SIDE_A { (added, 0) } else { (0, added) };
                    let (bt, mb) = eb::match_behind_adding(&lib, &t, &lo, &so, a, b, &ms, n, x, aa, ab, payer(w, &c)).map_err(e)?;
                    let at = |h: &[u8; 32]| bt.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&lib, h));
                    let mut made = vec![Made2::Script(2, mname), Made2::Script(4, tname)];
                    for r in [mb.a, mb.b].into_iter().flatten() {
                        made.extend(at(&r.hash()).map(|i| Made2::Obj(i, either(EitherObj::Reserve { r, seed }), None)));
                    }
                    made.extend(at(&mb.m.position.hash()).map(|i| Made2::Obj(i, either(EitherObj::Position(mb.m.position.clone())), None)));
                    for rest in [mb.m.long_rest, mb.m.short_rest] {
                        if let EitherRest::Order(ro, _) = rest {
                            made.extend(at(&ro.hash()).map(|i| Made2::Obj(i, either(EitherObj::Order(ro)), Some(book))));
                        }
                    }
                    let floor = ei::floor_in(&t.t, rside, &leg, fee.as_ref()).unwrap_or(0);
                    let brought = if added > 0 && added > floor { format!(", bringing {} KAS into the reserve for its take ({} KAS of it, the new leg's floor, back with that floor when the leg ends; the {} KAS beyond it, which the reserve's gate over every row asks, given to the reserve: its owner's free coins, counted as spent here)", fmt_kas(added as i128), fmt_kas(floor as i128), fmt_kas((added - floor) as i128)) } else if added > 0 { format!(", bringing {} KAS into the reserve for its take (within the new leg's floor: back with that floor when the leg ends, unless the reserve is called first)", fmt_kas(added as i128)) } else { String::new() };
                    match send(w, node, "order match (the exposure rule's taker)", bt, None, &lib, &made) {
                        Ok(_) => {
                            let when = if held_for_fee { format!("held {TAKE_FEE_DAYS} day(s) for the fee the reserve pays you ({} KAS a day; your loop marks it as for any leg), then closed by your loop at the next time of the grid; close it sooner by hand (`position close`)", fmt_kas(fee.map(|f| f.day(&leg).abs()).unwrap_or(0) as i128)) } else { "brought in by the close your loop states at the next time of the grid".to_string() };
                            println!("took: {said}: your side {} {} at {} KAS against it, from DAA {lock}{brought}; at the market and with {TAKE_FEE_DAYS} day(s) of its fee your gain is {} KAS (its floor kept for you in the reserve), {when}", way(m.side_way()), crate::args::fmt_units(n as i128, t.scale as i128), fmt_kas(x as i128), fmt_kas(gained as i128));
                            return Ok(to_hex(&mb.m.position.hash()));
                        }
                        Err(x) if super::refused_input(&x) => {
                            println!("take: {said}: the node refused the match ({x}): built again at once on other copies");
                            last = x;
                        }
                        Err(x) => return Err(x),
                    }
                }
                Err(format!("the match was refused {TAKE_TRIES} times for copies others spent: {last}"))
            });
            match r {
                Ok(pos) => {
                    used.insert(ours_h.clone());
                    let cost = state.taking.iter().find(|r| r.0 == aim && r.1 == ours_h).map(|r| r.4).unwrap_or(0).max(m.margin) + added;
                    match state.taking.iter_mut().find(|r| r.0 == aim && r.1 == ours_h) {
                        Some(r) => r.3 = now,
                        None => state.taking.push((aim, ours_h, now, now, cost)),
                    }
                    // (Its third number is from when it is closed: a take held for its fee a day on.)
                    if !state.took.iter().any(|r| r.0 == pos) {
                        state.took.push((pos, cost, if held_for_fee { now + TAKE_HOLD_DAA } else { now }, 0));
                    }
                    left -= added;
                }
                Err(x) => {
                    alarms.push(format!("{said}: the match was not sent: {x}"));
                    unfinished.push(format!("the take of {}", en.path));
                }
            }
            continue;
        }
        if state.taking.iter().any(|r| r.0 == hex(o)) {
            continue;
        }
        // ---- The crossing order, placed TAKE_LEAD before the rest's end (review IR9-4).
        if now < lock - TAKE_LEAD {
            println!("take: {said}: your crossing order is placed from DAA {}, {TAKE_LEAD} DAA before the rest's end at {lock}, if the order is still off the market then", lock - TAKE_LEAD);
            retry.push((lock - TAKE_LEAD) as u64);
            continue;
        }
        let Some(row) = rs.row_for(&kpf_protocol::reserve::RowHead::of(&t.leg(o.left, o.price))) else {
            alarms.push(format!("{said}: the reserve has no row for its market: it takes no leg of it"));
            continue;
        };
        let fits = |n: i64| o.filled(en.l.f.amount as i64, n).is_ok();
        let Some(pl) = plan(&t, k, o, &rs, row, p, left, &fits, now) else {
            // (Live run 54, its first finding: no failure; said once, a plain line, as the option taker says it.)
            if told_once(w, &hex(o), &ren.l.f.op, left) {
                let whole = plan_at(&t, k, o, &rs, row, p, o.left, o.price, now).map(|x| fmt_kas(x.cost as i128)).unwrap_or_else(|| "more".into());
                println!("take: {said}: not taken: what is left of --take-budget, {} KAS (of {} KAS, beyond the coins the watched positions' disputes may ask), covers no take of it at its limit, the price every match of it writes, that brings in more than the least the loop takes ({whole} KAS for all of it; it is taken whole only or in parts that keep a least; said again where the order, its reserve or what is left of the budget changes)", fmt_kas(left as i128), fmt_kas(budget as i128));
            }
            continue;
        };
        let how = if pl.n == o.left { "at its own limit, to take it".to_string() } else { "at its own limit, to take as much of it as --take-budget covers".to_string() };
        let ca = kpf_protocol::bilateral::rate_up(kpf_protocol::bilateral::worth(pl.n, pl.q, t.scale), o.counter_margin.max(t.t.mmr_bps));
        let mine = EitherOrder { tpl: o.tpl, owner: me, sid: ei::NONE, direction: (3 - o.side_way()) + ei::TAKES_BEHIND + ei::ORDER_MARK, left: pl.n, price: pl.q, margin: ca, tip: 0, counter_margin: 0, margin_cap: o.counter_margin.max(t.t.mmr_bps), min_fill: 0, expiry: 0, fee: crate::bilateral_cmds::taker_pays(o.fee), first: 0, seed: crate::bilateral_cmds::fresh_seed() };
        if let Err(x) = mine.check() {
            alarms.push(format!("{said}: your crossing order is not placed: {x}"));
            continue;
        }
        let r = coin_for(w, pool, ca + 2 * kpf_protocol::reserve::NOTE_MIN).and_then(|c| {
            let lib = en.l.lib;
            let anchor = crate::bilateral_cmds::anchor_bilateral_of(&w.a, &lib, node, w.net)?;
            let s = script(w, &lib, "KpfOrderPlace", node)?;
            let b = eb::place_behind(&lib, &anchor, &s, &mine, &book.bytes(), payer(w, &c)).map_err(e)?;
            println!("take: {said}: your crossing order {} {} at {} KAS is placed {how}, with {} KAS of margin; the match follows at the rest's end, DAA {lock}; it asks {} KAS of --take-budget in all, {} KAS left of it", way(mine.side_way()), crate::args::fmt_units(pl.n as i128, t.scale as i128), fmt_kas(pl.q as i128), fmt_kas(ca as i128), fmt_kas(pl.cost as i128), fmt_kas((left - pl.cost) as i128));
            send(w, node, "order place (the exposure rule's taker)", b, None, &lib, &[Made2::Obj(0, either(EitherObj::Order(mine)), Some(book)), Made2::Script(1, "KpfOrderPlace"), Made2::Obj(2, BilateralObj::Anchor, None)]).map(|_| ())
        });
        match r {
            Ok(()) => {
                state.taking.push((hex(o), hex(&mine), now, 0, pl.cost));
                left -= pl.cost;
                retry.push((lock + 1) as u64);
            }
            Err(x) => {
                alarms.push(format!("{said}: your crossing order was not placed: {x}"));
                unfinished.push(format!("the take of {}", en.path));
            }
        }
    }
    // ---- A position the loop took is closed at the next time of the grid (review IR9-6): its gain is brought in, and a
    // trade at the market is no position left to the participant that it did not ask for.
    let mut kept_took = vec![];
    for (pos, cost, at, closed) in std::mem::take(&mut state.took) {
        // (A take held for its fee: closed from `at`, a day after it was taken.)
        if now < at {
            kept_took.push((pos, cost, at, closed));
            continue;
        }
        let found = all.iter().find(|en| matches!(&en.l.obj, BilateralObj::Either(EitherObj::Position(p)) if to_hex(&p.hash()) == pos));
        let Some(en) = found else {
            if now < at.max(closed) + TOOK_KEPT {
                kept_took.push((pos, cost, at, closed));
            }
            continue;
        };
        let BilateralObj::Either(EitherObj::Position(p)) = &en.l.obj else { continue };
        if closed > 0 && now < closed + p.x.t.late_daa.max(TAKE_WAIT) {
            kept_took.push((pos, cost, at, closed));
            continue;
        }
        let Some(side) = [SIDE_A, SIDE_B].into_iter().find(|s| !p.behind(*s) && p.x.key_of(*s).is_some_and(|k| held.contains(&k))) else { continue };
        match close_side(w, en, p, side, all, now, "take: the position your loop took") {
            Ok(true) => kept_took.push((pos, cost, at, now)),
            Ok(false) => {
                retry.push((now + crate::reserve_cmds::GRID_DAA) as u64);
                kept_took.push((pos, cost, at, closed));
            }
            Err(x) => {
                alarms.push(format!("the position {} your loop took is not closed: {x}; close it by hand (`position close`): its gain is at the market's risk until then", en.path));
                kept_took.push((pos, cost, at, closed));
            }
        }
    }
    state.took = kept_took;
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
        let (g, lib) = tb::bilateral_lib_genesis(1, 13 * KAS as u64, None, payer(xk(&f), &[coin(xk(&f), 1)])).expect("a library");
        let gs = g.sign(&keys).expect("signed");
        let scripts = tb::bilateral_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).expect("a script");
        let terms = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t: terms, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let r = ei::reserve_opened(terms, xk(&a), 300 * KAS, 1_000).seeded(&[0x31; 32], &tpl.committee);
        let long = EitherOrder { tpl: tpl.hash(), owner: xk(&a), sid: r.sid, direction: 21, left: 10 * 100_000_000, price: P10, margin: ei::BEHIND_LEAST, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let short = EitherOrder { owner: xk(&b), sid: ei::NONE, direction: 22, margin: 20 * KAS, ..long };
        let x = ei::either_match(&tpl, &long, ei::BEHIND_LEAST, &short, 20 * KAS, 10 * 100_000_000, P10).expect("a match").position;
        let id = Hash::from_bytes([0x84; 32]);
        let p_on = OLive { value: x.pot() as u64, s: x.clone(), id: Some(id), op: op(600), daa: 6_000 };
        let (right, tk, e) = x.ends_by(KIND_POSITION_CLOSE, SIDE_B, &[P10], T0, p_on.value as i64).expect("a close");
        assert_eq!(e.note.asked, 0, "at the entry's price B gains nothing");
        let lie_note = EitherNote { asked: 30 * KAS, ..e.note };
        let mut entries = vec![Out { key: false, to: lie_note.hash(), value: e.note_value }];
        entries.extend(right.outs.list().into_iter().skip(1));
        // (The lie asks A's reserve, not the stater's: its bond takes the ask, docs/DESIGN-IR-CORRECTIONS.md E2.)
        let st = Statement { outs: Outs::of(&entries).expect("entries"), bond: x.bond_of_end(KIND_POSITION_CLOSE, SIDE_B, lie_note.side, lie_note.asked, &xk(&b)), ..right };
        assert_eq!(st.bond, 6 * KAS);
        // (Review IR5-3: the lie asks A's reserve more than the position holds: unshown it is refused, and it shows it.)
        let unshown = eb::state_behind(&lib, &p_on, &script("KpfBiStateBehind"), &st, &tk.said(), lie_note.side, lie_note.asked, payer(xk(&b), &[coin(xk(&b), 2)])).expect("built");
        let su = unshown.sign(&keys).expect("signed");
        assert!(!kpf_protocol::verify::verify(&su.tx, &su.entries).is_ok(), "KpfBiStateBehind refuses the lie unshown");
        let r_on = OLive { value: (r.held + kpf_protocol::reserve::RESERVE_CARRIER) as u64, s: r, id: Some(id), op: op(601), daa: 6_000 };
        let bt = eb::state_behind_shown(&lib, &p_on, &script("KpfBiStateBehind"), &st, &tk.said(), lie_note.side, lie_note.asked, Some(&r_on), payer(xk(&b), &[coin(xk(&b), 2)])).expect("built");
        let sg = bt.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "KpfBiStateBehind takes the lie showing A's reserve");
        // The reader: the statement and its note, from the arguments the copy showed.
        let l = Loaded { f: crate::files::ObjFile { op: p_on.op, amount: p_on.value, daa: Some(6_000), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &x.hash()) }, lib, obj: BilateralObj::Either(EitherObj::Position(x.clone())), v: serde_json::json!({}) };
        let lr = Loaded { f: crate::files::ObjFile { op: r_on.op, amount: r_on.value, daa: Some(6_000), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &r.hash()) }, lib, obj: BilateralObj::Either(EitherObj::Reserve { r, seed: [0x31; 32] }), v: serde_json::json!({}) };
        let made: Vec<(usize, BilateralObj)> = made_of(&sg.tx, &l, &[&lr], &[]).expect("its spender is read").into_iter().filter(|(_, o)| !matches!(o, BilateralObj::Either(EitherObj::Reserve { .. }))).collect();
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

    /// Review IR25-1 on this form: A long 10 at 10 behind its reserve, B short in the position with 20 KAS; B closes, its
    /// one row made of a leg of B's own (its own market, a scale of 10^9, one unit at 2^62), which B alone opens.
    /// `KpfBiStateBehind` takes it (a close's note reads no row). Before, an end that failed on such a row was named at
    /// it, and the loop disputed what only B could answer. Now `judged` names point 0, the end WRONG (it reads no number of
    /// a trace not the position's); the answer is built before the dispute is sent (`answer_first`): point 0 is disputed,
    /// and its dispute and answer are taken by the engine; row 1 is never disputed (its answer is not built), and of an end
    /// no verdict answers point 0 is disputed instead.
    #[test]
    fn ir25_1_a_trace_not_the_positions_is_disputed_where_it_is_answered() {
        let (a, b, f) = (kp(1), kp(2), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &f] {
            keys.add_keypair(*k);
        }
        let market = CMarket::testnet(Hash::from_bytes([0x53; 32]).as_bytes(), [0xc0; 32]);
        let (g, lib) = tb::bilateral_lib_genesis(1, 13 * KAS as u64, None, payer(xk(&f), &[coin(xk(&f), 1)])).expect("a library");
        let gs = g.sign(&keys).expect("signed");
        let scripts = tb::bilateral_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).expect("a script");
        let terms = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t: terms, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let r = ei::reserve_opened(terms, xk(&a), 300 * KAS, 1_000).seeded(&[0x31; 32], &tpl.committee);
        let long = EitherOrder { tpl: tpl.hash(), owner: xk(&a), sid: r.sid, direction: 21, left: 10 * 100_000_000, price: P10, margin: ei::BEHIND_LEAST, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let short = EitherOrder { owner: xk(&b), sid: ei::NONE, direction: 22, margin: 20 * KAS, ..long };
        let x = ei::either_match(&tpl, &long, ei::BEHIND_LEAST, &short, 20 * KAS, 10 * 100_000_000, P10).expect("a match").position;
        let id = Hash::from_bytes([0x84; 32]);
        let p_on = OLive { value: x.pot() as u64, s: x.clone(), id: Some(id), op: op(600), daa: 6_000 };
        let (right, tk, e) = x.ends_by(KIND_POSITION_CLOSE, SIDE_B, &[P10], T0, p_on.value as i64).expect("a close");
        let made_up = kpf_protocol::cross::XLeg { market: [0x77; 32], committee: [0x7b; 32], scale: 1_000_000_000, price_max: i64::MAX, size: 1_000_000_000, dir: 2, entry: 1 << 62 };
        let tk = PosWithdraw { rows: vec![kpf_protocol::thin::row_after(&kpf_protocol::thin::Row::ZERO, &made_up, made_up.entry, true)], ..tk };
        let st = Statement { arg: tk.arg(), ..right };
        let bt = eb::state_behind(&lib, &p_on, &script("KpfBiStateBehind"), &st, &tk.said(), e.note.side, e.note.asked, payer(xk(&b), &[coin(xk(&b), 2)])).expect("built");
        let sg = bt.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "KpfBiStateBehind takes the close of a made-up row");
        let on = x.bound_by(KIND_POSITION_CLOSE, SIDE_B, T0, &xk(&b));
        let dir = std::env::temp_dir().join(format!("kpf-bwatch-either-ir25-1-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let w = Watch { me: vec![xk(&a)], jobs: vec!["keep", "watch"], funder: xk(&f), ..Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, &dir, true) };
        let (pt, why) = judged(&w, &on, &st, &tk).expect("judged, no panic").expect("WRONG");
        assert_eq!(pt, 0, "named at point 0, its end WRONG: {why}");
        for n in ["KpfStmtDisputeOpen", "KpfBiAnswerCloseBehind", "KpfStmtAnswerRow"] {
            w.rt.copies.borrow_mut().insert((lib, n), (w.rt.round.get(), script(n)));
        }
        let o = &sg.tx.outputs[0];
        let l = Loaded { f: crate::files::ObjFile { op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, amount: o.value, daa: Some((T0 + 10) as u64), covenant_id: id, redeem: o.script_public_key.script().to_vec() }, lib, obj: either(EitherObj::Statement { on: on.clone(), st, said: tk.said(), note: e.note }), v: serde_json::json!({}) };
        let c = coin(xk(&f), 3);
        let mut node: N = None;
        assert_eq!(answer_first(&w, &mut node, &l, &on, &st, &tk, (T0 + 10) as u64, 0, T0 + 20, false, &c), Ok(0), "point 0, its answer built WRONG first");
        let e1 = answer_first(&w, &mut node, &l, &on, &st, &tk, (T0 + 10) as u64, 1, T0 + 20, false, &c).expect_err("row 1 is not disputed");
        assert!(e1.contains("not disputed"), "{e1}");
        assert_eq!(answer_first(&w, &mut node, &l, &on, &st, &tk, (T0 + 10) as u64, 1, T0 + 20, true, &c), Ok(0), "of an end no verdict answers, point 0 instead");
        // The dispute of point 0 and its answer as the loop chains it, each taken by the engine.
        let stmt = OLive { s: st, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: (T0 + 10) as u64 };
        let (db, q) = tb::bilateral_point(&lib, &stmt, &script("KpfStmtDisputePoint"), xk(&f), 0, payer(xk(&f), &[coin(xk(&f), 4)])).expect("a dispute");
        let ds = db.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&ds.tx, &ds.entries).is_ok(), "the dispute is taken");
        let o = &ds.tx.outputs[0];
        let obj = OLive { s: q, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: ds.tx.id(), index: 0 }, daa: (T0 + 20) as u64 };
        let (ab, right, name) = end_answer_built(&w, &mut node, &lib, &obj, &on, &tk, &coin(xk(&f), 5)).expect("its answer built");
        assert_eq!((right, name), (false, "KpfBiAnswerCloseBehind"));
        let asg = ab.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&asg.tx, &asg.entries).is_ok(), "point 0 answered WRONG, taken");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review IR26-4: a row named at another place than its leg's is opened by its own chain. B's close of B on a position
    /// of one leg behind a reserve, its trace two rows: a row made of a leg of B's own, then the trace's row (the root).
    /// The chain check names the second row, which the position's chain opens with the seed and leg 1, and which is wrong
    /// by it (its row before is not that chain's). Before, the loop opened row i by its place, leg i: a row past the legs
    /// was "no row of the statement", and a dead end's dispute of it went to point 0, which lapsed. Now its answer is built
    /// WRONG and taken by the engine; the end itself is WRONG at point 0 (its count is not the rows').
    #[test]
    fn ir26_4_a_row_is_opened_by_its_chain() {
        let (a, b, f) = (kp(1), kp(2), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &f] {
            keys.add_keypair(*k);
        }
        let market = CMarket::testnet(Hash::from_bytes([0x53; 32]).as_bytes(), [0xc0; 32]);
        let (g, lib) = tb::bilateral_lib_genesis(1, 13 * KAS as u64, None, payer(xk(&f), &[coin(xk(&f), 1)])).expect("a library");
        let gs = g.sign(&keys).expect("signed");
        let scripts = tb::bilateral_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).expect("a script");
        let terms = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t: terms, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let r = ei::reserve_opened(terms, xk(&a), 300 * KAS, 1_000).seeded(&[0x31; 32], &tpl.committee);
        let long = EitherOrder { tpl: tpl.hash(), owner: xk(&a), sid: r.sid, direction: 21, left: 10 * 100_000_000, price: P10, margin: ei::BEHIND_LEAST, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let short = EitherOrder { owner: xk(&b), sid: ei::NONE, direction: 22, margin: 20 * KAS, ..long };
        let x = ei::either_match(&tpl, &long, ei::BEHIND_LEAST, &short, 20 * KAS, 10 * 100_000_000, P10).expect("a match").position;
        let id = Hash::from_bytes([0x86; 32]);
        let p_on = OLive { value: x.pot() as u64, s: x.clone(), id: Some(id), op: op(610), daa: 6_000 };
        let (right, tk, e) = x.ends_by(KIND_POSITION_CLOSE, SIDE_B, &[P10], T0, p_on.value as i64).expect("a close");
        let own = kpf_protocol::cross::XLeg { market: [0x77; 32], committee: [0x7b; 32], ..x.x.legs[0] };
        let made = kpf_protocol::thin::row_after(&kpf_protocol::thin::Row::ZERO, &own, P10, false);
        let tk = PosWithdraw { rows: vec![made, tk.rows[0]], ..tk };
        let st = Statement { arg: tk.arg(), ..right };
        let bt = eb::state_behind(&lib, &p_on, &script("KpfBiStateBehind"), &st, &tk.said(), e.note.side, e.note.asked, payer(xk(&b), &[coin(xk(&b), 2)])).expect("built");
        let sg = bt.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "KpfBiStateBehind takes the close of two rows");
        let on = x.bound_by(KIND_POSITION_CLOSE, SIDE_B, T0, &xk(&b));
        assert_eq!(on.wrong_row(KIND_POSITION_CLOSE, &tk, &xk(&b), T0), Some(3), "the chain check names row 2, past the one leg");
        let dir = std::env::temp_dir().join(format!("kpf-bwatch-either-ir26-4-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let w = Watch { me: vec![xk(&a)], jobs: vec!["keep", "watch"], funder: xk(&f), ..Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, &dir, true) };
        let (pt, why) = judged(&w, &on, &st, &tk).expect("judged, no panic").expect("WRONG");
        assert_eq!(pt, 0, "its end WRONG: {why}");
        for n in ["KpfStmtDisputeOpen", "KpfBiAnswerCloseBehind", "KpfStmtAnswerRow"] {
            w.rt.copies.borrow_mut().insert((lib, n), (w.rt.round.get(), script(n)));
        }
        let o = &sg.tx.outputs[0];
        let stmt = OLive { s: st, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: (T0 + 10) as u64 };
        let (db, q) = tb::bilateral_point(&lib, &stmt, &script("KpfStmtDisputePoint"), xk(&f), 3, payer(xk(&f), &[coin(xk(&f), 4)])).expect("a dispute of row 2");
        let ds = db.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&ds.tx, &ds.entries).is_ok(), "the dispute is taken");
        let o = &ds.tx.outputs[0];
        let obj = OLive { s: q, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: ds.tx.id(), index: 0 }, daa: (T0 + 20) as u64 };
        let mut node: N = None;
        let (ab, right, name) = row_answer_built(&w, &mut node, &lib, &obj, &on, &tk, 3, &coin(xk(&f), 5)).expect("row 2's answer built, opened by its chain");
        assert_eq!((right, name), (false, "KpfStmtAnswerRow"));
        let asg = ab.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&asg.tx, &asg.entries).is_ok(), "row 2 answered WRONG, taken");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The owner's addition to a reserve of this form, by the 171 family's KpfBackedDeposit (review T39-5): taken by the
    /// engine, and read from its transaction as the reserve holding the amount more.
    #[test]
    fn the_owners_addition_is_read() {
        let (a, f) = (kp(1), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &f] {
            keys.add_keypair(*k);
        }
        let (g, lib) = tb::bilateral_lib_genesis(1, 13 * KAS as u64, None, payer(xk(&f), &[coin(xk(&f), 1)])).expect("a library");
        let gs = g.sign(&keys).expect("signed");
        let scripts = tb::bilateral_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).expect("a script");
        let terms = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let r = ei::reserve_opened(terms, xk(&a), 50 * KAS, 1_000).seeded(&[0x31; 32], &[0x53; 32]);
        let id = Hash::from_bytes([0x84; 32]);
        let r_on = OLive { value: r.held as u64, s: r, id: Some(id), op: op(700), daa: 6_000 };
        let (b, next) = kpf_protocol::thin_build::reserve_deposit(&lib, &r_on, &script("KpfBackedDeposit"), 5 * KAS, payer(xk(&a), &[coin(xk(&a), 2)])).expect("an addition");
        let sg = b.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "KpfBackedDeposit takes the owner's addition");
        let l = Loaded { f: crate::files::ObjFile { op: r_on.op, amount: r_on.value, daa: Some(6_000), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &r.hash()) }, lib, obj: BilateralObj::Either(EitherObj::Reserve { r, seed: [0x31; 32] }), v: serde_json::json!({}) };
        let made = made_of(&sg.tx, &l, &[], &[]).expect("its spender is read");
        assert!(matches!(&made[..], [(0, BilateralObj::Either(EitherObj::Reserve { r: x, .. }))] if *x == next && x.held == 55 * KAS), "the reserve with 5 KAS more: {made:?}");
    }

    /// A mark (docs/DESIGN-MARK-LIVE.md, step 1), read from the chain: A behind its reserve long 10 at 10 (the reserve
    /// holding the leg), B short in the position with 20 KAS. B marks at 8: the statement is read from the transaction
    /// (no note, its one output flag 3); its apply with A's reserve, taken by the engine, is read from either object it
    /// spent (the position marked at output 0, the reserve after at output 2); and the give-back after the grid step,
    /// from the statement (the position again, B's time t0 + 701).
    #[test]
    fn a_mark_its_apply_and_its_give_back_are_read() {
        let (a, b, f) = (kp(1), kp(2), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &f] {
            keys.add_keypair(*k);
        }
        let market = CMarket::testnet(Hash::from_bytes([0x53; 32]).as_bytes(), [0xc0; 32]);
        let (g, lib) = tb::bilateral_lib_genesis(1, 13 * KAS as u64, None, payer(xk(&f), &[coin(xk(&f), 1)])).expect("a library");
        let gs = g.sign(&keys).expect("signed");
        let scripts = tb::bilateral_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).expect("a script");
        let terms = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t: terms, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let r0 = ei::reserve_opened(terms, xk(&a), 300 * KAS, 1_000).seeded(&[0x31; 32], &tpl.committee);
        let n = 10 * 100_000_000;
        let long = EitherOrder { tpl: tpl.hash(), owner: xk(&a), sid: r0.sid, direction: 21, left: n, price: P10, margin: ei::BEHIND_LEAST, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let short = EitherOrder { owner: xk(&b), sid: ei::NONE, direction: 22, margin: 20 * KAS, ..long };
        let x = ei::either_match(&tpl, &long, ei::BEHIND_LEAST, &short, 20 * KAS, n, P10).expect("a match").position;
        let r = ei::take(&r0, SIDE_A, &tpl.leg(n, P10), 0).expect("A's reserve takes the leg");
        let id = Hash::from_bytes([0x84; 32]);
        let p_on = OLive { value: x.pot() as u64, s: x.clone(), id: Some(id), op: op(800), daa: 6_000 };
        let r_on = OLive { value: (r.held + kpf_protocol::reserve::RESERVE_CARRIER) as u64, s: r, id: Some(id), op: op(801), daa: 6_000 };
        let (sb, st, tk, m) = eb::mark_behind(&lib, &p_on, &script("KpfBiStateBehind"), SIDE_B, 0, 8 * P10 / 10, T0, None, payer(xk(&b), &[coin(xk(&b), 2)])).expect("B's mark");
        assert_eq!(m.gain, 20 * KAS);
        let ss = sb.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&ss.tx, &ss.entries).is_ok(), "the mark is stated");
        let lp = Loaded { f: crate::files::ObjFile { op: p_on.op, amount: p_on.value, daa: Some(6_000), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &x.hash()) }, lib, obj: BilateralObj::Either(EitherObj::Position(x.clone())), v: serde_json::json!({}) };
        let made = made_of(&ss.tx, &lp, &[], &[]).expect("the mark is read");
        let on = match &made[..] {
            [(0, BilateralObj::Either(EitherObj::Statement { on, st: read, note, .. }))] if *read == st && *note == ei::NO_NOTE && read.outs.is_mark() => on.clone(),
            o => panic!("the mark at output 0, with no note, not {o:?}"),
        };
        // Its apply, read from the statement and from the reserve.
        let o = &ss.tx.outputs[0];
        let stmt = OLive { s: st, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: ss.tx.id(), index: 0 }, daa: (T0 + 10) as u64 };
        let (ab, ma) = eb::apply_mark_behind(&lib, &stmt, &on, &tk, &r_on, &script("KpfBiApplyWithdrawBehind"), payer(xk(&f), &[coin(xk(&f), 3)])).expect("its apply");
        assert!(ma.whole, "{:?}", ma.why);
        let asg = ab.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&asg.tx, &asg.entries).is_ok(), "the apply is taken");
        let ls = Loaded { f: crate::files::ObjFile { op: stmt.op, amount: stmt.value, daa: Some(stmt.daa), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &st.hash()) }, lib, obj: BilateralObj::Either(EitherObj::Statement { on: on.clone(), st, said: tk.said(), note: ei::NO_NOTE }), v: serde_json::json!({}) };
        let lr = Loaded { f: crate::files::ObjFile { op: r_on.op, amount: r_on.value, daa: Some(6_000), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &r.hash()) }, lib, obj: BilateralObj::Either(EitherObj::Reserve { r, seed: [0x31; 32] }), v: serde_json::json!({}) };
        for (what, l, other) in [("the statement", &ls, &lr), ("the reserve", &lr, &ls)] {
            let made = made_of(&asg.tx, l, &[other], &[]).unwrap_or_else(|e| panic!("the apply read from {what}: {e}"));
            assert!(made.iter().any(|(i, o)| *i == 0 && *o == BilateralObj::Either(EitherObj::Position(ma.position.clone()))), "{what}: the position marked: {made:?}");
            assert!(made.iter().any(|(i, o)| *i == 2 && *o == BilateralObj::Either(EitherObj::Reserve { r: ma.reserve, seed: [0x31; 32] })), "{what}: the reserve after: {made:?}");
        }
        // The give-back after the grid step, read from the statement.
        let bb = eb::give_back_mark(&lib, &stmt, &on, &tk, &script("KpfBiGiveBackBehind"), xk(&f), payer(xk(&f), &[coin(xk(&f), 4)])).expect("a give-back");
        let bsg = bb.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&bsg.tx, &bsg.entries).is_ok(), "the give-back is taken");
        let made = made_of(&bsg.tx, &ls, &[], &[]).expect("the give-back is read");
        let back = ei::mark_given_back(&on, SIDE_B, T0);
        assert_eq!(back.x.b_cooldown, T0 + 701);
        assert!(matches!(&made[..], [(0, BilateralObj::Either(EitherObj::Position(p)))] if *p == back), "{made:?}");
    }

    /// Review IR22-4: a part through a side's ticket, given back, is rebuilt at the stater's place. A long 10 at 10 behind
    /// its reserve, B short in the position with 20 KAS; B's ticket keeps 5 units above 10.5. The part at 11 is stated by A's
    /// key (the counterparty: its own time written) and, apart, by a stranger F (no time written); each stands past its
    /// grid step and is given back by anyone. Read from the statement, the give-back writes A's time t0 + 701 where A
    /// stated it and the position as it was bound where F did: as built, the Indexer's candidate wrote B's time (the side
    /// said), which hashes to no output, and the given-back position was rebuilt by nobody.
    #[test]
    fn ir22_4_a_ticket_part_given_back_is_read_at_the_staters_place() {
        let (a, b, f) = (kp(1), kp(2), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &f] {
            keys.add_keypair(*k);
        }
        let market = CMarket::testnet(Hash::from_bytes([0x53; 32]).as_bytes(), [0xc0; 32]);
        let (g, lib) = tb::bilateral_lib_genesis(1, 13 * KAS as u64, None, payer(xk(&f), &[coin(xk(&f), 1)])).expect("a library");
        let gs = g.sign(&keys).expect("signed");
        let scripts = tb::bilateral_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).expect("a script");
        let terms = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t: terms, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let r0 = ei::reserve_opened(terms, xk(&a), 300 * KAS, 1_000).seeded(&[0x31; 32], &tpl.committee);
        let n = 10 * 100_000_000;
        let long = EitherOrder { tpl: tpl.hash(), owner: xk(&a), sid: r0.sid, direction: 21, left: n, price: P10, margin: ei::BEHIND_LEAST, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let short = EitherOrder { owner: xk(&b), sid: ei::NONE, direction: 22, margin: 20 * KAS, ..long };
        let x = ei::either_match(&tpl, &long, ei::BEHIND_LEAST, &short, 20 * KAS, n, P10).expect("a match").position;
        let r = ei::take(&r0, SIDE_A, &tpl.leg(n, P10), 0).expect("A's reserve takes the leg");
        let id = Hash::from_bytes([0x86; 32]);
        let p_on = OLive { value: x.pot() as u64, s: x.clone(), id: Some(id), op: op(820), daa: 6_000 };
        let r_on = OLive { value: (r.held + kpf_protocol::reserve::RESERVE_CARRIER) as u64, s: r, id: Some(id), op: op(821), daa: 6_000 };
        let (keep_hi, hi) = (5 * 100_000_000, 105 * P10 / 100);
        let hu = kpf_protocol::exit::ticket_h_249(&x, SIDE_B, 1, 0, keep_hi).expect("the ticket's h");
        let note = kpf_protocol::exit::ExitNote { hu, key: xk(&b), side: SIDE_B, lo: 0, hi, after: 0, expiry: 0, fee: 20_000_000, k: 1, keep_lo: 0, keep_hi };
        let nt = OLive { s: note, value: kpf_protocol::exit::TICKET_VALUE_DEFAULT as u64, id: Some(id), op: op(822), daa: 6_000 };
        let x11 = 11 * P10 / 10;
        for (who, by, k) in [("the counterparty A", &a, 10u32), ("a stranger F", &f, 20u32)] {
            let shown = x.mark_shows(SIDE_B, x11, T0, p_on.value as i64).map(|_| &r_on);
            let (sb, st, tk, _) = eb::ticket_part_behind(&lib, &p_on, &nt, &script("KpfBiStateBehind"), SIDE_B, x11, T0, xk(by), shown, payer(xk(by), &[coin(xk(by), k)])).unwrap_or_else(|x| panic!("{who}: the part: {x}"));
            let ss = sb.sign(&keys).expect("signed");
            assert!(kpf_protocol::verify::verify(&ss.tx, &ss.entries).is_ok(), "{who}: the part is stated");
            let on = x.bound_by(kpf_protocol::bilateral::KIND_POSITION_WITHDRAW, SIDE_B, T0, &xk(by));
            let o = &ss.tx.outputs[0];
            let stmt = OLive { s: st, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: ss.tx.id(), index: 0 }, daa: (T0 + 10) as u64 };
            let bb = eb::give_back_mark(&lib, &stmt, &on, &tk, &script("KpfBiGiveBackBehind"), xk(&f), payer(xk(&f), &[coin(xk(&f), k + 1)])).expect("a give-back");
            let bsg = bb.sign(&keys).expect("signed");
            assert!(kpf_protocol::verify::verify(&bsg.tx, &bsg.entries).is_ok(), "{who}: the give-back is taken");
            let ls = Loaded { f: crate::files::ObjFile { op: stmt.op, amount: stmt.value, daa: Some(stmt.daa), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &st.hash()) }, lib, obj: BilateralObj::Either(EitherObj::Statement { on: on.clone(), st, said: tk.said(), note: ei::NO_NOTE }), v: serde_json::json!({}) };
            let made = made_of(&bsg.tx, &ls, &[], &[]).unwrap_or_else(|x| panic!("{who}: the give-back is read: {x}"));
            let back = ei::mark_given_back_by(&on, &xk(by), T0);
            assert_eq!(back.x.b_cooldown, on.x.b_cooldown, "{who}: B's time as it was bound");
            assert!(matches!(&made[..], [(0, BilateralObj::Either(EitherObj::Position(p)))] if *p == back), "{who}: the position given back at the stater's place: {made:?}");
        }
    }

    /// A mark of both sides behind and its apply, read (docs/DESIGN-MARK-LIVE.md, "As built, step 3: both sides
    /// behind"): A behind RA long 10 at 10, B behind RB short. A marks at 12 (RB shown and written again: 20 is beyond
    /// what the position holds); the statement is read from the position. Its apply beside the companion, taken by the
    /// engine, is read from each of the three objects it spent (the statement, RB the paying reserve, RA the receiving
    /// one): each rebuilds every output under the id, the position marked at 0, RB after at 2 and RA after at 4.
    #[test]
    fn a_mark_of_both_behind_and_its_apply_are_read() {
        let (a, b, f) = (kp(1), kp(2), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &f] {
            keys.add_keypair(*k);
        }
        let market = CMarket::testnet(Hash::from_bytes([0x53; 32]).as_bytes(), [0xc0; 32]);
        let (g, lib) = tb::bilateral_lib_genesis(1, 13 * KAS as u64, None, payer(xk(&f), &[coin(xk(&f), 1)])).expect("a library");
        let gs = g.sign(&keys).expect("signed");
        let scripts = tb::bilateral_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).expect("a script");
        let terms = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t: terms, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let ra0 = ei::reserve_opened(terms, xk(&a), 300 * KAS, 1_000).seeded(&[0x31; 32], &tpl.committee);
        let rb0 = ei::reserve_opened(terms, xk(&b), 300 * KAS, 1_000).seeded(&[0x32; 32], &tpl.committee);
        let n = 10 * 100_000_000;
        let long = EitherOrder { tpl: tpl.hash(), owner: xk(&a), sid: ra0.sid, direction: 21, left: n, price: P10, margin: ei::BEHIND_LEAST, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let short = EitherOrder { owner: xk(&b), sid: rb0.sid, direction: 22, ..long };
        let x = ei::either_match(&tpl, &long, ei::BEHIND_LEAST, &short, ei::BEHIND_LEAST, n, P10).expect("a match").position;
        assert!(x.mark_both());
        let ra = ei::take(&ra0, SIDE_A, &tpl.leg(n, P10), 0).expect("A's reserve takes the leg");
        let rb = ei::take(&rb0, SIDE_B, &tpl.leg(n, P10), 0).expect("B's reserve takes the leg");
        let id = Hash::from_bytes([0x85; 32]);
        let p_on = OLive { value: x.pot() as u64, s: x.clone(), id: Some(id), op: op(810), daa: 6_000 };
        let ra_on = OLive { value: (ra.held + kpf_protocol::reserve::RESERVE_CARRIER) as u64, s: ra, id: Some(id), op: op(811), daa: 6_000 };
        let rb_on = OLive { value: (rb.held + kpf_protocol::reserve::RESERVE_CARRIER) as u64, s: rb, id: Some(id), op: op(812), daa: 6_000 };
        let x12 = 12 * P10 / 10;
        assert_eq!(x.mark_shows(SIDE_A, x12, T0, p_on.value as i64), Some(SIDE_B));
        let (sb, st, tk, m) = eb::mark_behind(&lib, &p_on, &script("KpfBiStateBehind"), SIDE_A, 0, x12, T0, Some(&rb_on), payer(xk(&a), &[coin(xk(&a), 2)])).expect("A's mark");
        assert_eq!((m.gain, m.behind), (20 * KAS, SIDE_B));
        let ss = sb.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&ss.tx, &ss.entries).is_ok(), "the mark is stated");
        let lp = Loaded { f: crate::files::ObjFile { op: p_on.op, amount: p_on.value, daa: Some(6_000), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &x.hash()) }, lib, obj: BilateralObj::Either(EitherObj::Position(x.clone())), v: serde_json::json!({}) };
        let made = made_of(&ss.tx, &lp, &[], &[]).expect("the mark is read");
        let on = made.iter().find_map(|(i, o)| match o {
            BilateralObj::Either(EitherObj::Statement { on, st: read, .. }) if *i == 0 && *read == st => Some(on.clone()),
            _ => None,
        }).expect("the mark at output 0");
        // RB as the statement wrote it again.
        let at = ss.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&lib, &rb.hash())).expect("RB written again");
        let rb_on = OLive { op: TransactionOutpoint { transaction_id: ss.tx.id(), index: at as u32 }, value: ss.tx.outputs[at].value, daa: (T0 + 10) as u64, ..rb_on };
        let o = &ss.tx.outputs[0];
        let stmt = OLive { s: st, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: ss.tx.id(), index: 0 }, daa: (T0 + 10) as u64 };
        let (ab, mb) = eb::apply_mark_both(&lib, &stmt, &on, &tk, &ra_on, &rb_on, &script("KpfBiApplyWithdrawBehind"), &script("KpfResSettleBilateral"), payer(xk(&f), &[coin(xk(&f), 3)])).expect("its apply");
        assert!(mb.ma.whole, "{:?}", mb.ma.why);
        let asg = ab.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&asg.tx, &asg.entries).is_ok(), "the apply is taken");
        let loaded = |o: &OLive<Reserve>, seed: [u8; 32]| Loaded { f: crate::files::ObjFile { op: o.op, amount: o.value, daa: Some(o.daa), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &o.s.hash()) }, lib, obj: BilateralObj::Either(EitherObj::Reserve { r: o.s, seed }), v: serde_json::json!({}) };
        let ls = Loaded { f: crate::files::ObjFile { op: stmt.op, amount: stmt.value, daa: Some(stmt.daa), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &st.hash()) }, lib, obj: BilateralObj::Either(EitherObj::Statement { on: on.clone(), st, said: tk.said(), note: ei::NO_NOTE }), v: serde_json::json!({}) };
        let (la, lb) = (loaded(&ra_on, [0x31; 32]), loaded(&rb_on, [0x32; 32]));
        for (what, l, others) in [("the statement", &ls, [&la, &lb]), ("RB, the paying reserve", &lb, [&ls, &la]), ("RA, the receiving reserve", &la, [&ls, &lb])] {
            let made = made_of(&asg.tx, l, &others, &[]).unwrap_or_else(|e| panic!("the apply read from {what}: {e}"));
            assert!(made.iter().any(|(i, o)| *i == 0 && *o == BilateralObj::Either(EitherObj::Position(mb.ma.position.clone()))), "{what}: the position marked: {made:?}");
            assert!(made.iter().any(|(i, o)| *i == 2 && *o == BilateralObj::Either(EitherObj::Reserve { r: mb.ma.reserve, seed: [0x32; 32] })), "{what}: RB after: {made:?}");
            assert!(made.iter().any(|(i, o)| *i == 4 && *o == BilateralObj::Either(EitherObj::Reserve { r: mb.settled, seed: [0x31; 32] })), "{what}: RA after: {made:?}");
        }
    }

    /// A mark of both sides behind that lost (review IR17-1): B states a mark at 20 where the market is at 10, so B's own
    /// reserve would pay A's 100 KAS. `KpfBiStateBehind` takes it (a mark asks nothing where the stater lost, and its bond is
    /// the position's own bound alone: 1 KAS), and undisputed its apply would move the coins (the class of
    /// docs/DESIGN-RESERVE-EITHER-SIDE.md 5.4, said in docs/DESIGN-MARK-LIVE.md 4.1 and M2). The loop of the other side
    /// disputes it: the position is its key's and the statement is not its own, the statement is read from the
    /// transaction, its end (point 0) is judged WRONG whatever its price, an end is not held to `--bond-max`, and the dispute
    /// with the answer chained on it are taken by the engine: the position again.
    #[test]
    fn a_lost_mark_of_both_behind_is_judged_wrong_and_its_dispute_answered_wrong() {
        let (a, b, f) = (kp(1), kp(2), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &f] {
            keys.add_keypair(*k);
        }
        let market = CMarket::testnet(Hash::from_bytes([0x53; 32]).as_bytes(), [0xc0; 32]);
        let (g, lib) = tb::bilateral_lib_genesis(1, 13 * KAS as u64, None, payer(xk(&f), &[coin(xk(&f), 1)])).expect("a library");
        let gs = g.sign(&keys).expect("signed");
        let scripts = tb::bilateral_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).expect("a script");
        let terms = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t: terms, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let ra0 = ei::reserve_opened(terms, xk(&a), 200 * KAS, 1_000).seeded(&[0x31; 32], &tpl.committee);
        let rb0 = ei::reserve_opened(terms, xk(&b), 200 * KAS, 1_000).seeded(&[0x32; 32], &tpl.committee);
        let n = 10 * 100_000_000;
        let long = EitherOrder { tpl: tpl.hash(), owner: xk(&a), sid: ra0.sid, direction: 21, left: n, price: P10, margin: ei::BEHIND_LEAST, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let short = EitherOrder { owner: xk(&b), sid: rb0.sid, direction: 22, ..long };
        let x = ei::either_match(&tpl, &long, ei::BEHIND_LEAST, &short, ei::BEHIND_LEAST, n, P10).expect("a match").position;
        assert!(x.mark_both());
        let id = Hash::from_bytes([0x86; 32]);
        let p_on = OLive { value: x.pot() as u64, s: x.clone(), id: Some(id), op: op(820), daa: 6_000 };
        // B's mark at 20, stated by hand: the model states none (a side behind marks only a gain).
        let lie = 2 * P10;
        assert!(x.marked_by(SIDE_B, 0, lie, T0, p_on.value as i64, None).is_err(), "the model states no mark of a side that lost");
        let row = x.x.trace_without_at(&[lie], 0, T0)[0];
        assert_eq!(row.gain, 100 * KAS, "A's gain at 20: B lost 100");
        let tk = PosWithdraw { side: SIDE_B, amount: 0, rows: vec![row], skip: 0, leave: None };
        let held = p_on.value as i64;
        let bound = x.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0);
        let m = bound.mark_next(SIDE_B, 0, &tk.rows, held).expect("a mark's position");
        let (asked, stater_key) = (m.gain.max(0), xk(&b));
        let bond = x.bond_of_end_shown(KIND_POSITION_WITHDRAW, SIDE_B, m.behind, asked, &stater_key, None);
        assert_eq!((asked, bond), (0, KAS), "it asks nothing, and its bond is the position's own bound: 1 KAS against 100 moved");
        let st = Statement { position: bound.hash(), dispute_period: x.x.dispute_period, max_delay: x.x.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0: T0, arg: tk.arg(), outs: bound.mark_outs(&m, &tk.rows[0].h), bond, stater_key, held };
        let sb = eb::state_behind_shown(&lib, &p_on, &script("KpfBiStateBehind"), &st, &tk.said(), m.behind, asked, None, payer(xk(&b), &[coin(xk(&b), 2)])).expect("built");
        let ss = sb.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&ss.tx, &ss.entries).is_ok(), "KpfBiStateBehind takes B's mark of its own loss");
        // The reader: the statement, from the position.
        let lp = Loaded { f: crate::files::ObjFile { op: p_on.op, amount: p_on.value, daa: Some(6_000), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &x.hash()) }, lib, obj: BilateralObj::Either(EitherObj::Position(x.clone())), v: serde_json::json!({}) };
        let made = made_of(&ss.tx, &lp, &[], &[]).expect("the mark is read");
        let on = made.iter().find_map(|(i, o)| match o {
            BilateralObj::Either(EitherObj::Statement { on, st: read, .. }) if *i == 0 && *read == st => Some(on.clone()),
            _ => None,
        }).expect("the mark at output 0");
        // A's loop (its key watched, the funder another key's): the position is its own, the statement is not, so the loop
        // judges it; its end is WRONG (point 0), which no `--bond-max` holds back.
        let w = Watch { me: vec![xk(&a)], funder: xk(&f), ..Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, Path::new("."), true) };
        assert!(ours(&w, &on.x) && !(w.me.contains(&st.stater_key) || st.stater_key == w.funder), "A's loop judges B's statement");
        let (pt, why) = judged(&w, &on, &st, &tk).expect("judged").expect("WRONG");
        assert_eq!(pt, 0, "{why}");
        assert!(over_bond_max(&w, pt, st.bond).is_none(), "an end is not held to --bond-max");
        // Its dispute and the answer chained on it, at the engine: WRONG, the position again.
        let o = &ss.tx.outputs[0];
        let stmt = OLive { s: st, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: ss.tx.id(), index: 0 }, daa: (T0 + 10) as u64 };
        let (db, q) = tb::bilateral_point(&lib, &stmt, &script("KpfStmtDisputePoint"), xk(&f), pt, payer(xk(&f), &[coin(xk(&f), 3)])).expect("a dispute");
        let ds = db.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&ds.tx, &ds.entries).is_ok(), "the dispute is taken");
        let o = &ds.tx.outputs[0];
        let obj = OLive { s: q, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: ds.tx.id(), index: 0 }, daa: (T0 + 20) as u64 };
        let (ab, verdict) = eb::answer_withdraw_behind(&lib, &obj, &on, &tk, &script("KpfBiAnswerWithdrawBehind"), xk(&f), payer(xk(&f), &[coin(xk(&f), 4)]), None).expect("an answer");
        assert!(!verdict, "the end is answered WRONG");
        let asg = ab.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&asg.tx, &asg.entries).is_ok(), "the answer is taken");
        assert!(asg.tx.outputs.iter().any(|o| o.script_public_key == hash_spk(&lib, &on.hash())), "the position again");
    }

    /// When the loop applies a statement that stood (docs/DESIGN-MARK-LIVE.md, "As built, merged with P_PRICE"): a mark
    /// that stood in time, its landing and a period, its stater's loop at once and another's within a period after; a
    /// mark standing again late (its price answered 1,700 DAA after its dispute, which P_PRICE lets come), its stater's
    /// loop at its landing, before anyone may give it back a grid step later (it was a period later, past the step); a
    /// close standing again late, a period after its landing, as before.
    #[test]
    fn a_mark_standing_again_late_is_applied_before_its_grid_step() {
        let salt = [0x5a; 32];
        let st = |kind| Statement { position: [7; 32], dispute_period: 600, max_delay: 100, kind, t0: T0, arg: [1; 32], outs: Outs::of(&[Out { key: false, to: [3; 32], value: 1 }]).expect("an entry"), bond: KAS, stater_key: [2; 32], held: 10 * KAS };
        let mark = st(kpf_protocol::bilateral::KIND_POSITION_WITHDRAW);
        assert_eq!(apply_from(&salt, &mark, T0 + 10, true), T0 + 610);
        let theirs = apply_from(&salt, &mark, T0 + 10, false);
        assert!((T0 + 610..T0 + 1_210).contains(&theirs), "{theirs}");
        let late = T0 + 20 + 1_700;
        assert!(late >= mark.last_dispute() && late < T0 + 20 + kpf_protocol::thin::P_PRICE, "answered after the period, before P_PRICE");
        let again = mark.again();
        // (Decision 201 of docs/DESIGN-STAKE-CAP.md: a dispute period after it stood again, whenever it was answered.)
        assert_eq!(ei::mark_first(&again, late), late + 600);
        assert_eq!(apply_from(&salt, &again, late, true), late + 600, "its stater's loop applies it a dispute period after it stood again");
        assert!(apply_from(&salt, &again, late, true) < ei::mark_first(&again, late) + ei::MARK_STANDS_DAA, "before anyone may give it back");
        let close = st(KIND_POSITION_CLOSE).again();
        assert_eq!(apply_from(&salt, &close, late, true), late + 600, "a close as before");
    }

    /// A merge of two positions with a side behind (the second turned) and a net of the one position, built and taken
    /// by the engine, each read from its transaction by the chain's readers: the one position; the position after and
    /// the note of the two pieces.
    #[test]
    fn a_merge_and_a_net_are_read() {
        let (a, b, f) = (kp(1), kp(2), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &f] {
            keys.add_keypair(*k);
        }
        let market = CMarket::testnet(Hash::from_bytes([0x53; 32]).as_bytes(), [0xc0; 32]);
        let (g, lib) = tb::bilateral_lib_genesis(1, 13 * KAS as u64, None, payer(xk(&f), &[KeyUtxo { amount: 3_000 * KAS as u64, ..coin(xk(&f), 1) }])).expect("a library");
        let gs = g.sign(&keys).expect("signed");
        let scripts = tb::bilateral_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).expect("a script");
        let terms = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t: terms, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let r = ei::reserve_opened(terms, xk(&a), 300 * KAS, 1_000).seeded(&[0x31; 32], &tpl.committee);
        let order = |owner: [u8; 32], sid: [u8; 32], direction: i64, margin: i64, n: i64, x: i64| EitherOrder { tpl: tpl.hash(), owner, sid, direction, left: n, price: x, margin, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let (u, p12) = (100_000_000i64, P10 * 12 / 10);
        let x1 = ei::either_match(&tpl, &order(xk(&a), r.sid, 21, ei::BEHIND_LEAST, 10 * u, P10), ei::BEHIND_LEAST, &order(xk(&b), ei::NONE, 22, 30 * KAS, 10 * u, P10), 30 * KAS, 10 * u, P10).expect("a match").position;
        let x2 = ei::either_match(&tpl, &order(xk(&b), ei::NONE, 21, 30 * KAS, 8 * u, p12), 30 * KAS, &order(xk(&a), r.sid, 22, ei::BEHIND_LEAST, 8 * u, p12), ei::BEHIND_LEAST, 8 * u, p12).expect("a match").position;
        let id = Hash::from_bytes([0x84; 32]);
        let on = |x: &Either, n: u32, daa: u64, value: u64| OLive { value, s: x.clone(), id: Some(id), op: op(n), daa };
        let loaded = |o: &OLive<Either>| Loaded { f: crate::files::ObjFile { op: o.op, amount: o.value, daa: Some(o.daa), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &o.s.hash()) }, lib, obj: BilateralObj::Either(EitherObj::Position(o.s.clone())), v: serde_json::json!({}) };
        let (o1, o2) = (on(&x1, 600, 6_000, x1.pot() as u64), on(&x2, 601, 6_000, x2.pot() as u64));
        let (bm, one) = eb::merge_behind(&lib, &o1, &o2, &script("KpfBiMergeBehind"), ei::By::Nobody, payer(xk(&f), &[coin(xk(&f), 2)])).expect("a merge");
        let sg = bm.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "the merge is taken");
        assert_eq!((one.x.legs.len(), one.x.legs[1].dir, one.x.b_margin), (2, kpf_protocol::state::SHORT, 60 * KAS));
        let made = made_of(&sg.tx, &loaded(&o1), &[&loaded(&o2)], &[]).expect("its spender is read");
        assert!(made.iter().any(|(_, o)| matches!(o, BilateralObj::Either(EitherObj::Position(p)) if *p == one)), "the one position: {made:?}");
        let o3 = on(&one, 602, 6_100, o1.value + o2.value - ei::BEHIND_LEAST as u64);
        let (bn, after, note, _) = eb::net_behind(&lib, &o3, &script("KpfBiNetBehind"), 0, 1, ei::By::Nobody, payer(xk(&f), &[KeyUtxo { daa: 6_400, ..coin(xk(&f), 3) }])).expect("a net");
        let sn = bn.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&sn.tx, &sn.entries).is_ok(), "the net is taken");
        assert_eq!((note.asked, after.x.b_margin, after.x.legs.len()), (0, 44 * KAS, 1), "A gains 16 KAS, from B's margin; one leg left");
        let made = made_of(&sn.tx, &loaded(&o3), &[], &[]).expect("its spender is read");
        let pieces = one.net_pieces(0, 1).unwrap().to_vec();
        assert!(made.iter().any(|(_, o)| matches!(o, BilateralObj::Either(EitherObj::Position(p)) if *p == after)), "the position after: {made:?}");
        assert!(made.iter().any(|(_, o)| matches!(o, BilateralObj::Either(EitherObj::Note { n, legs, .. }) if *n == note && *legs == pieces)), "the note of the pieces: {made:?}");
        assert_eq!(after.fixed(), after.x.fixed_hash(), "one leg left: the fixed part of one leg");
    }

    /// A hand-over of a side behind to a newcomer in the position, a hand-over of a side in the position to a newcomer in
    /// the position and a taking of an offered side, each built and taken by the engine and read from its transaction:
    /// the position after, the leaver behind's note. A newcomer behind a reserve is refused (rebuild D: the leaver closes,
    /// the newcomer enters by a match).
    #[test]
    fn hand_overs_and_a_taking_are_read() {
        let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &c, &f] {
            keys.add_keypair(*k);
        }
        let market = CMarket::testnet(Hash::from_bytes([0x53; 32]).as_bytes(), [0xc0; 32]);
        let (g, lib) = tb::bilateral_lib_genesis(1, 13 * KAS as u64, None, payer(xk(&f), &[KeyUtxo { amount: 3_000 * KAS as u64, ..coin(xk(&f), 1) }])).expect("a library");
        let gs = g.sign(&keys).expect("signed");
        let scripts = tb::bilateral_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).expect("a script");
        let terms = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t: terms, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let r = ei::reserve_opened(terms, xk(&a), 300 * KAS, 1_000).seeded(&[0x31; 32], &tpl.committee);
        let rb = ei::reserve_opened(terms, xk(&b), 300 * KAS, 1_000).seeded(&[0x33; 32], &tpl.committee);
        let long = EitherOrder { tpl: tpl.hash(), owner: xk(&a), sid: r.sid, direction: 21, left: 10 * 100_000_000, price: P10, margin: ei::BEHIND_LEAST, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let short = EitherOrder { owner: xk(&b), sid: rb.sid, direction: 22, ..long };
        let x = ei::either_match(&tpl, &long, ei::BEHIND_LEAST, &short, ei::BEHIND_LEAST, 10 * 100_000_000, P10).expect("a match").position;
        let id = Hash::from_bytes([0x84; 32]);
        let on = |x: &Either, n: u32, value: u64| OLive { value, s: x.clone(), id: Some(id), op: op(n), daa: 6_000 };
        let loaded = |o: &OLive<Either>| Loaded { f: crate::files::ObjFile { op: o.op, amount: o.value, daa: Some(o.daa), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &o.s.hash()) }, lib, obj: BilateralObj::Either(EitherObj::Position(o.s.clone())), v: serde_json::json!({}) };
        let p1 = on(&x, 600, x.pot() as u64);
        // (A newcomer behind its reserve is refused: rebuild D.)
        assert!(x.handed(SIDE_A, xk(&c), [0x77; 32], 0, 0, 6_000, 6_000, x.pot()).is_err(), "a newcomer behind a reserve is refused");
        // A's side, behind, to C in the position, who brings 30 KAS; A paid 2 KAS into its reserve, which is shown and
        // holds what its owner's withdrawal keeps. B, behind, signs.
        let r_on = OLive { value: (r.held + kpf_protocol::reserve::RESERVE_CARRIER) as u64, s: r, id: Some(id), op: op(605), daa: 6_000 };
        let (bh, h) = eb::hand_over_behind(&lib, &p1, &script(p1.s.hand_over_by(SIDE_A)), SIDE_A, xk(&c), Some(&r_on), 30 * KAS, 2 * KAS, 0, payer(xk(&c), &[coin(xk(&c), 2)])).expect("a hand-over");
        let sg = bh.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "the hand-over is taken");
        let lra = Loaded { f: crate::files::ObjFile { op: r_on.op, amount: r_on.value, daa: Some(6_000), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &r.hash()) }, lib, obj: BilateralObj::Either(EitherObj::Reserve { r, seed: [0x31; 32] }), v: serde_json::json!({}) };
        let made = made_of(&sg.tx, &loaded(&p1), &[&lra], &[]).expect("its spender is read, A's reserve of the folder written again");
        let (n, _) = h.note.expect("A's note");
        assert!(made.iter().any(|(_, o)| matches!(o, BilateralObj::Either(EitherObj::Position(p)) if *p == h.position)), "the position after: {made:?}");
        assert!(made.iter().any(|(_, o)| matches!(o, BilateralObj::Either(EitherObj::Note { n: m, legs, .. }) if *m == n && *legs == x.x.legs)), "A's note with the leg: {made:?}");
        // Side A, C's in the position, to A in the position: no backing changes.
        let p2 = on(&h.position, 602, h.value as u64);
        let (bh, h2) = eb::hand_over_behind(&lib, &p2, &script(p2.s.hand_over_by(SIDE_A)), SIDE_A, xk(&a), None, 0, 0, 0, payer(xk(&a), &[KeyUtxo { daa: 6_200, ..coin(xk(&a), 3) }])).expect("a hand-over");
        let sg = bh.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "the hand-over is taken");
        let made = made_of(&sg.tx, &loaded(&p2), &[], &[]).expect("its spender is read");
        assert!(made.iter().any(|(_, o)| matches!(o, BilateralObj::Either(EitherObj::Position(p)) if *p == h2.position)), "the position after: {made:?}");
        // Side A, in the position, offered and taken by C in the position.
        let p3 = on(&h2.position, 603, h2.value as u64);
        let o = p3.s.offered(SIDE_A, KAS, 0, ei::NONE, 0).expect("an offer");
        let note = OLive { value: o.least() as u64, s: o, id: Some(id), op: op(604), daa: 6_000 };
        let (bt, t) = eb::offer_take_behind(&lib, &p3, &note, &script(p3.s.offer_take_by(note.s.side)), xk(&c), None, KAS, payer(xk(&c), &[KeyUtxo { daa: 6_400, ..coin(xk(&c), 4) }])).expect("a taking");
        let st = bt.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&st.tx, &st.entries).is_ok(), "the taking is taken");
        let made = made_of(&st.tx, &loaded(&p3), &[], &[]).expect("its spender is read");
        assert!(made.iter().any(|(_, o)| matches!(o, BilateralObj::Either(EitherObj::Position(p)) if *p == t.position)), "the position after the taking: {made:?}");
    }

    /// A reserve of this form called by its note, anyone's close of one of its positions, the pay of a claim its share
    /// and a reserve brought back, each built and taken by the engine and read from its transaction: the reserve after
    /// the note it could not pay (called) and the claim; the statement of anyone's close (its stater the one it names)
    /// and the called reserve again; the reserve after the share; the reserve brought back.
    #[test]
    fn a_call_its_close_and_a_share_are_read() {
        let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &c, &f] {
            keys.add_keypair(*k);
        }
        let market = CMarket::testnet(Hash::from_bytes([0x53; 32]).as_bytes(), [0xc0; 32]);
        let (g, lib) = tb::bilateral_lib_genesis(1, 13 * KAS as u64, None, payer(xk(&f), &[KeyUtxo { amount: 3_000 * KAS as u64, ..coin(xk(&f), 1) }])).expect("a library");
        let gs = g.sign(&keys).expect("signed");
        let scripts = tb::bilateral_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| kpf_protocol::split::any(&scripts, n).expect("a script");
        let terms = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t: terms, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let r = ei::reserve_opened(terms, xk(&a), 12 * KAS, 1_000).seeded(&[0x31; 32], &tpl.committee);
        let long = EitherOrder { tpl: tpl.hash(), owner: xk(&a), sid: r.sid, direction: 21, left: 10 * 100_000_000, price: P10, margin: ei::BEHIND_LEAST, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let short = EitherOrder { owner: xk(&b), sid: ei::NONE, direction: 22, margin: 30 * KAS, ..long };
        let x = ei::either_match(&tpl, &long, ei::BEHIND_LEAST, &short, 30 * KAS, 10 * 100_000_000, P10).expect("a match").position;
        let r1 = ei::take(&r, SIDE_A, &x.x.legs[0], 0).expect("the take");
        let id = Hash::from_bytes([0x84; 32]);
        let file = |o: &BilateralObj, op_: TransactionOutpoint, amount: u64, h: [u8; 32]| Loaded { f: crate::files::ObjFile { op: op_, amount, daa: Some(6_000), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &h) }, lib, obj: o.clone(), v: serde_json::json!({}) };
        let r_on = OLive { value: (r1.held + kpf_protocol::reserve::RESERVE_CARRIER) as u64, s: r1, id: Some(id), op: op(700), daa: 6_000 };
        // A note of B's gain of 50 KAS (its end written by hand, as an end at 5 KAS writes it): A's reserve of 12 KAS
        // cannot pay it, and is called by it.
        let p5 = P10 / 2;
        // (Review IR5-3: B's close asks A's reserve more than the position holds: it shows that reserve.)
        let (_, _, en) = x.ends_by_shown(KIND_POSITION_CLOSE, SIDE_B, &[p5], T0, x.pot(), &r1).expect("B's close at 5");
        assert_eq!(en.note.asked, 50 * KAS);
        let n_on = OLive { value: en.note_value as u64, s: en.note, id: Some(id), op: op(701), daa: 6_000 };
        let (b1, ap) = eb::apply_behind(&lib, &r_on, &n_on, &x.x.legs, &script("KpfResApplyLeftBilateral"), payer(xk(&f), &[coin(xk(&f), 2)])).expect("the note applied");
        let s1 = b1.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&s1.tx, &s1.entries).is_ok(), "the note is taken");
        assert_eq!((ap.paid, ap.reserve.called), (5 * KAS, ei::CALLED), "the note it cannot pay calls it: its leg's floor paid at once (rebuild D)");
        let lr = file(&BilateralObj::Either(EitherObj::Reserve { r: r1, seed: [0x31; 32] }), r_on.op, r_on.value, r1.hash());
        let ln = file(&BilateralObj::Either(EitherObj::Note { n: en.note, legs: x.x.legs.clone(), fees: vec![] }), n_on.op, n_on.value, en.note.hash());
        let made = made_of(&s1.tx, &lr, &[&ln], &[]).expect("its spender is read");
        assert!(made.iter().any(|(_, o)| matches!(o, BilateralObj::Either(EitherObj::Reserve { r, .. }) if *r == ap.reserve && r.called != 0)), "the reserve called: {made:?}");
        let (claim, _) = ap.claim.expect("B's claim");
        assert!(made.iter().any(|(_, o)| matches!(o, BilateralObj::Either(EitherObj::Note { n, .. }) if *n == claim)), "the claim: {made:?}");
        // Anyone's close of A's side of a second position against the called reserve (B's position, as entered).
        let cr = ap.reserve;
        let cr_on = OLive { value: (cr.held + kpf_protocol::reserve::RESERVE_CARRIER) as u64, s: cr, id: Some(id), op: op(702), daa: 6_000 };
        let p_on = OLive { value: x.pot() as u64, s: x.clone(), id: Some(id), op: op(703), daa: 6_000 };
        let (b2, st, _, _) = eb::close_by_anyone(&lib, &p_on, &cr_on, &script("KpfBiStateBehind"), SIDE_A, &[p5], T0, xk(&c), payer(xk(&c), &[coin(xk(&c), 3)])).expect("anyone's close");
        let s2 = b2.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&s2.tx, &s2.entries).is_ok(), "anyone's close is taken");
        let lp = file(&BilateralObj::Either(EitherObj::Position(x.clone())), p_on.op, p_on.value, x.hash());
        let lc = file(&BilateralObj::Either(EitherObj::Reserve { r: cr, seed: [0x31; 32] }), cr_on.op, cr_on.value, cr.hash());
        let made = made_of(&s2.tx, &lp, &[&lc], &[]).expect("its spender is read");
        assert!(made.iter().any(|(_, o)| matches!(o, BilateralObj::Either(EitherObj::Statement { st: s, .. }) if *s == st && s.stater_key == xk(&c))), "the statement, its stater C: {made:?}");
        let made = made_of(&s2.tx, &lc, &[&lp], &[]).expect("its spender is read");
        assert!(made.iter().any(|(_, o)| matches!(o, BilateralObj::Either(EitherObj::Reserve { r, .. }) if *r == cr)), "the called reserve again: {made:?}");
        // The claim paid its share once no row has a unit (the reserve written by hand with its row empty).
        let er = Reserve { rows: r.rows, held: cr.held, owed: cr.owed, basis: cr.owed, called: cr.called, ..cr };
        let er_on = OLive { value: (er.held + kpf_protocol::reserve::RESERVE_CARRIER) as u64, s: er, id: Some(id), op: op(704), daa: 6_000 };
        let cl_on = OLive { value: kpf_protocol::reserve::NOTE_MIN as u64, s: claim, id: Some(id), op: op(705), daa: 6_000 };
        let (b3, sp) = eb::call_pay_behind(&lib, &er_on, &cl_on, &script("KpfResCallPayBilateral"), payer(xk(&f), &[coin(xk(&f), 4)])).expect("a share");
        let s3 = b3.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&s3.tx, &s3.entries).is_ok(), "the share is taken");
        assert_eq!(sp.paid, er.held, "all the reserve holds");
        let lr = file(&BilateralObj::Either(EitherObj::Reserve { r: er, seed: [0x31; 32] }), er_on.op, er_on.value, er.hash());
        let ln = file(&BilateralObj::Either(EitherObj::Note { n: claim, legs: vec![], fees: vec![] }), cl_on.op, cl_on.value, claim.hash());
        let made = made_of(&s3.tx, &lr, &[&ln], &[]).expect("its spender is read");
        assert!(made.iter().any(|(_, o)| matches!(o, BilateralObj::Either(EitherObj::Reserve { r, .. }) if *r == sp.reserve)), "the reserve after the share: {made:?}");
        // Brought back: the same reserve with its owner's 40 KAS more (written by hand), not called again by anyone.
        let rich = Reserve { held: cr.held + 40 * KAS, ..cr };
        let rich_on = OLive { value: (rich.held + kpf_protocol::reserve::RESERVE_CARRIER) as u64, s: rich, id: Some(id), op: op(706), daa: 6_000 };
        // (First its call's time written, which the script's last argument says: decision 381.)
        let (b3, dated) = eb::back_behind(&lib, &rich_on, &script("KpfResWithdrawBilateral"), payer(xk(&f), &[coin(xk(&f), 6)])).expect("the call's time");
        let s3 = b3.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&s3.tx, &s3.entries).is_ok() && dated.called == 6_000, "the call's time written");
        let lb = file(&BilateralObj::Either(EitherObj::Reserve { r: rich, seed: [0x31; 32] }), rich_on.op, rich_on.value, rich.hash());
        let made = made_of(&s3.tx, &lb, &[], &[]).expect("its spender is read");
        assert!(made.iter().any(|(_, o)| matches!(o, BilateralObj::Either(EitherObj::Reserve { r, .. }) if *r == dated)), "the reserve with its call's time: {made:?}");
        let (rich, rich_on) = (dated, OLive { s: dated, value: rich_on.value, id: rich_on.id, op: op(707), daa: 6_100 });
        let (b4, back) = eb::back_behind(&lib, &rich_on, &script("KpfResWithdrawBilateral"), payer(xk(&f), &[coin(xk(&f), 5)])).expect("brought back");
        let s4 = b4.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&s4.tx, &s4.entries).is_ok(), "the reserve brought back");
        let lb = file(&BilateralObj::Either(EitherObj::Reserve { r: rich, seed: [0x31; 32] }), rich_on.op, rich_on.value, rich.hash());
        let made = made_of(&s4.tx, &lb, &[], &[]).expect("its spender is read");
        assert!(made.iter().any(|(_, o)| matches!(o, BilateralObj::Either(EitherObj::Reserve { r, .. }) if *r == back && r.called == 0)), "the reserve not called: {made:?}");
    }

    /// Review IR1-4 and IR1-6: a claimant's loop watches the called reserve's other positions. A position of B and of the
    /// reserve R, a statement on it and a note of legs into R are none of the watched key C's; with R among the called
    /// reserves C's loop is owed by or faces (`CALLED`, set by `duties`), each is watched (learnt from the registry's
    /// folder and followed on the chain); a claim of another key on R is not; once the call ended (R out of `CALLED`),
    /// none is.
    #[test]
    fn watched_reaches_a_called_reserves_positions() {
        let (a, b, c) = (kp(1), kp(2), kp(3));
        let market = CMarket::testnet(Hash::from_bytes([0x53; 32]).as_bytes(), [0xc0; 32]);
        let terms = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t: terms, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let r = ei::reserve_opened(terms, xk(&a), 300 * KAS, 1_000).seeded(&[0x31; 32], &tpl.committee);
        let long = EitherOrder { tpl: tpl.hash(), owner: xk(&a), sid: r.sid, direction: 21, left: 10 * 100_000_000, price: P10, margin: ei::BEHIND_LEAST, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let short = EitherOrder { owner: xk(&b), sid: ei::NONE, direction: 22, margin: 20 * KAS, ..long };
        let x = ei::either_match(&tpl, &long, ei::BEHIND_LEAST, &short, 20 * KAS, 10 * 100_000_000, P10).expect("a match").position;
        let (st, tk, e) = x.ends_by(KIND_POSITION_CLOSE, SIDE_B, &[P10], T0, x.pot()).expect("B's close");
        let on = x.bound(KIND_POSITION_CLOSE, SIDE_B, T0);
        let stated = EitherObj::Statement { on: on.clone(), st, said: tk.said(), note: e.note };
        let into_r = EitherNote { sid: r.sid, root: x.x.legs_root(), side: SIDE_A, payee: ei::NONE, key: ei::NONE, asked: 0 };
        let claim = ei::claim_of(r.sid, 0, ei::NONE, xk(&b), 30 * KAS);
        let w = Watch { me: vec![xk(&c)], ..Watch::bare(&Args::parse(&["executor".to_string()]).expect("args"), Network::Testnet10, Path::new("."), true) };
        let objs = [EitherObj::Position(x.clone()), stated, EitherObj::Note { n: into_r, legs: x.x.legs.clone(), fees: vec![] }];
        CALLED.with(|s| *s.borrow_mut() = HashSet::new());
        assert!(objs.iter().all(|o| !watched(&w, o)), "none of C's, R not called");
        CALLED.with(|s| *s.borrow_mut() = [r.sid].into_iter().collect());
        assert!(objs.iter().all(|o| watched(&w, o)), "R called and owed to C: its positions, their statements, its notes of legs");
        assert!(!watched(&w, &EitherObj::Note { n: claim, legs: vec![], fees: vec![] }), "another key's claim on R is not C's");
        CALLED.with(|s| *s.borrow_mut() = HashSet::new());
        assert!(objs.iter().all(|o| !watched(&w, o)), "the call ended");
    }
}
