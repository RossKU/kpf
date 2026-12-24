//! The JSON files the command line reads and writes: objects (a pair or an order with its UTXO), UTXO lists, markets
//! and transaction files.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use kaspa_consensus_core::tx::{ScriptPublicKey, TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::error::{from_hex, hex32, to_hex};
use kpf_protocol::network::{p2sh_address, Network};
use kpf_protocol::state::{decode_redeem, Decoded, Market};
use kpf_protocol::tx::*;
use serde_json::{json, Value};

pub fn read_json(path: &str) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{path}: not JSON: {e}"))
}

pub fn write_json(path: &Path, v: &Value) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    std::fs::write(path, serde_json::to_string_pretty(v).expect("json") + "\n").map_err(|e| format!("{}: {e}", path.display()))?;
    note_write(path);
    Ok(())
}

/// The files `files` (each its name and its contents) written into `dir`, each said: their paths, in order.
pub fn write_named(dir: &Path, files: Vec<(String, Value)>) -> Result<Vec<String>, String> {
    let mut paths = vec![];
    for (n, v) in files {
        let p = dir.join(n);
        write_json(&p, &v)?;
        println!("written: {}", p.display());
        paths.push(p.display().to_string());
    }
    Ok(paths)
}

/// The files `write_json` wrote in this process, the last of them at the end: a follower asks what was written since a
/// mark (`write_mark`, `written_since`), which a file's modified time cannot tell it. A clock moves in steps (about 16 ms
/// on Windows), so a file written again within a step at the same length looks untouched; and a file written again with
/// the very bytes it held (an object the loop's own command wrote when it sent a transaction, stamped with the DAA score
/// the node lists, then written again from the chain with the same score) has no other difference to show: the write
/// itself is recorded.
struct Writes {
    /// The number of writes dropped from the front of `log`.
    base: u64,
    /// The files written, each as its folder's canonical path with its name.
    log: VecDeque<PathBuf>,
}

static WRITES: Mutex<Writes> = Mutex::new(Writes { base: 0, log: VecDeque::new() });

/// The most writes kept: the older half is dropped past it (a mark older than what is kept reads all that is kept).
const WRITES_KEPT: usize = 65_536;

fn note_write(path: &Path) {
    let name = path.file_name().map(PathBuf::from);
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let (Some(name), Ok(dir)) = (name, std::fs::canonicalize(dir)) else { return };
    let mut w = WRITES.lock().unwrap_or_else(|e| e.into_inner());
    if w.log.len() >= WRITES_KEPT {
        let half = w.log.len() / 2;
        w.log.drain(..half);
        w.base += half as u64;
    }
    w.log.push_back(dir.join(name));
}

/// How many writes `write_json` has made in this process: a mark for `written_since`.
pub fn write_mark() -> u64 {
    let w = WRITES.lock().unwrap_or_else(|e| e.into_inner());
    w.base + w.log.len() as u64
}

/// The names of the files `write_json` wrote in the folder `dir` (not below it) since `mark`, each once, sorted.
pub fn written_since(dir: &Path, mark: u64) -> Vec<String> {
    let Ok(dir) = std::fs::canonicalize(dir) else { return vec![] };
    let w = WRITES.lock().unwrap_or_else(|e| e.into_inner());
    let from = mark.saturating_sub(w.base) as usize;
    let mut names: Vec<String> = w.log.iter().skip(from).filter(|p| p.parent() == Some(dir.as_path())).filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(String::from)).collect();
    names.sort();
    names.dedup();
    names
}

pub fn outpoint_json(op: &TransactionOutpoint) -> Value {
    json!({ "txid": op.transaction_id.to_string(), "index": op.index })
}

pub fn outpoint_from(v: &Value) -> Result<TransactionOutpoint, String> {
    let txid = v.get("txid").or_else(|| v.get("transactionId")).and_then(Value::as_str).ok_or("outpoint: no txid")?;
    let index = v.get("index").and_then(Value::as_u64).ok_or("outpoint: no index")?;
    Ok(TransactionOutpoint { transaction_id: TransactionId::from_bytes(hex32(txid).map_err(|e| e.to_string())?), index: index as u32 })
}

/// A KPF object with its UTXO: what a command needs to spend a pair or an order.
#[derive(Clone, Debug)]
pub struct ObjFile {
    pub op: TransactionOutpoint,
    pub amount: u64,
    /// The UTXO's DAA score; `None` when the file does not say (a just-built output, or a hand-written file). Every
    /// use that depends on it (the evidence rest, the evidence clock, the hand-over limit, an order's refund time)
    /// refuses an unknown DAA instead of reading it as 0 (review 3 T4).
    pub daa: Option<u64>,
    pub covenant_id: Hash,
    pub redeem: Vec<u8>,
}

impl ObjFile {
    pub fn load(path: &str) -> Result<ObjFile, String> {
        let v = read_json(path)?;
        ObjFile::from_json(&v).map_err(|e| format!("{path}: {e}"))
    }

    pub fn from_json(v: &Value) -> Result<ObjFile, String> {
        if v.get("outpoint").is_none() {
            return Err(not_an_object(v));
        }
        let g = |k: &str| v.get(k).ok_or_else(|| format!("no `{k}`"));
        Ok(ObjFile {
            op: outpoint_from(g("outpoint")?)?,
            amount: g("amount")?.as_u64().ok_or("`amount` is not an integer")?,
            daa: match v.get("daa") {
                None | Some(Value::Null) => None,
                Some(d) => Some(d.as_u64().ok_or("`daa` is not a non-negative integer")?),
            },
            covenant_id: Hash::from_bytes(hex32(g("covenantId")?.as_str().unwrap_or("")).map_err(|e| format!("covenantId: {e}"))?),
            redeem: from_hex(g("redeem")?.as_str().unwrap_or("")).map_err(|e| format!("redeem: {e}"))?,
        })
    }

    /// The UTXO's DAA score, or a plain refusal when the file does not give it.
    pub fn known_daa(&self) -> Result<u64, String> {
        self.daa.ok_or_else(|| {
            format!(
                "the file of UTXO {}:{} has no `node daa` (its DAA score is unknown, e.g. it was written before the transaction was accepted): pass --node <ws-url> (the command then reads the DAA from the node itself), or run `kpf node status --object FILE --node URL --update` once it is accepted. It is not read as 0: the evidence rest, the evidence clock and the hand-over limit depend on it",
                self.op.transaction_id, self.op.index
            )
        })
    }

    pub fn decoded(&self) -> Result<Decoded, String> {
        decode_redeem(&self.redeem).map_err(|e| e.to_string())
    }

    pub fn live_pair(&self) -> Result<LivePair, String> {
        match self.decoded()? {
            Decoded::Pair(p) => Ok(LivePair { p, value: self.amount, id: self.covenant_id, op: self.op, daa: self.known_daa()? }),
            Decoded::Open(_) => Err("this object is an order, not a pair".into()),
            Decoded::Pending(_) => Err("this object is a pending part (a claim on it awaits its challenge window, DESIGN 4.5d), not a pair: use challenge, cure, finalize or guarantee".into()),
            Decoded::Lock(_) => Err("this object is a guarantor's lock (DESIGN 4.5f), not a pair: use dispute or release".into()),
        }
    }

    pub fn live_open(&self) -> Result<LiveOpen, String> {
        match self.decoded()? {
            Decoded::Open(o) => Ok(LiveOpen { o, value: self.amount, id: self.covenant_id, op: self.op, daa: self.known_daa()? }),
            Decoded::Pair(_) => Err("this object is a pair, not an order".into()),
            Decoded::Pending(_) => Err("this object is a pending part, not an order".into()),
            Decoded::Lock(_) => Err("this object is a guarantor's lock, not an order".into()),
        }
    }

    /// The live pending part of this file (DESIGN 4.5d).
    pub fn live_pending(&self) -> Result<LivePending, String> {
        match self.decoded()? {
            Decoded::Pending(w) => Ok(LivePending { w, value: self.amount, id: self.covenant_id, op: self.op, daa: self.known_daa()? }),
            _ => Err("this object is not a pending part (a KpfPending written by a proposal)".into()),
        }
    }

    /// The live lock of this file (DESIGN 4.5f).
    pub fn live_lock(&self) -> Result<LiveLock, String> {
        match self.decoded()? {
            Decoded::Lock(l) => Ok(LiveLock { l, value: self.amount, op: self.op, daa: self.known_daa()? }),
            _ => Err("this object is not a lock (a KpfLock written by a guarantee)".into()),
        }
    }

    pub fn spk(&self) -> ScriptPublicKey {
        p2sh_spk(&self.redeem)
    }

    /// The file `v` of this object with what a node says of it: where it is, what it holds, its score and its id. All
    /// else stays as it was written: the state of the live forms is not read from the script (docs/LIVE-61.md, the
    /// statements of no price that `node status --update` left without their words).
    pub fn updated(&self, mut v: Value) -> Value {
        v["outpoint"] = outpoint_json(&self.op);
        v["amount"] = json!(self.amount);
        v["daa"] = json!(self.daa);
        v["covenantId"] = json!(self.covenant_id.to_string());
        v
    }

    pub fn to_json(&self, net: Network) -> Value {
        let (kind, state) = match self.decoded() {
            Ok(Decoded::Pair(p)) => ("pair", p.to_json()),
            Ok(Decoded::Open(o)) => ("order", o.to_json()),
            Ok(Decoded::Pending(w)) => ("pending", w.to_json()),
            Ok(Decoded::Lock(l)) => ("lock", l.to_json()),
            Err(_) => match kpf_protocol::kob::KobObj::decode(&self.redeem) {
                Ok(kpf_protocol::kob::KobObj::Ask(a)) => ("ask", a.to_json()),
                Ok(kpf_protocol::kob::KobObj::Bid(b)) => ("bid", b.to_json()),
                Ok(kpf_protocol::kob::KobObj::Token(t)) => ("token", t.to_json()),
                Err(_) => ("unknown", Value::Null),
            },
        };
        json!({
            "format": "kpf-object/1", "kind": kind, "network": net.name(), "outpoint": outpoint_json(&self.op),
            "amount": self.amount, "daa": self.daa, "covenantId": self.covenant_id.to_string(),
            "address": p2sh_address(&self.redeem, net), "redeem": to_hex(&self.redeem), "state": state,
        })
    }
}

/// What a file of no `outpoint` is, by what it holds, and the file that is meant (docs/LIVE-36.md, its fourth note: a
/// committee's description given where its object is asked was answered "no `outpoint`").
fn not_an_object(v: &Value) -> String {
    let made = "give the file of the object (`<tag>-out<N>-<kind>.json`, written beside the transaction that made it)";
    match v.get("format").and_then(Value::as_str) {
        Some("kpf-committee/1") => "a committee's description (format kpf-committee/1, what `market create --committee` reads), not the committee's object: give the committee's object file, the newest `*-committee.json` that `committee create` or `committee roll` wrote".into(),
        Some(f @ ("kpf-committee-market/1" | "kpf-oracle-market/1")) => format!("a market's file (format {f}), not an object's file: {made}"),
        Some("kpf-key/1") => "a key's file, not an object's file".into(),
        Some("kpf-signed-price/1") => "a signed price (a price note), not an object's file".into(),
        _ if v.get("transaction").is_some() => format!("a transaction's file (`<txid>-tx.json`), not an object's file: {made}"),
        Some(f) => format!("a file of the format {f}, not an object's file (it has no `outpoint`): {made}"),
        None => format!("no `outpoint`: not an object's file: {made}"),
    }
}

/// A KOB order file (an evidence order, an executor's token UTXO): the UTXO as for a pair or an order, and for an ask
/// the custody UTXO that holds its tokens. The redeem script of a KOB order is not on chain until it is spent: take it
/// from KOB's indexer (or build it with `kpf legacy kob-file`), and let `--node` refresh the UTXO facts.
#[derive(Clone, Debug)]
pub struct KobFile {
    pub obj: ObjFile,
    pub custody: Option<ObjFile>,
}

impl KobFile {
    pub fn load(path: &str) -> Result<KobFile, String> {
        let v = read_json(path)?;
        KobFile::from_json(&v).map_err(|e| format!("{path}: {e}"))
    }

    pub fn from_json(v: &Value) -> Result<KobFile, String> {
        let obj = ObjFile::from_json(v)?;
        let custody = match v.get("custody") {
            None | Some(Value::Null) => None,
            Some(c) => Some(ObjFile::from_json(c).map_err(|e| format!("custody: {e}"))?),
        };
        Ok(KobFile { obj, custody })
    }

    pub fn to_json(&self, net: Network) -> Value {
        let mut v = self.obj.to_json(net);
        if let Some(c) = &self.custody {
            v["custody"] = c.to_json(net);
        }
        v
    }

    /// The evidence this file describes: an ask with its custody, or a bid.
    pub fn evidence(&self) -> Result<kpf_protocol::kob::Evidence, String> {
        use kpf_protocol::kob::*;
        match decode_order(&self.obj.redeem).map_err(|e| e.to_string())? {
            KobOrder::Ask(a) => {
                let c = self.custody.as_ref().ok_or("an ask needs its custody UTXO: add a `custody` entry (the token UTXO owned by the ask's covenant id)")?;
                let t = TokenState::decode_redeem(&c.redeem).map_err(|e| format!("custody: {e}"))?;
                Ok(Evidence::Ask {
                    order: LiveAsk { a, value: self.obj.amount, id: self.obj.covenant_id, op: self.obj.op, daa: self.obj.known_daa()? },
                    custody: LiveToken { t, value: c.amount, id: c.covenant_id, op: c.op, daa: c.known_daa().map_err(|e| format!("custody: {e}"))? },
                })
            }
            KobOrder::Bid(b) => Ok(Evidence::Bid { order: LiveBid { b, value: self.obj.amount, id: self.obj.covenant_id, op: self.obj.op, daa: self.obj.known_daa()? } }),
        }
    }

    /// The token holder UTXO this file describes.
    pub fn live_token(&self) -> Result<kpf_protocol::kob::LiveToken, String> {
        let t = kpf_protocol::kob::TokenState::decode_redeem(&self.obj.redeem).map_err(|e| e.to_string())?;
        Ok(kpf_protocol::kob::LiveToken { t, value: self.obj.amount, id: self.obj.covenant_id, op: self.obj.op, daa: self.obj.known_daa()? })
    }
}

/// A UTXO as listed in a funding file or reported by a node.
#[derive(Clone, Debug)]
pub struct ListedUtxo {
    pub op: TransactionOutpoint,
    pub amount: u64,
    pub daa: u64,
    pub spk: Option<ScriptPublicKey>,
    pub covenant_id: Option<Hash>,
}

/// Parses a UTXO list: an array of `{txid, index, amount, daa, covenantId?, scriptPublicKey?}` or of the node's
/// `{outpoint, utxoEntry}` entries
/// (or an object with an `entries` array).
pub fn parse_utxos(v: &Value) -> Result<Vec<ListedUtxo>, String> {
    let arr = match v {
        Value::Array(a) => a.as_slice(),
        Value::Object(o) if o.get("entries").is_some_and(Value::is_array) => o["entries"].as_array().expect("array").as_slice(),
        _ => return Err("expected a JSON array of UTXOs".into()),
    };
    arr.iter()
        .enumerate()
        .map(|(i, e)| {
            let ctx = |m: String| format!("UTXO {i}: {m}");
            if let (Some(op), Some(u)) = (e.get("outpoint"), e.get("utxoEntry")) {
                let spk = u.get("scriptPublicKey").map(spk_value).transpose().map_err(|e| ctx(e.to_string()))?;
                let cov = match u.get("covenantId") {
                    None | Some(Value::Null) => None,
                    Some(c) => Some(Hash::from_bytes(hex32(c.as_str().unwrap_or("")).map_err(|e| ctx(e.to_string()))?)),
                };
                return Ok(ListedUtxo {
                    op: outpoint_from(op).map_err(ctx)?,
                    amount: num(u.get("amount")).ok_or_else(|| ctx("no amount".into()))?,
                    // (A node's entry names its landing; one that does not is refused, never read as DAA 0: review T35-5.)
                    daa: num(u.get("blockDaaScore")).ok_or_else(|| ctx("no blockDaaScore: the coin's landing is not known".into()))?,
                    spk,
                    covenant_id: cov,
                });
            }
            // The simple shape (what `kpf node utxos --out` writes) keeps the covenant flag and, when present, the script, so a
            // covenant-bound UTXO read back from the tool's own file is never funding (review 3 T3).
            let spk = e.get("scriptPublicKey").filter(|v| !v.is_null()).map(spk_value).transpose().map_err(|e| ctx(e.to_string()))?;
            let cov = match e.get("covenantId") {
                None | Some(Value::Null) => None,
                Some(c) => Some(Hash::from_bytes(hex32(c.as_str().unwrap_or("")).map_err(|e| ctx(format!("covenantId: {e}")))?)),
            };
            Ok(ListedUtxo {
                op: outpoint_from(e).map_err(ctx)?,
                amount: num(e.get("amount")).ok_or_else(|| ctx("no amount".into()))?,
                daa: num(e.get("daa").or_else(|| e.get("blockDaaScore"))).unwrap_or(0),
                spk,
                covenant_id: cov,
            })
        })
        .collect()
}

/// A script public key as the node reports it: `"<version><script>"` hex, or `{version, script}`.
fn spk_value(v: &Value) -> kpf_protocol::Result<ScriptPublicKey> {
    match v {
        Value::String(s) => spk_from_hex(s),
        Value::Object(o) => {
            let version = o.get("version").and_then(Value::as_u64).unwrap_or(0) as u16;
            let script = from_hex(o.get("script").and_then(Value::as_str).unwrap_or(""))?;
            Ok(ScriptPublicKey::new(version, script.into()))
        }
        _ => Err(kpf_protocol::Error::Invalid("scriptPublicKey is neither a string nor an object".into())),
    }
}

fn num(v: Option<&Value>) -> Option<u64> {
    match v? {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}

/// The plain UTXOs of `key` among `list`: P2PK to the key (when the script is known) and carrying no covenant id.
pub fn funding_utxos(list: &[ListedUtxo], key: &[u8; 32]) -> Vec<KeyUtxo> {
    list.iter()
        .filter(|u| u.covenant_id.is_none() && u.spk.as_ref().map(|s| p2pk_key(s).as_ref() == Some(key)).unwrap_or(true))
        .map(|u| KeyUtxo { outpoint: u.op, amount: u.amount, daa: u.daa, key: *key })
        .collect()
}

pub fn market_from_file(path: &str) -> Result<Market, String> {
    let v = read_json(path)?;
    let v = v.get("market").unwrap_or(&v);
    Market::from_json(v).map_err(|e| format!("{path}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kpf_protocol::fixtures::*;

    #[test]
    fn object_file_round_trips() {
        let p = pair(pubkey(1), pubkey(2));
        let o = ObjFile {
            op: TransactionOutpoint { transaction_id: TransactionId::from_bytes([7; 32]), index: 2 },
            amount: p.floor() as u64,
            daa: Some(55),
            covenant_id: Hash::from_bytes([9; 32]),
            redeem: p.redeem(),
        };
        let j = o.to_json(Network::Testnet10);
        assert_eq!(j["kind"], "pair");
        let back = ObjFile::from_json(&j).unwrap();
        assert_eq!(back.op, o.op);
        assert_eq!(back.live_pair().unwrap().p, p);
        assert!(back.live_open().is_err());
    }

    /// A file of the live forms keeps its words when a node's facts are written into it.
    #[test]
    fn an_updated_file_keeps_its_words() {
        let p = pair(pubkey(1), pubkey(2));
        let o = ObjFile { op: TransactionOutpoint { transaction_id: TransactionId::from_bytes([7; 32]), index: 2 }, amount: 500, daa: Some(55), covenant_id: Hash::from_bytes([9; 32]), redeem: p.redeem() };
        let mut v = o.to_json(Network::Testnet10);
        v["kind"] = json!("statement of no price");
        v["bilateral"] = json!("00ff");
        v["daa"] = Value::Null;
        let mut want = v.clone();
        want["daa"] = json!(55);
        assert_eq!(o.updated(v), want);
    }

    #[test]
    fn utxo_lists_in_both_shapes() {
        let v = json!([
            {"txid": "11".repeat(32), "index": 1, "amount": 500, "daa": 9},
            {"outpoint": {"transactionId": "22".repeat(32), "index": 0},
             "utxoEntry": {"amount": "700", "scriptPublicKey": spk_hex(&p2pk_spk(&pubkey(3))), "blockDaaScore": 4, "covenantId": null}},
            {"outpoint": {"transactionId": "33".repeat(32), "index": 0},
             "utxoEntry": {"amount": 800, "scriptPublicKey": spk_hex(&p2pk_spk(&pubkey(3))), "blockDaaScore": 4, "covenantId": "44".repeat(32)}},
        ]);
        let l = parse_utxos(&v).unwrap();
        assert_eq!(l.len(), 3);
        let f = funding_utxos(&l, &pubkey(3));
        assert_eq!(f.iter().map(|u| u.amount).collect::<Vec<_>>(), vec![500, 700], "a covenant UTXO is not funding");
        assert!(funding_utxos(&l, &pubkey(4)).iter().all(|u| u.amount == 500), "known scripts of other keys are skipped");
        assert!(parse_utxos(&json!({"x": 1})).is_err());
    }
}
