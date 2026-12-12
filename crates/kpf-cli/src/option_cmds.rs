//! The command line of options on the form of both margins, step O1 (docs/DESIGN-OPTIONS.md, "As built, O1"): an order of
//! a series' book (`order place --series`), two of them matched into an option position (`order match --series`, or
//! `buy`/`sell --series` placing one and matching it with the best order of the other way that crosses), the book of a
//! series (`book --series`), the position shown (`show`), its statements (`position withdraw` with `--line`, a part with
//! `--units`; `position close` and `position liquidate` with `--day-note`, a step where one restores), their disputes,
//! answers (a price at or after the day by `--day-note`), application and void. As every command of the live forms:
//! offline unless `--node`, nothing sent without `--submit`, every transaction verified in the script engine first, on
//! testnet-10 alone.
//!
//! The file of an option object is an object's file with its state under `option` (`OptionObj::encode`), its kind and its
//! library; an order of a series' book is a bilateral order's file with its series' 228 bytes under `series`.

use kpf_protocol::bilateral::{BilateralObj, BilateralOrder, BilateralRest};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::committee::DayNote;
use kpf_protocol::cross::{SIDE_A, SIDE_B};
use kpf_protocol::error::{from_hex, hex32, to_hex};
use kpf_protocol::network::{p2pk_address, Network};
use kpf_protocol::option_build as ob;
use kpf_protocol::option_stmt::{self as os, OptionObj, KIND_CLOSE, KIND_LIQUIDATE, KIND_WITHDRAW};
use kpf_protocol::options::{OptionBilateral, Series, HOLDER_CAP_BPS};
use kpf_protocol::oracle_build::{OLive, OSigned};
use kpf_protocol::thin::PosWithdraw;
use kpf_protocol::thin_artifacts as pinned;
use kpf_protocol::thin_build::Payer;
use serde_json::Value;

use crate::args::{fmt_kas, parse_amount, Args};
use crate::bilateral_cmds::{anchor_bilateral_of, copies_spent, fresh_seed, lib_of, load, live, script_in};
use crate::cmds::{connect, e, int_or, price, with_node_facts, R};
use crate::fees::{sign_bound, Bound};
use crate::files::{read_json, write_json, ObjFile};
use crate::ocmds::{finish_signed, funding, now, only, out_dir, rate};
use crate::tcmds::{file_of, side_of, N};

pub const HELP: &str = "
Options (docs/DESIGN-OPTIONS.md, step O1: European options settled in KAS at the committee's price of their day; a
series a book of its own; a position of both margins with one option leg, its risk number R computed by a companion)
  order place      --series S.json --market M.json --direction long|short --units N --price KAS --margin KAS
                   --expiry DAA [--margin-cap-bps 1500] [--counter-margin-bps N] [--anchor FILE | --lib GENESIS-tx.json
                   --registry REGISTRY-tx.json]   an order of the series' book: long the holder (its premium out of its
                   margin at the match), short the writer; its expiry before the series' day less a statement's life; no fee
  order match      --series S.json --long FILE --short FILE [--units N]   two orders of the series matched: the
                   premium moves to the writer's margin at once; an option position of 183 bytes, its fixed part marked
  buy | sell       --series S.json --market M.json --dir DIR --units N --price KAS --margin KAS --expiry DAA
                   [--anchor FILE] [--match-script FILE]   an order placed and matched with the best order of the other
                   way in DIR that crosses it
  book             --series S.json --dir DIR   the orders of the series' book in DIR, best first
  position withdraw --position P.json --side a|b [--amount KAS] [--units U] --price KAS --t0 DAA
                   [--line worthless|exercised]   a withdrawal of an option position: every leg entered again at its
                   price, the gain moved; the floor the greatest of R, W and the ask; the holder's own writes its line;
                   --units a part (of an option, from its day)
  position close   --position P.json --side a|b (--price KAS | --day-note N.json) --t0 DAA   the side's close, at or
                   after the option's day (before it the side sells its side, or both sign a close)
  position liquidate --position P.json --side a|b (--price KAS | --day-note N.json) --t0 DAA   by the other side's
                   key: the least step that restores the side, else the whole
  statement answer --statement FILE [--day-note N.json] [--risk-script FILE]   of an option statement: a row, a price
                   at or after the day by the day note, or the end beside the companion (its copy --risk-script); `statement dispute`, `statement apply` and
                   `statement void` take an option statement's file as any; `show --object FILE` shows an option object
  executor run     --dir DIR --keys KEY ...   the loop keeps the option files of DIR: a statement judged (its end by R,
                   its rows by the day's rules, an ended price at a day note of DIR), disputed, answered, applied or
                   voided; with --jobs liquidate the other side liquidated by R before the day (a step where one
                   restores); with keep and the side's --key, the position closed at its day at a day note's price.
                   With --node URL and --committee R.json or --epoch-table T.json, a day note DIR lacks of a day that
                   has come is found on chain (the notes the day table's attests wrote, each held to its script) and
                   its file written to DIR, and a note's file given to DIR before its transaction landed is read once
                   the node shows the note standing; the loop writes no note
";

const ON_POSITION: [&str; 9] = ["position close", "position liquidate", "position deposit", "position withdraw", "position mark", "position hand-over", "position merge", "position exit", "leg net"];
const ON_STATEMENT: [&str; 7] = ["statement apply", "statement dispute", "statement answer", "statement lapse", "statement void", "statement dismiss", "statement kill"];

fn is_option_file(a: &Args, flag: &str) -> bool {
    a.get(flag).and_then(|p| read_json(p).ok()).is_some_and(|v| v.get("option").is_some())
}

/// The option family's answer to `cmd`: `None` where it is not one of its own (a series' flag) nor given an option
/// object's file.
pub fn route(cmd: &str, a: &Args) -> Option<R<()>> {
    match cmd {
        "order place" if a.has("series") => return Some(place_cmd(a).map(|_| ())),
        "order match" if a.has("series") => return Some(match_cmd(a)),
        "buy" | "sell" if a.has("series") => return Some(trade_cmd(a, cmd == "buy")),
        "book" if a.has("series") => return Some(book_cmd(a)),
        _ => {}
    }
    if crate::args::FLAG_CHECK.with(|c| c.get()) {
        // (The help's flags of the option lines: `--line` and `--day-note` are the option family's alone.)
        return match cmd {
            "position withdraw" if a.has("line") => Some(withdraw_cmd(a)),
            "position close" if a.has("day-note") => Some(state_cmd(a, KIND_CLOSE)),
            "position liquidate" if a.has("day-note") => Some(state_cmd(a, KIND_LIQUIDATE)),
            "statement answer" if a.has("day-note") => Some(answer_cmd(a)),
            _ => None,
        };
    }
    if cmd == "show" && is_option_file(a, "object") {
        return Some(show_cmd(a));
    }
    if ON_POSITION.contains(&cmd) && is_option_file(a, "position") {
        return Some(match cmd {
            "position withdraw" => withdraw_cmd(a),
            "position close" if a.has("both") => Err("REFUSED: a close by both of an option position is not built at the command line in O1 (`KpfBiCloseBoth` takes it, docs/DESIGN-OPTIONS.md 3.2; the tool's close by both reads a futures position's file)".into()),
            "position close" => state_cmd(a, KIND_CLOSE),
            "position liquidate" => state_cmd(a, KIND_LIQUIDATE),
            _ => Err(format!("REFUSED: `{cmd}` of an option position is not built at the command line in O1 (docs/DESIGN-OPTIONS.md, \"As built, O1\": its addition, hand-over, offer and exit by the built scripts, its merge in O2)")),
        });
    }
    if ON_STATEMENT.contains(&cmd) && is_option_file(a, "statement") {
        return Some(match cmd {
            "statement apply" => apply_cmd(a),
            "statement dispute" => dispute_cmd(a),
            "statement answer" => answer_cmd(a),
            "statement void" => void_cmd(a),
            _ => Err(format!("REFUSED: `{cmd}` of an option statement is not built at the command line (the builders are `bilateral_build`'s, as for any statement)")),
        });
    }
    None
}

fn opts(a: &Args, extra: &[&str]) -> R<Network> {
    only(a, extra)?;
    let said = a.get("network").unwrap_or("testnet-10");
    match Network::parse(said) {
        Ok(Network::Testnet10) => Ok(Network::Testnet10),
        Err(x) if a.has("submit") || a.has("node") => Err(format!("REFUSED: option positions are sent to testnet-10 alone, never to `{said}`: {x}")),
        Err(x) => Err(x.to_string()),
    }
}

fn word(side: i64) -> &'static str {
    if side == SIDE_A {
        "A"
    } else {
        "B"
    }
}

/// An option object of the file at `path`, its library and its file (and the file's text, `v`).
pub(crate) struct OLoaded {
    pub(crate) f: ObjFile,
    pub(crate) lib: [u8; 32],
    pub(crate) obj: OptionObj,
    pub(crate) v: Value,
}

pub(crate) fn oload(path: &str, node: &mut N, net: Network) -> R<OLoaded> {
    let v = read_json(path)?;
    let f = with_node_facts(ObjFile::from_json(&v).map_err(|x| format!("{path}: {x}"))?, node, net)?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).ok_or_else(|| format!("{path}: no `{k}`: not the file of an option object"));
    let obj = OptionObj::decode(&from_hex(text("option")?).map_err(e)?).map_err(|x| format!("{path}: {x}"))?;
    let lib = hex32(text("library")?).map_err(e)?;
    if pinned::kit().read(&f.redeem) != Some((lib, obj.hash())) {
        return Err(format!("{path}: the state in the file is not the one its script carries"));
    }
    Ok(OLoaded { f, lib, obj, v })
}

pub(crate) fn olive<T>(l: &OLoaded, s: T) -> OLive<T> {
    OLive { s, value: l.f.amount, id: (l.f.covenant_id != Default::default()).then_some(l.f.covenant_id), op: l.f.op, daa: l.f.daa.unwrap_or(0) }
}

/// What a transaction made that a later command takes as a file.
pub(crate) enum OMade {
    Obj(usize, OptionObj),
    Order(usize, BilateralOrder, Series),
    Script(usize, &'static str),
}

/// The files of what `tx` made, in `dir`: their paths, in the order of `made`.
pub(crate) fn write_made(tx: &kaspa_consensus_core::tx::Transaction, made: &[OMade], lib: &[u8; 32], net: Network, dir: &std::path::Path) -> R<Vec<String>> {
    let tag: String = tx.id().to_string().chars().take(8).collect();
    let mut paths = vec![];
    for m in made {
        let (i, name, v) = match m {
            OMade::Obj(i, o) => {
                let mut v = file_of(tx.id(), None, tx, *i, pinned::kit().object(lib, &o.hash()), net);
                v["kind"] = Value::from(o.kind());
                v["option"] = Value::from(to_hex(&o.encode()));
                v["library"] = Value::from(to_hex(lib));
                v["state"] = Value::from(format!("{o:?}"));
                v["by"] = Value::from(copies_spent(tx));
                (*i, o.kind().replace(' ', "-"), v)
            }
            OMade::Order(i, o, s) => {
                let ob = BilateralObj::Order(*o);
                let mut v = file_of(tx.id(), None, tx, *i, pinned::kit().object(lib, &ob.hash()), net);
                v["kind"] = Value::from("series order");
                v["bilateral"] = Value::from(to_hex(&ob.encode()));
                v["series"] = Value::from(to_hex(&s.bytes()));
                v["library"] = Value::from(to_hex(lib));
                v["state"] = Value::from(format!("{o:?}"));
                v["by"] = Value::from(copies_spent(tx));
                (*i, "series-order".to_string(), v)
            }
            OMade::Script(i, n) => {
                let mut v = file_of(tx.id(), None, tx, *i, tb::code_of(n).map_err(e)?.to_vec(), net);
                v["kind"] = Value::from("library script");
                v["script"] = Value::from(*n);
                v["library"] = Value::from(to_hex(lib));
                (*i, format!("script-{n}"), v)
            }
        };
        let p = dir.join(format!("{tag}-out{i}-{name}.json"));
        write_json(&p, &v)?;
        println!("written: {}", p.display());
        paths.push(p.display().to_string());
    }
    Ok(paths)
}

/// Verifies, prints and (with `--submit`) sends the signed transaction, then writes the files of what it made.
pub(crate) fn sent(a: &Args, title: &str, sg: &OSigned, net: Network, node: &mut N, lib: &[u8; 32], made: &[OMade]) -> R<Vec<String>> {
    if !kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok() {
        return finish_signed(a, title, sg, net, node, false).map(|_| vec![]);
    }
    let submit = a.has("submit");
    let r = finish_signed(a, title, sg, net, node, submit);
    let mut paths = vec![];
    if !a.has("no-save") {
        paths = write_made(&sg.tx, made, lib, net, &out_dir(a, !(submit && r.is_ok())))?;
    }
    r.map(|_| paths)
}

fn series_of(a: &Args) -> R<Series> {
    crate::series_cmds::series_from(a.need("series")?)
}

/// An order of a series of the file at `path`: the bilateral order and the series its file says, held to its hash.
fn series_order_at(path: &str, node: &mut N, net: Network) -> R<(crate::bilateral_cmds::Loaded, BilateralOrder, Series)> {
    let l = load(path, node, net)?;
    let BilateralObj::Order(o) = l.obj.clone() else { return Err(format!("{path} is an {}, not an order", l.obj.kind())) };
    let s = l.v.get("series").and_then(Value::as_str).and_then(|h| from_hex(h).ok()).and_then(|b| Series::from_bytes(&b).ok()).ok_or_else(|| format!("{path}: no `series`: not an order of a series' book"))?;
    if s.hash() != o.tpl {
        return Err(format!("{path}: the series is not the order's"));
    }
    Ok((l, o, s))
}

/// `order place --series`: an order of a series' book, as `order place` places a market's, its template the series'
/// hash and its payload the series (`kpf-series-1`). Refused: a fee; no expiry, or one later than the series' day less a
/// statement's life (2.2); a series not of its market's terms. The holder's cap is 1,500 bp of N_s by default (2.4, 5).
fn place_cmd(a: &Args) -> R<Option<String>> {
    let net = opts(a, &["series", "market", "direction", "units", "price", "margin", "counter-margin-bps", "margin-cap-bps", "tip", "min-fill", "expiry", "anchor", "registry", "registry-unchecked", "lib", "lib-unchecked", "script", "small", "market-only"])?;
    let s = series_of(a)?;
    s.check().map_err(|w| format!("REFUSED: {w}"))?;
    // (S16: a series stands only on a market of a committee that writes day tables; no script tells a committee's
    // version from its id, so the tool refuses any other, whose day could never be proved.)
    if crate::ccmds::market_writes_days(a.need("market")?).ok().flatten() != Some(true) {
        return Err("REFUSED: the market's committee writes no day tables, or its file does not say so (`committee create --days`): a series of it could never prove its day (docs/DESIGN-OPTIONS.md 2.2, S16)".into());
    }
    let mut node = connect(a)?;
    let (t, market, committee, scale, price_max) = crate::ccmds::market_parts(a.need("market")?)?;
    if (t, market, committee, scale, price_max) != (s.terms.t, s.terms.market, s.terms.committee, s.terms.scale, s.terms.price_max) {
        return Err("REFUSED: the series' terms are not those of --market".into());
    }
    let side_way = match a.need("direction")? {
        "long" => LONG,
        "short" => SHORT,
        w => return Err(format!("--direction is long (the holder) or short (the writer), not `{w}`")),
    };
    let life = kpf_protocol::options::statement_life(s.terms.t.late_daa, s.terms.dispute_period);
    let expiry = int_or(a, "expiry", 0)?;
    if expiry <= 0 || expiry > s.day - life {
        return Err(format!("REFUSED: an order of a series expires before its day less a statement's life, at DAA {} at the latest (--expiry DAA): a stale order matched after the day is its owner's loss (docs/DESIGN-OPTIONS.md 2.2, S4)", s.day - life));
    }
    if a.has("daa") || node.is_some() {
        let n = now(a, &mut node)? as i64;
        if expiry <= n {
            return Err(format!("REFUSED: the expiry {expiry} is not after the present {n}"));
        }
    }
    let left = parse_amount(a.need("units")?, scale)?;
    let (margin, tip) = (price(a, "margin")?, if a.has("tip") { price(a, "tip")? } else { 0 });
    let cap = if side_way == LONG { int_or(a, "margin-cap-bps", HOLDER_CAP_BPS)? } else { int_or(a, "margin-cap-bps", 0)? };
    let marked = !a.has("market-only");
    let way = BilateralOrder::way_facing(side_way, marked, false);
    let least = if a.has("min-fill") { parse_amount(a.need("min-fill")?, scale)? } else { 1 };
    let lib = if a.has("lib") {
        lib_of(a)?
    } else {
        let path = a.get("anchor").ok_or("give --lib GENESIS-tx.json (an anchor of --registry is then found at the node), or --anchor FILE")?;
        hex32(read_json(path)?.get("library").and_then(Value::as_str).ok_or_else(|| format!("{path}: no `library`: not an anchor's file"))?).map_err(e)?
    };
    let anchor = anchor_bilateral_of(a, &lib, &mut node, net)?;
    let script = script_in(a, &lib, "KpfOrderPlace", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let o = BilateralOrder { tpl: s.hash(), owner: fk, direction: way, left, price: price(a, "price")?, margin, tip, counter_margin: int_or(a, "counter-margin-bps", 0)?, margin_cap: cap, min_fill: least, expiry, fee: 0, first: 0, seed: fresh_seed() };
    o.check().map_err(e)?;
    if side_way == LONG {
        let p = s.premium(left, o.price) as i64;
        if margin < p {
            return Err(format!("REFUSED: the holder's margin holds its premium, {} KAS at {} KAS a unit: a match takes it out whole (docs/DESIGN-OPTIONS.md 2.4, 2)", fmt_kas(p as i128), fmt_kas(o.price as i128)));
        }
        println!("the holder's order: its premium, {} KAS for all its units at its limit, moves to the writer's margin at the match; its cap of {} bp of N_s is the most it is held to as the base of every bond on the position (docs/DESIGN-OPTIONS.md 2.4, 5)", fmt_kas(p as i128), cap);
    } else {
        println!("the writer's order: the premium comes into its margin at the match; its margin before it holds at least what the holder asks of N_s (the maintenance's rate where it asks nothing), and it keeps the maintenance's rate of what it wrote (W) in every withdrawal until the day (docs/DESIGN-OPTIONS.md 2.4, 2.6)");
    }
    println!("a {} of the series: strike {} KAS, day DAA {} (its market's hour {}); European, settled in KAS at the committee's day note of that day; no exercise before it", if s.is_call() { "call" } else { "put" }, fmt_kas(s.strike as i128), s.day, s.hour());
    let mut b = tb::bilateral_place(&lib, &anchor, &script, &o, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    b.tx.payload = s.payload();
    let sg = b.sign(&keys).map_err(e)?;
    let files = sent(a, "order place --series", &sg, net, &mut node, &lib, &[OMade::Order(0, o, s), OMade::Script(1, "KpfOrderPlace")])?;
    Ok(files.into_iter().next())
}

/// `order match --series`: the long order (the holder's) and the short one (the writer's) of the series matched by
/// `KpfOrderMatchOption` at the resting order's limit, `--units` or all both allow.
fn match_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["series", "long", "short", "units", "script"])?;
    let mut node = connect(a)?;
    let s = series_of(a)?;
    let (ll, l, ls) = series_order_at(a.need("long")?, &mut node, net)?;
    let (sl, r, ss) = series_order_at(a.need("short")?, &mut node, net)?;
    if ls != s || ss != s || sl.lib != ll.lib {
        return Err("the two orders are not of --series, or not of one library".into());
    }
    let n = if a.has("units") { parse_amount(a.need("units")?, s.terms.scale)? } else { l.left.min(r.left) };
    let first = [kpf_protocol::bilateral::first_landing(l.first, ll.f.known_daa()? as i64), kpf_protocol::bilateral::first_landing(r.first, sl.f.known_daa()? as i64)];
    let x = kpf_protocol::bilateral::match_price(l.price, r.price, first);
    let script = script_in(a, &ll.lib, "KpfOrderMatchOption", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (long, short) = (OLive { daa: ll.f.known_daa()?, ..live(&ll, l) }, OLive { daa: sl.f.known_daa()?, ..live(&sl, r) });
    let (b, m) = ob::option_match_tx(&ll.lib, &s, &long, &short, &script, n, x, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|w| format!("REFUSED: {w}"))?;
    let p = &m.position;
    println!("matched: {} units of the {} at a premium of {} KAS a unit: {} KAS moves to the writer's margin; A (the holder) {} KAS, B (the writer) {} KAS; the base of every bond {} KAS ({} KAS a statement)", n as f64 / s.terms.scale as f64, if s.is_call() { "call" } else { "put" }, fmt_kas(x as i128), fmt_kas(m.premium as i128), fmt_kas(p.x.a_margin as i128), fmt_kas(p.x.b_margin as i128), fmt_kas(p.base as i128), fmt_kas(p.bond_of(1) as i128));
    let sg = b.sign(&keys).map_err(e)?;
    let mut made = vec![OMade::Obj(0, OptionObj::Position(p.clone()))];
    let mut at = 1;
    for (rest, ser) in [(m.long, s), (m.short, s)] {
        if let BilateralRest::Order(o, _) = rest {
            let i = sg.tx.outputs.iter().position(|x| x.script_public_key == kpf_protocol::thin_build::hash_spk(&ll.lib, &o.hash())).unwrap_or(at);
            made.push(OMade::Order(i, o, ser));
            at += 1;
        }
    }
    let si = sg.tx.outputs.iter().position(|x| Some(&x.script_public_key) == tb::bilateral_script_spk("KpfOrderMatchOption").ok().as_ref()).unwrap_or(2);
    made.push(OMade::Script(si, "KpfOrderMatchOption"));
    sent(a, "order match --series", &sg, net, &mut node, &ll.lib, &made).map(|_| ())
}

/// The orders of the series' book in `--dir` (their files: `order place --series` writes them, with the series), the
/// long ones (holders) best (highest) first and the short ones (writers) best (lowest) first.
fn book_orders(dir: &str, s: &Series, node: &mut N, net: Network) -> R<(Vec<(String, BilateralOrder)>, Vec<(String, BilateralOrder)>)> {
    let mut files: Vec<String> = std::fs::read_dir(dir).map_err(|x| format!("{dir}: {x}"))?.flatten().map(|en| en.path()).filter(|p| p.extension().and_then(|x| x.to_str()) == Some("json")).map(|p| p.display().to_string()).collect();
    files.sort();
    let (mut longs, mut shorts) = (vec![], vec![]);
    for f in files {
        let Ok((_, o, os)) = series_order_at(&f, node, net) else { continue };
        if os != *s {
            continue;
        }
        if o.side_way() == LONG {
            longs.push((f, o));
        } else {
            shorts.push((f, o));
        }
    }
    longs.sort_by(|x, y| y.1.price.cmp(&x.1.price));
    shorts.sort_by(|x, y| x.1.price.cmp(&y.1.price));
    Ok((longs, shorts))
}

/// `book --series`: the series' book in `--dir`.
fn book_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["series", "dir"])?;
    let mut node = connect(a)?;
    let s = series_of(a)?;
    let (longs, shorts) = book_orders(a.need("dir")?, &s, &mut node, net)?;
    println!("the book of the {} at {} KAS, day DAA {}: {} buying (holders), {} selling (writers)", if s.is_call() { "call" } else { "put" }, fmt_kas(s.strike as i128), s.day, longs.len(), shorts.len());
    for (f, o) in &shorts {
        println!("sell {} units at {} KAS (expires DAA {})  {f}", o.left as f64 / s.terms.scale as f64, fmt_kas(o.price as i128), o.expiry);
    }
    for (f, o) in &longs {
        println!("buy  {} units at {} KAS (expires DAA {})  {f}", o.left as f64 / s.terms.scale as f64, fmt_kas(o.price as i128), o.expiry);
    }
    Ok(())
}

/// `buy`/`sell --series`: an order placed, then matched with the best order of the other way in `--dir` that crosses it.
fn trade_cmd(a: &Args, buy: bool) -> R<()> {
    opts(a, &["series", "dir", "units", "price", "margin", "expiry", "market", "counter-margin-bps", "margin-cap-bps", "anchor", "registry", "registry-unchecked", "lib", "lib-unchecked", "script", "match-script", "tip", "min-fill", "small", "market-only"])?;
    let s = series_of(a)?;
    let dir = a.need("dir")?.to_string();
    let net = Network::Testnet10;
    let mut node = connect(a)?;
    let (longs, shorts) = book_orders(&dir, &s, &mut node, net)?;
    let limit = price(a, "price")?;
    let other = if buy { shorts.into_iter().find(|(_, o)| o.price <= limit) } else { longs.into_iter().find(|(_, o)| o.price >= limit) };
    let mut pa = a.clone();
    pa.unset("dir");
    pa.unset("match-script");
    pa.set("direction", if buy { "long" } else { "short" });
    let Some(mine) = place_cmd(&pa)? else { return Err("the order was placed with --no-save: no file to match".into()) };
    let Some((theirs, _)) = other else {
        println!("no order of the other way in {dir} crosses {} KAS: the order rests", fmt_kas(limit as i128));
        return Ok(());
    };
    let mut ma = a.clone();
    for k in ["dir", "price", "margin", "market", "expiry", "units", "counter-margin-bps", "margin-cap-bps", "anchor", "registry", "registry-unchecked", "lib", "lib-unchecked", "script", "match-script", "tip", "min-fill", "small", "market-only"] {
        ma.unset(k);
    }
    if let Some(m) = a.get("match-script") {
        ma.set("script", m);
    }
    let (l, r) = if buy { (mine, theirs) } else { (theirs, mine) };
    ma.set("long", &l);
    ma.set("short", &r);
    match_cmd(&ma)
}

fn position_at(a: &Args, node: &mut N, net: Network) -> R<(OLoaded, OptionBilateral)> {
    let l = oload(a.need("position")?, node, net)?;
    let OptionObj::Position(p) = l.obj.clone() else { return Err(format!("--position is an {}, not an option position", l.obj.kind())) };
    Ok((l, p))
}

/// The price of a statement: `--price`, or the day note's of `--day-note` (of the leg's market and day).
fn stated_price(a: &Args, p: &OptionBilateral, node: &mut N, net: Network) -> R<i64> {
    if let Some(path) = a.get("day-note") {
        let n = crate::ccmds::day_note_of(path, node, net)?;
        let l = &p.legs[0];
        if n.s.market != l.market || n.s.committee != l.committee || n.s.day != l.day {
            return Err("REFUSED: the day note is not of the option's market, committee and day".into());
        }
        return Ok(n.s.price);
    }
    price(a, "price")
}

/// `show` of an option object: the position (its leg, margins, base, bond, the day), or a statement.
fn show_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["object", "price", "t0"])?;
    let mut node = connect(a)?;
    let l = oload(a.need("object")?, &mut node, net)?;
    let p = match &l.obj {
        OptionObj::Position(p) => p.clone(),
        OptionObj::Statement { on, st, .. } | OptionObj::Pointed { on, q: kpf_protocol::thin::Pointed { st, .. }, .. } => {
            println!("{}: kind {} at DAA {}, its bond {} KAS, stated by {}", l.obj.kind(), st.kind, st.t0, fmt_kas(st.bond as i128), p2pk_address(&st.stater_key, net));
            on.clone()
        }
    };
    for g in &p.legs {
        if g.is_option() {
            println!("leg: a {} of {} units at K {} KAS, day DAA {}, premium {} KAS a unit; held by side {} ({}), written by side {}; the holder's line {}", if g.is_call() { "call" } else { "put" }, g.size as f64 / g.scale as f64, fmt_kas(g.strike() as i128), g.day, fmt_kas(g.premium as i128), word(g.holder()), if g.line == 1 { "exercised" } else { "worthless" }, word(3 - g.holder()), g.entry);
        } else {
            println!("leg: futures of {} units, side A {}, entered at {} KAS", g.size as f64 / g.scale as f64, if g.dir == LONG { "long" } else { "short" }, fmt_kas(g.entry as i128));
        }
    }
    println!("A {} KAS, B {} KAS; the base of every bond {} KAS ({} KAS a statement of either side)", fmt_kas(p.x.a_margin as i128), fmt_kas(p.x.b_margin as i128), fmt_kas(p.base as i128), fmt_kas(p.bond_of(1).max(p.bond_of(2)) as i128));
    if a.has("price") {
        let x = price(a, "price")?;
        let t0 = int_or(a, "t0", 0)?;
        let m = p.position();
        let prices = vec![x; p.legs.len()];
        for side in [SIDE_A, SIDE_B] {
            let due = m.due(side, &prices);
            let line = m.line(side, &prices, t0, m.t.liq_rate()).map_err(e)?;
            println!("side {}: due {} KAS, R {} KAS at the liquidation's rate{}; it withdraws {} KAS at most", word(side), fmt_kas(due as i128), fmt_kas(line as i128), if due < line { " (BELOW ITS LINE)" } else { "" }, fmt_kas(p.take_max(side, &prices, t0) as i128));
        }
    }
    Ok(())
}

/// `position withdraw` of an option position: the side's own withdrawal (kind 2) at `--price` of `--t0`, `--amount` out
/// (the most where not said), the holder's line written with `--line`, a part with `--units`.
fn withdraw_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["position", "side", "amount", "units", "price", "t0", "line", "script"])?;
    let mut node = connect(a)?;
    let (l, p) = position_at(a, &mut node, net)?;
    let side = side_of(a.need("side")?)?;
    let t0 = int_or(a, "t0", -1)?;
    if t0 < 0 || t0 % 100 != 0 {
        return Err("give --t0 DAA, a time of the members' grid (a multiple of 100)".into());
    }
    let x = price(a, "price")?;
    let prices = vec![x; p.legs.len()];
    let line = match a.get("line") {
        None => None,
        Some("worthless") => Some(0),
        Some("exercised") => Some(1),
        Some(w) => return Err(format!("--line is worthless or exercised, not `{w}`")),
    };
    let cut = if a.has("units") { (1, parse_amount(a.need("units")?, p.legs[0].scale)?) } else { (0, 0) };
    let amount = if a.has("amount") { price(a, "amount")? } else if cut.1 != 0 || line.is_some() { 0 } else { p.take_max(side, &prices, t0) };
    let s = p.take(side, amount, &prices, t0, l.f.amount as i64, cut, line).map_err(|w| format!("REFUSED: {w}"))?;
    let script = script_in(a, &l.lib, "KpfBiStateOption", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let key = p.key_of(side).ok_or("a side is a or b")?;
    if !keys.has(&key) {
        return Err(format!("REFUSED: a withdrawal is stated by side {}'s own key ({}), which is not given: --key FILE", word(side), p2pk_address(&key, net)));
    }
    let b = ob::option_stated(&l.lib, &olive(&l, p.clone()), &script, &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("side {} withdraws {} KAS at {} KAS (its floor the greatest of R, what it wrote at the maintenance and the ask){}{}; the bond {} KAS", word(side), fmt_kas(amount as i128), fmt_kas(x as i128), if line.is_some() { format!("; its line written {}", a.get("line").unwrap_or("")) } else { String::new() }, if cut.1 != 0 { " (a part)" } else { "" }, fmt_kas(s.st.bond as i128));
    let on = p.bound_by(KIND_WITHDRAW, side, t0, &key);
    let sg = sign_bound(a, &mut node, b, &keys, Bound::Land(t0 + p.x.t.late_daa))?;
    sent(a, "position withdraw", &sg, net, &mut node, &l.lib, &[OMade::Obj(0, OptionObj::Statement { on, st: s.st, said: s.tk.said() }), OMade::Script(1, "KpfBiStateOption")]).map(|_| ())
}

/// `position close` (the side's key) and `position liquidate` (the other side's: the least step that restores, else the
/// whole) of an option position at `--price` or the day note's (`--day-note`) of `--t0`.
fn state_cmd(a: &Args, kind: i64) -> R<()> {
    let net = opts(a, &["position", "side", "price", "day-note", "t0", "script"])?;
    let mut node = connect(a)?;
    let (l, p) = position_at(a, &mut node, net)?;
    let side = side_of(a.need("side")?)?;
    let t0 = int_or(a, "t0", -1)?;
    if t0 < 0 || t0 % 100 != 0 {
        return Err("give --t0 DAA, a time of the members' grid (a multiple of 100)".into());
    }
    let x = stated_price(a, &p, &mut node, net)?;
    let prices = vec![x; p.legs.len()];
    let held = l.f.amount as i64;
    let s = if kind == KIND_CLOSE {
        p.close(side, &prices, t0, held)
    } else {
        p.liq_or_step(side, &prices, t0, held).and_then(|r| r.ok_or_else(|| kpf_protocol::Error::Invalid(format!("side {} is not below its line at {} KAS", word(side), fmt_kas(x as i128)))))
    }
    .map_err(|w| format!("REFUSED: {w}"))?;
    let stater = if kind == KIND_LIQUIDATE { 3 - side } else { side };
    let key = p.key_of(stater).ok_or("a side is a or b")?;
    let script = script_in(a, &l.lib, "KpfBiStateOption", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if !keys.has(&key) {
        return Err(format!("REFUSED: it is stated by side {}'s key ({}), which is not given: --key FILE", word(stater), p2pk_address(&key, net)));
    }
    let b = ob::option_stated(&l.lib, &olive(&l, p.clone()), &script, &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    if os::is_step(s.st.kind, &s.tk) {
        println!("a step of side {}: {} units cut at {} KAS (the least that restores it), the fee {} KAS", word(side), s.tk.cut() as f64 / p.legs[0].scale as f64, fmt_kas(x as i128), fmt_kas(s.tk.amount as i128));
    } else {
        let pays: Vec<String> = s.st.outs.list().iter().map(|o| format!("{} KAS to {}", fmt_kas(o.value as i128), p2pk_address(&o.to, net))).collect();
        println!("{} at {} KAS: {}", if kind == KIND_CLOSE { "the close" } else { "the whole liquidation" }, fmt_kas(x as i128), pays.join(", "));
    }
    let on = p.bound_by(kind, side, t0, &key);
    let sg = sign_bound(a, &mut node, b, &keys, Bound::Land(t0 + p.x.t.late_daa))?;
    let title = if kind == KIND_LIQUIDATE { "position liquidate" } else { "position close" };
    sent(a, title, &sg, net, &mut node, &l.lib, &[OMade::Obj(0, OptionObj::Statement { on, st: s.st, said: s.tk.said() }), OMade::Script(1, "KpfBiStateOption")]).map(|_| ())
}

#[allow(clippy::type_complexity)]
fn stated_at(a: &Args, node: &mut N, net: Network) -> R<(OLoaded, OptionBilateral, kpf_protocol::thin::Statement, Vec<u8>, Option<kpf_protocol::thin::Pointed>)> {
    let path = a.need("statement")?;
    let l = oload(path, node, net)?;
    match l.obj.clone() {
        OptionObj::Statement { on, st, said } => Ok((l, on, st, said, None)),
        OptionObj::Pointed { on, q, said } => Ok((l, on, q.st, said, Some(q))),
        o => Err(format!("{path} is an {}, not an option statement", o.kind())),
    }
}

/// `statement dispute` of an option statement: the point `--point` (0 the end, 2i - 1 row i, 2i the price of row i).
fn dispute_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "point", "script"])?;
    let mut node = connect(a)?;
    let (l, on, st, said, q) = stated_at(a, &mut node, net)?;
    if q.is_some() {
        return Err("the statement is disputed already".into());
    }
    let point = int_or(a, "point", -1)?;
    if point < 0 {
        return Err("give --point N (0 the end, 2i - 1 row i, 2i the price of row i)".into());
    }
    let script = script_in(a, &l.lib, "KpfStmtDisputePoint", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let obj = OLive { daa: l.f.known_daa()?, ..olive(&l, st) };
    let (b, q) = tb::bilateral_point(&l.lib, &obj, &script, fk, point, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the point {point} is disputed: answered within {} DAA, or it lapses and both bonds go back", q.lapse_age());
    let sg = sign_bound(a, &mut node, b, &keys, Bound::Land(st.last_dispute()))?;
    sent(a, "statement dispute", &sg, net, &mut node, &l.lib, &[OMade::Obj(0, OptionObj::Pointed { on, q, said }), OMade::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
}

/// `statement answer` of a disputed option statement: point 0 by its end beside the companion, a row by its answer, a
/// price at or after the option's day by the day note (`--day-note`). A price before the day (a citation of the
/// statement's time) is the loop's to answer: refused here, said.
fn answer_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "day-note", "script", "risk-script"])?;
    let mut node = connect(a)?;
    let (l, on, st, said, q) = stated_at(a, &mut node, net)?;
    let q = q.ok_or("the statement is not disputed: `kpf statement dispute` first")?;
    let tk = PosWithdraw::read(&said).ok_or("the statement's words are not a statement's")?;
    let obj = OLive { daa: l.f.known_daa()?, ..olive(&l, q) };
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let p = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let at = q.point;
    let n = on.legs.len() as i64;
    let mut extra: Vec<OMade> = vec![];
    let (b, right, name) = if at == 0 {
        let name = if st.kind == KIND_WITHDRAW || os::is_step(st.kind, &tk) { "KpfBiAnswerWithdrawOption" } else { "KpfBiAnswerCloseOption" };
        let s = script_in(a, &l.lib, name, &mut node, net)?;
        let risk = crate::bilateral_cmds::script_in_as(a, &l.lib, "KpfBiRiskOption", "risk-script", &mut node, net)?;
        let (b, r) = ob::option_answer_end(&l.lib, &obj, &on, &tk, &s, &risk, fk, p, None, None).map_err(e)?;
        extra.push(OMade::Script(2, "KpfBiRiskOption"));
        (b, r, name)
    } else if at % 2 == 1 && at <= 2 * n {
        let i = ((at + 1) / 2) as usize;
        let name = if on.legs[i - 1].is_option() { "KpfBiAnswerRowOption" } else { "KpfStmtAnswerRow" };
        let s = script_in(a, &l.lib, name, &mut node, net)?;
        let (b, r) = ob::option_answer_row(&l.lib, &obj, &on, &tk, &s, fk, p, None).map_err(e)?;
        (b, r, name)
    } else if at % 2 == 0 && at <= 2 * n {
        if !os::priced_by_day(&on, (at / 2 - 1) as usize, st.t0) {
            return Err("REFUSED: a price before the option's day is answered with a citation of the statement's time, at a node: the participant's loop answers it (`executor run`); at the command line only a price at or after the day is answered, by its day note (--day-note)".into());
        }
        let note: OLive<DayNote> = crate::ccmds::day_note_of(a.need("day-note")?, &mut node, net)?;
        let s = script_in(a, &l.lib, "KpfBiAnswerPriceOption", &mut node, net)?;
        let (b, r) = ob::option_answer_price(&l.lib, &obj, &on, &tk, &s, ob::OptionPriceSource::Day(&note), fk, p, None).map_err(e)?;
        (b, r, "KpfBiAnswerPriceOption")
    } else {
        let s = script_in(a, &l.lib, "KpfStmtAnswerRow", &mut node, net)?;
        let (b, r) = ob::option_answer_row(&l.lib, &obj, &on, &tk, &s, fk, p, None).map_err(e)?;
        (b, r, "KpfStmtAnswerRow")
    };
    let made = if right {
        println!("answered: the point {at} is RIGHT: the statement stands again");
        OptionObj::Statement { on, st: st.again(), said }
    } else {
        println!("answered: the point {at} is WRONG: the option position again (its stater's time written); the disputer's bond back");
        OptionObj::Position(on)
    };
    let sg = sign_bound(a, &mut node, b, &keys, Bound::Before(obj.daa as i64 + obj.s.lapse_age()))?;
    let mut m = vec![OMade::Obj(0, made), OMade::Script(1, name)];
    m.extend(extra);
    sent(a, "statement answer", &sg, net, &mut node, &l.lib, &m).map(|_| ())
}

/// `statement apply` of an option statement nobody disputed: an end's payments, or the position a withdrawal, a part
/// or a step leaves.
fn apply_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "script"])?;
    let mut node = connect(a)?;
    let (l, on, st, said, q) = stated_at(a, &mut node, net)?;
    if q.is_some() {
        return Err("the statement is disputed: it is answered (statement answer) or lapses (statement lapse)".into());
    }
    let tk = PosWithdraw::read(&said).ok_or("the statement's words are not a statement's")?;
    let script = script_in(a, &l.lib, "KpfStmtApply", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let obj = OLive { daa: l.f.known_daa()?, ..olive(&l, st) };
    let b = tb::bilateral_apply(&l.lib, &obj, &script, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let mut made = vec![OMade::Script(1, "KpfStmtApply")];
    if st.kind == KIND_WITHDRAW || os::is_step(st.kind, &tk) {
        let hd = os::risk_head(&on, st.kind, st.t0, &said).ok_or("the companion takes a position of one leg (O1)")?;
        let line = os::line_written(&on, st.kind, &tk, &st.stater_key, st.t0);
        let (outs, after) = os::withdraw_end(&on, st.kind, st.t0, &tk, &st.stater_key, st.held, &hd, line).ok_or("the statement's end would answer it wrong: not applied by the tool")?;
        if outs != st.outs {
            return Err("the statement's outputs are not those its end holds: not applied by the tool".into());
        }
        println!("applied as stated: the option position goes on, its legs entered at the rows' prices; A's margin {} KAS, B's {} KAS", fmt_kas(after.x.a_margin as i128), fmt_kas(after.x.b_margin as i128));
        made.insert(0, OMade::Obj(0, OptionObj::Position(after)));
    } else {
        let pays: Vec<String> = st.outs.list().iter().map(|o| format!("{} KAS to {}", fmt_kas(o.value as i128), p2pk_address(&o.to, net))).collect();
        println!("applied as stated: the position ends: {}", pays.join(", "));
    }
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "statement apply", &sg, net, &mut node, &l.lib, &made).map(|_| ())
}

/// `statement void` of an option statement that landed out of its time (`KpfStmtVoid`, the position it binds shown).
fn void_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "script"])?;
    let mut node = connect(a)?;
    let (l, on, st, _, q) = stated_at(a, &mut node, net)?;
    if q.is_some() {
        return Err("the statement is disputed: it is answered (statement answer) or lapses".into());
    }
    let script = script_in(a, &l.lib, "KpfStmtVoid", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let obj = OLive { daa: l.f.known_daa()?, ..olive(&l, st) };
    let b = ob::option_void(&l.lib, &obj, &on, &script, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let after = on.voided(&st, obj.daa);
    println!("ended as void: the option position again, its stater's cooldown written; {}", crate::reserve_cmds::void_told(&st, obj.daa, &on.shown()));
    let sg = crate::fees::sign_floor(a, b, &keys, "a void")?;
    sent(a, "statement void", &sg, net, &mut node, &l.lib, &[OMade::Obj(0, OptionObj::Position(after)), OMade::Script(1, "KpfStmtVoid")]).map(|_| ())
}
