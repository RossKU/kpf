//! The commands of a position of any number of legs and of the reserve (docs/ARCHITECTURE.md 4b and 6a). As
//! every other command: offline unless `--node` is given, nothing submitted without `--submit`, every transaction
//! verified locally first.
//!
//! A participant opens a reserve (`reserve open`), funds it (`reserve deposit`) and withdraws from it by a statement
//! (`reserve withdraw`): it is the reserve's holder. Two participants open a reserve-backed position, side B behind the
//! holder's reserve (`position open`), and add legs to it
//! (`leg open`); each adds margin (`position deposit`). A side's gain is withdrawn by a statement (`position withdraw`), a leg
//! closes by its party's statement (`leg close`) or by a partial liquidation (`position liquidate`), and a position with no
//! leg is ended (`position close`). The ledger notes these write are applied by anyone (`reserve apply-note`). A statement
//! is applied after its dispute period (`statement apply`), disputed at a point (`statement dispute`), answered
//! (`statement answer`), ended where nobody answered (`statement lapse`), and a withdrawal is ended by a note that is not
//! applied (`statement end-by-note`). `show` prints any of these objects, and of a statement what is wrong with it at
//! prices given.
//!
//! What two parties sign (`position open`, `leg open`) is signed here with both keys on one machine: these commands
//! write no partly signed file.

use kpf_protocol::posobj::{outcome_with, PosObj, Host};
use kpf_protocol::ledger::{Ledger, Key};
use kpf_protocol::committee::blake2b;
use kpf_protocol::cross::XLeg;
use kpf_protocol::error::{from_hex, hex32, to_hex};
use kpf_protocol::network::{p2pk_address, p2sh_address, Network};
use kpf_protocol::oracle_build::{OBuilt, OLive};
use kpf_protocol::reserve::{Draw, Reserve, RESERVE_ROWS};
use kpf_protocol::thin::{leg_bytes, PosWithdraw, Position, Pointed, Statement, TObj, VoidRule, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE, KIND_POSITION_WITHDRAW, KIND_RESERVE_WITHDRAW};
use kpf_protocol::thin_artifacts as pinned;
use kpf_protocol::thin_build::{self as tb, Payer};
use kpf_protocol::tx::KeySet;
use serde_json::Value;

use crate::args::{fmt_kas, kas, Args};
use crate::ccmds::{cmarket_from, terms_of};
use crate::cmds::{connect, e, int_or, network, price, price_or, with_node_facts, R};
use crate::files::{read_json, write_json, ObjFile};
use crate::ocmds::{finish_signed, funding, only, out_dir, rate};
use crate::tcmds::{anchor_of, file_of, lib_of, script_of, side_of, word, write_made, Made, N};

/// An object of a position or of the reserve read from its file.
struct PosLoaded {
    f: ObjFile,
    lib: [u8; 32],
    obj: PosObj,
}

/// The object of the file `--flag`, held to its script (and, with a node, to what the node lists).
fn aload(a: &Args, flag: &str, node: &mut N, net: Network) -> R<PosLoaded> {
    aload_at(a.need(flag)?, node, net)
}

/// As `aload`, of the file at `path`.
fn aload_at(path: &str, node: &mut N, net: Network) -> R<PosLoaded> {
    let (v, f) = afile(path)?;
    aheld(path, &v, with_node_facts(f, node, net)?)
}

/// The file at `path` as it is written: its JSON and the object's output.
fn afile(path: &str) -> R<(Value, ObjFile)> {
    let v = read_json(path)?;
    let f = ObjFile::from_json(&v).map_err(|x| format!("{path}: {x}"))?;
    Ok((v, f))
}

/// The files of the folder `dir` (`*.json`), each as `aload_at` gives it; one that is no object's file, or whose
/// output the node does not list, is left out. With a node the outputs of all are asked in one question for every
/// fifty files, where `aload_at` asks one a file: a round of the loop over a folder of 13 files asked 26 questions,
/// and waited eight of its seconds for them (live run 27).
fn aload_dir(dir: &str, node: &mut N, net: Network) -> R<Vec<(String, PosLoaded)>> {
    let mut files = vec![];
    for en in std::fs::read_dir(dir).map_err(e)?.flatten() {
        let path = en.path();
        if path.extension().and_then(|x| x.to_str()) == Some("json") {
            let p = path.display().to_string();
            if let Ok((v, f)) = afile(&p) {
                files.push((p, v, f));
            }
        }
    }
    let listed = match node {
        Some(n) => {
            let mut at: Vec<String> = files.iter().map(|x| p2sh_address(&x.2.redeem, net)).collect();
            at.sort();
            at.dedup();
            Some(n.utxos(&at)?)
        }
        None => None,
    };
    Ok(files
        .into_iter()
        .filter_map(|(p, v, mut f)| {
            if let Some(list) = &listed {
                let u = list.iter().find(|u| u.op == f.op)?;
                f.amount = u.amount;
                f.daa = Some(u.daa);
                // (Whatever the file says: an output the node lists without a covenant id carries none.)
                f.covenant_id = u.covenant_id.unwrap_or_default();
            }
            aheld(&p, &v, f).ok().map(|l| (p, l))
        })
        .collect())
}

/// The object of a file whose output's facts are in `f`: held to its script, and to the least its state says.
fn aheld(path: &str, v: &Value, f: ObjFile) -> R<PosLoaded> {
    let text = |k: &str| v.get(k).and_then(|x| x.as_str()).ok_or_else(|| format!("{path}: no `{k}`: not the file of a position, a reserve, a note or a statement"));
    let obj = PosObj::decode(&from_hex(text("backed")?).map_err(e)?).map_err(|x| format!("{path}: {x}"))?;
    let lib = hex32(text("library")?).map_err(e)?;
    if pinned::kit().read(&f.redeem) != Some((lib, obj.hash())) {
        return Err(format!("{path}: the state in the file is not the one its script carries"));
    }
    // No script ties an object's value to its state: an object that holds less than its state says pays whoever
    // claims first, up to what it holds.
    if (f.amount as i64) < obj.least_value() {
        return Err(format!("{path}: REFUSED: the object holds {} KAS and its state says at least {}", fmt_kas(f.amount as i128), fmt_kas(obj.least_value() as i128)));
    }
    Ok(PosLoaded { f, lib, obj })
}

fn alive<T>(l: &PosLoaded, s: T, need_daa: bool) -> R<OLive<T>> {
    let daa = if need_daa { l.f.known_daa()? } else { l.f.daa.unwrap_or(0) };
    Ok(OLive { s, value: l.f.amount, id: (l.f.covenant_id != Default::default()).then_some(l.f.covenant_id), op: l.f.op, daa })
}

fn position_of(a: &Args, node: &mut N, net: Network) -> R<(PosLoaded, Position)> {
    let l = aload(a, "position", node, net)?;
    match l.obj.clone() {
        PosObj::Position(x) => Ok((l, x)),
        o => Err(format!("--position is a {}, not a position", o.kind())),
    }
}

fn reserve_of(a: &Args, node: &mut N, net: Network) -> R<(PosLoaded, Reserve)> {
    let l = aload(a, "reserve", node, net)?;
    match l.obj {
        PosObj::Reserve(s) => Ok((l, s)),
        ref o => Err(format!("--reserve is a {}, not a reserve", o.kind())),
    }
}

/// The statement of `--statement`: what it is on, the statement, what it states, and who disputed which point.
#[allow(clippy::type_complexity)]
/// The last time the statement `--statement` lands in, its time and max delay (`statement kill`).
pub(crate) fn statement_deadline(a: &Args, net: Network) -> R<i64> {
    let (_, _, st, _, _) = stated_of(a, &mut None, net)?;
    Ok(st.t0 + st.lateness())
}

fn stated_of(a: &Args, node: &mut N, net: Network) -> R<(PosLoaded, Host, Statement, Vec<u8>, Option<([u8; 32], i64)>)> {
    let l = aload(a, "statement", node, net)?;
    match l.obj.clone() {
        PosObj::Statement { on, st, said } => Ok((l, on, st, said, None)),
        PosObj::Pointed { on, q, said } => Ok((l, on, q.st, said, Some((q.disputer, q.point)))),
        o => Err(format!("--statement is a {}, not a statement", o.kind())),
    }
}

/// What a price note for the answer of a statement's prices is of (`price write --statement`): the library, the time
/// of the statement `--statement` on a position, and the market: of the file `--market` (asked of a reserve-backed position),
/// or of the leg `--leg` of a position no reserve backs (1 where none is said). Live run 25: the note's command took
/// an object of the thin position family alone, and no price of a position's statement could be answered.
pub(crate) fn stated_leg(a: &Args, node: &mut N, net: Network) -> R<([u8; 32], XLeg, i64)> {
    let (l, on, st, _, _) = stated_of(a, node, net)?;
    if a.has("market") {
        let m = cmarket_from(a.need("market")?)?.0;
        return Ok((l.lib, XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: m.p.scale, dir: kpf_protocol::state::LONG, entry: 1 }, st.t0));
    }
    let x = match on {
        Host::Position(x) if x.reserve.is_none() => x,
        // (A leg of a reserve-backed position holds the time it opened where its committee was: 17.2. Live run 26.)
        Host::Position(_) | Host::Marked(_) => return Err("a reserve-backed position's leg does not hold its committee: say the market with --market FILE".into()),
        Host::Reserve(_) => return Err("a statement on a reserve is of its rows' markets: say which with --market FILE".into()),
    };
    let k = int_or(a, "leg", 1)?;
    let g = if k >= 1 { x.legs.get(k as usize - 1).copied() } else { None };
    let g = g.ok_or_else(|| format!("--leg {k}: the position of the statement has {} leg(s) (or --market FILE)", x.legs.len()))?;
    // (An option leg holds its expiry, strike and premium where a futures leg holds its committee.)
    if g.dir != kpf_protocol::state::LONG && g.dir != kpf_protocol::state::SHORT {
        return Err(format!("--leg {k} is no futures leg, and its committee is not in it: say the market with --market FILE"));
    }
    Ok((l.lib, g, st.t0))
}

/// Signs, verifies, prints, saves and (with `--submit`) sends, then writes the files of what the transaction made
/// (under `dry-run/` unless the node accepted it): the objects among `objs` and the copies of the scripts `scripts`
/// are found in the transaction's outputs by their scripts.
#[allow(clippy::too_many_arguments)]
fn adone(a: &Args, title: &str, b: &OBuilt, keys: &KeySet, net: Network, node: &mut N, lib: &[u8; 32], objs: &[PosObj], scripts: &[&'static str]) -> R<()> {
    adone_with(a, title, b, keys, net, node, lib, objs, scripts, None)
}

/// The ledger of the file `--flag` of a reserve: the leaves of its tree of option rows (docs 17.6), which the reserve's
/// state holds the root of. Every command that writes a reserve writes them into its file.
fn books_of(a: &Args, flag: &str, reserve: &Reserve) -> R<Ledger> {
    let v = read_json(a.need(flag)?)?;
    let b = match v.get("ledger").and_then(|x| x.as_str()) {
        Some(h) => Ledger::read(&from_hex(h).map_err(e)?).ok_or("the file's `ledger` is not the leaves of a tree")?,
        None => Ledger::opened(),
    };
    if b.root() != reserve.root {
        return Err("REFUSED: the reserve's file has not the leaves of its tree of option rows (`ledger`): they are kept in the file each command writes of the reserve".into());
    }
    Ok(b)
}

/// As `adone`, with the ledger of the reserve it writes (where none is given, those of the file `--reserve`, if the
/// tree is as it was).
#[allow(clippy::too_many_arguments)]
fn adone_with(a: &Args, title: &str, b: &OBuilt, keys: &KeySet, net: Network, node: &mut N, lib: &[u8; 32], objs: &[PosObj], scripts: &[&'static str], ledger: Option<&Ledger>) -> R<()> {
    if a.has("partial") {
        return Err(format!("{title} is not written partly signed: give both keys here (--key twice)"));
    }
    // (The states of the objects it makes, in its payload: whoever reads the chain writes their files from it,
    // each held to the script of its output. `--no-publish`: not said; the files of this machine are all there is.)
    let mut b = b.clone();
    if b.tx.payload.is_empty() && !objs.is_empty() && !a.has("no-publish") {
        b.tx.payload = kpf_protocol::posobj::publish(objs);
    }
    // (A transaction bound to a time pays the node's estimate for it: docs/DESIGN-STEP3-OFFERED.md, "As built, part B".)
    let sg = match BOUND.with(|c| c.take()) {
        Some(bound) => crate::fees::sign_bound(a, node, b, keys, bound)?,
        None => b.sign(keys).map_err(e)?,
    };
    let submit = a.has("submit");
    let r = finish_signed(a, title, &sg, net, node, submit);
    if a.has("no-save") {
        return r;
    }
    asave(a, &sg.tx, !(submit && r.is_ok()), net, lib, objs, scripts, ledger)?;
    r
}

thread_local! {
    /// What the next transaction `adone` signs is bound to (`fees::Bound`): set by the command that builds it.
    static BOUND: std::cell::Cell<Option<crate::fees::Bound>> = const { std::cell::Cell::new(None) };
}

/// The next transaction signed is bound to `b` (see `fees`).
fn bound(b: crate::fees::Bound) {
    BOUND.with(|c| c.set(Some(b)));
}

/// How many of the positions' objects a folder holds: the files `chain_apply` and the commands wrote there, less
/// those gone to `spent/`.
pub(crate) fn chain_count(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir).map(|rd| rd.flatten().filter(|en| en.path().extension().and_then(|x| x.to_str()) == Some("json") && read_json(&en.path().display().to_string()).is_ok_and(|v| v.get("backed").is_some())).count()).unwrap_or(0)
}

/// What a transaction of the chain makes of a folder (docs 15.16): the files of the positions' objects it spends
/// go to `spent/`, and the file of each object it publishes is written, held to the script of an output under the
/// registry's id `rid` (a vault under an id of its own). A reserve written with its tree as it was keeps the leaves
/// of the file it spends. Returns a line for each.
pub(crate) fn chain_apply(dir: &std::path::Path, lib: &[u8; 32], rid: &[u8; 32], net: Network, id: kaspa_consensus_core::tx::TransactionId, daa: Option<u64>, tx: &kaspa_consensus_core::tx::Transaction) -> R<Vec<String>> {
    let mut lines = vec![];
    let mut ledger: Option<(Ledger, [u8; 32])> = None;
    let mut gone: Vec<PosObj> = vec![];
    // (Where an offered position and its note are spent: the position's place among the inputs, and what the note
    // held. A match pays the user at that place from the end, with what the note held: `KpfBidMatch`.)
    let (mut position_at, mut note_held): (Option<usize>, Option<u64>) = (None, None);
    if let Ok(rd) = std::fs::read_dir(dir) {
        for en in rd.flatten() {
            let path = en.path();
            if path.extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            let Ok(v) = read_json(&path.display().to_string()) else { continue };
            if v.get("backed").is_none() {
                continue;
            }
            let Ok(f) = ObjFile::from_json(&v) else { continue };
            if tx.inputs.iter().any(|i| i.previous_outpoint == f.op) {
                let was = v["backed"].as_str().and_then(|c| from_hex(c).ok()).and_then(|c| PosObj::decode(&c).ok());
                match &was {
                    Some(PosObj::Position(_)) => position_at = tx.inputs.iter().position(|i| i.previous_outpoint == f.op),
                    Some(PosObj::Offer(_)) => note_held = Some(f.amount),
                    _ => {}
                }
                gone.extend(was);
                if let (Some(h), Some(PosObj::Reserve(s))) = (v.get("ledger").and_then(|x| x.as_str()), v["backed"].as_str().and_then(|c| from_hex(c).ok()).and_then(|c| PosObj::decode(&c).ok())) {
                    ledger = from_hex(h).ok().and_then(|x| Ledger::read(&x)).map(|b| (b, s.root));
                }
                let spent = dir.join("spent");
                std::fs::create_dir_all(&spent).map_err(e)?;
                if let Some(name) = path.file_name() {
                    std::fs::rename(&path, spent.join(name)).map_err(e)?;
                    lines.push(format!("spent: {}", path.display()));
                }
            }
        }
    }
    let tag: String = id.to_string().chars().take(8).collect();
    let mut used = vec![];
    // (What the transaction made: each state its payload says, held to an output of it that has the state's
    // script, under the registry, with its least. A state no output has is nobody's object. Review T22, A4.)
    let mut made = vec![];
    for obj in kpf_protocol::posobj::published(&tx.payload) {
        let spk = tb::hash_spk(lib, &obj.hash());
        let Some(i) = (0..tx.outputs.len()).find(|i| !used.contains(i) && tx.outputs[*i].script_public_key == spk) else { continue };
        let under = tx.outputs[i].covenant.map(|c| c.covenant_id.as_bytes());
        if under != Some(*rid) && !(matches!(obj, PosObj::Vault(_)) && under.is_some()) {
            continue;
        }
        // (An output under its least is no object to go on with, and no file is written of it; it is still what
        // the transaction made: a bid whose last units are filled may hold less. Review T22, B7.)
        let whole = (tx.outputs[i].value as i64) >= obj.least_value();
        used.push(i);
        made.push((i, obj, whole));
    }
    // (A trade: an offer taken or a bid filled, said of the objects the transaction spent and of those it made.)
    let objs: Vec<PosObj> = made.iter().map(|(_, o, _)| o.clone()).collect();
    let paid = position_at.zip(note_held).and_then(|(j, held)| {
        let m = tx.outputs.len().checked_sub(1 + 4 * j)?;
        Some(tx.outputs.get(m)?.value as i128 - held as i128)
    });
    if let Some((market, price, units, scale, side, kind)) = trade_of(&gone, &objs, paid) {
        use std::io::Write;
        let line = serde_json::json!({ "daa": daa, "txid": id.to_string(), "market": market, "price": price.to_string(), "units": units, "scale": scale, "side": side, "kind": kind });
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("trades.jsonl")).map_err(e)?;
        writeln!(f, "{line}").map_err(e)?;
        lines.push(format!("trade: {side} {} unit(s) at {} KAS a unit ({kind})", crate::args::fmt_units(units as i128, scale as i128), fmt_kas(price)));
    }
    for (i, obj, whole) in made {
        if !whole {
            continue;
        }
        let mut v = file_of(id, daa, tx, i, pinned::kit().object(lib, &obj.hash()), net);
        v["kind"] = Value::from(obj.kind());
        v["backed"] = Value::from(to_hex(&obj.encode()));
        v["library"] = Value::from(to_hex(lib));
        v["state"] = Value::from(format!("{obj:?}"));
        if let (PosObj::Reserve(sh), Some((bk, root))) = (&obj, &ledger) {
            if sh.root == *root {
                v["ledger"] = Value::from(to_hex(&bk.bytes()));
            }
        }
        let p = dir.join(format!("{tag}-out{i}-{}.json", obj.kind().replace(' ', "-")));
        write_json(&p, &v)?;
        lines.push(format!("written: {}", p.display()));
    }
    Ok(lines)
}

/// The trade a transaction is, of the objects it spent (`gone`) and those it made (`made`: the states of its
/// payload that its outputs have, and no other: review T22, A4): an offered position
/// of one futures leg taken, whole or a part (at the offer's price a unit: docs 15.14), or such a position handed
/// to a bid, whole or a part (at the bid's price). The market, the price a unit in sompi, the units (of the leg's
/// scale), the scale, which way whoever acted went (an offered long taken is a purchase; a long handed to a bid a
/// sale), and what it was. `None`: no trade (an offer or a bid spent by its key, or anything else).
fn trade_of(gone: &[PosObj], made: &[PosObj], paid: Option<i128>) -> Option<(String, i128, i64, i64, &'static str, &'static str)> {
    let (long, short) = (kpf_protocol::state::LONG, kpf_protocol::state::SHORT);
    // (A bid filled: of the bid spent and of what the transaction publishes alone: the bid again, with the units
    // less, and the position in the bidder's hands, whose leg says the market and the direction.)
    if let Some(b) = gone.iter().find_map(|o| if let PosObj::Bid(b) = o { Some(b) } else { None }) {
        let left = made.iter().find_map(|m| if let PosObj::Bid(n) = m { Some(n.left) } else { None })?;
        let g = made.iter().find_map(|m| match m {
            PosObj::Position(y) if y.a_key == b.key && y.legs.len() == 1 && y.legs[0].dir == b.direction => Some(y.legs[0]),
            _ => None,
        })?;
        let units = b.left - left;
        if units <= 0 || units != g.size || g.scale <= 0 || (g.dir != long && g.dir != short) {
            return None;
        }
        let whole = !made.iter().any(|m| matches!(m, PosObj::Position(y) if y.a_key != b.key && y.legs.len() == 1 && y.legs[0].market == g.market));
        // (A match, docs 15.24: the bid matched an offered position, whose user was paid what it asked: the trade is
        // at the offer's price a unit, and what the bid's price is above it stays in the bid. Review T25, P5. A
        // whole position: at what the transaction paid its user (`paid`: its payment less what the note held),
        // which is what it asked where anyone sent the match and what the bid pays where the user did (`bid hit`).
        // Review T26, E.)
        let offered = gone.iter().find_map(|o| if let PosObj::Offer(o) = o { Some(o) } else { None });
        let position = gone.iter().find_map(|o| if let PosObj::Position(x) = o { Some(x) } else { None });
        let price = match (offered, position) {
            (Some(o), Some(x)) if o.position == x.hash() && x.legs.len() == 1 && x.legs[0].size > 0 => {
                let l = x.legs[0];
                let got = paid.filter(|p| whole && *p >= o.price as i128).unwrap_or(o.price as i128);
                let over = (got - x.a_margin as i128) * l.scale as i128 / l.size as i128;
                if l.dir == long { l.entry as i128 + over } else { l.entry as i128 - over }
            }
            _ => b.price as i128,
        };
        return Some((to_hex(&g.market), price, units, g.scale, if g.dir == long { "sell" } else { "buy" }, if whole { "fill" } else { "part" }));
    }
    let x = gone.iter().find_map(|o| if let PosObj::Position(x) = o { Some(x) } else { None })?;
    let [g] = x.legs.as_slice() else { return None };
    if (g.dir != long && g.dir != short) || g.size <= 0 || g.scale <= 0 {
        return None;
    }
    let market = to_hex(&g.market);
    if let Some(o) = gone.iter().find_map(|o| if let PosObj::Offer(o) = o { Some(o) } else { None }) {
        if o.position != x.hash() {
            return None;
        }
        let over = (o.price as i128 - x.a_margin as i128) * g.scale as i128 / g.size as i128;
        let unit = if g.dir == long { g.entry as i128 + over } else { g.entry as i128 - over };
        // (A part: the rest is the position the offer written again is of.)
        let rest = made.iter().find_map(|m| if let PosObj::Offer(n) = m { made.iter().find_map(|y| match y { PosObj::Position(r) if r.hash() == n.position => r.legs.first().map(|l| l.size), _ => None }) } else { None }).unwrap_or(0);
        // (The leg in other hands: a take hands it over. An offer and its position spent with no such position
        // made, by their user's own key, are no trade.)
        let sold = g.size - rest;
        if sold <= 0 || !made.iter().any(|m| matches!(m, PosObj::Position(y) if y.a_key != x.a_key && y.legs.len() == 1 && y.legs[0].market == g.market && y.legs[0].size == sold)) {
            return None;
        }
        return Some((market, unit, sold, g.scale, if g.dir == long { "buy" } else { "sell" }, if rest > 0 { "part" } else { "take" }));
    }
    let _ = market;
    None
}

/// `market candles`: the trades of the folder `--dir` (`trades.jsonl`, which `registry sync` and `registry read` write) of
/// the market `--market`, folded into candles of 1 minute, 5 minutes, 1 hour and 1 day, written as
/// `candles-1m.json` and the others in `--out` (default: the folder), with `trades.json`, the newest two hundred:
/// what `web/chart/index.html` reads. A candle: `t` (its beginning, unix milliseconds), `o`, `h`, `l`, `c` (KAS a
/// unit), `volume` (units), `quote_volume` (KAS), `trades`. A trade's time is counted back from the present by
/// its DAA score, ten a second: `--now-daa N` (the chain's score now: `kpf node daa`), `--now-ms` (default: the clock).
pub fn candles_cmd(a: &Args) -> R<()> {
    a.only(&["dir", "market", "now-daa", "now-ms", "out", "network"])?;
    let dir = std::path::PathBuf::from(a.need("dir")?);
    let out = a.get("out").map(std::path::PathBuf::from).unwrap_or_else(|| dir.clone());
    std::fs::create_dir_all(&out).map_err(e)?;
    let market = to_hex(&cmarket_from(a.need("market")?)?.0.id());
    let now_daa = a.need("now-daa")?.parse::<i128>().map_err(|_| "--now-daa is the chain's DAA score now".to_string())?;
    let now_ms = match a.get("now-ms") {
        Some(x) => x.parse::<i128>().map_err(|_| "--now-ms is a time in milliseconds".to_string())?,
        None => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(e)?.as_millis() as i128,
    };
    // (time ms, price sompi a unit, units, scale, the line)
    let mut trades: Vec<(i128, i128, i128, i128, Value)> = vec![];
    for line in std::fs::read_to_string(dir.join("trades.jsonl")).unwrap_or_default().lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        if v["market"] != market.as_str() {
            continue;
        }
        let (Some(daa), Some(price), Some(units), Some(scale)) = (v["daa"].as_i64(), v["price"].as_str().and_then(|x| x.parse::<i128>().ok()), v["units"].as_i64(), v["scale"].as_i64()) else { continue };
        if scale <= 0 || units <= 0 {
            continue;
        }
        trades.push((now_ms - (now_daa - daa as i128) * 100, price, units as i128, scale as i128, v));
    }
    trades.sort_by_key(|t| t.0);
    for (name, iv) in [("1m", 60_000i128), ("5m", 300_000), ("1h", 3_600_000), ("1d", 86_400_000)] {
        // (t, o, h, l, c, volume in units of the scale, quote in sompi, trades)
        let mut rows: Vec<(i128, i128, i128, i128, i128, i128, i128, i128, i128)> = vec![];
        for (ts, price, units, scale, _) in &trades {
            let t = ts.div_euclid(iv) * iv;
            let quote = units * price / scale;
            match rows.last_mut() {
                Some(r) if r.0 == t => {
                    r.2 = r.2.max(*price);
                    r.3 = r.3.min(*price);
                    r.4 = *price;
                    r.5 += units;
                    r.6 += quote;
                    r.7 += 1;
                }
                _ => rows.push((t, *price, *price, *price, *price, *units, quote, 1, *scale)),
            }
        }
        let list: Vec<Value> = rows.iter().map(|r| serde_json::json!({ "t": r.0 as i64, "o": fmt_kas(r.1), "h": fmt_kas(r.2), "l": fmt_kas(r.3), "c": fmt_kas(r.4), "volume": crate::args::fmt_units(r.5, r.8), "quote_volume": fmt_kas(r.6), "trades": r.7 as i64 })).collect();
        write_json(&out.join(format!("candles-{name}.json")), &Value::from(list))?;
        println!("candles-{name}.json: {} candle(s)", rows.len());
    }
    // (A trade is settled once its landing is `follow::SETTLE_DAA` deep: a reorganization can still undo the rest.)
    let settled = |v: &Value| v["daa"].as_i64().is_some_and(|d| now_daa - d as i128 >= crate::follow::SETTLE_DAA as i128);
    let newest: Vec<Value> = trades.iter().rev().take(200).map(|(ts, price, units, scale, v)| serde_json::json!({ "t": *ts as i64, "price": fmt_kas(*price), "units": crate::args::fmt_units(*units, *scale), "side": v["side"], "kind": v["kind"], "txid": v["txid"], "settled": settled(v) })).collect();
    write_json(&out.join("trades.json"), &Value::from(newest))?;
    println!("{} trade(s) of the market ({} settled: {} DAA deep or more at DAA {now_daa})", trades.len(), trades.iter().filter(|t| settled(&t.4)).count(), crate::follow::SETTLE_DAA);
    // (The market's options, where the folder is a bilateral registry's: its matches of series' orders and closes at the
    // day (`options.jsonl`) and its day notes (`listing.json`), the newest two hundred, in `options.json`: what the page's
    // table of options reads. docs/DESIGN-OPTIONS.md, decision 54.)
    let mut opts: Vec<(i128, Value)> = vec![];
    for line in std::fs::read_to_string(dir.join(crate::follow::OPTIONS)).unwrap_or_default().lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        if v["market"] != market.as_str() {
            continue;
        }
        let num = |k: &str| v[k].as_str().and_then(|x| x.parse::<i128>().ok());
        let (Some(daa), Some(price), Some(strike), Some(units), Some(scale)) = (v["daa"].as_i64(), num("price"), num("strike"), v["units"].as_i64(), v["scale"].as_i64()) else { continue };
        if scale <= 0 {
            continue;
        }
        let ts = now_ms - (now_daa - daa as i128) * 100;
        opts.push((ts, serde_json::json!({ "t": ts as i64, "kind": v["kind"], "type": v["type"], "strike": fmt_kas(strike), "day": v["day"], "price": fmt_kas(price), "units": crate::args::fmt_units(units as i128, scale as i128), "txid": v["txid"], "settled": settled(&v) })));
    }
    let listing = read_json(&dir.join(crate::bsync::LISTING).display().to_string()).unwrap_or(Value::Null);
    for n in listing["dayNotes"].as_array().into_iter().flatten().filter(|n| n["market"] == market.as_str()) {
        let (Some(daa), Some(price)) = (n["daa"].as_i64(), n["price"].as_str().and_then(|x| x.parse::<i128>().ok())) else { continue };
        let ts = now_ms - (now_daa - daa as i128) * 100;
        opts.push((ts, serde_json::json!({ "t": ts as i64, "kind": "day note", "type": Value::Null, "strike": Value::Null, "day": n["day"], "price": fmt_kas(price), "units": Value::Null, "txid": Value::Null, "settled": now_daa - daa as i128 >= crate::follow::SETTLE_DAA as i128 })));
    }
    opts.sort_by_key(|o| std::cmp::Reverse(o.0));
    let k = opts.len();
    write_json(&out.join("options.json"), &Value::from(opts.into_iter().take(200).map(|(_, v)| v).collect::<Vec<_>>()))?;
    println!("options.json: {k} line(s) of the market's options (matches of series' orders, closes at the day, day notes)");
    // (The committee's silence of the market, where the folder is a bilateral registry's (`silence.jsonl`, decision 186
    // of docs/DESIGN-SILENCE.md): each statement of no price, its answer, its void and its fallback close at the last
    // strike, the newest two hundred, in `silence.json`: what the page's table of the silence reads.)
    let mut quiet: Vec<(i128, Value)> = vec![];
    for line in std::fs::read_to_string(dir.join(crate::follow::SILENCE)).unwrap_or_default().lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let Some(daa) = v["daa"].as_i64() else { continue };
        if v["market"] != market.as_str() {
            continue;
        }
        let ts = now_ms - (now_daa - daa as i128) * 100;
        let bond = v["bond"].as_str().and_then(|x| x.parse::<i128>().ok()).map(fmt_kas);
        quiet.push((ts, serde_json::json!({ "t": ts as i64, "kind": v["kind"], "what": v["what"], "t0": v["t0"], "day": v["day"], "side": v["side"], "bond": bond, "appliesFrom": v["appliesFrom"], "txid": v["txid"], "settled": settled(&v) })));
    }
    quiet.sort_by_key(|o| std::cmp::Reverse(o.0));
    let k = quiet.len();
    write_json(&out.join("silence.json"), &Value::from(quiet.into_iter().take(200).map(|(_, v)| v).collect::<Vec<_>>()))?;
    println!("silence.json: {k} line(s) of the committee's silence of the market (statements of no price, their answers, voids and fallback closes)");
    Ok(())
}

/// `registry read`: the folder `--dir` after the transaction of the file `--tx` (as a command writes one: `…-tx.json`),
/// read as `registry sync` reads a transaction of the chain: the files of what it spends go to `spent/`, and the
/// file of each object it publishes, under the registry `--registry`, is written. `--daa N`: where it landed.
pub fn registry_read_cmd(a: &Args) -> R<()> {
    a.only(&["tx", "dir", "lib", "lib-unchecked", "registry", "daa", "network"])?;
    let net = network(a)?;
    let lib = lib_of(a)?;
    let rid = tb::registry_check(&crate::tcmds::tx_file(a.need("registry")?)?, &lib).map_err(e)?;
    let tx = crate::tcmds::tx_file(a.need("tx")?)?;
    let dir = std::path::PathBuf::from(a.need("dir")?);
    std::fs::create_dir_all(&dir).map_err(e)?;
    let daa = a.get("daa").map(|x| x.parse::<u64>().map_err(|_| "--daa is a DAA score".to_string())).transpose()?;
    for l in chain_apply(&dir, &lib, &rid, net, tx.id(), daa, &tx)? {
        println!("{l}");
    }
    Ok(())
}

/// The file in the folder `dir` of the reserve the file `given` is of (the same id), where the folder has one; else
/// the file given.
fn reserve_as_in(dir: &str, given: &str, known: Option<[u8; 32]>) -> String {
    let Some(want) = known.or_else(|| reserve_sid(given)) else { return given.to_string() };
    let Ok(rd) = std::fs::read_dir(dir) else { return given.to_string() };
    rd.flatten().map(|en| en.path().display().to_string()).filter(|p| p.ends_with(".json")).find(|p| reserve_sid(p) == Some(want)).unwrap_or_else(|| given.to_string())
}

/// The feed's log `f` (`--price-log`: lines of `{"t": milliseconds, "p": KAS}`, as `tools/feed` writes
/// `oracle.jsonl`), its last 5,000 readings: the time and the price of each. A statement says the price of its own
/// time; held to the price of now, a right one is disputed wherever the price moved since, and the bond lost: with
/// the log the loop holds it to the feed's reading of that time. A file that is not read is said and holds nothing.
fn price_log(f: &str) -> Vec<(i64, i64)> {
    price_rows(f).into_iter().map(|(t, p, _)| (t, p)).collect()
}

/// The readings of the feed's log that say a grid time of the chain's clock (`"tick": DAA`, as `tools/feed --tick`
/// writes them: docs 15.23): the price of each grid time. A statement of such a time is held to the reading of
/// that grid time and of no other: two readers of one grid time differ by when it reached them and by nothing else.
fn price_ticks(f: &str) -> std::collections::HashMap<i64, i64> {
    price_rows(f).into_iter().filter_map(|(_, p, tick)| tick.map(|k| (k, p))).collect()
}

fn price_rows(f: &str) -> Vec<(i64, i64, Option<i64>)> {
    let Ok(text) = std::fs::read_to_string(f) else {
        println!("keep: --price-log {f} is not read: a statement is held to the round's price");
        return vec![];
    };
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(5000)..]
        .iter()
        .filter_map(|line| {
            let v = serde_json::from_str::<Value>(line).ok()?;
            let t = v.get("t")?.as_i64()?;
            let ps = match v.get("p")? {
                Value::String(s) => s.clone(),
                x => x.to_string(),
            };
            let mut pa = Args::default();
            pa.set("price", &ps);
            price(&pa, "price").ok().filter(|p| *p > 0).map(|p| (t, p, v.get("tick").and_then(Value::as_i64)))
        })
        .collect()
}

/// The price of the file `f`, which whoever runs the loop keeps written: a number of KAS above zero, written no
/// longer than `age` seconds ago (0: of any age). A feed that stopped leaves its last price standing, and a loop
/// that acted on it would take and liquidate at a price of the past (review T22, A6).
fn price_file(f: &str, age: i64) -> R<String> {
    let s = std::fs::read_to_string(f).map_err(|x| format!("{f}: {x}"))?.trim().to_string();
    let mut pa = Args::default();
    pa.set("price", &s);
    if !price(&pa, "price").is_ok_and(|p| p > 0) {
        return Err(format!("{f}: `{s}` is no price (a number of KAS above zero)"));
    }
    if age > 0 {
        let old = std::fs::metadata(f).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map_or(i64::MAX, |x| x.as_secs() as i64);
        if old > age {
            return Err(format!("{f}: written {old} s ago, over --price-age {age}: a feed that stopped says nothing of the price now"));
        }
    }
    Ok(s)
}

/// The id of the reserve whose file `p` is, if it is a reserve's.
fn reserve_sid(p: &str) -> Option<[u8; 32]> {
    read_json(p).ok().and_then(|v| v["backed"].as_str().and_then(|c| from_hex(c).ok())).and_then(|c| PosObj::decode(&c).ok()).and_then(|o| if let PosObj::Reserve(s) = o { Some(s.sid) } else { None })
}

/// The position a watched statement is on: a reserve-backed position, or one an entry marked, whose legs are futures legs of
/// the market `m`, every one. Each row of such a statement says the price of a leg, held to the committee's.
fn watched<'a>(on: &'a Host, m: &[u8; 32]) -> Option<&'a Position> {
    let x = match on {
        Host::Position(x) if x.reserve.is_some() => x,
        Host::Marked(k) => &k.0,
        _ => return None,
    };
    (!x.legs.is_empty() && x.legs.iter().all(|g| g.market == *m && (g.dir == kpf_protocol::state::LONG || g.dir == kpf_protocol::state::SHORT))).then_some(x)
}

/// The point to dispute of a watched statement (`watched`), for whoever knows the committee's price to be within
/// `w_bps` of `p` (the round's): the price of the first row that is outside the tolerance of every price in that
/// reach. `None`: no row is, or the statement is not a watched one. Live run 25: the loop applied a close stated
/// 5 % from its own price, and its reserve paid for it.
fn off_price(on: &Host, said: &[u8], m: &[u8; 32], p: i64, w_bps: i64) -> Option<i64> {
    let x = watched(on, m)?;
    let rows = match on {
        Host::Marked(_) => kpf_protocol::backed::CEnterSaid::read(said)?.rows,
        _ => kpf_protocol::backed::CSaid::read(said)?.rows,
    };
    let (lo, hi) = (p - p / 10_000 * w_bps, p + p / 10_000 * w_bps);
    x.legs.iter().enumerate().find_map(|(i, l)| {
        let a = rows.get(i)?.a;
        ((a < lo || a > hi) && !kpf_protocol::thin::price_right_at(l, a, lo, x.t.g_bps) && !kpf_protocol::thin::price_right_at(l, a, hi, x.t.g_bps)).then_some(2 * i as i64 + 2)
    })
}

/// What a round of `executor run` does, by `--jobs` (docs 15.17).
const KEEP_DO: &[&str] = &["take", "void", "apply", "dispute", "answer", "lapse", "dismiss", "notes", "expire", "liquidate", "match"];
/// The jobs by kind: a keeper's (applies, voids, lapses and dismisses statements, applies ledger notes, expires
/// options) and a watcher's (disputes wrong statements and answers disputes).
const KEEPER_JOBS: &[&str] = &["apply", "void", "lapse", "dismiss", "notes", "expire"];
const WATCHER_JOBS: &[&str] = &["dispute", "answer"];

/// Whether the point `point` of a statement on `on` is one the tool computes (an end or a row; on a reserve the end or
/// one of its four rows): such a point is answered without a citation, and is wrong or right whatever the committee's
/// prices are. A point beyond a trace is a row's (it is answered right, as of nothing).
fn computed_point(on: &Host, said: &[u8], point: i64) -> bool {
    match on {
        Host::Reserve(_) => (0..=RESERVE_ROWS as i64).contains(&point),
        Host::Position(x) if x.reserve.is_some() => point == 0 || point % 2 == 1 || kpf_protocol::backed::CSaid::read(said).is_some_and(|s| (point as usize + 1) / 2 > s.rows.len()),
        Host::Marked(_) => point == 0 || point % 2 == 1 || kpf_protocol::backed::CEnterSaid::read(said).is_some_and(|s| (point as usize + 1) / 2 > s.rows.len()),
        Host::Position(_) => point == 0 || point % 2 == 1 || PosWithdraw::read(said).is_some_and(|t| (point as usize + 1) / 2 > t.rows.len()),
    }
}

/// The script that answers the computed point `point` of a statement of `kind` on `on` (as `statement answer` picks it).
fn answer_script(on: &Host, kind: i64, point: i64) -> &'static str {
    match on {
        Host::Reserve(_) if point == 0 && kind == kpf_protocol::reserve::KIND_CALL => "KpfResAnswerCall",
        Host::Reserve(_) if point == 0 => "KpfResAnswerWithdraw",
        Host::Reserve(_) => "KpfResAnswerRow",
        Host::Position(x) if x.reserve.is_some() && point == 0 => match kind {
            kpf_protocol::backed::KIND_C_SPLIT => "KpfBackedAnswerSplit",
            kpf_protocol::backed::KIND_C_MARK => "KpfBackedAnswerMark",
            kpf_protocol::backed::KIND_C_TOK_OUT | kpf_protocol::backed::KIND_C_TOK_SOLD => "KpfBackedAnswerTokenOut",
            _ => "KpfBackedAnswerWithdrawClose",
        },
        Host::Marked(_) if point == 0 => "KpfBackedAnswerOpenLeg",
        Host::Position(x) if x.reserve.is_some() => "KpfBackedAnswerRow",
        Host::Marked(_) => "KpfBackedAnswerRow",
        Host::Position(_) if point == 0 && kind == KIND_POSITION_WITHDRAW => "KpfStmtAnswerWithdraw",
        Host::Position(_) if point == 0 => "KpfStmtAnswerClose",
        Host::Position(_) => "KpfStmtAnswerRow",
    }
}

/// The first point of a statement that is wrong whatever the committee's prices are: its end or a row, rebuilt with
/// the prices it states itself, so that no price point is the one found (step 1: what a watch of the whole registry
/// disputes of any statement, docs/DESIGN-WHOLE.md Part 5). `None`: none is; or its rows are not one a leg and its
/// end is not found wrong (the tool rebuilds no more of it, and a trace that would panic the model is not read).
fn rebuilt_wrong(on: &Host, st: &Statement, said: &[u8]) -> Option<i64> {
    let run = || -> Option<i64> {
        let c: Vec<i64> = match on {
            Host::Reserve(_) => Draw::read(said)?.prices.iter().copied().collect(),
            Host::Position(x) if x.reserve.is_some() => {
                let s = kpf_protocol::backed::CSaid::read(said)?;
                if s.rows.len() != x.legs.len() {
                    return (x.c_end_judged(st.kind, &s, &st.stater_key, &st.outs, st.held, st.t0) == Some(false)).then_some(0);
                }
                s.rows.iter().map(|r| r.a).collect()
            }
            Host::Marked(m) => {
                let s = kpf_protocol::backed::CEnterSaid::read(said)?;
                if s.rows.len() != m.0.legs.len() {
                    return None;
                }
                s.rows.iter().map(|r| r.a).collect()
            }
            Host::Position(x) => {
                let tk = PosWithdraw::read(said)?;
                if tk.rows.len() != x.legs.len() {
                    return None;
                }
                tk.rows.iter().map(|r| r.a).collect()
            }
        };
        let p = wrong_point(on, st, said, &c).ok().flatten()?;
        computed_point(on, said, p).then_some(p)
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).ok().flatten()
}

/// A round of an Executor's housekeeping over its folder `dir`, under the reserve of the file `reserve_file` (docs
/// 15.17). Each is the command anyone runs by hand, with the funder's coins: a statement on a position of the reserve
/// that landed late is voided (`statement void`), one that stood its dispute period is applied (`statement apply`), a
/// disputed point nobody answered lapses (`statement lapse`), and a dispute that landed after the last time to
/// dispute is dismissed (`statement dismiss`); a note the registry holds is applied to the reserve
/// (`reserve apply-note`: one a round, each spends the reserve); with a price, a liquidation is stated on a reserve position that
/// is below its maintenance at it (`position liquidate`, of futures legs of the round's market: the liquidation fee is the
/// liquidator's; its bond is no more than `--bond-max`, and its time is the chain's as it is built). At most
/// `--acts` transactions a round (4). A statement on the reserve itself is its holder's to apply. The reserve is known
/// by `ident`, a file of it read once, and `sid`: its file as it stands (`reserve_file`) is asked for by a note alone, so
/// that a reserve under a statement stops nothing else (review T22, A5). A statement on a position of futures legs of
/// the round's market whose price is more than `--watch-bps` (200) from the round's is not applied by this loop,
/// and with `dispute` its price is disputed (a bond of no more than `--bond-max`): the reserve pays what a wrong
/// close takes.
/// Step 1 (docs/DESIGN-STEP1-HARDENING.md): with `dispute` it watches every statement of the registry in the folder,
/// on any position and any reserve, not only its own reserve's: one whose end or a row is wrong whatever the committee's
/// prices are (rebuilt with its own prices; also one that stands again, which a shield answered right) is disputed
/// at that point, as one whose price is beyond `--watch-bps` is on positions of the round's market. With `answer` a
/// disputed end or row of any statement of the registry is answered at once, the funder's own or another's (K1; a
/// shield of a right point is undone while its statement can still be disputed: Z7). A liquidation is stated only on a
/// position whose user or reserve's holder the funder is, and of a time of the members' grid.
/// What it does not do: answer a disputed PRICE (it asks a citation of the statement's time: by hand, `price write`
/// and `statement answer --price-note`), or apply a statement of another reserve.
fn exec_keep(a: &Args, dir: &str, ident: &PosLoaded, sid: [u8; 32], reserve_file: &str, price_now: Option<&str>, wanted: &[&str]) -> R<()> {
    let net = network(a)?;
    let mut node = connect(a)?;
    let now = if a.has("now") { int_or(a, "now", 0)? } else { daa_now(&mut node).map_err(|_| "the chain's time: --node URL (or --now DAA)".to_string())? };
    // (The clock's time of the chain's `now`: a statement's own time is so many DAA before it, ten a second.)
    let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |x| x.as_millis() as i64);
    let log = a.get("price-log").map(price_log).unwrap_or_default();
    let ticks = a.get("price-log").map(price_ticks).unwrap_or_default();
    let log_gap = int_or(a, "price-log-gap", 20)?;
    let mut files: Vec<(String, PosLoaded)> = aload_dir(dir, &mut node, net)?.into_iter().filter(|(_, l)| under(ident, l)).collect();
    let base = a.with_only(&["node", "network", "funder", "funding", "key", "fee-rate", "out-dir", "no-save", "submit", "no-publish", "daa"]);
    // (A holding fee past its end counts nothing more: said once a leg, in the round that first sees it ended. A
    // reserve whose equity, less the bounds of the fees it pays, is below its lower level at the round's price is
    // callable by anyone: said with the bounds' sum, and whether the price alone makes it so. docs/DESIGN-SWITCHES.md,
    // B.5; review T38b-4.)
    static ENDED_SAID: std::sync::Mutex<std::collections::BTreeSet<(String, i64)>> = std::sync::Mutex::new(std::collections::BTreeSet::new());
    let mut bounds: i128 = 0;
    for (name, l) in &files {
        if let PosObj::Position(x) = &l.obj {
            for g in x.legs.iter().filter(|g| x.reserve == Some(sid) && kpf_protocol::backed::fee_unit(g) != 0 && (g.dir == kpf_protocol::state::LONG || g.dir == kpf_protocol::state::SHORT)) {
                bounds += kpf_protocol::backed::fee_bound(g).unwrap_or(0) as i128;
                let end = kpf_protocol::backed::fee_end(g);
                if end <= now && ENDED_SAID.lock().map(|mut s| s.insert((name.clone(), end))).unwrap_or(true) {
                    println!("NOTE: {name}: a leg's holding fee ended at DAA {end} and counts nothing more; it is paid where the leg leaves, and the two sides sign a new entry to go on (said once)");
                }
            }
        }
    }
    if let (Some(pn), Some(mf)) = (price_now, a.get("market")) {
        let mut bb = base.clone();
        bb.set("reserve", reserve_file);
        if let (Ok((_, s)), Ok(p), Ok((m, ..))) = (reserve_of(&bb, &mut node, net), kas(pn), cmarket_from(mf)) {
            let mut prices = [0i64; RESERVE_ROWS];
            let mut one = true;
            for (i, r) in s.rows.iter().take(RESERVE_ROWS).enumerate() {
                if r.no_market() {
                    continue;
                }
                one &= r.key.market == m.id();
                prices[i] = p;
            }
            if one && s.called == 0 && s.call_due(prices) {
                let b = bounds.clamp(0, i64::MAX as i128) as i64;
                let why = if b == 0 {
                    "no fee it pays is bounded in its basis: the price alone makes it so".to_string()
                } else if s.basis.checked_sub(b).is_some_and(|basis| Reserve { basis, ..s }.call_due(prices)) {
                    format!("the bounds of the fees it pays, {} KAS in all of the folder's positions, are in its basis; without them it would be callable all the same: the price makes it so", fmt_kas(b as i128))
                } else {
                    format!("the bounds of the fees it pays, {} KAS in all of the folder's positions, are in its basis; without them it would not be callable at this price", fmt_kas(b as i128))
                };
                println!("NOTE: the reserve is callable at {} KAS: its equity is below its lower level; {why} (`reserve call`)", fmt_kas(p as i128));
            }
        }
    }
    // (With no node the copies of the scripts are files: `--scripts DIR`, a folder of them as a genesis writes them.)
    let copy = |b: &mut Args, name: &str| {
        if let Some(dir) = a.get("scripts") {
            let want = format!("-script-{name}.json");
            if let Some(f) = std::fs::read_dir(dir).ok().and_then(|rd| rd.flatten().map(|en| en.path().display().to_string()).find(|f| f.ends_with(&want))) {
                b.set("script", &f);
            }
        }
    };
    let acts = int_or(a, "acts", 4)?.max(1);
    let (mut done, mut noted) = (0, false);
    // (`expire`, docs 17.8j, X4: an option leg whose expiry leaf is in the reserve's ledger closes at its expiry
    // price (`leg expire`, anyone's). Until it does its position states nothing and nothing liquidates it: the loop
    // ends it the round it can be. The reserve and its ledger as they stand, read once; the rule says which leg.)
    let dated = if wanted.contains(&"expire") {
        let mut bb = base.clone();
        bb.set("reserve", reserve_file);
        reserve_of(&bb, &mut node, net).and_then(|(_, s)| books_of(&bb, "reserve", &s).map(|bk| (s, bk))).ok()
    } else {
        None
    };
    let ended = |x: &Position, value: i64, landed: i64| {
        let (s, bk) = dated.as_ref()?;
        (0..x.legs.len()).find(|k| kpf_protocol::thin::option_of(&x.legs[*k]).is_some() && s.day_end(bk, x, *k, value, landed).is_ok())
    };
    let of_reserve = |on: &Host| match on {
        Host::Position(x) => x.reserve == Some(sid),
        Host::Marked(m) => m.0.reserve == Some(sid),
        Host::Reserve(_) => false,
    };
    let m = match a.get("market") {
        Some(f) => Some(cmarket_from(f)?.0),
        None => None,
    };
    // (The round's price, read once: one that is no number states no liquidation, and stops nothing else. T22, A7.)
    let p_now = price_now.and_then(|ps| {
        let mut pa = Args::default();
        pa.set("price", ps);
        price(&pa, "price").ok().filter(|p| *p > 0).map(|p| (ps, p))
    });
    if wanted.contains(&"liquidate") && m.is_some() && p_now.is_none() {
        println!("keep: no price this round (a number of KAS above zero): no liquidation is stated");
    }
    let bond_max = if a.has("bond-max") { price(a, "bond-max")? } else { i64::MAX };
    let watch_bps = int_or(a, "watch-bps", 50)?;
    // (Whose the round's statements are: the funder's own are not watched. And whether a price was to be had.)
    let me = funding(a, net, &mut node).ok().map(|f| f.0);
    let priced = a.has("price") || a.has("price-file");
    // (The statements first: a dispute has its time, and the acts before it take theirs.)
    files.sort_by_key(|(_, l)| !matches!(l.obj, PosObj::Statement { .. }));
    for (path, l) in &files {
        if done >= acts {
            println!("keep: --acts {acts} transactions this round; the rest next round");
            break;
        }
        let landed = l.f.daa.unwrap_or(0) as i64;
        let mut b = base.clone();
        let (title, r): (&str, R<()>) = match &l.obj {
            PosObj::Statement { on, st, said } if landed > 0 && (of_reserve(on) || wanted.contains(&"dispute")) => {
                let mine = of_reserve(on);
                b.set("statement", path);
                // (A statement whose price is beyond `--watch-bps` of the round's, whatever the committee's is
                // within that reach: this loop does not apply it, and with `dispute` disputes its price while a
                // dispute still lands in time. Live run 25.)
                // (Not watched: the funder's own statement, and one that stands again, which was answered right or
                // whose dispute came late: to dispute it once more is to lose a bond a round. Review T22, B1.)
                let watch = watch_bps > 0 && me != Some(st.stater_key) && st.max_delay < kpf_protocol::thin::LATE_AGAIN;
                // (Held to the feed's reading of the statement's own time, where the log has one within
                // `--price-log-gap` seconds of it; to the round's price where it has none.)
                let at_ms = wall - (now - st.t0) * 100;
                // (A statement of a grid time: the feed's reading of it, where the log has it.)
                let ticked = ticks.get(&st.t0).copied();
                let logged = ticked.or_else(|| log.iter().min_by_key(|(t, _)| (t - at_ms).abs()).filter(|(t, _)| (t - at_ms).abs() <= log_gap * 1000).map(|x| x.1));
                let whose = if ticked.is_some() { "the feed's reading at its grid time" } else if logged.is_some() { "the feed's of its time" } else { "the round's" };
                let off = match (&m, logged.or(p_now.as_ref().map(|x| x.1))) {
                    (Some(m), Some(p)) if watch => off_price(on, said, &m.id(), p, watch_bps),
                    _ => None,
                };
                // (Step 1: wrong at its end or a row whatever the committee's prices are, rebuilt with its own: on
                // any position or reserve of the registry, standing again or not, and not the funder's own.)
                let rebuilt = if wanted.contains(&"dispute") && me != Some(st.stater_key) { rebuilt_wrong(on, st, said) } else { None };
                // (A round that was to have a price and has none applies no watched statement: B3.)
                let blind = watch && priced && p_now.is_none() && m.as_ref().is_some_and(|m| watched(on, &m.id()).is_some());
                let name = std::path::Path::new(path).file_name().and_then(|x| x.to_str()).unwrap_or(path);
                if !st.in_time(landed as u64) {
                    if !mine || !wanted.contains(&"void") { continue }
                    copy(&mut b, "KpfStmtVoid");
                    ("statement void", void_cmd(&b))
                } else if blind && rebuilt.is_none() {
                    if mine {
                        println!("keep: {name} is not applied by this loop: the round has no price to hold it to");
                    }
                    continue;
                } else if let Some(point) = rebuilt.or(off) {
                    let at = if a.has("now") { now } else { daa_now(&mut node).unwrap_or(i64::MAX) };
                    // (A hundred DAA are kept for the dispute to be built and to land: one that lands after the
                    // last time to dispute is dismissed, and its bond lost. B2.)
                    if !wanted.contains(&"dispute") || at.saturating_add(100) > st.last_dispute() || st.bond > bond_max {
                        // (A dispute's bond is the statement's. A close's and a mark's have in them the 5 KAS
                        // their note holds for its user: docs 15.21.)
                        let why = if wanted.contains(&"dispute") && st.bond > bond_max { format!(": its bond of {} KAS is over --bond-max", fmt_kas(st.bond as i128)) } else { String::new() };
                        let what = if rebuilt.is_some() { format!("is wrong at its point {point} whatever the committee's prices are (its end or a row, rebuilt)") } else { format!("states a price more than {watch_bps} basis points from {whose}") };
                        println!("keep: {name} {what}: this loop does not apply it{why} (`statement dispute --point {point}` while it can be disputed)");
                        continue;
                    }
                    b.set("point", &point.to_string());
                    copy(&mut b, "KpfStmtDisputeOpen");
                    ("statement dispute", dispute_cmd(&b))
                } else {
                    let age = if landed < st.last_dispute() { st.dispute_period } else { 0 };
                    if !mine || !wanted.contains(&"apply") || now < landed + age + 2 { continue }
                    copy(&mut b, kpf_protocol::split::apply_part(&st.outs.bytes()));
                    ("statement apply", apply_cmd(&b))
                }
            }
            PosObj::Pointed { on, q, said } if landed > 0 && (of_reserve(on) || wanted.contains(&"answer")) => {
                let mine = of_reserve(on);
                b.set("statement", path);
                let name = std::path::Path::new(path).file_name().and_then(|x| x.to_str()).unwrap_or(path);
                if landed > q.st.last_dispute() {
                    // (A dispute that landed after the last time to dispute neither lapses nor is answered: it is
                    // dismissed, at once. Review T22, A2.)
                    if !mine || !wanted.contains(&"dismiss") { continue }
                    copy(&mut b, "KpfStmtDisputeDismiss");
                    ("statement dismiss", dismiss_cmd(&b))
                } else if wanted.contains(&"answer") && computed_point(on, said, q.point) {
                    // (Step 1: a disputed end or row, of any statement of the registry, answered at once by the
                    // tool's own computation. Right, the statement stands again, while it can still be disputed (a
                    // shield of a right point undone: Z7); wrong, the object again, half the stater's bond to the
                    // funder. The funder's own statement is so answered (K1).)
                    copy(&mut b, answer_script(on, q.st.kind, q.point));
                    ("statement answer", answer_cmd(&b))
                } else {
                    if wanted.contains(&"answer") && me == Some(q.st.stater_key) && now < landed + q.st.dispute_period {
                        println!("keep: {name}, a statement of the funder's, is disputed at its price point {}: this loop answers no price (it asks a citation of DAA {}): by hand, `kpf price write --statement {path}` with the members' signed prices of that time, then `kpf statement answer --statement {path} --price-note NOTE --seed SEED --node URL`, before DAA {}, or it lapses and the bond is lost", q.point, q.st.t0, landed + q.st.dispute_period);
                    }
                    if !mine || !wanted.contains(&"lapse") || now < landed + q.st.dispute_period + 2 { continue }
                    copy(&mut b, "KpfStmtDisputeLapse");
                    ("statement lapse", lapse_cmd(&b))
                }
            }
            PosObj::Left(_) | PosObj::Liquidated { .. } | PosObj::Rest(_) | PosObj::Claim(_) | PosObj::Mark(_) | PosObj::Owed(_) | PosObj::Unentered(_) if wanted.contains(&"notes") && !noted => {
                b.set("reserve", reserve_file);
                b.set("ledger-note", path);
                // (The note's script is one of several: the command finds it in the folder itself. T27, 1.)
                if let Some(dir) = a.get("scripts") {
                    b.set("scripts", dir);
                }
                let r = reserve_apply_note_cmd(&b);
                noted = r.is_ok();
                ("reserve apply-note", r)
            }
            PosObj::Position(x) if !noted && x.reserve == Some(sid) && ended(x, l.f.amount as i64, landed).is_some() => {
                let k = ended(x, l.f.amount as i64, landed).unwrap_or(0);
                b.set("position", path);
                b.set("reserve", reserve_file);
                b.set("leg", &(k + 1).to_string());
                copy(&mut b, "KpfBackedExpireLeg");
                let r = leg_expire_cmd(&b);
                // (It spends the reserve: one a round, as a ledger note.)
                noted = r.is_ok();
                ("leg expire", r)
            }
            PosObj::Position(x) if wanted.contains(&"liquidate") && x.reserve == Some(sid) && !x.legs.is_empty() => {
                let (Some(m), Some((ps, p))) = (&m, &p_now) else { continue };
                if x.legs.iter().any(|g| g.market != m.id() || (g.dir != kpf_protocol::state::LONG && g.dir != kpf_protocol::state::SHORT)) { continue }
                // (The chain's time is asked again: the files read and the acts before this one took their seconds,
                // and a liquidation that lands outside the max delay of its time loses its bond. Review T22, A1.)
                let at = if a.has("now") {
                    now
                } else {
                    match daa_now(&mut node) {
                        Ok(n) => n,
                        Err(_) => continue,
                    }
                };
                let prices = vec![*p; x.legs.len()];
                // (Step 1: a liquidation is of a time of the members' grid, the last no later than ten DAA ago.)
                let t0 = (at - 10).div_euclid(GRID_DAA) * GRID_DAA;
                let Some((k, bond)) = (1..=x.legs.len() as i64).find_map(|k| x.c_state(kpf_protocol::backed::KIND_C_LIQUIDATE, 0, k, &prices, t0, l.f.amount as i64, [0; 32]).ok().map(|s| (k, s.0.bond))) else { continue };
                // (Step 1, the founder's decision 5: a liquidation on a reserve-backed position is its user's or its reserve's
                // holder's alone. Executors do not compete for it.)
                if me != Some(x.a_key) && me != Some(x.b_key) {
                    println!("keep: a liquidation on {} is due, and is stated by side A or by side B, its reserve's owner, alone: the funder is neither", std::path::Path::new(path).file_name().and_then(|x| x.to_str()).unwrap_or(path));
                    continue;
                }
                if bond > bond_max {
                    println!("keep: a liquidation on {} asks a bond of {} KAS, over --bond-max: not stated", std::path::Path::new(path).file_name().and_then(|x| x.to_str()).unwrap_or(path), fmt_kas(bond as i128));
                    continue;
                }
                b.set("position", path);
                b.set("prices", &vec![*ps; x.legs.len()].join(","));
                b.set("leg", &k.to_string());
                // (With a node the time is the command's own, of the moment it is built: a time of the grid.)
                if a.has("now") {
                    b.set("t0", &t0.to_string());
                }
                copy(&mut b, "KpfStmtState");
                ("position liquidate", liquidate_cmd(&b))
            }
            _ => continue,
        };
        match r {
            Ok(()) => {
                done += 1;
                println!("KEPT: {title} of {}", std::path::Path::new(path).file_name().and_then(|x| x.to_str()).unwrap_or(path));
                // (The copy of a script and the funder's coins are spent a moment: the node lists them again
                // once the transaction is in a block.)
                if a.has("submit") && a.has("node") {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                }
            }
            Err(x) => println!("keep: {title} of {} is not done: {x}", std::path::Path::new(path).file_name().and_then(|x| x.to_str()).unwrap_or(path)),
        }
    }
    // (Docs 15.24: an offer and a bid of the reserve that cross are matched. Each offered position against the bid that
    // pays most for it; the matches that leave the sender most first; a position and a bid once a round, for a
    // match spends both. The sender is the funder: what a match leaves it is its fee.)
    if wanted.contains(&"match") && done < acts {
        let mut pairs: Vec<(i64, i64, &String, &String, &String)> = vec![];
        for (opath, ol) in &files {
            let PosObj::Offer(o) = &ol.obj else { continue };
            let Some((apath, al, x)) = files.iter().find_map(|(p, l)| match &l.obj {
                PosObj::Position(x) if x.hash() == o.position && x.reserve == Some(sid) => Some((p, l, x)),
                _ => None,
            }) else {
                continue;
            };
            let landed = al.f.daa.unwrap_or(0) as i64;
            let best = files
                .iter()
                .filter_map(|(bpath, bl)| match &bl.obj {
                    // (The whole position, or where the bid takes fewer units than it has, a part of it.)
                    PosObj::Bid(bid) if bl.f.daa.is_some() => x
                        .met(bid, bl.f.amount as i64, o, landed, false)
                        .ok()
                        .map(|met| (met.fee, met.pay, bpath))
                        .or_else(|| x.met_part(bid, bl.f.amount as i64, o, landed).ok().map(|met| (met.fee, met.pay, bpath))),
                    _ => None,
                })
                .max_by_key(|t| (t.0, t.1));
            if let Some((fee, pay, bpath)) = best {
                pairs.push((fee, pay, apath, opath, bpath));
            }
        }
        pairs.sort_by_key(|t| std::cmp::Reverse((t.0, t.1)));
        // (What a match must leave whoever sends it: a match costs its sender the network's fee and what the
        // copy keeps, some 0.014 KAS, and anyone writes a bid and an offer that cross and pay nothing. Review
        // T24, K1.)
        let meet_min = if a.has("match-min") { price(a, "match-min")? } else { 2_000_000 };
        let mut used: Vec<&String> = vec![];
        for (fee, pay, apath, opath, bpath) in pairs {
            if done >= acts {
                println!("keep: --acts {acts} transactions this round; the rest next round");
                break;
            }
            // (A position and a bid once a round: a match spends both. Two notes of one state name one
            // position: review T24, K3.)
            if used.contains(&bpath) || used.contains(&apath) {
                continue;
            }
            let name = std::path::Path::new(apath).file_name().and_then(|x| x.to_str()).unwrap_or(apath);
            if fee < meet_min {
                println!("keep: match of {name} leaves whoever sends it {} KAS, below --match-min ({} KAS): not sent (its user or its bidder sends it)", fmt_kas(fee as i128), fmt_kas(meet_min as i128));
                continue;
            }
            let mut b = base.clone();
            b.set("position", apath);
            b.set("offer", opath);
            b.set("bid", bpath);
            // (With the scripts as files, the command finds the one its match needs in the folder: a match's,
            // a user's own (`KpfBidHitOffered`), or a part's. An operation a script: 1 December 2026.)
            if let Some(dir) = a.get("scripts") {
                b.set("scripts", dir);
            }
            match match_cmd(&b) {
                Ok(()) => {
                    done += 1;
                    used.push(bpath);
                    used.push(apath);
                    println!("KEPT: meet of {name} (the bid pays {} KAS for it; {} KAS to whoever sends)", fmt_kas(pay as i128), fmt_kas(fee as i128));
                    if a.has("submit") && a.has("node") {
                        std::thread::sleep(std::time::Duration::from_secs(3));
                    }
                }
                Err(x) => println!("keep: match of {name} is not done: {x}"),
            }
        }
    }
    if done == 0 {
        println!("keep: nothing to do this round");
    }
    Ok(())
}

/// `executor run`: an Executor's loop over the positions of the registry `--registry` (docs 15.16), its folder
/// `--dir`. Each round (`--every` seconds, 10 at least; `--rounds N` and it stops) the folder is brought to the
/// present from the chain (`registry sync`: the files of the positions, offers and bids that were published), and
/// a round of `offer sweep` runs over it: the price is read from the file `--price-file` (a number of KAS, which
/// whoever runs the loop keeps written) or is `--price`; `--take-max` is required. `--reserve FILE` says the reserve the
/// Executor serves (any file of it: the round uses the one the folder has now); another's reserve under the registry
/// is none of its business (review T21, Z5). Without `--submit` each round shows what it would send.
/// `--jobs LIST` (of take, void, apply, dispute, answer, lapse, dismiss, notes, expire, liquidate, match, or `all`; `take` alone where none is said): what a round
/// does besides, see `exec_keep`.
pub fn executor_run_cmd(a: &Args) -> R<()> {
    a.only(&["dir", "lib", "lib-unchecked", "registry", "registry-unchecked", "node", "network", "reserve", "market", "price", "price-file", "price-log", "price-log-gap", "spread-bps", "take-max", "script", "every", "rounds", "funder", "funding", "key", "fee-rate", "out-dir", "no-save", "submit", "daa", "from-now", "no-publish", "jobs", "acts", "now", "scripts", "bond-max", "price-age", "watch-bps", "match-min", "listen", "resync-daa"])?;
    let wanted: Vec<&str> = match a.get("jobs") {
        None => vec!["take"],
        Some("all") => KEEP_DO.to_vec(),
        Some(s) => s.split(',').map(str::trim).flat_map(|j| match j {
            "keep" => KEEPER_JOBS.to_vec(),
            "watch" => WATCHER_JOBS.to_vec(),
            j => vec![j],
        }).collect(),
    };
    if let Some(x) = wanted.iter().find(|x| !KEEP_DO.contains(x)) {
        return Err(format!("--jobs `{x}`: of {}, `keep` ({}), `watch` ({}), or `all`", KEEP_DO.join(", "), KEEPER_JOBS.join(", "), WATCHER_JOBS.join(", ")));
    }
    if wanted.contains(&"take") && !a.has("take-max") {
        return Err("REFUSED: --take-max KAS is required: the most a round pays for a position. No script holds an Executor to anything (docs 15.13)".into());
    }
    if (wanted.contains(&"liquidate") || wanted.contains(&"dispute")) && !a.has("bond-max") {
        return Err("REFUSED: --bond-max KAS is required with `liquidate` and with `dispute`: the most the bond of a liquidation or of a dispute is (a dispute's is the statement's: of a close or a mark, 5 KAS and the position's own, docs 15.21). A liquidation stated at a wrong price loses its bond, as a dispute answered right does, and no script holds an Executor to anything (docs 15.17)".into());
    }
    if wanted.contains(&"dispute") && !(a.has("market") && (a.has("price") || a.has("price-file"))) {
        return Err("REFUSED: `dispute` is of the statements on positions of a market, held to a price: --market FILE and --price KAS (or --price-file FILE)".into());
    }
    a.need("reserve").map_err(|_| "--reserve FILE is required: a file of the reserve this Executor serves (the folder has every reserve of the registry)".to_string())?;
    let every = int_or(a, "every", 10)?.max(10) as u64;
    let rounds = int_or(a, "rounds", 0)?;
    let dir = a.need("dir")?.to_string();
    // (Which reserve: read once. The file given may be the folder's own, which a round of this loop spends and the
    // folder then moves away. Live run 23.)
    let mut none: N = None;
    let ident = aload_at(a.need("reserve")?, &mut none, network(a)?).map_err(|x| format!("--reserve: {x}"))?;
    let sid = match &ident.obj {
        PosObj::Reserve(s) => s.sid,
        _ => return Err("--reserve FILE is a file of the reserve as it stood as a reserve (not one under a statement, or called)".into()),
    };
    let price_age = int_or(a, "price-age", 120)?;
    // (A loop that listens: a round where the registry or the funder's coins moved, and the slow round; docs/DESIGN-
    // STEP3-OFFERED.md, "Listening on one connection".)
    if a.has("listen") {
        if !a.has("node") {
            return Err("--listen listens to a node: give --node URL".into());
        }
        let mut node = crate::cmds::connect(a)?;
        let net = network(a)?;
        let funder = crate::cmds::funder_and_keys(a, false)?.map(|f| p2pk_address(&f.key, net));
        let resync = int_or(a, "resync-daa", crate::listen::RESYNC_DAA as i64)?.max(10) as u64;
        let sync_addrs: std::cell::RefCell<std::collections::BTreeSet<String>> = Default::default();
        let first = std::cell::Cell::new(true);
        let mut connect = || -> R<crate::node::Node<crate::node::WsTransport>> { crate::cmds::connect(a)?.ok_or_else(|| "no --node".to_string()) };
        let mut l = crate::listen::Listen { resync, rounds, connect: &mut connect, sleep: &crate::listen::sleep, load_file: Some(std::path::Path::new(&dir).join("node-load.txt")), folder: None };
        // (Review T37-11: with `liquidate`, a round at each time of the price grid, as the bilateral loop's; and a round
        // that failed is tried again soon, the registry read, the pause doubling from 5 to 40 DAA while it fails.)
        let again = std::cell::Cell::new(0u32);
        let reread = std::cell::Cell::new(false);
        let mut plan = |d: Option<u64>| {
            let mut p = crate::listen::Plan { sync: sync_addrs.borrow().clone(), coins: funder.iter().filter(|_| !a.has("funding")).cloned().collect(), ..Default::default() };
            if let Some(d) = d.filter(|_| wanted.contains(&"liquidate")) {
                let g = GRID_DAA as u64;
                p.deadlines.insert((d / g + 1) * g + 30);
            }
            p
        };
        let mut each = |_: &mut N, wake: &crate::listen::Wake| -> Vec<u64> {
            let mut failed = false;
            if wake.sync || wake.chain || reread.replace(false) {
                let mut s = a.with_only(&["dir", "lib", "lib-unchecked", "registry", "node", "network", "from-now"]);
                if !first.replace(false) {
                    s.unset("from-now");
                }
                match crate::xcmds::sync_read(&s) {
                    Ok(x) => *sync_addrs.borrow_mut() = x,
                    Err(x) => {
                        println!("the folder is not brought to the present: {x}");
                        failed = true;
                    }
                }
            }
            if let Err(x) = executor_round(a, &dir, &ident, sid, price_age, &wanted) {
                println!("the round: {x}");
                failed = true;
            }
            if !failed {
                again.set(0);
                return vec![];
            }
            let k = again.get();
            again.set(k.saturating_add(1));
            reread.set(true);
            let pause = (5u64 << k.min(8)).min(40);
            println!("the round did not finish: a round again in {pause} DAA, the registry read (the pause doubles to 40 DAA while it fails)");
            wake.daa.map(|d| vec![d + pause]).unwrap_or_default()
        };
        let r = crate::listen::run(&mut l, &mut node, &mut plan, &mut each);
        println!("{}", crate::node::load_line());
        return r.map(|_| ());
    }
    let mut n = 0;
    loop {
        n += 1;
        println!("== round {n}");
        if a.has("node") {
            let s = a.with_only(&["dir", "lib", "lib-unchecked", "registry", "node", "network", "from-now"]);
            if let Err(x) = crate::xcmds::sync_of(&s) {
                println!("the folder is not brought to the present: {x}");
            }
        }
        executor_round(a, &dir, &ident, sid, price_age, &wanted)?;
        if rounds > 0 && n >= rounds {
            if a.has("node") {
                println!("{}", crate::node::load_line());
            }
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_secs(every));
    }
}

/// The work of a round of `executor run` (reserve-backed) after its folder is brought to the present: the take, then the
/// house.
fn executor_round(a: &Args, dir: &str, ident: &PosLoaded, sid: [u8; 32], price_age: i64, wanted: &[&str]) -> R<()> {
    {
        let mut b = a.with_only(&["dir", "registry", "registry-unchecked", "node", "network", "market", "spread-bps", "take-max", "script", "scripts", "funder", "funding", "key", "fee-rate", "out-dir", "no-save", "submit", "daa", "no-publish"]);
        // (`--reserve FILE` says which reserve; the round uses the file of that reserve as the folder has it now, where
        // it has one. Review T21, Z5.)
        let reserve = reserve_as_in(dir, a.need("reserve")?, Some(sid));
        let price_now = match a.get("price-file") {
            Some(f) => price_file(f, price_age),
            None => a.need("price").map(str::to_string),
        };
        if wanted.contains(&"take") {
            match &price_now {
                Ok(p) => {
                    b.set("reserve", &reserve);
                    b.set("price", p);
                    if let Err(x) = offer_sweep_cmd(&b) {
                        println!("the round takes nothing: {x}");
                    }
                }
                Err(x) => println!("the round takes nothing: {x}"),
            }
        }
        // (The keeper's duties after the take: a ledger note applied spends the reserve, and a take is of the reserve as it stood.)
        if wanted.iter().any(|x| *x != "take") {
            if let Err(x) = exec_keep(a, dir, ident, sid, &reserve, price_now.as_deref().ok(), wanted) {
                println!("the round keeps no house: {x}");
            }
        }
    }
    Ok(())
}

/// The files of what the transaction `tx` made (under `dry-run/` where `dry`): see `adone`.
#[allow(clippy::too_many_arguments)]
fn asave(a: &Args, tx: &kaspa_consensus_core::tx::Transaction, dry: bool, net: Network, lib: &[u8; 32], objs: &[PosObj], scripts: &[&'static str], ledger: Option<&Ledger>) -> R<()> {
    let dir = out_dir(a, dry);
    let tag: String = tx.id().to_string().chars().take(8).collect();
    let mut made = vec![];
    let mut used = vec![];
    for (i, o) in tx.outputs.iter().enumerate() {
        let spk = &o.script_public_key;
        if let Some(n) = scripts.iter().find(|n| tb::script_spk(n).ok().as_ref() == Some(spk)) {
            made.push(Made::Script(i, n));
        } else if *spk == tb::object_spk(lib, &TObj::Anchor) {
            made.push(Made::Obj(i, TObj::Anchor));
        } else if let Some(k) = (0..objs.len()).find(|k| !used.contains(k) && tb::hash_spk(lib, &objs[*k].hash()) == *spk) {
            used.push(k);
            let obj = &objs[k];
            let mut v = file_of(tx.id(), None, &tx, i, pinned::kit().object(lib, &obj.hash()), net);
            v["kind"] = Value::from(obj.kind());
            v["backed"] = Value::from(to_hex(&obj.encode()));
            v["library"] = Value::from(to_hex(lib));
            v["state"] = Value::from(format!("{obj:?}"));
            if let PosObj::Reserve(sh) = obj {
                let kept = || a.get("reserve").and_then(|p| read_json(p).ok()).and_then(|f| f.get("ledger").and_then(|x| x.as_str()).and_then(|h| from_hex(h).ok())).and_then(|x| Ledger::read(&x));
                if let Some(bk) = ledger.cloned().or_else(kept).filter(|x| x.root() == sh.root) {
                    v["ledger"] = Value::from(to_hex(&bk.bytes()));
                }
            }
            let p = dir.join(format!("{tag}-out{i}-{}.json", obj.kind().replace(' ', "-")));
            write_json(&p, &v)?;
            println!("written: {}", p.display());
        }
    }
    write_made(&tx, &made, lib, net, &dir)?;
    if let Some(k) = (0..objs.len()).find(|k| !used.contains(k)) {
        println!("NOTE: no output of the transaction is the {} this command expected: no file of it is written", objs[k].kind());
    }
    Ok(())
}

/// The format of a partly signed transaction of a position (`--partial FILE`; `key sign` reads it).
pub const POSITION_PARTIAL: &str = "kpf-position-partial/1";

/// `adone` for a transaction that two users sign, which `--partial FILE` writes signed by the keys at hand only:
/// the other signs it on its own machine (`key sign`). `mk` builds the transaction with the keys it is given; `spent`
/// are the states of the objects it spends, which go into the file with those it makes: the co-signer's tool
/// holds each to the script of its input or output.
#[allow(clippy::too_many_arguments)]
fn adone_by(a: &Args, title: &str, mk: &dyn Fn(tb::Swap) -> R<OBuilt>, keys: &KeySet, net: Network, node: &mut N, lib: &[u8; 32], objs: &[PosObj], scripts: &[&'static str], spent: &[PosObj]) -> R<()> {
    let b = mk(&|k| k)?;
    let Some(path) = a.get("partial") else { return adone(a, title, &b, keys, net, node, lib, objs, scripts) };
    if a.has("submit") {
        return Err("--partial writes a transaction for its co-signer: it is not submitted here (drop --submit)".into());
    }
    let (part, size) = tb::sign_apart(&|f| mk(f).map_err(kpf_protocol::Error::Invalid), keys).map_err(e)?;
    println!("== {title} (partly signed)");
    println!("txid {}  bytes {size} when whole", part.tx.id());
    for (i, l) in part.input_labels.iter().enumerate() {
        let left = part.open.iter().find(|(j, _)| *j == i).map(|(_, k)| format!("   LEFT TO SIGN: {}", p2pk_address(k, net))).unwrap_or_default();
        println!("  in  {i}: {l} {} KAS{left}", fmt_kas(part.entries[i].amount as i128));
        for (_, _, k) in part.open_sigs.iter().filter(|(j, _, _)| *j == i) {
            println!("         WAITS FOR THE SIGNATURE OF {}", p2pk_address(k, net));
        }
    }
    for (i, l) in part.output_labels.iter().enumerate() {
        println!("  out {i}: {l} {} KAS", fmt_kas(part.tx.outputs[i].value as i128));
    }
    let v = serde_json::json!({
        "format": POSITION_PARTIAL,
        "title": title,
        "network": net.name(),
        "library": to_hex(lib),
        "partial": serde_json::to_value(&part).map_err(e)?,
        "states": spent.iter().chain(objs).map(|o| to_hex(&o.encode())).collect::<Vec<_>>(),
    });
    write_json(std::path::Path::new(path), &v)?;
    println!("written: {path}");
    println!("the signatures of the keys given here are in it, and hold only for this transaction. Give the file to whoever must still sign, who reads what it does and signs: `kpf key sign --tx {path} --lib GENESIS-tx.json --key KEY --node URL --submit` (the files of what it makes are written there)");
    println!("NOTE: whoever holds the file with the last signature sends it when it likes, for as long as every input is unspent: a transaction has no last day. To take your signature back, spend one of its inputs before it is sent: a coin of yours among them");
    Ok(())
}

/// `key sign` for a transaction of a position that `--partial` wrote: whoever must still sign reads what it does,
/// signs, and (when nothing is left open) sends it. What is printed is read from the transaction: every input and
/// output is a plain coin, a script of the library, or an object whose state the file gives and whose script that
/// state makes; anything else is refused. The inputs are looked up at the node: a signature covers the inputs'
/// outpoints and not what the file says they are.
pub fn cosign_cmd(a: &Args, v: &Value) -> R<()> {
    a.only(&["tx", "key", "node", "network", "submit", "out-dir", "no-save", "lib", "lib-unchecked", "inputs-unchecked", "out", "daa", "reserve"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let path = a.need("tx")?;
    if v["network"].as_str() != Some(net.name()) {
        return Err(format!("{path} is for the network {}, not {}", v["network"], net.name()));
    }
    let lib = lib_of(a)?;
    if v["library"].as_str() != Some(to_hex(&lib).as_str()) {
        return Err(format!("REFUSED: {path} is of the library {}, not the one --lib names. Nothing was signed", v["library"]));
    }
    let part: kpf_protocol::oracle_build::OPartial = serde_json::from_value(v["partial"].clone()).map_err(|x| format!("{path}: {x}"))?;
    part.check_signed().map_err(|x| format!("REFUSED: {x}"))?;
    let keys = crate::keys::keyset(&a.all("key"))?;
    let pool = v["states"].as_array().map(|l| l.iter().map(|x| from_hex(x.as_str().unwrap_or("")).map_err(e).and_then(|b| PosObj::decode(&b).map_err(|x| format!("{path}: {x}")))).collect::<R<Vec<PosObj>>>()).unwrap_or(Ok(vec![]))?;
    let script_at = |spk: &kaspa_consensus_core::tx::ScriptPublicKey| pinned::SCRIPTS.iter().copied().find(|n| tb::script_spk(n).ok().as_ref() == Some(spk));
    let object_at = |spk: &kaspa_consensus_core::tx::ScriptPublicKey| pool.iter().find(|o| tb::hash_spk(&lib, &o.hash()) == *spk);
    // (Of every kind that says a key: review T20, Y7.)
    let yours = |o: &PosObj| {
        let key = match o {
            PosObj::Position(x) => Some(x.a_key),
            PosObj::Marked(m) => Some(m.0.a_key),
            PosObj::Reserve(s) => Some(s.owner),
            PosObj::Left(n) | PosObj::Liquidated { note: n, .. } => Some(n.key),
            PosObj::Rest(n) => Some(n.key),
            PosObj::Mark(n) => Some(n.key),
            PosObj::VaultNote(n) => Some(n.key),
            PosObj::Unentered(n) => Some(n.key),
            PosObj::Claim(n) => Some(n.key),
            PosObj::Offer(n) => Some(n.key),
            PosObj::Bid(n) => Some(n.key),
            PosObj::Statement { st, .. } => Some(st.stater_key),
            PosObj::Pointed { q, .. } => Some(q.st.stater_key),
            PosObj::Owed(_) | PosObj::Called(_) | PosObj::Vault(_) => None,
        };
        if let Some(k) = key {
            println!("       {}", if keys.has(&k) { "its key is YOURS: what it holds or is owed is yours, and this transaction spends or writes it" } else { "its key is not yours" });
        }
    };
    println!("== cosign (the writer calls it {:?}; what follows is read from the transaction)", v["title"].as_str().unwrap_or(""));
    if part.tx.inputs.len() != part.entries.len() {
        return Err("REFUSED: the file's inputs and their UTXO entries do not match".into());
    }
    let (mut put_in, mut back) = (0u64, 0u64);
    let (mut ids, mut in_labels, mut out_labels) = (vec![], vec![], vec![]);
    for (i, en) in part.entries.iter().enumerate() {
        let spk = &en.script_public_key;
        let (open, waits) = (part.open.iter().any(|(j, _)| *j == i), part.open_sigs.iter().any(|(j, _, _)| *j == i));
        if let Some(k) = kpf_protocol::tx::p2pk_key(spk) {
            if en.covenant_id.is_some() || waits {
                return Err(format!("REFUSED: input {i} is a plain coin the file puts under a covenant id, or lists among the signatures a script waits for. Nothing was signed"));
            }
            let mine = keys.has(&k);
            if mine {
                put_in += en.amount;
            }
            println!("  in  {i}: {} KAS of {}{}", fmt_kas(en.amount as i128), p2pk_address(&k, net), match (open, mine) { (true, true) => "   YOU SIGN THIS", (true, false) => "   left to its owner", (false, true) => "   (yours)", _ => "" });
            in_labels.push(if mine { "yours".to_string() } else { "another's coin".to_string() });
            continue;
        }
        if open {
            return Err(format!("REFUSED: input {i} is left to a key and is not a plain coin of it. Nothing was signed"));
        }
        if let Some(name) = script_at(spk) {
            if en.covenant_id.map(|c| c.as_bytes()) != Some(lib) {
                return Err(format!("REFUSED: input {i} has the script {name} and is not under the library's id. Nothing was signed"));
            }
            println!("  in  {i}: the script {name} of the library, holding {} KAS", fmt_kas(en.amount as i128));
            for (_, _, k) in part.open_sigs.iter().filter(|(j, _, _)| *j == i) {
                println!("         it waits for the signature of {}{}", p2pk_address(k, net), if keys.has(k) { "   YOU SIGN THIS" } else { "" });
            }
            in_labels.push(format!("script {name}"));
            continue;
        }
        let Some(o) = object_at(spk) else {
            return Err(format!("REFUSED: input {i} is neither a plain coin, a script of the library, nor an object whose state the file gives. Nothing was signed"));
        };
        let Some(id) = en.covenant_id.filter(|_| !waits) else { return Err(format!("REFUSED: input {i} is a {} under no covenant id, or the file says it waits for a signature. Nothing was signed", o.kind())) };
        ids.push(id);
        println!("  in  {i}: {} KAS in an object under the id {id}:", fmt_kas(en.amount as i128));
        show(o, net);
        yours(o);
        in_labels.push(o.kind().to_string());
    }
    match &mut node {
        Some(n) => {
            let mut addrs: Vec<String> = part.entries.iter().filter_map(|en| kpf_protocol::network::spk_address(&en.script_public_key, net)).collect();
            addrs.sort();
            addrs.dedup();
            let list = n.utxos(&addrs)?;
            for (i, en) in part.entries.iter().enumerate() {
                let op = part.tx.inputs[i].previous_outpoint;
                let Some(u) = list.iter().find(|u| u.op == op && u.spk.as_ref() == Some(&en.script_public_key)) else {
                    return Err(format!("REFUSED: input {i} ({}:{}) is not at the node with the script the file gives it (spent, not yet in a block, or something else than the file says). Nothing was signed", op.transaction_id, op.index));
                };
                if u.amount != en.amount || u.covenant_id != en.covenant_id {
                    return Err(format!("REFUSED: input {i} is not at the node what the file says it is (its value or its covenant id). Nothing was signed"));
                }
            }
            println!("at the node: every input is there as the file says");
        }
        None if a.has("inputs-unchecked") => println!("WARNING: the inputs were NOT looked up (--inputs-unchecked). A signature holds for the outpoints, whatever they hold: if one is not the object shown above, you sign for what it is"),
        None => return Err("REFUSED: the inputs must be looked up at the node (--node URL): a signature holds for the outpoints, whatever they hold. Or --inputs-unchecked, if you know each outpoint. Nothing was signed".into()),
    }
    let (mut objs, mut names): (Vec<PosObj>, Vec<&'static str>) = (vec![], vec![]);
    for (i, o) in part.tx.outputs.iter().enumerate() {
        let spk = &o.script_public_key;
        if let Some(k) = kpf_protocol::tx::p2pk_key(spk) {
            if o.covenant.is_some() {
                return Err(format!("REFUSED: output {i} is a plain output under a covenant id. Nothing was signed"));
            }
            if keys.has(&k) {
                back += o.value;
            }
            println!("  out {i}: {} KAS to {}{}", fmt_kas(o.value as i128), p2pk_address(&k, net), if keys.has(&k) { "   (you)" } else { "" });
            out_labels.push(if keys.has(&k) { "to you".to_string() } else { "to another address".to_string() });
            continue;
        }
        if let Some(name) = script_at(spk) {
            if part.bound(i).map(|c| c.as_bytes()) != Some(lib) {
                return Err(format!("REFUSED: output {i} has the script {name} and does not go on under the library's id. Nothing was signed"));
            }
            println!("  out {i}: the script {name} goes on, holding {} KAS", fmt_kas(o.value as i128));
            names.push(name);
            out_labels.push(format!("script {name}"));
            continue;
        }
        let Some(obj) = object_at(spk) else {
            return Err(format!("REFUSED: output {i} ({} KAS) is neither a plain output, a script of the library, nor an object whose state the file gives: what is put there may never come out. Nothing was signed", fmt_kas(o.value as i128)));
        };
        if !part.bound(i).is_some_and(|c| ids.contains(&c)) {
            return Err(format!("REFUSED: output {i} is a {} that is not under the id of an object spent: no script of the family spends it. Nothing was signed", obj.kind()));
        }
        if (o.value as i64) < obj.least_value() {
            return Err(format!("REFUSED: output {i} is a {} that holds {} KAS and whose state says at least {}. Nothing was signed", obj.kind(), fmt_kas(o.value as i128), fmt_kas(obj.least_value() as i128)));
        }
        println!("  out {i}: {} KAS in an object:", fmt_kas(o.value as i128));
        show(obj, net);
        yours(obj);
        objs.push(obj.clone());
        out_labels.push(obj.kind().to_string());
    }
    println!("in plain coins you put in {} KAS and are paid {} KAS; what you hold in the objects is shown above, before and after", fmt_kas(put_in as i128), fmt_kas(back as i128));
    if !(part.open.iter().any(|(_, k)| keys.has(k)) || part.open_sigs.iter().any(|(_, _, k)| keys.has(k))) {
        return Err("nothing in this transaction waits for a key given with --key: nothing was signed".into());
    }
    let more = part.sign_more(&keys).map_err(e)?;
    if !more.open.is_empty() || !more.open_sigs.is_empty() {
        let left: Vec<String> = more.open.iter().map(|(_, k)| *k).chain(more.open_sigs.iter().map(|(_, _, k)| *k)).map(|k| p2pk_address(&k, net)).collect();
        if a.has("submit") {
            return Err(format!("signatures are still missing ({}): not sent. Drop --submit and give --out FILE for the file to pass on", left.join(", ")));
        }
        let out = a.get("out").ok_or_else(|| format!("signatures are still missing ({}): give --out FILE for the file to pass on", left.join(", ")))?;
        let mut w = v.clone();
        w["partial"] = serde_json::to_value(&more).map_err(e)?;
        write_json(std::path::Path::new(out), &w)?;
        println!("signed, and still to be signed by {}: written to {out}", left.join(", "));
        return Ok(());
    }
    let mut sg = more.finished().map_err(e)?;
    (sg.input_labels, sg.output_labels) = (in_labels, out_labels);
    let submit = a.has("submit");
    let r = finish_signed(a, "cosign", &sg, net, &mut node, submit);
    if !a.has("no-save") && r.is_ok() {
        asave(a, &sg.tx, !submit, net, &lib, &objs, &names, None)?;
    }
    r
}

/// `position hand-over`: the user of the reserve-backed position `--position` hands its side to the key `--to` (docs 15.1): the legs
/// stay at their entries, the coins stay, the reserve is not shown, and nothing waits. The taker (the funder) pays
/// the user `--price` KAS in the same transaction, which both sign: here (`--key` the other's), or the taker first
/// (`--partial FILE`, with its own key as `--key` and as `--funder`) and the user on its own machine (`kpf key sign
/// --tx FILE`: whoever signs last lands it, docs 15.1). The funder's first coin, or the
/// position's output, landed at or after the position's cooldown.
pub fn hand_over_cmd(a: &Args) -> R<()> {
    only(a, &["position", "to", "price", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, x) = position_of(a, &mut node, net)?;
    let to = crate::keys::party(a.need("to")?, net)?;
    let paid = price_or(a, "price", 0)?;
    let s = script_of(a, &l.lib, "KpfBackedHandOver", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (v, r) = (alive(&l, x.clone(), false)?, rate(a)?);
    let next = x.passed(to, v.daa as i64).map_err(e)?;
    let mk = |f: tb::Swap| tb::position_hand_over(&l.lib, &OLive { s: Position { a_key: f(x.a_key), ..x.clone() }, ..v }, &s, f(to), paid, Payer { funds: &tb::swap_funds(&fu, f), change_to: f(fk), rate: r }).map(|t| t.0).map_err(e);
    println!("handed to {}: its legs and its coins as they are; the taker pays its user {} KAS", p2pk_address(&to, net), fmt_kas(paid as i128));
    show(&PosObj::Position(next.clone()), net);
    adone_by(a, "position hand-over", &mk, &keys, net, &mut node, &l.lib, &[PosObj::Position(next)], &["KpfBackedHandOver"], &[PosObj::Position(x.clone())])
}

/// The least the tool writes an output under an id with (docs 15.21): 5 KAS. Such an output weighs 4 x 10^12 over
/// its value in sompi of a block's 500,000 (0.2 KAS, the scripts' least: two a block for the whole chain; 5 KAS:
/// 8,000). The scripts allow less, and `--small` writes it.
pub(crate) const HOLD: i64 = 500_000_000;

/// Refuses `what` holding less than `least`, unless `--small` is given.
pub(crate) fn holds(a: &Args, what: &str, v: i64, least: i64) -> R<()> {
    if v >= least || a.has("small") {
        return Ok(());
    }
    Err(format!(
        "REFUSED: {what} would hold {} KAS: the tool writes none under {} KAS, for an output under an id weighs 4 x 10^12 over its sompi of a block's 500,000 (this one {}). The scripts allow it: --small writes it all the same",
        fmt_kas(v as i128),
        fmt_kas(least as i128),
        if v > 0 { (4_000_000_000_000i128 / v as i128).to_string() } else { "more than a block".into() }
    ))
}

/// The two positions a part makes each hold the tool's least.
fn parts_hold(a: &Args, part: &Position, rest: &Position) -> R<()> {
    holds(a, "the part taken (take more units, or the whole)", part.a_margin, HOLD)?;
    holds(a, "what is left of the position (take fewer units, or the whole)", rest.a_margin, HOLD)
}

/// `offer place`: the user of the reserve-backed position `--position` offers it for `--price` KAS (docs 15.13): an order as
/// an object. The position goes on as it is (it is liquidated, called and stated on as any), with the note of the
/// offer beside it: whoever pays the price takes it (`offer take`). An offer has no last day: it
/// stands until it is taken, its position changes, or its note is spent (`offer cancel`). The user's key is `--key`
/// (or the funder's).
pub fn offer_place_cmd(a: &Args) -> R<()> {
    only(a, &["position", "price", "unit-price", "script", "now", "offer-coins"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, x) = position_of(a, &mut node, net)?;
    // (`--unit-price`: of a position of one futures leg, the price a unit the offer is on the book at: what is
    // asked is the position's coins and what the leg gained there. Docs 15.14.)
    let asked = if a.has("unit-price") {
        let [leg] = x.legs.as_slice() else { return Err("--unit-price is of a position of one leg: say what is asked for the position (--price)".into()) };
        // (Less what the leg owes for being held to now, which whoever takes it takes with it: docs 15.19. Of a leg
        // with a fee the time is needed: review T38b-3.)
        let owed = fee_known(leg, now_of(a, &mut node)?).ok_or("REFUSED: the leg carries a holding fee, and what it owes is counted at the present: give --now DAA or --node URL with --unit-price. Nothing is sent")? as i64;
        x.a_margin.checked_add(kpf_protocol::thin::leg_gain_at(leg, price(a, "unit-price")?)).and_then(|v| v.checked_sub(owed)).ok_or("beyond what is counted")?
    } else {
        price(a, "price")?
    };
    let s = script_of(a, &l.lib, "KpfOfferPlace", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    // (`--offer-coins KAS`: what the offer's note holds, 5 KAS where none is said. It is the user's own: whoever takes
    // the position pays it back with the price, and `offer cancel` returns it. A note of 0.2 KAS is two fifths of a
    // block's room; one of 5 KAS a sixtieth. Docs 15.21.)
    let held = price_or(a, "offer-coins", HOLD)?;
    let (b, next, offer) = tb::offer_place_holding(&l.lib, &alive(&l, x, false)?, &s, asked, held, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("offered for {} KAS: taken from the time {} by whoever pays it (its note holds {} KAS of its user's, paid back with the price)", fmt_kas(offer.price as i128), next.cooldown, fmt_kas(held as i128));
    adone(a, "offer place", &b, &keys, net, &mut node, &l.lib, &[PosObj::Position(next), PosObj::Offer(offer)], &["KpfOfferPlace"])
}

/// Whether the object of the file `o` stands under the covenant id the reserve's file `s` stands under (the id of
/// their registry), in one library.
fn under(s: &PosLoaded, o: &PosLoaded) -> bool {
    s.lib == o.lib && s.f.covenant_id != Default::default() && s.f.covenant_id == o.f.covenant_id
}

/// The reserve's file is of a registry the taker checked (`--registry REGISTRY-tx.json`: its genesis wrote anchors of
/// this library and nothing else under its id), or says it looked itself (`--registry-unchecked`). A file's id is
/// what the file says: three files under an id of their writer's own agree with each other. Review T20, Y10.
fn registry_holds(a: &Args, s: &PosLoaded) -> R<()> {
    match a.get("registry") {
        Some(p) => {
            if tb::registry_check(&crate::tcmds::tx_file(p)?, &s.lib).map_err(|x| format!("{p}: {x}"))? != s.f.covenant_id.as_bytes() {
                return Err("REFUSED: the reserve's file is not under the id of the registry --registry begins. Nothing is taken".into());
            }
            Ok(())
        }
        None if a.has("registry-unchecked") => {
            println!("WARNING: the registry the reserve's file is under was NOT checked (--registry-unchecked)");
            Ok(())
        }
        None => Err("REFUSED: give --registry REGISTRY-tx.json, the registry the reserve is of (or --registry-unchecked, if you checked it yourself): a reserve's file under an id of its writer's own is no reserve. Nothing is taken".into()),
    }
}

/// The note of an offer of the file `--offer`.
fn offer_of(a: &Args, node: &mut N, net: Network) -> R<(PosLoaded, kpf_protocol::backed::Offer)> {
    let l = aload(a, "offer", node, net)?;
    match l.obj {
        PosObj::Offer(o) => Ok((l, o)),
        ref o => Err(format!("--offer is a {}, not the note of an offer", o.kind())),
    }
}

/// `offer take`: the funder takes the position `--position` that the offer `--offer` is of: it pays the position's
/// user the offer's price (and what the note held) and has the position, its legs and its coins as they are. The
/// funder's first coin landed at or after the position's time. What the position is worth, and what its reserve is
/// good for, is the taker's to judge (docs 15.1): no script reads a price. `--reserve FILE` is the reserve the taker
/// knows: the position is its reserve's, under its id, and it is not called (or `--reserve-unchecked`).
pub fn offer_take_cmd(a: &Args) -> R<()> {
    only(a, &["small", "position", "offer", "script", "scripts", "reserve", "reserve-unchecked", "registry", "registry-unchecked", "units"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, x) = position_of(a, &mut node, net)?;
    let (ol, o) = offer_of(a, &mut node, net)?;
    if ol.lib != l.lib {
        return Err("--offer is of another library than the position".into());
    }
    if a.has("reserve") {
        let (ls, reserve) = reserve_of(a, &mut node, net)?;
        registry_holds(a, &ls)?;
        if x.reserve != Some(reserve.sid) || !under(&ls, &l) || !under(&ls, &ol) || reserve.called != 0 {
            return Err("REFUSED: the position is not of the reserve --reserve (its id in the position, and the id its output and the note's stand under), or the reserve is called. Nothing is taken".into());
        }
    } else if a.has("reserve-unchecked") {
        println!("WARNING: the position's reserve was NOT looked at (--reserve-unchecked): a position under an id no registry of yours began is worth nothing");
    } else {
        return Err("REFUSED: give --reserve FILE, the file of the reserve the position is under (or --reserve-unchecked, if you looked yourself): a position says its reserve's id in its own state, and anyone writes one under an id of their own. Nothing is taken".into());
    }
    // (The whole position is the script `KpfOfferTake`'s, a part of it (`--units`) the script `KpfOfferTakePart`'s.)
    let name = if a.has("units") { "KpfOfferTakePart" } else { "KpfOfferTake" };
    let s = script_in(a, &l.lib, name, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    // (`--units N`: a part of it, whole units and fewer than all: its coins and its price in their proportion.
    // The rest stays its user's, offered for the rest.)
    if a.has("units") {
        let scale = x.legs.first().map_or(1, |g| g.scale);
        let units = int_or(a, "units", 0)?.checked_mul(scale).ok_or("--units is beyond what is counted")?;
        let (b, part, rest, note, paid) = tb::offer_take_part(&l.lib, &alive(&l, x, false)?, &alive(&ol, o, false)?, &s, units, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
        parts_hold(a, &part, &rest)?;
        println!("{} unit(s) of it taken for {} KAS, paid to its user {}; the rest stays offered for {} KAS", crate::args::fmt_units(units as i128, scale as i128), fmt_kas(paid as i128), p2pk_address(&o.key, net), fmt_kas(note.price as i128));
        show(&PosObj::Position(part.clone()), net);
        return adone(a, "offer take", &b, &keys, net, &mut node, &l.lib, &[PosObj::Position(part), PosObj::Position(rest), PosObj::Offer(note)], &[name]);
    }
    let (b, next) = tb::offer_take(&l.lib, &alive(&l, x, false)?, &alive(&ol, o, false)?, &s, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("taken for {} KAS, paid to its user {}", fmt_kas(o.price as i128), p2pk_address(&o.key, net));
    show(&PosObj::Position(next.clone()), net);
    adone(a, "offer take", &b, &keys, net, &mut node, &l.lib, &[PosObj::Position(next)], &[name])
}

/// `offer cancel`: the key of the offer `--offer` (the funder, or `--key`) spends its note: the offer is cancelled,
/// or its position changed and the note is of none.
pub fn offer_cancel_cmd(a: &Args) -> R<()> {
    only(a, &["offer", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (ol, o) = offer_of(a, &mut node, net)?;
    let s = script_of(a, &ol.lib, "KpfOfferCancel", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let b = tb::offer_cancel(&ol.lib, &alive(&ol, o, false)?, &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the offer is spent: nobody takes the position by it");
    adone(a, "offer cancel", &b, &keys, net, &mut node, &ol.lib, &[], &["KpfOfferCancel"])
}

/// `offer sweep`: one round of an Executor over the offers in the folder `--dir` (docs 15.13): the files of the
/// notes of offers and of the positions they are of, under the reserve `--reserve`. A position of futures legs of the
/// market `--market` is valued at the price `--price` (its coins and what its legs gained there); the offer that
/// leaves the most, among those whose price is at or below that value less `--spread-bps` (default 100), is taken
/// by the funder: one a round. `--take-max` KAS is required, the most the round pays: no script holds an Executor
/// to anything, and what it takes is its own risk (as `legacy exec-run --do take` of the thin position family). Nothing is
/// taken under a reserve that is called, or that a call is due on at this price (docs 15.1, N2: the tool looks at
/// the reserve's level; what every position under it would be paid if all closed now, it does not compute). Without
/// `--submit` the round shows what it would send.
pub fn offer_sweep_cmd(a: &Args) -> R<()> {
    only(a, &["dir", "reserve", "market", "price", "spread-bps", "take-max", "script", "scripts", "registry", "registry-unchecked", "now"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    if !a.has("take-max") {
        return Err("REFUSED: --take-max KAS is required: the most this round pays for a position. No script holds an Executor to anything (docs 15.13)".into());
    }
    let (cap, p, spread) = (price(a, "take-max")?, price(a, "price")?, int_or(a, "spread-bps", 100)?);
    let (ls, reserve) = reserve_of(a, &mut node, net)?;
    registry_holds(a, &ls)?;
    let m = cmarket_from(a.need("market")?)?.0;
    let mut prices = [0i64; RESERVE_ROWS];
    for (i, r) in reserve.rows.iter().take(RESERVE_ROWS).enumerate() {
        if r.no_market() {
            continue;
        }
        if r.key.market != m.id() {
            return Err("the reserve has a row of another market: this round values positions of one market (--market, --price)".into());
        }
        prices[i] = p;
    }
    if reserve.called != 0 || reserve.call_due(prices) {
        return Err("REFUSED: the reserve is called, or a call is due on it at this price: a position under it is paid at a share (docs 15.1). Nothing is taken".into());
    }
    let dir = a.need("dir")?;
    let loaded: Vec<PosLoaded> = aload_dir(dir, &mut node, net)?.into_iter().map(|x| x.1).filter(|l| l.lib == ls.lib).collect();
    let now = now_of(a, &mut node)?;
    // Each offer: the position it is of, what the position is worth here, and what taking it leaves.
    let mut found = vec![];
    for ol in &loaded {
        let PosObj::Offer(o) = &ol.obj else { continue };
        let name = &to_hex(&o.position)[..8];
        let Some((al, x)) = loaded.iter().find_map(|l| match &l.obj {
            PosObj::Position(x) if x.hash() == o.position => Some((l, x)),
            _ => None,
        }) else {
            println!("offer of the position {name}: the position as the note says it is not in the folder (taken, changed, or its file not given)");
            continue;
        };
        if x.reserve != Some(reserve.sid) || o.sid != reserve.sid {
            println!("offer of the position {name}: of another reserve than --reserve");
            continue;
        }
        // (A position says its reserve's id in its own state, which anyone writes: the objects are the reserve's where
        // they stand under the id its file stands under. Review T20, Y5.)
        if !under(&ls, al) || !under(&ls, ol) {
            println!("offer of the position {name}: REFUSED: the position or the note is not under the id of the reserve's file: no script of this reserve's registry wrote it");
            continue;
        }
        if x.legs.iter().any(|l| l.market != m.id() || (l.dir != kpf_protocol::state::LONG && l.dir != kpf_protocol::state::SHORT)) {
            println!("offer of the position {name}: not valued (a leg of another market, an option or a token leg)");
            continue;
        }
        // (Less what its legs owe for being held to now: whoever takes the position takes that. Docs 15.19. Not valued
        // where a leg has a fee and no time is said: review T38b-3.)
        let Some(owed) = x.legs.iter().map(|l| fee_known(l, now)).sum::<Option<i128>>() else {
            println!("offer of the position {name}: not valued: a leg carries a holding fee, and what it owes is counted at the present (--now DAA or --node URL)");
            continue;
        };
        let worth = x.a_margin as i128 + x.legs.iter().map(|l| kpf_protocol::thin::leg_gain_at(l, p) as i128).sum::<i128>() - owed;
        let bid = worth * (10_000 - spread as i128) / 10_000;
        if owed > 0 {
            println!("offer of the position {name}: its legs owe {} KAS for being held to now", fmt_kas(owed));
        } else if owed < 0 {
            println!("offer of the position {name}: its legs are owed {} KAS for being held to now", fmt_kas(-owed));
        }
        println!("offer of the position {name}: {} KAS asked; worth {} KAS at {} ({} leg(s), {} KAS of coins); this round pays {} at most", fmt_kas(o.price as i128), fmt_kas(worth), fmt_kas(p as i128), x.legs.len(), fmt_kas(x.a_margin as i128), fmt_kas(bid.max(0)));
        if (o.price as i128) <= bid {
            found.push((worth - o.price as i128, ol, al, *o, x.clone()));
        }
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    // (A round with nothing to take asks for no script and no coin.)
    if found.is_empty() {
        println!("nothing is taken this round");
        return Ok(());
    }
    let s = script_in(a, &ls.lib, "KpfOfferTake", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    for (left, ol, al, o, x) in found {
        let name = &to_hex(&o.position)[..8];
        if o.price > cap {
            println!("offer of the position {name}: {} KAS is above --take-max: not taken", fmt_kas(o.price as i128));
            continue;
        }
        match tb::offer_take(&ls.lib, &alive(al, x, false)?, &alive(ol, o, false)?, &s, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }) {
            Ok((b, next)) => {
                println!("TAKEN: the position {name} for {} KAS, which leaves {} KAS at this price", fmt_kas(o.price as i128), fmt_kas(left));
                let r = adone(a, "offer sweep", &b, &keys, net, &mut node, &ls.lib, &[PosObj::Position(next)], &["KpfOfferTake"]);
                // (The funder's coins are spent a moment: what a loop does next has them once the node lists them.)
                if r.is_ok() && a.has("submit") && a.has("node") {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                }
                return r;
            }
            Err(x) => println!("offer of the position {name}: not taken: {x}"),
        }
    }
    println!("nothing is taken this round");
    Ok(())
}

/// `bid place`: the funder opens a bid (docs 15.14): coins that wait for positions of one futures leg of the market
/// `--market` under the reserve `--reserve`, of `--direction` (long or short), `--units` in all, at the price a unit
/// `--price`. Whoever hands such a position over (`bid hit`) is paid its coins and what its leg gained at that
/// price, out of the `--coins` KAS the bid holds. `--coins-a-unit`: the most coins a unit a position may hold
/// (default: half the price). `--floor-a-unit`: the least a position must be worth a unit at the price (default:
/// nothing). Through an anchor of the reserve's registry (`--anchor`). The bid is in the funder's key, which has
/// every position it takes and spends it (`bid cancel`). On the book a bid for longs is a bid, and one for shorts an
/// ask.
pub fn bid_place_cmd(a: &Args) -> R<()> {
    only(a, &["small", "reserve", "market", "direction", "price", "units", "coins", "coins-a-unit", "floor-a-unit", "fee-bps", "fee-a-unit", "fee-days", "fee-upto", "now", "anchor", "script", "registry", "registry-unchecked"])?;
    // (docs/DESIGN-SWITCHES.md, B.5, item 9: the most a leg's fee the bid takes, as its bidder pays it, is `--fee-bps N`,
    // turned to a unit's at the bid's price and rounded toward nothing, or exactly `--fee-a-unit KAS`; below nothing,
    // the least the bidder is paid.)
    if a.has("fee-bps") && a.has("fee-a-unit") {
        return Err("--fee-bps N or --fee-a-unit KAS: the most fee once".into());
    }
    let fee_most = crate::entrance::fee_bps_backed(a)?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, reserve) = reserve_of(a, &mut node, net)?;
    let m = cmarket_from(a.need("market")?)?.0;
    let way = match a.need("direction")? {
        "long" => kpf_protocol::state::LONG,
        "short" => kpf_protocol::state::SHORT,
        _ => return Err("--direction is long or short: the leg of the positions the bid takes".into()),
    };
    let leg = XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: m.p.scale, dir: way, entry: 1 };
    let p = price(a, "price")?;
    // (A bid no fill can meet is refused here: review T21, Z3.)
    let whole = int_or(a, "units", 0)?;
    let most = p.max(price_or(a, "coins-a-unit", p / 2)?).max(price_or(a, "floor-a-unit", 0)?);
    if p > m.p.price_max || whole <= 0 || whole.checked_mul(most).is_none() {
        return Err("REFUSED: the bid's price is above the market's limit, or it has no unit, or its numbers by its units are beyond what is counted: no position would fill it".into());
    }
    let anchor = anchor_of(a, &l.lib, &mut node, net)?;
    if anchor.id.is_none() || anchor.id != (l.f.covenant_id != Default::default()).then_some(l.f.covenant_id) {
        return Err("REFUSED: --anchor is not of the registry the reserve's file stands under: a bid under another id takes no account of this reserve".into());
    }
    let s = script_of(a, &l.lib, "KpfBidPlace", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    // (The fee, docs 15.19: the most a leg's fee a unit a day the bid takes (`--fee-bps N` or `--fee-a-unit KAS`; none:
    // a leg with no fee alone), and the time a fill counts the leg's fee to: `--fee-upto DAA`, or `--fee-days N` from
    // now (one, where a fee is taken). A bid left standing beyond that time pays for a fee it did not count.)
    let fmax = match fee_most {
        Some(h) => crate::entrance::fee_unit_at(p, h),
        None => price_or(a, "fee-a-unit", 0)?,
    };
    if fmax < 0 {
        println!("the bid takes only a leg whose fee the side behind the reserve pays its bidder, {} KAS a unit a day at the least", fmt_kas(-fmax as i128));
    }
    let upto = if a.has("fee-upto") {
        int_or(a, "fee-upto", 0)?
    } else if fmax != 0 {
        let now = now_of(a, &mut node)?.ok_or("--fee-upto DAA is the time the bid's fills count a leg's fee to (or --node URL: --fee-days from the chain's time, one where none is said)")?;
        now + int_or(a, "fee-days", 1)?.max(0) * 1_000 * kpf_protocol::backed::FEE_TICK
    } else {
        0
    };
    let bid = kpf_protocol::backed::Bid {
        sid: reserve.sid,
        key: fk,
        tpl: kpf_protocol::backed::Bid::template(&reserve.terms(), &leg),
        direction: way,
        price: p,
        left: int_or(a, "units", 0)?.checked_mul(m.p.scale).ok_or("--units is beyond what is counted")?,
        cmax: price_or(a, "coins-a-unit", p / 2)?,
        floor: price_or(a, "floor-a-unit", 0)?,
        fmax,
        upto,
    };
    holds(a, "a bid (it holds twice the least, for what is left of it after a part is filled stands too)", price(a, "coins")?, 2 * HOLD)?;
    let b = tb::bid_place(&l.lib, &anchor, &s, &bid, price(a, "coins")? as u64, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    show(&PosObj::Bid(bid), net);
    adone(a, "bid place", &b, &keys, net, &mut node, &l.lib, &[PosObj::Bid(bid)], &["KpfBidPlace"])
}

/// The bid of the file `--bid`.
fn bid_of(a: &Args, node: &mut N, net: Network) -> R<(PosLoaded, kpf_protocol::backed::Bid)> {
    let l = aload(a, "bid", node, net)?;
    match l.obj {
        PosObj::Bid(b) => Ok((l, b)),
        ref o => Err(format!("--bid is a {}, not a bid", o.kind())),
    }
}

/// `bid hit`: the user (the funder) of the position `--position`, of one futures leg, hands it to the bid `--bid`
/// and is paid its coins and what the leg gained at the bid's price: out at once, by its own signature alone.
pub fn bid_hit_cmd(a: &Args) -> R<()> {
    only(a, &["small", "position", "bid", "script", "scripts", "units"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, x) = position_of(a, &mut node, net)?;
    let (bl, bid) = bid_of(a, &mut node, net)?;
    if bl.lib != l.lib {
        return Err("--bid is of another library than the position".into());
    }
    // (The whole position is the script `KpfBidHit`'s, a part of it (`--units`) the script `KpfBidHitPart`'s.)
    let name = if a.has("units") { "KpfBidHitPart" } else { "KpfBidHit" };
    let s = script_in(a, &l.lib, name, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    // (`--units N`: a part of it, whole units and fewer than all; the rest stays its user's.)
    if a.has("units") {
        let scale = x.legs.first().map_or(1, |g| g.scale);
        let units = int_or(a, "units", 0)?.checked_mul(scale).ok_or("--units is beyond what is counted")?;
        let (b, part, rest, after, pay) = tb::bid_hit_part(&l.lib, &alive(&l, x, false)?, &alive(&bl, bid, false)?, &s, units, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
        parts_hold(a, &part, &rest)?;
        println!("{} unit(s) of it handed to the bid at {} KAS a unit: its user is paid {} KAS and keeps {} unit(s); the bid still takes {} unit(s)", crate::args::fmt_units(units as i128, scale as i128), fmt_kas(bid.price as i128), fmt_kas(pay as i128), crate::args::fmt_units(rest.legs[0].size as i128, scale as i128), crate::args::fmt_units(after.left as i128, scale as i128));
        return adone(a, "bid hit", &b, &keys, net, &mut node, &l.lib, &[PosObj::Position(part), PosObj::Position(rest), PosObj::Bid(after)], &[name]);
    }
    let (b, next, after, pay) = tb::bid_hit(&l.lib, &alive(&l, x, false)?, &alive(&bl, bid, false)?, &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("handed to the bid at {} KAS a unit: its user is paid {} KAS; the bid still takes {} unit(s)", fmt_kas(bid.price as i128), fmt_kas(pay as i128), crate::args::fmt_units(after.left as i128, next.legs[0].scale as i128));
    adone(a, "bid hit", &b, &keys, net, &mut node, &l.lib, &[PosObj::Position(next), PosObj::Bid(after)], &[name])
}

/// `bid match` and `bid hit` (docs 15.24): the position `--position`, which stands offered by the note `--offer`, matches the
/// bid `--bid`. `bid match`: anyone (the funder) sends it and nobody else signs: the position's user is paid what it asked
/// and what its note held, the bid is less by that and by a fee the funder keeps (the terms' least keeper fee,
/// no more than what is between the two limits; nothing where the bid is the user's own). `bid hit`: the position's user
/// (the funder) signs, and is paid what the bid pays. The position is the bidder's after either.
pub fn match_cmd(a: &Args) -> R<()> {
    only(a, &["small", "position", "offer", "bid", "script", "scripts"])?;
    let own = a.command == "bid hit";
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, x) = position_of(a, &mut node, net)?;
    let (ol, o) = offer_of(a, &mut node, net)?;
    let (bl, bid) = bid_of(a, &mut node, net)?;
    if ol.lib != l.lib || bl.lib != l.lib {
        return Err("--offer and --bid are of the position's library".into());
    }
    // (A bid that still takes fewer units than the position has is matched by a part of it: `KpfBidMatchPart`, which
    // nobody signs and whose units are the bid's. A user's own `bid hit` is of the whole.)
    if !own && x.legs.first().is_some_and(|g| bid.left < g.size) {
        let s = script_in(a, &l.lib, "KpfBidMatchPart", &mut node, net)?;
        let (fk, keys, fu) = funding(a, net, &mut node)?;
        let (b, met) = tb::bid_match_part(&l.lib, &alive(&l, x, false)?, &alive(&bl, bid, false)?, &alive(&ol, o, false)?, &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
        // (The tool writes no part and no rest that holds less than its floor, as a fill and a taking of a part:
        // an output under an id weighs by what it holds. `--small` lifts it. Review T25, P4.)
        parts_hold(a, &met.part, &met.rest)?;
        let scale = met.part.legs[0].scale as i128;
        println!("a part of the offer matches the bid: {} unit(s) go to the bidder; the position's user is paid {} KAS, the part of what it asked, and keeps {} unit(s), offered for {} KAS; the bid pays {} KAS where it bid {}; whoever sends has {} KAS; the bid takes no more", crate::args::fmt_units(met.part.legs[0].size as i128, scale), fmt_kas(met.ask as i128), crate::args::fmt_units(met.rest.legs[0].size as i128, scale), fmt_kas(met.note.price as i128), fmt_kas((met.ask + met.fee) as i128), fmt_kas(met.pay as i128), fmt_kas(met.fee as i128));
        return adone(a, "match", &b, &keys, net, &mut node, &l.lib, &[PosObj::Position(met.part), PosObj::Position(met.rest), PosObj::Bid(met.after), PosObj::Offer(met.note)], &["KpfBidMatchPart"]);
    }
    // (Nobody signs a `bid match`, `KpfBidMatch`'s; the position's user signs a `bid hit`, `KpfBidHitOffered`'s.)
    let name = if own { "KpfBidHitOffered" } else { "KpfBidMatch" };
    let s = script_in(a, &l.lib, name, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, met) = tb::bid_match(&l.lib, &alive(&l, x, false)?, &alive(&bl, bid, false)?, &alive(&ol, o, false)?, &s, own, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let scale = met.next.legs[0].scale as i128;
    if own {
        println!("the position matches the bid by its user's own hand: its user is paid {} KAS, what the bid pays (it asked {}), and what its note held; the bid still takes {} unit(s)", fmt_kas(met.pay as i128), fmt_kas(met.ask as i128), crate::args::fmt_units(met.after.left as i128, scale));
    } else {
        println!("the offer and the bid match: the position's user is paid {} KAS, what it asked, and what its note held; the bid pays {} KAS where it bid {}; whoever sends has {} KAS; the bid still takes {} unit(s)", fmt_kas(met.ask as i128), fmt_kas(met.less() as i128), fmt_kas(met.pay as i128), fmt_kas(met.fee as i128), crate::args::fmt_units(met.after.left as i128, scale));
    }
    adone(a, if own { "hit" } else { "match" }, &b, &keys, net, &mut node, &l.lib, &[PosObj::Position(met.next), PosObj::Bid(met.after)], &[name])
}

/// `market risk` (docs 15.27): what a user looks at before it enters a market under a reserve: who prices it, with
/// what at stake, and what a price moves there. The committee `--committee` of the market `--market`: its members,
/// its total stake, what of it a price needs (its quorum), its spread and its epoch. The reserve `--reserve`: what it
/// holds, and its ledger of that market at `--price`: the units in it and what they are worth. Then the two beside
/// each other: no script holds what stands under a committee's prices to the committee's stake
/// (`DESIGN-COMMITTEE.md` 7), so whoever enters reads the ratio itself. Of one reserve; `--dir DIR`: of every reserve
/// of the market that a folder holds as well.
pub fn market_risk_cmd(a: &Args) -> R<()> {
    only(a, &["reserve", "reserve-unchecked", "registry", "registry-unchecked", "market", "committee", "price", "dir"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let m = cmarket_from(a.need("market")?)?.0;
    let r = crate::ccmds::committee_of(a, "committee", &mut node, net)?;
    if r.id.map(|h| h.as_bytes()) != Some(m.committee_id) {
        return Err("--committee is not the committee the market names: its prices are not this market's".into());
    }
    let (_, reserve) = reserve_of(a, &mut node, net)?;
    let p = price(a, "price")?;
    let (total, members) = (r.s.total(), r.s.members.iter().filter(|s| s.taken()).count());
    let quorum = r.s.p.quorum_of(total);
    println!("who prices it: a committee of {members} member(s) with {} KAS at stake; a price needs {} KAS of it ({:.2} %); what is not a quorum's stops it: {} KAS", fmt_kas(total as i128), fmt_kas(quorum as i128), r.s.p.quorum_bps as f64 / 100.0, fmt_kas((total - quorum + 1).max(0) as i128));
    println!("  a signed price is within {:.2} % of what is attested; an epoch is {} DAA; a stake leaves {} DAA after it is asked back", r.s.p.spread_bps as f64 / 100.0, r.s.p.epoch, r.s.p.exit);
    if !r.s.backed(r.value as i64) {
        println!("  WARNING: the committee holds {} KAS and its members claim {}: it did not begin empty", fmt_kas(r.value as i128), fmt_kas(total as i128));
    }
    let row = reserve.rows.iter().find(|x| !x.no_market() && x.key.market == m.id());
    let worth = |units: i64, scale: i64| if scale > 0 { units as i128 * p as i128 / scale as i128 } else { 0 };
    let (gross, net_w) = row.map_or((0, 0), |x| (worth(x.gross, x.scale), worth(x.net.abs(), x.scale)));
    println!("what a price moves under this reserve: its ledger of the market holds {} KAS of legs at {} (both directions together; {} KAS of them one direction more than the other); the reserve holds {} KAS{}", fmt_kas(gross), fmt_kas(p as i128), fmt_kas(net_w), fmt_kas(reserve.held as i128), if reserve.called != 0 { "; IT IS CALLED" } else { "" });
    if quorum > 0 {
        let ratio = gross as f64 / quorum as f64;
        println!("beside each other: the legs under this reserve are {ratio:.2} times what a price's signers have at stake{}", if ratio > 1.0 { ": MORE stands at a price here than those who sign it can lose" } else { "" });
    } else {
        println!("beside each other: nothing is at stake behind a price of this committee");
    }
    // (`--dir DIR`: every reserve of the market that a folder holds, a reserve once. No script holds the sum to the
    // stake: an object that every reserve wrote to would be one that every user touches. Docs 15.27.)
    if let Some(dir) = a.get("dir") {
        let mut seen = vec![reserve.sid];
        let (mut all, mut n) = (gross, 1);
        for (_, l) in aload_dir(dir, &mut node, net)? {
            let PosObj::Reserve(s) = &l.obj else { continue };
            if seen.contains(&s.sid) {
                continue;
            }
            seen.push(s.sid);
            if let Some(x) = s.rows.iter().find(|x| !x.no_market() && x.key.market == m.id()) {
                all += worth(x.gross, x.scale);
                n += 1;
            }
        }
        let times = if quorum > 0 { format!("{:.2} times what a price's signers have at stake", all as f64 / quorum as f64) } else { "with nothing at stake behind a price".to_string() };
        println!("of every reserve of the market in {dir}: {n} reserve(s), {} KAS of legs at the price: {times}{}", fmt_kas(all), if quorum > 0 && all > quorum as i128 { ": MORE than those who sign it can lose" } else { "" });
        println!("  (of the reserves the folder holds; the committee's other markets stand at its prices too)");
        return Ok(());
    }
    println!("  (of this reserve alone; every reserve and every market of the committee stands at the same prices: --dir DIR counts every reserve of the market a folder holds)");
    Ok(())
}

/// `bid cancel`: the bidder (the funder, or `--key`) spends its bid `--bid`: what it holds returns in the change.
pub fn bid_cancel_cmd(a: &Args) -> R<()> {
    only(a, &["bid", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (bl, bid) = bid_of(a, &mut node, net)?;
    let s = script_of(a, &bl.lib, "KpfBidCancel", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let b = tb::bid_cancel(&bl.lib, &alive(&bl, bid, false)?, &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the bid is spent: it takes no position");
    adone(a, "bid cancel", &b, &keys, net, &mut node, &bl.lib, &[], &["KpfBidCancel"])
}

/// The index a book is shown beside: `--price KAS`, or `--price-file FILE` as a feed writes one; none where neither
/// is given.
pub(crate) fn index_of(a: &Args) -> R<Option<i64>> {
    Ok(match a.get("price-file") {
        Some(f) => {
            let mut pa = Args::default();
            pa.set("price", &price_file(f, 0)?);
            Some(price(&pa, "price")?)
        }
        None if a.has("price") => Some(price(a, "price")?).filter(|p| *p > 0),
        None => None,
    })
}

/// What the market's prices are held to (`--feed FEED.txt`): the feed's definition, the text the market's id hashes.
/// A book says which index it is of; a text that is not the market's is refused.
pub(crate) fn feed_held(a: &Args) -> R<()> {
    let Some(f) = a.get("feed") else { return Ok(()) };
    let m = cmarket_from(a.need("market")?)?.0;
    let text = std::fs::read(f).map_err(|x| format!("--feed: {x}"))?;
    if kpf_protocol::oracle::feed_hash_of(&text) != m.feed_hash {
        return Err("REFUSED: the feed definition is not the one this market hashes".into());
    }
    println!("HELD TO (the feed's definition, hashed in the market's id; a price within {} basis points of it is right):", m.p.g_bps);
    for line in String::from_utf8_lossy(&text).lines().filter(|x| !x.trim().is_empty()) {
        println!("  {line}");
    }
    Ok(())
}

/// The reserve-backed lines of the one book (`entrance::book_cmd`; docs 15.14, 15.16): of the market `--market` under the
/// reserve of the file `reserve_file`, read from the files of the folder `--dir`: the offers of positions of one futures
/// leg and the bids, each at its price a unit. An offered long is an ask and an offered short a bid (whoever takes it
/// has the leg); a bid for longs is a bid and one for shorts an ask (whoever hands its position over is out). What is
/// not under the id of the reserve's file is not listed. No price is read from the chain: the book is the files'. An
/// offered leg's price a unit counts what it owes for being held to `--now` or the node's time, and its line says its
/// fee as its taker pays it (docs 15.19); each line names the reserve by its file and says what the reserve holds.
pub(crate) fn book_rows(a: &Args, reserve_file: &str, rows: &mut Vec<crate::entrance::BookRow>, aside: &mut Vec<String>) -> R<()> {
    let net = network(a)?;
    let mut node = connect(a)?;
    let mut ra = Args::default();
    ra.set("reserve", reserve_file);
    let (ls, reserve) = reserve_of(&ra, &mut node, net)?;
    let m = cmarket_from(a.need("market")?)?.0;
    let leg = XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: m.p.scale, dir: kpf_protocol::state::LONG, entry: 1 };
    let tpl = kpf_protocol::backed::Bid::template(&reserve.terms(), &leg);
    let loaded: Vec<PosLoaded> = aload_dir(a.need("dir")?, &mut node, net)?.into_iter().map(|x| x.1).filter(|l| under(&ls, l)).collect();
    let now = now_of(a, &mut node)?;
    let name = crate::entrance::reserve_name(reserve_file);
    // (What the reserve holds, and against its requirement where the index prices every market of its ledger.)
    let held = {
        let index = index_of(a)?;
        let p: Option<Vec<i64>> = reserve.rows.iter().map(|r| if r.no_market() { Some(0) } else if r.key.market == m.id() { index } else { None }).collect();
        let need = p.and_then(|p| <[i64; RESERVE_ROWS]>::try_from(p).ok()).and_then(|p| reserve.requirement(&p)).filter(|n| *n > 0);
        match need {
            Some(n) => format!("{name}: holds {} KAS, {:.2} times its requirement at the index", fmt_kas(reserve.held as i128), reserve.held as f64 / n as f64),
            None => format!("{name}: holds {} KAS", fmt_kas(reserve.held as i128)),
        }
    };
    for l in &loaded {
        match &l.obj {
            PosObj::Offer(o) => {
                let Some(x) = loaded.iter().find_map(|y| match &y.obj {
                    PosObj::Position(x) if x.hash() == o.position => Some(x),
                    _ => None,
                }) else { continue };
                match x.legs.as_slice() {
                    [g] if x.reserve == Some(reserve.sid) && g.market == m.id() && g.size > 0 && (g.dir == kpf_protocol::state::LONG || g.dir == kpf_protocol::state::SHORT) => {
                        // (The price a unit counts what the leg owes for being held to now: whoever takes it takes
                        // that with it. Docs 15.19. Of a leg with a fee and no time, not ranked: review T38b-3.)
                        let Some(owed) = fee_known(g, now) else {
                            aside.push(format!("an offered position for {} KAS under {name}: its leg carries a holding fee, and its price a unit counts what is owed to the present: give --now DAA or --node URL", fmt_kas(o.price as i128)));
                            continue;
                        };
                        let over = (o.price as i128 - x.a_margin as i128 + owed) * g.scale as i128 / g.size as i128;
                        let long = g.dir == kpf_protocol::state::LONG;
                        let unit = if long { g.entry as i128 + over } else { g.entry as i128 - over };
                        // (Who pays whom a day, and until when, as its taker would have it: docs/DESIGN-SWITCHES.md, B.5.)
                        let f = kpf_protocol::backed::fee_of_a(g);
                        let fee = (f != 0).then(|| format!("{} {} bp a day until DAA {}", if f > 0 { "pays" } else { "is paid" }, crate::entrance::bps_of(f.abs(), unit.clamp(0, i64::MAX as i128) as i64), kpf_protocol::backed::fee_end(g)));
                        rows.push(crate::entrance::BookRow { ask: long, unit, units: g.size, reserve: Some(held.clone()), fee, what: format!("an offered position: take it for {} KAS (it holds {} KAS of coins) and have the {}{}", fmt_kas(o.price as i128), fmt_kas(x.a_margin as i128), if long { "long" } else { "short" }, fee_text(g)), landed: l.f.daa, number: None, taker_fee: None, passed: None });
                    }
                    _ => aside.push(format!("an offered position of {} leg(s) for {} KAS under {name}: not of one futures leg of this market", x.legs.len(), fmt_kas(o.price as i128))),
                }
            }
            PosObj::Bid(b) if b.sid == reserve.sid && b.tpl == tpl && b.left > 0 => {
                let long = b.direction == kpf_protocol::state::LONG;
                let fee = match b.fmax {
                    f if f > 0 => format!(" (it takes a leg whose fee its bidder pays, {} KAS a unit a day at the most, or that pays it; the fee counted to DAA {})", fmt_kas(f as i128), b.upto),
                    f if f < 0 => format!(" (it takes only a leg whose fee is paid to its bidder, {} KAS a unit a day at the least, counted to DAA {})", fmt_kas(-f as i128), b.upto),
                    _ => format!(" (it takes a leg with no fee, or one whose fee is paid to its bidder, counted to DAA {})", b.upto),
                };
                // (The second switch of a bid, as its taker meets it: the fee of the leg it takes, counted to its DAA
                // in what the taker is paid. Review T38b-2.)
                let switch = match b.fmax {
                    f if f > 0 => format!("a fee to {} KAS a unit a day; counted to DAA {}", fmt_kas(f as i128), b.upto),
                    f if f < 0 => format!("a fee paid to it, {} KAS a unit a day at the least; counted to DAA {}", fmt_kas(-f as i128), b.upto),
                    _ if b.upto > 0 => format!("no fee it pays; a fee paid to it counted to DAA {}", b.upto),
                    _ => "no fee it pays; a fee paid to it not counted".into(),
                };
                rows.push(crate::entrance::BookRow { ask: !long, unit: b.price as i128, units: b.left, reserve: Some(held.clone()), fee: Some(switch), what: format!("a bid holding {} KAS: hand a position of a {} of one leg to it and be out{fee}", fmt_kas(l.f.amount as i128), if long { "long" } else { "short" }), landed: l.f.daa, number: None, taker_fee: None, passed: None });
            }
            _ => {}
        }
    }
    Ok(())
}

/// `leg net`: the user (the funder) of the reserve-backed position `--position` makes two legs, `--legs I,J` (1,
/// 2, ...; futures legs of one market and one direction) one (docs 15.15): the units summed, the entry the price at
/// which the sum is worth what the two were worth at theirs, rounded against the user by under a sompi a unit.
/// No price is read, the reserve is not shown, and nothing waits.
pub fn net_cmd(a: &Args) -> R<()> {
    only(a, &["position", "legs", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, x) = position_of(a, &mut node, net)?;
    let legs: Vec<i64> = a.get("legs").unwrap_or("1,2").split(',').map(|s| s.trim().parse::<i64>().map_err(|_| format!("--legs `{s}`: two legs, I,J (1, 2, ...)"))).collect::<R<_>>()?;
    let [i, k] = legs[..] else { return Err("--legs names two legs of the position: I,J (1, 2, ...)".into()) };
    if i < 1 || k < 1 || i == k {
        return Err("--legs names two legs of the position: I,J (1, 2, ...)".into());
    }
    let (i, k) = ((i.min(k) - 1) as usize, (i.max(k) - 1) as usize);
    let s = script_of(a, &l.lib, "KpfBackedNet", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, next) = tb::position_net(&l.lib, &alive(&l, x, false)?, &s, i, k, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("made one: the position has {} leg(s)", next.legs.len());
    show(&PosObj::Position(next.clone()), net);
    adone(a, "leg net", &b, &keys, net, &mut node, &l.lib, &[PosObj::Position(next)], &["KpfBackedNet"])
}

/// A reserve-backed position's statements of the kinds that name one leg (docs 16.2, 16.3, 16.12), each stated by the
/// funder at the prices `--prices` (one a leg) of the time `--t0` and applied after the dispute period
/// (`statement apply`):
///   `position split`       the leg `--leg` leaves for a position of its own, with `--amount` KAS of the coins (kind 12)
///   `position mark`        the leg `--leg` is marked to `--entry` (default: the nearest the rule allows to its
///                      price), and what it gained is asked of the reserve by a note (`reserve apply-note`), the leg staying
///                      (kind 13: a gain made margin without closing)
///   `leg token-out`   the token leg `--leg` leaves: its vault note is the user's, which its vault pays (kind 14)
///   `leg token-sold`  the token leg `--leg` is sold in the user's partial liquidation: the funder pays
///                      `--amount` KAS (default: the least the rule allows) and has the vault note (kind 15)
pub fn kind_cmd(a: &Args, title: &'static str) -> R<()> {
    only(a, &["position", "leg", "amount", "entry", "prices", "t0", "script", "no-wait"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, x) = position_of(a, &mut node, net)?;
    if x.reserve.is_none() {
        return Err(format!("REFUSED: {title} is of a reserve-backed position"));
    }
    let (kind, amount) = match title {
        "position split" => (kpf_protocol::backed::KIND_C_SPLIT, price_or(a, "amount", 0)?),
        "position mark" => (kpf_protocol::backed::KIND_C_MARK, price_or(a, "entry", 0)?),
        "leg token-out" => (kpf_protocol::backed::KIND_C_TOK_OUT, 0),
        _ => (kpf_protocol::backed::KIND_C_TOK_SOLD, price_or(a, "amount", 0)?),
    };
    c_state_cmd(a, title, kind, amount, int_or(a, "leg", 1)?, l, x, &mut node, net)
}

/// `position pay-owed`: anyone (the funder) pays `--amount` KAS of what the reserve-backed position `--position` owes its reserve:
/// the position owes that much less, and a ledger note holds the coins for the reserve (`reserve apply-note`).
pub fn pay_owed_cmd(a: &Args) -> R<()> {
    only(a, &["position", "amount", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, x) = position_of(a, &mut node, net)?;
    let s = script_of(a, &l.lib, "KpfBackedPayOwed", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, next, note) = tb::owed_pay(&l.lib, &alive(&l, x, false)?, &s, price(a, "amount")?, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("paid: the position owes its reserve {} KAS", fmt_kas(next.b_margin as i128));
    adone(a, "position pay-owed", &b, &keys, net, &mut node, &l.lib, &[PosObj::Position(next), PosObj::Owed(note)], &["KpfBackedPayOwed"])
}

/// The tokens of the file `--flag` (a token's UTXO: `kob` writes such files), with what the node lists of it.
fn tokens_of(a: &Args, flag: &str, node: &mut N, net: Network) -> R<OLive<kpf_protocol::kob::TokenState>> {
    let path = a.need(flag)?;
    let f = with_node_facts(ObjFile::from_json(&read_json(path)?).map_err(|x| format!("{path}: {x}"))?, node, net)?;
    let s = kpf_protocol::kob::TokenState::decode_redeem(&f.redeem).map_err(|x| format!("{path}: not a token's UTXO: {x}"))?;
    Ok(OLive { s, value: f.amount, id: (f.covenant_id != Default::default()).then_some(f.covenant_id), op: f.op, daa: f.daa.unwrap_or(0) })
}

/// The files of the token outputs `at` of the transaction `b` made (under `dry-run/` unless the node took it).
fn tokens_written(a: &Args, b: &OBuilt, keys: &KeySet, sent: bool, at: &[(usize, &kpf_protocol::kob::TokenState)], net: Network) -> R<()> {
    if a.has("no-save") {
        return Ok(());
    }
    let sg = b.sign(keys).map_err(e)?;
    let dir = out_dir(a, !(a.has("submit") && sent));
    let tag: String = sg.tx.id().to_string().chars().take(8).collect();
    for (i, t) in at {
        if sg.tx.outputs.get(*i).is_some_and(|o| o.script_public_key == t.spk()) {
            let p = dir.join(format!("{tag}-out{i}-tokens.json"));
            write_json(&p, &file_of(sg.tx.id(), None, &sg.tx, *i, t.redeem(), net))?;
            println!("written: {}", p.display());
        }
    }
    Ok(())
}

/// `leg token-in`: the user (the funder) puts `--amount` of its tokens `--tokens` (a token's UTXO file) into its
/// reserve-backed position `--position` as a token leg (docs 16.12: spot as margin): they count as coins at the discount
/// `--disc` (basis points), priced in units of `--scale` up to `--price-max` KAS. A vault is born for them, under
/// an id of its own, which owns the tokens from there. Side A and side B, the reserve's owner, sign (`--key`).
/// The tokens leave by a statement (`leg token-out`), whose vault note the vault pays (`leg vault-pay`).
pub fn token_in_cmd(a: &Args) -> R<()> {
    only(a, &["position", "tokens", "amount", "disc", "scale", "price-max", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, x) = position_of(a, &mut node, net)?;
    let tokens = tokens_of(a, "tokens", &mut node, net)?;
    let s = script_of(a, &l.lib, "KpfBackedDepositToken", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, next, vault, leg, custody) = tb::deposit_token(&l.lib, &alive(&l, x, false)?, &s, &tokens, int_or(a, "amount", 0)?, int_or(a, "disc", 0)?, int_or(a, "scale", 1)?, price(a, "price-max")?, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("{} of the token enter the position as its leg {}, counted at a discount of {} basis points; their vault owns them", leg.size, next.legs.len(), leg.entry);
    show(&PosObj::Position(next.clone()), net);
    let r = adone(a, "leg token-in", &b, &keys, net, &mut node, &l.lib, &[PosObj::Position(next), PosObj::Vault(vault)], &["KpfBackedDepositToken"]);
    let rest = kpf_protocol::kob::TokenState { amount: tokens.s.amount - custody.amount, ..tokens.s };
    tokens_written(a, &b, &keys, r.is_ok(), &[(3, &custody), (4, &rest)], net)?;
    r
}

/// `leg vault-pay`: anyone (the funder) pays `--vault-note` out of its vault `--vault`: the vault's tokens
/// `--tokens` go to the vault note's key, and the vault ends. `--position FILE --leg N`: a file of the position as it
/// had the token leg (the leg is what the vault note and the vault are of).
pub fn vault_pay_cmd(a: &Args) -> R<()> {
    only(a, &["vault", "vault-note", "tokens", "position", "leg", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let vl = aload(a, "vault", &mut node, net)?;
    let PosObj::Vault(vault) = vl.obj.clone() else { return Err(format!("--vault is a {}, not a vault", vl.obj.kind())) };
    let tl = aload(a, "vault-note", &mut node, net)?;
    let PosObj::VaultNote(vault_note) = tl.obj.clone() else { return Err(format!("--vault-note is a {}, not a vault note", tl.obj.kind())) };
    let (_, x) = position_of(a, &mut node, net)?;
    let leg = usize::try_from(int_or(a, "leg", 1)? - 1).ok().and_then(|k| x.legs.get(k).copied()).ok_or("--leg names a leg of --position: the token leg the vault note is of")?;
    let tokens = tokens_of(a, "tokens", &mut node, net)?;
    let s = script_of(a, &vl.lib, "KpfBackedPayVaultNote", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, paid) = tb::backed_pay_vault_note(&vl.lib, &alive(&vl, vault, false)?, &alive(&tl, vault_note, false)?, &tokens, &leg, &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the vault pays the vault note: {} of the token to {}", paid.amount, p2pk_address(&vault_note.key, net));
    let r = adone(a, "leg vault-pay", &b, &keys, net, &mut node, &vl.lib, &[], &["KpfBackedPayVaultNote"]);
    tokens_written(a, &b, &keys, r.is_ok(), &[(0, &paid)], net)?;
    r
}

/// The objects of the files of `dir` that stand under the id of the reserve's file `ls`, in its library.
fn folder_under(dir: &str, ls: &PosLoaded, node: &mut N, net: Network) -> R<Vec<PosLoaded>> {
    Ok(aload_dir(dir, node, net)?.into_iter().map(|x| x.1).filter(|l| under(ls, l)).collect())
}

/// `buy` and `sell`: an order of `--units` at the price `--price` (KAS a unit) against the book of the folder
/// `--dir` (the market `--market` under the reserve `--reserve`, of the registry `--registry`), by the funder:
///   to open (no `--position`): `buy` takes offered longs, `sell` offered shorts, the best row first and a
///     transaction a row until the order's units are taken: each whole, the last the part the order still asks
///     (whole units; the rest stays offered). With a node each waits for the funder's coins of the one before;
///   to close (`--position FILE`, the funder's own position of one leg): `buy` hands a short to a bid for shorts,
///     `sell` a long to a bid for longs: whole, or the part the bid still takes or the order asks. Where a bid
///     took less than the order asks, what is left of the position is a new position, which stands a max delay: with
///     a node the command waits for it and goes on to the next bid.
/// `--at-market [--slippage 3]` in place of `--price`: the rows from the best one to `--slippage` percent beyond
/// it (KOB's market order: the best price now bounds the worst). `--pay-max KAS`: the most paid in all.
/// It says what was done and what is left of the order; where nothing crosses, what would make the order rest
/// (`offer place --unit-price`, `bid place`). No price is read from the chain: the book is the files'.
pub fn trade_cmd(a: &Args, buy: bool) -> R<()> {
    only(a, &["small", "dir", "reserve", "market", "registry", "registry-unchecked", "units", "price", "at-market", "slippage", "position", "script", "scripts", "pay-max", "now", "into", "wait-for", "fee-bps"])?;
    // (docs/DESIGN-SWITCHES.md, Part C and B.5: `--fee-bps N` is the most a leg taken pays a day, N basis points of the
    // price a unit it is taken at; below nothing, the least it is paid; none, no leg with a fee is taken.)
    let most = crate::entrance::fee_bps_backed(a)?;
    if most.is_some() && a.has("position") {
        return Err("--fee-bps is the most an order that opens pays a day: an order that closes (--position) hands its leg over and pays no fee from then".into());
    }
    let net = network(a)?;
    let mut node = connect(a)?;
    let (ls, reserve) = reserve_of(a, &mut node, net)?;
    registry_holds(a, &ls)?;
    if reserve.called != 0 {
        return Err("REFUSED: the reserve is called: nothing is taken or handed over on its book".into());
    }
    let m = cmarket_from(a.need("market")?)?.0;
    if a.has("into") && a.has("position") {
        return Err("--into is of an order that opens: an order that closes (--position) is handed no position".into());
    }
    // (`--at-market`: no limit a unit said: the rows from the best one to `--slippage` percent beyond it, as
    // KOB's market order is held to the best price now. Until the best row is known the limit is the market's
    // most a price is for a buy, a sompi for a sale.)
    let scale = m.p.scale;
    let at_market = a.has("at-market");
    let slip = int_or(a, "slippage", 3)?;
    if at_market && a.has("price") {
        return Err("--at-market is an order of no limit price: not with --price".into());
    }
    if !at_market && a.has("slippage") {
        return Err("--slippage is of an order at the market (--at-market)".into());
    }
    if !(0..=50).contains(&slip) {
        return Err("--slippage: whole percent, from 0 to 50".into());
    }
    let mut limit = if at_market { if buy { m.p.price_max } else { 1 } } else { price(a, "price")? };
    let want = int_or(a, "units", 0)?.checked_mul(scale).filter(|u| *u > 0).ok_or("--units: the units of the order, above nothing")?;
    let (long, short) = (kpf_protocol::state::LONG, kpf_protocol::state::SHORT);
    let word = if buy { "bought" } else { "sold" };
    let loaded = folder_under(a.need("dir")?, &ls, &mut node, net)?;
    let units_of = |u: i64| crate::args::fmt_units(u as i128, scale as i128);
    let left_of = |done: i64| if done < want { format!("; {} unit(s) of the order are left", units_of(want - done)) } else { String::new() };
    if a.has("position") {
        // To close: the funder's own position goes to the best bid of its direction that crosses the limit.
        let (l, x) = position_of(a, &mut node, net)?;
        let [g] = x.legs.as_slice() else { return Err("--position is of one leg where it is handed to a bid: make its legs one (`leg net`) or split it (`position split`)".into()) };
        if g.dir != if buy { short } else { long } || g.market != m.id() {
            return Err(format!("to {} is to hand over a {} of this market: --position holds another leg", if buy { "buy" } else { "sell" }, if buy { "short" } else { "long" }));
        }
        let mut bids: Vec<(&PosLoaded, kpf_protocol::backed::Bid)> = loaded.iter().filter_map(|b| match &b.obj {
            PosObj::Bid(bid) if bid.sid == reserve.sid && bid.direction == g.dir && bid.left >= scale && if buy { bid.price <= limit } else { bid.price >= limit } => Some((b, *bid)),
            _ => None,
        }).collect();
        bids.sort_by_key(|(_, b)| if buy { b.price } else { -b.price });
        if at_market {
            // (The worst price of an order at the market: the best bid's and the slippage, whether that bid
            // takes the position or not. Review T26, B.)
            if let Some(best) = bids.first().map(|(_, b)| b.price as i128) {
                let worst = worst_of(best, slip, buy);
                bids.retain(|(_, b)| if buy { b.price as i128 <= worst } else { b.price as i128 >= worst });
                limit = worst as i64;
                println!("at the market: the best bid is at {} KAS a unit; no bid beyond {} KAS a unit is taken ({slip} %)", fmt_kas(best), fmt_kas(worst));
            }
        }
        if bids.is_empty() {
            println!("no bid on the book crosses {} KAS a unit: to rest, offer the position at a price a unit (`kpf offer place --position FILE --unit-price {}`)", fmt_kas(limit as i128), fmt_kas(limit as i128));
            return Ok(());
        }
        // (A bid takes the whole position (the script `KpfBidHit`) or a part of it (`KpfBidHitPart`): the copy of the
        // one the best bid needs is looked up first, and the other's where a bid after it needs that one.)
        let need = |bid: &kpf_protocol::backed::Bid| if want.min(g.size).min(bid.left / scale * scale) == g.size { "KpfBidHit" } else { "KpfBidHitPart" };
        let mut copies: Vec<tb::LibScript> = vec![script_in(a, &l.lib, need(&bids[0].1), &mut node, net)?];
        let (fk, keys, fu) = funding(a, net, &mut node)?;
        // (The best bid that takes the position: one that does not (its template, its coins a unit, its floor, what
        // it holds) is passed over for the next. Review T21, Z2.)
        let mut late = false;
        for (bl, bid) in &bids {
            let units = want.min(g.size).min(bid.left / scale * scale);
            let p = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
            let name = need(bid);
            if !copies.iter().any(|c| c.s == name) {
                copies.push(script_in(a, &l.lib, name, &mut node, net)?);
            }
            let s = copies.iter().find(|c| c.s == name).expect("looked up");
            if units == g.size {
                match tb::bid_hit(&l.lib, &alive(&l, x.clone(), false)?, &alive(bl, *bid, false)?, s, p) {
                    Ok((b, next, after, pay)) => {
                        println!("{word} {} unit(s) at {} KAS a unit: the position is handed to the bid, and its user is paid {} KAS{}", units_of(units), fmt_kas(bid.price as i128), fmt_kas(pay as i128), left_of(units));
                        return adone(a, word, &b, &keys, net, &mut node, &l.lib, &[PosObj::Position(next), PosObj::Bid(after)], &[name]);
                    }
                    Err(x) => {
                        late |= x.to_string().contains(LATE_COIN);
                        println!("the bid at {} KAS a unit is passed over: {x}", fmt_kas(bid.price as i128));
                    }
                }
            } else {
                match tb::bid_hit_part(&l.lib, &alive(&l, x.clone(), false)?, &alive(bl, *bid, false)?, s, units, p) {
                    Ok((b, part, rest, after, pay)) => {
                        parts_hold(a, &part, &rest)?;
                        println!("{word} {} unit(s) at {} KAS a unit: that part of the position is handed to the bid, and its user is paid {} KAS and keeps {} unit(s){}", units_of(units), fmt_kas(bid.price as i128), fmt_kas(pay as i128), units_of(rest.legs[0].size), left_of(units));
                        adone(a, word, &b, &keys, net, &mut node, &l.lib, &[PosObj::Position(part), PosObj::Position(rest.clone()), PosObj::Bid(after)], &[name])?;
                        return close_on(a, buy, &rest, want - units, scale, limit);
                    }
                    Err(x) => {
                        late |= x.to_string().contains(LATE_COIN);
                        println!("the bid at {} KAS a unit is passed over: {x}", fmt_kas(bid.price as i128));
                    }
                }
            }
        }
        // (A bid passed over for the funder's coins alone: the command's refusal, which the tool answers by
        // sending the funder a coin that landed late enough and running again.)
        if late {
            return Err(format!("nothing is done on the position before its cooldown: {LATE_COIN}"));
        }
        println!("no bid on the book that crosses {} takes this position", if at_market { "at the market".to_string() } else { format!("{} KAS a unit", fmt_kas(limit as i128)) });
        return Ok(());
    }
    // To open: the offered positions of the direction that cross the limit, the best first, each at its price a unit.
    let way = if buy { long } else { short };
    let now = now_of(a, &mut node)?;
    let mut rows = vec![];
    // (Rows whose leg charges a fee that the order does not take: shown, never taken unasked. Review SW-14.)
    let mut charging: Vec<(i128, String)> = vec![];
    for ol in &loaded {
        let PosObj::Offer(o) = &ol.obj else { continue };
        let Some((al, x)) = loaded.iter().find_map(|y| match &y.obj {
            PosObj::Position(x) if x.hash() == o.position => Some((y, x)),
            _ => None,
        }) else { continue };
        let [g] = x.legs.as_slice() else { continue };
        if x.reserve != Some(reserve.sid) || g.market != m.id() || g.dir != way || g.size < scale {
            continue;
        }
        // (With what the leg owes for being held to now: docs 15.19. Of a leg with a fee and no time, passed over:
        // review T38b-3.)
        let Some(owed) = fee_known(g, now) else {
            charging.push((g.entry as i128, format!("an offered {} for {} KAS: its leg carries a holding fee, and its price a unit counts what is owed to the present: give --now DAA or --node URL", if buy { "long" } else { "short" }, fmt_kas(o.price as i128))));
            continue;
        };
        let over = (o.price as i128 - x.a_margin as i128 + owed) * g.scale as i128 / g.size as i128;
        let unit = if buy { g.entry as i128 + over } else { g.entry as i128 - over };
        if !(if buy { unit <= limit as i128 } else { unit >= limit as i128 }) {
            continue;
        }
        // (The fee as the taker, side A, would pay it: below nothing it is paid. docs/DESIGN-SWITCHES.md, B.5.)
        let f = kpf_protocol::backed::fee_of_a(g);
        if f != 0 {
            let said = format!("an offered {} at {} KAS a unit for {} unit(s): its leg {} {} KAS a unit a day, {} basis points of that price, until DAA {}", if buy { "long" } else { "short" }, fmt_kas(unit), crate::args::fmt_units(g.size as i128, scale as i128), if f > 0 { "pays the side behind the reserve" } else { "is paid by the side behind the reserve" }, fmt_kas(f.abs() as i128), crate::entrance::bps_of(f.abs(), unit.clamp(0, i64::MAX as i128) as i64), kpf_protocol::backed::fee_end(g));
            match most {
                None => {
                    charging.push((unit, format!("{said}; no --fee-bps: no leg with a fee is taken")));
                    continue;
                }
                Some(h) if f > crate::entrance::fee_unit_at(unit.clamp(0, i64::MAX as i128) as i64, h) => {
                    charging.push((unit, format!("{said}; above --fee-bps {} at that price ({} KAS a unit)", crate::args::fmt_units(h as i128, 100), fmt_kas(crate::entrance::fee_unit_at(unit.clamp(0, i64::MAX as i128) as i64, h) as i128))));
                    continue;
                }
                Some(_) => {}
            }
        }
        rows.push((unit, ol, al, *o, x.clone()));
    }
    rows.sort_by_key(|r| if buy { r.0 } else { -r.0 });
    charging.sort_by_key(|r| if buy { r.0 } else { -r.0 });
    let told = match most {
        Some(h) if h != 0 => crate::entrance::Cell::BackedUpTo { hbps: h },
        _ => crate::entrance::Cell::Backed { fee: 0, entry: 0, day: 0 },
    };
    crate::entrance::told(told).iter().for_each(|s| println!("{s}"));
    for (_, c) in &charging {
        println!("NOT TAKEN: {c}");
    }
    if !charging.is_empty() {
        println!("to take a row with a fee, say the most you pay a day: --fee-bps N (basis points of the price a unit, two decimals; below 0, the least you are paid; paid where the leg leaves or is called)");
    }
    if at_market {
        // (The worst price of an order at the market: the best row's and the slippage.)
        if let Some(best) = rows.first().map(|r| r.0) {
            let worst = worst_of(best, slip, buy);
            rows.retain(|r| if buy { r.0 <= worst } else { r.0 >= worst });
            limit = worst as i64;
            println!("at the market: the best row is at {} KAS a unit; no row beyond {} KAS a unit is taken ({slip} %)", fmt_kas(best), fmt_kas(worst));
        }
    }
    if rows.is_empty() {
        println!("no offer on the book{} crosses {} KAS a unit: to rest, open a bid (`kpf bid place --direction {} --price {} --units {} --coins KAS ...`)", if charging.is_empty() { "" } else { " that this order takes" }, if at_market { "the market at".to_string() } else { fmt_kas(limit as i128) }, if buy { "long" } else { "short" }, if at_market { "KAS".to_string() } else { fmt_kas(limit as i128) }, units_of(want));
        return Ok(());
    }
    let sent = a.has("submit") && a.has("node");
    let cap = if a.has("pay-max") { price(a, "pay-max")? as i128 } else { i128::MAX };
    let (mut done, mut paid_all, mut taken, mut before): (i64, i128, usize, Vec<_>) = (0, 0, 0, vec![]);
    let mut refused: Option<String> = None;
    for (unit, ol, al, o, x) in rows {
        if done >= want {
            break;
        }
        let size = x.legs[0].size;
        let units = (want - done).min(size) / scale * scale;
        // (What is paid is the position's coins as well as its leg: no more than `--pay-max` in all, and without
        // it no more coins than the units are worth at the limit. Review T21, Z6.)
        let total = if units == size { o.price as i128 } else { (o.price as i128 * units as i128 + size as i128 - 1) / size as i128 };
        let coins = x.a_margin as i128 * units as i128 / size as i128;
        if paid_all + total > cap || (!a.has("pay-max") && coins > (units / scale) as i128 * limit as i128) {
            println!("the next offer asks {} KAS for {} unit(s), {} KAS of it for the position's coins: above --pay-max, or (with none given) more coins than the units are worth at the limit. Give --pay-max KAS to take it", fmt_kas(total), units_of(units), fmt_kas(coins));
            break;
        }
        // (A row after the first: the coins the one before paid with are spent, and what it gave back is waited
        // for. Without a node every row is built with the same coins: what the order would do.)
        if sent && taken > 0 && a.has("funding") {
            println!("the funder's coins are those of --funding, which the row before spent: the order stops here{}", left_of(done));
            break;
        }
        if sent && taken > 0 {
            // (Asked again each time the funder's outputs change: notified on the connection.)
            let me = crate::cmds::funder_and_keys(a, false)?.map(|f| p2pk_address(&f.key, net)).unwrap_or_default();
            let back = crate::node::wait_outputs(&mut node, &me, std::time::Duration::from_secs(30), &mut |node| funding(a, net, node).map(|(_, _, fu)| !fu.is_empty() && fu.iter().all(|c| !before.contains(&c.outpoint))))?;
            if !back {
                println!("the coins the row before gave back are in no block after thirty seconds: the order stops here{}", left_of(done));
                return Ok(());
            }
        }
        let mut step = |node: &mut N| -> R<()> {
            let name = if units == size { "KpfOfferTake" } else { "KpfOfferTakePart" };
            let s = script_in(a, &ls.lib, name, node, net)?;
            let (fk, keys, fu) = funding(a, net, node)?;
            let p = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
            if units == size {
                let (b, next) = tb::offer_take(&ls.lib, &alive(al, x.clone(), false)?, &alive(ol, o, false)?, &s, fk, p).map_err(e)?;
                println!("{word} {} unit(s) at {} KAS a unit: the offered position is taken for {} KAS{}{}", units_of(units), fmt_kas(unit), fmt_kas(o.price as i128), left_of(done + units), paid_fee(&x.legs[0], units, unit));
                adone(a, word, &b, &keys, net, node, &ls.lib, &[PosObj::Position(next)], &[name])?;
            } else {
                let (b, part, rest, note, paid) = tb::offer_take_part(&ls.lib, &alive(al, x.clone(), false)?, &alive(ol, o, false)?, &s, units, fk, p).map_err(e)?;
                parts_hold(a, &part, &rest)?;
                println!("{word} {} unit(s) at {} KAS a unit: that part of the offered position is taken for {} KAS; the rest stays offered{}{}", units_of(units), fmt_kas(unit), fmt_kas(paid as i128), left_of(done + units), paid_fee(&x.legs[0], units, unit));
                adone(a, word, &b, &keys, net, node, &ls.lib, &[PosObj::Position(part), PosObj::Position(rest), PosObj::Offer(note)], &[name])?;
            }
            before = fu.iter().map(|c| c.outpoint).collect();
            Ok(())
        };
        let mut r = step(&mut node);
        // (The position's cooldown asks a coin that landed at or after it, and the funder has none: it sends itself
        // one once the chain is at that time, and the row again.)
        if sent && r.as_ref().is_err_and(|x| x.contains(LATE_COIN)) {
            println!("the offered position's cooldown asks a coin that landed at or after it: the funder sends itself one");
            r = fresh_coin_at(a, x.cooldown).and_then(|()| step(&mut node));
        }
        match r {
            Ok(()) => {
                done += units;
                paid_all += total;
                taken += 1;
            }
            // (The first row's refusal is the order's; a later row's is passed over for the next.)
            Err(x) if taken == 0 && done == 0 && !sent => return Err(x),
            Err(x) => {
                println!("the offer at {} KAS a unit is passed over: {x}", fmt_kas(unit));
                refused = Some(x);
            }
        }
    }
    // (Nothing taken and a row refused: the order's refusal, not an order done. Review T26, C.)
    if let (0, Some(x)) = (taken, refused) {
        return Err(x);
    }
    if taken > 1 || done < want {
        println!("the order: {} of {} unit(s) {word} in {taken} transaction(s), {} KAS paid in all{}", units_of(done), units_of(want), fmt_kas(paid_all), if done < want { "; no other row crosses" } else { "" });
    }
    Ok(())
}

/// `position merge`: the user (the funder) of the reserve-backed positions `--position` and `--with`, both under the reserve
/// `--reserve`, makes them one (docs 15.2): the legs of the first then those of the second (six at most), the coins
/// of both. The reserve is shown and written again as it is: it is not called. Every object has stood a max delay.
pub fn merge_cmd(a: &Args) -> R<()> {
    only(a, &["position", "with", "reserve", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, x) = position_of(a, &mut node, net)?;
    let l2 = aload(a, "with", &mut node, net)?;
    let PosObj::Position(y) = l2.obj.clone() else { return Err(format!("--with is a {}, not a position", l2.obj.kind())) };
    let (ls, reserve) = reserve_of(a, &mut node, net)?;
    if l.lib != l2.lib || l.lib != ls.lib {
        return Err("the two positions and the reserve are not of one library".into());
    }
    let s = script_of(a, &l.lib, "KpfBackedMerge", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, next) = tb::position_merge(&l.lib, &alive(&l, x, false)?, &alive(&l2, y, false)?, &alive(&ls, reserve, false)?, &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("merged: one position of {} leg(s)", next.legs.len());
    show(&PosObj::Position(next.clone()), net);
    adone(a, "position merge", &b, &keys, net, &mut node, &l.lib, &[PosObj::Position(next), PosObj::Reserve(reserve)], &["KpfBackedMerge"])
}

/// The worst price of an order at the market: the best row's and `slip` percent of it, away from the order's
/// side (a best price below nothing included: review T26, H).
pub(crate) fn worst_of(best: i128, slip: i64, buy: bool) -> i128 {
    let d = best.abs() * slip as i128 / 100;
    if buy { best + d } else { best - d }
}

/// The words of a builder that was shown no input that landed at or after a position's cooldown.
pub(crate) const LATE_COIN: &str = "fund with a coin that landed at or after it";

/// What an order that closes goes on with (docs 15.28): the part of the position a bid did not take is a new
/// position. With `--submit` and a node the command waits for it to be in a block and runs again for the units
/// left, against the next bid; where the position then says a time ahead (it moves at will once in a max delay), the
/// funder is sent a coin that lands at that time first. Without them, or where the order is done, nothing more.
fn close_on(a: &Args, buy: bool, rest: &Position, left: i64, scale: i64, limit: i64) -> R<()> {
    if left < scale || !(a.has("submit") && a.has("node")) {
        return Ok(());
    }
    let net = network(a)?;
    let out = out_dir(a, false);
    let file = std::fs::read_dir(&out)
        .map_err(|x| format!("{}: {x}", out.display()))?
        .flatten()
        .map(|f| f.path().display().to_string())
        .filter(|f| f.ends_with("-reserve-backed-position.json"))
        .find(|f| {
            let mut la = Args::default();
            la.set("position", f);
            let mut none: N = None;
            matches!(aload(&la, "position", &mut none, net).map(|l| l.obj), Ok(PosObj::Position(x)) if x.hash() == rest.hash())
        })
        .ok_or("the file of what is left of the position was not written: the order stops here")?;
    println!("what is left of the position goes to the next bid, once it is in a block");
    // (In a block first: the coins the taking spent are the funder's until then, and the position is nobody's.)
    let mut la = a.with_only(&["node", "network"]);
    la.set("position", &file);
    let mut node = connect(&la)?;
    // (Asked again each time the position's output changes: notified on the connection.)
    let at = p2sh_address(&ObjFile::load(&file)?.redeem, net);
    if !crate::node::wait_outputs(&mut node, &at, std::time::Duration::from_secs(30), &mut |node| Ok(aload(&la, "position", node, net).is_ok_and(|l| l.f.daa.is_some())))? {
        return Err("what is left of the position is in no block after thirty seconds: the order stops here; the same command with its file goes on".into());
    }
    let mut b = a.clone();
    b.set("position", &file);
    b.set("units", &(left / scale).to_string());
    // (An order at the market goes on at the limit its first bid gave it: the next bid is not a new best.)
    if b.has("at-market") {
        b.unset("at-market");
        b.unset("slippage");
        b.set("price", &fmt_kas(limit as i128));
    }
    // (A position moves at will once in a max delay: where what is left says a time ahead, the funder is sent a
    // coin that lands at it, and the order goes on then.)
    match trade_cmd(&b, buy) {
        Err(x) if x.contains(LATE_COIN) => {
            println!("what is left of the position stands a max delay first: the funder sends itself a coin that lands at its time");
            fresh_coin_at(a, rest.cooldown)?;
            trade_cmd(&b, buy)
        }
        r => r,
    }
}

/// What is done on a position at will shows an input that landed at or after the position's cooldown (docs 15.10), and
/// it is a max delay after the last such thing: the position's own output landed before it, so a funder whose
/// coins are all older has nothing to show, however long it waits. It sends itself half of what it holds once the
/// chain is at the position's time, and the coin is waited for. (`--position FILE` is the position; with none the
/// coin is sent at once.)
pub fn fresh_coin(a: &Args) -> R<()> {
    let net = network(a)?;
    let time = match a.get("position") {
        Some(_) => {
            let mut none: N = None;
            match aload(a, "position", &mut none, net).map(|l| l.obj) {
                Ok(PosObj::Position(x)) => x.cooldown,
                _ => 0,
            }
        }
        None => 0,
    };
    fresh_coin_at(a, time)
}

/// The same, of a time said: a coin of the funder's own that landed at or after `time`.
pub(crate) fn fresh_coin_at(a: &Args, time: i64) -> R<()> {
    let net = network(a)?;
    let mut node = connect(a)?;
    if node.is_none() || !a.has("submit") {
        return Err("a coin of the funder's own that landed late enough is sent with --submit and --node".into());
    }
    if daa_wait(&mut node, std::time::Duration::from_secs(40), &mut |d| d >= time)?.is_none() {
        return Err("the position's cooldown is more than forty seconds ahead of the chain: the command again then".into());
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let total: u64 = fu.iter().map(|c| c.amount).sum();
    if total < 4 * 100_000_000 {
        return Err("the funder holds less than 4 KAS: it has no coin to send itself that a block takes twice".into());
    }
    let newest = fu.iter().map(|c| c.daa).max().unwrap_or(0);
    let b = tb::send(&fk, total / 2, vec![], Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    finish_signed(a, "a coin of the funder's own, sent to itself", &sg, net, &mut node, true)?;
    // (Asked again each time the funder's outputs change: notified on the connection.)
    let me = p2pk_address(&fk, net);
    if crate::node::wait_outputs(&mut node, &me, std::time::Duration::from_secs(30), &mut |node| Ok(funding(a, net, node).is_ok_and(|(_, _, now)| now.iter().any(|c| c.daa > newest && c.daa as i64 >= time))))? {
        return Ok(());
    }
    Err("the coin the funder sent itself is in no block after thirty seconds".into())
}

/// `buy --into FILE` and `sell --into FILE` (docs 15.25): what an order that opened was handed is brought into the
/// user's own position `FILE` once its taking is in a block: `position merge --net` of the two under the order's reserve (a
/// merge, which waits until both and the reserve stood a max delay, then the legs of one market and direction netted).
/// With no `--submit` and node it says so and does nothing. `since` is when the order began: a position's file of
/// the order's folder written after it, whose user is the funder, is what was taken.
pub fn into_after(a: &Args, since: std::time::SystemTime) -> R<()> {
    let Some(into) = a.get("into") else { return Ok(()) };
    if !(a.has("submit") && a.has("node")) {
        println!("into: with --submit and --node what the order was handed would then be brought into {into} (position merge --net: a merge, then the legs of one market and direction netted)");
        return Ok(());
    }
    let net = network(a)?;
    let mut node = connect(a)?;
    let (fk, _, _) = funding(a, net, &mut node)?;
    let out = out_dir(a, false);
    let mut taken = vec![];
    for f in std::fs::read_dir(&out).map_err(|x| format!("{}: {x}", out.display()))?.flatten() {
        let path = f.path().display().to_string();
        if !path.ends_with("-reserve-backed-position.json") || f.metadata().ok().and_then(|m| m.modified().ok()).is_none_or(|t| t < since) {
            continue;
        }
        let mut la = Args::default();
        la.set("position", &path);
        let mut none: N = None;
        if let Ok(PosObj::Position(x)) = aload(&la, "position", &mut none, net).map(|l| l.obj) {
            if x.a_key == fk {
                taken.push(path);
            }
        }
    }
    if taken.is_empty() {
        println!("into: the order was handed no position: nothing is merged");
        return Ok(());
    }
    let mut b = a.with_only(&["node", "network", "funder", "funding", "key", "fee-rate", "no-save", "submit", "no-publish", "daa", "reserve", "wait-for"]);
    b.set("position", into);
    for t in &taken {
        b.add("with", t);
    }
    b.set("out-dir", &out.join("into").display().to_string());
    println!("into: what the order was handed ({} position(s)) is merged into {into}", taken.len());
    merge_net_cmd(&b)
}

/// The first two legs of a position that `leg net` makes one: futures legs of one market, scale, limit and way.
fn legs_to_merge(x: &Position) -> Option<(usize, usize)> {
    let n = x.legs.len();
    (0..n).flat_map(|i| (i + 1..n).map(move |k| (i, k))).find(|(i, k)| x.merged(*i, *k, 0).is_ok())
}

/// The newest file of a position that a step wrote into its folder.
fn newest_position(dir: &std::path::Path) -> R<String> {
    newest_of(dir, "-reserve-backed-position.json")
}

/// The newest file of a folder whose name ends so.
fn newest_of(dir: &std::path::Path, end: &str) -> R<String> {
    let mut found: Vec<(std::time::SystemTime, String)> = std::fs::read_dir(dir)
        .map_err(|x| format!("{}: {x}", dir.display()))?
        .flatten()
        .filter(|f| f.file_name().to_string_lossy().ends_with(end))
        .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path().display().to_string())))
        .collect();
    found.sort();
    found.pop().map(|x| x.1).ok_or_else(|| format!("no file {end} was written in {}", dir.display()))
}

/// `position merge --net` (docs 15.25): what a user holds in several positions under one reserve is brought into one, and the
/// legs that can be are made one: `position merge` of `--position` and the first `--with`, then `leg net` of every two
/// futures legs of one market and direction, then the next `--with` merged in, and so on: a transaction
/// each, by the user's own key (the funder): nobody else has a part in it. Legs are made one after every merge, so
/// that many positions of a few markets fit the six legs a position has. A merge asks that the two positions and the
/// reserve each stood a max delay, and it spends the reserve: with `--submit` and a node the command tries again every
/// five seconds for `--wait-for` seconds (60) until a merge is taken, waits for each transaction to be in a block
/// before the next, and sends one again that is in no block after twenty seconds. Without them it builds the first
/// merge and says what it would do after it. `--scripts DIR`: the copies of the scripts as files.
pub fn merge_net_cmd(a: &Args) -> R<()> {
    a.only(&["position", "with", "reserve", "scripts", "wait-for", "node", "network", "funder", "funding", "key", "fee-rate", "out-dir", "no-save", "submit", "no-publish", "daa"])?;
    let net = network(a)?;
    let sent = a.has("submit") && a.has("node");
    let wait = int_or(a, "wait-for", 60)?.max(0) as u64;
    let out = out_dir(a, false);
    let base = a.with_only(&["node", "network", "funder", "funding", "key", "fee-rate", "no-save", "submit", "no-publish", "daa"]);
    let withs = a.all("with");
    if withs.is_empty() {
        return Err("--with FILE: the position (or positions: --with once each) brought into --position".into());
    }
    let copy = |b: &mut Args, name: &str| {
        if let Some(dir) = a.get("scripts") {
            let want = format!("-script-{name}.json");
            if let Some(f) = std::fs::read_dir(dir).ok().and_then(|rd| rd.flatten().map(|en| en.path().display().to_string()).find(|f| f.ends_with(&want))) {
                b.set("script", &f);
            }
        }
    };
    // (A step, tried again while the chain is not there yet: an object that did not stand a max delay, a
    // transaction not in a block.)
    let step = |what: &str, b: &Args, run: &dyn Fn(&Args) -> R<()>| -> R<()> {
        let began = std::time::Instant::now();
        let mut coined = false;
        loop {
            match run(b) {
                Ok(()) => return Ok(()),
                // (A merge after a merge: the position's time is a max delay after the one before, and the
                // funder's coins landed before it. Review T26, D.)
                Err(x) if sent && !coined && x.contains(LATE_COIN) => {
                    coined = true;
                    println!("merge: {what} asks a coin that landed at or after the position's time: the funder sends itself one");
                    fresh_coin(b)?;
                }
                Err(x) if sent && began.elapsed().as_secs() < wait => {
                    println!("merge: {what} is not taken yet ({x}): again in five seconds");
                    std::thread::sleep(std::time::Duration::from_secs(5));
                }
                Err(x) => return Err(format!("{what}: {x}")),
            }
        }
    };
    let mut at = a.need("position")?.to_string();
    let (mut made, mut reserve_at) = (0, a.need("reserve")?.to_string());
    for (n, with) in withs.iter().enumerate() {
        let mut b = base.clone();
        b.set("position", &at);
        b.set("with", with);
        b.set("reserve", &reserve_at);
        let jdir = out.join(format!("join-{}", n + 1));
        b.set("out-dir", &jdir.display().to_string());
        copy(&mut b, "KpfBackedMerge");
        step("the merge", &b, &merge_cmd)?;
        if !sent {
            // (What the merge would write, read from its own file: it is in no block, so nothing is built on it.)
            let mut la = Args::default();
            la.set("position", &newest_position(&jdir.join("dry-run"))?);
            let mut none: N = None;
            let PosObj::Position(x) = aload(&la, "position", &mut none, net)?.obj else { return Err("the merge wrote no position".into()) };
            match legs_to_merge(&x) {
                Some((i, k)) => println!("merge: then its legs {} and {} would be made one (leg net), and so on while two are of one market and direction: with --submit and --node", i + 1, k + 1),
                None => println!("merge: no two of its legs are of one market and direction: nothing more is made one"),
            }
            if withs.len() > 1 {
                println!("merge: then the other {} of --with would be merged into it, each in its turn: with --submit and --node", withs.len() - 1);
            }
            return Ok(());
        }
        at = newest_position(&jdir)?;
        // (A merge writes the reserve again: the next merge shows it as this one left it.)
        if let Ok(s) = newest_of(&jdir, "-reserve.json") {
            reserve_at = s;
        }
        // (The step that was sent last, to send it again: live run 32 had a merge that the node accepted and that
        // was in no block a minute and a half later, while what it spent still stood.)
        let mut last: (Args, bool, std::path::PathBuf) = (b.clone(), true, jdir.clone());
        loop {
            let mut la = base.with_only(&["node", "network"]);
            la.set("position", &at);
            let mut node = connect(&la)?;
            let began = std::time::Instant::now();
            let mut again = 0u64;
            // (The position as the last step wrote it, once the node has it.)
            let x = loop {
                match aload(&la, "position", &mut node, net) {
                    Ok(l) => match l.obj {
                        PosObj::Position(x) if l.f.daa.is_some() => break x,
                        _ if began.elapsed().as_secs() >= wait => return Err("merge: the position the last step wrote is in no block yet".into()),
                        _ => {}
                    },
                    Err(x) if began.elapsed().as_secs() >= wait => return Err(format!("merge: the position the last step wrote is in no block ({x}): its transaction was accepted by the node and did not land; what it spent may stand: run the command again")),
                    Err(_) => {}
                }
                // (In no block after twenty seconds: the step again, twice at the most. Where the first landed
                // meanwhile the second is refused for what it spends, and the wait goes on.)
                if again < 2 && began.elapsed().as_secs() >= 20 * (again + 1) {
                    again += 1;
                    println!("merge: the last transaction is in no block after {} s: it is sent again", 20 * again);
                    match if last.1 { merge_cmd(&last.0) } else { net_cmd(&last.0) } {
                        Ok(()) => {
                            at = newest_position(&last.2)?;
                            la.set("position", &at);
                        }
                        Err(x) => println!("merge: sent again and not taken ({x})"),
                    }
                }
                std::thread::sleep(std::time::Duration::from_secs(2));
            };
            let Some((i, k)) = legs_to_merge(&x) else { break };
            made += 1;
            let mut b = base.clone();
            b.set("position", &at);
            b.set("legs", &format!("{},{}", i + 1, k + 1));
            let mdir = out.join(format!("merge-{made}"));
            b.set("out-dir", &mdir.display().to_string());
            copy(&mut b, "KpfBackedNet");
            step("a merge", &b, &net_cmd)?;
            at = newest_position(&mdir)?;
            last = (b.clone(), false, mdir.clone());
        }
    }
    println!("merged: one position of {} position(s), {made} pair(s) of legs made one; its file: {at}", withs.len() + 1);
    Ok(())
}

/// Prices as a statement gives them: `--prices 10,10.5`, one a leg (or a row), in KAS.
fn prices_of(a: &Args, n: usize, what: &str) -> R<Vec<i64>> {
    // (`--feed-log FILE` and no `--prices`: every leg at the feed's reading of its last grid time. Of one market.)
    if !a.has("prices") && a.has("feed-log") {
        return Ok(vec![tick_pick(a)?.1; n]);
    }
    let v = a.need("prices")?.split(',').map(|s| kas(s.trim())).collect::<R<Vec<i64>>>()?;
    if v.len() != n {
        return Err(format!("--prices gives {} prices and {what} has {n}: one each, separated by commas", v.len()));
    }
    Ok(v)
}

/// `--feed-log FILE` (docs 15.23): the feed's log as `tools/feed --tick` writes it. A statement is then of the
/// feed's LAST GRID TIME of the chain's clock and at its reading, where its user says no `--t0` and no
/// `--prices`: whoever watches by the same feed holds it to the same reading, and two readers of one grid time
/// differ by when it reached them and by nothing else. The reading is a fresh one (read within eight seconds), or the
/// command is refused: a feed that stopped states nothing. Picked once a statement (`Picks`).
pub(crate) fn tick_pick(a: &Args) -> R<(i64, i64)> {
    if let Some(p) = PICKS.with(|c| c.borrow().tick.clone()) {
        return p;
    }
    let p = (|| {
        let f = a.need("feed-log")?;
        let text = std::fs::read_to_string(f).map_err(|x| format!("--feed-log {f}: {x}"))?;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |x| x.as_millis() as i64);
        let last = text.lines().rev().take(50).find_map(|line| {
            let v = serde_json::from_str::<Value>(line).ok()?;
            let (tick, t) = (v.get("tick")?.as_i64()?, v.get("t")?.as_i64()?);
            let mut pa = Args::default();
            pa.set("price", &v.get("p")?.to_string());
            price(&pa, "price").ok().filter(|p| *p > 0).map(|p| (tick, t, p))
        });
        let (tick, t, p) = last.ok_or_else(|| format!("--feed-log {f} has no reading that says a grid time (`tools/feed --tick`)"))?;
        if now - t > 8_000 {
            return Err(format!("REFUSED: the feed's last reading ({tick}) was read {} s ago: nothing is stated at a price of the past", (now - t) / 1000));
        }
        println!("the feed's reading at {tick}: the statement is of that time, at {} KAS", fmt_kas(p as i128));
        Ok((tick, p))
    })();
    PICKS.with(|c| c.borrow_mut().tick = Some(p.clone()));
    p
}

/// What the feed's log gave one statement (review T33's Q2): the last reading (`tick_pick`) and the reading of its grid
/// time (`grid_tick_pick`), each picked once and the same for every part of the statement that asks it again. They were
/// kept in a `static OnceLock` for the life of the process, so that a second statement of one process (the loop, a
/// shell) was of the first's time: it landed past its max delay and was voided for half its bond. They are kept for one
/// statement now: every command begins with none (`run`), and the loop begins each statement with none.
#[derive(Default)]
pub(crate) struct Picks {
    tick: Option<R<(i64, i64)>>,
    grid: Option<R<(i64, i64)>>,
}

thread_local! {
    static PICKS: std::cell::RefCell<Picks> = std::cell::RefCell::new(Picks::default());
}

/// A new statement: what the feed gave the one before is not its own (review T33's Q2).
pub(crate) fn picks_anew() {
    PICKS.with(|c| *c.borrow_mut() = Picks::default());
    BOUND.with(|c| c.set(None));
}

fn t0_of(a: &Args) -> R<i64> {
    a.need("t0")?.parse::<i64>().map_err(|_| "--t0 is the DAA score the statement prices at, an integer".to_string())
}

/// The members' grid (docs/DESIGN-STEP1-HARDENING.md): `member run` signs the times that are whole multiples of its
/// `--grid`, a divisor of this. A disputed price is answered only by a citation of the statement's own time, so a
/// statement of a time off the grid has a price no citation answers where the members sign the grid alone (Z2).
/// `KpfStmtState` and `KpfBiState` refuse a time off it (review T31: the stop of step 1 settled, a constant of 100 in
/// the scripts: `kpf_protocol::thin::GRID`).
pub(crate) const GRID_DAA: i64 = kpf_protocol::thin::GRID;

/// `t0` where it is a time of the members' grid; refused otherwise, with the grid's times on either side.
pub(crate) fn on_grid(t0: i64) -> R<i64> {
    if t0.rem_euclid(GRID_DAA) != 0 {
        let below = t0.div_euclid(GRID_DAA) * GRID_DAA;
        return Err(format!("REFUSED: the time {t0} is off the members' grid of {GRID_DAA} DAA: the script refuses a statement of such a time (a disputed price is answered only by a citation of the statement's own time, and members sign the grid's times alone). State at {below} or {}", below + GRID_DAA));
    }
    Ok(t0)
}

/// The least dispute period (`KpfStmtState`, `KpfResOpen`; step 1): an object of a shorter one is refused here, with
/// what it is.
pub(crate) fn period_holds(what: &str, period: i64) -> R<()> {
    let least = kpf_protocol::thin::DISPUTE_MIN;
    if period < least {
        return Err(format!("REFUSED: {what} has a dispute period of {period} DAA, below {least}: `KpfStmtState` takes no statement on such an object and `KpfResOpen` opens no such reserve (a watch of the whole registry has at least {least} DAA to dispute a statement that is not the rule's)"));
    }
    Ok(())
}

/// The feed's readings in its log (`tools/feed --tick`), the newest first: the time, when it was read (ms), the price.
/// Of its newest 200 lines (a statement's present).
pub(crate) fn tick_readings(text: &str) -> Vec<(i64, i64, i64)> {
    text.lines().rev().take(200).filter_map(tick_reading).collect()
}

/// `tick_readings` back to the grid time `from` (decision 242 of docs/DESIGN-STAKE-CAP.md, live run 56: thirty minutes
/// after a lie the loop found no reading of its time, line 424 of a log of 772, in the newest 200): the newest 200 lines,
/// and older ones while their times are `from` or later.
pub(crate) fn tick_readings_to(text: &str, from: i64) -> Vec<(i64, i64, i64)> {
    let mut v = vec![];
    for (k, line) in text.lines().rev().enumerate() {
        let Some(r) = tick_reading(line) else { continue };
        if k >= 200 && r.0 < from {
            break;
        }
        v.push(r);
    }
    v
}

/// One line of a feed's log: its time, when it was read (ms), its price.
fn tick_reading(line: &str) -> Option<(i64, i64, i64)> {
    let v = serde_json::from_str::<Value>(line).ok()?;
    let (tick, t) = (v.get("tick")?.as_i64()?, v.get("t")?.as_i64()?);
    let mut pa = Args::default();
    pa.set("price", &v.get("p")?.to_string());
    price(&pa, "price").ok().filter(|p| *p > 0).map(|p| (tick, t, p))
}

/// Of the feed's readings `ticks` (the newest first), its last time of the members' grid, its reading, and its age in
/// DAA at `now_ms`: by the node's time `chain` where there is a node, else by when the feed read it, ten DAA a
/// second; and whether a statement is of it (review T31-3): where it is no older than the max delay `late` less sixty
/// DAA, which are kept for the statement to be built and to land (a reading up to seventy DAA old landed late about one
/// time in ten). A time the chain has not reached at the node is of no statement yet.
pub(crate) fn grid_tick_of(ticks: &[(i64, i64, i64)], now_ms: i64, chain: Option<i64>, late: i64) -> Option<(i64, i64, i64, bool)> {
    let &(tick, t, p) = ticks.iter().find(|(tick, _, _)| tick.rem_euclid(GRID_DAA) == 0)?;
    let age = match chain {
        Some(now) => now - tick,
        None => (now_ms - t).max(0) / 100,
    };
    Some((tick, p, age, age >= 0 && age <= late - 60))
}

/// As `tick_pick`, for a statement (`KpfStmtState`, `KpfBiState`) of the max delay `late`: the feed's last time of the
/// members' grid and its reading, where it is no older than the max delay less sixty DAA (`grid_tick_of`); else the
/// next time of the grid, waited for in the log (review T31-3): twelve seconds at the most with no node, 120 DAA with
/// one. The chain's time is the node's; with no node, a reading's age is told by when the feed read it, and a feed
/// whose newest reading is old states nothing. With a node, a newest reading more than `FEED_STALE_DAA` old is waited
/// past (docs/LIVE-36.md, its first note): the next reading is waited for, two of the feed's intervals at the most,
/// and only then is the command refused; `--no-wait` refuses at once. Nothing is ever stated at an old price. Picked
/// once a statement (`Picks`).
pub(crate) fn grid_tick_pick(a: &Args, node: &mut N, late: i64) -> R<(i64, i64)> {
    if let Some(p) = PICKS.with(|c| c.borrow().grid.clone()) {
        return p;
    }
    // (With a node, the DAA score is listened to while the feed's log is read again: the chain's time is the score it
    // notified, and nothing is asked each time the log is read.)
    let held = node.as_mut().is_some_and(|n| n.t.subscribe(&[crate::node::Scope::Daa]).is_ok());
    let p = (|| {
        let f = a.need("feed-log")?;
        // (The last time of the grid passed over for its age, and that age; with a node, the DAA it is waited for to.)
        let mut passed: Option<(i64, i64)> = None;
        let mut passed_until: Option<i64> = None;
        // (With a node: the DAA a newest reading too old is waited past to.)
        let mut stale_until: Option<i64> = None;
        let began = std::time::Instant::now();
        let mut guard = std::time::Duration::from_secs(30);
        let mut k = 0usize;
        let mut silent = false;
        loop {
            if k > 0 {
                feed_step(node, held, &mut silent)?;
            }
            k += 1;
            let text = std::fs::read_to_string(f).map_err(|x| format!("--feed-log {f}: {x}"))?;
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |x| x.as_millis() as i64);
            let ticks = tick_readings(&text);
            let (tick, t, _) = *ticks.first().ok_or_else(|| format!("--feed-log {f} has no reading that says a grid time (`tools/feed --tick`)"))?;
            let chain = if node.is_some() { Some(daa_now(node)?) } else { None };
            // (A reading's age: by the chain where there is a node, the DAA of its tick against the node's; by when the
            // feed read it where there is none.)
            match chain {
                Some(c) if passed.is_none() && c - tick > FEED_STALE_DAA => {
                    let old = format!("REFUSED: the feed's last reading ({tick}) is {} DAA old at the node: nothing is stated at a price of the past", c - tick);
                    if a.has("no-wait") {
                        return Err(old);
                    }
                    match stale_until {
                        None => {
                            let (every, from) = feed_interval(&ticks);
                            let until = c + 2 * every;
                            println!("the feed's newest reading ({tick}) is {} DAA old at the node, more than {FEED_STALE_DAA}: nothing is stated at it; the next reading is waited for, two of the feed's intervals at the most (its interval taken as {every} DAA: {from}), to DAA {until}", c - tick);
                            stale_until = Some(until);
                            guard = guard.max(std::time::Duration::from_secs((2 * every / 10 + 30) as u64));
                        }
                        Some(until) if c >= until => {
                            return Err(format!("{old}; the feed wrote no reading for {} DAA: is it running?", c - tick));
                        }
                        Some(_) => {}
                    }
                    if began.elapsed() > guard {
                        return Err(format!("{old}; the node's DAA score did not reach DAA {} in {} s while the next reading was waited for", stale_until.unwrap_or(c), guard.as_secs()));
                    }
                    continue;
                }
                None if passed.is_none() && now - t > 8_000 => {
                    return Err(format!("REFUSED: the feed's last reading ({tick}) was read {} s ago: nothing is stated at a price of the past", (now - t) / 1000));
                }
                _ => {}
            }
            match grid_tick_of(&ticks, now, chain, late) {
                Some((tick, p, _, true)) => {
                    println!("the feed's reading at {tick}: the statement is of that time, at {} KAS", fmt_kas(p as i128));
                    return Ok((tick, p));
                }
                Some((tick, _, age, false)) if age >= 0 && passed.is_none_or(|x| x.0 != tick) => {
                    println!("the feed's last reading of the grid, {tick}, is {age} DAA old: a statement of it would land too near its max delay of {late} DAA; the next grid time is waited for");
                    passed = Some((tick, age));
                }
                _ => {}
            }
            // (The bound of the wait for a later time of the grid: thirty readings of the log 400 ms apart with no node;
            // 120 DAA of the node's with one, from the first look.)
            match chain {
                None if k >= 30 => break,
                Some(c) => {
                    let until = *passed_until.get_or_insert(c + GRID_WAIT_DAA);
                    if c >= until || began.elapsed() > guard {
                        break;
                    }
                }
                None => {}
            }
        }
        let (by, bound) = if node.is_some() { ("the chain's time at the node", format!("{GRID_WAIT_DAA} DAA")) } else { ("when the feed read it, at ten DAA a second (no --node)", "twelve seconds".to_string()) };
        Err(match passed {
            Some((tick, age)) => format!("REFUSED: the feed's last reading of the price grid, {tick}, was {age} DAA old (by {by}), more than the max delay less sixty ({} DAA), and no later time of the grid came in {bound}: a statement of it would land late and lose its bond. Nothing is stated; run the command again as the next time of the grid is read", late - 60),
            None => format!("REFUSED: the feed's log {f} has no time of the members' grid (a multiple of {GRID_DAA} DAA) the chain has reached, and none came in {bound}: run the feed with ticks whose spacing divides {GRID_DAA}"),
        })
    })();
    if held {
        if let Some(n) = node.as_mut() {
            let _ = n.t.unsubscribe(&[crate::node::Scope::Daa]);
        }
    }
    PICKS.with(|c| c.borrow_mut().grid = Some(p.clone()));
    p
}

/// The oldest a feed's newest reading is, in DAA at the node, for a statement to be of the feed's present (the eight
/// seconds of a feed read by its own clock, at ten DAA a second).
pub(crate) const FEED_STALE_DAA: i64 = 80;

/// With a node, how long a statement waits for a later time of the grid where the last is too old for its max delay
/// (the twelve seconds of the wait with no node, at ten DAA a second).
const GRID_WAIT_DAA: i64 = 120;

/// The feed's interval as its log shows it: the spacing of its two newest readings where it is within the members'
/// grid, else the grid; and where it was taken from.
pub(crate) fn feed_interval(ticks: &[(i64, i64, i64)]) -> (i64, String) {
    match ticks {
        [(a, _, _), (b, _, _), ..] if (1..=GRID_DAA).contains(&(a - b)) => (a - b, "the spacing of the log's two newest readings".into()),
        [(a, _, _), (b, _, _), ..] => (GRID_DAA, format!("the members' grid; the log's two newest readings are {} DAA apart", a - b)),
        _ => (GRID_DAA, "the members' grid; the log holds one reading".into()),
    }
}

/// One step of a wait for the feed: with a node that notifies its DAA score, the next notification (a second at the
/// most), nothing asked; with one that does not, a second (said once); with none, 400 ms of this machine's clock.
fn feed_step(node: &mut N, held: bool, silent: &mut bool) -> R<()> {
    match node.as_mut() {
        Some(n) if held => {
            n.t.next_note(std::time::Duration::from_secs(1))?;
        }
        Some(_) => {
            if !*silent {
                println!("the node does not notify its DAA score: it is asked every second while the feed is waited for");
                *silent = true;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        None => std::thread::sleep(std::time::Duration::from_millis(400)),
    }
    Ok(())
}

/// The prices of a statement (`KpfStmtState`) of the max delay `late`: `--prices`, or with `--feed-log` the reading of
/// the feed's grid time the statement is of (`grid_tick_pick`), one a leg (of one market).
fn stated_prices(a: &Args, node: &mut N, late: i64, n: usize, what: &str) -> R<Vec<i64>> {
    if !a.has("prices") && a.has("feed-log") {
        return Ok(vec![grid_tick_pick(a, node, late)?.1; n]);
    }
    prices_of(a, n, what)
}

/// The time of a statement (`KpfStmtState`, `KpfBiState`), a time of the members' grid: `--t0`, which is one; or the
/// feed's last time of the grid no older than the max delay less sixty DAA, else the next (`--feed-log`,
/// `grid_tick_pick`); or, with a node, the last time of the grid no later than ten DAA ago where the statement still
/// lands within its max delay `late` of it (sixty DAA are kept for that), else the next, waited for (twelve seconds at
/// the most: a statement does not land before its time).
pub(crate) fn stated_t0(a: &Args, node: &mut N, late: i64) -> R<i64> {
    if a.has("t0") {
        return on_grid(t0_of(a)?);
    }
    if a.has("feed-log") {
        return Ok(grid_tick_pick(a, node, late)?.0);
    }
    let now = daa_now(node)?;
    let below = (now - 10).div_euclid(GRID_DAA) * GRID_DAA;
    if now - below <= late - 60 {
        return Ok(below);
    }
    let next = below + GRID_DAA;
    match daa_wait(node, std::time::Duration::from_secs(12), &mut |d| d >= next)? {
        Some(_) => Ok(next),
        None => Err(format!("REFUSED: the chain did not reach the grid's time {next} in twelve seconds: run the command again")),
    }
}

/// The chain's DAA score now, as the node says it.
fn daa_now(node: &mut N) -> R<i64> {
    let n = node.as_mut().ok_or("--t0 is the DAA score the statement prices at (or --node URL: the chain's time is taken)")?;
    // (On a connection that listens to the DAA score, the score it notified: nothing is asked.)
    Ok(n.check_network()? as i64)
}

/// Waits until the node's DAA score is `time` or later, `bound` at the most, listening to the score on the
/// connection (`Node::wait_daa`): the score, or `None` where it did not come.
fn daa_wait(node: &mut N, bound: std::time::Duration, done: &mut dyn FnMut(i64) -> bool) -> R<Option<i64>> {
    let n = node.as_mut().ok_or("the chain's time: --node URL")?;
    Ok(n.wait_daa(bound, &mut |d| done(d as i64))?.map(|d| d as i64))
}

/// An opening about to be sent is still of its time: one built too long after it would land outside its max delay
/// and lose its bond. Asked of the chain where the time was the tool's own (review T22, A3): thirty DAA are left for
/// the transaction to land.
fn enter_in_time(a: &Args, node: &mut N, t0: i64, late: i64) -> R<()> {
    if a.has("t0") || !a.has("submit") || node.is_none() {
        return Ok(());
    }
    let after = daa_now(node)? - t0;
    if after > late - 30 {
        return Err(format!("REFUSED: the leg opening is built {after} DAA after its time and lands within {late} of it: nothing is sent; run the command again"));
    }
    Ok(())
}

/// The time of an opening (`KpfBackedOpenLeg`, review T31-4): the last time of the members' grid no later than ten DAA before
/// its funder's first coin landed at `coin`, seen at the chain's time `now` (a coin that landed a moment ago is of a
/// chain block that may give way to another, and the score it is held to may be a little lower: review T22, A3).
/// `KpfBackedOpenLeg` takes any time up to the coin's landing; members sign the grid's times alone, so its price
/// point is cited only where its time is of the grid. `None` where the statement would be built more than its
/// max delay `late` less sixty DAA after that time: an acceptance takes thirty to fifty DAA, and an opening that lands
/// late loses its whole bond, where one refused here costs a coin sent to oneself (review T31-11: with forty, one
/// opening in six landed late in the reviewer's model).
pub(crate) fn entry_t0(coin: i64, now: i64, late: i64) -> Option<i64> {
    let t0 = (coin.min(now) - 10).div_euclid(GRID_DAA) * GRID_DAA;
    (t0 >= 0 && now - t0 <= late - 60).then_some(t0)
}

/// The time of a statement: `--t0`; or, with none said and a node, the chain's own. An opening (`coin`: where its
/// funder's first coin landed; `late`, its position's max delay) is of the last time of the members' grid no later than
/// that coin (`entry_t0`); it lands within a max delay of it, so a coin that landed long after a time of the grid makes
/// no opening: the funder sends itself one just after the next. Any other statement is of ten DAA ago.
pub(crate) fn t0_auto(a: &Args, node: &mut N, coin: Option<u64>, late: i64) -> R<i64> {
    if a.has("t0") {
        let t0 = t0_of(a)?;
        // (Review T31-12: `KpfBackedOpenLeg` takes an opening of any time up to its coin's landing, and the members sign the
        // grid's times alone.)
        if coin.is_some() && t0.rem_euclid(GRID_DAA) != 0 {
            eprintln!("WARNING: a leg opening of the time {t0}, which is no time of the members' grid (a multiple of {GRID_DAA}): its price point cannot be cited, so anyone disputes it and it is undone, for fees");
        }
        return Ok(t0);
    }
    // (A statement of the feed's last grid time: held to the chain where there is a node: a time the chain is more than
    // seventy DAA past would land outside the max delay.)
    if a.has("feed-log") && coin.is_none() {
        let tick = tick_pick(a)?.0;
        if let Ok(now) = daa_now(node) {
            if now < tick || now - tick > 70 {
                return Err(format!("REFUSED: the feed's grid time {tick} is {} DAA from the chain's time: a statement lands within its max delay of its time; run the command again", now - tick));
            }
        }
        return Ok(tick);
    }
    let now = daa_now(node)?;
    match coin {
        None => Ok(now - 10),
        // (The last time of the grid no later than ten DAA before the coin's score as it is seen, where the opening is
        // still built within its max delay less forty of it: what is given away here is taken from the seconds the
        // command has to build and send. Review T22, A3; review T31-4.)
        Some(c) => entry_t0(c as i64, now, late).ok_or_else(|| {
            let g = (c as i64 - 10).div_euclid(GRID_DAA) * GRID_DAA;
            format!("REFUSED: the funder's first coin landed at {c}, {} DAA after the time of the members' grid before it ({g}), and the chain is {} DAA past that time. A leg opening is of a time of the grid no later than its coin, and lands within {late} DAA of it: send yourself a coin just after a time of the grid (`kpf key send --to OWN-ADDRESS --amount 1` when the chain's DAA score is 10 to 20 past a multiple of {GRID_DAA}), wait a few seconds, and run this again (or say --t0); with --submit and a node the command sends it itself", c as i64 - g, now - g)
        }),
    }
}

/// With a node: waits, twelve seconds at the most, until the chain is fifteen to twenty-five DAA BEFORE a time of
/// the members' grid, so that a coin sent now (accepted in thirty to fifty DAA) lands five to thirty-five DAA after
/// that time, and an opening of that time is built within forty DAA of it (reviews T31-4, T31-11: sent just after a
/// time of the grid, two acceptances did not fit one max delay).
fn after_grid(node: &mut N) -> R<()> {
    if daa_wait(node, std::time::Duration::from_secs(12), &mut |d| (GRID_DAA - 25..=GRID_DAA - 15).contains(&d.rem_euclid(GRID_DAA)))?.is_some() {
        return Ok(());
    }
    Err(format!("REFUSED: the chain did not come to fifteen to twenty-five DAA before a time of the members' grid (a multiple of {GRID_DAA}) in twelve seconds: run the command again"))
}

/// A user's statement on a reserve-backed position is of a time no earlier than the one its position says: after a statement
/// of its user's, that statement's time and twice the longest a statement lives (two max delays and four dispute
/// periods). Said here with the time and how long it is: the rule's refusal names three causes and not which (live
/// run 27: an opening after a close was refused for minutes, and nothing said why).
fn quiet_over(x: &Position, t0: i64) -> R<()> {
    if x.reserve.is_some() && t0 < x.b_counter_margin {
        let d = x.b_counter_margin - t0;
        return Err(format!("REFUSED: this position's user states nothing of a time before {} (its last statement's time and twice the longest a statement lives: two max delays and four dispute periods). That is {d} DAA after this statement's time, about {} s at ten a second: nothing is sent. An offer of the position, or a take of it, waits for nothing", x.b_counter_margin, d / 10 + 1));
    }
    Ok(())
}

/// The chain's time for what a leg owes for being held to date (docs 15.19): `--now DAA`, or the node's. `None`
/// with neither: nothing owed is counted.
fn now_of(a: &Args, node: &mut N) -> R<Option<i64>> {
    if a.has("now") {
        return Ok(Some(int_or(a, "now", 0)?));
    }
    Ok(daa_now(node).ok())
}

/// What a futures leg owes for being held, to `now`; nothing where no time is said.
fn fee_to(l: &XLeg, now: Option<i64>) -> i128 {
    now.and_then(|t| kpf_protocol::backed::fee_at(l, t)).unwrap_or(0) as i128
}

/// `fee_to` where it is known: `None` of a leg with a fee where no time is said (review T38b-3: the fee owed is then
/// not nothing, and is not said as nothing).
fn fee_known(l: &XLeg, now: Option<i64>) -> Option<i128> {
    if now.is_none() && kpf_protocol::backed::fee_unit(l) != 0 {
        return None;
    }
    Some(fee_to(l, now))
}

/// What a taker of a leg is told it pays or is paid by the day (docs/DESIGN-SWITCHES.md, A.6, the fourth row; B.5), where
/// it has a fee.
fn paid_fee(l: &XLeg, units: i64, at: i128) -> String {
    let f = kpf_protocol::backed::fee_of_a(l);
    if f == 0 || l.scale <= 0 {
        return String::new();
    }
    let day = kpf_protocol::bilateral::worth(units, f.abs(), l.scale);
    let bps = crate::entrance::bps_of(f.abs(), at.clamp(0, i64::MAX as i128) as i64);
    let end = kpf_protocol::backed::fee_end(l);
    if f > 0 {
        format!(". You pay the side behind the reserve {bps} basis points of your entry's notional a day: {} KAS a day at these units ({} KAS a unit), off what the leg gains, until DAA {end}, paid where it leaves or is called", fmt_kas(day as i128), fmt_kas(f as i128))
    } else {
        format!(". The side behind the reserve pays you {bps} basis points of your entry's notional a day: {} KAS a day at these units ({} KAS a unit), in what the leg gains, until DAA {end}, paid where it leaves or the reserve is called", fmt_kas(day as i128), fmt_kas(-f as i128))
    }
}

/// What is said of a leg's fee, where it has one: who pays whom a day, from when until when (docs/DESIGN-SWITCHES.md,
/// B.5).
fn fee_text(l: &XLeg) -> String {
    use kpf_protocol::backed::{fee_day, fee_end, fee_from, fee_of_a};
    let f = fee_of_a(l);
    match fee_day(l) {
        Some(c) if f != 0 => format!(", its fee: {} pays {} KAS a day ({} a unit) from DAA {} until DAA {}", if f > 0 { "the side in the position" } else { "the side behind the reserve" }, fmt_kas(c as i128), fmt_kas(f.abs() as i128), fee_from(l).unwrap_or(0), fee_end(l)),
        _ => String::new(),
    }
}

/// What each side of an entry with a fee is told before it signs (docs/DESIGN-SWITCHES.md, B.5, item 11).
fn fee_told(l: &XLeg) -> Vec<String> {
    use kpf_protocol::backed::{fee_bound, fee_day, fee_end, fee_from, fee_of_a};
    let (f, day, from, end) = (fee_of_a(l), fee_day(l).unwrap_or(0), fee_from(l).unwrap_or(0), fee_end(l));
    let bps = crate::entrance::bps_of(f.abs(), l.entry);
    let days = crate::args::fmt_units(((end - from).max(0) as i128) * 100 / 864_000, 100);
    if f > 0 {
        vec![
            format!("THE FEE: the side in the position pays the side behind the reserve {bps} basis points of the entry's notional a day: {} KAS a day ({} KAS a unit), from DAA {from} until DAA {end} ({days} days), off what the leg gains, paid where the leg leaves or is called", fmt_kas(day as i128), fmt_kas(f as i128)),
            "  the side behind the reserve is paid it there; nothing is held for it".into(),
        ]
    } else if f < 0 {
        vec![
            format!("THE FEE: the side behind the reserve pays the side in the position {bps} basis points of the entry's notional a day: {} KAS a day ({} KAS a unit), from DAA {from} until DAA {end} ({days} days; 30 at the most)", fmt_kas(day as i128), fmt_kas(-f as i128)),
            format!("  the side behind the reserve: {} KAS off its reserve's equity at the entry, until the leg leaves; at a constant price nothing more by this fee; it ends earlier only by the other side's leaving or the reserve's call", fmt_kas(fee_bound(l).unwrap_or(0) as i128)),
            format!("  the side in the position: paid in what the leg gains, where the leg leaves or the reserve is called and nowhere else (no mark asks it); to go on after DAA {end}, the two sides sign a new entry"),
        ]
    } else {
        vec![]
    }
}

fn leg_line(l: &XLeg) -> String {
    let (units, market) = (crate::args::fmt_units(l.size as i128, l.scale as i128), &to_hex(&l.market)[..8]);
    match kpf_protocol::thin::option_of(l) {
        Some((c, strike)) => format!("{} {} on {units} units of market {market} struck at {} KAS, last counted at {} KAS", if c % 2 == 1 { "holds a" } else { "wrote a" }, if c <= kpf_protocol::thin::CALL_WRITTEN { "call" } else { "put" }, fmt_kas(strike as i128), fmt_kas(l.entry as i128)),
        None => format!("{} {units} units of market {market} from {} KAS{}", if l.dir == kpf_protocol::state::LONG { "long" } else { "short" }, fmt_kas(l.entry as i128), fee_text(l)),
    }
}

fn show(o: &PosObj, net: Network) {
    println!("{}: state hash {}", o.kind(), to_hex(&o.hash()));
    match o {
        PosObj::Position(x) => show_position(x, net),
        PosObj::Reserve(s) => show_reserve(s, net),
        PosObj::Left(n) => {
            let what = if n.asked >= 0 { format!("the reserve is asked {} KAS for {}", fmt_kas(n.asked as i128), p2pk_address(&n.key, net)) } else { format!("it holds {} KAS that the position paid", fmt_kas(-(n.asked as i128))) };
            println!("  to the reserve {}: {} leg(s) left; {what}", to_hex(&n.sid), n.legs.len());
            for l in &n.legs {
                println!("    {}", leg_line(l));
            }
        }
        PosObj::Rest(n) => println!("  to the reserve {}: {} KAS still owed to {}", to_hex(&n.sid), fmt_kas(n.amount as i128), p2pk_address(&n.key, net)),
        PosObj::Mark(n) => {
            println!("  to the reserve {}: a leg marked, its entry now at {}; the reserve is asked {} KAS for {}", to_hex(&n.sid), n.entry, fmt_kas(n.asked as i128), p2pk_address(&n.key, net));
            println!("    {}", leg_line(&n.leg));
        }
        PosObj::VaultNote(n) => println!("  a vault note: the token leg of the chain {} left its position; its vault pays {}", to_hex(&n.chain), p2pk_address(&n.key, net)),
        PosObj::Owed(n) => println!("  to the reserve {}: {} KAS paid of what a position owed it", to_hex(&n.sid), fmt_kas(n.amount as i128)),
        PosObj::Marked(m) => {
            println!("  under a leg opening that ended: its last leg was not opened (`kpf leg cancel` undoes it)");
            show_position(&m.0, net);
        }
        PosObj::Unentered(n) => {
            println!("  to the reserve {}: a leg was not opened; it asks nothing", to_hex(&n.sid));
            println!("    {}", leg_line(&n.leg));
        }
        PosObj::Liquidated { note: n, young } => {
            println!("  to the called reserve {}: {} leg(s) left under its call; {} KAS asked for {} ({} KAS of it of young legs)", to_hex(&n.sid), n.legs.len(), fmt_kas(n.asked as i128), p2pk_address(&n.key, net), fmt_kas(*young as i128));
            for l in &n.legs {
                println!("    {}", leg_line(l));
            }
        }
        PosObj::Offer(o) => println!("  of the reserve {}: the position of the state {} is taken by whoever pays {} KAS to {}", to_hex(&o.sid), to_hex(&o.position), fmt_kas(o.price as i128), p2pk_address(&o.key, net)),
        PosObj::Bid(b) => println!("  of the reserve {}: {} takes positions of one {} leg, {} more of its units, and pays their coins and what the leg gained at {} KAS a unit (coins a unit {} KAS at the most; worth a unit {} KAS at the least; {})", to_hex(&b.sid), p2pk_address(&b.key, net), if b.direction == kpf_protocol::state::LONG { "long" } else { "short" }, b.left, fmt_kas(b.price as i128), fmt_kas(b.cmax as i128), fmt_kas(b.floor as i128), match b.fmax {
            f if f > 0 => format!("a leg whose fee its bidder pays, {} KAS a unit a day at the most, or that pays it; its fee counted to DAA {}", fmt_kas(f as i128), b.upto),
            f if f < 0 => format!("only a leg whose fee is paid to its bidder, {} KAS a unit a day at the least; its fee counted to DAA {}", fmt_kas(-f as i128), b.upto),
            _ => format!("a leg with no fee, or one whose fee is paid to its bidder, counted to DAA {}", b.upto),
        }),
        PosObj::Vault(v) => println!("  the vault of {} of the token {} for a token leg of a position under the id {}", v.amount, to_hex(&v.token.id), to_hex(&v.rid)),
        PosObj::Called(c) => println!("  the call of the reserve {} at the time {}: {} price(s)", to_hex(&c.sid), c.time, c.list().len()),
        PosObj::Claim(c) => println!("  on the called reserve {}: {} KAS of the first class ({} paid) and {} of the second ({} paid) to {}", to_hex(&c.sid), fmt_kas(c.amount1 as i128), fmt_kas(c.paid1 as i128), fmt_kas(c.amount2 as i128), fmt_kas(c.paid2 as i128), p2pk_address(&c.key, net)),
        PosObj::Statement { on, st, said } => show_stated(on, st, said, None, net),
        PosObj::Pointed { on, q, said } => show_stated(on, &q.st, said, Some((q.disputer, q.point)), net),
    }
}

fn show_position(x: &Position, net: Network) {
    println!("  A {} margin {} KAS", p2pk_address(&x.a_key, net), fmt_kas(x.a_margin as i128));
    println!("  B {} margin {} KAS", p2pk_address(&x.b_key, net), fmt_kas(x.b_margin as i128));
    for (i, l) in x.legs.iter().enumerate() {
        println!("  leg {}: A is {}", i + 1, leg_line(l));
    }
    if x.legs.is_empty() {
        println!("  no leg");
    }
    match x.reserve {
        Some(sid) => println!("  backed by the reserve {}: side B is paid by ledger notes to it, and what the pot cannot pay A is owed by it", to_hex(&sid)),
        None => println!("  backed by no reserve"),
    }
    // (A reserve-backed position's statements have a floor, and a close's or a mark's 5 KAS more: docs 15.21.)
    match x.reserve {
        Some(_) => println!(
            "  a statement on it waits {} DAA and posts {} KAS; a close or a mark {} KAS, {} of them what its note holds for the user, paid back when the note is applied",
            x.dispute_period,
            fmt_kas(x.c_bond() as i128),
            fmt_kas(x.c_bond_for(kpf_protocol::backed::KIND_C_LEG_CLOSE, 0) as i128),
            fmt_kas(kpf_protocol::reserve::NOTE_BACK as i128)
        ),
        None => println!("  a statement on it waits {} DAA and posts {} KAS", x.dispute_period, fmt_kas(x.bond() as i128)),
    }
}

fn show_reserve(s: &Reserve, net: Network) {
    println!("  id {}", to_hex(&s.sid));
    println!("  owner {} holds {} KAS in it", p2pk_address(&s.owner, net), fmt_kas(s.held as i128));
    for (i, r) in s.rows.iter().enumerate() {
        if !r.no_market() {
            println!("  row {}: market {}: net {} units, gross {}", i + 1, &to_hex(&r.key.market)[..8], crate::args::fmt_units(r.net as i128, r.scale as i128), crate::args::fmt_units(r.gross as i128, r.scale as i128));
        }
    }
    println!("  a withdrawal waits {} DAA and posts {} KAS", s.dispute_period, fmt_kas(s.bond() as i128));
}

fn show_stated(on: &Host, st: &Statement, said: &[u8], pointed: Option<([u8; 32], i64)>, net: Network) {
    let kind = match st.kind {
        KIND_POSITION_WITHDRAW => "a withdrawal",
        KIND_POSITION_LIQUIDATE => "a partial liquidation",
        KIND_POSITION_CLOSE => "a leg close by its party's statement",
        KIND_RESERVE_WITHDRAW => "a withdrawal",
        kpf_protocol::reserve::KIND_CALL => "a call of a reserve",
        kpf_protocol::backed::KIND_C_WITHDRAW => "a withdrawal of a reserve-backed position",
        kpf_protocol::backed::KIND_C_LEG_CLOSE => "a leg close of a reserve-backed position",
        kpf_protocol::backed::KIND_C_LIQUIDATE => "a partial liquidation of a reserve-backed position",
        kpf_protocol::backed::KIND_C_ENTER => "a leg opening in a reserve-backed position",
        kpf_protocol::backed::KIND_C_SPLIT => "a split of a reserve-backed position: a leg leaves for a position of its own",
        kpf_protocol::backed::KIND_C_MARK => "a mark of a reserve-backed position: a leg's entry moved, what it gained asked of the reserve",
        kpf_protocol::backed::KIND_C_TOK_OUT => "tokens leave a reserve-backed position",
        kpf_protocol::backed::KIND_C_TOK_SOLD => "tokens of a reserve-backed position sold in a partial liquidation",
        _ => "of no kind",
    };
    println!("  {kind}, stated by {} for the time {} with a bond of {} KAS; applied after {} DAA undisputed", p2pk_address(&st.stater_key, net), st.t0, fmt_kas(st.bond as i128), st.dispute_period);
    // (Docs 15.21: where the statement writes the note the rule writes, the entry after the first.)
    let back = if st.outs.list().len() >= 2 && st.outs.is_note(1) { kpf_protocol::reserve::note_back(st.kind, st.bond) } else { 0 };
    if back > 0 {
        println!("  {} KAS of the bond are what its note holds for its user: paid to the user's key when the note is applied to the reserve, and back to the stater where the statement is voided or a point of it nobody answers", fmt_kas(back as i128));
    }
    match on {
        Host::Reserve(_) => {
            if let Some(d) = Draw::read(said) {
                println!("  withdraws {} KAS at the prices {}", fmt_kas(d.amount as i128), d.prices.iter().map(|p| fmt_kas(*p as i128)).collect::<Vec<_>>().join(" / "));
            }
        }
        Host::Position(_) => {
            if let Some(tk) = PosWithdraw::read(said) {
                println!("  side {}, amount {} KAS, leg that leaves: {}, prices {}", word(tk.side), fmt_kas(tk.amount as i128), if tk.skip == 0 { "none".to_string() } else { tk.skip.to_string() }, tk.rows.iter().map(|r| fmt_kas(r.a as i128)).collect::<Vec<_>>().join(" / "));
            }
        }
        Host::Marked(m) => println!("  a leg is opened: the position has {} with it", m.0.legs.len()),
    }
    for (i, o) in st.outs.list().iter().enumerate() {
        println!("  output {i}: {} KAS to {}", fmt_kas(o.value as i128), if o.key { p2pk_address(&o.to, net) } else if st.outs.is_note(i) { format!("a note {}", &to_hex(&o.to)[..16]) } else { format!("the object as {}", &to_hex(&o.to)[..16]) });
    }
    if let Some((d, point)) = pointed {
        println!("  DISPUTED at the point {point} by {}", p2pk_address(&d, net));
    }
}

/// The first point of the statement that is wrong at the prices `c` (the committee's, as whoever looks has them).
fn wrong_point(on: &Host, st: &Statement, said: &[u8], c: &[i64]) -> R<Option<i64>> {
    match on {
        Host::Reserve(s) => {
            let d = Draw::read(said).ok_or("the statement's bytes are not a withdrawal's")?;
            let c: [i64; RESERVE_ROWS] = c.try_into().map_err(|_| "a reserve has four rows: four prices (0 for a row with no market)".to_string())?;
            if st.kind == kpf_protocol::reserve::KIND_CALL {
                return Ok(s.call_wrong_point(&d, &st.stater_key, &st.outs, st.held, st.t0, c));
            }
            Ok(s.draw_wrong_point(&d, &st.stater_key, &st.outs, st.held, st.t0, &c))
        }
        Host::Position(x) if x.reserve.is_some() => {
            let s = kpf_protocol::backed::CSaid::read(said).ok_or("the statement's bytes are not a reserve-backed position's")?;
            Ok(x.c_wrong_point(st.kind, &s, &st.stater_key, &st.outs, st.held, st.t0, c))
        }
        Host::Position(x) => {
            let tk = PosWithdraw::read(said).ok_or("the statement's bytes are not a withdrawal's or a liquidation's")?;
            if c.len() != x.legs.len() {
                return Err(format!("the position has {} legs: as many prices", x.legs.len()));
            }
            Ok(x.wrong_point_of(st.kind, &tk, &st.stater_key, &st.outs, st.held, c))
        }
        Host::Marked(m) => {
            let s = kpf_protocol::backed::CEnterSaid::read(said).ok_or("the statement's bytes are not a leg opening's")?;
            Ok(Position::c_enter_wrong_point(m, &s, &st.stater_key, &st.outs, st.held, st.t0, c))
        }
    }
}

/// `show`: a position, a reserve, a note or a statement; and of a statement, with `--prices` (the committee's for
/// its time, one a leg or a row), the first point of it that is wrong.
pub fn show_cmd(a: &Args) -> R<()> {
    a.only(&["object", "node", "network", "prices"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let l = aload(a, "object", &mut node, net)?;
    show(&l.obj, net);
    println!("holds {} KAS, of library {}", fmt_kas(l.f.amount as i128), to_hex(&l.lib));
    let (on, st, said) = match &l.obj {
        PosObj::Statement { on, st, said } => (on, st, said),
        PosObj::Pointed { on, q, said } => (on, &q.st, said),
        PosObj::Reserve(s) if a.has("prices") => {
            let p: [i64; RESERVE_ROWS] = prices_of(a, RESERVE_ROWS, "a reserve")?.try_into().expect("four");
            match s.requirement(&p) {
                Some(need) => println!("at these prices it is asked {} KAS and holds {}: {} KAS can be withdrawn", fmt_kas(need as i128), fmt_kas(s.held as i128), fmt_kas(s.draw_max(&p) as i128)),
                None => println!("at these prices its requirement is not computed (a market with no price within its limit, or numbers beyond what a script computes)"),
            }
            return Ok(());
        }
        _ => return Ok(()),
    };
    if a.has("prices") {
        let n = match on {
            Host::Reserve(_) => RESERVE_ROWS,
            Host::Position(x) => x.legs.len(),
            Host::Marked(m) => m.0.legs.len(),
        };
        match wrong_point(on, st, said, &prices_of(a, n, "the statement")?)? {
            None => println!("at these prices the statement is the rule's"),
            Some(p) => println!("at these prices the statement is WRONG at the point {p} (0 its end; on a position 2i-1 the row i, 2i the price of the row i; on a reserve r the price of the row r): `kpf statement dispute --statement FILE --point {p}`"),
        }
    }
    Ok(())
}

/// `reserve open`: the funder opens a reserve of the library `--lib` through an anchor of its registry, holding
/// `--held` KAS. Its terms are those of the market `--market1` (the maintenance rate is the rate on the net, the
/// liquidation fee's rate the rate on the gross); a withdrawal from it waits `--dispute-period` and posts `--bond-bps` of
/// what it holds.
pub fn reserve_open_cmd(a: &Args) -> R<()> {
    // (No `--exit-daa`: where a position has its expiry a reserve says the time before which no withdrawal is stated,
    // and it opens saying none.)
    only(a, &["market1", "held", "lib", "lib-unchecked", "dispute-period", "bond-bps", "anchor", "script", "registry", "registry-unchecked"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let lib = lib_of(a)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let m = cmarket_from(a.need("market1")?)?.0;
    // (No script holds a reserve's terms to anything: `KpfResOpen` writes what it is given. With a tolerance
    // below nothing the upper level of a requirement is below the lower, and a maintenance rate below three
    // tolerances has a rate on the gross of nothing. Review T23, L4; docs 15.23.)
    let t = terms_of(&m, None);
    if t.g_bps < 0 || t.mmr_bps > 10_000 || t.mmr_bps < t.g_bps.saturating_mul(3) || t.liq_fee_bps < 0 || t.liq_fee_bps > t.mmr_bps - t.g_bps {
        return Err(format!("the market's terms open no reserve: the tolerance ({} bps) is nothing or more, the maintenance rate ({} bps) three tolerances or more and the whole at the most, and the liquidation fee ({} bps) within the maintenance rate less the tolerance", t.g_bps, t.mmr_bps, t.liq_fee_bps));
    }
    // (Step 1: no reserve of a dispute period below 600 DAA, which `KpfResOpen` refuses: every statement on it, and
    // on every position under it, would be refused. Z12.)
    let dispute_daa = int_or(a, "dispute-period", kpf_protocol::thin::DISPUTE_MIN)?;
    period_holds("--dispute-period", dispute_daa)?;
    let anchor = anchor_of(a, &lib, &mut node, net)?;
    let s = script_of(a, &lib, "KpfResOpen", &mut node, net)?;
    // (A reserve is of one committee: the market's, whose prices every position under it is counted at.)
    let (b, reserve) = tb::reserve_open(&lib, &anchor, &s, terms_of(&m, None), m.committee_id, fk, price(a, "held")?, 0, dispute_daa, int_or(a, "bond-bps", 1_000)?, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    show(&PosObj::Reserve(reserve), net);
    println!("seed {} (a position under this reserve is opened with it and the market's file: position open --seed --market1; the reserve's id is the hash of it, of the committee, and of the terms and periods every position under it has)", to_hex(&tb::reserve_seed(&anchor)));
    adone(a, "reserve open", &b, &keys, net, &mut node, &lib, &[PosObj::Reserve(reserve)], &["KpfResOpen"])
}

/// `reserve deposit`: the funder adds `--amount` KAS to what the reserve `--reserve` holds.
pub fn reserve_deposit_cmd(a: &Args) -> R<()> {
    only(a, &["reserve", "amount", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, reserve) = reserve_of(a, &mut node, net)?;
    let s = script_of(a, &l.lib, "KpfBackedDeposit", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, next) = tb::reserve_deposit(&l.lib, &alive(&l, reserve, false)?, &s, price(a, "amount")?, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    show(&PosObj::Reserve(next), net);
    adone(a, "reserve deposit", &b, &keys, net, &mut node, &l.lib, &[PosObj::Reserve(next)], &["KpfBackedDeposit"])
}

/// `reserve withdraw`: the reserve's holder states that it withdraws `--amount` KAS (default: all above the reserve's requirement,
/// less `--leave`) at the prices `--prices` (four, one a row; 0 for a row with no market) of the time `--t0`. Applied
/// after the reserve's dispute period (`statement apply`). Apply every ledger note first: a note that landed
/// before the statement and is not applied ends it and loses the bond.
pub fn reserve_withdraw_cmd(a: &Args) -> R<()> {
    only(a, &["reserve", "amount", "leave", "prices", "t0", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, reserve) = reserve_of(a, &mut node, net)?;
    period_holds("the reserve", reserve.dispute_period)?;
    let p: [i64; RESERVE_ROWS] = prices_of(a, RESERVE_ROWS, "a reserve")?.try_into().expect("four");
    let amount = if a.has("amount") { price(a, "amount")? } else { (reserve.draw_max(&p) - price_or(a, "leave", 0)?).max(0) };
    let s = script_of(a, &l.lib, "KpfStmtState", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if fk != reserve.owner {
        return Err("REFUSED: a withdrawal is stated by the reserve's holder alone (the funder is not): `KpfStmtState` refuses it".into());
    }
    let (b, st, d) = tb::reserve_withdraw(&l.lib, &alive(&l, reserve, false)?, &s, amount, p, on_grid(t0_of(a)?)?, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let said = reserve.traced(&d, false).ok_or("the reserve's rows at these prices are beyond what is counted")?.said();
    let o = PosObj::Statement { on: Host::Reserve(reserve), st, said };
    show(&o, net);
    adone(a, "reserve withdraw", &b, &keys, net, &mut node, &l.lib, &[o], &["KpfStmtState"])
}

/// `reserve apply-note`: anyone applies the note `--ledger-note` to its reserve `--reserve`: legs that left a position (of itself, or
/// by a call close: the reserve's rows change, and what the note asks is paid, or owed), a leg that
/// was not opened, or what a user is owed (an IOU, or a claim on a called reserve: the reserve pays it, as
/// far as it holds; a claim once no row has a unit and the funder's coin landed at the time of the claims).
pub fn reserve_apply_note_cmd(a: &Args) -> R<()> {
    only(a, &["reserve", "ledger-note", "script", "scripts", "void"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, reserve) = reserve_of(a, &mut node, net)?;
    let nl = aload(a, "ledger-note", &mut node, net)?;
    if nl.lib != l.lib {
        return Err("--ledger-note is of another library than the reserve".into());
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let payer = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let live = alive(&l, reserve, false)?;
    // (`--void K`: the leg K of the note is a leg of no row of the reserve (a statement that was not the rule's,
    // and that nobody disputed, wrote it): the note is spent, and the reserve holds what the note held for it.)
    if a.has("void") {
        let k = usize::try_from(int_or(a, "void", 1)? - 1).map_err(|_| "--void names a leg of the note: 1, 2, ...".to_string())?;
        let (note, tag, young, nhash) = match nl.obj.clone() {
            PosObj::Left(n) => { let h = n.hash(); (n, kpf_protocol::reserve::NOTE_LEFT, 0, h) }
            PosObj::Liquidated { note, young } => { let h = note.hash_step(young); (note, kpf_protocol::reserve::NOTE_LIQUIDATE, young, h) }
            PosObj::Unentered(u) => (u.as_left(), 8, 0, u.hash()),
            other => return Err(format!("--ledger-note is a {}: a ledger note that legs left, or that a leg was not opened, is spent so", other.kind())),
        };
        let Some(leg) = note.legs.get(k) else { return Err("--void names a leg the note has not".into()) };
        let holds = nl.f.amount as i64;
        let (name, b, next) = if kpf_protocol::thin::option_of(leg).is_some() {
            let bk = books_of(a, "reserve", &reserve)?;
            let s = script_in(a, &l.lib, "KpfResVoidLeftOption", &mut node, net)?;
            let b = tb::void_left_option(&l.lib, &live, &bk, &alive(&nl, note.clone(), false)?, &note, nhash, tag, young, k, &s, payer).map_err(e)?;
            ("KpfResVoidLeftOption", b, reserve.voided_d(&bk, &note, holds).unwrap_or(reserve))
        } else {
            let s = script_in(a, &l.lib, "KpfResVoidLeft", &mut node, net)?;
            let b = match nl.obj.clone() {
                PosObj::Unentered(u) => tb::void_unentered(&l.lib, &live, &alive(&nl, u, false)?, &s, payer),
                _ => tb::void_left_called(&l.lib, &live, &alive(&nl, note.clone(), false)?, tag, young, k, &s, payer),
            }
            .map_err(e)?;
            ("KpfResVoidLeft", b, reserve.voided_holding(&note, holds).unwrap_or(reserve))
        };
        println!("the note is spent: its leg {} is of no row of the reserve", k + 1);
        return adone(a, "reserve apply-note", &b, &keys, net, &mut node, &l.lib, &[PosObj::Reserve(next)], &[name]);
    }
    let called = reserve.called != 0;
    let dated = |legs: &[XLeg]| legs.iter().any(|x| kpf_protocol::thin::option_of(x).is_some());
    let mut ledger = None;
    let mut objs = vec![];
    let (name, b, next): (&'static str, OBuilt, Reserve) = match nl.obj.clone() {
        // (A ledger note that legs left: a position's own, or a call close's, which only a called reserve takes.)
        PosObj::Left(_) | PosObj::Liquidated { .. } => {
            let (note, tag, young) = match nl.obj.clone() {
                PosObj::Liquidated { note, young } => (note, kpf_protocol::reserve::NOTE_LIQUIDATE, young),
                PosObj::Left(note) => (note, kpf_protocol::reserve::NOTE_LEFT, 0),
                _ => unreachable!(),
            };
            if tag == kpf_protocol::reserve::NOTE_LIQUIDATE && !called {
                return Err("REFUSED: the ledger note of a call close is applied to the called reserve".into());
            }
            let (one, n) = (note.legs.len() == 1, alive(&nl, note.clone(), false)?);
            match (called, dated(&note.legs)) {
                (false, false) => {
                    let name = tb::left_script_on(&reserve, note.legs.len());
                    let (b, next, rest) = tb::apply_left(&l.lib, &live, &n, &script_in(a, &l.lib, name, &mut node, net)?, payer).map_err(e)?;
                    objs.extend(rest.map(PosObj::Rest));
                    (name, b, next)
                }
                (false, true) => {
                    let name = if one { "KpfResApplyLeftOption" } else { "KpfResApplyLeftManyOption" };
                    let (b, next, after, rest) = tb::apply_left_option(&l.lib, &live, &books_of(a, "reserve", &reserve)?, &n, &script_in(a, &l.lib, name, &mut node, net)?, payer).map_err(e)?;
                    ledger = Some(after);
                    objs.extend(rest.map(PosObj::Rest));
                    (name, b, next)
                }
                (true, false) => {
                    let name = tb::left_script_on(&reserve, note.legs.len());
                    let (b, next, claim) = tb::apply_left_called(&l.lib, &live, &n, tag, young, &script_in(a, &l.lib, name, &mut node, net)?, payer).map_err(e)?;
                    objs.extend(claim.map(PosObj::Claim));
                    (name, b, next)
                }
                (true, true) => {
                    let name = if one { "KpfResApplyLeftOptionCalled" } else { "KpfResApplyLeftManyOptionCalled" };
                    let (b, next, after, claim) = tb::apply_left_option_called(&l.lib, &live, &books_of(a, "reserve", &reserve)?, &n, tag, young, &script_in(a, &l.lib, name, &mut node, net)?, payer).map_err(e)?;
                    ledger = Some(after);
                    objs.extend(claim.map(PosObj::Claim));
                    (name, b, next)
                }
            }
        }
        PosObj::Rest(note) if called => {
            let (b, next, paid) = tb::call_pay_iou(&l.lib, &live, &alive(&nl, note, false)?, &script_in(a, &l.lib, "KpfResCallPay", &mut node, net)?, payer).map_err(e)?;
            println!("the called reserve pays {} KAS of the IOU", fmt_kas(paid as i128));
            ("KpfResCallPay", b, next)
        }
        PosObj::Rest(note) => {
            let (b, next, rest) = tb::pay_iou(&l.lib, &live, &alive(&nl, note, false)?, &script_in(a, &l.lib, "KpfResPayIou", &mut node, net)?, payer).map_err(e)?;
            objs.extend(rest.map(PosObj::Rest));
            ("KpfResPayIou", b, next)
        }
        PosObj::Claim(note) => {
            if let Some(t) = reserve.claims_time() {
                println!("a called reserve pays its claims from the time {t}, once no row of it has a unit: the funder's first coin landed at or after it");
            }
            let (b, next, paid, left) = tb::call_pay_claim(&l.lib, &live, &alive(&nl, note, false)?, &script_in(a, &l.lib, "KpfResCallPay", &mut node, net)?, payer).map_err(e)?;
            println!("the called reserve pays {} KAS of the claim{}", fmt_kas(paid as i128), if left.is_some() { ": it is not whole, and goes on" } else { ": it is whole" });
            objs.extend(left.map(PosObj::Claim));
            ("KpfResCallPay", b, next)
        }
        // (The note that a leg was marked: the reserve's ledger has it at its new entry, and what it gained is paid,
        // or owed: a claim under a call.)
        PosObj::Mark(note) => {
            let name = tb::mark_script_on(&reserve);
            let s = script_in(a, &l.lib, name, &mut node, net)?;
            let n = alive(&nl, note, false)?;
            if called {
                let (b, next, claim) = tb::apply_mark_called(&l.lib, &live, &n, &s, payer).map_err(e)?;
                objs.extend(claim.map(PosObj::Claim));
                (name, b, next)
            } else {
                let (b, next, rest) = tb::apply_mark(&l.lib, &live, &n, &s, payer).map_err(e)?;
                objs.extend(rest.map(PosObj::Rest));
                (name, b, next)
            }
        }
        // (What was paid of what a position owed: the reserve holds it.)
        PosObj::Owed(note) => {
            let (b, next) = tb::owed_apply(&l.lib, &live, &alive(&nl, note, false)?, &script_in(a, &l.lib, "KpfBackedPayOwed", &mut node, net)?, payer).map_err(e)?;
            ("KpfBackedPayOwed", b, next)
        }
        // (The note that a leg was not opened: the leg is taken out of the ledger at its entry, and nothing is paid.)
        PosObj::Unentered(note) if dated(&[note.leg]) => {
            let (bk, n) = (books_of(a, "reserve", &reserve)?, alive(&nl, note, false)?);
            let name = if called { "KpfResApplyLeftOptionCalled" } else { "KpfResApplyLeftOption" };
            let s = script_in(a, &l.lib, name, &mut node, net)?;
            let (b, next, after) = if called { tb::apply_unentered_option_called(&l.lib, &live, &bk, &n, &s, payer) } else { tb::apply_unentered_option(&l.lib, &live, &bk, &n, &s, payer) }.map_err(e)?;
            ledger = Some(after);
            (name, b, next)
        }
        PosObj::Unentered(note) => {
            let name = tb::left_script_on(&reserve, 1);
            let (b, next) = tb::apply_unentered(&l.lib, &live, &alive(&nl, note, false)?, &script_in(a, &l.lib, name, &mut node, net)?, payer).map_err(e)?;
            (name, b, next)
        }
        other => return Err(format!("--ledger-note is a {}, not a ledger note to a reserve", other.kind())),
    };
    show(&PosObj::Reserve(next), net);
    for o in &objs {
        match o {
            PosObj::Rest(r) => println!("the reserve paid what it held: {} KAS are still owed, and an IOU goes on with them", fmt_kas(r.amount as i128)),
            PosObj::Claim(c) => println!("a claim on the called reserve: {} KAS of the first class, {} of the second", fmt_kas(c.amount1 as i128), fmt_kas(c.amount2 as i128)),
            _ => {}
        }
    }
    objs.insert(0, PosObj::Reserve(next));
    adone_with(a, "reserve apply-note", &b, &keys, net, &mut node, &l.lib, &objs, &[name], ledger.as_ref())
}

/// A command's script where the command has one of several (a note's, by its kind and the reserve's form): the file
/// `--script`, the copy of that name in the folder `--scripts DIR` (as a genesis writes them: with no node there
/// is no other way to it), or the copy found at the node. Review T27, 1.
fn script_in(a: &Args, lib: &[u8; 32], name: &'static str, node: &mut N, net: Network) -> R<tb::LibScript> {
    if let (None, Some(dir)) = (a.get("script"), a.get("scripts")) {
        let want = format!("-script-{name}.json");
        if let Some(f) = std::fs::read_dir(dir).ok().and_then(|rd| rd.flatten().map(|en| en.path().display().to_string()).find(|f| f.ends_with(&want))) {
            let mut b = a.clone();
            b.set("script", &f);
            return script_of(&b, lib, name, node, net);
        }
    }
    script_of(a, lib, name, node, net)
}

/// `reserve call`: anyone (the funder, who has the terms' fee where the call is applied) states that the reserve
/// `--reserve` stands below its lower level at the prices `--prices` (four, one a row; 0 for a row with no market)
/// of the time `--t0`: a call (docs 14.6). Applied after the reserve's dispute period (`statement apply --reserve FILE`,
/// the reserve's file for the leaves of its tree), every position under it is liquidated at these prices.
pub fn reserve_call_cmd(a: &Args) -> R<()> {
    only(a, &["reserve", "prices", "t0", "script", "no-wait"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, reserve) = reserve_of(a, &mut node, net)?;
    period_holds("the reserve", reserve.dispute_period)?;
    let ledger = books_of(a, "reserve", &reserve)?;
    let p: [i64; RESERVE_ROWS] = stated_prices(a, &mut node, reserve.t.late_daa, RESERVE_ROWS, "a reserve")?.try_into().expect("four");
    let s = script_of(a, &l.lib, "KpfStmtState", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, st, t) = tb::reserve_call_with(&l.lib, &alive(&l, reserve, false)?, &ledger, &s, p, stated_t0(a, &mut node, reserve.t.late_daa)?, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let o = PosObj::Statement { on: Host::Reserve(reserve), st, said: t.said() };
    show(&o, net);
    adone(a, "reserve call", &b, &keys, net, &mut node, &l.lib, &[o], &["KpfStmtState"])
}

/// `reserve call-close`: anyone (the funder, who has the terms' fee) closes the reserve-backed position `--position` under the
/// call `--call` of its reserve: its legs leave at the call's prices (an option leg of an expiry at or before the call
/// stays, as a token leg does: `leg expire` ends it), and the note it writes tells the reserve (`reserve apply-note`).
/// `--position` is the position, or a statement on it of the call's time or after, which the call close ends.
pub fn call_close_cmd(a: &Args) -> R<()> {
    only(a, &["position", "call", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let l = aload(a, "position", &mut node, net)?;
    let cl = aload(a, "call", &mut node, net)?;
    let PosObj::Called(c) = cl.obj.clone() else { return Err(format!("--call is a {}, not a call", cl.obj.kind())) };
    let call = alive(&cl, c, false)?;
    // (A leg opening that was not applied when the call landed: it is ended, and the marked position is left, which
    // `leg cancel` undoes; the position is liquidated after.)
    let entry = match l.obj.clone() {
        PosObj::Statement { on: Host::Marked(m), st, .. } => Some((m, st, None)),
        PosObj::Pointed { on: Host::Marked(m), q, .. } => Some((m, q.st, Some((q.disputer, q.point)))),
        _ => None,
    };
    if let Some((m, st, pointed)) = entry {
        let s = script_of(a, &l.lib, "KpfResCallVoidOpenLeg", &mut node, net)?;
        let (fk, keys, fu) = funding(a, net, &mut node)?;
        let p = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
        let b = match pointed {
            None => tb::call_void_open_leg(&l.lib, &alive(&l, st, true)?, &st, None, &m, &call, &s, p),
            Some((disputer, point)) => tb::call_void_open_leg(&l.lib, &alive(&l, Pointed { st, disputer, point }, true)?, &st, pointed, &m, &call, &s, p),
        }
        .map_err(e)?;
        println!("the leg opening is ended under the call: the marked position is left (`kpf leg cancel` undoes it), and its bonds return");
        return adone(a, "reserve call-close", &b, &keys, net, &mut node, &l.lib, &[PosObj::Marked(m), PosObj::Called(call.s)], &["KpfResCallVoidOpenLeg"]);
    }
    // (A position of one leg has a script of its own, a sixth of the other's lines.)
    let one = match &l.obj {
        PosObj::Position(x) | PosObj::Statement { on: Host::Position(x), .. } | PosObj::Pointed { on: Host::Position(x), .. } => x.legs.len() == 1,
        _ => false,
    };
    // (The script of six legs closes it as well: it is taken where its copy is the one given, or where no copy of
    // the script of one is found, as in a library made before it.)
    let (liquidator, s) = match one.then(|| script_of(a, &l.lib, "KpfResCallCloseOneLeg", &mut node, net)) {
        Some(Ok(s)) => ("KpfResCallCloseOneLeg", s),
        _ => ("KpfResCallClose", script_of(a, &l.lib, "KpfResCallClose", &mut node, net)?),
    };
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let p = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let (b, step) = match l.obj.clone() {
        PosObj::Position(x) => tb::call_close(&l.lib, &alive(&l, x.clone(), false)?, &x, None, &call, &s, p),
        PosObj::Statement { on: Host::Position(x), st, .. } => tb::call_close(&l.lib, &alive(&l, st, true)?, &x, Some((&st, None)), &call, &s, p),
        PosObj::Pointed { on: Host::Position(x), q, .. } => tb::call_close(&l.lib, &alive(&l, q, true)?, &x, Some((&q.st, Some((q.disputer, q.point)))), &call, &s, p),
        o => return Err(format!("--position is a {}: a call close is of a reserve-backed position, or of a statement on one", o.kind())),
    }
    .map_err(e)?;
    println!("liquidated under the call: its legs gained {} KAS (the note asks {}); it pays the reserve {} KAS, and its user has {} KAS", fmt_kas(step.gain as i128), fmt_kas(step.note.asked as i128), fmt_kas(step.pay as i128), fmt_kas(step.user as i128));
    let mut objs = vec![PosObj::Called(call.s), PosObj::Liquidated { note: step.note.clone(), young: step.young }];
    objs.extend(step.after.clone().map(PosObj::Position));
    adone(a, "reserve call-close", &b, &keys, net, &mut node, &l.lib, &objs, &[liquidator])
}

/// `reserve call-end`: anyone ends the call `--call` of the reserve `--reserve`, no row of which has a unit and which
/// has paid its claims all it owes them: the reserve is not called.
pub fn reserve_call_end_cmd(a: &Args) -> R<()> {
    only(a, &["reserve", "call", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, reserve) = reserve_of(a, &mut node, net)?;
    let cl = aload(a, "call", &mut node, net)?;
    let PosObj::Called(c) = cl.obj.clone() else { return Err(format!("--call is a {}, not a call", cl.obj.kind())) };
    let s = script_of(a, &l.lib, "KpfResCallPay", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, next) = tb::end_call(&l.lib, &alive(&l, reserve, false)?, &alive(&cl, c, false)?, &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the call is ended: the reserve is not called");
    show(&PosObj::Reserve(next), net);
    adone(a, "reserve call-end", &b, &keys, net, &mut node, &l.lib, &[PosObj::Reserve(next)], &["KpfResCallPay"])
}

/// `position open`: a reserve-backed position between `--a` (side A, in the position) and `--b` (side B, the owner
/// of the reserve `--reserve`) in the reserve's library, through an anchor of its registry, with side A's coins
/// `--a-margin` and no leg (a reserve-backed position has nothing of a second party's: docs 14.2). Its terms are the
/// reserve's. Both sign: both keys are given here (`--key` twice).
pub fn open_cmd(a: &Args) -> R<()> {
    only(a, &["small", "reserve", "seed", "market1", "a", "b", "a-margin", "dispute-period", "bond-bps", "anchor", "script", "registry", "registry-unchecked", "lib", "lib-unchecked"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, reserve) = reserve_of(a, &mut node, net)?;
    let (a_key, b_key) = (crate::keys::party(a.need("a")?, net)?, crate::keys::party(a.need("b")?, net)?);
    if b_key != reserve.owner {
        return Err("REFUSED: --b is not the holder of --reserve: the reserve applies no note of such a position and pays nothing it owes".into());
    }
    holds(a, "a position", price(a, "a-margin")?, HOLD)?;
    // (Step 1: a position of a dispute period below 600 DAA takes no statement; one of a reserve of one names a reserve
    // of a library made before step 1, which is worth nothing.)
    period_holds("the position", int_or(a, "dispute-period", reserve.dispute_period)?)?;
    let x = Position { t: reserve.t, legs: vec![], a_key, b_key, a_margin: price(a, "a-margin")?, b_margin: 0, cooldown: 0, dispute_period: int_or(a, "dispute-period", reserve.dispute_period)?, bond_bps: int_or(a, "bond-bps", reserve.bond_bps)?, a_counter_margin: 0, b_counter_margin: 0, reserve: Some(reserve.sid) };
    // (A position has its reserve's terms and periods: the dispute period and the bond rate are the reserve's unless
    // given, and given otherwise the opening is refused. The reserve's id is opened by its seed and its committee.)
    let seed = hex32(a.need("seed")?).map_err(e)?;
    let committee = cmarket_from(a.need("market1")?)?.0.committee_id;
    let anchor = anchor_of(a, &l.lib, &mut node, net)?;
    let s = script_of(a, &l.lib, "KpfBackedOpen", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let b = tb::position_open(&l.lib, &anchor, &s, &x, seed, committee, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    show(&PosObj::Position(x.clone()), net);
    adone(a, "position open", &b, &keys, net, &mut node, &l.lib, &[PosObj::Position(x)], &["KpfBackedOpen"])
}

/// A reserve-backed position's own statement (docs 14.2): a withdrawal (7), a close (8) of the leg `skip`, a liquidation (9). The funder
/// is the stater: the position's user for a withdrawal and a close, anyone for a liquidation.
#[allow(clippy::too_many_arguments)]
fn c_state_cmd(a: &Args, title: &str, kind: i64, amount: i64, skip: i64, l: PosLoaded, x: Position, node: &mut N, net: Network) -> R<()> {
    period_holds("the position", x.dispute_period)?;
    let p = stated_prices(a, node, x.t.late_daa, x.legs.len(), "the position")?;
    let s = script_of(a, &l.lib, "KpfStmtState", node, net)?;
    let (fk, keys, fu) = funding(a, net, node)?;
    // (Who states, step 1: a reserve-backed position's own kinds side A; a liquidation and a sale side A or side B, its reserve's owner.)
    if !kpf_protocol::thin::may_state(kind, &x.a_key, &x.b_key, &fk) {
        return Err(format!("REFUSED: {title} on this position is stated by side A{} alone, and the funder is neither: `KpfStmtState` refuses it", if kind == kpf_protocol::backed::KIND_C_LIQUIDATE || kind == kpf_protocol::backed::KIND_C_TOK_SOLD { " or by side B, its reserve's owner," } else { "" }));
    }
    let t0 = stated_t0(a, node, x.t.late_daa)?;
    if kind != kpf_protocol::backed::KIND_C_LIQUIDATE {
        quiet_over(&x, t0)?;
    }
    let (b, st, said, _) = tb::backed_state(&l.lib, &alive(&l, x.clone(), false)?, &s, kind, amount, skip, &p, t0, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    bound(crate::fees::Bound::Land(st.t0 + st.max_delay));
    let o = PosObj::Statement { on: Host::Position(x), st, said: said.said() };
    show(&o, net);
    adone(a, title, &b, &keys, net, node, &l.lib, &[o], &["KpfStmtState"])
}

/// `leg open`: the user (the funder) states a leg to open in its reserve-backed position `--position`: `--direction`
/// long or short, `--units` of the market `--market`, from the price `--price`, with `--more` KAS added to its
/// coins, at the prices `--prices` of the legs it has (one a leg) of the time `--t0`. The transaction spends the
/// reserve `--reserve` (opened by `--seed`): its ledger has the leg from there. Applied after its dispute period
/// (`statement apply`), the position has the leg.
pub fn leg_open_cmd(a: &Args) -> R<()> {
    only(a, &["position", "reserve", "seed", "market", "direction", "units", "price", "more", "prices", "t0", "script", "kind", "side", "expiry", "strike", "premium", "fee-bps", "fee-a-unit", "fee-until", "fee-days", "reserve-prices"])?;
    crate::entrance::fee_bps_signed(a, false)?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (fk, keys, mut fu) = funding(a, net, &mut node)?;
    // (An opening is of a time no later than its funder's first coin, and lands within a max delay of it. With a node
    // and `--submit`, and no time said: where that coin is older than 20 DAA the funder sends itself a KAS, and the
    // opening is built on the coins as they land. Live run 22. The first coin is the freshest the funder has (of
    // those, the largest): a coin sent to itself is seen whatever else the funder holds. Review T22, A8. The coin
    // is sent before anything else is read: it lands while the position, the reserve and the script are. Live run 26.)
    let fresh_first = |v: &mut Vec<kpf_protocol::tx::KeyUtxo>| {
        if let Some(i) = (0..v.len()).max_by_key(|i| (v[*i].daa, v[*i].amount)) {
            let c = v.remove(i);
            v.insert(0, c);
        }
    };
    if !a.has("t0") && node.is_some() && !a.has("funding") {
        fresh_first(&mut fu);
    }
    let mut sent = None;
    if !a.has("t0") && a.has("submit") && node.is_some() && !a.has("funding") {
        let newest = fu.first().map_or(0, |c| c.daa);
        // (Review T31-4: an opening is of the last time of the members' grid no later than its coin. A coin of a time
        // of the grid more than twenty DAA ago leaves too little of the max delay: the funder sends itself one, just
        // after the next time of the grid.)
        let now = daa_now(&mut node)?;
        if now - ((newest as i64).min(now) - 10).div_euclid(GRID_DAA) * GRID_DAA > 20 {
            after_grid(&mut node)?;
            println!("the funder's first coin is of a time of the members' grid long past: it sends itself a KAS, for the opening's time");
            let mut s = a.with_only(&["funder", "key", "node", "network", "fee-rate"]);
            s.set("to", &p2pk_address(&fk, net));
            s.set("amount", "1");
            s.set("submit", "");
            s.set("no-save", "");
            crate::xcmds::send_cmd(&s)?;
            sent = Some(newest);
        }
    }
    let (l, x) = position_of(a, &mut node, net)?;
    let (ls, reserve) = reserve_of(a, &mut node, net)?;
    // (Step 1: a leg opens in no position that takes no statement, nor under a reserve of a library made before it.)
    period_holds("the position", x.dispute_period)?;
    period_holds("the reserve", reserve.dispute_period)?;
    let m = cmarket_from(a.need("market")?)?.0;
    // (An option leg: `--kind` call or put, `--side` held or written, expiring `--expiry`, at the strike `--strike`,
    // for the premium `--premium` a unit. Its entry, `--price`, is the market's price where it opens.)
    let option = a.has("kind");
    let dir = if option {
        match (a.need("kind")?, a.need("side")?) {
            ("call", "held") => 3,
            ("call", "written") => 4,
            ("put", "held") => 5,
            ("put", "written") => 6,
            _ => return Err("--kind is call or put, and --side held or written".into()),
        }
    } else {
        match a.need("direction")? {
            "long" => kpf_protocol::state::LONG,
            "short" => kpf_protocol::state::SHORT,
            _ => return Err("--direction is long or short".into()),
        }
    };
    let leg = XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: int_or(a, "units", 0)?.checked_mul(m.p.scale).ok_or("--units is beyond what is counted")?, dir, entry: price(a, "price")? };
    let p = if x.legs.is_empty() { vec![] } else { prices_of(a, x.legs.len(), "the position")? };
    let seed = hex32(a.need("seed")?).map_err(e)?;
    let s = script_of(a, &l.lib, if option { "KpfBackedOpenLegOption" } else { "KpfBackedOpenLeg" }, &mut node, net)?;
    if let Some(newest) = sent {
        // (Asked again each time the funder's outputs change: notified on the connection.)
        let me = p2pk_address(&fk, net);
        let mut got: Option<Vec<kpf_protocol::tx::KeyUtxo>> = None;
        let seen = crate::node::wait_outputs(&mut node, &me, std::time::Duration::from_secs(14), &mut |node| {
            let (_, _, mut again) = funding(a, net, node)?;
            fresh_first(&mut again);
            let fresh = again.first().map_or(0, |c| c.daa) > newest;
            if fresh {
                got = Some(again);
            }
            Ok(fresh)
        })?;
        if let Some(g) = got {
            fu = g;
        }
        if !seen {
            return Err("the coin the funder sent itself is not seen at the node yet: run the command again".into());
        }
    }
    let t0 = t0_auto(a, &mut node, fu.first().map(|c| c.daa), x.t.late_daa)?;
    quiet_over(&x, t0)?;
    if option {
        if a.has("fee-bps") || a.has("fee-a-unit") || a.has("fee-until") || a.has("fee-days") {
            return Err("a holding fee is a futures leg's: an option has its premium".into());
        }
        let leg = XLeg { committee: kpf_protocol::backed::leg_more(t0, int_or(a, "expiry", 0)?, price(a, "strike")?, price_or(a, "premium", 0)?), ..leg };
        let ledger = books_of(a, "reserve", &reserve)?;
        let (b, st, said, marked, _, next, after) = tb::open_leg_option_state(&l.lib, &alive(&l, x, false)?, &alive(&ls, reserve, false)?, &ledger, &s, seed, m.committee_id, leg, price_or(a, "more", 0)?, &p, t0, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
        let o = PosObj::Statement { on: Host::Marked(marked), st, said: said.said() };
        show(&o, net);
        enter_in_time(a, &mut node, st.t0, st.max_delay)?;
        return adone_with(a, "leg open", &b, &keys, net, &mut node, &l.lib, &[o, PosObj::Reserve(next)], &["KpfBackedOpenLegOption"], Some(&after));
    }
    // (The leg's holding fee, docs/DESIGN-SWITCHES.md, B.5: a unit's a day as the side in the position (side A) pays
    // it, said as a price (`--fee-a-unit KAS`) or as basis points a day of the entry's price (`--fee-bps N`: turned to
    // the price once, here, rounded toward nothing); below nothing side A is paid. The leg's number is signed by its
    // direction: side A's where A is long, its negative where A is short. Its end: `--fee-until DAA`, or `--fee-days N`
    // after the entry, 30 at the most and where none is said. Both sides sign them with the opening, as the price.)
    if a.has("fee-bps") && a.has("fee-a-unit") {
        return Err("--fee-bps N or --fee-a-unit KAS: the fee once".into());
    }
    let mine = if a.has("fee-a-unit") {
        price(a, "fee-a-unit")?
    } else {
        match crate::entrance::fee_bps_signed(a, false)? {
            Some(h) if h != 0 => match crate::entrance::fee_unit_at(leg.entry, h) {
                0 => return Err(format!("REFUSED: at an entry of {} KAS, {} basis points a day is less than a sompi a unit: say a fee its units are charged by (--fee-a-unit KAS), or none", fmt_kas(leg.entry as i128), crate::args::fmt_units(h as i128, 100))),
                u => u,
            },
            _ => 0,
        }
    };
    let unit = if leg.dir == kpf_protocol::state::LONG { mine } else { -mine };
    let end = match (unit, a.has("fee-until")) {
        (0, _) => 0,
        (_, true) => int_or(a, "fee-until", 0)?,
        _ => t0.saturating_add(int_or(a, "fee-days", 30)?.saturating_mul(864_000)),
    };
    if unit == 0 && (a.has("fee-until") || a.has("fee-days")) {
        return Err("--fee-until and --fee-days are the end of a fee: say the fee (--fee-bps N or --fee-a-unit KAS)".into());
    }
    if unit != 0 {
        let entered = kpf_protocol::backed::leg_entered_until(&leg, t0, unit, end);
        if unit.abs() > leg.entry / kpf_protocol::backed::FEE_CAP {
            return Err("REFUSED: the leg's fee a unit a day is above a two-hundredth of its entry in size (50 basis points a day): no leg opening says more".into());
        }
        if !kpf_protocol::backed::fee_size_ok(&entered) {
            return Err("REFUSED: a leg with a fee is an eighth of the largest leg at the most: open fewer units".into());
        }
        if end <= t0 || end > t0.saturating_add(kpf_protocol::backed::FEE_TERM) {
            return Err(format!("REFUSED: a fee ends after its entry (DAA {t0}) and 30 days after it at the most (DAA {}): --fee-until DAA or --fee-days N", t0.saturating_add(kpf_protocol::backed::FEE_TERM)));
        }
        if kpf_protocol::backed::fee_day(&entered).unwrap_or(0) <= 0 {
            return Err("REFUSED: at this fee a unit the leg's units are charged nothing a day: say a fee its units are charged by, or none".into());
        }
        fee_told(&entered).iter().for_each(|s| println!("{s}"));
        // (Where the reserve pays the fee: its tool refuses an entry that leaves its equity, less every bound, below its
        // requirement, for the gate sees this leg's bound alone (docs/DESIGN-SWITCHES.md, B.5, item 7). At
        // `--reserve-prices`, or at the leg's entry for its market's rows where the reserve has no other market.)
        if kpf_protocol::backed::fee_paid_by_b(&entered) {
            let head = kpf_protocol::reserve::RowHead::of(&leg);
            let after = reserve.row_for(&head).ok_or("the reserve has no row for the leg's market: its four are other markets'".to_string()).and_then(|r| reserve.entered(&entered, r, t0).map_err(e))?;
            let p: [i64; RESERVE_ROWS] = if a.has("reserve-prices") {
                let v = a.need("reserve-prices")?.split(',').map(|s| kas(s.trim())).collect::<R<Vec<i64>>>()?;
                v.try_into().map_err(|_| "--reserve-prices gives four prices, one a row of the reserve (0 for a row of no market)".to_string())?
            } else {
                let mut p = [0i64; RESERVE_ROWS];
                for (i, r) in after.rows.iter().take(RESERVE_ROWS).enumerate() {
                    if r.no_market() {
                        continue;
                    }
                    if r.key.market != leg.market {
                        return Err("REFUSED: the reserve pays this fee, and it has a row of another market: say --reserve-prices P1,P2,P3,P4 (one a row), at which its equity less every bound is held to its requirement".into());
                    }
                    p[i] = leg.entry;
                }
                p
            };
            match (after.equity(p), after.requirement(p)) {
                (Some(eq), Some(need)) if eq >= need => println!("  the reserve after: its equity less every bound {} KAS, its requirement {} KAS, at these prices", fmt_kas(eq as i128), fmt_kas(need as i128)),
                (Some(eq), Some(need)) => return Err(format!("REFUSED: with this leg's bound of {} KAS the reserve's equity, less every bound of the fees it pays, would be {} KAS, below its requirement of {} KAS at these prices: it would be callable at once (docs/DESIGN-SWITCHES.md, B.5, item 7). Add to the reserve, or open fewer units, a lower fee or an earlier end", fmt_kas(kpf_protocol::backed::fee_bound(&entered).unwrap_or(0) as i128), fmt_kas(eq as i128), fmt_kas(need as i128))),
                _ => return Err("REFUSED: the reserve's requirement with this leg is not computed at these prices".into()),
            }
        }
    }
    let day = if unit != 0 { kpf_protocol::backed::fee_day(&kpf_protocol::backed::leg_entered_until(&leg, t0, unit, end)).unwrap_or(0) } else { 0 };
    crate::entrance::told(crate::entrance::Cell::Backed { fee: mine, entry: leg.entry, day }).iter().for_each(|s| println!("{s}"));
    let (b, st, said, marked, _, next) = tb::open_leg_state_until(&l.lib, &alive(&l, x, false)?, &alive(&ls, reserve, false)?, &s, seed, leg, unit, end, price_or(a, "more", 0)?, &p, t0, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let o = PosObj::Statement { on: Host::Marked(marked), st, said: said.said() };
    show(&o, net);
    enter_in_time(a, &mut node, st.t0, st.max_delay)?;
    adone(a, "leg open", &b, &keys, net, &mut node, &l.lib, &[o, PosObj::Reserve(next)], &["KpfBackedOpenLeg"])
}

/// The series `--market`, `--expiry`, `--kind` (call or put), `--strike`.
fn series_of(a: &Args) -> R<(kpf_protocol::cmarket::CMarket, Key)> {
    let m = cmarket_from(a.need("market")?)?.0;
    let of = match a.need("kind")? {
        "call" => kpf_protocol::ledger::OF_CALLS,
        "put" => kpf_protocol::ledger::OF_PUTS,
        _ => return Err("--kind is call or put".into()),
    };
    let key = Key { market: m.id(), day: int_or(a, "expiry", 0)?, of, strike: price(a, "strike")? };
    Ok((m, key))
}

/// `reserve row`: the reserve's holder (the funder) puts the series `--market`, `--expiry`, `--kind`, `--strike` in the
/// ledger of `--reserve`: an option row, and its expiry leaf if none stands. With `--remove`: the row, of no unit, is
/// taken out, by the holder, or by anyone `--by expiry` (its expiry's leaf is written) or `--by called`.
pub fn reserve_row_cmd(a: &Args) -> R<()> {
    only(a, &["reserve", "market", "expiry", "kind", "strike", "script", "remove", "by"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, reserve) = reserve_of(a, &mut node, net)?;
    let ledger = books_of(a, "reserve", &reserve)?;
    let (m, key) = series_of(a)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let p = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    if a.has("remove") {
        let by = match a.get("by") {
            Some("expiry") => kpf_protocol::reserve::RowOutBy::DayWritten,
            Some("called") => kpf_protocol::reserve::RowOutBy::Called,
            _ => kpf_protocol::reserve::RowOutBy::Owner,
        };
        let s = script_of(a, &l.lib, "KpfResRemoveRowOption", &mut node, net)?;
        let (b, next, after) = tb::remove_row_option(&l.lib, &alive(&l, reserve, false)?, &ledger, &s, &key, by, p).map_err(e)?;
        return adone_with(a, "reserve row", &b, &keys, net, &mut node, &l.lib, &[PosObj::Reserve(next)], &["KpfResRemoveRowOption"], Some(&after));
    }
    let head = kpf_protocol::reserve::RowHead::of(&XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: m.p.scale, dir: kpf_protocol::state::LONG, entry: 1 });
    let r = reserve.row_for(&head).ok_or("the reserve has no row for the series' market: its four are other markets'")?;
    let free: Vec<usize> = (0..ledger.leaves.len()).filter(|i| ledger.leaves[*i].is_none()).collect();
    if free.len() < 2 {
        return Err("the reserve's tree has no place left".into());
    }
    let stands = ledger.row(&Key::day_of(key.market, key.day)).is_some();
    let s = script_of(a, &l.lib, "KpfResPutRowOption", &mut node, net)?;
    let (b, next, after) = tb::put_row_option(&l.lib, &alive(&l, reserve, false)?, &ledger, &s, key, m.p.scale, m.p.price_max, r, free[0], (!stands).then_some(free[1]), p).map_err(e)?;
    println!("the series is listed: {} option rows and expiry leaves in the reserve's tree", after.leaves.iter().flatten().count() - 1);
    adone_with(a, "reserve row", &b, &keys, net, &mut node, &l.lib, &[PosObj::Reserve(next)], &["KpfResPutRowOption"], Some(&after))
}

/// `price write-expiry`: anyone (the funder) writes the committee's price note of `--market` at an expiry (docs 17.8g, A):
/// beside the committee's epoch table `--epoch-table1` and its members' signed prices of that time
/// `--signed-price1` (once a member; the expiry is theirs, or `--t0`). `--reserve` says the library. The note's file
/// is what `reserve expiry --price-note` takes.
pub fn price_write_expiry_cmd(a: &Args) -> R<()> {
    only(a, &["reserve", "market", "t0", "script", "epoch-table1", "signed-price1"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, _) = reserve_of(a, &mut node, net)?;
    let m = cmarket_from(a.need("market")?)?.0;
    let leg = XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: m.p.scale, dir: kpf_protocol::state::LONG, entry: 1 };
    let t = crate::ccmds::market_att(a, 1, &leg, &mut node, net)?;
    let s = script_of(a, &l.lib, "KpfPriceWriteExpiry", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, day) = tb::price_write_expiry(&l.lib, &s, (&t.0, &t.1), Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the committee's price note of the expiry {}: {} KAS", day.day, fmt_kas(day.price as i128));
    let r = adone(a, "price write-expiry", &b, &keys, net, &mut node, &l.lib, &[], &["KpfPriceWriteExpiry"]);
    if !a.has("no-save") {
        // (The note is output 0. The epoch table as it goes on is output 2: its file is not written here.)
        let sg = b.sign(&keys).map_err(e)?;
        let dir = out_dir(a, !(a.has("submit") && r.is_ok()));
        let tag: String = sg.tx.id().to_string().chars().take(8).collect();
        let mut v = file_of(sg.tx.id(), None, &sg.tx, 0, tb::expiry_note_script(&day), net);
        v["kind"] = Value::from("expiry's price note");
        v["library"] = Value::from(to_hex(&l.lib));
        v["expiry"] = serde_json::json!({ "committee": to_hex(&day.committee), "market": to_hex(&day.market), "day": day.day, "price": day.price, "spread_bps": day.spread_bps });
        let p = dir.join(format!("{tag}-out0-expiry-price-note.json"));
        write_json(&p, &v)?;
        println!("written: {}", p.display());
    }
    r
}

/// The committee's price note of an expiry read from its file (`price write-expiry` writes it), held to its script.
fn day_note_of(a: &Args, node: &mut N, net: Network) -> R<OLive<kpf_protocol::thin::Day>> {
    let path = a.need("price-note")?;
    let v = read_json(path)?;
    let f = with_node_facts(ObjFile::from_json(&v).map_err(|x| format!("{path}: {x}"))?, node, net)?;
    let dj = v.get("expiry").ok_or_else(|| format!("{path}: no `expiry`: not the file of an expiry's price note"))?;
    let key = |k: &str| -> R<[u8; 32]> { hex32(dj[k].as_str().ok_or_else(|| format!("{path}: no `{k}`"))?).map_err(e) };
    let int = |k: &str| -> R<i64> { dj[k].as_i64().ok_or_else(|| format!("{path}: no `{k}`")) };
    let s = kpf_protocol::thin::Day { committee: key("committee")?, market: key("market")?, day: int("day")?, price: int("price")?, spread_bps: int("spread_bps")? };
    if tb::expiry_note_script(&s) != f.redeem {
        return Err(format!("{path}: the price note in the file is not the one its script carries"));
    }
    Ok(OLive { s, value: f.amount, id: (f.covenant_id != Default::default()).then_some(f.covenant_id), op: f.op, daa: f.daa.unwrap_or(0) })
}

/// `reserve expiry`: anyone (the funder) writes an expiry's leaf of `--market` in the ledger of `--reserve`: with the
/// committee's price, beside its price note `--price-note` (`price write-expiry`; the reserve is opened by `--seed`); or, with
/// no note, with "none" for the expiry `--expiry`: the funder's coin landed at or after the fallback's time.
pub fn reserve_expiry_cmd(a: &Args) -> R<()> {
    only(a, &["reserve", "market", "expiry", "script", "price-note", "seed"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, reserve) = reserve_of(a, &mut node, net)?;
    let ledger = books_of(a, "reserve", &reserve)?;
    let m = cmarket_from(a.need("market")?)?.0;
    let note = if a.has("price-note") { Some((day_note_of(a, &mut node, net)?, hex32(a.need("seed")?).map_err(e)?)) } else { None };
    let day = match &note {
        Some((n, _)) => n.s.day,
        None => int_or(a, "expiry", 0)?,
    };
    let s = script_of(a, &l.lib, "KpfResWriteExpiry", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if note.is_none() {
        println!("none is written from the time {}: the funder's first coin landed at or after it", reserve.day_fallback(day).unwrap_or(i64::MAX));
    }
    let (b, next, after, said) = tb::write_expiry(&l.lib, &alive(&l, reserve, false)?, &ledger, &s, m.id(), day, note.as_ref().map(|(n, s)| (n, *s)), Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the leaf of the expiry {day} is written: {}", if said.none { "none".to_string() } else { format!("{} KAS", fmt_kas(said.price as i128)) });
    adone_with(a, "reserve expiry", &b, &keys, net, &mut node, &l.lib, &[PosObj::Reserve(next)], &["KpfResWriteExpiry"], Some(&after))
}

/// `leg expire`: anyone (the funder) ends the option leg `--leg` (1, 2, ...) of `--position`, whose expiry's leaf is
/// written in the ledger of `--reserve`: it leaves the position and its row at its expiry's price (docs 17.8j, D3).
pub fn leg_expire_cmd(a: &Args) -> R<()> {
    only(a, &["position", "reserve", "leg", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, x) = position_of(a, &mut node, net)?;
    let (ls, reserve) = reserve_of(a, &mut node, net)?;
    let ledger = books_of(a, "reserve", &reserve)?;
    let k = usize::try_from(int_or(a, "leg", 1)? - 1).map_err(|_| "--leg is 1, 2, ...")?;
    let s = script_of(a, &l.lib, "KpfBackedExpireLeg", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, next, after, pos, delta, claim) = tb::expire_leg(&l.lib, &alive(&ls, reserve, false)?, &ledger, &alive(&l, x, true)?, k, &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the leg leaves at its expiry's price: the position's coins change by {} KAS{}", fmt_kas(delta as i128), claim.map_or(String::new(), |c| format!("; an IOU of {} KAS to its user's key", fmt_kas(c.amount1 as i128))));
    let mut objs = vec![PosObj::Reserve(next), PosObj::Position(pos)];
    objs.extend(claim.map(|c| PosObj::Rest(kpf_protocol::reserve::Rest { sid: c.sid, key: c.key, amount: c.amount1 })));
    adone_with(a, "leg expire", &b, &keys, net, &mut node, &l.lib, &objs, &["KpfBackedExpireLeg"], Some(&after))
}

/// `position deposit`: the user (`--side a`, the default) adds `--amount` KAS to its coins in the reserve-backed position
/// `--position`.
pub fn deposit_cmd(a: &Args) -> R<()> {
    only(a, &["position", "side", "amount", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, x) = position_of(a, &mut node, net)?;
    if a.get("side").is_some_and(|s| side_of(s) != Ok(kpf_protocol::cross::SIDE_A)) {
        return Err("REFUSED: a reserve-backed position has nothing of a second party's: side A adds to it (--side a), and side B, the reserve's owner, adds to its reserve (reserve deposit)".into());
    }
    let s = script_of(a, &l.lib, "KpfBackedDeposit", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, next) = tb::position_deposit(&l.lib, &alive(&l, x, false)?, &s, kpf_protocol::cross::SIDE_A, price(a, "amount")?, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    show(&PosObj::Position(next.clone()), net);
    adone(a, "position deposit", &b, &keys, net, &mut node, &l.lib, &[PosObj::Position(next)], &["KpfBackedDeposit"])
}

/// `position withdraw`: the funder states that the entries of `--position` move to the prices `--prices` (one a leg) of the
/// time `--t0`, so that what `--side` gained since is margin of its own, and that `--amount` KAS of it are withdrawn
/// (default: all it can withdraw, less `--leave`). The funder is the side's key. Of a position no reserve backs.
pub fn withdraw_cmd(a: &Args) -> R<()> {
    only(a, &["position", "side", "amount", "leave", "prices", "t0", "script", "no-wait"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, x) = position_of(a, &mut node, net)?;
    if x.reserve.is_some() {
        return c_state_cmd(a, "position withdraw", kpf_protocol::backed::KIND_C_WITHDRAW, price(a, "amount")?, 0, l, x, &mut node, net);
    }
    period_holds("the position", x.dispute_period)?;
    let sd = side_of(a.need("side")?)?;
    let p = prices_of(a, x.legs.len(), "the position")?;
    let amount = if a.has("amount") { price(a, "amount")? } else { (x.take_max(sd, &p) - price_or(a, "leave", 0)?).max(0) };
    let s = script_of(a, &l.lib, "KpfStmtState", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, st, tk) = tb::position_withdraw_by(&l.lib, &alive(&l, x.clone(), false)?, &s, sd, amount, &p, on_grid(t0_of(a)?)?, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    bound(crate::fees::Bound::Land(st.t0 + st.max_delay));
    let o = PosObj::Statement { on: Host::Position(x), st, said: tk.said() };
    show(&o, net);
    adone(a, "position withdraw", &b, &keys, net, &mut node, &l.lib, &[o], &["KpfStmtState"])
}

/// `leg close`: the owner of `--side` states that the leg `--leg` (1, 2, ...) of `--position` closes at the prices
/// `--prices` of the time `--t0`: its gain or loss is settled between the margins. Of a position no reserve backs.
pub fn leg_close_cmd(a: &Args) -> R<()> {
    only(a, &["position", "side", "leg", "prices", "t0", "script", "no-wait"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, x) = position_of(a, &mut node, net)?;
    if x.reserve.is_some() {
        return c_state_cmd(a, "leg close", kpf_protocol::backed::KIND_C_LEG_CLOSE, 0, int_or(a, "leg", 1)?, l, x, &mut node, net);
    }
    period_holds("the position", x.dispute_period)?;
    let p = prices_of(a, x.legs.len(), "the position")?;
    let s = script_of(a, &l.lib, "KpfStmtState", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, st, tk, liquidated) = tb::position_leg_close(&l.lib, &alive(&l, x.clone(), false)?, &s, side_of(a.need("side")?)?, int_or(a, "leg", 1)?, &p, on_grid(t0_of(a)?)?, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    if liquidated.owed > 0 {
        println!("the pot does not hold all of side A's gain: {} KAS are owed by the reserve", fmt_kas(liquidated.owed as i128));
    }
    bound(crate::fees::Bound::Land(st.t0 + st.max_delay));
    let o = PosObj::Statement { on: Host::Position(x), st, said: tk.said() };
    show(&o, net);
    adone(a, "leg close", &b, &keys, net, &mut node, &l.lib, &[o], &["KpfStmtState"])
}

/// `position liquidate`: the funder states that `--side` of `--position` stands below its maintenance at the prices `--prices`
/// of the time `--t0`, and that the leg `--leg` leaves it: a partial liquidation, for the liquidation fee of
/// the leg's notional.
pub fn liquidate_cmd(a: &Args) -> R<()> {
    only(a, &["position", "side", "leg", "prices", "t0", "script", "no-wait"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, x) = position_of(a, &mut node, net)?;
    if x.reserve.is_some() {
        return c_state_cmd(a, "position liquidate", kpf_protocol::backed::KIND_C_LIQUIDATE, 0, int_or(a, "leg", 1)?, l, x, &mut node, net);
    }
    period_holds("the position", x.dispute_period)?;
    let p = prices_of(a, x.legs.len(), "the position")?;
    let s = script_of(a, &l.lib, "KpfStmtState", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, st, tk) = tb::position_liquidate(&l.lib, &alive(&l, x.clone(), false)?, &s, side_of(a.need("side")?)?, int_or(a, "leg", 1)?, &p, on_grid(t0_of(a)?)?, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    bound(crate::fees::Bound::Land(st.t0 + st.max_delay));
    let o = PosObj::Statement { on: Host::Position(x), st, said: tk.said() };
    show(&o, net);
    adone(a, "position liquidate", &b, &keys, net, &mut node, &l.lib, &[o], &["KpfStmtState"])
}

/// `position close`: `--side` ends the reserve-backed position `--position`, which has no leg: its user has its coins.
pub fn close_cmd(a: &Args) -> R<()> {
    only(a, &["position", "side", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, x) = position_of(a, &mut node, net)?;
    let s = script_of(a, &l.lib, "KpfBackedCloseEmpty", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let b = tb::close_empty(&l.lib, &alive(&l, x.clone(), false)?, &s, side_of(a.need("side")?)?, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("ended: {} KAS to its user", fmt_kas(x.a_margin as i128));
    adone(a, "position close", &b, &keys, net, &mut node, &l.lib, &[], &["KpfBackedCloseEmpty"])
}

/// `statement apply`: anyone applies the statement `--statement` nobody disputed, once it is a dispute period old: its
/// outputs are written as it stated them, and the bond returns to the stater.
pub fn apply_cmd(a: &Args) -> R<()> {
    only(a, &["statement", "script", "reserve"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, on, st, said, pointed) = stated_of(a, &mut node, net)?;
    if pointed.is_some() {
        return Err("the statement is disputed: it is answered (statement answer) or lapses (statement lapse)".into());
    }
    let part = kpf_protocol::split::apply_part(&st.outs.bytes());
    let s = script_of(a, &l.lib, part, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let b = tb::stated_apply(&l.lib, &alive(&l, st, true)?, &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    // (A statement on a reserve whose tree has leaves: `--reserve`, the reserve's file, has them. They go on in the file
    // of the reserve this writes, and a call names the markets of its option rows by them.)
    let ledger = match &on {
        Host::Reserve(sh) if a.has("reserve") => Some(books_of(a, "reserve", sh)?),
        _ => None,
    };
    let objs = outcome_with(&on, &st, &said, ledger.as_ref());
    // (Docs 15.21: what of the bond is the note's goes into the note the rule writes, the entry after the first.)
    let back = if st.outs.list().len() >= 2 && st.outs.is_note(1) { kpf_protocol::reserve::note_back(st.kind, st.bond) } else { 0 };
    if back > 0 {
        println!("applied as stated: {} KAS of the bond return to the stater, and {} KAS are in the note, the user's when the note is applied (`reserve apply-note`)", fmt_kas((st.bond - back) as i128), fmt_kas(back as i128));
    } else {
        println!("applied as stated: the bond of {} KAS returns to the stater", fmt_kas(st.bond as i128));
    }
    if objs.iter().any(|o| matches!(o, PosObj::Called(_))) {
        println!("the reserve is called: each position under it is liquidated (`kpf reserve call-close --position FILE --call FILE`)");
    }
    if objs.iter().any(|o| matches!(o, PosObj::Left(_))) {
        println!("it writes ledger notes to the reserve: apply each (`kpf reserve apply-note --reserve FILE --ledger-note FILE`)");
    }
    adone_with(a, "statement apply", &b, &keys, net, &mut node, &l.lib, &objs, &[part], ledger.as_ref())
}

/// `statement dispute`: the funder disputes one point of the statement `--statement`, with a bond as large as the
/// stater's: `--point N`, or the first point that is wrong at `--prices` (the committee's for the statement's time,
/// as the funder has them: one a leg, or four for a withdrawal).
pub fn dispute_cmd(a: &Args) -> R<()> {
    only(a, &["statement", "point", "prices", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, on, st, said, pointed) = stated_of(a, &mut node, net)?;
    if pointed.is_some() {
        return Err("the statement is disputed already".into());
    }
    let point = if a.has("point") {
        int_or(a, "point", 0)?
    } else {
        let n = match &on {
            Host::Reserve(_) => RESERVE_ROWS,
            Host::Position(x) => x.legs.len(),
            Host::Marked(m) => m.0.legs.len(),
        };
        wrong_point(&on, &st, &said, &prices_of(a, n, "the statement")?)?.ok_or("REFUSED: at these prices the statement is the rule's: a dispute would be answered right and lose its bond")?
    };
    let s = script_of(a, &l.lib, "KpfStmtDisputeOpen", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, q) = tb::point_dispute_said(&l.lib, &alive(&l, st, true)?, Some(&said), &s, fk, point, &[], Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    bound(crate::fees::Bound::Land(st.last_dispute()));
    let o = PosObj::Pointed { on, q, said };
    show(&o, net);
    adone(a, "statement dispute", &b, &keys, net, &mut node, &l.lib, &[o], &["KpfStmtDisputeOpen"])
}

/// `statement lapse`: a disputed statement nobody answered within the dispute period: the object again. Both bonds
/// back for an opening and the kinds under 5; for the others (a withdrawal, a statement on a reserve-backed position) the prices
/// were the stater's to show, and the disputer has its bond and half of the stater's (14.1).
pub fn lapse_cmd(a: &Args) -> R<()> {
    only(a, &["statement", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, on, st, _, pointed) = stated_of(a, &mut node, net)?;
    let (disputer, point) = pointed.ok_or("the statement is not disputed: it is applied (statement apply)")?;
    let s = script_of(a, &l.lib, "KpfStmtDisputeLapse", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let b = tb::point_lapse(&l.lib, &alive(&l, Pointed { st, disputer, point }, true)?, &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    bound(crate::fees::Bound::Race);
    if st.kind >= kpf_protocol::thin::KIND_RESERVE_WITHDRAW && st.kind != kpf_protocol::backed::KIND_C_ENTER {
        println!("lapsed: the object again. Nobody answered, and the prices were the stater's to show: the disputer has its bond and half of the stater's");
    } else {
        println!("lapsed: the object again, and both bonds back");
    }
    adone(a, "statement lapse", &b, &keys, net, &mut node, &l.lib, &[host_obj(&on)], &["KpfStmtDisputeLapse"])
}

/// `statement dismiss`: anyone (the funder) dismisses the dispute of the statement `--statement`, which landed after the
/// last time to dispute it (`KpfStmtDisputePoint.dismiss`): the statement stands again, at once, and of the disputer's bond a
/// quarter is the stater's and a quarter the funder's. Such a dispute neither lapses nor is answered.
pub fn dismiss_cmd(a: &Args) -> R<()> {
    only(a, &["statement", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, on, st, said, pointed) = stated_of(a, &mut node, net)?;
    let (disputer, point) = pointed.ok_or("the statement is not disputed: it is applied (statement apply)")?;
    let s = script_of(a, &l.lib, "KpfStmtDisputeDismiss", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let b = tb::point_dismiss(&l.lib, &alive(&l, Pointed { st, disputer, point }, true)?, &s, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    // (At the relay floor: a late dispute is never lapsed, and a dismiss an answer comes before does not land. T35-1.)
    println!("dismissed: the dispute landed after the last time to dispute; the statement stands again (signed at the relay floor or --fee-rate: a dismiss loses nothing where it lands late)");
    adone(a, "statement dismiss", &b, &keys, net, &mut node, &l.lib, &[PosObj::Statement { on, st: Pointed { st, disputer, point }.dismissed(), said }], &["KpfStmtDisputeDismiss"])
}

/// `statement void`: anyone (the funder) ends the statement `--statement`, which landed outside the max delay of its time
/// (it is neither applied nor answered): the object again, half the stake to the funder and half burned ([`void_told`]).
/// A statement of kinds 2 to 4 is ended with the position it binds shown (`KpfStmtVoid`); none here is a bilateral
/// position's (`bilateral_cmds::void_cmd`).
pub fn void_cmd(a: &Args) -> R<()> {
    only(a, &["statement", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, on, st, _, pointed) = stated_of(a, &mut node, net)?;
    if pointed.is_some() {
        return Err("the statement is disputed: it is answered (statement answer) or lapses (statement lapse)".into());
    }
    let s = script_of(a, &l.lib, "KpfStmtVoid", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let shown = match &on {
        Host::Position(x) if (2..=4).contains(&st.kind) => [&[0x20u8][..], &x.fixed_hash()[..], &x.moving()[..]].concat(),
        _ => vec![],
    };
    let live = alive(&l, st, true)?;
    let b = tb::stated_void_shown(&l.lib, &live, &shown, &s, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    // (At the relay floor: no dispute takes a late statement, so a void races nothing a late landing loses. T35-1.)
    println!("voided: the object again; {} (signed at the relay floor or --fee-rate: a void loses nothing where it lands late)", void_told(&st, live.daa, &shown));
    adone(a, "statement void", &b, &keys, net, &mut node, &l.lib, &[host_obj(&on)], &["KpfStmtVoid"])
}

/// What `KpfStmtVoid` pays of the bond of a statement out of its time that landed at `landed`, said before it is signed
/// (`Statement::void_rule`, `void_split_shown`; `shown`: the position it binds, as the void shows it, nothing where it
/// shows none): which rule applied, and in KAS what goes back to the stater, to the funder (which ends it) and to the
/// burn, or, late on a bilateral position, to the other side's margin in the position (no output of its own).
pub(crate) fn void_told(st: &Statement, landed: u64, shown: &[u8]) -> String {
    let rule = st.void_rule_shown(landed, shown);
    let Some((back, to_ender, rest)) = st.void_split_shown(landed, shown) else {
        return format!("{}: the stater is neither side of the position shown, and the script refuses the void", rule.said());
    };
    if rule == VoidRule::LateBilateral && !st.void_burns(landed, shown) {
        return format!(
            "{}: {} KAS back to the stater, {} KAS to the funder, which ends it, {} KAS to the other side, in its margin in the position (it holds that much more)",
            rule.said(),
            fmt_kas(back as i128),
            fmt_kas(to_ender as i128),
            fmt_kas(rest as i128)
        );
    }
    format!("{}: {} KAS back to the stater, {} KAS to the funder, which ends it, {} KAS burned", rule.said(), fmt_kas(back as i128), fmt_kas(to_ender as i128), fmt_kas(rest as i128))
}

fn host_obj(on: &Host) -> PosObj {
    match on {
        Host::Position(x) => PosObj::Position(x.clone()),
        Host::Reserve(s) => PosObj::Reserve(*s),
        Host::Marked(m) => PosObj::Marked(m.clone()),
    }
}

/// How a row of a trace is opened: the chain before it and the leg, of the position's own chain. A row that carries
/// no chain of the position is opened by nothing (and one that carries the seed of every chain needs no opening).
fn opening(x: &Position, g: &[u8; 32]) -> Option<([u8; 32], XLeg)> {
    let mut prev = [0u8; 32];
    for l in &x.legs {
        let next = blake2b(&[&prev[..], &leg_bytes(l)].concat());
        if next == *g {
            return Some((prev, *l));
        }
        prev = next;
    }
    (*g == [0; 32]).then(|| ([0; 32], x.legs.first().copied().unwrap_or_else(XLeg::none)))
}

/// How the row of the point `at` (2i - 1) of a reserve-backed position's trace is opened: the chain of the legs before the
/// i-th, the leg before it, and the leg (a point beyond the legs is of nothing: opened by no leg).
fn c_opening(legs: &[XLeg], at: i64) -> ([u8; 32], Option<XLeg>, XLeg) {
    let i = (((at + 1) / 2) as usize).clamp(1, legs.len().max(1));
    let before = &legs[..(i - 1).min(legs.len())];
    (kpf_protocol::reserve::Left::chain(before), before.last().copied(), legs.get(i - 1).copied().unwrap_or_else(XLeg::none))
}

/// `leg cancel`: anyone (the funder) undoes the leg opening that ended on the marked position `--position` (its
/// statement was answered wrong, or lapsed): the position again without the leg, and the note to its reserve that
/// the leg was not opened (`reserve apply-note` applies it).
pub fn leg_cancel_cmd(a: &Args) -> R<()> {
    only(a, &["position", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let l = aload(a, "position", &mut node, net)?;
    let PosObj::Marked(m) = l.obj.clone() else { return Err(format!("--position is a {}, not a marked position", l.obj.kind())) };
    let s = script_of(a, &l.lib, "KpfBackedCancelLeg", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, after, note) = tb::cancel_leg(&l.lib, &alive(&l, m, false)?, &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the leg opening is undone: the position has {} leg(s) again, and a ledger note tells its reserve", after.legs.len());
    adone(a, "leg cancel", &b, &keys, net, &mut node, &l.lib, &[PosObj::Position(after), PosObj::Unentered(note)], &["KpfBackedCancelLeg"])
}

/// `statement answer`: anyone answers a point of the disputed statement `--statement`: the point disputed, or `--at N`,
/// another point that is wrong (a wrong point ends a disputed statement whichever was named). A price (on a
/// position the point 2i; on a withdrawal the point r of a row with a market) is answered with the committee's, read in
/// the citation of `--price-note` (a price note's file; `--node`). Answered right, the statement stands again and the
/// stater has the disputer's bond; answered wrong, the object again, and half of the stater's bond to the funder.
pub fn answer_cmd(a: &Args) -> R<()> {
    only(a, &["statement", "at", "price-note", "script", "seed"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, on, st, said, pointed) = stated_of(a, &mut node, net)?;
    let (disputer, point) = pointed.ok_or("the statement is not disputed: `kpf statement dispute` first")?;
    let at = int_or(a, "at", point)?;
    let q = alive(&l, Pointed { st, disputer, point }, true)?;
    let mut cite = None;
    if a.has("price-note") {
        let (cited, commit) = crate::ncmds::cited_of(a.need("price-note")?, node.as_mut().ok_or("--node URL: a citation is read at the node")?)?;
        kpf_protocol::verify::set_chain_view(vec![(cited.witness.block, commit)]);
        cite = Some((crate::ncmds::copy_at(&l.lib, "KpfPriceCite", &mut node, net, &[])?, cited));
    }
    let pair = cite.as_ref().map(|(c, n)| (c, n));
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let p = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let (b, right, script) = match &on {
        // (A reserve-backed position's statement, and an opening: the end by the script of the kind, a row by `KpfBackedAnswerRow`
        // opened with the position's own chain, a price by the committee's in a citation, the reserve's id opened by
        // `--seed`.)
        Host::Position(x) if x.reserve.is_some() => {
            let cs = kpf_protocol::backed::CSaid::read(&said).ok_or("the statement's bytes are not a reserve-backed position's")?;
            if at == 0 {
                let name = match st.kind {
                    kpf_protocol::backed::KIND_C_SPLIT => "KpfBackedAnswerSplit",
                    kpf_protocol::backed::KIND_C_MARK => "KpfBackedAnswerMark",
                    kpf_protocol::backed::KIND_C_TOK_OUT | kpf_protocol::backed::KIND_C_TOK_SOLD => "KpfBackedAnswerTokenOut",
                    _ => "KpfBackedAnswerWithdrawClose",
                };
                let s = script_of(a, &l.lib, name, &mut node, net)?;
                let (b, r) = tb::backed_answer_withdraw_close(&l.lib, &q, x, &cs, &s, fk, p, None).map_err(e)?;
                (b, r, name)
            } else if at % 2 == 1 || (at as usize + 1) / 2 > cs.rows.len() {
                let (prev, before, leg) = c_opening(&x.legs, at);
                let s = script_of(a, &l.lib, "KpfBackedAnswerRow", &mut node, net)?;
                let (b, r) = tb::backed_answer_row(&l.lib, &q, &cs, at, &prev, before.as_ref(), &leg, &s, fk, p, None).map_err(e)?;
                (b, r, "KpfBackedAnswerRow")
            } else {
                if at != point {
                    return Err("a price is answered only where it is the point disputed".into());
                }
                let (copy, cited) = pair.ok_or("a price is answered with the committee's: --price-note FILE (a price note of the leg's market at the statement's time), --seed HEX (the reserve's) and --node URL")?;
                let s = script_of(a, &l.lib, "KpfStmtAnswerPrice", &mut node, net)?;
                let (b, r) = tb::backed_answer_price_seeded(&l.lib, &q, x, &cs, &s, (copy, cited), hex32(a.need("seed")?).map_err(e)?, fk, p, None).map_err(e)?;
                (b, r, "KpfStmtAnswerPrice")
            }
        }
        Host::Marked(m) => {
            let cs = kpf_protocol::backed::CEnterSaid::read(&said).ok_or("the statement's bytes are not a leg opening's")?;
            if at == 0 {
                let s = script_of(a, &l.lib, "KpfBackedAnswerOpenLeg", &mut node, net)?;
                let (b, r) = tb::answer_open_leg(&l.lib, &q, m, &cs, &s, fk, p, None).map_err(e)?;
                (b, r, "KpfBackedAnswerOpenLeg")
            } else if at % 2 == 1 || (at as usize + 1) / 2 > cs.rows.len() {
                let (prev, before, leg) = c_opening(&m.0.legs, at);
                let s = script_of(a, &l.lib, "KpfBackedAnswerRow", &mut node, net)?;
                let (b, r) = tb::open_leg_answer_row(&l.lib, &q, &cs, at, &prev, before.as_ref(), &leg, &s, fk, p, None).map_err(e)?;
                (b, r, "KpfBackedAnswerRow")
            } else {
                if at != point {
                    return Err("a price is answered only where it is the point disputed".into());
                }
                let (copy, cited) = pair.ok_or("a price is answered with the committee's: --price-note FILE (a price note of the leg's market at the statement's time), --seed HEX (the reserve's) and --node URL")?;
                let s = script_of(a, &l.lib, "KpfStmtAnswerPrice", &mut node, net)?;
                let (b, r) = tb::open_leg_answer_price(&l.lib, &q, m, &cs, &s, (copy, cited), hex32(a.need("seed")?).map_err(e)?, fk, p, None).map_err(e)?;
                (b, r, "KpfStmtAnswerPrice")
            }
        }
        Host::Reserve(sh) => {
            let d = kpf_protocol::reserve::Traced::read(&said).ok_or("the statement's bytes are not a withdrawal's")?;
            if at == 0 && st.kind == kpf_protocol::reserve::KIND_CALL {
                let s = script_of(a, &l.lib, "KpfResAnswerCall", &mut node, net)?;
                let (b, r) = tb::answer_call_t(&l.lib, &q, sh, &d, &s, fk, p, None).map_err(e)?;
                (b, r, "KpfResAnswerCall")
            } else if at == 0 {
                let s = script_of(a, &l.lib, "KpfResAnswerWithdraw", &mut node, net)?;
                let (b, r) = tb::reserve_answer_withdraw_t(&l.lib, &q, sh, &d, &s, fk, p, None).map_err(e)?;
                (b, r, "KpfResAnswerWithdraw")
            } else if at <= 4 {
                let s = script_of(a, &l.lib, "KpfResAnswerRow", &mut node, net)?;
                let (b, r) = tb::reserve_answer_row_t(&l.lib, &q, sh, &d, at, &s, fk, p, None).map_err(e)?;
                (b, r, "KpfResAnswerRow")
            } else {
                let s = script_of(a, &l.lib, "KpfResAnswerPrice", &mut node, net)?;
                // (The reserve's committee is shown with the seed of its opening: `kpf reserve open` printed it.)
                let seed = if pair.is_some() { hex32(a.need("seed")?).map_err(e)? } else { [0; 32] };
                let (b, r) = tb::reserve_answer_price_t(&l.lib, &q, sh, seed, &d, at, &s, pair, fk, p, None).map_err(e)?;
                (b, r, "KpfResAnswerPrice")
            }
        }
        Host::Position(x) => {
            let tk = PosWithdraw::read(&said).ok_or("the statement's bytes are not a withdrawal's or a liquidation's")?;
            if at == 0 {
                let name = if st.kind == KIND_POSITION_WITHDRAW { "KpfStmtAnswerWithdraw" } else { "KpfStmtAnswerClose" };
                let s = script_of(a, &l.lib, name, &mut node, net)?;
                let (b, r) = tb::answer_withdraw(&l.lib, &q, x, &tk, &s, fk, p, None).map_err(e)?;
                (b, r, name)
            } else if at % 2 == 1 || (at as usize + 1) / 2 > tk.rows.len() {
                // A row; or a point beyond the trace, which the row's script answers right.
                let i = ((at + 1) / 2) as usize;
                let g = tk.rows.get(i - 1).map(|r| r.g).unwrap_or([0; 32]);
                let (prev, leg) = opening(x, &g).ok_or("the row carries a chain that is none of the position's: nobody opens it. The row after it (or the end, if it is the last) is the point that is wrong: answer that one (--at)")?;
                let s = script_of(a, &l.lib, "KpfStmtAnswerRow", &mut node, net)?;
                let (b, r) = tb::answer_row_at(&l.lib, &q, &tk, at, &prev, &leg, &s, fk, p, None).map_err(e)?;
                (b, r, "KpfStmtAnswerRow")
            } else {
                if at != point {
                    return Err("a price is answered only where it is the point disputed".into());
                }
                let (copy, cited) = pair.ok_or("a price is answered with the committee's: --price-note FILE (a price note of the leg's market at the statement's time) and --node URL")?;
                let s = script_of(a, &l.lib, "KpfStmtAnswerPrice", &mut node, net)?;
                let (b, r) = tb::answer_price(&l.lib, &q, x, &tk, &s, (copy, cited), fk, p, None).map_err(e)?;
                (b, r, "KpfStmtAnswerPrice")
            }
        }
    };
    let objs = if right {
        println!("answered: the point {at} is RIGHT: the statement stands again, and the stater has the disputer's bond");
        vec![PosObj::Statement { on, st: Pointed { st, disputer, point }.stood(), said }]
    } else {
        println!("answered: the point {at} is WRONG: the object again; half of the stater's bond, {} KAS, to the funder", fmt_kas((st.bond / 2) as i128));
        vec![host_obj(&on)]
    };
    bound(crate::fees::Bound::Before(q.daa as i64 + st.dispute_period));
    adone(a, "statement answer", &b, &keys, net, &mut node, &l.lib, &objs, &[script, "KpfPriceCite"])
}

/// `statement end-by-note`: anyone ends the stated withdrawal `--statement` (disputed or not) by the note `--ledger-note` to its reserve that
/// landed before the statement and is not applied: the reserve again, the stater's bond lost, half of it to the
/// funder.
pub fn end_by_note_cmd(a: &Args) -> R<()> {
    only(a, &["statement", "ledger-note", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, on, st, _, pointed) = stated_of(a, &mut node, net)?;
    let Host::Reserve(reserve) = on else { return Err("--statement is not a withdrawal: it is stated on a position".into()) };
    let nl = aload(a, "ledger-note", &mut node, net)?;
    let s = script_of(a, &l.lib, "KpfResVoidWithdrawByNote", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let payer = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let b = match nl.obj.clone() {
        PosObj::Left(note) => tb::void_withdraw_by_note_left(&l.lib, &alive(&l, (), true)?, &st, pointed, &reserve, &alive(&nl, note, true)?, &s, fk, payer),
        PosObj::Rest(note) => tb::void_withdraw_by_note_iou(&l.lib, &alive(&l, (), true)?, &st, pointed, &reserve, &alive(&nl, note, true)?, &s, fk, payer),
        PosObj::Mark(note) => tb::void_withdraw_by_note_mark(&l.lib, &alive(&l, (), true)?, &st, pointed, &reserve, &alive(&nl, note, true)?, &s, fk, payer),
        other => return Err(format!("--ledger-note is a {}, not a ledger note to a reserve", other.kind())),
    }
    .map_err(e)?;
    println!("ended: the reserve again; of the stater's bond, {} KAS to the funder", fmt_kas((st.bond / 2) as i128));
    adone(a, "statement end-by-note", &b, &keys, net, &mut node, &l.lib, &[PosObj::Reserve(reserve), nl.obj.clone()], &["KpfResVoidWithdrawByNote"])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Review T31-3: the tick path takes the feed's last tick of the members' grid where it is no older than the
    /// max delay less sixty DAA, by the node's time or, with no node, by when the feed read it (ten DAA a second);
    /// else none (`grid_tick_pick` waits for the next tick of the grid in the log, or refuses).
    #[test]
    fn a_tick_of_the_grid_is_taken_where_it_leaves_sixty_daa_of_the_lateness() {
        let now = 1_000_000_000i64;
        // (The newest first: a tick off the grid read now, the grid's 41,000 read 3 s ago, 40,900 before it.)
        let ticks = [(41_040, now, 12), (41_000, now - 3_000, 11), (40_900, now - 13_000, 10)];
        assert_eq!(grid_tick_of(&ticks, now, None, 100), Some((41_000, 11, 30, true)), "no node: 30 DAA old by when the feed read it");
        assert_eq!(grid_tick_of(&ticks, now + 1_000, None, 100), Some((41_000, 11, 40, true)), "read 4 s ago: the edge");
        assert_eq!(grid_tick_of(&ticks, now + 1_100, None, 100), Some((41_000, 11, 41, false)), "read 4.1 s ago: the next is waited for");
        assert_eq!(grid_tick_of(&ticks, now, Some(41_040), 100), Some((41_000, 11, 40, true)), "the chain 40 DAA past it: the edge");
        assert_eq!(grid_tick_of(&ticks, now, Some(41_041), 100), Some((41_000, 11, 41, false)), "41 past it");
        assert_eq!(grid_tick_of(&ticks, now, Some(40_999), 100), Some((41_000, 11, -1, false)), "a tick the node has not reached");
        assert_eq!(grid_tick_of(&ticks, now, Some(41_070), 200), Some((41_000, 11, 70, true)), "of a max delay of 200");
        assert_eq!(grid_tick_of(&ticks, now, Some(41_001), 60), Some((41_000, 11, 1, false)), "a max delay of 60 leaves nothing");
        assert_eq!(grid_tick_of(&ticks[..1], now, None, 100), None, "no tick of the grid");
    }

    /// Review T31-4: an entry is of the last time of the members' grid no later than ten DAA before its coin's
    /// landing (`KpfBackedOpenLeg` takes any time up to it), where it is built within the max delay less sixty DAA of it
    /// (review T31-11).
    #[test]
    fn an_entry_is_of_the_last_time_of_the_grid_before_its_coin() {
        assert_eq!(entry_t0(33_130, 33_140, 100), Some(33_100), "the coin at 33,130, seen at 33,140");
        assert_eq!(entry_t0(33_130, 33_141, 100), None, "41 DAA after that time: it would land too near its max delay");
        assert_eq!(entry_t0(33_155, 33_160, 100), None, "60 DAA after it: taken before review T31-11, and late one time in six");
        assert_eq!(entry_t0(33_110, 33_120, 100), Some(33_100), "a coin ten DAA after a time of the grid");
        assert_eq!(entry_t0(33_109, 33_120, 100), None, "nine after it: the time of the grid before, too far back");
        assert_eq!(entry_t0(33_135, 33_130, 100), Some(33_100), "a coin seen ahead of the chain: of the chain's time");
        assert_eq!(entry_t0(33_155, 33_240, 200), Some(33_100), "of a max delay of 200");
        assert_eq!(entry_t0(33_155, 33_241, 200), None, "and a DAA more");
        assert!(entry_t0(5, 6, 100).is_none(), "no time below nothing");
    }
}
