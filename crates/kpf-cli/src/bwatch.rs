//! The watch's loop over bilateral positions, and its delegate (docs/DESIGN-STEP3-OFFERED.md 3, as review T33 left it;
//! its section "As built, part B"; the feature `bilateral`).
//!
//! `executor run --dir DIR (--keys KEY,... | --watch-for KEY,...) --jobs ...`: a loop that never exits. Each round (a
//! fast listing and the work it starts, every `--loop` seconds) does, in this order: disputes of the other side's wrong
//! statements, each its own transaction on its own coin, and the answer of each chained on it (duties 1 and 3); a
//! shield answered and the lie it shields disputed (2); the disputes of its keys' own statements answered (4); every
//! statement on its positions that stood applied, a late one voided, a point nobody answered lapsed, a late dispute
//! dismissed (5); a liquidation (6, `--keys` alone); one merge or net (7); its own notes cancelled at their expiry or
//! where of no position, or placed again (`--reoffer`; 8, `--keys` alone); and the alarms (9, 10). What fails in a
//! round is said as an alarm and the next round comes: the only defence never stops itself (review T33's Q1).
//!
//! The folder `DIR` is what the loop knows: the files the participant's tool writes as it acts (`--begin-from` copies
//! another folder's in at the first round), and, with a node, what the loop reads of the chain each round: the outputs
//! of the objects it watches are listed (one call), and an object that is gone is followed to the transaction that
//! spent it, at the node's waiting transactions or by the copies of the library's scripts walked back through the
//! chain; what that transaction made is rebuilt from the arguments it showed and held to its output's script
//! (`hash_spk`), and its file written. What cannot be rebuilt is listed by its outpoint and alarms every round, and is
//! never disputed blind (Q4).
//!
//! Judging a price (3.3): the loop's own reading of the feed the market names, one log a market (`--feed-log
//! MARKET=FILE`), at the statement's own grid time or the two either side (T29-10), held to the leg's limit; a price
//! is disputed only where it is beyond the position's tolerance and `--margin-bps` (16 unless said; below it refused
//! unless `--force`) from every one of them. Ends and rows are judged exactly. A position on which a dispute of the
//! loop's was answered right (a bond lost) is disputed no more and alarms every round until `--resume FILE`; a bond
//! above `--bond-max` is not posted and alarms every round.
//!
//! The delegate (`--watch-for`, 3.4 b): the participant's public keys and its folder, and no key of its: duties 1 to
//! 5, merges and same-way nets by nobody's signature, and the alarms. It never liquidates, offers or sets off.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use kaspa_consensus_core::tx::{Transaction, TransactionOutpoint};
use kpf_protocol::bilateral::{stater_of, Bilateral, BilateralObj, Outs, Pointed, PosWithdraw, Statement, KIND_POSITION_LIQUIDATE, KIND_POSITION_WITHDRAW};
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::committee::blake2b;
use kpf_protocol::cross::{SIDE_A, SIDE_B};
use kpf_protocol::error::to_hex;
use kpf_protocol::network::{p2pk_address, p2sh_address, Network};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::thin::LATE_AGAIN;
use kpf_protocol::thin_build::{hash_spk, LibScript, Payer};
use kpf_protocol::thin_read::pushes;
use kpf_protocol::tx::{KeySet, KeyUtxo};
use serde_json::{json, Value};

use crate::args::{fmt_kas, Args};
use crate::bilateral_cmds::{kind_word, live, load, opening_bilateral, sent, side_word, write_bilateral, Loaded, Made2};
use crate::cmds::{e, int_or, R};
use crate::fees::{sign_bound, Bound};
use crate::files::{funding_utxos, parse_utxos, read_json, write_json};
use crate::node::{chain_tx, ChainTx};
use crate::tcmds::N;

/// Ten DAA a second (testnet-10).
const DAA_PER_SECOND: i64 = 10;
/// The least margin beyond the tolerance a price is disputed at (3.3): the most two readers of one feed differed over
/// the logs, 15.54 basis points (m).
pub const MARGIN_BPS_LEAST: i64 = 16;
/// What the citation path is taken to need where no answer of a price was measured (4.2: about 40 s, once).
const C_ASSUMED: f64 = 40.0;
/// The state the loop keeps in its folder.
const STATE: &str = "watch-state.json";
/// Where its reading of the chain stands.
const CURSOR: &str = "watch-cursor.json";
/// The scripts whose copies a transaction on a bilateral position spends: walked back where a watched object went.
const WALKED: [&str; 15] = ["KpfBiState", "KpfStmtDisputePoint", "KpfStmtApply", "KpfStmtVoid", "KpfBiAnswerWithdraw", "KpfBiAnswerClose", "KpfBiAnswerPrice", "KpfStmtAnswerRow", "KpfBiDeposit", "KpfBiMerge", "KpfBiNet", "KpfBiHandOver", "KpfOfferTakeBilateral", "KpfBiCloseBoth", "KpfOfferPlaceBilateral"];

/// The jobs of the loop, and which a delegate may not have.
const JOBS: [&str; 6] = ["keep", "watch", "liquidate", "merge", "net", "offers"];

/// Whether `executor run --dir` is the loop (and not the one pass of `--jobs merge,net` of step 2).
pub fn is_loop(a: &Args) -> bool {
    a.has("watch-for") || a.has("rounds") || a.has("loop") || a.has("bond-max") || a.get("jobs").is_some_and(|j| j.split(',').any(|x| !["merge", "net"].contains(&x.trim())))
}

/// What the loop keeps between rounds and runs (`DIR/watch-state.json`).
#[derive(Default)]
struct State {
    /// Positions disputed no more (a bond lost), by `position_id`, and why.
    stopped: Vec<(String, String)>,
    /// The disputes the loop sent: the hash of the statement as it would stand again if the point were answered right,
    /// the position's id, the point.
    disputed: Vec<(String, String, i64)>,
    /// Seconds from a statement's landing to the moment the loop saw it, and from a send to its landing.
    seen: Vec<f64>,
    landed: Vec<f64>,
    /// Seconds from a dispute's landing to its citation's (a price answered).
    cited: Vec<f64>,
    /// What the loop sent and has not seen land: the hash of the object it made, the node's DAA when it was sent.
    pending: Vec<(String, i64)>,
    /// Statements seen, by hash.
    known: HashSet<String>,
}

impl State {
    fn read(dir: &Path) -> State {
        let Ok(v) = read_json(&dir.join(STATE).display().to_string()) else { return State::default() };
        let strs = |k: &str| v.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
        let nums = |k: &str| strs(k).iter().filter_map(Value::as_f64).collect::<Vec<f64>>();
        State {
            stopped: strs("stopped").iter().filter_map(|x| Some((x.get("position")?.as_str()?.to_string(), x.get("why")?.as_str()?.to_string()))).collect(),
            disputed: strs("disputed").iter().filter_map(|x| Some((x.get("again")?.as_str()?.to_string(), x.get("position")?.as_str()?.to_string(), x.get("point")?.as_i64()?))).collect(),
            seen: nums("seen"),
            landed: nums("landed"),
            cited: nums("cited"),
            pending: strs("pending").iter().filter_map(|x| Some((x.get("made")?.as_str()?.to_string(), x.get("sent")?.as_i64()?))).collect(),
            known: strs("known").iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        }
    }

    fn write(&self, dir: &Path) -> R<()> {
        let last = |v: &[f64]| v.iter().rev().take(50).rev().copied().collect::<Vec<f64>>();
        let mut known: Vec<&String> = self.known.iter().collect();
        known.sort();
        write_json(
            &dir.join(STATE),
            &json!({
                "format": "kpf-watch/1",
                "stopped": self.stopped.iter().map(|(p, w)| json!({"position": p, "why": w})).collect::<Vec<_>>(),
                "disputed": self.disputed.iter().map(|(a, p, k)| json!({"again": a, "position": p, "point": k})).collect::<Vec<_>>(),
                "seen": last(&self.seen), "landed": last(&self.landed), "cited": last(&self.cited),
                "pending": self.pending.iter().map(|(m, s)| json!({"made": m, "sent": s})).collect::<Vec<_>>(),
                "known": known,
            }),
        )
    }

    /// `D` (3.2): from a statement's landing to its dispute's, the most of the last seen and the most of the last
    /// sends to land; `None` where neither was measured.
    fn d(&self) -> Option<f64> {
        let most = |v: &[f64]| v.iter().rev().take(20).copied().fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x))));
        match (most(&self.seen), most(&self.landed)) {
            (None, None) => None,
            (s, l) => Some(s.unwrap_or(0.0) + l.unwrap_or(0.0)),
        }
    }

    fn c(&self) -> Option<f64> {
        self.cited.iter().rev().take(20).copied().fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x))))
    }
}

/// A position's identity for the stop (3.3): its two keys and its fixed part, which a statement on it does not change.
fn position_id(x: &Bilateral) -> String {
    to_hex(&blake2b(&[&x.a_key[..], &x.b_key[..], &x.fixed_hash()[..]].concat()))[..16].to_string()
}

/// The loop's configuration, read once.
struct Watch {
    a: Args,
    net: Network,
    dir: PathBuf,
    /// The keys watched: the participant's.
    me: Vec<[u8; 32]>,
    delegate: bool,
    jobs: Vec<&'static str>,
    bond_max: i64,
    margin_bps: i64,
    /// One log a market (`None`: the log of the one market watched; review T35-4).
    feeds: Vec<(Option<[u8; 32]>, String)>,
    /// Whether a log of no market said serves this round: the folder's positions are of one market (set each round).
    one_market: std::cell::Cell<bool>,
    funder: [u8; 32],
    keys: KeySet,
    resumed: Option<String>,
}

/// `executor run` as the loop (`is_loop`).
pub fn loop_cmd(a: &Args, net: Network, node: &mut N) -> R<()> {
    let dir = PathBuf::from(a.need("dir")?);
    if a.has("keys") && a.has("watch-for") {
        return Err("--keys or --watch-for: the participant's own loop, or a delegate's".into());
    }
    let delegate = a.has("watch-for");
    let jobs: Vec<&'static str> = match a.get("jobs") {
        None => vec!["keep", "watch"],
        Some(s) => s.split(',').map(str::trim).map(|j| JOBS.iter().copied().find(|x| *x == j).ok_or_else(|| format!("--jobs takes {}, not `{j}`", JOBS.join(", ")))).collect::<R<Vec<_>>>()?,
    };
    if delegate {
        if let Some(j) = jobs.iter().find(|j| ["liquidate", "offers"].contains(j)) {
            return Err(format!("REFUSED: a delegate (--watch-for) holds no key of the participant's: it never liquidates, offers or sets off (docs/DESIGN-STEP3-OFFERED.md 3.4, review T33's Q16), so --jobs {j} is not its"));
        }
        if a.has("reoffer") || a.has("withdraw-surplus") {
            return Err("REFUSED: a delegate (--watch-for) holds no key of the participant's: --reoffer and a withdrawal of the surplus are the participant's own loop's (--keys)".into());
        }
    }
    let me: Vec<[u8; 32]> = match a.get("keys").or_else(|| a.get("watch-for")) {
        Some(ks) => ks.split(',').map(|k| crate::keys::party(k.trim(), net)).collect::<R<Vec<_>>>()?,
        None => return Err("give --keys KEY[,KEY] (your own keys: the participant's loop) or --watch-for KEY[,KEY] (a delegate's, with no key of the participant's)".into()),
    };
    if (jobs.contains(&"watch") || jobs.contains(&"liquidate")) && !a.has("bond-max") {
        return Err("REFUSED: --bond-max KAS is required with `watch` and `liquidate`: the most a dispute's or a liquidation's bond is (a dispute's is the statement's own). A bond above it is not posted, and alarms every round".into());
    }
    let bond_max = if a.has("bond-max") { crate::cmds::price(a, "bond-max")? } else { 0 };
    let margin_bps = int_or(a, "margin-bps", MARGIN_BPS_LEAST)?;
    if margin_bps < MARGIN_BPS_LEAST && !a.has("force") {
        return Err(format!("REFUSED: --margin-bps {margin_bps} is below {MARGIN_BPS_LEAST}: two readers of one feed differed by up to 15.54 basis points over the logs, and a right statement disputed loses the bond (docs/DESIGN-STEP3-OFFERED.md 3.3). --force if you mean it"));
    }
    let mut feeds = vec![];
    for f in a.all("feed-log") {
        match f.split_once('=') {
            Some((m, file)) => {
                let id = if m.len() == 64 && m.bytes().all(|b| b.is_ascii_hexdigit()) { kpf_protocol::error::hex32(m).map_err(e)? } else { crate::ccmds::market_parts(m)?.1 };
                feeds.push((Some(id), file.to_string()));
            }
            None => feeds.push((None, f.to_string())),
        }
    }
    if jobs.contains(&"watch") && feeds.is_empty() {
        return Err("REFUSED: the job watch judges prices by the loop's own reading of the feed: --feed-log MARKET=FILE, one log a market (3.3)".into());
    }
    let f = crate::cmds::funder_and_keys(a, true)?.expect("a funder");
    std::fs::create_dir_all(dir.join("spent")).map_err(e)?;
    if let Some(from) = a.get("begin-from") {
        begin_from(&dir, Path::new(from))?;
    }
    // (Review T35-4: a log of no market said is one market's. Where the folder holds positions of several, it is refused.)
    if feeds.iter().any(|(m, _)| m.is_none()) {
        let held = folder_markets(&Watch { a: a.clone(), net, dir: dir.clone(), me: vec![], delegate, jobs: vec![], bond_max: 0, margin_bps: 0, feeds: vec![], funder: [0; 32], keys: KeySet::new(), resumed: None, one_market: std::cell::Cell::new(false) });
        if held.len() > 1 {
            return Err(format!("REFUSED: --feed-log FILE names no market, and the folder holds positions of {} markets: its readings would judge every market's price. Give --feed-log MARKET=FILE, one a market (docs/DESIGN-STEP3-OFFERED.md 3.3)", held.len()));
        }
    }
    let resumed = match a.get("resume") {
        Some(p) => {
            let l = load(p, &mut None, net)?;
            let x = match &l.obj {
                BilateralObj::Position(x) => x.clone(),
                BilateralObj::Statement { on, .. } | BilateralObj::Pointed { on, .. } => on.clone(),
                o => return Err(format!("--resume {p} is an {}, not a position or a statement on one", o.kind())),
            };
            Some(position_id(&x))
        }
        None => None,
    };
    let w = Watch { a: a.clone(), net, dir, me, delegate, jobs, bond_max, margin_bps, feeds, funder: f.key, keys: f.keys, resumed, one_market: std::cell::Cell::new(false) };
    let every = int_or(a, "loop", 2)?.max(1) as u64;
    let rounds = if a.has("rounds") {
        int_or(a, "rounds", 0)?
    } else if node.is_none() {
        println!("no --node and no --rounds: one round over the folder as it stands");
        1
    } else {
        0
    };
    println!("{} of {} key(s), {}: jobs {}; a price disputed beyond the tolerance and {} basis points; bonds up to {} KAS", if w.delegate { "a delegate's watch" } else { "the participant's own loop" }, w.me.len(), if node.is_some() { "reading the chain" } else { "over the folder alone (no --node)" }, w.jobs.join(","), w.margin_bps, fmt_kas(w.bond_max as i128));
    let mut n = 0;
    loop {
        n += 1;
        println!("== round {n}");
        let began = std::time::Instant::now();
        // (It never exits: what fails in a round is an alarm, and the next round comes. Review T33's Q1.)
        if let Err(x) = round(&w, node) {
            println!("ALARM: the round failed: {x}");
        }
        println!("round {n}: {:.1} s", began.elapsed().as_secs_f64());
        if rounds > 0 && n >= rounds {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_secs(every));
    }
}

/// `--begin-from DIR`: the folder that has read nothing begins with another's files (the participant's, given to a
/// delegate: 3.1, 3.4). Each file is held to the node where it is used.
fn begin_from(dir: &Path, from: &Path) -> R<()> {
    if dir.join(CURSOR).exists() {
        println!("the folder has a reading of its own: --begin-from is not read");
        return Ok(());
    }
    let mut k = 0;
    for sub in ["", "spent"] {
        let Ok(rd) = std::fs::read_dir(from.join(sub)) else { continue };
        std::fs::create_dir_all(dir.join(sub)).map_err(e)?;
        for f in rd.flatten() {
            let p = f.path();
            if p.is_file() && p.extension().and_then(|x| x.to_str()) == Some("json") && p.file_name().is_some_and(|n| n != STATE && n != CURSOR) {
                std::fs::copy(&p, dir.join(sub).join(p.file_name().expect("a name"))).map_err(e)?;
                k += 1;
            }
        }
    }
    println!("the folder begins from {}: {k} file(s) copied (a position is rebuilt only from its whole history: 3.1)", from.display());
    Ok(())
}

/// One file of the folder: its path and its object, or why it is not read.
struct Entry {
    path: String,
    l: Loaded,
}

/// The objects of the folder, read with no node, and the files that look like bilateral objects of a watched key and
/// are not read (`unread`).
fn folder(w: &Watch) -> (Vec<Entry>, Vec<String>) {
    let mut out = vec![];
    let mut unread = vec![];
    let Ok(rd) = std::fs::read_dir(&w.dir) else { return (out, unread) };
    let mut paths: Vec<PathBuf> = rd.flatten().map(|f| f.path()).filter(|p| p.is_file() && p.extension().and_then(|x| x.to_str()) == Some("json")).collect();
    paths.sort();
    for p in paths {
        let path = p.display().to_string();
        let Ok(v) = read_json(&path) else { continue };
        if v.get("bilateral").is_none() {
            continue;
        }
        match load(&path, &mut None, w.net) {
            Ok(l) => out.push(Entry { path, l }),
            // (Whose it is cannot be read either: every bilateral file of the folder that is not read is alarmed.)
            Err(x) if crate::bilateral_cmds::broken_at(&path) => unread.push(format!("{path}: a broken position, its count of legs not its chain's ({x})")),
            Err(x) => unread.push(format!("{path}: {x}")),
        }
    }
    (out, unread)
}

/// The markets of the legs of every position the folder's objects are of (review T35-4).
fn folder_markets(w: &Watch) -> Vec<[u8; 32]> {
    let (all, _) = folder(w);
    let mut ms: Vec<[u8; 32]> = vec![];
    for x in all.iter().filter_map(|en| position_of(&en.l.obj)) {
        for l in &x.legs {
            if !ms.contains(&l.market) {
                ms.push(l.market);
            }
        }
    }
    ms
}

/// The log of `market`: its own (`--feed-log MARKET=FILE`), or a log of no market said where the folder's positions are
/// all of one market (review T35-4: never another market's).
fn log_of<'a>(w: &'a Watch, market: &[u8; 32]) -> Option<&'a String> {
    w.feeds.iter().find(|(m, _)| m.as_ref() == Some(market)).or_else(|| w.feeds.iter().find(|(m, _)| m.is_none()).filter(|_| w.one_market.get())).map(|(_, f)| f)
}

/// The position an object of the folder is of.
fn position_of(o: &BilateralObj) -> Option<&Bilateral> {
    match o {
        BilateralObj::Position(x) => Some(x),
        BilateralObj::Statement { on, .. } | BilateralObj::Pointed { on, .. } => Some(on),
        _ => None,
    }
}

fn ours(w: &Watch, x: &Bilateral) -> bool {
    w.me.contains(&x.a_key) || w.me.contains(&x.b_key)
}

/// The present: the node's DAA score, or `--daa`.
fn present(w: &Watch, node: &mut N) -> R<i64> {
    match node.as_mut() {
        Some(n) => Ok(n.check_network()? as i64),
        None => Ok(int_or(&w.a, "daa", 0)?),
    }
}

/// The funder's coins of this round, each to be spent by one transaction alone (`--coins`): the funding file, or the
/// node's list.
fn coins(w: &Watch, node: &mut N) -> R<Vec<KeyUtxo>> {
    let mut v = if let Some(f) = w.a.get("funding") {
        funding_utxos(&parse_utxos(&read_json(f)?)?, &w.funder)
    } else if let Some(n) = node.as_mut() {
        funding_utxos(&n.utxos(&[p2pk_address(&w.funder, w.net)])?, &w.funder)
    } else {
        vec![]
    };
    v.sort_by_key(|c| std::cmp::Reverse(c.amount));
    Ok(v)
}

/// The script copy `name`: the folder `--scripts` (a copy's file, `...-script-NAME.json`), or found at the node.
fn script(w: &Watch, lib: &[u8; 32], name: &'static str, node: &mut N) -> R<LibScript> {
    let mut s = w.a.with_only(&["node", "network"]);
    if let Some(d) = w.a.get("scripts") {
        let want = format!("script-{name}.json");
        let mut files: Vec<PathBuf> = std::fs::read_dir(d).map_err(|x| format!("--scripts {d}: {x}"))?.flatten().map(|f| f.path()).filter(|p| p.to_string_lossy().ends_with(&want)).collect();
        files.sort();
        let f = files.last().ok_or_else(|| format!("--scripts {d} holds no copy of {name}"))?;
        s.set("script", &f.display().to_string());
    }
    crate::bilateral_cmds::script_in(&s, lib, name, node, w.net)
}

/// The arguments the sends of the loop are finished with: the node, the submission, where files go, the fee's flags
/// (and never `--force`: a send the fee's estimate cannot land in time is refused, and alarmed).
fn send_args(w: &Watch) -> Args {
    w.a.with_only(&["node", "network", "submit", "out-dir", "no-save", "fee-rate", "fee-max", "brief"])
}

/// A transaction of the loop signed (bound to a time where it has one) and sent; with `--submit` the files of what it
/// made are written into the folder as well.
fn send(w: &Watch, node: &mut N, title: &str, b: OBuilt, bound: Option<Bound>, lib: &[u8; 32], made: &[Made2]) -> R<OSigned> {
    let sa = send_args(w);
    let sg = match bound {
        Some(bd) => sign_bound(&sa, node, b, &w.keys, bd)?,
        None => b.sign(&w.keys).map_err(e)?,
    };
    sent(&sa, title, &sg, w.net, node, lib, made)?;
    if sa.has("submit") && node.is_some() {
        write_bilateral(&sg.tx, made, lib, w.net, &w.dir)?;
    }
    Ok(sg)
}

/// The prices the loop's feed gives a leg's market at the grid time `t0` (3.3, T29-10): its reading of `t0`, else
/// those of the two grid times either side; each held to the leg's limit. None: no log of that market, or no reading.
fn lines(w: &Watch, market: &[u8; 32], price_max: i64, t0: i64) -> Option<Vec<i64>> {
    let f = log_of(w, market)?;
    let text = std::fs::read_to_string(f).ok()?;
    let ticks = crate::reserve_cmds::tick_readings(&text);
    let grid = crate::reserve_cmds::GRID_DAA;
    let at: Vec<i64> = ticks.iter().filter(|(t, _, _)| *t == t0).map(|(_, _, p)| *p).collect();
    let v: Vec<i64> = if at.is_empty() { ticks.iter().filter(|(t, _, _)| (*t - t0).abs() == grid).map(|(_, _, p)| *p).collect() } else { at };
    (!v.is_empty()).then(|| v.into_iter().map(|p| p.clamp(0, price_max)).collect())
}

/// The newest grid reading of a market's log (a liquidation's price): its time and price.
fn newest(w: &Watch, market: &[u8; 32]) -> Option<(i64, i64, String)> {
    let f = log_of(w, market)?;
    let text = std::fs::read_to_string(f).ok()?;
    crate::reserve_cmds::tick_readings(&text).into_iter().find(|(t, _, _)| t.rem_euclid(crate::reserve_cmds::GRID_DAA) == 0).map(|(t, _, p)| (t, p, f.clone()))
}

/// The first point of `st` on `on` that the loop judges wrong (3.3): an end or a row judged exactly; a price only
/// where it is beyond the tolerance and the margin from every line of the loop's feed of its market at its time.
/// `Err`: why it cannot judge a price (no log, no reading), where nothing exact is wrong.
fn judged(w: &Watch, on: &Bilateral, st: &Statement, tk: &PosWithdraw) -> Result<Option<(i64, String)>, String> {
    let own: Vec<i64> = (0..on.legs.len()).map(|i| tk.rows.get(i).map(|r| r.a).unwrap_or(0)).collect();
    if let Some(pt) = on.wrong_point(st.kind, tk, &st.stater_key, &st.outs, st.held, &own).filter(|p| *p == 0 || p % 2 == 1) {
        return Ok(Some((pt, if pt == 0 { "its end is not the rule's at its own prices".into() } else { format!("its row {} is not the rule's", (pt + 1) / 2) })));
    }
    let g = on.t.g_bps + w.margin_bps;
    for (i, r) in tk.rows.iter().enumerate() {
        let Some(leg) = on.legs.get(i) else { break };
        if log_of(w, &leg.market).is_none() {
            return Err(format!("the market {} has no log of its own (--feed-log MARKET=FILE): its leg is not judged, never by another market's log (no blind dispute)", &to_hex(&leg.market)[..16]));
        }
        let Some(ls) = lines(w, &leg.market, leg.price_max, st.t0) else {
            return Err(format!("the feed of the market {} has no reading at the grid time {} or either side of it: its price is not judged (no blind dispute)", &to_hex(&leg.market)[..16], st.t0));
        };
        if ls.iter().all(|l| (r.a as i128 - *l as i128).abs() * 10_000 > *l as i128 * g as i128) {
            let shown: Vec<String> = ls.iter().map(|l| format!("{} KAS", fmt_kas(*l as i128))).collect();
            return Ok(Some((2 * (i as i64 + 1), format!("its price {} KAS is beyond the tolerance and the margin ({g} basis points) from the feed's {} at its time {}", fmt_kas(r.a as i128), shown.join(" and "), st.t0))));
        }
    }
    Ok(None)
}

/// One round (3.2).
fn round(w: &Watch, node: &mut N) -> R<()> {
    crate::reserve_cmds::picks_anew();
    let mut state = State::read(&w.dir);
    let mut alarms: Vec<String> = vec![];
    if node.is_some() {
        if let Err(x) = read_chain(w, node, &mut state, &mut alarms) {
            alarms.push(format!("the chain was not read this round: {x}"));
        }
    }
    let now = present(w, node)?;
    let (all, unread) = folder(w);
    // (Review T35-4: a log of no market said serves the folder's one market; with several it serves none, and a market
    // with no log of its own is said.)
    let ms = folder_markets(w);
    let unlabelled = w.feeds.iter().any(|(m, _)| m.is_none());
    w.one_market.set(ms.len() <= 1);
    if unlabelled && ms.len() > 1 {
        alarms.push(format!("a --feed-log names no market and the folder holds positions of {} markets: it judges none of them (give --feed-log MARKET=FILE, one a market)", ms.len()));
    }
    if w.jobs.contains(&"watch") {
        for m in &ms {
            if log_of(w, m).is_none() {
                alarms.push(format!("the market {} has no log (--feed-log MARKET=FILE): the legs of it are not judged, and a lie on them stands unless disputed by hand", &to_hex(m)[..16]));
            }
        }
    }
    for u in &unread {
        alarms.push(format!("a file of the folder is not read: {u}. A position the loop cannot read is not disputed blind (3.1): rebuild it from your folder, or (a broken position: a lie applied undisputed) move to a new key, place nothing more from that key, and end it by `position close --both` (T29-9, T32-7)"));
    }
    if let Some(r) = &w.resumed {
        if state.stopped.iter().any(|(p, _)| p == r) {
            println!("--resume: the position {r} is disputed again, at a margin of {} basis points", w.margin_bps);
            state.stopped.retain(|(p, _)| p != r);
        }
    }
    let mut pool = coins(w, node)?;
    // (`--coins N`: N coins each of a bond and fees, so that N disputes of one round go each on its own coin, none
    // waiting for another's change: 3.2, 1.)
    if let Some(want) = w.a.get("coins").and_then(|c| c.parse::<usize>().ok()) {
        let each = w.bond_max + 100_000_000;
        let have = pool.iter().filter(|c| c.amount as i64 >= each).count();
        if have < want {
            let line = format!("the funder holds {have} coin(s) of {} KAS or more, and --coins {want} asks {want}: a dispute each, on its own coin", fmt_kas(each as i128));
            if w.a.has("submit") && node.is_some() && pool.iter().map(|c| c.amount as i64).sum::<i64>() > each * want as i64 {
                println!("{line}: the funder's coins are split (`key coins --count {want} --each {}`)", fmt_kas(each as i128));
                let mut b = w.a.with_only(&["funder", "node", "network", "submit", "out-dir", "no-save", "fee-rate"]);
                b.command = "key coins".into();
                b.set("count", &want.to_string());
                b.set("each", &format!("{each}s"));
                if let Err(x) = crate::xcmds::coins_cmd(&b) {
                    alarms.push(format!("{line}; the split was not sent: {x}"));
                }
            } else {
                alarms.push(format!("{line} (`kpf key coins --count {want} --each {} --funder KEY --node URL --submit`)", fmt_kas(each as i128)));
            }
        }
    }
    let watched: Vec<&Entry> = all.iter().filter(|en| position_of(&en.l.obj).is_some_and(|x| ours(w, x))).collect();
    println!("{} object(s) of the watched keys in {}, at DAA {now}; {} coin(s) of the funder", watched.len(), w.dir.display(), pool.len());
    // (A bond lost: a statement the loop disputed stands again.)
    for en in &watched {
        if let BilateralObj::Statement { on, st, .. } = &en.l.obj {
            let h = to_hex(&st.hash());
            if let Some((_, p, k)) = state.disputed.iter().find(|(a, _, _)| *a == h).cloned() {
                if !state.stopped.iter().any(|(s, _)| *s == p) {
                    state.stopped.push((p.clone(), format!("its dispute of point {k} was answered right: a bond lost, the committee's price and the loop's feed part by more than the margin")));
                }
                state.disputed.retain(|(a, _, _)| *a != h);
                let _ = on;
            }
        }
    }
    let stopped = |x: &Bilateral, state: &State| state.stopped.iter().find(|(p, _)| *p == position_id(x)).map(|(_, why)| why.clone());
    let mut periods = vec![];
    for en in &watched {
        let x = position_of(&en.l.obj).expect("a position");
        periods.push(x.dispute_period);
        if let Some(why) = stopped(x, &state) {
            alarms.push(format!("the position {} ({}) is disputed no more: {why}. Any lie on it takes its margin until `--resume FILE --margin-bps M` (M past the gap the citation showed) or you leave it (`offer place`, `position close`)", position_id(x), en.path));
        }
        if let BilateralObj::Statement { st, .. } = &en.l.obj {
            let h = to_hex(&st.hash());
            if node.is_some() && state.known.insert(h) {
                if let Some(d) = en.l.f.daa {
                    state.seen.push((now - d as i64).max(0) as f64 / DAA_PER_SECOND as f64);
                }
            }
        }
    }
    let watch = w.jobs.contains(&"watch");
    let keep = w.jobs.contains(&"keep");
    // (Review T35-9: what the round judged WRONG, by the statement's hash, and what was done of it. Duty 5 applies none
    // of these.)
    let mut wrong: HashMap<String, (String, String)> = HashMap::new();
    // ---- 1, 3: the other side's wrong statements disputed, each on its own coin, the answer chained on it.
    if watch {
        for en in &watched {
            let BilateralObj::Statement { on, st, said } = &en.l.obj else { continue };
            if w.me.contains(&st.stater_key) {
                continue;
            }
            let Some(tk) = PosWithdraw::read(said) else { continue };
            let Some(landed) = en.l.f.daa else {
                alarms.push(format!("a statement on your position has no landing in its file ({}): give --node, or its DAA", en.path));
                continue;
            };
            if !st.in_time(landed) {
                continue;
            }
            let (pt, why) = match judged(w, on, st, &tk) {
                Ok(Some(v)) => v,
                Ok(None) => continue,
                Err(x) => {
                    alarms.push(format!("{} on your position ({}): {x}", kind_word(st.kind), en.path));
                    continue;
                }
            };
            println!("WRONG: {} by side {} of DAA {}: {why} (point {pt})", kind_word(st.kind), side_word(stater_of(st.kind, tk.side)), st.t0);
            let judged = format!("{why} (point {pt})");
            let key = to_hex(&st.hash());
            if let Some(s) = stopped(on, &state) {
                alarms.push(format!("not disputed: the position is stopped ({s})"));
                wrong.insert(key, (judged, format!("not disputed: the position is stopped ({s})")));
                continue;
            }
            if st.bond > w.bond_max {
                alarms.push(format!("not disputed: its bond is {} KAS, above --bond-max {} KAS: the lie takes the position's margin unless somebody disputes it by DAA {}", fmt_kas(st.bond as i128), fmt_kas(w.bond_max as i128), st.last_dispute()));
                wrong.insert(key, (judged, format!("not disputed: its bond is {} KAS, above --bond-max {} KAS", fmt_kas(st.bond as i128), fmt_kas(w.bond_max as i128))));
                continue;
            }
            if now >= st.last_dispute() || landed as i64 >= st.last_dispute() {
                alarms.push(format!("not disputed: the last time to dispute it, DAA {}, is past: a dispute is dismissed", st.last_dispute()));
                wrong.insert(key, (judged, format!("not disputed: the last time to dispute it, DAA {}, is past", st.last_dispute())));
                continue;
            }
            let done = match dispute_and_answer(w, node, &mut state, &mut pool, &en.l, on, st, &tk, landed, pt, now) {
                Ok(()) => "disputed this round".to_string(),
                Err(x) => {
                    alarms.push(format!("the dispute of {} was not sent: {x}", en.path));
                    format!("its dispute was not sent ({x})")
                }
            };
            wrong.insert(key, (judged, done));
        }
    }
    // ---- 2, 3, 4: disputed statements on the watched positions.
    if watch || keep {
        for en in &watched {
            let BilateralObj::Pointed { on, q, said } = &en.l.obj else { continue };
            let Some(tk) = PosWithdraw::read(said) else { continue };
            let Some(landed) = en.l.f.daa else { continue };
            let st = &q.st;
            let answerable = |p: i64| p == 0 || p % 2 == 1 || (p as usize + 1) / 2 > tk.rows.len();
            let ours_stated = w.me.contains(&st.stater_key);
            let verdict = judged(w, on, st, &tk);
            let wrong_at = verdict.as_ref().ok().and_then(|v| v.as_ref().map(|(p, _)| *p));
            // (5: a dispute that landed after the last time to dispute is dismissed, and lapses nothing:
            // `KpfStmtDisputePoint.lapse`; one nobody answered within the period lapses.)
            if landed as i64 > st.last_dispute() {
                if keep {
                    if let Err(x) = lapse_or_dismiss(w, node, &mut pool, &en.l, q, landed, true) {
                        alarms.push(format!("the dismiss of {} was not sent: {x}", en.path));
                    }
                }
                continue;
            }
            if (landed as i64) + st.dispute_period <= now {
                if keep {
                    if let Err(x) = lapse_or_dismiss(w, node, &mut pool, &en.l, q, landed, false) {
                        alarms.push(format!("the lapse of {} was not sent: {x}", en.path));
                    }
                }
                continue;
            }
            match wrong_at {
                // The statement is wrong: the dispute it carries is answered wrong where it names a wrong point the
                // script answers (3: the loop's own, or anyone's); a right point disputed (a shield, 2) is answered
                // right and the wrong one disputed after it.
                Some(pt) if answerable(q.point) && !w.me.contains(&st.stater_key) => {
                    let point_wrong = q.point == pt || (on.wrong_point(st.kind, &tk, &st.stater_key, &st.outs, st.held, &(0..on.legs.len()).map(|i| tk.rows.get(i).map(|r| r.a).unwrap_or(0)).collect::<Vec<_>>()) == Some(q.point));
                    if point_wrong {
                        if watch {
                            if let Err(x) = answer(w, node, &mut pool, &en.l, live(&en.l, *q), on, &tk, q.point, None) {
                                alarms.push(format!("the answer of {} was not sent: {x}", en.path));
                            }
                        }
                    } else if watch {
                        println!("a SHIELD: the point {} of a wrong statement is disputed ({}): it is answered right at once, and the wrong point {pt} disputed after it (Z7)", q.point, if q.disputer == st.stater_key { "by its own stater" } else { "by another key" });
                        if let Err(x) = shield(w, node, &mut state, &mut pool, &en.l, on, q, &tk, pt, now) {
                            alarms.push(format!("the shield of {} was not countered: {x}", en.path));
                        }
                    }
                }
                Some(_) if !answerable(q.point) => alarms.push(format!("a price of a statement on your position is disputed ({}): answered with the committee's price note (`price write`, then `statement answer --price-note`)", en.path)),
                Some(_) => {}
                // The statement is the rule's: a dispute of the loop's keys' own statement is answered right (4).
                None if ours_stated && q.disputer != st.stater_key => {
                    if !answerable(q.point) {
                        alarms.push(format!("a price of your statement is disputed ({}): answer it with the committee's price note of DAA {} (`price write`, then `statement answer --price-note`) by DAA {}", en.path, st.t0, landed as i64 + st.dispute_period));
                    } else if let Err(x) = answer(w, node, &mut pool, &en.l, live(&en.l, *q), on, &tk, q.point, None) {
                        alarms.push(format!("the answer of {} was not sent: {x}", en.path));
                    }
                }
                None => {
                    if let Err(x) = &verdict {
                        alarms.push(format!("a disputed statement on your position ({}): {x}", en.path));
                    }
                }
            }
        }
    }
    // ---- 5: statements that stood applied (the counterparty's too: Q6), late ones voided.
    if keep {
        for en in &watched {
            let BilateralObj::Statement { on, st, .. } = &en.l.obj else { continue };
            let Some(landed) = en.l.f.daa else { continue };
            let lib = en.l.lib;
            let r = if !st.in_time(landed) && st.max_delay < LATE_AGAIN {
                one_coin(&mut pool).and_then(|c| {
                    let s = script(w, &lib, "KpfStmtVoid", node)?;
                    let b = tb::bilateral_void(&lib, &OLive { daa: landed, ..live(&en.l, *st) }, on, &s, w.funder, payer(w, &c)).map_err(e)?;
                    println!("void: {} landed outside its max delay; {}", en.path, crate::reserve_cmds::void_told(st, landed, &tb::bilateral_shown(on)));
                    // (At the relay floor: no dispute takes a late statement, so a void races nothing a late landing loses. T35-1.)
                    send(w, node, "statement void", b, None, &lib, &[Made2::Script(1, "KpfStmtVoid")]).map(|_| ())
                })
            } else if now >= landed as i64 + st.dispute_period || landed as i64 >= st.last_dispute() {
                // (Review T35-9: the loop never applies what it judged WRONG, disputed or not: the user's own last
                // seconds to dispute it are not closed by the user's own loop.)
                if let Some((judged, done)) = wrong.get(&to_hex(&st.hash())) {
                    alarms.push(format!("not applied: {} was judged WRONG: {judged}; {done}. The loop applies no statement it judged wrong: dispute it by hand by DAA {} (`statement dispute`), or apply it by hand where you judge it right (`statement apply`)", en.path, st.last_dispute()));
                    continue;
                }
                one_coin(&mut pool).and_then(|c| {
                    let s = script(w, &lib, "KpfStmtApply", node)?;
                    let b = tb::bilateral_apply(&lib, &OLive { daa: landed, ..live(&en.l, *st) }, &s, payer(w, &c)).map_err(e)?;
                    println!("apply: {} stood its dispute period ({})", en.path, if w.me.contains(&st.stater_key) { "your own" } else { "the counterparty's: a statement left unapplied freezes the position" });
                    send(w, node, "statement apply", b, None, &lib, &[Made2::Script(1, "KpfStmtApply")]).map(|_| ())
                })
            } else {
                continue;
            };
            if let Err(x) = r {
                alarms.push(format!("{} was not kept: {x}", en.path));
            }
        }
    }
    // ---- 6: liquidations (the participant's own loop).
    if w.jobs.contains(&"liquidate") {
        for en in &watched {
            let BilateralObj::Position(x) = &en.l.obj else { continue };
            if let Err(x) = liquidate(w, node, en, x, now) {
                alarms.push(format!("the liquidation of {} was not sent: {x}", en.path));
            }
        }
    }
    // ---- 7: one merge or net (a delegate's by nobody's signature alone, never a set-off).
    if w.jobs.contains(&"merge") || w.jobs.contains(&"net") {
        let mut b = w.a.with_only(&["funder", "funding", "node", "network", "submit", "out-dir", "no-save", "key", "fee-rate", "fee-max", "watch-for"]);
        b.set("dir", &w.dir.display().to_string());
        b.set("keys", &w.me.iter().map(|k| to_hex(k)).collect::<Vec<_>>().join(","));
        b.set("jobs", &w.jobs.iter().filter(|j| ["merge", "net"].contains(j)).copied().collect::<Vec<_>>().join(","));
        if let Some(d) = w.a.get("scripts") {
            for (flag, name) in [("merge-script", "KpfBiMerge"), ("net-script", "KpfBiNet")] {
                if let Ok(Some(p)) = std::fs::read_dir(d).map(|rd| rd.flatten().map(|f| f.path().display().to_string()).filter(|p| p.ends_with(&format!("script-{name}.json"))).max()) {
                    b.set(flag, &p);
                }
            }
        }
        if let Err(x) = crate::bilateral_cmds::watch_dir(&b, w.net, node) {
            alarms.push(format!("the merge or net was not sent: {x}"));
        }
    }
    // ---- 8: offers (the participant's own loop).
    if w.jobs.contains(&"offers") {
        if let Err(x) = offers(w, node, &all, now) {
            alarms.push(format!("the offers were not kept: {x}"));
        }
    }
    // ---- 9: the measure of the loop against the shortest period watched; the alarms.
    let d = state.d();
    let c = state.c().unwrap_or(C_ASSUMED);
    if let Some(least) = periods.iter().min() {
        let need = 1.5 * d.unwrap_or(0.0).max(c);
        if need * DAA_PER_SECOND as f64 > *least as f64 {
            alarms.push(format!("one and a half of the loop's measured latency ({:.1} s: D {}, C {:.1} s{}) passes the shortest dispute period watched ({least} DAA, {:.1} s): a lie may stand before the loop's dispute or citation lands", need, d.map(|v| format!("{v:.1} s")).unwrap_or_else(|| "not measured".into()), c, if state.c().is_none() { ", assumed" } else { "" }, *least as f64 / DAA_PER_SECOND as f64));
        }
        println!("the loop: D {} (a statement's landing to its dispute's), C {:.1} s{} (a dispute's to its citation's); the shortest period watched {least} DAA", d.map(|v| format!("{v:.1} s")).unwrap_or_else(|| "not measured yet".into()), c, if state.c().is_none() { " (assumed: none measured)" } else { "" });
    }
    for a in &alarms {
        println!("ALARM: {a}");
    }
    if alarms.is_empty() {
        println!("no alarm");
    }
    state.write(&w.dir)
}

/// One coin of the pool for one transaction (`--coins`: a dispute each).
fn one_coin(pool: &mut Vec<KeyUtxo>) -> R<KeyUtxo> {
    if pool.is_empty() {
        return Err("no coin of the funder is left this round: each send is on a coin of its own (`--coins N`: `kpf key coins --count N --each KAS`)".into());
    }
    Ok(pool.remove(0))
}

fn payer<'a>(w: &Watch, c: &'a KeyUtxo) -> Payer<'a> {
    Payer { funds: std::slice::from_ref(c), change_to: w.funder, rate: crate::ocmds::rate(&w.a).unwrap_or(kpf_protocol::tx::MIN_FEE_RATE) }
}

/// The funder's change of a transaction the loop sent: what a transaction chained on it spends.
fn change_of(w: &Watch, sg: &OSigned) -> Vec<KeyUtxo> {
    let id = sg.tx.id();
    let spk = kpf_protocol::tx::p2pk_spk(&w.funder);
    sg.tx.outputs.iter().enumerate().filter(|(_, o)| o.script_public_key == spk && o.covenant.is_none()).map(|(i, o)| KeyUtxo { outpoint: TransactionOutpoint { transaction_id: id, index: i as u32 }, amount: o.value, daa: 0, key: w.funder }).collect()
}

/// Duties 1 and 3: the dispute of the point `pt` of `st` on its own coin, then, where the script answers that point
/// (an end or a row), its answer chained on the dispute's output and its change: half the liar's bond goes to whoever
/// answers, and a liar answers its own lie unless the watch is first.
#[allow(clippy::too_many_arguments)]
fn dispute_and_answer(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, l: &Loaded, on: &Bilateral, st: &Statement, tk: &PosWithdraw, landed: u64, pt: i64, now: i64) -> R<()> {
    let coin = one_coin(pool)?;
    let lib = l.lib;
    let s = script(w, &lib, "KpfStmtDisputePoint", node)?;
    let (b, q) = tb::bilateral_point(&lib, &OLive { daa: landed, ..live(l, *st) }, &s, w.funder, pt, payer(w, &coin)).map_err(e)?;
    println!("dispute: the point {pt}, a bond of {} KAS, by DAA {}", fmt_kas(st.bond as i128), st.last_dispute());
    let said = tk.said();
    let sg = send(w, node, "statement dispute", b, Some(Bound::Land(st.last_dispute())), &lib, &[Made2::Obj(0, BilateralObj::Pointed { on: on.clone(), q, said: said.clone() }, None), Made2::Script(1, "KpfStmtDisputePoint")])?;
    state.disputed.push((to_hex(&st.again().hash()), position_id(on), pt));
    state.pending.push((to_hex(&q.hash()), now));
    let answerable = pt == 0 || pt % 2 == 1;
    if !answerable {
        println!("its price is answered with the committee's citation: by the price note of DAA {} (`price write`, `statement answer --price-note`)", st.t0);
        return Ok(());
    }
    let o = &sg.tx.outputs[0];
    let obj = OLive { s: q, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: now.max(0) as u64 };
    let change = change_of(w, &sg);
    answer(w, node, &mut change.clone(), l, obj, on, tk, pt, Some(()))
}

/// The answer of the point `at` of a disputed statement on `on` (an end or a row), on a coin of the pool; `chained`:
/// on the dispute just sent.
#[allow(clippy::too_many_arguments)]
fn answer(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, l: &Loaded, obj: OLive<Pointed>, on: &Bilateral, tk: &PosWithdraw, at: i64, chained: Option<()>) -> R<()> {
    let coin = one_coin(pool)?;
    let lib = l.lib;
    let q = obj.s;
    let st = q.st;
    let (b, right, name) = if at == 0 {
        let name = if st.kind == KIND_POSITION_WITHDRAW { "KpfBiAnswerWithdraw" } else { "KpfBiAnswerClose" };
        let s = script(w, &lib, name, node)?;
        let (b, r) = tb::bilateral_answer_withdraw(&lib, &obj, on, tk, &s, w.funder, payer(w, &coin), None).map_err(e)?;
        (b, r, name)
    } else {
        let i = ((at + 1) / 2) as usize;
        let g = tk.rows.get(i - 1).map(|r| r.g).unwrap_or([0; 32]);
        let (prev, leg) = opening_bilateral(on, &g).ok_or("the row carries a chain none of the position's: answer the row after it, or the end")?;
        let s = script(w, &lib, "KpfStmtAnswerRow", node)?;
        let (b, r) = tb::bilateral_answer_row(&lib, &obj, tk, at, &prev, &leg, &s, w.funder, payer(w, &coin), None).map_err(e)?;
        (b, r, "KpfStmtAnswerRow")
    };
    println!("answer{}: the point {at} is {}", if chained.is_some() { ", chained on the dispute" } else { "" }, if right { "RIGHT: the statement stands again" } else { "WRONG: the position again; half the stater's bond to the funder" });
    let made = if right { BilateralObj::Statement { on: on.clone(), st: st.again(), said: tk.said() } } else { BilateralObj::Position(on.clone()) };
    // (A dispute period after the dispute landed a lapse may come first; chained, the dispute has not landed yet.)
    send(w, node, "statement answer", b, Some(Bound::Before(obj.daa as i64 + st.dispute_period)), &lib, &[Made2::Obj(0, made, None), Made2::Script(1, name)]).map(|_| ())
}

/// Duty 2 (Z7): a right point of a wrong statement disputed (a shield) answered right at once, and the wrong point
/// `pt` disputed after it, chained on the statement that stands again.
#[allow(clippy::too_many_arguments)]
fn shield(w: &Watch, node: &mut N, state: &mut State, pool: &mut Vec<KeyUtxo>, l: &Loaded, on: &Bilateral, q: &Pointed, tk: &PosWithdraw, pt: i64, now: i64) -> R<()> {
    let coin = one_coin(pool)?;
    let lib = l.lib;
    let obj = live(l, *q);
    let at = q.point;
    let (b, right, name) = if at == 0 {
        let name = if q.st.kind == KIND_POSITION_WITHDRAW { "KpfBiAnswerWithdraw" } else { "KpfBiAnswerClose" };
        let s = script(w, &lib, name, node)?;
        let (b, r) = tb::bilateral_answer_withdraw(&lib, &obj, on, tk, &s, w.funder, payer(w, &coin), None).map_err(e)?;
        (b, r, name)
    } else {
        let i = ((at + 1) / 2) as usize;
        let g = tk.rows.get(i - 1).map(|r| r.g).unwrap_or([0; 32]);
        let (prev, leg) = opening_bilateral(on, &g).ok_or("the row carries a chain none of the position's")?;
        let s = script(w, &lib, "KpfStmtAnswerRow", node)?;
        let (b, r) = tb::bilateral_answer_row(&lib, &obj, tk, at, &prev, &leg, &s, w.funder, payer(w, &coin), None).map_err(e)?;
        (b, r, "KpfStmtAnswerRow")
    };
    if !right {
        return Err(format!("the point {at} disputed is not right after all: it is answered wrong as it is"));
    }
    let again = q.st.again();
    let sg = send(w, node, "statement answer", b, Some(Bound::Before(obj.daa as i64 + q.st.dispute_period)), &lib, &[Made2::Obj(0, BilateralObj::Statement { on: on.clone(), st: again, said: tk.said() }, None), Made2::Script(1, name)])?;
    let o = &sg.tx.outputs[0];
    // (The statement stands again at once, read as a statement of the point disputed's landing: chained on it.)
    let stmt = OLive { s: again, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: obj.daa };
    let mut change = change_of(w, &sg);
    let c2 = one_coin(&mut change)?;
    let s = script(w, &lib, "KpfStmtDisputePoint", node)?;
    let (b2, q2) = tb::bilateral_point(&lib, &stmt, &s, w.funder, pt, payer(w, &c2)).map_err(e)?;
    send(w, node, "statement dispute", b2, Some(Bound::Land(again.last_dispute())), &lib, &[Made2::Obj(0, BilateralObj::Pointed { on: on.clone(), q: q2, said: tk.said() }, None), Made2::Script(1, "KpfStmtDisputePoint")])?;
    state.disputed.push((to_hex(&again.again().hash()), position_id(on), pt));
    let _ = (now, pool);
    Ok(())
}

/// Duty 5: a point nobody answered within the period lapses (both bonds back); a dispute that landed too late is
/// dismissed.
fn lapse_or_dismiss(w: &Watch, node: &mut N, pool: &mut Vec<KeyUtxo>, l: &Loaded, q: &Pointed, landed: u64, dismiss: bool) -> R<()> {
    let coin = one_coin(pool)?;
    let lib = l.lib;
    let s = script(w, &lib, "KpfStmtDisputePoint", node)?;
    let obj = OLive { daa: landed, ..live(l, *q) };
    let on = match &l.obj {
        BilateralObj::Pointed { on, said, .. } => (on.clone(), said.clone()),
        _ => return Err("not a disputed statement".into()),
    };
    if dismiss {
        let b = tb::bilateral_dismiss(&lib, &obj, &s, w.funder, payer(w, &coin)).map_err(e)?;
        println!("dismiss: the dispute landed after the last time to dispute");
        // (At the relay floor: a late dispute is never lapsed, and a dismiss an answer comes before does not land. T35-1.)
        send(w, node, "statement dismiss", b, None, &lib, &[Made2::Obj(0, BilateralObj::Statement { on: on.0, st: q.st.again(), said: on.1 }, None), Made2::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
    } else {
        let b = tb::bilateral_lapse(&lib, &obj, &s, payer(w, &coin)).map_err(e)?;
        println!("lapse: nobody answered the point {} within the period: the position again, both bonds back", q.point);
        send(w, node, "statement lapse", b, Some(Bound::Race), &lib, &[Made2::Obj(0, BilateralObj::Position(on.0), None), Made2::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
    }
}

/// Duty 6: the other side liquidated where it stands below its maintenance less the tolerance at the newest grid
/// reading of its market, and the watched side's own cooldown passed (`position liquidate`, the side's key).
fn liquidate(w: &Watch, _node: &mut N, en: &Entry, x: &Bilateral, now: i64) -> R<()> {
    let Some(mine) = [SIDE_A, SIDE_B].into_iter().find(|s| x.key_of(*s).is_some_and(|k| w.me.contains(&k) && w.keys.has(&k))) else { return Ok(()) };
    let other = 3 - mine;
    if x.legs.iter().any(|l| l.market != x.legs[0].market) {
        return Err("a position of several markets is liquidated at a price a market: by hand (`position liquidate --price` once a market)".into());
    }
    let Some((t0, p, log)) = newest(w, &x.legs[0].market) else { return Ok(()) };
    let held = en.l.f.amount as i64;
    if t0 < x.time_of(mine).unwrap_or(0) || x.liq(other, &vec![p; x.legs.len()], t0, held).is_err() {
        return Ok(());
    }
    if x.bond_of(mine) > w.bond_max {
        return Err(format!("its bond is {} KAS, above --bond-max", fmt_kas(x.bond_of(mine) as i128)));
    }
    println!("liquidate: side {} of {} stands below its maintenance less the tolerance at {} KAS (grid time {t0}; now {now})", side_word(other), en.path, fmt_kas(p as i128));
    let mut b = w.a.with_only(&["funder", "funding", "node", "network", "submit", "out-dir", "no-save", "key", "fee-rate", "fee-max"]);
    b.command = "position liquidate".into();
    b.set("position", &en.path);
    b.set("side", if other == SIDE_A { "a" } else { "b" });
    b.set("feed-log", &log);
    if let Some(d) = w.a.get("scripts") {
        if let Ok(Some(p)) = std::fs::read_dir(d).map(|rd| rd.flatten().map(|f| f.path().display().to_string()).filter(|p| p.ends_with("script-KpfBiState.json")).max()) {
            b.set("script", &p);
        }
    }
    crate::reserve_cmds::picks_anew();
    crate::bilateral_cmds::state_cmd(&b, KIND_POSITION_LIQUIDATE)
}

/// Duty 8: the participant's own notes cancelled at their expiry and where of no position; with `--reoffer` a note a
/// re-strike set aside is placed again at its price, the old one cancelled first (review T34-2).
fn offers(w: &Watch, _node: &mut N, all: &[Entry], now: i64) -> R<()> {
    let positions: Vec<&Entry> = all.iter().filter(|en| matches!(en.l.obj, BilateralObj::Position(_))).collect();
    for en in all {
        let BilateralObj::Offer(o) = &en.l.obj else { continue };
        if !w.me.contains(&o.key) || !w.keys.has(&o.key) {
            continue;
        }
        let of = positions.iter().find(|p| matches!(&p.l.obj, BilateralObj::Position(x) if o.of_position(x)));
        let struck = positions.iter().find(|p| matches!(&p.l.obj, BilateralObj::Position(x) if x.key_of(o.side) == Some(o.key) && !o.of_position(x) && p.l.f.covenant_id == en.l.f.covenant_id));
        let base = ["funder", "funding", "node", "network", "submit", "out-dir", "no-save", "key", "fee-rate", "fee-max"];
        let mut b = w.a.with_only(&base);
        if o.expiry > 0 && o.expiry <= now {
            println!("offers: the note {} reached its expiry (DAA {}): cancelled (a stale note is a free option: review T33's Q9)", en.path, o.expiry);
            b.command = "offer cancel".into();
            b.set("offer", &en.path);
            set_script(w, &mut b, "KpfOfferPlaceBilateral");
            crate::bilateral_cmds::offer_end_cmd(&b, true)?;
            continue;
        }
        if of.is_some() {
            continue;
        }
        match struck {
            Some(p) if w.a.has("reoffer") => {
                println!("offers: the note {} was set aside by a re-strike of the position {}: placed again at its price, {} KAS (--reoffer), the old one cancelled first", en.path, p.path, fmt_kas(o.price as i128));
                let mut b = w.a.with_only(&[&base[..], &["anchor", "registry", "registry-unchecked"]].concat());
                b.command = "offer place".into();
                b.set("position", &p.path);
                b.set("price", &format!("{}s", o.price));
                b.set("gift", &format!("{}s", o.gift));
                if !o.anyone() {
                    b.set("to", &to_hex(&o.to));
                }
                b.set("dir", &w.dir.display().to_string());
                b.set("daa", &now.to_string());
                set_script(w, &mut b, "KpfOfferPlaceBilateral");
                crate::reserve_cmds::picks_anew();
                crate::bilateral_cmds::offer_place_cmd(&b)?;
            }
            _ => {
                println!("offers: the note {} is of no position of the folder: cancelled (a re-strike sets a note aside, and it is taken again where the position comes back to its root: review T34-2)", en.path);
                b.command = "offer cancel".into();
                b.set("offer", &en.path);
                set_script(w, &mut b, "KpfOfferPlaceBilateral");
                crate::bilateral_cmds::offer_end_cmd(&b, true)?;
            }
        }
    }
    Ok(())
}

fn set_script(w: &Watch, b: &mut Args, name: &str) {
    if let Some(d) = w.a.get("scripts") {
        if let Ok(Some(p)) = std::fs::read_dir(d).map(|rd| rd.flatten().map(|f| f.path().display().to_string()).filter(|p| p.ends_with(&format!("script-{name}.json"))).max()) {
            b.set("script", &p);
        }
    }
}

// ================================================================ the chain (3.1), with a node

/// A script number of at most eight bytes.
fn num(b: &[u8]) -> Option<i64> {
    if b.len() > 8 {
        return None;
    }
    let mut v: i64 = 0;
    for (i, x) in b.iter().enumerate() {
        let x = if i + 1 == b.len() { x & 0x7f } else { *x };
        v |= (x as i64) << (8 * i);
    }
    Some(if b.last().is_some_and(|x| x & 0x80 != 0) { -v } else { v })
}

/// The script whose copy answers for the input of `tx` that spent `op`, and that copy's arguments (review T35-2: the
/// copy whose `who` names the spending input, `thin_read::spender_args`; a transaction of several operations is read
/// for each watched object it spends, each by its own copy).
fn spender_of(tx: &Transaction, op: &TransactionOutpoint) -> Option<(&'static str, Vec<Vec<u8>>)> {
    kpf_protocol::thin_read::spender_args(tx, op, |code| tb::bilateral_lib_names().into_iter().find(|n| tb::code_of(n).ok() == Some(code)))
}

/// What a transaction that spent the watched object `l` made under its id, rebuilt from the arguments it showed and held
/// to its output's script (3.1); `others` are the folder's objects (a merge's second position). An empty list where
/// it made nothing under the id (an end, a cancel); `Err` where it made something not rebuilt.
pub(crate) fn made_of(tx: &Transaction, l: &Loaded, others: &[&Loaded]) -> Result<Vec<(usize, BilateralObj)>, String> {
    let lib = l.lib;
    let id = l.f.covenant_id;
    // (A note leaves nothing of its own: a cancel or a refund ends it, and what a taking makes is the position's.)
    if matches!(l.obj, BilateralObj::Offer(_)) {
        return Ok(vec![]);
    }
    let under: Vec<usize> = tx.outputs.iter().enumerate().filter(|(_, o)| o.covenant.map(|c| c.covenant_id) == Some(id) && tb::bilateral_lib_names().iter().all(|n| tb::bilateral_script_spk(n).ok().as_ref() != Some(&o.script_public_key))).map(|(i, _)| i).collect();
    if under.is_empty() {
        return Ok(vec![]);
    }
    let held = |i: usize| tx.outputs[i].value as i64;
    let fits = |i: usize, o: &BilateralObj| tx.outputs[i].script_public_key == hash_spk(&lib, &o.hash());
    let (name, args) = match spender_of(tx, &l.f.op) {
        Some((n, a)) => (n, Some(a)),
        None => ("an unknown script", None),
    };
    let args_of = |want: &str| args.clone().filter(|_| name == want);
    let mut cands: Vec<BilateralObj> = vec![];
    match &l.obj {
        BilateralObj::Position(x) => match name {
            "KpfBiState" => {
                let p = args_of("KpfBiState").ok_or("its arguments are not read")?;
                if p.len() == 12 {
                    let (kind, t0) = (num(&p[5]).unwrap_or(-1), num(&p[6]).unwrap_or(-1));
                    let said = p[7].clone();
                    if let (Some(tk), Some(outs)) = (PosWithdraw::read(&said), Outs::read(&p[8])) {
                        let stater = stater_of(kind, tk.side);
                        if let Some(stater_key) = x.key_of(stater) {
                            let on = x.bound(kind, tk.side, t0);
                            let st = Statement { position: on.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind, t0, arg: blake2b(&said), outs, bond: x.bond_of(stater), stater_key, held: l.f.amount as i64 };
                            cands.push(BilateralObj::Statement { on, st, said });
                        }
                    }
                }
            }
            "KpfBiDeposit" => {
                let delta = held(under[0]) - l.f.amount as i64;
                for side in [SIDE_A, SIDE_B] {
                    if let Ok(y) = x.added(side, delta, l.f.daa.unwrap_or(0) as i64, i64::MAX) {
                        cands.push(BilateralObj::Position(y));
                    }
                }
            }
            "KpfBiMerge" => {
                for o in others {
                    if let BilateralObj::Position(y) = &o.obj {
                        for (p1, p2) in [((x, l), (y, *o)), ((y, *o), (x, l))] {
                            let s1 = kpf_protocol::bilateral::Shown { x: p1.0, held: p1.1.f.amount as i64, landed: p1.1.f.daa.unwrap_or(0) as i64 };
                            let s2 = kpf_protocol::bilateral::Shown { x: p2.0, held: p2.1.f.amount as i64, landed: p2.1.f.daa.unwrap_or(0) as i64 };
                            if let Ok(m) = Bilateral::merge(&s1, &s2, i64::MAX, kpf_protocol::bilateral::By::Both) {
                                cands.push(BilateralObj::Position(m));
                            }
                        }
                    }
                }
            }
            "KpfBiNet" => {
                let p = args_of("KpfBiNet").ok_or("its arguments are not read")?;
                if p.len() >= 9 {
                    let (ia, ib, ep) = (num(&p[6]).unwrap_or(-1), num(&p[7]).unwrap_or(-1), num(&p[8]).unwrap_or(-1));
                    if ia >= 0 && ib >= 0 {
                        if let Ok(kpf_protocol::bilateral::BilateralNet::Goes(y)) = x.net(l.f.amount as i64, ia as usize, ib as usize, ep, l.f.daa.unwrap_or(0) as i64, i64::MAX, kpf_protocol::bilateral::By::Both) {
                            cands.push(BilateralObj::Position(y));
                        }
                    }
                }
            }
            _ => {}
        },
        BilateralObj::Statement { on, st, said } => {
            cands.push(BilateralObj::Position(on.clone()));
            // (A late void writes it again with the other side's quarter in its margin: `Bilateral::voided`.)
            if let Some(d) = l.f.daa {
                cands.push(BilateralObj::Position(on.voided(st, d)));
            }
            if let Some(tk) = PosWithdraw::read(said) {
                if let Some(y) = on.took(tk.side, tk.amount, &tk.rows) {
                    cands.push(BilateralObj::Position(y));
                }
            }
            if let Some(p) = args_of("KpfStmtDisputePoint") {
                if p.len() >= 2 {
                    if let (Ok(disputer), Some(point)) = (<[u8; 32]>::try_from(&p[p.len() - 2][..]), num(&p[p.len() - 1])) {
                        cands.push(BilateralObj::Pointed { on: on.clone(), q: Pointed { st: *st, disputer, point }, said: said.clone() });
                    }
                }
            }
        }
        BilateralObj::Pointed { on, q, said } => {
            cands.push(BilateralObj::Position(on.clone()));
            cands.push(BilateralObj::Statement { on: on.clone(), st: q.st.again(), said: said.clone() });
        }
        _ => {}
    }
    let mut out = vec![];
    for i in under {
        match cands.iter().find(|c| fits(i, c)) {
            Some(c) => out.push((i, c.clone())),
            None => return Err(format!("{name} made an object under the id at output {i} that is not rebuilt from what the transaction shows")),
        }
    }
    Ok(out)
}

/// The reading of the chain of a round (3.1): the outputs of the watched objects listed (one call); an object gone is
/// followed to its spender (the node's waiting transactions, else the copies of the library's scripts walked back
/// from where they stand to where they stood) and what that made rebuilt; files written, those spent moved to
/// `spent/`. What is not rebuilt is an alarm.
fn read_chain(w: &Watch, node: &mut N, state: &mut State, alarms: &mut Vec<String>) -> R<()> {
    let (all, _) = folder(w);
    let watched: Vec<&Entry> = all.iter().filter(|en| match &en.l.obj {
        BilateralObj::Offer(o) => w.me.contains(&o.key),
        o => position_of(o).is_some_and(|x| ours(w, x)),
    }).collect();
    if watched.is_empty() {
        return Ok(());
    }
    let n = node.as_mut().ok_or("no node")?;
    let mut addrs: Vec<String> = watched.iter().map(|en| p2sh_address(&en.l.f.redeem, w.net)).collect();
    addrs.sort();
    addrs.dedup();
    let list = n.utxos(&addrs)?;
    let live: HashMap<TransactionOutpoint, u64> = list.iter().map(|u| (u.op, u.daa)).collect();
    // (A file of an object that landed: its DAA written.)
    for en in &watched {
        if let Some(d) = live.get(&en.l.f.op) {
            if en.l.f.daa != Some(*d) {
                if let Ok(mut v) = read_json(&en.path) {
                    v["daa"] = json!(d);
                    write_json(Path::new(&en.path), &v)?;
                }
                let h = to_hex(&en.l.obj.hash());
                if let Some(k) = state.pending.iter().position(|(m, _)| *m == h) {
                    let (_, sent_at) = state.pending.remove(k);
                    state.landed.push(((*d as i64 - sent_at).max(0)) as f64 / DAA_PER_SECOND as f64);
                }
            }
        }
    }
    let gone: Vec<&&Entry> = watched.iter().filter(|en| en.l.f.daa.is_some() && !live.contains_key(&en.l.f.op)).collect();
    if gone.is_empty() {
        return Ok(());
    }
    // Their spenders: waiting at the node, else in the chain.
    let mut spenders: Vec<(Option<u64>, Transaction)> = vec![];
    let gone_addrs: Vec<String> = gone.iter().map(|en| p2sh_address(&en.l.f.redeem, w.net)).collect();
    if let Ok(p) = n.raw("getMempoolEntriesByAddresses", json!({ "addresses": gone_addrs, "includeOrphanPool": false, "filterTransactionPool": false })) {
        for en in p.get("entries").and_then(Value::as_array).into_iter().flatten() {
            for s in en.get("sending").and_then(Value::as_array).into_iter().flatten() {
                if let Some(t) = s.get("transaction").and_then(|t| kpf_protocol::tx::tx_from_rpc_json(t).ok()) {
                    spenders.push((None, t));
                }
            }
        }
    }
    let missing: Vec<&&&Entry> = gone.iter().filter(|en| !spenders.iter().any(|(_, t)| t.inputs.iter().any(|i| i.previous_outpoint == en.l.f.op))).collect();
    if !missing.is_empty() {
        let lib = missing[0].l.lib;
        for t in walk(w, node, &lib, alarms)? {
            spenders.push((Some(t.daa), t.tx));
        }
    }
    let others: Vec<&Loaded> = all.iter().map(|en| &en.l).collect();
    for en in gone {
        let Some((daa, t)) = spenders.iter().find(|(_, t)| t.inputs.iter().any(|i| i.previous_outpoint == en.l.f.op)) else {
            alarms.push(format!("{} is spent and its spender was not found (neither waiting at the node nor in the span read): the object is unread until its file is given", en.path));
            continue;
        };
        if daa.is_none() {
            println!("seen waiting at the node: a transaction that spends {} ({})", en.path, spender_of(t, &en.l.f.op).map(|c| c.0).unwrap_or("?"));
            continue;
        }
        match made_of(t, &en.l, &others) {
            Ok(made) => {
                let m: Vec<Made2> = made.iter().map(|(i, o)| Made2::Obj(*i, o.clone(), None)).collect();
                write_bilateral(t, &m, &en.l.lib, w.net, &w.dir)?;
                // (The files just written: the landing is the chain's.)
                let tag: String = t.id().to_string().chars().take(8).collect();
                for (i, o) in &made {
                    let p = w.dir.join(format!("{tag}-out{i}-{}.json", o.kind().replace(' ', "-")));
                    if let Ok(mut v) = read_json(&p.display().to_string()) {
                        v["daa"] = json!(daa);
                        write_json(&p, &v)?;
                    }
                }
                let p = Path::new(&en.path);
                if let Some(name) = p.file_name() {
                    let _ = std::fs::rename(p, w.dir.join("spent").join(name));
                }
                println!("read: {} spent by {} ({}): {} object(s) made", en.path, &t.id().to_string()[..8], spender_of(t, &en.l.f.op).map(|c| c.0).unwrap_or("?"), made.len());
            }
            Err(x) => alarms.push(format!("{} was spent by {}: {x}. Unread: no blind dispute (3.1)", en.path, &t.id().to_string()[..8])),
        }
    }
    Ok(())
}

/// The most outpoints one round's walk of the chain reads (review T35-3): where more are left, the cursor keeps what
/// is left and the next round reads on from there.
pub(crate) const WALK_MAX: usize = 200;

/// The transactions of the bilateral library's copies since the loop's last reading (`DIR/watch-cursor.json`): each
/// copy of the scripts that touch a position that stands at a new outpoint names the transaction that wrote it, and
/// the copy that one spent the one before (as `registry sync` walks a registry: `xcmds::follow`); a transaction is
/// fetched from the blocks its accepting chain block merged. Where the walk reached the last reading, the cursor moves
/// to the present; where it stopped at `WALK_MAX` outpoints, the cursor keeps the last reading and what is left to
/// walk, an alarm says so, and the next round goes on from there (review T35-3: a burst of copy moves after a lie
/// does not hide it).
fn walk(w: &Watch, node: &mut N, lib: &[u8; 32], alarms: &mut Vec<String>) -> R<Vec<ChainTx>> {
    let n = node.as_mut().ok_or("no node")?;
    let (txs, left) = walk_on(w.net, &w.dir, n, lib, WALK_MAX)?;
    if left > 0 {
        alarms.push(format!("the reading of the chain stopped at its bound of {WALK_MAX} outpoints with {left} left to walk: the cursor stays at the last reading and the next round goes on from there; what those transactions spent is unread until then (no blind dispute)"));
    }
    Ok(txs)
}

/// [`walk`] on any transport, `cap` outpoints at the most: the transactions found and how many outpoints are left to
/// walk (none: the cursor is at the present).
pub(crate) fn walk_on<T: crate::node::Transport>(net: Network, dir: &Path, n: &mut crate::node::Node<T>, lib: &[u8; 32], cap: usize) -> R<(Vec<ChainTx>, usize)> {
    let addrs: Vec<String> = WALKED.iter().map(|s| p2sh_address(tb::code_of(s).expect("a script"), net)).collect();
    let list = n.utxos(&addrs)?;
    let lib_id = kaspa_consensus_core::Hash::from_bytes(*lib);
    let stand: HashSet<TransactionOutpoint> = list.iter().filter(|u| u.covenant_id == Some(lib_id)).map(|u| u.op).collect();
    let (_, sink) = n.dag()?;
    let cur = read_json(&dir.join(CURSOR).display().to_string()).ok();
    let from = cur.as_ref().and_then(|v| v.get("hash").and_then(Value::as_str).map(String::from));
    let ops = |k: &str| -> Vec<TransactionOutpoint> { cur.as_ref().and_then(|v| v.get(k)).and_then(Value::as_array).map(|a| a.iter().filter_map(|o| crate::files::outpoint_from(o).ok()).collect()).unwrap_or_default() };
    let stood: HashSet<TransactionOutpoint> = ops("stood").into_iter().collect();
    // (A walk cut at its bound left what it did not read, `left`, and the copies' outpoints it began from, `top`.)
    let left_before = ops("left");
    let top: HashSet<TransactionOutpoint> = ops("top").into_iter().collect();
    let write_cursor = |hash: &str, stood: &HashSet<TransactionOutpoint>, left: &[TransactionOutpoint], top: &HashSet<TransactionOutpoint>| -> R<()> {
        let list = |it: Vec<&TransactionOutpoint>| -> Vec<Value> { it.into_iter().map(|o| json!({ "txid": o.transaction_id.to_string(), "index": o.index })).collect() };
        let mut v = json!({ "format": "kpf-watch-cursor/1", "hash": hash, "stood": list(stood.iter().collect()) });
        if !left.is_empty() {
            v["left"] = json!(list(left.iter().collect()));
            v["top"] = json!(list(top.iter().collect()));
        }
        write_json(&dir.join(CURSOR), &v)
    };
    let Some(from) = from else {
        write_cursor(&sink, &stand, &[], &HashSet::new())?;
        println!("the loop's reading of the chain begins this round: what was spent before it is known from the folder's files only");
        return Ok((vec![], 0));
    };
    let mut place: HashMap<String, (usize, String)> = HashMap::new();
    let (mut at, mut k) = (from.clone(), 0usize);
    for _ in 0..200 {
        let step = n.chain_ids(&at)?;
        for (acc, ids) in step.groups {
            for id in ids {
                place.entry(id).or_insert((k, acc.clone()));
                k += 1;
            }
        }
        match step.tip {
            Some(t) if step.added >= 1_000 => at = t,
            _ => break,
        }
    }
    // (The walk stops at an outpoint that stood at the last reading, or where a cut walk began.)
    let stop: HashSet<TransactionOutpoint> = stood.union(&top).copied().collect();
    let mut queue: Vec<TransactionOutpoint> = stand.difference(&stop).copied().collect();
    queue.extend(left_before.iter().copied());
    let mut done: HashSet<TransactionOutpoint> = HashSet::new();
    let mut heads: HashMap<String, (u64, Vec<String>)> = HashMap::new();
    let mut bodies: HashMap<String, Vec<Value>> = HashMap::new();
    let mut got: std::collections::BTreeMap<usize, ChainTx> = Default::default();
    while let Some(op) = queue.pop() {
        if done.contains(&op) {
            continue;
        }
        if done.len() >= cap {
            queue.push(op);
            break;
        }
        done.insert(op);
        let want = op.transaction_id.to_string();
        let Some((k, acc)) = place.get(&want).cloned() else { continue };
        if !heads.contains_key(&acc) {
            let (b, _) = n.block(&acc, false)?;
            let daa = b.get("header").and_then(|h| h.get("daaScore")).and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))).ok_or("a chain block without its DAA score")?;
            let list = |key: &str| b.get("verboseData").and_then(|v| v.get(key)).and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect::<Vec<_>>()).unwrap_or_default();
            heads.insert(acc.clone(), (daa, [list("mergeSetBluesHashes"), list("mergeSetRedsHashes")].concat()));
        }
        let (daa, merged) = heads[&acc].clone();
        let mut found = None;
        for h in &merged {
            if !bodies.contains_key(h) {
                let (b, _) = n.block(h, true)?;
                bodies.insert(h.clone(), b.get("transactions").and_then(Value::as_array).cloned().unwrap_or_default());
            }
            if let Some(t) = bodies[h].iter().find(|t| t.get("verboseData").and_then(|v| v.get("transactionId")).and_then(Value::as_str) == Some(want.as_str())) {
                found = Some(chain_tx(t, daa)?);
                break;
            }
        }
        let Some(t) = found.filter(|t| t.tx.id() == op.transaction_id) else { continue };
        for i in &t.tx.inputs {
            let p = pushes(&i.signature_script);
            let is_copy = p.as_ref().and_then(|p| p.last()).is_some_and(|last| WALKED.iter().any(|s| tb::code_of(s).ok() == Some(&last[..])));
            if is_copy && !stop.contains(&i.previous_outpoint) {
                queue.push(i.previous_outpoint);
            }
        }
        got.insert(k, t);
    }
    let mut left: Vec<TransactionOutpoint> = queue.into_iter().filter(|o| !done.contains(o)).collect();
    left.sort_by_key(|o| (o.transaction_id.to_string(), o.index));
    left.dedup();
    if left.is_empty() {
        write_cursor(&sink, &stand, &[], &HashSet::new())?;
    } else {
        write_cursor(&from, &stood, &left, &top.union(&stand).copied().collect())?;
    }
    Ok((got.into_values().collect(), left.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE;
    use kaspa_consensus_core::tx::{CovenantBinding, ScriptPublicKey, TransactionId, TransactionInput, TransactionOutput};
    use kaspa_consensus_core::Hash;
    use kpf_protocol::bilateral::{bilateral_match, BilateralOrder, BilateralTerms};
    use kpf_protocol::cmarket::CMarket;
    use kpf_protocol::cross::XTerms;
    use kpf_protocol::oracle_build::OPlan;
    use kpf_protocol::state::{LONG, SHORT};
    use kpf_protocol::tx::{bv, iv, MIN_FEE_RATE};
    use secp256k1::{Keypair, Secp256k1, SecretKey};

    const KAS: i64 = 100_000_000;
    const P10: i64 = 1_000_000_000;
    const T0: i64 = 6_500;

    fn kp(seed: u8) -> Keypair {
        Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
    }
    fn xk(k: &Keypair) -> [u8; 32] {
        k.x_only_public_key().0.serialize()
    }
    fn op(n: u32) -> TransactionOutpoint {
        let mut b = [0u8; 32];
        b[..4].copy_from_slice(&n.to_le_bytes());
        b[31] = 0x3b;
        TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
    }
    fn coin(key: [u8; 32], n: u32) -> KeyUtxo {
        KeyUtxo { outpoint: op(50_000 + n), amount: 1_000 * KAS as u64, daa: 6_000, key }
    }
    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kpf-bwatch-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("a folder");
        d
    }

    /// Two built transactions of the shape `[object, copy, funding...] -> [object, copy, change]` made one: the objects
    /// at inputs 0 and 1, their copies at 2 and 3 (each naming its object), the first's funding after
    /// (`auditT35_void.rs`'s `merged`, with no tails).
    fn bundled(b1: &OBuilt, b2: &OBuilt) -> OBuilt {
        let mut m = b1.clone();
        let pick = |b: &OBuilt, i: usize| (b.tx.inputs[i].clone(), b.entries[i].clone(), b.plans[i].clone(), b.input_labels[i].clone());
        let mut ins = vec![pick(b1, 0), pick(b2, 0), pick(b1, 1), pick(b2, 1)];
        for i in 2..b1.tx.inputs.len() {
            ins.push(pick(b1, i));
        }
        for (k, (l, who)) in [(0usize, (2i64, 0u8)), (1, (3, 1)), (2, (0, 0)), (3, (0, 1))] {
            if let OPlan::Contract { args, entry, .. } = &mut ins[k].2 {
                if *entry == "go" {
                    args[0] = iv(l);
                } else {
                    let mut b = vec![0u8; 24];
                    for p in 0..3 {
                        b[8 * p] = who;
                    }
                    args[0] = bv(&b);
                }
            }
        }
        let bind = |o: &TransactionOutput, a: u16| TransactionOutput { covenant: o.covenant.map(|c| CovenantBinding { authorizing_input: a, covenant_id: c.covenant_id }), ..o.clone() };
        let change = b1.tx.outputs[b1.change.expect("a change")].clone();
        let outs = [(bind(&b1.tx.outputs[0], 0), b1.output_labels[0].clone()), (bind(&b2.tx.outputs[0], 1), b2.output_labels[0].clone()), (bind(&b1.tx.outputs[1], 2), b1.output_labels[1].clone()), (bind(&b2.tx.outputs[1], 3), b2.output_labels[1].clone()), (change, "change".to_string())];
        m.tx.inputs = ins.iter().map(|x| x.0.clone()).collect();
        m.entries = ins.iter().map(|x| x.1.clone()).collect();
        m.plans = ins.iter().map(|x| x.2.clone()).collect();
        m.input_labels = ins.iter().map(|x| x.3.clone()).collect();
        m.tx.outputs = outs.iter().map(|x| x.0.clone()).collect();
        m.output_labels = outs.iter().map(|x| x.1.clone()).collect();
        m.change = Some(4);
        m.created = vec![];
        m
    }

    /// Review T35-2, turned round (it was `t35_2_defect_a_bundled_lie_is_not_read` in `auditT35_void.rs`). A long 10 at 10
    /// against B, 20 KAS a side (P, watched for B); A's position Q against C under another registry's id. One transaction
    /// (taken by the engine): Q's object, P's object, Q's `KpfBiState` copy, P's copy, A's coin: A withdraws 0.5 KAS of Q
    /// (right) and closes P at 13 KAS a unit (a lie: the market is at 10). The reader takes P's own copy (its `who` names
    /// P's input) and rebuilds P's statement, the lie, at its output; Q's statement is read from Q's own copy. The loop's
    /// judging of what was read: WRONG, its price beyond the tolerance from the feed's 10 KAS (point 2); the dispute of
    /// that point, built on the statement read, is taken by the engine. Before: the reader took the first copy of the
    /// transaction, Q's, rebuilt nothing on P, alarmed "not rebuilt", and disputed nothing.
    #[test]
    fn t35_2_a_bundled_lie_is_read_and_disputed() {
        let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
        let mut keys = KeySet::new();
        for k in [&a, &b, &c, &f] {
            keys.add_keypair(*k);
        }
        let market = CMarket::testnet(Hash::from_bytes([0x53; 32]).as_bytes(), [0xc0; 32]);
        let funds = [coin(xk(&f), 1)];
        let (g, lib) = tb::bilateral_lib_genesis(1, 10 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("a library");
        let gs = g.sign(&keys).expect("signed");
        let scripts = tb::bilateral_lib_scripts(&gs.tx, 6_000);
        let script = |n: &str| scripts.iter().find(|s| s.s == n).cloned().expect("a script");
        let terms = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let tpl = BilateralTerms { t: terms, market: market.id(), committee: market.committee_id, scale: 100_000_000, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let pos = |long: &Keypair, short: &Keypair, units: i64, m: i64| {
            let l = BilateralOrder { tpl: tpl.hash(), owner: xk(long), direction: LONG, left: units * 100_000_000, price: P10, margin: m, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0 };
            let s = BilateralOrder { owner: xk(short), direction: SHORT, ..l };
            bilateral_match(&tpl, &l, m, &s, m, units * 100_000_000, P10).expect("a match").position
        };
        let (x, q) = (pos(&a, &b, 10, 20 * KAS), pos(&a, &c, 1, 2 * KAS));
        let (p_id, q_id) = (Hash::from_bytes([0x81; 32]), Hash::from_bytes([0x82; 32]));
        let p_on = OLive { value: x.pot() as u64, s: x.clone(), id: Some(p_id), op: op(600), daa: 6_000 };
        let q_on = OLive { value: q.pot() as u64, s: q.clone(), id: Some(q_id), op: op(601), daa: 6_000 };
        let (lie, ltk, _) = x.leave(SIDE_A, &[P10 * 13 / 10], T0, p_on.value as i64).expect("a close");
        let (qs, qtk) = q.take(SIDE_A, KAS / 2, &[P10], T0 + 1_000, q_on.value as i64).expect("a withdrawal");
        let bp = tb::bilateral_state(&lib, &p_on, &script("KpfBiState"), &lie, &ltk.said(), Payer { funds: &[coin(xk(&a), 2)], change_to: xk(&a), rate: MIN_FEE_RATE }).expect("P's");
        let copy2 = LibScript { op: op(88_888), ..script("KpfBiState") };
        let bq = tb::bilateral_state(&lib, &q_on, &copy2, &qs, &qtk.said(), Payer { funds: &[coin(xk(&a), 3)], change_to: xk(&a), rate: MIN_FEE_RATE }).expect("Q's");
        let sg = bundled(&bq, &bp).sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "the engine takes the bundle");
        assert_eq!(sg.tx.inputs[1].previous_outpoint, p_on.op, "P is spent at input 1, after Q's object");
        // The reader, each object by its own copy.
        let loaded = |on: &OLive<Bilateral>, id: Hash| Loaded { f: crate::files::ObjFile { op: on.op, amount: on.value, daa: Some(6_000), covenant_id: id, redeem: kpf_protocol::thin_artifacts::kit().object(&lib, &on.s.hash()) }, lib, obj: BilateralObj::Position(on.s.clone()), v: json!({}) };
        let made_p = made_of(&sg.tx, &loaded(&p_on, p_id), &[]).expect("P's spender is read");
        let made_q = made_of(&sg.tx, &loaded(&q_on, q_id), &[]).expect("Q's spender is read");
        let (st, said, on) = match &made_p[..] {
            [(1, BilateralObj::Statement { on, st, said })] => (*st, said.clone(), on.clone()),
            o => panic!("P's statement at output 1, not {o:?}"),
        };
        assert_eq!((st, said.clone()), (lie, ltk.said()), "the lie on P, read from P's own copy");
        assert!(matches!(&made_q[..], [(0, BilateralObj::Statement { st, .. })] if *st == qs), "Q's statement, read from Q's own copy");
        assert_eq!(spender_of(&sg.tx, &p_on.op).map(|s| s.0), Some("KpfBiState"));
        // Judged as the loop judges it, with one log of the market at 10 KAS.
        let dir = tmp("t35-2");
        let log = dir.join("feed.log");
        std::fs::write(&log, format!("{}\n", json!({"tick": T0, "t": 1_700_000_000_000u64, "p": 10}))).expect("a log");
        let w = Watch { a: Args::parse(&["executor".to_string()]).expect("args"), net: Network::Testnet10, dir: dir.clone(), me: vec![xk(&b)], delegate: true, jobs: vec!["keep", "watch"], bond_max: 100 * KAS, margin_bps: MARGIN_BPS_LEAST, feeds: vec![(Some(market.id()), log.display().to_string())], funder: xk(&f), keys: KeySet::new(), resumed: None, one_market: std::cell::Cell::new(true) };
        let tk = PosWithdraw::read(&said).expect("its words");
        let (pt, why) = judged(&w, &on, &st, &tk).expect("judged").expect("WRONG");
        assert_eq!(pt, 2, "{why}");
        // The dispute of that point, on the statement read, at the engine.
        let o = &sg.tx.outputs[1];
        let stmt = OLive { s: st, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 1 }, daa: (T0 + 10) as u64 };
        let (db, _) = tb::bilateral_point(&lib, &stmt, &script("KpfStmtDisputePoint"), xk(&f), pt, Payer { funds: &[coin(xk(&f), 4)], change_to: xk(&f), rate: MIN_FEE_RATE }).expect("a dispute");
        let ds = db.sign(&keys).expect("signed");
        assert!(kpf_protocol::verify::verify(&ds.tx, &ds.entries).is_ok(), "the dispute of the lie read is taken");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A node that answers the walk's four calls from a table.
    struct ChainNode {
        utxos: Value,
        dag: Value,
        chain: Value,
        blocks: HashMap<String, Value>,
    }
    impl crate::node::Transport for ChainNode {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            match method {
                "getUtxosByAddresses" => Ok(self.utxos.clone()),
                "getBlockDagInfo" => Ok(self.dag.clone()),
                "getVirtualChainFromBlock" => Ok(self.chain.clone()),
                "getBlock" => params.get("hash").and_then(Value::as_str).and_then(|h| self.blocks.get(h)).cloned().ok_or_else(|| format!("no block {params}")),
                m => Err(format!("no answer for {m}")),
            }
        }
    }

    fn push(b: &[u8]) -> Vec<u8> {
        let n = b.len();
        let mut v = if n <= 0x4b { vec![n as u8] } else if n <= 0xff { vec![0x4c, n as u8] } else { vec![0x4d, (n & 0xff) as u8, (n >> 8) as u8] };
        v.extend_from_slice(b);
        v
    }

    fn tx_of(ins: &[(TransactionOutpoint, Vec<u8>)]) -> Transaction {
        let inputs = ins.iter().map(|(o, s)| TransactionInput::new_with_compute_budget(*o, s.clone(), 0, 0)).collect();
        Transaction::new(kpf_protocol::tx::TX_VERSION, inputs, vec![TransactionOutput { value: 1_000, script_public_key: ScriptPublicKey::from_vec(0, vec![0x51]), covenant: None }], 0, SUBNETWORK_ID_NATIVE, 0, vec![])
    }

    /// Review T35-3. The cursor stood at the copy's outpoint S0. A lie lands, spending the watched object and the copy
    /// (S0), then 250 operations of the liar's, each moving the copy on. A round's walk reads 200 outpoints: it finds the
    /// latest 200 transactions and not the lie, keeps its cursor at the last reading with the one outpoint left, and
    /// says so. The next round goes on from there and finds the lie (which spends the watched object), and the cursor
    /// moves to the present; the round after reads nothing new. Before: the walk wrote its cursor at the present after
    /// 200 outpoints, and the lie was read by no round.
    #[test]
    fn t35_3_a_walk_cut_at_its_bound_goes_on_next_round() {
        let dir = tmp("t35-3");
        let lib = [0x5au8; 32];
        let code = push(tb::code_of("KpfBiDeposit").expect("a script"));
        let s0 = TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x11; 32]), index: 0 };
        let watched = TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x22; 32]), index: 0 };
        let mut txs = vec![tx_of(&[(s0, code.clone()), (watched, push(&[1, 2, 3]))])];
        for _ in 0..250 {
            let prev = TransactionOutpoint { transaction_id: txs.last().expect("a tx").id(), index: 0 };
            txs.push(tx_of(&[(prev, code.clone())]));
        }
        let top = TransactionOutpoint { transaction_id: txs.last().expect("a tx").id(), index: 0 };
        let ids: Vec<String> = txs.iter().map(|t| t.id().to_string()).collect();
        let bodies: Vec<Value> = txs
            .iter()
            .map(|t| {
                let mut v = kpf_protocol::tx::rpc_json(t);
                v["verboseData"] = json!({ "transactionId": t.id().to_string() });
                v
            })
            .collect();
        let mut blocks = HashMap::new();
        blocks.insert("c1".to_string(), json!({ "block": { "header": { "daaScore": 7_000 }, "verboseData": { "mergeSetBluesHashes": ["m1"], "mergeSetRedsHashes": [] } } }));
        blocks.insert("m1".to_string(), json!({ "block": { "transactions": bodies } }));
        let mut n = crate::node::Node::new(ChainNode {
            utxos: json!({ "entries": [{ "outpoint": { "transactionId": top.transaction_id.to_string(), "index": 0 }, "utxoEntry": { "amount": 1_000, "blockDaaScore": 7_000, "covenantId": to_hex(&lib) } }] }),
            dag: json!({ "network": "testnet-10", "virtualDaaScore": 7_100, "sink": "c2" }),
            chain: json!({ "acceptedTransactionIds": [{ "acceptingBlockHash": "c1", "acceptedTransactionIds": ids }], "addedChainBlockHashes": ["c1"] }),
            blocks,
        });
        write_json(&dir.join(CURSOR), &json!({ "format": "kpf-watch-cursor/1", "hash": "c0", "stood": [{ "txid": s0.transaction_id.to_string(), "index": 0 }] })).expect("a cursor");
        let spends = |got: &[ChainTx]| got.iter().any(|t| t.tx.inputs.iter().any(|i| i.previous_outpoint == watched));
        let cursor = || read_json(&dir.join(CURSOR).display().to_string()).expect("the cursor");
        let (first, left) = walk_on(Network::Testnet10, &dir, &mut n, &lib, WALK_MAX).expect("a walk");
        assert_eq!((first.len(), left), (200, 1), "cut at its bound");
        assert!(!spends(&first), "the lie is past the bound this round");
        assert_eq!((cursor()["hash"].as_str(), cursor()["left"].as_array().map(Vec::len)), (Some("c0"), Some(1)), "the cursor stays at the last reading, with what is left");
        let (second, left) = walk_on(Network::Testnet10, &dir, &mut n, &lib, WALK_MAX).expect("a walk");
        assert_eq!((second.len(), left), (51, 0), "the next round goes on from there");
        assert!(spends(&second), "and finds the lie");
        assert_eq!((cursor()["hash"].as_str(), cursor().get("left").is_none()), (Some("c2"), true), "the cursor at the present");
        let (third, left) = walk_on(Network::Testnet10, &dir, &mut n, &lib, WALK_MAX).expect("a walk");
        assert_eq!((third.len(), left), (0, 0), "nothing new");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
