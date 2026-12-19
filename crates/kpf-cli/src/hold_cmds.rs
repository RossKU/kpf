//! The hold of a statement that stands again, at the command line (docs/DESIGN-STAKE-CAP.md 5.2 to 5.5, 10.3; "As
//! built", decisions 227 to 235): `statement freeze`, `statement void-struck` and `statement thaw` of a statement on a
//! position of either live form (183 bytes, or 249 with a side behind its reserve), and the folder's records of an
//! emptied member (`KpfStruck`), which the loop reads too (`bwatch_hold.rs`).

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

use crate::args::{fmt_kas, Args};
use crate::bilateral_cmds::{kind_word, live, load, opts, script_in, sent, Loaded, Made2};
use crate::cmds::{connect, e, R};
use crate::files::ObjFile;
use crate::ocmds::{funding, rate};

/// The position a statement object binds, as an object of its form: what a void writes again.
pub(crate) fn bound_position(of: &BilateralObj) -> Option<BilateralObj> {
    match of {
        BilateralObj::Statement { on, .. } => Some(BilateralObj::Position(on.clone())),
        BilateralObj::Either(EitherObj::Statement { on, .. }) => Some(BilateralObj::Either(EitherObj::Position(on.clone()))),
        _ => None,
    }
}

/// A record of an emptied member read from its file (`charge settle` writes it, a void writes it again): its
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

fn stated_of<'a>(l: &'a Loaded, path: &str) -> R<&'a Statement> {
    l.obj.stated().ok_or_else(|| format!("{path} is an {}, not a statement on a position of either live form", l.obj.kind()))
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
    Ok((b, (**of).clone()))
}

/// `statement freeze --statement S.json [--back KEY|HEX|ADDR] [--f KAS]`: anyone freezes a statement that stands again
/// with F, at least its bond (its bond by default); F goes back to `--back` (the funder by default) at a void.
pub fn freeze_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "back", "f", "script"])?;
    let mut node = connect(a)?;
    let path = a.need("statement")?;
    let l = load(path, &mut node, net)?;
    let st = *stated_of(&l, path)?;
    if !st.stands_again() {
        return Err("REFUSED: the statement does not stand again: a fresh statement is disputed, not frozen (decision 202 of docs/DESIGN-STAKE-CAP.md)".into());
    }
    let script = script_in(a, &l.lib, "KpfStmtHold", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let back = match a.get("back") {
        Some(k) => crate::keys::party(k, net)?,
        None => fk,
    };
    let f = if a.has("f") { crate::args::kas(a.need("f")?)? } else { st.bond };
    let daa = l.f.known_daa()?;
    let (b, made) = freeze_built(&l, &script, back, f, daa, Payer { funds: &fu, change_to: fk, rate: rate(a)? })?;
    println!("frozen: {} of DAA {} by {}, with F {} KAS back to {} at a void; a record of an emptied member of its leg's committee and market whose window holds its time voids it (the position back, the stater's bond to the stater, the kept bond to the side it was against, F back), else anyone thaws it {W_MAX} DAA (thirty days) after the freeze, F to the stater (docs/DESIGN-STAKE-CAP.md 5.2 to 5.5)", kind_word(st.kind), st.t0, p2pk_address(&st.stater_key, net), fmt_kas(f as i128), p2pk_address(&back, net));
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "statement freeze", &sg, net, &mut node, &l.lib, &[Made2::Obj(0, made, None), Made2::Script(1, "KpfStmtHold")])
}

/// `statement void-struck --statement F.json --record R.json`: anyone voids a frozen statement beside a record of an
/// emptied member of a leg's committee and market whose window holds its time.
pub fn void_struck_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "record", "script"])?;
    let mut node = connect(a)?;
    let path = a.need("statement")?;
    let l = load(path, &mut node, net)?;
    let fr = l.obj.frozen().ok_or_else(|| format!("{path} is an {}, not a frozen statement (`statement freeze`)", l.obj.kind()))?;
    let rp = a.need("record")?;
    let mut rec = record_at(rp).ok_or_else(|| format!("{rp} is not the file of a record of an emptied member (`charge settle` writes it)"))?;
    let mut f = ObjFile::load(rp)?;
    if let Some(n) = node.as_mut() {
        crate::cmds::refresh(n, &mut f, net).map_err(|x| format!("{rp}: {x}: the record was spent (each void writes it again: give the newest file)"))?;
        rec.daa = f.daa.unwrap_or(rec.daa);
    }
    let records = vec![(rp.to_string(), rec)];
    let (_, rec, shown) = record_for(&l.obj, &records).ok_or_else(|| format!("REFUSED: the record (the market {}, DAA {} to {}) is not of a leg's committee and market of the statement, or its window does not hold the statement's time (DAA {})", &to_hex(&records[0].1.s.market)[..16], records[0].1.s.first, records[0].1.s.end, fr.st.t0))?;
    let script = script_in(a, &l.lib, "KpfStmtHold", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, made) = void_built(&l, &script, rec, &shown, l.f.known_daa()?, Payer { funds: &fu, change_to: fk, rate: rate(a)? })?;
    said_void(&fr, &shown.0, net);
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "statement void-struck", &sg, net, &mut node, &l.lib, &[Made2::Obj(0, made, None), Made2::Script(1, "KpfStmtHold")])
}

/// What a void pays.
fn said_void(fr: &Frozen, shown: &[u8], net: Network) {
    let to = hold::against(shown, &fr.st.stater_key, &[0; 8]).unwrap_or([0; 32]);
    println!("voided by the record: the position back as the statement bound it; the stater's bond {} KAS to {}; F {} KAS to {}; the bond the answer kept to {}, the side the statement was against", fmt_kas(fr.st.bond as i128), p2pk_address(&fr.st.stater_key, net), fmt_kas(fr.f as i128), p2pk_address(&fr.back, net), p2pk_address(&to, net));
}

/// `statement thaw --statement F.json`: anyone, `W_MAX` after the freeze: the statement stands again as it stood, F to
/// the stater; it is applied a dispute period after (decision 201) or frozen again.
pub fn thaw_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "script"])?;
    let mut node = connect(a)?;
    let path = a.need("statement")?;
    let l = load(path, &mut node, net)?;
    let fr = l.obj.frozen().ok_or_else(|| format!("{path} is an {}, not a frozen statement (`statement freeze`)", l.obj.kind()))?;
    let daa = l.f.known_daa()?;
    let from = fr.thaws_from(daa as i64);
    if a.has("daa") || node.is_some() {
        let now = crate::ocmds::now(a, &mut node)? as i64;
        if now < from {
            return Err(format!("REFUSED: a frozen statement thaws from DAA {from}, {W_MAX} DAA (thirty days) after its freeze landed; now {now}. A record of an emptied member voids it before (`statement void-struck`)"));
        }
    }
    let script = script_in(a, &l.lib, "KpfStmtHold", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let (b, made) = thaw_built(&l, &script, daa, Payer { funds: &fu, change_to: fk, rate: rate(a)? })?;
    println!("thawed: the statement stands again as it stood, F {} KAS to the stater; it is applied a dispute period after ({} DAA), or frozen again for another F", fmt_kas(fr.f as i128), fr.st.dispute_period);
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "statement thaw", &sg, net, &mut node, &l.lib, &[Made2::Obj(0, made, None), Made2::Script(1, "KpfStmtHold")])
}
