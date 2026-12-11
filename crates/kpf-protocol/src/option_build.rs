//! Builders of options on the live forms, step O1 of docs/DESIGN-OPTIONS.md: so far the match of a series' book
//! (`KpfOrderMatchOption`, `option_artifacts`). Its model is `options::option_match`; its transaction is the futures
//! match's shape (`bilateral_build::bilateral_match_as`) with the series' 228 bytes in place of the market's terms.

use kaspa_consensus_core::tx::ScriptPublicKey;

use crate::bilateral::{BilateralOrder, BilateralRest};
use crate::bilateral_build::{copy_in, keep_out, slot_in};
use crate::error::Result;
use crate::oracle_build::{OBuilt, ODraft, OLive};
use crate::options::{option_match, OptionMatched, Series};
use crate::state::sm8;
use crate::thin_artifacts as pinned;
use crate::thin_build::{hash_spk, LibScript, Payer};
use crate::tx::{Arg, FeeMode};

fn iv(v: i64) -> Arg {
    Arg::V(silverscript_abi::ArtifactValue::Int(v))
}
fn bv(b: Vec<u8>) -> Arg {
    Arg::V(silverscript_abi::ArtifactValue::Bytes(b))
}

/// `KpfOrderMatchOption.match`: whoever pays matches the holder's order (input 0) and the writer's (input 1) of the
/// series `s` for `n` units at the premium `x` a unit; the script is input 2. Under the orders' id: the position, then what
/// rests of the long order, then of the short one; a used-up order's owner is paid at its own index from `PAY_MIN`, as
/// the futures match pays it.
#[allow(clippy::too_many_arguments)]
pub fn option_match_tx(lib: &[u8; 32], s: &Series, long: &OLive<BilateralOrder>, short: &OLive<BilateralOrder>, script: &LibScript, n: i64, x: i64, p: Payer) -> Result<(OBuilt, OptionMatched)> {
    let m = option_match(s, &long.s, long.value as i64, &short.s, short.value as i64, n, x, [long.daa as i64, short.daa as i64])?;
    let b = option_match_as(lib, &s.bytes(), long, short, script, n, x, &m, p)?;
    Ok((b, m))
}

/// The same with the series' bytes and what is written as given (a test's forgeries): nothing is checked here; what
/// the script refuses is refused when the transaction is run.
#[allow(clippy::too_many_arguments)]
pub fn option_match_as(lib: &[u8; 32], series: &[u8], long: &OLive<BilateralOrder>, short: &OLive<BilateralOrder>, script: &LibScript, n: i64, x: i64, m: &OptionMatched, p: Payer) -> Result<OBuilt> {
    let mut d = ODraft::new(p.rate, FeeMode::Relay);
    let idl = slot_in(&mut d, lib, long, &long.s.hash(), 2, 0, "holder's order", 0)?;
    slot_in(&mut d, lib, short, &short.s.hash(), 2, 1, "writer's order", 0)?;
    let who: Vec<u8> = [0i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
    let mut args = vec![bv(who), bv(sm8(0).to_vec()), iv(pinned::kit().object_len() as i64), bv(series.to_vec())];
    args.extend([bv(long.s.owner.to_vec()), bv(long.s.numbers()), bv(short.s.owner.to_vec()), bv(short.s.numbers())]);
    args.extend([iv(n), iv(x)]);
    let (at, lid) = copy_in(&mut d, lib, script, "KpfOrderMatchOption", "match", args)?;
    debug_assert_eq!(at, 2);
    let mut under: std::collections::VecDeque<(u64, ScriptPublicKey, &str)> = std::collections::VecDeque::new();
    under.push_back((m.position.x.pot() as u64, hash_spk(lib, &m.position.hash()), "option position"));
    for (r, label) in [(&m.long, "what rests of the holder's order"), (&m.short, "what rests of the writer's order")] {
        if let BilateralRest::Order(o, v) = r {
            under.push_back((*v as u64, hash_spk(lib, &o.hash()), label));
        }
    }
    let mut funded = false;
    for (i, (r, key)) in [(&m.long, &long.s.owner), (&m.short, &short.s.owner)].into_iter().enumerate() {
        if let BilateralRest::Back(v) = r {
            d.payout(*v, key, if i == 0 { "the holder's order's owner" } else { "the writer's order's owner" });
        } else if let Some((v, spk, label)) = under.pop_front() {
            d.out(v, spk, Some((0, idl)), label, None);
        } else {
            d.fund(p.funds, &p.change_to);
            funded = true;
        }
    }
    keep_out(&mut d, script, 2, lid)?;
    while let Some((v, spk, label)) = under.pop_front() {
        d.out(v, spk, Some((0, idl)), label, None);
    }
    if !funded {
        d.fund(p.funds, &p.change_to);
    }
    d.finish()
}
