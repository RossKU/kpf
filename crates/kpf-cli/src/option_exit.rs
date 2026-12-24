//! `position exit` of a position of options of both margins (docs/DESIGN-SPLIT.md, decision 278): the ticket of a side
//! placed, executed and cancelled, as `exit_cmds` does of a futures position. The note is the same object, so a stop
//! placed on a futures position is a ticket of the position of options a merge makes of it, and its file is given here
//! as it was written. On a position of several legs a ticket takes its own leg out or parts it, and closes nothing else.
//!
//! The participant's loop (job exits) executes them, keeps those that live after a merge and places one on a futures
//! leg with none at its market's levels (`bwatch_option::ticket_exits`, decision 282).

use kpf_protocol::bilateral::{BilateralObj, NOTE_MIN, PAY_MIN};
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::exit::{self, ExitNote};
use kpf_protocol::network::{p2pk_address, Network};
use kpf_protocol::option_build as ob;
use kpf_protocol::option_stmt::{OptionObj, KIND_CLOSE};
use kpf_protocol::options::OptionBilateral;
use kpf_protocol::state::LONG;
use kpf_protocol::thin_build::Payer;
use kpf_protocol::tx::KeyUtxo;

use crate::args::{fmt_kas, parse_amount, Args};
use crate::bilateral_cmds::{self as bc, script_in, Made2};
use crate::cmds::{connect, e, int_or, price, R};
use crate::exit_cmds::{note_of, stater_given, ticket_known};
use crate::fees::{sign_bound, Bound};
use crate::ocmds::{funding, now, only, rate};
use crate::option_cmds::{leg_prices, olive, position_at, sent, word, OLoaded, OMade};
use crate::tcmds::{side_of, N};

const FLAGS: &[&str] = &[
    "position", "side", "stop", "take", "after", "anyone", "fee", "ticket-coins", "leg", "stop-keep", "take-keep", "anchor", "registry", "registry-unchecked", "lib", "lib-unchecked", "script", "ticket", "cancel", "execute", "price", "prices", "day-note", "t0", "stater",
];

/// `position exit` of an option position: a ticket placed (`--stop`, `--take`, `--after`, `--anyone`), executed
/// (`--execute --ticket`) or cancelled (`--cancel --ticket`).
pub(crate) fn exit_cmd(a: &Args) -> R<()> {
    only(a, FLAGS)?;
    let net = crate::cmds::network(a)?;
    if net != Network::Testnet10 {
        return Err("REFUSED: option positions are sent to testnet-10 alone".into());
    }
    let place = ["stop", "take", "after", "anyone"].iter().any(|f| a.has(f));
    match (place, a.has("execute"), a.has("cancel")) {
        (true, false, false) => place_cmd(a, net),
        (false, true, false) => execute_cmd(a, net),
        (false, false, true) => cancel_cmd(a, net),
        _ => Err("one of a ticket (--stop, --take, --after or --anyone), --execute --ticket T.json, or --cancel --ticket T.json; the side's own close is `position close`".into()),
    }
}

fn at(a: &Args, node: &mut N, net: Network) -> R<(OLoaded, OptionBilateral)> {
    let (l, p) = position_at(a, node, net)?;
    if p.behind() {
        return Err("REFUSED: a position of options with a side behind its reserve takes no ticket: its own close is at the day (`position close`)".into());
    }
    Ok((l, p))
}

/// What a level that keeps nothing, and the time, do on `p`.
fn whole_words(p: &OptionBilateral, k: i64) -> String {
    if p.legs.len() == 1 {
        "closes the position, its one leg".into()
    } else {
        format!("takes leg {k} out whole, the other {} leg(s) going on; it closes the position only where leg {k} is its one leg", p.legs.len() - 1)
    }
}

fn place_cmd(a: &Args, net: Network) -> R<()> {
    let mut node = connect(a)?;
    let (l, p) = at(a, &mut node, net)?;
    let side = side_of(a.need("side")?)?;
    let key = p.key_of(side).ok_or("a side is a or b")?;
    let k = int_or(a, "leg", 1)?;
    let leg = *p.legs.get((k - 1).max(0) as usize).filter(|_| k >= 1).ok_or_else(|| format!("--leg is 1 to {}", p.legs.len()))?;
    let level = |f: &str| -> R<i64> { if a.has(f) { price(a, f) } else { Ok(0) } };
    let keep = |f: &str, lv: i64| -> R<i64> {
        let u = if a.has(f) { parse_amount(a.need(f)?, leg.scale)? } else { 0 };
        if u != 0 && (lv == 0 || u < 0 || u >= leg.size) {
            return Err(format!("REFUSED: --{f} keeps fewer units than leg {k} has, at a level said"));
        }
        Ok(u)
    };
    let (stop, take) = (level("stop")?, level("take")?);
    let (stop_keep, take_keep) = (keep("stop-keep", stop)?, keep("take-keep", take)?);
    if leg.is_option() && (stop != 0 || take != 0) {
        return Err(format!("REFUSED: leg {k} is an option: its ticket has no level, and a time at its day or after (--after {} is its day)", leg.day));
    }
    let long = (leg.dir == LONG) == (side == 1);
    let ((lo, keep_lo), (hi, keep_hi)) = if long { ((stop, stop_keep), (take, take_keep)) } else { ((take, take_keep), (stop, stop_keep)) };
    let mut after = int_or(a, "after", 0)?;
    if a.has("anyone") {
        after = (now(a, &mut node)? as i64 + 99).div_euclid(100) * 100;
        if leg.is_option() {
            after = after.max(leg.day);
        }
    }
    if after % 100 != 0 {
        return Err(format!("REFUSED: --after {after} is off the members' grid of 100 DAA"));
    }
    if leg.is_option() && after < leg.day {
        return Err(format!("REFUSED: leg {k} is an option of the day DAA {}: a ticket's time on it is that day or after", leg.day));
    }
    let cap = exit::fee_cap(p.bond_of(side));
    let fee = if a.has("fee") { price(a, "fee")? } else { exit::EXIT_FEE_DEFAULT.min(cap) };
    if !(PAY_MIN..=cap).contains(&fee) {
        return Err(format!("REFUSED: --fee {} KAS: 0.1 KAS at the least, and at the most what a late execution costs a stranger on this position, {} KAS (review IR14-1)", fmt_kas(fee as i128), fmt_kas(cap as i128)));
    }
    let coins = if a.has("ticket-coins") { price(a, "ticket-coins")? } else { exit::TICKET_VALUE_DEFAULT };
    if coins < fee + NOTE_MIN {
        return Err(format!("REFUSED: a ticket holds its fee and a note's least, {} KAS at the least", fmt_kas((fee + NOTE_MIN) as i128)));
    }
    let n = ExitNote { hu: exit::ticket_h_option(&p, side, k, keep_lo, keep_hi).map_err(e)?, key, side, lo, hi, after, expiry: 0, fee, k, keep_lo, keep_hi };
    n.check(coins).map_err(|x| format!("REFUSED: {x}"))?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if !keys.has(&key) {
        return Err(format!("REFUSED: a ticket is a promise in its side's name: side {}'s key ({}) signs it (--funder, or --key)", word(side), p2pk_address(&key, net)));
    }
    let anchor = bc::anchor_bilateral_of(a, &l.lib, &mut node, net)?;
    if anchor.id != Some(l.f.covenant_id) {
        return Err("REFUSED: the anchor is not of the position's registry: the ticket would stand under another id".into());
    }
    ticket_known(&n);
    let (lf, hf) = exit::fills_at(lo, hi, p.x.t.g_bps);
    println!("position exit: a ticket of side {} on leg {k} of {} of an option position, its fee {} KAS out of the side's own share to whoever executes it, its coins {} KAS, yours", word(side), p.legs.len(), fmt_kas(fee as i128), fmt_kas(coins as i128));
    for (f, at, keep) in [(lf, "or below", keep_lo), (hf, "or above", keep_hi)] {
        if let Some(f) = f {
            println!("at {} KAS {at}: {}", fmt_kas(f as i128), if keep == 0 { whole_words(&p, k) } else { format!("parts leg {k} down to {} units", keep as f64 / leg.scale as f64) });
        }
    }
    if after > 0 {
        println!("from DAA {after}, at the market: {}", whole_words(&p, k));
    }
    println!("what ends it: a statement of your own key, your hand-over, and a merge with a position whose time for your side is later (as of a ticket on futures). Anyone's loop executes it (job exits), or `position exit --execute --ticket` by hand");
    let o = n.offer();
    let script = script_in(a, &l.lib, "KpfOfferPlaceOne", &mut node, net)?;
    let b = tb::bilateral_offer_place_noted(&l.lib, &anchor, &script, &o, coins as u64, Payer { funds: &fu, change_to: fk, rate: rate(a)? }, exit::ticket_payload(&[n])).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    bc::sent(a, "position exit: a ticket (KpfOfferPlaceBilateral.place)", &sg, net, &mut node, &l.lib, &[Made2::Obj(0, BilateralObj::Offer(o), None), Made2::Script(1, "KpfOfferPlaceBilateral"), Made2::Obj(2, BilateralObj::Anchor, None)]).map(|_| ())
}

/// The ticket of the file `path`, held to be one of the registry and the library of `l`.
fn ticket_at(path: &str, l: &OLoaded, node: &mut N, net: Network) -> R<(bc::Loaded, ExitNote)> {
    let t = bc::load(path, node, net)?;
    let BilateralObj::Offer(o) = &t.obj else { return Err(format!("{path} is an {}, not a ticket", t.obj.kind())) };
    let n = note_of(o).ok_or_else(|| format!("{path} is an offered side, not a ticket (its `to` is not the exit's mark)"))?;
    if t.lib != l.lib || t.f.covenant_id != l.f.covenant_id {
        return Err(format!("REFUSED: the ticket {path} is of another library or registry than the position"));
    }
    Ok((t, n))
}

fn execute_cmd(a: &Args, net: Network) -> R<()> {
    let mut node = connect(a)?;
    let (l, p) = at(a, &mut node, net)?;
    let (tl, n) = ticket_at(a.need("ticket")?, &l, &mut node, net)?;
    let n = n.on_option(&p).ok_or("REFUSED: the ticket is dead on this position: a statement of its side's own key or its hand-over ended it, a merge gave the side a later time, or its leg is gone")?;
    let t0 = int_or(a, "t0", -1)?;
    if t0 < 0 || t0 % 100 != 0 {
        return Err("give --t0 DAA, a time of the members' grid (a multiple of 100)".into());
    }
    let prices = match a.get("prices") {
        Some(list) => list.split(',').map(|v| crate::args::kas(v.trim()).map_err(|m| format!("--prices: {m}"))).collect::<R<Vec<_>>>()?,
        None => leg_prices(a, &p, t0, &mut node, net)?,
    };
    let (fk, mut keys, fu) = funding(a, net, &mut node)?;
    let stater = stater_given(a, &mut keys)?.unwrap_or(fk);
    crate::partial::stranger_checked(a, &keys, [p.x.a_key, p.x.b_key], &l.lib, l.f.covenant_id)?;
    let script = script_in(a, &l.lib, "KpfBiStateTicketOption", &mut node, net)?;
    let (b, s) = ob::option_ticket(&l.lib, &olive(&l, p.clone()), &bc::live(&tl, n), &script, &prices, t0, stater, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|w| format!("REFUSED: {w}"))?;
    let who = if p.key_of(n.side) == Some(stater) {
        "your own key: it writes your side's time, and so ends your tickets"
    } else if p.key_of(3 - n.side) == Some(stater) {
        "the counterparty's key: it writes its own time; the ticket stands"
    } else {
        "a key of neither side: it writes no time; the ticket stands"
    };
    let what = if s.st.kind == KIND_CLOSE {
        "the position, of one leg, closed".to_string()
    } else if s.tk.skip != 0 {
        format!("leg {} out whole, the other {} leg(s) going on", n.k, p.legs.len() - 1)
    } else {
        format!("leg {} cut by {} units", n.k, s.tk.cut() as f64 / p.legs[n.k as usize - 1].scale as f64)
    };
    println!("side {} through its ticket at {} KAS (leg {}), stated by {} ({who}): {what}; the ticket's fee {} KAS, out of side {}'s share, paid to the stater when it is applied, and on no other end; the bond {} KAS, back at the apply; the ticket is written again as it was", word(n.side), fmt_kas(prices[n.k as usize - 1] as i128), n.k, p2pk_address(&stater, net), fmt_kas(n.fee as i128), word(n.side), fmt_kas(s.st.bond as i128));
    let on = p.bound_by(s.st.kind, n.side, t0, &stater);
    let sg = sign_bound(a, &mut node, b, &keys, Bound::Land(t0 + p.x.t.late_daa))?;
    let made = [OMade::Obj(0, OptionObj::Statement { on, st: s.st, said: s.tk.said() }), OMade::Script(1, "KpfBiStateOption"), OMade::Note(2, n.offer())];
    sent(a, "position exit --execute (a ticket of an option position)", &sg, net, &mut node, &l.lib, &made).map(|_| ())
}

fn cancel_cmd(a: &Args, net: Network) -> R<()> {
    let mut node = connect(a)?;
    let (l, p) = at(a, &mut node, net)?;
    let (tl, n) = ticket_at(a.need("ticket")?, &l, &mut node, net)?;
    let (fk, keys, fu): (_, _, Vec<KeyUtxo>) = funding(a, net, &mut node)?;
    if !keys.has(&n.key) {
        return Err(format!("REFUSED: a ticket is cancelled by its key ({}), which is not given (--funder, or --key)", p2pk_address(&n.key, net)));
    }
    println!("the ticket ({}): cancelled, its {} KAS back to you", if n.on_option(&p).is_some() { "live on this position" } else { "dead on this position" }, fmt_kas(tl.f.amount as i128));
    let script = script_in(a, &l.lib, "KpfOfferCancelNote", &mut node, net)?;
    let b = tb::bilateral_offer_cancel(&l.lib, &bc::live(&tl, n.offer()), &script, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    bc::sent(a, "position exit --cancel (KpfOfferPlaceBilateral.cancel)", &sg, net, &mut node, &l.lib, &[Made2::Script(1, "KpfOfferPlaceBilateral")]).map(|_| ())
}
