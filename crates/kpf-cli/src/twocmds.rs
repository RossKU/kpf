//! The commands of accounts of two, steps 1 and 2 and several legs (docs/DESIGN-BILATERAL-STEP1.md 7.3 and 11,
//! -STEP2.md 6.3, DESIGN-STEP2-LEGS.md 5.3; the feature `two`). As every
//! command of the account family: offline unless `--node` is given, nothing submitted without `--submit`, every
//! transaction verified in the script engine first, a copy of a script and an anchor found at the node where no file
//! names one, the funder's coins read from the node or from `--funding`, and the files of what a transaction makes
//! written under `--out-dir` (under its `dry-run/` unless the node accepted the transaction). On testnet-10 alone
//! (section 11, the founder's word: "it may be used on the testnet"): a node or a submission on any other network is
//! refused. Since step 2 an account of two is also ended by one side alone, by a statement (a close alone, a step by
//! the other side), and a gain is taken by one; a side is handed to a newcomer that signs.
//!
//! The file of an object of two is an object's file (`kpf-object/1`: its UTXO and its redeem script) with the
//! object's state (`two`, `TwoObj::encode`) and its library; an order's holds its template's 201 bytes too. A copy
//! of a script is a file of its own (`--script`): after a transaction, the copy it used is the file of the output at
//! the copy's index. An anchor of two's file is an object of two of kind 28; a statement's holds the account as the
//! statement binds it (its stater's time written), the statement and its words.

use std::path::Path;

use kpf_protocol::committee::blake2b;
use kpf_protocol::cross::{XLeg, SIDE_A, SIDE_B};
use kpf_protocol::thin::leg_bytes;
use kpf_protocol::thin_build::{self as thb, Anchor};
use kpf_protocol::two::{anchor_two_hash, stater_of, ATake, Pointed, Stated, KIND_ACCOUNT_LIQ, KIND_ACCOUNT_TAKE};

use kaspa_consensus_core::tx::{Transaction, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::error::{from_hex, hex32, to_hex};
use kpf_protocol::network::{p2pk_address, Network};
use kpf_protocol::oracle_build::{OLive, OSigned};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin::ORACLE_FEE;
use kpf_protocol::thin_artifacts as pinned;
use kpf_protocol::thin_build::{hash_spk, LibScript, Payer, ANCHOR_VALUE_MIN};
use kpf_protocol::tx::KeyUtxo;
use kpf_protocol::two::{both_paid, past_end, By, Two, TwoObj, TwoOrder, TwoRest, TwoTemplate, NOTE_MIN};
use kpf_protocol::two_build as tb;
use serde_json::Value;

use crate::acmds::{fresh_coin_at, LATE_COIN};
use crate::args::{fmt_kas, parse_amount, Args};
use crate::cmds::{connect, e, int_or, price, with_node_facts, R};
use crate::files::{read_json, write_json, ObjFile};
use crate::ocmds::{finish_signed, funding, now, only, out_dir, rate};
use crate::tcmds::{file_of, found, side_of, tx_file, N};

pub const HELP: &str = "
Accounts of two (no shard: docs/DESIGN-BILATERAL.md 13, -STEP1 and -STEP2; the build with the feature `two`)
  Every command below takes --funder KEY, --node URL or --funding FILE, [--submit] and [--out-dir DIR]. A copy of
  its script is found at the node; --script FILE names one. TESTNET-10 ALONE: a node or --submit on any other
  network is refused. An account of two ends by both signatures, by a close alone or by a step by the other side;
  a side states nothing again for twice the life of a statement (its time, written when it states).
  two-lib          [--anchors N] [--script-value KAS] | --lib GENESIS-tx.json   a library of the default build's 75
                   scripts and the twelve (87), and a registry of two of it, anchors of tag 28 (with --lib: a
                   registry of that library alone)
  two-order        --market M.json --way long|short --units N --limit KAS --margin KAS [--ask-bps N] [--keep-bps N]
                   [--tip KAS] [--least N] [--end DAA | --days N] [--dispute-daa 600] [--bond-bps 1000] [--small]
                   [--market-only] [--apart]
                   --registry REGISTRY-tx.json (--lib GENESIS-tx.json | --anchor FILE)   an order for an account of
                   two, in the funder's name. MARKED by default (way 11 or 12): its account may be gathered with every
                   account of this key and the counterparty's, in every market whose orders were marked too;
                   --market-only (way 1 or 2) in this market alone; --apart places it from a key of its own, derived
                   from the funder's and written beside the files (never gathered with the funder's own). The dispute
                   period is 600 DAA at the least. An end is checked against the present (--daa NOW, or the node's). The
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
  two-take         --account FILE --side a|b [--amount KAS | --keep KAS] (--t0 DAA --price KAS | --tick-log FILE)
                   [--key K]   the side's key states a gain taken out above its floor (0.1 KAS at the least);
                   refused before the side's time
  two-leave        --account FILE --side a|b (--t0 DAA --price KAS | --tick-log FILE) [--key K]   the side's key
                   closes the account alone at the price stated; each side is paid its due once it is applied
  two-liq          --account FILE --side a|b (--t0 DAA --price KAS | --tick-log FILE) [--key K]   the OTHER side's
                   key steps the side, below its maintenance less the tolerance; the account ends, the fee the
                   stepper's
                   A --price of these three is held to the feed's last tick (--tick-log FILE): further than the
                   account's tolerance from it, or with no tick to hold it to, it is refused unless --force. Each
                   is of a time of the members' grid, a multiple of 100 DAA (a --t0 off it is refused; with
                   --tick-log, the last tick on it no older than the lateness less 60 DAA, else the next)
  two-dispute      --stated FILE (--point N | --price KAS)   a bond as large as the claimer's; or the first point
                   wrong at the price (held to the tick, or to the statement's own price, unless --force)
  two-answer       --stated FILE [--at N] [--note FILE --node URL]   the end, a row, or a price with a citation
  two-settle | two-late | two-lapse | two-dismiss   --stated FILE   applied after its dispute period; ended as late;
                   a point nobody answered (both bonds back); a dispute that came too late
  two-pass         --account FILE --side a|b --to KEY [--price KAS] [--partial FILE]   the side's key and the
                   newcomer sign (the newcomer funds and pays the leaver); the one that stays is not asked. With
                   --partial the newcomer signs first, and the leaver lands it: two-cosign --tx FILE --lib GENESIS
                   --key LEAVER --price KAS --node URL --submit (refused where the leaver is paid less than --price).
                   A side is handed on from its own time, which no addition moves
  two-watch        (--account FILE | --stated FILE) (--price KAS | --tick-log FILE) [--daa NOW]
                   [--do dispute,answer,settle]   one pass over one account or statement: what stands on it, judged
                   at the price, and what the funder's tool sends of it. A --price further than the tolerance from
                   the tick, or from the statement's own price, is refused unless --force; --do dispute asks
                   --tick-log
  two-watch        --dir DIR --do gather,net [--keys K,K] [--gather-script FILE] [--net-script FILE]
                   [--price KAS | --tick-log FILE] [--take-surplus [--t0 DAA] [--take-script FILE]]   one pass over
                   the funder's accounts in DIR: two of one counterparty gathered, else two legs of one market netted
                   (opposite ways first), by nobody's signature, or by the funder's key alone where the other side
                   stated; one transaction a pass (and the take of --take-surplus)
  two-gather       --account FILE --account FILE [--alone | --both [--partial FILE]]   anyone: two accounts of the
                   same two keys (one market, or both marked) made one at the first's slot, legs side by side,
                   margins and cushions summed, no price; nobody signs where neither side ever stated on them; where
                   one did, the other side's key alone (--alone: yours, your own time nothing or even) or both keys
                   (--both). Unless both sign, two latenesses after each account landed
  two-net          --account FILE [--legs I,J] [--alone | --both [--partial FILE]] [--price KAS | --tick-log FILE]
                   [--take-surplus [--t0 DAA] [--take-script FILE] [--force]]   anyone: two legs of one market set off
                   (the cushions scaled down by what cancels) or merged; two that cancel whole end the account; who
                   signs as two-gather. After a set-off each side's surplus at the price is offered; --take-surplus
                   takes the funder's side's out in the same pass (a take, held as two-take is)
";

/// The commands here that send one transaction: sent again where the node refused it for an output another
/// transaction spent, and this try sent nothing (`run`, docs 15.20). `two-lib` sends two.
pub const AGAIN: [&str; 17] = ["two-order", "two-match", "two-off", "two-end", "two-add", "two-close", "two-take", "two-leave", "two-liq", "two-dispute", "two-answer", "two-settle", "two-late", "two-lapse", "two-dismiss", "two-gather", "two-net"];

/// The least the tool writes under an id (docs 15.21), unless `--small`.
const TOOL_MIN: i64 = 500_000_000;

/// The options of a command, and its network: testnet-10 alone where a node is named or a transaction sent (the
/// paper's section 11). No file is written partly signed but a hand-over's: both keys are given here.
fn opts(a: &Args, extra: &[&str]) -> R<Network> {
    opts_with(a, extra, false)
}

fn opts_with(a: &Args, extra: &[&str], partial: bool) -> R<Network> {
    if a.has("partial") && !partial {
        return Err("this transaction of two is not written partly signed: give both keys here (--key twice). A hand-over is (two-pass --partial)".into());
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
/// 87 scripts and nothing else (`two_lib_check`), or a bare id with `--lib-unchecked` alone.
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
    println!("library {}: its genesis writes the 87 scripts of a library with accounts of two and nothing else under its id", to_hex(&id));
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
        TwoObj::Anchor => ANCHOR_VALUE_MIN as i64,
        TwoObj::Stated { st, .. } => st.held + st.bond,
        TwoObj::Pointed { q, .. } => q.st.held + 2 * q.st.bond,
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

/// `--account` of a close by both (review T32-7): as `account_at`, and an account whose count of legs is not its
/// chain's is loaded too, said so (`TwoObj::decode_to_close`). Only a lie nobody disputed writes one; every statement
/// on it is answered wrong and no gather by nobody or net takes it, so a close by both ends it. No other command
/// loads it.
fn account_to_close(a: &Args, node: &mut N, net: Network) -> R<(Loaded, Two)> {
    let first = match account_at(a, node, net) {
        Ok(r) => return Ok(r),
        Err(m) => m,
    };
    let path = a.need("account")?;
    let v = read_json(path)?;
    let f = with_node_facts(ObjFile::from_json(&v).map_err(|x| format!("{path}: {x}"))?, node, net)?;
    let Some(x) = v.get("two").and_then(Value::as_str).and_then(|h| from_hex(h).ok()).and_then(|b| TwoObj::decode_to_close(&b).ok()) else { return Err(first) };
    let lib = hex32(v.get("library").and_then(Value::as_str).ok_or_else(|| format!("{path}: no `library`"))?).map_err(e)?;
    if pinned::kit().read(&f.redeem) != Some((lib, x.hash())) {
        return Err(format!("{path}: the state in the file is not the one its script carries"));
    }
    if (f.amount as i64) < x.pot() {
        return Err(format!("{path}: REFUSED: the object holds {} KAS and its state says at least {}", fmt_kas(f.amount as i128), fmt_kas(x.pot() as i128)));
    }
    println!("WARNING: this account's count of legs ({}) is not its chain's ({}): only a statement nobody disputed that lied of its legs writes one. Every statement on it is answered wrong, and no gather by nobody or net takes it: a close by both ends it", x.legs_n(), x.legs.len());
    Ok((Loaded { f, lib, obj: TwoObj::Account(x.clone()), v }, x))
}

/// What a transaction made that a later command takes as a file.
enum Made2 {
    /// An object of two at an output (an order with its template).
    Obj(usize, TwoObj, Option<TwoTemplate>),
    /// The copy of a script, gone on.
    Script(usize, &'static str),
}

/// The files of what `tx` made, in `dir`.
fn write_two(tx: &Transaction, made: &[Made2], lib: &[u8; 32], net: Network, dir: &Path) -> R<()> {
    let tag: String = tx.id().to_string().chars().take(8).collect();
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
        };
        let p = dir.join(format!("{tag}-out{i}-{name}.json"));
        write_json(&p, &v)?;
        println!("written: {}", p.display());
    }
    Ok(())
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
        println!("library {} (87 scripts: the default build's 75 and KpfTPlace2, KpfTMatch2, KpfTOff2, KpfTAdd2, KpfTBoth2, KpfTChange2, KpfTStepEnd2, KpfTStepLiq2, KpfTStepPrice2, KpfTPass2, KpfTGather2, KpfTNet2; {} KAS a copy)", to_hex(&lib), fmt_kas(value as i128));
        // (The registry is paid by the genesis' change, output 0: with --submit it spends an output of a
        // transaction the node holds and has not put in a block yet. Should the node refuse that, `two-lib --lib`
        // with the genesis' file makes the registry alone.)
        (lib, vec![KeyUtxo { outpoint: TransactionOutpoint { transaction_id: gs.tx.id(), index: 0 }, amount: gs.tx.outputs[0].value, daa: 0, key: fk }])
    };
    let (r, rid) = tb::two_registry_genesis(&lib, anchors, ANCHOR_VALUE_MIN, Payer { funds: &funds, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let made: Vec<Made2> = tb::two_registry_anchors(&r.tx, &lib, 0).iter().map(|x| Made2::Obj(x.op.index as usize, TwoObj::Anchor, None)).collect();
    let rs = r.sign(&keys).map_err(e)?;
    sent(a, "two-lib: a registry of two of the library", &rs, net, &mut node, &lib, &made)?;
    println!("registry {}: {anchors} anchors of two (tag 28) of the library, {} KAS each. Its genesis' file (the second written above) is --registry; the library's is --lib", to_hex(&rid), fmt_kas(ANCHOR_VALUE_MIN as i128));
    Ok(())
}

/// `two-order`: an order of two in the funder's name, through an anchor of the registry.
pub fn order_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["market", "way", "units", "limit", "margin", "ask-bps", "keep-bps", "tip", "least", "end", "days", "dispute-daa", "bond-bps", "anchor", "registry", "registry-unchecked", "lib", "lib-unchecked", "script", "small", "market-only", "apart"])?;
    let mut node = connect(a)?;
    let (t, market, committee, scale, price_max) = crate::ccmds::market_parts(a.need("market")?)?;
    let tpl = TwoTemplate { t, market, committee, scale, price_max, dispute_daa: int_or(a, "dispute-daa", 600)?, bond_bps: int_or(a, "bond-bps", 1_000)? };
    tpl.tool_check().map_err(e)?;
    let side_way = match a.need("way")? {
        "long" => LONG,
        "short" => SHORT,
        w => return Err(format!("--way is long or short, not `{w}`")),
    };
    // The mark by default (docs/DESIGN-STEP2-LEGS.md 3.1, decided): way 11 or 12; --market-only writes 1 or 2.
    let marked = !a.has("market-only");
    let way = TwoOrder::way_of(side_way, marked);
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
    let anchor = anchor_two_of(a, &lib, &mut node, net)?;
    let s = script_in(a, &lib, "KpfTPlace2", &mut node, net)?;
    let (fk, mut keys, fu) = funding(a, net, &mut node)?;
    // --apart: a key of its own, derived from the funder's secret and this anchor's outpoint, and written beside the
    // files (docs/DESIGN-STEP2-LEGS.md 4): anyone gathers only accounts of the same two keys.
    let owner = if a.has("apart") {
        let k = crate::keys::load(Path::new(a.need("funder")?))?;
        let secret = blake2b(&[&b"kpf two apart key"[..], &k.secret, &anchor.op.transaction_id.as_bytes(), &anchor.op.index.to_le_bytes()].concat());
        let dir = out_dir(a, false);
        let kf = crate::keys::write_key(&dir.join(format!("apart-{}.key.json", &to_hex(&kpf_protocol::tx::pubkey_of(&secret).map_err(e)?)[..16])), &secret, net)?;
        keys.add_secret(&secret).map_err(e)?;
        println!("--apart: the order is placed from a key of its own, {} (its file is written beside the others; keep it: it signs for this account)", p2pk_address(&kf.public, net));
        kf.public
    } else {
        fk
    };
    let o = TwoOrder { tpl: tpl.hash(), owner, way, left, limit: price(a, "limit")?, margin, tip, ask: int_or(a, "ask-bps", 0)?, keep: int_or(a, "keep-bps", 0)?, least, end };
    o.check().map_err(e)?;
    // What the order's account will be, said before it is placed (WHOLE 4.7).
    if marked {
        println!("MARKED: its account will be one margin with everything this key holds with whoever fills it, in every market whose orders were marked too (--market-only keeps it to this market; --apart to a key of its own)");
        println!("{MARKED_NOTE}");
    } else {
        println!("its account will be one margin with everything this key holds with whoever fills it, in this market");
    }
    println!("{}", legs_limits(tpl.t.late_daa, tpl.dispute_daa));
    let b = tb::two_place(&lib, &anchor, &s, &o, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "two-order", &sg, net, &mut node, &lib, &[Made2::Obj(0, TwoObj::Order(o), Some(tpl)), Made2::Script(1, "KpfTPlace2"), Made2::Obj(2, TwoObj::Anchor, None)])?;
    println!("NOTE: the most the account of two can pay you is the other side's margin, at least the cushion this order asks; no cover");
    println!("NOTE: only two-off protects an order whose limit is stale or whose end is past: until somebody ends it, it is matched at whatever price within both limits its sender picks");
    Ok(())
}

/// The files of the order of the folder `dir` that are of the way `way` (with a node, those whose outputs it lists).
fn orders_in(dir: &str, way: i64, node: &mut N, net: Network) -> R<Vec<String>> {
    let mut files: Vec<String> = std::fs::read_dir(dir).map_err(|x| format!("{dir}: {x}"))?.flatten().map(|en| en.path()).filter(|p| p.extension().and_then(|x| x.to_str()) == Some("json")).map(|p| p.display().to_string()).collect();
    files.sort();
    Ok(files.into_iter().filter(|p| order_at(p, node, net).is_ok_and(|(_, o, _)| o.side_way() == way)).collect())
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
    if l.side_way() != LONG || s.side_way() != SHORT {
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
    println!("{}", if m.account.marked() { "the account is MARKED (both orders were): it may be gathered across markets" } else { "the account is of this market alone (an order was not marked)" });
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
    let (l, x) = account_to_close(a, &mut node, net)?;
    let (to_a, to_b) = (price(a, "to-a")?, price(a, "to-b")?);
    both_paid(l.f.amount as i64, to_a, to_b).map_err(|m| format!("REFUSED: {m}. The account holds {} KAS: --to-a and --to-b are all of it", fmt_kas(l.f.amount as i128)))?;
    let script = script_in(a, &l.lib, "KpfTBoth2", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let b = tb::two_both(&l.lib, &live(&l, x.clone()), &script, to_a, to_b, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("A ({}) is paid {} KAS and B ({}) {} KAS: all the account holds", p2pk_address(&x.a_key, net), fmt_kas(to_a as i128), p2pk_address(&x.b_key, net), fmt_kas(to_b as i128));
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "two-close", &sg, net, &mut node, &l.lib, &[Made2::Script(1, "KpfTBoth2")])
}

// ================================================================ step 2 (docs/DESIGN-BILATERAL-STEP2.md 6.3; its section 10 holds)
//
// The statements on an account of two (`two-take`, `two-leave`, `two-liq`), what follows them (`two-dispute`,
// `two-answer`, `two-settle`, `two-late`, `two-lapse`, `two-dismiss`), a side handed on (`two-pass`, partly signed,
// then `two-cosign`), and one pass over one account or statement (`two-watch`). The generic part of the covered
// family's `stated-*` commands is their builders' (`thin_build::point_dispute`, `stated_settle`, `stated_late`,
// `point_lapse`, `point_dismiss`, `step_row_at`), which these commands use as they are (through `two_build`'s names
// for them); the covered commands themselves read files of `aobj`, which knows no object of two (step 1, 11).

/// The format of a partly signed transaction of two (`two-pass --partial`), which `two-cosign` reads.
pub const TWO_PARTIAL: &str = "kpf-two-partial/1";

/// An anchor of a registry of two: `--anchor FILE` (an anchor of two's file), held to the registry `--registry`
/// (the file of its genesis, read and held to anchors of two of `lib` and nothing else); or, without `--anchor`, one
/// of that registry found at the node. As `tcmds::anchor_of` (review T1b, F14), for anchors of tag 28.
fn anchor_two_of(a: &Args, lib: &[u8; 32], node: &mut N, net: Network) -> R<Anchor> {
    let checked = |path: &str| -> R<[u8; 32]> {
        let id = tb::two_registry_check(&tx_file(path)?, lib).map_err(|x| format!("{path}: {x}"))?;
        println!("registry {}: its genesis writes anchors of two of this library and nothing else under its id", to_hex(&id));
        Ok(id)
    };
    if !a.has("anchor") {
        let path = a.get("registry").ok_or("give --anchor FILE, or --registry REGISTRY-tx.json and --node URL to find an anchor of that registry at the node")?;
        let id = checked(path)?;
        let f = found(node, net, pinned::kit().object(lib, &anchor_two_hash()), &id, "anchor of the registry of two", "anchor")?;
        if f.amount < ANCHOR_VALUE_MIN {
            return Err("the anchor found holds less than an anchor does".into());
        }
        println!("anchor: the one at {}:{}, found at the node", f.op.transaction_id, f.op.index);
        return Ok(OLive { s: (), value: f.amount, id: Some(f.covenant_id), op: f.op, daa: f.daa.unwrap_or(0) });
    }
    let l = load(a.need("anchor")?, node, net)?;
    if !matches!(l.obj, TwoObj::Anchor) {
        return Err(format!("--anchor is an {}, not an anchor of two (an anchor of a registry of the covered form is no way in: docs/DESIGN-BILATERAL-STEP2.md 1.1)", l.obj.kind()));
    }
    if l.lib != *lib {
        return Err("--anchor is of another library".into());
    }
    match a.get("registry") {
        Some(path) => {
            if l.f.covenant_id.as_bytes() != checked(path)? {
                return Err("REFUSED: --anchor is not of the registry --registry begins".into());
            }
        }
        None if a.has("registry-unchecked") => println!("WARNING: the registry of this anchor ({}) was NOT checked (--registry-unchecked)", l.f.covenant_id),
        None => return Err("REFUSED: the anchor's registry is not checked. Give the file of the registry's genesis transaction (--registry <txid>-tx.json: `two-lib` writes it), which is read and held to anchors of two and nothing else; or --registry-unchecked, if you checked it yourself".into()),
    }
    Ok(live(&l, ()))
}

/// The time and the price a statement of the lateness `late` is of (`KpfTChange2` takes a time of the members' grid
/// alone; review T31-9), as the covered family's (`acmds::stated_t0`): `--t0 DAA`, refused off the grid (`on_grid`),
/// and `--price KAS`; or the feed's last tick of the grid no older than the lateness less sixty DAA, else the next
/// (`--tick-log FILE`, docs 15.23; `acmds::grid_tick_pick`), its time and its reading. With neither time, the node's:
/// the last time of the grid that leaves sixty DAA of the lateness, or the next, waited for.
fn tick_of(a: &Args, node: &mut N, late: i64) -> R<(i64, i64)> {
    let t0 = crate::acmds::stated_t0(a, node, late)?;
    let p = if !a.has("price") && a.has("tick-log") { crate::acmds::grid_tick_pick(a, node, late)?.1 } else { price_of(a)? };
    Ok((t0, p))
}

/// Review T29-4: a price typed by hand (`--price`) is held to the feed's last tick (`--tick-log`), or where there is
/// none to `reference` (a statement's own price, for a watch or a dispute): one further than the account's tolerance
/// (`g_bps`) from it is refused unless `--force`. With neither, a statement's price is refused unless `--force`: a
/// price checked against nothing is answered wrong where it is typed wrong, and its bond is lost. The feed's own
/// reading (`--tick-log` and no `--price`) is used as it is.
///
/// `feed`: the feed's reading the price is held to where there is `--tick-log` (a statement's: the tick of the grid it
/// is of, `acmds::grid_tick_pick`; a watch's or a dispute's: the last tick, `acmds::tick_pick`).
fn price_checked(a: &Args, p: i64, g_bps: i64, feed: Option<i64>, reference: Option<(i64, &str)>) -> R<()> {
    if !a.has("price") {
        return Ok(());
    }
    let (r, what) = if let Some(f) = feed {
        (f, "the feed's last tick")
    } else if let Some(x) = reference {
        x
    } else if a.has("force") {
        println!("WARNING: --price {} KAS is held to nothing (no --tick-log): taken as it is (--force)", fmt_kas(p as i128));
        return Ok(());
    } else {
        return Err(format!("REFUSED: --price {} KAS is held to nothing: give --tick-log FILE (the feed's last tick), and the price is held to it within the account's tolerance ({g_bps} basis points). A price typed wrong is answered wrong: the bond lost and the side's time written for two lives. --force if you mean it. Nothing is sent", fmt_kas(p as i128)));
    };
    let off = (p as i128 - r as i128).abs() * 10_000;
    if off <= r as i128 * g_bps as i128 {
        return Ok(());
    }
    let bps = off / (r as i128).max(1);
    if a.has("force") {
        println!("WARNING: --price {} KAS is {bps} basis points from {what} ({} KAS), beyond the tolerance of {g_bps}: taken as it is (--force)", fmt_kas(p as i128), fmt_kas(r as i128));
        return Ok(());
    }
    Err(format!("REFUSED: --price {} KAS is {bps} basis points from {what} ({} KAS), beyond the account's tolerance of {g_bps}: a typing error is answered against you and costs the bond. Nothing is sent; --force if that is the market", fmt_kas(p as i128), fmt_kas(r as i128)))
}

/// The feed's reading of its last tick where there is `--tick-log` (a watch's or a dispute's reference).
fn last_tick(a: &Args) -> R<Option<i64>> {
    Ok(if a.has("tick-log") { Some(crate::acmds::tick_pick(a)?.1) } else { None })
}

/// The price: `--price KAS`, or the feed's reading of its last tick (`--tick-log FILE`).
fn price_of(a: &Args) -> R<i64> {
    if a.has("price") {
        price(a, "price")
    } else if a.has("tick-log") {
        Ok(crate::acmds::tick_pick(a)?.1)
    } else {
        Err("give --price KAS (the price of the statement's time), or --tick-log FILE (the feed's last tick)".into())
    }
}

/// The statement of the file at `path`: what it binds, the statement and its words, and the disputed point if any.
#[allow(clippy::type_complexity)]
fn stated_at(path: &str, node: &mut N, net: Network) -> R<(Loaded, Two, Stated, Vec<u8>, Option<Pointed>)> {
    let l = load(path, node, net)?;
    match l.obj.clone() {
        TwoObj::Stated { on, st, said } => Ok((l, on, st, said, None)),
        TwoObj::Pointed { on, q, said } => Ok((l, on, q.st, said, Some(q))),
        o => Err(format!("{path} is an {}, not a statement of two", o.kind())),
    }
}

fn side_word(side: i64) -> &'static str {
    if side == SIDE_A {
        "A"
    } else {
        "B"
    }
}

fn kind_word(kind: i64) -> &'static str {
    match kind {
        KIND_ACCOUNT_TAKE => "a take (kind 2)",
        KIND_ACCOUNT_LIQ => "a step (kind 3)",
        _ => "a close alone (kind 4)",
    }
}

/// What a statement says of itself, before it is sent or when it is watched.
fn show_stated(on: &Two, st: &Stated, tk: &ATake, landed: Option<u64>) {
    let stater = stater_of(st.kind, tk.side);
    println!("{} on side {}, stated by side {} at the price {} KAS of DAA {}; bond {} KAS", kind_word(st.kind), side_word(tk.side), side_word(stater), tk.rows.last().map(|r| fmt_kas(r.a as i128)).unwrap_or_default(), st.t0, fmt_kas(st.bond as i128));
    println!("side {}'s time is written into the account it binds: it states nothing of a time before DAA {}, whatever becomes of this statement (docs/DESIGN-BILATERAL-STEP2.md 10, U2)", side_word(stater), on.time_of(stater).unwrap_or(0));
    for (i, o) in st.outs.list().iter().enumerate() {
        if o.key {
            println!("  entry {i}: {} KAS to {}", fmt_kas(o.value as i128), if o.to == on.a_key { "A" } else if o.to == on.b_key { "B" } else { "another key" });
        } else {
            println!("  entry {i}: the account goes on, holding {} KAS", fmt_kas(o.value as i128));
        }
    }
    if let Some(d) = landed {
        println!("applied by anyone once it stood {} DAA nobody disputing it (from DAA {}); disputed by DAA {} at the latest", st.window, d as i64 + st.window, st.last_dispute());
    }
}

/// `two-take`, `two-leave`, `two-liq`: a statement on `--account` of `--side` at the price of `--t0` (or of the
/// feed's tick). A take and a close alone are the side's own key's; a step on a side is the other side's.
pub fn state_cmd(a: &Args, kind: i64) -> R<()> {
    let net = opts(a, &["account", "side", "amount", "keep", "price", "t0", "script", "force"])?;
    let mut node = connect(a)?;
    let (l, x) = account_at(a, &mut node, net)?;
    let side = side_of(a.need("side")?)?;
    let (t0, p) = tick_of(a, &mut node, x.t.late_daa)?;
    // (The feed's reading a typed price is held to: of the tick the statement is of, where its time is the feed's; of
    // the last tick, where `--t0` is said.)
    let feed = if !a.has("tick-log") {
        None
    } else if a.has("t0") {
        Some(crate::acmds::tick_pick(a)?.1)
    } else {
        Some(crate::acmds::grid_tick_pick(a, &mut node, x.t.late_daa)?.1)
    };
    price_checked(a, p, x.t.g_bps, feed, None)?;
    if a.has("tick-log") && x.t.g_bps < 25 {
        println!("NOTE: the account's tolerance is {} basis points: two readers of one tick differ by up to 15.5 (docs/DESIGN-BILATERAL-STEP2.md 2.8); a watcher may dispute a right statement", x.t.g_bps);
    }
    let prices = market_prices(a, &x, p)?;
    let stater = stater_of(kind, side);
    if t0 < x.time_of(stater).unwrap_or(0) {
        let d = x.time_of(stater).unwrap_or(0) - t0;
        return Err(format!("REFUSED: side {} states nothing of a time before DAA {} (its last statement's time and twice the longest a statement lives): {d} DAA after this one, about {} s. Nothing is sent", side_word(stater), x.time_of(stater).unwrap_or(0), d / 10 + 1));
    }
    let script = script_in(a, &l.lib, "KpfTChange2", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let claimer = x.key_of(stater).ok_or("a side is a or b")?;
    if !keys.has(&claimer) {
        return Err(format!("REFUSED: {} is stated by side {}'s key ({}), which is not given: --key FILE (or as --funder)", kind_word(kind), side_word(stater), p2pk_address(&claimer, net)));
    }
    let acct = live(&l, x.clone());
    let pay = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let (b, st, tk) = match kind {
        KIND_ACCOUNT_TAKE => {
            let max = x.take_max(side, &prices);
            let amount = if a.has("amount") { price(a, "amount")? } else { (max - if a.has("keep") { price(a, "keep")? } else { 0 }).max(0) };
            println!("side {} takes {} KAS (the most it takes at {} KAS: {} KAS)", side_word(side), fmt_kas(amount as i128), fmt_kas(p as i128), fmt_kas(max as i128));
            tb::two_take(&l.lib, &acct, &script, side, amount, &prices, t0, pay).map_err(e)?
        }
        _ => {
            let (b, st, tk, end) = if kind == KIND_ACCOUNT_LIQ { tb::two_liq(&l.lib, &acct, &script, side, &prices, t0, pay) } else { tb::two_leave(&l.lib, &acct, &script, side, &prices, t0, pay) }.map_err(e)?;
            println!("the account ends: A is paid {} KAS, B {} KAS, the fee {} KAS; {} KAS to whoever applies it", fmt_kas(end.pay_a as i128), fmt_kas(end.pay_b as i128), fmt_kas(end.fee as i128), fmt_kas((end.to_applier + acct.value as i64 - x.pot()) as i128));
            (b, st, tk)
        }
    };
    let on = x.bound(kind, side, t0);
    show_stated(&on, &st, &tk, None);
    if x.legs.len() > 1 {
        println!("of the whole: {} legs, one price a market of one grid time; no leg leaves alone", x.legs.len());
    }
    if kind == KIND_ACCOUNT_TAKE || x.legs.len() > 1 {
        println!("{}", legs_limits(x.t.late_daa, x.dispute_daa));
    }
    let sg = b.sign(&keys).map_err(e)?;
    let title = match kind {
        KIND_ACCOUNT_TAKE => "two-take",
        KIND_ACCOUNT_LIQ => "two-liq",
        _ => "two-leave",
    };
    sent(a, title, &sg, net, &mut node, &l.lib, &[Made2::Obj(0, TwoObj::Stated { on, st, said: tk.said() }, None), Made2::Script(1, "KpfTChange2")])
}

/// The prices of a statement on `x`, one a leg: `--price KAS` for every leg, or (several legs, several markets) `--price`
/// once a market, in the order the account's legs first name the markets (docs/DESIGN-STEP2-LEGS.md 5.3: a price a
/// market, all of one grid time).
fn market_prices(a: &Args, x: &Two, p: i64) -> R<Vec<i64>> {
    let given = a.all("price");
    if given.len() <= 1 {
        return Ok(vec![p; x.legs.len()]);
    }
    let mut markets: Vec<[u8; 32]> = vec![];
    for l in &x.legs {
        if !markets.contains(&l.market) {
            markets.push(l.market);
        }
    }
    if given.len() != markets.len() {
        return Err(format!("--price is given {} times and the account's legs are of {} markets: once a market, in the order its legs name them", given.len(), markets.len()));
    }
    let ps: Vec<i64> = given.iter().map(|v| crate::args::kas(v).map_err(|m| format!("--price: {m}"))).collect::<R<Vec<_>>>()?;
    println!("a price a market: {}", ps.iter().map(|v| format!("{} KAS", fmt_kas(*v as i128))).collect::<Vec<_>>().join(", "));
    Ok(x.legs.iter().map(|l| ps[markets.iter().position(|m| *m == l.market).expect("a market")]).collect())
}

/// `two-dispute`: the funder disputes one point of the statement `--stated` with a bond as large as the claimer's:
/// `--point N`, or the first point that is wrong at `--price` (the committee's for the statement's time).
pub fn dispute_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["stated", "point", "price", "script", "force"])?;
    let mut node = connect(a)?;
    let (l, on, st, said, q) = stated_at(a.need("stated")?, &mut node, net)?;
    if q.is_some() {
        return Err("the statement is disputed already".into());
    }
    let tk = ATake::read(&said).ok_or("the statement's words are not a take's or an end's")?;
    let point = if a.has("point") {
        int_or(a, "point", 0)?
    } else {
        let p = price(a, "price")?;
        price_checked(a, p, on.t.g_bps, last_tick(a)?, tk.rows.last().map(|r| (r.a, "the statement's own price")))?;
        let c = vec![p; on.legs.len()];
        on.wrong_point(st.kind, &tk, &st.claimer, &st.outs, st.held, &c).ok_or("REFUSED: at this price the statement is the rule's: a dispute would be answered right and lose its bond")?
    };
    let script = script_in(a, &l.lib, "KpfTPoint", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let obj = OLive { daa: l.f.known_daa()?, ..live(&l, st) };
    let (b, q) = tb::two_point(&l.lib, &obj, &script, fk, point, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the point {point} is disputed: answered within {} DAA, or it lapses and both bonds go back", st.window);
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "two-dispute", &sg, net, &mut node, &l.lib, &[Made2::Obj(0, TwoObj::Pointed { on, q, said }, None), Made2::Script(1, "KpfTPoint")])
}

/// How a row of a trace on `x` is opened: the chain before it and the leg (`None`: a chain of none of its legs).
fn opening_two(x: &Two, g: &[u8; 32]) -> Option<([u8; 32], XLeg)> {
    let mut prev = [0u8; 32];
    for l in &x.legs {
        let next = blake2b(&[&prev[..], &leg_bytes(l)].concat());
        if next == *g {
            return Some((prev, *l));
        }
        prev = next;
    }
    (*g == [0; 32]).then(|| ([0; 32], x.legs[0]))
}

/// `two-answer`: anyone answers a point of the disputed statement `--stated`: the point disputed, or `--at N`, another
/// that is wrong. The end (0) by `KpfTStepEnd2` or `KpfTStepLiq2`, a row by `KpfTStepRow`, a price by
/// `KpfTStepPrice2` with the committee's price in the citation of `--note` (a price note's file; `--node`).
pub fn answer_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["stated", "at", "note", "script"])?;
    let mut node = connect(a)?;
    let (l, on, st, said, q) = stated_at(a.need("stated")?, &mut node, net)?;
    let q = q.ok_or("the statement is not disputed: `kpf two-dispute` first")?;
    let at = int_or(a, "at", q.point)?;
    let tk = ATake::read(&said).ok_or("the statement's words are not a take's or an end's")?;
    let obj = OLive { daa: l.f.known_daa()?, ..live(&l, q) };
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let p = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let (b, right, name, cited) = if at == 0 {
        let name = if st.kind == KIND_ACCOUNT_TAKE { "KpfTStepEnd2" } else { "KpfTStepLiq2" };
        let s = script_in(a, &l.lib, name, &mut node, net)?;
        let (b, r) = tb::two_answer_end(&l.lib, &obj, &on, &tk, &s, fk, p, None).map_err(e)?;
        (b, r, name, false)
    } else if at % 2 == 1 || (at as usize + 1) / 2 > tk.rows.len() {
        let i = ((at + 1) / 2) as usize;
        let g = tk.rows.get(i - 1).map(|r| r.g).unwrap_or([0; 32]);
        let (prev, leg) = opening_two(&on, &g).ok_or("the row carries a chain that is none of the account's: nobody opens it. The row after it (or the end, if it is the last) is the point that is wrong: answer that one (--at)")?;
        let s = script_in(a, &l.lib, "KpfTStepRow", &mut node, net)?;
        let (b, r) = tb::two_answer_row(&l.lib, &obj, &tk, at, &prev, &leg, &s, fk, p, None).map_err(e)?;
        (b, r, "KpfTStepRow", false)
    } else {
        if at != q.point {
            return Err("a price is answered only where it is the point disputed".into());
        }
        let n = node.as_mut().ok_or("a price is answered with the committee's: --note FILE (a price note of the leg's market at the statement's time) and --node URL")?;
        let (cited, commit) = crate::ncmds::cited_of(a.need("note")?, n)?;
        kpf_protocol::verify::set_chain_view(vec![(cited.witness.block, commit)]);
        let copy = crate::ncmds::copy_at(&l.lib, "KpfTCite", &mut node, net, &[])?;
        let s = script_in(a, &l.lib, "KpfTStepPrice2", &mut node, net)?;
        let (b, r) = tb::two_answer_price(&l.lib, &obj, &on, &tk, &s, (&copy, &cited), fk, p, None).map_err(e)?;
        (b, r, "KpfTStepPrice2", true)
    };
    let made = if right {
        println!("answered: the point {at} is RIGHT: the statement stands again, and the claimer has a quarter of the disputer's bond");
        TwoObj::Stated { on, st: st.again(), said }
    } else {
        println!("answered: the point {at} is WRONG: the account again (its stater's time written); the disputer's bond back, half of the claimer's, {} KAS, to the funder", fmt_kas((st.bond / 2) as i128));
        TwoObj::Account(on)
    };
    let sg = b.sign(&keys).map_err(e)?;
    let mut m = vec![Made2::Obj(0, made, None), Made2::Script(1, name)];
    if cited {
        m.push(Made2::Script(2, "KpfTCite"));
    }
    sent(a, "two-answer", &sg, net, &mut node, &l.lib, &m)
}

/// `two-settle`: anyone applies the statement `--stated` nobody disputed, once it stood a dispute period (or at once,
/// standing again after the last time to dispute it): a take's account goes on as stated, an end's payments are
/// made, and the bond goes back to the claimer.
pub fn settle_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["stated", "script"])?;
    let mut node = connect(a)?;
    let (l, on, st, said, q) = stated_at(a.need("stated")?, &mut node, net)?;
    if q.is_some() {
        return Err("the statement is disputed: it is answered (two-answer) or lapses (two-lapse)".into());
    }
    let tk = ATake::read(&said).ok_or("the statement's words are not a take's or an end's")?;
    let script = script_in(a, &l.lib, "KpfTChangeSettle", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let obj = OLive { daa: l.f.known_daa()?, ..live(&l, st) };
    let b = tb::two_settle(&l.lib, &obj, &script, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let mut made = vec![Made2::Script(1, "KpfTChangeSettle")];
    let first = st.outs.list()[0];
    if !first.key {
        match on.took(tk.side, tk.amount, &tk.rows).filter(|x| x.hash() == first.to) {
            Some(after) => {
                println!("applied as stated: the account goes on (A {} KAS, B {} KAS), {} KAS to the claimer; its bond of {} KAS back", fmt_kas(after.a_margin as i128), fmt_kas(after.b_margin as i128), fmt_kas(tk.amount as i128), fmt_kas(st.bond as i128));
                made.insert(0, Made2::Obj(0, TwoObj::Account(after), None));
            }
            None => println!("WARNING: the statement writes a state that is no take of this account the tool reads: applied as stated, and no file is written of it"),
        }
    } else {
        println!("applied as stated: the account ends; its bond of {} KAS back to the claimer", fmt_kas(st.bond as i128));
        for o in st.outs.list() {
            println!("  {} KAS to {}", fmt_kas(o.value as i128), if o.to == on.a_key { "A" } else if o.to == on.b_key { "B" } else { "another key" });
        }
    }
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "two-settle", &sg, net, &mut node, &l.lib, &made)
}

/// `two-late`: anyone ends the statement `--stated`, which landed outside the lateness of its time: the account
/// as it binds it (its stater's time written), half of the bond to the funder.
pub fn late_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["stated", "script"])?;
    let mut node = connect(a)?;
    let (l, on, st, _, q) = stated_at(a.need("stated")?, &mut node, net)?;
    if q.is_some() {
        return Err("the statement is disputed: it is answered (two-answer) or lapses (two-lapse)".into());
    }
    let script = script_in(a, &l.lib, "KpfTChangeLate", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let obj = OLive { daa: l.f.known_daa()?, ..live(&l, st) };
    let b = tb::two_late(&l.lib, &obj, &script, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("ended as late: the account again, its stater's time written; half of the bond, {} KAS, to the funder", fmt_kas((st.bond / 2) as i128));
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "two-late", &sg, net, &mut node, &l.lib, &[Made2::Obj(0, TwoObj::Account(on), None), Made2::Script(1, "KpfTChangeLate")])
}

/// `two-lapse` (`dismiss` false) and `two-dismiss`: a disputed point nobody answered within the dispute period
/// lapses, the account again (its stater's time written) and both bonds back; a dispute that landed after the last
/// time to dispute is dismissed, the statement standing again.
pub fn lapse_cmd(a: &Args, dismiss: bool) -> R<()> {
    let net = opts(a, &["stated", "script"])?;
    let mut node = connect(a)?;
    let (l, on, st, said, q) = stated_at(a.need("stated")?, &mut node, net)?;
    let q = q.ok_or("the statement is not disputed: it is applied (two-settle)")?;
    let script = script_in(a, &l.lib, "KpfTPoint", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let obj = OLive { daa: l.f.known_daa()?, ..live(&l, q) };
    let p = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let (b, made, title) = if dismiss {
        let b = tb::two_dismiss(&l.lib, &obj, &script, fk, p).map_err(e)?;
        println!("dismissed: the dispute landed after the last time to dispute; the statement stands again");
        (b, TwoObj::Stated { on, st: st.again(), said }, "two-dismiss")
    } else {
        let b = tb::two_lapse(&l.lib, &obj, &script, p).map_err(e)?;
        println!("lapsed: nobody answered; the account again, its stater's time written, and both bonds back (the committee's limit: docs/DESIGN-BILATERAL-STEP2.md 8)");
        (b, TwoObj::Account(on), "two-lapse")
    };
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, title, &sg, net, &mut node, &l.lib, &[Made2::Obj(0, made, None), Made2::Script(1, "KpfTPoint")])
}

/// `two-pass`: the side `--side` of `--account` is handed to `--to` (docs/DESIGN-BILATERAL-STEP2.md 3): the key alone
/// changes. The newcomer funds and pays the leaver `--price` KAS in the same transaction; the side's key and the
/// newcomer's sign, each the whole; the side that stays is not asked. Both keys here (`--key`), or the newcomer
/// first (`--partial FILE`, the newcomer the funder) and the leaver last, who lands it (`two-cosign --tx FILE`).
pub fn pass_cmd(a: &Args) -> R<()> {
    let net = opts_with(a, &["account", "side", "to", "price", "script"], true)?;
    let mut node = connect(a)?;
    let (l, x) = account_at(a, &mut node, net)?;
    let landed = l.f.known_daa()?;
    let side = side_of(a.need("side")?)?;
    let to = crate::keys::party(a.need("to")?, net)?;
    let paid = if a.has("price") { price(a, "price")? } else { 0 };
    let script = script_in(a, &l.lib, "KpfTPass2", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let acct = OLive { daa: landed, ..live(&l, x.clone()) };
    let r = rate(a)?;
    let (_, next) = tb::two_pass(&l.lib, &acct, &script, side, to, paid, Payer { funds: &fu, change_to: fk, rate: r }).map_err(e)?;
    let mk = |f: thb::Swap| -> R<kpf_protocol::oracle_build::OBuilt> {
        let y = Two { a_key: f(x.a_key), b_key: f(x.b_key), ..x.clone() };
        tb::two_pass(&l.lib, &OLive { s: y, ..acct.clone() }, &script, side, f(to), paid, Payer { funds: &thb::swap_funds(&fu, f), change_to: f(fk), rate: r }).map(|t| t.0).map_err(e)
    };
    let w = kpf_protocol::two::worth(x.legs[0].size, x.legs[0].entry, x.legs[0].scale).max(1);
    let (held_to, asked) = if side == SIDE_A { (x.b_cushion, x.a_cushion) } else { (x.a_cushion, x.b_cushion) };
    println!("side {} to {}: the newcomer is held to the cushion of {} KAS ({} basis points of the worth at the entry), and holds the stayer to {} KAS ({} basis points); the margin, the leg and the prices are as they were", side_word(side), p2pk_address(&to, net), fmt_kas(held_to as i128), held_to as i128 * 10_000 / w as i128, fmt_kas(asked as i128), asked as i128 * 10_000 / w as i128);
    println!("the newcomer pays the leaver {} KAS in the same transaction; the side's time is DAA {} after it (DAA {} before): its newcomer states, and hands it on again, from then (docs/DESIGN-BILATERAL-STEP2.md 13, T29-2)", fmt_kas(paid as i128), next.time_of(side).unwrap_or(0), x.time_of(side).unwrap_or(0));
    if x.legs.len() > 1 {
        println!("the side of all {} legs is handed on whole. {}", x.legs.len(), legs_limits(x.t.late_daa, x.dispute_daa));
    }
    let made = [Made2::Obj(0, TwoObj::Account(next.clone()), None), Made2::Script(1, "KpfTPass2")];
    let Some(path) = a.get("partial") else {
        let sg = mk(&|k| k)?.sign(&keys).map_err(e)?;
        return sent(a, "two-pass", &sg, net, &mut node, &l.lib, &made);
    };
    if a.has("submit") {
        return Err("--partial writes a transaction for the leaver to sign last: it is not submitted here (drop --submit)".into());
    }
    let (part, size) = thb::sign_apart(&|f| mk(f).map_err(kpf_protocol::Error::Invalid), &keys).map_err(e)?;
    println!("== two-pass (partly signed)");
    println!("txid {}  bytes {size} when whole", part.tx.id());
    for (i, k) in part.open.iter().map(|(i, k)| (*i, *k)).chain(part.open_sigs.iter().map(|(i, _, k)| (*i, *k))) {
        println!("  in {i}: waits for the signature of {}", p2pk_address(&k, net));
    }
    let v = serde_json::json!({
        "format": TWO_PARTIAL,
        "title": "two-pass",
        "network": net.name(),
        "library": to_hex(&l.lib),
        "partial": serde_json::to_value(&part).map_err(e)?,
        "states": [to_hex(&TwoObj::Account(x.clone()).encode()), to_hex(&TwoObj::Account(next).encode())],
    });
    write_json(Path::new(path), &v)?;
    println!("written: {path}");
    println!("the leaver signs last and lands it: `kpf two-cosign --tx {path} --lib GENESIS-tx.json --key LEAVER --price {} --node URL --submit`. To take the newcomer's signature back, spend its coin before that", fmt_kas(paid as i128));
    Ok(())
}

/// `two-cosign`: whoever must still sign a partly signed transaction of two (`two-pass --partial`) reads what it does,
/// signs, and with `--submit` lands it. Every input and output is a plain coin, a script of the library of 85, or an
/// object of two whose state the file gives; anything else is refused. The inputs are looked up at the node.
pub fn cosign_cmd(a: &Args) -> R<()> {
    a.only(&["tx", "key", "node", "network", "submit", "out-dir", "no-save", "lib", "lib-unchecked", "inputs-unchecked", "out", "daa", "price"])?;
    let net = opts_with(&a.with_only(&["network", "submit", "node"]), &[], false)?;
    let mut node = connect(a)?;
    let path = a.need("tx")?;
    let v = read_json(path)?;
    if v["format"].as_str() != Some(TWO_PARTIAL) {
        return Err(format!("{path} is not a partly signed transaction of two ({TWO_PARTIAL})"));
    }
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
    let pool: Vec<TwoObj> = v["states"].as_array().map(|l| l.iter().map(|x| from_hex(x.as_str().unwrap_or("")).map_err(e).and_then(|b| TwoObj::decode(&b).map_err(|x| format!("{path}: {x}")))).collect::<R<Vec<TwoObj>>>()).unwrap_or(Ok(vec![]))?;
    let script_at = |spk: &kaspa_consensus_core::tx::ScriptPublicKey| tb::two_lib_names().into_iter().find(|n| tb::two_script_spk(n).ok().as_ref() == Some(spk));
    let object_at = |spk: &kaspa_consensus_core::tx::ScriptPublicKey| pool.iter().find(|o| hash_spk(&lib, &o.hash()) == *spk);
    println!("== two-cosign (the writer calls it {:?}; what follows is read from the transaction)", v["title"].as_str().unwrap_or(""));
    if part.tx.inputs.len() != part.entries.len() {
        return Err("REFUSED: the file's inputs and their UTXO entries do not match".into());
    }
    let mut ids = vec![];
    let (mut spent, mut written): (Vec<TwoObj>, Vec<TwoObj>) = (vec![], vec![]);
    for (i, en) in part.entries.iter().enumerate() {
        let spk = &en.script_public_key;
        let (open, waits) = (part.open.iter().any(|(j, _)| *j == i), part.open_sigs.iter().any(|(j, _, _)| *j == i));
        if let Some(k) = kpf_protocol::tx::p2pk_key(spk) {
            if en.covenant_id.is_some() || waits {
                return Err(format!("REFUSED: input {i} is a plain coin the file puts under a covenant id, or lists among the signatures a script waits for. Nothing was signed"));
            }
            println!("  in  {i}: {} KAS of {}{}", fmt_kas(en.amount as i128), p2pk_address(&k, net), if open && keys.has(&k) { "   YOU SIGN THIS" } else { "" });
            continue;
        }
        if open {
            return Err(format!("REFUSED: input {i} is left to a key and is not a plain coin of it. Nothing was signed"));
        }
        if let Some(name) = script_at(spk) {
            if en.covenant_id.map(|c| c.as_bytes()) != Some(lib) {
                return Err(format!("REFUSED: input {i} has the script {name} and is not under the library's id. Nothing was signed"));
            }
            println!("  in  {i}: the script {name} of the library");
            for (_, _, k) in part.open_sigs.iter().filter(|(j, _, _)| *j == i) {
                println!("         it waits for the signature of {}{}", p2pk_address(k, net), if keys.has(k) { "   YOU SIGN THIS" } else { "" });
            }
            continue;
        }
        let Some(o) = object_at(spk) else {
            return Err(format!("REFUSED: input {i} is neither a plain coin, a script of the library, nor an object of two whose state the file gives. Nothing was signed"));
        };
        let Some(id) = en.covenant_id.filter(|_| !waits) else { return Err(format!("REFUSED: input {i} is an {} under no covenant id. Nothing was signed", o.kind())) };
        ids.push(id);
        spent.push(o.clone());
        println!("  in  {i}: {} KAS in an {}: {o:?}", fmt_kas(en.amount as i128), o.kind());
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
                    return Err(format!("REFUSED: input {i} ({}:{}) is not at the node with the script the file gives it. Nothing was signed", op.transaction_id, op.index));
                };
                if u.amount != en.amount || u.covenant_id != en.covenant_id {
                    return Err(format!("REFUSED: input {i} is not at the node what the file says it is. Nothing was signed"));
                }
            }
            println!("at the node: every input is there as the file says");
        }
        None if a.has("inputs-unchecked") => println!("WARNING: the inputs were NOT looked up (--inputs-unchecked)"),
        None => return Err("REFUSED: the inputs must be looked up at the node (--node URL): a signature holds for the outpoints, whatever they hold. Or --inputs-unchecked. Nothing was signed".into()),
    }
    let mut made = vec![];
    for (i, o) in part.tx.outputs.iter().enumerate() {
        let spk = &o.script_public_key;
        if let Some(k) = kpf_protocol::tx::p2pk_key(spk) {
            if o.covenant.is_some() {
                return Err(format!("REFUSED: output {i} is a plain output under a covenant id. Nothing was signed"));
            }
            println!("  out {i}: {} KAS to {}{}", fmt_kas(o.value as i128), p2pk_address(&k, net), if keys.has(&k) { "   (you)" } else { "" });
            continue;
        }
        if let Some(name) = script_at(spk) {
            if part.bound(i).map(|c| c.as_bytes()) != Some(lib) {
                return Err(format!("REFUSED: output {i} has the script {name} and does not go on under the library's id. Nothing was signed"));
            }
            println!("  out {i}: the script {name} goes on");
            made.push(Made2::Script(i, name));
            continue;
        }
        let Some(obj) = object_at(spk) else {
            return Err(format!("REFUSED: output {i} is neither a plain output, a script of the library, nor an object whose state the file gives. Nothing was signed"));
        };
        if !part.bound(i).is_some_and(|c| ids.contains(&c)) {
            return Err(format!("REFUSED: output {i} is an {} not under the id of an object spent. Nothing was signed", obj.kind()));
        }
        println!("  out {i}: {} KAS in an {}: {obj:?}", fmt_kas(o.value as i128), obj.kind());
        made.push(Made2::Obj(i, obj.clone(), None));
        written.push(obj.clone());
    }
    if !(part.open.iter().any(|(_, k)| keys.has(k)) || part.open_sigs.iter().any(|(_, _, k)| keys.has(k))) {
        return Err("nothing in this transaction waits for a key given with --key: nothing was signed".into());
    }
    // Review T29-5: the one that leaves a side, signing here, is held to the price agreed (`--price`): what the
    // transaction pays its key less what it spends of it.
    let leavers: Vec<[u8; 32]> = spent
        .iter()
        .filter_map(|o| if let TwoObj::Account(x) = o { Some(x) } else { None })
        .flat_map(|x| written.iter().filter_map(move |o| if let TwoObj::Account(y) = o { Some((x, y)) } else { None }))
        .flat_map(|(x, y)| [(x.a_key != y.a_key && x.b_key == y.b_key).then_some(x.a_key), (x.b_key != y.b_key && x.a_key == y.a_key).then_some(x.b_key)])
        .flatten()
        .filter(|k| keys.has(k))
        .collect();
    match (leavers.first(), a.has("price")) {
        (Some(k), true) => {
            let want = price(a, "price")?;
            let to_it: i128 = part.tx.outputs.iter().filter(|o| kpf_protocol::tx::p2pk_key(&o.script_public_key) == Some(*k)).map(|o| o.value as i128).sum();
            let of_it: i128 = part.entries.iter().filter(|en| kpf_protocol::tx::p2pk_key(&en.script_public_key) == Some(*k)).map(|en| en.amount as i128).sum();
            if to_it - of_it < want as i128 {
                return Err(format!("REFUSED: you leave a side here ({}) and are paid {} KAS net, less than the price agreed (--price {} KAS). Nothing was signed", p2pk_address(k, net), fmt_kas(to_it - of_it), fmt_kas(want as i128)));
            }
            println!("you leave a side ({}) and are paid {} KAS net: the price agreed is {} KAS", p2pk_address(k, net), fmt_kas(to_it - of_it), fmt_kas(want as i128));
        }
        (Some(k), false) => return Err(format!("REFUSED: you leave a side here ({}): say the price agreed (--price KAS; 0 for nothing), and the transaction is held to it. Nothing was signed", p2pk_address(k, net))),
        (None, true) => return Err("--price is the price agreed for a side you leave, and no side of a key given is handed on here. Nothing was signed".into()),
        (None, false) => {}
    }
    let more = part.sign_more(&keys).map_err(e)?;
    if !more.open.is_empty() || !more.open_sigs.is_empty() {
        let out = a.get("out").ok_or("signatures are still missing: give --out FILE for the file to pass on")?;
        let mut w = v.clone();
        w["partial"] = serde_json::to_value(&more).map_err(e)?;
        write_json(Path::new(out), &w)?;
        println!("signed, and still to be signed: written to {out}");
        return Ok(());
    }
    let sg = more.finished().map_err(e)?;
    sent(a, "two-cosign", &sg, net, &mut node, &lib, &made)
}

/// `two-watch`: one pass over one account or one statement (docs/DESIGN-BILATERAL-STEP2.md 6.3): what stands on it,
/// judged at `--price` (or the feed's tick), and what the funder's tool sends of it (`--do dispute,answer,settle`):
/// a statement wrong at the price is disputed at its first wrong point; a point of the funder's own statement that
/// is disputed and right is answered (the end or a row; a price asks `two-answer --note`); a statement nobody
/// disputed is applied once it stood its dispute period. The present is `--daa NOW` or the node's.
pub fn watch_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["account", "stated", "price", "t0", "do", "script", "force", "dir", "keys", "gather-script", "net-script", "take-surplus", "take-script"])?;
    let mut node = connect(a)?;
    if a.has("dir") {
        return watch_dir(a, net, &mut node);
    }
    let wants: Vec<&str> = a.get("do").map(|s| s.split(',').map(str::trim).collect()).unwrap_or_default();
    if let Some(bad) = wants.iter().find(|w| !["dispute", "answer", "settle"].contains(w)) {
        return Err(format!("--do takes dispute, answer and settle, not `{bad}`"));
    }
    // Review T29-4: a dispute is sent at the feed's tick alone, never at a price typed by hand.
    if wants.contains(&"dispute") && !a.has("tick-log") {
        return Err("REFUSED: --do dispute disputes at the feed's last tick alone: give --tick-log FILE. A dispute at a price typed wrong is answered right against you and loses its bond. Nothing is sent".into());
    }
    let now = now(a, &mut node)? as i64;
    let me = crate::cmds::funder_and_keys(a, false)?.map(|f| f.key).unwrap_or([0; 32]);
    let p = price_of(a)?;
    if let Some(path) = a.get("account") {
        let l = load(path, &mut node, net)?;
        let TwoObj::Account(x) = l.obj else { return Err(format!("--account is an {}, not an account of two", l.obj.kind())) };
        // (An account's watch sends nothing: a typed price is held to the tick where there is one.)
        if a.has("tick-log") {
            price_checked(a, p, x.t.g_bps, last_tick(a)?, None)?;
        }
        let c = vec![p; x.legs.len()];
        println!("an account of two at {} KAS (DAA {now}): A's margin {} KAS, B's {} KAS", fmt_kas(p as i128), fmt_kas(x.a_margin as i128), fmt_kas(x.b_margin as i128));
        for side in [SIDE_A, SIDE_B] {
            let t = x.time_of(side).unwrap_or(0);
            let free = if now >= t { "free to state".to_string() } else { format!("states nothing before DAA {t}") };
            let max = x.take_max(side, &c);
            let liq = x.liq(side, &c, now, l.f.amount as i64).is_ok();
            let leave = x.leave(side, &c, now, l.f.amount as i64).is_ok();
            println!("  side {}: {free}; takes up to {} KAS; closes alone: {}; stepped by the other side: {}", side_word(side), fmt_kas(max as i128), if leave { "yes" } else { "no" }, if liq { "YES (two-liq)" } else { "no" });
        }
        if !wants.is_empty() {
            println!("nothing stands on the account: there is nothing to dispute, answer or apply");
        }
        return Ok(());
    }
    let path = a.need("stated").map_err(|_| "give --account FILE or --stated FILE".to_string())?;
    let (l, on, st, said, q) = stated_at(path, &mut node, net)?;
    let tk = ATake::read(&said).ok_or("the statement's words are not a take's or an end's")?;
    price_checked(a, p, on.t.g_bps, last_tick(a)?, tk.rows.last().map(|r| (r.a, "the statement's own price")))?;
    let landed = l.f.known_daa()?;
    show_stated(&on, &st, &tk, if q.is_none() { Some(landed) } else { None });
    let c = vec![p; on.legs.len()];
    let wrong = on.wrong_point(st.kind, &tk, &st.claimer, &st.outs, st.held, &c);
    let mut next = a.clone();
    next.unset("do");
    next.unset("price");
    next.unset("t0");
    next.unset("tick-log");
    next.unset("daa");
    next.unset("account");
    next.unset("force");
    match q {
        None if !st.in_time(landed) => println!("it landed outside the lateness of its time: anyone ends it as late (two-late), for half its bond"),
        None => match wrong {
            Some(pt) if st.claimer != me => {
                println!("WRONG at {} KAS: its point {pt} (0 the end, 2i - 1 a row, 2i a price)", fmt_kas(p as i128));
                if (landed as i64) >= st.last_dispute() || now > st.last_dispute() {
                    println!("but the last time to dispute it is past (DAA {}): a dispute is dismissed", st.last_dispute());
                } else if wants.contains(&"dispute") {
                    next.set("point", &pt.to_string());
                    return dispute_cmd(&next);
                } else {
                    println!("dispute it: kpf two-dispute --stated {path} --point {pt}");
                }
            }
            Some(pt) => println!("your own statement is wrong at this price at its point {pt}: a dispute of it would be answered against you"),
            None if now >= landed as i64 + st.window || (landed as i64) >= st.last_dispute() => {
                println!("the rule's at this price, and it stood its dispute period: anyone applies it");
                if wants.contains(&"settle") {
                    return settle_cmd(&next);
                }
                println!("apply it: kpf two-settle --stated {path}");
            }
            None => println!("the rule's at this price; applied by anyone from DAA {}", landed as i64 + st.window),
        },
        Some(q) => {
            println!("disputed at its point {} by {}", q.point, if q.disputer == me { "you" } else { "another key" });
            let answerable = |pt: i64| pt == 0 || pt % 2 == 1 || (pt as usize + 1) / 2 > tk.rows.len();
            if now >= landed as i64 + st.window {
                println!("nobody answered within the dispute period: it lapses (kpf two-lapse --stated {path}), the account again, both bonds back");
                return Ok(());
            }
            match wrong {
                None if answerable(q.point) => {
                    println!("the statement is the rule's at this price: its point {} is answered RIGHT, and the disputer's bond is lost", q.point);
                    if wants.contains(&"answer") {
                        return answer_cmd(&next);
                    }
                    println!("answer it: kpf two-answer --stated {path}");
                }
                None => println!("its price is answered with the committee's: kpf two-answer --stated {path} --note NOTE.json --node URL"),
                Some(w) if answerable(w) => {
                    println!("WRONG at its point {w}: anyone answers it so, the account again");
                    if wants.contains(&"answer") {
                        next.set("at", &w.to_string());
                        return answer_cmd(&next);
                    }
                    println!("answer it: kpf two-answer --stated {path} --at {w}");
                }
                Some(w) => println!("WRONG at its price, point {w}: answered with the committee's price note (kpf two-answer --stated {path} --note NOTE.json --node URL)"),
            }
        }
    }
    Ok(())
}

// ================================================================ several legs (docs/DESIGN-STEP2-LEGS.md 5.3; its last section holds)
//
// `two-gather` (two accounts of the same two keys made one), `two-net` (two legs of one market set off or merged),
// each by nobody's signature where every side's time is nothing or even, and with `--both` by both keys' for any
// times (partly signed with `--partial`, landed by `two-cosign`); `two-watch --dir DIR --do gather,net`, one pass that
// gathers and nets the funder's accounts with each counterparty by itself.

/// What a user has after this step, to the letter (docs/DESIGN-STEP2-LEGS.md, the review's paragraph and T32's
/// corrections): every message that tells a user what it is about to sign or send of an order, a gather, a net, a take
/// or a hand-over of several legs says it, its times computed from the account's terms (the lateness `late` and the
/// dispute period `dispute`, in DAA; seconds at 10 blocks a second).
pub fn legs_limits(late: i64, dispute: i64) -> String {
    let grid = kpf_protocol::thin::GRID;
    let life = 2 * (2 * dispute + late) + 1;
    let kept = (life + grid - 1) / grid * grid;
    let respend = 2 * late;
    format!("WHAT YOU HAVE (docs/DESIGN-STEP2-LEGS.md): your fills with one counterparty in one market become one account of one leg by the tool's loop, with one margin a side; in different markets only where both orders were marked, and then one margin behind all of them. An account a side has stated on (a gain taken is a statement) is gathered and netted by the OTHER side's key alone, or by both: after a take of your counterparty's your tool gathers with your key alone once its time has passed, {life} DAA after the time its take is of (until then it may step a position of yours in another account), and nets with your key alone. After a statement of your own (a take among them) you neither take again nor step for {kept} DAA (about {} s). An account that no gather, net or addition has touched joins another at once (a hedge is one account with what it hedges with the first coin after it lands); after that anyone respends it by a gather or a net once in two latenesses, {respend} DAA (about {} s): a statement or a hand-over of yours lands within that, or is signed again. After a set-off that makes your position smaller, take your surplus at once (--take-surplus): until it is out a loser's false close stakes as little as the least bond against the whole pot. But a take is a statement of yours: after it this account is gathered again by the other side's key or by both alone, so a later hedge of it stays a second account that can be stepped by itself; where you mean to hedge this position later, close it alone and open anew in place of the take (review T32-8). One leg a market is reached but where a set-off would take a side's margin below nothing (that side can be stepped) or a merge would pass a leg's bound. No market's position leaves a gathered account alone. A lie nobody disputes takes all that the two hold under that key in that account.", kept / 10, respend / 10)
}

/// Who signs a gather or a net from the command line: both keys (`--both`), one side's alone (`--alone`: the side
/// of `x` whose key is given, the funder's or a `--key`, that `refusal` takes, its own time nothing or even), or
/// nobody.
fn by_of(a: &Args, x: &Two, keys: &kpf_protocol::tx::KeySet, refusal: &dyn Fn(By) -> Option<String>) -> R<By> {
    if a.has("both") && a.has("alone") {
        return Err("--alone or --both: one of them".into());
    }
    if a.has("both") {
        return Ok(By::Both);
    }
    if !a.has("alone") {
        return Ok(By::Nobody);
    }
    let mut why = "--alone signs with a side's key, and neither A's nor B's is given (the funder, or --key)".to_string();
    for (k, by) in [(x.a_key, By::A), (x.b_key, By::B)] {
        if keys.has(&k) {
            match refusal(by) {
                None => return Ok(by),
                Some(w) => why = w,
            }
        }
    }
    Err(format!("REFUSED: {why}. Nothing is sent"))
}

/// What a gather or a net by one side alone says before it is signed (review T32-2).
fn alone_note(by: By) {
    if by == By::A || by == By::B {
        println!("NOTE: {}: the other side stated on an account here (its time is odd). You gather or net it by your own will: whatever a statement of its that nobody disputed wrote is in it", by.word());
    }
}

/// Of a marked order (the review's L6): an account of two markets is stated at one grid time for every leg, each price
/// answered by its own committee.
pub const MARKED_NOTE: &str = "NOTE: a statement on an account of several markets is of one grid time for every leg, each price answered by its own market's committee: where one committee does not sign that time, a dispute of its price lapses, and the weakest committee holds steps on every leg (docs/DESIGN-STEP2-LEGS.md, L6)";

/// The two accounts `--account` names twice, in their order.
fn two_accounts(a: &Args, node: &mut N, net: Network) -> R<[(Loaded, Two); 2]> {
    let paths = a.all("account");
    let [p1, p2] = paths.as_slice() else { return Err("give --account FILE twice: the first account and the second".into()) };
    let mut out = vec![];
    for p in [p1, p2] {
        let l = load(p, node, net)?;
        let TwoObj::Account(x) = l.obj.clone() else { return Err(format!("{p} is an {}, not an account of two", l.obj.kind())) };
        out.push((l, x));
    }
    let [x1, x2]: [(Loaded, Two); 2] = out.try_into().map_err(|_| "two accounts".to_string())?;
    if x1.0.lib != x2.0.lib {
        return Err("the two accounts are of two libraries".into());
    }
    Ok([x1, x2])
}

fn legs_line(x: &Two) -> String {
    x.legs.iter().map(|l| format!("{} {} at {} KAS", if l.dir == LONG { "A long" } else { "A short" }, fmt_kas(l.size as i128 * 100_000_000 / l.scale.max(1) as i128), fmt_kas(l.entry as i128))).collect::<Vec<_>>().join("; ")
}

/// A transaction of two, sent as it is (both keys here, or nobody's), or written partly signed for the other key
/// (`--partial FILE`: `two-cosign` lands it), as `two-pass` does.
#[allow(clippy::too_many_arguments)]
fn sent_or_partial(a: &Args, title: &str, mk: &dyn Fn(thb::Swap) -> R<kpf_protocol::oracle_build::OBuilt>, keys: &kpf_protocol::tx::KeySet, net: Network, node: &mut N, lib: &[u8; 32], made: &[Made2], states: &[TwoObj]) -> R<()> {
    let Some(path) = a.get("partial") else {
        let sg = mk(&|k| k)?.sign(keys).map_err(e)?;
        return sent(a, title, &sg, net, node, lib, made);
    };
    if a.has("submit") {
        return Err("--partial writes a transaction for the other key to sign last: it is not submitted here (drop --submit)".into());
    }
    let (part, size) = thb::sign_apart(&|f| mk(f).map_err(kpf_protocol::Error::Invalid), keys).map_err(e)?;
    println!("== {title} (partly signed)");
    println!("txid {}  bytes {size} when whole", part.tx.id());
    for (i, k) in part.open.iter().map(|(i, k)| (*i, *k)).chain(part.open_sigs.iter().map(|(i, _, k)| (*i, *k))) {
        println!("  in {i}: waits for the signature of {}", p2pk_address(&k, net));
    }
    let v = serde_json::json!({
        "format": TWO_PARTIAL,
        "title": title,
        "network": net.name(),
        "library": to_hex(lib),
        "partial": serde_json::to_value(&part).map_err(e)?,
        "states": states.iter().map(|o| to_hex(&o.encode())).collect::<Vec<_>>(),
    });
    write_json(Path::new(path), &v)?;
    println!("written: {path}");
    println!("the other key signs last and lands it: `kpf two-cosign --tx {path} --lib GENESIS-tx.json --key KEY --node URL --submit`");
    Ok(())
}

/// `two-gather`: the two accounts `--account FILE --account FILE` (of the same two keys and terms) made one at the
/// first's slot (`KpfTGather2`): by nobody's signature where every side's time is nothing or even, by one side's key
/// alone with `--alone` where that side's own time is nothing or even in both (review T32-2), by both keys' with
/// `--both` for any times. Unless both sign, the coin shown landed two latenesses after each account (T32-3). The
/// funder pays the fees and the copy's 0.002 KAS.
pub fn gather_cmd(a: &Args) -> R<()> {
    let net = opts_with(a, &["account", "both", "alone", "script"], true)?;
    let mut node = connect(a)?;
    let [(l1, x1), (l2, x2)] = two_accounts(a, &mut node, net)?;
    let (d1, d2) = (l1.f.known_daa()?, l2.f.known_daa()?);
    let (s1, s2) = (OLive { daa: d1, ..live(&l1, x1.clone()) }, OLive { daa: d2, ..live(&l2, x2.clone()) });
    fn shown(x: &OLive<Two>) -> kpf_protocol::two::Shown<'_> {
        kpf_protocol::two::Shown { x: &x.s, held: x.value as i64, landed: x.daa as i64 }
    }
    let refusal = |by: By| kpf_protocol::two::gather_refusal(&shown(&s1), &shown(&s2), i64::MAX, by);
    if !a.has("alone") {
        if let Some(why) = refusal(if a.has("both") { By::Both } else { By::Nobody }) {
            let hint = if !a.has("both") && why.contains("odd") { " (--alone signs with your key where your own time is nothing or even in both; --both with both keys)" } else { "" };
            return Err(format!("REFUSED: {why}{hint}. Nothing is sent"));
        }
    }
    let script = script_in(a, &l1.lib, "KpfTGather2", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let by = by_of(a, &x1, &keys, &|by| refusal(by).map(String::from))?;
    if by == By::Both && !a.has("partial") && !(keys.has(&x1.a_key) && keys.has(&x1.b_key)) {
        return Err("REFUSED: --both asks A's and B's keys (--key twice, or the funder and --key); or --partial FILE for the other to sign last".into());
    }
    let r = rate(a)?;
    let lib = l1.lib;
    let (_, one) = tb::two_gather(&lib, &s1, &s2, &script, by, Payer { funds: &fu, change_to: fk, rate: r }).map_err(e)?;
    let mk = |f: thb::Swap| -> R<kpf_protocol::oracle_build::OBuilt> {
        let sw = |x: &OLive<Two>| OLive { s: Two { a_key: f(x.s.a_key), b_key: f(x.s.b_key), ..x.s.clone() }, ..x.clone() };
        tb::two_gather(&lib, &sw(&s1), &sw(&s2), &script, by, Payer { funds: &thb::swap_funds(&fu, f), change_to: f(fk), rate: r }).map(|t| t.0).map_err(e)
    };
    println!("one account of two of {} legs ({}): {}", one.legs_n(), if one.marked() { "marked: of any markets" } else { "of one market" }, legs_line(&one));
    println!("A's margin {} KAS, B's {} KAS; the cushions {} (B keeps) and {} (A keeps); nothing promised; nothing at will before DAA {}; {}", fmt_kas(one.a_margin as i128), fmt_kas(one.b_margin as i128), fmt_kas(one.a_cushion as i128), fmt_kas(one.b_cushion as i128), one.at_will, by.word());
    if by != By::Both {
        println!("unless both sign, nothing gathers or nets it before two latenesses ({} DAA) after it lands", 2 * one.t.late_daa);
    }
    alone_note(by);
    println!("{}", legs_limits(one.t.late_daa, one.dispute_daa));
    if one.marked() && one.legs.iter().any(|l| l.market != one.legs[0].market) {
        println!("{MARKED_NOTE}");
    }
    let made = [Made2::Obj(0, TwoObj::Account(one.clone()), None), Made2::Script(2, "KpfTGather2")];
    sent_or_partial(a, "two-gather", &mk, &keys, net, &mut node, &lib, &made, &[TwoObj::Account(x1), TwoObj::Account(x2), TwoObj::Account(one)])
}

/// `two-net`: two legs of one market of `--account` (`--legs I,J`, from 0, or the tool's pair: opposite ways first)
/// set off or merged (`KpfTNet2`), signed as `two-gather` is (nobody, `--alone`, `--both`). After a set-off the tool
/// offers each side's surplus (`--price KAS` or `--tick-log FILE`: what it may take out at that price), and with
/// `--take-surplus` takes the funder's side's out in the same pass (review T32-5: until it is out, a loser's false
/// close stakes as little as the least bond against the whole pot).
pub fn net_cmd(a: &Args) -> R<()> {
    let net = opts_with(a, &["account", "legs", "both", "alone", "price", "script", "take-surplus", "take-script", "t0", "force"], true)?;
    if a.has("take-surplus") && a.has("partial") {
        return Err("--take-surplus takes the surplus after a net sent here, not after one written partly signed".into());
    }
    let mut node = connect(a)?;
    let (l, x) = account_at(a, &mut node, net)?;
    let landed = l.f.known_daa()?;
    let (ia, ib) = match a.get("legs") {
        Some(s) => {
            let v: Vec<usize> = s.split(',').map(|t| t.trim().parse::<usize>().map_err(|_| format!("--legs I,J: `{s}`"))).collect::<R<Vec<_>>>()?;
            let [i, j] = v.as_slice() else { return Err("--legs I,J names two legs".into()) };
            (*i.min(j), *i.max(j))
        }
        None => x.net_pair().ok_or("REFUSED: the account has no two legs of one market to set off or merge. Nothing is sent")?,
    };
    let ep = x.net_entry(ia, ib).ok_or("REFUSED: the two legs have no merged entry within their limit. Nothing is sent")?;
    if !a.has("alone") && !a.has("both") && !x.never_stated() {
        return Err("REFUSED: a side of this account has stated (its time is odd): it is netted by the other side's key alone (--alone: your key, where your own time is nothing or even) or by both keys (--both). Nothing is sent".into());
    }
    let script = script_in(a, &l.lib, "KpfTNet2", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let held = l.f.amount as i64;
    let by = by_of(a, &x, &keys, &|by| x.net(held, ia, ib, ep, landed as i64, i64::MAX, by).err().map(|m| m.to_string()))?;
    if by == By::Both && !a.has("partial") && !(keys.has(&x.a_key) && keys.has(&x.b_key)) {
        return Err("REFUSED: --both asks A's and B's keys (--key twice, or the funder and --key); or --partial FILE for the other to sign last".into());
    }
    let (la, lb) = (x.legs[ia], x.legs[ib]);
    // The take's time and price, held as `two-take` holds them, before anything is sent.
    let take_at = if a.has("take-surplus") && la.dir != lb.dir {
        let (t0, p) = tick_of(a, &mut node, x.t.late_daa)?;
        let feed = if !a.has("tick-log") {
            None
        } else if a.has("t0") {
            Some(crate::acmds::tick_pick(a)?.1)
        } else {
            Some(crate::acmds::grid_tick_pick(a, &mut node, x.t.late_daa)?.1)
        };
        price_checked(a, p, x.t.g_bps, feed, None)?;
        Some((t0, p))
    } else {
        None
    };
    let acct = OLive { daa: landed, ..live(&l, x.clone()) };
    let r = rate(a)?;
    let lib = l.lib;
    let (_, result) = tb::two_net(&lib, &acct, &script, ia, ib, ep, by, Payer { funds: &fu, change_to: fk, rate: r }).map_err(e)?;
    let mk = |f: thb::Swap| -> R<kpf_protocol::oracle_build::OBuilt> {
        let y = OLive { s: Two { a_key: f(x.a_key), b_key: f(x.b_key), ..x.clone() }, ..acct.clone() };
        tb::two_net(&lib, &y, &script, ia, ib, ep, by, Payer { funds: &thb::swap_funds(&fu, f), change_to: f(fk), rate: r }).map(|t| t.0).map_err(e)
    };
    println!("the legs {ia} and {ib}: {} ({}); {}", legs_line(&Two { legs: vec![la, lb], ..x.clone() }), if la.dir == lb.dir { format!("one way: merged at {} KAS", fmt_kas(ep as i128)) } else { "opposite ways: set off".into() }, by.word());
    alone_note(by);
    println!("{}", legs_limits(x.t.late_daa, x.dispute_daa));
    let mut made = vec![Made2::Script(1, "KpfTNet2")];
    let mut states = vec![TwoObj::Account(x.clone())];
    let mut take: Option<(Two, i64, i64, Vec<i64>)> = None;
    match &result {
        kpf_protocol::two::TwoNet::Goes(y) => {
            println!("the account goes on with {} legs: {}; A's margin {} KAS, B's {} KAS; the cushions {} and {} KAS (were {} and {}); the prices promised {} and {}", y.legs_n(), legs_line(y), fmt_kas(y.a_margin as i128), fmt_kas(y.b_margin as i128), fmt_kas(y.a_cushion as i128), fmt_kas(y.b_cushion as i128), fmt_kas(x.a_cushion as i128), fmt_kas(x.b_cushion as i128), fmt_kas(y.a_price as i128), fmt_kas(y.b_price as i128));
            if y.legs.len() == 1 && (y.a_price, y.b_price) == (0, kpf_protocol::cross::MARGIN_MAX) {
                println!("NOTE: nothing is promised of the leg left: a price promised of it would pass 64 bits (review T32-4), and going out of the middle refuses such an account");
            }
            made.insert(0, Made2::Obj(0, TwoObj::Account(y.clone()), None));
            states.push(TwoObj::Account(y.clone()));
            if la.dir != lb.dir {
                println!("NOTE: the set-off scaled both cushions down (R7): until a winner's surplus is out, a false close stakes as little as {} KAS (by A) or {} KAS (by B) against the whole pot of {} KAS (review T32-5). The tool offers each side's surplus{}", fmt_kas(y.bond_of(SIDE_A) as i128), fmt_kas(y.bond_of(SIDE_B) as i128), fmt_kas(y.pot() as i128), if a.has("take-surplus") { ", and takes the funder's side's in this pass" } else { "; --take-surplus takes the funder's side's in this pass" });
                if a.has("price") || a.has("tick-log") {
                    let p = match take_at {
                        Some((_, p)) => p,
                        None => price_of(a)?,
                    };
                    let prices = market_prices(a, y, p)?;
                    for side in [SIDE_A, SIDE_B] {
                        let max = y.take_max(side, &prices);
                        if max >= kpf_protocol::two::PAY_MIN {
                            let mine = y.key_of(side) == Some(fk);
                            println!("  side {} may take out {} KAS at {} KAS{}: kpf two-take --account <the account's file> --side {} --amount {} --tick-log FILE", side_word(side), fmt_kas(max as i128), fmt_kas(p as i128), if mine { " (the funder's side)" } else { "" }, if side == SIDE_A { "a" } else { "b" }, fmt_kas(max as i128));
                            if mine && take_at.is_some() {
                                take = Some((y.clone(), side, max, prices.clone()));
                            }
                        }
                    }
                    if take_at.is_some() && take.is_none() {
                        println!("  --take-surplus: the funder's side has no surplus of 0.1 KAS or more at this price, or the funder is neither side: nothing is taken");
                    }
                } else {
                    println!("  (give --price KAS or --tick-log FILE to see what each side may take out)");
                }
            }
        }
        kpf_protocol::two::TwoNet::Ends { pay_a, pay_b } => println!("the two legs were all the account had and cancel whole: the account ends; A is paid {} KAS, B {} KAS", fmt_kas(*pay_a as i128), fmt_kas(*pay_b as i128)),
    }
    let (Some((y, side, amount, prices)), Some((t0, _))) = (take, take_at) else {
        return sent_or_partial(a, "two-net", &mk, &keys, net, &mut node, &lib, &made, &states);
    };
    let sg = mk(&|k| k)?.sign(&keys).map_err(e)?;
    sent(a, "two-net", &sg, net, &mut node, &lib, &made)?;
    take_surplus(a, net, &mut node, &lib, &keys, fk, &sg, &y, side, amount, &prices, t0)
}

/// Review T32-5: the funder's side's surplus taken out of the account a set-off left (`y`, output 0 of the net `sg`)
/// in the same pass: a take (`KpfTChange2`, its copy `--take-script` or found at the node) of `amount` at the prices
/// `prices` of `t0`, funded by the net's change to the funder. Until it is out a loser's false close stakes as little
/// as the least bond against the whole pot. A take the side's own time or the model refuses is said, and not sent.
#[allow(clippy::too_many_arguments)]
fn take_surplus(a: &Args, net: Network, node: &mut N, lib: &[u8; 32], keys: &kpf_protocol::tx::KeySet, fk: [u8; 32], sg: &OSigned, y: &Two, side: i64, amount: i64, prices: &[i64], t0: i64) -> R<()> {
    if t0 < y.time_of(side).unwrap_or(0) {
        println!("--take-surplus: side {}'s own time is DAA {} (its last statement's): its surplus is taken from then (two-take). Nothing more is sent", side_word(side), y.time_of(side).unwrap_or(0));
        return Ok(());
    }
    let mut s = a.with_only(&["node", "network"]);
    if let Some(p) = a.get("take-script") {
        s.set("script", p);
    }
    let script = script_in(&s, lib, "KpfTChange2", node, net)?;
    let id = sg.tx.id();
    let o = &sg.tx.outputs[0];
    let acct = OLive { s: y.clone(), value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: id, index: 0 }, daa: 0 };
    let spk = kpf_protocol::tx::p2pk_spk(&fk);
    let change: Vec<KeyUtxo> = sg.tx.outputs.iter().enumerate().filter(|(_, o)| o.script_public_key == spk && o.covenant.is_none()).map(|(i, o)| KeyUtxo { outpoint: TransactionOutpoint { transaction_id: id, index: i as u32 }, amount: o.value, daa: 0, key: fk }).collect();
    if change.is_empty() {
        println!("--take-surplus: the net left the funder no change to pay the take's bond and fee: two-take it. Nothing more is sent");
        return Ok(());
    }
    let (b, st, tk) = match tb::two_take(lib, &acct, &script, side, amount, prices, t0, Payer { funds: &change, change_to: fk, rate: rate(a)? }) {
        Ok(t) => t,
        Err(m) => {
            println!("--take-surplus: the take is refused ({m}). Nothing more is sent");
            return Ok(());
        }
    };
    println!("--take-surplus: side {} takes {} KAS out of the account the set-off left, in this pass, funded by the net's change", side_word(side), fmt_kas(amount as i128));
    let on = y.bound(KIND_ACCOUNT_TAKE, side, t0);
    show_stated(&on, &st, &tk, None);
    let sg2 = b.sign(keys).map_err(e)?;
    sent(a, "two-take", &sg2, net, node, lib, &[Made2::Obj(0, TwoObj::Stated { on, st, said: tk.said() }, None), Made2::Script(1, "KpfTChange2")])
}

/// `two-watch --dir DIR --do gather,net`: one pass over the accounts of the folder `DIR` that are the funder's (or of
/// `--keys`): the oldest pair with one counterparty that nobody's signature gathers, or else the key's alone (the
/// other side stated: review T32-2), is gathered, else a pair of legs of one market is netted (opposite ways first),
/// the same way. One transaction a pass, and after a set-off the take of `--take-surplus`; the rest waits for the next
/// pass (two latenesses after what it changed landed: the time at will).
fn watch_dir(a: &Args, net: Network, node: &mut N) -> R<()> {
    let dir = a.need("dir")?;
    let wants: Vec<&str> = a.get("do").map(|s| s.split(',').map(str::trim).collect()).unwrap_or_default();
    if let Some(bad) = wants.iter().find(|w| !["gather", "net"].contains(w)) {
        return Err(format!("--dir takes --do gather and net, not `{bad}` (a statement is watched by --stated FILE)"));
    }
    let me: Vec<[u8; 32]> = match a.get("keys") {
        Some(ks) => ks.split(',').map(|k| crate::keys::party(k.trim(), net)).collect::<R<Vec<_>>>()?,
        None => vec![crate::cmds::funder_and_keys(a, true)?.map(|f| f.key).unwrap_or([0; 32])],
    };
    let mut files: Vec<String> = std::fs::read_dir(dir).map_err(|x| format!("{dir}: {x}"))?.flatten().map(|en| en.path()).filter(|p| p.extension().and_then(|x| x.to_str()) == Some("json")).map(|p| p.display().to_string()).collect();
    files.sort();
    let mut found: Vec<(String, OLive<Two>)> = vec![];
    for f in files {
        let Ok(l) = load(&f, node, net) else { continue };
        if let TwoObj::Account(x) = l.obj.clone() {
            if me.contains(&x.a_key) || me.contains(&x.b_key) {
                let daa = l.f.daa.unwrap_or(0);
                found.push((f, OLive { daa, ..live(&l, x) }));
            }
        }
    }
    println!("{} accounts of two of your keys in {dir}", found.len());
    let lives: Vec<OLive<Two>> = found.iter().map(|(_, x)| x.clone()).collect();
    for k in &me {
        if wants.contains(&"gather") {
            if let Some((i, j, by)) = tb::gathers_of(&lives, k).first().copied() {
                println!("gather: {} and {} (one counterparty, {})", found[i].0, found[j].0, by.word());
                let mut next = a.with_only(&["funder", "funding", "node", "network", "submit", "out-dir", "no-save", "key"]);
                next.command = "two-gather".into();
                if let Some(s) = a.get("gather-script") {
                    next.set("script", s);
                }
                if by != By::Nobody {
                    next.set("alone", "");
                }
                next.add("account", &found[i].0);
                next.add("account", &found[j].0);
                return gather_cmd(&next);
            }
        }
        if wants.contains(&"net") {
            if let Some((idx, (ia, ib, _, by))) = lives.iter().enumerate().find_map(|(i, x)| tb::nets_of(x, k).map(|n| (i, n))) {
                println!("net: the legs {ia} and {ib} of {} ({})", found[idx].0, by.word());
                let mut next = a.with_only(&["funder", "funding", "node", "network", "submit", "out-dir", "no-save", "key", "price", "tick-log", "take-surplus", "take-script", "t0", "force"]);
                next.command = "two-net".into();
                if let Some(s) = a.get("net-script") {
                    next.set("script", s);
                }
                if by != By::Nobody {
                    next.set("alone", "");
                }
                next.set("account", &found[idx].0);
                next.set("legs", &format!("{ia},{ib}"));
                return net_cmd(&next);
            }
        }
    }
    println!("nothing to gather or net now: one account a counterparty and one leg a market, or what is left waits for its time (two latenesses after it landed, a side's time, or a margin a set-off would take below nothing)");
    Ok(())
}
