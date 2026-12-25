//! A side of an option position or of a token position, sold at the command line (docs/GOAL-COVERAGE.md, H1; the side in the
//! position of one whose other side is behind its reserve, docs/DESIGN-H3-H4.md), and what else an option position of that form does without a statement: a side handed over (`position
//! hand-over`), offered (`offer place`) and taken by whoever signs alone (`offer take`), the position closed by both
//! (`position close --both`), coins added (`position deposit`, a side beside a reserve too). The scripts are the futures
//! position's: they take the marked fixed part by its hash (`kpf_protocol::side`). A token position's hand-over is
//! `token_cmds::hand_over_cmd`; its close by both stays refused.
//!
//! A buyer is another person than the seller. Before it signs it is shown every leg it takes in its own words (an
//! option's day, strike, kind, whether it holds or wrote it, that its premium is paid and not owed again, its line; the
//! tokens, their cap and haircut), both margins, how each side stands at a price it gives, and the price asked; and the
//! tool refuses what a seller could hide: a position of a registry or a library whose genesis the buyer has not read, a
//! note of another state of the position, a vault that does not hold the tokens, a side at or below its line, an option
//! whose day has come, a committee below the line.

use kpf_protocol::bilateral::{Bilateral, BilateralObj, BilateralOffer, NOTE_MIN, OFFER_EXPIRY_DEFAULT, OFFER_MAX_DELAY_MIN};
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::cross::{XLeg, SIDE_A, SIDE_B};
use kpf_protocol::kob::TokenState;
use kpf_protocol::network::{p2pk_address, Network};
use kpf_protocol::option_build as ob;
use kpf_protocol::option_stmt::{as_xleg, OptionObj};
use kpf_protocol::options::OptionBilateral;
use kpf_protocol::oracle_build::OLive;
use kpf_protocol::side::{self, Sided};
use kpf_protocol::thin::GRID;
use kpf_protocol::thin_build::{self as thb, Payer};
use kpf_protocol::token::{TokenObj, TokenPosition, VaultLive};

use crate::args::{fmt_kas, Args};
use crate::bilateral_cmds::{self as bc, script_in, Made2};
use crate::cmds::{connect, e, int_or, price, R};
use crate::bilateral_cmds::TOOL_MIN;
use crate::ocmds::{funding, now, rate};
use crate::option_cmds::{leg_prices, olive, position_at, OLoaded, OMade};
use crate::partial::{self, option_leg_words, token_leg_words, Seen};
use crate::tcmds::{side_of, N};
use crate::token_cmds::{tlive, token_position_at, TLoaded};

/// A position whose side is sold here.
pub(crate) trait Sold: Sided {
    fn seen(&self) -> Seen;
    /// Its legs as a committee's line reads them (a market and a committee each).
    fn xlegs(&self) -> Vec<XLeg>;
    /// What `side` is, a line a leg, to whoever would hold it.
    fn words(&self, side: i64) -> Vec<String>;
    /// `side`'s due at the prices read, with `delta` more, and the line below which the other side's key liquidates it
    /// (its close's line, the tolerance above its maintenance).
    fn stands(&self, side: i64, delta: i64, at: &Prices) -> R<(i64, i64)>;
    /// The default expiry of an offer of a side placed at `now`, `most` the futures'.
    fn expiry_of(&self, now: i64, most: i64) -> i64;
    /// What `side`'s legs have gained at the prices read: what the other side owes it.
    fn gain(&self, side: i64, at: &Prices) -> i64;
    /// The floor of its legs that the reserve behind the side `behind` keeps for the other, at the least.
    fn own_floor(&self, behind: i64) -> i64;
}

/// The prices a side is judged at: one a leg, the token's, and their grid time.
pub(crate) struct Prices {
    legs: Vec<i64>,
    token: i64,
    t0: i64,
}

impl Sold for OptionBilateral {
    fn seen(&self) -> Seen {
        Seen::Opt(OptionObj::Position(self.clone()))
    }
    fn xlegs(&self) -> Vec<XLeg> {
        self.legs.iter().map(as_xleg).collect()
    }
    fn words(&self, side: i64) -> Vec<String> {
        self.legs.iter().map(|l| option_leg_words(l, side, true)).collect()
    }
    fn stands(&self, side: i64, delta: i64, at: &Prices) -> R<(i64, i64)> {
        let mut m = self.position();
        *(if side == SIDE_A { &mut m.a_margin } else { &mut m.b_margin }) += delta;
        Ok((m.due(side, &at.legs), m.line(side, &at.legs, at.t0, m.t.line_rate()).map_err(e)?))
    }
    fn expiry_of(&self, now: i64, most: i64) -> i64 {
        // (Within the last hour the day itself: an expiry is after the present.)
        let day = self.legs.iter().filter(|l| l.is_option()).map(|l| l.day).min().unwrap_or(i64::MAX);
        most.min(if day - 36_000 > now { day - 36_000 } else { day }).max(now + 1)
    }
    fn gain(&self, side: i64, at: &Prices) -> i64 {
        let g = self.position().gain(&at.legs).clamp(-(i64::MAX as i128), i64::MAX as i128) as i64;
        if side == SIDE_A { g } else { -g }
    }
    fn own_floor(&self, _: i64) -> i64 {
        0
    }
}

impl Sold for TokenPosition {
    fn seen(&self) -> Seen {
        Seen::Tok(TokenObj::Position(self.clone()))
    }
    fn xlegs(&self) -> Vec<XLeg> {
        self.x.legs.clone()
    }
    fn words(&self, side: i64) -> Vec<String> {
        let mut v: Vec<String> = self.x.legs.iter().map(|l| option_leg_words(&kpf_protocol::options::Leg::futures(l.market, l.committee, l.scale, l.size, l.dir == kpf_protocol::state::LONG, l.entry), side, true)).collect();
        v.push(token_leg_words(&self.tl, side, true));
        v
    }
    fn stands(&self, side: i64, delta: i64, at: &Prices) -> R<(i64, i64)> {
        let mut x = self.x.clone();
        *(if side == SIDE_A { &mut x.a_margin } else { &mut x.b_margin }) += delta;
        let rows = x.trace_at(&at.legs, at.t0);
        let last = rows.last().ok_or("the position has no leg")?;
        let (w, more) = last.asked(side);
        // (What the side owes beyond its coins counts against its token, as its end counts it.)
        let raw = if side == SIDE_A { x.a_margin.saturating_add(last.gain) } else { x.b_margin.saturating_sub(last.gain) }.min(x.pot());
        let tk = if side == self.tl.side { self.tl.tk_at(at.token) } else { 0 };
        Ok((raw.saturating_add(tk), kpf_protocol::bilateral::rate_up(w, x.t.mmr_bps + x.t.g_bps).saturating_add(more)))
    }
    fn expiry_of(&self, now: i64, most: i64) -> i64 {
        most.min(now + 864_000)
    }
    fn gain(&self, side: i64, at: &Prices) -> i64 {
        let g = self.x.trace_at(&at.legs, at.t0).last().map_or(0, |r| r.gain);
        if side == SIDE_A { g } else { -g }
    }
    fn own_floor(&self, behind: i64) -> i64 {
        kpf_protocol::either::floors_out(&self.x.t, behind, &self.x.legs, &self.x.fees).unwrap_or(0)
    }
}

fn word(side: i64) -> &'static str {
    crate::option_cmds::word(side)
}

const PLACE: &[&str] = &["position", "price", "to", "gift", "expiry", "offer-coins", "anchor", "registry", "registry-unchecked", "script", "dir", "small", "force", "daa"];
const TAKE: &[&str] = &["offer", "position", "delta", "committee", "dir", "price", "day-note", "token-price", "token-feed", "t0", "script", "reserve", "facing", "force", "judge-stake", "lib", "lib-unchecked", "registry", "registry-unchecked"];

/// `position deposit` of an option position: anyone adds coins to a side's margin (`KpfBiDeposit`; beside a reserve
/// `KpfBiDepositBehind`, to the side in the position alone).
pub(crate) fn option_deposit_cmd(a: &Args) -> R<()> {
    let net = crate::option_cmds::opts(a, &["position", "side", "amount", "script", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    let mut node = connect(a)?;
    let (l, p) = position_at(a, &mut node, net)?;
    let side = side_of(a.need("side")?)?;
    let amount = price(a, "amount")?;
    if (side == SIDE_A && p.holder_behind()) || (side == SIDE_B && p.writer_behind()) {
        return Err(format!("REFUSED: side {} is behind its reserve and keeps no margin in the position: its owner adds to the reserve (`reserve deposit --reserve R.json --amount KAS`)", word(side)));
    }
    let name = ob::deposit_of(&p);
    let script = script_in(a, &l.lib, name, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    partial::coins_in_checked(a, &l.lib, l.f.covenant_id)?;
    let pos = OLive { daa: l.f.known_daa()?, ..olive(&l, p) };
    let (b, next) = ob::option_deposit(&l.lib, &pos, &script, side, amount, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|x| format!("REFUSED: {x}"))?;
    println!("{} KAS added to side {}'s margin of the option position: {} KAS; its legs and the base of its bonds stay", fmt_kas(amount as i128), word(side), fmt_kas(next.x.margin_of(side) as i128));
    let sg = b.sign(&keys).map_err(e)?;
    crate::option_cmds::sent(a, "position deposit", &sg, net, &mut node, &l.lib, &[OMade::Obj(0, OptionObj::Position(next)), OMade::Script(1, name)]).map(|_| ())
}

/// `position close --both` of an option position: both keys end it as they say, before its day too; `--partial FILE` for
/// the other to sign last, held there to the least it is paid.
pub(crate) fn option_close_both_cmd(a: &Args) -> R<()> {
    let net = crate::option_cmds::opts(a, &["position", "both", "to-a", "to-b", "script", "partial"])?;
    let mut node = connect(a)?;
    let (l, p) = position_at(a, &mut node, net)?;
    if p.behind() {
        return close_both_behind(a, net, &mut node, &l, &p);
    }
    let (to_a, to_b) = (price(a, "to-a")?, price(a, "to-b")?);
    kpf_protocol::bilateral::both_paid(l.f.amount as i64, to_a, to_b).map_err(|m| format!("REFUSED: {m}. The position holds {} KAS: --to-a and --to-b are all of it", fmt_kas(l.f.amount as i128)))?;
    let script = script_in(a, &l.lib, "KpfBiCloseBoth", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (pos, r, lib) = (olive(&l, p.clone()), rate(a)?, l.lib);
    println!("the option position ends by both sides' word, with no price: A ({}) is paid {} KAS and B ({}) {} KAS, all it holds", p2pk_address(&p.x.a_key, net), fmt_kas(to_a as i128), p2pk_address(&p.x.b_key, net), fmt_kas(to_b as i128));
    p.words(p.legs[0].holder()).iter().for_each(|s| println!("  the holder's side: {s}"));
    let mk = |f: thb::Swap| side::close_both(&lib, &OLive { s: swapped(&pos.s, f), ..pos.clone() }, &script, to_a, to_b, Payer { funds: &thb::swap_funds(&fu, f), change_to: f(fk), rate: r }).map_err(e);
    if partial::written(a, "position close --both", &mk, &keys, net, &lib, &[p.seen()], "--price KAS (the least it is paid)")? {
        return Ok(());
    }
    let sg = both_or(a, mk(&|k| k)?, &keys, &p.x, net)?;
    crate::option_cmds::sent(a, "position close --both", &sg, net, &mut node, &lib, &[OMade::Script(1, "KpfBiCloseBoth")]).map(|_| ())
}

/// The file of the note a close by both wrote at output `i`: the holder's note of no legs, or the written option's.
pub(crate) fn both_made(p: &OptionBilateral, i: usize, n: kpf_protocol::either::EitherNote) -> OMade {
    if p.writer_behind() {
        OMade::WrittenNote(i, n, p.legs[0])
    } else {
        OMade::Either(i, kpf_protocol::either::EitherObj::Note { n, legs: vec![], fees: vec![] }, None)
    }
}

/// `option_close_both_cmd` where a side is behind its reserve (`KpfBiCloseBothBehind`): the key of the side in the position
/// is paid what is said for it, and the note to the other side's reserve carries the rest, asking that reserve nothing.
fn close_both_behind(a: &Args, net: Network, node: &mut N, l: &OLoaded, p: &OptionBilateral) -> R<()> {
    let ns = if p.holder_behind() { SIDE_A } else { SIDE_B };
    let (mine, theirs) = if ns == SIDE_A { ("to-b", "to-a") } else { ("to-a", "to-b") };
    let to = price(a, mine)?;
    let held = l.f.amount as i64;
    let note_value = held - to;
    if to < 0 || note_value < NOTE_MIN {
        return Err(format!("REFUSED: the position holds {} KAS, and the note to side {}'s reserve holds {} KAS of it at the least: --{mine} is {} KAS at the most", fmt_kas(held as i128), word(ns), fmt_kas(NOTE_MIN as i128), fmt_kas((held - NOTE_MIN) as i128)));
    }
    if a.has(theirs) && price(a, theirs)? != note_value {
        return Err(format!("REFUSED: side {} is behind its reserve: it is paid by a note into it, of all the position holds beyond --{mine}: {} KAS here. Leave --{theirs} out, or say that", word(ns), fmt_kas(note_value as i128)));
    }
    let script = script_in(a, &l.lib, "KpfBiCloseBothBehind", node, net)?;
    let (fk, keys, fu) = funding(a, net, node)?;
    let (pos, r, lib) = (olive(l, p.clone()), rate(a)?, l.lib);
    let (to_a, to_b) = if ns == SIDE_A { (0, to) } else { (to, 0) };
    let inside = p.x.key_of(3 - ns).ok_or("a side")?;
    println!("the option position ends by both sides' word, with no price: side {} ({}) is paid {} KAS, and a note brings side {}'s reserve {} KAS (0.2 of it whoever applies it) and asks it nothing", word(3 - ns), p2pk_address(&inside, net), fmt_kas(to as i128), word(ns), fmt_kas(note_value as i128));
    println!("a gain that reserve owes the option's holder is given up by this: it is paid by a close at the day, or by a mark");
    p.words(p.legs[0].holder()).iter().for_each(|s| println!("  the holder's side: {s}"));
    let build = |f: thb::Swap| side::close_both_behind(&lib, &OLive { s: swapped(&pos.s, f), ..pos.clone() }, &script, note_value, to_a, to_b, Payer { funds: &thb::swap_funds(&fu, f), change_to: f(fk), rate: r }).map_err(|x| format!("REFUSED: {x}"));
    let n = side::both_note(p).map_err(e)?;
    let seen = Seen::Bil(BilateralObj::Either(kpf_protocol::either::EitherObj::Note { n, legs: vec![], fees: vec![] }));
    if partial::written(a, "position close --both", &|f| build(f).map(|t| t.0), &keys, net, &lib, &[p.seen(), seen], "--price KAS (the least it is paid)")? {
        return Ok(());
    }
    let sg = both_or(a, build(&|k| k)?.0, &keys, &p.x, net)?;
    crate::option_cmds::sent(a, "position close --both", &sg, net, node, &lib, &[both_made(p, 0, n), OMade::Script(1, "KpfBiCloseBothBehind")]).map(|_| ())
}

/// The reserve a buyer of `side` of the position in `f` would face, where the other side is behind one: read from
/// `--facing FILE` (or `--reserve FILE`) or beside the position's file, and refused as `either_cmds::faced` says. What it
/// pays of a gain at once and whole.
pub(crate) fn facing<T: Sold>(a: &Args, p: &T, side: i64, sid: [u8; 32], (lib, registry): (&[u8; 32], kaspa_consensus_core::Hash), node: &mut N, net: Network) -> R<Option<i64>> {
    leaves(p, side)?;
    let r = crate::either_cmds::faced(a, &sid, (lib, registry), a.get("facing").or(a.get("reserve")), node, net)?;
    Ok(r.map(|r| r.free() + p.own_floor(3 - side)))
}

/// A side behind its reserve is not sold.
fn leaves<T: Sided>(p: &T, side: i64) -> R<()> {
    if p.side_behind(side) {
        return Err(format!("REFUSED: side {} is behind its reserve: that side is not sold. It leaves by a close by both (`position close --both`), or at the end", word(side)));
    }
    Ok(())
}

/// The prices an option position's side is judged at, where they are given.
fn option_prices(a: &Args, p: &OptionBilateral, node: &mut N, net: Network) -> R<Option<Prices>> {
    if !(a.has("price") || a.has("day-note")) {
        return Ok(None);
    }
    let t0 = judged_at(a, node)?;
    Ok(Some(Prices { legs: leg_prices(a, p, t0, node, net)?, token: 0, t0 }))
}

/// The same of a token position's: one price of its legs' market, and its token's.
pub(crate) fn token_prices(a: &Args, t: &TokenPosition, node: &mut N) -> R<Option<Prices>> {
    if !a.has("price") {
        return Ok(None);
    }
    let t0 = judged_at(a, node)?;
    let token = if a.has("token-price") || a.has("token-feed") {
        crate::token_cmds::token_price_of(a, t, t0)?
    } else {
        println!("no --token-price or --token-feed: the token counts nothing in what is said of the side");
        0
    };
    if t.x.legs.iter().any(|g| g.market != t.x.legs[0].market) && !a.has("force") {
        return Err("REFUSED: the position's legs are of several markets, and one --price does not judge them: --force takes the side unjudged at your word".into());
    }
    Ok(Some(Prices { legs: vec![price(a, "price")?; t.x.legs.len()], token, t0 }))
}

/// The arguments of a hand-over read as a taking's: --price is what the leaver is paid there, and --mark the market's.
pub(crate) fn marked(a: &Args) -> Args {
    let mut j = a.clone();
    j.unset("price");
    for m in a.all("mark") {
        j.add("price", m);
    }
    j
}

/// The committee and the standing of a side bought of an option or a token position.
fn judged<T: Sold>(a: &Args, p: &T, b: &Bought, at: &Option<Prices>, free: Option<i64>, node: &mut N, net: Network) -> R<()> {
    let delta = b.after - p.bilateral().margin_of(b.side);
    committee_held(a, p, at, delta, node, net)?;
    standing_held(a, p, b.side, delta, at, free, b.word)
}

/// What a side is bought with: the side, what its margin is once it is bought, and the flag that says the market's price
/// (`price` where a note is taken, `mark` where `price` is what the leaver is paid).
pub(crate) struct Bought {
    pub(crate) side: i64,
    pub(crate) after: i64,
    pub(crate) word: &'static str,
}

/// What whoever buys a side of a position is held to before its key signs, whatever the position's form and whatever the
/// command (decision 452 of docs/DESIGN-STAKE-CAP.md, review A24I-2; decisions 386, 388 and 434 asked it form by form):
/// the library and the registry of the position read; the committee of every leg, the token's among them; how the side and
/// the one against it stand at the market's price; the reserve that would owe its gains; the tokens in their vault. A
/// taking, a hand-over of a side whose leaver's key is not here, and the last signature of a newcomer (`key sign`) all ask
/// it here. An order asks none of it: its owner names the market, and with it the committee, itself.
pub(crate) fn side_bought(a: &Args, p: &Seen, of: (&[u8; 32], &crate::files::ObjFile), b: &Bought, node: &mut N, net: Network) -> R<()> {
    let (lib, f) = of;
    partial::origin_checked(a, lib, f.covenant_id)?;
    let j = if b.word == "mark" { marked(a) } else { a.clone() };
    match p {
        Seen::Bil(BilateralObj::Position(x)) => bc::newcomer_judged(&j, x, b, node, net),
        Seen::Bil(BilateralObj::Either(kpf_protocol::either::EitherObj::Position(p))) => crate::either_cmds::newcomer_judged(&j, (lib, f.covenant_id), p, b, node, net),
        Seen::Opt(OptionObj::Position(p)) => {
            let free = facing(a, p, b.side, if b.side == SIDE_A { p.sid_b } else { p.sid_a }, (lib, f.covenant_id), node, net)?;
            let at = option_prices(&j, p, node, net)?;
            judged(&j, p, b, &at, free, node, net)
        }
        Seen::Tok(TokenObj::Position(t)) => {
            partial::token_committee_held(&t.x, &t.tl)?;
            vault_seen(a, node, net, &TLoaded { f: f.clone(), lib: *lib, obj: TokenObj::Position(t.clone()), v: serde_json::Value::Null }, t)?;
            let free = facing(a, t, b.side, t.sid_of(3 - b.side), (lib, f.covenant_id), node, net)?;
            let at = token_prices(&j, t, node)?;
            judged(&j, t, b, &at, free, node, net)
        }
        o => Err(format!("REFUSED: a side of an {} is not bought", o.kind())),
    }
}

/// The committee's line, as of a futures side: of the legs' markets and committees. --force does not pass it.
fn committee_held<T: Sold>(a: &Args, p: &T, at: &Option<Prices>, delta: i64, node: &mut N, net: Network) -> R<()> {
    let as_futures = Bilateral { legs: p.xlegs(), fees: vec![], ..p.bilateral().clone() };
    let under = match a.get("dir") {
        Some(d) => bc::positions_in(d, node, net)?,
        None => vec![],
    };
    match bc::committee_line(a, &as_futures, &under, at.as_ref().map(|p| p.legs.as_slice()), delta, node, net)? {
        Ok(said) => said.iter().for_each(|s| println!("{s}")),
        Err(why) => return Err(format!("REFUSED: {why}. No offer under it is taken, and --force does not take it")),
    }
    Ok(())
}

/// How both sides stand at the prices read before `side` is bought with `delta` more, and what the reserve that owes it a
/// gain holds `free`. `flag`: the one that says the price.
fn standing_held<T: Sold>(a: &Args, p: &T, side: i64, delta: i64, at: &Option<Prices>, free: Option<i64>, flag: &str) -> R<()> {
    let Some(at) = at else {
        if !a.has("force") {
            return Err(format!("REFUSED: how the side stands is judged at a price before it is bought: give --{flag} KAS (the market's), a token's --token-price KAS or --token-feed FILE beside it; or --force"));
        }
        println!("WARNING: neither side was judged at any price (--force)");
        return Ok(());
    };
    for s in [side, 3 - side] {
        if p.side_behind(s) {
            println!("  the side against you keeps its margin in its reserve, read above");
            continue;
        }
        let (due, line) = p.stands(s, if s == side { delta } else { 0 }, at)?;
        let who = if s == side { "the side you buy" } else { "the side against you" };
        println!("  at {} KAS (grid time {}): {who} stands at {} KAS, its line {} KAS{}", at.legs.iter().map(|v| fmt_kas(*v as i128)).collect::<Vec<_>>().join(", "), at.t0, fmt_kas(due as i128), fmt_kas(line as i128), if due < line { " (BELOW IT)" } else { "" });
        if due < line {
            let why = if s == side { "the other side may liquidate it at a grid time up to a max delay before the taking: take it with more --delta" } else { "it may not pay all it owes you" };
            if !a.has("force") {
                return Err(format!("REFUSED: {who} stands below its line: {why}; or --force"));
            }
            println!("WARNING: {who} stands below its line: {why} (--force)");
        }
    }
    if let Some(v) = free {
        crate::either_cmds::gain_backed(a, "the price given", p.gain(side, at), v)?;
    }
    Ok(())
}

/// Signed whole, both sides' keys at hand; said where one is not.
fn both_or(a: &Args, b: kpf_protocol::oracle_build::OBuilt, keys: &kpf_protocol::tx::KeySet, x: &Bilateral, net: Network) -> R<kpf_protocol::oracle_build::OSigned> {
    let _ = a;
    if let Some(k) = [x.a_key, x.b_key].iter().find(|k| !keys.has(k)) {
        return Err(format!("REFUSED: both sides sign it, and the key of {} is not given (--key FILE); or --partial FILE for the other to sign last", p2pk_address(k, net)));
    }
    b.sign(keys).map_err(e)
}

/// The position with `f` of each key in its place (`thin_build::sign_apart`'s twin).
fn swapped<T: Sided>(p: &T, f: thb::Swap) -> T {
    let x = p.bilateral();
    p.with(Bilateral { a_key: f(x.a_key), b_key: f(x.b_key), ..x.clone() })
}

/// `position hand-over` of an option position: a side to a newcomer that pays the leaver beside it; both sign, or the
/// newcomer first (`--partial FILE`) and the leaver last (`key sign --price`).
pub(crate) fn option_hand_over_cmd(a: &Args) -> R<()> {
    let net = crate::option_cmds::opts(a, &["position", "side", "to", "price", "reserve", "facing", "mark", "day-note", "t0", "committee", "dir", "judge-stake", "script", "partial", "force", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    let mut node = connect(a)?;
    let (l, p) = position_at(a, &mut node, net)?;
    let side = side_of(a.need("side")?)?;
    leaves(&p, side)?;
    let to = crate::keys::party(a.need("to")?, net)?;
    let paid = if a.has("price") { price(a, "price")? } else { 0 };
    let script = script_in(a, &l.lib, "KpfBiHandOver", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let leaver = p.x.key_of(side).ok_or("a side is a or b")?;
    if !keys.has(&leaver) {
        side_bought(a, &p.seen(), (&l.lib, &l.f), &Bought { side, after: p.x.margin_of(side), word: "mark" }, &mut node, net)?;
    }
    let pos = OLive { daa: l.f.known_daa()?, ..olive(&l, p.clone()) };
    let (r, lib) = (rate(a)?, l.lib);
    let (_, next) = side::hand_over(&lib, &pos, &script, side, to, paid, Payer { funds: &fu, change_to: fk, rate: r }).map_err(|x| format!("REFUSED: {x}"))?;
    shown(&p, side, l.f.amount as i64);
    println!("side {} to {}, which pays the leaver ({}) {} KAS in the same transaction; its time is DAA {} after it", word(side), p2pk_address(&to, net), p2pk_address(&leaver, net), fmt_kas(paid as i128), next.x.time_of(side).unwrap_or(0));
    day_come(a, &p, &mut node)?;
    watch(&p.x);
    let mk = |f: thb::Swap| side::hand_over(&lib, &OLive { s: swapped(&p, f), ..pos.clone() }, &script, side, f(to), paid, Payer { funds: &thb::swap_funds(&fu, f), change_to: f(fk), rate: r }).map(|t| t.0).map_err(e);
    if partial::written(a, "position hand-over", &mk, &keys, net, &lib, &[p.seen(), next.seen()], &format!("--price {}", fmt_kas(paid as i128)))? {
        return Ok(());
    }
    for (who, k) in [("the leaver", leaver), ("the newcomer", to)] {
        if !keys.has(&k) {
            return Err(format!("REFUSED: {who}'s key signs a hand-over ({}): it is not given (--key FILE); or --partial FILE for the other to sign last", p2pk_address(&k, net)));
        }
    }
    let sg = mk(&|k| k)?.sign(&keys).map_err(e)?;
    crate::option_cmds::sent(a, "position hand-over", &sg, net, &mut node, &lib, &[OMade::Obj(0, OptionObj::Position(next)), OMade::Script(1, "KpfBiHandOver")]).map(|_| ())
}

/// What a side is, before anyone signs for it.
fn shown<T: Sold>(p: &T, side: i64, held: i64) {
    let x = p.bilateral();
    println!("the side sold, side {} of an {}, as whoever holds it has it:", word(side), T::LABEL);
    p.words(side).iter().for_each(|s| println!("  {s}"));
    println!("  its margin {} KAS, the other side's {} KAS; the position holds {} KAS", fmt_kas(x.margin_of(side) as i128), fmt_kas(x.margin_of(3 - side) as i128), fmt_kas(held as i128));
    let t = x.time_of(side).unwrap_or(0);
    println!("  the counter margin asked of it {} KAS (its withdrawal's floor, where its line is not above), of the other side {} KAS; its time DAA {t}{}, the other side's DAA {}", fmt_kas(x.counter_margin_of(side) as i128), fmt_kas(x.counter_margin_of(3 - side) as i128), if t % 2 != 0 { " (ODD: its holder stated; your key alone never merges this position)" } else { "" }, x.time_of(3 - side).unwrap_or(0));
    println!("  the dispute period {} DAA, the max delay {} DAA, the bond rate {} basis points", x.dispute_period, x.t.late_daa, x.bond_bps);
}

fn watch(x: &Bilateral) {
    crate::entrance::watch_told(x.bond_bps, x.t.g_bps, x.t.late_daa, x.dispute_period, true).iter().for_each(|s| println!("{s}"));
    if let Some(w) = crate::entrance::epoch_told(x.t.late_daa, x.dispute_period, None) {
        println!("{w}");
    }
}

/// An option whose day has come is worth its exercise and nothing more: its side is closed at the day note's price, by
/// either side, and a buyer is not sold it as one that still runs.
fn day_come(a: &Args, p: &OptionBilateral, node: &mut N) -> R<()> {
    let Some(first) = p.legs.iter().filter(|l| l.is_option()).map(|l| l.day).min() else { return Ok(()) };
    if !a.has("daa") && node.is_none() {
        return Err("REFUSED: whether the option's day has come is read at the present: give --daa NOW, or --node URL. Nothing is signed".into());
    }
    let n = now(a, node)? as i64;
    if n >= first {
        if !a.has("force") {
            return Err(format!("REFUSED: an option of it ended: its day, DAA {first}, has come (now {n}). It is worth its exercise at the day note's price, and either side closes it there (`position close --day-note`). --force if you mean it"));
        }
        println!("WARNING: an option of it ended at DAA {first} (now {n}): it is settled at the day note's price (--force)");
    } else {
        println!("  its first day is {} DAA from now (about {:.1} hours)", first - n, (first - n) as f64 / 36_000.0);
    }
    Ok(())
}

/// `offer place` of an option position: `None` for a token position's.
pub(crate) fn option_offer_place_cmd(a: &Args) -> R<()> {
    let net = crate::option_cmds::opts(a, PLACE)?;
    let mut node = connect(a)?;
    let (l, p) = position_at(a, &mut node, net)?;
    day_come(a, &p, &mut node)?;
    let OLoaded { f, lib, .. } = l;
    place(a, net, &mut node, &f, &lib, p)
}

/// `offer place` of a token position.
pub(crate) fn token_offer_place_cmd(a: &Args) -> R<()> {
    let net = crate::option_cmds::opts(a, PLACE)?;
    let mut node = connect(a)?;
    let (l, t) = token_position_at(a, &mut node, net)?;
    let TLoaded { f, lib, .. } = l;
    place(a, net, &mut node, &f, &lib, t)
}

fn place<T: Sold>(a: &Args, net: Network, node: &mut N, f: &crate::files::ObjFile, lib: &[u8; 32], p: T) -> R<()> {
    let x = p.bilateral();
    let (fk, keys, fu) = funding(a, net, node)?;
    let held = |s: &i64| x.key_of(*s).is_some_and(|k| keys.has(&k));
    let side = [SIDE_A, SIDE_B].into_iter().find(|s| x.key_of(*s) == Some(fk)).or_else(|| [SIDE_A, SIDE_B].into_iter().find(held)).ok_or("REFUSED: neither key of the position is given (--funder, or --key): a side is offered by its own key")?;
    leaves(&p, side)?;
    if x.t.late_daa < OFFER_MAX_DELAY_MIN && !a.has("force") {
        return Err(format!("REFUSED: the position's max delay is {} DAA, below {OFFER_MAX_DELAY_MIN}: `offer take` refuses it. --force places the note all the same", x.t.late_daa));
    }
    if !a.has("daa") && node.is_none() {
        return Err("an offer's expiry and its side's time are checked against the present: give --daa NOW, or --node URL".into());
    }
    let n = now(a, node)? as i64;
    let t = x.time_of(side).unwrap_or(0);
    if n < t {
        return Err(format!("REFUSED: side {} is taken no earlier than its time, DAA {t} ({} DAA from now): offer it from then", word(side), t - n));
    }
    // (Decision 406 of docs/DESIGN-H3-H4.md: by default an option's side an hour before its day at the latest, a token's a
    // day at the most.)
    let expiry = if a.has("expiry") { int_or(a, "expiry", 0)? } else { p.expiry_of(n, n + OFFER_EXPIRY_DEFAULT) };
    if expiry <= n {
        return Err(format!("REFUSED: the expiry {expiry} is not after the present {n}"));
    }
    let to = if a.has("to") { crate::keys::party(a.need("to")?, net)? } else { [0; 32] };
    if kpf_protocol::exit::is_exit_to(&to) {
        return Err(crate::either_cmds::EXIT_TO_REFUSED.into());
    }
    let gift = if a.has("gift") { price(a, "gift")? } else { 0 };
    let o = side::offered(&p, side, price(a, "price")?, gift, to, expiry).map_err(e)?;
    let value = if a.has("offer-coins") { price(a, "offer-coins")? } else { TOOL_MIN.max(o.least()) };
    if value < TOOL_MIN && !a.has("small") {
        return Err("REFUSED: the tool writes no note holding less than 5 KAS (a small note is two fifths of a block's storage mass); --small writes it".into());
    }
    if value < o.least() {
        return Err(format!("REFUSED: the note holds its gift and {} KAS at the least", fmt_kas(NOTE_MIN as i128)));
    }
    // (A note of this side that stands at another price would be taken instead of the new one.)
    if let Some(dir) = a.get("dir") {
        for (path, l) in bc::loaded_in(dir, node, net)? {
            let BilateralObj::Offer(old) = &l.obj else { continue };
            if l.f.covenant_id == f.covenant_id && l.lib == *lib && side::is_offer_of(&p, old) && crate::exit_cmds::note_of(old).is_none() && !a.has("force") {
                return Err(format!("REFUSED: a note of this side stands already ({path}, for {} KAS), and a buyer takes the cheaper: end it first (`offer cancel --offer {path}`), or --force", fmt_kas(old.price as i128)));
            }
        }
    } else {
        println!("NOTE: no --dir: a note of this side placed before is not looked for; it stands until `offer cancel` or a refund ends it");
    }
    let anchor = bc::anchor_bilateral_of(a, lib, node, net)?;
    if anchor.id != Some(f.covenant_id) {
        return Err("REFUSED: the anchor is not of the position's registry: the note would stand under another id, and no taking reads it".into());
    }
    shown(&p, side, f.amount as i64);
    println!("offered: side {} for {} KAS, to {}; the taker keeps {} KAS of the note's {} KAS", word(side), fmt_kas(o.price as i128), if o.anyone() { "anyone".to_string() } else { p2pk_address(&o.to, net) }, fmt_kas(gift as i128), fmt_kas(value as i128));
    println!("at the taking you are paid the price, the margin added to your side after this offer, and the note's coins less the gift: {} KAS now", fmt_kas((o.price as i128) + value as i128 - gift as i128));
    println!("expiry: DAA {expiry} (soft): from then anyone refunds the note, and until somebody does it is taken. `offer cancel` ends it now. Additions leave it standing; your own statement ends it (your loop's too: the holder's line it writes, a surplus it withdraws), and so do a merge, a hand-over and a taking");
    let script = script_in(a, lib, "KpfOfferPlaceOne", node, net)?;
    let b = tb::bilateral_offer_place(lib, &anchor, &script, &o, value as u64, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the expiry stops no taking: nothing on chain ends the note but a cancel, a refund or a taking. Your loop (job `offers`) cancels it then; with no loop running, cancel it yourself before the side is worth more than you asked");
    let sg = b.sign(&keys).map_err(e)?;
    bc::sent(a, "offer place", &sg, net, node, lib, &[Made2::Obj(0, BilateralObj::Offer(o), None), Made2::Script(1, "KpfOfferPlaceBilateral"), Made2::Obj(2, BilateralObj::Anchor, None)])
}

/// `offer take` of an option position's side.
pub(crate) fn option_offer_take_cmd(a: &Args) -> R<()> {
    let net = crate::option_cmds::opts(a, TAKE)?;
    let mut node = connect(a)?;
    let (l, p) = position_at(a, &mut node, net)?;
    day_come(a, &p, &mut node)?;
    let pos = OLive { daa: l.f.known_daa()?, ..olive(&l, p) };
    take(a, net, &mut node, &l.lib, &l.f, pos)
}

/// `offer take` of a token position's side: with a node, the vault is looked up and held to the tokens the leg says.
pub(crate) fn token_offer_take_cmd(a: &Args) -> R<()> {
    let net = crate::option_cmds::opts(a, TAKE)?;
    let mut node = connect(a)?;
    let (l, t) = token_position_at(a, &mut node, net)?;
    let pos = OLive { daa: l.f.known_daa()?, ..tlive(&l, t) };
    take(a, net, &mut node, &l.lib, &l.f, pos)
}

/// The tokens of the position's vault at the node: whoever buys either side counts on them. The vault is recomputed from
/// the leg; its tokens are found at the address its id owns, whatever a file says.
pub(crate) fn vault_seen(a: &Args, node: &mut N, net: Network, l: &TLoaded, t: &TokenPosition) -> R<()> {
    if node.is_none() {
        println!("WARNING: no --node: the vault was not looked up, and the tokens are taken as the position says them");
        return Ok(());
    }
    if vault_at(node, net, l, t, t.tl.amount)? {
        return Ok(());
    }
    // (After a step whose part note is unpaid the vault holds that note's units more: the vault is looked for at each
    // amount the notes beside the position's file say, and each such note at the node: docs/DESIGN-H3-H4.md, 3.7.)
    let owner = kaspa_consensus_core::Hash::from_bytes(t.tl.vault);
    let parts = parts_beside(a, t);
    for (i, p) in parts.iter().enumerate() {
        if !vault_at(node, net, l, t, p.leg.amount)? {
            continue;
        }
        for q in &parts[..=i] {
            let addr = kpf_protocol::network::p2sh_address(&kpf_protocol::thin_artifacts::kit().object(&l.lib, &q.hash()), net);
            let listed = node.as_mut().map(|n| n.utxos(&[addr])).transpose()?.unwrap_or_default();
            if !listed.iter().any(|u| u.covenant_id == Some(l.f.covenant_id)) {
                return Err(format!("REFUSED: the vault {owner} holds {} units and the leg says {}: a note of a step that explains it is not at the node. Nothing is signed", p.leg.amount, t.tl.amount));
            }
        }
        println!("{} of them are owed by {} unpaid note(s) of its steps (anyone pays them, the oldest first: `vault pay`): the leg's {} are there", p.leg.amount - t.tl.amount, i + 1, t.tl.amount);
        return Ok(());
    }
    Err(format!("REFUSED: the vault {owner} does not hold {} units of the leg's token at the node (of KOB's reference program, with no extension), nor those and the units of unpaid notes of its steps (their files beside the position's): the side would be bought for tokens that are not there. Nothing is signed", t.tl.amount))
}

/// The notes of parts of the position's vault in the folder of its file, the last written first: each of the vault at the
/// amount the one before it was of, from the leg's.
fn parts_beside(a: &Args, t: &TokenPosition) -> Vec<kpf_protocol::token::PartNoteLive> {
    let dir = a.get("position").and_then(|p| std::path::Path::new(p).parent().map(|d| if d.as_os_str().is_empty() { std::path::PathBuf::from(".") } else { d.to_path_buf() }));
    let all = dir.map(|d| crate::bwatch::token_parts(&d, &t.tl.vault)).unwrap_or_default();
    let mut v: Vec<kpf_protocol::token::PartNoteLive> = vec![];
    let mut at = t.tl.amount;
    while let Some(p) = all.iter().find(|p| p.v > 0 && p.leg.amount - p.v == at) {
        at = p.leg.amount;
        v.push(*p);
    }
    v
}

/// Whether the vault of `t` stands at the node with `amount` units, its tokens at the address its id owns: said.
fn vault_at(node: &mut N, net: Network, l: &TLoaded, t: &TokenPosition, amount: i64) -> R<bool> {
    let Some(n) = node.as_mut() else { return Ok(false) };
    let owner = kaspa_consensus_core::Hash::from_bytes(t.tl.vault);
    let holding = TokenState::covid(amount, owner, kaspa_consensus_core::Hash::from_bytes([0; 32]));
    let addr = kpf_protocol::network::p2sh_address(&holding.redeem(), net);
    let found = n.utxos(&[addr])?.into_iter().find_map(|u| {
        let id = u.covenant_id?;
        (kpf_protocol::backed::TokenOf::reference(id.as_bytes(), [0; 32]).market() == t.tl.market).then_some((id, u.op))
    });
    let Some((id, op)) = found else { return Ok(false) };
    let vault = VaultLive { rid: l.f.covenant_id.as_bytes(), token: kpf_protocol::backed::TokenOf::reference(id.as_bytes(), [0; 32]), amount };
    let vaddr = kpf_protocol::network::p2sh_address(&kpf_protocol::thin_artifacts::kit().object(&l.lib, &vault.hash()), net);
    if !n.utxos(&[vaddr])?.iter().any(|u| u.covenant_id == Some(owner)) {
        return Err(format!("REFUSED: the vault {owner} is not at the node as the owner of the leg's tokens for this registry. Nothing is signed"));
    }
    println!("at the node: the vault holds {amount} tokens ({}:{}), their id {id}", op.transaction_id, op.index);
    Ok(true)
}

/// The grid time a side is judged at: `--t0`, or the present's.
fn judged_at(a: &Args, node: &mut N) -> R<i64> {
    if a.has("t0") {
        return int_or(a, "t0", 0);
    }
    if !a.has("daa") && node.is_none() {
        return Err("give --daa NOW, or --node URL: the side is judged at the present".into());
    }
    Ok((now(a, node)? as i64).div_euclid(GRID) * GRID)
}

fn take<T: Sold>(a: &Args, net: Network, node: &mut N, lib: &[u8; 32], f: &crate::files::ObjFile, pos: OLive<T>) -> R<()> {
    let p = &pos.s;
    let x = p.bilateral();
    let ol = bc::load(a.need("offer")?, node, net)?;
    let BilateralObj::Offer(o) = ol.obj else { return Err("--offer is not the file of the note of an offered side".into()) };
    let o: BilateralOffer = o;
    if ol.lib != *lib || Some(ol.f.covenant_id) != pos.id {
        return Err("REFUSED: the note does not stand under the position's id in its library: no taking reads it".into());
    }
    if crate::exit_cmds::note_of(&o).is_some() {
        return Err("REFUSED: the note is a ticket of `position exit`, not an offered side".into());
    }
    if !side::is_offer_of(p, &o) {
        return Err("REFUSED: the note is not of this position as it stands: another option, other tokens, or a change since it was offered (a statement of the leaver's, a merge or a hand-over)".into());
    }
    if x.t.late_daa < OFFER_MAX_DELAY_MIN {
        return Err(format!("REFUSED: the position's max delay is {} DAA, below {OFFER_MAX_DELAY_MIN}: no statement lands in time. No such side is taken, and --force does not take it", x.t.late_daa));
    }
    let delta = if a.has("delta") { price(a, "delta")? } else { 0 };
    side_bought(a, &p.seen(), (lib, f), &Bought { side: o.side, after: x.margin_of(o.side) + delta, word: "price" }, node, net)?;
    shown(p, o.side, pos.value as i64);
    let paid = kpf_protocol::bilateral::offer_paid_least(x, &o, ol.f.amount as i64).ok_or("REFUSED: the side's margin is below what the note read when it was placed")?;
    let m = x.margin_of(o.side);
    println!("THE PRICE ASKED: {} KAS, for a side whose margin is {} KAS. You pay {} KAS out of your coins{}: the price{}, less the note's gift of {} KAS to you", fmt_kas(o.price as i128), fmt_kas(m as i128), fmt_kas((paid - ol.f.amount as i64 + delta) as i128), if delta > 0 { format!(", {} KAS of it into the side's margin", fmt_kas(delta as i128)) } else { String::new() }, if m > o.base { format!(", {} KAS of margin added since the offer (it is yours)", fmt_kas((m - o.base) as i128)) } else { String::new() }, fmt_kas(o.gift as i128));
    println!("your watch starts before you sign: a false statement right after the taking takes your margin unless it is disputed within the dispute period ({} DAA)", x.dispute_period);
    watch(x);
    let script = script_in(a, lib, "KpfOfferTakeBilateral", node, net)?;
    let (fk, keys, fu) = funding(a, net, node)?;
    let note = bc::live(&ol, o);
    let (b, next) = side::offer_take(lib, &pos, &note, &script, fk, delta, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|x| format!("REFUSED: {x}"))?;
    println!("taken: side {} is yours ({}), its margin {} KAS; its time DAA {}; the leaver is paid {} KAS", word(o.side), p2pk_address(&fk, net), fmt_kas(next.bilateral().margin_of(o.side) as i128), next.bilateral().time_of(o.side).unwrap_or(0), fmt_kas(paid as i128));
    let sg = b.sign(&keys).map_err(e)?;
    partial::sent(a, "offer take", &sg, net, node, lib, &[Made2::Script(1, "KpfOfferTakeBilateral")], &[(0, next.seen())])
}

/// The offered sides of the option positions of the folder `dir`: what `book --series` lists beside a series' orders.
/// Each: the note's file and the note, the position's file and the position.
pub(crate) fn offered_options(dir: &str, node: &mut N, net: Network) -> R<Vec<(String, BilateralOffer, String, OptionBilateral)>> {
    let mut opts: Vec<(String, OLoaded)> = vec![];
    let mut files: Vec<String> = std::fs::read_dir(dir).map_err(|x| format!("{dir}: {x}"))?.flatten().map(|f| f.path().display().to_string()).filter(|p| p.ends_with(".json")).collect();
    files.sort();
    for p in files {
        if crate::files::read_json(&p).is_ok_and(|v| v.get("option").is_some()) {
            if let Ok(l) = crate::option_cmds::oload(&p, node, net) {
                opts.push((p, l));
            }
        }
    }
    let mut out = vec![];
    for (path, l) in bc::loaded_in(dir, node, net)? {
        let BilateralObj::Offer(o) = &l.obj else { continue };
        if crate::exit_cmds::note_of(o).is_some() {
            continue;
        }
        if let Some((pp, p)) = opts.iter().find_map(|(pp, ol)| match &ol.obj {
            OptionObj::Position(p) if ol.f.covenant_id == l.f.covenant_id && ol.lib == l.lib && side::is_offer_of(p, o) => Some((pp.clone(), p.clone())),
            _ => None,
        }) {
            out.push((path, *o, pp, p));
        }
    }
    Ok(out)
}
