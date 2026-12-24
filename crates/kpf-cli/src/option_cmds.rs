//! The command line of options on the form of both margins, step O1 (docs/DESIGN-OPTIONS.md, "As built, O1"): an order of
//! a series' book (`order place --series`), two of them matched into an option position (`order match --series`, or
//! `buy`/`sell --series` placing one and matching it with the best order of the other way that crosses), the book of a
//! series (`book --series`), the position shown (`show`), its statements (`position withdraw` with `--line`, a part with
//! `--units`; `position close` and `position liquidate` with `--day-note`, a step where one restores), their disputes,
//! answers (a price at or after the day by `--day-note`), application and void. As every command of the live forms:
//! offline unless `--node`, nothing sent without `--submit`, every transaction verified in the script engine first, on
//! testnet-10 alone.
//!
//! After live run 44 (docs/LIVE-44.md, its first, seventh and eighth findings): a writer's order held to its line R at a
//! price of the market given to it (`writer_at`); a statement's time chosen from the node's DAA score (`--next-grid` in
//! place of `--t0`, `next_grid`) and a lock time close ahead waited for before it is sent (`wait_lock`); an order of a
//! series' book cancelled by its owner's key or refunded from its expiry (`order cancel`, `order refund`).
//!
//! The file of an option object is an object's file with its state under `option` (`OptionObj::encode`), its kind and its
//! library; an order of a series' book is a bilateral order's file with its series' 228 bytes under `series`.

use kpf_protocol::bilateral::{BilateralObj, BilateralOrder, BilateralRest};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::committee::DayNote;
use kpf_protocol::cross::{SIDE_A, SIDE_B};
use kpf_protocol::error::{from_hex, hex32, to_hex};
use kpf_protocol::network::{p2pk_address, Network};
use kpf_protocol::option_build as ob;
use kpf_protocol::option_stmt::{self as os, OptionObj, KIND_CLOSE, KIND_LIQUIDATE, KIND_WITHDRAW};
use kpf_protocol::options::{OptionBilateral, Series, HOLDER_CAP_BPS};
use kpf_protocol::thin::GRID;
use kpf_protocol::oracle_build::{OLive, OSigned};
use kpf_protocol::thin::PosWithdraw;
use kpf_protocol::thin_artifacts as pinned;
use kpf_protocol::thin_build::Payer;
use serde_json::Value;

use crate::args::{fmt_kas, parse_amount, Args};
use crate::bilateral_cmds::{anchor_bilateral_of, copies_spent, fresh_seed, load, live, market_for_money, script_in};
use crate::cmds::{connect, e, int_or, price, with_node_facts, R};
use crate::fees::{sign_bound, Bound};
use crate::files::{read_json, ObjFile};
use crate::ocmds::{finish_signed, funding, now, only, out_dir, rate};
use crate::tcmds::{file_of, side_of, N};

pub const HELP: &str = "
Options (docs/DESIGN-OPTIONS.md, step O1: European options settled in KAS at the committee's price of their day; a
series a book of its own; a position of both margins with one option leg, its risk number R computed by a companion)
  order place      --series S.json --market M.json --direction long|short --units N --price KAS --margin KAS
                   --expiry DAA [--margin-cap-bps 1500] [--counter-margin-bps N] --lib GENESIS-tx.json
                   --registry REGISTRY-tx.json [--anchor FILE] [--price-file FILE | --feed-log FILE] [--force]   an order of the
                   series' book: long the holder (its premium out of its margin at the match), short the writer; its
                   expiry before the series' day less a statement's life; no fee. A writer's order is held to its line
                   R at a price of the market (--price-file, a file of one price; --feed-log, the feed's newest
                   reading): refused where its margin and its premium, less what the option is worth exercised there,
                   stand below R at the liquidation's rate, the least margin that stands said (--force sends it); with
                   no price given, a WARNING that its margin is not held to R (the match reads no price)
                   With --reserve R.json (O3a, docs/DESIGN-OPTIONS.md 4.2, long): the holder's order names its own
                   reserve, its margin the premium at its limit and a least of 1 KAS a match; the series shown whole.
                   With --reserve R.json (O3b, 4.3, short): the writer's order names its own reserve, its margin a
                   least of 1 KAS a match, asking the holder the maintenance at the most, its expiry a minute after its
                   rest at the least (the exposure rule): its reserve takes the option's row at the match. With
                   --takes-behind (long): the holder's order may face a writer behind its reserve (direction 21)
  order match      --series S.json --long FILE --short FILE [--units N]   two orders of the series matched: the
                   premium moves to the writer's margin at once; an option position of 183 bytes, its fixed part marked;
                   of a holder's order naming its reserve, one of 249 bytes (KpfOrderMatchHeldOption), the reserve
                   not spent (the holder never liquidated, its payoff into its reserve at the end by a note of no legs,
                   `reserve apply-note`); `order cancel` of such an order by its owner at any time, `order refund` by
                   anyone from its expiry (KpfOrderEndHeldOption). Of a writer's order naming its reserve (O3b):
                   --reserve R.json the reserve, [--take-script FILE] a copy of KpfResTakeOption (found at the node
                   where not given; every use writes the copy again, so a file the node no longer holds gives way to
                   one found there, said); the reserve takes the option's row, the premium into it, the holder in the
                   position. A writer's order naming its reserve ends firm, from its rest and open minute:
                   `order cancel`/`order refund --reserve R.json [--take-script FILE] [--script MATCH,END]`
  order cancel | order refund --order FILE [--series S.json --market M.json]   an order of a series' book taken off
                   by its owner's key, all it holds back to it (`order refund`: by anyone from its expiry, as any order
                   that names no reserve); --series where the order's file keeps none, --market held to its terms
  buy | sell       --series S.json --market M.json --dir DIR --units N --price KAS --margin KAS --expiry DAA
                   --lib GENESIS-tx.json --registry REGISTRY-tx.json [--anchor FILE] [--match-script FILE]
                   [--price-file FILE | --feed-log FILE] [--force]   an order
                   placed and matched with the best order of the other way in DIR that crosses it; a `sell` (the
                   writer's) held to R at the price given, as `order place --direction short`
                   [--vol-log FILE] [--daa DAA] [--take-script FILE]   (O3c) a `buy` takes a writer's order behind its
                   reserve only from its rest's end, its reserve's file in DIR, and only below its value: Black's at
                   three quarters of the volatility of --vol-log (`tools/feed/volatility.py --sample 300`, its newest
                   line two hours old at the most), the market's price of --price-file or --feed-log, the present of
                   --daa or --node, by more than 0.1 KAS for its units; else passed over, said. Its own order then
                   faces a reserve (direction 31), matched beside a copy of KpfResTakeOption (found at the node, or
                   --take-script) once it landed (waited for 30 s where sent to a node; else the match is said)
  book             --series S.json --dir DIR   the orders of the series' book in DIR, best first
  position withdraw --position P.json --side a|b [--amount KAS] [--units U] [--leg K] --price KAS [--day-note N.json]
                   (--t0 DAA | --next-grid) [--line worthless|exercised]   a withdrawal of an option position: every leg
                   entered again at its price (an option ended at --t0 at its day note's), the gain moved; the floor the
                   greatest of R, W and the ask; the holder's own writes its line; --units a part of leg K (1 by default;
                   of a futures leg, never of an option). With the writer behind its reserve (O3b): the holder's mark, its gain
                   moved out of the reserve and the leg entered again at --price, --amount out of its margin (nothing by
                   default); --reserve R.json shows the reserve (needed where the gain asks more than the bond's other
                   parts); `statement apply --reserve R.json` applies it with the reserve (KpfBiApplyWithdrawOptionBehind)
  position merge   --position FILE --with FILE [--alone | --both] [--script FILE]   (O2) a position of options with a
                   futures position or another of options, of the same two keys and terms, made one (KpfBiMergeOption):
                   the legs side by side, five at the most; the margins and the bases summed, the counter margins summed
                   or with --both each the greater; a futures leg of another committee than the options' refused
  position exit    --position P.json --side a|b [--leg K] (--stop KAS | --take KAS | --after DAA | --anyone)
                   [--stop-keep U] [--take-keep U] [--fee KAS] [--ticket-coins KAS] --anchor A.json --registry R-tx.json
                   a ticket of a leg of an option position of both margins, as of a futures one: a level that keeps
                   nothing, and the time, take that leg out (close a position of one leg) and no other; one that keeps
                   units parts it. On an option's leg no level, and a time at its day or after. A stop placed on a
                   futures position before a merge is one here, by its file. --execute --ticket T.json (--price KAS |
                   --prices KAS,KAS a leg | --day-note N.json) --t0 DAA [--stater KEY]: anyone; --cancel --ticket T.json:
                   its key. The loop's job exits executes them, and places one on a futures leg with none
  position drop    --position FILE --leg K --day-note N.json [--script FILE] [--dir DIR]   (O2) an option ended and
                   entered again at its day note's price leaves a position of two legs or more, by anyone (its payoff is
                   in the margins: the loop settles it by a withdrawal of no amount at its day, then drops it). With a
                   node, the note is read where it stands now (each drop writes it again); --dir (with --submit) writes
                   the position left and the note written again into the loop's folder
  position close   --position P.json --side a|b (--price KAS | --day-note N.json) (--t0 DAA | --next-grid)   the side's
                   close, at or after the option's day (before it the side sells its side, or both sign a close). With
                   the writer behind its reserve (O3b): its note asks the reserve the holder's gain (`reserve apply-note`
                   of the note's file, KpfResApplyLeftOptionBilateral); --called --side b --reserve R.json:
                   anyone's close of the writer's side behind a called reserve, before the day too
  position liquidate --position P.json --side a|b (--price KAS | --day-note N.json) (--t0 DAA | --next-grid)   by the
                   other side's key: the least step that restores the side, else the whole
  (A SIDE OF AN OPTION POSITION SOLD before its day, both margins in the position (docs/GOAL-COVERAGE.md, H1; a side
    facing a reserve, or behind one, is not: H3). `offer place --position P.json --price KAS [--gift KAS] [--to KEY]
    [--expiry DAA] [--dir DIR] --anchor A.json --registry R-tx.json` offers yours by a note, which additions leave
    standing and your own statement ends. `offer take --offer O.json --position P.json (--price KAS | --day-note N.json)
    [--delta KAS] --committee C.json --lib GENESIS-tx.json --registry R-tx.json`: the buyer signs alone, after it is
    shown each leg's day, strike and kind, whether it HOLDS or WROTE it, that its premium is paid and not owed again, both
    margins, how each side stands at --price against its line, and the price asked. Refused: a library or a registry
    whose genesis it did not read, a note of another option, a side below its line, an option whose day has come (--force
    for the last two). `position hand-over --side a|b --to KEY --price KAS [--partial FILE]`: the newcomer funds and signs
    first, the leaver last (`key sign --price KAS`). `position close --both --to-a KAS --to-b KAS [--partial FILE]`: both
    end it with no price, the last held to what it is paid. `position deposit --side a|b --amount KAS`: anyone adds coins
    (of a side facing a reserve too). `book --series S.json --dir DIR` lists the sides offered beside the orders)
  (--next-grid, with --node URL and in place of --t0, of an option position: the statement's time chosen from the
    node's DAA score, the present grid time where it leaves 50 DAA or more of the max delay, else the next, no earlier
    than the stater's own time; no feed's log, the price --price or the day note's. The command then waits for its
    lock time and sends. A lock time 120 DAA or less ahead of the node, of --t0 too, is waited for, not refused)
  statement answer --statement FILE [--day-note N.json] [--risk-script FILE]   of an option statement: a row, a price
                   at or after the day by the day note, or the end beside the companion (its copy --risk-script); `statement dispute`, `statement apply` and
                   `statement void` take an option statement's file as any; `show --object FILE` shows an option object
  executor run     --dir DIR --keys KEY ...   the loop keeps the option files of DIR: a statement judged (its end by R,
                   its rows by the day's rules, an ended price at a day note of DIR), disputed, answered, applied or
                   voided; with --jobs liquidate the other side liquidated by R before the day (a step where one
                   restores); with keep and the side's --key, the position closed at its day at a day note's price.
                   With --node URL and --committee R.json or --epoch-table T.json, a day note DIR lacks of a day that
                   has come is found on chain (the notes the day table's attests wrote, each held to its script) and
                   its file written to DIR, and a note's file given to DIR before its transaction landed is read once
                   the node shows the note standing. Before the day, with keep and the side's --key: coins added
                   (KpfBiDeposit) within T before D - T where a held option's exercised line lapses there and would
                   leave the side below its line; the holder's line written by a withdrawal of no amount where the
                   side is below its line at the line's rate (not the liquidation's) and the other line asks less;
                   with --withdraw-surplus, a writer's margin above its floor withdrawn (1 KAS at the least), each at
                   the newest grid reading moved against the side, from the grid time that leaves 50 DAA of the max
                   delay. With --jobs days (off unless named): a series' order of DIR ended at its expiry (cancelled
                   where the loop holds its owner's key, else refunded on a coin landed after the expiry); with
                   --committee R.json and --node, the committee rolled in the day's epoch where no day table of the day
                   stands by its middle (the funder pays the tables and their retire pays it back, DIR/rolled.jsonl);
                   three minutes after the day, a note not found on chain written where the members' posts reach the
                   quorum (1 KAS kept for good); a writer's order naming a reserve ended firm at its expiry, its reserve's
                   file in DIR. [--vol-log MARKET=FILE]   (O3c) with job take (on by default), a writer's order behind a
                   reserve that backs the other side of a position of the keys, below its value as `buy` reads it,
                   taken: a holder's order facing it placed 100 DAA before its rest's end, matched at it, within
                   --take-budget; with job keep, the owner's own writer's order such a taker would take ended firm, and
                   a written option's note of a reserve of the keys, or paying one of them, applied to the reserve
                   (KpfResApplyLeftOptionBilateral), the reserve's file in DIR
";

const ON_POSITION: [&str; 11] = ["position close", "position liquidate", "position deposit", "position withdraw", "position mark", "position hand-over", "position merge", "position exit", "leg net", "offer place", "offer take"];
const ON_STATEMENT: [&str; 7] = ["statement apply", "statement dispute", "statement answer", "statement lapse", "statement void", "statement dismiss", "statement kill"];

fn is_option_file(a: &Args, flag: &str) -> bool {
    a.get(flag).and_then(|p| read_json(p).ok()).is_some_and(|v| v.get("option").is_some())
}

/// Whether `--position` is the file of an option position (`next_grid::run` gives its `--next-grid` to `next_grid`).
pub(crate) fn of_option_position(a: &Args) -> bool {
    is_option_file(a, "position")
}

/// Whether `--order` is the file of an order of a series' book (`order place --series` keeps its series beside it).
fn is_series_order(a: &Args) -> bool {
    a.get("order").and_then(|p| read_json(p).ok()).is_some_and(|v| v.get("series").is_some())
}

/// The option family's answer to `cmd`: `None` where it is not one of its own (a series' flag) nor given an option
/// object's file.
pub fn route(cmd: &str, a: &Args) -> Option<R<()>> {
    match cmd {
        "order place" if a.has("series") => return Some(place_cmd(a).map(|_| ())),
        "order match" if a.has("series") => return Some(match_cmd(a)),
        "buy" | "sell" if a.has("series") => return Some(trade_cmd(a, cmd == "buy")),
        "book" if a.has("series") => return Some(book_cmd(a)),
        "position drop" => return Some(drop_cmd(a)),
        "order cancel" | "order refund" if a.has("series") || is_series_order(a) => return Some(cancel_cmd(a, cmd == "order cancel")),
        // (Step O3b: the note of a written option, applied to the writer's reserve.)
        "reserve apply-note" if a.get("note").and_then(|p| read_json(p).ok()).is_some_and(|v| v.get("option-note").is_some()) => return Some(written_note_apply_cmd(a)),
        _ => {}
    }
    if crate::args::FLAG_CHECK.with(|c| c.get()) {
        // (The help's flags of the option lines: `--line` and `--day-note` are the option family's alone.)
        return match cmd {
            "position withdraw" if a.has("line") => Some(withdraw_cmd(a)),
            "position close" if a.has("day-note") => Some(state_cmd(a, KIND_CLOSE)),
            "position exit" if a.has("day-note") => Some(crate::option_exit::exit_cmd(a)),
            "position liquidate" if a.has("day-note") => Some(state_cmd(a, KIND_LIQUIDATE)),
            "statement answer" if a.has("day-note") => Some(answer_cmd(a)),
            _ => None,
        };
    }
    if cmd == "show" && is_option_file(a, "object") {
        return Some(show_cmd(a));
    }
    // (O2: a merge of a position of options with a futures position or another of options, either file first.)
    if cmd == "position merge" && (is_option_file(a, "position") || is_option_file(a, "with")) {
        return Some(merge_cmd(a));
    }
    if ON_POSITION.contains(&cmd) && is_option_file(a, "position") {
        return Some(match cmd {
            "position withdraw" => withdraw_cmd(a),
            // (docs/GOAL-COVERAGE.md, H1: `side_cmds.rs`.)
            "position close" if a.has("both") => crate::side_cmds::option_close_both_cmd(a),
            "position deposit" => crate::side_cmds::option_deposit_cmd(a),
            "position hand-over" => crate::side_cmds::option_hand_over_cmd(a),
            "offer place" => crate::side_cmds::option_offer_place_cmd(a),
            "offer take" => crate::side_cmds::option_offer_take_cmd(a),
            "position close" => state_cmd(a, KIND_CLOSE),
            "position liquidate" => state_cmd(a, KIND_LIQUIDATE),
            "position exit" => crate::option_exit::exit_cmd(a),
            _ => Err(format!("REFUSED: `{cmd}` of an option position is not built at the command line (docs/DESIGN-OPTIONS.md, \"As built, O1\" and \"As built, O2\")")),
        });
    }
    if ON_STATEMENT.contains(&cmd) && is_option_file(a, "statement") {
        return Some(match cmd {
            "statement apply" => apply_cmd(a),
            "statement dispute" => dispute_cmd(a),
            "statement answer" => answer_cmd(a),
            "statement void" => void_cmd(a),
            _ => Err(format!("REFUSED: `{cmd}` of an option statement is not built at the command line (the builders are `bilateral_build`'s, as for any statement)")),
        });
    }
    None
}

pub(crate) fn opts(a: &Args, extra: &[&str]) -> R<Network> {
    only(a, extra)?;
    let said = a.get("network").unwrap_or("testnet-10");
    match Network::parse(said) {
        Ok(Network::Testnet10) => Ok(Network::Testnet10),
        Err(x) if a.has("submit") || a.has("node") => Err(format!("REFUSED: option positions are sent to testnet-10 alone, never to `{said}`: {x}")),
        Err(x) => Err(x.to_string()),
    }
}

pub(crate) fn word(side: i64) -> &'static str {
    if side == SIDE_A {
        "A"
    } else {
        "B"
    }
}

/// An option object of the file at `path`, its library and its file (and the file's text, `v`).
pub(crate) struct OLoaded {
    pub(crate) f: ObjFile,
    pub(crate) lib: [u8; 32],
    pub(crate) obj: OptionObj,
    pub(crate) v: Value,
}

pub(crate) fn oload(path: &str, node: &mut N, net: Network) -> R<OLoaded> {
    let v = read_json(path)?;
    let f = with_node_facts(ObjFile::from_json(&v).map_err(|x| format!("{path}: {x}"))?, node, net)?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).ok_or_else(|| format!("{path}: no `{k}`: not the file of an option object"));
    let obj = OptionObj::decode(&from_hex(text("option")?).map_err(e)?).map_err(|x| format!("{path}: {x}"))?;
    let lib = hex32(text("library")?).map_err(e)?;
    if pinned::kit().read(&f.redeem) != Some((lib, obj.hash())) {
        return Err(format!("{path}: the state in the file is not the one its script carries"));
    }
    Ok(OLoaded { f, lib, obj, v })
}

pub(crate) fn olive<T>(l: &OLoaded, s: T) -> OLive<T> {
    OLive { s, value: l.f.amount, id: (l.f.covenant_id != Default::default()).then_some(l.f.covenant_id), op: l.f.op, daa: l.f.daa.unwrap_or(0) }
}

/// What a transaction made that a later command takes as a file.
#[derive(Clone)]
pub(crate) enum OMade {
    Obj(usize, OptionObj),
    Order(usize, BilateralOrder, Series),
    Script(usize, &'static str),
    /// A ticket written again beside a statement through it: its file as `position exit` writes one.
    Note(usize, kpf_protocol::bilateral::BilateralOffer),
    /// An object of the 249 form's family (step O3a): a series' order naming a reserve (with its series), or the note
    /// an end writes to the holder's reserve, written as `reserve apply-note` and `order cancel` read them.
    Either(usize, kpf_protocol::either::EitherObj, Option<Series>),
    /// The note an end of the cell b writes to the writer's reserve (step O3b): a note of this family whose root is the
    /// option leg's chain, the leg kept beside it (`option-leg`), which `reserve apply-note` applies by
    /// `KpfResApplyLeftOptionBilateral`.
    WrittenNote(usize, kpf_protocol::either::EitherNote, kpf_protocol::options::Leg),
}

/// A written option's note's 144 bytes in its file: its reserve, its root, its side, its payee, its key, what it asks.
pub(crate) fn written_note_bytes(n: &kpf_protocol::either::EitherNote) -> Vec<u8> {
    [&n.sid[..], &n.root, &kpf_protocol::state::sm8(n.side), &n.payee, &n.key, &kpf_protocol::state::sm8(n.asked)].concat()
}

/// The note of a written option of the file at `path` (`OMade::WrittenNote`): the note and its leg, held to the state
/// its script carries and to its root.
pub(crate) fn written_note_at(path: &str, node: &mut N, net: Network) -> R<(ObjFile, [u8; 32], kpf_protocol::either::EitherNote, kpf_protocol::options::Leg)> {
    let v = read_json(path)?;
    let f = with_node_facts(ObjFile::from_json(&v).map_err(|x| format!("{path}: {x}"))?, node, net)?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).ok_or_else(|| format!("{path}: no `{k}`: not the file of a written option's note"));
    let b = from_hex(text("option-note")?).map_err(e)?;
    if b.len() != 144 {
        return Err(format!("{path}: a note is 144 bytes"));
    }
    let k = |at: usize| -> [u8; 32] { b[at..at + 32].try_into().expect("32") };
    let n = kpf_protocol::either::EitherNote { sid: k(0), root: k(32), side: kpf_protocol::state::int8(&b[64..72]), payee: k(72), key: k(104), asked: kpf_protocol::state::int8(&b[136..144]) };
    let leg = os::leg_read(&from_hex(text("option-leg")?).map_err(e)?).ok_or_else(|| format!("{path}: no option leg"))?;
    let lib = hex32(text("library")?).map_err(e)?;
    if pinned::kit().read(&f.redeem) != Some((lib, n.hash())) || n.root != kpf_protocol::committee::blake2b(&[&[0u8; 32][..], &leg.bytes()].concat()) {
        return Err(format!("{path}: the note in the file is not the one its script carries, or its leg not its root's"));
    }
    Ok((f, lib, n, leg))
}

/// `reserve apply-note` of a written option's note (step O3b, decision 102): `KpfResApplyLeftOptionBilateral` with the
/// writer's reserve (`--reserve`): the option out of its row, its floor paid at once, the rest of what the note asks paid
/// whole or a claim (the reserve called).
fn written_note_apply_cmd(a: &Args) -> R<()> {
    use kpf_protocol::either::EitherObj;
    let net = opts(a, &["note", "reserve", "script"])?;
    let mut node = connect(a)?;
    let (f, lib, n, leg) = written_note_at(a.need("note")?, &mut node, net)?;
    let (gr, r, seed) = crate::either_cmds::reserve_at(a.need("reserve")?, &mut node, net)?;
    if r.sid != n.sid || gr.lib != lib {
        return Err("REFUSED: the note is of another reserve, or another library".into());
    }
    let script = script_in(a, &lib, "KpfResApplyLeftOptionBilateral", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let note = OLive { s: n, value: f.amount, id: (f.covenant_id != Default::default()).then_some(f.covenant_id), op: f.op, daa: f.daa.unwrap_or(0) };
    let (b, ap) = ob::apply_written_tx(&lib, &gr.live(r), &note, &leg, &script, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|w| format!("REFUSED: {w}"))?;
    println!("the written {} leaves the reserve: {} KAS paid to the holder's key{}; the reserve holds {} KAS, its floors {} KAS", if leg.is_call() { "call" } else { "put" }, fmt_kas(ap.paid as i128), if let Some((c, _)) = &ap.claim { format!(", {} KAS a claim (the reserve CALLED: its positions are closed by anyone, `position close --called`)", fmt_kas(c.asked as i128)) } else { String::new() }, fmt_kas(ap.reserve.held as i128), fmt_kas(ap.reserve.floors() as i128));
    let sg = b.sign(&keys).map_err(e)?;
    let at = |h: &[u8; 32]| sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&lib, h));
    let mut made = vec![OMade::Either(0, EitherObj::Reserve { r: ap.reserve, seed }, None), OMade::Script(1, "KpfResApplyLeftOptionBilateral")];
    if let Some((c, _)) = ap.claim {
        made.push(OMade::Either(at(&c.hash()).ok_or("the claim")?, EitherObj::Note { n: c, legs: vec![], fees: vec![] }, None));
    }
    sent(a, "reserve apply-note", &sg, net, &mut node, &lib, &made).map(|_| ())
}

/// The statement script of an option position: `KpfBiStateOptionBehind` with the holder behind its reserve (O3a).
pub(crate) fn state_name(p: &OptionBilateral) -> &'static str {
    if p.behind() {
        "KpfBiStateOptionBehind"
    } else {
        "KpfBiStateOption"
    }
}

/// The part of it that states `s` (docs/DESIGN-SPLIT.md).
pub(crate) fn state_script(p: &OptionBilateral, s: &kpf_protocol::option_stmt::Stated) -> &'static str {
    kpf_protocol::split::state_part(state_name(p), s.st.kind, &s.tk.said(), false, p.writer_behind())
}

/// The files of what `tx` made, in `dir`: their paths, in the order of `made`.
pub(crate) fn write_made(tx: &kaspa_consensus_core::tx::Transaction, made: &[OMade], lib: &[u8; 32], net: Network, dir: &std::path::Path) -> R<Vec<String>> {
    crate::files::write_named(dir, made_files(tx, made, lib, net)?)
}

/// The files `write_made` writes, each its name and its contents (decision 120: kept in a send's record before it is
/// sent).
pub(crate) fn made_files(tx: &kaspa_consensus_core::tx::Transaction, made: &[OMade], lib: &[u8; 32], net: Network) -> R<Vec<(String, Value)>> {
    let tag: String = tx.id().to_string().chars().take(8).collect();
    let mut files = vec![];
    for m in made {
        let (i, name, v) = match m {
            OMade::Note(i, n) => {
                files.extend(crate::bilateral_cmds::bilateral_files(tx, &[crate::bilateral_cmds::Made2::Obj(*i, BilateralObj::Offer(*n), None)], lib, net)?);
                continue;
            }
            OMade::Obj(i, o) => {
                let mut v = file_of(tx.id(), None, tx, *i, pinned::kit().object(lib, &o.hash()), net);
                v["kind"] = Value::from(o.kind());
                v["option"] = Value::from(to_hex(&o.encode()));
                v["library"] = Value::from(to_hex(lib));
                v["state"] = Value::from(format!("{o:?}"));
                v["by"] = Value::from(copies_spent(tx));
                (*i, o.kind().replace(' ', "-"), v)
            }
            OMade::Order(i, o, s) => {
                let ob = BilateralObj::Order(*o);
                let mut v = file_of(tx.id(), None, tx, *i, pinned::kit().object(lib, &ob.hash()), net);
                v["kind"] = Value::from("series order");
                v["bilateral"] = Value::from(to_hex(&ob.encode()));
                v["series"] = Value::from(to_hex(&s.bytes()));
                v["library"] = Value::from(to_hex(lib));
                v["state"] = Value::from(format!("{o:?}"));
                v["by"] = Value::from(copies_spent(tx));
                (*i, "series-order".to_string(), v)
            }
            OMade::Either(i, x, s) => {
                let ob = BilateralObj::Either(x.clone());
                let mut v = file_of(tx.id(), None, tx, *i, pinned::kit().object(lib, &ob.hash()), net);
                v["kind"] = Value::from(ob.kind());
                v["bilateral"] = Value::from(to_hex(&ob.encode()));
                v["library"] = Value::from(to_hex(lib));
                v["state"] = Value::from(format!("{ob:?}"));
                v["by"] = Value::from(copies_spent(tx));
                crate::either_cmds::file_fields(x, &mut v);
                let mut name = ob.kind().replace(' ', "-");
                if let Some(s) = s {
                    v["series"] = Value::from(to_hex(&s.bytes()));
                    name = "series-order-behind".to_string();
                }
                (*i, name, v)
            }
            OMade::WrittenNote(i, n, leg) => {
                let mut v = file_of(tx.id(), None, tx, *i, pinned::kit().object(lib, &n.hash()), net);
                v["kind"] = Value::from("written option's note");
                v["option-note"] = Value::from(to_hex(&written_note_bytes(n)));
                v["option-leg"] = Value::from(to_hex(&leg.bytes()));
                v["library"] = Value::from(to_hex(lib));
                v["sid"] = Value::from(to_hex(&n.sid));
                v["key"] = Value::from(to_hex(&n.key));
                v["asked"] = Value::from(n.asked);
                v["by"] = Value::from(copies_spent(tx));
                (*i, "written-note".to_string(), v)
            }
            OMade::Script(i, n) => {
                let n = &kpf_protocol::split::written(tx, *i, n);
                let mut v = file_of(tx.id(), None, tx, *i, tb::code_of(n).map_err(e)?.to_vec(), net);
                v["kind"] = Value::from("library script");
                v["script"] = Value::from(*n);
                v["library"] = Value::from(to_hex(lib));
                (*i, format!("script-{n}"), v)
            }
        };
        files.push((format!("{tag}-out{i}-{name}.json"), v));
    }
    Ok(files)
}

/// How far ahead of the node's DAA score a transaction's lock may be for the tool to wait for it before it sends, DAA:
/// the next grid time from any moment (a step of 100, and the one DAA after a lock time), and a little more. Further
/// ahead it is refused, as built (`ocmds::lock_verdict`).
pub(crate) const LOCK_WAIT_DAA: u64 = 120;

/// The DAA to wait for a transaction usable from `from` at the node's `now` before it is sent: none where it is usable
/// now, or where it is more than `LOCK_WAIT_DAA` ahead (refused then, said).
pub(crate) fn lock_wait(from: u64, now: u64) -> Option<u64> {
    (from > now && from - now <= LOCK_WAIT_DAA).then(|| from - now)
}

/// With `--submit` and a node, waits for the lock of `sg` (its lock time, a statement's `t0`; an input's age) where it is
/// `LOCK_WAIT_DAA` or less ahead (live run 44, its seventh finding: a close of a grid time two steps ahead was refused 5
/// s before its lock time, "usable from ..."; live run 43's waited for it). Where the node does not pass it in time, the
/// send is refused as before.
fn wait_lock(a: &Args, sg: &OSigned, node: &mut N) -> R<()> {
    let Some(n) = node.as_mut().filter(|_| a.has("submit")) else { return Ok(()) };
    let Some((from, why)) = crate::ocmds::usable_from(&sg.tx, &sg.entries) else { return Ok(()) };
    let now = n.check_network()?;
    let Some(k) = lock_wait(from, now) else { return Ok(()) };
    let bound = std::time::Duration::from_secs(k.div_ceil(10) + 10);
    println!("usable from DAA {from} ({why}), {k} DAA after the node's {now} (about {:.1} s): waited for, {} s at the most, then sent", k as f64 / 10.0, bound.as_secs());
    if let Some(d) = n.wait_daa(bound, &mut |d| d >= from)? {
        println!("the node is at DAA {d}");
    }
    Ok(())
}

/// Verifies, prints and (with `--submit`) sends the signed transaction, then writes the files of what it made.
pub(crate) fn sent(a: &Args, title: &str, sg: &OSigned, net: Network, node: &mut N, lib: &[u8; 32], made: &[OMade]) -> R<Vec<String>> {
    if !kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok() {
        return finish_signed(a, title, sg, net, node, false).map(|_| vec![]);
    }
    let submit = a.has("submit");
    wait_lock(a, sg, node)?;
    if submit && !a.has("no-save") {
        crate::sending::plan(&sg.tx, &out_dir(a, false), made_files(&sg.tx, made, lib, net)?);
    }
    let r = finish_signed(a, title, sg, net, node, submit);
    let mut paths = vec![];
    if !a.has("no-save") {
        paths = write_made(&sg.tx, made, lib, net, &out_dir(a, !(submit && r.is_ok())))?;
    }
    r.map(|_| paths)
}

fn series_of(a: &Args) -> R<Series> {
    crate::series_cmds::series_from(a.need("series")?)
}

/// An order of a series of the file at `path`, naming a reserve or not (step O3a: a holder's order naming its reserve is
/// an order of the 249 form's family): the order and the series its file says, held to its hash.
fn series_order_any(path: &str, node: &mut N, net: Network) -> R<(crate::bilateral_cmds::Loaded, kpf_protocol::either::EitherOrder, Series)> {
    let l = load(path, node, net)?;
    let o = match l.obj.clone() {
        BilateralObj::Order(o) => kpf_protocol::either::EitherOrder::of_side(&o),
        BilateralObj::Either(kpf_protocol::either::EitherObj::Order(o)) => o,
        x => return Err(format!("{path} is an {}, not an order", x.kind())),
    };
    let s = l.v.get("series").and_then(Value::as_str).and_then(|h| from_hex(h).ok()).and_then(|b| Series::from_bytes(&b).ok()).ok_or_else(|| format!("{path}: no `series`: not an order of a series' book"))?;
    if s.hash() != o.tpl {
        return Err(format!("{path}: the series is not the order's"));
    }
    Ok((l, o, s))
}

/// An order of a series of the file at `path`: the bilateral order and the series its file says, held to its hash.
fn series_order_at(path: &str, node: &mut N, net: Network) -> R<(crate::bilateral_cmds::Loaded, BilateralOrder, Series)> {
    let l = load(path, node, net)?;
    let BilateralObj::Order(o) = l.obj.clone() else { return Err(format!("{path} is an {}, not an order", l.obj.kind())) };
    let s = l.v.get("series").and_then(Value::as_str).and_then(|h| from_hex(h).ok()).and_then(|b| Series::from_bytes(&b).ok()).ok_or_else(|| format!("{path}: no `series`: not an order of a series' book"))?;
    if s.hash() != o.tpl {
        return Err(format!("{path}: the series is not the order's"));
    }
    Ok((l, o, s))
}

/// `order place --series`: an order of a series' book, as `order place` places a market's, its template the series'
/// hash and its payload the series (`kpf-series-1`). Refused: a fee; no expiry, or one later than the series' day less a
/// statement's life (2.2); a series not of its market's terms; a writer's order below its line at a price of the market
/// given to it, unless `--force` (`writer_guard`). The holder's cap is 1,500 bp of N_s by default (2.4, 5).
fn place_cmd(a: &Args) -> R<Option<String>> {
    let net = opts(a, &["series", "market", "direction", "units", "price", "margin", "counter-margin-bps", "margin-cap-bps", "tip", "min-fill", "expiry", "anchor", "registry", "registry-unchecked", "market-unchecked", "lib", "lib-unchecked", "script", "small", "market-only", "price-file", "feed-log", "force", "reserve", "takes-behind"])?;
    let s = series_of(a)?;
    s.check().map_err(|w| format!("REFUSED: {w}"))?;
    // (S16: a series stands only on a market of a committee that writes day tables; no script tells a committee's
    // version from its id, so the tool refuses any other, whose day could never be proved.)
    if crate::ccmds::market_writes_days(a.need("market")?).ok().flatten() != Some(true) {
        return Err("REFUSED: the market's committee writes no day tables, or its file does not say so (`committee create --days`): a series of it could never prove its day (docs/DESIGN-OPTIONS.md 2.2, S16)".into());
    }
    market_for_money(a)?;
    let mut node = connect(a)?;
    let (t, market, committee, scale, price_max) = crate::ccmds::market_parts(a.need("market")?)?;
    if (t, market, committee, scale, price_max) != (s.terms.t, s.terms.market, s.terms.committee, s.terms.scale, s.terms.price_max) {
        return Err("REFUSED: the series' terms are not those of --market".into());
    }
    let side_way = match a.need("direction")? {
        "long" => LONG,
        "short" => SHORT,
        w => return Err(format!("--direction is long (the holder) or short (the writer), not `{w}`")),
    };
    let life = kpf_protocol::options::statement_life(s.terms.t.late_daa, s.terms.dispute_period);
    let expiry = int_or(a, "expiry", 0)?;
    if expiry <= 0 || expiry > s.day - life {
        return Err(format!("REFUSED: an order of a series expires before its day less a statement's life, at DAA {} at the latest (--expiry DAA): a stale order matched after the day is its owner's loss (docs/DESIGN-OPTIONS.md 2.2, S4)", s.day - life));
    }
    if a.has("daa") || node.is_some() {
        let n = now(a, &mut node)? as i64;
        if expiry <= n {
            return Err(format!("REFUSED: the expiry {expiry} is not after the present {n}"));
        }
    }
    let left = parse_amount(a.need("units")?, scale)?;
    let (margin, tip) = (price(a, "margin")?, if a.has("tip") { price(a, "tip")? } else { 0 });
    let cap = if side_way == LONG { int_or(a, "margin-cap-bps", HOLDER_CAP_BPS)? } else { int_or(a, "margin-cap-bps", 0)? };
    let marked = !a.has("market-only");
    // (Step O3b, decision 104: a holder's order faces a writer behind its reserve only where it says so, `--takes-behind`
    // (direction 21, 31 marked), as a futures order may; else a writer in the position alone.)
    let way = BilateralOrder::way_facing(side_way, marked, a.has("takes-behind") && side_way == LONG);
    let least = if a.has("min-fill") { parse_amount(a.need("min-fill")?, scale)? } else { 1 };
    let lib = crate::partial::lib_or_anchors(a)?;
    let anchor = anchor_bilateral_of(a, &lib, &mut node, net)?;
    let script = script_in(a, &lib, "KpfOrderPlace", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let o = BilateralOrder { tpl: s.hash(), owner: fk, direction: way, left, price: price(a, "price")?, margin, tip, counter_margin: int_or(a, "counter-margin-bps", 0)?, margin_cap: cap, min_fill: least, expiry, fee: 0, first: 0, seed: fresh_seed() };
    o.check().map_err(e)?;
    if let Some(rpath) = a.get("reserve") {
        return place_behind_cmd(a, net, &mut node, rpath, &s, o, &lib, &anchor, &keys, &fu);
    }
    println!("{}", crate::nprice_cmds::order_words_read(a, &mut node, net, s.terms.t.quiet_daa, Some(&lib), &s.terms.committee, &s.terms.market));
    if side_way == LONG {
        let p = s.premium(left, o.price) as i64;
        if margin < p {
            return Err(format!("REFUSED: the holder's margin holds its premium, {} KAS at {} KAS a unit: a match takes it out whole (docs/DESIGN-OPTIONS.md 2.4, 2)", fmt_kas(p as i128), fmt_kas(o.price as i128)));
        }
        println!("the holder's order: its premium, {} KAS for all its units at its limit, moves to the writer's margin at the match; its cap of {} bp of N_s is the most it is held to as the base of every bond on the position (docs/DESIGN-OPTIONS.md 2.4, 5)", fmt_kas(p as i128), cap);
    } else {
        println!("the writer's order: the premium comes into its margin at the match; its margin before it holds at least what the holder asks of N_s (the maintenance's rate where it asks nothing), and it keeps the maintenance's rate of what it wrote (W) in every withdrawal until the day (docs/DESIGN-OPTIONS.md 2.4, 2.6)");
        writer_guard(a, &s, &o)?;
    }
    println!("a {} of the series: strike {} KAS, day DAA {} (its market's hour {}); European, settled in KAS at the committee's day note of that day; no exercise before it", if s.is_call() { "call" } else { "put" }, fmt_kas(s.strike as i128), s.day, s.hour());
    let mut b = tb::bilateral_place(&lib, &anchor, &script, &o, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    b.tx.payload = s.payload();
    let sg = b.sign(&keys).map_err(e)?;
    let files = sent(a, "order place --series", &sg, net, &mut node, &lib, &[OMade::Order(0, o, s), OMade::Script(1, "KpfOrderPlace")])?;
    Ok(files.into_iter().next())
}

/// `order place --series --reserve R.json --direction long` (step O3a, docs/DESIGN-OPTIONS.md 4.2): the holder's order
/// naming its own reserve (the tool names only the order owner's: a reserve named is not read by the match, and a payoff
/// paid into another's reserve is its holder's loss). Its margin holds the premium of its units at its limit and a least
/// of 1 KAS a match, which the position holds for the side behind; it shows the series whole at its placement, as every
/// order naming a reserve. A writer's order naming a reserve (O3b) is not built.
#[allow(clippy::too_many_arguments)]
fn place_behind_cmd(a: &Args, net: Network, node: &mut N, rpath: &str, s: &Series, o: BilateralOrder, lib: &[u8; 32], anchor: &kpf_protocol::thin_build::Anchor, keys: &kpf_protocol::tx::KeySet, fu: &[kpf_protocol::tx::KeyUtxo]) -> R<Option<String>> {
    use kpf_protocol::either::{EitherObj, EitherOrder, BEHIND_LEAST};
    if o.side_way() != LONG {
        return place_writer_cmd(a, net, node, rpath, s, o, lib, anchor, keys, fu);
    }
    let (_, r, _) = crate::either_cmds::reserve_at(rpath, node, net)?;
    if r.owner != o.owner {
        return Err(format!("REFUSED: {rpath} is not the order owner's reserve: the tool names only the owner's own (a payoff paid into another's reserve is the holder's loss, docs/DESIGN-OPTIONS.md 4.2)"));
    }
    let p = s.premium(o.left, o.price) as i64;
    if o.margin < p + BEHIND_LEAST {
        return Err(format!("REFUSED: the holder's margin holds its premium, {} KAS at {} KAS a unit, and a least of 1 KAS a match, which the position holds for the side behind: --margin {} or more (docs/DESIGN-OPTIONS.md 4.2)", fmt_kas(p as i128), fmt_kas(o.price as i128), fmt_kas((p + BEHIND_LEAST) as i128)));
    }
    let eo = EitherOrder { sid: r.sid, ..EitherOrder::of_side(&o) };
    eo.check().map_err(e)?;
    println!("the holder's order behind its reserve {}: its premium, {} KAS for all its units at its limit, and a least of 1 KAS a match come out of the order's own coins at the match; the reserve is not spent, owes nothing and risks nothing; the payoff comes into it at the end by a note of no legs. It is never liquidated, takes nothing out before the end, and its option's gain stays in the writer's margin until then (docs/DESIGN-OPTIONS.md 4.2)", &to_hex(&r.sid)[..16], fmt_kas(p as i128));
    println!("a {} of the series: strike {} KAS, day DAA {} (its market's hour {}); European, settled in KAS at the committee's day note of that day; no exercise before it", if s.is_call() { "call" } else { "put" }, fmt_kas(s.strike as i128), s.day, s.hour());
    let script = script_in(a, lib, "KpfOrderPlace", node, net)?;
    let fk = o.owner;
    let mut b = kpf_protocol::either_build::place_behind(lib, anchor, &script, &eo, &s.bytes(), Payer { funds: fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    b.tx.payload = s.payload();
    let sg = b.sign(keys).map_err(e)?;
    let files = sent(a, "order place --series --reserve", &sg, net, node, lib, &[OMade::Either(0, EitherObj::Order(eo), Some(*s)), OMade::Script(1, "KpfOrderPlace")])?;
    Ok(files.into_iter().next())
}

/// `order place --series --reserve R.json --direction short` (step O3b, docs/DESIGN-OPTIONS.md 4.3): the writer's order
/// naming its own reserve, which takes the option's row at the match (`KpfResTakeOption`): a call a short row of its
/// units at K, a put a long row at K, its floor and gate at K and the premium of a call (K of a put), the premium into the
/// reserve. Its margin is a least of 1 KAS a match; it asks the holder the maintenance at the most and stays takeable a
/// minute after its rest (the exposure rule: its expiry at its landing and 1,200 DAA at the least), firm until then.
#[allow(clippy::too_many_arguments)]
fn place_writer_cmd(a: &Args, net: Network, node: &mut N, rpath: &str, s: &Series, o: BilateralOrder, lib: &[u8; 32], anchor: &kpf_protocol::thin_build::Anchor, keys: &kpf_protocol::tx::KeySet, fu: &[kpf_protocol::tx::KeyUtxo]) -> R<Option<String>> {
    use kpf_protocol::either::{EitherObj, EitherOrder, BEHIND_LEAST, OPEN_DAA, REST_DAA};
    let (_, r, _) = crate::either_cmds::reserve_at(rpath, node, net)?;
    if r.owner != o.owner {
        return Err(format!("REFUSED: {rpath} is not the order owner's reserve: a writer's order names its owner's own reserve, whose take spends it with the owner's leave (docs/DESIGN-OPTIONS.md 4.3)"));
    }
    if o.margin < BEHIND_LEAST {
        return Err("REFUSED: a writer's order behind its reserve brings a least of 1 KAS a match, which the position holds for it: --margin 1 or more (one a match it may make)".into());
    }
    let eo = EitherOrder { sid: r.sid, ..EitherOrder::of_side(&o) };
    eo.check().map_err(e)?;
    if eo.counter_margin > kpf_protocol::either::counter_margin_cap(&s.terms.t) {
        return Err(format!("REFUSED: an order behind a reserve asks the holder the maintenance at the most, {} basis points, which every order standing on the book accepts (the exposure rule)", s.terms.t.mmr_bps));
    }
    if a.has("daa") || node.is_some() {
        let n = now(a, node)? as i64;
        if o.expiry < n + REST_DAA + OPEN_DAA {
            return Err(format!("REFUSED: a writer's order behind its reserve stays takeable a minute after its rest of a minute: its expiry is DAA {} at the least (now {n}), and before the day less a statement's life", n + REST_DAA + OPEN_DAA));
        }
    }
    let leg = s.leg(o.left, o.price);
    let p = s.premium(o.left, o.price) as i64;
    match kpf_protocol::option_behind::written_row(&r, &leg).ok_or("the reserve has no row for the series: four rows of markets and series at the most".to_string()).and_then(|row| kpf_protocol::option_behind::take_written(&r, &leg, row, p).map_err(|w| w.to_string())) {
        Ok(after) => println!("its reserve takes the {} as it stands: it holds {} KAS with the premium, its floors {} KAS after it", if s.is_call() { "call" } else { "put" }, fmt_kas(after.held as i128), fmt_kas(after.floors() as i128)),
        Err(w) => println!("WARNING: its reserve does not take the whole order as it stands ({w}): a match of fewer units, or coins added to the reserve, may"),
    }
    println!("the writer's order behind its reserve {}: the {} is a {} row of its units at K {} KAS in the reserve, the premium of {} KAS at its limit comes into it, its floor 5 % of {} and its gate count it there; the built withdrawal keeps {} what the option can owe at the most. The order stands a minute in the clear before any take, open to anyone, and is firm a minute after that (its end shows the reserve: `order cancel`). Anyone takes it first: a premium below the option's value moves the reserve's capital to whoever takes it (docs/DESIGN-OPTIONS.md 4.3)", &to_hex(&r.sid)[..16], if s.is_call() { "call" } else { "put" }, if s.is_call() { "short" } else { "long" }, fmt_kas(s.strike as i128), fmt_kas(p as i128), if s.is_call() { "K and the premium" } else { "K" }, if s.is_call() { "the limit less K of each unit," } else { "K of each unit," });
    let script = script_in(a, lib, "KpfOrderPlace", node, net)?;
    let fk = o.owner;
    let mut b = kpf_protocol::either_build::place_behind(lib, anchor, &script, &eo, &s.bytes(), Payer { funds: fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    b.tx.payload = s.payload();
    let sg = b.sign(keys).map_err(e)?;
    let files = sent(a, "order place --series --reserve (the writer)", &sg, net, node, lib, &[OMade::Either(0, EitherObj::Order(eo), Some(*s)), OMade::Script(1, "KpfOrderPlace")])?;
    Ok(files.into_iter().next())
}

/// `order match --series` of a writer's order naming its reserve (step O3b, docs/DESIGN-OPTIONS.md 4.3), `--reserve` the
/// writer's reserve's file: matched with a holder's order that faces a reserve (`--takes-behind`) by
/// `KpfOrderMatchBehindOption.write` beside `KpfResTakeOption.take`, the premium into the reserve, the holder in the
/// position. The position is of 249 bytes; the reserve's file is written again.
fn match_written_cmd(a: &Args, net: Network, node: &mut N, s: &Series) -> R<()> {
    use kpf_protocol::either::{EitherObj, EitherRest};
    let (ll, l, ls) = series_order_any(a.need("long")?, node, net)?;
    let (sl, r, ss) = series_order_any(a.need("short")?, node, net)?;
    if ls != *s || ss != *s || sl.lib != ll.lib {
        return Err("the two orders are not of --series, or not of one library".into());
    }
    let rpath = a.get("reserve").ok_or("give --reserve R.json, the writer's reserve its order names: its take spends it")?;
    let (gr, res, seed) = crate::either_cmds::reserve_at(rpath, node, net)?;
    if res.sid != r.sid {
        return Err(format!("REFUSED: {rpath} is not the reserve the writer's order names"));
    }
    let n = if a.has("units") { parse_amount(a.need("units")?, s.terms.scale)? } else { l.left.min(r.left) };
    let first = [kpf_protocol::bilateral::first_landing(l.first, ll.f.known_daa()? as i64), kpf_protocol::bilateral::first_landing(r.first, sl.f.known_daa()? as i64)];
    let x = kpf_protocol::bilateral::match_price(l.price, r.price, first);
    let leg = s.leg(n, x);
    let row = kpf_protocol::option_behind::written_row(&res, &leg).ok_or("REFUSED: the writer's reserve has no row for the series (four rows of markets and series at the most)")?;
    let take = crate::bilateral_cmds::script_in_as(a, &ll.lib, "KpfResTakeOption", "take-script", node, net)?;
    let (fk, keys, fu) = funding(a, net, node)?;
    let (long, short) = (OLive { daa: ll.f.known_daa()?, ..live(&ll, l) }, OLive { daa: sl.f.known_daa()?, ..live(&sl, r) });
    let reserve = OLive { daa: gr.f.daa.unwrap_or(0), ..gr.live(res) };
    let w = ob::Writer { reserve: &reserve, seed, row, take: &take };
    let script = script_in(a, &ll.lib, "KpfOrderMatchWrittenOption", node, net)?;
    let (b, m) = ob::option_match_written_tx(&ll.lib, s, &long, &short, &script, &w, n, x, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|w| format!("REFUSED: {w}"))?;
    let p = &m.position;
    println!("matched: {} units of the {} at a premium of {} KAS a unit: {} KAS out of the holder's order into the writer's reserve {}, which takes the option's row {row} (its floors {} KAS); A (the holder) in the position with {} KAS; the base of every bond {} KAS", n as f64 / s.terms.scale as f64, if s.is_call() { "call" } else { "put" }, fmt_kas(x as i128), fmt_kas(m.premium as i128), &to_hex(&p.sid_b)[..16], fmt_kas(m.reserve.floors() as i128), fmt_kas(p.x.a_margin as i128), fmt_kas(p.base as i128));
    let sg = b.sign(&keys).map_err(e)?;
    let at_of = |h: &[u8; 32]| sg.tx.outputs.iter().position(|x| x.script_public_key == kpf_protocol::thin_build::hash_spk(&ll.lib, h));
    let mut made = vec![OMade::Obj(at_of(&p.hash()).unwrap_or(1), OptionObj::Position(p.clone())), OMade::Either(at_of(&m.reserve.hash()).unwrap_or(0), EitherObj::Reserve { r: m.reserve, seed }, None)];
    if let EitherRest::Order(o, _) = m.long {
        match o.in_position() {
            Some(bo) => made.push(OMade::Order(at_of(&o.hash()).unwrap_or(3), bo, *s)),
            None => made.push(OMade::Either(at_of(&o.hash()).unwrap_or(3), EitherObj::Order(o), Some(*s))),
        }
    }
    if let EitherRest::Order(o, _) = m.short {
        made.push(OMade::Either(at_of(&o.hash()).unwrap_or(5), EitherObj::Order(o), Some(*s)));
    }
    made.push(OMade::Script(2, "KpfOrderMatchBehindOption"));
    made.push(OMade::Script(4, "KpfResTakeOption"));
    sent(a, "order match --series (the writer behind its reserve)", &sg, net, node, &ll.lib, &made).map(|_| ())
}
/// A writer at a price of its market (`writer_at`): side B's due there and its line R at the liquidation's rate, what the
/// option is worth exercised there, the premium, and the least margin before the premium that stands there: R's
/// (`least_r`), and the greater of that and the maintenance's rate of N_s that a match asks where the holder asks
/// nothing (`least`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WriterAt {
    pub(crate) due: i64,
    pub(crate) line: i64,
    pub(crate) worth: i64,
    pub(crate) premium: i64,
    pub(crate) least_r: i64,
    pub(crate) least: i64,
}

/// The writer of `n` units of the series `s` at the premium `x` a unit, `margin` its share before the premium, as the
/// position a match writes holds it at the market's price `p` before the day (live run 44, its first finding: a call
/// written in the money at the least the match asks, the maintenance's rate of N_s, stood below its line at once and was
/// liquidated in the loop's first round): side B of a position of the one option leg, its margin and the premium in
/// (B's due is the same whatever A brings, `Position::due`), R at the liquidation's rate as the companion counts it
/// (`Position::line`). Its due is its margin and premium less what the option is worth exercised at `p`, so the least
/// margin that stands is R and that worth, less the premium.
pub(crate) fn writer_at(s: &Series, n: i64, x: i64, margin: i64, p: i64) -> R<WriterAt> {
    use kpf_protocol::options::{writer_least, Position, Terms};
    let premium = i64::try_from(s.premium(n, x)).map_err(e)?;
    let leg = s.leg(n, x);
    let m = Position { t: Terms::of(&s.terms), legs: vec![leg], a_margin: 0, b_margin: margin + premium, a_ask: 0, b_ask: 0, base: 0 };
    let prices = [p];
    let line = m.line(SIDE_B, &prices, 0, m.t.liq_rate()).map_err(e)?;
    let worth = i64::try_from(leg.exercised(p)).map_err(e)?;
    let least_r = (line + worth - premium).max(0);
    let least = least_r.max(writer_least(i64::try_from(s.notional(n, x)).map_err(e)?, 0, m.t.mmr_bps));
    Ok(WriterAt { due: m.due(SIDE_B, &prices), line, worth, premium, least_r, least })
}

/// A price of the market the writer's guard reads, with what it is: `--price-file FILE` (a file of one price, as `book`
/// reads its index) or `--feed-log FILE` (the feed's newest reading, `tools/feed --tick`); none where neither is given.
fn market_price(a: &Args) -> R<Option<(i64, String)>> {
    match (a.get("price-file"), a.get("feed-log")) {
        (Some(_), Some(_)) => Err("--price-file or --feed-log: one price of the market, not both".into()),
        (Some(f), None) => {
            let mut pa = Args::default();
            pa.set("price-file", f);
            let p = crate::reserve_cmds::index_of(&pa)?.ok_or_else(|| format!("{f}: no price"))?;
            Ok(Some((p, format!("the price of {f}"))))
        }
        (None, Some(f)) => {
            let text = std::fs::read_to_string(f).map_err(|x| format!("--feed-log {f}: {x}"))?;
            let (tick, p) = text.lines().rev().take(200).find_map(crate::next_grid::reading_of).ok_or_else(|| format!("--feed-log {f} has no reading that says a grid time (`tools/feed --tick`)"))?;
            Ok(Some((p, format!("the feed's newest reading, of DAA {tick}"))))
        }
        (None, None) => Ok(None),
    }
}

/// The writer's guard of `order place --series --direction short` and `sell --series` (`writer_at`): where a price of the
/// market is given, refused where the writer's due there, at the premium of its own limit (a match at a better one only
/// adds to it), is below its line, said with the least margin that stands at that price; `--force` sends it, said. With no
/// price given, one WARNING line. The match's script reads no price and is not changed.
fn writer_guard(a: &Args, s: &Series, o: &BilateralOrder) -> R<()> {
    let Some((p, what)) = market_price(a)? else {
        println!("WARNING: the writer's margin is not held to R, the line a liquidation reads (no price of the market is given: --price-file FILE or --feed-log FILE); a match asks the maintenance's rate of N_s alone, at which a call written in the money stands below its line at once (docs/LIVE-44.md, its first finding)");
        return Ok(());
    };
    let w = writer_at(s, o.left, o.price, o.margin, p)?;
    let said = format!("at {} KAS ({what}) the writer's due is {} KAS (its margin {} KAS and the premium {} KAS at its limit, less {} KAS the option is worth exercised there) against R of {} KAS at the liquidation's rate; the least margin that stands at that price is {} KAS", fmt_kas(p as i128), fmt_kas(w.due as i128), fmt_kas(o.margin as i128), fmt_kas(w.premium as i128), fmt_kas(w.worth as i128), fmt_kas(w.line as i128), fmt_kas(w.least as i128));
    if w.due >= w.line {
        println!("the writer is held to R: {said}");
        return Ok(());
    }
    let refusal = format!("REFUSED: the writer would stand below its line at once, liquidated by R from the match: {said} (docs/DESIGN-OPTIONS.md, \"As built, O1\", decision 32). Nothing is sent; --margin {} or more, or --force sends it all the same", fmt_kas(w.least as i128));
    if !a.has("force") {
        return Err(refusal);
    }
    println!("WARNING: {} (--force)", refusal.trim_start_matches("REFUSED: "));
    Ok(())
}

/// `order match --series`: the long order (the holder's) and the short one (the writer's) of the series matched by
/// `KpfOrderMatchOption` at the resting order's limit, `--units` or all both allow.
fn match_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["series", "long", "short", "units", "script", "reserve", "take-script"])?;
    let mut node = connect(a)?;
    let s = series_of(a)?;
    // (Step O3a: a holder's order naming its reserve is matched by KpfOrderMatchBehindOption.)
    let (_, lo, _) = series_order_any(a.need("long")?, &mut node, net)?;
    let (_, so, _) = series_order_any(a.need("short")?, &mut node, net)?;
    if so.behind() {
        // (Step O3b: the writer behind its reserve.)
        if lo.behind() {
            return Err("REFUSED: both sides behind their reserves is not built for options (docs/DESIGN-OPTIONS.md 4.1)".into());
        }
        return match_written_cmd(a, net, &mut node, &s);
    }
    if lo.behind() {
        return match_behind_cmd(a, net, &mut node, &s);
    }
    let (ll, l, ls) = series_order_at(a.need("long")?, &mut node, net)?;
    let (sl, r, ss) = series_order_at(a.need("short")?, &mut node, net)?;
    if ls != s || ss != s || sl.lib != ll.lib {
        return Err("the two orders are not of --series, or not of one library".into());
    }
    let n = if a.has("units") { parse_amount(a.need("units")?, s.terms.scale)? } else { l.left.min(r.left) };
    let first = [kpf_protocol::bilateral::first_landing(l.first, ll.f.known_daa()? as i64), kpf_protocol::bilateral::first_landing(r.first, sl.f.known_daa()? as i64)];
    let x = kpf_protocol::bilateral::match_price(l.price, r.price, first);
    let script = script_in(a, &ll.lib, "KpfOrderMatchOption", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (long, short) = (OLive { daa: ll.f.known_daa()?, ..live(&ll, l) }, OLive { daa: sl.f.known_daa()?, ..live(&sl, r) });
    let (b, m) = ob::option_match_tx(&ll.lib, &s, &long, &short, &script, n, x, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|w| format!("REFUSED: {w}"))?;
    let p = &m.position;
    println!("{}", crate::nprice_cmds::order_words_read(a, &mut node, net, s.terms.t.quiet_daa, Some(&ll.lib), &s.terms.committee, &s.terms.market));
    println!("matched: {} units of the {} at a premium of {} KAS a unit: {} KAS moves to the writer's margin; A (the holder) {} KAS, B (the writer) {} KAS; the base of every bond {} KAS ({} KAS a statement)", n as f64 / s.terms.scale as f64, if s.is_call() { "call" } else { "put" }, fmt_kas(x as i128), fmt_kas(m.premium as i128), fmt_kas(p.x.a_margin as i128), fmt_kas(p.x.b_margin as i128), fmt_kas(p.base as i128), fmt_kas(p.bond_of(1) as i128));
    let sg = b.sign(&keys).map_err(e)?;
    let mut made = vec![OMade::Obj(matched_at(&sg.tx, &ll.lib, p)?, OptionObj::Position(p.clone()))];
    let mut at = 1;
    for (rest, ser) in [(m.long, s), (m.short, s)] {
        if let BilateralRest::Order(o, _) = rest {
            let i = sg.tx.outputs.iter().position(|x| x.script_public_key == kpf_protocol::thin_build::hash_spk(&ll.lib, &o.hash())).unwrap_or(at);
            made.push(OMade::Order(i, o, ser));
            at += 1;
        }
    }
    let si = sg.tx.outputs.iter().position(|x| Some(&x.script_public_key) == tb::bilateral_script_spk("KpfOrderMatchOption").ok().as_ref()).unwrap_or(2);
    made.push(OMade::Script(si, "KpfOrderMatchOption"));
    sent(a, "order match --series", &sg, net, &mut node, &ll.lib, &made).map(|_| ())
}

/// The output of a match that holds its option position: 0, or the first one after what goes back to an order's owner
/// (a used-up order that held more than its premium and its least; docs/LIVE-61.md, finding 1).
fn matched_at(tx: &kaspa_consensus_core::tx::Transaction, lib: &[u8; 32], p: &OptionBilateral) -> R<usize> {
    let spk = kpf_protocol::thin_build::hash_spk(lib, &p.hash());
    tx.outputs.iter().position(|x| x.script_public_key == spk).ok_or_else(|| "the match writes no output of its position".into())
}

/// `order match --series` of a holder's order naming its reserve (step O3a, docs/DESIGN-OPTIONS.md 4.2): matched with a
/// writer's order of the series by `KpfOrderMatchBehindOption`, the holder's order paying the premium and a least of 1
/// KAS out of its own coins, the reserve not spent. The position is of 249 bytes; its file is an option position's.
fn match_behind_cmd(a: &Args, net: Network, node: &mut N, s: &Series) -> R<()> {
    let (ll, l, ls) = series_order_any(a.need("long")?, node, net)?;
    let (sl, r, ss) = series_order_at(a.need("short")?, node, net)?;
    if ls != *s || ss != *s || sl.lib != ll.lib {
        return Err("the two orders are not of --series, or not of one library".into());
    }
    let n = if a.has("units") { parse_amount(a.need("units")?, s.terms.scale)? } else { l.left.min(r.left) };
    let first = [kpf_protocol::bilateral::first_landing(l.first, ll.f.known_daa()? as i64), kpf_protocol::bilateral::first_landing(r.first, sl.f.known_daa()? as i64)];
    let x = kpf_protocol::bilateral::match_price(l.price, r.price, first);
    let (fk, keys, fu) = funding(a, net, node)?;
    let (long, short) = (OLive { daa: ll.f.known_daa()?, ..live(&ll, l) }, OLive { daa: sl.f.known_daa()?, ..live(&sl, r) });
    let script = script_in(a, &ll.lib, "KpfOrderMatchHeldOption", node, net)?;
    let (b, m) = ob::option_match_behind_tx(&ll.lib, s, &long, &short, &script, n, x, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|w| format!("REFUSED: {w}"))?;
    let p = &m.position;
    println!("matched: {} units of the {} at a premium of {} KAS a unit: {} KAS out of the holder's order into the writer's margin; A (the holder) behind its reserve {}, which is not spent: its payoff comes into it at the end by a note of no legs; B (the writer) {} KAS; the base of every bond {} KAS ({} KAS a statement)", n as f64 / s.terms.scale as f64, if s.is_call() { "call" } else { "put" }, fmt_kas(x as i128), fmt_kas(m.premium as i128), &to_hex(&p.sid_a)[..16], fmt_kas(p.x.b_margin as i128), fmt_kas(p.base as i128), fmt_kas(p.bond_of(1) as i128));
    let sg = b.sign(&keys).map_err(e)?;
    let at_of = |h: &[u8; 32]| sg.tx.outputs.iter().position(|x| x.script_public_key == kpf_protocol::thin_build::hash_spk(&ll.lib, h));
    let mut made = vec![OMade::Obj(matched_at(&sg.tx, &ll.lib, p)?, OptionObj::Position(p.clone()))];
    if let kpf_protocol::either::EitherRest::Order(o, _) = m.long {
        made.push(OMade::Either(at_of(&o.hash()).unwrap_or(1), kpf_protocol::either::EitherObj::Order(o), Some(*s)));
    }
    if let BilateralRest::Order(o, _) = m.short {
        made.push(OMade::Order(at_of(&o.hash()).unwrap_or(2), o, *s));
    }
    let si = sg.tx.outputs.iter().position(|x| Some(&x.script_public_key) == tb::bilateral_script_spk("KpfOrderMatchHeldOption").ok().as_ref()).unwrap_or(2);
    made.push(OMade::Script(si, "KpfOrderMatchBehindOption"));
    sent(a, "order match --series (the holder behind its reserve)", &sg, net, node, &ll.lib, &made).map(|_| ())
}

/// The orders of the series' book in `--dir` (their files: `order place --series` writes them, with the series), the
/// long ones (holders) best (highest) first and the short ones (writers) best (lowest) first.
fn book_orders(dir: &str, s: &Series, node: &mut N, net: Network) -> R<(Vec<(String, kpf_protocol::either::EitherOrder)>, Vec<(String, kpf_protocol::either::EitherOrder)>)> {
    let mut files: Vec<String> = std::fs::read_dir(dir).map_err(|x| format!("{dir}: {x}"))?.flatten().map(|en| en.path()).filter(|p| p.extension().and_then(|x| x.to_str()) == Some("json")).map(|p| p.display().to_string()).collect();
    files.sort();
    let (mut longs, mut shorts) = (vec![], vec![]);
    for f in files {
        // (A holder's order naming its reserve is of the book, step O3a, and a writer's, step O3b.)
        let Ok((_, o, os)) = series_order_any(&f, node, net) else { continue };
        if os != *s {
            continue;
        }
        if o.side_way() == LONG {
            longs.push((f, o));
        } else {
            shorts.push((f, o));
        }
    }
    longs.sort_by(|x, y| y.1.price.cmp(&x.1.price));
    shorts.sort_by(|x, y| x.1.price.cmp(&y.1.price));
    Ok((longs, shorts))
}

/// `book --series`: the series' book in `--dir`.
fn book_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["series", "dir"])?;
    let mut node = connect(a)?;
    let s = series_of(a)?;
    let (longs, shorts) = book_orders(a.need("dir")?, &s, &mut node, net)?;
    println!("the book of the {} at {} KAS, day DAA {}: {} buying (holders), {} selling (writers)", if s.is_call() { "call" } else { "put" }, fmt_kas(s.strike as i128), s.day, longs.len(), shorts.len());
    for (f, o) in &shorts {
        println!("sell {} units at {} KAS (expires DAA {}){}  {f}", o.left as f64 / s.terms.scale as f64, fmt_kas(o.price as i128), o.expiry, if o.behind() { ", the writer behind its reserve" } else { "" });
    }
    // (The sides of option positions offered whole, docs/GOAL-COVERAGE.md, H1: beside the orders, not ranked with them:
    // what is asked is for the side as it stands, its margin with it.)
    let offered = crate::side_cmds::offered_options(a.need("dir")?, &mut node, net)?;
    for (f, o, pf, p) in offered.iter().filter(|(_, _, _, p)| p.legs.iter().any(|l| l.is_option() && l.market == s.terms.market && l.committee == s.terms.committee && l.is_call() == s.is_call() && l.strike() == s.strike && l.day == s.day)) {
        println!("side {} of an option position for {} KAS, its margin of {} KAS with it (expires DAA {}, soft)  {f}  (position {pf})", word(o.side), fmt_kas(o.price as i128), fmt_kas(p.x.margin_of(o.side) as i128), o.expiry);
        for l in &p.legs {
            println!("     {}", crate::partial::option_leg_words(l, o.side, true));
        }
    }
    for (f, o) in &longs {
        println!("buy  {} units at {} KAS (expires DAA {}){}  {f}", o.left as f64 / s.terms.scale as f64, fmt_kas(o.price as i128), o.expiry, if o.behind() { ", the holder behind its reserve" } else { "" });
    }
    Ok(())
}

/// How old the newest line of a market's volatility log a taker reads may be at the present, DAA (decision 107): two
/// hours, the log writing a line an hour (`tools/feed/volatility.py --every 3600`).
pub(crate) const VOL_STALE_DAA: i64 = 72_000;

/// A market's volatility as a taker reads it (`vol_read`): a year's, the last grid time of its window, its returns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Vol {
    pub(crate) sigma: f64,
    pub(crate) tick: i64,
    pub(crate) returns: i64,
}

/// The volatility a year of the market's log `path` (`tools/feed/volatility.py`, decision 107): its newest line that is
/// not thin, of the five-minute sampling (`"sample": 300`, not `--grid`), its last grid time no older than
/// `VOL_STALE_DAA` at `now` where the present is known. Err: why it is not read.
pub(crate) fn vol_read(path: &str, now: Option<i64>) -> R<Vol> {
    use kpf_protocol::options::VALUE_SAMPLE_S;
    let text = std::fs::read_to_string(path).map_err(|x| format!("the volatility log {path}: {x}"))?;
    let line = text.lines().rev().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find(|v| v.get("thin").and_then(Value::as_bool) != Some(true)).ok_or_else(|| format!("the volatility log {path} holds no window that is not thin (`tools/feed/volatility.py --sample {VALUE_SAMPLE_S}`)"))?;
    let sample = line.get("sample").and_then(Value::as_i64);
    if sample != Some(VALUE_SAMPLE_S) || line.get("grid").and_then(Value::as_bool) == Some(true) {
        let said = match sample {
            Some(x) => format!("sampled at {x} s{}", if line.get("grid").and_then(Value::as_bool) == Some(true) { " of the grid" } else { "" }),
            None => "of a sampling it does not say".to_string(),
        };
        return Err(format!("the newest line of the volatility log {path} is {said}: a taker reads the five-minute sampling (docs/DESIGN-OPTIONS.md, decision 107: `tools/feed/volatility.py --sample {VALUE_SAMPLE_S}`)"));
    }
    let sigma = line.get("sigmaYear").and_then(Value::as_f64).filter(|x| x.is_finite() && *x > 0.0).ok_or_else(|| format!("the newest line of the volatility log {path} says no volatility a year above nothing"))?;
    let tick = line.get("tick").and_then(Value::as_i64).ok_or_else(|| format!("the newest line of the volatility log {path} says no grid time (its feed reads none)"))?;
    if let Some(n) = now.filter(|n| n - tick > VOL_STALE_DAA) {
        return Err(format!("the newest line of the volatility log {path} ends at DAA {tick}, {} DAA before the present: a taker reads none older than {VOL_STALE_DAA} (two hours)", n - tick));
    }
    Ok(Vol { sigma, tick, returns: line.get("returns").and_then(Value::as_i64).unwrap_or(0) })
}

/// The least a taker gains for a take of a writer's order behind a reserve, beyond the premium (decision 108): the
/// exposure rule's taker's least, about its costs.
pub(crate) const VALUE_LEAST: i64 = 10_000_000;

/// The file in `dir` of the reserve `sid` (a reserve's file of the 249 form's family), where `dir` holds one.
fn reserve_in_dir(dir: &str, sid: &[u8; 32], node: &mut N, net: Network) -> Option<String> {
    let mut files: Vec<String> = std::fs::read_dir(dir).ok()?.flatten().map(|en| en.path()).filter(|p| p.extension().and_then(|x| x.to_str()) == Some("json")).map(|p| p.display().to_string()).collect();
    files.sort();
    files.into_iter().find(|f| read_json(f).ok().and_then(|v| v.get("sid").and_then(Value::as_str).map(String::from)) == Some(to_hex(sid)) && crate::either_cmds::reserve_at(f, node, net).is_ok_and(|(_, r, _)| r.sid == *sid))
}

/// The writer's order a `buy --series` takes (decision 109): the best (lowest) of `shorts` at or below `limit`. One in the
/// position as before; one behind its reserve only where its reserve's file is in `dir`, its rest has ended at the
/// present, and its premium is below its value as a taker reads it (`Series::below_value`: `--vol-log`, the market's
/// price by `--price-file` or `--feed-log`, the present by `--daa` or the node) by more than `VALUE_LEAST` for the units
/// the buy takes; else passed over, and said. With its reserve's file where it is behind.
fn buy_pick(a: &Args, dir: &str, s: &Series, shorts: Vec<(String, kpf_protocol::either::EitherOrder)>, limit: i64, node: &mut N, net: Network) -> R<Option<(String, Option<String>)>> {
    let want = if a.has("units") { parse_amount(a.need("units")?, s.terms.scale)? } else { 0 };
    for (f, o) in shorts.into_iter().filter(|(_, o)| o.price <= limit) {
        if !o.behind() {
            return Ok(Some((f, None)));
        }
        let what = format!("the writer's order {f} behind its reserve {}, {} units at {} KAS", &to_hex(&o.sid)[..16], o.left as f64 / s.terms.scale as f64, fmt_kas(o.price as i128));
        let judged = (|| -> R<(String, String)> {
            let rpath = reserve_in_dir(dir, &o.sid, node, net).ok_or("its reserve's file is not in --dir (its take spends the reserve)")?;
            let n = now(a, node).map_err(|_| "the present is not known: --daa DAA or --node URL (its rest's end and its value read it)".to_string())? as i64;
            let l = load(&f, node, net)?;
            let (g, _, _) = crate::either_cmds::reserve_at(&rpath, node, net)?;
            let rest = kpf_protocol::either::takeable_from(l.f.known_daa()? as i64, g.f.daa.unwrap_or(0) as i64);
            if n < rest {
                return Err(format!("it rests until DAA {rest} (the exposure rule), the present {n}"));
            }
            let vl = a.get("vol-log").ok_or("no volatility of its market is given (--vol-log FILE, `tools/feed/volatility.py --sample 300`): a writer's order behind a reserve is taken only below its value")?;
            let v = vol_read(vl, Some(n))?;
            let (p, from) = market_price(a)?.ok_or("no price of its market is given (--price-file FILE or --feed-log FILE): its value reads one")?;
            let units = if want > 0 { want.min(o.left) } else { o.left };
            let gain = s.below_value(units, o.price, p, v.sigma, n);
            let said = format!("its value a unit {} KAS at {:.1} % a year ({} KAS at {:.1} %, the volatility log's, {from} {} KAS, {} days to its day)", fmt_kas(s.value_taken(p, v.sigma, n) as i128), v.sigma * (10_000 - kpf_protocol::options::VALUE_HAIRCUT_BPS) as f64 / 100.0, fmt_kas(s.value(p, v.sigma, n) as i128), v.sigma * 100.0, fmt_kas(p as i128), (s.day - n) as f64 / kpf_protocol::options::DAY_DAA as f64);
            if gain <= VALUE_LEAST as i128 {
                return Err(format!("{said}: its premium is not below that value by more than {} KAS for {} units", fmt_kas(VALUE_LEAST as i128), units as f64 / s.terms.scale as f64));
            }
            Ok((rpath, format!("{said}: below it by {} KAS for {} units", fmt_kas(gain), units as f64 / s.terms.scale as f64)))
        })();
        match judged {
            Ok((rpath, said)) => {
                println!("taken: {what}: {said} (docs/DESIGN-OPTIONS.md 4.3, decision 109)");
                return Ok(Some((f, Some(rpath))));
            }
            Err(why) => println!("passed over: {what}: {why}"),
        }
    }
    Ok(None)
}

/// `buy`/`sell --series`: an order placed, then matched with the best order of the other way in `--dir` that crosses it;
/// a `sell`'s order, the writer's, held to its line at a price given as `order place --direction short` holds it. A
/// `buy` takes a writer's order behind its reserve as `buy_pick` says, its own order facing a reserve
/// (`--takes-behind`), matched beside a copy of `KpfResTakeOption` (found at the node, or `--take-script`).
fn trade_cmd(a: &Args, buy: bool) -> R<()> {
    opts(a, &["series", "dir", "units", "price", "margin", "expiry", "market", "counter-margin-bps", "margin-cap-bps", "anchor", "registry", "registry-unchecked", "market-unchecked", "lib", "lib-unchecked", "script", "match-script", "tip", "min-fill", "small", "market-only", "price-file", "feed-log", "force", "vol-log", "daa", "take-script"])?;
    let s = series_of(a)?;
    let dir = a.need("dir")?.to_string();
    let net = Network::Testnet10;
    let mut node = connect(a)?;
    let (longs, shorts) = book_orders(&dir, &s, &mut node, net)?;
    let limit = price(a, "price")?;
    let other = if buy { buy_pick(a, &dir, &s, shorts, limit, &mut node, net)? } else { longs.into_iter().find(|(_, o)| o.price >= limit).map(|(f, _)| (f, None)) };
    let mut pa = a.clone();
    for k in ["dir", "match-script", "vol-log", "daa", "take-script"] {
        pa.unset(k);
    }
    pa.set("direction", if buy { "long" } else { "short" });
    if other.as_ref().is_some_and(|(_, r)| r.is_some()) {
        pa.set("takes-behind", "");
    }
    let Some(mine) = place_cmd(&pa)? else { return Err("the order was placed with --no-save: no file to match".into()) };
    let Some((theirs, reserve)) = other else {
        println!("no order of the other way in {dir} crosses {} KAS{}: the order rests", fmt_kas(limit as i128), if buy { " that a buy takes" } else { "" });
        return Ok(());
    };
    // (Step O3c: a match reads its orders' landings, so the order placed is matched once it is in a block: waited for
    // thirty seconds where it was sent to a node, as the futures `buy` waits; else said, with the match to send.)
    let landed = |node: &mut N| -> R<bool> { Ok(load(&mine, node, net).is_ok_and(|l| l.f.daa.is_some())) };
    let mut ready = landed(&mut node)?;
    if !ready && a.has("submit") && node.is_some() {
        let at = kpf_protocol::network::p2sh_address(&crate::files::ObjFile::load(&mine)?.redeem, net);
        ready = crate::node::wait_outputs(&mut node, &at, std::time::Duration::from_secs(30), &mut |n| landed(n))?;
    }
    if !ready {
        // (Live run 54, its third finding: no copy's file is named, the take's is found at the node as the match's is.)
        let how = match &reserve {
            Some(r) => format!(" --reserve {r} --node URL` (the copies of the match and of the take found at the node)"),
            None => "`".to_string(),
        };
        println!("the match waits for your order's landing (a match reads it): once it is in a block, `order match --series {} --long {} --short {}{how}", a.need("series")?, if buy { &mine } else { &theirs }, if buy { &theirs } else { &mine });
        return Ok(());
    }
    let mut ma = a.clone();
    for k in ["dir", "price", "margin", "market", "expiry", "units", "counter-margin-bps", "margin-cap-bps", "anchor", "registry", "registry-unchecked", "market-unchecked", "lib", "lib-unchecked", "script", "match-script", "tip", "min-fill", "small", "market-only", "price-file", "feed-log", "force", "vol-log", "daa"] {
        ma.unset(k);
    }
    if let Some(m) = a.get("match-script") {
        ma.set("script", m);
    }
    match reserve {
        Some(r) => ma.set("reserve", &r),
        None => ma.unset("take-script"),
    }
    let (l, r) = if buy { (mine, theirs) } else { (theirs, mine) };
    ma.set("long", &l);
    ma.set("short", &r);
    match_cmd(&ma)
}

/// `order cancel` (its owner's key) and `order refund` (anyone, from its expiry) of an order of a series' book (live run
/// 44, its eighth finding: `order cancel` read the order's terms from a market's file and took no series). Ended by
/// `KpfOrderCancel`, as any order that names no reserve (2.2): its `cancel` and `refund` read the order's fields and its
/// template's hash, no terms. The series is the one the order's file keeps, or `--series` where it keeps none, held to
/// the order's hash; `--market`, where given, held to the series' terms.
fn cancel_cmd(a: &Args, by_owner: bool) -> R<()> {
    let net = opts(a, &["order", "series", "market", "script", "reserve", "take-script"])?;
    let mut node = connect(a)?;
    let path = a.need("order")?;
    let l = load(path, &mut node, net)?;
    if let BilateralObj::Either(kpf_protocol::either::EitherObj::Order(o)) = l.obj.clone() {
        return end_behind_cmd(a, by_owner, net, &mut node, path, &l, o);
    }
    let BilateralObj::Order(o) = l.obj.clone() else { return Err(format!("{path} is an {}, not an order of a series' book", l.obj.kind())) };
    let kept = match l.v.get("series").and_then(Value::as_str) {
        Some(h) => Some(Series::from_bytes(&from_hex(h).map_err(e)?).map_err(|x| format!("{path}: {x}"))?),
        None => None,
    };
    let given = if a.has("series") { Some(series_of(a)?) } else { None };
    let s = match (kept, given) {
        (Some(k), Some(g)) if k != g => return Err(format!("REFUSED: --series is not the series {path} keeps")),
        (Some(k), _) | (None, Some(k)) => k,
        (None, None) => return Err(format!("{path} keeps no series: give --series S.json, the series of the order's book")),
    };
    if s.hash() != o.tpl {
        return Err("REFUSED: the series is not the order's: its hash is not the order's template".into());
    }
    if let Some(m) = a.get("market") {
        let (t, market, committee, scale, price_max) = crate::ccmds::market_parts(m)?;
        if (t, market, committee, scale, price_max) != (s.terms.t, s.terms.market, s.terms.committee, s.terms.scale, s.terms.price_max) {
            return Err("REFUSED: the series' terms are not those of --market".into());
        }
    }
    println!("an order of the book of the {} at {} KAS, day DAA {}: {} {} units at {} KAS a unit, expiring at DAA {}", if s.is_call() { "call" } else { "put" }, fmt_kas(s.strike as i128), s.day, if o.side_way() == LONG { "buying (the holder's)" } else { "selling (the writer's)" }, o.left as f64 / s.terms.scale as f64, fmt_kas(o.price as i128), o.expiry);
    crate::bilateral_cmds::order_ended(a, by_owner, net, &mut node, &l, o)
}

/// `order cancel` and `order refund` of a series' order naming a reserve (step O3a; review R2, L-b): ended by
/// its own script (`KpfOrderEndHeldOption`, `KpfOrderEndFirmOption`: `KpfOrderCancel` neither cancels it nor refunds it before 90 days), by its owner's key
/// at any time where it is a holder's (no reserve is spent by its match) and from its landing and 1,200 DAA where it is a
/// writer's, by anyone from its expiry.
fn end_behind_cmd(a: &Args, by_owner: bool, net: Network, node: &mut N, path: &str, l: &crate::bilateral_cmds::Loaded, o: kpf_protocol::either::EitherOrder) -> R<()> {
    if !o.behind() {
        return Err(format!("{path}: an order of the 249 form's family that names no reserve is not an order of a series' book naming one"));
    }
    let s = l.v.get("series").and_then(Value::as_str).and_then(|h| from_hex(h).ok()).and_then(|b| Series::from_bytes(&b).ok()).or_else(|| a.get("series").and_then(|p| crate::series_cmds::series_from(p).ok())).ok_or_else(|| format!("{path} keeps no series: give --series S.json, the series of the order's book"))?;
    if s.hash() != o.tpl {
        return Err("REFUSED: the series is not the order's: its hash is not the order's template".into());
    }
    let (fk, keys, fu) = funding(a, net, node)?;
    if by_owner && !keys.has(&o.owner) {
        return Err(format!("REFUSED: an order is cancelled by its owner's key ({}), which is not given: --key FILE; anyone refunds it from its expiry (`order refund`)", p2pk_address(&o.owner, net)));
    }
    let order = OLive { daa: l.f.known_daa()?, ..live(l, o) };
    if o.side_way() == SHORT {
        // (Step O3b, decision 103: a writer's order naming its reserve ends firm, its reserve shown and a copy of the
        // take beside, from its rest and open minute and twice the quiet after them.)
        let rpath = a.get("reserve").ok_or("give --reserve R.json, the reserve the writer's order names: its end is firm, the reserve shown")?;
        let (gr, r, seed) = crate::either_cmds::reserve_at(rpath, node, net)?;
        let take = crate::bilateral_cmds::script_in_as(a, &l.lib, "KpfResTakeOption", "take-script", node, net)?;
        let reserve = OLive { daa: gr.f.daa.unwrap_or(0), ..gr.live(r) };
        let script = script_in(a, &l.lib, "KpfOrderMatchWrittenOption", node, net)?;
        let end = script_in(a, &l.lib, "KpfOrderEndFirmOption", node, net)?;
        let (b, k) = ob::option_order_end_firm_tx(&l.lib, &s.bytes(), &order, &script, &reserve, &take, &end, by_owner, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|w| format!("REFUSED: {w}"))?;
        println!("a writer's order of the series' book naming reserve {} ended by {}, firm (its reserve shown, from DAA {}): {} KAS back to its owner{}", &to_hex(&o.sid)[..16], if by_owner { "its owner" } else { "anyone at its expiry" }, b.tx.lock_time, fmt_kas((order.value as i64 - k) as i128), if k > 0 { format!(", {} KAS of its tip to the sender", fmt_kas(k as i128)) } else { String::new() });
        let sg = b.sign(&keys).map_err(e)?;
        let title = if by_owner { "order cancel (KpfOrderEndFirmOption)" } else { "order refund (KpfOrderEndFirmOption)" };
        return sent(a, title, &sg, net, node, &l.lib, &[OMade::Script(1, "KpfOrderEndFirmOption"), OMade::Either(2, kpf_protocol::either::EitherObj::Reserve { r, seed }, None), OMade::Script(3, "KpfResTakeOption"), OMade::Script(4, "KpfOrderMatchWrittenOption")]).map(|_| ());
    }
    let script = script_in(a, &l.lib, "KpfOrderEndHeldOption", node, net)?;
    let (b, k) = ob::option_order_end_tx(&l.lib, &s.bytes(), &order, &script, by_owner, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|w| format!("REFUSED: {w}"))?;
    println!("a {} order of the series' book naming reserve {} ended by {}: {} KAS back to its owner{}", if o.side_way() == LONG { "holder's" } else { "writer's" }, &to_hex(&o.sid)[..16], if by_owner { "its owner" } else { "anyone at its expiry" }, fmt_kas((order.value as i64 - k) as i128), if k > 0 { format!(", {} KAS of its tip to the sender", fmt_kas(k as i128)) } else { String::new() });
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, if by_owner { "order cancel (KpfOrderEndHeldOption)" } else { "order refund (KpfOrderEndHeldOption)" }, &sg, net, node, &l.lib, &[OMade::Script(1, "KpfOrderEndHeldOption")]).map(|_| ())
}

/// How much of a statement's max delay the grid time `--next-grid` chooses must leave at the node's DAA score, as the
/// loop's close at the day leaves (docs/DESIGN-OPTIONS.md, "As built, O1", decision 27); else the next grid time.
pub(crate) const NEXT_GRID_ROOM: i64 = 50;

/// The grid time `--next-grid` gives a statement of the max delay `late` at the node's DAA score `d` (live run 44, its
/// seventh finding: given the present grid time by hand a close landed late; given one two steps ahead it was refused
/// before its lock time): the present grid time where it leaves `NEXT_GRID_ROOM` DAA or more of the max delay, else the
/// next; no earlier than the stater's own time `own` (a time a statement of its that was voided wrote), the first grid
/// time at or after it.
pub(crate) fn grid_time(d: i64, late: i64, own: i64) -> i64 {
    let mut t0 = d - d.rem_euclid(GRID);
    if t0 + late - d < NEXT_GRID_ROOM {
        t0 += GRID;
    }
    t0.max(own + (GRID - own.rem_euclid(GRID)) % GRID)
}

/// `--next-grid` of an option position's statement (`position withdraw`, `position close`, `position liquidate`), in
/// place of `--t0` (`next_grid::run` gives it here): the node's DAA score read on the connection the command keeps, the
/// grid time chosen (`grid_time`), and the command run of that time; it waits for its lock time before it sends
/// (`wait_lock`). No feed's log: the price is the command's own, `--price` or the day note's (a close at the day, whose
/// price is the note's whatever the time); a statement before the day at a feed's reading is the loop's (job liquidate).
pub(crate) fn next_grid(a: &Args) -> R<()> {
    let cmd = a.command.as_str();
    if !["position withdraw", "position close", "position liquidate"].contains(&cmd) {
        return Err(format!("REFUSED: --next-grid of an option position is of its statements (position withdraw, position close, position liquidate), not of `{cmd}`. Nothing is sent"));
    }
    if a.get("next-grid") != Some("") {
        return Err("REFUSED: --next-grid of an option position takes no feed's log: its time is chosen from the node's DAA score, its price is --price or the day note's (--day-note). Nothing is sent".into());
    }
    if a.has("t0") {
        return Err("REFUSED: --next-grid chooses the statement's time: not with --t0. Nothing is sent".into());
    }
    if !a.has("node") {
        return Err("REFUSED: --next-grid reads the node's DAA score and sends over its connection: give --node URL. Nothing is sent".into());
    }
    let net = crate::cmds::network(a)?;
    let path = a.need("position")?;
    let (_, p) = position_at(a, &mut None, net)?;
    let side = side_of(a.need("side")?)?;
    let stater = if cmd == "position liquidate" { 3 - side } else { side };
    let own = p.x.time_of(stater).ok_or("a side is a or b")?;
    let mut node = connect(a)?;
    let d = node.as_mut().ok_or("--node URL")?.check_network()? as i64;
    let late = p.x.t.late_daa;
    let t0 = grid_time(d, late, own);
    if t0 + 1 - d > LOCK_WAIT_DAA as i64 {
        return Err(format!("REFUSED: side {} states nothing on {path} before its own time, DAA {own} (a statement of its was voided), {} DAA after the node's {d}: --next-grid from then. Nothing is sent", word(stater), own - d));
    }
    let which = if t0 <= d {
        format!("the present one, {} DAA of its max delay left", t0 + late - d)
    } else if t0 - d <= GRID {
        format!("the next one: the present leaves less than {NEXT_GRID_ROOM} DAA of the max delay")
    } else {
        "the first at or after the stater's own time".to_string()
    };
    println!("--next-grid: the node is at DAA {d}: the statement is of the grid time {t0} ({which}), usable from DAA {} and landing by DAA {}", t0 + 1, t0 + late);
    let mut b = a.clone();
    b.unset("next-grid");
    b.set("t0", &t0.to_string());
    crate::run_one(&b)
}

pub(crate) fn position_at(a: &Args, node: &mut N, net: Network) -> R<(OLoaded, OptionBilateral)> {
    let l = oload(a.need("position")?, node, net)?;
    let OptionObj::Position(p) = l.obj.clone() else { return Err(format!("--position is an {}, not an option position", l.obj.kind())) };
    Ok((l, p))
}

/// The prices of a statement of `t0`, a price a leg (decision 60 of docs/DESIGN-OPTIONS.md): an option ended at `t0`
/// at the day note's price of `--day-note` (of its market, committee and day), every other leg at `--price`. Legs of one
/// market: a position of legs of several markets is stated by the loop, a price a market from each market's feed.
pub(crate) fn leg_prices(a: &Args, p: &OptionBilateral, t0: i64, node: &mut N, net: Network) -> R<Vec<i64>> {
    let first = p.legs.first().ok_or("the position has no leg")?;
    if p.legs.iter().any(|l| l.market != first.market || l.committee != first.committee) {
        return Err("REFUSED: the position holds legs of several markets: a price a market is not given at the command line (the loop states such a position from each market's feed)".into());
    }
    let note = match a.get("day-note") {
        Some(path) => Some(crate::ccmds::day_note_of(path, node, net)?.s),
        None => None,
    };
    if let Some(n) = &note {
        if !p.legs.iter().any(|l| l.is_option() && n.market == l.market && n.committee == l.committee && n.day == l.day && l.ended(t0)) {
            return Err("REFUSED: the day note is not of an option of the position ended at --t0 (its market, committee and day)".into());
        }
    }
    let given = if a.has("price") { Some(price(a, "price")?) } else { None };
    p.legs
        .iter()
        .map(|l| match &note {
            Some(n) if l.is_option() && l.ended(t0) && n.day == l.day => Ok(n.price),
            _ => given.ok_or_else(|| if note.is_some() { "give --price KAS: a leg of the position is not priced by the day note".to_string() } else { "give --price KAS (or --day-note N.json of an ended option)".to_string() }),
        })
        .collect()
}

/// `show` of an option object: the position (its leg, margins, base, bond, the day), or a statement.
fn show_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["object", "price", "t0"])?;
    let mut node = connect(a)?;
    let l = oload(a.need("object")?, &mut node, net)?;
    if let OptionObj::Position(p) = &l.obj {
        let ans = p.legs.first().and_then(|g| crate::nprice_cmds::answers_read(a, &mut node, net, Some(&l.lib), &g.committee, &g.market));
        println!("{}", crate::nprice_cmds::order_words(p.x.t.quiet_daa, ans.as_ref()));
    }
    let p = match &l.obj {
        OptionObj::Position(p) => p.clone(),
        OptionObj::Statement { on, st, .. } | OptionObj::Pointed { on, q: kpf_protocol::thin::Pointed { st, .. }, .. } => {
            println!("{}: kind {} at DAA {}, its bond {} KAS, stated by {}", l.obj.kind(), st.kind, st.t0, fmt_kas(st.bond as i128), p2pk_address(&st.stater_key, net));
            on.clone()
        }
        // (Decision 265 of docs/DESIGN-STAKE-CAP.md: a frozen option statement, as `show` says one of the futures.)
        OptionObj::Frozen { .. } => {
            let fr = l.obj.frozen().ok_or("a frozen statement of no statement")?;
            println!("{}: FROZEN, kind {} at DAA {}, its bond {} KAS, stated by {}; F {} KAS, back to {} at a void; {}", l.obj.kind(), fr.st.kind, fr.st.t0, fmt_kas(fr.st.bond as i128), p2pk_address(&fr.st.stater_key, net), fmt_kas(fr.f as i128), p2pk_address(&fr.back, net), l.f.daa.map(|d| format!("it thaws from DAA {}", fr.thaws_from(d as i64))).unwrap_or_else(|| "its freeze's landing not known".into()));
            l.obj.position().clone()
        }
    };
    for g in &p.legs {
        if g.is_option() {
            println!("leg: a {} of {} units at K {} KAS, day DAA {}, premium {} KAS a unit; held by side {} ({}), written by side {}; the holder's line {}", if g.is_call() { "call" } else { "put" }, g.size as f64 / g.scale as f64, fmt_kas(g.strike() as i128), g.day, fmt_kas(g.premium as i128), word(g.holder()), match g.line { 1 => "exercised", 2 => "entered again at its day (decision 216)", _ => "worthless" }, word(3 - g.holder()), g.entry);
        } else {
            println!("leg: futures of {} units, side A {}, entered at {} KAS", g.size as f64 / g.scale as f64, if g.dir == LONG { "long" } else { "short" }, fmt_kas(g.entry as i128));
        }
    }
    println!("A {} KAS, B {} KAS; the base of every bond {} KAS ({} KAS a statement of either side)", fmt_kas(p.x.a_margin as i128), fmt_kas(p.x.b_margin as i128), fmt_kas(p.base as i128), fmt_kas(p.bond_of(1).max(p.bond_of(2)) as i128));
    if a.has("price") {
        let x = price(a, "price")?;
        let t0 = int_or(a, "t0", 0)?;
        let m = p.position();
        let prices = vec![x; p.legs.len()];
        for side in [SIDE_A, SIDE_B] {
            let due = m.due(side, &prices);
            let line = m.line(side, &prices, t0, m.t.liq_rate()).map_err(e)?;
            println!("side {}: due {} KAS, R {} KAS at the liquidation's rate{}; it withdraws {} KAS at most", word(side), fmt_kas(due as i128), fmt_kas(line as i128), if due < line { " (BELOW ITS LINE)" } else { "" }, fmt_kas(p.take_max(side, &prices, t0) as i128));
        }
    }
    Ok(())
}

/// `position withdraw` of an option position: the side's own withdrawal (kind 2) at `--price` of `--t0`, `--amount` out
/// (the most where not said), the holder's line written with `--line`, a part with `--units`.
fn withdraw_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["position", "side", "amount", "units", "leg", "price", "day-note", "t0", "line", "script", "reserve"])?;
    let mut node = connect(a)?;
    let (l, p) = position_at(a, &mut node, net)?;
    let side = side_of(a.need("side")?)?;
    let t0 = int_or(a, "t0", -1)?;
    if t0 < 0 || t0 % 100 != 0 {
        return Err("give --t0 DAA, a time of the members' grid (a multiple of 100)".into());
    }
    let prices = leg_prices(a, &p, t0, &mut node, net)?;
    let x = prices[0];
    if p.writer_behind() {
        return mark_written_cmd(a, net, &mut node, &l, &p, side, t0, x);
    }
    let line = match a.get("line") {
        None => None,
        Some("worthless") => Some(0),
        Some("exercised") => Some(1),
        Some(w) => return Err(format!("--line is worthless or exercised, not `{w}`")),
    };
    // (--leg K: the leg a part cuts, from 1; the first by default.)
    let k = int_or(a, "leg", 1)?;
    let cut_leg = p.legs.get((k - 1).max(0) as usize).filter(|_| k >= 1).ok_or_else(|| format!("--leg is 1 to {}", p.legs.len()))?;
    let cut = if a.has("units") { (k, parse_amount(a.need("units")?, cut_leg.scale)?) } else { (0, 0) };
    let amount = if a.has("amount") { price(a, "amount")? } else if cut.1 != 0 || line.is_some() { 0 } else { p.take_max(side, &prices, t0) };
    let s = p.take(side, amount, &prices, t0, l.f.amount as i64, cut, line).map_err(|w| format!("REFUSED: {w}"))?;
    let script = script_in(a, &l.lib, state_script(&p, &s), &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let key = p.key_of(side).ok_or("a side is a or b")?;
    if !keys.has(&key) {
        return Err(format!("REFUSED: a withdrawal is stated by side {}'s own key ({}), which is not given: --key FILE", word(side), p2pk_address(&key, net)));
    }
    let b = ob::option_stated(&l.lib, &olive(&l, p.clone()), &script, &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("side {} withdraws {} KAS at {} KAS (its floor the greatest of R, what it wrote at the maintenance and the ask){}{}; the bond {} KAS", word(side), fmt_kas(amount as i128), fmt_kas(x as i128), if line.is_some() { format!("; its line written {}", a.get("line").unwrap_or("")) } else { String::new() }, if cut.1 != 0 { " (a part)" } else { "" }, fmt_kas(s.st.bond as i128));
    let on = p.bound_by(KIND_WITHDRAW, side, t0, &key);
    let sg = sign_bound(a, &mut node, b, &keys, Bound::Land(t0 + p.x.t.late_daa))?;
    sent(a, "position withdraw", &sg, net, &mut node, &l.lib, &[OMade::Obj(0, OptionObj::Statement { on, st: s.st, said: s.tk.said() }), OMade::Script(1, state_name(&p))]).map(|_| ())
}

/// `position close` (the side's key) and `position liquidate` (the other side's: the least step that restores, else the
/// whole) of an option position at `--price` or the day note's (`--day-note`) of `--t0`.
fn state_cmd(a: &Args, kind: i64) -> R<()> {
    let net = opts(a, &["position", "side", "price", "day-note", "t0", "script", "reserve", "called", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    let mut node = connect(a)?;
    let (l, p) = position_at(a, &mut node, net)?;
    let side = side_of(a.need("side")?)?;
    let t0 = int_or(a, "t0", -1)?;
    if t0 < 0 || t0 % 100 != 0 {
        return Err("give --t0 DAA, a time of the members' grid (a multiple of 100)".into());
    }
    let prices = leg_prices(a, &p, t0, &mut node, net)?;
    let x = prices[0];
    let held = l.f.amount as i64;
    if p.writer_behind() {
        return close_written_cmd(a, net, &mut node, &l, &p, side, t0, x, kind);
    }
    let s = if kind == KIND_CLOSE {
        p.close(side, &prices, t0, held)
    } else {
        p.liq_or_step(side, &prices, t0, held).and_then(|r| r.ok_or_else(|| kpf_protocol::Error::Invalid(format!("side {} is not below its line at {} KAS", word(side), fmt_kas(x as i128)))))
    }
    .map_err(|w| format!("REFUSED: {w}"))?;
    let stater = if kind == KIND_LIQUIDATE { 3 - side } else { side };
    let key = p.key_of(stater).ok_or("a side is a or b")?;
    let script = script_in(a, &l.lib, state_script(&p, &s), &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if !keys.has(&key) {
        return Err(format!("REFUSED: it is stated by side {}'s key ({}), which is not given: --key FILE", word(stater), p2pk_address(&key, net)));
    }
    let b = ob::option_stated(&l.lib, &olive(&l, p.clone()), &script, &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    if os::is_step(s.st.kind, &s.tk) {
        let k = s.tk.cut_k().max(1) as usize;
        println!("a step of side {}: {} units of leg {k} cut at {} KAS (the least that restores it), the fee {} KAS", word(side), s.tk.cut() as f64 / p.legs[k - 1].scale as f64, fmt_kas(x as i128), fmt_kas(s.tk.amount as i128));
    } else {
        let pays: Vec<String> = s.st.outs.list().iter().map(|o| if o.key { format!("{} KAS to {}", fmt_kas(o.value as i128), p2pk_address(&o.to, net)) } else { format!("{} KAS in a note to the holder's reserve", fmt_kas(o.value as i128)) }).collect();
        println!("{} at {} KAS: {}", if kind == KIND_CLOSE { "the close" } else { "the whole liquidation" }, fmt_kas(x as i128), pays.join(", "));
    }
    let on = p.bound_by(kind, side, t0, &key);
    let sg = sign_bound(a, &mut node, b, &keys, Bound::Land(t0 + p.x.t.late_daa))?;
    let title = if kind == KIND_LIQUIDATE { "position liquidate" } else { "position close" };
    sent(a, title, &sg, net, &mut node, &l.lib, &[OMade::Obj(0, OptionObj::Statement { on, st: s.st, said: s.tk.said() }), OMade::Script(1, state_name(&p))]).map(|_| ())
}

#[allow(clippy::type_complexity)]
fn stated_at(a: &Args, node: &mut N, net: Network) -> R<(OLoaded, OptionBilateral, kpf_protocol::thin::Statement, Vec<u8>, Option<kpf_protocol::thin::Pointed>)> {
    let path = a.need("statement")?;
    let l = oload(path, node, net)?;
    match l.obj.clone() {
        OptionObj::Statement { on, st, said } => Ok((l, on, st, said, None)),
        OptionObj::Pointed { on, q, said } => Ok((l, on, q.st, said, Some(q))),
        o => Err(format!("{path} is an {}, not an option statement", o.kind())),
    }
}

/// `statement dispute` of an option statement: the point `--point` (0 the end, 2i - 1 row i, 2i the price of row i).
fn dispute_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "point", "script", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    let mut node = connect(a)?;
    let (l, on, st, said, q) = stated_at(a, &mut node, net)?;
    if q.is_some() {
        return Err("the statement is disputed already".into());
    }
    let point = int_or(a, "point", -1)?;
    if point < 0 {
        return Err("give --point N (0 the end, 2i - 1 row i, 2i the price of row i)".into());
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    crate::partial::stranger_checked(a, &keys, [on.x.a_key, on.x.b_key], &l.lib, l.f.covenant_id)?;
    let obj = OLive { daa: l.f.known_daa()?, ..olive(&l, st) };
    let script = script_in(a, &l.lib, "KpfStmtDisputeOpen", &mut node, net)?;
    let (b, q) = tb::bilateral_point(&l.lib, &obj, &script, fk, point, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the point {point} is disputed: answered within {} DAA, or it lapses and both bonds go back", q.lapse_age());
    let sg = sign_bound(a, &mut node, b, &keys, Bound::Land(st.dispute_by(obj.daa as i64)))?;
    sent(a, "statement dispute", &sg, net, &mut node, &l.lib, &[OMade::Obj(0, OptionObj::Pointed { on, q, said }), OMade::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
}

/// `statement answer` of a disputed option statement: point 0 by its end beside the companion, a row by its answer, a
/// price at or after the option's day by the day note (`--day-note`). A price before the day (a citation of the
/// statement's time) is the loop's to answer: refused here, said.
fn answer_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "at", "day-note", "script", "risk-script"])?;
    let mut node = connect(a)?;
    let (l, on, st, said, q) = stated_at(a, &mut node, net)?;
    let q = q.ok_or("the statement is not disputed: `kpf statement dispute` first")?;
    let tk = PosWithdraw::read(&said).ok_or("the statement's words are not a statement's")?;
    let obj = OLive { daa: l.f.known_daa()?, ..olive(&l, q) };
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let p = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let at = int_or(a, "at", q.point)?;
    let n = on.legs.len() as i64;
    let mut extra: Vec<OMade> = vec![];
    let (b, right, name) = if at == 0 {
        // (Of a position of two legs or more, the ends of several legs beside their companion: step O2, decision 72.)
        let (name, _) = ob::end_names(st.kind, &tk, &on);
        let risk_name = ob::risk_script(&on, st.kind, st.t0, &tk.said());
        let s = script_in(a, &l.lib, name, &mut node, net)?;
        let risk = crate::bilateral_cmds::script_in_as(a, &l.lib, risk_name, "risk-script", &mut node, net)?;
        let (b, r) = ob::option_answer_end(&l.lib, &obj, &on, &tk, &s, &risk, fk, p, None, None).map_err(e)?;
        extra.push(OMade::Script(2, risk_name));
        (b, r, name)
    } else if at % 2 == 1 {
        // (A row opened by the position's chain that hashes to it, whatever its place: reviews IR26-3 and IR26-4.)
        let name = ob::row_answer_name(&on, &tk, at).ok_or("the row carries a chain none of the position's: no chain of the position opens it (answer the row after it, or the end)")?;
        let s = script_in(a, &l.lib, name, &mut node, net)?;
        let (b, r) = ob::option_answer_row_at(&l.lib, &obj, &on, &tk, at, &s, fk, p, None).map_err(e)?;
        (b, r, name)
    } else if at % 2 == 0 && at <= 2 * n {
        if !os::priced_by_day(&on, (at / 2 - 1) as usize, st.t0) {
            return Err("REFUSED: a price before the option's day is answered with a citation of the statement's time, at a node: the participant's loop answers it (`executor run`); at the command line only a price at or after the day is answered, by its day note (--day-note)".into());
        }
        let note: OLive<DayNote> = crate::ccmds::day_note_of(a.need("day-note")?, &mut node, net)?;
        let s = script_in(a, &l.lib, "KpfBiAnswerPriceOption", &mut node, net)?;
        let (b, r) = ob::option_answer_price_at(&l.lib, &obj, &on, &tk, &s, ob::OptionPriceSource::Day(&note), at, fk, p, None).map_err(e)?;
        (b, r, "KpfBiAnswerPriceOption")
    } else {
        let s = script_in(a, &l.lib, "KpfStmtAnswerRow", &mut node, net)?;
        let (b, r) = ob::option_answer_row_at(&l.lib, &obj, &on, &tk, at, &s, fk, p, None).map_err(e)?;
        (b, r, "KpfStmtAnswerRow")
    };
    // (Decision 352 of docs/DESIGN-STAKE-CAP.md: an answer RIGHT waits RIGHT_AGE; one WRONG waits nothing.)
    if right {
        crate::bilateral_cmds::right_waits(a, &mut node, &obj.s, obj.daa as i64)?;
    }
    let made = if right {
        println!("answered: the point {at} is RIGHT: the statement stands again");
        OptionObj::Statement { on, st: q.stood(name == "KpfBiAnswerPriceOption"), said }
    } else {
        println!("answered: the point {at} is WRONG: the option position again (its stater's time written); the disputer's bond back");
        OptionObj::Position(on)
    };
    let sg = sign_bound(a, &mut node, b, &keys, Bound::Before(obj.daa as i64 + obj.s.lapse_age()))?;
    let mut m = vec![OMade::Obj(0, made), OMade::Script(1, name)];
    m.extend(extra);
    sent(a, "statement answer", &sg, net, &mut node, &l.lib, &m).map(|_| ())
}

/// `statement apply` of an option statement nobody disputed: an end's payments, or the position a withdrawal, a part
/// or a step leaves.
fn apply_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "script", "reserve"])?;
    let mut node = connect(a)?;
    let (l, on, st, said, q) = stated_at(a, &mut node, net)?;
    if q.is_some() {
        return Err("the statement is disputed: it is answered (statement answer) or lapses (statement lapse)".into());
    }
    let tk = PosWithdraw::read(&said).ok_or("the statement's words are not a statement's")?;
    if on.writer_behind() && st.kind == KIND_WITHDRAW {
        return apply_mark_written_cmd(a, net, &mut node, &l, &on, &st, &tk);
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let obj = OLive { daa: l.f.known_daa()?, ..olive(&l, st) };
    let script = script_in(a, &l.lib, kpf_protocol::split::apply_part(&st.outs.bytes()), &mut node, net)?;
    let b = tb::bilateral_apply(&l.lib, &obj, &script, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let mut made = vec![OMade::Script(1, "KpfStmtApply")];
    if st.kind == KIND_WITHDRAW || os::is_step(st.kind, &tk) {
        let hd = os::risk_head(&on, st.kind, st.t0, &said).ok_or("the companion fails on the statement's numbers: its end is answered by neither verdict, not applied by the tool")?;
        let line = os::line_written(&on, st.kind, &tk, &st.stater_key, st.t0);
        let (outs, after) = os::withdraw_end(&on, st.kind, st.t0, &tk, &st.stater_key, st.held, &hd, line).ok_or("the statement's end would answer it wrong: not applied by the tool")?;
        if outs != st.outs {
            return Err("the statement's outputs are not those its end holds: not applied by the tool".into());
        }
        println!("applied as stated: the option position goes on, its legs entered at the rows' prices; A's margin {} KAS, B's {} KAS", fmt_kas(after.x.a_margin as i128), fmt_kas(after.x.b_margin as i128));
        made.insert(0, OMade::Obj(0, OptionObj::Position(after)));
    } else {
        let pays: Vec<String> = st.outs.list().iter().map(|o| if o.key { format!("{} KAS to {}", fmt_kas(o.value as i128), p2pk_address(&o.to, net)) } else if on.writer_behind() { format!("a note of {} KAS to the writer's reserve {} asking it the holder's gain (`reserve apply-note --note FILE --reserve R.json`, KpfResApplyLeftOptionBilateral, pays it)", fmt_kas(o.value as i128), &to_hex(&on.sid_b)[..16]) } else { format!("{} KAS in a note to the holder's reserve {} (`reserve apply-note --note FILE --reserve R.json` brings it in, less the 0.2 KAS of whoever applies it)", fmt_kas(o.value as i128), &to_hex(&on.sid_a)[..16]) }).collect();
        println!("applied as stated: the position ends: {}", pays.join(", "));
    }
    let sg = b.sign(&keys).map_err(e)?;
    // (What a withdrawal or a step leaves is the position, not a note: docs/LIVE-61.md, finding 3.)
    let ends = !(st.kind == KIND_WITHDRAW || os::is_step(st.kind, &tk));
    // (Step O3a: an end with the holder behind writes a note of no legs to its reserve, the first output; its file is a
    // note's of the 249 form's family, as `reserve apply-note` reads it.)
    if ends && on.writer_behind() && st.outs.list().first().is_some_and(|o| !o.key) {
        // (Step O3b: the note of the writer's reserve, of the leg's root, asking the holder's gain: its file keeps the
        // leg, as `reserve apply-note` reads it.)
        let hd = os::risk_head(&on, st.kind, st.t0, &said).ok_or("the companion fails on the statement's numbers")?;
        let (_, _, asked) = os::close_end(&on, st.kind, &tk, &st.stater_key, st.held, &hd).ok_or("the statement's end would answer it wrong: not applied by the tool")?;
        let n = ob::written_note_of(&on, asked);
        let at = sg.tx.outputs.iter().position(|x| x.script_public_key == kpf_protocol::thin_build::hash_spk(&l.lib, &n.hash())).ok_or("the note to the writer's reserve is not written")?;
        made.push(OMade::WrittenNote(at, n, on.legs[0]));
    } else if ends && on.holder_behind() && st.outs.list().first().is_some_and(|o| !o.key) {
        let n = ob::holder_note_of(&on);
        let at = sg.tx.outputs.iter().position(|x| x.script_public_key == kpf_protocol::thin_build::hash_spk(&l.lib, &n.hash())).ok_or("the note to the holder's reserve is not written")?;
        made.push(OMade::Either(at, kpf_protocol::either::EitherObj::Note { n, legs: vec![], fees: vec![] }, None));
    }
    sent(a, "statement apply", &sg, net, &mut node, &l.lib, &made).map(|_| ())
}

/// The writer's reserve of `--reserve`, where given: its file's object as a live output, and its seed.
fn shown_reserve(a: &Args, node: &mut N, net: Network) -> R<Option<(OLive<kpf_protocol::reserve::Reserve>, [u8; 32])>> {
    let Some(path) = a.get("reserve") else { return Ok(None) };
    let (g, r, seed) = crate::either_cmds::reserve_at(path, node, net)?;
    Ok(Some((OLive { daa: g.f.daa.unwrap_or(0), ..g.live(r) }, seed)))
}

/// `position withdraw --side a` of a position whose writer is behind its reserve (step O3b, docs/DESIGN-OPTIONS.md 4.3):
/// the holder's mark, its gain at `--price` moved out of the writer's reserve and the leg entered again there, its line
/// worthless; `--amount` taken out of its margin where given (nothing by default), keeping its floor. `--reserve` shows
/// the writer's reserve, which the statement must where the gain asked of it is above the position's coins and the
/// other parts of its bond (`option_behind::bond_written`).
#[allow(clippy::too_many_arguments)]
fn mark_written_cmd(a: &Args, net: Network, node: &mut N, l: &OLoaded, p: &OptionBilateral, side: i64, t0: i64, x: i64) -> R<()> {
    if side != SIDE_A {
        return Err("REFUSED: with the writer behind its reserve the holder alone marks and withdraws: the writer's reserve's owner withdraws from the reserve (`reserve withdraw`), which keeps what the option can owe at the most".into());
    }
    if a.has("units") || a.get("line").is_some_and(|w| w != "worthless") {
        return Err("REFUSED: a holder's mark behind a writer's reserve cuts nothing before the day and writes no line but the worthless (decision 100 of docs/DESIGN-OPTIONS.md)".into());
    }
    let shown = shown_reserve(a, node, net)?;
    let held = l.f.amount as i64;
    let amount = if a.has("amount") { price(a, "amount")? } else { 0 };
    let s = kpf_protocol::option_behind::mark_by(p, amount, x, t0, held, shown.as_ref().map(|(r, _)| r.s.held)).map_err(|w| format!("REFUSED: {w}"))?;
    let script = script_in(a, &l.lib, state_script(p, &s), node, net)?;
    let (fk, keys, fu) = funding(a, net, node)?;
    let key = p.x.a_key;
    if !keys.has(&key) {
        return Err(format!("REFUSED: a mark is stated by the holder's own key ({}), which is not given: --key FILE", p2pk_address(&key, net)));
    }
    let gain = s.tk.rows.first().map(|r| r.gain).unwrap_or(0);
    let b = ob::option_state_shown(&l.lib, &olive(l, p.clone()), &script, &s.st, &s.tk.said(), shown.as_ref().map(|(r, _)| r), Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the holder marks at {} KAS: its gain of {} KAS moves {} the writer's reserve, the leg entered again there; {} KAS taken out; the bond {} KAS. Applied with the writer's reserve after its dispute period (`statement apply --reserve R.json`), or given back where the reserve does not pay (docs/DESIGN-OPTIONS.md 4.3)", fmt_kas(x as i128), fmt_kas(gain.abs() as i128), if gain >= 0 { "out of" } else { "back into" }, fmt_kas(amount as i128), fmt_kas(s.st.bond as i128));
    let on = p.bound_by(KIND_WITHDRAW, SIDE_A, t0, &key);
    let sg = sign_bound(a, node, b, &keys, Bound::Land(t0 + p.x.t.late_daa))?;
    let mut made = vec![OMade::Obj(0, OptionObj::Statement { on, st: s.st, said: s.tk.said() }), OMade::Script(1, state_name(p))];
    if let Some((r, seed)) = shown {
        made.push(OMade::Either(2, kpf_protocol::either::EitherObj::Reserve { r: r.s, seed }, None));
    }
    sent(a, "position withdraw (the holder's mark)", &sg, net, node, &l.lib, &made).map(|_| ())
}

/// `position close` of a position whose writer is behind its reserve (step O3b): by the side's own key, or, of the
/// writer's side, by anyone where its reserve is called (`--called`, the reserve shown with `--reserve`, the called mark
/// said: a close before the day). Nobody is measured; the note asks the writer's reserve the holder's gain. No
/// liquidation: the holder is never below its line, the writer's reserve is called by a note it cannot pay.
#[allow(clippy::too_many_arguments)]
fn close_written_cmd(a: &Args, net: Network, node: &mut N, l: &OLoaded, p: &OptionBilateral, side: i64, t0: i64, x: i64, kind: i64) -> R<()> {
    if kind != KIND_CLOSE {
        return Err("REFUSED: with the writer behind its reserve no side is liquidated in the position (docs/DESIGN-OPTIONS.md 4.3): the holder is never below its line, and the writer's reserve is called by a note it cannot pay".into());
    }
    let shown = shown_reserve(a, node, net)?;
    let (fk, keys, fu) = funding(a, net, node)?;
    let key = if a.has("called") {
        if side != SIDE_B || !shown.as_ref().is_some_and(|(r, _)| r.s.called != 0) {
            return Err("REFUSED: --called closes the writer's side (--side b) behind a reserve that is called, shown with --reserve R.json".into());
        }
        crate::partial::stranger_checked(a, &keys, [p.x.a_key, p.x.b_key], &l.lib, l.f.covenant_id)?;
        fk
    } else {
        let k = p.key_of(side).ok_or("a side is a or b")?;
        if !keys.has(&k) {
            return Err(format!("REFUSED: a close is stated by its side's own key ({}), which is not given: --key FILE; anyone closes the writer's side behind a called reserve (--called)", p2pk_address(&k, net)));
        }
        k
    };
    let held = l.f.amount as i64;
    let s = kpf_protocol::option_behind::close_by(p, side, x, t0, held, key, shown.as_ref().map(|(r, _)| &r.s)).map_err(|w| format!("REFUSED: {w}"))?;
    let script = script_in(a, &l.lib, state_script(p, &s), node, net)?;
    let b = ob::option_state_shown(&l.lib, &olive(l, p.clone()), &script, &s.st, &s.tk.said(), shown.as_ref().map(|(r, _)| r), Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let asked = s.tk.rows.first().map(|r| r.gain.max(0)).unwrap_or(0);
    let pays: Vec<String> = s.st.outs.list().iter().map(|o| if o.key { format!("{} KAS to {}", fmt_kas(o.value as i128), p2pk_address(&o.to, net)) } else { format!("a note of {} KAS to the writer's reserve asking it {} KAS for the holder", fmt_kas(o.value as i128), fmt_kas(asked as i128)) }).collect();
    println!("the close at {} KAS{}: {}; the bond {} KAS", fmt_kas(x as i128), if a.has("called") { ", the writer's reserve called (the called mark said)" } else { "" }, pays.join(", "), fmt_kas(s.st.bond as i128));
    let on = if a.has("called") { p.clone() } else { p.bound_by(KIND_CLOSE, side, t0, &key) };
    let sg = sign_bound(a, node, b, &keys, Bound::Land(t0 + p.x.t.late_daa))?;
    let mut made = vec![OMade::Obj(0, OptionObj::Statement { on, st: s.st, said: s.tk.said() }), OMade::Script(1, state_name(p))];
    if let Some((r, seed)) = shown {
        made.push(OMade::Either(2, kpf_protocol::either::EitherObj::Reserve { r: r.s, seed }, None));
    }
    sent(a, "position close", &sg, net, node, &l.lib, &made).map(|_| ())
}

/// `statement apply --reserve R.json` of a holder's mark that stood on a position whose writer is behind its reserve
/// (step O3b): `KpfBiApplyWithdrawOptionBehind` with that reserve: applied (the holder's gain moved, the reserve's held,
/// basis, row and floors with it), or the position given back where the reserve does not pay.
fn apply_mark_written_cmd(a: &Args, net: Network, node: &mut N, l: &OLoaded, on: &OptionBilateral, st: &kpf_protocol::thin::Statement, tk: &PosWithdraw) -> R<()> {
    let (r, seed) = shown_reserve(a, node, net)?.ok_or("give --reserve R.json, the writer's reserve: the holder's mark is applied with it")?;
    let script = script_in(a, &l.lib, "KpfBiApplyWithdrawOptionBehind", node, net)?;
    let (fk, keys, fu) = funding(a, net, node)?;
    let obj = OLive { daa: l.f.known_daa()?, ..olive(l, *st) };
    let (b, ma) = ob::option_mark_apply_tx(&l.lib, &obj, on, tk, &r, &script, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|w| format!("REFUSED: {w}"))?;
    let after = if ma.whole {
        let hd = os::risk_head(on, st.kind, st.t0, &tk.said()).ok_or("the companion fails on the statement's numbers")?;
        os::withdraw_end(on, st.kind, st.t0, tk, &st.stater_key, st.held, &hd, None).ok_or("the mark's end would answer it wrong: not applied by the tool")?.1
    } else {
        kpf_protocol::option_behind::given_back(on, &st.stater_key, st.t0)
    };
    if ma.whole {
        println!("applied: the holder's margin {} KAS, the leg entered again at {} KAS; the writer's reserve holds {} KAS, its floors {} KAS", fmt_kas(after.x.a_margin as i128), fmt_kas(after.legs[0].entry as i128), fmt_kas(ma.reserve.held as i128), fmt_kas(ma.reserve.floors() as i128));
    } else {
        println!("given back: the writer's reserve does not pay the mark (called, short of its floors, or of the test of its other rows), or the row writes a line not worthless: the position again, the stater's bond back");
    }
    let sg = b.sign(&keys).map_err(e)?;
    let made = vec![OMade::Obj(0, OptionObj::Position(after)), OMade::Script(1, "KpfBiApplyWithdrawOptionBehind"), OMade::Either(2, kpf_protocol::either::EitherObj::Reserve { r: ma.reserve, seed }, None)];
    sent(a, "statement apply (the holder's mark)", &sg, net, node, &l.lib, &made).map(|_| ())
}
/// `statement void` of an option statement that landed out of its time (`KpfStmtVoid`, the position it binds shown).
fn void_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "script"])?;
    let mut node = connect(a)?;
    let (l, on, st, _, q) = stated_at(a, &mut node, net)?;
    if q.is_some() {
        return Err("the statement is disputed: it is answered (statement answer) or lapses".into());
    }
    let script = script_in(a, &l.lib, "KpfStmtVoid", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let obj = OLive { daa: l.f.known_daa()?, ..olive(&l, st) };
    let b = ob::option_void(&l.lib, &obj, &on, &script, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let after = on.voided(&st, obj.daa);
    println!("ended as void: the option position again, its stater's cooldown written; {}", crate::reserve_cmds::void_told(&st, obj.daa, &on.shown()));
    let sg = crate::fees::sign_floor(a, b, &keys, "a void")?;
    sent(a, "statement void", &sg, net, &mut node, &l.lib, &[OMade::Obj(0, OptionObj::Position(after)), OMade::Script(1, "KpfStmtVoid")]).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use kpf_protocol::bilateral::BilateralTerms;
    use kpf_protocol::cross::XTerms;

    const KAS: i64 = 100_000_000;

    /// A series of the reference terms (maintenance 500 bp, tolerance 50: a liquidation's rate of 450), a unit 10^8 base
    /// units: a call (code 3) or a put (5) at `k`.
    fn series(code: i64, k: i64) -> Series {
        let t = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        let terms = BilateralTerms { t, market: [7; 32], committee: [9; 32], scale: KAS, price_max: 100_000 * KAS, dispute_period: 600, bond_bps: 1_000 };
        Series { terms, code, strike: k, day: 864_000 }
    }

    /// The writer's guard at P183-O (docs/DESIGN-OPTIONS.md 3.3: a call of ten at 10, its premium 0.5 a unit, the writer's
    /// 10 KAS before it): out of the money at 9 and at 11 it stands; at 11.1 its due of 4 KAS is below R of 4.995 KAS and
    /// a sompi, and 10.99500001 KAS is the least margin that stands there (a sompi less does not). Live run 44's P4 (a
    /// call of four at 46 holding 9.29 KAS after the premium) at 47.455: due 3.47 against R 8.5419 and a sompi.
    #[test]
    fn the_writers_least_margin_at_a_price() {
        let s = series(3, 10 * KAS);
        let w = writer_at(&s, 10 * KAS, KAS / 2, 10 * KAS, 9 * KAS).unwrap();
        assert_eq!((w.due, w.line, w.worth, w.premium, w.least_r, w.least), (15 * KAS, 1, 0, 5 * KAS, 0, 525_000_000), "R a sompi, the match's least 5.25");
        let w = writer_at(&s, 10 * KAS, KAS / 2, 10 * KAS, 11 * KAS).unwrap();
        assert_eq!((w.due, w.line, w.worth), (5 * KAS, 495_000_001, 10 * KAS));
        assert!(w.due >= w.line);
        let w = writer_at(&s, 10 * KAS, KAS / 2, 10 * KAS, 1_110_000_000).unwrap();
        assert_eq!((w.due, w.line, w.worth, w.least_r, w.least), (4 * KAS, 499_500_001, 11 * KAS, 1_099_500_001, 1_099_500_001));
        assert!(w.due < w.line);
        let at = |m: i64| writer_at(&s, 10 * KAS, KAS / 2, m, 1_110_000_000).unwrap();
        assert!(at(w.least).due >= at(w.least).line && at(w.least - 1).due < at(w.least - 1).line);
        let p4 = series(3, 46 * KAS);
        let w = writer_at(&p4, 4 * KAS, KAS / 10, 929_000_000 - 40_000_000, 4_745_500_000).unwrap();
        assert_eq!((w.due, w.line, w.worth), (347_000_000, 854_190_001, 582_000_000));
        assert_eq!(w.least_r + w.premium, 1_436_190_001, "14.3619 KAS and a sompi after the premium");
    }

    /// For calls and puts in and out of the money, `least_r` is the least margin at which the due is not below R.
    #[test]
    fn the_least_margin_is_the_least_that_stands() {
        for (code, k, p, x, n) in [(3, 10 * KAS, 12 * KAS, KAS / 4, 7 * KAS), (3, 46 * KAS, 4_752_810_000, 30_000_000, 2 * KAS), (5, 10 * KAS, 8 * KAS, KAS / 2, 10 * KAS), (5, 10 * KAS, 970_000_000, KAS / 5, 3 * KAS + 7), (5, 10 * KAS, 12 * KAS, KAS / 10, 5 * KAS)] {
            let s = series(code, k);
            let w = writer_at(&s, n, x, 0, p).unwrap();
            let stands = |m: i64| {
                let v = writer_at(&s, n, x, m, p).unwrap();
                v.due >= v.line
            };
            assert!(stands(w.least_r), "{code} {k} at {p}");
            assert!(w.least_r == 0 || !stands(w.least_r - 1), "{code} {k} at {p}");
            assert!(w.least >= w.least_r);
        }
    }

    /// The grid time `--next-grid` chooses: the present one where it leaves 50 DAA or more of a max delay of 100, else the
    /// next; never before the stater's own time. Live run 44: sent within 25 DAA after a grid time, that one landed.
    #[test]
    fn the_grid_time_next_grid_chooses() {
        assert_eq!(grid_time(31_000, 100, 0), 31_000);
        assert_eq!(grid_time(31_020, 100, 0), 31_000);
        assert_eq!(grid_time(31_050, 100, 0), 31_000, "50 DAA left");
        assert_eq!(grid_time(31_051, 100, 0), 31_100, "49 left: the next");
        assert_eq!(grid_time(31_099, 100, 0), 31_100);
        assert_eq!(grid_time(647_214_525, 100, 0), 647_214_500);
        assert_eq!(grid_time(31_020, 150, 0), 31_000);
        assert_eq!(grid_time(31_020, 100, 31_301), 31_400, "the stater's own time, odd, then the grid");
        assert_eq!(grid_time(31_020, 100, 31_000), 31_000);
        assert_eq!(grid_time(31_020, 100, 30_801), 31_000);
    }

    /// A lock 120 DAA or less ahead of the node is waited for; one usable now, or further ahead, is not.
    #[test]
    fn a_close_lock_is_waited_for() {
        assert_eq!(lock_wait(31_001, 31_000), Some(1));
        assert_eq!(lock_wait(31_101, 31_051), Some(50), "live run 44: about 5.0 s");
        assert_eq!(lock_wait(31_121, 31_001), Some(120));
        assert_eq!(lock_wait(31_122, 31_001), None);
        assert_eq!(lock_wait(31_000, 31_000), None);
        assert_eq!(lock_wait(30_900, 31_000), None);
    }
}

// ---------------------------------------------------------------- merges (O2)

/// One position a merge is shown: a position of options (its file's `option`), or a futures position of both margins (a
/// bilateral position's file, its legs read as the merge reads them: `OptionBilateral::of_futures`), with its landing.
struct MergeSide {
    lib: [u8; 32],
    live: OLive<OptionBilateral>,
    marked: bool,
}

fn shown(x: &MergeSide) -> kpf_protocol::option_legs::MergeIn<'_> {
    kpf_protocol::option_legs::MergeIn { pos: &x.live.s, marked: x.marked, held: x.live.value as i64, landed: x.live.daa as i64 }
}

fn merge_side(path: &str, node: &mut N, net: Network) -> R<MergeSide> {
    let v = read_json(path)?;
    if v.get("option").is_some() {
        let l = oload(path, node, net)?;
        let OptionObj::Position(p) = l.obj.clone() else { return Err(format!("{path} is an {}, not a position", l.obj.kind())) };
        let daa = l.f.known_daa()?;
        return Ok(MergeSide { lib: l.lib, live: OLive { daa, ..olive(&l, p) }, marked: true });
    }
    let l = load(path, node, net)?;
    let BilateralObj::Position(x) = l.obj.clone() else { return Err(format!("{path} is an {}, not a position", l.obj.kind())) };
    let p = OptionBilateral::of_futures(&x).map_err(|w| format!("REFUSED: {path}: {w}"))?;
    let daa = l.f.known_daa()?;
    Ok(MergeSide { lib: l.lib, live: OLive { daa, ..live(&l, p) }, marked: false })
}

/// `position merge --position FILE --with FILE` where either is a position of options (step O2, docs/DESIGN-OPTIONS.md
/// 3.4): `KpfBiMergeOption` makes one position of options of the two, of the same two keys and terms, at the first's
/// object: the first's legs and then the second's (turned where its keys stand the other way round), the margins and the
/// bases summed, the counter margins summed (by one key, `--alone`, or by nobody) or each the greater of the two
/// (`--both`, both keys). Five legs at the most (decision 58). A futures leg beside options is of the options' committee:
/// a futures position of a book that moved is closed and entered again on the new book (decision 57).
fn merge_cmd(a: &Args) -> R<()> {
    use kpf_protocol::bilateral::By;
    let net = opts(a, &["position", "with", "both", "alone", "script"])?;
    let mut node = connect(a)?;
    let x1 = merge_side(a.need("position")?, &mut node, net)?;
    let x2 = merge_side(a.need("with")?, &mut node, net)?;
    if x1.lib != x2.lib || x1.live.id != x2.live.id {
        return Err("REFUSED: the two positions are not of one library and one registry".into());
    }
    let legs: Vec<&kpf_protocol::options::Leg> = x1.live.s.legs.iter().chain(x2.live.s.legs.iter()).collect();
    let committees: Vec<[u8; 32]> = legs.iter().filter(|l| l.is_option()).map(|l| l.committee).collect();
    if let Some(l) = legs.iter().find(|l| !l.is_option() && !committees.contains(&l.committee)) {
        return Err(format!("REFUSED: a futures leg of the committee {}窶ｦ beside options of another committee: R nets a leg with the options of its market and committee alone, and a futures market options stand on has its book on the committee that writes day tables (`market create --from`, docs/DESIGN-OPTIONS.md 10; decision 57). Close that position and enter again on the new book. Nothing is sent", &to_hex(&l.committee)[..16]));
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (ka, kb) = (x1.live.s.x.a_key, x1.live.s.x.b_key);
    let by = if a.has("both") {
        if !(keys.has(&ka) && keys.has(&kb)) {
            return Err("REFUSED: --both asks A's and B's keys (--key twice, or the funder and --key)".into());
        }
        By::Both
    } else if a.has("alone") {
        if keys.has(&ka) {
            By::A
        } else if keys.has(&kb) {
            By::B
        } else {
            return Err("REFUSED: --alone signs with your side's key of the first position: give it (--key FILE)".into());
        }
    } else {
        By::Nobody
    };
    if let Some(why) = kpf_protocol::option_legs::merge_refusal(&shown(&x1), &shown(&x2), i64::MAX, by) {
        let hint = if by == By::Nobody && why.contains("odd") { " (--alone signs with your key where your own time is nothing or even in both; --both with both keys)" } else { "" };
        return Err(format!("REFUSED: {why}{hint}. Nothing is sent"));
    }
    let lib = x1.lib;
    let script = script_in(a, &x1.lib, "KpfBiMergeOptionTwo", &mut node, net)?;
    let (b, one) = ob::option_merge_tx(&lib, &ob::Merged { live: &x1.live, marked: x1.marked }, &ob::Merged { live: &x2.live, marked: x2.marked }, &script, by, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|w| format!("REFUSED: {w}"))?;
    let words: Vec<String> = one
        .legs
        .iter()
        .map(|g| {
            if g.is_option() {
                format!("a {} of {} units at K {} KAS {} by side {}", if g.is_call() { "call" } else { "put" }, g.size as f64 / g.scale as f64, fmt_kas(g.strike() as i128), "held", word(g.holder()))
            } else {
                format!("futures of {} units, side A {} at {} KAS", g.size as f64 / g.scale as f64, if g.dir == LONG { "long" } else { "short" }, fmt_kas(g.entry as i128))
            }
        })
        .collect();
    println!("one position of options of {} legs: {}", one.legs.len(), words.join("; "));
    println!("A {} KAS, B {} KAS; the counter margins {} KAS (B keeps) and {} KAS (A keeps), {}; the base of every bond {} KAS ({} KAS a statement); {}", fmt_kas(one.x.a_margin as i128), fmt_kas(one.x.b_margin as i128), fmt_kas(one.x.a_counter_margin as i128), fmt_kas(one.x.b_counter_margin as i128), if by == By::Both { "each the greater of the two (both sign)" } else { "summed" }, fmt_kas(one.base as i128), fmt_kas(one.bond_of(1).max(one.bond_of(2)) as i128), by.word());
    println!("R nets the legs of one market and committee: each side is asked the worse of its losses over the move, every leg at the same two prices (docs/DESIGN-OPTIONS.md 2.6). A step of one side may cut an option the other holds against its futures: that side is paid the cut options' worth exercised and may then be asked more (S12)");
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "position merge", &sg, net, &mut node, &lib, &[OMade::Obj(0, OptionObj::Position(one)), OMade::Script(2, "KpfBiMergeOption")]).map(|_| ())
}

/// `position drop --position FILE --leg K --day-note N.json` (step O2; docs/DESIGN-OPTIONS.md 8.1, 5; decision 59): leg
/// K of a position of options, an option entered again at the price of its day note, leaves it, by anyone
/// (`KpfBiMergeOption.drop`, the note spent beside it by its own `read`). Refused where the option was not entered again
/// at its note's price (settle it first: `position withdraw --amount 0` at the day note's price), where the leg is a
/// futures leg, or where it is the position's last. Decisions 67 to 69 (live run 49): with a node, the note of the file's fields
/// where it stands now, refused where a waiting transaction spends it; with `--dir` (a sent drop), the files of the
/// position it leaves and of the note it wrote again in that folder.
fn drop_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["position", "leg", "day-note", "script", "dir"])?;
    if a.has("dir") && !(a.has("submit") && a.has("node")) {
        return Err("--dir DIR writes the files of a drop sent into the loop's folder: give --submit --node URL".into());
    }
    let mut node = connect(a)?;
    let (l, p) = position_at(a, &mut node, net)?;
    let k = int_or(a, "leg", 0)?;
    if k < 1 {
        return Err(format!("--leg is 1 to {}", p.legs.len()));
    }
    // (Decision 69: with a node, the note where it stands now: a drop or an answer by anyone spends it and writes it
    // again, so the file given may name an output spent.)
    let (nf, ns) = crate::ccmds::day_note_fields(a.need("day-note")?)?;
    let note = match node.as_mut() {
        None => crate::ocmds::live_of(&nf, ns)?,
        Some(n) => match crate::ccmds::day_note_free(n, &ns, net)? {
            crate::ccmds::NoteAt::Free(x) => {
                if x.op != nf.op {
                    println!("the day note of --day-note names {}:{}, spent and written again since: read where it stands now, {}:{} (docs/DESIGN-OPTIONS.md decision 69)", nf.op.transaction_id, nf.op.index, x.op.transaction_id, x.op.index);
                }
                x
            }
            crate::ccmds::NoteAt::Busy(x) => return Err(format!("REFUSED: the day note stands at {}:{}, which a transaction waiting at the node spends (another drop, or an answer that reads it): send the drop again once that lands, and it reads the note written again (docs/DESIGN-OPTIONS.md decision 69)", x.op.transaction_id, x.op.index)),
            crate::ccmds::NoteAt::None => return Err("the day note stands at no output under its committee's id at the node".into()),
        },
    };
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let live = OLive { daa: l.f.known_daa()?, ..olive(&l, p.clone()) };
    let script = script_in(a, &l.lib, "KpfBiMergeOptionDrop", &mut node, net)?;
    let (b, one) = ob::option_drop_tx(&l.lib, &live, &script, k as usize, &note, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|w| format!("REFUSED: {w}"))?;
    println!("leg {k}, an option ended and entered again at its day note's price {} KAS, leaves the position: {} leg(s) left, the margins as they were (A {} KAS, B {} KAS)", fmt_kas(note.s.price as i128), one.legs.len(), fmt_kas(one.x.a_margin as i128), fmt_kas(one.x.b_margin as i128));
    let sg = b.sign(&keys).map_err(e)?;
    let made = [OMade::Obj(0, OptionObj::Position(one)), OMade::Script(2, "KpfBiMergeOption")];
    sent(a, "position drop", &sg, net, &mut node, &l.lib, &made)?;
    // (Decision 68: into the loop's folder, the position the drop leaves and the note it wrote again; what they spent
    // goes to its `spent/` once they land, decision 41.)
    if let Some(dir) = a.get("dir") {
        let dir = std::path::Path::new(dir);
        write_made(&sg.tx, &made, &l.lib, net, dir)?;
        crate::bwatch::note_again(&sg.tx, &note.s, dir, net)?;
    }
    Ok(())
}
