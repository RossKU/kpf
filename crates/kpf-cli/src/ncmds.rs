//! The commands of price notes, their citation, and statements of a position (docs/ARCHITECTURE.md 3
//! and 4a). As every other command: offline unless `--node` is given, nothing submitted without `--submit`, every
//! transaction verified locally first.
//!
//! A note is the committee's price for a market and a time, written once under the library's id (`price write`). A
//! citation holds, against the commitment of the chain block that accepted that writing, that it was written
//! (`price cite`, alone; `legacy take-answer`, beside the answer of a withdrawal). A take is stated (`legacy pos-take`), applied after the
//! position's dispute period (`legacy change-settle`), disputed (`legacy change-dispute`), answered with citations (`legacy take-answer`,
//! disputed or not), or ended (`legacy change-lapse`, `legacy change-late`).

use kaspa_consensus_core::tx::Transaction;
use kaspa_consensus_core::Hash;
use kpf_protocol::cite;
use kpf_protocol::error::{hex32, to_hex};
use kpf_protocol::network::{p2pk_address, Network};
use kpf_protocol::oracle_build::OLive;
use kpf_protocol::thin::{Note, TObj, Take};
use kpf_protocol::thin_artifacts as pinned;
use kpf_protocol::thin_build::{self as tb, Cited, LibScript, Payer};
use serde_json::{json, Value};
use std::collections::HashMap;

use crate::args::{fmt_kas, Args};
use crate::cmds::{connect, e, int_or, network, price, R};
use crate::files::{read_json, write_json};
use crate::node::{Node, WsTransport};
use crate::ocmds::{finish_signed, funding, only, out_dir, rate};
use crate::tcmds::{done, found, live, load, position_of, script_of, show, side_of, stated_price, Made, N};

fn num(v: Option<&Value>) -> Option<u64> {
    v.and_then(|x| x.as_u64().or_else(|| x.as_str().and_then(|s| s.parse().ok())))
}

/// What leads from the transaction `txid` to the commitment of the chain block that accepted it, read at the node:
/// the chain is followed from the block `from` (one that was the sink before the transaction was sent), the block's
/// header, its merged blocks' transactions and the native lane's proofs are read, and the commitment is recomputed
/// from the transaction up. Refused unless it is the header's. Returns the transaction as the block has it, the
/// witness, and the commitment.
pub(crate) fn witness_of(n: &mut Node<WsTransport>, txid: &str, from: &str) -> R<(Transaction, cite::Witness, Hash)> {
    let h32 = |s: &str| hex32(s).map(Hash::from_bytes).map_err(e);
    let step = n.chain_ids(from)?;
    let (block, ids) = step.iter().find(|(_, ids)| ids.iter().any(|i| *i == txid)).cloned().ok_or(format!("no chain block after {from} has accepted {txid} yet ({} blocks read): ask again in a few seconds", step.len()))?;
    let (b, _) = n.block(&block, false)?;
    let head = b.get("header").ok_or("a block without a header")?;
    let hn = |k: &str| num(head.get(k)).ok_or(format!("a header without {k}"));
    let (daa, blue) = (hn("daaScore")?, hn("blueScore")?);
    let commit = h32(head.get("acceptedIdMerkleRoot").and_then(Value::as_str).ok_or("no acceptedIdMerkleRoot")?)?;
    let vd = b.get("verboseData").ok_or("a block without verbose data")?;
    let parent = vd.get("selectedParentHash").and_then(Value::as_str).ok_or("no selected parent")?.to_string();
    let list = |k: &str| vd.get(k).and_then(Value::as_array).map(|x| x.iter().filter_map(|h| h.as_str().map(str::to_owned)).collect::<Vec<_>>()).unwrap_or_default();
    let merged = [list("mergeSetBluesHashes"), list("mergeSetRedsHashes")].concat();
    // (The context of a block's lanes carries the timestamp of its selected parent, with its own DAA and blue scores.)
    let (pb, _) = n.block(&parent, false)?;
    let parent_timestamp = num(pb.get("header").and_then(|h| h.get("timestamp"))).ok_or("the selected parent's header has no timestamp")?;
    let mut seen: HashMap<String, (Transaction, String)> = HashMap::new();
    for h in &merged {
        let (mb, _) = n.block(h, true)?;
        for t in mb.get("transactions").and_then(Value::as_array).cloned().unwrap_or_default() {
            let subnet = t.get("subnetworkId").and_then(Value::as_str).unwrap_or("").to_string();
            if let Ok(c) = crate::node::chain_tx(&t, daa) {
                seen.insert(c.id.to_string(), (c.tx, subnet));
            }
        }
    }
    let mut lane: Vec<(Hash, u16, u32)> = vec![];
    let mut at = None;
    for (i, id) in ids.iter().enumerate() {
        let (t, subnet) = seen.get(id).ok_or(format!("the accepted transaction {id} is in none of the merged blocks read"))?;
        if subnet.chars().all(|c| c == '0') && !subnet.is_empty() {
            if *id == txid {
                at = Some(lane.len());
            }
            lane.push((h32(id)?, t.version, i as u32));
        }
    }
    let at = at.ok_or("the transaction is not of the native lane")?;
    let cited = seen[txid].0.clone();
    if cited.id().to_string() != txid {
        return Err(format!("the transaction as the block shows it has the id {}, not {txid}: it cannot be cited from what the node says", cited.id()));
    }
    let key = cite::native_lane_key();
    let mut proof = |block: &str| -> R<(Option<(Hash, u64)>, Vec<u8>, Hash, Hash, Hash)> {
        let r = n.raw("getSeqCommitLaneProof", json!({ "blockHash": block, "laneKey": key.to_string() }))?;
        let g = |k: &str| r.get(k).and_then(Value::as_str).ok_or(format!("the lane proof has no {k}")).and_then(|x| hex32(x).map(Hash::from_bytes).map_err(e));
        let lane = match r.get("lane") {
            Some(l) if !l.is_null() => Some((g_of(l, "tip")?, num(l.get("blueScore")).ok_or("a lane without a blue score")?)),
            _ => None,
        };
        let bytes = r.get("smtProof").and_then(Value::as_array).map(|x| x.iter().filter_map(|b| b.as_u64().map(|b| b as u8)).collect()).unwrap_or_default();
        Ok((lane, bytes, g("payloadAndCtxDigest")?, g("parentSeqCommit")?, g("inactivityShortcut")?))
    };
    let (here, smt, payload_and_ctx, parent_commitment, inactivity_shortcut) = proof(&block)?;
    let (_, lane_blue) = here.ok_or("the node says the native lane is not active at the block")?;
    let (before, ..) = proof(&parent)?;
    let parent_ref = before.map(|x| x.0).ok_or("the node says the native lane is not active at the block's selected parent")?;
    let (_, activity_path) = cite::merkle(&cite::activity_leaves(&lane), at);
    let w = cite::Witness { block: h32(&block)?, merge_idx: lane[at].2, activity_path, lane_key: key, parent_ref, context: cite::context(parent_timestamp, daa, blue), blue_score: lane_blue, lanes_path: cite::lanes_path(&smt, &key).map_err(e)?, inactivity_shortcut, payload_and_ctx, parent_commitment };
    if w.commitment(&cited.id(), cited.version) != commit {
        return Err("the citation does not lead to the commitment in the block's header: the form of the proof is not this node's".into());
    }
    println!("cited: {txid} was accepted by the chain block {block} ({} steps in the lane's activity, {} in the lanes' tree, {} bytes of proof)", w.activity_path.len(), w.lanes_path.len(), w.bytes());
    Ok((cited, w, commit))
}

fn g_of(v: &Value, k: &str) -> R<Hash> {
    v.get(k).and_then(Value::as_str).ok_or(format!("no {k}")).and_then(|x| hex32(x).map(Hash::from_bytes).map_err(e))
}

/// A note's file (`price write` writes it): the note, its library, the transaction that wrote it and a chain block
/// from which that transaction is looked for.
struct NoteFile {
    note: Note,
    lib: [u8; 32],
    txid: String,
    from: String,
}

fn note_file(path: &str) -> R<NoteFile> {
    let v = read_json(path)?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned).ok_or_else(|| format!("{path}: no `{k}`: not the file of a price note"));
    let n = |k: &str| v.get(k).and_then(Value::as_i64).ok_or_else(|| format!("{path}: no `{k}`"));
    let h = |k: &str| text(k).and_then(|x| hex32(&x).map_err(e));
    let band = |k: &str| n(k).map_err(|x| format!("{x}: a note written before the band (review IR13-11) is of no library of this build; write it again"));
    Ok(NoteFile { note: Note { committee: h("committee")?, market: h("market")?, t0: n("t0")?, price: n("price")?, spread_bps: n("spreadBps")?, lo: band("least")?, hi: band("most")?, owner: h("owner")? }, lib: h("library")?, txid: text("txid")?, from: text("from")? })
}

/// The file of a price note (`price write`, and the loop's writer): the note, its library, the transaction that wrote
/// it and a chain block before it, from which that transaction is looked for. `least` and `most` are the note's band.
pub(crate) fn note_json(lib: &[u8; 32], txid: &str, from: &str, note: &Note) -> Value {
    json!({ "kind": "price note", "library": to_hex(lib), "txid": txid, "from": from, "committee": to_hex(&note.committee), "market": to_hex(&note.market), "t0": note.t0, "price": note.price, "spreadBps": note.spread_bps, "least": note.lo, "most": note.hi, "owner": to_hex(&note.owner) })
}

/// The band of a note's file (`least`, `most`), where it has one.
pub(crate) fn band_of(v: &Value) -> Option<(i64, i64)> {
    Some((v.get("least")?.as_i64()?, v.get("most")?.as_i64()?))
}

/// `--favour up|down|neither` (review IR13-11): whose favour a stated price is judged in, as `thin::stater_favours_up`
/// says it: up where a higher price favours its stater, down where a lower one does, neither where the stater is neither
/// side's key (held to the spread on both sides).
pub(crate) fn favour_of(a: &Args) -> R<Option<bool>> {
    match a.get("favour") {
        Some("up") => Ok(Some(true)),
        Some("down") => Ok(Some(false)),
        Some("neither") => Ok(None),
        Some(x) => Err(format!("--favour {x}: up, down or neither")),
        None => Err("--favour up|down|neither: whose favour the price is judged in (up where a higher price favours its stater)".into()),
    }
}

/// The citation of the note of the file `path`, and the chain block's commitment it leads to.
/// The DAA score of the chain block that accepted the note of the file `path`, read at the node as its citation reads
/// that block (docs/DESIGN-SILENCE.md, decision 184: a note of a statement's time that landed late).
pub(crate) fn note_landed(path: &str, n: &mut Node<WsTransport>) -> R<u64> {
    let f = note_file(path)?;
    let step = n.chain_ids(&f.from)?;
    let (block, _) = step.iter().find(|(_, ids)| ids.iter().any(|i| *i == f.txid)).cloned().ok_or(format!("no chain block after {} has accepted {} yet", f.from, f.txid))?;
    let (b, _) = n.block(&block, false)?;
    num(b.get("header").and_then(|h| h.get("daaScore"))).ok_or_else(|| "a header without its DAA score".to_string())
}

pub(crate) fn cited_of(path: &str, n: &mut Node<WsTransport>) -> R<(Cited, Hash)> {
    let f = note_file(path)?;
    let (tx, w, commit) = witness_of(n, &f.txid, &f.from)?;
    Ok((Cited::of(&tx, &f.lib, f.note, w).map_err(e)?, commit))
}

/// A copy of a script of the library found at the node (a citing copy is never given as a file: it is nobody's).
pub(crate) fn copy_at(lib: &[u8; 32], name: &'static str, node: &mut N, net: Network, skip: &[kaspa_consensus_core::tx::TransactionOutpoint]) -> R<LibScript> {
    let redeem = pinned::kit().script(name).ok_or_else(|| format!("no script {name}"))?.to_vec();
    for _ in 0..8 {
        let f = found(node, net, redeem.clone(), lib, &format!("copy of the script {name}"), "node")?;
        if !skip.contains(&f.op) {
            return Ok(OLive { s: name, value: f.amount, id: Some(f.covenant_id), op: f.op, daa: f.daa.unwrap_or(0) });
        }
    }
    Err(format!("the library has no second copy of {name} at the node: a position of two legs is answered with two citations"))
}

/// `price write`: the committee's price for the market of `--leg` (1 or 2) of `--position` at a time, written once as
/// a note under the library's id, from the members' signed prices (`--epoch-tableN`, `--signed-priceN` of that leg,
/// as a proof takes them). What the note holds returns to the funder (`price reclaim`). Writes the note's file.
/// `--statement FILE` in place of `--position`, a statement of the 171-byte family, is refused (that family moved to
/// contracts/legacy/ on 7 December 2026); with the feature `legacy`, the price of that statement at its time.
pub fn note_write_cmd(a: &Args) -> R<()> {
    only(a, &["position", "change", "statement", "market", "leg", "script", "t0", "epoch-table1", "signed-price1", "epoch-table2", "signed-price2", "from-chain", "epoch-table", "lib", "lib-unchecked", "dir", "right-for", "wrong-for", "favour"])?;
    if (a.has("right-for") || a.has("wrong-for")) && !a.has("from-chain") {
        return Err("--right-for and --wrong-for choose a quorum window of the members' posts: with --from-chain".into());
    }
    if a.has("from-chain") {
        return note_from_chain(a);
    }
    // (A statement of the 171-byte family, moved to contracts/legacy/ on 7 December 2026: the feature `legacy` keeps it
    // for that family's tests.)
    if a.has("statement") && !cfg!(feature = "legacy") {
        return Err(crate::entrance::legacy_171("`price write --statement` of this statement"));
    }
    let net = network(a)?;
    let mut node = connect(a)?;
    // The market is a leg's: of a position a statement is on, of a position, or of the position a statement is
    // of.
    let (lib, t) = if a.has("statement") {
        let (lib, g, t0) = crate::reserve_cmds::stated_leg(a, &mut node, net)?;
        let mut at = a.clone();
        if !a.has("t0") {
            at.set("t0", &t0.to_string());
        }
        (lib, crate::ccmds::market_att(&at, 1, &g, &mut node, net)?)
    } else {
        let (lib, x) = if a.has("change") {
            let (l, c) = change_of(a, &mut node, net)?;
            (l.lib, c.position)
        } else {
            let (l, x) = position_of(a, &mut node, net)?;
            (l.lib, x)
        };
        let leg = int_or(a, "leg", 1)?;
        if leg != 1 && !(leg == 2 && x.x.legs[1].size > 0) {
            return Err("--leg is 1, or 2 for a position of two legs".into());
        }
        (lib, crate::ccmds::x_att(a, leg as usize, &x.x, &mut node, net)?)
    };
    let s = script_of(a, &lib, "KpfPriceWrite", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, note) = tb::price_write(&lib, &s, (&t.0, &t.1), fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    // A chain block that stands before the note's transaction: the citation is looked for from it. Thirty selected
    // parents behind the sink, which the chain no longer leaves.
    let from = match node.as_mut() {
        Some(n) => {
            let mut h = n.dag()?.1;
            for _ in 0..30 {
                let (b, _) = n.block(&h, false)?;
                h = b.get("verboseData").and_then(|v| v.get("selectedParentHash")).and_then(Value::as_str).ok_or("a block without its selected parent")?.to_string();
            }
            h
        }
        None => String::new(),
    };
    let sg = b.sign(&keys).map_err(e)?;
    println!("price note: the committee's price of the market {} at DAA {} is {} KAS (spread {} basis points), its band {} to {} KAS; what it holds, {} KAS, returns to {}", to_hex(&note.market), note.t0, fmt_kas(note.price as i128), note.spread_bps, fmt_kas(note.lo as i128), fmt_kas(note.hi as i128), fmt_kas(kpf_protocol::thin::NOTE_VALUE as i128), p2pk_address(&note.owner, net));
    let submit = a.has("submit");
    let r = finish_signed(a, "price write", &sg, net, &mut node, submit);
    if !a.has("no-save") {
        let dir = out_dir(a, !(submit && r.is_ok()));
        let tag: String = sg.tx.id().to_string().chars().take(8).collect();
        let v = note_json(&lib, &sg.tx.id().to_string(), &from, &note);
        let p = dir.join(format!("{tag}-note.json"));
        write_json(&p, &v)?;
        println!("written: {}", p.display());
        crate::tcmds::write_made(&sg.tx, &[Made::Script(1, "KpfPriceWrite")], &lib, net, &dir)?;
    }
    r
}

/// `price write --from-chain` (item 3 of docs/RESEARCH-COMMITTEE-ONCHAIN.md 7.2): the note of a market at a time written from
/// the members' posts, read at the node (`posts::read_market`: waiting, and in the chain of the log `--dir DIR`), in place of
/// `--signed-price1...`. The market and the library: `--market M.json --lib GENESIS-tx.json` (a library of the live forms),
/// or the leg `--leg N` of `--position FILE`; `--t0 T0`; the epoch table of that time: `--epoch-table T.json` (or another
/// epoch's table of the same members, found at the node).
fn note_from_chain(a: &Args) -> R<()> {
    if a.has("signed-price1") || a.has("signed-price2") || a.has("statement") || a.has("change") {
        return Err("--from-chain takes the signatures from the members' posts: no --signed-price1/2, --statement or --change".into());
    }
    let net = network(a)?;
    let mut node = connect(a)?;
    let t0 = crate::cmds::int(a, "t0")?;
    // (The leg and the tolerance a window is judged by: the position's, or the market's own terms.)
    let (lib, committee, market, leg, g_bps) = if a.has("position") {
        let (l, x) = position_of(a, &mut node, net)?;
        let leg = int_or(a, "leg", 1)? as usize;
        let g = x.x.legs.get(leg.wrapping_sub(1)).filter(|g| g.size > 0).ok_or("--leg is 1, or 2 for a position of two legs")?;
        (l.lib, g.committee, g.market, *g, x.x.t.g_bps)
    } else {
        let m = crate::ccmds::cmarket_from(a.need("market").map_err(|_| "--from-chain: give --market M.json --lib GENESIS-tx.json, or --position FILE".to_string())?)?.0;
        let leg = kpf_protocol::cross::XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: 0, dir: kpf_protocol::state::LONG, entry: 0 };
        (crate::bilateral_cmds::lib_of(a)?, m.committee_id, m.id(), leg, m.p.g_bps)
    };
    let mut given = crate::posts::tables_given(a, "epoch-table", net)?;
    given.extend(crate::posts::tables_given(a, "epoch-table1", net)?);
    let dir = std::path::PathBuf::from(a.get("dir").or(a.get("out-dir")).unwrap_or("kpf-out"));
    let n = node.as_mut().ok_or("--from-chain: --node URL (the posts are read at the node)")?;
    let (table, signed) = crate::posts::read_market(n, net, &dir, &given, &committee, &market, t0, true)?;
    let att = kpf_protocol::committee::Attestation::collect(&table.s, &committee, &market, t0, &signed).map_err(|x| format!("no price from the posts: {x}"))?;
    // (Review IR13-11: the note's band is the least and the most price it includes. By default every post within the
    // spread of the price most weight is near; with --right-for or --wrong-for, the quorum window whose band proves that
    // verdict of the price given, in the favour given.)
    let att = match (a.get("right-for"), a.get("wrong-for")) {
        (None, None) => att,
        (Some(_), Some(_)) => return Err("--right-for or --wrong-for, not both".into()),
        (r, _) => {
            let (flag, want) = if r.is_some() { ("right-for", true) } else { ("wrong-for", false) };
            let p = price(a, flag)?;
            let up = favour_of(a)?;
            let windows = kpf_protocol::committee::Attestation::windows(&table.s, &committee, &market, t0, &signed);
            let w = kpf_protocol::thin::window_proving(&windows, &leg, p, g_bps, table.s.spread_bps, up, want).ok_or_else(|| {
                format!("no quorum window of the posts proves {} KAS {} ({}): {}", fmt_kas(p as i128), if want { "RIGHT" } else { "WRONG" }, a.get("favour").unwrap_or(""), match kpf_protocol::thin::windows_verdict(&windows, &leg, p, g_bps, table.s.spread_bps, up) {
                    Some(v) => format!("they prove it {} (a note of them never proves the other)", if v { "RIGHT" } else { "WRONG" }),
                    None => "they prove it neither way: a dispute of it lapses at P_PRICE, both bonds back".into(),
                })
            })?;
            w.clone()
        }
    };
    let (lo, hi) = att.band().ok_or("the attestation includes no member")?;
    println!("attested from the posts: {} KAS at DAA {t0}, {} member(s), the band {} to {} KAS", fmt_kas(att.p as i128), att.bits.count_ones(), fmt_kas(lo as i128), fmt_kas(hi as i128));
    let s = script_of(a, &lib, "KpfPriceWrite", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, note) = tb::price_write(&lib, &s, (&table, &att), fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let from = match node.as_mut() {
        Some(n) => {
            let mut h = n.dag()?.1;
            for _ in 0..30 {
                let Ok((b, _)) = n.block(&h, false) else { break };
                match b.get("verboseData").and_then(|v| v.get("selectedParentHash")).and_then(Value::as_str) {
                    Some(p) => h = p.to_string(),
                    None => break,
                }
            }
            h
        }
        None => String::new(),
    };
    let sg = b.sign(&keys).map_err(e)?;
    println!("price note: the committee's price of the market {} at DAA {} is {} KAS (spread {} basis points), its band {} to {} KAS, from the members' posts; what it holds, {} KAS, returns to {}", to_hex(&note.market), note.t0, fmt_kas(note.price as i128), note.spread_bps, fmt_kas(note.lo as i128), fmt_kas(note.hi as i128), fmt_kas(kpf_protocol::thin::NOTE_VALUE as i128), p2pk_address(&note.owner, net));
    let submit = a.has("submit");
    let r = finish_signed(a, "price write --from-chain", &sg, net, &mut node, submit);
    if !a.has("no-save") {
        let dir = out_dir(a, !(submit && r.is_ok()));
        let tag: String = sg.tx.id().to_string().chars().take(8).collect();
        let v = note_json(&lib, &sg.tx.id().to_string(), &from, &note);
        let p = dir.join(format!("{tag}-note.json"));
        write_json(&p, &v)?;
        println!("written: {}", p.display());
        crate::tcmds::write_made(&sg.tx, &[Made::Script(1, "KpfPriceWrite")], &lib, net, &dir)?;
    }
    r
}

/// `price cite`: a citation of `--price-note` and nothing else: the script recomputes the commitment of the chain block
/// that accepted the note's writing and holds it to the engine's. What a node charges for one, and whether it agrees.
pub fn note_cite_cmd(a: &Args) -> R<()> {
    only(a, &["price-note"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let f = note_file(a.need("price-note")?)?;
    let (c, commit) = cited_of(a.need("price-note")?, node.as_mut().ok_or("--node URL: a citation is read at the node")?)?;
    kpf_protocol::verify::set_chain_view(vec![(c.witness.block, commit)]);
    let s = copy_at(&f.lib, "KpfPriceCite", &mut node, net, &[])?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let b = tb::cite(&f.lib, &s, &c, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("cites: the committee's price of the market {} at DAA {} is {} KAS", to_hex(&f.note.market), f.note.t0, fmt_kas(f.note.price as i128));
    done(a, "price cite", &b, &keys, net, &mut node, &f.lib, &[Made::Script(0, "KpfPriceCite")])
}

/// `price reclaim`: what `--price-note` holds returns to its writer's key (a citation is of the note's writing, not of its
/// output).
pub fn note_reclaim_cmd(a: &Args) -> R<()> {
    only(a, &["price-note"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let f = note_file(a.need("price-note")?)?;
    let o = found(&mut node, net, pinned::kit().note(&f.note.hash(), &f.note.owner), &f.lib, "price note", "node")?;
    let live = OLive { s: f.note, value: o.amount, id: Some(o.covenant_id), op: o.op, daa: o.daa.unwrap_or(0) };
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let b = tb::price_note_reclaim(&live, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("returns {} KAS to {}", fmt_kas(o.amount as i128), p2pk_address(&f.note.owner, net));
    done(a, "price reclaim", &b, &keys, net, &mut node, &f.lib, &[])
}

/// The take the flags state: `--side`, the prices (as a close states them) and `--amount` (default: the most the
/// side takes whatever the committee's prices within the tolerance of those stated, with `--keep` KAS more left in).
fn take_of(a: &Args, x: &kpf_protocol::thin::ThinPosition, node: &mut N, net: Network) -> R<(i64, Take)> {
    let side = side_of(a.need("side")?)?;
    let (t0, prices) = stated_price(a, x, node, net)?;
    let amount = if a.has("amount") { price(a, "amount")? } else { (x.take_safe(side, prices) - if a.has("keep") { price(a, "keep")? } else { 0 }).max(0) };
    Ok((t0, Take { side, a: prices, amount }))
}

/// `legacy pos-take`: the owner of `--side` states that the position's entries move to the prices `--p1` `--p2` of the time
/// `--t0` (its own; or the members' signed prices, as a close takes them), so that what it gained since is margin of
/// its own, and that it takes `--amount` out (default: all it has above its floor there). It posts the bond; nothing
/// is computed on the chain.
pub fn take_cmd(a: &Args) -> R<()> {
    only(a, &["position", "script", "side", "t0", "p1", "p2", "amount", "keep", "epoch-table1", "signed-price1", "epoch-table2", "signed-price2"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, x) = position_of(a, &mut node, net)?;
    let s = script_of(a, &l.lib, "KpfStmtState", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (t0, tk) = take_of(a, &x, &mut node, net)?;
    let (b, c) = tb::withdraw_two_legs(&l.lib, &live(&l, x, false)?, &s, tk, t0, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let after = x.taken(&tk).ok_or("the withdrawal cannot be applied at its prices")?;
    println!("stated: side {} takes {} KAS at the prices {} / {} of DAA {t0}; the position goes on from those prices with a {} KAS, b {} KAS", crate::tcmds::word(tk.side), fmt_kas(tk.amount as i128), fmt_kas(tk.a[0] as i128), fmt_kas(tk.a[1] as i128), fmt_kas(after.x.a_margin as i128), fmt_kas(after.x.b_margin as i128));
    show(&TObj::Change(c), &l.lib, None, net);
    done(a, "legacy pos-take", &b, &keys, net, &mut node, &l.lib, &[Made::Obj(0, TObj::Change(c)), Made::Script(1, "KpfStmtState")])
}

fn change_of(a: &Args, node: &mut N, net: Network) -> R<(crate::tcmds::Loaded, kpf_protocol::thin::Change)> {
    let l = load(a, "change", node, net)?;
    match l.obj {
        TObj::Change(c) => Ok((l, c)),
        o => Err(format!("--change is a {}, not a statement", o.kind())),
    }
}

/// `legacy change-settle`: anyone applies a statement nobody disputed, once it is a dispute period old.
pub fn change_settle_cmd(a: &Args) -> R<()> {
    only(a, &["change", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, c) = change_of(a, &mut node, net)?;
    let s = script_of(a, &l.lib, "KpfStmtApplyPaid", &mut node, net)?;
    let after = c.position.taken(&c.take).filter(|p| c.becomes(p));
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let b = tb::stmt_apply(&l.lib, &live(&l, c, true)?, &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("applied as stated: the bond of {} KAS returns to the stater", fmt_kas(c.bond as i128));
    let mut made = vec![Made::Script(1, "KpfStmtApplyPaid")];
    if let Some(p) = after {
        made.push(Made::Obj(0, TObj::ThinPosition(p)));
    }
    done(a, "legacy change-settle", &b, &keys, net, &mut node, &l.lib, &made)
}

/// `legacy change-dispute`: the funder asks for the proof of a statement, with a bond as large as the stater's.
pub fn change_dispute_cmd(a: &Args) -> R<()> {
    only(a, &["change", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, c) = change_of(a, &mut node, net)?;
    let s = script_of(a, &l.lib, "KpfStmtDispute", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, next) = tb::stmt_dispute(&l.lib, &live(&l, c, true)?, &s, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    show(&TObj::Change(next), &l.lib, None, net);
    done(a, "legacy change-dispute", &b, &keys, net, &mut node, &l.lib, &[Made::Obj(0, TObj::Change(next)), Made::Script(1, "KpfStmtDispute")])
}

/// `legacy change-lapse`: a disputed change nobody answered within the dispute period: the position again, both bonds back.
pub fn change_lapse_cmd(a: &Args) -> R<()> {
    only(a, &["change", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, c) = change_of(a, &mut node, net)?;
    let s = script_of(a, &l.lib, "KpfStmtDispute", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, again) = tb::stmt_lapse(&l.lib, &live(&l, c, true)?, &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("lapsed: the position again, and both bonds return");
    done(a, "legacy change-lapse", &b, &keys, net, &mut node, &l.lib, &[Made::Obj(0, TObj::ThinPosition(again)), Made::Script(1, "KpfStmtDispute")])
}

/// `legacy change-late`: the funder ends a statement that landed outside the position's max delay of its time, and has
/// half its bond (the other half is burned).
pub fn change_late_cmd(a: &Args) -> R<()> {
    only(a, &["change", "script"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, c) = change_of(a, &mut node, net)?;
    let s = script_of(a, &l.lib, "KpfStmtVoid", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let lc = live(&l, c, true)?;
    let (b, again) = tb::stmt_void(&l.lib, &lc, &s, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("ended as late: the position again; {}", crate::reserve_cmds::void_told(&c.as_stated(), lc.daa, &[]));
    done(a, "legacy change-late", &b, &keys, net, &mut node, &l.lib, &[Made::Obj(0, TObj::ThinPosition(again)), Made::Script(1, "KpfStmtVoid")])
}

/// `legacy take-answer`: a stated withdrawal (`--change`) is answered by the committee's prices for its time, read in the
/// citations of `--note1` (and `--note2` for a second leg). The
/// verdict is the rule's: within, the withdrawal is applied and the stater has its amount and its bond (and half of a
/// disputer's); not within, the position again, and half of the stater's bond to the funder. A statement nobody
/// disputed is answered the same way: at once.
pub fn take_answer_cmd(a: &Args) -> R<()> {
    only(a, &["change", "script", "note1", "note2"])?;
    let net = network(a)?;
    let mut node = connect(a)?;
    let (l, c) = change_of(a, &mut node, net)?;
    let tk = c.take;
    let two = c.position.x.legs[1].size > 0;
    let mut cites = vec![];
    let mut view = vec![];
    for flag in if two { vec!["note1", "note2"] } else { vec!["note1"] } {
        let (cited, commit) = cited_of(a.need(flag)?, node.as_mut().ok_or("--node URL: a citation is read at the node")?)?;
        view.push((cited.witness.block, commit));
        cites.push(cited);
    }
    kpf_protocol::verify::set_chain_view(view);
    let s = script_of(a, &l.lib, "KpfStmtAnswerWithdrawTwoLegs", &mut node, net)?;
    let first = copy_at(&l.lib, "KpfPriceCite", &mut node, net, &[])?;
    let copies = if two { vec![first.clone(), copy_at(&l.lib, "KpfPriceCite", &mut node, net, &[first.op])?] } else { vec![first] };
    let pairs: Vec<(&LibScript, &Cited)> = copies.iter().zip(&cites).collect();
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, within, after) = tb::answer_withdraw_two_legs(&l.lib, &live(&l, c, true)?, &s, &pairs, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let prices: Vec<String> = cites.iter().map(|x| fmt_kas(x.note.price as i128)).collect();
    if within {
        println!("answered: WITHIN the rule at the committee's prices {} of DAA {}: the withdrawal is applied, and the stater has its {} KAS and its bond", prices.join(" / "), c.t0, fmt_kas(tk.amount as i128));
    } else {
        println!("answered: NOT WITHIN the rule at the committee's prices {} of DAA {}: the position again; half of the stater's bond, {} KAS, to the funder", prices.join(" / "), c.t0, fmt_kas((c.bond / 2) as i128));
    }
    let mut made = vec![Made::Obj(0, TObj::ThinPosition(after)), Made::Script(1, "KpfStmtAnswerWithdrawTwoLegs"), Made::Script(2, "KpfPriceCite")];
    if two {
        made.push(Made::Script(3, "KpfPriceCite"));
    }
    done(a, "legacy take-answer", &b, &keys, net, &mut node, &l.lib, &made)
}
