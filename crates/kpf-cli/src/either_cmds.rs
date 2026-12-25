//! A reserve on either side, the first piece, at the command line (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9): the
//! shape's entry and end, uncalled, with part payments to a key. From the one entrance: `reserve open --form bilateral`
//! opens a reserve in a bilateral registry; `order place --reserve MY-RESERVE.json` (and `buy`/`sell --reserve` of such
//! a reserve) places an order of my side behind that reserve of mine, whatever the other side chose; `order place
//! --takes-behind` an order of a side in the position that takes a side behind; `order match` matches two orders of tag
//! 32 with a take a side behind; `position close` and `position liquidate`, `statement apply`, `dispute`, `answer` (its
//! end, a row, or a price with the committee's note) and `void` serve a position of 249 bytes; `reserve apply-note` applies its note; `show` and `book` say each side's
//! switch. Everything else of this form is refused in one wording. The files of this form say `either` and their kind.

use std::path::Path;

use kaspa_consensus_core::tx::Transaction;
use kpf_protocol::bilateral::{stater_of, BilateralObj, BilateralTerms, HoldingFee, PosWithdraw, Pointed, Statement, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE, KIND_POSITION_WITHDRAW};
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::cross::{XLeg, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::error::{from_hex, to_hex};
use kpf_protocol::network::Network;
use kpf_protocol::oracle_build::{OLive, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin_build::Payer;
use serde_json::Value;

use crate::partial::Seen;
use crate::args::{fmt_kas, fmt_units, parse_amount, Args};
use crate::bilateral_cmds::{self as bc, Made2};
use crate::cmds::{connect, e, int_or, price, R};
use crate::files::{read_json, ObjFile};
use crate::ocmds::{finish_signed, funding, only, out_dir, rate};
use crate::tcmds::N;

pub const HELP: &str = "
A reserve on either side (docs/DESIGN-RESERVE-EITHER-SIDE.md; 249 bytes): each side of a position keeps its margin in
it, or behind a reserve of its own: one side in the position and one behind its own reserve, or both behind their own.
A reserve is called by the note it cannot pay, never by a price said for all of it.
  reserve open --form bilateral --market M --held KAS --lib GENESIS-tx.json --anchor F --registry R   a reserve in a
                   bilateral registry (KpfResOpenBilateral); its max delay is the market's and its bond rate
                   --bond-bps (1,000 by default); its dispute period is nothing
  order place --reserve MY-RESERVE.json --direction long|short --market M --units U --price P [--positions N]
                   [--coins-only] ...   my side behind that reserve of mine (its owner signs), whatever the other side
                   chose; it brings no margin and 1 KAS a position (--positions, 1 by default); --coins-only faces only a
                   side in the position. THE WAIT (the exposure rule, docs/RESEARCH-RESERVE-EXPOSURE.md): it shows its
                   terms whole, and a match may take it only 600 DAA (a minute) after it lands, by anyone, at its own
                   limit; a part filled waits again and is firm again, a new price waits again; it is firm: you
                   cancel it (`order cancel --reserve R --take T`, beside a copy of the match of a side behind and
                   one of the take) no sooner than 1,200 DAA (two minutes) after it lands; it asks the maintenance of counter margin
                   and no more; its expiry, where it has one, is at least 1,200 DAA after it lands, and from it anyone
                   refunds it
  buy|sell --reserve MY-RESERVE.json --dir BOOK --units U --price LIMIT --take T [--scripts DIR] ...   the best
                   resting order of tag 32 in BOOK that crosses LIMIT and takes a side behind is aimed at: your order
                   behind your reserve at THAT order's limit, which rests a minute; with --submit --node the tool waits
                   and then matches it, if that order still stands; without, it says how (with no --dir: your order at
                   your limit). A reserve's order never crosses at once: to trade at once, keep your margin in the
                   position
  order place [--takes-behind] --margin KAS ...   my side in the position: by default it may face a side behind
                   (direction 21 or 22; --takes-behind writes this form's file of it), --coins-only faces a side in
                   the position alone; one form of order either way, crossing every other on the market's one book
  order place ... --fee-bps N   either side, on the market's one book (docs/DESIGN-ONE-BOOK.md): N basis points of the
                   match's price a unit a day is what this side pays (below zero, what it is paid); the order that
                   landed first rests and its number is the fee written, the other's the most it pays; a side behind
                   that pays keeps in its reserve, while the leg is open, thirty days of the fee from the leg's clock
  order match --long F --short G [--reserve R]... [--take T]... [--units U] [--price P] [--daa N]   two orders of
                   the one book, a copy of KpfResTakeLeg (--take) and the reserve's file (--reserve) for each side behind
                   (two sides in the position: KpfOrderMatch); the fee the resting order's;
                   takeable from 600 DAA after each order behind a reserve landed and 20 after its reserve did (its
                   lock time): --daa N before that is refused. Anyone sends it, at the resting order's limit (the one
                   that landed first; a part of an order counts from the landing of the order it is a part of)
  order place ... [--market-only]   an order of tag 32 carries the mark (its direction 10 more) unless --market-only:
                   its position is merged across markets with positions of the same two keys and reserves whose orders
                   all carried it; a position of several markets is stated at a price a leg (--prices)
  position close|liquidate --position P --side a|b (--price X | --prices X,Y,...) --t0 T [--shade] [--reserve R] [--whole | --leg K]
  position close ... (--leg K | --market MARKET) [--take KAS]   a LEG OUT (docs/DESIGN-LEG-OUT.md) of two to four legs, one
                   side behind: the side's own mark that takes that leg out whole at its price, the others going on;
                   --take KAS of the side in the position (all above its floor on what stays by default); a side
                   behind takes nothing out, its reserve taking the leg out at the apply. Refused where either side
                   stands below its line, with both sides behind or five or six legs (close the whole)
                   a statement on a position with a side behind; a liquidation is a STEP (docs/DESIGN-LAYOUT-W3.md 2)
                   where one restores, of one leg or of two to four of as many markets: the least cut of one leg (the
                   largest whose step restores, or --leg K) that leaves the side in the position at its floor on what
                   stays, the fee (0.0368 KAS at the least) to your key with your bond at the apply, the position going
                   on, your next step from t0 + 701; --whole the whole, refused where a step of any leg restores;
                   --prices one a leg, each its market's at T (`show`
                   lists the legs); or --feed-log FILE in place of --price and --t0 (one market): the feed's time of
                   the grid and its reading, the next waited for where the newest is too old to land in time (the
                   same for `position withdraw`, `position mark` and `position close --both`); or --next-grid
                   LOG[,LOG] in place of the prices and --t0, one log a market (the next new reading of the grid,
                   everything read at the node before it: above, under \"Bilateral positions\"; the same for `position
                   withdraw` and `position mark`); its bond said before it is signed; --shade moves each price against the stater by
                   the most spread a citation may carry (E5: a price in its favour beyond the committee's spread is
                   answered WRONG). --reserve R: by the side's own key, the reserve its note asks, so that the bond
                   counts no more of the ask than R holds (review IR4-5); without that key, anyone's close of a side
                   behind its called reserve R, judged for the funder: a funder that is neither side's key is held to
                   the committee's spread on both sides (review IR4-2), so state the committee's own price
  position deposit --position P --side a|b --amount KAS   anyone adds to the margin of a side in the position
  position withdraw --position P --side a|b --amount KAS --price X --t0 T [--reserve R] [--shade]   a mark (kind 2,
                   docs/DESIGN-MARK-LIVE.md, step 1) by the side in the position: its gain or loss settled, the leg
                   from X, and KAS out of its margin (its floor kept); --amount 0 settles only (a gain of at least the
                   larger of 0.2 KAS and the tolerance of the notional). The reserve behind (R, or its file beside the
                   position's) pays a gain only from free coins, the same move kept free for every other row it keeps:
                   the tool states it only where it would pay now. One leg, with a holding fee or without; of
                   several legs (two to four, one a market) --prices X,Y,... one a leg, applied by
                   KpfBiApplyWithdrawLegsBehind; both sides behind of several legs is not built
  position mark --position P --price X --t0 T [--reserve R] [--shade]   the same by the side behind its reserve, which
                   takes nothing out: its gain banked in its reserve as room for new trades
  position mark --position P --side a|b --price X --t0 T [--reserve RA --reserve RB] [--settle-script S] [--shade]
                   both sides behind (docs/DESIGN-MARK-LIVE.md, step 3): the side said marks its gain, taking nothing
                   out; nothing moves in the position; the other side's reserve pays the gain into the side's own when
                   applied. Both reserves are read (or their files beside the position's): the tool states it only
                   where the one pays and the other takes it now; S a copy of KpfResSettleBilateral of the library
  position withdraw ... --cut UNITS [--amount KAS | --leave KAS], position mark ... --cut UNITS   a PART
                   (docs/DESIGN-PORTS-LIVE.md, \"As built, parts on the 249 form (P2)\"; `position exit --units N`):
                   the mark that also cuts the one leg by UNITS (1 to all less one), entered again at X; both counter
                   margins scaled to what stays; every reserve behind takes the piece out at X (its floor among it);
                   a side in the position takes out nothing (--amount 0) or up to what is above its floor on what
                   stays (all of it by default), a side behind nothing, and a side behind that lost may part too (its
                   own reserve pays); told before it is signed what moves, the floor on what stays, each reserve's
                   floors after it and which tickets end; refused for a side below its own line (review IR16-1). Of
                   several legs, --cut UNITS --leg K cuts leg K
  position merge ... with both sides behind   refused where it would join two markets: the tool keeps one market a
                   position in that cell (a mark of several legs with both sides behind is not built)
  statement apply --statement S [--reserve R | --give-back]   a mark that stood: applied with the reserve behind in one
                   transaction, or the position given back where the reserve does not pay it (the stater's time then
                   t0 + max delay + dispute period + 1: it closes at the next grid time); --give-back one grid step
                   after it could first be applied, by anyone, paid 0.1 KAS of the stater's bond (review IR11-1). Both
                   sides behind: --reserve RA --reserve RB --settle-script S, the apply beside KpfResSettleBilateral;
                   refused where the receiving reserve is called or would not keep its floors (--give-back then)
  position close --both --position P (--price X | --prices X,Y,...) --key OTHER   the two sides sign; the note an
                   end at those prices writes, only where it asks no reserve anything (rebuild D: a gain a reserve owes
                   closes by a statement)
  statement apply|dispute --statement S   its application, its dispute (--point N)
  statement answer --statement S [--at N] [--price-note NOTE --node URL]   the answer of its end (0), of a row (N odd:
                   KpfStmtAnswerRow, or KpfBiAnswerRowHoldingFee of a leg with a fee) or of the price disputed (N = 2i:
                   the citation of a price note of the leg's market at the statement's time, `price write`)
  statement void --statement S   a statement that landed beyond its max delay ended (KpfStmtVoid, the position's 282
                   bytes shown): its stake lost, half to the funder and half burned; the position again
  reserve apply-note --note N --reserve R [--counter C]   the note an end wrote, applied to its reserve; of a claim
                   of a called reserve, its share; a claim to a reserve swept by age shows --counter C, that payee's
                   own claim to the reserve, which must hold all the reserve is owed (review IR4-1)
  reserve deposit --reserve R --amount KAS --lib GENESIS-tx.json --registry REGISTRY-tx.json   its owner adds to what
                   it holds, 0.2 KAS at the least; whose library and registry it is, is read, for the coins are gone
                   where another made them (or --lib-unchecked, --registry-unchecked) (KpfBackedDeposit,
                   a shared script of the library, its signature): with orders resting on it, called or not, its rows
                   and floors as they were; a take of an order on it waits 20 DAA after it lands, a firm end 40
  reserve withdraw --reserve R [--amount KAS]   its owner takes, at once, what it holds beyond the most each leg's
                   other side can gain (a short leg at its market's limit) and thirty days of every fee it pays, while
                   it owes nothing (no gain of its own is counted). Nobody states anything on such a reserve
  position merge --position P --with Q [--alone | --both [--partial FILE]]   two positions of the same two keys and reserves made
                   one, of several legs (KpfBiMergeBehind); who signs as for a bilateral merge; with a holding fee
                   both sign (KpfBiMergeHoldingFeeBehind); refused where two legs of one market and one direction
                   would stand in it (docs/DESIGN-LAYOUT-W3.md, STEP-LEGS: no mark, part or step takes them and no
                   net joins them: keep the two apart); with both sides behind, both sign (--both). Two people:
                   --partial FILE, the other signs last (`key sign --agree-merge`). The loop merges positions with one
                   side behind by default (job merge), and nets them where the job net is named
  leg net --position P --legs I,J [--alone | --both]   two legs of opposite directions set off by the smaller's size
                   (KpfBiNetBehind; with a holding fee KpfBiNetHoldingFeeBehind, the fees of the units that cancel paid
                   at the net); the note of the two pieces is applied with `reserve apply-note`
  position hand-over --position P --side a|b --to KEY [--margin KAS] [--paid KAS] [--leaver-reserve R] [--partial FILE]
                   the side to a newcomer in the position; both keys sign (--key); a leaver behind is paid into its
                   reserve by its note (--paid). A leaver behind shows its reserve (--leaver-reserve, written again as
                   it was) and hands over only where it holds what its owner's withdrawal keeps; otherwise it closes
                   and the newcomer enters. A newcomer behind a reserve does not take a side by hand-over (rebuild D):
                   the leaver closes and the newcomer enters by a match
  offer place --position P --side a|b --price KAS [--gift KAS] [--to KEY]   a side offered (KpfOfferPlaceBilateral)
                   Two or three people: --partial FILE, the newcomer first (with --lib and --registry: the side is
                   another's to sell), then the leaver (`key sign --price KAS`, --out NEXT where the side that stays signs
                   after it) and, of a leaver behind, the side that stays (`key sign --least-margin KAS`)
  offer take --offer O --position P --lib GENESIS-tx.json --registry REGISTRY-tx.json [--delta KAS] [--leaver-reserve R] [--partial FILE]   the side taken by a newcomer in the
                   position (KpfOfferTakeBehind): the leaver paid the price, the margin added since and the note's
                   coins less the gift, into its reserve where it is behind, which is shown (--leaver-reserve) and
                   holds what its owner's withdrawal keeps; a fee owed so far is shown, and taken over. A newcomer
                   behind a reserve does not take an offered side (rebuild D): the leaver closes and it enters by a match.
                   Of a leaver behind the side that stays signs too: --partial FILE, and it signs last. Its buyer, and
                   the newcomer of a hand-over, give the committee and the market's price (offer take: --committee FILE
                   --price KAS | --feed-log FILE; hand-over: --committee FILE --mark KAS), and the reserve that answers for
                   the other side is read (--facing FILE, or beside the position's file): refused where a side stands
                   below its line or that reserve is called or holds less free than the side has gained, --force apart
  A reserve of this form is called by the note it cannot pay: a note that asks more than it holds free of its
                   floors and its claims is paid its legs' floors at once, the rest a claim, and the reserve is called
                   (no price is said for a whole reserve: `reserve call`, `call-close` and `call-end` are not of
                   this form; docs/DESIGN-RESERVE-SOUND.md, rebuild D)
  position close --position P --side a|b (--price X | --prices X,Y,...) --reserve R   anyone closes the side behind
                   the called reserve R (KpfBiStateBehind, R shown and written again as it was): that side's own close
                   at that price, disputable by the position's two sides; the funder states it and holds its bond
  reserve apply-note --note CLAIM --reserve R   the claim of a called reserve is paid its part as due, rows open
                   or not (KpfResCallPayBilateral): what it asks where it counts whole, else the same multiple of its
                   floor as every claim not counted whole, never more than it asks, never first come; once no row has
                   a unit a part below a note's least ends it, nothing signed, where nothing is owed to the reserve,
                   or, of a claim to a reserve, once the reserve and the claim are thirty days old; `--end`: its key
                   ends it at once. The last claim paid or ended ends the call
  reserve back --reserve R   anyone brings back a called reserve that holds what its claims are owed and its floors
                   (KpfResWithdrawBilateral.back, after its owner's `reserve deposit`), in two steps: the first writes
                   when it was called, the second, 3,600 DAA after that, counts every claim whole. Then it is not
                   called again, or, where a share was paid, called until its claims are paid whole
  Not built, refused: a mark of several legs with both sides behind; a key apart, a refund of such an order; a write-off of what
                   claims owe a reserve (`reserve forgo`, `reserve withdraw --forgo`: gone, review IR1-1); at the command
                   line a lapse and a dismiss (the loop sends them).
  LIMITS (docs/DESIGN-IR-CORRECTIONS.md, section 6), told again before every entry of this form is signed:
                   what a reserve promises is no more than what it holds free when your note is applied to it: its owner
                   can pay all it holds free to anyone by an entry far from the market and a true close; a note, of one
                   leg or several, calls it where its rows on the note's side, of every market, would ask more than it
                   then holds free at the note's move, and every claim is then paid one share (one market's move is so
                   taken for its other markets). A side's own close shows the reserve its note asks where it asks more
                   than the position holds; its bond then counts no more than that reserve holds. Prices are checked only where the
                   committee signs: a price disputed and not answered lapses, both bonds back. A claim on a called
                   reserve is guarded only by loops that run with the registry's folder (`executor run --sync-dir`).
                   Where the committee does not sign, the other side of a called reserve's position chooses when its
                   claim is fixed. A statement that lands beyond its max delay loses 0.1 KAS and a quarter of the rest of
                   its side's bond, an honest one too (the whole bond once its stater could state again). Two called
                   reserves that owe each other end only thirty days after nothing moves; a ring of three or more stays
                   called with its dust. A side behind is handed over only where its reserve holds what its owner's
                   withdrawal keeps.
  WATCH (docs/DESIGN-IR-CORRECTIONS.md, \"As built, the tool's open items\"), told again before every entry of this form:
                   the bond rate r (--bond-bps) sets where a lie breaks even: it loses on average only where it is
                   caught and answered more than 1/(1 + 2r) of the time (0.833 at 1,000 basis points, 0.980 at 100,
                   0.9998 at 1). A loop that holds no committee's price of a time disputes a price in the stater's
                   favour only beyond the most spread a citation carries and its margin (28 basis points at a
                   tolerance of 50), against it beyond the tolerance and its margin (66): a wrong price inside stands
                   unless disputed by hand. A loop lapses an unanswered point in the round it may be. A watch's
                   funder holds the bonds of a lie on every position it watches at once (a reserve of 100 KAS facing
                   ten positions: 200 KAS at 1,000 basis points).
";

/// The one wording of what this piece does not build.
pub(crate) fn not_built(what: &str) -> String {
    format!("REFUSED: {what} is not built (docs/DESIGN-RESERVE-EITHER-SIDE.md, 9.7)")
}

/// The flags of `buy`/`sell --reserve` of this form, held where the file given is no reserve of it (the 171-byte
/// family's reserve, refused after: `entrance::legacy_171`).
pub(crate) fn trade_flags(a: &Args) -> R<()> {
    net_of(a, &["market", "units", "price", "reserve", "dir", "rest", "positions", "coins-only", "anchor", "registry", "registry-unchecked", "market-unchecked", "lib", "lib-unchecked", "script", "scripts", "dispute-period", "bond-bps", "take", "min-fill", "tip", "expiry", "fee-bps", "force", "market-only", "daa"]).map(|_| ())
}

/// The flags of a reserve's command of this form, held where the file given is not of this form (the 171-byte family's,
/// refused after: `entrance::legacy_171`).
pub(crate) fn reserve_flags(cmd: &str, a: &Args) -> R<()> {
    let flags: &[&str] = match cmd {
        "reserve open" => &["form", "market", "held", "lib", "lib-unchecked", "bond-bps", "anchor", "registry", "registry-unchecked", "market-unchecked", "script"],
        "reserve deposit" => &["reserve", "amount", "script", "lib", "lib-unchecked", "registry", "registry-unchecked"],
        "reserve withdraw" => &["reserve", "amount", "script"],
        "reserve apply-note" => &["note", "reserve", "script", "end", "counter"],
        _ => &["reserve", "script"],
    };
    net_of(a, flags).map(|_| ())
}

/// The kind of this form the file at `path` is of, if it is one.
pub(crate) fn kind_of(path: &str) -> Option<String> {
    read_json(path).ok()?.get("either")?.as_str().map(String::from)
}

/// The command `cmd`, where a file it is given is of this form (`None`: not this form's; the built commands serve it).
pub(crate) fn route(cmd: &str, a: &Args) -> Option<R<()>> {
    let k = |flag: &str| a.get(flag).and_then(kind_of);
    let r = match cmd {
        "reserve open" if a.get("form") == Some("bilateral") => reserve_open(&without_form(a)),
        "order place" if a.has("reserve") || a.has("takes-behind") => place(a, None).map(|_| ()),
        "buy" | "sell" if k("reserve").as_deref() == Some("reserve") => trade(a, cmd == "buy"),
        "order match" if k("long").is_some() || k("short").is_some() => match_cmd(a),
        "order cancel" if k("order").is_some() => cancel(a),
        "order refund" if k("order").is_some() => Err(not_built("a refund of an order of tag 32 written by a loop at the command line (KpfOrderCancel serves it; its owner cancels it, and `order refund` refunds an order that `order place` wrote)")),
        "position close" if k("position").is_some() && a.has("both") => close_both(a),
        "position close" if k("position").is_some() => state(a, KIND_POSITION_CLOSE),
        "position liquidate" if k("position").is_some() => state(a, KIND_POSITION_LIQUIDATE),
        "position deposit" if k("position").is_some() => deposit(a),
        "position merge" if k("position").is_some() => merge(a),
        "leg net" if k("position").is_some() => net_legs(a),
        "position hand-over" if k("position").is_some() => hand_over(a),
        "offer place" if k("position").is_some() => offer_place(a),
        "offer take" if k("position").is_some() => offer_take(a),
        // (A mark, docs/DESIGN-MARK-LIVE.md, step 1: `position withdraw` of a side in the position, `--amount 0` to
        // settle only; `position mark` of a side behind, which withdraws nothing. `position mark` of any other file is
        // the 171-byte family's, refused.)
        // (A part, docs/DESIGN-PORTS-LIVE.md 3.3 and "As built, parts on the 249 form (P2)": the mark with `--cut UNITS`.)
        "position withdraw" if k("position").is_some() => mark_cmd(a, false),
        "position mark" if k("position").is_some() => mark_cmd(a, true),
        "statement apply" if k("statement").is_some() => apply(a),
        "statement dispute" if k("statement").is_some() => dispute(a),
        "statement answer" if k("statement").is_some() => answer(a),
        "statement void" if k("statement").is_some() => void(a),
        "statement lapse" | "statement dismiss" | "statement kill" if k("statement").is_some() => Err(not_built(&format!("`{cmd}` of a statement on a position with a side behind, at the command line (the built scripts serve it; the loop sends a lapse and a dismiss)"))),
        "reserve apply-note" if k("note").is_some() => note_apply(a),
        "reserve call" | "reserve call-close" | "reserve call-end" if k("reserve").is_some() || k("position").is_some() => Err("REFUSED: a reserve of this form is called by the note it cannot pay, not by a statement: apply the note (`reserve apply-note`); its positions are closed by either side or, once it is called, by anyone (`position close --reserve R`) (docs/DESIGN-RESERVE-EITHER-SIDE.md, \"The call, written again\")".into()),
        "reserve back" if k("reserve").is_some() => back(a),
        "reserve withdraw" if k("reserve").is_some() && a.has("forgo") => Err(FORGO_GONE.into()),
        "reserve forgo" if k("reserve").is_some() => Err(FORGO_GONE.into()),
        "reserve withdraw" if k("reserve").is_some() => withdraw(a),
        "reserve deposit" if k("reserve").is_some() => deposit_reserve(a),
        "show" if k("object").is_some() => show(a),
        _ => return None,
    };
    Some(r)
}

fn without_form(a: &Args) -> Args {
    let mut b = a.clone();
    b.unset("form");
    b
}

fn net_of(a: &Args, extra: &[&str]) -> R<Network> {
    only(a, extra)?;
    let said = a.get("network").unwrap_or("testnet-10");
    match Network::parse(said) {
        Ok(Network::Testnet10) => Ok(Network::Testnet10),
        Err(x) if a.has("submit") || a.has("node") => Err(format!("REFUSED: positions with a side behind a reserve are sent to testnet-10 alone, never to `{said}`: {x}")),
        Err(x) => Err(x.to_string()),
    }
}

// ---------------------------------------------------------------- files

pub(crate) struct Got {
    pub(crate) f: ObjFile,
    pub(crate) lib: [u8; 32],
}

impl Got {
    pub(crate) fn live<T>(&self, s: T) -> OLive<T> {
        OLive { s, value: self.f.amount, id: Some(self.f.covenant_id), op: self.f.op, daa: self.f.daa.unwrap_or(0) }
    }
}

/// The object of this form of the file at `path`, as every bilateral object's (`bilateral_cmds::load`: held to the
/// script its output pays to and to the least its state says); the watch and the Indexer write and read the same files.
fn got(path: &str, node: &mut N, net: Network) -> R<(Got, EitherObj)> {
    let l = bc::load(path, node, net)?;
    let BilateralObj::Either(o) = l.obj else { return Err(format!("{path} is not the file of an object of a reserve on either side")) };
    Ok((Got { f: l.f, lib: l.lib }, o))
}

pub(crate) fn reserve_at(path: &str, node: &mut N, net: Network) -> R<(Got, Reserve, [u8; 32])> {
    match got(path, node, net)? {
        (g, EitherObj::Reserve { r, seed }) => Ok((g, r, seed)),
        _ => Err(format!("{path} is not the file of a reserve of a bilateral registry")),
    }
}

/// The order of the file at `path`, of either file of an order of the one book (an order of a side in the position that
/// `order place` wrote, or an order of tag 32 of this form's): the one state (docs/DESIGN-ONE-BOOK.md, 2).
fn order_at(path: &str, node: &mut N, net: Network) -> R<(Got, EitherOrder, bc::Book)> {
    let v = read_json(path)?;
    let l = bc::load(path, node, net)?;
    let o = match &l.obj {
        BilateralObj::Either(EitherObj::Order(o)) => *o,
        BilateralObj::Order(o) => EitherOrder::of_side(o),
        _ => return Err(format!("{path} is not the file of an order")),
    };
    let t = if v.get("template").is_none() && !o.behind() {
        bc::order_terms(&l, path, &[]).ok_or_else(|| format!("{path}: no `template`, and its folder keeps no terms of its hash"))?
    } else {
        let hex = v.get("template").and_then(Value::as_str).ok_or_else(|| format!("{path}: no `template`: the terms of the order's hash are not known (`registry sync --market FILE` keeps them)"))?;
        let t = bc::Book::read(&from_hex(hex).map_err(e)?).map_err(e)?;
        if t.hash() != o.tpl {
            return Err(format!("{path}: the terms are not the order's"));
        }
        t
    };
    Ok((Got { f: l.f, lib: l.lib }, o, t))
}

fn position_at(path: &str, node: &mut N, net: Network) -> R<(Got, Either)> {
    match got(path, node, net)? {
        (g, EitherObj::Position(p)) => Ok((g, p)),
        _ => Err(format!("{path} is not the file of a position with a side behind")),
    }
}

/// The statement (or its dispute) of the file at `path`: what it says, the position as it binds it, and the dispute.
fn statement_at(path: &str, node: &mut N, net: Network) -> R<(Got, Statement, PosWithdraw, Either, Option<Pointed>, EitherNote)> {
    let (g, o) = got(path, node, net)?;
    let (on, st, said, q, n) = match o {
        EitherObj::Statement { on, st, said, note } => (on, st, said, None, note),
        EitherObj::Pointed { on, q, said, note } => (on, q.st, said, Some(q), note),
        _ => return Err(format!("{path} is not the file of a statement on a position with a side behind")),
    };
    let tk = PosWithdraw::read(&said).ok_or("the statement's said")?;
    Ok((g, st, tk, on, q, n))
}

fn note_at(path: &str, node: &mut N, net: Network) -> R<(Got, EitherNote, Vec<XLeg>, Vec<Option<HoldingFee>>)> {
    match got(path, node, net)? {
        (g, EitherObj::Note { n, legs, fees }) => Ok((g, n, legs, fees)),
        _ => Err(format!("{path} is not the file of a note of this form")),
    }
}

/// What a file of this form says beside its object (`bilateral_cmds::write_bilateral`): its word (`either`), and for a
/// reader by eye the ids, keys and amounts it carries.
pub(crate) fn file_fields(o: &EitherObj, v: &mut Value) {
    v["either"] = Value::from(o.word());
    let mut set = |k: &str, x: Value| v[k] = x;
    match o {
        EitherObj::Reserve { r, seed } => {
            set("sid", Value::from(to_hex(&r.sid)));
            set("owner", Value::from(to_hex(&r.owner)));
            set("held", Value::from(r.held));
            set("seed", Value::from(to_hex(seed)));
        }
        EitherObj::Order(o) => {
            set("sid", Value::from(to_hex(&o.sid)));
            set("owner", Value::from(to_hex(&o.owner)));
        }
        EitherObj::Note { n, .. } => {
            set("sid", Value::from(to_hex(&n.sid)));
            set("payee", Value::from(to_hex(&n.payee)));
            set("key", Value::from(to_hex(&n.key)));
            set("asked", Value::from(n.asked));
        }
        o => {
            if let Some(p) = o.position() {
                set("sid_a", Value::from(to_hex(&p.sid_a)));
                set("sid_b", Value::from(to_hex(&p.sid_b)));
            }
        }
    }
}

/// What a transaction made of this form, written as a file.
enum Made {
    Reserve(usize, Reserve, [u8; 32]),
    Order(usize, EitherOrder, bc::Book),
    Position(usize, Either),
    Statement(usize, Statement, Vec<u8>, Either, EitherNote),
    Pointed(usize, Pointed, Vec<u8>, Either, EitherNote),
    Note(usize, EitherNote, Vec<XLeg>, Vec<Option<HoldingFee>>),
}

/// The files of what `tx` made, written as every bilateral object's are (`bilateral_cmds::write_bilateral`).
fn write_made(tx: &Transaction, made: &[Made], lib: &[u8; 32], net: Network, dir: &Path) -> R<Vec<String>> {
    let x = BilateralObj::Either;
    let m2: Vec<Made2> = made
        .iter()
        .map(|m| match m {
            Made::Reserve(i, r, seed) => Made2::Obj(*i, x(EitherObj::Reserve { r: *r, seed: *seed }), None),
            Made::Order(i, o, t) => Made2::Obj(*i, x(EitherObj::Order(*o)), Some(*t)),
            Made::Position(i, p) => Made2::Obj(*i, x(EitherObj::Position(p.clone())), None),
            Made::Statement(i, st, said, on, n) => Made2::Obj(*i, x(EitherObj::Statement { on: on.clone(), st: *st, said: said.clone(), note: *n }), None),
            Made::Pointed(i, q, said, on, n) => Made2::Obj(*i, x(EitherObj::Pointed { on: on.clone(), q: *q, said: said.clone(), note: *n }), None),
            Made::Note(i, n, legs, fees) => Made2::Obj(*i, x(EitherObj::Note { n: *n, legs: legs.clone(), fees: fees.clone() }), None),
        })
        .collect();
    bc::write_bilateral(tx, &m2, lib, net, dir)
}

/// Verifies, prints, saves and (with `--submit`) sends; then the files of what it made (under `dry-run/` unless the node
/// accepted it).
#[allow(clippy::too_many_arguments)]
fn done(a: &Args, title: &str, sg: &OSigned, net: Network, node: &mut N, lib: &[u8; 32], made: &[Made], scripts: &[Made2]) -> R<Vec<String>> {
    let submit = a.has("submit");
    let ok = kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok();
    let r = finish_signed(a, title, sg, net, node, submit && ok);
    if !ok {
        return r.map(|_| vec![]);
    }
    let mut paths = vec![];
    if !a.has("no-save") {
        let dir = out_dir(a, !(submit && r.is_ok()));
        paths = write_made(&sg.tx, made, lib, net, &dir)?;
        bc::write_bilateral(&sg.tx, scripts, lib, net, &dir)?;
    }
    r.map(|_| paths)
}

// ---------------------------------------------------------------- what a side is told

/// What a side is told of its cell before it signs (9.5; RE-2): what backs its gain, in true words.
pub(crate) fn told(behind: bool, faces_behind: bool) -> Vec<String> {
    let mut v = vec![format!("THE CELL: your side {}; the other side {} (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9: the shape's entry and end, uncalled, with part payments to a key; testnet only)", if behind { "behind your reserve" } else { "in the position" }, if faces_behind { "may be behind its own reserve" } else { "in the position" })];
    if behind {
        v.push("  what backs your side: your reserve, over every leg it backs, whoever each faces; your reserve takes the leg only beside this order of yours, at its price and units, and only where its gate passes (KpfResTakeLeg)".into());
        v.push("  what you are paid: where you win against a side in the position, its margin pays your gain into your reserve as far as it goes, and your reserve bears the rest; against a side behind, the other reserve pays your gain into yours as far as it holds, and the rest is a claim owed to your reserve, counted there (your withdrawal does not wait on it: what comes in later is yours as it comes, unless your reserve is called)".into());
        v.push("  you are never liquidated in the position; your line is your reserve's requirement; you close by your own key at any time".into());
    } else {
        v.push("  what backs your gain: the other side's reserve. Your floor, 5 % of your trade's value at entry (the market's maintenance where higher) and thirty days of a holding fee it owes you, is kept for you in it and paid at once when your close is applied, whatever its owner does; beyond your floor you are paid from what it holds free then, and where it cannot pay, it is called and your claim is paid the same multiple of its floor as the others', never more than it asks, never first come. Your counter margin is met by that reserve's gate and its floor at the entry, not by coins".into());
        v.push("  your measure: your margin and your whole gain; you are not liquidated while you win, and you close by your own key at any time, for the liquidation fee into the other side's reserve below your maintenance and the tolerance more. No margin is added to this position in the first piece".into());
    }
    v.extend(limits_told());
    v
}

/// The line told before signing, of rebuild D (docs/DESIGN-RESERVE-SOUND.md, section 10): what a reserve keeps for the
/// side facing it whatever its owner does, and what it does not. Printed by `order place` of tag 32, `buy` and `sell`
/// that face a reserve (in `limits_told`), and `show` of a reserve.
pub(crate) const TOLD_FLOOR: &str = "  KEPT FOR YOU WHATEVER THE RESERVE'S OWNER DOES: when your trade ends, the reserve pays your gain up to your floor, once your close is applied: 5 % of your trade's value at entry (5 KAS on a 100 KAS trade; the market's maintenance where higher), whatever counter margin your order asks, plus thirty days of any holding fee it owes you. Your own margin is yours. BEYOND YOUR FLOOR NOTHING IS SURE. You are paid from what the reserve holds free when your close is applied, and its owner can give that away. Every price the reserve trades at was open to anyone for a minute before it counted: that sends a bad price to whoever trades first, not to the owner's friend; but the coins still leave the reserve, and its owner can still give them away out of spite (your loop takes such a price where it can: `executor run --keys`). If the reserve cannot pay every gain, each is paid its floor and then the same multiple of its floor as the others, never more than it asks. A holding fee owed past thirty days is a gain beyond your floor. A close you and the owner both sign pays nothing out of the reserve: a gain it owes you closes by a statement (about 75 seconds and a bond). A false price on your own position is yours to dispute, as on any position";

/// `TOLD_FLOOR`, as `show` of a reserve prints it.
pub(crate) fn told_floor() -> Vec<String> {
    vec!["what it promises the other sides of its positions (docs/DESIGN-RESERVE-SOUND.md, section 10):".into(), TOLD_FLOOR.into()]
}

/// The limits a side is told before it signs an entry of a position with a side behind a reserve
/// (docs/DESIGN-IR-CORRECTIONS.md, section 6, and the plain line of the founder's decision 4): what holds where no
/// correction exists, or until one is built. Said by the commands that sign such an entry, before they sign, and in the
/// help.
pub(crate) fn limits_told() -> Vec<String> {
    vec![
        "LIMITS, before you sign (docs/DESIGN-IR-CORRECTIONS.md, section 6; testnet only, nothing of worth):".into(),
        TOLD_FLOOR.into(),
        "  a note is paid whole beyond its floor only where the reserve would still hold free what every row it keeps on the note's side, of every market, would ask beyond those rows' floors at the note's move; otherwise it calls the reserve (review IR5-2, rebuild D). One market's move is so taken for the reserve's other markets on that side: a reserve with legs in several markets can be called by one market's move while it could pay; anyone brings it back before any share. Its take's gate reads every row, each at what its legs were entered at, not at the market. Look at its floors and its free coins (`show --object RESERVE`) before you sign".into(),
        "  prices are checked only where the committee signs: a price the other side states loses its bond only where it is disputed and answered with the committee's price note; disputed and not answered it lapses, both bonds back, and the other side may state again 2,601 DAA later".into(),
        "  a claim on a called reserve is guarded only by loops that run with the registry's folder (`executor run --sync-dir DIR`): run one, or a delegate".into(),
        "  where the committee does not sign, the other side of a called reserve's position chooses when its claim is fixed: a share can fall (in review IR1's book from 13.3 KAS to 6.14)".into(),
        "  a statement on a position of 249 bytes that lands beyond its max delay loses 0.1 KAS and a quarter of the rest of its side's bond (to the other side's margin where it is in the position, burned otherwise; anyone's close, of its whole bond), an honest one too; what it staked beyond that on what its note asks comes back; once its stater could state again, the whole bond: with --node the tool states at the node's fee estimate".into(),
        "  two called reserves that owe each other end only thirty days after nothing moves between them; three or more that owe each other in a ring stay called while no claim's part reaches a note's least, under 0.2 KAS a claim (review IR4-1)".into(),
        "  a side behind a reserve is handed over, or its offer taken, only where its reserve holds what its owner's withdrawal keeps (every leg it backs at the most its other side can gain): otherwise the side closes and the newcomer enters. A newcomer behind a reserve takes no side by hand-over or offer: it enters by a match (rebuild D)".into(),
        "  anyone's close of a side behind a called reserve is answered WRONG beyond the committee's spread on either side where its stater is neither side's key (review IR4-2): it is stated at the committee's own price of that time".into(),
        "  a statement's bond counts what its note asks of another's reserve no further than that reserve holds when the statement lands: a side's own close that asks it more than the position holds shows that reserve, spending its output and writing it again as it was (review IR5-3, IR5-4). Coins that come into the reserve before the note is applied may pay the note more than its bond counted; anyone's close of a called reserve's side whose note asks the other side's reserve stakes the whole ask".into(),
    ]
}

// ---------------------------------------------------------------- the commands

fn reserve_open(a: &Args) -> R<()> {
    let net = net_of(a, &["market", "held", "lib", "lib-unchecked", "bond-bps", "anchor", "registry", "registry-unchecked", "market-unchecked", "script"])?;
    let mut node = connect(a)?;
    bc::market_for_money(a)?;
    let lib = bc::lib_of(a)?;
    let (t, _market, committee, _scale, _pmax) = crate::ccmds::market_parts(a.need("market")?)?;
    let anchor = bc::anchor_bilateral_of(a, &lib, &mut node, net)?;
    let s = bc::script_in(a, &lib, "KpfResOpenBilateral", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, r) = eb::reserve_open_bilateral(&lib, &anchor, &s, t, committee, fk, price(a, "held")?, int_or(a, "bond-bps", 1_000)?, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let seed = kpf_protocol::thin_build::reserve_seed(&anchor);
    println!("a reserve of a bilateral registry: it backs a side of positions of 249 bytes, never one of 171; id {}, holding {} KAS; its owner is the funder", &to_hex(&r.sid)[..16], fmt_kas(r.held as i128));
    println!("no statement is made on it (its dispute period is nothing): nobody states a withdrawal of it, and no price is said for it; a note it cannot pay from what it holds free calls it. Its owner withdraws at once what it holds beyond what its legs keep, while it owes nothing (`reserve withdraw`)");
    println!("a side facing it that states its own close shows it where the close asks it more than the position holds: that spends its output and writes it again as it was (no script reads an output it does not spend), so a transaction of the reserve built at that moment is refused and built again (review IR5-4)");
    let sg = b.sign(&keys).map_err(e)?;
    done(a, "reserve open (KpfResOpenBilateral)", &sg, net, &mut node, &lib, &[Made::Reserve(0, r, seed)], &[Made2::Script(1, "KpfResOpenBilateral"), Made2::Obj(2, BilateralObj::Anchor, None)]).map(|_| ())
}

/// `order place --reserve MINE` / `--takes-behind`, and `buy`/`sell --reserve MINE` (`buy` some: the direction).
fn place(a: &Args, buy: Option<bool>) -> R<Vec<String>> {
    let net = net_of(a, &["market", "direction", "units", "price", "margin", "tip", "counter-margin-bps", "margin-cap-bps", "min-fill", "expiry", "positions", "coins-only", "takes-behind", "reserve", "anchor", "registry", "registry-unchecked", "market-unchecked", "lib", "lib-unchecked", "script", "dispute-period", "bond-bps", "fee-bps", "market-only", "apart", "daa"])?;
    if a.has("apart") {
        return Err(not_built("a key apart on an order of tag 32"));
    }
    // The mark by default, as every order of the one book has it (docs/DESIGN-STEP2-LEGS.md 3.1): 10 more on the direction;
    // --market-only keeps its position to this market.
    let marked = !a.has("market-only");
    crate::ccmds::book_open(a.need("market")?)?;
    bc::market_for_money(a)?;
    let mut node = connect(a)?;
    let (t, market, committee, scale, price_max) = crate::ccmds::market_parts(a.need("market")?)?;
    let tpl = BilateralTerms { t, market, committee, scale, price_max, dispute_period: int_or(a, "dispute-period", 600)?, bond_bps: int_or(a, "bond-bps", 1_000)? };
    tpl.tool_check().map_err(e)?;
    let way = match (buy, a.get("direction")) {
        (Some(true), _) | (None, Some("long")) => LONG,
        (Some(false), _) | (None, Some("short")) => SHORT,
        (None, w) => return Err(format!("--direction is long or short, not `{}`", w.unwrap_or(""))),
    };
    // (One book a market: the order's number, what this side pays a day, the one reader of `--fee-bps`;
    // docs/DESIGN-ONE-BOOK.md, 2.)
    let book = bc::Book::of(tpl);
    let fee_h = crate::entrance::fee_bps_signed(a, true)?.unwrap_or(0);
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let reserve = match a.get("reserve") {
        Some(p) => Some(reserve_at(p, &mut node, net)?),
        None => None,
    };
    if let Some((_, r, _)) = &reserve {
        if r.owner != fk {
            return Err("REFUSED: --reserve is a reserve of another key: a side is behind a reserve of its own alone, placed by its owner's key (KpfResTakeLeg refuses any other)".into());
        }
        if r.sid != kpf_protocol::reserve::reserve_sid(&reserve.as_ref().expect("a reserve").2, &committee, &kpf_protocol::bilateral::terms_bytes(&tpl.t), &tpl_periods(&tpl)) {
            return Err("REFUSED: the reserve's committee, terms and periods are not the market's and these: it takes no leg of these terms (open a reserve with this market's file and the same --dispute-period and --bond-bps)".into());
        }
    } else if !a.has("takes-behind") {
        return bc::place_cmd(a).map(|_| vec![]);
    }
    let behind = reserve.is_some();
    let takes = !(behind && a.has("coins-only"));
    for s in told(behind, takes) {
        println!("{s}");
    }
    if let Some(w) = crate::entrance::epoch_told(tpl.t.late_daa, tpl.dispute_period, crate::ccmds::committee_epoch_of(a.need("market")?)) {
        println!("{w}");
    }
    for s in crate::entrance::watch_told(tpl.bond_bps, tpl.t.g_bps, tpl.t.late_daa, tpl.dispute_period, false) {
        println!("{s}");
    }
    if let Some(w) = crate::ccmds::limit_warning(a.need("market")?) {
        println!("WARNING: {w}");
    }
    let left = parse_amount(a.need("units")?, scale)?;
    let margin = if behind { BEHIND_LEAST * int_or(a, "positions", 1)?.max(1) } else { price(a, "margin")? };
    let tip = if a.has("tip") { price(a, "tip")? } else { 0 };
    let min_fill = if a.has("min-fill") { parse_amount(a.need("min-fill")?, scale)? } else { 0 };
    // (A fee order expires a day after its placement unless --expiry says otherwise: a match held back starts the
    // leg's fee from the later order's landing, and the thirty days a reserve that pays holds are an amount fixed at
    // the take. Review T41-8.)
    let expiry = if a.has("expiry") || fee_h == 0 {
        int_or(a, "expiry", 0)?
    } else {
        match crate::ocmds::now(a, &mut node) {
            Ok(now) => {
                println!("a fee order: it expires a day from now, at DAA {} (--expiry to say otherwise), so that nobody matches it late{}", now as i64 + 864_000, if a.has("reserve") { "; behind a reserve, from its expiry anyone may refund it, its reserve shown, and the loops of the sides facing your reserve do (it is firm until two minutes after it lands; until it is refunded it stays takeable, and the tool matches no fee order a day after it landed)" } else { "" });
                now as i64 + 864_000
            }
            Err(_) => {
                println!("a fee order WITH NO EXPIRY (the present is not known: give --daa or --node, or --expiry): a match held back starts its fee from its landing");
                0
            }
        }
    };
    let o = EitherOrder { tpl: book.hash(), owner: fk, sid: reserve.as_ref().map(|r| r.1.sid).unwrap_or(NONE), direction: way + if takes { TAKES_BEHIND } else { 0 } + if marked { ORDER_MARK } else { 0 }, left, price: price(a, "price")?, margin, tip, counter_margin: int_or(a, "counter-margin-bps", 0)?, margin_cap: int_or(a, "margin-cap-bps", 0)?, min_fill, expiry, fee: fee_h, first: 0, seed: crate::bilateral_cmds::fresh_seed() };
    o.check().map_err(e)?;
    if marked {
        println!("MARKED: its position may be merged with others of the same two keys and reserves in every market whose orders were marked too (--market-only keeps it to this market)");
    } else {
        println!("in this market alone (--market-only): its position is merged only with positions of this market");
    }
    if behind {
        // (The exposure rule, docs/RESEARCH-RESERVE-EXPOSURE.md: a counter margin above the maintenance, or an expiry
        // inside the rest and the 600 DAA after it, leaves an order no take accepts.)
        let cap = kpf_protocol::either::counter_margin_cap(&tpl.t);
        if o.counter_margin > cap {
            return Err(format!("REFUSED: an order behind a reserve asks the other side at most {cap} basis points of counter margin, the maintenance (the exposure rule: every order standing on the book accepts it, so any of them may take yours); --counter-margin-bps {} would be taken by no match", o.counter_margin));
        }
        if o.expiry != 0 {
            let open = REST_DAA + OPEN_DAA;
            match crate::ocmds::now(a, &mut node) {
                Ok(now) if o.expiry < now as i64 + open + EXPIRY_ROOM => return Err(format!("REFUSED: an order behind a reserve stays takeable {OPEN_DAA} DAA after its rest of {REST_DAA}: its expiry is at least {open} DAA after it lands, and it lands after now ({now}): --expiry {} is before {} (the room of {EXPIRY_ROOM} DAA for its landing). No match would take it", o.expiry, now as i64 + open + EXPIRY_ROOM)),
                Ok(_) => {}
                Err(_) => println!("its expiry, DAA {}, is at least {open} DAA after the order lands, or no match takes it (the present is not known here: --daa or --node)", o.expiry),
            }
            println!("{}", told_expiry(o.expiry));
        }
        println!("your side behind reserve {}: it brings {} KAS, one least of 1 KAS for each position it enters, and no margin", &to_hex(&o.sid)[..16], fmt_kas(margin as i128));
        println!("{TOLD_WAIT}");
    }
    for line in fee_told(&book, fee_h, behind, left, o.price) {
        println!("{line}");
    }
    println!("{}", crate::entrance::one_book_told(fee_h));
    let lib = match &reserve {
        // (The reserve's file names its library, and is whoever wrote it's word as the anchor's is.)
        Some((g, _, _)) if a.has("lib") || !a.has("lib-unchecked") => {
            let lib = crate::partial::lib_or_anchors(a)?;
            if lib != g.lib {
                return Err("REFUSED: --reserve is of another library than --lib names. Nothing is sent".into());
            }
            lib
        }
        Some((g, _, _)) => {
            println!("WARNING: the library {} is the one the reserve's file names, and its genesis was NOT checked (--lib-unchecked)", &to_hex(&g.lib)[..16]);
            g.lib
        }
        None => crate::partial::lib_or_anchors(a)?,
    };
    let anchor = bc::anchor_bilateral_of(a, &lib, &mut node, net)?;
    let s = bc::script_in(a, &lib, "KpfOrderPlace", &mut node, net)?;
    let b = eb::place_behind(&lib, &anchor, &s, &o, &book.bytes(), Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    let paths = done(a, "order place (KpfOrderPlace)", &sg, net, &mut node, &lib, &[Made::Order(0, o, book)], &[Made2::Script(1, "KpfOrderPlace"), Made2::Obj(2, BilateralObj::Anchor, None)])?;
    if buy.is_some() {
        println!("NOTE: with no --dir (the book) `{}` with your reserve places this order at your limit and matches nothing at once: from a minute after it lands anyone may match it (`order match`)", if buy == Some(true) { "buy" } else { "sell" });
    }
    Ok(paths)
}

/// The room left for an order's landing where its expiry is checked against the present at its placement: 100 DAA.
const EXPIRY_ROOM: i64 = 100;

/// The exposure rule's line (docs/RESEARCH-RESERVE-EXPOSURE.md, section 10), told before an order behind a reserve is
/// signed: `order place --reserve`, `buy` and `sell` with a reserve.
pub(crate) const TOLD_WAIT: &str = "THE WAIT (docs/RESEARCH-RESERVE-EXPOSURE.md): your order can be traded one minute (600 DAA) after it lands, and then by anyone, at its own limit. A price far from the market is a gift to whoever trades first. IT IS FIRM: you cannot cancel it, or change its price, until two minutes (1,200 DAA) after it lands. What rests of it after a part is filled is a new order: it waits a minute again and is firm again for two minutes from its landing, so that a part nobody else saw coming cannot end the wait of the rest (review IR10-3); a new price waits again. Its terms are shown whole when it is placed; it asks the other side the maintenance of counter margin and no more; an expiry is at least 1,200 DAA after it lands, and from it anyone may refund the order";

/// The firm order (review IR9-1), told where an order behind a reserve is cancelled.
pub(crate) const TOLD_FIRM: &str = "an order behind a reserve is firm: its owner cancels it no sooner than 1,200 DAA (two minutes) after it landed and 40 DAA after its reserve's output did, its reserve shown beside it and written again as it was; from its expiry, where it has one, anyone may refund it on the same terms (review IR10-2)";

/// What an order behind a reserve's expiry does (review IR10-2): from it anyone refunds the order, its reserve shown,
/// no sooner than its firm time; until refunded it stays takeable.
pub(crate) fn told_expiry(expiry: i64) -> String {
    format!("its expiry, DAA {expiry}: from then anyone may refund it, its reserve shown and written again as it was (no sooner than its firm time), and the loops of the sides that face its reserve do; until it is refunded or cancelled it stays takeable, at its own limit")
}

/// The most a fee order's landing may stand before its match (review T40-3): a day, so that the thirty days of the
/// fee a reserve that pays holds are twenty-nine at the least from the leg's first block.
pub(crate) const FEE_CLOCK_AGE_MAX: i64 = 864_000;

/// What a side whose fee number is `mine` is told before it signs (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The holding fee";
/// docs/DESIGN-ONE-BOOK.md): what it pays or is paid a day at its limit where its order rests, when the fee is paid, and
/// where it is behind and pays, what its reserve keeps.
fn fee_told(book: &bc::Book, mine: i64, behind: bool, units: i64, limit: i64) -> Vec<String> {
    if mine == 0 {
        return vec![];
    }
    let unit = kpf_protocol::bilateral::unit_fee(limit, mine).map(|u| u.abs()).unwrap_or(0);
    let day = kpf_protocol::bilateral::worth(units, unit, book.terms.scale);
    let mut v = vec![format!("A HOLDING FEE: your number is {} bp a day: where your order rests you {} {} bp of the match's price a unit a day, {} KAS a day at your limit for these units (the match's price sets it); where it crosses an older order, that order's fee, never more than yours; counted from the later order's landing; it is paid where the leg leaves (a close, a liquidation, a close by both, a net), in the end's gain; one signed number the two sides agree, the same rule whoever keeps a reserve", crate::entrance::bp2(mine), if mine > 0 { "pay" } else { "are paid" }, crate::entrance::bp2(mine.abs()), fmt_kas(day as i128))];
    if behind && mine > 0 {
        v.push(format!("  your reserve keeps, while the leg is open, thirty days of the fee, about {} KAS (its gate asks it at the entry, and your withdrawal leaves it); the fee counts on after them", fmt_kas((day as i128) * kpf_protocol::either::FEE_HELD_DAYS as i128)));
    }
    if mine < 0 {
        v.push("  what you are paid is in your gain: from a reserve behind the other side, thirty days of it held there from the leg's clock (beyond them a note that asks more than that reserve holds free pays nothing and calls it, your claim then paid one share; and its owner's withdrawal can take what would pay it: close and enter again to have thirty days held anew); from a side in the position as far as its margin goes".into());
    }
    v
}

/// The max delay, a dispute period of nothing and the bond rate, as a reserve of this form's id is of them (27 bytes).
fn tpl_periods(t: &BilateralTerms) -> Vec<u8> {
    [t.t.late_daa, 0, t.bond_bps].iter().flat_map(|v| [&[0x08u8][..], &kpf_protocol::state::sm8(*v)].concat()).collect()
}

/// `reserve withdraw` of a reserve of this form: its owner takes `--amount` (by default all it holds beyond what every
/// unit it backs is worth at its market's limit) while it owes nothing (`KpfResWithdrawBilateral`, review T39).
fn withdraw(a: &Args) -> R<()> {
    let net = net_of(a, &["reserve", "amount", "script"])?;
    let mut node = connect(a)?;
    let (g, r, seed) = reserve_at(a.need("reserve")?, &mut node, net)?;
    let keep = kpf_protocol::either::kept(&r).ok_or("REFUSED: the reserve's rows are beyond what is counted")?;
    let amount = if a.has("amount") { price(a, "amount")? } else { r.held - keep };
    if keep > 0 {
        println!("the reserve backs legs: it keeps {} KAS, the most each leg's other side can gain (a leg it is long, its entry; one it is short, its worth at its market's limit less its entry) and thirty days of every fee it pays; no gain of its own is counted", fmt_kas(keep as i128));
    }
    kpf_protocol::either::withdrawn(&r, amount).map_err(|x| format!("REFUSED: {x}"))?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if !keys.has(&r.owner) {
        return Err("REFUSED: a reserve is withdrawn from by its owner alone: its key was not given (--key, or --funder)".into());
    }
    let s = bc::script_in(a, &g.lib, "KpfResWithdrawOwner", &mut node, net)?;
    let (b, next) = eb::withdraw_behind(&g.lib, &g.live(r), &s, amount, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the owner takes {} KAS; the reserve holds {} KAS", fmt_kas(amount as i128), fmt_kas(next.held as i128));
    let sg = b.sign(&keys).map_err(e)?;
    done(a, "reserve withdraw (KpfResWithdrawBilateral)", &sg, net, &mut node, &g.lib, &[Made::Reserve(0, next, seed)], &[Made2::Script(1, "KpfResWithdrawBilateral")]).map(|_| ())
}

/// `reserve deposit` of a reserve of this form: its owner adds `--amount` to what it holds, by `KpfBackedDeposit`, which
/// asks its signature (review T39-5). It is one of the ten shared scripts of the library of the live forms (the 171
/// family took it too): it raises what the reserve holds and nothing else, so its rows, floors, claims and call stand as
/// they were (live run 54, its second finding).
fn deposit_reserve(a: &Args) -> R<()> {
    let net = net_of(a, &["reserve", "amount", "script", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    let mut node = connect(a)?;
    let (g, r, seed) = reserve_at(a.need("reserve")?, &mut node, net)?;
    let delta = price(a, "amount")?;
    if delta <= 0 {
        return Err("REFUSED: --amount is above nothing".into());
    }
    if delta < kpf_protocol::reserve::NOTE_MIN {
        return Err(format!("REFUSED: a reserve is added to by {} KAS at the least, a note's least (KpfBackedDeposit)", fmt_kas(kpf_protocol::reserve::NOTE_MIN as i128)));
    }
    let s = bc::script_in(a, &g.lib, "KpfBackedDeposit", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if !keys.has(&r.owner) {
        return Err("REFUSED: a reserve is added to by its owner alone (KpfBackedDeposit asks its signature): its key was not given (--key, or --funder)".into());
    }
    // (Decision 434, as 387: whose registry it is, is read of one's own reserve too, where coins go in.)
    crate::partial::coins_in_checked(a, &g.lib, g.f.covenant_id)?;
    let (b, next) = kpf_protocol::thin_build::reserve_deposit(&g.lib, &g.live(r), &s, delta, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the owner adds {} KAS; the reserve holds {} KAS", fmt_kas(delta as i128), fmt_kas(next.held as i128));
    let sg = b.sign(&keys).map_err(e)?;
    done(a, "reserve deposit (KpfBackedDeposit)", &sg, net, &mut node, &g.lib, &[Made::Reserve(0, next, seed)], &[Made2::Script(1, "KpfBackedDeposit")]).map(|_| ())
}

/// `order cancel` of an order of tag 32. One that names a reserve is firm (reviews IR9-1 and IR10-1): it is cancelled
/// no sooner than 1,200 DAA after it landed and 40 after its reserve's output did, its reserve shown beside it and
/// written again as it was (`--reserve FILE`, else the reserve's file beside the order's), in a copy of the match of a
/// side behind (`--script FILE`, or found at the node) beside a copy of the take (`--take FILE`, or found at the node), each
/// 40 DAA unspent (`firm_from`). One of a side in the position is cancelled at once by `KpfOrderCancel`.
fn cancel(a: &Args) -> R<()> {
    let net = net_of(a, &["order", "reserve", "script", "take", "daa"])?;
    let mut node = connect(a)?;
    let path = a.need("order")?;
    let (g, o, book) = order_at(path, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if !keys.has(&o.owner) {
        return Err("REFUSED: the order's owner signs its cancel: no such key was given (--key)".into());
    }
    let pay = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    if !o.behind() {
        let s = bc::script_in(a, &g.lib, "KpfOrderCancelOwner", &mut node, net)?;
        let b = eb::cancel_behind(&g.lib, &g.live(o), None, &s, pay).map_err(e)?;
        let sg = b.sign(&keys).map_err(e)?;
        println!("the order is cancelled: all it holds, {} KAS, back to its owner", fmt_kas(g.f.amount as i128));
        return done(a, "order cancel (KpfOrderCancel)", &sg, net, &mut node, &g.lib, &[], &[Made2::Script(1, "KpfOrderCancel")]).map(|_| ());
    }
    let dir = Path::new(path).parent().map(|d| d.display().to_string()).unwrap_or_else(|| ".".into());
    let f = match a.get("reserve") {
        Some(f) => f.to_string(),
        None => reserve_file(&dir, &o.sid, &mut node, net).ok_or_else(|| format!("REFUSED: an order behind a reserve is cancelled with its reserve shown beside it: give --reserve FILE of the reserve {}", &to_hex(&o.sid)[..16]))?,
    };
    let (rg, r, seed) = reserve_at(&f, &mut node, net)?;
    if r.sid != o.sid {
        return Err(format!("REFUSED: --reserve is not the reserve {} the order names", &to_hex(&o.sid)[..16]));
    }
    // (Review IR10-1: in a copy of the match, beside a copy of the take, as a take of it runs them.)
    let terms = book.bytes();
    let (mname, tname) = eb::MATCH_BEHIND;
    let s = bc::script_in(a, &g.lib, mname, &mut node, net)?;
    let mut ta = a.with_only(&["node", "network"]);
    if let Some(t) = a.get("take") {
        ta.set("script", t);
    }
    let take = bc::script_in(&ta, &g.lib, tname, &mut node, net)?;
    let from = kpf_protocol::either::firm_from(g.f.daa.unwrap_or(0) as i64, rg.f.daa.unwrap_or(0) as i64, &[s.daa as i64, take.daa as i64]);
    println!("{TOLD_FIRM}: this one from DAA {from}");
    if a.has("daa") {
        let now = int_or(a, "daa", 0)?;
        if now < from {
            return Err(format!("REFUSED: the order is firm until DAA {from} ({} DAA after it landed, {} after its reserve's output and the copies of its match and take did): now is {now}. Nothing is sent", REST_DAA + OPEN_DAA, 2 * QUIET_DAA));
        }
    }
    let rl = rg.live(r);
    // (`--script MATCH,END`: a copy of each, docs/DESIGN-SPLIT.md, decision 275.)
    let end = bc::script_in(a, &g.lib, "KpfOrderEndFirmBehind", &mut node, net)?;
    let b = eb::cancel_behind(&g.lib, &g.live(o), Some(&eb::Firm { reserve: &rl, take: &take, end: &end, terms: &terms }), &s, pay).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    println!("the order is cancelled: all it holds, {} KAS, back to its owner", fmt_kas(g.f.amount as i128));
    done(a, &format!("order cancel (KpfOrderEndFirmBehind, {mname}, {tname})"), &sg, net, &mut node, &g.lib, &[Made::Reserve(2, r, seed)], &[Made2::Script(1, "KpfOrderEndFirmBehind"), Made2::Script(3, tname), Made2::Script(4, mname)]).map(|_| ())
}

fn match_cmd(a: &Args) -> R<()> {
    let net = net_of(a, &["long", "short", "reserve", "take", "units", "price", "script", "daa", "add-max", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    let mut node = connect(a)?;
    let (mut gl, long, bl) = order_at(a.need("long")?, &mut node, net)?;
    let (mut gs, short, ts) = order_at(a.need("short")?, &mut node, net)?;
    // (With no node nothing is sent: an order whose file says no DAA is taken to land at --daa, the present said, so
    // that the dry run shows the match, as `order match` of two sides in the position does.)
    if node.is_none() && a.has("daa") {
        let dry = int_or(a, "daa", 0)? as u64;
        for g in [&mut gl, &mut gs] {
            if g.f.daa.is_none() {
                g.f.daa = Some(dry);
            }
        }
    }
    if bl != ts {
        return Err("REFUSED: the two orders are of other terms".into());
    }
    // (Two sides in the position: KpfOrderMatch, of the one book. docs/DESIGN-ONE-BOOK.md, 5.)
    if !long.behind() && !short.behind() {
        let mut b = a.clone();
        for n in ["reserve", "take", "add-max"] {
            b.unset(n);
        }
        return bc::match_cmd(&b);
    }
    let tl = bl.terms;
    let (mname, tname) = eb::MATCH_BEHIND;
    let lib = gl.lib;
    let n = if a.has("units") { parse_amount(a.need("units")?, tl.scale)? } else { long.left.min(short.left) };
    // (The price: the limit of the order that landed first by its first landing, as the script holds it: docs/DESIGN-ONE-
    // BOOK.md, 3, and the corrections of review IR20.)
    let landed = [gl.f.daa.unwrap_or(0) as i64, gs.f.daa.unwrap_or(0) as i64];
    let first = [kpf_protocol::bilateral::first_landing(long.first, landed[0]), kpf_protocol::bilateral::first_landing(short.first, landed[1])];
    let at = kpf_protocol::bilateral::match_price(long.price, short.price, first);
    let x = if a.has("price") { price(a, "price")? } else { at };
    if x != at {
        return Err(format!("REFUSED: the price is the resting order's limit, {} KAS ({}): the script writes no other, and --price {} is not it. Nothing is sent", fmt_kas(at as i128), bc::rests_said(first), fmt_kas(x as i128)));
    }
    let mut reserves = vec![];
    for p in a.all("reserve") {
        reserves.push(reserve_at(p, &mut node, net)?);
    }
    let mut takes = vec![];
    for p in a.all("take") {
        let mut b = a.clone();
        b.unset("script");
        b.set("script", p);
        takes.push(bc::script_in(&b, &lib, tname, &mut node, net)?);
    }
    let need = long.behind() as usize + short.behind() as usize;
    if takes.len() < need {
        return Err(format!("a side behind is taken by a copy of {tname}: give --take FILE for each ({need})"));
    }
    let leg = tl.leg(n, x);
    let lives: Vec<(OLive<Reserve>, [u8; 32], usize)> = reserves.iter().map(|(g, r, seed)| (g.live(*r), *seed, r.row_for(&kpf_protocol::reserve::RowHead::of(&leg)).unwrap_or(usize::MAX))).collect();
    let behind_of = |o: &EitherOrder, k: usize| -> R<Option<Behind>> {
        if !o.behind() {
            return Ok(None);
        }
        let (rl, seed, row) = lives.iter().find(|(l, _, _)| l.s.sid == o.sid).ok_or_else(|| format!("give --reserve FILE of the reserve {} behind an order", &to_hex(&o.sid)[..16]))?;
        if *row == usize::MAX {
            return Err("the reserve has no row for the leg's market: its four are other markets'".into());
        }
        Ok(Some(Behind { reserve: rl, seed: *seed, row: *row, take: &takes[k] }))
    };
    let ba = behind_of(&long, 0)?;
    let bb = behind_of(&short, long.behind() as usize)?;
    // (Review IR9-3: a take whose reserve holds too little free for the leg's floor, or for its gate, passes where the
    // match brings the rest into it. The match brings it where --add-max covers it, from the funder: counted in what
    // the reserve holds, it comes back with the new leg's floor when that leg ends, up to that floor; beyond it (the
    // gate binding) it is the reserve's free coins (review IR10-4); and all of it is shared where the reserve is called
    // first.)
    // (The fee is the resting order's, the one that landed first by its first landing, the long at one DAA score:
    // docs/DESIGN-ONE-BOOK.md, 3.)
    println!("{}", bc::fee_said(long.fee, short.fee, first));
    let held_fee = either_match_at(&tl, &long, gl.f.amount as i64, &short, gs.f.amount as i64, n, x, landed).ok().and_then(|m| m.position.x.fee_of(0));
    let short_of = |b: &Option<Behind>, side: i64| b.as_ref().map(|b| take_shortfall(&b.reserve.s, side, &leg, held_fee.as_ref(), b.row)).unwrap_or(Some(0));
    let (add_a, add_b) = match (short_of(&ba, SIDE_A), short_of(&bb, SIDE_B)) {
        (Some(x), Some(y)) => (x, y),
        _ => (0, 0),
    };
    if add_a + add_b > 0 {
        let most = if a.has("add-max") { price(a, "add-max")? } else { 0 };
        if add_a + add_b > most {
            return Err(format!("REFUSED: the reserve behind the order holds {} KAS too little free for this take (the new leg's floor, or its gate over every row): the match takes it only where it brings them into the reserve. --add-max {} brings them from the funder: up to the new leg's floor they come back with that floor when the leg ends; what is beyond the floor (where the gate over every row asks more) stays in the reserve as its owner's free coins; and where the reserve is called first, all of them are shared as its coins. Nothing is sent", fmt_kas((add_a + add_b) as i128), fmt_kas((add_a + add_b) as i128)));
        }
        println!("the match brings {} KAS into the reserve behind the order, from the funder (--add-max): the take asks them beyond what it holds free; up to the new leg's floor they come back with that floor when the leg ends, and what is beyond the floor (where the gate over every row asks more) is given to the reserve, its owner's free coins; where the reserve is called first, all of them are shared as its coins", fmt_kas((add_a + add_b) as i128));
    }
    let ms = bc::script_in(a, &lib, mname, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if add_a + add_b > 0 {
        // (Coins of the funder's go into another's reserve: --add-max.)
        crate::partial::stranger_checked(a, &keys, [long.owner, short.owner], &lib, gl.f.covenant_id)?;
    }
    let pay = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let (b, mb) = match &held_fee {
        Some(_) => {
            if gl.f.daa.is_none() || gs.f.daa.is_none() {
                return Err("a match that writes a fee reads each order's landing (which rests, and its clock): an order's file says none (give --node, or the orders' files of the chain)".into());
            }
            // (Review T40-3: the leg's clock is the later order's landing, and a reserve that pays holds thirty days of
            // the fee from it: an order that landed long before the match would owe more than is held from the leg's
            // first block. No script sees the present, so the tool refuses it.)
            if !a.has("daa") && node.is_none() {
                return Err(format!("REFUSED: a match that writes a fee reads the present (--daa N or --node URL): the leg's clock is the later order's landing, and an order that landed more than {FEE_CLOCK_AGE_MAX} DAA (a day) before the match is not matched (review T40-3). Nothing is sent"));
            }
            let now = crate::ocmds::now(a, &mut node)? as i64;
            let clock = gl.f.daa.unwrap_or(0).max(gs.f.daa.unwrap_or(0)) as i64;
            if now - clock > FEE_CLOCK_AGE_MAX {
                return Err(format!("REFUSED: the later of the two orders landed at DAA {clock}, more than {FEE_CLOCK_AGE_MAX} DAA (a day) before the present {now}: its leg would start owing the fee from then, beyond the thirty days a reserve that pays holds from its first block (review T40-3). Each side places its order again. Nothing is sent"));
            }
            eb::match_behind_adding(&lib, &tl, &gl.live(long), &gs.live(short), ba.as_ref(), bb.as_ref(), &ms, n, x, add_a, add_b, pay).map_err(e)?
        }
        None => eb::match_behind_adding(&lib, &tl, &gl.live(long), &gs.live(short), ba.as_ref(), bb.as_ref(), &ms, n, x, add_a, add_b, pay).map_err(e)?,
    };
    // (The exposure rule, docs/RESEARCH-RESERVE-EXPOSURE.md: each take lands no sooner than its order's rest of 600 DAA
    // since it landed and its reserve's 20; the lock time says so.)
    let lock = b.tx.lock_time as i64;
    if lock > 0 {
        if a.has("daa") {
            let now = int_or(a, "daa", 0)?;
            if now < lock {
                return Err(format!("REFUSED: an order behind a reserve is takeable from DAA {lock}, {REST_DAA} DAA after it landed (and its reserve, and the copies of the scripts the match runs, {QUIET_DAA} DAA after their own landing): now is {now}. Nothing is sent"));
            }
        }
        println!("takeable from DAA {lock}: each order behind a reserve stood {REST_DAA} DAA since it landed, and each reserve and each copy of a script the match runs {QUIET_DAA} (the exposure rule; review IR10-1: a copy spent just before the rest ends holds back the match built on it as long as every other); anyone may send this match from then, at the resting order's limit and fee, as every match is");
    }
    let sg = b.sign(&keys).map_err(e)?;
    let p = &mb.m.position;
    println!("a position of 249 bytes: A {} , B {}; {} units at {} KAS; it holds {} KAS", if p.behind(SIDE_A) { format!("behind reserve {}", &to_hex(&p.sid_a)[..16]) } else { format!("in the position with {} KAS", fmt_kas(p.x.a_margin as i128)) }, if p.behind(SIDE_B) { format!("behind reserve {}", &to_hex(&p.sid_b)[..16]) } else { format!("in the position with {} KAS", fmt_kas(p.x.b_margin as i128)) }, fmt_units(n as i128, tl.scale as i128), fmt_kas(x as i128), fmt_kas(mb.m.value as i128));
    // (Where each object stands: the reserves first, then the position, then the rests, by their states.)
    let at = |h: &[u8; 32]| sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&lib, h));
    let mut made = vec![];
    for (r, seed) in [(mb.a, ba.as_ref().map(|b| b.seed)), (mb.b, bb.as_ref().map(|b| b.seed))] {
        if let (Some(r), Some(seed)) = (r, seed) {
            made.push(Made::Reserve(at(&r.hash()).ok_or("the reserve's output")?, r, seed));
        }
    }
    made.push(Made::Position(at(&p.hash()).ok_or("the position's output")?, p.clone()));
    for r in [&mb.m.long_rest, &mb.m.short_rest] {
        if let EitherRest::Order(o, _) = r {
            made.push(Made::Order(at(&o.hash()).ok_or("a rest's output")?, *o, bl));
        }
    }
    if let Some(f) = p.x.fee_of(0) {
        println!("its holding fee: {} sompi a unit a day, {} pays, counted from DAA {}", f.fee.abs(), if f.fee > 0 { "the long (A)" } else { "the short (B)" }, f.from);
    }
    let mut scripts = vec![Made2::Script(2, mname)];
    for i in [4usize, 6] {
        if i < sg.tx.inputs.len() && sg.input_labels[i] == tname {
            scripts.push(Made2::Script(i, tname));
        }
    }
    done(a, &format!("order match ({mname}, {tname})"), &sg, net, &mut node, &lib, &made, &scripts).map(|_| ())
}

fn side_of(a: &Args) -> R<i64> {
    match a.need("side")? {
        "a" => Ok(SIDE_A),
        "b" => Ok(SIDE_B),
        s => Err(format!("--side is a or b, not `{s}`")),
    }
}

/// The price of each leg of `p`: `--prices X,Y,...` one a leg, or `--price X` for every leg of a position of one
/// market. A position of several markets is stated at a price a leg, each its market's at the one grid time.
/// The time and prices of a statement: with `--feed-log FILE` and no `--price` or `--prices`, the feed's time of the
/// grid and its reading (`reserve_cmds::grid_tick_pick`: the newest reading no older than the max delay allows, else the
/// next, waited for at the node), one price for every leg (of one market); else `--t0` and the prices given (live run
/// 37: a statement built from a time picked by hand lands late where the node answers slowly).
fn time_and_prices(a: &Args, node: &mut N, p: &Either, t0_default: i64) -> R<(i64, Vec<i64>)> {
    if a.has("feed-log") && !a.has("price") && !a.has("prices") {
        if a.has("t0") {
            return Err("REFUSED: --feed-log picks the time of the grid and its reading: give it without --t0, or --t0 with --price".into());
        }
        let head = |l: &XLeg| (l.market, l.committee, l.scale, l.price_max);
        if p.x.legs.iter().any(|l| head(l) != head(&p.x.legs[0])) {
            return Err("REFUSED: the position's legs are of several markets: one feed's log prices one market; give --t0 and --prices X,Y,... one a leg".into());
        }
        let (t0, x) = crate::reserve_cmds::grid_tick_pick(a, node, p.x.t.late_daa)?;
        println!("the feed's time of the grid {t0} and its reading {} KAS (--feed-log)", fmt_kas(x as i128));
        return Ok((t0, vec![x; p.x.legs.len().max(1)]));
    }
    Ok((int_or(a, "t0", t0_default)?, leg_prices(a, p)?))
}

fn leg_prices(a: &Args, p: &Either) -> R<Vec<i64>> {
    let n = p.x.legs.len();
    if let Some(list) = a.get("prices") {
        let v: Vec<i64> = list.split(',').map(|x| parse_amount(x.trim(), 100_000_000)).collect::<R<Vec<i64>>>()?;
        if v.len() != n {
            return Err(format!("--prices gives one price a leg: the position has {n} leg(s)"));
        }
        return Ok(v);
    }
    let head = |l: &XLeg| (l.market, l.committee, l.scale, l.price_max);
    if p.x.legs.iter().any(|l| head(l) != head(&p.x.legs[0])) {
        return Err("REFUSED: the position's legs are of several markets: give --prices X,Y,... one a leg, each its market's price at the one grid time (`show` lists the legs)".into());
    }
    Ok(vec![price(a, "price")?; n])
}

fn state(a: &Args, kind: i64) -> R<()> {
    let net = net_of(a, &["position", "side", "price", "prices", "t0", "script", "reserve", "shade", "whole", "leg", "market", "take", "feed-log", "no-wait", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    if a.has("whole") && kind != KIND_POSITION_LIQUIDATE {
        return Err("--whole is of `position liquidate`".into());
    }
    if (a.has("market") || a.has("take")) && kind != KIND_POSITION_CLOSE {
        return Err("--market and --take are of `position close` (a leg out: `position close --leg K | --market MARKET [--take KAS]`)".into());
    }
    let mut node = connect(a)?;
    let (g, p) = position_at(a.need("position")?, &mut node, net)?;
    // (A leg out, docs/DESIGN-LEG-OUT.md 2 and 4.5: `position close --leg K | --market MARKET [--take KAS]`, the side's own
    // mark that takes that leg out whole, the position going on; without them the close of the whole.)
    if kind == KIND_POSITION_CLOSE && (a.has("leg") || a.has("market")) {
        return legs_out_cmd(a, net, &mut node, &g, &p);
    }
    if a.has("take") {
        return Err("--take KAS is of a leg out: `position close --leg K | --market MARKET --take KAS`".into());
    }
    let side = side_of(a)?;
    let (t0, mut xs) = time_and_prices(a, &mut node, &p, 0)?;
    // (E5, review IR4-3: a price in the stater's favour beyond the citation's spread is answered WRONG and loses the
    // bond; two readers of one grid time part by up to 15.5 basis points. --shade moves each price against the stater by
    // the most spread a citation may carry, as the loop states its own ends.)
    let g_most = kpf_protocol::thin::spread_most(p.x.t.g_bps);
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    // (Review IR4-2: a price is judged for whoever states it. The side's own key, or the other side's for a liquidation,
    // states for its side; anyone's close (--reserve, the side's key not given) is stated by the funder, for its own side
    // where it is a side's key, else held to the committee's spread on both sides.)
    let own_key = p.x.key_of(stater_of(kind, side)).filter(|k| keys.has(k));
    let stater_key = own_key.unwrap_or(fk);
    let ups: Vec<Option<bool>> = p.x.legs.iter().map(|l| kpf_protocol::thin::stater_favours_up(&stater_key, &p.x.a_key, &p.x.b_key, l)).collect();
    if a.has("shade") {
        xs = p.x.legs.iter().zip(&xs).zip(&ups).map(|((l, y), u)| crate::bwatch::shade_up(*y, *u, l, p.x.t.g_bps)).collect();
        if ups.iter().any(Option::is_none) {
            println!("--shade: the stater is neither side's key, so a price is held to the committee's spread on both sides (review IR4-2) and is not moved: state the committee's own price of that time (its price note), {}", xs.iter().map(|y| format!("{} KAS", fmt_kas(*y as i128))).collect::<Vec<_>>().join(", "));
        } else {
            println!("--shade: each price moved {g_most} basis points against the stater: {}", xs.iter().map(|y| format!("{} KAS", fmt_kas(*y as i128))).collect::<Vec<_>>().join(", "));
        }
    } else if ups.iter().any(Option::is_none) {
        println!("review IR4-2: the stater is neither side's key, so each price is answered WRONG beyond the committee's spread (at most {g_most} basis points) on either side and loses the bond: state the committee's own price of that time (its price note)");
    } else {
        println!("E5: a price in the stater's favour beyond the committee's spread (at most {g_most} basis points) is answered WRONG and loses the bond; your reading and the committee's may part by 15.5. --shade moves each price {g_most} basis points against the stater");
    }
    let x = xs[0];
    // (A step, docs/DESIGN-LAYOUT-W3.md 2: of the side in the position, one leg, the least cut that leaves it at its floor
    // on what stays after the fee, unless --whole. The whole is answered WRONG where a step restores.)
    if kind == KIND_POSITION_LIQUIDATE && p.x.legs.len() == 1 {
        let rows = p.x.trace_without_at(&[x], 0, t0);
        let step = p.least_step(side, &rows).is_some();
        if a.has("whole") && step && p.whole_refused(side, &rows) {
            return Err(format!("REFUSED: a step of the leg restores side {} (docs/DESIGN-LAYOUT-W3.md 2.1): the whole is answered WRONG there. State the step (without --whole). Nothing is sent", if side == SIDE_A { "A" } else { "B" }));
        }
        if step && !a.has("whole") {
            if own_key.is_none() {
                return Err(format!("REFUSED: a step is stated by side {}'s key: no such key was given (--key)", if side == SIDE_A { "B" } else { "A" }));
            }
            let pos = g.live(p.clone());
            let rt = rate(a)?;
            let s = bc::part_in(a, &g.lib, p.named("KpfBiStateBehind"), &mut node, net, |s| eb::step_behind(&g.lib, &pos, s, side, x, t0, None, Payer { funds: &fu, change_to: fk, rate: rt }))?;
            let (b, st, tk, m) = eb::step_behind(&g.lib, &pos, &s, side, x, t0, None, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|m| format!("REFUSED: {m}"))?;
            let l = &p.x.legs[0];
            let w = 3 - side;
            println!("a step (docs/DESIGN-LAYOUT-W3.md, 2): the leg cut by {} of its {} units at {} KAS, the least that leaves side {} at its floor on what stays after the fee; the fee {} KAS (the liquidation rate of the cut, {} KAS at the least, the whole's at the most), paid to side {}'s key with its bond at the apply; side {}'s reserve takes the piece out, its floors fall; side {} keeps {} KAS; side {} steps again from DAA {} (t0 + 701)", fmt_units(tk.cut() as i128, l.scale as i128), fmt_units(l.size as i128, l.scale as i128), fmt_kas(x as i128), if side == SIDE_A { "A" } else { "B" }, fmt_kas(tk.amount as i128), fmt_kas(STEP_FEE_MIN_BEHIND as i128), if w == SIDE_A { "A" } else { "B" }, if w == SIDE_A { "A" } else { "B" }, if side == SIDE_A { "A" } else { "B" }, fmt_kas(m.next.margin_of(side) as i128), if w == SIDE_A { "A" } else { "B" }, m.next.x.time_of(w).unwrap_or(0));
            println!("{}", bc::STEP_TICKETS);
            let sg = crate::fees::sign_bound(a, &mut node, b, &keys, crate::fees::Bound::Land(t0 + p.x.t.late_daa))?;
            let on = p.bound(kind, side, t0);
            return done(a, "statement (a step)", &sg, net, &mut node, &g.lib, &[Made::Statement(0, st, tk.said(), on, NO_NOTE)], &[Made2::Script(1, p.named("KpfBiStateBehind"))]).map(|_| ());
        }
    }
    // (A step of several legs, docs/DESIGN-LAYOUT-W3.md "STEP-LEGS": of the side in the position, the least cut of the
    // largest leg whose step restores, or of --leg K, unless --whole. The whole is answered WRONG where a step the apply
    // takes restores.)
    if kind == KIND_POSITION_LIQUIDATE && p.x.legs.len() >= 2 {
        let rows = p.x.trace_without_at(&xs, 0, t0);
        let word = |s: i64| if s == SIDE_A { "A" } else { "B" };
        if a.has("whole") && p.whole_refused(side, &rows) {
            let (_, kd) = kpf_protocol::bilateral::deepest_step_at(&p.x.legs, &rows);
            return Err(format!("REFUSED: a step of leg {kd} restores side {} (docs/DESIGN-LAYOUT-W3.md \"STEP-LEGS\", SL.2): the whole is answered WRONG there. State the step (without --whole). Nothing is sent", word(side)));
        }
        let k = if a.has("leg") {
            let k = int_or(a, "leg", 1)?;
            if p.legs_least_step(side, k, &rows).is_none() {
                return Err(format!("REFUSED: no step of leg {k} restores side {} at these prices{}. Nothing is sent", word(side), p.legs_mark_why().map(|y| format!(" ({y})")).unwrap_or_default()));
            }
            Some(k)
        } else if a.has("whole") {
            None
        } else {
            Either::legs_step_order(&rows).into_iter().find(|k| p.legs_least_step(side, *k, &rows).is_some())
        };
        if let Some(k) = k {
            if own_key.is_none() {
                return Err(format!("REFUSED: a step is stated by side {}'s key: no such key was given (--key)", word(3 - side)));
            }
            let pos = g.live(p.clone());
            let rt = rate(a)?;
            let s = bc::part_in(a, &g.lib, p.named("KpfBiStateBehind"), &mut node, net, |s| eb::step_legs_behind(&g.lib, &pos, s, side, k, &xs, t0, None, Payer { funds: &fu, change_to: fk, rate: rt }))?;
            let (b, st, tk, m) = eb::step_legs_behind(&g.lib, &pos, &s, side, k, &xs, t0, None, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|m| format!("REFUSED: leg {k}: {m}"))?;
            let l = &p.x.legs[k as usize - 1];
            let w = 3 - side;
            println!("a step of several legs (docs/DESIGN-LAYOUT-W3.md, 2 and \"STEP-LEGS\"): leg {k} cut by {} of its {} units at {} KAS, the least that leaves side {} at its floor on what stays after the fee; the fee {} KAS (the liquidation rate of the cut, {} KAS at the least, the whole's at the most), paid to side {}'s key with its bond at the apply; side {}'s reserve takes the piece out of leg {k}'s row, its floors fall; side {} keeps {} KAS; side {} steps again from DAA {} (t0 + 701)", fmt_units(tk.cut() as i128, l.scale as i128), fmt_units(l.size as i128, l.scale as i128), fmt_kas(xs[k as usize - 1] as i128), word(side), fmt_kas(tk.amount as i128), fmt_kas(STEP_FEE_MIN_BEHIND as i128), word(w), word(w), word(side), fmt_kas(m.next.margin_of(side) as i128), word(w), m.next.x.time_of(w).unwrap_or(0));
            println!("{}", bc::STEP_TICKETS);
            let sg = crate::fees::sign_bound(a, &mut node, b, &keys, crate::fees::Bound::Land(t0 + p.x.t.late_daa))?;
            let on = p.bound(kind, side, t0);
            return done(a, "statement (a step of several legs)", &sg, net, &mut node, &g.lib, &[Made::Statement(0, st, tk.said(), on, NO_NOTE)], &[Made2::Script(1, p.named("KpfBiStateBehind"))]).map(|_| ());
        }
        if !a.has("whole") && p.legs_below_line(side, &rows) {
            println!("no step restores side {} at these prices{}: the whole", word(side), p.legs_mark_why().map(|y| format!(" (the apply takes no step of this position: {y})")).unwrap_or_default());
        }
    }
    // (Review IR4-5: a side's own statement may show the reserve its note asks, --reserve FILE, so that its bond counts
    // no more of the ask than that reserve holds.)
    // (Review IR5-3: where the note asks the other side's reserve more than the position holds and that raises the bond,
    // a side's own statement shows that reserve. Not given, its file is looked for beside the position's.)
    let mut shown_file = a.get("reserve").map(String::from);
    if shown_file.is_none() && own_key.is_some() {
        if let Some(ns) = p.end_shows(kind, side, &xs, t0, g.f.amount as i64) {
            let beside = Path::new(a.need("position")?).parent().map(|d| d.display().to_string()).unwrap_or_else(|| ".".into());
            match reserve_file(&beside, &p.sid_of(ns), &mut node, net) {
                Some(f) => {
                    println!("the end's note asks side {}'s reserve more than this position holds: it shows that reserve, its file beside the position's ({f}), so that its bond counts no more than the reserve holds (review IR5-3)", if ns == SIDE_A { "A" } else { "B" });
                    shown_file = Some(f);
                }
                None => return Err(format!("REFUSED: the end's note asks side {}'s reserve more than this position holds: a side's own statement then shows that reserve, so that its bond counts no more than the reserve holds when the statement lands (review IR5-3). Give `--reserve FILE`, that reserve's file as it stands now (none of its id is beside the position's file)", if ns == SIDE_A { "A" } else { "B" })),
            }
        }
    }
    if let (Some(rf), Some(_)) = (shown_file.as_deref(), own_key) {
        let (gr, r, seed) = reserve_at(rf, &mut node, net)?;
        let pos = g.live(p.clone());
        let rt = rate(a)?;
        let s = bc::part_in(a, &g.lib, p.named("KpfBiStateBehind"), &mut node, net, |s| eb::end_behind_shown(&g.lib, &pos, &gr.live(r), s, kind, side, &xs, t0, Payer { funds: &fu, change_to: fk, rate: rt }))?;
        let (b, st, tk, en) = eb::end_behind_shown(&g.lib, &pos, &gr.live(r), &s, kind, side, &xs, t0, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|x| format!("REFUSED: {x}"))?;
        println!("the end at {} KAS, showing the reserve its note asks ({}, holding {} KAS): the note asks {} KAS; its bond {} KAS (review IR4-5: the ask counted no further than that reserve holds)", fmt_kas(x as i128), &to_hex(&r.sid)[..16], fmt_kas(r.held as i128), fmt_kas(en.note.asked as i128), fmt_kas(st.bond as i128));
        let sg = crate::fees::sign_bound(a, &mut node, b, &keys, crate::fees::Bound::Land(t0 + p.x.t.late_daa))?;
        let on = p.bound(kind, side, t0);
        let at = sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&g.lib, &r.hash())).ok_or("the reserve again")?;
        return done(a, "statement (showing the note's reserve)", &sg, net, &mut node, &g.lib, &[Made::Statement(0, st, tk.said(), on, en.note), Made::Reserve(at, r, seed)], &[Made2::Script(1, p.named("KpfBiStateBehind"))]).map(|_| ());
    }
    // (Anyone's close of a side behind a called reserve: the reserve shown, the funder the stater.)
    if let Some(rf) = a.get("reserve") {
        if kind != KIND_POSITION_CLOSE {
            return Err("REFUSED: anyone states a close of a side behind a called reserve, never a liquidation".into());
        }
        crate::partial::stranger_checked(a, &keys, [p.x.a_key, p.x.b_key], &g.lib, g.f.covenant_id)?;
        let (gr, r, seed) = reserve_at(rf, &mut node, net)?;
        let pos = g.live(p.clone());
        let rt = rate(a)?;
        let s = bc::part_in(a, &g.lib, p.named("KpfBiStateBehind"), &mut node, net, |s| eb::close_by_anyone(&g.lib, &pos, &gr.live(r), s, side, &xs, t0, fk, Payer { funds: &fu, change_to: fk, rate: rt }))?;
        let (b, st, tk, en) = eb::close_by_anyone(&g.lib, &pos, &gr.live(r), &s, side, &xs, t0, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|x| format!("REFUSED: {x}"))?;
        println!("anyone's close of side {} behind the called reserve {}: the side's own close at {} KAS; the note asks {} KAS; the funder states it, its bond {} KAS, disputable by the position's two sides; it writes no side's time (docs/DESIGN-EXIT-ONE.md 2.3: only a key's own time is written)", if side == SIDE_A { "A" } else { "B" }, &to_hex(&r.sid)[..16], fmt_kas(x as i128), fmt_kas(en.note.asked as i128), fmt_kas(st.bond as i128));
        // (Review IR1-3: at the node's estimate for landing by its max delay, where a node is given: one that lands late
        // is voided and loses 0.1 KAS and a quarter of the rest of its bond, burned.)
        let sg = crate::fees::sign_bound(a, &mut node, b, &keys, crate::fees::Bound::Land(t0 + p.x.t.late_daa))?;
        let on = p.bound_stated(kind, side, t0, &fk, false);
        let at = sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&g.lib, &r.hash())).ok_or("the reserve again")?;
        return done(a, "statement (anyone's close)", &sg, net, &mut node, &g.lib, &[Made::Statement(0, st, tk.said(), on, en.note), Made::Reserve(at, r, seed)], &[Made2::Script(1, p.named("KpfBiStateBehind"))]).map(|_| ());
    }
    let stater = p.x.key_of(stater_of(kind, side)).ok_or("the side")?;
    if !keys.has(&stater) {
        return Err(format!("REFUSED: a {} is stated by side {}'s key: no such key was given (--key)", if kind == KIND_POSITION_CLOSE { "close" } else { "liquidation" }, if stater_of(kind, side) == SIDE_A { "A" } else { "B" }));
    }
    // (Review IR5-3: where the note asks the other side's reserve more than the position holds and the ask raises the
    // bond, that reserve is shown, so that the bond counts no more than it holds: no stater chooses its bond.)
    if let Some(ns) = p.end_shows(kind, side, &xs, t0, g.f.amount as i64) {
        return Err(format!("REFUSED: the end's note asks side {}'s reserve more than this position holds: a side's own statement then shows that reserve, so that its bond counts no more than the reserve holds when the statement lands (review IR5-3). Give `--reserve FILE`, that reserve's file as it stands now", if ns == SIDE_A { "A" } else { "B" }));
    }
    let pos = g.live(p.clone());
    let rt = rate(a)?;
    let s = bc::part_in(a, &g.lib, p.named("KpfBiStateBehind"), &mut node, net, |s| eb::end_behind_at(&g.lib, &pos, s, kind, side, &xs, t0, Payer { funds: &fu, change_to: fk, rate: rt }))?;
    let (b, st, tk, en) = eb::end_behind_at(&g.lib, &pos, &s, kind, side, &xs, t0, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let at = if xs.iter().all(|y| *y == x) { format!("{} KAS", fmt_kas(x as i128)) } else { xs.iter().map(|y| format!("{} KAS", fmt_kas(*y as i128))).collect::<Vec<_>>().join(", ") };
    println!("the end at {at}: the note of side {}'s reserve asks {} KAS{} and holds {} KAS; {}; the fee {} KAS; its bond {} KAS (E2: twice the greatest of the lesser margin, the counter margin asked and what the note asks of a reserve not the stater's, at the bond rate; back at its apply, lost where it is answered wrong)", if en.note.side == SIDE_A { "A" } else { "B" }, fmt_kas(en.note.asked as i128), if en.note.payee == NONE { " for the side in the position's key".to_string() } else { " into the other side's reserve".to_string() }, fmt_kas(en.note_value as i128), en.due.map(|d| format!("the side in the position is paid {} KAS", fmt_kas(d.1 as i128))).unwrap_or("nothing to a key".into()), fmt_kas(en.fee as i128), fmt_kas(st.bond as i128));
    // (Review IR1-3: at the node's estimate for landing by its max delay, where a node is given.)
    let sg = crate::fees::sign_bound(a, &mut node, b, &keys, crate::fees::Bound::Land(t0 + p.x.t.late_daa))?;
    let on = p.bound(kind, side, t0);
    done(a, "statement", &sg, net, &mut node, &g.lib, &[Made::Statement(0, st, tk.said(), on, en.note)], &[Made2::Script(1, p.named("KpfBiStateBehind"))]).map(|_| ())
}

fn apply(a: &Args) -> R<()> {
    let net = net_of(a, &["statement", "script", "reserve", "give-back", "settle-script"])?;
    let mut node = connect(a)?;
    let (g, st, tk, on, q, note) = statement_at(a.need("statement")?, &mut node, net)?;
    if q.is_some() {
        return Err("a disputed statement is answered, not applied".into());
    }
    // (A step is applied as a mark: docs/DESIGN-LAYOUT-W3.md 2.3.)
    if st.kind == KIND_POSITION_WITHDRAW || kpf_protocol::bilateral::is_step(st.kind, &tk) {
        return apply_mark(a, net, &mut node, &g, &st, &tk, &on);
    }
    if a.has("reserve") || a.has("give-back") {
        return Err("--reserve and --give-back are of a mark's apply (a statement of kind 2): an end writes its note, applied to its reserve by `reserve apply-note`".into());
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let s = bc::script_in(a, &g.lib, kpf_protocol::split::apply_part(&st.outs.bytes()), &mut node, net)?;
    let b = tb::bilateral_apply(&g.lib, &g.live(st), &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    // (The end's note is the first entry: its legs are the position's.)
    let o0 = st.outs.list()[0];
    println!("applied: the note of side {}'s reserve, holding {} KAS; apply it to its reserve with `reserve apply-note`", if note.side == SIDE_A { "A" } else { "B" }, fmt_kas(o0.value as i128));
    done(a, "statement apply (KpfStmtApply)", &sg, net, &mut node, &g.lib, &[Made::Note(0, note, on.x.legs.clone(), on.x.fees.clone())], &[Made2::Script(1, "KpfStmtApply")]).map(|_| ())
}

/// What the side marking is told before it signs (docs/DESIGN-MARK-LIVE.md, "Second writing (IR11)" and "As built,
/// step 1").
pub(crate) fn mark_told() -> Vec<String> {
    vec![
        "A MARK (docs/DESIGN-MARK-LIVE.md): your gain or loss to the statement's time is settled where each side keeps its margin, the leg starts again from the price stated, and a side in the position takes out what is above its floor; nothing moves until it stood its dispute period (about 70 s); where its price is disputed, until the committee's price note answers it, or unanswered for 1,800 DAA (P_PRICE), when it lapses and the position comes back as it was, both bonds back and your next statement from the time the mark wrote".into(),
        "  the reserve behind pays a gain only from free coins, where after it, with every floor kept, it still holds free the same move for every other row it keeps, of either side; otherwise the position is given back as it was, your bond back, and you close from the next grid time (the reserve's state at the apply decides it: another counterparty's close, a hedge or a take of its owner's order before your apply can make it fail)".into(),
        "  a mark stands at its time's price one grid step (100 DAA) after it could first be applied: after that anyone gives the position back, paid 0.1 KAS of your bond (review IR11-1); your loop applies it at once".into(),
        "  a side behind banks room for new trades in its reserve, not coins it can withdraw while the leg is open; a side in the position banks coins it can withdraw".into(),
        "  after a mark your side's cooldown is odd for good: the position is merged or netted by the other side's key alone or by both, never by yours alone or by nobody (review IR11-9)".into(),
        "  each apply spends the reserve's output: its takes wait 20 DAA after it, and marks of others are a jam of it open to anyone, bounded by each side's cooldown (review IR11-6)".into(),
        "  a leg with a holding fee: the mark also settles the fee to its time (the reserve's coins alone move by it, the thirty days of a fee it pays stay held), and the leg's clock moves by the whole ticks counted; where the reserve pays the fee, a close is paid the side's gain, the fee among it, up to the leg's floor in the reserve (the floor's rate of the entry and thirty days of the fee) at once, called or not, and the loop's job settle marks it where that gain nears the floor or the fee's clock nears the 1,000 days a statement counts; where the reserve's whole loss passes that floor, that loss less the lesser of the thirty days and the floor's rate of the entry is asked of its other rows as a price's move, where more than its loss by the price (docs/DESIGN-MARK-LIVE.md, the corrections of review IR15)".into(),
        "  once applied, a mark moves the leg's entry (and a fee's clock): it ends both sides' exit tickets on this position and any offer or bid bound to its legs (docs/DESIGN-EXIT-ONE.md 2.2); each side renews its own ticket with its own key (the loop's job exits does it for the keys it holds; a delegate never renews), so a side whose loop runs a delegate alone keeps no stop until its key is back (review IR15-4)".into(),
        "  several legs (build LEGS, docs/DESIGN-LAYOUT-W3.md 3.3): two to four legs, one a market, each in its own row of the reserve behind, one side behind and the other in the position, a price a leg (--prices); with both sides behind not built (refused): the tool keeps one market a position there".into(),
    ]
}

/// What a side marking a position with both sides behind is told besides (docs/DESIGN-MARK-LIVE.md, "As built, step 3:
/// both sides behind").
pub(crate) fn mark_both_told() -> Vec<String> {
    vec![
        "  BOTH SIDES BEHIND: nothing moves in the position; the reserve of the side that lost pays the gain into the reserve of the side that won, in one transaction (KpfBiApplyWithdrawBehind with the paying reserve, KpfResSettleBilateral beside it with the receiving one, which decides by the position the apply writes)".into(),
        "  where the paying reserve does not pass the mark's test, the position and both reserves are given back as they were; where the receiving reserve is called, or would not hold its floors after it (a fee it pays that nets most of its gain while its floor rises with the new entry), the apply is refused and the mark is given back by anyone one grid step after it could first be applied (your loop does it then, paying its own key the 0.1 KAS)".into(),
    ]
}

/// `position exit --units N` of a position of this form (docs/DESIGN-PORTS-LIVE.md, "As built, parts on the 249 form
/// (P2)"): a part, the side's own mark that also cuts its one leg by N units: `position withdraw --cut N` of a side in the
/// position, `position mark --cut N` of a side behind.
pub(crate) fn part(a: &Args, behind: bool) -> R<()> {
    mark_cmd(a, behind)
}

/// The units `--cut` says of a part on this form (docs/DESIGN-PORTS-LIVE.md, "As built, parts on the 249 form (P2)"),
/// 0 where it is not said: of the position's one leg, with a holding fee or without, 1 to n - 1 of its n units, read as
/// `--units` of an order (decimal units of the market's scale, or base units with the suffix `s`).
fn part_cut(a: &Args, p: &Either) -> R<i64> {
    if !a.has("cut") {
        return Ok(0);
    }
    let Some(l) = p.x.legs.first() else { return Err("the position has no leg".into()) };
    let u = parse_amount(a.need("cut")?, l.scale).map_err(|m| format!("--cut: {m}"))?;
    if u >= l.size {
        return Err(format!("REFUSED: a cut of all the leg's {} units is a close: `position exit --now`. Nothing is sent", fmt_units(l.size as i128, l.scale as i128)));
    }
    if u <= 0 {
        return Err("REFUSED: --cut is 1 unit (in base units) to all the leg's units less one. Nothing is sent".into());
    }
    if let Some(why) = p.part_refusal(u) {
        return Err(format!("REFUSED: {why}. Nothing is sent"));
    }
    Ok(u)
}

/// What a part on this form tells before it is signed (docs/DESIGN-PORTS-LIVE.md, 3.3 and "As built, parts on the 249
/// form (P2)"): the units cut and kept and the price they are entered at, what moves (the whole leg's gain, as a mark),
/// what is taken out and the most, the floor on what stays (a side in the position), the counter margins scaled, each
/// reserve behind before and after (its floors, its row of the leg, what it holds), the tickets it ends, and, where the
/// stater is behind and the other side in the position, what the part pays that side of its margin (review IR19-2).
#[allow(clippy::too_many_arguments)]
fn part_told_behind(p: &Either, side: i64, u: i64, amount: i64, most: i64, x: i64, t0: i64, held: i64, rs: &[(&Reserve, &Reserve)]) {
    let l = &p.x.legs[0];
    let units = |v: i64| fmt_units(v as i128, l.scale as i128);
    let rows = p.x.trace_without_at(&[x], 0, t0);
    let Some(row) = rows.first() else { return };
    println!("A PART (docs/DESIGN-LAYOUT-W3.md 3.1; docs/DESIGN-PORTS-LIVE.md, \"As built, parts on the 249 form (P2)\"): side {} cuts the leg by {} of its {} units at {} KAS; {} units stay, entered again at that price. The whole leg's gain to it is settled where each side keeps its margin, as a mark settles it (A's gain {} KAS); the cut units leave every reserve behind at the new entry and move no coin of their own", side_word(side), units(u), units(l.size), fmt_kas(x as i128), units(l.size - u), fmt_kas(row.gain as i128));
    if p.behind(side) {
        println!("side {} is behind its reserve: it takes nothing out; its reserve keeps the floor of what stays, the piece's floor freed", side_word(side));
    } else {
        println!("side {} takes out {} (the most with this cut: {} KAS); its floor on what stays: {} KAS (the maintenance and the tolerance of what stays at the price, or the counter margin side {} asked of it scaled to what stays, where that is more)", side_word(side), if amount == 0 { "nothing".to_string() } else { format!("{} KAS", fmt_kas(amount as i128)) }, fmt_kas(most as i128), fmt_kas(p.mark_floor(side, row, u) as i128), side_word(3 - side));
    }
    let (ca, cb) = p.x.cut_asks(row.wa, kpf_protocol::bilateral::worth(u, x, l.scale));
    println!("the counter margins scale to what stays, rounded up: A's ask (B keeps) {} to {} KAS, B's ask (A keeps) {} to {} KAS", fmt_kas(p.x.a_counter_margin as i128), fmt_kas(ca as i128), fmt_kas(p.x.b_counter_margin as i128), fmt_kas(cb as i128));
    let ri = |r: &Reserve| r.rows.iter().take(kpf_protocol::reserve::RESERVE_ROWS).position(|z| z.head() == kpf_protocol::reserve::RowHead::of(l)).unwrap_or(0);
    for (before, after) in rs {
        let side_of_r = if p.sid_of(SIDE_A) == before.sid { SIDE_A } else { SIDE_B };
        println!("RESERVE {} (behind side {}): its floors {} to {} KAS; its row of the leg {} to {} units, entered at {} to {} KAS; it holds {} to {} KAS (as the apply would write it now; the apply reads it again: what lands on it before may give the part back)", &to_hex(&before.sid)[..16], side_word(side_of_r), fmt_kas(before.floors() as i128), fmt_kas(after.floors() as i128), units(before.rows[ri(before)].gross), units(after.rows[ri(after)].gross), fmt_kas(before.rows[ri(before)].entered as i128), fmt_kas(after.rows[ri(after)].entered as i128), fmt_kas(before.held as i128), fmt_kas(after.held as i128));
    }
    println!("{}", bc::tickets_ended(side, true));
    let other = 3 - side;
    if !p.behind(other) && p.behind(side) {
        let b = p.bound(KIND_POSITION_WITHDRAW, side, t0);
        if let Some(m) = b.mark_next_cut(side, amount, u, &rows, held) {
            let key = p.x.key_of(side).unwrap_or([0; 32]);
            let bond = m.next.bond_of_end(KIND_POSITION_CLOSE, side, side, 0, &key);
            println!("THE OTHER SIDE'S MARGIN (review IR19-2): side {}'s margin scales with the leg as the counter margins do: {} KAS stay{} (its margin a unit kept; below 0.1 KAS it stays), so a false close of side {}'s stakes {} KAS against what stays, as before the part; side {} states nothing for it", side_word(other), fmt_kas(m.next.margin_of(other) as i128), if m.paid > 0 { format!(" and {} KAS are paid to its key when the part is applied", fmt_kas(m.paid as i128)) } else { String::new() }, side_word(side), fmt_kas(bond as i128), side_word(other));
        }
    }
    // (The least is judged on the position's notional at the price, the row's, as `KpfBiStateBehind` judges it:
    // docs/DESIGN-LAYOUT-W3.md, 3.1.)
    println!("THE LEAST A PART CUTS (docs/DESIGN-LAYOUT-W3.md, 3.1): the tolerance's share of the position's notional at the price ({} KAS) and a piece worth 0.2 KAS at the price", fmt_kas((row.wa as i128 * p.x.t.g_bps as i128 + 9_999).div_euclid(10_000)));
}

/// `position mark` (a side behind its reserve, which takes nothing out) and `position withdraw` of this form (a side in
/// the position; `--amount 0` settles only, a gain of at least the larger of 0.2 KAS and the tolerance of the notional):
/// a mark, a withdrawal of the whole (kind 2), of one leg, with a holding fee or without, one side behind
/// (docs/DESIGN-MARK-LIVE.md, "As built, step 1" and "As built, step 2: fee legs"). The reserve behind is read
/// (`--reserve FILE`, or its file beside the position's): the tool states a mark only where that reserve passes the
/// mark's test now (review IR11-3), and shows it where the gain it asks is beyond what the position holds (review
/// IR5-3). A leg with a holding fee has its fee to `t0` in the gain, said apart.
fn mark_cmd(a: &Args, behind: bool) -> R<()> {
    let net = net_of(a, &["position", "side", "amount", "leave", "cut", "leg", "price", "prices", "t0", "script", "reserve", "shade", "settle-script", "feed-log", "no-wait"])?;
    let mut node = connect(a)?;
    let (g, p) = position_at(a.need("position")?, &mut node, net)?;
    // (Several legs with one side behind: build LEGS, docs/DESIGN-LAYOUT-W3.md 3.3.)
    if p.x.legs.len() >= 2 {
        return legs_mark_cmd(a, behind, net, &mut node, &g, &p);
    }
    if !p.markable() {
        return Err(not_built(if a.has("cut") { "a part of a position of several legs (docs/DESIGN-PORTS-LIVE.md, 3.3): close it whole (`position exit --now`), or net its legs first" } else { "a mark of a position of several legs (docs/DESIGN-MARK-LIVE.md, 3.8)" }));
    }
    let cut = part_cut(a, &p)?;
    if p.mark_both() {
        return mark_both_cmd(a, behind, net, &mut node, &g, &p, cut);
    }
    let (pin, back) = p.mark_sides().ok_or("a side behind")?;
    let side = if behind {
        if a.has("side") && side_of(a)? != back {
            return Err("REFUSED: `position mark` is of the side behind its reserve; a side in the position marks by `position withdraw` (`--amount 0` settles only)".into());
        }
        if a.has("amount") || a.has("leave") {
            return Err("REFUSED: a side behind takes nothing out of the position: its gain is banked in its reserve, as room for new trades".into());
        }
        back
    } else {
        let s = side_of(a)?;
        if s != pin {
            return Err("REFUSED: `position withdraw` of this form is of the side in the position; the side behind marks by `position mark`, taking nothing out".into());
        }
        s
    };
    let (t0, xs) = time_and_prices(a, &mut node, &p, 0)?;
    let mut x = xs[0];
    let stater = p.x.key_of(side).ok_or("the side")?;
    let up = kpf_protocol::thin::stater_favours_up(&stater, &p.x.a_key, &p.x.b_key, &p.x.legs[0]);
    if a.has("shade") {
        x = crate::bwatch::shade_up(x, up, &p.x.legs[0], p.x.t.g_bps);
        println!("--shade: the price moved {} basis points against the stater: {} KAS", kpf_protocol::thin::spread_most(p.x.t.g_bps), fmt_kas(x as i128));
    } else {
        println!("E5: a price in the stater's favour beyond the committee's spread (at most {} basis points) is answered WRONG and loses the bond; --shade moves it against the stater", kpf_protocol::thin::spread_most(p.x.t.g_bps));
    }
    let held = g.f.amount as i64;
    // (Review IR16-1: a side in the position below its own line on the whole leg is the other side's to liquidate: its
    // mark, a part above all, is answered wrong.)
    if side == pin {
        let rows = p.x.trace_without_at(&[x], 0, t0);
        let row = rows.first().ok_or("a row")?;
        let due = p.margin_of(pin) + if pin == SIDE_A { row.gain } else { -row.gain };
        let line = p.mark_line(pin, row);
        if due < line {
            return Err(format!("REFUSED: side {} stands below its maintenance less the tolerance on the whole leg at {} KAS (its due {} KAS, its line {} KAS): it is side {}'s to liquidate, and its {} is answered wrong (review IR16-1). Close by both (`position close --both`), or wait for the liquidation. Nothing is sent", side_word(side), fmt_kas(x as i128), fmt_kas(due as i128), fmt_kas(line as i128), side_word(back), if cut != 0 { "part" } else { "mark" }));
        }
    }
    let most = if behind { 0 } else { p.mark_max_cut(side, x, t0, cut) };
    let amount = if behind {
        0
    } else if a.has("amount") {
        price(a, "amount")?
    } else {
        let left = (most - if a.has("leave") { price(a, "leave")? } else { 0 }).max(0);
        // (Review IR16-5: a part's default below the least payment takes nothing out.)
        if cut != 0 && left > 0 && left < kpf_protocol::bilateral::PAY_MIN {
            println!("side {} takes out nothing: what it would take out, {} KAS, is below the least payment (0.1 KAS), and a part may take nothing out (review IR16-5)", side_word(side), fmt_kas(left as i128));
            0
        } else {
            left
        }
    };
    if cut != 0 && amount > most {
        return Err(format!("REFUSED: side {} takes out at most {} KAS with this cut at {} KAS (all above its floor on what stays): {} KAS asked. Nothing is sent", side_word(side), fmt_kas(most as i128), fmt_kas(x as i128), fmt_kas(amount as i128)));
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if !keys.has(&stater) {
        return Err(format!("REFUSED: a mark is stated by side {}'s key: no such key was given (--key)", if side == SIDE_A { "A" } else { "B" }));
    }
    // (The reserve behind: its file given, or beside the position's.)
    let rf = match a.get("reserve") {
        Some(f) => f.to_string(),
        None => {
            let beside = Path::new(a.need("position")?).parent().map(|d| d.display().to_string()).unwrap_or_else(|| ".".into());
            reserve_file(&beside, &p.sid_of(back), &mut node, net).ok_or_else(|| format!("REFUSED: a mark reads the reserve behind side {} (whether it pays the mark now, review IR11-3): give --reserve FILE, its file as it stands now (none of its id is beside the position's file)", if back == SIDE_A { "A" } else { "B" }))?
        }
    };
    let (gr, r, seed) = reserve_at(&rf, &mut node, net)?;
    if r.sid != p.sid_of(back) {
        return Err("REFUSED: --reserve is not the reserve behind the side behind".into());
    }
    // (A part's row writes the cut in its second chain: docs/DESIGN-LAYOUT-W3.md, 3.1.)
    let rows = p.x.trace_cut_at(&[x], t0, 1, cut);
    let row = rows.first().ok_or("a row")?;
    let ri = r.rows.iter().take(kpf_protocol::reserve::RESERVE_ROWS).position(|w| w.head() == kpf_protocol::reserve::RowHead::of(&p.x.legs[0])).ok_or("the reserve has no row of the leg's market: it is not the reserve that took it")?;
    let after = match mark_test_cut(&r, back, &p.x.legs[0], p.x.fee_of(0).as_ref(), t0, ri, x, row.gain, &row.h, cut) {
        Ok((after, _)) => after,
        Err(why) => return Err(format!("REFUSED: the reserve behind does not pay this {} now: {why}. A {} it would give back costs you a statement and a dispute period; close instead (`position close`), or mark a smaller move. Nothing is sent", if cut != 0 { "part" } else { "mark" }, if cut != 0 { "part" } else { "mark" })),
    };
    let shown = p.mark_shows(side, x, t0, held).is_some();
    let pos = g.live(p.clone());
    let rl = gr.live(r);
    let rt = rate(a)?;
    let s = bc::part_in(a, &g.lib, "KpfBiStateBehind", &mut node, net, |s| eb::part_behind(&g.lib, &pos, s, side, amount, cut, x, t0, shown.then_some(&rl), Payer { funds: &fu, change_to: fk, rate: rt }))?;
    let (b, st, tk, m) = eb::part_behind(&g.lib, &pos, &s, side, amount, cut, x, t0, shown.then_some(&rl), Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|y| format!("REFUSED: {y}"))?;
    for l in mark_told() {
        println!("{l}");
    }
    if cut != 0 {
        part_told_behind(&p, side, cut, amount, most, x, t0, held, &[(&r, &after)]);
    }
    let gq = -m.gain;
    println!("the {} at {} KAS: side {} {}; the reserve {} {} {} KAS; the position goes on holding {} KAS, its leg from {} KAS; its bond {} KAS (twice what it asks of another's reserve at the bond rate: review IR11-5)", if cut != 0 { "part" } else { "mark" }, fmt_kas(x as i128), if side == SIDE_A { "A" } else { "B" }, if amount > 0 { format!("takes out {} KAS", fmt_kas(amount as i128)) } else { "takes nothing out".into() }, &to_hex(&r.sid)[..16], if gq < 0 { "pays" } else { "is paid" }, fmt_kas(gq.abs() as i128), fmt_kas(m.value as i128), fmt_kas(x as i128), fmt_kas(st.bond as i128));
    if let Some(f) = p.x.fee_of(0) {
        // (Step 2, docs/DESIGN-MARK-LIVE.md 3.8: the fee to the mark's time is in the gain, its clock moved.)
        let l = &p.x.legs[0];
        let (owed, next) = f.paid_to(l, t0);
        let payer = if f.a_pays(l) { SIDE_A } else { SIDE_B };
        println!("the holding fee to DAA {t0}: side {} pays {} KAS ({} whole ticks of a thousandth of a day from its clock at DAA {}), counted in the gain above; the leg's clock moves to DAA {}{}", if payer == SIDE_A { "A" } else { "B" }, fmt_kas(owed as i128), f.ticks(t0), f.from, next.from, if p.behind(payer) { "; the thirty days of it the reserve holds stay held" } else { "" });
    }
    let sg = crate::fees::sign_bound(a, &mut node, b, &keys, crate::fees::Bound::Land(t0 + p.x.t.late_daa))?;
    let on = p.bound(KIND_POSITION_WITHDRAW, side, t0);
    let mut made = vec![Made::Statement(0, st, tk.said(), on, NO_NOTE)];
    if shown {
        if let Some(at) = sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&g.lib, &r.hash())) {
            made.push(Made::Reserve(at, r, seed));
        }
    }
    done(a, if behind { "position mark" } else { "position withdraw (a mark)" }, &sg, net, &mut node, &g.lib, &made, &[Made2::Script(1, "KpfBiStateBehind")]).map(|_| ())
}

/// `position mark` and `position withdraw` of a position of several legs with one side behind its reserve (build LEGS,
/// docs/DESIGN-LAYOUT-W3.md 3.3): a mark (kind 2) of two to four legs, one a market, each in its own row of the reserve
/// behind, stated at `--prices X,Y,...` (one a leg, each its market's at `--t0`), by `KpfBiStateLegsBehind`; a part with
/// `--cut UNITS --leg K` (leg K's units). The reserve behind is read (`--reserve FILE`, or its file beside the
/// position's): the tool states it only where that reserve would pay it now, and shows it where the gain it asks is
/// beyond what the position holds (review IR5-3). Both sides behind of several legs is not built (the founder's decision
/// 5): refused, said why.
fn legs_mark_cmd(a: &Args, behind: bool, net: Network, node: &mut N, g: &Got, p: &Either) -> R<()> {
    if let Some(why) = p.legs_mark_why() {
        return Err(format!("REFUSED: {why}. Nothing is sent"));
    }
    let (pin, back) = p.mark_sides().ok_or("a side behind")?;
    let side = if behind {
        if a.has("side") && side_of(a)? != back {
            return Err("REFUSED: `position mark` is of the side behind its reserve; a side in the position marks by `position withdraw` (`--amount 0` settles only)".into());
        }
        if a.has("amount") || a.has("leave") {
            return Err("REFUSED: a side behind takes nothing out of the position: its gain is banked in its reserve, as room for new trades".into());
        }
        back
    } else {
        let s = side_of(a)?;
        if s != pin {
            return Err("REFUSED: `position withdraw` of this form is of the side in the position; the side behind marks by `position mark`, taking nothing out".into());
        }
        s
    };
    let (t0, mut xs) = time_and_prices(a, node, p, 0)?;
    let stater = p.x.key_of(side).ok_or("the side")?;
    if a.has("shade") {
        for (x, l) in xs.iter_mut().zip(&p.x.legs) {
            *x = crate::bwatch::shade_up(*x, kpf_protocol::thin::stater_favours_up(&stater, &p.x.a_key, &p.x.b_key, l), l, p.x.t.g_bps);
        }
        println!("--shade: each price moved {} basis points against the stater: {}", kpf_protocol::thin::spread_most(p.x.t.g_bps), xs.iter().map(|x| format!("{} KAS", fmt_kas(*x as i128))).collect::<Vec<_>>().join(", "));
    } else {
        println!("E5: a price in the stater's favour beyond the committee's spread (at most {} basis points) is answered WRONG and loses the bond; --shade moves each against the stater", kpf_protocol::thin::spread_most(p.x.t.g_bps));
    }
    // (A part: --cut UNITS of leg --leg K, 1 to n - 1 of its n units, read in that leg's scale.)
    let (k, cut) = if a.has("cut") {
        let k = int_or(a, "leg", 1)?;
        let Some(l) = (k >= 1).then(|| p.x.legs.get(k as usize - 1)).flatten() else { return Err(format!("REFUSED: --leg {k}: the position has {} legs, 1 to {}", p.x.legs.len(), p.x.legs.len())) };
        let u = parse_amount(a.need("cut")?, l.scale).map_err(|m| format!("--cut: {m}"))?;
        if let Some(why) = p.legs_part_refusal(k, u) {
            return Err(format!("REFUSED: {why}. Nothing is sent"));
        }
        (k, u)
    } else {
        (0, 0)
    };
    let held = g.f.amount as i64;
    // (Review IR16-1: a side in the position below its own line on the whole is the other side's to liquidate.)
    let rows = p.x.trace_cut_at(&xs, t0, k, cut);
    let last = *rows.last().ok_or("a row")?;
    if side == pin {
        let due = p.margin_of(pin) + if pin == SIDE_A { last.gain } else { -last.gain };
        let line = p.mark_line(pin, &last);
        if due < line {
            return Err(format!("REFUSED: side {} stands below its maintenance less the tolerance on the whole at these prices (its due {} KAS, its line {} KAS): it is side {}'s to liquidate, and its {} is answered wrong (review IR16-1). Nothing is sent", side_word(side), fmt_kas(due as i128), fmt_kas(line as i128), side_word(back), if cut != 0 { "part" } else { "mark" }));
        }
    }
    let most = if behind { 0 } else { p.legs_mark_max_cut(side, &xs, t0, k, cut) };
    let amount = if behind {
        0
    } else if a.has("amount") {
        price(a, "amount")?
    } else {
        let left = (most - if a.has("leave") { price(a, "leave")? } else { 0 }).max(0);
        if cut != 0 && left > 0 && left < kpf_protocol::bilateral::PAY_MIN { 0 } else { left }
    };
    if cut != 0 && amount > most {
        return Err(format!("REFUSED: side {} takes out at most {} KAS with this cut (all above its floor on what stays): {} KAS asked. Nothing is sent", side_word(side), fmt_kas(most as i128), fmt_kas(amount as i128)));
    }
    let (fk, keys, fu) = funding(a, net, node)?;
    if !keys.has(&stater) {
        return Err(format!("REFUSED: a mark is stated by side {}'s key: no such key was given (--key)", side_word(side)));
    }
    let rf = match a.get("reserve") {
        Some(f) => f.to_string(),
        None => {
            let beside = Path::new(a.need("position")?).parent().map(|d| d.display().to_string()).unwrap_or_else(|| ".".into());
            reserve_file(&beside, &p.sid_of(back), node, net).ok_or_else(|| format!("REFUSED: a mark reads the reserve behind side {} (whether it pays the mark now, review IR11-3): give --reserve FILE, its file as it stands now", side_word(back)))?
        }
    };
    let (gr, r, seed) = reserve_at(&rf, node, net)?;
    if r.sid != p.sid_of(back) {
        return Err("REFUSED: --reserve is not the reserve behind the side behind".into());
    }
    let at = kpf_protocol::either_legs::legs_rows_of(&r, &p.x.legs).ok_or("REFUSED: the reserve keeps no row of one of the legs' markets, or two legs share one: it is not the reserve that took them. Nothing is sent")?;
    let fees: Vec<_> = (0..p.x.legs.len()).map(|i| p.x.fee_of(i)).collect();
    let after = match kpf_protocol::either_legs::mark_test_legs(&r, back, &p.x.legs, &fees, t0, &at, &xs, last.gain, &last.h, k, cut) {
        Ok((after, _)) => after,
        Err(kpf_protocol::either_legs::LegsRefused::Apply(why) | kpf_protocol::either_legs::LegsRefused::Back(why)) => return Err(format!("REFUSED: the reserve behind does not pay this {} now: {why}. A {} it would give back costs you a statement and a dispute period; close instead (`position close`), or mark a smaller move. Nothing is sent", if cut != 0 { "part" } else { "mark" }, if cut != 0 { "part" } else { "mark" })),
    };
    let shown = p.legs_mark_shows(side, &xs, t0, held).is_some();
    let pos = g.live(p.clone());
    let rl = gr.live(r);
    let rt = rate(a)?;
    let s = bc::part_in(a, &g.lib, "KpfBiStateLegsBehind", node, net, |s| eb::part_legs_behind(&g.lib, &pos, s, side, amount, k, cut, &xs, t0, shown.then_some(&rl), Payer { funds: &fu, change_to: fk, rate: rt }))?;
    let (b, st, tk, m) = eb::part_legs_behind(&g.lib, &pos, &s, side, amount, k, cut, &xs, t0, shown.then_some(&rl), Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|y| format!("REFUSED: {y}"))?;
    for l in mark_told() {
        println!("{l}");
    }
    let gq = -m.gain;
    println!("A MARK OF {} LEGS (docs/DESIGN-LAYOUT-W3.md 3.3): each leg entered again at its market's price ({}), in the position and in its own row of reserve {} together", p.x.legs.len(), xs.iter().map(|x| format!("{} KAS", fmt_kas(*x as i128))).collect::<Vec<_>>().join(", "), &to_hex(&r.sid)[..16]);
    if cut != 0 {
        let l = &p.x.legs[k as usize - 1];
        println!("a part: leg {k} cut by {} of its {} units at {} KAS ({} stay); the piece leaves the reserve's row at that price, its floor freed; both counter margins scale to the notional that stays{}", fmt_units(cut as i128, l.scale as i128), fmt_units(l.size as i128, l.scale as i128), fmt_kas(xs[k as usize - 1] as i128), fmt_units((l.size - cut) as i128, l.scale as i128), if m.paid > 0 { format!("; side {} is paid {} KAS of its margin on the cut units at the apply (review IR19-2)", side_word(3 - side), fmt_kas(m.paid as i128)) } else { String::new() });
    }
    println!("side {} {}; the reserve {} {} KAS (its floors {} to {} KAS, it holds {} to {} KAS as the apply would write it now); the position goes on holding {} KAS; its bond {} KAS", side_word(side), if amount > 0 { format!("takes out {} KAS", fmt_kas(amount as i128)) } else { "takes nothing out".into() }, if gq < 0 { "pays" } else { "is paid" }, fmt_kas(gq.abs() as i128), fmt_kas(r.floors() as i128), fmt_kas(after.floors() as i128), fmt_kas(r.held as i128), fmt_kas(after.held as i128), fmt_kas(m.value as i128), fmt_kas(st.bond as i128));
    let sg = crate::fees::sign_bound(a, node, b, &keys, crate::fees::Bound::Land(t0 + p.x.t.late_daa))?;
    let on = p.bound(KIND_POSITION_WITHDRAW, side, t0);
    let mut made = vec![Made::Statement(0, st, tk.said(), on, NO_NOTE)];
    if shown {
        if let Some(at) = sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&g.lib, &r.hash())) {
            made.push(Made::Reserve(at, r, seed));
        }
    }
    done(a, if behind { "position mark (several legs)" } else { "position withdraw (a mark of several legs)" }, &sg, net, node, &g.lib, &made, &[Made2::Script(1, "KpfBiStateLegsBehind")]).map(|_| ())
}

/// `position close --leg K | --market MARKET [--take KAS]` of a position of several legs behind a reserve (docs/DESIGN-LEG-OUT.md,
/// 2 and 4.5): the side's own leg out, a mark of several legs (`KpfBiStateLegsBehind`) that takes that leg out whole at its
/// market's price, the others entered again at theirs; the side in the position takes out `--take` (by default all
/// above its floor on what stays, nothing below 0.1 KAS), a side behind nothing. Its reserve, the one behind, takes the
/// leg out at the apply. Told before it is signed: what the reserve would do now (the apply's test), the counter
/// margins and the other side's margin scaled, its payment, the tickets ended.
fn legs_out_cmd(a: &Args, net: Network, node: &mut N, g: &Got, p: &Either) -> R<()> {
    let k = crate::exit_cmds::leg_named(a, &p.x, false)?.unwrap_or(1);
    if p.x.legs.len() < 2 {
        return Err("REFUSED: the position has one leg: a leg out is of a position of two legs or more, and its one leg leaves by the close of the whole (`position close` without --leg or --market). Nothing is sent".into());
    }
    if let Some(why) = p.legs_out_refusal(k) {
        return Err(format!("REFUSED: no leg out of this position (docs/DESIGN-LEG-OUT.md, 13, question 4): {why}. Close it whole (`position close` without --leg). Nothing is sent"));
    }
    let side = side_of(a)?;
    let (pin, back) = p.mark_sides().ok_or("a side behind")?;
    let behind = side == back;
    if behind && a.has("take") {
        return Err("REFUSED: a side behind takes nothing out of the position: its leg out banks its gain in its reserve. Nothing is sent".into());
    }
    let (t0, mut xs) = time_and_prices(a, node, p, 0)?;
    let stater = p.x.key_of(side).ok_or("the side")?;
    if a.has("shade") {
        for (x, l) in xs.iter_mut().zip(&p.x.legs) {
            *x = crate::bwatch::shade_up(*x, kpf_protocol::thin::stater_favours_up(&stater, &p.x.a_key, &p.x.b_key, l), l, p.x.t.g_bps);
        }
        println!("--shade: each price moved {} basis points against the stater: {}", kpf_protocol::thin::spread_most(p.x.t.g_bps), xs.iter().map(|x| format!("{} KAS", fmt_kas(*x as i128))).collect::<Vec<_>>().join(", "));
    }
    let held = g.f.amount as i64;
    let rows = p.x.trace_without_at(&xs, k, t0);
    let last = *rows.last().ok_or("a row")?;
    let due = p.margin_of(pin) + if pin == SIDE_A { last.gain } else { -last.gain };
    let line = p.mark_line(pin, &last);
    if due < line {
        return Err(format!("REFUSED: side {} stands below its maintenance less the tolerance on the whole at these prices (its due {} KAS, its line {} KAS): {}. Nothing is sent", side_word(pin), fmt_kas(due as i128), fmt_kas(line as i128), if behind { format!("a leg out by side {} is answered wrong while it does (docs/DESIGN-LEG-OUT.md, 13, question 5); step it (`position liquidate`)", side_word(back)) } else { format!("it is side {}'s to liquidate, and its leg out is answered wrong (review IR16-1)", side_word(back)) }));
    }
    let most = if behind { 0 } else { p.legs_mark_max_out(side, &xs, t0, k) };
    let amount = if behind {
        0
    } else if a.has("take") {
        price(a, "take")?
    } else if most < kpf_protocol::bilateral::PAY_MIN {
        0
    } else {
        most
    };
    if amount > most {
        return Err(format!("REFUSED: side {} takes out at most {} KAS with leg {k} out (all above its floor on what stays): {} KAS asked. Nothing is sent", side_word(side), fmt_kas(most as i128), fmt_kas(amount as i128)));
    }
    let (fk, keys, fu) = funding(a, net, node)?;
    if !keys.has(&stater) {
        return Err(format!("REFUSED: a leg out is stated by side {}'s key: no such key was given (--key)", side_word(side)));
    }
    let rf = match a.get("reserve") {
        Some(f) => f.to_string(),
        None => {
            let beside = Path::new(a.need("position")?).parent().map(|d| d.display().to_string()).unwrap_or_else(|| ".".into());
            reserve_file(&beside, &p.sid_of(back), node, net).ok_or_else(|| format!("REFUSED: a leg out reads the reserve behind side {} (whether it takes the leg out now): give --reserve FILE, its file as it stands now", side_word(back)))?
        }
    };
    let (gr, r, seed) = reserve_at(&rf, node, net)?;
    if r.sid != p.sid_of(back) {
        return Err("REFUSED: --reserve is not the reserve behind the side behind".into());
    }
    let at = kpf_protocol::either_legs::legs_rows_of(&r, &p.x.legs).ok_or("REFUSED: the reserve keeps no row of one of the legs' markets, or two legs share one: it is not the reserve that took them, or two legs of one market wait for their net (`leg net`). Nothing is sent")?;
    let fees: Vec<_> = (0..p.x.legs.len()).map(|i| p.x.fee_of(i)).collect();
    let l = p.x.legs[k as usize - 1];
    let after = match kpf_protocol::either_legs::mark_test_legs_piece(&r, back, &p.x.legs, &fees, t0, &at, &xs, last.gain, &last.h, k, l.size, true) {
        Ok((after, _)) => after,
        Err(kpf_protocol::either_legs::LegsRefused::Apply(why) | kpf_protocol::either_legs::LegsRefused::Back(why)) => return Err(format!("REFUSED: the reserve behind does not take this leg out now: {why}. A leg out it would give back costs you a statement and a dispute period; close the whole instead (`position close`). Nothing is sent")),
    };
    let shown = p.legs_mark_shows(side, &xs, t0, held).is_some();
    let pos = g.live(p.clone());
    let rl = gr.live(r);
    let rt = rate(a)?;
    let s = bc::part_in(a, &g.lib, "KpfBiStateLegsBehind", node, net, |s| eb::leg_out_behind(&g.lib, &pos, s, side, amount, k, &xs, t0, shown.then_some(&rl), Payer { funds: &fu, change_to: fk, rate: rt }))?;
    let (b, st, tk, m) = eb::leg_out_behind(&g.lib, &pos, &s, side, amount, k, &xs, t0, shown.then_some(&rl), Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|y| format!("REFUSED: {y}"))?;
    for line in mark_told() {
        println!("{line}");
    }
    let gq = -m.gain;
    let n = p.x.legs.len();
    println!("A LEG OUT (docs/DESIGN-LEG-OUT.md): side {} takes leg {k} out whole ({} units of market {}) at {} KAS; the other {} leg(s) stay, each entered again at its market's price ({}), in the position and in its own row of reserve {}. The position goes on with {} leg(s){}", side_word(side), fmt_units(l.size as i128, l.scale as i128), &to_hex(&l.market)[..16], fmt_kas(xs[k as usize - 1] as i128), n - 1, xs.iter().map(|x| format!("{} KAS", fmt_kas(*x as i128))).collect::<Vec<_>>().join(", "), &to_hex(&r.sid)[..16], n - 1, if n - 1 == 1 { " (of one leg: it goes on under KpfBiStateBehind, and a ticket on it closes it whole)" } else { "" });
    println!("the reserve takes the leg out at its price: its row's units and gross, its entries, the basis and the leg's floor leave it; both counter margins scale to the notional that stays{}", if m.paid > 0 { format!("; side {} is paid {} KAS of its margin on the leg at the apply", side_word(pin), fmt_kas(m.paid as i128)) } else { String::new() });
    println!("side {} {}; the reserve {} {} KAS (its floors {} to {} KAS, it holds {} to {} KAS as the apply would write it now); the position goes on holding {} KAS; its bond {} KAS", side_word(side), if amount > 0 { format!("takes out {} KAS", fmt_kas(amount as i128)) } else { "takes nothing out".into() }, if gq < 0 { "pays" } else { "is paid" }, fmt_kas(gq.abs() as i128), fmt_kas(r.floors() as i128), fmt_kas(after.floors() as i128), fmt_kas(r.held as i128), fmt_kas(after.held as i128), fmt_kas(m.value as i128), fmt_kas(st.bond as i128));
    println!("TICKETS: a leg out by side {}'s own key writes its time, so it ends side {}'s own tickets on this position (your own operation takes priority); side {}'s stand, the one on the leg that leaves firing on nothing", side_word(side), side_word(side), side_word(3 - side));
    let sg = crate::fees::sign_bound(a, node, b, &keys, crate::fees::Bound::Land(t0 + p.x.t.late_daa))?;
    let on = p.bound(KIND_POSITION_WITHDRAW, side, t0);
    let mut made = vec![Made::Statement(0, st, tk.said(), on, NO_NOTE)];
    if shown {
        if let Some(at) = sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&g.lib, &r.hash())) {
            made.push(Made::Reserve(at, r, seed));
        }
    }
    done(a, "position close (a leg out of several legs)", &sg, net, node, &g.lib, &made, &[Made2::Script(1, "KpfBiStateLegsBehind")]).map(|_| ())
}

/// `statement apply` of a mark: with the reserve behind (`--reserve FILE`, or its file beside the statement's), applied
/// where that reserve pays it, the position given back otherwise (`KpfBiApplyWithdrawBehind.apply`); `--give-back`: one
/// grid step after it could first be applied, anyone gives it back, the funder paid 0.1 KAS of the stater's bond, no
/// reserve shown (`KpfBiGiveBackBehind`; review IR11-1).
fn apply_mark(a: &Args, net: Network, node: &mut N, g: &Got, st: &Statement, tk: &PosWithdraw, on: &Either) -> R<()> {
    let (fk, keys, fu) = funding(a, net, node)?;
    let pay = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let obj = g.live(*st);
    let landed = g.f.daa.ok_or("the mark's landing is not known: give --node, or its file's `daa`")? as i64;
    let first = mark_first(st, landed);
    if a.has("give-back") {
        let s = bc::script_in(a, &g.lib, eb::GIVE_BACK, node, net)?;
        let b = eb::give_back_mark(&g.lib, &obj, on, tk, &s, fk, pay).map_err(e)?;
        // (The time written again is the stater's side's, where the stater is a side's key: a part through a side's ticket
        // may be the counterparty's or a stranger's; a stranger's writes none. Review IR22-4.)
        let back = mark_given_back_by(on, &st.stater_key, st.t0);
        let told = match [SIDE_A, SIDE_B].into_iter().find(|s| on.x.key_of(*s) == Some(st.stater_key)) {
            Some(s) => format!("the stater's time (side {}) written again as DAA {}", if s == SIDE_A { "A" } else { "B" }, back.x.time_of(s).unwrap_or(0)),
            None => "the stater is no side's key: no time is written".to_string(),
        };
        println!("give back: the mark stood at its price from DAA {first}; one grid step after (DAA {}), anyone gives the position back, the funder paid {} KAS of the stater's bond (review IR11-1); {told} (reviews IR11-3, IR22-4)", first + MARK_STANDS_DAA, fmt_kas(MARK_ENDER_PAY as i128));
        let sg = b.sign(&keys).map_err(e)?;
        return done(a, &format!("statement apply --give-back ({})", eb::GIVE_BACK), &sg, net, node, &g.lib, &[Made::Position(0, back)], &[Made2::Script(1, eb::GIVE_BACK)]).map(|_| ());
    }
    if on.x.legs.len() >= 2 {
        // (Several legs: KpfBiApplyWithdrawLegsBehind, each leg in its own row of the reserve behind; build LEGS.)
        let (_, q) = on.mark_sides().ok_or("a mark of several legs has one side behind its reserve and the other in the position")?;
        let rf = match a.get("reserve") {
            Some(f) => f.to_string(),
            None => {
                let beside = Path::new(a.need("statement")?).parent().map(|d| d.display().to_string()).unwrap_or_else(|| ".".into());
                reserve_file(&beside, &on.sid_of(q), node, net).ok_or("a mark is applied with the reserve behind its side behind: give --reserve FILE (none of its id is beside the statement's file), or --give-back once its grid step is past")?
            }
        };
        let (gr, r, seed) = reserve_at(&rf, node, net)?;
        let s = bc::part_in(a, &g.lib, eb::apply_of(on), node, net, |s| eb::apply_mark_legs_behind(&g.lib, &obj, on, tk, &gr.live(r), s, pay))?;
        let (b, ma) = eb::apply_mark_legs_behind(&g.lib, &obj, on, tk, &gr.live(r), &s, pay).map_err(e)?;
        if ma.whole {
            println!("applied: every leg from its price in the position and in its row of reserve {} together; the reserve {} {} KAS; the stater is paid {} KAS (its amount and its bond)", &to_hex(&r.sid)[..16], if ma.moved < 0 { "pays" } else { "is paid" }, fmt_kas(ma.moved.abs() as i128), fmt_kas(ma.to_stater as i128));
        } else {
            println!("given back: {}; the position as it was, the stater's time DAA {} where it wrote one, its bond back; the reserve written again as it was", ma.why.unwrap_or("the reserve does not pay it"), ma.position.x.time_of(tk.side).unwrap_or(0));
        }
        let sg = b.sign(&keys).map_err(e)?;
        return done(a, "statement apply (KpfBiApplyWithdrawLegsBehind)", &sg, net, node, &g.lib, &[Made::Position(0, ma.position.clone()), Made::Reserve(2, ma.reserve, seed)], &[Made2::Script(1, "KpfBiApplyWithdrawLegsBehind")]).map(|_| ());
    }
    let s = bc::script_in(a, &g.lib, eb::apply_of(on), node, net)?;
    if on.mark_both() {
        return apply_mark_both_cmd(a, net, node, g, st, tk, on, &s, &keys, pay);
    }
    let (_, q) = on.mark_sides().ok_or("a mark of step 1 has one side behind")?;
    let rf = match a.get("reserve") {
        Some(f) => f.to_string(),
        None => {
            let beside = Path::new(a.need("statement")?).parent().map(|d| d.display().to_string()).unwrap_or_else(|| ".".into());
            reserve_file(&beside, &on.sid_of(q), node, net).ok_or("a mark is applied with the reserve behind its side behind: give --reserve FILE (none of its id is beside the statement's file), or --give-back once its grid step is past")?
        }
    };
    let (gr, r, seed) = reserve_at(&rf, node, net)?;
    let (b, ma) = eb::apply_mark_behind(&g.lib, &obj, on, tk, &gr.live(r), &s, pay).map_err(e)?;
    if ma.whole {
        println!("applied: the leg from {} KAS in the position and in reserve {} together; the reserve {} {} KAS; the stater is paid {} KAS (its amount and its bond)", fmt_kas(tk.rows[0].a as i128), &to_hex(&r.sid)[..16], if ma.moved < 0 { "pays" } else { "is paid" }, fmt_kas(ma.moved.abs() as i128), fmt_kas(ma.to_stater as i128));
        part_applied_told(on, st, tk, &ma.position, &[(&r, &ma.reserve)]);
    } else {
        println!("given back: {}; the position as it was, the stater's time DAA {} (it closes from the next grid time), its bond back; the reserve written again as it was", ma.why.unwrap_or("the reserve does not pay it"), ma.position.x.time_of(tk.side).unwrap_or(0));
    }
    let sg = b.sign(&keys).map_err(e)?;
    done(a, "statement apply (KpfBiApplyWithdrawBehind)", &sg, net, node, &g.lib, &[Made::Position(0, ma.position.clone()), Made::Reserve(2, ma.reserve, seed)], &[Made2::Script(1, "KpfBiApplyWithdrawBehind")]).map(|_| ())
}

/// What `statement apply` says of a part applied (docs/DESIGN-PORTS-LIVE.md, "As built, parts on the 249 form (P2)"):
/// the leg and the counter margins the position goes on with, each reserve's floors and row before and after, and, where
/// the side that did not part is in the position, what the part paid it of its margin (review IR19-2).
fn part_applied_told(on: &Either, st: &Statement, tk: &PosWithdraw, after: &Either, rs: &[(&Reserve, &Reserve)]) {
    let u = tk.cut();
    if u == 0 {
        return;
    }
    let l = &after.x.legs[0];
    let units = |v: i64| fmt_units(v as i128, l.scale as i128);
    println!("a part: the leg goes on with {} units at {} KAS (cut by {}); the counter margins A's ask {} KAS, B's ask {} KAS", units(l.size), fmt_kas(l.entry as i128), units(u), fmt_kas(after.x.a_counter_margin as i128), fmt_kas(after.x.b_counter_margin as i128));
    for (before, r) in rs {
        println!("reserve {}: its floors {} to {} KAS, its gross units {} to {}", &to_hex(&r.sid)[..16], fmt_kas(before.floors() as i128), fmt_kas(r.floors() as i128), units(before.gross_sum()), units(r.gross_sum()));
    }
    let other = 3 - tk.side;
    if !on.behind(other) && on.behind(tk.side) {
        let paid = st.outs.list().get(1).map(|o| o.value).unwrap_or(0);
        println!("THE OTHER SIDE'S MARGIN (review IR19-2): side {} keeps {} KAS on what stays{} (its margin a unit kept), so a false close of side {}'s stakes against what stays as it did before the part", side_word(other), fmt_kas(after.x.margin_of(other) as i128), if paid > 0 { format!(", and {} KAS were paid to its key at the apply", fmt_kas(paid as i128)) } else { String::new() }, side_word(tk.side));
    }
}

/// The reserves behind both sides of `on` (a mark of both sides behind): each `--reserve FILE` given (one a side, in
/// any order), or its file beside `beside`'s.
fn reserves_both(a: &Args, beside: &str, on: &Either, node: &mut N, net: Network) -> R<[(Got, Reserve, [u8; 32]); 2]> {
    let dir = Path::new(beside).parent().map(|d| d.display().to_string()).unwrap_or_else(|| ".".into());
    let mut given = vec![];
    for f in a.all("reserve") {
        given.push(reserve_at(f, node, net)?);
    }
    let mut one = |side: i64| -> R<(Got, Reserve, [u8; 32])> {
        let sid = on.sid_of(side);
        if let Some(i) = given.iter().position(|(_, r, _)| r.sid == sid) {
            return Ok(given.remove(i));
        }
        let f = reserve_file(&dir, &sid, node, net).ok_or_else(|| format!("REFUSED: both sides are behind: the mark reads both reserves (whether the one pays and the other takes it, review IR11-3); give --reserve FILE for side {}'s ({}), its file as it stands now (none of its id is beside {beside})", side_word(side), &to_hex(&sid)[..16]))?;
        reserve_at(&f, node, net)
    };
    let ra = one(SIDE_A)?;
    let rb = one(SIDE_B)?;
    if !given.is_empty() {
        return Err("REFUSED: a --reserve given is neither side's reserve".into());
    }
    Ok([ra, rb])
}

fn side_word(side: i64) -> &'static str {
    if side == SIDE_A {
        "A"
    } else {
        "B"
    }
}

/// `position mark` of a position with both sides behind their own reserves (docs/DESIGN-MARK-LIVE.md, "As built, step 3:
/// both sides behind"): the side said (`--side`, its key given) marks its gain, taking nothing out; nothing moves in the
/// position; the reserve of the side that lost pays the gain into the reserve of the side that won when it is applied.
/// Both reserves are read (`--reserve FILE` for each, or their files beside the position's): the tool states a mark
/// only where the paying reserve passes the mark's test now and the receiving one takes it (not called, its floors
/// kept), and shows the paying reserve where the gain is beyond what the position holds (review IR5-3). The library
/// holds `KpfResSettleBilateral` (one written before it marks one side behind alone).
fn mark_both_cmd(a: &Args, behind: bool, net: Network, node: &mut N, g: &Got, p: &Either, cut: i64) -> R<()> {
    if !behind {
        return Err("REFUSED: both sides of this position are behind their own reserves: a side marks by `position mark --side a|b`, taking nothing out; `position withdraw` is of a side in the position".into());
    }
    if a.has("amount") || a.has("leave") {
        return Err("REFUSED: a side behind takes nothing out of the position: its gain is banked in its reserve, as room for new trades".into());
    }
    if !a.has("side") {
        return Err("REFUSED: both sides are behind: say which marks its gain (--side a|b)".into());
    }
    let side = side_of(a)?;
    if let Err(y) = bc::script_in_as(a, &g.lib, "KpfResSettleBilateral", "settle-script", node, net) {
        return Err(format!("REFUSED: a mark with both sides behind is applied beside a copy of KpfResSettleBilateral of the position's library ({y}): give --settle-script FILE, a copy of it in that library (a library written before marks with both sides behind, docs/DESIGN-MARK-LIVE.md, \"As built, step 3: both sides behind\", holds none: close instead, `position close`). Nothing is sent"));
    }
    let (t0, xs) = time_and_prices(a, node, &p, 0)?;
    let mut x = xs[0];
    let stater = p.x.key_of(side).ok_or("the side")?;
    let up = kpf_protocol::thin::stater_favours_up(&stater, &p.x.a_key, &p.x.b_key, &p.x.legs[0]);
    if a.has("shade") {
        x = crate::bwatch::shade_up(x, up, &p.x.legs[0], p.x.t.g_bps);
        println!("--shade: the price moved {} basis points against the stater: {} KAS", kpf_protocol::thin::spread_most(p.x.t.g_bps), fmt_kas(x as i128));
    } else {
        println!("E5: a price in the stater's favour beyond the committee's spread (at most {} basis points) is answered WRONG and loses the bond; --shade moves it against the stater", kpf_protocol::thin::spread_most(p.x.t.g_bps));
    }
    let held = g.f.amount as i64;
    let (fk, keys, fu) = funding(a, net, node)?;
    if !keys.has(&stater) {
        return Err(format!("REFUSED: a mark is stated by side {}'s key: no such key was given (--key)", side_word(side)));
    }
    let [ra, rb] = reserves_both(a, a.need("position")?, p, node, net)?;
    let l = p.x.legs[0];
    let f = p.x.fee_of(0);
    // (A part's row writes the cut in its second chain: docs/DESIGN-LAYOUT-W3.md, 3.1.)
    let rows = p.x.trace_cut_at(&[x], t0, 1, cut);
    let row = *rows.first().ok_or("a row")?;
    let (_, ga) = kpf_protocol::either::mark_gain(&l, f.as_ref(), t0, x);
    let mine = if side == SIDE_A { ga } else { -ga };
    // (A part may be stated by a side that lost: its own reserve then pays the other's, as a mark of the other side's
    // would: docs/DESIGN-PORTS-LIVE.md, 3.3.)
    if mine <= 0 && cut == 0 {
        return Err(format!("REFUSED: side {} has no gain to mark at {} KAS ({} KAS with the fee): a side behind marks only a gain; the other side may mark it, or you part (`--cut`)", side_word(side), fmt_kas(x as i128), fmt_kas(mine as i128)));
    }
    let payer = if mine < 0 { side } else { 3 - side };
    let (rr, rw) = if payer == SIDE_A { (&ra, &rb) } else { (&rb, &ra) };
    let row_of = |r: &Reserve| r.rows.iter().take(kpf_protocol::reserve::RESERVE_ROWS).position(|z| z.head() == kpf_protocol::reserve::RowHead::of(&l)).ok_or("a reserve has no row of the leg's market: it is not one that took it");
    let what = if cut != 0 { "part" } else { "mark" };
    let paid_after = match mark_test_cut(&rr.1, payer, &l, f.as_ref(), t0, row_of(&rr.1)?, x, row.gain, &row.h, cut) {
        Ok((after, _)) => after,
        Err(why) => return Err(format!("REFUSED: side {}'s reserve does not pay this {what} now: {why}. A {what} it would give back costs you a statement and a dispute period; close instead (`position close`), or mark a smaller move. Nothing is sent", side_word(payer))),
    };
    let took_after = match kpf_protocol::either::mark_settle_cut(&rw.1, 3 - payer, &l, f.as_ref(), t0, row_of(&rw.1)?, x, cut) {
        Ok((after, _)) => after,
        Err(why) => return Err(format!("REFUSED: side {}'s reserve does not take this {what} now: {why}; its apply would be refused, and the {what} given back one grid step after it could be applied. Nothing is sent", side_word(3 - payer))),
    };
    let shown = p.mark_shows(side, x, t0, held).is_some();
    let pos = g.live(p.clone());
    let rl = if p.sid_of(3 - side) == rr.1.sid { rr.0.live(rr.1) } else { rw.0.live(rw.1) };
    let rt = rate(a)?;
    let s = bc::part_in(a, &g.lib, "KpfBiStateBehind", node, net, |s| eb::part_behind(&g.lib, &pos, s, side, 0, cut, x, t0, shown.then_some(&rl), Payer { funds: &fu, change_to: fk, rate: rt }))?;
    let (b, st, tk, m) = eb::part_behind(&g.lib, &pos, &s, side, 0, cut, x, t0, shown.then_some(&rl), Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|y| format!("REFUSED: {y}"))?;
    for line in mark_told().into_iter().chain(mark_both_told()) {
        println!("{line}");
    }
    if cut != 0 {
        part_told_behind(p, side, cut, 0, 0, x, t0, held, &[(&rr.1, &paid_after), (&rw.1, &took_after)]);
    }
    let other = 3 - side;
    let (rr, rw) = if other == SIDE_A { (&ra, &rb) } else { (&rb, &ra) };
    println!("the {what} at {} KAS: side {} takes nothing out; reserve {} (side {}) pays {} KAS into reserve {} (side {}); the position goes on holding {} KAS, its leg from {} KAS; its bond {} KAS (twice what it asks of another's reserve at the bond rate: review IR11-5)", fmt_kas(x as i128), side_word(side), &to_hex(&p.sid_of(payer))[..16], side_word(payer), fmt_kas(m.gain.abs() as i128), &to_hex(&p.sid_of(3 - payer))[..16], side_word(3 - payer), fmt_kas(m.value as i128), fmt_kas(x as i128), fmt_kas(st.bond as i128));
    let _ = rw;
    if let Some(fe) = f {
        let (owed, next) = fe.paid_to(&l, t0);
        let payer = if fe.a_pays(&l) { SIDE_A } else { SIDE_B };
        println!("the holding fee to DAA {t0}: side {} pays {} KAS ({} whole ticks of a thousandth of a day from its clock at DAA {}), counted in the gain above; the leg's clock moves to DAA {}; the thirty days of it the paying side's reserve holds stay held", side_word(payer), fmt_kas(owed as i128), fe.ticks(t0), fe.from, next.from);
    }
    let sg = crate::fees::sign_bound(a, node, b, &keys, crate::fees::Bound::Land(t0 + p.x.t.late_daa))?;
    let on = p.bound(KIND_POSITION_WITHDRAW, side, t0);
    let mut made = vec![Made::Statement(0, st, tk.said(), on, NO_NOTE)];
    if shown {
        if let Some(at) = sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&g.lib, &rr.1.hash())) {
            made.push(Made::Reserve(at, rr.1, rr.2));
        }
    }
    done(a, "position mark (both sides behind)", &sg, net, node, &g.lib, &made, &[Made2::Script(1, "KpfBiStateBehind")]).map(|_| ())
}

/// `statement apply` of a mark of both sides behind: with both reserves (`--reserve FILE` for each, or their files
/// beside the statement's), `KpfBiApplyWithdrawBehind` with the paying one beside `KpfResSettleBilateral` with the
/// receiving one: applied where the paying reserve pays and the receiving one takes it, everything given back where the
/// paying one does not pay; refused where the receiving one does not take it (`--give-back` after the grid step).
#[allow(clippy::too_many_arguments)]
fn apply_mark_both_cmd(a: &Args, net: Network, node: &mut N, g: &Got, st: &Statement, tk: &PosWithdraw, on: &Either, s: &kpf_protocol::thin_build::LibScript, keys: &kpf_protocol::tx::KeySet, pay: Payer) -> R<()> {
    let settle = bc::script_in_as(a, &g.lib, "KpfResSettleBilateral", "settle-script", node, net)?;
    let [ra, rb] = reserves_both(a, a.need("statement")?, on, node, net)?;
    let obj = g.live(*st);
    let first = mark_first(st, g.f.daa.unwrap_or(0) as i64);
    let (b, mb) = eb::apply_mark_both(&g.lib, &obj, on, tk, &ra.0.live(ra.1), &rb.0.live(rb.1), s, &settle, pay).map_err(|y| format!("REFUSED: {y}; give it back with --give-back from DAA {}", first + MARK_STANDS_DAA))?;
    let ma = &mb.ma;
    if ma.whole {
        println!("applied: the leg from {} KAS in the position and in both reserves together; reserve {} pays {} KAS into reserve {}; the stater is paid its bond", fmt_kas(tk.rows[0].a as i128), &to_hex(&ma.reserve.sid)[..16], fmt_kas(ma.moved.abs() as i128), &to_hex(&mb.settled.sid)[..16]);
        let (pr, wr) = if ra.1.sid == ma.reserve.sid { (&ra.1, &rb.1) } else { (&rb.1, &ra.1) };
        part_applied_told(on, st, tk, &ma.position, &[(pr, &ma.reserve), (wr, &mb.settled)]);
    } else {
        println!("given back: {}; the position as it was, the stater's time DAA {} (it closes from the next grid time), its bond back; both reserves written again as they were", ma.why.unwrap_or("the paying reserve does not pay it"), ma.position.x.time_of(tk.side).unwrap_or(0));
    }
    let seed_of = |sid: &[u8; 32]| if ra.1.sid == *sid { ra.2 } else { rb.2 };
    let sg = b.sign(keys).map_err(e)?;
    done(a, "statement apply (KpfBiApplyWithdrawBehind, KpfResSettleBilateral)", &sg, net, node, &g.lib, &[Made::Position(0, ma.position.clone()), Made::Reserve(2, ma.reserve, seed_of(&ma.reserve.sid)), Made::Reserve(4, mb.settled, seed_of(&mb.settled.sid))], &[Made2::Script(1, "KpfBiApplyWithdrawBehind"), Made2::Script(3, "KpfResSettleBilateral")]).map(|_| ())
}

fn dispute(a: &Args) -> R<()> {
    let net = net_of(a, &["statement", "point", "script", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    let mut node = connect(a)?;
    let (g, st, tk, on, q, note) = statement_at(a.need("statement")?, &mut node, net)?;
    if q.is_some() {
        return Err("the statement is disputed already".into());
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    crate::partial::stranger_checked(a, &keys, [on.x.a_key, on.x.b_key], &g.lib, g.f.covenant_id)?;
    let point = int_or(a, "point", 0)?;
    // (Form P: a price point's dispute names the committee, the market and the time in its payload, for the members.)
    let s = bc::script_in(a, &g.lib, "KpfStmtDisputeOpen", &mut node, net)?;
    let (b, q) = tb::bilateral_point_asking(&g.lib, &g.live(st), &tk.said(), &s, fk, point, &crate::bwatch::hint_249(&on, &st, point), Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let sg = match g.f.daa {
        Some(landed) => crate::fees::sign_bound(a, &mut node, b, &keys, crate::fees::dispute_bound(&st, landed as i64))?,
        None => b.sign(&keys).map_err(e)?,
    };
    done(a, "statement dispute (KpfStmtDisputePoint)", &sg, net, &mut node, &g.lib, &[Made::Pointed(0, q, tk.said(), on, note)], &[Made2::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
}

/// `statement answer` of this form: the end (point 0) by `KpfBiAnswerCloseBehind`; a row (`--at N`, N odd, or the point
/// disputed) by `KpfStmtAnswerRow` or, of a leg with a holding fee, `KpfBiAnswerRowHoldingFee` (review IR1-2 b); a price
/// (the point 2i disputed) by `KpfBiAnswerPriceBehind` and its twins with the citation of `--price-note` (a price
/// note's file of the leg's market at the statement's time; `--node`: the citation reads the chain block that accepted
/// it). The verdict is the model's (a price's, the citation's own spread: E5).
fn answer(a: &Args) -> R<()> {
    let net = net_of(a, &["statement", "script", "at", "price-note"])?;
    let mut node = connect(a)?;
    let (g, st, tk, on, q, note) = statement_at(a.need("statement")?, &mut node, net)?;
    let q = q.ok_or("an answer is of a disputed statement")?;
    let at = int_or(a, "at", q.point)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let pay = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let obj = g.live(q);
    let (b, right, name, cited) = if at == 0 && (st.kind == KIND_POSITION_WITHDRAW || kpf_protocol::bilateral::is_step(st.kind, &tk)) {
        let s = bc::script_in(a, &g.lib, "KpfBiAnswerWithdrawBehind", &mut node, net)?;
        let (b, r) = eb::answer_withdraw_behind(&g.lib, &obj, &on, &tk, &s, fk, pay, None).map_err(e)?;
        (b, r, "KpfBiAnswerWithdrawBehind", false)
    } else if at == 0 {
        let s = bc::script_in(a, &g.lib, on.named("KpfBiAnswerCloseBehind"), &mut node, net)?;
        let (b, r) = eb::answer_close_behind(&g.lib, &obj, &on, &tk, &s, fk, pay, None).map_err(e)?;
        (b, r, on.named("KpfBiAnswerCloseBehind"), false)
    } else if at % 2 == 1 {
        let i = ((at + 1) / 2) as usize;
        if i > on.x.legs.len() || i > tk.rows.len() {
            return Err(format!("--at {at}: the statement has {} row(s); a row is the point 2i - 1", tk.rows.len()));
        }
        if on.x.fee_of(i - 1).is_some() {
            let s = bc::script_in(a, &g.lib, "KpfBiAnswerRowHoldingFee", &mut node, net)?;
            let (b, r) = eb::answer_row_fee_behind(&g.lib, &obj, &on, &tk, at, &s, fk, pay, None).map_err(e)?;
            (b, r, "KpfBiAnswerRowHoldingFee", false)
        } else {
            let s = bc::script_in(a, &g.lib, "KpfStmtAnswerRow", &mut node, net)?;
            let (b, r) = kpf_protocol::thin_build::answer_row_at(&g.lib, &obj, &tk, at, &on.x.chain_before(i - 1), &on.x.legs[i - 1], &s, fk, pay, None).map_err(e)?;
            (b, r, "KpfStmtAnswerRow", false)
        }
    } else {
        let i = (at / 2) as usize;
        if i == 0 || i > on.x.legs.len() {
            return Err(format!("--at {at}: no leg's price"));
        }
        let n = node.as_mut().ok_or("a price is answered with the committee's: --price-note FILE (a price note of the leg's market at the statement's time, `price write`) and --node URL (its citation reads the chain block that accepted it)")?;
        let (cited, commit) = crate::ncmds::cited_of(a.need("price-note")?, n)?;
        kpf_protocol::verify::set_chain_view(vec![(cited.witness.block, commit)]);
        let copy = crate::ncmds::copy_at(&g.lib, "KpfPriceCite", &mut node, net, &[])?;
        let name = eb::price_twin_of(&on, i - 1);
        let s = bc::script_in(a, &g.lib, name, &mut node, net)?;
        let (b, r) = eb::answer_price_behind_at(&g.lib, &obj, &on, &tk, &s, (&copy, &cited), at, fk, pay, None).map_err(e)?;
        (b, r, name, true)
    };
    // (Decision 352 of docs/DESIGN-STAKE-CAP.md: an answer RIGHT waits RIGHT_AGE; one WRONG waits nothing.)
    if right {
        bc::right_waits(a, &mut node, &obj.s, obj.daa as i64)?;
    }
    println!("the point {at} is {}", if right { "RIGHT: the statement stands again, and the stater has a quarter of the disputer's bond" } else { "WRONG: the position again; the disputer's bond back, half of the stater's to the funder" });
    // (A dispute period after the dispute landed a lapse may come first.)
    let sg = crate::fees::sign_bound(a, &mut node, b, &keys, crate::fees::answer_bound(&obj.s, obj.daa as i64, right, at))?;
    let made = if right { vec![Made::Statement(0, q.stood(), tk.said(), on, note)] } else { vec![Made::Position(0, on)] };
    let mut scripts = vec![Made2::Script(1, name)];
    if cited {
        scripts.push(Made2::Script(2, "KpfPriceCite"));
    }
    done(a, "statement answer", &sg, net, &mut node, &g.lib, &made, &scripts).map(|_| ())
}

/// `statement void` of this form (review IR1-3): anyone ends a statement on a position of 249 bytes that landed beyond
/// its max delay (`KpfStmtVoid`, the position's 282 bytes shown): nobody disputes or applies such a statement, and while
/// it stands the position is frozen (a called reserve's row keeps the leg, and no claim of it is paid). Late before its
/// stater may state again, the funder (the ender) has 0.1 KAS, a quarter of the rest of the position's bond goes to the
/// other side's margin where it is in the position (burned otherwise), and the stater has the rest; later, the stake is
/// lost, half to the funder and half burned. The position again.
fn void(a: &Args) -> R<()> {
    let net = net_of(a, &["statement", "script"])?;
    let mut node = connect(a)?;
    let (g, st, _, on, q, _) = statement_at(a.need("statement")?, &mut node, net)?;
    if q.is_some() {
        return Err("REFUSED: the statement is disputed: a disputed statement is answered, lapsed or dismissed, not voided".into());
    }
    let landed = g.f.daa.ok_or("the statement's landing is not known: give --node, or its file's `daa`")?;
    if st.in_time(landed) {
        return Err(format!("REFUSED: the statement landed at DAA {landed}, within its max delay (its time {} and {} DAA): it is disputed or applied, not voided (KpfStmtVoid refuses it)", st.t0, st.max_delay));
    }
    let s = bc::script_in(a, &g.lib, "KpfStmtVoid", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let shown = crate::bwatch::either_shown(&on);
    let b = kpf_protocol::thin_build::stated_void_shown(&g.lib, &g.live(st), &shown, &s, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("void: the statement landed at DAA {landed}, beyond its max delay (its time {} and {} DAA): {}; the position again", st.t0, st.max_delay, crate::reserve_cmds::void_told(&st, landed, &shown));
    let sg = b.sign(&keys).map_err(e)?;
    done(a, "statement void (KpfStmtVoid)", &sg, net, &mut node, &g.lib, &[Made::Position(0, on.voided(&st, landed))], &[Made2::Script(1, "KpfStmtVoid")]).map(|_| ())
}

fn note_apply(a: &Args) -> R<()> {
    let net = net_of(a, &["note", "reserve", "script", "end", "counter"])?;
    let mut node = connect(a)?;
    let (gn, n, legs, fees) = note_at(a.need("note")?, &mut node, net)?;
    let (gr, r, seed) = reserve_at(a.need("reserve")?, &mut node, net)?;
    if r.sid != n.sid {
        return Err("REFUSED: the note is of another reserve".into());
    }
    if r.called != 0 && legs.is_empty() && n.key != NONE {
        return call_pay(a);
    }
    let payer_name = eb::payer_of_fees(legs.len(), &fees);
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let s = bc::part_in(a, &gr.lib, payer_name, &mut node, net, |s| eb::apply_behind_fees(&gr.lib, &gr.live(r), &gn.live(n), &legs, &fees, s, Payer { funds: &fu, change_to: fk, rate: kpf_protocol::tx::MIN_FEE_RATE }))?;
    let (b, ap) = eb::apply_behind_fees(&gr.lib, &gr.live(r), &gn.live(n), &legs, &fees, &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    if r.basis != ap.reserve.basis && fees.iter().any(|f| f.is_some()) {
        println!("the legs leave with the bound of every fee the reserve pays on them: its basis {} sompi, from {}", ap.reserve.basis, r.basis);
    }
    println!("applied{}: the reserve pays {} KAS{} and takes in {} KAS{}{}", if r.called != 0 { " to a called reserve (its legs' floors paid at once; the rest a claim, paid its part as due by the level of the call)" } else { "" }, fmt_kas(ap.paid as i128), if n.payee == NONE { " to the note's key" } else { " into the payee's reserve, by its note with the leg" }, fmt_kas(ap.came as i128), ap.claim.map(|(c, _)| format!("; the rest, {} KAS, is a claim {}", fmt_kas(c.asked as i128), if c.payee == NONE { "to the key" } else { "owed to the payee's reserve, counted there" })).unwrap_or_default(), if ap.reserve.rows.iter().all(|x| x.gross == 0) { "; its rows are empty" } else { "" });
    if r.called == 0 && ap.reserve.called != 0 {
        println!("CALLED: the note asked more than the reserve held free of its floors and its claims, or its move more than its other rows' floors cover: each note is paid its legs' floors at once and the rest is a claim, its positions are ended by their sides or by anyone (`position close --reserve`), and its claims are paid as due, each the same multiple of its floor and never more than it asks (docs/DESIGN-RESERVE-SOUND.md, 4.4)");
    }
    let sg = b.sign(&keys).map_err(e)?;
    let mut made = vec![Made::Reserve(0, ap.reserve, seed)];
    let at = |h: &[u8; 32]| sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&gr.lib, h));
    if let Some((pn, _)) = ap.payee_note {
        made.push(Made::Note(at(&pn.hash()).ok_or("the payee's note")?, pn, legs.clone(), fees.clone()));
    }
    if let Some((c, _)) = ap.claim {
        made.push(Made::Note(at(&c.hash()).ok_or("the claim")?, c, vec![], vec![]));
    }
    done(a, "reserve apply-note", &sg, net, &mut node, &gr.lib, &made, &[Made2::Script(1, payer_name)]).map(|_| ())
}

fn show(a: &Args) -> R<()> {
    let path = a.need("object")?;
    let v = read_json(path)?;
    let kind = v.get("either").and_then(Value::as_str).unwrap_or("");
    let mut node = None;
    let net = Network::Testnet10;
    match kind {
        "reserve" => {
            let (_, r, _) = reserve_at(path, &mut node, net)?;
            println!("a reserve of a bilateral registry {}: owner {}, holds {} KAS, owes {} KAS (claims of this form), its basis {} sompi (what its legs were entered at and the bound of each fee it pays), it keeps {} KAS while its legs are open, {}", &to_hex(&r.sid)[..16], &to_hex(&r.owner)[..16], fmt_kas(r.held as i128), fmt_kas(r.owed as i128), r.basis, fmt_kas(kpf_protocol::either::kept(&r).unwrap_or(0) as i128), if r.called != 0 { format!("CALLED: a note asked more than it held free; each note is paid its floors at once and the rest is a claim, paid as due at the level, now {} sompi a KAS of floor (the floors of claims not counted whole {} KAS, the asks counted whole {} KAS)", if r.eu() + r.floors() > 0 { (r.held - r.floors() + r.claims.paid1 - r.cr()).max(0) as i128 * 100_000_000i128 / (r.eu() + r.floors()) as i128 } else { 0 }, fmt_kas(r.eu() as i128), fmt_kas(r.cr() as i128)) } else { "not called".to_string() });
            println!("its floors: {} KAS kept for the other sides of its open legs (5 % of what each was entered at, or the maintenance where higher, and thirty days of a fee it pays); free beyond them and its claims: {} KAS; calls brought back: {}", fmt_kas(r.floors() as i128), fmt_kas(r.free().max(0) as i128), r.calls());
            for (i, row) in r.rows.iter().take(4).enumerate().filter(|(_, x)| x.gross != 0) {
                println!("  row {i}: net {} units, gross {} units, entered at {} KAS", row.net, row.gross, fmt_kas(row.entered as i128));
            }
            // (The founder's decision 4, the plain line: what a reserve promises the other sides of its positions; E4:
            // its rows' requirement at their entries, which its take's gate reads.)
            println!("its rows require {} KAS at what their legs were entered at (the gate over every row: a new leg is taken only within what it holds beyond that)", fmt_kas(kpf_protocol::either::rows_need(&r).unwrap_or(0) as i128));
            for l in told_floor() {
                println!("{l}");
            }
        }
        "order" => {
            let (g, o, t) = order_at(path, &mut node, net)?;
            println!("an order of tag 32: {} {} units at {} KAS; its side {}; {}", if o.side_way() == LONG { "long" } else { "short" }, fmt_units(o.left as i128, t.terms.scale as i128), fmt_kas(o.price as i128), if o.behind() { format!("behind reserve {}", &to_hex(&o.sid)[..16]) } else { format!("in the position with {} KAS", fmt_kas(o.margin as i128)) }, if o.takes_behind() { "it takes a side behind" } else { "it faces a side in the position only" });
            // (The exposure rule: when anyone may take it, and for how long its expiry leaves it takeable.)
            if o.behind() {
                match g.f.daa {
                    Some(l) => println!("takeable by anyone from DAA {} (it landed at {l}; its reserve's output must stand {QUIET_DAA} DAA too), at its own limit; firm until DAA {} (its owner cancels it no sooner, its reserve shown beside it){}", l as i64 + REST_DAA, l as i64 + REST_DAA + OPEN_DAA, if o.expiry > 0 { format!("; {}", told_expiry(o.expiry)) } else { "; it has no expiry: it stays takeable until its owner cancels it, and anyone refunds it once it stood ninety days".to_string() }),
                    None => println!("takeable by anyone {REST_DAA} DAA after it lands, at its own limit"),
                }
            }
        }
        "position" => {
            let (_, p) = position_at(path, &mut node, net)?;
            for (s, w) in [(SIDE_A, "A"), (SIDE_B, "B")] {
                println!("side {w}: {}", if p.behind(s) { format!("behind reserve {} (its maintenance is that reserve's requirement; never liquidated in the position)", &to_hex(&p.sid_of(s))[..16]) } else { format!("in the position, margin {} KAS (measured with its whole gain)", fmt_kas(p.margin_of(s) as i128)) });
            }
            for (i, l) in p.x.legs.iter().enumerate() {
                println!("leg {i}: A {} {} units at {} KAS, market {}{}", if l.dir == LONG { "long" } else { "short" }, l.size, fmt_kas(l.entry as i128), &to_hex(&l.market)[..16], p.x.fee_of(i).map(|f| format!("; a holding fee of {} sompi a unit a day, the {} pays (the long pays where the fee is above zero, the short where it is below), counted from DAA {}", f.fee.abs(), if f.a_pays(l) { "side A" } else { "side B" }, f.from)).unwrap_or_default());
            }
            if p.flagged() {
                println!("a position with a holding fee: merged by both keys (KpfBiMergeHoldingFeeBehind), netted by KpfBiNetHoldingFeeBehind");
            }
            println!("the position holds {} KAS", fmt_kas(p.pot() as i128));
            // (Review IR12-1, point 3: a side's time past what a statement of the present writes is a lock.)
            for (s, w) in [(SIDE_A, "A"), (SIDE_B, "B")] {
                println!("side {w}'s time DAA {}", p.x.time_of(s).unwrap_or(0));
            }
            let at_now = match a.get("daa") {
                Some(d) => Some(d.parse::<i64>().map_err(|_| "--daa is the chain's DAA score".to_string())?),
                None => None,
            };
            for (_, l) in crate::exit_cmds::locks_of(&p.x, at_now) {
                println!("{l}");
            }
            if at_now.is_none() {
                println!("(a side's time is read as a lock against the present: give --daa NOW)");
            }
        }
        "note" => {
            let (_, n, _, _) = note_at(path, &mut node, net)?;
            println!("a note of reserve {}: {}; asks {} KAS {}", &to_hex(&n.sid)[..16], if n.is_claim() { "a claim (no leg)" } else { "its leg leaves" }, fmt_kas(n.asked as i128), if n.payee == NONE { "for a key" } else { "into a reserve" });
        }
        _ => println!("a statement on a position with a side behind ({kind})"),
    }
    Ok(())
}

/// The lines of the one book of orders of tag 32 in `--dir`: each says each side's switch.
pub(crate) fn book_rows(a: &Args, rows: &mut Vec<crate::entrance::BookRow>, aside: &mut Vec<String>) -> R<()> {
    let Some(dir) = a.get("dir") else { return Ok(()) };
    let Ok(rd) = std::fs::read_dir(dir) else { return Ok(()) };
    let mut node = None;
    for f in rd.flatten() {
        let p = f.path().display().to_string();
        if kind_of(&p).as_deref() != Some("order") {
            continue;
        }
        match order_at(&p, &mut node, Network::Testnet10) {
            // (An order behind a reserve of another key is placed by anyone and matched by nobody: the take refuses it.
            // Review T39-6.)
            Ok((_, o, _)) if o.behind() && reserve_owner(dir, &o.sid, &mut node).is_some_and(|k| k != o.owner) => aside.push(format!("{p}: an order of tag 32 behind a reserve of another key: not takeable (KpfResTakeLeg refuses it)")),
            Ok((g, o, t)) => rows.push(crate::entrance::BookRow {
                // (Review IR20-6: `buy` and `sell` take an order behind a reserve from its rest's end, its reserve's file
                // in the folder: said where the present is known and before it, or where the file is not there.)
                passed: o.behind().then(|| behind_passed(dir, &o, g.f.daa, a.get("now").or_else(|| a.get("daa")).and_then(|d| d.parse::<i64>().ok()))).flatten(),
                ask: o.side_way() == SHORT,
                unit: o.price as i128,
                units: o.left,
                reserve: o.behind().then(|| format!("behind {}{}", &to_hex(&o.sid)[..8], if reserve_owner(dir, &o.sid, &mut None).is_none() { " (its reserve not in the folder)" } else { "" })),
                fee: (o.fee != 0).then(|| crate::entrance::fee_words(crate::bilateral_cmds::taker_pays(o.fee))),
                what: format!("an order of tag 32 (scale {}): its side {}; the other side {}; its fee number {} bp a day (resting, the fee it asks; crossing, the most it pays)", t.terms.scale, if o.behind() { "behind a reserve" } else { "in the position" }, if o.takes_behind() { "in the position or behind a reserve" } else { "in the position only" }, crate::entrance::bp2(o.fee)),
                landed: g.f.daa,
                number: Some(o.fee),
                taker_fee: Some(crate::bilateral_cmds::taker_pays(o.fee)),
            }),
            Err(x) => aside.push(format!("{p}: {x}")),
        }
    }
    Ok(())
}

/// `position deposit` of a position of this form: anyone adds to the margin of a side in the position
/// (`KpfBiDepositBehind`); a side behind keeps none there, its reserve backs it.
fn deposit(a: &Args) -> R<()> {
    let net = net_of(a, &["position", "side", "amount", "script", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    let mut node = connect(a)?;
    let (g, p) = position_at(a.need("position")?, &mut node, net)?;
    let side = side_of(a)?;
    if p.behind(side) {
        // (Live run 54, its second finding: this line said the reserve's addition was not built; it is.)
        return Err(format!("REFUSED: side {} is behind reserve {}: it keeps no margin in the position (its reserve backs it: its owner adds to the reserve, `reserve deposit --reserve R.json --amount KAS`)", if side == SIDE_A { "A" } else { "B" }, &to_hex(&p.sid_of(side))[..16]));
    }
    let delta = price(a, "amount")?;
    let s = bc::script_in(a, &g.lib, "KpfBiDepositBehind", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    crate::partial::coins_in_checked(a, &g.lib, g.f.covenant_id)?;
    let (b, next) = eb::deposit_behind(&g.lib, &g.live(p.clone()), &s, side, delta, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("side {}'s margin in the position: {} KAS, {} KAS more; the position holds {} KAS", if side == SIDE_A { "A" } else { "B" }, fmt_kas(next.margin_of(side) as i128), fmt_kas(delta as i128), fmt_kas((g.f.amount as i64 + delta) as i128));
    let sg = b.sign(&keys).map_err(e)?;
    done(a, "position deposit (KpfBiDepositBehind)", &sg, net, &mut node, &g.lib, &[Made::Position(0, next)], &[Made2::Script(1, "KpfBiDepositBehind")]).map(|_| ())
}

/// `position close --both` of a position of this form: the two sides sign; at `--price` the note an end of a side behind
/// writes there (no fee), and the rest to the side in the position (`KpfBiCloseBothBehind`). Refused where that note would
/// ask a reserve anything (rebuild D): only what the position holds moves.
fn close_both(a: &Args) -> R<()> {
    let net = net_of(a, &["position", "both", "price", "prices", "t0", "script", "feed-log", "no-wait"])?;
    let mut node = connect(a)?;
    let (g, p) = position_at(a.need("position")?, &mut node, net)?;
    let (t0, xs) = time_and_prices(a, &mut node, &p, 0)?;
    let x = xs[0];
    let end = p.both_at_prices(&xs, t0, g.f.amount as i64).map_err(e)?;
    // (Rebuild D: a close by both asks a reserve nothing; a gain a reserve owes closes by a statement.)
    if end.note.asked != 0 {
        return Err(format!("REFUSED: at that price the reserve behind side {} would owe {} KAS: a close by both asks a reserve nothing (rebuild D, docs/RESEARCH-RESERVE-EXPOSURE.md F1). Close by a statement (`position close`), whose price anyone may dispute. Nothing is sent", if end.note.side == SIDE_A { "A" } else { "B" }, fmt_kas(end.note.asked as i128)));
    }
    let (to_a, to_b) = match end.due {
        Some((k, d)) if k == p.x.a_key => (d, 0),
        Some((_, d)) => (0, d),
        None => (0, 0),
    };
    let s = bc::script_in(a, &g.lib, "KpfBiCloseBothBehind", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if !keys.has(&p.x.a_key) || !keys.has(&p.x.b_key) {
        return Err("REFUSED: a close by both is signed by both sides' keys: give each (--funder, --key)".into());
    }
    let (b, note) = eb::close_both_behind(&g.lib, &g.live(p.clone()), &s, end.note.side, end.note.asked, end.note_value, to_a, to_b, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("closed by both at {} KAS: the note of side {}'s reserve asks {} KAS{} and holds {} KAS; {}", fmt_kas(x as i128), if note.side == SIDE_A { "A" } else { "B" }, fmt_kas(note.asked as i128), if note.payee == NONE { " for the side in the position's key" } else { " into the other side's reserve" }, fmt_kas(end.note_value as i128), end.due.map(|d| format!("the side in the position is paid {} KAS", fmt_kas(d.1 as i128))).unwrap_or("nothing to a key".into()));
    let sg = b.sign(&keys).map_err(e)?;
    done(a, "position close --both", &sg, net, &mut node, &g.lib, &[Made::Note(0, note, p.x.legs.clone(), p.x.fees.clone())], &[Made2::Script(1, "KpfBiCloseBothBehind")]).map(|_| ())
}

/// `buy`/`sell --reserve MINE --dir DIR`: the best resting order of tag 32 in DIR that crosses the limit and takes a
/// side behind is aimed at by an order of mine behind my reserve at THAT order's limit (its least fill its whole size):
/// never one order at my limit. Under the exposure rule (docs/RESEARCH-RESERVE-EXPOSURE.md) a reserve's order never
/// crosses at once: it rests 600 DAA after it lands, open to anyone at its own limit. With a node (`--submit`) my order
/// is waited for in a block and through its rest, and then matched with the order it aimed at, if that still stands;
/// the next crossing order is met after. Without one, my order is placed and rests, and the command says when and how
/// it is matched. What is left is said; with `--rest` it is placed at the limit.
fn trade(a: &Args, buy: bool) -> R<()> {
    let Some(dir) = a.get("dir") else { return place(a, Some(buy)).map(|_| ()) };
    let net = net_of(a, &["market", "units", "price", "reserve", "dir", "rest", "positions", "coins-only", "anchor", "registry", "registry-unchecked", "market-unchecked", "lib", "lib-unchecked", "script", "scripts", "dispute-period", "bond-bps", "take", "min-fill", "tip", "expiry", "fee-bps", "force", "market-only", "daa"])?;
    crate::ccmds::book_open(a.need("market")?)?;
    bc::market_for_money(a)?;
    let mut node = connect(a)?;
    let (t, market, committee, scale, price_max) = crate::ccmds::market_parts(a.need("market")?)?;
    let tpl = bc::Book::of(BilateralTerms { t, market, committee, scale, price_max, dispute_period: int_or(a, "dispute-period", 600)?, bond_bps: int_or(a, "bond-bps", 1_000)? });
    // (One book a market: --fee-bps N the lines within N either way; none, the lines of no fee alone (review IR20-4).
    // docs/DESIGN-ONE-BOOK.md, 7.)
    let fee_most = crate::entrance::fee_bps_signed(a, true)?;
    let bound = fee_most.unwrap_or(0);
    println!("{}", crate::entrance::one_book_told(bound));
    if let Some(w) = crate::entrance::epoch_told(tpl.terms.t.late_daa, tpl.terms.dispute_period, crate::ccmds::committee_epoch_of(a.need("market")?)) {
        println!("{w}");
    }
    let (_, mine, _) = reserve_at(a.need("reserve")?, &mut node, net)?;
    let limit = price(a, "price")?;
    let mut want = parse_amount(a.need("units")?, scale)?;
    let (other, word) = if buy { (SHORT, "bought") } else { (LONG, "sold") };
    let crosses = |p: i64| if buy { p <= limit } else { p >= limit };
    // The book: orders of the other side (of a side in the position or behind a reserve), of these terms, that cross and
    // take a side behind, best first, at one price the older first.
    let mut found: Vec<(String, EitherOrder, Option<String>, Option<u64>)> = vec![];
    let mut passed: Vec<String> = vec![];
    for f in std::fs::read_dir(dir).map_err(|x| format!("--dir {dir}: {x}"))?.flatten() {
        let path = f.path().display().to_string();
        if !path.ends_with(".json") {
            continue;
        }
        let Ok((og, o, ot)) = order_at(&path, &mut node, net) else { continue };
        if o.side_way() != other || !crosses(o.price) {
            continue;
        }
        let at = format!("a resting {} order of tag 32 at {} KAS for {} unit(s)", if other == LONG { "long" } else { "short" }, fmt_kas(o.price as i128), fmt_units(o.left as i128, scale as i128));
        if ot != tpl {
            passed.push(format!("{at}: of other terms"));
        } else if !crate::entrance::trade_takes(fee_most, bc::taker_pays(o.fee)) {
            passed.push(format!("{at}: {}", crate::entrance::trade_fee_passed(fee_most, bc::taker_pays(o.fee))));
        } else if !o.takes_behind() {
            passed.push(format!("{at}: it takes no side behind (coins only)"));
        } else if o.owner == mine.owner || o.sid == mine.sid {
            passed.push(format!("{at}: your own"));
        } else if !o.behind() {
            found.push((path, o, None, og.f.daa));
        } else {
            // (Its reserve is in --dir and its owner placed it, or the take refuses it: review T39-6.)
            match reserve_file(dir, &o.sid, &mut node, net).and_then(|f| reserve_at(&f, &mut node, net).ok().map(|(_, r, _)| (f, r))) {
                Some((f, r)) if r.owner == o.owner => found.push((path, o, Some(f), og.f.daa)),
                Some(_) => passed.push(format!("{at}: behind a reserve of another key (KpfResTakeLeg refuses it)")),
                None => passed.push(format!("{at}: its reserve {} is not in --dir", &to_hex(&o.sid)[..16])),
            }
        }
    }
    found.sort_by_key(|(_, o, _, landed)| (if buy { o.price } else { -o.price }, landed.unwrap_or(u64::MAX)));
    for p in &passed {
        println!("passed over: {p}");
    }
    let mut met = 0;
    let mut rested = 0;
    for (path, o, theirs, _) in found {
        if want <= 0 {
            break;
        }
        let n = want.min(o.left);
        println!("at {} KAS: your order behind reserve {} of {} unit(s), its least fill all of it; it rests {REST_DAA} DAA (a minute) after it lands, open to anyone at its own limit, before any match may take it (the exposure rule); then the match, if that order still stands", fmt_kas(o.price as i128), &to_hex(&mine.sid)[..16], fmt_units(n as i128, scale as i128));
        let mut b = a.clone();
        b.command = "order place".into();
        for k in ["dir", "rest", "take", "scripts"] {
            b.unset(k);
        }
        b.set("direction", if buy { "long" } else { "short" });
        b.set("units", &fmt_units(n as i128, scale as i128));
        b.set("min-fill", &fmt_units(n as i128, scale as i128));
        b.set("price", &fmt_kas(o.price as i128));
        // (Its number exactly what this side pays at that order's fee: whoever rests, the same fee is written.)
        b.set("fee-bps", &fmt_units(bc::taker_pays(o.fee) as i128, 100));
        if let Some(f) = script_from(a, "KpfOrderPlace") {
            b.set("script", &f);
        }
        let placed = place(&b, None)?;
        let Some(mine_order) = placed.first().cloned() else {
            println!("the order's file was not written (--no-save): its match is not sent");
            break;
        };
        // (The exposure rule, docs/RESEARCH-RESERVE-EXPOSURE.md: a reserve's order never crosses at once. Without a node
        // the order rests and the command ends; with one it waits for the order's landing and its rest, then matches.)
        if !(a.has("submit") && node.is_some()) {
            rested += n;
            want -= n;
            println!("YOUR ORDER RESTS at {} KAS ({mine_order}): from {REST_DAA} DAA after it lands anyone may take it, at its own limit. From then `order match --{} {mine_order} --{} {path} --reserve {}{} --take T` meets the order it aimed at, if that still stands; from 1,200 DAA after it lands (it is firm until then) `order cancel --order {mine_order} --reserve {}` takes yours off", fmt_kas(o.price as i128), if buy { "long" } else { "short" }, if buy { "short" } else { "long" }, a.need("reserve")?, theirs.as_ref().map(|f| format!(" --reserve {f}")).unwrap_or_default(), a.need("reserve")?);
            break;
        }
        let at = kpf_protocol::network::p2sh_address(&ObjFile::load(&mine_order)?.redeem, net);
        let landed = crate::node::wait_outputs(&mut node, &at, std::time::Duration::from_secs(30), &mut |node| Ok(got(&mine_order, node, net).is_ok_and(|(g, _)| g.f.daa.is_some())))?;
        if !landed {
            println!("your order ({mine_order}) is in no block after thirty seconds: its match is not sent. Match it (`order match`) from {REST_DAA} DAA after it lands, or cancel it from 1,200 DAA after it lands (`order cancel --order FILE --reserve R`)");
            break;
        }
        let l = got(&mine_order, &mut node, net).ok().and_then(|(g, _)| g.f.daa).unwrap_or(0) as i64;
        let rl = reserve_at(a.need("reserve")?, &mut node, net).ok().and_then(|(g, _, _)| g.f.daa).unwrap_or(0) as i64;
        let from = kpf_protocol::either::takeable_from(l, rl);
        println!("your order landed at DAA {l}: it is takeable from DAA {from}, by anyone at its own limit; the match is sent then (a minute)");
        let waited = match node.as_mut() {
            Some(nd) => nd.wait_daa(std::time::Duration::from_secs(120), &mut |d| d as i64 > from)?,
            None => None,
        };
        if waited.is_none() {
            println!("the node's DAA score did not pass {from} in two minutes: the match is not sent. YOUR ORDER RESTS ({mine_order}): match it (`order match`), or cancel it once it is firm no more (`order cancel --reserve R`)");
            break;
        }
        let mut m = a.with_only(&["funder", "funding", "key", "node", "network", "fee-rate", "fee-max", "out-dir", "no-save", "submit"]);
        m.command = "order match".into();
        m.set(if buy { "long" } else { "short" }, &mine_order);
        m.set(if buy { "short" } else { "long" }, &path);
        m.set("units", &fmt_units(n as i128, scale as i128));
        m.set("price", &fmt_kas(o.price as i128));
        m.add("reserve", a.need("reserve")?);
        if let Some(f) = &theirs {
            m.add("reserve", f);
        }
        for t in a.all("take") {
            m.add("take", t);
        }
        if let Some(f) = script_from(a, "KpfOrderMatchBehind") {
            m.set("script", &f);
        }
        match match_cmd(&m) {
            Ok(()) => {
                met += n;
                want -= n;
                println!("{word} {} unit(s) at {} KAS, behind your reserve", fmt_units(n as i128, scale as i128), fmt_kas(o.price as i128));
            }
            Err(x) => {
                println!("the match was not sent: {x}");
                println!("YOUR ORDER RESTS at {} KAS ({mine_order}): from 1,200 DAA after it landed `order cancel --order {mine_order} --reserve {}` takes it off; the next crossing order is met", fmt_kas(o.price as i128), a.need("reserve")?);
                continue;
            }
        }
        if !(a.has("submit") && node.is_some()) {
            break;
        }
    }
    if met == 0 && rested == 0 {
        println!("no resting order of tag 32 that takes a side behind crosses {} KAS", fmt_kas(limit as i128));
    }
    if want > 0 {
        if a.has("rest") && met == 0 && rested == 0 {
            let mut b = a.clone();
            b.command = "order place".into();
            for k in ["dir", "rest", "take", "scripts"] {
                b.unset(k);
            }
            b.set("direction", if buy { "long" } else { "short" });
            b.set("units", &fmt_units(want as i128, scale as i128));
            place(&b, None)?;
        } else {
            println!("{} unit(s) are left{}", fmt_units(want as i128, scale as i128), if a.has("rest") { " (--rest places what is left once nothing crosses: run it again)" } else { ": --rest places them as your order at the limit" });
        }
    }
    Ok(())
}

/// Why `buy` or `sell` passes over `o`, an order behind a reserve that landed at `landed`, of the folder `dir`, at `now`
/// where it is known (review IR20-6): its reserve's file not there, of another key, or its rest not ended.
fn behind_passed(dir: &str, o: &EitherOrder, landed: Option<u64>, now: Option<i64>) -> Option<String> {
    let Some(f) = reserve_file(dir, &o.sid, &mut None, Network::Testnet10) else { return Some("an order behind a reserve whose file is not in the folder: its take is not built".into()) };
    let (g, r, _) = reserve_at(&f, &mut None, Network::Testnet10).ok()?;
    if r.owner != o.owner {
        return Some("an order behind a reserve of another key (KpfResTakeLeg refuses it)".into());
    }
    let from = takeable_from(landed? as i64, g.f.daa.unwrap_or(0) as i64);
    match now {
        Some(t) if t >= from => None,
        Some(t) => Some(format!("an order behind a reserve, taken from DAA {from} (its rest of {REST_DAA} DAA since it landed and its reserve's quiet of {QUIET_DAA}): now is {t}")),
        None => Some(format!("an order behind a reserve, taken from DAA {from} (its rest's end), with the copies of {} and {} in --scripts each {QUIET_DAA} DAA unspent", eb::MATCH_BEHIND.0, eb::MATCH_BEHIND.1)),
    }
}

/// What `buy` or `sell` of a side in the position needs to take `o`, an order behind a reserve that holds `ov` and
/// landed at `landed`, of the terms `book`, at `now` (reviews IR20-2 and IR20-6): its reserve's file in `dir`, of the
/// order's owner; a copy of the match of a side behind and one of its take among `--scripts`; the order's rest ended
/// and the reserve's and the copies' quiet (the exposure rule); and the match of `mine` (holding `mv`, landing at `now`:
/// the reserve's order rests, its limit and its number written) for `n` units, its take passing with nothing brought
/// into the reserve. Ok: the reserve's file, the take's copy and the match's copy. Err: why it is passed over.
#[allow(clippy::too_many_arguments)]
pub(crate) fn behind_taken(a: &Args, dir: &str, o: &EitherOrder, landed: Option<u64>, book: &bc::Book, mine: &EitherOrder, mv: i64, ov: i64, n: i64, now: i64) -> Result<(String, String, String), String> {
    let (mname, tname) = eb::MATCH_BEHIND;
    let rf = reserve_file(dir, &o.sid, &mut None, Network::Testnet10).ok_or("its reserve's file is not in --dir: the take is not built without it")?;
    let (g, r, _) = reserve_at(&rf, &mut None, Network::Testnet10)?;
    if r.owner != o.owner {
        return Err("behind a reserve of another key (KpfResTakeLeg refuses it)".into());
    }
    let (Some(mf), Some(tf)) = (script_from(a, mname), script_from(a, tname)) else { return Err(format!("a copy of {mname} and one of {tname} are not in --scripts: the match of a side behind runs them")) };
    let daa_of = |f: &str| read_json(f).ok().and_then(|v| v.get("daa").and_then(Value::as_i64)).unwrap_or(0);
    let landed = landed.ok_or("its file says no DAA: its rest's end is not known (--node URL reads it)")? as i64;
    let from = takeable_from(landed, g.f.daa.unwrap_or(0) as i64).max(copies_quiet_from(&[daa_of(&mf), daa_of(&tf)]));
    if now < from {
        return Err(format!("taken from DAA {from} (the exposure rule: its rest of {REST_DAA} DAA since it landed at DAA {landed}, its reserve's and the copies' quiet of {QUIET_DAA}): now is {now}; `buy` or `sell` again then, or `order match` with its reserve's take"));
    }
    let (long, lv, short, sv, side, landings) = if mine.side_way() == LONG { (mine, mv, o, ov, SIDE_B, [now, landed]) } else { (o, ov, mine, mv, SIDE_A, [landed, now]) };
    let m = either_match_at(&book.terms, long, lv, short, sv, n, o.price, landings).map_err(|x| format!("your order of {} unit(s) at its limit would not match it: {x}", fmt_units(n as i128, book.terms.scale as i128)))?;
    let leg = book.terms.leg(n, o.price);
    let row = r.row_for(&kpf_protocol::reserve::RowHead::of(&leg)).ok_or("its reserve has no row for this market: its four are other markets'")?;
    match take_shortfall(&r, side, &leg, m.position.x.fee_of(0).as_ref(), row) {
        None => Err("its reserve's take refuses it whatever the match brings (it is called, or its rows are other markets')".into()),
        Some(0) => Ok((rf, tf, mf)),
        Some(x) => Err(format!("its reserve holds {} KAS too little free for this take (the new leg's floor, or its gate over every row): `order match --add-max KAS` brings them into it", fmt_kas(x as i128))),
    }
}

/// The copy of `name` among `--scripts DIR`'s files, the newest by name.
fn script_from(a: &Args, name: &str) -> Option<String> {
    let dir = a.get("scripts")?;
    let want = format!("-script-{name}.json");
    std::fs::read_dir(dir).ok()?.flatten().map(|en| en.path().display().to_string()).filter(|f| f.ends_with(&want)).max()
}

/// The owner of the reserve `sid` whose file is in `dir`.
fn reserve_owner(dir: &str, sid: &[u8; 32], node: &mut N) -> Option<[u8; 32]> {
    let f = reserve_file(dir, sid, node, Network::Testnet10)?;
    reserve_at(&f, node, Network::Testnet10).ok().map(|(_, r, _)| r.owner)
}

/// The file in `dir` of the reserve `sid`.
pub(crate) fn reserve_file(dir: &str, sid: &[u8; 32], node: &mut N, net: Network) -> Option<String> {
    std::fs::read_dir(dir).ok()?.flatten().map(|en| en.path().display().to_string()).find(|p| kind_of(p).as_deref() == Some("reserve") && reserve_at(p, node, net).is_ok_and(|(_, r, _)| r.sid == *sid))
}

// ---------------------------------------------------------------- several legs

/// Who signs a merge or a net: `--both` both keys, `--alone` the key given of the two, else nobody.
fn by_flags(a: &Args, p: &Either, keys: &kpf_protocol::tx::KeySet) -> R<kpf_protocol::either::By> {
    use kpf_protocol::either::By;
    Ok(if a.has("both") {
        if !(keys.has(&p.x.a_key) && keys.has(&p.x.b_key)) {
            return Err("REFUSED: --both asks A's and B's keys (--funder, --key)".into());
        }
        By::Both
    } else if a.has("alone") {
        if keys.has(&p.x.a_key) {
            By::A
        } else if keys.has(&p.x.b_key) {
            By::B
        } else {
            return Err("REFUSED: --alone signs with a side's key: neither was given (--key)".into());
        }
    } else {
        By::Nobody
    })
}

/// The position with `f` of each key in its place (`thin_build::sign_apart`'s twin).
fn keyed(p: &Either, f: kpf_protocol::thin_build::Swap) -> Either {
    Either { x: kpf_protocol::bilateral::Bilateral { a_key: f(p.x.a_key), b_key: f(p.x.b_key), ..p.x.clone() }, ..p.clone() }
}

/// What a leaver's side sold writes beside the position, as `key sign` is given it: the leaver's note, and its reserve as
/// it was.
fn sold_states(p: &Either, h: &kpf_protocol::either::Handed, lr: Option<&(Got, Reserve, [u8; 32])>) -> Vec<Seen> {
    let mut v = vec![Seen::Bil(BilateralObj::Either(EitherObj::Position(p.clone()))), Seen::Bil(BilateralObj::Either(EitherObj::Position(h.position.clone())))];
    if let Some((n, _)) = h.note {
        v.push(Seen::Bil(BilateralObj::Either(EitherObj::Note { n, legs: p.x.legs.clone(), fees: p.x.fees.clone() })));
    }
    if let Some((_, r, seed)) = lr {
        v.push(Seen::Bil(BilateralObj::Either(EitherObj::Reserve { r: *r, seed: *seed })));
    }
    v
}

/// `position merge --position P --with Q` of two positions of this form of the same two keys and reserves
/// (`KpfBiMergeBehind`): one of several legs, by nobody's signature where neither side stated on them, by a side's key
/// alone (`--alone`) or both (`--both`) as a bilateral merge asks. Each side behind's second least is paid back to its key.
fn merge(a: &Args) -> R<()> {
    let net = net_of(a, &["position", "with", "alone", "both", "script", "partial"])?;
    let mut node = connect(a)?;
    let (g1, p1) = position_at(a.need("position")?, &mut node, net)?;
    let (g2, p2) = position_at(a.need("with")?, &mut node, net)?;
    // (Both sides behind: one market a position (the founder's decision 5, docs/DESIGN-LAYOUT-W3.md, "As built, build
    // LEGS"). A mark or a part of several legs with both sides behind is not built, and each reserve counts each leg's
    // floor whether legs share a position or not, so a split costs no margin.)
    if p1.mark_both() && p1.x.legs.iter().chain(&p2.x.legs).any(|l| l.market != p1.x.legs[0].market) {
        return Err("REFUSED: both sides are behind their reserves: the tool keeps one market a position there (a mark or a part of several legs with both sides behind is not built, and a reserve counts each leg's floor whether the legs share a position or not, so keeping them apart costs no margin). Nothing is sent".into());
    }
    let fee = p1.flagged() || p2.flagged();
    let name = if fee { "KpfBiMergeHoldingFeeBehind" } else { "KpfBiMergeBehind" };
    let s = bc::script_in(a, &g1.lib, name, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    // (Two people, docs/GOAL-COVERAGE.md, H2: --partial writes it signed by one side, for the other to sign last.)
    if a.has("partial") && !fee && !a.has("both") {
        return Err("REFUSED: --partial is of a merge both sides sign: give --both (a merge by nobody's signature or one side's is sent whole)".into());
    }
    let by = if fee || a.has("partial") {
        if !a.has("partial") && !(keys.has(&p1.x.a_key) && keys.has(&p1.x.b_key)) {
            return Err("REFUSED: a merge of a position with a holding fee is signed by both keys (KpfBiMergeHoldingFeeBehind): give each (--funder, --key), or --partial FILE for the other to sign last".into());
        }
        kpf_protocol::either::By::Both
    } else {
        by_flags(a, &p1, &keys)?
    };
    let r = rate(a)?;
    let build = |f: kpf_protocol::thin_build::Swap| {
        let funds = kpf_protocol::thin_build::swap_funds(&fu, f);
        let pay = Payer { funds: &funds, change_to: f(fk), rate: r };
        let (x1, x2) = (g1.live(keyed(&p1, f)), g2.live(keyed(&p2, f)));
        if fee { eb::merge_behind_fee(&g1.lib, &x1, &x2, &s, pay) } else { eb::merge_behind(&g1.lib, &x1, &x2, &s, by, pay) }.map_err(|x| format!("REFUSED: {x}"))
    };
    let (b, one) = build(&|k| k)?;
    println!("one position of {} legs; A's margin {} KAS, B's {} KAS; each side behind's second least back to its key{}", one.x.legs.len(), fmt_kas(one.x.a_margin as i128), fmt_kas(one.x.b_margin as i128), if fee { "; each leg keeps its fee and its clock" } else { "" });
    let states: Vec<Seen> = [&p1, &p2, &one].into_iter().map(|p| Seen::Bil(BilateralObj::Either(EitherObj::Position(p.clone())))).collect();
    if crate::partial::written(a, "position merge", &|f| build(f).map(|t| t.0), &keys, net, &g1.lib, &states, "--agree-merge")? {
        return Ok(());
    }
    let sg = b.sign(&keys).map_err(e)?;
    done(a, &format!("position merge ({name})"), &sg, net, &mut node, &g1.lib, &[Made::Position(0, one)], &[Made2::Script(1, name)]).map(|_| ())
}

/// `leg net --position P --legs I,J` of a position of this form of several legs (`KpfBiNetBehind`): two legs of
/// opposite directions set off by the smaller's size, at their own entries; the note of the two pieces is applied to
/// its reserve with `reserve apply-note`.
fn net_legs(a: &Args) -> R<()> {
    let net = net_of(a, &["position", "legs", "alone", "both", "script"])?;
    let mut node = connect(a)?;
    let (g, p) = position_at(a.need("position")?, &mut node, net)?;
    let v: Vec<usize> = a.need("legs")?.split(',').map(|x| x.trim().parse::<usize>()).collect::<Result<Vec<_>, _>>().map_err(|_| "--legs I,J: the two legs, counted from 0")?;
    let [i, j] = v[..] else { return Err("--legs I,J: two legs, counted from 0".into()) };
    let (ia, ib) = (i.min(j), i.max(j));
    let name = if p.flagged() { "KpfBiNetHoldingFeeBehind" } else { "KpfBiNetBehind" };
    let s = bc::script_in(a, &g.lib, name, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let by = by_flags(a, &p, &keys)?;
    let pay = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let (b, after, note, least) = if p.flagged() {
        // (The time the cancelled units' balance is paid to: the input shown's landing, where one is read at all.)
        let latest = fu.iter().map(|c| c.daa as i64).max().unwrap_or(0);
        let t = p.x.net_fee_time(ia, ib, latest);
        if t != 0 {
            println!("the cancelled units owe each other a fee on balance: it is paid to DAA {t}, the side it is paid to signing");
        }
        eb::net_behind_fee(&g.lib, &g.live(p.clone()), &s, ia, ib, t, by, pay).map_err(|x| format!("REFUSED: {x}"))?
    } else {
        eb::net_behind(&g.lib, &g.live(p.clone()), &s, ia, ib, by, pay).map_err(|x| format!("REFUSED: {x}"))?
    };
    let pieces = p.net_pieces(ia, ib).ok_or("the legs")?;
    println!("set off {} unit(s) of legs {ia} and {ib}: the note of side {}'s reserve asks {} KAS and holds {} KAS; {} leg(s) left; apply the note with `reserve apply-note`", pieces[0].size, if note.side == SIDE_A { "A" } else { "B" }, fmt_kas(note.asked as i128), fmt_kas(least as i128), after.x.legs.len());
    let sg = b.sign(&keys).map_err(e)?;
    done(a, &format!("leg net ({name})"), &sg, net, &mut node, &g.lib, &[Made::Position(0, after), Made::Note(2, note, pieces.to_vec(), p.net_piece_fees(ia, ib))], &[Made2::Script(1, name)]).map(|_| ())
}

// ---------------------------------------------------------------- a hand-over and an offered side

/// A newcomer behind its reserve (`--reserve`, `--take`): refused. A hand-over or an offer's take whose newcomer is behind
/// a reserve took the leg into a new reserve at the leg's old entry (docs/DESIGN-RESERVE-SOUND.md, 4.6, rebuild D): the
/// plain form serves, the leaver closes and the newcomer enters by a match.
fn newcomer_refused(a: &Args) -> R<()> {
    if a.has("reserve") || a.has("take") {
        return Err("REFUSED: a newcomer behind a reserve does not take a side by hand-over or offer (rebuild D, docs/DESIGN-RESERVE-SOUND.md 4.6): the leaver closes its side, and the newcomer enters by a match (`buy`/`sell --reserve MINE`). Nothing is sent".into());
    }
    Ok(())
}

/// The leaver's reserve where `side` is behind (`--leaver-reserve R`): shown in a hand-over or a taking and written
/// again as it was; the side is handed over only where it holds what its owner's withdrawal keeps. None where the side
/// is in the position.
fn leaver_reserve_of(a: &Args, p: &Either, side: i64, node: &mut N, net: Network) -> R<Option<(Got, Reserve, [u8; 32])>> {
    if !p.behind(side) {
        return Ok(None);
    }
    let path = a.get("leaver-reserve").ok_or("REFUSED: the leaving side is behind a reserve: give --leaver-reserve R, its file (it is shown and written again as it was; the side is handed over only where the reserve holds what its owner's withdrawal keeps), or use the plain form: close the side, and let the newcomer enter")?;
    let (g, r, seed) = reserve_at(path, node, net)?;
    if r.sid != p.sid_of(side) {
        return Err("REFUSED: --leaver-reserve is not the reserve behind the leaving side".into());
    }
    Ok(Some((g, r, seed)))
}

/// The reserve a newcomer would face, `sid`, read before it signs (docs/DESIGN-H3-H4.md, 2.5; review A24F-8): no script
/// shows it. From the file `facing`, or its file beside the position's; of the library and the registry `of` the position's
/// own, for anyone writes a reserve of that id under a registry of its own. Not read, or called, it is refused without
/// --force: what a called one owes beyond a leg's floor is a claim. `None`: no reserve faced, or not read (--force).
pub(crate) fn faced(a: &Args, sid: &[u8; 32], of: (&[u8; 32], kaspa_consensus_core::Hash), facing: Option<&str>, node: &mut N, net: Network) -> R<Option<Reserve>> {
    if *sid == NONE {
        return Ok(None);
    }
    let beside = a.get("position").and_then(|p| Path::new(p).parent().map(|d| if d.as_os_str().is_empty() { ".".to_string() } else { d.display().to_string() }));
    let Some(path) = facing.map(String::from).or_else(|| beside.and_then(|d| reserve_file(&d, sid, node, net))) else {
        forced(a, format!("the side faces the reserve {}, which owes it its gains, and it was not read: give --facing FILE, its file as it stands now (`registry sync` writes it)", &to_hex(sid)[..16]))?;
        return Ok(None);
    };
    let (g, r, _) = reserve_at(&path, node, net)?;
    if r.sid != *sid || g.lib != *of.0 || g.f.covenant_id != of.1 {
        return Err(format!("REFUSED: {path} is not the reserve behind the other side of this position. Nothing is signed"));
    }
    println!("the reserve you would face ({path}) holds {} KAS, owes {} KAS, and keeps {} KAS for the floors of its legs: {} KAS free; it is {}", fmt_kas(r.held as i128), fmt_kas(r.owed as i128), fmt_kas(r.floors() as i128), fmt_kas(r.free() as i128), if r.called != 0 { "CALLED" } else { "not called" });
    if r.called != 0 {
        forced(a, "the reserve you would face is called: a gain of yours is paid its leg's floor at once and the rest as a claim among others".into())?;
    }
    Ok(Some(r))
}

/// Refused, or with --force said and gone on with.
pub(crate) fn forced(a: &Args, why: String) -> R<()> {
    if !a.has("force") {
        return Err(format!("REFUSED: {why}. Or --force. Nothing is signed"));
    }
    println!("WARNING: {why} (--force)");
    Ok(())
}

/// Review A24F-8: the gain of the side bought, at `what`, held to what the reserve that owes it pays at once, `free` with
/// the legs' own floor.
pub(crate) fn gain_backed(a: &Args, what: &str, gain: i64, free: i64) -> R<()> {
    if gain > free {
        forced(a, format!("at {what} the side has gained {} KAS and the reserve that owes it holds {} KAS free: the rest would be a claim", fmt_kas(gain as i128), fmt_kas(free as i128)))?;
    }
    Ok(())
}

/// What the newcomer of `side` takes over of each leg's holding fee to `now` (a fee owed is counted in what a taker is
/// shown: the clock does not start again at a hand-over).
fn fees_told(p: &Either, side: i64, now: i64) {
    for (i, l) in p.x.legs.iter().enumerate() {
        if let Some(f) = p.x.fee_of(i) {
            let pays = (side == SIDE_A) == f.a_pays(l);
            println!("you take over leg {}'s holding fee: you {} {} sompi a unit a day ({} KAS a day); {} KAS owed from its clock to DAA {now} is yours {} at the end, beside what the price says", i + 1, if pays { "pay" } else { "are paid" }, f.fee.abs(), fmt_kas(f.day(l) as i128), fmt_kas(f.paid_to(l, now).0 as i128), if pays { "to pay" } else { "to be paid" });
        }
    }
}

/// What a newcomer is held to before it buys `side` of `p` with `after` its margin in the position (review A24F-8), as the
/// buyer of a side of 183 bytes is: the committee that prices the legs (--committee), how the side and the other one stand
/// at the market (`word`: the flag that says it), and of an other side behind a reserve that reserve: read (--facing FILE,
/// or its file beside the position's), not called, and holding free what the side would gain. --force takes a side whose
/// standing or reserve is refused, never one of a committee below the line or not given.
/// (`a`'s --price is the market's here: `side_cmds::side_bought`, which alone calls it.)
pub(crate) fn newcomer_judged(a: &Args, of: (&[u8; 32], kaspa_consensus_core::Hash), p: &Either, b: &crate::side_cmds::Bought, node: &mut N, net: Network) -> R<()> {
    let (side, after, word) = (b.side, b.after, b.word);
    let j = a.with_only(&["node", "network", "daa", "committee", "dir", "judge-stake", "feed-log", "force", "price"]);
    let now = if a.has("daa") || node.is_some() { crate::ocmds::now(a, node)? as i64 } else { 0 };
    if p.x.has_fee() && now == 0 {
        return Err("REFUSED: the position carries a holding fee, and what it owes is counted at the present: give --daa N or --node URL. Nothing is signed".into());
    }
    let held = |why: String| forced(a, why);
    let sets = bc::maintenance_prices(&j, &p.x)?;
    let under = match a.get("dir") {
        Some(d) => bc::positions_in(d, node, net)?,
        None => vec![],
    };
    match bc::committee_line(&j, &p.x, &under, sets.first().map(|s| s.1.as_slice()), after - p.margin_of(side), node, net)? {
        Ok(said) => said.iter().for_each(|s| println!("{s}")),
        Err(why) => return Err(format!("REFUSED: {why}. No side under it is bought, and --force does not buy it")),
    }
    let other = 3 - side;
    // (What a close of this side is paid at once and whole: the legs' own floor beside what is free.)
    let floor = floors_out(&p.x.t, other, &p.x.legs, &p.fees()).unwrap_or(0);
    let free = faced(a, &p.sid_of(other), of, a.get("facing"), node, net)?.map(|r| r.free() + floor);
    if sets.is_empty() {
        held(format!("how the side stands is judged at the market before it is bought: give --{word} KAS (once a market, in the order the legs name them){}", if word == "price" { ", or --feed-log FILE" } else { "" }))?;
    }
    for (i, (what, px)) in sets.iter().enumerate() {
        let rows = p.x.trace_at(px, now);
        let row = rows.last().ok_or("the position has no leg")?;
        let gain = |s: i64| if s == SIDE_A { row.gain } else { -row.gain };
        for s in [side, other] {
            // (The other side is judged at the present alone: at the past times it is this side that could be ended.)
            if p.behind(s) && s == other || s == other && i > 0 {
                continue;
            }
            let (w, whole) = row.asked(s);
            let due = if s == side { after } else { p.margin_of(s) } as i128 + gain(s) as i128;
            let line = kpf_protocol::bilateral::rate_up(w, p.x.t.mmr_bps + p.x.t.g_bps) as i128 + whole as i128;
            let who = if s == side { "the side you buy" } else { "the side against you" };
            if i == 0 {
                println!("  at {what} ({} KAS): {who} stands at {} KAS, its line {} KAS", px.iter().map(|v| fmt_kas(*v as i128)).collect::<Vec<_>>().join(", "), fmt_kas(due), fmt_kas(line));
            }
            if due < line {
                held(format!("at {what} {who} stands below its line: {}", if s == side { "the other side may liquidate it at a grid time up to a max delay before the taking: bring more margin" } else { "it may not pay all it owes you" }))?;
            }
        }
        if let Some(v) = free.filter(|_| i == 0) {
            gain_backed(a, what, gain(side), v)?;
        }
    }
    Ok(())
}

/// What the side that stays is, and what a newcomer is let in as (RE-3), said before a hand-over or a taking.
fn stayer_told(p: &Either, side: i64) {
    let o = 3 - side;
    println!("the side that stays: {}; a newcomer in the position is let in, one behind a reserve is refused (it enters by a match after the leaver closes: rebuild D)", if p.behind(o) { format!("behind reserve {}", &to_hex(&p.sid_of(o))[..16]) } else { "in the position".to_string() });
}

/// `position hand-over --position P --side a|b --to KEY [--margin KAS] [--paid KAS] [--price KAS]` of a position of this
/// form (`KpfBiHandOverBehind`, or `KpfBiHandOver` of a leaver in the position) to a newcomer in the position: both keys sign (`--funder`, `--key`); the newcomer funds.
fn hand_over(a: &Args) -> R<()> {
    let net = net_of(a, &["position", "side", "to", "reserve", "take", "margin", "paid", "price", "daa", "script", "mark", "close-at", "t0", "leaver-reserve", "partial", "committee", "dir", "judge-stake", "facing", "force", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    let mut node = connect(a)?;
    let (g, p) = position_at(a.need("position")?, &mut node, net)?;
    let side = side_of(a)?;
    let to = crate::keys::party(a.need("to")?, net)?;
    newcomer_refused(a)?;
    stayer_told(&p, side);
    let now = if a.has("daa") || node.is_some() { crate::ocmds::now(a, &mut node)? as i64 } else { 0 };
    if p.x.has_fee() && now == 0 {
        return Err("REFUSED: the position carries a holding fee, and what it owes is counted at the present: give --daa N or --node URL. Nothing is sent".into());
    }
    fees_told(&p, side, now);
    // (The limits told before an entry of a position with a side behind a reserve: the newcomer enters one.)
    for l in limits_told() {
        println!("{l}");
    }
    if let Some(w) = crate::entrance::epoch_told(p.x.t.late_daa, p.x.dispute_period, None) {
        println!("{w}");
    }
    for l in crate::entrance::watch_told(p.x.bond_bps, p.x.t.g_bps, p.x.t.late_daa, p.x.dispute_period, false) {
        println!("{l}");
    }
    let margin = if a.has("margin") { price(a, "margin")? } else { 0 };
    let paid = if a.has("paid") { price(a, "paid")? } else { 0 };
    let price_beside = if a.has("price") { price(a, "price")? } else { 0 };
    let by = p.hand_over_by(side);
    let s = bc::script_in(a, &g.lib, by, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let leaver = p.x.key_of(side).ok_or("a side is a or b")?;
    let apart = a.has("partial");
    if !apart && (!keys.has(&leaver) || !keys.has(&to)) {
        return Err("REFUSED: a hand-over is signed by the side's key and the newcomer's: give each (--funder, --key), or --partial FILE for the others to sign after you".into());
    }
    let stayer = p.x.key_of(3 - side).ok_or("a side is a or b")?;
    if p.backing_changes(side, false) {
        if !keys.has(&stayer) && !apart {
            if a.has("close-at") {
                return plain_close(a, side);
            }
            return Err(plain_form(side, "hand-over"));
        }
        stayer_signs(a, &p, side, margin)?;
    }
    let lr = leaver_reserve_of(a, &p, side, &mut node, net)?;
    let rt = rate(a)?;
    let build = |f: kpf_protocol::thin_build::Swap| {
        let funds = kpf_protocol::thin_build::swap_funds(&fu, f);
        let lr_live = lr.as_ref().map(|(gl, r, _)| gl.live(Reserve { owner: f(r.owner), ..*r }));
        eb::hand_over_behind(&g.lib, &g.live(keyed(&p, f)), &s, side, f(to), lr_live.as_ref(), margin, paid, price_beside, Payer { funds: &funds, change_to: f(fk), rate: rt }).map_err(|x| format!("REFUSED: {x}"))
    };
    let (b, h) = build(&|k| k)?;
    if !keys.has(&leaver) {
        let b = crate::side_cmds::Bought { side, after: h.position.margin_of(side), word: "mark" };
        crate::side_cmds::side_bought(a, &Seen::Bil(BilateralObj::Either(EitherObj::Position(p.clone()))), (&g.lib, &g.f), &b, &mut node, net)?;
    }
    println!("side {} handed to {}: in the position with {} KAS; the position holds {} KAS", if side == SIDE_A { "A" } else { "B" }, &to_hex(&to)[..16], fmt_kas(h.position.margin_of(side) as i128), fmt_kas(h.value as i128));
    if let Some((n, v)) = h.note {
        println!("the leaver was behind its reserve: it is paid into it (RE-5), by its note that takes the legs out at their entries and holds {} KAS (the side's least and {} KAS paid); apply it with `reserve apply-note`", fmt_kas(v as i128), fmt_kas(paid as i128));
        let _ = n;
    } else if h.to_leaver + price_beside > 0 {
        println!("the leaver, in the position, is paid {} KAS at its key", fmt_kas((h.to_leaver + price_beside) as i128));
    }
    let last = format!("--price {} (the leaver){}", fmt_kas((if p.behind(side) { paid } else { h.to_leaver + price_beside }) as i128), if p.backing_changes(side, false) { "; --least-margin KAS (the side that stays)" } else { "" });
    if crate::partial::written(a, "position hand-over", &|f| build(f).map(|t| t.0), &keys, net, &g.lib, &sold_states(&p, &h, lr.as_ref()), &last)? {
        return Ok(());
    }
    let sg = b.sign(&keys).map_err(e)?;
    let at = |x: &[u8; 32]| sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&g.lib, x));
    let mut made = vec![Made::Position(0, h.position.clone())];
    if let Some((n, _)) = h.note {
        made.push(Made::Note(at(&n.hash()).ok_or("the leaver's note")?, n, p.x.legs.clone(), p.x.fees.clone()));
    }
    let scripts = vec![Made2::Script(1, by)];
    if let Some((_, r, seed)) = lr.as_ref() {
        made.push(Made::Reserve(at(&r.hash()).ok_or("the leaver's reserve")?, *r, *seed));
    }
    done(a, &format!("position hand-over ({by})"), &sg, net, &mut node, &g.lib, &made, &scripts).map(|_| ())
}

/// A change of what backs a side, by a hand-over or a taking, without the side that stays (review T40-1): refused, and
/// the plain form said, which the side that stays need not sign: the leaver closes its legs at a price of the grid (an
/// end, disputed where it is not the market's, that pays the side that stays all it is owed) and the newcomer enters at
/// the market against a resting order.
fn plain_form(side: i64, cmd: &str) -> String {
    let s = if side == SIDE_A { "a" } else { "b" };
    format!("REFUSED: this {cmd} changes what backs side {s} (a reserve for coins, coins for a reserve, or one reserve for another), and the side that stays has not signed (give its key, --key): a new backing is measured at the leg's entry, not at the market, and what the leaver owes since the entry would be paid by nobody (review T40-1). Without its signature the plain form serves, in two steps: the leaver closes its legs by its own key at a price of the grid (`position close --position P --side {s} --price X --t0 T`, or this command with --close-at X --t0 T: an end, disputed where it is not the market's, that pays the side that stays all it is owed), then the newcomer enters at the market against a resting order (`buy`/`sell`). Nothing is sent")
}

/// What the side that stays signs where a side's backing changes (review T40-1): who backs the other side after, with
/// what, and the leg's loss or gain at the market's last reading (`--mark X`) that nobody pays at this change.
fn stayer_signs(a: &Args, p: &Either, side: i64, margin: i64) -> R<()> {
    let after = format!("in the position with {} KAS", fmt_kas(margin as i128));
    println!("THE SIDE THAT STAYS SIGNS (review T40-1): after this, side {} is backed {after}, not by what backs it now", if side == SIDE_A { "A" } else { "B" });
    if a.has("mark") {
        let m = price(a, "mark")?;
        let g: i64 = p.x.legs.iter().map(|l| { let (w, we) = (l.worth(m), l.worth(l.entry)); if l.dir == LONG { w - we } else { we - w } }).sum();
        let mine = if side == SIDE_A { g } else { -g };
        println!("  at {} KAS (--mark) the leaving side {} {} KAS since the entry, which this change does not settle", fmt_kas(m as i128), if mine < 0 { "owes" } else { "is owed" }, fmt_kas(mine.unsigned_abs() as i128));
    } else {
        println!("  give --mark X to see what the leaving side owes or is owed at the market since the entry, which this change does not settle");
    }
    Ok(())
}

/// The plain form's first step under `position hand-over` or `offer take` where the side that stays has not signed:
/// the leaver's close of its legs at `--close-at X` of `--t0 T` (`position close`).
fn plain_close(a: &Args, side: i64) -> R<()> {
    let mut c = a.clone();
    for k in ["to", "reserve", "take", "margin", "paid", "price", "daa", "mark", "close-at", "script", "side", "leaver-reserve"] {
        c.unset(k);
    }
    c.add("side", if side == SIDE_A { "a" } else { "b" });
    c.add("price", a.need("close-at")?);
    println!("the side that stays has not signed: the plain form, step 1: the leaver closes its legs at {} KAS (an end, disputable, that pays the side that stays all it is owed); step 2, once it is applied: the newcomer enters at the market (`buy`/`sell` against a resting order)", a.need("close-at")?);
    state(&c, KIND_POSITION_CLOSE)
}

/// `offer place --position P --side a|b --price KAS [--gift KAS] [--to KEY] [--expiry DAA]` of a position of this form:
/// the note of `KpfOfferPlaceBilateral` (which never reads the position), its hash of the 249 bytes; the side's key
/// signs and funds.
/// `offer place --to` of a key that begins with the exit's mark: a ticket is placed by `position exit` alone.
pub(crate) const EXIT_TO_REFUSED: &str = "REFUSED: --to begins with the exit's mark (EXIT_MARK, docs/DESIGN-EXIT-ONE.md 2.1): that note is a ticket, which nobody takes; a ticket is placed by `position exit --stop X --take Y` alone";

/// `position exit` of a position of this form: the side's own close (`position close`, the default way out).
pub(crate) fn own_close(a: &Args) -> R<()> {
    state(a, KIND_POSITION_CLOSE)
}

/// `position exit --execute --ticket T` of a position of this form (docs/DESIGN-EXIT-ONE.md, 2.3): the close of the ticket's
/// side at `--price` (or `--prices`, one a leg) of `--t0`, stated by the funder, whatever key it is, through the side's
/// exit note `note` (KpfBiStateBehind, the note at the third place). The reserve its note asks is shown where the ask
/// would raise the bond beyond what the position holds (`--reserve FILE`, or its file beside the position's: review
/// IR5-3). The note's coins are the close's last entry, paid to the funder when the close is applied.
pub(crate) fn exit_by_note(a: &Args, note: &OLive<kpf_protocol::exit::ExitNote>) -> R<()> {
    let net = net_of(a, &["position", "ticket", "execute", "price", "prices", "t0", "script", "reserve", "stater", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    let mut node = connect(a)?;
    let (g, p) = position_at(a.need("position")?, &mut node, net)?;
    let side = note.s.side;
    let t0 = int_or(a, "t0", -1)?;
    if t0 < 0 || t0 % 100 != 0 {
        return Err("--t0 DAA: the grid time of the close (a multiple of 100 DAA)".into());
    }
    let xs = leg_prices(a, &p)?;
    let (fk, mut keys, fu) = funding(a, net, &mut node)?;
    // (`--stater FILE`: a key that states it, the funder paying; review IR22-3.)
    let stater = crate::exit_cmds::stater_given(a, &mut keys)?.unwrap_or(fk);
    crate::partial::stranger_checked(a, &keys, [p.x.a_key, p.x.b_key], &g.lib, g.f.covenant_id)?;
    let held = g.f.amount as i64;
    // (A part through the ticket where the level fired keeps units of its leg: docs/DESIGN-LAYOUT-W3.md, 4.1. A mark of
    // the side that cuts the leg, its amount the ticket's fee: out of the side's margin in the position, out of the
    // ticket's own coins where it is behind. The ticket written again: it stands after the part.)
    let n = note.s;
    let pk = xs.get((n.k as usize).wrapping_sub(1)).copied().ok_or("the ticket names no leg of this position")?;
    // (A leg out through the ticket, docs/DESIGN-LEG-OUT.md 2.3: where a leg out is built (two to four legs, one side
    // behind) a level that keeps nothing, and the time, take the ticket's leg out, the position going on.)
    if n.out_fires(pk, t0, p.x.t.g_bps) && p.legs_out_built() {
        let mut shown_file = a.get("reserve").map(String::from);
        let shows = p.legs_mark_shows(side, &xs, t0, held);
        if shown_file.is_none() {
            if let Some(ns) = shows {
                let beside = Path::new(a.need("position")?).parent().map(|d| d.display().to_string()).unwrap_or_else(|| ".".into());
                shown_file = Some(reserve_file(&beside, &p.sid_of(ns), &mut node, net).ok_or("REFUSED: the leg out asks the reserve behind more than this position holds: the statement shows that reserve (review IR5-3). Give --reserve FILE")?);
            }
        }
        let shown = match shown_file.as_deref() {
            Some(rf) if shows.is_some() => Some(reserve_at(rf, &mut node, net)?),
            _ => None,
        };
        let pos = g.live(p.clone());
        let live_shown = shown.as_ref().map(|(gr, r, _)| gr.live(*r));
        let rt = rate(a)?;
        let s = bc::part_in(a, &g.lib, p.named("KpfBiStateBehind"), &mut node, net, |s| eb::ticket_out_legs_behind(&g.lib, &pos, note, s, side, &xs, t0, stater, live_shown.as_ref(), Payer { funds: &fu, change_to: fk, rate: rt }))?;
        let (b, st, tk, m) = eb::ticket_out_legs_behind(&g.lib, &pos, note, &s, side, &xs, t0, stater, live_shown.as_ref(), Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|x| format!("REFUSED: {x}"))?;
        let who = if p.x.key_of(side) == Some(stater) { "your own key: it writes your side's time, and so ends your tickets" } else if p.x.key_of(3 - side) == Some(stater) { "the counterparty's key: it writes its own time; the side's tickets on the other legs stand" } else { "a key of neither side: it writes no time; the side's tickets on the other legs stand" };
        println!("a leg out of side {} through its ticket at {} KAS (leg {}), stated by {} ({who}): leg {} leaves whole at its price, the other {} leg(s) going on; the ticket's fee {} KAS, paid to you at the apply out of side {}'s {}{}; its bond {} KAS, back at the apply; the ticket is written again, and fires on nothing once its leg is gone (docs/DESIGN-LEG-OUT.md)", if side == SIDE_A { "A" } else { "B" }, fmt_kas(pk as i128), n.k, kpf_protocol::network::p2pk_address(&stater, net), n.k, p.x.legs.len() - 1, fmt_kas(n.fee as i128), if side == SIDE_A { "A" } else { "B" }, if p.behind(side) { "ticket's own coins" } else { "margin" }, if m.paid > 0 { format!("; the side in the position paid its margin on the leg, {} KAS", fmt_kas(m.paid as i128)) } else { String::new() }, fmt_kas(st.bond as i128));
        let sg = crate::fees::sign_bound(a, &mut node, b, &keys, crate::fees::Bound::Land(t0 + p.x.t.late_daa))?;
        let on = p.bound_by(KIND_POSITION_WITHDRAW, side, t0, &stater);
        let mut made = vec![Made::Statement(0, st, tk.said(), on, NO_NOTE)];
        if let Some((_, r, seed)) = shown {
            if let Some(at) = sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&g.lib, &r.hash())) {
                made.push(Made::Reserve(at, r, seed));
            }
        }
        let nat = sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&g.lib, &n.hash())).ok_or("the ticket again")?;
        return done(a, "position exit --execute (a ticket's leg out)", &sg, net, &mut node, &g.lib, &made, &[Made2::Script(1, p.named("KpfBiStateBehind")), Made2::Obj(nat, BilateralObj::Offer(n.offer()), None)]).map(|_| ());
    }
    if !n.close_fires(pk, t0, p.x.t.g_bps) && n.part_keep(pk, p.x.t.g_bps).is_some() {
        let mut shown_file = a.get("reserve").map(String::from);
        let legs = p.x.legs.len() >= 2;
        let shows = if legs { p.legs_mark_shows(side, &xs, t0, held) } else { p.mark_shows(side, pk, t0, held) };
        if shown_file.is_none() {
            if let Some(ns) = shows {
                let beside = Path::new(a.need("position")?).parent().map(|d| d.display().to_string()).unwrap_or_else(|| ".".into());
                shown_file = Some(reserve_file(&beside, &p.sid_of(ns), &mut node, net).ok_or("REFUSED: the part asks the reserve behind more than this position holds: the statement shows that reserve (review IR5-3). Give --reserve FILE")?);
            }
        }
        let shown = match shown_file.as_deref() {
            Some(rf) if shows.is_some() => Some(reserve_at(rf, &mut node, net)?),
            _ => None,
        };
        let pos = g.live(p.clone());
        let live_shown = shown.as_ref().map(|(gr, r, _)| gr.live(*r));
        let part = bc::part_run(&g.lib, p.named("KpfBiStateBehind"), |s| {
            let pay = Payer { funds: &fu, change_to: fk, rate: kpf_protocol::tx::MIN_FEE_RATE };
            if legs { eb::ticket_part_legs_behind(&g.lib, &pos, note, s, side, &xs, t0, stater, live_shown.as_ref(), pay) } else { eb::ticket_part_behind(&g.lib, &pos, note, s, side, pk, t0, stater, live_shown.as_ref(), pay) }
        })
        .map_err(|x| format!("REFUSED: {x}"))?;
        let s = bc::script_in(a, &g.lib, part, &mut node, net)?;
        // (Several legs, one side behind: leg k's part, every leg at its own price; build LEGS.)
        let (b, st, tk, m) = if legs {
            eb::ticket_part_legs_behind(&g.lib, &pos, note, &s, side, &xs, t0, stater, live_shown.as_ref(), Payer { funds: &fu, change_to: fk, rate: rate(a)? })
        } else {
            eb::ticket_part_behind(&g.lib, &pos, note, &s, side, pk, t0, stater, live_shown.as_ref(), Payer { funds: &fu, change_to: fk, rate: rate(a)? })
        }
        .map_err(|x| format!("REFUSED: {x}"))?;
        let who = if p.x.key_of(side) == Some(stater) { "your own key: it writes your side's time, and so ends your ticket" } else if p.x.key_of(3 - side) == Some(stater) { "the counterparty's key: it writes its own time; the ticket stands" } else { "a key of neither side: it writes no time; the ticket stands" };
        println!("a part of side {} through its ticket at {} KAS, stated by {} ({who}): the leg cut by {} to the units the level keeps; the ticket's fee {} KAS, paid to you at the apply out of side {}'s {}; its bond {} KAS, back at the apply; the ticket is written again", if side == SIDE_A { "A" } else { "B" }, fmt_kas(pk as i128), kpf_protocol::network::p2pk_address(&stater, net), tk.cut(), fmt_kas(n.fee as i128), if side == SIDE_A { "A" } else { "B" }, if p.behind(side) { "ticket's own coins" } else { "margin" }, fmt_kas(st.bond as i128));
        let sg = crate::fees::sign_bound(a, &mut node, b, &keys, crate::fees::Bound::Land(t0 + p.x.t.late_daa))?;
        let on = p.bound_by(KIND_POSITION_WITHDRAW, side, t0, &stater);
        let mut made = vec![Made::Statement(0, st, tk.said(), on, NO_NOTE)];
        if let Some((_, r, seed)) = shown {
            if let Some(at) = sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&g.lib, &r.hash())) {
                made.push(Made::Reserve(at, r, seed));
            }
        }
        let _ = m;
        let nat = sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&g.lib, &n.hash())).ok_or("the ticket again")?;
        return done(a, "position exit --execute (a ticket's part)", &sg, net, &mut node, &g.lib, &made, &[Made2::Script(1, p.named("KpfBiStateBehind")), Made2::Obj(nat, BilateralObj::Offer(n.offer()), None)]).map(|_| ());
    }
    // (Review IR5-3 of an exit: the note's reserve, not the stater's own, asked beyond the position's own bound and what
    // it holds, is shown, so that the bond counts no more than that reserve holds.)
    let base = p.x.a_margin.min(p.x.b_margin).max(p.x.counter_margin_of(side));
    let shows = p.end_note(KIND_POSITION_CLOSE, side, &xs, t0, held).ok().filter(|n| p.x.key_of(n.side) != Some(stater) && n.asked > base && n.asked > held).map(|n| n.side);
    let mut shown_file = a.get("reserve").map(String::from);
    if shown_file.is_none() {
        if let Some(ns) = shows {
            let beside = Path::new(a.need("position")?).parent().map(|d| d.display().to_string()).unwrap_or_else(|| ".".into());
            shown_file = Some(reserve_file(&beside, &p.sid_of(ns), &mut node, net).ok_or_else(|| format!("REFUSED: the close's note asks side {}'s reserve more than this position holds: the statement shows that reserve (review IR5-3). Give --reserve FILE, that reserve's file as it stands now", if ns == SIDE_A { "A" } else { "B" }))?);
        }
    }
    let shown = match shown_file.as_deref() {
        Some(rf) => Some(reserve_at(rf, &mut node, net)?),
        None => None,
    };
    let pos = g.live(p.clone());
    let live_shown = shown.as_ref().map(|(gr, r, _)| gr.live(*r));
    let rt = rate(a)?;
    let s = bc::part_in(a, &g.lib, p.named("KpfBiStateBehind"), &mut node, net, |s| eb::exit_behind(&g.lib, &pos, note, s, side, &xs, t0, stater, live_shown.as_ref(), Payer { funds: &fu, change_to: fk, rate: rt }))?;
    let (b, st, tk, en) = eb::exit_behind(&g.lib, &pos, note, &s, side, &xs, t0, stater, live_shown.as_ref(), Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|x| format!("REFUSED: {x}"))?;
    let who = if p.x.key_of(side) == Some(stater) { "your own key: it writes your side's time" } else if p.x.key_of(3 - side) == Some(stater) { "the counterparty's key: it writes its own time" } else { "a key of neither side: it writes no time" };
    println!("an exit of side {} at {} KAS through its ticket, stated by {} ({who}); the note asks {} KAS; its bond {} KAS, back at the apply; the ticket's fee {} KAS, out of {}, paid to you when the close is applied, and on no other end; the ticket is written again", if side == SIDE_A { "A" } else { "B" }, fmt_kas(pk as i128), kpf_protocol::network::p2pk_address(&stater, net), fmt_kas(en.note.asked as i128), fmt_kas(st.bond as i128), fmt_kas(note.s.fee as i128), if p.behind(side) { "the ticket's own coins" } else { "the side's own share" });
    let sg = crate::fees::sign_bound(a, &mut node, b, &keys, crate::fees::Bound::Land(t0 + p.x.t.late_daa))?;
    let on = p.bound_by(KIND_POSITION_CLOSE, side, t0, &stater);
    let mut made = vec![Made::Statement(0, st, tk.said(), on, en.note)];
    if let Some((_, r, seed)) = shown {
        let at = sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&g.lib, &r.hash())).ok_or("the reserve again")?;
        made.push(Made::Reserve(at, r, seed));
    }
    // (The ticket again, the id's last output: review IR14-1.)
    let nat = sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&g.lib, &note.s.hash())).ok_or("the ticket again")?;
    done(a, "position exit --execute (a ticket executed)", &sg, net, &mut node, &g.lib, &made, &[Made2::Script(1, p.named("KpfBiStateBehind")), Made2::Obj(nat, BilateralObj::Offer(note.s.offer()), None)]).map(|_| ())
}

/// `position exit --at PRICE` of a side in the position of this form: the side offered (`offer place`).
pub(crate) fn offer_side(a: &Args) -> R<()> {
    offer_place(a)
}

fn offer_place(a: &Args) -> R<()> {
    let net = net_of(a, &["position", "side", "price", "gift", "to", "expiry", "offer-coins", "anchor", "registry", "registry-unchecked", "script", "daa"])?;
    let mut node = connect(a)?;
    let (g, p) = position_at(a.need("position")?, &mut node, net)?;
    let side = side_of(a)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let key = p.x.key_of(side).ok_or("a side is a or b")?;
    if !keys.has(&key) {
        return Err("REFUSED: a side is offered by its own key (--funder, or --key)".into());
    }
    let now = if a.has("daa") || node.is_some() { crate::ocmds::now(a, &mut node)? as i64 } else { 0 };
    let expiry = if a.has("expiry") { int_or(a, "expiry", 0)? } else { now + kpf_protocol::bilateral::OFFER_EXPIRY_DEFAULT };
    let to = if a.has("to") { crate::keys::party(a.need("to")?, net)? } else { NONE };
    if kpf_protocol::exit::is_exit_to(&to) {
        return Err(EXIT_TO_REFUSED.into());
    }
    let gift = if a.has("gift") { price(a, "gift")? } else { 0 };
    let o = p.offered(side, price(a, "price")?, gift, to, expiry).map_err(e)?;
    let value = if a.has("offer-coins") { price(a, "offer-coins")? } else { o.least() };
    let anchor = bc::anchor_bilateral_of(a, &g.lib, &mut node, net)?;
    if anchor.id != Some(g.f.covenant_id) {
        return Err("REFUSED: the anchor is not of the position's registry: the note would stand under another id, and no taking reads it".into());
    }
    let s = bc::script_in(a, &g.lib, "KpfOfferPlaceOne", &mut node, net)?;
    let b = tb::bilateral_offer_place(&g.lib, &anchor, &s, &o, value as u64, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    stayer_told(&p, side);
    println!("offered: side {} of the position for {} KAS, to {}; the taker keeps {} KAS of the note's {} KAS; expiry DAA {expiry}", if side == SIDE_A { "A" } else { "B" }, fmt_kas(o.price as i128), if o.anyone() { "anyone".to_string() } else { to_hex(&o.to)[..16].to_string() }, fmt_kas(gift as i128), fmt_kas(value as i128));
    println!("at the taking you are paid the price, the margin added to your side after this offer, and the note's coins less the gift{}", if p.behind(side) { ": into your reserve, by its note that takes the legs out at their entries (RE-5)" } else { ": at your key" });
    let sg = b.sign(&keys).map_err(e)?;
    let made = [Made2::Obj(0, BilateralObj::Offer(o), None), Made2::Script(1, "KpfOfferPlaceBilateral"), Made2::Obj(2, BilateralObj::Anchor, None)];
    done(a, "offer place (KpfOfferPlaceBilateral)", &sg, net, &mut node, &g.lib, &[], &made).map(|_| ())
}

/// `offer take --offer O --position P [--delta KAS]` of a position of this form (`KpfOfferTakeBehind`, or
/// `KpfOfferTakeBilateral` of a leaver in the position): the funder, a
/// newcomer in the position, signs alone.
fn offer_take(a: &Args) -> R<()> {
    let net = net_of(a, &["offer", "position", "reserve", "take", "delta", "daa", "script", "mark", "leaver-reserve", "partial", "price", "feed-log", "committee", "dir", "judge-stake", "facing", "force", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    let mut node = connect(a)?;
    let l = bc::load(a.need("offer")?, &mut node, net)?;
    let BilateralObj::Offer(o) = l.obj else { return Err("--offer is not the file of the note of an offered side".into()) };
    let (g, p) = position_at(a.need("position")?, &mut node, net)?;
    if l.lib != g.lib || l.f.covenant_id != g.f.covenant_id {
        return Err("REFUSED: the note does not stand under the position's id in its library: no taking reads it".into());
    }
    if !p.offer_of(&o) {
        return Err("REFUSED: the note is not of this position: its hash leaves out the two margins, the position cooldown and the other side's time, and nothing else (the position changed since it was offered)".into());
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    newcomer_refused(a)?;
    stayer_told(&p, o.side);
    let now = if a.has("daa") || node.is_some() { crate::ocmds::now(a, &mut node)? as i64 } else { 0 };
    if p.x.has_fee() && now == 0 {
        return Err("REFUSED: the position carries a holding fee, and what it owes is counted at the present: give --daa N or --node URL. Nothing is sent".into());
    }
    fees_told(&p, o.side, now);
    for l in limits_told() {
        println!("{l}");
    }
    if let Some(w) = crate::entrance::epoch_told(p.x.t.late_daa, p.x.dispute_period, None) {
        println!("{w}");
    }
    for l in crate::entrance::watch_told(p.x.bond_bps, p.x.t.g_bps, p.x.t.late_daa, p.x.dispute_period, false) {
        println!("{l}");
    }
    let delta = if a.has("delta") { price(a, "delta")? } else { 0 };
    if a.has("partial") {
        if !p.backing_changes(o.side, false) {
            return Err("REFUSED: --partial is of a taking the side that stays signs too (its leaver behind a reserve): this one you sign alone".into());
        }
    }
    if p.backing_changes(o.side, false) {
        if !keys.has(&p.x.key_of(3 - o.side).ok_or("a side is a or b")?) && !a.has("partial") {
            return Err(plain_form(o.side, "taking of an offered side"));
        }
        stayer_signs(a, &p, o.side, p.margin_of(o.side) + delta)?;
    }
    let by = p.offer_take_by(o.side);
    let s = bc::script_in(a, &g.lib, by, &mut node, net)?;
    let note = OLive { s: o, value: l.f.amount, id: Some(l.f.covenant_id), op: l.f.op, daa: l.f.daa.unwrap_or(0) };
    let lr = leaver_reserve_of(a, &p, o.side, &mut node, net)?;
    let rt = rate(a)?;
    let build = |f: kpf_protocol::thin_build::Swap| {
        let funds = kpf_protocol::thin_build::swap_funds(&fu, f);
        let lr_live = lr.as_ref().map(|(gl, r, _)| gl.live(Reserve { owner: f(r.owner), ..*r }));
        let pf = keyed(&p, f);
        let of = kpf_protocol::bilateral::BilateralOffer { h: pf.offer_hash(o.side).map_err(e)?, key: f(o.key), to: if o.anyone() { o.to } else { f(o.to) }, ..o };
        eb::offer_take_behind(&g.lib, &g.live(pf), &OLive { s: of, ..note.clone() }, &s, f(fk), lr_live.as_ref(), delta, Payer { funds: &funds, change_to: f(fk), rate: rt }).map_err(|x| format!("REFUSED: {x}"))
    };
    let (b, h) = build(&|k| k)?;
    let bought = crate::side_cmds::Bought { side: o.side, after: h.position.margin_of(o.side), word: "price" };
    crate::side_cmds::side_bought(a, &Seen::Bil(BilateralObj::Either(EitherObj::Position(p.clone()))), (&g.lib, &g.f), &bought, &mut node, net)?;
    let pay = p.offer_pay(&o, l.f.amount as i64).unwrap_or(0);
    println!("taken: side {} is yours, in the position with {} KAS; the leaver is paid {} KAS {}", if o.side == SIDE_A { "A" } else { "B" }, fmt_kas(h.position.margin_of(o.side) as i128), fmt_kas(pay as i128), if h.note.is_some() { "into its reserve, by its note (apply it with `reserve apply-note`)" } else { "at its key" });
    let mut states = sold_states(&p, &h, lr.as_ref());
    states.push(Seen::Bil(BilateralObj::Offer(o)));
    if crate::partial::written(a, "offer take", &|f| build(f).map(|t| t.0), &keys, net, &g.lib, &states, &format!("--least-margin {}", fmt_kas(h.position.margin_of(o.side) as i128)))? {
        return Ok(());
    }
    let sg = b.sign(&keys).map_err(e)?;
    let at = |x: &[u8; 32]| sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&g.lib, x));
    let mut made = vec![Made::Position(0, h.position.clone())];
    if let Some((n, _)) = h.note {
        made.push(Made::Note(at(&n.hash()).ok_or("the leaver's note")?, n, p.x.legs.clone(), p.x.fees.clone()));
    }
    let scripts = vec![Made2::Script(1, by)];
    if let Some((_, r, seed)) = lr.as_ref() {
        made.push(Made::Reserve(at(&r.hash()).ok_or("the leaver's reserve")?, *r, *seed));
    }
    done(a, "offer take (KpfOfferTakeBehind)", &sg, net, &mut node, &g.lib, &made, &scripts).map(|_| ())
}

// ---------------------------------------------------------------- a reserve that cannot pay in full

/// `reserve apply-note --note CLAIM --reserve R` of a claim of a called reserve: anyone pays a claim of a called reserve its share, once no row of the
/// reserve has a unit (`KpfResCallPayBilateral`).
fn call_pay(a: &Args) -> R<()> {
    let net = net_of(a, &["note", "reserve", "script", "end", "counter"])?;
    let mut node = connect(a)?;
    let (g, r, seed) = reserve_at(a.need("reserve")?, &mut node, net)?;
    let (gn, n, _, _) = note_at(a.need("note")?, &mut node, net)?;
    let s = bc::script_in(a, &g.lib, "KpfResCallPayBilateral", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let pay = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    // (--end: the claim's key takes its part now, however small, with the claim's own coins, and writes off the rest.)
    if a.has("end") {
        if !keys.has(&n.key) {
            return Err("REFUSED: a claim is ended by its key's signature (--funder, or --key)".into());
        }
        let (b, sp) = eb::call_end_claim_behind(&g.lib, &g.live(r), &gn.live(n), &s, pay).map_err(|x| format!("REFUSED: {x}"))?;
        println!("the claim is ended by its key: paid {} KAS now and its own {} KAS; {} KAS of it written off (what the reserve owes is that much less)", fmt_kas(sp.paid as i128), fmt_kas(gn.f.amount as i128), fmt_kas((n.asked - n.side - sp.paid) as i128));
        let sg = b.sign(&keys).map_err(e)?;
        return done(a, "reserve apply-note --end (KpfResCallPayBilateral)", &sg, net, &mut node, &g.lib, &[Made::Reserve(0, sp.reserve, seed)], &[Made2::Script(1, "KpfResCallPayBilateral")]).map(|_| ());
    }
    // (A claim to a reserve whose part is below a note's least is swept once the reserve and it are thirty days old,
    // whatever is owed to that reserve: review IR1-5. Their age, asked of the node only where it can matter, is its
    // present less the later landing.)
    let age = match (node.as_mut(), g.f.daa, gn.f.daa) {
        (Some(nd), Some(d1), Some(d2)) if n.payee != NONE && owed_to(&r) > 0 && share_paid(&r, &n, gn.f.amount as i64).is_err() => nd.dag().map(|(now, _)| now.saturating_sub(d1.max(d2)) as i64).unwrap_or(0),
        _ => 0,
    };
    // (Review IR4-1: by age only where the payee alone owes the reserve; its claim to this reserve is shown with
    // --counter FILE, at place 2, and written again as it is.)
    let counter = match a.get("counter") {
        Some(p) => Some(note_at(p, &mut node, net)?),
        None => None,
    };
    let age = match (counter.as_ref().and_then(|c| c.0.f.daa), node.as_mut()) {
        (Some(d3), Some(nd)) if age > 0 => nd.dag().map(|(now, _)| now.saturating_sub(d3.max(g.f.daa.unwrap_or(0)).max(gn.f.daa.unwrap_or(0))) as i64).unwrap_or(age),
        _ => age,
    };
    let d_live = counter.as_ref().map(|(gd, d, _, _)| gd.live(*d));
    let (b, sp) = eb::call_pay_behind_at(&g.lib, &g.live(r), &gn.live(n), &s, age, d_live.as_ref(), pay).map_err(|x| format!("REFUSED: {x}{}", if a.has("counter") || n.payee == NONE { "" } else { " (a claim to a reserve is swept by age only where that payee alone owes the reserve: --counter FILE, its claim to the reserve)" }))?;
    println!("the claim is paid {} KAS, its share{}; {}{}", fmt_kas(sp.paid as i128), if n.payee == NONE { " at its key" } else { ", into the payee's reserve by a note of coins" }, if sp.again.is_some() { "it stands with what it was paid, and is paid more as more comes into the reserve" } else if n.side + sp.paid == n.asked { "it is whole" } else if sp.age > 0 { "its part was below a note's least and the reserve and the claim are thirty days old: swept, the rest written off" } else { "its part was below a note's least and nothing is owed to the reserve: swept, the rest written off" }, if sp.reserve.called == 0 { "; the last claim: the call ended" } else { "" });
    let sg = b.sign(&keys).map_err(e)?;
    let at = |h: &[u8; 32]| sg.tx.outputs.iter().position(|o| o.script_public_key == kpf_protocol::thin_build::hash_spk(&g.lib, h));
    let mut made = vec![Made::Reserve(0, sp.reserve, seed)];
    if let Some((cn, _)) = sp.coins {
        made.push(Made::Note(at(&cn.hash()).ok_or("the note of coins")?, cn, vec![], vec![]));
    }
    if let Some(again) = sp.again {
        made.push(Made::Note(at(&again.hash()).ok_or("the claim again")?, again, vec![], vec![]));
    }
    done(a, "reserve apply-note (KpfResCallPayBilateral)", &sg, net, &mut node, &g.lib, &made, &[Made2::Script(1, "KpfResCallPayBilateral")]).map(|_| ())
}

/// `reserve back --reserve R`: anyone counts every claim of a called reserve whole where it holds its floors and what they
/// are still owed (`KpfResWithdrawBilateral.back`): not called again where no share was paid, else the call ends with the
/// last claim paid. In two steps (review A24F-2): the first writes when it was called, the second is `CALL_WAIT_DAA` later.
fn back(a: &Args) -> R<()> {
    let net = net_of(a, &["reserve", "script", "daa"])?;
    let mut node = connect(a)?;
    let (g, r, seed) = reserve_at(a.need("reserve")?, &mut node, net)?;
    if (a.has("daa") || node.is_some()) && r.called > CALLED {
        let now = crate::ocmds::now(a, &mut node)? as i64;
        if now <= back_from(&r) {
            return Err(format!("REFUSED: a call stands {} DAA before its claims count whole, so that whoever closes beside the first claim is counted with it: from DAA {}, and it is DAA {now}", CALL_WAIT_DAA, back_from(&r)));
        }
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let s = bc::script_in(a, &g.lib, "KpfResWithdrawUncall", &mut node, net)?;
    let (b, next) = eb::back_behind(&g.lib, &g.live(r), &s, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|x| format!("REFUSED: {x}"))?;
    if r.called == CALLED {
        println!("reserve {}: when it was called is written (DAA {}); from DAA {} `reserve back` again counts its claims whole. Until then whoever faces it closes beside the first claim, and no claim is paid whole before theirs", &to_hex(&r.sid)[..16], next.called, back_from(&next));
    } else {
        println!("reserve {} is brought back: {}; its claims (still owed {} KAS) are paid whole, in any order, by `reserve apply-note`", &to_hex(&r.sid)[..16], if next.called == 0 { "not called" } else { "a share was paid, so it stays called until the last of them is paid" }, fmt_kas((r.owed - r.claims.paid1 - r.claims.paid2) as i128));
    }
    let sg = b.sign(&keys).map_err(e)?;
    done(a, "reserve back (KpfResWithdrawBilateral)", &sg, net, &mut node, &g.lib, &[Made::Reserve(0, next, seed)], &[Made2::Script(1, "KpfResWithdrawBilateral")]).map(|_| ())
}

/// `reserve withdraw --forgo` and `reserve forgo` of this form: the owner's write-off is gone (review IR1-1,
/// docs/DESIGN-IR-CORRECTIONS.md): what claims owe a reserve no longer holds its withdrawal, and no signature moves it.
const FORGO_GONE: &str = "REFUSED: what claims owe a reserve of this form no longer holds its withdrawal; nothing is written off (`reserve withdraw` takes the free coins as they are)";
