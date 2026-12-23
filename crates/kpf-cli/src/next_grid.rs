//! `--next-grid FEED-LOG[,FEED-LOG...]`: a statement sent at the next reading of the members' price grid, its reads at
//! the node done before that reading (docs/LIVE-38.md, "What the run found" 3 and 5). A statement (`position close`,
//! `position liquidate`, `position withdraw`, `position mark`, and `position exit` of one's own close, a part or a
//! ticket executed) lands within its market's max delay of its time t0 (100 DAA, about ten seconds), and the tool
//! refuses one that would land late. Run by hand as a new grid reading appeared (`--t0 T --price X`, `--prices X,Y` or
//! `--feed-log FILE`), the tool took five to nine seconds, most of it opening the node's connection (four to eight
//! seconds on the machine of the runs) and reading outputs; twice it refused as late.
//!
//! Here, once for every statement command: the node's connection is opened, its network checked and its DAA score
//! listened to; the outputs the command reads that its flags name are read and kept (its object files', the funder's
//! coins, the copies of its script: `WsTransport::keep_reads`), each address's outputs subscribed so that a change
//! drops its read (which of several copies a transaction waiting at the node spends is asked at the moment: no
//! notification tells it); then the feeds' logs are read as they grow until each shows a NEW reading (later than
//! every reading it held when the wait began) of one time of the grid (a multiple of 100 DAA), the same time in every
//! log; then the command runs over the connection already open, of that time (`--t0`) and at those readings
//! (`--price`, or `--prices` one a leg), and the time from the reading's appearance to the node's acceptance is said.
//!
//! Several logs are one a market, in the order the position's legs first name their markets (as `--price` once a
//! market of a position of both margins); one log is every leg's, of a position of one market. A token position's
//! `--token-feed FILE` (T0: docs/DESIGN-TOKEN-LIVE.md, "As built, T0") is waited for beside them, a reading of the same
//! time, a price of 0 among its readings; the statement reads the token's price there.
//!
//! Of an option position, `--next-grid` takes no log (`option_cmds::next_grid`): the statement's time is chosen from the
//! node's DAA score, its price is the command's own (`--price`, or a day note's).

use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

use kpf_protocol::bilateral::BilateralObj;
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::either::EitherObj;
use kpf_protocol::error::from_hex;
use kpf_protocol::network::{p2pk_address, p2sh_address, Network};
use kpf_protocol::thin::GRID;
use serde_json::Value;

use crate::args::{fmt_kas, Args, FLAG_CHECK};
use crate::cmds::R;
use crate::files::{read_json, ObjFile};
use crate::node::Scope;

/// The commands `--next-grid` serves: those that make a statement (of `position exit`, its own close, a part and a
/// ticket executed).
pub(crate) const COMMANDS: [&str; 5] = ["position close", "position liquidate", "position withdraw", "position mark", "position exit"];

/// How long the next reading of the grid is waited for at the most: three grid steps and more, for a reading a venue
/// missed and the next.
pub(crate) const WAIT: Duration = Duration::from_secs(35);

/// How long the node is waited for where it has not passed the reading's time yet (a statement is taken from the DAA
/// score after its time).
const CATCH_UP: Duration = Duration::from_secs(5);

/// How often the logs are read while the reading is waited for.
const STEP: Duration = Duration::from_millis(20);

/// How many times a statement refused for an output a waiting transaction spends is built again at once, of the same
/// reading (decision 259 of docs/DESIGN-STAKE-CAP.md).
const AGAIN_SAME: usize = 2;

thread_local! {
    /// The reading the running statement is of, and when it appeared (`run`).
    static GIVEN: Cell<Option<(i64, Instant)>> = const { Cell::new(None) };
    /// Whether the node's acceptance of it was said.
    static SAID: Cell<bool> = const { Cell::new(false) };
}

/// Whether the running statement is of a reading `--next-grid` waited for: its prices are the feeds' own readings of its
/// time, as `--feed-log` with no `--price` gives them (`bilateral_cmds::price_checked` holds them to nothing more).
pub(crate) fn given() -> bool {
    GIVEN.with(|g| g.get()).is_some()
}

/// Said where the node accepted a transaction (`ocmds::finish_signed`): of a statement of `--next-grid`, the first time,
/// how long after its reading appeared.
pub(crate) fn accepted() {
    if let Some((t0, seen)) = GIVEN.with(|g| g.get()) {
        if !SAID.with(|s| s.replace(true)) {
            println!("--next-grid: the node accepted it {:.2} s after the reading of DAA {t0} appeared in the feed's log", seen.elapsed().as_secs_f64());
        }
    }
}

/// The time and the price of a line of a feed's log (`tools/feed --tick`: `{"tick": DAA, "t": ms, "p": price, ...}`),
/// where it says both and the price is above nothing.
pub(crate) fn reading_of(line: &str) -> Option<(i64, i64)> {
    reading_any(line).filter(|(_, p)| *p > 0)
}

/// The time and the price of a line of a feed's log, a price of 0 among them: a token's log says 0 where nothing sells
/// at its depth (`tools/feed/kob_token.py`; docs/DESIGN-TOKEN-LIVE.md 2.3, S4), and that is its market's word.
pub(crate) fn reading_any(line: &str) -> Option<(i64, i64)> {
    let v: Value = serde_json::from_str(line.trim()).ok()?;
    let tick = v.get("tick")?.as_i64()?;
    let p = match v.get("p")? {
        Value::String(s) => s.clone(),
        // (A small price a feed writes as Python's float does, `1e-05`: read as its eight decimals.)
        Value::Number(n) if n.to_string().contains(['e', 'E']) => format!("{:.8}", n.as_f64()?),
        n => n.to_string(),
    };
    let p = crate::args::kas(&p).ok().filter(|p| *p >= 0)?;
    Some((tick, p))
}

/// The length of the whole lines of `b` (up to its last line's end).
fn whole_lines(b: &[u8]) -> usize {
    b.iter().rposition(|c| *c == b'\n').map_or(0, |i| i + 1)
}

/// A feed's log read as it grows: the readings later than every one it held when it was opened, each with when it was
/// first seen.
pub(crate) struct Tail {
    pub(crate) path: String,
    /// The byte after the last whole line read.
    at: u64,
    /// The newest time the log held when it was opened.
    base: Option<i64>,
    /// The new readings by their time: the price and when it was seen.
    new: BTreeMap<i64, (i64, Instant)>,
    /// Whether a price of 0 is a reading (a token's log: `reading_any`).
    zero: bool,
}

impl Tail {
    /// The log at `path` as it stands: its newest time (of its last two hundred lines: a feed writes its times in order).
    pub(crate) fn open(path: &str) -> R<Tail> {
        Tail::opened(path, false)
    }

    /// A token's log (`--token-feed`), whose price of 0 is a reading.
    pub(crate) fn open_token(path: &str) -> R<Tail> {
        Tail::opened(path, true)
    }

    fn opened(path: &str, zero: bool) -> R<Tail> {
        let bytes = std::fs::read(path).map_err(|x| format!("--next-grid {path}: {x}"))?;
        let whole = whole_lines(&bytes);
        let read = if zero { reading_any } else { reading_of };
        let base = String::from_utf8_lossy(&bytes[..whole]).lines().rev().take(200).filter_map(read).map(|(t, _)| t).max();
        Ok(Tail { path: path.to_string(), at: whole as u64, base, new: BTreeMap::new(), zero })
    }

    /// Reads the whole lines the log gained since it was last read; a log written anew, shorter, is read from its start
    /// (a reading is new by its time all the same).
    pub(crate) fn poll(&mut self) -> R<()> {
        use std::io::{Read, Seek, SeekFrom};
        let mut f = std::fs::File::open(&self.path).map_err(|x| format!("--next-grid {}: {x}", self.path))?;
        let len = f.metadata().map_err(|x| format!("--next-grid {}: {x}", self.path))?.len();
        if len < self.at {
            self.at = 0;
        }
        if len == self.at {
            return Ok(());
        }
        f.seek(SeekFrom::Start(self.at)).map_err(|x| format!("--next-grid {}: {x}", self.path))?;
        let mut buf = vec![];
        f.take(len - self.at).read_to_end(&mut buf).map_err(|x| format!("--next-grid {}: {x}", self.path))?;
        let whole = whole_lines(&buf);
        self.at += whole as u64;
        let now = Instant::now();
        let read = if self.zero { reading_any } else { reading_of };
        for (tick, p) in String::from_utf8_lossy(&buf[..whole]).lines().filter_map(read) {
            if self.base.is_none_or(|b| tick > b) {
                self.new.entry(tick).or_insert((p, now));
            }
        }
        Ok(())
    }

    fn said(&self) -> String {
        match self.new.keys().next_back() {
            Some(t) => format!("{}: its newest new reading of DAA {t}", self.path),
            None => format!("{}: no new reading (its newest of DAA {})", self.path, self.base.map_or("none".to_string(), |b| b.to_string())),
        }
    }
}

/// A reading of the grid every log shows: its time, the prices (one a log, in their order) and when the last of them
/// was seen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Reading {
    pub(crate) t0: i64,
    pub(crate) prices: Vec<i64>,
    pub(crate) seen: Instant,
}

/// The newest time of the members' grid of which every log has a new reading.
pub(crate) fn aligned(tails: &[Tail]) -> Option<Reading> {
    let first = tails.first()?;
    first.new.keys().rev().filter(|t| t.rem_euclid(GRID) == 0).find_map(|t| {
        let got: Vec<(i64, Instant)> = tails.iter().map(|x| x.new.get(t).copied()).collect::<Option<_>>()?;
        Some(Reading { t0: *t, prices: got.iter().map(|g| g.0).collect(), seen: got.iter().map(|g| g.1).max()? })
    })
}

/// Waits for the next reading of the grid in `tails` (`aligned`), the logs read again after each `step` (which waits a
/// little: the node's notifications are taken in there), `bound` at the most.
pub(crate) fn wait_next(tails: &mut [Tail], bound: Duration, step: &mut dyn FnMut() -> R<()>) -> R<Reading> {
    let began = Instant::now();
    loop {
        for t in tails.iter_mut() {
            t.poll()?;
        }
        if let Some(r) = aligned(tails) {
            return Ok(r);
        }
        if began.elapsed() >= bound {
            return Err(format!(
                "REFUSED: no new reading of a time of the members' grid (a multiple of {GRID} DAA) came {} in {} s ({}). Is the feed running with --tick, its spacing dividing {GRID}? Nothing is sent",
                if tails.len() > 1 { "to every log at one time" } else { "to the log" },
                bound.as_secs(),
                tails.iter().map(Tail::said).collect::<Vec<_>>().join("; ")
            ));
        }
        step()?;
    }
}

/// The form of a position, as `--next-grid` gives it its prices and reads its script's copies ahead.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Form {
    /// Both margins in the position (183 bytes).
    Both,
    /// A side behind a reserve (249 bytes); whether both are.
    Behind { both: bool },
    /// Of token collateral (step T1); of the 249 form (step T2) where `behind`.
    Token { behind: bool },
}

/// The legs of the position of `path`: its form, its markets in the order its legs first name them, and each leg's
/// market among them.
struct Legs {
    form: Form,
    markets: Vec<[u8; 32]>,
    of_leg: Vec<usize>,
}

fn legs_of(path: &str, net: Network) -> R<Legs> {
    let v = read_json(path)?;
    let (form, legs) = if let Some(h) = v.get("token").and_then(Value::as_str) {
        match kpf_protocol::token::TokenObj::decode(&from_hex(h).map_err(|x| format!("{path}: {x}"))?).map_err(|x| format!("{path}: {x}"))? {
            kpf_protocol::token::TokenObj::Position(t) => (Form::Token { behind: t.on_249() }, t.x.legs.clone()),
            o => return Err(format!("--position is a {}, not a position", o.kind())),
        }
    } else {
        match crate::bilateral_cmds::load(path, &mut None, net)?.obj {
            BilateralObj::Position(x) => (Form::Both, x.legs),
            BilateralObj::Either(EitherObj::Position(p)) => (Form::Behind { both: p.mark_both() }, p.x.legs.clone()),
            o => return Err(format!("--position is an {}, not a position", o.kind())),
        }
    };
    let mut markets: Vec<[u8; 32]> = vec![];
    let mut of_leg = vec![];
    for l in &legs {
        let k = markets.iter().position(|m| *m == l.market).unwrap_or_else(|| {
            markets.push(l.market);
            markets.len() - 1
        });
        of_leg.push(k);
    }
    Ok(Legs { form, markets, of_leg })
}

/// The addresses whose outputs the command reads at the node that its flags name, each with what it is: its object files
/// (the position, a ticket, a reserve, a script's copy given as a file), the funder's coins where no `--funding` file
/// gives them, and where no `--script` is given the copies of the statement's script (and of `KpfResSettleBilateral`,
/// a mark's with both sides behind where no `--settle-script` is given).
fn reads_of(a: &Args, legs: &Legs, net: Network) -> R<Vec<(String, String)>> {
    let mut out: Vec<(String, String)> = vec![];
    let mut add = |at: String, what: String| {
        if !out.iter().any(|(x, _)| *x == at) {
            out.push((at, what));
        }
    };
    for flag in ["position", "ticket", "reserve", "script", "settle-script"] {
        for path in a.all(flag) {
            if let Some(f) = read_json(path).ok().and_then(|v| ObjFile::from_json(&v).ok()) {
                add(p2sh_address(&f.redeem, net), format!("--{flag}"));
            }
        }
    }
    if !a.has("funding") {
        if let Some(f) = a.get("funder") {
            if let Ok(k) = crate::keys::load(Path::new(f)) {
                add(p2pk_address(&k.public, net), "the funder's coins".into());
            }
        }
    }
    let mut names: Vec<&'static str> = vec![];
    if !a.has("script") {
        names.push(match legs.form {
            Form::Both => "KpfBiState",
            Form::Token { behind: false } => "KpfBiStateToken",
            Form::Token { behind: true } => "KpfBiStateTokenBehind",
            Form::Behind { .. } if legs.of_leg.len() >= 2 => "KpfBiStateLegsBehind",
            Form::Behind { .. } => "KpfBiStateBehind",
        });
    }
    let marks = ["position mark", "position withdraw"].contains(&a.command.as_str()) || (a.command == "position exit" && a.has("units"));
    if matches!(legs.form, Form::Behind { both: true }) && marks && !a.has("settle-script") {
        names.push("KpfResSettleBilateral");
    }
    // (Of a statement's source, the parts this command may run: docs/DESIGN-SPLIT.md.)
    for n in names.into_iter().flat_map(|n| parts_run(a, n)) {
        add(p2sh_address(tb::code_of(n).map_err(|x| x.to_string())?, net), format!("the copies of {n}"));
    }
    Ok(out)
}

/// The parts of the statement script `source` that the command `a` may run: a ticket's or a side's own, and of these the
/// close's, the withdrawal's, or, of a liquidation or what cuts a leg, each that may be.
fn parts_run(a: &Args, source: &'static str) -> Vec<&'static str> {
    let parts = kpf_protocol::split::parts_of(source);
    let cuts = ["cut", "leg", "market", "units"].iter().any(|f| a.has(f));
    let some: Vec<&'static str> = parts
        .iter()
        .copied()
        .filter(|p| p.contains("Ticket") == a.has("execute"))
        .filter(|p| match a.command.as_str() {
            "position close" | "position exit" if !cuts => p.contains("Close"),
            "position withdraw" | "position mark" if !cuts => p.contains("Withdraw") || p.contains("Mark"),
            _ => true,
        })
        .collect();
    if some.is_empty() { parts } else { some }
}

/// The command `a` with the reading `r`: of its time (`--t0`), at its prices: `--price` of a position of one market;
/// of several, `--price` once a market of a position of both margins (in the order its legs first name them) but for a
/// ticket executed, else `--prices` one a leg.
fn with_reading(a: &Args, legs: &Legs, r: &Reading) -> Args {
    let mut b = a.clone();
    b.unset("next-grid");
    b.set("t0", &r.t0.to_string());
    let at = |k: usize| format!("{}s", r.prices[k.min(r.prices.len() - 1)]);
    if legs.markets.len() <= 1 {
        b.set("price", &at(0));
    } else if legs.form == Form::Both && !a.has("execute") {
        for k in 0..legs.markets.len() {
            b.add("price", &at(k));
        }
    } else {
        b.set("prices", &legs.of_leg.iter().map(|k| at(*k)).collect::<Vec<_>>().join(","));
    }
    b
}

/// Why `--next-grid` is not of `a` (a flag of its own given beside it, a way out that is no statement), if it is not.
fn refused(a: &Args) -> Option<String> {
    let cmd = a.command.as_str();
    if !COMMANDS.contains(&cmd) {
        return Some(format!("unknown option --next-grid for `{cmd}` (it is of a statement: {})", COMMANDS.join(", ")));
    }
    for f in ["t0", "price", "prices", "feed-log"] {
        if a.has(f) {
            return Some(format!("REFUSED: --next-grid gives the statement its time and its prices (the next reading of the grid in its logs): not with --{f}. Nothing is sent"));
        }
    }
    if cmd == "position close" && a.has("both") {
        return Some("REFUSED: --next-grid is of a statement: a close by both is signed by both sides at a price they agree. Nothing is sent".into());
    }
    if cmd == "position exit" {
        if let Some(w) = ["stop", "take", "after", "anyone", "replace", "cancel", "ask-counterparty", "at"].iter().find(|w| a.has(w)) {
            return Some(format!("REFUSED: --next-grid is of a statement: of `position exit`, your own close (--now), a part (--units) or a ticket executed (--execute), not --{w}. Nothing is sent"));
        }
    }
    if !a.has("node") {
        return Some("REFUSED: --next-grid opens the node's connection and reads at it before the reading, and sends over it: give --node URL. Nothing is sent".into());
    }
    None
}

/// `--next-grid FEED-LOG[,FEED-LOG...]` of a statement command (`lib::run_one`): see the module.
pub(crate) fn run(a: &Args) -> R<()> {
    // (The help's test: the command's own flags are held, this one taken by every statement command.)
    if FLAG_CHECK.with(|c| c.get()) && COMMANDS.contains(&a.command.as_str()) {
        let mut b = a.clone();
        b.unset("next-grid");
        return crate::run_one(&b);
    }
    // (An option position's statement: its time chosen from the node's DAA score, no feed's log; docs/LIVE-44.md, its
    // seventh finding.)
    if crate::option_cmds::of_option_position(a) {
        return crate::option_cmds::next_grid(a);
    }
    if let Some(why) = refused(a) {
        return Err(why);
    }
    let net = crate::cmds::network(a)?;
    let logs: Vec<String> = a.need("next-grid")?.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    if logs.is_empty() {
        return Err("--next-grid FEED-LOG[,FEED-LOG...]: the log of a feed (`tools/feed --tick`), one a market".into());
    }
    let legs = legs_of(a.need("position")?, net)?;
    if legs.markets.len() > 1 && matches!(legs.form, Form::Token { .. }) {
        return Err("REFUSED: a token position of several markets is not closed at the command line in T1 (one --price). Nothing is sent".into());
    }
    if logs.len() != 1 && logs.len() != legs.markets.len() || logs.len() == 1 && legs.markets.len() > 1 {
        return Err(format!("REFUSED: --next-grid takes one log a market, in the order the position's legs first name their markets (one log for a position of one market): its legs are of {} market(s), and {} log(s) are given. Nothing is sent", legs.markets.len(), logs.len()));
    }
    // (T0, docs/DESIGN-TOKEN-LIVE.md, "As built, T0": a token position's `--token-feed` is waited for too, its reading of
    // the same time as the markets'; the statement reads it there.)
    let token_log = if matches!(legs.form, Form::Token { .. }) { a.get("token-feed").map(String::from) } else { None };
    // (Each log read now: one that is not there is said before anything is opened.)
    logs.iter().map(|l| Tail::open(l)).collect::<R<Vec<_>>>()?;
    if let Some(t) = &token_log {
        Tail::open_token(t)?;
    }
    let began = Instant::now();
    let mut node = crate::cmds::connect(a)?.ok_or("--node URL")?;
    println!("--next-grid: the node's connection open and its network checked in {:.2} s; it is kept for the command", began.elapsed().as_secs_f64());
    // (The present as the node notifies it: nothing asked of it while the command runs.)
    let listening = match node.t.subscribe(&[Scope::Daa]) {
        Ok(()) => true,
        Err(x) => {
            println!("--next-grid: the node does not notify its DAA score ({x}): the logs are read every {} ms, and the present is asked where the command needs it", STEP.as_millis());
            false
        }
    };
    let reads = reads_of(a, &legs, net)?;
    let addrs: Vec<String> = reads.iter().map(|(at, _)| at.clone()).collect();
    let read_at = Instant::now();
    let kept = !addrs.is_empty()
        && match node.t.keep_reads(&addrs, !a.has("fee-rate")) {
            Ok(n) => {
                println!("--next-grid: read ahead in {:.2} s: {n} output(s) of {} ({}){}; a change of an address's outputs notified before the command reads them drops its read", read_at.elapsed().as_secs_f64(), if addrs.len() == 1 { "1 address".to_string() } else { format!("{} addresses", addrs.len()) }, reads.iter().map(|(_, w)| w.as_str()).collect::<Vec<_>>().join(", "), if a.has("fee-rate") { "" } else { " and the node's fee estimate" });
                true
            }
            Err(x) => {
                println!("--next-grid: nothing read ahead ({x}): the command reads at the node after the reading");
                false
            }
        };
    let shown: Vec<String> = logs.iter().cloned().chain(token_log.iter().map(|t| format!("{t} (the token's)"))).collect();
    println!("--next-grid: waiting for the next reading of the grid (a multiple of {GRID} DAA) in {}, {} s at the most", shown.join(", "), WAIT.as_secs());
    let out = (|| -> R<()> {
        // (The next reading is one that appears once all is ready: one that came while the connection was opened is
        // passed over, its time of appearance not known.)
        let mut tails = logs.iter().map(|l| Tail::open(l)).collect::<R<Vec<_>>>()?;
        if let Some(t) = &token_log {
            tails.push(Tail::open_token(t)?);
        }
        let r = wait_next(&mut tails, WAIT, &mut || {
            let t = Instant::now();
            // (What the node notified is taken in: the connection stays answered, and a change of a read output is heard.)
            if listening {
                let failed = |x: String| format!("--next-grid: the node's connection failed while the reading was waited for: {x}. Nothing is sent");
                node.t.next_note(STEP).map_err(failed)?;
                while node.t.next_note(Duration::ZERO).map_err(failed)?.is_some() {}
            }
            std::thread::sleep(STEP.saturating_sub(t.elapsed()));
            Ok(())
        })?;
        let mut d = node.check_network()? as i64;
        println!(
            "--next-grid: the reading of DAA {} appeared ({}); the node is at DAA {d}, {} DAA after it",
            r.t0,
            r.prices.iter().zip(&shown).map(|(p, l)| format!("{} KAS in {l}", fmt_kas(*p as i128))).collect::<Vec<_>>().join(", "),
            d - r.t0
        );
        // (A statement is taken from the DAA score after its time: a node behind the feed's is waited for, a little.)
        if d <= r.t0 {
            if let Some(x) = node.wait_daa(CATCH_UP, &mut |x| x as i64 > r.t0)? {
                d = x as i64;
                println!("--next-grid: the node passed DAA {} ({d})", r.t0);
            }
        }
        let b = with_reading(a, &legs, &r);
        GIVEN.with(|g| g.set(Some((r.t0, r.seen))));
        SAID.with(|s| s.set(false));
        let before = crate::node::SENT.load(std::sync::atomic::Ordering::Relaxed);
        let mut out = crate::run_one(&b);
        // (Decision 259 of docs/DESIGN-STAKE-CAP.md, live run 59, finding 6: a second close of one key pair at one grid
        // time took the copy the first's waiting transaction spends, was refused, waited for that one in a block and
        // then for the next reading, and gave up after 35 s. Refused so and nothing sent, it is built again at once, of
        // the same reading, on what is free at the node now (the copy that one spends left to it), while its max delay
        // allows: the statement refuses one that would land late.)
        for k in 1..=AGAIN_SAME {
            match &out {
                Err(x) if !a.has("script") && crate::node::SENT.load(std::sync::atomic::Ordering::Relaxed) == before && x.contains("already spent by transaction") => {
                    println!("--next-grid: refused for an output a transaction waiting at the node spends ({}): built again at once, of the same reading (DAA {}), on what is free at the node now ({k} of {AGAIN_SAME})", crate::node::spender_named(x).map(|id| id[..16].to_string()).unwrap_or_else(|| "?".into()), r.t0);
                    out = crate::run_one(&b);
                }
                _ => break,
            }
        }
        GIVEN.with(|g| g.set(None));
        if !a.has("submit") {
            println!("--next-grid: the command ran in {:.2} s from the reading's appearance; nothing sent (no --submit)", r.seen.elapsed().as_secs_f64());
        }
        out
    })();
    if kept {
        node.t.let_go_reads(&addrs);
    }
    if listening {
        let _ = node.t.unsubscribe(&[Scope::Daa]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("kpf-next-grid-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn line(tick: i64, p: &str) -> String {
        format!("{{\"tick\": {tick}, \"t\": 1700000000000, \"p\": {p}, \"binance\": {p}}}\n")
    }

    fn append(path: &std::path::Path, text: &str) {
        let mut f = std::fs::OpenOptions::new().append(true).open(path).unwrap();
        f.write_all(text.as_bytes()).unwrap();
    }

    /// `step` of a test: 10 ms of this machine's clock.
    fn nap() -> R<()> {
        std::thread::sleep(Duration::from_millis(10));
        Ok(())
    }

    /// A line of the feed's log: its time and its price in sompi; a line of no time, or of no price above nothing, is
    /// none.
    #[test]
    fn a_line_of_the_log_is_its_time_and_price() {
        assert_eq!(reading_of(&line(31_100, "10.2")), Some((31_100, 1_020_000_000)));
        assert_eq!(reading_of("{\"tick\": 31100, \"t\": 1, \"p\": \"9.75\"}"), Some((31_100, 975_000_000)));
        assert_eq!(reading_of("{\"t\": 1, \"p\": 10}"), None, "no time of the chain");
        assert_eq!(reading_of("{\"tick\": 31100, \"p\": 0}"), None, "no price");
        assert_eq!(reading_of("not json"), None);
    }

    /// Lines appended while the wait goes on are read as they come: the readings the log held when the wait began are
    /// not new (a time of the grid among them too), a time off the grid is passed over, a line not yet whole waits for
    /// its end, and the first new reading of a time of the grid is the one.
    #[test]
    fn lines_appended_while_waiting_are_read() {
        let d = dir("one");
        let log = d.join("oracle.jsonl");
        std::fs::write(&log, format!("{}{}", line(30_900, "9.9"), line(31_000, "10"))).unwrap();
        let mut tails = vec![Tail::open(log.to_str().unwrap()).unwrap()];
        assert!(aligned(&tails).is_none(), "nothing new yet");
        let l2 = log.clone();
        let w = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            append(&l2, &line(31_050, "10.1"));
            std::thread::sleep(Duration::from_millis(100));
            // (A line written in two pieces: read once it is whole.)
            let whole = line(31_100, "10.2");
            let (a, b) = whole.split_at(12);
            append(&l2, a);
            std::thread::sleep(Duration::from_millis(100));
            append(&l2, b);
        });
        let began = Instant::now();
        let r = wait_next(&mut tails, Duration::from_secs(10), &mut nap).unwrap();
        w.join().unwrap();
        assert_eq!((r.t0, r.prices.clone()), (31_100, vec![1_020_000_000]));
        assert!(began.elapsed() >= Duration::from_millis(340), "not before the line was whole");
        assert!(r.seen.elapsed() < Duration::from_secs(1));
        assert_eq!(tails[0].new.keys().copied().collect::<Vec<_>>(), vec![31_050, 31_100]);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Several logs, one a market: a time is taken once every log shows a new reading of it, the newest such time;
    /// where one log missed a time (a venue that did not answer), the next time both show is the one.
    #[test]
    fn several_logs_align_on_one_time() {
        let d = dir("several");
        let (x, y) = (d.join("xag.jsonl"), d.join("btc.jsonl"));
        std::fs::write(&x, line(31_000, "10")).unwrap();
        std::fs::write(&y, line(31_000, "500")).unwrap();
        let mut tails = vec![Tail::open(x.to_str().unwrap()).unwrap(), Tail::open(y.to_str().unwrap()).unwrap()];
        let (x2, y2) = (x.clone(), y.clone());
        let w = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            append(&x2, &line(31_100, "10.2"));
            std::thread::sleep(Duration::from_millis(150));
            // (The second log missed 31,100.)
            append(&y2, &line(31_200, "505"));
            std::thread::sleep(Duration::from_millis(150));
            append(&x2, &line(31_200, "10.3"));
        });
        let began = Instant::now();
        let r = wait_next(&mut tails, Duration::from_secs(10), &mut nap).unwrap();
        w.join().unwrap();
        assert_eq!((r.t0, r.prices.clone()), (31_200, vec![1_030_000_000, 50_500_000_000]), "the time both show, each log's price in its order");
        assert!(began.elapsed() >= Duration::from_millis(390), "not before the first log showed 31,200");
        // Both at once: the newest time both show.
        let mut t2 = vec![Tail::open(x.to_str().unwrap()).unwrap(), Tail::open(y.to_str().unwrap()).unwrap()];
        append(&x, &format!("{}{}", line(31_300, "10.4"), line(31_400, "10.5")));
        append(&y, &format!("{}{}", line(31_300, "510"), line(31_400, "511")));
        let r = wait_next(&mut t2, Duration::from_secs(1), &mut nap).unwrap();
        assert_eq!((r.t0, r.prices), (31_400, vec![1_050_000_000, 51_100_000_000]));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A token's log (`--token-feed`, T0) waited for beside the market's: the reading of the same time, a price of 0 (its
    /// market's word that nothing sells at its depth) a reading of it; a small price Python writes as `1e-05` read as its
    /// decimals.
    #[test]
    fn a_tokens_log_is_waited_for_beside_the_markets() {
        let d = dir("token");
        let (m, t) = (d.join("market.jsonl"), d.join("token.jsonl"));
        std::fs::write(&m, line(31_000, "10")).unwrap();
        std::fs::write(&t, line(31_000, "0.5")).unwrap();
        let mut tails = vec![Tail::open(m.to_str().unwrap()).unwrap(), Tail::open_token(t.to_str().unwrap()).unwrap()];
        append(&m, &line(31_100, "10.2"));
        let (t2, m2) = (t.clone(), m.clone());
        let w = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            append(&t2, &line(31_100, "0"));
        });
        let r = wait_next(&mut tails, Duration::from_secs(10), &mut nap).unwrap();
        w.join().unwrap();
        assert_eq!((r.t0, r.prices), (31_100, vec![1_020_000_000, 0]), "the token's 0 is a reading");
        // A market's log takes no price of 0.
        let mut one = vec![Tail::open(m2.to_str().unwrap()).unwrap()];
        append(&m2, &line(31_200, "0"));
        assert!(wait_next(&mut one, Duration::from_millis(50), &mut nap).is_err());
        assert_eq!(reading_any("{\"tick\": 31200, \"t\": 1, \"p\": 1e-05}"), Some((31_200, 1_000)));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// No new reading of the grid within the bound: refused, said with each log's newest reading, nothing sent.
    #[test]
    fn no_new_reading_in_time_is_refused_plainly() {
        let d = dir("late");
        let (x, y) = (d.join("xag.jsonl"), d.join("btc.jsonl"));
        std::fs::write(&x, line(31_000, "10")).unwrap();
        std::fs::write(&y, "").unwrap();
        let mut tails = vec![Tail::open(x.to_str().unwrap()).unwrap(), Tail::open(y.to_str().unwrap()).unwrap()];
        append(&x, &line(31_100, "10.2"));
        append(&y, &line(31_150, "500"));
        let began = Instant::now();
        let err = wait_next(&mut tails, Duration::from_millis(300), &mut nap).unwrap_err();
        assert!(began.elapsed() >= Duration::from_millis(300));
        assert!(err.starts_with("REFUSED: no new reading of a time of the members' grid (a multiple of 100 DAA) came to every log at one time in 0 s"), "{err}");
        assert!(err.contains("xag.jsonl: its newest new reading of DAA 31100") && err.contains("btc.jsonl: its newest new reading of DAA 31150"), "{err}");
        assert!(err.contains("--tick") && err.ends_with("Nothing is sent"), "{err}");
        // A log with nothing new says its newest old reading.
        let mut one = vec![Tail::open(x.to_str().unwrap()).unwrap()];
        let err = wait_next(&mut one, Duration::from_millis(50), &mut nap).unwrap_err();
        assert!(err.contains("came to the log") && err.contains("xag.jsonl: no new reading (its newest of DAA 31100)"), "{err}");
        // A log that is not there: said at once.
        assert!(Tail::open(d.join("none.jsonl").to_str().unwrap()).is_err_and(|x| x.starts_with("--next-grid ")));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A log written anew, shorter (a feed begun again with an empty log): read from its start, a reading new by its
    /// time.
    #[test]
    fn a_log_written_anew_is_read_from_its_start() {
        let d = dir("anew");
        let log = d.join("oracle.jsonl");
        std::fs::write(&log, format!("{}{}{}", line(30_800, "9.8"), line(30_900, "9.9"), line(31_000, "10"))).unwrap();
        let mut tails = vec![Tail::open(log.to_str().unwrap()).unwrap()];
        std::fs::write(&log, line(31_100, "10.2")).unwrap();
        let r = wait_next(&mut tails, Duration::from_secs(1), &mut nap).unwrap();
        assert_eq!((r.t0, r.prices), (31_100, vec![1_020_000_000]));
        let _ = std::fs::remove_dir_all(&d);
    }
}
