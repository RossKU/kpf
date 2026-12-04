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
use kpf_protocol::bilateral::{stater_of, BilateralObj, BilateralTerms, Outs, PosWithdraw, Pointed, Statement, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE};
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::cross::{XLeg, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::error::{from_hex, hex32, to_hex};
use kpf_protocol::network::Network;
use kpf_protocol::oracle_build::{OLive, OSigned};
use kpf_protocol::posobj::PosObj;
use kpf_protocol::reserve::Reserve;
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin_artifacts as pinned;
use kpf_protocol::thin_build::Payer;
use serde_json::{json, Value};

use crate::args::{fmt_kas, fmt_units, parse_amount, Args};
use crate::bilateral_cmds::{self as bc, Made2};
use crate::cmds::{connect, e, int_or, price, with_node_facts, R};
use crate::files::{read_json, write_json, ObjFile};
use crate::ocmds::{finish_signed, funding, only, out_dir, rate};
use crate::tcmds::{file_of, N};

pub const HELP: &str = "
A reserve on either side, the first piece (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9): THE SHAPE'S ENTRY AND END,
UNCALLED, WITH PART PAYMENTS TO A KEY. Each side of a position keeps its margin in it, or behind a reserve of its own.
  reserve open --form bilateral --market M --held KAS --lib GENESIS-tx.json --anchor F --registry R   a reserve in a
                   bilateral registry (KpfResOpenBilateral); its max delay is the market's and its bond rate
                   --bond-bps (1,000 by default); its dispute period is nothing
  order place --reserve MY-RESERVE.json --direction long|short --market M --units U --price P [--positions N]
                   [--coins-only] ...   my side behind that reserve of mine (its owner signs), whatever the other side
                   chose; it brings no margin and 1 KAS a position (--positions, 1 by default); --coins-only faces only a
                   side in the position. `buy`/`sell --reserve MY-RESERVE.json` place the same, and match nothing
  order place --takes-behind --margin KAS ...   my side in the position, taking a side behind (an order of tag 32);
                   without --takes-behind an order is of tag 26: coins only, never facing a side behind
  order match --long F --short G [--reserve R]... [--take T]... [--units U] [--price P]   two orders of tag 32, a
                   copy of KpfResTakeLeg (--take) and the reserve's file (--reserve) for each side behind
  position close|liquidate --position P --side a|b --price X --t0 T   a statement on a position with a side behind
  statement apply|dispute|answer --statement S   its application, its dispute, the answer of its point 0
  reserve apply-note --note N --reserve R   the note an end wrote, applied to its reserve
  reserve withdraw --reserve R [--amount KAS]   its owner takes what it holds while it backs no leg and owes nothing;
                   a reserve of this form takes no statement: nobody calls it, nobody states a withdrawal of it
  Not built, refused: a call on such a reserve, a deposit at the command line, a hand-over, an offer, a merge, a
  net, a holding fee, a withdrawal from the position, an addition, a mark, a close by both, a refund of such an order.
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
        "order place" if a.has("reserve") || a.has("takes-behind") => place(a, None),
        "buy" | "sell" if k("reserve").as_deref() == Some("reserve") => place(a, Some(cmd == "buy")),
        "order match" if k("long").is_some() || k("short").is_some() => match_cmd(a),
        "order cancel" if k("order").is_some() => cancel(a),
        "order refund" if k("order").is_some() => Err(not_built("a refund of an order of tag 32 at the command line (KpfOrderCancelBehind serves it; its owner cancels it)")),
        "position close" if k("position").is_some() && a.has("both") => Err(not_built("a close by both of a position with a side behind")),
        "position close" if k("position").is_some() => state(a, KIND_POSITION_CLOSE),
        "position liquidate" if k("position").is_some() => state(a, KIND_POSITION_LIQUIDATE),
        "position deposit" | "position withdraw" | "position hand-over" | "position merge" | "leg net" | "offer place" if k("position").is_some() => Err(not_built(&format!("`{cmd}` of a position with a side behind a reserve"))),
        "statement apply" if k("statement").is_some() => apply(a),
        "statement dispute" if k("statement").is_some() => dispute(a),
        "statement answer" if k("statement").is_some() => answer(a),
        "statement lapse" | "statement void" | "statement dismiss" | "statement kill" if k("statement").is_some() => Err(not_built(&format!("`{cmd}` of a statement on a position with a side behind, at the command line (the built scripts serve it)"))),
        "reserve apply-note" if k("note").is_some() => note_apply(a),
        "reserve call" | "reserve call-close" if k("reserve").is_some() => Err(not_built("a call on a reserve of a bilateral registry (it takes no statement: KpfStmtState refuses it)")),
        "reserve withdraw" if k("reserve").is_some() => withdraw(a),
        "reserve deposit" if k("reserve").is_some() => Err(not_built("`reserve deposit` of a reserve of a bilateral registry at the command line")),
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
    v: Value,
}

fn got(path: &str, node: &mut N, net: Network) -> R<Got> {
    let v = read_json(path)?;
    let f = with_node_facts(ObjFile::from_json(&v).map_err(|x| format!("{path}: {x}"))?, node, net)?;
    let lib = hex32(v.get("library").and_then(Value::as_str).ok_or_else(|| format!("{path}: no `library`"))?).map_err(e)?;
    Ok(Got { f, lib, v })
}

impl Got {
    fn hex(&self, k: &str) -> R<Vec<u8>> {
        from_hex(self.v.get(k).and_then(Value::as_str).ok_or_else(|| format!("the file has no `{k}`"))?).map_err(e)
    }
    fn b32(&self, k: &str) -> R<[u8; 32]> {
        hex32(self.v.get(k).and_then(Value::as_str).ok_or_else(|| format!("the file has no `{k}`"))?).map_err(e)
    }
    fn int(&self, k: &str) -> R<i64> {
        self.v.get(k).and_then(Value::as_i64).ok_or_else(|| format!("the file has no `{k}`"))
    }
    fn live<T>(&self, s: T) -> OLive<T> {
        OLive { s, value: self.f.amount, id: Some(self.f.covenant_id), op: self.f.op, daa: self.f.daa.unwrap_or(0) }
    }
    /// The state the file says is the one its script carries.
    fn held_to(&self, h: &[u8; 32], path: &str) -> R<()> {
        if pinned::kit().read(&self.f.redeem) != Some((self.lib, *h)) {
            return Err(format!("{path}: the state in the file is not the one its script carries"));
        }
        Ok(())
    }
}

fn reserve_at(path: &str, node: &mut N, net: Network) -> R<(Got, Reserve, [u8; 32])> {
    let g = got(path, node, net)?;
    if g.v.get("either").and_then(Value::as_str) != Some("reserve") {
        return Err(format!("{path} is not the file of a reserve of a bilateral registry"));
    }
    let PosObj::Reserve(r) = PosObj::decode(&g.hex("reserve")?).map_err(e)? else { return Err(format!("{path}: not a reserve")) };
    g.held_to(&r.hash(), path)?;
    let seed = g.b32("seed")?;
    Ok((g, r, seed))
}

fn order_at(path: &str, node: &mut N, net: Network) -> R<(Got, EitherOrder, BilateralTerms)> {
    let g = got(path, node, net)?;
    if g.v.get("either").and_then(Value::as_str) != Some("order") {
        return Err(format!("{path} is not the file of an order of tag 32"));
    }
    let o = EitherOrder::from_parts(g.b32("tpl")?, g.b32("owner")?, g.b32("sid")?, &g.hex("numbers")?).map_err(e)?;
    let t = BilateralTerms::from_bytes(&g.hex("template")?).map_err(e)?;
    if t.hash() != o.tpl {
        return Err(format!("{path}: the terms are not the order's"));
    }
    g.held_to(&o.hash(), path)?;
    Ok((g, o, t))
}

fn position_at(path: &str, node: &mut N, net: Network) -> R<(Got, Either)> {
    let g = got(path, node, net)?;
    if g.v.get("either").and_then(Value::as_str) != Some("position") {
        return Err(format!("{path} is not the file of a position with a side behind"));
    }
    let p = Either::from_file_bytes(&g.hex("position")?).map_err(e)?;
    g.held_to(&p.hash(), path)?;
    Ok((g, p))
}

fn statement_json(st: &Statement) -> Value {
    json!({ "position": to_hex(&st.position), "dispute_period": st.dispute_period, "max_delay": st.max_delay, "kind": st.kind, "t0": st.t0, "arg": to_hex(&st.arg), "outs": to_hex(&st.outs.bytes()), "bond": st.bond, "stater": to_hex(&st.stater_key), "held": st.held })
}

fn note_json(n: &EitherNote) -> Value {
    json!({ "sid": to_hex(&n.sid), "root": to_hex(&n.root), "side": n.side, "payee": to_hex(&n.payee), "key": to_hex(&n.key), "asked": n.asked })
}

fn note_of(v: &Value) -> R<EitherNote> {
    let s = |k: &str| -> R<[u8; 32]> { hex32(v.get(k).and_then(Value::as_str).ok_or_else(|| format!("the note has no `{k}`"))?).map_err(e) };
    let i = |k: &str| v.get(k).and_then(Value::as_i64).ok_or_else(|| format!("the note has no `{k}`"));
    Ok(EitherNote { sid: s("sid")?, root: s("root")?, side: i("side")?, payee: s("payee")?, key: s("key")?, asked: i("asked")? })
}

fn statement_of(v: &Value) -> R<Statement> {
    let s = |k: &str| v.get(k).and_then(Value::as_str).ok_or_else(|| format!("the statement has no `{k}`"));
    let i = |k: &str| v.get(k).and_then(Value::as_i64).ok_or_else(|| format!("the statement has no `{k}`"));
    let outs = Outs::read(&from_hex(s("outs")?).map_err(e)?).ok_or("the statement's outputs")?;
    Ok(Statement { position: hex32(s("position")?).map_err(e)?, dispute_period: i("dispute_period")?, max_delay: i("max_delay")?, kind: i("kind")?, t0: i("t0")?, arg: hex32(s("arg")?).map_err(e)?, outs, bond: i("bond")?, stater_key: hex32(s("stater")?).map_err(e)?, held: i("held")? })
}

/// The statement (or its dispute) of the file at `path`: what it says, the position as it binds it, and the dispute.
fn statement_at(path: &str, node: &mut N, net: Network) -> R<(Got, Statement, PosWithdraw, Either, Option<Pointed>, EitherNote)> {
    let g = got(path, node, net)?;
    let kind = g.v.get("either").and_then(Value::as_str).unwrap_or("");
    if kind != "statement" && kind != "pointed" {
        return Err(format!("{path} is not the file of a statement on a position with a side behind"));
    }
    let st = statement_of(g.v.get("statement").ok_or("no `statement`")?)?;
    let tk = PosWithdraw::read(&g.hex("said")?).ok_or("the statement's said")?;
    let on = Either::from_file_bytes(&g.hex("on")?).map_err(e)?;
    if on.hash() != st.position || tk.arg() != st.arg {
        return Err(format!("{path}: the position or what is said is not the statement's"));
    }
    let q = if kind == "pointed" { Some(Pointed { st, disputer: g.b32("disputer")?, point: g.int("point")? }) } else { None };
    g.held_to(&q.as_ref().map(|q| q.hash()).unwrap_or_else(|| st.hash()), path)?;
    let n = note_of(g.v.get("note").ok_or("no `note`")?)?;
    if st.outs.list().first().map(|o| o.to) != Some(n.hash()) {
        return Err(format!("{path}: the note is not the statement's first entry"));
    }
    Ok((g, st, tk, on, q, n))
}

fn note_at(path: &str, node: &mut N, net: Network) -> R<(Got, EitherNote, Option<XLeg>)> {
    let g = got(path, node, net)?;
    if g.v.get("either").and_then(Value::as_str) != Some("note") {
        return Err(format!("{path} is not the file of a note of this form"));
    }
    let n = EitherNote { sid: g.b32("sid")?, root: g.b32("root")?, side: g.int("side")?, payee: g.b32("payee")?, key: g.b32("key")?, asked: g.int("asked")? };
    let leg = g.hex("leg")?;
    let leg = if leg.is_empty() { None } else { Some(leg_of(&leg)?) };
    g.held_to(&n.hash(), path)?;
    Ok((g, n, leg))
}

fn leg_of(b: &[u8]) -> R<XLeg> {
    if b.len() != 111 {
        return Err("a leg is 111 bytes".into());
    }
    let v = |at: usize| kpf_protocol::state::int8(&b[at..at + 8]);
    let k = |at: usize| -> [u8; 32] { b[at..at + 32].try_into().expect("32") };
    Ok(XLeg { market: k(1), committee: k(34), scale: v(67), price_max: v(76), size: v(85), dir: v(94), entry: v(103) })
}

/// What a transaction made of this form, written as a file.
enum Made {
    Reserve(usize, Reserve, [u8; 32]),
    Order(usize, EitherOrder, BilateralTerms),
    Position(usize, Either),
    Statement(usize, Statement, Vec<u8>, Either, EitherNote),
    Pointed(usize, Pointed, Vec<u8>, Either, EitherNote),
    Note(usize, EitherNote, Option<XLeg>),
}

fn write_made(tx: &Transaction, made: &[Made], lib: &[u8; 32], net: Network, dir: &Path) -> R<Vec<String>> {
    let tag: String = tx.id().to_string().chars().take(8).collect();
    let mut paths = vec![];
    for m in made {
        let (i, h, kind, fields) = match m {
            Made::Reserve(i, r, seed) => (*i, r.hash(), "reserve", json!({ "reserve": to_hex(&PosObj::Reserve(*r).encode()), "seed": to_hex(seed), "sid": to_hex(&r.sid), "owner": to_hex(&r.owner), "held": r.held })),
            Made::Order(i, o, t) => (*i, o.hash(), "order", json!({ "tpl": to_hex(&o.tpl), "owner": to_hex(&o.owner), "sid": to_hex(&o.sid), "numbers": to_hex(&o.numbers()), "template": to_hex(&t.bytes()), "state": format!("{o:?}") })),
            Made::Position(i, p) => (*i, p.hash(), "position", json!({ "position": to_hex(&p.file_bytes()), "sid_a": to_hex(&p.sid_a), "sid_b": to_hex(&p.sid_b) })),
            Made::Statement(i, st, said, on, n) => (*i, st.hash(), "statement", json!({ "statement": statement_json(st), "said": to_hex(said), "on": to_hex(&on.file_bytes()), "note": note_json(n) })),
            Made::Pointed(i, q, said, on, n) => (*i, q.hash(), "pointed", json!({ "statement": statement_json(&q.st), "said": to_hex(said), "on": to_hex(&on.file_bytes()), "disputer": to_hex(&q.disputer), "point": q.point, "note": note_json(n) })),
            Made::Note(i, n, leg) => (*i, n.hash(), "note", json!({ "sid": to_hex(&n.sid), "root": to_hex(&n.root), "side": n.side, "payee": to_hex(&n.payee), "key": to_hex(&n.key), "asked": n.asked, "leg": leg.map(|l| to_hex(&kpf_protocol::thin::leg_bytes(&l))).unwrap_or_default() })),
        };
        let mut v = file_of(tx.id(), None, tx, i, pinned::kit().object(lib, &h), net);
        v["either"] = Value::from(kind);
        v["kind"] = Value::from(format!("either {kind}"));
        v["library"] = Value::from(to_hex(lib));
        for (k, x) in fields.as_object().expect("an object") {
            v[k] = x.clone();
        }
        let p = dir.join(format!("{tag}-out{i}-either-{kind}.json"));
        write_json(&p, &v)?;
        println!("written: {}", p.display());
        paths.push(p.display().to_string());
    }
    Ok(paths)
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
        v.push("  what you are paid: where you win against a side in the position, its margin pays your gain into your reserve as far as it goes, and your reserve bears the rest; against a side behind, the other reserve pays your gain into yours where it holds it all, and where it holds less what it holds goes into yours and the rest is a claim to your key (a stand-in)".into());
        v.push("  you are never liquidated in the position; your line is your reserve's requirement; you close by your own key at any time".into());
    } else {
        v.push("  what backs your gain: the other side's reserve, as far as it holds when its note is applied on that reserve's one output, first come; the rest is a claim to your key, paid as far as the reserve holds later. Your counter margin is met by that reserve's gate at the entry, not by coins".into());
        v.push("  your measure: your margin and your whole gain; you are not liquidated while you win, and you close by your own key at any time, for the liquidation fee into the other side's reserve below your maintenance and the tolerance more. No margin is added to this position in the first piece".into());
    }
    v.push("  unsafe as built (section 5): a lie nobody disputes within the dispute period takes all a reserve holds; a reserve's owner can pay itself from its reserve's gains; a call on such a reserve shares nothing (first come). Nothing of worth".into());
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
fn place(a: &Args, buy: Option<bool>) -> R<()> {
    let net = net_of(a, &["market", "direction", "units", "price", "margin", "tip", "counter-margin-bps", "margin-cap-bps", "min-fill", "expiry", "positions", "coins-only", "takes-behind", "reserve", "anchor", "registry", "registry-unchecked", "lib", "lib-unchecked", "script", "dispute-period", "bond-bps", "fee-bps", "market-only", "apart"])?;
    if a.has("fee-bps") || a.has("market-only") || a.has("apart") {
        return Err(not_built("a holding fee, a mark or a key apart on an order of tag 32"));
    }
    let mut node = connect(a)?;
    let (t, market, committee, scale, price_max) = crate::ccmds::market_parts(a.need("market")?)?;
    let tpl = BilateralTerms { t, market, committee, scale, price_max, dispute_period: int_or(a, "dispute-period", 600)?, bond_bps: int_or(a, "bond-bps", 1_000)? };
    tpl.tool_check().map_err(e)?;
    let way = match (buy, a.get("direction")) {
        (Some(true), _) | (None, Some("long")) => LONG,
        (Some(false), _) | (None, Some("short")) => SHORT,
        (None, w) => return Err(format!("--direction is long or short, not `{}`", w.unwrap_or(""))),
    };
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
    let o = EitherOrder { tpl: tpl.hash(), owner: fk, sid: reserve.as_ref().map(|r| r.1.sid).unwrap_or(NONE), direction: way + if takes { TAKES_BEHIND } else { 0 }, left, price: price(a, "price")?, margin, tip, counter_margin: int_or(a, "counter-margin-bps", 0)?, margin_cap: int_or(a, "margin-cap-bps", 0)?, min_fill, expiry: int_or(a, "expiry", 0)? };
    o.check().map_err(e)?;
    if behind {
        println!("your side behind reserve {}: it brings {} KAS, one least of 1 KAS for each position it enters, and no margin", &to_hex(&o.sid)[..16], fmt_kas(margin as i128));
    }
    let lib = match &reserve {
        Some((g, _, _)) => g.lib,
        None => bc::lib_of(a)?,
    };
    let anchor = bc::anchor_bilateral_of(a, &lib, &mut node, net)?;
    let s = bc::script_in(a, &lib, "KpfOrderPlaceBehind", &mut node, net)?;
    let b = eb::place_behind(&lib, &anchor, &s, &o, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    done(a, "order place (KpfOrderPlaceBehind)", &sg, net, &mut node, &lib, &[Made::Order(0, o, tpl)], &[Made2::Script(1, "KpfOrderPlaceBehind"), Made2::Obj(2, BilateralObj::Anchor, None)])?;
    if buy.is_some() {
        println!("NOTE: in the first piece `{}` with your reserve places this order and matches nothing: `order match` matches it with an order of tag 32", if buy == Some(true) { "buy" } else { "sell" });
    }
    Ok(())
}

/// The max delay, a dispute period of nothing and the bond rate, as a reserve of this form's id is of them (27 bytes).
fn tpl_periods(t: &BilateralTerms) -> Vec<u8> {
    [t.t.late_daa, 0, t.bond_bps].iter().flat_map(|v| [&[0x08u8][..], &kpf_protocol::state::sm8(*v)].concat()).collect()
}

/// `reserve withdraw` of a reserve of this form: its owner takes `--amount` (all it holds by default) while it backs no
/// leg and owes nothing (`KpfResWithdrawBilateral`).
fn withdraw(a: &Args) -> R<()> {
    let net = net_of(a, &["reserve", "amount", "script"])?;
    let mut node = connect(a)?;
    let (g, r, seed) = reserve_at(a.need("reserve")?, &mut node, net)?;
    let amount = if a.has("amount") { price(a, "amount")? } else { r.held };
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
    let net = net_of(a, &["long", "short", "reserve", "take", "units", "price", "script"])?;
    let mut node = connect(a)?;
    let (gl, long, tl) = order_at(a.need("long")?, &mut node, net)?;
    let (gs, short, ts) = order_at(a.need("short")?, &mut node, net)?;
    if tl != ts {
        return Err("REFUSED: the two orders are of other terms".into());
    }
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
        takes.push(bc::script_in(&b, &lib, "KpfResTakeLeg", &mut node, net)?);
    }
    let need = long.behind() as usize + short.behind() as usize;
    if takes.len() < need {
        return Err(format!("a side behind is taken by a copy of KpfResTakeLeg: give --take FILE for each ({need})"));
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
    let ms = bc::script_in(a, &lib, "KpfOrderMatchBehind", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, mb) = eb::match_behind(&lib, &tl, &gl.live(long), &gs.live(short), ba.as_ref(), bb.as_ref(), &ms, n, x, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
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
            made.push(Made::Order(at(&o.hash()).ok_or("a rest's output")?, *o, tl));
        }
    }
    let mut scripts = vec![Made2::Script(2, "KpfOrderMatchBehind")];
    for i in [4usize, 6] {
        if i < sg.tx.inputs.len() && sg.input_labels[i] == "KpfResTakeLeg" {
            scripts.push(Made2::Script(i, "KpfResTakeLeg"));
        }
    }
    done(a, "order match (KpfOrderMatchBehind, KpfResTakeLeg)", &sg, net, &mut node, &lib, &made, &scripts).map(|_| ())
}

fn side_of(a: &Args) -> R<i64> {
    match a.need("side")? {
        "a" => Ok(SIDE_A),
        "b" => Ok(SIDE_B),
        s => Err(format!("--side is a or b, not `{s}`")),
    }
}

fn state(a: &Args, kind: i64) -> R<()> {
    let net = net_of(a, &["position", "side", "price", "t0", "script"])?;
    let mut node = connect(a)?;
    let (g, p) = position_at(a.need("position")?, &mut node, net)?;
    let side = side_of(a)?;
    let t0 = int_or(a, "t0", 0)?;
    let x = price(a, "price")?;
    let s = bc::script_in(a, &g.lib, "KpfBiStateBehind", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let stater = p.x.key_of(stater_of(kind, side)).ok_or("the side")?;
    if !keys.has(&stater) {
        return Err(format!("REFUSED: a {} is stated by side {}'s key: no such key was given (--key)", if kind == KIND_POSITION_CLOSE { "close" } else { "liquidation" }, if stater_of(kind, side) == SIDE_A { "A" } else { "B" }));
    }
    let pos = g.live(p.clone());
    let (b, st, tk, en) = eb::end_behind(&g.lib, &pos, &s, kind, side, x, t0, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the end at {} KAS: the note of side {}'s reserve asks {} KAS{} and holds {} KAS; {}; the fee {} KAS", fmt_kas(x as i128), if en.note.side == SIDE_A { "A" } else { "B" }, fmt_kas(en.note.asked as i128), if en.note.payee == NONE { " for the side in the position's key".to_string() } else { " into the other side's reserve".to_string() }, fmt_kas(en.note_value as i128), en.due.map(|d| format!("the side in the position is paid {} KAS", fmt_kas(d.1 as i128))).unwrap_or("nothing to a key".into()), fmt_kas(en.fee as i128));
    let sg = b.sign(&keys).map_err(e)?;
    let on = p.bound(kind, side, t0);
    done(a, "statement (KpfBiStateBehind)", &sg, net, &mut node, &g.lib, &[Made::Statement(0, st, tk.said(), on, en.note)], &[Made2::Script(1, "KpfBiStateBehind")]).map(|_| ())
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
    // (The end's note is the first entry: its leg is the position's one leg.)
    let o0 = st.outs.list()[0];
    println!("applied: the note of side {}'s reserve, holding {} KAS; apply it to its reserve with `reserve apply-note`", if note.side == SIDE_A { "A" } else { "B" }, fmt_kas(o0.value as i128));
    done(a, "statement apply (KpfStmtApply)", &sg, net, &mut node, &g.lib, &[Made::Note(0, note, Some(on.x.legs[0]))], &[Made2::Script(1, "KpfStmtApply")]).map(|_| ())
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
    let s = bc::script_in(a, &g.lib, "KpfBiAnswerCloseBehind", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let right = on.end_right(st.kind, &tk, &st.stater_key, &st.outs, st.held);
    println!("the point 0 is {}", if right { "RIGHT: the statement stands again" } else { "WRONG: the position again, the disputer's bond back" });
    let (b, _) = eb::answer_close_behind(&g.lib, &g.live(q), &on, &tk, &s, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }, None).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    let made = if right { vec![Made::Statement(0, st.again(), tk.said(), on, note)] } else { vec![Made::Position(0, on)] };
    done(a, "statement answer (KpfBiAnswerCloseBehind)", &sg, net, &mut node, &g.lib, &made, &[Made2::Script(1, "KpfBiAnswerCloseBehind")]).map(|_| ())
}

fn note_apply(a: &Args) -> R<()> {
    let net = net_of(a, &["note", "reserve", "script"])?;
    let mut node = connect(a)?;
    let (gn, n, leg) = note_at(a.need("note")?, &mut node, net)?;
    let (gr, r, seed) = reserve_at(a.need("reserve")?, &mut node, net)?;
    if r.sid != n.sid {
        return Err("REFUSED: the note is of another reserve".into());
    }
    let s = bc::script_in(a, &gr.lib, "KpfResApplyLeftBilateral", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, ap) = eb::apply_behind(&gr.lib, &gr.live(r), &gn.live(n), leg.as_ref(), &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("applied{}: the reserve pays {} KAS{} and takes in {} KAS{}{}", if r.called != 0 { " to a called reserve (it shares nothing in the first piece)" } else { "" }, fmt_kas(ap.paid as i128), if n.payee == NONE { " to the note's key" } else { " into the payee's reserve, by its note with the leg" }, fmt_kas(ap.came as i128), ap.claim.map(|(c, _)| format!("; the rest, {} KAS, is a claim to the key (a stand-in for a claim owed to a reserve)", fmt_kas(c.asked as i128))).unwrap_or_default(), if ap.reserve.rows.iter().all(|x| x.gross == 0) { "; its rows are empty" } else { "" });
    let sg = b.sign(&keys).map_err(e)?;
    let mut made = vec![Made::Reserve(0, ap.reserve, seed)];
    let at = |h: &[u8; 32]| sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&gr.lib, h));
    if let Some((pn, _)) = ap.payee_note {
        made.push(Made::Note(at(&pn.hash()).ok_or("the payee's note")?, pn, leg));
    }
    if let Some((c, _)) = ap.claim {
        made.push(Made::Note(at(&c.hash()).ok_or("the claim")?, c, None));
    }
    done(a, "reserve apply-note (KpfResApplyLeftBilateral)", &sg, net, &mut node, &gr.lib, &made, &[Made2::Script(1, "KpfResApplyLeftBilateral")]).map(|_| ())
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
            println!("a reserve of a bilateral registry {}: owner {}, holds {} KAS, owes {} KAS (claims of this form), legs entered at {} sompi, {}", &to_hex(&r.sid)[..16], &to_hex(&r.owner)[..16], fmt_kas(r.held as i128), fmt_kas(r.owed as i128), r.basis, if r.called != 0 { "CALLED (a call on such a reserve is not built: it shares nothing)" } else { "not called" });
            for (i, row) in r.rows.iter().take(4).enumerate().filter(|(_, x)| x.gross != 0) {
                println!("  row {i}: net {} units, gross {} units", row.net, row.gross);
            }
        }
        "order" => {
            let (_, o, t) = order_at(path, &mut node, net)?;
            println!("an order of tag 32: {} {} units at {} KAS; its side {}; {}", if o.side_way() == LONG { "long" } else { "short" }, fmt_units(o.left as i128, t.scale as i128), fmt_kas(o.price as i128), if o.behind() { format!("behind reserve {}", &to_hex(&o.sid)[..16]) } else { format!("in the position with {} KAS", fmt_kas(o.margin as i128)) }, if o.takes_behind() { "it takes a side behind" } else { "it faces a side in the position only" });
        }
        "position" => {
            let (_, p) = position_at(path, &mut node, net)?;
            for (s, w) in [(SIDE_A, "A"), (SIDE_B, "B")] {
                println!("side {w}: {}", if p.behind(s) { format!("behind reserve {} (its maintenance is that reserve's requirement; never liquidated in the position)", &to_hex(&p.sid_of(s))[..16]) } else { format!("in the position, margin {} KAS (measured with its whole gain)", fmt_kas(p.margin_of(s) as i128)) });
            }
            let l = &p.x.legs[0];
            println!("one leg: A long {} units at {} KAS; the position holds {} KAS", l.size, fmt_kas(l.entry as i128), fmt_kas(p.pot() as i128));
        }
        "note" => {
            let (_, n, _) = note_at(path, &mut node, net)?;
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
            Ok((g, o, t)) => rows.push(crate::entrance::BookRow {
                ask: o.side_way() == SHORT,
                unit: o.price as i128,
                units: o.left,
                reserve: o.behind().then(|| format!("behind {}", &to_hex(&o.sid)[..8])),
                fee: None,
                what: format!("an order of tag 32 (scale {}): its side {}; the other side {}", t.scale, if o.behind() { "behind a reserve" } else { "in the position" }, if o.takes_behind() { "in the position or behind a reserve" } else { "in the position only" }),
                landed: g.f.daa,
            }),
            Err(x) => aside.push(format!("{p}: {x}")),
        }
    }
    Ok(())
}
