//! Partly signed transactions of the live forms beyond the futures position of both margins (docs/GOAL-COVERAGE.md, H1
//! and H2): what a file of one holds, what its signer is told in plain words, and the terms the signer is held to before
//! it signs (`key sign`, `bilateral_cmds::cosign_cmd`; the loop's job deposit-token signs through the same).
//!
//! A file is the format of `position hand-over --partial` (`bilateral_cmds::BILATERAL_PARTIAL`). Its `states` are the
//! objects the transaction spends and writes, each as its family encodes it (`Seen`); a state is only a claim of the
//! writer's: every input and output is matched to it by the script it hashes to, and what matches none is refused. No key
//! and no secret is ever in it.
//!
//! Who could cheat whom, and what stops it (each held in `terms_held`):
//!
//! | The act | What the writer could hide | The signer says |
//! |---|---|---|
//! | a side handed over or taken | that the leaver is paid less than agreed | `--price`, the least paid to it net |
//! | the same, the leaver behind a reserve | that the newcomer brings little margin beside what the leaver owes | the side that stays: `--least-margin` |
//! | tokens deposited | another token, a program that can take tokens back, a high cap, a low haircut, a scale or an amount its market never sells, a committee of the writer's own | the other side: `--token`, `--cap`, `--haircut`, `--depth`, `--scale` |
//! | two positions merged by both | that it is a merge | `--agree-merge` |
//! | a position closed by both | that the signer is paid less than agreed, or that it is a close at the writer's price (review A24F-4) | `--price` |
//! | an act no line above names, one that spends no position among them (review A24F-3) | what it does | refused |
//! | any | a coin of the signer's among the inputs | `--spend`, the most it pays net |

use kpf_protocol::backed::TokenOf;
use kpf_protocol::bilateral::{Bilateral, BilateralObj};
use kpf_protocol::cross::{SIDE_A, SIDE_B};
use kpf_protocol::either::{EitherObj, BEHIND_LEAST};
use kpf_protocol::error::{from_hex, hex32, to_hex};
use kpf_protocol::kob::TokenState;
use kpf_protocol::network::{p2pk_address, Network};
use kpf_protocol::option_stmt::OptionObj;
use kpf_protocol::options::{Leg, OptionBilateral};
use kpf_protocol::oracle_build::{OBuilt, OPartial, OSigned};
use kpf_protocol::state::LONG;
use kpf_protocol::thin_build::{self as thb, hash_spk};
use kpf_protocol::token::{TokenLeg, TokenObj};
use kpf_protocol::tx::KeySet;
use serde_json::Value;

use crate::args::{fmt_kas, fmt_units, Args};
use crate::bilateral_cmds::{Made2, BILATERAL_PARTIAL};
use crate::cmds::{e, int_or, price, R};
use crate::files::write_json;
use crate::ocmds::{finish_signed, out_dir};
use crate::tcmds::N;

/// An object a file of a partly signed transaction gives the state of.
#[derive(Clone, Debug)]
pub(crate) enum Seen {
    Bil(BilateralObj),
    Opt(OptionObj),
    Tok(TokenObj),
    /// A holding of KOB's reference KCC-20 program, no other: a file of another program is not read.
    Held(TokenState),
}

const OPT: &[u8] = b"option:";
const TOK: &[u8] = b"token:";
const HELD: &[u8] = b"holding:";

impl Seen {
    /// Its bytes: a bilateral object's as they are (as the files written before), the others' behind a word.
    pub(crate) fn encode(&self) -> Vec<u8> {
        match self {
            Seen::Bil(o) => o.encode(),
            Seen::Opt(o) => [OPT, &o.encode()].concat(),
            Seen::Tok(o) => [TOK, &o.encode()].concat(),
            Seen::Held(t) => [HELD, &t.redeem()].concat(),
        }
    }

    pub(crate) fn decode(b: &[u8]) -> R<Seen> {
        Ok(if let Some(x) = b.strip_prefix(OPT) {
            Seen::Opt(OptionObj::decode(x).map_err(e)?)
        } else if let Some(x) = b.strip_prefix(TOK) {
            Seen::Tok(TokenObj::decode(x).map_err(e)?)
        } else if let Some(x) = b.strip_prefix(HELD) {
            Seen::Held(TokenState::decode_redeem(x).map_err(e)?)
        } else {
            Seen::Bil(BilateralObj::decode(b).map_err(e)?)
        })
    }

    pub(crate) fn spk(&self, lib: &[u8; 32]) -> kaspa_consensus_core::tx::ScriptPublicKey {
        match self {
            Seen::Bil(o) => hash_spk(lib, &o.hash()),
            Seen::Opt(o) => hash_spk(lib, &o.hash()),
            Seen::Tok(o) => hash_spk(lib, &o.hash()),
            Seen::Held(t) => t.spk(),
        }
    }

    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Seen::Bil(o) => o.kind(),
            Seen::Opt(o) => o.kind(),
            Seen::Tok(o) => o.kind(),
            Seen::Held(_) => "holding of tokens",
        }
    }

    /// What is printed of it beside its kind: a position's legs and margins in words, else its state.
    pub(crate) fn said(&self) -> String {
        match (self, self.face()) {
            (Seen::Bil(o), _) => format!("{o:?}"),
            (Seen::Held(t), _) => format!("{} units", t.amount),
            (_, Some(f)) => format!("A's margin {} KAS, B's {} KAS", fmt_kas(f.x.a_margin as i128), fmt_kas(f.x.b_margin as i128)),
            (Seen::Tok(TokenObj::Vault(v)), _) => format!("the owner of {} units, until the position ends", v.amount),
            (Seen::Opt(o), _) => format!("{o:?}"),
            (Seen::Tok(o), _) => format!("{o:?}"),
        }
    }

    fn face(&self) -> Option<Face> {
        match self {
            Seen::Bil(BilateralObj::Position(x)) => Some(Face { x: x.clone(), sids: [[0; 32]; 2], tl: None, option: None, futures_183: true }),
            Seen::Bil(BilateralObj::Either(EitherObj::Position(p))) => Some(Face { x: p.x.clone(), sids: [p.sid_a, p.sid_b], tl: None, option: None, futures_183: false }),
            Seen::Opt(OptionObj::Position(p)) => Some(Face { x: p.x.clone(), sids: [p.sid_a, p.sid_b], tl: None, option: Some(p.clone()), futures_183: false }),
            Seen::Tok(TokenObj::Position(t)) => Some(Face { x: t.x.clone(), sids: t.sids, tl: Some(t.tl), option: None, futures_183: false }),
            _ => None,
        }
    }
}

/// A position of any live form as its signers see it.
struct Face {
    x: Bilateral,
    sids: [[u8; 32]; 2],
    tl: Option<TokenLeg>,
    option: Option<OptionBilateral>,
    futures_183: bool,
}

impl Face {
    fn behind(&self, side: i64) -> bool {
        self.sids[(side - 1).clamp(0, 1) as usize] != [0; 32]
    }
    fn margin(&self, side: i64) -> i64 {
        self.x.margin_of(side)
    }
    fn backed(&self, side: i64) -> String {
        if self.behind(side) {
            format!("backed by the reserve {}", &to_hex(&self.sids[(side - 1) as usize])[..16])
        } else {
            format!("backed by {} KAS in the position", fmt_kas(self.margin(side) as i128))
        }
    }
    /// The legs as `side` has them.
    fn legs(&self, side: i64, you: bool) -> Vec<String> {
        let mut v: Vec<String> = match &self.option {
            Some(p) => p.legs.iter().map(|l| option_leg_words(l, side, you)).collect(),
            None => self.x.legs.iter().map(|l| format!("{} {} units entered at {} KAS (market {})", if (l.dir == LONG) == (side == SIDE_A) { "long" } else { "short" }, fmt_units(l.size as i128, l.scale as i128), fmt_kas(l.entry as i128), &to_hex(&l.market)[..16])).collect(),
        };
        if let Some(t) = &self.tl {
            v.push(token_leg_words(t, side, you));
        }
        v
    }
}

/// An option leg, or a futures leg beside one, as the side `side` of its position has it (`you`: that side reads it).
pub(crate) fn option_leg_words(l: &Leg, side: i64, you: bool) -> String {
    let units = fmt_units(l.size as i128, l.scale as i128);
    if !l.is_option() {
        return format!("{} {units} units of futures entered at {} KAS (market {})", if (l.dir == LONG) == (side == SIDE_A) { "long" } else { "short" }, fmt_kas(l.entry as i128), &to_hex(&l.market)[..16]);
    }
    let holds = l.holder() == side;
    let line = match l.line {
        1 => "exercised",
        2 => "entered again at its day",
        _ => "worthless",
    };
    format!(
        "{} {units} units of a {} at the strike {} KAS, its day DAA {} (market {}); its premium of {} KAS a unit was paid at its match and is not owed again; the holder's line is {line}, its entry {} KAS",
        match (holds, you) {
            (true, true) => "you HOLD",
            (false, true) => "you WROTE",
            (true, false) => "it HOLDS",
            (false, false) => "it WROTE",
        },
        if l.is_call() { "call" } else { "put" },
        fmt_kas(l.strike() as i128),
        l.day,
        &to_hex(&l.market)[..16],
        fmt_kas(l.premium as i128),
        fmt_kas(l.entry as i128)
    )
}

/// A token leg as the side `side` of its position has it (`you`: that side reads it).
pub(crate) fn token_leg_words(t: &TokenLeg, side: i64, you: bool) -> String {
    format!(
        "{} {} tokens (market {}) as margin, held by the vault {}: they count at their price, {} KAS at the most{}, less {} basis points, {} KAS in all at the cap",
        if t.side != side { "the other side owns" } else if you { "you own" } else { "it owns" },
        t.amount,
        &to_hex(&t.market)[..16],
        &to_hex(&t.vault)[..16],
        fmt_kas(t.cap as i128),
        if t.scale == 1 { String::new() } else { format!(" a {} units", t.scale) },
        t.h,
        fmt_kas(t.tk_cap() as i128)
    )
}

/// `--partial FILE`: the transaction `mk` builds, signed by the keys at hand and written for the others to sign. False
/// where the flag is not given: the caller signs and sends it whole. `last`: what the next signer adds to `key sign`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn written(a: &Args, title: &str, mk: &dyn Fn(thb::Swap) -> R<OBuilt>, keys: &KeySet, net: Network, lib: &[u8; 32], states: &[Seen], last: &str) -> R<bool> {
    let Some(path) = a.get("partial") else { return Ok(false) };
    if a.has("submit") {
        return Err("--partial writes a transaction for another key to sign last: it is not submitted here (drop --submit)".into());
    }
    let part = apart(title, mk, keys, net)?;
    write_json(std::path::Path::new(path), &file(title, net, lib, &part, states)?)?;
    println!("written: {path}. It holds no key: signatures over this one transaction alone");
    println!("whoever signs last lands it: `kpf key sign --tx {path} --lib GENESIS-tx.json --key KEY {last} --node URL --submit`; with a signature still missing after it, `--out NEXT-FILE` in place of --submit. To take your signature back, spend a coin of yours it spends before it lands");
    Ok(true)
}

/// The transaction `mk` builds signed by `keys` alone, what it waits for said.
pub(crate) fn apart(title: &str, mk: &dyn Fn(thb::Swap) -> R<OBuilt>, keys: &KeySet, net: Network) -> R<OPartial> {
    let (part, size) = thb::sign_apart(&|f| mk(f).map_err(kpf_protocol::Error::Invalid), keys).map_err(e)?;
    if part.open.iter().any(|(_, k)| part.open_sigs.iter().any(|(_, _, s)| s == k)) {
        println!("NOTE: the coins that fund it wait for a signature too: with --partial, --funder says whose coins they are, and --key FILE signs");
    }
    println!("== {title} (partly signed)");
    println!("txid {}  bytes {size} when whole", part.tx.id());
    for (i, k) in part.open.iter().map(|(i, k)| (*i, *k)).chain(part.open_sigs.iter().map(|(i, _, k)| (*i, *k))) {
        println!("  in {i}: waits for the signature of {}", p2pk_address(&k, net));
    }
    Ok(part)
}

/// The file of a partly signed transaction.
pub(crate) fn file(title: &str, net: Network, lib: &[u8; 32], part: &OPartial, states: &[Seen]) -> R<Value> {
    Ok(serde_json::json!({
        "format": BILATERAL_PARTIAL,
        "title": title,
        "network": net.name(),
        "library": to_hex(lib),
        "partial": serde_json::to_value(part).map_err(e)?,
        "states": states.iter().map(|o| to_hex(&o.encode())).collect::<Vec<_>>(),
    }))
}

/// The states a file gives.
pub(crate) fn states_of(v: &Value, path: &str) -> R<Vec<Seen>> {
    v["states"].as_array().map(|l| l.iter().map(|x| from_hex(x.as_str().unwrap_or("")).map_err(e).and_then(|b| Seen::decode(&b)).map_err(|x| format!("{path}: {x}"))).collect()).unwrap_or(Ok(vec![]))
}

/// The files of what a transaction made, whatever the family of each.
pub(crate) fn sent(a: &Args, title: &str, sg: &OSigned, net: Network, node: &mut N, lib: &[u8; 32], scripts: &[Made2], objs: &[(usize, Seen)]) -> R<()> {
    let files = || -> R<Vec<(String, Value)>> {
        let bil: Vec<Made2> = objs.iter().filter_map(|(i, o)| if let Seen::Bil(o) = o { Some(Made2::Obj(*i, o.clone(), None)) } else { None }).collect();
        let opt: Vec<crate::option_cmds::OMade> = objs.iter().filter_map(|(i, o)| if let Seen::Opt(o) = o { Some(crate::option_cmds::OMade::Obj(*i, o.clone())) } else { None }).collect();
        let tok: Vec<crate::token_cmds::Made> = objs
            .iter()
            .filter_map(|(i, o)| match o {
                Seen::Tok(o) => Some(crate::token_cmds::Made::Obj(*i, o.clone())),
                Seen::Held(t) => Some(crate::token_cmds::Made::Tokens(*i, t.clone())),
                _ => None,
            })
            .collect();
        let mut v = crate::bilateral_cmds::bilateral_files(&sg.tx, scripts, lib, net)?;
        v.extend(crate::bilateral_cmds::bilateral_files(&sg.tx, &bil, lib, net)?);
        v.extend(crate::option_cmds::made_files(&sg.tx, &opt, lib, net)?);
        v.extend(crate::token_cmds::made_files(&sg.tx, &tok, lib, net)?);
        Ok(v)
    };
    if !kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok() {
        return finish_signed(a, title, sg, net, node, false).map(|_| ());
    }
    let submit = a.has("submit");
    if submit && !a.has("no-save") {
        crate::sending::plan(&sg.tx, &out_dir(a, false), files()?);
    }
    let r = finish_signed(a, title, sg, net, node, submit);
    if !a.has("no-save") {
        crate::files::write_named(&out_dir(a, !(submit && r.is_ok())), files()?)?;
    }
    r.map(|_| ())
}

/// What `key sign` read of a transaction: the objects it spends and writes, by place, and the scripts whose copies it
/// runs.
pub(crate) struct Read<'a> {
    pub(crate) lib: [u8; 32],
    pub(crate) part: &'a OPartial,
    pub(crate) spent: Vec<(usize, Seen)>,
    pub(crate) written: Vec<(usize, Seen)>,
    pub(crate) scripts: Vec<(usize, &'static str)>,
}

impl Read<'_> {
    fn paid(&self, k: &[u8; 32]) -> i128 {
        let at = |spk: &kaspa_consensus_core::tx::ScriptPublicKey| kpf_protocol::tx::p2pk_key(spk) == Some(*k);
        let to: i128 = self.part.tx.outputs.iter().filter(|o| at(&o.script_public_key)).map(|o| o.value as i128).sum();
        let of: i128 = self.part.entries.iter().filter(|x| at(&x.script_public_key)).map(|x| x.amount as i128).sum();
        to - of
    }
    fn faces(v: &[(usize, Seen)]) -> Vec<(usize, Face)> {
        v.iter().filter_map(|(i, o)| o.face().map(|f| (*i, f))).collect()
    }
}

/// The side whose key changed between two states of a position.
fn left(x: &Face, y: &Face) -> Option<i64> {
    match (x.x.a_key != y.x.a_key, x.x.b_key != y.x.b_key) {
        (true, false) => Some(SIDE_A),
        (false, true) => Some(SIDE_B),
        _ => None,
    }
}

const NOTHING: &str = "Nothing was signed";

fn say(side: i64) -> &'static str {
    if side == SIDE_A {
        "A"
    } else {
        "B"
    }
}

/// What the transaction does to whoever signs it here, said in plain words, and held to the terms given: `Err` where a
/// term is missing or not met, and nothing is signed.
pub(crate) fn terms_held(a: &Args, r: &Read, keys: &KeySet, net: Network, node: &mut N) -> R<()> {
    let (spent, written) = (Read::faces(&r.spent), Read::faces(&r.written));
    // (Nobody but whoever funds it pays: a coin of the signer's among the inputs is said, and signed for by --spend.)
    let mut mine: Vec<[u8; 32]> = r.part.open.iter().map(|(_, k)| *k).chain(r.part.open_sigs.iter().map(|(_, _, k)| *k)).filter(|k| keys.has(k)).collect();
    mine.sort();
    mine.dedup();
    let most = if a.has("spend") { price(a, "spend")? as i128 } else { 0 };
    for k in &mine {
        let n = r.paid(k);
        println!("your key {}: {} KAS net {}", p2pk_address(k, net), fmt_kas(n.abs()), if n < 0 { "OUT of your coins" } else { "to you" });
        if -n > most {
            return Err(format!("REFUSED: it takes {} KAS out of your own coins ({}){}. {NOTHING}", fmt_kas(-n), p2pk_address(k, net), if a.has("spend") { format!(", above --spend {} KAS", fmt_kas(most)) } else { ": where you mean to pay that, say the most with --spend KAS".into() }));
        }
    }
    // (Whoever pays here, or takes a side, does so on another's object: its registry is read.)
    if mine.iter().any(|k| r.paid(k) < 0) || written.iter().any(|(_, y)| [y.x.a_key, y.x.b_key].iter().any(|k| keys.has(k) && !spent.iter().any(|(_, x)| x.x.a_key == *k || x.x.b_key == *k))) {
        for (i, _) in &spent {
            registry_checked(a, &r.lib, r.part.entries[*i].covenant_id.ok_or("a position under no id")?)?;
        }
    }
    let signs_inside = |names: &[&str]| -> R<()> {
        // (The key signs inside one copy of the act's own script and nowhere else: the same signature over a second
        // script would do a second thing in the same transaction.)
        let mut at: Vec<usize> = r.part.open_sigs.iter().filter(|(_, _, k)| keys.has(k)).map(|(i, _, _)| *i).collect();
        at.dedup();
        for i in at {
            let n = r.scripts.iter().find(|(j, _)| *j == i).map(|(_, n)| *n).unwrap_or("?");
            if !names.contains(&kpf_protocol::split::whole_of(n)) {
                return Err(format!("REFUSED: your key would sign inside {n} (input {i}), which is no part of this act. {NOTHING}"));
            }
        }
        let copies = r.scripts.iter().filter(|(_, n)| names.contains(&kpf_protocol::split::whole_of(n))).count();
        if copies != 1 {
            return Err(format!("REFUSED: it runs {copies} copies of the act's script, and an act of this kind runs one. {NOTHING}"));
        }
        // (What else it spends of the registry is written again as it was: a reserve shown.)
        for (i, o) in r.spent.iter().filter(|(_, o)| o.face().is_none()) {
            match o {
                Seen::Bil(BilateralObj::Either(EitherObj::Reserve { .. })) => {
                    let had = r.part.entries[*i].amount;
                    if !r.written.iter().any(|(j, w)| w.encode() == o.encode() && r.part.tx.outputs[*j].value >= had) {
                        return Err(format!("REFUSED: the reserve it spends at input {i} is not written again as it was. {NOTHING}"));
                    }
                    println!("the reserve it shows (input {i}) goes on as it was, with every coin");
                }
                Seen::Bil(BilateralObj::Offer(_)) if names.iter().any(|n| n.starts_with("KpfOfferTake")) => {}
                Seen::Held(_) if names.iter().any(|n| n.starts_with("KpfBiDepositToken")) => {}
                o => return Err(format!("REFUSED: it spends an {} beside the position (input {i}), which is no part of this act. {NOTHING}", o.kind())),
            }
        }
        Ok(())
    };
    if spent.is_empty() {
        return Err(format!("REFUSED: it spends no position: an offer of your side, an order, a ticket or a cancel is written and signed by your own key with your own tool, never on another's word. {NOTHING}"));
    }
    match (&spent[..], &written[..]) {
        // ---- one position to another: a side sold, tokens deposited, or an act of the same two.
        ([(i, x)], [(j, y)]) => {
            if let Some(s) = left(x, y) {
                return side_sold(a, r, keys, net, node, (*i, x), (*j, y), s, &signs_inside);
            }
            if x.tl.is_none() && y.tl.is_some() {
                signs_inside(&["KpfBiDepositToken", "KpfBiDepositTokenBehind"])?;
                return deposit_held(a, r, keys, net, x, y);
            }
            if !(x.futures_183 && y.futures_183) {
                return Err(format!("REFUSED: it changes the {} at input {i} without a side sold, tokens deposited or a merge: `key sign` signs no such act. {NOTHING}", r.spent[0].1.kind()));
            }
            signs_inside(&["KpfBiNet", "KpfBiNetHoldingFee"])?;
            println!("YOU AGREE TO A NET: two legs of one market of the position at input {i} are set off at their entries, and no key is paid");
        }
        // ---- two positions made one.
        ([(_, x1), (_, x2)], [(_, y)]) => {
            for (n, x) in [(1, x1), (2, x2)] {
                for s in [SIDE_A, SIDE_B].into_iter().filter(|s| x.x.key_of(*s).is_some_and(|k| keys.has(&k))) {
                    println!("position {n}, your side {} ({}), against {}:", say(s), x.backed(s), x.backed(3 - s));
                    x.legs(s, true).iter().for_each(|l| println!("  {l}"));
                }
            }
            for s in [SIDE_A, SIDE_B].into_iter().filter(|s| y.x.key_of(*s).is_some_and(|k| keys.has(&k))) {
                println!("YOU AGREE TO A MERGE: the two become one position of {} leg(s). Its side {} is yours, {}; the other side is {}. One margin stands for every leg of it: a loss on one leg is paid from the margin you had beside the other, and a liquidation is of the side as a whole. You withdraw to {} KAS or your line, the greater", y.x.legs.len(), say(s), y.backed(s), y.backed(3 - s), fmt_kas(y.x.counter_margin_of(s) as i128));
                for l in crate::bilateral_cmds::fee_lines(&y.x, None) {
                    println!("  {l}");
                }
            }
            if x1.futures_183 && x2.futures_183 {
                signs_inside(&["KpfBiMerge", "KpfBiMergeHoldingFee"])?;
            } else {
                signs_inside(&["KpfBiMergeBehind", "KpfBiMergeHoldingFeeBehind"])?;
                if !a.has("agree-merge") {
                    return Err(format!("REFUSED: it makes your two positions one, for good: say so with --agree-merge. {NOTHING}"));
                }
            }
        }
        // ---- a position ended by both.
        ([(i, x)], []) => {
            for s in [SIDE_A, SIDE_B] {
                let Some(k) = x.x.key_of(s).filter(|k| keys.has(k)) else { continue };
                println!("YOU AGREE TO END THE POSITION at input {i} (it holds {} KAS). Your side {} had:", fmt_kas(r.part.entries[*i].amount as i128), say(s));
                x.legs(s, true).iter().for_each(|l| println!("  {l}"));
                if x.tl.is_some() {
                    return Err(format!("REFUSED: a close by both of a token position leaves its tokens with the vault for good. {NOTHING}"));
                }
                signs_inside(&["KpfBiCloseBoth", "KpfBiCloseBothBehind"])?;
                // (A side behind a reserve is paid into it, by the note the close writes.)
                let mut got = r.paid(&k);
                for (j, o) in &r.written {
                    if let Seen::Bil(BilateralObj::Either(EitherObj::Note { n, .. })) = o {
                        if x.behind(s) && n.sid == x.sids[(s - 1) as usize] {
                            println!("your reserve is brought {} KAS by the note at output {j}, less 0.2 KAS for whoever applies it, and it is asked {} KAS", fmt_kas(r.part.tx.outputs[*j].value as i128), fmt_kas(n.asked as i128));
                            got += r.part.tx.outputs[*j].value as i128 - n.asked as i128;
                        }
                    }
                }
                paid_held(a, got, &k, net, "end your side here")?;
            }
            return Ok(());
        }
        _ => return Err(format!("REFUSED: it spends {} positions and writes {}: `key sign` signs no such act. {NOTHING}", spent.len(), written.len())),
    }
    if a.has("price") {
        return Err(format!("--price is the price agreed for a side you leave, and no side of a key given is handed on here. {NOTHING}"));
    }
    Ok(())
}

/// The least the signer is paid net, `--price`.
fn paid_held(a: &Args, got: i128, k: &[u8; 32], net: Network, what: &str) -> R<()> {
    if !a.has("price") {
        return Err(format!("REFUSED: you {what} ({}): say the price agreed (--price KAS; 0 for nothing), and the transaction is held to it. {NOTHING}", p2pk_address(k, net)));
    }
    let want = price(a, "price")?;
    if got < want as i128 {
        return Err(format!("REFUSED: you {what} ({}) and are paid {} KAS net, less than the price agreed (--price {} KAS). {NOTHING}", p2pk_address(k, net), fmt_kas(got), fmt_kas(want as i128)));
    }
    println!("you {what} ({}) and are paid {} KAS net: the price agreed is {} KAS", p2pk_address(k, net), fmt_kas(got), fmt_kas(want as i128));
    Ok(())
}

/// A side handed over or taken, to whoever of its three signs here.
#[allow(clippy::too_many_arguments)]
fn side_sold(a: &Args, r: &Read, keys: &KeySet, net: Network, node: &mut N, (i, x): (usize, &Face), (_, y): (usize, &Face), s: i64, signs_inside: &dyn Fn(&[&str]) -> R<()>) -> R<()> {
    let key = |f: &Face, s: i64| f.x.key_of(s).expect("a side");
    let (leaver, newcomer, stayer) = (key(x, s), key(y, s), key(x, 3 - s));
    println!("side {} of the position at input {i} goes from {} to {}; {} stays. That side:", say(s), p2pk_address(&leaver, net), p2pk_address(&newcomer, net), p2pk_address(&stayer, net));
    x.legs(s, false).iter().for_each(|l| println!("  {l}"));
    println!("  before {}, after {}; the side that stays {}", x.backed(s), y.backed(s), x.backed(3 - s));
    if x.futures_183 && y.futures_183 {
        signs_inside(&["KpfBiHandOver", "KpfOfferTakeBilateral"])?;
    }
    if !(x.futures_183 && y.futures_183) {
        signs_inside(&["KpfBiHandOver", "KpfBiHandOverBehind", "KpfOfferTakeBilateral", "KpfOfferTakeBehind"])?;
    }
    if keys.has(&leaver) {
        let mut got = r.paid(&leaver);
        // (A leaver behind is paid into its reserve, by a note of its side that also carries the side's own least.)
        for (j, o) in &r.written {
            if let Seen::Bil(BilateralObj::Either(EitherObj::Note { n, .. })) = o {
                if x.behind(s) && n.sid == x.sids[(s - 1) as usize] && n.side == s {
                    let v = r.part.tx.outputs[*j].value as i128 - BEHIND_LEAST as i128;
                    println!("you are paid into your reserve by the note at output {j}: {} KAS beside the {} KAS your side kept in the position", fmt_kas(v), fmt_kas(BEHIND_LEAST as i128));
                    got += v;
                }
            }
        }
        if let Some(t) = x.tl.filter(|t| t.side == s) {
            println!("your {} tokens stay in the position and go with the side: they are the newcomer's from then", t.amount);
        }
        return paid_held(a, got, &leaver, net, "leave a side here");
    }
    if a.has("price") {
        return Err(format!("--price is the price agreed for a side you leave, and no side of a key given is handed on here. {NOTHING}"));
    }
    if keys.has(&stayer) {
        println!("YOU STAY, and what backs the side against you changes: {} before, {} after. What that side has lost since its legs were entered is not settled by this, and from here only what backs it now answers for it", x.backed(s), y.backed(s));
        let had = y.margin(s);
        if !a.has("least-margin") {
            return Err(format!("REFUSED: say the least margin the newcomer must bring (--least-margin KAS): it brings {} KAS. Count what the leaving side owes at the market first; without your signature the leaver closes instead, and pays you what it owes. {NOTHING}", fmt_kas(had as i128)));
        }
        let want = price(a, "least-margin")?;
        if y.behind(s) || had < want {
            return Err(format!("REFUSED: the newcomer brings {} KAS, less than --least-margin {} KAS. {NOTHING}", fmt_kas(had as i128), fmt_kas(want as i128)));
        }
        println!("the newcomer brings {} KAS: --least-margin is {} KAS", fmt_kas(had as i128), fmt_kas(want as i128));
    }
    if keys.has(&newcomer) {
        // (Whoever wrote the file, whichever command: what a buyer is asked by its own tool is asked here: review A24I-2.)
        let seen = r.spent.iter().find(|(j, _)| *j == i).map(|(_, o)| o.clone()).ok_or("a position spent")?;
        let en = &r.part.entries[i];
        let f = crate::files::ObjFile { op: r.part.tx.inputs[i].previous_outpoint, amount: en.amount, daa: Some(en.block_daa_score), covenant_id: en.covenant_id.unwrap_or_default(), redeem: vec![] };
        let b = crate::side_cmds::Bought { side: s, after: y.margin(s), word: "mark" };
        crate::side_cmds::side_bought(a, &seen, (&r.lib, &f), &b, node, net)?;
        println!("YOU TAKE THE SIDE: every loss of it from its entries on is yours, and every gain. You watch it from the moment it lands");
    }
    Ok(())
}

/// Tokens deposited: the other side's terms (docs/DESIGN-TOKEN-LIVE.md S1, S2, S5: what the script does not hold).
fn deposit_held(a: &Args, r: &Read, keys: &KeySet, net: Network, x: &Face, y: &Face) -> R<()> {
    let tl = y.tl.expect("a token leg");
    let other = x.x.key_of(3 - tl.side).ok_or("a side")?;
    println!("TOKENS ENTER THE POSITION as side {}'s margin ({}):", say(tl.side), p2pk_address(&x.x.key_of(tl.side).ok_or("a side")?, net));
    println!("  {}", token_leg_words(&tl, 3 - tl.side, true));
    println!("  they count in that side's standing alone. Where it owes you more than its coins at the end, you are paid the rest in these tokens at their price then less the haircut, to your own key; a price above the cap counts as the cap, and a fall of the token is yours to bear beyond the haircut");
    println!("  the position's legs stay, and your {} too", x.backed(3 - tl.side).replace("backed by ", ""));
    // (The token, from the holding it spends: of the reference program, the token side's own.)
    let mut id = None;
    for (i, o) in &r.spent {
        if let Seen::Held(t) = o {
            let of = r.part.entries[*i].covenant_id.map(|h| h.as_bytes()).ok_or("a holding under no token's id")?;
            if keys.has(&t.owner) || Some(t.owner) != x.x.key_of(tl.side) {
                return Err(format!("REFUSED: the tokens at input {i} are not side {}'s own. {NOTHING}", say(tl.side)));
            }
            id = Some((of, t.ext.as_bytes()));
        }
    }
    let Some((id, ext)) = id else { return Err(format!("REFUSED: it spends no holding of KOB's reference token program (which has no power to freeze, seize or blacklist): tokens of another program are not taken as a margin against you. {NOTHING}")) };
    let committee = x.x.legs.first().map(|l| l.committee).ok_or("the position has no leg")?;
    let honest = kpf_protocol::token::token_leg(&TokenOf::reference(id, ext), committee, tl.side, tl.amount, tl.scale, tl.cap, tl.h, tl.vault);
    if tl.committee != committee {
        return Err(format!("REFUSED: the token leg names another committee ({}) than the position's first leg ({}): that committee would sign its price against you. {NOTHING}", &to_hex(&tl.committee)[..16], &to_hex(&committee)[..16]));
    }
    if honest != tl {
        return Err(format!("REFUSED: the token leg is priced as another token or program than the one deposited. {NOTHING}"));
    }
    if !keys.has(&other) {
        return Err(format!("REFUSED: the token's own side signs first, as it writes the file (`position deposit-token --partial`), and the other side last. {NOTHING}"));
    }
    let worth = kpf_protocol::bilateral::worth(tl.amount, tl.cap, tl.scale);
    println!("  the token's id {}; {} units worth {} KAS at the cap", to_hex(&id), tl.amount, fmt_kas(worth as i128));
    for f in ["token", "cap", "haircut", "depth"] {
        if !a.has(f) {
            return Err(format!("REFUSED: a token as a margin against you is held to your own terms: --token ID (the token), --cap KAS (the most a unit counts), --haircut BP (the least taken off), --depth KAS (the most its market would pay you for them); --scale N where its price is of N units. --{f} is not given. {NOTHING}"));
        }
    }
    let t = Accepted { token: hex32(a.need("token")?).map_err(e)?, cap: price(a, "cap")?, haircut: int_or(a, "haircut", 0)?, depth: price(a, "depth")?, scale: int_or(a, "scale", 1)? };
    if let Some(why) = t.refusal(&id, &tl) {
        return Err(format!("REFUSED: {why}. {NOTHING}"));
    }
    println!("within your terms: the token named, its cap {} KAS (at the most {}), its haircut {} basis points (at the least {}), {} KAS at the cap (at the most {})", fmt_kas(tl.cap as i128), fmt_kas(t.cap as i128), tl.h, t.haircut, fmt_kas(worth as i128), fmt_kas(t.depth as i128));
    Ok(())
}

/// What a side takes as the other side's token margin: `key sign`'s flags, or one `--accept-token` of the loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Accepted {
    pub(crate) token: [u8; 32],
    pub(crate) cap: i64,
    pub(crate) haircut: i64,
    pub(crate) depth: i64,
    pub(crate) scale: i64,
}

impl Accepted {
    /// `--accept-token TOKEN=CAP:HAIRCUT:DEPTH[:SCALE]`: the token's id, the most a unit counts in KAS, the least basis
    /// points taken off, the most KAS the units are worth at the cap (what the token's market sells), and the units its
    /// price is of (1).
    pub(crate) fn parse(s: &str) -> R<Accepted> {
        let bad = || format!("--accept-token {s}: give TOKEN=CAP:HAIRCUT:DEPTH[:SCALE], the token's id (64 hex), the most a unit counts (KAS), the least haircut (basis points), the most the units are worth at the cap (KAS: what its market sells), and the units its price is of (1)");
        let (id, rest) = s.split_once('=').ok_or_else(bad)?;
        let p: Vec<&str> = rest.split(':').collect();
        if !(3..=4).contains(&p.len()) {
            return Err(bad());
        }
        let kas = |v: &str| crate::args::kas(v.trim()).map_err(|_| bad());
        let int = |v: &str| v.trim().parse::<i64>().map_err(|_| bad());
        let t = Accepted { token: hex32(id.trim()).map_err(|_| bad())?, cap: kas(p[0])?, haircut: int(p[1])?, depth: kas(p[2])?, scale: p.get(3).map(|v| int(v)).transpose()?.unwrap_or(1) };
        if t.cap <= 0 || t.depth <= 0 || t.scale <= 0 || !(0..10_000).contains(&t.haircut) {
            return Err(bad());
        }
        Ok(t)
    }

    /// Why the leg `tl` of the token `id` is not within these terms.
    pub(crate) fn refusal(&self, id: &[u8; 32], tl: &TokenLeg) -> Option<String> {
        if *id != self.token {
            return Some(format!("it is another token ({}) than the one you take ({})", &to_hex(id)[..16], &to_hex(&self.token)[..16]));
        }
        if tl.scale != self.scale {
            return Some(format!("its price is read as of {} units, and yours is of {}", tl.scale, self.scale));
        }
        if tl.cap > self.cap {
            return Some(format!("a unit counts up to {} KAS, above your cap of {} KAS", fmt_kas(tl.cap as i128), fmt_kas(self.cap as i128)));
        }
        if tl.h < self.haircut {
            return Some(format!("its haircut of {} basis points is below your {}", tl.h, self.haircut));
        }
        let worth = kpf_protocol::bilateral::worth(tl.amount, tl.cap, tl.scale);
        (worth > self.depth).then(|| format!("the units are worth {} KAS at the cap, above the {} KAS its market sells (--depth)", fmt_kas(worth as i128), fmt_kas(self.depth as i128)))
    }
}

thread_local! {
    /// Set while the participant's loop runs: it acts on the objects of its own folder, which it filled itself or read
    /// from a registry it checked, and holds another key's ticket to a registry it knows (`bwatch::registry_known`).
    pub(crate) static OWN_FOLDER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The checks a person's tool makes before it signs or pays on another's object: its library's genesis (`--lib`) and its
/// registry's (`--registry`). A library nobody read may run its maker's own scripts on what is paid in. A registry's
/// genesis writes whatever its maker likes under the registry's id: beside a sound position for sale, a second one that
/// already names the buyer's key, at any entry, which anyone then merges into the one it bought.
pub(crate) fn origin_checked(a: &Args, lib: &[u8; 32], registry: kaspa_consensus_core::Hash) -> R<()> {
    if a.has("lib") {
        if crate::bilateral_cmds::lib_of(a)? != *lib {
            return Err("REFUSED: the object is of another library than --lib names. Nothing is signed".into());
        }
    } else if a.has("lib-unchecked") {
        println!("WARNING: the library {} was NOT checked (--lib-unchecked)", &to_hex(lib)[..16]);
    } else {
        return Err("REFUSED: the object is another's: give --lib GENESIS-tx.json, the genesis of the library you trust, which is read (or --lib-unchecked, if you know its library): one nobody read may run its maker's own scripts on what you pay in. Nothing is signed".into());
    }
    registry_checked(a, lib, registry)?;
    record_read(a, lib, &registry);
    Ok(())
}

/// The second of `origin_checked`'s two, of an object whose library is checked already.
pub(crate) fn registry_checked(a: &Args, lib: &[u8; 32], registry: kaspa_consensus_core::Hash) -> R<()> {
    match a.get("registry") {
        Some(p) => {
            let id = kpf_protocol::bilateral_build::bilateral_registry_check(&crate::tcmds::tx_file(p)?, lib).map_err(|x| format!("REFUSED: {p}: {x}"))?;
            if id != registry.as_bytes() {
                return Err("REFUSED: the object is not of the registry --registry begins: another registry's genesis may have written it as its maker liked. Nothing is signed".into());
            }
            println!("the object is of the registry {}, whose genesis wrote anchors of this library and nothing else", &to_hex(&id)[..16]);
        }
        None if a.has("registry-unchecked") => println!("WARNING: the object's registry was NOT checked (--registry-unchecked): its maker may have written it, and a second object that names your key beside it"),
        None => return Err("REFUSED: the object is another's: give --registry REGISTRY-tx.json, the genesis of its registry, which is read (or --registry-unchecked): under a registry nobody read its maker may have written it, and a second object that names your key beside it. Nothing is signed".into()),
    }
    Ok(())
}

/// `origin_checked` of whoever posts a bond on an object, but for the side of one whose file is in a folder its own tool
/// filled (`registry sync`, or the loop's). A key at a side's place proves nothing of the file: whoever writes a registry's
/// genesis, or a library's, names any key it likes there (review A24F-7).
pub(crate) fn stranger_checked(a: &Args, keys: &KeySet, sides: [[u8; 32]; 2], lib: &[u8; 32], registry: kaspa_consensus_core::Hash) -> R<()> {
    if OWN_FOLDER.with(|c| c.get()) || (sides.iter().any(|k| keys.has(k)) && in_own_folder(a, lib, &registry)) {
        return Ok(());
    }
    if sides.iter().any(|k| keys.has(k)) && !a.has("lib") && !a.has("registry") {
        println!("a side of it is yours, and its file is in no folder of your own tool that this key read the registry of: who made its library and its registry is read (a file of either names your key where its maker likes)");
    }
    origin_checked(a, lib, registry)
}

/// `origin_checked` of whoever adds coins to a position, its own too, wherever its file is: what goes in is gone where the
/// position is a forged one (review A24F-7). The loop's own duties act on its folder.
pub(crate) fn coins_in_checked(a: &Args, lib: &[u8; 32], registry: kaspa_consensus_core::Hash) -> R<()> {
    if OWN_FOLDER.with(|c| c.get()) {
        return Ok(());
    }
    origin_checked(a, lib, registry)
}

/// Whether the object's file, `--position` or `--statement`, lies in a folder `registry sync` keeps of the object's own
/// library and registry: its `place.json` names both (review A24I-4, decision 453 of docs/DESIGN-STAKE-CAP.md). Whoever
/// sends a folder can write that file as well, names and all; so the two genesis files were also read before with one of
/// the keys given here (`read_before`), which nobody else writes.
fn in_own_folder(a: &Args, lib: &[u8; 32], registry: &kaspa_consensus_core::Hash) -> bool {
    let place = ["statement", "position"].iter().find_map(|f| a.get(f)).and_then(|p| std::path::Path::new(p).parent().map(|d| d.join("place.json")));
    let Some(v) = place.and_then(|p| crate::files::read_json(&p.display().to_string()).ok()) else { return false };
    v["library"].as_str() == Some(&to_hex(lib)) && v["registry"].as_str() == Some(&to_hex(&registry.as_bytes())) && read_before(a, lib, registry)
}

/// The record beside each key file given (`--key`, `--funder`) of the libraries and registries whose genesis files were
/// read with it, as a member's journal of posts is kept beside its key.
fn records_of(a: &Args) -> Vec<std::path::PathBuf> {
    let mut v: Vec<std::path::PathBuf> = ["key", "keys", "funder"].iter().flat_map(|f| a.all(f)).filter(|p| std::path::Path::new(p).is_file()).map(|p| std::path::PathBuf::from(format!("{p}.registries.jsonl"))).collect();
    v.sort();
    v.dedup();
    v
}

fn record_line(lib: &[u8; 32], registry: &kaspa_consensus_core::Hash) -> String {
    serde_json::json!({ "library": to_hex(lib), "registry": to_hex(&registry.as_bytes()) }).to_string()
}

fn read_before(a: &Args, lib: &[u8; 32], registry: &kaspa_consensus_core::Hash) -> bool {
    let line = record_line(lib, registry);
    records_of(a).iter().any(|p| std::fs::read_to_string(p).is_ok_and(|t| t.lines().any(|l| l == line)))
}

/// Both genesis files read and right: kept beside the keys given. (A record not written asks for the files again.)
fn record_read(a: &Args, lib: &[u8; 32], registry: &kaspa_consensus_core::Hash) {
    use std::io::Write as _;
    if a.has("lib-unchecked") || !a.has("lib") || !a.has("registry") {
        return;
    }
    let line = record_line(lib, registry);
    for p in records_of(a) {
        if std::fs::read_to_string(&p).is_ok_and(|t| t.lines().any(|l| l == line)) {
            continue;
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
            let _ = writeln!(f, "{line}");
        }
    }
}

/// Review A24F-6: whoever buys a side of a position with a token margin is held to its token's price as to its legs', and
/// the script takes any committee two accomplices signed for. `deposit_held` refuses the same to the other side of a
/// deposit. There is no way to force it.
pub(crate) fn token_committee_held(x: &Bilateral, tl: &TokenLeg) -> R<()> {
    let first = x.legs.first().map(|l| l.committee).ok_or("the position has no leg")?;
    if tl.committee != first {
        return Err(format!("REFUSED: the token leg names another committee ({}) than the position's first leg ({}): that committee would sign the token's price against you. No such side is bought, and --force does not take it. {NOTHING}", &to_hex(&tl.committee)[..16], &to_hex(&first)[..16]));
    }
    Ok(())
}

/// The library of an order placed with no --lib, that of its anchor's file: taken only where --lib-unchecked says so.
pub(crate) fn lib_or_anchors(a: &Args) -> R<[u8; 32]> {
    if a.has("lib") {
        return crate::bilateral_cmds::lib_of(a);
    }
    let path = a.get("anchor").ok_or("give --lib GENESIS-tx.json (an anchor of --registry is then found at the node), or --anchor FILE with --lib-unchecked")?;
    let lib = hex32(crate::files::read_json(path)?.get("library").and_then(Value::as_str).ok_or_else(|| format!("{path}: no `library`: not an anchor's file"))?).map_err(e)?;
    if !a.has("lib-unchecked") {
        return Err("REFUSED: your margin goes into the library the anchor's file names, and nobody read its genesis: one of its maker's own scripts could take it. Give --lib GENESIS-tx.json (or --lib-unchecked, if you know the library). Nothing is signed".into());
    }
    println!("WARNING: the library {} of the anchor's file was NOT checked (--lib-unchecked)", &to_hex(&lib)[..16]);
    Ok(lib)
}
