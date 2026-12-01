//! The commands of accounts of two, step 1 (docs/DESIGN-BILATERAL-STEP1.md 7.3; the feature `two`). Offline only:
//! every command builds one transaction, verifies it in the script engine and writes it and the files of what it
//! makes under `--out-dir`/dry-run. None takes `--node` or `--submit` (review S1): in step 1 an account of two is
//! ended by both signatures alone, and one on a node would hold a side's margin for good where the other never
//! signs. A library with these scripts holds nothing of value before step 2.
//!
//! The file of an object of two holds its state (`state`, `TwoObj::encode`), its library and its UTXO; an order's
//! holds its template's 201 bytes too. A copy of a script is a file of its own (`--script`): after a transaction,
//! the copy it used is the file of the output at the copy's index.

use kaspa_consensus_core::Hash;
use kpf_protocol::error::{from_hex, hex32, to_hex};
use kpf_protocol::network::Network;
use kpf_protocol::oracle_build::{OLive, OSigned};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin::ORACLE_FEE;
use kpf_protocol::thin_build::{hash_spk, object_spk, registry_anchors, registry_genesis, Anchor, LibScript, Payer, ANCHOR_VALUE_MIN};
use kpf_protocol::tx::KeyUtxo;
use kpf_protocol::two::{past_end, Two, TwoObj, TwoOrder, TwoRest, TwoTemplate, NOTE_MIN};
use kpf_protocol::two_build as tb;
use serde_json::{json, Value};

use crate::args::{fmt_kas, parse_amount, Args};
use crate::cmds::{e, int_or, network, price, R};
use crate::files::{outpoint_from, outpoint_json, read_json, write_json};
use crate::ocmds::{finish_signed, funding, out_dir, rate};

pub const HELP: &str = "
Accounts of two (no shard: docs/DESIGN-BILATERAL.md 13, and -STEP1; the build with the feature `two`)
  At the engine only in step 1: every command below is a dry run on files. None takes --node or --submit.
  Every command below takes --funder KEY --funding FILE [--out-dir DIR]; the copy of its script is --script FILE.
  two-lib          [--anchors N] [--script-value KAS]   a library of the 75 scripts and the five, and a registry
  two-order        --market M.json --way long|short --units N --limit KAS --margin KAS [--ask-bps N] [--keep-bps N]
                   [--tip KAS] [--least N] [--end DAA | --days N --daa NOW] [--dispute-daa 600] [--bond-bps 1000]
                   --anchor FILE [--small]   an order for an account of two, in the funder's name. The most the
                   account can pay its owner is the other side's margin, at least the cushion the order asks
                   (--ask-bps; 0 asks the maintenance). --keep-bps: the most cushion its owner is held to (0: the
                   maintenance). ONLY two-off protects an order whose limit is stale or whose end is past: until
                   somebody ends it, it is matched at whatever price within both limits its sender picks
  two-match        --long FILE --short FILE [--units N] [--price KAS] (--daa NOW | --past-end) [--small]
                   anyone: two crossing orders become an account of two; the tips are the sender's (default: all
                   both allow, at the limit of the order that landed first)
  two-off | two-end   --order FILE [--daa NOW]   its owner takes it off; anyone ends it after its end, for one
                   least fill's share of its tip
  two-add          --account FILE --side a|b --amount KAS   anyone adds to a side's margin (0.2 KAS or more)
  two-close        --account FILE --to-a KAS --to-b KAS --key A --key B   both sign
";

/// The least the tool writes under an id (docs 15.21), unless `--small`.
const TOOL_MIN: i64 = 500_000_000;

fn offline(a: &Args, extra: &[&str]) -> R<()> {
    if a.has("submit") || a.has("node") || a.has("partial") {
        return Err("REFUSED: accounts of two are of the engine only in step 1: no --node, no --submit (docs/DESIGN-BILATERAL-STEP1.md 10, S1). An account of two on a node would hold a side's margin for good where the other never signs".into());
    }
    let mut v = vec!["funder", "funding", "key", "fee-rate", "out-dir", "daa", "script"];
    v.extend_from_slice(extra);
    a.only(&v)
}

/// A UTXO a file names: its outpoint, value, covenant id and DAA (0 where the file says none).
fn utxo_of(v: &Value, path: &str) -> R<OLive<()>> {
    let op = outpoint_from(v.get("outpoint").ok_or_else(|| format!("{path}: no outpoint"))?)?;
    let value = v.get("amount").and_then(Value::as_u64).ok_or_else(|| format!("{path}: no amount"))?;
    let id = match v.get("covenantId").and_then(Value::as_str) {
        Some(h) => Some(Hash::from_bytes(hex32(h).map_err(e)?)),
        None => None,
    };
    Ok(OLive { s: (), value, id, op, daa: v.get("daa").and_then(Value::as_u64).unwrap_or(0) })
}

fn text<'a>(v: &'a Value, k: &str, path: &str) -> R<&'a str> {
    v.get(k).and_then(Value::as_str).ok_or_else(|| format!("{path}: no `{k}`: not a file of accounts of two"))
}

/// The library an object or a copy is of, as its file says.
fn lib_of(v: &Value, path: &str) -> R<[u8; 32]> {
    hex32(text(v, "library", path)?).map_err(e)
}

/// The copy of the script `name` the file `--script` names.
fn script_of(a: &Args, name: &'static str) -> R<([u8; 32], LibScript)> {
    let path = a.need("script")?;
    let v = read_json(path)?;
    if text(&v, "script", path)? != name {
        return Err(format!("{path} is a copy of {}, not of {name}", text(&v, "script", path)?));
    }
    let u = utxo_of(&v, path)?;
    let lib = lib_of(&v, path)?;
    if u.id != Some(Hash::from_bytes(lib)) {
        return Err(format!("{path}: a copy is under its library's id"));
    }
    Ok((lib, OLive { s: name, value: u.value, id: u.id, op: u.op, daa: u.daa }))
}

/// An object of two from its file, held to the script its UTXO pays to.
fn object(a: &Args, flag: &str) -> R<([u8; 32], TwoObj, OLive<()>, Value)> {
    let path = a.need(flag)?;
    let v = read_json(path)?;
    let obj = TwoObj::decode(&from_hex(text(&v, "state", path)?).map_err(e)?).map_err(|x| format!("{path}: {x}"))?;
    let lib = lib_of(&v, path)?;
    let spk = kpf_protocol::tx::spk_from_hex(text(&v, "scriptPublicKey", path)?).map_err(e)?;
    if spk != hash_spk(&lib, &obj.hash()) {
        return Err(format!("{path}: the state in the file is not the one its script carries"));
    }
    Ok((lib, obj, utxo_of(&v, path)?, v))
}

fn order_of(a: &Args, flag: &str) -> R<([u8; 32], OLive<TwoOrder>, TwoTemplate)> {
    let (lib, obj, u, v) = object(a, flag)?;
    let TwoObj::Order(o) = obj else { return Err(format!("--{flag} is an {}, not an order of two", obj.kind())) };
    let path = a.need(flag)?;
    let tpl = TwoTemplate::from_bytes(&from_hex(text(&v, "template", path)?).map_err(e)?).map_err(e)?;
    if tpl.hash() != o.tpl {
        return Err(format!("{path}: the template is not the order's"));
    }
    Ok((lib, OLive { s: o, value: u.value, id: u.id, op: u.op, daa: u.daa }, tpl))
}

fn account_of(a: &Args) -> R<([u8; 32], OLive<Two>)> {
    let (lib, obj, u, _) = object(a, "account")?;
    let TwoObj::Account(x) = obj else { return Err(format!("--account is an {}, not an account of two", obj.kind())) };
    Ok((lib, OLive { s: x, value: u.value, id: u.id, op: u.op, daa: u.daa }))
}

/// Writes the file of output `i` of a dry run: `kind`, and `more` (its state, its template, its script's name).
fn write_out(a: &Args, sg: &OSigned, i: usize, lib: &[u8; 32], kind: &str, more: Value, net: Network) -> R<()> {
    let o = &sg.tx.outputs[i];
    let tag: String = sg.tx.id().to_string().chars().take(8).collect();
    let mut v = json!({
        "format": "kpf-two/1", "kind": kind, "network": net.name(), "library": to_hex(lib), "dryRun": true,
        "outpoint": outpoint_json(&kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }),
        "amount": o.value, "scriptPublicKey": kpf_protocol::tx::spk_hex(&o.script_public_key),
        "covenantId": o.covenant.map(|c| to_hex(&c.covenant_id.as_bytes())),
    });
    if let (Some(m), Some(x)) = (more.as_object(), v.as_object_mut()) {
        x.extend(m.clone());
    }
    let p = out_dir(a, true).join(format!("{tag}-out{i}-{}.json", kind.replace(' ', "-")));
    write_json(&p, &v)?;
    println!("written: {}", p.display());
    Ok(())
}

fn copy_out(a: &Args, sg: &OSigned, i: usize, lib: &[u8; 32], name: &str, net: Network) -> R<()> {
    write_out(a, sg, i, lib, &format!("script-{name}"), json!({ "script": name }), net)
}

fn signed(sg: R<OSigned>, a: &Args, title: &str, net: Network) -> R<OSigned> {
    let sg = sg?;
    finish_signed(a, title, &sg, net, &mut None, false)?;
    Ok(sg)
}

/// `two-lib`: a library of the default build's 75 scripts and the five, and a registry of `--anchors` under it.
pub fn lib_cmd(a: &Args) -> R<()> {
    offline(a, &["anchors", "script-value"])?;
    let net = network(a)?;
    let (fk, keys, fu) = funding(a, net, &mut None)?;
    let value = if a.has("script-value") { price(a, "script-value")? as u64 } else { tb::two_lib_copy_least(1) };
    let (g, lib) = tb::two_lib_genesis(1, value, None, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let gs = signed(g.sign(&keys).map_err(e), a, "two-lib: a library with accounts of two", net)?;
    tb::two_lib_check(&gs.tx).map_err(e)?;
    for s in tb::two_lib_scripts(&gs.tx, 0) {
        copy_out(a, &gs, s.op.index as usize, &lib, s.s, net)?;
    }
    // The registry, paid by the genesis' change (output 0).
    let ch = KeyUtxo { outpoint: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: gs.tx.id(), index: 0 }, amount: gs.tx.outputs[0].value, daa: 0, key: fk };
    let (r, _) = registry_genesis(&lib, int_or(a, "anchors", 4)? as usize, ANCHOR_VALUE_MIN, Payer { funds: &[ch], change_to: fk, rate: rate(a)? }).map_err(e)?;
    let rs = signed(r.sign(&keys).map_err(e), a, "two-lib: its registry", net)?;
    for an in registry_anchors(&rs.tx, &lib, 0) {
        write_out(a, &rs, an.op.index as usize, &lib, "anchor", json!({}), net)?;
    }
    println!("library {} (80 scripts: the default build's 75 and KpfTPlace2, KpfTMatch2, KpfTOff2, KpfTAdd2, KpfTBoth2)", to_hex(&lib));
    Ok(())
}

/// `two-order`: an order of two in the funder's name, through `--anchor`.
pub fn order_cmd(a: &Args) -> R<()> {
    offline(a, &["market", "way", "units", "limit", "margin", "ask-bps", "keep-bps", "tip", "least", "end", "days", "dispute-daa", "bond-bps", "anchor", "small"])?;
    let net = network(a)?;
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
    // S9: no end in the past. CHOSEN BY THE BUILDER: an end is given with the present (--daa), so that it is checked.
    let end = if a.has("end") || a.has("days") {
        let now = int_or(a, "daa", -1)?;
        if now < 0 {
            return Err("an end is checked against the present: give --daa NOW".into());
        }
        let end = if a.has("end") { int_or(a, "end", 0)? } else { now + int_or(a, "days", 0)? * 864_000 };
        if end <= now {
            return Err(format!("REFUSED: the end {end} is not after the present {now}"));
        }
        end
    } else {
        0
    };
    let (fk, keys, fu) = funding(a, net, &mut None)?;
    let o = TwoOrder { tpl: tpl.hash(), owner: fk, way, left, limit: price(a, "limit")?, margin, tip, ask: int_or(a, "ask-bps", 0)?, keep: int_or(a, "keep-bps", 0)?, least, end };
    o.check().map_err(e)?;
    let path = a.need("anchor")?;
    let av = read_json(path)?;
    let lib = lib_of(&av, path)?;
    let anchor: Anchor = utxo_of(&av, path)?;
    if kpf_protocol::tx::spk_from_hex(text(&av, "scriptPublicKey", path)?).map_err(e)? != object_spk(&lib, &kpf_protocol::thin::TObj::Anchor) {
        return Err(format!("{path} is not an anchor of its library"));
    }
    let (slib, s) = script_of(a, "KpfTPlace2")?;
    if slib != lib {
        return Err("the anchor and the script are of two libraries".into());
    }
    let b = tb::two_place(&lib, &anchor, &s, &o, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let sg = signed(b.sign(&keys).map_err(e), a, "two-order", net)?;
    write_out(a, &sg, 0, &lib, "order of two", json!({ "state": to_hex(&TwoObj::Order(o).encode()), "template": to_hex(&tpl.bytes()) }), net)?;
    copy_out(a, &sg, 1, &lib, "KpfTPlace2", net)?;
    write_out(a, &sg, 2, &lib, "anchor", json!({}), net)?;
    println!("NOTE: the most the account of two can pay you is the other side's margin, at least the cushion this order asks; no cover");
    println!("NOTE: only two-off protects an order whose limit is stale or whose end is past: until somebody ends it, it is matched at whatever price within both limits its sender picks");
    Ok(())
}

/// `two-match`: the funder matches `--long` and `--short`.
pub fn match_cmd(a: &Args) -> R<()> {
    offline(a, &["long", "short", "units", "price", "past-end", "small"])?;
    let net = network(a)?;
    let (ll, l, tpl) = order_of(a, "long")?;
    let (sl, s, t2) = order_of(a, "short")?;
    if t2 != tpl || sl != ll {
        return Err("the two orders are not of one template and one library".into());
    }
    // F7: no script can show that a time has not come, so the tool refuses an order past its end.
    if !a.has("past-end") {
        let now = int_or(a, "daa", -1)?;
        if now < 0 {
            return Err("give --daa NOW: the tool refuses to match an order past its end (or --past-end)".into());
        }
        for (o, which) in [(&l.s, "long"), (&s.s, "short")] {
            if past_end(o, now) {
                return Err(format!("REFUSED: the {which} order ended at DAA {} (now {now}): its owner expects it back, not matched. `two-end` returns it; --past-end matches it", o.end));
            }
        }
    }
    let n = if a.has("units") { parse_amount(a.need("units")?, tpl.scale)? } else { l.s.left.min(s.s.left) };
    let x = if a.has("price") { price(a, "price")? } else if s.daa < l.daa { s.s.limit } else { l.s.limit };
    let (_, script) = script_of(a, "KpfTMatch2")?;
    let (fk, keys, fu) = funding(a, net, &mut None)?;
    let (b, m) = tb::two_match(&ll, &tpl, &l, &s, &script, n, x, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let small = [Some(m.account.pot()), if let TwoRest::Order(_, v) = m.long { Some(v) } else { None }, if let TwoRest::Order(_, v) = m.short { Some(v) } else { None }];
    if small.iter().flatten().any(|v| *v < TOOL_MIN) && !a.has("small") {
        return Err("REFUSED: the match writes an account or a rest of less than 5 KAS (docs 15.21); --small writes it".into());
    }
    let sg = signed(b.sign(&keys).map_err(e), a, "two-match", net)?;
    if m.tips < sg.fee as i64 + ORACLE_FEE {
        println!("NOTE: the tips ({} KAS) do not pay this match's fees ({} KAS): a sender looking for a gain does not send it", fmt_kas(m.tips as i128), fmt_kas((sg.fee as i64 + ORACLE_FEE) as i128));
    }
    let find = |h: &[u8; 32]| sg.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&ll, h));
    let ai = find(&m.account.hash()).ok_or("the account is not written")?;
    write_out(a, &sg, ai, &ll, "account of two", json!({ "state": to_hex(&TwoObj::Account(m.account.clone()).encode()) }), net)?;
    for (r, kind) in [(m.long, "order of two"), (m.short, "order of two")] {
        if let TwoRest::Order(o, _) = r {
            let i = find(&o.hash()).ok_or("a rest is not written")?;
            write_out(a, &sg, i, &ll, kind, json!({ "state": to_hex(&TwoObj::Order(o).encode()), "template": to_hex(&tpl.bytes()) }), net)?;
        }
    }
    copy_out(a, &sg, 2, &ll, "KpfTMatch2", net)?;
    let w = kpf_protocol::two::worth(n, x, tpl.scale);
    println!("an account of two: A long {} units at {} KAS, worth {} KAS; A's margin {}, B's {}; the cushions {} (B keeps) and {} (A keeps); the prices promised {} and {}", fmt_kas(n as i128 * 100_000_000 / tpl.scale as i128), fmt_kas(x as i128), fmt_kas(w as i128), fmt_kas(m.account.a_margin as i128), fmt_kas(m.account.b_margin as i128), fmt_kas(m.account.a_cushion as i128), fmt_kas(m.account.b_cushion as i128), fmt_kas(m.account.a_price as i128), fmt_kas(m.account.b_price as i128));
    Ok(())
}

/// `two-off` (its owner, `signed`) and `two-end` (anyone, after its end).
pub fn off_cmd(a: &Args, signed_by_owner: bool) -> R<()> {
    offline(a, &["order"])?;
    let net = network(a)?;
    let (lib, o, _) = order_of(a, "order")?;
    let (_, script) = script_of(a, "KpfTOff2")?;
    let (fk, keys, fu) = funding(a, net, &mut None)?;
    let p = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let b = if signed_by_owner {
        tb::two_off(&lib, &o, &script, p).map_err(e)?
    } else {
        let (b, to_owner, k) = tb::two_end(&lib, &o, &script, p).map_err(e)?;
        println!("its owner is paid {} KAS; the sender keeps {} KAS of its tip", fmt_kas(to_owner as i128), fmt_kas(k as i128));
        b
    };
    let sg = signed(b.sign(&keys).map_err(e), a, if signed_by_owner { "two-off" } else { "two-end" }, net)?;
    copy_out(a, &sg, 1, &lib, "KpfTOff2", net)
}

/// `two-add`: anyone adds to a side's margin.
pub fn add_cmd(a: &Args) -> R<()> {
    offline(a, &["account", "side", "amount"])?;
    let net = network(a)?;
    let (lib, acct) = account_of(a)?;
    let side = crate::tcmds::side_of(a.need("side")?)?;
    let (_, script) = script_of(a, "KpfTAdd2")?;
    let (fk, keys, fu) = funding(a, net, &mut None)?;
    let amount = price(a, "amount")?;
    if amount < NOTE_MIN {
        return Err("an addition is 0.2 KAS or more (docs/DESIGN-BILATERAL-STEP1.md 10, S5)".into());
    }
    let (b, next) = tb::two_add(&lib, &acct, &script, side, amount, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let sg = signed(b.sign(&keys).map_err(e), a, "two-add", net)?;
    write_out(a, &sg, 0, &lib, "account of two", json!({ "state": to_hex(&TwoObj::Account(next.clone()).encode()) }), net)?;
    copy_out(a, &sg, 1, &lib, "KpfTAdd2", net)?;
    println!("nothing is done on the account at will before DAA {}", next.at_will);
    Ok(())
}

/// `two-close`: both users sign; the account is paid out as they say.
pub fn close_cmd(a: &Args) -> R<()> {
    offline(a, &["account", "to-a", "to-b"])?;
    let net = network(a)?;
    let (lib, acct) = account_of(a)?;
    let (_, script) = script_of(a, "KpfTBoth2")?;
    let (fk, keys, fu) = funding(a, net, &mut None)?;
    let b = tb::two_both(&lib, &acct, &script, price(a, "to-a")?, price(a, "to-b")?, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let sg = signed(b.sign(&keys).map_err(e), a, "two-close", net)?;
    copy_out(a, &sg, 1, &lib, "KpfTBoth2", net)
}
