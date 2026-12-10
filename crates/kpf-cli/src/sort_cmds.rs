//! The sort on the live forms, its first step S1, at the command line (docs/DESIGN-SORT-LIVE.md, 12.2, 12.4 and "As built,
//! S1"): `position out` takes the key's own participant out of the middle of two positions of both margins in the
//! position, one leg each, no holding fee: long in `--long`, short in `--short`, of one market and terms, against two
//! other participants, who face each other after it. The tool re-pairs the smaller whole (P; of equal units, `--long`'s),
//! judges the middle's two lines at `--price` (the reading) and refuses where either stands below its line (IR18-8), says
//! what the out does before it signs, and signs with the middle's key over the whole transaction, to send it: a signed
//! out is an option on the middle's limit until it lands or its coin is spent (IR18-3). The loop's job `sort`
//! (`bwatch.rs`) runs this command on the pairs of its own keys it finds.

use kpf_protocol::bilateral::BilateralObj;
use kpf_protocol::cross::SIDE_A;
use kpf_protocol::network::p2pk_address;
use kpf_protocol::oracle_build::OLive;
use kpf_protocol::sort::{self, OutSigns};
use kpf_protocol::thin_build::Payer;

use crate::args::{fmt_kas, Args};
use crate::bilateral_cmds::{live, load, opts, script_in, sent, Made2};
use crate::cmds::{connect, e, price, R};
use crate::ocmds::{funding, rate};

/// `position out --long FILE --short FILE --price X [--script FILE]`.
pub fn out_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["long", "short", "price", "script", "no-wait", "units", "withdraw-first"])?;
    if a.has("units") || a.has("withdraw-first") {
        return Err("REFUSED: S1's out re-pairs the smaller position whole (no --units); a middle withdraws first by `position withdraw` of each position, or by its loop's job sort with --withdraw-first (docs/DESIGN-SORT-LIVE.md, \"As built, S1\")".into());
    }
    let mut node = connect(a)?;
    let mut two = vec![];
    for flag in ["long", "short"] {
        let path = a.need(flag)?;
        let l = load(path, &mut node, net)?;
        let BilateralObj::Position(x) = l.obj.clone() else { return Err(format!("--{flag} {path} is an {}, not a position of both margins in the position (S1: the 183 form alone)", l.obj.kind())) };
        let daa = l.f.known_daa()?;
        two.push((OLive { daa, ..live(&l, x) }, l.lib));
    }
    let (long, short) = (two[0].0.clone(), two[1].0.clone());
    if two[0].1 != two[1].1 {
        return Err("the two positions are of two libraries".into());
    }
    let lib = two[0].1;
    let Some(m) = sort::middle_of(&long.s, &short.s) else {
        return Err("REFUSED: the two positions share no one key with two other keys apart: an out takes a participant long against one and short against another (two positions of the same two keys are merged and netted: `position merge`, `leg net`). Nothing is sent".into());
    };
    if !m.long_in_p {
        return Err("REFUSED: --long is the position in which the shared key is long, --short the one in which it is short. Nothing is sent".into());
    }
    // (P, re-paired whole, is the smaller; of equal units --long's.)
    let (p, q) = if short.s.legs.first().map(|l| l.size) < long.s.legs.first().map(|l| l.size) { (short, long) } else { (long, short) };
    // (K's letters and X and Y are of P and Q in that order: X faces K in P, Y in Q.)
    let m = sort::middle_of(&p.s, &q.s).ok_or("REFUSED: the two positions share no one key with two other keys apart")?;
    let reading = price(a, "price")?;
    if let Some((which, due, line)) = sort::k_below_line(&p.s, &q.s, reading) {
        return Err(format!("REFUSED: your line in {} stands below its maintenance less the tolerance at {} KAS (your due {} KAS, your line {} KAS): that position is its counterparty's to liquidate, and an out would take you out of it at its straight worth (docs/DESIGN-SORT-LIVE.md 5.2, IR18-8). Nothing is sent", if which == 'P' { "P" } else { "Q" }, fmt_kas(reading as i128), fmt_kas(due as i128), fmt_kas(line as i128)));
    }
    let lock = sort::out_lock(&p, &q);
    let signs0 = OutSigns { x: !p.s.marked(), y: !q.s.marked() };
    let shown = sort::shown;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    // (Y signs a piece below the least where its key is given: IR18-1.)
    let signs = match sort::out_refusal(&shown(&p), &shown(&q), lock, signs0, 0) {
        Some(why) if why.contains("the least") && keys.has(&m.y) => OutSigns { y: true, ..signs0 },
        _ => signs0,
    };
    if let Some(why) = sort::out_refusal(&shown(&p), &shown(&q), lock, signs, 0) {
        let hint = if why.contains("pot rule") { " (a middle that holds more margin than its counterparties withdraws first: `position withdraw` of each, at one grid time; the tool proposes no top-up)" } else { "" };
        return Err(format!("REFUSED: {why}{hint}. Nothing is sent"));
    }
    if !keys.has(&m.k) {
        return Err(format!("REFUSED: the out is signed by the middle's key ({}), which is not given: --funder or --key", p2pk_address(&m.k, net)));
    }
    if fk != m.k {
        return Err("REFUSED: the out is funded from the middle's own key (--funder): its change carries the middle's pay".into());
    }
    for (who, key, need) in [("X", m.x, signs.x), ("Y", m.y, signs.y)] {
        if need && !keys.has(&key) {
            return Err(format!("REFUSED: {who} signs this out (its position lacks the mark, or its piece is below the least), and its key ({}) is not given: --key FILE. Nothing is sent", p2pk_address(&key, net)));
        }
    }
    let script = script_in(a, &lib, "KpfBiOut", &mut node, net)?;
    let (b, o) = sort::bilateral_out(&lib, &p, &q, &script, signs, 0, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let units = |n: i64, sc: i64| fmt_kas(n as i128 * 100_000_000 / sc.max(1) as i128);
    let (lp, lq) = (&p.s.legs[0], &q.s.legs[0]);
    let (xs, ys) = (3 - m.kp, m.kp);
    println!("the out: the middle ({}) leaves P ({} units at {} KAS against X, {}) and Q ({} units at {} KAS against Y, {}); X and Y face each other in R", p2pk_address(&m.k, net), units(lp.size, lp.scale), fmt_kas(lp.entry as i128), p2pk_address(&m.x, net), units(lq.size, lq.scale), fmt_kas(lq.entry as i128), p2pk_address(&m.y, net));
    println!("R: P's leg, {} units at {} KAS; X keeps its margin {} KAS, its ask, its birth and its time (side {}); Y is struck again at P's entry at the middle's letter (side {}): its margin {} KAS (its piece of Q less the middle's locked gain {} KAS), its ask {} KAS, its birth and its time from Q", units(lp.size, lp.scale), fmt_kas(lp.entry as i128), fmt_kas(o.r.margin_of(xs) as i128), side_name(xs), side_name(ys), fmt_kas(o.r.margin_of(ys) as i128), fmt_kas(o.diff as i128), fmt_kas(o.r.counter_margin_of(xs) as i128));
    if let Some(r) = &o.rest {
        println!("Q': what stays of Q, {} units at {} KAS between the middle and Y: the middle's margin {} KAS, Y's {} KAS; Q's births, times, count and mark", units(r.legs[0].size, r.legs[0].scale), fmt_kas(r.legs[0].entry as i128), fmt_kas(r.margin_of(m.kq) as i128), fmt_kas(r.margin_of(3 - m.kq) as i128));
    }
    println!("the middle is paid {} KAS (its margins on the units that leave and its locked gain), in its change", fmt_kas(o.pay as i128));
    // (Y's ticket binds its letter by its key's place and the leg's direction, A's: it fits R where Y's letter there, the
    // middle's in P, is its letter in Q.)
    let y_kept = m.kp == 3 - m.kq;
    println!("TICKETS AND OFFERS: the middle's tickets on P end; on Q they follow Q'. X's ticket on P follows R; Y's on Q follows R {} and Q'. An offered side of X or Y on P or Q ends (its note binds both keys): its loop spends it", if y_kept { "(its letter is kept)" } else { "NOT (its letter changes: its loop places it again)" });
    println!("THE REST: no node takes it before DAA {lock} (600 DAA after both landed, both position cooldowns, and your own side times in both: a key leaves its letter only after that side's time, review IR21-2); R{} rests again before any out of it, and a merge of it by nobody waits two max delays after it lands", if o.rest.is_some() { " and Q'" } else { "" });
    println!("A SIGNED OUT IS AN OPTION ON YOUR LIMIT until it lands or its coin is spent (docs/DESIGN-SORT-LIVE.md 12.4): send it (--submit); the signed file of a dry run is spent by any send from your key");
    let sg = b.sign(&keys).map_err(e)?;
    let mut made = vec![Made2::Obj(0, BilateralObj::Position(o.r.clone()), None)];
    if let Some(r) = &o.rest {
        made.push(Made2::Obj(1, BilateralObj::Position(r.clone()), None));
    }
    made.push(Made2::Script(2, "KpfBiOut"));
    sent(a, "position out", &sg, net, &mut node, &lib, &made)
}

fn side_name(side: i64) -> &'static str {
    if side == SIDE_A {
        "A"
    } else {
        "B"
    }
}
