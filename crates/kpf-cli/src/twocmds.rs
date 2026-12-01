//! The commands of accounts of two, step 1 (docs/DESIGN-BILATERAL-STEP1.md 7.3 and 11; the feature `two`). As every
//! command of the account family: offline unless `--node` is given, nothing submitted without `--submit`, every
//! transaction verified in the script engine first, a copy of a script and an anchor found at the node where no file
//! names one, the funder's coins read from the node or from `--funding`, and the files of what a transaction makes
//! written under `--out-dir` (under its `dry-run/` unless the node accepted the transaction). On testnet-10 alone
//! (section 11, the founder's word: "it may be used on the testnet"): a node or a submission on any other network is
//! refused. In step 1 an account of two is ended by both signatures and by nothing else: a side that never signs
//! holds the other's margin for good.
//!
//! The file of an object of two is an object's file (`kpf-object/1`: its UTXO and its redeem script) with the
//! object's state (`two`, `TwoObj::encode`) and its library; an order's holds its template's 201 bytes too. A copy
//! of a script is a file of its own (`--script`): after a transaction, the copy it used is the file of the output at
//! the copy's index. An anchor's file is the thin family's, as `registry-create` writes it.

use std::path::Path;

use kaspa_consensus_core::tx::{Transaction, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::error::{from_hex, hex32, to_hex};
use kpf_protocol::network::{p2pk_address, Network};
use kpf_protocol::oracle_build::{OLive, OSigned};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin::{TObj, ORACLE_FEE};
use kpf_protocol::thin_artifacts as pinned;
use kpf_protocol::thin_build::{hash_spk, registry_anchors, registry_genesis, LibScript, Payer, ANCHOR_VALUE_MIN};
use kpf_protocol::tx::KeyUtxo;
use kpf_protocol::two::{both_paid, past_end, Two, TwoObj, TwoOrder, TwoRest, TwoTemplate, NOTE_MIN};
use kpf_protocol::two_build as tb;
use serde_json::Value;

use crate::acmds::{fresh_coin_at, LATE_COIN};
use crate::args::{fmt_kas, parse_amount, Args};
use crate::cmds::{connect, e, int_or, price, with_node_facts, R};
use crate::files::{read_json, write_json, ObjFile};
use crate::ocmds::{finish_signed, funding, now, only, out_dir, rate};
use crate::tcmds::{anchor_of, file_of, found, side_of, tx_file, write_made, Made, N};

pub const HELP: &str = "
Accounts of two (no shard: docs/DESIGN-BILATERAL.md 13, and -STEP1; the build with the feature `two`)
  Every command below takes --funder KEY, --node URL or --funding FILE, [--submit] and [--out-dir DIR]. A copy of
  its script is found at the node; --script FILE names one. TESTNET-10 ALONE: a node or --submit on any other
  network is refused. In step 1 an account of two ends by both signatures and by nothing else: a side that never
  signs holds the other's margin for good.
  two-lib          [--anchors N] [--script-value KAS] | --lib GENESIS-tx.json   a library of the default build's 75
                   scripts and the five, and a registry of it (with --lib: a registry of that library alone)
  two-order        --market M.json --way long|short --units N --limit KAS --margin KAS [--ask-bps N] [--keep-bps N]
                   [--tip KAS] [--least N] [--end DAA | --days N] [--dispute-daa 600] [--bond-bps 1000] [--small]
                   --registry REGISTRY-tx.json (--lib GENESIS-tx.json | --anchor FILE)   an order for an account of
                   two, in the funder's name. An end is checked against the present (--daa NOW, or the node's). The
                   most the account can pay its owner is the other side's margin, at least the cushion the order
                   asks (--ask-bps; 0 asks the maintenance). --keep-bps: the most cushion its owner is held to (0:
                   the maintenance). ONLY two-off protects an order whose limit is stale or whose end is past: until
                   somebody ends it, it is matched at whatever price within both limits its sender picks
  two-match        (--long FILE --short FILE | --dir DIR) [--units N] [--price KAS] [--past-end] [--small]
                   anyone: two crossing orders become an account of two; the tips are the sender's. --dir: the one
                   long and the one short order of a folder. Default: all both allow, at the limit of the order whose
                   output landed first; an order past its end (the present: --daa NOW, or the node's) is refused
                   unless --past-end
  two-off | two-end   --order FILE   its owner takes it off; anyone ends it after its end, for one least fill's share
                   of its tip
  two-add          --account FILE --side a|b --amount KAS   anyone adds to a side's margin (0.2 KAS or more)
  two-close        --account FILE --to-a KAS --to-b KAS --key A --key B   both sign; the two parts are all the
                   account holds
";

/// The commands here that send one transaction: sent again where the node refused it for an output another
/// transaction spent, and this try sent nothing (`run`, docs 15.20). `two-lib` sends two.
pub const AGAIN: [&str; 6] = ["two-order", "two-match", "two-off", "two-end", "two-add", "two-close"];

/// The least the tool writes under an id (docs 15.21), unless `--small`.
const TOOL_MIN: i64 = 500_000_000;

/// The options of a command, and its network: testnet-10 alone where a node is named or a transaction sent (the
/// paper's section 11). No file is written partly signed: both keys are given here.
fn opts(a: &Args, extra: &[&str]) -> R<Network> {
    if a.has("partial") {
        return Err("accounts of two are not written partly signed in step 1: give both keys here (--key twice)".into());
    }
    only(a, extra)?;
    let said = a.get("network").unwrap_or("testnet-10");
    match Network::parse(said) {
        Ok(Network::Testnet10) => Ok(Network::Testnet10),
        Err(x) if a.has("submit") || a.has("node") => Err(format!("REFUSED: accounts of two are sent to testnet-10 alone (docs/DESIGN-BILATERAL-STEP1.md 11), never to `{said}`: {x}")),
        Err(x) => Err(x.to_string()),
    }
}

/// The library `--lib` names: the file of its genesis (`two-lib` writes it: `<txid>-tx.json`), read and held to the
/// 80 scripts and nothing else (`two_lib_check`), or a bare id with `--lib-unchecked` alone.
fn lib_of(a: &Args) -> R<[u8; 32]> {
    let v = a.need("lib")?;
    if v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()) {
        if !a.has("lib-unchecked") {
            return Err("REFUSED: --lib is a bare id, and a library is safe only if its genesis wrote nothing but the scripts. Give the file of its genesis transaction (--lib <txid>-tx.json), which is checked, or --lib-unchecked if you checked it yourself".into());
        }
        println!("WARNING: the library's genesis was NOT checked (--lib-unchecked)");
        return hex32(v).map_err(e);
    }
    let id = tb::two_lib_check(&tx_file(v)?).map_err(|x| format!("{v}: {x}"))?;
    println!("library {}: its genesis writes the 80 scripts of a library with accounts of two and nothing else under its id", to_hex(&id));
    Ok(id)
}

/// The copy of `name` in the library `lib`: the file `--script`, or a copy found at the node.
fn script_in(a: &Args, lib: &[u8; 32], name: &'static str, node: &mut N, net: Network) -> R<LibScript> {
    let code = tb::code_of(name).map_err(e)?.to_vec();
    let Some(path) = a.get("script") else {
        let f = found(node, net, code, lib, &format!("copy of the script {name}"), "script")?;
        println!("script {name}: the copy at {}:{}, found at the node", f.op.transaction_id, f.op.index);
        return Ok(OLive { s: name, value: f.amount, id: Some(f.covenant_id), op: f.op, daa: f.daa.unwrap_or(0) });
    };
    let f = with_node_facts(ObjFile::from_json(&read_json(path)?).map_err(|x| format!("{path}: {x}"))?, node, net)?;
    if f.redeem != code {
        return Err(format!("--script is not a copy of {name} (this command's script)"));
    }
    if f.covenant_id.as_bytes() != *lib {
        return Err("--script is a copy in another library than the object's".into());
    }
    Ok(OLive { s: name, value: f.amount, id: Some(f.covenant_id), op: f.op, daa: f.daa.unwrap_or(0) })
}

/// An object of two read from its file.
struct Loaded {
    f: ObjFile,
    lib: [u8; 32],
    obj: TwoObj,
    v: Value,
}

/// The object of the file at `path`, its UTXO's facts from the node where one is named: held to the script its
/// output pays to, and to the least its state says (no script ties an object's value to its state: one that holds
/// less pays whoever claims first, up to what it holds).
fn load(path: &str, node: &mut N, net: Network) -> R<Loaded> {
    let v = read_json(path)?;
    let f = with_node_facts(ObjFile::from_json(&v).map_err(|x| format!("{path}: {x}"))?, node, net)?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).ok_or_else(|| format!("{path}: no `{k}`: not the file of an object of two"));
    let obj = TwoObj::decode(&from_hex(text("two")?).map_err(e)?).map_err(|x| format!("{path}: {x}"))?;
    let lib = hex32(text("library")?).map_err(e)?;
    if pinned::kit().read(&f.redeem) != Some((lib, obj.hash())) {
        return Err(format!("{path}: the state in the file is not the one its script carries"));
    }
    let least = match &obj {
        TwoObj::Order(o) => o.margin + o.tip,
        TwoObj::Account(x) => x.pot(),
    };
    if (f.amount as i64) < least {
        return Err(format!("{path}: REFUSED: the object holds {} KAS and its state says at least {}", fmt_kas(f.amount as i128), fmt_kas(least as i128)));
    }
    Ok(Loaded { f, lib, obj, v })
}

fn live<T>(l: &Loaded, s: T) -> OLive<T> {
    OLive { s, value: l.f.amount, id: (l.f.covenant_id != Hash::default()).then_some(l.f.covenant_id), op: l.f.op, daa: l.f.daa.unwrap_or(0) }
}

/// The order of the file at `path`, and its template (the file holds its 201 bytes).
fn order_at(path: &str, node: &mut N, net: Network) -> R<(Loaded, TwoOrder, TwoTemplate)> {
    let l = load(path, node, net)?;
    let TwoObj::Order(o) = l.obj else { return Err(format!("{path} is an {}, not an order of two", l.obj.kind())) };
    let hex = l.v.get("template").and_then(Value::as_str).ok_or_else(|| format!("{path}: no `template`"))?;
    let tpl = TwoTemplate::from_bytes(&from_hex(hex).map_err(e)?).map_err(|x| format!("{path}: {x}"))?;
    if tpl.hash() != o.tpl {
        return Err(format!("{path}: the template is not the order's"));
    }
    Ok((l, o, tpl))
}

fn account_at(a: &Args, node: &mut N, net: Network) -> R<(Loaded, Two)> {
    let path = a.need("account")?;
    let l = load(path, node, net)?;
    let TwoObj::Account(x) = l.obj.clone() else { return Err(format!("--account is an {}, not an account of two", l.obj.kind())) };
    Ok((l, x))
}

/// What a transaction made that a later command takes as a file.
enum Made2 {
    /// An object of two at an output (an order with its template).
    Obj(usize, TwoObj, Option<TwoTemplate>),
    /// The copy of a script, gone on.
    Script(usize, &'static str),
    /// An anchor of the registry.
    Anchor(usize),
}

/// The files of what `tx` made, in `dir`.
fn write_two(tx: &Transaction, made: &[Made2], lib: &[u8; 32], net: Network, dir: &Path) -> R<()> {
    let tag: String = tx.id().to_string().chars().take(8).collect();
    let mut anchors = vec![];
    for m in made {
        let (i, name, v) = match m {
            Made2::Obj(i, o, t) => {
                let mut v = file_of(tx.id(), None, tx, *i, pinned::kit().object(lib, &o.hash()), net);
                v["kind"] = Value::from(o.kind());
                v["two"] = Value::from(to_hex(&o.encode()));
                v["library"] = Value::from(to_hex(lib));
                if let Some(t) = t {
                    v["template"] = Value::from(to_hex(&t.bytes()));
                }
                v["state"] = Value::from(format!("{o:?}"));
                (*i, o.kind().replace(' ', "-"), v)
            }
            Made2::Script(i, n) => {
                let mut v = file_of(tx.id(), None, tx, *i, tb::code_of(n).map_err(e)?.to_vec(), net);
                v["kind"] = Value::from("library script");
                v["script"] = Value::from(*n);
                v["library"] = Value::from(to_hex(lib));
                (*i, format!("script-{n}"), v)
            }
            Made2::Anchor(i) => {
                anchors.push(Made::Obj(*i, TObj::Anchor));
                continue;
            }
        };
        let p = dir.join(format!("{tag}-out{i}-{name}.json"));
        write_json(&p, &v)?;
        println!("written: {}", p.display());
    }
    write_made(tx, &anchors, lib, net, dir)
}

/// Verifies, prints, saves and (with `--submit`) sends the signed transaction, then writes the files of what it
/// made: under `dry-run/` unless the node accepted it, as the account family's commands do. Nothing is written of a
/// transaction the engine refuses.
fn sent(a: &Args, title: &str, sg: &OSigned, net: Network, node: &mut N, lib: &[u8; 32], made: &[Made2]) -> R<()> {
    if !kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok() {
        return finish_signed(a, title, sg, net, node, false);
    }
    let submit = a.has("submit");
    let r = finish_signed(a, title, sg, net, node, submit);
    if !a.has("no-save") {
        write_two(&sg.tx, made, lib, net, &out_dir(a, !(submit && r.is_ok())))?;
    }
    r
}

/// `two-lib`: a library of the default build's 75 scripts and the five, then a registry of `--anchors` under it,
/// paid by the genesis' change. With `--lib GENESIS-tx.json`: a registry of that library alone.
pub fn lib_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["anchors", "script-value", "lib", "lib-unchecked"])?;
    let mut node = connect(a)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let anchors = int_or(a, "anchors", 4)? as usize;
    let (lib, funds) = if a.has("lib") {
        (lib_of(a)?, fu)
    } else {
        let value = if a.has("script-value") { price(a, "script-value")? as u64 } else { tb::two_lib_copy_least(1) };
        let (g, lib) = tb::two_lib_genesis(1, value, None, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
        tb::two_lib_check(&g.tx).map_err(e)?;
        let ch = &g.tx.outputs[0];
        if ch.covenant.is_some() || ch.script_public_key != kpf_protocol::tx::p2pk_spk(&fk) {
            return Err("the genesis' output 0 is not the funder's change: no registry is paid from it".into());
        }
        let made: Vec<Made2> = tb::two_lib_scripts(&g.tx, 0).iter().map(|s| Made2::Script(s.op.index as usize, s.s)).collect();
        let gs = g.sign(&keys).map_err(e)?;
        sent(a, "two-lib: a library with accounts of two", &gs, net, &mut node, &lib, &made)?;
        println!("library {} (80 scripts: the default build's 75 and KpfTPlace2, KpfTMatch2, KpfTOff2, KpfTAdd2, KpfTBoth2; {} KAS a copy)", to_hex(&lib), fmt_kas(value as i128));
        // (The registry is paid by the genesis' change, output 0: with --submit it spends an output of a
        // transaction the node holds and has not put in a block yet. Should the node refuse that, `two-lib --lib`
        // with the genesis' file makes the registry alone.)
        (lib, vec![KeyUtxo { outpoint: TransactionOutpoint { transaction_id: gs.tx.id(), index: 0 }, amount: gs.tx.outputs[0].value, daa: 0, key: fk }])
    };
    let (r, rid) = registry_genesis(&lib, anchors, ANCHOR_VALUE_MIN, Payer { funds: &funds, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let made: Vec<Made2> = registry_anchors(&r.tx, &lib, 0).iter().map(|x| Made2::Anchor(x.op.index as usize)).collect();
    let rs = r.sign(&keys).map_err(e)?;
    sent(a, "two-lib: a registry of the library", &rs, net, &mut node, &lib, &made)?;
    println!("registry {}: {anchors} anchors of the library, {} KAS each. Its genesis' file (the second written above) is --registry; the library's is --lib", to_hex(&rid), fmt_kas(ANCHOR_VALUE_MIN as i128));
    Ok(())
}

/// `two-order`: an order of two in the funder's name, through an anchor of the registry.
pub fn order_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["market", "way", "units", "limit", "margin", "ask-bps", "keep-bps", "tip", "least", "end", "days", "dispute-daa", "bond-bps", "anchor", "registry", "registry-unchecked", "lib", "lib-unchecked", "script", "small"])?;
    let mut node = connect(a)?;
    let (t, market, committee, scale, price_max) = crate::ccmds::market_parts(a.need("market")?)?;
    let tpl = TwoTemplate { t, market, committee, scale, price_max, dispute_daa: int_or(a, "dispute-daa", 600)?, bond_bps: int_or(a, "bond-bps", 1_000)? };
    tpl.tool_check().map_err(e)?;
    let way = match a.need("way")? {
        "long" => LONG,
        "short" => SHORT,
        w => return Err(format!("--way is long or short, not `{w}`")),
    };
    let left = parse_amount(a.need("units")?, scale)?;
    let (margin, tip) = (price(a, "margin")?, if a.has("tip") { price(a, "tip")? } else { 0 });
    if margin + tip < TOOL_MIN && !a.has("small") {
        return Err("REFUSED: the tool writes no order holding less than 5 KAS of margin and tip (docs 15.21); --small writes it".into());
    }
    // CHOSEN (7.3): the least fill is the units whose share of the margin is 5 KAS, one at the least, all at the most.
    let least = if a.has("least") { parse_amount(a.need("least")?, scale)? } else { ((TOOL_MIN as i128 * left as i128 + margin.max(1) as i128 - 1) / margin.max(1) as i128).clamp(1, left as i128) as i64 };
    // S9: no end in the past. The present is --daa, or the node's.
    let end = if a.has("end") || a.has("days") {
        if !a.has("daa") && node.is_none() {
            return Err("an end is checked against the present: give --daa NOW, or --node URL (the chain's time)".into());
        }
        let now = now(a, &mut node)? as i64;
        let end = if a.has("end") { int_or(a, "end", 0)? } else { now + int_or(a, "days", 0)? * 864_000 };
        if end <= now {
            return Err(format!("REFUSED: the end {end} is not after the present {now}"));
        }
        end
    } else {
        0
    };
    // The library: the genesis --lib names, or the one of the anchor's file.
    let lib = if a.has("lib") {
        lib_of(a)?
    } else {
        let path = a.get("anchor").ok_or("give --lib GENESIS-tx.json (an anchor of --registry is then found at the node), or --anchor FILE")?;
        hex32(read_json(path)?.get("library").and_then(Value::as_str).ok_or_else(|| format!("{path}: no `library`: not an anchor's file"))?).map_err(e)?
    };
    let anchor = anchor_of(a, &lib, &mut node, net)?;
    let s = script_in(a, &lib, "KpfTPlace2", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let o = TwoOrder { tpl: tpl.hash(), owner: fk, way, left, limit: price(a, "limit")?, margin, tip, ask: int_or(a, "ask-bps", 0)?, keep: int_or(a, "keep-bps", 0)?, least, end };
    o.check().map_err(e)?;
    let b = tb::two_place(&lib, &anchor, &s, &o, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "two-order", &sg, net, &mut node, &lib, &[Made2::Obj(0, TwoObj::Order(o), Some(tpl)), Made2::Script(1, "KpfTPlace2"), Made2::Anchor(2)])?;
    println!("NOTE: the most the account of two can pay you is the other side's margin, at least the cushion this order asks; no cover");
    println!("NOTE: only two-off protects an order whose limit is stale or whose end is past: until somebody ends it, it is matched at whatever price within both limits its sender picks");
    Ok(())
}

/// The files of the order of the folder `dir` that are of the way `way` (with a node, those whose outputs it lists).
fn orders_in(dir: &str, way: i64, node: &mut N, net: Network) -> R<Vec<String>> {
    let mut files: Vec<String> = std::fs::read_dir(dir).map_err(|x| format!("{dir}: {x}"))?.flatten().map(|en| en.path()).filter(|p| p.extension().and_then(|x| x.to_str()) == Some("json")).map(|p| p.display().to_string()).collect();
    files.sort();
    Ok(files.into_iter().filter(|p| order_at(p, node, net).is_ok_and(|(_, o, _)| o.way == way)).collect())
}

/// `two-match`: the funder matches the long order and the short one (`--long`, `--short`; or the one of each way
/// that the folder `--dir` holds). The units are `--units` or all both allow; the price is `--price` or the limit of
/// the order whose output landed first (the paper's 3.4): the tool picks nothing else.
pub fn match_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["long", "short", "dir", "units", "price", "past-end", "small", "script"])?;
    let mut node = connect(a)?;
    let mut path = |flag: &str, way: i64| -> R<String> {
        if let Some(p) = a.get(flag) {
            return Ok(p.to_string());
        }
        let dir = a.get("dir").ok_or_else(|| format!("give --{flag} FILE, or --dir DIR (a folder with one long and one short order)"))?;
        match orders_in(dir, way, &mut node, net)?.as_slice() {
            [one] => Ok(one.clone()),
            [] => Err(format!("{dir} holds no {flag} order of two")),
            more => Err(format!("{dir} holds {} {flag} orders of two: the tool picks none of them; name the one with --{flag} FILE", more.len())),
        }
    };
    let (lp, sp) = (path("long", LONG)?, path("short", SHORT)?);
    let (ll, l, tpl) = order_at(&lp, &mut node, net)?;
    let (sl, s, t2) = order_at(&sp, &mut node, net)?;
    if t2 != tpl || sl.lib != ll.lib {
        return Err("the two orders are not of one template and one library".into());
    }
    if l.way != LONG || s.way != SHORT {
        return Err("--long is a long order and --short a short one".into());
    }
    // F7: no script can show that a time has not come, so the tool refuses an order past its end.
    if !a.has("past-end") {
        if !a.has("daa") && node.is_none() {
            return Err("give --daa NOW or --node URL: the tool refuses to match an order past its end (or --past-end)".into());
        }
        let now = now(a, &mut node)? as i64;
        for (o, which) in [(&l, "long"), (&s, "short")] {
            if past_end(o, now) {
                return Err(format!("REFUSED: the {which} order ended at DAA {} (now {now}): its owner expects it back, not matched. `two-end` returns it; --past-end matches it", o.end));
            }
        }
    }
    let n = if a.has("units") { parse_amount(a.need("units")?, tpl.scale)? } else { l.left.min(s.left) };
    let x = if a.has("price") {
        price(a, "price")?
    } else {
        match (ll.f.daa, sl.f.daa) {
            (Some(dl), Some(ds)) if dl < ds => {
                println!("the price: the long order's limit, {} KAS (it landed first, at DAA {dl})", fmt_kas(l.limit as i128));
                l.limit
            }
            (Some(dl), Some(ds)) if ds < dl => {
                println!("the price: the short order's limit, {} KAS (it landed first, at DAA {ds})", fmt_kas(s.limit as i128));
                s.limit
            }
            (Some(d), Some(_)) => return Err(format!("both orders landed at DAA {d}: neither landed first, and the tool picks no price of its own. Say it: --price KAS, within both limits")),
            _ => return Err("which order landed first is not known (an order's file says no DAA: --node URL reads it), and the tool picks no price of its own: give --price KAS, within both limits".into()),
        }
    };
    let script = script_in(a, &ll.lib, "KpfTMatch2", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, m) = tb::two_match(&ll.lib, &tpl, &live(&ll, l), &live(&sl, s), &script, n, x, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let small = [Some(m.account.pot()), if let TwoRest::Order(_, v) = m.long { Some(v) } else { None }, if let TwoRest::Order(_, v) = m.short { Some(v) } else { None }];
    if small.iter().flatten().any(|v| *v < TOOL_MIN) && !a.has("small") {
        return Err("REFUSED: the match writes an account or a rest of less than 5 KAS (docs 15.21); --small writes it".into());
    }
    let sg = b.sign(&keys).map_err(e)?;
    if m.tips < sg.fee as i64 + ORACLE_FEE {
        println!("NOTE: the tips ({} KAS) do not pay this match's fees ({} KAS): a sender looking for a gain does not send it", fmt_kas(m.tips as i128), fmt_kas((sg.fee as i64 + ORACLE_FEE) as i128));
    }
    let find = |h: &[u8; 32]| sg.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&ll.lib, h));
    let mut made = vec![Made2::Obj(find(&m.account.hash()).ok_or("the account is not written")?, TwoObj::Account(m.account.clone()), None), Made2::Script(2, "KpfTMatch2")];
    for r in [m.long, m.short] {
        if let TwoRest::Order(o, _) = r {
            made.push(Made2::Obj(find(&o.hash()).ok_or("a rest is not written")?, TwoObj::Order(o), Some(tpl)));
        }
    }
    let w = kpf_protocol::two::worth(n, x, tpl.scale);
    println!("an account of two: A long {} units at {} KAS, worth {} KAS; A's margin {}, B's {}; the cushions {} (B keeps) and {} (A keeps); the prices promised {} and {}", fmt_kas(n as i128 * 100_000_000 / tpl.scale as i128), fmt_kas(x as i128), fmt_kas(w as i128), fmt_kas(m.account.a_margin as i128), fmt_kas(m.account.b_margin as i128), fmt_kas(m.account.a_cushion as i128), fmt_kas(m.account.b_cushion as i128), fmt_kas(m.account.a_price as i128), fmt_kas(m.account.b_price as i128));
    sent(a, "two-match", &sg, net, &mut node, &ll.lib, &made)
}

/// `two-off` (its owner, `by_owner`) and `two-end` (anyone, after its end). An end shows an input that landed at or
/// after it: where the funder has none, with `--submit` and a node it sends itself one first (`fresh_coin_at`).
pub fn off_cmd(a: &Args, by_owner: bool) -> R<()> {
    let net = opts(a, &["order", "script"])?;
    let mut node = connect(a)?;
    let (l, o, _) = order_at(a.need("order")?, &mut node, net)?;
    let script = script_in(a, &l.lib, "KpfTOff2", &mut node, net)?;
    let step = |node: &mut N| -> R<()> {
        let (fk, keys, fu) = funding(a, net, node)?;
        let p = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
        let b = if by_owner {
            let b = tb::two_off(&l.lib, &live(&l, o), &script, p).map_err(e)?;
            println!("all it holds, {} KAS, back to its owner {}", fmt_kas(l.f.amount as i128), p2pk_address(&o.owner, net));
            b
        } else {
            let (b, to_owner, k) = tb::two_end(&l.lib, &live(&l, o), &script, p).map_err(e)?;
            println!("its owner is paid {} KAS; the sender keeps {} KAS of its tip", fmt_kas(to_owner as i128), fmt_kas(k as i128));
            b
        };
        let sg = b.sign(&keys).map_err(e)?;
        sent(a, if by_owner { "two-off" } else { "two-end" }, &sg, net, node, &l.lib, &[Made2::Script(1, "KpfTOff2")])
    };
    match step(&mut node) {
        Err(x) if !by_owner && x.contains(LATE_COIN) && a.has("submit") && node.is_some() => {
            println!("the order's end asks a coin that landed at or after it, and the funder has none: it sends itself one");
            fresh_coin_at(a, o.end)?;
            step(&mut node)
        }
        r => r,
    }
}

/// `two-add`: anyone adds to a side's margin. What is done on the account at will shows an input that landed at or
/// after its time: where the funder has none, with `--submit` and a node it sends itself one first.
pub fn add_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["account", "side", "amount", "script"])?;
    let mut node = connect(a)?;
    let (l, x) = account_at(a, &mut node, net)?;
    // (The time written is the account's landing and its lateness: the script reads where it landed.)
    let landed = l.f.known_daa()?;
    let side = side_of(a.need("side")?)?;
    let amount = price(a, "amount")?;
    if amount < NOTE_MIN {
        return Err("an addition is 0.2 KAS or more (docs/DESIGN-BILATERAL-STEP1.md 10, S5)".into());
    }
    let script = script_in(a, &l.lib, "KpfTAdd2", &mut node, net)?;
    let acct = OLive { daa: landed, ..live(&l, x.clone()) };
    let step = |node: &mut N| -> R<()> {
        let (fk, keys, fu) = funding(a, net, node)?;
        let (b, next) = tb::two_add(&l.lib, &acct, &script, side, amount, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
        println!("{} KAS added to side {}; nothing is done on the account at will before DAA {}", fmt_kas(amount as i128), crate::tcmds::word(side), next.at_will);
        let sg = b.sign(&keys).map_err(e)?;
        sent(a, "two-add", &sg, net, node, &l.lib, &[Made2::Obj(0, TwoObj::Account(next), None), Made2::Script(1, "KpfTAdd2")])
    };
    match step(&mut node) {
        Err(m) if m.contains(LATE_COIN) && a.has("submit") && node.is_some() => {
            println!("the account's time asks a coin that landed at or after it, and the funder has none: it sends itself one");
            fresh_coin_at(a, x.at_will)?;
            step(&mut node)
        }
        r => r,
    }
}

/// `two-close`: both users sign (`--key` twice, or the funder and `--key`); the account is paid out as they say, and
/// the two parts are all it holds (review T28-6): nothing of it goes to whoever funds the close.
pub fn close_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["account", "to-a", "to-b", "script"])?;
    let mut node = connect(a)?;
    let (l, x) = account_at(a, &mut node, net)?;
    let (to_a, to_b) = (price(a, "to-a")?, price(a, "to-b")?);
    both_paid(l.f.amount as i64, to_a, to_b).map_err(|m| format!("REFUSED: {m}. The account holds {} KAS: --to-a and --to-b are all of it", fmt_kas(l.f.amount as i128)))?;
    let script = script_in(a, &l.lib, "KpfTBoth2", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let b = tb::two_both(&l.lib, &live(&l, x.clone()), &script, to_a, to_b, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("A ({}) is paid {} KAS and B ({}) {} KAS: all the account holds", p2pk_address(&x.a_key, net), fmt_kas(to_a as i128), p2pk_address(&x.b_key, net), fmt_kas(to_b as i128));
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "two-close", &sg, net, &mut node, &l.lib, &[Made2::Script(1, "KpfTBoth2")])
}
