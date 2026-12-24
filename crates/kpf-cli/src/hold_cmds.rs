//! The hold of a statement that stands again, at the command line (docs/DESIGN-STAKE-CAP.md 5.2 to 5.5, 10.3; "As
//! built", decisions 227 to 235): `statement freeze`, `statement void-struck` and `statement thaw` of a statement on a
//! position of either live form (183 bytes, or 249 with a side behind its reserve), of futures, of an option or of a
//! token (decision 265: the option and token families' own files, `HeldFile`), and the folder's records of a refuted
//! price (`KpfStruck`), which the loop reads too (`bwatch_hold.rs`, and the option and token loops).

use std::path::Path;

use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::BilateralObj;
use kpf_protocol::committee_build::CObj;
use kpf_protocol::either::EitherObj;
use kpf_protocol::error::to_hex;
use kpf_protocol::hold::{self, Frozen, Struck, VoidShown, W_MAX};
use kpf_protocol::network::{p2pk_address, Network};
use kpf_protocol::oracle_build::{OBuilt, OLive};
use kpf_protocol::thin::Statement;
use kpf_protocol::thin_build::Payer;

use kpf_protocol::option_stmt::OptionObj;
use kpf_protocol::token::TokenObj;

use crate::args::{fmt_kas, Args};
use crate::bilateral_cmds::{kind_word, live, load, opts, script_in, sent, Loaded, Made2};
use crate::cmds::{connect, e, R};
use crate::tcmds::N;
use crate::files::{read_json, ObjFile};
use crate::ocmds::{funding, rate};
use crate::option_cmds::{oload, OLoaded, OMade};
use crate::token_cmds::{tload, Made as TMade, TLoaded};

/// What a void shows of a frozen statement (`hold::void_shown_of` and its twins): the position, the words, the row, the
/// chain before it and the leg.
pub(crate) type Shown = (Vec<u8>, Vec<u8>, usize, [u8; 32], Vec<u8>);

/// The object `s` of the file `f` at the landing `daa`.
fn live_of<T>(f: &ObjFile, s: T, daa: u64) -> OLive<T> {
    OLive { s, value: f.amount, id: (f.covenant_id != Hash::default()).then_some(f.covenant_id), op: f.op, daa }
}

/// The freeze of the statement `st`, the object of the file `f` of any family (`KpfStmtHold.freeze`).
#[allow(clippy::too_many_arguments)]
fn freeze_of(lib: &[u8; 32], f: &ObjFile, st: &Statement, script: &kpf_protocol::thin_build::LibScript, back: [u8; 32], fv: i64, daa: u64, p: Payer) -> R<OBuilt> {
    hold::freeze_tx(lib, &live_of(f, *st, daa), script, back, fv, p).map(|(b, _)| b).map_err(e)
}

/// The void of the hold `fr`, the object of the file `f` of any family, beside `rec` (`KpfStmtHold.void`).
#[allow(clippy::too_many_arguments)]
fn void_of(lib: &[u8; 32], f: &ObjFile, fr: Frozen, script: &kpf_protocol::thin_build::LibScript, rec: &OLive<Struck>, shown: &Shown, daa: u64, p: Payer) -> R<OBuilt> {
    let v = VoidShown { shown: &shown.0, said: &shown.1, i: shown.2, prev: shown.3, leg: &shown.4 };
    hold::void_tx(lib, &live_of(f, fr, daa), script, rec, &v, p).map_err(e)
}

/// The thaw of the hold `fr`, the object of the file `f` of any family (`KpfStmtHold.thaw`).
fn thaw_of(lib: &[u8; 32], f: &ObjFile, fr: Frozen, script: &kpf_protocol::thin_build::LibScript, daa: u64, p: Payer) -> R<OBuilt> {
    hold::thaw_tx(lib, &live_of(f, fr, daa), script, p).map_err(e)
}

/// The first record of `records` that voids the frozen statement `fr`, `shown` what a void of it shows beside a record
/// (its family's `void_shown`).
fn record_by<'a>(fr: &Frozen, records: &'a [(String, OLive<Struck>)], shown: impl Fn(&Struck) -> Option<Shown>) -> Option<(&'a str, &'a OLive<Struck>, Shown)> {
    records.iter().find_map(|(p, r)| {
        let sh = shown(&r.s)?;
        r.s.voids(&fr.st, &sh.4).then_some((p.as_str(), r, sh))
    })
}

/// Decision 265 of docs/DESIGN-STAKE-CAP.md: `record_for` of a frozen option statement.
pub(crate) fn option_record_for<'a>(obj: &OptionObj, records: &'a [(String, OLive<Struck>)]) -> Option<(&'a str, &'a OLive<Struck>, Shown)> {
    record_by(&obj.frozen()?, records, |r| hold::void_shown_option(obj, r))
}

/// Decision 265: `record_for` of a frozen token statement.
pub(crate) fn token_record_for<'a>(obj: &TokenObj, records: &'a [(String, OLive<Struck>)]) -> Option<(&'a str, &'a OLive<Struck>, Shown)> {
    record_by(&obj.frozen()?, records, |r| hold::void_shown_token(obj, r))
}

/// Decision 265: the freeze of the option statement `l`, and the frozen object.
pub(crate) fn option_freeze_built(l: &OLoaded, script: &kpf_protocol::thin_build::LibScript, back: [u8; 32], f: i64, daa: u64, p: Payer) -> R<(OBuilt, OptionObj)> {
    let st = l.obj.stated().ok_or("not an option statement")?;
    Ok((freeze_of(&l.lib, &l.f, st, script, back, f, daa, p)?, OptionObj::Frozen { of: Box::new(l.obj.clone()), back, f }))
}

/// Decision 265: the void of the frozen option statement `l` beside `rec`, and the option position written again (as
/// its statement binds it).
pub(crate) fn option_void_built(l: &OLoaded, script: &kpf_protocol::thin_build::LibScript, rec: &OLive<Struck>, shown: &Shown, daa: u64, p: Payer) -> R<(OBuilt, OptionObj)> {
    let fr = l.obj.frozen().ok_or("not a frozen option statement")?;
    Ok((void_of(&l.lib, &l.f, fr, script, rec, shown, daa, p)?, OptionObj::Position(l.obj.position().clone())))
}

/// Decision 265: the thaw of the frozen option statement `l`, and the statement again.
pub(crate) fn option_thaw_built(l: &OLoaded, script: &kpf_protocol::thin_build::LibScript, daa: u64, p: Payer) -> R<(OBuilt, OptionObj)> {
    let OptionObj::Frozen { of, .. } = &l.obj else { return Err("not a frozen option statement".into()) };
    let fr = l.obj.frozen().ok_or("not a frozen option statement")?;
    Ok((thaw_of(&l.lib, &l.f, fr, script, daa, p)?, thawed_option(of)))
}

/// Decision 265: the freeze of the token statement `l`, and the frozen object.
pub(crate) fn token_freeze_built(l: &TLoaded, script: &kpf_protocol::thin_build::LibScript, back: [u8; 32], f: i64, daa: u64, p: Payer) -> R<(OBuilt, TokenObj)> {
    let st = l.obj.stated().ok_or("not a token statement")?;
    Ok((freeze_of(&l.lib, &l.f, st, script, back, f, daa, p)?, TokenObj::Frozen { of: Box::new(l.obj.clone()), back, f }))
}

/// Decision 265: the void of the frozen token statement `l` beside `rec`, and the token position written again (as its
/// statement binds it, its token leg kept).
pub(crate) fn token_void_built(l: &TLoaded, script: &kpf_protocol::thin_build::LibScript, rec: &OLive<Struck>, shown: &Shown, daa: u64, p: Payer) -> R<(OBuilt, TokenObj)> {
    let TokenObj::Frozen { of, .. } = &l.obj else { return Err("not a frozen token statement".into()) };
    let TokenObj::Statement { on, .. } = of.as_ref() else { return Err("a frozen token statement of no statement".into()) };
    let fr = l.obj.frozen().ok_or("not a frozen token statement")?;
    Ok((void_of(&l.lib, &l.f, fr, script, rec, shown, daa, p)?, TokenObj::Position(on.clone())))
}

/// Decision 265: the thaw of the frozen token statement `l`, and the statement again.
pub(crate) fn token_thaw_built(l: &TLoaded, script: &kpf_protocol::thin_build::LibScript, daa: u64, p: Payer) -> R<(OBuilt, TokenObj)> {
    let TokenObj::Frozen { of, .. } = &l.obj else { return Err("not a frozen token statement".into()) };
    let fr = l.obj.frozen().ok_or("not a frozen token statement")?;
    Ok((thaw_of(&l.lib, &l.f, fr, script, daa, p)?, thawed_token(of)))
}

/// The file of a statement object the hold's commands take (decision 265): of the futures (`bilateral`), of an option
/// (`option`) or of a token (`token`), each read by its family's reader.
enum HeldFile {
    Bi(Loaded),
    Opt(OLoaded),
    Tok(TLoaded),
}

/// An object a hold's command writes, of the family of the file it took.
enum HeldMade {
    Bi(BilateralObj),
    Opt(OptionObj),
    Tok(TokenObj),
}

impl HeldFile {
    fn load(path: &str, node: &mut N, net: Network) -> R<HeldFile> {
        let v = read_json(path)?;
        Ok(if v.get("option").is_some() {
            HeldFile::Opt(oload(path, node, net)?)
        } else if v.get("token").is_some() {
            HeldFile::Tok(tload(path, node, net)?)
        } else {
            HeldFile::Bi(load(path, node, net)?)
        })
    }

    fn f(&self) -> &ObjFile {
        match self {
            HeldFile::Bi(l) => &l.f,
            HeldFile::Opt(l) => &l.f,
            HeldFile::Tok(l) => &l.f,
        }
    }

    fn lib(&self) -> [u8; 32] {
        match self {
            HeldFile::Bi(l) => l.lib,
            HeldFile::Opt(l) => l.lib,
            HeldFile::Tok(l) => l.lib,
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            HeldFile::Bi(l) => l.obj.kind(),
            HeldFile::Opt(l) => l.obj.kind(),
            HeldFile::Tok(l) => l.obj.kind(),
        }
    }

    fn stated(&self) -> Option<&Statement> {
        match self {
            HeldFile::Bi(l) => l.obj.stated(),
            HeldFile::Opt(l) => l.obj.stated(),
            HeldFile::Tok(l) => l.obj.stated(),
        }
    }

    fn frozen(&self) -> Option<Frozen> {
        match self {
            HeldFile::Bi(l) => l.obj.frozen(),
            HeldFile::Opt(l) => l.obj.frozen(),
            HeldFile::Tok(l) => l.obj.frozen(),
        }
    }

    /// The two keys of the position the statement binds.
    fn sides(&self) -> [[u8; 32]; 2] {
        let two = |x: &kpf_protocol::bilateral::Bilateral| [x.a_key, x.b_key];
        match self {
            HeldFile::Bi(l) => match bound_position(&l.obj) {
                Some(BilateralObj::Position(x)) => two(&x),
                Some(BilateralObj::Either(kpf_protocol::either::EitherObj::Position(p))) => two(&p.x),
                _ => [[0; 32]; 2],
            },
            HeldFile::Opt(l) => two(&l.obj.position().x),
            HeldFile::Tok(l) => match &l.obj {
                TokenObj::Statement { on, .. } | TokenObj::Pointed { on, .. } => two(&on.x),
                _ => [[0; 32]; 2],
            },
        }
    }

    fn record_for<'a>(&self, records: &'a [(String, OLive<Struck>)]) -> Option<(&'a str, &'a OLive<Struck>, Shown)> {
        match self {
            HeldFile::Bi(l) => record_for(&l.obj, records),
            HeldFile::Opt(l) => option_record_for(&l.obj, records),
            HeldFile::Tok(l) => token_record_for(&l.obj, records),
        }
    }

    fn freeze(&self, script: &kpf_protocol::thin_build::LibScript, back: [u8; 32], f: i64, daa: u64, p: Payer) -> R<(OBuilt, HeldMade)> {
        Ok(match self {
            HeldFile::Bi(l) => freeze_built(l, script, back, f, daa, p).map(|(b, m)| (b, HeldMade::Bi(m)))?,
            HeldFile::Opt(l) => option_freeze_built(l, script, back, f, daa, p).map(|(b, m)| (b, HeldMade::Opt(m)))?,
            HeldFile::Tok(l) => token_freeze_built(l, script, back, f, daa, p).map(|(b, m)| (b, HeldMade::Tok(m)))?,
        })
    }

    fn void(&self, script: &kpf_protocol::thin_build::LibScript, rec: &OLive<Struck>, shown: &Shown, daa: u64, p: Payer) -> R<(OBuilt, HeldMade)> {
        Ok(match self {
            HeldFile::Bi(l) => void_built(l, script, rec, shown, daa, p).map(|(b, m)| (b, HeldMade::Bi(m)))?,
            HeldFile::Opt(l) => option_void_built(l, script, rec, shown, daa, p).map(|(b, m)| (b, HeldMade::Opt(m)))?,
            HeldFile::Tok(l) => token_void_built(l, script, rec, shown, daa, p).map(|(b, m)| (b, HeldMade::Tok(m)))?,
        })
    }

    fn thaw(&self, script: &kpf_protocol::thin_build::LibScript, daa: u64, p: Payer) -> R<(OBuilt, HeldMade)> {
        Ok(match self {
            HeldFile::Bi(l) => thaw_built(l, script, daa, p).map(|(b, m)| (b, HeldMade::Bi(m)))?,
            HeldFile::Opt(l) => option_thaw_built(l, script, daa, p).map(|(b, m)| (b, HeldMade::Opt(m)))?,
            HeldFile::Tok(l) => token_thaw_built(l, script, daa, p).map(|(b, m)| (b, HeldMade::Tok(m)))?,
        })
    }
}

/// The signed hold `sg` sent, its object written as its family writes its files, the copy beside it.
fn held_sent(a: &Args, title: &str, sg: &kpf_protocol::oracle_build::OSigned, net: Network, node: &mut N, lib: &[u8; 32], made: HeldMade) -> R<()> {
    match made {
        HeldMade::Bi(o) => sent(a, title, sg, net, node, lib, &[Made2::Obj(0, o, None), Made2::Script(1, "KpfStmtHold")]),
        HeldMade::Opt(o) => crate::option_cmds::sent(a, title, sg, net, node, lib, &[OMade::Obj(0, o), OMade::Script(1, "KpfStmtHold")]).map(|_| ()),
        HeldMade::Tok(o) => crate::token_cmds::sent(a, title, sg, net, node, lib, &[TMade::Obj(0, o), TMade::Script(1, "KpfStmtHold")]).map(|_| ()),
    }
}

/// The statement object `of` as it thaws, frozen no more (decision 356 of docs/DESIGN-STAKE-CAP.md).
pub(crate) fn thawed(of: &BilateralObj) -> BilateralObj {
    let mut o = of.clone();
    if let BilateralObj::Statement { st, .. } | BilateralObj::Either(EitherObj::Statement { st, .. }) = &mut o {
        *st = st.thawed();
    }
    o
}

/// `thawed` of an option statement.
pub(crate) fn thawed_option(of: &OptionObj) -> OptionObj {
    let mut o = of.clone();
    if let OptionObj::Statement { st, .. } = &mut o {
        *st = st.thawed();
    }
    o
}

/// `thawed` of a token statement.
pub(crate) fn thawed_token(of: &TokenObj) -> TokenObj {
    let mut o = of.clone();
    if let TokenObj::Statement { st, .. } = &mut o {
        *st = st.thawed();
    }
    o
}

/// The position a statement object binds, as an object of its form: what a void writes again.
pub(crate) fn bound_position(of: &BilateralObj) -> Option<BilateralObj> {
    match of {
        BilateralObj::Statement { on, .. } => Some(BilateralObj::Position(on.clone())),
        BilateralObj::Either(EitherObj::Statement { on, .. }) => Some(BilateralObj::Either(EitherObj::Position(on.clone()))),
        _ => None,
    }
}

/// A record of a refuted price read from its file (`charge settle` writes it, a void writes it again): its
/// committee the covenant id it is under. `None`: not a record's file.
pub(crate) fn record_at(path: &str) -> Option<OLive<Struck>> {
    let f = ObjFile::load(path).ok()?;
    let CObj::Struck(r) = CObj::decode(&f.redeem).ok()? else { return None };
    (f.covenant_id != Hash::default()).then(|| OLive { s: Struck { committee: f.covenant_id.as_bytes(), ..r }, value: f.amount, id: Some(f.covenant_id), op: f.op, daa: f.daa.unwrap_or(0) })
}

/// The records of the folder `dir` (each `*-struck-record.json` that reads as one), the newest file of each record
/// first where it was written again.
pub(crate) fn records_in(dir: &Path) -> Vec<(String, OLive<Struck>)> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut v: Vec<(std::time::SystemTime, String, OLive<Struck>)> = rd
        .flatten()
        .filter(|x| x.file_name().to_str().is_some_and(|n| n.ends_with("struck-record.json")))
        .filter_map(|x| {
            let p = x.path().display().to_string();
            let t = x.metadata().and_then(|m| m.modified()).ok()?;
            record_at(&p).map(|r| (t, p, r))
        })
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().map(|(_, p, r)| (p, r)).collect()
}

/// The first record of `records` that voids the frozen statement object `obj`: of the committee and market of one of
/// its legs, its window holding the statement's time (`Struck::voids`), and what the void shows.
pub(crate) fn record_for<'a>(obj: &BilateralObj, records: &'a [(String, OLive<Struck>)]) -> Option<(&'a str, &'a OLive<Struck>, (Vec<u8>, Vec<u8>, usize, [u8; 32], Vec<u8>))> {
    let fr = obj.frozen()?;
    records.iter().find_map(|(p, r)| {
        let shown = hold::void_shown_of(obj, &r.s)?;
        r.s.voids(&fr.st, &shown.4).then_some((p.as_str(), r, shown))
    })
}

fn stated_of<'a>(l: &'a HeldFile, path: &str) -> R<&'a Statement> {
    l.stated().ok_or_else(|| format!("{path} is an {}, not a statement on a position of either live form (of futures, an option or a token)", l.kind()))
}

/// The freeze of the statement object `l` (`KpfStmtHold.freeze`), F `f` back to `back`: built, and the frozen object.
pub(crate) fn freeze_built(l: &Loaded, script: &kpf_protocol::thin_build::LibScript, back: [u8; 32], f: i64, daa: u64, p: Payer) -> R<(OBuilt, BilateralObj)> {
    let st = l.obj.stated().ok_or("not a statement")?;
    let (b, _) = hold::freeze_tx(&l.lib, &OLive { daa, ..live(l, *st) }, script, back, f, p).map_err(e)?;
    Ok((b, BilateralObj::Frozen { of: Box::new(l.obj.clone()), back, f }))
}

/// The void of the frozen object `l` beside the record `rec` (`KpfStmtHold.void`): built, and the position written
/// again.
pub(crate) fn void_built(l: &Loaded, script: &kpf_protocol::thin_build::LibScript, rec: &OLive<Struck>, shown: &(Vec<u8>, Vec<u8>, usize, [u8; 32], Vec<u8>), daa: u64, p: Payer) -> R<(OBuilt, BilateralObj)> {
    let BilateralObj::Frozen { of, .. } = &l.obj else { return Err("not a frozen statement".into()) };
    let fr = l.obj.frozen().ok_or("not a frozen statement")?;
    let v = VoidShown { shown: &shown.0, said: &shown.1, i: shown.2, prev: shown.3, leg: &shown.4 };
    let b = hold::void_tx(&l.lib, &OLive { daa, ..live(l, fr) }, script, rec, &v, p).map_err(e)?;
    Ok((b, bound_position(of).ok_or("the frozen statement binds no position of either form")?))
}

/// The thaw of the frozen object `l` (`KpfStmtHold.thaw`): built, and the statement again.
pub(crate) fn thaw_built(l: &Loaded, script: &kpf_protocol::thin_build::LibScript, daa: u64, p: Payer) -> R<(OBuilt, BilateralObj)> {
    let BilateralObj::Frozen { of, .. } = &l.obj else { return Err("not a frozen statement".into()) };
    let fr = l.obj.frozen().ok_or("not a frozen statement")?;
    let b = hold::thaw_tx(&l.lib, &OLive { daa, ..live(l, fr) }, script, p).map_err(e)?;
    Ok((b, thawed(of)))
}

/// `statement freeze --statement S.json [--back KEY|HEX|ADDR] [--f KAS]`: anyone freezes a statement that stands again
/// with F, at least its bond (its bond by default); F goes back to `--back` (the funder by default) at a void.
pub fn freeze_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "back", "f", "script", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    let mut node = connect(a)?;
    let path = a.need("statement")?;
    let l = HeldFile::load(path, &mut node, net)?;
    let st = *stated_of(&l, path)?;
    if !st.stands_again() {
        return Err("REFUSED: the statement does not stand again: a fresh statement is disputed, not frozen (decision 202 of docs/DESIGN-STAKE-CAP.md)".into());
    }
    if st.price_open() {
        return Err("REFUSED: the statement stands again with no price answered: its price is disputed once more (`statement dispute --point 2`), not frozen (decision 354 of docs/DESIGN-STAKE-CAP.md)".into());
    }
    if !st.may_freeze() {
        return Err("REFUSED: the statement thawed from a hold: it is frozen once (decision 356 of docs/DESIGN-STAKE-CAP.md)".into());
    }
    let lib = l.lib();
    let script = script_in(a, &lib, "KpfStmtHold", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    crate::partial::stranger_checked(a, &keys, l.sides(), &lib, l.f().covenant_id)?;
    let back = match a.get("back") {
        Some(k) => crate::keys::party(k, net)?,
        None => fk,
    };
    let f = if a.has("f") { crate::args::kas(a.need("f")?)? } else { st.bond };
    let daa = l.f().known_daa()?;
    let (b, made) = l.freeze(&script, back, f, daa, Payer { funds: &fu, change_to: fk, rate: rate(a)? })?;
    println!("frozen: {} of DAA {} by {}, with F {} KAS back to {} at a void; a record of a refuted price of its leg's committee and market whose window holds its time voids it (the position back, the stater's bond to the stater, the kept bond to the side it was against, F back), else anyone thaws it {W_MAX} DAA (thirty days) after the freeze, F burned (docs/DESIGN-STAKE-CAP.md 5.2 to 5.5)", kind_word(st.kind), st.t0, p2pk_address(&st.stater_key, net), fmt_kas(f as i128), p2pk_address(&back, net));
    let sg = b.sign(&keys).map_err(e)?;
    held_sent(a, "statement freeze", &sg, net, &mut node, &lib, made)
}

/// `statement void-struck --statement F.json --record R.json`: anyone voids a frozen statement beside a record of a
/// refuted price of a leg's committee and market whose window holds its time.
pub fn void_struck_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "record", "script"])?;
    let mut node = connect(a)?;
    let path = a.need("statement")?;
    let l = HeldFile::load(path, &mut node, net)?;
    let fr = l.frozen().ok_or_else(|| format!("{path} is an {}, not a frozen statement (`statement freeze`)", l.kind()))?;
    let rp = a.need("record")?;
    let mut rec = record_at(rp).ok_or_else(|| format!("{rp} is not the file of a record of a refuted price (`charge settle` writes it)"))?;
    let mut f = ObjFile::load(rp)?;
    if let Some(n) = node.as_mut() {
        crate::cmds::refresh(n, &mut f, net).map_err(|x| format!("{rp}: {x}: the record was spent (each void writes it again: give the newest file)"))?;
        rec.daa = f.daa.unwrap_or(rec.daa);
    }
    let records = vec![(rp.to_string(), rec)];
    let (_, rec, shown) = l.record_for(&records).ok_or_else(|| format!("REFUSED: the record (the market {}, DAA {} to {}) is not of a leg's committee and market of the statement, or its window does not hold the statement's time (DAA {})", &to_hex(&records[0].1.s.market)[..16], records[0].1.s.first, records[0].1.s.end, fr.st.t0))?;
    let lib = l.lib();
    let script = script_in(a, &lib, "KpfStmtHold", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, made) = l.void(&script, rec, &shown, l.f().known_daa()?, Payer { funds: &fu, change_to: fk, rate: rate(a)? })?;
    said_void(&fr, &shown.0, net);
    let sg = b.sign(&keys).map_err(e)?;
    held_sent(a, "statement void-struck", &sg, net, &mut node, &lib, made)
}

/// What a void pays.
fn said_void(fr: &Frozen, shown: &[u8], net: Network) {
    let to = hold::against(shown, &fr.st.stater_key, &[0; 8]).unwrap_or([0; 32]);
    println!("voided by the record: the position back as the statement bound it; the stater's bond {} KAS to {}; F {} KAS to {}; the bond the answer kept to {}, the side the statement was against", fmt_kas(fr.st.bond as i128), p2pk_address(&fr.st.stater_key, net), fmt_kas(fr.f as i128), p2pk_address(&fr.back, net), p2pk_address(&to, net));
}

/// `statement thaw --statement F.json`: anyone, `W_MAX` after the freeze: the statement stands again, F burned; it is
/// applied a dispute period after (decision 201), and is frozen once (decision 356).
pub fn thaw_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "script"])?;
    let mut node = connect(a)?;
    let path = a.need("statement")?;
    let l = HeldFile::load(path, &mut node, net)?;
    let fr = l.frozen().ok_or_else(|| format!("{path} is an {}, not a frozen statement (`statement freeze`)", l.kind()))?;
    let daa = l.f().known_daa()?;
    let from = fr.thaws_from(daa as i64);
    if a.has("daa") || node.is_some() {
        let now = crate::ocmds::now(a, &mut node)? as i64;
        if now < from {
            return Err(format!("REFUSED: a frozen statement thaws from DAA {from}, {W_MAX} DAA (thirty days) after its freeze landed; now {now}. A record of a refuted price voids it before (`statement void-struck`)"));
        }
    }
    let lib = l.lib();
    let script = script_in(a, &lib, "KpfStmtHold", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, made) = l.thaw(&script, daa, Payer { funds: &fu, change_to: fk, rate: rate(a)? })?;
    println!("thawed: the statement stands again, F {} KAS burned; it is applied a dispute period after ({} DAA), and is not frozen again", fmt_kas(fr.f as i128), fr.st.dispute_period);
    let sg = b.sign(&keys).map_err(e)?;
    held_sent(a, "statement thaw", &sg, net, &mut node, &lib, made)
}
