//! The committee's silence at the command line (docs/DESIGN-SILENCE.md 7.3 and "As built"): `position no-price`, a
//! side's statement that no price of one leg's market came since its time, on a position of any family of the live forms
//! (both margins in the position, 249 bytes, a token leg, options); and `statement answer`, `statement apply` and
//! `statement void` of one. Its file keeps the position as the script is shown it and as its family's file keeps it, so
//! that an answer or a void writes that file again.

use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::{Bilateral, BilateralObj, Statement, KIND_POSITION_CLOSE};
use kpf_protocol::committee::DayNote;
use kpf_protocol::either::{Either, EitherNote, EitherObj};
use kpf_protocol::error::{from_hex, hex32, to_hex};
use kpf_protocol::network::Network;
use kpf_protocol::no_price::{self as np, Ending, NoPriceObj, NoPriceSource, Silent};
use kpf_protocol::option_stmt::OptionObj;
use kpf_protocol::options::OptionBilateral;
use kpf_protocol::oracle_build::OLive;
use kpf_protocol::thin_artifacts as pinned;
use kpf_protocol::thin_build::Payer;
use kpf_protocol::token::{TokenObj, TokenPosition, VaultNoteLive};
use serde_json::Value;

use crate::args::{fmt_kas, Args};
use crate::bilateral_cmds::{live, load, opts, script_in, sent, Made2};
use crate::cmds::{connect, e, int_or, with_node_facts, R};
use crate::fees::{sign_bound, Bound};
use crate::files::{read_json, ObjFile};
use crate::ocmds::{funding, rate};
use crate::tcmds::{side_of, N};

pub const HELP: &str = "
The committee's silence (docs/DESIGN-SILENCE.md: a side states that no price of a leg's market came since its time;
unanswered for Q, a day at the least, anyone applies the fallback close, the position paid as its last strike left it)
  position no-price  --position FILE --side a|b [--leg K] [--t0 DAA] --force   the side's own statement of no price on
                   a position of any family (both margins, 249 bytes, a token leg, options): its key signs; leg K (the
                   first ended option, else 1) names the market; an option ended at t0 with no day note asks D's note.
                   Prints the fallback close (each due and note, the premiums back, the fees to t0 + Q), the bond, Q,
                   the first DAA it can be applied and what answers it. By hand with --force: the loop states one only
                   for an exit its side waits on; never to hold off a liquidation (answered within a minute under a
                   speaking committee, for half its bond)
  (A statement of no price's file is taken by `statement answer --statement FILE --day-note FILE | --price-note FILE
   [--rkey KEY]`: a price of the leg's committee and market at or after t0, a citation at a node or a day note of a day
   at or after t0, D's note alone where it asks one; within 1,800 DAA of t0 half the bond to the answer's key, the
   funder's by default, and the rest to the other side; later, or D's note, 0.1 KAS to it and the rest back to the
   stater. `statement apply --statement FILE` from Q after its landing writes the fallback close and its notes' files;
   `statement void --statement FILE` of one landed past its max delay gives the position back, most of the bond to
   its stater. No point of it is disputed. The loop's job no-price and its answers: `executor run --no-price-after`:
   it answers every statement of no price of its folder, writing the price note from the members' prices of a time
   from t0 where none stands, and D's day note from their day posts; with the job, it states the participant's own
   for an option's close at the day, or for a close or liquidation whose price was disputed and lapsed, after
   --no-price-after with no price of the market seen, never while its side is below its line. An order, a match and
   `show` of a position say how many statements of no price the market's committee has answered on chain, read at
   the node with --node; an order or a match with --dir reads them in a registry's folder the Indexer keeps.)
";

/// The help's words a buyer or a seller reads at an order, a match and a position (docs/DESIGN-SILENCE.md 5.3, review
/// S3, S5): what a third of the committee's weight can do by stopping, the market's Q, and what the tool read of the
/// committee's answers to statements of no price on chain (`answers_read`, decision 185).
pub fn order_words(q: i64, ans: Option<&Answered>) -> String {
    let q = q.max(np::QUIET_LEAST);
    let read = match ans {
        Some(x) if x.committee > 0 => format!("This committee has answered {} statement(s) of no price on chain, {} of this market ({}): its members post for one", x.committee, x.market, x.from),
        Some(x) => format!("This committee has not yet answered one on chain ({}): until it does, a false one may stand after Q", x.from),
        None => "This committee has not yet answered one on chain as far as this tool reads (it read no chain here: give --node URL, or --dir of a registry's folder the Indexer keeps): until it does, a false one may stand after Q".to_string(),
    };
    format!("THE COMMITTEE'S SILENCE: if a third of this committee's weight stops signing this market, either side may state that no price came since a time. Unanswered for Q ({} DAA, {} here), the position is paid as its last strike left it: futures at their entries, an option settled at its last strike or its premium back to its holder, whichever pays the holder more. Whoever lost since the last strike gains by it, so mark often. {read} (docs/DESIGN-SILENCE.md 5.3)", q, if q == np::QUIET_LEAST { "a day".to_string() } else { format!("{:.1} days", q as f64 / 864_000.0) })
}

/// What the tool read of a committee's answers to statements of no price on chain (decision 185): how many name a leg of
/// the committee, how many of them of the market, and where they were read.
#[derive(Clone, Debug)]
pub struct Answered {
    pub committee: usize,
    pub market: usize,
    pub from: String,
}

/// The Indexer's file of the committee's silence in a registry's folder (decision 186): a line a statement of no price,
/// its answer, its void and its fallback close, kept under the act of the transaction that added it.
pub const SILENCE_LINES: &str = "silence.jsonl";

/// The answers of statements of no price naming a leg of `committee` (and of them `market`) that the tool reads here
/// (decision 185): at the node (`--node`), those of the library `lib` (`posts::no_price_answers_of`: every copy of
/// `KpfBiAnswerNoPrice` under its id walked back, each answer read from its own arguments); else those of the Indexer's
/// lines of a registry's folder `--dir` (`DIR/silence.jsonl`). None where it reads neither.
pub(crate) fn answers_read(a: &Args, node: &mut N, net: Network, lib: Option<&[u8; 32]>, committee: &[u8; 32], market: &[u8; 32]) -> Option<Answered> {
    if let (Some(n), Some(lib)) = (node.as_mut(), lib) {
        return Some(match crate::posts::no_price_answers_of(n, net, &[*lib], 0) {
            Ok((v, left)) => {
                let of = |m: bool| v.iter().filter(|x| np::said_read(&x.said).is_some_and(|(_, _, _, mk, c, _)| c == *committee && (!m || mk == *market))).count();
                Answered { committee: of(false), market: of(true), from: format!("read at the node: {} answer(s) of the library {} walked back{}", v.len(), &to_hex(lib)[..16], if left > 0 { ", and older ones left unread" } else { "" }) }
            }
            Err(x) => Answered { committee: 0, market: 0, from: format!("the node's reading of the library's answers failed: {x}") },
        });
    }
    let dir = a.get("dir")?;
    let text = std::fs::read_to_string(std::path::Path::new(dir).join(SILENCE_LINES)).ok()?;
    let lines: Vec<Value> = text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|v| v["kind"] == "no price answered" && v["committee"] == to_hex(committee).as_str()).collect();
    Some(Answered { committee: lines.len(), market: lines.iter().filter(|v| v["market"] == to_hex(market).as_str()).count(), from: format!("read in the Indexer's lines of {dir}") })
}

/// `order_words` with what `answers_read` reads.
pub(crate) fn order_words_read(a: &Args, node: &mut N, net: Network, q: i64, lib: Option<&[u8; 32]>, committee: &[u8; 32], market: &[u8; 32]) -> String {
    order_words(q, answers_read(a, node, net, lib, committee, market).as_ref())
}

/// A position of any family of the live forms, as its file keeps it.
#[derive(Clone, Debug)]
pub(crate) enum FamPos {
    Bi(Bilateral),
    Ei(Either),
    Opt(OptionBilateral),
    Tok(TokenPosition),
}

impl FamPos {
    /// The position of a file's family field, if it holds one.
    pub(crate) fn of_file(v: &Value) -> R<Option<FamPos>> {
        let hex = |k: &str| v.get(k).and_then(Value::as_str).map(from_hex);
        if let Some(b) = hex("option") {
            return Ok(match OptionObj::decode(&b.map_err(e)?).map_err(e)? {
                OptionObj::Position(o) => Some(FamPos::Opt(o)),
                _ => None,
            });
        }
        if let Some(b) = hex("token") {
            return Ok(match TokenObj::decode(&b.map_err(e)?).map_err(e)? {
                TokenObj::Position(t) => Some(FamPos::Tok(t)),
                _ => None,
            });
        }
        if let Some(b) = hex("bilateral") {
            return Ok(match BilateralObj::decode(&b.map_err(e)?).map_err(e)? {
                BilateralObj::Position(x) => Some(FamPos::Bi(x)),
                BilateralObj::Either(EitherObj::Position(x)) => Some(FamPos::Ei(x)),
                _ => None,
            });
        }
        Ok(None)
    }

    pub(crate) fn silent(&self) -> Silent {
        match self {
            FamPos::Bi(x) => Silent::of_bilateral(x),
            FamPos::Ei(x) => Silent::of_either(x),
            FamPos::Opt(x) => Silent::of_option(x),
            FamPos::Tok(x) => Silent::of_token(x),
        }
    }

    /// The same position, `side`'s time written as a statement of `side` at `t0` writes it.
    fn bound(&self, side: i64, t0: i64) -> FamPos {
        let key = self.silent().key_of(side);
        match self {
            FamPos::Bi(x) => FamPos::Bi(x.bound_by(KIND_POSITION_CLOSE, side, t0, &key)),
            FamPos::Ei(x) => FamPos::Ei(x.bound_by(KIND_POSITION_CLOSE, side, t0, &key)),
            FamPos::Opt(x) => FamPos::Opt(x.bound_by(KIND_POSITION_CLOSE, side, t0, &key)),
            FamPos::Tok(x) => FamPos::Tok(x.bound_by(KIND_POSITION_CLOSE, side, t0, &key)),
        }
    }

    /// The position `KpfStmtVoid` writes again of a statement of no price that landed at `landed`: the family's void of
    /// a side's own statement, its late window the position's own dispute period (decision 156).
    fn voided(&self, st: &Statement, landed: u64) -> FamPos {
        let dp = i64::from_le_bytes(self.silent().moving[103..111].try_into().expect("8 bytes"));
        let as_own = Statement { dispute_period: dp, kind: kpf_protocol::bilateral::KIND_POSITION_WITHDRAW, ..*st };
        match self {
            FamPos::Bi(x) => FamPos::Bi(x.voided(&as_own, landed)),
            FamPos::Ei(x) => FamPos::Ei(x.voided(&as_own, landed)),
            FamPos::Opt(x) => FamPos::Opt(x.voided(&as_own, landed)),
            FamPos::Tok(x) => FamPos::Tok(x.voided(&as_own, landed)),
        }
    }

    /// Its family's field and its object's bytes.
    fn file_bytes(&self) -> (u8, Vec<u8>) {
        match self {
            FamPos::Bi(x) => (0, BilateralObj::Position(x.clone()).encode()),
            FamPos::Ei(x) => (0, BilateralObj::Either(EitherObj::Position(x.clone())).encode()),
            FamPos::Opt(x) => (1, OptionObj::Position(x.clone()).encode()),
            FamPos::Tok(x) => (2, TokenObj::Position(x.clone()).encode()),
        }
    }

    pub(crate) fn of_bytes(field: u8, b: &[u8]) -> R<FamPos> {
        let v = serde_json::json!({ np::FAMILY_FIELDS[field as usize]: to_hex(b) });
        FamPos::of_file(&v)?.ok_or_else(|| "the statement's file keeps no position of its family".to_string())
    }

    fn kind(&self) -> &'static str {
        match self {
            FamPos::Bi(_) => "bilateral position",
            FamPos::Ei(x) => EitherObj::Position(x.clone()).kind(),
            FamPos::Opt(_) => "option position",
            FamPos::Tok(_) => "token position",
        }
    }

    /// The file of this position at output `i`, as its family's commands read it.
    pub(crate) fn made(&self, i: usize, lib: &[u8; 32]) -> Made2 {
        let (field, bytes) = self.file_bytes();
        let fields = serde_json::json!({ "kind": self.kind(), np::FAMILY_FIELDS[field as usize]: to_hex(&bytes), "library": to_hex(lib), "state": format!("{self:?}") });
        Made2::File(i, self.kind().replace(' ', "-"), fields, pinned::kit().object(lib, &self.silent().hash()))
    }
}

/// The family's object of `fp` bound by `side`'s statement at `t0`: its field and bytes, as a statement's file keeps it.
pub(crate) fn bound_family(fp: &FamPos, side: i64, t0: i64) -> (u8, Vec<u8>) {
    fp.bound(side, t0).file_bytes()
}

/// The files the fallback close of `o` writes in `b` (built by `KpfStmtApply`): the copy, and each note.
pub(crate) fn apply_made(o: &NoPriceObj, b: &kpf_protocol::oracle_build::OBuilt, lib: &[u8; 32]) -> R<Vec<Made2>> {
    let mut made = vec![Made2::Script(1, "KpfStmtApply")];
    // (The notes' files: the first entry where it is a note (the 249 form), the vault note where there is one. Each is
    // written where the transaction writes it: the first at the object's place, the others counted from the end.)
    let fp = FamPos::of_bytes(o.field, &o.family)?;
    let (_, r, ak) = o.on.fallback(o.st.t0, o.st.held).ok_or("the statement's fallback close is not what this tool counts of its position: applied by nobody here")?;
    let outs_len = b.tx.outputs.len();
    for (i, out) in o.st.outs.list().iter().enumerate() {
        if out.key {
            continue;
        }
        let at = if i == 0 { 0 } else { outs_len - i };
        match note_made(&fp, &o.on, out.to, at, r, ak, lib) {
            Some(m) => made.push(m),
            None => println!("WARNING: a note of the fallback close ({}) is not one this tool rebuilds: no file is written of it", to_hex(&out.to)),
        }
    }
    Ok(made)
}

/// A position's file of any family, its object read (with a node, as the node holds it), held to the state its script
/// carries and to what its state says it holds at the least.
fn position_of(path: &str, node: &mut N, net: Network) -> R<(ObjFile, [u8; 32], FamPos)> {
    let v = read_json(path)?;
    let f = with_node_facts(ObjFile::from_json(&v).map_err(|x| format!("{path}: {x}"))?, node, net)?;
    let fp = FamPos::of_file(&v)?.ok_or_else(|| format!("{path}: not the file of a position of the live forms (a position of both margins, of 249 bytes, with a token leg or of options)"))?;
    let lib = hex32(v.get("library").and_then(Value::as_str).ok_or_else(|| format!("{path}: no `library`"))?).map_err(e)?;
    if pinned::kit().read(&f.redeem) != Some((lib, fp.silent().hash())) {
        return Err(format!("{path}: the state in the file is not the one its script carries"));
    }
    Ok((f, lib, fp))
}

/// Whether the file at `path` (of `--statement`) is a statement of no price.
pub(crate) fn is_no_price(a: &Args) -> bool {
    a.get("statement").and_then(|p| read_json(p).ok()).and_then(|v| v.get("kind").and_then(Value::as_str).map(|k| k == "statement of no price")).unwrap_or(false)
}

/// The commands of this module, where they are its own.
pub(crate) fn route(cmd: &str, a: &Args) -> Option<R<()>> {
    match cmd {
        "position no-price" => Some(state_cmd(a)),
        "statement answer" if is_no_price(a) => Some(answer_cmd(a)),
        "statement apply" if is_no_price(a) => Some(apply_cmd(a)),
        "statement void" if is_no_price(a) => Some(void_cmd(a)),
        "statement dispute" | "statement lapse" | "statement dismiss" if is_no_price(a) => Some(Err("REFUSED: a statement of no price has no point to dispute (KpfStmtDisputePoint refuses kind 6): it is answered by a price (`statement answer`), applied from Q (`statement apply`) or voided (`statement void`)".into())),
        _ => None,
    }
}


/// What the statement's outputs pay, a line each.
fn outs_told(s: &Silent, st: &Statement) -> Vec<String> {
    st.outs
        .list()
        .iter()
        .enumerate()
        .map(|(i, o)| {
            if o.key {
                let to = if o.to == s.key_of(1) { "A's key" } else if o.to == s.key_of(2) { "B's key" } else { "another key" };
                format!("{} KAS to {to}", fmt_kas(o.value as i128))
            } else if st.outs.is_note(i) {
                format!("the vault note ({} KAS): every unit back to the token side's key", fmt_kas(o.value as i128))
            } else {
                format!("the note of the side behind ({} KAS in it): the position's legs out of the reserve at their entries", fmt_kas(o.value as i128))
            }
        })
        .collect()
}

/// `position no-price`.
fn state_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["position", "side", "leg", "t0", "script", "force", "no-wait"])?;
    let mut node = connect(a)?;
    let (f, lib, fp) = position_of(a.need("position")?, &mut node, net)?;
    let s = fp.silent();
    let side = side_of(a.need("side")?)?;
    let late = i64::from_le_bytes(s.moving[94..102].try_into().expect("8 bytes"));
    let t0 = crate::reserve_cmds::stated_t0(a, &mut node, late)?;
    // (The leg named: --leg K, else the first option ended at t0, else the first leg.)
    let first_ended = s.legs.iter().position(|l| l.len() == 138 && i64::from_le_bytes(l[112..120].try_into().expect("8")) <= t0).map(|i| i + 1);
    let k = int_or(a, "leg", first_ended.unwrap_or(1) as i64)? as usize;
    let held = f.amount as i64;
    let key = s.key_of(side);
    if let Some(why) = s.refusal(side, k, t0, held, &key) {
        return Err(format!("REFUSED: {why}. Nothing is sent"));
    }
    let (st, said) = s.statement(side, k, t0, held).map_err(e)?;
    let bound = fp.bound(side, t0);
    if bound.silent().hash() != st.position {
        return Err("REFUSED: the family's position bound by the side's time is not the one the script binds: nothing is sent (a fault of this tool)".into());
    }
    let asked = i64::from_le_bytes(said[16..24].try_into().expect("8"));
    println!("side {}'s statement of no price at t0 {t0}, naming leg {k} ({} bytes){}", if side == 1 { "A" } else { "B" }, s.legs[k - 1].len(), if asked > 0 { format!(": no day note of D {asked}") } else { String::new() });
    println!("the fallback close, applied by anyone from Q after it lands (Q {} DAA, the terms' fallback period of {} raised to a day at the least):", st.dispute_period, i64::from_le_bytes(s.terms[82..90].try_into().expect("8")));
    for l in outs_told(&s, &st) {
        println!("  {l}");
    }
    let g = s.gain(t0).unwrap_or(0);
    if g != 0 {
        println!("  (A's gain at the entries: {} KAS: the premiums back less what the holder's marks took, the holding fees to t0 + Q)", fmt_kas(g as i128));
    }
    println!("the bond {} KAS: back with the fallback close; answered by a price of a time from t0 to t0 + 1,800, half to whoever answers and half to the other side; by a later price{}, 0.1 KAS to whoever answers and the rest back", fmt_kas(st.bond as i128), if asked > 0 { " or D's day note" } else { "" });
    println!("the first DAA it can be applied: its landing and Q, {} at the earliest", t0 + st.dispute_period);
    println!("what answers it: {}", if asked > 0 { format!("the day note of D {asked} of the leg's committee and market, alone") } else { "a citation of a note of the leg's committee and market of a time at or after t0, or a day note of a day at or after t0".into() });
    if !a.has("force") {
        return Err("REFUSED: a statement of no price by hand is sent with --force (decision 166): the loop states one only for an exit its side waits on, after --no-price-after with no price of the market seen (docs/DESIGN-SILENCE.md 5.1), never to hold off a liquidation of its own side; under a speaking committee it is answered within a minute and half its bond lost. Nothing is sent".into());
    }
    let script = script_in(a, &lib, s.part(), &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if !keys.has(&key) {
        return Err(format!("REFUSED: a statement of no price is side {}'s own: its key is not given (--key FILE, or as --funder)", if side == 1 { "a" } else { "b" }));
    }
    let pos = OLive { s: s.clone(), value: f.amount, id: (f.covenant_id != Hash::default()).then_some(f.covenant_id), op: f.op, daa: f.daa.unwrap_or(0) };
    let b = np::no_price_state_as(&lib, &pos, &script, &st, &said, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let sg = sign_bound(a, &mut node, b, &keys, Bound::Land(t0 + late))?;
    let (field, family) = bound.file_bytes();
    let obj = NoPriceObj { on: s.bound(side, t0), st, said, field, family };
    sent(a, "position no-price", &sg, net, &mut node, &lib, &[Made2::Obj(0, BilateralObj::NoPrice(obj), None), Made2::Script(1, s.script())])
}

/// The statement of no price of `--statement`.
fn stated(a: &Args, node: &mut N, net: Network) -> R<(crate::bilateral_cmds::Loaded, NoPriceObj)> {
    let l = load(a.need("statement")?, node, net)?;
    let BilateralObj::NoPrice(o) = l.obj.clone() else { return Err("--statement is not a statement of no price".into()) };
    Ok((l, o))
}

/// `statement answer` of a statement of no price.
fn answer_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "price-note", "day-note", "rkey", "script"])?;
    let mut node = connect(a)?;
    let (l, o) = stated(a, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let rkey = match a.get("rkey") {
        Some(k) => crate::keys::party(k, net)?,
        None => fk,
    };
    let obj = OLive { daa: l.f.known_daa()?, ..live(&l, o.st) };
    let script = script_in(a, &l.lib, "KpfBiAnswerNoPrice", &mut node, net)?;
    let p = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let (b, how, cited) = if let Some(path) = a.get("day-note") {
        let note: OLive<DayNote> = crate::ccmds::day_note_of(path, &mut node, net)?;
        let how = np::answer_refusal(&o.st, &o.said, &NoPriceSource::Day(&note)).map_err(|x| format!("REFUSED: {x}. Nothing is sent"))?;
        (np::no_price_answer_as(&l.lib, &obj, &o.said, &script, NoPriceSource::Day(&note), rkey, how, p).map_err(e)?, how, false)
    } else {
        let n = node.as_mut().ok_or("a statement of no price is answered by a citation at a node (--price-note FILE --node URL), or by a day note (--day-note FILE)")?;
        let (c, commit) = crate::ncmds::cited_of(a.need("price-note")?, n)?;
        kpf_protocol::verify::set_chain_view(vec![(c.witness.block, commit)]);
        let copy = crate::ncmds::copy_at(&l.lib, "KpfPriceCite", &mut node, net, &[])?;
        let how = np::answer_refusal(&o.st, &o.said, &NoPriceSource::Cite(&copy, &c)).map_err(|x| format!("REFUSED: {x}. Nothing is sent"))?;
        (np::no_price_answer_as(&l.lib, &obj, &o.said, &script, NoPriceSource::Cite(&copy, &c), rkey, how, p).map_err(e)?, how, true)
    };
    match how {
        Ending::False => println!("answered by a price of the statement's time (within 1,800 DAA of t0), or by a day note that stood a minute before it: the statement was false; half its bond, {} KAS, to the answer's key, the rest to the other side; the position again, its stater's time written", fmt_kas((o.st.bond / 2) as i128)),
        Ending::Ended => println!("answered by a later price{}: the silence ended; 0.1 KAS to the answer's key, {} KAS back to the stater; the position again, its stater's time written", if o.st.t0 > 0 && i64::from_le_bytes(o.said[16..24].try_into().expect("8")) > 0 { " (D's day note)" } else { "" }, fmt_kas((o.st.bond - np::ENDER_PAY) as i128)),
    }
    let sg = b.sign(&keys).map_err(e)?;
    let fp = FamPos::of_bytes(o.field, &o.family)?;
    let mut m = vec![fp.made(0, &l.lib), Made2::Script(1, "KpfBiAnswerNoPrice")];
    if cited {
        m.push(Made2::Script(2, "KpfPriceCite"));
    }
    sent(a, "statement answer", &sg, net, &mut node, &l.lib, &m)
}

/// `statement apply` of a statement of no price: from Q, the fallback close, its notes' files written.
fn apply_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "script"])?;
    let mut node = connect(a)?;
    let (l, o) = stated(a, &mut node, net)?;
    let landed = l.f.known_daa()?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let obj = OLive { daa: landed, ..live(&l, o.st) };
    let script = script_in(a, &l.lib, kpf_protocol::split::apply_part(&o.st.outs.bytes()), &mut node, net)?;
    let b = kpf_protocol::bilateral_build::bilateral_apply(&l.lib, &obj, &script, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the fallback close of a statement of no price, from DAA {} (its landing {landed} and Q {}):", o.applies_from(landed), o.st.dispute_period);
    for t in outs_told(&o.on, &o.st) {
        println!("  {t}");
    }
    println!("its bond of {} KAS back to the stater", fmt_kas(o.st.bond as i128));
    let made = apply_made(&o, &b, &l.lib)?;
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "statement apply", &sg, net, &mut node, &l.lib, &made)
}

/// The file of a note the fallback close writes, of the state `to`, at output `at`: the note of the side behind (as
/// `reserve apply-note` reads it: of a futures position or a token position of the 249 form a note of this form with
/// the legs it takes out, of O3a a note of no legs, of O3b a written option's note with its leg), or the vault note (as
/// `vault pay` reads it). `r` and `ak`: the side whose note it is and what it asks, as the state script counted them.
fn note_made(fp: &FamPos, s: &Silent, to: [u8; 32], at: usize, r: i64, ak: i64, lib: &[u8; 32]) -> Option<Made2> {
    let z = [0u8; 32];
    let note = |n: EitherNote, legs: Vec<kpf_protocol::cross::XLeg>, fees: Vec<Option<kpf_protocol::bilateral::HoldingFee>>| (n.hash() == to).then(|| Made2::Obj(at, BilateralObj::Either(EitherObj::Note { n, legs, fees }), None));
    let behind = |e: &Either, root: [u8; 32]| -> Option<Made2> {
        let b = behind_note(e, s, root, r, ak);
        (b.hash() == to).then(|| Made2::Obj(at, b, None))
    };
    match fp {
        FamPos::Tok(t) => {
            let o = vault_note(t, s);
            if o.hash() == to {
                let fields = serde_json::json!({ "kind": o.kind(), "token": to_hex(&o.encode()), "library": to_hex(lib), "state": format!("{o:?}") });
                return Some(Made2::File(at, "vault-note".into(), fields, pinned::kit().object(lib, &to)));
            }
            behind(&Either { x: t.x.clone(), sid_a: t.sids[0], sid_b: t.sids[1] }, s.roots().1)
        }
        FamPos::Ei(e) => behind(e, s.root()),
        FamPos::Opt(o) => {
            if let Some(m) = note(EitherNote { sid: o.sid_a, root: z, side: 0, payee: z, key: z, asked: 0 }, vec![], vec![]) {
                return Some(m);
            }
            let n = kpf_protocol::option_behind::written_note(o, ak);
            (n.hash() == to).then(|| {
                let fields = serde_json::json!({ "kind": "written option's note", "option-note": to_hex(&crate::option_cmds::written_note_bytes(&n)), "option-leg": to_hex(&o.legs[0].bytes()), "library": to_hex(lib), "sid": to_hex(&n.sid), "key": to_hex(&n.key), "asked": n.asked });
                Made2::File(at, "written-note".into(), fields, pinned::kit().object(lib, &to))
            })
        }
        FamPos::Bi(_) => None,
    }
}

/// The note of side `r`, behind its reserve, that the fallback close of a position of 249 bytes of futures legs `e`
/// writes (asking `ak` of that reserve; `root` the legs' root, of a token position the chain of the legs before the
/// token's), as `reserve apply-note` reads it.
fn behind_note(e: &Either, s: &Silent, root: [u8; 32], r: i64, ak: i64) -> BilateralObj {
    let o = 3 - r;
    let payee = if e.nb() == 2 { e.sid_of(o) } else { [0u8; 32] };
    let fees = if e.x.has_fee() { e.x.fees.clone() } else { vec![] };
    BilateralObj::Either(EitherObj::Note { n: EitherNote { sid: e.sid_of(r), root, side: r, payee, key: s.key_of(o), asked: ak }, legs: e.x.legs.clone(), fees })
}

/// The vault note the fallback close of the token position `t` writes: every unit back to the token side's key (u 0).
fn vault_note(t: &TokenPosition, s: &Silent) -> TokenObj {
    let ts = t.tl.side;
    TokenObj::Note(VaultNoteLive { leg: t.tl, to: s.key_of(3 - ts), u: 0, owner: s.key_of(ts) })
}

/// `statement void` of a statement of no price that landed past its max delay.
fn void_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "script"])?;
    let mut node = connect(a)?;
    let (l, o) = stated(a, &mut node, net)?;
    let landed = l.f.known_daa()?;
    if o.st.in_time(landed) {
        return Err("the statement landed in time: it is answered or applied, not voided".into());
    }
    let script = script_in(a, &l.lib, "KpfStmtVoid", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let obj = OLive { daa: landed, ..live(&l, o.st) };
    let shown = o.on.shown();
    println!("voided: {}", crate::reserve_cmds::void_told(&o.st, landed, &shown));
    let b = kpf_protocol::thin_build::stated_void_shown(&l.lib, &obj, &shown, &script, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let fp = FamPos::of_bytes(o.field, &o.family)?.voided(&o.st, landed);
    if Some(fp.silent().hash()) != o.st.void_position(landed, &shown) {
        return Err("REFUSED: the family's position written again is not the one the void writes: nothing is sent (a fault of this tool)".into());
    }
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "statement void", &sg, net, &mut node, &l.lib, &[fp.made(0, &l.lib), Made2::Script(1, "KpfStmtVoid")])
}

/// What a transaction that spends the object of the file `v` (holding `value`, landed at `landed`) made of the
/// committee's silence, as the registry's folder and the Indexer rebuild it (docs/DESIGN-SILENCE.md 7.3): of a position of
/// any family, the statement of no price its state transaction says (its `said` and `t0` read from the copy's
/// arguments, its statement the model's of the position); of a statement of no price, the position again (an answer), the
/// position its void writes again and the notes its fallback close writes (the note of a side behind, O3a's note of no
/// legs, a token position's vault note: decision 187). Each its file's object: a bilateral object, an option object or a
/// token object.
#[allow(clippy::type_complexity)]
pub(crate) fn sync_candidates(tx: &kaspa_consensus_core::tx::Transaction, v: &Value, value: u64, landed: Option<u64>) -> (Vec<BilateralObj>, Vec<OptionObj>, Vec<TokenObj>) {
    let (mut b, mut o, mut tk): (Vec<BilateralObj>, Vec<OptionObj>, Vec<TokenObj>) = (vec![], vec![], vec![]);
    if let Ok(Some(fp)) = FamPos::of_file(v) {
        // (Of every statement the transaction states, those on this position: each copy shows the position it is stated
        // on; review A24D-2.)
        let s = fp.silent();
        for (t0, said) in np::stated_in(tx).into_iter().filter(|x| x.on.as_ref().is_none_or(|on| *on == s)).map(|x| (x.t0, x.said)) {
            let (side, k) = (i64::from_le_bytes(said[..8].try_into().expect("8")), i64::from_le_bytes(said[8..16].try_into().expect("8")) as usize);
            if let Ok((st, said)) = s.statement(side, k, t0, value as i64) {
                let (field, family) = fp.bound(side, t0).file_bytes();
                b.push(BilateralObj::NoPrice(NoPriceObj { on: s.bound(side, t0), st, said, field, family }));
            }
        }
        return (b, o, tk);
    }
    let Some(Ok(BilateralObj::NoPrice(no))) = v.get("bilateral").and_then(Value::as_str).map(|h| from_hex(h).map_err(e).and_then(|x| BilateralObj::decode(&x).map_err(e))) else { return (b, o, tk) };
    let Ok(fp) = FamPos::of_bytes(no.field, &no.family) else { return (b, o, tk) };
    let mut fams = vec![fp.clone()];
    if let Some(d) = landed {
        if !no.st.in_time(d) {
            fams.push(fp.voided(&no.st, d));
        }
    }
    let z = [0u8; 32];
    let fallback = no.on.fallback(no.st.t0, no.st.held);
    match &fp {
        // (The note of a side behind of a position of 249 bytes of futures legs.)
        FamPos::Ei(x) => {
            if let Some((_, r, ak)) = fallback.filter(|(_, r, _)| *r > 0) {
                b.push(behind_note(x, &no.on, no.on.root(), r, ak));
            }
        }
        // (O3a's note of no legs.)
        FamPos::Opt(op) => b.push(BilateralObj::Either(EitherObj::Note { n: EitherNote { sid: op.sid_a, root: z, side: 0, payee: z, key: z, asked: 0 }, legs: vec![], fees: vec![] })),
        // (A token position's vault note, every unit back to its side's key; on the 249 form the note of the side behind
        // too, its root the chain of the legs before the token's: decision 187.)
        FamPos::Tok(t) => {
            tk.push(vault_note(t, &no.on));
            if let Some((_, r, ak)) = fallback.filter(|(_, r, _)| *r > 0 && no.on.behind_form()) {
                b.push(behind_note(&Either { x: t.x.clone(), sid_a: t.sids[0], sid_b: t.sids[1] }, &no.on, no.on.roots().1, r, ak));
            }
        }
        FamPos::Bi(_) => {}
    }
    for f in fams {
        match f {
            FamPos::Bi(x) => b.push(BilateralObj::Position(x)),
            FamPos::Ei(x) => b.push(BilateralObj::Either(EitherObj::Position(x))),
            FamPos::Opt(x) => o.push(OptionObj::Position(x)),
            FamPos::Tok(x) => tk.push(TokenObj::Position(x)),
        }
    }
    (b, o, tk)
}

/// What a transaction that spends the object of the file `v` (at `op`, of the library `lib` under the id `id`, holding
/// `value`, landed at `landed`) made of the committee's silence, as the files a side's own loop writes (review A24D-1):
/// of a position of any family, the statement of no price stated on it; of a statement of no price, what its answer, its
/// void or its fallback close writes. `None`: the spender is no such transaction. `Err`: it wrote an object under the
/// id that is not rebuilt.
#[allow(clippy::too_many_arguments)]
pub(crate) fn silence_made(tx: &kaspa_consensus_core::tx::Transaction, op: &kaspa_consensus_core::tx::TransactionOutpoint, v: &Value, value: u64, landed: Option<u64>, lib: &[u8; 32], id: &Hash) -> Option<Result<Vec<(usize, Made2)>, String>> {
    let (name, _) = crate::bwatch::spender_of(tx, op)?;
    let stated: Option<NoPriceObj> = v.get("bilateral").and_then(Value::as_str).and_then(|h| from_hex(h).ok()).and_then(|x| BilateralObj::decode(&x).ok()).and_then(|o| if let BilateralObj::NoPrice(o) = o { Some(o) } else { None });
    if stated.is_none() && !np::STATE_SCRIPTS.contains(&name) {
        return None;
    }
    let (bs, os, ts) = sync_candidates(tx, v, value, landed);
    let spk = |h: &[u8; 32]| kpf_protocol::thin_build::hash_spk(lib, h);
    let note = |i: usize| -> Option<Made2> {
        let no = stated.as_ref()?;
        let fp = FamPos::of_bytes(no.field, &no.family).ok()?;
        let (_, r, ak) = no.on.fallback(no.st.t0, no.st.held)?;
        let out = no.st.outs.list().into_iter().find(|o| !o.key && spk(&o.to) == tx.outputs[i].script_public_key)?;
        note_made(&fp, &no.on, out.to, i, r, ak, lib)
    };
    let read = |i: usize| -> Option<Made2> {
        let at = &tx.outputs[i].script_public_key;
        if let Some(b) = bs.iter().find(|b| spk(&b.hash()) == *at) {
            return Some(Made2::Obj(i, b.clone(), None));
        }
        let pos = os.iter().find_map(|o| if let OptionObj::Position(p) = o { Some(FamPos::Opt(p.clone())) } else { None }.filter(|p| spk(&p.silent().hash()) == *at));
        let pos = pos.or_else(|| ts.iter().find_map(|o| if let TokenObj::Position(p) = o { Some(FamPos::Tok(p.clone())) } else { None }.filter(|p| spk(&p.silent().hash()) == *at)));
        pos.map(|p| p.made(i, lib)).or_else(|| note(i))
    };
    let mut made = vec![];
    for i in crate::bwatch::under_id(tx, id) {
        match read(i) {
            Some(m) => made.push((i, m)),
            None => return Some(Err(format!("{name} made an object under the id at output {i} that is not rebuilt from what the transaction shows"))),
        }
    }
    Some(Ok(made))
}

/// Every statement of no price of a token position that `tx` states, each rebuilt from its state transaction alone (decision
/// 187): a registry's folder keeps no token position's file, so the position is read from what the copy is shown
/// (`no_price::Stated::on`, `token_of`), and what it held from the statement's own output less its bond.
pub(crate) fn stated_token(tx: &kaspa_consensus_core::tx::Transaction) -> Vec<BilateralObj> {
    let read = |x: np::Stated| {
        let (s, t0, said) = (x.on?, x.t0, x.said);
        let (t, (side, k, ..), v0) = (np::token_of(&s)?, np::said_read(&said)?, tx.outputs.get(x.output?)?.value as i64);
        let held = s.bond(side, t0, v0).map(|b| v0 - b)?;
        let (st, again) = s.statement(side, k as usize, t0, held).ok()?;
        if again != said {
            return None;
        }
        let (field, family) = FamPos::Tok(t).bound(side, t0).file_bytes();
        Some(BilateralObj::NoPrice(NoPriceObj { on: s.bound(side, t0), st, said, field, family }))
    };
    np::stated_in(tx).into_iter().filter_map(read).collect()
}

/// The Indexer's line of a statement of no price `no` that the transaction `t` made (decision 186): its market and
/// committee, its time, the day it asks, its side, its bond, Q and the DAA its fallback close applies from.
pub(crate) fn stated_line(t: &crate::node::ChainTx, no: &NoPriceObj) -> Value {
    let (side, _, asked, market, committee, _) = np::said_read(&no.said).unwrap_or((0, 0, 0, [0; 32], [0; 32], [0; 32]));
    serde_json::json!({ "daa": t.daa, "txid": t.tx.id().to_string(), "kind": "no price stated", "market": to_hex(&market), "committee": to_hex(&committee), "t0": no.st.t0, "day": if asked > 0 { Value::from(asked) } else { Value::Null }, "side": if side == 1 { "A" } else { "B" }, "bond": no.st.bond.to_string(), "q": no.st.dispute_period, "appliesFrom": no.applies_from(t.daa), "what": if asked > 0 { format!("no day note of D {asked}") } else { format!("no price since DAA {}", no.st.t0) } })
}

/// The Indexer's line of what the transaction `t` did of the statement of no price `no` it spent (the file `l`): answered
/// by a price (false: a price of its time, half the bond to whoever answered and half to the other side; ended: a later
/// price or D's day note, the bond back less 0.1 KAS), its fallback close applied at the last strike, or voided late.
/// None where it spent it otherwise.
pub(crate) fn ended_line(t: &crate::node::ChainTx, l: &crate::bilateral_cmds::Loaded, no: &NoPriceObj) -> Option<Value> {
    let (name, _) = crate::bwatch::spender_of(&t.tx, &l.f.op)?;
    let (_, _, asked, market, committee, other) = np::said_read(&no.said)?;
    let paid = |key: &[u8; 32], v: i64| t.tx.outputs.iter().any(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(key) && o.value as i64 == v);
    let (kind, what) = match name {
        "KpfBiAnswerNoPrice" if asked == 0 && paid(&other, no.st.bond - no.st.bond / 2) => ("no price answered", "false: answered by a price of its time; half its bond to whoever answered, half to the other side".to_string()),
        "KpfBiAnswerNoPrice" => ("no price answered", format!("ended: answered by {}; its bond back to its stater less 0.1 KAS", if asked > 0 { "D's day note" } else { "a later price" })),
        "KpfStmtApply" => ("fallback close", "fallback close at the last strike: futures at their entries, an option unwound less what its holder's marks took".to_string()),
        "KpfStmtVoid" => ("no price voided", "voided: landed past its max delay, most of its bond back".to_string()),
        _ => return None,
    };
    Some(serde_json::json!({ "daa": t.daa, "txid": t.tx.id().to_string(), "kind": kind, "market": to_hex(&market), "committee": to_hex(&committee), "t0": no.st.t0, "day": if asked > 0 { Value::from(asked) } else { Value::Null }, "bond": no.st.bond.to_string(), "what": what }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE;
    use kaspa_consensus_core::tx::Transaction;
    use kpf_protocol::bilateral::{bilateral_match, match_stamp, BilateralOrder, BilateralTerms};
    use kpf_protocol::cmarket::CMarket;
    use kpf_protocol::cross::XTerms;
    use kpf_protocol::either::BEHIND_LEAST;
    use kpf_protocol::token::TokenLeg;

    const KAS: i64 = 100_000_000;
    const SC: i64 = 100_000_000;
    const P10: i64 = 1_000_000_000;
    const T0: i64 = 6_500;

    /// A long 10 units at 10 against B, 6 KAS of margin each, as the model's match writes it.
    fn position() -> (Bilateral, [u8; 32]) {
        let market = CMarket::testnet([0x53; 32], [0xc0; 32]);
        let t = BilateralTerms { t: XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }, market: market.id(), committee: market.committee_id, scale: SC, price_max: market.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let lo = BilateralOrder { tpl: t.hash(), owner: kpf_protocol::fixtures::pubkey(1), direction: 1, left: 10 * SC, price: P10, margin: 6 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let sh = BilateralOrder { owner: kpf_protocol::fixtures::pubkey(2), direction: 2, ..lo };
        (bilateral_match(&t, &lo, lo.value(), &sh, sh.value(), 10 * SC, P10).expect("the model's match").position.stamped(match_stamp(6_000, 6_000)), market.committee_id)
    }

    /// The file of side `side`'s statement of no price naming leg `k` of the token position `t` (holding `held`) at T0, and
    /// the statement.
    fn stated(t: &TokenPosition, held: i64, side: i64, k: usize) -> (Value, NoPriceObj) {
        let fp = FamPos::Tok(t.clone());
        let s = fp.silent();
        let (st, said) = s.statement(side, k, T0, held).expect("a statement of no price");
        let (field, family) = bound_family(&fp, side, T0);
        let no = NoPriceObj { on: s.bound(side, T0), st, said, field, family };
        (serde_json::json!({ "bilateral": to_hex(&BilateralObj::NoPrice(no.clone()).encode()) }), no)
    }

    /// Decision 187: what the registry's folder rebuilds of a statement of no price of a token position: the position its
    /// answer writes again (the one the statement binds), the vault note its fallback close writes, and on the 249 form the
    /// note of the side behind; each the very state the statement's outputs bind.
    #[test]
    fn a_token_positions_silence_is_rebuilt() {
        let tx = Transaction::new(kpf_protocol::tx::TX_VERSION, vec![], vec![], 0, SUBNETWORK_ID_NATIVE, 0, vec![]);
        let (x, committee) = position();
        let leg = TokenLeg { market: [0x71; 32], committee, scale: SC, cap: 2 * KAS, amount: 5 * SC, side: 1, h: 2_000, vault: [0x72; 32] };
        // Both margins in the position (183 bytes).
        let t = TokenPosition::of(x.clone(), leg).expect("a token position");
        let held = t.x.pot() + np::VAULT_VALUE;
        let (v, no) = stated(&t, held, 2, 1);
        let (b, o, tk) = sync_candidates(&tx, &v, (held + no.st.bond) as u64, Some(T0 as u64 + 10));
        assert!(o.is_empty() && b.is_empty(), "nothing of another family");
        assert!(tk.iter().any(|c| matches!(c, TokenObj::Position(_)) && c.hash() == no.st.position), "the position the answer writes again");
        let list = no.st.outs.list();
        let vault = (0..list.len()).find(|i| no.st.outs.is_note(*i)).map(|i| list[i].to).expect("the fallback close's vault note");
        assert!(tk.iter().any(|c| matches!(c, TokenObj::Note(_)) && c.hash() == vault), "the vault note the fallback close writes");
        // Landed late: the position its void writes again too.
        let (_, _, late) = sync_candidates(&tx, &v, (held + no.st.bond) as u64, Some(T0 as u64 + 500));
        assert_eq!(late.iter().filter(|c| matches!(c, TokenObj::Position(_))).count(), 2, "the position again and the one its void writes");
        // B behind its reserve (249 bytes), the token leg named.
        let e = Either { x: Bilateral { b_margin: 0, ..x }, sid_a: [0; 32], sid_b: [0x5b; 32] };
        let t = TokenPosition::of_behind(e, leg).expect("a token position of 249 bytes");
        let held = t.x.a_margin + BEHIND_LEAST + np::VAULT_VALUE;
        let (v, no) = stated(&t, held, 2, 2);
        let (b, _, tk) = sync_candidates(&tx, &v, (held + no.st.bond) as u64, Some(T0 as u64 + 10));
        let list = no.st.outs.list();
        assert!(!list[0].key && !no.st.outs.is_note(0), "the note of the side behind first");
        assert!(b.iter().any(|c| c.hash() == list[0].to), "the note of B's reserve the fallback close writes");
        let vault = (0..list.len()).find(|i| no.st.outs.is_note(*i)).map(|i| list[i].to).expect("the vault note");
        assert!(tk.iter().any(|c| c.hash() == vault), "the vault note");
        assert!(tk.iter().any(|c| matches!(c, TokenObj::Position(_)) && c.hash() == no.st.position), "the position again");
    }

    /// Decision 187: a statement of no price of a token position, which a registry's folder keeps no file of, rebuilt
    /// from its state transaction alone, as the statement's own file keeps it.
    #[test]
    fn a_token_positions_statement_is_rebuilt_from_its_transaction() {
        use kaspa_consensus_core::tx::TransactionOutpoint;
        use kpf_protocol::tx::{KeyUtxo, MIN_FEE_RATE};
        let keys = kpf_protocol::fixtures::keyset(&[1, 2, 9]);
        let f = kpf_protocol::fixtures::pubkey(9);
        let op = |n: u32| TransactionOutpoint::new(kaspa_consensus_core::tx::TransactionId::from_bytes([n as u8; 32]), n);
        let funds = vec![KeyUtxo { outpoint: op(1), amount: 3_000 * KAS as u64, daa: 6_000, key: f }];
        let (g, lib) = kpf_protocol::either_build::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: f, rate: MIN_FEE_RATE }).expect("a genesis");
        let gs = g.sign(&keys).expect("signed");
        let scripts = kpf_protocol::either_build::either_lib_scripts(&gs.tx, 6_000);
        let (x, committee) = position();
        let leg = TokenLeg { market: [0x71; 32], committee, scale: SC, cap: 2 * KAS, amount: 5 * SC, side: 1, h: 2_000, vault: [0x72; 32] };
        let t = TokenPosition::of(x, leg).expect("a token position");
        let s = Silent::of_token(&t);
        let held = t.x.pot() + np::VAULT_VALUE;
        let script = scripts.iter().find(|c| c.s == s.part()).expect("the state script's copy");
        let pos = OLive { s: s.clone(), value: held as u64, id: Some(Hash::from_bytes(lib)), op: op(2), daa: 6_000 };
        let coins = vec![KeyUtxo { outpoint: op(3), amount: 1_000 * KAS as u64, daa: 6_000, key: f }];
        let (b, _, _) = np::no_price_state(&lib, &pos, script, 2, 1, T0, Payer { funds: &coins, change_to: f, rate: MIN_FEE_RATE }).expect("B's statement");
        let sg = b.sign(&keys).expect("signed");
        let (v, no) = stated(&t, held, 2, 1);
        let BilateralObj::NoPrice(again) = BilateralObj::decode(&from_hex(v["bilateral"].as_str().unwrap()).unwrap()).unwrap() else { panic!("a statement of no price") };
        assert_eq!(again, no);
        assert_eq!(stated_token(&sg.tx), vec![BilateralObj::NoPrice(no)], "the statement its file keeps, from its transaction alone");
    }
}
