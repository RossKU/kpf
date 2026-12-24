//! `position exit` of a token position of both margins (docs/GOAL-COVERAGE.md, H1): the ticket of a side placed, executed
//! and cancelled, as `option_exit` does of a position of options. The note is the same object, so a ticket placed on the
//! futures position before its tokens entered it is one of the token position (the ticket binds the side's time, birth and
//! leg, none of which a deposit of tokens changes), and its file is given here as it was written.
//!
//! A token position is not parted by a ticket: a level closes the whole of it, and so does the time. The close pays the
//! token side's coins first and then what it owes beyond them in its tokens, at the token's price of the same grid time.

use kpf_protocol::bilateral::{stater_of, BilateralObj, NOTE_MIN, PAY_MIN};
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::exit::{self, ExitNote};
use kpf_protocol::network::{p2pk_address, Network};
use kpf_protocol::oracle_build::OLive;
use kpf_protocol::state::LONG;
use kpf_protocol::thin::KIND_POSITION_CLOSE;
use kpf_protocol::thin_build::Payer;
use kpf_protocol::token::{TokenObj, TokenPosition};
use kpf_protocol::token_build as tkb;

use crate::args::{fmt_kas, Args};
use crate::bilateral_cmds::{self as bc, script_in, Made2};
use crate::cmds::{connect, e, int_or, price, R};
use crate::exit_cmds::{note_of, stater_given, ticket_known};
use crate::fees::{sign_bound, Bound};
use crate::ocmds::{funding, now, only, rate};
use crate::option_cmds::word;
use crate::tcmds::{side_of, N};
use crate::token_cmds::{sent, tlive, token_position_at, token_price_of, Made, TLoaded};

const FLAGS: &[&str] = &[
    "position", "side", "stop", "take", "after", "anyone", "fee", "ticket-coins", "leg", "anchor", "registry", "registry-unchecked", "lib", "lib-unchecked", "script", "ticket", "cancel", "execute", "price", "prices", "token-price", "token-feed", "t0", "stater",
];

/// `position exit` of a token position: a ticket placed, executed (`--execute --ticket`) or cancelled (`--cancel
/// --ticket`).
pub(crate) fn exit_cmd(a: &Args) -> R<()> {
    only(a, FLAGS)?;
    let net = crate::cmds::network(a)?;
    if net != Network::Testnet10 {
        return Err("REFUSED: token positions are sent to testnet-10 alone".into());
    }
    let place = ["stop", "take", "after", "anyone"].iter().any(|f| a.has(f));
    match (place, a.has("execute"), a.has("cancel")) {
        (true, false, false) => place_cmd(a, net),
        (false, true, false) => execute_cmd(a, net),
        (false, false, true) => cancel_cmd(a, net),
        _ => Err("one of a ticket (--stop, --take, --after or --anyone), --execute --ticket T.json, or --cancel --ticket T.json; the side's own close is `position close`".into()),
    }
}

fn at(a: &Args, node: &mut N, net: Network) -> R<(TLoaded, TokenPosition)> {
    let (l, t) = token_position_at(a, node, net)?;
    if t.on_249() {
        return Err("REFUSED: a token position facing a reserve takes no ticket: no script of the library states a close of it through one (docs/GOAL-COVERAGE.md, H7). Close it yourself (`position close`)".into());
    }
    Ok((l, t))
}

/// Why a ticket on a token position of several futures legs is neither placed nor executed here (audit A24B-2): the
/// script closes the whole position by it, the legs it does not name among them.
pub(crate) const ONE_LEG: &str = "a ticket on a token position of several futures legs closes every one of them, the legs it does not name too (audit A24B-2)";

fn place_cmd(a: &Args, net: Network) -> R<()> {
    let mut node = connect(a)?;
    let (l, t) = at(a, &mut node, net)?;
    let x = &t.x;
    if x.legs.len() > 1 {
        return Err(format!("REFUSED: {ONE_LEG}: none is placed on it. Close it yourself (`position close`)"));
    }
    let side = side_of(a.need("side")?)?;
    let key = x.key_of(side).ok_or("a side is a or b")?;
    let k = int_or(a, "leg", 1)?;
    let leg = *x.legs.get((k - 1).max(0) as usize).filter(|_| k >= 1).ok_or_else(|| format!("--leg is 1 to {} (a futures leg; the token leg has no level)", x.legs.len()))?;
    let level = |f: &str| -> R<i64> { if a.has(f) { price(a, f) } else { Ok(0) } };
    let (stop, take) = (level("stop")?, level("take")?);
    let long = (leg.dir == LONG) == (side == 1);
    let (lo, hi) = if long { (stop, take) } else { (take, stop) };
    let mut after = int_or(a, "after", 0)?;
    if a.has("anyone") {
        after = (now(a, &mut node)? as i64 + 99).div_euclid(100) * 100;
    }
    if after % 100 != 0 {
        return Err(format!("REFUSED: --after {after} is off the members' grid of 100 DAA"));
    }
    let cap = exit::fee_cap(t.bond_of(stater_of(KIND_POSITION_CLOSE, side)));
    let fee = if a.has("fee") { price(a, "fee")? } else { exit::EXIT_FEE_DEFAULT.min(cap) };
    if !(PAY_MIN..=cap).contains(&fee) {
        return Err(format!("REFUSED: --fee {} KAS: 0.1 KAS at the least, and at the most what a late execution costs a stranger on this position, {} KAS (review IR14-1)", fmt_kas(fee as i128), fmt_kas(cap as i128)));
    }
    let coins = if a.has("ticket-coins") { price(a, "ticket-coins")? } else { exit::TICKET_VALUE_DEFAULT };
    if coins < fee + NOTE_MIN {
        return Err(format!("REFUSED: a ticket holds its fee and a note's least, {} KAS at the least", fmt_kas((fee + NOTE_MIN) as i128)));
    }
    let n = ExitNote { hu: exit::ticket_h_183(x, side, k, 0, 0).map_err(e)?, key, side, lo, hi, after, expiry: 0, fee, k, keep_lo: 0, keep_hi: 0 };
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
    let (lf, hf) = exit::fills_at(lo, hi, x.t.g_bps);
    println!("position exit: a ticket of side {} on leg {k} of a token position, its fee {} KAS out of the side's own coins to whoever executes it, its coins {} KAS, yours", word(side), fmt_kas(fee as i128), fmt_kas(coins as i128));
    for (f, at) in [(lf, "or below"), (hf, "or above")] {
        if let Some(f) = f {
            println!("at {} KAS {at}: closes the whole position, its {} leg(s) and its tokens", fmt_kas(f as i128), x.legs.len());
        }
    }
    if after > 0 {
        println!("from DAA {after}, at the market: closes the whole position");
    }
    if side == t.tl.side {
        println!("NOTE: the fee is paid in coins alone: where your side's coins are gone at the level (it stands on its tokens), nobody can execute the ticket, and you close it yourself (`position close`)");
    }
    println!("whoever executes it states the token's price too (the token's log). What ends it: a statement of your own key, your hand-over and an offer of your side taken");
    let o = n.offer();
    let script = script_in(a, &l.lib, "KpfOfferPlaceOne", &mut node, net)?;
    let b = tb::bilateral_offer_place_noted(&l.lib, &anchor, &script, &o, coins as u64, Payer { funds: &fu, change_to: fk, rate: rate(a)? }, exit::ticket_payload(&[n])).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    bc::sent(a, "position exit: a ticket (KpfOfferPlaceBilateral.place)", &sg, net, &mut node, &l.lib, &[Made2::Obj(0, BilateralObj::Offer(o), None), Made2::Script(1, "KpfOfferPlaceBilateral"), Made2::Obj(2, BilateralObj::Anchor, None)])
}

/// The ticket of the file `path`, held to be one of the registry and the library of `l`.
fn ticket_at(path: &str, l: &TLoaded, node: &mut N, net: Network) -> R<(bc::Loaded, ExitNote)> {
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
    let (l, t) = at(a, &mut node, net)?;
    let (tl, n) = ticket_at(a.need("ticket")?, &l, &mut node, net)?;
    let n = n.on_183(&t.x).ok_or("REFUSED: the ticket is dead on this position: a statement of its side's own key, its hand-over or a taking of its side ended it, or its leg is gone")?;
    if t.x.legs.len() > 1 {
        return Err(format!("REFUSED: {ONE_LEG}: it is not executed here. Its owner cancels it (`position exit --cancel`)"));
    }
    if n.keep_lo != 0 || n.keep_hi != 0 {
        return Err("REFUSED: the ticket keeps units, and a token position is not parted by a ticket: its side parts it (`position withdraw --cut`) or closes it".into());
    }
    let t0 = int_or(a, "t0", -1)?;
    if t0 < 0 || t0 % 100 != 0 {
        return Err("give --t0 DAA, a time of the members' grid (a multiple of 100)".into());
    }
    let prices = match a.get("prices") {
        Some(list) => list.split(',').map(|v| crate::args::kas(v.trim()).map_err(|m| format!("--prices: {m}"))).collect::<R<Vec<_>>>()?,
        None if t.x.legs.iter().any(|g| g.market != t.x.legs[0].market) => return Err("REFUSED: the position's legs are of several markets: --prices KAS,KAS, one a leg".into()),
        None => vec![price(a, "price")?; t.x.legs.len()],
    };
    if prices.len() != t.x.legs.len() {
        return Err(format!("--prices gives one price a leg: the position has {}", t.x.legs.len()));
    }
    let pt = token_price_of(a, &t, t0)?;
    let (fk, mut keys, fu) = funding(a, net, &mut node)?;
    let stater = stater_given(a, &mut keys)?.unwrap_or(fk);
    crate::partial::stranger_checked(a, &keys, [t.x.a_key, t.x.b_key], &l.lib, l.f.covenant_id)?;
    let script = script_in(a, &l.lib, "KpfBiStateToken", &mut node, net)?;
    let pos: OLive<TokenPosition> = tlive(&l, t.clone());
    let (b, st, tk, end) = tkb::token_exit(&l.lib, &pos, &bc::live(&tl, n), &script, n.side, &prices, pt, t0, stater, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|w| format!("REFUSED: {w}"))?;
    println!("side {} closed through its ticket at {} KAS (leg {}), the token at {} KAS, stated by {}: A is paid {} KAS and B {} KAS in coins, the vault note {} units to side {}; the ticket's fee {} KAS out of side {}'s coins to the stater when it is applied, and on no other end; the bond {} KAS, back at the apply; the ticket is written again as it was", word(n.side), fmt_kas(prices[n.k as usize - 1] as i128), n.k, fmt_kas(pt as i128), p2pk_address(&stater, net), fmt_kas(end.pay_a as i128), fmt_kas(end.pay_b as i128), end.u, word(3 - t.tl.side), fmt_kas(n.fee as i128), word(n.side), fmt_kas(st.bond as i128));
    let on = t.bound_by(st.kind, n.side, t0, &stater);
    let sg = sign_bound(a, &mut node, b, &keys, Bound::Land(t0 + t.x.t.late_daa))?;
    let made = [Made::Obj(0, TokenObj::Statement { on, st, said: tk.said(), u: end.u }), Made::Script(1, "KpfBiStateToken"), Made::Bil(2, BilateralObj::Offer(n.offer()))];
    sent(a, "position exit --execute (a ticket of a token position)", &sg, net, &mut node, &l.lib, &made).map(|_| ())
}

fn cancel_cmd(a: &Args, net: Network) -> R<()> {
    let mut node = connect(a)?;
    let (l, t) = at(a, &mut node, net)?;
    let (tl, n) = ticket_at(a.need("ticket")?, &l, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if !keys.has(&n.key) {
        return Err(format!("REFUSED: a ticket is cancelled by its key ({}), which is not given (--funder, or --key)", p2pk_address(&n.key, net)));
    }
    println!("the ticket ({}): cancelled, its {} KAS back to you", if n.on_183(&t.x).is_some() { "live on this position" } else { "dead on this position" }, fmt_kas(tl.f.amount as i128));
    let script = script_in(a, &l.lib, "KpfOfferCancelNote", &mut node, net)?;
    let b = tb::bilateral_offer_cancel(&l.lib, &bc::live(&tl, n.offer()), &script, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    bc::sent(a, "position exit --cancel (KpfOfferPlaceBilateral.cancel)", &sg, net, &mut node, &l.lib, &[Made2::Script(1, "KpfOfferPlaceBilateral")])
}
