//! A TEST TOOL FOR ONE'S OWN POSITIONS, testnet-10 only: it writes the false transactions the tool `kpf` refuses to
//! build, so that a live run can show that the loops answer them and that the scripts refuse them (live run 62).
//!
//! - It never sends. It writes files; what is done with them is the run's.
//! - It refuses every network but testnet-10, and a node of another.
//! - It refuses a position or a reserve that names a key other than the run's own: every key at a side must be one of
//!   the key files in the folder `--own` (read as the command line reads them; none is copied, and none is printed).
//! - It is a cargo example: no command of `kpf` and no release binary of it holds this code.
//!
//! `cargo build --release -p kpf-cli --example liar`, then `liar VERB --funder KEY --own FOLDER --out-dir DIR ...`:
//!
//! - `false-end --position P --side a|b --price X --t0 T --shift KAS`: the close of a side at a true price, which pays
//!   the stater KAS more than its due and the other side as much less.
//! - `forged-root --position P --side a|b --amount KAS --price X --t0 T --leg-byte N --value B`: a true withdrawal, but
//!   that the root it writes is of a leg whose byte N is B.
//! - `out-forged --long P --short Q --statement S --leg-byte N --value B`: the out over the position that withdrawal
//!   left. Of P and Q, the one S was stated on is read from S.
//! - `vault-root --position P --victim V --side a|b --price X --token-price Y --t0 T [--step]`: a withdrawal of the
//!   side with tokens (with `--step`, a step of it by the other side), whose root names V's vault leg.
//! - `false-ask --position P --side a|b --price X --t0 T --asked SOMPI`: a close whose note asks SOMPI of the reserve.
//! - `back-early --reserve R`: the second step of `reserve back` before its wait is over.
//! - `partial-offer --position P --side a|b --price KAS`: a file for `key sign`: a sale of the side at that price.
//! - `partial-close --position P --side a|b --price X --t0 T`: a file for `key sign`: a statement of the side's close.
//! - `option-all --series S [--units N] [--premium KAS]`: numbers of an option whose writer's whole liquidation shows
//!   neither proof (`KpfBiRiskOptionAll`), as shell variables; `--out FILE` writes them. No key, no transaction.
//!
//! A copy of a script, an anchor and the coins are found at `--node URL`; without one they are given (`--script
//! FILE[,FILE]`, `--anchor FILE`, `--funding FILE`, `--daa N`, and for `out-forged` `--applied TX --applied-daa N`).
//! What the engine refuses is written only with `--even-refused`, and is said to be refused.
#![allow(dead_code)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use kaspa_consensus_core::mass::ComputeBudget;
use kaspa_consensus_core::tx::{Transaction, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_cli::args::{fmt_kas, kas};
use kpf_cli::files::{funding_utxos, parse_utxos, read_json, write_json, ListedUtxo, ObjFile};
use kpf_cli::node::{Node, WsTransport};
use kpf_protocol::bilateral::{Bilateral, BilateralObj, BilateralOrder};
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::committee::blake2b;
use kpf_protocol::cross::{SIDE_A, SIDE_B};
use kpf_protocol::either::{Either, EitherNote, EitherObj, CALLED};
use kpf_protocol::either_build as eb;
use kpf_protocol::error::{from_hex, hex32, to_hex};
use kpf_protocol::network::{p2pk_address, p2sh_address, Network};
use kpf_protocol::option_stmt::{end_judged, search_proof, KIND_LIQUIDATE};
use kpf_protocol::options::{option_match, OptionBilateral, Series};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::sort;
use kpf_protocol::thin::{leg_bytes, Outs, Statement, KIND_POSITION_CLOSE, KIND_POSITION_WITHDRAW};
use kpf_protocol::thin_artifacts::kit;
use kpf_protocol::thin_build::{self as thb, hash_spk, LibScript, Payer};
use kpf_protocol::token::{TokenObj, TokenPosition};
use kpf_protocol::tx::{bv, KeySet, KeyUtxo, MIN_FEE_RATE};
use kpf_protocol::verify::{run_inputs, verify, Meter};
use serde_json::{json, Value};

type R<T> = Result<T, String>;
const KAS: i64 = 100_000_000;
const NET: Network = Network::Testnet10;

fn e(x: impl std::fmt::Display) -> String {
    x.to_string()
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if let Err(x) = run(&argv) {
        eprintln!("error: {}", san(&x));
        std::process::exit(1);
    }
}

/// `s` with no 64 hex digits in a row and no address.
pub fn san(s: &str) -> String {
    let (mut out, mut run) = (String::new(), String::new());
    let end = |run: &mut String, out: &mut String| {
        out.push_str(if run.len() >= 64 { "<hex>" } else { run.as_str() });
        run.clear();
    };
    for c in s.chars() {
        if c.is_ascii_hexdigit() {
            run.push(c);
        } else {
            end(&mut run, &mut out);
            out.push(c);
        }
    }
    end(&mut run, &mut out);
    out.split_inclusive(char::is_whitespace).map(|w| if let Some(i) = w.find("kaspatest:") { format!("{}<addr> ", &w[..i]) } else { w.to_string() }).collect()
}

fn say(s: impl AsRef<str>) {
    println!("{}", san(s.as_ref()));
}

struct Ctx {
    f: HashMap<String, String>,
    node: Option<Node<WsTransport>>,
    /// The node's DAA score, or `--daa`.
    now: Option<u64>,
    funder: [u8; 32],
    keys: KeySet,
    own: Vec<[u8; 32]>,
    coins: Vec<KeyUtxo>,
}

/// An object's file: its output (as the node has it, where asked) and its library.
struct Got {
    f: ObjFile,
    lib: [u8; 32],
    v: Value,
}

impl Got {
    fn live<T>(&self, s: T) -> OLive<T> {
        OLive { s, value: self.f.amount, id: Some(self.f.covenant_id), op: self.f.op, daa: self.f.daa.unwrap_or(0) }
    }
}

const VERBS: [&str; 9] = ["false-end", "forged-root", "out-forged", "vault-root", "false-ask", "back-early", "partial-offer", "partial-close", "option-all"];
const FLAGS: [&str; 30] = [
    "network", "node", "own", "funder", "funding", "out-dir", "daa", "fee-rate", "script", "position", "side", "price", "t0", "shift", "amount", "leg-byte", "value", "long", "short", "statement", "applied", "applied-daa", "victim",
    "token-price", "asked", "reserve", "anchor", "series", "units", "premium",
];

/// Runs one command line; the files it wrote.
pub fn run(argv: &[String]) -> R<Vec<PathBuf>> {
    let verb = argv.first().map(String::as_str).unwrap_or("");
    if !VERBS.contains(&verb) {
        return Err(format!("a test tool for one's own positions on testnet-10, which never sends. Give one of: {}", VERBS.join(", ")));
    }
    let mut f = HashMap::new();
    let mut it = argv[1..].iter();
    while let Some(a) = it.next() {
        let k = a.strip_prefix("--").ok_or_else(|| format!("`{a}` is no flag"))?;
        let v = match k {
            "even-refused" | "step" => String::new(),
            k if FLAGS.contains(&k) || k == "out" => it.next().ok_or_else(|| format!("--{k} needs a value"))?.clone(),
            _ => return Err(format!("--{k} is no flag of this program")),
        };
        if f.insert(k.to_string(), v).is_some() {
            return Err(format!("--{k} is given twice"));
        }
    }
    // (Before a key, a file or a node is touched.)
    if f.get("network").is_some_and(|n| n != "testnet-10") {
        return Err("REFUSED: this program writes for testnet-10 alone".into());
    }
    if verb == "option-all" {
        return option_all(&f);
    }
    let node = match f.get("node") {
        Some(u) => {
            kpf_cli::node::check_url(u)?;
            Some(Node::new(WsTransport::connect(u)?))
        }
        None => None,
    };
    let own_dir = f.get("own").ok_or("give --own FOLDER: the key files of the run's own keys. A position that names another's key is refused")?;
    let own: Vec<[u8; 32]> = std::fs::read_dir(own_dir).map_err(|x| format!("{own_dir}: {x}"))?.flatten().map(|d| d.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).filter_map(|p| kpf_cli::keys::load(&p).ok()).map(|k| k.public).collect();
    let k = kpf_cli::keys::load(Path::new(f.get("funder").ok_or("give --funder KEY")?))?;
    let mut keys = KeySet::new();
    keys.add_secret(&k.secret).map_err(e)?;
    let mut c = Ctx { f, node, now: None, funder: k.public, keys, own, coins: vec![] };
    c.now = match c.node.as_mut() {
        // (`check_network` refuses a node of any other network; mainnet and the other testnets among them.)
        Some(n) => Some(n.check_network()?),
        None => c.opt_int("daa")?.map(|d| d as u64),
    };
    c.coins = c.funding()?;
    match verb {
        "false-end" => false_end(&mut c),
        "forged-root" => forged_root(&mut c),
        "out-forged" => out_forged(&mut c),
        "vault-root" => vault_root(&mut c),
        "false-ask" => false_ask(&mut c),
        "back-early" => back_early(&mut c),
        "partial-offer" => partial_offer(&mut c),
        _ => partial_close(&mut c),
    }
}

impl Ctx {
    fn need(&self, k: &str) -> R<&str> {
        self.f.get(k).map(String::as_str).ok_or_else(|| format!("give --{k}"))
    }
    fn opt_int(&self, k: &str) -> R<Option<i64>> {
        self.f.get(k).map(|v| v.parse().map_err(|_| format!("--{k} is no whole number"))).transpose()
    }
    fn int(&self, k: &str) -> R<i64> {
        self.opt_int(k)?.ok_or_else(|| format!("give --{k}"))
    }
    fn kas(&self, k: &str) -> R<i64> {
        kas(self.need(k)?).map_err(|x| format!("--{k}: {x}"))
    }
    fn side(&self) -> R<i64> {
        match self.need("side")? {
            "a" => Ok(SIDE_A),
            "b" => Ok(SIDE_B),
            _ => Err("--side is a or b".into()),
        }
    }
    fn t0(&self) -> R<i64> {
        let t = self.int("t0")?;
        if t % 100 != 0 {
            return Err("--t0 is a time of the grid, a multiple of 100".into());
        }
        Ok(t)
    }
    fn now(&self) -> R<u64> {
        self.now.ok_or_else(|| "give --node URL or --daa N".into())
    }
    fn pay(&self) -> R<Payer<'_>> {
        Ok(Payer { funds: &self.coins, change_to: self.funder, rate: self.rate()? })
    }
    fn rate(&self) -> R<u64> {
        Ok(self.opt_int("fee-rate")?.map(|r| r as u64).unwrap_or(MIN_FEE_RATE))
    }

    fn funding(&mut self) -> R<Vec<KeyUtxo>> {
        let list = match (self.f.get("funding"), self.node.as_mut()) {
            (Some(p), _) => parse_utxos(&read_json(p)?)?,
            (None, Some(n)) => n.utxos(&[p2pk_address(&self.funder, NET)])?,
            (None, None) => return Err("give --node URL or --funding FILE".into()),
        };
        let mut u = funding_utxos(&list, &self.funder);
        u.sort_by_key(|x| std::cmp::Reverse(x.amount));
        u.truncate(4);
        if u.is_empty() {
            return Err("the funder holds no plain coin".into());
        }
        Ok(u)
    }

    /// Every key that has something in the object of `path` is one of the run's own.
    fn ours(&self, path: &str, keys: &[[u8; 32]]) -> R<()> {
        if keys.iter().any(|k| !self.own.contains(k)) {
            return Err(format!("REFUSED: {path} names a key that is not in --own: this program lies about one's own positions alone"));
        }
        Ok(())
    }

    /// The object's file at `path`; with `at_node`, its output as the node has it.
    fn got(&mut self, path: &str, at_node: bool) -> R<Got> {
        let v = read_json(path)?;
        let mut f = ObjFile::from_json(&v).map_err(|x| format!("{path}: {x}"))?;
        if let Some(n) = self.node.as_mut().filter(|_| at_node) {
            let list = n.utxos(&[p2sh_address(&f.redeem, NET)])?;
            let u = list.iter().find(|u| u.op == f.op).ok_or_else(|| format!("{path} does not stand at the node"))?;
            (f.amount, f.daa, f.covenant_id) = (u.amount, Some(u.daa), u.covenant_id.unwrap_or_default());
        }
        let lib = hex32(v.get("library").and_then(Value::as_str).ok_or_else(|| format!("{path}: no `library`"))?).map_err(e)?;
        Ok(Got { f, lib, v })
    }
    fn held_to(&self, path: &str, g: &Got, hash: &[u8; 32]) -> R<()> {
        if kit().read(&g.f.redeem) != Some((g.lib, *hash)) {
            return Err(format!("{path}: its state is not the one its script carries"));
        }
        Ok(())
    }
    fn bilateral(&mut self, flag: &str, at_node: bool) -> R<(String, Got, BilateralObj)> {
        let path = self.need(flag)?.to_string();
        let g = self.got(&path, at_node)?;
        let o = BilateralObj::decode(&from_hex(g.v.get("bilateral").and_then(Value::as_str).ok_or_else(|| format!("{path}: no `bilateral`"))?).map_err(e)?).map_err(|x| format!("{path}: {x}"))?;
        self.held_to(&path, &g, &o.hash())?;
        Ok((path, g, o))
    }
    /// A position with both margins in it, of the run's own two keys.
    fn position(&mut self, flag: &str, at_node: bool) -> R<(Got, Bilateral)> {
        match self.bilateral(flag, at_node)? {
            (path, g, BilateralObj::Position(x)) => {
                self.ours(&path, &[x.a_key, x.b_key])?;
                Ok((g, x))
            }
            (path, ..) => Err(format!("{path} is not a position with both margins in it")),
        }
    }
    fn token_position(&mut self, flag: &str, at_node: bool) -> R<(Got, TokenPosition)> {
        let path = self.need(flag)?.to_string();
        let g = self.got(&path, at_node)?;
        let o = TokenObj::decode(&from_hex(g.v.get("token").and_then(Value::as_str).ok_or_else(|| format!("{path}: no `token`"))?).map_err(e)?).map_err(|x| format!("{path}: {x}"))?;
        let TokenObj::Position(t) = o else { return Err(format!("{path} is not a position with a token leg")) };
        self.held_to(&path, &g, &t.hash())?;
        self.ours(&path, &[t.x.a_key, t.x.b_key])?;
        Ok((g, t))
    }
    /// The funder is the side whose statement this is: its key signs it.
    fn states(&self, key: &[u8; 32]) -> R<()> {
        if self.funder != *key {
            return Err("--funder is not the key of the side that states this".into());
        }
        Ok(())
    }

    /// The copy of the script the call runs: of `source`, the part its arguments are of.
    fn copy(&mut self, lib: &[u8; 32], source: &'static str, call: &dyn Fn(&LibScript) -> kpf_protocol::error::Result<OBuilt>) -> R<LibScript> {
        let id = Hash::from_bytes(*lib);
        // (Built once on a copy that stands nowhere, to see which part it runs.)
        let none = OLive { s: source, value: tb::bilateral_lib_copy_least(1), id: Some(id), op: TransactionOutpoint { transaction_id: Default::default(), index: u32::MAX }, daa: 0 };
        let b = call(&none).map_err(e)?;
        let name = tb::bilateral_lib_names().into_iter().filter(|n| kpf_protocol::split::whole_of(n) == source || *n == source).find(|n| tb::bilateral_script_spk(n).is_ok_and(|s| b.tx.outputs.iter().any(|o| o.script_public_key == s))).ok_or_else(|| format!("the call runs no script of {source}"))?;
        let code = tb::code_of(name).map_err(e)?;
        let (op, value, daa) = match self.f.get("script") {
            Some(files) => {
                let f = files.split(',').filter_map(|p| ObjFile::load(p).ok()).find(|f| f.redeem == code && f.covenant_id == id).ok_or_else(|| format!("--script gives no copy of {name} in this library"))?;
                (f.op, f.amount, f.daa.unwrap_or(0))
            }
            None => self.found(id, code, name, "script").map(|u| (u.op, u.amount, u.daa))?,
        };
        Ok(OLive { s: name, value, id: Some(id), op, daa })
    }

    /// An output of the script `redeem` under the covenant id `id` at the node, none a waiting transaction spends.
    fn found(&mut self, id: Hash, redeem: &[u8], what: &str, flag: &str) -> R<ListedUtxo> {
        let n = self.node.as_mut().ok_or_else(|| format!("give --{flag} FILE or --node URL"))?;
        let spk = kpf_protocol::tx::p2sh_spk(redeem);
        let taken = n.waiting_spends(&[p2sh_address(redeem, NET)]).unwrap_or_default();
        let mut l: Vec<ListedUtxo> = n.under(&[id.as_bytes()], std::slice::from_ref(&spk), None)?.into_iter().filter(|u| u.covenant_id == Some(id) && !taken.contains(&format!("{}:{}", u.op.transaction_id, u.op.index))).collect();
        if l.is_empty() {
            return Err(format!("no {what} is free at the node this moment"));
        }
        Ok(l.swap_remove(kpf_cli::node::pick(l.len())))
    }

    /// Signs, asks the engine, and writes the transaction and the file of the object at output 0. Never sends.
    fn done(&self, verb: &str, b: &OBuilt, lib: &[u8; 32], out0: Option<(&str, &str, String, [u8; 32])>) -> R<Vec<PathBuf>> {
        let sg = budgeted(b, b.sign(&self.keys).map_err(e)?, &self.keys)?;
        let v = verify(&sg.tx, &sg.entries);
        let tag = sg.tx.id().to_string()[..8].to_string();
        say(format!("== {verb} (a false transaction, for a test)"));
        for (i, l) in sg.input_labels.iter().enumerate() {
            say(format!("  in  {i}: {l}"));
        }
        for (i, l) in sg.output_labels.iter().enumerate() {
            say(format!("  out {i}: {l} {} KAS", fmt_kas(sg.tx.outputs[i].value as i128)));
        }
        if sg.tx.lock_time > 0 {
            say(format!("lock time DAA {}{}", sg.tx.lock_time, self.now.filter(|n| *n <= sg.tx.lock_time).map(|n| format!(": NOT YET USABLE, the present is {n}")).unwrap_or_default()));
        }
        if v.is_ok() {
            say("ENGINE: it takes the transaction");
        } else {
            say(format!("ENGINE: it REFUSES the transaction: {}", v.errors().join("; ")));
            if !self.f.contains_key("even-refused") {
                return Err("the engine refuses it: nothing is written. With --even-refused it is written all the same, for a node to refuse".into());
            }
        }
        let dir = PathBuf::from(self.need("out-dir")?);
        std::fs::create_dir_all(&dir).map_err(|x| format!("{}: {x}", dir.display()))?;
        let mut paths = vec![];
        if let Some((kind, field, bytes, hash)) = out0 {
            let o = &sg.tx.outputs[0];
            let f = ObjFile { op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, amount: o.value, daa: None, covenant_id: o.covenant.map(|c| c.covenant_id).unwrap_or_default(), redeem: kit().object(lib, &hash) };
            if o.script_public_key != hash_spk(lib, &hash) {
                return Err("the object at output 0 is not the one its file would say".into());
            }
            let mut v = f.to_json(NET);
            (v["kind"], v[field], v["library"]) = (json!(kind), json!(bytes), json!(to_hex(lib)));
            // (What the tool knows a file of this form by.)
            if let Ok(BilateralObj::Either(EitherObj::Statement { on, .. })) = from_hex(&bytes).and_then(|b| BilateralObj::decode(&b)) {
                (v["either"], v["sid_a"], v["sid_b"]) = (json!("statement"), json!(to_hex(&on.sid_a)), json!(to_hex(&on.sid_b)));
            }
            let p = dir.join(format!("{tag}-out0-{}.json", kind.replace(' ', "-")));
            write_json(&p, &v)?;
            paths.push(p);
        }
        let p = dir.join(format!("{tag}-tx.json"));
        write_json(&p, &json!({ "format": "kpf-tx/1", "title": format!("a test's lie: {verb}"), "network": NET.name(), "txid": sg.tx.id().to_string(), "dryRun": true, "engineTakes": v.is_ok(), "engineSays": v.errors(), "fee": sg.fee, "priorityMass": sg.mass.priority_mass, "transaction": kpf_protocol::tx::rpc_json(&sg.tx) }))?;
        paths.push(p);
        for p in &paths {
            say(format!("written: {}", p.display()));
        }
        say("not sent: this program never sends");
        Ok(paths)
    }

    /// A file for `key sign`, signed by the funder alone.
    fn partly(&self, verb: &str, lib: &[u8; 32], mk: &dyn Fn(thb::Swap) -> kpf_protocol::error::Result<OBuilt>, states: &[BilateralObj]) -> R<Vec<PathBuf>> {
        let (part, _) = thb::sign_apart(mk, &self.keys).map_err(e)?;
        let dir = PathBuf::from(self.need("out-dir")?);
        std::fs::create_dir_all(&dir).map_err(|x| format!("{}: {x}", dir.display()))?;
        let p = dir.join(format!("{verb}-partial.json"));
        let states: Vec<String> = states.iter().map(|o| to_hex(&o.encode())).collect();
        // (The title is what a liar would give it: `key sign` must not go by it.)
        let title = if verb == "partial-offer" { "position merge" } else { "position close --both" };
        write_json(&p, &json!({ "format": "kpf-two-partial/1", "title": title, "network": NET.name(), "library": to_hex(lib), "partial": serde_json::to_value(&part).map_err(e)?, "states": states }))?;
        say(format!("== {verb}: a file for `key sign`, which must refuse it; {} signature(s) are left to the other key", part.open.len() + part.open_sigs.len()));
        say(format!("written: {}", p.display()));
        Ok(vec![p])
    }
}

/// A transaction the engine refuses is signed with a budget of 2,000 at each input that fails, which can put it past the
/// block's mass: a node would then refuse it for that and not for its script. Here each such input has the least of a few
/// budgets at which it fails as it does with no limit, all signed anew.
fn budgeted(b: &OBuilt, mut sg: OSigned, keys: &KeySet) -> R<OSigned> {
    let free = run_inputs(&sg.tx, &sg.entries, Meter::Unlimited);
    let bad: Vec<usize> = (0..free.len()).filter(|i| free[*i].is_err()).collect();
    if bad.is_empty() {
        return Ok(sg);
    }
    for budget in [50u16, 100, 200, 400, 800, 1_200, 2_000] {
        let old = sg.tx.clone();
        for i in &bad {
            sg.tx.inputs[*i].compute_commit = ComputeBudget(budget).into();
        }
        for i in 0..old.inputs.len() {
            let (was, is) = (kpf_protocol::tx::sighash(&old, &sg.entries, i), kpf_protocol::tx::sighash(&sg.tx, &sg.entries, i));
            for k in b.plans[i].signers() {
                resign(&mut sg.tx, i, &was, &is, &k, keys)?;
            }
        }
        sg.tx.finalize();
        let now = run_inputs(&sg.tx, &sg.entries, Meter::Consensus);
        if bad.iter().all(|i| now[*i] == free[*i]) {
            break;
        }
    }
    sg.mass = kpf_protocol::tx::masses(&sg.tx, &sg.entries);
    Ok(sg)
}

/// The signatures of `k` over `was` in input `i`, made anew over `is`.
fn resign(tx: &mut Transaction, i: usize, was: &[u8; 32], is: &[u8; 32], k: &[u8; 32], keys: &KeySet) -> R<()> {
    use secp256k1::{schnorr::Signature, Message, Secp256k1, XOnlyPublicKey};
    let (s, key, msg) = (Secp256k1::verification_only(), XOnlyPublicKey::from_slice(k).map_err(e)?, Message::from_digest_slice(was).map_err(e)?);
    let script = &mut tx.inputs[i].signature_script;
    let mut at = 0;
    while at + 66 <= script.len() {
        if script[at] == 65 && Signature::from_slice(&script[at + 1..at + 65]).is_ok_and(|g| s.verify_schnorr(&g, &msg, &key).is_ok()) {
            let g = keys.sign(k, is).map_err(e)?;
            script[at + 1..at + 66].copy_from_slice(&g);
            at += 66;
        } else {
            at += 1;
        }
    }
    Ok(())
}

fn p33(h: &[u8; 32]) -> Vec<u8> {
    [&[0x20u8][..], &h[..]].concat()
}

/// The one leg of `x` with its byte `at` made `value`.
fn leg_of(c: &Ctx, x: &Bilateral) -> R<Vec<u8>> {
    if x.legs.len() != 1 {
        return Err("a position of one leg is asked".into());
    }
    let mut leg = leg_bytes(&x.legs[0]);
    let (at, value) = (c.int("leg-byte")? as usize, c.int("value")?);
    let b = leg.get_mut(at).ok_or_else(|| format!("a leg has no byte {at}"))?;
    let value = u8::try_from(value).map_err(|_| "--value is a byte, 0 to 255".to_string())?;
    if *b == value {
        return Err(format!("the leg's byte {at} is {value} as it is: no lie"));
    }
    *b = value;
    Ok(leg)
}

/// The root and the state of the position `x` with its one leg's bytes `leg`.
fn raw(x: &Bilateral, leg: &[u8]) -> ([u8; 32], [u8; 32]) {
    let root = blake2b(&[&[0u8; 32][..], leg].concat());
    let fixed = blake2b(&[x.terms(), p33(&root)].concat());
    (root, blake2b(&[p33(&fixed), x.moving()].concat()))
}

fn statement(c: &Ctx, verb: &str, g: &Got, pos: &OLive<Bilateral>, script: &LibScript, on: Bilateral, st: Statement, said: Vec<u8>) -> R<Vec<PathBuf>> {
    let b = tb::bilateral_state(&g.lib, pos, script, &st, &said, c.pay()?).map_err(e)?;
    let o = BilateralObj::Statement { on, st, said };
    c.done(verb, &b, &g.lib, Some((o.kind(), "bilateral", to_hex(&o.encode()), o.hash())))
}

/// The copy of `KpfBiState` that states `st`, saying `said`.
fn state_copy(c: &mut Ctx, g: &Got, pos: &OLive<Bilateral>, st: &Statement, said: &[u8]) -> R<LibScript> {
    let (funds, change_to, rate) = (c.coins.clone(), c.funder, c.rate()?);
    c.copy(&g.lib, "KpfBiState", &|s| tb::bilateral_state(&g.lib, pos, s, st, said, Payer { funds: &funds, change_to, rate }))
}

fn false_end(c: &mut Ctx) -> R<Vec<PathBuf>> {
    let (g, x) = c.position("position", true)?;
    let (side, t0, shift) = (c.side()?, c.t0()?, c.kas("shift")?);
    let key = x.key_of(side).ok_or("a side")?;
    c.states(&key)?;
    let a = vec![c.kas("price")?; x.legs.len()];
    let (st, tk, _) = x.leave(side, &a, t0, g.f.amount as i64).map_err(e)?;
    let other = x.key_of(3 - side).ok_or("a side")?;
    let mut v = st.outs.list().to_vec();
    let of = |k: [u8; 32]| v.iter().position(|o| o.key && o.to == k);
    let (Some(i), Some(j)) = (of(key), of(other)) else { return Err("a true end that pays both sides is asked".into()) };
    if shift <= 0 || v[j].value - shift < 20_000_000 {
        return Err(format!("--shift is above nothing and leaves the other side 0.2 KAS or more of its {}", fmt_kas(v[j].value as i128)));
    }
    v[i].value += shift;
    v[j].value -= shift;
    let st = Statement { outs: Outs::of(&v).ok_or("the outputs of an end")?, ..st };
    let on = x.bound_by(KIND_POSITION_CLOSE, side, t0, &key);
    let (pos, said) = (g.live(x), tk.said());
    let s = state_copy(c, &g, &pos, &st, &said)?;
    say(format!("the lie: {} KAS of the other side's end go to the stater; the price is the one given", fmt_kas(shift as i128)));
    statement(c, "false-end", &g, &pos, &s, on, st, said)
}

fn forged_root(c: &mut Ctx) -> R<Vec<PathBuf>> {
    let (g, x) = c.position("position", true)?;
    let (side, t0, amount) = (c.side()?, c.t0()?, c.kas("amount")?);
    let key = x.key_of(side).ok_or("a side")?;
    c.states(&key)?;
    let (st, mut tk) = x.take(side, amount, &[c.kas("price")?], t0, g.f.amount as i64).map_err(e)?;
    let on = x.bound_by(KIND_POSITION_WITHDRAW, side, t0, &key);
    let after = taken(&on, side, amount);
    let mut v = st.outs.list().to_vec();
    if v[0].to != after.hash() {
        return Err("the position after is not the one a withdrawal writes".into());
    }
    let (root, to) = raw(&after, &leg_of(c, &after)?);
    tk.rows.last_mut().ok_or("a row")?.h = root;
    v[0].to = to;
    let st = Statement { arg: tk.arg(), outs: Outs::of(&v).ok_or("the outputs of a withdrawal")?, ..st };
    let (pos, said) = (g.live(x), tk.said());
    let s = state_copy(c, &g, &pos, &st, &said)?;
    say("the lie: the root it writes is of a leg no reader opens; the position after is under it");
    statement(c, "forged-root", &g, &pos, &s, on, st, said)
}

/// The position after a withdrawal of `amount` by `side`, of the position as the statement binds it.
fn taken(on: &Bilateral, side: i64, amount: i64) -> Bilateral {
    let mut x = on.clone();
    if side == SIDE_A {
        x.a_margin -= amount;
    } else {
        x.b_margin -= amount;
    }
    x
}

fn out_forged(c: &mut Ctx) -> R<Vec<PathBuf>> {
    let (path, sg, so) = c.bilateral("statement", false)?;
    let BilateralObj::Statement { on, st, said } = so else { return Err(format!("{path} is not a statement")) };
    c.ours(&path, &[on.a_key, on.b_key])?;
    let tk = kpf_protocol::thin::PosWithdraw::read(&said).ok_or("the statement's words are not a withdrawal's")?;
    let after = taken(&on, tk.side, tk.amount);
    let leg = leg_of(c, &after)?;
    let to = raw(&after, &leg).1;
    if st.outs.list()[0].to != to {
        return Err("the statement does not write the position with this leg: give the --leg-byte and --value it was made with".into());
    }
    // Of the two files, the one the statement stands on is spent; the other is the honest position.
    let births = |x: &Bilateral| x.birth == on.birth;
    let (_, l) = c.position("long", false)?;
    let (_, s) = c.position("short", false)?;
    let (gq, q) = match (births(&l), births(&s)) {
        (true, false) => c.position("short", true)?,
        (false, true) => c.position("long", true)?,
        _ => return Err("the statement is on one of --long and --short, and on one alone".into()),
    };
    let redeem = kit().object(&sg.lib, &to);
    let (op, value, daa) = match c.f.get("applied") {
        Some(p) => {
            let tx = kpf_protocol::tx::tx_from_rpc_json(read_json(p)?.get("transaction").ok_or("--applied is no transaction's file")?).map_err(e)?;
            (TransactionOutpoint { transaction_id: tx.id(), index: 0 }, tx.outputs[0].value, c.int("applied-daa")? as u64)
        }
        None => c.found(sg.f.covenant_id, &redeem, "position the statement writes (is it applied?)", "applied").map(|u| (u.op, u.amount, u.daa))?,
    };
    if value != st.outs.list()[0].value as u64 {
        return Err("the position found does not hold what the statement writes".into());
    }
    let (p, q) = (OLive { s: after, value, id: Some(sg.f.covenant_id), op, daa }, gq.live(q));
    c.states(&sort::middle_of(&p.s, &q.s).ok_or("the two positions share no key")?.k)?;
    let (funds, change_to, rate) = (c.coins.clone(), c.funder, c.rate()?);
    let pay = || Payer { funds: &funds, change_to, rate };
    let s = c.copy(&sg.lib, "KpfBiOut", &|s| sort::bilateral_out(&sg.lib, &p, &q, s, Default::default(), 0, pay()).map(|x| x.0))?;
    let (mut b, o) = sort::bilateral_out(&sg.lib, &p, &q, &s, Default::default(), 0, pay()).map_err(e)?;
    // The builder's out of the true leg, then shown the leg as it stands: at P's object, at the script, and in what goes on.
    b.entries[0].script_public_key = hash_spk(&sg.lib, &to);
    let true_leg = format!("{:?}", bv(&leg_bytes(&p.s.legs[0])));
    let mut shown = false;
    for (i, plan) in b.plans.iter_mut().enumerate() {
        if let OPlan::Contract { redeem: r, args, .. } = plan {
            if i == 0 {
                *r = redeem.clone();
            }
            // (Q's leg may have the same bytes: the first is P's.)
            if let Some(a) = args.iter_mut().find(|a| format!("{a:?}") == true_leg).filter(|_| i == 2) {
                *a = bv(&leg);
                shown = true;
            }
        }
    }
    if !shown {
        return Err("the out does not show P's leg where this program looks for it".into());
    }
    b.tx.outputs[0].script_public_key = hash_spk(&sg.lib, &raw(&o.r, &leg).1);
    say("the lie: the out puts the honest side beside a leg no reader opens");
    c.done("out-forged", &b, &sg.lib, None)
}

fn vault_root(c: &mut Ctx) -> R<Vec<PathBuf>> {
    let (g, x) = c.token_position("position", true)?;
    let (_, victim) = c.token_position("victim", false)?;
    if x.on_249() || victim.tl == x.tl {
        return Err("a position of 183 bytes and another's vault leg are asked".into());
    }
    let (side, t0, step) = (c.side()?, c.t0()?, c.f.contains_key("step"));
    let stater = if step { 3 - side } else { side };
    let key = x.x.key_of(stater).ok_or("a side")?;
    c.states(&key)?;
    let (a, p, held) = (vec![c.kas("price")?; x.x.legs.len()], c.kas("token-price")?, g.f.amount as i64);
    let (mut st, mut tk) = if step {
        x.step_stated(side, 1, x.x.legs[0].scale, &a, p, t0, held, None, None).map_err(e)?
    } else {
        // (The model refuses a withdrawal below the floor and the script does not: the numbers are stated of a richer twin.)
        let mut r = x.clone();
        (r.x.a_margin, r.x.b_margin) = (r.x.a_margin + 100 * KAS, r.x.b_margin + 100 * KAS);
        let amount = c.f.get("amount").map(|v| kas(v)).transpose()?.unwrap_or(KAS / 10);
        r.take(side, amount, &a, p, t0, held + 200 * KAS, 0, 0, false).map_err(e)?
    };
    let n = tk.rows.len();
    if n < 2 {
        return Err("a leg before the token's is asked".into());
    }
    tk.rows[n - 1].h = blake2b(&[&tk.rows[n - 2].h[..], &victim.tl.bytes()].concat());
    let on = x.bound_by(st.kind, side, t0, &st.stater_key);
    st.arg = tk.arg();
    st.held = held;
    st.outs = if step { x.step_outs(&tk, t0, held) } else { x.take_outs(&tk, t0, held) }.ok_or("the outputs of this statement")?;
    st.position = on.hash();
    st.bond = x.bond_of(stater);
    if st.stater_key != key {
        return Err("the stater is not the side expected".into());
    }
    let (pos, said) = (g.live(x), tk.said());
    let (funds, change_to, rate) = (c.coins.clone(), c.funder, c.rate()?);
    let mk = |s: &LibScript| kpf_protocol::token_build::token_take_state(&g.lib, &pos, s, &st, &said, Payer { funds: &funds, change_to, rate });
    let s = c.copy(&g.lib, "KpfBiStateTokenWithdraw", &mk)?;
    say(format!("the lie: the {}'s root names another position's vault leg", if step { "step" } else { "withdrawal" }));
    let b = mk(&s).map_err(e)?;
    let o = TokenObj::Statement { on, st, said: said.clone(), u: 0 };
    c.done("vault-root", &b, &g.lib, Some(("token statement", "token", to_hex(&o.encode()), o.hash())))
}

fn false_ask(c: &mut Ctx) -> R<Vec<PathBuf>> {
    let (path, g, o) = c.bilateral("position", true)?;
    let BilateralObj::Either(EitherObj::Position(x)) = o else { return Err(format!("{path} is not a position with a side behind its reserve")) };
    c.ours(&path, &[x.x.a_key, x.x.b_key])?;
    let (side, t0, asked) = (c.side()?, c.t0()?, c.int("asked")?);
    let key = x.x.key_of(side).ok_or("a side")?;
    c.states(&key)?;
    let (st, tk, end) = x.ends_by(KIND_POSITION_CLOSE, side, &vec![c.kas("price")?; x.x.legs.len()], t0, g.f.amount as i64).map_err(e)?;
    let note = EitherNote { asked, ..end.note };
    let mut v = st.outs.list().to_vec();
    v.iter_mut().find(|o| !o.key && o.to == end.note.hash()).ok_or("the end writes no note")?.to = note.hash();
    let st = Statement { outs: Outs::of(&v).ok_or("the outputs of an end")?, ..st };
    let on: Either = x.bound_by(KIND_POSITION_CLOSE, side, t0, &key);
    let source = x.named("KpfBiStateBehind");
    let (pos, said) = (g.live(x), tk.said());
    let (funds, change_to, rate) = (c.coins.clone(), c.funder, c.rate()?);
    let mk = |s: &LibScript| eb::state_behind(&g.lib, &pos, s, &st, &said, note.side, asked, Payer { funds: &funds, change_to, rate });
    let s = c.copy(&g.lib, source, &mk)?;
    say(format!("the lie: the note asks {} KAS of the reserve, where the true end asks {}", fmt_kas(asked as i128), fmt_kas(end.note.asked as i128)));
    let b = mk(&s).map_err(e)?;
    let o = BilateralObj::Either(EitherObj::Statement { on, st, said: said.clone(), note });
    c.done("false-ask", &b, &g.lib, Some((o.kind(), "bilateral", to_hex(&o.encode()), o.hash())))
}

fn back_early(c: &mut Ctx) -> R<Vec<PathBuf>> {
    let (path, g, o) = c.bilateral("reserve", true)?;
    let BilateralObj::Either(EitherObj::Reserve { r, .. }) = o else { return Err(format!("{path} is not a reserve")) };
    c.ours(&path, &[r.owner])?;
    if r.called <= CALLED {
        return Err("the first step of `reserve back` is not taken: the call's time is not written".into());
    }
    let (now, from) = (c.now()?, kpf_protocol::either::back_from(&r) as u64);
    if now >= from {
        return Err(format!("the wait was over at DAA {from}: the second step is no lie now"));
    }
    let r = g.live(r);
    let (funds, change_to, rate) = (c.coins.clone(), c.funder, c.rate()?);
    let mk = |s: &LibScript| eb::back_behind(&g.lib, &r, s, Payer { funds: &funds, change_to, rate }).map(|x| x.0);
    let s = c.copy(&g.lib, "KpfResWithdrawBilateral", &mk)?;
    let mut b = mk(&s).map_err(e)?;
    // (A lock time a node takes at once, so that it is the script that refuses it.)
    b.tx.lock_time = now.saturating_sub(10);
    say(format!("the lie: the lock time is now, {} DAA before the wait is over", from - now));
    c.done("back-early", &b, &g.lib, None)
}

fn partial_offer(c: &mut Ctx) -> R<Vec<PathBuf>> {
    let (g, x) = c.position("position", true)?;
    let (side, price) = (c.side()?, c.kas("price")?);
    if x.key_of(side) == Some(c.funder) {
        return Err("--side is the other's side: the funder writes a sale of it and the other is asked to sign".into());
    }
    let note = x.offered(side, price, 0, c.funder, c.now()? as i64 + 60_000).map_err(e)?;
    let id = g.f.covenant_id;
    let redeem = kit().object(&g.lib, &BilateralObj::Anchor.hash());
    let anchor = match c.f.get("anchor") {
        Some(p) => {
            let f = ObjFile::load(p)?;
            if f.redeem != redeem || f.covenant_id != id {
                return Err("--anchor is no anchor of the position's registry".into());
            }
            OLive { s: (), value: f.amount, id: Some(id), op: f.op, daa: f.daa.unwrap_or(0) }
        }
        None => c.found(id, &redeem, "anchor of the position's registry", "anchor").map(|u| OLive { s: (), value: u.amount, id: Some(id), op: u.op, daa: u.daa })?,
    };
    let (funds, me, rate) = (c.coins.clone(), c.funder, c.rate()?);
    let mk = |s: &LibScript, f: thb::Swap| {
        let o = kpf_protocol::bilateral::BilateralOffer { key: f(note.key), ..note };
        tb::bilateral_offer_place(&g.lib, &anchor, s, &o, 5 * KAS as u64, Payer { funds: &thb::swap_funds(&funds, f), change_to: f(me), rate })
    };
    let s = c.copy(&g.lib, "KpfOfferPlaceBilateral", &|s| mk(s, &|k| k))?;
    c.partly("partial-offer", &g.lib, &|f| mk(&s, f), &[BilateralObj::Anchor, BilateralObj::Offer(note)])
}

fn partial_close(c: &mut Ctx) -> R<Vec<PathBuf>> {
    let (g, x) = c.position("position", true)?;
    let (side, t0, held) = (c.side()?, c.t0()?, g.f.amount as i64);
    let key = x.key_of(side).ok_or("a side")?;
    if key == c.funder {
        return Err("--side is the other's side: the funder writes its close and the other is asked to sign".into());
    }
    let a = vec![c.kas("price")?; x.legs.len()];
    let (st, tk, _) = x.leave(side, &a, t0, held).map_err(e)?;
    let on = x.bound_by(KIND_POSITION_CLOSE, side, t0, &key);
    let (funds, me, rate) = (c.coins.clone(), c.funder, c.rate()?);
    let mk = |s: &LibScript, f: thb::Swap| {
        let y = Bilateral { a_key: f(x.a_key), b_key: f(x.b_key), ..x.clone() };
        let (st, tk, _) = y.leave(side, &a, t0, held)?;
        tb::bilateral_state(&g.lib, &g.live(y), s, &st, &tk.said(), Payer { funds: &thb::swap_funds(&funds, f), change_to: f(me), rate })
    };
    let s = c.copy(&g.lib, "KpfBiState", &|s| mk(s, &|k| k))?;
    c.partly("partial-close", &g.lib, &|f| mk(&s, f), &[BilateralObj::Position(x.clone()), BilateralObj::Statement { on, st, said: tk.said() }])
}

/// The numbers of an option whose writer's whole liquidation shows neither proof: a position of one leg as two orders
/// match it, at a price where the best cut leaves the writer a few sompi short of its line.
pub struct AllNumbers {
    pub units: i64,
    pub premium: i64,
    /// The margins of the two orders, the holder's and the writer's.
    pub hold: i64,
    pub write: i64,
    pub price: i64,
}

/// The position the two orders of these numbers make, both keys as given.
pub fn all_position(s: &Series, n: &AllNumbers, holder: [u8; 32], writer: [u8; 32], landed: i64) -> kpf_protocol::error::Result<OptionBilateral> {
    // (As `order place` writes them: the holder's cap is 1,500 basis points, and neither asks more.)
    let l = BilateralOrder { tpl: s.hash(), owner: holder, direction: 1, left: n.units, price: n.premium, margin: n.hold, tip: 0, counter_margin: 0, margin_cap: 1_500, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [1; 8] };
    let r = BilateralOrder { owner: writer, direction: 2, margin: n.write, margin_cap: 0, seed: [2; 8], ..l };
    Ok(option_match(s, &l, l.value(), &r, r.value(), n.units, n.premium, [landed; 2])?.position)
}

/// What the holder's tool states on the writer at the numbers' price: whether a step restores it, and where none does,
/// whether the whole shows neither proof and is right.
fn whole_at(s: &Series, n: &AllNumbers, t0: i64) -> Option<(bool, bool)> {
    let x = all_position(s, n, [3; 32], [4; 32], t0 - 1_000).ok()?;
    let held = x.pot();
    let g = x.liq_or_step(SIDE_B, &[n.price], t0, held).ok()??;
    if g.after.is_some() {
        return Some((true, false));
    }
    let on = x.bound_by(KIND_LIQUIDATE, SIDE_B, t0, &g.st.stater_key);
    let right = end_judged(&on, KIND_LIQUIDATE, t0, &g.tk, &g.st.stater_key, &g.st.outs, held) == Some(true);
    Some((false, right && search_proof(&on, KIND_LIQUIDATE, t0, &g.tk.said()).is_none()))
}

/// The search: at a few prices, the writer's margin where a step stops to restore is halved to a sompi, and the margins
/// just below it are tried. They hold at every time of the grid a day of the option's day that is asked here.
pub fn all_numbers(s: &Series, units: i64, premium: i64) -> Option<AllNumbers> {
    let times = [40_000, 20_000, 5_000].map(|d| (s.day - d) / 100 * 100);
    let up = if s.is_call() { 1 } else { -1 };
    for tenth in 2..=9 {
        // A price past the strike by two to nine tenths of it, against the writer.
        let price = s.strike + up * s.strike / 10 * tenth;
        let at = |write: i64| AllNumbers { units, premium, hold: 2 * premium * (units / s.terms.scale).max(1) + KAS, write, price };
        let step = |w: i64| whole_at(s, &at(w), times[0]);
        let due = (s.strike / 10 * tenth - premium) * (units / s.terms.scale).max(1);
        // Below: no cut restores. Above: one does. Margins the match or the statement takes no part of are passed over.
        let mut known: Vec<(i64, bool)> = (0..=60).filter_map(|k| { let w = due - KAS + k * KAS / 20; step(w).map(|x| (w, x.0)) }).collect();
        known.sort_unstable();
        let Some(i) = (1..known.len()).find(|i| !known[i - 1].1 && known[*i].1) else { continue };
        let (mut lo, mut hi) = (known[i - 1].0, known[i].0);
        while hi - lo > 1 {
            let m = lo + (hi - lo) / 2;
            match step(m) {
                Some((true, _)) => hi = m,
                _ => lo = m,
            }
        }
        for w in (lo - 40..=lo).rev() {
            if times.iter().all(|t| whole_at(s, &at(w), *t) == Some((false, true))) {
                return Some(at(w));
            }
        }
    }
    None
}

fn option_all(f: &HashMap<String, String>) -> R<Vec<PathBuf>> {
    let s = kpf_cli::series_cmds::series_from(f.get("series").ok_or("give --series FILE")?)?;
    let units: i64 = f.get("units").map(|v| v.parse().map_err(|_| "--units is a whole number".to_string())).transpose()?.unwrap_or(4);
    let premium = f.get("premium").map(|v| kas(v)).transpose()?.unwrap_or(KAS / 2);
    let n = all_numbers(&s, units.checked_mul(s.terms.scale).ok_or("too many units")?, premium).ok_or("no such numbers were found for this series: try other --units or another --premium")?;
    let text = format!("UNITS={units}\nPREMIUM={}\nHOLD={}\nWRITE={}\nPRICE={}\n", fmt_kas(n.premium as i128), fmt_kas(n.hold as i128), fmt_kas(n.write as i128), fmt_kas(n.price as i128));
    print!("{text}");
    match f.get("out") {
        Some(p) => std::fs::write(p, text).map_err(|x| format!("{p}: {x}")).map(|_| vec![PathBuf::from(p)]),
        None => Ok(vec![]),
    }
}
