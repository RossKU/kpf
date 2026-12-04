//! A reserve on either side, the first piece, at the command line (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9): the
//! shape's entry and end, uncalled, with part payments to a key. From the one entrance: `reserve open --form bilateral`
//! opens a reserve in a bilateral registry; `order place --reserve MY-RESERVE.json` (and `buy`/`sell --reserve` of such
//! a reserve) places an order of my side behind that reserve of mine, whatever the other side chose; `order place
//! --takes-behind` an order of a side in the position that takes a side behind; `order match` matches two orders of tag
//! 32 with a take a side behind; `position close` and `position liquidate`, `statement apply`, `dispute` and `answer`
//! (its point 0) serve a position of 249 bytes; `reserve apply-note` applies its note; `show` and `book` say each side's
//! switch. Everything else of this form is refused in one wording. The files of this form say `either` and their kind.

use std::path::Path;

use kaspa_consensus_core::tx::Transaction;
use kpf_protocol::bilateral::{stater_of, BilateralObj, BilateralTerms, FeeTerms, HoldingFee, PosWithdraw, Pointed, Statement, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE};
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::cross::{XLeg, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::error::{from_hex, to_hex};
use kpf_protocol::network::Network;
use kpf_protocol::oracle_build::{OLive, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin_build::Payer;
use serde_json::Value;

use crate::args::{fmt_kas, fmt_units, parse_amount, Args};
use crate::bilateral_cmds::{self as bc, Made2};
use crate::cmds::{connect, e, int_or, price, R};
use crate::files::{read_json, ObjFile};
use crate::ocmds::{finish_signed, funding, only, out_dir, rate};
use crate::tcmds::N;

pub const HELP: &str = "
A reserve on either side, the first piece (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9): THE SHAPE'S ENTRY AND END,
UNCALLED, WITH PART PAYMENTS TO A KEY. Each side of a position keeps its margin in it, or behind a reserve of its own.
  reserve open --form bilateral --market M --held KAS --lib GENESIS-tx.json --anchor F --registry R   a reserve in a
                   bilateral registry (KpfResOpenBilateral); its max delay is the market's and its bond rate
                   --bond-bps (1,000 by default); its dispute period is nothing
  order place --reserve MY-RESERVE.json --direction long|short --market M --units U --price P [--positions N]
                   [--coins-only] ...   my side behind that reserve of mine (its owner signs), whatever the other side
                   chose; it brings no margin and 1 KAS a position (--positions, 1 by default); --coins-only faces only a
                   side in the position
  buy|sell --reserve MY-RESERVE.json --dir BOOK --units U --price LIMIT --take T [--scripts DIR] ...   the best
                   resting order of tag 32 in BOOK that crosses LIMIT and takes a side behind is met at once: your order
                   behind your reserve at THAT order's limit, then the match (with no --dir: your order at your limit)
  order place --takes-behind --margin KAS ...   my side in the position, taking a side behind (an order of tag 32);
                   without --takes-behind an order is of tag 26: coins only, never facing a side behind
  order place ... --fee-bps N   either side, in a fee book: N basis points of the entry's notional a day is what this
                   side pays (below zero, what it is paid); a side behind that pays keeps in its reserve, while the leg
                   is open, thirty days of the fee from the leg's clock; `buy`/`sell --fee-bps N`
                   meet that book alone; `order match` of a fee book takes copies of KpfResTakeLegFee (--take)
  order match --long F --short G [--reserve R]... [--take T]... [--units U] [--price P]   two orders of tag 32, a
                   copy of KpfResTakeLeg (--take) and the reserve's file (--reserve) for each side behind
  order place ... [--market-only]   an order of tag 32 carries the mark (its direction 10 more) unless --market-only:
                   its position is merged across markets with positions of the same two keys and reserves whose orders
                   all carried it; a position of several markets is stated at a price a leg (--prices)
  position close|liquidate --position P --side a|b (--price X | --prices X,Y,...) --t0 T   a statement on a position
                   with a side behind; --prices one a leg, each its market's at T (`show` lists the legs)
  position deposit --position P --side a|b --amount KAS   anyone adds to the margin of a side in the position
  position close --both --position P (--price X | --prices X,Y,...) --key OTHER   the two sides sign; the note an
                   end at those prices writes
  statement apply|dispute|answer --statement S   its application, its dispute, the answer of its point 0
  reserve apply-note --note N --reserve R   the note an end wrote, applied to its reserve
  reserve deposit --reserve R --amount KAS   its owner adds to what it holds (KpfBackedDeposit, its signature)
  reserve withdraw --reserve R [--amount KAS]   its owner takes, at once, what it holds beyond the most each leg's
                   other side can gain (a short leg at its market's limit) and thirty days of every fee it pays, while
                   it owes nothing (no gain of its own is counted). Nobody states anything on such a reserve
  position merge --position P --with Q [--alone | --both]   two positions of the same two keys and reserves made
                   one, of several legs (KpfBiMergeBehind); who signs as for a bilateral merge; with a holding fee
                   both sign (KpfBiMergeHoldingFeeBehind)
  leg net --position P --legs I,J [--alone | --both]   two legs of opposite directions set off by the smaller's size
                   (KpfBiNetBehind; with a holding fee KpfBiNetHoldingFeeBehind, the fees of the units that cancel paid
                   at the net); the note of the two pieces is applied with `reserve apply-note`
  position hand-over --position P --side a|b --to KEY [--reserve MINE --take T | --margin KAS] [--paid KAS]
                   the side to a newcomer, behind its reserve (KpfResTakeHandOver takes the leg at its entry, a
                   position of one leg) or in the position; both keys sign (--key); a leaver behind is paid into
                   its reserve by its note (--paid), a leaver in the position its margin back; a newcomer behind
                   only where the side that stays took a side behind
  offer place --position P --side a|b --price KAS [--gift KAS] [--to KEY]   a side offered (KpfOfferPlaceBilateral)
  offer take --offer O --position P [--reserve MINE --take T | --delta KAS]   the side taken (KpfOfferTakeBehind):
                   the leaver paid the price, the margin added since and the note's coins less the gift, into its
                   reserve where it is behind; a fee owed so far is shown, and taken over
  reserve call --reserve R --price X [--t0 T] [--force]   anyone calls a reserve below its lower level, what it owes
                   on claims counted (KpfResStateShortBilateral, the outputs the script's; --force states a call no
                   rule makes due, which is answered wrong and loses half its bond); `statement dispute`, `statement
                   answer` (its point 0, by KpfResAnswerCall) and `statement apply` of the call's file as of any
                   statement; applied, the reserve is called and the call written
  reserve call-close --position P --call C   anyone closes a position of the called reserve at the call's price
                   (KpfResCallCloseBehind); its note is applied by `reserve apply-note`, a claim where it asks the
                   called reserve; once no row has a unit, `reserve apply-note --note CLAIM` pays a claim its share
                   (KpfResCallPayBilateral), never first come; `reserve call-end --reserve R --call C` ends the call
                   where every claim is whole
  reserve withdraw --reserve R --forgo   the owner writes off what claims owe its reserve (they keep it from
                   withdrawing until paid or written off)
  Not built, refused: a withdrawal from the position, a key apart, a refund of such an order.
";

/// The one wording of what this piece does not build.
pub(crate) fn not_built(what: &str) -> String {
    format!("REFUSED: {what} is not built (docs/DESIGN-RESERVE-EITHER-SIDE.md, 9.7)")
}

/// The kind of this form the file at `path` is of, if it is one.
pub(crate) fn kind_of(path: &str) -> Option<String> {
    read_json(path).ok()?.get("either")?.as_str().map(String::from)
}

/// The command `cmd`, where a file it is given is of this form (`None`: not this form's; the built commands serve it).
pub(crate) fn route(cmd: &str, a: &Args) -> Option<R<()>> {
    let k = |flag: &str| a.get(flag).and_then(kind_of);
    let r = match cmd {
        "reserve open" if a.get("form") == Some("bilateral") => reserve_open(&without_form(a)),
        "order place" if a.has("reserve") || a.has("takes-behind") => place(a, None).map(|_| ()),
        "buy" | "sell" if k("reserve").as_deref() == Some("reserve") => trade(a, cmd == "buy"),
        "order match" if k("long").is_some() || k("short").is_some() => match_cmd(a),
        "order cancel" if k("order").is_some() => cancel(a),
        "order refund" if k("order").is_some() => Err(not_built("a refund of an order of tag 32 at the command line (KpfOrderCancelBehind serves it; its owner cancels it)")),
        "position close" if k("position").is_some() && a.has("both") => close_both(a),
        "position close" if k("position").is_some() => state(a, KIND_POSITION_CLOSE),
        "position liquidate" if k("position").is_some() => state(a, KIND_POSITION_LIQUIDATE),
        "position deposit" if k("position").is_some() => deposit(a),
        "position merge" if k("position").is_some() => merge(a),
        "leg net" if k("position").is_some() => net_legs(a),
        "position hand-over" if k("position").is_some() => hand_over(a),
        "offer place" if k("position").is_some() => offer_place(a),
        "offer take" if k("position").is_some() => offer_take(a),
        "position withdraw" if k("position").is_some() => Err(not_built(&format!("`{cmd}` of a position with a side behind a reserve"))),
        "statement apply" | "statement dispute" | "statement answer" | "statement lapse" | "statement dismiss" | "statement void" if matches!(k("statement").as_deref(), Some("call") | Some("call-pointed")) => call_statement(a, cmd.trim_start_matches("statement ")),
        "statement apply" if k("statement").is_some() => apply(a),
        "statement dispute" if k("statement").is_some() => dispute(a),
        "statement answer" if k("statement").is_some() => answer(a),
        "statement lapse" | "statement void" | "statement dismiss" | "statement kill" if k("statement").is_some() => Err(not_built(&format!("`{cmd}` of a statement on a position with a side behind, at the command line (the built scripts serve it)"))),
        "reserve apply-note" if k("note").is_some() => note_apply(a),
        "reserve call" if k("reserve").is_some() => call_state(a),
        "reserve call-close" if k("position").is_some() => call_close(a),
        "reserve call-end" if k("reserve").is_some() => call_end(a),
        "reserve withdraw" if k("reserve").is_some() && a.has("forgo") => forgo(a),
        "reserve withdraw" if k("reserve").is_some() => withdraw(a),
        "reserve deposit" if k("reserve").is_some() => deposit_reserve(a),
        "show" if k("object").is_some() => show(a),
        _ => return None,
    };
    Some(r)
}

fn without_form(a: &Args) -> Args {
    let mut b = a.clone();
    b.unset("form");
    b
}

fn net_of(a: &Args, extra: &[&str]) -> R<Network> {
    only(a, extra)?;
    let said = a.get("network").unwrap_or("testnet-10");
    match Network::parse(said) {
        Ok(Network::Testnet10) => Ok(Network::Testnet10),
        Err(x) if a.has("submit") || a.has("node") => Err(format!("REFUSED: positions with a side behind a reserve are sent to testnet-10 alone, never to `{said}`: {x}")),
        Err(x) => Err(x.to_string()),
    }
}

// ---------------------------------------------------------------- files

struct Got {
    f: ObjFile,
    lib: [u8; 32],
}

impl Got {
    fn live<T>(&self, s: T) -> OLive<T> {
        OLive { s, value: self.f.amount, id: Some(self.f.covenant_id), op: self.f.op, daa: self.f.daa.unwrap_or(0) }
    }
}

/// The object of this form of the file at `path`, as every bilateral object's (`bilateral_cmds::load`: held to the
/// script its output pays to and to the least its state says); the watch and the Indexer write and read the same files.
fn got(path: &str, node: &mut N, net: Network) -> R<(Got, EitherObj)> {
    let l = bc::load(path, node, net)?;
    let BilateralObj::Either(o) = l.obj else { return Err(format!("{path} is not the file of an object of a reserve on either side")) };
    Ok((Got { f: l.f, lib: l.lib }, o))
}

fn reserve_at(path: &str, node: &mut N, net: Network) -> R<(Got, Reserve, [u8; 32])> {
    match got(path, node, net)? {
        (g, EitherObj::Reserve { r, seed }) => Ok((g, r, seed)),
        _ => Err(format!("{path} is not the file of a reserve of a bilateral registry")),
    }
}

fn order_at(path: &str, node: &mut N, net: Network) -> R<(Got, EitherOrder, bc::Book)> {
    let v = read_json(path)?;
    let (g, o) = got(path, node, net)?;
    let EitherObj::Order(o) = o else { return Err(format!("{path} is not the file of an order of tag 32")) };
    let hex = v.get("template").and_then(Value::as_str).ok_or_else(|| format!("{path}: no `template`: the terms of the order's hash are not known (`registry sync --market FILE` keeps them)"))?;
    let t = bc::Book::read(&from_hex(hex).map_err(e)?).map_err(e)?;
    if t.hash() != o.tpl {
        return Err(format!("{path}: the terms are not the order's"));
    }
    Ok((g, o, t))
}

fn position_at(path: &str, node: &mut N, net: Network) -> R<(Got, Either)> {
    match got(path, node, net)? {
        (g, EitherObj::Position(p)) => Ok((g, p)),
        _ => Err(format!("{path} is not the file of a position with a side behind")),
    }
}

/// The statement (or its dispute) of the file at `path`: what it says, the position as it binds it, and the dispute.
fn statement_at(path: &str, node: &mut N, net: Network) -> R<(Got, Statement, PosWithdraw, Either, Option<Pointed>, EitherNote)> {
    let (g, o) = got(path, node, net)?;
    let (on, st, said, q, n) = match o {
        EitherObj::Statement { on, st, said, note } => (on, st, said, None, note),
        EitherObj::Pointed { on, q, said, note } => (on, q.st, said, Some(q), note),
        _ => return Err(format!("{path} is not the file of a statement on a position with a side behind")),
    };
    let tk = PosWithdraw::read(&said).ok_or("the statement's said")?;
    Ok((g, st, tk, on, q, n))
}

fn note_at(path: &str, node: &mut N, net: Network) -> R<(Got, EitherNote, Vec<XLeg>, Vec<Option<HoldingFee>>)> {
    match got(path, node, net)? {
        (g, EitherObj::Note { n, legs, fees }) => Ok((g, n, legs, fees)),
        _ => Err(format!("{path} is not the file of a note of this form")),
    }
}

/// What a file of this form says beside its object (`bilateral_cmds::write_bilateral`): its word (`either`), and for a
/// reader by eye the ids, keys and amounts it carries.
pub(crate) fn file_fields(o: &EitherObj, v: &mut Value) {
    v["either"] = Value::from(o.word());
    let mut set = |k: &str, x: Value| v[k] = x;
    match o {
        EitherObj::Reserve { r, seed } => {
            set("sid", Value::from(to_hex(&r.sid)));
            set("owner", Value::from(to_hex(&r.owner)));
            set("held", Value::from(r.held));
            set("seed", Value::from(to_hex(seed)));
        }
        EitherObj::Order(o) => {
            set("sid", Value::from(to_hex(&o.sid)));
            set("owner", Value::from(to_hex(&o.owner)));
        }
        EitherObj::Note { n, .. } => {
            set("sid", Value::from(to_hex(&n.sid)));
            set("payee", Value::from(to_hex(&n.payee)));
            set("key", Value::from(to_hex(&n.key)));
            set("asked", Value::from(n.asked));
        }
        o => {
            if let Some(p) = o.position() {
                set("sid_a", Value::from(to_hex(&p.sid_a)));
                set("sid_b", Value::from(to_hex(&p.sid_b)));
            }
        }
    }
}

/// What a transaction made of this form, written as a file.
enum Made {
    Reserve(usize, Reserve, [u8; 32]),
    Order(usize, EitherOrder, bc::Book),
    Position(usize, Either),
    Statement(usize, Statement, Vec<u8>, Either, EitherNote),
    Pointed(usize, Pointed, Vec<u8>, Either, EitherNote),
    Note(usize, EitherNote, Vec<XLeg>, Vec<Option<HoldingFee>>),
    Call(usize, Reserve, [u8; 32], Statement, Vec<u8>),
    CallPointed(usize, Reserve, [u8; 32], Pointed, Vec<u8>),
    Called(usize, kpf_protocol::reserve::Called),
}

/// The files of what `tx` made, written as every bilateral object's are (`bilateral_cmds::write_bilateral`).
fn write_made(tx: &Transaction, made: &[Made], lib: &[u8; 32], net: Network, dir: &Path) -> R<Vec<String>> {
    let x = BilateralObj::Either;
    let m2: Vec<Made2> = made
        .iter()
        .map(|m| match m {
            Made::Reserve(i, r, seed) => Made2::Obj(*i, x(EitherObj::Reserve { r: *r, seed: *seed }), None),
            Made::Order(i, o, t) => Made2::Obj(*i, x(EitherObj::Order(*o)), Some(*t)),
            Made::Position(i, p) => Made2::Obj(*i, x(EitherObj::Position(p.clone())), None),
            Made::Statement(i, st, said, on, n) => Made2::Obj(*i, x(EitherObj::Statement { on: on.clone(), st: *st, said: said.clone(), note: *n }), None),
            Made::Pointed(i, q, said, on, n) => Made2::Obj(*i, x(EitherObj::Pointed { on: on.clone(), q: *q, said: said.clone(), note: *n }), None),
            Made::Note(i, n, legs, fees) => Made2::Obj(*i, x(EitherObj::Note { n: *n, legs: legs.clone(), fees: fees.clone() }), None),
            Made::Call(i, r, seed, st, said) => Made2::Obj(*i, x(EitherObj::Call { r: *r, seed: *seed, st: *st, said: said.clone() }), None),
            Made::CallPointed(i, r, seed, q, said) => Made2::Obj(*i, x(EitherObj::CallPointed { r: *r, seed: *seed, q: *q, said: said.clone() }), None),
            Made::Called(i, c) => Made2::Obj(*i, x(EitherObj::Called(*c)), None),
        })
        .collect();
    bc::write_bilateral(tx, &m2, lib, net, dir)
}

/// Verifies, prints, saves and (with `--submit`) sends; then the files of what it made (under `dry-run/` unless the node
/// accepted it).
#[allow(clippy::too_many_arguments)]
fn done(a: &Args, title: &str, sg: &OSigned, net: Network, node: &mut N, lib: &[u8; 32], made: &[Made], scripts: &[Made2]) -> R<Vec<String>> {
    let submit = a.has("submit");
    let ok = kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok();
    let r = finish_signed(a, title, sg, net, node, submit && ok);
    if !ok {
        return r.map(|_| vec![]);
    }
    let mut paths = vec![];
    if !a.has("no-save") {
        let dir = out_dir(a, !(submit && r.is_ok()));
        paths = write_made(&sg.tx, made, lib, net, &dir)?;
        bc::write_bilateral(&sg.tx, scripts, lib, net, &dir)?;
    }
    r.map(|_| paths)
}

// ---------------------------------------------------------------- what a side is told

/// What a side is told of its cell before it signs (9.5; RE-2): what backs its gain, in true words.
pub(crate) fn told(behind: bool, faces_behind: bool) -> Vec<String> {
    let mut v = vec![format!("THE CELL: your side {}; the other side {} (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9: the shape's entry and end, uncalled, with part payments to a key; testnet only)", if behind { "behind your reserve" } else { "in the position" }, if faces_behind { "may be behind its own reserve" } else { "in the position" })];
    if behind {
        v.push("  what backs your side: your reserve, over every leg it backs, whoever each faces; your reserve takes the leg only beside this order of yours, at its price and units, and only where its gate passes (KpfResTakeLeg)".into());
        v.push("  what you are paid: where you win against a side in the position, its margin pays your gain into your reserve as far as it goes, and your reserve bears the rest; against a side behind, the other reserve pays your gain into yours as far as it holds, and the rest is a claim owed to your reserve, counted there (your withdrawal waits on it until it is paid or you write it off)".into());
        v.push("  you are never liquidated in the position; your line is your reserve's requirement; you close by your own key at any time".into());
    } else {
        v.push("  what backs your gain: the other side's reserve, as far as it holds when its note is applied on that reserve's one output; the rest is a claim to your key. Where that reserve is called (anyone calls a reserve below its lower level), every claim on it is paid one share of all it holds, never first come. Your counter margin is met by that reserve's gate at the entry, not by coins".into());
        v.push("  your measure: your margin and your whole gain; you are not liquidated while you win, and you close by your own key at any time, for the liquidation fee into the other side's reserve below your maintenance and the tolerance more. No margin is added to this position in the first piece".into());
    }
    v.push("  unsafe as built (section 5): a lie nobody disputes within the dispute period takes all a reserve holds; a reserve's owner can pay itself from its reserve's gains; a note applied before a call lands is paid first come. Nothing of worth".into());
    v
}

// ---------------------------------------------------------------- the commands

fn reserve_open(a: &Args) -> R<()> {
    let net = net_of(a, &["market", "held", "lib", "lib-unchecked", "bond-bps", "anchor", "registry", "registry-unchecked", "script"])?;
    let mut node = connect(a)?;
    let lib = bc::lib_of(a)?;
    let (t, _market, committee, _scale, _pmax) = crate::ccmds::market_parts(a.need("market")?)?;
    let anchor = bc::anchor_bilateral_of(a, &lib, &mut node, net)?;
    let s = bc::script_in(a, &lib, "KpfResOpenBilateral", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, r) = eb::reserve_open_bilateral(&lib, &anchor, &s, t, committee, fk, price(a, "held")?, int_or(a, "bond-bps", 1_000)?, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let seed = kpf_protocol::thin_build::reserve_seed(&anchor);
    println!("a reserve of a bilateral registry: it backs a side of positions of 249 bytes, never one of 171; id {}, holding {} KAS; its owner is the funder", &to_hex(&r.sid)[..16], fmt_kas(r.held as i128));
    println!("it takes no statement (its dispute period is nothing): nobody calls it and nobody states a withdrawal of it; its owner withdraws at once while it backs no leg and owes nothing (`reserve withdraw`)");
    let sg = b.sign(&keys).map_err(e)?;
    done(a, "reserve open (KpfResOpenBilateral)", &sg, net, &mut node, &lib, &[Made::Reserve(0, r, seed)], &[Made2::Script(1, "KpfResOpenBilateral"), Made2::Obj(2, BilateralObj::Anchor, None)]).map(|_| ())
}

/// `order place --reserve MINE` / `--takes-behind`, and `buy`/`sell --reserve MINE` (`buy` some: the direction).
fn place(a: &Args, buy: Option<bool>) -> R<Vec<String>> {
    let net = net_of(a, &["market", "direction", "units", "price", "margin", "tip", "counter-margin-bps", "margin-cap-bps", "min-fill", "expiry", "positions", "coins-only", "takes-behind", "reserve", "anchor", "registry", "registry-unchecked", "lib", "lib-unchecked", "script", "dispute-period", "bond-bps", "fee-bps", "market-only", "apart", "daa"])?;
    if a.has("apart") {
        return Err(not_built("a key apart on an order of tag 32"));
    }
    // The mark by default, as an order of tag 26 has it (docs/DESIGN-STEP2-LEGS.md 3.1): 10 more on the direction;
    // --market-only keeps its position to this market.
    let marked = !a.has("market-only");
    let mut node = connect(a)?;
    let (t, market, committee, scale, price_max) = crate::ccmds::market_parts(a.need("market")?)?;
    let tpl = BilateralTerms { t, market, committee, scale, price_max, dispute_period: int_or(a, "dispute-period", 600)?, bond_bps: int_or(a, "bond-bps", 1_000)? };
    tpl.tool_check().map_err(e)?;
    let way = match (buy, a.get("direction")) {
        (Some(true), _) | (None, Some("long")) => LONG,
        (Some(false), _) | (None, Some("short")) => SHORT,
        (None, w) => return Err(format!("--direction is long or short, not `{}`", w.unwrap_or(""))),
    };
    // (A fee book: what this side pays a day, the one reader of `--fee-bps`; the books the market names, unless --force.)
    let book = bc::Book { terms: tpl, k: FeeTerms::k_of(way == LONG, crate::entrance::fee_bps_signed(a, true)?.unwrap_or(0)) };
    if book.k != 0 && !a.has("force") && !bc::market_books(a.need("market")?)?.contains(&book.k) {
        return Err(format!("REFUSED: the market names no fee book of {} bp a day (`fee_book_bps` in its file). --force places it all the same", crate::entrance::bp2(book.k.abs())));
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let reserve = match a.get("reserve") {
        Some(p) => Some(reserve_at(p, &mut node, net)?),
        None => None,
    };
    if let Some((_, r, _)) = &reserve {
        if r.owner != fk {
            return Err("REFUSED: --reserve is a reserve of another key: a side is behind a reserve of its own alone, placed by its owner's key (KpfResTakeLeg refuses any other)".into());
        }
        if r.sid != kpf_protocol::reserve::reserve_sid(&reserve.as_ref().expect("a reserve").2, &committee, &kpf_protocol::bilateral::terms_bytes(&tpl.t), &tpl_periods(&tpl)) {
            return Err("REFUSED: the reserve's committee, terms and periods are not the market's and these: it takes no leg of these terms (open a reserve with this market's file and the same --dispute-period and --bond-bps)".into());
        }
    } else if !a.has("takes-behind") {
        return Err("an order of tag 32 of a side in the position takes a side behind (--takes-behind); without it, `order place` with no --reserve places an order of tag 26, coins only".into());
    }
    let behind = reserve.is_some();
    let takes = !(behind && a.has("coins-only"));
    for s in told(behind, takes) {
        println!("{s}");
    }
    let left = parse_amount(a.need("units")?, scale)?;
    let margin = if behind { BEHIND_LEAST * int_or(a, "positions", 1)?.max(1) } else { price(a, "margin")? };
    let tip = if a.has("tip") { price(a, "tip")? } else { 0 };
    let min_fill = if a.has("min-fill") { parse_amount(a.need("min-fill")?, scale)? } else { 0 };
    // (A fee order expires a day after its placement unless --expiry says otherwise: a match held back starts the
    // leg's fee from the later order's landing, and the thirty days a reserve that pays holds are an amount fixed at
    // the take. Review T41-8.)
    let expiry = if a.has("expiry") || book.k == 0 {
        int_or(a, "expiry", 0)?
    } else {
        match crate::ocmds::now(a, &mut node) {
            Ok(now) => {
                println!("a fee order: it expires a day from now, at DAA {} (--expiry to say otherwise), so that nobody matches it late", now as i64 + 864_000);
                now as i64 + 864_000
            }
            Err(_) => {
                println!("a fee order WITH NO EXPIRY (the present is not known: give --daa or --node, or --expiry): a match held back starts its fee from its landing");
                0
            }
        }
    };
    let o = EitherOrder { tpl: book.hash(), owner: fk, sid: reserve.as_ref().map(|r| r.1.sid).unwrap_or(NONE), direction: way + if takes { TAKES_BEHIND } else { 0 } + if marked { ORDER_MARK } else { 0 }, left, price: price(a, "price")?, margin, tip, counter_margin: int_or(a, "counter-margin-bps", 0)?, margin_cap: int_or(a, "margin-cap-bps", 0)?, min_fill, expiry };
    o.check().map_err(e)?;
    if marked {
        println!("MARKED: its position may be merged with others of the same two keys and reserves in every market whose orders were marked too (--market-only keeps it to this market)");
    } else {
        println!("in this market alone (--market-only): its position is merged only with positions of this market");
    }
    if behind {
        println!("your side behind reserve {}: it brings {} KAS, one least of 1 KAS for each position it enters, and no margin", &to_hex(&o.sid)[..16], fmt_kas(margin as i128));
    }
    for line in fee_told(&book, way == LONG, behind, left, o.price) {
        println!("{line}");
    }
    let lib = match &reserve {
        Some((g, _, _)) => g.lib,
        None => bc::lib_of(a)?,
    };
    let anchor = bc::anchor_bilateral_of(a, &lib, &mut node, net)?;
    let s = bc::script_in(a, &lib, "KpfOrderPlaceBehind", &mut node, net)?;
    let b = eb::place_behind(&lib, &anchor, &s, &o, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    let paths = done(a, "order place (KpfOrderPlaceBehind)", &sg, net, &mut node, &lib, &[Made::Order(0, o, book)], &[Made2::Script(1, "KpfOrderPlaceBehind"), Made2::Obj(2, BilateralObj::Anchor, None)])?;
    if buy.is_some() {
        println!("NOTE: with no --dir (the book) `{}` with your reserve places this order at your limit and matches nothing: `order match` matches it with an order of tag 32", if buy == Some(true) { "buy" } else { "sell" });
    }
    Ok(paths)
}

/// The most a fee order's landing may stand before its match (review T40-3): a day, so that the thirty days of the
/// fee a reserve that pays holds are twenty-nine at the least from the leg's first block.
pub(crate) const FEE_CLOCK_AGE_MAX: i64 = 864_000;

/// What a side of a fee book is told before it signs (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The holding fee"): what it
/// pays or is paid a day at its limit, when the fee is paid, and where it is behind and pays, what its reserve keeps.
fn fee_told(book: &bc::Book, long: bool, behind: bool, units: i64, limit: i64) -> Vec<String> {
    let Some(ft) = book.fee() else { return vec![] };
    let mine = book.mine(long);
    let unit = ft.unit_at(limit).map(|u| u.abs()).unwrap_or(0);
    let day = kpf_protocol::bilateral::worth(units, unit, ft.terms.scale);
    let mut v = vec![format!("A HOLDING FEE (a fee book of {} bp a day): you {} {} bp of the entry's notional a day, {} KAS a day at your limit for these units (the match's price sets it), counted from the later order's landing; it is paid where the leg leaves (a close, a liquidation, a close by both, a net), in the end's gain; one signed number the two sides agree, the same rule whoever keeps a reserve", crate::entrance::bp2(ft.k.abs()), if mine > 0 { "pay" } else { "are paid" }, crate::entrance::bp2(mine.abs()), fmt_kas(day as i128))];
    if behind && mine > 0 {
        v.push(format!("  your reserve keeps, while the leg is open, thirty days of the fee, about {} KAS (its gate asks it at the entry, and your withdrawal leaves it); the fee counts on after them", fmt_kas((day as i128) * kpf_protocol::either::FEE_HELD_DAYS as i128)));
    }
    if mine < 0 {
        v.push("  what you are paid is in your gain: from a reserve behind the other side as far as it holds, thirty days of it held there from the leg's clock (beyond them it is paid as far as that reserve holds, and its owner's withdrawal can take what would pay it: close and enter again to have thirty days held anew); from a side in the position as far as its margin goes".into());
    }
    v
}

/// The max delay, a dispute period of nothing and the bond rate, as a reserve of this form's id is of them (27 bytes).
fn tpl_periods(t: &BilateralTerms) -> Vec<u8> {
    [t.t.late_daa, 0, t.bond_bps].iter().flat_map(|v| [&[0x08u8][..], &kpf_protocol::state::sm8(*v)].concat()).collect()
}

/// `reserve withdraw` of a reserve of this form: its owner takes `--amount` (by default all it holds beyond what every
/// unit it backs is worth at its market's limit) while it owes nothing (`KpfResWithdrawBilateral`, review T39).
fn withdraw(a: &Args) -> R<()> {
    let net = net_of(a, &["reserve", "amount", "script"])?;
    let mut node = connect(a)?;
    let (g, r, seed) = reserve_at(a.need("reserve")?, &mut node, net)?;
    let keep = kpf_protocol::either::kept(&r).ok_or("REFUSED: the reserve's rows are beyond what is counted")?;
    let amount = if a.has("amount") { price(a, "amount")? } else { r.held - keep };
    if keep > 0 {
        println!("the reserve backs legs: it keeps {} KAS, the most each leg's other side can gain (a leg it is long, its entry; one it is short, its worth at its market's limit less its entry) and thirty days of every fee it pays; no gain of its own is counted", fmt_kas(keep as i128));
    }
    kpf_protocol::either::withdrawn(&r, amount).map_err(|x| format!("REFUSED: {x}"))?;
    let s = bc::script_in(a, &g.lib, "KpfResWithdrawBilateral", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if !keys.has(&r.owner) {
        return Err("REFUSED: a reserve is withdrawn from by its owner alone: its key was not given (--key, or --funder)".into());
    }
    let (b, next) = eb::withdraw_behind(&g.lib, &g.live(r), &s, amount, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the owner takes {} KAS; the reserve holds {} KAS", fmt_kas(amount as i128), fmt_kas(next.held as i128));
    let sg = b.sign(&keys).map_err(e)?;
    done(a, "reserve withdraw (KpfResWithdrawBilateral)", &sg, net, &mut node, &g.lib, &[Made::Reserve(0, next, seed)], &[Made2::Script(1, "KpfResWithdrawBilateral")]).map(|_| ())
}

/// `reserve deposit` of a reserve of this form: its owner adds `--amount` to what it holds, by the 171 family's
/// `KpfBackedDeposit`, which asks its signature (review T39-5).
fn deposit_reserve(a: &Args) -> R<()> {
    let net = net_of(a, &["reserve", "amount", "script"])?;
    let mut node = connect(a)?;
    let (g, r, seed) = reserve_at(a.need("reserve")?, &mut node, net)?;
    let delta = price(a, "amount")?;
    if delta <= 0 {
        return Err("REFUSED: --amount is above nothing".into());
    }
    let s = bc::script_in(a, &g.lib, "KpfBackedDeposit", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if !keys.has(&r.owner) {
        return Err("REFUSED: a reserve is added to by its owner alone (KpfBackedDeposit asks its signature): its key was not given (--key, or --funder)".into());
    }
    let (b, next) = kpf_protocol::thin_build::reserve_deposit(&g.lib, &g.live(r), &s, delta, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the owner adds {} KAS; the reserve holds {} KAS", fmt_kas(delta as i128), fmt_kas(next.held as i128));
    let sg = b.sign(&keys).map_err(e)?;
    done(a, "reserve deposit (KpfBackedDeposit)", &sg, net, &mut node, &g.lib, &[Made::Reserve(0, next, seed)], &[Made2::Script(1, "KpfBackedDeposit")]).map(|_| ())
}

fn cancel(a: &Args) -> R<()> {
    let net = net_of(a, &["order", "script"])?;
    let mut node = connect(a)?;
    let (g, o, _) = order_at(a.need("order")?, &mut node, net)?;
    let s = bc::script_in(a, &g.lib, "KpfOrderCancelBehind", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if !keys.has(&o.owner) {
        return Err("REFUSED: the order's owner signs its cancel: no such key was given (--key)".into());
    }
    let b = eb::cancel_behind(&g.lib, &g.live(o), &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    println!("the order is cancelled: all it holds, {} KAS, back to its owner", fmt_kas(g.f.amount as i128));
    done(a, "order cancel (KpfOrderCancelBehind)", &sg, net, &mut node, &g.lib, &[], &[Made2::Script(1, "KpfOrderCancelBehind")]).map(|_| ())
}

fn match_cmd(a: &Args) -> R<()> {
    let net = net_of(a, &["long", "short", "reserve", "take", "units", "price", "script", "daa"])?;
    let mut node = connect(a)?;
    let (gl, long, bl) = order_at(a.need("long")?, &mut node, net)?;
    let (gs, short, ts) = order_at(a.need("short")?, &mut node, net)?;
    if bl != ts {
        return Err("REFUSED: the two orders are of other terms, or of two fee books".into());
    }
    let tl = bl.terms;
    let fee = bl.fee();
    let (mname, tname) = if fee.is_some() { ("KpfOrderMatchBehindFee", "KpfResTakeLegFee") } else { ("KpfOrderMatchBehind", "KpfResTakeLeg") };
    let lib = gl.lib;
    let n = if a.has("units") { parse_amount(a.need("units")?, tl.scale)? } else { long.left.min(short.left) };
    // (The price: the limit of the order that landed first, as a bilateral match takes it.)
    let x = if a.has("price") { price(a, "price")? } else if gl.f.daa.unwrap_or(0) <= gs.f.daa.unwrap_or(0) { long.price } else { short.price };
    let mut reserves = vec![];
    for p in a.all("reserve") {
        reserves.push(reserve_at(p, &mut node, net)?);
    }
    let mut takes = vec![];
    for p in a.all("take") {
        let mut b = a.clone();
        b.unset("script");
        b.set("script", p);
        takes.push(bc::script_in(&b, &lib, tname, &mut node, net)?);
    }
    let need = long.behind() as usize + short.behind() as usize;
    if takes.len() < need {
        return Err(format!("a side behind is taken by a copy of {tname}: give --take FILE for each ({need})"));
    }
    let leg = tl.leg(n, x);
    let lives: Vec<(OLive<Reserve>, [u8; 32], usize)> = reserves.iter().map(|(g, r, seed)| (g.live(*r), *seed, r.row_for(&kpf_protocol::reserve::RowHead::of(&leg)).unwrap_or(usize::MAX))).collect();
    let behind_of = |o: &EitherOrder, k: usize| -> R<Option<Behind>> {
        if !o.behind() {
            return Ok(None);
        }
        let (rl, seed, row) = lives.iter().find(|(l, _, _)| l.s.sid == o.sid).ok_or_else(|| format!("give --reserve FILE of the reserve {} behind an order", &to_hex(&o.sid)[..16]))?;
        if *row == usize::MAX {
            return Err("the reserve has no row for the leg's market: its four are other markets'".into());
        }
        Ok(Some(Behind { reserve: rl, seed: *seed, row: *row, take: &takes[k] }))
    };
    let ba = behind_of(&long, 0)?;
    let bb = behind_of(&short, long.behind() as usize)?;
    let ms = bc::script_in(a, &lib, mname, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let pay = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let (b, mb) = match &fee {
        Some(ft) => {
            if gl.f.daa.is_none() || gs.f.daa.is_none() {
                return Err("a match of a fee book reads each order's landing (its clock): an order's file says none (give --node, or the orders' files of the chain)".into());
            }
            // (Review T40-3: the leg's clock is the later order's landing, and a reserve that pays holds thirty days of
            // the fee from it: an order that landed long before the match would owe more than is held from the leg's
            // first block. No script sees the present, so the tool refuses it.)
            if !a.has("daa") && node.is_none() {
                return Err(format!("REFUSED: a match of a fee book reads the present (--daa N or --node URL): the leg's clock is the later order's landing, and an order that landed more than {FEE_CLOCK_AGE_MAX} DAA (a day) before the match is not matched (review T40-3). Nothing is sent"));
            }
            let now = crate::ocmds::now(a, &mut node)? as i64;
            let clock = gl.f.daa.unwrap_or(0).max(gs.f.daa.unwrap_or(0)) as i64;
            if now - clock > FEE_CLOCK_AGE_MAX {
                return Err(format!("REFUSED: the later order of this fee book landed at DAA {clock}, more than {FEE_CLOCK_AGE_MAX} DAA (a day) before the present {now}: its leg would start owing the fee from then, beyond the thirty days a reserve that pays holds from its first block (review T40-3). Each side places its order again. Nothing is sent"));
            }
            eb::match_behind_fee(&lib, ft, &gl.live(long), &gs.live(short), ba.as_ref(), bb.as_ref(), &ms, n, x, pay).map_err(e)?
        }
        None => eb::match_behind(&lib, &tl, &gl.live(long), &gs.live(short), ba.as_ref(), bb.as_ref(), &ms, n, x, pay).map_err(e)?,
    };
    let sg = b.sign(&keys).map_err(e)?;
    let p = &mb.m.position;
    println!("a position of 249 bytes: A {} , B {}; {} units at {} KAS; it holds {} KAS", if p.behind(SIDE_A) { format!("behind reserve {}", &to_hex(&p.sid_a)[..16]) } else { format!("in the position with {} KAS", fmt_kas(p.x.a_margin as i128)) }, if p.behind(SIDE_B) { format!("behind reserve {}", &to_hex(&p.sid_b)[..16]) } else { format!("in the position with {} KAS", fmt_kas(p.x.b_margin as i128)) }, fmt_units(n as i128, tl.scale as i128), fmt_kas(x as i128), fmt_kas(mb.m.value as i128));
    // (Where each object stands: the reserves first, then the position, then the rests, by their states.)
    let at = |h: &[u8; 32]| sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&lib, h));
    let mut made = vec![];
    for (r, seed) in [(mb.a, ba.as_ref().map(|b| b.seed)), (mb.b, bb.as_ref().map(|b| b.seed))] {
        if let (Some(r), Some(seed)) = (r, seed) {
            made.push(Made::Reserve(at(&r.hash()).ok_or("the reserve's output")?, r, seed));
        }
    }
    made.push(Made::Position(at(&p.hash()).ok_or("the position's output")?, p.clone()));
    for r in [&mb.m.long_rest, &mb.m.short_rest] {
        if let EitherRest::Order(o, _) = r {
            made.push(Made::Order(at(&o.hash()).ok_or("a rest's output")?, *o, bl));
        }
    }
    if let Some(f) = p.x.fee_of(0) {
        println!("its holding fee: {} sompi a unit a day, {} pays, counted from DAA {}", f.fee.abs(), if f.fee > 0 { "the long (A)" } else { "the short (B)" }, f.from);
    }
    let mut scripts = vec![Made2::Script(2, mname)];
    for i in [4usize, 6] {
        if i < sg.tx.inputs.len() && sg.input_labels[i] == tname {
            scripts.push(Made2::Script(i, tname));
        }
    }
    done(a, &format!("order match ({mname}, {tname})"), &sg, net, &mut node, &lib, &made, &scripts).map(|_| ())
}

fn side_of(a: &Args) -> R<i64> {
    match a.need("side")? {
        "a" => Ok(SIDE_A),
        "b" => Ok(SIDE_B),
        s => Err(format!("--side is a or b, not `{s}`")),
    }
}

/// The price of each leg of `p`: `--prices X,Y,...` one a leg, or `--price X` for every leg of a position of one
/// market. A position of several markets is stated at a price a leg, each its market's at the one grid time.
fn leg_prices(a: &Args, p: &Either) -> R<Vec<i64>> {
    let n = p.x.legs.len();
    if let Some(list) = a.get("prices") {
        let v: Vec<i64> = list.split(',').map(|x| parse_amount(x.trim(), 100_000_000)).collect::<R<Vec<i64>>>()?;
        if v.len() != n {
            return Err(format!("--prices gives one price a leg: the position has {n} leg(s)"));
        }
        return Ok(v);
    }
    let head = |l: &XLeg| (l.market, l.committee, l.scale, l.price_max);
    if p.x.legs.iter().any(|l| head(l) != head(&p.x.legs[0])) {
        return Err("REFUSED: the position's legs are of several markets: give --prices X,Y,... one a leg, each its market's price at the one grid time (`show` lists the legs)".into());
    }
    Ok(vec![price(a, "price")?; n])
}

fn state(a: &Args, kind: i64) -> R<()> {
    let net = net_of(a, &["position", "side", "price", "prices", "t0", "script"])?;
    let mut node = connect(a)?;
    let (g, p) = position_at(a.need("position")?, &mut node, net)?;
    let side = side_of(a)?;
    let t0 = int_or(a, "t0", 0)?;
    let xs = leg_prices(a, &p)?;
    let x = xs[0];
    let s = bc::script_in(a, &g.lib, p.named("KpfBiStateBehind"), &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let stater = p.x.key_of(stater_of(kind, side)).ok_or("the side")?;
    if !keys.has(&stater) {
        return Err(format!("REFUSED: a {} is stated by side {}'s key: no such key was given (--key)", if kind == KIND_POSITION_CLOSE { "close" } else { "liquidation" }, if stater_of(kind, side) == SIDE_A { "A" } else { "B" }));
    }
    let pos = g.live(p.clone());
    let (b, st, tk, en) = eb::end_behind_at(&g.lib, &pos, &s, kind, side, &xs, t0, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let at = if xs.iter().all(|y| *y == x) { format!("{} KAS", fmt_kas(x as i128)) } else { xs.iter().map(|y| format!("{} KAS", fmt_kas(*y as i128))).collect::<Vec<_>>().join(", ") };
    println!("the end at {at}: the note of side {}'s reserve asks {} KAS{} and holds {} KAS; {}; the fee {} KAS", if en.note.side == SIDE_A { "A" } else { "B" }, fmt_kas(en.note.asked as i128), if en.note.payee == NONE { " for the side in the position's key".to_string() } else { " into the other side's reserve".to_string() }, fmt_kas(en.note_value as i128), en.due.map(|d| format!("the side in the position is paid {} KAS", fmt_kas(d.1 as i128))).unwrap_or("nothing to a key".into()), fmt_kas(en.fee as i128));
    let sg = b.sign(&keys).map_err(e)?;
    let on = p.bound(kind, side, t0);
    done(a, "statement", &sg, net, &mut node, &g.lib, &[Made::Statement(0, st, tk.said(), on, en.note)], &[Made2::Script(1, p.named("KpfBiStateBehind"))]).map(|_| ())
}

fn apply(a: &Args) -> R<()> {
    let net = net_of(a, &["statement", "script"])?;
    let mut node = connect(a)?;
    let (g, st, _, on, q, note) = statement_at(a.need("statement")?, &mut node, net)?;
    if q.is_some() {
        return Err("a disputed statement is answered, not applied".into());
    }
    let s = bc::script_in(a, &g.lib, "KpfStmtApply", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let b = tb::bilateral_apply(&g.lib, &g.live(st), &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    // (The end's note is the first entry: its legs are the position's.)
    let o0 = st.outs.list()[0];
    println!("applied: the note of side {}'s reserve, holding {} KAS; apply it to its reserve with `reserve apply-note`", if note.side == SIDE_A { "A" } else { "B" }, fmt_kas(o0.value as i128));
    done(a, "statement apply (KpfStmtApply)", &sg, net, &mut node, &g.lib, &[Made::Note(0, note, on.x.legs.clone(), on.x.fees.clone())], &[Made2::Script(1, "KpfStmtApply")]).map(|_| ())
}

fn dispute(a: &Args) -> R<()> {
    let net = net_of(a, &["statement", "point", "script"])?;
    let mut node = connect(a)?;
    let (g, st, tk, on, q, note) = statement_at(a.need("statement")?, &mut node, net)?;
    if q.is_some() {
        return Err("the statement is disputed already".into());
    }
    let s = bc::script_in(a, &g.lib, "KpfStmtDisputePoint", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, q) = tb::bilateral_point(&g.lib, &g.live(st), &s, fk, int_or(a, "point", 0)?, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    done(a, "statement dispute (KpfStmtDisputePoint)", &sg, net, &mut node, &g.lib, &[Made::Pointed(0, q, tk.said(), on, note)], &[Made2::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
}

fn answer(a: &Args) -> R<()> {
    let net = net_of(a, &["statement", "script"])?;
    let mut node = connect(a)?;
    let (g, st, tk, on, q, note) = statement_at(a.need("statement")?, &mut node, net)?;
    let q = q.ok_or("an answer is of a disputed statement")?;
    if q.point != 0 {
        return Err(not_built("the answer of a row or a price of a statement with a side behind, at the command line (KpfStmtAnswerRow and KpfBiAnswerPriceBehind serve it)"));
    }
    let s = bc::script_in(a, &g.lib, on.named("KpfBiAnswerCloseBehind"), &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let right = on.end_right(st.kind, &tk, &st.stater_key, &st.outs, st.held);
    println!("the point 0 is {}", if right { "RIGHT: the statement stands again" } else { "WRONG: the position again, the disputer's bond back" });
    let (b, _) = eb::answer_close_behind(&g.lib, &g.live(q), &on, &tk, &s, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }, None).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    let name = on.named("KpfBiAnswerCloseBehind");
    let made = if right { vec![Made::Statement(0, st.again(), tk.said(), on, note)] } else { vec![Made::Position(0, on)] };
    done(a, "statement answer", &sg, net, &mut node, &g.lib, &made, &[Made2::Script(1, name)]).map(|_| ())
}

fn note_apply(a: &Args) -> R<()> {
    let net = net_of(a, &["note", "reserve", "script", "end"])?;
    let mut node = connect(a)?;
    let (gn, n, legs, fees) = note_at(a.need("note")?, &mut node, net)?;
    let (gr, r, seed) = reserve_at(a.need("reserve")?, &mut node, net)?;
    if r.sid != n.sid {
        return Err("REFUSED: the note is of another reserve".into());
    }
    if r.called != 0 && legs.is_empty() && n.key != NONE {
        return call_pay(a);
    }
    let payer_name = eb::payer_of_fees(legs.len(), &fees);
    let s = bc::script_in(a, &gr.lib, payer_name, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, ap) = eb::apply_behind_fees(&gr.lib, &gr.live(r), &gn.live(n), &legs, &fees, &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    if r.basis != ap.reserve.basis && fees.iter().any(|f| f.is_some()) {
        println!("the legs leave with the bound of every fee the reserve pays on them: its basis {} sompi, from {}", ap.reserve.basis, r.basis);
    }
    println!("applied{}: the reserve pays {} KAS{} and takes in {} KAS{}{}", if r.called != 0 { " to a called reserve (what the note asks is a claim, paid one share once no row of it has a unit)" } else { "" }, fmt_kas(ap.paid as i128), if n.payee == NONE { " to the note's key" } else { " into the payee's reserve, by its note with the leg" }, fmt_kas(ap.came as i128), ap.claim.map(|(c, _)| format!("; the rest, {} KAS, is a claim {}", fmt_kas(c.asked as i128), if c.payee == NONE { "to the key" } else { "owed to the payee's reserve, counted there" })).unwrap_or_default(), if ap.reserve.rows.iter().all(|x| x.gross == 0) { "; its rows are empty" } else { "" });
    let sg = b.sign(&keys).map_err(e)?;
    let mut made = vec![Made::Reserve(0, ap.reserve, seed)];
    let at = |h: &[u8; 32]| sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&gr.lib, h));
    if let Some((pn, _)) = ap.payee_note {
        made.push(Made::Note(at(&pn.hash()).ok_or("the payee's note")?, pn, legs.clone(), fees.clone()));
    }
    if let Some((c, _)) = ap.claim {
        made.push(Made::Note(at(&c.hash()).ok_or("the claim")?, c, vec![], vec![]));
    }
    done(a, "reserve apply-note", &sg, net, &mut node, &gr.lib, &made, &[Made2::Script(1, payer_name)]).map(|_| ())
}

fn show(a: &Args) -> R<()> {
    let path = a.need("object")?;
    let v = read_json(path)?;
    let kind = v.get("either").and_then(Value::as_str).unwrap_or("");
    let mut node = None;
    let net = Network::Testnet10;
    match kind {
        "reserve" => {
            let (_, r, _) = reserve_at(path, &mut node, net)?;
            println!("a reserve of a bilateral registry {}: owner {}, holds {} KAS, owes {} KAS (claims of this form), its basis {} sompi (what its legs were entered at and the bound of each fee it pays), it keeps {} KAS while its legs are open, {}", &to_hex(&r.sid)[..16], &to_hex(&r.owner)[..16], fmt_kas(r.held as i128), fmt_kas(r.owed as i128), r.basis, fmt_kas(kpf_protocol::either::kept(&r).unwrap_or(0) as i128), if r.called != 0 { "CALLED (a call on such a reserve is not built: it shares nothing)" } else { "not called" });
            for (i, row) in r.rows.iter().take(4).enumerate().filter(|(_, x)| x.gross != 0) {
                println!("  row {i}: net {} units, gross {} units", row.net, row.gross);
            }
        }
        "order" => {
            let (_, o, t) = order_at(path, &mut node, net)?;
            println!("an order of tag 32: {} {} units at {} KAS; its side {}; {}", if o.side_way() == LONG { "long" } else { "short" }, fmt_units(o.left as i128, t.terms.scale as i128), fmt_kas(o.price as i128), if o.behind() { format!("behind reserve {}", &to_hex(&o.sid)[..16]) } else { format!("in the position with {} KAS", fmt_kas(o.margin as i128)) }, if o.takes_behind() { "it takes a side behind" } else { "it faces a side in the position only" });
        }
        "position" => {
            let (_, p) = position_at(path, &mut node, net)?;
            for (s, w) in [(SIDE_A, "A"), (SIDE_B, "B")] {
                println!("side {w}: {}", if p.behind(s) { format!("behind reserve {} (its maintenance is that reserve's requirement; never liquidated in the position)", &to_hex(&p.sid_of(s))[..16]) } else { format!("in the position, margin {} KAS (measured with its whole gain)", fmt_kas(p.margin_of(s) as i128)) });
            }
            for (i, l) in p.x.legs.iter().enumerate() {
                println!("leg {i}: A {} {} units at {} KAS, market {}{}", if l.dir == LONG { "long" } else { "short" }, l.size, fmt_kas(l.entry as i128), &to_hex(&l.market)[..16], p.x.fee_of(i).map(|f| format!("; a holding fee of {} sompi a unit a day, the {} pays (the long pays where the fee is above zero, the short where it is below), counted from DAA {}", f.fee.abs(), if f.a_pays(l) { "side A" } else { "side B" }, f.from)).unwrap_or_default());
            }
            if p.flagged() {
                println!("a position with a holding fee: merged by both keys (KpfBiMergeHoldingFeeBehind), netted by KpfBiNetHoldingFeeBehind");
            }
            println!("the position holds {} KAS", fmt_kas(p.pot() as i128));
        }
        "note" => {
            let (_, n, _, _) = note_at(path, &mut node, net)?;
            println!("a note of reserve {}: {}; asks {} KAS {}", &to_hex(&n.sid)[..16], if n.is_claim() { "a claim (no leg)" } else { "its leg leaves" }, fmt_kas(n.asked as i128), if n.payee == NONE { "for a key" } else { "into a reserve" });
        }
        _ => println!("a statement on a position with a side behind ({kind})"),
    }
    Ok(())
}

/// The lines of the one book of orders of tag 32 in `--dir`: each says each side's switch.
pub(crate) fn book_rows(a: &Args, rows: &mut Vec<crate::entrance::BookRow>, aside: &mut Vec<String>) -> R<()> {
    let Some(dir) = a.get("dir") else { return Ok(()) };
    let Ok(rd) = std::fs::read_dir(dir) else { return Ok(()) };
    let mut node = None;
    for f in rd.flatten() {
        let p = f.path().display().to_string();
        if kind_of(&p).as_deref() != Some("order") {
            continue;
        }
        match order_at(&p, &mut node, Network::Testnet10) {
            // (An order behind a reserve of another key is placed by anyone and matched by nobody: the take refuses it.
            // Review T39-6.)
            Ok((_, o, _)) if o.behind() && reserve_owner(dir, &o.sid, &mut node).is_some_and(|k| k != o.owner) => aside.push(format!("{p}: an order of tag 32 behind a reserve of another key: not takeable (KpfResTakeLeg refuses it)")),
            Ok((g, o, t)) => rows.push(crate::entrance::BookRow {
                ask: o.side_way() == SHORT,
                unit: o.price as i128,
                units: o.left,
                reserve: o.behind().then(|| format!("behind {}{}", &to_hex(&o.sid)[..8], if reserve_owner(dir, &o.sid, &mut None).is_none() { " (its reserve not in the folder)" } else { "" })),
                fee: (t.k != 0).then(|| crate::entrance::fee_words(t.mine(o.side_way() != LONG))),
                what: format!("an order of tag 32 (scale {}): its side {}; the other side {}", t.terms.scale, if o.behind() { "behind a reserve" } else { "in the position" }, if o.takes_behind() { "in the position or behind a reserve" } else { "in the position only" }),
                landed: g.f.daa,
            }),
            Err(x) => aside.push(format!("{p}: {x}")),
        }
    }
    Ok(())
}

/// `position deposit` of a position of this form: anyone adds to the margin of a side in the position
/// (`KpfBiDepositBehind`); a side behind keeps none there, its reserve backs it.
fn deposit(a: &Args) -> R<()> {
    let net = net_of(a, &["position", "side", "amount", "script"])?;
    let mut node = connect(a)?;
    let (g, p) = position_at(a.need("position")?, &mut node, net)?;
    let side = side_of(a)?;
    if p.behind(side) {
        return Err(format!("REFUSED: side {} is behind reserve {}: it keeps no margin in the position (its reserve backs it: `reserve deposit` is not built at the command line, the reserve's owner holds it)", if side == SIDE_A { "A" } else { "B" }, &to_hex(&p.sid_of(side))[..16]));
    }
    let delta = price(a, "amount")?;
    let s = bc::script_in(a, &g.lib, "KpfBiDepositBehind", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, next) = eb::deposit_behind(&g.lib, &g.live(p.clone()), &s, side, delta, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("side {}'s margin in the position: {} KAS, {} KAS more; the position holds {} KAS", if side == SIDE_A { "A" } else { "B" }, fmt_kas(next.margin_of(side) as i128), fmt_kas(delta as i128), fmt_kas((g.f.amount as i64 + delta) as i128));
    let sg = b.sign(&keys).map_err(e)?;
    done(a, "position deposit (KpfBiDepositBehind)", &sg, net, &mut node, &g.lib, &[Made::Position(0, next)], &[Made2::Script(1, "KpfBiDepositBehind")]).map(|_| ())
}

/// `position close --both` of a position of this form: the two sides sign; at `--price` the note an end of a side behind
/// writes there (no fee), and the rest to the side in the position (`KpfBiCloseBothBehind`).
fn close_both(a: &Args) -> R<()> {
    let net = net_of(a, &["position", "both", "price", "prices", "t0", "script"])?;
    let mut node = connect(a)?;
    let (g, p) = position_at(a.need("position")?, &mut node, net)?;
    let xs = leg_prices(a, &p)?;
    let x = xs[0];
    let end = p.both_at_prices(&xs, int_or(a, "t0", 0)?, g.f.amount as i64).map_err(e)?;
    let (to_a, to_b) = match end.due {
        Some((k, d)) if k == p.x.a_key => (d, 0),
        Some((_, d)) => (0, d),
        None => (0, 0),
    };
    let s = bc::script_in(a, &g.lib, p.named("KpfBiCloseBothBehind"), &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if !keys.has(&p.x.a_key) || !keys.has(&p.x.b_key) {
        return Err("REFUSED: a close by both is signed by both sides' keys: give each (--funder, --key)".into());
    }
    let (b, note) = eb::close_both_behind(&g.lib, &g.live(p.clone()), &s, end.note.side, end.note.asked, end.note_value, to_a, to_b, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("closed by both at {} KAS: the note of side {}'s reserve asks {} KAS{} and holds {} KAS; {}", fmt_kas(x as i128), if note.side == SIDE_A { "A" } else { "B" }, fmt_kas(note.asked as i128), if note.payee == NONE { " for the side in the position's key" } else { " into the other side's reserve" }, fmt_kas(end.note_value as i128), end.due.map(|d| format!("the side in the position is paid {} KAS", fmt_kas(d.1 as i128))).unwrap_or("nothing to a key".into()));
    let sg = b.sign(&keys).map_err(e)?;
    done(a, "position close --both", &sg, net, &mut node, &g.lib, &[Made::Note(0, note, p.x.legs.clone(), p.x.fees.clone())], &[Made2::Script(1, p.named("KpfBiCloseBothBehind"))]).map(|_| ())
}

/// `buy`/`sell --reserve MINE --dir DIR`: the best resting order of tag 32 in DIR that crosses the limit and takes a
/// side behind is met by an order of mine behind my reserve at THAT order's limit (its least fill its whole size), and
/// at once a match of the two, as a bilateral `buy` meets a resting order (`order place`, `order match`): never one
/// order at my limit, which anyone could match anywhere up to it. With a node my order is waited for in a block, and
/// the next crossing order is met after; without one, the first alone (its copies' files are those given). What is
/// left is said; with `--rest` it is placed at the limit, and matches nothing.
fn trade(a: &Args, buy: bool) -> R<()> {
    let Some(dir) = a.get("dir") else { return place(a, Some(buy)).map(|_| ()) };
    let net = net_of(a, &["market", "units", "price", "reserve", "dir", "rest", "positions", "coins-only", "anchor", "registry", "registry-unchecked", "lib", "lib-unchecked", "script", "scripts", "dispute-period", "bond-bps", "take", "min-fill", "tip", "expiry", "fee-bps", "force", "market-only", "daa"])?;
    let mut node = connect(a)?;
    let (t, market, committee, scale, price_max) = crate::ccmds::market_parts(a.need("market")?)?;
    let tpl = bc::Book { terms: BilateralTerms { t, market, committee, scale, price_max, dispute_period: int_or(a, "dispute-period", 600)?, bond_bps: int_or(a, "bond-bps", 1_000)? }, k: FeeTerms::k_of(buy, crate::entrance::fee_bps_signed(a, true)?.unwrap_or(0)) };
    let (_, mine, _) = reserve_at(a.need("reserve")?, &mut node, net)?;
    let limit = price(a, "price")?;
    let mut want = parse_amount(a.need("units")?, scale)?;
    let (other, word) = if buy { (SHORT, "bought") } else { (LONG, "sold") };
    let crosses = |p: i64| if buy { p <= limit } else { p >= limit };
    // The book: orders of tag 32 of the other side, of these terms, that cross and take a side behind, best first.
    let mut found: Vec<(String, EitherOrder, Option<String>)> = vec![];
    let mut passed: Vec<String> = vec![];
    for f in std::fs::read_dir(dir).map_err(|x| format!("--dir {dir}: {x}"))?.flatten() {
        let path = f.path().display().to_string();
        if kind_of(&path).as_deref() != Some("order") {
            continue;
        }
        let Ok((_, o, ot)) = order_at(&path, &mut node, net) else { continue };
        if o.side_way() != other || !crosses(o.price) {
            continue;
        }
        let at = format!("a resting {} order of tag 32 at {} KAS for {} unit(s)", if other == LONG { "long" } else { "short" }, fmt_kas(o.price as i128), fmt_units(o.left as i128, scale as i128));
        if ot != tpl {
            passed.push(format!("{at}: of other terms or another fee book{}", if ot.terms == tpl.terms { format!(" (it pays {} bp a day where you would: --fee-bps of its book)", crate::entrance::bp2(ot.mine(buy))) } else { String::new() }));
        } else if !o.takes_behind() {
            passed.push(format!("{at}: it takes no side behind (coins only)"));
        } else if o.owner == mine.owner || o.sid == mine.sid {
            passed.push(format!("{at}: your own"));
        } else if !o.behind() {
            found.push((path, o, None));
        } else {
            // (Its reserve is in --dir and its owner placed it, or the take refuses it: review T39-6.)
            match reserve_file(dir, &o.sid, &mut node, net).and_then(|f| reserve_at(&f, &mut node, net).ok().map(|(_, r, _)| (f, r))) {
                Some((f, r)) if r.owner == o.owner => found.push((path, o, Some(f))),
                Some(_) => passed.push(format!("{at}: behind a reserve of another key (KpfResTakeLeg refuses it)")),
                None => passed.push(format!("{at}: its reserve {} is not in --dir", &to_hex(&o.sid)[..16])),
            }
        }
    }
    found.sort_by_key(|(_, o, _)| if buy { o.price } else { -o.price });
    for p in &passed {
        println!("passed over: {p}");
    }
    let mut met = 0;
    for (path, o, theirs) in found {
        if want <= 0 {
            break;
        }
        let n = want.min(o.left);
        println!("at {} KAS: your order behind reserve {} of {} unit(s), its least fill all of it; then the match", fmt_kas(o.price as i128), &to_hex(&mine.sid)[..16], fmt_units(n as i128, scale as i128));
        let mut b = a.clone();
        b.command = "order place".into();
        for k in ["dir", "rest", "take", "scripts"] {
            b.unset(k);
        }
        b.set("direction", if buy { "long" } else { "short" });
        b.set("units", &fmt_units(n as i128, scale as i128));
        b.set("min-fill", &fmt_units(n as i128, scale as i128));
        b.set("price", &fmt_kas(o.price as i128));
        if let Some(f) = script_from(a, "KpfOrderPlaceBehind") {
            b.set("script", &f);
        }
        let placed = place(&b, None)?;
        let Some(mine_order) = placed.first().cloned() else {
            println!("the order's file was not written (--no-save): its match is not sent");
            break;
        };
        if a.has("submit") && node.is_some() {
            let at = kpf_protocol::network::p2sh_address(&ObjFile::load(&mine_order)?.redeem, net);
            let landed = crate::node::wait_outputs(&mut node, &at, std::time::Duration::from_secs(30), &mut |node| Ok(got(&mine_order, node, net).is_ok_and(|(g, _)| g.f.daa.is_some())))?;
            if !landed {
                println!("your order ({mine_order}) is in no block after thirty seconds: its match is not sent. Match it (`order match`) or cancel it (`order cancel --order FILE`)");
                break;
            }
        }
        let mut m = a.with_only(&["funder", "funding", "key", "node", "network", "fee-rate", "fee-max", "out-dir", "no-save", "submit"]);
        m.command = "order match".into();
        m.set(if buy { "long" } else { "short" }, &mine_order);
        m.set(if buy { "short" } else { "long" }, &path);
        m.set("units", &fmt_units(n as i128, scale as i128));
        m.set("price", &fmt_kas(o.price as i128));
        m.add("reserve", a.need("reserve")?);
        if let Some(f) = &theirs {
            m.add("reserve", f);
        }
        for t in a.all("take") {
            m.add("take", t);
        }
        if let Some(f) = script_from(a, if tpl.k != 0 { "KpfOrderMatchBehindFee" } else { "KpfOrderMatchBehind" }) {
            m.set("script", &f);
        }
        match match_cmd(&m) {
            Ok(()) => {
                met += n;
                want -= n;
                println!("{word} {} unit(s) at {} KAS, behind your reserve", fmt_units(n as i128, scale as i128), fmt_kas(o.price as i128));
            }
            Err(x) => {
                println!("the match was not sent: {x}");
                println!("YOUR ORDER RESTS at {} KAS ({mine_order}): `order cancel --order {mine_order}` takes it off; the next crossing order is met", fmt_kas(o.price as i128));
                continue;
            }
        }
        if !(a.has("submit") && node.is_some()) {
            break;
        }
    }
    if met == 0 {
        println!("no resting order of tag 32 that takes a side behind crosses {} KAS", fmt_kas(limit as i128));
    }
    if want > 0 {
        if a.has("rest") && met == 0 {
            let mut b = a.clone();
            b.command = "order place".into();
            for k in ["dir", "rest", "take", "scripts"] {
                b.unset(k);
            }
            b.set("direction", if buy { "long" } else { "short" });
            b.set("units", &fmt_units(want as i128, scale as i128));
            place(&b, None)?;
        } else {
            println!("{} unit(s) are left{}", fmt_units(want as i128, scale as i128), if a.has("rest") { " (--rest places what is left once nothing crosses: run it again)" } else { ": --rest places them as your order at the limit" });
        }
    }
    Ok(())
}

/// The copy of `name` among `--scripts DIR`'s files, the newest by name.
fn script_from(a: &Args, name: &str) -> Option<String> {
    let dir = a.get("scripts")?;
    let want = format!("-script-{name}.json");
    std::fs::read_dir(dir).ok()?.flatten().map(|en| en.path().display().to_string()).filter(|f| f.ends_with(&want)).max()
}

/// The owner of the reserve `sid` whose file is in `dir`.
fn reserve_owner(dir: &str, sid: &[u8; 32], node: &mut N) -> Option<[u8; 32]> {
    let f = reserve_file(dir, sid, node, Network::Testnet10)?;
    reserve_at(&f, node, Network::Testnet10).ok().map(|(_, r, _)| r.owner)
}

/// The file in `dir` of the reserve `sid`.
fn reserve_file(dir: &str, sid: &[u8; 32], node: &mut N, net: Network) -> Option<String> {
    std::fs::read_dir(dir).ok()?.flatten().map(|en| en.path().display().to_string()).find(|p| kind_of(p).as_deref() == Some("reserve") && reserve_at(p, node, net).is_ok_and(|(_, r, _)| r.sid == *sid))
}

// ---------------------------------------------------------------- several legs

/// Who signs a merge or a net: `--both` both keys, `--alone` the key given of the two, else nobody.
fn by_flags(a: &Args, p: &Either, keys: &kpf_protocol::tx::KeySet) -> R<kpf_protocol::either::By> {
    use kpf_protocol::either::By;
    Ok(if a.has("both") {
        if !(keys.has(&p.x.a_key) && keys.has(&p.x.b_key)) {
            return Err("REFUSED: --both asks A's and B's keys (--funder, --key)".into());
        }
        By::Both
    } else if a.has("alone") {
        if keys.has(&p.x.a_key) {
            By::A
        } else if keys.has(&p.x.b_key) {
            By::B
        } else {
            return Err("REFUSED: --alone signs with a side's key: neither was given (--key)".into());
        }
    } else {
        By::Nobody
    })
}

/// `position merge --position P --with Q` of two positions of this form of the same two keys and reserves
/// (`KpfBiMergeBehind`): one of several legs, by nobody's signature where neither side stated on them, by a side's key
/// alone (`--alone`) or both (`--both`) as a bilateral merge asks. Each side behind's second least is paid back to its key.
fn merge(a: &Args) -> R<()> {
    let net = net_of(a, &["position", "with", "alone", "both", "script"])?;
    let mut node = connect(a)?;
    let (g1, p1) = position_at(a.need("position")?, &mut node, net)?;
    let (g2, p2) = position_at(a.need("with")?, &mut node, net)?;
    let fee = p1.flagged() || p2.flagged();
    let name = if fee { "KpfBiMergeHoldingFeeBehind" } else { "KpfBiMergeBehind" };
    let s = bc::script_in(a, &g1.lib, name, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let pay = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let (b, one) = if fee {
        if !(keys.has(&p1.x.a_key) && keys.has(&p1.x.b_key)) {
            return Err("REFUSED: a merge of a position with a holding fee is signed by both keys (KpfBiMergeHoldingFeeBehind): give each (--funder, --key)".into());
        }
        eb::merge_behind_fee(&g1.lib, &g1.live(p1.clone()), &g2.live(p2), &s, pay).map_err(|x| format!("REFUSED: {x}"))?
    } else {
        let by = by_flags(a, &p1, &keys)?;
        eb::merge_behind(&g1.lib, &g1.live(p1.clone()), &g2.live(p2), &s, by, pay).map_err(|x| format!("REFUSED: {x}"))?
    };
    println!("one position of {} legs; A's margin {} KAS, B's {} KAS; each side behind's second least back to its key{}", one.x.legs.len(), fmt_kas(one.x.a_margin as i128), fmt_kas(one.x.b_margin as i128), if fee { "; each leg keeps its fee and its clock" } else { "" });
    let sg = b.sign(&keys).map_err(e)?;
    done(a, &format!("position merge ({name})"), &sg, net, &mut node, &g1.lib, &[Made::Position(0, one)], &[Made2::Script(1, name)]).map(|_| ())
}

/// `leg net --position P --legs I,J` of a position of this form of several legs (`KpfBiNetBehind`): two legs of
/// opposite directions set off by the smaller's size, at their own entries; the note of the two pieces is applied to
/// its reserve with `reserve apply-note`.
fn net_legs(a: &Args) -> R<()> {
    let net = net_of(a, &["position", "legs", "alone", "both", "script"])?;
    let mut node = connect(a)?;
    let (g, p) = position_at(a.need("position")?, &mut node, net)?;
    let v: Vec<usize> = a.need("legs")?.split(',').map(|x| x.trim().parse::<usize>()).collect::<Result<Vec<_>, _>>().map_err(|_| "--legs I,J: the two legs, counted from 0")?;
    let [i, j] = v[..] else { return Err("--legs I,J: two legs, counted from 0".into()) };
    let (ia, ib) = (i.min(j), i.max(j));
    let name = if p.flagged() { "KpfBiNetHoldingFeeBehind" } else { "KpfBiNetBehind" };
    let s = bc::script_in(a, &g.lib, name, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let by = by_flags(a, &p, &keys)?;
    let pay = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let (b, after, note, least) = if p.flagged() {
        // (The time the cancelled units' balance is paid to: the input shown's landing, where one is read at all.)
        let latest = fu.iter().map(|c| c.daa as i64).max().unwrap_or(0);
        let t = p.x.net_fee_time(ia, ib, latest);
        if t != 0 {
            println!("the cancelled units owe each other a fee on balance: it is paid to DAA {t}, the side it is paid to signing");
        }
        eb::net_behind_fee(&g.lib, &g.live(p.clone()), &s, ia, ib, t, by, pay).map_err(|x| format!("REFUSED: {x}"))?
    } else {
        eb::net_behind(&g.lib, &g.live(p.clone()), &s, ia, ib, by, pay).map_err(|x| format!("REFUSED: {x}"))?
    };
    let pieces = p.net_pieces(ia, ib).ok_or("the legs")?;
    println!("set off {} unit(s) of legs {ia} and {ib}: the note of side {}'s reserve asks {} KAS and holds {} KAS; {} leg(s) left; apply the note with `reserve apply-note`", pieces[0].size, if note.side == SIDE_A { "A" } else { "B" }, fmt_kas(note.asked as i128), fmt_kas(least as i128), after.x.legs.len());
    let sg = b.sign(&keys).map_err(e)?;
    done(a, &format!("leg net ({name})"), &sg, net, &mut node, &g.lib, &[Made::Position(0, after), Made::Note(2, note, pieces.to_vec(), p.net_piece_fees(ia, ib))], &[Made2::Script(1, name)]).map(|_| ())
}

// ---------------------------------------------------------------- a hand-over and an offered side

/// The newcomer's reserve behind it (`--reserve MINE`, of the key `to`) and the copy of `KpfResTakeHandOver` that takes
/// it (`--take FILE`): its file, the reserve, its seed and the row the position's one leg goes into.
#[allow(clippy::type_complexity)]
fn newcomer_of(a: &Args, lib: &[u8; 32], p: &Either, to: [u8; 32], node: &mut N, net: Network) -> R<Option<(Got, Reserve, [u8; 32], usize, kpf_protocol::thin_build::LibScript)>> {
    let Some(path) = a.get("reserve") else { return Ok(None) };
    let (g, r, seed) = reserve_at(path, node, net)?;
    if r.owner != to {
        return Err("REFUSED: --reserve is a reserve of another key: a newcomer is behind a reserve of its own alone (KpfResTakeHandOver asks its owner's signature)".into());
    }
    let [l] = p.x.legs.as_slice() else { return Err("REFUSED: a newcomer behind a reserve takes a position of one leg; a position of several is handed to a newcomer in the position, or closed".into()) };
    let row = r.row_for(&kpf_protocol::reserve::RowHead::of(l)).ok_or("the reserve has no row for the leg's market: its four are other markets'")?;
    let mut b = a.clone();
    b.unset("script");
    b.set("script", a.need("take").map_err(|_| "a newcomer behind is taken by a copy of KpfResTakeHandOver: give --take FILE".to_string())?);
    let take = bc::script_in(&b, lib, "KpfResTakeHandOver", node, net)?;
    Ok(Some((g, r, seed, row, take)))
}

/// What the newcomer of `side` takes over of each leg's holding fee to `now` (a fee owed is counted in what a taker is
/// shown: the clock does not start again at a hand-over).
fn fees_told(p: &Either, side: i64, now: i64) {
    for (i, l) in p.x.legs.iter().enumerate() {
        if let Some(f) = p.x.fee_of(i) {
            let pays = (side == SIDE_A) == f.a_pays(l);
            println!("you take over leg {}'s holding fee: you {} {} sompi a unit a day ({} KAS a day); {} KAS owed from its clock to DAA {now} is yours {} at the end, beside what the price says", i + 1, if pays { "pay" } else { "are paid" }, f.fee.abs(), fmt_kas(f.day(l) as i128), fmt_kas(f.paid_to(l, now).0 as i128), if pays { "to pay" } else { "to be paid" });
        }
    }
}

/// What the side that stays is, and what a newcomer is let in as (RE-3), said before a hand-over or a taking.
fn stayer_told(p: &Either, side: i64) {
    let o = 3 - side;
    println!("the side that stays: {}; it {}", if p.behind(o) { format!("behind reserve {}", &to_hex(&p.sid_of(o))[..16]) } else { "in the position".to_string() }, if p.stayer_takes_behind(side) { "took a side behind: a newcomer may be in the position or behind its reserve" } else { "took coins only: a newcomer behind a reserve is refused, one in the position is let in" });
}

/// `position hand-over --position P --side a|b --to KEY [--reserve MINE --take T | --margin KAS] [--paid KAS] [--price
/// KAS]` of a position of this form (`KpfBiHandOverBehind`): both keys sign (`--funder`, `--key`); the newcomer funds.
fn hand_over(a: &Args) -> R<()> {
    let net = net_of(a, &["position", "side", "to", "reserve", "take", "margin", "paid", "price", "daa", "script", "mark", "close-at", "t0"])?;
    let mut node = connect(a)?;
    let (g, p) = position_at(a.need("position")?, &mut node, net)?;
    let side = side_of(a)?;
    let to = crate::keys::party(a.need("to")?, net)?;
    let nc = newcomer_of(a, &g.lib, &p, to, &mut node, net)?;
    stayer_told(&p, side);
    let now = if a.has("daa") || node.is_some() { crate::ocmds::now(a, &mut node)? as i64 } else { 0 };
    if p.x.has_fee() && now == 0 {
        return Err("REFUSED: the position carries a holding fee, and what it owes is counted at the present: give --daa N or --node URL. Nothing is sent".into());
    }
    fees_told(&p, side, now);
    let margin = if a.has("margin") { price(a, "margin")? } else { 0 };
    let paid = if a.has("paid") { price(a, "paid")? } else { 0 };
    let price_beside = if a.has("price") { price(a, "price")? } else { 0 };
    let s = bc::script_in(a, &g.lib, "KpfBiHandOverBehind", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let leaver = p.x.key_of(side).ok_or("a side is a or b")?;
    if !keys.has(&leaver) || !keys.has(&to) {
        return Err("REFUSED: a hand-over is signed by the side's key and the newcomer's: give each (--funder, --key)".into());
    }
    let stayer = p.x.key_of(3 - side).ok_or("a side is a or b")?;
    if p.backing_changes(side, nc.is_some()) {
        if !keys.has(&stayer) {
            if a.has("close-at") {
                return plain_close(a, side);
            }
            return Err(plain_form(side, "hand-over"));
        }
        stayer_signs(a, &p, side, nc.as_ref().map(|x| &x.1), if nc.is_some() { 0 } else { margin })?;
    }
    let lives = nc.as_ref().map(|(gr, r, seed, row, take)| (gr.live(*r), *seed, *row, take.clone()));
    let newcomer = lives.as_ref().map(|(rl, seed, row, take)| eb::Newcomer { reserve: rl, seed: *seed, row: *row, take });
    let (b, h, after) = eb::hand_over_behind(&g.lib, &g.live(p.clone()), &s, side, to, newcomer.as_ref(), margin, paid, price_beside, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|x| format!("REFUSED: {x}"))?;
    println!("side {} handed to {}: {}; the position holds {} KAS", if side == SIDE_A { "A" } else { "B" }, &to_hex(&to)[..16], if newcomer.is_some() { format!("behind its reserve {}, which takes the leg at its entry", &to_hex(&h.position.sid_of(side))[..16]) } else { format!("in the position with {} KAS", fmt_kas(h.position.margin_of(side) as i128)) }, fmt_kas(h.value as i128));
    if let Some((n, v)) = h.note {
        println!("the leaver was behind its reserve: it is paid into it (RE-5), by its note that takes the legs out at their entries and holds {} KAS (the side's least and {} KAS paid); apply it with `reserve apply-note`", fmt_kas(v as i128), fmt_kas(paid as i128));
        let _ = n;
    } else if h.to_leaver + price_beside > 0 {
        println!("the leaver, in the position, is paid {} KAS at its key", fmt_kas((h.to_leaver + price_beside) as i128));
    }
    let sg = b.sign(&keys).map_err(e)?;
    let at = |x: &[u8; 32]| sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&g.lib, x));
    let mut made = vec![Made::Position(0, h.position.clone())];
    if let Some((n, _)) = h.note {
        made.push(Made::Note(at(&n.hash()).ok_or("the leaver's note")?, n, p.x.legs.clone(), p.x.fees.clone()));
    }
    let mut scripts = vec![Made2::Script(1, "KpfBiHandOverBehind")];
    if let (Some(r), Some((_, _, seed, _, _))) = (after, nc.as_ref()) {
        made.push(Made::Reserve(at(&r.hash()).ok_or("the newcomer's reserve")?, r, *seed));
        scripts.push(Made2::Script(3, "KpfResTakeHandOver"));
    }
    done(a, "position hand-over (KpfBiHandOverBehind)", &sg, net, &mut node, &g.lib, &made, &scripts).map(|_| ())
}

/// A change of what backs a side, by a hand-over or a taking, without the side that stays (review T40-1): refused, and
/// the plain form said, which the side that stays need not sign: the leaver closes its legs at a price of the grid (an
/// end, disputed where it is not the market's, that pays the side that stays all it is owed) and the newcomer enters at
/// the market against a resting order.
fn plain_form(side: i64, cmd: &str) -> String {
    let s = if side == SIDE_A { "a" } else { "b" };
    format!("REFUSED: this {cmd} changes what backs side {s} (a reserve for coins, coins for a reserve, or one reserve for another), and the side that stays has not signed (give its key, --key): a new backing is measured at the leg's entry, not at the market, and what the leaver owes since the entry would be paid by nobody (review T40-1). Without its signature the plain form serves, in two steps: the leaver closes its legs by its own key at a price of the grid (`position close --position P --side {s} --price X --t0 T`, or this command with --close-at X --t0 T: an end, disputed where it is not the market's, that pays the side that stays all it is owed), then the newcomer enters at the market against a resting order (`buy`/`sell`). Nothing is sent")
}

/// What the side that stays signs where a side's backing changes (review T40-1): who backs the other side after, with
/// what, and the leg's loss or gain at the market's last reading (`--mark X`) that nobody pays at this change.
fn stayer_signs(a: &Args, p: &Either, side: i64, newcomer: Option<&Reserve>, margin: i64) -> R<()> {
    let after = match newcomer {
        Some(r) => format!("behind reserve {} holding {} KAS, gated at the leg's entry", &to_hex(&r.sid)[..16], fmt_kas(r.held as i128)),
        None => format!("in the position with {} KAS", fmt_kas(margin as i128)),
    };
    println!("THE SIDE THAT STAYS SIGNS (review T40-1): after this, side {} is backed {after}, not by what backs it now", if side == SIDE_A { "A" } else { "B" });
    if a.has("mark") {
        let m = price(a, "mark")?;
        let g: i64 = p.x.legs.iter().map(|l| { let (w, we) = (l.worth(m), l.worth(l.entry)); if l.dir == LONG { w - we } else { we - w } }).sum();
        let mine = if side == SIDE_A { g } else { -g };
        println!("  at {} KAS (--mark) the leaving side {} {} KAS since the entry, which this change does not settle", fmt_kas(m as i128), if mine < 0 { "owes" } else { "is owed" }, fmt_kas(mine.unsigned_abs() as i128));
    } else {
        println!("  give --mark X to see what the leaving side owes or is owed at the market since the entry, which this change does not settle");
    }
    Ok(())
}

/// The plain form's first step under `position hand-over` or `offer take` where the side that stays has not signed:
/// the leaver's close of its legs at `--close-at X` of `--t0 T` (`position close`).
fn plain_close(a: &Args, side: i64) -> R<()> {
    let mut c = a.clone();
    for k in ["to", "reserve", "take", "margin", "paid", "price", "daa", "mark", "close-at", "script", "side"] {
        c.unset(k);
    }
    c.add("side", if side == SIDE_A { "a" } else { "b" });
    c.add("price", a.need("close-at")?);
    println!("the side that stays has not signed: the plain form, step 1: the leaver closes its legs at {} KAS (an end, disputable, that pays the side that stays all it is owed); step 2, once it is applied: the newcomer enters at the market (`buy`/`sell` against a resting order)", a.need("close-at")?);
    state(&c, KIND_POSITION_CLOSE)
}

/// `offer place --position P --side a|b --price KAS [--gift KAS] [--to KEY] [--expiry DAA]` of a position of this form:
/// the note of `KpfOfferPlaceBilateral` (which never reads the position), its hash of the 249 bytes; the side's key
/// signs and funds.
fn offer_place(a: &Args) -> R<()> {
    let net = net_of(a, &["position", "side", "price", "gift", "to", "expiry", "offer-coins", "anchor", "registry", "registry-unchecked", "script", "daa"])?;
    let mut node = connect(a)?;
    let (g, p) = position_at(a.need("position")?, &mut node, net)?;
    let side = side_of(a)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let key = p.x.key_of(side).ok_or("a side is a or b")?;
    if !keys.has(&key) {
        return Err("REFUSED: a side is offered by its own key (--funder, or --key)".into());
    }
    let now = if a.has("daa") || node.is_some() { crate::ocmds::now(a, &mut node)? as i64 } else { 0 };
    let expiry = if a.has("expiry") { int_or(a, "expiry", 0)? } else { now + kpf_protocol::bilateral::OFFER_EXPIRY_DEFAULT };
    let to = if a.has("to") { crate::keys::party(a.need("to")?, net)? } else { NONE };
    let gift = if a.has("gift") { price(a, "gift")? } else { 0 };
    let o = p.offered(side, price(a, "price")?, gift, to, expiry).map_err(e)?;
    let value = if a.has("offer-coins") { price(a, "offer-coins")? } else { o.least() };
    let anchor = bc::anchor_bilateral_of(a, &g.lib, &mut node, net)?;
    if anchor.id != Some(g.f.covenant_id) {
        return Err("REFUSED: the anchor is not of the position's registry: the note would stand under another id, and no taking reads it".into());
    }
    let s = bc::script_in(a, &g.lib, "KpfOfferPlaceBilateral", &mut node, net)?;
    let b = tb::bilateral_offer_place(&g.lib, &anchor, &s, &o, value as u64, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    stayer_told(&p, side);
    println!("offered: side {} of the position for {} KAS, to {}; the taker keeps {} KAS of the note's {} KAS; expiry DAA {expiry}", if side == SIDE_A { "A" } else { "B" }, fmt_kas(o.price as i128), if o.anyone() { "anyone".to_string() } else { to_hex(&o.to)[..16].to_string() }, fmt_kas(gift as i128), fmt_kas(value as i128));
    println!("at the taking you are paid the price, the margin added to your side after this offer, and the note's coins less the gift{}", if p.behind(side) { ": into your reserve, by its note that takes the legs out at their entries (RE-5)" } else { ": at your key" });
    let sg = b.sign(&keys).map_err(e)?;
    let made = [Made2::Obj(0, BilateralObj::Offer(o), None), Made2::Script(1, "KpfOfferPlaceBilateral"), Made2::Obj(2, BilateralObj::Anchor, None)];
    done(a, "offer place (KpfOfferPlaceBilateral)", &sg, net, &mut node, &g.lib, &[], &made).map(|_| ())
}

/// `offer take --offer O --position P [--reserve MINE --take T | --delta KAS]` of a position of this form
/// (`KpfOfferTakeBehind`): the funder, the newcomer, signs alone.
fn offer_take(a: &Args) -> R<()> {
    let net = net_of(a, &["offer", "position", "reserve", "take", "delta", "daa", "script", "mark"])?;
    let mut node = connect(a)?;
    let l = bc::load(a.need("offer")?, &mut node, net)?;
    let BilateralObj::Offer(o) = l.obj else { return Err("--offer is not the file of the note of an offered side".into()) };
    let (g, p) = position_at(a.need("position")?, &mut node, net)?;
    if l.lib != g.lib || l.f.covenant_id != g.f.covenant_id {
        return Err("REFUSED: the note does not stand under the position's id in its library: no taking reads it".into());
    }
    if !p.offer_of(&o) {
        return Err("REFUSED: the note is not of this position: its hash leaves out the two margins, the position cooldown and the other side's time, and nothing else (the position changed since it was offered)".into());
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let nc = newcomer_of(a, &g.lib, &p, fk, &mut node, net)?;
    stayer_told(&p, o.side);
    let now = if a.has("daa") || node.is_some() { crate::ocmds::now(a, &mut node)? as i64 } else { 0 };
    if p.x.has_fee() && now == 0 {
        return Err("REFUSED: the position carries a holding fee, and what it owes is counted at the present: give --daa N or --node URL. Nothing is sent".into());
    }
    fees_told(&p, o.side, now);
    let delta = if a.has("delta") { price(a, "delta")? } else { 0 };
    if p.backing_changes(o.side, nc.is_some()) {
        if !keys.has(&p.x.key_of(3 - o.side).ok_or("a side is a or b")?) {
            return Err(plain_form(o.side, "taking of an offered side"));
        }
        stayer_signs(a, &p, o.side, nc.as_ref().map(|x| &x.1), p.margin_of(o.side) + delta)?;
    }
    let s = bc::script_in(a, &g.lib, "KpfOfferTakeBehind", &mut node, net)?;
    let lives = nc.as_ref().map(|(gr, r, seed, row, take)| (gr.live(*r), *seed, *row, take.clone()));
    let newcomer = lives.as_ref().map(|(rl, seed, row, take)| eb::Newcomer { reserve: rl, seed: *seed, row: *row, take });
    let note = OLive { s: o, value: l.f.amount, id: Some(l.f.covenant_id), op: l.f.op, daa: l.f.daa.unwrap_or(0) };
    let (b, h, after) = eb::offer_take_behind(&g.lib, &g.live(p.clone()), &note, &s, fk, newcomer.as_ref(), delta, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|x| format!("REFUSED: {x}"))?;
    let pay = p.offer_pay(&o, l.f.amount as i64).unwrap_or(0);
    println!("taken: side {} is yours, {}; the leaver is paid {} KAS {}", if o.side == SIDE_A { "A" } else { "B" }, if newcomer.is_some() { "behind your reserve, which takes the leg at its entry".to_string() } else { format!("in the position with {} KAS", fmt_kas(h.position.margin_of(o.side) as i128)) }, fmt_kas(pay as i128), if h.note.is_some() { "into its reserve, by its note (apply it with `reserve apply-note`)" } else { "at its key" });
    let sg = b.sign(&keys).map_err(e)?;
    let at = |x: &[u8; 32]| sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&g.lib, x));
    let mut made = vec![Made::Position(0, h.position.clone())];
    if let Some((n, _)) = h.note {
        made.push(Made::Note(at(&n.hash()).ok_or("the leaver's note")?, n, p.x.legs.clone(), p.x.fees.clone()));
    }
    let mut scripts = vec![Made2::Script(1, "KpfOfferTakeBehind")];
    if let (Some(r), Some((_, _, seed, _, _))) = (after, nc.as_ref()) {
        made.push(Made::Reserve(at(&r.hash()).ok_or("the newcomer's reserve")?, r, *seed));
        scripts.push(Made2::Script(4, "KpfResTakeHandOver"));
    }
    done(a, "offer take (KpfOfferTakeBehind)", &sg, net, &mut node, &g.lib, &made, &scripts).map(|_| ())
}

// ---------------------------------------------------------------- a reserve that cannot pay in full

/// A call's file: the reserve as it binds it, the seed of its id, the statement, its dispute where it is disputed, and
/// what it says (a trace).
fn call_file(path: &str, node: &mut N, net: Network) -> R<(Got, Reserve, [u8; 32], Statement, Option<Pointed>, Vec<u8>)> {
    match got(path, node, net)? {
        (g, EitherObj::Call { r, seed, st, said }) => Ok((g, r, seed, st, None, said)),
        (g, EitherObj::CallPointed { r, seed, q, said }) => Ok((g, r, seed, q.st, Some(q), said)),
        _ => Err(format!("{path} is not the file of a call on a reserve of a bilateral registry")),
    }
}

/// The call object's file: written where a call is applied.
fn called_file(path: &str, node: &mut N, net: Network) -> R<(Got, kpf_protocol::reserve::Called)> {
    match got(path, node, net)? {
        (g, EitherObj::Called(c)) => Ok((g, c)),
        _ => Err(format!("{path} is not the file of a call (`statement apply` of a call writes it)")),
    }
}

/// A call's prices, one a row: `--price X` for every row that has a market, or `--prices X,Y,Z,W`.
fn call_prices(a: &Args, r: &Reserve) -> R<[i64; 4]> {
    let mut p = [0i64; 4];
    if let Some(list) = a.get("prices") {
        for (i, x) in list.split(',').enumerate().take(4) {
            p[i] = parse_amount(x.trim(), 100_000_000)?;
        }
    } else {
        let x = price(a, "price")?;
        for (i, row) in r.rows.iter().take(4).enumerate() {
            if row.key.market != [0; 32] {
                p[i] = x;
            }
        }
    }
    Ok(p)
}

/// The reserve and the call a call's application writes, of the call as said (the list said: review T41-2).
fn applied_call(r: &Reserve, st: &Statement, said: &[u8]) -> R<(Reserve, kpf_protocol::reserve::Called)> {
    let (cr, call) = call_applied(r, st, said);
    Ok((cr, call.ok_or("the call's list is not one a call object holds")?))
}

/// `reserve call --reserve R --price X [--t0 T]`: anyone calls a reserve of this form below its lower level at the
/// prices given (`KpfResStateShortBilateral`; the outputs are the script's). Refused where no call is due.
fn call_state(a: &Args) -> R<()> {
    let net = net_of(a, &["reserve", "price", "prices", "t0", "daa", "script", "force"])?;
    let mut node = connect(a)?;
    let (g, r, seed) = reserve_at(a.need("reserve")?, &mut node, net)?;
    let p = call_prices(a, &r)?;
    let t0 = if a.has("t0") { int_or(a, "t0", 0)? } else {
        let now = crate::ocmds::now(a, &mut node)? as i64;
        now - now % 100
    };
    let s = bc::script_in(a, &g.lib, "KpfResStateShortBilateral", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let pay = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let (b, st, t) = if a.has("force") && short_stated(&r, p, t0, g.live(r).value as i64, fk).is_err() {
        // (The script computes the outputs and judges nothing: a call no rule makes due is answered wrong at point 0.)
        let (st, _, t) = short_said(&r, p, t0, g.live(r).value as i64, fk).map_err(|x| format!("REFUSED: {x}"))?;
        println!("FORCED: no call is due at these prices by the rule; stated anyway, it is answered wrong at its point 0 and half its bond is lost");
        (eb::state_short_as(&g.lib, &g.live(r), &s, &st, &t.said(), pay).map_err(e)?, st, t)
    } else {
        eb::state_short(&g.lib, &g.live(r), &s, p, t0, fk, pay).map_err(|x| format!("REFUSED: {x}"))?
    };
    println!("a call on reserve {} at DAA {t0}, its bond {} KAS: once it stands its dispute period ({} DAA) it is applied (`statement apply`), the reserve called, every note that asks it a claim and every claim paid one share", &to_hex(&r.sid)[..16], fmt_kas(st.bond as i128), SHORT_DISPUTE);
    let sg = b.sign(&keys).map_err(e)?;
    done(a, "reserve call (KpfResStateShortBilateral)", &sg, net, &mut node, &g.lib, &[Made::Call(0, r, seed, st, t.said())], &[Made2::Script(1, "KpfResStateShortBilateral")]).map(|_| ())
}

/// `statement dispute|answer|apply --statement CALL` of a call: the built scripts of a call (`KpfStmtDisputePoint`,
/// `KpfResAnswerCall` at point 0, `KpfStmtApply`).
fn call_statement(a: &Args, what: &str) -> R<()> {
    let net = net_of(a, &["statement", "point", "price-note", "script"])?;
    let mut node = connect(a)?;
    let (g, r, seed, st, q, said) = call_file(a.need("statement")?, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let pay = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    // (A row or a price answered, a point lapsed or dismissed, a call out of its time voided: review T41-1.)
    if what == "answer" && q.is_some_and(|q| q.point != 0) {
        let q = q.expect("a point");
        let t = kpf_protocol::reserve::Traced::read(&said).ok_or("the call's trace")?;
        let point = int_or(a, "point", q.point)?;
        if point != q.point {
            return Err(format!("the point disputed is {}: it is the one answered", q.point));
        }
        let (b, right, name, cited) = if point < kpf_protocol::reserve::trace_price_point(0) {
            let s = bc::script_in(a, &g.lib, "KpfResAnswerRow", &mut node, net)?;
            let (b, right) = kpf_protocol::thin_build::reserve_answer_row_t(&g.lib, &g.live(q), &r, &t, point, &s, fk, pay, None).map_err(e)?;
            (b, right, "KpfResAnswerRow", false)
        } else {
            let s = bc::script_in(a, &g.lib, "KpfResAnswerPrice", &mut node, net)?;
            let e_at = (point - 4) as usize;
            let in_order = t.list.get(e_at - 1).is_some_and(|x| (e_at < 2 || t.list[e_at - 2].below(x)) && x.day == 0);
            if in_order {
                let n = node.as_mut().ok_or("a price of a call is answered with the committee's: --price-note FILE (a price note of the entry's market at the call's time) and --node URL")?;
                let (cited, commit) = crate::ncmds::cited_of(a.need("price-note")?, n)?;
                kpf_protocol::verify::set_chain_view(vec![(cited.witness.block, commit)]);
                let copy = crate::ncmds::copy_at(&g.lib, "KpfPriceCite", &mut node, net, &[])?;
                let (b, right) = kpf_protocol::thin_build::reserve_answer_price_t(&g.lib, &g.live(q), &r, seed, &t, point, &s, Some((&copy, &cited)), fk, pay, None).map_err(e)?;
                (b, right, "KpfResAnswerPrice", true)
            } else {
                let (b, right) = kpf_protocol::thin_build::reserve_answer_price_t(&g.lib, &g.live(q), &r, seed, &t, point, &s, None, fk, pay, None).map_err(e)?;
                (b, right, "KpfResAnswerPrice", false)
            }
        };
        println!("the point {point} is {}", if right { "RIGHT: the call stands again" } else { "WRONG: the reserve again, the disputer's bond back" });
        let sg = b.sign(&keys).map_err(e)?;
        let made = if right { vec![Made::Call(0, r, seed, st.again(), said)] } else { vec![Made::Reserve(0, r, seed)] };
        let mut scripts = vec![Made2::Script(1, name)];
        if cited {
            scripts.push(Made2::Script(2, "KpfPriceCite"));
        }
        return done(a, &format!("statement answer ({name})"), &sg, net, &mut node, &g.lib, &made, &scripts).map(|_| ());
    }
    if what == "lapse" || what == "dismiss" {
        let q = q.ok_or("a lapse or a dismissal is of a disputed call")?;
        let s = bc::script_in(a, &g.lib, "KpfStmtDisputePoint", &mut node, net)?;
        let obj = g.live(q);
        let (b, made) = if what == "lapse" {
            println!("the point {} lapses: nobody answered it within the period; the reserve again, the caller's bond lost (half to the disputer)", q.point);
            (tb::bilateral_lapse(&g.lib, &obj, &s, pay).map_err(|x| format!("REFUSED: {x}"))?, Made::Reserve(0, r, seed))
        } else {
            println!("the dispute is dismissed: it landed after the last time to dispute; the call again");
            (tb::bilateral_dismiss(&g.lib, &obj, &s, fk, pay).map_err(|x| format!("REFUSED: {x}"))?, Made::Call(0, r, seed, st.again(), said))
        };
        let sg = b.sign(&keys).map_err(e)?;
        return done(a, &format!("statement {what} (KpfStmtDisputePoint)"), &sg, net, &mut node, &g.lib, &[made], &[Made2::Script(1, "KpfStmtDisputePoint")]).map(|_| ());
    }
    if what == "void" {
        if q.is_some() {
            return Err("a disputed call is answered, lapsed or dismissed, not voided".into());
        }
        let s = bc::script_in(a, &g.lib, "KpfStmtVoid", &mut node, net)?;
        let b = kpf_protocol::thin_build::stated_void(&g.lib, &g.live(st), &s, fk, pay).map_err(|x| format!("REFUSED: {x}"))?;
        println!("the call is voided: it landed out of its time; the reserve again");
        let sg = b.sign(&keys).map_err(e)?;
        return done(a, "statement void (KpfStmtVoid)", &sg, net, &mut node, &g.lib, &[Made::Reserve(0, r, seed)], &[Made2::Script(1, "KpfStmtVoid")]).map(|_| ());
    }
    match what {
        "dispute" => {
            if q.is_some() {
                return Err("the call is disputed already".into());
            }
            let s = bc::script_in(a, &g.lib, "KpfStmtDisputePoint", &mut node, net)?;
            let (b, q) = kpf_protocol::thin_build::point_dispute(&g.lib, &g.live(st), &s, fk, int_or(a, "point", 0)?, pay).map_err(e)?;
            let sg = b.sign(&keys).map_err(e)?;
            done(a, "statement dispute (KpfStmtDisputePoint)", &sg, net, &mut node, &g.lib, &[Made::CallPointed(0, r, seed, q, said)], &[Made2::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
        }
        "answer" => {
            let q = q.ok_or("an answer is of a disputed call")?;
            let t = kpf_protocol::reserve::Traced::read(&said).ok_or("the call's trace")?;
            let s = bc::script_in(a, &g.lib, "KpfResAnswerCall", &mut node, net)?;
            let (b, right) = kpf_protocol::thin_build::answer_call_t(&g.lib, &g.live(q), &r, &t, &s, fk, pay, None).map_err(e)?;
            println!("the point 0 is {}", if right { "RIGHT: the call stands again" } else { "WRONG: the reserve again, the disputer's bond back" });
            let sg = b.sign(&keys).map_err(e)?;
            let made = if right { vec![Made::Call(0, r, seed, st.again(), said)] } else { vec![Made::Reserve(0, r, seed)] };
            done(a, "statement answer (KpfResAnswerCall)", &sg, net, &mut node, &g.lib, &made, &[Made2::Script(1, "KpfResAnswerCall")]).map(|_| ())
        }
        _ => {
            if q.is_some() {
                return Err("a disputed call is answered, not applied".into());
            }
            let s = bc::script_in(a, &g.lib, "KpfStmtApply", &mut node, net)?;
            let b = tb::bilateral_apply(&g.lib, &g.live(st), &s, pay).map_err(e)?;
            let (cr, call) = applied_call(&r, &st, &said)?;
            let sg = b.sign(&keys).map_err(e)?;
            let at = |h: &[u8; 32]| sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&g.lib, h));
            println!("applied: reserve {} is called at DAA {}: anyone closes its positions at the call's prices (`reserve call-close`), and once no row has a unit every claim is paid one share (`reserve call-pay`)", &to_hex(&r.sid)[..16], st.t0);
            let made = [Made::Reserve(at(&cr.hash()).ok_or("the called reserve")?, cr, seed), Made::Called(at(&call.hash()).ok_or("the call")?, call)];
            done(a, "statement apply (KpfStmtApply)", &sg, net, &mut node, &g.lib, &made, &[Made2::Script(1, "KpfStmtApply")]).map(|_| ())
        }
    }
}

/// `reserve call-close --position P --call C`: anyone closes a position of this form a side of which is behind the
/// called reserve, at the call's price (`KpfResCallCloseBehind`).
fn call_close(a: &Args) -> R<()> {
    let net = net_of(a, &["position", "call", "script", "reserve"])?;
    let mut node = connect(a)?;
    let (g, p) = position_at(a.need("position")?, &mut node, net)?;
    let (gc, c) = called_file(a.need("call")?, &mut node, net)?;
    let side = [SIDE_A, SIDE_B].into_iter().find(|s| p.behind(*s) && p.sid_of(*s) == c.sid).ok_or("REFUSED: no side of the position is behind the called reserve")?;
    // (Both sides behind: the other side's reserve is shown, and the earlier call closes: review T41-4.)
    let other = match a.get("reserve") {
        Some(f) => Some(reserve_at(f, &mut node, net)?),
        None if p.behind(3 - side) => return Err("REFUSED: both sides of the position are behind: give the other side's reserve (--reserve FILE); where it was called earlier, the position closes at that call's prices".into()),
        None => None,
    };
    let s = bc::script_in(a, &g.lib, "KpfResCallCloseBehind", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let ol = other.as_ref().map(|(go, o, _)| go.live(*o));
    let (b, en) = eb::call_close_behind(&g.lib, &g.live(p.clone()), &gc.live(c), &s, side, ol.as_ref(), Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|x| format!("REFUSED: {x}"))?;
    println!("closed at the call's price: the note of reserve {} asks {} KAS and holds {} KAS{}; apply it with `reserve apply-note` (a claim where it asks the called reserve)", &to_hex(&en.note.sid)[..16], fmt_kas(en.note.asked as i128), fmt_kas(en.note_value as i128), en.due.map(|(_, d)| format!("; the side in the position is paid {} KAS of its margin", fmt_kas(d as i128))).unwrap_or_default());
    let sg = b.sign(&keys).map_err(e)?;
    let mut made = vec![Made::Note(0, en.note, p.x.legs.clone(), p.x.fees.clone()), Made::Called(2, c)];
    if let Some((_, o, oseed)) = other {
        made.push(Made::Reserve(3, o, oseed));
    }
    done(a, "reserve call-close (KpfResCallCloseBehind)", &sg, net, &mut node, &g.lib, &made, &[Made2::Script(1, "KpfResCallCloseBehind")]).map(|_| ())
}

/// `reserve apply-note --note CLAIM --reserve R` of a claim of a called reserve: anyone pays a claim of a called reserve its share, once no row of the
/// reserve has a unit (`KpfResCallPayBilateral`).
fn call_pay(a: &Args) -> R<()> {
    let net = net_of(a, &["note", "reserve", "script", "end"])?;
    let mut node = connect(a)?;
    let (g, r, seed) = reserve_at(a.need("reserve")?, &mut node, net)?;
    let (gn, n, _, _) = note_at(a.need("note")?, &mut node, net)?;
    let s = bc::script_in(a, &g.lib, "KpfResCallPayBilateral", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let pay = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    // (--end: the claim's key takes its part now, however small, with the claim's own coins, and writes off the rest.)
    if a.has("end") {
        if !keys.has(&n.key) {
            return Err("REFUSED: a claim is ended by its key's signature (--funder, or --key)".into());
        }
        let (b, sp) = eb::call_end_claim_behind(&g.lib, &g.live(r), &gn.live(n), &s, pay).map_err(|x| format!("REFUSED: {x}"))?;
        println!("the claim is ended by its key: paid {} KAS now and its own {} KAS; {} KAS of it written off (what the reserve owes is that much less)", fmt_kas(sp.paid as i128), fmt_kas(gn.f.amount as i128), fmt_kas((n.asked - n.side - sp.paid) as i128));
        let sg = b.sign(&keys).map_err(e)?;
        return done(a, "reserve apply-note --end (KpfResCallPayBilateral)", &sg, net, &mut node, &g.lib, &[Made::Reserve(0, sp.reserve, seed)], &[Made2::Script(1, "KpfResCallPayBilateral")]).map(|_| ());
    }
    let (b, sp) = eb::call_pay_behind(&g.lib, &g.live(r), &gn.live(n), &s, pay).map_err(|x| format!("REFUSED: {x}"))?;
    println!("the claim is paid {} KAS, its share{}; {}", fmt_kas(sp.paid as i128), if n.payee == NONE { " at its key" } else { ", into the payee's reserve by a note of coins" }, if sp.again.is_some() { "it stands with what it was paid, and is paid more as more comes into the reserve" } else { "it is whole" });
    let sg = b.sign(&keys).map_err(e)?;
    let at = |h: &[u8; 32]| sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&g.lib, h));
    let mut made = vec![Made::Reserve(0, sp.reserve, seed)];
    if let Some((cn, _)) = sp.coins {
        made.push(Made::Note(at(&cn.hash()).ok_or("the note of coins")?, cn, vec![], vec![]));
    }
    if let Some(again) = sp.again {
        made.push(Made::Note(at(&again.hash()).ok_or("the claim again")?, again, vec![], vec![]));
    }
    done(a, "reserve apply-note (KpfResCallPayBilateral)", &sg, net, &mut node, &g.lib, &made, &[Made2::Script(1, "KpfResCallPayBilateral")]).map(|_| ())
}

/// `reserve call-end --reserve R --call C`: anyone ends the call of a reserve no row of which has a unit and whose
/// claims are all paid (the built `KpfResCallPay.end`).
fn call_end(a: &Args) -> R<()> {
    let net = net_of(a, &["reserve", "call", "script"])?;
    let mut node = connect(a)?;
    let (g, r, seed) = reserve_at(a.need("reserve")?, &mut node, net)?;
    let (gc, c) = called_file(a.need("call")?, &mut node, net)?;
    let s = bc::script_in(a, &g.lib, "KpfResCallPay", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, next) = kpf_protocol::thin_build::end_call(&g.lib, &g.live(r), &gc.live(c), &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|x| format!("REFUSED: {x}"))?;
    println!("the call of reserve {} ended: it is not called, and owes nothing", &to_hex(&r.sid)[..16]);
    let sg = b.sign(&keys).map_err(e)?;
    done(a, "reserve call-end (KpfResCallPay)", &sg, net, &mut node, &g.lib, &[Made::Reserve(0, next, seed)], &[Made2::Script(1, "KpfResCallPay")]).map(|_| ())
}

/// `reserve withdraw --reserve R --forgo`: the owner writes off what claims owe its reserve (`KpfResWithdrawBilateral.forgo`).
fn forgo(a: &Args) -> R<()> {
    let net = net_of(a, &["reserve", "forgo", "script"])?;
    let mut node = connect(a)?;
    let (g, r, seed) = reserve_at(a.need("reserve")?, &mut node, net)?;
    let s = bc::script_in(a, &g.lib, "KpfResWithdrawBilateral", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if !keys.has(&r.owner) {
        return Err("REFUSED: the reserve's owner writes off what it is owed (--funder, or --key)".into());
    }
    println!("written off: {} KAS that claims owe reserve {}; a share paid later still comes in", fmt_kas(owed_to(&r) as i128), &to_hex(&r.sid)[..16]);
    let (b, next) = eb::forgo_behind(&g.lib, &g.live(r), &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    done(a, "reserve withdraw --forgo (KpfResWithdrawBilateral)", &sg, net, &mut node, &g.lib, &[Made::Reserve(0, next, seed)], &[Made2::Script(1, "KpfResWithdrawBilateral")]).map(|_| ())
}
