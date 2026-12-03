//! A loop that listens (docs/DESIGN-STEP3-OFFERED.md, "Listening on one connection"). One connection to the node,
//! subscribed to its DAA score and to the outputs of the addresses the loop watches; a round runs only where an event
//! asks one: an output of a watched address changed, the DAA score reached a time the loop computed itself, a file was
//! written into the loop's folder, or the slow round, `--resync-daa` DAA after the last round that read the chain
//! (review T37-1: a round of another kind reads no chain and postpones nothing). Between rounds nothing is sent. The
//! DAA score is the node's, as it notified it; this machine's clock times the socket's waits, the backoff, the silence
//! of a connection and the looks at the folder, and nothing else.
//!
//! A connection that drops is made again (1 s, doubling to 30 s), subscribed again, and everything is read again:
//! what happened while it was away is not replayed. KOB's watch keeps the same shape
//! (`vendor/kob/crates/kob-cli/src/watch/session.rs`): subscribe before reading, so that a change in between is not
//! lost.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::cmds::R;
use crate::node::{Node, Scope, WsTransport};
use crate::tcmds::N;

/// The slow round: every this many DAA where nothing asked one (about a minute).
pub const RESYNC_DAA: u64 = 600;
pub const BACKOFF_FIRST: Duration = Duration::from_secs(1);
pub const BACKOFF_MOST: Duration = Duration::from_secs(30);
/// A connection that notified no DAA score for this long is asked the present once (its silence is the socket's
/// timeout); one that does not answer then is made again. Where the node notifies no DAA score at all, this is how
/// often the present is asked.
pub const SILENT: Duration = Duration::from_secs(30);
/// The load is said every this many rounds.
pub const SAY_EVERY: u64 = 20;

/// What a loop asks to be woken by, read from its folders before and after each round (nothing is asked of the node).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// Addresses whose outputs, changed, start a round that reads the chain: the watched objects'.
    pub watch: BTreeSet<String>,
    /// ... a round that lists the funder's coins again.
    pub coins: BTreeSet<String>,
    /// ... a round that brings the registry's folder to the present (`registry sync`).
    pub sync: BTreeSet<String>,
    /// DAA scores at which a round is due.
    pub deadlines: BTreeSet<u64>,
}

impl Plan {
    fn addresses(&self) -> BTreeSet<String> {
        self.watch.iter().chain(&self.coins).chain(&self.sync).cloned().collect()
    }
}

/// Why a round runs, and what it reads again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wake {
    pub why: Vec<String>,
    /// The watched objects' outputs are listed and their spenders read.
    pub chain: bool,
    /// The funder's coins are listed.
    pub coins: bool,
    /// The registry's folder is brought to the present.
    pub sync: bool,
    /// The DAA score heard when it woke.
    pub daa: Option<u64>,
}

impl Wake {
    /// A round that reads everything again.
    pub fn all(why: &str) -> Wake {
        Wake { why: vec![why.to_string()], chain: true, coins: true, sync: true, daa: None }
    }

    fn add(&mut self, why: String) {
        if !self.why.contains(&why) {
            self.why.push(why);
        }
    }

    fn due(&self) -> bool {
        !self.why.is_empty()
    }
}

/// A loop's settings, and what the tests change.
pub struct Listen<'a> {
    /// The slow round's period, DAA.
    pub resync: u64,
    /// Rounds to run (0: it never stops).
    pub rounds: i64,
    /// A new connection, whose network was checked (a dropped one is made again with it).
    pub connect: &'a mut dyn FnMut() -> R<Node<WsTransport>>,
    pub sleep: &'a dyn Fn(Duration),
    /// The load's line is written here after each round (one line on demand).
    pub load_file: Option<PathBuf>,
    /// The loop's folder: its file names are looked at once a second between rounds (no request to the node), and a
    /// file written into it by another process starts a round that reads the chain (review T37-8).
    pub folder: Option<PathBuf>,
}

/// The names of the JSON files of `dir` (its top level).
fn names_in(dir: &std::path::Path) -> BTreeSet<String> {
    std::fs::read_dir(dir).map(|rd| rd.flatten().filter_map(|x| x.file_name().to_str().map(String::from)).filter(|n| n.ends_with(".json")).collect()).unwrap_or_default()
}

thread_local! {
    /// The tests' stop: where it says so, the loop ends.
    static TEST_STOP: RefCell<Option<Box<dyn Fn() -> bool>>> = RefCell::new(None);
}

/// The tests' stop (`None`: none).
pub fn set_test_stop(f: Option<Box<dyn Fn() -> bool>>) {
    TEST_STOP.with(|s| *s.borrow_mut() = f);
}

pub(crate) fn stopped() -> bool {
    TEST_STOP.with(|s| s.borrow().as_ref().is_some_and(|f| f()))
}

/// Whether a failed call is the node's refusal (the connection is as good as it was) and not a lost connection.
fn refused(x: &str) -> bool {
    x.contains("node rejected the request") || x.starts_with("REFUSED")
}

/// What the node takes of what the loop subscribes.
struct Offered {
    daa: bool,
    utxos: bool,
}

/// Holds on the connection what `p` asks (the DAA score and the outputs of its addresses) and lets go of the
/// addresses it no longer asks. Returns the addresses newly held. A refusal is said once, and the loop goes on
/// without what was refused; an error of the connection is returned. `poll`: how often the chain is read where the
/// node notifies no outputs.
fn hold(n: &mut Node<WsTransport>, p: &Plan, held: &mut BTreeSet<Scope>, offered: &mut Offered, poll: u64) -> R<BTreeSet<String>> {
    if offered.daa && !held.contains(&Scope::Daa) {
        match n.t.subscribe(&[Scope::Daa]) {
            Ok(()) => {
                held.insert(Scope::Daa);
            }
            Err(x) if refused(&x) => {
                offered.daa = false;
                println!("the node does not notify its DAA score ({x}): the present is asked every {} s, and no round comes oftener", SILENT.as_secs());
            }
            Err(x) => return Err(x),
        }
    }
    let want = p.addresses();
    let new: Vec<String> = want.iter().filter(|a| !held.contains(&Scope::Utxos((*a).clone()))).cloned().collect();
    if offered.utxos && !new.is_empty() {
        let scopes: Vec<Scope> = new.iter().cloned().map(Scope::Utxos).collect();
        match n.t.subscribe(&scopes) {
            Ok(()) => held.extend(scopes),
            Err(x) if refused(&x) => {
                offered.utxos = false;
                println!("ALARM: the node does not notify outputs ({x}): nothing it watches wakes the loop; the chain is read every {poll} DAA (a slow poll, half the slow round's period), and at the times the loop waits for (review T37-7)");
            }
            Err(x) => return Err(x),
        }
    }
    let gone: Vec<Scope> = held.iter().filter(|x| matches!(x, Scope::Utxos(a) if !want.contains(a))).cloned().collect();
    if !gone.is_empty() {
        n.t.unsubscribe(&gone).or_else(|x| if refused(&x) { Ok(()) } else { Err(x) })?;
        for x in &gone {
            held.remove(x);
        }
    }
    Ok(if offered.utxos { new.into_iter().collect() } else { BTreeSet::new() })
}

/// Runs the loop: `plan` says from the folders what wakes it (given the DAA score heard), and `round` does a round
/// (given why) and returns more times it waits for. Returns how many rounds ran.
pub fn run(l: &mut Listen, node: &mut N, plan: &mut dyn FnMut(Option<u64>) -> Plan, round: &mut dyn FnMut(&mut N, &Wake) -> Vec<u64>) -> R<u64> {
    let mut held: BTreeSet<Scope> = BTreeSet::new();
    let mut offered = Offered { daa: true, utxos: true };
    let mut wake = Wake::all("the first round: everything is read");
    let mut mark = 0u64;
    let mut deadlines: BTreeSet<u64> = BTreeSet::new();
    let mut last: Option<u64> = None;
    let mut rounds = 0u64;
    let mut backoff = BACKOFF_FIRST;
    let mut p = Plan::default();
    let mut asked_at = Instant::now();
    let mut asked: Option<u64> = None;
    let mut lost: Option<String> = None;
    // (The DAA of the last round that read the chain: the slow round is counted from it. Review T37-1.)
    let mut last_chain: Option<u64> = None;
    // (Where the node notifies no outputs, the chain is read twice as often: a slow poll. Review T37-7.)
    let poll = (l.resync / 2).max(10);
    let mut files: Option<BTreeSet<String>> = l.folder.as_deref().map(names_in);
    let mut looked = 0u64;
    loop {
        if stopped() || (l.rounds > 0 && rounds >= l.rounds as u64) {
            return Ok(rounds);
        }
        // ---- A connection, where the last one was lost.
        if let Some(why) = lost.take() {
            crate::node::WsTransport::forget();
            *node = None;
            held.clear();
            println!("the connection to the node is lost ({why}): connected again in {} s", backoff.as_secs());
            (l.sleep)(backoff);
            backoff = (backoff * 2).min(BACKOFF_MOST);
            match (l.connect)() {
                Ok(n) => {
                    *node = Some(n);
                    mark = 0;
                    asked_at = Instant::now();
                    // (What a node refused before is asked again of the new connection. Review T37-7.)
                    offered = Offered { daa: true, utxos: true };
                    wake = Wake::all("connected again: everything is read again (what happened while the connection was lost is not replayed)");
                }
                Err(x) => lost = Some(x),
            }
            continue;
        }
        let Some(n) = node.as_mut() else {
            lost = Some("no connection".into());
            continue;
        };
        // ---- A round, where something asked one.
        if wake.due() {
            let h = match n.t.heard() {
                Ok(h) => h,
                Err(x) => {
                    lost = Some(x);
                    continue;
                }
            };
            p = plan(h.daa.or(asked));
            // (Subscribed before the round reads: a change in between is not lost.)
            if let Err(x) = hold(n, &p, &mut held, &mut offered, poll) {
                lost = Some(x);
                continue;
            }
            backoff = BACKOFF_FIRST;
            // (A connection that has notified no score yet: its first is waited for a moment, then asked.)
            let mut h = match n.t.heard() {
                Ok(h) => h,
                Err(x) => {
                    lost = Some(x);
                    continue;
                }
            };
            for k in 0..3 {
                if h.daa.or(asked).is_some() {
                    break;
                }
                let got = if k < 2 && offered.daa { n.t.next_note(Duration::from_secs(1)).map(|_| ()) } else { n.check_network().map(|d| asked = Some(d)) };
                if let Err(x) = got.and_then(|_| n.t.heard().map(|x| h = x)) {
                    lost = Some(x);
                    break;
                }
            }
            if lost.is_some() {
                continue;
            }
            // (What came while it subscribed is this round's too.)
            fold(&mut wake, &p, &h, &mut mark);
            wake.daa = h.daa.or(asked);
            rounds += 1;
            let slow = if offered.utxos { String::new() } else { format!(" (the node notifies no outputs: the chain is read every {poll} DAA)") };
            println!("== round {rounds} (DAA {}): {}{slow}", wake.daa.map(|d| d.to_string()).unwrap_or_else(|| "not heard yet".into()), wake.why.join("; "));
            let more = round(node, &wake);
            last = wake.daa.or(last);
            if wake.chain {
                last_chain = wake.daa.or(last_chain);
            }
            if let Some(d) = l.folder.as_deref() {
                files = Some(names_in(d));
            }
            wake = Wake::default();
            if rounds % SAY_EVERY == 0 {
                println!("{}", crate::node::load_line());
            }
            if let Some(f) = &l.load_file {
                let _ = std::fs::write(f, format!("{}\n", crate::node::load_line()));
            }
            // (What the round made is watched from now, and read once: it may have landed before it was held.)
            let Some(n) = node.as_mut() else {
                lost = Some("the round lost the connection".into());
                continue;
            };
            let after = plan(last);
            match hold(n, &after, &mut held, &mut offered, poll) {
                Ok(new) => {
                    if new.iter().any(|a| after.watch.contains(a)) {
                        wake.chain = true;
                        wake.add("outputs the round made are watched from now: read once".into());
                    }
                    if new.iter().any(|a| after.coins.contains(a)) {
                        wake.coins = true;
                        wake.add("the funder's coins are watched from now: listed once".into());
                    }
                    if new.iter().any(|a| after.sync.contains(a)) {
                        wake.sync = true;
                        wake.add("the registry's outputs are watched from now: read once".into());
                    }
                }
                Err(x) => lost = Some(x),
            }
            deadlines = after.deadlines.iter().copied().chain(more).collect();
            p = after;
            continue;
        }
        // ---- One notification, or a second of nothing.
        match n.t.next_note(Duration::from_secs(1)) {
            Err(x) => {
                lost = Some(x);
                continue;
            }
            Ok(Some(Err(bad))) => println!("ALARM: {bad}"),
            Ok(_) => {}
        }
        let h = match n.t.heard() {
            Ok(h) => h,
            Err(x) => {
                lost = Some(x);
                continue;
            }
        };
        // (A connection that notified no DAA score for long is made again: it may have lost its subscriptions, and then
        // its outputs' notifications too. Where the node notifies no score at all, the present is asked as seldom.)
        if h.at.is_none_or(|t| t.elapsed() > SILENT) && asked_at.elapsed() > SILENT {
            asked_at = Instant::now();
            if offered.daa {
                lost = Some(format!("no DAA score notified for {} s", SILENT.as_secs()));
                continue;
            }
            match n.check_network() {
                Ok(d) => asked = Some(d),
                Err(x) => {
                    lost = Some(format!("the present not answered: {x}"));
                    continue;
                }
            }
        }
        fold(&mut wake, &p, &h, &mut mark);
        let Some(daa) = h.daa.filter(|_| h.at.is_some_and(|t| t.elapsed() <= SILENT)).or(asked) else { continue };
        // (A file another process wrote into the folder, a position it opened above all, is read at once: the folder's
        // names looked at every ten DAA, about a second, with no request to the node. Review T37-8.)
        if let (Some(d), Some(before)) = (l.folder.as_deref(), files.as_ref()) {
            if daa >= looked + 10 {
                looked = daa;
                let now = names_in(d);
                if now.difference(before).next().is_some() {
                    wake.chain = true;
                    wake.add("a file was written into the folder: read once".into());
                }
                files = Some(now);
            }
        }
        let from = last.map_or(0, |x| x + 1);
        if let Some(d) = deadlines.range(from..).next().filter(|d| **d <= daa) {
            wake.add(format!("the DAA score reached {d}, a time the loop waits for"));
        }
        // (The slow round is counted from the last round that read the chain, not from the last round of any kind: a
        // deadline's, the coins' or the registry's round reads no chain. Review T37-1.)
        let every = if offered.utxos { l.resync } else { poll };
        if last_chain.is_some_and(|x| daa >= x + every) {
            let why = wake.why.clone();
            wake = Wake::all(&format!("the slow round, {every} DAA after the last round that read the chain"));
            for w in why {
                wake.add(w);
            }
        }
    }
}

/// What the notifications after `mark` ask of the next round, taken into `wake`; `mark` moves past them.
fn fold(wake: &mut Wake, p: &Plan, h: &crate::node::Heard, mark: &mut u64) {
    let (touched, blind) = h.since(*mark);
    *mark = h.utxo_seq;
    if blind {
        wake.chain = true;
        wake.coins = true;
        wake.sync = true;
        wake.add("a notification named no address, or notifications were dropped: everything is read".into());
    }
    if touched.iter().any(|a| p.watch.contains(a)) {
        wake.chain = true;
        wake.add("an output of a watched object changed".into());
    }
    if touched.iter().any(|a| p.coins.contains(a)) {
        wake.coins = true;
        wake.add("the funder's coins changed".into());
    }
    if touched.iter().any(|a| p.sync.contains(a)) {
        wake.sync = true;
        wake.add("the registry moved".into());
    }
}

thread_local! {
    /// The tests' sleeps: where it is set, a sleep is written down and not slept.
    static TEST_SLEPT: RefCell<Option<Vec<Duration>>> = const { RefCell::new(None) };
}

/// The tests' sleeps: on, every sleep of `sleep` is written down and not slept (`test_slept`); off, slept.
pub fn set_test_sleep(on: bool) {
    TEST_SLEPT.with(|s| *s.borrow_mut() = on.then(Vec::new));
}

/// The sleeps written down since `set_test_sleep(true)`.
pub fn test_slept() -> Vec<Duration> {
    TEST_SLEPT.with(|s| s.borrow().clone().unwrap_or_default())
}

/// The loop's sleep before a connection is made again.
pub fn sleep(d: Duration) {
    if TEST_SLEPT.with(|s| s.borrow_mut().as_mut().map(|v| v.push(d)).is_some()) {
        return;
    }
    std::thread::sleep(d);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::{load, load_reset, Wire};
    use serde_json::{json, Value};
    use std::cell::Cell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    /// A node of a script: what it notifies, in order, and the answers it gives. Each `step` of the script is let out
    /// when the one before was read; a request is answered at once (the subscriptions and the present), its answer
    /// before what the script holds next. `end` is set when the script has nothing more.
    struct Fake {
        script: Rc<RefCell<VecDeque<Value>>>,
        replies: VecDeque<String>,
        sent: Rc<RefCell<Vec<Value>>>,
        end: Rc<Cell<bool>>,
        /// The script is broken off after this many frames (a dropped connection).
        drop_after: Option<usize>,
        given: usize,
        daa: Rc<Cell<u64>>,
    }

    impl Wire for Fake {
        fn send(&mut self, text: &str) -> Result<(), String> {
            let v: Value = serde_json::from_str(text).unwrap();
            self.sent.borrow_mut().push(v.clone());
            let id = v["id"].as_u64().unwrap();
            let params = match v["method"].as_str().unwrap() {
                "getBlockDagInfo" => json!({"network": "testnet-10", "virtualDaaScore": self.daa.get(), "sink": "ab"}),
                _ => json!({"id": 1}),
            };
            self.replies.push_back(json!({"id": id, "method": v["method"], "params": params}).to_string());
            Ok(())
        }
        fn recv(&mut self, wait: Duration) -> Result<Option<String>, String> {
            if let Some(r) = self.replies.pop_front() {
                return Ok(Some(r));
            }
            // (A read that does not wait finds nothing new: the script comes as the reader waits.)
            if wait < Duration::from_millis(10) {
                return Ok(None);
            }
            if self.drop_after.is_some_and(|k| self.given >= k) {
                return Err("node ws://fake: the connection was reset".into());
            }
            match self.script.borrow_mut().pop_front() {
                Some(v) => {
                    self.given += 1;
                    if let Some(d) = v["params"]["VirtualDaaScoreChanged"]["virtualDaaScore"].as_u64() {
                        self.daa.set(d);
                    }
                    Ok(Some(v.to_string()))
                }
                None => {
                    self.end.set(true);
                    Ok(None)
                }
            }
        }
    }

    fn daa(d: u64) -> Value {
        json!({"method": "virtualDaaScoreChangedNotification", "params": {"VirtualDaaScoreChanged": {"virtualDaaScore": d}}})
    }
    fn utxo(addr: &str) -> Value {
        json!({"method": "utxosChangedNotification", "params": {"UtxosChanged": {"added": [{"address": addr, "outpoint": {"transactionId": "00", "index": 0}, "utxoEntry": {}}], "removed": []}}})
    }

    struct Rig {
        script: Rc<RefCell<VecDeque<Value>>>,
        sent: Rc<RefCell<Vec<Value>>>,
        end: Rc<Cell<bool>>,
        daa: Rc<Cell<u64>>,
    }

    fn rig(frames: Vec<Value>) -> Rig {
        Rig { script: Rc::new(RefCell::new(frames.into())), sent: Rc::new(RefCell::new(vec![])), end: Rc::new(Cell::new(false)), daa: Rc::new(Cell::new(1_000)) }
    }

    fn conn(r: &Rig, drop_after: Option<usize>) -> Node<WsTransport> {
        let f = Fake { script: r.script.clone(), replies: VecDeque::new(), sent: r.sent.clone(), end: r.end.clone(), drop_after, given: 0, daa: r.daa.clone() };
        let mut n = Node::new(WsTransport::with_wire(Box::new(f), "ws://fake"));
        n.check_network().unwrap();
        n
    }

    fn requests(r: &Rig, method: &str) -> Vec<Value> {
        r.sent.borrow().iter().filter(|v| v["method"] == method).map(|v| v["params"].clone()).collect()
    }

    /// The plan of a loop that watches the address `w`, the funder `f`, and waits for the DAA 1,050.
    fn plan_wf(_: Option<u64>) -> Plan {
        Plan { watch: ["kaspatest:w".to_string()].into(), coins: ["kaspatest:f".to_string()].into(), sync: BTreeSet::new(), deadlines: [1_050u64].into() }
    }

    /// A round starts on an output of a watched address and on a time the loop waits for, and on nothing else: not on
    /// each DAA score, not on an address it does not watch. Between rounds nothing is sent.
    #[test]
    fn a_round_runs_on_a_watched_output_and_on_a_deadline_and_not_otherwise() {
        load_reset();
        let mut frames: Vec<Value> = (1_001..=1_040).map(daa).collect();
        frames.push(utxo("kaspatest:other"));
        frames.extend((1_041..=1_045).map(daa));
        frames.push(utxo("kaspatest:w"));
        frames.extend((1_046..=1_100).map(daa));
        let r = rig(frames);
        let end = r.end.clone();
        set_test_stop(Some(Box::new(move || end.get())));
        let mut node = Some(conn(&r, None));
        let mut connect = || -> R<Node<WsTransport>> { Err("no second connection in this test".into()) };
        let mut l = Listen { resync: 600, rounds: 0, connect: &mut connect, sleep: &|_| panic!("no backoff"), load_file: None, folder: None };
        let woke: RefCell<Vec<Wake>> = RefCell::new(vec![]);
        let asked_before = RefCell::new(vec![]);
        let sent = r.sent.clone();
        let ran = run(&mut l, &mut node, &mut plan_wf, &mut |_, w| {
            asked_before.borrow_mut().push(sent.borrow().len());
            woke.borrow_mut().push(w.clone());
            vec![]
        })
        .unwrap();
        set_test_stop(None);
        let woke = woke.into_inner();
        let whys: Vec<String> = woke.iter().map(|w| w.why.join("; ")).collect();
        assert_eq!(ran, 3, "{whys:#?}");
        assert!(whys[0].contains("the first round"));
        assert!(woke[1].chain && !woke[1].coins && whys[1].contains("an output of a watched object changed") && woke[1].daa == Some(1_045), "{whys:?}");
        assert!(!woke[2].chain && !woke[2].coins && whys[2].contains("the DAA score reached 1050") && woke[2].daa == Some(1_050), "{whys:?}");
        // The subscriptions: the DAA score, then the two addresses in one request; nothing else was asked.
        let subs = requests(&r, "subscribe");
        assert_eq!(subs, vec![json!({"VirtualDaaScoreChanged": {}}), json!({"UtxosChanged": {"addresses": ["kaspatest:f", "kaspatest:w"]}})]);
        let l = load();
        assert_eq!(l.requests.get("subscribe"), Some(&2));
        assert_eq!(l.requests.values().sum::<u64>(), 3, "the network checked once, two subscriptions: {:?}", l.requests);
        assert_eq!(l.notes.get("virtualDaaScoreChanged"), Some(&100));
        assert_eq!(l.notes.get("utxosChanged"), Some(&2));
    }

    /// An idle hour: 36,000 DAA scores and no output changed. The loop runs its first round and the slow round every
    /// 600 DAA (60), and asks nothing itself between them: what the rounds ask is theirs.
    #[test]
    fn an_idle_hour_is_sixty_slow_rounds_and_no_request_between() {
        load_reset();
        let r = rig((1_001..=37_000).map(daa).collect());
        let end = r.end.clone();
        set_test_stop(Some(Box::new(move || end.get())));
        let mut node = Some(conn(&r, None));
        let mut connect = || -> R<Node<WsTransport>> { Err("no second connection".into()) };
        let mut l = Listen { resync: 600, rounds: 0, connect: &mut connect, sleep: &|_| panic!("no backoff"), load_file: None, folder: None };
        let mut n = 0;
        let ran = run(&mut l, &mut node, &mut plan_wf, &mut |_, w| {
            n += 1;
            assert!(n == 1 || w.why.iter().any(|y| y.contains("the slow round") || y.contains("reached 1050")), "{w:?}");
            vec![]
        })
        .unwrap();
        set_test_stop(None);
        // The first, the deadline at 1,050, then every 600 DAA after the last round: 61 slow rounds in 36,000 DAA.
        assert_eq!(ran, 1 + 1 + 59, "rounds of an idle hour");
        let l = load();
        assert_eq!(l.requests.values().sum::<u64>(), 3, "the network checked once and two subscriptions; nothing between rounds: {:?}", l.requests);
        assert_eq!(l.connections, 1);
    }

    /// A dropped connection is made again after 1 s, then 2 s; on the new one the DAA score and the addresses are
    /// subscribed again and everything is read again.
    #[test]
    fn a_dropped_connection_is_made_again_subscribed_again_and_read_again() {
        load_reset();
        let first = rig((1_001..=1_010).map(daa).collect());
        let second = rig((1_011..=1_020).map(daa).collect());
        let end = second.end.clone();
        set_test_stop(Some(Box::new(move || end.get())));
        let mut node = Some(conn(&first, Some(10)));
        let tries = Cell::new(0);
        let mut connect = || -> R<Node<WsTransport>> {
            tries.set(tries.get() + 1);
            if tries.get() == 1 {
                return Err("cannot connect to the node ws://fake: refused".into());
            }
            Ok(conn(&second, None))
        };
        let slept = RefCell::new(vec![]);
        let sleep = |d: Duration| slept.borrow_mut().push(d);
        let mut l = Listen { resync: 600, rounds: 0, connect: &mut connect, sleep: &sleep, load_file: None, folder: None };
        let woke: RefCell<Vec<Wake>> = RefCell::new(vec![]);
        run(&mut l, &mut node, &mut plan_wf, &mut |_, w| {
            woke.borrow_mut().push(w.clone());
            vec![]
        })
        .unwrap();
        set_test_stop(None);
        assert_eq!(slept.into_inner(), vec![Duration::from_secs(1), Duration::from_secs(2)], "1 s, then 2 s");
        let woke = woke.into_inner();
        assert_eq!(woke.len(), 2);
        assert!(woke[1].why[0].contains("connected again: everything is read again") && woke[1].chain && woke[1].coins && woke[1].sync, "{woke:?}");
        assert_eq!(requests(&second, "subscribe"), vec![json!({"VirtualDaaScoreChanged": {}}), json!({"UtxosChanged": {"addresses": ["kaspatest:f", "kaspatest:w"]}})], "subscribed again on the new connection");
        assert_eq!(load().connections, 2);
    }

    /// `node daa --listen --every 100`: a line where the score passes each multiple of 100, the first score heard said
    /// as `now`; asked nothing after its subscription; a dropped connection made again after 1 s (written down, not
    /// slept), subscribed again, and the next multiple said where it is passed.
    #[test]
    fn node_daa_listen_says_each_multiple_and_asks_nothing_after_its_subscription() {
        load_reset();
        set_test_sleep(true);
        let first = rig((1_000..=1_250).map(daa).collect());
        let second = rig((1_251..=1_420).map(daa).collect());
        let end = second.end.clone();
        set_test_stop(Some(Box::new(move || end.get())));
        let (script, sent, end2, d2) = (second.script.clone(), second.sent.clone(), second.end.clone(), second.daa.clone());
        crate::node::set_test_wire(Some(Box::new(move |_| Ok(Box::new(Fake { script: script.clone(), replies: VecDeque::new(), sent: sent.clone(), end: end2.clone(), drop_after: None, given: 0, daa: d2.clone() }) as Box<dyn Wire>))));
        let node = conn(&first, Some(251));
        let a = crate::args::Args::parse(&["node", "daa", "--listen", "--every", "100", "--node", "ws://fake"].map(String::from)).unwrap();
        let mut out: Vec<u8> = vec![];
        crate::cmds::listen_daa(&a, node, &mut out).unwrap();
        crate::node::set_test_wire(None);
        set_test_stop(None);
        let slept = test_slept();
        set_test_sleep(false);
        let text = String::from_utf8(out).unwrap();
        let scores: Vec<&str> = text.lines().filter(|l| l.starts_with("score ")).collect();
        assert_eq!(scores, vec!["score 1100", "score 1200", "score 1300", "score 1400"], "{text}");
        assert!(text.contains("now 1000") && text.contains("the connection to the node is lost"), "{text}");
        assert_eq!(slept, vec![Duration::from_secs(1)]);
        let l = load();
        assert_eq!((l.requests.get("getBlockDagInfo"), l.requests.get("subscribe"), l.connections), (Some(&2), Some(&2), 2), "each connection checked once and subscribed once: {:?}", l.requests);
        assert_eq!(l.notes.get("virtualDaaScoreChanged"), Some(&421));
    }

    /// Review T37-1: a deadline every 100 DAA (`bwatch::plan_of` with `--jobs ...,liquidate`: the next grid time plus
    /// 30) must not postpone the slow round, the one round that reads the chain when no watched output was notified.
    /// Over 2,000 DAA with no output changed, the chain is read at least three times (the first round and a slow round
    /// every 600 DAA).
    #[test]
    fn t37_1_deadline_rounds_do_not_postpone_the_slow_round() {
        load_reset();
        let r = rig((1_001..=3_000).map(daa).collect());
        let end = r.end.clone();
        set_test_stop(Some(Box::new(move || end.get())));
        let mut node = Some(conn(&r, None));
        let mut connect = || -> R<Node<WsTransport>> { Err("no second connection in this test".into()) };
        let mut l = Listen { resync: 600, rounds: 0, connect: &mut connect, sleep: &|_| panic!("no backoff"), load_file: None, folder: None };
        let mut plan = |d: Option<u64>| Plan {
            watch: ["kaspatest:w".to_string()].into(),
            coins: BTreeSet::new(),
            sync: BTreeSet::new(),
            deadlines: d.map(|d| (d / 100 + 1) * 100 + 30).into_iter().collect(),
        };
        let chain_reads = RefCell::new(0u32);
        let rounds = RefCell::new(0u32);
        run(&mut l, &mut node, &mut plan, &mut |_, w| {
            *rounds.borrow_mut() += 1;
            if w.chain {
                *chain_reads.borrow_mut() += 1;
            }
            vec![]
        })
        .unwrap();
        set_test_stop(None);
        assert!(*rounds.borrow() >= 15, "a round at each grid deadline: {}", rounds.borrow());
        assert!(*chain_reads.borrow() >= 3, "rounds that read the chain over 2,000 DAA: {} (the slow round never came)", chain_reads.borrow());
        assert_eq!(*chain_reads.borrow(), 4, "the first, then 1,601, 2,201 and 2,801");
    }

    /// Review T37-8: a file another process writes into the loop's folder between rounds starts a round that reads the
    /// chain, with no request to the node; a file it already had does not.
    #[test]
    fn t37_8_a_file_written_into_the_folder_starts_a_round() {
        load_reset();
        let dir = std::env::temp_dir().join(format!("kpf-t37-8-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("old.json"), "{}").unwrap();
        // (Each DAA score is let out a few milliseconds apart, so that the once-a-second look comes between them.)
        let r = rig((1_001..=1_400).map(daa).collect());
        let end = r.end.clone();
        set_test_stop(Some(Box::new(move || end.get())));
        let mut node = Some(conn(&r, None));
        let mut connect = || -> R<Node<WsTransport>> { Err("no second connection".into()) };
        let mut l = Listen { resync: 600, rounds: 0, connect: &mut connect, sleep: &|_| panic!("no backoff"), load_file: None, folder: Some(dir.clone()) };
        let woke: RefCell<Vec<Wake>> = RefCell::new(vec![]);
        let calls = Cell::new(0);
        // (The file is written by "another process" between rounds: here, as the plan is read after the first round.)
        let mut plan = |_: Option<u64>| {
            calls.set(calls.get() + 1);
            if calls.get() == 2 {
                std::fs::write(dir.join("new-out0-bilateral-position.json"), "{}").unwrap();
            }
            Plan { watch: ["kaspatest:w".to_string()].into(), coins: BTreeSet::new(), sync: BTreeSet::new(), deadlines: BTreeSet::new() }
        };
        let sent_before = r.sent.borrow().len();
        run(&mut l, &mut node, &mut plan, &mut |_, w| {
            woke.borrow_mut().push(w.clone());
            vec![]
        })
        .unwrap();
        set_test_stop(None);
        let woke = woke.into_inner();
        assert_eq!(woke.len(), 2, "the first round, and the one the file started: {woke:?}");
        assert!(woke[1].chain && woke[1].why.iter().any(|y| y.contains("a file was written into the folder")), "{woke:?}");
        assert!(woke[1].daa.is_some_and(|d| d <= 1_012), "at the next look, within ten DAA: {woke:?}");
        assert_eq!(r.sent.borrow().len(), sent_before + 2, "the DAA score and the address subscribed; the folder looked at with no request");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A node that refuses the subscription of outputs: said, and the loop goes on with the DAA score's: its times, and
    /// the chain read twice as often as the slow round (a slow poll, review T37-7), never asking every second.
    #[test]
    fn a_node_that_notifies_no_outputs_leaves_a_slow_poll() {
        load_reset();
        struct NoUtxos(Fake);
        impl Wire for NoUtxos {
            fn send(&mut self, text: &str) -> Result<(), String> {
                let v: Value = serde_json::from_str(text).unwrap();
                if v["params"].get("UtxosChanged").is_some() {
                    self.0.sent.borrow_mut().push(v.clone());
                    self.0.replies.push_back(json!({"id": v["id"], "error": {"message": "Method unavailable: utxoindex is not enabled"}}).to_string());
                    return Ok(());
                }
                self.0.send(text)
            }
            fn recv(&mut self, w: Duration) -> Result<Option<String>, String> {
                self.0.recv(w)
            }
        }
        let r = rig((1_001..=2_300).map(daa).collect());
        let end = r.end.clone();
        set_test_stop(Some(Box::new(move || end.get())));
        let f = Fake { script: r.script.clone(), replies: VecDeque::new(), sent: r.sent.clone(), end: r.end.clone(), drop_after: None, given: 0, daa: r.daa.clone() };
        let mut n = Node::new(WsTransport::with_wire(Box::new(NoUtxos(f)), "ws://fake"));
        n.check_network().unwrap();
        let mut node = Some(n);
        let mut connect = || -> R<Node<WsTransport>> { Err("none".into()) };
        let mut l = Listen { resync: 600, rounds: 0, connect: &mut connect, sleep: &|_| panic!("no backoff"), load_file: None, folder: None };
        let ran = run(&mut l, &mut node, &mut plan_wf, &mut |_, _| vec![]).unwrap();
        set_test_stop(None);
        assert_eq!(ran, 6, "the first, the deadline, and the chain read every 300 DAA from the first: 1,301, 1,601, 1,901, 2,201");
        assert_eq!(requests(&r, "subscribe").len(), 2, "the outputs asked once, refused, and not again");
    }

    /// Review T37-7: a refusal of the outputs' subscription is of one connection: the connection made again asks it
    /// again, and the loop listens to the outputs on it.
    #[test]
    fn t37_7_a_refusal_is_asked_again_of_a_new_connection() {
        load_reset();
        struct NoUtxos(Fake);
        impl Wire for NoUtxos {
            fn send(&mut self, text: &str) -> Result<(), String> {
                let v: Value = serde_json::from_str(text).unwrap();
                if v["params"].get("UtxosChanged").is_some() {
                    self.0.sent.borrow_mut().push(v.clone());
                    self.0.replies.push_back(json!({"id": v["id"], "error": {"message": "Method unavailable: utxoindex is not enabled"}}).to_string());
                    return Ok(());
                }
                self.0.send(text)
            }
            fn recv(&mut self, w: Duration) -> Result<Option<String>, String> {
                self.0.recv(w)
            }
        }
        let first = rig((1_001..=1_010).map(daa).collect());
        let second = rig((1_011..=1_020).map(daa).collect());
        let end = second.end.clone();
        set_test_stop(Some(Box::new(move || end.get())));
        let f = Fake { script: first.script.clone(), replies: VecDeque::new(), sent: first.sent.clone(), end: first.end.clone(), drop_after: Some(10), given: 0, daa: first.daa.clone() };
        let mut n = Node::new(WsTransport::with_wire(Box::new(NoUtxos(f)), "ws://fake"));
        n.check_network().unwrap();
        let mut node = Some(n);
        let mut connect = || -> R<Node<WsTransport>> { Ok(conn(&second, None)) };
        let sleep = |_: Duration| {};
        let mut l = Listen { resync: 600, rounds: 0, connect: &mut connect, sleep: &sleep, load_file: None, folder: None };
        run(&mut l, &mut node, &mut plan_wf, &mut |_, _| vec![]).unwrap();
        set_test_stop(None);
        let asked = requests(&second, "subscribe");
        assert!(asked.iter().any(|p| p.get("UtxosChanged").is_some()), "the outputs asked again of the new connection: {asked:?}");
    }
}
