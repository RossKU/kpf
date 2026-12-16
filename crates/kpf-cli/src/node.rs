//! A minimal blocking Kaspa wRPC client (JSON encoding over a plain websocket): `getBlockDagInfo`,
//! `getUtxosByAddresses`, `submitTransaction`, and the node's notifications on the same connection.
//!
//! The node URL is always given explicitly (`--node ws://host:18210`; 18210 is the JSON wRPC port of a testnet node).
//! There is no default node and no public resolver. Only `ws://` is supported: no TLS code is linked, so reach a remote
//! node through a tunnel you control. All logic is behind the [`Transport`] and [`Wire`] traits, so it is unit-tested
//! offline with a mock; the websocket wire is the only code that touches a socket and it is reached only with `--node`.
//!
//! Framing (workflow-rpc JSON, rusty-kaspa v2.1.0): `-> {"id":1,"method":"getUtxosByAddresses","params":{...}}`,
//! `<- {"id":1,"method":"getUtxosByAddresses","params":{...}}` or `<- {"id":1,"error":{"message":"..."}}`.
//! `getUtxosByAddresses` needs a node started with `--utxoindex`.
//!
//! Notifications (`rpc/wrpc/server/src/router.rs`, `rpc/core/src/api/ops.rs`, `notify/src/scope.rs` of v2.1.0): a
//! subscription is a request of the method `subscribe` (`unsubscribe` ends it) whose params are a `Scope`, an enum
//! written with its variant's name, and whose answer is the listener's id:
//!   `-> {"id":2,"method":"subscribe","params":{"VirtualDaaScoreChanged":{}}}`
//!   `-> {"id":3,"method":"subscribe","params":{"UtxosChanged":{"addresses":["kaspatest:..."]}}}`
//!   `<- {"id":2,"method":"subscribe","params":{"id":7}}`
//! (an empty list of addresses is every address of the chain: it is never sent). A notification is a frame with no id,
//! the method its operation's name and the params the `Notification` enum, written with its variant's name:
//!   `<- {"method":"virtualDaaScoreChangedNotification","params":{"VirtualDaaScoreChanged":{"virtualDaaScore":1234}}}`
//!   `<- {"method":"utxosChangedNotification","params":{"UtxosChanged":{"added":[ENTRY],"removed":[ENTRY]}}}`
//! where ENTRY is a `getUtxosByAddresses` entry (`{"address","outpoint","utxoEntry"}`). The params are read with or
//! without the variant's name around them. `UtxosChanged` needs `--utxoindex`, as `getUtxosByAddresses` does.
//! `VirtualChainChanged` is not subscribed: with the accepted ids it pushes every id of the chain (about 70 bytes a
//! transaction of every user, all the time), which `getVirtualChainFromBlock` gives only when something moved.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::net::TcpStream;
use std::rc::Rc;
use std::time::{Duration, Instant};

use kpf_protocol::network::Network;
use serde_json::{json, Value};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

use crate::files::{parse_utxos, ListedUtxo};
use kaspa_consensus_core::tx::{Transaction, TransactionId};

pub const TIMEOUT: Duration = Duration::from_secs(30);
/// A connection this process keeps is taken again only if it answered within this long: one left idle longer may
/// have been closed by the node, and a new one costs a second.
pub const KEPT_FOR: Duration = Duration::from_secs(15);
/// Addresses per `getUtxosByAddresses` request.
pub const ADDRESS_CHUNK: usize = 50;
/// Addresses per `subscribe` request of `UtxosChanged`.
pub const SUBSCRIBE_CHUNK: usize = 400;
/// A DAA score heard this recently is the present: the node notifies a new score with each block (about ten a
/// second), so a connection that told none for this long is asked (a liveness timeout, not a clock of the chain).
pub const HEARD_FRESH: Duration = Duration::from_secs(3);
/// The most notifications kept waiting to be handed out; past it the oldest go, and whoever listens reads everything
/// again (what they told is kept in [`Heard`] all the same).
pub const QUEUE_MAX: usize = 4_096;
/// Reads kept for a command that waits for its moment (`WsTransport::keep_reads`) answer for this long at the most
/// after they were read; past it the node is asked again.
pub const KEPT_READS_FOR: Duration = Duration::from_secs(60);

/// One request/response exchange.
pub trait Transport {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String>;
    /// `call`, its answer waited for `within` at the most (a chain answer: `follow::ANSWER_WITHIN`). A transport that
    /// keeps no time of its own (a test's) answers as `call` does.
    fn call_within(&mut self, method: &str, params: Value, within: Duration) -> Result<Value, String> {
        let _ = within;
        self.call(method, params)
    }
    /// The DAA score the node last notified on this connection, where the connection listens to it, its network was
    /// checked and a score came within [`HEARD_FRESH`]; none otherwise (then the node is asked).
    fn present_heard(&mut self) -> Option<u64> {
        None
    }
    /// The network was checked on this connection.
    fn mark_checked(&mut self) {}
    /// A new connection to the same node in place of this one (decision 122: an answer refused for its size leaves its
    /// bytes on the connection). A transport that keeps no connection (a test's) goes on as it is.
    fn reopen(&mut self) -> Result<(), String> {
        Ok(())
    }
}

/// One text frame each way: the websocket, or a test's fake.
pub trait Wire {
    fn send(&mut self, text: &str) -> Result<(), String>;
    /// The next text frame, waiting `wait` at the most; `None` where none came in that time.
    fn recv(&mut self, wait: Duration) -> Result<Option<String>, String>;
}

/// A subscription of the node's notifications.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scope {
    /// The virtual DAA score.
    Daa,
    /// The outputs of one address.
    Utxos(String),
}

/// What a notification says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    /// The virtual DAA score.
    Daa(u64),
    /// The addresses of the outputs added and removed, and whether an entry named no address.
    Utxos(BTreeSet<String>, bool),
    /// Another kind, by its name.
    Other(String),
}

/// The kind of a notification frame: its method without `Notification` (`virtualDaaScoreChanged`).
pub fn note_kind(frame: &Value) -> String {
    let m = frame.get("method").and_then(Value::as_str).unwrap_or("?");
    m.strip_suffix("Notification").unwrap_or(m).to_string()
}

/// What a notification frame says. A DAA score's notification without its score, or with one that does not parse, is
/// an error, never DAA 0.
pub fn note_of(frame: &Value) -> Result<Note, String> {
    let p = frame.get("params").cloned().unwrap_or(Value::Null);
    // (rusty-kaspa writes the enum with its variant's name around the body; read bare too.)
    let body = |tag: &str| p.get(tag).cloned().unwrap_or_else(|| p.clone());
    match note_kind(frame).as_str() {
        "virtualDaaScoreChanged" => {
            let b = body("VirtualDaaScoreChanged");
            let v = b.get("virtualDaaScore").ok_or("a notification of the DAA score without its virtualDaaScore: the present is not known by it")?;
            v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).map(Note::Daa).ok_or_else(|| format!("a notification of the DAA score whose virtualDaaScore {v} is not a DAA score: the present is not known by it"))
        }
        "utxosChanged" => {
            let b = body("UtxosChanged");
            let (mut out, mut unnamed) = (BTreeSet::new(), false);
            for k in ["added", "removed"] {
                for e in b.get(k).and_then(Value::as_array).into_iter().flatten() {
                    match e.get("address").and_then(Value::as_str) {
                        Some(a) => {
                            out.insert(a.to_string());
                        }
                        None => unnamed = true,
                    }
                }
            }
            Ok(Note::Utxos(out, unnamed))
        }
        k => Ok(Note::Other(k.to_string())),
    }
}

/// What the notifications of a connection told, kept until the connection ends: whoever reads it keeps its own place
/// (`utxo_seq`), so that a command run inside a loop's round takes nothing from the loop.
#[derive(Clone, Debug, Default)]
pub struct Heard {
    /// The newest DAA score notified, and when it came (a liveness stamp, never a clock of the chain).
    pub daa: Option<u64>,
    pub at: Option<Instant>,
    /// A count of the notifications of outputs, and for each address the count at its last change.
    pub utxo_seq: u64,
    pub touched: BTreeMap<String, u64>,
    /// The count at the last notification of an output of no address, or at the last one dropped from a full queue:
    /// whoever listens reads everything again.
    pub blind: u64,
}

impl Heard {
    /// The addresses whose outputs changed after the count `mark`, and whether something unplaced came after it.
    pub fn since(&self, mark: u64) -> (BTreeSet<String>, bool) {
        (self.touched.iter().filter(|(_, s)| **s > mark).map(|(a, _)| a.clone()).collect(), self.blind > mark)
    }
}

/// What this process asked of nodes and heard from them (`load_line`). Kept by thread: the tool runs one, and the
/// tests run side by side.
#[derive(Clone, Debug, Default)]
pub struct Load {
    pub connections: u64,
    pub requests: BTreeMap<String, u64>,
    pub notes: BTreeMap<String, u64>,
    pub sent_bytes: u64,
    pub recv_bytes: u64,
    /// Answers given from reads kept before a command's moment (`WsTransport::keep_reads`): nothing asked of the node.
    pub kept: u64,
}

thread_local! {
    static LOAD: RefCell<Load> = RefCell::new(Load::default());
    /// The tests' node: where it is set, a connection is made of it and no socket is opened.
    static TEST_WIRE: RefCell<Option<Box<dyn FnMut(&str) -> Result<Box<dyn Wire>, String>>>> = RefCell::new(None);
    /// A test's time a heard score stays the present, in place of [`HEARD_FRESH`] (`set_test_heard_fresh`).
    static TEST_FRESH: std::cell::Cell<Option<Duration>> = const { std::cell::Cell::new(None) };
}

/// For a test that counts what is asked of its node: a heard score is the present for `d` of this machine's clock in
/// place of [`HEARD_FRESH`] (`None`: as built), so that the count does not hang on how fast the machine runs a round.
pub fn set_test_heard_fresh(d: Option<Duration>) {
    TEST_FRESH.with(|c| c.set(d));
}

/// What this thread asked of nodes and heard from them so far.
pub fn load() -> Load {
    LOAD.with(|l| l.borrow().clone())
}

/// Begins the count again (a test).
pub fn load_reset() {
    LOAD.with(|l| *l.borrow_mut() = Load::default());
}

fn count(f: impl FnOnce(&mut Load)) {
    LOAD.with(|l| f(&mut l.borrow_mut()));
}

/// The count as one line: connections opened, requests by method, notifications by kind, bytes each way (the text of
/// the frames).
pub fn load_line() -> String {
    let l = load();
    let list = |m: &BTreeMap<String, u64>| if m.is_empty() { "none".to_string() } else { m.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", ") };
    format!(
        "node load: {} connection(s) opened; {} request(s) ({}); {} notification(s) ({}); {} bytes sent, {} received",
        l.connections,
        l.requests.values().sum::<u64>(),
        list(&l.requests),
        l.notes.values().sum::<u64>(),
        list(&l.notes),
        l.sent_bytes,
        l.recv_bytes
    )
}

/// Whether this thread's connections are the tests' (`set_test_wire`).
pub fn has_test_wire() -> bool {
    TEST_WIRE.with(|w| w.borrow().is_some())
}

/// The tests' node: every connection of this thread is made by `f` (given the URL) until it is taken away (`None`).
pub fn set_test_wire(f: Option<Box<dyn FnMut(&str) -> Result<Box<dyn Wire>, String>>>) {
    TEST_WIRE.with(|w| *w.borrow_mut() = f);
}

/// Checks a node URL: explicit, `ws://`, no credentials in the clear in messages.
pub fn check_url(url: &str) -> Result<(), String> {
    let u = url.trim();
    if u.is_empty() {
        return Err("--node needs a ws:// URL (there is no default node)".into());
    }
    if u.starts_with("wss://") || u.starts_with("https://") {
        return Err("only ws:// node URLs are supported (no TLS is linked); reach a remote node through a tunnel you control".into());
    }
    if !u.starts_with("ws://") {
        return Err(format!("`{}` is not a ws:// URL", shown(u)));
    }
    Ok(())
}

/// A URL as messages show it: scheme, host and port only.
pub fn shown(url: &str) -> String {
    let (scheme, rest) = url.split_once("://").unwrap_or(("", url));
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    if scheme.is_empty() {
        host.to_string()
    } else {
        format!("{scheme}://{host}")
    }
}

/// What one incoming frame means for the awaited request.
#[derive(Debug, PartialEq)]
pub enum Reply {
    Other,
    Ok(Value),
}

pub fn request(id: u64, method: &str, params: Value) -> Value {
    json!({ "id": id, "method": method, "params": params })
}

pub fn parse_reply(text: &str, id: u64) -> Result<Reply, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("unexpected reply (not JSON: {e})"))?;
    if v.get("id").and_then(Value::as_u64) != Some(id) {
        return Ok(Reply::Other);
    }
    if let Some(err) = v.get("error").filter(|e| !e.is_null()) {
        let msg = err.get("message").and_then(Value::as_str).map(str::to_owned).unwrap_or_else(|| err.to_string());
        return Err(format!("node rejected the request: {msg}"));
    }
    match v.get("params") {
        Some(p) => Ok(Reply::Ok(p.clone())),
        None => Err(format!("unexpected reply: no params or error in {text}")),
    }
}

/// The websocket as a [`Wire`].
struct TungWire {
    ws: WebSocket<MaybeTlsStream<TcpStream>>,
    url: String,
}

fn timed_out(e: &std::io::Error) -> bool {
    matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut)
}

impl Wire for TungWire {
    fn send(&mut self, text: &str) -> Result<(), String> {
        self.ws.send(Message::text(text.to_string())).map_err(|e| format!("node {}: {e}", shown(&self.url)))
    }

    fn recv(&mut self, wait: Duration) -> Result<Option<String>, String> {
        // (A read that does not wait is a non-blocking one: a read timeout of a millisecond may be held longer by the
        // system.)
        let quick = wait <= Duration::from_millis(10);
        let end = Instant::now() + wait;
        loop {
            let left = end.saturating_duration_since(Instant::now()).max(Duration::from_millis(1));
            if let MaybeTlsStream::Plain(s) = self.ws.get_mut() {
                if quick {
                    let _ = s.set_nonblocking(true);
                } else {
                    let _ = s.set_read_timeout(Some(left));
                }
            }
            let r = self.ws.read();
            if quick {
                if let MaybeTlsStream::Plain(s) = self.ws.get_mut() {
                    let _ = s.set_nonblocking(false);
                }
            }
            match r {
                Ok(Message::Text(t)) => return Ok(Some(t.to_string())),
                Ok(Message::Close(_)) => return Err(format!("node {} closed the connection", shown(&self.url))),
                // (The pong is queued by the read: sent now.)
                Ok(Message::Ping(_)) => {
                    let _ = self.ws.flush();
                }
                Ok(_) => {}
                Err(tungstenite::Error::Io(e)) if timed_out(&e) => return Ok(None),
                Err(e) => return Err(format!("node {}: {e}", shown(&self.url))),
            }
            if quick || Instant::now() >= end {
                return Ok(None);
            }
        }
    }
}

/// What one incoming frame is.
#[derive(Debug, PartialEq)]
pub enum Frame {
    /// The answer of the request of this id: its params, or the node's refusal.
    Reply(u64, Result<Value, String>),
    /// A notification (no id).
    Note(Value),
    Other,
}

pub fn frame_of(text: &str) -> Result<Frame, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("unexpected frame (not JSON: {e})"))?;
    if let Some(id) = v.get("id").and_then(Value::as_u64) {
        return Ok(Frame::Reply(id, parse_reply(text, id).and_then(|r| match r {
            Reply::Ok(p) => Ok(p),
            Reply::Other => Err("unexpected reply".into()),
        })));
    }
    if v.get("id").is_none_or(Value::is_null) && v.get("method").and_then(Value::as_str).is_some() {
        return Ok(Frame::Note(v));
    }
    Ok(Frame::Other)
}

struct Socket {
    wire: Box<dyn Wire>,
    next: u64,
    /// When it last answered or notified; `None` once it failed or was closed.
    answered: Option<Instant>,
    /// The network was checked on this connection.
    checked: bool,
    /// The notifications not yet handed out, the oldest first (a DAA score's replaces the one just before it).
    queue: VecDeque<Value>,
    heard: Heard,
    /// The scopes subscribed, each with how many hold it: a scope is sent once, and ended when the last lets go.
    subs: BTreeMap<Scope, usize>,
    /// What a command that waits for its moment read before it waited (`WsTransport::keep_reads`).
    kept: Option<Kept>,
}

/// What a command that waits for its moment (`--next-grid`: the next reading of the price grid) read before it waited:
/// the outputs of each address as the node listed them, with the count of notifications of outputs when they were read,
/// and the node's fee estimate. An address is answered from here while no notification of its outputs came after that
/// count (nor one that names no address), its outputs subscribed for as long as they are kept. Nothing is answered from
/// here once a transaction is sent on the connection, or `KEPT_READS_FOR` after they were read.
#[derive(Default)]
struct Kept {
    utxos: BTreeMap<String, (u64, Vec<Value>)>,
    fee: Option<Value>,
    at: Option<Instant>,
}

impl Socket {
    fn new(wire: Box<dyn Wire>) -> Socket {
        count(|l| l.connections += 1);
        Socket { wire, next: 1, answered: None, checked: false, queue: VecDeque::new(), heard: Heard::default(), subs: BTreeMap::new(), kept: None }
    }

    fn send(&mut self, text: &str) -> Result<(), String> {
        count(|l| l.sent_bytes += text.len() as u64);
        self.wire.send(text)
    }

    /// One frame within `wait`, counted; a notification is taken into `heard` and queued.
    fn recv(&mut self, wait: Duration) -> Result<Option<Frame>, String> {
        let Some(t) = self.wire.recv(wait)? else { return Ok(None) };
        count(|l| l.recv_bytes += t.len() as u64);
        let f = frame_of(&t)?;
        if let Frame::Note(v) = &f {
            self.answered = Some(Instant::now());
            self.take_note(v.clone());
        }
        Ok(Some(f))
    }

    fn take_note(&mut self, v: Value) {
        let kind = note_kind(&v);
        count(|l| *l.notes.entry(kind).or_default() += 1);
        match note_of(&v) {
            Ok(Note::Daa(d)) => {
                self.heard.daa = Some(d);
                self.heard.at = Some(Instant::now());
                if self.queue.back().is_some_and(|b| matches!(note_of(b), Ok(Note::Daa(_)))) {
                    self.queue.pop_back();
                }
            }
            Ok(Note::Utxos(addrs, unnamed)) => {
                self.heard.utxo_seq += 1;
                let s = self.heard.utxo_seq;
                for a in addrs {
                    self.heard.touched.insert(a, s);
                }
                if unnamed {
                    self.heard.blind = s;
                }
            }
            _ => {}
        }
        if self.queue.len() >= QUEUE_MAX {
            self.queue.pop_front();
            self.heard.utxo_seq += 1;
            self.heard.blind = self.heard.utxo_seq;
        }
        self.queue.push_back(v);
    }

    /// Every frame that has come already, taken in.
    fn drain(&mut self) -> Result<(), String> {
        while self.recv(Duration::from_millis(1))?.is_some() {}
        Ok(())
    }
}

thread_local! {
    /// The one connection this thread keeps (docs 15.22 (a)): a command sent again after a collision, and the rounds
    /// of a loop, do not connect anew. Kept only once its node was checked to run testnet-10.
    static KEPT: RefCell<Option<(String, Rc<RefCell<Socket>>)>> = const { RefCell::new(None) };
}

/// The websocket transport.
pub struct WsTransport {
    s: Rc<RefCell<Socket>>,
    url: String,
}

impl WsTransport {
    pub fn connect(url: &str) -> Result<WsTransport, String> {
        check_url(url)?;
        if let Some(w) = TEST_WIRE.with(|t| t.borrow_mut().as_mut().map(|f| f(url))) {
            return Ok(WsTransport::with_wire(w?, url));
        }
        let (mut ws, _) = tungstenite::connect(url.trim()).map_err(|e| format!("cannot connect to the node {}: {e}", shown(url)))?;
        if let MaybeTlsStream::Plain(s) = ws.get_mut() {
            let _ = s.set_read_timeout(Some(TIMEOUT));
            let _ = s.set_write_timeout(Some(TIMEOUT));
        }
        Ok(WsTransport::with_wire(Box::new(TungWire { ws, url: url.to_string() }), url))
    }

    /// A connection over any wire (a test's fake).
    pub fn with_wire(wire: Box<dyn Wire>, url: &str) -> WsTransport {
        WsTransport { s: Rc::new(RefCell::new(Socket::new(wire))), url: url.to_string() }
    }

    /// The next notification, waiting `wait` at the most for one: `Ok(None)` where none came; `Ok(Some(Err))` where it
    /// does not parse (a DAA score's without its score: never read as 0); `Err` where the connection failed.
    pub fn next_note(&mut self, wait: Duration) -> Result<Option<Result<Note, String>>, String> {
        let mut s = self.s.borrow_mut();
        let end = Instant::now() + wait;
        loop {
            if let Some(v) = s.queue.pop_front() {
                return Ok(Some(note_of(&v)));
            }
            let left = end.saturating_duration_since(Instant::now());
            match s.recv(left).inspect_err(|_| s.answered = None)? {
                Some(_) => continue,
                None => return Ok(None),
            }
        }
    }

    /// What the notifications told so far (every frame that has come taken in first).
    pub fn heard(&mut self) -> Result<Heard, String> {
        let mut s = self.s.borrow_mut();
        s.drain().inspect_err(|_| s.answered = None)?;
        Ok(s.heard.clone())
    }

    /// Whether `scope` is subscribed on this connection.
    pub fn listens(&self, scope: &Scope) -> bool {
        self.s.borrow().subs.get(scope).is_some_and(|n| *n > 0)
    }

    /// Subscribes `scopes`: those not yet held are sent (one request for the DAA score, one for each
    /// [`SUBSCRIBE_CHUNK`] addresses), and every one of them is held once more. A refusal of the node is said as it
    /// came, and nothing of that request is held.
    pub fn subscribe(&mut self, scopes: &[Scope]) -> Result<(), String> {
        let new: Vec<Scope> = scopes.iter().filter(|x| !self.listens(x)).cloned().collect::<BTreeSet<_>>().into_iter().collect();
        if new.contains(&Scope::Daa) {
            self.call("subscribe", json!({ "VirtualDaaScoreChanged": {} }))?;
            self.s.borrow_mut().subs.insert(Scope::Daa, 0);
        }
        let addrs: Vec<String> = new.iter().filter_map(|x| if let Scope::Utxos(a) = x { Some(a.clone()) } else { None }).collect();
        for chunk in addrs.chunks(SUBSCRIBE_CHUNK) {
            utxo_scope_holds(chunk)?;
            self.call("subscribe", json!({ "UtxosChanged": { "addresses": chunk } }))?;
            for a in chunk {
                self.s.borrow_mut().subs.insert(Scope::Utxos(a.clone()), 0);
            }
        }
        let mut s = self.s.borrow_mut();
        for x in scopes {
            if let Some(n) = s.subs.get_mut(x) {
                *n += 1;
            }
        }
        Ok(())
    }

    /// Lets go of `scopes` once each; those nobody holds any more are ended at the node.
    pub fn unsubscribe(&mut self, scopes: &[Scope]) -> Result<(), String> {
        let mut gone = vec![];
        {
            let mut s = self.s.borrow_mut();
            for x in scopes {
                if let Some(n) = s.subs.get_mut(x) {
                    *n = n.saturating_sub(1);
                    if *n == 0 {
                        s.subs.remove(x);
                        gone.push(x.clone());
                    }
                }
            }
        }
        if gone.contains(&Scope::Daa) {
            self.call("unsubscribe", json!({ "VirtualDaaScoreChanged": {} }))?;
        }
        let addrs: Vec<String> = gone.iter().filter_map(|x| if let Scope::Utxos(a) = x { Some(a.clone()) } else { None }).collect();
        for chunk in addrs.chunks(SUBSCRIBE_CHUNK) {
            utxo_scope_holds(chunk)?;
            self.call("unsubscribe", json!({ "UtxosChanged": { "addresses": chunk } }))?;
        }
        Ok(())
    }

    /// The connection to this URL that was kept and has not failed, and whether it answered within `KEPT_FOR`
    /// (where it did not, whoever takes it asks the node something first: `Node::check_network`).
    pub fn kept(url: &str) -> Option<(WsTransport, bool)> {
        KEPT.with(|k| {
            let mut k = k.borrow_mut();
            let age = k.as_ref().filter(|(u, _)| u == url.trim()).and_then(|(_, s)| s.borrow().answered.map(|t| t.elapsed()));
            let Some(age) = age else {
                *k = None;
                return None;
            };
            k.as_ref().map(|(u, s)| (WsTransport { s: s.clone(), url: u.clone() }, age < KEPT_FOR))
        })
    }

    /// Lets go of the kept connection.
    pub fn forget() {
        KEPT.with(|k| *k.borrow_mut() = None);
    }

    /// Keeps this connection for whoever connects to its URL next in this thread. Call it only after
    /// `Node::check_network` passed on it.
    pub fn keep(&self) {
        KEPT.with(|k| *k.borrow_mut() = Some((self.url.trim().to_string(), self.s.clone())));
    }

    /// Reads the outputs of `addresses` (a request each) and, where `fee`, the node's fee estimate, before a command's
    /// moment, and keeps them for what this connection is asked next (`Kept`): the outputs of each address are
    /// subscribed first, so that a change of them drops its read. How many outputs were read. A node that notifies no
    /// outputs keeps nothing (its refusal is the error), and an address it does not answer leaves nothing held.
    pub fn keep_reads(&mut self, addresses: &[String], fee: bool) -> Result<usize, String> {
        let scopes: Vec<Scope> = addresses.iter().map(|a| Scope::Utxos(a.clone())).collect();
        self.subscribe(&scopes)?;
        let read = (|| -> Result<(Kept, usize), String> {
            let mark = self.heard()?.utxo_seq;
            let (mut k, mut n) = (Kept::default(), 0);
            for a in addresses {
                let p = self.call_node("getUtxosByAddresses", json!({ "addresses": [a] }), TIMEOUT)?;
                let entries = p.get("entries").and_then(Value::as_array).cloned().unwrap_or_default();
                n += entries.len();
                k.utxos.insert(a.clone(), (mark, entries));
            }
            // (An estimate the node does not give is asked again when the command needs it.)
            if fee {
                k.fee = self.call_node("getFeeEstimate", json!({}), TIMEOUT).ok();
            }
            k.at = Some(Instant::now());
            Ok((k, n))
        })();
        match read {
            Ok((k, n)) => {
                self.s.borrow_mut().kept = Some(k);
                Ok(n)
            }
            Err(x) => {
                let _ = self.unsubscribe(&scopes);
                Err(x)
            }
        }
    }

    /// Lets go of the reads `keep_reads` kept and of the subscription of their addresses.
    pub fn let_go_reads(&mut self, addresses: &[String]) {
        self.s.borrow_mut().kept = None;
        let scopes: Vec<Scope> = addresses.iter().map(|a| Scope::Utxos(a.clone())).collect();
        let _ = self.unsubscribe(&scopes);
    }

    /// The answer of `method` from the reads kept (`Kept`), where they hold it: the outputs of addresses all kept and
    /// none of them changed since (what came on the connection taken in first), or the fee estimate.
    fn from_kept(&mut self, method: &str, params: &Value) -> Option<Value> {
        let mut s = self.s.borrow_mut();
        if s.kept.as_ref()?.at.is_none_or(|t| t.elapsed() > KEPT_READS_FOR) {
            s.kept = None;
            return None;
        }
        let v = match method {
            "getFeeEstimate" => s.kept.as_ref()?.fee.clone(),
            "getUtxosByAddresses" => {
                let addrs: Vec<String> = params.get("addresses")?.as_array()?.iter().map(|a| a.as_str().map(str::to_owned)).collect::<Option<_>>()?;
                if s.drain().is_err() {
                    s.answered = None;
                    return None;
                }
                let s = &*s;
                let k = s.kept.as_ref()?;
                let mut entries = vec![];
                for a in &addrs {
                    let (mark, e) = k.utxos.get(a)?;
                    if s.heard.blind > *mark || s.heard.touched.get(a).is_some_and(|t| t > mark) {
                        return None;
                    }
                    entries.extend(e.iter().cloned());
                }
                Some(json!({ "entries": entries }))
            }
            _ => None,
        };
        if v.is_some() {
            count(|l| l.kept += 1);
        }
        v
    }

    /// One request of the node, its answer waited for `within` at the most.
    fn call_node(&mut self, method: &str, params: Value, within: Duration) -> Result<Value, String> {
        let mut s = self.s.borrow_mut();
        let id = s.next;
        s.next += 1;
        s.answered = None;
        count(|l| *l.requests.entry(method.to_string()).or_default() += 1);
        s.send(&request(id, method, params).to_string())?;
        let began = Instant::now();
        loop {
            let left = within.saturating_sub(began.elapsed());
            if left.is_zero() {
                return Err(format!("node {} did not answer {method} within {} s", shown(&self.url), within.as_secs()));
            }
            // (A notification that comes while the answer is awaited is kept for whoever listens.)
            match s.recv(left).map_err(|e| if e.contains("closed the connection") { format!("{e} before answering") } else { e })? {
                // (A refusal by the node is an answer: the connection is as good as it was.)
                Some(Frame::Reply(got, r)) if got == id => {
                    s.answered = Some(Instant::now());
                    return r;
                }
                _ => continue,
            }
        }
    }
}

/// A list of addresses for a `UtxosChanged` scope: never empty, which is every address of the chain.
fn utxo_scope_holds(addrs: &[String]) -> Result<(), String> {
    if addrs.is_empty() || addrs.iter().any(|a| a.trim().is_empty()) {
        return Err("REFUSED: a subscription of outputs names no address, and the node would notify every output of the chain".into());
    }
    Ok(())
}

impl Transport for WsTransport {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.call_within(method, params, TIMEOUT)
    }

    fn call_within(&mut self, method: &str, params: Value, within: Duration) -> Result<Value, String> {
        // (What a command that waited for its moment read before it waited: `keep_reads`.)
        if let Some(v) = self.from_kept(method, &params) {
            return Ok(v);
        }
        // (A transaction sent: what was read before it may be the node's no more.)
        if method.starts_with("submitTransaction") {
            self.s.borrow_mut().kept = None;
        }
        self.call_node(method, params, within)
    }

    fn present_heard(&mut self) -> Option<u64> {
        let mut s = self.s.borrow_mut();
        if !s.checked || !s.subs.get(&Scope::Daa).is_some_and(|n| *n > 0) {
            return None;
        }
        if s.drain().is_err() {
            s.answered = None;
            return None;
        }
        let fresh = TEST_FRESH.with(|c| c.get()).unwrap_or(HEARD_FRESH);
        s.heard.at.filter(|t| t.elapsed() < fresh).and(s.heard.daa)
    }

    fn mark_checked(&mut self) {
        self.s.borrow_mut().checked = true;
    }

    fn reopen(&mut self) -> Result<(), String> {
        // (The old connection is failed for whoever kept it, and let go: `kept` gives it to nobody again.)
        self.s.borrow_mut().answered = None;
        let fresh = WsTransport::connect(&self.url)?;
        self.s = fresh.s;
        Ok(())
    }
}

/// Which of `len` things alike a command takes, from the clock's nanoseconds and the process's number: every
/// bit of the two reaches the answer. (They were XORed and taken modulo `len`: a Windows clock counts in hundreds
/// of nanoseconds and its process numbers are multiples of four, so the answer was a multiple of four, and sixteen
/// copies were four. Found after live run 30: four commands over sixteen copies, two met.)
/// The transactions this process had a node accept. A command that is run again for a refusal (a copy another
/// transaction took, a coin that landed too early) is run again only where it sent nothing: an order of several
/// transactions that is run again whole buys twice. Review T26, A.
pub static SENT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub fn pick_of(nanos: u64, pid: u32, len: usize) -> usize {
    let mut z = nanos ^ ((pid as u64) << 32) ^ 0x9e37_79b9_7f4a_7c15;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    (z % len.max(1) as u64) as usize
}

/// `pick_of` at this moment, in this process.
pub fn pick(len: usize) -> usize {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    pick_of(nanos, std::process::id(), len)
}

/// How long a command waits for the transaction that took a copy of a script it took too to be in a block, and how
/// often it asks (docs/LIVE-35.md, its second note: on a busy node a copy is taken for as long as its last spender
/// waits).
pub const SPENT_WAIT: Duration = Duration::from_secs(60);
pub const SPENT_ASK: Duration = Duration::from_secs(2);

/// The waiting transaction a refusal for an output another transaction spent names (rusty-kaspa v2.1.0
/// `RejectDoubleSpendInMempool`: "output (TXID, INDEX) already spent by transaction ID in the mempool").
pub fn spender_named(refusal: &str) -> Option<String> {
    let rest = refusal.split("already spent by transaction ").nth(1)?;
    let id: String = rest.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    (id.len() == 64).then_some(id)
}

/// The id of the very transaction a refusal says the node holds already (`is already in the mempool`, `was already
/// accepted by the consensus`): the same transaction sent before, by this tool or another loop that built it the same
/// (LIVE-53, 1), which is sent, not refused. A refusal of another transaction spending the same outputs names its own
/// words (`already spent by transaction`) and is not this.
pub fn held_already(refusal: &str) -> Option<String> {
    if !(refusal.contains("is already in the mempool") || refusal.contains("was already accepted by the consensus")) {
        return None;
    }
    let rest = refusal.split("Rejected transaction ").nth(1)?;
    let id: String = rest.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    (id.len() == 64 && rest[64..].starts_with(": transaction ") && rest[78..].starts_with(&id)).then_some(id)
}

/// Node operations on any transport.
pub struct Node<T: Transport> {
    pub t: T,
}

impl<T: Transport> Node<T> {
    pub fn new(t: T) -> Node<T> {
        Node { t }
    }

    /// The node must run testnet-10; anything else (mainnet above all) is refused before anything is signed or sent.
    /// Returns the present: on a connection whose network was checked and that listens to the DAA score, the score it
    /// last notified ([`Transport::present_heard`]), and nothing is asked.
    pub fn check_network(&mut self) -> Result<u64, String> {
        if let Some(d) = self.t.present_heard() {
            return Ok(d);
        }
        let p = self.t.call("getBlockDagInfo", json!({}))?;
        let n = p.get("network").and_then(Value::as_str).ok_or("getBlockDagInfo names no network")?;
        Network::parse(n).map_err(|e| format!("the node runs `{n}`: {e}"))?;
        let d = present_of(&p)?;
        self.t.mark_checked();
        Ok(d)
    }

    /// A new connection to the same node (decision 122), its network checked again.
    pub fn reopen(&mut self) -> Result<(), String> {
        self.t.reopen()?;
        self.check_network().map(|_| ())
    }

    /// A parameterless call, for `node daa`.
    pub fn t_call(&mut self, method: &str) -> Result<Value, String> {
        self.t.call(method, json!({}))
    }

    pub fn utxos(&mut self, addresses: &[String]) -> Result<Vec<ListedUtxo>, String> {
        let mut out = vec![];
        for chunk in addresses.chunks(ADDRESS_CHUNK) {
            let p = self.t.call("getUtxosByAddresses", json!({ "addresses": chunk }))?;
            let entries = p.get("entries").cloned().unwrap_or(Value::Array(vec![]));
            out.extend(parse_utxos(&entries)?);
        }
        Ok(out)
    }

    /// The outpoints ("txid:index") that transactions waiting at the node spend from `addresses`. The node's list
    /// of unspent outputs shows such an output until its spender is in a block, and a second transaction that
    /// spends it is refused (live run 28: commands that picked the same copy of a script). What the answer does
    /// not show in the form read here is no outpoint.
    pub fn waiting_spends(&mut self, addresses: &[String]) -> Result<std::collections::HashSet<String>, String> {
        let p = self.t.call("getMempoolEntriesByAddresses", json!({ "addresses": addresses, "includeOrphanPool": true, "filterTransactionPool": false }))?;
        let mut out = std::collections::HashSet::new();
        for e in p.get("entries").and_then(Value::as_array).into_iter().flatten() {
            for s in e.get("sending").and_then(Value::as_array).into_iter().flatten() {
                for i in s.pointer("/transaction/inputs").and_then(Value::as_array).into_iter().flatten() {
                    let id = i.pointer("/previousOutpoint/transactionId").and_then(Value::as_str);
                    let ix = i.pointer("/previousOutpoint/index").and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())));
                    if let (Some(id), Some(ix)) = (id, ix) {
                        out.insert(format!("{id}:{ix}"));
                    }
                }
            }
        }
        Ok(out)
    }

    /// Whether the node holds the transaction `id` waiting (`getMempoolEntry`, the orphans with it); its refusal
    /// "not found" is a no.
    pub fn waiting(&mut self, id: &str) -> Result<bool, String> {
        match self.t.call("getMempoolEntry", json!({ "transactionId": id, "includeOrphanPool": true, "filterTransactionPool": false })) {
            Ok(_) => Ok(true),
            Err(x) if x.contains("not found") => Ok(false),
            Err(x) => Err(x),
        }
    }

    /// Waits until the node holds `id` waiting no more (it is in a block, or it was dropped), asking every `every`,
    /// `bound` at the most (`sleep` sleeps): how long it waited, or `None` where it still waits.
    pub fn wait_out(&mut self, id: &str, every: Duration, bound: Duration, sleep: &dyn Fn(Duration)) -> Result<Option<Duration>, String> {
        let mut waited = Duration::ZERO;
        loop {
            if !self.waiting(id)? {
                return Ok(Some(waited));
            }
            if waited >= bound {
                return Ok(None);
            }
            sleep(every);
            waited += every;
        }
    }

    /// The virtual DAA score and the sink (the chain's newest block), after the check of the network.
    pub fn dag(&mut self) -> Result<(u64, String), String> {
        let p = self.t.call("getBlockDagInfo", json!({}))?;
        let n = p.get("network").and_then(Value::as_str).ok_or("getBlockDagInfo names no network")?;
        Network::parse(n).map_err(|e| format!("the node runs `{n}`: {e}"))?;
        let daa = present_of(&p)?;
        self.t.mark_checked();
        let sink = p.get("sink").and_then(Value::as_str).ok_or("getBlockDagInfo names no sink")?.to_string();
        Ok((daa, sink))
    }

    /// Any call of the node, by its name and parameters (research probes read what no command reads yet).
    pub fn raw(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.t.call(method, params)
    }

    pub fn sink_blue(&mut self) -> Result<u64, String> {
        let p = self.t.call("getSinkBlueScore", json!({}))?;
        num(p.get("blueScore")).ok_or_else(|| format!("no blueScore in {p}"))
    }

    /// Which chain block accepted which transaction, from the block `start` on: `getVirtualChainFromBlock` with the
    /// accepted ids and nothing else of the transactions (about 70 bytes each, of every user of the chain; the whole
    /// transactions, which `getVirtualChainFromBlockV2` gives, are thirty times that). The node answers a batch of
    /// chain blocks at a time.
    pub fn chain_ids(&mut self, start: &str) -> Result<IdStep, String> {
        self.chain_ids_at(start, None, TIMEOUT)
    }

    /// `chain_ids` bounded: `min_conf` is the request's `minConfirmationCount` (the node keeps an added chain block
    /// only while the sink's blue score less the block's is above it: a window of blue score, `follow::Window`), and
    /// the answer is waited for `within` at the most.
    pub fn chain_ids_at(&mut self, start: &str, min_conf: Option<u64>, within: Duration) -> Result<IdStep, String> {
        let p = self.t.call_within("getVirtualChainFromBlock", json!({ "startHash": start, "includeAcceptedTransactionIds": true, "minConfirmationCount": min_conf }), within)?;
        let bytes = p.to_string().len();
        let none = vec![];
        let text = |v: &Value| v.as_str().map(str::to_owned);
        let groups = p
            .get("acceptedTransactionIds")
            .and_then(Value::as_array)
            .unwrap_or(&none)
            .iter()
            .filter_map(|g| Some((text(g.get("acceptingBlockHash")?)?, g.get("acceptedTransactionIds")?.as_array()?.iter().filter_map(text).collect::<Vec<_>>())))
            .collect();
        let added = p.get("addedChainBlockHashes").and_then(Value::as_array).unwrap_or(&none);
        let removed = p.get("removedChainBlockHashes").and_then(Value::as_array).unwrap_or(&none).iter().filter_map(text).collect();
        Ok(IdStep { groups, tip: added.last().and_then(text), added: added.len(), bytes, hashes: added.iter().filter_map(text).collect(), removed })
    }

    /// A block: its header and merge set, and with `bodies` its transactions. Returns it with the answer's size.
    pub fn block(&mut self, hash: &str, bodies: bool) -> Result<(Value, usize), String> {
        let p = self.t.call("getBlock", json!({ "hash": hash, "includeTransactions": bodies }))?;
        let bytes = p.to_string().len();
        Ok((p.get("block").cloned().ok_or_else(|| format!("no block in the answer for {hash}"))?, bytes))
    }

    /// Submits a transaction (`RpcTransaction` JSON) and returns the id the node reports.
    pub fn submit(&mut self, rpc_tx: &Value) -> Result<String, String> {
        let p = match self.t.call("submitTransaction", json!({ "transaction": rpc_tx, "allowOrphan": false })) {
            Ok(p) => p,
            Err(x) => match held_already(&x) {
                Some(id) => {
                    eprintln!("the node holds this transaction already ({}): sent before, by this tool or another that built it the same", &id[..16]);
                    json!({ "transactionId": id })
                }
                None => return Err(x),
            },
        };
        let id = p.get("transactionId").and_then(Value::as_str).map(str::to_owned).ok_or_else(|| format!("no transactionId in {p}"))?;
        SENT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(id)
    }

    /// Submits a transaction as the replacement of the waiting one it conflicts with (rusty-kaspa's
    /// `submitTransactionReplacement`: it must pay a higher rate than what it replaces). Review IR3-4: to be confirmed
    /// on testnet-10.
    pub fn submit_replacement(&mut self, rpc_tx: &Value) -> Result<String, String> {
        let p = self.t.call("submitTransactionReplacement", json!({ "transaction": rpc_tx }))?;
        let id = p.get("transactionId").and_then(Value::as_str).map(str::to_owned).ok_or_else(|| format!("no transactionId in {p}"))?;
        SENT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(id)
    }
}

/// Where a node notifies nothing, a wait asks it this seldom (never every second).
pub const SLOW_ASK: Duration = Duration::from_secs(5);

impl Node<WsTransport> {
    /// Waits until `done` holds of the node's DAA score, `bound` at the most (a limit of the wait, not a clock of the
    /// chain): the score where it held, or `None`. The score is listened to on this connection while it waits (held,
    /// and let go after); where the node notifies none, that is said and it is asked every [`SLOW_ASK`].
    pub fn wait_daa(&mut self, bound: Duration, done: &mut dyn FnMut(u64) -> bool) -> Result<Option<u64>, String> {
        let listening = match self.t.subscribe(&[Scope::Daa]) {
            Ok(()) => true,
            Err(x) => {
                println!("the node does not notify its DAA score ({x}): it is asked every {} s while this waits", SLOW_ASK.as_secs());
                false
            }
        };
        let began = Instant::now();
        let r = (|| loop {
            let d = self.check_network()?;
            if done(d) {
                return Ok(Some(d));
            }
            let left = bound.saturating_sub(began.elapsed());
            if left.is_zero() {
                return Ok(None);
            }
            if listening {
                self.t.next_note(left.min(Duration::from_secs(1)))?;
            } else {
                std::thread::sleep(left.min(SLOW_ASK));
            }
        })();
        if listening {
            let _ = self.t.unsubscribe(&[Scope::Daa]);
        }
        r
    }
}

/// Waits until `done` holds (it asks the node what it needs), `bound` at the most: asked once at the start, and again
/// each time the outputs of `address` change, as notified on the connection (the address held while it waits, and
/// let go after); where the node notifies no outputs, asked every [`SLOW_ASK`]. Whether it held.
pub fn wait_outputs(node: &mut Option<Node<WsTransport>>, address: &str, bound: Duration, done: &mut dyn FnMut(&mut Option<Node<WsTransport>>) -> Result<bool, String>) -> Result<bool, String> {
    let scope = [Scope::Utxos(address.to_string())];
    let listening = match node.as_mut().map(|n| n.t.subscribe(&scope)) {
        Some(Ok(())) => true,
        Some(Err(x)) => {
            println!("the node does not notify outputs ({x}): asked every {} s while this waits", SLOW_ASK.as_secs());
            false
        }
        None => false,
    };
    let began = Instant::now();
    let r = (|| -> Result<bool, String> {
        let mut mark = match node.as_mut() {
            Some(n) if listening => n.t.heard()?.utxo_seq,
            _ => 0,
        };
        loop {
            if done(node)? {
                return Ok(true);
            }
            loop {
                let left = bound.saturating_sub(began.elapsed());
                if left.is_zero() {
                    return Ok(false);
                }
                let Some(n) = node.as_mut().filter(|_| listening) else {
                    std::thread::sleep(left.min(SLOW_ASK));
                    break;
                };
                n.t.next_note(left.min(Duration::from_secs(1)))?;
                let h = n.t.heard()?;
                let (touched, blind) = h.since(mark);
                mark = h.utxo_seq;
                if blind || touched.contains(address) {
                    break;
                }
            }
        }
    })();
    if listening {
        if let Some(n) = node.as_mut() {
            let _ = n.t.unsubscribe(&scope);
        }
    }
    r
}

/// The present a `getBlockDagInfo` answer gives (review T35-5): its `virtualDaaScore`, a number or a string of digits; an
/// answer without it, or with one that does not parse, is an error and never DAA 0 (which priced a statement for years
/// and never refused a time past).
fn present_of(p: &Value) -> Result<u64, String> {
    let v = p.get("virtualDaaScore").ok_or("getBlockDagInfo gives no virtualDaaScore: the present is not known, and nothing is priced or sent by it")?;
    v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).ok_or_else(|| format!("getBlockDagInfo's virtualDaaScore {v} is not a DAA score: the present is not known, and nothing is priced or sent by it"))
}

fn num(v: Option<&Value>) -> Option<u64> {
    match v? {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}

/// A place in the chain: a chain block's hash, its blue score and its DAA score.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub hash: String,
    pub blue: u64,
    pub daa: u64,
}

/// A transaction the chain accepted, as the node shows it.
#[derive(Clone, Debug)]
pub struct ChainTx {
    /// The id the node gives (whoever asked for a transaction by its id holds it to the id of what came).
    pub id: TransactionId,
    pub tx: Transaction,
    /// What each input held.
    pub amounts: Vec<Option<u64>>,
    /// The DAA score of the chain block that accepted it.
    pub daa: u64,
}

/// One answer of `chain_ids`.
#[derive(Clone, Debug)]
pub struct IdStep {
    /// (the accepting chain block, the ids it accepted), in the chain's order.
    pub groups: Vec<(String, Vec<String>)>,
    /// The last chain block of the answer: where the next call starts. None: nothing new.
    pub tip: Option<String>,
    pub added: usize,
    pub bytes: usize,
    /// The chain blocks it added, in order.
    pub hashes: Vec<String>,
    /// The chain blocks it removed, the newest first: the start, then back to the block before what it added.
    pub removed: Vec<String>,
}

impl IdStep {
    /// Whether the node did not cut this answer: it is all the node had when it answered (`follow::read` takes it for
    /// the present, where no window was asked). rusty-kaspa v2.1.0 bounds a batch by ten mergeset limits (2,480 at ten
    /// blocks a second) and, with the accepted ids, cuts it to the chain blocks whose merged blocks fit that number
    /// (`rpc/service/src/service.rs`, `get_virtual_chain_from_block_call`). A chain block merges 248 at the most, so a
    /// batch that was cut holds nine chain blocks at the least; one of fewer was not cut. Never by a larger count
    /// (review T37-3): a batch that is not the last may hold far fewer than 1,000. Without it a reading ends only at an
    /// answer that adds nothing, which a node at ten blocks a second rarely gives: the reading chases the tip (live
    /// run 36: 118 answers and 74 s for 1,000 DAA).
    pub fn uncut(&self) -> bool {
        self.added < Self::CUT_LEAST
    }

    /// The fewest chain blocks an answer that was cut holds.
    pub const CUT_LEAST: usize = 9;
}

/// A transaction as the node shows it (in a block, or in a chain answer).
pub fn chain_tx(v: &Value, daa: u64) -> Result<ChainTx, String> {
    let id = v.get("verboseData").and_then(|d| d.get("transactionId")).and_then(Value::as_str).ok_or("an accepted transaction without its id")?;
    let id = TransactionId::from_bytes(kpf_protocol::error::hex32(id).map_err(|e| e.to_string())?);
    // What this verbosity leaves out is filled in: nothing that is read of the transaction depends on it.
    let mut w = v.clone();
    for (k, d) in [("version", 1), ("lockTime", 0), ("gas", 0), ("storageMass", 0)] {
        if w.get(k).is_none_or(Value::is_null) {
            w[k] = json!(d);
        }
    }
    let tx = kpf_protocol::tx::tx_from_rpc_json(&w).map_err(|e| format!("transaction {id}: {e}"))?;
    let none = vec![];
    let amounts = v.get("inputs").and_then(Value::as_array).unwrap_or(&none).iter().map(|i| num(i.get("verboseData").and_then(|d| d.get("utxoEntry")).and_then(|u| u.get("amount")))).collect();
    Ok(ChainTx { id, tx, amounts, daa })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A node that answers from a table and records what it was asked.
    #[derive(Default)]
    pub struct Mock {
        pub answers: BTreeMap<String, Value>,
        pub asked: Vec<(String, Value)>,
    }
    impl Transport for Mock {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            self.asked.push((method.to_string(), params));
            self.answers.get(method).cloned().ok_or_else(|| format!("no answer for {method}"))
        }
    }

    #[test]
    fn urls_are_explicit_and_plain() {
        assert!(check_url("ws://127.0.0.1:18210").is_ok());
        assert!(check_url("").unwrap_err().contains("no default node"));
        assert!(check_url("wss://node.example").unwrap_err().contains("tunnel"));
        assert!(check_url("http://x").is_err());
        assert_eq!(shown("ws://user:secret@10.0.0.1:18210/path?k=v"), "ws://10.0.0.1:18210");
        assert!(WsTransport::connect("wss://x").is_err(), "refused before any socket is opened");
    }

    #[test]
    fn frames_parse() {
        let r = request(3, "getBlockDagInfo", json!({}));
        assert_eq!(r["id"], 3);
        assert_eq!(parse_reply(r#"{"id":9,"method":"x","params":{}}"#, 3).unwrap(), Reply::Other);
        assert_eq!(parse_reply(r#"{"id":3,"method":"x","params":{"a":1}}"#, 3).unwrap(), Reply::Ok(json!({"a": 1})));
        assert!(parse_reply(r#"{"id":3,"error":{"code":0,"message":"orphan"}}"#, 3).unwrap_err().contains("orphan"));
        assert!(parse_reply("nope", 3).is_err());
        assert!(parse_reply(r#"{"id":3}"#, 3).is_err());
    }

    #[test]
    fn network_must_be_testnet_10() {
        let mut m = Mock::default();
        m.answers.insert("getBlockDagInfo".into(), json!({"network": "testnet-10", "virtualDaaScore": "1234"}));
        let mut n = Node::new(m);
        assert_eq!(n.check_network().unwrap(), 1234);
        for bad in ["mainnet", "testnet-11", "simnet"] {
            let mut m = Mock::default();
            m.answers.insert("getBlockDagInfo".into(), json!({ "network": bad }));
            let e = Node::new(m).check_network().unwrap_err();
            assert!(e.contains("testnet-only"), "{bad}: {e}");
        }
    }

    #[test]
    fn the_outpoints_waiting_transactions_spend_are_read_from_the_mempool() {
        let mut m = Mock::default();
        m.answers.insert(
            "getMempoolEntriesByAddresses".into(),
            json!({"entries": [{"address": "kaspatest:x", "receiving": [], "sending": [
                {"fee": 1, "isOrphan": false, "transaction": {"inputs": [{"previousOutpoint": {"transactionId": "ab".repeat(32), "index": 3}}, {"previousOutpoint": {"transactionId": "cd".repeat(32), "index": "0"}}]}},
                {"transaction": {"inputs": [{"previousOutpoint": {"index": 1}}]}}]}]}),
        );
        let mut n = Node::new(m);
        let got = n.waiting_spends(&["kaspatest:x".to_string()]).unwrap();
        assert_eq!(got, [format!("{}:3", "ab".repeat(32)), format!("{}:0", "cd".repeat(32))].into_iter().collect());
        let mut none = Node::new(Mock::default());
        none.t.answers.insert("getMempoolEntriesByAddresses".into(), json!({}));
        assert!(none.waiting_spends(&["kaspatest:x".to_string()]).unwrap().is_empty());
    }

    #[test]
    fn utxos_and_submit_use_the_expected_calls() {
        let mut m = Mock::default();
        m.answers.insert(
            "getUtxosByAddresses".into(),
            json!({"entries": [{"address": "kaspatest:x", "outpoint": {"transactionId": "ab".repeat(32), "index": 1},
                                 "utxoEntry": {"amount": 900, "scriptPublicKey": "0000aa", "blockDaaScore": 7, "isCoinbase": false, "covenantId": null}}]}),
        );
        m.answers.insert("submitTransaction".into(), json!({"transactionId": "cd".repeat(32)}));
        let mut n = Node::new(m);
        let u = n.utxos(&["kaspatest:x".to_string()]).unwrap();
        assert_eq!((u.len(), u[0].amount, u[0].daa), (1, 900, 7));
        let id = n.submit(&json!({"version": 1})).unwrap();
        assert_eq!(id, "cd".repeat(32));
        assert_eq!(n.t.asked[0].0, "getUtxosByAddresses");
        assert_eq!(n.t.asked[1].0, "submitTransaction");
        assert_eq!(n.t.asked[1].1["allowOrphan"], false);
    }

    #[test]
    fn a_pick_among_sixteen_reaches_each_of_them_from_a_clock_of_hundreds_and_process_numbers_of_fours() {
        let mut seen = [0u32; 16];
        for t in 0..400u64 {
            for p in 1..40u32 {
                seen[pick_of(1_795_997_829_000_000_000 + t * 100, p * 4, 16)] += 1;
            }
        }
        let n = 400 * 39;
        assert!(seen.iter().all(|c| *c > n / 16 * 8 / 10 && *c < n / 16 * 12 / 10), "each of sixteen about as often as another: {seen:?}");
        // What it was: the two XORed, modulo the count. Four of sixteen.
        let old: std::collections::HashSet<usize> = (0..400u64).flat_map(|t| (1..40usize).map(move |p| (((t * 100) as usize) ^ (p * 4).wrapping_mul(2_654_435_761)) % 16)).collect();
        assert_eq!(old.len(), 4);
        assert_eq!(pick_of(7, 7, 0), 0);
    }

    /// A node that answers `getMempoolEntry` "found" `n` times, then "not found".
    struct Waits {
        n: usize,
    }
    impl Transport for Waits {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            assert_eq!(method, "getMempoolEntry");
            assert_eq!(params["includeOrphanPool"], true);
            if self.n == 0 {
                return Err(format!("node rejected the request: Transaction {} not found", params["transactionId"].as_str().unwrap_or("")));
            }
            self.n -= 1;
            Ok(json!({"entry": {}}))
        }
    }

    #[test]
    fn a_copy_taken_by_a_waiting_transaction_is_waited_for_in_a_block() {
        let refusal = format!("the node refused the transaction (its files, if any, are under x): node rejected the request: output ({}, 1) already spent by transaction {} in the mempool", "ab".repeat(32), "cd".repeat(32));
        assert_eq!(spender_named(&refusal), Some("cd".repeat(32)));
        assert_eq!(spender_named("transaction x is an orphan where orphan is disallowed"), None);
        // LIVE-53, 1: the very transaction held already is sent; another's spending the same output is not.
        let (a, c) = ("ab".repeat(32), "cd".repeat(32));
        assert_eq!(held_already(&format!("node rejected the request: Rejected transaction {a}: transaction {a} is already in the mempool")), Some(a.clone()));
        assert_eq!(held_already(&format!("node rejected the request: Rejected transaction {a}: transaction {a} was already accepted by the consensus")), Some(a.clone()));
        assert_eq!(held_already(&format!("node rejected the request: Rejected transaction {a}: transaction {c} is already in the mempool")), None);
        assert_eq!(held_already(&refusal), None);
        let slept = std::cell::Cell::new(0u32);
        let sleep = |d: Duration| {
            assert_eq!(d, SPENT_ASK, "no more often than every 2 s");
            slept.set(slept.get() + 1);
        };
        // In a block after three asks: 4 s waited.
        let mut n = Node::new(Waits { n: 2 });
        assert_eq!(n.wait_out(&"cd".repeat(32), SPENT_ASK, SPENT_WAIT, &sleep).unwrap(), Some(Duration::from_secs(4)));
        assert_eq!(slept.get(), 2);
        // Still waiting after the bound: said, not waited longer.
        slept.set(0);
        let mut n = Node::new(Waits { n: 1_000 });
        assert_eq!(n.wait_out(&"cd".repeat(32), SPENT_ASK, SPENT_WAIT, &sleep).unwrap(), None);
        assert_eq!(slept.get(), 30, "60 s at 2 s an ask");
    }

    /// A node of a script: what it sends unasked is queued at once; each request is answered by `answer`, which may
    /// put notifications before and after its answer.
    struct Scripted {
        incoming: VecDeque<String>,
        sent: Rc<RefCell<Vec<Value>>>,
        answer: Box<dyn FnMut(&Value) -> Vec<Value>>,
    }
    impl Wire for Scripted {
        fn send(&mut self, text: &str) -> Result<(), String> {
            let v: Value = serde_json::from_str(text).unwrap();
            self.sent.borrow_mut().push(v.clone());
            for f in (self.answer)(&v) {
                self.incoming.push_back(f.to_string());
            }
            Ok(())
        }
        fn recv(&mut self, _: Duration) -> Result<Option<String>, String> {
            Ok(self.incoming.pop_front())
        }
    }

    fn daa_note(d: Value) -> Value {
        json!({"method": "virtualDaaScoreChangedNotification", "params": {"VirtualDaaScoreChanged": {"virtualDaaScore": d}}})
    }
    fn utxo_note(addr: &str) -> Value {
        json!({"method": "utxosChangedNotification", "params": {"UtxosChanged": {"added": [], "removed": [{"address": addr, "outpoint": {"transactionId": "ab", "index": 0}, "utxoEntry": {"amount": 1}}]}}})
    }
    fn reply(v: &Value, params: Value) -> Value {
        json!({"id": v["id"], "method": v["method"], "params": params})
    }
    fn scripted(answer: Box<dyn FnMut(&Value) -> Vec<Value>>) -> (WsTransport, Rc<RefCell<Vec<Value>>>) {
        let sent = Rc::new(RefCell::new(vec![]));
        (WsTransport::with_wire(Box::new(Scripted { incoming: VecDeque::new(), sent: sent.clone(), answer }), "ws://fake"), sent)
    }

    /// Notifications that come while an answer is awaited are kept, in order, and handed out after; an answer of
    /// another request is passed over; what they told is in `heard` at once. A DAA score's notification replaces the
    /// one just before it in the queue (the newest score is what matters), and the counts say what came.
    #[test]
    fn notifications_interleaved_with_answers_are_not_lost() {
        load_reset();
        let (mut t, _) = scripted(Box::new(|v| {
            vec![
                daa_note(json!(100)),
                daa_note(json!(101)),
                utxo_note("kaspatest:x"),
                json!({"id": 999, "method": "getBlockDagInfo", "params": {"stale": true}}),
                json!({"method": "blockAddedNotification", "params": {"BlockAdded": {}}}),
                reply(v, json!({"network": "testnet-10", "virtualDaaScore": 102, "sink": "ab"})),
                daa_note(json!("103")),
            ]
        }));
        let p = t.call("getBlockDagInfo", json!({})).unwrap();
        assert_eq!(p["virtualDaaScore"], 102, "the answer of this request, not the stale one");
        let h = t.heard().unwrap();
        assert_eq!(h.since(0), (["kaspatest:x".to_string()].into_iter().collect(), false));
        let mut got = vec![];
        while let Some(n) = t.next_note(Duration::from_millis(1)).unwrap() {
            got.push(n.unwrap());
        }
        assert_eq!(got, vec![Note::Daa(101), Note::Utxos(["kaspatest:x".to_string()].into_iter().collect(), false), Note::Other("blockAdded".into()), Note::Daa(103)]);
        assert_eq!(t.heard().unwrap().daa, Some(103));
        let l = load();
        assert_eq!((l.requests.get("getBlockDagInfo"), l.notes.get("virtualDaaScoreChanged"), l.notes.get("utxosChanged"), l.notes.get("blockAdded")), (Some(&1), Some(&3), Some(&1), Some(&1)));
        assert_eq!(l.connections, 1);
        assert!(l.sent_bytes > 0 && l.recv_bytes > l.sent_bytes);
    }

    /// A DAA score's notification without its score, or with one that does not parse, is an error, and the score
    /// heard stays what it was: never 0. The params are read with the variant's name around them or without.
    #[test]
    fn a_notification_without_its_daa_score_is_an_error_never_0() {
        assert!(note_of(&json!({"method": "virtualDaaScoreChangedNotification", "params": {"VirtualDaaScoreChanged": {}}})).unwrap_err().contains("without its virtualDaaScore"));
        assert!(note_of(&json!({"method": "virtualDaaScoreChangedNotification", "params": {"virtualDaaScore": "12x"}})).unwrap_err().contains("is not a DAA score"));
        assert_eq!(note_of(&json!({"method": "virtualDaaScoreChangedNotification", "params": {"virtualDaaScore": 5}})), Ok(Note::Daa(5)));
        assert_eq!(note_of(&json!({"method": "utxosChangedNotification", "params": {"added": [{"outpoint": {}}], "removed": []}})), Ok(Note::Utxos(BTreeSet::new(), true)), "an entry of no address: unplaced");
        let bad = |p: Value| json!({"method": "virtualDaaScoreChangedNotification", "params": {"VirtualDaaScoreChanged": p}});
        let (mut t, _) = scripted(Box::new(|_| vec![]));
        for f in [daa_note(json!(7)), bad(json!({})), bad(json!({"virtualDaaScore": null}))] {
            t.s.borrow_mut().take_note(f);
        }
        assert_eq!(t.heard().unwrap().daa, Some(7), "the score heard stays 7");
        let mut got = vec![];
        while let Some(n) = t.next_note(Duration::from_millis(1)).unwrap() {
            got.push(n.is_ok());
        }
        assert_eq!(got, vec![true, false, false], "the two without a score are handed out as errors");
    }

    /// A scope is sent once however many hold it, and ended when the last lets go; a list of no address is refused
    /// before anything is sent; a refusal of the node is said as it came and nothing of it is held. On a connection
    /// whose network was checked and that listens to the DAA score, `check_network` is the score heard: nothing asked.
    #[test]
    fn subscriptions_are_held_once_and_the_present_is_heard() {
        load_reset();
        let refuse = std::rc::Rc::new(std::cell::Cell::new(false));
        let r2 = refuse.clone();
        let (t, sent) = scripted(Box::new(move |v| {
            if v["method"] == "subscribe" && r2.get() {
                return vec![json!({"id": v["id"], "error": {"message": "Method unavailable: utxoindex is not enabled"}})];
            }
            let p = if v["method"] == "getBlockDagInfo" { json!({"network": "testnet-10", "virtualDaaScore": 500, "sink": "ab"}) } else { json!({"id": 3}) };
            vec![reply(v, p), daa_note(json!(501))]
        }));
        let mut n = Node::new(t);
        assert_eq!(n.check_network().unwrap(), 500);
        let (a, b) = (Scope::Utxos("kaspatest:a".into()), Scope::Utxos("kaspatest:b".into()));
        n.t.subscribe(&[Scope::Daa, a.clone()]).unwrap();
        n.t.subscribe(&[Scope::Daa, a.clone(), b.clone()]).unwrap();
        let subs: Vec<Value> = sent.borrow().iter().filter(|v| v["method"] == "subscribe").map(|v| v["params"].clone()).collect();
        assert_eq!(subs, vec![json!({"VirtualDaaScoreChanged": {}}), json!({"UtxosChanged": {"addresses": ["kaspatest:a"]}}), json!({"UtxosChanged": {"addresses": ["kaspatest:b"]}})]);
        assert_eq!(n.check_network().unwrap(), 501, "the score heard");
        assert_eq!(load().requests.get("getBlockDagInfo"), Some(&1), "asked once, at the start");
        n.t.unsubscribe(&[Scope::Daa, a.clone()]).unwrap();
        assert!(n.t.listens(&Scope::Daa) && n.t.listens(&a), "still held once");
        n.t.unsubscribe(&[Scope::Daa, a.clone(), b.clone()]).unwrap();
        let ends: Vec<Value> = sent.borrow().iter().filter(|v| v["method"] == "unsubscribe").map(|v| v["params"].clone()).collect();
        assert_eq!(ends, vec![json!({"VirtualDaaScoreChanged": {}}), json!({"UtxosChanged": {"addresses": ["kaspatest:a", "kaspatest:b"]}})]);
        let before = sent.borrow().len();
        assert!(n.t.subscribe(&[Scope::Utxos(" ".into())]).unwrap_err().contains("names no address"));
        assert_eq!(sent.borrow().len(), before, "nothing sent");
        refuse.set(true);
        assert!(n.t.subscribe(&[b.clone()]).unwrap_err().contains("utxoindex"));
        assert!(!n.t.listens(&b));
    }

    /// `keep_reads` (`--next-grid`): the outputs of the addresses subscribed, then read a request each, with the fee
    /// estimate; what is asked after is answered from them, nothing sent, while no notification of an address's
    /// outputs came; one that came drops that address's read (asked again, and so is a request that names it), a
    /// transaction sent drops them all, and `let_go_reads` ends the subscription. A node that notifies no outputs keeps
    /// nothing.
    #[test]
    fn reads_kept_answer_until_their_outputs_change_or_a_transaction_is_sent() {
        load_reset();
        let entry = |a: &str, i: u64| json!({"address": a, "outpoint": {"transactionId": "ab".repeat(32), "index": i}, "utxoEntry": {"amount": 900 + i, "scriptPublicKey": "0000aa", "blockDaaScore": 7, "covenantId": null}});
        let refuse = Rc::new(std::cell::Cell::new(false));
        let r2 = refuse.clone();
        let (t, sent) = scripted(Box::new(move |v| {
            let p = match v["method"].as_str().unwrap() {
                "subscribe" if r2.get() => return vec![json!({"id": v["id"], "error": {"message": "Method unavailable: utxoindex is not enabled"}})],
                "getUtxosByAddresses" => json!({"entries": v["params"]["addresses"].as_array().unwrap().iter().map(|a| { let a = a.as_str().unwrap(); entry(a, if a.ends_with('a') { 1 } else { 2 }) }).collect::<Vec<_>>()}),
                "getFeeEstimate" => json!({"estimate": "kept"}),
                "submitTransaction" => json!({"transactionId": "cd".repeat(32)}),
                _ => json!({"id": 3}),
            };
            vec![reply(v, p)]
        }));
        let mut n = Node::new(t);
        let (a, b) = ("kaspatest:a".to_string(), "kaspatest:b".to_string());
        let asked = |m: &str| sent.borrow().iter().filter(|v| v["method"] == m).count();
        assert_eq!(n.t.keep_reads(&[a.clone(), b.clone()], true).unwrap(), 2);
        assert_eq!((asked("subscribe"), asked("getUtxosByAddresses"), asked("getFeeEstimate")), (1, 2, 1));
        // Asked again: from the reads kept.
        let before = sent.borrow().len();
        let u = n.utxos(&[a.clone(), b.clone()]).unwrap();
        assert_eq!(u.iter().map(|x| x.amount).collect::<Vec<_>>(), vec![901, 902]);
        assert_eq!(n.t.call("getFeeEstimate", json!({})).unwrap(), json!({"estimate": "kept"}));
        assert_eq!(sent.borrow().len(), before, "nothing asked of the node");
        assert_eq!(load().kept, 2);
        // A change of b's outputs notified: b asked again, and a request that names it; a still kept.
        n.t.s.borrow_mut().take_note(utxo_note("kaspatest:b"));
        n.utxos(std::slice::from_ref(&a)).unwrap();
        assert_eq!(asked("getUtxosByAddresses"), 2);
        n.utxos(&[a.clone(), b.clone()]).unwrap();
        assert_eq!(asked("getUtxosByAddresses"), 3);
        // A transaction sent: nothing kept.
        n.submit(&json!({"version": 1})).unwrap();
        n.utxos(std::slice::from_ref(&a)).unwrap();
        assert!(n.t.call("getFeeEstimate", json!({})).is_ok());
        assert_eq!((asked("getUtxosByAddresses"), asked("getFeeEstimate")), (4, 2));
        n.t.let_go_reads(&[a.clone(), b.clone()]);
        assert_eq!(asked("unsubscribe"), 1);
        assert!(!n.t.listens(&Scope::Utxos(a.clone())));
        // A node that notifies no outputs: nothing kept, said.
        refuse.set(true);
        assert!(n.t.keep_reads(std::slice::from_ref(&a), true).unwrap_err().contains("utxoindex"));
        n.utxos(std::slice::from_ref(&a)).unwrap();
        assert_eq!(asked("getUtxosByAddresses"), 5, "asked of the node");
    }

    #[test]
    fn addresses_go_in_chunks() {
        let mut m = Mock::default();
        m.answers.insert("getUtxosByAddresses".into(), json!({"entries": []}));
        let addrs: Vec<String> = (0..120).map(|i| format!("kaspatest:{i}")).collect();
        let mut n = Node::new(m);
        n.utxos(&addrs).unwrap();
        assert_eq!(n.t.asked.len(), 3);
    }
}
