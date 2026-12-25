//! The Indexer of a bilateral registry (docs/LIVE-36.md, "Corrected after the first part" and "Live run 36, second
//! part"; docs/DESIGN-STEP3-OFFERED.md, part B's departure A1): `registry sync --dir DIR --lib GENESIS-tx.json
//! --registry REGISTRY-tx.json [--market M.json ...]` of a library of the 86 scripts (83 before O3b, 79 before O3a, 78 before the review line's sort's out was joined, 74 before O2, 67 before O1, 66 before the hand-over of T3, 64 before T3, 61 before T2, 56 before token collateral, 55 before build LEGS; the review line's own of 62 or 57; one book a market; or, written before it, 60 or 59; before 8 December 2026, 124, 122, 121, 119, 113, 94, 93, 92 or 89) and its registry of
//! bilateral anchors (tag 28). The folder holds the files of the copies of the library's scripts that stand
//! (`DIR/scripts/`), of the registry's anchors, and of the bilateral objects under the registry it rebuilt from the
//! chain; what was spent goes to `DIR/spent/`, and what stands no more and whose spender is older than the reader's
//! place to `DIR/gone/`. The matches it reads are trades (`DIR/trades.jsonl`, which `market candles` draws).
//!
//! The reading is through the node's covenant index (`follow.rs`; decisions 128 to 136; the store in `DIR/place.json`,
//! with where every copy and anchor stood at the last reading): one listing of the outputs under the library's id and
//! the registry's (`Node::under`: the copies, the anchors and every object of the registry, each with its landing);
//! what a reorganization took out undone first (an input of a transaction read stands again: a file written goes to
//! `DIR/undone/`, one spent comes back from `spent/`, a trade's line is taken out); where nothing moved, no transaction
//! is fetched; else the transactions that moved the copies and anchors are walked back from where they stand to where
//! they stood, each asked by its landing (`Node::accepted_at`), and read in the chain's order, what each did kept for
//! an hour. Every operation of the family spends a copy of one of the library's scripts, so the copies' walk reaches
//! each, the objects written and spent between two readings among them.
//!
//! What the listing shows and the walk did not read is owed (`follow::Place`): a copy whose transaction no chain block
//! of its landing gives yet (the virtual block accepted it) is read on in a round soon; an object that stands no more and
//! whose spender is not read is owed while that spender may be ahead, and goes to `gone/` only where nothing is ahead
//! for `follow::OWED_ROUNDS` readings. What the folder owes is said every reading (`OWED:`), and a loop that keeps the
//! folder says it every round.
//!
//! What a transaction made is rebuilt and held to its output's script (`hash_spk`), never believed: from the arguments
//! its copies showed and the folder's objects it spent (`bwatch::candidates`), or from its arguments alone where they
//! show the whole object (an order or a note placed through an anchor, a match). An output under the registry's id that
//! nothing rebuilds is said every reading while it stands, and no file is written of it. An order placed shows its
//! terms' hash alone: its file gets its terms (`template`) where terms learnt from a match, or a market given (its one book) at
//! a dispute period and a bond rate known, hash to it; else it is said as of terms not known here.
//!
//! A match is rebuilt at its two orders' landings (one book a market, docs/DESIGN-ONE-BOOK.md: the one that landed first
//! rests and its fee is written, counted from the later): each order's the DAA score of the chain block that accepted
//! the transaction that wrote it, as the walk reads it, else its file's (which the walk wrote). An order older than the
//! reader's place is searched for, a day on from the other's and a day before it. A match of a side behind shows its fee and
//! clock to its takes. Each side of a match's position is born of its order's seed, which the match's arguments show,
//! and its order's landing; a merge's side takes the birth of the position where that side's time is later, which the
//! folder holds (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH").
//!
//! Options (docs/DESIGN-OPTIONS.md, decisions 49 to 55; `bsync_option.rs`): a series' orders, the option position their
//! match writes and every option object after it, by the same reading; a match and a close at the day are lines of
//! `DIR/options.jsonl`; the series learnt are kept in `DIR/series/`, and the day notes the folder reads or finds listed.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use kaspa_consensus_core::tx::{ScriptPublicKey, Transaction, TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::{anchor_bilateral_hash, BilateralObj, BilateralOffer, BilateralOrder};
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::error::{from_hex, hex32, to_hex};
use kpf_protocol::exit;
use kpf_protocol::network::{p2sh_address, Network};
use kpf_protocol::thin_artifacts as pinned;
use kpf_protocol::thin_build::hash_spk;
use kpf_protocol::thin_read::pushes;
use serde_json::{json, Value};

use crate::args::Args;
use crate::bilateral_cmds::{keep_terms_in, load, terms_kept, terms_tried, unknown_terms_said, write_bilateral, Book, Loaded, Made2};
use crate::bwatch::{candidates, match_found, num, order_landings, spender_of, under_id};
use crate::cmds::{connect, e, network, R};
use crate::files::{outpoint_from, read_json, write_json, ListedUtxo, ObjFile};
use crate::follow::{self, Place, Store};
use crate::node::ChainTx;
use crate::tcmds::{tx_file, N};
use crate::xcmds::{place_file, present, settled_said, Owes};


// (Options, step O1: the option objects under the registry, its series' orders, the matches and closes at the day, and the
// day notes. docs/DESIGN-OPTIONS.md, decisions 49 to 55.)
#[path = "bsync_option.rs"]
mod opt;

/// Whether `--lib` is a library with the fourteen: a genesis that writes a copy of one of them under its id is read as
/// one (and held to the 94, the 93, the 92 or the 89 exactly by `bilateral_lib_check` where it is opened), any other as the
/// 75's; a bare id (`--lib-unchecked`) by its registry, where that is one of bilateral anchors of it.
pub(crate) fn is_bilateral(a: &Args) -> R<bool> {
    let v = a.need("lib")?;
    if v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()) {
        let lib = hex32(v).map_err(e)?;
        return Ok(a.get("registry").and_then(|r| tx_file(r).ok()).is_some_and(|r| tb::bilateral_registry_check(&r, &lib).is_ok()));
    }
    let tx = tx_file(v)?;
    let fourteen: Vec<ScriptPublicKey> = kpf_protocol::bilateral_artifacts::BILATERAL.iter().filter_map(|n| tb::bilateral_script_spk(n).ok()).collect();
    Ok(tx.outputs.iter().any(|o| o.covenant.is_some() && fourteen.contains(&o.script_public_key)))
}

/// The folder of a bilateral registry: the files of its objects that stand (anchors among them), the terms learnt, and
/// the markets given (`--market FILE`).
struct Folder {
    dir: PathBuf,
    lib: [u8; 32],
    id: [u8; 32],
    net: Network,
    items: Vec<(PathBuf, Loaded)>,
    /// The option objects under the registry (`option_cmds`' files).
    opts: Vec<(PathBuf, crate::option_cmds::OLoaded)>,
    /// The token objects under the registry (`token_cmds`' files): a token position from the deposit that made it, its
    /// statements, its vault note (docs/GOAL-COVERAGE.md, H1). Its vault stands under an id of its own.
    toks: Vec<(PathBuf, crate::token_cmds::TLoaded)>,
    terms: Vec<Book>,
    markets: Vec<String>,
}

impl Folder {
    fn open(a: &Args, net: Network) -> R<Folder> {
        let lib = crate::bilateral_cmds::lib_of(a)?;
        let path = a.need("registry")?;
        let id = tb::bilateral_registry_check(&tx_file(path)?, &lib).map_err(|x| format!("{path}: {x}"))?;
        let dir = PathBuf::from(a.need("dir")?);
        for sub in ["spent", "gone", "scripts", "terms", opt::SERIES_DIR] {
            std::fs::create_dir_all(dir.join(sub)).map_err(e)?;
        }
        let markets: Vec<String> = a.all("market").iter().map(|m| m.to_string()).collect();
        for m in &markets {
            crate::ccmds::market_parts(m).map_err(|x| format!("--market {m}: {x}"))?;
        }
        let mut f = Folder { dir, lib, id, net, items: vec![], opts: vec![], toks: vec![], terms: vec![], markets };
        f.reload();
        Ok(f)
    }

    /// Reads the folder again: its bilateral objects of this library under this registry, its option objects, and the
    /// terms it keeps; then gives each order that shows its terms' hash alone its terms, where they are known (`resolve`).
    fn reload(&mut self) {
        self.items.clear();
        self.opts = opt::load(&self.dir, &self.lib, &self.id, self.net);
        self.toks = tokens_in(&self.dir, &self.lib, &self.id, self.net);
        for t in terms_kept(&self.dir) {
            self.learn(t);
        }
        let rid = Hash::from_bytes(self.id);
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&self.dir).map(|rd| rd.flatten().map(|x| x.path()).filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "json")).collect()).unwrap_or_default();
        paths.sort();
        for p in paths {
            let s = p.display().to_string();
            if read_json(&s).ok().and_then(|v| v.get("bilateral").cloned()).is_none() {
                continue;
            }
            let Ok(l) = load(&s, &mut None, self.net) else { continue };
            if l.lib == self.lib && l.f.covenant_id == rid {
                if let Some(t) = l.v.get("template").and_then(Value::as_str).and_then(|h| from_hex(h).ok()).and_then(|b| Book::read(&b).ok()) {
                    self.learn(t);
                }
                self.items.push((p, l));
            }
        }
        self.resolve();
    }

    fn learn(&mut self, t: Book) {
        if !self.terms.contains(&t) {
            self.terms.push(t);
        }
    }

    /// Terms learnt are kept in `DIR/terms/` (an order's file carries its terms where they are known).
    fn keep_terms(&mut self, t: Book) -> R<()> {
        keep_terms_in(&self.dir, &t)?;
        self.learn(t);
        Ok(())
    }

    /// The terms an order that shows its hash alone is tried at: each market given (its one book), at the tool's
    /// dispute period and bond rate and at those of the terms learnt and of the folder's positions.
    fn tried(&self) -> Vec<Book> {
        let pairs: Vec<(i64, i64)> = self.terms.iter().map(|t| (t.terms.dispute_period, t.terms.bond_bps)).chain(self.items.iter().filter_map(|(_, l)| match &l.obj {
            BilateralObj::Position(x) => Some((x.dispute_period, x.bond_bps)),
            _ => None,
        })).collect();
        let markets: Vec<&str> = self.markets.iter().map(String::as_str).collect();
        terms_tried(&markets, &pairs).unwrap_or_default()
    }

    /// The terms of the hash `h`: learnt, or of a market given (then learnt and kept).
    fn terms_of(&mut self, h: &[u8; 32]) -> Option<Book> {
        if let Some(t) = self.terms.iter().find(|t| t.hash() == *h) {
            return Some(*t);
        }
        let t = self.tried().into_iter().find(|t| t.hash() == *h)?;
        let _ = self.keep_terms(t);
        Some(t)
    }

    /// Each order of the folder that shows its terms' hash alone gets its terms where they are known: its file its
    /// `template`, as the placer's own file has it (what `book` and `buy` read).
    fn resolve(&mut self) {
        let tried = self.tried();
        let mut kept = vec![];
        for (p, l) in self.items.iter_mut() {
            let BilateralObj::Order(o) = &l.obj else { continue };
            // (An order of a series' book: its template is the series', which its file keeps.)
            if l.v.get("template").is_some() || opt::is_series_order(l) {
                continue;
            }
            let Some(t) = self.terms.iter().chain(tried.iter()).find(|t| t.hash() == o.tpl).copied() else { continue };
            l.v["template"] = Value::from(to_hex(&t.bytes()));
            if write_json(p, &l.v).is_ok() {
                kept.push(t);
            }
        }
        for t in kept {
            let _ = self.keep_terms(t);
        }
    }

    /// The orders of the folder of terms not known here, said.
    fn unknown(&self) -> Vec<String> {
        self.items.iter().filter_map(|(p, l)| match &l.obj {
            BilateralObj::Order(o) if l.v.get("template").is_none() && !opt::is_series_order(l) => Some(format!("{}: {}", p.display(), unknown_terms_said(o))),
            _ => None,
        }).collect()
    }

    /// What one list asks: the library's scripts, the registry's anchors and the folder's objects; sorted, each once.
    fn addresses(&self) -> Vec<String> {
        let mut v: Vec<String> = tb::bilateral_lib_names().into_iter().filter_map(|n| tb::code_of(n).ok().map(|c| p2sh_address(c, self.net))).collect();
        v.push(p2sh_address(&pinned::kit().object(&self.lib, &anchor_bilateral_hash()), self.net));
        v.extend(self.items.iter().map(|(_, l)| p2sh_address(&l.f.redeem, self.net)));
        v.extend(self.opts.iter().map(|(_, l)| p2sh_address(&l.f.redeem, self.net)));
        v.extend(self.toks.iter().map(|(_, l)| p2sh_address(&l.f.redeem, self.net)));
        v.sort();
        v.dedup();
        v
    }
}

/// The token objects of the folder `dir` of the library `lib` under the registry `rid` (the files with `token`).
fn tokens_in(dir: &Path, lib: &[u8; 32], rid: &[u8; 32], net: Network) -> Vec<(PathBuf, crate::token_cmds::TLoaded)> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir).map(|rd| rd.flatten().map(|x| x.path()).filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "json")).collect()).unwrap_or_default();
    paths.sort();
    paths
        .into_iter()
        .filter_map(|p| {
            let s = p.display().to_string();
            read_json(&s).ok().filter(|v| v.get("token").is_some())?;
            crate::token_cmds::tload(&s, &mut None, net).ok().filter(|l| l.lib == *lib && l.f.covenant_id.as_bytes() == *rid).map(|l| (p, l))
        })
        .collect()
}

/// The token objects of this library that `tx` spent and that are in `DIR/spent/` already, not among the folder's (as
/// `opt::aside`), each with its name there.
fn tokens_aside(f: &Folder, tx: &Transaction) -> Vec<(String, crate::token_cmds::TLoaded)> {
    let ours = |i: &kaspa_consensus_core::tx::TransactionInput| pushes(&i.signature_script).and_then(|p| p.last().cloned()).is_some_and(|r| pinned::kit().read(&r).is_some_and(|(lib, _)| lib == f.lib));
    let ops: Vec<TransactionOutpoint> = tx.inputs.iter().filter(|i| ours(i) && !f.toks.iter().any(|(_, l)| l.f.op == i.previous_outpoint)).map(|i| i.previous_outpoint).collect();
    if ops.is_empty() {
        return vec![];
    }
    tokens_in(&f.dir.join("spent"), &f.lib, &f.id, f.net).into_iter().filter(|(_, l)| ops.contains(&l.f.op)).filter_map(|(p, l)| Some((p.file_name()?.to_str()?.to_string(), l))).collect()
}

/// The vault a deposit of tokens gave birth to and the tokens it owns, of the arguments its copy showed (the token, its
/// extension, the places of the two outputs), each held to its output's script.
fn vault_born(tx: &Transaction, l: &Loaded) -> Vec<crate::token_cmds::Made> {
    let Some((_, p)) = spender_of(tx, &l.f.op).filter(|(n, p)| n.starts_with("KpfBiDepositToken") && p.len() >= 15) else { return vec![] };
    let b32 = |k: usize| <[u8; 32]>::try_from(&p[k][..]).ok();
    let (Some(tl), Some(id), Some(ext), Some(vo), Some(co)) = (kpf_protocol::token::TokenLeg::read(&p[6]), b32(7), b32(11), num(&p[13]), num(&p[14])) else { return vec![] };
    let vault = kpf_protocol::token::VaultLive { rid: l.f.covenant_id.as_bytes(), token: kpf_protocol::backed::TokenOf::reference(id, ext), amount: tl.amount };
    let custody = kpf_protocol::kob::TokenState::covid(tl.amount, Hash::from_bytes(tl.vault), Hash::from_bytes(ext));
    let at = |i: i64, spk: ScriptPublicKey| tx.outputs.get(i as usize).is_some_and(|o| o.script_public_key == spk);
    if at(vo, hash_spk(&l.lib, &vault.hash())) && at(co, custody.spk()) {
        vec![crate::token_cmds::Made::Obj(vo as usize, kpf_protocol::token::TokenObj::Vault(vault)), crate::token_cmds::Made::Tokens(co as usize, custody)]
    } else {
        vec![]
    }
}

/// What the node lists this moment under the library's id and the registry's: the copies of the library's scripts by
/// name, the registry's anchors, where they stand (with each landing: `listed`), and the list (every object of the
/// registry among it).
struct Seen {
    list: Vec<ListedUtxo>,
    copies: Vec<(&'static str, ListedUtxo)>,
    anchors: Vec<ListedUtxo>,
    stand: HashSet<TransactionOutpoint>,
    listed: Vec<(TransactionOutpoint, u64)>,
}

fn look(node: &mut N, f: &Folder) -> R<Seen> {
    let n = node.as_mut().ok_or("--node URL is needed")?;
    let list = n.under(&[f.lib, f.id], &[], None)?;
    let (lib_id, rid) = (Hash::from_bytes(f.lib), Hash::from_bytes(f.id));
    let names: Vec<(&'static str, ScriptPublicKey)> = tb::bilateral_lib_names().into_iter().filter_map(|x| tb::bilateral_script_spk(x).ok().map(|s| (x, s))).collect();
    let anchor = tb::anchor_bilateral_spk(&f.lib);
    let (mut copies, mut anchors, mut stand, mut listed) = (vec![], vec![], HashSet::new(), vec![]);
    for u in &list {
        let Some(spk) = &u.spk else { continue };
        if u.covenant_id == Some(lib_id) {
            if let Some((name, _)) = names.iter().find(|(_, s)| s == spk) {
                copies.push((*name, u.clone()));
                stand.insert(u.op);
                listed.push((u.op, u.daa));
            }
        } else if u.covenant_id == Some(rid) && *spk == anchor {
            anchors.push(u.clone());
            stand.insert(u.op);
            listed.push((u.op, u.daa));
        }
    }
    Ok(Seen { list, copies, anchors, stand, listed })
}

/// Whether the output `index` of `t` is a copy of one of the library's scripts under its id or an anchor under the
/// registry's (what the walk follows, and the place holds).
fn ours_at(f: &Folder, t: &ChainTx, index: u32) -> bool {
    let anchor_spk = tb::anchor_bilateral_spk(&f.lib);
    t.tx.outputs.get(index as usize).is_some_and(|o| {
        let id = o.covenant.map(|c| c.covenant_id.as_bytes());
        (id == Some(f.lib) && tb::bilateral_lib_names().into_iter().any(|x| tb::bilateral_script_spk(x).ok().as_ref() == Some(&o.script_public_key))) || (id == Some(f.id) && o.script_public_key == anchor_spk)
    })
}

/// The transactions that moved the library's copies and the registry's anchors from where they `stood` to where the
/// list shows them (`listed`), each asked by its landing (`follow::walk`): a copy or an anchor at a new outpoint names
/// the transaction that wrote it, and what that one spent of them the one before, by its landing; the walk ends at an
/// outpoint that stood, or at one a transaction the folder applied spent (a conflict: a reorganization). An outpoint is
/// followed past its transaction only where that wrote, at its index, a copy of the library's scripts under its id or
/// an anchor under the registry's.
fn walk(node: &mut N, f: &Folder, st: &Store, stood: &HashSet<TransactionOutpoint>, listed: &[(TransactionOutpoint, u64)], present: u64) -> R<follow::Walk> {
    let n = node.as_mut().ok_or("reading the chain needs --node URL")?;
    let codes: Vec<&[u8]> = tb::bilateral_lib_names().into_iter().filter_map(|x| tb::code_of(x).ok()).collect();
    let anchor_code = pinned::kit().object(&f.lib, &anchor_bilateral_hash());
    let ours = |i: &kaspa_consensus_core::tx::TransactionInput| pushes(&i.signature_script).and_then(|p| p.last().cloned()).is_some_and(|l| codes.iter().any(|c| *c == &l[..]) || l == anchor_code);
    let heads: Vec<(TransactionOutpoint, u64)> = listed.iter().filter(|(o, _)| !stood.contains(o)).copied().collect();
    follow::walk(n, &heads, stood, &st.spent_by(), present, &ours, &|t, i| ours_at(f, t, i))
}

/// The landings a walk read: each transaction's, and each input's (where the node populated it: an order's landing,
/// which a match is built at, among them).
pub(crate) fn landings_of(txs: &[ChainTx]) -> Vec<(TransactionId, u64)> {
    let mut v: Vec<(TransactionId, u64)> = txs.iter().map(|t| (t.tx.id(), t.daa)).collect();
    for t in txs {
        for (i, d) in t.tx.inputs.iter().zip(&t.landed) {
            if let Some(d) = d {
                v.push((i.previous_outpoint.transaction_id, *d));
            }
        }
    }
    v.sort_by_key(|(id, d)| (id.to_string(), *d));
    v.dedup_by_key(|(id, _)| *id);
    v
}

/// An order of a side in the position placed through an anchor, from `KpfOrderPlace.place`'s arguments
/// (`either_build::place_behind_shown`): the terms' hash, the owner, its reserve of nothing, the direction and the ten
/// numbers, the fee the last, then its seed (docs/DESIGN-ONE-BOOK.md, 2; docs/DESIGN-LAYOUT-W3.md, "As built, build
/// BIRTH"). An order that names a reserve is this form's (`bwatch_either::from_args`).
fn order_placed(p: &[Vec<u8>]) -> Option<BilateralOrder> {
    if p.len() < 17 || p[5] != [0u8; 32] {
        return None;
    }
    let n = |j: usize| num(&p[j]);
    Some(BilateralOrder { tpl: <[u8; 32]>::try_from(&p[3][..]).ok()?, owner: <[u8; 32]>::try_from(&p[4][..]).ok()?, direction: n(6)?, left: n(7)?, price: n(8)?, margin: n(9)?, tip: n(10)?, counter_margin: n(11)?, margin_cap: n(12)?, min_fill: n(13)?, expiry: n(14)?, fee: n(15)?, first: 0, seed: <[u8; 8]>::try_from(&p[16][..]).ok()? })
}

/// The fee a unit a day a match wrote (its position the first of `v`): nothing where its leg has none.
fn fee_written_of(v: &[BilateralObj]) -> i64 {
    match v.first() {
        Some(BilateralObj::Position(x)) => x.fee_of(0).map(|f| f.fee).unwrap_or(0),
        Some(BilateralObj::Either(kpf_protocol::either::EitherObj::Position(p))) => p.x.fee_of(0).map(|f| f.fee).unwrap_or(0),
        _ => 0,
    }
}

/// A note placed through an anchor, from `KpfOfferPlaceBilateral.place`'s arguments (`offer_fields`).
fn note_placed(p: &[Vec<u8>]) -> Option<BilateralOffer> {
    if p.len() < 11 {
        return None;
    }
    let n = |j: usize| num(&p[j]);
    Some(BilateralOffer { h: <[u8; 32]>::try_from(&p[3][..]).ok()?, key: <[u8; 32]>::try_from(&p[4][..]).ok()?, side: n(5)?, base: n(6)?, price: n(7)?, gift: n(8)?, to: <[u8; 32]>::try_from(&p[9][..]).ok()?, expiry: n(10)? })
}

/// What one transaction did to the folder: a line for the log where it touched the registry, the objects it made, its
/// outputs under the registry that nothing rebuilt, and the names in `spent/` of the objects it spent that were put
/// there before it was read (`spent_aside`).
#[derive(Default)]
struct Applied {
    line: Option<String>,
    made: Vec<TransactionOutpoint>,
    unread: Vec<TransactionOutpoint>,
    aside: Vec<String>,
}

/// The objects of the folder that `tx` spent and that are no more among its items but in `DIR/spent/`, each with its
/// name there. Live run 37: a folder kept by a participant's loop too (`executor run --dir D --sync-dir D`). The loop
/// reads its own objects before the registry in each round; where it reads the spender first, it moves what was spent to
/// `spent/` and writes what the spender made, and the Indexer then met the transaction with nothing of the folder spent,
/// so it rebuilt nothing. What the transaction spent is read from `spent/` then: only an input whose script is an object
/// of this library, by its file's name and then its whole outpoint.
fn spent_aside(f: &Folder, tx: &kaspa_consensus_core::tx::Transaction) -> Vec<(String, Loaded)> {
    let rid = Hash::from_bytes(f.id);
    let want: Vec<TransactionOutpoint> = tx
        .inputs
        .iter()
        .filter(|i| !f.items.iter().any(|(_, l)| l.f.op == i.previous_outpoint))
        .filter(|i| pushes(&i.signature_script).and_then(|p| p.last().cloned()).is_some_and(|r| pinned::kit().read(&r).is_some_and(|(lib, _)| lib == f.lib)))
        .map(|i| i.previous_outpoint)
        .collect();
    if want.is_empty() {
        return vec![];
    }
    let dir = f.dir.join("spent");
    let mut names: Vec<String> = std::fs::read_dir(&dir).map(|rd| rd.flatten().filter_map(|x| x.file_name().to_str().map(String::from)).filter(|n| n.ends_with(".json")).collect()).unwrap_or_default();
    names.sort();
    let mut out = vec![];
    for op in want {
        let prefix = format!("{}-out{}-", &op.transaction_id.to_string()[..8], op.index);
        for n in names.iter().filter(|n| n.starts_with(&prefix)) {
            let Ok(l) = load(&dir.join(n).display().to_string(), &mut None, f.net) else { continue };
            if l.f.op == op && l.lib == f.lib && l.f.covenant_id == rid {
                out.push((n.clone(), l));
                break;
            }
        }
    }
    out
}

/// One transaction of the chain read into the folder: what it made under the registry, each rebuilt and held to its
/// output's script, written (its landing the chain's); what it spent of the folder to `spent/`; a match a trade.
/// `walked`: the transactions the walk read, each with its landing (a fee match's clock: `bwatch::order_landings`).
fn apply(f: &mut Folder, t: &ChainTx, walked: &[(TransactionId, u64)]) -> R<Applied> {
    use crate::option_cmds::OMade;
    use kpf_protocol::option_stmt::OptionObj;
    use kpf_protocol::options::Series;
    let tx = &t.tx;
    let under = under_id(tx, &Hash::from_bytes(f.id));
    let spent: Vec<usize> = f.items.iter().enumerate().filter(|(_, (_, l))| tx.inputs.iter().any(|i| i.previous_outpoint == l.f.op)).map(|(k, _)| k).collect();
    let aside = spent_aside(f, tx);
    // (The option objects it spent: the folder's, and those a loop that keeps the folder put in `spent/` first.)
    let ospent: Vec<usize> = f.opts.iter().enumerate().filter(|(_, (_, l))| tx.inputs.iter().any(|i| i.previous_outpoint == l.f.op)).map(|(k, _)| k).collect();
    let oaside = opt::aside(f, tx);
    // (The token objects it spent: the folder's, and those a loop put in `spent/` first.)
    let tspent: Vec<usize> = f.toks.iter().enumerate().filter(|(_, (_, l))| tx.inputs.iter().any(|i| i.previous_outpoint == l.f.op)).map(|(k, _)| k).collect();
    let taside = tokens_aside(f, tx);
    if under.is_empty() && spent.is_empty() && aside.is_empty() && ospent.is_empty() && oaside.is_empty() && tspent.is_empty() && taside.is_empty() {
        return Ok(Applied::default());
    }
    // (Options, decisions 49 to 51: what may be made of them, the series this transaction shows (an order's payload, a
    // match's arguments), and the matches of a series' book.)
    let mut ocands: Vec<OptionObj> = vec![];
    // (The token objects of a statement of no price of a token position: the position again, the vault note: decision
    // 187.)
    let mut tcands: Vec<kpf_protocol::token::TokenObj> = vec![];
    let mut shown: Vec<Series> = Series::from_payload(&tx.payload).into_iter().collect();
    let mut omatches: Vec<(Series, i64, i64)> = vec![];
    let mut cands: Vec<BilateralObj> = vec![BilateralObj::Anchor];
    // (A ticket's leg and keeps, where its placement says them: docs/DESIGN-LAYOUT-W3.md, 4.2.)
    crate::exit_cmds::tickets_told_by(&tx.payload);
    let mut names: Vec<&'static str> = vec![];
    let mut matches: Vec<(Book, i64, i64, i64)> = vec![];
    let mut why: Vec<String> = vec![];
    // (What the arguments alone show whole: an order or a note placed, a match.)
    for i in &tx.inputs {
        let Some((name, p)) = spender_of(tx, &i.previous_outpoint) else { continue };
        if !names.contains(&name) {
            names.push(name);
        }
        match name {
            // (One placement of every order of the one book, docs/DESIGN-ONE-BOOK.md: of a side in the position a
            // bilateral order's file; of a side behind this form's. The exposure rule, docs/RESEARCH-RESERVE-EXPOSURE.md:
            // an order behind a reserve shows its terms whole at its placement; they are learnt and kept, so that its file
            // carries them.)
            "KpfOrderPlace" => {
                cands.extend(order_placed(&p).map(BilateralObj::Order));
                if let Some(t) = p.get(3).filter(|b| b.len() != 32).and_then(|b| Book::read(b).ok()) {
                    let _ = f.keep_terms(t);
                }
                let items: Vec<&Loaded> = f.items.iter().map(|(_, l)| l).collect();
                cands.extend(crate::bwatch::either_from_args(name, &p, &i.previous_outpoint, &items));
            }
            "KpfOfferPlaceBilateral" => cands.extend(note_placed(&p).map(BilateralObj::Offer)),
            "KpfOrderMatch" => {
                // (Which order rests, and the clock, are the two orders' landings, as the walk read them, else as the
                // folder's files say (the walk wrote them): docs/DESIGN-ONE-BOOK.md, 3. An order older than the chain
                // read is searched for: docs/DESIGN-SWITCHES.md, B.6, 4.)
                let held: Vec<&Loaded> = f.items.iter().map(|(_, l)| l).collect();
                let known = order_landings(tx, &p, &held, walked);
                match match_found(tx, &p, &f.lib, known).filter(|(_, v)| !cands.contains(&v[0])) {
                    Some((tpl, v)) => {
                        matches.push((tpl, num(&p[8]).unwrap_or(0), num(&p[9]).unwrap_or(0), fee_written_of(&v)));
                        cands.extend(v);
                    }
                    None if known.iter().all(|k| k.is_none()) => why.push("a match whose two orders' landings are not known: its clock and its sides' times (the later landing, docs/DESIGN-EXIT-ONE.md 2.2) are not read, and its position is not judged (docs/DESIGN-SWITCHES.md, B.6)".into()),
                    None => {}
                }
            }
            // (A match of a series' book, at its two orders' landings as the futures match is read: decision 50.)
            "KpfOrderMatchOption" => {
                let held: Vec<&Loaded> = f.items.iter().map(|(_, l)| l).chain(aside.iter().map(|(_, l)| l)).collect();
                let known = order_landings(tx, &p, &held, walked);
                match crate::bwatch::option_match_made(tx, &p, &f.lib, known) {
                    // (Its copy names both orders' inputs: read once.)
                    Some((_, pos, _)) if ocands.contains(&OptionObj::Position(pos.clone())) => {}
                    Some((s, pos, rests)) => {
                        omatches.push((s, num(&p[8]).unwrap_or(0), num(&p[9]).unwrap_or(0)));
                        ocands.push(OptionObj::Position(pos));
                        cands.extend(rests.into_iter().map(BilateralObj::Order));
                        shown.push(s);
                    }
                    None if known.iter().all(|k| k.is_none()) => why.push("a match of a series' book whose two orders' landings are not known: its position is not rebuilt (docs/DESIGN-OPTIONS.md, decision 50)".into()),
                    None => why.push("a match of a series' book that no position rebuilt at its orders' landings fits (docs/DESIGN-OPTIONS.md, decision 50)".into()),
                }
            }
            // (Step O3c, decision 115: a match of a series' book naming a reserve, O3a's `match` (the holder behind) and
            // O3b's `write` (the writer behind, its reserve as its take shows it), at its two orders' landings.)
            "KpfOrderMatchBehindOption" => {
                let held: Vec<&Loaded> = f.items.iter().map(|(_, l)| l).chain(aside.iter().map(|(_, l)| l)).collect();
                let known = order_landings(tx, &p, &held, walked);
                match crate::bwatch::option_behind_made(tx, &p, &f.lib, known) {
                    // (Its copy names both orders' inputs: read once.)
                    Some(m) if ocands.contains(&OptionObj::Position(m.position.clone())) => {}
                    Some(m) => {
                        omatches.push((m.series, m.n, m.x));
                        ocands.push(OptionObj::Position(m.position));
                        cands.extend(m.objs);
                        shown.push(m.series);
                    }
                    None if known.iter().all(|k| k.is_none()) => why.push("a match of a series' book naming a reserve whose two orders' landings are not known: its position is not rebuilt (docs/DESIGN-OPTIONS.md, decision 115)".into()),
                    None => why.push("a match of a series' book naming a reserve that no position rebuilt at its orders' landings fits (docs/DESIGN-OPTIONS.md, decision 115)".into()),
                }
            }
            // (A firm end of an order naming a reserve shows that reserve and writes it again as it was.)
            "KpfOrderEndBehind" => {
                let held = f.items.iter().map(|(_, l)| l).chain(aside.iter().map(|(_, l)| l));
                cands.extend(held.filter(|l| matches!(l.obj, BilateralObj::Either(kpf_protocol::either::EitherObj::Reserve { .. })) && tx.inputs.iter().any(|i| i.previous_outpoint == l.f.op)).map(|l| l.obj.clone()));
            }
            // (Its fee and clock are the ones its takes show.)
            "KpfOrderMatchBehind" => {
                let held: Vec<&Loaded> = f.items.iter().map(|(_, l)| l).collect();
                let known = order_landings(tx, &p, &held, walked);
                if let Some((tpl, v)) = crate::bwatch::either_match_in(tx, &p, &f.lib, known).filter(|(_, v)| !cands.contains(&v[0])) {
                    matches.push((tpl, num(&p[10]).unwrap_or(0), num(&p[11]).unwrap_or(0), fee_written_of(&v)));
                    cands.extend(v);
                }
            }
            // (A reserve on either side: what its copies show whole by their arguments.)
            n => {
                let items: Vec<&Loaded> = f.items.iter().map(|(_, l)| l).collect();
                cands.extend(crate::bwatch::either_from_args(n, &p, &i.previous_outpoint, &items));
            }
        }
    }
    // (Decision 187: a statement of no price of a token position, of which the folder keeps no file, rebuilt from its state
    // transaction alone.)
    cands.extend(crate::nprice_cmds::stated_token(tx));
    // (What the folder's objects it spent and the arguments of their copies show: those among its items, and those
    // already put in `spent/` by a loop that keeps the same folder, each seen by the others as the loop saw them.)
    let others: Vec<&Loaded> = f.items.iter().map(|(_, l)| l).chain(aside.iter().map(|(_, l)| l)).collect();
    let read: Vec<(PathBuf, &Loaded)> = spent.iter().map(|k| (f.items[*k].0.clone(), &f.items[*k].1)).chain(aside.iter().map(|(n, l)| (f.dir.join("spent").join(n), l))).collect();
    // (Review IR25-2: each under `unpanicked`: a number of a peer's object the model does not count leaves what it made
    // unread, said in the line, and the object goes to `spent/` as every spent one: never the Indexer stopped on it.)
    for (p, l) in &read {
        // (The committee's silence, docs/DESIGN-SILENCE.md 7.3: a statement of no price of the position, its answer, its
        // void and its fallback close's note.)
        if let Ok((nb, no, nt)) = crate::bwatch::unpanicked(|| crate::nprice_cmds::sync_candidates(tx, &l.v, l.f.amount, l.f.daa)) {
            cands.extend(nb);
            ocands.extend(no);
            tcands.extend(nt);
        }
        match crate::bwatch::unpanicked(|| candidates(tx, l, &others, walked)) {
            Ok(Ok((_, v))) => cands.extend(v),
            Ok(Err(x)) => why.push(format!("{}: {x}", p.display())),
            Err(x) => why.push(format!("{}: reading what it made panicked ({x})", p.display())),
        }
    }
    // (Token positions, docs/GOAL-COVERAGE.md, H1: one a deposit made of a position of the folder, and what followed each,
    // read as the loop reads it; the vault and its tokens, born under ids of their own, written beside it.)
    let mut born: Vec<crate::token_cmds::Made> = vec![];
    for (p, l) in &read {
        if let Ok(Some((_, o))) = crate::bwatch::unpanicked(|| crate::bwatch::token_deposited(tx, l)) {
            born.extend(vault_born(tx, l));
            tcands.push(o);
        } else if matches!(spender_of(tx, &l.f.op), Some((n, _)) if n.starts_with("KpfBiDepositToken")) {
            why.push(format!("{}: its deposit of tokens does not rebuild", p.display()));
        }
    }
    let tread: Vec<(PathBuf, &crate::token_cmds::TLoaded)> = tspent.iter().map(|k| (f.toks[*k].0.clone(), &f.toks[*k].1)).chain(taside.iter().map(|(n, l)| (f.dir.join("spent").join(n), l))).collect();
    for (p, l) in &tread {
        if let Ok((nb, no, nt)) = crate::bwatch::unpanicked(|| crate::nprice_cmds::sync_candidates(tx, &l.v, l.f.amount, l.f.daa)) {
            cands.extend(nb);
            ocands.extend(no);
            tcands.extend(nt);
        }
        match crate::bwatch::unpanicked(|| (crate::bwatch::token_made(tx, l), crate::bwatch::token_beside(tx, l))) {
            Ok((made, beside)) => {
                cands.extend(beside.into_iter().map(|(_, o)| o));
                match made {
                    Ok(v) => tcands.extend(v.into_iter().map(|(_, o)| o)),
                    Err(x) => why.push(format!("{}: {x}", p.display())),
                }
            }
            Err(x) => why.push(format!("{}: reading what it made panicked ({x})", p.display())),
        }
    }
    // (Decision 186: the Indexer's line of each statement of no price it spent, its answer, fallback close or void.)
    let ended: Vec<Value> = read.iter().filter_map(|(_, l)| if let BilateralObj::NoPrice(no) = &l.obj { crate::nprice_cmds::ended_line(t, l, no) } else { None }).collect();
    // (The option objects it spent: what each may have made, read as the loop reads it (`bwatch::option_candidates`); the
    // day note an answer of an ended price read (decision 53); an apply that may end a position (decision 52).)
    let oread: Vec<(PathBuf, &crate::option_cmds::OLoaded)> = ospent.iter().map(|k| (f.opts[*k].0.clone(), &f.opts[*k].1)).chain(oaside.iter().map(|(n, l)| (f.dir.join("spent").join(n), l))).collect();
    let mut notes: Vec<(usize, kpf_protocol::committee::DayNote)> = vec![];
    let mut ends: Vec<OptionObj> = vec![];
    // (Decision 121: the note an end of an option position behind a reserve wrote to it, as the loop writes it.)
    let mut beside: Vec<(usize, OMade)> = vec![];
    // (As the bilateral objects', review IR25-2 joined to O1: each under `unpanicked`.)
    for (p, l) in &oread {
        if let Ok((nb, no, nt)) = crate::bwatch::unpanicked(|| crate::nprice_cmds::sync_candidates(tx, &l.v, l.f.amount, l.f.daa)) {
            cands.extend(nb);
            ocands.extend(no);
            tcands.extend(nt);
        }
        if let Ok(b) = crate::bwatch::unpanicked(|| crate::bwatch::option_beside(tx, l)) {
            beside.extend(b);
        }
        let read = match crate::bwatch::unpanicked(|| crate::bwatch::option_candidates(tx, l)) {
            Ok(r) => r,
            Err(x) => {
                why.push(format!("{}: reading what it made panicked ({x})", p.display()));
                continue;
            }
        };
        match read {
            Ok((name, v)) => {
                ocands.extend(v);
                if name == "KpfStmtApply" {
                    ends.push(l.obj.clone());
                }
                if name == "KpfBiAnswerPriceOption" {
                    if let Some((_, args)) = spender_of(tx, &l.f.op) {
                        notes.extend(crate::bwatch::option_note_read(tx, &args, &l.obj).filter(|n| !notes.contains(n)));
                    }
                }
            }
            Err(x) => why.push(format!("{}: {x}", p.display())),
        }
    }
    let mut made: Vec<(usize, BilateralObj)> = vec![];
    let mut omade: Vec<(usize, OptionObj)> = vec![];
    let mut tmade: Vec<crate::token_cmds::Made> = vec![];
    let mut unread: Vec<usize> = vec![];
    for i in &under {
        let spk = &tx.outputs[*i].script_public_key;
        if let Some(c) = cands.iter().find(|c| *spk == hash_spk(&f.lib, &c.hash())) {
            made.push((*i, c.clone()));
        } else if let Some(c) = ocands.iter().find(|c| *spk == hash_spk(&f.lib, &c.hash())) {
            omade.push((*i, c.clone()));
        } else if let Some(c) = tcands.iter().find(|c| *spk == hash_spk(&f.lib, &c.hash())) {
            tmade.push(crate::token_cmds::Made::Obj(*i, c.clone()));
        } else if !beside.iter().any(|(k, _)| k == i) {
            unread.push(*i);
        }
    }
    for (tpl, _, _, _) in &matches {
        f.keep_terms(*tpl)?;
    }
    for s in &shown {
        opt::keep_series(&f.dir, s)?;
    }
    // (An order of a series' book, placed or what rests of one, written as `order place --series` writes it, with its
    // series: one this transaction shows, else one the folder learnt.)
    let mut kept: Option<Vec<Series>> = None;
    let mut m2: Vec<Made2> = vec![];
    let mut o2: Vec<OMade> = vec![];
    for (i, o) in &made {
        if let BilateralObj::Order(x) = o {
            let s = shown.iter().find(|s| s.hash() == x.tpl).copied().or_else(|| kept.get_or_insert_with(|| opt::series_kept(&f.dir)).iter().find(|s| s.hash() == x.tpl).copied());
            if let Some(s) = s {
                o2.push(OMade::Order(*i, *x, s));
                continue;
            }
        }
        // (Step O3c, decision 115: a series' order naming a reserve, placed (its payload the series) or what rests of
        // one, written as `order place --series --reserve` writes it, with its series.)
        if let BilateralObj::Either(kpf_protocol::either::EitherObj::Order(x)) = o {
            let s = shown.iter().find(|s| s.hash() == x.tpl).copied().or_else(|| kept.get_or_insert_with(|| opt::series_kept(&f.dir)).iter().find(|s| s.hash() == x.tpl).copied());
            if let Some(s) = s {
                o2.push(OMade::Either(*i, kpf_protocol::either::EitherObj::Order(*x), Some(s)));
                continue;
            }
        }
        let terms = match o {
            BilateralObj::Order(x) => f.terms_of(&x.tpl),
            BilateralObj::Either(kpf_protocol::either::EitherObj::Order(x)) => f.terms_of(&x.tpl),
            _ => None,
        };
        m2.push(Made2::Obj(*i, o.clone(), terms));
    }
    o2.extend(omade.iter().map(|(i, o)| OMade::Obj(*i, o.clone())));
    o2.extend(beside.into_iter().map(|(_, m)| m));
    let mut paths = write_bilateral(tx, &m2, &f.lib, f.net, &f.dir)?;
    if !o2.is_empty() {
        paths.extend(crate::option_cmds::write_made(tx, &o2, &f.lib, f.net, &f.dir)?);
    }
    // (A token position's file again and the vault note, as the token commands write them: decision 187.)
    if tmade.iter().any(|m| matches!(m, crate::token_cmds::Made::Obj(_, kpf_protocol::token::TokenObj::Position(_)))) {
        tmade.append(&mut born);
    }
    if !tmade.is_empty() {
        paths.extend(crate::token_cmds::write_made(tx, &tmade, &f.lib, f.net, &f.dir)?);
    }
    // (The landing is the chain's: the DAA score of the block that accepted it.)
    for p in &paths {
        if let Ok(mut v) = read_json(p) {
            v["daa"] = json!(t.daa);
            write_json(Path::new(p), &v)?;
        }
    }
    let mut ks = spent.clone();
    ks.sort_unstable();
    for k in ks.into_iter().rev() {
        let (p, _) = f.items.remove(k);
        if let Some(name) = p.file_name() {
            let _ = std::fs::rename(&p, f.dir.join("spent").join(name));
        }
    }
    let mut ks = ospent.clone();
    ks.sort_unstable();
    for k in ks.into_iter().rev() {
        let (p, _) = f.opts.remove(k);
        if let Some(name) = p.file_name() {
            let _ = std::fs::rename(&p, f.dir.join("spent").join(name));
        }
    }
    let mut ks = tspent.clone();
    ks.sort_unstable();
    for k in ks.into_iter().rev() {
        let (p, _) = f.toks.remove(k);
        if let Some(name) = p.file_name() {
            let _ = std::fs::rename(&p, f.dir.join("spent").join(name));
        }
    }
    let mut out = Applied::default();
    for p in &paths {
        if let Ok(l) = load(p, &mut None, f.net) {
            out.made.push(l.f.op);
            f.items.retain(|(_, x)| x.f.op != l.f.op);
            f.items.push((PathBuf::from(p), l));
        } else if let Ok(l) = crate::option_cmds::oload(p, &mut None, f.net) {
            out.made.push(l.f.op);
            f.opts.retain(|(_, x)| x.f.op != l.f.op);
            f.opts.push((PathBuf::from(p), l));
        } else if let Ok(l) = crate::token_cmds::tload(p, &mut None, f.net) {
            if l.f.covenant_id.as_bytes() == f.id {
                out.made.push(l.f.op);
                f.toks.retain(|(_, x)| x.f.op != l.f.op);
                f.toks.push((PathBuf::from(p), l));
            }
        }
    }
    // (The day note an answer read, written again at its output: its file, the one of the output it spent to `spent/`.)
    let mut noted = 0;
    for (at, note) in &notes {
        opt::note_kept(f, t, *at, note)?;
        noted += 1;
    }
    // (A match of a series' book is an option trade: decision 51.)
    if omade.iter().any(|(_, o)| matches!(o, OptionObj::Position(_))) {
        for (s, n, x) in &omatches {
            opt::line(&f.dir, &opt::match_line(t, s, *n, *x))?;
        }
    }
    // (An apply that wrote nothing under the registry ended its statement's position: a close at the day a line of
    // each option leg at its price, decision 52.)
    if omade.is_empty() && unread.is_empty() {
        for o in &ends {
            for l in opt::close_lines(t, o) {
                opt::line(&f.dir, &l)?;
            }
        }
    }
    // (A match is a trade, at its price, of its units: of each position it made.)
    for (tpl, units, price, fee) in &matches {
        let one_leg = |x: &kpf_protocol::bilateral::Bilateral| x.legs.len() == 1 && x.legs[0].market == tpl.terms.market;
        if made.iter().any(|(_, o)| matches!(o, BilateralObj::Position(x) if one_leg(x)) || matches!(o, BilateralObj::Either(kpf_protocol::either::EitherObj::Position(p)) if one_leg(&p.x))) {
            use std::io::Write;
            let line = json!({ "daa": t.daa, "txid": tx.id().to_string(), "market": to_hex(&tpl.terms.market), "price": price.to_string(), "units": units, "scale": tpl.terms.scale, "fee": fee, "side": "match", "kind": "match" });
            let mut file = std::fs::OpenOptions::new().create(true).append(true).open(f.dir.join("trades.jsonl")).map_err(e)?;
            writeln!(file, "{line}").map_err(e)?;
        }
    }
    // (The committee's silence, decision 186: a line of each statement of no price it made, and of each it spent, its
    // answer, its fallback close or its void, in `DIR/silence.jsonl`, which `market candles` and the page read.)
    let mut said: Vec<Value> = made.iter().filter_map(|(_, o)| if let BilateralObj::NoPrice(no) = o { Some(crate::nprice_cmds::stated_line(t, no)) } else { None }).collect();
    said.extend(ended);
    for v in &said {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(f.dir.join(follow::SILENCE)).map_err(e)?;
        writeln!(file, "{v}").map_err(e)?;
    }
    let mut kinds: Vec<&str> = made.iter().map(|(i, o)| if o2.iter().any(|m| matches!(m, OMade::Order(j, ..) | OMade::Either(j, _, Some(_)) if j == i)) { "series order" } else { kind_said(o) }).collect();
    kinds.extend(omade.iter().map(|(_, o)| o.kind()));
    kinds.extend(tmade.iter().filter_map(|m| if let crate::token_cmds::Made::Obj(_, o) = m { Some(o.kind()) } else { None }));
    kinds.extend(std::iter::repeat_n("day note", noted));
    let mut line = format!("  {} {}: made [{}]", &tx.id().to_string()[..8], names.join(" + "), kinds.join(", "));
    if !unread.is_empty() {
        line.push_str(&format!("; NOT rebuilt: output(s) {unread:?} under the registry (whoever holds their files has them{})", if why.is_empty() { String::new() } else { format!("; {}", why.join("; ")) }));
    }
    out.line = Some(line);
    out.unread = unread.iter().map(|i| TransactionOutpoint { transaction_id: tx.id(), index: *i as u32 }).collect();
    out.aside = aside.into_iter().map(|(n, _)| n).chain(oaside.into_iter().map(|(n, _)| n)).chain(taside.into_iter().map(|(n, _)| n)).collect();
    Ok(out)
}

/// The tickets of the folder told from its offered sides (docs/DESIGN-EXIT-ONE.md 2.1, 4.3; "As built, the exit's
/// leftovers"): each with its side and key, its levels and where each fires, its time, its fee and its coins, and
/// whether it is LIVE (its key and its side's bytes `hu` are those of a position of the folder now), LIVE UNDER A
/// STATEMENT (those of the position a standing statement or a disputed point binds, which comes back where that
/// statement does not stand: review IR14-3) or DEAD (of no position of the folder: its side changed, its position
/// ended, or a twin's). The lines, and how many are live (under a statement or not) and dead.
fn tickets_said(f: &Folder) -> (Vec<String>, Vec<Value>, usize, usize) {
    use crate::exit_cmds::{pos_of, Pos};
    let positions: Vec<(&PathBuf, Pos)> = f.items.iter().filter_map(|(p, l)| pos_of(&l.obj).map(|x| (p, x))).collect();
    let bound: Vec<(&PathBuf, Pos)> = f
        .items
        .iter()
        .filter_map(|(p, l)| match &l.obj {
            BilateralObj::Statement { on, .. } | BilateralObj::Pointed { on, .. } => Some((p, Pos::Two(on.clone()))),
            BilateralObj::Either(kpf_protocol::either::EitherObj::Statement { on, .. } | kpf_protocol::either::EitherObj::Pointed { on, .. }) => Some((p, Pos::Either(on.clone()))),
            _ => None,
        })
        .collect();
    let (mut lines, mut listed, mut live, mut dead) = (vec![], vec![], 0, 0);
    let kas = |v: i64| crate::args::fmt_kas(v as i128);
    for (p, l) in &f.items {
        let BilateralObj::Offer(o) = &l.obj else { continue };
        let Some(n) = crate::exit_cmds::note_of(o) else { continue };
        // (On a position of options, or with a token leg, of both margins: docs/GOAL-COVERAGE.md, H1.)
        let marked = f.opts.iter().find_map(|(q, l)| match &l.obj {
            kpf_protocol::option_stmt::OptionObj::Position(p) => n.on_option(p).map(|_| (q, true)),
            o => (o.frozen().is_none() && n.on_option(o.position()).is_some()).then_some((q, false)),
        }).or_else(|| f.toks.iter().find_map(|(q, l)| match &l.obj {
            kpf_protocol::token::TokenObj::Position(t) if !t.on_249() => n.on_183(&t.x).map(|_| (q, true)),
            kpf_protocol::token::TokenObj::Statement { on: t, .. } | kpf_protocol::token::TokenObj::Pointed { on: t, .. } if !t.on_249() => n.on_183(&t.x).map(|_| (q, false)),
            _ => None,
        }));
        let on = positions.iter().find(|(_, x)| x.holds(&n)).map(|(q, x)| (q, x, false)).or_else(|| bound.iter().find(|(_, x)| x.holds(&n)).map(|(q, x)| (q, x, true)));
        let g = on.map(|(_, x, _)| x.x().t.g_bps);
        let (lf, hf) = g.map(|g| exit::fills_at(n.lo, n.hi, g)).unwrap_or((None, None));
        let level = |v: i64, f: Option<i64>, word: &str| if v > 0 { format!("{word} level {} KAS{}", kas(v), f.map(|f| format!(" (fires at a stated price {} {} KAS)", if word == "low" { "at or below" } else { "at or above" }, kas(f))).unwrap_or_default()) } else { format!("no {word} level") };
        let name = |q: &PathBuf| q.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        listed.push(json!({
            "file": name(p),
            "side": if n.side == kpf_protocol::cross::SIDE_A { "A" } else { "B" },
            "key": to_hex(&n.key),
            "low": n.lo,
            "high": n.hi,
            "low_fires_at": lf,
            "high_fires_at": hf,
            "after": n.after,
            "leg": n.k,
            "low_keeps": n.keep_lo,
            "high_keeps": n.keep_hi,
            "fee": n.fee,
            "coins": l.f.amount,
            "expiry": n.expiry,
            "state": match on.map(|(q, _, s)| (*q, (), s)).or(marked.map(|(q, live)| (q, (), !live))) { Some((_, _, false)) => "live", Some((_, _, true)) => "live under a statement", None => "dead" },
            "on": on.map(|(q, _, _)| name(q)).or(marked.map(|(q, _)| name(q))),
        }));
        let state = match on.map(|(q, _, s)| (*q, (), s)).or(marked.map(|(q, live)| (q, (), !live))) {
            Some((q, _, false)) => {
                live += 1;
                format!("LIVE on {}", q.display())
            }
            Some((q, _, true)) => {
                live += 1;
                format!("LIVE UNDER A STATEMENT: it fits the position {} binds, which comes back where that statement does not stand (review IR14-3)", q.display())
            }
            None => {
                dead += 1;
                "DEAD: no position of the folder holds its side as it binds it (its side changed, its position ended, or it is of another's); its user's loop spends it".to_string()
            }
        };
        // (Its leg and what each level keeps of it: docs/DESIGN-LAYOUT-W3.md, 4.1.)
        let keeps = |v: i64, keep: i64| if v == 0 { String::new() } else if keep == 0 { ", the whole".to_string() } else { format!(", a part keeping {keep} base units of leg {}", n.k) };
        lines.push(format!(
            "TICKET {}: side {} of {}; leg {}; {}{}; {}{}; {}; its fee {} KAS, paid to whoever executes it when the close or the part is applied; its coins {} KAS, the user's; {}: {state}",
            p.display(),
            if n.side == kpf_protocol::cross::SIDE_A { "A" } else { "B" },
            kpf_protocol::network::p2pk_address(&n.key, f.net),
            n.k,
            level(n.lo, lf, "low"),
            keeps(n.lo, n.keep_lo),
            level(n.hi, hf, "high"),
            keeps(n.hi, n.keep_hi),
            if n.after > 0 { format!("anyone closes at the market from DAA {}", n.after) } else { "no time".to_string() },
            kas(n.fee),
            kas(l.f.amount as i64),
            if n.expiry > 0 { format!("expiry DAA {}", n.expiry) } else { "no expiry (renewed before ninety idle days)".to_string() },
        ));
    }
    (lines, listed, live, dead)
}

/// The Indexer's listing of the folder (docs/DESIGN-EXIT-ONE.md, "As built, the exit's leftovers"): every ticket with
/// its levels, time, fee, coins and state (live, live under a statement, dead), the count of offered sides apart, and
/// every side whose time is a lock; written at each reading, beside the objects' files.
pub(crate) const LISTING: &str = "listing.json";

/// What an object is called in the Indexer's lines: a ticket of the exit (an offer note to the exit's mark,
/// docs/DESIGN-EXIT-ONE.md 2.1) apart from an offered side.
fn kind_said(o: &BilateralObj) -> &'static str {
    match o {
        BilateralObj::Offer(n) if crate::exit_cmds::note_of(n).is_some() => "ticket of the exit",
        o => o.kind(),
    }
}

/// The copies and the anchors as the list shows them, in their files (`DIR/scripts/`, the folder).
fn keep_listed(f: &Folder, seen: &Seen) -> R<()> {
    let file = |u: &ListedUtxo, redeem: Vec<u8>| ObjFile { op: u.op, amount: u.amount, daa: Some(u.daa), covenant_id: u.covenant_id.unwrap_or_default(), redeem }.to_json(f.net);
    let name_of = |u: &ListedUtxo, kind: &str| format!("{}-out{}-{kind}.json", &u.op.transaction_id.to_string()[..8], u.op.index);
    // The copies: one file each, none of a copy that stands no more.
    let scripts = f.dir.join("scripts");
    let want: HashSet<String> = seen.copies.iter().map(|(n, u)| name_of(u, &format!("script-{n}"))).collect();
    for x in std::fs::read_dir(&scripts).map_err(e)?.flatten() {
        if x.file_name().to_str().is_some_and(|n| !want.contains(n)) {
            let _ = std::fs::remove_file(x.path());
        }
    }
    for (n, u) in &seen.copies {
        let p = scripts.join(name_of(u, &format!("script-{n}")));
        if !p.exists() {
            let mut v = file(u, tb::code_of(n).map_err(e)?.to_vec());
            v["kind"] = Value::from("library script");
            v["script"] = Value::from(*n);
            v["library"] = Value::from(to_hex(&f.lib));
            write_json(&p, &v)?;
        }
    }
    // The anchors that stand.
    for u in &seen.anchors {
        if f.items.iter().any(|(_, l)| l.f.op == u.op) {
            continue;
        }
        let mut v = file(u, pinned::kit().object(&f.lib, &anchor_bilateral_hash()));
        v["kind"] = Value::from(BilateralObj::Anchor.kind());
        v["bilateral"] = Value::from(to_hex(&BilateralObj::Anchor.encode()));
        v["library"] = Value::from(to_hex(&f.lib));
        v["state"] = Value::from(format!("{:?}", BilateralObj::Anchor));
        write_json(&f.dir.join(name_of(u, "bilateral-anchor")), &v)?;
    }
    Ok(())
}

/// The objects owed (`DIR/place.json`): each with the DAA it was first owed at and the readings to the present since.
fn owed_in(st: &Store) -> HashMap<TransactionOutpoint, (u64, u32)> {
    st.rest.get("owed").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| Some((outpoint_from(x).ok()?, (x.get("since")?.as_u64()?, x.get("rounds")?.as_u64()? as u32)))).collect()).unwrap_or_default()
}

fn set_owed(st: &mut Store, owed: &HashMap<TransactionOutpoint, (u64, u32)>) {
    let mut v: Vec<(&TransactionOutpoint, &(u64, u32))> = owed.iter().collect();
    v.sort_by_key(|(o, _)| (o.transaction_id.to_string(), o.index));
    if v.is_empty() {
        st.rest.remove("owed");
    } else {
        st.rest.insert("owed".into(), Value::from(v.into_iter().map(|(o, (s, r))| json!({ "txid": o.transaction_id.to_string(), "index": o.index, "since": s, "rounds": r })).collect::<Vec<_>>()));
    }
}

/// The objects of the folder against the list (rules 1 and 3 of docs/LIVE-36.md, "Live run 36, second part"). One the
/// list shows gets its landing (the node's, which a reorganization may have moved). One it does not show, that landed,
/// is owed while its spender may be ahead of the reading: where a copy or an anchor is ahead; and for an object the
/// folder saw standing or made (its spender came after its place), until `follow::OWED_ROUNDS` readings and
/// `follow::AHEAD_DAA` passed with nothing ahead. Else its spender is older than the reader's place: the object goes to
/// `gone/`, and that is said. `made`: what this reading made; `present`: the DAA score of the reading.
fn classify(f: &Folder, seen: &Seen, st: &mut Store, ahead: bool, made: &[TransactionOutpoint], present: u64, owes: &mut Owes) -> R<()> {
    let at: HashMap<TransactionOutpoint, u64> = seen.list.iter().map(|u| (u.op, u.daa)).collect();
    let saw = st.ops("objects");
    let before = owed_in(st);
    let (mut objects, mut owed) = (HashSet::new(), HashMap::new());
    // (The option objects as the others: decision 49.)
    let all: Vec<(&PathBuf, &ObjFile)> = f.items.iter().map(|(p, l)| (p, &l.f)).chain(f.opts.iter().map(|(p, l)| (p, &l.f))).chain(f.toks.iter().map(|(p, l)| (p, &l.f))).collect();
    for (p, of) in all {
        let op = of.op;
        let name = p.display().to_string();
        if let Some(d) = at.get(&op) {
            if of.daa != Some(*d) {
                if let Ok(mut v) = read_json(&name) {
                    v["daa"] = json!(d);
                    write_json(p, &v)?;
                }
            }
            objects.insert(op);
            continue;
        }
        if of.daa.is_none() {
            continue;
        }
        let (since, rounds) = before.get(&op).copied().unwrap_or((present, 0));
        let known = saw.contains(&op) || before.contains_key(&op) || made.contains(&op);
        let verdict = if known {
            let rounds = rounds + 1;
            if !ahead && rounds >= follow::OWED_ROUNDS && present >= since + follow::AHEAD_DAA {
                Err(format!("the folder saw it standing, and {rounds} readings to the present since DAA {since} read no spender of it"))
            } else {
                Ok((since, rounds))
            }
        } else if ahead {
            Ok((since, rounds))
        } else {
            Err("the folder never saw it standing (a file given), and nothing the node lists is ahead of the reading".to_string())
        };
        match verdict {
            Ok((s, r)) => {
                owed.insert(op, (s, r));
                owes.read_on = true;
                owes.keep.push(format!("{name} stands no more (its output {}:{}) and its spender is not read yet (owed since DAA {s}): read on in a round soon", op.transaction_id, op.index));
            }
            Err(why) => {
                if let Some(file) = p.file_name() {
                    let _ = std::fs::rename(p, f.dir.join("gone").join(file));
                }
                owes.once.push(format!("{name} stands no more (its output {}:{}) and its spender is older than the reader's place ({why}): moved to {} (whoever holds the files of what followed has them)", op.transaction_id, op.index, f.dir.join("gone").display()));
            }
        }
    }
    st.set_ops("objects", &objects);
    set_owed(st, &owed);
    Ok(())
}

/// `registry sync` of a bilateral registry, returning the addresses its folder lists now (what a loop that listens watches
/// for it). The present is asked once, the outputs under the library's id and the registry's listed once (`look`),
/// what a reorganization took out undone first (`follow::Store::undo_reorganized`), and the transactions fetched only
/// where a copy or an anchor moved (`walk`), each by its landing. What the list shows and the walk did not read is owed
/// (`follow::Place`); what the folder owes is said, and `xcmds::SYNC_OWES` keeps it for a loop.
pub(crate) fn sync_read(a: &Args) -> R<BTreeSet<String>> {
    for flag in ["market1", "dispute-daa", "bond-bps", "exit-daa", "only"] {
        if a.has(flag) {
            return Err(format!("--{flag} is of a reserve-backed registry's folder: a bilateral registry's folder learns its terms from the matches it reads, and from --market FILE"));
        }
    }
    let net = network(a)?;
    let mut node = connect(a)?;
    if node.is_none() {
        return Err("registry sync reads the chain: give --node URL".into());
    }
    if let Some(from) = a.get("begin-from") {
        crate::xcmds::begin_from(a.need("dir")?, from)?;
    }
    let mut f = Folder::open(a, net)?;
    let daa = present(&mut node)?;
    let path = place_file(&f.dir);
    let before = Store::open(&path).filter(|_| !a.has("from-now"));
    let mut owes = Owes::default();
    let mut unrebuilt: HashSet<TransactionOutpoint> = HashSet::new();
    // (Decision 120: the records of sends a process stopped between their submit and their files, resolved at the node
    // before the folder is listed: their files written where they wait or landed.)
    if !crate::sending::records(&f.dir).is_empty() {
        let landings = before.as_ref().map(Store::landings);
        let n = node.as_mut().ok_or("--node URL is needed")?;
        crate::sending::resolve_all(&f.dir, n, landings.as_ref(), &mut owes.once);
        f.reload();
    }
    let (mut st, seen, place, made) = match before {
        None => {
            let seen = look(&mut node, &f)?;
            println!("the folder's reading of the chain begins this moment (DAA {daa}): what entered the registry before it is known from files only (those of this machine's commands, and those given: put them in {})", f.dir.display());
            let place = Place::at_begin(&seen.listed);
            (Store::begin(&path, daa), seen, place, vec![])
        }
        Some(mut st) => {
            let mut stood = st.ops("stood");
            unrebuilt = st.ops("unrebuilt");
            let seen = look(&mut node, &f)?;
            // (A reorganization: an input of a transaction the folder applied stands again.)
            let listed_all: HashSet<TransactionOutpoint> = seen.list.iter().map(|u| u.op).collect();
            let mut undone = {
                let n = node.as_mut().ok_or("--node URL is needed")?;
                st.undo_reorganized(&f.dir, &mut stood, &listed_all, &HashSet::new(), &mut |a| follow::gone_from(n, a))
            };
            let (mut walked, mut made) = (vec![], vec![]);
            let w = if seen.stand.difference(&stood).next().is_none() && undone.is_empty() {
                println!("nothing moved in the registry since the last reading (every copy of a script and every anchor stands where it stood): no transaction fetched");
                follow::Walk::default()
            } else {
                walk(&mut node, &f, &st, &stood, &seen.listed, daa)?
            };
            // (A reorganization: another transaction spends what one the folder applied spent.)
            {
                let n = node.as_mut().ok_or("--node URL is needed")?;
                undone.extend(st.undo_reorganized(&f.dir, &mut stood, &HashSet::new(), &w.conflicts, &mut |a| follow::gone_from(n, a)));
            }
            if !undone.is_empty() {
                for l in follow::undone_lines(&undone) {
                    println!("{l}");
                }
                let gone: HashSet<String> = undone.iter().map(|x| x.tx.clone()).collect();
                unrebuilt.retain(|o| !gone.contains(&o.transaction_id.to_string()));
                f.reload();
            }
            if !w.txs.is_empty() {
                let mut lines = 0;
                let landed = landings_of(&w.txs);
                for t in &w.txs {
                    let shot = follow::Shot::of(&f.dir);
                    let ap = apply(&mut f, t, &landed)?;
                    if let Some(l) = ap.line {
                        println!("{l}");
                        lines += 1;
                    }
                    let ins: Vec<TransactionOutpoint> = t.tx.inputs.iter().map(|i| i.previous_outpoint).collect();
                    unrebuilt.retain(|o| !ins.contains(o));
                    unrebuilt.extend(ap.unread);
                    made.extend(ap.made);
                    // (What it spent that a loop keeping this folder had put in `spent/` comes back where a
                    // reorganization undoes it, as what the Indexer moved itself does.)
                    let mut act = follow::act_since(&f.dir, &shot, &t.tx, t.daa);
                    for n in ap.aside {
                        if !act.spent.contains(&n) {
                            act.spent.push(n);
                        }
                    }
                    st.record(act);
                    let outs: Vec<TransactionOutpoint> = (0..t.tx.outputs.len() as u32).filter(|j| ours_at(&f, t, *j)).map(|j| TransactionOutpoint { transaction_id: t.tx.id(), index: j }).collect();
                    walked.push((ins, outs));
                }
                println!("read to DAA {daa}: {} transaction(s) of the library asked by their landings, {lines} of this registry", w.asked);
            }
            for (o, _) in w.older.iter().filter(|(o, _)| !seen.stand.contains(o)) {
                owes.once.push(format!("the copy or anchor output {}:{} that a transaction read spent was written by a transaction the node does not give (older than it keeps, or than the folder's first reading): what that one made is known from files only", o.transaction_id, o.index));
            }
            let older: Vec<(TransactionOutpoint, u64)> = w.older.iter().filter(|(o, _)| seen.stand.contains(o)).copied().collect();
            let place = Place::after(&stood, &walked, &seen.listed, &w.ahead, &older);
            (st, seen, place, made)
        }
    };
    if let Some(d) = place.older.iter().map(|(_, d)| *d).max() {
        owes.once.push(format!("{} copy or anchor output(s) the node lists were written by transactions it does not give (the newest landed at DAA {d}): taken as standing; what those transactions made is known from files only", place.older.len()));
    }
    if let Some(s) = place.ahead_said() {
        owes.keep.push(s);
        owes.read_on = true;
    }
    keep_listed(&f, &seen)?;
    classify(&f, &seen, &mut st, !place.ahead.is_empty(), &made, daa, &mut owes)?;
    st.set_ops("stood", &place.stood);
    st.set_ops("unrebuilt", &unrebuilt);
    let mut un: Vec<&TransactionOutpoint> = unrebuilt.iter().collect();
    un.sort_by_key(|o| (o.transaction_id.to_string(), o.index));
    for o in un {
        owes.keep.push(format!("the output {}:{} under the registry was not rebuilt: whoever holds its file has it", o.transaction_id, o.index));
    }
    st.read_at(daa);
    // (Whose folder it is: `partial::in_own_folder`, decision 453 of docs/DESIGN-STAKE-CAP.md.)
    st.rest.insert("library".into(), json!(to_hex(&f.lib)));
    st.rest.insert("registry".into(), json!(to_hex(&f.id)));
    st.save()?;
    f.reload();
    // (The day notes of the days passed that the folder lacks, found on chain as the loop finds them, where the epoch
    // tables they are found by are given: decision 53.)
    if a.has("epoch-table") || a.has("committee") {
        let want = opt::legs_due(&f, daa as i64);
        if let Some(n) = node.as_mut().filter(|_| !want.is_empty()) {
            let home = opt::Home { dir: &f.dir, net, a };
            let mut alarms = vec![];
            crate::bwatch::notes_found_in(&home, n, want, daa as i64, &mut alarms);
            owes.once.extend(alarms);
        }
    }
    for l in &owes.once {
        println!("ALARM: {l}");
    }
    for l in &owes.keep {
        println!("OWED: {l}");
    }
    for l in f.unknown() {
        println!("an order of terms not known here (not on `book`, and `buy` and `sell` pass it over): {l}");
    }
    // (docs/DESIGN-EXIT-ONE.md 4.3, "As built, the exit's leftovers": a ticket told from an offered side, live or dead by
    // its side's bytes; review IR12-1, point 3: a side's time past what a statement of the present writes, a lock.)
    let (lines, listed, live, dead) = tickets_said(&f);
    for l in &lines {
        println!("{l}");
    }
    let mut locked = 0;
    let mut locks: Vec<Value> = vec![];
    for (p, l) in &f.items {
        let x = match &l.obj {
            BilateralObj::Position(x) => x,
            BilateralObj::Either(kpf_protocol::either::EitherObj::Position(e)) => &e.x,
            _ => continue,
        };
        for (side, line) in crate::exit_cmds::locks_of(x, Some(daa as i64)) {
            println!("{}: {line}", p.display());
            locks.push(json!({"file": p.file_name().map(|x| x.to_string_lossy().into_owned()), "side": if side == kpf_protocol::cross::SIDE_A { "A" } else { "B" }, "time": x.time_of(side), "line": line}));
            locked += 1;
        }
    }
    // (The hold, docs/DESIGN-STAKE-CAP.md 5.2: each frozen statement of the folder, its time, F, and when it thaws; and
    // the records of a refuted price the folder keeps.)
    let mut frozen = vec![];
    for (p, l) in &f.items {
        let Some(fr) = l.obj.frozen() else { continue };
        let thaws = l.f.daa.map(|d| fr.thaws_from(d as i64));
        println!("{}: a FROZEN statement of DAA {} (F {} KAS){}", p.display(), fr.st.t0, crate::args::fmt_kas(fr.f as i128), thaws.map(|t| format!(", thaws from DAA {t} unless a record voids it")).unwrap_or_default());
        frozen.push(json!({"file": p.file_name().map(|x| x.to_string_lossy().into_owned()), "t0": fr.st.t0, "kind": fr.st.kind, "stater": to_hex(&fr.st.stater_key), "f": fr.f, "thaws": thaws}));
    }
    let records: Vec<Value> = crate::hold_cmds::records_in(&f.dir).iter().map(|(p, r)| json!({"file": Path::new(p).file_name().map(|x| x.to_string_lossy().into_owned()), "committee": to_hex(&r.s.committee), "market": to_hex(&r.s.market), "first": r.s.first, "end": r.s.end})).collect();
    // (The listing the web page's panel reads, written each reading: the tickets told apart, and the locks.)
    // (And the series learnt and the day notes by market and day: decision 55.)
    write_json(&f.dir.join(LISTING), &json!({"format": "kpf-registry-listing/1", "daa": daa, "offered_sides": f.items.iter().filter(|(_, l)| l.obj.kind() == "offered side").count() - listed.len(), "tickets": listed, "locks": locks, "series": opt::series_listed(&f.dir), "dayNotes": opt::notes_listed(&f.dir), "frozen": frozen, "records": records}))?;
    let count = |k: &str| f.items.iter().filter(|(_, l)| l.obj.kind() == k).count();
    let landed: Vec<Option<u64>> = f.items.iter().map(|(_, l)| l.f.daa).chain(f.opts.iter().map(|(_, l)| l.f.daa)).chain(f.toks.iter().map(|(_, l)| l.f.daa)).collect();
    let (op_n, os_n, oq_n, so_n, se_n, dn_n) = opt::counts(&f);
    // A series' order is of a side in the position or names a reserve (decision 115): each is taken off its own kind's count.
    let so_of = |k: &str| f.items.iter().filter(|(_, l)| opt::is_series_order(l) && l.obj.kind() == k).count();
    let owing = if owes.keep.is_empty() { "it owes nothing".to_string() } else { format!("it OWES {} (said above: read on, `registry sync` again in a moment; a loop that keeps it reads on in a round soon)", owes.keep.len()) };
    println!(
        "{}: the bilateral registry's folder: {} position(s){}, {} order(s), {} statement(s), {} disputed, {} offered side(s), {} ticket(s) of the exit ({live} live, {dead} dead), {} anchor(s); of a reserve on either side {} reserve(s), {} order(s), {} position(s), {} statement(s), {} note(s); of options {} series' order(s) of {} series, {} option position(s), {} option statement(s), {} disputed, {} day note(s); {} token position(s) or statement(s) on one; {}; {} copies of the library's scripts (in {}); {owing}",
        f.dir.display(),
        count("bilateral position"),
        if locked > 0 { format!(" ({locked} side(s) LOCKED, said above)") } else { String::new() },
        count("bilateral order") - so_of("bilateral order"),
        count("bilateral statement"),
        count("disputed bilateral statement"),
        count("offered side") - live - dead,
        live + dead,
        count("bilateral anchor"),
        count("either reserve"),
        count("either order") - so_of("either order"),
        count("either position"),
        count("either statement") + count("either pointed"),
        count("either note"),
        so_n,
        se_n,
        op_n,
        os_n,
        oq_n,
        dn_n,
        f.toks.len(),
        settled_said(&landed, daa),
        seen.copies.len(),
        f.dir.join("scripts").display()
    );
    crate::xcmds::SYNC_OWES.with(|x| *x.borrow_mut() = owes);
    Ok(f.addresses().into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_consensus_core::tx::{CovenantBinding, TransactionOutput};
    use kpf_protocol::thin_build::Payer;
    use kpf_protocol::tx::{KeyUtxo, MIN_FEE_RATE};

    /// (c) of the brief: a genesis of the 89 and one output more under its id is read as a library with the fourteen,
    /// and held to the 89 exactly: refused with the words the 75's check says, at that output; one of the 75 and a
    /// stranger is still the 75's, and refused there.
    #[test]
    fn a_library_of_the_89_is_held_to_the_89_exactly() {
        let key = [0x31u8; 32];
        let funds = [KeyUtxo { outpoint: TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes([7; 32]), index: 0 }, amount: 2_000_000_000_000, daa: 1, key }];
        let (g, _) = tb::bilateral_lib_genesis(1, 1_300_000_000, None, Payer { funds: &funds, change_to: key, rate: MIN_FEE_RATE }).expect("a genesis");
        assert!(tb::bilateral_lib_check(&g.tx).is_ok());
        let mut bad = g.tx.clone();
        let cov = bad.outputs[1].covenant.expect("bound");
        bad.outputs.push(TransactionOutput { value: 1_000, script_public_key: kpf_protocol::tx::p2pk_spk(&key), covenant: Some(CovenantBinding { authorizing_input: cov.authorizing_input, covenant_id: cov.covenant_id }) });
        let dir = std::env::temp_dir().join(format!("kpf-bsync-89-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let file = dir.join("bad-tx.json");
        write_json(&file, &json!({ "transaction": kpf_protocol::tx::rpc_json(&bad) })).expect("written");
        let mut a = Args::default();
        a.set("lib", &file.display().to_string());
        assert!(is_bilateral(&a).expect("read"), "read as a library with the fourteen");
        let err = crate::bilateral_cmds::lib_of(&a).expect_err("refused");
        assert!(err.contains(&format!("REFUSED: output {} under the library's id is not one of the family's scripts", bad.outputs.len() - 1)), "{err}");
        // The 75's and a stranger: not the 89's, and the 75's check refuses it at the stranger.
        let (g75, _) = kpf_protocol::thin_build::lib_genesis_for(1, 900_000_000, None, Payer { funds: &funds, change_to: key, rate: MIN_FEE_RATE }).expect("a genesis");
        let mut bad75 = g75.tx.clone();
        let cov = bad75.outputs[1].covenant.expect("bound");
        bad75.outputs.push(TransactionOutput { value: 1_000, script_public_key: kpf_protocol::tx::p2pk_spk(&key), covenant: Some(cov) });
        write_json(&file, &json!({ "transaction": kpf_protocol::tx::rpc_json(&bad75) })).expect("written");
        assert!(!is_bilateral(&a).expect("read"), "the 75's");
        let err = crate::tcmds::lib_of(&a).expect_err("refused");
        assert!(err.contains(&format!("REFUSED: output {} under the library's id is not one of the family's scripts", bad75.outputs.len() - 1)), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
