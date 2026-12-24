//! The command line of token collateral on the live forms, steps T1 and T2 (docs/DESIGN-TOKEN-LIVE.md, 3, 4, "As built,
//! T1" and "As built, T2"): tokens of one side enter its margin (`position deposit-token`, both sides sign; on the 249
//! form the side in the position, the other behind its reserve), a token position is added to (`position deposit`),
//! closed or liquidated (`position close`, `position liquidate` with `--token-feed`, the token's log read at the
//! statement's time (T0), or `--token-price` by hand; on the 249 form `--reserve FILE` for anyone's close of the side
//! behind its called reserve, or for a side's own end whose note asks that reserve more than the position holds), its
//! end disputed, answered, applied or voided where it landed late (`statement dispute`, `statement answer`, `statement
//! apply`, `statement void`), and its vault note paid (`vault pay`). As every command of the live forms: offline unless
//! `--node`, nothing sent without `--submit`, every transaction verified in the script engine first, on testnet-10 alone.
//!
//! The file of a token object is an object's file with its state under `token` (`TokenObj::encode`), its kind and its
//! library; a token holding's file is a token UTXO's (`kob` writes such files). Every other command given a token
//! position's file refuses it, said: a token position is not merged, netted, offered, exited or closed by both. On
//! the form of both margins it is withdrawn from (`position withdraw`, step T3.1: a mark, a part, its token leg leaving);
//! on both forms a side is handed over with its tokens (`position hand-over`, step T3.3).
//! An end of the 249 form writes, beside the vault note, the note of the side behind as a file of
//! that form (`reserve apply-note` applies it to its reserve).
//!
//! The tokens a run takes: `token create` makes a token of KOB's reference KCC-20 program, its whole supply one holding
//! of one key, and `token send` splits a holding between two keys; each writes its holdings' files, which `position
//! deposit-token --tokens`, `vault pay --tokens` and `token send --tokens` read. A holding's state is under the hash of
//! its script, not on the chain, until it is spent: a holding's file is not rebuilt from the node by its outpoint alone
//! (the transaction that made it would be read, and a node finds none by its id; `node status --object FILE --update`
//! fills in a written file's DAA).

use kpf_protocol::cross::SIDE_A;
use kpf_protocol::error::{from_hex, hex32, to_hex};
use kpf_protocol::kob::TokenState;
use kpf_protocol::network::{p2pk_address, Network};
use kpf_protocol::oracle_build::{OLive, OSigned};
use kpf_protocol::thin::{PosWithdraw, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE, KIND_POSITION_WITHDRAW};
use kpf_protocol::thin_artifacts as pinned;
use kpf_protocol::thin_build::{hash_spk, LibScript, Payer};
use kpf_protocol::token::{TokenObj, TokenPosition, VAULT_VALUE};
use kpf_protocol::token_build as tkb;
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::bilateral::{Bilateral, BilateralObj};
use kpf_protocol::either::EitherObj;
use serde_json::Value;

use crate::args::{fmt_kas, fmt_units, Args};
use crate::bilateral_cmds::{load, live, script_in};
use crate::cmds::{connect, e, int_or, price, with_node_facts, R};
use crate::fees::{sign_bound, Bound};
use crate::files::{read_json, ObjFile};
use crate::ocmds::{finish_signed, funding, only, out_dir, rate};
use crate::tcmds::{file_of, side_of, N};

pub const HELP: &str = "
Token collateral on a position of both margins (docs/DESIGN-TOKEN-LIVE.md, step T1) and on a position of one side behind
its reserve (the 249 form, step T2):
  position deposit-token --position FILE --tokens FILE --amount N --cap KAS --haircut BP --depth KAS [--side a|b]
                   [--scale N] [--script FILE] [--partial FILE | --ask-counterparty]
                   N of one side's tokens (--tokens: a holding of KOB's reference KCC-20 program, the side's own; any
                   other program is refused) enter its margin (--side, a by default) as a token leg, the last leg, and a
                   vault is born that owns them. Both sides sign, for the token, the amount, the cap, the haircut and the
                   committee (the first leg's): --key twice; or two people: the token's side writes it signed
                   (--partial FILE to pass on, its own key by --key too; --ask-counterparty carried on chain to the other side's loop, which
                   takes two coins), and the other side signs last, held to its own terms (`key sign --token ID --cap
                   KAS --haircut BP --depth KAS`, or its loop's job deposit-token). The leg counts its worth at min(the stated
                   price, --cap) less --haircut basis points (at least the liquidation rate and twice the tolerance) in its
                   side's standing alone: no coin leaves against it. Refused where its worth at the cap is above --depth
                   (what the token's market sells for, a tenth of its book at the most: docs/DESIGN-TOKEN-LIVE.md S2).
                   The position holds 1 KAS more for its vault note. On the 249 form the token is the margin of the side
                   in the position (--side, where given, is that side); the side behind signs by its reserve owner's
                   key, its reserve neither spent nor changed (a reserve holds no token); tokens owed to the side behind
                   go to its owner's key, not into its reserve. A position of both sides behind takes none
  vault pay        --vault FILE --note FILE --tokens FILE [--script FILE]
                   anyone pays a vault note (`statement apply` of a token position's end writes it): its units owed to
                   the other side's key, the rest back to the token side's key; the vault ends. Or the note of a part, which
                   a step writes: its units to its key, the vault going on with the rest; a vault pays its notes in the
                   order they were written
  token create     --amount N [--to KEY]   a new token of KOB's reference KCC-20 program (3 token inputs and 3
                   outputs; no power to freeze, seize or blacklist: the program `position deposit-token` takes), its
                   whole supply of N units one holding owned by --to (an address, a key or a key file; the funder's key
                   by default), born of the funder's first coin: nobody can make more. Its file is what
                   `position deposit-token --tokens` and `token send --tokens` read. (KOB's
                   `kob token create --program 3x3` makes the same program, with a declaration of its name first;
                   this one declares none.)
  token send       --tokens FILE --amount N --to KEY   N units of a holding owned by a key go to --to, the rest back to
                   its owner, each a holding with its file (output 0 the units sent, output 1 the rest). The owner
                   signs: the funder, or --key FILE
  (A token position's file is read by `position close` and `position liquidate`, the token's price beside the market's
   (--t0 and --price, --feed-log FILE, or --next-grid LOG): --token-feed FILE, the token's log (`tools/feed/kob_token.py
   --tick 100`: what a set depth of KAS fetches sold into its KOB book's bids, averaged over ten minutes), its reading of
   that very grid time held to the cap and refused where it has none (with --next-grid waited for beside the
   market's), or --token-price KAS by hand; by `position deposit` (coins added: the token side's cheaper way to close); and its
   end's file by `statement dispute --point N`, `statement answer` (--price-note FILE for a price), `statement apply`
   and `statement void` (one that landed beyond its max delay: the token position again). Its end pays the token side's
   coins first, then what it owes beyond them in its tokens at the same price and haircut, to the other side's key; a
   token price of 0 in a close by either side's key is right with no citation. A
   token position of both margins is liquidated in steps (`position liquidate`: the least cut of a leg that leaves the
   side at its floor, what its coins do not pay paid in its tokens; the whole where no step can be stated), one of the
   249 form whole, at one --price (no --prices); neither is merged, netted,
   closed by both or taken out of the middle (`position out`). On the form of both margins a side is offered (`offer
   place`) and taken (`offer take`, the buyer shown the tokens, their cap and haircut, the vault looked up at the node)
   as an option position's is (on the 249 form the side in the position alone, the reserve it faces read: --reserve FILE
   or beside the position's file), and has its ticket (`position exit --stop KAS | --take KAS | --after DAA | --anyone`,
   `--execute --ticket T.json --price KAS --token-price KAS --t0 DAA`, `--cancel`): it closes the whole, so a position of
   one futures leg alone takes one; one placed before the tokens entered still holds. `position hand-over
   --side a|b --to KEY [--price KAS] [--partial FILE]` (step T3.3; the leaver's key and the newcomer's): the side goes with its tokens;
   on the 249 form the side in the position alone (the token's), to a newcomer in the position. On the form of
   both margins `position withdraw --side a|b [--amount KAS | --leave KAS] [--cut UNITS [--leg K]] [--token-out]` with
   the prices of a close (step T3.1): the side's own withdrawal, every leg entered again at its price (a mark), its
   floor in coins, no token counted; a part (--cut) of a futures leg; --token-out, the token side's alone: its token leg
   leaves, the side keeping its whole floor in coins, every unit paid back to its key by a vault note (`vault pay`); a
   side standing on its tokens is not withdrawn against (the other side liquidates it instead), and its own part cuts
   a leg with nothing out. `statement answer` and `statement apply` take its file. On the 249 form the side in the
   position closes at any time (the liquidation fee below its line, its
   token counted), the side behind closes at any time for nothing and is never liquidated; the side in the position's
   coins go into the note of the side behind (`statement apply` writes its file; `reserve apply-note` applies it to its
   reserve), and a gain it won is asked of that reserve. `position close --reserve FILE`: anyone's close of the side
   behind a called reserve (the reserve shown, the funder the stater), or a side's own end whose note asks that reserve
   more than the position holds (shown so that its bond counts no more than the reserve holds; looked for beside the
   position's file where not given).)
";

/// The commands this module answers where the file they are given is a token object's, and their refusals. The sort's
/// out (`position out`, docs/DESIGN-SORT-LIVE.md, "As built, S1") is among them: `KpfBiOut` opens a position of one
/// futures leg and no mark of the fixed part, so it never takes a token position, at P or at Q.
const ON_POSITION: [&str; 12] = ["position close", "position liquidate", "position deposit", "position withdraw", "position mark", "position hand-over", "position merge", "position exit", "leg net", "offer place", "offer take", "position out"];
/// The flags of a position's file each of them reads: `--position`, and the merge's second `--with`, the out's
/// `--long` and `--short`.
const POSITION_FLAGS: [&str; 4] = ["position", "with", "long", "short"];
const ON_STATEMENT: [&str; 7] = ["statement apply", "statement dispute", "statement answer", "statement lapse", "statement void", "statement dismiss", "statement kill"];

pub(crate) fn is_token_file(a: &Args, flag: &str) -> bool {
    a.get(flag).and_then(|p| read_json(p).ok()).is_some_and(|v| v.get("token").is_some())
}

/// The token family's answer to `cmd` where it is one of its own or is given a token object's file: `None` where it is
/// not (the help's flag check never routes here: a file is read).
pub fn route(cmd: &str, a: &Args) -> Option<R<()>> {
    match cmd {
        "position deposit-token" => return Some(deposit_token_cmd(a)),
        "vault pay" => return Some(vault_pay_cmd(a)),
        "token create" => return Some(create_cmd(a)),
        "token send" => return Some(send_cmd(a)),
        _ => {}
    }
    if crate::args::FLAG_CHECK.with(|c| c.get()) {
        return None;
    }
    if ON_POSITION.contains(&cmd) && POSITION_FLAGS.iter().any(|f| is_token_file(a, f)) {
        return Some(match cmd {
            _ if !is_token_file(a, "position") || cmd == "position out" => Err(format!("REFUSED: `{cmd}` with a token position is not built (docs/DESIGN-TOKEN-LIVE.md, step T1: a token position is not merged, netted or taken out of the middle by the sort's out; its scripts refuse a marked fixed part)")),
            "position close" | "position liquidate" if a.has("prices") => Err("REFUSED: --prices (a price a market) of a token position is not built in T1: its futures legs are of one market, stated at one --price beside --token-price (docs/DESIGN-TOKEN-LIVE.md, \"As built, T1\")".into()),
            "position close" if a.has("both") => Err("REFUSED: a close by both of a token position ends it with no vault note: its vault's tokens would stay owned by the vault for good (docs/DESIGN-TOKEN-LIVE.md 2.5). Close it by a statement (`position close --token-price`)".into()),
            "position close" => state_cmd(a, KIND_POSITION_CLOSE),
            "position liquidate" => state_cmd(a, KIND_POSITION_LIQUIDATE),
            "position deposit" => add_cmd(a),
            "position withdraw" => withdraw_cmd(a),
            "position hand-over" => hand_over_cmd(a),
            // (docs/GOAL-COVERAGE.md, H1: `side_cmds.rs`, `token_exit.rs`.)
            "offer place" => crate::side_cmds::token_offer_place_cmd(a),
            "offer take" => crate::side_cmds::token_offer_take_cmd(a),
            "position exit" => crate::token_exit::exit_cmd(a),
            "position mark" => Err("REFUSED: on the form of both margins in the position a mark is `position withdraw` (every leg entered again at its price, the gain moved to the winner's margin, at least 0.1 KAS out); on the 249 form a token position is not marked (docs/DESIGN-TOKEN-LIVE.md, \"T3 design\", T3.1)".into()),
            _ => Err(format!("REFUSED: `{cmd}` of a token position is not built (docs/DESIGN-TOKEN-LIVE.md, \"T3 design\": its merges and nets are not built)")),
        });
    }
    if ON_STATEMENT.contains(&cmd) && is_token_file(a, "statement") {
        return Some(match cmd {
            "statement apply" => apply_cmd(a),
            "statement dispute" => dispute_cmd(a),
            "statement answer" => answer_cmd(a),
            "statement void" => void_cmd(a),
            _ => Err(format!("REFUSED: `{cmd}` of a token statement is not built at the command line (the builders are `bilateral_build`'s, as for any statement; the loop sends it)")),
        });
    }
    None
}

fn opts(a: &Args, extra: &[&str]) -> R<Network> {
    only(a, extra)?;
    let said = a.get("network").unwrap_or("testnet-10");
    match Network::parse(said) {
        Ok(Network::Testnet10) => Ok(Network::Testnet10),
        Err(x) if a.has("submit") || a.has("node") => Err(format!("REFUSED: token positions are sent to testnet-10 alone, never to `{said}`: {x}")),
        Err(x) => Err(x.to_string()),
    }
}

/// A token object of the file at `path`, its library and its file.
pub(crate) struct TLoaded {
    pub(crate) f: ObjFile,
    pub(crate) lib: [u8; 32],
    pub(crate) obj: TokenObj,
    pub(crate) v: Value,
}

pub(crate) fn tload(path: &str, node: &mut N, net: Network) -> R<TLoaded> {
    let v = read_json(path)?;
    let f = with_node_facts(ObjFile::from_json(&v).map_err(|x| format!("{path}: {x}"))?, node, net)?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).ok_or_else(|| format!("{path}: no `{k}`: not the file of a token object"));
    let obj = TokenObj::decode(&from_hex(text("token")?).map_err(e)?).map_err(|x| format!("{path}: {x}"))?;
    let lib = hex32(text("library")?).map_err(e)?;
    if pinned::kit().read(&f.redeem) != Some((lib, obj.hash())) {
        return Err(format!("{path}: the state in the file is not the one its script carries"));
    }
    Ok(TLoaded { f, lib, obj, v })
}

pub(crate) fn tlive<T>(l: &TLoaded, s: T) -> OLive<T> {
    OLive { s, value: l.f.amount, id: (l.f.covenant_id != Default::default()).then_some(l.f.covenant_id), op: l.f.op, daa: l.f.daa.unwrap_or(0) }
}

/// The tokens of the file `--flag` (a token UTXO's file, of the reference program alone), with what the node lists.
fn tokens_of(a: &Args, flag: &str, node: &mut N, net: Network) -> R<OLive<TokenState>> {
    let path = a.need(flag)?;
    let f = with_node_facts(ObjFile::from_json(&read_json(path)?).map_err(|x| format!("{path}: {x}"))?, node, net)?;
    let s = TokenState::decode_redeem(&f.redeem).map_err(|x| format!("{path}: REFUSED: not a holding of KOB's reference KCC-20 program, which has no power to freeze, seize or blacklist (docs/DESIGN-TOKEN-LIVE.md S5): {x}"))?;
    Ok(OLive { s, value: f.amount, id: (f.covenant_id != Default::default()).then_some(f.covenant_id), op: f.op, daa: f.daa.unwrap_or(0) })
}

/// What a transaction made that a later command takes as a file.
pub(crate) enum Made {
    Obj(usize, TokenObj),
    Script(usize, &'static str),
    Tokens(usize, TokenState),
    /// An object of the 249 form beside a token object (an end's note of the side behind, a reserve shown written
    /// again), written as `bilateral_cmds::write_bilateral` writes it.
    Bil(usize, BilateralObj),
}

/// Verifies, prints and (with `--submit`) sends the signed transaction, then writes the files of what it made: under
/// `dry-run/` unless the node took it. Nothing is written of a transaction the engine refuses.
pub(crate) fn sent(a: &Args, title: &str, sg: &OSigned, net: Network, node: &mut N, lib: &[u8; 32], made: &[Made]) -> R<Vec<String>> {
    if !kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok() {
        return finish_signed(a, title, sg, net, node, false).map(|_| vec![]);
    }
    let submit = a.has("submit");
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

/// The files of what `tx` made, in `dir` (the loop writes those of its own sends into its folder): their paths, in the
/// order of `made`. A token object's file says the copies of the library's scripts the transaction spent (`by`), as a
/// bilateral object's does.
pub(crate) fn write_made(tx: &kaspa_consensus_core::tx::Transaction, made: &[Made], lib: &[u8; 32], net: Network, dir: &std::path::Path) -> R<Vec<String>> {
    crate::files::write_named(dir, made_files(tx, made, lib, net)?)
}

/// The files `write_made` writes, each its name and its contents (decision 120: kept in a send's record before it is
/// sent).
pub(crate) fn made_files(tx: &kaspa_consensus_core::tx::Transaction, made: &[Made], lib: &[u8; 32], net: Network) -> R<Vec<(String, Value)>> {
    let tag: String = tx.id().to_string().chars().take(8).collect();
    let mut files = vec![];
    for m in made {
        let (i, name, v) = match m {
            Made::Obj(i, o) => {
                let mut v = file_of(tx.id(), None, tx, *i, pinned::kit().object(lib, &o.hash()), net);
                v["kind"] = Value::from(o.kind());
                v["token"] = Value::from(to_hex(&o.encode()));
                v["library"] = Value::from(to_hex(lib));
                v["state"] = Value::from(format!("{o:?}"));
                v["by"] = Value::from(crate::bilateral_cmds::copies_spent(tx));
                (*i, o.kind().replace(' ', "-"), v)
            }
            Made::Script(i, n) => {
                let n = &kpf_protocol::split::written(tx, *i, n);
                let mut v = file_of(tx.id(), None, tx, *i, tb::code_of(n).map_err(e)?.to_vec(), net);
                v["kind"] = Value::from("library script");
                v["script"] = Value::from(*n);
                v["library"] = Value::from(to_hex(lib));
                (*i, format!("script-{n}"), v)
            }
            Made::Tokens(i, t) => (*i, "tokens".to_string(), file_of(tx.id(), None, tx, *i, t.redeem(), net)),
            Made::Bil(i, o) => {
                files.extend(crate::bilateral_cmds::bilateral_files(tx, &[crate::bilateral_cmds::Made2::Obj(*i, o.clone(), None)], lib, net)?);
                continue;
            }
        };
        files.push((format!("{tag}-out{i}-{name}.json"), v));
    }
    Ok(files)
}

fn word(side: i64) -> &'static str {
    if side == SIDE_A {
        "A"
    } else {
        "B"
    }
}

/// `position deposit-token`: the tokens of `--tokens` enter the position `--position` as `--side`'s margin: a position of
/// both margins in it (T1), or of one side behind its reserve, the token's side the side in the position (T2).
pub fn deposit_token_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["position", "tokens", "amount", "cap", "haircut", "depth", "side", "scale", "script", "partial", "ask-counterparty"])?;
    let mut node = connect(a)?;
    let path = a.need("position")?;
    if is_token_file(a, "position") {
        return Err("REFUSED: the position holds a token leg already: one token leg a position in T1 and T2 (docs/DESIGN-TOKEN-LIVE.md 3.2: a second needs a fifth entry of the end's outputs)".into());
    }
    let l = load(path, &mut node, net)?;
    let (x, behind) = match l.obj.clone() {
        BilateralObj::Position(x) => (x, None),
        BilateralObj::Either(EitherObj::Position(e)) => (e.x.clone(), Some(e)),
        o => return Err(format!("--position is an {}, not a position (of both margins in it, or of one side behind its reserve)", o.kind())),
    };
    let side = match &behind {
        None => side_of(a.get("side").unwrap_or("a"))?,
        Some(e) => {
            if e.nb() != 1 {
                return Err("REFUSED: a position of both sides behind takes no token leg: a reserve holds no token (docs/DESIGN-TOKEN-LIVE.md 2.1, 4.3)".into());
            }
            let s = if e.behind(SIDE_A) { 3 - SIDE_A } else { SIDE_A };
            if a.get("side").map(side_of).transpose()?.is_some_and(|g| g != s) {
                return Err(format!("REFUSED: on the 249 form the token is the margin of the side in the position, side {}: the side behind keeps its margin in its reserve, which holds no token (docs/DESIGN-TOKEN-LIVE.md 2.1)", word(s)));
            }
            s
        }
    };
    let amount = int_or(a, "amount", 0)?;
    let (cap, h, depth, scale) = (price(a, "cap")?, int_or(a, "haircut", 0)?, price(a, "depth")?, int_or(a, "scale", 1)?);
    let tokens = tokens_of(a, "tokens", &mut node, net)?;
    let tl = kpf_protocol::token::token_leg(&kpf_protocol::backed::TokenOf::reference(tokens.id.map(|h| h.as_bytes()).unwrap_or_default(), tokens.s.ext.as_bytes()), x.legs[0].committee, side, amount, scale, cap, h, [0; 32]);
    if let Some(why) = tl.refusal(&x.t) {
        return Err(format!("REFUSED: {why}"));
    }
    let wc = kpf_protocol::bilateral::worth(amount, cap, scale);
    if wc > depth {
        return Err(format!("REFUSED: the leg is worth {} KAS at its cap, above the depth its market sells ({} KAS, --depth): a dump or a pump of a book that thin is worth its cost (docs/DESIGN-TOKEN-LIVE.md S1, S2)", fmt_kas(wc as i128), fmt_kas(depth as i128)));
    }
    let name = if behind.is_some() { "KpfBiDepositTokenBehind" } else { "KpfBiDepositToken" };
    let script = script_in(a, &l.lib, name, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    // (Two people, docs/GOAL-COVERAGE.md, H2: the token's side writes the file and signs first, the other side last, held
    // to its own terms: `key sign`, or its loop's job deposit-token.)
    let ask = a.has("ask-counterparty");
    let apart = a.has("partial") || ask;
    let (own, other) = (x.key_of(side).ok_or("a side is a or b")?, x.key_of(3 - side).ok_or("a side is a or b")?);
    for k in [own, other] {
        if !keys.has(&k) && (k == own || !apart) {
            return Err(format!("REFUSED: both sides sign a token deposit (the token, the amount, the cap, the haircut, the committee): the key of {} is not given (--key FILE){}", p2pk_address(&k, net), if k == own { ": the token's side signs first" } else { "; or --partial FILE (or --ask-counterparty) for the other side to sign last" }));
        }
    }
    if ask && a.has("partial") {
        return Err("--partial writes a file for you to pass on, --ask-counterparty carries it on chain: one of them".into());
    }
    // (Carried on chain, the partial spends one coin and its carrier another: the partial's signature covers its coin.)
    let (fu, carriers) = if ask {
        let mut v = fu;
        v.sort_by_key(|c| std::cmp::Reverse(c.amount));
        if v.len() < 2 || v[0].amount < 500_000_000 {
            return Err("REFUSED: --ask-counterparty takes two coins of the funder, one of 5 KAS or more for the deposit and one for the transaction that carries it: send yourself one (`key send`)".into());
        }
        let rest = v.split_off(1);
        (v, rest)
    } else {
        (fu, vec![])
    };
    let r = rate(a)?;
    let landed = l.f.known_daa()?;
    let build = |f: kpf_protocol::thin_build::Swap| {
        let sx = Bilateral { a_key: f(x.a_key), b_key: f(x.b_key), ..x.clone() };
        let st = OLive { s: TokenState { owner: f(tokens.s.owner), ..tokens.s.clone() }, ..tokens.clone() };
        let funds = kpf_protocol::thin_build::swap_funds(&fu, f);
        let pay = Payer { funds: &funds, change_to: f(fk), rate: r };
        match &behind {
            None => tkb::token_deposit(&l.lib, &OLive { daa: landed, ..live(&l, sx) }, &script, &st, side, amount, scale, cap, h, None, pay),
            Some(en) => tkb::token_deposit_behind(&l.lib, &OLive { daa: landed, ..live(&l, kpf_protocol::either::Either { x: sx, ..en.clone() }) }, &script, &st, amount, scale, cap, h, None, pay),
        }
    };
    let (b, d) = build(&|k| k).map_err(e)?;
    let t = &d.position.tl;
    println!("{amount} of the token enter side {}'s margin as the position's last leg; a vault is born that owns them ({})", word(side), to_hex(&t.vault));
    if behind.is_some() {
        println!("the 249 form: side {} keeps its margin behind its reserve, which is neither spent nor changed and holds no token; units owed to side {} go to its owner's key ({}), not into its reserve: its claimants never counted on its gains (docs/DESIGN-TOKEN-LIVE.md 4.3)", word(3 - side), word(3 - side), p2pk_address(&x.key_of(3 - side).ok_or("a side")?, net));
    }
    println!("they count at min(the stated price, {} KAS) less {} basis points: {} KAS at the cap, in side {}'s standing alone; no coin leaves against them. Its end pays side {}'s coins first, then what it owes beyond them in these tokens at the same count, to side {}", fmt_kas(cap as i128), h, fmt_kas(t.tk_cap() as i128), word(side), word(side), word(3 - side));
    println!("a statement on it stakes {} KAS more (a fifth of what the token counts at its cap); the position holds {} KAS more for its vault note", fmt_kas((t.tk_cap() / kpf_protocol::token::BOND_PART) as i128), fmt_kas(VAULT_VALUE as i128));
    println!("the token's market (its name, of the token): {}; a close states it from its log (--token-feed FILE), and the loop judges it by --feed-log {}=FILE", to_hex(&t.market), to_hex(&t.market));
    if x.legs.len() > 1 {
        println!("WARNING: {}: cancel any ticket of yours that stands on this position before the tokens enter (`position exit --cancel`)", crate::token_exit::ONE_LEG);
    }
    if apart {
        use crate::partial::{self, Seen};
        let mk = |f: kpf_protocol::thin_build::Swap| build(f).map(|t| t.0).map_err(e);
        let was = match &behind {
            None => BilateralObj::Position(x.clone()),
            Some(en) => BilateralObj::Either(EitherObj::Position(en.clone())),
        };
        let ph = was.hash();
        let mut states = vec![Seen::Bil(was), Seen::Held(tokens.s.clone()), Seen::Tok(TokenObj::Position(d.position.clone())), Seen::Tok(TokenObj::Vault(d.vault)), Seen::Held(d.custody.clone())];
        if tokens.s.amount > amount {
            states.push(Seen::Held(TokenState { amount: tokens.s.amount - amount, ..tokens.s.clone() }));
        }
        let last = format!("--token {} --cap {} --haircut {h} --depth KAS (their own terms: what they take){}", to_hex(&tokens.id.map(|h| h.as_bytes()).unwrap_or_default()), fmt_kas(cap as i128), if scale == 1 { String::new() } else { format!(" --scale {scale}") });
        if ask {
            return crate::exit_cmds::carried(a, "position deposit-token", net, &mut node, &l.lib, &mk, &keys, &states, ph, other, &carriers, r);
        }
        partial::written(a, "position deposit-token", &mk, &keys, net, &l.lib, &states, &last)?;
        return Ok(());
    }
    let sg = b.sign(&keys).map_err(e)?;
    let change = (tokens.s.amount > amount).then(|| TokenState { amount: tokens.s.amount - amount, ..tokens.s.clone() });
    let mut made = vec![Made::Obj(0, TokenObj::Position(d.position)), Made::Script(1, name), Made::Obj(2, TokenObj::Vault(d.vault)), Made::Tokens(3, d.custody)];
    if let Some(c) = change {
        made.push(Made::Tokens(4, c));
    }
    sent(a, "position deposit-token", &sg, net, &mut node, &l.lib, &made).map(|_| ())
}

pub(crate) fn token_position_at(a: &Args, node: &mut N, net: Network) -> R<(TLoaded, TokenPosition)> {
    let l = tload(a.need("position")?, node, net)?;
    let TokenObj::Position(t) = l.obj.clone() else { return Err(format!("--position is a {}, not a token position", l.obj.kind())) };
    Ok((l, t))
}

/// `position deposit` of a token position: anyone adds coins to a side's margin (`KpfBiDeposit` takes it).
fn add_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["position", "side", "amount", "script", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    let mut node = connect(a)?;
    let (l, t) = token_position_at(a, &mut node, net)?;
    let side = side_of(a.need("side")?)?;
    let amount = price(a, "amount")?;
    let name = tkb::add_of(&t);
    let script = script_in(a, &l.lib, name, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    crate::partial::coins_in_checked(a, &l.lib, l.f.covenant_id)?;
    let pos = OLive { daa: l.f.known_daa()?, ..tlive(&l, t) };
    let (b, next) = tkb::token_add(&l.lib, &pos, &script, side, amount, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("{} KAS added to side {}'s margin of the token position; its token leg stays", fmt_kas(amount as i128), word(side));
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "position deposit", &sg, net, &mut node, &l.lib, &[Made::Obj(0, TokenObj::Position(next)), Made::Script(1, name)]).map(|_| ())
}

/// T0 (docs/DESIGN-TOKEN-LIVE.md 2.3, "As built, T0"): the token's price at the grid time `t0` from its log at `path`
/// (`tools/feed/kob_token.py --tick`, the lines `tools/feed/quote.py` writes): the reading of exactly that time (the last
/// line of it where a feed wrote it twice), a price of 0 among the readings (nothing sells at its depth: 2.3, S4).
/// Refused where the log has none of that time: no other time's price is the token's at `t0`.
pub(crate) fn token_feed_at(path: &str, t0: i64) -> R<i64> {
    let text = std::fs::read_to_string(path).map_err(|x| format!("--token-feed {path}: {x}"))?;
    text.lines().rev().filter_map(crate::next_grid::reading_any).find(|(t, _)| *t == t0).map(|(_, p)| p).ok_or_else(|| {
        let newest = text.lines().rev().filter_map(crate::next_grid::reading_any).map(|(t, _)| t).max();
        format!("REFUSED: the token's log {path} has no reading of the grid time {t0}, the statement's (its newest of DAA {}): the token is stated at its market's reading of the same time as the other legs' price (`tools/feed/kob_token.py --tick 100`, its spacing dividing 100). Nothing is sent", newest.map_or("none".to_string(), |t| t.to_string()))
    })
}

/// The token's price of a statement of `t0` on `t`: `--token-price KAS` as typed, or `--token-feed FILE`'s reading of
/// `t0` (`token_feed_at`) held to the cap (decision 6 of T1: a price above the cap is wrong at its row, so the honest
/// statement states the cap where the market is above it).
pub(crate) fn token_price_of(a: &Args, t: &TokenPosition, t0: i64) -> R<i64> {
    match (a.get("token-price"), a.get("token-feed")) {
        (Some(_), Some(_)) => Err("REFUSED: the token's price is --token-price KAS (by hand) or --token-feed FILE (its log), not both. Nothing is sent".into()),
        (None, None) => Err("give the token's price: --token-feed FILE (its log, `tools/feed/kob_token.py --tick`, read at the statement's grid time) or --token-price KAS".into()),
        (Some(_), None) => price(a, "token-price"),
        (None, Some(f)) => {
            let read = token_feed_at(f, t0)?;
            let p = t.tl.p_star(read);
            println!("the token's price at DAA {t0}, read from {f}: {} KAS{}", fmt_kas(read as i128), if p < read { format!("; stated at its cap of {} KAS (a price above the cap is wrong at its row: it counts and pays nothing more)", fmt_kas(p as i128)) } else { String::new() });
            Ok(p)
        }
    }
}

/// `position close` and `position liquidate` of a token position: the end at `--price` (each of the other legs, of one
/// market; or `--feed-log FILE`'s reading of its last grid time) of `--t0`, and the token's price (`token_price_of`).
/// The participant's loop liquidates through it (`bwatch_token::liquidations`). On the 249 form, `--reserve FILE` shows
/// the reserve behind (`state_behind`).
pub(crate) fn state_cmd(a: &Args, kind: i64) -> R<()> {
    let net = opts(a, &["position", "side", "price", "token-price", "token-feed", "feed-log", "t0", "script", "no-wait", "reserve", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    let mut node = connect(a)?;
    let (l, t) = token_position_at(a, &mut node, net)?;
    let side = side_of(a.need("side")?)?;
    if t.x.legs.iter().any(|g| g.market != t.x.legs[0].market) {
        return Err("REFUSED: a token position of several markets is not closed at the command line in T1 (one --price)".into());
    }
    if !a.has("token-price") && !a.has("token-feed") {
        return Err("give the token's price: --token-feed FILE (its log, `tools/feed/kob_token.py --tick`, read at the statement's grid time) or --token-price KAS".into());
    }
    if !a.has("t0") && !a.has("feed-log") && node.is_none() {
        return Err("give --t0 DAA (a time of the members' grid) with --price, or --feed-log FILE (the market's log: its last grid time and its reading)".into());
    }
    // (The time and the market's price as a statement of either form takes them: `--t0` and `--price`, or `--feed-log`.)
    let (t0, p) = crate::bilateral_cmds::tick_of(a, &mut node, t.x.t.late_daa)?;
    let pt = token_price_of(a, &t, t0)?;
    let prices = vec![p; t.x.legs.len()];
    // (A liquidation that a step can do is a step: the whole is answered WRONG there, docs/DESIGN-H3-H4.md 3.3.)
    if kind == KIND_POSITION_LIQUIDATE && !t.on_249() {
        match t.liq_or_step(side, &prices, pt, t0, l.f.amount as i64).map_err(|x| format!("REFUSED: {x}"))? {
            None => return Err(format!("REFUSED: side {} is not below its maintenance at these prices, its token counted. Nothing is sent", word(side))),
            Some((st, tk, None)) => return step_cmd(a, net, &mut node, &l, &t, st, tk, pt),
            Some(_) => {}
        }
    }
    let script = script_in(a, &l.lib, tkb::state_of(&t), &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if t.on_249() {
        return state_behind(a, kind, net, &mut node, &l, &t, side, &prices, pt, t0, &script, fk, &keys, &fu);
    }
    if a.has("reserve") {
        return Err("REFUSED: --reserve is of a token position of the 249 form: this one has both margins in it".into());
    }
    let stater = kpf_protocol::bilateral::stater_of(kind, side);
    let stater_key = t.x.key_of(stater).ok_or("a side is a or b")?;
    if !keys.has(&stater_key) {
        return Err(format!("REFUSED: it is stated by side {}'s key ({}), which is not given: --key FILE", word(stater), p2pk_address(&stater_key, net)));
    }
    let pos = tlive(&l, t.clone());
    let pay = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let (b, st, tk, end) = if kind == KIND_POSITION_LIQUIDATE { tkb::token_liquidate(&l.lib, &pos, &script, side, &prices, pt, t0, pay) } else { tkb::token_close(&l.lib, &pos, &script, side, &prices, pt, t0, pay) }.map_err(|x| format!("REFUSED: {x}"))?;
    let ts = t.tl.side;
    println!("the token counts {} KAS at {} KAS a unit of its scale (held to its cap of {} KAS); side {} owes {} KAS beyond its coins{}", fmt_kas(end.tk as i128), fmt_kas(t.tl.p_star(pt) as i128), fmt_kas(t.tl.cap as i128), word(ts), fmt_kas(end.r as i128), if end.fee > 0 { format!(" (the fee of {} KAS among it, {} paid in coins)", fmt_kas(end.fee as i128), fmt_kas(end.fee_coins as i128)) } else { String::new() });
    println!("the position ends: A is paid {} KAS, B {} KAS in coins; its vault note pays side {} {} units and side {} the {} left of {}", fmt_kas(end.pay_a as i128), fmt_kas(end.pay_b as i128), word(3 - ts), end.u, word(ts), t.tl.amount - end.u, t.tl.amount);
    if pt == 0 {
        println!("a token price of 0: right with no citation in a close by either side's key; stated by side {} it gives every unit owed, by side {} it asks none", word(ts), word(3 - ts));
    }
    let on = t.bound_by(kind, side, t0, &stater_key);
    let sg = sign_bound(a, &mut node, b, &keys, Bound::Land(t0 + t.x.t.late_daa))?;
    let title = if kind == KIND_POSITION_LIQUIDATE { "position liquidate" } else { "position close" };
    sent(a, title, &sg, net, &mut node, &l.lib, &[Made::Obj(0, TokenObj::Statement { on, st, said: tk.said(), u: end.u }), Made::Script(1, "KpfBiStateToken")]).map(|_| ())
}

/// A step of a token position (docs/DESIGN-H3-H4.md, 3), stated by the other side's key: `position liquidate` where a cut of
/// a leg leaves the side at its floor.
#[allow(clippy::too_many_arguments)]
fn step_cmd(a: &Args, net: Network, node: &mut N, l: &TLoaded, t: &TokenPosition, st: kpf_protocol::thin::Statement, tk: PosWithdraw, pt: i64) -> R<()> {
    let side = tk.side;
    let script = script_in(a, &l.lib, "KpfBiStateTokenCut", node, net)?;
    let (fk, keys, fu) = funding(a, net, node)?;
    if !keys.has(&st.stater_key) {
        return Err(format!("REFUSED: it is stated by side {}'s key ({}), which is not given: --key FILE", word(3 - side), p2pk_address(&st.stater_key, net)));
    }
    let (after, note) = t.step_after(&tk, st.t0).ok_or("the step's numbers are not counted")?;
    let k = tk.cut_k();
    println!("a STEP, not the whole: side {} stands below its line, its token counted at {} KAS a unit of its scale, and a cut of leg {k} by {} units leaves it at its floor. The position goes on", word(side), fmt_kas(t.tl.p_star(pt) as i128), fmt_units(tk.cut() as i128, t.x.legs[k as usize - 1].scale as i128));
    println!("  the fee {} KAS; after it A's margin is {} KAS and B's {} KAS, every leg entered again at the price stated", fmt_kas(tk.amount as i128), fmt_kas(after.x.a_margin as i128), fmt_kas(after.x.b_margin as i128));
    match &note {
        Some(n) => println!("  side {}'s coins do not pay it all: {} of its {} tokens go to side {} at that price less the haircut, by a note of a part of the vault that anyone pays (`vault pay`); the vault goes on with {}", word(side), n.v, t.tl.amount, word(3 - side), after.tl.amount),
        None => println!("  it is paid in coins: no token moves"),
    }
    let pos = tlive(l, t.clone());
    let b = tkb::token_take_state(&l.lib, &pos, &script, &st, &tk.said(), Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|x| format!("REFUSED: {x}"))?;
    let on = t.bound_by(KIND_POSITION_LIQUIDATE, side, st.t0, &st.stater_key);
    let sg = sign_bound(a, node, b, &keys, Bound::Land(st.t0 + t.x.t.late_daa))?;
    sent(a, "position liquidate (a step)", &sg, net, node, &l.lib, &[Made::Obj(0, TokenObj::Statement { on, st, said: tk.said(), u: 0 }), Made::Script(1, "KpfBiStateTokenWithdraw")]).map(|_| ())
}

/// `position withdraw` of a token position of both margins (step T3.1, docs/DESIGN-TOKEN-LIVE.md, "T3 design"): the side's
/// own withdrawal (kind 2, `KpfBiStateTokenWithdraw`) at `--price` (or `--feed-log`) of `--t0` and the token's price
/// (`token_price_of`): every leg entered again at its price (a mark), the gain moved to the winner's margin, `--amount` out
/// (the most above its floor, no token counted, where not said; `--leave` less); `--cut UNITS [--leg K]` a part of a
/// futures leg; `--token-out` the token leg leaving, the token side's alone, its tokens paid back to its key by a vault
/// note, the side keeping its whole floor in coins.
pub(crate) fn withdraw_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["position", "side", "amount", "leave", "cut", "leg", "token-out", "price", "token-price", "token-feed", "feed-log", "t0", "script", "no-wait"])?;
    let mut node = connect(a)?;
    let (l, t) = token_position_at(a, &mut node, net)?;
    if t.on_249() {
        return Err("REFUSED: a withdrawal of a token position of the 249 form is not built: its mark is the apply of several legs' twin, and its token leg's leave a statement of its own (docs/DESIGN-TOKEN-LIVE.md, \"T3 design\", T3.1). Close it (`position close`)".into());
    }
    let side = side_of(a.need("side")?)?;
    if t.x.legs.iter().any(|g| g.market != t.x.legs[0].market) {
        return Err("REFUSED: a token position of several markets is not withdrawn from at the command line (one --price)".into());
    }
    let out = a.has("token-out");
    if out && (side != t.tl.side || a.has("cut")) {
        return Err(format!("REFUSED: the token leg leaves by its own side's withdrawal (side {}), cutting nothing", word(t.tl.side)));
    }
    let cut = crate::bilateral_cmds::part_units(a, KIND_POSITION_WITHDRAW, &t.x)?;
    let k = if cut != 0 { crate::bilateral_cmds::part_leg(a, &t.x)? } else { 0 };
    if !a.has("t0") && !a.has("feed-log") && node.is_none() {
        return Err("give --t0 DAA (a time of the members' grid) with --price, or --feed-log FILE (the market's log: its last grid time and its reading)".into());
    }
    let (t0, p) = crate::bilateral_cmds::tick_of(a, &mut node, t.x.t.late_daa)?;
    let pt = token_price_of(a, &t, t0)?;
    let prices = vec![p; t.x.legs.len()];
    if t0 < t.x.time_of(side).unwrap_or(0) {
        return Err(format!("REFUSED: side {} states nothing of a time before DAA {} (its last statement's time and twice the longest a statement lives). Nothing is sent", word(side), t.x.time_of(side).unwrap_or(0)));
    }
    let max = t.take_max(side, &prices, pt, t0, k, cut, out);
    let mut amount = if a.has("amount") { price(a, "amount")? } else { (max - if a.has("leave") { price(a, "leave")? } else { 0 }).max(0) };
    if !a.has("amount") && amount > 0 && amount < kpf_protocol::bilateral::PAY_MIN && (cut != 0 || out) {
        println!("side {} takes out nothing: what it would take out, {} KAS, is below the least payment (0.1 KAS)", word(side), fmt_kas(amount as i128));
        amount = 0;
    }
    if amount > max {
        return Err(format!("REFUSED: side {} takes out at most {} KAS at {} KAS{} (all above its floor in coins, no token counted{}): {} KAS asked. Nothing is sent", word(side), fmt_kas(max as i128), fmt_kas(p as i128), if cut != 0 { " with this cut" } else { "" }, if out { ", whole where its tokens leave" } else { "" }, fmt_kas(amount as i128)));
    }
    let script = script_in(a, &l.lib, if cut != 0 { "KpfBiStateTokenCut" } else { "KpfBiStateTokenTake" }, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let key = t.x.key_of(side).ok_or("a side is a or b")?;
    if !keys.has(&key) {
        return Err(format!("REFUSED: a withdrawal is stated by side {}'s own key ({}), which is not given: --key FILE", word(side), p2pk_address(&key, net)));
    }
    let pos = tlive(&l, t.clone());
    let (b, st, tk) = tkb::token_withdraw(&l.lib, &pos, &script, side, amount, &prices, pt, t0, k, cut, out, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|x| format!("REFUSED: {x}"))?;
    let tkv = t.tl.tk_at(pt);
    println!("side {} withdraws {} KAS (the most at {} KAS: {} KAS); every leg is entered again at its price and the gain moves to the winner's margin (a mark)", word(side), fmt_kas(amount as i128), fmt_kas(p as i128), fmt_kas(max as i128));
    println!("the token counts {} KAS at {} KAS a unit of its scale (held to its cap of {} KAS): for side {}'s standing only, never for a coin out", fmt_kas(tkv as i128), fmt_kas(t.tl.p_star(pt) as i128), fmt_kas(t.tl.cap as i128), word(t.tl.side));
    if cut != 0 {
        println!("a part: leg {k} cut by {} units; the other side's margin on the cut paid to its key where it is 0.1 KAS or more", fmt_units(cut as i128, t.x.legs[k as usize - 1].scale as i128));
    }
    if out {
        println!("the token leg leaves: the position goes on without it ({} leg(s), its fixed part unmarked), and its vault note pays all {} units back to side {}'s key ({}); `vault pay` once it is applied", t.x.legs.len(), t.tl.amount, word(side), p2pk_address(&key, net));
    }
    let on = t.bound_by(KIND_POSITION_WITHDRAW, side, t0, &key);
    let sg = sign_bound(a, &mut node, b, &keys, Bound::Land(t0 + t.x.t.late_daa))?;
    sent(a, "position withdraw", &sg, net, &mut node, &l.lib, &[Made::Obj(0, TokenObj::Statement { on, st, said: tk.said(), u: 0 }), Made::Script(1, "KpfBiStateTokenWithdraw")]).map(|_| ())
}

/// `position hand-over` of a token position (step T3.3, docs/DESIGN-TOKEN-LIVE.md, "T3 design"): `--side` handed to `--to`,
/// the leaver's key and the newcomer's both given (`--key`), the newcomer paying the leaver `--price` KAS in the same
/// transaction. The side goes with its tokens. On the form of both margins either side (`KpfBiHandOver`); on the 249 form
/// the side in the position alone, the token's, to a newcomer in the position.
pub(crate) fn hand_over_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["position", "side", "to", "price", "mark", "token-price", "token-feed", "t0", "committee", "dir", "judge-stake", "facing", "script", "partial", "force", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    let mut node = connect(a)?;
    let (l, t) = token_position_at(a, &mut node, net)?;
    let side = side_of(a.need("side")?)?;
    let to = crate::keys::party(a.need("to")?, net)?;
    let paid = if a.has("price") { price(a, "price")? } else { 0 };
    if t.on_249() && side != t.tl.side {
        return Err(format!("REFUSED: on the 249 form the side in the position (side {}, the token's) is handed over, not the side behind: its leaver closes, and a newcomer enters by a match (docs/DESIGN-TOKEN-LIVE.md, \"T3 design\", T3.3)", word(t.tl.side)));
    }
    let name = "KpfBiHandOver";
    let script = script_in(a, &l.lib, name, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let leaver = t.x.key_of(side).ok_or("a side is a or b")?;
    if !keys.has(&leaver) {
        // (The newcomer's own tool: the side is another's to sell.)
        crate::partial::token_committee_held(&t.x, &t.tl)?;
        crate::partial::origin_checked(a, &l.lib, l.f.covenant_id)?;
        crate::side_cmds::vault_seen(a, &mut node, net, &l, &t)?;
        if t.on_249() {
            // (Review A24F-8: the other side is behind a reserve: judged as a taking is.)
            let free = crate::side_cmds::facing(a, &t, side, t.sid_of(3 - side), (&l.lib, l.f.covenant_id), &mut node, net)?;
            let j = crate::side_cmds::marked(a);
            let at = crate::side_cmds::token_prices(&j, &t, &mut node)?;
            crate::side_cmds::newcomer_judged(&j, &t, side, &at, free, &mut node, net)?;
        }
    }
    if !a.has("partial") {
        for (who, k) in [("the leaver", leaver), ("the newcomer", to)] {
            if !keys.has(&k) {
                return Err(format!("REFUSED: {who}'s key signs a hand-over ({}): it is not given (--key FILE); or --partial FILE for the other to sign last", p2pk_address(&k, net)));
            }
        }
    }
    let pos = OLive { daa: l.f.known_daa()?, ..tlive(&l, t.clone()) };
    let r = rate(a)?;
    let build = |f: kpf_protocol::thin_build::Swap| {
        let s = TokenPosition { x: Bilateral { a_key: f(t.x.a_key), b_key: f(t.x.b_key), ..t.x.clone() }, ..t.clone() };
        let funds = kpf_protocol::thin_build::swap_funds(&fu, f);
        tkb::token_hand_over(&l.lib, &OLive { s, ..pos.clone() }, &script, side, f(to), paid, Payer { funds: &funds, change_to: f(fk), rate: r }).map_err(|x| format!("REFUSED: {x}"))
    };
    let (b, next) = build(&|k| k)?;
    println!("side {} of the token position to {}: the key at its place changes, its time is DAA {} after it; the margins, the legs and the token leg are as they were", word(side), p2pk_address(&to, net), next.x.time_of(side).unwrap_or(0));
    if side == t.tl.side {
        println!("the side goes with its {} tokens: the vault note of the end pays the key at its place, the newcomer's; the newcomer pays the leaver {} KAS in the same transaction", t.tl.amount, fmt_kas(paid as i128));
    } else {
        println!("the newcomer faces the token side's {} tokens as the leaver did; it pays the leaver {} KAS in the same transaction", t.tl.amount, fmt_kas(paid as i128));
    }
    println!("  {}", crate::partial::token_leg_words(&t.tl, side, true));
    {
        use crate::partial::Seen;
        let states = [Seen::Tok(TokenObj::Position(t.clone())), Seen::Tok(TokenObj::Position(next.clone()))];
        if crate::partial::written(a, "position hand-over", &|f| build(f).map(|x| x.0), &keys, net, &l.lib, &states, &format!("--price {}", fmt_kas(paid as i128)))? {
            return Ok(());
        }
    }
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "position hand-over", &sg, net, &mut node, &l.lib, &[Made::Obj(0, TokenObj::Position(next)), Made::Script(1, name)]).map(|_| ())
}

/// What an end of the 249 form is told before it is signed.
fn told_end(t: &TokenPosition, end: &kpf_protocol::token::TokenEnd, pt: i64, net: Network) {
    let ts = t.tl.side;
    let (n, nv) = end.note.expect("an end of the 249 form writes a note");
    let due = if ts == SIDE_A { end.pay_a } else { end.pay_b };
    println!("the token counts {} KAS at {} KAS a unit of its scale (held to its cap of {} KAS); side {} owes {} KAS beyond its coins{}", fmt_kas(end.tk as i128), fmt_kas(t.tl.p_star(pt) as i128), fmt_kas(t.tl.cap as i128), word(ts), fmt_kas(end.r as i128), if end.fee > 0 { format!(" (the fee of {} KAS among it, {} paid in coins)", fmt_kas(end.fee as i128), fmt_kas(end.fee_coins as i128)) } else { String::new() });
    println!("the position ends: side {}'s reserve's note holds {} KAS (its least and side {}'s coins) and asks it {} KAS for side {}'s key; side {} is paid {} KAS; the vault note pays side {} {} units (to its owner's key {}, not into its reserve) and side {} the {} left of {}", word(n.side), fmt_kas(nv as i128), word(ts), fmt_kas(n.asked as i128), word(ts), word(ts), fmt_kas(due as i128), word(n.side), end.u, p2pk_address(&t.other(), net), word(ts), t.tl.amount - end.u, t.tl.amount);
    if pt == 0 {
        println!("a token price of 0: right with no citation in a close by either side's key; stated by side {} it gives every unit owed, by side {} it asks none", word(ts), word(3 - ts));
    }
}

/// `position close` and `position liquidate` of a token position of the 249 form (T2): a side's own end (a close, or the
/// liquidation of the side in the position by the side behind's key), showing the reserve behind where its note asks it
/// more than the position holds (`--reserve FILE`, or its file beside the position's: review IR5-3); or, with
/// `--reserve FILE` and no key of the side, anyone's close of the side behind its called reserve, the funder the stater
/// (4.3, "Under a call").
#[allow(clippy::too_many_arguments)]
fn state_behind(a: &Args, kind: i64, net: Network, node: &mut N, l: &TLoaded, t: &TokenPosition, side: i64, prices: &[i64], pt: i64, t0: i64, script: &LibScript, fk: [u8; 32], keys: &kpf_protocol::tx::KeySet, fu: &[kpf_protocol::tx::KeyUtxo]) -> R<()> {
    let own = t.x.key_of(kpf_protocol::bilateral::stater_of(kind, side)).filter(|k| keys.has(k));
    let pos = tlive(l, t.clone());
    let pay = Payer { funds: fu, change_to: fk, rate: rate(a)? };
    let ns = 3 - t.tl.side;
    let mut shown_file = a.get("reserve").map(String::from);
    if shown_file.is_none() && own.is_some() && t.end_shows(kind, side, prices, pt, t0, l.f.amount as i64) {
        let beside = std::path::Path::new(a.need("position")?).parent().map(|d| d.display().to_string()).unwrap_or_else(|| ".".into());
        match crate::either_cmds::reserve_file(&beside, &t.sid_of(ns), node, net) {
            Some(f) => {
                println!("the end's note asks side {}'s reserve more than this position holds: it shows that reserve, its file beside the position's ({f}), so that its bond counts no more than the reserve holds (review IR5-3)", word(ns));
                shown_file = Some(f);
            }
            None => return Err(format!("REFUSED: the end's note asks side {}'s reserve more than this position holds: a side's own statement then shows that reserve, so that its bond counts no more than the reserve holds when the statement lands (review IR5-3). Give `--reserve FILE`, that reserve's file as it stands now", word(ns))),
        }
    }
    let shown = match &shown_file {
        Some(f) => Some(crate::either_cmds::reserve_at(f, node, net)?),
        None => None,
    };
    let (b, st, tk, end, stater_key) = match (&shown, own) {
        (Some((g, r, _)), Some(key)) => {
            let (b, st, tk, end) = tkb::token_end_shown(&l.lib, &pos, &g.live(*r), script, kind, side, prices, pt, t0, pay).map_err(|x| format!("REFUSED: {x}"))?;
            println!("showing side {}'s reserve ({}, holding {} KAS): its bond {} KAS counts the note's ask no further than that reserve holds", word(ns), &to_hex(&r.sid)[..16], fmt_kas(r.held as i128), fmt_kas(st.bond as i128));
            (b, st, tk, end, key)
        }
        (Some((g, r, _)), None) => {
            if kind != KIND_POSITION_CLOSE || side != ns {
                return Err(format!("REFUSED: anyone states a close of the side behind a called reserve (side {}), never a liquidation nor a close of the side in the position", word(ns)));
            }
            crate::partial::stranger_checked(a, keys, [t.x.a_key, t.x.b_key], &l.lib, l.f.covenant_id)?;
            let (b, st, tk, end) = tkb::token_close_by_anyone(&l.lib, &pos, &g.live(*r), script, prices, pt, t0, fk, pay).map_err(|x| format!("REFUSED: {x}"))?;
            println!("anyone's close of side {} behind the called reserve {}: the funder states it, its bond {} KAS, disputable by the position's two sides; it writes no side's time; its token's price is held to the committee's spread on both sides (a stater of neither side: state the committee's own price of that time)", word(ns), &to_hex(&r.sid)[..16], fmt_kas(st.bond as i128));
            (b, st, tk, end, fk)
        }
        (None, Some(key)) => {
            let (b, st, tk, end) = if kind == KIND_POSITION_LIQUIDATE { tkb::token_liquidate(&l.lib, &pos, script, side, prices, pt, t0, pay) } else { tkb::token_close(&l.lib, &pos, script, side, prices, pt, t0, pay) }.map_err(|x| format!("REFUSED: {x}"))?;
            (b, st, tk, end, key)
        }
        (None, None) => {
            let st = kpf_protocol::bilateral::stater_of(kind, side);
            return Err(format!("REFUSED: it is stated by side {}'s key ({}), which is not given: --key FILE (or, of a close of the side behind its called reserve, --reserve FILE: anyone's close)", word(st), p2pk_address(&t.x.key_of(st).ok_or("a side")?, net)));
        }
    };
    told_end(t, &end, pt, net);
    let on = t.bound_by(kind, side, t0, &stater_key);
    let sg = sign_bound(a, node, b, keys, Bound::Land(t0 + t.x.t.late_daa))?;
    let mut made = vec![Made::Obj(0, TokenObj::Statement { on, st, said: tk.said(), u: end.u }), Made::Script(1, tkb::state_of(t))];
    if let Some((_, r, seed)) = &shown {
        let at = sg.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&l.lib, &r.hash())).ok_or("the reserve shown, again")?;
        made.push(Made::Bil(at, BilateralObj::Either(EitherObj::Reserve { r: *r, seed: *seed })));
    }
    let title = if kind == KIND_POSITION_LIQUIDATE { "position liquidate" } else { "position close" };
    sent(a, title, &sg, net, node, &l.lib, &made).map(|_| ())
}

#[allow(clippy::type_complexity)]
fn stated_at(a: &Args, node: &mut N, net: Network) -> R<(TLoaded, TokenPosition, kpf_protocol::thin::Statement, Vec<u8>, i64, Option<kpf_protocol::thin::Pointed>)> {
    let path = a.need("statement")?;
    let l = tload(path, node, net)?;
    match l.obj.clone() {
        TokenObj::Statement { on, st, said, u } => Ok((l, on, st, said, u, None)),
        TokenObj::Pointed { on, q, said, u } => Ok((l, on, q.st, said, u, Some(q))),
        o => Err(format!("{path} is a {}, not a token statement", o.kind())),
    }
}

/// `statement dispute` of a token statement: the point `--point` (0 the end, 2i - 1 row i, 2i the price of row i; the
/// token row is the last).
fn dispute_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "point", "script", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    let mut node = connect(a)?;
    let (l, on, st, said, u, q) = stated_at(a, &mut node, net)?;
    if q.is_some() {
        return Err("the statement is disputed already".into());
    }
    let point = int_or(a, "point", -1)?;
    if point < 0 {
        return Err("give --point N (0 the end, 2i - 1 row i, 2i the price of row i; the token row is the last)".into());
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    crate::partial::stranger_checked(a, &keys, [on.x.a_key, on.x.b_key], &l.lib, l.f.covenant_id)?;
    let obj = OLive { daa: l.f.known_daa()?, ..tlive(&l, st) };
    let script = script_in(a, &l.lib, "KpfStmtDisputeOpen", &mut node, net)?;
    let (b, q) = tb::bilateral_point(&l.lib, &obj, &script, fk, point, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the point {point} is disputed: answered within {} DAA, or it lapses and both bonds go back", q.lapse_age());
    let sg = sign_bound(a, &mut node, b, &keys, crate::fees::dispute_bound(&st, obj.daa as i64))?;
    sent(a, "statement dispute", &sg, net, &mut node, &l.lib, &[Made::Obj(0, TokenObj::Pointed { on, q, said, u }), Made::Script(1, "KpfStmtDisputePoint")]).map(|_| ())
}

/// `statement answer` of a disputed token statement: the end (`KpfBiAnswerCloseToken`), a futures row
/// (`KpfStmtAnswerRow`), the token row or a price (`KpfBiAnswerPriceToken`, a price with `--price-note`).
fn answer_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "at", "price-note", "script"])?;
    let mut node = connect(a)?;
    let (l, on, st, said, u, q) = stated_at(a, &mut node, net)?;
    let q = q.ok_or("the statement is not disputed: `kpf statement dispute` first")?;
    let tk = PosWithdraw::read(&said).ok_or("the statement's words are not an end's")?;
    let obj = OLive { daa: l.f.known_daa()?, ..tlive(&l, q) };
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let p = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let at = int_or(a, "at", q.point)?;
    let n = on.x.legs.len() as i64;
    let mut cited_copy = false;
    let (b, right, name) = if at == 0 && tkb::end_answer_of(&on, st.kind, &tk) == "KpfBiAnswerWithdrawToken" {
        let s = script_in(a, &l.lib, "KpfBiAnswerWithdrawToken", &mut node, net)?;
        let (b, r) = tkb::token_answer_take(&l.lib, &obj, &on, &tk, &s, fk, p, None).map_err(e)?;
        (b, r, "KpfBiAnswerWithdrawToken")
    } else if at == 0 {
        let s = script_in(a, &l.lib, tkb::close_answer_of(&on), &mut node, net)?;
        let (b, r) = tkb::token_answer_close(&l.lib, &obj, &on, &tk, &s, fk, p, None).map_err(e)?;
        (b, r, tkb::close_answer_of(&on))
    } else if at % 2 == 1 && at <= 2 * n {
        let i = ((at + 1) / 2) as usize;
        let s = script_in(a, &l.lib, "KpfStmtAnswerRow", &mut node, net)?;
        let (b, r) = tb::bilateral_answer_row(&l.lib, &obj, &tk, at, &on.x.chain_before(i - 1), &on.x.legs[i - 1], &s, fk, p, None).map_err(e)?;
        (b, r, "KpfStmtAnswerRow")
    } else {
        let s = script_in(a, &l.lib, "KpfBiAnswerPriceToken", &mut node, net)?;
        let token_row = (at + 1) / 2 == n + 1;
        let free = token_row && at % 2 == 0 && tk.rows.last().is_some_and(|r| on.zero_free(st.kind, r.a, &st.stater_key));
        if at % 2 == 1 || free {
            let (b, r) = tkb::token_answer_point_at(&l.lib, &obj, &on, &tk, &s, None, at, fk, p, None).map_err(e)?;
            (b, r, "KpfBiAnswerPriceToken")
        } else {
            let nn = node.as_mut().ok_or("a price is answered with the committee's: --price-note FILE (a price note of the leg's market at the statement's time) and --node URL")?;
            let (cited, commit) = crate::ncmds::cited_of(a.need("price-note")?, nn)?;
            kpf_protocol::verify::set_chain_view(vec![(cited.witness.block, commit)]);
            let copy: LibScript = crate::ncmds::copy_at(&l.lib, "KpfPriceCite", &mut node, net, &[])?;
            let (b, r) = tkb::token_answer_point_at(&l.lib, &obj, &on, &tk, &s, Some((&copy, &cited)), at, fk, p, None).map_err(e)?;
            cited_copy = true;
            (b, r, "KpfBiAnswerPriceToken")
        }
    };
    // (Decision 352 of docs/DESIGN-STAKE-CAP.md: an answer RIGHT waits RIGHT_AGE; one WRONG waits nothing.)
    if right {
        crate::bilateral_cmds::right_waits(a, &mut node, &obj.s, obj.daa as i64)?;
    }
    let made = if right {
        println!("answered: the point {at} is RIGHT: the statement stands again");
        TokenObj::Statement { on, st: q.stood(), said, u }
    } else {
        println!("answered: the point {at} is WRONG: the token position again (its stater's time written); the disputer's bond back");
        TokenObj::Position(on)
    };
    let sg = sign_bound(a, &mut node, b, &keys, crate::fees::answer_bound(&obj.s, obj.daa as i64, right, at))?;
    let mut m = vec![Made::Obj(0, made), Made::Script(1, name)];
    if cited_copy {
        m.push(Made::Script(2, "KpfPriceCite"));
    }
    sent(a, "statement answer", &sg, net, &mut node, &l.lib, &m).map(|_| ())
}

/// `statement apply` of a token statement nobody disputed: its payments, and its vault note under the registry's id; on
/// the 249 form the note of the side behind at the statement's place, written as a file of that form.
fn apply_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "script"])?;
    let mut node = connect(a)?;
    let (l, on, st, said, u, q) = stated_at(a, &mut node, net)?;
    if q.is_some() {
        return Err("the statement is disputed: it is answered (statement answer) or lapses (statement lapse)".into());
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let obj = OLive { daa: l.f.known_daa()?, ..tlive(&l, st) };
    let script = script_in(a, &l.lib, kpf_protocol::split::apply_part(&st.outs.bytes()), &mut node, net)?;
    let b = tb::bilateral_apply(&l.lib, &obj, &script, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    if on.goes_on(st.kind, &said) {
        let sg = b.sign(&keys).map_err(e)?;
        let made = take_made(&on, &st, &said, &sg.tx, &l.lib, net)?;
        return sent(a, "statement apply", &sg, net, &mut node, &l.lib, &made).map(|_| ());
    }
    let note = on.vault_note(u);
    let spk = hash_spk(&l.lib, &note.hash());
    let at = b.tx.outputs.iter().position(|o| o.script_public_key == spk).ok_or("the apply writes no vault note: not a token statement's")?;
    println!("applied as stated: the position ends; its vault note pays {} units to {} and {} back to {}; the bond of {} KAS back to the stater", u, p2pk_address(&note.to, net), on.tl.amount - u, p2pk_address(&note.owner, net), fmt_kas(st.bond as i128));
    let sg = b.sign(&keys).map_err(e)?;
    let mut made = vec![Made::Obj(at, TokenObj::Note(note)), Made::Script(1, "KpfStmtApply")];
    if on.on_249() {
        let n = stated_note(&on, &st, &said).ok_or("the statement's first entry is not the note of its end: not applied by the tool")?;
        println!("the note of side {}'s reserve, holding {} KAS, asking {} KAS: apply it to its reserve with `reserve apply-note`", word(n.side), fmt_kas(st.outs.list()[0].value as i128), fmt_kas(n.asked as i128));
        made.push(Made::Bil(0, BilateralObj::Either(EitherObj::Note { n, legs: on.x.legs.clone(), fees: vec![] })));
    }
    sent(a, "statement apply", &sg, net, &mut node, &l.lib, &made).map(|_| ())
}

/// What the apply `tx` of a withdrawal `st` (kind 2, saying `said`) or a step (kind 3 that cuts) on the token position `on` (as it binds it) makes, as
/// files: the token position as it goes on at the statement's place; or, where the token leg left, the plain position
/// there (a file of the 183 form) and the vault note that pays every unit back, under the registry's id. Told.
pub(crate) fn take_made(on: &TokenPosition, st: &kpf_protocol::thin::Statement, said: &[u8], tx: &kaspa_consensus_core::tx::Transaction, lib: &[u8; 32], net: Network) -> R<Vec<Made>> {
    let tk = PosWithdraw::read(said).ok_or("the statement's words are not a withdrawal's")?;
    let after = on.change_after(st.kind, &tk, st.t0).ok_or("the withdrawal leaves a margin below zero: not applied by the tool")?;
    if tx.outputs.first().map(|o| &o.script_public_key) != Some(&hash_spk(lib, &after.hash())) {
        return Err("the apply does not write the position the withdrawal states at its place: not applied by the tool".into());
    }
    let amount = tk.amount;
    Ok(match after {
        kpf_protocol::token::TakeAfter::Token(t) => {
            println!("applied as stated: the token position goes on, its legs entered at the rows' prices; A's margin {} KAS, B's {} KAS; {} KAS to the stater and its bond of {} KAS back", fmt_kas(t.x.a_margin as i128), fmt_kas(t.x.b_margin as i128), fmt_kas(amount as i128), fmt_kas(st.bond as i128));
            vec![Made::Obj(0, TokenObj::Position(t)), Made::Script(1, "KpfStmtApply")]
        }
        kpf_protocol::token::TakeAfter::Stepped(t, note) => {
            println!("applied as stated: a step; the token position goes on, leg {} cut by {} units; A's margin {} KAS, B's {} KAS; the stater's bond of {} KAS back", tk.cut_k(), fmt_units(tk.cut() as i128, tk.cut_scale().max(1) as i128), fmt_kas(t.x.a_margin as i128), fmt_kas(t.x.b_margin as i128), fmt_kas(st.bond as i128));
            let mut v = vec![Made::Obj(0, TokenObj::Position(t)), Made::Script(1, "KpfStmtApply")];
            if let Some(n) = note {
                let spk = hash_spk(lib, &n.hash());
                let at = tx.outputs.iter().position(|o| o.script_public_key == spk).ok_or("the apply writes no note of a part")?;
                println!("{} units go to {} by the note of a part of the vault (`vault pay`, by anyone; whoever sends it keeps the note's 0.2 KAS)", n.v, p2pk_address(&n.to, net));
                v.push(Made::Obj(at, TokenObj::Part(n)));
            }
            v
        }
        kpf_protocol::token::TakeAfter::Plain(x, note) => {
            let spk = hash_spk(lib, &note.hash());
            let at = tx.outputs.iter().position(|o| o.script_public_key == spk).ok_or("the apply writes no vault note")?;
            println!("applied as stated: the token leg left; the position goes on without it (A's margin {} KAS, B's {} KAS); its vault note pays all {} units back to {} (`vault pay`); {} KAS to the stater and its bond of {} KAS back", fmt_kas(x.a_margin as i128), fmt_kas(x.b_margin as i128), note.leg.amount, p2pk_address(&note.owner, net), fmt_kas(amount as i128), fmt_kas(st.bond as i128));
            vec![Made::Bil(0, BilateralObj::Position(x)), Made::Obj(at, TokenObj::Note(note)), Made::Script(1, "KpfStmtApply")]
        }
    })
}

/// The note of the side behind a statement of the 249 form writes at its first entry (`on` the position as the statement
/// binds it): its end's note, held to the entry.
pub(crate) fn stated_note(on: &TokenPosition, st: &kpf_protocol::thin::Statement, said: &[u8]) -> Option<kpf_protocol::either::EitherNote> {
    let tk = PosWithdraw::read(said)?;
    let (e, _) = on.core(st.kind, tk.side, tk.skip, &tk.rows, &st.stater_key)?;
    let (n, _) = e.note?;
    (st.outs.list().first().map(|o| o.to) == Some(n.hash())).then_some(n)
}

/// `statement void` of a token statement: anyone ends the statement `--statement`, which landed beyond the max delay of
/// its time (`KpfStmtVoid`, the token position it binds shown: `token_build::token_void`). Late before its stater may
/// state again: 0.1 KAS to the funder, a quarter of the rest of the stake into the other side's margin, the rest of the
/// bond back to the stater; later, half the stake to the funder and half burned (`reserve_cmds::void_told`). The token
/// position again, its token leg kept.
fn void_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "script"])?;
    let mut node = connect(a)?;
    let (l, on, st, _, _, q) = stated_at(a, &mut node, net)?;
    if q.is_some() {
        return Err("the statement is disputed: it is answered (statement answer) or lapses".into());
    }
    let script = script_in(a, &l.lib, "KpfStmtVoid", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let obj = OLive { daa: l.f.known_daa()?, ..tlive(&l, st) };
    let (b, after) = tkb::token_void(&l.lib, &obj, &on, &script, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("ended as void: the token position again, its token leg kept and its stater's cooldown written; {}", crate::reserve_cmds::void_told(&st, obj.daa, &on.shown()));
    // (No dispute takes a late statement: a void races only another void, and one that does not land costs nothing.
    // Review T35-1.)
    let sg = crate::fees::sign_floor(a, b, &keys, "a void")?;
    sent(a, "statement void", &sg, net, &mut node, &l.lib, &[Made::Obj(0, TokenObj::Position(after)), Made::Script(1, "KpfStmtVoid")]).map(|_| ())
}

/// `vault pay`: anyone pays the vault note `--note` out of its vault `--vault` and its tokens `--tokens`.
pub fn vault_pay_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["vault", "note", "tokens", "script"])?;
    let mut node = connect(a)?;
    let vl = tload(a.need("vault")?, &mut node, net)?;
    let TokenObj::Vault(v) = vl.obj.clone() else { return Err(format!("--vault is a {}, not a vault", vl.obj.kind())) };
    let nl = tload(a.need("note")?, &mut node, net)?;
    if let TokenObj::Part(n) = nl.obj {
        let tokens = tokens_of(a, "tokens", &mut node, net)?;
        let script = script_in(a, &vl.lib, "KpfBiPayVaultPart", &mut node, net)?;
        let (fk, keys, fu) = funding(a, net, &mut node)?;
        let (b, p) = tkb::token_pay_part(&vl.lib, &tlive(&vl, v), &tlive(&nl, n), &tokens, &script, tkb::part_coins(&n, &fk), Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|x| format!("REFUSED: {x}"))?;
        println!("the vault pays the note of a part: {} units to {}; the vault goes on with {}", n.v, p2pk_address(&n.to, net), p.vault.amount);
        let sg = b.sign(&keys).map_err(e)?;
        return sent(a, "vault pay", &sg, net, &mut node, &vl.lib, &[Made::Tokens(0, p.paid), Made::Script(1, "KpfBiPayVaultNote"), Made::Tokens(2, p.custody), Made::Obj(3, TokenObj::Vault(p.vault))]).map(|_| ());
    }
    let TokenObj::Note(n) = nl.obj.clone() else { return Err(format!("--note is a {}, not a vault note", nl.obj.kind())) };
    let tokens = tokens_of(a, "tokens", &mut node, net)?;
    let script = script_in(a, &vl.lib, "KpfBiPayVaultWhole", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, states) = tkb::token_pay_vault(&vl.lib, &tlive(&vl, v), &tlive(&nl, n), &tokens, &script, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the vault pays its note: {} units to {}, {} back to {}; the vault ends", n.u, p2pk_address(&n.to, net), n.leg.amount - n.u, p2pk_address(&n.owner, net));
    let sg = b.sign(&keys).map_err(e)?;
    let made: Vec<Made> = states.into_iter().enumerate().map(|(k, s)| Made::Tokens(if k == 0 { 0 } else { 2 }, s)).chain(std::iter::once(Made::Script(1, "KpfBiPayVaultNote"))).collect();
    sent(a, "vault pay", &sg, net, &mut node, &vl.lib, &made).map(|_| ())
}

/// `token create`: a token of KOB's reference KCC-20 program, its whole supply `--amount` units owned by `--to`.
pub fn create_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["amount", "to"])?;
    let mut node = connect(a)?;
    let amount = crate::cmds::int(a, "amount")?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let to = match a.get("to") {
        Some(t) => crate::keys::party(t, net)?,
        None => fk,
    };
    let (b, s) = tkb::token_create(amount, to, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|x| format!("REFUSED: {x}"))?;
    println!("a new token of KOB's reference KCC-20 program (3 token inputs and 3 outputs; no power to freeze, seize or blacklist): its whole supply, {amount} units, one holding owned by {}; nobody can make more", p2pk_address(&to, net));
    let sg = b.sign(&keys).map_err(e)?;
    if let Some(c) = sg.tx.outputs[0].covenant {
        println!("its id is the covenant id output 0 is born under ({}...), in the holding's file", to_hex(&c.covenant_id.as_bytes()[..8]));
    }
    for p in sent(a, "token create", &sg, net, &mut node, &[0; 32], &[Made::Tokens(0, s)])? {
        println!("the holding of {amount} units of {}: {p}", p2pk_address(&to, net));
    }
    Ok(())
}

/// `token send`: `--amount` units of the holding `--tokens` to `--to`, the rest back to its owner, who signs.
pub fn send_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["tokens", "amount", "to"])?;
    let mut node = connect(a)?;
    let tokens = tokens_of(a, "tokens", &mut node, net)?;
    let amount = crate::cmds::int(a, "amount")?;
    let to = crate::keys::party(a.need("to")?, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let owner = tokens.s.owner;
    if tokens.s.scheme == kpf_protocol::kob::SCHEME_P2PK && !keys.has(&owner) {
        return Err(format!("REFUSED: the holding's owner signs its send ({}): its key is not given (--key FILE, or the funder's)", p2pk_address(&owner, net)));
    }
    let (b, states) = tkb::token_send(&tokens, amount, to, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(|x| format!("REFUSED: {x}"))?;
    let left = tokens.s.amount - amount;
    println!("{amount} units of the holding go to {}{}", p2pk_address(&to, net), if left > 0 { format!(", the {left} left back to its owner {}", p2pk_address(&owner, net)) } else { String::new() });
    let sg = b.sign(&keys).map_err(e)?;
    let made: Vec<Made> = states.iter().enumerate().map(|(i, s)| Made::Tokens(i, s.clone())).collect();
    for (p, s) in sent(a, "token send", &sg, net, &mut node, &[0; 32], &made)?.iter().zip(&states) {
        println!("the holding of {} units of {}: {p}", s.amount, p2pk_address(&s.owner, net));
    }
    Ok(())
}

/// Whether `x` may take a token leg at the command line: a position of both margins, one to five legs, no holding fee.
pub fn takes_token(x: &Bilateral) -> bool {
    !x.legs.is_empty() && x.legs.len() <= 5 && !x.has_fee() && !x.flagged()
}
