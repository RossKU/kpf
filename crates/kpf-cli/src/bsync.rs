//! The Indexer of a bilateral registry (docs/LIVE-36.md, "Corrected after the first part"; docs/DESIGN-STEP3-OFFERED.md,
//! part B's departure A1): `registry sync --dir DIR --lib GENESIS-tx.json --registry REGISTRY-tx.json` of a library of
//! the 89 scripts and its registry of bilateral anchors (tag 28). The folder holds the files of the copies of the
//! library's scripts that stand (`DIR/scripts/`), of the registry's anchors, and of the bilateral objects under the
//! registry it rebuilt from the chain; what was spent goes to `DIR/spent/`, and what stands no more and whose spender was
//! not read to `DIR/gone/`. The matches it reads are trades (`DIR/trades.jsonl`, which `market candles` draws).
//!
//! The reading is the reserve-backed folder's (`xcmds::walk_apply`): the chain from the folder's cursor, as the reference
//! follows it (`follow.rs`; the store in `DIR/cursor.json`, with where every copy and anchor stood): what a
//! reorganization took out undone first (a file written goes to `DIR/undone/`, one spent comes back from `spent/`, a
//! trade's line is taken out); then one list of the node's outputs (the 89 scripts' addresses, the anchors', the
//! folder's objects'); where nothing moved, no transaction is fetched; else the transactions that moved them are walked
//! back from where they stand to where they stood, through the chain blocks that accepted them, and read in the chain's
//! order, what each did kept under its block. Every operation of the family spends a copy of one of the library's
//! scripts, so the copies' walk reaches each.
//!
//! What a transaction made is rebuilt and held to its output's script (`hash_spk`), never believed: from the arguments
//! its copies showed and the folder's objects it spent (`bwatch::candidates`), or from its arguments alone where they
//! show the whole object (an order or a note placed through an anchor, a match). An output under the registry's id that
//! nothing rebuilds is said, and no file is written of it.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use kaspa_consensus_core::tx::{ScriptPublicKey, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::{anchor_bilateral_hash, BilateralObj, BilateralOffer, BilateralOrder, BilateralTerms};
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::error::{from_hex, hex32, to_hex};
use kpf_protocol::network::{p2sh_address, Network};
use kpf_protocol::thin_artifacts as pinned;
use kpf_protocol::thin_build::hash_spk;
use kpf_protocol::thin_read::pushes;
use serde_json::{json, Value};

use crate::args::Args;
use crate::bilateral_cmds::{load, write_bilateral, Loaded, Made2};
use crate::bwatch::{candidates, match_made, num, spender_of, under_id};
use crate::cmds::{connect, e, network, R};
use crate::files::{read_json, write_json, ListedUtxo, ObjFile};
use crate::follow::{self, Store};
use crate::node::{chain_tx, ChainTx};
use crate::tcmds::{tx_file, N};
use crate::xcmds::{begin_at, budget_of, present, settled_said, standing_at};

/// Whether `--lib` is a library with the fourteen: a genesis that writes a copy of one of them under its id is read as
/// one (and held to the 89 exactly by `bilateral_lib_check` where it is opened), any other as the 75's; a bare id
/// (`--lib-unchecked`) by its registry, where that is one of bilateral anchors of it.
pub(crate) fn is_bilateral(a: &Args) -> R<bool> {
    let v = a.need("lib")?;
    if v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()) {
        let lib = hex32(v).map_err(e)?;
        return Ok(a.get("registry").and_then(|r| tx_file(r).ok()).is_some_and(|r| tb::bilateral_registry_check(&r, &lib).is_ok()));
    }
    let tx = tx_file(v)?;
    let fourteen: Vec<ScriptPublicKey> = kpf_protocol::bilateral_artifacts::BILATERAL.iter().filter_map(|n| tb::bilateral_script_spk(n).ok()).collect();
    Ok(tx.outputs.iter().any(|o| o.covenant.is_some() && fourteen.contains(&o.script_public_key)))
}

/// The folder of a bilateral registry: the files of its objects that stand (anchors among them), and the terms learnt.
struct Folder {
    dir: PathBuf,
    lib: [u8; 32],
    id: [u8; 32],
    net: Network,
    items: Vec<(PathBuf, Loaded)>,
    terms: Vec<BilateralTerms>,
}

impl Folder {
    fn open(a: &Args, net: Network) -> R<Folder> {
        let lib = crate::bilateral_cmds::lib_of(a)?;
        let path = a.need("registry")?;
        let id = tb::bilateral_registry_check(&tx_file(path)?, &lib).map_err(|x| format!("{path}: {x}"))?;
        let dir = PathBuf::from(a.need("dir")?);
        for sub in ["spent", "gone", "scripts", "terms"] {
            std::fs::create_dir_all(dir.join(sub)).map_err(e)?;
        }
        let mut f = Folder { dir, lib, id, net, items: vec![], terms: vec![] };
        f.reload();
        Ok(f)
    }

    /// Reads the folder again: its bilateral objects of this library under this registry, and the terms it keeps.
    fn reload(&mut self) {
        self.items.clear();
        let rid = Hash::from_bytes(self.id);
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&self.dir).map(|rd| rd.flatten().map(|x| x.path()).filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "json")).collect()).unwrap_or_default();
        paths.sort();
        for p in paths {
            let s = p.display().to_string();
            if read_json(&s).ok().and_then(|v| v.get("bilateral").cloned()).is_none() {
                continue;
            }
            let Ok(l) = load(&s, &mut None, self.net) else { continue };
            if l.lib == self.lib && l.f.covenant_id == rid {
                if let Some(t) = l.v.get("template").and_then(Value::as_str).and_then(|h| from_hex(h).ok()).and_then(|b| BilateralTerms::from_bytes(&b).ok()) {
                    self.learn(t);
                }
                self.items.push((p, l));
            }
        }
        if let Ok(rd) = std::fs::read_dir(self.dir.join("terms")) {
            for x in rd.flatten() {
                let t = x.path().to_str().and_then(|p| read_json(p).ok()).and_then(|v| v.get("terms").and_then(Value::as_str).and_then(|h| from_hex(h).ok())).and_then(|b| BilateralTerms::from_bytes(&b).ok());
                if let Some(t) = t {
                    self.learn(t);
                }
            }
        }
    }

    fn learn(&mut self, t: BilateralTerms) {
        if !self.terms.contains(&t) {
            self.terms.push(t);
        }
    }

    /// Terms learnt are kept in `DIR/terms/` (an order's file carries its terms where they are known).
    fn keep_terms(&mut self, t: BilateralTerms) -> R<()> {
        if !self.terms.contains(&t) {
            let h = to_hex(&t.hash());
            write_json(&self.dir.join("terms").join(format!("{}.json", &h[..16])), &json!({ "format": "kpf-bilateral-terms/1", "hash": h, "terms": to_hex(&t.bytes()) }))?;
            self.terms.push(t);
        }
        Ok(())
    }

    /// What one list asks: the library's 89 scripts, the registry's anchors and the folder's objects; sorted, each once.
    fn addresses(&self) -> Vec<String> {
        let mut v: Vec<String> = tb::bilateral_lib_names().into_iter().filter_map(|n| tb::code_of(n).ok().map(|c| p2sh_address(c, self.net))).collect();
        v.push(p2sh_address(&pinned::kit().object(&self.lib, &anchor_bilateral_hash()), self.net));
        v.extend(self.items.iter().map(|(_, l)| p2sh_address(&l.f.redeem, self.net)));
        v.sort();
        v.dedup();
        v
    }
}

/// What the node lists this moment: the copies of the library's scripts by name, the registry's anchors, where they
/// stand, and the list.
struct Seen {
    list: Vec<ListedUtxo>,
    copies: Vec<(&'static str, ListedUtxo)>,
    anchors: Vec<ListedUtxo>,
    stand: HashSet<TransactionOutpoint>,
    asked: HashSet<String>,
}

fn look(node: &mut N, f: &Folder) -> R<Seen> {
    let n = node.as_mut().ok_or("--node URL is needed")?;
    let asked = f.addresses();
    let list = n.utxos(&asked)?;
    let (lib_id, rid) = (Hash::from_bytes(f.lib), Hash::from_bytes(f.id));
    let names: Vec<(&'static str, ScriptPublicKey)> = tb::bilateral_lib_names().into_iter().filter_map(|x| tb::bilateral_script_spk(x).ok().map(|s| (x, s))).collect();
    let anchor = tb::anchor_bilateral_spk(&f.lib);
    let (mut copies, mut anchors, mut stand) = (vec![], vec![], HashSet::new());
    for u in &list {
        let Some(spk) = &u.spk else { continue };
        if u.covenant_id == Some(lib_id) {
            if let Some((name, _)) = names.iter().find(|(_, s)| s == spk) {
                copies.push((*name, u.clone()));
                stand.insert(u.op);
            }
        } else if u.covenant_id == Some(rid) && *spk == anchor {
            anchors.push(u.clone());
            stand.insert(u.op);
        }
    }
    Ok(Seen { list, copies, anchors, stand, asked: asked.into_iter().collect() })
}

/// What a reading cost and found.
#[derive(Default)]
struct Count {
    calls: usize,
    ids: usize,
    fetched: usize,
    lost: usize,
}

/// The transactions that moved the library's copies and the registry's anchors from where they `stood` to where they
/// `stand`, through the store's map of the chain read (`Store::map`), in the chain's order (as `xcmds::walk_apply` walks
/// a registry of the 75), each with the chain block that accepted it: a copy or an anchor at a new outpoint names the
/// transaction that wrote it, and what that one spent of them the one before; the walk ends at an outpoint that stood.
/// An outpoint is followed past its transaction only where that wrote, at its index, a copy of the 89 under the
/// library's id or an anchor under the registry's.
fn walk(node: &mut N, f: &Folder, st: &Store, stood: &HashSet<TransactionOutpoint>, stand: &HashSet<TransactionOutpoint>, c: &mut Count) -> R<Vec<(String, ChainTx)>> {
    let n = node.as_mut().ok_or("reading the chain needs --node URL")?;
    let place = st.map();
    c.ids = place.len();
    let codes: Vec<&[u8]> = tb::bilateral_lib_names().into_iter().filter_map(|x| tb::code_of(x).ok()).collect();
    let spks: Vec<ScriptPublicKey> = tb::bilateral_lib_names().into_iter().filter_map(|x| tb::bilateral_script_spk(x).ok()).collect();
    let anchor_code = pinned::kit().object(&f.lib, &anchor_bilateral_hash());
    let anchor_spk = tb::anchor_bilateral_spk(&f.lib);
    let true_one = |t: &ChainTx, index: u32| {
        t.tx.outputs.get(index as usize).is_some_and(|o| {
            let id = o.covenant.map(|c| c.covenant_id.as_bytes());
            (id == Some(f.lib) && spks.contains(&o.script_public_key)) || (id == Some(f.id) && o.script_public_key == anchor_spk)
        })
    };
    let mut queue: Vec<TransactionOutpoint> = stand.difference(stood).copied().collect();
    let mut done = HashSet::new();
    let mut got: BTreeMap<usize, (String, ChainTx)> = BTreeMap::new();
    let mut heads: HashMap<String, (u64, Vec<String>)> = HashMap::new();
    let mut bodies: HashMap<String, Vec<Value>> = HashMap::new();
    while let Some(op) = queue.pop() {
        if !done.insert(op) {
            continue;
        }
        let want = op.transaction_id.to_string();
        let Some((k, acc)) = place.get(&want).cloned() else {
            c.lost += 1;
            continue;
        };
        if !heads.contains_key(&acc) {
            let (b, _) = n.block(&acc, false)?;
            c.calls += 1;
            let daa = b.get("header").and_then(|h| h.get("daaScore")).and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))).ok_or("a chain block without its DAA score")?;
            let list = |key: &str| b.get("verboseData").and_then(|v| v.get(key)).and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect::<Vec<_>>()).unwrap_or_default();
            heads.insert(acc.clone(), (daa, [list("mergeSetBluesHashes"), list("mergeSetRedsHashes")].concat()));
        }
        let (daa, merged) = heads[&acc].clone();
        let mut found = None;
        for h in &merged {
            if !bodies.contains_key(h) {
                let (b, _) = n.block(h, true)?;
                c.calls += 1;
                bodies.insert(h.clone(), b.get("transactions").and_then(Value::as_array).cloned().unwrap_or_default());
            }
            if let Some(t) = bodies[h].iter().find(|t| t.get("verboseData").and_then(|v| v.get("transactionId")).and_then(Value::as_str) == Some(want.as_str())) {
                found = Some(chain_tx(t, daa)?);
                break;
            }
        }
        // (Held to what was asked for: a transaction is its id.)
        let Some(t) = found.filter(|t| t.tx.id() == op.transaction_id) else {
            c.lost += 1;
            continue;
        };
        c.fetched += 1;
        if !true_one(&t, op.index) {
            continue;
        }
        for i in &t.tx.inputs {
            let last = pushes(&i.signature_script).and_then(|p| p.last().cloned());
            let of_ours = last.as_ref().is_some_and(|l| codes.iter().any(|c| *c == &l[..]) || *l == anchor_code);
            if of_ours && !stood.contains(&i.previous_outpoint) {
                queue.push(i.previous_outpoint);
            }
        }
        got.insert(k, (acc, t));
    }
    Ok(got.into_values().collect())
}

/// An order placed through an anchor, from `KpfOrderPlace.place`'s arguments (`bilateral_build::order_fields`): the
/// terms' hash, the owner, the direction and the nine numbers.
fn order_placed(p: &[Vec<u8>]) -> Option<BilateralOrder> {
    if p.len() < 14 {
        return None;
    }
    let n = |j: usize| num(&p[j]);
    Some(BilateralOrder { tpl: <[u8; 32]>::try_from(&p[3][..]).ok()?, owner: <[u8; 32]>::try_from(&p[4][..]).ok()?, direction: n(5)?, left: n(6)?, price: n(7)?, margin: n(8)?, tip: n(9)?, counter_margin: n(10)?, margin_cap: n(11)?, min_fill: n(12)?, expiry: n(13)? })
}

/// A note placed through an anchor, from `KpfOfferPlaceBilateral.place`'s arguments (`offer_fields`).
fn note_placed(p: &[Vec<u8>]) -> Option<BilateralOffer> {
    if p.len() < 11 {
        return None;
    }
    let n = |j: usize| num(&p[j]);
    Some(BilateralOffer { h: <[u8; 32]>::try_from(&p[3][..]).ok()?, key: <[u8; 32]>::try_from(&p[4][..]).ok()?, side: n(5)?, base: n(6)?, price: n(7)?, gift: n(8)?, to: <[u8; 32]>::try_from(&p[9][..]).ok()?, expiry: n(10)? })
}

/// One transaction of the chain read into the folder: what it made under the registry, each rebuilt and held to its
/// output's script, written (its landing the chain's); what it spent of the folder to `spent/`; a match a trade.
/// Returns a line for the log, where it touched the registry.
fn apply(f: &mut Folder, t: &ChainTx) -> R<Option<String>> {
    let tx = &t.tx;
    let under = under_id(tx, &Hash::from_bytes(f.id));
    let spent: Vec<usize> = f.items.iter().enumerate().filter(|(_, (_, l))| tx.inputs.iter().any(|i| i.previous_outpoint == l.f.op)).map(|(k, _)| k).collect();
    if under.is_empty() && spent.is_empty() {
        return Ok(None);
    }
    let mut cands: Vec<BilateralObj> = vec![BilateralObj::Anchor];
    let mut names: Vec<&'static str> = vec![];
    let mut matches: Vec<(BilateralTerms, i64, i64)> = vec![];
    let mut why: Vec<String> = vec![];
    // (What the arguments alone show whole: an order or a note placed, a match.)
    for i in &tx.inputs {
        let Some((name, p)) = spender_of(tx, &i.previous_outpoint) else { continue };
        if !names.contains(&name) {
            names.push(name);
        }
        match name {
            "KpfOrderPlace" => cands.extend(order_placed(&p).map(BilateralObj::Order)),
            "KpfOfferPlaceBilateral" => cands.extend(note_placed(&p).map(BilateralObj::Offer)),
            "KpfOrderMatch" => {
                // (Both orders' inputs are named by the one copy: read once.)
                if let Some((tpl, v)) = match_made(&p).filter(|(_, v)| !cands.contains(&v[0])) {
                    matches.push((tpl, num(&p[22]).unwrap_or(0), num(&p[23]).unwrap_or(0)));
                    cands.extend(v);
                }
            }
            _ => {}
        }
    }
    // (What the folder's objects it spent and the arguments of their copies show.)
    let others: Vec<&Loaded> = f.items.iter().map(|(_, l)| l).collect();
    for k in &spent {
        match candidates(tx, &f.items[*k].1, &others) {
            Ok((_, v)) => cands.extend(v),
            Err(x) => why.push(format!("{}: {x}", f.items[*k].0.display())),
        }
    }
    let mut made: Vec<(usize, BilateralObj)> = vec![];
    let mut unread: Vec<usize> = vec![];
    for i in &under {
        match cands.iter().find(|c| tx.outputs[*i].script_public_key == hash_spk(&f.lib, &c.hash())) {
            Some(c) => made.push((*i, c.clone())),
            None => unread.push(*i),
        }
    }
    for (tpl, _, _) in &matches {
        f.keep_terms(*tpl)?;
    }
    let terms = f.terms.clone();
    let m2: Vec<Made2> = made.iter().map(|(i, o)| Made2::Obj(*i, o.clone(), if let BilateralObj::Order(x) = o { terms.iter().find(|t| t.hash() == x.tpl).copied() } else { None })).collect();
    let paths = write_bilateral(tx, &m2, &f.lib, f.net, &f.dir)?;
    // (The landing is the chain's: the DAA score of the block that accepted it.)
    for p in &paths {
        if let Ok(mut v) = read_json(p) {
            v["daa"] = json!(t.daa);
            write_json(Path::new(p), &v)?;
        }
    }
    let mut ks = spent.clone();
    ks.sort_unstable();
    for k in ks.into_iter().rev() {
        let (p, _) = f.items.remove(k);
        if let Some(name) = p.file_name() {
            let _ = std::fs::rename(&p, f.dir.join("spent").join(name));
        }
    }
    for p in &paths {
        if let Ok(l) = load(p, &mut None, f.net) {
            f.items.retain(|(_, x)| x.f.op != l.f.op);
            f.items.push((PathBuf::from(p), l));
        }
    }
    // (A match is a trade, at its price, of its units: of each position it made.)
    for (tpl, units, price) in &matches {
        if made.iter().any(|(_, o)| matches!(o, BilateralObj::Position(x) if x.legs.len() == 1 && x.legs[0].market == tpl.market)) {
            use std::io::Write;
            let line = json!({ "daa": t.daa, "txid": tx.id().to_string(), "market": to_hex(&tpl.market), "price": price.to_string(), "units": units, "scale": tpl.scale, "side": "match", "kind": "match" });
            let mut out = std::fs::OpenOptions::new().create(true).append(true).open(f.dir.join("trades.jsonl")).map_err(e)?;
            writeln!(out, "{line}").map_err(e)?;
        }
    }
    let kinds: Vec<&str> = made.iter().map(|(_, o)| o.kind()).collect();
    let mut line = format!("  {} {}: made [{}]", &tx.id().to_string()[..8], names.join(" + "), kinds.join(", "));
    if !unread.is_empty() {
        line.push_str(&format!("; NOT rebuilt: output(s) {unread:?} under the registry (whoever holds their files has them{})", if why.is_empty() { String::new() } else { format!("; {}", why.join("; ")) }));
    }
    Ok(Some(line))
}

/// The copies and the anchors as the list shows them, in their files (`DIR/scripts/`, the folder); the landing of each
/// object of the folder that the list shows; and, where the chain was read to the present (`whole`), an object that was
/// listed, landed, stands no more and whose spender was not read, to `DIR/gone/`. Returns how many went there.
fn keep_listed(f: &mut Folder, seen: &Seen, listed_before: &HashSet<TransactionOutpoint>, whole: bool) -> R<usize> {
    let file = |u: &ListedUtxo, redeem: Vec<u8>| ObjFile { op: u.op, amount: u.amount, daa: Some(u.daa), covenant_id: u.covenant_id.unwrap_or_default(), redeem }.to_json(f.net);
    let name_of = |u: &ListedUtxo, kind: &str| format!("{}-out{}-{kind}.json", &u.op.transaction_id.to_string()[..8], u.op.index);
    // The copies: one file each, none of a copy that stands no more.
    let scripts = f.dir.join("scripts");
    let want: HashSet<String> = seen.copies.iter().map(|(n, u)| name_of(u, &format!("script-{n}"))).collect();
    for x in std::fs::read_dir(&scripts).map_err(e)?.flatten() {
        if x.file_name().to_str().is_some_and(|n| !want.contains(n)) {
            let _ = std::fs::remove_file(x.path());
        }
    }
    for (n, u) in &seen.copies {
        let p = scripts.join(name_of(u, &format!("script-{n}")));
        if !p.exists() {
            let mut v = file(u, tb::code_of(n).map_err(e)?.to_vec());
            v["kind"] = Value::from("library script");
            v["script"] = Value::from(*n);
            v["library"] = Value::from(to_hex(&f.lib));
            write_json(&p, &v)?;
        }
    }
    // The anchors that stand.
    for u in &seen.anchors {
        if f.items.iter().any(|(_, l)| l.f.op == u.op) {
            continue;
        }
        let mut v = file(u, pinned::kit().object(&f.lib, &anchor_bilateral_hash()));
        v["kind"] = Value::from(BilateralObj::Anchor.kind());
        v["bilateral"] = Value::from(to_hex(&BilateralObj::Anchor.encode()));
        v["library"] = Value::from(to_hex(&f.lib));
        v["state"] = Value::from(format!("{:?}", BilateralObj::Anchor));
        write_json(&f.dir.join(name_of(u, "bilateral-anchor")), &v)?;
    }
    // The objects: their landing, or gone.
    let at: HashMap<TransactionOutpoint, u64> = seen.list.iter().map(|u| (u.op, u.daa)).collect();
    let mut gone = 0;
    for (p, l) in &f.items {
        let s = p.display().to_string();
        match at.get(&l.f.op) {
            Some(d) if l.f.daa != Some(*d) => {
                if let Ok(mut v) = read_json(&s) {
                    v["daa"] = json!(d);
                    write_json(p, &v)?;
                }
            }
            Some(_) => {}
            None if whole && l.f.daa.is_some() && listed_before.contains(&l.f.op) && seen.asked.contains(&p2sh_address(&l.f.redeem, f.net)) => {
                if let Some(name) = p.file_name() {
                    let _ = std::fs::rename(p, f.dir.join("gone").join(name));
                    gone += 1;
                }
            }
            None => {}
        }
    }
    Ok(gone)
}

/// `registry sync` of a bilateral registry, returning the addresses its folder lists now (what a loop that listens watches
/// for it). The present is asked once (two small calls), the chain read from the folder's cursor as the reference follows
/// it (`follow.rs`: what a reorganization took out undone first), the list once (after the chain: review T37-4); the
/// transactions only where a copy or an anchor moved. Where the chain is not read to the node's present within the
/// reading's budget, nothing past the cursor is applied, nothing is taken for gone, and `xcmds::SYNC_SHORT` says so.
pub(crate) fn sync_read(a: &Args) -> R<BTreeSet<String>> {
    for flag in ["market1", "dispute-daa", "bond-bps", "exit-daa", "only"] {
        if a.has(flag) {
            return Err(format!("--{flag} is of a reserve-backed registry's folder: a bilateral registry's folder learns its terms from the matches it reads"));
        }
    }
    let net = network(a)?;
    let mut node = connect(a)?;
    if node.is_none() {
        return Err("registry sync reads the chain: give --node URL".into());
    }
    if let Some(from) = a.get("begin-from") {
        crate::xcmds::begin_from(a.need("dir")?, from)?;
    }
    let mut f = Folder::open(a, net)?;
    let (daa, now) = present(&mut node)?;
    let before = standing_at(a, &now, &f.dir)?;
    let listed_before: HashSet<TransactionOutpoint> = f.items.iter().map(|(_, l)| l.f.op).collect();
    let (mut st, seen, whole) = match before {
        None => {
            // The place first, then the list: what the list shows is then never older than the place.
            let seen = look(&mut node, &f)?;
            println!("the folder's reading of the chain begins this moment (DAA {daa}): what entered the registry before it is known from files only (those of this machine's commands, and those given: put them in {})", f.dir.display());
            (begin_at(&f.dir, &now, daa, &seen.stand), seen, true)
        }
        Some(mut st) => {
            let mut stood = st.ops("stood");
            let n = node.as_mut().ok_or("--node URL is needed")?;
            let r = follow::read(n, &mut st, &f.dir, &budget_of(a), &mut stood, daa);
            for l in r.undone_lines() {
                println!("{l}");
            }
            if r.removed > 0 || r.rewound > 0 {
                println!("the chain: {}", r.said());
            }
            if let Some(follow::Stop::Gap(g)) = &r.stop {
                return Err(follow::gap_said(g, &format!("the folder {}", f.dir.display())));
            }
            f.reload();
            let seen = look(&mut node, &f)?;
            if !r.reached {
                st.set_ops("stood", &stood);
                crate::xcmds::SYNC_SHORT.with(|x| x.set(true));
                let why = match &r.stop {
                    Some(follow::Stop::Retry(x)) => format!("{}; the node: {x}", r.said()),
                    _ => r.said(),
                };
                println!("read {why}, short of the node's present (DAA {daa}): nothing past the cursor is applied, and the rest is read next time from the last block read");
                (st, seen, false)
            } else {
                if seen.stand.difference(&stood).next().is_none() {
                    println!("nothing moved in the registry since the last reading (every copy of a script and every anchor stands where it stood): no transaction fetched ({} of the chain)", r.said());
                } else {
                    let mut c = Count { calls: r.answers, ..Count::default() };
                    let txs = walk(&mut node, &f, &st, &stood, &seen.stand, &mut c)?;
                    let mut lines = 0;
                    for (acc, t) in &txs {
                        let shot = follow::Shot::of(&f.dir);
                        if let Some(l) = apply(&mut f, t)? {
                            println!("{l}");
                            lines += 1;
                        }
                        st.record(acc, follow::act_since(&f.dir, &shot, &t.tx, t.daa));
                    }
                    let lost = if c.lost > 0 { format!("; WARNING: {} transactions of the library are older than the span read: what they made is known from files only", c.lost) } else { String::new() };
                    println!("read to DAA {daa}: {} calls: the ids of {} transactions of the chain, {} of the library fetched, {lines} of this registry{lost}", c.calls, c.ids, c.fetched);
                }
                st.walked_all(daa);
                st.rest.insert("blue".into(), json!(now.blue));
                (st, seen, true)
            }
        }
    };
    let gone = keep_listed(&mut f, &seen, &listed_before, whole)?;
    if gone > 0 {
        println!("{gone} object(s) of the folder stand no more and what spent them was not read: moved to {} (whoever holds the files of what followed has them)", f.dir.join("gone").display());
    }
    if whole {
        st.set_ops("stood", &seen.stand);
    }
    st.save()?;
    f.reload();
    let count = |k: &str| f.items.iter().filter(|(_, l)| l.obj.kind() == k).count();
    let landed: Vec<Option<u64>> = f.items.iter().map(|(_, l)| l.f.daa).collect();
    println!(
        "{}: the bilateral registry's folder: {} position(s), {} order(s), {} statement(s), {} disputed, {} offered side(s), {} anchor(s); {}; {} copies of the library's scripts (in {})",
        f.dir.display(),
        count("bilateral position"),
        count("bilateral order"),
        count("bilateral statement"),
        count("disputed bilateral statement"),
        count("offered side"),
        count("bilateral anchor"),
        settled_said(&landed, daa),
        seen.copies.len(),
        f.dir.join("scripts").display()
    );
    Ok(f.addresses().into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_consensus_core::tx::{CovenantBinding, TransactionOutput};
    use kpf_protocol::thin_build::Payer;
    use kpf_protocol::tx::{KeyUtxo, MIN_FEE_RATE};

    /// (c) of the brief: a genesis of the 89 and one output more under its id is read as a library with the fourteen,
    /// and held to the 89 exactly: refused with the words the 75's check says, at that output; one of the 75 and a
    /// stranger is still the 75's, and refused there.
    #[test]
    fn a_library_of_the_89_is_held_to_the_89_exactly() {
        let key = [0x31u8; 32];
        let funds = [KeyUtxo { outpoint: TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes([7; 32]), index: 0 }, amount: 2_000_000_000_000, daa: 1, key }];
        let (g, _) = tb::bilateral_lib_genesis(1, 900_000_000, None, Payer { funds: &funds, change_to: key, rate: MIN_FEE_RATE }).expect("a genesis");
        assert!(tb::bilateral_lib_check(&g.tx).is_ok());
        let mut bad = g.tx.clone();
        let cov = bad.outputs[1].covenant.expect("bound");
        bad.outputs.push(TransactionOutput { value: 1_000, script_public_key: kpf_protocol::tx::p2pk_spk(&key), covenant: Some(CovenantBinding { authorizing_input: cov.authorizing_input, covenant_id: cov.covenant_id }) });
        let dir = std::env::temp_dir().join(format!("kpf-bsync-89-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let file = dir.join("bad-tx.json");
        write_json(&file, &json!({ "transaction": kpf_protocol::tx::rpc_json(&bad) })).expect("written");
        let mut a = Args::default();
        a.set("lib", &file.display().to_string());
        assert!(is_bilateral(&a).expect("read"), "read as a library with the fourteen");
        let err = crate::bilateral_cmds::lib_of(&a).expect_err("refused");
        assert!(err.contains(&format!("REFUSED: output {} under the library's id is not one of the family's scripts", bad.outputs.len() - 1)), "{err}");
        // The 75's and a stranger: not the 89's, and the 75's check refuses it at the stranger.
        let (g75, _) = kpf_protocol::thin_build::lib_genesis_for(1, 900_000_000, None, Payer { funds: &funds, change_to: key, rate: MIN_FEE_RATE }).expect("a genesis");
        let mut bad75 = g75.tx.clone();
        let cov = bad75.outputs[1].covenant.expect("bound");
        bad75.outputs.push(TransactionOutput { value: 1_000, script_public_key: kpf_protocol::tx::p2pk_spk(&key), covenant: Some(cov) });
        write_json(&file, &json!({ "transaction": kpf_protocol::tx::rpc_json(&bad75) })).expect("written");
        assert!(!is_bilateral(&a).expect("read"), "the 75's");
        let err = crate::tcmds::lib_of(&a).expect_err("refused");
        assert!(err.contains(&format!("REFUSED: output {} under the library's id is not one of the family's scripts", bad75.outputs.len() - 1)), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
