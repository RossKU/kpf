//! One exit (docs/DESIGN-EXIT-ONE.md, second writing; its "As built" section holds): `position exit`, the one entrance
//! for every way a side leaves a position of any of the three kinds (183 bytes; 249 with one side behind its reserve;
//! 249 with both behind), and both fee switches.
//!
//! - the user's own close at the last grid time (the default; `--now`): today's `position close` of that form;
//! - `--stop X`, `--take Y`, `--after DAA`, `--anyone`: the user's TICKET, the offer note that exists
//!   (`KpfOfferPlaceBilateral`, tag 31) addressed to `EXIT_MARK` (`kpf_protocol::exit`), its gift the fee, holding the
//!   user's own coins (1 KAS by default: review IR14-5); `--cancel` and `--replace` of it;
//! - `--ask-counterparty`: a close by both written partly signed for the counterparty, each rebuild first spending the
//!   previous partial's coin (review IR12-7);
//! - `--at PRICE`: the side offered at a limit (`offer place`), for a side in the position alone;
//! - `--units N`: a part (docs/DESIGN-PORTS-LIVE.md 3.3), the side's own withdrawal (183) or mark (249) that also cuts its
//!   one leg by N units (`position withdraw --cut N`; of a side behind a reserve, `position mark --cut N`).
//!
//! - `--execute --ticket T`: a ticket executed by whoever sends it (an Executor, the counterparty, the user's own loop):
//!   the side's close through the note, at a price past a level by half the tolerance or at or after its time.
//!
//! The state scripts take the note (step 2 of the design's build): anyone executes a ticket, the loop's job exits among
//! them (`execute_other`); a ticket is replaced, renewed and spent dead in one transaction (`KpfOfferPlaceBilateral.replace`,
//! three a transaction) and placed for new positions nine a transaction (`placeMany`). As corrected after review IR14
//! (docs/DESIGN-EXIT-ONE.md, "As built, the corrections of review IR14"): an execution writes the ticket again, its fee
//! is paid out of the side's own share when the close is applied, and a failed execution moves nothing of the user's.

use std::path::{Path, PathBuf};

use kaspa_consensus_core::tx::TransactionOutpoint;
use kpf_protocol::bilateral::{due_at_t, Bilateral, BilateralObj, BilateralOffer, KIND_POSITION_CLOSE};
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::cross::{SIDE_A, SIDE_B};
use kpf_protocol::either::{Either, EitherObj};
use kpf_protocol::either_build as eb;
use kpf_protocol::error::{hex32, to_hex};
use kpf_protocol::exit::{self, ExitNote};
use kpf_protocol::network::{p2pk_address, Network};
use kpf_protocol::oracle_build::{OBuilt, OLive};
use kpf_protocol::state::{BPS, LONG};
use kpf_protocol::thin_build::{self as thb, Payer};
use kpf_protocol::tx::{KeySet, KeyUtxo};
use serde_json::{json, Value};

use crate::args::{fmt_kas, Args};
use crate::bilateral_cmds::{self as bc, Loaded, Made2};
use crate::cmds::{connect, e, int_or, price, R};
use crate::files::{read_json, write_json};
use crate::ocmds::{funding, now, only, out_dir, rate};
use crate::tcmds::N;

/// Every flag `position exit` takes, of every way out (each way holds its own below).
pub(crate) const FLAGS: &[&str] = &[
    "position", "side", "now", "stop", "take", "after", "anyone", "fee", "ticket-coins", "ask-counterparty", "pay-bps", "previous", "at", "cancel", "replace", "ticket", "dir", "price", "prices", "t0", "script", "force", "no-wait",
    "reserve", "shade", "anchor", "registry", "registry-unchecked", "lib", "lib-unchecked", "gift", "to", "expiry", "days", "offer-coins", "small", "committee", "judge-stake", "execute",
    "units", "amount", "leave", "settle-script", "leg", "stop-keep", "take-keep", "stater", "market",
];

/// The flags of a ticket executed.
const EXECUTE: &[&str] = &["position", "ticket", "execute", "price", "prices", "t0", "script", "reserve", "stater", "lib", "lib-unchecked", "registry", "registry-unchecked"];

/// The flags of a part (`position withdraw --cut` of the 183 form; `position withdraw --cut` or `position mark --cut` of
/// the 249 form, with its reserves and its companion's copy).
const PART: &[&str] = &["position", "side", "units", "amount", "leave", "price", "prices", "t0", "script", "force", "no-wait", "reserve", "shade", "settle-script", "leg"];

/// The flags of the user's own close (`position close` of the form).
const NOW: &[&str] = &["position", "side", "now", "price", "prices", "t0", "script", "force", "no-wait", "reserve", "shade"];
/// The flags of a ticket placed, cancelled or replaced.
const TICKET: &[&str] = &["position", "side", "stop", "take", "after", "anyone", "fee", "ticket-coins", "dir", "anchor", "registry", "registry-unchecked", "script", "force", "replace", "cancel", "ticket", "leg", "market", "stop-keep", "take-keep"];
/// The flags of a close by both written partly signed.
const ASK: &[&str] = &["position", "side", "ask-counterparty", "pay-bps", "previous", "dir", "price", "prices", "t0", "script"];
/// The flags of a limit sale.
const AT: &[&str] = &["position", "side", "at", "gift", "to", "expiry", "days", "offer-coins", "anchor", "registry", "registry-unchecked", "script", "dir", "small", "force", "committee", "judge-stake"];

/// The pay toward the counterparty a close by both proposes where none is said: 5 basis points of the notional.
const PAY_BPS_DEFAULT: i64 = 5;
/// Two grid moves (5.38 basis points at one standard deviation each, rounded up): the room the tool keeps between a
/// stop's fill and the close band (2.6).
const BAND_ROOM_BPS: i64 = 11;
/// What the loop's levels are kept in, in its folder (one stop and one take-profit a market and direction).
pub(crate) const LEVELS_FILE: &str = "exits.json";
/// A ticket is renewed this long before ninety idle days (a week), so that nobody refunds it.
pub(crate) const RENEW_BEFORE: i64 = 7 * 864_000;

/// The position of either form.
#[derive(Clone)]
pub(crate) enum Pos {
    Two(Bilateral),
    Either(Either),
}

impl Pos {
    pub(crate) fn x(&self) -> &Bilateral {
        match self {
            Pos::Two(x) => x,
            Pos::Either(p) => &p.x,
        }
    }
    /// The `h` of a ticket of `side` naming leg `k` whose low and high levels keep `keep_lo` and `keep_hi` units of it
    /// (docs/DESIGN-LAYOUT-W3.md, 4.2).
    pub(crate) fn ticket_h(&self, side: i64, k: i64, keep_lo: i64, keep_hi: i64) -> R<[u8; 32]> {
        match self {
            Pos::Two(x) => exit::ticket_h_183(x, side, k, keep_lo, keep_hi).map_err(e),
            Pos::Either(p) => exit::ticket_h_249(p, side, k, keep_lo, keep_hi).map_err(e),
        }
    }
    pub(crate) fn behind(&self, side: i64) -> bool {
        matches!(self, Pos::Either(p) if p.behind(side))
    }
    /// Its state's hash.
    pub(crate) fn hash(&self) -> [u8; 32] {
        match self {
            Pos::Two(x) => x.hash(),
            Pos::Either(p) => p.hash(),
        }
    }
    /// Whether the exit note `n` is live on this position: its key the side's and its `hu` the side's now.
    pub(crate) fn holds(&self, n: &ExitNote) -> bool {
        self.on(n).is_some()
    }
    /// The ticket `n` on this position, its k the place of the leg it binds here (a merge or a net may move it:
    /// docs/DESIGN-LAYOUT-W3.md, 4.2).
    pub(crate) fn on(&self, n: &ExitNote) -> Option<ExitNote> {
        match self {
            Pos::Two(x) => n.on_183(x),
            Pos::Either(p) => n.on_249(p),
        }
    }
    /// Whether a ticket's level that keeps nothing, and its time, take its leg out of this position (docs/DESIGN-LEG-OUT.md,
    /// 2.3): of several legs on the 183 form; behind a reserve where a leg out is built (two to four legs, one side
    /// behind) and its apply takes one (one leg a market: `legs_mark_why`). Elsewhere (one leg; both sides behind; five or
    /// six legs) they close the whole; where two legs share a market behind a reserve, the side's own close does, and a
    /// stranger's execution waits for their net.
    pub(crate) fn takes_out(&self) -> bool {
        match self {
            Pos::Two(x) => x.legs.len() >= 2,
            Pos::Either(p) => p.legs_out_built() && p.legs_markable(),
        }
    }
    fn word(&self) -> &'static str {
        match self {
            Pos::Two(_) => "both margins in the position (183 bytes)",
            Pos::Either(p) if p.nb() == 2 => "both sides behind their own reserves (249 bytes)",
            Pos::Either(_) => "one side in the position and one behind its own reserve (249 bytes)",
        }
    }
}

// ---------------------------------------------------------------- a ticket's leg and keeps

thread_local! {
    /// The leg and the keeps of the tickets this process read or wrote, by the note's state (docs/DESIGN-LAYOUT-W3.md,
    /// 4.2): the note's state binds them inside its `h` and says nothing of them, so a ticket's file keeps them
    /// (`"ticket": {"k", "keep_lo", "keep_hi"}`), and so does an execution's `xn`, which a reader rebuilds the note from.
    static TICKETS: std::cell::RefCell<std::collections::HashMap<[u8; 32], (i64, i64, i64)>> = std::cell::RefCell::new(Default::default());
}

/// The leg and the keeps a transaction's payload says of the tickets it writes (`exit::ticket_payload`), known by their
/// note states: a hint, which `h` holds to the position.
pub(crate) fn tickets_told_by(payload: &[u8]) {
    for (h, k, lo, hi) in exit::tickets_of_payload(payload) {
        TICKETS.with(|m| m.borrow_mut().insert(h, (k, lo, hi)));
    }
}

/// The leg and the keeps of the ticket `n` known by its note's state.
pub(crate) fn ticket_known(n: &ExitNote) {
    TICKETS.with(|m| m.borrow_mut().insert(n.hash(), (n.k, n.keep_lo, n.keep_hi)));
}

/// The ticket an offer note is, where its `to` is the exit's mark: its leg and keeps as known (a file's, an
/// execution's `xn`), else of the whole on leg 1 (a ticket written before the statement layout).
pub(crate) fn note_of(o: &BilateralOffer) -> Option<ExitNote> {
    let n = ExitNote::of_offer(o)?;
    let (k, keep_lo, keep_hi) = TICKETS.with(|m| m.borrow().get(&o.hash()).copied()).unwrap_or((1, 0, 0));
    Some(ExitNote { k, keep_lo, keep_hi, ..n })
}

/// What a ticket's file keeps of it beside its note (`"ticket"`), read where the file says it.
pub(crate) fn ticket_file_read(o: &BilateralOffer, v: &Value) {
    let t = &v["ticket"];
    if let (Some(k), Some(lo), Some(hi)) = (t["k"].as_i64(), t["keep_lo"].as_i64(), t["keep_hi"].as_i64()) {
        TICKETS.with(|m| m.borrow_mut().insert(o.hash(), (k, lo, hi)));
    }
}

/// The `"ticket"` field of a ticket's file, where its leg and keeps are known.
pub(crate) fn ticket_file_field(o: &BilateralOffer) -> Option<Value> {
    TICKETS.with(|m| m.borrow().get(&o.hash()).copied()).map(|(k, lo, hi)| json!({"k": k, "keep_lo": lo, "keep_hi": hi}))
}

/// The position of an object read from its file, of either form.
pub(crate) fn pos_of(o: &BilateralObj) -> Option<Pos> {
    match o {
        BilateralObj::Position(x) => Some(Pos::Two(x.clone())),
        BilateralObj::Either(EitherObj::Position(p)) => Some(Pos::Either(p.clone())),
        _ => None,
    }
}

fn position_at(path: &str, node: &mut N, net: Network) -> R<(Loaded, Pos)> {
    let l = bc::load(path, node, net)?;
    let p = pos_of(&l.obj).ok_or_else(|| format!("--position is an {}, not a position of the live forms", l.obj.kind()))?;
    Ok((l, p))
}

fn side_of(a: &Args) -> R<i64> {
    match a.need("side")? {
        "a" => Ok(SIDE_A),
        "b" => Ok(SIDE_B),
        s => Err(format!("--side is a or b, not `{s}`")),
    }
}

fn side_word(side: i64) -> &'static str {
    if side == SIDE_A {
        "A"
    } else {
        "B"
    }
}

fn net_of(a: &Args) -> R<Network> {
    only(a, FLAGS)?;
    let said = a.get("network").unwrap_or("testnet-10");
    match Network::parse(said) {
        Ok(Network::Testnet10) => Ok(Network::Testnet10),
        Err(x) if a.has("submit") || a.has("node") => Err(format!("REFUSED: positions are sent to testnet-10 alone, never to `{said}`: {x}")),
        Err(x) => Err(x.to_string()),
    }
}

/// The flags of `a` that `allowed` (and every command's) does not take: the way out chosen takes none of them.
fn way_only(a: &Args, way: &str, allowed: &[&str]) -> R<()> {
    let mut v: Vec<&str> = allowed.to_vec();
    v.extend(["funder", "funding", "key", "node", "fee-rate", "fee-max", "out-dir", "no-save", "submit", "daa", "no-publish", "feed-log"]);
    a.with_only(FLAGS).only(&v).map_err(|x| format!("{x} ({way}: `position exit` takes it with another way out)"))
}

/// The ticket's fields: whether the side is long (its legs' net direction, of one market), or `None` (several markets,
/// or no net direction): then a ticket takes `--after`/`--anyone` alone.
pub(crate) fn side_long(x: &Bilateral, side: i64) -> Option<bool> {
    let first = x.legs.first()?;
    if x.legs.iter().any(|l| l.market != first.market) {
        return None;
    }
    let net: i128 = x.legs.iter().map(|l| if l.dir == LONG { l.size as i128 } else { -(l.size as i128) }).sum();
    if net == 0 {
        return None;
    }
    Some((net > 0) == (side == SIDE_A))
}

/// Whether the side stands at or above its maintenance and the tolerance where leg `k`'s market is at `p` (every leg of
/// that market at it, the others at their entries; every leg at `p` where `k` is none): the close band, below which a
/// close by another key is answered WRONG (docs/DESIGN-EXIT-ONE.md 2.6). A ticket's level reads leg k's price
/// (docs/DESIGN-LAYOUT-W3.md, 3.2). A side behind keeps no margin in the position: true.
pub(crate) fn above_band_at(pos: &Pos, side: i64, k: Option<i64>, p: i64) -> bool {
    if pos.behind(side) {
        return true;
    }
    let x = pos.x();
    let market = k.and_then(|k| x.legs.get((k as usize).wrapping_sub(1))).map(|l| l.market);
    let at = |l: &kpf_protocol::cross::XLeg| if market.is_none_or(|m| m == l.market) { p } else { l.entry };
    let gain: i128 = x.legs.iter().map(|l| kpf_protocol::thin::leg_gain_at(l, at(l)) as i128).sum();
    let m = if side == SIDE_A { x.a_margin as i128 + gain } else { x.b_margin as i128 - gain };
    let worth: i128 = x.legs.iter().map(|l| l.size as i128 * at(l) as i128 / l.scale.max(1) as i128).sum();
    m * BPS as i128 >= worth * (x.t.mmr_bps + x.t.g_bps) as i128
}

/// Whether `side` is long in leg `k` (a futures leg): the side's direction a ticket's levels on that leg are read by.
pub(crate) fn side_long_in(x: &Bilateral, side: i64, k: i64) -> Option<bool> {
    let l = x.legs.get((k as usize).wrapping_sub(1))?;
    (l.dir == LONG || l.dir == kpf_protocol::state::SHORT).then(|| (l.dir == LONG) == (side == SIDE_A))
}

/// The legs a side's tickets stand on (docs/DESIGN-LAYOUT-W3.md, "As built, a ticket a market"): the first leg of each
/// identity a ticket binds (`exit::leg_identity`: the leg's market, committee, scale, limit and direction), each with its
/// identity. A position of one market and direction has one; a merge across markets one a market. A side holds one
/// ticket a leg of these, at its market's levels.
pub(crate) fn ticket_legs(x: &Bilateral) -> Vec<(i64, Vec<u8>)> {
    let mut v: Vec<(i64, Vec<u8>)> = vec![];
    for k in 1..=x.legs.len() as i64 {
        if let Some(id) = exit::leg_identity(x, k) {
            if !v.iter().any(|(_, i)| *i == id) {
                v.push((k, id));
            }
        }
    }
    v
}

/// The identity of the leg the ticket `n` binds on `pos` (none where it is not live there): one ticket a position side
/// and leg identity.
pub(crate) fn ticket_leg(pos: &Pos, n: &ExitNote) -> Option<Vec<u8>> {
    exit::leg_identity(pos.x(), pos.on(n)?.k)
}

/// The leg a ticket of `x` is placed on or cancelled of: `--leg K` (1 by default), or `--market MARKET` (a market's file,
/// or its id in hex), the first leg of that market. None where neither is said and `whole` (a cancel of every ticket of
/// the side).
pub(crate) fn leg_named(a: &Args, x: &Bilateral, whole: bool) -> R<Option<i64>> {
    if a.has("market") {
        if a.has("leg") {
            return Err("--leg K or --market MARKET names the ticket's leg, not both".into());
        }
        let said = a.need("market")?;
        let m = if said.len() == 64 && said.chars().all(|c| c.is_ascii_hexdigit()) { hex32(said).map_err(e)? } else { crate::ccmds::market_parts(said)?.1 };
        return match x.legs.iter().position(|l| l.market == m) {
            Some(i) => Ok(Some(i as i64 + 1)),
            None => Err(format!("REFUSED: --market {said}: the position holds no leg of that market ({})", &to_hex(&m)[..16])),
        };
    }
    if whole && !a.has("leg") {
        return Ok(None);
    }
    let k = int_or(a, "leg", 1)?;
    if k < 1 || k as usize > x.legs.len() {
        return Err(format!("REFUSED: --leg {k}: the position has {} leg(s), 1 to {}", x.legs.len(), x.legs.len()));
    }
    Ok(Some(k))
}

/// The markets of `x`'s legs, each once.
fn markets_of(x: &Bilateral) -> usize {
    let mut m: Vec<[u8; 32]> = x.legs.iter().map(|l| l.market).collect();
    m.sort();
    m.dedup();
    m.len()
}

/// `position exit --position P --side a|b`: the one entrance (2.8).
pub(crate) fn exit_cmd(a: &Args) -> R<()> {
    let net = net_of(a)?;
    let ticket = ["stop", "take", "after", "anyone"].iter().any(|f| a.has(f));
    let ways = [a.has("now"), a.has("ask-counterparty"), a.has("at"), ticket || a.has("replace"), a.has("cancel"), a.has("execute"), a.has("units")];
    if ways.iter().filter(|w| **w).count() > 1 {
        return Err("one way out at a time: --now (your own close), a ticket (--stop, --take, --after, --anyone; --replace), --cancel, --ask-counterparty, --at, --execute or --units (a part)".into());
    }
    if a.has("units") {
        way_only(a, "--units (a part)", PART)?;
        return part_cmd(a, net);
    }
    if a.has("execute") {
        way_only(a, "--execute", EXECUTE)?;
        return execute_cmd(a, net);
    }
    if a.has("replace") && !ticket {
        return Err("--replace places the new ticket's levels: give --stop, --take, --after or --anyone".into());
    }
    if a.has("cancel") {
        way_only(a, "--cancel", TICKET)?;
        return cancel_cmd(a, net);
    }
    if ticket {
        way_only(a, "a ticket", TICKET)?;
        return ticket_cmd(a, net);
    }
    if a.has("ask-counterparty") {
        way_only(a, "--ask-counterparty", ASK)?;
        return ask_cmd(a, net);
    }
    if a.has("at") {
        way_only(a, "--at", AT)?;
        return at_cmd(a, net);
    }
    way_only(a, "your own close", NOW)?;
    now_cmd(a, net)
}

// ---------------------------------------------------------------- the user's own close

/// The user's own close at the last grid time: `position close` of the form, as it is.
fn now_cmd(a: &Args, net: Network) -> R<()> {
    let path = a.need("position")?;
    let (_, pos) = position_at(path, &mut None, net)?;
    println!("position exit: your own close of side {} ({}): coins about 75 s after its time once it stands its dispute period undisputed; its bond is held meanwhile", a.get("side").unwrap_or("?"), pos.word());
    let mut b = a.clone();
    b.unset("now");
    b.command = "position close".into();
    match pos {
        Pos::Two(_) => {
            for f in ["prices", "reserve", "shade"] {
                if b.has(f) {
                    return Err(format!("--{f} is of a position with a side behind a reserve: this one keeps both margins in it"));
                }
            }
            bc::state_cmd(&b, KIND_POSITION_CLOSE)
        }
        Pos::Either(_) => {
            for f in ["force", "no-wait"] {
                if b.has(f) {
                    return Err(format!("--{f} is of a position with both margins in it, not of this form"));
                }
            }
            crate::either_cmds::own_close(&b)
        }
    }
}

// ---------------------------------------------------------------- a part

/// `position exit --units N`: a part (docs/DESIGN-PORTS-LIVE.md 3.3; the founder's decision of 8 December 2026, section 8,
/// questions 2 and 3): the side's own withdrawal that also cuts its one leg by N units, `position withdraw --cut N` of the
/// 183 form; on the 249 form ("As built, parts on the 249 form (P2)") the side's own mark that cuts it, `position withdraw
/// --cut N` of a side in the position, `position mark --cut N` of a side behind its reserve.
fn part_cmd(a: &Args, net: Network) -> R<()> {
    let path = a.need("position")?;
    let (_, pos) = position_at(path, &mut None, net)?;
    let side = side_of(a)?;
    let mut b = a.clone();
    let units = a.need("units")?.to_string();
    b.unset("units");
    b.set("cut", &units);
    if let Pos::Either(p) = &pos {
        for f in ["force", "no-wait"] {
            if b.has(f) {
                return Err(format!("--{f} is of a position with both margins in it, not of this form"));
            }
        }
        let behind = p.behind(side);
        println!("position exit: a part of side {} ({}): your own mark that cuts your leg by {} units ({})", a.get("side").unwrap_or("?"), pos.word(), units, if behind { "`position mark --cut`: a side behind takes nothing out" } else { "`position withdraw --cut`" });
        b.command = if behind { "position mark" } else { "position withdraw" }.into();
        return crate::either_cmds::part(&b, behind);
    }
    for f in ["reserve", "shade", "settle-script"] {
        if b.has(f) {
            return Err(format!("--{f} is of a position with a side behind a reserve: this one keeps both margins in it"));
        }
    }
    println!("position exit: a part of side {} ({}): your own withdrawal that cuts your leg by {} units", a.get("side").unwrap_or("?"), pos.word(), units);
    b.command = "position withdraw".into();
    bc::state_cmd(&b, kpf_protocol::bilateral::KIND_POSITION_WITHDRAW)
}

// ---------------------------------------------------------------- a sale at a limit

fn at_cmd(a: &Args, net: Network) -> R<()> {
    let path = a.need("position")?;
    let (_, pos) = position_at(path, &mut None, net)?;
    let side = side_of(a)?;
    if pos.behind(side) {
        return Err("REFUSED: a side behind a reserve is not sold at a price. An exit is a close: an offered side behind facing a side in the position is taken by a newcomer in the position alone (KpfOfferTakeBehind), and a limit order behind a reserve (tag 32) would open a second position, not end this one. Close (`position exit`), a stop or a take-profit (`position exit --stop X --take Y`) serve it (docs/DESIGN-EXIT-ONE.md, 2.10)".into());
    }
    let mut b = a.with_only(&["funder", "funding", "key", "node", "fee-rate", "fee-max", "out-dir", "no-save", "submit", "daa", "no-publish", "network", "position", "gift", "to", "expiry", "days", "offer-coins", "anchor", "registry", "registry-unchecked", "script", "dir", "small", "force", "committee", "judge-stake"]);
    b.set("price", a.need("at")?);
    b.command = "offer place".into();
    println!("position exit --at: side {} offered at {} KAS (`offer place`): a newcomer that takes it pays you the price; nothing waits for it, and your own close or a ticket ends it", side_word(side), a.need("at")?);
    match pos {
        Pos::Two(x) => {
            // (`offer place` of this form offers the side of the funder's key: it is the side said here.)
            let f = crate::cmds::funder_and_keys(a, true)?.ok_or("--funder KEY: the side's own key offers it")?;
            if x.key_of(side) != Some(f.key) {
                return Err(format!("REFUSED: side {} is offered by its own key as --funder ({})", side_word(side), x.key_of(side).map(|k| p2pk_address(&k, net)).unwrap_or_default()));
            }
            bc::offer_place_cmd(&b)
        }
        Pos::Either(_) => {
            b.set("side", a.need("side")?);
            for f in ["dir", "small", "force", "committee", "judge-stake", "days"] {
                if b.has(f) {
                    return Err(format!("--{f} is of a position with both margins in it, not of this form"));
                }
            }
            crate::either_cmds::offer_side(&b)
        }
    }
}

// ---------------------------------------------------------------- the ticket

/// The levels the loop keeps, one stop and one take-profit a market and direction (2.9): `DIR/exits.json`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Levels {
    pub(crate) market: [u8; 32],
    pub(crate) long: bool,
    pub(crate) stop: i64,
    pub(crate) take: i64,
    /// The fee, the note's gift.
    pub(crate) fee: i64,
    /// What each ticket holds, the user's own coins (`exit::TICKET_VALUE_DEFAULT` where a folder written before says none).
    pub(crate) coins: i64,
    /// The units of the market's leg the stop and the take-profit keep (nothing: the whole; docs/DESIGN-LAYOUT-W3.md, 4.1).
    pub(crate) stop_keep: i64,
    pub(crate) take_keep: i64,
}

pub(crate) fn levels_read(dir: &Path) -> Vec<Levels> {
    let Ok(v) = read_json(&dir.join(LEVELS_FILE).display().to_string()) else { return vec![] };
    v.get("levels")
        .and_then(Value::as_array)
        .map(|l| {
            l.iter()
                .filter_map(|x| Some(Levels { market: hex32(x.get("market")?.as_str()?).ok()?, long: x.get("long")?.as_bool()?, stop: x.get("stop")?.as_i64()?, take: x.get("take")?.as_i64()?, fee: x.get("fee")?.as_i64()?, coins: x.get("coins").and_then(Value::as_i64).unwrap_or(exit::TICKET_VALUE_DEFAULT), stop_keep: x.get("stop_keep").and_then(Value::as_i64).unwrap_or(0), take_keep: x.get("take_keep").and_then(Value::as_i64).unwrap_or(0) }))
                .collect()
        })
        .unwrap_or_default()
}

fn levels_write(dir: &Path, all: &[Levels]) -> R<()> {
    let l: Vec<Value> = all.iter().map(|x| json!({"market": to_hex(&x.market), "long": x.long, "stop": x.stop, "take": x.take, "fee": x.fee, "coins": x.coins, "stop_keep": x.stop_keep, "take_keep": x.take_keep})).collect();
    write_json(&dir.join(LEVELS_FILE), &json!({"format": "kpf-exits/1", "levels": l}))
}

/// The levels of a market and direction set (nothing for none: the levels taken off).
fn levels_set(dir: &Path, l: Levels) -> R<()> {
    let mut all: Vec<Levels> = levels_read(dir).into_iter().filter(|x| !(x.market == l.market && x.long == l.long)).collect();
    if l.stop > 0 || l.take > 0 {
        all.push(l);
    }
    levels_write(dir, &all)
}

/// What the panel and the command say of a ticket before it is signed (2.3, 2.8, 2.9).
pub(crate) fn ticket_told(pos: &Pos, side: i64, n: &ExitNote, coins: i64, cap: i64, now: i64) -> Vec<String> {
    let g = pos.x().t.g_bps;
    let (lo_fill, hi_fill) = exit::fills_at(n.lo, n.hi, g);
    let mut v = vec![];
    let long = side_long_in(pos.x(), side, n.k);
    let (stop_word, take_word) = match long {
        Some(true) => ("STOP (the low level)", "TAKE PROFIT (the high level)"),
        Some(false) => ("TAKE PROFIT (the low level)", "STOP (the high level)"),
        None => ("the low level", "the high level"),
    };
    if let Some(f) = lo_fill {
        v.push(format!("{stop_word} at {} KAS: anyone may close side {} at a stated price at or below {} KAS (half the tolerance, {} basis points, past it): it fires once the committee's price is past the level by that room less the citation's spread", fmt_kas(n.lo as i128), side_word(side), fmt_kas(f as i128), exit::room_bps(g)));
    }
    if let Some(f) = hi_fill {
        v.push(format!("{take_word} at {} KAS: anyone may close side {} at a stated price at or above {} KAS (half the tolerance past it)", fmt_kas(n.hi as i128), side_word(side), fmt_kas(f as i128)));
    }
    // (Its leg and what each level keeps: docs/DESIGN-LAYOUT-W3.md, 4.1.)
    let units = pos.x().legs.get((n.k as usize).wrapping_sub(1)).map(|l| (l.size, l.scale)).unwrap_or((0, 1));
    let several = markets_of(pos.x()) > 1;
    let out = pos.takes_out();
    let said = |keep: i64| if keep == 0 && out { format!("takes leg {}'s market's leg out whole (docs/DESIGN-LEG-OUT.md: a leg out, the position going on with its other legs; it closes the position where leg {} is the only leg)", n.k, n.k) } else if keep == 0 && several { "closes the whole, every leg of every market (here no leg out applies: both sides behind, five or six legs, or two legs of one market behind a reserve, which wait for their net): your side's close".to_string() } else if keep == 0 { "closes the whole (every leg): your side's close".to_string() } else { format!("keeps {} of leg {}'s {} units: anyone parts leg {} down to them for the fee (a part through the ticket); the ticket stands after it, and this level cuts nothing again", fmt_units(keep, units.1), n.k, fmt_units(units.0, units.1), n.k) };
    v.push(format!("THE LEG: {} (its market's price at row {} fires the levels; the ticket binds its market, scale, limit and direction, so a net that moves the legs leaves it firing on nothing){}", n.k, n.k, if several { ". ONE TICKET A MARKET: this position holds legs of several markets; your side keeps one ticket on each market's leg, each at that market's levels (--leg K or --market MARKET), and a ticket of another market's leg stands beside this one" } else { "" }));
    if n.lo > 0 {
        v.push(format!("the low level {}", said(n.keep_lo)));
    }
    if n.hi > 0 {
        v.push(format!("the high level {}", said(n.keep_hi)));
    }
    if n.after > 0 && out {
        v.push(format!("LEG {} OUT BY ANYONE from DAA {} ({}): from then anyone may take side {}'s leg {} out at the market, the position going on (docs/DESIGN-LEG-OUT.md); no bond of yours. Watch one dispute period (600 DAA) after it, or have a delegate's loop watch: a price in the counterparty's favour stands unless disputed", n.k, n.after, if n.after <= now { "now" } else { "later" }, side_word(side), n.k));
    } else if n.after > 0 {
        v.push(format!("CLOSE BY ANYONE from DAA {} ({}): from then anyone may close side {} at the market; no bond of yours. Watch one dispute period (600 DAA) after it, or have a delegate's loop watch: a price in the counterparty's favour stands unless disputed", n.after, if n.after <= now { "now" } else { "later" }, side_word(side)));
    }
    v.push(format!("THE FEE: {} KAS, the ticket's gift, paid to whoever executes it {} At most what a late execution costs a stranger on this position's bond, {} KAS (review IR14-1), and 0.1 KAS at the least", fmt_kas(n.fee as i128), if pos.behind(side) { "out of the ticket's own coins (no reserve pays one) when its close is applied, and on no other end: a void, a wrong answer or a lapse pays it to nobody, and the coins it took of the ticket stay in the position, where its next execution takes them first." } else { "out of your side's own share, your due, when its close is applied, and on no other end: a void, a wrong answer or a lapse pays it to nobody and moves nothing of yours." }, fmt_kas(cap as i128)));
    v.push(format!("THE TICKET'S COINS: {} KAS, yours: an execution writes the ticket again (less its fee behind a reserve), and they come back to you at a cancel or a --replace. At 1 KAS a ticket weighs 40,000 grams of a block's storage mass (a ticket is an output under a covenant), and its transactions pay that mass at the relay floor's rate, so they rank with every other (review IR14-5)", fmt_kas(coins as i128)));
    v.push("THE LEVELS ARE PUBLIC: anyone reads the note. The price that decides is the committee's reading, which nobody moves by trading with you".into());
    v.push("WHAT ENDS IT: every act of your own key on your side (its statements, a part or a close among them, its hand-over or offer taken): your own operations take priority; a merge (a new birth); a net that moves leg k. NOT the counterparty's parts, marks, withdrawals or hand-over, a part another key executes through the ticket, an addition by anyone, or a statement of the counterparty's that comes back (docs/DESIGN-LAYOUT-W3.md, 4.1). A level whose keep is at or above leg k's units cuts nothing. Your loop (`executor run --keys`, job exits) spends a dead ticket at once and places the market's levels again".into());
    v.push("TIMES (an idle chain; under load each transaction waits its turn at the fee it pays): an Executor states it within a grid time or two of the crossing (100 DAA each, about 10 s); the coins come about 75 s after its time, once it stands its dispute period (600 DAA) undisputed; disputed, about 40 s more with the committee's note; the members silent, its point lapses at t0 + 2,500 DAA (about 4.2 min), and your own close follows at once".into());
    v.push("WHO EXECUTES IT: anyone (an Executor, the counterparty, your own loop) states your side's close, or a part of leg k where the level keeps units, through it once a level's line or its time is passed (`position exit --execute`; the loop's job exits); the fee is paid to that stater when the close or the part is applied, and on no other end. Another key's execution writes none of your time: your own close is never held by it, and the ticket stands after any execution that does not stand, and after another key's part that does".into());
    v
}

/// Units of a leg of the scale `scale`, in whole units (base units where they do not divide).
fn fmt_units(u: i64, scale: i64) -> String {
    if scale > 0 && u % scale == 0 {
        format!("{}", u / scale)
    } else {
        format!("{u} base units")
    }
}

/// The fee said (`--fee KAS`: 0.2, or the bound where that is less, by default), held to 0.1 KAS and `exit::fee_cap` of
/// the side's bond (what a late execution costs a stranger on this position: review IR14-1); and the ticket's coins (`--ticket-coins KAS`, 1 by default), its fee and a note's
/// least at the least. Returns the fee, its bound and the coins.
fn fee_of(a: &Args, pos: &Pos, side: i64) -> R<(i64, i64, i64)> {
    let bond = pos.x().bond_of(side);
    let cap = exit::fee_cap(bond);
    let fee = if a.has("fee") { price(a, "fee")? } else { exit::EXIT_FEE_DEFAULT.min(cap) };
    if fee < kpf_protocol::bilateral::PAY_MIN {
        return Err(format!("REFUSED: --fee {} KAS is below a payment, 0.1 KAS: the fee is an entry of the close", fmt_kas(fee as i128)));
    }
    if fee > cap {
        return Err(format!("REFUSED: --fee {} KAS is above what a late execution costs a stranger on this position, {} KAS (a quarter of the bond {} KAS less 0.1, 0.1 at the least; review IR14-1). Nothing is sent", fmt_kas(fee as i128), fmt_kas(cap as i128), fmt_kas(bond as i128)));
    }
    let coins = if a.has("ticket-coins") { price(a, "ticket-coins")? } else { exit::TICKET_VALUE_DEFAULT };
    if coins < fee + kpf_protocol::bilateral::NOTE_MIN {
        return Err(format!("REFUSED: --ticket-coins {} KAS: a ticket holds its fee and a note's least, {} KAS at the least", fmt_kas(coins as i128), fmt_kas((fee + kpf_protocol::bilateral::NOTE_MIN) as i128)));
    }
    Ok((fee, cap, coins))
}

/// The tickets of `side` of `key` in the folder `dir` or the files `--ticket`: each with whether it is live on `pos`.
fn tickets_of(a: &Args, pos: &Pos, side: i64, key: &[u8; 32], lib: &[u8; 32], node: &mut N, net: Network) -> R<Vec<(String, Loaded, ExitNote, bool)>> {
    let mut out = vec![];
    let mut files: Vec<String> = a.all("ticket").iter().map(|s| s.to_string()).collect();
    let positions: Vec<Pos> = match a.get("dir") {
        Some(dir) => {
            let objs = bc::loaded_in(dir, node, net)?;
            for (p, l) in &objs {
                if matches!(&l.obj, BilateralObj::Offer(o) if note_of(o).is_some()) && !files.contains(p) {
                    files.push(p.clone());
                }
            }
            objs.iter().filter_map(|(_, l)| pos_of(&l.obj)).collect()
        }
        None => vec![],
    };
    for f in files {
        let l = bc::load(&f, node, net)?;
        let BilateralObj::Offer(o) = &l.obj else { return Err(format!("{f} is an {}, not a ticket", l.obj.kind())) };
        let Some(n) = note_of(o) else { return Err(format!("{f} is an offered side, not a ticket (its `to` is not the exit's mark)")) };
        if n.key != *key || n.side != side || l.lib != *lib {
            continue;
        }
        let live = pos.holds(&n);
        // (Review IR12-9: a dead ticket of the side's key, of no position of the folder, is spent too: a dead note is
        // only dormant.)
        if live || !positions.iter().any(|p| p.holds(&n)) {
            out.push((f, l, n, live));
        }
    }
    Ok(out)
}

/// The tickets given cancelled, one transaction each, each chained on what the one before left (the funder's coins it
/// paid back and the copy of `KpfOfferPlaceBilateral` it wrote). Returns the coins and the copy the next goes on with.
#[allow(clippy::too_many_arguments)]
pub(crate) fn cancel_tickets(a: &Args, net: Network, node: &mut N, lib: &[u8; 32], tickets: &[(String, Loaded, ExitNote, bool)], keys: &KeySet, fu: Vec<KeyUtxo>, copies: &mut bc::Copies) -> R<Vec<KeyUtxo>> {
    let fk = fu.first().map(|c| c.key).ok_or("no coin of the funder")?;
    let mut fu = fu;
    for (path, l, n, live) in tickets {
        if !keys.has(&n.key) {
            return Err(format!("REFUSED: a ticket is cancelled by its key ({}), which is not given (--funder, or --key)", p2pk_address(&n.key, net)));
        }
        println!("the ticket {path} ({}): cancelled, its {} KAS back to you", if *live { "live on this position" } else { "dead: of no position of the folder" }, fmt_kas(l.f.amount as i128));
        let script = copies.copy(a, lib, "KpfOfferCancelNote", node, net)?;
        let b = tb::bilateral_offer_cancel(lib, &bc::live(l, n.offer()), &script, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
        let sg = b.sign(keys).map_err(e)?;
        bc::sent(a, "position exit --cancel (KpfOfferPlaceBilateral.cancel)", &sg, net, node, lib, &[Made2::Script(1, "KpfOfferPlaceBilateral")])?;
        let id = sg.tx.id();
        let spk = kpf_protocol::tx::p2pk_spk(&fk);
        fu = sg.tx.outputs.iter().enumerate().filter(|(_, o)| o.script_public_key == spk && o.covenant.is_none()).map(|(i, o)| KeyUtxo { outpoint: TransactionOutpoint { transaction_id: id, index: i as u32 }, amount: o.value, daa: 0, key: fk }).collect();
        copies.sent(&sg.tx);
        if fu.is_empty() {
            return Err("the cancel left the funder no coin to go on with: run the command again".into());
        }
    }
    Ok(fu)
}

fn cancel_cmd(a: &Args, net: Network) -> R<()> {
    let mut node = connect(a)?;
    let (l, pos) = position_at(a.need("position")?, &mut node, net)?;
    let side = side_of(a)?;
    let key = pos.x().key_of(side).ok_or("a side is a or b")?;
    if !a.has("dir") && !a.has("ticket") {
        return Err("--cancel spends the side's tickets of --ticket FILE (one or more), or those in the folder --dir DIR (with every dead ticket of the side's key there)".into());
    }
    // (One ticket a position side and market: `--leg K` or `--market MARKET` cancels that leg's alone, with the dead ones;
    // neither, every ticket of the side.)
    let x = pos.x().clone();
    let k = leg_named(a, &x, true)?;
    let id = k.and_then(|k| exit::leg_identity(&x, k));
    let mut tickets = tickets_of(a, &pos, side, &key, &l.lib, &mut node, net)?;
    if let Some(id) = &id {
        tickets.retain(|t| !t.3 || ticket_leg(&pos, &t.2).as_ref() == Some(id));
    }
    if tickets.is_empty() {
        println!("no ticket of side {}{} stands: nothing to cancel", side_word(side), k.map(|k| format!(" on leg {k}'s market")).unwrap_or_default());
        return Ok(());
    }
    let (_, keys, fu) = funding(a, net, &mut node)?;
    cancel_tickets(a, net, &mut node, &l.lib, &tickets, &keys, fu, &mut bc::Copies::default())?;
    if let Some(dir) = a.get("dir") {
        // (The levels of the leg's market and the side's direction there; of every market and direction the side holds
        // where no leg is named. A position of one market keeps the levels of its net direction, as built.)
        let mut off: Vec<([u8; 32], bool)> = vec![];
        match k {
            Some(k) => off.extend(side_long_in(&x, side, k).map(|lg| (x.legs[k as usize - 1].market, lg))),
            None if markets_of(&x) == 1 => off.extend(side_long(&x, side).map(|lg| (x.legs[0].market, lg))),
            None => off.extend(ticket_legs(&x).iter().filter_map(|(k, _)| side_long_in(&x, side, *k).map(|lg| (x.legs[*k as usize - 1].market, lg)))),
        }
        off.dedup();
        for (market, long) in &off {
            levels_set(Path::new(dir), Levels { market: *market, long: *long, stop: 0, take: 0, fee: 0, coins: 0, stop_keep: 0, take_keep: 0 })?;
        }
        if !off.is_empty() {
            println!("the market's levels of this direction are taken off {dir}/{LEVELS_FILE}{}: the loop places no ticket at them", if off.len() > 1 { format!(" (of the {} markets and directions your side holds here)", off.len()) } else { String::new() });
        }
    }
    Ok(())
}

/// The ticket of the flags, of `side` of `pos`, placed (after the side's standing tickets are cancelled, `--replace`).
fn ticket_cmd(a: &Args, net: Network) -> R<()> {
    let mut node = connect(a)?;
    let path = a.need("position")?;
    let (l, pos) = position_at(path, &mut node, net)?;
    let side = side_of(a)?;
    let x = pos.x().clone();
    let key = x.key_of(side).ok_or("a side is a or b")?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if !keys.has(&key) {
        return Err(format!("REFUSED: a ticket is a promise in its side's name: side {}'s key ({}) signs it (--funder, or --key)", side_word(side), p2pk_address(&key, net)));
    }
    // (The ticket names its leg, k: its levels read row k's price, its part cuts leg k, and it binds leg k's market,
    // committee, scale, limit and direction (docs/DESIGN-LAYOUT-W3.md, 4.1). Each level keeps the units of leg k it says,
    // nothing for the whole: a close. `--market MARKET` names the first leg of that market.)
    let k = leg_named(a, &x, false)?.unwrap_or(1);
    let leg = x.legs[k as usize - 1];
    let long = side_long_in(&x, side, k);
    let (stop, take) = (if a.has("stop") { Some(price(a, "stop")?) } else { None }, if a.has("take") { Some(price(a, "take")?) } else { None });
    if (stop.is_some() || take.is_some()) && long.is_none() {
        return Err(format!("REFUSED: leg {k} is not a futures leg: its levels are read by no direction"));
    }
    let keep_of = |f: &str| -> R<i64> { if a.has(f) { crate::args::parse_amount(a.need(f)?, leg.scale) } else { Ok(0) } };
    let (stop_keep, take_keep) = (keep_of("stop-keep")?, keep_of("take-keep")?);
    for (f, kp, lv) in [("stop-keep", stop_keep, stop), ("take-keep", take_keep, take)] {
        if kp != 0 && lv.is_none() {
            return Err(format!("REFUSED: --{f} keeps units at a level not said"));
        }
        if kp < 0 || kp >= leg.size {
            return Err(format!("REFUSED: --{f} keeps {} of leg {k}'s {} units: a level keeps fewer than the leg has (all of them cuts nothing), and nothing means the whole", kp, leg.size));
        }
    }
    // (A part of several legs behind a reserve, build LEGS (docs/DESIGN-LAYOUT-W3.md 3.3, 4.3): of two to four legs, one a
    // market, one side behind and the other in the position. Elsewhere a level that keeps units would fire nothing.)
    if let Pos::Either(e) = &pos {
        if x.legs.len() > 1 && (stop_keep != 0 || take_keep != 0) {
            if let Some(why) = e.legs_mark_why() {
                return Err(format!("REFUSED: a level that keeps units of this position fires no part: {why}. Keep nothing (the whole), or net or close first"));
            }
        }
    }
    let (lo, hi) = exit::levels(long.unwrap_or(true), stop, take);
    let (keep_lo, keep_hi) = if long.unwrap_or(true) { (stop_keep, take_keep) } else { (take_keep, stop_keep) };
    let now_daa = if a.has("anyone") || a.has("daa") || node.is_some() { Some(now(a, &mut node)? as i64) } else { None };
    let after = if a.has("anyone") {
        let t = now_daa.ok_or("--anyone is from the next grid time: give --daa NOW, or --node URL")?;
        (t + 99).div_euclid(100) * 100
    } else if a.has("after") {
        int_or(a, "after", 0)?
    } else {
        0
    };
    if after > 0 && after % 100 != 0 {
        return Err(format!("REFUSED: --after {after} is off the members' grid of 100 DAA: a statement is of a grid time"));
    }
    let (fee, cap, coins) = fee_of(a, &pos, side)?;
    let n = ExitNote { hu: pos.ticket_h(side, k, keep_lo, keep_hi)?, key, side, lo, hi, after, expiry: 0, fee, k, keep_lo, keep_hi };
    n.check(coins).map_err(|x| format!("REFUSED: {x}"))?;
    ticket_known(&n);
    // (The band, 2.6 and review IR12-8: a stop whose fill lies within two grid moves of the close band may be executed by
    // nobody but you; one below it by nobody but you, ever.)
    if let (Some(s), Some(lg)) = (stop, long) {
        let (lf, hf) = exit::fills_at(lo, hi, x.t.g_bps);
        let fill = if lg { lf } else { hf }.unwrap_or(s);
        let check = if lg { fill as i128 * (BPS - BAND_ROOM_BPS) as i128 / BPS as i128 } else { fill as i128 * (BPS + BAND_ROOM_BPS) as i128 / BPS as i128 } as i64;
        if !above_band_at(&pos, side, Some(k), check) {
            let msg = format!("the stop at {} KAS fills at {} KAS, within two grid moves ({BAND_ROOM_BPS} basis points) of the close band, the maintenance and the tolerance (docs/DESIGN-EXIT-ONE.md 2.6): there a close by another key is answered WRONG, so nobody but you executes it", fmt_kas(s as i128), fmt_kas(fill as i128));
            if !a.has("force") {
                return Err(format!("REFUSED: {msg}. Move the stop away from the band, or --force"));
            }
            println!("WARNING: {msg} (--force)");
        }
    }
    // (Review IR14-2 is closed on chain: a side's two positions of one stamp have two births of that side
    // (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH"), which its ticket's `h` binds, so a ticket of one is refused
    // on the other. The tool's guard of twins left with it: twins by descent (the sort's R and Q') fit one ticket of Y's
    // by design.)
    let lib = l.lib;
    let mut copies = bc::Copies::default();
    let mut fu = fu;
    let mut standing = if a.has("dir") || a.has("ticket") { tickets_of(a, &pos, side, &key, &lib, &mut node, net)? } else { vec![] };
    // (One ticket a position side and leg identity, a market and direction (docs/DESIGN-LAYOUT-W3.md, "As built, a ticket
    // a market"): a live ticket of another leg stands beside this one, untouched; the dead ones go.)
    let id = exit::leg_identity(&x, k).ok_or("the ticket names no leg of the position")?;
    let beside: Vec<String> = standing.iter().filter(|t| t.3 && ticket_leg(&pos, &t.2).as_ref() != Some(&id)).map(|t| t.0.clone()).collect();
    standing.retain(|t| !beside.contains(&t.0));
    for p in &beside {
        println!("the ticket {p} of side {} stands on another market's leg of this position: it stays (one ticket a market)", side_word(side));
    }
    if a.has("replace") {
        if standing.is_empty() {
            println!("--replace: no ticket of side {} stands in the folder: one is placed", side_word(side));
        } else {
            // (One transaction, KpfOfferPlaceBilateral.replace: the standing tickets in, three at the most, the new one
            // out, their coins moved; side {} is never without a ticket. More than three: the rest spent before.)
            let (first, rest) = standing.split_at(standing.len().min(3));
            if !rest.is_empty() {
                fu = cancel_tickets(a, net, &mut node, &lib, rest, &keys, fu, &mut copies)?;
            }
            println!("position exit: a ticket of side {} of {} ({})", side_word(side), path, pos.word());
            for line in ticket_told(&pos, side, &n, coins, cap, now_daa.unwrap_or(0)) {
                println!("{line}");
            }
            println!("--replace: ONE TRANSACTION (KpfOfferPlaceBilateral.replace): {} standing ticket(s) in, the new one out, their coins moved into it", first.len());
            let olds: Vec<(String, OLive<BilateralOffer>)> = first.iter().map(|(p, l, n, _)| (p.clone(), bc::live(l, n.offer()))).collect();
            replace_tickets(a, net, &mut node, &lib, &olds, &[(n, coins)], &keys, fu, &mut copies)?;
            if let (Some(dir), Some(lg)) = (a.get("dir"), long) {
                if stop.is_some() || take.is_some() {
                    levels_set(Path::new(dir), Levels { market: leg.market, long: lg, stop: stop.unwrap_or(0), take: take.unwrap_or(0), fee, coins, stop_keep, take_keep })?;
                }
            }
            return Ok(());
        }
    } else if standing.iter().any(|t| t.3) {
        return Err(format!("REFUSED: a ticket of side {} stands on this position ({}{}): one ticket a position side and market. --replace replaces it, --cancel cancels it", side_word(side), standing.iter().find(|t| t.3).map(|t| t.0.as_str()).unwrap_or(""), if markets_of(&x) > 1 { format!(", on leg {k}'s market and direction") } else { String::new() }));
    } else if !standing.is_empty() {
        println!("dead tickets of side {}'s key stand in the folder: cancelled first (review IR12-9: a dead note is only dormant)", side_word(side));
        fu = cancel_tickets(a, net, &mut node, &lib, &standing, &keys, fu, &mut copies)?;
    }
    let anchor = bc::anchor_bilateral_of(a, &lib, &mut node, net)?;
    if anchor.id != Some(l.f.covenant_id) {
        return Err("REFUSED: the anchor is not of the position's registry: the ticket would stand under another id".into());
    }
    println!("position exit: a ticket of side {} of {} ({})", side_word(side), path, pos.word());
    for line in ticket_told(&pos, side, &n, coins, cap, now_daa.unwrap_or(0)) {
        println!("{line}");
    }
    let o: BilateralOffer = n.offer();
    // (The leg and the keeps in the payload, where they are not of the whole of leg 1: anyone who would execute it reads
    // them there, docs/DESIGN-LAYOUT-W3.md 4.2.)
    let script = copies.copy(a, &lib, "KpfOfferPlaceOne", &mut node, net)?;
    let b = tb::bilateral_offer_place_noted(&lib, &anchor, &script, &o, coins as u64, Payer { funds: &fu, change_to: fk, rate: rate(a)? }, exit::ticket_payload(&[n])).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    bc::sent(a, "position exit: a ticket (KpfOfferPlaceBilateral.place)", &sg, net, &mut node, &lib, &[Made2::Obj(0, BilateralObj::Offer(o), None), Made2::Script(1, "KpfOfferPlaceBilateral"), Made2::Obj(2, BilateralObj::Anchor, None)])?;
    if let (Some(dir), Some(lg)) = (a.get("dir"), long) {
        if stop.is_some() || take.is_some() {
            levels_set(Path::new(dir), Levels { market: leg.market, long: lg, stop: stop.unwrap_or(0), take: take.unwrap_or(0), fee, coins, stop_keep, take_keep })?;
            println!("ONE TP/SL A MARKET: the levels of this market's {} side are kept in {dir}/{LEVELS_FILE}: the loop keeps a ticket at them on every position side of yours there, on that market's leg (a position of several markets holds one ticket a market)", if lg { "long" } else { "short" });
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- the counterparty's close by both

/// The previous partial's funding coin and the coin its carrier wrote (`--previous FILE`, or the one kept in `DIR` for
/// this position, or the one this command wrote in its out folder for it: review IR14-4, so that a rebuild without the
/// flags still spends it). A file written before the carrier has no `next`.
fn previous_ask(a: &Args, kept: Option<&PathBuf>, written: &Path) -> R<Option<(KeyUtxo, Option<KeyUtxo>, String)>> {
    let path = match (a.get("previous"), kept) {
        (Some(p), _) => p.to_string(),
        (None, Some(k)) if k.exists() => k.display().to_string(),
        _ if written.exists() => written.display().to_string(),
        _ => return Ok(None),
    };
    let v = read_json(&path)?;
    let c = v.get("coin").ok_or_else(|| format!("{path}: no `coin`: not a partial `position exit --ask-counterparty` wrote"))?;
    let coin = coin_of(c).map_err(|x| format!("{path}: the coin's {x}"))?;
    let next = match v.get("next").filter(|n| !n.is_null()) {
        Some(n) => Some(coin_of(n).map_err(|x| format!("{path}: the next coin's {x}"))?),
        None => None,
    };
    Ok(Some((coin, next, path)))
}

/// A coin as a partial's file writes it.
pub(crate) fn coin_json(c: &KeyUtxo) -> Value {
    json!({"txid": c.outpoint.transaction_id.to_string(), "index": c.outpoint.index, "amount": c.amount, "daa": c.daa, "key": to_hex(&c.key)})
}

/// A coin of a partial's file.
pub(crate) fn coin_of(c: &Value) -> R<KeyUtxo> {
    let txid = c.get("txid").and_then(Value::as_str).ok_or("txid")?;
    Ok(KeyUtxo {
        outpoint: TransactionOutpoint { transaction_id: kaspa_consensus_core::Hash::from_bytes(hex32(txid).map_err(e)?), index: c.get("index").and_then(Value::as_u64).unwrap_or(0) as u32 },
        amount: c.get("amount").and_then(Value::as_u64).ok_or("amount")?,
        daa: c.get("daa").and_then(Value::as_u64).unwrap_or(0),
        key: hex32(c.get("key").and_then(Value::as_str).ok_or("key")?).map_err(e)?,
    })
}

/// What the coin split for a first partial holds: 1 KAS (it pays the close's fee, its change back to the user).
const ASK_COIN: u64 = 100_000_000;
/// The least a carrier's coins hold before the funder's coin is added (the next partial is funded by what it writes).
const ASK_COIN_LEAST: u64 = 50_000_000;

/// A carrier's file name: the partial read from the chain, of the position `pid`, carried by `txid`.
pub(crate) fn ask_file_name(pid: &str, txid: &str) -> String {
    format!("exit-ask-{pid}-{}.json", &txid[..16.min(txid.len())])
}

/// The prices of the reading: `--prices X,Y,...` one a leg, `--price X` every leg, or the feed's last reading.
fn reading(a: &Args, x: &Bilateral) -> R<(Vec<i64>, i64)> {
    let n = x.legs.len();
    let t0 = if a.has("t0") { int_or(a, "t0", 0)? } else if a.has("feed-log") { crate::reserve_cmds::tick_pick(a)?.0 } else { 0 };
    if let Some(list) = a.get("prices") {
        let v: Vec<i64> = list.split(',').map(|s| crate::args::parse_amount(s.trim(), 100_000_000)).collect::<R<Vec<i64>>>()?;
        if v.len() != n {
            return Err(format!("--prices gives one price a leg: the position has {n} leg(s)"));
        }
        return Ok((v, t0));
    }
    let p = if a.has("price") {
        price(a, "price")?
    } else if a.has("feed-log") {
        crate::reserve_cmds::tick_pick(a)?.1
    } else {
        return Err("give --price KAS (your reading), --prices X,Y,... or --feed-log FILE".into());
    };
    if x.legs.iter().any(|l| l.market != x.legs[0].market) {
        return Err("REFUSED: the position's legs are of several markets: give --prices X,Y,... one a leg".into());
    }
    Ok((vec![p; n], t0))
}

/// `--ask-counterparty`: a close by both at the user's reading, the payouts moved `--pay-bps` of the notional toward the
/// counterparty, funded by one coin of the user's and signed by the user over the whole transaction, written partly
/// signed for the counterparty (`key sign`). A rebuild first spends the previous partial's coin (review IR12-7).
fn ask_cmd(a: &Args, net: Network) -> R<()> {
    let mut node = connect(a)?;
    let path = a.need("position")?;
    let (l, pos) = position_at(path, &mut node, net)?;
    let side = side_of(a)?;
    let other = 3 - side;
    let x = pos.x().clone();
    let (key, okey) = (x.key_of(side).ok_or("the side")?, x.key_of(other).ok_or("the side")?);
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if !keys.has(&key) {
        return Err(format!("REFUSED: side {}'s key ({}) proposes the close by both: give it (--funder, or --key)", side_word(side), p2pk_address(&key, net)));
    }
    if fk != key {
        return Err("REFUSED: the close by both is funded by one coin of the side's own key: give that key as --funder".into());
    }
    let pay_bps = int_or(a, "pay-bps", PAY_BPS_DEFAULT)?;
    if !(0..=500).contains(&pay_bps) {
        return Err("--pay-bps is 0 to 500".into());
    }
    let (prices, t0) = reading(a, &x)?;
    let held = l.f.amount as i64;
    let notional: i128 = x.legs.iter().zip(&prices).map(|(g, p)| g.size as i128 * *p as i128 / g.scale.max(1) as i128).sum();
    let shift = (notional * pay_bps as i128 / BPS as i128) as i64;
    let pid = to_hex(&blake_pid(&x))[..16].to_string();
    let kept = a.get("dir").map(|d| Path::new(d).join(format!("exit-ask-{pid}.json")));
    let r = rate(a)?;
    let lib = l.lib;
    // (IR12-7, carried on chain: the previous partial stays valid until its coin is spent. The carrier, the transaction
    // that brings the new partial to the counterparty in its payload, spends that coin, so the counterparty can land
    // the latest alone. The new partial is funded by the coin the carrier before wrote: no transaction carries a
    // partial that spends its own output. A first partial is funded by a coin split from the funder's.)
    let written = out_dir(a, false).join(format!("exit-ask-{pid}.json"));
    let prev = previous_ask(a, kept.as_ref(), &written)?;
    if let Some((c, n, from)) = &prev {
        if c.key != fk || n.as_ref().is_some_and(|n| n.key != fk) {
            return Err(format!("REFUSED: the previous partial ({from}) is funded by another key's coin: its own key spends it"));
        }
    }
    let taken: Vec<TransactionOutpoint> = prev.iter().flat_map(|(c, n, _)| std::iter::once(c.outpoint).chain(n.iter().map(|n| n.outpoint))).collect();
    let mut free: Vec<KeyUtxo> = fu.iter().filter(|c| !taken.contains(&c.outpoint)).cloned().collect();
    let mut carried: Vec<KeyUtxo> = prev.iter().map(|(c, _, _)| c.clone()).collect();
    let coin = match &prev {
        Some((_, Some(next), from)) if next.amount >= ASK_COIN_LEAST => {
            println!("the previous partial ({from}) stays valid until its coin is spent: the carrier of this one spends it, to your own key (review IR12-7), and this one is funded by the coin the previous carrier wrote");
            next.clone()
        }
        _ => {
            if let Some((_, _, from)) = &prev {
                println!("the previous partial ({from}) stays valid until its coin is spent: the carrier of this one spends it, to your own key (review IR12-7)");
            }
            let f = free.first().cloned().ok_or("no coin of the funder beside the previous partial's: give --funding with another coin")?;
            free.remove(0);
            let b = thb::send(&fk, ASK_COIN, vec![], Payer { funds: std::slice::from_ref(&f), change_to: fk, rate: r }).map_err(e)?;
            let sg = b.sign(&keys).map_err(e)?;
            println!("a coin of {} KAS for the partial: the carrier that brings it to the counterparty cannot hold it (its signature covers the coin, whose id covers the carrier's payload)", fmt_kas(ASK_COIN as i128));
            bc::sent(a, "position exit --ask-counterparty: a coin for the partial", &sg, net, &mut node, &lib, &[])?;
            let spk = kpf_protocol::tx::p2pk_spk(&fk);
            let mine: Vec<(usize, u64)> = sg.tx.outputs.iter().enumerate().filter(|(_, o)| o.script_public_key == spk).map(|(i, o)| (i, o.value)).collect();
            let at = |i: usize, v: u64| KeyUtxo { outpoint: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, amount: v, daa: 0, key: fk };
            let (ci, cv) = *mine.iter().find(|(_, v)| *v == ASK_COIN).ok_or("the split wrote no coin for the partial")?;
            carried.extend(mine.iter().filter(|(i, _)| *i != ci).map(|(i, v)| at(*i, *v)));
            at(ci, cv)
        }
    };
    if carried.iter().map(|c| c.amount).sum::<u64>() < ASK_COIN_LEAST {
        let f = free.first().cloned().ok_or("the carrier's coins are below 0.5 KAS and the funder has no other coin: give --funding with another coin")?;
        carried.push(f);
    }
    let funds = vec![coin.clone()];
    let title = "position exit --ask-counterparty";
    let (mk, states, said): (Box<dyn Fn(thb::Swap) -> R<OBuilt>>, Vec<BilateralObj>, String) = match &pos {
        Pos::Two(x) => {
            if x.legs.iter().zip(&prices).any(|(g, p)| *p <= 0 || *p > g.price_max) {
                return Err("REFUSED: a price is above its market's limit or not above nothing".into());
            }
            let due = |s: i64| due_at_t(x, s, &prices, t0);
            let (mine, theirs) = (due(side) + (held - x.pot()).max(0), due(other));
            let moved = shift.min(mine);
            let (to_me, to_them) = (mine - moved, theirs + moved);
            let (to_a, to_b) = if side == SIDE_A { (to_me, to_them) } else { (to_them, to_me) };
            let script = bc::script_in(a, &lib, "KpfBiCloseBoth", &mut node, net)?;
            let lx = bc::live(&l, x.clone());
            let funds2 = funds.clone();
            let said = format!("you (side {}) are paid {} KAS and the counterparty {} KAS: at your reading its due and {} KAS more ({pay_bps} basis points of the notional, {} KAS)", side_word(side), fmt_kas(to_me as i128), fmt_kas(to_them as i128), fmt_kas(moved as i128), fmt_kas(notional));
            let mk = move |f: thb::Swap| -> R<OBuilt> {
                let sw = OLive { s: Bilateral { a_key: f(lx.s.a_key), b_key: f(lx.s.b_key), ..lx.s.clone() }, ..lx.clone() };
                tb::bilateral_close_both(&lib, &sw, &script, to_a, to_b, Payer { funds: &thb::swap_funds(&funds2, f), change_to: f(fk), rate: r }).map_err(e)
            };
            (Box::new(mk), vec![BilateralObj::Position(x.clone())], said)
        }
        Pos::Either(p) => {
            let end = p.both_at_prices(&prices, t0, held).map_err(e)?;
            if end.note.asked != 0 {
                return Err(format!("REFUSED: at your reading the reserve behind side {} would owe {} KAS: a close by both asks a reserve nothing (rebuild D). Close by a statement (`position exit`), whose price anyone may dispute. Nothing is sent", side_word(end.note.side), fmt_kas(end.note.asked as i128)));
            }
            let (mut to_a, mut to_b) = match end.due {
                Some((k, d)) if k == p.x.a_key => (d, 0),
                Some((_, d)) => (0, d),
                None => (0, 0),
            };
            let mine_in = !p.behind(side);
            let moved = if mine_in {
                let mine = if side == SIDE_A { &mut to_a } else { &mut to_b };
                let m = shift.min(*mine);
                *mine -= m;
                m
            } else {
                0
            };
            if side == SIDE_A {
                to_b += moved;
            } else {
                to_a += moved;
            }
            let ns = end.note.side;
            let note_value = end.note_value;
            let script = bc::script_in(a, &lib, p.named("KpfBiCloseBothBehind"), &mut node, net)?;
            let lp = bc::live(&l, p.clone());
            let funds2 = funds.clone();
            let note = p.closed_both(ns, 0).map_err(e)?;
            let said = format!("{}; {} KAS to the counterparty's key ({pay_bps} basis points of the notional, {} KAS{})", end.due.map(|d| format!("the side in the position is paid {} KAS at your reading", fmt_kas(d.1 as i128))).unwrap_or("nothing to a key at your reading".into()), fmt_kas(moved as i128), fmt_kas(notional), if mine_in { "" } else { "; your side is behind its reserve, so nothing of yours moves to it" });
            let mk = move |f: thb::Swap| -> R<OBuilt> {
                let sw = OLive { s: Either { x: Bilateral { a_key: f(lp.s.x.a_key), b_key: f(lp.s.x.b_key), ..lp.s.x.clone() }, ..lp.s.clone() }, ..lp.clone() };
                eb::close_both_behind(&lib, &sw, &script, ns, 0, note_value, to_a, to_b, Payer { funds: &thb::swap_funds(&funds2, f), change_to: f(fk), rate: r }).map(|t| t.0).map_err(e)
            };
            (Box::new(mk), vec![BilateralObj::Either(EitherObj::Position(p.clone())), BilateralObj::Either(EitherObj::Note { n: note, legs: p.x.legs.clone(), fees: p.x.fees.clone() })], said)
        }
    };
    let (part, size) = thb::sign_apart(&|f| mk(f).map_err(kpf_protocol::Error::Invalid), &keys).map_err(e)?;
    println!("== {title} (partly signed: the counterparty signs last)");
    println!("a close by both of {path} ({}): {said}", pos.word());
    println!("txid {}  bytes {size} when whole; funded by one coin of yours ({}:{}, {} KAS)", part.tx.id(), coin.outpoint.transaction_id, coin.outpoint.index, fmt_kas(coin.amount as i128));
    // (The carrier: the partial in its payload, on chain, where the counterparty's loop reads it; no relay.)
    let note = exit::AskNote { lib, position: pos.hash(), counterparty: okey, states: states.iter().map(|o| o.encode()).collect(), part: part.clone() };
    let payload = note.payload().map_err(e)?;
    let cb = exit::ask_carrier(&carried, &fk, payload.clone(), r).map_err(e)?;
    let cs = cb.sign(&keys).map_err(e)?;
    let spends = prev.as_ref().map(|(c, _, _)| c.clone());
    let ctitle = if spends.is_some() { "position exit --ask-counterparty: the previous partial's coin spent, the new partial carried in the payload" } else { "position exit --ask-counterparty: the partial carried in the payload" };
    println!("THE CARRIER: the partial goes on chain in the payload ({} bytes) of a transaction of yours{}, paid to your own key: the counterparty's loop (`executor run --jobs ...,close-both`) reads it from the chain, among your key's coins, and signs it within its own terms. No relay carries it", payload.len(), if spends.is_some() { " that spends the previous partial's coin" } else { "" });
    bc::sent(a, ctitle, &cs, net, &mut node, &lib, &[])?;
    let next = cs.tx.outputs.iter().enumerate().find(|(_, o)| o.script_public_key == kpf_protocol::tx::p2pk_spk(&fk) && o.covenant.is_none()).map(|(i, o)| KeyUtxo { outpoint: TransactionOutpoint { transaction_id: cs.tx.id(), index: i as u32 }, amount: o.value, daa: 0, key: fk }).ok_or("the carrier wrote no coin")?;
    println!("OPEN UNTIL: this partial stays valid until the position, the copy of the script it names or its funding coin is spent. A rebuild (`position exit --ask-counterparty` again: with --previous FILE, the same --dir, or the same --out-dir, where this file is read back) spends that coin in its carrier, so the counterparty can send the latest alone (review IR12-7: one grid's move, 5.38 basis points at one standard deviation, against 13.2 for a partial a minute old); the coin the carrier wrote ({}:{}, {} KAS) funds the next partial. Your own close spends the position and ends every partial", next.outpoint.transaction_id, next.outpoint.index, fmt_kas(next.amount as i128));
    let v = json!({
        "format": bc::BILATERAL_PARTIAL,
        "title": title,
        "network": net.name(),
        "library": to_hex(&lib),
        "partial": serde_json::to_value(&part).map_err(e)?,
        "states": states.iter().map(|o| to_hex(&o.encode())).collect::<Vec<_>>(),
        "coin": coin_json(&coin),
        "next": coin_json(&next),
        "carrier_spends": carried.iter().map(|c| json!({"txid": c.outpoint.transaction_id.to_string(), "index": c.outpoint.index})).collect::<Vec<_>>(),
        "carrier": cs.tx.id().to_string(),
        "position": to_hex(&pos.hash()),
        "counterparty": to_hex(&okey),
    });
    let file = out_dir(a, false).join(format!("exit-ask-{pid}.json"));
    std::fs::create_dir_all(out_dir(a, false)).map_err(e)?;
    write_json(&file, &v)?;
    println!("written: {}", file.display());
    if let Some(k) = kept {
        write_json(&k, &v)?;
        println!("kept for the next rebuild: {}", k.display());
    }
    println!("the counterparty's loop signs it within its terms (job close-both); by hand it signs last and lands it: `kpf key sign --tx {} --lib GENESIS-tx.json --key KEY --price KAS --node URL --submit` (the least it is paid)", file.display());
    Ok(())
}

/// The transaction `mk` builds, signed by one side, carried on chain to the other in the payload of a transaction of the
/// writer's own (docs/GOAL-COVERAGE.md, H2): the counterparty's loop reads it there (job deposit-token) and signs it within
/// what its owner named. The partial stands until the position or a coin it spends is spent.
#[allow(clippy::too_many_arguments)]
pub(crate) fn carried(a: &Args, title: &str, net: Network, node: &mut N, lib: &[u8; 32], mk: &dyn Fn(thb::Swap) -> R<OBuilt>, keys: &KeySet, states: &[crate::partial::Seen], position: [u8; 32], counterparty: [u8; 32], coins: &[KeyUtxo], r: u64) -> R<()> {
    let part = crate::partial::apart(title, mk, keys, net)?;
    let note = exit::AskNote { lib: *lib, position, counterparty, states: states.iter().map(|o| o.encode()).collect(), part: part.clone() };
    let fk = coins.first().map(|c| c.key).ok_or("no coin for the carrier")?;
    let payload = note.payload().map_err(e)?;
    println!("THE CARRIER: it goes on chain in the payload ({} bytes) of a transaction of yours paid to your own key; the counterparty's loop reads it there. It holds signatures over that one transaction and no key", payload.len());
    let cs = exit::ask_carrier(coins, &fk, payload, r).map_err(e)?.sign(keys).map_err(e)?;
    bc::sent(a, &format!("{title} --ask-counterparty: carried in the payload"), &cs, net, node, lib, &[])?;
    let v = deposit_file_of(&note, title, net)?;
    let dir = out_dir(a, false);
    std::fs::create_dir_all(&dir).map_err(e)?;
    let f = dir.join(format!("{TOKEN_ASK}{}.json", &part.tx.id().to_string()[..16]));
    write_json(&f, &v)?;
    println!("written: {}. To take it back, spend a coin it spends (your coin of {} KAS, or the tokens) before the counterparty lands it", f.display(), part.entries.iter().find(|en| kpf_protocol::tx::p2pk_key(&en.script_public_key) == Some(fk)).map(|en| fmt_kas(en.amount as i128)).unwrap_or_default());
    Ok(())
}

/// How the files of token deposits asked of a side begin (`deposit-token --ask-counterparty`, and the loop's reading of
/// one from the chain).
pub(crate) const TOKEN_ASK: &str = "token-ask-";

/// Whether a carried partial is a deposit of tokens: a token position among its states.
pub(crate) fn is_token_ask(n: &exit::AskNote) -> bool {
    n.states.iter().any(|b| matches!(crate::partial::Seen::decode(b), Ok(crate::partial::Seen::Tok(kpf_protocol::token::TokenObj::Position(_)))))
}

/// The file of a token deposit asked of a side.
pub(crate) fn deposit_file_of(n: &exit::AskNote, title: &str, net: Network) -> R<Value> {
    Ok(json!({
        "format": bc::BILATERAL_PARTIAL,
        "title": title,
        "network": net.name(),
        "library": to_hex(&n.lib),
        "partial": serde_json::to_value(&n.part).map_err(e)?,
        "states": n.states.iter().map(|b| to_hex(b)).collect::<Vec<_>>(),
        "position": to_hex(&n.position),
        "counterparty": to_hex(&n.counterparty),
    }))
}

/// The file of a partial read from a carrier (`exit::AskNote`), as `--ask-counterparty` writes its own: the format of a
/// partly signed bilateral transaction, and the coins (the partial's own, the one its carrier spent and the one it
/// wrote) read from the two transactions.
pub(crate) fn ask_file_of(n: &exit::AskNote, carrier: &kaspa_consensus_core::tx::Transaction, net: Network) -> R<Value> {
    let user_coin = |i: usize| -> Option<KeyUtxo> {
        let en = n.part.entries.get(i)?;
        let k = kpf_protocol::tx::p2pk_key(&en.script_public_key)?;
        (k != n.counterparty).then(|| KeyUtxo { outpoint: n.part.tx.inputs[i].previous_outpoint, amount: en.amount, daa: en.block_daa_score, key: k })
    };
    let coin = (0..n.part.tx.inputs.len()).find_map(user_coin).ok_or("the partial spends no coin of the user's")?;
    let spk = kpf_protocol::tx::p2pk_spk(&coin.key);
    let next = carrier.outputs.iter().enumerate().find(|(_, o)| o.script_public_key == spk && o.covenant.is_none()).map(|(i, o)| KeyUtxo { outpoint: TransactionOutpoint { transaction_id: carrier.id(), index: i as u32 }, amount: o.value, daa: 0, key: coin.key });
    let spends: Vec<Value> = carrier.inputs.iter().map(|i| json!({"txid": i.previous_outpoint.transaction_id.to_string(), "index": i.previous_outpoint.index})).collect();
    Ok(json!({
        "format": bc::BILATERAL_PARTIAL,
        "title": "position exit --ask-counterparty",
        "network": net.name(),
        "library": to_hex(&n.lib),
        "partial": serde_json::to_value(&n.part).map_err(e)?,
        "states": n.states.iter().map(|b| to_hex(b)).collect::<Vec<_>>(),
        "coin": coin_json(&coin),
        "next": next.as_ref().map(coin_json),
        "carrier": carrier.id().to_string(),
        "carrier_spends": spends,
        "position": to_hex(&n.position),
        "counterparty": to_hex(&n.counterparty),
        "read": "from the chain",
    }))
}

/// A position's identity for the partial's file: its two keys and its fixed part.
fn blake_pid(x: &Bilateral) -> [u8; 32] {
    kpf_protocol::committee::blake2b(&[&x.a_key[..], &x.b_key[..], &x.fixed_hash()[..]].concat())
}

// ---------------------------------------------------------------- a ticket executed

/// `position exit --execute --ticket T --position P (--price KAS | --prices X,Y) --t0 DAA` (docs/DESIGN-EXIT-ONE.md, 2.3):
/// the close of the ticket's side, stated by the funder (any key: an Executor, the counterparty, the user's own) through
/// the side's exit note, at a price past a level by half the tolerance or at or after the ticket's time. Its bond is the
/// side's rule's, back at the apply; the ticket's fee is its last entry, out of the side's due, paid to the funder when
/// the close is applied, and on no other end; the ticket is written again (review IR14-1). A key of neither side writes
/// no time; the counterparty's key states only at or after its own time and writes it.
fn execute_cmd(a: &Args, net: Network) -> R<()> {
    let mut node = connect(a)?;
    let (l, pos) = position_at(a.need("position")?, &mut node, net)?;
    let tl = bc::load(a.need("ticket")?, &mut node, net)?;
    let BilateralObj::Offer(o) = &tl.obj else { return Err(format!("--ticket is an {}, not a ticket", tl.obj.kind())) };
    let n = note_of(o).ok_or("--ticket is an offered side, not a ticket (its `to` is not the exit's mark)")?;
    let on = pos.on(&n);
    if on.is_none() || tl.lib != l.lib || tl.f.covenant_id != l.f.covenant_id {
        return Err("REFUSED: the ticket is dead on this position: the side's own operation ended it (a statement of its key, its hand-over, an offer of it taken), its leg is gone, or it is of another position or registry (docs/DESIGN-LAYOUT-W3.md 4.1)".into());
    }
    // (The ticket's leg at its place on this position: docs/DESIGN-LAYOUT-W3.md, 4.2.)
    let n = on.unwrap_or(n);
    let note = bc::live(&tl, n);
    if let Pos::Either(_) = pos {
        return crate::either_cmds::exit_by_note(a, &note);
    }
    for f in ["reserve"] {
        if a.has(f) {
            return Err(format!("--{f} is of a position with a side behind a reserve: this one keeps both margins in it"));
        }
    }
    let x = pos.x().clone();
    let t0 = int_or(a, "t0", -1)?;
    if t0 < 0 || t0 % 100 != 0 {
        return Err("--t0 DAA: the grid time of the close (a multiple of 100 DAA)".into());
    }
    let prices: Vec<i64> = match a.get("prices") {
        Some(list) => list.split(',').map(|v| crate::args::kas(v.trim()).map_err(|m| format!("--prices: {m}"))).collect::<R<Vec<_>>>()?,
        None => vec![price(a, "price")?; x.legs.len()],
    };
    if prices.len() != x.legs.len() {
        return Err(format!("--prices gives one price a leg: the position has {} leg(s)", x.legs.len()));
    }
    // (The trigger reads row k's price, the ticket's leg: docs/DESIGN-LAYOUT-W3.md, 3.2.)
    let pk = prices.get((n.k as usize).wrapping_sub(1)).copied().ok_or("the ticket names no leg of this position")?;
    let close = n.close_fires(pk, t0, x.t.g_bps);
    let part = if close { None } else { n.part_keep(pk, x.t.g_bps) };
    if !close && part.is_none() {
        let (lf, hf) = exit::fills_at(n.lo, n.hi, x.t.g_bps);
        return Err(format!("REFUSED: the ticket's trigger does not hold at {} KAS (leg {}) and DAA {t0}: it fires at or below {} and at or above {} (half the tolerance past each level){}", fmt_kas(pk as i128), n.k, lf.map(|v| format!("{} KAS", fmt_kas(v as i128))).unwrap_or("nothing".into()), hf.map(|v| format!("{} KAS", fmt_kas(v as i128))).unwrap_or("nothing".into()), if n.after > 0 { format!(", or at the market from DAA {}", n.after) } else { String::new() }));
    }
    let (fk, mut keys, fu) = funding(a, net, &mut node)?;
    let stater = stater_given(a, &mut keys)?.unwrap_or(fk);
    crate::partial::stranger_checked(a, &keys, [x.a_key, x.b_key], &l.lib, l.f.covenant_id)?;
    // (A leg out through the ticket, docs/DESIGN-LEG-OUT.md 2.3: on a position of several legs a level that keeps nothing,
    // and the time, take the ticket's leg out, the position going on; on one leg they close it, as below.)
    if close && x.legs.len() >= 2 {
        let rt = rate(a)?;
        let script = bc::part_in(a, &l.lib, "KpfBiState", &mut node, net, |s| tb::bilateral_ticket_out(&l.lib, &bc::live(&l, x.clone()), &note, s, n.side, &prices, t0, stater, Payer { funds: &fu, change_to: fk, rate: rt }))?;
        let (b, st, tk) = tb::bilateral_ticket_out(&l.lib, &bc::live(&l, x.clone()), &note, &script, n.side, &prices, t0, stater, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|m| format!("REFUSED: {m}"))?;
        let who = if x.key_of(n.side) == Some(stater) { "your own key: it writes your side's time, and so ends your tickets" } else if x.key_of(3 - n.side) == Some(stater) { "the counterparty's key: it writes its own time; the side's tickets on the other legs stand" } else { "a key of neither side: it writes no time; the side's tickets on the other legs stand" };
        let paid = st.outs.list().iter().skip(1).filter(|o| Some(o.to) == x.key_of(3 - n.side)).map(|o| o.value).sum::<i64>();
        let l0 = &x.legs[n.k as usize - 1];
        println!("a leg out of side {} through its ticket at {} KAS (leg {}), stated by {} ({who}): leg {} ({} units) leaves whole at its price, the other {} leg(s) going on, each entered again at its market's price; the ticket's fee {} KAS, out of side {}'s margin, paid to you when the leg out is applied, and on no other end; the other side paid its margin on the leg, {} KAS; its bond {} KAS, back at the apply; the ticket is written again as it was, and fires on nothing once its leg is gone (docs/DESIGN-LEG-OUT.md)", side_word(n.side), fmt_kas(pk as i128), n.k, p2pk_address(&stater, net), n.k, fmt_units(l0.size, l0.scale), x.legs.len() - 1, fmt_kas(n.fee as i128), side_word(n.side), fmt_kas(paid as i128), fmt_kas(st.bond as i128));
        let sg = crate::fees::sign_bound(a, &mut node, b, &keys, crate::fees::Bound::Land(t0 + x.t.late_daa))?;
        let on = x.bound_by(kpf_protocol::bilateral::KIND_POSITION_WITHDRAW, n.side, t0, &stater);
        return bc::sent(a, "position exit --execute (a ticket's leg out)", &sg, net, &mut node, &l.lib, &[Made2::Obj(0, BilateralObj::Statement { on, st, said: tk.said() }, None), Made2::Script(1, "KpfBiState"), Made2::Obj(2, BilateralObj::Offer(n.offer()), None)]);
    }
    if let Some(keep) = part {
        // (A part through the ticket: leg k cut to the units the fired level keeps, its amount the ticket's fee, paid to
        // the stater out of the side's margin when the part is applied; the ticket written again, standing after it.)
        let rt = rate(a)?;
        let script = bc::part_in(a, &l.lib, "KpfBiState", &mut node, net, |s| tb::bilateral_ticket_part(&l.lib, &bc::live(&l, x.clone()), &note, s, n.side, &prices, t0, stater, Payer { funds: &fu, change_to: fk, rate: rt }))?;
        let (b, st, tk) = tb::bilateral_ticket_part(&l.lib, &bc::live(&l, x.clone()), &note, &script, n.side, &prices, t0, stater, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|m| format!("REFUSED: {m}"))?;
        let who = if x.key_of(n.side) == Some(stater) { "your own key: it writes your side's time, and so ends your ticket" } else if x.key_of(3 - n.side) == Some(stater) { "the counterparty's key: it writes its own time; the ticket stands" } else { "a key of neither side: it writes no time; the ticket stands" };
        let paid = st.outs.list().iter().skip(1).filter(|o| Some(o.to) == x.key_of(3 - n.side)).map(|o| o.value).sum::<i64>();
        println!("a part of side {} through its ticket at {} KAS (leg {}), stated by {} ({who}): leg {} cut by {} to the {} units the level keeps; the ticket's fee {} KAS, out of side {}'s margin, paid to you when the part is applied, and on no other end; the other side paid its margin on the cut units, {} KAS; its bond {} KAS, back at the apply; the ticket is written again as it was", side_word(n.side), fmt_kas(pk as i128), n.k, p2pk_address(&stater, net), n.k, tk.cut(), keep, fmt_kas(n.fee as i128), side_word(n.side), fmt_kas(paid as i128), fmt_kas(st.bond as i128));
        let sg = crate::fees::sign_bound(a, &mut node, b, &keys, crate::fees::Bound::Land(t0 + x.t.late_daa))?;
        let on = x.bound_by(kpf_protocol::bilateral::KIND_POSITION_WITHDRAW, n.side, t0, &stater);
        return bc::sent(a, "position exit --execute (a ticket's part)", &sg, net, &mut node, &l.lib, &[Made2::Obj(0, BilateralObj::Statement { on, st, said: tk.said() }, None), Made2::Script(1, "KpfBiState"), Made2::Obj(2, BilateralObj::Offer(n.offer()), None)]);
    }
    let rt = rate(a)?;
    let script = bc::part_in(a, &l.lib, "KpfBiState", &mut node, net, |s| tb::bilateral_exit(&l.lib, &bc::live(&l, x.clone()), &note, s, n.side, &prices, t0, stater, Payer { funds: &fu, change_to: fk, rate: rt }))?;
    let (b, st, tk, end) = tb::bilateral_exit(&l.lib, &bc::live(&l, x.clone()), &note, &script, n.side, &prices, t0, stater, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|m| format!("REFUSED: {m}"))?;
    let who = if x.key_of(n.side) == Some(stater) { "your own key: it writes your side's time" } else if x.key_of(3 - n.side) == Some(stater) { "the counterparty's key: it writes its own time" } else { "a key of neither side: it writes no time" };
    println!("an exit of side {} at {} KAS (leg {}) through its ticket, stated by {} ({who}): A is paid {} KAS, B {} KAS; its bond {} KAS, back at the apply; the ticket's fee {} KAS, out of side {}'s due, paid to you when the close is applied, and on no other end; the ticket is written again as it was (a void, a wrong answer or a lapse moves nothing of its user's)", side_word(n.side), fmt_kas(pk as i128), n.k, p2pk_address(&stater, net), fmt_kas(end.pay_a as i128), fmt_kas(end.pay_b as i128), fmt_kas(st.bond as i128), fmt_kas(n.fee as i128), side_word(n.side));
    let sg = crate::fees::sign_bound(a, &mut node, b, &keys, crate::fees::Bound::Land(t0 + x.t.late_daa))?;
    let on = x.bound_by(KIND_POSITION_CLOSE, n.side, t0, &stater);
    bc::sent(a, "position exit --execute (a ticket executed)", &sg, net, &mut node, &l.lib, &[Made2::Obj(0, BilateralObj::Statement { on, st, said: tk.said() }, None), Made2::Script(1, "KpfBiState"), Made2::Obj(2, BilateralObj::Offer(n.offer()), None)])
}

// ---------------------------------------------------------------- the loop's execution of a ticket

/// `--stater FILE` of `position exit --execute` (review IR22-3): a key file whose key states the execution, signing the
/// statement, while the funder's coins pay its bond and fee; its key added to `keys`. The bond comes back to it at the
/// apply, with the ticket's fee. None where not given: the funder states it. The participant's loop gives its own key of
/// no side (`DIR/executor.key.json`) where its funder is a side's key, so that a part writes no time and the side's stop
/// stands on what stays.
pub(crate) fn stater_given(a: &Args, keys: &mut KeySet) -> R<Option<[u8; 32]>> {
    let Some(f) = a.get("stater") else { return Ok(None) };
    let k = crate::keys::load(std::path::Path::new(f))?;
    keys.add_secret(&k.secret).map_err(|x| format!("--stater {f}: {x}"))?;
    Ok(Some(k.public))
}

/// The margin the loop keeps between its reading and the price it states of another key's ticket (basis points): its
/// reading and the committee's may part (docs/DESIGN-EXIT-ONE.md 2.5).
pub(crate) const EXECUTE_MARGIN_BPS: i64 = 5;

/// The price the loop states of a ticket `n` at its reading `p` (docs/DESIGN-EXIT-ONE.md 2.3 and 4.3): the line itself
/// (half the tolerance past the level), the best fill for the user, where the reading is past the level by half the
/// tolerance less the spread `s_bps` a stater is held to and the loop's margin; the reading where it is past the line
/// (a gap); the reading where the ticket's time came. `None`: not yet.
pub(crate) fn executed_at(n: &ExitNote, p: i64, t0: i64, g_bps: i64, s_bps: i64) -> Option<i64> {
    let (lo, hi) = exit::fills_at(n.lo, n.hi, g_bps);
    let room = (s_bps - EXECUTE_MARGIN_BPS).max(0) as i128;
    if let Some(l) = lo {
        if p <= l {
            return Some(p);
        }
        if (p as i128) * BPS as i128 <= l as i128 * (BPS as i128 + room) {
            return Some(l);
        }
    }
    if let Some(h) = hi {
        if p >= h {
            return Some(p);
        }
        if (p as i128) * BPS as i128 >= h as i128 * (BPS as i128 - room) {
            return Some(h);
        }
    }
    (n.after > 0 && t0 >= n.after).then_some(p)
}

/// A ticket executed by the loop (any key's: its own participant's, the counterparty's, a stranger's): `position exit
/// --execute` at the price `executed_at` gives, of the grid time `t0`, the funder the stater. `base` holds the loop's
/// funding and node flags.
pub(crate) fn execute_other(base: &Args, ticket: &str, position: &str, prices: &[i64], t0: i64, script: Option<String>, stater: Option<&str>) -> R<()> {
    let mut b = base.clone();
    b.command = "position exit".into();
    b.set("execute", "");
    if let Some(s) = stater {
        b.set("stater", s);
    }
    b.set("ticket", ticket);
    b.set("position", position);
    b.set("prices", &prices.iter().map(|v| format!("{v}s")).collect::<Vec<_>>().join(","));
    b.set("t0", &t0.to_string());
    if let Some(s) = script {
        b.set("script", &s);
    }
    crate::reserve_cmds::picks_anew();
    if crate::option_cmds::of_option_position(&b) {
        return crate::option_exit::exit_cmd(&b);
    }
    if crate::token_cmds::is_token_file(&b, "position") {
        return crate::token_exit::exit_cmd(&b);
    }
    exit_cmd(&b)
}

// ---------------------------------------------------------------- tickets moved in one transaction

/// `KpfOfferPlaceBilateral.replace` (docs/DESIGN-EXIT-ONE.md 2.9): the tickets `olds` (one to three, of one key) spent and
/// `news` (none to three, each with its coins) written in one transaction the key signs: a dead ticket's coins moved
/// into the new one, or back to the key. Returns the funder's coins and the copy the next transaction goes on with.
#[allow(clippy::too_many_arguments)]
pub(crate) fn replace_tickets(a: &Args, net: Network, node: &mut N, lib: &[u8; 32], olds: &[(String, OLive<BilateralOffer>)], news: &[(ExitNote, i64)], keys: &KeySet, fu: Vec<KeyUtxo>, copies: &mut bc::Copies) -> R<Vec<KeyUtxo>> {
    let fk = fu.first().map(|c| c.key).ok_or("no coin of the funder")?;
    let key = olds.first().map(|o| o.1.s.key).ok_or("no ticket to replace")?;
    if !keys.has(&key) {
        return Err(format!("REFUSED: a ticket is replaced by its key ({}), which is not given (--funder, or --key)", p2pk_address(&key, net)));
    }
    let lo: Vec<OLive<BilateralOffer>> = olds.iter().map(|(_, o)| o.clone()).collect();
    let nw: Vec<(BilateralOffer, u64)> = news.iter().map(|(n, f)| (n.offer(), *f as u64)).collect();
    let notes: Vec<ExitNote> = news.iter().map(|(n, _)| *n).collect();
    let script = copies.copy(a, lib, "KpfOfferReplaceNotes", node, net)?;
    let b = tb::bilateral_offer_replace_noted(lib, &lo, &nw, &script, Payer { funds: &fu, change_to: fk, rate: rate(a)? }, exit::ticket_payload(&notes)).map_err(e)?;
    let sg = b.sign(keys).map_err(e)?;
    let mut made = vec![Made2::Script(1, "KpfOfferPlaceBilateral")];
    for (k, (o, _)) in nw.iter().enumerate() {
        made.push(Made2::Obj(if k == 0 { 0 } else { k + 1 }, BilateralObj::Offer(*o), None));
    }
    for (p, _) in olds {
        println!("  {p}: spent by the replace");
    }
    bc::sent(a, "position exit: tickets replaced in one transaction (KpfOfferPlaceBilateral.replace)", &sg, net, node, lib, &made)?;
    copies.sent(&sg.tx);
    chained(&sg, fk)
}

/// `KpfOfferPlaceBilateral.placeMany` (2.9): one to nine tickets of one key placed through one anchor in one transaction.
pub(crate) fn place_many(a: &Args, net: Network, node: &mut N, lib: &[u8; 32], news: &[(ExitNote, i64)], keys: &KeySet, fu: Vec<KeyUtxo>, copies: &mut bc::Copies) -> R<Vec<KeyUtxo>> {
    let fk = fu.first().map(|c| c.key).ok_or("no coin of the funder")?;
    let key = news.first().map(|n| n.0.key).ok_or("no ticket to place")?;
    if !keys.has(&key) {
        return Err(format!("REFUSED: a ticket is a promise in its side's name: its key ({}) signs it", p2pk_address(&key, net)));
    }
    let anchor = bc::anchor_bilateral_of(a, lib, node, net)?;
    let nw: Vec<(BilateralOffer, u64)> = news.iter().map(|(n, f)| (n.offer(), *f as u64)).collect();
    let notes: Vec<ExitNote> = news.iter().map(|(n, _)| *n).collect();
    let script = copies.copy(a, lib, "KpfOfferPlaceMany", node, net)?;
    let b = tb::bilateral_offer_place_many_noted(lib, &anchor, &script, &nw, Payer { funds: &fu, change_to: fk, rate: rate(a)? }, exit::ticket_payload(&notes)).map_err(e)?;
    let sg = b.sign(keys).map_err(e)?;
    let mut made = vec![Made2::Script(1, "KpfOfferPlaceBilateral"), Made2::Obj(nw.len() + 1, BilateralObj::Anchor, None)];
    for (k, (o, _)) in nw.iter().enumerate() {
        made.push(Made2::Obj(if k == 0 { 0 } else { k + 1 }, BilateralObj::Offer(*o), None));
    }
    bc::sent(a, &format!("position exit: {} ticket(s) placed in one transaction (KpfOfferPlaceBilateral.placeMany)", nw.len()), &sg, net, node, lib, &made)?;
    copies.sent(&sg.tx);
    chained(&sg, fk)
}

/// The loop's tickets moved (docs/DESIGN-EXIT-ONE.md 2.9): the tickets of the files `olds` (dead, or renewed) spent and
/// `news` written, by `replace` (three in and three out at the most), the coins of the old moved into the new; what is
/// left of either by `replace` with none out or `placeMany` (nine at the most). A transaction holds as many as a block's
/// storage mass takes: a ticket is an output under the registry's id, two storage units, so nine of 1 KAS a placement
/// (two of 0.2 KAS); where the builder refuses the mass, fewer are tried. `base` holds the loop's funding and
/// node flags (and its anchor or registry where a ticket is placed); `lib_of` a file of the library's.
pub(crate) fn move_tickets(base: &Args, olds: &[String], news: &[(ExitNote, i64)], lib_of: &str) -> R<()> {
    let net = base.get("network").map(|n| Network::parse(n).map_err(e)).transpose()?.unwrap_or(Network::Testnet10);
    let mut node = connect(base)?;
    // (`lib_of` may be the file of an option position: decision 282 of docs/DESIGN-SPLIT.md.)
    let lib = read_json(lib_of)?.get("library").and_then(Value::as_str).ok_or_else(|| format!("{lib_of}: no `library`"))?.to_string();
    let lib = hex32(&lib).map_err(e)?;
    let mut old: Vec<(String, OLive<BilateralOffer>)> = vec![];
    for p in olds {
        let l = bc::load(p, &mut node, net)?;
        let BilateralObj::Offer(o) = &l.obj else { return Err(format!("{p} is not a ticket")) };
        if l.lib != lib {
            return Err(format!("{p} is of another library"));
        }
        old.push((p.clone(), bc::live(&l, *o)));
    }
    let (_, keys, fu) = funding(base, net, &mut node)?;
    let (mut fu, mut copies) = (fu, bc::Copies::default());
    let (mut oi, mut ni) = (0usize, 0usize);
    // (Of one key a transaction: the old and the new of the same key go together.)
    let massive = |x: &str| x.contains("storage mass");
    while oi < old.len() {
        let key = old[oi].1.s.key;
        let o: Vec<(String, OLive<BilateralOffer>)> = old[oi..].iter().take_while(|x| x.1.s.key == key).take(3).cloned().collect();
        let mut k = news[ni..].iter().take_while(|x| x.0.key == key).take(3).count();
        loop {
            match replace_tickets(base, net, &mut node, &lib, &o, &news[ni..ni + k], &keys, fu.clone(), &mut copies) {
                Ok(next) => {
                    fu = next;
                    break;
                }
                Err(x) if massive(&x) && k > 0 => {
                    println!("exits: {k} new ticket(s) beside {} spent are beyond a block's storage mass: {} tried", o.len(), k - 1);
                    k -= 1;
                }
                Err(x) => return Err(x),
            }
        }
        oi += o.len();
        ni += k;
    }
    while ni < news.len() {
        let key = news[ni].0.key;
        let mut k = news[ni..].iter().take_while(|x| x.0.key == key).take(9).count();
        loop {
            match place_many(base, net, &mut node, &lib, &news[ni..ni + k], &keys, fu.clone(), &mut copies) {
                Ok(next) => {
                    fu = next;
                    break;
                }
                Err(x) if massive(&x) && k > 1 => {
                    println!("exits: {k} tickets in one placement are beyond a block's storage mass: {} tried", k - 1);
                    k -= 1;
                }
                Err(x) => return Err(x),
            }
        }
        ni += k;
    }
    Ok(())
}

/// The funder's coins and the copy of `KpfOfferPlaceBilateral` a transaction left (output 1), for the next.
fn chained(sg: &kpf_protocol::oracle_build::OSigned, fk: [u8; 32]) -> R<Vec<KeyUtxo>> {
    let id = sg.tx.id();
    let spk = kpf_protocol::tx::p2pk_spk(&fk);
    let fu: Vec<KeyUtxo> = sg.tx.outputs.iter().enumerate().filter(|(_, o)| o.script_public_key == spk && o.covenant.is_none()).map(|(i, o)| KeyUtxo { outpoint: TransactionOutpoint { transaction_id: id, index: i as u32 }, amount: o.value, daa: 0, key: fk }).collect();
    if fu.is_empty() {
        return Err("the transaction left the funder no coin to go on with: run the command again".into());
    }
    Ok(fu)
}

/// Whether the reading `p` at `t0` crosses a level of the user's own ticket `n` (its own close needs no room past the
/// level: the user states its own close at the feed's price), or `after` has come.
pub(crate) fn own_crossed(n: &ExitNote, p: i64, t0: i64) -> bool {
    (n.after > 0 && t0 >= n.after) || (n.lo > 0 && p <= n.lo) || (n.hi > 0 && p >= n.hi)
}

// ---------------------------------------------------------------- a side's time as a lock (IR12-1, point 3)

/// The sides of `x` whose time is a lock at the present `now` (docs/DESIGN-EXIT-ONE.md 4.1, review IR12-1 point 3):
/// more than a statement of the present writes (`Bilateral::next_time(now)`, t0 + 2,601 at the reference terms of a
/// dispute period of 600 DAA and a max delay of 100), or at or past the lock time's threshold whatever the present. Only
/// a statement dated ahead of the present writes such a time, and a library written before the live t0 fix
/// (docs/DESIGN-RESERVE-SOUND.md, "As built, the live t0 fix") still takes one. Each with its line; none where no side
/// is locked. Without a present (`None`), a time past the threshold alone.
pub(crate) fn locks_of(x: &Bilateral, now: Option<i64>) -> Vec<(i64, String)> {
    let mut v = vec![];
    for side in [SIDE_A, SIDE_B] {
        let Some(t) = x.time_of(side) else { continue };
        let bound = now.and_then(|n| x.next_time(n).map(|b| (n, b)));
        let good = t >= kpf_protocol::state::LOCK_TIME_THRESHOLD;
        if !good && !bound.is_some_and(|(_, b)| t > b) {
            continue;
        }
        let past = match bound {
            Some((n, b)) => format!("{} DAA past the present (DAA {n}), more than the {} a statement of the present writes", t - n, b - n),
            None => "at or past the lock time's threshold".to_string(),
        };
        let until = if good { "for good: no transaction is dated at or past the lock time's threshold (500,000,000,000), so the side never states again".to_string() } else { format!("until DAA {t} (about {:.1} days)", bound.map(|(n, _)| (t - n) as f64 / 864_000.0).unwrap_or(0.0)) };
        v.push((side, format!("LOCK: side {}'s time is DAA {t}, {past}: only a statement dated ahead of the present writes it, and a library written before the live t0 fix takes one (docs/DESIGN-EXIT-ONE.md 4.1, review IR12-1). The side states nothing {until}: not its own close, a withdrawal or a mark, and no ticket of it is executed; a close by both still ends the position", side_word(side))));
    }
    v
}

// ---------------------------------------------------------------- show

/// `show --object TICKET [--position P]`: what a ticket says (its levels, where each fills, its time, F) and, with
/// `--position`, whether it is live on that position.
pub(crate) fn show_ticket(a: &Args, o: &BilateralOffer, held: i64, net: Network) -> R<()> {
    let n = note_of(o).ok_or("not a ticket")?;
    println!("  a TICKET of the exit (docs/DESIGN-EXIT-ONE.md 2.1): side {} ({}), its fee {} KAS, paid to whoever executes it out of the side's share when the close is applied; its coins {} KAS, the user's own, written again by an execution; nobody takes it (its `to` is the exit's mark)", side_word(n.side), p2pk_address(&n.key, net), fmt_kas(n.fee as i128), fmt_kas(held as i128));
    println!("  the low level {} KAS, the high level {} KAS{}; {}", if n.lo > 0 { fmt_kas(n.lo as i128) } else { "none".into() }, if n.hi > 0 { fmt_kas(n.hi as i128) } else { "none".into() }, if n.after > 0 { format!("; anyone closes at the market from DAA {}", n.after) } else { String::new() }, if n.expiry > 0 { format!("expiry DAA {} (soft)", n.expiry) } else { "no expiry: refunded by anyone only after ninety idle days (the loop renews it a week before)".into() });
    println!("  the user's side it binds: {}", to_hex(&n.hu));
    if let Some(path) = a.get("position") {
        let (_, pos) = position_at(path, &mut None, net)?;
        let g = pos.x().t.g_bps;
        let (lf, hf) = exit::fills_at(n.lo, n.hi, g);
        if let Some(f) = lf {
            println!("  the low level fires at a stated price of {} KAS or below (half the tolerance of {g} basis points)", fmt_kas(f as i128));
        }
        if let Some(f) = hf {
            println!("  the high level fires at a stated price of {} KAS or above", fmt_kas(f as i128));
        }
        println!("  of {path}: {}", if pos.holds(&n) { "LIVE: its key and the user's side are the position's now" } else { "DEAD: the side changed or is another's (a dead ticket is only dormant: cancel it, review IR12-9)" });
    }
    Ok(())
}
